"""Private Git worktrees and fixed offline checks for Aion projects."""

from __future__ import annotations

import ast
import json
import os
import subprocess
import tempfile
from pathlib import Path
from uuid import uuid4

from filelock import FileLock

from .store import _validate_entry
from .team_store import Job, Task, file_name, folder
from .workspace import checked_text


def git(path: Path, *args: str, raw: bool = False) -> str:
    env = {k: v for k, v in os.environ.items() if not k.startswith("GIT_")}
    env.update(GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL=os.devnull, GIT_TERMINAL_PROMPT="0")
    run = subprocess.run(
        [
            "git",
            "-c",
            "user.name=Aion",
            "-c",
            "user.email=team@aion.invalid",
            "-c",
            "core.autocrlf=false",
            "-c",
            "core.hooksPath=" + os.devnull,
            *args,
        ],
        cwd=path,
        env=env,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        timeout=30,
        creationflags=0x08000000 if os.name == "nt" else 0,
    )
    if run.returncode:
        raise ValueError(f"Git {args[0]} failed in the private project. Check Git and disk space.")
    return run.stdout.decode("utf-8") if raw else run.stdout.decode("utf-8").strip()


def write_files(root: Path, files: dict[str, str]) -> None:
    for name, content in files.items():
        p = root / file_name(name)
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_bytes(checked_text(content))


def init(job: Job) -> str:
    base = folder(job.id)
    repo = base / "repo"
    repo.mkdir(exist_ok=True)
    git(repo, "init", "--quiet", "-b", "main")
    write_files(repo, json.loads((base / "inputs.json").read_bytes()))
    git(repo, "add", "--all")
    git(repo, "commit", "--allow-empty", "-m", "Aion input snapshot")
    return git(repo, "rev-parse", "HEAD")


def snapshot(job: Job) -> dict[str, str]:
    repo = folder(job.id) / "repo"
    names = git(repo, "ls-tree", "-r", "--name-only", job.revision).splitlines()
    return {
        file_name(name): git(repo, "show", f"{job.revision}:{name}", raw=True) for name in names
    }


def worktree(job: Job) -> Path:
    base = folder(job.id)
    path = base / ("tree-" + uuid4().hex[:8])
    git(base / "repo", "worktree", "add", "--quiet", "--detach", str(path), job.revision)
    return path


def commit(job: Job, task: Task, files: dict[str, str]) -> str:
    if sorted(files) != sorted(task.files):
        raise ValueError("The worker must return exactly its assigned files.")
    path = worktree(job)
    write_files(path, files)
    git(path, "add", "--", *task.files)
    git(
        path,
        "commit",
        "--allow-empty",
        "--author",
        f"{task.agent} <{task.agent.lower()}@aion.invalid>",
        "-m",
        f"{task.agent} {task.phase}: " + ", ".join(task.files),
    )
    return git(path, "rev-parse", "HEAD")


def combine(job: Job) -> str:
    path = worktree(job)
    for task in job.tasks[job.batch :]:
        git(path, "merge", "--no-ff", "--no-edit", task.revision)
    revision = git(path, "rev-parse", "HEAD")
    git(path, "tag", f"checkpoint-{job.repairs}-{revision[:8]}", revision)
    return revision


def publish(job: Job) -> None:
    root = Path(job.workspace)
    _validate_entry(root, directory=True)
    dest = root / job.spec.project
    with FileLock(str(folder(job.id) / "publish.lock"), timeout=3):
        if dest.exists() or dest.is_symlink():
            raise ValueError("Destination now exists. Preserved existing files and checkpoint.")
        with tempfile.TemporaryDirectory(dir=root, prefix=".aion-publish-") as tmp:
            out = Path(tmp) / "result"
            git(
                root,
                "clone",
                "--quiet",
                "--no-local",
                "--no-checkout",
                str(folder(job.id) / "repo"),
                str(out),
            )
            git(out, "checkout", "-B", "main", job.revision)
            git(out, "remote", "remove", "origin")
            out.rename(dest)


def checks(files: dict[str, str]) -> list[str]:
    import quickjs  # type: ignore[import-untyped]

    results = []
    for name, content in files.items():
        if name.endswith(".py"):
            ast.parse(content, filename=name)
            results.append(f"Parsed {name}")
        if name.endswith(".json"):
            json.loads(content)
            results.append(f"Parsed {name}")
    scripts = {k: v for k, v in files.items() if k.endswith(".js")}
    if scripts:
        # No host callbacks, system modules, shell, network or filesystem bindings.
        ctx = quickjs.Context()
        ctx.set_memory_limit(32 * 1024 * 1024)
        ctx.set_max_stack_size(512 * 1024)
        ctx.set_time_limit(2)
        ctx.eval("""
            const modules = Object.create(null);
            const cache = Object.create(null);
            let count = 0;
            function assert(condition, label) {
                if (!condition) throw Error(label || "Assertion failed");
                count++;
            }
            function require(name) {
                name = name.replace(/^\\.\\//,"");
                if (!name.endsWith(".js")) name += ".js";
                if (!(name in modules)) throw Error("Missing module " + name);
                if (!(name in cache)) {
                    const mod = cache[name] = {exports:{}};
                    modules[name](mod, mod.exports, require, assert);
                }
                return cache[name].exports;
            }
        """)
        for name, code in scripts.items():
            ctx.eval(
                "modules["
                + json.dumps(name)
                + "]=new Function('module','exports','require','assert',"
                + json.dumps(code)
                + ");"
            )
            results.append(f"Parsed {name}")
        for name in sorted(scripts):
            if name.endswith(".test.js"):
                before = int(ctx.eval("count"))
                ctx.eval("require(" + json.dumps(name) + ")")
                total = int(ctx.eval("count")) - before
                if total < 1:
                    raise ValueError(f"{name} ran no assertions")
                results.append(f"{name} passed {total} assertions")
    if not results:
        results.append("File checks only. No supported executable tests.")
    return results

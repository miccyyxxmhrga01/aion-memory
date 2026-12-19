"""Persistent, local-only team queue. No memory notes are executable jobs."""

from __future__ import annotations

import json
import os
import re
import subprocess
import sys
import time
from pathlib import Path
from typing import Literal
from uuid import uuid4

from filelock import FileLock, Timeout
from pydantic import BaseModel, ConfigDict, Field, model_validator

from .bridge import Agent
from .notes import DEVICE
from .store import _validate_entry
from .workspace import TEXT_EXTENSIONS, Target, workspace_root

Action = Literal["pause", "resume", "stop"]
Phase = Literal["plan", "build", "review", "repair"]
State = Literal["queued", "running", "paused", "stopped", "failed", "completed"]
AGENTS: tuple[Agent, Agent] = ("Codex", "Antigravity")


def file_name(name: str) -> str:
    parts = name.split("/")
    if (
        len(name) > 120
        or len(parts) > 5
        or Path(name).suffix.lower() not in TEXT_EXTENSIONS
        or any(
            not re.fullmatch(r"[A-Za-z0-9_][A-Za-z0-9_.-]{0,59}", p)
            or p.endswith(".")
            or DEVICE.match(p)
            for p in parts
        )
    ):
        raise ValueError("Use relative source file names with ordinary letters, digits, - and _.")
    return name


class Request(BaseModel):
    model_config = ConfigDict(extra="forbid", str_strip_whitespace=True)
    project: str = Field(pattern=r"^[a-zA-Z0-9][a-zA-Z0-9_-]{0,47}$")
    objective: str = Field(min_length=5, max_length=4000)
    inputs: list[str] = Field(default_factory=list, max_length=12)
    max_calls: int = Field(default=12, ge=5, le=40)
    max_repairs: int = Field(default=1, ge=0, le=5)
    budget_cents: int | None = Field(default=None, ge=1, le=100000)
    reserve_cents: int | None = Field(default=None, ge=1, le=100000)

    @model_validator(mode="after")
    def limits(self) -> Request:
        if DEVICE.match(self.project):
            raise ValueError("Reserved project name.")
        if (self.budget_cents is None) != (self.reserve_cents is None):
            raise ValueError("Supply budget and estimated per-call reserve together.")
        for name in self.inputs:
            file_name(name)
        return self


class Task(BaseModel):
    phase: Phase
    agent: Agent
    files: list[str] = []
    instruction: str = ""
    status: Literal["queued", "active", "done", "failed"] = "queued"
    attempts: int = 0
    summary: str = ""
    approved: bool = False
    conversation: str = ""
    revision: str = ""


class Job(BaseModel):
    id: str
    spec: Request
    workspace: str
    created: float = Field(default_factory=time.time)
    updated: float = Field(default_factory=time.time)
    state: State = "queued"
    calls: int = 0
    repairs: int = 0
    message: str = "Waiting for worker"
    tasks: list[Task] = []
    checks: list[str] = []
    revision: str = ""
    batch: int = 0
    contract: str = ""

    def public(self) -> dict[str, object]:
        result = self.model_dump(exclude={"workspace", "contract"}, exclude_none=True)
        result["tasks"] = [t.model_dump(exclude={"instruction"}) for t in self.tasks]
        result["reserved_cents"] = self.calls * (self.spec.reserve_cents or 0)
        if (
            self.state in ("running", "queued")
            and not alive(self.id)
            and time.time() - self.updated > 20
        ):
            result.update(
                state="interrupted", message="Worker exited. Resume from the last checkpoint."
            )
        return result


def home() -> Path:
    base = Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".local/share")
    path = base / "Aion" / "teams"
    path.mkdir(parents=True, exist_ok=True)
    return path


def folder(key: str) -> Path:
    if not re.fullmatch("[0-9a-f]{12}", key):
        raise ValueError("Invalid project ID.")
    path = home() / key
    _validate_entry(path, directory=True)
    return path


def alive(key: str) -> bool:
    try:
        with FileLock(str(folder(key) / "worker.lock"), timeout=0):
            return False
    except Timeout:
        return True


def atomic(path: Path, data: str) -> None:
    temp = path.with_suffix(".tmp")
    temp.write_text(data, encoding="utf-8")
    temp.replace(path)


def save(job: Job) -> None:
    job.updated = time.time()
    atomic(folder(job.id) / "job.json", job.model_dump_json())


def read(key: str) -> Job:
    job = Job.model_validate_json((folder(key) / "job.json").read_bytes())
    if job.id != key:
        raise ValueError("Invalid job record.")
    return job


def jobs() -> list[dict[str, object]]:
    records = sorted(home().glob("*/job.json"), key=lambda p: p.stat().st_mtime, reverse=True)
    return [read(p.parent.name).public() for p in records[:50]]


def runner_online() -> bool:
    try:
        with FileLock(str(home() / "runner.lock"), timeout=0):
            return False
    except Timeout:
        return True


def launch(key: str) -> None:
    if getattr(sys, "frozen", False):
        raise ValueError("Use the Aion MCP server or source web app to launch workers.")
    flags = 0x08000000 | 0x00000200 if os.name == "nt" else 0
    subprocess.Popen(
        [sys.executable, "-I", "-B", "-m", "aion_memory.team", key],
        cwd=folder(key),
        stdin=subprocess.DEVNULL,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        creationflags=flags,
        start_new_session=os.name != "nt",
    )


def start(spec: Request, vault: Path) -> Job:
    root = workspace_root()
    dest = root / spec.project
    if dest.is_relative_to(vault.resolve()) or dest.exists() or dest.is_symlink():
        raise ValueError("Choose a new project folder outside the memory vault.")
    data: dict[str, str] = {}
    for name in spec.inputs:
        raw = Target(name, vault).before
        if raw is None:
            raise ValueError("A selected input file does not exist.")
        data[name] = raw.decode("utf-8")
    if sum(len(s.encode()) for s in data.values()) > 96000:
        raise ValueError("Selected input exceeds 96 KB.")
    job = Job(
        id=uuid4().hex[:12],
        spec=spec,
        workspace=str(root),
        tasks=[Task(phase="plan", agent="Codex")],
    )
    with FileLock(str(home() / "queue.lock"), timeout=5):
        for record in home().glob("*/job.json"):
            other = read(record.parent.name)
            if (
                other.spec.project.casefold() == spec.project.casefold()
                and other.workspace == str(root)
                and other.state in ("queued", "running", "paused")
            ):
                raise ValueError("A job already owns this project.")
        (home() / job.id).mkdir()
        atomic(folder(job.id) / "inputs.json", json.dumps(data))
        save(job)
        try:
            if not runner_online():
                launch(job.id)
        except (OSError, ValueError):
            job.state = "failed"
            job.message = "Could not launch the Python worker."
            save(job)
            raise
    return job


def control(key: str, action: Action) -> dict[str, object]:
    path = folder(key)
    with FileLock(str(path / "control.lock"), timeout=5):
        job = read(key)
        if job.state in ("completed", "stopped", "failed"):
            raise ValueError("This run has ended.")
        flag = path / "command"
        if flag.exists() and flag.read_text() == "stop":
            raise ValueError("Stop is already pending.")
        if action == "resume":
            flag.unlink(missing_ok=True)
            if not alive(key):
                job.state = "queued"
                job.message = "Waiting to resume"
                save(job)
                if not runner_online():
                    launch(key)
        elif action in ("pause", "stop"):
            atomic(flag, action)
            if not alive(key):
                job.state = "paused" if action == "pause" else "stopped"
                job.message = "Paused" if action == "pause" else "Stopped"
                save(job)
        else:
            raise ValueError("Unknown action.")
        return read(key).public()

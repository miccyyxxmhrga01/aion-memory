"""Exercise the local dashboard and the explicitly started live receiver."""

import asyncio
import http.client
import json
import os
import shutil
import subprocess
from pathlib import Path

import httpx2
import pytest

from aion_memory import knowledge, sources
from aion_memory.live import Receiver
from aion_memory.store import Vault
from aion_memory.web import create_app


@pytest.fixture
def vault(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Vault:
    monkeypatch.setenv("LOCALAPPDATA", str(tmp_path / "data"))
    folder = tmp_path / "vault"
    folder.mkdir()
    return Vault(folder)


def deliver(code: str, data: object, origin: str = "") -> int:
    port, key = code.split(".")
    headers = {"Content-Type": "application/json", "Authorization": "Bearer " + key}
    if origin:
        headers["Origin"] = origin
    client = http.client.HTTPConnection("127.0.0.1", int(port), timeout=5)
    try:
        client.request("POST", "/turns", json.dumps(data), headers)
        return client.getresponse().status
    finally:
        client.close()


def test_live_capture(vault: Vault) -> None:
    receiver = Receiver()
    assert not receiver.control(vault, "status")["active"]
    code = receiver.control(vault, "start")["pairing"]
    turns = [{"role": "user", "text": "Plan a river picnic."}]
    data = {"thread": "example", "provider": "ChatGPT", "messages": turns}
    try:
        assert deliver(code + "x", data) == 403
        assert deliver(code, data, "https://untrusted.invalid") == 403
        assert deliver(code, {**data, "messages": [{"role": "system", "text": "x"}]}) == 400
        assert not sources.summaries(vault)
        assert deliver(code, data, "chrome-extension://" + "a" * 32) == 204
        turns.append({"role": "assistant", "text": "Bring a picnic basket."})
        assert deliver(code, data) == 204
        assert deliver(code, data) == 204
        assert receiver.control(vault, "status")["saved"] == 2
        [hit] = sources.search(vault, "basket")
        assert hit["role"] == "assistant" and hit["count"] == 2
        assert not knowledge.ask(vault, knowledge.Question(query="picnic"))["sources"]
        sources.handle(vault, "exclude", {"id": hit["id"]})
        assert deliver(code, data) == 409
        assert not sources.search(vault, "picnic")
    finally:
        receiver.stop()
    assert not receiver.control(vault, "status")["active"]


def test_local_routes_and_switch(vault: Vault) -> None:
    async def check() -> None:
        app = create_app(standalone_path=vault.root)
        async with httpx2.AsyncClient(
            transport=httpx2.ASGITransport(app=app), base_url="http://127.0.0.1", trust_env=False
        ) as client:
            path = "/api/explore/index"
            assert (await client.post(path, json={})).status_code == 403
            client.headers["X-Aion-Local"] = "1"
            for headers in ({"Origin": "https://example.org"}, {"Host": "example.org"}):
                assert (await client.post(path, json={}, headers=headers)).status_code == 403
            for title in ["Trail", "River"]:
                saved = await client.post(
                    "/api/memories",
                    json={
                        "title": title,
                        "type": "core",
                        "content": "Picnic spot with trees",
                    },
                )
                assert saved.status_code in {200, 201}
            rows = (await client.post(path, json={})).json()
            assert len(rows) == 2 and all(r["created"] and r["folder"] for r in rows)
            selected = rows[-1]["path"]
            response = await client.post(
                "/api/explore/ask",
                json={
                    "query": "picnic",
                    "mode": "keyword",
                    "paths": [selected],
                },
            )
            assert [s["path"] for s in response.json()["sources"]] == [selected]
            assert (await client.post("/api/sources/list", json={})).json()["batches"] == []
            assert (await client.post("/api/live/start", json={})).json()["active"]
            await client.post("/api/vault/switch", json={"mode": "standalone"})
            assert not (await client.post("/api/live/status", json={})).json()["active"]

    asyncio.run(check())


@pytest.mark.skipif(not shutil.which("git"), reason="Git not installed")
def test_git_import(vault: Vault, tmp_path: Path) -> None:
    repo = tmp_path / "fixture"
    repo.mkdir()
    git = shutil.which("git")
    assert git
    env = {**os.environ, "GIT_CONFIG_GLOBAL": os.devnull, "GIT_CONFIG_NOSYSTEM": "1"}
    for command in (
        ["init", "-q"],
        [
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.org",
            "commit",
            "-q",
            "--allow-empty",
            "-m",
            "Plant oak saplings",
        ],
    ):
        subprocess.run([git, *command], cwd=repo, env=env, check=True)
    sources.handle(vault, "git", {"path": str(repo)})
    [hit] = sources.search(vault, "saplings")
    assert hit["source"] == "Git" and hit["author"] == "Test"

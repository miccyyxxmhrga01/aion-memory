"""Serve the desktop window over private pipes, without opening an HTTP port."""

from __future__ import annotations

import asyncio
import base64
import os
import sys
from pathlib import Path
from typing import BinaryIO

import httpx2
from starlette.applications import Starlette

from .notes import FOLDERS
from .web import create_app


def desktop_app(vault: Path, starter: Path | None, assets: Path) -> Starlette:
    shared = (vault / "Memory Index.md").is_file()
    if not shared and not all((vault / folder).is_dir() for folder in FOLDERS.values()):
        raise ValueError("Select AI Memory or an existing Aion starter vault.")
    return create_app(
        vault_path=vault,
        shared_path=vault if shared else None,
        standalone_path=starter if shared else vault,
        artwork_path=assets / "cortex.png",
        dist_dir=assets,
        desktop=True,
    )


async def dispatch(client: httpx2.AsyncClient, line: bytes) -> bytes:
    """Handle one web request. Only the API is exposed to the desktop bridge."""
    method, path, payload = line.rstrip(b"\r\n").split(b"\t", 2)
    if method not in (b"GET", b"POST", b"PUT") or not path.startswith(b"/api/"):
        raise ValueError("Invalid desktop request")
    response = await client.request(
        method.decode("ascii"),
        path.decode("ascii"),
        content=base64.b64decode(payload, validate=True),
        headers={"Content-Type": "application/json"},
    )
    content_type = response.headers.get("content-type", "application/json")
    prefix = f"{response.status_code}\t{content_type}\t".encode("ascii")
    return prefix + base64.b64encode(response.content)


async def serve(app: Starlette, reader: BinaryIO, writer: BinaryIO) -> None:
    # One request at a time, in order. An EOF from the window closes the worker.
    async with httpx2.AsyncClient(
        transport=httpx2.ASGITransport(app=app),
        base_url="https://aion.local",
        trust_env=False,
    ) as client:
        for line in reader:
            try:
                reply = await dispatch(client, line)
            except Exception:
                error = b'{"detail":"The desktop request failed."}'
                reply = b"500\tapplication/json\t" + base64.b64encode(error)
            writer.write(reply + b"\n")
            writer.flush()


def main() -> None:
    starter = os.environ.get("AION_DESKTOP_STARTER")
    app = desktop_app(
        Path(os.environ["OBSIDIAN_VAULT_PATH"]),
        Path(starter) if starter else None,
        Path(sys.executable).parent.parent / "ui",
    )
    asyncio.run(serve(app, sys.stdin.buffer, sys.stdout.buffer))


if __name__ == "__main__":
    main()

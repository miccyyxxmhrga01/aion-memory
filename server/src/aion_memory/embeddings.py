"""Offline inference. Only the explicit setup command downloads weights."""

from __future__ import annotations

import hashlib
import logging
import os
import tempfile
import threading
import urllib.request
from pathlib import Path
from typing import TYPE_CHECKING

if TYPE_CHECKING:
    from model2vec_rs import StaticModel

MODEL = "minishlab/potion-base-8M"
REVISION = "bf8b056651a2c21b8d2565580b8569da283cab23"
FILES = {
    "config.json": "2a6ac0e9aaa356a68a5688070db78fc3a464fefe85d2f06a1905ce3718687553",
    "tokenizer.json": "e67e803f624fb4d67dea1c730d06e1067e1b14d830e2c2202569e3ef0f70bb50",
    "model.safetensors": "f65d0f325faadc1e121c319e2faa41170d3fa07d8c89abd48ca5358d9a223de2",
}
_lock = threading.Lock()
_loaded: tuple[Path, StaticModel] | None = None


def location() -> Path:
    root = Path(os.environ.get("LOCALAPPDATA") or Path.home() / ".cache")
    return root / "Aion" / "models" / MODEL.split("/")[1] / REVISION[:12]


def _valid(file: Path) -> bool:
    if not file.is_file() or file.is_symlink():
        return False
    with file.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest() == FILES[file.name]


def install() -> None:
    """Fetch only pinned data files. A search never calls this function."""
    folder = location()
    folder.mkdir(parents=True, exist_ok=True)
    for name, expected in FILES.items():
        target = folder / name
        if _valid(target):
            continue
        url = f"https://huggingface.co/{MODEL}/resolve/{REVISION}/{name}"
        with urllib.request.urlopen(url, timeout=60) as response:
            data = response.read(32_000_000)
        if hashlib.sha256(data).hexdigest() != expected:
            raise ValueError(f"Unexpected digest for {name}.")
        with tempfile.NamedTemporaryFile(dir=folder, delete=False) as output:
            temp = Path(output.name)
            output.write(data)
        try:
            os.replace(temp, target)
        finally:
            temp.unlink(missing_ok=True)


def _model() -> StaticModel | None:
    global _loaded
    folder = location()
    with _lock:
        if _loaded is not None and _loaded[0] == folder:
            return _loaded[1]
        if not all(_valid(folder / name) for name in FILES):
            return None
        from model2vec_rs import StaticModel

        model = StaticModel.from_pretrained(folder.resolve(strict=True), normalize=True)
        _loaded = (folder, model)
        return model


def similarities(query: str, documents: list[str]) -> list[float] | None:
    """Cache the model only. All user-derived vectors live for one request."""
    try:
        model = _model()
        if model is None:
            return None
        vector = model.encode(query)
        scores: list[float] = []
        for start in range(0, len(documents), 256):
            matrix = model.encode(documents[start : start + 256])
            scores.extend((matrix @ vector).tolist())
        return scores
    except (ImportError, OSError, RuntimeError, ValueError):
        logging.getLogger(__name__).warning("Local embeddings unavailable. Using word search.")
        return None


if __name__ == "__main__":
    install()
    if _model() is None:
        raise SystemExit("Unable to load the installed model.")
    print(f"Verified {MODEL} at revision {REVISION[:12]}.")

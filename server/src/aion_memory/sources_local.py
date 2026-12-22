"""Bounded local readers. No user-controlled shell commands, URLs or scripts."""

from __future__ import annotations

import os
import shutil
import subprocess
import threading
from collections.abc import Iterator
from pathlib import Path

from .notes import MemoryFormatError
from .store import Vault, _validate_entry


def folder(vault: Vault, value: str) -> Path:
    path = Path(value)
    if (
        not path.is_absolute()
        or path == Path(path.anchor)
        or path.drive.startswith("\\\\")
        or ".." in path.parts
        or ":" in value[len(path.drive) :]
    ):
        raise MemoryFormatError("Enter a full path to a local folder.")
    for component in [*reversed(path.parents), path]:
        _validate_entry(component, directory=True)
    path = path.resolve(strict=True)
    if path.is_relative_to(vault.root) or vault.root.is_relative_to(path):
        raise MemoryFormatError("Choose a folder outside the vault.")
    return path


def files(root: Path, formats: set[str]) -> Iterator[Path]:
    pending = [root]
    count = 0
    while pending:
        parent = pending.pop()
        _validate_entry(parent, directory=True)
        if parent.resolve() != parent:
            raise MemoryFormatError("The monitored folder moved. Reattach it.")
        for path in parent.iterdir():
            count += 1
            if count > 20000:
                raise MemoryFormatError("Select a smaller folder with up to 20,000 entries.")
            if path.name.startswith(".") or path.name in {"node_modules", "__pycache__"}:
                continue
            try:
                info = path.lstat()
                if (getattr(info, "st_file_attributes", 0) & 0x402) or path.is_symlink():
                    continue
                if path.is_dir():
                    _validate_entry(path, directory=True)
                    pending.append(path)
                elif path.suffix.lower().lstrip(".") in formats:
                    _validate_entry(path)
                    if path.resolve() == path:
                        yield path
            except (OSError, MemoryFormatError):
                continue


def _executable(name: str) -> str | None:
    # Never run a program from a selected folder or the implicit current directory.
    for item in os.get_exec_path():
        if not Path(item).is_absolute():
            continue
        result = shutil.which(str(Path(item) / (name + (".exe" if os.name == "nt" else ""))))
        if result:
            return result
    return None


def git_log(root: Path) -> str:
    git = _executable("git")
    if not git:
        raise MemoryFormatError("Install Git and make git available on PATH.")
    _validate_entry(root / ".git", directory=True)
    env = {k: v for k, v in os.environ.items() if not k.upper().startswith("GIT_")}
    env.update(
        GIT_CONFIG_NOSYSTEM="1",
        GIT_CONFIG_GLOBAL=os.devnull,
        GIT_NO_LAZY_FETCH="1",
        GIT_TERMINAL_PROMPT="0",
        GIT_ALLOW_PROTOCOL="",
        GIT_OPTIONAL_LOCKS="0",
    )
    command = [
        git,
        "--no-pager",
        "-C",
        str(root),
        "-c",
        "core.fsmonitor=false",
        "-c",
        "log.showSignature=false",
        "-c",
        "core.quotePath=false",
        "log",
        "--max-count=2000",
        "--no-ext-diff",
        "--no-textconv",
        "--no-decorate",
        "--format=%x1e%H%x00%an%x00%aI%x00%B%x00",
        "--name-only",
        "HEAD",
        "--",
    ]
    with subprocess.Popen(
        command,
        env=env,
        stdin=subprocess.DEVNULL,
        stdout=subprocess.PIPE,
        stderr=subprocess.DEVNULL,
        creationflags=0x08000000 if os.name == "nt" else 0,
    ) as process:
        timer = threading.Timer(30, process.kill)
        timer.start()
        try:
            assert process.stdout
            output = process.stdout.read(16 * 1024 * 1024 + 1)
            if len(output) > 16 * 1024 * 1024:
                process.kill()
                raise MemoryFormatError("This Git log exceeds 16 MiB.")
            if process.wait():
                raise MemoryFormatError(
                    "Choose the root of a trusted local Git repository with commits."
                )
            return output.decode("utf-8", errors="replace")
        finally:
            timer.cancel()


# Send image bytes over stdin. The script is constant and never sees a path.
_WINDOWS_OCR = r"""
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Runtime.WindowsRuntime
$null = [Windows.Media.Ocr.OcrEngine,Windows.Foundation,ContentType=WindowsRuntime]
$null = [Windows.Graphics.Imaging.BitmapDecoder,Windows.Foundation,ContentType=WindowsRuntime]
$null = [Windows.Storage.Streams.IRandomAccessStream,Windows.Foundation,ContentType=WindowsRuntime]
$converter = [System.WindowsRuntimeSystemExtensions].GetMethods() | Where-Object {
    $_.Name -eq 'AsTask' -and $_.IsGenericMethod -and $_.GetParameters().Count -eq 1 -and
    $_.GetParameters()[0].ParameterType.Name.StartsWith('IAsyncOperation' + [char]96)
} | Select-Object -First 1
function Wait-WindowsOperation($Operation, $Type) {
    $task = $converter.MakeGenericMethod($Type).Invoke($null, @($Operation))
    $task.GetAwaiter().GetResult()
}
$buffer = New-Object System.IO.MemoryStream
[Console]::OpenStandardInput().CopyTo($buffer)
$buffer.Position = 0
$stream = [System.IO.WindowsRuntimeStreamExtensions]::AsRandomAccessStream($buffer)
$decoder = Wait-WindowsOperation ([Windows.Graphics.Imaging.BitmapDecoder]::CreateAsync($stream)) ([Windows.Graphics.Imaging.BitmapDecoder])
$engine = [Windows.Media.Ocr.OcrEngine]::TryCreateFromUserProfileLanguages()
$max = [Windows.Media.Ocr.OcrEngine]::MaxImageDimension
if (!$engine -or $decoder.PixelWidth -gt $max -or $decoder.PixelHeight -gt $max) {exit 1}
$bitmap = Wait-WindowsOperation ($decoder.GetSoftwareBitmapAsync()) ([Windows.Graphics.Imaging.SoftwareBitmap])
$result = Wait-WindowsOperation ($engine.RecognizeAsync($bitmap)) ([Windows.Media.Ocr.OcrResult])
[Console]::OutputEncoding = [Text.Encoding]::UTF8
[Console]::Write(($result.Lines.Text -join [Environment]::NewLine))
"""


def ocr(raw: bytes) -> str:
    if not raw.startswith((b"\x89PNG\r\n\x1a\n", b"\xff\xd8\xff")):
        raise MemoryFormatError("Choose a PNG or JPEG.")
    tesseract = _executable("tesseract")
    commands = []
    if os.name == "nt":
        powershell = (
            Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
        )
        commands.append(
            [str(powershell), "-NoProfile", "-NonInteractive", "-Command", _WINDOWS_OCR]
        )
    if tesseract:
        commands.append([tesseract, "stdin", "stdout"])
    for command in commands:
        try:
            result = subprocess.run(
                command,
                input=raw,
                stdout=subprocess.PIPE,
                stderr=subprocess.DEVNULL,
                timeout=25,
                creationflags=0x08000000 if os.name == "nt" else 0,
            )
            text = result.stdout.decode("utf-8-sig").strip()
            if not result.returncode and text:
                return text
        except (OSError, subprocess.TimeoutExpired):
            continue
    raise MemoryFormatError(
        "No text recognized. Check image size, Windows OCR languages or Tesseract on PATH."
    )

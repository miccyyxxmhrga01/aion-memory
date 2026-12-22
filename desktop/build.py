"""Build a portable Aion app and a per-user installer on 64-bit Windows."""

import argparse
import hashlib
import os
import shutil
import subprocess
import sys
import urllib.request
from pathlib import Path
from zipfile import ZIP_DEFLATED, ZipFile

SOURCE = Path(__file__).resolve().parent
ROOT = SOURCE.parent
CACHE = ROOT / "build" / "desktop"
OUT = ROOT / "dist"
WEB = ROOT / "web"
SDK = CACHE / "sdk"
NET = SDK / "lib/net462"
CSC = Path(os.environ["WINDIR"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
REQUIREMENTS = [
    "model2vec-rs==0.6.1", "pypdf==7.4.2", "defusedxml==0.7.1",
    "quickjs-ng==0.18.0.2",
    "mcp==2.3.0", "filelock==3.32.7", "PyYAML==6.0.5", "pydantic==2.14.4",
    "httpx2==2.18.1", "starlette==1.10.0", "uvicorn==0.58.0",
]


def package(name: str, url: str, digest: str, dest: Path) -> None:
    archive = CACHE / name
    if not archive.is_file():
        urllib.request.urlretrieve(url, archive)
    if hashlib.sha256(archive.read_bytes()).hexdigest() != digest.lower():
        raise ValueError(f"Unexpected checksum for {archive}")
    with ZipFile(archive) as z:
        z.extractall(dest)


def compile_app(name: str, output: Path, *flags: str) -> None:
    subprocess.run([
        str(CSC), "/nologo", "/target:winexe", "/platform:x64", "/optimize+",
        f"/out:{output}", f"/win32icon:{SOURCE / 'Aion.ico'}",
        f"/win32manifest:{SOURCE / 'Aion.manifest'}", "/r:System.Windows.Forms.dll",
        "/r:System.Drawing.dll", *flags, str(SOURCE / (name + ".cs")),
    ], check=True)


def include(z: ZipFile, root: Path, prefix: str) -> None:
    for f in sorted(root.rglob("*")):
        relative = f.relative_to(root)
        if not f.is_file() or any(
            part in {"__pycache__", "Scripts", "bin", "tests", "test", "demos"}
            for part in relative.parts
        ):
            continue
        if f.suffix.lower() in {".pyc", ".pyo", ".chm", "._pth"}:
            continue
        z.write(f, prefix + "/" + relative.as_posix())


def build() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--use-built-web", action="store_true")
    args = parser.parse_args()
    if sys.version_info[:2] != (3, 13) or sys.maxsize <= 2**32:
        parser.error("Build with 64-bit Python 3.13.")
    CACHE.mkdir(exist_ok=True, parents=True)
    OUT.mkdir(exist_ok=True)
    if not args.use_built_web:
        npm = shutil.which("npm.cmd") or "npm.cmd"
        if not (WEB / "node_modules").is_dir():
            subprocess.run([npm, "ci"], cwd=WEB, check=True)
        subprocess.run([npm, "run", "build"], cwd=WEB, check=True)
    if not (WEB / "dist/index.html").is_file():
        parser.error("Build the web UI first.")

    package("webview2.zip",
            "https://api.nuget.org/v3-flatcontainer/microsoft.web.webview2/"
            "1.0.4402.50/microsoft.web.webview2.1.0.4402.50.nupkg",
            "CE932A5FC2E49A050839434EEC3D31F8FF0B7CB8E2FFCC79CB541B256F4B1F2B", SDK)
    package("python.zip",
            "https://www.python.org/ftp/python/3.13.7/python-3.13.7-embed-amd64.zip",
            "F6CCA216A359BE84797CABB54149CE5E062AFB16CC7567EB7FC51CACB2D86B65", CACHE / "py")
    deps = CACHE / "deps"
    marker = CACHE / "requirements.txt"
    requirements = "\n".join(REQUIREMENTS)
    if not marker.is_file() or marker.read_text() != requirements or not deps.is_dir():
        subprocess.run([
            sys.executable, "-m", "pip", "install", "--disable-pip-version-check", "--upgrade",
            "--no-compile", "--only-binary=:all:", "--target", str(deps), *REQUIREMENTS,
        ], check=True)
        marker.write_text(requirements)

    core = NET / "Microsoft.Web.WebView2.Core.dll"
    forms = NET / "Microsoft.Web.WebView2.WinForms.dll"
    compile_app("Aion", CACHE / "Aion.exe", "/r:System.Web.Extensions.dll",
                f"/r:{core}", f"/r:{forms}")
    portable = OUT / "Aion-Windows-x64.zip"
    with ZipFile(portable, "w", compression=ZIP_DEFLATED, compresslevel=4) as z:
        for file in (CACHE / "Aion.exe", core, forms, SDK / "runtimes/win-x64/native/WebView2Loader.dll"):
            z.write(file, file.name)
        for license_file in ("LICENSE.txt", "NOTICE.txt"):
            z.write(SDK / license_file, "licenses/WebView2-" + license_file)
        for font in ("inter", "jetbrains-mono", "space-grotesk"):
            z.write(WEB / "node_modules/@fontsource-variable" / font / "LICENSE",
                    f"licenses/{font}.txt")
        include(z, CACHE / "py", "runtime")
        z.writestr("runtime/python313._pth", "python313.zip\n.\nLib/site-packages\nimport site\n")
        include(z, deps, "runtime/Lib/site-packages")
        include(z, ROOT / "server/src/aion_memory", "runtime/Lib/site-packages/aion_memory")
        include(z, WEB / "dist", "ui")
        include(z, ROOT / "extension", "extension")
        # No vault directory, user configuration or note is bundled.
        z.write(ROOT / "vault/00_System/Aion cortex.png", "ui/cortex.png")
    setup = OUT / "Aion-Setup.exe"
    compile_app("Setup", setup, "/r:Microsoft.CSharp.dll", "/r:System.IO.Compression.dll",
                "/r:System.IO.Compression.FileSystem.dll", f"/resource:{portable},Aion.zip")
    print(f"Portable: {portable}\nInstaller: {setup}")


if __name__ == "__main__":
    build()

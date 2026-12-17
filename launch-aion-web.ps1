$ErrorActionPreference = "Stop"
$Root = Split-Path -Parent $MyInvocation.MyCommand.Path
$Python = Join-Path $Root ".venv\Scripts\python.exe"

if (-not (Test-Path $Python)) {
    Write-Error "Virtual environment not found at $Python. Follow README.md to install the Python environment first."
    exit 1
}

$Url = "http://127.0.0.1:8787"
Write-Host "Starting Aion Memory Web UI at $Url ..." -ForegroundColor Cyan

Start-Job -ScriptBlock {
    Start-Sleep -Milliseconds 1200
    Start-Process "http://127.0.0.1:8787"
} | Out-Null

Set-Location $Root
& $Python -m aion_memory.web --host 127.0.0.1 --port 8787

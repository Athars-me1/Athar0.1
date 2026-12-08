$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$WorkerRoot = Join-Path $ProjectRoot "workers\separator"
$DistRoot = Join-Path $WorkerRoot "dist"
$ReviewedTools = Join-Path $ProjectRoot "reviewed-tools"

Push-Location $WorkerRoot

try {
  if (-not (Get-Command python -ErrorAction SilentlyContinue)) {
    throw "Python is required to package the separator worker."
  }

  python -m venv .venv
  & ".\.venv\Scripts\python.exe" -m pip install --upgrade pip
  & ".\.venv\Scripts\python.exe" -m pip install -r requirements.lock

  & ".\.venv\Scripts\python.exe" -m PyInstaller `
    --onefile `
    --clean `
    --name separator-worker `
    separator_worker.py

  New-Item -ItemType Directory -Force -Path $ReviewedTools | Out-Null
  Copy-Item (Join-Path $DistRoot "separator-worker.exe") (Join-Path $ReviewedTools "separator-worker.exe") -Force

  $Hash = Get-FileHash (Join-Path $ReviewedTools "separator-worker.exe") -Algorithm SHA256
  Write-Host "separator-worker.exe: $($Hash.Hash)" -ForegroundColor Green
}
finally {
  Pop-Location
}

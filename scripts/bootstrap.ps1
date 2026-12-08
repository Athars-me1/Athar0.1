param([switch]$SkipRustCheck)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ProjectRoot = Split-Path -Parent $PSScriptRoot
Push-Location $ProjectRoot

try {
  foreach ($Command in @("node", "corepack", "cargo")) {
    if (-not (Get-Command $Command -ErrorAction SilentlyContinue)) {
      throw "$Command is required."
    }
  }

  corepack enable
  corepack prepare pnpm@10.24.0 --activate
  if (Test-Path "pnpm-lock.yaml") {
  pnpm install --frozen-lockfile
} else {
  pnpm install
}

  pnpm check

  if (-not $SkipRustCheck) {
    cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
    cargo test --manifest-path src-tauri/Cargo.toml
  }

  Write-Host ""
  Write-Host "Bootstrap completed." -ForegroundColor Green
  Write-Host "Run: pnpm dev"
}
finally {
  Pop-Location
}

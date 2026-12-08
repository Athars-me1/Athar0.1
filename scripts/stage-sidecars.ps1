param(
  [Parameter(Mandatory = $true)]
  [string]$ToolDirectory
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$TargetDirectory = Join-Path $ProjectRoot "src-tauri\binaries"
$TargetTriple = "x86_64-pc-windows-msvc"

$Files = @(
  @{ Source = "yt-dlp.exe"; Target = "yt-dlp-$TargetTriple.exe" },
  @{ Source = "ffmpeg.exe"; Target = "ffmpeg-$TargetTriple.exe" },
  @{ Source = "ffprobe.exe"; Target = "ffprobe-$TargetTriple.exe" },
  @{ Source = "separator-worker.exe"; Target = "separator-worker-$TargetTriple.exe" }
)

New-Item -ItemType Directory -Force -Path $TargetDirectory | Out-Null

foreach ($File in $Files) {
  $Source = Join-Path $ToolDirectory $File.Source
  if (-not (Test-Path $Source -PathType Leaf)) {
    throw "Missing sidecar: $Source"
  }

  $Target = Join-Path $TargetDirectory $File.Target
  Copy-Item $Source $Target -Force

  $Hash = Get-FileHash $Target -Algorithm SHA256
  Write-Host "$($File.Target): $($Hash.Hash)"
}

Write-Host ""
Write-Host "Sidecars staged." -ForegroundColor Green

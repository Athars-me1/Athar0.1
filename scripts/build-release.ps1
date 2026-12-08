param(
  [Parameter(Mandatory = $true)]
  [string]$ToolDirectory,

  [string]$CertificateThumbprint = "",

  [switch]$SkipSigning
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$Artifacts = Join-Path $ProjectRoot "artifacts"
$PortableRoot = Join-Path $Artifacts "ClipForge-Studio-Portable"

Push-Location $ProjectRoot

try {
  powershell -ExecutionPolicy Bypass -File ".\scripts\stage-sidecars.ps1" -ToolDirectory $ToolDirectory
  powershell -ExecutionPolicy Bypass -File ".\scripts\verify-release.ps1"

  pnpm install --frozen-lockfile
  pnpm check
  cargo test --manifest-path src-tauri/Cargo.toml --release
  pnpm tauri build --bundles nsis

  New-Item -ItemType Directory -Force -Path $Artifacts | Out-Null

  $NsisInstaller = Get-ChildItem ".\src-tauri\target\release\bundle\nsis\*.exe" |
    Sort-Object LastWriteTime -Descending |
    Select-Object -First 1

  if (-not $NsisInstaller) {
    throw "NSIS installer was not created."
  }

  Copy-Item $NsisInstaller.FullName (Join-Path $Artifacts $NsisInstaller.Name) -Force

  if (Test-Path $PortableRoot) {
    Remove-Item $PortableRoot -Recurse -Force
  }
  New-Item -ItemType Directory -Force -Path $PortableRoot | Out-Null

  $ReleaseExe = Join-Path $ProjectRoot "src-tauri\target\release\clipforge-studio.exe"
  if (-not (Test-Path $ReleaseExe -PathType Leaf)) {
    throw "Release executable was not created."
  }

  Copy-Item $ReleaseExe (Join-Path $PortableRoot "ClipForge Studio.exe") -Force

  foreach ($Name in @("yt-dlp.exe", "ffmpeg.exe", "ffprobe.exe", "separator-worker.exe")) {
    Copy-Item (Join-Path $ToolDirectory $Name) (Join-Path $PortableRoot $Name) -Force
  }

  New-Item -ItemType Directory -Force -Path (Join-Path $PortableRoot "models") | Out-Null
  Copy-Item ".\resources\models\manifest.json" (Join-Path $PortableRoot "models\manifest.json") -Force
  Copy-Item ".\resources\tools\manifest.json" (Join-Path $PortableRoot "tools-manifest.json") -Force

  foreach ($Model in Get-ChildItem ".\resources\models\*.onnx" -ErrorAction SilentlyContinue) {
    Copy-Item $Model.FullName (Join-Path $PortableRoot "models\$($Model.Name)") -Force
  }

  if (-not $SkipSigning) {
    if ([string]::IsNullOrWhiteSpace($CertificateThumbprint)) {
      throw "CertificateThumbprint is required unless -SkipSigning is passed."
    }
    $Signtool = Get-Command signtool -ErrorAction SilentlyContinue
    if (-not $Signtool) {
      throw "signtool.exe was not found on PATH."
    }
    $Targets = @(
      (Join-Path $Artifacts $NsisInstaller.Name),
      (Join-Path $PortableRoot "ClipForge Studio.exe")
    )
    foreach ($Target in $Targets) {
      & $Signtool.Source sign /fd SHA256 /sha1 $CertificateThumbprint /tr "http://timestamp.digicert.com" /td SHA256 $Target
      if ($LASTEXITCODE -ne 0) {
        throw "Code signing failed for $Target"
      }
    }
  }

  $PortableZip = Join-Path $Artifacts "ClipForge-Studio-Portable.zip"
  if (Test-Path $PortableZip) {
    Remove-Item $PortableZip -Force
  }
  Compress-Archive -Path "$PortableRoot\*" -DestinationPath $PortableZip -CompressionLevel Optimal

  $HashFiles = Get-ChildItem $Artifacts -File | Where-Object { $_.Extension -in @(".exe", ".zip") }
  $Sums = foreach ($File in $HashFiles) {
    $Hash = (Get-FileHash $File.FullName -Algorithm SHA256).Hash.ToLowerInvariant()
    "$Hash  $($File.Name)"
  }
  $Sums | Set-Content -Encoding UTF8 (Join-Path $Artifacts "SHA256SUMS.txt")

  Write-Host ""
  Write-Host "Release build completed in $Artifacts" -ForegroundColor Green
}
finally {
  Pop-Location
}

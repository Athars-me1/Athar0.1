param(
  [Parameter(Mandatory = $true)]
  [string]$ToolDirectory,

  [Parameter(Mandatory = $true)]
  [string]$YtDlpVersion,

  [Parameter(Mandatory = $true)]
  [string]$FfmpegVersion,

  [Parameter(Mandatory = $true)]
  [string]$SeparatorVersion
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ManifestPath = Join-Path $ProjectRoot "resources\tools\manifest.json"

function ToolItem($Id, $Filename, $Version) {
  $Path = Join-Path $ToolDirectory $Filename
  if (-not (Test-Path $Path -PathType Leaf)) {
    throw "Missing tool: $Path"
  }

  $Item = Get-Item $Path
  $Hash = Get-FileHash $Path -Algorithm SHA256

  [ordered]@{
    id = $Id
    filename = $Filename
    version = $Version
    sizeBytes = $Item.Length
    sha256 = $Hash.Hash.ToLowerInvariant()
  }
}

$Manifest = [ordered]@{
  version = "2026-12-08.v1"
  pinned = $true
  tools = @(
    (ToolItem "yt_dlp" "yt-dlp.exe" $YtDlpVersion)
    (ToolItem "ffmpeg" "ffmpeg.exe" $FfmpegVersion)
    (ToolItem "ffprobe" "ffprobe.exe" $FfmpegVersion)
    (ToolItem "separator_worker" "separator-worker.exe" $SeparatorVersion)
  )
}

$Manifest | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 $ManifestPath
Write-Host "Tool manifest pinned: $ManifestPath" -ForegroundColor Green

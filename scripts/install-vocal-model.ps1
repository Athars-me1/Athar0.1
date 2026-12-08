param(
  [Parameter(Mandatory = $true)]
  [ValidateSet("safe", "balanced", "hq_slow")]
  [string]$Profile,

  [Parameter(Mandatory = $true)]
  [string]$ModelFile
)

$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ModelsRoot = Join-Path $ProjectRoot "resources\models"
$ManifestPath = Join-Path $ModelsRoot "manifest.json"

if (-not (Test-Path $ModelFile -PathType Leaf)) {
  throw "Model file not found: $ModelFile"
}

$Id = switch ($Profile) {
  "safe" { "mdx-vocals-light" }
  "balanced" { "mdx-vocals-balanced" }
  "hq_slow" { "mdx-vocals-hq" }
}

New-Item -ItemType Directory -Force -Path $ModelsRoot | Out-Null
$Destination = Join-Path $ModelsRoot "$Id.onnx"
Copy-Item $ModelFile $Destination -Force

$Item = Get-Item $Destination
$Hash = Get-FileHash $Destination -Algorithm SHA256

$Manifest = Get-Content $ManifestPath -Raw | ConvertFrom-Json
foreach ($Model in $Manifest.models) {
  if ($Model.id -eq $Id) {
    $Model.sizeBytes = $Item.Length
    $Model.sha256 = $Hash.Hash.ToLowerInvariant()
  }
}

$Manifest.pinned = $true
$Manifest | ConvertTo-Json -Depth 8 | Set-Content -Encoding UTF8 $ManifestPath

Write-Host "Installed $Id model." -ForegroundColor Green
Write-Host $Hash.Hash

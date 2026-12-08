$ErrorActionPreference = "Stop"
Set-StrictMode -Version Latest

$ProjectRoot = Split-Path -Parent $PSScriptRoot
$ToolsManifestPath = Join-Path $ProjectRoot "resources\tools\manifest.json"
$ModelsManifestPath = Join-Path $ProjectRoot "resources\models\manifest.json"

function Assert-PinnedManifest($Path, $ArrayName) {
  if (-not (Test-Path $Path -PathType Leaf)) {
    throw "Missing manifest: $Path"
  }

  $Manifest = Get-Content $Path -Raw | ConvertFrom-Json
  if ($Manifest.pinned -ne $true) {
    throw "Manifest is not pinned for release: $Path"
  }

  foreach ($Item in $Manifest.$ArrayName) {
    if ([string]::IsNullOrWhiteSpace($Item.version) -and $ArrayName -eq "tools") {
      throw "Missing version for $($Item.id)"
    }
    if ($null -eq $Item.sizeBytes -or $Item.sizeBytes -le 0) {
      throw "Missing sizeBytes for $($Item.id)"
    }
    if ([string]::IsNullOrWhiteSpace($Item.sha256)) {
      throw "Missing sha256 for $($Item.id)"
    }
  }
}

Assert-PinnedManifest $ToolsManifestPath "tools"
Assert-PinnedManifest $ModelsManifestPath "models"

if (-not (Test-Path (Join-Path $ProjectRoot "workers\separator\requirements.lock") -PathType Leaf)) {
  throw "Missing workers\separator\requirements.lock"
}

Write-Host "Release verification passed." -ForegroundColor Green

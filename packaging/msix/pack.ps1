# Build the Microsoft Store .msix + .msixupload for crewdiary.
# Runs on a Windows machine / windows-latest GitHub runner (needs the
# Windows SDK: MakeAppx.exe). Tauri has no MSIX target, so: build the raw
# exe with --no-bundle, stage exe + manifest + assets, MakeAppx pack.
# The package is UNSIGNED on purpose: the Store signs what it publishes.
#
# Required environment (from Partner Center > Product identity, set as
# GitHub repo variables — they are identifiers, not secrets):
#   MS_STORE_IDENTITY_NAME, MS_STORE_PUBLISHER, MS_STORE_PUBLISHER_DISPLAY_NAME
param(
  [string]$Exe = "src-tauri/target/release/crewdiary-app.exe",
  [string]$OutDir = "dist-msix"
)
$ErrorActionPreference = "Stop"

foreach ($v in "MS_STORE_IDENTITY_NAME","MS_STORE_PUBLISHER","MS_STORE_PUBLISHER_DISPLAY_NAME") {
  if (-not (Get-Item "env:$v" -ErrorAction SilentlyContinue)) {
    throw "Missing $v — copy it from Partner Center > Product identity and set it as a repo variable."
  }
}
if (-not (Test-Path $Exe)) { throw "Exe not found: $Exe (build first: cargo tauri build --no-bundle)" }

$version = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
$storeVersion = "$version.0"   # Store reserves the 4th part; keep it 0.

$stage = Join-Path $OutDir "layout"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $Exe (Join-Path $stage "crewdiary-app.exe")
Copy-Item packaging/msix/Assets (Join-Path $stage "Assets") -Recurse

$manifest = Get-Content packaging/msix/AppxManifest.xml -Raw
$manifest = $manifest.Replace("__IDENTITY_NAME__", $env:MS_STORE_IDENTITY_NAME)
$manifest = $manifest.Replace("__PUBLISHER__", $env:MS_STORE_PUBLISHER)
$manifest = $manifest.Replace("__PUBLISHER_DISPLAY_NAME__", $env:MS_STORE_PUBLISHER_DISPLAY_NAME)
$manifest = $manifest.Replace("__VERSION__", $storeVersion)
Set-Content (Join-Path $stage "AppxManifest.xml") $manifest -Encoding utf8

$makeAppx = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\MakeAppx.exe" |
  Sort-Object FullName -Descending | Select-Object -First 1
if (-not $makeAppx) { throw "MakeAppx.exe not found — install the Windows 10/11 SDK." }

$msix = Join-Path $OutDir "crewdiary-$version-x64.msix"
& $makeAppx.FullName pack /d $stage /p $msix /o
if ($LASTEXITCODE -ne 0) { throw "MakeAppx failed ($LASTEXITCODE)" }

# .msixupload is just a zip containing the .msix — what Partner Center takes.
$upload = Join-Path $OutDir "crewdiary-$version-x64.msixupload"
Compress-Archive -Path $msix -DestinationPath $upload -Force
Write-Host "Built $msix and $upload (unsigned — Store signs on publish)."

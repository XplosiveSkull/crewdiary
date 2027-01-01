# crewdiary installer (Windows): copies exe + Start Menu shortcut
$ErrorActionPreference = "Stop"
$dest = "$env:LOCALAPPDATA\crewdiary"; New-Item -ItemType Directory -Force $dest | Out-Null
if (Test-Path "$PSScriptRoot\crewdiary.exe") {
  Copy-Item "$PSScriptRoot\crewdiary.exe" $dest -Force
} else {
  # Download mode: fetch the latest ready-made release and verify its
  # SHA-256 checksum before extracting anything.
  $asset = "crewdiary-windows-x86_64.zip"
  $base = "https://github.com/XplosiveSkull/crewdiary/releases/latest/download"
  $zip = Join-Path $env:TEMP $asset
  $sumFile = "$zip.sha256"
  Invoke-WebRequest "$base/$asset" -OutFile $zip
  Invoke-WebRequest "$base/$asset.sha256" -OutFile $sumFile
  $expected = ((Get-Content $sumFile -Raw).Trim() -split '\s+')[0].ToLowerInvariant()
  $actual = (Get-FileHash -Algorithm SHA256 $zip).Hash.ToLowerInvariant()
  if (-not $expected -or $expected -ne $actual) {
    Remove-Item $zip, $sumFile -Force -ErrorAction SilentlyContinue
    throw "Checksum mismatch for $asset - refusing to install.`n  expected: $expected`n  actual:   $actual"
  }
  Write-Host "Checksum verified: $asset"
  Expand-Archive -Force $zip $dest
  Remove-Item $zip, $sumFile -Force -ErrorAction SilentlyContinue
}
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\crewdiary.lnk")
$sc.TargetPath = "$dest\crewdiary.exe"; $sc.Arguments = "app"; $sc.Save()
Write-Host "Installed. Next: $dest\crewdiary.exe setup  (connect your crew)"

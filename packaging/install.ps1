# crewdiary installer (Windows): copies exe + Start Menu shortcut
$dest = "$env:LOCALAPPDATA\crewdiary"; New-Item -ItemType Directory -Force $dest | Out-Null
if (Test-Path "$PSScriptRoot\crewdiary.exe") {
  Copy-Item "$PSScriptRoot\crewdiary.exe" $dest -Force
} else {
  $zip = Join-Path $env:TEMP "crewdiary-windows-x86_64.zip"
  Invoke-WebRequest "https://github.com/XplosiveSkull/crewdiary/releases/latest/download/crewdiary-windows-x86_64.zip" -OutFile $zip
  Expand-Archive -Force $zip $dest
}
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\crewdiary.lnk")
$sc.TargetPath = "$dest\crewdiary.exe"; $sc.Arguments = "app"; $sc.Save()
Write-Host "Installed. Next: $dest\crewdiary.exe setup  (connect your crew)"

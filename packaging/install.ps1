# crewdiary installer (Windows): copies exe + Start Menu shortcut
$dest = "$env:LOCALAPPDATA\crewdiary"; New-Item -ItemType Directory -Force $dest | Out-Null
Copy-Item "$PSScriptRoot\crewdiary.exe" $dest -Force
$ws = New-Object -ComObject WScript.Shell
$sc = $ws.CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\crewdiary.lnk")
$sc.TargetPath = "$dest\crewdiary.exe"; $sc.Arguments = "app"; $sc.Save()
Write-Host "Installed. Open crewdiary from the Start Menu, or run: $dest\crewdiary.exe app"

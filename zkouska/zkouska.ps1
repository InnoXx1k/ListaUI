. ./zkouska/lib.ps1
Shot 0
Start-Process notepad; Start-Sleep 3
$p = Start-Process ./target/release/ListaUI.exe -PassThru; Start-Sleep 8
Write-Host "running: $(-not $p.HasExited)"
Shot 1
Move ($w/2) ($h-1); Shot 2
Click ($w/2) ($h-24) -right; Shot 3
Get-Content "$env:APPDATA/ListaUI/settings.json"
Get-Process | Where-Object MainWindowTitle | ForEach-Object { Write-Host $_.ProcessName $_.MainWindowTitle }

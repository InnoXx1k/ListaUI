. ./zkouska/lib.ps1
function Tap($k) { Down $k; Up $k }
function Front { $h=[U]::GetForegroundWindow(); $s=New-Object Text.StringBuilder 200; [U]::GetClassNameW($h,$s,200)|Out-Null; "$s $((Get-Process | ? MainWindowHandle -eq $h).ProcessName)" }
# Does Windows show its indicator again after we hid it?
Tap 0xAE; Start-Sleep -m 700; Write-Host "A $([U]::All('XamlExplorerHostIslandWindow'))"
$x=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,'XamlExplorerHostIslandWindow',$null); [U]::ShowWindow($x,0)|Out-Null
Start-Sleep 1; Write-Host "B $([U]::All('XamlExplorerHostIslandWindow'))"
Start-Sleep 3; Tap 0xAE; Start-Sleep -m 700; Write-Host "C $([U]::All('XamlExplorerHostIslandWindow'))"
Start-Sleep 3
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null
'{"theme":"Dark","autohide":false,"desktop":[{"kind":"Calendar","position":null,"size":null},{"kind":"Music","position":null,"size":null}]}' | Set-Content "$dir/settings.json"
$n = Start-Process notepad -PassThru; $m = Start-Process mspaint -PassThru; Start-Sleep 4
$p = Start-Process ./target/release/ListaUI.exe -PassThru; Start-Sleep 8
Write-Host "running $(-not $p.HasExited) work $([U]::Work())"
$win = Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.ProcessName -match 'notepad|mspaint' }
foreach ($q in $win) { [U]::ShowWindow($q.MainWindowHandle, 1)|Out-Null; [U]::MoveWindow($q.MainWindowHandle, 100, 60, 600, 468, $true)|Out-Null }
Point 551 744; Start-Sleep -m 900; Shot 01-nahled
Point 551 650; Start-Sleep -m 700; Shot 02-nahled-drzi
Point 200 300; Start-Sleep 1; Shot 03-nahled-pryc
Down 0x12; Tap 9; Start-Sleep -m 900; Shot 04-alttab; Tap 9; Start-Sleep -m 500; Shot 05-alttab2; Up 0x12; Start-Sleep -m 800; Write-Host "front $(Front)"
Down 0x12; Tap 9; Up 0x12; Start-Sleep -m 800; Write-Host "front $(Front)"
Down 0x12; Tap 9; Start-Sleep -m 300; Tap 27; Start-Sleep -m 300; Shot 06-zruseno; Up 0x12; Write-Host "front $(Front)"
Tap 0x5B; Start-Sleep 2; Shot 07-start
Tap 27; Start-Sleep -m 500
Click 700 744 -right; Shot 08-nabidka-listy
Tap 27; Start-Sleep -m 500; Shot 09-lista
Write-Host "running $(-not $p.HasExited) work $([U]::Work())"
Get-Content "$dir/settings.json" -Raw

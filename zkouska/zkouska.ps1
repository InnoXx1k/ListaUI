. ./zkouska/lib.ps1
Shot 0
Write-Host "work $([U]::Work()) state $([U]::State())"
Write-Host ([U]::All('XamlExplorerHostIslandWindow'))
Down 0xAE; Up 0xAE; Start-Sleep 1; Shot 0b
Write-Host ([U]::All('XamlExplorerHostIslandWindow'))
Write-Host ([U]::All('Shell_TrayWnd'))
$n = Start-Process notepad -PassThru; $m = Start-Process mspaint -PassThru; Start-Sleep 5
$p = Start-Process ./target/release/ListaUI.exe -PassThru; Start-Sleep 8
Write-Host "running: $(-not $p.HasExited)"
$win = Get-Process | Where-Object { $_.MainWindowHandle -ne 0 -and $_.ProcessName -match 'notepad|mspaint' }
$i = 0
foreach ($x in $win) { if ($i++ -eq 0) { [U]::ShowWindow($x.MainWindowHandle, 3) } else { [U]::ShowWindow($x.MainWindowHandle, 1); [U]::MoveWindow($x.MainWindowHandle, 300, 300, 600, 468, $true) } }
function Rects($t) { Write-Host "$t work $([U]::Work()) state $([U]::State())"; foreach ($x in $win) { Write-Host "  $($x.ProcessName) $([U]::Rect($x.MainWindowHandle))" } }
Start-Sleep 1; Rects 'hiding'; Shot 1
Point ($w/2) ($h-1); Shot 2
[U]::AutoHide($false); Start-Sleep 3; Rects 'docked'; Shot 3
Click ($w/2) ($h-24) -right; Shot 4
Get-Content "$env:APPDATA/ListaUI/settings.json"

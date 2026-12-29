. ./zkouska/lib.ps1
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null
$dir=(Resolve-Path $dir).Path
function Start-Bar($json) { $json | Set-Content "$dir/settings.json"; $script:p = Start-Process ./target/release/ListaUI.exe -PassThru }
function Stop-Bar { $b=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"ListaBar",$null); [M]::SendMessageW($b,16,0,0)|Out-Null; Start-Sleep 2; Write-Host "ended $($p.HasExited)" }
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M { [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); }
"@
function Cpu($t) { $p.Refresh(); $a=$p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 5; $p.Refresh(); Write-Host "$t CPU ms/s $([int](($p.TotalProcessorTime.TotalMilliseconds-$a)/5)) memory MB $([int]($p.PrivateMemorySize64/1MB))" }
function Settings { Get-Content "$dir/settings.json" -Raw | ConvertFrom-Json }
function Type-Text($s) { [System.Windows.Forms.SendKeys]::SendWait($s); Start-Sleep -m 700 }
Start-Bar '{"theme":"Dark","language":"Czech","took_pins":true,"live":"Snow","motif":"Village","variant":5,"time_of_day":true,"autohide":false,"desktop":[{"kind":"Clock","position":null},{"kind":"Notes","position":null},{"kind":"Countdown","position":null},{"kind":"Visualizer","position":null}]}'
Start-Sleep 4; Shot 01-aktualizace; Start-Sleep 5
Write-Host "running $(-not $p.HasExited) work $([U]::Work())"
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }; Start-Sleep 1
$d=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"#32770","System Properties"); if ($d -ne 0) { Click 675 486 }; Start-Sleep 1; Shot 02-plocha
Cpu 'snow'
Click 120 120 -right; Shot 03-nabidka-widgetu; Tap 27
$n = Start-Process notepad -PassThru; Start-Sleep 2; $c = Start-Process mspaint -PassThru -EA 0; $e = Start-Process explorer "C:\Windows\Media"; Start-Sleep 4; Shot 04-okna
Cpu 'windows'
Click 860 744; Shot 05-klik860
Tap 27; Start-Sleep -m 400
Tap 0x5B; Start-Sleep 1; Type-Text "100 eur"; Start-Sleep 2; Shot 06-kurz; Tap 27; Start-Sleep -m 500
Tap 0x5B; Start-Sleep 1; Type-Text "15 {%} z 200"; Shot 07-pocty; Tap 27; Start-Sleep -m 500
Drag 560 744 500 744 08-tah
(Settings).bar_order -join ' '; (Settings).bar_pins | % { Write-Host "pin $($_.name)" }
Click 1022 744; Start-Sleep 1; Shot 09-roh
Click 1022 744; Start-Sleep 1; Shot 10-roh-zpet
Click 480 744 -right; Shot 11-start-menu; Tap 27
Click 40 744 -right; Shot 12-statistiky; Tap 27
Down 0x5B; Tap 0x31; Up 0x5B; Start-Sleep 1; Shot 13-win1
Stop-Bar; Write-Host "work $([U]::Work())"
Start-Bar '{"theme":"Light","language":"English","took_pins":true,"guide_seen":true,"version":"0.0.7","edge":"Left","autohide":false}'
Start-Sleep 7; Write-Host "left work $([U]::Work())"; Shot 14-vlevo
Click 24 20; Shot 15-klik; Tap 27
Stop-Bar; Write-Host "work $([U]::Work())"; Shot 16-konec

. ./zkouska/lib.ps1
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null
$dir=(Resolve-Path $dir).Path
function Start-Bar($json) { $json | Set-Content "$dir/settings.json"; $script:p = Start-Process ./target/release/ListaUI.exe -PassThru }
function Stop-Bar { $b=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"ListaBar",[NullString]::Value); Write-Host "bar $b"; [M]::SendMessageW($b,16,0,0)|Out-Null; Start-Sleep 2; Write-Host "ended $($p.HasExited)" }
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M { [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); }
"@
function Cpu($t) { $p.Refresh(); $a=$p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 5; $p.Refresh(); Write-Host "$t CPU ms/s $([int](($p.TotalProcessorTime.TotalMilliseconds-$a)/5)) memory MB $([int]($p.PrivateMemorySize64/1MB))" }
function Settings { Get-Content "$dir/settings.json" -Raw | ConvertFrom-Json }
function Type-Text($s) { [System.Windows.Forms.SendKeys]::SendWait($s); Start-Sleep -m 700 }

function Shut($title) { $d=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"#32770",$title); if ($d -ne 0) { [M]::SendMessageW($d,16,0,0)|Out-Null; Start-Sleep -m 500 } }
Shut "Performance Options"; Shut "System Properties"
Start-Bar '{"theme":"Dark","language":"Czech","took_pins":true,"version":"0.0.7","live":"Snow","autohide":false,"desktop":[{"kind":"Clock","position":null},{"kind":"Notes","position":null},{"kind":"Countdown","position":null},{"kind":"Visualizer","position":null}]}'
Start-Sleep 7; Shut "Performance Options"; Shut "System Properties"
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }; Start-Sleep 2; Shot 02-snih
Cpu 'snow'
Click 420 100 -right; Shot 03-nabidka-widgetu; Tap 27
Click 922 744; Start-Sleep 1; Shot 04-rychle
Click 841 528; Shot 05-promitat; Click 735 528; Start-Sleep 1; Shot 06-nerusit; Click 735 528; Tap 27; Tap 27
$n = Start-Process notepad -PassThru; $e = Start-Process explorer "C:\Windows\Media"; Start-Sleep 5; Shot 07-okna
Drag 440 744 520 744 08-tah
$s=New-Object -ComObject Shell.Application; $s.Windows() | % { [U]::MoveWindow([IntPtr]$_.HWND,100,50,800,550,$true)|Out-Null; [U]::SetForegroundWindow([IntPtr]$_.HWND)|Out-Null }; Start-Sleep 1
Drag 420 300 860 744 09-policka
Start-Sleep 1; Get-ChildItem $dir | % { Write-Host $_.Name }
Stop-Bar; Write-Host "work $([U]::Work())"
Start-Bar '{"theme":"Light","language":"English","took_pins":true,"guide_seen":true,"version":"0.0.7","edge":"Left","live":"Fireflies","time_of_day":true,"autohide":false}'
Start-Sleep 7; Write-Host "left work $([U]::Work())"; Shot 14-vlevo
Click 24 400 -right; Shot 15-nabidka; Tap 27
Stop-Bar; Write-Host "work $([U]::Work()) state $([U]::State())"; Shot 16-konec

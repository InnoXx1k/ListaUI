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
New-Item -ItemType Directory -Force C:\t | Out-Null; "ahoj z policky" | Set-Content C:\t\ahoj.txt
$n = Start-Process notepad -PassThru; Start-Sleep 2; [U]::MoveWindow($n.MainWindowHandle,600,60,400,300,$true)|Out-Null
$e = Start-Process explorer "C:\t"; Start-Sleep 4
$s=New-Object -ComObject Shell.Application; $s.Windows() | % { [U]::MoveWindow([IntPtr]$_.HWND,20,50,560,500,$true)|Out-Null; [U]::SetForegroundWindow([IntPtr]$_.HWND)|Out-Null }; Start-Sleep 1; Shot 07-okna
function File($x,$y,$name) { Drag 222 236 $x $y $name }
File 880 744 09-policka; Shot 09-potom; Get-ChildItem $dir | % { Write-Host $_.Name; }; Get-Content "$dir/shelf.json" -EA 0
File 555 744 10-na-ikonu; Start-Sleep 1; Shot 10-potom
Stop-Bar; Write-Host "work $([U]::Work()) state $([U]::State())"

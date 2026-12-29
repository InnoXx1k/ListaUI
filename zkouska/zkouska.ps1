. ./zkouska/lib.ps1
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null
$dir=(Resolve-Path $dir).Path
function Start-Bar($json) { $json | Set-Content "$dir/settings.json"; $script:p = Start-Process ./target/release/ListaUI.exe -PassThru }
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class M { [DllImport("user32.dll")] public static extern IntPtr SendMessageW(IntPtr h, uint m, IntPtr w, IntPtr l); }
"@
function Stop-Bar { $b=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"ListaBar",[NullString]::Value); [M]::SendMessageW($b,16,0,0)|Out-Null; Start-Sleep 2 }
function Settings { Get-Content "$dir/settings.json" -Raw | ConvertFrom-Json }
function State($t) { $s=Settings; Write-Host "$t quiet=$($s.windows_quiet) until=$($s.quiet_until) seen=$($s.seen_until) size=$($s.bar_size) processes=$(@(Get-Process ListaUI -EA 0).Count)" }
function Shut($title) { $d=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"#32770",$title); if ($d -ne 0) { [M]::SendMessageW($d,16,0,0)|Out-Null; Start-Sleep -m 500 } }
Shut "Performance Options"; Shut "System Properties"


New-Item -ItemType Directory -Force C:\t | Out-Null
$b=New-Object Drawing.Bitmap 600,400; $g=[Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Coral); $g.FillEllipse([Drawing.Brushes]::White,200,100,200,200); $b.Save("C:\t\a-obrazek.png"); $g.Dispose(); $b.Dispose()
"Prvni radek`nDruhy radek" | Set-Content C:\t\b-text.txt
"kos" | Set-Content C:\t\kos.txt
Add-Type -AssemblyName Microsoft.VisualBasic
[Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile("C:\t\kos.txt",'OnlyErrorDialogs','SendToRecycleBin')
$old="$env:USERPROFILE\Downloads\stary.txt"; "x" | Set-Content $old; (Get-Item $old).LastWriteTime=(Get-Date).AddDays(-90)
function Front($title) { $f=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,[NullString]::Value,$title); [U]::ShowWindow($f,9)|Out-Null; Tap 18; [U]::SetForegroundWindow($f)|Out-Null; Start-Sleep 1; $f }
function Keys($k) { [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -m 700 }
function Say($t) { $s=Settings; Write-Host "$t profile=$($s.profile) theme=$($s.theme) layouts=$($s.layouts.Count) alive=$(-not $script:p.HasExited)" }
@'
[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]|Out-Null
[Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom.XmlDocument,ContentType=WindowsRuntime]|Out-Null
$x=New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>Jana</text><text>Prijdes dnes na obed?</text></binding></visual></toast>")
$t=New-Object Windows.UI.Notifications.ToastNotification $x
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($t)
'@ | Set-Content C:\toast.ps1
function Toast { powershell.exe -NoProfile -File C:\toast.ps1 }

Start-Bar '{"theme":"Light","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","news":1,"autohide":false,"overlay":true,"tiles":["ScreenTime","Bin","Battery"],"bar_pins":[{"name":"Poznamky","path":"C:\\Windows\\System32\\notepad.exe"}],"profiles":[{"name":"Work","content":null},{"name":"Gaming","content":null,"full_screen":true}]}'
Start-Sleep 8; Shut "Performance Options"; Shut "System Properties"
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
Start-Sleep 2; Shot 01-zaklad; Say "start"


Start-Process explorer C:\t; Start-Sleep 4; Click 353 250; Shot 02-pruzkumnik
Tap 32; Start-Sleep 2; Shot 03-nahled; Tap 40; Start-Sleep 1; Shot 04-dalsi; Tap 32; Start-Sleep 1; Shot 05-zavreno
$e=[U]::GetForegroundWindow(); [M]::SendMessageW($e,16,0,0)|Out-Null

Toast; Start-Sleep 2; Shot 10-oznameni; Click 172 744; Start-Sleep 1; Shot 11-klik-oznameni; Tap 27; Start-Sleep 5
Tap 91; Start-Sleep 1; Keys "pripomen mi za 1 min caj"; Start-Sleep 1; Shot 14-pripominka; Keys "{ENTER}"; $start=Get-Date; Start-Sleep 1; Shot 14-potom; Tap 27
$d=Start-Process powershell.exe "-NoProfile -File zkouska/prubeh.ps1" -PassThru -WindowStyle Hidden; Start-Sleep 7; Shot 20-stahovani; Stop-Process $d.Id

$n=Start-Process notepad -PassThru; Start-Sleep 3; $f=[U]::GetForegroundWindow(); [U]::MoveWindow($f,200,100,500,300,$true)|Out-Null; Start-Sleep 1
Drag 400 112 172 740 21-okno
Write-Host "window $([U]::Rect($f))"
Click 838 744; Start-Sleep 1; Shot 22-kos; Click 838 640; Start-Sleep 1; Shot 23-stazene; Tap 27; Start-Sleep 1
Click 806 744; Start-Sleep 1; Shot 24-cas; Tap 27; Start-Sleep 1
Click 256 718; Start-Sleep -m 300; Shot 25-liska; Click 256 718 -right; Shot 26-liska-nabidka; Tap 27; Start-Sleep 1
while (((Get-Date)-$start).TotalSeconds -lt 58) { Start-Sleep 1 }
for ($i=0;$i -lt 3;$i++) { Start-Sleep 3; Shot "27-caj-$i" }
Click 300 744 -right; Click 280 554; Start-Sleep 1; Shot 28-rozlozeni; Tap 27; Start-Sleep 1
Click 300 744 -right; Click 280 654; Start-Sleep 1; Click 243 496; Start-Sleep 1
Click 481 392; Start-Sleep 1; Shot 29-rok
Click 300 744 -right; Click 280 654; Start-Sleep 1; Click 243 496; Start-Sleep 1; Click 481 349; Start-Sleep 3; Shot 30-ulozit
Keys "C:\t\vse.listazaloha{ENTER}"; Start-Sleep 2; Shot 31-ulozeno
Get-ChildItem C:\t, $dir | % { Write-Host "$($_.Name) $($_.Length)" }
Say "end"; Stop-Bar; State "end"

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

$k='HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
New-Item -Force $k | Out-Null; Set-ItemProperty $k Value Allow
$adv='HKCU:\Software\Microsoft\Windows\CurrentVersion\Explorer\Advanced'
Write-Host "icons only $((Get-ItemProperty $adv).IconsOnly)"; Set-ItemProperty $adv IconsOnly 0
Start-Bar '{"theme":"Light","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","news":1,"autohide":false,"overlay":true,"tiles":["ScreenTime","Bin","Battery"],"bar_pins":[{"name":"Poznamky","path":"C:\\Windows\\System32\\notepad.exe"}],"profiles":[{"name":"Work","content":null},{"name":"Gaming","content":null,"full_screen":true}]}'
Start-Sleep 8; Shut "Performance Options"; Shut "System Properties"
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
Start-Sleep 2; Shot 01-zaklad; Say "start"




function About { Click 400 744 -right; Click 440 654; Start-Sleep 1; Click 243 496; Start-Sleep 1 }

Start-Process notepad; Start-Sleep 3; $f=[U]::GetForegroundWindow(); [U]::MoveWindow($f,220,120,460,280,$true)|Out-Null; Start-Sleep 1
for ($i=0;$i -lt 5;$i++) {
Click 400 744 -right; Click 440 520; Start-Sleep 1; Tap 27; Start-Sleep 1; Shot "$i-a"
About; Shot "$i-b"; Click 481 349; Start-Sleep 3; Shot "$i-c"
Keys "C:\t\vse$i.listazaloha{ENTER}"; Start-Sleep 2; Tap 27; Start-Sleep 1
Write-Host "saved $i $(Test-Path C:\t\vse$i.listazaloha)" }
Stop-Bar; State "end"

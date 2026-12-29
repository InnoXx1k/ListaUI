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
@'
param($title,$text)
[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]|Out-Null
[Windows.Data.Xml.Dom.XmlDocument,Windows.Data.Xml.Dom.XmlDocument,ContentType=WindowsRuntime]|Out-Null
$x=New-Object Windows.Data.Xml.Dom.XmlDocument
$x.LoadXml("<toast><visual><binding template='ToastGeneric'><text>$title</text><text>$text</text></binding></visual></toast>")
$t=New-Object Windows.UI.Notifications.ToastNotification $x
[Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier('{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe').Show($t)
'@ | Set-Content C:\toast.ps1
function Toast($title,$text) { powershell.exe -NoProfile -File C:\toast.ps1 $title $text }
Shut "Performance Options"; Shut "System Properties"
$k='HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
New-Item -Force $k | Out-Null; Set-ItemProperty $k Value Allow
Toast "Windows" "pred spustenim"; Start-Sleep 2; Shot 01-windows
Start-Bar '{"theme":"Dark","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","autohide":false,"tiles":["Clipboard","Sound","Notifications"]}'
Start-Sleep 8; Shut "Performance Options"; Shut "System Properties"
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
State "started"
Toast "Ola" "Jdes dneska hrat? Mame volne misto v tymu a cekame jen na tebe, tak se ozvi"; Start-Sleep 2; Shot 02-nase
Toast "Petr" "Druha zprava"; Start-Sleep 2; Shot 03-dve
Click 850 640 -right; Shot 04-menu; Tap 27; Start-Sleep 1; Shot 04-potom; Start-Sleep 7; Shot 04-zmizelo
1..3 | % { Start-Process notepad; Start-Sleep 1 }; Start-Sleep 1; Shot 05-okna
Start-Sleep 1; for ($x=440; $x -le 620; $x+=10) { [U]::SetCursorPos($x,744)|Out-Null; Start-Sleep -m 40 }
Point 580 744; Start-Sleep 1; Shot 06-nahled
Click 580 744; Shot 07-klik; Click 580 744 -right; Shot 08-menu; Tap 27
Click 960 744; Shot 09-hodiny; State "clock"; Tap 27; Start-Sleep 1
Click 905 744; Start-Sleep 1; Shot 10-panel; Point 850 400; Start-Sleep 1; Shot 11-popisek; Tap 27
Click 300 744 -right; Shot 12-menu; Click 390 680; Start-Sleep 1; Shot 12-nastaveni; Click 330 242; Start-Sleep 1; Shot 12-lista
[System.Windows.Forms.SendKeys]::SendWait("zvuk"); Start-Sleep 1; Shot 12-hledani; Tap 27
Stop-Process -Id $p.Id -Force; Start-Sleep 8; State "after crash"; Shot 13-po-padu
Stop-Bar; State "after quitting"
Start-Sleep 3; Toast "Windows" "po ukonceni"; Start-Sleep 3; Shot 14-windows

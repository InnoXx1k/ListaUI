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
$n="$env:LOCALAPPDATA/Microsoft/Windows/Notifications"
function Probe($t) {
  $r=(Get-ItemProperty 'HKCU:/Software/Microsoft/Windows/CurrentVersion/Notifications/Settings' -EA 0)
  $f=Get-ChildItem $n -File -EA 0 | % { try { $h=[IO.File]::Open($_.FullName,'Open','Read','ReadWrite,Delete'); $q="$($_.Name)=$($h.Length)@$([IO.File]::GetLastWriteTime($_.FullName).ToString('HH:mm:ss.f'))"; $h.Close(); $q } catch { "$($_.Name) $($_.Exception.Message)" } }
  Write-Host "$t $(Get-Date -f HH:mm:ss.f) last=$($r.LastNotificationAddedTime) toasts=$($r.NOC_GLOBAL_SETTING_TOASTS_ENABLED) | $($f -join ' ')"
}
Get-ItemProperty 'HKCU:/Software/Microsoft/Windows/CurrentVersion/Notifications/Settings','HKCU:/Software/Microsoft/Windows/CurrentVersion/PushNotifications' -EA 0 | Out-String | Write-Host
Probe "0"; Toast "Windows" "jedna"; Start-Sleep 1; Probe "after toast"; Shot 01-windows; Start-Sleep 4; Probe "idle"
Toast "Windows" "dva"; Start-Sleep 1; Probe "after toast"
Start-Bar '{"theme":"Dark","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","autohide":false,"tiles":["Clipboard","Sound","Notifications"]}'
Start-Sleep 8; Probe "bar"; State "bar"
Toast "Ola" "tri"; Start-Sleep 1; Probe "after toast"; Start-Sleep 3; Probe "idle"; Shot 02-nase
Toast "Ola" "ctyri"; Start-Sleep 1; Probe "after toast"; Start-Sleep 6; Probe "idle"
Stop-Bar; Probe "quit"; Toast "Ola" "pet"; Start-Sleep 1; Probe "after toast"; Shot 03-windows

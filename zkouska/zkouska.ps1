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
Add-Type @"
using System; using System.Runtime.InteropServices;
[ComImport, Guid("6bff4732-81ec-4ffb-ae67-b6c1bc29631f"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IQ { void Get([MarshalAs(UnmanagedType.LPWStr)] out string p); void Set([MarshalAs(UnmanagedType.LPWStr)] string p); }
[ComImport, Guid("F53321FA-34F8-4B7F-B9A3-361877CB94CF")] class Q {}
public static class F {
  public static string Get() { try { string p; ((IQ)new Q()).Get(out p); return p; } catch (Exception e) { return e.Message; } }
  public static string Set(string p) { try { ((IQ)new Q()).Set(p); return "ok"; } catch (Exception e) { return e.Message; } }
}
"@
function Svc { $x=Get-CimInstance Win32_Service -Filter "Name like 'WpnUserService%'"; "$($x.State) $($x.ProcessId)" }
$since=Get-Date
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $PID } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
Write-Host "0 $([F]::Get()) $(Svc)"; Toast "W" "bez rusitelu"; Start-Sleep 3; Shot 01-zacatek
$i=2
foreach ($m in 'PriorityOnly','Unrestricted','AlarmsOnly','Unrestricted') {
  $r=[F]::Set("Microsoft.QuietHoursProfile.$m"); Start-Sleep 1; $a=Svc; Start-Sleep 5; Write-Host "$m set=$r $a -> $(Svc) now $([F]::Get())"
  Toast "W" $m; Start-Sleep 3; Shot "0$i-$m"; $i++
}
Write-Host ([U]::All("Windows.UI.Core.CoreWindow"))
Get-WinEvent -FilterHashtable @{LogName='Application';StartTime=$since;Level=1,2,3} -EA 0 | % { Write-Host "$($_.TimeCreated.ToString('HH:mm:ss')) $($_.ProviderName) $($_.Message.Substring(0,[Math]::Min(200,$_.Message.Length)))" }
Get-AppxPackage *ShellExperienceHost* | % { Write-Host "$($_.PackageFullName) $($_.Status)" }; Test-Path "$env:LOCALAPPDATA/Packages/Microsoft.Windows.ShellExperienceHost_cw5n1h2txyewy"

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



Add-Type @"
using System; using System.Runtime.InteropServices;
public static class D {
  [StructLayout(LayoutKind.Sequential, CharSet=CharSet.Unicode)] public struct DM { [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string n; public ushort sv, dv, size, extra; public uint fields; public int x, y; public uint o, fo; public short c, du, yr, tt, co; [MarshalAs(UnmanagedType.ByValTStr, SizeConst=32)] public string f; public ushort lp; public uint bpp, w, h, fl, hz; public uint a1,a2,a3,a4,a5,a6,a7,a8; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int ChangeDisplaySettingsW(ref DM d, uint f);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool EnumDisplaySettingsW(string n, int i, ref DM d);
  public static int Set(uint w, uint h) { DM d = new DM(); d.size = (ushort)Marshal.SizeOf(d); EnumDisplaySettingsW(null, -1, ref d); d.w = w; d.h = h; d.fields = 0x180000; return ChangeDisplaySettingsW(ref d, 0); }
}
"@
Write-Host "display $([D]::Set(1600,900))"; Start-Sleep 3
$desk=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"Progman",[NullString]::Value); $view=[U]::FindWindowExW($desk,[IntPtr]::Zero,"SHELLDLL_DefView",[NullString]::Value); [M]::SendMessageW($view,0x111,[IntPtr]0x7402,0)|Out-Null
$k='HKCU:\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\userNotificationListener'
New-Item -Force $k | Out-Null; Set-ItemProperty $k Value Allow
Get-Process | ? { $_.MainWindowHandle -ne 0 } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
$b=[Windows.Forms.SystemInformation]::VirtualScreen; Write-Host "$($b.Width)x$($b.Height) view $view"
function Key($c) { Down 17; Down 18; Tap $c; Up 18; Up 17; Start-Sleep 2 }

$note = Start-Process notepad -PassThru; Start-Sleep 3; $n = (Get-Process notepad | select -First 1).MainWindowHandle
[U]::ShowWindow($n, 9)|Out-Null; [U]::MoveWindow($n, 150, 60, 600, 420, $true)|Out-Null; Start-Sleep 1
$sc = '{"keys":{"control":true,"alt":true,"shift":false,"windows":false,"key":81},"does":"Quick"},{"keys":{"control":true,"alt":true,"shift":false,"windows":false,"key":83},"does":"Settings"},{"keys":{"control":true,"alt":true,"shift":false,"windows":false,"key":78},"does":"Notifications"}'
Start-Bar ('{"theme":"Dark","style":"Lista","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","news":2,"autohide":false,"shortcuts":['+$sc+'],"pinned":[{"name":"Registry","path":"C:\\Windows\\regedit.exe"},{"name":"Poznamky","path":"C:\\Windows\\System32\\notepad.exe"}],"desktop":[{"kind":"Clock","position":[40,80],"size":null},{"kind":"Calendar","position":[1200,120],"size":null}]}')
function Combo($c) { Down 17; Down 18; Tap $c; Up 18; Up 17; Start-Sleep 2 }
Start-Sleep 3; Shot w1; Down 91; Tap 68; Up 91; Start-Sleep 3; Shot w2; Start-Sleep 2; Down 91; Tap 68; Up 91; Start-Sleep 3; Shot w3
Combo 81; Tap 40; Tap 40; Tap 39; Start-Sleep 1; Shot k1; Tap 13; Start-Sleep 1; Shot k2; Tap 27; Start-Sleep 1
Combo 83; Tap 40; Tap 40; Tap 13; Start-Sleep 1; Shot k3; Tap 39; Tap 39; Tap 40; Tap 40; Start-Sleep 1; Shot k4; Tap 39; Tap 39; Start-Sleep 1; Shot k5; for ($i=0;$i -lt 6;$i++) { Tap 40 }; Start-Sleep 1; Shot k6; Tap 27; Tap 27; Start-Sleep 1
Tap 91; Start-Sleep 2; Tap 40; Start-Sleep 1; Shot s1; Click 524 363 -right; Tap 40; Start-Sleep 1; Shot s2; Tap 13; Start-Sleep 1; Shot s3; Click 616 333; Start-Sleep 1; Shot s4; Tap 27
Stop-Bar; State end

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

$note = Start-Process notepad -PassThru; Start-Sleep 3; $n = (Get-Process -Id $note.Id -EA 0).MainWindowHandle; if (!$n) { $n = (Get-Process notepad | select -First 1).MainWindowHandle }
[U]::ShowWindow($n, 9)|Out-Null; [U]::MoveWindow($n, 150, 60, 600, 420, $true)|Out-Null; Start-Sleep 1
Start-Bar '{"theme":"Dark","style":"Lista","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","news":2,"island":"Top","autohide":false,"desktop":[{"kind":"Clock","position":[40,80],"size":null},{"kind":"Calendar","position":[1200,120],"size":null},{"kind":"Music","position":[800,560],"size":null}]}'
Start-Sleep 4; Shot w1; Click 1290 140; Shot w2; Click 60 200; Shot w3
Down 91; Tap 68; Up 91; Start-Sleep 3; Shot w4; Down 91; Tap 68; Up 91; Start-Sleep 3; Shot w5
$note | Stop-Process -EA 0; Get-Process notepad -EA 0 | Stop-Process; Start-Sleep 3; Shot w6
$bytes = New-Object IO.MemoryStream; $o = New-Object IO.BinaryWriter $bytes; $n = 8000 * 5000
$o.Write([Text.Encoding]::ASCII.GetBytes("RIFF")); $o.Write([int](36+$n)); $o.Write([Text.Encoding]::ASCII.GetBytes("WAVEfmt ")); $o.Write([int]16); $o.Write([int16]1); $o.Write([int16]1); $o.Write([int]8000); $o.Write([int]8000); $o.Write([int16]1); $o.Write([int16]8); $o.Write([Text.Encoding]::ASCII.GetBytes("data")); $o.Write([int]$n)
$tone = New-Object byte[] $n; for ($i = 0; $i -lt 8000; $i++) { $tone[$i] = 128 + 60 * [Math]::Sin($i / 4) }; for ($i = 8000; $i -lt $n; $i *= 2) { [Array]::Copy($tone, 0, $tone, $i, [Math]::Min($i, $n - $i)) }
$o.Write($tone); New-Item -ItemType Directory -Force C:\m | Out-Null; [IO.File]::WriteAllBytes("C:\m\a.wav", $bytes.ToArray())
function Song($title, $artist, $at) { "<title>$title</title><audio id=a src=a.wav autoplay controls></audio><script>a.onloadedmetadata=()=>{a.currentTime=$at};navigator.mediaSession.metadata=new MediaMetadata({title:'$title',artist:'$artist'});for(const k of ['nexttrack','previoustrack'])navigator.mediaSession.setActionHandler(k,()=>{})</script>" }
Song "Northern Lights" "The Quiet Hours" 4000 | Set-Content C:\m\1.html; Song "How to build a treehouse" "Woodcraft Channel" 754 | Set-Content C:\m\2.html
$flags = "--autoplay-policy=no-user-gesture-required","--no-first-run","--no-default-browser-check","--allow-file-access-from-files","--window-size=700,400"
Start-Process "C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe" ($flags + "--user-data-dir=C:\m\e","--window-position=50,450","file:///C:/m/1.html"); Start-Sleep 8; Shot m1
Start-Process "C:\Program Files\Google\Chrome\Application\chrome.exe" ($flags + "--user-data-dir=C:\m\c","--window-position=760,250","file:///C:/m/2.html"); Start-Sleep 3; Shot m2; Start-Sleep 9; Shot m3
Point 800 1; Start-Sleep 2; Shot m4; Click 800 22; Start-Sleep 1; Shot m5; Tap 27; Click 400 850; Start-Sleep 9; Shot m6; Tap 179; Start-Sleep 2; Shot m7
Stop-Bar; State end

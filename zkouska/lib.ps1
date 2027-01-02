Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class U {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; public override string ToString() { return l + "," + t + "," + r + "," + b; } }
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out R r);
  [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int c);
  [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h, int x, int y, int w, int hh, bool p);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
  [DllImport("user32.dll")] public static extern int GetWindowLongW(IntPtr h, int i);
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowExW(IntPtr p, IntPtr a, string c, string n);
  [DllImport("user32.dll", EntryPoint="SystemParametersInfoW")] public static extern bool SPI(uint a, uint b, out R r, uint f);
  [StructLayout(LayoutKind.Sequential)] public struct AB { public int cb; public IntPtr h; public uint m, e; public R rc; public IntPtr l; }
  [DllImport("shell32.dll")] public static extern IntPtr SHAppBarMessage(uint m, ref AB d);
  public static string Rect(IntPtr h) { R r; GetWindowRect(h, out r); return r.ToString(); }
  public static string Work() { R r; SPI(48, 0, out r, 0); return r.ToString(); }
  public static void AutoHide(bool on) { AB d = new AB(); d.cb = Marshal.SizeOf(d); d.l = (IntPtr)(on ? 1 : 2); SHAppBarMessage(10, ref d); }
  public static long State() { AB d = new AB(); d.cb = Marshal.SizeOf(d); return (long)SHAppBarMessage(4, ref d); }
  public static string All(string c) { string s = ""; IntPtr h = IntPtr.Zero; while ((h = FindWindowExW(IntPtr.Zero, h, c, null)) != IntPtr.Zero) s += c + " " + h + " " + Rect(h) + " visible " + IsWindowVisible(h) + " ex " + GetWindowLongW(h, -20).ToString("x") + " bridge " + FindWindowExW(h, IntPtr.Zero, "Windows.UI.Composition.DesktopWindowContentBridge", null) + "\n"; return s; }
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
}
"@
[U]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force obrazky | Out-Null
function Shot($name) {
  $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i)
  $g.CopyFromScreen($b.X, $b.Y, 0, 0, $i.Size)
  $i.Save("$PWD/obrazky/$name.png"); $g.Dispose(); $i.Dispose()
}
function Point($x, $y) { [U]::SetCursorPos($x - 1, $y) | Out-Null; Start-Sleep -m 60; [U]::SetCursorPos($x, $y) | Out-Null; [U]::mouse_event(1, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 700 }
function Click($x, $y, [switch]$right) { Point $x $y; $d = 2; $u = 4; if ($right) { $d = 8; $u = 16 }; [U]::mouse_event($d, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 60; [U]::mouse_event($u, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 900 }
function Down($k) { [U]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 80 }
function Up($k) { [U]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -m 80 }
$w = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width
$h = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
Write-Host "screen $w x $h, session $((Get-Process -Id $PID).SessionId), explorer $((Get-Process explorer -EA 0).Count)"
function Tap($k) { Down $k; Up $k }
function Drag($x1, $y1, $x2, $y2, $name) {
  Point $x1 $y1; [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 100
  for ($i = 1; $i -le 10; $i++) { [U]::SetCursorPos($x1 + ($x2 - $x1) * $i / 10, $y1 + ($y2 - $y1) * $i / 10) | Out-Null; [U]::mouse_event(1, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 15; if ($i -in 4, 7, 10) { Shot "$name-$i" } }
  Shot "$name-a"; Start-Sleep -m 60; Shot "$name-b"; Start-Sleep -m 600; [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep 1; Shot "$name-z"
}
Add-Type @"
using System.Runtime.InteropServices;
public static class W { [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern bool SystemParametersInfoW(uint a, uint b, string c, uint f); }
"@

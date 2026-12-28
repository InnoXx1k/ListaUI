Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices; using System.Text;
public static class U {
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, int x, int y, int d, UIntPtr e);
  [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, UIntPtr e);
  [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
  [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassNameW(IntPtr h, StringBuilder s, int n);
}
"@
[U]::SetProcessDPIAware() | Out-Null
New-Item -ItemType Directory -Force obrazky | Out-Null
function Shot($name) {
  $b = [System.Windows.Forms.SystemInformation]::VirtualScreen
  $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
  $g = [System.Drawing.Graphics]::FromImage($i)
  $g.CopyFromScreen($b.X, $b.Y, 0, 0, $i.Size, [System.Drawing.CopyPixelOperation]'SourceCopy, CaptureBlt')
  $i.Save("$PWD/obrazky/$name.png"); $g.Dispose(); $i.Dispose()
}
function Move($x, $y) { [U]::SetCursorPos($x - 1, $y) | Out-Null; Start-Sleep -m 60; [U]::SetCursorPos($x, $y) | Out-Null; [U]::mouse_event(1, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 700 }
function Click($x, $y, [switch]$right) { Move $x $y; $d = 2; $u = 4; if ($right) { $d = 8; $u = 16 }; [U]::mouse_event($d, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 60; [U]::mouse_event($u, 0, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 900 }
function Down($k) { [U]::keybd_event($k, 0, 0, [UIntPtr]::Zero); Start-Sleep -m 80 }
function Up($k) { [U]::keybd_event($k, 0, 2, [UIntPtr]::Zero); Start-Sleep -m 80 }
$w = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Width
$h = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Height
Write-Host "screen $w x $h, session $((Get-Process -Id $PID).SessionId), explorer $((Get-Process explorer -EA 0).Count)"

Add-Type -AssemblyName System.Windows.Forms
Add-Type -ReferencedAssemblies System.Windows.Forms,System.Drawing,System.Drawing.Primitives @"
using System; using System.Runtime.InteropServices;
[ComImport, Guid("ea1afb91-9e28-4b86-90e9-9e9f8a5eefaf"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
public interface ITaskbarList3 {
  void HrInit(); void AddTab(IntPtr h); void DeleteTab(IntPtr h); void ActivateTab(IntPtr h); void SetActiveAlt(IntPtr h);
  void MarkFullscreenWindow(IntPtr h, bool f);
  void SetProgressValue(IntPtr h, ulong a, ulong b); void SetProgressState(IntPtr h, int s);
  void RegisterTab(IntPtr a, IntPtr b); void UnregisterTab(IntPtr a); void SetTabOrder(IntPtr a, IntPtr b); void SetTabActive(IntPtr a, IntPtr b, uint c);
  void ThumbBarAddButtons(IntPtr h, uint c, IntPtr p); void ThumbBarUpdateButtons(IntPtr h, uint c, IntPtr p); void ThumbBarSetImageList(IntPtr h, IntPtr l);
  void SetOverlayIcon(IntPtr h, IntPtr icon, [MarshalAs(UnmanagedType.LPWStr)] string d);
}
[ComImport, Guid("56FDF344-FD6D-11d0-958A-006097C9A090")] public class TaskbarList {}
public static class T { [DllImport("user32.dll")] public static extern bool FlashWindow(IntPtr h, bool b);
  public static void Go(IntPtr h, IntPtr icon) { var t=(ITaskbarList3)new TaskbarList(); t.HrInit(); t.SetProgressState(h,2); t.SetProgressValue(h,60,100); t.SetOverlayIcon(h,icon,"3"); } }
"@
$f = New-Object System.Windows.Forms.Form; $f.Text = "Stahovani"; $f.WindowState='Normal'
$t = New-Object System.Windows.Forms.Timer; $t.Interval = 2000
$t.add_Tick({ [T]::Go($f.Handle, [System.Drawing.SystemIcons]::Error.Handle); $t.Stop() }); $t.Start()
$u = New-Object System.Windows.Forms.Timer; $u.Interval = 6000; $u.add_Tick({ [T]::FlashWindow($f.Handle, $true) }); $u.Start()
[System.Windows.Forms.Application]::Run($f)

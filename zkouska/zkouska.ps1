. ./zkouska/lib.ps1
$names='default,pointer,text,wait,progress,crosshair,ew-resize,ns-resize,nwse-resize,nesw-resize,move,not-allowed,help,zoom-in,zoom-out,grab,grabbing,cell,copy,alias,context-menu,no-drop,vertical-text,col-resize,row-resize,all-scroll,n-resize,e-resize,ne-resize,nw-resize,s-resize,w-resize,se-resize,sw-resize,none,auto'.Split(',')
$html='<body style="margin:0">'; $i=0; foreach($n in $names){ $html+="<div style='position:fixed;left:$(($i%6)*170)px;top:$([math]::Floor($i/6)*120)px;width:170px;height:120px;cursor:$n'>$n</div>"; $i++ }
$html | Set-Content "$PWD/page.html"; $url='file:///'+("$PWD/page.html" -replace '\\','/')
$pf=$env:ProgramFiles; $px=${env:ProgramFiles(x86)}
function Try-It($t,$exe,$a,$proc) { Start-Process $exe $a; Start-Sleep 9; ./target/release/examples/cursors.exe $t; Shot $t; Get-Process $proc -EA 0 | Stop-Process -Force; Start-Sleep 1 }
New-Item -ItemType Directory -Force C:\t3 | Out-Null
@'
user_pref("browser.aboutwelcome.enabled", false);
user_pref("browser.preonboarding.enabled", false);
user_pref("datareporting.policy.dataSubmissionEnabled", false);
user_pref("datareporting.policy.dataSubmissionPolicyBypassNotification", true);
user_pref("browser.shell.checkDefaultBrowser", false);
user_pref("termsofuse.acceptedVersion", 999);
user_pref("termsofuse.acceptedDate", "1900000000000");
user_pref("termsofuse.bypassNotification", true);
user_pref("browser.sessionstore.resume_from_crash", false);
'@ | Set-Content C:\t3\user.js
Try-It firefox "$pf/Mozilla Firefox/firefox.exe" @('-profile','C:\t3','-kiosk',$url) firefox
foreach($f in "$pf\Mozilla Firefox\xul.dll",'C:\Windows\System32\ole32.dll','C:\Windows\System32\comctl32.dll'){ ./target/release/examples/cursors.exe $f }
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class E { [DllImport("powrprof.dll")] public static extern int CallNtPowerInformation(int l, IntPtr a, int b, out uint o, int n); [DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint f);
 public static string Now() { uint o; int r = CallNtPowerInformation(16, IntPtr.Zero, 0, out o, 4); return r + " " + o.ToString("x"); } }
"@
Write-Host "state $([E]::Now())"; [E]::SetThreadExecutionState(2147483650)|Out-Null; Write-Host "state with display $([E]::Now())"; [E]::SetThreadExecutionState(2147483648)|Out-Null; Write-Host "state after $([E]::Now())"
foreach($f in Get-ChildItem obrazky/*.p*){ $b=[Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)); Write-Host "@@FILE $($f.Name)"; for($k=0;$k -lt $b.Length;$k+=8000){ Write-Host ("@@" + $b.Substring($k,[Math]::Min(8000,$b.Length-$k))) }; Write-Host "@@END" }

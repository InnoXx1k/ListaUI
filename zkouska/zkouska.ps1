. ./zkouska/lib.ps1
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class E { [DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint f); }
"@
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null; $dir=(Resolve-Path $dir).Path
$pf=$env:ProgramFiles; $chrome="$pf\Google\Chrome\Application\chrome.exe"
function Start-Bar($more) { '{"language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.8","news":2,"screen_time":false,"own_banners":false,"autohide":false,"update":false,"theme":"Dark","shortcuts":[{"keys":{"control":true,"alt":true,"shift":false,"windows":false,"key":119},"does":"Timer"},{"keys":{"control":true,"alt":true,"shift":false,"windows":false,"key":120},"does":"Settings"}]'+$more+'}' | Set-Content "$dir/settings.json"; $script:p = Start-Process ./target/release/ListaUI.exe -PassThru; Start-Sleep 4; if($p.HasExited){ Write-Host "ENDED $($p.ExitCode)"; Get-Content "$dir/crash.json" -EA 0 } }
function Kill-Bar { if($p.HasExited){ Write-Host "ALREADY ENDED"; Get-Content "$dir/crash.json" -EA 0 }; Get-Process ListaUI -EA 0 | Sort-Object { $_.Id -eq $p.Id } | Stop-Process -Force; Start-Sleep 1 }
function Crop($name,$x,$y,$w,$h) { $i=New-Object Drawing.Bitmap $w,$h; $g=[Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($x,$y,0,0,$i.Size); $i.Save("$PWD/obrazky/$name.png"); $g.Dispose(); $i.Dispose() }
function Go($x,$y) { [U]::SetCursorPos($x,$y)|Out-Null; [U]::mouse_event(1,1,0,0,[UIntPtr]::Zero); [U]::mouse_event(1,-1,0,0,[UIntPtr]::Zero) }
function Cpu($t) { $a=(Get-Process -Id $p.Id).CPU; Start-Sleep 3; $b=(Get-Process -Id $p.Id).CPU; Write-Host ("cpu {0}: {1:n1} %" -f $t, (($b-$a)/3*100)) }
function Moving { Start-ThreadJob { foreach($r in 1..11){ foreach($k in 0..40){ [U]::SetCursorPos(200+[int](12*$k),300+$r)|Out-Null; Start-Sleep -m 5 }; foreach($k in 0..40){ [U]::SetCursorPos(680-[int](12*$k),300+$r)|Out-Null; Start-Sleep -m 5 } } } }
$names='default,pointer,text,wait,progress,crosshair,ew-resize,ns-resize,nwse-resize,nesw-resize,move,not-allowed,help,zoom-in,zoom-out,grab,grabbing,cell,copy,alias,context-menu,no-drop,vertical-text,col-resize,row-resize,all-scroll,n-resize,e-resize'.Split(',')
$html='<title>zk</title><body style="margin:0;font:22px Segoe UI;background:repeating-linear-gradient(45deg,#fff 0 9px,#58b8c8 9px 15px)"><button role="switch" aria-checked="true" aria-label="Mute" style="position:fixed;right:4px;top:4px;z-index:9">m</button>'; $i=0
foreach($n in $names){ $html+="<div style='position:fixed;left:$(($i%6)*160)px;top:$([math]::Floor($i/6)*120)px;width:160px;height:120px;cursor:$n'><b style='background:#fff'>$n</b></div>"; $i++ }
$html | Set-Content "$PWD/page.html"; $url='file:///'+("$PWD/page.html" -replace '\\','/')
Start-Process $chrome @('--no-first-run','--no-default-browser-check','--user-data-dir=C:\t1','--window-position=0,0','--window-size=980,690',"--app=$url"); Start-Sleep 7
Start-Bar ',"pointer_material":"Clay","pointer_size":1.5,"theme":"Light"'
Go 80 95; Down 17; Down 18; Tap 119; Tap 120; Up 18; Up 17; Start-Sleep 2; Crop f-timer 50 60 260 130
Click 260 370; Start-Sleep 1; Shot n1; foreach($k in 1..5){ [U]::SetCursorPos(600,400)|Out-Null; [U]::mouse_event(0x800,0,0,-120,[UIntPtr]::Zero); Start-Sleep -m 200 }; Start-Sleep 1; Shot n2; foreach($k in 1..8){ [U]::mouse_event(0x800,0,0,-120,[UIntPtr]::Zero); Start-Sleep -m 200 }; Start-Sleep 1; Shot n3
Kill-Bar
$env:ZK_TIME="$PWD/time.txt"
foreach($b in 'false','true','false','true'){ Start-Bar ",`"pointer_material`":`"Glass`",`"pointer_bends`":$b,`"pointer_calm`":false,`"pointer_shake`":false"; Go 400 300; Start-Sleep 5; Cpu "bends $b rest"; $job=Moving; Start-Sleep -m 400; Remove-Item time.txt -EA 0; Cpu "bends $b moving"; $v=Get-Content time.txt | % {[double]$_} | Sort-Object; Write-Host ("frame bends {0}: {1} per second, half {2}, 99 % {3} ms" -f $b,($v.Count/3),$v[[int]($v.Count/2)],$v[[int]($v.Count*0.99)]); Receive-Job $job -Wait; Go 400 300; Start-Sleep 1; Crop "i-glass-$b" 350 260 140 110; Kill-Bar }
Write-Host "info: $((Get-Item target/release/ListaUI.exe).VersionInfo | Select-Object CompanyName,ProductName,FileDescription,FileVersion)"
foreach($f in Get-ChildItem obrazky/*.p*){ $b=[Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)); Write-Host "@@FILE $($f.Name)"; for($k=0;$k -lt $b.Length;$k+=8000){ Write-Host ("@@" + $b.Substring($k,[Math]::Min(8000,$b.Length-$k))) }; Write-Host "@@END" }

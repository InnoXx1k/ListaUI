. ./zkouska/lib.ps1
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class E { [DllImport("kernel32.dll")] public static extern uint SetThreadExecutionState(uint f); }
"@
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null; $dir=(Resolve-Path $dir).Path
$pf=$env:ProgramFiles; $chrome="$pf\Google\Chrome\Application\chrome.exe"
function Start-Bar($more) { '{"language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.8","news":2,"screen_time":false,"own_banners":false,"autohide":false,"update":false,"theme":"Dark","shortcuts":[{"keys":{"control":true,"alt":true,"shift":false,"windows":false,"key":119},"does":"Timer"}]'+$more+'}' | Set-Content "$dir/settings.json"; $script:p = Start-Process ./target/release/ListaUI.exe -PassThru; Start-Sleep 4; if($p.HasExited){ Write-Host "ENDED $($p.ExitCode)"; Get-Content "$dir/crash.json" -EA 0 } }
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
$env:ZK_CALL=$chrome
Start-Bar ',"pointer_material":"Metal","pointer_size":1.5,"pointer_badges":false'
foreach($i in 13,14,15,16,17,18,19,22,23,24,1,2){ Go (($i%6)*160+80) ([math]::Floor($i/6)*120+95); Start-Sleep -m 700; Crop ("s{0:00}" -f $i) (($i%6)*160+30) ([math]::Floor($i/6)*120+45) 110 110 }
Kill-Bar
Start-Bar ',"pointer_material":"Clay","pointer_size":1.5,"pointer_drops":true,"pointer_dot":true,"pointer_feel":"Liquid"'
Go 80 95; Start-Sleep 4; Crop a-muted 50 60 260 130
foreach($k in 1..3){ [U]::mouse_event(0x800,0,0,-120,[UIntPtr]::Zero); Start-Sleep -m 60; Crop "b-wheel$k" 50 60 260 130 }
Start-Sleep 1; [U]::mouse_event(2,0,0,0,[UIntPtr]::Zero); Start-Sleep -m 90; Crop c-click 20 40 200 130; [U]::mouse_event(4,0,0,0,[UIntPtr]::Zero)
Start-Sleep 1; Set-Clipboard 'x'; Start-Sleep -m 400; Crop d-copied 50 60 260 130; Start-Sleep 2
$job=Moving; Start-Sleep -m 400; foreach($k in 1..6){ Crop "e-move$k" 160 250 620 150; Start-Sleep -m 60 }; Receive-Job $job -Wait
Go 80 95; Start-Sleep -m 300; Down 17; Down 18; Tap 119; Up 18; Up 17; Start-Sleep 1; Crop f-timer 50 60 260 130
[E]::SetThreadExecutionState(2147483650)|Out-Null; Start-Sleep 4; Crop g-video 50 60 260 130; Go 82 95; Start-Sleep 1; Crop g-video-moved 50 60 260 130; [E]::SetThreadExecutionState(2147483648)|Out-Null
Kill-Bar
$env:ZK_CALL=$null
Start-Bar ',"pointer_material":"Ink","pointer_size":1.5'
Go 80 95; Start-Sleep 1; foreach($k in 1..6){ Tap 65; Start-Sleep -m 90 }; Crop h-writing 50 60 260 130
Kill-Bar
$env:ZK_TIME="$PWD/time.txt"
function Times($t){ $v=Get-Content time.txt | % {[double]$_} | Sort-Object; Write-Host ("frame {0}: {1} frames, half {2}, 99 % {3}, most {4} ms" -f $t,$v.Count,$v[[int]($v.Count/2)],$v[[int]($v.Count*0.99)],$v[-1]); Remove-Item time.txt }
foreach($b in 'false','true'){ Start-Bar ",`"pointer_material`":`"Glass`",`"pointer_bends`":$b,`"pointer_calm`":false"; Go 400 300; Start-Sleep 2; Remove-Item time.txt -EA 0; Cpu "glass bends $b rest"; $job=Moving; Start-Sleep -m 300; Cpu "glass bends $b moving"; Receive-Job $job -Wait; Times "bends $b"; Crop "i-glass-$b" 620 270 140 110; Kill-Bar }
Start-Bar ',"pointer_material":"Glass","pointer_bends":false'; Go 400 300; Start-Sleep 4; Cpu "breathing"; Kill-Bar
$env:ZK_TIME=$null; New-Item -ItemType Directory -Force dump | Out-Null; $env:ZK_DUMP="$PWD/dump"
Start-Bar ',"pointer_material":"Glass","pointer_size":2.0,"pointer_calm":false'; $job=Moving; Receive-Job $job -Wait; Go 80 95; Start-Sleep 1; Kill-Bar
$all=Get-ChildItem dump/*.ppm; Write-Host "dumps $($all.Count)"; $all | Select-Object -Skip 12 -First 10 | Copy-Item -Destination obrazky; $all | Select-Object -Last 1 | Copy-Item -Destination obrazky
Remove-Item dump/* ; Start-Bar ',"pointer_material":"Contrast","pointer_size":2.0,"pointer_calm":false'; Go 80 95; Start-Sleep 1; Go 990 400; Start-Sleep 1; Go 992 400; Start-Sleep 1; Kill-Bar
$all=Get-ChildItem dump/*.ppm; $all | Select-Object -Last 1 | % { Copy-Item $_ obrazky/k-contrast.ppm }
$env:ZK_DUMP=$null
Get-ChildItem "$pf\Google\Chrome\Application\*\chrome.dll" | % { ./target/release/examples/cursors.exe $_.FullName }
foreach($f in Get-ChildItem obrazky/*.p*){ $b=[Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)); Write-Host "@@FILE $($f.Name)"; for($k=0;$k -lt $b.Length;$k+=8000){ Write-Host ("@@" + $b.Substring($k,[Math]::Min(8000,$b.Length-$k))) }; Write-Host "@@END" }

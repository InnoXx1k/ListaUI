. ./zkouska/lib.ps1
$names='default,pointer,text,wait,progress,crosshair,ew-resize,ns-resize,nwse-resize,nesw-resize,move,not-allowed,help,zoom-in,zoom-out,grab,grabbing,cell,copy,alias,context-menu,no-drop,vertical-text,col-resize,row-resize,all-scroll,n-resize,e-resize,ne-resize,nw-resize,s-resize,w-resize,se-resize,sw-resize,none,auto'.Split(',')
$html='<body style="margin:0">'; $i=0; foreach($n in $names){ $html+="<div style='position:fixed;left:$(($i%6)*170)px;top:$([math]::Floor($i/6)*120)px;width:170px;height:120px;cursor:$n'>$n</div>"; $i++ }
$html | Set-Content "$PWD/page.html"; $url='file:///'+("$PWD/page.html" -replace '\\','/')
$pf=$env:ProgramFiles; $px=${env:ProgramFiles(x86)}
function Try-It($t,$exe,$a,$proc) { Start-Process $exe $a; Start-Sleep 9; ./target/release/examples/cursors.exe $t; Shot $t; Get-Process $proc -EA 0 | Stop-Process -Force; Start-Sleep 1 }
./target/release/examples/capture.exe
Try-It chrome "$pf/Google/Chrome/Application/chrome.exe" @('--kiosk','--no-first-run','--no-default-browser-check','--user-data-dir=C:\t1',$url) chrome
Try-It edge "$px/Microsoft/Edge/Application/msedge.exe" @('--kiosk','--no-first-run','--edge-kiosk-type=fullscreen','--user-data-dir=C:\t2',$url) msedge
Try-It firefox "$pf/Mozilla Firefox/firefox.exe" @('-kiosk',$url) firefox
foreach($f in 'ole32.dll','comctl32.dll','user32.dll','shell32.dll'){ ./target/release/examples/cursors.exe "C:\Windows\System32\$f" }
foreach($f in Get-ChildItem obrazky/*.p*){ $b=[Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)); Write-Host "@@FILE $($f.Name)"; for($k=0;$k -lt $b.Length;$k+=8000){ Write-Host ("@@" + $b.Substring($k,[Math]::Min(8000,$b.Length-$k))) }; Write-Host "@@END" }

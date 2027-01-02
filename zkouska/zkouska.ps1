. ./zkouska/lib.ps1
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null; $dir=(Resolve-Path $dir).Path
function Probe($t, $n=3) { Write-Host "== $t"; ./target/release/examples/probe.exe $n }
function Start-Bar($more) { '{"language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.8","news":2,"screen_time":false,"own_banners":false,"autohide":false,"update":false'+$more+'}' | Set-Content "$dir/settings.json"; $script:p = Start-Process ./target/release/ListaUI.exe -PassThru; Start-Sleep 5 }
function Kill-Bar { Get-Process ListaUI -EA 0 | Sort-Object { $_.Id -eq $p.Id } | Stop-Process -Force; Start-Sleep 1 }
function Crop($name,$x,$y,$w,$h) { $i=New-Object Drawing.Bitmap $w,$h; $g=[Drawing.Graphics]::FromImage($i); $g.CopyFromScreen($x,$y,0,0,$i.Size); $i.Save("$PWD/obrazky/$name.png"); $g.Dispose(); $i.Dispose() }
function Go($x,$y) { [U]::SetCursorPos($x,$y)|Out-Null; [U]::mouse_event(1,1,0,0,[UIntPtr]::Zero); [U]::mouse_event(1,-1,0,0,[UIntPtr]::Zero) }
function Cpu($t) { $a=(Get-Process -Id $p.Id).CPU; Start-Sleep 4; $b=(Get-Process -Id $p.Id).CPU; Write-Host ("cpu {0}: {1:n1} %" -f $t, (($b-$a)/4*100)) }
Get-Process | ? { $_.MainWindowHandle -ne 0 } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
$note=Start-Process notepad -PassThru; Start-Sleep 2; [U]::MoveWindow($note.MainWindowHandle,60,80,420,400,$true)|Out-Null
foreach($look in 'Glass','Metal','Ink','Clay','Style') {
  Start-Bar ",`"pointer_material`":`"$look`",`"pointer_size`":2.0,`"theme`":`"Dark`""
  Go 700 300; Start-Sleep 1; Probe "$look rest" 1; Crop "$look-desk" 660 270 160 120
  Go 250 300; Start-Sleep 1; Crop "$look-text" 210 250 220 130
  if($look -in 'Glass','Clay'){ Tap 20; Start-Sleep 1; Crop "$look-caps" 210 250 260 130; Go 701 300; Start-Sleep 1; Crop "$look-capsdesk" 660 270 260 140; Tap 20; Start-Sleep 1 }
  if($look -eq 'Glass'){
    Cpu rest
    $job=Start-ThreadJob { foreach($r in 1..14){ foreach($k in 0..40){ [U]::SetCursorPos(540+[int](10*$k),300+$r)|Out-Null; Start-Sleep -m 6 }; foreach($k in 0..40){ [U]::SetCursorPos(940-[int](10*$k),300+$r)|Out-Null; Start-Sleep -m 6 } } }
    Start-Sleep -m 300; foreach($i in 1..8){ Crop "move$i" 500 260 500 130; Start-Sleep -m 70 }
    Cpu moving
    Receive-Job $job -Wait
    Start-Sleep 1; Probe "after moving" 1
  }
  Kill-Bar
}
Probe "after kill" 1
foreach($f in Get-ChildItem obrazky/*.png){ $b=[Convert]::ToBase64String([IO.File]::ReadAllBytes($f.FullName)); Write-Host "@@FILE $($f.Name)"; for($k=0;$k -lt $b.Length;$k+=8000){ Write-Host ("@@" + $b.Substring($k,[Math]::Min(8000,$b.Length-$k))) }; Write-Host "@@END" }

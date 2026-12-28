. ./zkouska/lib.ps1
$dir="$env:APPDATA/ListaUI"; New-Item -ItemType Directory -Force $dir | Out-Null
$dir=(Resolve-Path $dir).Path
$b = New-Object System.Drawing.Bitmap 64,36; $g=[System.Drawing.Graphics]::FromImage($b); $g.Clear([System.Drawing.Color]::DarkRed); $b.Save("$dir\Cabin-5.bmp",[System.Drawing.Imaging.ImageFormat]::Bmp)
[W]::SystemParametersInfoW(20,0,"$dir\Cabin-5.bmp",3)
'{"theme":"Dark","motif":"Cabin","variant":5,"original_wallpaper":"C:\\Windows\\Web\\Wallpaper\\Windows\\img0.jpg","autohide":false,"desktop":[{"kind":"Calendar","position":null,"size":null},{"kind":"Music","position":null,"size":null}]}' | Set-Content "$dir/settings.json"
Start-Sleep 1
$p = Start-Process ./target/release/ListaUI.exe -PassThru; Start-Sleep 10
Write-Host "running $(-not $p.HasExited) work $([U]::Work())"; Get-ChildItem $dir | % { Write-Host $_.Name }
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }; Start-Sleep 1
$d=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,"#32770","System Properties"); if ($d -ne 0) { Click 675 486 }; Shot 01-tapeta
Click 917 744; Start-Sleep 2; Shot 02-nastaveni
Click 950 684; Shot 03-pripinani
Tap 27; Start-Sleep -m 400
Tap 0x5B; Start-Sleep 1; Click 648 683; Shot 04-vypnout; Tap 27; Tap 27; Start-Sleep -m 400
Click 120 120 -right; Shot 05-nabidka-widgetu
Click 137 169; Shot 06-zarovnano
Click 200 300 -right; Shot 07-nabidka-hudby
Click 199 102; Shot 08-oba
Drag 610 222 780 380 09-vetsi
Get-Content "$dir/settings.json" -Raw | ConvertFrom-Json | % { $_.desktop | ConvertTo-Json -Compress | Write-Host }
Drag 640 360 560 200 10-mensi
Click 700 744 -right; Click 700 614; Shot 11-hrani
function Cpu($t) { $p.Refresh(); $a=$p.TotalProcessorTime.TotalMilliseconds; Start-Sleep 6; $p.Refresh(); Write-Host "$t CPU ms/s $([int](($p.TotalProcessorTime.TotalMilliseconds-$a)/6))" }
Cpu 'normal'
$f = Start-Process pwsh -PassThru -WindowStyle Hidden -ArgumentList '-Command','Add-Type -AssemblyName System.Windows.Forms; $f=New-Object Windows.Forms.Form; $f.FormBorderStyle="None"; $f.StartPosition="Manual"; $f.SetBounds(0,0,1024,768); $f.BackColor="DarkGreen"; $f.Add_Shown({$f.Activate()}); [Windows.Forms.Application]::Run($f)'
Start-Sleep 6; Click 500 400; Shot 12-hra; Cpu 'game'
Stop-Process -Id $f.Id; Start-Sleep 2; Shot 13-po-hre
Click 700 744 -right; Click 700 657; Start-Sleep 2; Shot 14-okno
Click 800 90; Start-Sleep -m 500
Click 700 744 -right; Shot 15-ukoncit; Click 700 691; Start-Sleep 3
Write-Host "running $(-not $p.HasExited) work $([U]::Work()) state $([U]::State())"; Write-Host ([U]::All('Shell_TrayWnd')); Shot 16-po-ukonceni

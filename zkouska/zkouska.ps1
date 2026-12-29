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

Start-Bar '{"theme":"Dark","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","autohide":false,"desktop":[{"kind":"Clock","position":[24,24],"size":null},{"kind":"Calendar","position":[24,190],"size":null},{"kind":"Visualizer","position":[360,24],"size":null,"look":{"opacity":0.0,"hue":0.5,"bars":"Mirror"}}]}'
Start-Sleep 8; Shut "Performance Options"; Shut "System Properties"
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
Start-Sleep 2; Shot 01-zaklad
function Style($name,$x,$y) {
  Click 300 744 -right; Click 390 654; Start-Sleep 1; Click $x $y; Start-Sleep 5; Shot "$name-okno"; Tap 27; Start-Sleep 1
  Click 905 744; Start-Sleep 1; Shot "$name-plocha"; Tap 27; Start-Sleep 1
  Write-Host "$name style=$((Settings).style) motif=$((Settings).motif)" }

Style 06-inkoust 420 359
Copy-Item "$dir/*.bmp" obrazky/
Click 450 80 -right; Click 402 237; Start-Sleep 1; Shot 09-widget
Click 860 80 -right; Tap 27
Style 10-papir 811 269
Style 11-retro 552 269
Style 12-pastel 811 179
Style 13-priroda 682 269
Style 14-cerna 682 179
Stop-Bar; State "end"
$before=(Get-Item "$dir/*.bmp").LastWriteTime
Start-Bar (((Get-Content "$dir/settings.json" -Raw) -replace '"style": "Black"','"style": "Own"') -replace '"time_of_day": false','"time_of_day": true')
Start-Sleep 12; Shot 15-znovu; Write-Host "wallpaper redrawn: $((Get-Item "$dir/*.bmp").LastWriteTime -ne $before) $((Get-Item "$dir/*.bmp").Name)"
Click 300 744 -right; Click 390 654; Start-Sleep 1
Click 230 154; Start-Sleep 4; Shot 16-tapety
for ($i=0;$i -lt 20;$i++) { [U]::mouse_event(2048,0,0,4294967176,[UIntPtr]::Zero); Start-Sleep -m 100 }; Start-Sleep 3; Shot 17-tapety-konec
Tap 27; Stop-Bar; State "end"

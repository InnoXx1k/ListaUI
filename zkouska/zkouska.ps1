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


New-Item -ItemType Directory -Force C:\t | Out-Null
$b=New-Object Drawing.Bitmap 600,400; $g=[Drawing.Graphics]::FromImage($b); $g.Clear([Drawing.Color]::Coral); $g.FillEllipse([Drawing.Brushes]::White,200,100,200,200); $b.Save("C:\t\a-obrazek.png"); $g.Dispose(); $b.Dispose()
"Prvni radek`nDruhy radek" | Set-Content C:\t\b-text.txt
"kos" | Set-Content C:\t\kos.txt
Add-Type -AssemblyName Microsoft.VisualBasic
[Microsoft.VisualBasic.FileIO.FileSystem]::DeleteFile("C:\t\kos.txt",'OnlyErrorDialogs','SendToRecycleBin')
$old="$env:USERPROFILE\Downloads\stary.txt"; "x" | Set-Content $old; (Get-Item $old).LastWriteTime=(Get-Date).AddDays(-90)
function Front($title) { $f=[U]::FindWindowExW([IntPtr]::Zero,[IntPtr]::Zero,[NullString]::Value,$title); [U]::ShowWindow($f,9)|Out-Null; Tap 18; [U]::SetForegroundWindow($f)|Out-Null; Start-Sleep 1; $f }
function Keys($k) { [Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -m 700 }
function Say($t) { $s=Settings; Write-Host "$t profile=$($s.profile) theme=$($s.theme) layouts=$($s.layouts.Count) alive=$(-not $script:p.HasExited)" }
function Toast { powershell.exe -NoProfile -Command '[Windows.UI.Notifications.ToastNotificationManager,Windows.UI.Notifications,ContentType=WindowsRuntime]|Out-Null; $x=[Windows.UI.Notifications.ToastNotificationManager]::GetTemplateContent(2); $n=$x.GetElementsByTagName(''text''); $n[0].AppendChild($x.CreateTextNode(''Zkouska''))|Out-Null; $n[1].AppendChild($x.CreateTextNode(''Jak se mas?''))|Out-Null; [Windows.UI.Notifications.ToastNotificationManager]::CreateToastNotifier(''{1AC14E77-02E7-4E5D-B744-2EB1AE5198B7}\WindowsPowerShell\v1.0\powershell.exe'').Show([Windows.UI.Notifications.ToastNotification]::new($x))' }

Start-Bar '{"theme":"Light","language":"Czech","took_pins":true,"guide_seen":true,"version":"0.0.7","news":1,"autohide":false,"overlay":true,"tiles":["ScreenTime","Bin","Battery"],"bar_pins":[{"name":"Poznamky","path":"C:\\Windows\\System32\\notepad.exe"}],"profiles":[{"name":"Work","content":null},{"name":"Gaming","content":null,"full_screen":true}]}'
Start-Sleep 8; Shut "Performance Options"; Shut "System Properties"
Get-Process | ? { $_.MainWindowHandle -ne 0 -and $_.Id -ne $p.Id } | % { [U]::ShowWindow($_.MainWindowHandle, 6)|Out-Null }
Start-Sleep 2; Shot 01-zaklad; Say "start"

explorer.exe "/select,C:\t\a-obrazek.png"; Start-Sleep 4; Front "t" | Out-Null; Shot 02-pruzkumnik
Tap 32; Start-Sleep 1; Shot 03-nahled; Tap 40; Start-Sleep 1; Shot 04-dalsi; Tap 32; Start-Sleep 1; Shot 05-zavreno

$game=Start-Process pwsh "-NoProfile -File zkouska/hra.ps1" -PassThru -WindowStyle Hidden; Start-Sleep 7; Shot 06-hra; Say "game"
Stop-Process $game.Id; Start-Sleep 3; Say "after game"; Shot 07-po-hre

$n=Start-Process notepad -PassThru; Start-Sleep 3; $f=[U]::GetForegroundWindow(); [U]::MoveWindow($f,100,100,500,300,$true)|Out-Null
Down 17; Down 18; Tap 84; Up 18; Up 17; Start-Sleep 1; Write-Host "on top ex $([U]::GetWindowLongW($f,-20).ToString('x'))"; Shot 08-navrchu
Down 17; Down 18; Tap 77; Up 18; Up 17; Start-Sleep 1; Shot 09-mikrofon

Toast; Start-Sleep 2; Shot 10-oznameni; Start-Sleep 6; Shot 11-po-oznameni
Tap 91; Start-Sleep 1; Keys "tmavy"; Start-Sleep 1; Shot 12-hledani; Keys "{ENTER}"; Start-Sleep 2; Shot 13-tmavy; Say "dark"
Tap 91; Start-Sleep 1; Keys "pripomen mi za 1 min caj"; Start-Sleep 1; Shot 14-pripominka; Keys "{ENTER}"; Start-Sleep 1
Click 300 744 -right; Shot 15-nabidka; Tap 27
$start=Get-Date
Click 300 744 -right; Click 390 654; Start-Sleep 1; Click 200 401; Shot 16-aplikace
Click 330 340; Start-Sleep 1; Shot 17-klik
while (((Get-Date)-$start).TotalSeconds -lt 50) { Start-Sleep 1 }
for ($i=0;$i -lt 5;$i++) { Start-Sleep 3; Shot "18-caj-$i" }
Get-ChildItem $dir | % { Write-Host "$($_.Name) $($_.Length)" }
Say "end"; Stop-Bar; State "end"

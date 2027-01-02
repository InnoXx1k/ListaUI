Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$f = New-Object Windows.Forms.Form
$f.StartPosition = 'Manual'; $f.SetBounds(600, 250, 300, 200); $f.TopMost = $true
$f.Cursor = New-Object Windows.Forms.Cursor ([Drawing.SystemIcons]::Error.Handle)
[Windows.Forms.Application]::Run($f)

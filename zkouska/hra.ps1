Add-Type -AssemblyName System.Windows.Forms
$f = New-Object Windows.Forms.Form
$f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.SetBounds(0, 0, 1024, 768); $f.BackColor = 'DarkGreen'
[Windows.Forms.Application]::Run($f)

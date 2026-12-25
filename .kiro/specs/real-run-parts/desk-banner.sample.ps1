# Red strip at the top edge of every monitor while a test uses the real mouse and keyboard.
# It counts down -Lead seconds in yellow first, then turns red. Clicks pass through it and it never takes the focus. It ends with the parent process or after -Seconds.
param([Parameter(Mandatory)][int]$ParentId, [int]$Seconds = 600, [int]$Lead = 20, [switch]$BuildOnly)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.Drawing.Primitives, System.ComponentModel.Primitives, System.Runtime, System.Runtime.InteropServices -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class Strip : System.Windows.Forms.Form {
    [DllImport("user32")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
    protected override bool ShowWithoutActivation { get { return true; } }
    // layered, transparent to clicks, tool window, no activate, topmost
    protected override System.Windows.Forms.CreateParams CreateParams { get { var p = base.CreateParams; p.ExStyle |= 0x80000 | 0x20 | 0x80 | 0x8000000 | 0x8; return p; } }
}
'@
$null = [Strip]::SetThreadDpiAwarenessContext([IntPtr]::new(-4))
$text = '実機の試験中・マウスとキーボードに触らないでください'
function Get-LeadText([int]$Left) { "あと $Left 秒で実機の試験を始めます・手を離してください" }
$strips = foreach ($screen in [System.Windows.Forms.Screen]::AllScreens) {
    $b = $screen.Bounds; $h = [int]($b.Height / 32)
    $f = [Strip]::new()
    $f.FormBorderStyle = 'None'; $f.StartPosition = 'Manual'; $f.ShowInTaskbar = $false; $f.AutoScaleMode = 'None'
    $f.BackColor = 'Gold'; $f.Opacity = 0.95
    $w = [int]($b.Width * 0.4)
    $f.Bounds = [System.Drawing.Rectangle]::new($b.Right - $w - 40, $b.Top, $w, $h)
    $l = [System.Windows.Forms.Label]::new(); $l.Dock = 'Fill'; $l.TextAlign = 'MiddleCenter'; $l.ForeColor = 'Black'; $l.Text = Get-LeadText $Lead
    $l.Font = [System.Drawing.Font]::new('Yu Gothic UI', [single]($h * 0.45), [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $f.Controls.Add($l); $f
}
if ($BuildOnly) { $strips | ForEach-Object { "banner ok $($_.Bounds)"; $_.Dispose() }; return }
$go = (Get-Date).AddSeconds($Lead)
$end = $go.AddSeconds($Seconds)
$t = [System.Windows.Forms.Timer]::new(); $t.Interval = 500
$t.add_Tick({
    if ((Get-Date) -gt $end -or -not (Get-Process -Id $ParentId -ErrorAction Ignore)) { [System.Windows.Forms.Application]::Exit(); return }
    $left = [int][Math]::Ceiling(($go - (Get-Date)).TotalSeconds)
    foreach ($f in $strips) {
        $l = $f.Controls[0]
        if ($left -gt 0) { $l.Text = Get-LeadText $left } elseif ($l.Text -ne $text) { $f.BackColor = 'Firebrick'; $l.ForeColor = 'White'; $l.Text = $text }
    }
})
$strips | ForEach-Object { $_.Show() }
$t.Start()
[System.Windows.Forms.Application]::Run()

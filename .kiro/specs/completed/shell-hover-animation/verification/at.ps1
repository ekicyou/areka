#Requires -Version 7
# One step of the hover check. Surface point (SX,SY) -> screen via the window rect of scope 0.
#   -Do move|rightclick|none   -Shot <name> (PNG of the window area, after -WaitMs)   -Esc (send Escape first)
param(
    [int]$Left, [int]$Top, [int]$Right, [int]$Bottom, [double]$Scale,
    [int]$SX, [int]$SY, [string]$Do = 'move', [string]$Shot, [int]$WaitMs = 400,
    [string]$Run = 'run1', [int]$Pad = 40, [switch]$Esc, [int]$ScreenX = [int]::MinValue, [int]$ScreenY = [int]::MinValue
)
$w = git -C $PSScriptRoot rev-parse --show-toplevel
$v = "$w\target\test-roots\hover-real"
$tool = "$w\tools\mouse-input.ps1"
if ($Esc) {
    Add-Type -AssemblyName System.Windows.Forms
    [System.Windows.Forms.SendKeys]::SendWait('{ESC}')
    'ok esc'
}
if ($Do -ne 'none') {
    $x = if ($ScreenX -ne [int]::MinValue) { $ScreenX } else { [int][math]::Round($Left + $SX * $Scale) }
    $y = if ($ScreenY -ne [int]::MinValue) { $ScreenY } else { [int][math]::Round($Top + $SY * $Scale) }
    pwsh -NoProfile -File $tool -Action $Do -X $x -Y $y
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
if ($Shot) {
    Start-Sleep -Milliseconds $WaitMs
    $out = "$v\shots\$Run\$Shot.png"
    pwsh -NoProfile -File $tool -Action shot -X ($Left - $Pad) -Y ($Top - $Pad) -X2 ($Right + $Pad + 300) -Y2 ($Bottom + $Pad) -Out $out
    "time=$((Get-Date).ToUniversalTime().ToString('HH:mm:ss.fff'))Z shot=$out"
}

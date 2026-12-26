<#
.SYNOPSIS
  Banner for real-machine runs that take the mouse and keyboard (functions, load only).

.DESCRIPTION
  Dot-source from a tool script:
    . (Join-Path $PSScriptRoot 'real-run-banner.ps1')

  One banner per screen: top left corner, 40% of the screen width. Yellow with the seconds left
  before the run, then red while the run is on. The texts and colors are the same for every run.
  Clicks pass through the banner and it never takes the focus.

    Get-BannerRect      bounds of the banner on a screen
    Get-BannerFontSize  font size in pixels at which every given text fits the banner
    Get-BannerLook      text and colors for the seconds left (0 or less = red)
    New-BannerForm      the banner form of one screen, built but not shown

  Coordinates and font sizes are physical pixels. Loading shows no window and prints nothing.
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.Drawing.Primitives, System.ComponentModel.Primitives, System.Runtime -TypeDefinition @'
public class RealRunBanner : System.Windows.Forms.Form {
    protected override bool ShowWithoutActivation { get { return true; } }
    protected override System.Windows.Forms.CreateParams CreateParams {
        get {
            var p = base.CreateParams;
            // WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST
            p.ExStyle |= 0x80000 | 0x20 | 0x80 | 0x8000000 | 0x8;
            return p;
        }
    }
    public int BannerExStyle { get { return CreateParams.ExStyle; } }
    public bool BannerShowsWithoutActivation { get { return ShowWithoutActivation; } }
}
'@

function Get-BannerRect([System.Drawing.Rectangle]$Screen) {
    [System.Drawing.Rectangle]::new($Screen.Left, $Screen.Top, [int][Math]::Floor($Screen.Width * 4 / 10), [int]($Screen.Height / 32))
}

function New-BannerFont([single]$Size) {
    [System.Drawing.Font]::new('Yu Gothic UI', $Size, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
}

function Get-BannerFontSize([System.Drawing.Rectangle]$Banner, [string[]]$Texts) {
    [single]$size = $Banner.Height * 0.45
    $font = New-BannerFont $size
    try {
        $widest = ($Texts | ForEach-Object { [System.Windows.Forms.TextRenderer]::MeasureText($_, $font).Width } | Measure-Object -Maximum).Maximum
    }
    finally { $font.Dispose() }
    $room = $Banner.Width * 0.95
    # Whole pixels: text at a fractional size measures wider than the ratio says.
    if ($widest -gt $room) { $size = [Math]::Floor($size * $room / $widest) }
    $size
}

function Get-BannerLook([int]$SecondsLeft) {
    if ($SecondsLeft -ge 1) {
        # あと N 秒で実機の試験を始めます・手を離してください
        @{ Text = "`u{3042}`u{3068} $SecondsLeft `u{79D2}`u{3067}`u{5B9F}`u{6A5F}`u{306E}`u{8A66}`u{9A13}`u{3092}`u{59CB}`u{3081}`u{307E}`u{3059}`u{30FB}`u{624B}`u{3092}`u{96E2}`u{3057}`u{3066}`u{304F}`u{3060}`u{3055}`u{3044}"; Back = 'Gold'; Fore = 'Black' }
    }
    else {
        # 実機の試験中・マウスとキーボードに触らないでください
        @{ Text = "`u{5B9F}`u{6A5F}`u{306E}`u{8A66}`u{9A13}`u{4E2D}`u{30FB}`u{30DE}`u{30A6}`u{30B9}`u{3068}`u{30AD}`u{30FC}`u{30DC}`u{30FC}`u{30C9}`u{306B}`u{89E6}`u{3089}`u{306A}`u{3044}`u{3067}`u{304F}`u{3060}`u{3055}`u{3044}"; Back = 'Firebrick'; Fore = 'White' }
    }
}

function New-BannerForm([System.Drawing.Rectangle]$Screen, [int]$Lead) {
    $rect = Get-BannerRect $Screen
    $look = Get-BannerLook $Lead
    $form = [RealRunBanner]::new()
    $form.FormBorderStyle = 'None'
    $form.StartPosition = 'Manual'
    $form.ShowInTaskbar = $false
    $form.AutoScaleMode = 'None'
    $form.Opacity = 0.95
    $form.BackColor = $look.Back
    $form.Bounds = $rect
    $label = [System.Windows.Forms.Label]::new()
    $label.Dock = 'Fill'
    $label.TextAlign = 'MiddleCenter'
    $label.ForeColor = $look.Fore
    $label.Text = $look.Text
    $label.Font = New-BannerFont (Get-BannerFontSize $rect @($look.Text, (Get-BannerLook 0).Text))
    $form.Controls.Add($label)
    $form
}

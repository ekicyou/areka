<#
.SYNOPSIS
  Banner for real-machine runs that take the mouse and keyboard.

.DESCRIPTION
  pwsh -NoProfile -File tools/real-run-banner.ps1 -ParentId <pid> [-Lead <sec>] [-MaxSeconds <sec>]

    -ParentId    required. The banner goes away within 2 seconds after this process ends. It may be
                 another process than the one that starts the banner.
    -Lead        seconds of the yellow countdown (default 20, 1 or more)
    -MaxSeconds  seconds the red banner stays at most (1 or more; no limit when omitted)

  One banner per screen: top left corner, 40% of the screen width. Yellow with the seconds left
  before the run, then red while the run is on. The texts and colors are the same for every run.
  Clicks pass through the banner and it never takes the focus. It comes to the front when it
  appears and when it turns red, not in between. It closes only its own windows.

  Output (ASCII, one line each, written at once):
    banner shown n=<count>  every banner is painted and visible; the countdown starts after this
    banner red              the countdown is over and every banner is painted red
    error <reason>
  Exit code: 0 = the parent process ended or the limit was reached, 1 = the parent process cannot
  be opened, the banner cannot be shown, or a failure while it is up, 2 = bad arguments.
  A failure while painting ends the process with another non-zero code, without an error dialog.

  Dot-source to get the functions only (shows no window, prints nothing):
    . (Join-Path $PSScriptRoot 'real-run-banner.ps1')

    Get-BannerRect      bounds of the banner on a screen
    Get-BannerFontSize  font size in pixels at which every given text fits the banner
    Get-BannerLook      text and colors for the seconds left (0 or less = red)
    New-BannerForm      the banner form of one screen, built but not shown
    Open-BannerParent   the parent process with its handle open; throws if it cannot be opened

  Coordinates and font sizes are physical pixels.
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Open-BannerParent([int]$Id) {
    $process = [System.Diagnostics.Process]::GetProcessById($Id)
    # The getter methods, here and in the timer: PowerShell swallows an exception of a property read.
    $null = $process.get_Handle()
    $process
}

if ($MyInvocation.InvocationName -ne '.') {
    . (Join-Path $PSScriptRoot 'tool-common.ps1')

    function Exit-With([int]$Code, [string]$Line) {
        [Console]::Out.WriteLine((Show-Ascii $Line 0))
        exit $Code
    }

    # No param block: a value missing at the end would end in a localized binding error with exit code 1.
    $options = @{ ParentId = 0; Lead = 20; MaxSeconds = 0 }
    for ($i = 0; $i -lt $args.Count; $i += 2) {
        if ("$($args[$i])" -notmatch '^-(ParentId|Lead|MaxSeconds):?$') { Exit-With 2 "error unknown argument: $($args[$i])" }
        $name = $Matches[1]
        $value = 0
        if ($i + 1 -ge $args.Count -or -not [int]::TryParse("$($args[$i + 1])", [ref]$value) -or $value -lt 1) {
            Exit-With 2 "error -$name needs an integer of 1 or more"
        }
        $options[$name] = $value
    }
    if ($options.ParentId -eq 0) { Exit-With 2 'error -ParentId is required' }

    # Opened before the slow Windows Forms load, and kept: the id may be reused after the process ends.
    try { $parent = Open-BannerParent $options.ParentId }
    catch { Exit-With 1 "error cannot open the parent process $($options.ParentId): $($_.Exception.GetBaseException().Message)" }
}

Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type -ReferencedAssemblies System.Windows.Forms, System.Windows.Forms.Primitives, System.Drawing.Primitives, System.ComponentModel.Primitives, System.Runtime, System.Runtime.InteropServices -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public class RealRunBanner : System.Windows.Forms.Form {
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr hwnd, IntPtr after, int x, int y, int w, int h, uint flags);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    protected override bool ShowWithoutActivation { get { return true; } }
    // Windows Forms would rescale the bounds of a banner on a screen whose scale differs from the primary's.
    protected override void OnDpiChanged(System.Windows.Forms.DpiChangedEventArgs e) { }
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

if ($MyInvocation.InvocationName -eq '.') { return }

function Show-BannerInFront {
    foreach ($form in $forms) {
        # HWND_TOPMOST; SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
        if (-not [RealRunBanner]::SetWindowPos($form.Handle, [IntPtr](-1), 0, 0, 0, 0, 0x1 -bor 0x2 -bor 0x10)) { throw 'SetWindowPos failed' }
        $form.Refresh()
        $form.Controls[0].Refresh()
        if (-not [RealRunBanner]::IsWindowVisible($form.Handle)) { throw 'a banner is not visible' }
    }
}

$failure = $null
$redAt = $null
try {
    # Without this a failure in a window callback opens the Windows Forms error dialog.
    [System.Windows.Forms.Application]::SetUnhandledExceptionMode('ThrowException')
    # DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE = -3, before the screens are read. Not V2 (-4): under it
    # Windows Forms rescales the label font on a screen whose scale differs from the primary's.
    $null = [RealRunBanner]::SetThreadDpiAwarenessContext([IntPtr](-3))
    $forms = @(foreach ($screen in [System.Windows.Forms.Screen]::AllScreens) { New-BannerForm $screen.Bounds $options.Lead })
    foreach ($form in $forms) { $form.Show() }
    Show-BannerInFront
    [Console]::Out.WriteLine("banner shown n=$($forms.Count)")

    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $timer = [System.Windows.Forms.Timer]::new()
    $timer.Interval = 500
    $timer.add_Tick({
            try {
                $now = $clock.Elapsed.TotalSeconds
                if ($parent.get_HasExited() -or
                    ($options.MaxSeconds -gt 0 -and $null -ne $redAt -and $now - $redAt -ge $options.MaxSeconds)) {
                    [System.Windows.Forms.Application]::Exit()
                    return
                }
                if ($null -ne $redAt) { return }
                $left = [int][Math]::Ceiling($options.Lead - $now)
                $look = Get-BannerLook $left
                foreach ($form in $forms) {
                    $form.BackColor = $look.Back
                    $form.Controls[0].ForeColor = $look.Fore
                    $form.Controls[0].Text = $look.Text
                }
                if ($left -lt 1) {
                    Show-BannerInFront
                    [Console]::Out.WriteLine('banner red')
                    $script:redAt = $now
                }
            }
            catch {
                $script:failure = $_
                [System.Windows.Forms.Application]::Exit()
            }
        })
    $timer.Start()
    [System.Windows.Forms.Application]::Run()
    if ($failure) { throw $failure }
}
catch { Exit-With 1 "error $($_.Exception.GetBaseException().Message)" }
exit 0

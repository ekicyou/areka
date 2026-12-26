<#
.SYNOPSIS
  Self-test of the parts for real-machine runs (tools/real-run-banner.ps1). Exit code 0 = all
  passed, 1 = a failure.

.DESCRIPTION
  pwsh -NoProfile -File tools/real-run.selftest.ps1

  Builds the banner forms for fake screens and drops them without showing them, and starts the
  banner tool only with arguments that end it before any window. Shows no window, sends no input,
  takes no desk. Prints one line per check, ASCII only:
    ok selftest <name>  /  FAIL selftest <name>: <reason>
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'tool-common.ps1')
. (Join-Path $PSScriptRoot 'real-run-banner.ps1')

function Assert([bool]$Cond, [string]$Why) { if (-not $Cond) { throw $Why } }

function New-Rect([int[]]$V) { [System.Drawing.Rectangle]::new($V[0], $V[1], $V[2], $V[3]) }

function Get-CheckLine([string]$Name, [scriptblock]$Body) {
    try { $null = & $Body; "ok selftest $Name" }
    catch { "FAIL selftest ${Name}: $(Show-Ascii $_.Exception.Message 0)" }
}

# あと 20 秒で実機の試験を始めます・手を離してください
$leadText = "`u{3042}`u{3068} 20 `u{79D2}`u{3067}`u{5B9F}`u{6A5F}`u{306E}`u{8A66}`u{9A13}`u{3092}`u{59CB}`u{3081}`u{307E}`u{3059}`u{30FB}`u{624B}`u{3092}`u{96E2}`u{3057}`u{3066}`u{304F}`u{3060}`u{3055}`u{3044}"
# 実機の試験中・マウスとキーボードに触らないでください
$redText = "`u{5B9F}`u{6A5F}`u{306E}`u{8A66}`u{9A13}`u{4E2D}`u{30FB}`u{30DE}`u{30A6}`u{30B9}`u{3068}`u{30AD}`u{30FC}`u{30DC}`u{30FC}`u{30C9}`u{306B}`u{89E6}`u{3089}`u{306A}`u{3044}`u{3067}`u{304F}`u{3060}`u{3055}`u{3044}"

# Beyond any real process id, so a banner that wrongly gets past its argument checks still ends.
$noProcess = '2147483647'

function Assert-BannerRefusal([string[]]$Arguments, [int]$Code, [string]$Line) {
    $r = Invoke-Utf8Child pwsh (@('-NoProfile', '-File', (Join-Path $PSScriptRoot 'real-run-banner.ps1')) + $Arguments)
    Assert ($r.Code -eq $Code) "[$Arguments]: exit $($r.Code), wanted $Code"
    Assert ($r.Out -cmatch "\A$Line\r?\n\z") "[$Arguments]: stdout $($r.Out)"
    Assert ($r.ErrLines.Count -eq 0) "[$Arguments]: stderr $($r.ErrLines)"
}

$screens = @(
    @{ Screen = @(0, 0, 2880, 1800); Banner = @(0, 0, 1152, 56) }
    @{ Screen = @(-1920, 200, 1920, 1200); Banner = @(-1920, 200, 768, 38) }
    @{ Screen = @(2880, -100, 1080, 1920); Banner = @(2880, -100, 432, 60) }
    @{ Screen = @(0, 0, 1920, 1080); Banner = @(0, 0, 768, 34) }
)
$forms = [System.Collections.Generic.List[System.Windows.Forms.Form]]::new()

$checks = [ordered]@{
    'banner per screen'       = {
        foreach ($s in $screens) { $forms.Add((New-BannerForm (New-Rect $s.Screen) 20)) }
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        for ($i = 0; $i -lt $screens.Count; $i++) {
            $b = $forms[$i].Bounds
            $got = "$($b.X),$($b.Y),$($b.Width),$($b.Height)"
            Assert ($got -eq ($screens[$i].Banner -join ',')) "screen $($screens[$i].Screen -join ','): banner $got"
        }
    }
    'banner window settings'  = {
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        $styles = [ordered]@{ LAYERED = 0x80000; TRANSPARENT = 0x20; TOOLWINDOW = 0x80; NOACTIVATE = 0x8000000; TOPMOST = 0x8 }
        foreach ($f in $forms) {
            foreach ($k in $styles.Keys) { Assert (($f.BannerExStyle -band $styles[$k]) -ne 0) "no WS_EX_$k" }
            Assert $f.BannerShowsWithoutActivation 'ShowWithoutActivation is false'
            # Without its own handler Windows Forms rescales a banner on a screen whose scale differs from the primary's.
            Assert ([RealRunBanner].GetMethod('OnDpiChanged', [System.Reflection.BindingFlags]'Instance, NonPublic').DeclaringType -eq [RealRunBanner]) 'the form leaves OnDpiChanged to Windows Forms'
            Assert (-not $f.Visible -and -not $f.IsHandleCreated) 'a window was created'
        }
    }
    'banner texts fit'        = {
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        foreach ($f in $forms) {
            foreach ($t in $leadText, $redText) {
                $m = [System.Windows.Forms.TextRenderer]::MeasureText($t, $f.Controls[0].Font)
                Assert ($m.Width -le $f.Width * 0.95 -and $m.Height -le $f.Height) "text $($m.Width)x$($m.Height) in banner $($f.Width)x$($f.Height)"
            }
        }
        $size = $forms[3].Controls[0].Font.Size
        Assert ([Math]::Abs($size - 34 * 0.45) -lt 0.01) "font shrunk on 1920x1080: $size"
    }
    'banner texts and colors' = {
        $yellow = Get-BannerLook 20
        Assert ($yellow.Text -ceq $leadText) "20: $($yellow.Text)"
        Assert ($yellow.Back -eq 'Gold' -and $yellow.Fore -eq 'Black') "20: $($yellow.Back) $($yellow.Fore)"
        $last = Get-BannerLook 1
        Assert ($last.Text -ceq $leadText.Replace('20', '1')) "1: $($last.Text)"
        Assert ($last.Back -eq 'Gold' -and $last.Fore -eq 'Black') "1: $($last.Back) $($last.Fore)"
        $red = Get-BannerLook 0
        Assert ($red.Text -ceq $redText) "0: $($red.Text)"
        Assert ($red.Back -eq 'Firebrick' -and $red.Fore -eq 'White') "0: $($red.Back) $($red.Fore)"
        Assert ($forms.Count -eq $screens.Count) "banners: $($forms.Count)"
        foreach ($f in $forms) {
            $l = $f.Controls[0]
            Assert ($l.Text -ceq $leadText -and $f.BackColor.Name -eq 'Gold' -and $l.ForeColor.Name -eq 'Black') "first look: $($l.Text) $($f.BackColor.Name) $($l.ForeColor.Name)"
        }
    }
    'banner argument errors'  = {
        Assert-BannerRefusal @() 2 'error -ParentId [ -~]+'
        Assert-BannerRefusal @('-ParentId') 2 'error -ParentId [ -~]+'
        Assert-BannerRefusal @('-ParentId', 'abc') 2 'error -ParentId [ -~]+'
        Assert-BannerRefusal @('-ParentId', $noProcess, '-Lead', '0') 2 'error -Lead [ -~]+'
        Assert-BannerRefusal @('-ParentId', $noProcess, '-MaxSeconds', '0') 2 'error -MaxSeconds [ -~]+'
        Assert-BannerRefusal @('-ParentId', $noProcess, "-`u{5E2F}", '5') 2 'error unknown argument: -\\u5E2F'
    }
    'banner parent not found' = {
        Assert-BannerRefusal @('-ParentId', $noProcess) 1 'error [ -~]+'
    }
    # Called directly: the tool itself would show the banner if it wrongly got past this process.
    'banner parent not openable' = {
        $e = $null
        try { $null = Open-BannerParent 4 } catch { $e = $_.Exception.GetBaseException() }
        Assert ($null -ne $e) 'no error for the System process'
        Assert ($e -is [System.ComponentModel.Win32Exception] -and $e.NativeErrorCode -eq 5) "not access denied: $e"
    }
    'failure line is ASCII'   = {
        $line = Get-CheckLine 'x' { throw "boom `u{5E2F}" }
        Assert ($line -ceq 'FAIL selftest x: boom \u5E2F') $line
    }
}

$failed = 0
try {
    foreach ($name in $checks.Keys) {
        $line = Get-CheckLine $name $checks[$name]
        if ($line -clike 'FAIL *') { $failed++ }
        $line
    }
}
finally { foreach ($f in $forms) { $f.Dispose() } }
exit ([int]($failed -gt 0))

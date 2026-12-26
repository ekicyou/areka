<#
.SYNOPSIS
  Mouse input (SendInput) and screen capture at physical-pixel coordinates.

.DESCRIPTION
  Actions:
    move        move the cursor to (X, Y)
    click       move to (X, Y), left press, short pause, left release
    rightclick  move to (X, Y), right press, short pause, right release
    drag        left press at (X, Y), move to (X2, Y2) in -Steps steps (default 20), release
                with -Via "x,y;x,y": pass through these points in order, -Steps steps for
                each segment
                before any input the whole path is checked pixel by pixel; if a point is on no
                monitor, nothing is moved or pressed: exit 1 with
                'error drag path leaves the screens at x=<X> y=<Y>'
    shot        copy the rectangle (X, Y)-(X2, Y2) of the screen to the PNG file -Out
    cursor      move to (X, Y), then read the cursor shape (GetCursorInfo) and name it by
                comparing the handle with the 14 stock cursors (LoadCursorW(NULL, IDC_*));
                any other handle is 'custom'
                with -Press: left press at (X, Y), read and print the line with ' pressed=1',
                then left release and read again (the release is sent even if the read fails)
  With -TargetPid (click, rightclick, drag, cursor -Press): after the cursor move, the button is
  pressed only once the window at (X, Y) belongs to that process (its child windows count too).
  The window is read again every 20 ms for up to 1000 ms; then nothing is pressed: exit 1 with
  'error window at x=<X> y=<Y> belongs to pid=<n> (<name>), wanted pid=<n>'
  (pid=0 (none): no window there; (unknown): the process name cannot be read).
  drag checks the start point only.
  Coordinates are physical pixels of the virtual screen. Every call first makes the process
  per-monitor DPI aware (V2), so 200% and 150% monitors do not shift the coordinates.
  After each move the cursor position is read back (GetCursorPos); a mismatch is a failure
  (input is refused on a locked desktop or under a screen saver).
  A press is always followed by its release, even on an exception.
  The tool keeps no state and does not know about permission: callers send input only while
  they hold the exclusive-test desk and the developer allowed SendInput.

  Output (ASCII, one line):
    exit 0  ok <action> x=<X> y=<Y>
            ok cursor x=<X> y=<Y> shape=<ARROW|IBEAM|...|HELP|custom> handle=0x<hex>
            (with -Press: the same line with ' pressed=1' first, then the released line)
    exit 1  error <reason>
    exit 2  error <reason>   (missing or malformed arguments)

  Run: pwsh -NoProfile -File tools/mouse-input.ps1 -Action <action> -X <int> -Y <int>
         [-X2 <int> -Y2 <int>] [-Steps <int>] [-Via "<x>,<y>;<x>,<y>"]
         [-Out <absolute PNG path>] [-Press] [-TargetPid <int>]

  -SelfTest: no screen or input is touched. One line per item, 'ok selftest <name>' or
  'FAIL selftest <name>: <reason>'; exit 0 = all passed, 1 = any failed.
    release-in-finally       (syntax tree) the button release is sent from `finally`, never `catch`
    drag-path-off-screen     paths that leave two fake monitors are refused at the first such pixel
    drag-path-via            a point inside the monitors makes the refused path pass
    drag-path-checked-first  (syntax tree) drag checks the path before its first input
    press-target-wait        (fake clock) the wait ends at once on a match and at the time limit
    press-target-refused     a window of another process, or no window, is an error naming it
    press-target-checked     (syntax tree) every press comes after the cursor and window checks
#>
#Requires -Version 7
param(
    [string]$Action,
    [string]$X,
    [string]$Y,
    [string]$X2,
    [string]$Y2,
    [string]$Steps = '20',
    [string]$Via,
    [string]$TargetPid,
    [string]$Out,
    [switch]$Press,
    [switch]$SelfTest
)

Set-StrictMode -Version 3.0
$ErrorActionPreference = 'Stop'

# Show-Ascii (shared tool helpers)
. (Join-Path $PSScriptRoot 'tool-common.ps1')

# First pixel of the polyline $Points (x1,y1,x2,y2,...) that is on no monitor, as "x,y"; '' if none.
function Find-OffScreenPoint([int[]]$Points, [scriptblock]$OnScreen) {
    for ($k = 2; $k -lt $Points.Count; $k += 2) {
        $fromX = $Points[$k - 2]; $fromY = $Points[$k - 1]
        $dx = [long]$Points[$k] - $fromX; $dy = [long]$Points[$k + 1] - $fromY
        $length = [math]::Max([long]1, [math]::Max([math]::Abs($dx), [math]::Abs($dy)))
        for ($i = 0; $i -le $length; $i++) {
            $atX = $fromX + [int]($dx * $i / $length)
            $atY = $fromY + [int]($dy * $i / $length)
            if (-not (& $OnScreen $atX $atY)) { return "$atX,$atY" }
        }
    }
    return ''
}

# How long a press waits for the target's window, and how often it looks.
$PRESS_WAIT_MS = 1000
$PRESS_POLL_MS = 20

# Reads the pid of the window until it is $Want or the time is up; returns the last pid read.
function Wait-TargetWindow([int]$Want, [scriptblock]$ReadPid, [scriptblock]$Clock, [scriptblock]$Sleep) {
    $start = & $Clock
    while ($true) {
        $found = & $ReadPid
        if ($found -eq $Want -or (& $Clock) - $start -ge $PRESS_WAIT_MS) { return $found }
        & $Sleep $PRESS_POLL_MS
    }
}

# Throws unless the window at the point belongs to -TargetPid; does nothing without -TargetPid.
function Assert-PressTarget([int]$AtX, [int]$AtY) {
    if ($wantPid -eq 0) { return }
    $found = Wait-TargetWindow $wantPid { [AkMouseInputW32]::WindowPid($AtX, $AtY) } { [Environment]::TickCount64 } { Start-Sleep -Milliseconds $args[0] }
    if ($found -eq $wantPid) { return }
    $name = if ($found -eq 0) { 'none' } else { (Get-Process -Id $found -ErrorAction SilentlyContinue)?.ProcessName }
    throw "window at x=$AtX y=$AtY belongs to pid=$found ($($name ? $name : 'unknown')), wanted pid=$wantPid"
}

# ---- -SelfTest (before argument checks and the Win32 type; touches no screen or input) -------
if ($SelfTest) {
    $failed = 0
    function Test-Item([string]$Name, [scriptblock]$Body) {
        try { $null = & $Body; Write-Output "ok selftest $Name" }
        catch { Write-Output "FAIL selftest ${Name}: $(Show-Ascii $_.Exception.Message 0)"; $script:failed++ }
    }
    $tokens = $null; $errs = $null
    $ast = [System.Management.Automation.Language.Parser]::ParseFile($PSCommandPath, [ref]$tokens, [ref]$errs)
    $try = $ast.Find({ param($n) $n -is [System.Management.Automation.Language.TryStatementAst] -and
            $n.Body.Find({ param($m) $m -is [System.Management.Automation.Language.SwitchStatementAst] }, $true) }, $true)

    Test-Item 'release-in-finally' {
        $isSend = { param($n) $n -is [System.Management.Automation.Language.InvokeMemberExpressionAst] -and "$($n.Member)" -eq 'SendInput' }
        $isPressed = { param($n) $n -is [System.Management.Automation.Language.VariableExpressionAst] -and $n.VariablePath.UserPath -eq 'pressed' }
        if ($errs.Count -gt 0) { throw 'script has parse errors' }
        if (-not $try) { throw 'no try around the action switch' }
        if (-not $try.Finally) { throw 'try has no finally' }
        if (-not $try.Finally.Find($isSend, $true)) { throw 'finally does not send the release (SendInput)' }
        if (-not $try.Finally.Find($isPressed, $true)) { throw 'finally does not read the pressed-button variable' }
        foreach ($c in $try.CatchClauses) {
            if ($c.Body.Find($isSend, $true)) { throw 'catch sends input (the release must be in finally)' }
        }
    }

    # two monitors whose top edges differ: left (-2560,195)-(0,1795), right (0,0)-(2880,1800)
    $twoScreens = { param($AtX, $AtY)
        ($AtX -ge 0 -and $AtX -lt 2880 -and $AtY -ge 0 -and $AtY -lt 1800) -or
        ($AtX -ge -2560 -and $AtX -lt 0 -and $AtY -ge 195 -and $AtY -lt 1795) }
    function Assert-Path([int[]]$Points, [string]$Want) {
        $got = Find-OffScreenPoint $Points $twoScreens
        if ("$got" -cne $Want) { throw "path $($Points -join ',') gave '$got', wanted '$Want'" }
    }
    Test-Item 'drag-path-off-screen' {
        Assert-Path @(-300, 300, 300, 50) '-46,194'
        Assert-Path @(300, 50, -300, 300) '-1,175'
        Assert-Path @(10, 1700, 10, 1800) '10,1800'
        Assert-Path @(10, -1, 10, 5) '10,-1'
        Assert-Path @(5, -1, 5, -1) '5,-1'
        Assert-Path @(300, 300, -300, 300, -300, 100, -300, 300) '-300,194'
        Assert-Path @(-2147483648, 0, 2147483647, 0) '-2147483648,0'
    }
    Test-Item 'drag-path-via' {
        Assert-Path @(-300, 300, 300, 300, 300, 50) ''
        Assert-Path @(-300, 640, -1000, 640) ''
    }
    Test-Item 'drag-path-checked-first' {
        $drag = $try.Body.Find({ param($n) $n -is [System.Management.Automation.Language.SwitchStatementAst] }, $true).Clauses |
            Where-Object { "$($_.Item1)" -ceq "'drag'" } | ForEach-Object Item2
        if (-not $drag) { throw 'no drag branch' }
        $calls = $drag.FindAll({ param($n) $n -is [System.Management.Automation.Language.CommandAst] }, $true)
        $check = $calls | Where-Object { $_.GetCommandName() -eq 'Find-OffScreenPoint' } | Select-Object -First 1
        $send = $calls | Where-Object { $_.GetCommandName() -eq 'Send-Mouse' } | Select-Object -First 1
        $refuse = $drag.Find({ param($n) $n -is [System.Management.Automation.Language.ThrowStatementAst] }, $true)
        if (-not $check) { throw 'the drag branch does not check the path' }
        if (-not $refuse) { throw 'the drag branch does not refuse a bad path' }
        if (-not $send) { throw 'the drag branch sends nothing' }
        if ($check.Extent.StartOffset -gt $refuse.Extent.StartOffset -or
            $refuse.Extent.StartOffset -gt $send.Extent.StartOffset) { throw 'the path check comes after the first input' }
    }

    # Runs Wait-TargetWindow for pid 42 on a fake clock; the n-th read gives the n-th pid, then the last one again.
    function Invoke-FakeWait([int[]]$Pids) {
        $t = @{ Now = 0; Reads = 0; Sleeps = 0 }
        $t.Found = Wait-TargetWindow 42 {
            if ($t.Reads -gt 10000) { throw 'the wait does not end' }
            $Pids[[math]::Min($t.Reads++, $Pids.Count - 1)]
        } { $t.Now } { $t.Now += $args[0]; $t.Sleeps++ }
        return $t
    }
    Test-Item 'press-target-wait' {
        $t = Invoke-FakeWait 7, 0, 42
        if ($t.Found -ne 42 -or $t.Reads -ne 3 -or $t.Now -ne 40) { throw "third read: pid=$($t.Found) reads=$($t.Reads) ms=$($t.Now)" }
        $t = Invoke-FakeWait 42
        if ($t.Found -ne 42 -or $t.Reads -ne 1 -or $t.Sleeps -ne 0) { throw "first read: pid=$($t.Found) reads=$($t.Reads) sleeps=$($t.Sleeps)" }
        $t = Invoke-FakeWait 7, 8
        if ($t.Found -ne 8 -or $t.Now -ne $PRESS_WAIT_MS) { throw "time out: pid=$($t.Found) ms=$($t.Now)" }
    }
    Test-Item 'press-target-refused' {
        function Wait-TargetWindow { $found }
        function Get-Refusal { try { $null = Assert-PressTarget -5 6; '' } catch { $_.Exception.Message } }
        $wantPid = 42
        foreach ($case in @(@(42, ''), @($PID, 'pwsh'), @(0, 'none'), @(2147483647, 'unknown'))) {
            $found, $name = $case
            $want = if ($name) { "window at x=-5 y=6 belongs to pid=$found ($name), wanted pid=42" } else { '' }
            $got = Get-Refusal
            if ($got -cne $want) { throw "pid=$found gave '$got', wanted '$want'" }
        }
        $wantPid = 0
        $found = 7
        if ($got = Get-Refusal) { throw "without a target: $got" }
    }
    Test-Item 'press-target-checked' {
        $isCall = { param($n) $n -is [System.Management.Automation.Language.CommandAst] }
        # anything but a plain move or a release counts as a press
        $isPress = { $_.GetCommandName() -eq 'Send-Mouse' -and "$($_.CommandElements[-1])" -notin '0', '$up', '$LEFTUP', '$RIGHTUP' }
        $seen = 0
        foreach ($clause in $try.Body.Find({ param($n) $n -is [System.Management.Automation.Language.SwitchStatementAst] }, $true).Clauses) {
            $calls = @($clause.Item2.FindAll($isCall, $true))
            foreach ($press in $calls | Where-Object $isPress) {
                $seen++
                $at = "line $($press.Extent.StartLineNumber)"
                $before = @($calls | Where-Object { $_.Extent.StartOffset -lt $press.Extent.StartOffset })
                $moved = $before | Where-Object { $_.GetCommandName() -eq 'Send-Mouse' } | Select-Object -Last 1
                if (-not $moved) { throw "${at}: no cursor move before the press" }
                $since = @($before | Where-Object { $_.Extent.StartOffset -gt $moved.Extent.StartOffset })
                $readBack = $since | Where-Object { $_.GetCommandName() -eq 'Assert-CursorAt' } | Select-Object -First 1
                # in a block that holds the press too, so a check under some other `if` does not count
                $check = $since | Where-Object { $_.GetCommandName() -eq 'Assert-PressTarget' -and
                    "$($_.CommandElements[1..2])" -ceq "$($press.CommandElements[1..2])" -and
                    $_.Parent.Parent.Extent.EndOffset -gt $press.Extent.EndOffset } | Select-Object -First 1
                if (-not $check) { throw "${at}: no Assert-PressTarget between the cursor move and the press" }
                if (-not $readBack -or $readBack.Extent.StartOffset -gt $check.Extent.StartOffset) { throw "${at}: the window is checked before the cursor position" }
            }
        }
        $all = @($ast.FindAll($isCall, $true) | Where-Object $isPress).Count
        if ($seen -eq 0 -or $seen -ne $all) { throw "$seen presses in the action branches, $all in the script" }
    }
    exit [int]($failed -gt 0)
}

function Exit-With([int]$Code, [string]$Line) {
    # Exception messages can be localized; the terminal gets ASCII only.
    Write-Output (Show-Ascii $Line 0)
    exit $Code
}

function ConvertTo-Int([string]$Name, [string]$Text) {
    $value = 0
    if ([string]::IsNullOrEmpty($Text) -or -not [int]::TryParse($Text, [ref]$value)) {
        Exit-With 2 "error -$Name needs an integer"
    }
    return $value
}

# ---- arguments ---------------------------------------------------------------
$actions = @('move', 'click', 'rightclick', 'drag', 'shot', 'cursor')
if ($actions -notcontains $Action) {
    Exit-With 2 "error -Action must be one of: $($actions -join ', ')"
}
if ($Press -and $Action -ne 'cursor') { Exit-With 2 'error -Press works only with -Action cursor' }
$hasVia = $PSBoundParameters.ContainsKey('Via')
if ($hasVia -and $Action -ne 'drag') { Exit-With 2 'error -Via works only with -Action drag' }
$wantPid = 0  # 0 = no -TargetPid
if ($PSBoundParameters.ContainsKey('TargetPid')) {
    if ($Action -notin @('click', 'rightclick', 'drag') -and -not $Press) {
        Exit-With 2 'error -TargetPid works only with -Action click, rightclick, drag, or cursor with -Press'
    }
    $wantPid = ConvertTo-Int 'TargetPid' $TargetPid
    if ($wantPid -lt 1) { Exit-With 2 'error -TargetPid must be 1 or more' }
}
$px = ConvertTo-Int 'X' $X
$py = ConvertTo-Int 'Y' $Y
$needEnd = $Action -in @('drag', 'shot')
if ($needEnd) {
    $px2 = ConvertTo-Int 'X2' $X2
    $py2 = ConvertTo-Int 'Y2' $Y2
}
$stepCount = ConvertTo-Int 'Steps' $Steps
if ($stepCount -lt 1) { Exit-With 2 'error -Steps must be 1 or more' }
if ($Action -eq 'drag') {
    $route = @($px, $py)
    if ($hasVia) {
        if ($Via -cnotmatch '\A-?[0-9]+,-?[0-9]+(;-?[0-9]+,-?[0-9]+)*\z') { Exit-With 2 'error -Via needs "x,y" or "x,y;x,y" (integers)' }
        foreach ($number in $Via -split '[,;]') { $route += ConvertTo-Int 'Via' $number }
    }
    $route += $px2, $py2
}
if ($Action -eq 'shot') {
    if ($px2 -le $px -or $py2 -le $py) { Exit-With 2 'error shot needs X2 > X and Y2 > Y' }
    if ([string]::IsNullOrEmpty($Out) -or -not [System.IO.Path]::IsPathFullyQualified($Out)) {
        Exit-With 2 'error -Out needs an absolute path'
    }
    if (-not (Test-Path -LiteralPath (Split-Path -Parent $Out) -PathType Container)) {
        Exit-With 2 'error the parent folder of -Out does not exist'
    }
}

# ---- Win32 -------------------------------------------------------------------
# INPUT / MOUSEINPUT are copied from tools/perf/invoke-followup-checks.ps1 (passed on the real machine).
if (-not ('AkMouseInputW32' -as [type])) {
    Add-Type -TypeDefinition @"
using System;
using System.Runtime.InteropServices;

public class AkMouseInputW32 {
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr value);
    [DllImport("user32.dll")] public static extern bool GetCursorPos(out POINT pt);
    [DllImport("user32.dll", SetLastError=true)] public static extern uint SendInput(uint count, [In] INPUT[] inputs, int size);
    [DllImport("user32.dll")] public static extern int GetSystemMetrics(int index);
    [DllImport("user32.dll", SetLastError=true)] public static extern bool GetCursorInfo(ref CURSORINFO info);
    [DllImport("user32.dll")] public static extern IntPtr LoadCursorW(IntPtr instance, IntPtr id);
    [DllImport("user32.dll")] public static extern IntPtr GetDC(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern int ReleaseDC(IntPtr hwnd, IntPtr dc);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(POINT pt, uint flags);
    [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(POINT pt);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("gdi32.dll", SetLastError=true)] public static extern bool BitBlt(IntPtr dst, int x, int y, int w, int h, IntPtr src, int sx, int sy, uint rop);

    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
    [StructLayout(LayoutKind.Sequential)] public struct MOUSEINPUT {
        public int dx, dy; public uint mouseData, dwFlags, time; public IntPtr dwExtraInfo;
    }
    // On x64, INPUT is 40 bytes (type 4 + padding 4 + MOUSEINPUT 32). Adding the padding by hand
    // makes it 48 bytes and SendInput returns ERROR_INVALID_PARAMETER(87). Do not add it.
    [StructLayout(LayoutKind.Sequential)] public struct INPUT { public uint type; public MOUSEINPUT mi; }
    [StructLayout(LayoutKind.Sequential)] public struct CURSORINFO {
        public int cbSize; public uint flags; public IntPtr hCursor; public POINT ptScreenPos;
    }

    // 0 = MONITOR_DEFAULTTONULL
    public static bool OnScreen(int x, int y) { return MonitorFromPoint(new POINT { X = x, Y = y }, 0) != IntPtr.Zero; }
    // 0 = no window at the point (or it is gone)
    public static int WindowPid(int x, int y) {
        uint pid = 0;
        IntPtr hwnd = WindowFromPoint(new POINT { X = x, Y = y });
        if (hwnd != IntPtr.Zero) GetWindowThreadProcessId(hwnd, out pid);
        return (int)pid;
    }
    public static int InputSize() { return Marshal.SizeOf(typeof(INPUT)); }
}
"@
}

# DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2 = -4 (all coordinates below are physical pixels)
$null = [AkMouseInputW32]::SetThreadDpiAwarenessContext([IntPtr](-4))

$MOVE = 0x0001; $LEFTDOWN = 0x0002; $LEFTUP = 0x0004; $RIGHTDOWN = 0x0008; $RIGHTUP = 0x0010
$ABSOLUTE = 0x8000; $VIRTUALDESK = 0x4000
$vx = [AkMouseInputW32]::GetSystemMetrics(76)  # SM_XVIRTUALSCREEN
$vy = [AkMouseInputW32]::GetSystemMetrics(77)  # SM_YVIRTUALSCREEN
$vw = [AkMouseInputW32]::GetSystemMetrics(78)  # SM_CXVIRTUALSCREEN
$vh = [AkMouseInputW32]::GetSystemMetrics(79)  # SM_CYVIRTUALSCREEN

function Send-Mouse([int]$AtX, [int]$AtY, [uint32]$Flags) {
    $item = New-Object AkMouseInputW32+INPUT
    $item.type = 0
    $mouse = New-Object AkMouseInputW32+MOUSEINPUT
    # Windows maps normalized n back to pixel (n * size) >> 16, so ceil(p * 65536 / size) lands on p exactly.
    $mouse.dx = [int][math]::Floor((([long]($AtX - $vx)) * 65536 + $vw - 1) / $vw)
    $mouse.dy = [int][math]::Floor((([long]($AtY - $vy)) * 65536 + $vh - 1) / $vh)
    $mouse.dwFlags = $Flags -bor $MOVE -bor $ABSOLUTE -bor $VIRTUALDESK
    $item.mi = $mouse
    $sent = [AkMouseInputW32]::SendInput(1, @($item), [AkMouseInputW32]::InputSize())
    if ($sent -ne 1) {
        $err = [System.Runtime.InteropServices.Marshal]::GetLastWin32Error()
        throw "SendInput refused (lasterr=$err; locked desktop or screen saver?)"
    }
}

function Assert-CursorAt([int]$AtX, [int]$AtY) {
    Start-Sleep -Milliseconds 30
    $p = New-Object AkMouseInputW32+POINT
    $null = [AkMouseInputW32]::GetCursorPos([ref]$p)
    if ($p.X -ne $AtX -or $p.Y -ne $AtY) {
        throw "cursor at x=$($p.X) y=$($p.Y), wanted x=$AtX y=$AtY (input refused or point off screen)"
    }
}

function Read-CursorLine {
    $info = New-Object AkMouseInputW32+CURSORINFO
    $info.cbSize = [System.Runtime.InteropServices.Marshal]::SizeOf($info)
    if (-not [AkMouseInputW32]::GetCursorInfo([ref]$info)) {
        throw "GetCursorInfo failed (lasterr=$([System.Runtime.InteropServices.Marshal]::GetLastWin32Error()))"
    }
    $stock = [ordered]@{
        ARROW = 32512; IBEAM = 32513; WAIT = 32514; CROSS = 32515; UPARROW = 32516
        SIZENWSE = 32642; SIZENESW = 32643; SIZEWE = 32644; SIZENS = 32645; SIZEALL = 32646
        NO = 32648; HAND = 32649; APPSTARTING = 32650; HELP = 32651
    }
    $shape = 'custom'
    foreach ($name in $stock.Keys) {
        if ([AkMouseInputW32]::LoadCursorW([IntPtr]::Zero, [IntPtr]$stock[$name]) -eq $info.hCursor) { $shape = $name; break }
    }
    return ("ok cursor x=$px y=$py shape=$shape handle=0x{0:x}" -f $info.hCursor.ToInt64())
}

# ---- actions -----------------------------------------------------------------
$pressed = 0  # release flag still owed
try {
    switch ($Action) {
        'move' {
            Send-Mouse $px $py 0
            Assert-CursorAt $px $py
        }
        { $_ -in @('click', 'rightclick') } {
            $down = if ($Action -eq 'click') { $LEFTDOWN } else { $RIGHTDOWN }
            $up = if ($Action -eq 'click') { $LEFTUP } else { $RIGHTUP }
            Send-Mouse $px $py 0
            Assert-CursorAt $px $py
            Assert-PressTarget $px $py
            $pressed = $up
            Send-Mouse $px $py $down
            Start-Sleep -Milliseconds 80
            Send-Mouse $px $py $up
            $pressed = 0
        }
        'drag' {
            $off = Find-OffScreenPoint $route { [AkMouseInputW32]::OnScreen($args[0], $args[1]) }
            if ($off) {
                $offX, $offY = $off -split ','
                throw "drag path leaves the screens at x=$offX y=$offY"
            }
            Send-Mouse $px $py 0
            Assert-CursorAt $px $py
            Assert-PressTarget $px $py
            $pressed = $LEFTUP
            Send-Mouse $px $py $LEFTDOWN
            Start-Sleep -Milliseconds 80
            for ($k = 2; $k -lt $route.Count; $k += 2) {
                $fromX = $route[$k - 2]; $fromY = $route[$k - 1]
                for ($i = 1; $i -le $stepCount; $i++) {
                    Send-Mouse ($fromX + [int](($route[$k] - $fromX) * $i / $stepCount)) ($fromY + [int](($route[$k + 1] - $fromY) * $i / $stepCount)) 0
                    Start-Sleep -Milliseconds 20
                }
            }
            Assert-CursorAt $px2 $py2
            Send-Mouse $px2 $py2 $LEFTUP
            $pressed = 0
        }
        'shot' {
            Add-Type -AssemblyName System.Drawing
            $bmp = New-Object System.Drawing.Bitmap ($px2 - $px), ($py2 - $py)
            try {
                $g = [System.Drawing.Graphics]::FromImage($bmp)
                try {
                    # CopyFromScreen rejects CAPTUREBLT, which layered windows (Win32 menus) need to appear.
                    $screen = [AkMouseInputW32]::GetDC([IntPtr]::Zero)
                    $dst = $g.GetHdc()
                    try {
                        if (-not [AkMouseInputW32]::BitBlt($dst, 0, 0, $bmp.Width, $bmp.Height, $screen, $px, $py, 0x40CC0020)) {
                            throw "BitBlt failed (lasterr=$([System.Runtime.InteropServices.Marshal]::GetLastWin32Error()))"
                        }
                    } finally { $g.ReleaseHdc($dst); $null = [AkMouseInputW32]::ReleaseDC([IntPtr]::Zero, $screen) }
                } finally { $g.Dispose() }
                $bmp.Save($Out, [System.Drawing.Imaging.ImageFormat]::Png)
            } finally { $bmp.Dispose() }
        }
        'cursor' {
            Send-Mouse $px $py 0
            Assert-CursorAt $px $py
            if ($Press) {
                Assert-PressTarget $px $py
                $pressed = $LEFTUP  # the finally below releases if the read throws
                Send-Mouse $px $py $LEFTDOWN
                Start-Sleep -Milliseconds 80
                Write-Output ((Read-CursorLine) + ' pressed=1')
                Send-Mouse $px $py $LEFTUP
                $pressed = 0
                Start-Sleep -Milliseconds 30
            }
            Exit-With 0 (Read-CursorLine)
        }
    }
} catch {
    Exit-With 1 "error $($_.Exception.Message)"
} finally {
    if ($pressed -ne 0) {
        # never leave a button held down (runs on success, failure and exit)
        $release = New-Object AkMouseInputW32+INPUT
        $release.type = 0
        $releaseMouse = New-Object AkMouseInputW32+MOUSEINPUT
        $releaseMouse.dwFlags = $pressed  # relative 0,0: release where the cursor is
        $release.mi = $releaseMouse
        $null = [AkMouseInputW32]::SendInput(1, @($release), [AkMouseInputW32]::InputSize())
    }
}
Exit-With 0 "ok $Action x=$px y=$py"

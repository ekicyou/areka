<#
.SYNOPSIS
  Runs one real-machine run that takes the mouse and keyboard under the hands-off banner.

.DESCRIPTION
  pwsh -NoProfile -File tools/real-run.ps1 [-Desk "<what the run is>"] -- <command> [args...]

    -Desk      take the exclusive-test desk of areka-impl-watch for the run and give it back after
               it. Waits for the turn without a limit. A desk the session already holds is used as
               it is and not given back. Needs AREKA_IMPL_WATCH_HOME and a live watch of the session
               (doc/impl-watch.md); refused while the session holds the merge desk.
    <command>  an executable (a script as: pwsh -NoProfile -File <path>). Everything after the first
               -- reaches it unchanged, a second -- included.

  Order: desk, banner (tools/real-run-banner.ps1) with 20 seconds of countdown, wait until the mouse
  and keyboard stay unused for 3 seconds (at most 90), the command once, banner away, desk back. The
  command runs in the caller's folder with the caller's input and output, for as long as it takes. A
  second real-run of the same worktree is refused. It reads the mouse and keyboard but sends no
  input, and it stops no process but its own banner.

  Exit code:
    90    the run did not start
    91    the run ended with 0, but the banner went away or could not be stopped, or the desk was
          not returned
    else  the exit code of the run
  The run may end with 90 or 91 itself; only the wrapper prints lines that begin with "real-run: ".

  Output of the wrapper (ASCII, one line each, on stdout):
    real-run: waiting for the test desk
    real-run: not started: <reason>
    real-run: FAIL the banner went away during the run (run exit code <n>)
    real-run: FAIL the banner was not stopped: <reason>
    real-run: FAIL the test desk was not returned: <reason>; run: <command that gives it back>

  Dot-source to get the functions only (shows no window, sends no input, prints nothing):
    . (Join-Path $PSScriptRoot 'real-run.ps1')

    Get-RawArguments    the command line of this process after the path of a script
    Split-RunArguments  the wrapper's own arguments and the command of the run; throws on bad ones
    Resolve-RunCommand  full path of an executable; throws when there is none
    Get-DeskNames       id and repository of the current folder for areka-impl-watch
    Enter-RunLock       the lock that lets one real-run per worktree run
    Start-LineProcess, Wait-ProcessLine, Test-LineProcess, Stop-LineProcess
                        a windowless pwsh child whose output lines are awaited with a time limit
    Invoke-RunCommand   runs a command on the caller's input and output, returns its exit code
    Read-Hands          cursor position, keys and mouse buttons as they are now
    Wait-HandsOff       waits until the mouse and keyboard stay unused for 3 seconds, at most 90
    Read-DeskStatus     what the output of "areka-impl-watch.exe status" says about one session
    Invoke-RealRun      desk, banner, hands-off wait, the run and the cleanup, in that order;
                        everything outside goes through a table of script blocks
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'tool-common.ps1')

$runLockName = "Local\areka-real-run-$((Split-Path -Leaf (Split-Path -Parent $PSScriptRoot)).ToLowerInvariant())"

# $args would split an argument like -Quiet:x in two.
function Get-RawArguments([string]$ScriptPath) {
    $line = [Environment]::GetCommandLineArgs()
    for ($i = 1; $i -lt $line.Count; $i++) {
        if ($line[$i] -and [IO.Path]::GetFullPath($line[$i]) -eq $ScriptPath) { return $line | Select-Object -Skip ($i + 1) }
    }
    throw "call it as: pwsh -NoProfile -File $ScriptPath ..."
}

# $Argv: what Get-RawArguments returns.
# Returns @{ Purpose = '' without -Desk; Command = [string[]] }.
function Split-RunArguments([string[]]$Argv) {
    $at = [Array]::IndexOf($Argv, '--')
    if ($at -lt 0) { throw 'no -- before the command of the run' }
    $own = @($Argv | Select-Object -First $at)
    [string[]]$command = @($Argv | Select-Object -Skip ($at + 1))
    $purpose = ''
    if ($own.Count -gt 0) {
        if ($own[0] -ne '-Desk') { throw "unknown argument: $($own[0])" }
        if ($own.Count -lt 2 -or [string]::IsNullOrWhiteSpace($own[1])) { throw '-Desk needs a text that says what the run is' }
        if ($own.Count -gt 2) { throw "unknown argument: $($own[2])" }
        $purpose = $own[1]
    }
    if ($command.Count -eq 0 -or -not $command[0]) { throw 'no command after --' }
    @{ Purpose = $purpose; Command = $command }
}

function Resolve-RunCommand([string]$Name) {
    # Escaped: a name with * would find some other program.
    $found = Get-Command -Name ([WildcardPattern]::Escape($Name)) -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1
    if ($null -eq $found) { throw "command not found: $Name (an executable is needed; a script as pwsh -NoProfile -File <path>)" }
    $found.Source
}

# The same names as every session uses (doc/impl-watch.md). Returns @{ Id; Repo }.
function Get-DeskNames {
    $revParse = { param([string[]]$Words)
        $r = Invoke-Utf8Child git (@('rev-parse') + $Words)
        if ($r.Code -ne 0) { throw "git rev-parse exited with $($r.Code) $($r.ErrLines)" }
        $r.Out.TrimEnd()
    }
    $names = @{
        Id   = Split-Path -Leaf (& $revParse '--show-toplevel')
        Repo = Split-Path -Leaf (Split-Path -Parent (& $revParse '--path-format=absolute', '--git-common-dir'))
    }
    foreach ($name in $names.Values) {
        if ($name -cnotmatch '\A[A-Za-z0-9._-]{1,100}\z') { throw "areka-impl-watch does not take the name '$name'" }
    }
    $names
}

# Returns the taken lock or $null. The caller keeps the object: the lock is gone when it is collected.
function Enter-RunLock([string]$Name) {
    $mutex = [System.Threading.Mutex]::new($false, $Name)
    try { $taken = $mutex.WaitOne(0) }
    catch [System.Threading.AbandonedMutexException] { $taken = $true }
    if ($taken) { $mutex } else { $mutex.Dispose() }
}

function Start-LineProcess([string[]]$Arguments) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new((Resolve-RunCommand 'pwsh'))
    foreach ($a in $Arguments) { $psi.ArgumentList.Add($a) }
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $true
    @{ Process = [System.Diagnostics.Process]::Start($psi); Line = $null }
}

# Returns '' when a line that begins with $Head came, else the reason. The limit covers the whole wait.
function Wait-ProcessLine([hashtable]$Child, [string]$Head, [int]$Seconds) {
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while ($clock.Elapsed.TotalSeconds -lt $Seconds) {
        # Kept in the handle: a stream allows one open read, and this one may outlast the wait.
        $Child.Line ??= $Child.Process.StandardOutput.ReadLineAsync()
        # Short waits: Ctrl+C is seen only between them.
        if (-not $Child.Line.Wait(100)) { continue }
        $line = $Child.Line.Result
        $Child.Line = $null
        if ($null -eq $line) { return 'the banner process ended' }
        if ($line.StartsWith($Head, [StringComparison]::Ordinal)) { return '' }
        if ($line.StartsWith('error ', [StringComparison]::Ordinal)) { return $line }
    }
    "no line '$Head' in $Seconds s"
}

function Test-LineProcess([hashtable]$Child) { -not $Child.Process.get_HasExited() }

# Does nothing to a child that has ended.
function Stop-LineProcess([hashtable]$Child) {
    $Child.Process.Kill()
    if (-not $Child.Process.WaitForExit(5000)) { throw "process $($Child.Process.Id) is still there 5 s after the kill" }
}

# $Command[0]: a full path. Throws only when the command cannot be started.
function Invoke-RunCommand([string[]]$Command) {
    $psi = [System.Diagnostics.ProcessStartInfo]::new($Command[0])
    foreach ($a in $Command | Select-Object -Skip 1) { $psi.ArgumentList.Add($a) }
    $psi.WorkingDirectory = (Get-Location -PSProvider FileSystem).ProviderPath
    $psi.UseShellExecute = $false
    $process = [System.Diagnostics.Process]::Start($psi)
    $process.WaitForExit()
    $process.get_ExitCode()
}

# What Wait-HandsOff reads. Throws when the cursor cannot be read.
function Read-Hands {
    if (-not ('RealRunHands' -as [type])) {
        Add-Type -TypeDefinition @'
using System; using System.Runtime.InteropServices;
public static class RealRunHands {
    [StructLayout(LayoutKind.Sequential)] struct POINT { public int X, Y; }
    [DllImport("user32.dll", SetLastError = true)] static extern bool GetCursorPos(out POINT p);
    [DllImport("user32.dll")] static extern short GetAsyncKeyState(int key);
    public static string Cursor() {
        POINT p;
        if (!GetCursorPos(out p)) throw new InvalidOperationException("GetCursorPos failed with error " + Marshal.GetLastWin32Error() + " (cursor not readable, is the screen locked?)");
        return p.X + "," + p.Y;
    }
    // One digit per virtual key 1 to 254. Only the "down now" bit: the "pressed since the last call" bit changes by being read.
    public static string Keys() {
        var keys = new char[254];
        for (int i = 0; i < keys.Length; i++) keys[i] = GetAsyncKeyState(i + 1) < 0 ? '1' : '0';
        return new string(keys);
    }
}
'@
    }
    $keys = [RealRunHands]::Keys()
    # Virtual keys 1, 2, 4, 5 and 6 are the mouse buttons; 3 is Ctrl+Break.
    @{ State = "$([RealRunHands]::Cursor()) $keys"; ButtonDown = $keys.Remove(6).Remove(2, 1).Contains('1') }
}

# $Read -> @{ State = [string]; ButtonDown = [bool] }, throws when it cannot read; State holds the
# cursor position and the state of every key. $Clock -> milliseconds. $Sleep takes milliseconds.
# Returns '' when the run may start, else the reason. A key reported down all the time does not
# change State, so it does not count as use.
function Wait-HandsOff([scriptblock]$Read, [scriptblock]$Clock, [scriptblock]$Sleep) {
    $start = $quietSince = & $Clock
    $last = ''
    while ($true) {
        try {
            $seen = & $Read
            $state = [string]$seen.State
            $buttonDown = [bool]$seen.ButtonDown
        }
        catch { return "cannot read the mouse and keyboard: $($_.Exception.GetBaseException().Message)" }
        $now = & $Clock
        # Ordinal: -ne ignores some characters.
        if ($buttonDown -or -not [string]::Equals($state, $last)) { $quietSince = $now }
        $last = $state
        if ($now - $quietSince -ge 3000) { return '' }
        if ($now - $start -ge 90000) { return 'the mouse or keyboard was still in use after 90 s' }
        & $Sleep 100
    }
}

# $Text: the whole output of status. Returns @{ WatchAlive; TestMine; TestQueued; MergeMine } of
# [bool]; what the text does not say is $false.
function Read-DeskStatus([string]$Text, [string]$Id, [string]$Repo) {
    $lines = $Text -split '\r?\n'
    # status prints "none" for nobody, so an id of that name cannot be told apart.
    $isMine = { param([string]$Pattern)
        $Id -ne 'none' -and @($lines | Where-Object { $_ -cmatch $Pattern -and ($Matches[1] -split ',') -contains $Id }).Count -gt 0
    }
    @{
        # A mark after "working" (absent, awaiting-watch) means that the watch is not there.
        WatchAlive = @($lines | Where-Object { $_ -cmatch '^(\S+) (\S+) working$' -and $Matches[1] -eq $Id -and $Matches[2] -ceq $Repo }).Count -gt 0
        TestMine   = & $isMine '^participants=.* test=(\S+)'
        TestQueued = & $isMine '^test: .*\bqueue=(\S+)'
        MergeMine  = & $isMine '^merge \S+: holder=(\S+)'
    }
}

# Runs $Command once under the banner; with $Purpose it holds the exclusive-test desk meanwhile.
# Returns 90 = the run did not start, the run's own code when that is not 0, 91 = the run ended with
# 0 but the banner or the desk failed, else 0. $Ops, called only when needed ('' = no trouble):
#   Desk { [string[]] arguments of areka-impl-watch -> @{ Code; Out; ErrLines } }
#   Lock { -> [bool] }                 Run { [string[]] command -> exit code, throws if it cannot start }
#   BannerStart { -> handle }          BannerWait { handle, head of the line, seconds -> '' or a reason }
#   BannerAlive { handle -> [bool] }   BannerStop { handle }
#   HandsOff { -> '' or a reason }     Say { one line }
function Invoke-RealRun([string[]]$Command, [string]$Purpose, [string]$Id, [string]$Repo, [hashtable]$Ops) {
    $exe = "$env:AREKA_IMPL_WATCH_HOME\areka-impl-watch.exe"
    # A line that cannot be printed must not change the exit code or skip the cleanup.
    $say = { param([string]$Line) try { $null = & $Ops.Say (Show-Ascii "real-run: $Line" 0) } catch { } }
    $reasonOf = { param($Failure) $Failure.Exception.GetBaseException().Message }
    $deskFailure = { param([string]$Verb, $Reply)
        "areka-impl-watch $Verb exited with $($Reply.Code) $($Reply.Out) $($Reply.ErrLines)".Trim() -replace '\s+', ' '
    }
    $readDesk = {
        $reply = & $Ops.Desk @('status')
        if ($reply.Code -ne 0) { throw (& $deskFailure 'status' $reply) }
        Read-DeskStatus $reply.Out $Id $Repo
    }
    $noWatch = "no live watch for ${Id}; run in the background: `"$exe`" watch --id $Id --repo $Repo"

    $banner = $null
    $requested = $ran = $failed = $false
    $code = 90
    try {
        if (-not (& $Ops.Lock)) { throw 'another real-run of this worktree is already running' }
        if ($Purpose) {
            $desk = & $readDesk
            if ($desk.MergeMine) { throw "$Id holds the merge desk" }
            if ($desk.TestQueued) { throw "$Id is already in the queue for the test desk" }
            if (-not $desk.WatchAlive) { throw $noWatch }
            if (-not $desk.TestMine) {
                & $say 'waiting for the test desk'
                $requested = $true
                $reply = & $Ops.Desk @('request', '--id', $Id, '--repo', $Repo, '--desk', 'test', '--purpose', $Purpose, '--wait')
                if ($reply.Code -ne 0) {
                    # 3 = refused or already gone; cancel would then drop another request of this session.
                    if ($reply.Code -eq 3) { $requested = $false }
                    throw (& $deskFailure 'request' $reply)
                }
            }
        }
        $banner = & $Ops.BannerStart
        $why = & $Ops.BannerWait $banner 'banner shown' 60
        if ($why) { throw "the banner was not shown: $why" }
        $why = & $Ops.BannerWait $banner 'banner red' 30
        if ($why) { throw "the banner did not turn red: $why" }
        $why = & $Ops.HandsOff
        if ($why) { throw $why }
        if ($Purpose) {
            $desk = & $readDesk
            if (-not $desk.WatchAlive) { throw $noWatch }
            if (-not $desk.TestMine) { throw "$Id no longer holds the test desk" }
        }
        if (-not (& $Ops.BannerAlive $banner)) { throw 'the banner went away before the run' }

        # Set before the call: Ctrl+C during the run skips the catch and must still count as started.
        $ran = $true
        try { $code = [int](& $Ops.Run $Command | Select-Object -Last 1) } catch { $ran = $false; throw }
        $alive = try { & $Ops.BannerAlive $banner } catch { $false }
        if (-not $alive) {
            $failed = $true
            & $say "FAIL the banner went away during the run (run exit code $code)"
        }
    }
    catch { & $say "not started: $(& $reasonOf $_)" }
    finally {
        if ($null -ne $banner) {
            try { $null = & $Ops.BannerStop $banner }
            catch {
                $failed = $true
                & $say "FAIL the banner was not stopped: $(& $reasonOf $_)"
            }
        }
        if ($requested) {
            $giveBack = $ran ? @('return', '--id', $Id, '--desk', 'test') : @('cancel', '--id', $Id)
            try {
                $reply = & $Ops.Desk $giveBack
                # cancel ends with 3 when there is nothing left to drop.
                if ($reply.Code -ne 0 -and ($ran -or $reply.Code -ne 3)) { throw (& $deskFailure $giveBack[0] $reply) }
            }
            catch {
                $failed = $true
                & $say "FAIL the test desk was not returned: $(& $reasonOf $_); run: `"$exe`" $giveBack"
            }
        }
    }
    if ($ran -and $code -eq 0 -and $failed) { return 91 }
    $code
}

if ($MyInvocation.InvocationName -eq '.') { return }

$names = @{ Id = ''; Repo = '' }
try {
    $request = Split-RunArguments @(Get-RawArguments $PSCommandPath)
    $request.Command[0] = Resolve-RunCommand $request.Command[0]
    if ($request.Purpose) {
        if (-not $env:AREKA_IMPL_WATCH_HOME) { throw 'AREKA_IMPL_WATCH_HOME is empty (doc/impl-watch.md)' }
        $deskApp = "$env:AREKA_IMPL_WATCH_HOME\areka-impl-watch.exe"
        if (-not (Test-Path -LiteralPath $deskApp -PathType Leaf)) { throw "no desk app at $deskApp" }
        $names = Get-DeskNames
    }
}
catch {
    [Console]::Out.WriteLine((Show-Ascii "real-run: not started: $($_.Exception.GetBaseException().Message)" 0))
    exit 90
}

exit (Invoke-RealRun $request.Command $request.Purpose $names.Id $names.Repo @{
        Lock        = { $null -ne ($script:runLock = Enter-RunLock $runLockName) }
        Desk        = { param([string[]]$Words) Invoke-Utf8Child $deskApp $Words }
        BannerStart = { Start-LineProcess @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'real-run-banner.ps1'), '-ParentId', $PID) }
        BannerWait  = { param($Child, [string]$Head, [int]$Seconds) Wait-ProcessLine $Child $Head $Seconds }
        BannerAlive = { param($Child) Test-LineProcess $Child }
        BannerStop  = { param($Child) Stop-LineProcess $Child }
        HandsOff    = { Wait-HandsOff { Read-Hands } { [Environment]::TickCount64 } { param([int]$Ms) Start-Sleep -Milliseconds $Ms } }
        Run         = { param([string[]]$Words) Invoke-RunCommand $Words }
        Say         = { param([string]$Line) [Console]::Out.WriteLine($Line) }
    })

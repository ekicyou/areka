<#
heap-trace-broker.ps1 - elevated broker that only starts/stops the xperf heap trace with fixed arguments.

Installed (copied) by heap-trace-broker-install.ps1 into an admin-only folder and run by the scheduled
task "areka-heap-trace" (highest privileges). A non-elevated caller writes request.json into
%LOCALAPPDATA%\areka-heap-trace\ and runs `schtasks /run /tn areka-heap-trace`; the broker appends one
line "BROKER RESULT id=<id> action=<a> code=<n> detail=<text>" to result.txt in the same folder.

request.json: {"id":"<[A-Za-z0-9-]{1,64}>","action":"start|stop","pid":<int, start only>,"out_dir":"<abs path>"}
  - pid must be a running process named areka
  - out_dir must be an existing folder under C:\home\maz\git\areka\ that contains \target\perf\
  - start: kernel PROC_THREAD+LOADER+VIRT_ALLOC (stack: VirtualAlloc) and heap of that pid (stack: HeapAlloc+HeapRealloc)
  - stop : stops both and merges into out_dir\heap.etl (must not exist yet)

Kept ASCII-only and PowerShell 5.1 compatible: the task runs Windows PowerShell, not the Store pwsh alias.
-SelfTest checks the request validation only (no xperf, no elevation needed).
#>
param([switch]$SelfTest)

$ErrorActionPreference = 'Stop'
$XPERF = 'C:\Program Files (x86)\Windows Kits\10\Windows Performance Toolkit\xperf.exe'
$SESSION = 'AreKaHeap'
$ROOT = 'C:\home\maz\git\areka\'
$BUF = @('-BufferSize', '1024', '-MinBuffers', '128', '-MaxBuffers', '1024')

function Test-OutDir([string]$p) {
    if (-not $p) { return 'out_dir_missing' }
    if ($p -match '\.\.' -or $p -match '[\*\?"<>|]') { return 'out_dir_bad_chars' }
    if (-not [System.IO.Path]::IsPathRooted($p)) { return 'out_dir_not_absolute' }
    $full = [System.IO.Path]::GetFullPath($p)
    if (-not $full.StartsWith($ROOT, [System.StringComparison]::OrdinalIgnoreCase)) { return 'out_dir_outside_repo' }
    if ($full.IndexOf('\target\perf\', [System.StringComparison]::OrdinalIgnoreCase) -lt 0) { return 'out_dir_not_target_perf' }
    return ''
}

function Get-RequestError($req, [scriptblock]$ProcessName) {
    if ($null -eq $req) { return 'no_request' }
    if ([string]$req.id -notmatch '^[A-Za-z0-9-]{1,64}$') { return 'bad_id' }
    if ($req.action -cne 'start' -and $req.action -cne 'stop') { return 'bad_action' }
    $e = Test-OutDir ([string]$req.out_dir)
    if ($e) { return $e }
    if ($req.action -ceq 'start') {
        $pidText = [string]$req.pid
        if ($pidText -notmatch '^[0-9]{1,9}$') { return 'bad_pid' }
        $name = & $ProcessName ([int]$pidText)
        if ($name -cne 'areka') { return "pid_not_areka:$name" }
    }
    return ''
}

if ($SelfTest) {
    $ok = 0; $ng = 0
    function Check([string]$n, [bool]$c) { if ($c) { $script:ok++ } else { $script:ng++; Write-Output "selftest $n NG" } }
    $areka = { param($p) if ($p -eq 42) { 'areka' } else { 'notepad' } }
    $good = 'C:\home\maz\git\areka\.claude\worktrees\w\target\perf\idle-memory-growth\heap-2'
    function New-Req($id, $a, $p, $o) { [pscustomobject]@{ id = $id; action = $a; pid = $p; out_dir = $o } }
    Check 'start_ok' ((Get-RequestError (New-Req 'a1' 'start' 42 $good) $areka) -ceq '')
    Check 'stop_ok' ((Get-RequestError (New-Req 'a1' 'stop' $null $good) $areka) -ceq '')
    Check 'no_request' ((Get-RequestError $null $areka) -ceq 'no_request')
    Check 'bad_id' ((Get-RequestError (New-Req 'a 1;x' 'start' 42 $good) $areka) -ceq 'bad_id')
    Check 'bad_action' ((Get-RequestError (New-Req 'a1' 'Start' 42 $good) $areka) -ceq 'bad_action')
    Check 'bad_pid' ((Get-RequestError (New-Req 'a1' 'start' '42 -x' $good) $areka) -ceq 'bad_pid')
    Check 'pid_not_areka' ((Get-RequestError (New-Req 'a1' 'start' 7 $good) $areka) -ceq 'pid_not_areka:notepad')
    Check 'dotdot' ((Get-RequestError (New-Req 'a1' 'stop' $null ($good + '\..\..\..\x')) $areka) -ceq 'out_dir_bad_chars')
    Check 'outside' ((Get-RequestError (New-Req 'a1' 'stop' $null 'C:\Windows\target\perf\x') $areka) -ceq 'out_dir_outside_repo')
    Check 'not_target_perf' ((Get-RequestError (New-Req 'a1' 'stop' $null 'C:\home\maz\git\areka\src') $areka) -ceq 'out_dir_not_target_perf')
    Check 'relative' ((Get-RequestError (New-Req 'a1' 'stop' $null 'target\perf\x') $areka) -ceq 'out_dir_not_absolute')
    Check 'quote' ((Get-RequestError (New-Req 'a1' 'stop' $null ($good + '" -x')) $areka) -ceq 'out_dir_bad_chars')
    Write-Output "HEAP-TRACE-BROKER RESULT selftest ok=$ok ng=$ng"
    if ($ng -gt 0) { exit 1 } else { exit 0 }
}

$io = Join-Path $env:LOCALAPPDATA 'areka-heap-trace'
$resultFile = Join-Path $io 'result.txt'
function Write-Result([string]$id, [string]$action, [int]$code, [string]$detail) {
    $line = "BROKER RESULT id=$id action=$action code=$code detail=$($detail -replace '[\r\n]+', ' ')"
    Add-Content -LiteralPath $resultFile -Value $line -Encoding ASCII
}

$req = $null
try { $req = Get-Content -LiteralPath (Join-Path $io 'request.json') -Raw | ConvertFrom-Json } catch { $req = $null }
$procName = { param($p) $x = Get-Process -Id $p -ErrorAction SilentlyContinue; if ($x) { $x.ProcessName } else { '' } }
$err = Get-RequestError $req $procName
$id = if ($req -and [string]$req.id -match '^[A-Za-z0-9-]{1,64}$') { [string]$req.id } else { 'invalid' }
if ($err) { Write-Result $id 'refused' 2 $err; exit 2 }

$out = [System.IO.Path]::GetFullPath([string]$req.out_dir)
if (-not (Test-Path -LiteralPath $out -PathType Container)) { Write-Result $id $req.action 2 'out_dir_not_found'; exit 2 }
try {
    if ($req.action -ceq 'start') {
        $a = @('-on', 'PROC_THREAD+LOADER+VIRT_ALLOC', '-stackwalk', 'VirtualAlloc') + $BUF + @('-f', (Join-Path $out 'kernel.etl'),
            '-start', $SESSION, '-heap', '-Pids', ([string][int]$req.pid), '-stackwalk', 'HeapAlloc+HeapRealloc') + $BUF + @('-f', (Join-Path $out 'heap-raw.etl'))
    } else {
        $merged = Join-Path $out 'heap.etl'
        if (Test-Path -LiteralPath $merged) { Write-Result $id 'stop' 2 'heap_etl_exists'; exit 2 }
        $a = @('-stop', $SESSION, '-heap', '-stop', '-d', $merged)
    }
    $o = & $XPERF @a 2>&1
    $c = $LASTEXITCODE
    Write-Result $id $req.action $c (($o | Out-String).Trim())
    exit $c
} catch {
    Write-Result $id $req.action 1 $_.Exception.Message
    exit 1
}

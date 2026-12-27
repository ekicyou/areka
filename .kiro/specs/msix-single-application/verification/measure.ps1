#Requires -Version 7.0
<#
.SYNOPSIS
  areka.exe を中継（--mcp-bridge）として起こし、標準入出力がつながることと、起動の長さ・メモリを測る。

.DESCRIPTION
  -Mode alias
    MSIX 版の別名 areka.exe を起こして initialize を 1 行渡す。標準出力が応答の 1 行だけ・終了コード 0・
    MSIX 版として動いた記録（標準エラーの package_run）の 3 つで合否を出す。areka は動いていなくてよい。
  -Mode compare [-ExeDir <フォルダ>] [-Count <回数>]
    areka.exe --mcp-bridge と areka-mcp-bridge.exe を交互に起こし、最初の応答までの時間と、
    2 つ目の応答の 2 秒後のメモリを比べる。既定は target\release の exe を 8 回ずつ（約 1 分）。
    初回の値と、残りの中央値を分けて印字し、中央値の差で判定する。

  出力は ASCII だけ。MB は 1024*1024 バイト。
  書く所は target\ の下の、この走りだけのフォルダで、終わると消す。止めるのは自分が起こしたプロセスだけ。
  終了コード: 0＝合格・線の内 / 1＝不合格・測れなかった / 2＝比べの差が線以上。
#>
[CmdletBinding()]
param(
    [Parameter(Mandatory)][ValidateSet('alias', 'compare')][string]$Mode,
    [string]$ExeDir,
    [ValidateRange(2, 100)][int]$Count = 8
)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$WaitMs = 20000
$LineMs = 1000
$LineBytes = 30MB
$Initialize = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"measure","version":"0"}}}'
$ToolsList = '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'

function Get-Ascii([string]$Text) { $Text -replace '[^\x20-\x7e]', '?' }

function Get-Median([double[]]$Values) {
    $sorted = @($Values | Sort-Object)
    $half = [math]::Floor($sorted.Count / 2)
    if ($sorted.Count % 2) { $sorted[$half] } else { ($sorted[$half - 1] + $sorted[$half]) / 2 }
}

# 線以上だった項目の名前。
function Get-OverLine([double]$Ms, [double]$PrivateBytes, [double]$WorkingBytes) {
    if ($Ms -ge $LineMs) { 'first_answer' }
    if ($PrivateBytes -ge $LineBytes) { 'private' }
    if ($WorkingBytes -ge $LineBytes) { 'working_set' }
}

function Assert-Judgement {
    $cases = @(
        @((Get-Median 9, 1, 5), 5), @((Get-Median 4, 1, 3, 2), 2.5),
        @((@(Get-OverLine 999 (30MB - 1) (30MB - 1)) -join ','), ''),
        @((@(Get-OverLine 1000 0 0) -join ','), 'first_answer'),
        @((@(Get-OverLine 0 30MB 0) -join ','), 'private'),
        @((@(Get-OverLine 0 0 30MB) -join ','), 'working_set'))
    foreach ($case in $cases) {
        if ($case[0] -ne $case[1]) { throw "selfcheck: got '$($case[0])', expected '$($case[1])'" }
    }
}

function Start-Bridge([string]$Exe, [string[]]$Arguments, [int]$Port, [string]$ProfileDir) {
    $start = [Diagnostics.ProcessStartInfo]::new($Exe)
    foreach ($argument in $Arguments) { $start.ArgumentList.Add($argument) }
    $start.UseShellExecute = $false
    $start.CreateNoWindow = $true
    $start.RedirectStandardInput = $start.RedirectStandardOutput = $start.RedirectStandardError = $true
    $utf8 = [Text.UTF8Encoding]::new($false)
    $start.StandardInputEncoding = $start.StandardOutputEncoding = $start.StandardErrorEncoding = $utf8
    $start.Environment['AREKA_MCP_PORT'] = "$Port"
    $start.Environment['AREKA_PROFILE_DIR'] = $ProfileDir
    # RUST_LOG が残ると、読みたい記録が絞られて出ないことがある。
    foreach ($name in 'RUST_LOG', 'AREKA_USER_ROOT') { [void]$start.Environment.Remove($name) }
    [Diagnostics.Process]::Start($start)
}

function Stop-Bridge([Diagnostics.Process]$Process) {
    if (-not $Process.HasExited) {
        $Process.Kill()
        [void]$Process.WaitForExit($WaitMs)
    }
    $Process.Dispose()
}

function Wait-Text($Task, [string]$What) {
    if (-not $Task.Wait($WaitMs)) { throw "$What did not come within $WaitMs ms" }
    $Task.Result
}

function Test-Alias([string]$WorkDir) {
    $alias = Join-Path $env:LOCALAPPDATA 'Microsoft\WindowsApps\areka.exe'
    if (-not [IO.File]::Exists($alias)) {
        Write-Host 'FAIL alias not found: %LOCALAPPDATA%\Microsoft\WindowsApps\areka.exe (package not installed, or the alias is turned off)'
        return $false
    }
    $process = Start-Bridge $alias @('--mcp-bridge') 0 $WorkDir
    try {
        $stdoutTask = $process.StandardOutput.ReadToEndAsync()
        $stderrTask = $process.StandardError.ReadToEndAsync()
        $process.StandardInput.Write("$Initialize`n")
        $process.StandardInput.Close()
        if (-not $process.WaitForExit($WaitMs)) { throw "the bridge did not exit within $WaitMs ms" }
        $exitCode = $process.ExitCode
        $stdout = Wait-Text $stdoutTask 'the end of stdout'
        $stderr = Wait-Text $stderrTask 'the end of stderr'
    } finally { Stop-Bridge $process }

    $answer = $null
    if ($stdout -match '\A[^\r\n]+\r?\n\z') {
        try { $answer = $stdout | ConvertFrom-Json -AsHashtable } catch { $answer = $null }
    }
    $stdoutOk = $answer -is [Collections.IDictionary] -and $answer['id'] -eq 1 -and
        ($answer.Contains('error') -or $answer.Contains('result'))
    $exitOk = $exitCode -eq 0
    $records = @($stderr -split '\r?\n' | Where-Object { $_ -match 'event="package_run"' })
    $msixOk = $records.Count -eq 1 -and $records[0] -match 'run="msix"'

    if ($stdoutOk) { Write-Host "OK stdout: one answer line: $(Get-Ascii $stdout.Trim())" }
    else { Write-Host "FAIL stdout: expected exactly one answer line for id 1, got: [$(Get-Ascii $stdout)]" }
    if ($exitOk) { Write-Host 'OK exit code: 0' } else { Write-Host "FAIL exit code: $exitCode" }
    if ($msixOk) { Write-Host "OK package_run: $(Get-Ascii $records[0])" }
    elseif ($records.Count) { Write-Host "FAIL package_run: expected one record with run=`"msix`", got: $(Get-Ascii ($records -join ' | '))" }
    else { Write-Host "FAIL package_run: no record in stderr: [$(Get-Ascii $stderr)]" }
    $stdoutOk -and $exitOk -and $msixOk
}

function Measure-Bridge([string]$Exe, [string[]]$Arguments, [int]$Port, [string]$ProfileDir) {
    [void][IO.Directory]::CreateDirectory($ProfileDir)
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $process = Start-Bridge $Exe $Arguments $Port $ProfileDir
    try {
        $stderrTask = $process.StandardError.ReadToEndAsync()
        $process.StandardInput.Write("$Initialize`n$ToolsList`n")
        $process.StandardInput.Flush()
        $first = Wait-Text $process.StandardOutput.ReadLineAsync() 'the first answer'
        $ms = $watch.Elapsed.TotalMilliseconds
        $second = Wait-Text $process.StandardOutput.ReadLineAsync() 'the second answer'
        foreach ($line in $first, $second) {
            if (-not $line -or -not ($line | ConvertFrom-Json -AsHashtable).Contains('result')) {
                throw "an answer is not a result: [$line]"
            }
        }
        Start-Sleep -Seconds 2
        $process.Refresh()
        $private = $process.PrivateMemorySize64
        $working = $process.WorkingSet64
        $process.StandardInput.Close()
        if (-not $process.WaitForExit($WaitMs)) { throw "the bridge did not exit within $WaitMs ms" }
        if ($process.ExitCode -ne 0) { throw "the bridge exited with $($process.ExitCode)" }
        [void](Wait-Text $stderrTask 'the end of stderr')
    } finally { Stop-Bridge $process }
    # 控えができていれば、組み込みの答えでなく本物の areka につながっている。
    if ([IO.Directory]::GetFileSystemEntries($ProfileDir).Count) { throw 'the bridge wrote a cache: it reached a real areka' }
    [pscustomobject]@{ Ms = $ms; Private = $private; Working = $working }
}

function Compare-Bridges([string]$Dir, [string]$WorkDir) {
    Assert-Judgement
    $areka = Join-Path $Dir 'areka.exe'
    $bridge = Join-Path $Dir 'areka-mcp-bridge.exe'
    foreach ($exe in $areka, $bridge) { if (-not [IO.File]::Exists($exe)) { throw "not found: $exe" } }

    $arekaRuns = [Collections.Generic.List[object]]::new()
    $bridgeRuns = [Collections.Generic.List[object]]::new()
    $socket = [Net.Sockets.Socket]::new([Net.Sockets.AddressFamily]::InterNetwork, [Net.Sockets.SocketType]::Stream, [Net.Sockets.ProtocolType]::Tcp)
    try {
        $socket.ExclusiveAddressUse = $true
        $socket.Bind([Net.IPEndPoint]::new([Net.IPAddress]::Loopback, 0))
        $port = $socket.LocalEndPoint.Port
        foreach ($i in 1..$Count) {
            $arekaRuns.Add((Measure-Bridge $areka @('--mcp-bridge') $port (Join-Path $WorkDir "areka-$i")))
            $bridgeRuns.Add((Measure-Bridge $bridge @() $port (Join-Path $WorkDir "bridge-$i")))
        }
    } finally { $socket.Dispose() }

    $invariant = [cultureinfo]::InvariantCulture
    Write-Host "runs: $Count each, alternating; the first run is apart, the median is of the other $($Count - 1); MB = 1024*1024 bytes"
    Write-Host ('size bytes: areka.exe {0}, areka-mcp-bridge.exe {1}' -f [IO.FileInfo]::new($areka).Length, [IO.FileInfo]::new($bridge).Length)
    $format = '{0,-18} {1,12} {2,12} {3,12} {4,12} {5,12}'
    Write-Host ($format -f 'metric', 'areka 1st', 'bridge 1st', 'areka med', 'bridge med', 'difference')
    $differences = foreach ($metric in @('first_answer ms', 'Ms', 1), @('private MB', 'Private', 1MB), @('working_set MB', 'Working', 1MB)) {
        $label, $property, $unit = $metric
        $arekaValues = @($arekaRuns.$property)
        $bridgeValues = @($bridgeRuns.$property)
        $arekaMedian = Get-Median $arekaValues[1..($Count - 1)]
        $bridgeMedian = Get-Median $bridgeValues[1..($Count - 1)]
        $figures = @($arekaValues[0], $bridgeValues[0], $arekaMedian, $bridgeMedian, ($arekaMedian - $bridgeMedian)) |
            ForEach-Object { ($_ / $unit).ToString('F2', $invariant) }
        Write-Host ($format -f (@($label) + $figures))
        $arekaMedian - $bridgeMedian
    }
    $over = @(Get-OverLine @differences)
    $line = "difference of the medians >= $LineMs ms, or >= $($LineBytes / 1MB) MB in private or working_set"
    if ($over.Count) { Write-Host "verdict: OVER the line ($($over -join ', ')); line: $line" }
    else { Write-Host "verdict: within the line; line: $line" }
    $over.Count -eq 0
}

$work = $null
$exit = 1
try {
    # 完了したときにこのフォルダごと移るので、根は階層の数で決めない。
    $root = git -C $PSScriptRoot rev-parse --show-toplevel
    if ($LASTEXITCODE -ne 0) { throw 'git could not tell the root of the worktree' }
    $target = Join-Path $root 'target'
    $work = [IO.Path]::GetFullPath((Join-Path $target "bridge-measure-$PID"))
    [void][IO.Directory]::CreateDirectory($work)
    if ($Mode -eq 'alias') {
        if (Test-Alias $work) { Write-Host 'PASS alias'; $exit = 0 } else { Write-Host 'FAIL alias' }
    } else {
        $dir = if ($ExeDir) { (Resolve-Path -LiteralPath $ExeDir).ProviderPath } else { [IO.Path]::GetFullPath((Join-Path $target 'release')) }
        $exit = (Compare-Bridges $dir $work) ? 0 : 2
    }
} catch {
    Write-Host "FAIL $($Mode): $(Get-Ascii $_.Exception.Message) [$($_.Exception.GetType().Name), line $($_.InvocationInfo.ScriptLineNumber)]"
} finally {
    if ($work -and [IO.Directory]::Exists($work)) { [IO.Directory]::Delete($work, $true) }
}
exit $exit

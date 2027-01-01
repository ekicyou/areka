<#
.SYNOPSIS
  impl-check の道具が共有する関数（引数、記録のフォルダ、子の起動と停止、10 行の出力）を定義する。

.DESCRIPTION
  読み込み用（. で読み込む）。単独で回しても何もしない。
    . (Join-Path $PSScriptRoot 'impl-check-common.ps1')   # tools/ のスクリプトから

  real-run.ps1 の関数も一緒に入る。読み込むと、このプロセスの環境変数 PATH（MSVC の link.exe を隠す
  フォルダを外す）と CARGO_TERM_COLOR（never）を変える。子のプロセスはこれを受け継ぐ。
#>
#Requires -Version 7

. (Join-Path $PSScriptRoot 'real-run.ps1')

$env:PATH = Get-MsvcLinkPath $env:PATH
$env:CARGO_TERM_COLOR = 'never'

# $Values は値を 1 つ取る名前、$Switches は値を取らない名前（どちらも先頭の - を除いて書く）。
# 返り値: @{ <指定された名前> = 文字列か $true; Rest = [string[]] 最初の -- の後ろ }
# 知らない名前、2 回目の指定、値の不足は、ASCII の 1 行の文で throw する。
function Read-CheckArgs([string]$ScriptPath, [string[]]$Values, [string[]]$Switches) {
    [string[]]$own = @(Get-RawArguments $ScriptPath)
    $result = @{ Rest = [string[]]@() }
    $at = [Array]::IndexOf($own, '--')
    if ($at -ge 0) {
        $result.Rest = [string[]]@($own | Select-Object -Skip ($at + 1))
        $own = @($own | Select-Object -First $at)
    }
    for ($i = 0; $i -lt $own.Count; $i++) {
        $shown = Show-Ascii $own[$i] 0
        $name = $own[$i] -replace '\A-'
        $takesValue = $Values -contains $name
        if ($name -eq $own[$i] -or -not ($takesValue -or $Switches -contains $name)) { throw "unknown argument: $shown" }
        if ($result.ContainsKey($name)) { throw "given twice: $shown" }
        if ($takesValue -and ++$i -ge $own.Count) { throw "no value after $shown" }
        $result[$name] = $takesValue ? $own[$i] : $true
    }
    $result
}

# <Root>\target\impl-check\<Tool>-<日時>-<pid> を作って、そのパスを返す。
function New-RunFolder([string]$Root, [string]$Tool) {
    [IO.Directory]::CreateDirectory("$Root\target\impl-check\$Tool-$(Get-Date -Format 'yyyyMMdd-HHmmss')-$PID").FullName
}

# 子の出力をバイトのまま $Log に保存する。標準エラーは $ErrLog へ、$ErrLog が空なら $Log へ入れる。
# $Log と $ErrLog は絶対パスで渡す。
# $TimeoutMs を越えたら、自分が起こしたプロセスの木だけを止める。-1 は上限なし。
# 返り値: @{ Code = [int] 子の終了コード; TimedOut = [bool] }
# 子を起こせないとき、引数やパスに " % 改行 が在るとき、止めた木が残ったときは throw する。
function Invoke-Logged([string]$Exe, [string[]]$Arguments, [string]$WorkDir, [string]$Log, [string]$ErrLog, [int]$TimeoutMs) {
    $quote = { param([string]$Word)
        if ($Word -match '["%\r\n]') { throw "cmd would change this argument (it has a quote, a percent sign or a line break): $(Show-Ascii $Word 0)" }
        # 閉じる引用符の直前の \ は、2 つ重ねないと引用符を打ち消す。
        '"' + ($Word -replace '(\\+)\z', '$1$1') + '"'
    }
    $words = @(& $quote (Resolve-RunCommand $Exe)) + @(foreach ($word in $Arguments) { & $quote $word })
    $err = $ErrLog ? (& $quote $ErrLog) : '&1'
    $psi = [System.Diagnostics.ProcessStartInfo]::new('cmd.exe')
    $psi.Arguments = "/d /v:off /s /c `"$words > $(& $quote $Log) 2>$err`""
    $psi.WorkingDirectory = $WorkDir
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true

    $timedOut = $false
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    $process = [System.Diagnostics.Process]::Start($psi)
    try {
        # 短く区切って待つ。Ctrl+C は待ちの合間にしか届かない。
        while (-not $timedOut -and -not $process.WaitForExit(100)) {
            $timedOut = $TimeoutMs -ge 0 -and $clock.ElapsedMilliseconds -ge $TimeoutMs
        }
    }
    finally { if (-not $process.HasExited) { $process.Kill($true) } }
    $process.WaitForExit()
    if ($timedOut) {
        # Kill は木が消えるのを待たない。記録の書き手が居なくなれば、木は消えている。
        $clock.Restart()
        while ($true) {
            try { [IO.File]::Open($Log, 'Open', 'Read', 'Read').Dispose(); break }
            catch [IO.IOException] {
                if ($clock.Elapsed.TotalSeconds -ge 10) { throw "a stopped process still holds the log: $(Show-Ascii $Log 0)" }
                Start-Sleep -Milliseconds 50
            }
        }
    }
    @{ Code = $process.ExitCode; TimedOut = $timedOut }
}

# 結論の 1 行、字下げした項目、後書きを、合わせて 10 行以内の ASCII で出す。$Tail は 8 行まで。
# 項目が余れば、全体の件数、省いた件数、$FullPath（呼び手が全部の項目を書いたファイル）を 1 行で出す。
function Write-Report([string]$Head, [string[]]$Items, [string[]]$Tail, [string]$FullPath) {
    $shown = @(foreach ($item in $Items) { "  $item" })
    $end = @(foreach ($line in $Tail) { $line })
    $total = $shown.Count
    if (1 + $total + $end.Count -gt 10) {
        $room = 8 - $end.Count
        $shown = @($shown | Select-Object -First $room) + "  $total in all, $($total - $room) not shown; full list: $FullPath"
    }
    foreach ($line in @($Head) + $shown + $end) { [Console]::Out.WriteLine((Show-Ascii $line 0)) }
}

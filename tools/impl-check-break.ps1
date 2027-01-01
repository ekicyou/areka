<#
.SYNOPSIS
  ソースを 1 か所だけ壊して、指定されたテストが赤になるかを見て、元のバイト列へ戻す。

.DESCRIPTION
  pwsh -NoProfile -File tools/impl-check-break.ps1 -Path <ファイル>
       (-Find <文字列> | -FindFile <ファイル>) (-Replace <文字列> | -ReplaceFile <ファイル>)
       [-TimeoutSec <秒>] -- <cargo test の引数...>
  pwsh -NoProfile -File tools/impl-check-break.ps1 -Restore

  相対パスは作業木の根から数える。-- の後ろは cargo test --locked にそのまま渡す（2 つ目の -- も渡る）。
  元の文字列は、ファイルにちょうど 1 回だけ在ること。-FindFile と -ReplaceFile は、ファイルのバイト列を
  末尾の改行も含めてそのまま使う。改行、引用符、/ で始まる文字列を含むときは、こちらで渡す。
  壊す前に同じテストを 1 回走らせ、すべて緑のときだけ壊す。
  -TimeoutSec は起動から数える 1 つの締切で、2 回のビルドとテストを合わせた上限になる（省くと 480 秒）。
  越えたら、起こしたビルドとテストを止めて、ファイルを戻す。

  強制終了されて壊れたまま残ったファイルは、次の起動が先に戻し、recovered: <ファイル> の行を出す。
  -Restore は、それだけを行う。残りの中身が、壊した内容とも元の内容とも違うときは、何も書き換えずに 1 で終わる。
  走っている間に対象のファイルが編集されたら、編集した中身を記録のフォルダの edited.bin に残してから戻し、1 で終わる。

  終了コード:
    0  テストが赤になった（捕まえた）。ファイルは元のバイト列に戻っている。-Restore では、戻したか、残りが無かった
    2  テストがすべて緑だった（捕まえなかった）。ファイルは元のバイト列に戻っている
    1  確かめられなかった。理由を出す。戻せなかったときは、元の写しの場所か、写しを置けなかったことを出す

  出力は ASCII で 10 行以内。テストの出力は target\impl-check\break-<日時>-<pid>\ の before.log と
  broken.log に残す。壊している間だけ、元の写しを target\impl-check\pending\ に置く。
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
$clock = [System.Diagnostics.Stopwatch]::StartNew()
. (Join-Path $PSScriptRoot 'impl-check-common.ps1')

# 見出しと Compiling の行がいつもの形でないと、出力を読めない。cargo の設定に在っても打ち消す。
$env:CARGO_TERM_QUIET = $env:CARGO_TERM_VERBOSE = 'false'

$root = Split-Path -Parent $PSScriptRoot
$pending = "$root\target\impl-check\pending"
$copy = "$pending\original.bin"

# 引数かファイルで受けた文字列を、1 バイトを 1 文字に写して返す。UTF-8 でないソースのバイトも変えないため。
function Read-Text([hashtable]$Own, [string]$Name) {
    if ($Own.ContainsKey($Name) -eq $Own.ContainsKey("${Name}File")) { throw "give one of -$Name and -${Name}File" }
    $bytes = $Own.ContainsKey($Name) ? [Text.Encoding]::UTF8.GetBytes($Own[$Name]) : [IO.File]::ReadAllBytes([IO.Path]::GetFullPath($Own["${Name}File"], $root))
    [Text.Encoding]::Latin1.GetString($bytes)
}

function Get-Hash([byte[]]$Bytes) { [Convert]::ToHexString([Security.Cryptography.SHA256]::HashData($Bytes)).ToLowerInvariant() }

# 作業木の中に在る、リンクを通らないファイルの絶対パスを返す。ほかは throw する。
function Resolve-Source([string]$Path) {
    $full = [IO.Path]::GetFullPath($Path, $root)
    if (-not $full.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase)) { throw "outside the worktree: $full" }
    if (-not [IO.File]::Exists($full)) { throw "no such file: $full" }
    for ($part = $full; $part.Length -gt $root.Length; $part = [IO.Path]::GetDirectoryName($part)) {
        # リンクの先は作業木の外かもしれず、差し替えるとリンクが消える。
        if ([IO.FileInfo]::new($part).LinkTarget) { throw "the path goes through a link: $part" }
    }
    $full
}

function Get-ShownPath { [IO.Path]::GetRelativePath($root, $file).Replace('\', '/') }

# $file の今の中身のハッシュ。ファイルが無ければ ''。
function Get-FileState {
    try { Get-Hash ([IO.File]::ReadAllBytes($file)) }
    catch [IO.FileNotFoundException], [IO.DirectoryNotFoundException] { '' }
}

# 別名で書いてから動かす。途中まで書かれたソースは残らず、更新時刻は今になる。
# 動かす直前の中身が $Expected（'' は、ファイルが無いこと）でなければ、ほかの手が書いた物なので throw する。
function Set-Source([byte[]]$Bytes, [string]$Expected) {
    $null = [IO.Directory]::CreateDirectory($pending)
    [IO.File]::WriteAllBytes("$pending\swap.bin", $Bytes)
    if ((Get-FileState) -cne $Expected) { throw 'something else is writing the file' }
    [IO.File]::Move("$pending\swap.bin", $file, [bool]$Expected)
}

# 壊した内容の $file を $original へ戻す。throw しない。
# ほかの中身は、$Edited に残してから戻す。$Edited が空なら、書き換えない。
# 返り値: @{ Why = 元の中身になっていない理由（なっていれば ''）; Put = 差し替えたか;
#            Foreign = ほかの手の中身が在ったか; Saved = それを残した場所（無ければ ''） }
function Restore-Source([string]$Edited) {
    $result = @{ Why = ''; Put = $false; Foreign = $false; Saved = '' }
    for ($try = 1; $true; $try++) {
        try {
            $now = Get-FileState
            if ($now -ceq $originalHash) { $result.Why = ''; return $result }
            if ($result.Put -or $now -cne $brokenHash) { $result.Foreign = $true }
            # 差し替えた後に現れた中身は、もう上書きしない。$Edited に残した物を失わないため。
            if ($result.Put) { $result.Why = "sha256 is '$now' after it was put back, it was $originalHash"; return $result }
            if ($result.Foreign -and -not $Edited) { $result.Why = 'it has neither the broken nor the original text'; return $result }
            if ((Get-Hash $original) -cne $originalHash) { $result.Foreign = $true; $result.Why = 'the copy is damaged or gone'; return $result }
            if ($now -and $now -cne $brokenHash) {
                $result.Saved = ''
                [IO.File]::WriteAllBytes($Edited, [IO.File]::ReadAllBytes($file))
                if ((Get-Hash ([IO.File]::ReadAllBytes($Edited))) -cne $now) { throw "the edited text could not be saved: $Edited" }
                $result.Saved = $Edited
            }
            Set-Source $original $now
            $result.Put = $true
        }
        catch {
            # ほかのプロセスがファイルを開いている間は差し替えられない。
            $result.Why = $_.Exception.GetBaseException().Message
            if ($try -ge 10) { return $result }
            Start-Sleep -Milliseconds 300
        }
    }
}

# 元の写しと状態を、この順に置く。state.json が在れば、写しは書き終わっている。合っている物は書き直さない。
function Save-Original {
    $null = [IO.Directory]::CreateDirectory($pending)
    try { $kept = (Get-Hash ([IO.File]::ReadAllBytes($copy))) -ceq $originalHash } catch { $kept = $false }
    if (-not $kept) {
        [IO.File]::WriteAllBytes($copy, $original)
        if ((Get-Hash ([IO.File]::ReadAllBytes($copy))) -cne $originalHash) { throw "the copy differs from the file: $copy" }
    }
    $state = @{ path = $file; originalSha256 = $originalHash; brokenSha256 = $brokenHash } | ConvertTo-Json
    try { $kept = [IO.File]::ReadAllText("$pending\state.json") -ceq $state } catch { $kept = $false }
    if (-not $kept) {
        [IO.File]::WriteAllText("$pending\state.tmp", $state)
        [IO.File]::Move("$pending\state.tmp", "$pending\state.json", $true)
    }
}

# $ByHand は、-Restore を走らせても同じ所で止まるとき。$Lost は、元の写しを置けなかった理由。
function Get-StuckText([string]$Name, [string]$Why, [bool]$ByHand, [string]$Lost = '') {
    if ($Lost) { return "not restored: $Name; $Why; the copy of the original text could not be written: $Lost; put the original text back by hand" }
    "not restored: $Name; $Why; copy: $copy; $($ByHand ? "compare the two, put the right text into the file, then delete $pending" : 'run -Restore')"
}

# state.json を先に消す。途中で止まっても、次の起動は、まだ壊していないと読む。
function Remove-Pending {
    for ($try = 1; [IO.Directory]::Exists($pending); $try++) {
        try {
            [IO.File]::Delete("$pending\state.json")
            [IO.Directory]::Delete($pending, $true)
        }
        catch {
            if ($try -ge 10) { throw "the file has its original text, but the copy cannot be removed: ${pending}: $($_.Exception.GetBaseException().Message)" }
            Start-Sleep -Milliseconds 300
        }
    }
}

# 強制終了された起動の残りを片付ける。返り値: 戻したファイル（戻す物が無ければ ''）。
# 戻してよいと言い切れない残りは、どれも書き換えずに throw する。
function Restore-Leftover {
    if (-not [IO.Directory]::Exists($pending)) { return '' }
    # 壊すのは state.json を書き終えた後なので、無ければまだ壊していない。
    if (-not [IO.Directory]::GetFileSystemEntries($pending, 'state.json').Count) { Remove-Pending; return '' }
    $file = 'the file named in state.json'
    $byHand = $true
    try {
        $state = [IO.File]::ReadAllText("$pending\state.json") | ConvertFrom-Json -AsHashtable
        if ($state -isnot [System.Collections.IDictionary] -or $state['path'] -isnot [string] -or
            @($state['originalSha256'], $state['brokenSha256'] -cmatch '\A[0-9a-f]{64}\z').Count -ne 2) { throw 'state.json is damaged' }
        $file = $state['path']
        $file = Resolve-Source $file
        $originalHash = $state['originalSha256']
        $brokenHash = $state['brokenSha256']
        $original = [byte[]]@()
        if ([IO.File]::Exists($copy)) { $original = [IO.File]::ReadAllBytes($copy) }
        $back = Restore-Source ''
        $byHand = $back.Foreign
        if ($back.Why) { throw $back.Why }
    }
    catch { throw (Get-StuckText $file $_.Exception.GetBaseException().Message $byHand) }
    Remove-Pending
    $back.Put ? (Get-ShownPath) : ''
}

# 指定されたテストを、締切までの残りの時間で 1 回走らせる。返り値: @{ Ran; Names = 赤の名前; Lines = 出力の行 }
# 赤の名前を全部読めたか、1 件以上走ってすべて緑のときだけ返す。ほかは理由を throw する。
function Invoke-Tests([string]$Log) {
    $late = "over the limit of $seconds s (-TimeoutSec)"
    $left = $seconds * 1000 - $clock.ElapsedMilliseconds
    # 負の値を渡すと、上限なしになる。
    if ($left -le 0) { throw "$late; the tests were not started" }
    $run = Invoke-Logged cargo (@('test', '--locked') + $own.Rest) $root $Log '' $left
    if ($run.TimedOut) { throw "$late; the build and the tests were stopped" }
    $lines = [IO.File]::ReadAllLines($Log)
    $groups = @(Read-TestLog $lines)
    $ran = ($groups | Measure-Object Ran -Sum).Sum
    $names = [string[]]@(foreach ($group in $groups) { $group.Names })

    $abnormal = @($groups | Where-Object Abnormal)
    if ($abnormal.Count) { throw "$($abnormal.Count) test program(s) ended abnormally: $($abnormal[0].Doc ? 'doc tests' : ($abnormal[0].Exe -replace '.*\\'))" }
    if (@($groups | Where-Object { $_.Failed -ne $_.Names.Count -or ($_.Ran -and -not ($_.Exe -or $_.Doc)) }).Count) { throw 'the names of the red tests cannot be read from the log' }
    if ($run.Code -ne 0 -and -not $names.Count) {
        $what = @($lines -cmatch '\Aerror: could not compile ').Count ? 'compile failed' : "cargo test exited with $($run.Code) without a red test"
        throw "${what}: $($lines -cmatch '\Aerror' | Select-Object -First 1)"
    }
    if (-not $ran) { throw 'no test ran' }
    if ($run.Code -eq 0 -and $names.Count) { throw "cargo test exited with 0, but the log has $($names.Count) red" }
    @{ Ran = $ran; Names = $names; Lines = $lines }
}

$code = 1
$names = @()
$tail = @()
$folder = ''
try {
    $own = Read-CheckArgs $PSCommandPath @('Path', 'Find', 'FindFile', 'Replace', 'ReplaceFile', 'TimeoutSec') @('Restore')
    if ($own['Restore']) { if ($own.Count -ne 2 -or $own.Rest.Count) { throw '-Restore takes no other arguments' } }
    elseif (-not $own['Path']) { throw 'no -Path' }
    elseif (-not $own.Rest.Count) { throw 'no arguments of cargo test after --' }
    $seconds = $own['TimeoutSec'] ?? '480'
    if ($seconds -cnotmatch '\A[1-9][0-9]{0,5}\z') { throw "-TimeoutSec takes whole seconds from 1 to 999999: $seconds" }
    $seconds = [int]$seconds
    $end = [Array]::IndexOf($own.Rest, '--')
    if (@($own.Rest | Select-Object -First ($end -ge 0 ? $end : $own.Rest.Count)) -cmatch '\A(--quiet|--verbose|-r*[qv].*)\z') { throw 'cargo test -q and -v change the lines this tool reads' }

    $lock = Enter-RunLock "Local\areka-impl-check-break-$((Split-Path -Leaf $root).ToLowerInvariant())"
    if ($null -eq $lock) { throw 'another impl-check-break of this worktree is running; no file was touched' }
    $recovered = Restore-Leftover
    if ($own['Restore']) {
        Write-Report "impl-check-break: $($recovered ? "recovered: $recovered" : 'nothing to restore')" @() @() ''
        exit 0
    }
    if ($recovered) { $tail = @("recovered: $recovered") }

    $file = Resolve-Source $own['Path']
    $shown = Get-ShownPath

    $find = Read-Text $own 'Find'
    $replace = Read-Text $own 'Replace'
    if (-not $find) { throw 'the text to find is empty' }
    if ([string]::Equals($find, $replace)) { throw 'the text to find and the replacement are the same text' }
    $original = [IO.File]::ReadAllBytes($file)
    $originalHash = Get-Hash $original
    $text = [Text.Encoding]::Latin1.GetString($original)
    $count = 0
    for ($next = $text.IndexOf($find, [StringComparison]::Ordinal); $next -ge 0; $next = $text.IndexOf($find, $at + 1, [StringComparison]::Ordinal)) {
        $at = $next
        $count++
    }
    if ($count -ne 1) { throw "the text to find must be there once, found $count times: $shown" }
    $broken = [Text.Encoding]::Latin1.GetBytes($text.Remove($at, $find.Length).Insert($at, $replace))
    $brokenHash = Get-Hash $broken

    $folder = New-RunFolder $root 'break'
    $tail += "log: $folder"
    try { $result = Invoke-Tests "$folder\before.log" }
    catch { throw "nothing was broken, before the break: $($_.Exception.GetBaseException().Message)" }
    if ($result.Names.Count) { throw "nothing was broken, the tests are red before the break: $($result.Names.Count) red" }
    if ((Get-Hash ([IO.File]::ReadAllBytes($file))) -cne $originalHash) { throw "nothing was broken, the file changed while the tests ran: $shown" }
    if ($clock.ElapsedMilliseconds -ge $seconds * 1000) { throw "nothing was broken, no time is left of the limit of $seconds s (-TimeoutSec)" }

    $placed = $false
    try {
        Save-Original
        Set-Source $broken $originalHash
        $placed = $true
        $result = Invoke-Tests "$folder\broken.log"
    }
    finally {
        $back = Restore-Source ($placed ? "$folder\edited.bin" : '')
        if ($back.Saved) { $tail = @("edited: $($back.Saved)") + $tail }
        # まだ壊していなければ、ほかの手の中身が今の正しい中身である。
        if ($back.Why -and ($placed -or -not $back.Foreign)) {
            # 走っている間に写しが消えたり傷んだりしていれば、メモリの元のバイト列から置き直す。
            $lost = ''
            try { Save-Original } catch { $lost = $_.Exception.GetBaseException().Message }
            throw (Get-StuckText $file $back.Why $back.Foreign $lost)
        }
        if ($placed) { $tail = @("restored: $shown sha256 $($originalHash.Substring(0, 12)) same as before") + $tail }
        Remove-Pending
        if ($placed -and ($back.Foreign -or -not $back.Put)) { throw "something else changed the file during the run: $shown" }
    }
    $names = $result.Names
    [IO.File]::WriteAllLines("$folder\summary.txt", $names)
    if ($names.Count) {
        $head = "caught, $($names.Count) red"
        $code = 0
    }
    # 最初の見出しより後ろは、テスト自身の出力かもしれない。
    elseif (-not (($result.Lines -cmatch '\A +(Compiling|Running|Doc-tests) ' | Select-Object -First 1) -cmatch '\A +Compiling ')) { throw 'the tests stayed green, but nothing was rebuilt' }
    else {
        $head = "not caught, $($result.Ran) tests ran and stayed green"
        $code = 2
    }
}
catch {
    $head = $_.Exception.GetBaseException().Message
    if ($head -cnotlike 'not restored: *') { $head = "failed: $head" }
}
Write-Report "impl-check-break: $head" $names $tail "$folder\summary.txt"
exit $code

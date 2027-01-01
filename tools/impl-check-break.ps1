<#
.SYNOPSIS
  ソースを 1 か所だけ壊して、指定されたテストが赤になるかを見て、元のバイト列へ戻す。

.DESCRIPTION
  pwsh -NoProfile -File tools/impl-check-break.ps1 -Path <ファイル>
       (-Find <文字列> | -FindFile <ファイル>) (-Replace <文字列> | -ReplaceFile <ファイル>)
       -- <cargo test の引数...>

  相対パスは作業木の根から数える。-- の後ろは cargo test --locked にそのまま渡す（2 つ目の -- も渡る）。
  元の文字列は、ファイルにちょうど 1 回だけ在ること。-FindFile と -ReplaceFile は、ファイルのバイト列を
  末尾の改行も含めてそのまま使う。改行、引用符、/ で始まる文字列を含むときは、こちらで渡す。
  壊す前に同じテストを 1 回走らせ、すべて緑のときだけ壊す。

  終了コード:
    0  テストが赤になった（捕まえた）。ファイルは元のバイト列に戻っている
    2  テストがすべて緑だった（捕まえなかった）。ファイルは元のバイト列に戻っている
    1  確かめられなかった。理由を出す。戻せなかったときは、元の写しの場所を出す

  出力は ASCII で 10 行以内。テストの出力は target\impl-check\break-<日時>-<pid>\ の before.log と
  broken.log に残す。壊している間だけ、元の写しを target\impl-check\pending\ に置く。
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'impl-check-common.ps1')

# 見出しと Compiling の行が無いと、出力を読めない。cargo の設定で消されていても出させる。
$env:CARGO_TERM_QUIET = 'false'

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

# 別名で書いてから動かす。途中まで書かれたソースは残らず、更新時刻は今になる。
function Set-Source([byte[]]$Bytes) {
    [IO.File]::WriteAllBytes("$folder\swap.bin", $Bytes)
    [IO.File]::Move("$folder\swap.bin", $file, $true)
}

# 返り値: '' = ファイルは元のバイト列である。ほかは、そうでない理由。throw しない。
function Restore-Source {
    for ($try = 1; $true; $try++) {
        try {
            $now = Get-Hash ([IO.File]::ReadAllBytes($file))
            if ($now -ceq $originalHash) { return '' }
            if ($now -cne $brokenHash) { return 'something else changed the file during the run' }
            Set-Source $original
            $now = Get-Hash ([IO.File]::ReadAllBytes($file))
            if ($now -ceq $originalHash) { return '' }
            return "sha256 is $now, it was $originalHash"
        }
        catch {
            # ほかのプロセスがファイルを開いている間は差し替えられない。
            if ($try -ge 10) { return $_.Exception.GetBaseException().Message }
            Start-Sleep -Milliseconds 300
        }
    }
}

# 指定されたテストを 1 回走らせる。返り値: @{ Ran; Names = 赤の名前; Lines = 出力の行 }
# 赤の名前を全部読めたか、1 件以上走ってすべて緑のときだけ返す。ほかは throw する。
function Invoke-Tests([string]$Log) {
    $run = Invoke-Logged cargo (@('test', '--locked') + $own.Rest) $root $Log '' -1
    $lines = [IO.File]::ReadAllLines($Log)
    $groups = @(Read-TestLog $lines)
    $ran = ($groups | Measure-Object Ran -Sum).Sum
    $names = [string[]]@(foreach ($group in $groups) { $group.Names })
    $unread = @($groups | Where-Object { $_.Abnormal -or $_.Failed -ne $_.Names.Count -or -not ($_.Exe -or $_.Doc) })
    if ($run.TimedOut -or $unread.Count -or -not $ran -or ($run.Code -eq 0) -ne ($names.Count -eq 0)) {
        throw "no clear result: cargo test exited with $($run.Code), $ran tests ran, $($names.Count) named red"
    }
    @{ Ran = $ran; Names = $names; Lines = $lines }
}

$code = 1
$names = @()
$tail = @()
$folder = ''
$why = ''
try {
    $own = Read-CheckArgs $PSCommandPath @('Path', 'Find', 'FindFile', 'Replace', 'ReplaceFile') @()
    if (-not $own['Path']) { throw 'no -Path' }
    if (-not $own.Rest.Count) { throw 'no arguments of cargo test after --' }
    $end = [Array]::IndexOf($own.Rest, '--')
    if (@($own.Rest | Select-Object -First ($end -ge 0 ? $end : $own.Rest.Count)) -cmatch '\A(--quiet|-[vr]*q.*)\z') { throw 'cargo test -q hides the lines this tool reads' }

    $lock = Enter-RunLock "Local\areka-impl-check-break-$((Split-Path -Leaf $root).ToLowerInvariant())"
    if ($null -eq $lock) { throw 'another impl-check-break of this worktree is running; no file was touched' }
    if ([IO.Directory]::Exists($pending)) { throw "a former run left its copy; no file was touched; compare the copy with the file named in state.json: $pending" }

    $file = [IO.Path]::GetFullPath($own['Path'], $root)
    if (-not $file.StartsWith("$root\", [StringComparison]::OrdinalIgnoreCase)) { throw "outside the worktree: $file" }
    if (-not [IO.File]::Exists($file)) { throw "no such file: $file" }
    for ($part = $file; $part.Length -gt $root.Length; $part = [IO.Path]::GetDirectoryName($part)) {
        # リンクの先は作業木の外かもしれず、差し替えるとリンクが消える。
        if ([IO.FileInfo]::new($part).LinkTarget) { throw "the path goes through a link: $part" }
    }
    $shown = [IO.Path]::GetRelativePath($root, $file).Replace('\', '/')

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
    $tail = @("log: $folder")
    try { $result = Invoke-Tests "$folder\before.log" }
    catch { throw "nothing was broken, before the break: $($_.Exception.GetBaseException().Message)" }
    if ($result.Names.Count) { throw "nothing was broken, the tests are red before the break: $($result.Names.Count) red" }
    if ((Get-Hash ([IO.File]::ReadAllBytes($file))) -cne $originalHash) { throw "nothing was broken, the file changed while the tests ran: $shown" }

    try {
        $null = [IO.Directory]::CreateDirectory($pending)
        [IO.File]::WriteAllBytes($copy, $original)
        if ((Get-Hash ([IO.File]::ReadAllBytes($copy))) -cne $originalHash) { throw "the copy differs from the file: $copy" }
        # state.json が在れば、写しは書き終わっている。
        [IO.File]::WriteAllText("$pending\state.tmp", (@{ path = $file; originalSha256 = $originalHash; brokenSha256 = $brokenHash } | ConvertTo-Json))
        [IO.File]::Move("$pending\state.tmp", "$pending\state.json")
        Set-Source $broken
        $result = Invoke-Tests "$folder\broken.log"
    }
    finally {
        $why = Restore-Source
        if (-not $why) {
            $tail = @("restored: $shown sha256 $($originalHash.Substring(0, 12)) same as before") + $tail
            [IO.Directory]::Delete($pending, $true)
        }
    }
    if (-not $why) {
        $names = $result.Names
        [IO.File]::WriteAllLines("$folder\summary.txt", $names)
        if ($names.Count) {
            $head = "caught, $($names.Count) red"
            $code = 0
        }
        elseif (-not @($result.Lines -cmatch '\A +Compiling ').Count) { throw 'the tests stayed green, but nothing was rebuilt' }
        else {
            $head = "not caught, $($result.Ran) tests ran and stayed green"
            $code = 2
        }
    }
}
catch { $head = "failed: $($_.Exception.GetBaseException().Message)" }
if ($why) {
    $head = "not restored: $shown; $why; copy: $copy; run -Restore"
    $code = 1
}
Write-Report "impl-check-break: $head" $names $tail "$folder\summary.txt"
exit $code

<#
.SYNOPSIS
  impl-check の道具（tools/impl-check-<対象>.ps1）の自己検査。終了コード 0 = すべて合った、1 = 合わない項目が在る。

.DESCRIPTION
  pwsh -NoProfile -File tools/impl-check.selftest.ps1 <break|warnings|rerun> [項目の名前]

  項目ごとに自分を別のプロセスで起こし、同時に 4 つまで走らせる。項目の名前を渡すと、その 1 つだけを走らせる。
  項目のプロセスは target\impl-check-selftest\<対象>-<pid>\ に小さな作業木を作り、そこへ写した道具を起こす。
  終わったら、そのフォルダだけを消す。ネットワーク、机、窓は使わない。リポジトリのソースは書き換えない。
  出力は ASCII だけ。合わない項目ごとに 1 行、すべて合えば 1 行を出す:
    FAIL selftest <項目>: <理由>  /  ok selftest <対象>: <数> items
#>
#Requires -Version 7

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'
. (Join-Path $PSScriptRoot 'tool-common.ps1')

$target, $item, $extra = $args
$tree = Join-Path (Split-Path -Parent $PSScriptRoot) "target\impl-check-selftest\$target-$PID"

# 余った引数を黙って捨てさせない。Assert $x.Count -eq 1 のように括弧を忘れた確かめが、通ってしまうため。
function Assert {
    [CmdletBinding()]
    param([bool]$Cond, [string]$Why)
    if (-not $Cond) { throw $Why }
}

$specimen = @{
    'Cargo.toml'                         = @'
[workspace]
members = ["crates/areka", "crates/dep"]
resolver = "3"
'@
    'Cargo.lock'                         = @'
version = 4

[[package]]
name = "areka"
version = "0.0.0"
dependencies = [
 "dep",
]

[[package]]
name = "dep"
version = "0.0.0"
'@
    # CARGO_HOME の設定に在る sccache を使わせない。共有のサーバーへつなぎ、起こせば残るため。
    '.cargo\config.toml'                 = @'
[build]
rustc-wrapper = ""
'@
    'crates\areka\Cargo.toml'            = @'
[package]
name = "areka"
version = "0.0.0"
edition = "2024"

[dependencies]
dep = { path = "../dep" }
'@
    'crates\areka\src\main.rs'           = @'
mod bindings;

fn answer() -> i32 {
    dep::add(bindings::BASE, 2)
}

fn main() {
    println!("{}", answer());
}

#[cfg(test)]
mod tests {
    #[test]
    fn answers() {
        assert_eq!(super::answer(), 42);
    }
}
'@
    'crates\areka\src\bindings.rs'       = @'
pub const BASE: i32 = 40;
'@
    'crates\dep\Cargo.toml'              = @'
[package]
name = "dep"
version = "0.0.0"
edition = "2024"
'@
    'crates\dep\src\lib.rs'              = @'
pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds() {
        assert_eq!(super::add(1, 2), 3);
    }
}
'@
    'crates\tool-bindings\src\areka.txt' = @'
--out crates/areka/src/bindings.rs
'@
}

# $Path は作業木の根から数える。
function Write-Specimen {
    [CmdletBinding()]
    param([string]$Path, [string]$Text)
    $file = Join-Path $tree $Path
    $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($file))
    [IO.File]::WriteAllText($file, $Text)
}

function New-Specimen {
    foreach ($path in $specimen.Keys) { Write-Specimen $path "$($specimen[$path])`n" }
    $null = [IO.Directory]::CreateDirectory("$tree\tools")
    foreach ($name in 'utf8-child.ps1', 'tool-common.ps1', 'real-run.ps1', 'impl-check-*.ps1') {
        Copy-Item -Path (Join-Path $PSScriptRoot $name) -Destination "$tree\tools"
    }
}

function Remove-Specimen {
    for ($try = 1; [IO.Directory]::Exists($tree); $try++) {
        # 終わったばかりの実行ファイルは、ウイルス対策ソフトなどが少しの間開いていることが在る。
        try { [IO.Directory]::Delete($tree, $true) }
        catch { if ($try -ge 10) { throw }; Start-Sleep -Milliseconds 300 }
    }
}

# 起こした道具の並び。項目が途中で落ちても、最後に木ごと止める。
$tools = [System.Collections.Generic.List[System.Diagnostics.Process]]::new()

# 写した道具を裏で起こす。
function Start-Tool {
    [CmdletBinding()]
    param([string[]]$Arguments = @())
    $tool = "$tree\tools\impl-check-$target.ps1"
    Assert ([IO.File]::Exists($tool)) "no such tool: impl-check-$target.ps1"
    $psi = [System.Diagnostics.ProcessStartInfo]::new((Get-Command pwsh -CommandType Application | Select-Object -First 1).Source)
    foreach ($word in @('-NoProfile', '-File', $tool) + $Arguments) { $psi.ArgumentList.Add($word) }
    $psi.WorkingDirectory = $tree
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true
    $psi.RedirectStandardOutput = $psi.RedirectStandardError = $true
    $psi.StandardOutputEncoding = $psi.StandardErrorEncoding = [Text.UTF8Encoding]::new($false)
    $process = [System.Diagnostics.Process]::Start($psi)
    $tools.Add($process)
    @{ Arguments = $Arguments; Process = $process; Out = $process.StandardOutput.ReadToEndAsync(); Err = $process.StandardError.ReadToEndAsync() }
}

# 道具が終わるのを待ち、終了コード、ASCII、1 行以上 10 行以内を確かめて、出力の行を返す。
function Receive-Tool {
    [CmdletBinding()]
    param([int]$Code, [hashtable]$Run)
    $name = "[$($Run.Arguments)]"
    # 道具の上限は 480 秒である。
    Wait-Until { $Run.Process.HasExited -and $Run.Out.IsCompleted -and $Run.Err.IsCompleted } 600 "${name}: the tool did not end"
    $lines = [string[]]@(($Run.Out.Result -replace '\r?\n\z') -split '\r?\n') + @($Run.Err.Result -split '\r?\n' -ne '')
    $all = $lines -join ' | '
    Assert ($Run.Process.ExitCode -eq $Code) "${name}: exit $($Run.Process.ExitCode), wanted ${Code}: $all"
    Assert ($all -cmatch '\A[ -~]+\z') "${name}: no output or not ASCII: $all"
    Assert ($lines.Count -le 10) "${name}: $($lines.Count) lines: $all"
    $lines
}

function Invoke-Tool {
    [CmdletBinding()]
    param([int]$Code, [string[]]$Arguments = @())
    Receive-Tool $Code (Start-Tool $Arguments)
}

function Wait-Until {
    [CmdletBinding()]
    param([scriptblock]$Done, [int]$Seconds, [string]$Why)
    $clock = [System.Diagnostics.Stopwatch]::StartNew()
    while (-not (& $Done)) {
        Assert ($clock.Elapsed.TotalSeconds -lt $Seconds) "$Why in $Seconds s"
        Start-Sleep -Milliseconds 50
    }
}

function Assert-Green {
    [CmdletBinding()]
    param()
    $r = Invoke-Utf8Child cargo @('test', '--locked')
    Assert ($r.Code -eq 0) "cargo test: exit $($r.Code): $($r.ErrLines -match '\Aerror' | Select-Object -First 1)"
    foreach ($test in 'tests::answers', 'tests::adds') {
        Assert ($r.Out -cmatch "(?m)^test $test \.\.\. ok\r?$") "cargo test: $test did not run"
    }
}

# 道具を 1 回起こし、$Want の各行が出て、$Path のバイト列が変わらず、残りが無く、検体のテストが緑であることを見る。
# 戻した後の緑は、壊したコードの成果物が使い回されていないことの確かめを兼ねる。
# $Started が $false なら、道具がテストを走らせる前に断ったことも見る。
function Assert-Break {
    [CmdletBinding()]
    param([int]$Code, [string[]]$Want, [string[]]$Arguments, [string]$Path = 'crates\dep\src\lib.rs', [bool]$Started = $true)
    $file = [IO.Path]::GetFullPath($Path, $tree)
    $before = Read-Hashes $file
    Assert-Lines (Invoke-Tool $Code $Arguments) $Want
    Assert ([IO.Directory]::Exists("$tree\target\impl-check") -eq $Started) "the tool started a run: $(-not $Started)"
    Assert-Restored $before $file
}

# ファイルのバイト列が $Before と同じで、残りもプロセスも無く、検体のテストが緑であることを見る。
function Assert-Restored {
    [CmdletBinding()]
    param([string]$Before, [string]$File = $source)
    Assert ($Before -ceq (Read-Hashes $File)) 'the bytes of the file changed'
    Assert (-not [IO.Directory]::Exists($pending)) 'pending is still there'
    $left = @(Get-TreeProcess)
    Assert ($left.Count -eq 0) "processes of this tree are still there: $($left | ForEach-Object Id)"
    Assert-Green
}

function Assert-Lines {
    [CmdletBinding()]
    param([string[]]$Lines, [string[]]$Want)
    foreach ($line in $Want) { Assert (@($Lines -clike $line).Count -eq 1) "no line '$line': $($Lines -join ' | ')" }
}

function Get-TreeProcess { Get-Process | Where-Object { "$($_.Path)".StartsWith("$tree\", [StringComparison]::OrdinalIgnoreCase) } }

# ファイルごとの「パス ハッシュ」を 1 つの文字列にする。
function Read-Hashes {
    [CmdletBinding()]
    param([string[]]$Files)
    @(Get-FileHash -LiteralPath $Files | ForEach-Object { "$($_.Path) $($_.Hash)" }) -join "`n"
}

$source = "$tree\crates\dep\src\lib.rs"
$pending = "$tree\target\impl-check\pending"

$addToSub = @('-Path', 'crates\dep\src\lib.rs', '-Find', 'a + b', '-Replace', 'a - b', '--')

# 検体のテストを 1 本足す。$Body はテストの中身。
function Write-DepTest {
    [CmdletBinding()]
    param([string]$Body, [string]$Attribute = '')
    $path = 'crates\dep\src\lib.rs'
    Write-Specimen $path ($specimen[$path] -replace '\}\s*\z', "`n    #[test]`n    $Attribute`n    fn extra() {`n        $Body`n    }`n}`n")
}

function Write-ArekaTest {
    [CmdletBinding()]
    param([string]$Body)
    $path = 'crates\areka\src\main.rs'
    Write-Specimen $path ($specimen[$path] -replace '\}\s*\z', "`n    #[test]`n    fn extra() {`n        $Body`n    }`n}`n")
}

function Assert-NotBroken {
    [CmdletBinding()]
    param()
    Assert (@(Get-Item "$tree\target\impl-check\break-*\before.log").Count -eq 1) 'no before.log'
    Assert (-not (Test-Path "$tree\target\impl-check\break-*\broken.log")) 'the tests ran a second time'
}

# 壊れたコードのテストが走り始めるまで進めた道具を返す。テストは、Resume-Tool か 3 分が過ぎるまで終わらない。
function Start-BrokenTool {
    [CmdletBinding()]
    param()
    $started = "$tree\target\started.txt"
    Write-DepTest @'
if super::add(1, 2) != 3 {
            std::fs::write("../../target/started.txt", "").unwrap();
            for _ in 0..1800 {
                if std::path::Path::new("../../target/go.txt").exists() {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(100));
            }
            panic!();
        }
'@
    foreach ($file in $started, "$tree\target\go.txt") { if ([IO.File]::Exists($file)) { [IO.File]::Delete($file) } }
    $run = Start-Tool ($addToSub + '-p', 'dep')
    Wait-Until { [IO.File]::Exists($started) -or $run.Process.HasExited } 300 'the tests of the broken code did not start'
    if ($run.Process.HasExited) { throw "the tool ended before its tests of the broken code: $($run.Out.Result)" }
    Assert ([IO.File]::ReadAllText($source).Contains('a - b')) 'the file is not broken while the tests run'
    $run
}

function Resume-Tool {
    [CmdletBinding()]
    param([int]$Code, [hashtable]$Run)
    [IO.File]::WriteAllText("$tree\target\go.txt", '')
    Receive-Tool $Code $Run
}

# 壊れた状態で、道具を木ごと強制終了する。返り値: 壊す前のファイルの Read-Hashes
function Stop-BrokenTool {
    [CmdletBinding()]
    param()
    $run = Start-BrokenTool
    $run.Process.Kill($true)
    Wait-Until { $run.Process.HasExited -and -not (Get-TreeProcess) } 60 'the killed processes did not end'
    Assert ([IO.File]::ReadAllText($source).Contains('a - b')) 'the file is not broken after the kill'
    $text = [IO.File]::ReadAllText($source)
    [IO.File]::WriteAllText($source, $text.Replace('a - b', 'a + b'))
    Read-Hashes $source
    [IO.File]::WriteAllText($source, $text)
}

# 壊れた状態で強制終了された残りを、手で作る。
function Write-Leftover {
    [CmdletBinding()]
    param([string]$Path = $source)
    $null = [IO.Directory]::CreateDirectory($pending)
    $text = $specimen['crates\dep\src\lib.rs'] + "`n"
    [IO.File]::WriteAllText("$pending\original.bin", $text)
    [IO.File]::WriteAllText($Path, $text.Replace('a + b', 'a - b'))
    $state = @{ path = $Path; originalSha256 = (Get-FileHash "$pending\original.bin").Hash.ToLowerInvariant(); brokenSha256 = (Get-FileHash $Path).Hash.ToLowerInvariant() }
    [IO.File]::WriteAllText("$pending\state.json", ($state | ConvertTo-Json))
}

# 道具が残りを断り、ファイル、写し、状態のどれも書き換えず、両方の場所を出すことを見る。
function Assert-Refused {
    [CmdletBinding()]
    param([string]$Why, [string[]]$Arguments = @('-Restore'), [string]$File = $source)
    $watched = { @(Get-Item @($File, "$pending\*") -ErrorAction Ignore | ForEach-Object { Read-Hashes $_.FullName }) -join "`n" }
    $before = & $watched
    $lines = Invoke-Tool 1 $Arguments
    Assert-Lines $lines "impl-check-break: not restored: *$Why*; copy: $pending\original.bin; *"
    Assert ($before -ceq (& $watched)) "the refused leftover changed ($Why): $($lines -join ' | ')"
    Assert (-not (Test-Path "$tree\target\impl-check\break-*")) 'a run started on a refused leftover'
}

# 壊れたコードのテストが走っている間に $Harm で写しを損ない、ファイルを開いたままにして戻せなくする。
# 道具が写しと状態を置き直して終わり、ファイルを放した後の -Restore が戻すことを見る。
function Assert-CopyKept {
    [CmdletBinding()]
    param([scriptblock]$Harm)
    $run = Start-BrokenTool
    $before = [IO.File]::ReadAllText($source).Replace('a - b', 'a + b')
    & $Harm
    $held = [IO.File]::Open($source, 'Open', 'Read', 'Read')
    try { Assert-Lines (Resume-Tool 1 $run) "impl-check-break: not restored: $source; *; copy: $pending\original.bin; run -Restore" }
    finally { $held.Dispose() }
    Assert ([IO.File]::Exists("$pending\original.bin") -and [IO.File]::ReadAllText("$pending\original.bin") -ceq $before) 'the copy is not the original text'
    Assert ([IO.File]::Exists("$pending\state.json")) 'no state.json'
    Assert-Lines (Invoke-Tool 0 '-Restore') 'impl-check-break: recovered: crates/dep/src/lib.rs'
    Assert ([IO.File]::ReadAllText($source) -ceq $before) 'the file was not restored'
    Assert-Restored (Read-Hashes $source)
}

function Read-BrokenLog { [IO.File]::ReadAllText((Get-Item "$tree\target\impl-check\break-*\broken.log").FullName) }

# 項目は、自分だけの新しい作業木を今の場所にして走る。
$checks = @{
    break    = [ordered]@{
        # 長い項目を先に始める。
        'break timeout'        = {
            # 止め損ねても、3 分で自分から終わる。
            Write-DepTest @'
if super::add(1, 2) != 3 {
            std::fs::write("../../started.txt", "").unwrap();
            std::thread::sleep(std::time::Duration::from_secs(180));
            std::fs::write("../../ended.txt", "").unwrap();
            panic!();
        }
'@
            Assert-Green
            Assert-Break 1 @('*failed: *limit of 60 s*stopped*', 'restored: * same as before') (@('-TimeoutSec', '60') + $addToSub + '-p', 'dep')
            Assert ([IO.File]::Exists("$tree\started.txt")) 'the test did not start before the limit'
            Assert (-not [IO.File]::Exists("$tree\ended.txt")) 'the test ran to its end'
        }
        'break kill'           = {
            $others = { Read-Hashes (Get-ChildItem -LiteralPath $tree -Recurse -File -Force | ForEach-Object FullName | Where-Object { $_ -ne $source -and -not $_.StartsWith("$tree\target\") }) }
            $othersBefore = & $others
            $before = Stop-BrokenTool
            [IO.File]::WriteAllText("$pending\swap.bin", 'stray')
            Copy-Item -LiteralPath $pending -Destination "$tree\target\kept" -Recurse
            $broken = [IO.File]::ReadAllBytes($source)
            Assert-Lines (Invoke-Tool 0 '-Restore') 'impl-check-break: recovered: crates/dep/src/lib.rs'
            Assert-Restored $before
            Assert-Lines (Invoke-Tool 0 '-Restore') 'impl-check-break: nothing to restore'
            # 強制終了の直後の残りを置き直して、新しい起動に戻させる。断る起動も、戻したことを出す。
            foreach ($run in @(
                    @{ Code = 2; Find = 'a + b'; Want = 'impl-check-break: not caught, *', 'restored: * same as before' }
                    @{ Code = 1; Find = 'a * b'; Want = '*found 0 times*' })) {
                Copy-Item -LiteralPath "$tree\target\kept" -Destination $pending -Recurse
                [IO.File]::WriteAllBytes($source, $broken)
                Assert-Lines (Invoke-Tool $run.Code @('-Path', $source, '-Find', $run.Find, '-Replace', 'b + a', '--', '-p', 'dep')) (@('recovered: crates/dep/src/lib.rs') + $run.Want)
                Assert ($before -ceq (Read-Hashes $source)) 'the new run did not restore the file'
            }
            Assert-Restored $before
            Assert ($othersBefore -and $othersBefore -ceq (& $others)) 'another file of the tree changed'
        }
        'break refused'        = {
            Write-Leftover
            $broken = [IO.File]::ReadAllText($source)
            [IO.File]::AppendAllText($source, "// edited`n")
            Assert-Refused $source
            Assert-Refused $source ($addToSub + '-p', 'dep')
            [IO.File]::Delete($source)
            Assert-Refused $source
            [IO.File]::WriteAllText($source, $broken)
            # ここから、ファイルは壊した内容のままで、写しか状態が傷んでいる。
            $good = [IO.File]::ReadAllText("$pending\original.bin")
            $state = [IO.File]::ReadAllText("$pending\state.json")
            [IO.File]::WriteAllText("$pending\original.bin", $good.Substring(1))
            Assert-Refused $source
            [IO.File]::Delete("$pending\original.bin")
            Assert-Refused $source
            [IO.File]::WriteAllText("$pending\original.bin", $good)
            foreach ($bad in '', $state.Substring(0, 40), ($state -replace '"originalSha256"', '"none"'), ($state -replace '"path":\s*".*?"', '"path": null')) {
                [IO.File]::WriteAllText("$pending\state.json", $bad)
                Assert-Refused 'state.json'
            }
            # 作業木の外のファイルを指す状態。ハッシュはすべて合っている。
            $outside = "$tree-outside"
            try {
                $null = [IO.Directory]::CreateDirectory($outside)
                Write-Leftover "$outside\lib.rs"
                Assert-Refused "$outside\lib.rs" -File "$outside\lib.rs"
            }
            finally { [IO.Directory]::Delete($outside, $true) }
            [IO.File]::WriteAllText("$pending\state.json", $state)
            $null = Invoke-Tool 0 '-Restore'
            Assert ([IO.File]::ReadAllText($source) -ceq $good) 'the file was not restored'
            Assert-Restored (Read-Hashes $source)
        }
        'break not broken yet' = {
            # 写しの途中、壊す直前、写しを消す途中で強制終了された残り。
            $before = Read-Hashes $source
            foreach ($gone in 'state.json', 'none', 'original.bin') {
                Write-Leftover
                Write-Specimen 'crates\dep\src\lib.rs' "$($specimen['crates\dep\src\lib.rs'])`n"
                [IO.File]::Delete("$pending\$gone")
                Assert-Lines (Invoke-Tool 0 '-Restore') 'impl-check-break: nothing to restore'
                Assert (-not [IO.Directory]::Exists($pending)) "pending is still there (without $gone)"
                Assert ($before -ceq (Read-Hashes $source)) "the file changed (without $gone)"
            }
        }
        'break edited'         = {
            $run = Start-BrokenTool
            $before = [IO.File]::ReadAllText($source).Replace('a - b', 'a + b')
            [IO.File]::AppendAllText($source, "// edited`n")
            $edited = [IO.File]::ReadAllText($source)
            Assert-Lines (Resume-Tool 1 $run) @('*failed: *changed*during the run*', 'restored: * same as before', "edited: $tree\target\impl-check\break-*\edited.bin")
            Assert ([IO.File]::ReadAllText((Get-Item "$tree\target\impl-check\break-*\edited.bin").FullName) -ceq $edited) 'edited.bin is not the edited text'
            Assert ([IO.File]::ReadAllText($source) -ceq $before) 'the file was not restored'
            Assert-Restored (Read-Hashes $source)
            # 消えたファイルには、残す物が無い。
            $run = Start-BrokenTool
            [IO.File]::Delete($source)
            Assert-Lines (Resume-Tool 1 $run) @('*failed: *changed*during the run*', 'restored: * same as before')
            Assert ([IO.File]::ReadAllText($source) -ceq $before) 'the deleted file was not restored'
            Assert (-not [IO.Directory]::Exists($pending)) 'pending is still there'
        }
        'break edit not saved' = {
            $run = Start-BrokenTool
            $null = [IO.Directory]::CreateDirectory("$((Get-Item "$tree\target\impl-check\break-*").FullName)\edited.bin")
            $broken = [IO.File]::ReadAllText($source)
            [IO.File]::AppendAllText($source, "// edited`n")
            $edited = Read-Hashes $source
            $lines = Resume-Tool 1 $run
            Assert ($edited -ceq (Read-Hashes $source)) 'an edit that was not saved is gone'
            Assert-Lines $lines "impl-check-break: not restored: $source; *; copy: $pending\original.bin; *"
            Assert (@($lines -clike '*edited: *').Count -eq 0) 'the tool names an edited.bin that is not there'
            [IO.File]::WriteAllText($source, $broken)
            $null = Invoke-Tool 0 '-Restore'
            Assert-Restored (Read-Hashes $source)
        }
        'break second, held'   = {
            $run = Start-BrokenTool
            $before = [IO.File]::ReadAllText($source).Replace('a - b', 'a + b')
            $all = Read-Hashes @($source, "$pending\original.bin", "$pending\state.json")
            foreach ($arguments in @('-Restore'), ($addToSub + '-p', 'dep')) {
                Assert-Lines (Invoke-Tool 1 $arguments) '*failed: another impl-check-break * is running; no file was touched'
            }
            Assert ($all -ceq (Read-Hashes @($source, "$pending\original.bin", "$pending\state.json"))) 'the second tool touched a file'
            # 1 本目が戻すときに、ファイルを差し替えられなくする。
            $held = [IO.File]::Open($source, 'Open', 'Read', 'Read')
            try {
                Assert-Lines (Resume-Tool 1 $run) "impl-check-break: not restored: $source; *; copy: $pending\original.bin; run -Restore"
                Assert-Lines (Invoke-Tool 1 '-Restore') "impl-check-break: not restored: $source; *; copy: $pending\original.bin; run -Restore"
            }
            finally { $held.Dispose() }
            Assert ([IO.File]::ReadAllText("$pending\original.bin") -ceq $before) 'the copy is not the original text'
            Assert-Lines (Invoke-Tool 0 '-Restore') 'impl-check-break: recovered: crates/dep/src/lib.rs'
            Assert ([IO.File]::ReadAllText($source) -ceq $before) 'the file was not restored'
            Assert-Restored (Read-Hashes $source)
        }
        'break copy deleted'   = { Assert-CopyKept { [IO.Directory]::Delete($pending, $true) } }
        'break copy damaged'   = { Assert-CopyKept { [IO.File]::WriteAllText("$pending\original.bin", 'junk') } }
        'break copy not kept'  = {
            # 写しを置き直せないときは、無い写しの場所を出さない。
            $run = Start-BrokenTool
            [IO.File]::Delete("$pending\original.bin")
            $null = [IO.Directory]::CreateDirectory("$pending\original.bin")
            $held = [IO.File]::Open($source, 'Open', 'Read', 'Read')
            try { $lines = Resume-Tool 1 $run }
            finally { $held.Dispose() }
            Assert-Lines $lines "impl-check-break: not restored: $source; *; the copy of the original text could not be written: *"
            Assert (@($lines -clike '*copy: *').Count -eq 0) 'the tool names a copy that is not there'
        }
        'break specimen'       = { Assert-Green }
        'break red'            = {
            Assert-Break 0 @('impl-check-break: caught, 2 red', '  tests::adds', '  tests::answers', 'restored: crates/dep/src/lib.rs sha256 * same as before', "log: $tree\target\impl-check\break-*") @(
                '-Path', 'crates/dep/src/lib.rs', '-Find', 'a + b', '-Replace', 'a - b', '--', '--workspace', '--no-fail-fast', '--', '--test-threads=1')
        }
        'break red from files' = {
            # 置き換えた文字列が 1 文字でも変われば、テスト word は緑のままになる。
            Write-Specimen 'crates\dep\src\lib.rs' (@'
pub const WORD: &str = r#"
/WA "a"
"#;

pub fn add(a: i32, b: i32) -> i32 {
    a + b
}

#[cfg(test)]
mod tests {
    #[test]
    fn adds() {
        assert_eq!(super::add(1, 2), 3);
    }

    #[test]
    fn word() {
        assert_ne!(super::WORD, "\n/\u{5DEE} \"b\"\n");
    }
}
'@.Replace('WA', "`u{548C}"))
            Write-Specimen 'find.txt' "/`u{548C} `"a`"`n`"#;"
            Write-Specimen 'replace.txt' "/`u{5DEE} `"b`"`n`"#;"
            Assert-Break 0 @('impl-check-break: caught, 1 red', '  tests::word') @(
                '-Path', "$tree\crates\dep\src\lib.rs", '-FindFile', "$tree\find.txt", '-ReplaceFile', 'replace.txt', '--', '-p', 'dep')
        }
        'break green'          = {
            Assert-Break 2 @('impl-check-break: not caught, *', 'restored: * same as before') @(
                '-Path', 'crates\dep\src\lib.rs', '-Find', 'a + b', '-Replace', 'b + a', '--', '-p', 'dep')
        }
        'break found 0'        = {
            Assert-Break 1 '*found 0 times*' @('-Path', 'crates\dep\src\lib.rs', '-Find', 'a * b', '-Replace', 'a - b', '--', '-p', 'dep') -Started $false
        }
        'break found 2'        = {
            Assert-Break 1 '*found 2 times*' @('-Path', 'crates\dep\src\lib.rs', '-Find', 'add(', '-Replace', 'sub(', '--', '-p', 'dep') -Started $false
        }
        'break same text'      = {
            Assert-Break 1 '*the same text*' @('-Path', 'crates\dep\src\lib.rs', '-Find', 'a + b', '-Replace', 'a + b', '--', '-p', 'dep') -Started $false
        }
        'break no such file'   = {
            Assert-Break 1 '*no such file*' @('-Path', 'crates\dep\src\none.rs', '-Find', 'a + b', '-Replace', 'a - b', '--', '-p', 'dep') -Started $false
        }
        'break outside'        = {
            # 名前の頭が作業木と同じ、隣のフォルダに置く。
            $outside = "$tree-outside"
            try {
                $null = [IO.Directory]::CreateDirectory($outside)
                [IO.File]::Copy("$tree\crates\dep\src\lib.rs", "$outside\lib.rs", $true)
                Assert-Break 1 '*outside the worktree*' @('-Path', "$outside\lib.rs", '-Find', 'a + b', '-Replace', 'a - b', '--', '-p', 'dep') "$outside\lib.rs" $false
            }
            finally { [IO.Directory]::Delete($outside, $true) }
        }
        'break red before'     = {
            Write-DepTest 'panic!()' '#[ignore]'
            Assert-Break 1 '*nothing was broken*red before the break*' ($addToSub + '-p', 'dep', '--', '--include-ignored')
            Assert-NotBroken
        }
        'break 0 before'       = {
            Assert-Break 1 '*nothing was broken*no test ran*' ($addToSub + '-p', 'dep', '--', 'no_such_test')
            Assert-NotBroken
        }
        'break compile'        = {
            Assert-Break 1 @('*failed: compile failed: error*', 'restored: * same as before') @(
                '-Path', 'crates\dep\src\lib.rs', '-Find', 'a + b', '-Replace', '"a"', '--', '-p', 'dep')
        }
        'break abnormal'       = {
            # 名前の読める赤（tests::adds）が一緒に在っても、赤と数えない。
            Write-ArekaTest 'if super::answer() != 42 { std::process::exit(3) }'
            Assert-Break 1 @('*failed: *ended abnormally: areka-*', 'restored: * same as before') ($addToSub + '--workspace', '--no-fail-fast')
            Assert ((Read-BrokenLog) -cmatch '(?m)^test tests::adds \.\.\. FAILED') 'no readable red beside the abnormal end'
        }
        'break abnormal green' = {
            Write-DepTest @'
unsafe extern "C" {
            fn atexit(call: extern "C" fn()) -> i32;
            fn _exit(code: i32) -> !;
        }
        extern "C" fn fail() {
            // SAFETY: only ends the process and never returns.
            unsafe { _exit(3) }
        }
        if super::add(1, 2) != 3 {
            // SAFETY: fail takes no arguments and lives until the process ends.
            unsafe { atexit(fail) };
        }
'@
            Assert-Break 1 @('*failed: *ended abnormally: dep-*', 'restored: * same as before') ($addToSub + '-p', 'dep', '--', 'extra')
            Assert ((Read-BrokenLog) -cmatch '(?m)^test result: ok\. 1 passed') 'the result was not green before the abnormal end'
        }
        'break exit 0'         = {
            Write-ArekaTest 'if super::answer() != 42 { std::process::exit(0) }'
            Assert-Break 1 @('*failed: *ended abnormally: areka-*', 'restored: * same as before') @(
                '-Path', 'crates\areka\src\bindings.rs', '-Find', '40', '-Replace', '41', '--', '--workspace', '--', '--test-threads=1') 'crates\areka\src\bindings.rs'
            Assert ((Read-BrokenLog) -cmatch '(?m)^test tests::adds \.\.\. ok') 'no green program after the abnormal end'
        }
        'break not rebuilt'    = {
            Write-DepTest 'println!("\n   Compiling x v0.0.0");'
            Assert-Break 1 @('*failed: *green*nothing was rebuilt*', 'restored: * same as before') @(
                '-Path', 'crates\areka\src\bindings.rs', '-Find', '40', '-Replace', '41', '--', '-p', 'dep', '--', '--nocapture') 'crates\areka\src\bindings.rs'
        }
        'break failure midway' = {
            [IO.File]::AppendAllText("$tree\tools\impl-check-common.ps1", @'

$realLogged = ${function:Invoke-Logged}
$loggedCalls = 0
function Invoke-Logged {
    if (++$script:loggedCalls -eq 2) {
        [IO.File]::Copy("$PSScriptRoot\..\crates\dep\src\lib.rs", "$PSScriptRoot\seen.txt")
        throw 'failed midway'
    }
    & $realLogged @args
}
'@)
            Assert-Break 1 @('impl-check-break: failed: failed midway', 'restored: * same as before') ($addToSub + '-p', 'dep')
            Assert ([IO.File]::ReadAllText("$tree\tools\seen.txt").Contains('a - b')) 'the file was not broken at the failure'
        }
        'break found overlap'  = {
            Write-DepTest 'assert_eq!("xyyyx".len(), 5);'
            Assert-Break 1 '*found 2 times*' @('-Path', 'crates\dep\src\lib.rs', '-Find', 'yy', '-Replace', 'zz', '--', '-p', 'dep') -Started $false
        }
        'break arguments'      = {
            foreach ($flag in '-q', '--verbose', '-rv') {
                Assert-Lines (Invoke-Tool 1 ($addToSub + '-p', 'dep', $flag)) 'impl-check-break: failed: cargo test -q *'
            }
            Write-Leftover
            foreach ($more in @('-Path', 'crates\dep\src\lib.rs'), @('--', '-p', 'dep')) {
                Assert-Lines (Invoke-Tool 1 (@('-Restore') + $more)) '*failed: -Restore takes no other arguments'
            }
            Assert ([IO.File]::Exists("$pending\state.json")) 'a wrong call touched the leftover'
        }
    }
    warnings = [ordered]@{
        'warnings specimen' = { Assert-Green }
    }
    rerun    = [ordered]@{
        'rerun specimen' = { Assert-Green }
    }
}

if ($extra -or -not $checks.ContainsKey("$target") -or ($item -and -not $checks[$target].Contains($item))) {
    "FAIL selftest arguments: unknown: $(Show-Ascii "$args" 0); usage: <break|warnings|rerun> [item]"
    exit 1
}

if ($item) {
    # 検体のビルドの出力を、作業木の外へ出さず、置き場所も変えない。
    Get-ChildItem Env: | Where-Object Name -Match '\A(CARGO_TARGET_DIR|CARGO_BUILD_(TARGET|TARGET_DIR|BUILD_DIR)|(CARGO_(BUILD|ENCODED)_)?RUSTFLAGS|(CARGO_BUILD_)?RUSTC(_WORKSPACE)?_WRAPPER)\z' | Remove-Item
    $env:CARGO_NET_OFFLINE = 'true'
    $failures = @()
    try {
        Remove-Specimen
        New-Specimen
        Set-Location -LiteralPath $tree
        $null = & $checks[$target][$item]
    }
    catch { $failures += $_.Exception.Message ? $_.Exception.Message : 'no reason given' }
    finally {
        foreach ($process in $tools) { if (-not $process.HasExited) { $process.Kill($true) } }
        try { Remove-Specimen } catch { $failures += "cleanup: $($_.Exception.Message)" }
    }
    if ($failures.Count) { "FAIL selftest ${item}: $(Show-Ascii ($failures -join '; ') 0)"; exit 1 }
    "ok selftest $item"
    exit 0
}

$self = $PSCommandPath
$lines = @($checks[$target].Keys | ForEach-Object -ThrottleLimit 4 -Parallel {
        . (Join-Path (Split-Path -Parent $using:self) 'tool-common.ps1')
        $name = $_
        try {
            $r = Invoke-Utf8Child pwsh @('-NoProfile', '-File', $using:self, $using:target, $name)
            $said = $r.Out.Trim()
            if ($said -clike 'FAIL selftest *' -or ($r.Code -eq 0 -and $said -ceq "ok selftest $name")) { $said }
            else { "FAIL selftest ${name}: exit $($r.Code): $(Show-Ascii "$said $($r.ErrLines)" 0)" }
        }
        catch { "FAIL selftest ${name}: $(Show-Ascii $_.Exception.Message 0)" }
    })
$failed = @($lines -cnotlike 'ok selftest *')
if ($lines.Count -ne $checks[$target].Count) { $failed += "FAIL selftest ${target}: $($lines.Count) results for $($checks[$target].Count) items" }
if ($failed.Count) { $failed; exit 1 }
"ok selftest ${target}: $($lines.Count) items"
exit 0

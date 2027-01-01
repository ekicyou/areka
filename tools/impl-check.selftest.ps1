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

# 写した道具を起こし、終了コード、ASCII、1 行以上 10 行以内を確かめて、出力の行を返す。
function Invoke-Tool {
    [CmdletBinding()]
    param([int]$Code, [string[]]$Arguments = @())
    $tool = "$tree\tools\impl-check-$target.ps1"
    Assert ([IO.File]::Exists($tool)) "no such tool: impl-check-$target.ps1"
    $r = Invoke-Utf8Child pwsh (@('-NoProfile', '-File', $tool) + $Arguments)
    $lines = [string[]]@(($r.Out -replace '\r?\n\z') -split '\r?\n') + $r.ErrLines
    $all = $lines -join ' | '
    Assert ($r.Code -eq $Code) "[$Arguments]: exit $($r.Code), wanted ${Code}: $all"
    Assert ($all -cmatch '\A[ -~]+\z') "[$Arguments]: no output or not ASCII: $all"
    Assert ($lines.Count -le 10) "[$Arguments]: $($lines.Count) lines: $all"
    $lines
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
    $before = [Convert]::ToHexString([IO.File]::ReadAllBytes($file))
    $lines = Invoke-Tool $Code $Arguments
    Assert ($before -ceq [Convert]::ToHexString([IO.File]::ReadAllBytes($file))) 'the bytes of the file changed'
    foreach ($line in $Want) { Assert (@($lines -clike $line).Count -eq 1) "no line '$line': $($lines -join ' | ')" }
    Assert (-not [IO.Directory]::Exists("$tree\target\impl-check\pending")) 'pending is still there'
    Assert ([IO.Directory]::Exists("$tree\target\impl-check") -eq $Started) "the tool started a run: $(-not $Started)"
    $left = @(Get-Process | Where-Object { "$($_.Path)".StartsWith("$tree\", [StringComparison]::OrdinalIgnoreCase) })
    Assert ($left.Count -eq 0) "processes of this tree are still there: $($left | ForEach-Object Id)"
    Assert-Green
}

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

function Read-BrokenLog { [IO.File]::ReadAllText((Get-Item "$tree\target\impl-check\break-*\broken.log").FullName) }

# 項目は、自分だけの新しい作業木を今の場所にして走る。
$checks = @{
    break    = [ordered]@{
        # いちばん長いので、先に始める。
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

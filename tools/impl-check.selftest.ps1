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

$depLib = 'crates\dep\src\lib.rs'

# 道具の出力が挙げる記録のフォルダ。
function Get-LogFolder {
    [CmdletBinding()]
    param([string[]]$Lines)
    Assert-Lines $Lines "log: $tree\target\impl-check\$target-*"
    @($Lines -clike 'log: *')[0].Substring(5)
}

function Assert-Kept {
    [CmdletBinding()]
    param([string[]]$Lines, [string]$Name, [string[]]$Want)
    $kept = [IO.File]::ReadAllText("$(Get-LogFolder $Lines)\$Name")
    Assert ($kept -ceq -join @($Want | ForEach-Object { "$_`r`n" })) "${Name}: $kept"
}

# 結論が $Head で、項目と new.txt が、ちょうど $Want の並びであることを見る。
function Assert-Items {
    [CmdletBinding()]
    param([string[]]$Lines, [string]$Head, [string[]]$Want)
    Assert ($Lines[0] -ceq $Head -and (@($Lines -clike '  *') -join "`n") -ceq (@($Want | ForEach-Object { "  $_" }) -join "`n")) "wanted '$Head' and $($Want.Count) items: $($Lines -join ' | ')"
    Assert-Kept $Lines 'new.txt' $Want
}

# {0} が真なら、緑の結果を出した後に終了コード 3 で終わるテストの中身。
$failAtExit = @'
unsafe extern "C" {{
            fn atexit(call: extern "C" fn()) -> i32;
            fn _exit(code: i32) -> !;
        }}
        extern "C" fn fail() {{
            // SAFETY: only ends the process and never returns.
            unsafe {{ _exit(3) }}
        }}
        if {0} {{
            // SAFETY: fail takes no arguments and lives until the process ends.
            unsafe {{ atexit(fail) }};
        }}
'@

$fullLog = "$tree\target\full.log"
$rerunFull = @('-Log', 'target\full.log', '-Times', '2')

# 命令を走らせ、標準出力と標準エラーを、出た順のまま 1 つの文字列で返す。
function Read-Output {
    [CmdletBinding()]
    param([int]$Code, [string]$Command)
    $null = [IO.Directory]::CreateDirectory("$tree\target")
    cmd /d /c "($Command) > target\part.log 2>&1"
    $text = [IO.File]::ReadAllText("$tree\target\part.log")
    Assert ($LASTEXITCODE -eq $Code) "${Command}: exit $LASTEXITCODE, wanted ${Code}: $text"
    $text
}

# tools/test-all.ps1 の記録と同じ形で、target\full.log を書く。
# $Steps は、テストの段の名前ごとの @(状態, 本物の出力)。$Check は、検査の組の段 encoding check の状態。
function Write-FullLog {
    [CmdletBinding()]
    param([System.Collections.Specialized.OrderedDictionary]$Steps, [string]$Check = 'OK')
    $list = { param([System.Collections.Specialized.OrderedDictionary]$States, [string]$Scope)
        foreach ($name in $States.Keys) {
            $state = $States[$name]
            $state -ceq 'SKIP' ? "SKIP  $name (skipped (sample fetch failed))" : "$($state.PadRight(4))  $name (1 s, exit code $($state -ceq 'OK' ? 0 : 101))"
        }
        if ($Scope -ceq 'steps') { "`nTHIRD-PARTY-NOTICES.md has changes (dependencies changed; include it in the commit)" }
        $red = @($States.Values | Where-Object { $_ -ceq 'FAIL' }).Count
        $red ? "`nred: $red $Scope" : "`nall $Scope green"
    }
    $checkStates = [ordered]@{ 'fmt --check' = 'OK'; 'encoding check' = $Check }
    $states = [ordered]@{ 'sample fetch' = @($Steps.Values | Where-Object { $_[0] -ceq 'SKIP' }).Count ? 'FAIL' : 'OK' }
    $text = @("`n==> sample fetch"
        foreach ($name in $Steps.Keys) {
            $states[$name] = $Steps[$name][0]
            "`n==> $name$($states[$name] -ceq 'SKIP' ? ' skipped (sample fetch failed)' : '')"
            $Steps[$name][1]
        }
        "`n==> wait for checks"
        foreach ($name in $checkStates.Keys) { "`n==> $name" }
        "`n==== check results (commit 0123456, uncommitted changes at start: 0) ===="
        & $list $checkStates 'checks'
        "`n==> helpers beside areka.exe"
        "`n==== results (commit 0123456, uncommitted changes at start: 0) ====")
    $states['wait for checks'] = 'OK'
    foreach ($name in $checkStates.Keys) { $states[$name] = $checkStates[$name] }
    $states['helpers beside areka.exe'] = 'OK'
    [IO.File]::WriteAllText($fullLog, (($text + @(& $list $states 'steps')) -join "`n") + "`n")
}

# 記録の中の、正規表現 $Find に当たる所を $Put に置き換えて道具を起こし、$Code で終わって $Want が出ることを見る。記録は元に戻す。
function Assert-EditedLog {
    [CmdletBinding()]
    param([string]$Find, [string]$Put, [string]$Want, [int]$Code = 1)
    $text = [IO.File]::ReadAllText($fullLog)
    Assert ($text -cmatch $Find) "the log has no $Find"
    [IO.File]::WriteAllText($fullLog, ($text -creplace $Find, $Put))
    Assert-Lines (Invoke-Tool $Code $rerunFull) $Want
    [IO.File]::WriteAllText($fullLog, $text)
}

# 道具が残した、回ごとの出力の数。
function Measure-RunLog {
    [CmdletBinding()]
    param([string[]]$Lines)
    @(Get-Item "$(Get-LogFolder $Lines)\*-*.log").Count
}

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
        'break compile before' = {
            Write-DepTest '#[cfg(not(debug_assertions))] compile_error!("release");'
            Assert-Break 1 '*nothing was broken*compile failed*' ($addToSub + '--release', '-p', 'dep')
            Assert-NotBroken
        }
        'break abnormal before' = {
            Write-DepTest 'std::process::exit(3)' '#[ignore]'
            Assert-Break 1 '*nothing was broken*ended abnormally*' ($addToSub + '-p', 'dep', '--', '--include-ignored')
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
            Write-DepTest ($failAtExit -f 'super::add(1, 2) != 3')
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
        'warnings specimen'  = { Assert-Green }
        'warnings new'       = {
            # lib とテストで 2 回出る警告、マクロの中の警告、.. を通るパスの警告。
            Write-Specimen $depLib "fn unused() {}`n$($specimen[$depLib])`n"
            Write-Specimen 'crates\areka\src\main.rs' "#[path = `"../tests/extra.rs`"]`nmod extra;`nmacro_rules! make {`n    () => { fn made() {} };`n}`nmake!();`n$($specimen['crates\areka\src\main.rs'])`n"
            Write-Specimen 'crates\areka\tests\extra.rs' "fn far() {}`n"
            $want = @(
                'crates/areka/src/main.rs:4:16 dead_code: function `made` is never used'
                'crates/areka/tests/extra.rs:1:4 dead_code: function `far` is never used'
                'crates/dep/src/lib.rs:1:4 dead_code: function `unused` is never used')
            $first = Invoke-Tool 2
            Assert-Items $first 'impl-check-warnings: 3 new warnings, 0 excluded' $want
            Assert (@([IO.File]::ReadAllLines("$(Get-LogFolder $first)\check.json") -cmatch 'function `unused` is never used').Count -eq 2) 'the warning did not come twice'
            # 変えていないコードの 2 回目。cargo は控えの警告を、違う順で出すことが在る。
            $second = Invoke-Tool 2
            Assert ((Get-LogFolder $first) -cne (Get-LogFolder $second)) 'the second run did not keep its own log'
            Assert (($first -cnotlike 'log: *' -join "`n") -ceq ($second -cnotlike 'log: *' -join "`n")) "the second run differs: $($second -join ' | ')"
        }
        'warnings excluded'  = {
            # 名前が bindings.rs でも、指示書に無いファイルは除かない。
            Write-Specimen 'crates\areka\src\bindings.rs' "$($specimen['crates\areka\src\bindings.rs'])`nfn gone() {}`n"
            $lines = Invoke-Tool 0
            Assert-Items $lines 'impl-check-warnings: 0 new warnings, 1 excluded' @()
            Assert-Kept $lines 'excluded.txt' @('crates/areka/src/bindings.rs:2:4 dead_code: function `gone` is never used')
            Write-Specimen $depLib "mod bindings;`n$($specimen[$depLib])`n"
            Write-Specimen 'crates\dep\src\bindings.rs' "fn own() {}`n"
            Assert-Items (Invoke-Tool 2) 'impl-check-warnings: 1 new warnings, 1 excluded' @('crates/dep/src/bindings.rs:1:4 dead_code: function `own` is never used')
            [IO.File]::WriteAllText("$tree\crates\tool-bindings\src\areka.txt", "--in default`n")
            Assert-Lines (Invoke-Tool 1) 'impl-check-warnings: failed: no --out line *'
        }
        'warnings package'   = {
            # フォルダと名前の違うクレートは、package_id の形が違う。
            foreach ($path in 'Cargo.toml', 'Cargo.lock', 'crates\areka\Cargo.toml') {
                Write-Specimen $path ($specimen[$path] -replace 'crates/dep', 'crates/folder' -replace '\.\./dep', '../folder')
            }
            [IO.Directory]::Move("$tree\crates\dep", "$tree\crates\folder")
            Write-Specimen 'crates\folder\src\lib.rs' "fn unused() {}`n$($specimen[$depLib])`n"
            Write-Specimen 'crates\areka\src\main.rs' "fn own() {}`n$($specimen['crates\areka\src\main.rs'])`n"
            $own = 'crates/areka/src/main.rs:1:4 dead_code: function `own` is never used'
            $dep = 'crates/folder/src/lib.rs:1:4 dead_code: function `unused` is never used'
            $lines = Invoke-Tool 2 @('-Package', 'areka')
            Assert-Items $lines 'impl-check-warnings: 1 new warnings, 0 excluded' @($own)
            Assert ([IO.File]::ReadAllText("$(Get-LogFolder $lines)\check.json").Contains('function `unused` is never used')) 'cargo did not show the warning of the dependency'
            Assert-Items (Invoke-Tool 2 @('-Package', 'dep')) 'impl-check-warnings: 1 new warnings, 0 excluded' @($dep)
            Assert-Items (Invoke-Tool 2 @('-Package', 'areka,dep')) 'impl-check-warnings: 2 new warnings, 0 excluded' @($own, $dep)
            Assert-Lines (Invoke-Tool 1 @('-Package', 'areka,none')) 'impl-check-warnings: failed: *package ID*none*'
            foreach ($bad in 'are*', 'areka,', 'dep@0.0.0') {
                Assert-Lines (Invoke-Tool 1 @('-Package', $bad)) 'impl-check-warnings: failed: -Package takes *'
            }
            Assert-Lines (Invoke-Tool 1 @('--', '-p', 'areka')) 'impl-check-warnings: failed: no arguments *'
        }
        'warnings compile'   = {
            Write-Specimen $depLib "fn unused() {}`n$($specimen[$depLib].Replace('a + b', '"a"'))`n"
            $lines = Invoke-Tool 1
            Assert-Lines $lines 'impl-check-warnings: failed: the check did not finish: crates/dep/src/lib.rs:3:5 E0308: mismatched types'
            Assert (@($lines -clike '*new warning*').Count -eq 0) "a count beside the failure: $($lines -join ' | ')"
            Write-Specimen 'crates\dep\Cargo.toml' '[package'
            Assert-Lines (Invoke-Tool 1) 'impl-check-warnings: failed: the check did not finish: error: *'
        }
        'warnings of cargo'  = {
            Write-Specimen 'crates\dep\Cargo.toml' "$($specimen['crates\dep\Cargo.toml'])`nnonsense = 1`n"
            $lines = Invoke-Tool 0
            Assert-Items $lines 'impl-check-warnings: 0 new warnings, 0 excluded' @()
            Assert ([IO.File]::ReadAllText("$(Get-LogFolder $lines)\check.err.log") -cmatch 'unused manifest key: package\.nonsense') 'check.err.log does not have the warning of cargo'
        }
        'warnings no place'  = {
            Write-Specimen '.cargo\config.toml' "$($specimen['.cargo\config.toml'])`nrustflags = [`"-Ctarget-feature=+nonsense`"]`n"
            $lines = Invoke-Tool 2
            Assert-Lines $lines @('impl-check-warnings: 2 new warnings, 0 excluded', '  areka: *nonsense*', '  dep: *nonsense*')
        }
        'warnings i686'      = {
            Write-Specimen $depLib "#[cfg(target_arch = `"x86`")]`nfn narrow() {}`n$($specimen[$depLib])`n"
            Assert-Items (Invoke-Tool 0) 'impl-check-warnings: 0 new warnings, 0 excluded' @()
            Assert-Items (Invoke-Tool 2 '-I686') 'impl-check-warnings: 1 new warnings, 0 excluded' @('crates/dep/src/lib.rs:2:4 dead_code: function `narrow` is never used')
        }
        'warnings many'      = {
            # 行の番号は、文字ではなく数の順に並ぶ。
            Write-Specimen $depLib "$(-join @(1..12 | ForEach-Object { "fn f$_() {}`n" }))$($specimen[$depLib])`n"
            $want = @(1..12 | ForEach-Object { "crates/dep/src/lib.rs:${_}:4 dead_code: function ``f$_`` is never used" })
            $lines = Invoke-Tool 2
            Assert-Lines $lines @('impl-check-warnings: 12 new warnings, 0 excluded', "  12 in all, 5 not shown; full list: $(Get-LogFolder $lines)\new.txt")
            Assert (($lines[1..7] -join "`n") -ceq (@($want[0..6] | ForEach-Object { "  $_" }) -join "`n")) "the first 7 are not shown: $($lines -join ' | ')"
            Assert-Kept $lines 'new.txt' $want
        }
    }
    rerun    = [ordered]@{
        'rerun specimen'   = { Assert-Green }
        'rerun no red'     = {
            $green = Read-Output 0 'cargo test --locked'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('OK', $green); 'i686 tests (host-32)' = @('OK', $green) })
            $lines = Invoke-Tool 0 $rerunFull
            Assert ($lines[0] -ceq 'impl-check-rerun: 0 red tests in the log' -and $lines.Count -eq 2) "not only 0 red: $($lines -join ' | ')"
            $notDone = 'impl-check-rerun: failed: the log does not reach the end of the full test*'
            $notRead = 'impl-check-rerun: failed: cannot read *'
            Assert-EditedLog '(?s)\n==> wait for checks.*' '' $notDone
            # 検査の組の終わりだけが在る。
            Assert-EditedLog '(?s)(?<=\nall checks green\n).*' '' $notDone
            Assert-EditedLog '(?s)(?<=\n==== results [^\n]+\n).*' '' $notDone
            Assert-EditedLog '\nall steps green\n' '' $notDone
            # 終わりまで達した記録の後ろに、途中で切れた記録が続く。
            Assert-EditedLog '(?<=\nall steps green\n)\z' "`n==> sample fetch`n" $notDone
            Assert-EditedLog '(?<=\n)all steps green' 'red: 1 steps' $notRead
            Assert-EditedLog '(?<=\n)OK(?=    sample fetch )' 'ok' $notRead
            Assert-EditedLog '(?m)^     Running ' '     Started ' $notRead
        }
        'rerun steps'      = {
            $green = Read-Output 0 'cargo test --locked'
            $failed = ': failed, but the log has no red test of this step*'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', $green) })
            Assert-Lines (Invoke-Tool 1 $rerunFull) "  x64 workspace tests$failed"
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('OK', $green) }) 'FAIL'
            Assert-Lines (Invoke-Tool 1 $rerunFull) "  encoding check$failed"
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('SKIP', ''); 'dola toml feature tests' = @('OK', $green) })
            Assert-Lines (Invoke-Tool 1 $rerunFull) @("  sample fetch$failed", '  x64 workspace tests: skipped*')
            Write-DepTest 'panic!()'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('OK', (Read-Output 101 'cargo test --locked --no-fail-fast')) })
            Assert-Lines (Invoke-Tool 1 $rerunFull) '  x64 workspace tests: OK in the list, but the log has a red test program*'
            Assert-EditedLog '\nOK    x64 workspace tests [^\n]+' '' '  x64 workspace tests: not in the list*'
        }
        'rerun red'        = {
            Write-DepTest 'panic!()'
            $red = Read-Output 101 'cargo test --locked --no-fail-fast'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', $red) })
            $item = '  x64 workspace tests  tests::extra'
            $lines = Invoke-Tool 2 $rerunFull
            Assert-Lines $lines @('impl-check-rerun: 0 problems, 1 of 1 rerun tests red', '  2/2 red  x64 workspace tests  tests::extra')
            Assert ((Measure-RunLog $lines) -eq 2) "not 2 logs: $($lines -join ' | ')"
            Write-ArekaTest 'panic!()'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', (Read-Output 101 'cargo test --locked --no-fail-fast')); 'i686 tests (host-32)' = @('FAIL', $red) })
            Assert-Lines (Invoke-Tool 2 $rerunFull) @('impl-check-rerun: 0 problems, 3 of 3 rerun tests red', '  2/2 red  i686 tests (host-32)  tests::extra')
            # 見出しの 1 行が壊れて、赤の組が前の赤の組に混ざった。
            Assert-EditedLog '(?m)^     Running (?=unittests src\\lib\.rs \(target\\debug\\build\\dep/[^\n]+\n(?s:.+)\n==> i686 )' '     Run' '  x64 workspace tests: cargo reports 2 red test programs, but only 1 can be read*'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', $red) })
            Assert-EditedLog '(?m)^    tests::extra\r?\n' '' '  x64 workspace tests: *names*cannot be read*dep-*'
            Assert ($red -cmatch '\((target\\debug)(\\build\\dep/.+\.exe)\)') "no program of dep: $red"
            $exe = "$tree\$($Matches[1])$($Matches[2])"
            Assert-EditedLog '(?<=\()target\\debug\\build\\dep/\w+\\out' 'target\debug\deps' "${item}: *cannot tell the crate*"
            $i686 = "$tree\target\i686-pc-windows-msvc\debug$($Matches[2])"
            $asI686 = @('(?<=\()target\\debug(?=\\build\\dep/)', 'target\i686-pc-windows-msvc\debug')
            Assert-EditedLog @asI686 "${item}: no such program: *"
            $null = [IO.Directory]::CreateDirectory([IO.Path]::GetDirectoryName($i686))
            [IO.File]::Copy($exe, $i686)
            Assert-EditedLog @asI686 '  2/2 red  x64 workspace tests  tests::extra' 2
            [IO.Directory]::Move("$tree\crates\dep", "$tree\crates\other")
            Assert-Lines (Invoke-Tool 1 $rerunFull) "${item}: no such folder of a crate: *dep"
            [IO.Directory]::Move("$tree\crates\other", "$tree\crates\dep")
            [IO.File]::SetLastWriteTimeUtc($exe, [IO.File]::GetLastWriteTimeUtc($fullLog).AddSeconds(1))
            Assert-Lines (Invoke-Tool 1 $rerunFull) @('impl-check-rerun: 1 problems, 0 of 0 rerun tests red', "${item}: rebuilt after the log: *")
            [IO.File]::Delete($exe)
            Assert-Lines (Invoke-Tool 1 $rerunFull) "${item}: no such program: *"
        }
        'rerun alloc'      = {
            $main = 'crates\areka\src\main.rs'
            Write-Specimen $main "$($specimen[$main])`n#[cfg(test)]`nmod alloc_talk_tests {`n    #[test]`n    fn talks() {`n        panic!()`n    }`n}`n"
            # 同じクレートの、違う実行ファイル。
            Write-Specimen 'crates\areka\tests\other.rs' "#[test]`nfn other() {}`n"
            $green = Read-Output 0 'cargo test --locked -- --skip alloc_talk_tests::'
            Assert ($green -cmatch 'unittests src\\main\.rs \((.+\.exe)\)') "no program of areka: $green"
            $exe = $Matches[1].Replace('/', '\')
            $red = Read-Output 101 "cd crates\areka && ..\..\$exe alloc_talk_tests::"
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('OK', $green); 'alloc_talk_tests' = @('FAIL', $red) })
            $item = '  alloc_talk_tests  alloc_talk_tests::talks'
            Assert-Lines (Invoke-Tool 2 $rerunFull) @('impl-check-rerun: 0 problems, 1 of 1 rerun tests red', '  2/2 red  alloc_talk_tests  alloc_talk_tests::talks')
            Assert-EditedLog 'unittests src\\main\.rs' 'unittests src\lib.rs' "${item}: *does not name its program"
            [IO.File]::Delete("$tree\$exe")
            Assert-Lines (Invoke-Tool 1 $rerunFull) "${item}: no such program: $exe"
        }
        'rerun abnormal'   = {
            Write-DepTest 'panic!()'
            Write-ArekaTest ($failAtExit -f 'super::answer() == 42')
            $red = Read-Output 101 'cargo test --locked --no-fail-fast'
            Assert ($red -cmatch '(?m)^test result: ok\. 2 passed') "the result was not green before the abnormal end: $red"
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', $red) })
            Assert-Lines (Invoke-Tool 1 $rerunFull) @(
                'impl-check-rerun: 1 problems, 1 of 1 rerun tests red', '  x64 workspace tests: ended abnormally*areka-*.exe', '  2/2 red  x64 workspace tests  tests::extra')
        }
        'rerun exit 0'     = {
            # 途中で終わったテストの行に、次の実行ファイルの見出しが続く。
            Write-DepTest 'panic!()'
            Write-ArekaTest 'std::process::exit(0)'
            $red = Read-Output 101 'cargo test --locked --no-fail-fast -- --test-threads=1'
            Assert ($red -cmatch '(?m)^test tests::extra \.\.\. +Running unittests ') "no heading in the middle of a line: $red"
            Write-FullLog ([ordered]@{ 'gui tests' = @('FAIL', $red) })
            Assert-Lines (Invoke-Tool 1 $rerunFull) @('  gui tests: ended abnormally*areka-*.exe', '  gui tests  tests::extra: *-DeskHeld*')
            Write-FullLog ([ordered]@{ 'gui tests' = @('OK', (Read-Output 0 'cargo test --locked -p areka -- --test-threads=1')) })
            Assert-Lines (Invoke-Tool 1 $rerunFull) '  gui tests: OK in the list, but the log has a red test program*areka-*.exe'
        }
        'rerun doc'        = {
            Write-Specimen $depLib "/// ```````n/// panic!();`n/// ```````n$($specimen[$depLib])`n"
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', (Read-Output 101 'cargo test --locked --no-fail-fast')) })
            Assert-Lines (Invoke-Tool 1 $rerunFull) @('impl-check-rerun: 1 problems, 0 of 0 rerun tests red', '  x64 workspace tests: 1 red doc tests*')
        }
        'rerun counts'     = {
            # テストの作業フォルダに置いたファイルで、走った回数を数える。全体テストの 1 回目は赤になる。
            $turns = @'

#[cfg(test)]
mod turns {
    #[test]
    fn every_second() {
        let n = std::fs::read_to_string("count.txt").map_or(0, |text| text.len());
        std::fs::write("count.txt", "x".repeat(n + 1)).unwrap();
        assert_eq!(n % 2, 1);
    }

    #[test]
    fn first_only() {
        let path = std::path::Path::new("../../target/first.txt");
        let first = !path.exists();
        std::fs::write(path, "").unwrap();
        assert!(!first);
    }

    #[test]
    fn always() {
        panic!("\ntest result: ok. 1 passed; 0 failed;");
    }
}
'@
            Write-Specimen $depLib "$($specimen[$depLib])$turns`n"
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', (Read-Output 101 'cargo test --locked --no-fail-fast')) })
            $lines = Invoke-Tool 2 @('-Log', 'target\full.log', '-Times', '5')
            Assert-Lines $lines @('impl-check-rerun: 0 problems, 2 of 3 rerun tests red', '  5/5 red  x64 workspace tests  turns::always'
                '  2/5 red  x64 workspace tests  turns::every_second', '  0/5 red  x64 workspace tests  turns::first_only')
            Assert ([IO.File]::ReadAllText("$tree\crates\dep\count.txt").Length -eq 6) 'the test did not run 5 more times in its own folder'
            Assert ((Measure-RunLog $lines) -eq 15) "not 15 logs: $($lines -join ' | ')"
        }
        'rerun green'      = {
            Write-DepTest 'assert!(std::path::Path::new("../../target/fixed.txt").exists());'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', (Read-Output 101 'cargo test --locked --no-fail-fast')) })
            [IO.File]::WriteAllText("$tree\target\fixed.txt", '')
            Assert-Lines (Invoke-Tool 0 $rerunFull) @('impl-check-rerun: 0 problems, 0 of 1 rerun tests red', '  0/2 red  x64 workspace tests  tests::extra')
        }
        'rerun exit code'  = {
            # 全体テストでは赤、回し直しでは、緑の結果を出した後に 3 で終わる。
            Write-DepTest "$($failAtExit -f 'std::path::Path::new("../../target/exit.txt").exists()') else { panic!() }"
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', (Read-Output 101 'cargo test --locked --no-fail-fast')) })
            [IO.File]::WriteAllText("$tree\target\exit.txt", '')
            $lines = Invoke-Tool 2 $rerunFull
            Assert-Lines $lines '  2/2 red  x64 workspace tests  tests::extra'
            Assert ([IO.File]::ReadAllText("$(Get-LogFolder $lines)\1-1.log") -cmatch '(?m)^test result: ok\. 1 passed') 'the result was not green before the exit code'
        }
        'rerun gui'        = {
            # 名前だけが gui_ で、窓は出さない。
            $ran = "$tree\target\ran.txt"
            Write-Specimen $depLib ($specimen[$depLib] -replace '\}\s*\z', @'

    #[test]
    #[ignore = "GUI: specimen without a window"]
    fn gui_extra() {
        std::fs::write("../../target/ran.txt", "").unwrap();
        panic!()
    }

    #[test]
    #[ignore = "slow"]
    fn slow() {
        panic!()
    }

    #[test]
    fn plain() {
        panic!()
    }
}
'@)
            $gui = Read-Output 101 'cargo test --locked --no-fail-fast -- --ignored gui_ --test-threads=1'
            $all = Read-Output 101 'cargo test --locked --no-fail-fast -- --include-ignored'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', $all); 'gui tests' = @('FAIL', $gui) })
            [IO.File]::Delete($ran)
            # 問題が在っても、回し直せる赤は走る。
            $want = '  2/2 red  x64 workspace tests  tests::plain', '  x64 workspace tests  tests::slow: no test ran *'
            $lines = Invoke-Tool 1 $rerunFull
            Assert-Lines $lines (@('impl-check-rerun: 3 problems, 1 of 1 rerun tests red'
                    '  gui tests  tests::gui_extra: *-DeskHeld*', '  x64 workspace tests  tests::gui_extra: *-DeskHeld*') + $want)
            Assert (-not [IO.File]::Exists($ran)) 'the gui_ test ran without -DeskHeld'
            # slow は 1 回目で打ち切る。
            Assert ((Measure-RunLog $lines) -eq 3) "not 3 logs: $($lines -join ' | ')"
            Assert-Lines (Invoke-Tool 1 ($rerunFull + '-DeskHeld')) (@('impl-check-rerun: 1 problems, 3 of 3 rerun tests red'
                    '  2/2 red  gui tests  tests::gui_extra', '  2/2 red  x64 workspace tests  tests::gui_extra') + $want)
            Assert ([IO.File]::Exists($ran)) 'the gui_ test did not run with -DeskHeld'
        }
        'rerun timeout'    = {
            # 全体テストでは赤、回し直しでは 3 分終わらない。
            Write-DepTest @'
if std::path::Path::new("../../target/hang.txt").exists() {
            std::thread::sleep(std::time::Duration::from_secs(180));
        }
        panic!();
'@
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('FAIL', (Read-Output 101 'cargo test --locked --no-fail-fast')) })
            [IO.File]::WriteAllText("$tree\target\hang.txt", '')
            $limited = $rerunFull + '-RunTimeoutSec' + '3'
            $want = '  2/2 red  x64 workspace tests  tests::extra  timed out 2'
            Assert-Lines (Invoke-Tool 2 $limited) $want
            Assert (-not (Get-TreeProcess)) 'the stopped test is still running'
            # 止めた後も記録を放さないプロセスが在るときの例外を、写した部品で起こす。
            [IO.File]::AppendAllText("$tree\tools\impl-check-common.ps1", @'

$realLogged = ${function:Invoke-Logged}
function Invoke-Logged {
    if ((& $realLogged @args).TimedOut) { throw 'a stopped process still holds the log' }
}
'@)
            Assert-Lines (Invoke-Tool 2 $limited) $want
        }
        'rerun arguments'  = {
            $green = Read-Output 0 'cargo test --locked -p dep'
            Write-FullLog ([ordered]@{ 'x64 workspace tests' = @('OK', $green) })
            # 名前の頭が target と同じ、隣のフォルダに置く。
            $null = [IO.Directory]::CreateDirectory("$tree\target-other")
            [IO.File]::Copy($fullLog, "$tree\target-other\full.log")
            Assert-Lines (Invoke-Tool 1 @('-Log', "$tree\target-other\full.log", '-Times', '2')) 'impl-check-rerun: failed: the log is not under target of this worktree: *'
            Assert-Lines (Invoke-Tool 1 @('-Log', 'target\none.log', '-Times', '2')) 'impl-check-rerun: failed: no such log: *'
            Assert-Lines (Invoke-Tool 1 @('-Times', '2')) 'impl-check-rerun: failed: no -Log'
            Assert-Lines (Invoke-Tool 1 @('-Log', 'target\full.log')) 'impl-check-rerun: failed: no -Times'
            Assert-Lines (Invoke-Tool 1 @('-Log', 'target\full.log', '-Times', '0')) 'impl-check-rerun: failed: -Times takes *'
            Assert-Lines (Invoke-Tool 1 @('-Log', 'target\full.log', '-Times', '1001')) 'impl-check-rerun: failed: -Times takes *'
            Assert-Lines (Invoke-Tool 1 ($rerunFull + '-RunTimeoutSec' + '0')) 'impl-check-rerun: failed: -RunTimeoutSec takes *'
            Assert-Lines (Invoke-Tool 1 ($rerunFull + '--' + 'x')) 'impl-check-rerun: failed: no arguments *'
            Assert-Lines (Invoke-Tool 0 @('-Log', $fullLog, '-Times', '2')) 'impl-check-rerun: 0 red tests in the log'
        }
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

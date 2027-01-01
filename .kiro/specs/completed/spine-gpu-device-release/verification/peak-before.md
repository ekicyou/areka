# クレートごとの最大のスレッドの数とメモリ（直しの前）

測った日: 2027-01-01。コミット: `e6816dd7d`。debug ビルド。窓は出していない。4 回とも、別々の時に 1 つずつ走らせた。

## 結果

| 走り | 最大のスレッドの数 | 最大のプライベートメモリ | 走りの時間 | テストの結果 |
|---|---|---|---|---|
| `areka`（3 組を外す） | **474**（170.3 秒） | **2,873.6 MB**（237.3 秒） | 337.3 秒 | 成功 2,580・失敗 1・無視 21 |
| `areka-session` の組 1（`ghost_`） | **402**（152.2 秒） | **3,563.2 MB**（163.5 秒） | 332.6 秒 | 成功 579・失敗 0・無視 2 |
| `areka-session` の組 2（`ghost_` 以外） | **694**（169.0 秒） | **4,596.2 MB**（169.0 秒） | 183.9 秒 | 成功 838・失敗 0・無視 3 |
| `areka-session` の通し（参考） | **1,016**（729.7 秒） | **7,512.0 MB**（729.7 秒） | 745.3 秒 | 成功 1,417・失敗 0・無視 5 |

- かっこの中は、走りの始めから最大を採った時までの秒である。
- 値は、1 つのプロセスの最大である。複数のプロセスの合計ではない。
- 最大を出した実行ファイルは、`areka` が `areka-877481b18d574691.exe`（`src\main.rs` の単体テスト）、`areka-session` が 3 回とも `areka_session-44978f2c7c1621aa.exe`（`src\lib.rs` の単体テスト）である。末尾の 16 桁は、ビルドし直すと変わることがある。
- OS が持つメモリの最大（`PeakPagedMemorySize64`）は、表の順に 2,886.6・3,595.4・4,603.9・7,590.3 MB である。0.5 秒ごとの値との差は 1.1% 以下なので、メモリの山は採り逃していない。
- 走りの時間は、`cargo` を起こしてから終わるまでである。テストの実行ファイルが初めて見えるまでの 7.1〜15.4 秒を含む。ビルドは先に済ませた。

## 条件

| 項目 | 値 |
|---|---|
| CPU | Intel Core Ultra 9 185H（16 コア・22 スレッド） |
| メモリ | 32,898,044 KB（約 31.4 GB） |
| GPU | Intel Arc Graphics（ドライバー 32.0.101.8860） |
| OS | Windows 11 Pro（ビルド 26300） |
| 並走の数 | `--test-threads=4` |
| `areka` で外した組 | `alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`（25 本） |
| 採る間隔 | 0.5 秒。最も空いた所は 0.60 秒 |

並走の数を 4 にしたのは、この機械の利用者の環境変数に `RUST_TEST_THREADS=4` が在るからである。引数を付けない `cargo test` は、この機械では 4 本で走る。スクリプトは 4 を引数で渡すので、環境変数が変わっても同じ条件になる。

## `areka-session` の分け方

通しの走りは 745.3 秒かかり、上限の 10 分を超えた。そこで、名前に `ghost_` を含むテストと、残りの 2 組に分けて測り直した。同じ語を、組 1 では絞り込みに、組 2 では `--skip` に使う。2 組を合わせた本数は通しと同じ 1,422 本で、重なりも漏れも無い。

前と後を比べる値は 2 組の値である。通しの値は参考に残す。1 つのプロセスで続けて走るほど装置が積み上がるので、通しの値は 2 組のどちらよりも大きい。

## 走りの間のほかのビルド

この機械では、ほかの作業場のビルドとテストが続いていた。4 回とも 15 分待ったが途切れなかったので、そのまま走らせた。

| 走り | 始めた時刻 | 始めの空きメモリ／空きコミット | 走りの間に見えたほかの主な `cargo` |
|---|---|---|---|
| `areka-session` の通し | 13:29:28 | 13,280／8,318 MB | ワークスペース全体のテスト、`areka-emo-text` と `areka-session` のテスト、`areka-input` のテスト、別のリポジトリと見られる短い `cargo test --locked` が多数 |
| `areka` | 13:57:44 | 11,571／5,188 MB | `cargo check --workspace --all-targets`、`areka-emo-text`・`areka-runtime`・`areka`・`areka-session`・`log-capture-kit` のテスト |
| 組 1 | 14:18:46 | 12,288／7,563 MB | 上と同じ 5 クレートのテスト、`areka` のテスト、短い `cargo test --locked` が多数 |
| 組 2 | 14:39:31 | 13,500／8,235 MB | `areka` の `clippy` と `check`、`areka-emo-text`・`areka-runtime`・`areka-session`・`log-capture-kit` のテスト |

スクリプトが採るのは、この作業場の実行ファイルだけである。ほかの作業場のプロセスの値は混ざらない。ただし、負荷でテストの進み方が変わるので、時間と、同時に生きる装置の数は揺れうる。同じ条件のくり返しは測っていないので、揺れの幅は分からない。直しの後の値との差が小さいときは、揺れを疑う。

## 失敗した 1 本

`areka` の `body_switch_tests::ghost_session_shell_tooltips_routes_tests::the_shiori_setproperty_request_sets_the_tooltips_like_the_script_tag` が失敗した。`target\x86_64-pc-windows-msvc\debug\areka-shiori-host.exe` が、この作業場にまだ無いためである。メモリや負荷の問題ではない。失敗の文が示すとおり、次のコマンドで建てられる。

```
cargo build -p areka-shiori-host --target x86_64-pc-windows-msvc
```

このテストは、補助の実行ファイルを写す所で止まった。直しの後の測りの前に建てると、このテストは止まらずに先へ進む。その違いを記録に書く。

## 直しの後に測る手順

作業場の根で、次の 3 つを 1 つずつ走らせる。スクリプトはビルドを先に済ませ、ほかの `cargo` と `rustc` が無くなるのを最長 15 分待ってから測る。結果は `target\spine-gpu-device-release\peak-<Label>-<Crate>.summary.txt` に出る。

```
pwsh -NoProfile -Command "& ./target/spine-gpu-device-release/peak.ps1 -Crate areka -Label after"
pwsh -NoProfile -Command "& ./target/spine-gpu-device-release/peak.ps1 -Crate areka-session -Label after-ghost -TestArgs 'ghost_'"
pwsh -NoProfile -Command "& ./target/spine-gpu-device-release/peak.ps1 -Crate areka-session -Label after-rest -TestArgs '--skip','ghost_'"
```

通しの値も比べるなら、`-Crate areka-session -Label after` で走らせる。

## スクリプト（`target/spine-gpu-device-release/peak.ps1`）

```powershell
# usage: pwsh -NoProfile -File target/spine-gpu-device-release/peak.ps1 -Crate areka-session -Label before [-MaxWaitMin 15] [-TestArgs 'filter']
param(
    [Parameter(Mandatory)][string]$Crate,
    [Parameter(Mandatory)][string]$Label,
    [int]$Threads = 4,
    [int]$MaxWaitMin = 15,
    [string[]]$TestArgs = @()
)
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path "$PSScriptRoot/../..").Path
Set-Location $root
$out = "$PSScriptRoot/peak-$Label-$Crate"

# Build first, outside the measured time. cargo prints "Executable ... (target\debug\...\x.exe)".
$build = cargo test -p $Crate --no-run 2>&1 | ForEach-Object { "$_" }
if ($LASTEXITCODE -ne 0) { $build | Select-Object -Last 30; throw 'build failed' }
$exes = @($build | ForEach-Object { if ($_ -match '^\s*Executable .*\((target\\debug\\.+\.exe)\)') { Join-Path $root $Matches[1] } })
if (-not $exes) { throw 'no test executables found' }
# "--no-run" leaves the library for the doc tests unbuilt; listing builds the rest without running a test.
$null = cargo test -p $Crate -- --list 2>&1
if ($LASTEXITCODE -ne 0) { throw 'list failed' }
$names = @($exes | ForEach-Object { [IO.Path]::GetFileNameWithoutExtension($_) })

function Get-Builders { @(Get-Process cargo, rustc -ErrorAction Ignore) }
function Get-CommandLine($procId) {
    $c = Get-CimInstance Win32_Process -Filter "ProcessId=$procId" -ErrorAction Ignore
    if ($c) { $s = "$($c.CommandLine)"; $s.Substring(0, [Math]::Min(160, $s.Length)) } else { '(ended)' }
}

$waitStart = Get-Date
while ((Get-Builders).Count -and ((Get-Date) - $waitStart).TotalMinutes -lt $MaxWaitMin) { Start-Sleep 5 }
$waited = [int]((Get-Date) - $waitStart).TotalSeconds
$atStart = @(Get-Builders | ForEach-Object { "$($_.ProcessName) $($_.Id) $(Get-CommandLine $_.Id)" })

$skip = if ($Crate -eq 'areka') { 'alloc_talk_tests', 'alloc_talk_shiori_tests', 'alloc_talk_ways_tests' | ForEach-Object { '--skip'; "${_}::" } }
$cargoArgs = @('test', '-p', $Crate, '--no-fail-fast', '--') + $TestArgs + @($skip | Where-Object { $_ }) + @("--test-threads=$Threads")
$os = Get-CimInstance Win32_OperatingSystem
$start = Get-Date
$run = Start-Process cargo $cargoArgs -NoNewWindow -PassThru -RedirectStandardOutput "$out.out.log" -RedirectStandardError "$out.err.log"
$null = $run.Handle

# Watching the other builds is slow (WMI), so it runs beside the sampling loop.
$others = [Collections.Concurrent.ConcurrentDictionary[int, string]]::new()
$watch = Start-ThreadJob -ArgumentList $run.Id, $start, $others -ScriptBlock {
    param($own, $start, $others)
    while ($true) {
        $sec = [int]((Get-Date) - $start).TotalSeconds
        foreach ($b in Get-CimInstance Win32_Process -Filter "Name='cargo.exe' OR Name='rustc.exe'") {
            if ($b.ProcessId -eq $own -or $b.ParentProcessId -eq $own -or $others.ContainsKey([int]$b.ProcessId)) { continue }
            $s = "$($b.CommandLine)"
            $others[[int]$b.ProcessId] = "$sec s $($b.Name) $($b.ProcessId) $($s.Substring(0, [Math]::Min(160, $s.Length)))"
        }
        Start-Sleep 2
    }
}

$peak = @{}      # "pid exe" -> per-process maxima
$csv = [Collections.Generic.List[string]]::new()
$csv.Add('sec,exe,pid,threads,private_mb')
$samples = 0; $maxGap = 0.0; $last = $start
do {
    $tick = Get-Date
    $maxGap = [Math]::Max($maxGap, ($tick - $last).TotalSeconds); $last = $tick
    $sec = [Math]::Round(($tick - $start).TotalSeconds, 1)
    foreach ($p in Get-Process -Name $names -ErrorAction Ignore) {
        try {
            if ($exes -notcontains $p.Path) { continue }
            $t = $p.Threads.Count; $m = $p.PrivateMemorySize64; $pk = $p.PeakPagedMemorySize64
        } catch { continue } # the process ended between listing and reading
        if (-not $t) { continue }
        $csv.Add("$sec,$($p.ProcessName),$($p.Id),$t,$([Math]::Round($m / 1MB, 1))")
        $k = "$($p.Id) $($p.ProcessName)"
        if (-not $peak[$k]) { $peak[$k] = [pscustomobject]@{ Exe = $p.ProcessName; Pid = $p.Id; Threads = 0; ThreadsAt = 0; PrivateMB = 0.0; PrivateAt = 0; OsPeakMB = 0.0 } }
        $r = $peak[$k]
        if ($t -gt $r.Threads) { $r.Threads = $t; $r.ThreadsAt = $sec }
        if ($m / 1MB -gt $r.PrivateMB) { $r.PrivateMB = [Math]::Round($m / 1MB, 1); $r.PrivateAt = $sec }
        $r.OsPeakMB = [Math]::Round([Math]::Max($r.OsPeakMB, $pk / 1MB), 1)
    }
    $samples++
    $rest = 500 - ((Get-Date) - $tick).TotalMilliseconds
    if ($rest -gt 0) { Start-Sleep -Milliseconds $rest }
} until ($run.HasExited)
$run.WaitForExit()
$watch | Stop-Job -PassThru | Remove-Job -Force
$wall = [Math]::Round(($run.ExitTime - $start).TotalSeconds, 1)
$csv | Set-Content "$out.csv"

$log = Get-Content "$out.out.log"
$sum = @{ passed = 0; failed = 0; ignored = 0; 'filtered out' = 0 }
foreach ($l in $log -match '^test result:') { foreach ($k in @($sum.Keys)) { if ($l -match "(\d+) $k") { $sum[$k] += [int]$Matches[1] } } }

& {
    "command: cargo $($cargoArgs -join ' ')"
    "commit: $(git rev-parse --short HEAD)  start: $($start.ToString('yyyy-MM-dd HH:mm:ss'))"
    "free RAM / free commit at start (MB): $([int]($os.FreePhysicalMemory / 1KB)) / $([int]($os.FreeVirtualMemory / 1KB))"
    "wall: $wall s  exit: $($run.ExitCode)  samples: $samples  longest gap: $([Math]::Round($maxGap, 2)) s  first test exe seen: $(if ($csv.Count -gt 1) { $csv[1].Split(',')[0] }) s"
    "tests: passed $($sum.passed), failed $($sum.failed), ignored $($sum.ignored), filtered out $($sum['filtered out'])"
    $peak.Values | Sort-Object Threads -Descending | Select-Object -First 1 | ForEach-Object { "MAX THREADS: $($_.Threads) $($_.Exe) at $($_.ThreadsAt) s" }
    $peak.Values | Sort-Object PrivateMB -Descending | Select-Object -First 1 | ForEach-Object { "MAX PRIVATE: $($_.PrivateMB) MB $($_.Exe) at $($_.PrivateAt) s" }
    ($peak.Values | Sort-Object PrivateMB -Descending | Format-Table -AutoSize | Out-String -Width 200).Trim()
    "failed tests:"; $log -match '^test .* \.\.\. FAILED'
    "waited for other builds: $waited s; running at start: $($atStart.Count)"; $atStart
    "other cargo/rustc seen during the run: $($others.Count) processes"; $others.Values | Where-Object { $_ -notmatch ' rustc.exe ' }
} | Tee-Object "$out.summary.txt"
```

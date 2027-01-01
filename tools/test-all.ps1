<#
.SYNOPSIS
  ワークスペースのフルテストを 1 本で回す（kiro-complete の Format／Test／License／移動後ゲートを兼ねる 1 回の正本）。

.DESCRIPTION
  テストの組（この順に直列）:
  1. sample fetch: URL の行の検体の取り寄せ（tools/sample-fetch.ps1 を別のプロセスで・テストの組で検体とモデルを取り寄せて通信するのはこの段と次の段だけ）。
     失敗したら x64 と i686 のテストの段を skipped (sample fetch failed) として回さない（ほかの段は回す）
  2. puppet model fetch: パペットのモデルの取り寄せ（tools/puppet-model-fetch.ps1 を別のプロセスで・CI と同じコマンド）。
     失敗したら sample fetch の失敗と同じ段を回さない（skipped の理由は puppet model fetch failed）
  3. i686 ターゲットの導入（入っていれば何もしない）
  4. i686 の成果物（helper・偽 DLL 4 つ）のビルド＝x64 の areka-shiori-client e2e が spawn／load する
  5. 今の機械の arch の helper を明示のターゲット（x86_64-pc-windows-msvc か aarch64-pc-windows-msvc）で建てる＝x64 の試験の実際の helper はこの出力を直に指し、最後の段がこれを target\debug へ写す
  6. 今の機械の arch の偽 DLL（areka-shiori-testdll）のビルド＝x64 の試験が従来の口だけの DLL を load する（cargo test は cdylib だけのクレートを建てない）
  7. -Format のときだけ cargo fmt --all で整形する
  8. build x64 tests: x64 のワークスペース全テストを建てるだけ（cargo test --no-run・-j 4＝ページング不足 os error 1455 の回避）。建て終わるまで検査の組を起こさない
  9. 検査の組（下の一覧）を、この台本の -ChecksOnly の別のプロセスで裏に起こす
  10. x64 のワークスペース全テスト（--no-fail-fast・-j 4）。トークの確保のテスト（alloc_talk_*）は 1 プロセスに 1 本ずつしか走らないので、組ごとに別のプロセスで並べて回し、ここで終わりを待つ。
     続けて gui tests: 窓を出し、入力を奪いうるテスト（名前が gui_ で始まり #[ignore] が付く）を、1 本ずつ回す
  11. 機能 toml を有効にした dola のテスト（cargo test -p dola --features toml・検体を使わないので取り寄せが赤でも回す）
  12. dola non-windows check: Windows でない target（x86_64-unknown-linux-gnu）の導入と、機能 toml を有効にした dola のコンパイル検査（cargo check・時刻の土台が Windows でない所で通ることを示す）
  13. i686 でしか走らないテスト（host-32 系）
  14. wait for checks: 検査の組の終わりを待ち、その記録（target/test-all/checks.log）をここへ写して、段ごとの合否を一覧へ混ぜる
  15. 最後の段: 明示のターゲットで建てた helper を target\debug\areka-shiori-host.<arch>.exe へ写す（tools/sync-helpers.ps1・x86 と今の機械の arch は必ず・cargo の出力の接尾辞なしの名前には触れない）
  検査の組（テストの実行と並べて、この順に直列。優先度を下げ、cargo は 4 並列まで）:
  - cargo fmt --check
  - bindings drift check: 束縛の生成物の食い違いの確かめ（cargo run -p tool-bindings -- --check・生成物が今の指示書どおりか）
  - bindings api guard: 束縛の公開の宣言の見張り（tools/bindings-api-guard.ps1 を別のプロセスで・ネットを使わない）
  - crates.io 公開前の確認（tools/crates-io.ps1 の包むだけの形・ネットを使わない）
  - 道具の文字コードの判定（tools/encoding-check.ps1 を別のプロセスで・ネットを使わない・規則 F でこの台本の Step が見つからない命令の段を赤に記録することも見る）
  - リリースノートの道具の自分の検査（tools/release-notes.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - 俯瞰の HTML の道具の自分の検査（.claude/skills/kiro-next/overview/roadmap-overview.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - helper を写す道具の自分の検査（tools/sync-helpers.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - sample fetch check: 取り寄せの段の自分の検査（tools/sample-fetch.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - nicxlive vendor check: 同梱した nicxlive と Boost の照合（tools/nicxlive-vendor.ps1 -Check を別のプロセスで・ネットを使わない）
  - nicxlive vendor selftest: その照合の道具の自分の検査（tools/nicxlive-vendor.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - puppet model fetch check: モデルの取り寄せの道具の自分の検査（tools/puppet-model-fetch.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - package check: 梱包の道具の自分の検査（tools/package.ps1 -SelfTest を別のプロセスで・コミット済みの検体を読むだけ・ネットを使わない）
  - store submit check: ストアへ提出する道具の自分の検査（tools/store-submit.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - winget pr check: winget へ PR を出す道具の自分の検査（tools/winget-pr.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - exe install check: exe を机へ置く道具の自分の検査（tools/exe-install.selftest.ps1 を別のプロセスで・偽の置き場で回す）
  - load flake check: 揺れるテストの道具の自分の検査（tools/load-flake.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - mouse input check: マウス入力の道具の自分の検査（tools/mouse-input.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - real run parts check: 帯と走りを包む道具の自分の検査（tools/real-run.selftest.ps1 を別のプロセスで・ネットを使わない・画面と入力と机に触らない）
  - app icon check: アプリアイコンの道具の自分の検査（tools/app-icon.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - cursor art check: カーソルの絵の道具の自分の検査（tools/cursor-art.ps1 -SelfTest を別のプロセスで・ネットを使わない）
  - impl check break: 壊して戻す道具の自分の検査（tools/impl-check.selftest.ps1 break を別のプロセスで・ネットを使わない）
  - impl check warnings: 新しい警告だけを数える道具の自分の検査（tools/impl-check.selftest.ps1 warnings を別のプロセスで・ネットを使わない）
  - impl check rerun: 赤のテストを回し直す道具の自分の検査（tools/impl-check.selftest.ps1 rerun を別のプロセスで・ネットを使わない）
  - perf loop selftest: 性能改善ループの道具の自分の検査（tools/perf/perf-loop.ps1 selftest を別のプロセスで）
  - -License のときだけ cargo deny check と cargo about generate（clarify の照合に失敗した警告が出たら赤にし、THIRD-PARTY-NOTICES.md は書き換えない）
  i686 のテストは検査の組へ移さない（x64 のテストが起こしている最中の helper の exe を建て直しうる）。
  段が赤でも止めずに最後まで回し、段ごとの合否を一覧にして、1 つでも赤なら終了コード 1 で終わる。
  一覧には検査したコミットと、始めた時点の未コミットの変更の件数も出す（「直近の緑」で再実行を省けるかの証拠）。

.EXAMPLE
  pwsh -NoProfile -File tools/test-all.ps1
  pwsh -NoProfile -File tools/test-all.ps1 -Format -License   # kiro-complete（アーカイブ後の 1 回）
  pwsh -NoProfile -File tools/test-all.ps1 -ChecksOnly -License   # 検査の組だけ
#>
param([switch]$Format, [switch]$License, [switch]$ChecksOnly)

Set-Location (Split-Path $PSScriptRoot -Parent)

# Git Bash から呼ばれると GNU coreutils の link.exe が MSVC の link.exe を遮蔽し i686 のリンクが落ちる。
# link.exe を持つが cl.exe を持たないフォルダ（＝MSVC 以外の link.exe）を、このプロセスの PATH から外す（共通の下回り）。
. (Join-Path $PSScriptRoot 'tool-common.ps1')
$env:PATH = Get-MsvcLinkPath $env:PATH

$i686 = 'i686-pc-windows-msvc'
$hostTarget = if ([Runtime.InteropServices.RuntimeInformation]::OSArchitecture -eq 'Arm64') { 'aarch64-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
$results = [ordered]@{}
$head = git rev-parse --short HEAD
$dirty = @(git status --porcelain).Count

function Step([string]$Name, [scriptblock]$Command) {
    Write-Host "`n==> $Name" -ForegroundColor Cyan
    $sw = [Diagnostics.Stopwatch]::StartNew()
    # 見つからない命令は $LASTEXITCODE を書かないので、前の段の値を持ち越さない（0 だと緑・$null だと SKIP になる）
    $global:LASTEXITCODE = -1
    & $Command
    $results[$Name] = [pscustomobject]@{ Code = $LASTEXITCODE; Seconds = [int]$sw.Elapsed.TotalSeconds }
}

# cargo test を回す段だけ: 取り寄せの段のどちらかが赤なら回さず skipped として載せる（Code = $null）
function TestStep([string]$Name, [scriptblock]$Command) {
    if ($fetchFailed) {
        Write-Host "`n==> $Name skipped ($fetchFailed failed)" -ForegroundColor Yellow
        $results[$Name] = [pscustomobject]@{ Code = $null; Seconds = 0 }
        return
    }
    Step $Name $Command
}

$checksLog = 'target/test-all/checks.log'
$checksJson = 'target/test-all/checks.json'

# 確保を数える区間の錠で直列になるテスト。外す側と回す側の両方をこの一覧から作る（片方だけに在ると黙って走らなくなる）
$allocTalk = 'alloc_talk_tests', 'alloc_talk_shiori_tests', 'alloc_talk_ways_tests'

# 記録は UTF-8 のバイトのまま写す（文字列で読んで書くと端末の文字コードで化ける）
function Copy-Log([string]$Log) {
    $out = [Console]::OpenStandardOutput()
    foreach ($f in $Log, "$Log.err") { $out.Write([IO.File]::ReadAllBytes((Join-Path $PWD $f))) }
    $out.Flush()
}

if ($ChecksOnly) {
    # 隣で走るテストの時間の待ちを揺らさない（子のプロセスも同じ優先度を継ぐ）
    (Get-Process -Id $PID).PriorityClass = 'BelowNormal'
    $env:CARGO_BUILD_JOBS = '4'
    Step 'fmt --check' { cargo fmt --all -- --check }
    Step 'bindings drift check' { cargo run -p tool-bindings -- --check }
    Step 'bindings api guard' { pwsh -NoProfile -File tools/bindings-api-guard.ps1 }
    Step 'crates.io pre-publish check (package only)' { pwsh -NoProfile -File tools/crates-io.ps1 }
    Step 'encoding check' { pwsh -NoProfile -File tools/encoding-check.ps1 }
    Step 'release notes check' { pwsh -NoProfile -File tools/release-notes.ps1 -SelfTest }
    Step 'roadmap overview check' { pwsh -NoProfile -File .claude/skills/kiro-next/overview/roadmap-overview.ps1 -SelfTest }
    Step 'helper sync check' { pwsh -NoProfile -File tools/sync-helpers.ps1 -SelfTest }
    Step 'sample fetch check' { pwsh -NoProfile -File tools/sample-fetch.ps1 -SelfTest }
    Step 'nicxlive vendor check' { pwsh -NoProfile -File tools/nicxlive-vendor.ps1 -Check }
    Step 'nicxlive vendor selftest' { pwsh -NoProfile -File tools/nicxlive-vendor.ps1 -SelfTest }
    Step 'puppet model fetch check' { pwsh -NoProfile -File tools/puppet-model-fetch.ps1 -SelfTest }
    Step 'package check' { pwsh -NoProfile -File tools/package.ps1 -SelfTest }
    Step 'store submit check' { pwsh -NoProfile -File tools/store-submit.ps1 -SelfTest }
    Step 'winget pr check' { pwsh -NoProfile -File tools/winget-pr.ps1 -SelfTest }
    Step 'exe install check' { pwsh -NoProfile -File tools/exe-install.selftest.ps1 }
    Step 'load flake check' { pwsh -NoProfile -File tools/load-flake.ps1 -SelfTest }
    Step 'mouse input check' { pwsh -NoProfile -File tools/mouse-input.ps1 -SelfTest }
    Step 'real run parts check' { pwsh -NoProfile -File tools/real-run.selftest.ps1 }
    Step 'app icon check' { pwsh -NoProfile -File tools/app-icon.ps1 -SelfTest }
    Step 'cursor art check' { pwsh -NoProfile -File tools/cursor-art.ps1 -SelfTest }
    Step 'impl check break' { pwsh -NoProfile -File tools/impl-check.selftest.ps1 break }
    Step 'impl check warnings' { pwsh -NoProfile -File tools/impl-check.selftest.ps1 warnings }
    Step 'impl check rerun' { pwsh -NoProfile -File tools/impl-check.selftest.ps1 rerun }
    Step 'perf loop selftest' { pwsh -NoProfile -File tools/perf/perf-loop.ps1 selftest }
    if ($License) {
        Step 'cargo deny check' { cargo deny check }
        # cargo about は CRLF で書く。版管理の写しは LF で、areka.exe に埋め込むので、LF に直してから、違うときだけ置く
        Step 'cargo about generate' {
            $null = New-Item -ItemType Directory -Force target/test-all
            $log = cargo about generate --workspace about.hbs -o target/test-all/notices.md 2>&1
            $log | ForEach-Object { Write-Host "$_" }
            # clarify の SHA-256 が合わなくても cargo about は終了コード 0 で、そのファイルの表示が黙って消える
            if ($log -match 'failed to validate') { $global:LASTEXITCODE = 1 }
            if ($LASTEXITCODE -eq 0) {
                $new = [IO.File]::ReadAllText("$PWD/target/test-all/notices.md").Replace("`r`n", "`n")
                if ($new -cne [IO.File]::ReadAllText("$PWD/THIRD-PARTY-NOTICES.md")) {
                    [IO.File]::WriteAllText("$PWD/THIRD-PARTY-NOTICES.md", $new)
                }
            }
        }
    }
    $null = New-Item -ItemType Directory -Force (Split-Path $checksJson)
    $results | ConvertTo-Json | Set-Content -LiteralPath $checksJson -Encoding utf8
}
else {
    Step 'sample fetch' { pwsh -NoProfile -File tools/sample-fetch.ps1 }
    Step 'puppet model fetch' { pwsh -NoProfile -File tools/puppet-model-fetch.ps1 }
    # 赤になった取り寄せの段の名前（空なら両方緑）
    $fetchFailed = @('sample fetch', 'puppet model fetch' | Where-Object { $results[$_].Code -ne 0 }) -join ', '
    Step 'add i686 target' { rustup target add $i686 }
    Step 'build i686 artifacts' { cargo build -p areka-shiori-host -p areka-shiori-testdll -p areka-shiori-testdll-loadu -p areka-shiori-testdll-v4 -p areka-shiori-makoto-testdll --target $i686 }
    Step 'build host-arch helper' { cargo build -p areka-shiori-host --target $hostTarget }
    Step 'build x64 test dll' { cargo build -p areka-shiori-testdll }
    if ($Format) { Step 'cargo fmt (format)' { cargo fmt --all } }
    TestStep 'build x64 tests' { cargo test --workspace --no-run -j 4 }

    $null = New-Item -ItemType Directory -Force (Split-Path $checksLog)
    Remove-Item -LiteralPath $checksJson -ErrorAction Ignore
    $checksArgs = @('-NoProfile', '-File', 'tools/test-all.ps1', '-ChecksOnly') + @(if ($License) { '-License' })
    $checks = Start-Process ([Environment]::ProcessPath) $checksArgs -NoNewWindow -PassThru -RedirectStandardOutput $checksLog -RedirectStandardError "$checksLog.err"

    $talkRuns = [ordered]@{}
    if (-not $fetchFailed) {
        # 建て終わった exe を直に起こす。cargo test を -p や --bin で絞ると、依存の機能の組が変わって建て直しになる
        $arekaTests = cargo test --workspace --no-run -j 4 --message-format=json 2>$null |
            Where-Object { $_ -like '*"name":"areka"*' } | ConvertFrom-Json |
            Where-Object { $_.executable -and $_.profile.test -and $_.target.kind -contains 'bin' } |
            Select-Object -First 1 -ExpandProperty executable
    }
    if ($arekaTests) {
        foreach ($name in $allocTalk) {
            $log = "target/test-all/$name.log"
            $p = Start-Process $arekaTests "${name}::" -WorkingDirectory crates/areka -NoNewWindow -PassThru -RedirectStandardOutput $log -RedirectStandardError "$log.err"
            $null = $p.Handle # 先に取らないと、終わった後の ExitCode が読めない
            $talkRuns[$name] = $p
        }
    }
    $skipTalk = $allocTalk | ForEach-Object { '--skip'; "${_}::" }
    TestStep 'x64 workspace tests' { cargo test --workspace --no-fail-fast -j 4 -- @skipTalk }
    foreach ($name in $allocTalk) {
        $p = $talkRuns[$name]
        # exe が無い（ビルドの赤）ときは Step の初めの -1 のまま赤になる
        TestStep $name {
            if ($p) {
                $p.WaitForExit()
                Copy-Log "target/test-all/$name.log"
                $global:LASTEXITCODE = $p.ExitCode
                # 名前が当たらないと libtest は 1 本も走らせずに 0 で終わる
                if ($p.ExitCode -eq 0 -and -not (Select-String -LiteralPath "target/test-all/$name.log" -Pattern '^running [1-9]\d* tests?' -Quiet)) {
                    Write-Host "no tests ran: $name"
                    $global:LASTEXITCODE = 1
                }
            }
        }
        if ($p) { $results[$name].Seconds = [int]($p.ExitTime - $p.StartTime).TotalSeconds }
    }
    TestStep 'gui tests' { cargo test --workspace --no-fail-fast -j 4 -- --ignored gui_ --test-threads=1 }
    Step 'dola toml feature tests' { cargo test -p dola --features toml --no-fail-fast -j 4 }
    Step 'dola non-windows check' {
        rustup target add x86_64-unknown-linux-gnu
        if ($LASTEXITCODE -eq 0) { cargo check -p dola --features toml --target x86_64-unknown-linux-gnu -j 4 }
    }
    TestStep 'i686 tests (host-32)' { cargo test -p areka-shiori-host -p areka-shiori-host-ipc --target $i686 --no-fail-fast }
    Step 'wait for checks' {
        $checks.WaitForExit()
        Copy-Log $checksLog
        # 段の赤は一覧へ混ぜて数える。この段が赤なのは、検査の組が記録を残さず終わったとき
        $global:LASTEXITCODE = if (Test-Path -LiteralPath $checksJson) { 0 } else { 1 }
    }
    if (Test-Path -LiteralPath $checksJson) {
        $r = Get-Content -LiteralPath $checksJson -Raw -Encoding utf8 | ConvertFrom-Json -AsHashtable
        foreach ($name in $r.Keys) { $results[$name] = $r[$name] }
    }
    Step 'helpers beside areka.exe' { pwsh -NoProfile -File tools/sync-helpers.ps1 }
}

# 検査の組の記録は全体の記録の途中へ写るので、終わりの文を全体の合否と取り違えない形にする
$scope = if ($ChecksOnly) { 'checks' } else { 'steps' }
Write-Host "`n==== $(if ($ChecksOnly) { 'check ' })results (commit $head, uncommitted changes at start: $dirty) ====" -ForegroundColor Cyan
$failed = 0
foreach ($name in $results.Keys) {
    $r = $results[$name]
    if ($null -eq $r.Code) { Write-Host "SKIP  $name (skipped ($fetchFailed failed))" -ForegroundColor Yellow; continue }
    $ok = $r.Code -eq 0
    if (-not $ok) { $failed++ }
    Write-Host ('{0}  {1} ({2} s, exit code {3})' -f ($(if ($ok) { 'OK  ' } else { 'FAIL' }), $name, $r.Seconds, $r.Code)) -ForegroundColor $(if ($ok) { 'Green' } else { 'Red' })
}
if ($License) { git diff --quiet -- THIRD-PARTY-NOTICES.md 2>$null }
if ($License -and $LASTEXITCODE) {
    Write-Host "`nTHIRD-PARTY-NOTICES.md has changes (dependencies changed; include it in the commit)" -ForegroundColor Yellow
}
if ($failed) { Write-Host "`nred: $failed $scope" -ForegroundColor Red; exit 1 }
Write-Host "`nall $scope green" -ForegroundColor Green
exit 0

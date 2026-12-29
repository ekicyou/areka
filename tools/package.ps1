<#
.SYNOPSIS
  配布物の zip（areka-{版}-{arch}.zip）と SHA256 の検証ファイル（areka-{版}-{arch}.zip.sha256）を
  今のソースから target/package/ に組み、中身を判定する（-Check で展開して起動も確かめる。-Msix で MSIX の一式も作る）。

.DESCRIPTION
  作る物と置き場:
    target/package/areka-{版}-{arch}.zip         配布物（{版} は Cargo.toml の [workspace.package] version）
    target/package/areka-{版}-{arch}.zip.sha256  「SHA256（16 進 64 字）・空白 2 つ・zip のファイル名」の 1 行
                                                  （sha256sum -c でそのまま検証できる形）
    {arch} は CPU 種別で x64 と arm64（-Arch で選ぶ・既定は x64）。補助 exe は x86・x64・arm64 の 3 つ
    （areka-shiori-host.{x86,x64,arm64}.exe）をどちらの zip にも入れる。pasta.dll はどちらの zip でも
    32 ビット（i686）のまま。arm64 の補助 exe は起こさず機械種別だけを確かめる。CI はこの 2 つの名前をこの置き場から拾う。
    完成品の名前の zip と .sha256 は、全段が緑（終了コード 0）のときだけ現れる。途中の段は仮の名前
    （.zip.tmp・.zip.sha256.tmp）で作り、最後の段「完成」で改名する。
    -Msix を付けると、次の物も同じ決まりで target/package/ に作る（仮の物は target/package/msix-work/ の下）。どれにも署名しない。
      areka-{版}-{arch}.msix   同じ回の zip の中身に、マニフェストとアイコンの絵と resources.pri を足した物（中継と窓際のぱすたさんは入れない。x64 には arm64 の補助 exe も入れない）
      areka-{版}.msixbundle    x64 と arm64 の .msix を入れた束。-Arch all のときだけ作る
      areka-{版}.msixupload    束を入れた、ストアへ提出するファイル。-Arch all のときだけ作る
    前の回の同じ版・同じ種類の束と提出用は、CPU 種別 1 つの回でも消す。
    手元用の Identity（-MsixName の説明を参照）で作った物は、名前の先頭が areka- でなく areka-localdev- になる。ストアへは提出できない。

  段は名前つきで直列に回す:
    前提の確認 → ターゲット導入 → ビルド（3 つの arch の補助 exe・CPU 種別ごとの本体と中継）→ 静的リンクの確認
    → ライセンス検査 → 謝辞の生成 → 検体の取り寄せと展開（BUNDLE_PASTA のときだけ窓際のぱすたさんを公開の置き場から取る・通信するのはここだけ）
    → CPU 種別ごとに「組み立て → 圧縮 → 中身の判定 → SHA256」
    → （-Msix のとき）CPU 種別ごとに「配置 → 包み → 読み戻しの判定」→（-Arch all なら）束 → 提出用 → 束と提出用の判定
    → （-Check のとき）短いパスへ展開 → 起動 → 番犬 → 記録の判定 → 後片付け
    → git status 不変の確認 → 完成
  どれかの段が失敗したらその段の名前と外部コマンドの出力の末尾を印字し、即終了する
  （tools/test-all.ps1 の「最後まで回す」とは逆）。後始末は段の並びを包む finally の 1 か所で（Ctrl+C でも）
  回り、終了コードが 0 でないときは今回改名した完成品を消し、仮の名前の物は必ず消し、自分が起こした子だけを止め、
  差し替えた環境変数と PATH を戻す。ほかのプロセスが掴んでいて消せないファイルが在っても最後まで進み、
  残った物の絶対パスを印字する（終了コードは変えない）。
  -Check の展開した木は失敗の経路では消さない（調べる手がかりとして残す）。
  段「git status 不変の確認」で、始めと終わりの git status --porcelain が同じことを確かめる
  （追跡しているファイルを 1 つも書き換えない。zip と途中物は追跡外の target/package/ に置く）。

  -Check は（-CheckDir を付けないとき）x64 の zip を target\package\check-<HHmmss> へ展開して areka.exe を有界で起動し、記録を
  target\package\check-<HHmmss>-logs に書いて判定する。窓を出すので CI では付けない。
  判定が合格なら展開した木を消し（-KeepExpanded で残す）、否なら木を残して置き場を印字する。記録はどちらでも残す。
  -CheckDir を付けなければ %TEMP% などの target\ の外には何も作らない（-CheckDir にリポジトリの外を指定したときはそこに作る）。

  注意: 同じ検体で実機を回している最中に実行すると、その走行の展開した木を消す（target/nar-samples/manual/<検体>/）。
  検体の展開は nar-sample-path が同じ manual/<検体>/ を消してから作り直すため。実機の走行が終わってから実行すること。

  終了コード:
    0 … 全段が緑（CPU 種別ごとに zip と .sha256 の絶対パスと版を印字する。-Msix なら MSIX の物の絶対パスも）
    1 … 段の失敗（段の名前を印字する。展開した木を消せなかった「後片付け」と、git status が変わったときと、
        前の実行の同じ名前の物を消せなかったとき（残り全部を試してから、残った物の絶対パスを印字する）もここ）
    2 … 起動確認（-Check）の記録の判定の否（展開した木と記録を残し、置き場を印字する）
    3 … 引数・前提の不正（版を読めない・道具が無いときも。何を入れるか／どう直すかを 1 行で印字する）
        （-KeepExpanded・-SmokeExitMs・-CheckDir を -Check なしで付けたときも、組み立ての前にここで止まる）
        （-Msix では、Windows SDK の道具が無い・Identity の値が足りないか形が合わない・MSIX にできない版・
        要る Windows App Runtime の版をソースから読めないときも、ビルドの前にここで止まる）

  較正値・調整値の一覧（変更するときは定義の 1 か所だけを書き換える。置き場はスクリプト冒頭の「較正値」で、
  別のファイルに在る物は行に書いた）:
    SCRIPT_VERSION                  本スクリプトの版（BUILD-INFO.txt の script= に書く）
    OUT_DIR              = target/package  cargo の --target-dir・stage・zip・.sha256・-Check の既定の展開先（check-*）の置き場
    ARCHS                           CPU 種別ごとのビルドのターゲットと機械種別（x64・arm64）
    HELPERS                         補助 exe の arch ごとのターゲットと機械種別と zip の中の名前（x86・x64・arm64。pasta.dll は x86 の機械種別）
    REMOVE_RETRY = 5／REMOVE_RETRY_WAIT_SEC = 1  物を消す再試行の回数と間隔（秒。前の物・後始末・展開した木で共通）
    SMOKE_EXIT_MS        = 10000    -Check の有界の自動終了（ミリ秒・-SmokeExitMs で上書き）
    WATCHDOG_MARGIN_SEC  = 60       自動終了の予定から番犬が子を止めるまでの猶予（秒）
    EXPAND_DIR_MAX_CHARS = 160      -Check の展開先のフルパスの長さの上限（文字）
    ARM64_VS_COMPONENT              arm64 のリンクに要る VS の部品名（vswhere -requires に渡す）
    VSWHERE_PATH                    vswhere.exe の固定の置き場（無ければ PATH の vswhere を試す）
    DLL_DENY_PREFIXES               取り込み表に在ってはならない DLL 名の前方一致（大文字小文字を区別しない・tools/package-common.ps1）
    BUNDLE_PASTA         = $true    窓際のぱすたさん（ghost/pasta-in-windows）を同梱するか（発表 2026-12-25 より前に出す版では $false）
    PASTA_DLLS                      同梱ゴーストの pasta.dll（x86）の項目名
    ALLOWED_EXECUTABLES             zip に入れてよい .exe／.dll の項目名
    LOG_MARKER_*                    -Check の記録の判定に使う目印の文言（tools/package-common.ps1）
    OUTPUT_TAIL_LINES    = 40       段の失敗のときに印字する外部コマンドの出力の末尾の行数

.PARAMETER Arch
  作る CPU 種別。x64・arm64・all（両方）のどれか。既定は x64。
  他の値は何もビルドせずに終了コード 3（受け付ける値を印字する）。
  arm64 の補助 exe はどの値でも建てるので、Visual Studio の ARM64 の道具（ARM64_VS_COMPONENT）が常に要る。無ければ終了コード 3。

.PARAMETER Check
  zip を組んだあと、x64 の zip を展開して areka.exe を有界で起動し、記録を判定する。窓を出すので CI では付けない。
  x64 の zip が要るので -Arch arm64 とは組み合わせられない（終了コード 3）。

.PARAMETER CheckDir
  -Check の展開先 check-<HHmmss> と記録 check-<HHmmss>-logs を作る親フォルダ（絶対パス）。
  省略時は <リポジトリ>\target\package。リポジトリの中なら <リポジトリ>\target\ の下だけ受け付ける。
  展開先のフルパスが EXPAND_DIR_MAX_CHARS を超えるか、-Check が無ければ終了コード 3。

.PARAMETER KeepExpanded
  判定の合否にかかわらず、展開した木を消さずに置き場を印字する。-Check が要る（無ければ終了コード 3）。

.PARAMETER SmokeExitMs
  -Check の有界の自動終了（ミリ秒・正の整数）。省略時は SMOKE_EXIT_MS。正の整数でないか、-Check が無ければ終了コード 3。

.PARAMETER Msix
  MSIX も作る。Windows SDK の makeappx.exe と makepri.exe が要る。
  パッケージの版は areka の版の後ろに .0 を付けた物になる。接尾辞の付いた版（0.4.1-rc.1 など）では作れない。

.PARAMETER MsixName
  MSIX の Identity の Name。省略時は環境変数 AREKA_MSIX_NAME。
  Name・Publisher・PublisherDisplayName を 3 つとも渡さなければ手元用の値で作る。一部だけ・空の値・形の合わない値は終了コード 3。
  -Msix が要る（無ければ終了コード 3。環境変数だけなら無視する）。

.PARAMETER MsixPublisher
  MSIX の Identity の Publisher（CN=... の形）。省略時は環境変数 AREKA_MSIX_PUBLISHER。決まりは -MsixName と同じ。
  値に ", " が入ることがあるので、引用符で囲んで渡す。

.PARAMETER MsixPublisherDisplayName
  MSIX の PublisherDisplayName。省略時は環境変数 AREKA_MSIX_PUBLISHER_DISPLAY_NAME。決まりは -MsixName と同じ。

.PARAMETER SelfTest
  判定の関数の自分の検査（tools/package.selftest.ps1・tools/msix.selftest.ps1）を回す。ビルド・cargo・git・起動確認は回さない。
  ほかの引数を添えると終了コード 3（-SelfTest takes no other parameter）。

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1 -Arch all

  CI の形。x64 と arm64 の zip と .sha256 を target/package/ に作る（起動確認はしない）。

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1 -Check

  x64 の zip を作り、既定の置き場 target\package\check-<HHmmss> へ展開して起動を確かめる。
  合格なら展開した木を消し、記録 target\package\check-<HHmmss>-logs は残す。

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1 -Check -KeepExpanded

  起動確認の後も展開した木を残す（areka が書いた記憶などを見たいとき）。

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1 -Arch all -Msix

  zip と一緒に、手元用の Identity で MSIX の一式を作る。

.EXAMPLE
  pwsh -NoProfile -File tools/package.ps1 -Arch all -Msix -MsixName 12345.example -MsixPublisher "CN=00000000-0000-0000-0000-000000000000" -MsixPublisherDisplayName "Example Publisher"

  ストア用の Identity で作る（この値は例。本物の値は Partner Center に在る）。
#>

# 使い方の説明（上）は Get-Help がファイルの先頭でしか読まないので、#Requires はここに置く
#Requires -Version 7.3
param(
    # 受け付ける値以外も終了コード 3 で断るため、ValidateSet でなく文字列で受けて自分で読む
    [string]$Arch = 'x64',
    [switch]$Check,
    [string]$CheckDir,
    [switch]$KeepExpanded,
    # 数でない値も終了コード 3 で断るため、文字列で受けて自分で読む
    [string]$SmokeExitMs,
    [switch]$Msix,
    [string]$MsixName,
    [string]$MsixPublisher,
    [string]$MsixPublisherDisplayName,
    [switch]$SelfTest
)

Set-StrictMode -Version 3.0
$SmokeExitMsGiven = $PSBoundParameters.ContainsKey('SmokeExitMs')
# 空の値を渡されたことと、渡されていないことを分けるため、渡された物だけを入れる
$MsixGiven = @{}
foreach ($k in 'Name', 'Publisher', 'PublisherDisplayName') {
    if ($PSBoundParameters.ContainsKey("Msix$k")) { $MsixGiven[$k] = $PSBoundParameters["Msix$k"] }
}
$ErrorActionPreference = 'Stop'
# 外部コマンドの標準エラー出力で例外を投げさせない。終了コードは自前で見る。
$PSNativeCommandUseErrorActionPreference = $false
# Copy-Item -Recurse などの進捗バーを出さない（簡易表示の消し残り「]」が段の出力に紛れる）
$ProgressPreference = 'SilentlyContinue'
# 判定に使う子の出力（検体のパス）は端末の文字コードを通さず UTF-8 で読む。版の読み・版の形・link.exe の手当ては共通の下回りから
# MSIX の下回りは msix-common.ps1（zip・PE・起動の記録の読み手の package-common.ps1 と、共通の下回りの tool-common.ps1 もそこから読み込まれる）
. (Join-Path $PSScriptRoot 'msix-common.ps1')

# =============================================================================
# 較正値（説明の一覧と対応。変更はここだけ。別のファイルに在る物は一覧に置き場を書いた）
# =============================================================================
$SCRIPT_VERSION       = '2.2.0'
$OUT_DIR              = 'target/package'
# CPU 種別ごとの値の唯一の出どころ（ビルドのターゲット・zip の名前の {arch}・機械種別の検査）。順序つき
$ARCHS = [ordered]@{
    x64   = @{ Target = 'x86_64-pc-windows-msvc'; Machine = 0x8664 }
    arm64 = @{ Target = 'aarch64-pc-windows-msvc'; Machine = 0xAA64 }
}
# 補助 exe は 3 つの arch を全部、どの CPU 種別の zip にも入れる（名前は Name の列）。pasta.dll は x86
$HELPERS = [ordered]@{
    x86   = @{ Target = 'i686-pc-windows-msvc'; Machine = 0x014c; Name = 'areka-shiori-host.x86.exe' }
    x64   = @{ Target = 'x86_64-pc-windows-msvc'; Machine = 0x8664; Name = 'areka-shiori-host.x64.exe' }
    arm64 = @{ Target = 'aarch64-pc-windows-msvc'; Machine = 0xAA64; Name = 'areka-shiori-host.arm64.exe' }
}
$HELPER_NAMES         = @($HELPERS.Values | ForEach-Object Name)
$REMOVE_RETRY         = 5
$REMOVE_RETRY_WAIT_SEC = 1
$SMOKE_EXIT_MS        = 10000   # 2026-09-26 実測: 挨拶はゲートから約 2.1 秒（release・展開直後の初回起動）。余裕 5 倍
$WATCHDOG_MARGIN_SEC  = 60
$EXPAND_DIR_MAX_CHARS = 160
# arm64 のリンクに要る VS の部品と、それを問う vswhere.exe の固定の置き場（VS Installer 同梱・PATH には載らない）
$ARM64_VS_COMPONENT   = 'Microsoft.VisualStudio.Component.VC.Tools.ARM64'
$VSWHERE_PATH         = "$([Environment]::GetFolderPath('ProgramFilesX86'))\Microsoft Visual Studio\Installer\vswhere.exe"
$BUNDLE_PASTA         = $true    # 窓際のぱすたさんは発表（2026-12-25）より前に出す版に入れない
$PASTA_DLLS           = @('ghost/emo2/ghost/master/pasta.dll') + @(if ($BUNDLE_PASTA) { 'ghost/pasta-in-windows/ghost/master/pasta.dll' })   # どれも x86
$ALLOWED_EXECUTABLES  = @('areka.exe', 'areka-mcp-bridge.exe') + $HELPER_NAMES + $PASTA_DLLS
$OUTPUT_TAIL_LINES    = 40

$EXIT_OK = 0; $EXIT_STAGE_FAILED = 1; $EXIT_CHECK_FAILED = 2; $EXIT_BAD_ARGS = 3

Set-Location (Split-Path $PSScriptRoot -Parent)

# Git Bash から呼ばれると GNU coreutils の link.exe が MSVC の link.exe を遮蔽し i686 のリンクが落ちる。
# link.exe の手当て（Get-MsvcLinkPath・段の並びの try の中）。& で呼ばれても親に残さないよう、後始末で元へ戻す。
$script:OrigPath = $env:PATH
$script:Child = $null

# =============================================================================
# 後始末
# =============================================================================
$script:TmpFiles = [Collections.Generic.List[string]]::new()   # 圧縮・SHA256・MSIX の段が、作る前に仮の物のパスを入れる
$script:SavedEnv = @{}       # Set-EnvTemp が差し替える前の値（$null は「無かった」）

# 環境変数をこのプロセスで差し替える。元の値は最初の 1 回だけ覚え、後始末で戻す。
function Set-EnvTemp([string]$Name, [AllowNull()][string]$Value) {
    if (-not $script:SavedEnv.ContainsKey($Name)) {
        $script:SavedEnv[$Name] = [Environment]::GetEnvironmentVariable($Name)
    }
    Set-EnvValue $Name $Value
}

# $null（と空）は変数を消す。[Environment]::SetEnvironmentVariable に $null を渡すと PowerShell が '' に
# 変えて「空の値を持つ変数」が残る（CARGO_ENCODED_RUSTFLAGS が空で残ると cargo は RUSTFLAGS を無視する）
function Set-EnvValue([string]$Name, [AllowNull()][string]$Value) {
    if ($Value) { Set-Item -LiteralPath "Env:$Name" -Value $Value }
    else { Remove-Item -LiteralPath "Env:$Name" -ErrorAction SilentlyContinue }
}

function Restore-Env {
    foreach ($name in @($script:SavedEnv.Keys)) {
        Set-EnvValue $name $script:SavedEnv[$name]
    }
    $script:SavedEnv.Clear()
}

$script:Finalized = [Collections.Generic.List[string]]::new()  # 段「完成」が改名の済んだ zip・.sha256・MSIX の物から順に入れる

# 1 つずつやり直しながら全部を試す（消せなくても投げない）。残った物は印字し、そのパスを返す
function Remove-WithRetry([string[]]$Paths, [switch]$Recurse) {
    foreach ($p in $Paths) {
        for ($i = 1; $i -le $REMOVE_RETRY; $i++) {
            try {
                if (Test-Path -LiteralPath $p) {
                    Remove-Item -LiteralPath $p -Recurse:$Recurse -Force
                    Write-Host "removed: $(Show-Ascii $p 0)"
                }
                break
            } catch {
                if ($i -lt $REMOVE_RETRY) { Start-Sleep -Seconds $REMOVE_RETRY_WAIT_SEC; continue }
                Write-Host (Show-Ascii "could not remove (tried $REMOVE_RETRY times): $p - $($_.Exception.Message)" 0) -ForegroundColor Red
                $p
            }
        }
    }
}

# 今回の完成品は終了コードが 0 でないときだけ、仮の名前の物は常に消す（完成品が在る ⇔ 終了コード 0）。
# 2 度呼んでも害が無い（試した物は並びから外し、子は握りから外す）
function Invoke-Cleanup([int]$Code) {
    try {
        $null = Remove-WithRetry (($Code ? @($script:Finalized) : @()) + @($script:TmpFiles))
        $script:TmpFiles.Clear()
        if ($Code) { $script:Finalized.Clear() }
    } finally {
        # 起動から番犬までの段で落ちたときに、自分が起こした子だけを止める（名前では探さない）
        try { if ($script:Child -and -not $script:Child.HasExited) { $script:Child.Kill() } }
        catch { Write-Host (Show-Ascii "could not stop the child: $($_.Exception.Message)" 0) -ForegroundColor Red }
        $script:Child = $null
        Restore-Env
        $env:PATH = $script:OrigPath
    }
}

# 終了コードを控え、理由を ASCII にして出して終わるだけ（後始末は段の並びを包む finally が回す）
function Exit-Script([int]$Code, [string]$Message) {
    $script:ExitCode = $Code
    if ($Message) { Write-Host (Show-Ascii $Message 0) -ForegroundColor Red }
    exit $Code
}

# CPU 種別 1 つ分の成果物の 4 つの絶対パス（名前の決め方はここだけ。版は前提の確認で読んだ $script:Version）
function Get-ArtifactNames([string]$Arch) {
    $zip = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot "../$OUT_DIR/areka-$script:Version-$Arch.zip"))
    [pscustomobject]@{ Zip = $zip; Sha = "$zip.sha256"; ZipTmp = "$zip.tmp"; ShaTmp = "$zip.sha256.tmp" }
}

# MSIX の完成品の名前（フォルダなし。仮の置き場でも同じ名前を使う）。$Kind は Resolve-MsixIdentity の Kind、版は areka の版
function Get-MsixArtifactNames([string]$Kind, [string]$ArekaVersion) {
    $stem = ($Kind -ceq 'store' ? 'areka' : 'areka-localdev') + "-$ArekaVersion"
    $msix = [ordered]@{}
    foreach ($a in $ARCHS.Keys) { $msix[$a] = "$stem-$a.msix" }
    [pscustomobject]@{ Msix = $msix; Bundle = "$stem.msixbundle"; Upload = "$stem.msixupload" }
}

# ビルドの前に消す、前の実行の同じ名前の物の絶対パス。$MsixKind が空なら MSIX の物は入れない
function Get-PreviousArtifacts([string[]]$BuildArchs, [string]$MsixKind) {
    foreach ($a in $BuildArchs) { $n = Get-ArtifactNames $a; $n.Zip; $n.Sha; $n.ZipTmp; $n.ShaTmp }
    if (-not $MsixKind) { return }
    $n = Get-MsixArtifactNames $MsixKind $script:Version
    # 束と提出用は CPU 種別 1 つの回でも消す（古い束が新しい .msix の隣に残ると、同じ中身に見える）
    foreach ($leaf in @($BuildArchs | ForEach-Object { $n.Msix[$_] }) + $n.Bundle + $n.Upload) {
        [IO.Path]::GetFullPath((Join-Path $PSScriptRoot "../$OUT_DIR/$leaf"))
    }
}

# =============================================================================
# 段の直列
# =============================================================================
# 段は外部コマンドの終了コードが非 0 か、throw（理由の文）で失敗する。失敗したら段の名前と
# 出力の末尾を印字し、終了コード 1（後始末は finally）。前提の不正は段の中で Exit-Script 3 を呼ぶ。
function Step([string]$Name, [scriptblock]$Command) {
    Write-Host "`n==> $Name" -ForegroundColor Cyan
    $sw = [Diagnostics.Stopwatch]::StartNew()
    $global:LASTEXITCODE = 0
    $out = [Collections.Generic.List[string]]::new()
    $reason = $null
    try {
        & $Command 2>&1 | ForEach-Object { $line = "$_"; $out.Add($line); Write-Host $line }
        if ($LASTEXITCODE) { $reason = "exit code $LASTEXITCODE" }
    } catch {
        $reason = "$_"
    }
    $sec = [int]$sw.Elapsed.TotalSeconds
    if ($null -eq $reason) {
        Write-Host "OK   $Name ($sec s)" -ForegroundColor Green
        return
    }
    if ($out.Count) {
        Write-Host "`n---- output tail (last $OUTPUT_TAIL_LINES lines) ----"
        $out | Select-Object -Last $OUTPUT_TAIL_LINES | ForEach-Object { Write-Host $_ }
    }
    Exit-Script $EXIT_STAGE_FAILED "FAIL $Name ($sec s, $reason)"
}

# 引数の確かめ（純関数・preflight の最初に呼ぶ）。戻り: Error（通れば $null）・BuildArchs・SmokeMs。
# 順: -SmokeExitMs の数 → -Arch の値 → -Check と arm64 → -CheckDir の絶対パス → リポジトリの中なら target\ の下
#     → -Check の無い -KeepExpanded・-SmokeExitMs・-CheckDir → -Msix の無い Identity の引数（$MsixArgs は渡された引数の名前）
function Test-PackageArgs {
    param([string]$Arch, [bool]$Check, [string]$CheckDir, [bool]$KeepExpanded, [bool]$SmokeExitMsGiven,
          [string]$SmokeExitMs, [Parameter(Mandatory)][string]$RepoRoot, [bool]$Msix, [string[]]$MsixArgs)
    $r = [pscustomobject]@{ Error = $null; BuildArchs = @(); SmokeMs = $SMOKE_EXIT_MS }
    if ($SmokeExitMsGiven) {
        $ms = 0
        if (-not [int]::TryParse($SmokeExitMs, [ref]$ms) -or $ms -le 0) {
            $r.Error = "-SmokeExitMs must be a positive integer (got: '$SmokeExitMs')"; return $r
        }
        $r.SmokeMs = $ms
    }
    $accepted = @($ARCHS.Keys) + 'all'
    if ($accepted -cnotcontains $Arch) {
        $r.Error = "-Arch must be one of {0} (got: '{1}')" -f ($accepted -join ', '), $Arch; return $r
    }
    $r.BuildArchs = ($Arch -eq 'all') ? @($ARCHS.Keys) : @($Arch)
    if ($Check -and $r.BuildArchs -cnotcontains 'x64') {
        $r.Error = "-Check needs the x64 zip (combine with -Arch x64 or all; got: '$Arch')"; return $r
    }
    if ($CheckDir -and -not [IO.Path]::IsPathFullyQualified($CheckDir)) {
        $r.Error = "-CheckDir must be an absolute path (got: '$CheckDir')"; return $r
    }
    # リポジトリの中なら target\ の下だけ（一時フォルダは target\ の下に限る）。外は受け付ける
    $root = $RepoRoot.TrimEnd('\') + '\'
    if ($CheckDir) {
        $full = [IO.Path]::GetFullPath($CheckDir).TrimEnd('\') + '\'
        if ($full.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) -and
            -not $full.StartsWith("${root}target\", [StringComparison]::OrdinalIgnoreCase)) {
            $r.Error = "-CheckDir inside the repository must be under ${root}target\ (got: '$CheckDir')"; return $r
        }
    }
    $orphans = @(@('-KeepExpanded', $KeepExpanded), @('-SmokeExitMs', $SmokeExitMsGiven), @('-CheckDir', [bool]$CheckDir) |
        Where-Object { -not $Check -and $_[1] } | ForEach-Object { $_[0] })
    if ($orphans) { $r.Error = "-KeepExpanded, -SmokeExitMs and -CheckDir need -Check (got: $($orphans -join ', '))"; return $r }
    if ($MsixArgs -and -not $Msix) { $r.Error = "-MsixName, -MsixPublisher and -MsixPublisherDisplayName need -Msix (got: $($MsixArgs -join ', '))" }
    $r
}

# MSIX の前提の確かめ。順: Identity → 版 → 要る Runtime → SDK の道具。最初に外れた所の文を Error に入れて返す（通れば $null）
function Resolve-MsixSetup([hashtable]$Given, [hashtable]$EnvValues, [string]$ArekaVersion) {
    $r = [pscustomobject]@{ Error = $null; Identity = $null; Version = $null; Runtime = $null; MakeAppx = $null; MakePri = $null }
    $r.Identity = Resolve-MsixIdentity $Given $EnvValues
    if ($r.Identity.Error) { $r.Error = $r.Identity.Error; return $r }
    try {
        $r.Version = ConvertTo-MsixVersion $ArekaVersion
        $r.Runtime = Get-RequiredRuntime
    } catch { $r.Error = "cannot build an MSIX ($($_.Exception.Message))"; return $r }
    $r.MakeAppx = Find-SdkTool 'makeappx.exe'
    $r.MakePri = Find-SdkTool 'makepri.exe'
    foreach ($tool in $r.MakeAppx, $r.MakePri) { if ($tool) { Write-Host (Show-Ascii "SDK tool: $tool" 0) } }
    $missing = @(if (-not $r.MakeAppx) { 'makeappx.exe' }; if (-not $r.MakePri) { 'makepri.exe' })
    if ($missing) { $r.Error = "$($missing -join ', ') not found (add the Windows 11 SDK with Visual Studio Installer)" }
    $r
}

# zip を読み戻して設計の「zip の中身の判定」1〜8 を全部行い、否の項目の文を全部返す（空なら合）。
# $Arch は ARCHS のキー（本体の機械種別と BUILD-INFO.txt の arch= の期待値）。
function Test-ZipContent([string]$ZipPath, [string]$Arch) {
    $bad = [Collections.Generic.List[string]]::new()
    $same = { param([byte[]]$a, [byte[]]$b) [Linq.Enumerable]::SequenceEqual($a, $b) }
    $z = Get-ZipEntryMap $ZipPath
    try {
        $map = $z.Map
        $names = @($map.Keys | Sort-Object)

        # 1. 必須の項目
        foreach ($r in @('areka.exe', 'areka-mcp-bridge.exe') + $HELPER_NAMES + @('ghost/emo2/ghost/master/descript.txt', 'ghost/emo2/install.txt',
                'balloon/emo2-kakukaku/descript.txt', 'balloon/StayseeBalloon/descript.txt', 'balloon/areka-balloon/descript.txt',
                'README.txt', 'LICENSE-MIT', 'THIRD-PARTY-NOTICES.md', 'BUILD-INFO.txt') +
                @(if ($BUNDLE_PASTA) { 'ghost/pasta-in-windows/ghost/master/descript.txt', 'ghost/pasta-in-windows/install.txt' })) {
            if (-not $map.ContainsKey($r)) { $bad.Add("1 required entry missing: $r") }
        }
        # 2. 最上位・ghost/ 直下・balloon/ 直下の許可表
        $allowed = @{
            ''         = @('areka.exe', 'areka-mcp-bridge.exe') + $HELPER_NAMES + @('ghost', 'balloon', 'README.txt', 'LICENSE-MIT', 'THIRD-PARTY-NOTICES.md', 'BUILD-INFO.txt')
            'ghost/'   = @('emo2') + @(if ($BUNDLE_PASTA) { 'pasta-in-windows' })
            'balloon/' = @('emo2-kakukaku', 'StayseeBalloon', 'areka-balloon')
        }
        foreach ($prefix in $allowed.Keys) {
            $kids = $names | Where-Object { $_.StartsWith($prefix, [StringComparison]::Ordinal) } |
                ForEach-Object { $_.Substring($prefix.Length).Split('/')[0] } | Where-Object { $_ } | Sort-Object -Unique
            $kids | Where-Object { $allowed[$prefix] -cnotcontains $_ } | ForEach-Object { $bad.Add("2 entry not in the allow list: $prefix$_") }
        }
        # 3. 起動記録
        $prof = @($names | Where-Object { $_ -match '(^|/)profile/' })
        if ($prof.Count) { $bad.Add("3 $($prof.Count) entries contain profile/ (first: $($prof[0]))") }
        # 4. 実行ファイルと DLL は許可表の物だけ
        $execs = @($names | Where-Object { $_ -match '\.(exe|dll)$' })
        $execs | Where-Object { $ALLOWED_EXECUTABLES -cnotcontains $_ } | ForEach-Object { $bad.Add("4 executable not in the allow list: $_") }
        $ALLOWED_EXECUTABLES | Where-Object { $execs -cnotcontains $_ } | ForEach-Object { $bad.Add("4 executable missing: $_") }
        # 5. PE の機種・6. 依存 DLL（本体・中継・helper だけ）
        $machines = [ordered]@{ 'areka.exe' = $ARCHS[$Arch].Machine; 'areka-mcp-bridge.exe' = $ARCHS[$Arch].Machine }
        foreach ($h in $HELPERS.Keys) { $machines[$HELPERS[$h].Name] = $HELPERS[$h].Machine }
        foreach ($d in $PASTA_DLLS) { $machines[$d] = $HELPERS['x86'].Machine }
        $guiExes = @('areka.exe', 'areka-mcp-bridge.exe')   # 窓の作りを判定する exe（helper と pasta.dll は入れない）
        foreach ($n in $machines.Keys) {
            if (-not $map.ContainsKey($n)) { continue }   # 無いことは 1／4 が言う
            try { $info = Read-PeInfo (Read-ZipEntry $map[$n]) } catch { $bad.Add("5 cannot read as PE: $n ($_)"); continue }
            Write-Host ('{0}: machine 0x{1:x4}, imports {2}' -f $n, $info.Machine, ($info.Imports -join ', '))
            if ($info.Machine -ne $machines[$n]) { $bad.Add(('5 wrong machine: {0} is 0x{1:x4} (expected 0x{2:x4})' -f $n, $info.Machine, $machines[$n])) }
            if ($guiExes -ccontains $n) {
                Write-Host ('{0}: subsystem {1}' -f $n, $info.Subsystem)
                if ($info.Subsystem -ne 2) { $bad.Add(('5 wrong subsystem: {0} is {1} (expected 2 = windows gui)' -f $n, $info.Subsystem)) }
            }
            if ($n -like '*.exe') {
                $denied = @(Get-DeniedImports $info.Imports)
                if ($denied.Count) { $bad.Add("6 imports a denied DLL: $n -> $($denied -join ', ')") }
            }
        }
        # 7. 説明書 2 本は emo2.nar の中身とバイトが同じ
        $nar = Get-ZipEntryMap (Resolve-Path -LiteralPath 'vendors/sample_ghost/emo2.nar')
        try {
            foreach ($pair in @(@('ghost/emo2/readme.txt', 'readme.txt'), @('ghost/emo2/shell/master/readme.txt', 'shell/master/readme.txt'))) {
                if (-not $map.ContainsKey($pair[0])) { $bad.Add("7 readme missing: $($pair[0])"); continue }
                if (-not $nar.Map.ContainsKey($pair[1])) { $bad.Add("7 emo2.nar has no $($pair[1])"); continue }
                if (-not (& $same (Read-ZipEntry $map[$pair[0]]) (Read-ZipEntry $nar.Map[$pair[1]]))) { $bad.Add("7 bytes differ from $($pair[1]) in emo2.nar: $($pair[0])") }
            }
        } finally { $nar.Zip.Dispose() }
        # 8. README・ライセンス・謝辞は写す元とバイトが同じ・BUILD-INFO.txt の値
        foreach ($pair in @(@('README.txt', 'dist/README.txt'), @('LICENSE-MIT', 'LICENSE-MIT'), @('THIRD-PARTY-NOTICES.md', $script:Notices))) {
            if (-not $map.ContainsKey($pair[0])) { continue }   # 無いことは 1 が言う
            if (-not (& $same (Read-ZipEntry $map[$pair[0]]) ([IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $pair[1]))))) { $bad.Add("8 bytes differ from $($pair[1]): $($pair[0])") }
        }
        if ($map.ContainsKey('BUILD-INFO.txt')) {
            $info = [Text.Encoding]::UTF8.GetString((Read-ZipEntry $map['BUILD-INFO.txt'])) -split "`r?`n"
            foreach ($want in @("version=$script:Version", "arch=$Arch", "commit=$script:Commit", "dirty=$script:Dirty")) {
                if ($info -cnotcontains $want) { $bad.Add("8 BUILD-INFO.txt lacks $want") }
            }
        }
    } finally { $z.Zip.Dispose() }
    , $bad.ToArray()
}

# 子の出力を UTF-8 で読んで段へ行として流す。段の 2>&1 | を素の呼び出しが通ると、子がパイプへ書いた UTF-8 が
# 端末の文字コードで解かれ、cargo deny・cargo about の罫線などが化ける。標準エラーの行を先に、標準出力の行を後に流す
# （子が終わってからまとめて出る）。終了コードは $LASTEXITCODE に置く（段の判定はそれを見る）
function Invoke-Utf8Step([string]$FilePath, [string[]]$ArgumentList, [Text.Encoding]$Encoding = [Text.UTF8Encoding]::new($false)) {
    $r = Invoke-Utf8Child $FilePath $ArgumentList -Encoding $Encoding
    $r.ErrLines
    @($r.Out -split '\r?\n' | Where-Object { $_ -ne '' })
    $global:LASTEXITCODE = $r.Code
}

# nar-sample-path の出力（1 行 1 組の key=value）から $Keys の値を読む。鍵が無い・パスが実在しなければ throw。
function Read-SamplePaths([string]$Sample, [string[]]$Keys) {
    $r = Invoke-Utf8Child cargo @('run', '-q', '--locked', '-p', 'sample-ghost-kit', '--bin', 'nar-sample-path', '--', $Sample)
    # 子の標準エラーは書き替えずにそのまま写す（Step の出力の末尾には入らないので、失敗の文に最後の行を添える）
    foreach ($e in $r.ErrLines) { Write-Host $e }
    if ($r.Code) { throw "nar-sample-path $Sample exited with code $($r.Code): $($r.ErrLines | Select-Object -Last 1)" }
    $lines = @($r.Out -split '\r?\n')
    $paths = @{}
    foreach ($key in $Keys) {
        $line = $lines | Where-Object { $_.StartsWith("$key=") } | Select-Object -First 1
        if (-not $line) { throw "nar-sample-path $Sample output has no $key=" }
        $path = $line.Substring($key.Length + 1)
        if (-not (Test-Path -LiteralPath $path -PathType Container)) { throw "nar-sample-path $Sample ${key}= does not exist: $path" }
        $paths[$key] = $path
    }
    $paths
}

# HEAD のコミット（7 桁固定。--short だけだと曖昧なとき 8 桁以上を返す）。git が動かなければ空。
# git が PATH に無いと Stop の下では投げるので捕まえる（呼ぶ側が 3 と「git does not run」を出せるように）
function Get-HeadCommit { try { git rev-parse --short=7 HEAD 2>$null } catch { } }

# =============================================================================
# 段
# =============================================================================
# 自分の検査は関数の定義の後・PATH の手当てと段の前で分かれる（ビルド・cargo・git・起動確認を回さない）
if ($SelfTest) {
    if (@($PSBoundParameters.Keys | Where-Object { $_ -ne 'SelfTest' })) { Exit-Script $EXIT_BAD_ARGS '-SelfTest takes no other parameter' }
    # 読み込んだ台本の exit はここへ戻り、その終了コードを LASTEXITCODE に置く（exit せずに戻れば 1 のまま）
    $global:LASTEXITCODE = $EXIT_STAGE_FAILED
    . (Join-Path $PSScriptRoot 'package.selftest.ps1')
    exit $LASTEXITCODE
}

# 段の並びは 1 つの try の中（終わりの finally まで。字下げはしない）。後始末の口は finally の 1 か所だけ
$script:ExitCode = $EXIT_STAGE_FAILED
try {
$env:PATH = Get-MsvcLinkPath $env:PATH

Step 'preflight' {
    # 引数
    $repoRoot = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot '..')).TrimEnd('\') + '\'
    $parsed = Test-PackageArgs -Arch $Arch -Check $Check -CheckDir $CheckDir -KeepExpanded $KeepExpanded `
        -SmokeExitMsGiven $SmokeExitMsGiven -SmokeExitMs $SmokeExitMs -RepoRoot $repoRoot `
        -Msix $Msix -MsixArgs @($MsixGiven.Keys | Sort-Object | ForEach-Object { "-Msix$_" })
    if ($parsed.Error) { Exit-Script $EXIT_BAD_ARGS $parsed.Error }
    $script:BuildArchs = $parsed.BuildArchs
    $script:SmokeMs = $parsed.SmokeMs
    # 既定の親はワークツリーの target\package（%TEMP% には何も作らない）
    $parent = if ($CheckDir) { [IO.Path]::GetFullPath($CheckDir) } else { [IO.Path]::GetFullPath((Join-Path $PSScriptRoot "../$OUT_DIR")) }
    $script:ExpandDir = Join-Path $parent ('check-' + (Get-Date -Format 'HHmmss'))
    $script:LogDir = "$script:ExpandDir-logs"
    if ($Check -and $script:ExpandDir.Length -gt $EXPAND_DIR_MAX_CHARS) {
        Exit-Script $EXIT_BAD_ARGS ("expand path too long ({0} chars, limit {1}): {2} - pass a shorter -CheckDir (outside the repository or under ${repoRoot}target\) or move the worktree to a shorter path" -f $script:ExpandDir.Length, $EXPAND_DIR_MAX_CHARS, $script:ExpandDir)
    }

    # git
    $script:Commit = Get-HeadCommit
    if ($LASTEXITCODE -or -not $script:Commit) { Exit-Script $EXIT_BAD_ARGS 'git does not run (install git and add it to PATH)' }
    $script:StatusBefore = @(git status --porcelain)
    $script:Dirty = $script:StatusBefore.Count

    # 道具
    $null = cargo about --version 2>&1
    if ($LASTEXITCODE) { Exit-Script $EXIT_BAD_ARGS 'cargo about not found (install with: cargo install cargo-about --version 0.9.2 --locked)' }
    $null = cargo deny --version 2>&1
    if ($LASTEXITCODE) { Exit-Script $EXIT_BAD_ARGS 'cargo deny not found (install with: cargo install cargo-deny --version 0.20.2 --locked)' }
    if (-not (Test-Path -LiteralPath 'Cargo.lock')) { Exit-Script $EXIT_BAD_ARGS 'Cargo.lock not found (restore the tracked Cargo.lock from git)' }
    # arm64 のリンクに要る VS の部品（arm64 の補助 exe を -Arch に依らず建てるので常に見る。rustup のターゲットは欠けても後の段で足す）
    # vswhere.exe は PATH に載らないので固定の置き場を先に見る
    $vswhere = if (Test-Path -LiteralPath $VSWHERE_PATH -PathType Leaf) { $VSWHERE_PATH }
               else { Get-Command vswhere -CommandType Application -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty Source }
    if (-not $vswhere) { Exit-Script $EXIT_BAD_ARGS "vswhere.exe not found (searched: $VSWHERE_PATH and PATH; install Visual Studio or Build Tools)" }
    $vs = & $vswhere -latest -products '*' -requires $ARM64_VS_COMPONENT -property installationPath 2>$null
    if ($LASTEXITCODE -or -not $vs) { Exit-Script $EXIT_BAD_ARGS "VS component for arm64 linking not found (add $ARM64_VS_COMPONENT in VS Installer; vswhere: $vswhere)" }

    # 版（正本は Cargo.toml の [workspace.package] version。areka パッケージ経由で読む）
    try { $script:Version = Get-ArekaVersion }
    catch { Exit-Script $EXIT_BAD_ARGS "cannot read the version ($($_.Exception.Message))" }

    # MSIX の前提。3 で止まる検査の最後
    if ($Msix) {
        $script:MsixSetup = Resolve-MsixSetup $MsixGiven @{
            Name                 = $env:AREKA_MSIX_NAME
            Publisher            = $env:AREKA_MSIX_PUBLISHER
            PublisherDisplayName = $env:AREKA_MSIX_PUBLISHER_DISPLAY_NAME
        } $script:Version
        if ($script:MsixSetup.Error) { Exit-Script $EXIT_BAD_ARGS $script:MsixSetup.Error }
    }

    # 前回の同名の組をビルドの前に消す（今回が失敗しても前回の物が完成品に見えて残らない）
    $left = @(Remove-WithRetry @(Get-PreviousArtifacts $script:BuildArchs ($Msix ? $script:MsixSetup.Identity.Kind : '')))
    if ($left) { throw "could not remove $($left.Count) previous artifact(s), see above" }

    Write-Host "commit $script:Commit, uncommitted changes $script:Dirty, version $script:Version, arch $($script:BuildArchs -join ', ')"
}

# cargo の出力は接尾辞なしの名前。組み立てで接尾辞つきの名前へ写す
$script:HelperExes = [ordered]@{}
foreach ($h in $HELPERS.Keys) { $script:HelperExes[$h] = "$OUT_DIR/$($HELPERS[$h].Target)/release/areka-shiori-host.exe" }
$script:Notices = "$OUT_DIR/THIRD-PARTY-NOTICES.md"
# 開発者のシェルの値に継ぎ足さない（-C target-cpu=native 等が混ざると開発機でしか動かない exe になる）
$script:RustFlags = '-C target-feature=+crt-static'

foreach ($t in @($HELPERS.Values | ForEach-Object Target) + @($ARCHS.Values | ForEach-Object Target) | Sort-Object -Unique) {
    Step "add $t target" { rustup target add $t }
}

# RUSTFLAGS を置き換え、CARGO_ENCODED_RUSTFLAGS・CARGO_BUILD_RUSTFLAGS を外す（在ると cargo が RUSTFLAGS を無視する）。
# 差し替えはビルドの段の間だけ。失敗時は finally の後始末が戻す。
Set-EnvTemp 'RUSTFLAGS' $script:RustFlags
Set-EnvTemp 'CARGO_ENCODED_RUSTFLAGS' $null
Set-EnvTemp 'CARGO_BUILD_RUSTFLAGS' $null
foreach ($h in $HELPERS.Keys) {
    $t = $HELPERS[$h].Target
    Step "build $h helper" { cargo build --locked --release -p areka-shiori-host --target $t --target-dir $OUT_DIR }
}
foreach ($a in $script:BuildArchs) {
    $t = $ARCHS[$a].Target
    Step "build $a areka" { cargo build --locked --release -p areka -p areka-mcp-bridge --target $t --target-dir $OUT_DIR }
}
Restore-Env

Step 'check static linking' {
    # 作った exe 全部（3 つの helper＋作る CPU 種別の本体と中継）と、期待する機械種別。arm64 の helper は起こさず機械種別だけ
    $exes = [ordered]@{}
    foreach ($h in $HELPERS.Keys) { $exes[$script:HelperExes[$h]] = $HELPERS[$h].Machine }
    foreach ($a in $script:BuildArchs) {
        foreach ($n in @('areka.exe', 'areka-mcp-bridge.exe')) { $exes["$OUT_DIR/$($ARCHS[$a].Target)/release/$n"] = $ARCHS[$a].Machine }
    }
    $bad = $false
    foreach ($exe in $exes.Keys) {
        if (-not (Test-Path -LiteralPath $exe)) { throw "build output missing: $exe" }
        $info = Read-PeInfo ([IO.File]::ReadAllBytes((Resolve-Path -LiteralPath $exe)))
        $denied = @(Get-DeniedImports $info.Imports)
        Write-Host ('{0}: machine 0x{1:x4} (expected 0x{2:x4}), imports {3}' -f $exe, $info.Machine, $exes[$exe], ($info.Imports -join ', '))
        if ($info.Machine -ne $exes[$exe]) { Write-Host '  wrong machine'; $bad = $true }
        if ($denied.Count) { Write-Host "  matches the deny list: $($denied -join ', ')"; $bad = $true }
    }
    if ($bad) { throw 'wrong machine or loads a VC++ runtime DLL (+crt-static not effective)' }
}

Step 'license check' { Invoke-Utf8Step cargo @('deny', '--locked', 'check', 'licenses') }

# -Arch に依らず全ターゲット（ARCHS の行＋HELPERS の行）で 1 回。どの CPU 種別の zip にも同じ物を入れる
Step 'generate third-party notices' {
    if (Test-Path -LiteralPath $script:Notices) { Remove-Item -LiteralPath $script:Notices -Force }
    $targets = @($ARCHS.Values | ForEach-Object Target) + @($HELPERS.Values | ForEach-Object Target) | Sort-Object -Unique | ForEach-Object { '--target', $_ }
    Invoke-Utf8Step cargo (@('about', 'generate', '--locked', '--workspace') + $targets + @('about.hbs', '-o', $script:Notices))
    if ($LASTEXITCODE) { return }
    if (-not (Test-Path -LiteralPath $script:Notices)) { throw "third-party notices output missing: $script:Notices" }
}

Step 'extract samples' {
    # 同梱の窓際のぱすたさんは URL の行の検体なので、公開の最新を取り寄せてから開く（通信するのはこの段だけ）
    if ($BUNDLE_PASTA) {
        Invoke-Utf8Step pwsh @('-NoProfile', '-File', (Join-Path $PSScriptRoot 'sample-fetch.ps1'))
        if ($LASTEXITCODE) { return }
        $script:PastaDir = (Read-SamplePaths 'pasta-in-windows' @('folder'))['folder']
    }
    $emo2 = Read-SamplePaths 'emo2' @('folder', 'balloon.emo2-kakukaku')
    $script:GhostDir = $emo2['folder']
    $script:KakukakuDir = $emo2['balloon.emo2-kakukaku']
    $script:StayseeDir = (Read-SamplePaths 'StayseeBalloon' @('folder'))['folder']
    $script:ArekaBalloonDir = (Read-SamplePaths 'areka-balloon' @('folder'))['folder']
}

foreach ($a in $script:BuildArchs) {
    $stage = "$OUT_DIR/stage-$a"
    Step "$a assemble" {
        if (Test-Path -LiteralPath $stage) { Remove-Item -LiteralPath $stage -Recurse -Force }
        $null = New-Item -ItemType Directory -Path "$stage/ghost", "$stage/balloon"
        # 配布物の 11 項目（BUNDLE_PASTA なら 12）だけ（完了 alpha-package の設計「zip の中身」に以後の spec が足した分を含む。写す元が無ければ Copy-Item が throw）。areka.exe と areka-mcp-bridge.exe だけ CPU 種別ごと
        Copy-Item -LiteralPath "$OUT_DIR/$($ARCHS[$a].Target)/release/areka.exe" -Destination $stage
        Copy-Item -LiteralPath "$OUT_DIR/$($ARCHS[$a].Target)/release/areka-mcp-bridge.exe" -Destination $stage
        foreach ($h in $HELPERS.Keys) { Copy-Item -LiteralPath $script:HelperExes[$h] -Destination "$stage/$($HELPERS[$h].Name)" }
        Copy-Item -LiteralPath $script:GhostDir -Destination "$stage/ghost/emo2" -Recurse
        if ($BUNDLE_PASTA) { Copy-Item -LiteralPath $script:PastaDir -Destination "$stage/ghost/pasta-in-windows" -Recurse }   # 縦書きのバルーンはゴーストの中
        Copy-Item -LiteralPath $script:KakukakuDir -Destination "$stage/balloon/emo2-kakukaku" -Recurse
        Copy-Item -LiteralPath $script:StayseeDir -Destination "$stage/balloon/StayseeBalloon" -Recurse
        Copy-Item -LiteralPath $script:ArekaBalloonDir -Destination "$stage/balloon/areka-balloon" -Recurse
        Copy-Item -LiteralPath 'dist/README.txt' -Destination $stage
        Copy-Item -LiteralPath 'LICENSE-MIT' -Destination $stage
        Copy-Item -LiteralPath $script:Notices -Destination $stage
        $info = @(
            "version=$script:Version"
            "arch=$a"
            "commit=$script:Commit"
            "dirty=$script:Dirty"
            "built=$([DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ'))"
            "script=tools/package.ps1 $SCRIPT_VERSION"
            "rustflags=$script:RustFlags"
        )
        [IO.File]::WriteAllLines((Join-Path (Resolve-Path -LiteralPath $stage) 'BUILD-INFO.txt'), $info)   # UTF-8（BOM 無し）
    }

    Step "$a compress" {
        $tmp = (Get-ArtifactNames $a).ZipTmp
        $script:TmpFiles.Add($tmp)
        if (Test-Path -LiteralPath $tmp) { Remove-Item -LiteralPath $tmp -Force }
        # includeBaseDirectory を $false にしないと stage-{arch}/ が最上位に入る
        [IO.Compression.ZipFile]::CreateFromDirectory((Resolve-Path -LiteralPath $stage), $tmp, [IO.Compression.CompressionLevel]::Optimal, $false)
        Write-Host $tmp
    }

    Step "$a content check" {
        $bad = Test-ZipContent (Get-ArtifactNames $a).ZipTmp $a
        if (-not $bad.Count) { Write-Host 'content checks 1-8 all passed'; return }
        $bad | ForEach-Object { Write-Host "FAIL $_" }
        throw "content check: $($bad.Count) failure(s)"
    }

    Step "$a SHA256" {
        $n = Get-ArtifactNames $a
        $script:TmpFiles.Add($n.ShaTmp)
        # Get-FileHash は大文字を返す。ファイル名は完成後の名前（sha256sum -c を完成品の隣でそのまま通す）
        $hash = (Get-FileHash -LiteralPath $n.ZipTmp -Algorithm SHA256).Hash.ToLowerInvariant()
        [IO.File]::WriteAllText($n.ShaTmp, ("{0}  {1}`n" -f $hash, (Split-Path $n.Zip -Leaf)))   # UTF-8（BOM 無し）・LF
        Write-Host $n.ShaTmp
    }
}

if ($Msix) {
    $msixOut = [IO.Path]::GetFullPath((Join-Path $PSScriptRoot "../$OUT_DIR"))
    $msixPri = "$msixOut\msix-pri"
    $msixPkg = "$msixOut\msix-work\pkg"
    $msixFiles = Get-MsixArtifactNames $script:MsixSetup.Identity.Kind $script:Version
    $msixLeaf = $msixFiles.Msix
    $msixBundle = "$msixOut\msix-work\$($msixFiles.Bundle)"
    $msixUpload = "$msixOut\msix-work\$($msixFiles.Upload)"
    # 完成で移す仮の物の並び。束と提出用は両方の CPU 種別が揃う回だけ
    $msixTmp = @($script:BuildArchs | ForEach-Object { "$msixPkg\$($msixLeaf[$_])" }) + @(if ($script:BuildArchs.Count -gt 1) { $msixBundle; $msixUpload })
    foreach ($a in $script:BuildArchs) {
        $layout = "$msixOut\msix-$a"
        Step "$a msix layout" {
            if ($a -ceq $script:BuildArchs[0]) {
                if (Test-Path -LiteralPath "$msixOut\msix-work") { Remove-Item -LiteralPath "$msixOut\msix-work" -Recurse -Force }
                $null = New-Item -ItemType Directory -Path $msixPkg
            }
            foreach ($d in $layout, $msixPri) { if (Test-Path -LiteralPath $d) { Remove-Item -LiteralPath $d -Recurse -Force } }
            Copy-Item -LiteralPath "$OUT_DIR/stage-$a" -Destination $layout -Recurse
            # BUNDLE_PASTA が $false の回は、ぱすたのフォルダが無い
            foreach ($f in $MSIX_EXCLUDE[$a]) { if (Test-Path -LiteralPath "$layout\$f") { Remove-Item -LiteralPath "$layout\$f" -Recurse -Force } }

            # makepri の対象は絵とマニフェストだけ。配置の全体を渡すと、ゴーストのファイル名まで修飾として読まれうる
            $script:MsixAssetNames = New-MsixAssets ([IO.Path]::GetFullPath((Join-Path $PSScriptRoot '../crates/areka/icon'))) "$msixPri\Assets"
            $template = [IO.File]::ReadAllText((Join-Path $PSScriptRoot '../dist/msix/AppxManifest.template.xml'))
            [IO.File]::WriteAllText("$msixPri\AppxManifest.xml", (New-MsixManifest $template $script:MsixSetup.Identity $script:MsixSetup.Version $a $script:MsixSetup.Runtime))
            Copy-Item -LiteralPath "$msixPri\AppxManifest.xml", "$msixPri\Assets" -Destination $layout -Recurse
            # makepri は UTF-16 で書く
            Invoke-Utf8Step $script:MsixSetup.MakePri @('new', '/o', '/pr', $msixPri, '/cf', (Join-Path $PSScriptRoot '../dist/msix/priconfig.xml'),
                '/mn', "$msixPri\AppxManifest.xml", '/of', "$layout\resources.pri") ([Text.Encoding]::Unicode)
        }

        Step "$a msix pack" {
            $tmp = "$msixPkg\$($msixLeaf[$a])"
            $script:TmpFiles.Add($tmp)
            # 1 ファイル 1 行の経過（300 行を超える）は落とす。失敗の文は自分でファイルの名前を言う
            Invoke-Utf8Step $script:MsixSetup.MakeAppx @('pack', '/o', '/d', $layout, '/p', $tmp) | Where-Object { $_ -notlike 'Processing "*' }
        }

        Step "$a msix check" {
            $tmp = "$msixPkg\$($msixLeaf[$a])"
            $bad = @(Test-MsixContent $tmp (Get-ArtifactNames $a).ZipTmp $a $script:MsixAssetNames) + @(Test-MsixManifest $tmp ([pscustomobject]@{
                        Identity = $script:MsixSetup.Identity; Version = $script:MsixSetup.Version; Arch = $a; Runtime = $script:MsixSetup.Runtime
                    }))
            if (-not $bad.Count) { Write-Host 'msix checks M1-M3 and F1-F7 all passed'; return }
            $bad | ForEach-Object { Write-Host "FAIL $_" }
            throw "msix check: $($bad.Count) failure(s)"
        }
    }

    if ($script:BuildArchs.Count -gt 1) {
        Step 'msix bundle' {
            $script:TmpFiles.Add($msixBundle)
            # /bv を省くと、束の版が今の日時になる
            Invoke-Utf8Step $script:MsixSetup.MakeAppx @('bundle', '/o', '/bv', $script:MsixSetup.Version, '/d', $msixPkg, '/p', $msixBundle)
        }

        Step 'msix upload' {
            $script:TmpFiles.Add($msixUpload)
            if (Test-Path -LiteralPath $msixUpload) { Remove-Item -LiteralPath $msixUpload -Force }
            $zip = [IO.Compression.ZipFile]::Open($msixUpload, [IO.Compression.ZipArchiveMode]::Create)
            # 束の中の .msix は圧縮済みなので、詰め直さない
            try { $null = [IO.Compression.ZipFileExtensions]::CreateEntryFromFile($zip, $msixBundle, $msixFiles.Bundle, [IO.Compression.CompressionLevel]::NoCompression) }
            finally { $zip.Dispose() }
            Write-Host $msixUpload
        }

        Step 'msix bundle check' {
            $bad = @(Test-MsixBundle $msixBundle $msixUpload ([pscustomobject]@{
                        Version = $script:MsixSetup.Version; MsixNames = @($script:BuildArchs | ForEach-Object { $msixLeaf[$_] })
                    }))
            if (-not $bad.Count) { Write-Host 'msix checks B1-B3 all passed'; return }
            $bad | ForEach-Object { Write-Host "FAIL $_" }
            throw "msix bundle check: $($bad.Count) failure(s)"
        }
    }
}

$script:WatchdogKilled = $false   # 番犬が子を止めたか（記録の判定の合否の一覧に畳み込む）
if ($Check) {
    Step 'expand to short path' {
        # 展開先の長さは「前提の確認」で確かめ済み
        if (Test-Path -LiteralPath $script:ExpandDir) { throw "expand dir already exists: $script:ExpandDir" }
        if (Test-Path -LiteralPath $script:LogDir) { throw "log dir already exists: $script:LogDir" }
        # 完成の改名より前なので x64 の仮の名前の zip を展開する（.tmp のままでも zip として読める）
        [IO.Compression.ZipFile]::ExtractToDirectory((Get-ArtifactNames 'x64').ZipTmp, $script:ExpandDir)
        if ($script:BuildArchs -ccontains 'arm64') { Write-Host 'built the arm64 zip but did not launch-check it (the launch check covers the x64 zip only)' }
        $null = New-Item -ItemType Directory -Path $script:LogDir
        $script:RunLog = Join-Path $script:LogDir 'run.log'
        $script:RunErrLog = Join-Path $script:LogDir 'run.stderr.log'
        Write-Host "expanded to: $script:ExpandDir"
    }

    Step 'launch' {
        # AREKA_*／WINTF_* を全部外し、決めた 4 つだけ入れる。子へは継承で渡し、起こした直後に戻す。
        Get-ChildItem Env: | Where-Object { $_.Name -like 'AREKA_*' -or $_.Name -like 'WINTF_*' } |
            ForEach-Object { Set-EnvTemp $_.Name $null }
        Set-EnvTemp 'AREKA_APP_SMOKE_EXIT_MS' "$script:SmokeMs"   # crates/areka-session/src/smoke_exit.rs の SMOKE_EXIT_ENV
        Set-EnvTemp 'AREKA_NO_ALERT' '1'                          # crates/areka-session/src/alert.rs の NO_ALERT_ENV
        Set-EnvTemp 'RUST_LOG' 'info'
        Set-EnvTemp 'NO_COLOR' '1'
        try {
            $script:Child = Start-Process -FilePath (Join-Path $script:ExpandDir 'areka.exe') -WorkingDirectory $script:ExpandDir `
                -RedirectStandardOutput $script:RunLog -RedirectStandardError $script:RunErrLog -NoNewWindow -PassThru
        } finally { Restore-Env }
        $null = $script:Child.Handle   # 取っ手を先に掴まないと終了後に ExitCode が読めない
        Write-Host "child process id: $($script:Child.Id)"
    }

    Step 'watchdog' {
        $limitMs = $script:SmokeMs + $WATCHDOG_MARGIN_SEC * 1000
        if (-not $script:Child.WaitForExit($limitMs)) {
            $script:WatchdogKilled = $true
            Write-Host "watchdog: exceeded $limitMs ms; killed only the child this script started (process id $($script:Child.Id))"
            $script:Child.Kill()
            $null = $script:Child.WaitForExit(10000)
        }
        Write-Host "child exit code: $($script:Child.ExitCode)"
        # 番犬で止めたことは次の段「記録の判定」の合否の一覧に畳み込む（ここでは止めない）
    }

    Step 'log check' {
        $text = (Get-Content -LiteralPath $script:RunLog -Raw) + "`n" + (Get-Content -LiteralPath $script:RunErrLog -Raw)
        $rows = Test-RunLog $text $script:Child.ExitCode $script:WatchdogKilled
        $rows | ForEach-Object { Write-Host ('{0} {1} ({2})' -f ($_.Ok ? 'PASS' : 'FAIL'), $_.Name, $_.Detail) }
        Write-Host "log: $script:RunLog"
        Write-Host "log: $script:RunErrLog"
        Write-Host "expanded to: $script:ExpandDir"
        $failed = @($rows | Where-Object { -not $_.Ok })
        if ($failed.Count) {
            Exit-Script $EXIT_CHECK_FAILED ("launch check failed ({0})" -f (($failed | ForEach-Object Name) -join ', '))
        }
    }

    # 判定の合格の後にだけ来る（否は上で 2 で終わり、木と記録を残す）。番犬の後なので自分の子は終わっている。
    # 掴みが残る間（本体の終了に道連れの補助 exe など）は再試行で待つ。プロセスは止めない。
    Step 'cleanup' {
        if ($KeepExpanded) {
            Write-Host "kept the expanded tree (-KeepExpanded): $script:ExpandDir"
        } else {
            if (Remove-WithRetry $script:ExpandDir -Recurse) { throw 'could not remove the expanded tree, see above' }
        }
        Write-Host "log (kept): $script:LogDir"
    }
}

Step 'git status unchanged' {
    $after = @(git status --porcelain)
    if ($LASTEXITCODE) { throw 'git status failed' }
    if (($script:StatusBefore -join "`n") -ceq ($after -join "`n")) { return }
    $script:StatusBefore | Where-Object { $after -cnotcontains $_ } | ForEach-Object { Write-Host "gone $_" }
    $after | Where-Object { $script:StatusBefore -cnotcontains $_ } | ForEach-Object { Write-Host "new $_" }
    throw 'git status --porcelain differs from the start'
}

# 起動確認が仮の名前の zip を展開するので、改名は起動確認と git status の確認の後
Step 'finalize' {
    foreach ($a in $script:BuildArchs) {
        $n = Get-ArtifactNames $a
        # 1 本ずつ改名の直後に登録する（途中で落ちたら済んだ分だけを後始末が消す）
        Move-Item -LiteralPath $n.ZipTmp -Destination $n.Zip -Force
        $script:Finalized.Add($n.Zip)
        Move-Item -LiteralPath $n.ShaTmp -Destination $n.Sha -Force
        $script:Finalized.Add($n.Sha)
    }
    if ($Msix) {
        foreach ($tmp in $msixTmp) {
            $dest = "$msixOut\$(Split-Path -Leaf $tmp)"
            Move-Item -LiteralPath $tmp -Destination $dest -Force
            $script:Finalized.Add($dest)
        }
    }
    # 印字は全組の改名が済んでから（途中で落ちたら完成品の名前を 1 つも印字しない）
    foreach ($a in $script:BuildArchs) {
        $n = Get-ArtifactNames $a
        Write-Host "zip: $($n.Zip)"
        Write-Host "sha256: $($n.Sha)"
        Write-Host "version: $script:Version"
    }
    if ($Msix) {
        foreach ($tmp in $msixTmp) { Write-Host "$([IO.Path]::GetExtension($tmp).TrimStart('.')): $msixOut\$(Split-Path -Leaf $tmp)" }
        $localDev = $script:MsixSetup.Identity.Kind -ceq 'localdev'
        if ($script:BuildArchs.Count -gt 1) {
            if ($localDev) { Write-Host 'local dev identity; this .msixupload cannot be submitted to the Store' }
        } else {
            if ($localDev) { Write-Host 'local dev identity' }
            Write-Host 'no .msixbundle and no .msixupload: they need both archs (-Arch all)'
        }
    }
    Write-Host "commit $script:Commit, uncommitted changes $script:Dirty"
}

$script:ExitCode = $EXIT_OK
} finally { Invoke-Cleanup $script:ExitCode }
Write-Host "`nall steps green" -ForegroundColor Green
exit $EXIT_OK

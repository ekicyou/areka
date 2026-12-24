# winget の確かめの手順（開発者向け）

マニュアルの「入れ方」の章に、実機で確かめた winget の動きだけを載せるための確かめです。開発機の winget で areka を入れたり外したりして、どのコマンドが通るかを見ます。areka の起動はしません。

手順は 9 つです。コマンドを順に貼るだけで進み、画面に出た文と終了コードは記録のファイルに書かれます。貼る回数は 10 回です。かかる時間は測っていません。

## 始める時期

**0.4.0 が winget に載ってから始めると、1 回で全部を確かめられます。** 2026-12-24 の時点で winget に在る版は 0.3.0 と 0.0.2 だけです。上げ直しの確かめには「0.3.0 より新しい版」が要ります。0.0.2 からの上げ直しはデータが消える動きなので、この確かめでは使いません。

載ったかどうかは、どの端末でも次のコマンドで分かります。一覧に `0.4.0` が在れば載っています。

```powershell
winget show Areka.Areka.Portable --versions
```

載る前に始めても壊れません。上げ直しの確かめだけが自動で飛ばされます。そのうち A と C の動きは、マニュアルに載せないままにします。

## 確かめること

| 番号 | 動き | 手順 |
| --- | --- | --- |
| A | 全員向けに入れた areka を、普通の端末から上げ直す（新しい版が要る） | 3 |
| B | 全員向けに入れた areka を、普通の端末から外す | 3 |
| C | 全員向けに入れた areka を、管理者の端末で上げ直す。`--scope machine` が要るか（新しい版が要る） | 4 |
| D | 全員向けに入れた areka を、管理者の端末で外す。`--scope machine` が要るか | 4 |
| E | 利用者ごとに入れた areka を、普通の端末で外す（マニュアルに載せ済み・2026-12-13 に 0.3.0 で 1 回通った。winget の文と終了コードは残っていないので、ここで取る） | 5 |
| F | 利用者ごとに入れた areka を、管理者の端末から上げ直す（新しい版が要る）・外す。そのときに出る文 | 6 |
| G | 利用者ごとに入っている所へ、全員向けを入れる。両方が入ったときに `areka` で動く方と、外したときに外れる方 | 6・7 |
| H | 利用者ごとに入れた areka を、普通の端末で、1 つだけ指定して上げ直す（マニュアルに載せ済み・新しい版が要る） | 5 |

利用者ごとから全員向けへ入れ替える動きは、E（利用者ごとを外す）と、何も入っていない所へ全員向けを入れる段（手順 4 の準備か手順 8）の結果を合わせて読みます。どちらも通れば、外してから入れる形で入れ替えられます。

初めて winget を使うときに出る利用条件の質問は、この確かめでは見られません。この PC では答え終わっているためです。マニュアルにも載せないままにします。

## 変わる物と、変わらない物

- **変わる物**: winget で入れた areka 本体だけです。今は「全員向け・0.3.0」が入っています（2026-12-24 に読んだ状態）。最後に同じ状態へ戻します。
- **触らない物**: zip で展開した areka、開発中のビルド、ほかのアプリ。
- **貴方のデータ**: `C:\Users\maz-o\AppData\Local\areka`（後から入れたゴーストと記憶）は、winget が外すときに消さない場所です。念のため、手順 2 で写しを取り、手順 9 で 1 ファイルずつ比べます。
- **Claude Desktop は終わらせなくてかまいません**。設定を読んだところ、つなぐ先は `C:\home\maz\store\.areka-mcp\areka-mcp-bridge.exe` で、winget の areka ではありません。手順 2 が、winget の areka のプログラムが動いていないことをもう一度確かめます。

写しと記録は次のフォルダにできます。手順 9 が終わるまで、このフォルダと作業フォルダ（ワークツリー）を消さないでください。

```text
C:\home\maz\git\areka\.claude\worktrees\kiro-discovery-test-optimization-ec8247\target\winget-check
```

## 止まったとき（どの手順でも同じ）

赤い字で「止めました」と出たら、その手順は途中で終わっています。「貼り直してください」と出たときだけ、その文のとおりに貼り直します。ほかのときは、同じ手順を貼り直さず、次のとおりにしてください。

- **手順 1 か 2 で止まった**: まだ何も入れ外ししていません。出た文を伝えて、そこで終わりにしてください。
- **手順 3〜6 で止まった**: 残りの確かめを飛ばし、手順 7 → 8 → 9 と進んでください。どの状態からでも元に戻るように作ってあります。
- **手順 7〜9 で止まった**: 出た文を伝えて、端末を開いたまま待ってください。

「終了コード」が `0x00000000` でないのは、止まったのとは違います。winget が断ったことも確かめの結果なので、赤い字が出ていなければ次へ進みます。

端末を途中で閉じたときは、手順 1 の準備のコマンドを貼り直せば続けられます。

「止めました」の無い赤い字が、次の形で出ることがあります。どちらも、まだ何も入れ外ししていません。

- **手順 1 で、`??` の所の書き方が違うと出た**: 「Windows PowerShell」のタブに貼っています。「PowerShell」のタブを開いて、貼り直します。
- **手順 2 から後で、`Read-WcRecord` や `Start-WcStep` が見つからないと出た**: その端末に手順 1 をまだ貼っていません。手順 1 のコマンドを貼ってから、同じ手順を貼り直します。

## 手順 1: 端末を 2 つ開いて準備する

2 つとも、最後まで開いたままにします。

1. **普通の端末**: スタートメニューで「ターミナル」を検索して、そのまま開きます。
2. **管理者の端末**: スタートメニューで「ターミナル」を検索し、右クリックして「管理者として実行」を選びます。Windows の確認には「はい」と答えます。
3. どちらも「PowerShell」のタブであることを見ます。「Windows PowerShell」や「コマンド プロンプト」なら、タブの横の「∨」から「PowerShell」を開きます。
4. 次のコマンドを、**両方の端末に 1 回ずつ**貼って Enter を押します。複数行の貼り付けの警告が出たら、貼り付ける方を選びます。

このコマンドは、後の手順で使う関数を用意し、記録のフォルダを作るだけです。

```powershell
. {
if ($PSVersionTable.PSVersion.Major -lt 7) { throw '止めました: PowerShell 7 のタブで貼ってください。' }
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$WcId = 'Areka.Areka.Portable'
$WcOld = '0.3.0'
$WcDir = 'C:\home\maz\git\areka\.claude\worktrees\kiro-discovery-test-optimization-ec8247\target\winget-check'
$WcData = 'C:\Users\maz-o\AppData\Local\areka'
$WcUserPackage = 'C:\Users\maz-o\AppData\Local\Microsoft\WinGet\Packages\Areka.Areka.Portable_Microsoft.Winget.Source_8wekyb3d8bbwe'
$WcRecord = "$WcDir\before.json"
$WcAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole('Administrators')
$null = New-Item -ItemType Directory -Force $WcDir

function Write-WcLog([string]$Text) {
    Write-Host $Text
    Add-Content -LiteralPath "$WcDir\log.txt" -Value $Text -Encoding utf8
}
function Get-WcVersion([ValidateSet('HKCU', 'HKLM')][string]$Hive) {
    (Get-ItemProperty "${Hive}:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Areka.Areka.Portable_*" -ErrorAction SilentlyContinue).DisplayVersion
}
function Get-WcUser { Get-WcVersion HKCU }
function Get-WcMachine { Get-WcVersion HKLM }
function Write-WcState {
    $env:Path = [Environment]::GetEnvironmentVariable('Path', 'Machine') + ';' + [Environment]::GetEnvironmentVariable('Path', 'User')
    Write-WcLog "今の状態: 利用者ごと=$((Get-WcUser) ?? 'なし') / 全員向け=$((Get-WcMachine) ?? 'なし')"
    $found = @(Get-Command areka -All -CommandType Application -ErrorAction SilentlyContinue).Source
    Write-WcLog "areka と打つと動く物（上が優先）: $(if ($found) { $found -join ' , ' } else { 'なし' })"
}
function Start-WcStep([string]$Name, [bool]$Admin) {
    if ($WcAdmin -ne $Admin) { throw "止めました: これは$(if ($Admin) { '管理者' } else { '普通' })の端末に貼る手順です。何も変えていないので、正しい端末に貼り直してください。" }
    Write-WcLog "`n===== $Name $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss') ====="
    Write-WcState
}
function Read-WcRecord {
    if (-not (Test-Path -LiteralPath $WcRecord)) { throw '止めました: 手順 2 の控えがありません。' }
    Get-Content -LiteralPath $WcRecord -Raw | ConvertFrom-Json
}
function Invoke-Wc([string]$Name, [string[]]$WingetArgs) {
    Write-WcLog "`n--- $Name`n> winget $WingetArgs"
    winget @WingetArgs --disable-interactivity | ForEach-Object { Write-WcLog "$_" }
    Write-WcLog ('終了コード 0x{0:x8}' -f $LASTEXITCODE)
    Write-WcState
}
function Get-WcHash([string]$Root) {
    if (Test-Path -LiteralPath $Root) {
        Get-ChildItem -LiteralPath $Root -Recurse -Force -File | Sort-Object FullName |
            ForEach-Object { $_.FullName.Substring($Root.Length) + ' ' + (Get-FileHash -LiteralPath $_.FullName).Hash }
    }
}
function Get-WcRawPath([ValidateSet('User', 'Machine')][string]$Scope) {
    $key = if ($Scope -eq 'User') { 'HKCU:\Environment' } else { 'HKLM:\SYSTEM\CurrentControlSet\Control\Session Manager\Environment' }
    (Get-Item $key).GetValue('Path', '', 'DoNotExpandEnvironmentNames')
}
Write-Host "準備できました: $(if ($WcAdmin) { '管理者' } else { '普通' })の端末"
}
```

- **見る所**: 1 つ目の端末に「準備できました: 普通の端末」、2 つ目に「準備できました: 管理者の端末」と出る。
- 結果（○ / × / 出た文）:

## 手順 2: 今の状態を控える（普通の端末）

入れ方・版・`PATH` を控え、データの写しを取ります。winget の areka はまだ変えません。

```powershell
& {
    Start-WcStep '手順 2: 控え' $false
    if (Test-Path -LiteralPath $WcRecord) { throw '止めました: 控えはもう在ります。最初の控えを守るため、上書きしません。' }
    $running = Get-Process areka* | Where-Object Path -Like '*\WinGet\Packages\Areka*'
    if ($running) { throw "止めました: winget の areka が動いています: $($running.Name -join ' , ')" }
    if ((Get-WcUser) -or (Get-WcMachine) -ne $WcOld) { throw '止めました: 今の状態が「全員向け・0.3.0 だけ」ではありません。手順を直すので、上の「今の状態」を伝えてください。' }

    Invoke-Wc 'winget の一覧' @('list', $WcId)
    $versions = winget show $WcId --versions --disable-interactivity | Where-Object { $_ -match '^\s*\d+(\.\d+)+\s*$' } | ForEach-Object { [version]$_.Trim() }
    if (-not $versions) { throw '止めました: winget に在る版を読めませんでした。' }
    $newest = ($versions | Sort-Object -Descending | Select-Object -First 1).ToString()

    foreach ($pair in @(@($WcData, "$WcDir\backup-data"), @($WcUserPackage, "$WcDir\backup-package"))) {
        if (Test-Path -LiteralPath $pair[1]) { throw "止めました: 前の写しが残っています: $($pair[1])" }
        if (Test-Path -LiteralPath $pair[0]) { Copy-Item -LiteralPath $pair[0] -Destination $pair[1] -Recurse -Force }
        if ((@(Get-WcHash $pair[0]) -join "`n") -cne (@(Get-WcHash $pair[1]) -join "`n")) { throw "止めました: 写しが元と一致しません: $($pair[0])" }
    }
    @{ Machine = Get-WcMachine; Newest = $newest; UserPath = Get-WcRawPath User; MachinePath = Get-WcRawPath Machine } |
        ConvertTo-Json | Set-Content -LiteralPath $WcRecord -Encoding utf8
    Write-WcLog "控えました: 全員向け・$(Get-WcMachine) / winget に在る一番新しい版=$newest / データのファイル数=$(@(Get-WcHash $WcData).Count)"
    if ([version]$newest -gt [version]$WcOld) { Write-WcLog '上げ直しも確かめます。' } else { Write-WcLog '新しい版が無いので、上げ直しの確かめは飛ばします。' }
}
```

- **見る所**: 最後の 2 行に「控えました: 全員向け・0.3.0 …」と「上げ直しも確かめます。」が出る。
- 「上げ直しの確かめは飛ばします。」と出たら、0.4.0 がまだ載っていません。待つなら、ここで端末を閉じ、始めるときに上のフォルダ `winget-check` を消して手順 1 からやり直します。待たないなら、そのまま進みます。
- 控えた入れ方と版: 全員向け・（　　　　）
- 結果（○ / × / 出た文）:

## 手順 3: 全員向けの areka を、普通の端末から扱う（普通の端末）

確かめる動きは A と B です。上げ直しを試してから、外すのを試します。

Windows の確認（「このアプリがデバイスに変更を加えることを許可しますか？」）が出たら「はい」を選び、出たことを下に書いてください。この画面だけは記録のファイルに残りません。

```powershell
& {
    $before = Read-WcRecord
    Start-WcStep '手順 3: 全員向けを普通の端末から' $false
    if ((Get-WcUser) -or (Get-WcMachine) -ne $WcOld) { throw '止めました: 始めの状態が「全員向け・0.3.0 だけ」ではありません。' }
    if ([version]$before.Newest -gt [version]$WcOld) { Invoke-Wc 'A: 普通の端末から上げ直す' @('upgrade', $WcId) }
    Invoke-Wc 'B: 普通の端末から外す' @('uninstall', $WcId)
    Write-WcLog "`n手順 3 は終わりです。"
}
```

- **見る所**: A と B のそれぞれの「終了コード」と「今の状態」。通ったなら、A の後の全員向けが新しい版に、B の後の全員向けが「なし」になる。変わっていなければ、winget が断っています。どちらでも次へ進みます。
- A（通った / 断られた / 利用者ごとの方に新しい版が入った / 飛ばした）:
- B（通った / 断られた）:
- Windows の確認が出たか（A・B のそれぞれ）:

## 手順 4: 全員向けの areka を、管理者の端末で扱う（管理者の端末）

確かめる動きは C と D です。手順 3 の後がどの状態でも、先に 0.3.0 を入れ直してから確かめます。`--scope machine` を付けない形を先に試し、変わらなかったときだけ付けた形を試します。

```powershell
& {
    $before = Read-WcRecord
    Start-WcStep '手順 4: 全員向けを管理者の端末で' $true
    if (Get-WcUser) { throw '止めました: 利用者ごとの areka が入っています。' }

    if ((Get-WcMachine) -and (Get-WcMachine) -ne $WcOld) { Invoke-Wc '準備: 新しい版を外す' @('uninstall', $WcId, '--scope', 'machine') }
    if (-not (Get-WcMachine)) { Invoke-Wc '準備: 全員向けの 0.3.0 を入れる' @('install', $WcId, '--version', $WcOld, '--scope', 'machine') }
    if ((Get-WcMachine) -ne $WcOld) { throw '止めました: 全員向けの 0.3.0 を用意できませんでした。' }

    if ([version]$before.Newest -gt [version]$WcOld) {
        Invoke-Wc 'C-1: 上げ直す（--scope なし）' @('upgrade', $WcId)
        if ((Get-WcMachine) -eq $WcOld) { Invoke-Wc 'C-2: 上げ直す（--scope machine）' @('upgrade', $WcId, '--scope', 'machine') }
    }
    Invoke-Wc 'D-1: 外す（--scope なし）' @('uninstall', $WcId)
    if (Get-WcMachine) { Invoke-Wc 'D-2: 外す（--scope machine）' @('uninstall', $WcId, '--scope', 'machine') }
    if (Get-WcMachine) { throw '止めました: 全員向けの areka を外せませんでした。' }
    Write-WcLog "`n手順 4 は終わりです。"
}
```

- **見る所**: 最後に「手順 4 は終わりです。」と出る。C-2 か D-2 が出ていたら、付けない形は断られています。
- C（付けずに通った / `--scope machine` で通った / どちらも断られた / 飛ばした）:
- D（付けずに通った / `--scope machine` で通った / どちらも断られた）:

## 手順 5: 利用者ごとの areka を、普通の端末で外す（普通の端末）

確かめる動きは H と E です。0.3.0 を入れ、新しい版が在れば上げ直してから、外します。通ったら、手順 6 のために入れ直します。

```powershell
& {
    $before = Read-WcRecord
    Start-WcStep '手順 5: 利用者ごとを普通の端末で' $false
    if ((Get-WcUser) -or (Get-WcMachine)) { throw '止めました: areka がまだ入っています。' }
    Invoke-Wc '準備: 利用者ごとの 0.3.0 を入れる' @('install', $WcId, '--version', $WcOld)
    if ((Get-WcUser) -ne $WcOld) { throw '止めました: 利用者ごとの 0.3.0 が入りませんでした。' }
    if ([version]$before.Newest -gt [version]$WcOld) { Invoke-Wc 'H: 普通の端末で上げ直す' @('upgrade', $WcId) }
    Invoke-Wc 'E: 普通の端末で外す' @('uninstall', $WcId)
    if (Get-WcUser) { throw '止めました: E は断られました。マニュアルに載せた外し方が通らないという結果です。' }
    Invoke-Wc '準備: 手順 6 のために入れ直す' @('install', $WcId, '--version', $WcOld)
    if ((Get-WcUser) -ne $WcOld) { throw '止めました: 利用者ごとの 0.3.0 を入れ直せませんでした。' }
    Write-WcLog "`n手順 5 は終わりです。"
}
```

- **見る所**: 最後に「手順 5 は終わりです。」と出る。E の後に「ファイルが残る」のような文や、`PATH` の知らせが出ていないかも見ます。
- H（通った / 断られた / 飛ばした）:
- E（通った / 断られた）:
- 気づいた文:

## 手順 6: 利用者ごとの areka を管理者の端末から扱い、全員向けも入れる（管理者の端末）

確かめる動きは F と、G の前半です。F は `0x8a15007d` で断られる見込みです。断られたら、その文がマニュアルに載せる材料になります。

```powershell
& {
    $before = Read-WcRecord
    Start-WcStep '手順 6: 利用者ごとを管理者の端末から・両方を入れる' $true
    if ((Get-WcUser) -ne $WcOld -or (Get-WcMachine)) { throw '止めました: 始めの状態が「利用者ごと・0.3.0 だけ」ではありません。' }
    if ([version]$before.Newest -gt [version]$WcOld) { Invoke-Wc 'F-1: 管理者の端末から上げ直す' @('upgrade', $WcId) }
    Invoke-Wc 'F-2: 管理者の端末から外す' @('uninstall', $WcId)
    if (-not (Get-WcUser)) { Write-WcLog '利用者ごとの areka が外れたので、G は「外してから全員向けを入れる」形だけを確かめます。' }
    Invoke-Wc 'G-1: 全員向けを入れる' @('install', $WcId, '--version', $WcOld, '--scope', 'machine')
    Invoke-Wc 'G-2: winget の一覧' @('list', $WcId)
    Write-WcLog "`n手順 6 は終わりです。"
}
```

- **見る所**: F-2 の終了コードと文。G-1 の後の「今の状態」で両方に版が出るか。両方なら「areka と打つと動く物」の先頭がどちらか。
- F（断られた / 通った）と、出た文:
- G の前半（両方が入った / 全員向けは入らなかった / 利用者ごとは先に外れた）:

## 手順 7: 利用者ごとの areka だけを外す（普通の端末）

確かめる動きは G の後半です。両方が入っているときは、`--scope` を付けずに外すと、どちらが外れるかを見ます。利用者ごとの areka が残ったら、`--scope user` を付けて外します。

Windows の確認が出たら「はい」を選び、出たことを下に書いてください。

```powershell
& {
    Start-WcStep '手順 7: 利用者ごとだけを外す' $false
    if ((Get-WcUser) -and (Get-WcMachine)) { Invoke-Wc 'G-3: 両方が入っているときに外す（--scope なし）' @('uninstall', $WcId) }
    if (Get-WcUser) { Invoke-Wc 'G-4: 利用者ごとを外す（--scope user）' @('uninstall', $WcId, '--scope', 'user') }
    if (Get-WcUser) { throw '止めました: 利用者ごとの areka を外せませんでした。' }
    Write-WcLog "`n手順 7 は終わりです。"
}
```

- **見る所**: 最後に「手順 7 は終わりです。」と出る。G-3 の後の「今の状態」で、どちらが「なし」になったか。全員向けが外れていても、手順 8 で戻ります。
- G の後半（利用者ごとが外れた / 全員向けが外れた / 断られた / G-3 は出なかった）:
- Windows の確認が出たか:

## 手順 8: 全員向けの 0.3.0 に戻す（管理者の端末）

手順 2 で控えた入れ方と版に戻します。もう戻っていれば、何も変えません。

```powershell
& {
    $before = Read-WcRecord
    Start-WcStep '手順 8: 元に戻す' $true
    if (Get-WcUser) { throw '止めました: 利用者ごとの areka が残っています。' }
    if ((Get-WcMachine) -and (Get-WcMachine) -ne $before.Machine) { Invoke-Wc '戻す: 控えと違う版を外す' @('uninstall', $WcId, '--scope', 'machine') }
    if (-not (Get-WcMachine)) { Invoke-Wc '戻す: 控えた版を入れる' @('install', $WcId, '--version', $before.Machine, '--scope', 'machine') }
    if ((Get-WcMachine) -ne $before.Machine) { throw '止めました: 控えた版に戻せませんでした。' }
    Write-WcLog "`n手順 8 は終わりです。全員向け・$(Get-WcMachine) に戻りました。"
}
```

- **見る所**: 最後に「全員向け・0.3.0 に戻りました。」と出る。
- 結果（○ / × / 出た文）:

## 手順 9: 元どおりかを確かめる（普通の端末）

入れ方と版・データ・`PATH` を、手順 2 の控えと比べます。次の 2 つは、違っていればこのコマンドが控えに戻します。

- 利用者ごとの `PATH` の areka の項目。ほかの項目も変わっていたら、触らずに知らせます。
- 0.0.2 が残した記憶のファイル（利用者ごとの winget のフォルダの中）。無くなっていたときだけ写しを戻します。

```powershell
& {
    $before = Read-WcRecord
    Start-WcStep '手順 9: 元どおりか' $false
    $bad = @()
    if ((Get-WcUser) -or (Get-WcMachine) -ne $before.Machine) { $bad += '入れ方か版が控えと違います。' }

    $backup = "$WcDir\backup-package"
    if (Test-Path -LiteralPath $backup) {
        foreach ($file in Get-ChildItem -LiteralPath $backup -Recurse -Force -File) {
            $target = $WcUserPackage + $file.FullName.Substring($backup.Length)
            if (-not (Test-Path -LiteralPath $target)) {
                $null = New-Item -ItemType Directory -Force (Split-Path $target)
                Copy-Item -LiteralPath $file.FullName -Destination $target
                Write-WcLog "戻しました: $target"
            }
        }
    }
    if ((@(Get-WcHash $backup) -join "`n") -cne (@(Get-WcHash $WcUserPackage) -join "`n")) { $bad += '利用者ごとの winget のフォルダの中身が控えと違います。' }

    $now = Get-WcRawPath User
    if ($now -cne $before.UserPath) {
        $others = { param($path) ($path -split ';' | Where-Object { $_ -and $_ -notlike '*Areka.Areka.Portable*' }) -join ';' }
        if ((& $others $now) -ceq (& $others $before.UserPath)) {
            Set-ItemProperty HKCU:\Environment -Name Path -Value $before.UserPath -Type ExpandString
            Write-WcLog '利用者ごとの PATH の areka の項目を、控えに戻しました。'
        } else { $bad += '利用者ごとの PATH の、areka でない項目が控えと違います。触っていません。' }
    }
    $sorted = { param($path) ($path -split ';' | Where-Object { $_ } | Sort-Object) -join ';' }
    if ((& $sorted (Get-WcRawPath Machine)) -cne (& $sorted $before.MachinePath)) { $bad += '全員向けの PATH の項目が控えと違います。触っていません。' }

    $old = @(Get-WcHash "$WcDir\backup-data")
    $new = @(Get-WcHash $WcData)
    $changed = @($old | Where-Object { $_ -cnotin $new }) + @($new | Where-Object { $_ -cnotin $old })
    if ($changed) { $bad += "データが控えと違います（下の「データが控えと違うとき」へ）: $($changed -join ' , ')" }

    if ($bad) { $bad | ForEach-Object { Write-WcLog "違い: $_" }; throw '止めました: 控えと違う所があります。上の「違い」を伝えてください。' }
    Write-WcLog "`n全部終わりました。入れ方・版・データ・PATH は、始める前と同じです。"
}
```

- **見る所**: 最後に「全部終わりました。入れ方・版・データ・PATH は、始める前と同じです。」と出る。
- 結果（○ / × / 出た文）:

入れ直した日付と、全員向けの `PATH` の中の並び順は、元と変わることがあります。

## 終わったら

「winget の確かめが終わった」とチャットで伝えてください。Windows の確認が出たかどうかも書いてください。残りは記録のファイル `log.txt` を Claude が読みます。端末は 2 つとも閉じてかまいません。

写しのフォルダは、Claude が結果を読み終えて「消してよい」と伝えるまで残してください。

## データが控えと違うとき

手順 9 で「データが控えと違います」と出たときだけ使います。確かめの間に areka を自分で起動していたなら、その分の違いなので、戻さなくてかまいません。

覚えが無ければ、winget の areka が動いていないことを見てから、**普通の端末**に次を貼ります。今のデータは消さずに `C:\Users\maz-o\AppData\Local\areka.winget-check` へ名前を変えて残し、写しを元の場所へ戻します。

```powershell
& {
    Start-WcStep 'データを写しから戻す' $false
    $aside = "$WcData.winget-check"
    if (Get-Process areka* | Where-Object Path -Like '*\WinGet\Packages\Areka*') { throw '止めました: winget の areka が動いています。終わらせてから貼り直してください。' }
    if (-not (Test-Path -LiteralPath "$WcDir\backup-data")) { throw '止めました: 写しがありません。' }
    if (Test-Path -LiteralPath $aside) { throw "止めました: $aside が既に在ります。" }
    if (Test-Path -LiteralPath $WcData) { Move-Item -LiteralPath $WcData -Destination $aside }
    Copy-Item -LiteralPath "$WcDir\backup-data" -Destination $WcData -Recurse -Force
    if ((@(Get-WcHash $WcData) -join "`n") -cne (@(Get-WcHash "$WcDir\backup-data") -join "`n")) { throw '止めました: 戻した物が写しと一致しません。' }
    Write-WcLog 'データを写しから戻しました。'
}
```

- **見る所**: 「データを写しから戻しました。」と出る。その後、手順 9 をもう一度貼る。
- 結果（○ / × / 出た文）:

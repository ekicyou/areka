# Requirements Document

## Project Description (Input)

**誰の何が困っているか**: areka を Microsoft Store で配りたい開発者。areka を MSIX に包む手段が無く、ストアへ出す `.msixupload` も、手元で入れて確かめる自己署名の `.msix` も作れない。

**今の状態**: 配布物は `tools/package.ps1` が作る zip（x64・ARM64）だけ。マニフェスト（AppxManifest）はリポジトリに無く、署名の手段も無い。要る Windows App Runtime の版は `crates/areka-reactor/src/api.rs` の `REQUIRED_RUNTIME` に 1 か所で書いてある。

**何を変えるか**: スクリプト 1 つで、zip と同じ exe を入れた x64 と ARM64 の `.msix`、その束（`.msixbundle`）、ストア提出用の `.msixupload` を作れるようにする。パッケージの版は areka の版から、要る Windows App Runtime の版は `REQUIRED_RUNTIME` から作る。手元の確かめ（自己署名・入れる・外す・Windows Sandbox での起動・WACK）もスクリプトにする。

> 起票: 2026-12-16 `/kiro-discovery`（MSIX 版とストア公開の 4 本の 3 本目・版 v0.4.1）。元の記述は同じフォルダの `brief.md`。要件生成: 2026-12-23（文書だけのウェーブ・Linux の環境。Windows でのビルド・包み・WACK はここでは確かめていない）。

## Introduction

本仕様は、areka の MSIX 版のパッケージを作る手段と、それを開発者の手元で確かめる手段を用意する。zip 版の作り方と中身は変えない。

要件を書くときにコードで確かめた事実（設計で引き直す）:

- `tools/package.ps1` は `target/package/stage-{arch}/` に中身を組み、zip にして中身を判定し、全部の段が通ったときだけ完成品の名前にする。終了コードは 0＝成功・1＝段の失敗・2＝起動確認の否・3＝引数の不正か前提の欠け。
- 本体と中継は CPU 種別ごと、補助 exe は x86・x64・arm64 の 3 つをどちらの zip にも入れる。同梱のゴーストは `ghost/emo2` と、`BUNDLE_PASTA` が真のとき（今は真）の `ghost/pasta-in-windows` の 2 つ。`brief.md` は `ghost/emo2` だけを挙げているが、zip の今の中身に合わせる。
- 中身の判定は、必須の項目・許可の並び・実行ファイルの機械種別・VC++ のランタイムの DLL を取り込まないことなどの 8 つ。判定の関数は `-SelfTest` で検査でき、`tools/test-all.ps1` の段 `package check` がこれを呼ぶ。
- areka の版は `tools/tool-common.ps1` の `Get-ArekaVersion` が読む。`0.4.1-rc.1` のような接尾辞つきも受け付ける。
- `REQUIRED_RUNTIME` は `2.6.4.0`。フレームワークの名は `runtime_check.rs` の `FRAMEWORK_FAMILY`（`Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe`）。`.ps1` と `.yml` に `REQUIRED_RUNTIME` を読む所は無い。
- アイコンの絵は `crates/areka/icon/` に在る（原画 `app.png` は 1024×1024、寸法ごとの `app-16.png`〜`app-256.png`）。`tools/app-icon.ps1` が作るのは `app.ico`・`tray.ico`・`icons.res` だけで、MSIX 用の絵は作らない。
- areka が対応する OS は Windows 11 以降の 64 ビット版（winget のマニフェストの `MinimumOSVersion` は `10.0.22000.0`）。

## Boundary Context

- **In scope**: マニフェストの雛形と値の差し替え／x64 と ARM64 の `.msix`・`.msixbundle`・`.msixupload` の作成／版の変換／`REQUIRED_RUNTIME` を読む口／MSIX 用のアイコンの絵／MSIX の中身の検査と、判定の自動テスト／手元の確かめのスクリプト（自己署名・入れる・外す・Windows Sandbox・WACK）／パッケージ化の手順の文書。
- **Out of scope**: アプリの中で package identity を扱うこと（`msix-app-identity`）／通知を読むこと（`msix-notification-listener`）／GitHub Actions のワークフロー・ストアへの提出・掲載情報・申請の文（`msix-store-release`）／コード署名の証明書と zip の exe への署名（`release-code-signing`）／winget-pkgs への MSIX 版の登録（しない）／Windows App SDK を包みに含める形（self-contained）／Visual Studio のパッケージのプロジェクト（`.wapproj`）／WACK を CI で回すこと。
- **変えないもの**: zip の名前・中身・SHA256・起動確認の判定／zip だけを作る今の呼び方（`tools/package.ps1 -Arch all`）の結果／`Cargo.toml` の版・タグ・アプリに出る版の書き方。
- **Adjacent expectations**:
  - `msix-app-identity` は、本仕様のマニフェストが宣言する 2 つの別名（`areka.exe`・`areka-mcp-bridge.exe`）を前提に、アプリ側の動き（記憶の置き場・読み取り専用の入れ先・中継のパス）を持つ。2 本は並べて進められる。実機の通しの確かめは両方が揃ってから行う。
  - `msix-notification-listener` は、本仕様のマニフェストが宣言する通知の権限を使う。
  - `msix-store-release` は、本仕様のスクリプトを CI から呼び、Partner Center の Identity の値を渡す。`REQUIRED_RUNTIME` も本仕様の口から読む。
- **開発者の手で行う作業**（スクリプトはその手前で止まり、手順の文書のチェックリストで示す）: 自己署名の証明書を `LocalMachine\TrustedPeople` へ入れる（管理者権限）／WACK を回す（管理者の対話のセッション）／Windows Sandbox を有効にする（管理者権限）／Partner Center で予約した Identity の値を渡す。

## 仮置きの決めと、要件討議の議題

`brief.md` から決まらない点は、下の仮置きで要件を書いた。答えで変わる条項を併記する。

- **議題 ⑴ MSIX をいつ作るか** → 仮置き＝**指定したときだけ作る**。今の呼び方のままなら zip だけを作り、Windows SDK が無い機械でも今どおり動く。影響: 要件 1.1・1.7。
- **議題 ⑵ Identity の値を渡さないときの動き** → 仮置き＝**手元用の値で、`.msixupload` を含む全部を作る**。PR のビルドの確かめ（`msix-store-release`）がストアの値なしで通る。手元用の値で作った `.msixupload` は提出できないので、ファイル名と印字で見分けられるようにする。影響: 要件 3.2・3.5。
- **議題 ⑶ CPU 種別を 1 つだけ指定したとき** → 仮置き＝**その `.msix` だけを作り、束と `.msixupload` は両方の CPU 種別を指定したときだけ作る**。手元の確かめで毎回 2 つ分をビルドしなくて済む。影響: 要件 1.2・1.3。
- **議題 ⑷ 接尾辞つきの版（`0.4.1-rc.1`）** → 仮置き＝**MSIX を作らずに断る**。接尾辞を捨てると、正式版と同じ `0.4.1.0` になり、中身の違う 2 つが同じ版を名乗る。影響: 要件 4.4。
- **議題 ⑸ 対応する OS の下限** → 仮置き＝**`10.0.22000.0`**（Windows 11 の最初の版・winget のマニフェストと同じ）。影響: 要件 2.6。
- **議題 ⑹ 包みが名乗る言語** → 仮置き＝**日本語（`ja-JP`）だけ**。同梱のゴーストと説明書が日本語のため。ストアの対応言語の表示に効く見込みなので、英語の掲載情報を出す `msix-store-release` と合わせて決める。影響: 要件 2.7。
- **議題 ⑺ 依存のフレームワークの `.msix` の用意** → 仮置き＝**開発者が用意した置き場を渡す。スクリプトは取り寄せない**。取り寄せ元は手順の文書に書く。影響: 要件 7.4・8.3・10.1。
- **議題 ⑻ Windows Sandbox での合格の条件** → 仮置き＝**ゴーストの窓が開く・トークが始まる・SHIORI の接続の失敗が無い**の 3 つ（zip の起動確認の主な観点と同じ）。Sandbox で GPU の描画が動くか、記録を外へ出せるかは実機で測る。影響: 要件 8.2。
- **議題 ⑼ 入れ直しと、外したときの記憶** → 仮置き＝**同じ版の作り直しも 1 回の操作で入れ直せるようにし、記憶が消える操作では、先にそのことを印字する**。版が変わらないまま中身を直して入れ直すことが、手元の確かめでは多い。影響: 要件 7.5・7.7。

`brief.md` で決まっていて議題にしない点: Windows App Runtime は依存として宣言し、包みに含めない／`Microsoft.VCLibs.140.00.UWPDesktop` を宣言する／ビルドの設定（`+crt-static`）は変えない／ストアへ出す物には署名しない。

## Requirements

以下の「包みスクリプト」は MSIX を作るスクリプト、「手元の確かめのスクリプト」は署名・入れる・外す・Windows Sandbox・WACK のスクリプトを指す。1 つのファイルにするか分けるかは設計で決める。

### Requirement 1: スクリプト 1 つで MSIX 一式を作る

**Objective:** As a areka を配る開発者, I want 1 回の実行で x64 と ARM64 の `.msix`・束・ストア提出用のファイルができること, so that Visual Studio を開かずに、手元でも CI でも同じ手順で MSIX 版を作れる

#### Acceptance Criteria

1. When 開発者が MSIX を作る指定を付けずに `tools/package.ps1` を実行する, the 包みスクリプト shall 今と同じ zip と SHA256 だけを作り、MSIX のための道具（Windows SDK）が無くても止まらない（議題 ⑴）。
2. When 開発者が両方の CPU 種別で MSIX を作る指定をする, the 包みスクリプト shall 1 回の実行で、x64 の `.msix`・ARM64 の `.msix`・両方を入れた `.msixbundle`・その束を入れた `.msixupload` を作る。
3. When 開発者が CPU 種別を 1 つだけ指定して MSIX を作る, the 包みスクリプト shall その CPU 種別の `.msix` だけを作り、束と `.msixupload` を作らなかったことを印字する（議題 ⑶）。
4. The 包みスクリプト shall 同じ実行で作った zip と `.msix` に、バイトの同じ exe を入れる。
5. The 包みスクリプト shall 作る途中の物と完成品を、ワークツリーの `target\` の下だけに置き、git が追跡するファイルを変えない。
6. The 包みスクリプト shall 完成品のファイル名に areka の版を入れ、`.msix` のファイル名には CPU 種別も入れる。
7. If MSIX を作る指定があり、要る道具が見つからない, then the 包みスクリプト shall ビルドを始める前に終了コード 3 で止まり、足りない道具の名前と入れ方を印字する。
8. If 途中の段が失敗する, then the 包みスクリプト shall 失敗した段の名前を印字して 0 以外の終了コードで終わり、その実行で作る MSIX の完成品を 1 つも残さない（前の実行の同じ名前の物も残さない）。
9. The 包みスクリプト shall 窓を出さず、問いかけもせずに最後まで走る。
10. The 包みスクリプト shall ストアへ出す `.msixupload` と、その中の束と `.msix` に署名しない。

### Requirement 2: マニフェストの内容

**Objective:** As a MSIX 版の利用者, I want areka が正しい名前とアイコンで入り、コマンドで呼べ、要る部品が自動で入ること, so that 入れてすぐに使える

#### Acceptance Criteria

1. The MSIX パッケージ shall 表示名を `areka`（すべて小文字）とする。
2. When 利用者が MSIX 版を入れる, the MSIX パッケージ shall スタートメニューに areka の項目を 1 つだけ出す（中継の `areka-mcp-bridge.exe` の項目は出さない）。
3. When 利用者が MSIX 版を入れた後に `areka.exe` または `areka-mcp-bridge.exe` をコマンドの名前で起動する, the MSIX パッケージ shall それぞれ包みの中の同じ名前の exe を起動する。
4. The MSIX パッケージ shall 宣言する権限を、完全信頼での実行（`runFullTrust`）と通知の読み取り（`userNotificationListener`）の 2 つだけにする（制限付きの権限は `runFullTrust` だけ）。
5. The MSIX パッケージ shall 依存するフレームワークとして Windows App Runtime と `Microsoft.VCLibs.140.00.UWPDesktop` を宣言し、どちらの中身も包みに含めない。Windows App Runtime の Main・Singleton・DDLM のパッケージは宣言しない。
6. The MSIX パッケージ shall 入れられる OS の下限を `10.0.22000.0` とする（議題 ⑸）。
7. The MSIX パッケージ shall 対応する言語を `ja-JP` だけとする（議題 ⑹）。
8. The 包みスクリプト shall x64 と ARM64 のマニフェストを、CPU 種別（`ProcessorArchitecture`）以外は同じ内容にする。

### Requirement 3: Identity の値の差し替え

**Objective:** As a areka を配る開発者, I want 手元用とストア用の Identity を実行のときに選べること, so that 同じ雛形から両方を作れ、Partner Center の値をリポジトリに書かずに済む

#### Acceptance Criteria

1. When 開発者または CI が Name・Publisher・PublisherDisplayName の 3 つを引数か環境変数で渡す, the 包みスクリプト shall 渡された値をそのままマニフェストに入れる。
2. When 3 つとも渡されない, the 包みスクリプト shall 手元用の値で作り、手元用で作ったことと、その `.msixupload` は提出できないことを印字する（議題 ⑵）。
3. If 3 つのうち一部だけが渡される, then the 包みスクリプト shall 何も作らずに終了コード 3 で止まり、足りない値の名前を印字する。
4. If 渡された値が MSIX の決まり（使える文字・長さ・Publisher の形）に合わない, then the 包みスクリプト shall ビルドを始める前に終了コード 3 で止まり、合わない値の名前を印字する。
5. The 包みスクリプト shall 手元用の値で作った物とストア用の値で作った物を、ファイル名で見分けられるようにする。
6. The リポジトリ shall Partner Center の Identity の値を、追跡するどのファイルにも持たない。

### Requirement 4: パッケージの版

**Objective:** As a areka を配る開発者, I want パッケージの版が areka の版から自動で決まること, so that 版を 2 か所で管理せず、ストアが断ったときも 1 か所の変更で済む

#### Acceptance Criteria

1. When 包みスクリプトが areka の版 `X.Y.Z` を読む, the 包みスクリプト shall パッケージの版を `X.Y.Z.0` とする（例: `0.4.1` → `0.4.1.0`）。
2. The 包みスクリプト shall 2 つの `.msix` と束に同じパッケージの版を付ける。
3. The 版の変換 shall リポジトリの中の 1 か所だけにあり、ストアが `0.4.1.0` を断ったときは、そこだけを変えれば `(X+1).Y.Z.0`（例: `1.4.1.0`）になる。
4. If areka の版に接尾辞（例: `-rc.1`）が付いている、または数字のどれかが 65535 を超える, then the 包みスクリプト shall MSIX を作らずに終了コード 3 で止まり、版と理由を印字する（議題 ⑷）。
5. The 包みスクリプト shall パッケージの版の決め方にかかわらず、`Cargo.toml`・zip の名前・`BUILD-INFO.txt`・アプリに出る版を areka の版のままにする。

### Requirement 5: 要る Windows App Runtime の版を 1 か所から読む

**Objective:** As a areka を保守する開発者, I want 要る Windows App Runtime の版を `REQUIRED_RUNTIME` だけで決められること, so that 版を上げたときに、マニフェスト・CI・テストが食い違わない

#### Acceptance Criteria

1. When 包みスクリプトがマニフェストを作る, the 包みスクリプト shall Windows App Runtime の依存の最低の版を `REQUIRED_RUNTIME` の値にする（今の値なら `2.6.4.0`）。
2. When 開発者が `REQUIRED_RUNTIME` の値だけを変えて作り直す, the 包みスクリプト shall 他のファイルを直さなくても新しい値をマニフェストに入れる。
3. The 版を読む口 shall CI（`msix-store-release`）とテストが、MSIX を作らずに `REQUIRED_RUNTIME` の値を得られるようにする。
4. The 包みスクリプト shall マニフェストが宣言する Windows App Runtime の名前を、areka が起動時に探すフレームワークの名前と一致させ、食い違えば自動テストで失敗させる。
5. If `REQUIRED_RUNTIME` の値を読めない, then the 包みスクリプト shall 推測した値を使わず、ビルドを始める前に 0 以外の終了コードで止まり、読めなかったことを印字する。

### Requirement 6: MSIX の中身とその検査

**Objective:** As a areka を配る開発者, I want 作った MSIX の中身が毎回検査されること, so that 要る物の欠けや余計な物の混入を、ストアへ出す前に見つけられる

#### Acceptance Criteria

1. The MSIX パッケージ shall 同じ CPU 種別の zip に入るファイルを全部入れ、それに加えるのはマニフェスト・アイコンの絵・包みの道具が作る管理用のファイルだけとする。
2. The 包みスクリプト shall アイコンの絵を、リポジトリにある今のアプリのアイコン（`crates/areka/icon/` の `app`）から作った物にする。
3. When 包みスクリプトが `.msix` を作る, the 包みスクリプト shall できた `.msix` を読み戻し、必須のファイルが揃うこと・許可の並びに無いファイルが無いこと・実行ファイルの機械種別が合うこと・exe が VC++ のランタイムの DLL を取り込まないことを確かめる。
4. When 包みスクリプトが `.msix` を読み戻す, the 包みスクリプト shall マニフェストの Identity・版・CPU 種別・依存の版・権限・別名が要件 2〜5 のとおりであること、マニフェストが指すファイルが全部在ることを確かめる。
5. When 包みスクリプトが束と `.msixupload` を作る, the 包みスクリプト shall 束に x64 と ARM64 の `.msix` が 1 つずつ入り、`.msixupload` にその束が入っていることを確かめる。
6. If 検査のどれかが否になる, then the 包みスクリプト shall 否になった項目を全部印字し、要件 1.8 のとおり完成品を残さずに終わる。
7. The 自動テスト shall 版の変換・マニフェストの値の差し替え・Identity の値の検査・中身の検査の合否を、ビルド・Windows SDK・管理者権限・ネットワークなしで確かめ、全体テスト（`tools/test-all.ps1`）の中で走る。

### Requirement 7: 手元で署名し、入れ、外す

**Objective:** As a MSIX 版を確かめる開発者, I want 自己署名・入れる・外すをスクリプトで行えること, so that ストアへ出す前に、自分のパソコンで MSIX 版の動きを確かめられる

#### Acceptance Criteria

1. When 開発者が手元用の署名を頼む, the 手元の確かめのスクリプト shall マニフェストの Publisher と一致する自己署名の証明書を用意し（既に使える物が在ればそれを使う）、手元用の `.msix` または束に署名する。
2. If 証明書がこのパソコンで信頼されていない, then the 手元の確かめのスクリプト shall 入れる前に止まり、開発者が管理者権限で行う操作を、そのまま実行できるコマンドで印字する（自分では管理者権限を求めない）。
3. When 開発者が署名済みの物を入れるよう頼む, the 手元の確かめのスクリプト shall それを今の利用者に入れ、入ったパッケージの名前と版を印字する。
4. Where 開発者が依存のフレームワークの `.msix` の置き場を渡す, the 手元の確かめのスクリプト shall それらを一緒に入れる（議題 ⑺）。
5. When 開発者が、入っている物と同じ版で中身の違う物を入れるよう頼む, the 手元の確かめのスクリプト shall 1 回の操作で新しい中身に入れ替える。入れ替えで記憶が消えるときは、消す前にそのことを印字する（議題 ⑼）。
6. If 依存のフレームワークが無い、またはその版が足りないために入れられない, then the 手元の確かめのスクリプト shall 足りないフレームワークの名前と要る版を印字し、0 以外の終了コードで終わる。
7. When 開発者が外すよう頼む, the 手元の確かめのスクリプト shall MSIX 版の記憶も消えることを印字してから、手元用のパッケージだけを外す。ストアから入れた areka・zip 版・フレームワークには触らない（議題 ⑼）。
8. When 開発者が証明書の片付けを頼む, the 手元の確かめのスクリプト shall 自分が作った証明書だけを消し、管理者権限が要る分はそのコマンドを印字する。
9. The 手元の確かめのスクリプト shall 証明書の秘密の鍵を、git が追跡する場所にも配布物にも置かず、ファイルに書き出すときはワークツリーの `target\` の下だけに置く。

### Requirement 8: Windows Sandbox での起動の確かめ

**Objective:** As a MSIX 版を確かめる開発者, I want 何も入っていない Windows で MSIX 版が起動するかを確かめられること, so that 自分のパソコンに元から在る部品のおかげで動いているだけ、という見落としを防げる

#### Acceptance Criteria

1. When 開発者が Sandbox での確かめを頼む, the 手元の確かめのスクリプト shall Windows Sandbox を開き、その中で証明書の信頼・依存のフレームワーク・署名済みの物を入れ、areka を起動するところまでを、開発者が中で操作しなくても進める。
2. When Sandbox の中で areka が起動する, the 手元の確かめのスクリプト shall ゴーストの窓が開いたこと・トークが始まったこと・SHIORI の接続の失敗が無いことを判定し、合否と記録を Sandbox の外の `target\` の下に残す（議題 ⑻）。
3. If 依存のフレームワークの `.msix` の置き場が渡されていない、または要るファイルが無い, then the 手元の確かめのスクリプト shall Sandbox を開く前に終了コード 3 で止まり、足りない物を印字する（議題 ⑺）。
4. If Windows Sandbox が有効でない, then the 手元の確かめのスクリプト shall 終了コード 3 で止まり、有効にする手順を印字する。
5. If 決めた時間のうちに判定の結果が返らない, then the 手元の確かめのスクリプト shall 不合格として終わり、どの段まで進んだかを印字する。
6. The 手元の確かめのスクリプト shall Sandbox から書き込める外のフォルダを、結果を受け取る 1 つだけにする。

### Requirement 9: WACK の実行と結果の読み取り

**Objective:** As a ストアへ出す前の開発者, I want WACK（Windows App Certification Kit）を回して結果を短く読めること, so that ストアの認定で落ちそうな点を、出す前に知ることができる

#### Acceptance Criteria

1. When 開発者が管理者の対話のセッションで WACK を頼む, the 手元の確かめのスクリプト shall 指定した `.msix` または束に WACK を実行し、結果の報告書を `target\` の下に残す。
2. When WACK が終わる, the 手元の確かめのスクリプト shall 報告書を読み、全体の合否と、不合格と警告の項目の名前・理由を印字する。
3. If 全体の結果が不合格である、または報告書を読めない, then the 手元の確かめのスクリプト shall 0 以外の終了コードで終わる。
4. If 管理者権限が無い、または WACK が入っていない, then the 手元の確かめのスクリプト shall WACK を回さずに終了コード 3 で止まり、要る操作を印字する。
5. The 手順の文書 shall WACK は手元の目安で、合否を決めるのはストアの認定であることを書く。

### Requirement 10: パッケージ化の手順の文書

**Objective:** As a MSIX 版を作る開発者, I want 作り方・確かめ方・自分の手で行う作業が 1 つの文書にあること, so that 経緯を知らなくても、文書だけを読んで作って確かめられる

#### Acceptance Criteria

1. The 手順の文書 shall `doc/` の 1 つの文書に、要る道具と入れ方・MSIX の作り方・手元用とストア用の Identity の渡し方・署名から外すまでの手順・Sandbox と WACK の回し方・依存のフレームワークの `.msix` の取り寄せ元を書く。
2. The 手順の文書 shall 開発者の手で行う作業（Boundary Context に挙げた 4 つ）を、チェックリストの形で、実行するコマンドか画面の操作と一緒に示す。
3. The 手順の文書 shall ストアが版 `0.4.1.0` を断ったときに変える 1 か所と、変えた後の版の例を書く。
4. The 手順の文書 shall 手元で入れた MSIX 版を外すと記憶も消えること、手元用とストア用は別のアプリとして入ることを書く。
5. The スクリプト shall 引数・作る物・置き場・終了コードを、`Get-Help` で読める説明に書く。

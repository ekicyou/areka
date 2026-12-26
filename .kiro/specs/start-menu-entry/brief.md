# Brief: start-menu-entry

> 起票: 2026-12-12。配布と公開の列の 1 本。区分 A・版に縛らない。

## Problem
winget の portable と配布 zip は、スタートメニューに何も作らない。winget で入れた利用者は、新しいターミナルで `areka` と打つか、深い所にある入れ先のフォルダ（`%LOCALAPPDATA%\Microsoft\WinGet\Packages\Areka.Areka.Portable_Microsoft.Winget.Source_8wekyb3d8bbwe\`）から開くしかない。ふつうの利用者は、入れた後の起動のしかたが分からない。

## Current State
- スタートメニューの項目の正体は、利用者の「プログラム」フォルダ（`FOLDERID_Programs`＝ふつうは `%APPDATA%\Microsoft\Windows\Start Menu\Programs\`）に置くショートカット（`.lnk`）。管理者の権限もインストーラーも要らない。areka に `.lnk` を作る道は無い。
- 右クリックメニューの枠は `crates/areka/src/menu/mod.rs` の `Frame`、並びとまとめの見出しと区切り線は `menu/layout.rs` の `SECTIONS`、アイコンは `menu/icons.rs`、名前は `menu/captions.rs` の `FRAME_CAPTIONS`。枠ごとに `menu/*_frame.rs` が供給関数を登記し、項目の `checked` でチェックも付けられる。計画に足した項目は WinUI3 と Win32 の両方のメニューに並ぶ。
- 起動した exe の本当の場所は `areka_session::boot_config::exe_location()` が解く（winget の Links のリンク経由でも、入れ先の `areka.exe` を返す）。
- winget の入れ先のフォルダの名前に版は入らない＝上げ直しても同じパスに `areka.exe` が居る。
- アプリのアイコンは `areka.exe` に埋めてある（✅ `app-icon`）＝ショートカットに絵を別に渡さなくてよい。
- COM を呼ぶ短命のスレッドの前例は `crates/areka/src/roots/pick.rs`（`IFileOpenDialog`）。
- 正典（ukadoc）: スタートメニューへの登録に当たる SHIORI のリソース名もタグも無い。近いのは `\![create,shortcut]`（起動中のゴーストの起動用ショートカットをデスクトップに作る・`startup` を付けるとスタートアップのフォルダ・SSP 2.5.86）で、置き場が違う。台帳では `absent`。

## Desired Outcome
- 右クリックメニューに「スタートメニューに登録」が 1 つ出る。選ぶと、スタートメニューに `areka` が出て、そこから起動できる。登録済みのときはチェックが付き、もう 1 度選ぶと外れる。
- winget 版でも zip 版でも同じに使える。winget で上げ直した後も、同じ項目から起動できる。
- 利用者が選ばない限り、areka はスタートメニューに何も書かない。

## Approach
メニューの枠を 1 つ足し、選ばれたら利用者の「プログラム」フォルダへ `areka.lnk` を OS の口（`IShellLinkW`＋`IPersistFile`）で作る・消す。登録済みかどうかは areka の記憶に持たず、メニューを出すときに `areka.lnk` の指す先を読んで決める（利用者が手で消しても食い違わない）。

採らなかった案:
- **インストーラー版（名乗り `Areka.Areka`）**: 入れた時点で出て、外すと消えるのが利点。組み立て・CI・winget の初回の登録が要り、portable で入れた人には届かない。予約のまま残す。この spec の登録の口はインストーラー版が出ても使える。
- **初回の起動で黙って登録する**: zip はフォルダごと動かせるので、利用者の知らない所に壊れたショートカットが残る。
- **PowerShell の `WScript.Shell` を呼ぶ**: 子のプロセスが要り、環境によって止められる。

## Scope
- **In**: メニューの枠 1 つ（登録と解除・チェック）・`areka.lnk` を作る／読む／消す部品・指す先が今の `areka.exe` でないとき（zip を動かした・別の areka が登録した）の扱い・読み取りだけの起動（`--option readonly`）では書かないこと・失敗の記録と伝え方・`dist/README.txt` の行（登録のしかた・zip を動かした後の登録し直し・areka を外す前に解除すること）・winget の `InstallationNotes`（`dist/winget/` の 2 ロケール）と `README.md` の起動の文・決定論テストと実機の確かめ。
- **Out**: インストーラー版・デスクトップとスタートアップへのショートカット（`\![create,shortcut]`）・タスクバーへのピン留め・全員向け（`FOLDERID_CommonPrograms`・管理者の権限が要る）・ゴーストを選んで起こすショートカット。

## Boundary Candidates
- `.lnk` を作る／読む／消す部品（置き場のフォルダと exe のパスを引数で受ける・メニューを知らない）。
- メニューの枠と動作（今の状態を読んでチェックを決め、部品を呼ぶ）。
- 説明書と winget の案内の文。

## Out of Boundary
- メニューの表示（`areka-reactor`・`menu/win32.rs`）。
- 利用者ごとの置き場の決め方（`areka-user-data`）。
- winget の `uninstall` の後片付け（portable は外すときに areka を呼ばないので、areka からは消せない）。

## Upstream / Downstream
- **Upstream**: ✅ `app-icon`・✅ `popup-menu-minimal`・✅ `reactor-popup-menu`・✅ `user-data-root`。未着地の前提は無い。
- **Downstream**: 予約「インストーラー版」（自分で作るショートカットと二重にならない名前と置き場をそろえる）。`\![create,shortcut]` を作るときは `.lnk` の部品を使い回せる。

## Existing Spec Touchpoints
- **Extends**: 完了 `popup-menu-minimal`（メニューの枠）。
- **Adjacent**: `tasktray-icon`・`reactor-settings-window`（どちらも `menu/mod.rs`・`captions.rs`）・`release-code-signing`（`dist/README.txt` の「■ 既知の制限」）。

## Constraints
- 書く先は「プログラム」フォルダの `areka.lnk` の 1 つだけ。フォルダは作らない。パスは環境変数から組まず、OS に聞く（利用者が置き場を変えていることがある）。
- 同じ名前の `areka.lnk` が別の物を指すとき、解除で消してよいのは `areka.exe` を指す物だけ。
- 失敗は黙らない（`error!`）・メッセージボックスは使わない（伝えるならゴーストの台詞）。
- COM の口は束縛（`crates/tool-bindings/src/areka.txt`）から作る。`windows` クレートは足さない。
- テストは本物のスタートメニューに書かない。`.lnk` の部品は置き場を引数で受け、`target\` の下で往復を確かめる。
- 実機の確かめの罠: Claude のアプリが起こしたプロセスは、`%APPDATA%` の直下へ新しく作る物がアプリの箱の中へ回ることがある。本物のスタートメニューに出たかは、利用者の端末から起こした areka で確かめる。

## 起票の見積もり（main `1c603d70`）
- **触るファイル**: `crates/areka/src/menu/{mod.rs 484, captions.rs 346}`・新しい `menu/start_menu_frame.rs` とテスト・`.lnk` の部品（新しいファイル・`crates/areka/src/` の下）・枠の登記 1 行・枠の数と並びを固定した試験（`menu/mod_registry_tests.rs`・`menu/captions_tests.rs` ほか）・`crates/tool-bindings/src/areka.txt` と `crates/areka/src/bindings.rs`（生成物）・`dist/README.txt`（「■ 右クリックメニュー」「■ 入手のしかた」「■ 既知の制限」）・`README.md`・`dist/winget/` の 2 ロケール。
- **規模**: S（5〜8 タスク）。
- **先に要るもの**: 無し。
- **同じウェーブに置けない**: `tasktray-icon`・`reactor-settings-window`（`menu/mod.rs`・枠の数の試験）。ほかに `menu/mod.rs`・`captions.rs` を触る spec。
- **優先度の区分**: A。
- **要件定義のモデル**: Opus。
- **議題**（答えで作業が変わるものだけ）:
  1. 入口の場所: 右クリックメニューか、`reactor-settings-window` の設定の窓か。推し＝右クリックメニュー（Windows App Runtime の無い機械でも使え、設定の窓を待たない）。
  2. 指す先が今の `areka.exe` でないときの見せ方: 推し＝チェックを付けず、選ぶと今の `areka.exe` を指すように書き替える（起動のときに自動では直さない）。
  3. 初めて起動したときに、ゴーストの台詞などで登録を勧めるか。推し＝勧めない（説明書と winget の案内で伝える）。

> **2026-12-22 申し送り**: メニューの並び・見出し・アイコンは `popup-menu-redesign`（v0.4.0）が決める。この spec はその着地の後に始め、触る所を新しい並びで測り直す。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- メニューに足す項目は、`popup-menu-redesign` が決めた行の高さと余白をそのまま使う。この項目だけの余白や高さを作らない。

## 申し送り（popup-menu-redesign より・2026-12-23 着地）

- 並び・まとめの見出し・区切り線は `crates/areka/src/menu/layout.rs` の `SECTIONS` だけが決める。`Frame::ORDER` は無くなり、枠の一覧は `Frame::ALL` になった。枠を足すときは `Frame::ALL` と、`layout.rs` のちょうど 1 か所に書く。
- 固定の項目のアイコンは `menu/icons.rs` が持つ。枠を足すとアイコンの行も要る。
- 詳細は `completed/popup-menu-redesign/design.md` の「Revalidation Triggers」。

## 申し送り（`msix-app-identity` より・2026-12-24）

- `areka_session::package::is_msix()` が真なら、「スタートメニューに登録」の項目をメニューに出さない。MSIX 版は、OS がスタートメニューに載せるためである。
- 後に着地した側が、この条件と、MSIX 版・zip 版の 2 通りのテストを足す。
- 出どころ: `completed/msix-app-identity/design.md`「申し送り」。

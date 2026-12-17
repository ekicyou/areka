# Brief: version-info-menu

> 起票: 2026-12-13（`/kiro-discovery`）。windows-reactor の列。区分 A。
>
> 印の意味: **【決まり】**＝開発者が決めた。**【推す】**＝案で、要件の討議で決める。**【未確認】**＝まだ確かめていない。

## Problem
- **利用者**: 使っている areka の版を知りたい人（バグの報告・更新の確かめ）と、areka が使っているライブラリのライセンスを読みたい人。
- areka の画面には、版を見る所が無い。
- 第三者のライセンスの表示（`THIRD-PARTY-NOTICES.md`）は配布の zip に入っているが、areka からは開けない。winget で入れた人には、入れ先のフォルダが深くて見つけにくい。`.md` の関連付けが無い PC では、見つけても押して開かない見込み（【未確認】・`readme-viewer` の brief の Current State）。

## Current State
- **版**: 根の `Cargo.toml` の `[workspace.package]` の `version` が正本で、`/release` が上げる。`crates/areka` は `version.workspace = true` なので、`env!("CARGO_PKG_VERSION")` がリリースの版と一致する（前例: `crates/areka/src/panic_report.rs`）。`areka.exe` に版の資源（VERSIONINFO）は無い。
- **ライセンス**: `THIRD-PARTY-NOTICES.md`（4,253 行・約 167KB・`cargo about generate` の生成物）がリポジトリの根に在る。配布の zip に入るのは、`tools/package.ps1` が `$OUT_DIR` に置く `THIRD-PARTY-NOTICES.md`（`$script:Notices`）。本体は MIT（`LICENSE-MIT`）。
- **メニュー**: 枠は `crates/areka/src/menu/mod.rs` の `Frame`（14 種・並びは `Frame::ORDER`）、名前は `menu/captions.rs` の `FRAME_CAPTIONS`、区切り線の群は `menu/plan.rs` の `group_of`。「説明書」（`Frame::Readme`）は最上位の項目で、それだけで 1 つの群。サブメニュー（`ItemBody::Submenu`）は「ゴースト」「シェル」「バルーン」などが使っていて、子の `caption_resource` も照会される。計画に足した項目は WinUI3 と Win32 の両方のメニューに並ぶ。
- **reactor**: `areka-reactor` が描ける部品はメニューだけ（`PartDescription::Menu`）。窓を開く道はまだ無い。上流（`windows-reactor` 0.101.0）は、窓を先に宣言して `show_window` で開く口を持つ。上流を綴れるのは `reactor_thread/app.rs` だけ（番人 `lib_tests.rs` の `windows_reactor_is_spelled_only_in_app_rs`）。
- **Windows App Runtime の無い PC**: 右クリックメニューは Win32 のまま出て、先頭にランタイムの案内の項目が付く（`menu/runtime_guide.rs`）。
- **正典（ukadoc）**: SHIORI のリソース `inforootbutton.caption`（情報の名称・SSP）と `firststaffbutton.caption`（バージョン情報の名称・Materia／SSP／CROW）。台帳 `doc/ukadoc-coverage/ledger/shiori.toml` ではどちらも `vocabulary-only`・持ち主なし。語彙の表（`crates/areka-sylphya/src/vocab/shiori_resource.rs`）には在り、照会の許可表（`crates/areka-kanade/src/schedule/resources.rs` の `ALLOWED_RESOURCE_IDS`）には無い。第三者のライセンスに当たる名前は見つからなかった。
- **SSP**: 右クリックメニューの「情報」サブメニューに「SSPについて」（版・動作環境などを表示し、写して報告に使える）・「キャラクターについて」（ゴーストの readme）・「説明書」（SSP のヘルプ）などをまとめている（SSP のヘルプの「情報」の頁）。

## Desired Outcome
- 右クリックメニューに「情報」サブメニューがあり、その中に「説明書」と「バージョン情報」が並ぶ。最上位の項目の数は今から増えない。
- 「バージョン情報」を選ぶと、WinUI3 の窓が 1 つ開き、areka の版・本体のライセンス・サードパーティライセンスの全文が読める。
- 版はバイナリのリリースの版そのもので、版上げのときに手で直す所が増えない。
- ゴーストが `inforootbutton.caption`・`firststaffbutton.caption` を返せば、その名前で出る。
- `reactor-settings-window` が、ここで作った窓を開く口に乗れる。

## Approach
- **【決まり】画面は reactor で描く**。`areka-session` の `alert.rs`（OS の `TaskDialogIndirect`）では作らない。
- **【決まり】窓は 1 つ**: 上に版と本体のライセンス、下にサードパーティライセンスの全文（スクロール）。ライセンスを別の項目・別の窓に分けない。
- **【決まり】窓を開く口はこの spec で作る**: `areka-reactor` の公開の口に窓の部品を足す。呼び手（`crates/areka`）が題と文章を渡し、`areka-reactor` は描くだけで、版もライセンスも知らない。口の形は文章の窓に要る分だけにし、設定の窓のための口（値の受け渡し）は先回りして作らない。
- **【決まり】全文は exe に埋め込む**（`include_str!`）。隣のファイルを探さないので、winget・zip・開発中の組み立てのどれでも出て、`.md` の関連付けにも依らない。配布物の `THIRD-PARTY-NOTICES.md` は今のまま残す。
- **【決まり】版は `env!("CARGO_PKG_VERSION")`**。
- **【決まり】Windows App Runtime の無い PC**: 項目は Win32 のメニューにも並び、選ぶと今あるランタイムの案内を出す。代わりの画面は作らない（ランタイムを入れるまで版は見られない）。
- **【決まり】「説明書」を「情報」の中へ移す**: 動作・灰色の条件・`readmebutton.caption` は変えない。

採らなかった案:
- **OS のダイアログで版だけを出す**: reactor で描く決まりに反し、後で作り直しになる。
- **ライセンスを別の項目にして OS の既定のアプリで開く**: 関連付けに依り、配布物の名前も変えることになる。
- **`reactor-settings-window` の後に回す**: 値の読み書きと窓を開く道の初めてが 1 本に重なる。文章を見せるだけの窓を先に作る方が、口を確かめやすい。

## Scope
- **In**:
  - 「情報」サブメニューの枠と、「説明書」の移し替え・「バージョン情報」の項目。
  - SHIORI のリソース 2 名の照会（許可表・項目名の表）。
  - `areka-reactor` の窓を開く口と、文章の窓（題・見出し・長い文章のスクロール）。2 回目に選んだら、開いている窓を前へ出す。
  - 窓だけを閉じたときに areka とゴーストが動き続けること、窓を開いたまま areka を終われること。
  - Windows App Runtime の無い PC での案内。
  - `dist/README.txt` のメニューの説明・網羅台帳の 2 行・決定論テスト・実機の確かめ。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- メニューの枠と項目名（`crates/areka/src/menu/`・kanade の許可表）。
- 窓に出す文章（版・本体のライセンス・第三者のライセンスの全文）を組む純粋な関数（`crates/areka`）。
- 窓を開く・前へ出す・閉じる口（`areka-reactor`・後の窓も使う）。
- 文章の窓の描き方（`areka-reactor`）。

## Out of Boundary
- メニューのほかの整理: 置き場の 3 項目・位置初期化の 2 項目をサブメニューにまとめること。
- 設定の窓・値の受け渡し（`reactor-settings-window`）。
- 説明書を areka の窓で読むこと・Markdown を描くこと（`readme-viewer`）。ライセンスの全文は字のまま出す。
- 新しい版が出ているかの確かめ・areka 自身の更新。
- `areka.exe` の VERSIONINFO（エクスプローラーのプロパティに出る版）。
- 同梱のゴースト・バルーンの作者の表示（それぞれの説明書が持つ）。
- SSP の「AIグラフ」「使用頻度情報」「システム情報を提出」。

## Upstream / Downstream
- **Upstream**: ✅ `reactor-foundation`・✅ `reactor-popup-menu`。`tasktray-icon`（働きの依存ではなく、同じファイルを触る順）。
- **Downstream**: `reactor-settings-window`（窓を開く口に乗る）・`readme-viewer`・`backlog-viewer`・`script-impact-tiers` の同意の窓。

## Existing Spec Touchpoints
- **Extends**: 完了 `areka-P0-popup-menu-minimal`（枠と「説明書」）・完了 `reactor-foundation`（土台の公開の口）。
- **Adjacent**: `reactor-settings-window`・`tasktray-icon`・`start-menu-entry`（最上位にもう 1 枠を足す）・`readme-viewer`（「説明書」のつなぎ替え）・`popup-menu-shell-look`・`menu-thumbnail-preview`・`reactor-popup-menu-followup`。

## Constraints
- `areka-reactor` は描くことだけを持つ。ゴースト・SHIORI・版・ライセンスは知らない。
- 窓を開けないときは黙らない（記録を残す）。失敗を知らせるメッセージボックスは新しく作らない。
- 土台の窓への外からの閉じる知らせは「reactor のスレッドの外の見えている窓」へ回る（`reactor_thread/host.rs` の `close_target`）。この窓が自分で `WM_CLOSE` を受けたときは、この窓だけを閉じる。
- 依存は足さない。生成物 `THIRD-PARTY-NOTICES.md` は手で直さない。
- 画面の操作の確かめは排他テストの机で短く取り、一時フォルダは `target\` の下だけ。
- 日付の入った実機の答えは、後の窓の spec が読めるように測りの記録へ残す。

## 起票の見積もり（main `447f113b4`）
- **触るファイル**: `crates/areka-reactor/src/{api.rs 163, lib.rs, bridge.rs, ledger.rs, foundation.rs, lib_tests.rs 548}`・`reactor_thread/{app.rs, mod.rs}` と窓の新しいファイル・`crates/areka/src/menu/{mod.rs 484, captions.rs 346, plan.rs 163}` と新しい `info_frame.rs`・`menu/runtime_guide.rs`（案内を呼ぶ口）・枠の数と並びを固定したテスト（「説明書」の位置を見るテストを含む）・`crates/areka-kanade/src/schedule/resources.rs`・`doc/ukadoc-coverage/ledger/shiori.toml`・`dist/README.txt`。決め次第: `crates/areka-reactor/src/bindings.rs` と `crates/tool-bindings/src/areka-reactor.txt`（自前の束縛で窓を作るとき）。
- **規模**: S〜M（7〜11 タスク）。
- **先に要るもの**: `tasktray-icon`（同じファイル）。
- **同じウェーブに置けない**: `tasktray-icon`・`reactor-settings-window`・`start-menu-entry`・`menu-thumbnail-preview`・`popup-menu-shell-look`・`reactor-popup-menu-followup`・`readme-viewer`。
- **優先度の区分**: A。**要件定義のモデル**: Opus。
- **先に測ること**（【未確認】）: 約 167KB・4,253 行の文章を 1 つの部品に入れたときの、開くまでの時間とスクロール。重ければ、ライセンスごとの塊に分けて畳む。
- **議題**（答えで作業が変わるものだけ）:
  1. 窓の作り方: 上流の `ApplicationView::window`（綴りは `app.rs` の中に収まる見込み）か、メニューと同じ自前の束縛か。推し＝上流の口を先に試す。設計で決める。
  2. 埋め込む全文と配布物のずれ: リポジトリの根のファイルと、`package.ps1` が zip に入れるファイルの中身が同じかを確かめる。推し＝根のファイルを埋め込み、違いが出るなら組み立ての検査で止める。
  3. 版と一緒に出すもの: 推し＝版・CPU の種別・本体のライセンス・リポジトリの URL だけ。写せるように文字を選べる形にする。OS の版やランタイムの版までは出さない。
  4. 相方側（スコープ 1 以降）のメニュー: 推し＝今の「説明書」と同じで、どのキャラクターのメニューにも出す。

## 2026-12-18 棚卸57の再測定（main 94a0b0fa3）
- 前提の変化: `tasktray-icon`（PR#643）が着地した＝先頭になった。窓を開く道はまだ無く、`PartDescription` はメニューだけ＝この spec が最初の窓のまま。`tasktray-icon` は reactor から呼び手へ知らせる口（`api.rs` の `Notice`・`HiddenWindow`）を足した。窓が閉じたことを呼び手へ返すなら、この口に腕を足す形が先例になる。通知領域のアイコンの右クリックも同じメニュー（`menu/tray_open.rs` → `trigger::ask`）を開くので、「情報」はそこにも出る。
- 本文の古い所: 枠は 15 種（`resident-ghost-rotation` が「交代モード」の `Frame::GhostSwap` を足した）。Constraints の `reactor_thread/host.rs` の `close_target` はもう無い＝外からの `WM_CLOSE` は、土台の窓（`host.rs` の `host_window_proc`）とアイコンの受け窓（`receiver.rs`）が `notify_close_requested` で `Notice::CloseRequested` として呼び手へ回す。新しい窓が自分の `WM_CLOSE` で自分だけを閉じる決まりは変わらない。
- 触るファイル: `crates/areka-reactor/src/{api.rs(216), lib.rs(28), bridge.rs(63), ledger.rs(134), foundation.rs(345), lib_tests.rs(554)}`・`reactor_thread/{app.rs(111), mod.rs(570)}`＋窓の新しいファイル・`crates/areka/src/menu/{mod.rs(495), captions.rs(350), plan.rs(164), runtime_guide.rs(129)}`＋新しい `info_frame.rs`・枠の並びのテスト・`crates/areka-kanade/src/schedule/resources.rs`(324)・`doc/ukadoc-coverage/ledger/shiori.toml`・`dist/README.txt`。決め次第: `Notice` に腕を足すなら `crates/areka/src/reactor/icon_actions.rs`(176)、自前の束縛なら `areka-reactor/src/bindings.rs`（生成物）と `crates/tool-bindings/src/areka-reactor.txt`。`Cargo.lock` は使わない（依存を足さない・`windows-reactor` に機能の指定も無い）。
- 規模: 8〜12 タスク（`Notice` の腕の 1 を足した）。分割の案: なし。畳む候補: なし。
- 先に要るもの: 無し（先頭）。後ろに待つのは `reactor-settings-window`・`readme-viewer`（窓を開く口に乗る）。
- 同じウェーブに置けない相手: `reactor-settings-window`・`readme-viewer`・`start-menu-entry`・`ghost-material-metadata`（`menu/mod.rs`）・`shell-multi-compose`（`menu/captions.rs`）・`msix-app-identity`・`msix-package-build`（`areka-reactor` の `api.rs`・`reactor_thread/mod.rs`）・`menu-thumbnail-preview`・`popup-menu-shell-look`・`reactor-popup-menu-followup`。v0.4.0 の `other-ghost-talk`・`window-snap`・`shell-hover-animation`・`taskbar-thumbnail`・`scope-currentmonitor-property` とは重なり 0。`tasktray-ghost-icon` とは、新しいファイルを `crates/areka/src/reactor/` に置かない（`reactor/mod.rs` を触らない）なら重なり 0。
- 優先度の区分: A。要件定義のモデル: Opus（窓の口は `areka-reactor` の今の公開の口に足す形・知らせは `Notice` が先例）。
- 見つけた穴: `crates/areka/src/menu/mod.rs` の 63 行目、枠の注釈「①・①'・②〜⑬」に ①''（交代モード）が抜けている。

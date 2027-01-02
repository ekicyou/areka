---
inclusion: always
updated_at: 2026-12-31
---

# Technology Stack

## Architecture

Rust 2024を前提にしたマルチクレート構成です。wintfはbevy_ecsベースのWindows UIフレームワーク、dolaはプラットフォーム非依存の演出定義ライブラリ、arekaは両者を統合する実アプリ層です。ECSによる状態管理とWindowsネイティブAPIの直接利用を組み合わせ、論理ツリーとビジュアルツリーを分離します。

## Core Technologies

- **Language**: Rust 2024 Edition
- **Graphics**: Direct2D, Direct3D11 ＋ 合成層（**Windows.UI.Composition＝WUC・✅2026-07-02 DComp から移行完了**・下記 Key Technical Decisions 参照）
- **Text**: DirectWrite（縦書き・横書き対応）
- **Imaging**: WIC（Windows Imaging Component）
- **Window System**: Win32 API

## Key Libraries

- **bevy_ecs** (0.20): ECSアーキテクチャの実装基盤。**2026-12-09 に 0.19→0.20 へ更新（`/update`）**——排他システム（`&mut World`）が普通のシステムと同じ道で走るようになり、排他かどうかは走るときに決まる。`iter_many` 系は `Result` を返す（`wintf` は `.matched()` で今までどおり外れた実体を飛ばす）。**0.20 より前の性能実測は持ち越せない**。**2026-08-19 に 0.18→0.19 へ更新（spec 外直接コミット `bf2d7950`）**——`ExecutorKind` API が撤去され実行器が改稿された（檻の追随は `dpi-transition-atomicity` マージ時に実施済み・**更新前の性能実測は傾向も持ち越せない**＝roadmap 追記(80)）
- **thiserror** (2): エラー型定義（全クレート共通）
- **windows-core** (0.101): COM の土台と共通の型（`Result`・`Error`・`HRESULT`・`GUID`・`Interface`・`BOOL`・`HSTRING`）。アンブレラの `windows` クレートは使わない（ワークスペースの依存にも無い）。`windows-collections` 0.101 は `wintf` の `[dev-dependencies]`（試験が WinRT の集まり `IIterable` へ cast する）と、`areka-reactor`（WinUI3 の束縛が使う `IVector`）・`areka`（OS の通知の一覧 `IVectorView`）の `[dependencies]`。`windows-future`（WinRT の非同期の型・通知の一覧の答えを `join` で待つ）と `windows-time`（通知の届いた時刻 `DateTime`）は、どちらも 0.101 で、直に書くのは `areka` だけ（使うのは `crates/areka/src/os_notification/windows_port.rs`）
- **windows-bindgen** (0.103): Windows の API の束縛を作る生成器。引くのは `crates/tool-bindings` だけ。束縛は crate ごとに非公開で持ち、下の「Windows の API の束縛」に従う。**WinUI3 の束縛（`areka-reactor`）も本線と同じ版（0.103・`Cargo.lock` は 0.103.1）で作る**——WinUI の winmd を読め、`--full`・`--modules` なしで要る型を作り、`windows-core` 0.101 の下で x64 と arm64 の `cargo check` が通る。別の版は要らず、版を上げるときは本線の束縛と WinUI3 の束縛を同じ回で作り直して `cargo run -p tool-bindings -- --check` を通す
- **windows-reactor** (`=0.101.0`・crates.io の公開版・プレビュー・`MIT OR Apache-2.0`): WinUI3（XAML の `Application`・メッセージループ・通知領域のアイコン）を Rust から使う上流のクレート。**引くのは `crates/areka-reactor/Cargo.toml` だけ**（根の `[workspace.dependencies]` には書かず、補助の exe〔`areka-shiori-host`〕と中継〔`areka-mcp-bridge`〕の木に入れない）。フォークも `[patch]` も使わない。プレビューなので `=` で固定し、`windows_reactor` の名前を綴るのは宣言のファイル `crates/areka-reactor/src/reactor_thread/app.rs` と窓の区画 `crates/areka-reactor/src/reactor_thread/window/` の中だけ（`lib_tests` が字面で見張る。窓の区画の項目は `pub(super)` か `pub(in crate::reactor_thread)` までしか見せない）。`windows-core` は 0.101.0 の 1 つに解決する。`areka-reactor` は crates.io へ出さない（`publish = false`）。足した依存は次の 6 つで、どれも `MIT OR Apache-2.0`（`deny.toml` の許可の一覧を広げない）:
  - `windows-reactor` 0.101.0（上の項・用途: 土台の入口）
  - `windows-future`・`windows-reference`・`windows-threading`・`windows-time`・`windows-window`（どれも 0.101.0・`windows-reactor` が引く推移の依存。`areka-reactor` は直には書かない。`windows-window` は通知領域のアイコンの受け口の窓、`windows-future` は WinRT の非同期の型）
  - 直に足したのは `areka-reactor` の `windows-reactor` と、既にワークスペースに在る `windows-collections` の 2 行だけ（新しい外部クレートの直接の依存は `windows-reactor` の 1 つ）
  - **版を上げるときに通す確かめ**（`windows-reactor` の版を動かすたびに全部・順に）:
    1. 上流の対応するコミットから winmd を写し直し（`crates/tool-bindings/winmd/README.md` の手順・木のハッシュが上流と同じになること）、`cargo run -p tool-bindings` で束縛を作り直して差分を読む。要る Windows App Runtime の版（`RUNTIME_VERSION`）と族の名（`FRAMEWORK_FAMILY`）を `areka-reactor` の定数と同じ値に保つ（`lib_tests`「上流の定数」が上流のソースの字面と突き合わせる）
    2. 「上流に頼る所」（`windows-reactor` の公開の約束に無い作り）を新しい版のソースで読み直す。入口 `Application::create` が reactor のスレッドで XAML の `Application` を作った後に呼ばれ `DispatcherQueue::GetForCurrentThread` が取れること／別のスレッドからの入口が自分の束縛の `DispatcherQueue::TryEnqueue` で足りること／通知領域のアイコンが在るあいだ自分から終わらず `context.exit()` で `Ok` で戻ること／在否の確かめが上流と同じ 2 つの呼び出し（`TryCreatePackageDependency` → `AddPackageDependency`）で、解決できないときに `MessageBoxW` を出すこと／アイコンの絵がファイルの道で `LoadImageW(LR_LOADFROMFILE)` で読まれ読めないと panic すること／`Shell_NotifyIconW(NIM_ADD)` が断ると panic すること／呼び戻しの中の panic はプロセスごと止まること／止まるとき通知領域のアイコンが消えること／受け口の窓の題 `windows-notifyicon`／起動のときのプロセス全体の操作（`SetProcessDpiAwarenessContext`・`CoInitializeEx(STA)`・`AddPackageDependency`）／XAML の `Application` がプロセスに 1 つであること／宣言した窓（文章の窓）を作る・前へ出す・閉じる・取っ手を取る失敗は上流の `drain` の中の panic でプロセスが止まること／通知領域のアイコンを宣言しているあいだは窓を全部閉じても終わらないこと／`show_window` は宣言の後に処理されること／`window_frame` の題は 1 度だけ宣言すること／窓の下地の色（`WindowTheme::System`）は上流が当てること／`run_window` は開いた窓の取っ手を渡すこと／1 つの窓の部品の数が 65,536 か深さが 128 を超えると panic すること（`markdown/mod.rs` がコンパイル時に塊の上限と突き合わせる）／宣言から窓の鍵を外すと、その鍵の待っている頼み（`show_window`）も捨てること（`native/app/application.rs` の `render`）／閉じている途中の窓への頼みは消えずに残り、閉じた後に窓が開くこと（同じファイルの `drain`）／宣言に無い鍵の `show_window` は `is not declared` の assert で panic し（同じ `drain`）、閉じた窓の部品は、窓を表から外した後に捨てられること（`native/app/mod.rs` の `close_component_window`。部品の `Drop` から送った知らせを `update` が受けるとき、その窓はもう無い）。末尾の 3 つは、閉じた文章の窓の記述の手放し（`areka-reactor` の `reactor_text_window_released`）が頼る
    3. 決定論テスト（`cargo test -p areka-reactor`・`cargo test -p areka`・全体テスト `tools/test-all.ps1 -License`）と、`cargo deny check`・`cargo about generate`（`THIRD-PARTY-NOTICES.md` を作り直す）。足した依存のライセンスが `deny.toml` の許可の一覧に無いときは一覧を広げず、名と持ち主のクレートを開発者へ示して承認を得る
    4. **実機の確かめ**: 排他テストの机を取って `AREKA_REACTOR_REAL_RUN` を立て `$env:AREKA_REACTOR_REAL_RUN="1"; pwsh -NoProfile -File tools/real-run.ps1 -- cargo test -p areka --test reactor_real_run -- --test-threads=1 --nocapture`（子の areka と一時の置き場は `target\` の下）。筋書き `cycle`（`reactor_ready`・部品が 20 回開く・止めた後に受け口の窓が 0・終了コード 0）・`pick`（項目の id が届き前面の窓が変わらない）・`block`（主スレッドを塞いでも開閉できる）・無い道（`AREKA_REACTOR_RUNTIME=absent`・ダイアログも通知領域の窓も出ない）。崩れたものは上の項目と照らして落ちた確かめを読む
    5. **窓の開閉の増えの測り直し**（Windows App Runtime の版を上げたときも）: 次を順に回す（1 本約 9 分）。待つだけの `upstream_idle` を先に回す（後の 2 本がその値を引く）。`upstream_idle` も操作の窓を 1 つ出し続けるので、3 本とも帯の道具 `tools/real-run.ps1` で包む。排他テストの机は、窓を開閉する 2 本だけで取る（メモリの量を観測するだけの `upstream_idle` では取らない）。

       ```powershell
       cargo build --release -p areka-reactor --examples
       $env:AREKA_WINDOW_REOPEN="100"
       foreach ($run in "upstream_idle", "upstream_text", "upstream_text_os_caption") { pwsh -NoProfile -File tools/real-run.ps1 -- cargo test --release -p areka --test window_reopen_real_run $run -- --exact --nocapture }
       ```

       結果は `target\window-reopen\<走りの名>.txt` に残る。比べる値（0.101.0・Runtime 2.7.2・100 回・待つだけの分を引いた 1 回あたり）は、`upstream_text`（拡張タイトルバー）が private +0.746 MB・ハンドル +33.9、`upstream_text_os_caption`（OS 標準の帯）が +0.060 MB・+1.9。private が 0.2 MB を超えれば「増えが在る」（`upstream_text_os_caption` で超えれば、タイトルバーのほかに新しい増えが在る）。`upstream_text` の増えが消えていれば、原因は上流の報告 [microsoft/WindowsAppSDK#7001](https://github.com/microsoft/WindowsAppSDK/issues/7001) の修正か、`windows-reactor` のタイトルバーの作り方の変更なので、報告の状態を見る
- **taffy** (0.16): レイアウトエンジン（0.15 から `position` の既定が `Static`。`wintf` は位置の指定が無い `BoxStyle` を `Relative` へ写す）
- **wintf-winmsg-executor** (ワークスペースの版・木の中の `crates/wintf-winmsg-executor/`): Windows メッセージループ・ウィンドウ生成・UI スレッド async の基盤クレ（`winmsg-executor` フォーク・2026-11-14 の spec `wintf-winmsg-executor-import` で元のリポジトリから写した）。根の `[workspace.dependencies]` は `dola` と同じ「版＋path」の依存。ライセンスは `MIT OR Apache-2.0`（ワークスペースの `MIT` を受け継がない）で、crates.io へ出す。Windows の API は `windows-core` と自分の非公開の束縛（指示書 `wintf-winmsg-executor.txt`）で呼ぶ。共有ウィンドウクラスに `CS_DBLCLKS` ＋既定カーソルを内蔵
- **event-listener** (5): スレッド跨ぎの起床通知（VSync スレッド→UI スレッド async tick）。tokio 非依存
- ~~**async-executor**~~: 撤去済み（spec `wintf-winmsg-executor` 完了時）。UI スレッド async は `wintf-winmsg-executor` の `spawn_local` へ移行。背景プール `WintfTaskPool` は `bevy_tasks` ベースで async-executor 非依存。根の `[workspace.dependencies]` にも宣言は無い（`Cargo.lock` に残る版は `bevy_tasks` 経由の推移的依存）
- **bevy_tasks** (0.20): 背景ワーカープール `WintfTaskPool` の実行基盤（`world.spawn` 経路・UI スレッドとは別レイヤ）
- **tracing / tracing-subscriber**: 構造化ロギング（`tracing-core` は `areka-session` だけが直に引く。購読者を包むときの戻り値の型に名前を付けるため）
- **shiori4_host / shiori4** (0.1.1・crates.io の公開版): SHIORI4 の C ABI。`shiori4_host` は DLL を読む側で、`areka-shiori-host` と `areka-shiori-client` が引く。`shiori4` は DLL を作る側で、試験用の DLL `areka-shiori-testdll-v4` だけが引く
- **rusqlite** (0.43.0・`default-features = false`・`bundled`・`cache`): sylphya の記憶の置き場（SQLite）の読み書き。`areka-sylphya` の `store/` だけが綴る。SQLite 3.54.1 を同梱して静的に結ぶ（libsqlite3-sys 0.40.0・ライセンスは MIT と Zlib）。根の `[workspace.dependencies]` に置く（2026-11-27 `sylphya-sqlite-kvs`）
- **toml** (1): 古い `sylphya.toml` を sqlite へ取り込むときの読みだけ（`areka-sylphya`・2026-07-24 `areka-P0-sylphya` で追加・2026-08-19 の bevy 0.19 更新と同時に 0.8→1 へ）。`dola` の任意の機能 `toml` も同じ 1 を使う
- **windows-numerics** (0.101): Windows数値型サポート（`Matrix3x2`・`Vector2`。欄の名は小文字の `m11`・`x`）
- **encoding_rs** (0.8): 伺か資産の charset デコード（`areka-parsers` の `charset` module・意図的依存追加＝2026-07-02 承認済）
- **miniz_oxide** (0.9): `.nar`（zip コンテナ）の deflate **伸長**（`areka-nar` の `container` module・意図的依存追加＝2026-09-18 承認済）と、MCP の `dump_surface`／`dump_balloon` が返す PNG の `IDAT` の zlib **圧縮**（`crates/areka` の `mcp/dump_surface_image.rs` だけ・`areka-P0-mcp-dump-images` の設計の議題 1 で 2026-10-04 承認済・`Cargo.lock` に新しいクレートは増えない）。どちらも既定機能を切り `with-alloc` だけを明示する（テスト専用の `sample-ghost-kit` も同じ形で持ち、検体の `.nar` を組む `nar_writer.rs` で deflate **圧縮**を使う）。`areka-nar` は伸長だけで、`areka-nar` の本番コードが `miniz_oxide::deflate` を綴らないことを常設検査 `crates/areka-nar/src/lib_tests.rs` が見張る。zip コンテナの読み手は `areka-nar` が std だけで持つ（`zip`・`flate2` は入れない）。推移的依存は `adler2` 1 本。この「`flate2` は入れない」は `areka-nar` の話で、`flate2` 1.1 は 2026-10-04 から `image` → `png` 経由で本番の木に入っている（下の `image` の項）
- **unicode-segmentation** (1.13.3): 台詞の文字の単位＝拡張書記素クラスタ（UAX #29）の切り方（`areka-sakura` の `cluster` module だけが使う・`Cargo.lock` に推移依存として既に在った版を直接の依存にした・2026-09-29 `balloon-color-emoji` の設計承認で決定）。版を上げると Unicode の版が変わり、絵文字の切り方が動きうる
- **pulldown-cmark** (0.13.6・`default-features = false`・MIT): 説明書の Markdown（CommonMark と表）の読み取り。使うのは `crates/areka` の `markdown` module だけ。`Cargo.lock` に増えるのは `pulldown-cmark` と `unicase`（MIT OR Apache-2.0）の 2 つ。塊へ直すときの上限は、文 256 KiB・塊と押せるリンク 1,000 個・文の切れ目 5,000 個、画像は 1 枚 16 MiB と 3,200 万画素・1 タブの合計 64 MiB と 6,400 万画素（定数は `crates/areka/src/markdown/mod.rs` の先頭）。WinUI の部品は 1 本のスレッド（reactor のスレッド）で作るので、多く出すと窓がその間応えない（元の上限の文 1 MiB・塊 2,000・切れ目 20,000 は実機で 15.9 秒。測りは spec `readme-viewer` の research.md）
- **rmcp** (=3.12.1・`default-features = false`＋`server`・`transport-streamable-http-server`): MCP の公式 SDK（Apache-2.0）。JSON-RPC の解釈・`initialize` の版の交渉・`tools/list`／`tools/call` を任せる（受け口の `areka-mcp` が使う・2026-10-03 `areka-P0-mcp-server-core` で追加）。版は `=` で固定し、上げるときは `areka-mcp` の `server_*tests.rs` を全部通してから `doc/ssp-mcp/transport-diff-areka.md` の「測った版と日」を書き直す。既定機能（`macros`・`base64`）は切る＝ツールの登録は `ToolRoute::new_dyn`。**Claude Desktop 向けの中継の exe `areka-mcp-bridge` も同じ版の rmcp を使う**（標準入出力の 1 行 1 要求を areka の MCP の受け口へ届ける・2026-10-10 `areka-P0-mcp-stdio-bridge` で追加）: 機能は `server`・`client`・`transport-streamable-http-client`（標準入出力の輸送と HTTP の送り手は自前で持ち、`transport-io`・`reqwest`・hyper の `client` 機能は使わない）。版は 2 つのクレートで同じ `=` に揃え（テスト専用の `real-run-kit` も同じ `=` の版を `client` だけで持つので、実際は 3 つ）、上げるときは中継のテストも全部通してから（`cargo test -p areka-mcp-bridge`。本物の受け口を相手にするのは `tests/real_receiver_test.rs` と `src/http_tests.rs`・`src/scan_tests.rs`）、`doc/ssp-mcp/bridge-diff-areka.md` の「測った版と日」を書き直す。HTTP の送り手のために、`Cargo.lock` に既にあった `httparse`（応答の頭を解く）と `sse-stream`（rmcp の HTTP の口の署名に出る型）を中継の直接の依存にした（同じく署名に出る `futures`・`http` も直接の依存に書いてある。新しい外部のクレートは 0 個）。中継は crates.io へ出さない（`publish = false`）。開発者の机では、中継 `areka-mcp-bridge.exe` を環境変数 `AREKA_MCP_HOME` の置き場所に置き、Claude Desktop／Claude Code はそこの exe を起こす（`claude mcp add --scope user areka <置き場所>\areka-mcp-bridge.exe` で 1 度登録する。どのワークツリーの areka が動いていても、中継が `areka-mcp-server` と名乗る相手を探してつなぐ）。**中継の exe が変わる変更（`crates/areka-mcp-bridge`・依存先の `areka-mcp`／`areka-user-data`・rmcp の版）を入れてビルドし直したら、そのたびに `pwsh -NoProfile -File <作業木の絶対パス>\tools\mcp-bridge-install.ps1` で置き直す**（release で組み、走っている中継は止めずに `.old-<UTC>.exe` へ改名して入れ替え、標準入力を閉じて起こして終了コード 0 を確かめる。環境変数が無ければ何もせず `FAIL home` で終わる。走っている中継は Claude が起こし直すまで古いまま）。`cargo install` では入れない
- **tokio** (1・`rt`・`net`・`time`)＋**tokio-util** (0.7・`CancellationToken`): `areka-mcp` の非同期ランタイム。**tokio は MCP のスレッドに閉じる**——`spawn_actor("mcp", …)` で起こしたスレッドの中で `current_thread` を 1 本作って回すだけで、`multi_thread`・`spawn_blocking` は使わず、公開面に tokio の型を出さない（呼び出し側の `fn main()` は同期のまま）。ほかのクレートは tokio に依存しない（UI スレッドの async は `wintf-winmsg-executor`）。例外は中継のクレート `areka-mcp-bridge` で、`exe::run` が `current_thread` を 1 本回す（`rt`・`net`・`time`・`io-std`・`io-util`・`sync`）。これを呼ぶのは中継の exe `areka-mcp-bridge.exe` と、`--mcp-bridge` で起きた `areka.exe`。`crates/areka` が tokio を直に書くのは `[dev-dependencies]`（中継の通しのテスト）だけ。もう 1 つの例外はテスト専用の `real-run-kit`（2026-10-19 `areka-P0-real-run-mcp-kit`・実機の試験の窓口）で、子の areka の MCP を rmcp の `client` で呼ぶために、走りごとに `current_thread` を 1 本持ち、呼び手には同期の関数だけを見せる（`rt`・`time`・`macros`）
- **hyper** (1・`server`・`http1`)＋**hyper-util** (0.1・`tokio`)＋**http-body-util** (0.1)＋**tower-service** (0.3): `areka-mcp` の HTTP/1.1 の受付（`127.0.0.1` の 1 ポート・接続ごとの `serve_connection`）と、rmcp の `StreamableHttpService` を `Service::call` で呼ぶための土台。axum・HTTP/2 は入れない。これら MCP まわりの依存は `crates/areka-mcp/Cargo.toml`（rmcp と tokio は中継の `crates/areka-mcp-bridge/Cargo.toml` とテスト専用の `crates/real-run-kit/Cargo.toml` にも、tokio は `crates/areka/Cargo.toml` の `[dev-dependencies]` にも）にだけ書き、根の `[workspace.dependencies]` は変えていない
- **async-task** (4.7.1・`default-features = false`): 非同期タスクの土台（`wintf-winmsg-executor`）
- **async-channel** (2): アクターのチャンネル（`areka-actor`）
- **async-io** (2.6・`default-features = false`): 非同期のタイマー（`areka-session` の `smoke_exit.rs` の有界の自動終了・`wintf`・`areka-runtime`・`areka-placement` は開発専用の依存として持つ）
- **bevy_utils** (0.20)・**bitflags** (2): `wintf` の補助
- **budouy** (0.2.2・`std`＋`vendored-models`): 文節の切れ目の推定（`areka-emo-text` の折り返し）
- **rectangle-pack** (=0.4.2): アトラスへの画像の詰め込み（`areka-emo-atlas`）
- **image** (0.25.10・`default-features = false`＋`png`・`webp`): 動く絵（APNG・動く WebP）の重ね済みのコマ・待ち時間・繰り返し回数を読む（`areka-emo-atlas` だけが使い、本番のソースで綴るのは `decode/image_arm.rs` の 1 ファイル・意図的依存追加＝2026-10-04 `areka-P0-animated-image-decode` の要件討議で承認済）。静止画は今までどおり WIC で読む。機能 `gif` は足さない（動く GIF は扱わない＝開発者裁定）。既定の機能は `exr`／`avif` 経由で `paste`（RUSTSEC-2024-0436）を引くので切る。推移的依存の `png` 0.18 が `flate2` 1.1（`miniz_oxide` 0.9）と `miniz_oxide` 0.8 を本番の木へ入れる（`cargo tree -e normal -p areka-emo-atlas -i flate2` で確かめられる）。`wintf` は前から開発専用の依存として持っている
- **image-webp** (0.2.5・crates.io の公開版・機能は指定しない＝`image` が既定の機能のまま引く〔`cargo tree -e features -i image-webp`〕): `image` の WebP の読み手（`areka-emo-atlas` の `image` だけが使う・意図的依存追加＝2026-10-04 承認済）。0.2.4 までの公開版は透過のある動く WebP のコマに前のコマを残すので 0.2.5 より下へ戻さない（検体のテスト `areka-emo-atlas` の `decode/image_arm_tests.rs`・`samples_e2e_tests.rs` が見張る）。
- **symphonia** (0.6・`Cargo.lock` は 0.6.1・`default-features = false`・任意の依存・**MPL-2.0**): wav（PCM・ADPCM）・Ogg Vorbis・FLAC・MP3・AAC-LC（M4A と ADTS）・ALAC（M4A）・AIFF のデコード。引くのは `crates/flele/Cargo.toml` だけで、flele の機能 `wav`・`vorbis`・`flac`・`mp3`・`aac`・`alac`・`aiff`（既定で全部入り）が、要る symphonia の機能を選ぶ。7 つとも切ると symphonia は組み込まれない。WMA（機能 `wma`・既定で入る）は symphonia を使わず、OS の `mfplat.dll`・`mfreadwrite.dll` を使うときに読む（クレートは増えない・無い Windows では WMA だけが失敗する）（意図的依存追加＝2026-12-23 `flele` の要件討議で承認済。AAC・ALAC・AIFF は 2026-12-30 `flele-music-formats` の要件討議で承認済）
  - `Cargo.lock` に増えるのは、symphonia の一族 14 個（`symphonia`・`symphonia-bundle-flac`・`symphonia-bundle-mp3`・`symphonia-codec-aac`・`symphonia-codec-adpcm`・`symphonia-codec-alac`・`symphonia-codec-pcm`・`symphonia-codec-vorbis`・`symphonia-common`・`symphonia-core`・`symphonia-format-isomp4`・`symphonia-format-ogg`・`symphonia-format-riff`・`symphonia-metadata`）と、`extended`（MIT）・`num-complex`（MIT OR Apache-2.0）・`regex-lite`（MIT OR Apache-2.0）
  - **MPL-2.0 を許すのは symphonia の一族だけ**（2026-12-23 承認。`symphonia-codec-aac`・`symphonia-codec-alac`・`symphonia-format-isomp4` は 2026-12-30 承認）。全体の許可の一覧には入れず、`deny.toml` の `exceptions` と `about.toml` のクレートごとの表に、同じ 14 個の名前を書く。名前の一括指定はできないので、版上げで一族のクレートが増えたら両方に足す。一族のソースは改変せずに使う。ソースの在りかは `about.hbs` が `THIRD-PARTY-NOTICES.md` に書き出す
- 上の一覧は本番（`[dependencies]`）の外部クレートを 2026-10-04 の棚卸㉑で突き合わせて足したもの。開発専用の依存は載せない

### dola クレート依存
- **serde** (1): シリアライズ/デシリアライズ基盤
- **toml** (1, feature: `toml`): `DolaDocument` の TOML の読み書きの入口（`DolaDocument::from_toml_str`・`to_toml_string`・2026-11-13 `dola-yaml-backend`）。既定の機能は無い。ほかの書式は serde の導出で利用者が選ぶ。`serde_json` は開発専用の依存
- **interpolation** (0.3.0): イージング・補間計算の基盤（`easing.rs`, `runtime/interpolator/`）
- **rand** (0.10): アニメーション系の乱数生成
- **windows-core** と非公開の束縛（`cfg(windows)` のときだけ・指示書 `dola.txt`）: `time/clock.rs` の `dola::now()`（`QueryUnbiasedInterruptTimePrecise`＝眠りの間を数えない 100ns 刻みの時刻・本番の「今」を読む唯一の入口）。ターゲット限定の依存にして、dola のほかの部分（時刻・長さ・符号つきの差の型、作者の単位からの変換、直列化）はプラットフォーム非依存に保つ
- **時計の入口の決まり**: dola の時刻の「今」は `dola::now()` からだけ読む。`QueryUnbiasedInterruptTimePrecise` とその系統（`QueryUnbiasedInterruptTime`・`QueryInterruptTime`・`QueryInterruptTimePrecise`）を呼ぶのは `crates/dola/src/time/clock.rs` だけ。機械の検査は置かず、この決まりで守る
- **刻みの締め切りの預け方**: 刻みを起こす仕組み（`wintf` の `ecs/world/tick_wake.rs`）は締め切りを dola の時刻で預かる。dola の締め切りは `arm_deadline(TimePoint)` でそのまま預け、dola と関係ない呼び手は `arm_after(Duration)`（今からの長さ）で預ける。判定の「今」は `dola::now()`（`take(TimePoint)` には偽の「今」を差し込める）
- **dola と関係ない時刻**: 入力の時刻・所要時間のログ・刻みの診断・終わりやメニューの待ち・SHIORI の待ちの予算・IPC の `GetTickCount64`・暦の時刻は今の時計（`Instant`・`GetTickCount64`・`SystemTime` など）のままでよい
- **thiserror**（ワークスペースの版）: `TimeRangeError`・`TimeParseError` などの誤りの型
- **機能 `test-support`**（既定は無効）: `dola::time::testing`（テスト用の時刻の組み立て）と `dola::cue::test_support` を開く。使う側は `[dev-dependencies]` からだけ有効にする（本番のコードと examples は使わない）
- **dola を引く crate**: `wintf`・`areka-sakura`・`areka-seriko`・`areka-emo-compose`・`areka-emo-text`・`areka-kanade`・`areka-talk`・`areka-ghost`・`areka-runtime`・`areka-session`・`areka-input`・`areka-interface`・`flele`・`areka` は dola を本番の依存（`[dependencies]`）で引き、刻み・締め切り・台本の時刻を dola の型（`TimePoint`・`TimeSpan`・`TimeDelta`）で持つ。時刻を組み立てるテストのある crate は `[dev-dependencies]` で `test-support` を引く（`areka-session` は `areka-runtime` の機能 `test-support` を通して得る）。`areka-emo-compose` は型に加えて再生の口 `DolaRuntime` も使い、キーフレームの動きを組んで再生する。`areka-emo-present` は dola を本番の依存に持たない（`[dev-dependencies]` だけ）

### Windows の API の束縛

- **束縛は crate ごとに非公開**: Windows の名前（Win32 の関数・構造体・取っ手・列挙と旗・COM のインターフェース・WinRT の型）を使う crate は、自分だけの `src/bindings.rs`（非公開の `mod bindings;`）を持つ。束縛の型は crate の外へ出さない。`windows_core` と `windows_numerics` の型（`Result`・`Error`・`HRESULT`・`GUID`・`Interface`・`Matrix3x2` など）は共通の型で、束縛に含めない。生成物は `build.rs` で作らずコミットする
- **指示書**: 束縛 1 つにつき 1 枚、`crates/tool-bindings/src/<package>.txt`（lib の束縛・出力先 `crates/<package>/src/bindings.rs`）。統合の試験と例だけが使う名前は `<package>.dev.txt`（出力先 `crates/<package>/tests/support/bindings.rs`・非公開で読む）。中身は `--out`・`--dead-code`・`--filter`（使う名前だけを短い名で書く。メソッドを使うインターフェースは `I::{A, B}`・列挙は使う変種だけ `Type::{Variant}`）・自前で実装する COM の `--implement`。`--full`・`--sys`・`--modules` は書かない。名前は生成器が引くメタデータ（`windows-default` 0.102）にあるものだけで、無い定数（`THREAD_SYNCHRONIZE`・`PROCESS_SYNCHRONIZE` ほか）は crate の中の定数として同じ値で持つ
- **`areka-reactor` の例外（WinUI3 の束縛）**: 指示書 `areka-reactor.txt` だけが、決まりから 1 点外れる——生成器が引く既定のメタデータ（`--in default`）に加えて、リポジトリに置いた WinUI の winmd（`--in crates/tool-bindings/winmd/winui`・上流 `microsoft/windows-rs` のコミットから写した 27 ファイル・出どころと写し直しの手順は `crates/tool-bindings/winmd/README.md`）を入力に取る。そこから出る書き方が 1 つ在る: **WinUI の名前は名前空間つき（`Microsoft.UI.…`）で書く**。既定のメタデータに同じ短い名の型（`Windows.System.DispatcherQueue`・`Windows.UI.Xaml.Controls.MenuFlyout` ほか）が在り、短い名で書くと両方が同じファイルに作られて組めないため。Win32 の名前は今までどおり短い名で書く。ほかの決まり（`--full`・`--sys`・`--modules` を書かない・使う名前だけに絞る・使っていない名前の警告 0）は変えない。winmd を読むのは `tool-bindings` だけで、ビルド・テスト・束縛の確かめの段は読まず、通信も取り寄せの段も足さない（配布 zip にも入れない）。WinUI の winmd を入力に取る指示書は `areka-reactor.txt` 以外に置かない（`areka-reactor` の `lib_tests` が見張る）
- **束縛の作り方**: `cargo run -p tool-bindings`（全部を作り直す）／`cargo run -p tool-bindings -- <名> [<名>…]`（名指した指示書だけ）／`cargo run -p tool-bindings -- --check`（作業木の束縛が指示書どおりかをバイトで比べ、食い違えば `drift: <名> -> <道>` の行と終了コード 1・作業木は書き換えない）。`--check` は全体テストの段 `bindings drift check`
- **使っていない名前の数え**（指示書に使わない名前を残さない）:
  - lib の束縛（`mod bindings;`・`dead_code` の allow を付けない）は、`cargo check -p <crate> --lib --tests` で使っていない名前の警告 0（x64 と、i686 を組む crate は i686 も）
  - `src` の単体の試験だけが使う名前は lib の束縛に残す。lib だけの組み立てに出るその警告は、数と名を記録したうえで許す（`dead_code` の allow を足したり、手書きの `link!` で束縛の外に宣言し直したりしない）
  - 試験と例の側の束縛（`tests/support/bindings.rs`）は `dead_code` を許して読む。指示書の名のうち、どの試験・例のファイルにも現れないものが 0 であることを字面で数えて示す
- **`--filter` で外せない生成物**: `windows-bindgen` は bitfield を持つ構造体の読み書きの関数や多重定義のメソッドの両方を `--filter` で絞れない。そうした名前は別の指示書 `<package>.<名>.txt` と非公開の `mod bindings_<名>;`（その module だけ理由つきの `dead_code` の allow）へ分ける（`wintf.display_config.txt`・`areka-emo-text.font_face4.txt`）
- **境界の受け渡しの形**: crate の公開の口に束縛の型を出さず、次の形で渡す
  - 長く持つ・共有する COM は `wintf::com::shared` の包む構造体（`D2D1Device`・`D2D1DeviceContext`・`Compositor`・`Visual` ほか 23 種）。中のインターフェース 1 つだけを持つ `#[repr(transparent)]` で、`new`・`as_interface`・`from_ref` を持ち、`Arc`・`Box` は足さない。crate をまたいで多く呼ばれる D2D の 3 種（デバイス・デバイスコンテキスト・コマンドリスト）は安全なメソッドを持ち、文字の側（DirectWrite）は最小
  - その場で借りるだけの COM は `<T: Interface>(&T)` の借りの受け口で受け、関数の初めに `as_interface` か `from_ref` で自分の束縛の型へ借りたまま読み替える（`.cast()`・`to_interface` は使わない）
  - 取っ手は `wintf` の `WindowHandle`・`CursorHandle`・`MonitorHandle`・`ModuleHandle`・`ThreadHandle`（`#[repr(transparent)]`・`as_raw`／`from_raw`）。生の値から取っ手へ作り直す所は crate ごとに 1 つの非公開の関数に通す
  - Win32 の構造体は自前の値の型（`RectI`・`PointI`・`ColorF`・`RectF`）、`LRESULT`・`LPARAM`・`WPARAM` と列挙・旗は整数で渡す。`wintf` の窓の旗は自前の `WindowStyleFlags`・`WindowExStyleFlags`・`SetWindowPosFlags`。束縛の型を含む `From` の impl は書かない
- **公開の口の見張り**（`tools/bindings-api-guard.ps1`・判定は `tools/bindings_api_guard.py`・全体テストの段 `bindings api guard`）: 束縛を持つ lib の crate の公開の口を、日付つきの nightly の rustdoc の JSON（`--document-private-items`）で歩き、束縛の型が出ていれば `leak: …` で赤にする。取っ手の生の値の口の `*mut c_void` は逐語の許可表に載せた所だけ許す（`c_void: …`）。段の初めに検体 `tools/bindings-api-guard-fixture` で較正し、外れれば緑にしない。nightly が入っていなければ入れる 1 行を出して赤にする。crate を絞るときは `-Package <名>`（複数可）
- **誤りの型**: Windows の API の失敗は `windows_core::Result`（`HRESULT` の `.ok()`・生の `BOOL` の `.ok()`・`Error::from_thread()`）で返す。COM のメソッドは戻りが `HRESULT`、値は出の引数で返る形が多く、`Result` が要る所で `.ok()` を付ける

## Development Standards

### Type Safety
Rust言語の型システムを最大限に活用。`unsafe`ブロックはWindows API呼び出し時のみに限定し、安全性を文書化。

### Code Quality
- モジュール単位で責務を明確に分離（`com/`, `ecs/`, `api.rs`など）
- Windows COMオブジェクトのライフタイム管理を厳密に実施
- エラーハンドリングは `thiserror` を使用して構造化enumを定義する（全クレート共通規約）
- Windows API境界では `windows_core::Result` を使用し、内部エラーへの変換は `#[from]` で行う

### Testing

- `cargo test` を基準に、クレートごとの統合テストとin-sourceテストを併用する
- **一時の物は `target\` の下だけに置く**: 作業中に作る一時の物（テストの一時フォルダ・実機の根・検体・試しの出力）は、そのワークツリーの `target\` の下に作る。`C:\` 直下・`C:\tmp`・既定の一時フォルダ（`AppData` の下）には置かない。ワークツリーと一緒に消え、`C:\home\maz\git` の下は Windows Defender の検査の対象外なので軽い。テストは `temp-path-kit` で作れば `target\test-roots\` に入る。Claude のアプリが決める作業メモの置き場（scratchpad）は除く
- wintfは`tests/`配下をドメイン別に分割し、トップレベルのエントリポイントから束ねる
- GPU のテストは実のハードウェア GPU で行う。例外は合成の答えの画素（描画の木・ブレンド・不透明度の層・入れ物・読み戻し）だけで、画面に出さず決定論で読み戻すため WARP（`D3D_DRIVER_TYPE_WARP`）を使ってよい（許容差 ±1）。ただし差分の描き直し（範囲だけの描き直し・平行移動の写し）の答えは、同じ装置で全部描いた答えとバイトで一致させる（±1 でない）。自動の上げ下げと節の下の持ち主も同じで、上げ下げの形と全部を節にした形の画素の一致は WARP、WUC の木・位置・変形・不透明度・切り抜きへの写し（`tests/graphics/surface_embedding_test.rs`）は実 GPU の普通のテスト（窓も画面も使わない）で確かめ、判断の規則は時刻を注入した純粋なテストで固める。入れ物を通した描画面が画面に出るかは実 GPU で確かめる。ID の描き先の答え（形の塗り・上書きの順・マスクの置き方・読み戻しの読み分け）も WARP を使ってよい。ID は完全一致で比べる（±1 でない）。固定する点は、矩形・マスクの画素と、曲線や斜めの辺から 0.25 画素より離れた点に限る
- **画面に窓を出す走りは、排他テストの机を取り、「触らないで」の帯を付けて回す**: areka・ゴースト・窓を実際のデスクトップに出す走りは、マウスやキーを送らなくても `tools/real-run.ps1` で包む。窓が開くだけで、開発者の入力の先を奪いうる。例外は全体テストの段 `gui tests` だけ（帯を出さない）。メモリの量を観測するだけの走りは、机は取らないが、窓を出すなら帯は付ける。spec の設計とタスクで実機の走りを決めるときも、この形で書く。机の基準の正本は `doc/impl-watch.md` の「判定の基準」、呼び方は `doc/testing.md`
- examplesは手動検証とグラフィックス挙動確認の補助であり、テストの代替ではない
- `areka-parsers` の dev-dependency にワークスペースの `log-capture-kit` を持つ（テスト専用・charset などの `warn!` を数える・2026-11-05 `audit-parsers-sakura` の設計で承認された例外。`Cargo.lock` に新しいクレートは増えない）

#### フルテスト（`tools/test-all.ps1`＝完了ゲートの正本・2026-09-24）

ワークスペース全体の合否は `pwsh -NoProfile -File tools/test-all.ps1 [-Format] [-License]` 1 本で判定する（`kiro-complete` はアーカイブをコミットした後に `-Format -License` で 1 回だけ裏で呼び、その待ち時間に文書更新を並行する。`-Format` は先に `cargo fmt --all` で整形し、`-License` は検査の組の最後に `cargo deny check` と `cargo about generate` を回す。`cargo about` が `failed to validate`（`about.toml` の `clarify` の SHA-256 が合わない）を出したら、終了コードが 0 でも段は赤になる。末尾の一覧に検査したコミットと、始めた時点の未コミットの変更の件数が出る）。素の `cargo test --workspace` では足りない理由と、スクリプトが守っていること:

- **x64 のテストが i686 の成果物を要する**: host-32 の e2e は i686 の helper exe を別プロセスで起こし、i686 の偽 `shiori.dll` を読ませる。成果物が無いと「先にビルドせよ」で **panic する**（黙って飛ばさない設計）。スクリプトは `rustup target add` と i686 ビルド（helper・偽 DLL）と、今の機械の arch の helper の明示のターゲットでのビルドを先に行う
- **i686 でしか走らないテストがある**: in-process で i686 DLL を読むテストは x64 では理由付き `ignore`。`--target i686-pc-windows-msvc` で host-32 系（`-helper`・`-ipc`）を別に回す
- **判定は終了コードで行う**: `| Select-String` で絞ると終了コードが失われ赤でも通って見える。`--no-fail-fast` で最初の赤いバイナリの後ろも回し、段ごとの合否を最後に一覧する
- **重いビルドを同時に走らせない**: `-j 4`（ページング不足 os error 1455 の回避）。`cargo deny`／`cargo about` を含む検査は、x64 のビルドと並べると rustc がメモリ不足で落ちるので、ビルドが済んでから起こす
- **全体テストの代わりに回すもの**（タスク・レビュー・`/kiro-validate-impl`。全体テストは `/kiro-complete` の 1 回だけ）: 触ったクレートの `cargo test -p <クレート>`、`cargo check --workspace --all-targets`、`cargo fmt --all -- --check`、リポジトリ全体を見張る `cargo test -p log-capture-kit`。触った `tools/*.ps1` に `-SelfTest` があればそれも回す。`nicxlive-sys`・`nicxlive` のテストの前には `tools/puppet-model-fetch.ps1` でモデルを取り寄せる（無いとテストは失敗する）。`areka` を触ったときは下の「トークの確保のテスト」の 3 つを別のプロセスに分けると短く済む。`cargo test -p areka` の前には `cargo build -p areka-shiori-host --target x86_64-pc-windows-msvc` を回す（SHIORI の道のテストが本物の補助プロセスを使い、無いと赤になる）
- **実装とレビューの確かめは専用の道具で**（呼び方は `doc/testing.md` の節「実装とレビューの確かめの道具」）: テストが誤りを捕まえるかを見るときは `tools/impl-check-break.ps1`（コードを手で壊して戻さない）、自分の変更が足した警告を見るときは `tools/impl-check-warnings.ps1`（`cargo check` の出力を自分で絞り込まない）、全体テストの赤を、直す前に回し直すときは `tools/impl-check-rerun.ps1`（`cargo test -p` で建て直さない）
- **トークの確保のテストは別のプロセス**: `areka` の単体テスト `alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`（25 本）は、`alloc-count-kit` の錠で 1 プロセスに 1 本ずつしか走らず、ほかのテストのスレッドも待たせる。スクリプトは段 `x64 workspace tests` から `--skip` で外し、組ごとに 1 つのプロセスで並べて回す（記録は `target/test-all/alloc_talk_*.log`）。外す名前と回す名前は同じ一覧から作るので、一覧に無い新しい組は `x64 workspace tests` で走る
- **ビルド → テスト ∥ 検査**: 段 `build x64 tests`（`cargo test --workspace --no-run -j 4`）の後に、テストでない検査（`fmt --check`・束縛の 2 段・道具の検査・`-License` の 2 段）を `-ChecksOnly` の別のプロセスで裏に起こし、テストの実行と並べる（検査の組の中は直列・低い優先度・記録は `target/test-all/checks.log`）。段 `wait for checks` が終わりを待ち、合否を末尾の一覧へ混ぜる。i686 のテストは、x64 のテストが起こしている最中の helper の exe を建て直しうるので、テストの組に直列で残す。下の各段の「後」「前」は組の中の順
- 実物の SHIORI・実機サインオフ用のテストは環境変数（`AREKA_EMO2_REAL_RUN`・`AREKA_SHIORI_PASTA_DLL` など）が無ければ飛ばす＝フルテストの対象外。ネットへ出るテストは常時テストに入れない（通信するのはテストの前の段 `sample fetch` と `puppet model fetch` だけで、テストは通信しない）
- **URL の行の検体は先に取り寄せる**（2026-10-19 `areka-P0-sample-url-fetch`）: 最初の段 `sample fetch`（`tools/sample-fetch.ps1`）が URL の行の書庫を置き場へ取り寄せる。失敗したら `sample fetch` を FAIL として載せ、ワークスペースと host-32 の `cargo test` を回す段（`build x64 tests`・`x64 workspace tests`・`alloc_talk_*`・`gui tests`・`i686 tests (host-32)`）を `skipped (sample fetch failed)` として回さず、ほかの段は回して終了コード 1 で終わる（段 `dola toml feature tests` は検体を使わないので取り寄せが赤でも回る）。段 `sample fetch check`（`tools/sample-fetch.ps1 -SelfTest`・ネットを使わない）はほかの道具の自分の検査と並ぶ
- **パペットのモデルも先に取り寄せる**: 2 つ目の段 `puppet model fetch`（`tools/puppet-model-fetch.ps1`・的のビルドの CI と同じコマンド）が、テスト用のモデルを `target/puppet-models/` に置く。失敗したら `sample fetch` の失敗と同じ段を `skipped (puppet model fetch failed)` として回さない。検査の組には、段 `nicxlive vendor check`（`tools/nicxlive-vendor.ps1 -Check`・同梱した nicxlive と Boost の照合）と段 `nicxlive vendor selftest`（同じ道具の `-SelfTest`）と段 `puppet model fetch check`（`tools/puppet-model-fetch.ps1 -SelfTest`）が、段 `sample fetch check` の後に並ぶ（どれもネットを使わない）
- **段 `dola toml feature tests`**（`cargo test -p dola --features toml --no-fail-fast -j 4`・`x64 workspace tests` の直後・ネットを使わない）: 全体テストは任意の機能を有効にしないので、`dola` の機能 `toml` の下のテスト（TOML の往復と境界）を名指しで回す（2026-11-13 `dola-yaml-backend`）
- **段 `dola non-windows check`**（`rustup target add x86_64-unknown-linux-gnu` のあと `cargo check -p dola --features toml --target x86_64-unknown-linux-gnu -j 4`・段 `dola toml feature tests` の直後）: Windows でない target で dola がコンパイルできることを確かめる。時刻の型・変換・直列化が Windows の API に依らないことを示す（`dola::now()` は Windows の target にだけ在る）

#### 的のビルドの CI（`.github/workflows/nicxlive-targets.yml`）

PR で `nicxlive-sys` と `nicxlive` のテストを回す CI は、これ 1 つ。**この CI が赤の PR はマージしない**。

- **走る条件**: 手での起動（`workflow_dispatch`）と、次の `paths` に当たる PR: `crates/nicxlive-sys/**`・`crates/nicxlive/**`・`.github/workflows/nicxlive-targets.yml`・`vendors/puppet_models/**`・`tools/puppet-model-fetch.ps1`・`tools/nicxlive-vendor.ps1`・`tools/nicxlive-bindings.ps1`
- **的**: x64 と ARM64 の MSVC（動的と静的な CRT）と、Linux x64。i686 は的でない。ARM64 は x64 の機械でのビルドとリンクに加え、ARM64 の機械でテストまで走らせる
- 何も公開せず、秘密の値を使わない

#### テストの待ちと、負荷の下で許す赤（申し開き・2026-10-09 `areka-P0-ghost-session-test-load-flake`）

- **テストの中で相手を待つときは待ちの部品を通す**: `crates/areka-runtime/src/spine_wait.rs` の `wait_until`／`wait_until_with`／`wait_recv`／`run_bounded_watching` を使い、相手の進みが読めるなら目印（`Progress::Count`）を渡す。自前の `Instant::now() + 秒` の締切や、実時間だけで打ち切る待ちを新しく書かない。打ち切りは文言の先頭で読み分けられる: `［止まった］`（相手が 30 秒進まない）・`［進んではいた］`（300 秒でも届かない）・`［進みは不明］`（目印の無い待ちが 30 秒）・`［相手が居ない］`。読み方の表は同 spec の design の「直した後に赤が出たときの読み方」
- **スレッドを多く作る足場は絞ったまま使う**: プールを汲み出さない足場は `WintfTaskPool::with_threads(1)`、GPU の装置を作る足場は `GraphicsCore::new()` の直前で `GpuPermit::take()`（同時に 4 つ）を取り、足場の最後の欄として持つ。許可の待ちは、許可が 1 つも返らないまま 500 秒たった `［止まった］` でだけ打ち切り、総時間の上限は置かない（2026-11-02 開発者の裁定「案 2」・`areka-test-binary-stability`）。テストのプロセスは初めからプロセスの寿命の MTA を持つ（areka と wintf の落ちの報告の初期化子で `CoIncrementMTAUsage`）。一時の MTA を `CoUninitialize` で畳むと、ほかのテストのスレッドがまだ呼んでいる DLL まで降ろされて落ちる（同 spec の件 1・件 3 の直し）。GPU のテストは実のハードウェア GPU で行う（WARP などへ替えない）（例外は合成の答えの画素だけ・Testing の節）
- **文字を受け取る仕事を起こす GPU のテストは、片付けで仕事を終わらせる**: `spawn_emo_text`・`spawn_ui` の仕事は文字の層の実行時を持つので、`JoinHandle` を捨てるだけでは残り、GPU の装置も放されない。足場の型には `areka_runtime::spine::PumpOnDrop` の欄を、送信端の欄と World の後・`GpuPermit` の前に置く。`JoinHandle` を手に持つテストは、終わりで送信端を捨ててから `finish_ui_task("<仕事の名前>", join)` を呼ぶ（終わらない仕事は名前を出して失敗する）。残りは `D2dRefs::of(&world)` を片付けの前に取り、片付けの後の `count()` が 1 かで分かる。
- **許す赤（申し開き）**: CPU を論理 CPU の 2 倍の空回しで埋めた負荷の再現（`tools/load-flake.ps1 -Burners 44`・22 論理 CPU の机）の下に限り、ゴーストの足場（`SwitchRig` とその仲間）と GPU の足場を使うテストが、5 回に十数件ほど `［止まった］`（多くは「進み 0 回・待ち始めから 30.0 秒」）で赤になることがある。これは既知の残りとして許す。理由: 最初の GPU のテストが装置を作った後、Intel のドライバの DLL（`igd10umt64xe`・`igc64` など）と D3D の検証層がプロセスに残り、GPU を使わないテストも含めて、すべてのスレッドの生まれと消えのたびに OS のローダーの錠の中で初期化を受ける。CPU を 2 倍に埋めると錠を持つスレッドが待たされ、スレッドの始まりと終わりが 30 秒を越えて列を作る。テストの側での絞り（プールのスレッド・GPU の装置の数・足場の同時の数）は試し尽くしており、残りは負荷の条件そのものから来る。本番の順序の取り違えではない（同 spec の `load-repro.md` の 4.2〜4.4）。同じ負荷の再現の下では、スレッドの終わりの待ち（`join_bounded`）の進み 0 回の `［止まった］` も同じ理由の残りとして許す（2026-11-02 `areka-test-binary-stability`）
- **許さない赤**: 静かな机と `tools/test-all.ps1` の赤は、上の形でも許さない（ふだんは緑）。負荷の下でも、待ちの文言の無い赤・`［進みは不明］`・`［進んではいた］`、それに `［止まった］` で相手の処理に取り違えがある赤は許さない。待ちを足すか、取り違えを直す
- **段 `encoding check`**（`tools/encoding-check.ps1`・crates.io の公開前の確認の後、`-License` の段の前）: 道具（`tools/*.ps1` と `tools/perf/*.ps1`・どちらもフォルダの直下だけ・同じ規則）と、スキルの中に置いたスクリプト（`.claude/skills/**/*.ps1`・2026-10-16 から）と `.github/workflows/*.yml` の `run:` の本文を構文解析して、端末へ出す文の ASCII の外の字・端末の文字コードの書き替え・`cargo metadata`／`nar-sample-path` の素の呼び出しを赤にする。書き替えは子の pwsh の `-Command`／`-c` に渡す文字列の中と、`Encoding`／`chcp` を含む文字列の中まで同じに見る（`[Console]::SetOut`／`SetError` は書き替えに数えない）。素の呼び出しは引数の変数を代入の右辺までたどって見る。端末を 932 にした自分だけの子で、`Invoke-Utf8Child`（`tools/utf8-child.ps1`）が UTF-8 を字のとおりに読むこと、`tools/perf/` の `Invoke-PwshChild` が子の 3 行（`Write-Output`・`Write-Host`・標準エラー）を字のとおりに届けること（前置きの無い素の `-File` では崩れることを較正として先に確かめる）、子の端末が 932 のままであることを確かめる（2026-10-06 `areka-P0-tools-utf8-child-output`・2026-10-16 `areka-P0-perf-tools-console-encoding`）
- **段 `release notes check`**（`tools/release-notes.ps1 -SelfTest`・段 `encoding check` の後、`-License` の段の前・ネットを使わない）: リリースノートの道具の自分の検査。見本の題名と見本の見どころ（`tools/release-notes-fixture/`）から作った詳しいリリースノートと Release の本文が期待の文と 1 字違わず同じこと、見本から 1 か所ずつ外した見どころが決まった欠けの名前で落ちること、`doc/release-notes/v*.md` の実物が全部通ることを確かめる（2026-10-11 `areka-P0-release-notes-highlights`）
- **段 `roadmap overview check`**（`.claude/skills/kiro-next/overview/roadmap-overview.ps1 -SelfTest`・段 `release notes check` の後、`-License` の段の前・ネットを使わない）: 俯瞰の HTML の道具の自分の検査。文言のファイル（`.claude/skills/kiro-next/overview/roadmap-overview.strings.json`）とひな形（同じフォルダの `roadmap-overview.template.html`）の形、見本の roadmap（同じフォルダの `roadmap-overview-fixture/`）から読んだデータと組み立てた HTML が期待のとおりなこと、見本から 1 か所ずつ崩した入力が決まった名前で落ちることを確かめる。実物の `roadmap.md` は通さない（書き方が変わるたびに赤にしないため・2026-10-16 `areka-P0-roadmap-overview-html`。道具と文言・ひな形・見本は同じ日に `tools/` からスキルのフォルダへ移した）
- **段 `helper sync check`**（`tools/sync-helpers.ps1 -SelfTest`・段 `roadmap overview check` の後・ネットを使わない）と**最後の段 `helpers beside areka.exe`**（`tools/sync-helpers.ps1`・`-License` の段の後）: 明示のターゲットで建てた helper（段 `build i686 artifacts` と `build host-arch helper`）を `target\debug\areka-shiori-host.<arch>.exe` へ写し、写した先の機械の種類が名前の arch と合うかで合否を返す。x86 と今の機械の arch は必ず要り、ほかは建ててあれば置く。cargo の出力（接尾辞なしの `areka-shiori-host.exe`）には触れない。機械の種類の読みは `areka-shiori-client` の `helper_select::image_machine` と同じ規則。自分の検査の段 `sample fetch check` はこの後に回る
- **段 `package check`**（`tools/package.ps1 -SelfTest`・段 `puppet model fetch check` の後・ネットを使わない）: 梱包の道具の自分の検査。判定の関数（`Test-RunLog`・`Test-ZipContent`・`Read-PeInfo`・`Get-DeniedImports`・`Test-PackageArgs`）を、コミット済みの検体だけで回す（中身は `tools/package.selftest.ps1` と、それが読み込む MSIX の分 `tools/msix.selftest.ps1`）。梱包の道具は PowerShell 7.3 以上が要る
- **段 `store submit check`**（`tools/store-submit.ps1 -SelfTest`・段 `package check` の後・ネットを使わない）: ストアへ提出する道具の自分の検査
- **段 `winget pr check`**（`tools/winget-pr.ps1 -SelfTest`・段 `store submit check` の後・ネットを使わない）: winget へ PR を出す道具の自分の検査
- **段 `exe install check`**（`tools/exe-install.selftest.ps1`・段 `winget pr check` の後・ネットを使わない）: exe を机へ置く手順（`tools/exe-install.ps1`）の分かれ道を、`target\exe-install-selftest\` の下の偽の置き場と偽の確かめで回す。本物の置き場には触れない
- **段 `load flake check`**（`tools/load-flake.ps1 -SelfTest`・段 `exe install check` の後・ネットを使わない）: 揺れるテストの道具の自分の検査
- **段 `mouse input check`**（`tools/mouse-input.ps1 -SelfTest`・段 `load flake check` の後・ネットを使わない）: マウス入力の道具の自分の検査
- **段 `real run parts check`**（`tools/real-run.selftest.ps1`・段 `mouse input check` の後・ネットを使わない）: 帯と走りを包む道具の自分の検査。画面・入力・机に触らない
- **段 `app icon check`**（`tools/app-icon.ps1 -SelfTest`・段 `real run parts check` の後・ネットを使わない）: アプリアイコンの道具の自分の検査
- **段 `cursor art check`**（`tools/cursor-art.ps1 -SelfTest`・段 `app icon check` の後・ネットを使わない）: カーソルの絵の道具の自分の検査。コミット済みの出力が今の入力から組んだものと同じかを見るので、OS の更新で塗りが変わると赤になりうる
- **段 `impl check break`**（`tools/impl-check.selftest.ps1 break`・段 `cursor art check` の後・ネットを使わない）: 壊して戻す道具の自分の検査。`target\` の下に作る小さな作業木で回し、リポジトリのソースは書き換えない（次の 2 段も同じ）
- **段 `impl check warnings`**（`tools/impl-check.selftest.ps1 warnings`・段 `impl check break` の後・ネットを使わない）: 新しい警告を数える道具の自分の検査
- **段 `impl check rerun`**（`tools/impl-check.selftest.ps1 rerun`・段 `impl check warnings` の後・ネットを使わない）: 赤のテストを回し直す道具の自分の検査
- **段 `perf loop selftest`**（`tools/perf/perf-loop.ps1 selftest`・段 `impl check rerun` の後、`-License` の段の前）: 性能改善ループの道具の自分の検査。Python 3.11 以上が要る。昇格した机でも本物の採取をしない

**道具が端末へ出す文は ASCII だけ・端末の文字コードを書き替えない**（`tools/` と `tools/perf/` のスクリプト、スキルの中のスクリプト、workflow の `run:` の本文・子の中でも書き替えない）: 進みの表示・失敗の文・判定の結果の行・投げる例外の文は英語（ASCII）で書く。`[Console]::OutputEncoding` などの代入や `chcp` で端末を書き替えて逃げない。子のプロセスの出力を値として読む所（JSON・パス・版）は `tools/utf8-child.ps1` の `Invoke-Utf8Child` で UTF-8 のバイトとして読む。子の出力をそのまま写すだけの所は中身を書き替えない。写す所でも、子の出力を `2>&1 |` などパイプで受けて写すと端末の文字コードで解かれて化ける（932 の端末で `cargo deny` の罫線が `笏娯楳` のように崩れた）ので、`Invoke-Utf8Child` で読んでから行として写すか、パイプに通さず端末へ直接書かせる。注記・段の名前（workflow）・手順書の地の文は日本語のままでよい

**テストの門は手元のフルテスト（`tools/test-all.ps1`）のまま。ビルドと配布だけを GitHub Actions に乗せる**（公開のきっかけはタグ `v*` の push・`.github/workflows/release.yml`。x64 と arm64 の zip と SHA256、それに詳しいリリースノート（一つ前のタグからの本線の変更の一覧・`tools/release-notes.ps1`）を作って GitHub Release を公開する。Release の本文は、その版の見どころ（`doc/release-notes/v{版}.md`・版上げの PR で書く）と詳しいリリースノートへのリンクで、GitHub に一覧を作らせない。添付は zip 2 つ・`.sha256` 2 つ・`release-notes-v{版}.md` の 5 つ。見どころのファイルが無いか形が欠けていれば、組み立ての前に止まる。手で始めて公開しない試しの走りもある。ストアへ提出する `.msixupload` は走りの成果物に残し、Release には添付しない）。`release.yml` の成功の後は `store-winget.yml` が winget の PR とストアへの提出を行う（提出は変数 `STORE_SUBMIT` が `on` のときだけ）。`main` への PR では `pr-check.yml` がビルドと winget のマニフェストの検査だけを確かめ、何も公開しない（流れとやり直し方は `doc/release-flow.md`）。zip の起動確認（配布スクリプトの `-Check`）は窓を出すので CI では回さず、手元で通す（スキル `/release` の手順）。テストを GitHub Actions へ移すことは 2026-09-24 に検討して見送った（例外は窓も GPU も使わない 2 クレートの的のビルドの CI・Testing 節）。テストの主役は実窓・WUC・GPU 描画の GUI 層で、ホスト型の実行環境で同じ水準を確かめられる見込みが薄いため（デバッグビルドの `GraphicsCore::new()` は D3D11 デバッグ層を要求し、グラフィックス ツールが無ければ旗を外して作り直す——実 GPU が要る事情は変わらない等）。

## Development Environment

### Required Tools
- Rust 2024 Edition
- **対応する OS は Windows 11 以降**（WinUI3 の土台 `areka-reactor` が Windows App Runtime の 2.6.4 以上を使うため。Windows 10 で動かすための手当ては入れない）。コードの下限としては Windows.UI.Composition 対応・ブレンドの口 `ID2D1DeviceContext6::BlendImage` が要る（Windows 10 1903 より前では、`-source-atop` の語は `SOURCE_ATOP` で、それ以外のブレンドは `SOURCE_OVER` で描かれる）
- Visual Studio Build Tools（Windows SDKが必要）
- C++ のビルドの道具（MSVC・C++20。`nicxlive-sys` が同梱の C++ をビルドする。Linux では C++20 のコンパイラ）
- `cargo-deny`・`cargo-about`（全体テストの `-License` の段）
- Python 3.11 以上（全体テストの段 `perf loop selftest`）
- `bindgen-cli` と libclang（`tools/nicxlive-bindings.ps1` で束縛を作り直すか照合するときだけ。版と探す場所はこの道具の中に書いてある）

### マルチアーキテクチャ・ターゲット（host-32 トラック）
- 最終成果物は **x64＋arm64 ネイティブ両対応**、**i686 は 32bit SHIORI 駆動の helper のみ**（helper 自身は x86・x64・arm64 の 3 つで建てて配布物に入れる）（ターゲットは crate 境界で分離・`cfg` 分岐回避）
- rustup targets: `i686-pc-windows-msvc`（helper）／`aarch64-pc-windows-msvc`（arm64。VS2022 の `Microsoft.VisualStudio.Component.VC.Tools.ARM64` が必須＝無いと最終リンクのみ落ちる）
- **arm64 の配布 zip**（`tools/package.ps1 -Arch arm64`）に要る道具: rustup の `aarch64-pc-windows-msvc` と VS の `Microsoft.VisualStudio.Component.VC.Tools.ARM64`。部品の有無は `vswhere.exe` に問う（置き場は `%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe` で固定・PATH には載らない）。補助 exe（`areka-shiori-host`）は arm64 の zip でも i686 のまま
- **クロスターゲットのビルドは必ず PowerShell で**実行（Git Bash は GNU coreutils の `link.exe` が MSVC link を遮蔽しリンクエラー）
- **32bit 可搬性制約の適用範囲＝host-32 系（`areka-shiori-*`）のみ**。wintf/areka 本体（x64+arm64）の spec に i686 ビルド検証を課さない（`api.rs` の isize 契約で元々 i686 非対象）

### 環境変数と開発者の机の道具
- **本番の環境変数は `AREKA_` の名前空間でドメインの語で名付ける**（例: 根の `AREKA_ROOT`・`AREKA_USER_ROOT`・`AREKA_PROFILE_DIR`、MCP の待受の `AREKA_MCP_PORT`、有界の自動終了の `AREKA_APP_SMOKE_EXIT_MS`、利用者向けのメッセージボックスの告知を抑える `AREKA_NO_ALERT`（自動テストでモーダルが止まらないように。終わりの告知は `AREKA_APP_SMOKE_EXIT_MS` が立つ走行でも抑え、記録 `event="alert"` を残して即座に終了コード 1 で終える））。意味の正本は読む側のコードで、ここには並べ尽くさない
- **開発者の机に置く exe は環境変数の置き場所へ道具で置き直す**: 中継 `areka-mcp-bridge.exe` は `AREKA_MCP_HOME`（`tools/mcp-bridge-install.ps1`・上の rmcp の項）、机の貸し出しの `areka-impl-watch.exe` は `AREKA_IMPL_WATCH_HOME`（`tools/impl-watch-install.ps1`・手順は `doc/impl-watch.md`）。どちらも release で組み、走っているものは止めずに入れ替える
- **WinUI3 の土台（`areka-reactor`）の確かめの走りの入口 2 つ**（`crates/areka/src/reactor/env.rs` が読む・利用者向けの説明書と `--help` には載せず、外からの入力〔台本・MCP・SHIORI〕からは届かない。未設定・空は指定なし、読めない値は `warn!` を 1 件残して指定なし。効いた値は `info!` で 1 件残す）:
  - `AREKA_REACTOR_RUNTIME=absent`: Windows App Runtime の在否の確かめを「無い」に差し替える（土台は「使えない」で areka は今までどおり動く）。`areka.exe` を子として起こす試験は、`reactor_real_run.rs` の在る机の走りを除き、`real-run-kit` の `child_command` がこれと、子の `TEMP`／`TMP`（`target\` の下）を既定で渡す
  - `AREKA_REACTOR_TRIAL=<筋書き>:<x>,<y>`（筋書きは `cycle`・`block`・`pick`・`probe`・`info`・`readme`・`settings`・`tooltip`・`tooltip-cycle`。綴りは `名前:x,y`、例 `probe:x,y`）: 最小の消費者（項目 1 つのメニューの形の部品を橋を通して開き、閉じ、結果を記録する）を起こす。筋書き `info` は項目のメニューを開かず、バージョン情報の窓を開いて 10 秒後にもう一度開き（開いていれば前へ出す）、筋書き `readme` はバージョン情報の窓と最初の席の説明書の窓を開き、10 秒後に説明書の窓をもう一度呼ぶ。筋書き `settings` は最初の席の設定の窓をメニューから開くのと同じ道で開き、10 秒後にもう一度開く（前へ出す）。間の 10 秒は、1 回目の窓が開き終わるのを待つ長さ。筋書き `tooltip` は、点のそばに 4 つの文（短い文・3 行の文・切れ目の無い長い文・作業域の高さを越える文）のツールチップを 70 秒ずつ順に置き、`tooltip-cycle` は土台が使えてから 5 秒休み（areka の起動が前面を取り終えるのを待つ）、短い文を 2 秒出して 2 秒休むのを 20 回くり返す。部品を開く頼みの前には `reactor_trial_requested` を記録する。文章の窓は鍵ごとに 1 つで、バージョン情報と説明書は同時に開ける。土台が使えないときは何も出さず記録だけ残す。確かめの走りでだけ使い、ふだんの操作からは起きない
- 実物・実機の試験の入口（`AREKA_EMO2_REAL_RUN`・`AREKA_WINDOW_LINK_REAL_RUN`・`AREKA_REACTOR_REAL_RUN`〔`crates/areka/tests/reactor_real_run.rs` と `readme_markdown_real_run.rs`・排他テストの机で回す〕・`AREKA_WINDOW_REOPEN`〔開閉の回数・`window_reopen_real_run.rs`・どの走りも帯で包み、窓を開閉する走りは排他テストの机も取る〕・`AREKA_SHIORI_PASTA_DLL` など）は、無ければ飛ばす（Testing 節）
- アイコンを描き直したら `tools/app-icon.ps1` で寸法ごとの PNG 16 枚から `crates/areka/icon/` の `app.ico`・`tray.ico`・`icons.res` を作り直す（2026-10-16 `areka-P0-app-icon`）

### Common Commands
```bash
# Dev (サンプル実行): cargo run -p wintf --example taffy_flex_demo
# Build: cargo build -p areka
# Build (Release最適化): cargo build -p areka --release
# Test: cargo test
# Full test (DoD gate・i686 の準備込み・PowerShell): pwsh -NoProfile -File tools/test-all.ps1 [-Format] [-License]
```

## crates.io への公開

- **出すのは areka の外でも使える汎用のライブラリだけ**（今は `wintf`・`dola`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` の 5 つ。`wintf-winmsg-executor` は `wintf` の土台で、`nicxlive-sys`〔同梱の C++ と生の束縛〕は `nicxlive`〔安全な API〕の土台）。`areka` は crates.io の 0.0.1 が名前の確保だけで、本体と部品は出さない（利用者は配布の zip で入れる）
- **出さないクレートは `publish = false # 理由`** と、印と理由を同じ行に書く。この行を `[package]` の最後の行に置かない（cargo-about 0.9.2 は `license` を受け継ぐクレートでその辺りへ 1 行を差し込み、日本語の途中に当たると落ちる。LF の作業木で起きる）。**新しいクレートを足すときは `publish` の行と理由を必ず書く**（書き忘れは全体テストの段が止める）。`flele` は今は出さない。出すと決めたら、`publish = false` を外すときに `crates/flele/README.md` の導入の行（リポジトリを指す `git = …`）を版の指定に替える
- **確認は `tools/crates-io.ps1`**: 引数なし＝包むだけ（ネットを使わない）・`-Verify`＝組み立てまで（crates.io の索引を読む）・`-Pending`＝ワークスペースの版がまだ crates.io に無いクレートの名前だけを出す
- **全体テストの段はネットを使わない形で包む**（Testing 節の「ネットへ出るテストは常時テストに入れない」のまま）。組み立てまでの形は手順書と公開の段が使う
- **公開の段は `.github/workflows/crates-io.yml`**: タグ `v*` の push を自分で受け、同じタグの `release.yml` の回が緑で終わるのを待ってから出す（`release.yml` は呼ばない・`workflow_run` は crates.io の Trusted Publishing が断るので使わない）。やり直しは `workflow_dispatch`（Actions の画面の「Run workflow」に版を渡す）。crates.io への認証は Trusted Publishing だけ（長く使える鍵をリポジトリにも GitHub の秘密の置き場にも置かない）
- **版の数字の付け方**は `product.md`「版の付け方」
- **版を上げるときに動かすのは根の `Cargo.toml` の 4 行**（`[workspace.package]` の `version`・`[workspace.dependencies]` の `dola`・`wintf-winmsg-executor`・`nicxlive-sys` の `version`）と `Cargo.lock`。`=` を付けるのは `nicxlive-sys` の行だけで、パッチの版でも C の口が変わりうるため、`nicxlive` と同じ版だけを組ませる。各クレートの `Cargo.toml` は動かさない
- 手順書（Trusted Publishing の設定・やり直し・手元から出す予備の手順）は `doc/crates-io-publish.md`

## Key Technical Decisions

- **ECS採用**: 複雑なGUI要素の管理とヒットテストロジックをコンポーネントベースで実装
- **合成層（Windows.UI.Composition＝WUC・✅2026-07-02 移行完了）**: ハードウェアアクセラレーション合成の基盤。DComp（旧 `com/dcomp.rs`）から **Windows.UI.Composition（`Compositor`/`DesktopWindowTarget`/`CompositionDrawingSurface`＋`CompositionSurfaceBrush`）へ純粋等価移行完了**（interop は `com/wuc.rs`・resource は `ecs/graphics/wuc_resource.rs`・DispatcherQueue は既存 message pump に相乗り＝`DQTAT_COM_NONE`・`Commit()` 廃止→vsync tick の暗黙反映）。旧 `com/dcomp.rs`／`dcomp_resource.rs` は撤去済み。**WUC はスレッド親和ゆえ WUC を触る graphics schedule は UI スレッド固定**（`set_executor(SingleThreadedExecutor::new())`＝bevy 0.19 で `ExecutorKind` は撤去）。完了 spec: `.kiro/specs/completed/wintf-dcomp-to-wuc-migration/`。
- **透過の合成方式（旧「ULW 一択」結論を撤回・新方針確定・✅2026-07-05 撤去完了で GPU 合成単独へ）**: 伺か型マスコットは「別プロセスのウィンドウ上に乗り、透明ピクセル上のクリックをその別プロセスへ透過させる」のが中核要件。**現状の実装**は **GPU 合成（WUC）単独**＋クリックスルー機構（`WS_EX_TRANSPARENT` 動的トグル＋`WS_EX_LAYERED` 同伴フラグ＋当たり判定の α＝αマスク `AlphaMask::is_hit` か、emo の描画面では入れ物の 1 画素の α `HitTestMode::SurfaceAlpha`）で成立（全窓 `WS_EX_NOREDIRECTIONBITMAP` の GPU 合成窓固定）。旧 `CompositionMode` enum 切替基盤・COM ラッパー `com/ulw.rs` は `wintf-ulw-removal`（2026-07-05）で撤去済み。
  - **~~実質 ULW 一択~~ ← 撤回**: 先進坑 `pilot-clickthrough-alpha-toggle`（**✅ go 済み 2026-07-01・開発者承認**）が、**`WS_EX_TRANSPARENT` 動的トグル方式**（**表示層＝合成 visual/content と 当たり判定層＝HWND スタイルの二層分離**・別スレッドのカーソル監視＋αマスク連動）で **DComp/GPU 合成を維持したまま別プロセスクリック透過が成立**することを実証（他社 3D マスコット実績のある手段）。ULW（CPU ビットマップ）は GPU 合成と併用不可で「3D 描画を諦める踏み絵」だったが、その制約は解けた。
  - **決定済み方針**: ① 表示合成を **Windows.UI.Composition** へ（**✅ `wintf-dcomp-to-wuc-migration` 2026-07-02 完了**）、② 別プロセス透過は **`WS_EX_TRANSPARENT` 動的トグル**を wintf 本体へ（**✅ `wintf-clickthrough-alpha-toggle` 2026-07-02 完了**）、③ **ULW ルートは除去**（**✅ `wintf-ulw-removal` 2026-07-05 完了**・②完了でゲート解除済み。`compositor.rs`/`compositor_systems/`/`com/ulw.rs` 削除・`CompositionMode` collapse で GPU 合成単独へ）。
  - **不変の却下事項**: `WM_NCHITTEST`→`HTTRANSPARENT` はプロセス境界を越えず別プロセス透過に使えない。`SetWindowRgn` 方式は DComp 描画をクリップするため却下済み（旧 `_rejected/wintf-P0-click-through-rgn` は削除済み＝git 履歴 `9cb52526` に残る）。正本は `doc/compat-architecture.md`／`.kiro/steering/roadmap.md`。
- **DirectWrite**: 高品質な日本語テキストレンダリングと縦書き対応
- **Workspace構成**: フレームワーク、演出定義、実アプリを分離したモノレポ構成
- **Release最適化**: サイズ最適化（`opt-level='z'`, `lto=true`）でバイナリサイズを削減
- **UI スレッド基盤のクレ化（tokio 非依存・置換完了）**: メッセージループ・ウィンドウ生成・UI スレッド async・60Hz ECS tick 起床を、自作実装から `wintf-winmsg-executor` ベースへ**置換完了**（spec `wintf-winmsg-executor`・新 facade `WinApp`）。置換の時点では別のリポジトリのクレートを crates.io の版で使っていたが、2026-11-14 の spec `wintf-winmsg-executor-import` で置き場を木の中の `crates/wintf-winmsg-executor/` へ移した。`MessageLoop`/`block_on`/`spawn_local`/`util::Window<S>`（`new_ex`・wndproc 再入可）へ写像し、スレッド跨ぎ起床は `event_listener` で実現。tokio 非採用（`!Send` future を UI スレッド単一で実行）。背景重処理用 `WintfTaskPool`（`bevy_tasks` ＋ `world.spawn`）は別レイヤとして温存。ドラッグの同期 WM_WINDOWPOSCHANGED 再入に依存するため `new_checked_ex`（RefCell 再入阻止）ではなく `new_ex` を採用し、tick 二重実行は ECS ガード（`IS_TICK_FLUSH_IN_PROGRESS`＋`try_borrow_mut`）で防ぐ
- **レガシー UI 基盤の撤去（完了）**: 旧自作 `win_message_handler` / `win_thread_mgr` / `winproc` / `process_singleton` は spec `wintf-winmsg-executor` 完了に伴い**撤去済み**。メッセージ配送は `ecs/window_proc/` の `dispatch_window_message`、UI スレッド基盤は `runtime/` の `WinApp` facade を使用する
- **構造化ログ**: `tracing` を全体規約とし、subscriber初期化はアプリ層で行う
- **pasta は調査資料として同梱（2026-09-20 からビルド依存なし）**: `vendors/pasta/` は git サブモジュールのまま最新に保つが、`pasta_core` への依存と `[patch.crates-io]` は撤去済み（#166）。ビルドにもテストにもサブモジュールの取得は要らない
- **ukadoc互換ベースウェア戦略（2026-06-26）**: areka を ukadoc準拠の互換ベースウェア（SSP代替）として確立する。SERIKO/MAYUNA完全マップ＋さくらスクリプト優先度順。SERIKO/さくらスクリプトランナーは「タイミング特化の下位層 dola」の上に建てる上位層。SERIKOを平坦サブセットに内包する**階層サーフェスエンジン**（エレメント→別サーフェス定義参照・wintf visual-tree＋dola nested-storyboard）。SHIORI4 は shiori4 の C ABI・実体はどの版でも別プロセスの helper、過去互換=32bit Rustホスト（flat-C/HGLOBAL/charset/SAORI同居/自前IPC。**IPC は WM_COPYDATA 一本化＋再入 RESPONSE・x64⟷x86 を跨ぐのは生バイト列のみ**＝`areka-P0-host32-ipc` 2026-07-02 完了・3クレート `areka-shiori-host-ipc`／`areka-shiori-client`／`areka-shiori-host`）。詳細の正本は `doc/compat-architecture.md`
- **キーフレームの書き方は CSS の `@keyframes` に倣う**: 語と単位は ukadoc → CSS → 新しい語の順に選び、値を時間で変える仕組みと式は dola に 1 つだけ置く（CSS のイージングは `crates/dola/src/css_easing/`・再生の口は `runtime/facade_keyframe.rs`）。書き方を変えるときは `doc/keyframe-grammar.md` を先に直す
- **設定の項目の置き場所は `doc/settings-map.md` で決める**: 設定画面に項目を足す spec は、ページと見出しをこの地図に従って選ぶ
- **右クリックメニューは WinUI3 の `MenuFlyout`（`reactor-popup-menu`・Windows App Runtime の無い機械・出せなかったときは Win32 標準）**: 土台（`areka-reactor`）が使えるときは WinUI3 の `MenuFlyout` で出す。土台が使えない機械、または部品を開く仕事が失敗したときは、`CreatePopupMenu`＋`TrackPopupMenuEx`（`TPM_RETURNCMD`）の Win32 標準メニューを同じ計画・同じ点で出す（持ち主はキャラクター窓そのもの）。**自前の窓もオーナードローも持たない**（描画・キーボード操作・外側クリックで閉じる作法は WinUI3／OS 任せ＝α の表現力据え置き方針）。項目名は SHIORI リソースを照会し、会話できない状態や答えが無いときは既定名で出す。並び・まとめの見出し・区切り線の表は `crates/areka/src/menu/layout.rs`、固定の項目と見出しに当てる絵の表は `crates/areka/src/menu/icons.rs`（原本と割り当ては `crates/areka/menu-icons/README.md`）、WinUI3 の行の寸法は `crates/areka-reactor/src/reactor_thread/menu_row.rs` に置く。並びは両方のメニューに効き、絵と行の寸法は WinUI3 のメニューだけに効く。
- **シェルの面はファイル名の慣習でも建つ（2026-09-20・`areka-P0-shell-implicit-surface`）**: `surfaces.txt` に `element` 行が無くても `surface<数字>.png` を面の層 0 として認める（里々／YAYA 標準テンプレートの流儀）。`surfaces.txt` が無い・面を 1 つも定義しないシェルも面の画像だけで組む（画像も無ければ「シェルに面が 1 つも無い」の失敗）。
- **透過は宣言どおりに描き分ける（2026-10-05・`areka-P0-self-alpha-declaration`）**: シェルは descript.txt の `seriko.use_self_alpha` を読み込みのたびに、バルーンはフォルダ直下の descript.txt の `use_self_alpha` をバルーン 1 つにつき 1 回読む（面ごとの `balloons*s.txt` では上書きしない）。`1`／`true`＝α を使い、α の無い絵は**左上 1 画素と 32bit 完全一致の色を抜く**（許容幅 0）・`full`＝α を使い、α の無い絵は全面不透明・`0`＝α を捨てて全面不透明にしてから左上の色を抜く。**宣言が無い（読めない値を含む）ときは areka 独自の決まり**（開発者の裁定 2026-10-05・正典の既定 `0` には従わない）＝届いた画素に α<255 が在れば α、無ければ左上の色を抜く。動く絵は 1 枚目で決めて全コマに当てる。`.pna` は使わない（添えてあっても絵はそのまま描き、数を `warn!` で残す）。正規化は失敗せず、宣言を理由に絵を落とさない。扱いを決めるのは `Normalizer::plan` の 1 か所。`use_input_alpha`・`paint_transparent_region_black` は読まない。
- **ネットワーク更新の HTTP と MD5 は OS の機能で賄う（2026-09-23・`areka-P0-update-engine`）**: HTTP は WinHTTP、MD5 は CNG の `BCryptHash` で、**HTTP クレートも `md-5` も足さない**（外部クレートの追加 0）。`areka-update` の `Cargo.toml` の Windows の依存は `windows-core` だけで、WinHTTP と CNG は自分の非公開の束縛（`src/bindings.rs`・指示書 `areka-update.txt`）で呼ぶ。
- **外のものを開くのは OS の既定のアプリ（2026-10-06・`areka-P0-open-external-tags`）**: `\j`・`\![open,…]` の URL・ファイルは `ShellExecuteExW` で OS の関連付けに渡す。SSP の外部アプリの設定（ブラウザ・メーラーの指定など）は写さない（要望が出たら足す）。実在するファイルは先に `AssocQueryStringW` で動詞の関連付けを引き、無ければ開かずに断る（関連付けの無いファイルで「プログラムから開く」の窓を出さない）。OS へ渡す呼び出しは `crates/areka-session/src/readme/os_port.rs` の trait 1 つに閉じ、`crates/areka/src`・`crates/areka-session/src` で `ShellExecute` を綴るのはこのファイルだけ。テストは偽物の OS で回す。
- **検体は配布形 `.nar` のまま扱い、テストは窓口越しに引く**: 窓口は `sample-ghost-kit`（structure.md）・手順は `vendors/sample_ghost/README.md`。登記の行は 2 つの形＝**今の行**（書庫をリポジトリの `vendors/sample_ghost/*.nar` に置く）と **URL の行**（`areka-P0-sample-url-fetch` 2026-10-19・書庫をリポジトリへ入れない）。URL の行は開発者が管理する取り寄せ先の URL だけを登記し（ハッシュも大きさも持たない）、取り寄せ先は書庫の隣に sha256sum の形の `<URL>.sha256` を公開して書庫と一緒に差し替える。取り寄せの段 `tools/sample-fetch.ps1` が毎回ハッシュのファイルを取り、置き場の書庫が合わなければ書庫を取り直して、`target\` の下の置き場 `<target>\nar-samples\fetched\` に書庫とハッシュのファイルを置く＝**いつも最新の版を取る**（登記は版を固定しない・新しい版で壊れたことに気付くのが狙い）。窓口は通信せず、置き場の書庫が置き場のハッシュのファイルと合うときだけ使う。最初の URL の行は `pasta-in-windows`（窓際のぱすたさん）。第三者の検体は出どころとライセンスを同フォルダの README に登記し、**改変禁止のものは畳み直さず areka の配布物へも入れない**（`konnoyayame`）。配布物へ入れてよいのは CC0 の `StayseeBalloon`（配布物に同梱する選べるバルーン）のように再配布条件が明確なものだけ（既定バルーン `areka-balloon` は開発者が作った CC0 で、道具が書く）。**`THIRD-PARTY-NOTICES.md` は `cargo about` の自動生成で cargo 依存でない資産は載らない**ので、資産の出典告知は第三者向け README（`areka-P0-alpha-release-signoff`）が担う。

---
Document standards and patterns, not every dependency.

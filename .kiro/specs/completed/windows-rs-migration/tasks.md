# Implementation Plan

## 進め方の決まり（この spec の中だけ・要件 11）
- 層は L0（1）→ L1（2）→ L2（3）→ L3（4）→ L4（5）→ L5（6）→ 確かめ（7）の順。同じ層の `(P)` のタスクは並行のサブエージェントで回し、数をトークンを理由に減らさない。高速モードは使わない。
- 並行の実装係は席ごとに `CARGO_TARGET_DIR=target\wrm-lane-<n>`（層の中の席の番号 1〜8・層をまたいで使い回す）と、締めの見張りの `target\bindings-api-guard-<n>`。全体テスト・画素の比べは既定の `target\`、全体テストの見張りは `target\bindings-api-guard\`。
- `Cargo.toml` と `Cargo.lock` を直すのは 1.2・1.3・1.5・6.1 だけ。並行のタスクは `Cargo.toml` と `Cargo.lock` に触らない（並行の席が同じ `Cargo.lock` を書き合わないため）。
- crate の書き換えのタスクは、lib／main に非公開の `mod bindings;` を置き、書き換えで 1,000 行を超えたファイルは分ける。締めは共通: `cargo test -p <crate> --no-run` → `cargo test -p <crate>`（i686 を組む crate は `--target i686-pc-windows-msvc` でも）→ 自分の指示書を `dead_code` の警告に出た名で絞って作り直す（`cargo run -p tool-bindings -- <名>`）→ lib の的を持つ crate は `tools/bindings-api-guard.ps1 -Package <crate> -TargetDir target\bindings-api-guard-<席の番号>` が緑。0.62 から名前・引数の形・定数の値が変わった所はタスクの記録に書き、6.2 が集める。
- どのタスクも、ログの文言を変えず、試験を消さず無効にせず、`areka-parsers`・`areka-seriko` のファイルと `Cargo.toml` に触らない。触らないと組めないと分かったら止めて知らせる。

- [x] 1. L0: 土台（前の画素・道具・指示書・見張り）
- [x] 1.1 書き換えの前の画素を書き出す仕掛けを作り、前の画素を 1 回取る
  - `areka-emo-text` に `#[ignore]` の試験 2 本（書き出しと比べ）を、書き換えの前のコード（0.62）で書く。場面はゴーストのサーフェス・横書きのバルーンの文字・縦書きのバルーンの文字（下線と色の絵文字を含む）・合成の重なりの 4 つで、f16 の生のバイトを読み戻す
  - 書き出しの置き場は環境変数で `target\wrm-pixels\before` か `after` を選び、比べは場面ごとの違う画素の数を出して 1 つでも違えば赤（許容の幅なし）
  - 排他テストの机を取って書き出しを 1 回回し、`target\wrm-pixels\before` に 4 場面のファイルが在る状態で机を返す
  - _Dispatch: standard — 新しい試験の仕掛けを今の検体と読み戻しから組む_
  - _Requirements: 8.3, 11.6_

- [x] 1.2 束縛を作る道具の crate を置き、workspace の依存を 0.101 に替える
  - 公開しない道具の crate（依存は `windows-bindgen` 0.101 だけ）を足し、指示書の名の一覧・全部の作り直し・名指した指示書だけの作り直し・一時の置き場へ作ってバイトで比べる食い違いの確かめを持たせる。端末の文は ASCII だけ
  - workspace の依存の `windows-core`・`windows-numerics` を 0.101 へ替え、`windows-bindgen` 0.101 を足す（workspace の `windows` 0.62 の表は 6.1 まで残す）
  - 22 の crate の `Cargo.toml` から `windows` の依存を消し、`windows-core`（要る crate は `windows-numerics`）を `workspace = true` で引く形へ一度に替え、`Cargo.lock` を 1 回で更新する（`wintf-winmsg-executor` の直書きの機能も消す・`dola` は `cfg(windows)` の表のまま）。`Cargo.lock` に触るのは C37 でこの spec だけ
  - この後は書き換えていない crate が組めなくなる（作業のブランチの中だけ）
  - 試しの指示書 1 枚で、作り直しが束縛を書き、確かめが同じなら 0・違えば `drift:` の行と終了コード 1 を返すことを見せる
  - _Dispatch: standard — 設計が形を決めた道具を新しく組む_
  - _Requirements: 1.4, 1.6, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.8, 2.9, 10.4_

- [x] 1.3 全 crate の広い指示書を作り、全部の束縛を生成する
  - Windows の名前を使う crate ごとに、今のソースの走査から使う名前とインターフェース全体（メソッドを絞らない）の lib の指示書を作る。統合の試験か例が使う crate（`wintf`・`areka`・`areka-emo-text`・`areka-shiori-client`・`areka-actor`・`areka-placement`・`areka-runtime`・`pilot`）には試験の側の指示書も作る
  - 自前で COM を実装する `areka-emo-text` は実装する 3 つのインターフェースを点つきの `Windows.Win32.<名>` の形で名指し、それらと基は絞らない指定で書く。WinRT の型と 2 つに当たる名は点つきの修飾名で書く
  - 1.2 の試しの指示書を消し、道具の一覧に全部の crate の指示書を載せる（見張りの検体の指示書は 1.5 が足す）
  - 束縛が `windows-future`・`windows-collections` の型を名指すときは、それらの 0.101 を workspace の依存と使う crate の `Cargo.toml` に足し、記録に書く
  - `cargo run -p tool-bindings` 1 回で全部の束縛が出来、続けて確かめが緑になる
  - _Dispatch: standard — 全 crate の走査から名前の表を作る_
  - _Requirements: 1.6, 2.2, 2.4, 2.5, 2.6, 2.7_

- [x] 1.4 (P) 生成物を元の見張りから外し、束縛の公開の宣言の見張りを足す
  - 走査器に、指示書の出力先の行から生成物の道の集合を返す仕組みと、その数の逐語の定数を足す。数が合い、載る道がすべて在ることを確かめる試験を足す
  - 1 ファイル 1,000 行の見張りと同期の送信の見張りは、一覧に載る道だけを外す
  - 公開の `mod bindings` と束縛の道を含む公開の `pub use` を数え、0 件でなければ赤にする見張りを足す
  - `cargo test -p log-capture-kit` が、1.3 の生成物が在る作業木で緑
  - _Boundary: log-capture-kit_
  - _Depends: 1.3_
  - _Dispatch: standard — 既存の走査器に一覧と見張りを足す_
  - _Requirements: 3.4, 8.6_

- [x] 1.5 (P) 公開の口の見張りと較正の検体を作る
  - 日付つきの nightly を定数に 1 つ持ち、入っていなければ入れる 1 行を出して赤。rustdoc の JSON を `target\bindings-api-guard\` へ出し、python（標準ライブラリ・`-I`）が crate の根から公開の項を歩いて束縛の型を探す
  - `c_void` の許可表（取っ手の生の値の口だけ・1 項ずつ理由つき）と突き合わせ、表に無い所も表に在って出ない所も赤
  - 較正の検体（独立の package・`Cargo.lock` をコミット）に 6 つの漏れと 3 つの漏れでない物を置き、毎回の段の初めに判定がちょうど 6 つを拾うことを確かめる。検体の指示書を道具の一覧に足し、検体の束縛だけを作り直す
  - `-Package` で crate を絞れ、そのとき許可表の「表に在って出ない」の確かめは絞った crate の項だけに掛ける。`-TargetDir` で JSON の置き場を席ごとに替えられる（既定は `target\bindings-api-guard`）
  - 検体だけを相手に回して較正が緑になり、漏れを 1 つ消した検体では赤になること、`-Package` で絞ったときに絞らない crate の許可表の項で赤にならないことを見せる
  - _Boundary: tools の見張り, tool-bindings の検体の指示書_
  - _Depends: 1.3_
  - _Dispatch: standard, effort high — rustdoc の JSON を歩く判定を設計の規則どおりに組む_
  - _Requirements: 3.3, 3.5, 4.10_

- [x] 1.6 全体テストに食い違いと公開の口の 2 段を足す
  - `fmt --check` の後に、道具の確かめの段と公開の口の見張りの段を直列に足し、段の一覧の説明を直す
  - 段の一覧の表示に 2 段が並ぶ（この時点では書き換え前の crate が組めないので緑は求めない）
  - _Depends: 1.2, 1.5_
  - _Dispatch: mechanical — 既存の段の形に 2 行を足す_
  - _Requirements: 2.8, 3.3, 8.1_

- [x] 2. L1: 葉の crate の書き換え
- [x] 2.1 (P) `wintf-winmsg-executor` を束縛へ書き換える
  - 非公開の束縛を読み、`windows::` の道を書き換える。版の番号を変えず、自分の包みだけで組める
  - 窓の取っ手の生の値の口が許可表どおりで、締めの共通の確かめが緑
  - _Boundary: wintf-winmsg-executor_
  - _Dispatch: mechanical — 小さい crate の道の書き換え_
  - _Requirements: 1.1, 3.1, 3.2, 8.7, 11.1, 11.5_

- [x] 2.2 (P) `dola` を束縛へ書き換える
  - Windows の的だけで束縛を読み（`cfg(windows)`）、版の番号を変えない
  - 締めの共通の確かめと、Linux の的の `cargo check`（段 `dola non-windows check` と同じ）が緑
  - _Boundary: dola_
  - _Dispatch: mechanical — 小さい crate の道の書き換え_
  - _Requirements: 1.1, 3.1, 8.1, 8.7, 11.1_

- [x] 2.3 (P) SHIORI の葉（`areka-shiori-host-ipc`・試験の DLL 3 つ）を書き換える
  - 取っ手を作り直す本番の所を crate ごとに 1 か所に保ち、取っ手の `.cast()` を使わない
  - x64 と i686 の両方で締めの共通の確かめが緑
  - _Boundary: areka-shiori-host-ipc, areka-shiori-testdll 群_
  - _Dispatch: mechanical — 小さい crate の道の書き換え_
  - _Requirements: 1.1, 3.1, 6.2, 6.3, 11.1_

- [x] 2.4 (P) `areka-update` を書き換え、通信の方式の定数を同じ値で持つ
  - 0.101 のメタデータに無い HTTP・HTTPS の方式の定数を crate の中に 1・2 で持ち、値を単体の試験で固定する
  - 締めの共通の確かめが緑で、定数の試験が通る
  - _Boundary: areka-update_
  - _Dispatch: mechanical — 設計が値を決めた定数と道の書き換え_
  - _Requirements: 1.1, 3.1, 7.1, 11.1_

- [x] 2.5 (P) `crash-report-kit` と `real-run-kit` を書き換える
  - 締めの共通の確かめが両 crate で緑
  - _Boundary: crash-report-kit, real-run-kit_
  - _Dispatch: mechanical — 小さい crate の道の書き換え_
  - _Requirements: 1.1, 3.1, 11.1_

- [x] 2.6 (P) `areka-emo-atlas` を書き換える
  - 自分の WIC の呼び出しを自分の束縛で生のまま書き換え、`windows-core` の 0.101 系列を引く
  - 締めの共通の確かめが緑
  - _Boundary: areka-emo-atlas_
  - _Dispatch: mechanical — 道の書き換え_
  - _Requirements: 1.1, 3.1, 11.1_

- [x] 2.7 葉の上（`areka-shiori-host`・`areka-shiori-client`・`areka-actor`）を書き換える
  - `areka-shiori-client` は 0.101 のメタデータに無い `PROCESS_SYNCHRONIZE` を同じ値で持ち、単体の試験で固定する。試験の側の束縛を使う統合の試験も書き換える
  - 取っ手を作り直す本番の所を crate ごとに 1 か所に保つ
  - x64 と i686 の両方で締めの共通の確かめが緑（i686 の helper を含む）
  - _Depends: 2.1, 2.3_
  - _Dispatch: standard — 3 crate と試験の側の束縛・i686 の組み立てをまたぐ_
  - _Requirements: 1.1, 3.1, 6.2, 6.3, 7.1, 8.1, 11.1_

- [x] 3. L2: `wintf` の書き換え
- [x] 3.1 `wintf` の土台の型（取っ手・値・旗・定数）を入れる
  - 非公開の束縛を読み、取っ手の包み型 5 種（`WindowHandle` を `#[repr(transparent)]` にし、窓でない 4 種を足す）、値の型 4 種、窓の旗の型 3 種を設計の形で置く。公開の `From` と束縛の名の `pub use` を消す
  - スレッド名簿の権限の定数を同じ値で持ち、複製と待たない調べを書き換える
  - 単体の試験: 旗の型の組み合わせが 0.62 と同じ値・値の型が束縛の構造体と同じ大きさと並び・定数の値
  - 持ち主: 土台のファイルのほか、`src/` 直下の試験（`api_owner_chain_probe_tests.rs`・`api_owner_chain_nudge_probe_tests.rs`・`test_crash_report.rs`・`win_style_accept_files_tests.rs`）と `ecs/` の根のファイル（`mod.rs`・`app.rs`・`test_support.rs`）・`ecs/common/`・`ecs/dola/`
  - `cargo check -p wintf` の誤りのうち土台のファイル（`lib.rs`・`api.rs`・`numerics/`・`win_style.rs`・`ecs/types.rs`・`ecs/window/window_handle.rs`）に出るものが 0 で、足した単体の試験が書けている
  - _Dispatch: standard — 設計が形を決めた境界の型を置く_
  - _Requirements: 3.2, 4.8, 6.1, 7.1, 7.2, 7.3, 11.2_

- [x] 3.2 `wintf` の COM の module と包む構造体 23 種を入れる
  - 包む構造体 23 種を 1 つの非公開のマクロで並べ、どれも中身 1 つの `#[repr(transparent)]` で `new`・`as_interface`・`from_ref`・crate の中の `get` を持つ。`unsafe` には `// SAFETY:` を書く
  - D2D の 3 種に安全なメソッド 8 つを設計の署名で置き、中身は `pub(crate)` にした拡張の trait へ渡すだけにする。拡張の trait 12 はすべて `pub(crate)` にする
  - 工場の呼び出しは呼んでいる module の非公開の関数 1 つにまとめる。DirectWrite と WIC の拡張の trait を外から試していた統合の試験を、同じことを確かめる `src` の兄弟の単体の試験へ移す
  - `cargo check -p wintf` の誤りのうち `com/` に出るものが 0 で、移した単体の試験が書けている
  - _Dispatch: standard, effort high — 設計が形を決めた公開の境界を 23 種そろえて組む_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 4.6, 4.10, 8.5, 11.2_

- [x] 3.3 (P) `wintf` の `ecs/graphics/visual/` を書き換える
  - WinRT の基のクラスのメソッドは、作るときに基のインターフェースを 1 回取って並べて持つ（呼ぶたびの `.cast()` をしない）
  - 借りの受け口の関数は `&T`（`T: Interface`）で受け、関数の初めで自分の束縛の型へ読み替える
  - `cargo check -p wintf` の誤りのうち自分の module に出るものが 0。足りない名前は指示書を直さずタスクの記録に挙げる
  - _Boundary: wintf ecs/graphics/visual_
  - _Depends: 3.1, 3.2_
  - _Dispatch: standard — 設計の規則で書き換え、基のインターフェースの持ち方を組む_
  - _Requirements: 3.2, 4.5, 4.6, 5.1, 5.2, 5.3, 11.2, 11.3, 11.4, 11.5, 11.7_

- [x] 3.4 (P) `wintf` の `ecs/graphics/` の残り（直下と `systems/`）を書き換える
  - 借りの受け口（色と色の効果の関数ほか）を `&T` で受ける形へ替え、0.101 で `Send`／`Sync` を要するようになった Component・Resource に型ごとの `unsafe impl` と `// SAFETY:` を足す
  - `cargo check -p wintf` の誤りのうち自分のファイルに出るものが 0。足した `unsafe impl` の型を記録に挙げる
  - _Boundary: wintf ecs/graphics（visual を除く）_
  - _Depends: 3.1, 3.2_
  - _Dispatch: standard — 借りの受け口と Send の手当てを含む書き換え_
  - _Requirements: 3.2, 4.5, 4.6, 5.1, 5.2, 5.3, 5.6, 11.2, 11.5_

- [x] 3.5 (P) `wintf` の `ecs/window/`（取っ手の型を除く）を書き換える
  - 窓の旗は旗の型で渡し、取っ手は包み型で受ける。生の値から取っ手を作り直す所を取っ手の型と窓の手続きの外に作らない
  - `cargo check -p wintf` の誤りのうち自分のファイルに出るものが 0
  - _Boundary: wintf ecs/window_
  - _Depends: 3.1, 3.2_
  - _Dispatch: standard — 旗の型と取っ手の包み型への書き換え_
  - _Requirements: 3.2, 4.8, 5.1, 5.2, 6.1, 6.3, 7.3, 11.2, 11.5_

- [x] 3.6 (P) `wintf` の `ecs/window_proc/` を書き換える
  - `LRESULT`・`LPARAM`・`WPARAM` を整数で扱い、窓の手続きの中の取っ手の作り直しをこの module の中に留める
  - `cargo check -p wintf` の誤りのうち自分のファイルに出るものが 0
  - _Boundary: wintf ecs/window_proc_
  - _Depends: 3.1, 3.2_
  - _Dispatch: mechanical — 整数の別名と道の書き換え_
  - _Requirements: 3.2, 6.1, 6.3, 11.2, 11.5_

- [x] 3.7 (P) `wintf` の `ecs/widget/` と `ecs/layout/` を書き換える
  - モニターの範囲を返す trait の戻りを `RectI` に替える
  - `cargo check -p wintf` の誤りのうち自分のファイルに出るものが 0
  - _Boundary: wintf ecs/widget, ecs/layout_
  - _Depends: 3.1, 3.2_
  - _Dispatch: standard — 文字の描画の部品と配置の書き換え_
  - _Requirements: 3.2, 4.8, 4.9, 5.1, 5.2, 11.2, 11.5_

- [x] 3.8 (P) `wintf` の `ecs/` のほかの module（clickthrough・cursor・drag・pointer・tooltip・world）を書き換える
  - カーソルは `CursorHandle` で、モニターは `MonitorHandle` で受け渡す
  - `cargo check -p wintf` の誤りのうち自分のファイルに出るものが 0
  - _Boundary: wintf ecs の残りの module_
  - _Depends: 3.1, 3.2_
  - _Dispatch: mechanical — 取っ手の包み型と道の書き換え_
  - _Requirements: 3.2, 4.8, 5.1, 5.2, 11.2, 11.5_

- [x] 3.9 (P) `wintf` の `runtime/` と例を書き換える
  - 例は試験の側の束縛を非公開に読み、公開の口と包む構造体を使う
  - `cargo check -p wintf` の誤りのうち `runtime/` に出るものが 0、例のファイルに `windows::` の道が 0（例の組み立ては 3.11）
  - _Boundary: wintf runtime, examples_
  - _Depends: 3.1, 3.2_
  - _Dispatch: standard — 実行の骨格と例の書き換え_
  - _Requirements: 3.2, 5.1, 5.2, 11.2, 11.5_

- [x] 3.10 (P) `wintf` の統合の試験を書き換える
  - D2D の拡張の trait を外から試していた試験を、包む構造体の安全なメソッドを試す形に書き換える。ほかの試験は試験の側の束縛を読む
  - 試験のファイルに `windows::` の道が 0、試験の関数の数が書き換えの前と同じ（3.2 が単体の試験へ移した分を除く）。組み立てと緑は 3.11
  - _Boundary: wintf tests_
  - _Depends: 3.1, 3.2_
  - _Dispatch: standard — 安全なメソッドへの試験の書き換え_
  - _Requirements: 8.5, 11.2, 11.5_

- [x] 3.11 `wintf` の締め（組み立て・試験・指示書の絞り・見張り）
  - 3.3〜3.10 が挙げた足りない名前を指示書に足し、組み立てと全試験を緑にする。確保の檻（描画の木の確保の試験）も緑
  - lib と試験の側の指示書を `dead_code` の警告で絞って作り直し、使っていない名前の警告を 0 にする
  - `tools/bindings-api-guard.ps1 -Package wintf` が緑（漏れ 0・`c_void` の表どおり）
  - _Depends: 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 3.10_
  - _Dispatch: standard, effort high — 並行の書き換えを 1 つの組み立てに束ねる_
  - _Requirements: 2.6, 2.10, 3.1, 3.3, 4.11, 5.4, 8.2, 8.4, 8.5, 8.6_

- [x] 3.12 参照の数の試験を置く
  - 試験の側の束縛の COM の参照の数を `AddRef`／`Release` の戻りで読む補助を作り、包む構造体（DirectWrite の書式・実 GPU の D2D のデバイス）・借りの受け口（DirectWrite のレイアウト・実 GPU の D2D のデバイス）・`from_ref`（実 GPU のデバイスコンテキストで `set_transform`・ビットマップを `draw_bitmap` へ）の前と後を比べる
  - 実 GPU の部分は本物の GPU で回し、全部の場合で前と後の参照の数が同じで緑
  - _Dispatch: standard — 設計が場合を決めた実物の COM の試験_
  - _Requirements: 4.6, 4.7_

- [x] 4. L3: 文字と描画の crate の書き換え
- [x] 4.1 `areka-emo-present` を書き換える
  - 長く持つ COM は包む構造体で受け、描く間だけ借りる COM は借りの受け口で受ける。D2D の拡張の trait の呼び出しを包む構造体の安全なメソッドへ替え、生のメソッドの呼び出しは自分の束縛で生のまま書く
  - 確保の檻（描画の節の確保の試験）を含めて締めの共通の確かめが緑
  - _Dispatch: standard — 境界の型への受け渡しの書き換え_
  - _Requirements: 3.1, 3.2, 4.1, 4.5, 4.6, 4.11, 5.1, 5.2, 8.2, 8.4, 11.5_

- [x] 4.2 (P) `areka-emo-text` の本番のコードを書き換える
  - 自前の COM の実装 3 つ（下線の記録・字の描き手・試験の字の記録）を 0.101 の `#[implement]` で `_Impl` の戻りと出の引数の形へ書き換える
  - 文字の COM と字の並びの D2D は自分の束縛で生のまま呼び、`GetClusterMetrics` の 2 回呼びを非公開の関数 1 つにまとめる。D2D の拡張の trait の呼び出しは包む構造体の安全なメソッドへ、借りる DC は `from_ref` で見る
  - 書式を作る関数の引数・向きの欄・測りが読む設定を増やさない（増えたら控えの鍵に同じ欄を足す）
  - `cargo check -p areka-emo-text --lib` の誤りが 0
  - _Boundary: areka-emo-text src_
  - _Depends: 4.1_
  - _Dispatch: standard, effort high — COM の実装の書き換えと文字の測りを含む_
  - _Requirements: 3.1, 3.2, 4.5, 4.6, 5.1, 5.2, 5.5, 8.8, 11.5_

- [x] 4.3 (P) `areka-placement` を書き換える
  - モニターの範囲は `RectI` で、取っ手は包み型で受け、公開の口に COM を出さない今の 0 を保つ
  - 例を試験の側の束縛へ書き換え、締めの共通の確かめが緑
  - _Boundary: areka-placement_
  - _Depends: 4.1_
  - _Dispatch: standard — 値の型と取っ手の包み型への書き換え_
  - _Requirements: 3.1, 3.2, 4.8, 4.9, 6.2, 11.5_

- [x] 4.4 (P) `crates/pilot` を書き換える
  - 例を自分の試験の側の束縛で書き換え、`pilot-windows-rs-next` には触らない
  - `crates/pilot` の例の試験が緑
  - _Boundary: pilot_
  - _Depends: 4.1_
  - _Dispatch: mechanical — 例の道の書き換え_
  - _Requirements: 1.1, 8.1, 11.5_

- [x] 4.5 `areka-emo-text` の試験と例を書き換え、締める
  - 統合の試験と例（1.1 の画素の試験を含む）を試験の側の束縛へ書き換える
  - 締めの共通の確かめが緑（今の下線・字の位置・実 GPU の読み戻しの試験を含む）
  - _Depends: 4.2_
  - _Dispatch: standard — 試験の側の束縛と画素の試験の書き換え_
  - _Requirements: 5.5, 8.3, 8.5, 11.5_

- [x] 5. L4: 本体と残りの crate
- [x] 5.1 (P) `areka-runtime` を書き換える
  - カーソルは `CursorHandle::from_raw` で作り、公開の口に束縛の型を出さない
  - 自分のファイルに `windows::` の道が 0（組み立てと緑は 5.5）
  - _Boundary: areka-runtime_
  - _Dispatch: standard — 境界の型への書き換え_
  - _Requirements: 3.1, 3.2, 4.8, 5.1, 5.2, 6.2, 11.5_

- [x] 5.2 (P) `areka-input` を書き換える
  - 公開の口に COM を出さない今の 0 を保ち、値か自前の型で渡す
  - 自分のファイルに `windows::` の道が 0（上の crate が組めるまで型の確かめはできないので、組み立てと緑は 5.5）
  - _Boundary: areka-input_
  - _Dispatch: mechanical — 道と値の型の書き換え_
  - _Requirements: 3.1, 3.2, 4.9, 11.5_

- [x] 5.3 (P) `areka-session` を書き換える
  - 取っ手を作り直す本番の所を申し送りの 1 か所に保ち、`windows_core::Result`／`Error` を綴りだけ替えて使う
  - 自分のファイルに `windows::` の道が 0（組み立てと緑は 5.5）
  - _Boundary: areka-session_
  - _Dispatch: standard — 取っ手の 1 か所と公開の口の書き換え_
  - _Requirements: 3.1, 3.2, 4.9, 6.2, 6.3, 11.5_

- [x] 5.4 (P) 本体 `crates/areka` を書き換える
  - 本番・試験・例を、lib の束縛と試験の側の束縛で書き換える
  - 自分のファイルに `windows::` の道が 0（組み立てと緑は 5.5）
  - _Boundary: areka_
  - _Dispatch: standard — 本体の書き換え_
  - _Requirements: 3.1, 3.2, 5.1, 5.2, 11.5_

- [x] 5.5 本体と残りを依存の順に組み立てて締める
  - `areka-runtime` → `areka-input` → `areka-session` → `areka` の順に締めの共通の確かめを回し、誤りを直す。本体の確保の檻も緑
  - 4 crate の組み立てと試験が緑で、各指示書の使っていない名前の警告が 0
  - _Depends: 5.1, 5.2, 5.3, 5.4_
  - _Dispatch: standard — 鎖の依存を順に束ねる_
  - _Requirements: 2.10, 4.11, 5.4, 8.2, 8.4, 8.5, 8.6_

- [x] 6. L5: 撤去・数え・文書
- [x] 6.1 `windows` 0.62 を撤去する
  - workspace の依存の `windows` 0.62 の表だけを消し、どの crate の `Cargo.toml` にも `windows` が残っていないことを確かめる。`Cargo.lock` に `windows` 0.62 が無く、`windows-core` 0.62 は `iana-time-zone` が引く分だけ
  - `cargo tree -p areka -e normal -i windows --offline` と `areka-shiori-host` の同じ問いが空で、ワークスペースが組める
  - `git diff main --stat -- crates/areka-parsers crates/areka-seriko` が空（ウェーブの約束どおり触っていない）
  - _Dispatch: mechanical — manifest の行を消す_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 10.1, 10.2, 10.4, 10.5_

- [x] 6.2 (P) 着地の数えを取り、記録に残す
  - 数えのスクリプト（python・標準ライブラリ）の全文と結果を `research.md` の節「着地の数え」に書く: 完了の条件 A・B・C、使っていない名前の警告（組み立ての形ごと）、公開の口の一覧と見張りの 0 件、`Send`／`Sync` の 11 と足した型、取っ手の作り直しと `.cast()`、0.62 から変わった所の一覧（各タスクの記録を集める）
  - aarch64 の的で `cargo check -p areka -p areka-shiori-host` を回し、通ったことを書く
  - 節に全項目が手順と結果つきで並ぶ
  - _Boundary: research.md_
  - _Dispatch: standard — 数えのスクリプトを作り結果を集める_
  - _Requirements: 1.8, 2.10, 4.10, 5.4, 6.4, 7.4, 8.9, 9.4_

- [x] 6.3 (P) 技術の文書と先進坑の記録を直す
  - `tech.md` の Windows の API の依存・束縛の作り方・境界の受け渡しの形・公開の口の見張り・`windows_core::Result` の記述と、`structure.md` の crate の一覧と COM の持ち方を直す
  - 先進坑の記録の隣に公開版で変わった所の別のファイルを書き、README から 1 行で指す。「判定」の欄は埋めない
  - 2 つの steering と 2 つの記録のファイルが直っている
  - _Boundary: steering, pilot-windows-rs-next の記録_
  - _Dispatch: mechanical — 設計が中身を決めた文書の書き換え_
  - _Requirements: 9.2, 9.3, 10.3_

- [x] 7. 確かめ
- [x] 7.1 全体テストを排他テストの机で 1 回回す
  - `tools/test-all.ps1 -Format -License` を机で回し、`THIRD-PARTY-NOTICES.md` が作り直される。走りの間は 7.2 の準備とレビューを並べる
  - 全段（食い違い・公開の口・i686・pilot の例・wintf の例・dola の非 Windows・crates.io の公開前）が緑
  - _Dispatch: mechanical — 決まった全体の走り_
  - _Requirements: 2.8, 3.3, 8.1, 8.2, 8.7, 9.1, 11.6_

- [x] 7.2 後の画素を取り、前と比べる
  - 排他テストの机で書き出しを `target\wrm-pixels\after` へ 1 回回し、比べの試験で 4 場面の違う画素が 0
  - 終わったら `target\wrm-lane-*` と `target\bindings-api-guard-*` を消す（`target\bindings-api-guard\` は残す）
  - _Depends: 1.1, 4.5_
  - _Dispatch: mechanical — 決まった試験を回す_
  - _Requirements: 8.3, 11.5, 11.6_

## Implementation Notes
- 1.1: 画素の書き出しは wintf の `SurfaceReadback::read_all`（pub(crate)・8 ビットへ直す）を使えないので、WUC の描画面を `CopySurface` で写して f16 のまま読む。合成の重なりは `OwnSurface`＋`ComposeMode::F16` の持ち主の下で描く。後の比べが赤なら、まず同じコードで 2 回書き出して場面が同じバイトを出すかを確かめる
- 1.3: 指示書は lib 20 枚・試験の側 7 枚。`areka-actor`・`pilot` は src が Windows の名を使わないので試験の側だけ。`areka-placement.dev` は作らない（例が使うのは `windows_core::Result` だけで束縛の名が 0）
- 1.3: `wintf.txt` の `DisplayInformation` は `::AdvancedColorInfoChanged` に絞った（絞らないと `IDisplayInformation3::DiagonalSizeInInches` が設計の外の `windows-reference` を引く）。0.101 では事件の名 1 つで add_／remove_ の両方が出て、戻りは `windows_core::EventRevoker`（`display_info.rs` は token の代わりに revoker を持つ形へ・0.62 から変わった所）。`AdvancedColorInfoChanged` は `IDisplayInformation5` にあり、クラスの Deref は `IDisplayInformation` までなので cast が要る
- 1.3: `windows-future`・`windows-collections` 0.101 を workspace と `wintf`・`areka-emo-text` に、`windows-numerics` を `pilot` の `[dependencies]` に足した。締めの絞りで束縛が名指さなくなったら、6.1 で使わない `windows-*` の依存も消す（後のタスクは `Cargo.toml` を直せないため 6.1 が見回る）
- 1.3: 0.101 のメタデータに無く指示書から外した名（各 crate のタスク向け）: 0.62 の旗の newtype（`WINDOW_STYLE`・`WINDOW_EX_STYLE`・`SET_WINDOW_POS_FLAGS`・`WINDOW_LONG_PTR_INDEX`・`GET_WINDOW_CMD`・`SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS`・`MOUSE_EVENT_FLAGS`・`KEYBD_EVENT_FLAGS`・`VIRTUAL_KEY`・`DUPLICATE_HANDLE_OPTIONS`・`GENERIC_ACCESS_RIGHTS`・`WIN32_ERROR`・`MENU_ITEM_FLAGS`・`MESSAGEBOX_RESULT`・`MESSAGEBOX_STYLE`・`MULTI_BYTE_TO_WIDE_CHAR_FLAGS`・`HANDLE_FLAGS`・`THREAD_ERROR_MODE`・`GLOBAL_ALLOC_FLAGS`・`SEND_MESSAGE_TIMEOUT_FLAGS`・`WINHTTP_OPEN_REQUEST_FLAGS`）は整数の別名と定数へ。無い定数 `THREAD_SYNCHRONIZE`（wintf・areka-shiori-client.dev）・`PROCESS_SYNCHRONIZE`（areka-shiori-client・pilot.dev）・`WINHTTP_INTERNET_SCHEME_HTTP(S)`（areka-update）は crate の中で同じ値で持つ。`INPUT_0` は 0.62 だけの共用体の名。名の走査は正規表現なので、マクロの中だけで使う名は漏れうる（各 crate のタスクで足す）
- 1.4: 束縛の公開の宣言の見張りは凍った別のワークスペース `crates/pilot/examples/pilot-windows-rs-next/` を外す（そこには意図した公開の宣言が 3 つ在り、無くなれば赤にする試験つき）。`GENERATED_BINDINGS_COUNT` は `crates/` の下を指す `--out` の数（検体の指示書は `tools/` を指すので数えない）
- 2.2: `QueryUnbiasedInterruptTimePrecise` は 0.62 の `fn() -> u64` から 0.101 で `fn(*mut u64)` に変わった（0.62 から変わった所）
- 束縛の試験だけの名前（設計の「着地の数え」2.10・research D-8）: src の単体の試験だけが使う名前は lib の束縛に残し、`mod bindings;` に `dead_code` の allow（`cfg_attr` を含む）を付けない。lib だけの組み立てに出る警告は試験だけの名前として数と名をタスクの記録に書き、lib の試験の組み立て（`cargo check -p <crate> --lib --profile test`、bin だけの crate は `--bins --profile test`）での警告を 0 にする。手書きの `link!` で束縛の外に宣言し直さない
- 2.6: 試験だけの名（lib だけの組み立ての警告 24）: `COINIT`・`COINIT_MULTITHREADED`・`RPC_E_CHANGED_MODE`・`WINCODEC_ERR_PALETTEUNAVAILABLE`・`IEnumString::Next`・`GetMetadataQueryReader`・`GetEnumerator`・試験の `GUID_WICPixelFormat*` 18。0.62 から変わった所: WIC の取り出しは `HRESULT`＋出の引数（`GetPixelFormat`・`GetSize`・`CopyPixels` はポインタと長さ・`HasAlpha`・`SupportsTransparency`）、`CoCreateInstance` は `Option<I>` の出の場所と `&I::IID`（null は手書きの `E_POINTER` へ）、`COINIT_MULTITHREADED` は i32
- 1.5: 見張りの nightly は `nightly-2026-12-08`。rustdoc は `--document-private-items` で回す（無いと `impl From<bindings::X> for Pub` が JSON から落ちる）。自分の crate の trait の impl は trait が公開の口に在るときだけ歩く。検体は 6 つの漏れと 3 つの漏れでない物。対象は lib の指示書と lib の的を持つ 19 crate。`-Package` は `a,b` の形で複数。並行の席は共有の検体を書き換えない（他の席の較正が赤になる）。Git Bash から `-TargetDir target\x` を渡すと逆斜線が落ちるので PowerShell から回す
- 列挙の兄弟の定数は指示書で `Type::{Variant}`（例 `APTTYPE::{APTTYPE_MTA}`）と書けば使う変種だけが出る（windows-bindgen 0.101 の `filter`）。兄弟の定数の警告を「落とせない」として残さない
- 2.7: 生の値から取っ手（HWND・HMODULE とも）を組み直す本番の所は crate に 1 つの非公開の汎用関数 `handle_from_raw<T>(raw: *mut c_void) -> *mut T` に通す（`.cast()` は使わない）。arch で門を掛けた試験だけが使う名は、mod を `#[cfg(test)]` にして試験の fn を `cfg_attr(not(target_arch = "x86"), ignore = "…")` にし、x64 の単体試験の組み立てでも使われる形にする
- 2.7 試験だけの名: host 24（ATOM…WNDPROC・WM_APP を含む）・client 13。0.62 から: `WAIT_OBJECT_0` は `NTSTATUS(0)` で `.0 as u32` と比べる・Result を返した関数は生の BOOL／HANDLE（`.ok()`・`is_null()`＋`Error::from_thread()`・`== -1`）・`ERROR_ACCESS_DENIED` は `io::Error::last_os_error().raw_os_error()`・`MultiByteToWideChar` 等はポインタと長さ・`PROCESS_SYNCHRONIZE`／`THREAD_SYNCHRONIZE` は `0x0010_0000` を手で持つ
- 3.1: windows-numerics 0.101 は欄の名を小文字にした（`Matrix3x2.M11`→`m11`・`Vector2.X`→`x`）。`Matrix3x2`・`Vector2` を触る後のタスク（wintf の残り・`areka-emo-*` ほか）はすべて直す。`HRESULT::from_win32`／`.to_hresult()` は無い（`HRESULT::from_components(1, 7, code)` か `io::Error::last_os_error()`）
- 3.1: `WindowHandle::from_raw` は公開（外の crate の試験の支えが `WindowHandle { hwnd }` で偽の取っ手を作っていたため・design を合わせた）。外の crate・wintf の試験は `WindowHandle::from_raw(p)` へ書き換える。`apply_click_through`／`apply_layered_companion` は `pub(crate)` に閉じた（research 11.5 の 384 行の行き先は 6.2 で「閉じる」に付け替える）。生成物に `clippy::type_complexity` が 1 件出る（3.11 で扱いを決める）
- 3.2: `d3d11_create_device` の `padapter` は落とした（呼び手はみな None・research 11.5 の `IDXGIAdapter` の借りの受け口の行は 6.2 で「引数を落とした」へ付け替える）。`watch_advanced_color(WindowHandle, impl Fn() + Send + Sync + 'static)`（`Sync` が増え戻りは `()`）・token を持ち Drop で vtable の `RemoveAdvancedColorInfoChanged` を呼ぶ（`EventRevoker` は失敗を黙って捨てるため）・`?hwnd` の欄は `0x…` で出る。試験だけの名: `GUID_WICPixelFormat*` 17・`WINCODEC_ERR_PALETTEUNAVAILABLE`。マクロの `pub(crate) fn get` が使われない種で dead_code になれば 3.11 でマクロの `get` に理由つきの allow を付ける。wintf の公開の口の要約は 3.3〜3.10 に渡した
- 3.11: 表示の構成の名前は bitfield の読み書きの関数を `--filter` で絞れないので、別の指示書 `wintf.display_config.txt` と非公開の `mod bindings_display_config;`（理由つきの `dead_code` の allow）へ分けた（`mod bindings` は試験の組み立てで使っていない名前の警告 0）。束縛の allow に `clippy::type_complexity` を足した（生成物の `TypedEventHandlerBox`）。`ecs::world::cost_diag::QueryThreadCycleTime`（手書きの公開の `link!`）は束縛の非公開の名へ移した（research 11.5 の 389 行は 6.2 で「閉じる」へ）。そのため公開の `ThreadHandle` は crate の中でも外でも使う所が無い（`get` に理由つきの allow）。試験だけの名（lib だけの組み立ての警告 128・メソッドの警告 11 は 22 個をまとめて出すので名は 139）: 定数 88 = `D2D1_BLEND_MODE_{COLOR, COLOR_BURN, COLOR_DODGE, DARKEN, DARKER_COLOR, DIFFERENCE, DIVISION, EXCLUSION, HARD_LIGHT, HARD_MIX, HUE, LIGHTEN, LIGHTER_COLOR, LINEAR_BURN, LINEAR_DODGE, LINEAR_LIGHT, LUMINOSITY, MULTIPLY, OVERLAY, PIN_LIGHT, SATURATION, SCREEN, SOFT_LIGHT, SUBTRACT, VIVID_LIGHT}` 25・`D2D1_COMPOSITE_MODE_{DESTINATION_IN, DESTINATION_OUT, DESTINATION_OVER, SOURCE_IN}`・`D2D1_INTERPOLATION_MODE_{ANISOTROPIC, CUBIC, MULTI_SAMPLE_LINEAR}`・`D2D1_DEFAULT_FLATTENING_TOLERANCE`・`D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT`・`D2D1_TEXT_ANTIALIAS_MODE_GRAYSCALE`・`GUID_WICPixelFormat{128bppPRGBAFloat, 128bppRGBAFloat, 16bppBGRA5551, 24bppBGR, 32bppBGR, 32bppPRGBA, 32bppRGBA, 32bppRGBA1010102, 32bppRGBA1010102XR, 40bppCMYKAlpha, 48bppRGB, 64bppBGRA, 64bppPBGRA, 64bppPRGBA, 64bppRGBA, 64bppRGBAHalf, 8bppGray}` 17・`SW_{HIDE, MINIMIZE, RESTORE, SHOWNA, SHOWNOACTIVATE}`・`WS_{BORDER, CAPTION, CHILD, EX_ACCEPTFILES, OVERLAPPEDWINDOW}`・`WM_{QUERYENDSESSION, QUIT, TIMER, USER}`・`MOUSEEVENTF_{LEFTDOWN, LEFTUP}`・`VK_{F10, SPACE}`・`ERROR_{ACCESS_DENIED, INVALID_WINDOW_HANDLE}`・`COINIT_APARTMENTTHREADED`・`DQTAT_COM_ASTA`・`DUPLICATE_SAME_ACCESS`・`DXGI_FORMAT_R8G8B8A8_UNORM`・`GA_ROOT`・`GCLP_HMODULE`・`GPTR`・`GW_OWNER`・`HTCAPTION`・`INPUT_MOUSE`・`MONITOR_DEFAULTTOPRIMARY`・`PM_REMOVE`・`TTM_GETTEXTW`・`WA_ACTIVE`・`WICBitmapCacheOnDemand`・`WINCODEC_ERR_PALETTEUNAVAILABLE`、型 29 = 構造体と共用体 `ACTCTXW`・`DLLVERSIONINFO`・`GUITHREADINFO`・`HARDWAREINPUT`・`HBRUSH__`・`INPUT`・`INPUT_0`・`KEYBDINPUT`・`MOUSEINPUT`・`MSG`・`WNDCLASSEXW`、別名 `ATOM`・`DLLGETVERSIONPROC`・`FARPROC`・`HBRUSH`・`HGLOBAL`・`INT_PTR`・`LANGID`・`LPDWORD`・`LPINPUT`・`LPMSG`・`PCACTCTXW`・`PGUITHREADINFO`・`SIZE_T`・`ULONG_PTR`・`USHORT`・`WNDENUMPROC`・`WNDPROC`・`WORD`、メソッド 22 = `ICompositionDrawingSurface::{AlphaMode, PixelFormat}`・`ICompositionGeometricClip::Geometry`・`ICompositionRoundedRectangleGeometry::{Offset, Size}`・`ID2D1Bitmap::GetPixelFormat`・`ID2D1Factory::{CreateRoundedRectangleGeometry, CreateEllipseGeometry, CreateWicBitmapRenderTarget}`・`ID2D1Geometry::FillContainsPoint`・`ID2D1RenderTarget::{SetTextAntialiasMode, GetMaximumBitmapSize}`・`IDWriteTextFormat::{GetReadingDirection, GetFlowDirection}`・`IDWriteTextLayout::{GetFontSize, GetDrawingEffect, GetOverhangMetrics}`・`IVisual::{Clip, Offset, Opacity, Size, TransformMatrix}`・`IWICImagingFactory::CreateBitmap`。試験だけが呼ぶ関数（`GlobalAlloc`・`SendInput` など）は `link!` の宣言に警告が出ないので、この数に入らない
- 3.12: DirectWrite のレイアウトを借りて受ける公開の関数が wintf に無いので、レイアウトの借りの受け口の場合は試験の中の `layout_max_width<T: Interface>(&T)`（外の crate が書く形）で置いた。実 GPU の参照の数の試験は今の wintf の実 GPU の試験と同じく `#[ignore]` なし・`_on_real_gpu` の名で普段の `cargo test` で回る。`draw_bitmap` の場合は D2D がまとめの間に持つ参照を除くため `EndDraw` の後に数を読む
- 5.1: `ShellCursorAssets::cursor_for` は `Option<CursorHandle>` を返す（areka-input が受ける形）。試験だけの名: `APTTYPE`・`APTTYPEQUALIFIER`・`APTTYPEQUALIFIER_NONE`・`APTTYPE_MTA`・`CoGetApartmentType`・`COINIT_APARTMENTTHREADED`・`RPC_E_CHANGED_MODE`・`S_OK`・`S_FALSE`・`SWP_NOACTIVATE`・`SWP_NOSIZE`・`SWP_NOZORDER`、`PostQuitMessage`（spine は `cfg(any(test, feature = "test-support"))` で、試験の側の束縛は lib から届かないので lib の束縛に置く）。例 collision-probe の取っ手の作り直しは非公開の `hwnd_of` の 1 か所
- 5.3: 本番の取っ手の作り直しは `os_window_rect` の `key.0 as HWND` の 1 か所。`DPI_AWARENESS_CONTEXT` の無効の判定は 0.62 の `is_invalid()`（null か -1）から `is_null()` へ（`SetThreadDpiAwarenessContext` の失敗は NULL だけなので動きは同じ・6.2 の数えに入れる）。`MESSAGEBOX_RESULT` は i32。`GetLocalTime` は非公開の `local_time()` 1 つ。試験の支えの機能（`test-support`）だけが使う `PeekMessageW`・`MSG`・`ID2D1Device`・`TranslateMessage`・`DispatchMessageW`・`PM_REMOVE`・`COINIT_MULTITHREADED` は lib の束縛に置く（lib だけの組み立てでだけ警告になる試験だけの名）
- 4.2: `IDWriteFactory2`→`IDWriteFactory` と `ID2D1Bitmap1`→`ID2D1Image` の読み替えは `.cast()` から Deref の借りへ替えた（基のインターフェースへの QueryInterface は失敗しないので `device_err("QueryInterface(IDWriteFactory)")` の道は通らない道だった・6.2 で「失敗しない基への読み替えに替えた」と数える）。`GetClusterMetrics` の 2 回呼びは非公開の `cluster_metrics` 1 つ。下線の塗りは描画の効果の `ID2D1Brush` なので生の `FillRectangle`。lib だけの束縛の警告 328 と指示書の絞り（`DWRITE_E_TEXTRENDERERINCOMPATIBLE` を含む）は 4.5 で行う
- 4.4: pilot の例は、バイナリごとに非公開の `handle_from_raw<T>` を 1 つ置き、生の値から取っ手への作り直し（`msg.hwnd`・`wparam as HDROP`・`hwnd_from_u32` ほか）は全部そこを通す（shiori-host-32 と helper は `#[path]` で両方が読む `ipc.rs` の 1 つ）。`PROCESS_SYNCHRONIZE` はメタデータで引けないので同じ値の `SYNCHRONIZE`。pilot の Cargo.toml に lib の的の「使っていない依存」の警告（`event-listener`・`windows-numerics`・`wintf-winmsg-executor`）が出る（6.1 で見る）
- 4.5: lib の指示書は列挙の兄弟を `Type::{Variant}`・インターフェースを `I::{メソッド}` に絞り、`DWRITE_E_TEXTRENDERERINCOMPATIBLE` と `Windows.System.DispatcherQueueController`（試験は wintf の包みを使う）を落とし、`IDWriteTextLayout1::{SetCharacterSpacing}`・`ID2D1Device::{}` を足した。`IDWriteFontFace4::{GetGlyphImageFormats}` は別の指示書 `areka-emo-text.font_face4.txt` から非公開の `mod bindings_font_face4;`（理由つきの `dead_code` の allow）へ分けた（`filter` はメタデータの名で多重定義の両方を出し、本番が使う引数なしの `GetGlyphImageFormats2` は Rust の名なので書けない・design の「指示書と束縛」に 1 項足した・指示書は 30）。`mod bindings` は lib の試験の組み立て（`--lib --profile test`）の束縛の警告 0。試験と例の指示書 `areka-emo-text.dev.txt` もインターフェースを `I::{メソッド}`・WinRT の類を `Class::{}`（`SpriteVisual::{get_Brush}`）・`D2D1_BITMAP_OPTIONS` を `Type::{Variant}` に絞った（生成物 6,238 行→1,123 行・試験と例の全部で使わない名 0）。純粋層の走査の禁じる字に `bindings::` を足した。試験だけの名（lib だけの組み立ての警告 35・名は 53）: 定数と型 22 = `COINIT`・`COINIT_MULTITHREADED`・`D2D1_BITMAP_OPTIONS_{CANNOT_DRAW, CPU_READ}`・`D2D1_BUFFER_PRECISION_{16BPC_FLOAT, UNKNOWN}`・`D2D1_DRAW_TEXT_OPTIONS_NONE`・`D2D1_MAP_OPTIONS_READ`・`DISPATCHERQUEUE_THREAD_APARTMENTTYPE`・`DQTAT_COM_{ASTA, NONE}`・`DWORD`・`DWRITE_FACTORY_TYPE`・`DWRITE_FACTORY_TYPE_SHARED`・`DWRITE_FONT_STRETCH_CONDENSED`・`DWRITE_FONT_WEIGHT_{BLACK, LIGHT, MEDIUM}`・`DWRITE_LINE_SPACING_METHOD_DEFAULT`・`DWRITE_MEASURING_MODE_NATURAL`・`DXGI_FORMAT_R16G16B16A16_FLOAT`・`LPVOID`、メソッド 31 = `Compositor::{new, IActivationFactory}`・`ID2D1Bitmap::{GetPixelFormat, CopyFromBitmap}`・`ID2D1Bitmap1::{Map, Unmap}`・`ID2D1CommandList::Close`・`ID2D1DeviceContext::{GetTarget, GetRenderingControls}`・`ID2D1RenderTarget::GetTransform`・`IDWriteFont::GetMetrics`・`IDWriteFontFace::GetGlyphIndices`・`IDWriteFontList::GetFont`・`IDWriteTextFormat::{GetTextAlignment, GetParagraphAlignment, GetReadingDirection, GetFlowDirection, GetLineSpacing}`・`IDWriteTextLayout::{GetMaxWidth, GetMaxHeight, GetFontFamilyNameLength, GetFontFamilyName, GetFontWeight, GetFontStretch, GetStrikethrough, GetTypography, HitTestTextPosition, HitTestTextRange}`・`IDWriteTextLayout1::SetCharacterSpacing`・`IDWriteTypography::{GetFontFeatureCount, GetFontFeature}`。試験は工場を `shared_factory()`（束縛の `IDWriteFactory2`）で作り、包みは `as_interface` で借りる。クラスタの寸法は `#[cfg(test)]` で見せた非公開の `cluster_metrics`。構造の檻は `create_text_format` の本文が `text_format` へ移ったので `pub(crate) fn text_format(` を切り出し、純粋層の走査の外の一覧に `bindings.rs` を足した
- 5.5 areka-runtime: 試験の支えが `WucGraphicsResource::new` に包みの `D2D1Device` を渡して組めなかったので、`ID2D1Device::{}` を指示書に足し `d2d.as_interface::<crate::bindings::ID2D1Device>()` で渡す（`frame_test_support`・`film_playback_e2e_tests`）。試験だけの名（lib だけの組み立ての警告 11・名 11）: `APTTYPE`・`APTTYPEQUALIFIER`・`APTTYPEQUALIFIER_NONE`・`APTTYPE_MTA`・`COINIT_APARTMENTTHREADED`・`RPC_E_CHANGED_MODE`・`SWP_{NOACTIVATE, NOSIZE, NOZORDER}`・`S_FALSE`・`S_OK`（関数 `CoGetApartmentType`・`PostQuitMessage` は `link!` の宣言なので警告に出ず数に入らない）。`--lib --profile test` の束縛の警告 0
- 5.5 areka-input: 直し無しで組め、lib だけの組み立ても `--lib --tests` も束縛の警告 0（試験だけの名 0）
- 5.5 areka-session: 直し無しで組めた。試験だけの名（lib だけの組み立ての警告 34・名 34、`test-support` を付けた lib では 28）: `COINIT_MULTITHREADED`・`DPI_AWARENESS`・`DPI_AWARENESS_CONTEXT_{SYSTEM_AWARE, UNAWARE}`・`GWL_EXSTYLE`・`HMENU`・`HMENU__`・`HMODULE`・`HMONITOR`・`HMONITOR__`・`HWND_MESSAGE`・`IDCANCEL`・`IDOK`・`LPMSG`・`LRESULT`・`MDT_EFFECTIVE_DPI`・`MONITOR_DEFAULTTONEAREST`・`MONITOR_DPI_TYPE`・`MSG`・`PM_{NOREMOVE, REMOVE}`・`POINT`・`QS_SENDMESSAGE`・`SWP_{NOACTIVATE, NOZORDER}`・`TASKDIALOG_MESSAGES`・`TDM_CLICK_BUTTON`・`TIMERPROC`・`UINT_PTR`・`WM_NULL`・`WNDENUMPROC`・`WS_EX_TOPMOST`・`WS_POPUP`・`WS_VISIBLE`（`test-support` で使われるのは `COINIT_MULTITHREADED`・`LPMSG`・`LRESULT`・`MSG`・`PM_REMOVE`・`POINT` の 6）。`--lib --profile test` の束縛の警告 0
- 5.5 areka: 試験の `start_preparing` の取っ手を `WindowHandle::from_raw(null_mut())` へ、`OwnedMenu` の Drop の `DestroyMenu` は 0.101 で生の BOOL を返すので 0.62 の `Owned<HMENU>` と同じく結果を捨てる（`let _ =`）。`roots/pick.rs` の `CoCreateInstance` が成功して出の場所が空のときの誤りを `E_FAIL` から `E_POINTER` へ（2.6 の決まりにそろえた・0.62 から変わった所）。開く関数の綴りの構造の試験は、生成した `bindings.rs` が `ShellExecuteExW` を宣言して数えに入ったので、名が `bindings.rs` のファイルを走査から外した（宣言だけで呼ばない）。指示書から `LPARAM`・`WPARAM` を落とした（生成物は同じ）。試験だけの名（bin だけの組み立ての警告 13・名 15）: 定数 9 = `E_ACCESSDENIED`・`GENERIC_READ`・`GUID_WICPixelFormat32bppRGBA`・`IDC_{CROSS, HELP}`・`MF_BYPOSITION`・`WICBitmapDitherTypeNone`・`WICBitmapPaletteTypeCustom`・`WICDecodeMetadataCacheOnDemand`、メソッド 6 = `IWICBitmapDecoder::GetFrame`・`IWICBitmapSource::{GetSize, CopyPixels}`・`IWICFormatConverter::Initialize`・`IWICImagingFactory::{CreateDecoderFromFilename, CreateFormatConverter}`。`--bins --tests` の束縛の警告 0
- 6.1: ルートの `[workspace.dependencies.windows]`（0.62）を撤去。使われなくなった `windows-future` を wintf・areka-emo-text・ワークスペースの表から外した（grep で参照 0）。`windows-core` 0.62 は iana-time-zone 経由だけで残り、`cargo tree -p areka` / `-p areka-shiori-host` の `-i windows` は該当なし。areka-emo-text の `windows-collections` も参照 0 なので外した。試験と例だけが使う wintf の `windows-collections`（IIterable への cast）と pilot の `windows-core`・`windows-numerics`・`event-listener`・`wintf-winmsg-executor`（lib は空）は `[dev-dependencies]` へ移し、使わない依存の警告は 0。
- 5.5: 確保の檻 `a_long_talk_leaves_nothing_beyond_a_short_one` の 5 回に 1 回の赤は移行と無関係の、檻が入ったときからある競合（`hold_fence` が答えを受けてすぐ受け口を捨て、std mpsc の通り道 512＋96 B が kanade のスレッドで区間の外に解放される）。返信端が落ちるのを上限つきで待ってから区間を閉じる形に直した（閾値・再試行・ignore は変えない）。区間の中で相手のスレッドと共有した物を手放して終わる檻は、相手が手放したのを見届けてから閉じる
- 7.1: 全体テスト（`-Format -License`）の初回は 2 段だけ赤。束縛の公開の見張りの試験が `areka-emo-text/tests/support/mod.rs` の `pub mod bindings` を拾った（`pub(crate)` へ）のと、`tool-bindings` の `publish = false` に理由の注が無かった（crates.io の公開前の確かめ）。どちらも直して該当の段を机の外で緑にし、`wintf.dev` の作り直しの後の `cargo test -p wintf` も緑。ほかの段（見張り・i686・dola の非 Windows・deny・about）は初回で緑
- 7.2: 後の画素は 4 場面とも違う画素 0（ghost 298158・horizontal 48574・vertical 39606・overlap 2304）
- 完了時にその場で解決: 基のインターフェースへの QueryInterface（`.cast()`）10 か所を Deref の借りへ替えた（`wintf` `com/wic.rs` 3・`ecs/layout/hit_region/mod.rs` 2・`ecs/widget/bitmap_source/systems.rs` 1・`ecs/graphics/color_effects.rs` 1・`visual/draw/clip_geometry.rs` 1、`areka-emo-atlas` `decode/wic_arm.rs` 2・持つ値が要る所は `(*x).clone()`）。`id_target.rs` の `IUnknown` は装置の同一性を比べるので QueryInterface のまま（理由の注を 1 行足した）・`emit_read.rs` の `ID2D1Bitmap1` は派生への読み替えなので残した。試験と例の束縛の `#[allow(dead_code, …)]` 30 か所に `reason` を足した。research 12.3・12.4 を数え直した（本番の `.cast()` 83→73・com-qi 51→41）

# 設計: windows-rs-migration

## Overview

**目的**: areka の全部の crate を、アンブレラの `windows` クレート 0.62 から、`windows-core` 0.101 と crate ごとの非公開の束縛へ、PR 1 本で入れ替える。利用者に見える動き（描画・文字・窓・入力・配置・SHIORI の受け渡し）は変えない。着地すると、`windows-text`（縦書き）と `windows-reactor` を使う後の spec が始められる。

**使う人**: areka の開発者。束縛に名前を足すときは指示書を 1 行直して道具を回し、crate をまたいで COM を渡すときは包む構造体か借りの受け口のどちらかを使う。手を抜いた形（束縛の型を公開の口に出す・束縛を公開する・指示書と束縛の食い違い）は全体テストが赤にする。

**変えること**: 今は全部の crate が同じ `windows` 0.62 の型を共有し、`wintf` の公開の口に `windows` の型がそのまま出ている（rustdoc の JSON の数えで 233 項・`research.md` 11.5）。入れ替えの後は、束縛の型は crate の外へ出ず、crate の境界には `wintf` が定める包む構造体・取っ手の包み型・自前の値の型・整数だけが出る。

### Goals
- `crates/` のどこにも `windows` 0.62 が無く（完了の条件 A・B・C）、`windows-core` と共通の crate が 0.101 の 1 系列にそろう。
- 束縛は道具 `tool-bindings` が指示書から作り、各 crate にコミットされ、全体テストが食い違いを赤にする。
- crate をまたぐ COM の受け渡しは包む構造体と借りの受け口の 2 つだけで、QueryInterface も AddRef も足さない。
- 束縛の型が公開の口に出ると全体テストが赤になる。
- 今の試験はすべて緑で、実 GPU の画素が前と後でバイトで一致する。

### Non-Goals
- `areka-emo-text` の `windows-text` の採用（`emo-text-windows-text`）・`windows-reactor` の採用。
- 描画・文字・窓・入力・配置・SHIORI の受け渡しの動きを変えること。
- `windows-composition` への乗り換え・上流のフォークや `[patch]`・`--full`／`--sys` の形。
- `windows-rs-boundary-prep` が済ませた下ごしらえの作り直し。
- crates.io への公開（v0.2.0 のリリースで行う）。

## Boundary Commitments

### This Spec Owns
- 束縛を作る道具 `crates/tool-bindings`（指示書・`main.rs`・食い違いの確かめの `--check`）と、各 crate の束縛（`src/bindings.rs`・試験の側の `tests/support/bindings.rs`）。
- crate をまたぐ COM と Win32 の値の受け渡しの形: `wintf::com::shared` の包む構造体 23 種（どれも `from_ref` を持ち、描画の 3 種は安全なメソッドを持つ）、`wintf` の取っ手の包み型 5 種、自前の値の型 4 種、旗の型 3 種、借りの受け口の書き方。
- 公開の口の見張り（`tools/bindings-api-guard.ps1`・`tools/bindings_api_guard.py`・検体 `tools/bindings-api-guard-fixture/`）、束縛の公開の宣言の見張り、生成物を元の見張りから外す仕組み。
- 全部の crate（本番・試験・例・i686 の helper・`crates/pilot`）の書き換えと、`windows` 0.62 の撤去（workspace と各 crate の `Cargo.toml`・`Cargo.lock`）。
- 参照の数の試験・実 GPU の画素の比べの試験・着地の数えの記録（`research.md` の節「着地の数え」）。
- `THIRD-PARTY-NOTICES.md`・`.kiro/steering/tech.md`・`.kiro/steering/structure.md` の該当の記述、先進坑の記録の隣の別のファイルと README の 1 行。

### Out of Boundary
- `windows-text`・`windows-reactor` の採用と、座標を指定するメニューやツールチップ。
- `areka-parsers`・`areka-seriko` のファイルと `Cargo.toml`（触らずに組める。触らないと組めないと分かったら止めて知らせる）。
- `seriko-legacy-pattern-format` が挙げたファイル、網羅台帳 `assets.toml` と `doc/COMPAT_ARCHITECTURE.md` の既存の行。
- `pilot-windows-rs-next` の中のコードと `Cargo.toml`（別のワークスペースの凍った記録・数えに入れない）。
- 共通の文書（`.kiro/steering/workflow.md`・スキル）。
- 先進坑の記録の「判定」の欄（開発者が下す）。

### Allowed Dependencies
- `windows-core`・`windows-numerics`（と束縛が名指すときだけ `windows-future`・`windows-collections`）の 0.101 系列。workspace の `[workspace.dependencies]` に 1 つずつ書き、各 crate は `workspace = true` で引く。
- `windows-bindgen` 0.101 は `tool-bindings` だけが引く（ほかの crate の依存に入れない）。
- 見張りの段は nightly の rustdoc（`cargo +nightly rustdoc … --output-format json`）と python 3（標準ライブラリだけ・`python -I`）を使う。どちらも開発の機械に入っている前提（python は `tools/perf` が既に全体テストで使う）。
- crate の依存の向きは今のまま（`wintf` → 文字と描画 → 本体）。包む構造体・取っ手・値の型は `wintf` が定め、上の crate が使う。下の crate（`wintf-winmsg-executor`・`dola`・SHIORI の側）は `wintf` の型を使わない。

### Revalidation Triggers
- 包む構造体・取っ手の包み型・値の型・旗の型の形（`new`・`as_interface`・`from_ref`・安全なメソッド・`as_raw`・`from_raw`・欄）を変えたとき: `emo-text-windows-text` と `windows-reactor` 待ちの spec、`wintf` を使う全 crate。
- 束縛を持つ crate を足す・減らすとき: 指示書・`tool-bindings` の一覧・生成物の数の定数・見張りの crate の並び。
- `windows-core` の系列を上げるとき: 全 crate を一斉に（要件 1.4）。指示書の名と定数の値の照合をやり直す。
- nightly の rustdoc の JSON の形式が変わり、見張りの較正が赤になったとき: 判定の python。
- 見張りが使う日付つきの nightly を上げるとき: `tools/bindings-api-guard.ps1` の定数を 1 行直し、`rustup toolchain install <新しい日付の nightly>` の後に較正と全体の段を 1 回回して緑を確かめ、同じコミットに入れる。
- `areka-emo-text` の書式を作る関数の引数・`DirectionRecipe` の欄・測りが読む書式の設定を増やすとき: `ProbeCond`（要件 8.8）。

## Architecture

### Existing Architecture Analysis
- 全 crate が `[workspace.dependencies]` の `windows` 0.62（27 の機能）と `windows-core` 0.62 を引く。`wintf` の公開の口には COM 85 項・取っ手 43 項・構造体 46 項・旗と列挙 40 項が `windows` の型のまま出る（`research.md` 10.6）。12 の拡張の trait（`D2D1DeviceContextExt` ほか）が `windows` の COM の型そのものに impl されている。
- `windows-rs-boundary-prep` が済ませたこと: 描画の一族の外の crate の公開の口の `windows` の型は 0、生の値から取っ手を作り直す所は crate ごとに 1、取っ手の `.cast()` は 0、COM の受け手は `'static + Send + Sync`、COM を持つ自前の型 11 に明示の `Send`／`Sync`。
- 見張りの置き場は `crates/log-capture-kit/tests/`（走査器 `workspace_scan/mod.rs`）。1 ファイル 1,000 行の見張りと同期の送信の見張りが `crates/**/*.rs` を読む。
- 確保の檻（`idle-alloc-churn`）が描画と待機の確保の数を固定している。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    ToolBindings[tool-bindings] --> Instr[instruction files]
    Instr --> LibBind[crate src bindings]
    Instr --> DevBind[crate tests support bindings]
    LibBind --> WintfLib[wintf]
    LibBind --> EmoLib[emo text present atlas]
    LibBind --> UpperLib[runtime placement session input areka]
    LibBind --> LeafLib[executor dola shiori update kits]
    WintfLib --> Shared[shared wrappers handles values flags]
    Shared --> EmoLib
    Shared --> UpperLib
    ApiGuard[bindings api guard] --> WintfLib
    ApiGuard --> EmoLib
    ApiGuard --> UpperLib
    ApiGuard --> LeafLib
    DriftCheck[tool-bindings check] --> LibBind
    DriftCheck --> DevBind
```

**Architecture Integration**:
- 選んだ形: crate ごとの非公開の束縛＋`wintf` が定める境界の型（上流の `windows-canvas`・`windows-text` の作法）。共有の束縛の crate は作らない（brief の決まり）。
- 境界の分け方: 束縛は crate の中だけ。crate の外へは、COM なら包む構造体か借りの受け口、取っ手なら包み型、Win32 の構造体なら自前の値の型、列挙と旗なら整数（`wintf` の窓の 3 種だけ旗の型）。
- 保つもの: crate の依存の向き・ECS の Component と Resource のスレッドの使い方・ログの文言・`windows_core::Result` を Windows の API の境界で使う決まり（綴りだけ `windows_core::` へ）。
- 新しい部品の理由: `tool-bindings`＝要件 2・`wintf::com::shared` ほか＝要件 4・見張り＝要件 3 と 8.6・画素と参照の数の試験＝要件 8.3 と 4.7。
- steering との合い: `tech.md` の「COM のライフタイムを厳密に」「Windows API の境界は `windows_core::Result`」を保つ。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Windows の API の土台 | `windows-core` 0.101・`windows-numerics` 0.101（必要なら `windows-future`・`windows-collections` 0.101） | COM の土台・共通の型（`Result`・`Error`・`HRESULT`・`GUID`・`Interface`・`BOOL`・`HSTRING`・`Matrix3x2`） | `windows` 0.62 と `windows-core` 0.62 の workspace の依存を外す |
| 束縛の生成 | `windows-bindgen` 0.101（`tool-bindings` だけ） | 指示書から minimal＋`--dead-code` の束縛を作る | 生成物は `rustfmt --edition 2024`・LF で整形される（`research.md` 11.2） |
| 見張り | nightly の rustdoc の JSON・python 3（標準ライブラリ） | 公開の口を歩いて束縛の型を探す | 型つきの `rustdoc-types` は使わない |
| 全体テスト | `tools/test-all.ps1` | 段を 2 つ足す（食い違い・公開の口） | 段は直列のまま |

## File Structure Plan

### Directory Structure
```
crates/tool-bindings/                     # 束縛を作る道具（publish = false・依存は windows-bindgen だけ）
├── Cargo.toml
└── src/
    ├── main.rs                           # 指示書の一覧・作り直し・--check（std だけ）
    ├── <package>.txt                     # lib の束縛の指示書（crate 1 つに 1 枚・例: wintf.txt）
    ├── <package>.dev.txt                 # 試験と例の側の束縛の指示書（要る crate だけ・例: wintf.dev.txt）
    └── bindings-api-guard-fixture.txt    # 見張りの検体の束縛の指示書

crates/<package>/src/bindings.rs          # 生成物（コミット・手で直さない）。lib.rs／main.rs が非公開の `mod bindings;` で読む
crates/<package>/tests/support/bindings.rs  # 試験と例の側の生成物（統合の試験と例が #[path] で非公開に読む）

crates/wintf/src/com/shared.rs            # 包む構造体 23 種と、それを並べる crate の中のマクロ・描画の 3 種の安全なメソッド
crates/wintf/src/ecs/window/window_handle.rs  # WindowHandle（#[repr(transparent)] に）と CursorHandle・MonitorHandle・ModuleHandle・ThreadHandle
crates/wintf/src/ecs/types.rs             # RectI・PointI・ColorF を足す（SizeI・Size・Point・Rect は既存）
crates/wintf/src/numerics/aabb.rs         # RectF を足し、Aabb の中身を RectF に
crates/wintf/src/win_style.rs             # WindowStyleFlags・WindowExStyleFlags・SetWindowPosFlags を足す

tools/bindings-api-guard.ps1              # 全体テストの段: 較正→rustdoc の JSON→判定（端末の出力は ASCII）
tools/bindings_api_guard.py               # 判定（公開の口を歩く・許可表・較正の期待）
tools/bindings-api-guard-fixture/         # 較正の検体（[workspace] を持つ独立の package・Cargo.lock をコミット）
├── Cargo.toml
├── Cargo.lock
└── src/{lib.rs, bindings.rs}

crates/log-capture-kit/tests/bindings_visibility_guard_test.rs  # 束縛の公開の宣言と出し直しが 0（要件 3.4）
crates/wintf/tests/com/boundary_refcount_test.rs                # 参照の数（要件 4.7・実の DirectWrite と実 GPU の D2D）
crates/areka-emo-text/tests/pixel_snapshot_real_gpu.rs          # 実 GPU の画素の書き出しと比べ（#[ignore]・要件 8.3）
crates/pilot/examples/pilot-windows-rs-next/PUBLIC_0101_CHANGES.md  # 公開版で変わった所（要件 9.3）
```

### Modified Files
- `Cargo.toml`（根）— `[workspace.dependencies]` の `windows` の表を消し、`windows-core`・`windows-numerics` を 0.101 に、`windows-bindgen` 0.101 を足す（`tool-bindings` だけが引く）。
- `Cargo.lock` — `windows` 0.62 が消え、0.101 の系列が入る（C37 で触るのはこの spec だけ）。
- 22 の crate の `Cargo.toml` — `windows` の依存を消し、`windows-core` ほかを `workspace = true` で引く。`dola` は `[target.'cfg(windows)'.dependencies]` のまま `windows-core` を引く。`wintf`・`dola`・`wintf-winmsg-executor` の版の番号は変えない。
- 各 crate の `lib.rs`／`main.rs` — `mod bindings;`（非公開・名の規約の lint を `allow` し、`dead_code` は許さない）。`dola` は `#[cfg(windows)]` をつける。
- 各 crate の `.rs`（462＋`crates/pilot` 41 から `pilot-windows-rs-next` を除く）— `windows::` の道を `crate::bindings::` に、`windows::core::` を `windows_core::` に、0.62 の形を minimal の形に書き換える（下の「書き換えの規則」）。
- `crates/log-capture-kit/tests/workspace_scan/mod.rs` — 生成物の道の一覧（指示書の `--out` から読む）と、その数の逐語の定数 `GENERATED_BINDINGS_COUNT`。
- `crates/log-capture-kit/tests/file_length_guard_test.rs`・`sync_send_guard_test.rs` — 生成物の一覧に載る道だけを走査から外す。
- `crates/log-capture-kit/tests/workspace_scan_test.rs` — 生成物の一覧の数が定数と合い、載る道がすべて在ることを確かめる。
- `crates/wintf/src/com/{d2d,dwrite,wic,wuc,d3d11}.rs` — 拡張の trait を `pub(crate)` にする（未決の問い 2）。`d2d` の 3 つは包む構造体の安全なメソッドの中身として crate の中で使い続ける。
- `crates/wintf/tests/com/d2d_ext_test.rs`・`tests/graphics/surface_systems_test.rs` — D2D の拡張の trait の呼び出しを包む構造体の安全なメソッドへ書き換え、統合の試験のまま残す。
- `crates/wintf/tests/com/dwrite_test.rs`・`wic_test.rs` ほか D2D でない拡張の trait を外から試す統合の試験 — 同じことを確かめる単体の試験（`src` の兄弟の `_tests.rs`）へ移す（試験を消さない）。
- `crates/areka-emo-text/src/draw_metrics.rs` — `GetClusterMetrics` の 2 回呼び（大きさを聞いてから取る）を非公開の関数 1 つにまとめ、`DWriteTextLayoutExt` の使い手（本番 2・試験 5 か所）がそれを呼ぶ。
- `crates/wintf/src/ecs/layout/systems/monitor_systems.rs` — trait `MonitorBounds` の戻りを `RectI` に。
- `crates/wintf/tests/com.rs` — `boundary_refcount_test` の module を足す。
- 借りの受け口は新しいファイルを持たない。`research.md` 11.5 の「借りの受け口」の行の関数（`wintf` の `ecs/graphics/color.rs`・`ecs/graphics/color_effects.rs` ほか、`areka-emo-text` の `draw.rs`・`marker_surface.rs`、`areka-emo-present` の `LeafTone`）の引数の形を変える。
- 進め方（層・席ごとの置き場・机）はファイルを持たず、`tasks.md` の層と `_Dispatch:_` に写す。
- `tools/test-all.ps1` — 段 `bindings drift check`（`cargo run -p tool-bindings -- --check`）と段 `bindings api guard`（`pwsh -NoProfile -File tools/bindings-api-guard.ps1`）を `fmt --check` の後に足し、`.DESCRIPTION` の段の一覧を直す。
- `THIRD-PARTY-NOTICES.md` — `-License` の段の `cargo about generate` で作り直す。
- `.kiro/steering/tech.md`・`.kiro/steering/structure.md` — 下の「文書」。
- `crates/pilot/examples/pilot-windows-rs-next/README.md` — 隣の別のファイルを指す 1 行だけ。
- `.kiro/specs/windows-rs-migration/research.md` — 節「着地の数え」（要件 9.4）。

## System Flows

### 書き換えの層と確かめ

```mermaid
graph TB
    L0a[L0 before pixels on main code] --> L0b[L0 tool and broad instructions and workspace deps]
    L0b --> L0c[L0 guards and test-all steps]
    L0b --> L1[L1 leaves executor dola shiori update kits atlas actor]
    L1 --> L2f[L2 wintf foundation bindings shared types com api]
    L2f --> L2m[L2 wintf modules in parallel]
    L2m --> L2i[L2 wintf close build tests narrow]
    L2i --> L3p[L3 emo present]
    L3p --> L3x[L3 emo text placement pilot in parallel]
    L3x --> L4e[L4 runtime input session areka edits in parallel]
    L4e --> L4v[L4 verify in dependency order]
    L4v --> L5[L5 remove windows 0.62 counts docs aarch64]
    L5 --> Full[full test on exclusive desk]
    Full --> After[after pixels and compare]
```

- 層 0 の初め（L0a）に、書き換えを始める前のコードで画素の書き出し（前）を 1 回取る。L0b で workspace の依存を 0.101 に替えた後は、移していない crate は組めない（`main` ではないので混ざってよい・要件 1.5 は `main` の話）。
- 各層の確かめは `-p <crate>` に絞り、`cargo test -p <crate> --no-run`（組み立て）まで回す。lib の的を持つ crate はタスクの締めで公開の口の見張りを `-Package <crate>` で回す。`as_interface` の IID の誤りは `cargo check` では出ないため（`research.md` 10.4）。組み立てが通ったら `cargo test -p <crate>` を回す。i686 を組む crate（SHIORI の側）は `--target i686-pc-windows-msvc` でも組む。
- `wintf` の module の並行の書き換え（L2m）は、各実装係が `cargo check -p wintf` の誤りのうち自分のファイルに出たものだけを 0 にする。`wintf` の締め（L2i）が組み立て・試験・指示書の絞りを緑にする。
- 本体と残り（L4）は依存が鎖なので、編集は並行・確かめは `areka-runtime` → `areka-input` → `areka-session` → `areka` の順。
- 全体テストと画素の比べ（後）は排他テストの机で 1 回ずつ。その走りの間に次の作業とレビューを並べる。

### 公開の口の見張りの段

```mermaid
graph TB
    Start[step start] --> Calib[rustdoc json of fixture]
    Calib --> CalibCheck{expected hits}
    CalibCheck -->|no| Red[step red]
    CalibCheck -->|yes| List[crates from instruction out paths with lib target]
    List --> Doc[nightly rustdoc json per crate]
    Doc --> Walk[walk public items from root]
    Walk --> Hit{bindings item or unlisted c_void}
    Hit -->|yes| Red
    Hit -->|no| Green[step green]
```

- 較正の検体で期待どおりの当たり（下の「公開の口の見張り」）が出ないとき、見張りが黙って 0 件を返さないよう段を赤にする。
- JSON の置き場は `target\bindings-api-guard\`（安定版の組み立ての置き場と分ける）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2, 1.3, 1.8 | 完了の条件 A・B・C と再現できる数え | crate の書き換え・撤去・着地の数え | 数えのスクリプトと `cargo tree` | L5 |
| 1.4 | 0.101 の 1 系列 | workspace の依存 | `[workspace.dependencies]` | L0b |
| 1.5 | 1 本の PR | 進め方 | — | 全層 |
| 1.6, 1.7 | WinRT も束縛・フォークなし | tool-bindings・指示書 | 指示書 | L0b |
| 2.1, 2.2, 2.3, 2.9 | 道具・指示書・コミット・1 コマンド | tool-bindings | `cargo run -p tool-bindings [-- <名>…]` | L0b |
| 2.4, 2.5, 2.6, 2.7 | minimal・`--dead-code`・絞り・`--implement` | 指示書 | 指示書の形 | L0b・各層の絞り |
| 2.8 | 全体テストで食い違いを赤 | tool-bindings `--check`・全体テストの段 | `--check` | Full |
| 2.10 | 使っていない名前の警告 0 | 指示書の絞り・着地の数え | 組み立ての形ごとの数え | L2i・L5 |
| 3.1, 3.2 | 非公開の module・公開の口に出さない | crate の書き換え・境界の型 | `mod bindings;` | 全層 |
| 3.3 | rustdoc の JSON で歩く見張り | 公開の口の見張り | `bindings-api-guard.ps1` | Full |
| 3.4 | 公開の宣言と出し直しが 0 | 束縛の公開の宣言の見張り | `bindings_visibility_guard_test.rs` | Full |
| 3.5 | 型の無いポインタで COM を渡さない | 公開の口の見張り（`c_void` の許可表） | 許可表 | Full |
| 4.1, 4.2, 4.3, 4.4 | 2 つの形・`#[repr(transparent)]`・足さない・`as_interface` だけ | 包む構造体 | `new`・`as_interface`・`from_ref`・安全なメソッド | L2f |
| 4.5, 4.6 | 借りの受け口・QI と AddRef を足さない | 借りの受け口 | `<T: Interface>(&T)`・中で `from_ref` | 全層 |
| 4.7 | 参照の数を試験で | 参照の数の試験 | `boundary_refcount_test.rs` | L2i |
| 4.8, 4.9 | 取っ手と構造体・placement ほかの 0 | 取っ手の包み型・値の型 | `as_raw`・`from_raw` | L2f・L3・L4 |
| 4.10 | 公開の口の振り分けの一覧 | 境界の型・公開の口の見張り | `research.md` 11.5 | 設計・L5 |
| 4.11 | 確保の檻を緑 | 包む構造体・進め方 | — | L2i・L3・L4 |
| 5.1, 5.2, 5.3, 5.4, 5.5, 5.6 | `Send`／`Sync` と COM の実装 | crate の書き換え・着地の数え | 明示の `unsafe impl` | L2・L3・L4 |
| 6.1, 6.2, 6.3, 6.4 | 取っ手の作り直しと `.cast()` | 取っ手の包み型・着地の数え | `from_raw`・crate ごとの変換 1 か所 | L1〜L4・L5 |
| 7.1, 7.2 | 無い定数と同じ値・スレッド名簿 | crate の書き換え・定数の試験 | crate の中の定数 | L2f・L1 |
| 7.3 | 旗の包み型 | 旗の型・crate の書き換え | `WindowStyleFlags` ほか | L2f |
| 7.4 | 変わった所の一覧 | 着地の数え | — | L5 |
| 8.1, 8.2, 8.5 | 全体テスト緑・動きを変えない・試験を消さない | 全層・全体テストの段 | — | Full |
| 8.3 | 実 GPU の画素の比べ | 画素の比べの試験 | `pixel_snapshot_real_gpu.rs` | L0a・After |
| 8.4 | ログの文言・ログ無しの道 | crate の書き換え | — | 全層 |
| 8.6 | 1,000 行・生成物を外す | 生成物の見分け | `GENERATED_BINDINGS_COUNT` | L0c |
| 8.7 | 版を変えない・自分の包みで組める | 公開する 3 crate | `crates-io.ps1` | Full |
| 8.8 | `ProbeCond` | `areka-emo-text` の書き換え | — | L3 |
| 8.9 | aarch64 の `cargo check` | 着地の数え | — | L5 |
| 9.1, 9.2, 9.3, 9.4 | 文書と記録 | 文書・着地の数え | — | L5 |
| 10.1, 10.2, 10.3, 10.4, 10.5 | 同じウェーブの約束 | 進め方 | — | 全層 |
| 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7 | 開発の進め方 | 進め方 | 席ごとの置き場 | 全層 |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| tool-bindings | 道具 | 指示書から束縛を作り、食い違いを確かめる | 1.6, 1.7, 2.1, 2.2, 2.3, 2.8, 2.9 | windows-bindgen 0.101 (P0) | Batch |
| 指示書と束縛 | 各 crate | crate が使う名前だけの非公開の束縛 | 2.4, 2.5, 2.6, 2.7, 2.10, 3.1 | tool-bindings (P0) | State |
| 包む構造体 | wintf | 長く持つ・共有する COM の受け渡しと、描画の 3 種の安全なメソッド | 4.1, 4.2, 4.3, 4.4, 4.6, 4.10 | windows-core (P0) | Service |
| 借りの受け口 | 各 crate | その場で借りる COM の受け渡し | 4.1, 4.5, 4.6 | windows-core (P0) | Service |
| 取っ手の包み型・値の型・旗の型 | wintf | 取っ手・構造体・旗の受け渡し | 3.2, 4.8, 4.9, 4.10, 6.1, 6.2, 7.3 | wintf の束縛 (P0) | Service |
| crate の書き換え | 全 crate | minimal の形へ書き換え、動きを保つ | 1.1, 1.2, 1.3, 1.4, 1.5, 3.2, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 6.3, 7.1, 7.2, 7.3, 8.2, 8.4, 8.5, 8.8, 10.1, 10.2, 10.3 | 上の全部 (P0) | — |
| 公開の口の見張り | tools | 束縛の型の漏れと `c_void` を赤に | 3.3, 3.5, 4.10 | nightly rustdoc (P0)・python (P0) | Batch |
| 束縛の公開の宣言の見張り・生成物の見分け | log-capture-kit | 公開の宣言 0・生成物を外す | 3.4, 8.6 | workspace_scan (P0) | Batch |
| 参照の数の試験 | wintf の試験 | 受け渡しで参照の数が変わらない | 4.7 | 実 GPU (P1) | — |
| 画素の比べ | emo-text の試験 | 前と後の画素のバイトの一致 | 8.3 | 実 GPU・排他テストの机 (P1) | Batch |
| 全体テストの段 | tools | 食い違いと公開の口を毎回 | 2.8, 3.3, 8.1, 8.7 | test-all.ps1 (P0) | Batch |
| 着地の数えと文書 | spec・steering | 数えと一覧の 1 か所の記録・文書 | 1.8, 2.10, 4.10, 5.4, 6.4, 7.4, 8.9, 9.1, 9.2, 9.3, 9.4 | — | — |
| 進め方 | 開発の手順 | 並行の刻み・置き場・机 | 4.11, 10.4, 10.5, 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7 | 排他テストの机 (P1) | — |

### 道具

#### tool-bindings

| Field | Detail |
|-------|--------|
| Intent | 指示書 1 枚ごとに `windows_bindgen::bindgen(["--etc", <指示書>])` を回し、束縛を作る。`--check` で作業木の束縛と食い違いが無いことを確かめる |
| Requirements | 1.6, 1.7, 2.1, 2.2, 2.3, 2.8, 2.9 |

**Responsibilities & Constraints**
- `crates/tool-bindings`・`publish = false`・依存は `windows-bindgen` 0.101 だけ（要件 2.1）。上流の `crates/tools/bindings` と同じ名。
- `main.rs` は指示書の名の一覧（定数の配列・束縛 1 つに 1 行）を持つ。初めに作業の置き場を workspace の根（`CARGO_MANIFEST_DIR` の 2 つ上）へ移すので、どこから回しても指示書の道（根からの相対）が解ける。
- 指示書は `crates/tool-bindings/src/<名>.txt`。中身は `--out <根からの道>`・`--dead-code`・（自前で実装するとき）`--implement <点つきの修飾名>…`・`--filter <名>…`。`--full`・`--sys`・`--modules` は書かない（要件 2.4）。
- 生成は `build.rs` で行わない（要件 2.3）。作った `bindings.rs` を各 crate にコミットする。
- 端末に出す文は ASCII だけ（`tools/encoding-check.ps1` と道具の決まり）。

##### Batch / Job Contract
- **起動**: `cargo run -p tool-bindings`（全部を作り直す・要件 2.9）／`cargo run -p tool-bindings -- <名> [<名>…]`（名指した指示書だけ・並行のタスクが自分の crate の束縛だけを作り直す）／`cargo run -p tool-bindings -- --check`（全体テストの段）。
- **`--check` の中身**: 各指示書を読み、`--out` の行の道を `target\tool-bindings-check\<名>.rs` に替えた一時の指示書を `target\tool-bindings-check\` に書いて回し、出来た物と `--out` の道の作業木のファイルをバイトで比べる。食い違う指示書ごとに `drift: <名> -> <道>` を 1 行出し、1 つでもあれば終了コード 1。作業木の束縛を書き換えない（未コミットの正しい直しを赤にしない・`research.md` 11.2）。
- **誤り**: 指示書の名がメタデータに無いと `windows-bindgen` が止まる（`type or namespace not found`）。そのまま終了コードを非 0 にする。
- **冪等**: 同じ指示書からは同じバイトが出る（`rustfmt --edition 2024`・LF）。

### 指示書と束縛

#### 指示書の形と束縛の読み込み

| Field | Detail |
|-------|--------|
| Intent | crate が使う名前だけを束縛にし、crate の外へ出さない |
| Requirements | 2.4, 2.5, 2.6, 2.7, 2.10, 3.1, 7.1 |

**Responsibilities & Constraints**
- **lib の束縛**: Windows の名前を使う crate ごとに 1 つ、`crates/<package>/src/bindings.rs`。指示書は `<package>.txt`。対象は `research.md` 2.1 の 22 の package のうち、層 0 の走査で Win32／WinRT の名前を使うと分かったもの（`windows_core`／`windows_numerics` だけを使う crate は束縛を持たない）。
- **試験と例の側の束縛**: 統合の試験か例が Windows の名前を使う crate ごとに 1 つ、`crates/<package>/tests/support/bindings.rs`。指示書は `<package>.dev.txt`。対象は `wintf`・`areka`・`areka-emo-text`・`areka-shiori-client`・`areka-actor`・`areka-placement`・`areka-runtime`・`pilot`（`research.md` 11.4）。統合の試験は `#[path = "support/bindings.rs"] mod bindings;`、例は `#[path = "../tests/support/bindings.rs"] mod bindings;` で非公開に読む。
- **読み込み**: `#[allow(non_snake_case, non_camel_case_types, non_upper_case_globals, clippy::upper_case_acronyms, clippy::too_many_arguments, clippy::type_complexity)] mod bindings;`（`clippy::type_complexity` は WinRT の事件の受け手の生成物 `TypedEventHandlerBox` に当たる）。`dead_code` は許さない（使っていない名前を警告で見つける）。試験と例の側の束縛だけは `dead_code` も許す（試験の 1 本ごとに名前の一部しか使わず、全部が試験だけの名前＝要件 2.10 の例外）。
- **`wintf` の表示の構成の束縛**: `wintf` の表示の構成（`QueryDisplayConfig`・`DisplayConfigGetDeviceInfo`・`DISPLAYCONFIG_*`）の名前は別の指示書 `wintf.display_config.txt` から非公開の `mod bindings_display_config;`（`crates/wintf/src/bindings_display_config.rs`）へ作る。`windows-bindgen` は bitfield を持つ構造体に読み書きの関数を全部出し、`--filter` で絞れないため、この module だけ上の allow に理由つきの `dead_code` の allow を足す（`mod bindings` には付けない）。`LUID` などの基の型は 2 つの module に重なってよく、表示の構成のコードの中だけで使い、公開しない。
- **`--filter` で外せない生成物**: 表示の構成と同じ扱い（別の指示書 `<package>.<名>.txt`・非公開の `mod bindings_<名>;`・その module だけ理由つきの `dead_code` の allow）を、`--filter` で外せない生成物を出す名前に広く当てる。2 つ目は `areka-emo-text` の `IDWriteFontFace4::{GetGlyphImageFormats}`（`areka-emo-text.font_face4.txt`・`mod bindings_font_face4;`）: 多重定義の両方がメタデータの名で出て、本番が使う引数なしの `GetGlyphImageFormats2` は `--filter` に書けない。
- **`--filter` の書き方**: 名前は短い名で書き、2 つに当たる名（`ICompositionTarget` ほか）と WinRT の型は点つきの修飾名で書く。メソッドを使うインターフェースは `I::{A, B}` で使うメソッドまで絞る。メソッドを使わない型は `I::{}`。
- **`--implement` の例外**: `--implement` で名指すインターフェースとその基（`areka-emo-text` の `IDWriteTextRenderer1`・`IDWriteTextRenderer`・`IDWritePixelSnapping`）は `I::{}` か全体で書く（上流の制約・要件 2.6）。名指しは `Windows.Win32.<名>` の形（`Windows.Win32.Graphics.DirectWrite.<名>` と書くと黙って `_Impl` が出ない・`research.md` 10.2）。
- **2 段の作り方**: 層 0 は各 crate の今のソースの走査から、使う名前とインターフェース全体（メソッドを絞らない）の広い指示書を作る。各 crate のタスクの締めで、その crate の組み立てが緑になった後に、`dead_code` の警告に出たメソッドと型を指示書から外して作り直す（要件 2.6・2.10）。
- **持ち主**: 指示書は crate ごとに別のファイルなので、各 crate のタスクが自分の指示書だけを直す。`wintf` の module の並行のタスクは `wintf.txt` を直さず、足りない名前を報告し、`wintf` の締めのタスクが足す。`main.rs` の一覧は層 0 が書き、以後は束縛を足す・減らすタスクだけが直す。
- **0.101 のメタデータに無い定数**（要件 7.1）: crate の中の定数として同じ値で持つ（`THREAD_SYNCHRONIZE: u32 = SYNCHRONIZE as u32`＝0x0010_0000・`PROCESS_SYNCHRONIZE` も同じ・`WINHTTP_INTERNET_SCHEME_HTTP(S)` は `INTERNET_SCHEME_HTTP(S)` の 1・2）。値は単体の試験で固定する。

### 境界の型（`wintf`）

#### 包む構造体（`wintf::com::shared`）

| Field | Detail |
|-------|--------|
| Intent | crate をまたいで長く持つ・共有する COM を、中身と同じ表現の自前の型で渡す。crate をまたいで多く呼ばれる描画の COM には安全なメソッドを持たせる |
| Requirements | 4.1, 4.2, 4.3, 4.4, 4.6, 4.10 |

**Responsibilities & Constraints**
- 置き場は `crates/wintf/src/com/shared.rs` の 1 つ。描画の一族（`areka-emo-text`・`areka-emo-present` ほか）は同じ型を使い、同じインターフェースの包みを crate ごとに作らない。
- 23 種（インターフェースの名から `I` を除いた名・WinRT のクラスは名のまま）: `D2D1Factory`・`D2D1Device`・`D2D1DeviceContext`・`D2D1CommandList`・`D2D1Bitmap1`・`D2D1Image`・`D2D1Geometry`・`D2D1SolidColorBrush`・`DWriteFactory2`・`DWriteTextFormat`・`DWriteTextLayout`・`WICImagingFactory2`・`WICBitmapSource`・`D3D11Device`・`D3D11DeviceContext`・`DXGIDevice4`・`Compositor`・`Visual`・`CompositionDrawingSurface`・`CompositionSurfaceBrush`・`CompositionGraphicsDevice`・`DesktopWindowTarget`・`DispatcherQueueController`。22 種は `research.md` 11.5 の一覧の「包む構造体」の行から決まり、`D2D1SolidColorBrush` は安全なメソッド `create_solid_color_brush` の戻りと塗りの引数のために足す（`research.md` 11.9）。外の crate の使い手が 0 の種（`D2D1Factory`・`DXGIDevice4` ほか）も、`wintf` の統合の試験と例が公開の口から使うので残す。書き換えで外の crate が新しく要る物だけを足す。
- 1 種につき中のインターフェース 1 つだけを持つ `#[repr(transparent)]`（要件 4.2）。`Arc`・`OnceLock`・`Box`・遅延の生成を足さない（要件 4.3）。23 種は crate の中の 1 つの `macro_rules!` で並べ、どの種も `new`・`as_interface`・`from_ref`・`get` の同じ形を持つ（マクロは公開しない）。
- 中のインターフェースを外へ出すのは `as_interface` だけ（要件 4.4）。`from_ref` は外の参照を包む構造体として借りて見る入口で、中のインターフェースを外へ出さない。crate の中では `pub(crate) fn get` で自分の束縛の型を借りる。
- `Send`／`Sync` は包む構造体に付けない。包む構造体を欄に持つ Component・Resource が、型ごとの明示の `unsafe impl` を持つ（要件 5.1・5.3）。

**安全なメソッド（描画の 3 種）**
- 対象は、`wintf` の外の 2 つ以上の crate が本番のコードでメソッドを呼ぶ COM（`research.md` 11.9 の線引き）。満たすのは D2D の `D2D1Device`・`D2D1DeviceContext`・`D2D1CommandList` の 3 種で（`areka-emo-text`・`areka-emo-present`）、引数と戻りに `D2D1Bitmap1`・`D2D1SolidColorBrush` を使う。
- メソッドは、今の公開の拡張の trait（`D2D1DeviceExt`・`D2D1DeviceContextExt`・`D2D1CommandListExt`）で外の crate が安全に呼んでいるものを同じ名で移す。今 `unsafe` で生のメソッドを呼んでいる所（`SetTarget`・`BeginDraw`・`EndDraw`・`CreateBitmap`・`DrawImage` ほか・本番で約 85 か所）は、それぞれの crate の束縛のまま生で呼ぶ（呼び方を変えない。安全な形にするのは新しい口の設計で、この spec の外）。
- 中身は `pub(crate)` にした拡張の trait の impl へ渡すだけにし、`unsafe` と `// SAFETY:` は `wintf` の中に閉じる。値は自前の型（`ColorF`・`RectF`）から束縛の構造体へ crate の中の非公開の関数で写す。`#[inline]` を付け、確保を足さない。
- 署名には `wintf` の型・共通の crate の型（`windows_core::Result`・`windows_numerics::Matrix3x2`・`Vector2`）・整数だけを書く（要件 3.3 の見張りの対象）。外の crate の呼び出しで使われない引数（`perspectivetransform`・`brush_properties`、いつも `None`）は落とす。
- 文字の側（DirectWrite）は安全なメソッドを持たない。`windows-text` の採用（`emo-text-windows-text`）がこの道を置き換えるので、包む構造体と借りの受け口だけの最小にとどめる。該当は下の「文字の側の最小」。

```rust
impl D2D1Device {
    pub fn create_device_context(&self, options: i32) -> windows_core::Result<D2D1DeviceContext>;
}
impl D2D1DeviceContext {
    pub fn set_transform(&self, transform: &Matrix3x2);
    pub fn clear(&self, color: Option<&ColorF>);
    pub fn create_solid_color_brush(&self, color: &ColorF) -> windows_core::Result<D2D1SolidColorBrush>;
    pub fn draw_bitmap(&self, bitmap: &D2D1Bitmap1, dest: Option<&RectF>, opacity: f32, interpolation: i32, src: Option<&RectF>);
    pub fn fill_rectangle(&self, rect: &RectF, brush: &D2D1SolidColorBrush);
    pub fn fill_ellipse(&self, center: Vector2, radius_x: f32, radius_y: f32, brush: &D2D1SolidColorBrush);
}
impl D2D1CommandList {
    pub fn close(&self) -> windows_core::Result<()>;
}
```
- 整数の引数（`options`・`interpolation`）は束縛の整数の別名と同じ型（未決の問い 14）。

**文字の側の最小**
- 包む構造体 `DWriteFactory2`・`DWriteTextFormat`・`DWriteTextLayout` はメソッドを持たない。拡張の trait `DWriteFactoryExt`・`DWriteTextLayoutExt` と `D2D1DeviceContextExt::draw_text_layout` は `pub(crate)` にする。
- `areka-emo-text` は文字の COM（`IDWriteFactory2` ほかの工場・`IDWriteTextFormat`・`IDWriteTextLayout`・`IDWriteFontCollection`・`IDWriteFont` の一族・`IDWriteInlineObject`・`IDWriteTypography`・`IDWriteTextAnalyzer2`・`IDWriteColorGlyphRunEnumerator1`・`IDWriteGdiInterop`・`--implement` の字の描き手 `IDWriteTextRenderer1` ほか）と、字の並びを描く D2D（`DrawTextLayout`・`DrawGlyphRun`・`DrawColorBitmapGlyphRun`・`DrawSvgGlyphRun`・`DrawPaintGlyphRun`・`ID2D1DeviceContext4`／`7`・`ID2D1SvgGlyphStyle`）を自分の束縛で生のまま呼ぶ。`GetClusterMetrics` の 2 回呼びだけは非公開の関数 1 つにまとめる。

##### Service Interface
```rust
#[repr(transparent)]
#[derive(Clone, PartialEq, Eq)]
pub struct D2D1Device(crate::bindings::ID2D1Device);

impl D2D1Device {
    /// 受け手の束縛の COM から持ち主を移して包む。
    pub fn new<T: windows_core::Interface>(interface: T) -> Self;
    /// 中のインターフェースを受け手の束縛の型として借りて読み替える。
    pub fn as_interface<T: windows_core::Interface>(&self) -> &T;
    /// 受け手の束縛の COM の参照を、包む構造体として借りて見る。
    pub fn from_ref<T: windows_core::Interface>(interface: &T) -> &Self;
    pub(crate) fn get(&self) -> &crate::bindings::ID2D1Device;
}
```
- **前提**: `T` の IID が中のインターフェースの IID と同じ。違えば `as_interface`・`from_ref` の中の `const` の確かめが組み立て（`cargo build`）で止める（`cargo check` では止まらない）。
- **後**: `new` は `T` の参照 1 つの持ち主を移す（`as_interface` で IID を確かめた後、`into_raw` → `from_raw`。QueryInterface も AddRef も起きない）。`as_interface` と `from_ref` は借りるだけ（QueryInterface も AddRef も起きない）。`from_ref` が返す参照の寿命は渡した `&T` と同じ。
- **不変**: 参照の数を変えるのは `Clone`（AddRef）と `Drop`（Release）だけで、それは受け手が持ち続けるときの費用（要件 4.6）。`new` の中の `unsafe` は `// SAFETY:` に「IID が組み立てで一致を確かめられ、移すのは参照 1 つの持ち主」と、`from_ref` の参照の読み替えは「`T: Interface` は COM のポインタ 1 つと同じ表現、`Self` は `#[repr(transparent)]` で中のインターフェースと同じ表現、IID は組み立てで一致を確かめられる」と書く。

#### 借りの受け口

| Field | Detail |
|-------|--------|
| Intent | その場で借りて渡すだけの COM を、受け手の束縛の型へ借りたまま読み替える |
| Requirements | 4.1, 4.5, 4.6 |

**Responsibilities & Constraints**
- 公開の関数の引数を `&T`（`T: windows_core::Interface`）で受け、関数の初めに `let dc: &bindings::ID2D1DeviceContext = dc.as_interface();` で自分の束縛の型へ読み替える。安全なメソッドを持つ種（`D2D1DeviceContext` ほか）は、代わりに `let dc = D2D1DeviceContext::from_ref(dc);` で包む構造体として借りて見て、安全なメソッドを呼んでよい（例: `MarkerSurface::draw` の `set_transform`・`draw_bitmap`）。どちらも借りるだけで、持ち続けない所では `.clone()` しない。
- 自分の束縛の COM（例: `CreateBitmap` で作った `ID2D1Bitmap1`）を安全なメソッドの引数へ渡すときも `D2D1Bitmap1::from_ref(&bitmap)` で借りて渡す。
- 総称は単相化のまま使い、`dyn` にしない。受け渡しに `to_interface`・`.cast()` を使わない（要件 4.6）。
- 対象の項は `research.md` 11.5 の「借りの受け口」の行（`wintf` の `prepare_dc`・`degamma_image` ほか、`areka-emo-text` の `create_text_format` の書式の工場・`MarkerSurface::draw`、`areka-emo-present` の `LeafTone::image`）。
- 包む構造体は `Interface` を実装しない（出口は `as_interface` だけ・要件 4.4）。包む構造体を持つ側が借りの受け口へ渡すときは、`w.as_interface::<自分の束縛の型>()` で借りた参照を渡す。そのために自分の束縛にそのインターフェースが無い crate は、自分の指示書に `I::{}` を足す（同じインターフェースを使う crate はそれぞれの指示書に同じ名前を書く）。

#### 取っ手の包み型・値の型・旗の型

| Field | Detail |
|-------|--------|
| Intent | 取っ手・Win32 の構造体・窓の旗を、束縛の型を出さず、確保なしで渡す |
| Requirements | 3.2, 4.8, 4.9, 4.10, 6.1, 6.2, 7.3 |

**Responsibilities & Constraints**
- **取っ手**（`crates/wintf/src/ecs/window/window_handle.rs`・要件 6.1 の「取っ手の型」の置き場に集める）:
  - `WindowHandle`: 今の Component のまま `#[repr(transparent)]` にし、欄 `hwnd` を非公開にする。`pub fn as_raw(self) -> *mut c_void`・`pub fn from_raw(raw: *mut c_void) -> Self`（今の公開の欄 `hwnd` で外の crate の試験の支えが偽の取っ手を作っているので、その道として公開する。`c_void` の許可表の 5 種の `from_raw` に当たる）・`pub(crate) fn hwnd(self) -> bindings::HWND`。
  - `CursorHandle`（`HCURSOR`）・`MonitorHandle`（`HMONITOR`）・`ModuleHandle`（`HMODULE`）・`ThreadHandle`（`HANDLE`）: `#[repr(transparent)]`・`Copy`・`Eq`・`Hash`。`pub fn as_raw(self) -> *mut c_void`・`pub fn from_raw(raw: *mut c_void) -> Self`（`areka-runtime` のカーソルのように外の crate が作る物のため公開）・`pub(crate) fn get(self) -> bindings::<H>`。
  - 外の crate が自分の束縛の取っ手を要るときは、crate ごとに 1 つの非公開の関数（例: `fn hwnd(h: WindowHandle) -> bindings::HWND { h.as_raw() as _ }`）にまとめる。描画の一族の外の crate はこれが生の値から取っ手を作り直す 1 か所になる（要件 6.2）。取っ手の `.cast()` は使わない（要件 6.3）。
- **値の型**（`#[repr(C)]`・`Copy`・欄は Win32 の構造体と同じ名と並び）:
  - `RectI`（`RECT`・`i32` の `left/top/right/bottom`）・`PointI`（`POINT`）・`ColorF`（`D2D1_COLOR_F`・`f32` の `r/g/b/a`）を `ecs/types.rs` に、`RectF`（`D2D_RECT_F`）を `numerics/aabb.rs` に置く。`SIZE` は既存の `SizeI`、`D2D_SIZE_F` は既存の `Size`。
  - `Aabb` の中身を `RectF` にする（`Aabb(pub RectF)`・欄の名が同じなので `.0.left` の使い方は変わらない）。`wintf::numerics` の `pub use D2D_RECT_F` を消す。
  - 束縛の構造体との変換は、使う crate の中の非公開の関数（例: `fn to_rect(r: RectI) -> bindings::RECT`）で書く。束縛の型を含む `From` の impl は書かない（`impl From<bindings::RECT> for RectI` の向きは、公開の型の trait の impl として公開の口の見張りが漏れに数える）。`wintf` の公開の `From<D2D_RECT_F>` ほか 10 項は消す（未決の問い 3）。
  - `LRESULT`・`LPARAM`・`WPARAM` は 0.101 の束縛で整数の別名（`isize`／`usize`）になるので、公開の口では整数の値で渡す。
- **列挙と旗**: crate の中は束縛の整数の別名と定数のまま使う（要件 7.3）。公開の口では整数の値で渡し、公開の署名には `i32`／`u32` を書く（束縛の別名の名を書かない）。ただし `wintf` の窓の 3 種は自前の型（`crates/wintf/src/win_style.rs`）:
  - `WindowStyleFlags(pub u32)`・`WindowExStyleFlags(pub u32)`・`SetWindowPosFlags(pub u32)`。`#[repr(transparent)]`・`Copy`・`Eq`・`Hash`・`Default`・`BitOr`・`BitOrAssign`・`BitAnd`・`contains`。3 つは互いに別の型で、窓の型と位置の旗の取り違えをコンパイルで止める。
  - 束縛の定数の型は揃っていない（`WS_POPUP` は `u32`、`SWP_NOMOVE` は `i32`・`research.md` 10.3）。旗の型へ入れる所で `as u32` する。
- `areka-placement`・`areka-input`・`areka-session` の公開の口に COM を出さない今の 0 を保つ（要件 4.9）。`areka-placement` が impl する `MonitorBounds::monitor_bounds` は `RectI` を返す。

### crate の書き換え

#### 書き換えの規則

| Field | Detail |
|-------|--------|
| Intent | 全 crate を minimal の束縛へ、動きを変えずに書き換える |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 3.2, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 6.3, 7.1, 7.2, 7.3, 8.2, 8.4, 8.5, 8.8, 10.1, 10.2, 10.3 |

**Responsibilities & Constraints**
- **道**: `windows::Win32::…`／`windows::UI::…` → `crate::bindings::…`（試験と例は自分の側の `bindings`）。`windows::core::…` → `windows_core::…`（`Result`・`Error`・`HRESULT`・`Interface`・`BOOL`・`PCWSTR`・`HSTRING`・`w!`・`implement` ほか共通の crate の名はそのまま・要件 3.2）。
- **自由関数**: 束縛の生の `link!` をその場で呼ぶ（`research.md` 10.2）。工場（`D2D1CreateFactory`・`DWriteCreateFactory`・`D3D11CreateDevice`・`CreateDispatcherQueueController`・`CoCreateInstance` ほか）は「`Option<I>` の出の場所と `&I::IID` を渡して `.ok()`」の決まった形を、今その工場を呼んでいる module（例: `wintf/src/com/dwrite.rs`）の非公開の関数 1 つにまとめる。束縛の隣に手書きの包みの module は作らない（生成物と手書きを混ぜない）。
- **`Option<HWND>` と文字列**: `None` → `null_mut()`、`Some(h)` → `h`。`BOOL` は `.as_bool()`／`.ok()`。`CoInitializeEx` の第 1 引数は `null_mut()`、旗は `as u32`。文字列の引数は `PCWSTR` の生のポインタで渡す。
- **WinRT の基のクラスのメソッド**（`SpriteVisual` の `SetOffset`・`SetSize` ほか 17 か所）: 作るときに基のインターフェース（`IVisual` ほか）を 1 回 `.cast()` で取り、派生の物と並べて持つ。呼ぶたびの `.cast()` はしない（未決の問い 1）。この QueryInterface は crate の中の作る所の話で、要件 4.6 の受け渡しには当たらない。
- **`Send`／`Sync`**（要件 5.1〜5.6）: `windows-rs-boundary-prep` の 11 の型の明示の impl をそのまま通す。0.101 で新しくコンパイルの誤りになった型（COM の束縛の型・包む構造体・WinRT の非 agile の型を欄に持つ Component・Resource・`static`・COM の実装の欄）には、型ごとに `unsafe impl` と `// SAFETY:`（作る・使う・捨てるスレッドと健全な理由）を足し、足した型を着地の数えに記録する。束縛の型と総称の包み型には付けない。触るスレッドを変えない。
- **COM の実装**（要件 5.5）: `areka-emo-text` の下線の記録・字の描き手・試験の字の記録は、0.101 の `#[implement]`（`windows_core::implement`）で `_Impl` の戻りを `HRESULT` と出の引数の形へ書き換える。描いた画素は画素の比べで確かめる。
- **旗の包み型**（要件 7.3）: 0.62 独自の 21 種（`research.md` 2.5）は束縛の整数の別名と定数の組へ。組み合わせの値は今と同じ（`wintf` の旗の型の単体の試験で代表の組を固定する）。
- **スレッド名簿**（要件 7.2）: `wintf/src/api.rs` の `duplicate_current_thread_handle` は `THREAD_QUERY_LIMITED_INFORMATION as u32 | THREAD_SYNCHRONIZE` で複製し、`thread_has_exited` は `WaitForSingleObject(h, 0)` で待たずに調べる。今の試験をそのまま緑に保つ。
- **ログと失敗**（要件 8.4）: ログの記録の文言を変えない。失敗の道は今と同じく `error!` と `Err` を返す。
- **試験**（要件 8.5）: 消さない・無効にしない。D2D の拡張の trait を外から試していた試験は包む構造体の安全なメソッドを試す形に書き換え、D2D でない拡張の trait を外から試していた `wintf/tests/com/*_test.rs` は、同じことを確かめる単体の試験へ移す。
- **1,000 行**（要件 8.6）: 書き換えで 1,000 行を超えるファイルは分ける（上限の近くの 13 ファイル・brief の「再測定」）。
- **`ProbeCond`**（要件 8.8）: 書式を作る関数の引数・`DirectionRecipe` の欄・測りが読む設定は増やさない（欄の型が束縛の整数の別名に変わるだけ）。増やすことになったら `ProbeCond` に同じ欄を足す。
- **ウェーブの約束**（要件 10.1〜10.3）: `areka-parsers`・`areka-seriko` のファイルと `Cargo.toml` に触らない。網羅台帳と `doc/COMPAT_ARCHITECTURE.md` に書くことが出たら、別の行・§8 に行を足すだけにする。

### 見張り

#### 公開の口の見張り（`tools/bindings-api-guard.ps1`・`tools/bindings_api_guard.py`）

| Field | Detail |
|-------|--------|
| Intent | 束縛を持つ crate の公開の口を rustdoc の JSON で歩き、束縛の型と許可表に無い `c_void` を赤にする |
| Requirements | 3.3, 3.5, 4.10 |

**Responsibilities & Constraints**
- **対象の crate**: `tool-bindings` の lib の指示書（`<package>.txt`）の `--out` が `crates/<package>/src/bindings.rs` を名指す crate のうち、lib の的（`lib`・`rlib`・`cdylib`）を持つもの（`cargo metadata --offline --no-deps` で引く）。本体 `areka` は bin だけで公開の口が無いので外れる。
- **toolchain の固定**: 見張りは日付つきの nightly（例 `nightly-2026-12-01`）を `tools/bindings-api-guard.ps1` の定数に 1 つ持ち、`cargo +<その nightly>` で回す。段の初めに `rustup toolchain list` でその nightly が入っているかを確かめ、無ければ入れる 1 行（`rustup toolchain install <その nightly>`）を出して段を赤にする。`rustup update` でコードと関係なく赤になるのを避ける。
- **JSON**: `cargo +<固定の nightly> rustdoc -p <package> --lib --offline -- -Z unstable-options --output-format json --document-private-items`（`CARGO_TARGET_DIR=target\bindings-api-guard`）。`--document-private-items` が無いと rustdoc は総称の引数に非公開の項を名指す trait の impl（`impl From<bindings::X> for Pub`）を JSON から落とす。歩きは根から公開の項だけをたどり、自分の crate の trait の impl は、その trait が公開の口に在ると分かってから歩く（非公開の trait の impl を漏れに数えない）。
- **歩き**: crate の根の module から、公開の module・`pub use`・関数・定数・`static`・型の別名・構造体（公開の欄）・列挙（変種）・trait（項と `implementations`）・公開の型の impl（固有の impl の公開の関数と、trait の impl）をたどる。自動の impl と総称の一括の impl は歩かない。`index` の総なめはしない（漏れた束縛の項そのものが `index` に載るため・`research.md` 11.1）。
- **束縛の型の判定**: 歩いた項の型の中の `resolved_path` の `id` が、`paths` で道の 2 つ目が `bindings` の自分の crate（crate_id 0）の項か、`index` の `span.filename` が `src\bindings.rs`（`/` も可）の項なら漏れ。歩いた項そのものの `span` が束縛のファイルなら（`pub use` の出し直し）それも漏れ。
- **`c_void` の許可表**（要件 3.5）: 公開の口の `*mut c_void`／`*const c_void` の所（crate と項の道）を逐語の許可表と突き合わせる。許可表は取っ手の生の値の口だけ（`areka-shiori-host-ipc` の `encode_hwnd_le`・`hwnd_from_u32`、`areka-shiori-host-ipc` の送り先の窓の取っ手を受ける `send_copydata`・`send_copydata_response`・`send_request`・`frames::send_copydata_detached`、試験の SHIORI DLL の書き出し口の `load`・`request`・`loadu`（HGLOBAL）、`wintf-winmsg-executor` の `get_instance_handle` と窓の取っ手の欄と関数、`wintf` の取っ手の包み型 5 種の `as_raw`・`from_raw`）で、1 項ずつ理由を持つ。表に無い所が出たら赤、表に在って出ない所も赤（表が黙って古くならない）。
- **較正**: 段の初めに検体 `tools/bindings-api-guard-fixture` を同じ手順で読む。検体の公開の口には、束縛の COM を返す関数・束縛の構造体の公開の欄・束縛の取っ手の引数・束縛の名の `pub use`・束縛の構造体からの `From` の impl・公開の trait の関連型に束縛の型を置く impl の 6 つの漏れと、`T: Interface` の総称の関数・`windows_core::Result` を返す関数・非公開の trait に束縛の型を置く impl の 3 つの漏れでない物を置く。判定が 6 つの漏れをちょうど拾い、3 つを拾わなければ先へ進む。違えば段を赤にする（nightly の形式の変化で見張りが黙るのを止める）。検体の束縛は `tool-bindings` の指示書 `bindings-api-guard-fixture.txt` で作る。
- **出力**: ASCII の行（`leak: <crate> <項の道> -> <束縛の型>`・`c_void: <crate> <項の道>`・`calibration: …`）と、crate ごとの歩いた項の数。終了コードは赤のとき 1。
- 時間: 12 crate の冷えた JSON の出力で 224 秒（`research.md` 10.6）。置き場を使い回すので 2 回目からは差分だけ。

##### Batch / Job Contract
- **起動**: 全体テストの段 `bindings api guard`（`pwsh -NoProfile -File tools/bindings-api-guard.ps1`）。crate を絞るときは `-Package <名>`（複数可）。各 crate の書き換えのタスクの締め（L2i・L3・L4 の各 crate）で自分の crate を回し、公開の署名の漏れを最後の全体テストを待たずに拾う（較正は絞っても毎回回す）。
- **入力**: 指示書・`cargo metadata`・JSON。**出力**: 端末の ASCII の行と終了コード。
- **冪等**: 読むだけ。JSON の置き場は `target\` の下。

#### 束縛の公開の宣言の見張りと生成物の見分け（`log-capture-kit`）

| Field | Detail |
|-------|--------|
| Intent | `pub mod bindings` と束縛の名の `pub use` を 0 に保ち、生成物だけを元の見張りから外す |
| Requirements | 3.4, 8.6 |

**Responsibilities & Constraints**
- **生成物の一覧**: `workspace_scan/mod.rs` の `generated_bindings_paths()` が `crates/tool-bindings/src/*.txt` の `--out` の行を読み、`crates/` の下の道の集合を返す。ファイル名や頭の行では見分けない（minimal の束縛は頭の行を持たない・`research.md` 11.2）。数は逐語の定数 `GENERATED_BINDINGS_COUNT` に持ち、`workspace_scan_test.rs` が「一覧の数＝定数」「載る道がすべて在る」を確かめる（例外が黙って増えない）。
- **元の見張り**: 1 ファイル 1,000 行の見張りと同期の送信の見張りは、一覧に載る道だけを走査から外す。手で書いたファイルは名が `bindings.rs` でも外れない。
- **公開の宣言の見張り**（`bindings_visibility_guard_test.rs`）: `walk_workspace_sources` の全 `.rs` の注を除いた字面で、裸の `pub` に続く `mod bindings` と、裸の `pub use` の中に `bindings` の道を含むものを数え、0 件でなければ赤（要件 3.4）。`pub(crate)` は公開ではないので数えない。

### 試験

#### 参照の数の試験（`crates/wintf/tests/com/boundary_refcount_test.rs`）

| Field | Detail |
|-------|--------|
| Intent | crate をまたいで渡す前と後で、COM の参照の数が変わらないことを実物の COM で固定する |
| Requirements | 4.7 |

**Responsibilities & Constraints**
- `wintf` の統合の試験（`tests/com.rs` の下）。試験の側の束縛（`wintf` の lib の束縛と別の型）を相手にするので、本当に「別の束縛の型の間」の受け渡しになる。
- 参照の数は、試験の側の束縛の `IUnknown` の vtable の `AddRef` の戻り−1 を読み、すぐ `Release` する補助で取る。
- 置く場合（形ごとに 1 つ以上）:
  - 包む構造体: DirectWrite の書式（`DWriteTextFormat::new` で持ち主を移す前後・`as_interface` で読み替える前後）と、実 GPU の D2D のデバイス（`D2D1Device`）。
  - 借りの受け口: DirectWrite のレイアウトと、実 GPU の D2D のデバイスを、`<T: Interface>(&T)` の受け口へ渡す前後。
  - `from_ref`: 試験の側の束縛の実 GPU の `ID2D1DeviceContext` を `D2D1DeviceContext::from_ref` で借りて見て、安全なメソッド（`set_transform`）を呼ぶ前後と、試験の側の `ID2D1Bitmap1` を `draw_bitmap` の引数へ `from_ref` で渡す前後。
- 実 GPU の部分は、今の実 GPU の試験と同じく本物の GPU で回す（WARP に替えない）。

#### 実 GPU の画素の比べ（`crates/areka-emo-text/tests/pixel_snapshot_real_gpu.rs`）

| Field | Detail |
|-------|--------|
| Intent | 入れ替えの前と後の描画を、f16・scRGB の入れ物の生のバイトで比べ、違う画素 0 を示す |
| Requirements | 8.3 |

**Responsibilities & Constraints**
- `#[ignore]` の試験 2 本。`areka-emo-text` は `wintf`・`areka-emo-present` を通常の依存に、`areka-emo-atlas` を試験の依存に持つので、3 つの場面を 1 か所で組める。
  - `pixel_snapshot_write`: 環境変数 `WRM_PIXEL_OUT`（`target\wrm-pixels\before` か `after`）の置き場へ、場面ごとに幅・高さと f16 の生のバイトを書く。場面は ①ゴーストのサーフェス（`emo2` の検体の絵を `areka-emo-present` で描いた f16 の面）・②横書きのバルーンの文字と ③縦書きのバルーンの文字（下線と色の絵文字を含む・今の `areka_balloon_fixture`・`staysee_balloon_fixture` の検体）・④合成の重なり（重なる複数の Visual を `wintf` のオフスクリーンの合成で描いた f16 の面）。読み戻しは `wintf` の `SurfaceReadback::read_all`（f16 のまま）を使う。
  - `pixel_snapshot_compare`: `before` と `after` を比べ、場面ごとに違う画素の数を出し、1 つでも違えば赤。許容の幅は持たない。
- 前（`before`）は層 0 の初め（L0a）に、書き換えを始める前のコード（`main` と同じ）で 1 回取る。この試験のファイル自体は書き換えの前の 0.62 で書き、`areka-emo-text` の試験のタスクで 0.101 へ書き換える。後（`after`）は全体テストの後に 1 回取って比べる。どちらも排他テストの机で回す。
- 着地の後も残す（`windows-core` の系列を次に上げるときにも使う）。置き場は `target\` の下だけ。

#### 全体テストの段（`tools/test-all.ps1`）

| Field | Detail |
|-------|--------|
| Intent | 食い違いと公開の口の見張りを毎回回す |
| Requirements | 2.8, 3.3, 8.1, 8.7 |

**Responsibilities & Constraints**
- `fmt --check` の後に `Step 'bindings drift check' { cargo run -p tool-bindings -- --check }` と `Step 'bindings api guard' { pwsh -NoProfile -File tools/bindings-api-guard.ps1 }` を足す。段は直列のまま、赤でも最後まで回す今の形に従う。
- 既存の段（i686 の helper・`crates/pilot` の例・`wintf` の例・`dola non-windows check`・`crates-io.ps1`）は変えずに緑を保つ（要件 8.1）。`crates-io.ps1` の段が `wintf`・`dola`・`wintf-winmsg-executor` を `bindings.rs` を含めて包み、`tool-bindings` に頼らず組めることと 10 MB の上限を確かめる（要件 8.7）。

### 記録と文書

#### 着地の数え（`research.md` の節「着地の数え」）

| Field | Detail |
|-------|--------|
| Intent | 要件 1.8・2.10・4.10・5.4・6.4・7.4・8.9 の数えと一覧を、手順と結果とともに 1 か所に残す |
| Requirements | 1.8, 2.10, 4.10, 5.4, 6.4, 7.4, 8.9, 9.4 |

**Responsibilities & Constraints**
- 数えのスクリプト（python・標準ライブラリ・`python -I <スクリプト> <根>`）の全文を節に載せる（`windows-rs-boundary-prep` の 9.1 の形）。
- 中身:
  - **1.8**: A＝`crates/` の `Cargo.toml` の `windows` の依存（`windows =`・`[…dependencies.windows]`）と `.rs` の `(?<![\w:])windows::`（`std::os::windows::`・`seat_windows::` を除く）が 0。`crates/pilot/examples/pilot-windows-rs-next/` は数えない。B＝`cargo tree -p areka -e normal -i windows --offline` と `-p areka-shiori-host` が空。C＝`Cargo.lock` に `name = "windows"` の 0.62 が無い。
  - **2.10**: lib の束縛の使っていない名前の警告を、lib の試験の組み立て（cfg(test) の lib だけ・`cargo check -p <crate> --lib --profile test`、bin だけの crate は `--bins --profile test`）で x64 と（i686 を組む crate は）i686 ごとに数えて 0。lib だけの組み立ての警告は試験だけの名前として数と名を記録する。試験と例の側の束縛は、指示書の名がどの試験・例のファイルにも現れないものが 0 であることを字面で数える。
  - **4.10**: `research.md` 11.5 の一覧を指し、全体テストの見張りが 0 件で通ったことを記録する。
  - **5.4**: 11 の型がそのまま通ったことと、足した型の一覧。
  - **6.4**: 生の値から取っ手を作り直す本番の所（`wintf` は `window_handle.rs` と `window_proc/` の中だけ・ほかの crate は 1 か所ずつ）と、取っ手の `.cast()` が 0（試験を数えない）。正規表現は minimal の形（`as HWND`・`as bindings::H…`・`.cast::<H…__>()`）へ合わせ直す。
  - **7.4**: 0.62 から 0.101 で名前・引数の形・定数の値が変わった所の一覧（書き換えの各タスクが確かめた所を集める）。
  - **8.9**: `cargo check -p areka -p areka-shiori-host --target aarch64-pc-windows-msvc` が通ったこと（全体テストには段を足さない）。

#### 文書

| Field | Detail |
|-------|--------|
| Intent | 依存の一覧・技術の文書・先進坑の記録を入れ替えの後の形に合わせる |
| Requirements | 9.1, 9.2, 9.3 |

**Responsibilities & Constraints**
- `THIRD-PARTY-NOTICES.md`: 全体テストの `-License` の段で作り直す（要件 9.1）。
- `tech.md`: Key Libraries の `windows`・`windows-core`・`windows-numerics` の行を 0.101 の系列と `windows-bindgen`（`tool-bindings` だけ）へ、`wintf-winmsg-executor` と `dola` の依存の記述を `windows-core` へ、「Windows API 境界では `windows::core::Result`」を `windows_core::Result` へ直し、crate ごとの束縛・束縛の作り方（指示書・`cargo run -p tool-bindings`・`--check`）・境界の受け渡しの形（包む構造体・借りの受け口・取っ手の包み型・値の型）・公開の口の見張りを足す（要件 9.2）。
- `structure.md`: crate の一覧に `tool-bindings` を足し、COM の持ち方（束縛は crate の非公開の module・crate の外へは `wintf::com::shared`）の記述を直す（要件 9.2）。
- 先進坑: `PUBLIC_0101_CHANGES.md` に、公開版 0.101.0・minimal の形・`--filter` のメソッドの絞り・`--dead-code` で `README.md` と `REWRITE_TABLE.md` から変わった所を書き、`README.md` に 1 行で指す。「判定」の欄は埋めない（要件 9.3）。`pilot-windows-rs-next` のコードと `Cargo.toml` には触らない（要件 1.1）。

### 進め方

| Field | Detail |
|-------|--------|
| Intent | 書き換えの量を、並行のサブエージェントで最大の速さで終える |
| Requirements | 4.11, 10.4, 10.5, 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7 |

**Responsibilities & Constraints**
- **層**（要件 11.1）: 上の「書き換えの層と確かめ」の L0〜L5。同じ層のタスクは触るファイルが重ならない形（crate の群ごと・指示書は crate ごとに別）に刻み、並行のサブエージェントで回す。
- **`wintf` の分け方**（要件 11.2）: 締めの前に、土台（束縛・`com/`・`numerics/`・`api.rs`・`win_style.rs`・`lib.rs`・`ecs/window/window_handle.rs`・`ecs/types.rs`・`com/shared.rs`）を 1 タスクで先に入れ、その後 `ecs/graphics/`（78 ファイル・2 つに分ける）・`ecs/window/`＋`ecs/window_proc/`（69 ファイル・2 つ）・`ecs/` のほかの module（widget・layout・tooltip・cursor・clickthrough・pointer・drag・world・types の約 54 ファイル）・`runtime/` と試験と例を並行に回す。
- **数を減らさない**（要件 11.3・11.4）: 並行に起こすサブエージェントの数をトークンを理由に減らさない。実装係・レビュー係のモデルは `tasks.md` の `_Dispatch:_` の既定のはしご。高速モード（fast mode）は使わない。
- **置き場**（要件 11.5）: 並行の実装係は席ごとに `CARGO_TARGET_DIR=target\wrm-lane-<n>`（`<n>` は同じ層の中の席の番号 1〜8）を使い、層をまたいで同じ番号を使い回して暖かいまま保つ。全体テスト・画素の比べ・見張りは既定の `target\` と `target\bindings-api-guard\`。着地の前に `target\wrm-lane-*` を消す（未決の問い 6）。
- **机**（要件 11.6）: 全体テストと画素の比べは排他テストの机で 1 回ずつ。走りの間は待たずに次の書き換えとレビューを並べる。
- **檻**（要件 4.11）: 包む構造体と受け渡しは確保を足さないので、`idle-alloc-churn` の檻（`wintf/tests/graphics/draw_tree_alloc_test.rs`・`areka-emo-present/src/draw_nodes_tests.rs`・本体の `runtime_tests/alloc_*_tests.rs`）は書き換えのタスクの中でそのまま緑に保つ。
- **`Cargo.lock`**（要件 10.4）: C37 で `Cargo.lock` に触るのはこの spec だけ。`areka-parsers`・`areka-seriko` に触らないと組めないと分かったら、触る前に止めて相手のセッションと開発者に知らせる（要件 10.5）。
- **決まりの置き場**（要件 11.7）: この進め方は要件・設計・タスクの中だけに置き、共通の文書を直さない。

## Data Models

### Domain Model
- **束縛**（crate ごと・非公開）: 指示書 1 枚から作る。持ち主は crate のタスク。生成物は手で直さない。
- **境界の型**（`wintf` が持ち主）: 包む構造体 23 種（描画の 3 種は安全なメソッドを持つ）・取っ手の包み型 5 種・値の型 4 種（＋既存の `SizeI`・`Size`）・旗の型 3 種。どれも束縛の型 1 つと同じ表現で、確保を持たない。
- **不変条件**: 公開の口に束縛の型が出ない（見張り）・束縛の公開の宣言が 0（見張り）・生成物の数＝指示書の `--out` の数（見張り）・受け渡しで参照の数が変わらない（試験）。

### Data Contracts & Integration
- **指示書の形**（`crates/tool-bindings/src/<名>.txt`）:
```
--out crates/wintf/src/bindings.rs
--dead-code
--filter
  D2D1CreateFactory DWriteCreateFactory
  ID2D1RenderTarget::{BeginDraw, EndDraw}
  IDWriteTextFormat::{}
  Windows.UI.Composition.ICompositor::{CreateSpriteVisual, CreateContainerVisual}
  Windows.UI.Composition.IVisual::{Offset, Size}
```
WinRT のメソッドはフィルターに属性の名（`Offset`）で書くと `SetOffset` が出る（`research.md` 10.1 の写しで確かめた書き方）。
`--implement` を使う crate だけ `--implement Windows.Win32.<名> …` の行を足す。

## Error Handling

### Error Strategy
- Windows の API の失敗は今と同じく `windows_core::Result`（`HRESULT` の `.ok()`・`BOOL` の `.ok()`・`Error::from_thread`）で返し、ログの文言と `error!`＋`Err` の形を変えない（要件 8.4）。
- 道具と見張りは失敗を終了コード（非 0）と ASCII の 1 行で返す。見張りが読めない（JSON が無い・nightly が無い・較正が外れる）ときは緑にせず赤にする。

### Error Categories and Responses
- **組み立ての誤り**: IID の不一致（`as_interface` の `const` の確かめ）・束縛の型の取り違え・`Send` の欠け。`cargo test -p <crate> --no-run` で拾い、その crate のタスクの中で直す。
- **指示書の誤り**: メタデータに無い名は生成が止まる。`--implement` の名の書き方の誤りは黙って `_Impl` が出ないので、`#[implement]` の組み立ての誤りで拾う。
- **見張りの赤**: 漏れ・`c_void` の表の食い違い・較正の外れ・生成物の数の食い違い・束縛の公開の宣言。

### Monitoring
- 全体テストの段の一覧（`OK`／`FAIL` と秒）に 2 段が並ぶ。見張りは歩いた項の数を出す（0 項で緑にならないことの手がかり）。

## Testing Strategy

- **単体の試験**:
  - 旗の型 3 種の組み合わせ（`|`・`contains`）が 0.62 のときと同じ値になること（代表の組・`wintf/src/win_style.rs` の兄弟の試験）。
  - 0.101 のメタデータに無い 4 つの定数が 0.62 と同じ値であること（`wintf` の `THREAD_SYNCHRONIZE`＝0x0010_0000・`areka-update` の HTTP＝1・HTTPS＝2・`areka-shiori-client` の `PROCESS_SYNCHRONIZE`）。
  - 値の型 `RectI`・`PointI`・`ColorF`・`RectF` が束縛の構造体と同じ大きさと並びであること（`size_of`・欄の値の往復）。
  - D2D でない拡張の trait の試験（`wintf/tests/com/dwrite_test.rs`・`wic_test.rs` から移したもの）が同じことを確かめて緑。`areka-emo-text` の `GetClusterMetrics` の 2 回呼びの関数は今の文字の測りの試験がそのまま確かめる。
- **統合の試験**:
  - 参照の数の試験（包む構造体と借りの受け口と `from_ref`・DirectWrite の書式とレイアウト・実 GPU の D2D のデバイスとデバイスコンテキスト）。
  - 描画の 3 種の安全なメソッドの試験（`wintf/tests/com/d2d_ext_test.rs`・`tests/graphics/surface_systems_test.rs` を包む構造体のメソッドへ書き換えたもの）。
  - `log-capture-kit` の見張り（生成物の数・束縛の公開の宣言 0・1,000 行・同期の送信）。
  - 公開の口の見張りの較正（検体の 6 つの漏れと 3 つの漏れでない物）。
  - 確保の檻（`idle-alloc-churn`）と、スレッド名簿・SHIORI の受け渡し（i686 の helper を含む）の今の試験。
- **E2E／実機**:
  - 実 GPU の画素の比べ（4 場面・違う画素 0）。
  - 今の実 GPU の読み戻しの試験（`wintf`・`areka-emo-present`・`areka-emo-text`）と例の試験（`crates/pilot`・`wintf` の例）。
- **組み立ての確かめ**: 各タスクは `cargo test -p <crate> --no-run` まで。全体の 1 回は全体テスト（`tools/test-all.ps1 -Format -License` は完了のとき）と aarch64 の `cargo check`。

## Performance & Scalability
- 受け渡しの費用は 0: 包む構造体は `#[repr(transparent)]`、読み替えは `as_interface` と `from_ref`（QueryInterface も AddRef も無い）、安全なメソッドは `#[inline]` で拡張の trait の impl へ渡すだけ、総称は単相化。確保の檻が確保の数を固定し、参照の数の試験が AddRef の無いことを固定する。
- WinRT の基のインターフェースは作るときに 1 回だけ取るので、描く間の QueryInterface は増えない。

## Migration Strategy

- 移し方は上の「書き換えの層と確かめ」。`main` には 1 本の PR で入れ、途中の層は作業のブランチの中だけで混ざる。
- 戻し: 着地の前ならブランチを捨てるだけ（`main` は 0.62 のまま）。

## 設計の討議で決めたこと

どの問いも、ここに書いた形で決めた（11 は要件 4.5 の文言を広げ、2・4 は要件 4.10 に「閉じる」の行き先と安全なメソッドの対象を書き足した）。

1. **WinRT の基のクラスのメソッド（17 か所）**: 作るときに基のインターフェースを 1 回取り、派生の物と並べて持つ（呼ぶたびの `.cast()` の QueryInterface と AddRef を描く間に足さない）。
2. **`wintf` の拡張の trait 12（`windows` の COM の型そのものへの impl）と、crate をまたいで多く呼ばれる COM の安全な包み**: 12 はすべて `pub(crate)` にする（外の束縛の型には impl が届かないため、公開のままでは外から使えない）。そのうえで、`wintf` の外の 2 つ以上の crate が本番のコードでメソッドを呼ぶ COM（D2D の `D2D1Device`・`D2D1DeviceContext`・`D2D1CommandList`）は、外の crate が今安全に呼んでいる拡張の trait のメソッド 8 つを、包む構造体の安全なメソッドへ同じ名で移す。`from_ref` で借りの受け口の中からも同じメソッドを呼べる。文字の側（DirectWrite と字の並びの描画）は `windows-text` が置き換えるので安全なメソッドを持たせず、`areka-emo-text` が自分の束縛で生のまま呼ぶ。WIC・D3D11／DXGI・合成の COM は外の使い手が 1 crate 以下（試験と例だけ）なので安全なメソッドを持たせない。今 `unsafe` で生のメソッドを呼んでいる所は生のまま（`research.md` 11.9）。
3. **公開の `From`（`RECT`・`POINT`・`SIZE`・`D2D_RECT_F`・`D2D_SIZE_F` と `wintf` の型の間）と `pub use D2D_RECT_F`**: 消し、変換は使う crate の中で書く。`Aabb` の中身は自前の `RectF`。
4. **要件 4.10 の 4 つの形の外の行き先「閉じる」**: 公開をやめて crate の中へ入れる行き先を 2・3 の 48 項（拡張の trait 38・変換 10）に使い、一覧（`research.md` 11.5）に記す。拡張の trait の 54 項のうち 16 項は包む構造体の安全なメソッドへ移る（包む構造体の行き先の内）。外で使われていない公開の項（偶然の `pub`）も同じく閉じてよいとする。
5. **タスクの確かめ**: 実装係は `cargo test -p <crate> --no-run` と `cargo test -p <crate>` まで回す（`cargo check` だけにしない・IID の誤りが組み立てでしか出ないため）。`wintf` の module の並行のタスクは自分のファイルの誤り 0 までで、組み立ては締めのタスク。
6. **並行の組み立ての置き場**: 席ごとに `target\wrm-lane-<n>`（8 まで・層をまたいで使い回す・着地の前に消す）。冷えた組み立て 1 回分の容量が席の数だけ要る。
7. **生成物を見張りから外す見分け**: 指示書の `--out` の一覧（ファイル名や頭の行ではない）と、数の逐語の定数 `GENERATED_BINDINGS_COUNT`。
8. **画素の比べの仕掛け**: `areka-emo-text` の `#[ignore]` の試験 2 本（書き出しと比べ）を 0.62 のうちに書き、着地の後も残す。場面は 4 つ（ゴースト・横書き・縦書き・合成の重なり）。
9. **束縛の食い違いの見張り**: `tool-bindings --check`（一時の置き場へ作ってバイトで比べる）。上流の「回して `git diff --exit-code`」は作業木を書き換え、未コミットの正しい直しも赤にするので採らない。
10. **統合の試験と例の束縛**: crate ごとに試験の側の束縛（`tests/support/bindings.rs`・指示書 `<package>.dev.txt`）を持ち、`dead_code` を許して読む（全部が試験だけの名前）。使っていない名前は字面の数えで 0 を示す。
11. **包む構造体の置き場と名と入口**: `wintf::com::shared` に 23 種を 1 揃い（`areka-emo-text`・`areka-emo-present` も同じ型を使う・22 種に安全なメソッドのための `D2D1SolidColorBrush` を足す）。名はインターフェースの名から `I` を除いた名。入口は `new<T: Interface>(T)`（持ち主を移す・AddRef なし）と `from_ref<T: Interface>(&T) -> &Self`（借りて見る・AddRef なし）の 2 つで、出口は `as_interface` だけ。`from_ref` に合わせて、要件 4.5 の文言を「自分の束縛の型か `wintf` の包む構造体へ」と広げた。
12. **窓でない取っ手の包み型の置き場**: `WindowHandle` と同じ `ecs/window/window_handle.rs` に置き（要件 6.1 の「取っ手の型」の置き場）、外の crate が作る物のため `from_raw` を公開する。
13. **公開の口の見張りの道具立て**: nightly の rustdoc の JSON を python（標準ライブラリ）で総称に歩き、毎回の較正の検体で形式の変化を拾う。nightly は日付つきの 1 つに固定し、上げるときは Revalidation Triggers の手順で行う。nightly と python が全体テストの前提に加わる（python は `tools/perf` で既に前提）。
14. **列挙と旗の値の綴り**: `wintf` の窓の 3 種のほかは、公開の署名に整数の型（`i32`／`u32`）を書く。rustdoc の JSON は整数の別名を整数に解くので、見張りはこの綴りの違いを見ない（型の取り違えは起きない）。

# Brief: windows-rs-boundary-prep

> 起票: 2026-12-03（棚卸㊼で `windows-rs-migration` から分けた）。windows-rs の移行の 2 本の直列の 1 本目＝① この spec → ② `windows-rs-migration`。`windows` 0.62 のまま着地する下ごしらえ。決まったことの出どころは `.kiro/specs/windows-rs-migration/brief.md`（束縛の境界・`Send`／`Sync` の扱いの【決まり】）と `roadmap.md` の「windows-rs の移行」の節、土台の実測は先進坑 `completed/pilot-windows-rs-next` の一次記録 `crates/pilot/examples/pilot-windows-rs-next/README.md`。区分 A。版は v0.2.0。

## Problem
`windows-rs-migration` は全部の crate を `windows` 0.62 から `windows-core` 0.101 と `windows-bindgen` の束縛へ一気に入れ替える（0.62 と 0.101 を main で混ぜない、が開発者の決まり）。入れ替えの中には、版を変えなくてもできて、しかもコンパイルエラーにならずに壊れうる仕事が混ざっている。

- 描画の一族の外の crate が、公開の口に `windows` の型を出している。0.101 では束縛が crate ごとに別の型を作るので、そのままだと境界で型が合わない。
- 0.62 は D2D・DirectWrite・D3D11 の型に `Send` を付けていたが、0.101 の束縛は付けない。自動の `Send` に頼る Component は組めなくなる。束縛の型にまとめて付けると、スレッド安全でない物まで通る。
- 0.101 の COM の実装は `'static + Send + Sync` が必須で、`Rc`・`RefCell` を持つ受け手は組めない。
- `HWND` の `.cast()` は違う束縛の取っ手でも通ってしまう。
- 出荷する exe に `human-panic` → `sysinfo` → `windows` 0.62 の道が残り、0.62 を外し切れない。

これらを入れ替えの PR に混ぜると、1 本の PR が大きくなり、壊れた所を見つけにくい。

## Current State
2026-12-03 の調べ（main `75c968c7`・コードは読んだだけ）。着手のときに調べ直すこと。

### 公開の口に出ている `windows` の型
- `areka-shiori-host-ipc`（`src/lib.rs` 640・`src/frames.rs` 193）: `encode_hwnd_le(HWND)`・`hwnd_from_u32 -> HWND`・`read_copydata(LPARAM)`（`unsafe`）・`send_flags -> SEND_MESSAGE_TIMEOUT_FLAGS`・`send_copydata`・`send_copydata_response`・`send_request`（どれも `target: HWND, self_hwnd: HWND`）・`frames.rs` の `send_copydata_detached`（同じ）。使い手＝`areka-shiori-client`（`client.rs`・`host_inbox.rs`・`parent_window.rs`・`lifecycle.rs`・`shiori4.rs` と試験）・helper の `areka-shiori-host`（`window.rs`・`relay_host.rs`・`uplink.rs`・`engine.rs`・`lib.rs` と試験）・`areka-ghost` の `shiori_wiring.rs`・kanade の試験 2 本。
- `wintf-winmsg-executor`（`src/lib.rs` 585・`src/util/window.rs` 362・`src/util/msg_filter_hook.rs` 64）: `MessageLoop::run` の `&MSG`・`get_instance_handle -> HINSTANCE`・`WindowMessage { hwnd: HWND, wparam: WPARAM, lparam: LPARAM }`・`Window::hwnd -> HWND`。使い手＝`areka-actor` の `ui.rs`・`wintf` の `lib.rs`・`areka-emo-text` の試験の足場・例 2 本。
- ほかの描画の一族の外の crate（`dola`・`areka-update`・`areka-placement`・`areka-input`・`areka-session` ほか）の公開の口は、12-01 の字面の数では 0（着手のときに数え直す）。

### `Send`／`Sync`
- 明示の `unsafe impl Send`／`Sync` は今 65 個・26 ファイル（wintf 24・`wintf/src/runtime/window_registry.rs`・`areka-emo-present` の `presenter.rs` と `presenter/hub.rs`）。
- 自動の `Send` に頼る Component の全数は未調査。分かっている 1 つは `crates/wintf/src/ecs/widget/text/typewriter/mod.rs`（361 行・`IDWriteTextLayout` を持つ）。

### COM の受け手（`#[implement]`）
- `crates/areka-emo-text/src/viewbox_draw_underline.rs`（454）の `UnderlineRecorder`＝`Rc<RefCell<Vec<…>>>` と `Cell` を持つ。
- `crates/areka-emo-text/src/viewbox_draw_glyphs.rs`（541）の `ArtRenderer(Rc<Painter>)`＝`Painter` が `RefCell` を 2 つ持つ（`windows-rs-migration` の brief に無かった 3 つ目）。
- 試験の `crates/areka-emo-text/src/draw_line_store_tests.rs`（943）の `GlyphRecorder`＝`RefCell`。
- SHIORI の COM（`shiori-abi`・`shiori4-testdll`・`areka-ghost` の `shiori_inproc.rs`）は `shiori4-com-retire` で消える。

### `HWND` の作り直し
- 字面の `.cast()` で `HWND` を作る所は今 0。`HWND(…)` で作り直す所は本番で 20 前後（wintf の `ecs/window_proc/mod.rs` 6・`ecs/pointer/nchittest_cache.rs` 5・`ecs/window_proc/lifecycle.rs` 4・`ecs/window/command.rs` 3・`runtime/wndproc_bridge.rs` 1 ほか）、試験で 30 前後。`areka-shiori-host-ipc` の `hwnd_from_u32` も作り直しの 1 つ。

### `human-panic`
- 使う所: `crates/areka/src/main.rs:86` の `human_panic::setup_panic!()`（`crates/areka/Cargo.toml` の `[dependencies]` 39 行）と、wintf の例 7 本（`examples/{clip_demo, graphics_reinit_test, postmessage_click_demo, tooltip_demo, typewriter_demo, visual_tree_demo}.rs`・`examples/taffy_flex_demo/main.rs`・`crates/wintf/Cargo.toml` の `[dev-dependencies]` 39 行）。workspace の `Cargo.toml` 16 行（`2.0.6`）・`Cargo.lock`（2.0.8）・`THIRD-PARTY-NOTICES.md` 2805 行・`tech.md` 45 行。
- `human-panic` 2.0.8 が最新で、`sysinfo` は最新でも `windows` を `>=0.62, <0.63` に縛る＝版を上げても道は消えない。
- 試験の落ちの報告には自前の `crash-report-kit`（試験専用）が既に在る。

## Desired Outcome
- 描画の一族の外の crate の公開の口に `windows` の型が出ていない。`HWND` は自前の取っ手の型か `*mut c_void` で渡る。
- 自前の Component の `Send`／`Sync` が、1 つずつ不変条件を書いた明示の `unsafe impl` で付いている。束縛の型にまとめて付けた所は無い。
- COM の受け手が `'static + Send + Sync` を満たす。
- `HWND` を作り直す所が決めた所に集まっている。
- `areka` と `wintf` が `human-panic` を引かない。落ちたときの知らせは今と同じかそれ以上に残る。
- `windows` は 0.62 のまま。動きは変わらず、今の試験がすべて緑。

## Approach
- **公開の口**: `areka-shiori-host-ipc` は `HWND` を自前の取っ手の型（u32 の札の行き来と合う形）か `*mut c_void` にし、`LPARAM`・送りの旗は自前の型か整数で受ける。`wintf-winmsg-executor` は `MSG`・`WindowMessage` を自前の型にするか、口を `*mut c_void` と整数に替える。どちらにするかは設計の段。中では今の `windows` 0.62 を使い続けてよい。
- **`Send`／`Sync`**: 0.101 の束縛で `Send` でなくなる型（D2D・DirectWrite・D3D11・WIC の COM の型）を持つ Component と Resource を全部数え、1 つずつ「どのスレッドから触るか」の不変条件を `// SAFETY:` に書いて付ける。0.62 では自動で付いていても、明示の impl はそのまま組める。数え漏れは ② の入れ替えのコンパイルで見つかる。
- **COM の受け手**: `Rc` → `Arc`、`RefCell`／`Cell` → `Mutex` か原子の型、など 0.62 で組める形に替える。`Draw` の 1 回の間だけ生きる受け手なので、錠の競合は起きない。
- **`HWND` の作り直し**: 作り直す所を wintf の窓の手続き（`window_proc/`）と取っ手の型（`window_handle.rs`）の中に集め、ほかは取っ手の型を通す。
- **`human-panic` の代わり** 【推す】: 標準ライブラリの `std::panic::set_hook` で、落ちた場所と中身を tracing のログ（`log_history` が出すファイル）に書く自前の受け手。依存は足さない。メッセージボックスは出さない。wintf の例 7 本は行を消すだけにするか、同じ受け手を `wintf` の例の足場に置くか（設計の段）。

## Scope
- **In**: `areka-shiori-host-ipc` と `wintf-winmsg-executor` の公開の口と、その使い手の書き換え（本番と試験）・ほかの描画の一族の外の crate の公開の口の数え直しと書き換え・自前の Component と Resource の `Send`／`Sync` の全数の数えと明示の `unsafe impl`・COM の受け手 3 つの形・`HWND` を作り直す所の集約・`human-panic` の代わりと撤去（`crates/areka/Cargo.toml`・`crates/wintf/Cargo.toml`・workspace の `Cargo.toml`・`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・`tech.md`）。
- **Out**: 下の「Out of Boundary」。

## Boundary Candidates
- `areka-shiori-host-ipc` の口と、SHIORI の client と helper の使い手。
- `wintf-winmsg-executor` の口と、`areka-actor`・`wintf` の使い手。
- `Send`／`Sync` の全数（wintf・`areka-emo-present`・`areka-emo-text`・`areka-runtime`）。
- COM の受け手（`areka-emo-text` の 3 ファイル）。
- `HWND` の作り直しの集約（wintf の `window_proc/`・`window_handle.rs`）。
- `human-panic` の代わり（本体の `main.rs` と wintf の例）。

## Out of Boundary
- `windows` の版を変えること・共有の束縛の crate・`windows-bindgen` の生成（② `windows-rs-migration`）。
- 描画の一族の中（`wintf`・`areka-emo-text`・`areka-emo-present`）の公開の口の型を替えること（一族は 1 つの共有の束縛を持つ＝② で入れ替える）。
- SHIORI の COM の撤去（`shiori4-com-retire`）。
- 描画・文字・窓の動きを変えること。
- 上流のフォークや `[patch]`。

## Upstream / Downstream
- **Upstream**: ✅ `pilot-windows-rs-next`。`shiori4-com-retire`（未完了・SHIORI の COM の受け手が消えてから数える。働きの上では待たないが、`Cargo.lock` の席と `areka-ghost` の `shiori_wiring.rs` で重なる）。
- **Downstream**: ② `windows-rs-migration`（この spec の着地を待つ）。

## Existing Spec Touchpoints
- **Extends**: なし。
- **Adjacent**: 公開の口を広く触る＝同じウェーブに置かない相手が多い。`instant-to-interrupt-ticks`（`areka-shiori-client` の `host_inbox.rs`・helper の `relay_host.rs`・`areka-shiori-host-ipc` の `frames.rs`・wintf の `ecs/window/command.rs`・本体の `main.rs`・`Cargo.lock`）・`shiori4-com-retire`（`Cargo.lock`・`areka-ghost`）・`multi-ghost-runtime`／`multi-ghost-closing`（本体の `main.rs`）。

## Constraints
- `windows` は 0.62 のまま（main で 0.62 と 0.101 を混ぜない）。
- `unsafe impl Send`／`Sync` は束縛の型にまとめて付けない。1 つずつ `// SAFETY:` に不変条件を書く。
- メッセージボックスを出さない・ログ無しの失敗の道を作らない。
- 1 ファイル 1,000 行（`ecs/window/command.rs` 945・`draw_line_store_tests.rs` 943 は行を足さない形で）。
- `wintf`・`wintf-winmsg-executor` は `publish = true`＝口を替えると公開の版が変わる。
- **優先度**: 区分 A（`windows-rs-migration` から引き継ぐ）・v0.2.0。

## 申し送り（shiori4-com-retire より）

- `shiori-abi`・`shiori4-testdll`・`areka-ghost` の `shiori_inproc.rs` は消えた（着地済み）。SHIORI の COM は数に入れない。

## 2026-12-06 棚卸㊿の再測定（main a03fe3d2）
- **前提の変化**: ✅ `multi-ghost-closing`（PR#555）・✅ `extra-character-windows`（PR#556）・✅ `idle-cpu-load`（PR#557）が着地した。3 本とも `Cargo.lock` を変えていない＝依存の席は空いたまま・同じウェーブに置けなかった `multi-ghost-closing` も消えた＝依存の木の先頭。本体の `main.rs` は 664 行で、`human_panic::setup_panic!()` は 92 行のまま。wintf の `Cargo.toml` は機能 `test-support` が増え、`human-panic` の行は 41 行目へ動いた（6 つの crate の試験が `wintf` をその機能つきで引く）。wintf の `typewriter/mod.rs` は 379 行（刻みの起こしが入った）・`runtime/wndproc_bridge.rs` は 251 行。3 本が足した `pub` の口に `windows` の型（`HWND`・`RECT` ほか）は 0。明示の `unsafe impl Send`／`Sync` の数は前回から変わらない。前回からの続き: `areka-ghost` の `shiori_wiring.rs` は `windows` の型を通さない＝触らない。
- **触るファイル**: `crates/areka-shiori-host-ipc/src/{lib 640, frames 193, send_timeout_tests 342, frames_tests 141}.rs`・`crates/wintf-winmsg-executor/src/{lib 585, util/window 362, util/msg_filter_hook 64}.rs` と例 2 本・使い手 `crates/areka-shiori-client/src/{client, host_inbox, parent_window, lifecycle, shiori4}.rs` と試験・`crates/areka-shiori-host/src/{window 571, relay_host, uplink, engine, lib}.rs` と試験・`crates/areka-actor/src/ui.rs`・`crates/wintf/src/lib.rs`・kanade の試験（`tests/kanade/idle_pump_test.rs` が `hwnd_from_u32`・`send_copydata` を使う）・`Send`／`Sync` の 27 ファイルと数えて見つかる Component（`wintf/src/ecs/widget/text/typewriter/mod.rs` ほか）・`crates/areka-emo-text/src/{viewbox_draw_underline 454, viewbox_draw_glyphs 541, draw_line_store_tests 943}.rs`・wintf の `ecs/window_proc/{mod, lifecycle}.rs`・`ecs/pointer/nchittest_cache.rs`・`ecs/window/command.rs` 945・`runtime/wndproc_bridge.rs` 251・`ecs/window/window_handle.rs`・`crates/areka/src/main.rs`（92 行の 1 行）・wintf の例 7 本・`crates/areka/Cargo.toml`（39 行）・`crates/wintf/Cargo.toml`（41 行）・workspace の `Cargo.toml`（16 行）・`Cargo.lock`・`THIRD-PARTY-NOTICES.md`（2805 行）・`.kiro/steering/tech.md`（45 行）。
- **触らないもの**: `areka-session` の `ghost_switch.rs`（242 行に割られた・`windows::` 0）・kanade の `msg.rs`・`areka-ghost` の `runtime.rs` と `shiori_wiring.rs`・`areka-emo-text` の `underline.rs`。`areka-input` は `windows::` を今も `balloon_wheel.rs`・`cursor_answer.rs` と試験の中だけで使う（公開の口に出ていなければ触らない・着手のときに確かめる）。
- **規模**: 8〜11 タスクのまま。
- **先に要るもの**: 働きの上では無い。同じウェーブに置けない相手＝`windows-rs-migration`（全部・この spec の後）だけ。`ghost-call` とは、あちらが新しいメニューの枠の登録を本体の `main.rs`（383〜387 行に並ぶ）に足さなければ 0。`mcp-ssp-catch-up`・`seat-switch-target-race` とは 0。`idle-memory-growth` とは、あちらが `main.rs` と、この spec の触る wintf のファイル（`Send`／`Sync` のファイル・`window_proc/`・`typewriter/mod.rs` ほか）に触らなければ 0（診断の数え上げは新しいファイルか `ecs/world/cost_diag.rs` へ）。公開の口を広く触るので、相手の少ないウェーブが無難なのは変わらない。
- **席**: `Cargo.lock` の席を使う（`human-panic` と、その下の `sysinfo` ほかが抜ける）。emo-text の `lib.rs` の席は使わない。
- **優先度の区分**: A（`windows-rs-migration` から引き継ぐ）。版は v0.2.0。
- **要件定義のモデル**: Opus＝境界の形・`Send` の扱いは開発者の【決まり】で決まっていて、骨組みを決める分かれ道は残っていない。
- **分割の案**: 無し。
- **議題の候補**: ⑴ `human-panic` の代わりに何をどこへ書くか（利用者に見える・【推す】は tracing のログへ書く自前の受け手）。⑵ `HWND` の受け渡しを自前の取っ手の型にするか `*mut c_void` にするか。⑶ `Send`／`Sync` の全数の数え方と、数え漏れを ② に回してよいか。⑷ 公開の口を替えると `wintf-winmsg-executor` の公開の版が上がる＝② の公開とまとめるか。
- **見つけた穴・古くなった記述**: Current State の `main.rs:86`（今は 92 行）・「65 個・26 ファイル」（前回の数えで 66・27）・`typewriter/mod.rs`（361 行＝今は 379 行）・`crates/wintf/Cargo.toml` の 39 行（今は 41 行）・使い手の `areka-ghost` の `shiori_wiring.rs`、Upstream の `shiori4-com-retire`（未完了＝着地済み）、Adjacent の `instant-to-interrupt-ticks`・`shiori4-com-retire`・`multi-ghost-runtime`（どれも着地済み）が古い。

# 設計: windows-rs-boundary-prep

## Overview

**Purpose**: windows-rs の移行（② `windows-rs-migration`）の入れ替えの PR を「版と束縛を替えるだけ」に近づけるため、`windows` 0.62 のまま、0.101 で組めなくなる所と黙って壊れうる所を先に直す。直すのは 5 つ。一族の外の crate の公開の口から windows の束縛の型を外すこと・`Send`／`Sync` を型ごとの明示の `unsafe impl` にすること・COM の受け手を `'static + Send + Sync` にすること・取っ手を作り直す所を決めた所に集めること・`human-panic` を外して自前の知らせに替えること。

**Users**: areka の開発者（② を進める人）。利用者に見える変化は、areka が落ちたときの知らせの残り方だけである（`%TEMP%` のテキストのファイルと error の記録）。

**Impact**: `areka-shiori-host-ipc` と `wintf-winmsg-executor` の公開の口が、取っ手を `*mut c_void`、メッセージの値を整数で渡す形に変わる。wintf の中では、executor から届いた生の値を窓の手続き（`ecs/window_proc/`）の 1 つの型へ写し、`HWND` を作り直すのは取っ手の型（`ecs/window/window_handle.rs`）の 1 つの関数だけにする。`Cargo.lock` から `human-panic` を含む 22 のパッケージが抜ける。

### Goals
- 一族の外の crate の公開の口に出る windows の束縛の型を 0 にする（`areka-session`・`areka-kanade`・`areka-mcp` の分は申し送り。数え直しの見込みは 0）。
- ② で自動の `Send` が消える自前の型に、作る・使う・捨てるスレッドを書いた明示の `unsafe impl` を付け、今ある wintf の 55 個の SAFETY も同じ形へ書き直す。
- `areka-emo-text` の COM の受け手 3 つが `'static + Send + Sync` を満たす。
- `HWND` を生の値から作り直す本番のコードが、wintf では `window_handle.rs` の 1 か所、一族の外では crate ごとに 1 か所だけになる。
- `human-panic` を外し、落ちた場所・中身・スレッドの名前を error の記録と `%TEMP%` のファイルに残す。
- 動きは変えず、今の試験がすべて緑のまま着地する。

### Non-Goals
- `windows` の版を変えること・共有の束縛の crate・`windows-bindgen` の生成（②）。
- 描画の一族の中の crate の公開の口の型を替えること（② で共有の束縛へまとめて入れ替える）。
- `wintf-winmsg-executor`・`wintf` の版上げと crates.io への公開（v0.2.0 のリリースで行う）。
- 0.101 の束縛で `Send`／`Sync` が足りるかを、この spec の中で確かめること（確かめは ② の入れ替えのコンパイル）。
- 落ちたときの知らせを利用者に見せる画面や、次の起動での案内（起動中の印の仕組みは別にあり、触らない）。

## Boundary Commitments

### This Spec Owns
- `areka-shiori-host-ipc` の公開の口（取っ手・`lparam`・送りの旗の形）と、その使い手（`areka-shiori-client`・`areka-shiori-host` の本番と試験）の書き換え。
- `wintf-winmsg-executor` の公開の口（`WindowMessage`・`Window::hwnd`・`get_instance_handle`・窓の手続きの閉包の戻り値・`ex_style`・`MessageLoop::run` の閉包の引数）と、その使い手（wintf・client・host・`pilot` の例）の書き換え。
- wintf の中の、executor の生の値を束縛の型へ写す 1 つの型（`crate::ecs::WindowMessage`）と、`HWND` を作り直す 1 つの関数（`WindowHandle::from_raw`）。
- 自前の型の明示の `Send`／`Sync`（新しく付ける 5 つの型と、wintf の今ある 55 個の SAFETY の書き直し）。
- `areka-emo-text` の COM の受け手 3 つの中の状態の持ち方。
- 本体の panic の知らせ（新しいファイル `crates/areka/src/panic_report.rs`）と、`human-panic` の撤去（Cargo の 3 ファイル・`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・`.kiro/steering/tech.md`・wintf の例 7 本）。
- 着地のときの数え直しの記録（この spec の `research.md` の節）と、② への申し送り（`.kiro/specs/windows-rs-migration/brief.md`）。

### Out of Boundary
- `areka-session`・`areka-kanade`・`areka-mcp`・`tools/perf`・本体の `menu/` のファイル（ウェーブ C35 の約束 ⑶）。`areka-kanade` の試験 `tests/kanade/idle_pump_test.rs` も触らない（ipc の関数の名前と引数の並びを保つので、手を入れずに組める）。
- `areka-session/src/log_history.rs`（panic の受け手は使うだけで、中を変えない）。
- 本体の `main.rs` の 2 行（`mod panic_report;` と `human_panic::setup_panic!()` の置き換え）のほか。
- `crates/wintf/src/ecs/window/command.rs`（`HWND(…)` は試験の mod の中だけ＝触らない）。
- `areka-shiori-testdll` の本番のコード（試験用の DLL＝数えない）。
- 描画・文字・窓・SHIORI の受け渡しの動き。
- 上流のクレートのフォークと `[patch]`。

### Allowed Dependencies
- 依存の向き（左は右を知らない）:
  - `wintf-winmsg-executor` → `wintf` → `areka-emo-*`・`areka-runtime` → 本体
  - `areka-shiori-host-ipc` → `areka-shiori-client`・`areka-shiori-host`
  - ipc は executor に依存しない（i686 の helper も使う最下層のまま）。executor は wintf を知らない。
- 使ってよいもの: 標準ライブラリ（`std::panic`・`std::backtrace`・`std::sync`・`std::fs`・`std::env::temp_dir`）・今の `windows` 0.62・今の `tracing`。
- 試験で使ってよいもの: 今ある開発専用の依存（`temp-path-kit`・`log-capture-kit` の `capture`＝`roots/edit_tests.rs` と同じ書き方）。`log_history::capture_begin`／`capture_finish` は `log_history::init()` の据えた受け口を通った記録しか拾わず、本体の試験の実行ファイルでは誰も `init()` を呼ばないので使わない。
- 依存のクレートを足さない（8.2）。外すのは `human-panic` とその下だけ。

### Revalidation Triggers
- `wintf-winmsg-executor`・`areka-shiori-host-ipc` の公開の口の形が変わる（② の executor・ipc・client・host の束縛の境界に直に効く）。
- 明示の `unsafe impl` の SAFETY が前提にするスレッドの約束が変わる（例: wintf の 13 本のスケジュールのどれかを UI スレッドから外す・`WintfTaskPool` の閉包が捕まえる物が増える・COM を持つ Component を触るシステムが `par_iter`／`ComputeTaskPool` で作業スレッドへ仕事を出し始める・COM の受け手が `Draw` の外まで生きる）。
- 落ちたときの知らせのファイルの名前・置き場・中身の形が変わる（それを読む道具や手順ができたとき）。
- ② の入れ替えのコンパイルで、この spec の数えに無い `Send`／`Sync` の不足が見つかる（② で足し、この spec の記録には戻らない）。

## Architecture

### Existing Architecture Analysis
- ipc（`lib.rs` 640 行・`frames.rs` 193 行）は `HWND`・`LPARAM`・`SEND_MESSAGE_TIMEOUT_FLAGS` を 8 か所の公開の口に出している。送りの本体は非公開の `send_cds` の 1 つで、`SendMessageTimeoutW` を呼ぶのもここだけ。
- executor（`util/window.rs` 362 行・`lib.rs` 585 行）は 10 か所。`MessageLoop::run` の閉包の `&MSG` を読む使い手は 0（どれも `_` で受ける）。
- wintf の窓の手続きは `runtime/wndproc_bridge.rs` の `make_wndproc` が executor の閉包として受け、`ecs/window_proc/mod.rs` の `dispatch_window_message`（配送表）へ渡す。配送表とその下の受け手は `HWND`・`WPARAM`・`LPARAM` で書かれ、試験 12 ファイル前後が `crate::executor::util::WindowMessage { hwnd: HWND(…), … }` を組んで配送表を呼ぶ。
- wintf の 13 本のスケジュールはすべて `SingleThreadedExecutor` で、`try_tick_world` は UI スレッドから呼ばれる（`ecs/world/mod.rs` の `single_threaded_schedules`）。World の持ち主は `WinApp`（UI スレッドの `Rc`）。背景のスレッドへ渡るのは `WintfTaskPool::spawn` の閉包が捕まえる `WicCore` と局所の値だけ。例外が 2 つある: `ecs/common/tree_system.rs` の `propagate_parent_transforms` は単一スレッドのスケジュールの中から `par_iter_mut`・`ComputeTaskPool::scope` で作業スレッドへ仕事を出す（触るのは `Arrangement`／`GlobalArrangement` だけで COM を持たない）。`BitmapSourceResource` は `WintfTaskPool` の作業スレッドで作られ、mpsc で UI スレッドへ移る。
- 本体は bin だけの crate で、`mod` は `main.rs` に並ぶ。`human_panic::setup_panic!()` は `main.rs:92`、`log_history::init()` はその次の行。

### Architecture Pattern & Boundary Map

採る形は「境界では生の値、作り直しは決めた 1 か所」。一族の外の crate は取っ手を `*mut c_void`、メッセージの値を整数で受け渡し、束縛の型へ戻すのは各 crate の中の 1 つの関数だけにする。

```mermaid
graph LR
    subgraph OutsideFamily
        Executor[wintf winmsg executor]
        Ipc[shiori host ipc]
        Client[shiori client]
        Host[shiori host helper]
    end
    subgraph DrawingFamily
        Bridge[wintf wndproc bridge]
        WinProc[wintf window proc message]
        Handle[wintf window handle from raw]
        Zorder[wintf zorder apply os]
        Factory[wintf window factory]
        EmoText[emo text com receivers]
        Body[areka body panic report]
    end
    Executor -->|raw values| Bridge
    Bridge --> WinProc
    WinProc --> Handle
    Zorder --> Handle
    Factory -->|raw hwnd| Handle
    Executor -->|raw hwnd| Client
    Executor -->|raw hwnd| Host
    Ipc -->|raw hwnd and isize| Client
    Ipc -->|raw hwnd and isize| Host
```

**Architecture Integration**:
- 選んだ形: 生の値の境界（winit・raw-window-handle と同じ流儀）。newtype（`RawHwnd` ほか）は作らない＝使い手はどのみち束縛の型へ写し、型が増えるだけになる（要件の討議 D-4 で確定）。
- 責務の分け方: 境界の crate（executor・ipc）は束縛の型を中だけで使う。束縛の型へ戻すのは、wintf では `WindowHandle::from_raw`、client では `parent_window.rs` の `win32_hwnd`、host では `window.rs` の `wake_self`、ipc では `send_cds` の中の 1 か所。executor は中で `HWND` を持ち続けるので作り直しは 0。
- 守る既存の形: 配送表（`dispatch_window_message`）と受け手の引数の形・`WindowRegistry`・`make_wndproc` の安全スキップ・ipc の札（u32 LE）の写し方・試験を兄弟のファイルに置く形。
- 新しい部品の理由: `crate::ecs::WindowMessage` は、executor の生の値を wintf の中の束縛の型へ写す所を窓の手続きの中の 1 つにするため（6.1）。`WarpDevice` は `static` の WARP の装置に、束縛の型そのものでなく自前の型として `Send`／`Sync` を付けるため（4.4）。`panic_report` は `human-panic` の代わり（7.3・7.4）。
- steering: 依存を足さない・メッセージボックスを出さない・失敗は `error!`＋`Err`・1 ファイル 1,000 行・試験は兄弟のファイル・決定論の試験・実機の根と一時の置き場はワークツリーの `target\` の下。

### Key Decisions（設計の段に残った議題）

| 議題 | 決め | 理由 |
|---|---|---|
| D-3 wintf の中の写し方 | wintf に `pub(crate) struct WindowMessage { hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM }` を `ecs/window_proc/mod.rs` に置き、`crate::ecs::WindowMessage` で再び出す。`WindowMessage::from_executor(&executor::util::WindowMessage) -> Self` が生の値を写す（`HWND` は `WindowHandle::from_raw` を通す）。配送表・`drag::handle_message_while_world_busy` はこの型を受ける。戻り値は `make_wndproc` が `Option<LRESULT>` → `Option<isize>`（`.map(\|r\| r.0)`）に写す | 欄の名前と型が今の executor の型と同じなので、試験 12 ファイル前後は `use` の 1 行を替えるだけで、構造体の字面はそのまま組める。写す所が窓の手続きの中の 1 か所になり（6.1）、`wndproc_bridge.rs` に作り直しが出ない |
| D-11 `zorder_chain_apply_os.rs:38` | `get_window_long_ptr(hwnd, GWLP_HWNDPARENT).map(\|v\| WindowHandle::from_raw(v as *mut c_void).hwnd)` に替える。`window_factory.rs` の `lib_window.hwnd()` も `WindowHandle::from_raw` を通す | wintf の本番で `HWND(…)` を組むのが `WindowHandle::from_raw` の 1 か所になる。許す所を足す案（E2）は見張る範囲を広げる |
| D-6 COM の受け手 | 3 つとも `Arc` と `Mutex`／`AtomicBool` の形（C1）。`RecordedUnderline` に `unsafe impl Send`、`Painter` に `unsafe impl Send`＋`Sync`。錠は `try_lock` で取り、毒と再入（`WouldBlock`）をどちらも「読み書きできない」として `error!`＋`Err` にする（5.3） | 受け手ごとに形を変える案（C3）や生のポインタの案（C2）より `unsafe` の量が少なく、ぶら下がりの危険が無い。`Draw` は同期で錠の競合は起きないので、`try_lock` の失敗は不具合のときだけ起き、固まらずに記録へ出る |
| D-6 0.62 のうちの確かめ | 兄弟の試験のファイルに、本番の 2 つの受け手が `Send + Sync + 'static` を満たすことのコンパイルの確かめを置く | 0.62 では COM の型が `Send` なので COM の部分は確かめられないが、`Rc`／`RefCell`／`Cell` が戻ることは今から捕まえられる。COM の部分は ② のコンパイル |
| D-9 数え方の記録 | 着地のタスクが、標準ライブラリだけの python の短いスクリプトとその結果（crate ごとの数・0 も明記）を `research.md` の節「着地の数え」に貼る。`tools/` に道具を足さず、常設の試験にしない | 6.4 は常設の見張りを置かない。数えは ① の着地と ② の着手の 2 回だけ使う。rustdoc の JSON は nightly への依存が増えるわりに、字面の数え方（ギャップ分析で 8・10 を拾えた）と結論が変わらない |
| 知らせのファイル | 名前 `areka-panic-<unix ミリ秒>-<pid>-<連番>.txt`（`%TEMP%`・`create_new` で上書きしない）。中身は UTF-8 の `鍵: 値` の行（版・時刻・pid・スレッド・場所・中身）を書いて `flush` してから、`std::backtrace::Backtrace::force_capture()` の積み上げを書く | 錠も他の crate も要らない。今の human-panic の TOML にある積み上げを保つ（「今と同じかそれ以上」）。先に要の行を書き切るので、積み上げの途中で失敗しても要の行は残る（7.7） |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Win32 の呼び出し | `windows` 0.62（据え置き） | 境界の crate の中だけで使う | 版は変えない（8.1） |
| COM の実装 | `windows-core` 0.62 の `#[implement]` | 受け手 3 つ | 中の状態を `Arc`／`Mutex`／`AtomicBool` へ |
| panic の知らせ | `std::panic::set_hook`／`take_hook`・`std::backtrace`・`std::fs`・`tracing` | 本体の受け手 | 依存を足さない。`human-panic` 2.0.8 を含む 22 のパッケージを外す |
| 試験 | 今の開発専用の依存（`temp-path-kit`・`log-capture-kit`） | 知らせの決定論の試験 | 試験の置き場はワークツリーの `target\` の下 |

## File Structure Plan

### Directory Structure（新しいファイル）
```
crates/areka/src/
├── panic_report.rs         # panic の受け手を据える install と、知らせの組み立てと書き出し
└── panic_report_tests.rs   # 兄弟の試験（中身の組み立て・ファイルの書き出し・error の記録）
```

### Modified Files

**ipc（要件 1）**
- `crates/areka-shiori-host-ipc/src/lib.rs` — 公開の口の取っ手を `*mut c_void`、`read_copydata` の引数を `isize` に。`send_flags` を `pub(crate)` へ。`HWND` を組むのは `send_cds` の中だけ。
- `crates/areka-shiori-host-ipc/src/frames.rs` — `send_copydata_detached` の取っ手を `*mut c_void` に。
- `crates/areka-shiori-host-ipc/src/send_timeout_tests.rs`・`frames_tests.rs` — 試験の取っ手を生の値で渡す。

**executor（要件 2）**
- `crates/wintf-winmsg-executor/src/util/window.rs` — `WindowMessage` の欄・`hwnd()`・`get_instance_handle()`・閉包の戻り値・`ex_style` を生の値と整数に。中では `HWND` を持ち続ける。
- `crates/wintf-winmsg-executor/src/lib.rs` — `MessageLoop::run` の閉包の引数を `&WindowMessage` に（`MSG` から中で写す）。

**wintf の写しと取っ手（要件 2.5・6.1）**
- `crates/wintf/src/ecs/window_proc/mod.rs` — wintf の `WindowMessage` と `from_executor` を置く。配送表はこの型を受ける。
- `crates/wintf/src/ecs/mod.rs` — `pub(crate) use window_proc::WindowMessage;` を 1 行足す。
- `crates/wintf/src/runtime/wndproc_bridge.rs` — 閉包の型を executor の生の形に。入りは `WindowMessage::from_executor`、戻りは `.map(|r| r.0)`。
- `crates/wintf/src/ecs/drag/reentry.rs` — 受ける型を `crate::ecs::WindowMessage` に。
- `crates/wintf/src/runtime/window_factory.rs` — `new_ex` に `ex_style.0` を渡し、`hwnd()` を `WindowHandle::from_raw` で受ける。
- `crates/wintf/src/ecs/window/window_handle.rs` — `pub(crate) fn from_raw(raw: *mut c_void) -> WindowHandle` を足す（wintf の本番で `HWND(…)` を組む唯一の所）。SAFETY の書き直しも同じファイル。
- `crates/wintf/src/ecs/window/zorder_chain_apply_os.rs` — 38 行の作り直しを `WindowHandle::from_raw` へ。
- wintf の試験（`use` の行の付け替えと、生の値の閉包への合わせ）: `ecs/window_proc/{drop_files, keyboard, lifecycle, mouse_click, mouse_dblclick_wheel, mouse_move_dispatch, window_pos, window_pos_transition}_tests.rs`・`ecs/drag/reentry_tests.rs`・`ecs/tooltip/system_tests.rs`・`ecs/window/zorder_pair_sink_tests.rs`・`runtime/wndproc_bridge_drag_test_support.rs`・`runtime/wndproc_bridge_drag_release_tests.rs`、本番のファイルの中の試験の mod（`window_proc/mod.rs`・`wndproc_bridge.rs`）。

**client と helper（要件 1.5・2.5・6.2）**
- `crates/areka-shiori-client/src/parent_window.rs` — 中の取っ手を生の値に。`pub(crate) fn win32_hwnd(raw: *mut c_void) -> HWND` を置く（client で `HWND(…)` を組む唯一の所）。`hello_rejection`・心拍の `PostMessageW` はこれを通す。
- `crates/areka-shiori-client/src/host_inbox.rs`・`lifecycle.rs` — 生の値の閉包へ合わせ、`Drop` の `PostMessageW` は `win32_hwnd` を通す。
- `crates/areka-shiori-host/src/window.rs` — 中の取っ手を生の値に。`wake_self(hwnd: *mut c_void)` の中だけで `HWND` を組む（host の唯一の所）。
- `crates/areka-shiori-host/src/relay_host.rs`・`uplink.rs` — 生の値をそのまま渡す。
- 試験: client の `host_inbox_tests.rs`・`parent_window_tests.rs`・`tests/error_paths.rs`・`tests/v4_inproc.rs`、host の `relay_host_tests.rs`・`uplink_tests.rs`・`window_load_ack_tests.rs`・`window_loopback_tests.rs`・`window_response_flavor_hung_cage_tests.rs`・`window_v4_tests.rs`。

**pilot の例（要件 2.5・8.3）**
- `crates/pilot/examples/pilot-clickthrough-alpha-toggle/main.rs`・`shiori-host-32/{helper_window, ipc, main, parent_window, parent_window_tests}.rs`・`wintf-winmsg-executor/main.rs` — 新しい executor の口で組めるように合わせる（動きは変えない）。

**`Send`／`Sync`（要件 4）**
- `crates/wintf/src/ecs/widget/text/typewriter/mod.rs` — `TypewriterLayoutCache` に明示の `Send`＋`Sync`。
- `crates/wintf/src/ecs/widget/bitmap_source/resource.rs` — `BitmapSourceGraphics` に明示の `Send`＋`Sync`。今ある `BitmapSourceResource` の SAFETY の書き直し。
- `crates/wintf/src/ecs/graphics/offscreen.rs` — `pub(crate) struct WarpDevice(pub(crate) ID2D1Device)` と明示の `Send`＋`Sync`。`static WARP` はこの型を持つ。
- `crates/wintf/src/ecs/graphics/visual/draw/emit_test_support.rs` — 試験の `static DEVICE` を `WarpDevice` に。
- 今ある 55 個の SAFETY の書き直し（22 ファイル）: `ecs/cursor/image.rs`・`ecs/dola/mod.rs`・`ecs/drag/context.rs`・`ecs/graphics/{clip, command_list, components, composite, core, id_target, wuc_resource}.rs`・`ecs/graphics/visual/{draw_content, draw_tree}.rs`・`ecs/layout/taffy.rs`・`ecs/widget/bitmap_source/{resource, wic_core}.rs`・`ecs/window/{components, window_handle, zorder_chain, zorder_pair, zorder_pair_establish, zorder_pair_maintain}.rs`・`ecs/window/window_pos/mod.rs`。

**COM の受け手（要件 5）**
- `crates/areka-emo-text/src/viewbox_draw_underline.rs` — `UnderlineRecorder` の欄を `Arc<Mutex<…>>`・`Arc<AtomicBool>` に。`RecordedUnderline` に明示の `Send`。
- `crates/areka-emo-text/src/viewbox_draw_glyphs.rs` — `ArtRenderer(Arc<Painter>)`。`Painter` の `RefCell` を `Mutex` に、明示の `Send`＋`Sync`。
- `crates/areka-emo-text/src/draw_line_store_tests.rs` — `GlyphRecorder` の `RefCell` を `Mutex` に（行を増やさない）。
- `crates/areka-emo-text/src/viewbox_draw_underline_tests.rs`（857 行）・`viewbox_draw_glyphs_tests.rs`（588 行）— `Send + Sync + 'static` のコンパイルの確かめと、錠を取れないときの失敗の試験。

**human-panic の撤去（要件 7）**
- `crates/areka/src/main.rs` — `mod panic_report;` の 1 行と、`human_panic::setup_panic!();` を `panic_report::install();` に置き換える 1 行。
- `crates/areka/Cargo.toml`（39 行）・`crates/wintf/Cargo.toml`（41 行）・workspace の `Cargo.toml`（16 行）— `human-panic` の行を消す。
- `Cargo.lock` — `human-panic` と、それだけが引いていた 21 のパッケージが抜ける（ほかの版は動かさない）。
- `THIRD-PARTY-NOTICES.md` — `cargo about generate about.hbs -o THIRD-PARTY-NOTICES.md` で作り直す（手で直さない）。
- `.kiro/steering/tech.md`（45 行）— `human-panic` の行を消す。
- wintf の例 7 本 `crates/wintf/examples/{clip_demo, graphics_reinit_test, postmessage_click_demo, tooltip_demo, typewriter_demo, visual_tree_demo}.rs`・`taffy_flex_demo/main.rs` — `human_panic::setup_panic!();` の行を消すだけ。

**記録と申し送り（要件 3・4.1・4.6・5.4・6.4）**
- `.kiro/specs/windows-rs-boundary-prep/research.md` — 節「着地の数え」（数えのスクリプトと結果）。
- `.kiro/specs/windows-rs-migration/brief.md` — 節「この spec に残るもの」へ、触らない crate の分の一覧を足す。

## System Flows

### 窓のメッセージの流れ（executor → wintf）

```mermaid
sequenceDiagram
    participant OS as Windows
    participant Exec as executor wndproc typed
    participant Bridge as wintf make wndproc
    participant Msg as wintf WindowMessage
    participant Handle as WindowHandle from raw
    participant Table as dispatch window message
    OS->>Exec: HWND msg WPARAM LPARAM
    Exec->>Bridge: raw WindowMessage
    Bridge->>Msg: from executor
    Msg->>Handle: raw hwnd
    Handle-->>Msg: HWND
    Bridge->>Table: wintf WindowMessage
    Table-->>Bridge: Option LRESULT
    Bridge-->>Exec: Option isize
    Exec-->>OS: LRESULT or DefWindowProc
```

- 安全スキップ（World の破棄中・借用中）と、借用中のドラッグの 5 種の扱いは今と同じ順で、写した後の wintf の型で行う。
- executor の `MessageLoop::run` の閉包には、`MSG` の `hwnd`・`message`・`wParam`・`lParam` を写した `&WindowMessage` を渡す。`time`・`pt` は渡さない（読む使い手が 0）。

### panic の知らせ

```mermaid
flowchart TD
    Panic[panic on any thread] --> Hook[panic report hook]
    Hook --> Build[build report from location payload thread]
    Build --> File[write header lines to temp file and flush]
    File --> Trace[append backtrace to the file]
    Trace --> Log[error record with location payload thread]
    Log --> Prev[call previous hook]
    Prev --> Unwind[unwind or exit as before]
    File -->|io error| Log
    Trace -->|io error| Log
```

- ファイルを先に書く。記録の層の中で panic が起きたときに、記録が固まっても残る知らせを先に確保するため（下の Error Handling）。
- 前の受け手（標準の受け手）はデバッグでもリリースでも呼ぶ。デバッグでは今と同じ標準の文が標準エラーへ出る（7.6）。リリースは `windows_subsystem = "windows"` で標準エラーがどこにも出ないので、利用者には何も見えない（7.5）。
- 受け手は終わり方を変えない（巻き戻し・終了コードは `panic = 'unwind'` のまま、7.8）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | ipc の公開の口に束縛の型を出さない | IpcBoundary | ipc の公開の関数 | — |
| 1.2 | 取っ手は `*mut c_void` | IpcBoundary | `send_copydata` ほか | — |
| 1.3 | `lparam` は整数・旗は公開の口から外す | IpcBoundary | `read_copydata(isize)`・`send_flags` は `pub(crate)` | — |
| 1.4 | 札のバイト列を保つ | IpcBoundary | `encode_hwnd_le`・`hwnd_from_u32` | — |
| 1.5 | 使い手の送り・受けが同じ結果 | IpcBoundary・ShioriHandleSites | client・host・kanade の試験 | — |
| 1.6 | `unsafe` の口に `# Safety` | IpcBoundary | `read_copydata` | — |
| 1.7 | 名前と引数の並びを保つ | IpcBoundary | 全公開の関数 | — |
| 2.1 | executor の公開の口に束縛の型を出さない | ExecutorBoundary | `WindowMessage`・`Window`・`MessageLoop::run` | 窓のメッセージの流れ |
| 2.2 | 取っ手は生のポインタ・値は整数で同じ値 | ExecutorBoundary | 同上 | 窓のメッセージの流れ |
| 2.3 | 同じ順と結果 | ExecutorBoundary・WintfMessageAdapter | 同上 | 窓のメッセージの流れ |
| 2.4 | 版を変えず公開しない | ExecutorBoundary | `Cargo.toml` を触らない | — |
| 2.5 | すべての使い手が組める | WintfMessageAdapter・ShioriHandleSites・PilotExamples | — | — |
| 3.1 | 一族の外の公開の口の一覧と数え方 | BoundaryCountRecord | research.md の節 | — |
| 3.2 | 見つかった口を同じ形に替える | BoundaryCountRecord | — | — |
| 3.3 | 触らない crate は申し送り | BoundaryCountRecord | windows-rs-migration の brief | — |
| 3.4 | 申し送りのほかは 0 件 | IpcBoundary・ExecutorBoundary・BoundaryCountRecord | — | — |
| 4.1 | COM を持つ自前の型の全数と数え方 | SendSyncLedger・BoundaryCountRecord | research.md の節 | — |
| 4.2 | 一覧の型に型ごとの明示の impl | SendSyncLedger・ComReceivers | `unsafe impl` 5 型 | — |
| 4.3 | SAFETY にスレッドと理由 | SendSyncLedger | SAFETY の形 | — |
| 4.4 | 束縛の型と汎用の包みに付けない | SendSyncLedger | `WarpDevice` は専用の型 | — |
| 4.5 | 今ある impl の SAFETY も同じ中身 | SendSyncLedger | wintf の 55 個 | — |
| 4.6 | 触らない crate の分は申し送り | BoundaryCountRecord | windows-rs-migration の brief | — |
| 4.7 | 触るスレッドを変えない | SendSyncLedger・ComReceivers | — | — |
| 5.1 | 受け手 3 つが `'static + Send + Sync` | ComReceivers | `UnderlineRecorder`・`ArtRenderer`・`GlyphRecorder` | — |
| 5.2 | 下線・字の位置・画素が同じ | ComReceivers | — | — |
| 5.3 | 状態を読み書きできなければ error と Err | ComReceivers | `try_lock` の失敗 | — |
| 5.4 | ほかに受け手が無いことを数えて記録 | BoundaryCountRecord | research.md の節 | — |
| 6.1 | wintf の作り直しは決めた所だけ | WintfMessageAdapter・WindowHandleFromRaw | `WindowHandle::from_raw` | 窓のメッセージの流れ |
| 6.2 | 一族の外は crate ごとに 1 か所 | IpcBoundary・ShioriHandleSites | `send_cds`・`win32_hwnd`・`wake_self` | — |
| 6.3 | `.cast()` でつなぐ所は 0 | BoundaryCountRecord | — | — |
| 6.4 | 着地の再現できる数え・試験のコードは数えない | BoundaryCountRecord | research.md の節 | — |
| 7.1 | 本体と wintf が human-panic を持たない | HumanPanicRemoval | Cargo の 3 ファイル | — |
| 7.2 | `Cargo.lock`・NOTICES・tech.md | HumanPanicRemoval | — | — |
| 7.3 | 場所・中身・スレッドを error の記録へ | PanicReport | `record_panic` | panic の知らせ |
| 7.4 | `%TEMP%` に 1 つずつ・捕まえた panic も | PanicReport | `write_report` | panic の知らせ |
| 7.5 | 窓を出さない | PanicReport | — | panic の知らせ |
| 7.6 | デバッグで標準の文 | PanicReport | 前の受け手を呼ぶ | panic の知らせ |
| 7.7 | 書く途中の失敗で二重の panic を起こさない | PanicReport | — | panic の知らせ |
| 7.8 | 終わり方を変えない | PanicReport | — | panic の知らせ |
| 7.9 | wintf の例は行を消すだけ | HumanPanicRemoval | — | — |
| 7.10 | 決定論の試験で確かめられる形 | PanicReport | 純粋な組み立てと置き場を引数で受ける書き手 | — |
| 8.1 | `windows` 0.62 のまま | 全体 | — | — |
| 8.2 | 依存を足さない | 全体・HumanPanicRemoval | — | — |
| 8.3 | 全体の試験が緑 | 全体 | — | — |
| 8.4 | 利用者に見える動きを変えない | 全体 | — | — |
| 8.5 | 触らない範囲・`main.rs` は 2 行 | PanicReport・Boundary Commitments | — | — |
| 8.6 | 1,000 行・2 ファイルは増やさない | 全体（File Structure Plan） | — | — |
| 8.7 | フォークと `[patch]` を使わない | 全体 | — | — |
| 8.8 | ログ無しの失敗の道を作らない | ComReceivers・PanicReport・ShioriHandleSites | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| IpcBoundary | ipc | 公開の口を生の値にし、`HWND` を組むのを `send_cds` の 1 か所に | 1.1–1.7, 3.4, 6.2 | `windows` 0.62 (P0) | Service |
| ExecutorBoundary | executor | 公開の口を生の値と整数にする | 2.1–2.4, 3.4 | `windows` 0.62 (P0) | Service |
| WintfMessageAdapter | wintf の窓の手続き | executor の生の値を wintf の型へ 1 か所で写す | 2.3, 2.5, 6.1 | ExecutorBoundary (P0), WindowHandleFromRaw (P0) | Service |
| WindowHandleFromRaw | wintf の取っ手の型 | wintf の本番で `HWND` を組む唯一の関数 | 6.1 | — | Service |
| ShioriHandleSites | client・helper | 生の値で回し、`HWND` を組むのを crate ごとに 1 か所に | 1.5, 2.5, 6.2, 8.8 | IpcBoundary (P0), ExecutorBoundary (P0) | Service |
| PilotExamples | pilot の例 | 新しい executor の口で組めるように合わせる | 2.5, 8.3 | ExecutorBoundary (P1) | — |
| SendSyncLedger | wintf・emo-text | 型ごとの明示の `Send`／`Sync` と SAFETY の形 | 4.1–4.5, 4.7 | wintf のスケジュールの約束 (P0) | State |
| ComReceivers | emo-text | 受け手 3 つを `'static + Send + Sync` に | 4.2, 5.1–5.3, 8.8 | SendSyncLedger (P0) | State |
| PanicReport | 本体 | panic の場所・中身・スレッドを記録とファイルへ | 7.3–7.8, 7.10, 8.5, 8.8 | `tracing` (P0), `std` (P0) | Service |
| HumanPanicRemoval | Cargo・文書 | `human-panic` と下の依存を外す | 7.1, 7.2, 7.9, 8.2 | PanicReport (P0) | — |
| BoundaryCountRecord | spec の記録 | 着地の数えの手順と結果・② への申し送り | 3.1–3.4, 4.1, 4.6, 5.4, 6.3, 6.4 | 全部の書き換えの後 (P0) | Batch |

### ipc

#### IpcBoundary

| Field | Detail |
|-------|--------|
| Intent | SHIORI の helper との受け渡しの口が束縛の型を出さない |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 3.4, 6.2 |

**Responsibilities & Constraints**
- 公開の関数の名前と引数の並びを今と同じに保つ。変わるのは取っ手と `lparam` の型だけ。
- 札（u32 LE・`u64` を経る mask）の写し方を保つ。
- `HWND` を組むのは非公開の `send_cds` の中の 1 か所（`HWND(target)`）。`self_hwnd` は `WPARAM(self_hwnd as usize)` で渡す（取っ手の作り直しではない）。
- executor に依存しない。

**Contracts**: Service [x]

##### Service Interface
```rust
pub fn encode_hwnd_le(hwnd: *mut c_void) -> [u8; 4];
pub fn decode_hwnd_le(bytes: [u8; 4]) -> u32; // 変えない
pub fn hwnd_from_u32(value: u32) -> *mut c_void;
/// # Safety
/// `lparam` は 0 か、WM_COPYDATA の配送中に OS が渡した `*const COPYDATASTRUCT` の番地であること（今の約束のまま）。
pub unsafe fn read_copydata(lparam: isize) -> Option<(usize, usize, Vec<u8>)>;
pub(crate) const fn send_flags(flavor: SendFlavor) -> SEND_MESSAGE_TIMEOUT_FLAGS; // 公開の口から外す
pub fn send_copydata(target: *mut c_void, self_hwnd: *mut c_void, tag: MsgTag, payload: &[u8], timeout: Duration) -> Result<(), IpcError>;
pub fn send_copydata_response(target: *mut c_void, self_hwnd: *mut c_void, tag: MsgTag, payload: &[u8], timeout: Duration) -> Result<(), IpcError>;
pub fn send_request(target: *mut c_void, self_hwnd: *mut c_void, tag: MsgTag, payload: &[u8], timeout: Duration, slot: &ResponseSlot) -> Result<Vec<u8>, IpcError>;
// frames
pub fn send_copydata_detached(target: *mut c_void, self_hwnd: *mut c_void, tag: MsgTag, payload: Vec<u8>, timeout: Duration) -> Result<(), IpcError>;
```
- Preconditions: 今と同じ（`target` はハンドシェイクで確かめた窓）。生のポインタを受けても `SendMessageTimeoutW` は無効な窓で失敗を返すだけなので、送りの関数は `unsafe` にしない。
- Postconditions: 戻り値・期限切れ・相手の窓が無いときの `IpcError` は今と同じ。
- Invariants: `encode_hwnd_le(hwnd_from_u32(v)) == v.to_le_bytes()`。

**Implementation Notes**
- Integration: kanade の `idle_pump_test.rs` は `hwnd_from_u32` の戻りをそのまま `send_copydata`／`send_copydata_response` へ渡すだけなので、手を入れずに組める。
- Validation: ipc の試験（`send_timeout_tests.rs`・`frames_tests.rs`・`lib.rs` の中の札と旗の試験）を緑のまま。札の往復の試験は今のものを使う。
- Risks: `*mut c_void` は取り違えても通る。名前（`target`・`self_hwnd`）と `# Safety` で補い、型は増やさない（要件の討議で確定）。

### executor

#### ExecutorBoundary

| Field | Detail |
|-------|--------|
| Intent | メッセージループと窓の口が束縛の型を出さない |
| Requirements | 2.1, 2.2, 2.3, 2.4, 3.4 |

**Responsibilities & Constraints**
- `Window` は中で `HWND` を持ち続け、外へ出すときだけ `.0` を渡す。生の値から `HWND` を作り直す本番のコードは executor に無い。
- `wndproc_typed` は束縛の型の引数を `WindowMessage` へ写し、閉包の戻り `Option<isize>` を `LRESULT` に戻す。`WM_CLOSE`・`WM_NCDESTROY` の扱いは今のまま。
- `MessageLoop::run` は `MSG`（中）を `WindowMessage` へ写して閉包へ渡す。モーダルの間の `MsgFilterHook` の道も同じ。
- 版の番号と `publish` は触らない。

**Contracts**: Service [x]

##### Service Interface
```rust
pub fn get_instance_handle() -> *mut c_void;

#[derive(Debug, Clone)]
pub struct WindowMessage {
    pub hwnd: *mut c_void,
    pub msg: u32,
    pub wparam: usize,
    pub lparam: isize,
}

impl<S> Window<S> {
    pub fn new<F>(window_type: WindowType, state: S, wndproc: F) -> Result<Self, WindowCreationError>
    where F: Fn(Pin<&S>, WindowMessage) -> Option<isize> + 'static;
    pub fn new_ex<F>(window_type: WindowType, ex_style: u32, state: S, wndproc: F) -> Result<Self, WindowCreationError>
    where F: Fn(Pin<&S>, WindowMessage) -> Option<isize> + 'static;
    pub fn new_checked<F>(window_type: WindowType, state: S, wndproc: F) -> Result<Self, WindowCreationError>
    where F: FnMut(Pin<&S>, WindowMessage) -> Option<isize> + 'static;
    pub fn new_checked_ex<F>(window_type: WindowType, ex_style: u32, state: S, wndproc: F) -> Result<Self, WindowCreationError>
    where F: FnMut(Pin<&S>, WindowMessage) -> Option<isize> + 'static;
    pub fn hwnd(&self) -> *mut c_void;
    pub fn state(&self) -> Pin<&S>; // 変えない
}

impl MessageLoop {
    pub fn run(filter: impl Fn(&MessageLoop, &WindowMessage) -> FilterResult);
}
```
- Postconditions: 閉包へ渡る値は、今の `HWND.0`・`WPARAM.0`・`LPARAM.0`・`LRESULT.0`・`WINDOW_EX_STYLE.0` と同じ値。
- Invariants: メッセージの順・再入の扱い・`quit` の扱い・panic の運びは今のまま。

**Implementation Notes**
- Integration: `wintf/src/lib.rs` の `pub use wintf_winmsg_executor as executor;` は変えない（wintf の公開の口は executor を通して変わるが、公開は v0.2.0 のリリースで行う）。
- Validation: executor の中の試験（窓の作り・壊しのメッセージの順・再入）と例 `basic.rs`・`threads.rs` の組み立て。
- Risks: wintf の窓の手続きの全部の道に触る。試験の網（wintf の窓の手続きの試験 12 ファイル前後）で押さえる。

### wintf の窓の手続きと取っ手

#### WintfMessageAdapter

| Field | Detail |
|-------|--------|
| Intent | executor の生の値を、wintf の中で使う束縛の型の `WindowMessage` へ 1 か所で写す |
| Requirements | 2.3, 2.5, 6.1 |

**Responsibilities & Constraints**
- `crate::ecs::WindowMessage` は wintf の中だけの型（`pub(crate)`）。欄の名前と型を、今の executor の `WindowMessage` と同じにする。
- 写すのは `WindowMessage::from_executor` だけ。`HWND` は `WindowHandle::from_raw` を通す。`WPARAM`・`LPARAM` は値の包みで取っ手の作り直しではない。
- `make_wndproc`（`runtime/wndproc_bridge.rs`）は入りで写し、戻りで `LRESULT` を `isize` に戻す。安全スキップと `warn!` の記録は今と同じ。

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/wintf/src/ecs/window_proc/mod.rs
#[derive(Debug, Clone)]
pub(crate) struct WindowMessage {
    pub hwnd: HWND,
    pub msg: u32,
    pub wparam: WPARAM,
    pub lparam: LPARAM,
}
impl WindowMessage {
    pub(crate) fn from_executor(raw: &crate::executor::util::WindowMessage) -> Self;
}
pub(crate) fn dispatch_window_message(world: &Rc<RefCell<EcsWorld>>, entity: Entity, msg: &WindowMessage) -> Option<LRESULT>; // 型の出どころだけが変わる

// crates/wintf/src/runtime/wndproc_bridge.rs
pub(crate) fn make_wndproc() -> impl Fn(Pin<&WndState>, crate::executor::util::WindowMessage) -> Option<isize>;
```

**Implementation Notes**
- Integration: 試験は `use crate::executor::util::WindowMessage;` を `use crate::ecs::WindowMessage;`（`window_proc` の中の試験は `super::WindowMessage`）に替える。構造体の字面は替えない。実の窓を作る試験の足場（`wndproc_bridge_drag_test_support.rs`）は executor の生の閉包へ合わせ、試験の中で `HWND(…)` を組んでよい（試験のコードは数えない）。
- Validation: 窓の手続きの試験・ドラッグの再入の試験・`window_factory.rs` の実の窓の試験が緑のまま。
- Risks: wintf の中に `WindowMessage` という名の型が 2 つ見える。executor の型を名指すのは `wndproc_bridge.rs`・`from_executor`・試験の足場だけにし、そこでは `crate::executor::util::WindowMessage` と全部の道で書く。

#### WindowHandleFromRaw

| Field | Detail |
|-------|--------|
| Intent | wintf の本番で生の値から取っ手を作り直す唯一の関数 |
| Requirements | 6.1 |

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/wintf/src/ecs/window/window_handle.rs
impl WindowHandle {
    pub(crate) fn from_raw(raw: *mut c_void) -> WindowHandle;
}
```
- 使う所: `WindowMessage::from_executor`・`runtime/window_factory.rs`（作った窓の取っ手）・`ecs/window/zorder_chain_apply_os.rs`（`GWLP_HWNDPARENT` の値）。
- 値を作るだけで、ECS の Component として入れない（`on_add` の仕組みは動かない）。公開の口は増やさない（`pub(crate)`）。

### client と helper

#### ShioriHandleSites

| Field | Detail |
|-------|--------|
| Intent | client と helper が中で生の値の取っ手を回し、Win32 を呼ぶ所でだけ `HWND` を組む |
| Requirements | 1.5, 2.5, 6.2, 8.8 |

**Responsibilities & Constraints**
- client: `parent_window.rs` に `pub(crate) fn win32_hwnd(raw: *mut c_void) -> HWND` を置き、`hello_rejection` の `GetWindowThreadProcessId`・心拍の `PostMessageW`・`host_inbox.rs` の `Drop` の `PostMessageW` はこれを通す。`parent_window.rs:192` の `HWND(msg.wparam.0 as …)` は `msg.wparam as *mut c_void` になり、作り直しが消える。
- helper: `window.rs` の `wake_self(hwnd: *mut c_void)` の中だけで `HWND` を組む。`handle_message`・`send_response`・`load`・`finish_deferred_unload` は生の値を回す。
- 生のポインタは `Send` でないので、スレッドをまたぐ所は今のまま u32 の札で運ぶ（コンパイルが見張る）。
- 失敗の記録（`warn!`・`error!`）と戻り値は今と同じ。

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka-shiori-client/src/parent_window.rs
pub(crate) fn win32_hwnd(raw: *mut c_void) -> HWND;
// crates/areka-shiori-host/src/window.rs
pub(crate) fn wake_self(hwnd: *mut c_void) -> bool;
```

**Implementation Notes**
- Validation: client・host の e2e と試験（`host_inbox_tests`・`parent_window_tests`・`tests/error_paths.rs`・`tests/v4_inproc.rs`・host の窓の試験群）と、i686・aarch64 の helper の組み立て。
- Risks: 公開の口（`pub` の型と関数）に束縛の型が新しく出ないことを、着地の数えで確かめる。

### `Send`／`Sync`

#### SendSyncLedger

| Field | Detail |
|-------|--------|
| Intent | ② で自動の `Send` が消える自前の型に、作る・使う・捨てるスレッドを書いた明示の impl を付ける |
| Requirements | 4.1, 4.2, 4.3, 4.4, 4.5, 4.7 |

**新しく付ける impl（数えの一覧）**

| 型 | 所 | 付ける impl | 持つ COM | 作る・使う・捨てるスレッド |
|---|---|---|---|---|
| `TypewriterLayoutCache` | `wintf/src/ecs/widget/text/typewriter/mod.rs` | `Send`・`Sync` | `IDWriteTextLayout` | UI スレッド（13 本のスケジュールの係と World の持ち主） |
| `BitmapSourceGraphics` | `wintf/src/ecs/widget/bitmap_source/resource.rs` | `Send`・`Sync` | `ID2D1Bitmap1` | UI スレッド（同上） |
| `WarpDevice` | `wintf/src/ecs/graphics/offscreen.rs` | `Send`・`Sync` | `ID2D1Device`（MULTI_THREADED の工場） | 作る: 最初に呼んだスレッド・使う: 呼ぶどのスレッドも（複製を返す）・捨てる: 捨てない（`static`） |
| `RecordedUnderline` | `areka-emo-text/src/viewbox_draw_underline.rs` | `Send` | `ID2D1Brush` | 描くスレッド（`Draw` の中で作り、呼び手が同じスレッドで受けて塗り、捨てる） |
| `Painter` | `areka-emo-text/src/viewbox_draw_glyphs.rs` | `Send`・`Sync` | D2D のコンテキスト・DirectWrite の工場ほか | 描くスレッド（`draw_layout` の 1 回の中で作り・`Draw` から呼ばれ・捨てる） |

- 受け手そのもの（`UnderlineRecorder`・`ArtRenderer`・`GlyphRecorder`）には impl を付けない。欄が `Arc<Mutex<…>>` などになり、中の型が上の impl を持てば自動で `Send + Sync` になる。
- 明示の impl を持つ入れ物の中だけに居る自前の型（`DrawCommand`・`ClipGeometry` ほか、ギャップ分析 3.3）は、入れ物の impl が覆うので単独の impl を付けない。
- 束縛の型そのものと、任意の型を包む汎用の型には付けない。`WarpDevice` は WARP の装置だけを持つ専用の型で、試験の足場の `static DEVICE` も同じ型を使う。

**SAFETY の形（新しい 5 型と、今ある wintf の 55 個のすべて）**

```rust
// SAFETY: <型> は <自動で Send にならない欄> を持つ。
// 作る: <スレッドと、その根拠になる仕組み>。使う: <…>。捨てる: <…>。
// 健全な理由: <そのスレッドの約束で、欄が作ったスレッドの外で同時に触られない／触られても安全な理由（例: MULTI_THREADED の工場が中で直列化する）>。
unsafe impl Send for T {}
// SAFETY: 共有の参照 `&T` を持つのは <スレッド> だけ（<根拠>）。<なぜ同時の読みが安全か>。
unsafe impl Sync for T {}
```

- `Send` の impl の直前に 3 項目（作る・使う・捨てる）と理由を書く。`Sync` の impl の直前には 1 行の `// SAFETY:` で、共有の参照を誰が持つかと理由を書く。
- スレッドの根拠は 2 つに分けて、コードに在る仕組みを名指す。① スケジュールが UI スレッドに固定されている（`single_threaded_schedules` が 13 本を固定する）。② その型を触るシステムが作業スレッドへ仕事を出さない（`par_iter`／`ComputeTaskPool` を使わない）。例外は名指しで書く（`propagate_parent_transforms` の `par_iter_mut` は COM を持たない `Arrangement` だけを触る・`BitmapSourceResource` は `WintfTaskPool` の作業スレッドで作られ mpsc で UI スレッドへ移る＝作るスレッドと使うスレッドが違う）。ほかの仕組み（`WintfTaskPool::spawn` の閉包が捕まえるのは `WicCore` だけ・`WindowRegistry` は NonSend）も同じく名指す。API の同期の性質（MULTI_THREADED の工場・`DWRITE_FACTORY_TYPE_SHARED`）は「健全な理由」に残してよい。
- `// SAFETY 条件:` の 24 個は `// SAFETY:` の形へ、SAFETY の無い `drag/context.rs` の 2 個は新しく書く。古くなった中身（例: `dola/mod.rs` の「スケジュールは既定でマルチスレッド」）は今のコードに合わせる。
- `zorder_pair.rs`（931 行）は書き直しで 1,000 行を超えない形にする（`Sync` の 1 行が増えるだけなら余裕は 69 行）。

**Contracts**: State [x]
- State model: スレッドの約束は変えない（4.7）。impl を付けるだけで、Component と Resource を触るスレッドは今のまま。

**Implementation Notes**
- Validation: 0.62 では明示の impl があっても無くても組めるので、確かめは ② のコンパイル。この spec では全体の試験が緑であることと、着地の数え（明示の impl の数・SAFETY の形）で示す。
- Risks: スレッドの事実を取り違えた SAFETY は型で捕まらない。各 impl の書き直しで、根拠の仕組みをコードで確かめてから書く（書き直しのタスクの完了の条件にする）。

### COM の受け手

#### ComReceivers

| Field | Detail |
|-------|--------|
| Intent | DirectWrite へ渡す受け手 3 つを `'static + Send + Sync` を満たす形にする |
| Requirements | 4.2, 5.1, 5.2, 5.3, 8.8 |

**Responsibilities & Constraints**
- `UnderlineRecorder`: `recorded: Arc<Mutex<Vec<RecordedUnderline>>>`・`failure: Arc<Mutex<Option<HRESULT>>>`・`bitmap_faces: Arc<AtomicBool>`・`scale: f32`。
- `ArtRenderer(Arc<Painter>)`: `Painter` の `art: Mutex<Option<ID2D1Bitmap1>>`・`failure: Mutex<Option<windows_core::Error>>`。
- `GlyphRecorder`（試験）: `runs: Mutex<Vec<(Vec<u16>, Vec<f32>)>>`。`draw_line_store_tests.rs` の行を増やさない（`use` の行の置き換えと、`borrow_mut()`／`borrow()` の置き換えだけで済ませる）。
- 錠は文 1 つの間だけ持つ（錠を持ったまま別の錠を取る道を作らない）。
- 受け手は `Draw` の 1 回の間だけ生き、`Draw` は呼んだスレッドの上で同期に受け手を呼ぶ（今のコメントの前提を SAFETY のスレッドの約束として書く）。

**Contracts**: State [x]

##### State Management
- 錠の取り方: `try_lock()`。`Err(TryLockError::Poisoned)` と `Err(TryLockError::WouldBlock)` はどちらも「読み書きできない」とする。
- 受け手の中（COM の呼び出し）で取れない: `tracing::error!` を残し、その呼び出しを `Err(E_FAIL)` で返す。DirectWrite は `DrawUnderline` などの失敗を `Draw` の戻りへ伝えないことがあるので、呼び手は `Draw` の後に状態を読み、そこでも取れなければ `error!`＋`Err`（`TextLayerError`／`windows_core::Error`）で描画の失敗を返す。黙って捨てる道は無い（8.8）。
- 中身を毒から取り戻す（`PoisonError::into_inner`）ことはしない（中身が半端な描画を通さないため）。

**Implementation Notes**
- Validation: 兄弟の試験に、本番の 2 つの受け手の `Send + Sync + 'static` のコンパイルの確かめを置く（`fn assert_bounds<T: Send + Sync + 'static>() {}` を試験の中で呼ぶ）。今の下線・字の試験（下線の幾何・字の位置・描いた画素の照合）を緑のまま（5.2）。錠を取れないときの失敗は、今ある失敗の檻（`FAIL_RECORDING`・`FAIL_RUN` と同じ形）か、毒にした錠で `Err` と `error!` が出ることを確かめる。
- Risks: `Painter` の `Send`／`Sync` の根拠は「`Draw` の 1 回の間、作ったスレッドでだけ呼ばれる」で、型では保証できない。SAFETY に書き、② のコンパイルで要件が満たされることを確かめる。

### 本体

#### PanicReport

| Field | Detail |
|-------|--------|
| Intent | どのスレッドの panic でも、場所・中身・スレッドの名前を error の記録と `%TEMP%` のファイルに残す |
| Requirements | 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.10, 8.5, 8.8 |

**Responsibilities & Constraints**
- `install()` は `std::panic::take_hook()` で前の受け手を取り、`set_hook` で受け手を据える。据えるのは `main.rs` の今の `setup_panic!()` の位置（`log_history::init()` の前）。受け手は panic の時点の全体の tracing の受け口を使うので、順は問題にならない。
- 受け手の中では `unwrap`・`expect`・添字の範囲外の読みを使わない。書けない・作れないは記録して先へ進む。
- 捕まえられる panic（`catch_unwind` の中）でも受け手は呼ばれるので、ファイルは書かれる（要件の討議で確定）。
- メッセージボックス・窓を出さない。終わり方（巻き戻し・終了コード）を変えない。

**Contracts**: Service [x]

##### Service Interface
```rust
// crates/areka/src/panic_report.rs
pub(crate) fn install();

pub(crate) struct PanicReport {
    pub version: &'static str,      // env!("CARGO_PKG_VERSION")
    pub time_unix_ms: u128,
    pub pid: u32,
    pub thread: String,             // 名前か "<unnamed>"、続けて ThreadId
    pub location: Option<String>,   // "file:line:column"・無ければ None
    pub message: String,            // &str・String の中身か "<non-string payload>"
}

pub(crate) fn report_from_hook(info: &std::panic::PanicHookInfo<'_>) -> PanicReport;
pub(crate) fn message_from_payload(payload: &(dyn std::any::Any + Send)) -> String;
pub(crate) fn format_header(report: &PanicReport) -> String;
/// `dir` の下に `areka-panic-<unix ミリ秒>-<pid>-<連番>.txt` を `create_new` で作り、要の行を書いて flush してから積み上げを足す。
pub(crate) fn write_report(dir: &std::path::Path, report: &PanicReport, backtrace: &dyn std::fmt::Display) -> std::io::Result<std::path::PathBuf>;
/// ファイルを書き、error の記録を残す（受け手の本体・試験からも呼ぶ）。
pub(crate) fn record_panic(dir: &std::path::Path, report: &PanicReport, backtrace: &dyn std::fmt::Display);
```
- Preconditions: なし（どのスレッドからも呼べる）。
- Postconditions: ファイルを書けたときは道を、書けなかったときは理由を、error の記録に残す。
- Invariants: 連番は `static AtomicU32` で、同じミリ秒の panic でも名前が重ならない。

**Implementation Notes**
- Integration: `main.rs` は `mod panic_report;` と `panic_report::install();` の 2 行。試験は `panic_report.rs` の中の `#[cfg(test)] #[path = "panic_report_tests.rs"] mod tests;` で兄弟のファイルに置く（`main.rs` に mod の行を増やさない）。
- Validation: 下の Testing Strategy。
- Risks: 記録の層の中で起きた panic の受け手から `error!` を出すと、層の錠に再び入って固まるか二重の panic になりうる（`tracing` の全体の受け口の速い道には再入の見張りが無い）。ファイルを先に書いて残る知らせを確保する。`log_history` の中は触らない約束なので、残る危険として記録する（Error Handling）。

#### HumanPanicRemoval

| Field | Detail |
|-------|--------|
| Intent | 出荷する exe から `human-panic` → `sysinfo` → `windows` 0.62 の道を消す |
| Requirements | 7.1, 7.2, 7.9, 8.2 |

**Implementation Notes**
- Cargo の 3 ファイルから行を消したら、`cargo` の通常の組み立てで `Cargo.lock` を作り直す。差分が 22 のパッケージの削除だけで、ほかの版が動いていないことを確かめる（`cargo update` は使わない）。
- `THIRD-PARTY-NOTICES.md` は `cargo about generate about.hbs -o THIRD-PARTY-NOTICES.md` で作り直す。
- wintf の例 7 本は `human_panic::setup_panic!();` の行を消すだけ。代わりの受け手は置かない。例が組めること（全体の試験の例の組み立て）で確かめる。

### 記録

#### BoundaryCountRecord

| Field | Detail |
|-------|--------|
| Intent | 着地のときに、要件 3・4・5・6 の数えを再現できる手順と結果で残し、触らない crate の分を ② へ申し送る |
| Requirements | 3.1, 3.2, 3.3, 3.4, 4.1, 4.6, 5.4, 6.3, 6.4 |

**Contracts**: Batch [x]

##### Batch / Job Contract
- Trigger: 実装の最後のタスク（全部の書き換えの後）。② の着手のときにもう一度回せる。
- Input / validation: ワークツリーの根の `crates/` の下の `.rs`・`Cargo.toml`。
- Output / destination: `research.md` の節「着地の数え」に、(a) スクリプトの全文（標準ライブラリだけの python・端末へ出すのは ASCII だけ）、(b) 数えごとの結果の表（一族の外の crate ごとの公開の口の束縛の型の数・0 も明記／COM を持つ自前の型の一覧と明示の impl の有る無し／`#[implement]` の数／`HWND(…)` の作り直しの所／取っ手の `.cast()` の数）、(c) 申し送りの一覧。`.kiro/specs/windows-rs-migration/brief.md` の「この spec に残るもの」へ (c) を写す。
- 数えの範囲: 試験のファイル（`*_tests.rs`・`*_test_support.rs`・`tests/`・`tests.rs`）・本番のファイルの中の `#[cfg(test)]` の mod・`areka-shiori-testdll` を数えない（要件の討議で確定）。`examples/` と `crates/pilot/`（出荷しない例と先進坑の記録）も数えない（**前提**・OPEN QUESTION 5）。
- 数えの中身: ギャップ分析 §2 の表の 5 つの数え方を 1 本のスクリプトにまとめる。期待する結果は、公開の口の束縛の型＝一族の外で 0（`areka-session` は `windows::core` の型だけ＝数えない）、wintf の本番の `HWND(…)`＝`window_handle.rs` の 1、一族の外＝ipc 1・client 1・host 1・`areka-session` 1（申し送り）、`.cast()`＝0、`#[implement]`＝本線で 3。
- Idempotency & recovery: 読むだけ。期待と違えば、見つかった所を要件 3.2・6.1・6.2 の形に直してから数え直す（触らない crate の分は申し送り）。

## Data Models

### 知らせのファイル（`%TEMP%\areka-panic-<unix ミリ秒>-<pid>-<連番>.txt`）

```
areka panic report
version: 0.1.0
time_unix_ms: 1796544000123
pid: 12345
thread: areka-ui (ThreadId(1))
location: crates/areka-session/src/example.rs:42:9
message: index out of bounds: the len is 3 but the index is 7

backtrace:
   0: std::backtrace_rs::backtrace::win64::trace
   ...
```
- 文字は UTF-8・改行は `\n`。`message` の中の改行はそのまま書く（最後の鍵なので行の区切りと混ざっても読める）。
- `location` が無いときは `location: <unknown>`。スレッドに名前が無いときは `<unnamed>`。
- 要の行（`backtrace:` の前まで）を書いて `flush` してから積み上げを書く。
- error の記録（`tracing::error!`）の欄: `event = "panic"`・`thread`・`location`・`message`・`report`（書いたファイルの道。書けなければ `report_error` に理由）。

### wintf の `WindowMessage` と executor の `WindowMessage`

| 欄 | executor（公開） | wintf（`pub(crate)`） | 写し方 |
|---|---|---|---|
| `hwnd` | `*mut c_void` | `HWND` | `WindowHandle::from_raw(raw).hwnd` |
| `msg` | `u32` | `u32` | そのまま |
| `wparam` | `usize` | `WPARAM` | `WPARAM(raw)` |
| `lparam` | `isize` | `LPARAM` | `LPARAM(raw)` |
| 戻り | `Option<isize>` | `Option<LRESULT>` | `.map(\|r\| r.0)` |

## Error Handling

### Error Strategy
- 書き換えは動きを変えないので、今ある失敗の道（`IpcError`・`warn!`／`error!`・`TextLayerError`）はそのまま通す。
- 新しくできる失敗の道は 2 つで、どちらも `error!` を残す。
  - COM の受け手の錠を取れない: 受け手の中で `error!`＋`Err(E_FAIL)`、呼び手で `error!`＋`Err`（描画の失敗＝そのフレームを見送る今の扱いへ乗る）。
  - 知らせのファイルを書けない（置き場が無い・名前が重なる・書く途中の失敗）: `error!` に理由を残し、書けた分のファイルを残したまま、記録と前の受け手へ進む。
- panic の受け手の中で二重の panic を起こさない（`unwrap`・`expect` を使わない・`write!` は `String` へ書く）。

### 残る危険（panic の受け手）
- 記録の層（`log_history`）の中で panic が起きたとき、受け手の `error!` が層の錠へ再び入る。`std::sync::Mutex` の再入は固まるか panic になり、受け手の中の panic はプロセスを即座に止める。ファイルを先に書くので、残る知らせはどちらの場合も残る。`log_history` はウェーブの約束で触らないので、この spec では手当てしない（OPEN QUESTION 6）。

### Monitoring
- panic は `get_log` の error 種別と標準出力に `event = "panic"` で出る。残るファイルは `%TEMP%` の `areka-panic-*.txt`。

## Testing Strategy

### Unit Tests
- `panic_report_tests.rs`: `message_from_payload` が `&str`・`String`・ほかの payload をそれぞれ写す。`format_header` が版・pid・スレッド・場所・中身の行を決まった順で書き、場所や名前が無いときに `<unknown>`／`<unnamed>` を書く（7.3・7.10）。
- `panic_report_tests.rs`: `write_report` がワークツリーの `target\` の下の一時の置き場（`temp-path-kit`）に 1 つのファイルを作り、続けて呼ぶと別の名前のファイルができる（7.4）。置き場が無いときは `Err` を返し、何も壊さない（7.7）。
- `panic_report_tests.rs`: `record_panic` が `log_capture_kit::capture` の写しに `event = "panic"` の error の記録を、場所・中身・スレッドの名前つきで残し、書けないときは理由つきの記録を残して panic しない（7.3・7.7）。
- ipc: 札の往復（`encode_hwnd_le(hwnd_from_u32(v))`）と旗の試験を、新しい型で緑のまま（1.4）。
- emo-text: 本番の 2 つの受け手の `Send + Sync + 'static` のコンパイルの確かめ（5.1）と、錠を取れないときに `error!` と `Err` が出ること（5.3）。

### Integration Tests
- ipc の `send_timeout_tests.rs`（眠る窓への送りの期限切れ・相手の窓が無いとき）と client・host の窓の試験群・`tests/v4_inproc.rs`・kanade の `idle_pump_test.rs`（触らずに緑）で、送り・受けの結果が今と同じ（1.5・1.7）。
- executor の中の試験（窓の作り・壊しのメッセージの順・再入）と areka-actor の `toy_ui_pump_test.rs`（`MessageLoop::run` の実走）で、順と結果が今と同じ（2.3）。
- wintf の窓の手続きの試験 12 ファイル前後・ドラッグの再入の試験・`window_factory.rs` の実の窓の試験で、配送と `ex_style` と取っ手が今と同じ（2.2・2.3・6.1）。
- emo-text の下線・字の試験（下線の幾何・字の位置・描いた画素の照合）で、描画が今と同じ（5.2）。

### 組み立てと全体
- 全体の試験 1 回（i686・aarch64 の helper・`pilot` の例・wintf の例・executor の例の組み立てを含む）が緑（2.5・7.9・8.3）。
- `Cargo.lock` の差分が `human-panic` と下の 21 の削除だけ（7.2・8.2）。
- 着地の数え（BoundaryCountRecord）が期待の結果と一致する（3.4・6.1〜6.4）。常設の見張りの試験は置かない。

## Migration Strategy（着地の順の見込み）

```mermaid
flowchart LR
    A[ipc boundary] --> C[client and helper]
    B[executor boundary] --> C
    B --> D[wintf adapter and handle]
    B --> P[pilot examples]
    E[send sync ledger] --> F[com receivers]
    G[panic report] --> H[human panic removal]
    C --> Z[boundary count record]
    D --> Z
    F --> Z
    H --> Z
```
- ipc と executor の口は同じ組み立ての単位で替える（client・host は両方を使うので、片方だけでは組めない時間ができる）。タスクの切り方は、口と使い手を同じタスクに入れるか、口のタスクの後に使い手のタスクを続けて、各タスクの終わりで組めて試験が緑であることを守る。
- `Send`／`Sync`・COM の受け手・panic の知らせは、窓の口と独立に進められる。
- 数えは最後。

## OPEN QUESTIONS（設計の討議へ）

1. **wintf の中の型の名前**（D-3）: **前提**＝`crate::ecs::WindowMessage`（executor の型と同じ名前・同じ欄の名前）。試験の書き換えが `use` の 1 行で済む。名前の重なりが紛らわしいなら別の名（例: `WinMessage`）にできるが、試験の構造体の字面も替わる。
2. **COM の受け手の錠を `try_lock` で取る**（D-6）: **前提**＝毒と再入をどちらも「読み書きできない」として `error!`＋`Err`。`lock()` にすると再入のときに固まる。
3. **知らせのファイルに積み上げを書く**: **前提**＝書く（`std::backtrace::Backtrace::force_capture`・依存は足さない・要の行を書いて flush してから）。今の human-panic の TOML にある OS の版は書かない（`sysinfo` の代わりが要る）。OS の版も要るか。
4. **前の受け手をリリースでも呼ぶ**: **前提**＝呼ぶ（デバッグの標準の文のため。リリースは標準エラーがどこにも出ないので見えない）。リリースでは呼ばない形も取れる。
5. **数えの範囲から `examples/` と `crates/pilot/` を外す**（要件 6.4・3.1）: **前提**＝外す（出荷しない例と先進坑の記録）。要件の討議で確定した除外は試験のファイル・試験の mod・`areka-shiori-testdll` だけ。
6. **記録の層の中の panic の残る危険**: **前提**＝この spec では手当てせず、ファイルを先に書くことで残る知らせを確保し、残る危険として記録する。`log_history` 側の再入の見張りが要るなら、ウェーブの約束の外なので別の起票になる。
7. **数えのスクリプトを `research.md` に貼る**（D-9）: **前提**＝貼る（`tools/` に置かない・常設の試験にしない）。② でも回すなら `tools/` に置く案もある。

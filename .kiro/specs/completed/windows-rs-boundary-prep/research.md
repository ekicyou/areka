# ギャップ分析: windows-rs-boundary-prep

> 2026-12-06・ブランチ `claude/kiro-start-windows-rs-boundary-prep-f9c2d1`（main `28f5e9e0` の上）。コードは読んだだけ。数はすべて下の「数え方」で取り直せる。
> 要件の段の資料なので、決めはしない。選択肢と、設計の段で決めることを並べる。

## 1. 要旨

- **公開の口**: 一族の外で windows の束縛の型を公開の口に出している crate は、Rust から使える口では `areka-shiori-host-ipc`（8 か所）と `wintf-winmsg-executor`（10 か所）の 2 つだけ。brief の見立てより executor の口が広い（`LRESULT` を返す閉包・`WINDOW_EX_STYLE` の引数がある）。ほかの一族の外の crate は 0（試験用 DLL の C の口と、非公開の mod の中を除く）。
- **`Send`／`Sync`**: 明示の `unsafe impl` は今 60 個・24 ファイル（wintf 55・`areka-session` の試験用 1・pilot の先進坑 4）。brief の「66・27」はコメントの中の語まで数えた数だった。COM を欄に持つのに自動の `Send` に頼っている ECS の Component は **2 つ**（`TypewriterLayoutCache`・`BitmapSourceGraphics`）。このほかに、束縛の型を直に `static` の `OnceLock` に入れている本番の所が 1 つある（`wintf/src/ecs/graphics/offscreen.rs` の WARP の装置）。ここは要件 4.4（束縛の型そのものには付けない）があるので、自前の型で包まないと ② で組めない。
- **COM の受け手**: `#[implement]` は本線で 3 つだけ（emo-text の 3 ファイル）。`'static + Send + Sync` にするには、`Rc`／`RefCell`／`Cell` を替えるだけでは足りない。受け手が持つ自前の型（`RecordedUnderline` は `ID2D1Brush` を持つ・`Painter` は D2D のコンテキストを持つ）にも `Send`／`Sync` が要る。
- **`HWND` の作り直し**: brief の「本番で 20 前後」は、本番のファイルの中にある `#[cfg(test)] mod tests` の分を数えていた。本当に本番で `HWND(…)` を作り直しているのは、wintf では `ecs/window/zorder_chain_apply_os.rs:38` の 1 か所だけ。一族の外では 4 か所（ipc 1・client 1・試験用 DLL 1・`areka-session` 1）。`.cast()` で取っ手をつなぐ所は 0。
- **human-panic**: デバッグのビルドでは何もしない。リリースのビルドでは標準の受け手を差し替えて、`%TEMP%\report-<uuid>.toml` を書く（`RUST_BACKTRACE` か `CI` が立っていると書かない）。`log_history` が**ファイルを書く**というのは誤りで、書くのは標準出力と記憶の中の履歴だけ。だから、プロセスが終わった後も残る知らせは今、この `%TEMP%` の TOML だけである。外すと `Cargo.lock` から 22 のパッケージが抜ける（`windows` 0.62 は直の依存が残るので抜けない）。

## 2. 数え方（再現の手順）

作業ディレクトリはワークツリーの根。スクリプトは使い捨てなので、設計の段で `tools/` に置くか、rustdoc の JSON（nightly は入っている）で取り直すかを決める（議題 D-9）。

| 対象 | 数え方 |
|---|---|
| 公開の口の windows の型 | 各 `.rs` から ① `use windows::…` で入れた名前（`*` の glob は Win32 の名づけの型の正規表現で補う）を集め、② `pub`（`pub(crate)` などを除く）の `fn`／`struct`／`enum`／`type`／`const`／`static`／`use`／欄を、括弧の深さ 0 の `{`・`;` まで（欄は `,` まで）切り出す。コメントは除き、①の名前か `windows::`（`windows::core::` を除く）が現れるものを拾う。拾えたものは `mod` が公開されているかを目で確かめる。`impl … for` の頭に束縛の型が出るものも拾う |
| 明示の `Send`／`Sync` | `grep -rnE "^\s*unsafe\s+impl\b.*\b(Send\|Sync)\s+for" --include=*.rs crates`（コメントの行は数えない）→ 60 |
| COM を持つ自前の型 | struct／enum の本体に `ID2D1*`・`IDWrite*`・`ID3D11*`・`IWIC*`・`IDXGI*`・WinRT の合成の型が現れるものを拾い、それを欄に持つ型へ不動点まで広げる。そのうち `#[derive(Component\|Resource\|Event\|Message)]` が付くもの・`static` に入るものを、明示の impl の有る無しで分ける（`Copy` の型と、enum の変種の名が当たっただけのものは目で外した） |
| `HWND(…)` の作り直し | `grep -rnE "(^\|[^A-Za-z_:])HWND\(" --include=*.rs crates`。`crates/pilot/`・`*_tests.rs`・`*test_support*`・`tests/`・`examples/`・`tests.rs` を除いた後、各ファイルの `#[cfg(test)] mod tests` の行より後ろのものも除く |
| human-panic だけが引くクレート | `cargo metadata --locked` の解決の木を、ワークスペースの一員から辿る。`human-panic` への辺を切った場合と切らない場合の差 |

## 3. 現状

### 3.1 一族の外の crate の公開の口（要件 1〜3）

要件の定義では、描画の一族は `wintf`・`areka-emo-text`・`areka-emo-present`・`areka-runtime`・`areka`（本体）。

| crate | 公開の口の束縛の型 | 中身 |
|---|---|---|
| `areka-shiori-host-ipc` | **8** | `lib.rs`: `encode_hwnd_le(HWND)`:89・`hwnd_from_u32 -> HWND`:105・`unsafe read_copydata(LPARAM)`:149・`const send_flags -> SEND_MESSAGE_TIMEOUT_FLAGS`:297・`send_copydata(target: HWND, self_hwnd: HWND, …)`:320・`send_copydata_response`:347・`send_request`:437。`frames.rs`: `send_copydata_detached`:175 |
| `wintf-winmsg-executor` | **10** | `lib.rs`: `MessageLoop::run(filter: impl Fn(&MessageLoop, &MSG) …)`:225。`util/window.rs`: `get_instance_handle -> HINSTANCE`:18・`WindowMessage { pub hwnd: HWND, pub wparam: WPARAM, pub lparam: LPARAM }`:38〜41・`Window::new`／`new_checked`（閉包が `Option<LRESULT>` を返す）:96／177・`new_ex`／`new_checked_ex`（それに加えて `ex_style: WINDOW_EX_STYLE`）:113／191・`Window::hwnd -> HWND`:216。`util::MsgFilterHook`（`&MSG`）は `pub(crate) use` なので外に出ない |
| `areka-shiori-host` | 0（公開の口として） | `shiori_proxy.rs` の `open -> HMODULE`・`from_module(HMODULE)` は `mod shiori_proxy;`（非公開）の中。lib の外の使い手は `HelperParams`・`run` だけ |
| `areka-shiori-testdll`・`-loadu` | C の口 2・3 | `#[no_mangle] extern "C" fn load(HGLOBAL…)`・`request` ほか。cdylib の書き出し（SHIORI の C の約束）で、Rust から使う側は 0。② では、それぞれが自分の束縛を持てば済む |
| `areka-session` | 0（束縛の型として） | `windows::core::Result`／`Error` を返す `pub fn` が 5・欄が 1 つ（`ghost_seats_shutdown.rs:32`・`ghost_session_handle.rs:214`・`seat_reaper.rs:35`・`write_failure.rs:102/107/206`）。要件の定義では共有の型なので数えない |
| `areka-emo-atlas` | 0（束縛の型として） | `WicDecoderArm::new -> windows::core::Result<Self>` だけ |
| `areka-actor`・`areka-ghost`・`areka-input`・`areka-placement`・`areka-update`・`areka-nar`・`areka-user-data`・`areka-shiori-client`・`dola`・`areka-kanade`・`areka-mcp`・`areka-mcp-bridge`・`areka-parsers`・`areka-sakura`・`areka-seriko`・`areka-sylphya`・`areka-talk`・`areka-emo-compose`・`areka-impl-watch`・`crash-report-kit`・`log-capture-kit`・`real-run-kit`・`sample-ghost-kit`・`temp-path-kit`・`surface-compare`・`ukadoc-survey`・`areka-shiori-testdll-v4` | **0** | — |

参考（要件では一族・この spec の範囲外）: `areka-runtime` 1（`shell_cursor_assets.rs:184` の `cursor_for -> Option<HCURSOR>`）・本体 1（`menu/trigger.rs:42` の `pub hwnd: HWND`・`menu/` には触らない約束）。依頼の文面では一族が 3 つ（wintf・emo-text・emo-present）だったが、要件は 5 つにしている。3 つで読むと、この 2 か所も一族の外になる（議題 D-10）。

**一族の外から一族の型を使う所**（② の話・この spec の要件の外）: `areka-placement`（本番 19 ファイル）・`areka-input`（4）・`areka-session`（7）は wintf に依存していて、wintf の口へ `HWND`・`RECT` を渡したり受けたりする（例: `areka-placement/src/follow/work_area.rs:187` の `impl wintf の MonitorBounds for MonitorDpiEntry { fn monitor_bounds -> RECT }`・`spawn.rs:747` の `ClickThroughRegistryHandle::register(window, hwnd)`）。自分の公開の口には出していないので要件 3 の数には入らない。ただ ② では、この 3 つが「自分の束縛」ではなく一族の共有の束縛（wintf の公開の型）を名指す必要がある。

### 3.2 使い手（要件 1.5・2.5）

**`areka-shiori-host-ipc` の束縛の型を通る口の使い手**（`MsgTag`・`frames::*`・`IpcError` だけを使うファイルは書き換えが要らない）:

- 本番: `areka-shiori-client/src/{host_inbox, lifecycle, parent_window}.rs`・`areka-shiori-host/src/{relay_host, uplink, window}.rs`
- 試験: `areka-shiori-client/src/{host_inbox_tests, parent_window_tests}.rs`・`areka-shiori-client/tests/{error_paths, v4_inproc}.rs`・`areka-shiori-host/src/{relay_host_tests, uplink_tests, window_load_ack_tests, window_loopback_tests, window_response_flavor_hung_cage_tests, window_v4_tests}.rs`・ipc 自身の `send_timeout_tests.rs`（`HWND` を直に組む）
- kanade の試験: `crates/areka-kanade/tests/kanade/idle_pump_test.rs`（`hwnd_from_u32(actor.hwnd)` の戻りをそのまま `send_copydata`／`send_copydata_response` へ渡す。`HWND` の名は書いていない）。`real_helper_test.rs`・`src/shiori/real_tests.rs` は `MsgTag`・`LoadAck`・`IpcError` だけ
- 書き換えが要らない: `areka-ghost/src/shiori_wiring.rs`（`MsgTag`・`frames`）・client の `client.rs`・`error.rs`・`shiori4.rs`・host の `engine.rs`・`lib.rs`
- pilot は `areka_shiori_host_ipc` を使わない（`shiori-host-32` は自前の ipc を持つ）
- `send_flags` を使うのは `lib.rs` の中だけ

**`wintf-winmsg-executor` の束縛の型を通る口の使い手**（`spawn_local`・`block_on`・`JoinHandle`・`FilterResult` だけを使うものは書き換えが要らない）:

- `WindowMessage`／`Window`（閉包の `LRESULT`・`hwnd()`）を使う本番: `areka-shiori-client/src/{host_inbox, lifecycle, parent_window}.rs`・`areka-shiori-host/src/window.rs`・wintf の `ecs/window_proc/mod.rs`・`runtime/wndproc_bridge.rs`・`ecs/drag/reentry.rs`・`runtime/window_factory.rs`（`new_ex(…, ex_style: WINDOW_EX_STYLE, …)`・`hwnd()`）
- 試験: `areka-shiori-host/src/window_loopback_tests.rs`・wintf の `ecs/window_proc/{drop_files, keyboard, lifecycle, mouse_click, mouse_dblclick_wheel, mouse_move_dispatch, window_pos, window_pos_transition}_tests.rs`・`ecs/drag/reentry_tests.rs`・`ecs/tooltip/system_tests.rs`・`ecs/window/zorder_pair_sink_tests.rs`・`runtime/wndproc_bridge_drag_test_support.rs`、それと本番のファイルの中の試験（`window_proc/mod.rs`・`wndproc_bridge.rs` が `WindowMessage { hwnd: HWND(null), … }` を組む）
- pilot の例（ワークスペースの一員の `crates/pilot` の例）: `pilot-clickthrough-alpha-toggle/main.rs`・`shiori-host-32/{helper_window, ipc, main, parent_window, parent_window_tests}.rs`・`wintf-winmsg-executor/main.rs`。`pilot-windows-rs-next/q1-winmsg`・`q10-winmsg` は executor の写しで、ワークスペースの一員ではない（`members = ["crates/*"]` は 1 段だけ）
- `MessageLoop::run` の閉包で `&MSG` を読んでいる使い手は **0**（どれも `_` で受ける）
- executor 自身の例 `basic.rs`・`threads.rs` は `block_on`・`spawn_local` だけ＝書き換えは要らない
- `wintf/src/lib.rs:10` の `pub use wintf_winmsg_executor as executor;` があるので、executor の口が変わると wintf の公開の口も変わる

### 3.3 `Send`／`Sync`（要件 4）

**明示の `unsafe impl`**: 60 個・24 ファイル。wintf 55（22 ファイル）・`areka-session/src/ghost_session_handle.rs:292`（`SendableSessionForTest`・試験専用）・pilot の `q5-hwnd` 4。`areka-emo-present` の `presenter.rs`・`presenter/hub.rs`、wintf の `runtime/window_registry.rs` には impl が**無い**（「`!Send` に保つので付けない」というコメントがあるだけ）。

wintf の 55 個のコメントの形（要件 4.5 で揃える対象）:

| 形 | 数 | 例 |
|---|---|---|
| `// SAFETY:` | 29 | `window_handle.rs:34`・`taffy.rs:15`・`cursor/image.rs:19`（`Send` だけ） |
| `// SAFETY 条件:`（語は在るが形が違う） | 24 | `graphics/core.rs:140`・`clip.rs:50`・`dola/mod.rs:98`（`SAFETY 条件:` の段落が 25 行上から始まる） |
| 無し | 2 | `ecs/drag/context.rs:29-30`（`WindowDragContext`・地の文で理由を書いているだけ） |

多くは、どのスレッドから触るかではなく、API の同期の性質（D2D の MULTI_THREADED の工場・DWRITE_FACTORY_TYPE_SHARED など）を根拠に書いている。要件 4.3 の「作る・使う・捨てるスレッド」の書き方へ全部を合わせると、55 個のコメントを書き直すことになる（議題 D-5）。

**COM を持つのに自動の `Send` に頼っているもの（② で組めなくなる所）**:

| 所 | 型 | 持つ COM | 何が `Send`／`Sync` を要るか |
|---|---|---|---|
| `wintf/src/ecs/widget/text/typewriter/mod.rs:341` | `TypewriterLayoutCache` | `IDWriteTextLayout` | `#[derive(Component)]` |
| `wintf/src/ecs/widget/bitmap_source/resource.rs:68` | `BitmapSourceGraphics` | `Option<ID2D1Bitmap1>` | `#[derive(Component)]` |
| `wintf/src/ecs/graphics/offscreen.rs:39` | （束縛の型を直に） | `windows::core::Result<ID2D1Device>` | `static WARP: OnceLock<…>`（`Sync` と `Send` を要る）。束縛の型には付けられない（要件 4.4）ので、この所だけの自前の型で包む必要がある |
| `wintf/src/ecs/graphics/visual/draw/emit_test_support.rs:32`（試験） | （束縛の型を直に） | `ID2D1Device` | `static DEVICE: OnceLock<ID2D1Device>` |
| emo-text の COM の受け手（3.4） | `RecordedUnderline`・`Painter` | `ID2D1Brush`・D2D のコンテキストほか | 受け手の `Send + Sync` |

調べて「要らない」と分かったもの（記録のため）:

- Component／Resource で COM を持つほかの 11 個は、すでに明示の impl がある: `GraphicsCommandList`・`WindowGraphics`・`VisualGraphics`・`SurfaceGraphics`・`GraphicsCore`・`WucGraphicsResource`・`VisualDrawContent`・`DrawTree`・`BitmapSourceResource`・`WicCore`。wintf の `Visual` は `ClipShape`（明示）を通して持つ。
- 明示の impl を持つ入れ物の中だけに居る自前の型（`DrawCommand`・`DrawItem`・`ClipGeometry`・`GroupWork`・`WorkSlot`・`PixelReadState`・`GraphicsCoreInner`・`DeviceLostWatch`・`WucGraphicsResourceInner` ほか）は、入れ物の impl が覆うので、単独の impl は要らない。
- emo-text・emo-present・`areka-runtime`・本体の COM を持つ型は、NonSend の資源か UI スレッドの中だけで使われている（`ActorRender`・`LineLayoutStore`・`GpuAtlas`・`OffscreenRenderer` ほか）。`#[derive(Component/Resource)]` が付くものは 0。
- 背景のスレッド: `areka-runtime/src/switch_assets.rs` の作業のスレッドは `WicDecoderArm` をスレッドの中で作って捨てる（送るのは結果だけ）。wintf の `WintfTaskPool::spawn` の閉包が捕まえるのは `WicCore`（明示）と、await をまたがない局所の値だけ。
- `Local<T>` の系の引数（`WorkQueue`・`TreeScan` ほか）は COM を持たない。
- WinRT の合成の型（`Compositor`・`Visual` ほか）は、0.101 の束縛でも `Send` が付く（brief の実測）。
- `windows_core::Error`（0.62 の `windows-result` 0.4.1 では `ErrorInfo` に明示の `Send`／`Sync`）は `Send + Sync`。

まとめると、要件 4.2 で新しく付ける impl は Component 2 つと、`static` 1 か所のための自前の型 1 つ（試験の足場も数えれば 2 つ）。これに COM の受け手のための `RecordedUnderline`・`Painter` が加わる（要件 5 と重なる）。**Research Needed**: この数え方は字面の数え方で、拾えないものがありうる（マクロで作る型・ジェネリクスの引数を通して入るもの・閉包が捕まえるもの）。最後の確かめは ② の入れ替えのコンパイルで、これは要件の「隣への期待」と同じ。

### 3.4 COM の受け手（要件 5）

`#[implement]` は本線で 3 つだけ（pilot の `q6-com` の 2 つを除く）。ほかの COM の実装（手で組んだ vtable）は無い。WinRT の閉包は `wintf/src/com/display_info.rs:93` の `TypedEventHandler::new` の 1 つで、0.62 でもすでに `Send + 'static` を要求している。

| 受け手 | 今の中身 | `'static + Send + Sync` にするのに要るもの |
|---|---|---|
| `viewbox_draw_underline.rs:191` の `UnderlineRecorder` | `scale: f32`・`recorded: Rc<RefCell<Vec<RecordedUnderline>>>`・`failure: Rc<Cell<Option<HRESULT>>>`・`bitmap_faces: Rc<Cell<bool>>`。作るのは `:85`（`bitmap_faces` だけを持つ問い）と `:150`。呼び手は `recorded.take()` で取り出す | `Rc`→`Arc`、`Cell<bool>`→`AtomicBool`、`Cell<Option<HRESULT>>`→`Mutex` か `AtomicI32`、`RefCell<Vec<…>>`→`Mutex`。**それに加えて** `RecordedUnderline` が `brush: Option<ID2D1Brush>` を持つ。② では `ID2D1Brush` が `!Send` になるので、`Mutex<Vec<RecordedUnderline>>` は `Sync` にならない。`RecordedUnderline` に明示の `unsafe impl Send` が要る（要件 4 の一覧に入る自前の型） |
| `viewbox_draw_glyphs.rs:382` の `ArtRenderer(Rc<Painter>)` | `Painter` は `ID2D1DeviceContext4`・`IDWriteFactory4`・`IDWriteTextAnalyzer2`・`Option<(IDWriteFactory8, ID2D1DeviceContext7)>`・`ID2D1Bitmap1`・`ID2D1SolidColorBrush`・`RefCell<Option<ID2D1Bitmap1>>`・`RefCell<Option<Error>>`。`draw_layout` が `Rc::new` して、`Draw` の後に `painter.to_row()`・`painter.failure.take()` を読む | D2D のコンテキストは本当にスレッド安全ではない。`Painter` に `Send + Sync` を付ける理由は「`Draw` の 1 回の間に、作ったスレッドの上でだけ呼ばれる」で、型では保証できない（DirectWrite が受け手を保持しない前提）。中の `RefCell` は `Mutex` へ替える |
| `draw_line_store_tests.rs:543` の `GlyphRecorder`（試験） | `runs: RefCell<Vec<(Vec<u16>, Vec<f32>)>>` | `Mutex` に替えるだけ（中身はもともと `Send`）。ファイルは 943 行で、行を増やさない（要件 8.6）＝`borrow_mut()`→`lock()` の置き換えで済むかを確かめる |

0.62 のままでは、`Send`／`Sync` が足りていてもいなくてもコンパイルは通る。0.101 で要るものを 0.62 のうちに確かめるなら、`const _: fn() = || { fn f<T: Send + Sync + 'static>() {} f::<UnderlineRecorder>(); };` のような静的な確かめを置くしかない。ところが 0.62 では COM の型が `Send` なので、確かめが当たってほしい所で当たらない（議題 D-6）。

### 3.5 取っ手の作り直し（要件 6）

本番のコードで `HWND(…)` を組む所（`#[cfg(test)]` の中を除く）:

| 所 | 中身 | 要件 6 との関係 |
|---|---|---|
| `wintf/src/ecs/window/zorder_chain_apply_os.rs:38` | `get_window_long_ptr(hwnd, GWLP_HWNDPARENT).map(\|v\| HWND(v as *mut _))` | `window_proc/`・`window_handle.rs` の外にある、wintf の本番の唯一の所。要件 6.1 の字面どおりなら動かす |
| `areka-shiori-host-ipc/src/lib.rs:106` | `hwnd_from_u32` | 口を替えると、自前の形→束縛の取っ手の戻しが crate の中の 1 か所になる |
| `areka-shiori-client/src/parent_window.rs:192` | `HWND(msg.wparam.0 as *mut c_void)`（WM_COPYDATA の送り手） | executor／ipc の口を替えると形が変わる。crate ごとに 1 か所（要件 6.2） |
| `areka-shiori-testdll/src/lib.rs:228` | 試験用 DLL の本番のコード（`SendMessageW(HWND(hwnd as _), …)`） | 「試験のコードは数えない」に入れるかどうか（議題 D-8） |
| `areka-session/src/ghost_session_scope_rect.rs:270` | `GetWindowRect(HWND(key.0 as *mut _), …)` | 触らない crate＝一覧に載せて ② へ申し送り |

- brief の「wintf の `window_proc/mod.rs` 6・`nchittest_cache.rs` 5・`lifecycle.rs` 4・`command.rs` 3・`wndproc_bridge.rs` 1」は、どれもそのファイルの中の `#[cfg(test)] mod tests` の中にある（`mod tests` は `mod.rs:111`・`nchittest_cache.rs:173`・`lifecycle.rs:229`・`command.rs:898`・`wndproc_bridge.rs:103` から）。だから `command.rs`（945 行）は**触らなくてよい**。
- 試験のコードの `HWND(…)`: 76（pilot を除く）。
- `.cast()` で取っ手をつなぐ所: 0（本番の `.cast()` 66 個は、COM の QueryInterface か、引数へ渡す `*mut c_void` への生のポインタの cast）。
- `window_handle.rs` 自身には `HWND(…)` が無い（`pub hwnd: HWND` を持つだけ）。
- **新しくできる所に注意**: executor の `WindowMessage` を生の値にすると、wintf が受け取ったところ（`runtime/wndproc_bridge.rs:55` の `make_wndproc`）で生の値→`HWND` の作り直しが要る。`wndproc_bridge.rs` は `runtime/` にあって、要件 6.1 の 2 か所の外になる（議題 D-3）。

### 3.6 human-panic と落ちたときの知らせ（要件 7）

**human-panic 2.0.8 の振る舞い**（`C:\rust\cargo\registry\src\index.crates.io-…\human-panic-2.0.8\src\panic.rs`・`report.rs` を読んだ）:

- `PanicStyle::default()`: `cfg!(debug_assertions)` なら `Debug`＝**何もしない**（標準の受け手のまま）。リリースでも `RUST_BACKTRACE` が立っていれば `Debug`。
- `Human`（リリース・`RUST_BACKTRACE` 無し）: `panic::set_hook` で**標準の受け手を差し替える**（前の受け手は呼ばない）。`CI` が立っていなければ `Report::persist()` が `env::temp_dir()` に `report-<uuid v4>.toml` を書く。中身は名前・版・OS（`sysinfo::System::long_os_version`・`cpu_arch`）・方法・場所（「Panic occurred in file '…' at line …」）・中身（`&str`／`String` の payload か "Unknown"）・積み上げ（`backtrace` クレート）。書けなければ TOML を標準エラーへ出す。最後に、色つきの「…had a problem and crashed…」を標準エラーへ出す。それに失敗すると `expect` で panic する（受け手の中なので、プロセスは即座に abort する）。
- スレッドの名前は書かない。tracing のログにも書かない。
- 本体はリリースで `windows_subsystem = "windows"`（`main.rs:1`）なので、標準エラーの文は普段どこにも出ない。
- `catch_unwind` で捕まえる panic（`mcp/dump_surface.rs:277`・`mcp/set_property.rs:42`・`roots/edit.rs:353`、executor の `MessageLoop::run` の閉包・bevy の係）でも受け手は呼ばれるので、今のリリースでは**捕まえた panic でも TOML が 1 つ書かれる**。

**areka 側**:

- `log_history::init()`（`areka-session/src/log_history.rs:555`）が据えるのは、標準出力の fmt の層と、記憶の中の履歴の層（`get_log`）と、写しの層だけ。**ファイルへは書かない**。ワークスペースに `tracing-appender` は無い。brief の「`log_history` が出すファイル」は存在しない。
- `main.rs:92` の `setup_panic!()` は `log_history::init()`（`:95`）より前にある。受け手は panic の時点で全体の tracing の受け口を使うので、順は問題にならない。
- `crates/areka` は bin だけの crate で、`mod` はすべて `main.rs` で宣言している（`:24`〜`:78`）。新しいファイルに受け手を置くと、`main.rs` に `mod` の行が 1 つ増える。要件 8.5 の「92 行の 1 行だけ」と食い違う（議題 D-2）。既存の mod（例: `thread_roles.rs` 81 行）の中へ置けば 1 行で済む。
- プロセスが終わった後も読める置き場の候補:
  - (a) `%TEMP%`（`std::env::temp_dir()`・錠も他の crate も要らない・今の human-panic と同じ場所）
  - (b) app の profile（`areka_session::boot_config::default_app_profile_dir()`）。ただ、中で `readonly`・`roots::user_root::layout()`・`OnceLock` に触る。受け手の中で呼ぶと、二重の panic や錠の再入の危険がある（要件 7.7）。受け手を据える 92 行の時点では `readonly::engage`（`:108`）がまだ走っていない
  - (c) exe の隣（Program Files に置かれると書けない）
- release の profile は `panic = 'unwind'`・`strip = false`（`Cargo.toml:91-101`）。終わり方は今のまま（要件 7.8）。
- SSP の流儀の「次の起動で前回きれいに終わらなかったと分かる」仕組みは、起動中の印として別にある（`dist/README.txt:14`）。この spec では触らない。
- 試験の落ちの報告には `crash-report-kit`（試験専用・`.CRT$XCU`・標準エラーの OS のハンドルへ直に書く）がすでにある。設計の参考になる（割り当ての無い行から先に書く）が、本番には使っていない。

**撤去で抜けるもの**（`cargo metadata` で数えた・22）: `human-panic` 2.0.8・`sysinfo` 0.38.4・`ntapi`・`winapi` 0.3.9（と `winapi-*-gnu` 2）・`backtrace`・`addr2line`・`gimli`・`object`・`rustc-demangle`・`anstream`・`anstyle`（`-parse`・`-query`・`-wincon`）・`colorchoice`・`is_terminal_polyfill`・`once_cell_polyfill`・`utf8parse`・`objc2-core-foundation`・`objc2-io-kit`。`toml`・`uuid`・`serde` はほかが使うので残る。`windows` 0.62 は直の依存が残る。`THIRD-PARTY-NOTICES.md` は `cargo about generate about.hbs -o THIRD-PARTY-NOTICES.md` で作り直す（手で直さない）。

**使う所**: `crates/areka/src/main.rs:92`・`crates/areka/Cargo.toml:39`（`[dependencies]`）・`crates/wintf/Cargo.toml:41`（`[dev-dependencies]`）・workspace の `Cargo.toml:16`（`2.0.6`）・wintf の例 7 本（`examples/{clip_demo, graphics_reinit_test, postmessage_click_demo, tooltip_demo, typewriter_demo, visual_tree_demo}.rs`・`examples/taffy_flex_demo/main.rs`）・`THIRD-PARTY-NOTICES.md:2805`・`.kiro/steering/tech.md:45`。`human-panic` の文言や TOML を読む試験・道具は 0。

### 3.7 1,000 行の上限に近いファイル（要件 8.6）

| ファイル | 行数 | 触るか |
|---|---|---|
| `crates/wintf/src/ecs/graphics/composite_damage_tests.rs` | 946 | 触らない見込み |
| `crates/wintf/src/ecs/window/command.rs` | 945 | **触らなくてよい**（`HWND(…)` は試験の mod の中だけ） |
| `crates/areka-emo-text/src/draw_line_store_tests.rs` | 943 | `GlyphRecorder` の `RefCell`→`Mutex`（増やさない形で） |
| `crates/wintf/src/ecs/window/zorder_pair.rs` | 931 | `ExpectedOrder`・`OwnerLink` の 4 個の SAFETY を書き直すなら（要件 4.5）。69 行の余裕 |
| `crates/wintf/src/ecs/window/zorder_chain.rs` | 786 | SAFETY の書き直し（2 個） |
| `crates/areka-shiori-host-ipc/src/lib.rs` | 640 | 口の型 |
| `crates/areka/src/main.rs` | 664 | 1〜2 行 |
| `crates/wintf/src/ecs/graphics/composite.rs` | 627 | SAFETY の書き直し（2 個） |
| `crates/areka-shiori-host/src/window.rs` | 571 | 口の型 |

ほかに触るファイルは、どれも 550 行以下（`viewbox_draw_glyphs.rs` 541・`lifecycle.rs` 507・`parent_window.rs` 463・`viewbox_draw_underline.rs` 454・`window_factory.rs` 435・`typewriter/mod.rs` 379・`util/window.rs` 362 ほか）。

## 4. 要件と資産の対応

| 要件 | 今ある資産 | ギャップ |
|---|---|---|
| 1.1〜1.3 ipc の口 | `lib.rs`・`frames.rs` の 8 か所 | **Missing**: 束縛の型でない取っ手・`lparam`・旗の型。`send_flags` は使い手が `lib.rs` だけなので、`pub(crate)` にするか整数を返すかを選べる |
| 1.4 4 バイトの札 | `encode_hwnd_le`・`decode_hwnd_le`・`hwnd_from_u32`（下 32 ビット・zero-extend） | **Constraint**: 取っ手の型を替えても、札の写し方（`u64` を経る mask）を保つ |
| 1.5 同じ結果 | ipc の試験（`send_timeout_tests`・`frames_tests`）・client／host の e2e・kanade の `idle_pump_test` | 名前（`hwnd_from_u32`・`send_copydata`・`send_copydata_response`）と引数の並びを保てば、kanade の試験は**手を入れずに**組める（3.2）。これは要件 8.5 と OPEN QUESTION 5 を解く |
| 1.6 `# Safety` | `read_copydata` に既にある | 生のポインタを受ける口が増えれば足す |
| 2.1〜2.3 executor の口 | 10 か所 | **Missing**: `MSG`・`HINSTANCE`・`HWND`・`WPARAM`・`LPARAM`・`LRESULT`・`WINDOW_EX_STYLE` の代わり。brief には `LRESULT` と `WINDOW_EX_STYLE` が無かった |
| 2.4 版と公開 | executor は crates.io に **0.0.5** が出ている（ワークスペースの版は 0.1.0・まだ出していない）。wintf は **0.1.0 が出ている** | **Constraint**: wintf は executor を `pub use` で再び出しているので、次に wintf を公開するときは版を上げる必要がある。この spec では公開しない |
| 2.5 使い手が組める | 3.2 の一覧 | 本番 8 ファイル・試験 15 ファイル前後・pilot の例 3 本 |
| 3.1〜3.4 数え直し | — | **Missing**: 数え方を記録に残す形（使い捨ての python／rustdoc の JSON）。数え直しの結果、書き換えの対象はほかに無い（0）。触らない crate の分（`areka-session`）は束縛の型としては 0 |
| 4.1〜4.2 全数と impl | 明示 55（wintf） | **Missing**: Component 2・`static` の包み 1（試験 1）・COM の受け手が持つ型 2 |
| 4.3・4.5 SAFETY の中身 | 29 が `// SAFETY:`・24 が `// SAFETY 条件:`・2 が無し（wintf の 55） | **Missing**: スレッドを書く形へ揃える（議題 D-5） |
| 4.4 汎用の包みを使わない | 今は無い | **Constraint**: `offscreen.rs` の `static` は、この所だけの型で包む |
| 4.6 触らない crate | `areka-session` の試験用 1 つは要件で除外済み | 新たな該当は 0 |
| 5.1〜5.4 COM の受け手 | 3 つ・ほかに 0 | **Missing**: `Arc`／`Mutex`／原子の型への置き換えと、`RecordedUnderline`・`Painter` の `Send`／`Sync`。**Unknown**: `Mutex` の毒（中身を読めない）を要件 5.3 の「読み書きできない」と見なす扱い |
| 6.1 wintf の 2 か所 | 本番は `zorder_chain_apply_os.rs:38` の 1 か所だけが外 | **Missing**: これを動かすか、許す所を足すか。executor の口を替えると `wndproc_bridge.rs` に新しい所ができる |
| 6.2 一族の外は crate ごとに 1 か所 | ipc 1・client 1・試験用 DLL 1 | 口を替えた後の形しだい |
| 6.3 `.cast()` 0 | 0 | 保つだけ |
| 6.4 再現できる数え | 3.5 の grep に、`mod tests` の後ろを除く手順が要る | **Missing**: 本番のファイルの中の試験の mod を除く方法を決める |
| 7.1〜7.2 撤去 | 3.6 | Cargo の 3 ファイル・`Cargo.lock`（22 抜ける）・NOTICES は `cargo about` で作り直す・`tech.md:45` |
| 7.3 ログへ書く | tracing（`log_history` の層を通れば `get_log` の error 種別と標準出力に乗る） | **Missing**: 受け手（`std::panic::set_hook`）。スレッドの名前は `std::thread::current().name()` |
| 7.4 残るファイル | 今は human-panic の `%TEMP%` の TOML（リリースだけ） | **Missing**: 置き場（議題 D-1）。`log_history` のファイルは**無い** |
| 7.5 窓を出さない | human-panic も出していない | 保つだけ |
| 7.6 デバッグで標準の文 | 今はデバッグで human-panic が何もしない | 前の受け手（`take_hook`）を呼べば満たせる |
| 7.7 二重の panic を起こさない | human-panic は `expect` で abort しうる | 受け手の中で `expect`／`unwrap` を使わない・profile の解決を呼ばない |
| 7.9 wintf の例 | 7 本 | 行を消すだけか、足場を置くか（議題 D-7） |
| 7.10 決定論の試験 | `log_history::capture_begin`／`capture_finish`（`areka-session` の `test-support`）・置き場の注入 | 受け手の中身を純粋な関数（場所・中身・スレッドの名前→行）と書き手（置き場を引数で受ける）に分ける。試験の置き場はワークツリーの `target\` の下 |
| 8.1〜8.2 依存 | — | 足すものは 0（`std` だけで済む） |
| 8.5 触らない範囲 | — | kanade の試験は名前を保てば 0。`main.rs` は `mod` の行で 2 行になりうる（議題 D-2） |
| 8.6 1,000 行 | 3.7 | `command.rs` は触らない。`draw_line_store_tests.rs`・`zorder_pair.rs` に注意 |

## 5. 実装の選択肢

### 5.1 ipc の取っ手（要件 1.2）

| 案 | 形 | 長所 | 短所 |
|---|---|---|---|
| **A1 生のポインタ** | `target: *mut c_void`。`hwnd_from_u32 -> *mut c_void`・`encode_hwnd_le(*mut c_void)` | executor の `Window::hwnd()` も生のポインタにすれば、client／host の間に変換が 0（`encode_hwnd_le(window.hwnd())` がそのまま組める）。kanade の試験も組める | null・無効な値が型で区別できない。`*mut c_void` は何でも通るので、ほかの生のポインタを取り違えても通る |
| **A2 自前の取っ手の型** | `pub struct PeerHwnd(u32)`（札の値そのもの）か `(*mut c_void)` の newtype。`hwnd_from_u32 -> PeerHwnd` | 札（u32）と 1 対 1 で、意味が型に出る。kanade の試験は名前を保てば組める | executor の取っ手との間に変換が要る（`PeerHwnd::from_raw(window.hwnd())` のような 1 か所）。ipc が executor に依存するか、変換を使い手が持つか |
| A3 整数 | `usize`／`isize` | 単純 | 取り違えが一番起きやすい。札の u32 とも別の幅になる |

`lparam` は `isize`（`LPARAM` の中身と同じ幅）か、`*const c_void`。旗は、使い手が `lib.rs` だけなので `pub(crate)` にするのが一番小さい（要件 1.3 は「自前の型か整数で受ける」なので、公開をやめても満たす）。

### 5.2 executor のメッセージと窓（要件 2）

| 案 | 形 | 長所 | 短所 |
|---|---|---|---|
| **B1 生の値** | `WindowMessage { hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize }`・閉包は `Option<isize>`・`ex_style: u32`・`hwnd() -> *mut c_void`・`get_instance_handle() -> *mut c_void`・`run` の閉包へは自前の小さな構造体か `&WindowMessage` を渡す | winit／raw-window-handle と同じ流儀。② で executor が自分の束縛を持っても、外へ漏れない | wintf の受け口（`window_proc/mod.rs:36-40`・`drag/reentry.rs`・`wndproc_bridge.rs`）と試験 12 ファイル前後で、生の値→`HWND`／`WPARAM`／`LPARAM` の写しが要る。写す所は `window_proc/` の中の 1 つの関数に集められる（要件 6.1） |
| B2 自前の newtype | `RawHwnd(*mut c_void)`・`RawWparam(usize)` … | 取り違えが型で防げる | 型が増える。使い手はどのみち束縛の型へ写す |
| B3 wintf の側に新しい型を置き、executor は生の値 | wintf が `WindowMessage` を `window_proc::Message`（束縛の型）へ 1 か所で写し、wintf の中はその型で回す | wintf の 12 ファイルの試験の書き換えが、組み立ての関数の 1 か所に寄る | wintf の中に型が 1 つ増える |

`MessageLoop::run` の `&MSG` を読む使い手は 0 なので、渡すものを減らしても誰も困らない。

### 5.3 COM の受け手（要件 5）

| 案 | 形 | 長所 | 短所 |
|---|---|---|---|
| **C1 `Arc` と `Mutex`／原子の型** | brief の案。`UnderlineRecorder` は `Arc<Mutex<Vec<RecordedUnderline>>>`・`Arc<AtomicBool>`・`Arc<Mutex<Option<HRESULT>>>`。`ArtRenderer(Arc<Painter>)` で、`Painter` の `RefCell` は `Mutex` | 形が素直で、`'static` を自然に満たす | `RecordedUnderline` と `Painter` に `unsafe impl Send`／`Sync` が要る。`Painter` は D2D のコンテキストを持つので、根拠は「`Draw` の間、作ったスレッドでだけ呼ばれる」になる。`Mutex` の毒の扱い（要件 5.3）が要る |
| C2 呼び手の持つ状態を指す生のポインタ | 受け手は `NonNull<State>` を持ち、受け手自身に `unsafe impl Send`／`Sync`。SAFETY は「`Draw` は同期で、受け手は `Draw` から戻る前に捨てられる」 | 自前の型（`Painter`・`RecordedUnderline`）に `Send` を付けずに済み、スレッド安全でない物を `Send` にしない。`RefCell` のまま使える | 「DirectWrite が受け手の参照を `Draw` の後まで持たない」に頼る。`'static` は満たすが、ぶら下がりを型で防げない。`unsafe` の量が増える |
| C3 混ぜる | `UnderlineRecorder`・`GlyphRecorder` は C1（中身がほぼ値）、`ArtRenderer` だけ C2 | 受け手ごとに一番安全な形 | 2 つの流儀が並ぶ |

### 5.4 `Send`／`Sync`（要件 4）

- **D1 型ごとの impl だけ**: Component 2 つに impl を付け、`offscreen.rs` の `static` は `struct WarpDevice(ID2D1Device)` のようなこの所だけの型で包んで impl を付ける。既存の 55 個は、コメントだけを要件 4.3 の形へ書き直す。
- D2 既存の 55 個は形（`// SAFETY:` の語）だけ揃え、中身の書き直しは ② へ回す。要件 4.5 を緩めることになる。
- どちらでも、数え漏れは ② のコンパイルで見つかる（要件の「隣への期待」）。

### 5.5 取っ手の作り直し（要件 6.1）

- **E1** `zorder_chain_apply_os.rs:38` の作り直しを、`window_handle.rs` に置く関数（例: 生の値から取っ手を作る `pub(crate)` の関数）を呼ぶ形に替える。executor の口を替えたときの `wndproc_bridge.rs` の写しも `window_proc/` の関数へ寄せる。
- E2 要件 6.1 の許す所に、OS の境界のファイル（`zorder_chain_apply_os.rs`・`wndproc_bridge.rs`）を足す。

### 5.6 落ちたときの知らせ（要件 7）

| 案 | 中身 | 長所 | 短所 |
|---|---|---|---|
| **F1 `%TEMP%` へ 1 ファイル＋tracing** | `set_hook` の中で、前の受け手を呼ぶ（デバッグの標準の文・要件 7.6）→ `tracing::error!`（場所・中身・スレッドの名前）→ `std::env::temp_dir()` に `areka-panic-<時刻とpid>.txt` を書く。書けなければ記録に残して続ける | 錠も他の crate も要らず、二重の panic の危険が一番小さい。置き場は今の human-panic と同じ＝「今と同じかそれ以上」 | `%TEMP%` は利用者が探しにくい。捕まえた panic でもファイルが増える（今と同じ） |
| F2 app の profile の下 | `default_app_profile_dir()` の下の `crash\` など | 利用者のデータの隣で見つけやすい | 受け手の中で `areka-session` の解決（`readonly`・`roots`・`OnceLock`）を呼ぶ＝二重の panic と錠の再入の危険（要件 7.7）。据える 92 行の時点では `readonly` が決まっていない。前もって置き場を決めて渡すと、`main.rs` の 92 行の後ろも触ることになる |
| F3 tracing だけ | ファイルは書かない | 一番小さい | 要件 7.4（残るファイル）を満たさない。リリースでは標準出力がどこにも出ないので、今より後退する |

受け手を置く場所: (i) 本体の新しいファイル（`main.rs` に `mod` の 1 行が増える）・(ii) 本体の既存の mod（例: `thread_roles.rs`・役目が違う）・(iii) wintf（一族・公開の crate に panic の受け手の API が増える・wintf の例 7 本でも使える）。

## 6. 規模と危険度

- **規模: M（8〜11 タスク・brief と同じ）**。ipc の口と使い手 2・executor の口と使い手（wintf の受け口を含む）2〜3・`Send`／`Sync`（新しい impl と、55 個のコメントの書き直し）1〜2・COM の受け手 1・取っ手の集約 1・human-panic の代わりと撤去 1〜2。決め手は、executor の口を替えたときの wintf の試験 12 ファイル前後の書き換えの量（5.2 の B3 なら減る）。
- **危険度: 中**。動きは変えない書き換えで、試験の網も厚い。危ないのは次の 3 つ。① executor の閉包の戻り値と `WindowMessage` を替えると、wintf の窓の手続きの全部の道に触る（試験は厚い）。② COM の受け手の `Send`／`Sync` の根拠が「`Draw` の間だけ」で、型では閉じられない。③ panic の受け手は、二重の panic の道を作ると、プロセスが即座に abort するようになる。

## 7. 設計の段への申し送り

### 7.1 決めること（要件の討議の議題の候補）

> 要件の討議（2026-12-06・全議題を推奨案で確定）で決まったもの: D-1＝`%TEMP%` に 1 ファイル＋error の記録・捕まえた panic でも書く／D-2＝本体の新しいファイル＋`mod` の 1 行（`main.rs` は 2 行）／D-4＝ipc も executor も `*mut c_void`・整数（関数の名前と引数の並びを保ち kanade の試験は触らない）／D-5＝既存の 55 個を全部スレッドを書く形へ／D-7＝例 7 本は行を消すだけ／D-8＝試験用 DLL と本番のファイルの中の `#[cfg(test)]` の mod は数えない・常設の見張りは置かない／D-10＝一族は 5 crate。設計の段に残るのは D-3（wintf の中の写しの形）・D-6・D-9・D-11 と、知らせのファイルの名前と中身の形。

- **D-1 残すファイルの置き場**（要件 7.4・OPEN QUESTION 1）: `%TEMP%`（F1）／app の profile（F2）／両方。名前・中身の形（今の TOML と同じ欄か、1 行の文か）、捕まえた panic でも書くか。`log_history` のファイルは無いので、brief の【推す】（「`log_history` が出すファイル」）はこのままでは成り立たない。
- **D-2 受け手を置く所と、`main.rs` の行数**（要件 8.5・OPEN QUESTION 6）: 新しいファイル＋`mod` の 1 行（`main.rs` が 2 行変わる。C35 でほかに `main.rs` に触る spec は無い）／既存の mod の中（1 行で済むが、役目が混ざる）／wintf に置く。
- **D-3 executor の口の形**（要件 2）: B1／B2／B3。あわせて、wintf の中で生の値→束縛の型の写しを 1 か所に集めるか（要件 6.1 の `window_proc/` に置けば、`wndproc_bridge.rs` に作り直しが出ない）。
- **D-4 ipc の取っ手の形**（要件 1.2・OPEN QUESTION 2）: A1 生のポインタ／A2 自前の型。executor の取っ手の形と揃えるか。どちらにしても、関数の名前と引数の並びを保てば kanade の試験は触らずに済む（OPEN QUESTION 5 は「触らない」で閉じられる）。
- **D-5 既存の 55 個の SAFETY を、どこまで書き直すか**（要件 4.3・4.5）: 全部をスレッドを書く形へ（`zorder_pair.rs` 931 行に注意）／`// SAFETY 条件:` を `// SAFETY:` へ揃え、無い 2 つ（`drag/context.rs`）を足すだけ。
- **D-6 COM の受け手の形**（要件 5）: C1／C2／C3。`Painter` に `Send`／`Sync` を付けてよいか（D2D のコンテキストを持つ）。`Mutex` の毒を要件 5.3 の「読み書きできない」として、記録と `Err` にするか。0.62 のうちに `Send + Sync + 'static` を静的に確かめる手立ては実質無い（0.62 では COM の型が `Send`）ので、確かめは ② のコンパイルに任せてよいか。
- **D-7 wintf の例 7 本**（要件 7.9）: 行を消すだけ／同じ受け手を使う（D-2 で wintf に置くときだけ意味がある）。
- **D-8 要件 6 の数に、試験用 DLL（`areka-shiori-testdll` の本番のコード）を入れるか**。あわせて、「本番のファイルの中の `#[cfg(test)] mod tests`」を試験として数えないことを要件 6.4 に明記するか。
- **D-9 数え方を記録に残す形**（要件 3.1・4.1・6.4）: 使い捨てのスクリプトを research に書き写す／`tools/` に置く（道具が増える）／rustdoc の JSON（nightly は入っている）。
- **D-10 一族の定義**: 要件は 5 crate（`areka-runtime`・本体を含む）。依頼の文面の 3 crate で読むと、`areka-runtime` の `cursor_for -> Option<HCURSOR>` と、本体の `menu/trigger.rs` の `pub hwnd: HWND`（`menu/` には触らない約束）が一族の外の公開の口になる。要件のとおり 5 crate で確定させるか。
- **D-11 `zorder_chain_apply_os.rs:38`**（要件 6.1）: `window_handle.rs` の関数を通す形へ動かす（E1）／許す所に足す（E2）。

### 7.2 Research Needed

- 字面の数え方で拾えない `Send` の要件（マクロで作る型・ジェネリクスを通るもの・閉包が捕まえるもの）。最後は ② のコンパイル。
- 0.101 の `windows-core` の `IUnknown`・`Error` の `Send`／`Sync`（0.62 では `Error` は `Send + Sync`、`IUnknown` は付かない）。受け手の `failure` に `Error`／`HRESULT` を入れる形が 0.101 で通るか。
- 0.101 の COM の実装の要件が受け手の構造体そのものに掛かるのか、`_Impl` の包みに掛かるのか（C2 の生のポインタの案が通るかどうか）。
- `wintf/src/com/display_info.rs:93` の `TypedEventHandler` の閉包が、0.101（`windows-future`）でも `Send` で足りるか（`Sync` まで要るか）。
- `areka-placement`・`areka-input`・`areka-session` が wintf の口で束縛の型をやりとりしていること（3.1 の末尾）を、② の「一族の外」の定義と突き合わせる（この spec の外・② の brief へ申し送る候補）。

## 8. 設計の段の調べと決め（2026-12-06）

### 8.1 Summary
- **Feature**: `windows-rs-boundary-prep`
- **Discovery Scope**: Extension（既存の crate の公開の口と中の持ち方の書き換え・新しい依存なし）＝light discovery。外の調べ（WebSearch）は要らなかった（新しいライブラリを入れない・`windows` 0.62 のまま）。
- **Key Findings**:
  - executor の公開の口の欄の名前と型を、wintf の中の新しい型（`crate::ecs::WindowMessage`・束縛の型）にそのまま写せば、wintf の試験 12 ファイル前後は `use` の 1 行の付け替えだけで済む（構造体の字面は替わらない）。
  - wintf の本番で `HWND(…)` を組む所を `WindowHandle::from_raw` の 1 つにまとめられる（使う所は `WindowMessage::from_executor`・`window_factory.rs`・`zorder_chain_apply_os.rs`）。executor は中で `HWND` を持ち続けるので作り直しは 0。client は `parent_window.rs` の `win32_hwnd`、host は `window.rs` の `wake_self`、ipc は `send_cds` の中の 1 か所。
  - `tracing` の全体の受け口の速い道（スコープの受け口が 0 のとき）には再入の見張りが無い。記録の層（`log_history` は `std::sync::Mutex` を使う）の中で panic が起きると、受け手の `error!` が層の錠へ再び入る。ファイルを先に書く順にした。

### 8.2 Research Log
- **executor の口**: `util/window.rs` を読んだ。`Window` は `hwnd: HWND` を持ち、`wndproc_typed` が `WindowMessage` を組んで閉包を呼ぶ。`MessageLoop::run` は `MsgFilterHook` の道と `run_loop` の道の 2 つで閉包に `&MSG` を渡す。使い手で `&MSG` を読むのは 0（areka-actor の試験の足場・emo-text の試験の足場・`areka-runtime/src/spine.rs`・client の 2 か所は `_`）。
- **wintf の受け口**: `runtime/wndproc_bridge.rs` の `make_wndproc` と `ecs/window_proc/mod.rs` の `dispatch_window_message`、`ecs/drag/reentry.rs` の `handle_message_while_world_busy` が executor の `WindowMessage` を受ける。`runtime/window_factory.rs` は `new_ex(…, WINDOW_EX_STYLE, …)` と `hwnd()` を使う。`window_registry.rs`・`runtime/mod.rs` は `Window<WndState>` を持つだけ。
- **wintf のスレッドの約束**: `ecs/world/mod.rs` の `single_threaded_schedules` が 13 本（`FrameFinalize` を含む）を `SingleThreadedExecutor` に固定し、`try_tick_world` は UI スレッドから呼ばれる。`dola/mod.rs` の SAFETY の「スケジュールは既定でマルチスレッド」は今のコードと合わない（書き直しで直す）。
- **ipc**: `send_cds` が `SendMessageTimeoutW` を呼ぶ唯一の所。`send_flags` の使い手は `lib.rs` の中（試験の mod を含む）だけ。`send_request` の引数は `(target, self_hwnd, tag, payload, timeout, slot)`。
- **client・host**: client の本番で束縛の取っ手が要るのは `hello_rejection`（`GetWindowThreadProcessId`）・心拍の `PostMessageW`（`parent_window.rs`）・`HostInbox::drop` の `PostMessageW`（`host_inbox.rs`）。host は `wake_self` の `PostMessageW` だけ。どちらも、スレッドをまたぐ所は u32 の札で運んでいる。
- **COM の受け手**: `viewbox_draw_underline.rs` の `UnderlineRecorder`（`Rc<RefCell<Vec<RecordedUnderline>>>`・`Rc<Cell<Option<HRESULT>>>`・`Rc<Cell<bool>>`）、`viewbox_draw_glyphs.rs` の `ArtRenderer(Rc<Painter>)`（`Painter` は `RefCell` を 2 つ）、`draw_line_store_tests.rs` の `GlyphRecorder`（`RefCell` 1 つ・`use std::cell::{Cell, RefCell};` の 1 行）。兄弟の試験 `viewbox_draw_underline_tests.rs` は 857 行・`viewbox_draw_glyphs_tests.rs` は 588 行で、確かめを足す余裕がある。
- **WARP の装置**: `warp_d2d_device` は公開で、emo-present の試験 3 本ほかが別々のスレッドから呼ぶ。装置は MULTI_THREADED の工場から作る。
- **本体**: `main.rs` の `human_panic::setup_panic!()` は 92 行。試験は `capture_begin`（`offline_dump`）と `temp-path-kit`（`cli/help_tests.rs` ほか）を今も使っている。`edition = "2024"` なので `PanicHookInfo` が使える。
- **使ったスキルと手引き**: `kiro-spec-design`（`rules/design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）、設計の型 `.kiro/settings/templates/specs/design.md`、CLAUDE.md の `## Comments`（コードに spec・要件の番号を書かない・`unsafe` に `// SAFETY:`）。描画・UX の領域のスキルは、動きを変えない書き換えなので使っていない。

### 8.3 Synthesis
- **Generalization**: 要件 1・2・6 は「境界では生の値、束縛の型へ戻すのは crate の中の決めた 1 か所」という 1 つの形の変種。ipc・executor・wintf・client・host のどれにも同じ形を当て、crate ごとの戻す所を 1 つの関数に名指した（`send_cds`・`WindowHandle::from_raw`・`win32_hwnd`・`wake_self`）。要件 4 と 5 は「自動の `Send` に頼らず、型ごとにスレッドの約束を書く」の 1 つの形で、COM の受け手は中の型に impl を付ければ受け手そのものは自動で満たす。
- **Build vs Adopt**: panic の知らせは `std::panic::set_hook`＋`std::backtrace` で組む。`human-panic` の版上げは `sysinfo` が `windows` 0.62 に縛るので道が消えない。ほかの panic の報告のクレートは依存を足すことになり 8.2 に反する。数えの道具は `tools/` に作らず、記録にスクリプトを貼る。
- **Simplification**: newtype の取っ手（`RawHwnd` ほか）を作らない（要件の討議 D-4）。wintf の型は executor の型と欄を揃え、試験の字面を替えない。COM の受け手は 3 つとも同じ形（`Arc`＋`Mutex`／`AtomicBool`）にし、受け手ごとに流儀を分けない。emo-text に新しいファイルを足さない（ウェーブの席 ⑵）。`main.rs` に試験の mod の行を足さない（試験は `panic_report.rs` の中から兄弟のファイルを指す）。

### 8.4 Design Decisions

#### Decision: wintf の中の写し方（D-3）
- **Context**: executor の口を生の値にすると、wintf の配送表と受け手（束縛の型で書かれている）との間に写しが要る。要件 6.1 は作り直しを `window_proc/` と `window_handle.rs` に限る。
- **Alternatives Considered**:
  1. 配送表と受け手を生の値で書き直す — 受け手の全部と試験の全部に触る。
  2. `wndproc_bridge.rs` で写す — `runtime/` は 6.1 の許す所の外。
  3. `window_proc/` に wintf の型を置き、1 つの関数で写す（B3）。
- **Selected Approach**: 3。型の名前と欄を executor の今の型と同じにする。
- **Rationale**: 書き換えが `use` の行に集まり、写す所が 1 つになる。
- **Trade-offs**: wintf の中に同じ名の型が 2 つ見える。executor の型は全部の道で書く所を 3 つに限る。
- **Follow-up**: 名前を変えるかは討議の OPEN QUESTION 1。

#### Decision: `zorder_chain_apply_os.rs:38`（D-11）
- **Selected Approach**: `WindowHandle::from_raw` を通す（E1）。許す所を足す案（E2）は見張る範囲を広げるので採らない。

#### Decision: COM の受け手の形（D-6）
- **Alternatives Considered**: C1（`Arc`＋`Mutex`／原子の型）・C2（呼び手の状態を指す生のポインタ）・C3（混ぜる）。
- **Selected Approach**: 3 つとも C1。`RecordedUnderline` に `Send`、`Painter` に `Send`＋`Sync` の明示の impl。錠は `try_lock` で取り、毒と再入を `error!`＋`Err` にする。
- **Rationale**: C2 は `unsafe` の参照外しが増え、ぶら下がりを型で防げない。C1 は要件 4.1 が見込む「COM の受け手が持つ自前の型」への impl で閉じる。`try_lock` は再入のときに固まらず記録へ出る。
- **Trade-offs**: `Painter` の `Send`／`Sync` の根拠は型で保証できない（`Draw` の 1 回の中で作ったスレッドだけが呼ぶ）。SAFETY に書き、② のコンパイルで要件を確かめる。
- **Follow-up**: 0.62 のうちは兄弟の試験の `Send + Sync + 'static` の確かめで `Rc`／`RefCell` の戻りだけを捕まえる。

#### Decision: 数え方の記録（D-9）
- **Selected Approach**: 着地のタスクが、標準ライブラリだけの python のスクリプトの全文と結果を本ファイルの節「着地の数え」に貼り、触らない crate の分を `windows-rs-migration` の brief へ写す。`tools/` に置かず、常設の試験にしない。
- **Rationale**: 6.4 は常設の見張りを置かない。数えは ① の着地と ② の着手の 2 回だけ使う。rustdoc の JSON は nightly への依存が増えるわりに結論が変わらない。

#### Decision: 知らせのファイルの名前と中身
- **Selected Approach**: `%TEMP%\areka-panic-<unix ミリ秒>-<pid>-<連番>.txt`（`create_new`）。UTF-8 の `鍵: 値` の行（版・時刻・pid・スレッド・場所・中身）を書いて flush してから `Backtrace::force_capture()` を足す。ファイル → error の記録 → 前の受け手の順。
- **Rationale**: 錠も他の crate も要らない。human-panic の TOML にあった積み上げを保つ。要の行を先に書き切るので、積み上げや記録で失敗しても要の行は残る。
- **Trade-offs**: OS の版は書かない（`sysinfo` の代わりが要る）。討議の OPEN QUESTION 3。

### 8.5 Risks & Mitigations
- executor の口の替えで wintf の窓の手続きの全部の道に触る — 欄の名前と型を揃えた wintf の型で、受け手と試験の字面を替えない。窓の手続きの試験群で押さえる。
- ipc と executor の口を替える間、client・host が組めない — 口と使い手を同じタスク（か続くタスク）に入れ、各タスクの終わりで組めることを守る。
- SAFETY のスレッドの事実の取り違え — 書き直しのタスクで、根拠の仕組みをコードで確かめてから書く。
- 記録の層の中の panic で受け手の `error!` が固まる・二重の panic になる — ファイルを先に書く。`log_history` はウェーブの約束で触らないので、残る危険として記録する（討議の OPEN QUESTION 6）。
- `Cargo.lock` の作り直しでほかの版が動く — `cargo update` を使わず、差分が 22 の削除だけかを確かめる。

## 9. 着地の数え

ブランチ `claude/kiro-start-windows-rs-boundary-prep-f9c2d1`（`3a8f23744` の上・タスク 1〜7 の書き換えの後）で数えた。回し方はワークツリーの根で `python -I <このスクリプト> .`（標準ライブラリだけ・端末へ出すのは ASCII だけ・読むだけ）。② の着手のときも、この節から写して同じに回す。

### 9.1 数えの範囲と数え方

- 数えない: 試験のファイル（`*_tests.rs`・`*_test.rs`・`*test_support*`・`tests/` の下・`tests.rs`）・本番のファイルの中の `#[cfg(test)]` の付いた項目（mod・関数・impl・use）・試験用の DLL（`areka-shiori-testdll`・`-loadu`・`-v4`）・`examples/`・`crates/pilot/`。コメントと文字列・文字の中身は数える前に空白へ替える。
- 一族＝`wintf`・`areka-emo-text`・`areka-emo-present`・`areka-runtime`・`areka`（本体）。
- (1) 公開の口: ファイルごとに `use windows::…` で入れた名前（`windows::core`・`windows_core` の下は共有の型なので除く。`*` の glob は Win32 の名づけの正規表現で補う）を集め、`pub`（`pub(crate)` などを除く）の `fn`／`struct`／`enum`／`type`／`const`／`static`／`use`／`impl`／`trait`／欄の頭と、`impl … for` の頭に、その名前か `windows::`（`windows::core::` を除く）が出るものを拾う。`src/lib.rs` から `pub mod`（または `pub use <mod>::` で出し直す mod）だけで辿れるファイルを「公開」、それ以外を「非公開の mod」に分ける。
- (2) 取っ手の作り直し: `HWND(` の字面（名前の一部と `::HWND(` を除く）。
- (3) 取っ手の `.cast()`: 受け手の名に `hwnd`・`handle`・`hinst`・`hmodule`・`hmonitor` を含む `.cast`（`.0.cast` を含む）と `.cast::<H…>`。
- (4) `#[implement]`: 試験のファイルも含めて数える（`crates/pilot/` と `examples/` は除く）。
- (5) COM を持つ自前の型: struct／enum の本体に Win32 の COM の型（`ID2D1*`・`IDWrite*`・`ID3D11*`・`ID3D*`・`IWIC*`・`IDXGI*`・`IDComposition*`・`IUnknown`）が出るものを拾い、それを持つ型へ不動点まで広げる（明示の `Send`＋`Sync` を持つ型が持つものは、そこで止める）。そのうち `#[derive(Component|Resource|Event|Message)]` が付くもの・`static` の型に出るもの・`#[implement]` の受け手の欄に出るものを、明示の `unsafe impl` の有る無しとともに出す。束縛の型を直に入れる `static` も出す。WinRT の合成の型は 0.101 の束縛でも `Send` が付くので数えない。
- (6) 参考: `Cargo.lock` の `human-panic`・`sysinfo` と、`human-panic` を名指す `Cargo.toml` の数。
- 較正: 同じスクリプトを、この spec の前の main（`28f5e9e0`）を `git archive` で出した木に回し、ギャップ分析の数（ipc 8・executor 10・host の非公開 2・`HWND(…)` 4〔wintf `zorder_chain_apply_os.rs:38`・ipc・client・`areka-session`〕・`#[implement]` 3・明示の impl の欠け `TypewriterLayoutCache`／`BitmapSourceGraphics`／`Painter`／`RecordedUnderline` と WARP の `static`・`human-panic` 1）がそのまま出ることを確かめた。スクリプトの頭の `assert` は、取っ手の `.cast` の正規表現とコメント・文字列の除去の自己確かめ。

```python
"""windows-rs boundary landing count. Usage: python -I boundary_count.py <repo root>"""
import os
import re
import sys

FAMILY = {"wintf", "areka-emo-text", "areka-emo-present", "areka-runtime", "areka"}
UNTOUCHED = {"areka-session", "areka-kanade", "areka-mcp"}
COM_RE = re.compile(r"\b(I(?:D2D1|DWrite|D3D11|D3D|WIC|DXGI|DComposition|Unknown)\w*)\b")
GLOB_TYPE_RE = re.compile(r"\b(?:[A-Z][A-Z0-9]*(?:_[A-Z0-9]+)+|[A-Z]{3,}[0-9]*|I[A-Z][A-Za-z0-9]+)\b")
WIN_PATH_RE = re.compile(r"\bwindows::(?!core::)")
HANDLE_CAST_RE = re.compile(r"(?i)\b\w*(?:hwnd|handle|hinst\w*|hmodule|hmonitor)\w*(?:\.0)?\.cast\b|\.cast::<\s*H[A-Z]+\s*>")


def out(s=""):
    sys.stdout.write(s.encode("ascii", "backslashreplace").decode("ascii") + "\n")


def strip(src):
    """Blank comments and string/char literal contents, keeping newlines and offsets."""
    o, i, n = [], 0, len(src)
    while i < n:
        c = src[i]
        if src.startswith("//", i):
            j = src.find("\n", i)
            j = n if j < 0 else j
            o.append(" " * (j - i)); i = j
        elif src.startswith("/*", i):
            d, j = 1, i + 2
            while j < n and d:
                if src.startswith("/*", j): d += 1; j += 2
                elif src.startswith("*/", j): d -= 1; j += 2
                else: j += 1
            o.append(re.sub(r"[^\n]", " ", src[i:j])); i = j
        elif re.match(r"b?r#*\"", src[i:i + 40]) and not (i and (src[i - 1].isalnum() or src[i - 1] == "_")):
            m = re.match(r"b?r(#*)\"", src[i:])
            end = src.find('"' + m.group(1), i + m.end())
            end = n if end < 0 else end + 1 + len(m.group(1))
            o.append('""' + re.sub(r"[^\n]", " ", src[i + 2:end])); i = end
        elif c == '"':
            j = i + 1
            while j < n and src[j] != '"':
                j += 2 if src[j] == "\\" else 1
            o.append('"' + re.sub(r"[^\n]", " ", src[i + 1:j]) + '"'); i = j + 1
        elif c == "'":
            m = re.match(r"'(?:\\u\{[0-9a-fA-F]+\}|\\x[0-9a-fA-F]{2}|\\.|[^\\'\n])'", src[i:])
            if m:
                o.append("' '" + " " * (m.end() - 3)); i += m.end()
            else:
                o.append(c); i += 1
        else:
            o.append(c); i += 1
    return "".join(o)


def match_brace(t, i):
    """t[i] == '{' -> index after the matching '}'."""
    d = 0
    for j in range(i, len(t)):
        if t[j] == "{": d += 1
        elif t[j] == "}":
            d -= 1
            if d == 0: return j + 1
    return len(t)


def drop_cfg_test(t):
    """Blank every item carrying #[cfg(test)] (mods, fns, impls, uses)."""
    t = list(t)
    s = "".join(t)
    for m in reversed(list(re.finditer(r"#\[cfg\(test\)\]", s))):
        j = m.end()
        while True:
            k = j
            while k < len(s) and s[k].isspace(): k += 1
            if s.startswith("#[", k):
                d = 0
                for q in range(k, len(s)):
                    if s[q] == "[": d += 1
                    elif s[q] == "]":
                        d -= 1
                        if d == 0: j = q + 1; break
                continue
            break
        a, b = s.find("{", j), s.find(";", j)
        end = b + 1 if b >= 0 and (a < 0 or b < a) else match_brace(s, a)
        for q in range(m.start(), end):
            if t[q] != "\n": t[q] = " "
        s = "".join(t)
    return s


def is_test_path(rel):
    parts = rel.split("/")
    name = parts[-1]
    return ("tests" in parts or "examples" in parts or "benches" in parts or name == "tests.rs"
            or name.endswith("_tests.rs") or name.endswith("_test.rs") or "test_support" in name)


def line_of(t, pos):
    return t.count("\n", 0, pos) + 1


def use_leaves(t):
    """(imported leaf names except windows::core, has_glob) for `use windows...;` / `use ::windows...;`."""
    names, glob = set(), False
    for m in re.finditer(r"\buse\s+(?:::)?(windows(?:_core)?\s*::[^;]*);", t):
        toks = re.findall(r"[A-Za-z_]\w*|::|[{},*]", m.group(1))
        stack, cur = [[]], []
        for k, tok in enumerate(toks):
            if tok == "::":
                continue
            if tok == "{":
                stack.append(list(cur)); continue
            if tok == "}":
                cur = stack.pop(); continue
            if tok == ",":
                cur = list(stack[-1]); continue
            nxt = toks[k + 1] if k + 1 < len(toks) else None
            if tok == "as":
                continue
            if tok == "*":
                if not (cur[:2] == ["windows", "core"] or cur[:1] == ["windows_core"]): glob = True
                continue
            path = cur + [tok]
            if nxt == "::":
                cur = path; continue
            core = path[:2] == ["windows", "core"] or path[:1] == ["windows_core"]
            if not core and tok not in ("self", "_"):
                names.add(tok)
        # `X as Y`: keep Y too
        for a, b in re.findall(r"(\w+)\s+as\s+(\w+)", m.group(1)):
            if a in names: names.add(b)
    return names, glob


def mod_tree(crate_dir):
    """rel path -> True if reachable from src/lib.rs through `pub mod` only."""
    vis = {}
    lib = os.path.join(crate_dir, "src", "lib.rs")
    if not os.path.exists(lib):
        return vis
    stack = [(lib, True)]
    while stack:
        f, pub = stack.pop()
        rel = os.path.relpath(f, crate_dir).replace("\\", "/")
        vis[rel] = pub
        t = drop_cfg_test(strip(open(f, encoding="utf-8").read()))
        base = os.path.dirname(f) if os.path.basename(f) in ("lib.rs", "mod.rs", "main.rs") else f[:-3]
        for m in re.finditer(r"(?m)^\s*(pub(?:\s*\([^)]*\))?\s+)?mod\s+(\w+)\s*;", t):
            for cand in (os.path.join(base, m.group(2) + ".rs"), os.path.join(base, m.group(2), "mod.rs")):
                if os.path.exists(cand):
                    p = (m.group(1) or "").strip()
                    reexp = re.search(r"\bpub\s+use\s+(?:self::)?%s::" % m.group(2), t)
                    stack.append((cand, pub and (p == "pub" or bool(reexp)))); break
    return vis


def pub_items(t):
    """Yield (pos, text) of each `pub` item header / field / `impl .. for` header."""
    for m in re.finditer(r"\bpub\b(?!\s*\()", t):
        rest = t[m.end():]
        kw = re.match(r"\s*(?:(?:unsafe|async|const|extern\s*(?:\"[^\"]*\")?)\s+)*(\w+)", rest)
        word = kw.group(1) if kw else ""
        if word == "trait":
            a = t.find("{", m.end())
            yield m.start(), t[m.start():match_brace(t, a)]; continue
        if word in ("fn", "struct", "enum", "type", "const", "static", "use", "union", "mod", "impl"):
            d, j = 0, m.end()
            while j < len(t):
                ch = t[j]
                if ch in "([": d += 1
                elif ch in ")]": d -= 1
                elif d == 0 and ch in "{;": break
                j += 1
            yield m.start(), t[m.start():j]; continue
        # field (named or tuple)
        d, j = 0, m.end()
        while j < len(t):
            ch = t[j]
            if ch in "([{" or (ch == "<" and t[j - 1] not in "-="): d += 1
            elif ch in ")]}" or (ch == ">" and t[j - 1] not in "-="):
                if d == 0: break
                d -= 1
            elif d == 0 and ch in ",;": break
            j += 1
        yield m.start(), t[m.start():j]
    for m in re.finditer(r"\bimpl\b[^{;]*?\bfor\b[^{;]*", t):
        yield m.start(), m.group(0)


def main(root):
    assert HANDLE_CAST_RE.search("hwnd.0.cast()") and not HANDLE_CAST_RE.search("factory.cast()")
    assert strip('a("HWND(") // HWND(\n').count("HWND(") == 0
    crates_dir = os.path.join(root, "crates")
    crates = sorted(d for d in os.listdir(crates_dir) if os.path.isdir(os.path.join(crates_dir, d)) and d != "pilot")
    prod = {}   # crate -> list of (rel, stripped-no-test text)
    tests_all = []  # (crate, rel, stripped text) incl. test files, for #[implement]
    for c in crates:
        cd = os.path.join(crates_dir, c)
        prod[c] = []
        for dp, dn, fn in os.walk(cd):
            dn[:] = [x for x in dn if x != "target"]
            for f in fn:
                if not f.endswith(".rs"): continue
                full = os.path.join(dp, f)
                rel = os.path.relpath(full, cd).replace("\\", "/")
                if rel.startswith("examples/"): continue
                t = strip(open(full, encoding="utf-8").read())
                tests_all.append((c, rel, t))
                if c.startswith("areka-shiori-testdll") or is_test_path(rel): continue
                prod[c].append((rel, drop_cfg_test(t)))

    out("== 1. bindings types in public API (outside the family) ==")
    for c in crates:
        if c in FAMILY or c.startswith("areka-shiori-testdll"): continue
        vis = mod_tree(os.path.join(crates_dir, c))
        priv_hits, pub_hits = [], []
        for rel, t in prod[c]:
            names, glob = use_leaves(t)
            for pos, txt in pub_items(t):
                hit = WIN_PATH_RE.search(txt) or any(re.search(r"\b%s\b" % re.escape(x), txt) for x in names) \
                    or (glob and GLOB_TYPE_RE.search(txt))
                if not hit: continue
                rec = "%s:%d %s" % (rel, line_of(t, pos), " ".join(txt.split())[:110])
                (pub_hits if vis.get(rel) else priv_hits).append(rec)
        out("%-28s public=%d private_mod=%d%s" % (c, len(pub_hits), len(priv_hits), "  (untouched)" if c in UNTOUCHED else ""))
        for r in pub_hits: out("    PUB  " + r)
        for r in priv_hits: out("    priv " + r)

    out("\n== 2. raw value -> HWND(...) in production code ==")
    for c in crates:
        if c.startswith("areka-shiori-testdll"): continue
        for rel, t in prod[c]:
            for m in re.finditer(r"(?:^|[^A-Za-z_:])HWND\(", t):
                ln = line_of(t, m.start() + 1)
                out("%-22s %s:%d%s" % (c, rel, ln, "  (untouched)" if c in UNTOUCHED else ""))

    out("\n== 3. .cast() on handles (production) ==")
    total = 0
    for c in crates:
        for rel, t in prod[c]:
            total += len(re.findall(r"\.cast\b", t))
            for m in HANDLE_CAST_RE.finditer(t):
                out("HANDLE-CAST %s/%s:%d %s" % (c, rel, line_of(t, m.start()), m.group(0)))
    out("all .cast in production: %d (COM QueryInterface / raw pointer casts)" % total)

    out("\n== 4. #[implement] (all non-pilot sources incl. tests, excl. examples) ==")
    impl_n = 0
    for c, rel, t in tests_all:
        for m in re.finditer(r"#\[\s*(?:(?:::)?windows(?:_core)?::(?:core::)?)?implement\s*\(", t):
            impl_n += 1
            sm = re.search(r"\bstruct\s+(\w+)", t[m.end():])
            out("implement %s/%s:%d -> %s%s" % (c, rel, line_of(t, m.start()), sm.group(1) if sm else "?",
                                              "  (test)" if is_test_path(rel) else ""))
    out("total #[implement]: %d" % impl_n)

    out("\n== 5. self-owned types holding COM (production, all crates) ==")
    bodies, derives, impls, statics = {}, {}, {}, []
    for c in crates:
        if c.startswith("areka-shiori-testdll"): continue
        for rel, t in prod[c]:
            for m in re.finditer(r"((?:#\[[^\]]*\]\s*)*)(?:pub(?:\s*\([^)]*\))?\s+)?(struct|enum)\s+(\w+)[^;{]*([;{])", t):
                body = t[m.end(4) - 1:match_brace(t, m.end(4) - 1)] if m.group(4) == "{" else t[m.start():m.end()]
                tup = re.match(r"[^;{(]*\(([^;]*)\)\s*;", t[m.start(2):m.end()])
                if tup: body = tup.group(1)
                key = (c, m.group(3))
                bodies[key] = (rel, line_of(t, m.start(2)), body)
                derives[key] = " ".join(re.findall(r"\b(Component|Resource|Event|Message)\b",
                                                   " ".join(re.findall(r"derive\(([^)]*)\)", m.group(1)))))
            for m in re.finditer(r"\bunsafe\s+impl\b[^{;]*?\b(Send|Sync)\s+for\s+(\w+)", t):
                impls.setdefault(m.group(2), set()).add(m.group(1))
            for m in re.finditer(r"\bstatic\s+(?:mut\s+)?\w+\s*:([^=;]*)", t):
                statics.append((c, rel, line_of(t, m.start()), m.group(1)))
    holds = {k for k, v in bodies.items() if COM_RE.search(v[2])}
    while True:
        # a holder with explicit Send+Sync covers what it holds
        names = {k[1] for k in holds if impls.get(k[1], set()) != {"Send", "Sync"}}
        grown = {k for k, v in bodies.items() if k not in holds and any(re.search(r"\b%s\b" % n, v[2]) for n in names)}
        if not grown: break
        holds |= grown
    names = {k[1] for k in holds}
    in_static = {n for (_, _, _, ty) in statics for n in names if re.search(r"\b%s\b" % n, ty)}
    receivers = set()
    for c, rel, t in tests_all:
        for m in re.finditer(r"#\[\s*\w*:*\w*:*implement\s*\([^\]]*\]\s*(?:pub(?:\s*\([^)]*\))?\s+)?struct\s+\w+", t):
            a = t.find("{", m.end()); p = t.find("(", m.end()); s = t.find(";", m.end())
            body = t[a:match_brace(t, a)] if a >= 0 and (p < 0 or a < p) and (s < 0 or a < s) else t[p:s]
            receivers |= {n for n in names if re.search(r"\b%s\b" % n, body)}
    out("%-20s %-34s %-22s %-10s %s" % ("crate", "type", "needs (why)", "explicit", "where"))
    missing = 0
    for k in sorted(holds):
        why = [x for x in [derives.get(k, ""), "static" if k[1] in in_static else "",
                           "COM receiver field" if k[1] in receivers else ""] if x]
        if not why: continue
        ex = "+".join(sorted(impls.get(k[1], ()))) or "-"
        if ex == "-": missing += 1
        rel, ln, _ = bodies[k]
        out("%-20s %-34s %-22s %-10s %s:%d%s" % (k[0], k[1], ",".join(why), ex, rel, ln,
                                               "  (untouched)" if k[0] in UNTOUCHED else ""))
    raw = [(c, rel, ln, ty) for (c, rel, ln, ty) in statics if COM_RE.search(ty)]
    for c, rel, ln, ty in raw:
        out("RAW-STATIC %s/%s:%d :%s" % (c, rel, ln, " ".join(ty.split())))
    out("needing types without explicit impl: %d / raw COM in static: %d" % (missing, len(raw)))
    n_impl = sum(len(re.findall(r"\bunsafe\s+impl\b[^{;]*?\b(?:Send|Sync)\s+for\b", t)) for c in crates for _, t in prod[c])
    out("explicit unsafe impl Send/Sync in production: %d" % n_impl)

    out("\n== 6. human-panic in Cargo.lock / Cargo.toml ==")
    lock = open(os.path.join(root, "Cargo.lock"), encoding="utf-8").read()
    out("Cargo.lock human-panic=%d sysinfo=%d" % (lock.count('name = "human-panic"'), lock.count('name = "sysinfo"')))
    toml_hits = 0
    for dp, dn, fn in os.walk(root):
        dn[:] = [x for x in dn if x not in ("target", ".git", "node_modules")]
        if "Cargo.toml" in fn and "human-panic" in open(os.path.join(dp, "Cargo.toml"), encoding="utf-8").read():
            toml_hits += 1
    out("Cargo.toml naming human-panic: %d" % toml_hits)


if __name__ == "__main__":
    main(sys.argv[1] if len(sys.argv) > 1 else ".")
```

### 9.2 結果

**(1) 一族の外の crate ごとの公開の口の束縛の型**（すべて 0）

| crate | 公開の口 | 非公開の mod |
|---|---|---|
| `areka-shiori-host-ipc` | **0**（前は 8） | 0 |
| `wintf-winmsg-executor` | **0**（前は 10） | 0 |
| `areka-shiori-host` | 0 | 2（`shiori_proxy.rs:218` の `open -> Result<HMODULE, …>`・`:230` の `from_module(HMODULE, …)`。`mod shiori_proxy;` は非公開で出し直しも無い） |
| `areka-session`（触らない） | 0 | 0（`windows::core::Result`／`Error` を返す `pub fn`・欄は共有の型なので数えない） |
| `areka-kanade`（触らない） | 0 | 0 |
| `areka-mcp`（触らない） | 0 | 0 |
| `areka-actor`・`areka-emo-atlas`・`areka-emo-compose`・`areka-ghost`・`areka-impl-watch`・`areka-input`・`areka-mcp-bridge`・`areka-nar`・`areka-parsers`・`areka-placement`・`areka-sakura`・`areka-seriko`・`areka-shiori-client`・`areka-sylphya`・`areka-talk`・`areka-update`・`areka-user-data`・`crash-report-kit`・`dola`・`log-capture-kit`・`real-run-kit`・`sample-ghost-kit`・`surface-compare`・`temp-path-kit`・`ukadoc-survey` | 0 | 0 |

**(2) 生の値からの取っ手の作り直し（本番の `HWND(…)`）**

| crate | 所 | 数 |
|---|---|---|
| `wintf` | `ecs/window/window_handle.rs:49`（取っ手の型の中） | 1 |
| `areka-shiori-host-ipc` | `src/lib.rs:406` | 1 |
| `areka-shiori-client` | `src/parent_window.rs:121` | 1 |
| `areka-shiori-host` | `src/window.rs:70` | 1 |
| `areka-session`（触らない） | `src/ghost_session_scope_rect.rs:270` | 1（申し送り） |
| ほかの crate | — | 0 |

`wintf` の `ecs/window_proc/` の中は 0、`window_handle.rs` の外は 0。一族の外は crate ごとに 1 か所。

**(3) 取っ手の `.cast()`**: 0（本番の `.cast` は 58 で、どれも COM の QueryInterface か生のポインタの cast）。

**(4) `#[implement]`**: 3（ほかに areka が実装する COM の受け手は 0）

| 受け手 | 所 |
|---|---|
| `UnderlineRecorder` | `areka-emo-text/src/viewbox_draw_underline.rs:213` |
| `ArtRenderer` | `areka-emo-text/src/viewbox_draw_glyphs.rs:427` |
| `GlyphRecorder`（試験） | `areka-emo-text/src/draw_line_store_tests.rs:543` |

**(5) COM を持つ自前の型で `Send`／`Sync` が要るもの**（明示の impl の欠けは 0・束縛の型を直に入れる `static` は 0・本番の明示の `unsafe impl Send`／`Sync` は 65）

| crate | 型 | 要る所 | 明示の impl |
|---|---|---|---|
| `areka-emo-text` | `Painter` | COM の受け手の欄 | `Send`＋`Sync` |
| `areka-emo-text` | `RecordedUnderline` | COM の受け手の欄（`Mutex<Vec<…>>` の中身＝`Send` で足りる） | `Send` |
| `wintf` | `BitmapSourceGraphics` | Component | `Send`＋`Sync` |
| `wintf` | `BitmapSourceResource` | Component | `Send`＋`Sync` |
| `wintf` | `DrawTree` | Component | `Send`＋`Sync` |
| `wintf` | `GraphicsCommandList` | Component | `Send`＋`Sync` |
| `wintf` | `GraphicsCore` | Resource | `Send`＋`Sync` |
| `wintf` | `TypewriterLayoutCache` | Component | `Send`＋`Sync` |
| `wintf` | `VisualDrawContent` | Component | `Send`＋`Sync` |
| `wintf` | `WarpDevice` | `static`（`offscreen.rs:39`） | `Send`＋`Sync` |
| `wintf` | `WicCore` | Resource | `Send`＋`Sync` |

`areka-session`・`areka-kanade`・`areka-mcp` の中で数えに当たった型は 0。

**(6) 参考**: `Cargo.lock` の `human-panic` 0・`sysinfo` 0・`human-panic` を名指す `Cargo.toml` 0。

期待（一族の外の公開の口 0・wintf 1・ipc／client／host 各 1・`areka-session` 1 は申し送り・`.cast()` 0・`#[implement]` 3）とすべて一致した。

### 9.3 ② への申し送り

- `areka-session/src/ghost_session_scope_rect.rs:270` の `GetWindowRect(HWND(key.0 as *mut _), …)` — 生の値から取っ手を作り直す所（crate の中の 1 か所）。
- `areka-session` の公開の口に出る `windows::core::Result`／`Error`（`ghost_seats_shutdown.rs`・`ghost_session_handle.rs`・`seat_reaper.rs`・`write_failure.rs` の `pub fn` と欄）— 共有の型として数えていない。共有の束縛の crate へ入れ替えるときに合わせる。
- 公開の口の束縛の型と、COM を持つ型で `Send`／`Sync` が要るものは、`areka-session`・`areka-kanade`・`areka-mcp` の中に 0。

## 設計の討議（2026-12-06）

- 全 7 議題を推奨案で確定（design.md の「設計の討議で確定したこと」）。検証の指摘 2 件（知らせの試験の写しを `log_capture_kit::capture` に・SAFETY のスレッドの根拠を「スケジュールの固定」と「係が作業スレッドへ仕事を出さないこと」に分け、例外の `propagate_parent_transforms`・`BitmapSourceResource` を名指す）は設計の文の直しで済ませた。
- roadmap の C35 の約束 ⑶ の `main.rs`「1 行」は、承認済みの要件 8.5 では 2 行。ほかに `main.rs` を触る C35 の spec は無い。表は着地のときに合わせる。

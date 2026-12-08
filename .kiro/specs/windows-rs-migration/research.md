# ギャップ分析: windows-rs-migration

- 調べた日: 2026-12-08。基準はブランチ `claude/kiro-start-windows-rs-migration-c82d20` の `ac43a537e`（main `579fce3da` ＋ spec の初期化）。
- 入力: `requirements.md`（要件 1〜11・OPEN QUESTIONS 1〜9）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`・`two-tunnel.md`）・`completed/windows-rs-boundary-prep/research.md` の「9. 着地の数え」・先進坑の記録 `crates/pilot/examples/pilot-windows-rs-next/README.md` と `REWRITE_TABLE.md`。
- 上流の実物: 手元の cargo の置き場にある公開版 `windows-bindgen` 0.101.0・`windows-core` 0.101.0・`windows-text` 0.101.0・`windows-default` 0.101.0（同梱のメタデータ）と、git の置き場の windows-rs `5e4714e7`（2026-11-17）の `crates/tools/bindings`・`crates/tools/composition`・`crates/libs/composition`。brief が引く master `446e9e3f6f`（12-07）は手元に無い（下の R-1）。
- この文書は分析と案だけを書く。決めは要件の討議と設計で行う。

## 1. 要約

- **土台はそろっている**: 前の spec が一族の外の公開の口・`Send`／`Sync`・COM の受け手・取っ手の作り直しを済ませ、数えのスクリプトも残した。上流の公開版は「道具の crate 1 つ＋指示書 `.txt`＋コミットした `bindings.rs`」の作法をそのまま持ち、`windows-text` が手本になる（`mod bindings;` を `#[expect(...)]` で読み、自由関数は生の `link!` をその場で呼ぶ）。
- **いちばん大きい穴は「minimal の形」**: 公開版の既定（minimal）では、自由関数が生の `link!`（ポインタと `HRESULT`・`Option` も `Param` も無し）になり、WinRT のクラスは既定のインターフェースへの `Deref` だけでインスタンスのメソッドを持たない。先進坑の `REWRITE_TABLE.md` で「既定」（＝公開版の `--full`）の行しか無い書き換えのうち、工場の自由関数・`CoInitializeEx`・`CreateDispatcherQueueController`・`Option<HWND>` を取る自由関数・WinRT のクラスのメソッドは、そのままでは minimal で組めない。WinRT を minimal で組んだ実測は無い。
- **見張りの試験が生成物に当たる**: `log-capture-kit/tests` の 1 ファイル 1,000 行の見張りと同期の送信の見張り（`SendMessageW(` の字面）は `crates/**/*.rs` を全部読むので、コミットした `bindings.rs` がそのまま赤を出す。生成物の扱いを決める必要がある。
- **`unnameable_types` の deny は束縛と関係の無い既存の 14 か所を先に赤にする**（x64 の `cargo check --workspace --all-targets` で数えた）。また workspace の `[lints]` は各 crate の `Cargo.toml` に `[lints] workspace = true` が要り、`areka-parsers`・`areka-seriko` の `Cargo.toml` に触らない約束（要件 10.1）とぶつかる。
- **案**: 実装は「道具と指示書を先に置き、層ごとに並行で書き換え、最後に 0.62 を外す」混成（案 C）が自然。規模は XL・危険は中〜高（WinRT の minimal と見張りの扱いが未知）。

## 2. 今の姿

### 2.1 依存と crate

- `Cargo.toml`（根）: `[workspace.dependencies]` に `windows-core = "0.62.2"`・`windows-numerics = "0.3.1"` と、`windows` 0.62 の 27 の機能の表。`[workspace.lints]` は無く、各 crate の `[lints]` も 0（`unnameable_types` を含め lint の共有の場が無い）。
- `windows`／`windows-core` を依存に書く crate は 22: `areka`・`areka-actor`・`areka-emo-atlas`・`areka-emo-present`・`areka-emo-text`・`areka-input`・`areka-placement`・`areka-runtime`・`areka-session`・`areka-shiori-client`・`areka-shiori-host`・`areka-shiori-host-ipc`・`areka-shiori-testdll`・`-loadu`・`-v4`・`areka-update`・`crash-report-kit`・`dola`・`pilot`・`real-run-kit`・`wintf`・`wintf-winmsg-executor`（依存の行は計 26）。
- `dola` は `[target.'cfg(windows)'.dependencies]` で `windows`（`Win32_System_WindowsProgramming`）を引き、段 `dola non-windows check` で Linux の的の `cargo check` を通す。`wintf-winmsg-executor` は `windows` 0.62 の 4 つの機能を自分の manifest に直書きする（公開する crate）。
- `Cargo.lock`: `windows` 0.62.2 が 1 つ。ほかに `windows-core` 0.62.2・`windows-collections` 0.3.2・`windows-future` 0.3.2・`windows-implement` 0.60.2・`windows-interface` 0.59.3・`windows-link` 0.2.1・`windows-numerics` 0.3.1・`windows-result` 0.4.1・`windows-strings` 0.5.1・`windows-sys` 0.61.2・`windows-threading` 0.2.1。
- 公開版 0.101.0 の兄弟（`windows-bindgen`・`windows-core`・`windows-link`・`windows-numerics`・`windows-result`・`windows-strings`・`windows-implement`・`windows-interface`・`windows-future`・`windows-collections`・`windows-text`・`windows-default`・`windows-metadata`）は手元の置き場に既にある（12-01 の組み直しで取った）。

### 2.2 `crates/pilot` と `pilot-windows-rs-next`

- `crates/pilot` は根の `members = ["crates/*"]` で workspace の一員。`windows`（workspace ＋4 機能）と `windows-core` を直に引く。`windows::`／`windows_core::` を書く `.rs` は 16（`pilot-balloon-asset-swap` 5・`pilot-clickthrough-alpha-toggle` 2・`pilot-dropfiles-on-wuc-window` 2・`shiori-host-32` 6・`wintf-winmsg-executor` 1）。`[[example]] test = true` が 5 本（i686 の `shiori-host-32-helper` を含む）で、`cargo test --workspace` が組んで走らせる。dev 依存で `wintf`・`areka-emo-*` を path で借りる。
- `crates/pilot/examples/pilot-windows-rs-next/` は `[workspace]` を持つ別のワークスペース（自分の `Cargo.lock`）。根の `crates/*` の glob に当たらず、`tools/test-all.ps1` も `cargo fmt --all` も触らない（`pilot-windows-rs-next` の字面は `tools/` に 0）。依存は windows-rs の git の rev `f37e2f90`（`windows-core` 0.101.0 の git 版）で、`wintf`・`areka-emo-text`・`areka-parsers`・`areka-sakura` を path で借りる。その `Cargo.lock` に `windows` 0.62.2 と `windows-core` 0.62.2（借りた本線の分）と git の 0.101.0 が並ぶ。`windows =` を書く `Cargo.toml` は 0。
- `two-tunnel.md`: 先進坑は葉の隔離を守る限り「物理削除の代わりに隔離保全してよい」。テストを持つ例は全体テストで組んで走らせる（2026-11-17 の裁定）。

### 2.3 上流の作法（公開版 0.101.0 の実物）

- `windows-bindgen` 0.101.0 の CLI（`src/cli.rs`）が受ける旗: `--in`・`--out`・`--filter`・`--filter-file`・`--rustfmt`・`--derive`・`--modules`・`--package`・`--sys`・`--full`・`--dead-code`・`--extern`・`--implement`・`--compose`・`--etc`。**`--flat` と `--minimal` は無く、渡すと `invalid option` で panic する**（上流の `5e4714e` の指示書 `text.txt`・`canvas.txt` は `--flat --minimal --dead-code` と書いており、公開版へは写せない）。
- readme: 「Minimal bindings expose raw Win32 function signatures; `.full()` adds higher-level wrappers」「Do not mix handwritten and generated code」「CI should reject changes to committed generated files」。コミットする束縛の再生成は、各 crate の dev 依存の試験 `generate_bindings` で回す形も示している（道具の crate を置かない形の手本）。
- `--implement`: 点つきの修飾名（`Windows.Win32.IDWriteTextRenderer1`）か名前空間の頭だけを受け、素の名前は解かない。**実装するインターフェースとその基に、フィルターでメソッドを絞った指定（`I::{A, B}`）が当たると `write` が panic する**。インターフェース全体を選ぶか `I::{}` にする（`lib.rs` の `implement` の doc）。上流 `text.txt` は `--implement` に 3 つ（`IDWritePixelSnapping`・`IDWriteTextRenderer`・`IDWriteTextRenderer1`）を並べ、フィルターは `IDWriteTextRenderer1::{}`。
- `--dead-code`: 「Use `pub(crate)` where possible … Interface and vtable types remain public」。`windows-text` 0.101.0 の `bindings.rs`（3,130 行）は `pub(crate) unsafe fn` が 78、素の `pub unsafe fn` が 0。対象の的にしか届かない名前は `#[cfg_attr(<的の条件>, allow(dead_code))]` を出す（`config.rs` 81〜90 行）。
- `windows-text` 0.101.0 の読み込み: `lib.rs` の `#[expect(non_snake_case, non_camel_case_types, non_upper_case_globals, clippy::upper_case_acronyms, clippy::too_many_arguments)] mod bindings;`。自由関数は生の `link!` のまま呼ぶ: `DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED, &IDWriteFactory5::IID, &mut factory as *mut _ as *mut _).unwrap()`（`factory: Option<IDWriteFactory5>`）。手書きの包みは置かない。`Shared<T>` という総称の包みに `unsafe impl<T> Send/Sync` を付けている（要件 5.3 はこの形を禁じる）。`Cargo.toml` の依存は `windows-core`・`windows-numerics` だけ（`default-features = false`）。
- WinRT（minimal）: `src/types/class.rs` 268 行。クラスは `IUnknown` の包みで、**既定のインターフェースへの `Deref` だけを持ち、インスタンスのメソッドはインターフェースの側に在る**（「In minimal mode, only flatten static/factory methods onto the class」）。基のクラス（`SpriteVisual` → `Visual`）のメソッドへは `Deref` が届かない。名前は `get_X` → `X`・`put_X` → `SetX` のまま（`method_names.rs`）。フィルターには ABI の名前（`ICompositionObject::get_Compositor`）で書く。agile のクラスには `Send`／`Sync` が付く。上流の `windows-composition` は minimal ＋ `--dead-code` で作り、`Visual` の包みが `self.0.SetOffset(…)`（既定のインターフェース `IVisual`）、`IVisual2` は `self.0.cast()` で呼ぶ。
- `windows-core` 0.101.0: `Interface::as_interface<T>(&self) -> &T` は IID の一致を `const` の `assert!` で見る（単相化の後の誤り。`cargo check` では出ず `cargo build` で出る見込み・R-6）。`IUnknown_Vtbl` の `AddRef`／`Release` は `pub` で参照の数（`u32`）を返す（`unknown.rs` 22〜23 行）。`windows_result::Error` の `new`・`from_hresult`・`from_thread`・`code`・`message` は在り、本線の使い方（`Error::new` 49・`from` 33・`from_hresult` 17・`from_thread` 9 か所）はそのまま通る見込み。

### 2.4 本線の見張りと檻

- **1 ファイル 1,000 行の見張り**: `crates/log-capture-kit/tests/file_length_guard_test.rs`（走査は `tests/workspace_scan/mod.rs` の `walk_workspace_sources`）が `crates/**/*.rs` を全部測り、例外表 `OVER_LIMIT_ALLOWED`（今は 1 件・件数を逐語で持つ・理由が要る・超えなくなった項は赤）に無い超過を赤にする。生成した `bindings.rs` は crate によって数千〜数万行になる見込みで（`windows-text` 3,130 行・先進坑の `q3-minimal` 8,056 行）、例外の作り方を決めないと全部赤になる。
- **同期の送信の見張り**: `sync_send_guard_test.rs` が本番の `src/` の `SendMessageW(`・`SendMessageTimeoutW(` ほか 9 つの字面を許可表と突き合わせる。minimal の束縛は `windows_core::link!("user32.dll" "system" fn SendMessageW(hwnd : HWND, …)` を出すので、`SendMessageW` を名指す crate（wintf ほか・`areka-shiori-host-ipc` は `SendMessageTimeoutW`）の `bindings.rs` が許可表に無い当たりになる。
- ほかの見張り（`temp_path`・`sample_path`・`with_default`・`readonly_withhold`・`doc_tree`）の字面は Win32 の名前でなく、生成物には当たらない見込み（字面の確認は R-5）。
- **確保の檻**: `wintf/tests/graphics/draw_tree_alloc_test.rs`・`areka-emo-present/src/draw_nodes_tests.rs`・`areka/src/runtime_tests/alloc_idle_tests.rs`・`alloc_talk_tests.rs`、仕掛けは `alloc-count-kit`（`#[global_allocator]` を置く crate は `areka`・`areka-actor`・`areka-emo-present`・`areka-emo-text`・`areka-runtime`・`areka-seriko`・`wintf`）。製品の依存に仕掛けが入らないことは `alloc_count_guard_test.rs` が見る。要件 4.11 はこれらを緑に保つだけで足り、新しい仕組みは要らない。
- **参照の数の試験**: 本線に `AddRef`／`Release` の戻りを読む試験は 0（`AddRef` の字面は注の 4 か所だけ）。要件 4.7 の試験は新しく書く。
- **全体テスト** `tools/test-all.ps1`（122 行）: i686 の組み立て・今の機械の arch の helper・`fmt --check`・`cargo test --workspace -j 4`・dola の 2 段・i686 の試験・`crates-io.ps1`（`cargo package --no-verify --allow-dirty --locked --offline`・圧縮後 10 MB の上限）・道具の自己試験の段の並び。束縛の食い違いを見る段は無い（足すなら `Step` 1 行の形）。`-D warnings`・clippy の段は無い（警告は赤にならない）。aarch64 は「今の機械の arch の helper」の段だけで、x64 の機械では aarch64 の組み立ては回らない。
- **境界の数え**: `completed/windows-rs-boundary-prep/research.md` の 9.1 に python のスクリプトの全文（`python -I <スクリプト> <根>`・標準ライブラリだけ）。範囲（試験・試験用 DLL・`examples/`・`crates/pilot/` を数えない）と 5 つの数え（公開の口・`HWND(`・取っ手の `.cast`・`#[implement]`・COM を持つ型の `Send`／`Sync`）がそのまま要件 6.4・5.4 の数えに使える。正規表現は `windows::` の道と 0.62 の字面を前提にしており、移行の後は `bindings::`・`as HWND` などへ合わせ直す必要がある。

### 2.5 0.101 のメタデータに無い名前（同梱の `Windows.Win32.winmd`・`Windows.winmd` の字面で照合）

- 定数: `THREAD_SYNCHRONIZE`・`PROCESS_SYNCHRONIZE`・`WINHTTP_INTERNET_SCHEME_HTTP(S)` は無い。代わりに `SYNCHRONIZE`（0x0010_0000）・`INTERNET_SCHEME_HTTP(S)` は在る（値が 0.62 と同じかは束縛を作って確かめる・R-3）。使う所: `wintf/src/api.rs:4,237`（`THREAD_QUERY_LIMITED_INFORMATION | THREAD_SYNCHRONIZE`）・`areka-shiori-client/src/lifecycle.rs:351,418`（試験の中）・`tests/v4_inproc.rs:32,320`・`areka-update/src/winhttp.rs:10,111-112`。
- 0.62 が付けた旗の newtype（`windows` 0.62.2 のソースの `pub struct NAME(pub <整数>);` のうち本線が名指し、0.101 のメタデータに無いもの・注や文字列の中の字面も数えた上限の数）: `WINDOW_EX_STYLE` 75・`WINDOW_STYLE` 56・`SET_WINDOW_POS_FLAGS` 33・`MOUSE_EVENT_FLAGS` 13・`VIRTUAL_KEY` 10・`GLOBAL_ALLOC_FLAGS` 9・`SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS` 8・`MESSAGEBOX_RESULT` 8・`WIN32_ERROR` 6・`MULTI_BYTE_TO_WIDE_CHAR_FLAGS` 6・`MESSAGEBOX_STYLE` 5・`HANDLE_FLAGS` 4・`KEYBD_EVENT_FLAGS` 4・`MENU_ITEM_FLAGS` 4・`WINDOW_LONG_PTR_INDEX` 2・`GENERIC_ACCESS_RIGHTS` 2・`WINHTTP_OPEN_REQUEST_FLAGS` 2・`SEND_MESSAGE_TIMEOUT_FLAGS` 2・`THREAD_ERROR_MODE` 2・`GET_WINDOW_CMD` 1・`DUPLICATE_HANDLE_OPTIONS` 1 の **21**。brief の「13」より多い（数え方が違う。`WIN32_ERROR` は `windows_result::WIN32_ERROR` が共通の crate に在る）。
- そのうち公開の口（`_tests.rs`・`tests/` を除く `pub` の行）に出るのは `wintf` の 6 か所: `ecs/window/command.rs:203,296`（`pub flags: SET_WINDOW_POS_FLAGS`）・`ecs/window/components.rs:198-199`（`pub style: WINDOW_STYLE`・`pub ex_style: WINDOW_EX_STYLE`）・`ecs/window/window_handle.rs:58`（`get_style -> Result<(WINDOW_STYLE, WINDOW_EX_STYLE), String>`）・`ecs/window/window_pos/mod.rs:244`（`build_flags_for_system -> SET_WINDOW_POS_FLAGS`）。`command.rs` は 945 行で上限の近く。

### 2.6 `windows_core::Result`／`Error` の公開の口

- 1 行の `pub` の署名に `windows::core::Result/Error` が出るのは `areka-session` 4（`ghost_seats_shutdown.rs:32` の欄・`ghost_session_handle.rs:214`・`write_failure.rs:102,107`）・`wintf` 3（`ecs/graphics/offscreen.rs:51`・`readback.rs:460,468`）・`areka-emo-atlas` 1（`decode/wic_arm.rs:42`）。ほかに `use windows::core::*`／`{…Result…}` で `Result<T>` を短く書くファイルが `wintf` 35・`areka` 5・`areka-emo-text`・`areka-placement`・`areka-runtime` 各 1。
- `tech.md` 72 行は「Windows API 境界では `windows::core::Result` を使用」と書く。`windows-core` は 0.101 の 1 系列にそろえる（要件 1.4）ので、crate をまたいでも同じ型。`write_failure.rs:97` の `E_FAIL` は束縛の `HRESULT` の定数になる（`HRESULT` も共通の型）。

### 2.7 公開の口の束縛の型（要件 4.10 の一覧の大きさの目安）

- 1 行の `pub` の宣言・欄の字面で数えた粗い数（試験を除く・複数行の署名と `impl` の中の `pub fn` の一部は漏れ、非公開の mod の `pub` も混ざる）: `wintf` COM 38・COM でない型 76、`areka-emo-text` COM 5・COM でない型 11、ほかの crate（`areka-emo-present`・`areka-emo-atlas`・`areka-runtime`・`areka-shiori-host-ipc`・`wintf-winmsg-executor`・`areka-placement`・`areka-input`・`areka-session`・`areka-update`・`dola`）は 0。brief の 12-01 の数（wintf COM 61・COM でない型 98）と桁は合う。
- 確かな一覧は、束縛を非公開の mod へ移した後に `unnameable_types` を deny にして組むと、漏れた所がコンパイルの誤りとして全部出る（次の 2.8）。一覧づくりを道具に任せられる。

### 2.8 `unnameable_types`（要件 3.3）の今の当たり

`RUSTFLAGS="-W unnameable_types" cargo check --workspace --all-targets -j 8`（別の target の置き場・冷えた組み立てで 2 分 00 秒）で、束縛と関係の無い既存の当たりが 14 か所出た。

| crate | 所 |
|---|---|
| `areka-runtime` 6 | `frame/dpi.rs:260`（trait `ScaleReportSource`）・`frame/move_base_wait.rs:83`・`frame/move_hold.rs:44`・`move_cue_args.rs:36,44,53` |
| `areka-session` 4 | `ghost_session_handle.rs:281`（`SendableSessionForTest`）・`readme/destination.rs:38,46,78` |
| `ukadoc-survey` 2 | `io/snapshot.rs:59,74` |
| `areka-placement` 1 | `follow/offset_space.rs:153` |
| `wintf` 1 | `ecs/world/tick_wake.rs:161` |

x64 だけの数え（i686 の helper の組み立ては見ていない）。workspace の全部で deny にすると、この 14 か所を先に直す（`pub(crate)` へ狭めるか、名を出す）必要がある。`ukadoc-survey` は Windows の API を使わない。

## 3. 要件と資産の対応

印: **Missing**＝無いので作る／**Constraint**＝今の仕組みが縛る／**Unknown**＝確かめが要る／**Exists**＝在る。

| 要件 | 使える資産 | ギャップ |
|---|---|---|
| 1.1〜1.3 完了の条件 A・B・C | 前の spec の数えのスクリプト・`cargo tree`・`Cargo.lock` | **Missing**: A の数え（`seat_windows::`・`std::os::windows::` の除外と `pilot-windows-rs-next` の扱い）。**Constraint**: `crates/pilot` は workspace の一員で A・C に効く（OQ 2） |
| 1.4 0.101 の 1 系列 | 置き場に 0.101.0 の兄弟がそろう | **Constraint**: `iana-time-zone` の `windows-core` 0.62 は残る（要件どおり） |
| 1.5〜1.7 1 本の PR・WinRT も束縛・フォークなし | — | **Unknown**: WinRT を minimal で組んだ実測が無い（4 節） |
| 2.1〜2.2 道具の crate と指示書 | 上流 `tools/bindings`（`main.rs` に `bindgen(["--etc", …])` を並べる・パッケージ名 `tool-bindings`） | **Missing**: crate・指示書・`main.rs`。`--etc` の相対の道は根から回す前提（上流は `crates/tools/bindings/src/<名前>.txt`） |
| 2.3 コミットして `build.rs` で作らない | readme の「Commit bindings」 | **Constraint**: 1,000 行の見張りと同期の送信の見張りが生成物を読む（2.4） |
| 2.4 minimal・`--full` なし | 公開版の既定が minimal | **Unknown**: 「既定」の行しか無い書き換えの多く（4 節） |
| 2.5 `--dead-code` | 実物の挙動を確かめた | **Constraint**: 試験だけが使う名前は非試験の組み立てで `dead_code` の警告になる（OQ 9） |
| 2.6 メソッドまで絞る | 上流の指示書の書き方 | **Constraint**: `--implement` するインターフェースと基は絞れない（`I::{}` か全体） |
| 2.7 `--implement` | 上流 `text.txt` | **Exists**（`areka-emo-text` の 3 つ。点つきの修飾名で書く） |
| 2.8 全体テストで食い違いを赤 | `test-all.ps1` の `Step` | **Missing**: 段。`git diff --exit-code` は作業木の未コミットの直しも拾う（下の D-9） |
| 2.10 未使用の名前の警告 0 | — | **Missing**: 数え方（組み立ての形と的ごと） |
| 3.1〜3.2 非公開の mod | — | **Missing**（全 crate）。公開の口の振り分けは 2.7 |
| 3.3 `unnameable_types` deny | rustc 1.100.1 | **Constraint**: 既存の 14 か所（2.8）・`[workspace.lints]` が無く、各 crate の `Cargo.toml` に `[lints] workspace = true` が要る＝要件 10.1 と衝突 |
| 3.4 `pub mod bindings` の 0 を赤 | `log-capture-kit/tests/workspace_scan` の走査器 | **Missing**: 見張り（同じ置き場に足す形が自然） |
| 3.5 型の無いポインタで渡さない | — | **Missing**: 確かめ方（数えか見張り） |
| 4.1〜4.6 包む構造体・借りの受け口 | `as_interface` の実物・先進坑の 2 crate の実測 | **Missing**: 包む構造体の型と受け口（D-4）。`as_interface` の誤りは `cargo build` まで出ない見込み（R-6） |
| 4.7 参照の数の試験 | `IUnknown_Vtbl::AddRef/Release` が `pub` | **Missing**: 試験（OQ 3） |
| 4.8 取っ手・構造体 | `wintf` の `WindowHandle`（`#[repr(transparent)]` 相当） | **Exists**（取っ手）／**Missing**（`RECT` などの自前の型） |
| 4.9 placement・input・session の 0 | 前の spec の数え | **Exists**（0 を保つだけ） |
| 4.10 振り分けの一覧 | 2.7 の目安 | **Missing**: 一覧（設計の段） |
| 4.11 確保の檻を緑 | 2.4 の檻 | **Exists** |
| 5.1〜5.4 `Send`／`Sync` | 前の spec の 11 型（9.2 (5)） | **Unknown**: 0.101 で新しく `Send` が外れる型（COM でない欄・WinRT の非 agile の interop の型）。コンパイルで見つける |
| 5.5 COM の実装 | `UnderlineRecorder`（`Arc<Mutex<…>>`）・`Painter`（`Mutex`）・`GlyphRecorder`（`Mutex`）は済み | **Exists**（`_Impl` の戻りを `HRESULT` と出の引数へ書き換える行は `REWRITE_TABLE` に在る） |
| 6.1〜6.4 取っ手の作り直しと `.cast()` | 前の数え（wintf 1・ipc 1・client 1・host 1・session 1・`.cast` 0） | **Constraint**: minimal の `HWND` は裸のポインタの別名で、`HWND(…)` の字面が `式 as HWND` に変わる＝数えの正規表現を合わせ直す |
| 7.1〜7.2 無い定数 | `SYNCHRONIZE`・`INTERNET_SCHEME_HTTP(S)` はメタデータに在る | **Unknown**: 値の一致（R-3） |
| 7.3 旗の newtype | 2.5 の 21 | **Constraint**: 公開の口に出るのは wintf の 6 か所 |
| 7.4 変わった所の一覧 | `REWRITE_TABLE.md` | **Missing**: minimal・公開版の行 |
| 8.1 全体テスト緑 | `test-all.ps1` | **Constraint**: aarch64 の組み立ては今の機械が x64 だと回らない（R-8） |
| 8.3 実 GPU の画素の比べ | `wintf` の `readback.rs`（f16 の読み戻しの試験が在る）・`surface-compare`（PNG＝8 bit）・オフラインの書き出し（PNG） | **Missing**: f16／scRGB のまま 2 つの組み立ての出力を比べる仕掛け（OQ 4） |
| 8.6 1,000 行 | 上限の近くのファイルの一覧（brief） | **Constraint**: 生成物の扱い（D-7） |
| 8.7 公開する crate | `crates-io.ps1`（`--locked --offline`・10 MB） | **Constraint**: `wintf-winmsg-executor`・`dola` も minimal にすると `windows-core` を引く（`.sys()` なら `windows-link` だけ）。`dola` の束縛は `cfg(windows)` の下に置く |
| 9.1〜9.4 文書 | `cargo about`（`-License` の段）・`tech.md`・`structure.md` | **Missing**: 書き換え |
| 10.x ウェーブの約束 | — | **Constraint**: 3.3 の lint の置き方が `areka-parsers`・`areka-seriko` の `Cargo.toml` に触れうる |
| 11.x 進め方 | 2 分（冷えた `cargo check` 全体）の実測 | **Unknown**: 並行の組み立ての `target` の分け方（D-10） |

## 4. 公開版の minimal で「既定」の行が通るか（`REWRITE_TABLE.md`）

公開版では「既定」＝`--full`、「`.minimal()`」＝既定。表の行を 3 つに分ける。

**そのまま使える（minimal でも同じ形）**: 戻り値の無い COM メソッドの `.ok()`・out の引数の構造体・スライスの「ポインタ＋長さ」・`HWND` の `is_null`／`式 as HWND`／`Default`・`windows-numerics` の小文字の欄・`_Impl` の戻り値（`HRESULT` と出の引数・`--implement` のときの出力は形に関わらない見込み）・`#[implement]`／`#[interface]` の側・`HSTRING` の `display`／`to_string_lossy`・COM の `==`（`windows-core` の持ち物）・`.to_hresult()` の代わり・`Param<PCWSTR>` の `.param().abi().0`（COM のメソッドの引数）・継いだメソッド（基を名指す）・`BOOL` の `.as_bool()`。

**minimal で組めない「既定」だけの行**（書き換えの形を変える）:

| 行 | minimal での形 |
|---|---|
| 工場の自由関数 `DWriteCreateFactory`・`D2D1CreateFactory` | 生の `link!`。上流 `windows-text` と同じく呼ぶ所で `&<型>::IID` と `&mut Option<I> as *mut _ as *mut _` を渡して `.ok()`、または `REWRITE_TABLE` の「自由関数の包み」（`.minimal()` の行・手書き）。上流の readme は生成物と手書きを混ぜないよう言う |
| `CoInitializeEx(None, …)` | 第 1 引数は生のポインタ（`None` → `null`）。`as u32` の行に加えて要る |
| `CreateDispatcherQueueController(options)?.cast()` | 生の `link!`（out のポインタと `HRESULT`）。`?.cast()` の形は使えない |
| `HWND`（既定）の `Option<HWND>` を取る自由関数（`IsWindow(Some(h))` ほか） | `.minimal()` の行（`Some(h)` → `h`・`None` → `null_mut()`）を当てる。自由関数の数は出荷の本番で 143 記号・453 回（試験まで 190・1,285 回、先進坑の問い 9） |
| 自由関数の文字列の引数（`w!` を渡す所） | 「既定の形の自由関数は `Param<PCWSTR>`」は minimal では外れる。`*const u16` へ渡す形（R-2） |
| WinRT のクラス（`Compositor`＋`ICompositor` を並べる行・`q4-wuc` は既定で組んだ） | クラスはメソッドを持たず既定のインターフェースへ `Deref` するだけ。基のクラスのメソッド（`SpriteVisual` の `SetSize`・`SetBrush` は `ISpriteVisual` 側か `IVisual` 側か）は届かないものがある。wintf の WinRT の呼び出しは 17 か所（`SetOffset`・`SetSize`・`SetBrush`・`Children`・`SetClip`・`SetTransformMatrix`・`SetOpacity`・`SetRoot` ほか）、WinRT の名前空間を書くファイルは wintf 28・`areka-emo-text` 3 |
| 相互運用の口 `CreateGraphicsDevice`・`CreateDesktopWindowTarget` の `?.cast()` | COM のメソッドなので minimal でも同じ見込み（R-2 で確かめる） |
| `.implements([...])` の行 | 公開版は CLI の `--implement`（点つきの修飾名）。名を間違えると黙って `_Impl` が出ない挙動が今もあるかは R-2 |
| 共有の束縛の置き場（`bind-next`） | 採らない（brief の決まり） |

**指示書の旗**: `--flat`・`--minimal` は書けない（2.3）。

## 5. 実装の進め方の案

### 案 A: 今の crate を順に直す（道具なしで各 crate に生成の試験）
- 上流 readme の形: 各 crate の dev 依存に `windows-bindgen` を置き、`#[test] fn generate_bindings()` が `src/bindings.rs` を書く。全体テストの `cargo test --workspace` がそのまま食い違いを見張れる（`git status` で差を見る段は要る）。
- ✅ 道具の crate が要らない・`cargo test -p <crate>` で閉じる。❌ brief の【決まり】（道具の crate 1 つ・指示書の `.txt`）と違う・公開する crate の dev 依存に `windows-bindgen` が入る・試験が作業木を書き換える。

### 案 B: 新しい道具の crate と指示書を作り、全 crate を一気に書き換える
- brief の【決まり】どおり。道具と指示書（22 枚前後）を先に置き、各 crate を `REWRITE_TABLE` の minimal の行で書き換える。
- ✅ 決まりに合う・指示書が 1 か所に並ぶ・上流と同じ。❌ 最後まで workspace が組めない期間が長い（0.62 と 0.101 を混ぜないので、層の途中の crate は下の層が移るまで組めない）。

### 案 C: 混成（道具と見張りを先に置き、依存の順の層で並行に書き換え、最後に 0.62 を外す）
- 層 0: 道具の crate・指示書・見張りの手当て（1,000 行・同期の送信・`pub mod bindings` の見張り・`unnameable_types` の既存 14 か所）と、WinRT・自由関数の minimal の確かめ（先進坑の写しで 1 回）。
- 層 1: 葉（`wintf-winmsg-executor`・`dola`・`areka-shiori-*`・`areka-update`・`crash-report-kit`・`real-run-kit`・`areka-input`）。層 2: `wintf`（module ごとに分ける）。層 3: `areka-emo-*`。層 4: 本体・`areka-runtime`・`areka-placement`・`areka-session`・`areka-actor`・`crates/pilot`。層 5: 0.62 の撤去・`Cargo.lock`・文書・画素の比べ。
- 層ごとに `cargo check -p` で閉じる（上の層は workspace 依存の版を一斉に替えるまで組めないので、版の入れ替えを層 0 で行い、層 1 から下を順に緑へ戻す形になる）。
- ✅ 要件 11 の並行の刻みに合う・見張りの赤を先に潰せる・未知（WinRT）を最初に潰す。❌ 層 0 で workspace 全体が赤になり、層 4 まで全体テストが回らない。

## 6. 規模と危険

- **規模: XL**（2 週以上）。書き換えるファイルは 462（`crates/pilot` を除く）＋`crates/pilot` 16、`Cargo.toml` 22＋根、出荷の本番の参照 944 記号・5,496 回（試験まで 1,210 記号・11,828 回）。brief の 14〜18 タスクは、minimal の自由関数・WinRT の書き換えと見張りの手当てで上に寄る見込み。
- **危険: 中〜高**。型が合わなければコンパイルが止まるので黙った誤りは少ないが、① WinRT の minimal の形が未実測、② 生成物と見張りの衝突、③ `unnameable_types` の置き方と要件 10.1 の衝突、④ 公開版の `--implement` の名の誤りが黙って通る懸念、⑤ 画素の比べの仕掛けが無い。

## 7. OPEN QUESTIONS への材料

1. **道具の crate の名前**: 根の `members = ["crates/*"]` なので `crates/<名前>/` に置けば一員になる。今の道具の crate は `areka-impl-watch`・`areka-mcp-bridge`（`areka-`＋働き）、試験の部品は `*-kit`、単独の道具は `surface-compare`・`ukadoc-survey`（頭なし）。上流は `crates/tools/bindings` で名は `tool-bindings`（`publish = false`・依存は `windows-bindgen` だけ・`[lints] workspace = true`）。`areka-bindgen` は既存の名と重ならない（討議で上流と同じ `tool-bindings` に決めた＝areka 本体の部品でないことが名から分かる）（crates.io の名の確保は `publish = false` なら要らない）。`--etc` に渡す指示書の道は、上流と同じく根からの相対で書くと `cargo run -p <道具>` を根で回す前提になる。
2. **`crates/pilot`**: 一員で、`windows`・`windows-core` を直に引き、`.rs` 16 が `windows::`／`windows_core::` を書き、例 5 本が `test = true`＝書き換えないと完了の条件 A・C と全体テストを満たせない。`pilot-windows-rs-next` は別のワークスペースで全体テスト・`fmt` の外。`windows =` を書く `Cargo.toml` は 0 なので A の `Cargo.toml` の数えには当たらない。`.rs` の `windows::` の字面（23 ファイル）は A の数えで除く要がある。借りている `wintf`・`areka-emo-text` が 0.101 の crates.io 版へ移ると、git の rev の `windows-core` と型が合わず組めなくなる（そのとき自分の `Cargo.lock` の `windows` 0.62.2 は残る）。退役の案は `two-tunnel.md` の「隔離保全してよい」と矛盾しないが、着地済みの例 5 本の知見（テストを持つ）を消すことになる。
3. **参照の数の確かめ**: `windows-core` 0.101 の `IUnknown_Vtbl` の `AddRef`／`Release` は `pub` で数を返す。実の D2D のオブジェクトで「AddRef の戻り−1」を渡す前と後で読む形が組める（D2D は数を返すが、COM の約束では数は試験の目安）。代わりに、自前の `#[implement]` の COM（数を自分で持つ）を包む構造体・借りの受け口に通す形なら GPU も要らず決定論。本線に既存の試験は 0。
4. **画素の比べ**: 既存は `wintf` の `readback.rs`（`SurfaceImage`・f16 の読み戻しの試験が wintf・emo-present・emo-text に在る）・`surface-compare`（PNG＝8 bit で比べる開発の道具）・オフラインの書き出し（PNG）。f16／scRGB のまま「入れ替えの前（`main`）と後」を同じ機械で比べる仕掛けは無い。前後で同じ試験の実行体を組み、生のバイトを `target\` の下へ書き出して比べる形が要る（2 つの組み立てを要するので、`main` の側の書き出しは移行の前に取って置く必要がある＝着手の初めに 1 回）。先進坑の問い 7 の `vt-compare` は旧と新を 1 つの実行体で比べた（違う画素 0）が、公開版では取り直していない。
5. **公開の口の振り分け**: 粗い数は 2.7（wintf COM 38・COM でない 76・emo-text 5・11・ほか 0）。束縛を非公開にして `unnameable_types` を deny にすると、漏れた所がすべてコンパイルの誤りで出るので、一覧を機械で作れる（設計の段で 1 回組んで取る形）。旗の newtype が公開の口に出るのは wintf の 6 か所（2.5）。
6. **先進坑の「判定」の欄**: README の各問い（1〜10・刻み方の案・段階の移行・総合）に「判定: （開発者が下す）」が 13 か所在り、空のまま。README は 988 行（上限の近く）で、節を足すと 1,000 行を超える（別のファイルへ足す形が要る）。`REWRITE_TABLE.md` は 131 行。README の「公開の後の注意」の節が、公開版で確かめ直す所（束縛の形・`--implement` の名の形・版の番号）を既に挙げている。
7. **`windows_core::Result`／`Error` を公開の口に**: 2.6。`areka-session` 4・`wintf` 3＋`Result<T>` の短い書き方 35 ファイル・`areka-emo-atlas` 1。`Error` の API（`new`・`from_hresult`・`from_thread`・`code`）は 0.101 でも在る。`windows-core` は共通の crate なので、0.101 の 1 系列にそろえる限り crate をまたいで同じ型。brief の「共有の束縛の crate へ入れ替える」は今の決まりと合わず、入れ替え先が無い。`tech.md` 72 行の綴り（`windows::core::Result`）は `windows_core::Result` へ直す。
8. **旗の newtype**: 2.5 の 21（brief の 13 より多い・数え方の違い）。公開の口は wintf の `SET_WINDOW_POS_FLAGS`（2 欄＋1 関数）・`WINDOW_STYLE`／`WINDOW_EX_STYLE`（2 欄＋1 関数）。minimal の束縛は `CreateWindowExW` を `DWORD` で、`SetWindowPos` の旗を整数の別名で出す見込みで、自前の型にするなら wintf の公開の欄の型が変わる（`wintf` を使う crate の書き換えも伴う）。`WIN32_ERROR` は `windows_result` に在る。
9. **未使用の名前の警告**: `--dead-code` は `pub(crate)` にするので、使わない名前は `dead_code` の警告になる。全体テストに `-D warnings` も clippy の段も無い（警告は赤にならない）。試験だけが使う名前は試験でない組み立て（`cargo build`・`cargo check` の lib）で警告になり、i686 だけの名前は x64 で警告になる（bindgen は的の違いには `cfg_attr(…, allow(dead_code))` を出すが、`cfg(test)` には出さない）。「0 件」は組み立ての形（lib／lib の試験・x64／i686）ごとに数える必要がある。

## 8. 設計へ持ち越す決め（討議の議題の候補）

- **D-1 minimal の自由関数の書き方**: 呼ぶ所で生の `link!` を呼ぶ（上流 `windows-text` の形）か、crate ごとに手書きの包みの module を置く（先進坑 `q3-minimal`・生成物と混ぜない別のファイル）か。数は出荷の本番で 143 記号・453 回。
- **D-2 WinRT を minimal で組む形**: 基のクラスのメソッドへの届け方（`cast` か `Visual::from` か、インターフェースを直に持つか）。`--full` を WinRT だけに許す例外を作るかは要件 2.4 に触れる。
- **D-3 `.sys()` を許すか**: `wintf-winmsg-executor`・`dola`（公開する crate・Win32 の C の関数だけ）を `.sys()` にすると `windows-core` を引かずに済む（先進坑 `q1-winmsg`）。要件 2.4 は全部 minimal。
- **D-4 包む構造体と借りの受け口の置き場と名前**: 包む構造体を持つ crate（作る側の `wintf` か）・`as_interface` の総称の出口の形・要件 4.7 の試験の形（実の D2D か自前の COM か）。
- **D-5 `unnameable_types` の置き方**: workspace の `[lints]`（全 crate の `Cargo.toml` に 1 行＝`areka-parsers`・`areka-seriko` にも触れる）か、束縛を持つ crate だけの `[lints]` か、各 crate の根の `#![deny(unnameable_types)]` か。既存の 14 か所（束縛を持つ crate の中は 12）の直し方。
- **D-6 生成物と見張り**: 1,000 行の見張りの例外表に `bindings.rs` を 1 件ずつ足すか、走査器が生成物（名と頭の印）を除くか。同期の送信の見張りも生成物を除くか。除く形は「例外が暗黙に増えない」規律（`file_length_guard_test.rs` の頭）と合わせる。
- **D-7 `--implement` と `--filter` の絞り**: 実装するインターフェースと基は `I::{}` か全体で選ぶ（上流の制約）。要件 2.6 の「メソッドまで絞る」の例外として書く。
- **D-8 試験だけ・的だけが使う名前**: 束縛に入れて `dead_code` を許すか、試験側で別の束縛を持つか（要件 2.10・OQ 9）。
- **D-9 束縛の食い違いの見張りの形**: 道具を回して `git diff --exit-code -- '**/bindings.rs'`（未コミットの直しも拾う）か、一時の置き場へ出してバイトで比べるか。`cargo fmt --check` が `bindings.rs` を読むので、道具の出力が `rustfmt` と同じ整形であることも要る（根に `rustfmt.toml` は無い）。
- **D-10 並行の組み立ての置き場**: 冷えた `cargo check --workspace --all-targets -j 8` は別の置き場で 2 分 00 秒。実装係ごとに `CARGO_TARGET_DIR` を `target\` の下で分けると取り合いは消えるが、置き場の数だけ冷えた組み立てと容量が要る。
- **D-11 `crates/pilot` の扱い**（OQ 2）と、`pilot-windows-rs-next` を完了の条件 A の数えから除く書き方。
- **D-12 旗の newtype の行き先**（OQ 8）: wintf の公開の欄の型（`SET_WINDOW_POS_FLAGS`・`WINDOW_STYLE`・`WINDOW_EX_STYLE`）を自前の型にするか整数にするか。`command.rs`（945 行）が伸びるなら分ける。
- **D-13 画素の比べの仕掛け**（OQ 4）: 前（`main`）の出力をいつ取り、どこに置くか（`target\` の下）。
- **D-2・D-3 の前提（要件の討議で追記）**: 束縛の形は brief の【決まり】どおり全部 minimal（`--full`・`.sys()` を例外として許さない）を前提に設計する。R-2 の写しで WinRT か自由関数が minimal で組めないと分かったときは、例外を設計で決めずに開発者へ戻す。
- **D-14 生成物を見張りから外す形**（議題 10 の確定の後）: 見張りの走査器が生成物を見分ける印（ファイル名 `bindings.rs` と生成の頭の行の両方）と、例外が黙って増えない仕組み（除いた数を逐語で持つ・数が合わなければ赤）。

## 9. 調べが要るもの（Research Needed）

- **R-1** brief が引く上流 master `446e9e3f6f` の `crates/tools/bindings` の指示書が公開版の旗（`--flat`・`--minimal` なし）に直っているか。手元は `5e4714e` まで。
- **R-2** 公開版 0.101.0 の minimal で、`REWRITE_TABLE` の「既定」だけの行（4 節の表）を写しで組む: 工場の自由関数・`CoInitializeEx`・`CreateDispatcherQueueController`・WinRT のクラスのメソッド（`SpriteVisual` の `SetSize`・`SetBrush`・`ContainerVisual` の `Children`）・相互運用の口・`--implement` の名を誤ったときに黙るか。
- **R-3** `SYNCHRONIZE`・`INTERNET_SCHEME_HTTP(S)` を束縛で出して、0.62 の `THREAD_SYNCHRONIZE`（0x0010_0000）・`PROCESS_SYNCHRONIZE`・`WINHTTP_INTERNET_SCHEME_HTTP(S)` と同じ値か。
- **R-4** 0.101 で新しく `Send`／`Sync` が外れる型の全数（COM でない欄・WinRT の非 agile の型）。組んで出た誤りから取る。
- **R-5** `log-capture-kit` のほかの見張りの字面が生成物に当たらないか（全部を `bindings.rs` に当てて確かめる）。
- **R-6** `as_interface` の IID の不一致が `cargo check` で止まらず `cargo build`（単相化）で止まるか。並行の確かめが `check` だけだと見落とす。
- **R-7** `unnameable_types` の i686 の helper の組み立てでの当たり（x64 だけ数えた）。
- **R-8** aarch64 の組み立て（要件 8.1）を全体テストのどの段で確かめるか。今の `test-all.ps1` は x64 の機械では aarch64 を組まない。
- **R-9** `crates-io.ps1` の `cargo package --locked --offline` が、`bindings.rs` を含む `wintf` の包みの大きさ（10 MB）に収まるか。

## 10. 設計の段の調べ（2026-12-08）

設計の生成の前に、R-2・R-3・R-6 を公開版 `windows-bindgen` 0.101.0（手元の置き場・オフライン）の写しで確かめ、要件 4.10 の一覧の材料を rustdoc の JSON で取った。写しはワークスペースの外（`target\wrm-probe\`・`gen` が道具、`use` が束縛を読む crate）に置き、リポジトリには入れていない。各回の組み立ては 1 分以内。

### 10.1 写しの中身

- 道具（`gen`）: `windows_bindgen::bindgen(["--etc", "a.txt"])` と `b.txt` の 2 行。指示書 `a.txt` は `--dead-code`・`--implement`（3 つ）・`--filter`（`D2D1CreateFactory`・`DWriteCreateFactory`・`CoInitializeEx`・`CreateDispatcherQueueController`・`IsWindow`・`SendMessageW`・`OpenThread`・`WaitForSingleObject`・`Windows.UI.Composition.Compositor::CreateInstance`・`ICompositor::{CreateSpriteVisual, CreateContainerVisual}`・`IVisual::{Offset, Size}`・`ISpriteVisual::Brush`・`IContainerVisual::Children`・`IVisualCollection::InsertAtTop`・`SpriteVisual`・`ContainerVisual`・`ICompositorInterop::CreateGraphicsDevice`・`ICompositorDesktopInterop::CreateDesktopWindowTarget`・`ID2D1RenderTarget::{BeginDraw, EndDraw}`・定数）。`b.txt` は `IDWriteTextLayout::{}`・`IDWriteTextFormat::{}` の別の束縛（crate をまたぐ読み替えの代わり）。`a.txt` の束縛は 2,921 行。
- 使う側（`use`）: `windows-core`・`windows-numerics` の `=0.101.0` だけに依存。`#[expect(non_snake_case, non_camel_case_types, non_upper_case_globals, …, dead_code)] mod bind_a;`。

### 10.2 R-2 の結果（minimal で組めるか）

| 書き換え | 結果 |
|---|---|
| 工場の自由関数 `D2D1CreateFactory`・`DWriteCreateFactory` | 組める。生の `link!`（`riid: *const IID`・出のポインタ・`HRESULT`）。`let mut f: Option<ID2D1Factory1> = None; D2D1CreateFactory(…, &ID2D1Factory1::IID, null(), &mut f as *mut _ as *mut _).ok()?` |
| `CoInitializeEx` | 組める。`CoInitializeEx(null_mut(), COINIT_APARTMENTTHREADED as u32).ok()?`（第 1 引数は `LPVOID`・第 2 は `DWORD`） |
| `CreateDispatcherQueueController` | 組める。`(options: DispatcherQueueOptions, *mut *mut c_void) -> HRESULT`。出は `Option<I>` を `as *mut _ as *mut _` で渡す |
| `Option<HWND>` を取る自由関数 | `HWND` は `*mut HWND__` の別名。`IsWindow(hwnd)` は `BOOL` を返す（`.as_bool()`） |
| `Compositor::new()` | `Compositor::CreateInstance` を指示書に書くと `pub(crate) fn new()` が出る |
| WinRT のクラスの自分のメソッド | クラスは既定のインターフェースへ `Deref` する。`SpriteVisual` → `ISpriteVisual::SetBrush`、`ContainerVisual` → `IContainerVisual::Children`、`Compositor` → `ICompositor::CreateSpriteVisual` は組める |
| WinRT の基のクラスのメソッド（`SpriteVisual` の `SetOffset`・`SetSize` は `IVisual` 側） | **クラスからは呼べない**（`E0599: no method named SetOffset found for &SpriteVisual`）。`sprite.cast::<IVisual>()?`（QueryInterface）で取ったインターフェースからは組める。`Visual::from(&sprite)` は無い（`E0308`）。上流の文書の「Minimal bindings require casting to the interface that owns an inherited method」どおり |
| 引数が基のクラスの WinRT のメソッド（`InsertAtTop(P0: Param<Visual>)`） | `&SpriteVisual` をそのまま渡せる（`required_hierarchy!`） |
| 相互運用の口 `CreateGraphicsDevice`・`CreateDesktopWindowTarget` | COM のメソッドとして組める（`unsafe fn`・`Result<I…>` を返す）。`CreateDesktopWindowTarget(hwnd: HWND, istopmost: bool)` |
| `--implement` の名 | 点つきの修飾名は **`Windows.Win32.IDWriteTextRenderer1`**（同梱のメタデータは Win32 を `Windows.Win32` 1 つの名前空間に持つ）。`Windows.Win32.Graphics.DirectWrite.IDWriteTextRenderer1` と書くと**誤りにならず黙って `_Impl` を出さない**（vtable の欄が `usize` になる）。正しい名で `IDWritePixelSnapping_Impl`・`IDWriteTextRenderer_Impl`・`IDWriteTextRenderer1_Impl` が出た |
| `--filter` の名の誤り | メタデータに無い名（例: 0.62 の旗の包み型 `WINDOW_STYLE`）は `type or namespace not found` で生成が止まる |
| 生成物の整形 | 道具が `rustfmt` を呼ぶ（改行は既定で LF） |

- 結論: 自由関数・WinRT・相互運用の口はすべて minimal で組める。`--full` の例外は要らない。WinRT の基のクラスのメソッドは、基のインターフェース（`IVisual` ほか）を `.cast()` で取って呼ぶか、作ったときに基のインターフェースも持つ形になる（どちらも crate の中の話で、要件 4.6 の受け渡しには当たらない）。

### 10.3 R-3 の結果（定数の値）

| 0.62 の名（型・値） | 0.101 の束縛（型・値） |
|---|---|
| `THREAD_SYNCHRONIZE`（`THREAD_ACCESS_RIGHTS(1048576u32)`） | `SYNCHRONIZE: i32 = 1048576` |
| `PROCESS_SYNCHRONIZE`（`PROCESS_ACCESS_RIGHTS(1048576u32)`） | `SYNCHRONIZE: i32 = 1048576` |
| `WINHTTP_INTERNET_SCHEME_HTTP`（`WINHTTP_INTERNET_SCHEME(1i32)`） | `INTERNET_SCHEME_HTTP: i32 = 1` |
| `WINHTTP_INTERNET_SCHEME_HTTPS`（`WINHTTP_INTERNET_SCHEME(2i32)`） | `INTERNET_SCHEME_HTTPS: i32 = 2` |

- 値は同じ。型は変わる（`SYNCHRONIZE`・`THREAD_QUERY_LIMITED_INFORMATION` は `i32`、`OpenThread` の権限の引数は `DWORD`＝`u32`）ので、使う所で `as u32` が要る。`WS_POPUP` は `u32`、`SWP_NOMOVE` は `i32` と、旗の定数の型も揃っていない。

### 10.4 R-6 の結果（`as_interface` の IID の不一致）

- 別の束縛の `IDWriteTextFormat` から `IDWriteTextLayout` へ `as_interface` すると、`cargo check` は通り、`cargo build` で止まる（`E0080: evaluation panicked: T must be a COM interface with the same IID`・単相化のとき）。並行の確かめを `cargo check` だけにすると見落とす。`cargo build`／`cargo test --no-run` を含める必要がある。

### 10.5 `unnameable_types` と生成した束縛（要件 3.3）

- crate の根に `#![deny(unnameable_types)]` を置くと、**生成した束縛そのものが 63 か所で誤りになる**（使う側の公開の関数に束縛の型が無くても）。当たるのは vtable の構造体（`ID2D1Factory1_Vtbl` ほか・Win32 だけの `b.txt` の束縛でも 2）・WinRT のクラス（`Compositor`・`SpriteVisual`・`Visual` ほか）・普通の構造体（`DWRITE_GLYPH_RUN`・`HWND__` ほか）。公開の trait（`windows_core::Interface` ほか）の impl の関連型から届くため。
- 束縛の module に `#[allow(unnameable_types)]` を付けると組めるが、公開の関数が束縛の型を返しても**何も出ない**（誤りは型の定義の所で出るので、module の allow で消える）。
- allow を付けずに数を比べても、`define_interface!`（`windows_core` のマクロ）で作る COM のインターフェース（`IDWriteTextFormat` ほか）を公開の関数が返したとき、**当たりは増えない**（61 → 61）。外のマクロが作った型には lint が出ない。普通の構造体（`DispatcherQueueOptions`）を返したときだけ 1 増えた。
- つまり `unnameable_types` の deny では、束縛の COM のインターフェースが公開の口に出ることを止められない。要件 3.3 が前提にした確かめ（手書きの型）は、生成した束縛には当てはまらない。

### 10.6 公開の口の束縛の型（要件 4.10 の材料・rustdoc の JSON）

- 方法: `cargo +nightly rustdoc -p <crate> --lib -- -Z unstable-options --output-format json`（`CARGO_TARGET_DIR=target\design-probe-rustdoc`・12 crate で 224 秒）を、crate の根から公開で届く項（関数・メソッド・欄・定数・型の別名・`pub use`・公開の型の trait の impl）を歩いて、`windows` の型を拾った。10.5 のとおりコンパイルの誤りでは COM の漏れが出ないので、要件 4.10 の「コンパイルの誤りから機械で取る」の代わりにこの形で取った。
- 数（項と型の組・COM の中の WinRT・型の数）:

| crate | COM | 取っ手 | 構造体 | 旗・列挙 | 共通の crate |
|---|---|---|---|---|---|
| `wintf` | 85（WinRT を含む・35 型） | 43（`HWND` 33・`HCURSOR` 6・`HMONITOR` 2・`HMODULE` 1・`HANDLE` 1） | 46（`RECT` 11・`D2D1_COLOR_F` 9・`D2D_RECT_F` 8 ほか 14 型） | 40（24 型） | 98 |
| `areka-emo-text` | 6（3 型） | 0 | 0 | 9（7 型・`DWRITE_FONT_WEIGHT` ほか） | 0 |
| `areka-emo-present` | 2（`ID2D1DeviceContext`・`ID2D1Image`） | 0 | 0 | 0 | 1 |
| `areka-runtime` | 0 | 1（`ShellCursorAssets::cursor_for` が `HCURSOR` を返す） | 0 | 0 | 1 |
| `areka-placement` | 0 | 0 | 1（`wintf` の trait `MonitorBounds` の impl が `RECT` を返す） | 0 | 1 |
| `areka-emo-atlas`・`areka-session` | 0 | 0 | 0 | 0 | 1・6 |
| `areka-shiori-host-ipc`・`wintf-winmsg-executor`・`areka-input`・`areka-update`・`dola` | 0 | 0 | 0 | 0 | 0 |

- 振り分けの規則に収まらない形: `wintf` の公開の拡張の trait 12（`D2D1DeviceContextExt`・`DWriteFactoryExt`・`WICImagingFactoryExt`・`CompositorInteropExt` ほか）が `windows` の COM の型そのものに impl されている。`wintf` の型と `RECT`・`POINT`・`SIZE`・`D2D_RECT_F`・`D2D_SIZE_F` の `From` の impl、`wintf::numerics::D2D_RECT_F` の `pub use`。`HWND` でない取っ手（`HCURSOR`・`HMONITOR`・`HMODULE`・`HANDLE`）は要件 4.10 の規則（窓の取っ手は取っ手の包み型）の外。`areka-runtime`（`HCURSOR`）と `areka-placement`（`RECT`）は要件 4.10 の crate の並びに無い。
- 1 つずつの一覧（全項）は rustdoc の JSON と走査のスクリプトから再現できる（`target\design-probe-rustdoc\doc\*.json`・スクリプトは標準ライブラリだけの python）。

### 10.7 設計を止めた理由

- 10.5 は設計の選び方で埋まらない、要件どうしの食い違いである。要件 3.3 は「束縛を持つ crate で `unnameable_types` を deny にし、非公開の module の型が公開の署名から届いたらコンパイルを失敗させる」と仕組みと結果の両方を決めているが、要件 2.3〜2.5（minimal・`--dead-code` の生成物を手を入れずにコミットする）の下では、deny は生成物そのものを赤にし、生成物を allow で外すと COM の漏れも外れる。COM のインターフェースはそもそも lint の外にある。要件 4.10 の一覧の取り方（コンパイルの誤りから）も同じ前提に立つ。
- 要件の討議で 3.3（と 4.10 の取り方）を決め直してから設計へ戻る。決め直しの案は STATUS の報告に挙げた。
- **決め直しの結果**: 要件の討議で、3.3 を「束縛を持つ crate の公開の口を rustdoc の JSON で歩く見張り（全体テストで毎回）」に、4.10 を「束縛の型が公開の口に出る crate すべて・窓でない取っ手も自前の包み型・一覧は同じ走査で取る」に改めた。これで D-5・R-7 と 2.8 の既存の 14 か所の直しは要らなくなった。

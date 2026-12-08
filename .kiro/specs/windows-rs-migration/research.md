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

## 11. 設計の段の調べ（2026-12-08・決め直しの後）

- 発見の種別: 既存のシステムの全面の書き換え（拡張）。外の調べ（公開版の作法・minimal の形）は 2.3・10 で済んでいるので、ここでは設計の決めに要る所だけを手元の写し（`target\wrm-probe\`）と rustdoc の JSON（`target\design-probe-rustdoc\`）で確かめた。各回 1 分以内。
- 使ったスキルと指針: `kiro-spec-design` の規則（設計の原則・light の発見・総合・設計の関門）。境界を先に書き、未知は仮定として明示した。

### 11.1 rustdoc の JSON での束縛の型の見え方（要件 3.3 の見張りの形）

写しの `use` crate（非公開の `mod bind_a;`・`mod bind_b;`）に公開の関数を足し、`cargo +nightly rustdoc --lib -- -Z unstable-options --output-format json`（format_version 61・19 秒）で読んだ。

| 公開の口に置いたもの | JSON での見え方 |
|---|---|
| 束縛の COM を返す（`-> IDWriteTextFormat`） | `resolved_path` の `id` が `paths` に `["probe_use","bind_a","IDWriteTextFormat"]`（crate_id 0）で載り、`index` にも載る（`span.filename` が `src\bind_a.rs`） |
| 束縛の構造体を返す・公開の欄に置く | 同じ（`DispatcherQueueOptions`・`Option<bind_b::IDWriteTextFormat>`） |
| 取っ手 `HWND`（`*mut HWND__` の別名） | 別名は解かれ、`raw_pointer` の中の `resolved_path` `HWND__`（`bind_a` の項）として見える |
| `pub use bind_a::SYNCHRONIZE` | 公開の定数として `index` に載り、`span.filename` が `src\bind_a.rs` |
| 整数の別名の列挙・旗（`DWRITE_FACTORY_TYPE`＝`i32`） | 別名は解かれ `primitive: i32` になる（束縛の型として見えない） |
| `HANDLE`（`*mut c_void` の別名） | `raw_pointer` の `c_void` になる |
| `T: Interface` の総称・`windows_core::Result` | 束縛の項に当たらない（`windows_result::Result` は crate_id が別） |

- 結論: 「crate の根から公開で届く項を歩き、型の中の `resolved_path` の `id` が自分の crate の `bindings` の module の項（`paths` の道の 2 つ目が `bindings`、または `index` の `span.filename` が `src\bindings.rs`）に当たれば漏れ」と判定できる。`--document-private-items` は要らない。
- 漏れた束縛の項そのものも `index` に載るので、`index` を総なめにすると束縛の中の自分の参照で誤って当たる。歩きは根からに限る（10.6 の走査と同じ）。
- 見えないもの: 整数の別名（列挙・旗）と `*mut c_void` の別名（`HANDLE`）。前者は型の上では整数で、crate の間の型の取り違えを起こさない。後者は要件 3.5（COM を型の無いポインタで渡さない）の見張りとして、公開の口の `*mut/*const c_void` を許可表と突き合わせて拾う。


- 実装で分かった補い: 総称の引数に非公開の項（束縛の型）を名指す trait の impl は、rustdoc が既定で JSON から落とす。見張りは `--document-private-items` で回し、歩きを根からの公開の項に限ることで公開の口だけを見る（自分の crate の trait の impl は trait が公開の口に在るときだけ）。
### 11.2 生成物の整形と出力先

- 公開版の道具は `rustfmt --edition 2024 --config newline_style=Unix` を呼ぶ（`format.rs`）。写しの束縛は `rustfmt --check --edition 2024` が差なし（終了コード 0）＝`cargo fmt --check` の段は生成物で赤にならない。根の `.gitattributes` は `* text=auto eol=lf` なので、取り出しも LF で、生成物とバイトで比べられる。
- `--out` は 1 回しか書けない（`exactly one --out is required`・`cli.rs`）。指示書が `--out` を持つと引数で出力先を差し替えられないので、食い違いの確かめ（要件 2.8）は「指示書の `--out` の行を一時の置き場へ写し替えた指示書を作って回し、出来た物を作業木の束縛とバイトで比べる」形にする。
- 公開版の minimal の束縛には「生成した」と書く頭の行が無い（`windows-text` 0.101.0 の `bindings.rs` の 1 行目は `windows_core::link!`）。生成物の見分け（要件 8.6・D-14）は頭の行でなく、道具の指示書の `--out` が名指す道の一覧で行う。

### 11.3 crate の依存の順（`cargo metadata --no-deps`）

`windows`／`windows-core`／`windows-numerics` を依存に書く 22 の package の、workspace の中の依存（通常＋試験）から取った層。

| 層 | crate | 先に要るもの（workspace の中・`windows` を使うもの） |
|---|---|---|
| 葉 | `wintf-winmsg-executor`・`dola`・`areka-shiori-host-ipc`・`areka-shiori-testdll`・`-loadu`・`-v4`・`areka-update`・`crash-report-kit`・`real-run-kit`・`areka-emo-atlas` | なし |
| 葉の上 | `areka-actor`（試験だけ）・`areka-shiori-host`・`areka-shiori-client` | executor・ipc・testdll-v4・host（client の試験） |
| `wintf` | `wintf` | executor・dola・crash-report-kit（試験） |
| 文字と描画 | `areka-emo-present` → `areka-emo-text`・`areka-placement`・`pilot` | wintf・actor・atlas（present を先に） |
| 本体と残り | `areka-runtime` → `areka-input` → `areka-session` → `areka` | 下の全部（鎖） |

- 本体と残りは依存が鎖なので、組み立ての確かめは順になる。書き換え（ファイルの編集）は層の中で並行にでき、確かめを順に回す。

### 11.4 試験と例が使う Windows の API

`windows::`／`windows_core::`／`windows_numerics::` を書く試験（`tests/`）と例（`examples/`）のファイル: `wintf` 試験 31・例 7、本体 試験 6・例 2、`areka-emo-text` 試験 4・例 2、`areka-shiori-client` 試験 2、`areka-actor` 試験 1、`areka-placement` 例 1、`areka-runtime` 例 1、`crates/pilot` 例 40（`pilot-windows-rs-next` を含む数）。統合の試験と例は lib の非公開の束縛を読めないので、crate ごとに試験の側の束縛が要る。

### 11.5 公開の口の 1 つずつの一覧（要件 4.10）

10.6 の rustdoc の JSON（入れ替えの前・0.62）の走査の結果に、設計の振り分けの規則（設計 5.3）を当てた一覧。束縛の型 1 つと行き先 1 つの組ごとに 1 行。`areka-runtime`（`ShellCursorAssets::cursor_for` が `HCURSOR` を返す → 取っ手の包み型 `CursorHandle`）と `areka-placement`（`wintf` の trait `MonitorBounds` の impl が `RECT` を返す → 自前の型 `RectI`）の 2 項は表の外に置く。項の数は 233（`wintf` 214・`areka-emo-text` 15・`areka-emo-present` 2・`areka-runtime` 1・`areka-placement` 1）。行き先ごとの数: 閉じる（拡張の trait）54・包む構造体 48・取っ手の包み型 43・値（整数）29・自前の型 20・借りの受け口 13・閉じる（変換は crate の中）10・自前の旗の型 10・値（isize／usize）6。

| crate | 束縛の型 | 行き先 | 数 | 項（crate の根からの道） |
|---|---|---|---|---|
| wintf | `ID2D1CommandList` | 閉じる（拡張の trait） | 1 | `impl D2D1CommandListExt for ID2D1CommandList` |
| wintf | `ID2D1CommandList` | 包む構造体 D2D1CommandList | 7 | `ecs::GraphicsCommandList::command_list`・`ecs::GraphicsCommandList::new`・`ecs::visual::DrawItem.command_list`・`ecs::visual::VisualDrawContent.command_list`・`ecs::visual::VisualDrawContent::new`・`ecs::visual::VisualDrawContent::new_blend`・`ecs::visual::VisualDrawContent::new_ex` |
| wintf | `ID2D1DeviceContext` | 閉じる（拡張の trait） | 2 | `impl D2D1DeviceContextExt for ID2D1DeviceContext`・`com::d2d::D2D1DeviceExt::create_device_context` |
| wintf | `ID2D1DeviceContext` | 包む構造体 D2D1DeviceContext | 1 | `ecs::GraphicsCore::device_context` |
| wintf | `ID2D1DeviceContext` | 借りの受け口 | 3 | `ecs::color::prepare_dc`・`ecs::color_effects::degamma_image`・`ecs::color_effects::regamma_image` |
| wintf | `ID2D1Device` | 閉じる（拡張の trait） | 2 | `impl D2D1DeviceExt for ID2D1Device`・`com::wuc::CompositorInteropExt::create_graphics_device` |
| wintf | `ID2D1Device` | 包む構造体 D2D1Device | 2 | `ecs::GraphicsCore::d2d_device`・`ecs::warp_d2d_device` |
| wintf | `ID2D1Device` | 借りの受け口 | 2 | `ecs::WucGraphicsResource::new`・`ecs::render_tree_offscreen` |
| wintf | `IDWriteTextLayout` | 閉じる（拡張の trait） | 3 | `impl DWriteTextLayoutExt for IDWriteTextLayout`・`com::d2d::D2D1DeviceContextExt::draw_text_layout`・`com::dwrite::DWriteFactoryExt::create_text_layout` |
| wintf | `IDWriteTextLayout` | 包む構造体 DWriteTextLayout | 2 | `ecs::widget::text::typewriter::TypewriterLayoutCache::new`・`ecs::widget::text::typewriter::TypewriterLayoutCache::text_layout` |
| wintf | `IWICBitmapSource` | 閉じる（拡張の trait） | 2 | `impl WICBitmapSourceExt for IWICBitmapSource`・`com::wic::WICFormatConverterExt::init` |
| wintf | `IWICBitmapSource` | 包む構造体 WICBitmapSource | 3 | `com::wic::load_bitmap_source`・`ecs::widget::bitmap_source::BitmapSourceResource::new`・`ecs::widget::bitmap_source::BitmapSourceResource::source` |
| wintf | `Visual` | 包む構造体 Visual | 5 | `ecs::VisualGraphics::new`・`ecs::VisualGraphics::new_with_parent`・`ecs::VisualGraphics::parent_visual`・`ecs::VisualGraphics::set_parent_visual`・`ecs::VisualGraphics::visual` |
| wintf | `IWICImagingFactory2` | 閉じる（拡張の trait） | 1 | `impl WICImagingFactoryExt for IWICImagingFactory2` |
| wintf | `IWICImagingFactory2` | 借りの受け口 | 1 | `com::wic::load_bitmap_source` |
| wintf | `IWICImagingFactory2` | 包む構造体 WICImagingFactory2 | 2 | `com::wic::wic_factory`・`ecs::widget::bitmap_source::WicCore::factory` |
| wintf | `ID2D1Brush` | 閉じる（拡張の trait） | 3 | `com::d2d::D2D1DeviceContextExt::draw_text_layout`・`com::d2d::D2D1DeviceContextExt::fill_ellipse`・`com::d2d::D2D1DeviceContextExt::fill_rectangle` |
| wintf | `IDWriteFactory2` | 閉じる（拡張の trait） | 1 | `impl DWriteFactoryExt for IDWriteFactory2` |
| wintf | `IDWriteFactory2` | 包む構造体 DWriteFactory2 | 2 | `com::dwrite::dwrite_create_factory`・`ecs::GraphicsCore::dwrite_factory` |
| wintf | `DesktopWindowTarget` | 閉じる（拡張の trait） | 1 | `com::wuc::CompositorDesktopInteropExt::create_desktop_window_target` |
| wintf | `DesktopWindowTarget` | 包む構造体 DesktopWindowTarget | 2 | `ecs::WindowGraphics::get_target`・`ecs::WindowGraphics::new` |
| wintf | `CompositionDrawingSurface` | 包む構造体 CompositionDrawingSurface | 3 | `ecs::SurfaceGraphics::new`・`ecs::SurfaceGraphics::set_surface`・`ecs::SurfaceGraphics::surface` |
| wintf | `CompositionSurfaceBrush` | 包む構造体 CompositionSurfaceBrush | 3 | `ecs::SurfaceGraphics::brush`・`ecs::SurfaceGraphics::new`・`ecs::SurfaceGraphics::set_surface` |
| wintf | `ID3D11Device` | 包む構造体 D3D11Device | 2 | `com::d3d11::d3d11_create_device`・`ecs::GraphicsCore::d3d` |
| wintf | `IDWriteTextFormat` | 閉じる（拡張の trait） | 2 | `com::dwrite::DWriteFactoryExt::create_text_format`・`com::dwrite::DWriteFactoryExt::create_text_layout` |
| wintf | `IWICBitmapDecoder` | 閉じる（拡張の trait） | 2 | `impl WICBitmapDecoderExt for IWICBitmapDecoder`・`com::wic::WICImagingFactoryExt::create_decoder_from_filename` |
| wintf | `IWICFormatConverter` | 閉じる（拡張の trait） | 2 | `impl WICFormatConverterExt for IWICFormatConverter`・`com::wic::WICImagingFactoryExt::create_format_converter` |
| wintf | `CompositionGraphicsDevice` | 閉じる（拡張の trait） | 1 | `com::wuc::CompositorInteropExt::create_graphics_device` |
| wintf | `CompositionGraphicsDevice` | 包む構造体 CompositionGraphicsDevice | 1 | `ecs::WucGraphicsResource::graphics_device` |
| wintf | `ID2D1Bitmap1` | 包む構造体 D2D1Bitmap1 | 2 | `ecs::widget::bitmap_source::BitmapSourceGraphics::bitmap`・`ecs::widget::bitmap_source::BitmapSourceGraphics::set_bitmap` |
| wintf | `ID2D1Image` | 包む構造体 D2D1Image | 2 | `ecs::color_effects::degamma_image`・`ecs::color_effects::regamma_image` |
| wintf | `ID2D1Geometry` | 包む構造体 D2D1Geometry | 2 | `ecs::ClipShape::Geometry.0`・`ecs::visual::ClipGeometry.geometry` |
| wintf | `ID2D1SolidColorBrush` | 閉じる（拡張の trait） | 1 | `com::d2d::D2D1DeviceContextExt::create_solid_color_brush` |
| wintf | `ID2D1Bitmap` | 閉じる（拡張の trait） | 1 | `com::d2d::D2D1DeviceContextExt::draw_bitmap` |
| wintf | `ID3D11DeviceContext` | 包む構造体 D3D11DeviceContext | 1 | `com::d3d11::d3d11_create_device` |
| wintf | `IDXGIAdapter` | 借りの受け口 | 1 | `com::d3d11::d3d11_create_device` |
| wintf | `IDWriteFontCollection` | 閉じる（拡張の trait） | 1 | `com::dwrite::DWriteFactoryExt::create_text_format` |
| wintf | `IWICBitmapFrameDecode` | 閉じる（拡張の trait） | 1 | `com::wic::WICBitmapDecoderExt::frame` |
| wintf | `IWICPalette` | 閉じる（拡張の trait） | 1 | `com::wic::WICFormatConverterExt::init` |
| wintf | `ICompositorInterop` | 閉じる（拡張の trait） | 1 | `impl CompositorInteropExt for ICompositorInterop` |
| wintf | `ICompositorDesktopInterop` | 閉じる（拡張の trait） | 1 | `impl CompositorDesktopInteropExt for ICompositorDesktopInterop` |
| wintf | `ID2D1DeviceContext3` | 閉じる（拡張の trait） | 1 | `com::wuc::DrawingSurfaceInteropExt::begin_draw` |
| wintf | `ICompositionDrawingSurfaceInterop` | 閉じる（拡張の trait） | 1 | `impl DrawingSurfaceInteropExt for ICompositionDrawingSurfaceInterop` |
| wintf | `DispatcherQueueController` | 包む構造体 DispatcherQueueController | 1 | `com::wuc::create_dispatcher_queue_controller` |
| wintf | `Compositor` | 包む構造体 Compositor | 1 | `ecs::WucGraphicsResource::compositor` |
| wintf | `ID2D1Factory` | 包む構造体 D2D1Factory | 1 | `ecs::GraphicsCore::d2d_factory` |
| wintf | `IDXGIDevice4` | 包む構造体 DXGIDevice4 | 1 | `ecs::GraphicsCore::dxgi` |
| wintf | `HWND` | 取っ手の包み型 WindowHandle | 32 | `apply_click_through`・`apply_layered_companion`・`com::display_info::watch_advanced_color`・`ecs::OutputProbe.0`・`ecs::clickthrough::ClickThroughRegistryHandle::register`・`ecs::cursor::answer::forget_last_shown`・`ecs::cursor::answer::last_shown`・`ecs::cursor::answer::on_set_cursor`・`ecs::cursor::answer::push_allowed`・`ecs::drag::DragState::Dragging.hwnd`・`ecs::drag::WindowDragContext.hwnd`・`ecs::drag::end_dragging_on_release`・`ecs::drag::start_preparing`・`ecs::window::CrossOwnerLink.owned_hwnd`・`ecs::window::CrossOwnerLink.owner_hwnd`・`ecs::window::ExpectedOrder.above`・`ecs::window::ExpectedOrder.below`・`ecs::window::OwnerEstablishFailed.owned_hwnd`・`ecs::window::OwnerEstablishFailed.owner_hwnd`・`ecs::window::OwnerLink.owner_hwnd`・`ecs::window::SetWindowPosCommand.hwnd`・`ecs::window::SetWindowPosCommand.hwnd_insert_after`・`ecs::window::SetWindowPosCommand::new`・`ecs::window::Window.parent`・`ecs::window::WindowHandle.hwnd`・`ecs::window::WindowPos::get_hwnd_insert_after`・`ecs::window::WindowPos::zorder_insert_after`・`ecs::window::ZOrder::InsertAfter.0`・`ecs::window::guarded_set_window_pos`・`ecs::window::transition_diag::EnqueueRecord.hwnd`・`ecs::window::transition_diag::MsgRecord.hwnd`・`ecs::window::transition_diag::WriteRecord.hwnd` |
| wintf | `HWND` | 閉じる（拡張の trait） | 1 | `com::wuc::CompositorDesktopInteropExt::create_desktop_window_target` |
| wintf | `HCURSOR` | 取っ手の包み型 CursorHandle | 6 | `ecs::cursor::CursorReply::Show.0`・`ecs::cursor::OwnedCursor::handle`・`ecs::cursor::answer::SetCursorPlan.set`・`ecs::cursor::answer::last_shown`・`ecs::cursor::answer::plan_unborrowed`・`ecs::cursor::stock_cursor` |
| wintf | `HMONITOR` | 取っ手の包み型 MonitorHandle | 2 | `com::display_config::read`・`ecs::window::monitor::Monitor::from_hmonitor` |
| wintf | `HMODULE` | 取っ手の包み型 ModuleHandle | 1 | `com::d3d11::d3d11_create_device` |
| wintf | `HANDLE` | 取っ手の包み型 ThreadHandle | 1 | `ecs::world::cost_diag::QueryThreadCycleTime` |
| wintf | `RECT` | 閉じる（拡張の trait） | 1 | `com::wuc::DrawingSurfaceInteropExt::begin_draw` |
| wintf | `RECT` | 自前の型 RectI | 10 | `ecs::layout::systems::monitor_systems::MonitorBounds::monitor_bounds`・`ecs::window::DpiChangeContext.suggested_rect`・`ecs::window::DpiChangeContext::new`・`ecs::window::WindowHandle::client_to_window_rect`・`ecs::window::WindowHandle::window_to_client_rect`・`ecs::window::monitor::Monitor.bounds`・`ecs::window::monitor::Monitor.work_area`・`ecs::window::transition_diag::MonitorRecord.new_work_area`・`ecs::window::transition_diag::MonitorRecord.old_work_area`・`ecs::window::transition_diag::WriteRecord.after` |
| wintf | `D2D1_COLOR_F` | 閉じる（拡張の trait） | 2 | `com::d2d::D2D1DeviceContextExt::clear`・`com::d2d::D2D1DeviceContextExt::create_solid_color_brush` |
| wintf | `D2D1_COLOR_F` | 自前の型 ColorF | 7 | `ecs::color::brush_color`・`ecs::widget::brushes::Brush::Solid.0`・`ecs::widget::brushes::Brush::as_color`・`ecs::widget::brushes::Brushes::foreground_color`・`ecs::widget::brushes::Brushes::with_background`・`ecs::widget::brushes::Brushes::with_colors`・`ecs::widget::brushes::Brushes::with_foreground` |
| wintf | `D2D_RECT_F` | 閉じる（変換は crate の中） | 4 | `impl From<D2D_RECT_F> for Aabb`・`impl From<D2D_RECT_F> for Rect`・`impl From<Rect> for D2D_RECT_F`・`numerics::D2D_RECT_F (pub use)` |
| wintf | `D2D_RECT_F` | 閉じる（拡張の trait） | 2 | `com::d2d::D2D1DeviceContextExt::draw_bitmap`・`com::d2d::D2D1DeviceContextExt::fill_rectangle` |
| wintf | `D2D_RECT_F` | 自前の型 RectF | 2 | `numerics::Aabb.0`・`numerics::Aabb::new_rect` |
| wintf | `POINT` | 閉じる（変換は crate の中） | 2 | `impl From<POINT> for Point`・`impl From<Point> for POINT` |
| wintf | `POINT` | 閉じる（拡張の trait） | 1 | `com::wuc::DrawingSurfaceInteropExt::begin_draw` |
| wintf | `LRESULT` | 値 isize | 3 | `ecs::cursor::answer::SetCursorPlan.result`・`ecs::cursor::answer::on_mouse_hover`・`ecs::cursor::answer::on_set_cursor` |
| wintf | `LPARAM` | 値 isize | 2 | `ecs::cursor::answer::on_set_cursor`・`ecs::window::DPI::from_WM_DPICHANGED` |
| wintf | `D2D_SIZE_F` | 閉じる（変換は crate の中） | 2 | `impl From<D2D_SIZE_F> for Size`・`impl From<Size> for D2D_SIZE_F` |
| wintf | `SIZE` | 閉じる（変換は crate の中） | 2 | `impl From<SIZE> for SizeI`・`impl From<SizeI> for SIZE` |
| wintf | `D2D1_BRUSH_PROPERTIES` | 閉じる（拡張の trait） | 1 | `com::d2d::D2D1DeviceContextExt::create_solid_color_brush` |
| wintf | `D2D1_ELLIPSE` | 閉じる（拡張の trait） | 1 | `com::d2d::D2D1DeviceContextExt::fill_ellipse` |
| wintf | `DWRITE_CLUSTER_METRICS` | 閉じる（拡張の trait） | 1 | `com::dwrite::DWriteTextLayoutExt::get_cluster_metrics` |
| wintf | `DWRITE_OVERHANG_METRICS` | 閉じる（拡張の trait） | 1 | `com::dwrite::DWriteTextLayoutExt::get_overhang_metrics` |
| wintf | `WICRect` | 閉じる（拡張の trait） | 1 | `com::wic::WICBitmapSourceExt::copy_pixels` |
| wintf | `WPARAM` | 値 usize | 1 | `ecs::window::DPI::from_WM_DPICHANGED` |
| wintf | `D2D1_INTERPOLATION_MODE` | 閉じる（拡張の trait） | 1 | `com::d2d::D2D1DeviceContextExt::draw_bitmap` |
| wintf | `D2D1_INTERPOLATION_MODE` | 値（整数） | 4 | `ecs::visual::DrawItem.interpolation_mode`・`ecs::visual::VisualDrawContent.interpolation_mode`・`ecs::visual::VisualDrawContent::new_blend`・`ecs::visual::VisualDrawContent::new_ex` |
| wintf | `SET_WINDOW_POS_FLAGS` | 自前の旗の型 SetWindowPosFlags | 4 | `ecs::window::SetWindowPosCommand.flags`・`ecs::window::SetWindowPosCommand::new`・`ecs::window::WindowPos::build_flags_for_system`・`ecs::window::guarded_set_window_pos` |
| wintf | `WINDOW_STYLE` | 自前の旗の型 WindowStyleFlags | 3 | `ecs::window::WindowHandle::get_style`・`ecs::window::WindowPos::to_window_coords_for_creation`・`ecs::window::WindowStyle.style` |
| wintf | `WINDOW_EX_STYLE` | 自前の旗の型 WindowExStyleFlags | 3 | `ecs::window::WindowHandle::get_style`・`ecs::window::WindowPos::to_window_coords_for_creation`・`ecs::window::WindowStyle.ex_style` |
| wintf | `DXGI_FORMAT` | 値（整数） | 3 | `ecs::color::ID_FORMAT (constant)`・`ecs::color::SurfaceFormat.dxgi`・`ecs::color::intermediate_format` |
| wintf | `D2D1_BLEND_MODE` | 値（整数） | 3 | `ecs::visual::MixMode::Blend.0`・`ecs::visual::MixMode::BlendAtop.0`・`ecs::visual::VisualDrawContent::new_blend` |
| wintf | `D2D1_COMPOSITE_MODE` | 値（整数） | 2 | `ecs::visual::MixMode::Composite.0`・`ecs::visual::VisualDrawContent::new_ex` |
| wintf | `D2D1_DEVICE_CONTEXT_OPTIONS` | 閉じる（拡張の trait） | 1 | `com::d2d::D2D1DeviceExt::create_device_context` |
| wintf | `D2D1_DRAW_TEXT_OPTIONS` | 閉じる（拡張の trait） | 1 | `com::d2d::D2D1DeviceContextExt::draw_text_layout` |
| wintf | `D3D_DRIVER_TYPE` | 値（整数） | 1 | `com::d3d11::d3d11_create_device` |
| wintf | `D3D11_CREATE_DEVICE_FLAG` | 値（整数） | 1 | `com::d3d11::d3d11_create_device` |
| wintf | `D3D_FEATURE_LEVEL` | 値（整数） | 1 | `com::d3d11::d3d11_create_device` |
| wintf | `DWRITE_FACTORY_TYPE` | 値（整数） | 1 | `com::dwrite::dwrite_create_factory` |
| wintf | `DWRITE_FONT_WEIGHT` | 閉じる（拡張の trait） | 1 | `com::dwrite::DWriteFactoryExt::create_text_format` |
| wintf | `DWRITE_FONT_STYLE` | 閉じる（拡張の trait） | 1 | `com::dwrite::DWriteFactoryExt::create_text_format` |
| wintf | `DWRITE_FONT_STRETCH` | 閉じる（拡張の trait） | 1 | `com::dwrite::DWriteFactoryExt::create_text_format` |
| wintf | `GENERIC_ACCESS_RIGHTS` | 閉じる（拡張の trait） | 1 | `com::wic::WICImagingFactoryExt::create_decoder_from_filename` |
| wintf | `WICDecodeOptions` | 閉じる（拡張の trait） | 1 | `com::wic::WICImagingFactoryExt::create_decoder_from_filename` |
| wintf | `WICBitmapDitherType` | 閉じる（拡張の trait） | 1 | `com::wic::WICFormatConverterExt::init` |
| wintf | `WICBitmapPaletteType` | 閉じる（拡張の trait） | 1 | `com::wic::WICFormatConverterExt::init` |
| wintf | `DISPATCHERQUEUE_THREAD_APARTMENTTYPE` | 値（整数） | 1 | `com::wuc::create_dispatcher_queue_controller` |
| wintf | `DirectXPixelFormat` | 値（整数） | 1 | `ecs::color::SurfaceFormat.wuc` |
| wintf | `DirectXAlphaMode` | 値（整数） | 1 | `ecs::color::SurfaceFormat.alpha` |
| wintf | `DXGI_COLOR_SPACE_TYPE` | 値（整数） | 1 | `ecs::color::SurfaceFormat.color_space` |
| areka-emo-text | `IDWriteFactory2` | 借りの受け口 | 3 | `draw::DWriteMetrics::new`・`draw::FontCatalog::new`・`draw::create_text_format` |
| areka-emo-text | `IDWriteTextFormat` | 借りの受け口 | 1 | `draw::DirectionRecipe::apply` |
| areka-emo-text | `IDWriteTextFormat` | 包む構造体 DWriteTextFormat | 1 | `draw::create_text_format` |
| areka-emo-text | `ID2D1DeviceContext` | 借りの受け口 | 1 | `actor::MarkerSurface::draw` |
| areka-emo-text | `DWRITE_FONT_WEIGHT` | 値（整数） | 2 | `draw::FontFace.weight`・`draw::FontFace::weight_with` |
| areka-emo-text | `DWRITE_FONT_STYLE` | 値（整数） | 2 | `draw::FontFace.style`・`draw::FontFace::style_with` |
| areka-emo-text | `DWRITE_FONT_STRETCH` | 値（整数） | 1 | `draw::FontFace.stretch` |
| areka-emo-text | `DWRITE_READING_DIRECTION` | 値（整数） | 1 | `draw::DirectionRecipe.reading` |
| areka-emo-text | `DWRITE_FLOW_DIRECTION` | 値（整数） | 1 | `draw::DirectionRecipe.flow` |
| areka-emo-text | `DWRITE_TEXT_ALIGNMENT` | 値（整数） | 1 | `draw::DirectionRecipe.text_alignment` |
| areka-emo-text | `DWRITE_PARAGRAPH_ALIGNMENT` | 値（整数） | 1 | `draw::DirectionRecipe.paragraph_alignment` |
| areka-emo-present | `ID2D1DeviceContext` | 借りの受け口 | 1 | `LeafTone::image` |
| areka-emo-present | `ID2D1Image` | 包む構造体 D2D1Image | 1 | `LeafTone::image` |

- 「閉じる」は公開をやめて crate の中へ入れる行き先で、要件 4.10 の 4 つの形の外（設計の未決の問い 2・3）。拡張の trait 12 の中で `windows` の COM の型そのものへ impl されたものと、その trait の関数の引数と戻りがここに入る。
- 行き先の名（`D2D1CommandList` ほか）は設計 5.3 の包む構造体の名。`ecs::color_effects::degamma_image` のように借りて受けて包んで返す項は、受ける側を借りの受け口、返す側を包む構造体で渡す（表では包む構造体の行に置いた）。
- 「閉じる（拡張の trait）」54 項のうち、D2D の 3 つの trait の 16 項は包む構造体の安全なメソッドへ移る（11.9）: `impl D2D1CommandListExt for ID2D1CommandList`・`impl D2D1DeviceContextExt for ID2D1DeviceContext`・`impl D2D1DeviceExt for ID2D1Device`・`D2D1DeviceExt::create_device_context`（`ID2D1DeviceContext` と `D2D1_DEVICE_CONTEXT_OPTIONS`＝整数）・`D2D1DeviceContextExt` の `clear`（`D2D1_COLOR_F`＝`ColorF`）・`create_solid_color_brush`（`ID2D1SolidColorBrush`＝`D2D1SolidColorBrush`・`D2D1_COLOR_F`＝`ColorF`・`D2D1_BRUSH_PROPERTIES`＝引数を落とす）・`draw_bitmap`（`ID2D1Bitmap`＝`D2D1Bitmap1`・`D2D_RECT_F`＝`RectF`・`D2D1_INTERPOLATION_MODE`＝整数）・`fill_rectangle`（`ID2D1Brush`＝`D2D1SolidColorBrush`・`D2D_RECT_F`＝`RectF`）・`fill_ellipse`（`ID2D1Brush`＝`D2D1SolidColorBrush`・`D2D1_ELLIPSE`＝中心の `Vector2` と半径 2 つ）。行き先ごとの数はこれで、閉じる（拡張の trait）38・包む構造体（のメソッドを含む）64 になる。`draw_text_layout` の 3 項（`IDWriteTextLayout`・`ID2D1Brush`・`D2D1_DRAW_TEXT_OPTIONS`）は文字の側なので閉じるのまま。
- 着地のときは同じ走査（全体テストの見張り）で 0 件になることを示し、この表は着地の数えの記録（要件 9.4）から指す。

### 11.6 総合（一般化・採るか作るか・削る）

- **一般化**: 要件 3.3（漏れの見張り）・4.10（一覧）・3.5（型の無いポインタ）は同じ「公開の口を rustdoc の JSON で歩く」1 つの走査で満たす。要件 2.8（食い違い）と 8.6（生成物を見張りから外す）は、どちらも「指示書の `--out` が名指す道の一覧」を正本にする。包む構造体の形 23 種は 1 つの形（`#[repr(transparent)]`・`new`／`as_interface`／`from_ref`）で、`wintf` の中の 1 つのマクロで並べる。
- **採るか作るか**: 束縛の生成は上流の `windows-bindgen` の `--etc` をそのまま採る（自前の生成器を作らない）。見張りの JSON の読みは、型を持つ `rustdoc-types` を採らず、標準ライブラリの python で JSON を総称に歩く（nightly の形式の番号が頻繁に上がるので、型に縛ると壊れやすい）。python は `tools/perf` の道具が既に全体テストで使っている。食い違いの確かめは上流の「回して `git diff --exit-code`」を採らず、一時の置き場へ出して比べる（作業木を書き換えない・未コミットの正しい直しを赤にしない）。
- **削る**: 共有の束縛の crate・束縛の手書きの包みの module（上流の readme の「生成物と手書きを混ぜない」）・包む構造体の総称の型（要件 5.3 が禁じる）・`--full`／`--sys` の例外・WinRT のための別の形は作らない。包む構造体は crate をまたいで使う所に一揃いを `wintf` に置き、`areka-emo-text`・`areka-emo-present` は同じ型を使う（同じインターフェースの包みを crate ごとに作らない）。

### 11.7 設計の決め（要約・詳細は design.md）

| 決め | 選んだもの | 退けたもの |
|---|---|---|
| D-1 自由関数 | 呼ぶ所で束縛の生の `link!` を呼ぶ。工場の型の決まった形（出のポインタと IID）は既存の module の中の非公開の関数 1 つにまとめる | 束縛の隣の手書きの包みの module |
| D-2 WinRT の基のクラス | 作るときに基のインターフェースを 1 回取って並べて持つ | 呼ぶたびの `.cast()`（毎回 QueryInterface と AddRef） |
| D-4 包む構造体 | `wintf::com::shared` に 23 種。入口は `new<T: Interface>(T)`（持ち主を移す・AddRef なし）と `from_ref<T: Interface>(&T) -> &Self`（借りて見る・AddRef なし）、出口は `as_interface<T>`。外の 2 crate 以上が本番で呼ぶ D2D の 3 種だけ安全なメソッドを持つ（11.9） | crate ごとの包み・`from_interface(&T)` の複製・文字の側の安全なメソッド・生の呼び出しの包み直し |
| D-6／D-14 生成物の見分け | 指示書の `--out` の一覧と、その数の逐語の定数 | ファイル名だけ・頭の行（minimal に無い） |
| D-8 試験の名前 | lib の束縛の試験だけの名前は警告を許す。統合の試験と例は crate ごとに試験の側の束縛を別に持つ | lib の束縛を試験のために公開する |
| D-9 食い違いの見張り | `tool-bindings --check`（一時の置き場へ出してバイトで比べる） | 回して `git diff` |
| D-10 並行の置き場 | 実装係の席ごとに `target\wrm-lane-<n>`（席の数は 8 まで・層をまたいで使い回す） | 1 つの置き場の取り合い・タスクごとの冷えた置き場 |
| D-11 `crates/pilot` | 例の側の束縛を持ち、例の試験を緑に保つ。`pilot-windows-rs-next` は数えから除く | 例の退役 |
| D-12 旗 | `wintf` の公開の 3 種だけ自前の型、ほかは整数 | 21 種すべての包み直し |
| D-13 画素の比べ | `areka-emo-text` の `#[ignore]` の実 GPU の試験が f16 の生のバイトを書き出し、別の試験が前と後を比べる | 8 bit の PNG の比べ（`surface-compare`） |
| 3.3 の見張り | 全体テストの段 1 つ（nightly の rustdoc の JSON＋python の判定＋固定の検体での較正） | `unnameable_types` の deny（10.5） |

### 11.8 危険と手当て

- **nightly の rustdoc の形式が変わる**: 判定は `resolved_path`・`paths`・`index`・`span` の名だけを総称に歩く。全体テストの段の初めに固定の検体（漏れ 5 種と漏れでない 2 種）を読み、期待どおりの当たりが出なければ段を赤にする（見張りが黙って 0 件を返すのを止める）。
- **書き換えの途中は workspace が組めない**: 層 0 で workspace の依存を 0.101 に替えるので、移していない crate は組めない。確かめは層の順に `-p` で閉じる。全体テストは最後の層の後に 1 回。
- **`as_interface` の IID の誤りは `cargo check` で出ない（10.4）**: 実装係の確かめを `cargo test -p <crate> --no-run`（組み立て）までにする。
- **`wintf` を module で分けた並行の書き換え**: module の間の誤りが波及するので、各実装係は自分のファイルに出た誤りだけを 0 にし、`wintf` の締めのタスクが組み立てと試験を緑にする。
- **並行の置き場の容量**: 席ごとの置き場は冷えた組み立て 1 回分の容量を食う。着地の前に `target\wrm-lane-*` を消す。
- **`wintf` の包みの大きさ（R-9）**: 生成物を含めた `cargo package` の大きさは全体テストの `crates-io.ps1` の段（10 MB の上限）で確かめる。
- **公開の口を閉じる項が外で使われている**: 拡張の trait は外の 3〜11 ファイルが使う（`D2D1DeviceContextExt` 11・`DWriteTextLayoutExt` 9・`D2D1DeviceExt` 7・`DWriteFactoryExt` 7 ほか）。D2D の 3 つの trait の使い手は包む構造体の安全なメソッドへ、文字と WIC の trait の使い手は自分の束縛の COM のメソッドを直に呼ぶ形へ書き換える（その crate のタスクの中・11.9）。

### 11.9 crate をまたぐ COM の使われ方と安全な包み

- 問い: crate をまたいで多く使われる COM には、使う crate がそれぞれ自分の束縛で生の `unsafe` のメソッドを呼ぶ形でなく、安全なメソッドを持つ包む構造体が要るか。文字の側（DirectWrite と字の並びの描画）は `windows-text` の採用（`emo-text-windows-text`）が置き換えるので、包みは最小にとどめる。
- 方法（字面の数え・`crates/` の `.rs`・`pilot-windows-rs-next` を除く・`//` の注を除く）:
  - 拡張の trait の呼び出し: trait の名を書くファイルを crate ごとに挙げ、その中の trait のメソッドの名の呼び出し（`.set_transform(` ほか）を 1 行ずつ確かめて数えた（`Vec::clear` などの同名を除く）。
  - 生のメソッドの呼び出し: `.Name(` の呼び出しを、`windows` 0.62.2 のソースの `impl I… {` の中の `pub unsafe fn`／`pub fn` の名の表でインターフェースに当てた。D2D は D2D のインターフェースだけの表で当て、ほかは家族（DirectWrite・WIC・D3D11／DXGI）でまとめた。同名の総称の名（WinRT の `Start` ほか）は数えない。誤差は数件。
  - 本番＝`src` の下の `_tests.rs`／`_test.rs` でないファイル。試験＝それ以外（`tests/`・`examples/`・`_tests.rs`）。
  - crate をまたぐ道: `wintf` の COM を返す・受ける公開の項の名（`GraphicsCore::d2d_device`・`prepare_dc`・`VisualDrawContent` ほか 30）を外の crate で引いた。
- 結果（外の crate ごと・拡張は「本番／試験」、生は「本番／試験」）:

| インターフェース | 外の crate | 拡張の trait の呼び出し | 生のメソッドの呼び出し | crate をまたぐ道 | 判定 |
|---|---|---|---|---|---|
| D2D の描画（`ID2D1DeviceContext` と基の `ID2D1RenderTarget`・`ID2D1CommandList`・`ID2D1Bitmap1`・`ID2D1SolidColorBrush`） | `areka-emo-text`・`areka-emo-present` | emo-text 19／7（ほかに文字の `draw_text_layout` 1／6）・emo-present 5／2 | D2D の家族で emo-text 75／39・emo-present 10／21 | 外の crate が `create_device_context` で作った DC で描き、`ID2D1CommandList` を `VisualDrawContent`・`GraphicsCommandList` へ渡す。DC を `prepare_dc`・`degamma_image`・`MarkerSurface::draw`・`LeafTone::image` へ借りて渡す | 多い（2 crate・本番） |
| `ID2D1Device` | `areka-emo-text`・`areka-emo-present`（本番）、`areka`・`areka-runtime`・`areka-session`（試験の支え） | `create_device_context` emo-text 1／4・emo-present 1／0 | `CreateDeviceContext` emo-text 1／2・emo-present 0／2 | `GraphicsCore::d2d_device` を 5 crate が読み、`WucGraphicsResource::new`・`render_tree_offscreen`・`GpuAtlas::new` へ借りて渡す | 多い（2 crate・本番） |
| `ID2D1Image` | `areka-emo-text`・`areka-emo-present` | 0 | 0（`DrawImage` の引数に渡すだけ） | `LeafTone::image`・`degamma_image`／`regamma_image` | 渡すだけ（メソッド不要） |
| DirectWrite の一族（`IDWriteFactory2`・`IDWriteTextFormat`・`IDWriteTextLayout`・`IDWriteFontCollection` ほか） | `areka-emo-text` だけ | 7／12（`create_text_format`・`create_text_layout`・`get_cluster_metrics`・`get_overhang_metrics`） | 66／82 | `GraphicsCore::dwrite_factory`・`dwrite_create_factory`（試験 13 ファイル）・`create_text_format` | 1 crate・文字の側 |
| WIC（`IWICImagingFactory2` ほか） | `areka`（試験 1 ファイル） | 0／6 | 0／0（`areka-emo-atlas` は `wintf` に頼らず自分の WIC で 11／7） | `wic_factory` 1 か所 | 少ない |
| D3D11／DXGI | `areka-emo-present`（試験 1）・`crates/pilot`（例） | 0 | `crates/pilot` の例が自分で作った装置へ 0／約 12 | `d3d11_create_device` 1 か所 | 少ない |
| 合成（`Compositor`・`Visual`・`DispatcherQueueController` ほか・相互運用の trait 3） | `areka-emo-text`（試験の支えと試験）・`crates/pilot`（例 1） | 0（相互運用の trait の外の使い手 0） | 数件（試験） | `create_dispatcher_queue_controller`・`VisualGraphics::visual` | 少ない |

- 線引き: `wintf` の外の 2 つ以上の crate が本番のコードでメソッドを呼ぶ COM を「多い」とする。当たるのは D2D の `D2D1Device`・`D2D1DeviceContext`・`D2D1CommandList` の 3 種だけ。DirectWrite は呼び出しが多いが 1 crate で、かつ文字の側。
- 決め:
  - 多い 3 種の包む構造体に、外の crate が今安全に呼んでいる拡張の trait のメソッド 8 つ（`create_device_context`・`set_transform`・`clear`・`create_solid_color_brush`・`draw_bitmap`・`fill_rectangle`・`fill_ellipse`・`close`）を同じ名で移す。中身は `pub(crate)` にした拡張の trait の impl へ渡すだけで、`unsafe` は `wintf` の中に閉じる。署名は `wintf` の型（`ColorF`・`RectF`・包む構造体）・共通の crate の型（`Matrix3x2`・`Vector2`・`windows_core::Result`）・整数だけ。外の呼び出しがいつも `None` を渡す引数（`perspectivetransform`・`brush_properties`）は落とす。`draw_bitmap` は外の呼び手がみな `ID2D1Bitmap1` を渡すので `&D2D1Bitmap1` で受け、塗りは `&D2D1SolidColorBrush` で受ける。
  - 包む構造体に `D2D1SolidColorBrush` を足す（`create_solid_color_brush` の戻りと塗りの引数のため・22 種から 23 種へ）。
  - どの種にも `from_ref<T: Interface>(&T) -> &Self` を置く。`#[repr(transparent)]` なので参照の読み替えだけで済み、IID は `as_interface` と同じ `const` の確かめで組み立てが止める。QueryInterface も AddRef も起きない。要るのは、借りの受け口の中で安全なメソッドを呼ぶ所（`MarkerSurface::draw` の `set_transform`・`draw_bitmap`）と、自分の束縛で作った `ID2D1Bitmap1`（`CreateBitmap`）を `draw_bitmap` へ渡す所。
  - 今 `unsafe` で生のメソッドを呼んでいる所（本番で D2D の約 85 か所・`SetTarget`・`BeginDraw`・`EndDraw`・`CreateBitmap`・`CreateCommandList`・`DrawImage` ほか）は、それぞれの crate の束縛のまま生で呼ぶ。両 crate は「命令の列を作って的にし、描いて閉じる」同じ手順を持つ（`areka-emo-present` の `GpuAtlas::record`・`areka-emo-text` の記録）が、これを安全な口にするのは `EndDraw` の誤りやデバイスの喪失の扱いを含む新しい口の設計で、入れ替えで動きを変えない（要件 8.2）この spec では作らない。
  - 文字の側の最小: 包む構造体 `DWriteFactory2`・`DWriteTextFormat`・`DWriteTextLayout` はメソッドを持たない。`DWriteFactoryExt`・`DWriteTextLayoutExt`・`D2D1DeviceContextExt::draw_text_layout` は `pub(crate)`。`areka-emo-text` は文字の COM（`IDWriteFactory2` ほかの工場・`IDWriteTextFormat`・`IDWriteTextLayout`・`IDWriteFontCollection`・`IDWriteFont` の一族・`IDWriteInlineObject`・`IDWriteTypography`・`IDWriteTextAnalyzer2`・`IDWriteColorGlyphRunEnumerator1`・`IDWriteGdiInterop`・字の描き手 `IDWriteTextRenderer1`／`IDWriteTextRenderer`／`IDWritePixelSnapping`）と字の並びの D2D（`DrawTextLayout`・`DrawGlyphRun`・`DrawColorBitmapGlyphRun`・`DrawSvgGlyphRun`・`DrawPaintGlyphRun`・`ID2D1DeviceContext4`／`7`・`ID2D1SvgGlyphStyle`）を自分の束縛で生のまま呼ぶ。`GetClusterMetrics` の 2 回呼び（本番 2・試験 5 か所）だけは `areka-emo-text` の非公開の関数 1 つにまとめる。
  - WIC・D3D11／DXGI・合成は安全なメソッドを持たせない（外の使い手が 1 crate 以下で試験と例だけ）。相互運用の trait 3 と WIC の trait 4 は `pub(crate)`。
- 種の見直し: 外の crate の使い手が 0 の種（`D2D1Factory`・`DXGIDevice4`・`Compositor`・`CompositionGraphicsDevice`・`DesktopWindowTarget`・`CompositionDrawingSurface`・`CompositionSurfaceBrush`・`WICBitmapSource`・`DWriteTextLayout`）も、`wintf` の統合の試験と例（`core_accessor_test`・`surface_systems_test`・`wic_test`・`typewriter_demo` ほか十数ファイル）が公開の口から使うので残す。閉じると、それらを単体の試験へ移す仕事が増え、得る物が無い。`D2D1Geometry` は公開の列挙の変種 `ClipShape::Geometry` の中にあり閉じられない。
- 費用と檻: `from_ref` は参照の読み替え、安全なメソッドは `#[inline]` で拡張の trait の impl へ渡すだけで、確保も AddRef も足さない。確保の檻（`idle-alloc-churn`）はそのまま緑に保つ。参照の数の試験に `from_ref` の場合（実 GPU の DC を借りて見て `set_transform` を呼ぶ前後・`ID2D1Bitmap1` を `draw_bitmap` へ借りて渡す前後）を足す。
- 試験の行き先: D2D の拡張の trait を外から試す `wintf/tests/com/d2d_ext_test.rs`・`tests/graphics/surface_systems_test.rs` は包む構造体のメソッドを試す統合の試験として残る。単体の試験へ移すのは DirectWrite と WIC の trait の試験だけ。
- 要件との合い: 要件 4.4 は出口の決まりで、`from_ref` は入口なので当たらない。要件 4.5 の「受け手は自分の束縛の型へ借りたまま読み替える」は、借りの受け口の中で `from_ref` で包む構造体として見る形を含まないので、文言を「自分の束縛の型か `wintf` の包む構造体へ」と広げることを討議で諮る（設計の未決の問い 11）。

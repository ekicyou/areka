# Research & Gap Analysis: reactor-foundation

> 作成: 2026-12-09（`/kiro-validate-gap`）。要件（`requirements.md`）と今のコードの差を調べた記録。**決めは書かない**。案と材料を並べ、決めは要件討議と設計に渡す。
> 「【確認済み】」は一次情報（crates.io の公開ソース・上流リポジトリの該当コミット・Microsoft Learn・この作業木のコード・この机の実測）で確かめたもの、「【未確認】」は確かめていないものと推定。

## 分析の要約

- **つなぐ先は揃っている**。別スレッドに外部のランタイムを閉じ込めて同期の口だけを見せる型は `areka-mcp`（tokio を `spawn_actor("mcp", …)` のスレッドに閉じる）に在り、別スレッドから主スレッドへ届ける道は 2 本在る（`areka_actor::spawn_ui`＝`PostMessageW` で即時／`mpsc`＋`areka_actor::delivered()`＋ECS の系＝次の画面更新の刻み）。スレッドの役割名は `spawn_actor` を通せば `thread_roles` のフックで自動で載る。
- **要件の仮定のうち 2 つは、`windows-reactor` 0.101.0 のソースと合わない**。⑴【仮定 2】窓も通知アイコンも宣言しない `App::run_application` は、最初の見回りで自分から終わる（公開の口で生かし続ける手段は通知アイコンか開いた窓だけ）。⑵【仮定 6】ランタイムが無い・版が足りないとき、reactor は自分で `MessageBoxW` を出す（止める口は無い）。先に在否を確かめて reactor を起こさないことでしか避けられない。
- **対応 OS に響く事実が 1 つ見つかった**。reactor 0.101.0 の起動の道は Windows 11 からの API（`TryCreatePackageDependency`・`AddPackageDependency`）を静的な取り込みで持つ。areka は Windows 10 1903 以降を対応としているので、`areka.exe` に結ぶと Windows 10 で `areka.exe` そのものが起動時に OS の読み込みの失敗の窓で止まる恐れがある（取り込み表の実測は未確認）。
- **束縛は今の決まりにほぼ乗る**。上流は WinUI の束縛を `.full()` も `.modules()` も使わず、`インターフェース::{メソッド}` の絞りで作っている。今の決まりから外れるのは「生成器が引く既定のメタデータだけ」の 1 点（`--in <WinUI の winmd>` が要る）。winmd の出どころは NuGet（Microsoft Software License Terms）で、上流リポジトリの `winmd` フォルダはその写し。
- **依存の監査は通る見込み**。足されるクレートは 6 個（どれも `MIT OR Apache-2.0`）。`deny.toml`・`about.toml` の許可の一覧は広げなくてよい。

## 1. 調べた範囲

| 対象 | 調べ方 |
| --- | --- |
| `windows-reactor` 0.101.0 | この机の cargo の置き場の公開ソース（`.cargo_vcs_info.json` のコミット `ac9f713f`・`crates/libs/reactor`）を直接読んだ。73,378 行（`*.rs` の合計） |
| 上流リポジトリ | コミット `ac9f713f` の木の一覧と、`crates/tools/reactor-metadata/`・`crates/tools/reactor/`・`crates/libs/reactor-setup/` の本文。`master`（2026-12-09）の `application.rs`・`bootstrap.rs` も見た。写しは `target\gap-reactor-foundation\upstream\`（文のファイルだけ・winmd は取り寄せていない） |
| crates.io | `windows-reactor` の版の一覧（API） |
| Microsoft Learn | `TryCreatePackageDependency`・`GetPackagesByPackageFamily`・動的な依存の API の説明・Windows App SDK の概要 |
| NuGet | `Microsoft.WindowsAppSDK` 2.6.4・`Microsoft.WindowsAppSDK.WinUI` のページとライセンス |
| この作業木 | `crates/areka/src/main.rs`・`thread_roles.rs`・`tick_gate_config.rs`・`mcp/`・`crates/areka-actor/`・`crates/wintf-winmsg-executor/`・`crates/areka-session/`（`session_end.rs`・`exit_wait.rs`・`smoke_exit.rs`・`alert.rs`・`write_failure.rs`）・`crates/areka-kanade/src/msg.rs`・`crates/tool-bindings/`・`tools/bindings_api_guard.py`・`tools/package.ps1`・`tools/test-all.ps1`・`deny.toml`・`about.toml`・`Cargo.toml`・`Cargo.lock` |
| この机 | `Get-AppxPackage Microsoft.WindowsAppRuntime*`（読むだけ） |

ビルド・実行はしていない（`Cargo.toml`・`Cargo.lock` に触れない段のため）。

## 2. 今のコード（土台がつながる所）

### 2.1 起動と終了（`crates/areka/src/main.rs`）

- 起動の並び: 記録の初期化 → 起動オプション（`--help`・`--offline-dump` はここで戻る）→ `thread_roles::install()` → `tick_gate_config::install_delivery_wake()` → 起動前の解決 → MCP の待受（`cli::listen::start_mcp`・取っ手は `Drop` で畳む）→ `WinApp::with_exit_policy(ExitPolicy::Explicit)` → 系の登録 → 窓の準備 → `smoke_exit::arm` → `boot_first_ghost` → `app.run()`。
  - `--help`・`--offline-dump` は `WinApp` より前で戻るので、reactor を `WinApp` の後で起こせば Requirement 2 の 9 は並びだけで満たせる。
- 終了の並び: `app.run()` が戻る → `mcp::close` → `exit_wait::begin_close` → `seat_closing::wait_reaping` → `after_run` → `finish_after_run(run, fault, cleanup)`。`cleanup` の中は「全部の席を降ろす → 起動中の印の始末 → `closing.wait(exit_budget)` → `write_failure::tell_at_close` → CPU 報告の最後の 1 枚」。
- **終了の道は 2 本ある**【確認済み】。OS のセッションの終了（`WM_ENDSESSION`）は `finish_after_run` を待たず、窓の手続きの中の `areka_session::session_end::end_session_within` が同期に降ろす（戻った直後にプロセスが終わらされうるため）。`after_run` は `SessionEnded` の印を見て何もしない。**Requirement 3 の 1（`finish_after_run` の中の 1 つの位置）と 3 の 2（Windows の終了でも同じ順）を両方満たすには、2 本の道の両方に reactor を止める位置が要る**。
- 待ちの上限: `exit_wait::EXIT_WAIT_LIMIT`＝3 秒（背景の書き込み）・`session_end::SESSION_END_SHIORI_LIMIT`＝3 秒（SHIORI）。どちらも「入った時点から数える予算」（`areka_kanade::WaitBudget`）。
- 本体だけの系を `areka-session` へ渡す口は `BodySystems`（関数ポインタの束・`BODY_SYSTEMS`）。終了のときに本体の物を止める口は今は無い。
- 有界の自動終了は `AREKA_APP_SMOKE_EXIT_MS`（`smoke_exit.rs`）。告知の抑えは `AREKA_NO_ALERT`。

### 2.2 スレッドの起こし方と役割名

- `areka_actor::spawn_actor(name, body)` が名前つきスレッドを起こし、`(Sender<M>, ActorHandle)` を返す。`ActorHandle::join` は上限なしの待ち、`is_finished` は覗くだけ。上限つきの待ちは本番のコードに無い（テストの `spine_wait::join_bounded` だけ）。
- `thread_roles::install()` のフックが、`spawn_actor` で起きたスレッドを走り始めに wintf のスレッド名簿へ載せる（`ticker`・`loop-ticker` 以外は `actor:<名>`）。**reactor のスレッドを `spawn_actor("reactor", …)` で起こせば、Requirement 2 の 7（固有の役割名・CPU 時間の報告の 1 行）は今の仕組みのまま満たせる**。
- 型の前例は `areka-mcp`: 外部のランタイム（tokio・rmcp・hyper）を `spawn_actor("mcp", …)` のスレッドに閉じ、公開の口に外部の型を出さず、`fn main()` は取っ手を持って `Drop` で畳む。依存はワークスペースの中では `areka-actor` だけ。

### 2.3 別スレッドから主スレッドへ届ける道（橋の戻り道の候補）

| 道 | 仕組み | 届く時機 | World への届き方 |
| --- | --- | --- | --- |
| `areka_actor::spawn_ui`／`UiSender` | `async_channel`（上限なし）＋ `wintf_winmsg_executor` のスレッドまたぎの起こし（`PostMessageW`） | メッセージが配られた時点（刻みを待たない） | handler は World を持たない。`Rc<RefCell<EcsWorld>>` を弱く持って借り直す形（`smoke_exit.rs` と同じ作法）が要る |
| `mpsc`＋`areka_actor::delivered()`＋ECS の系 | 届けた側が `delivered()` を呼ぶ → `TickWaker::new().wake()` が旗を立てる → 次の画面更新の刻みで系が汲む | 次の画面更新（`tick_wake.rs`「遅れは最大でも画面更新 1 周期」） | 系が `&mut World` を持つ。kanade・sylphya・MCP が今この形 |

- Requirement 4 の 3（毎フレームの見回りにも次のフレームへの持ち越しにも依らない）を字のとおりに読むと、2 本目（次の画面更新の刻みで汲む形）は合わない。1 本目は合う。
- 主スレッドが OS のメニューの中（`crates/areka/src/menu/win32.rs` の `TrackPopupMenuEx`）やドラッグの中に居るあいだも、OS の中の輪は投函されたメッセージを配る。1 本目は「塞がっているあいだ」に handler が呼ばれうる。World を借りている最中の再入は、今の wintf の作法（`try_borrow_mut`・`IS_TICK_FLUSH_IN_PROGRESS`）と同じ扱いが要る。Requirement 4 の 7（空いたときに出た順で届ける）との関係は設計で決める。

### 2.4 主スレッドの COM と DPI

- 主スレッドは MTA の側（`com/wuc.rs` が `CreateDispatcherQueueController` を `DQTAT_COM_NONE` で呼ぶ・`tech.md`）。reactor は自分のスレッドで `CoInitializeEx(COINIT_APARTMENTTHREADED)` を呼ぶ（3 章）。別スレッドの STA は主スレッドの MTA と同居できる。
- reactor は起動のたびに `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)` を呼ぶ（戻り値は捨てる）。areka が先に同じ値を決めていれば何も変わらない【未確認: areka が決める値との突き合わせ】。

### 2.5 ベースウェアが今のゴーストに話させる道

- brief が前例に挙げる `write_failure.rs` は台詞の道ではない【確認済み】。`write_failure.rs` は記憶を書けない失敗を `quit_app` へ渡す机で、告知は `alert.rs` の `TaskDialogIndirect`（タスクダイアログ）。
- 台本・イベントを今のゴーストへ送る汎用の道は kanade に在る【確認済み】。
  - `KanadeMsg::SstpSend { script, strict, reply }`: 外からの台本を新しいトークとして再生する。結果は `SstpSendOutcome`（`Accepted`／`NotAccepted`＝起動・終了・切替の途中／`Failed`）。
  - `KanadeMsg::SstpNotify { event, references, strict, reply }`: 任意の名前のイベントを GET で送る（許可の表を通さない）。結果は `SstpNotifyOutcome`（`Script`／`NoScript`／`NotAccepted`／`Failed`）。
  - `KanadeMsg::RaiseEvent { id, references, method, reply }`: 許可表 `ALLOWED_EVENT_IDS` に在るイベントだけ。
- この道を今使っているのは MCP だけで、宛先の解決と送りは `crates/areka/src/mcp/resolve.rs` の `ask_kanade`（`pub(crate)`・返事は `later` で毎フレーム覗く）。本体のほかの所から呼ぶ口は無い。
- areka だけのイベントは今 1 つも無い【確認済み】。`doc/COMPAT_ARCHITECTURE.md` の §8 は、切替の失敗とシェル・バルーンの切替の失敗について「areka 独自のイベントを作っても受ける辞書がどのゴーストにも無い」を理由に新しいイベントを作らないと決めている。

### 2.6 束縛・見張り・梱包の道具

- `crates/tool-bindings`: 指示書（`src/<名>.txt`）は `windows-bindgen` の引数ファイルそのもの（`bindgen(["--etc", path])`）。名は `main.rs` の `INSTRUCTIONS` に足す。`--check` は `--out` を `target/tool-bindings-check/` へ書き換えて作り直し、コミット済みの束縛とバイトで比べる。**指示書に `--in` を書けば道具の変更なしで別の winmd を読める**（`windows-bindgen` 0.103.1 の `cli.rs` が `--in`・`--compose`・`--implement` を受ける）【確認済み: 引数の受け口。0.103.1 が WinUI の winmd を実際に読めるかは未確認】。
- `tools/bindings_api_guard.py`: 見張りの対象は「lib の指示書が `crates/<package>/src/bindings.rs` へ書く crate」を自動で拾う。**`areka-reactor.txt` が `crates/areka-reactor/src/bindings.rs` へ書く形なら、Requirement 6 の 5 は道具の変更なしで満たせる**。ただし見張るのは `bindings`／`bindings_*` モジュールの型だけで、**`windows-reactor` の型が公開の口に出ることは見張らない**（Requirement 6 の 4 の後半は今の見張りの外）。
- `tools/package.ps1`: zip の最上位の許可表（`areka.exe`・`areka-mcp-bridge.exe`・補助 exe・`ghost`・`balloon`・文書 4 つ）と、exe の取り込み表の拒否表（`DLL_DENY_PREFIXES`＝CRT の DLL）を持つ。取り込み表を読む関数（`Read-PeInfo`）が既に在るので、取り込み表への条件は同じ場所に足せる。
- `tools/test-all.ps1`: `x64 workspace tests` は `cargo test --workspace`。新しい crate は自動で入る。i686 の段は名指しの crate だけ（`areka-reactor` は入らない）。
- アイコンの資産: `crates/areka/icon/` に `app.ico`・`tray.ico`・`icons.res` が在る。配布 zip に `.ico` のファイルは入れていない（exe の資源）。

## 3. `windows-reactor` 0.101.0 の作り（一次情報）

crates.io の版は `0.0.0`（2026-04-27）・`0.100.0`（2026-09-03）・`0.101.0`（2026-11-30）の 3 つで、最新は 0.101.0【確認済み】。readme は「Reactor is a preview; public APIs may change」と書く。

### 3.1 起動の流れ【確認済み: `src/native/app/mod.rs`・`app_shim.rs`・`bootstrap.rs`・`app/application.rs`】

1. `App::run_application::<A>(input)` → 非公開の `run(startup)`。**呼んだスレッドで走り、アプリケーションが終わるまで戻らない**。
2. `bootstrap_runtime()`:
   - パッケージのプロセス（`GetCurrentPackageFullName`）なら何もしない。
   - exe のマニフェスト（資源の種別 24・番号 1）に `windows-reactor-self-contained` の字があれば同梱の形とみなし、exe の隣の `Microsoft.WindowsAppRuntime.dll` の有無だけを見る（無ければ `Err`・窓は出さない）。
   - どちらでもなければ `bootstrap::bootstrap()`（3.2）。
3. `initialize_ui_thread()`: `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`（戻り値は捨てる）→ `CoInitializeEx(COINIT_APARTMENTTHREADED)`。スレッドが既に別の apartment なら `RPC_E_CHANGED_MODE` を `Err`（"WinUI requires an STA thread"）で返す。
4. `Application::Start(callback)`。callback の中で `Application` を合成で作り（`IApplicationOverrides`・`IXamlMetadataProvider` を自前で実装）、`OnLaunched` で `XamlControlsResources` を足し、`DispatcherShutdownMode::OnExplicitShutdown` にし、`DispatcherQueue::GetForCurrentThread()` を取り、`startup(&dispatcher)` を呼ぶ。
5. `startup` は `ApplicationHost::new` で、その中で **`A::create(&input, &context)` が reactor のスレッドの上で、XAML の `Application` が出来た後に呼ばれる** → `render()` → 最初の見回り（`drain`）を予約。
6. `Application::Start` が戻ったら、持ち物（ホスト・呼び戻しの表・タイマー・スレッド固有の値・`Application`）を順に落として `run` が戻る。

`Application::create` が reactor のスレッドで呼ばれること・その時点で `Application` と `DispatcherQueue` が在ることは、トレイトの説明には書かれていない（Requirement 10 の 3 の一覧に入る事実）。

### 3.2 ランタイムの見つけ方と、reactor 自身が出す窓【確認済み: `src/native/bootstrap.rs`】

- ブートストラップの DLL（`Microsoft.WindowsAppRuntime.Bootstrap.dll`・`MddBootstrapInitialize`）は**使っていない**。ソースのどこにも現れない。
- 使うのは OS の動的な依存の API: `TryCreatePackageDependency(NULL, "Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe", 2.6.4.0, <プロセスの CPU 種別>|Neutral, プロセスの寿命, NULL, 0, &id)` → `AddPackageDependency(id, 0, 0, …)`。要る版は定数 `RUNTIME_VERSION = "2.6.4"`、パッケージの族は定数 `FRAMEWORK_FAMILY`。どちらも非公開。
- CPU 種別は `std::env::consts::ARCH` から決める（`x86_64`→X64・`aarch64`→Arm64・`x86`→X86）。
- **どちらかの呼び出しが `STATEREPOSITORY_E_DEPENDENCY_NOT_RESOLVED` を返すと、`show_install_dialog()` が `MessageBoxW(MB_YESNO | MB_ICONERROR)` を出し、「はい」なら `ShellExecuteW` でダウンロードのページを開いてから `Err` を返す**。出さない設定・引数・機能の旗は無い。`master`（2026-12-09）も同じ。
- それ以外の失敗は窓を出さずに `Err`。
- 「無い」と「版が足りない」は同じ `NOT_RESOLVED` になる（条件に合うパッケージが解決できない、という 1 つの答え）【推定: API の説明「fails if the specified dependency criteria cannot be resolved」から】。

### 3.3 動く OS【確認済み: Microsoft Learn】

- `TryCreatePackageDependency` の「Minimum supported client」は Windows 11（10.0.22000.0）。動的な依存の API の説明のページは「Windows 11, version 22H2 (Build 22621), and later」と書く（2 つのページで下限の書き方が違う）。
- reactor の束縛はこの 2 つの関数を `windows_core::link!("api-ms-win-appmodel-runtime-l1-1-5.dll" …)` で持つ。`windows-link` 0.101.0 の `link!` は `#[link(kind = "raw-dylib")]` に展開される＝**exe の取り込み表に静的に載る**。
- Windows App SDK そのものは Windows 10 1809 から動く（Learn の概要）。**reactor 0.101.0 が Windows 10 で動かないのは、ランタイムではなく reactor の見つけ方の側の理由**。
- 【未確認】Windows 10 で、この取り込みを持つ `areka.exe` が起動時に OS の読み込みの失敗の窓（「エントリ ポイントが見つかりません」など）で止まること。OS の読み込みの決まりからの推定で、実機でも取り込み表でも確かめていない。リンカが使わない取り込みを落とすことは期待できない（`run_application` から届く）。

### 3.4 生かし続ける条件【確認済み: `src/native/app/application.rs` の `drain`・`src/application.rs` のトレイトの説明】

- トレイトの説明: 「The application exits when no user windows or declared notification icons remain and pending lifecycle work has finished.」
- `drain()` の末尾: 届いていないメッセージが無く、`icons` が空・`pending_show` が空・窓の仕事の列が空・開いている窓が 0 なら `exiting = true; queue_exit(…)`（`Application::Current().Exit()`）。
- 最初の `drain` は `ApplicationHost::new` の最後で必ず予約される。**通知アイコンも開いた窓も無い `Application` は、起動した直後の最初の見回りで終わる**。宣言しただけの窓（開いていない枠）は数えない。
- 公開の口で生かし続けられるのは 2 つだけ:
  - 通知アイコンを宣言する（`ApplicationView::notify_icon`）。絵は **`.ico` のファイルの道**（`LoadImageW(…, LR_LOADFROMFILE)`）で渡す。読めなければ panic。隠した状態で出す口は無い。
  - 窓を開く。開くと必ず `Window.Activate()` が呼ばれる（見えない窓・前面を取らない窓を選ぶ口は `WindowPolicy`・`WindowVisuals` に無い）。
- **【仮定 2】（何も宣言せずに生かし続ける）は、0.101.0 の公開の口では成り立たない**。

### 3.5 公開の口と非公開の口【確認済み: `src/lib.rs` の `pub use`】

| 物 | 公開か | 備考 |
| --- | --- | --- |
| `App::run_application`・`run_component`・`run_component_with_policy` | 公開 | 入口はこの 3 つだけ |
| `Application`（トレイト）・`ApplicationContext`（`sender`・`exit`・`show_window`）・`ApplicationView`・`NotifyIcon`・`Menu` | 公開 | `Menu` を出せるのは `NotifyIcon::menu` と要素に付ける形だけ |
| `LocalSender<M>` | 公開 | `Rc` を持つので reactor のスレッドの外へ出せない |
| `ComponentSender<M>`（どのスレッドからでも送れる） | 公開 | コンポーネントの物。**`Application` の根には、スレッドをまたぐ送り口が公開されていない**（`LocalSender::shared` は `pub(super)`） |
| `DispatcherQueue` | **非公開** | reactor の中の束縛（`native::bindings`）。外からは自分の束縛で `Microsoft.UI.Dispatching.DispatcherQueue::GetForCurrentThread` を呼ぶ |
| `TransientMenuHost`（2×2 px の窓＋`DesktopWindowXamlSource`＋`MenuFlyout.ShowAt`） | **非公開** | `src/native/transient_menu.rs`（395 行）。通知アイコンのメニューだけが使う。上流は表示の前に `SetForegroundWindow(host)` を呼ぶ（先進坑の `WS_EX_NOACTIVATE` の形とは違う） |
| `ComponentHost`（コンポーネントを載せる器） | **非公開** | `pub(crate)`。**既に在る XAML の土台へ reactor のコンポーネントを載せる公開の口は無い** |
| 座標を指定してメニュー・フライアウトを出す口 | 無い | issue 5367 は 2026-11-16 に 5403 へまとめて閉じられた。5403（open）で上流は `ApplicationContext::show_menu(point, Menu)` を案として挙げ、「Tooltips and flyouts at a screen point need their own host, so they wait for a concrete case.」と書いている |

### 3.6 別のスレッドから止める【確認済み: ソースからの組み立て。実走は先進坑の記録だけ】

- 公開の止め口は `ApplicationContext::exit()`（reactor のスレッドの上でだけ呼べる）。
- 別のスレッドからは、自分の束縛の `DispatcherQueue::TryEnqueue` で reactor のスレッドへ仕事を送り、そこで `LocalSender::send(終了のメッセージ)` → `update` の中で `context.exit()` → `drain` が `queue_exit` → `Application.Exit()` → `Application::Start` が戻る → `run_application` が `Ok(())` で戻る、という並びになる。
- `TryEnqueue` は dispatcher が畳まれている最中なら `false` を返す（上流の `try_wake` の説明）。

### 3.7 reactor の中の失敗の形【確認済み】

- reactor の中には `.unwrap()` が多い（例: `application.rs` 18 か所・`app/mod.rs` 29 か所）。通知アイコンを OS が断ったとき（`builder.build().unwrap()`）・メニューの表示の失敗（`show(...).unwrap()`）など。
- reactor の仕事はほぼ全部 dispatcher の呼び戻し（`DispatcherQueueHandler`）の中で走る。束縛の呼び戻しの入口は `unsafe extern "system" fn Invoke` で、panic を受け止めていない（`windows-core` 0.101.0 にも reactor にも `catch_unwind` は無い）。**`extern "system"` の境を越える panic は巻き戻らず、プロセスごと止まる**（ワークスペースの `panic = 'unwind'` でも同じ）。
- したがって、Requirement 3 の 7（reactor のスレッドが異常に終わったことを検知して「使えない」にする）で検知できるのは、`run_application` が `Err` で戻る場合と、呼び戻しの外で静かに戻る場合に限られる。reactor の中の `unwrap` が呼び戻しの中で panic した場合は areka ごと落ちる（`panic_report` の記録は残る）。
- reactor は一部の失敗を `eprintln!` で出す（tracing には乗らない）。

### 3.8 自前で XAML の土台を立てる形・フォークの形の大きさ（Requirement 10 の 4 の材料）

| 部分 | 上流の行数 | 中身 |
| --- | --- | --- |
| `run`（`app/mod.rs` の 635〜707 行） | 約 75 | `Application::Start`・起動の呼び戻し・後片付け |
| `app_shim.rs` | 75 | `Application` の合成・`IXamlMetadataProvider`・`XamlControlsResources` |
| `bootstrap.rs` | 166 | 動的な依存の API とインストールの窓 |
| `initialize_ui_thread` ほか | 約 15 | DPI・COM |
| `transient_menu.rs` | 395 | 2×2 px の窓・`DesktopWindowXamlSource`・`MenuFlyout`・テーマの追随 |
| reactor の全体 | 73,378 | フォークで持ち続ける量 |

自前で立てる形は、束縛に `--compose Microsoft.UI.Xaml.Application` と `--implement`（`IApplicationOverrides`・`IXamlMetadataProvider`）が要る（上流の `crates/tools/reactor/src/main.rs` の 686〜699 行と同じ指定）。

## 4. Windows App Runtime の在否の確かめ

### 4.1 この机の実測【確認済み】

- パッケージの族は `Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe`。同じ族に複数の版が並んで入る（この机は x64 の 2.3.1.0・2.4.0.0・2.5.1.0・2.6.4.0・2.6.5.0・2.7.0.0・2.7.2.0 と x86 の 2.7.2.0）。版は `2.6.4.0` の形で、reactor の `pack_version("2.6.4")` と同じ並び。
- arm64 のパッケージはこの机に無い。
- この机にはランタイムが在るので、Requirement 11 の 7（無い道を開発者の机で再現する）には、在否の答えを差し替える縫い目が要る。

### 4.2 確かめ方の候補

| 候補 | 仕組み | OS | 窓 | reactor の判定との一致 | 「見つけた版」 |
| --- | --- | --- | --- | --- | --- |
| ㋐ reactor と同じ呼び出しを先に自分で呼ぶ（`TryCreatePackageDependency`→`AddPackageDependency`） | OS の解決そのもの | Windows 11 から。Windows 10 でも `areka.exe` を起動できるようにするには関数を実行時に引く | 出ない【確認済み: API は HRESULT を返すだけ】 | 同じ引数なら同じ答え（確かめてから reactor が呼ぶまでのあいだに消された場合だけずれる） | 在るとき: `AddPackageDependency` が返すパッケージの正式名から読める。無い・足りないとき: 分からない（同じ `NOT_RESOLVED`） |
| ㋑ `GetPackagesByPackageFamily`（`kernel32.dll`・Windows 8 から・今の利用者のパッケージ）で族の正式名を並べ、版と CPU 種別を自分で読む | 自前の判定 | Windows 10 でも呼べる【確認済み: Learn の Requirements】 | 出ない | OS の解決の決まりを自前でなぞる。食い違うと reactor の `MessageBoxW` を踏む | 無い・足りない・在るを分けて記録できる（Requirement 8 の 4 の「見つけた版と要る版」） |
| ㋒ ㋑で記録の中身を作り、㋐を門にする | 両方 | ㋐と同じ | 出ない | ㋐と同じ | 分けて記録できる |

- どの候補でも、**reactor の `MessageBoxW` を止める手段は「確かめが通らなければ `run_application` を呼ばない」だけ**。確かめてから reactor が呼ぶまでのあいだにランタイムが消された場合の窓は残る（Requirement 8 の 3 の「1 つも出さずに」を字のとおりに満たすことはできない）。
- 要る版（2.6.4）と族の名は reactor の非公開の定数なので、areka 側に同じ値を持つことになる。reactor の版を上げたときのずれは Requirement 10 の 3 の一覧の項目になる。
- Requirement 8 の 8（同じ CPU 種別）は、㋐なら reactor と同じ `std::env::consts::ARCH` の読み分けで、㋑なら正式名の CPU 種別の欄で満たせる。

### 4.3 exe の隣に置く DLL【確認済み】

- 入れてあるランタイムを使う形（同梱しない形）で、reactor 0.101.0 が exe の隣に求めるファイルは無い（ブートストラップの DLL を使わない）。**【仮定 6】の「配布 zip に足すファイルは無い」は、ランタイムを見つける道については成り立つ**。
- 同梱の形（`windows-reactor-setup`）は、exe の隣に 32 個のファイルと言語ごとのフォルダ（`runtime.txt`）を置き、マニフェストに目印を埋める。この spec の範囲の外（Requirement 8 の 9）。
- 通知アイコンで生かす形を選ぶ場合は、`.ico` のファイルの道が要る（3.4）。zip に `.ico` を足すか、書ける置き場へ書き出すかの決めが要り、Requirement 8 の 10・11 に触れる。

## 5. WinUI の winmd と束縛

### 5.1 出どころ【確認済み】

- crates.io には無い。`windows-default` 0.102.1 が持つのは `Windows.winmd` と `Windows.Win32.winmd` だけ。`windows-reactor` のクレートにも winmd は入っていない（生成済みの束縛 `src/native/bindings.rs` 31,554 行が入っている）。
- 上流の `crates/tools/reactor-metadata/winmd/`（27 ファイル・`Microsoft.UI.Xaml.winmd` 1.63 MB・`Microsoft.UI.winmd` 0.29 MB ほか）は、NuGet から写したもの。上流の道具 `tool-reactor-metadata`（`src/main.rs`）が `microsoft.windowsappsdk` 2.6.4 の nuspec から `Microsoft.WindowsAppSDK.Foundation`・`.WinUI`・`.InteractiveExperiences` の版を読み、それぞれの `metadata/*.winmd` を写す。`extras.winmd` だけは上流が自分で書いた定義（`extras.rdl`）から作る。
- NuGet の `Microsoft.WindowsAppSDK` 2.6.4 は実在する（2026-10-27 更新）。`Microsoft.WindowsAppSDK.WinUI` の最新は 2.7.2（2026-12-08）。

### 5.2 ライセンス

- NuGet のパッケージのライセンスは「MICROSOFT SOFTWARE LICENSE TERMS — MICROSOFT WINDOWS APP SDK」【確認済み: nuget.org の License のページ】。MIT ではない。再配布できる物の節は「アプリと一緒に置かれるファイル」を挙げており、winmd・ヘッダーについての文は見当たらない【未確認: 全文は読んでいない。要約で確かめた範囲】。
- 上流リポジトリ（`microsoft/windows-rs`）は根に `license-mit`・`license-apache-2.0` を持つが、`reactor-metadata` のフォルダに winmd のライセンスの表示は無い【確認済み: 木の一覧】。
- 束縛（winmd から作った Rust のコード）は、同じ winmd から作った束縛を `windows-reactor` 自身が `MIT OR Apache-2.0` のクレートに入れて配っている。
- 決めが要るのは「winmd のファイルそのものを areka のリポジトリに置くか」。置けば Microsoft Software License Terms の物をリポジトリで配ることになる。

### 5.3 今の束縛の決まりとの突き合わせ

- 上流は WinUI の束縛を `windows_bindgen::builder().input(WINMD).input_default().implements([…]).compose("Microsoft.UI.Xaml.Application").dead_code().filter_file(…)` で作る【確認済み: `crates/tools/reactor/src/main.rs` 686〜699 行】。**`.full()` も `.modules()` も使っていない**。絞りの書き方（`bindings.txt`）は `Microsoft::UI::Xaml::Controls::Primitives::IFlyoutBase::{add_Closed, Hide, put_Placement, …, ShowAt}` のような「インターフェース::{メソッド}」で、areka の今の指示書と同じ形。
- 先進坑の `.full().modules()` は、クラスの側にメソッドを出すための選び方だった（brief）。上流と同じく排他のインターフェースへ `cast` して呼ぶ形にすれば、`--full`・`--modules` を書かない今の決まりのまま作れる見込み【未確認: areka の指示書で実際に作っていない】。
- **今の決まりから外れるのは 1 点**: 「名前は生成器が引くメタデータ（`windows-default` 0.102）にあるものだけ」。WinUI の型は `--in <winmd の置き場> --in default` を要る。Requirement 7 の 5 の例外は、この 1 点に絞れる見込み。
- 自前で `Application` を立てない形（`App::run_application` に任せる形）なら、`--compose`・`--implement` は要らない。イベントの受け手（`TypedEventHandler` など）は束縛が作る。
- `windows-bindgen` の版: 本線は 0.103（`Cargo.lock` は 0.103.1）、先進坑は `=0.101.0`、上流はリポジトリの中の版。0.103.1 で WinUI 2.6.4 の winmd を読めるかは未確認（設計で 1 回作って確かめる）。同じ版で作れれば Requirement 7 の 6 は「同じ版」と書ける。

### 5.4 winmd の置き方の候補

| 置き方 | 段 `bindings drift check` | ネット | ライセンス | 備考 |
| --- | --- | --- | --- | --- |
| winmd をリポジトリにコミットする（使う分だけ） | 今のまま回る | 要らない | Microsoft Software License Terms の物をリポジトリに置く | `Microsoft.UI.Xaml.winmd`＋`Microsoft.UI.winmd`＋参照先で 2 MB 前後 |
| 取り寄せて `target\` の下に置く（NuGet から・版を固定） | 取り寄せた後でだけ回る。全体テストの最初の段 `sample fetch` と同じ並びに足す形 | 取り寄せの段だけ（「テストは通信しない」は保てる） | 置かない | 取り寄せ先が落ちると `bindings drift check` が回らない |
| 束縛だけコミットし、winmd が無ければその指示書の確かめを飛ばす | 弱まる（黙って飛ぶ道が出来る） | 作り直すときだけ | 置かない | Requirement 7 の 3（食い違えば赤）と合わない |

## 6. 依存の監査（`cargo deny`・`cargo about`）

- `windows-reactor` 0.101.0 が引くクレート【確認済み: 公開の `Cargo.toml`・`Cargo.lock`】: `windows-collections`（`std`）・`windows-core`・`windows-future`・`windows-reference`（`std`）・`windows-threading`・`windows-time`・`windows-window`、その先に `windows-link`・`windows-result`・`windows-strings`。どれも 0.101.0。
- 今の `Cargo.lock` に無くて足されるのは 6 個: `windows-reactor`・`windows-window`・`windows-future`・`windows-reference`・`windows-threading`・`windows-time`。`windows-collections` は今は `wintf` の開発専用の依存だけで、本番の木へ入る。
- ライセンスは全部 `MIT OR Apache-2.0`【確認済み】。`deny.toml` の `allow` と `about.toml` の `accepted` に在るので、Requirement 1 の 9 の分岐（一覧を広げる承認）には入らない見込み。`[sources]` も crates.io だけなので通る。
- `windows-core` は 0.101.0 の 1 つに解決される見込み（reactor の指定は `0.101.0`・本線は `0.101`）。Requirement 1 の 5 は `cargo tree -d` で確かめられる。
- `rust-version` は `windows-reactor`・`windows-window` が 1.95。この机は 1.100.1。
- 【未確認】RustSec の勧告（`cargo deny check advisories`）と、`cargo about generate` の実走。依存を足してから回す。
- `tech.md` の今の文で、依存を足すと合わなくなる所: 「`windows-future` はどの crate も引かない」「`windows-collections` 0.101 は `wintf` の `[dev-dependencies]` だけ」。Requirement 1 の 3 の書き換えの対象。
- winmd は cargo の依存ではないので `THIRD-PARTY-NOTICES.md` には載らない（`tech.md` の検体の項と同じ事情）。

## 7. 要件と今の資産の対応表

印: **在る**＝今の資産で足りる／**無い**＝新しく作る／**制約**＝今の作りか外部の作りが要件の形を縛る／**不明**＝設計で調べる。

| 要件 | 今の資産 | 差 |
| --- | --- | --- |
| 1.1〜1.4・1.6・1.10 クレートと依存の登記 | `areka-mcp` の型・`publish = false # 理由` の決まり・`rmcp` の `=` 固定の書き方 | **無い**: `crates/areka-reactor/`・`tech.md`／`structure.md` の節 |
| 1.5 `windows-core` を 1 つの版に | 本線は 0.101 | **在る**（見込み・6 章） |
| 1.7 補助 exe・中継の木に入れない | どちらも `areka` に依存しない leaf | **在る**（`areka` と `areka-reactor` だけが引く形なら並びだけで満たせる） |
| 1.8・1.9 監査 | `tools/test-all.ps1 -License` | **在る**（6 章） |
| 2.1・2.2 別スレッドで起こす・主スレッドで待たない | `spawn_actor`・`WinApp` の後の並び | **無い**: 起こす位置。**制約**: 2.2 は在否の確かめを主スレッドの外で行う形を求める |
| 2.3〜2.5 状態と記録 | — | **無い**: 状態の型 |
| 2.6 プロセスに 1 本 | — | **無い** |
| 2.7 役割名 | `thread_roles` のフック | **在る**（`spawn_actor` を通せば `actor:<名>`） |
| 2.8 見える物を出さない | — | **制約**: 3.4（生かす手段が通知アイコンか開いた窓だけ）と衝突 |
| 2.9 窓を作らない走りで起こさない | `--help`・`--offline-dump` は `WinApp` より前で戻る | **在る**（並びだけ） |
| 3.1・3.2 止める位置・同じ順 | `finish_after_run`・`session_end::end_session_within` | **制約**: 終了の道が 2 本（2.1）。本体の物を `areka-session` の側から止める口が無い |
| 3.3 開いている部品を閉じ「止まった」を返す | — | **無い** |
| 3.4・3.5 待ちの上限 | `WaitBudget`・3 秒の定数 2 つ | **無い**: 上限つきの join（本番のコードに無い）。**不明**: 3 秒を分け合うのか別枠か |
| 3.6 止める相手が無いとき | — | **無い** |
| 3.7 異常な終わりの検知 | `ActorHandle::join` は panic を `Err` に写す | **制約**: 3.7 章（呼び戻しの中の panic はプロセスごと止まる） |
| 3.8 文書 | `doc/COMPAT_ARCHITECTURE.md`・`structure.md` が終了の順に触れている | **不明**: 書く先 |
| 4.1 送った順に実行 | — | **無い**。**制約**: 送り口は自分の束縛の `DispatcherQueue::TryEnqueue`（reactor の公開の口に無い・3.5） |
| 4.2・4.3 結果を主スレッドへ | 2.3 章の 2 本 | **制約**: 4.3 の読み方で選べる道が変わる |
| 4.4〜4.6・4.8〜4.11 ちょうど 1 回・待たない・預かる・捨てる | `areka_actor::reply_channel`（落ちれば `Dropped`） | **無い**: 橋の帳簿（決定論テストで固定する中心） |
| 4.7 主スレッドが塞がっているあいだ | reactor は別スレッドで描き続ける | **制約**: 2.3 章（OS の輪の中で配られうる） |
| 4.12 スレッドをまたぐ値 | `Send + 'static` の決まり（`areka-actor`） | **制約**: `DispatcherQueueHandler` は `Fn() + Send + Sync + 'static` を求める。WinUI の物は reactor のスレッドの `thread_local` に持つ形（先進坑・上流の `local.rs` と同じ） |
| 5.1〜5.8 土台の窓と出し方 | 上流の `transient_menu.rs`（非公開・読むだけ）・先進坑の記録・wintf のツールチップ（ECS の外に OS の窓を持つ前例） | **無い**: 全部。**不明**: 絵・操作（押す・Esc・外を押す）は先進坑で見ていない |
| 6.1〜6.3・6.7・6.8 境界 | `areka-mcp` の「外部の型を公開の口に出さない」 | **無い** |
| 6.4 公開の口 | `bindings api guard` | **在る**（束縛の型）／**無い**（`windows-reactor` の型の見張り・2.6 章） |
| 6.5 見張りの対象 | 指示書から自動で拾う | **在る** |
| 6.6 WinUI3 を呼ぶコードは `areka-reactor` だけ | — | **無い**: 見張り方（決まりだけにするか字面の検査を置くか） |
| 7.1〜7.3 束縛 | `tool-bindings`・`--check` | **在る**（道具）／**無い**（指示書・winmd の置き場） |
| 7.4 出どころとライセンスの記録 | 検体の README の前例 | **無い**。**不明**: ライセンスの読み（5.2 章） |
| 7.5・7.6 例外と版 | `tech.md`「Windows の API の束縛」 | **制約**: `--in` の 1 点（5.3 章） |
| 7.7 x64 と arm64 | reactor は `aarch64` の分岐を持つ | **不明**: arm64 の組み立ては未確認 |
| 8.1・8.2・8.4・8.8 在否の確かめ | — | **無い**（4.2 章の候補） |
| 8.3 窓を 1 つも出さない | `alert.rs` は `AREKA_NO_ALERT` で抑えられる | **制約**: reactor の `MessageBoxW` は止められない（3.2 章）。Windows 10 の読み込みの失敗の窓（3.3 章）は**不明** |
| 8.5 今の機能は今までどおり | reactor の外は触らない | **在る** |
| 8.6・8.7 台詞 | kanade の `SstpSend`・`SstpNotify`（MCP だけが使う） | **無い**: 本体から話させる口・「1 回の起動につき 1 回」の帳簿。台詞の出どころは未決（2.5 章） |
| 8.9〜8.11 zip | `tools/package.ps1` の許可表 | **在る**（ランタイムの道）／**制約**（通知アイコンの `.ico`・4.3 章） |
| 9.1〜9.7 最小の消費者 | 環境変数の入口の前例（`AREKA_APP_SMOKE_EXIT_MS`）・MCP の独自ツールの前例 | **無い**。**制約**: reactor の `Menu` は座標を指定して出せないので、部品は自分の束縛の `MenuFlyout` で組む |
| 10.1〜10.5 測りと記録 | `areka::perf` の報告・`tools/package.ps1` | **無い**: 測りの手順。10.3・10.4 の材料は 3 章 |
| 11.1 決定論テスト | 兄弟ファイルの `*_tests.rs`・`log-capture-kit` | **無い**。状態・帳簿・在否の答え・待ちの打ち切りを WinUI から切り離した純粋な部品にする必要 |
| 11.2 ランタイムの無い机で緑 | `cargo test --workspace` | **制約**: テストの exe も reactor を結ぶ（Windows 11 の机なら読み込める） |
| 11.3〜11.7 実機の確かめ | `real-run-kit`・排他テストの机・`target\` の決まり | **無い**。11.7 は在否の答えの差し替えが要る |
| 11.8 arm64 | `tools/package.ps1 -Arch arm64` | **不明** |

## 8. 実装の形の案

どの案も新しいクレート `crates/areka-reactor/` を作る（Requirement 1 の 1）。違いは「XAML の `Application` を誰が立てるか」と「何で生かすか」。既存のクレートを広げるだけの形（`crates/areka` や `areka-session` の中に WinUI のコードを置く）は Requirement 6 の 6 と合わないので、案に入れていない。

### 案 A: `App::run_application` を包む（生かすのは通知アイコン）

- `areka-reactor` は `spawn_actor("reactor", …)` のスレッドで `App::run_application::<土台の Application>` を呼ぶ。`Application::create` の中で自分の束縛の `DispatcherQueue` を取り、橋の入口にする（先進坑と同じ）。生かすために通知アイコンを 1 つ宣言する。
- 合う点: `windows-reactor` を公開の入口のまま使う（Requirement 1 の 2）。後続の `reactor-settings-window` が同じ `Application` に窓の枠を足せる。`tasktray-icon` の通知アイコンが同じ宣言に乗る。
- 合わない点: 利用者に見える物（通知アイコン）が出る＝Requirement 2 の 8・Introduction の「利用者に見える動きは変わらない」・`tasktray-icon` との境（Adjacent expectations「この spec は通知アイコンを出さない」）を変えることになる。`.ico` のファイルの道が要る（4.3 章）。reactor の起動の道がそのまま入るので、3.2 章（`MessageBoxW`）と 3.3 章（Windows 11 の取り込み）を areka が引き受ける。

### 案 B: `areka-reactor` が XAML の `Application` を自分で立てる（`App::run_application` を呼ばない）

- 3.8 章の約 330 行（`run`・`app_shim`・ランタイムの見つけ方）に当たるものを自分の束縛で持ち、`DispatcherShutdownMode::OnExplicitShutdown` で生かす。
- 合う点: 見える物を出さずに生かせる（Requirement 2 の 8）。ランタイムを見つける呼び出しを自分で持つので、窓を出さず、関数を実行時に引けば Windows 10 でも `areka.exe` を起動できる。panic の境を自分で決められる。
- 合わない点: Requirement 10 の 4 は「自前で立てる形は見積もりだけ・実装しない」と書いている＝要件を変えることになる。土台が `windows-reactor` の入口を使わないので、この spec で `windows-reactor` を依存に足す理由が薄くなる（Requirement 1 の 2）。**XAML の `Application` はプロセスに 1 つで、既に在る土台へ reactor のコンポーネントを載せる公開の口は無い（3.5 章）ので、後続の `reactor-settings-window` が reactor の宣言的な窓を同じプロセスで使えなくなる**（上流が口を足すまで）。

### 案 C: 土台の部品を入口から切り離し、本番で起こすのは「生かす物」が在るときにする

- 状態・橋の帳簿・在否の確かめ・終了の順は、reactor の入口に依らない純粋な部品として `areka-reactor` に置く（Requirement 11 の 1 が求める形と同じ）。reactor のスレッドの中身は案 A と同じ `App::run_application`。
- 本番では、生かす物（`tasktray-icon` の通知アイコン）を持つ spec が着地するまで reactor を起こさない。この spec の実機の確かめ（最小の消費者）は、確かめの走りでだけ通知アイコンを宣言して起こす。
- 合う点: 利用者に見える動きを変えない。`tasktray-icon` との境を変えない。Requirement 10 の 2（起こす時機の判定）の測りはこの形でも取れる。
- 合わない点: Requirement 2 の 1（areka の起動で起こす）と Desired Outcome の 1 行目が、この spec の着地の時点では「確かめの走りでだけ」になる。本番の道で reactor が動くのは後続の spec から。3.2・3.3 章は案 A と同じく引き受ける。

### どの案でも同じに要るもの

- 在否の確かめ（4.2 章）を reactor を起こす前に通す。
- 終了の 2 本の道（2.1 章）の両方に止める位置を置く。
- 上限つきの待ち（止まらなければ記録して先へ進む）。
- 橋の帳簿（預かり・ちょうど 1 回・捨てた記録）を WinUI から切り離して決定論テストで固定する。

## 9. 規模とリスク

推奨の根拠には使わない。見立ての記録として置く。

| 案 | 規模 | リスク | 一言 |
| --- | --- | --- | --- |
| A | L | High | 新しい 2 本目の UI スレッド・プレビューの外部クレート・対応 OS と `MessageBoxW` を引き受ける |
| B | L | High | XAML の `Application` の合成と寿命を自分で持つ。後続の spec の前提（reactor の窓）を変える |
| C | L | High | A と同じ技術の山に、本番で起こす時機の決めが加わる |

共通の高いリスク: ⑴ Windows 10 での起動（3.3 章・未確認） ⑵ reactor の中の panic がプロセスごと止める（3.7 章） ⑶ プレビューの版上げで非公開の作りが変わる（3.1・3.5 章） ⑷ 絵と操作を先進坑で見ていない（Requirement 5）。

## 10. 要件討議へ上げる決めごと

答えで要件の文か範囲が変わるものだけを挙げる。

1. **生かす手段（【仮定 2】は成り立たない）**。窓も通知アイコンも無い reactor のアプリケーションは最初の見回りで終わる（3.4 章）。選べる形は 8 章の案 A（この spec で通知アイコンを出す＝Requirement 2 の 8 と `tasktray-icon` との境を変える）・案 B（自前で立てる＝Requirement 10 の 4 と `reactor-settings-window` の前提を変える）・案 C（本番では生かす物が在るときだけ起こす＝Requirement 2 の 1 を変える）。ほかに「reactor の窓を開いてすぐ隠す」形もあるが、開くと必ず前面を取り、タスクバーに一瞬出る。
2. **Windows 10 の扱い**。reactor 0.101.0 の起動の道は Windows 11 からの API を静的に取り込む（3.3 章）。選べる形: ⒜ Windows 10 でも `areka.exe` は起動し、土台は「使えない」で続ける（取り込みを遅らせる結び方が効くかは未確認・案 B なら関数を実行時に引ける） ⒝ `areka-reactor` を別の DLL か別のプロセスにして要るときだけ読む（zip に足すファイルが増える＝Requirement 8 の 10・11） ⒞ areka の対応 OS を Windows 11 へ上げる（`README.md`・`dist/README.txt`・`tech.md` の対応 OS の文を変える）。⒜を選ぶなら、Requirement 8 に「Windows 10 では使えない」の道と、`areka.exe` の取り込み表の条件（`tools/package.ps1` の判定）を足すことになる。
3. **在否の確かめ方と、残る窓**。4.2 章の ㋐・㋑・㋒。どれを選んでも、確かめてから reactor が呼ぶまでのあいだにランタイムが消された場合の `MessageBoxW` は残る。Requirement 8 の 3 の「1 つも出さずに」をこの残りを含めてどう書くか。Requirement 8 の 4 の「見つけた版と要る版」を記録するなら ㋑ か ㋒ が要る。
4. **Requirement 11 の 7（無い道の再現）の入口**。ランタイムの入った机で「無い」を再現するには在否の答えを差し替える。本番の exe に環境変数の入口を持つか（`AREKA_` の名前空間）、確かめの走りの入口（Requirement 9 の 3）と 1 つにまとめるか。
5. **Requirement 3 の 7（異常な終わりの検知）の範囲**。検知できるのは `run_application` が `Err` で戻る場合と静かに戻る場合だけで、reactor の中の `unwrap` が呼び戻しの中で panic すると areka ごと止まる（3.7 章）。要件の文を検知できる範囲に絞るか、止まる場合があることを要件に明記するか。
6. **橋の戻り道（Requirement 4 の 3・4 の 7 の読み方）**。2.3 章の 2 本。「次の画面更新の刻みで汲む」形（今の kanade・MCP と同じ）を 4 の 3 が許すか。許さないなら `spawn_ui` の形になり、主スレッドが OS のメニューの中に居るあいだにも結果が届きうる（4 の 7 の「空いたときに」との関係を決める）。
7. **止める位置と持ち主**。終了の道が 2 本ある（2.1 章）。reactor の取っ手を本体（`crates/areka`）が持って `BodySystems` に終了の口を足すか、`areka-session` が `areka-reactor` に依存して持つか（Requirement 6 の 3 は逆向きだけを禁じている）。待ちの上限は SHIORI の 3 秒・書き込みの 3 秒と分け合うのか、別の枠か（【仮定 4】）。
8. **winmd の出どころと置き方（【仮定 7】）**。出どころは NuGet（上流のリポジトリはその写し）。ライセンスは Microsoft Software License Terms（5.2 章）。置き方は 5.4 章の 3 つ。束縛の決まりの例外は `--in` の 1 点に絞れる見込みなので、Requirement 7 の 5 と【仮定 7】の「先進坑の形（`.full().modules()`）が今の決まりの例外になる」は書き直せる。
9. **使えないことを伝える台詞（【仮定 5】）**。brief の前例（`write_failure.rs`）は台詞の道ではなかった（2.5 章）。選べる形: ⒜ areka が台本を持ち、kanade の `SstpSend` の道で今のゴーストに話させる（どのゴーストでも出る。ゴーストの口調にならない） ⒝ areka だけのイベントを `SstpNotify` の道で送り、ゴーストが返した台本を再生する（答えるのは辞書を持つゴーストだけ＝emo2 の辞書の持ち場に及ぶ。§8 の前例「areka 独自のイベントを作っても受ける辞書が無い」とは逆向きの決めになる） ⒞ この spec は記録だけにし、台詞は最初の本番の消費者（`reactor-popup-menu`）で決める。⒜⒝ は、MCP の中に閉じている `ask_kanade` を本体のほかの所から使える形にする変更を伴う。
10. **最小の消費者の起こし方（【仮定 8】）**。環境変数・MCP の独自ツール（`doc/ssp-mcp/areka-tools.md` の手順のファイルを触るので、MCP の独自ツールを足す spec と同じウェーブに置けない）・起動オプション。案 C を選ぶ場合は、確かめの走りが通知アイコンを宣言することも同じ入口に乗る。
11. **`windows-reactor` の型が公開の口に出ない見張り**。今の `bindings api guard` は束縛の型だけを見る（2.6 章）。Requirement 6 の 4 の後半を、見張りを広げて守るか、`areka-reactor` の中の検査で守るか、決まりとして書くだけにするか。
12. **reactor が起動時に行うプロセス全体の操作を受け入れるか**。`SetProcessDpiAwarenessContext`（戻り値は捨てる）・reactor のスレッドの STA・`eprintln!` の記録（tracing に乗らない）。受け入れるなら Requirement 10 の 3 の一覧に載せる。
13. **arm64（【仮定 10】）**。reactor は `aarch64` の分岐を持つが、組み立ても実機も確かめていない。開発者の机に arm64 のランタイムは無い。

## 11. 設計の段へ持ち越す調べ（Research Needed）

- `windows-reactor` を結んだ `areka.exe` の取り込み表（`tools/package.ps1` の `Read-PeInfo`）に `api-ms-win-appmodel-runtime-l1-1-5.dll` が静的に載るか。載る場合、リンカの遅延読み込み（`/DELAYLOAD`）が `raw-dylib` の取り込みに効くか。
- Windows 10 の機械（または仮想機械）で、その `areka.exe` が起動するか。
- `windows-bindgen` 0.103.1 が WinUI 2.6.4 の winmd を `--in` で読み、`--full`・`--modules` なしで要る型（`DispatcherQueue`・`DesktopWindowXamlSource`・`MenuFlyout`・`IFlyoutBase`・`Grid` ほか）を作れるか。使っていない名前の警告 0 を保てるか。
- NuGet のライセンスの全文で、winmd をリポジトリに置くことが許されるか。
- `TryCreatePackageDependency` が、版が足りないときに返す値（`NOT_RESOLVED` と同じか）。
- `AddPackageDependency` を areka と reactor が 1 回ずつ呼ぶ形（プロセスに依存が 2 つ）で困ることが無いか。
- reactor のスレッドを止めた後、同じプロセスで `Application::Start` をもう一度呼べるか（Requirement 2 の 6 は起こし直さないと決めているが、最初に使うまで起こさない形の判定の材料になる）。
- 主スレッドが `TrackPopupMenuEx` の中に居るあいだに `spawn_ui` の handler が呼ばれるか、World の借りと当たらないか。
- 部品の絵と操作（押す・Esc・外を押す・別のアプリへ移る）。先進坑は矩形と前面の窓だけを見た。
- areka が決めているプロセスの DPI の扱いと、reactor の `SetProcessDpiAwarenessContext` の値が同じか。
- `cargo deny check`・`cargo about generate` の実走と、arm64 の組み立て（`tools/package.ps1 -Arch arm64`）。
- 重さ（Requirement 10 の 1）。先進坑の「起動まで 65 ms・開くまで最長 16 ms」は debug の使い捨ての形の値。

## 出典

- `windows-reactor` 0.101.0 の公開ソース（crates.io・コミット `ac9f713f12ba61f08ad93636c7b5d602988b8320`・`crates/libs/reactor`）: `src/lib.rs`・`src/application.rs`・`src/native/app/mod.rs`・`src/native/app/application.rs`・`src/native/app_shim.rs`・`src/native/bootstrap.rs`・`src/native/transient_menu.rs`・`src/native/notifyicon/mod.rs`・`src/native/local.rs`・`src/component/messaging.rs`・`src/window.rs`・`readme.md`・`Cargo.toml`
- `windows-link` 0.101.0 `src/lib.rs`（`link!` の展開）・`windows-bindgen` 0.103.1 `src/cli.rs`（引数）・`windows-default` 0.102.1（中身）
- 上流リポジトリの同じコミット: https://github.com/microsoft/windows-rs/tree/ac9f713f12ba61f08ad93636c7b5d602988b8320/crates/tools/reactor-metadata （`src/main.rs`・`winmd/`）・`crates/tools/reactor/src/main.rs`・`crates/tools/reactor/src/bindings.txt`・`crates/libs/reactor-setup/readme.md`・`assets/runtime.txt`
- https://crates.io/api/v1/crates/windows-reactor （版の一覧）
- https://docs.rs/windows-reactor/0.101.0/windows_reactor/struct.App.html ・ https://docs.rs/windows-reactor-setup/latest/windows_reactor_setup/
- https://github.com/microsoft/windows-rs/issues/5367 ・ https://github.com/microsoft/windows-rs/issues/5403
- https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-trycreatepackagedependency
- https://learn.microsoft.com/en-us/windows/win32/api/appmodel/nf-appmodel-getpackagesbypackagefamily
- https://learn.microsoft.com/en-us/windows/apps/desktop/modernize/framework-packages/use-the-dynamic-dependency-api
- https://learn.microsoft.com/en-us/windows/apps/windows-app-sdk/ （Windows 10 1809 からの対応）
- https://www.nuget.org/packages/Microsoft.WindowsAppSDK/2.6.4 ・ https://www.nuget.org/packages/Microsoft.WindowsAppSDK.WinUI ・ https://www.nuget.org/packages/Microsoft.WindowsAppSDK.WinUI/2.6.4/License

## 12. 要件討議の結果（2026-12-09）

上の 1〜11 章は討議の前の要件に対する分析で、要件の番号と文は討議の前のもの。討議で確定した決めは `requirements.md` の末尾「要件討議で確定した決め」が正本。ここには、討議で追加に調べた事実と、設計へ渡す項目だけを書く。

### 12.1 `windows-reactor` は WinUI3 とどう結んでいるか【確認済み: crates.io の 0.101.0 のソース・上流のコミット `ac9f713f` の木】

- **束縛だけで結んでいる**。クレートの依存は `windows-core`・`windows-collections`・`windows-future`・`windows-reference`・`windows-threading`・`windows-time`・`windows-window` の 7 つで、WinUI のクレートも WinUI の DLL の取り込みも無い。`build.rs` も無い。
- WinUI3 の型は、クレートの中の生成済みの束縛 `src/native/bindings.rs`（31,554 行・非公開の `mod native` の下）に在る。WinRT の型の投影（クラスの名を持つ `RuntimeName` の impl が 239 個）で、実行時に `windows-core` の `RoGetActivationFactory`（`src/imp/factory_cache.rs`）でクラスの名から起こす。束縛の中の `link!`（28 個）は OS の DLL（`user32`・`kernel32`・`ole32`・`shell32`・`advapi32`・`shlwapi`・API セット 2 つ）だけ。
- WinUI の DLL がプロセスから見えるのは、起動のときの `AddPackageDependency` が Windows App Runtime のパッケージをプロセスのパッケージの並びへ足すから（3.2 章）。リンクの時点で WinUI に結ぶものは無い。
- 束縛は非公開なので、areka からは使えない。areka は自分の束縛を持つ（要件 7 の 1）。

### 12.2 上流は winmd をどう扱っているか【確認済み: 上流の `crates/tools/reactor-metadata/src/main.rs`・`crates/tools/reactor/src/main.rs`・木の一覧】

- winmd は**リポジトリに置いてある**: `crates/tools/reactor-metadata/winmd/` に 27 ファイル・合計 2,511,016 バイト（`Microsoft.UI.Xaml.winmd` 1,634,616・`Microsoft.UI.winmd` 294,720・`Microsoft.Web.WebView2.Core.winmd` 143,200 ほか）。リポジトリの根のライセンスは MIT と Apache-2.0 で、このフォルダに別のライセンスの表示は無い。同じリポジトリは Windows の winmd（`crates/libs/default/Windows.winmd`・`Windows.Win32.winmd`）も置き、`windows-default` として `MIT OR Apache-2.0` で crates.io へ出している。
- winmd を取り直すのは道具 `tool-reactor-metadata` を手で回したときだけ（NuGet の `microsoft.windowsappsdk` 2.6.4 から写す。版の定数が `windows-reactor` の `RUNTIME_VERSION` と食い違えば止まる）。ビルドとテストは通信しない。
- 束縛は道具 `tool-reactor` が `windows_bindgen::builder().input(<winmd の置き場>).input_default()…filter_file(…)` で作り、クレートの中へコミットする。crates.io へ出るのは束縛だけ。

### 12.3 決め（議題 4）

上流と同じ形を取る: 固定した `windows-reactor` の版に対応する上流のコミットから winmd を写してリポジトリに置き、今の `tool-bindings` の指示書に入力として書く。取り寄せの段・ハッシュの照合・通信は足さない。段 `bindings drift check` は今のまま回る。5.4 章の表では 1 行目（リポジトリにコミット）に当たり、出どころを NuGet でなく上流のリポジトリにする。

### 12.4 設計へ渡す項目

- 在否の確かめ方（4.2 章の ㋐・㋑・㋒）と、Windows App Runtime の入った机で「無い」を再現する入口。
- 橋の戻り道（2.3 章の 2 本）。要件 4 の 3 は「見回りに依らない・持ち越さない」で、どちらの道も候補に残る。
- reactor のスレッドを止める位置と取っ手の持ち主（終了の道は 2 本・2.1 章）。Windows の終了の道では SHIORI の待ちと同じ 3 秒の予算を分け合う。
- 通知領域のアイコンの絵の渡し方。上流は `.ico` のファイルの道を求め、読めないと panic する（3.4 章）。絵は `areka.exe` に埋めてある物と同じにする（要件 2 の 11）。配布 zip にファイルを足す形は開発者の承認が要る（要件 8 の 11）。
- `windows-reactor` の型が `areka-reactor` の公開の口に出ないことの見張り方（今の `bindings api guard` は束縛の型だけを見る）。
- 上流が起動のときに行うプロセス全体の操作（`SetProcessDpiAwarenessContext`・STA・`eprintln!`）と、areka が決めている値との突き合わせ。
- `windows-bindgen` 0.103 が WinUI の winmd を `--in` で読み、`--full`・`--modules` なしで要る型を作れるか。写す winmd はどれだけ要るか（27 ファイルの全部か、使う型から届く分だけか）。
- arm64 の組み立て（`tools/package.ps1 -Arch arm64`）。
- 11 章の残りの調べ（Windows 10 の 2 項は、対応する OS を Windows 11 以降へ上げたので要らない）。

## 13. 設計の段の調べと決め（2026-12-10）

設計（`design.md`）を書く段で調べた事実と、決めの理由を置く。決めの正本は `design.md`。

### 13.1 要約

- **Feature**: `reactor-foundation`
- **Discovery Scope**: Complex Integration（新しいクレート＋プレビューの外部クレート＋ 2 本目の UI スレッド）。調べは full。
- **Key Findings**:
  - `windows-bindgen` 0.103.1（本線と同じ版）が WinUI の winmd を `--in` で読み、`--full`・`--modules` なしで要る型を作れる。ただし WinUI の名前は名前空間つきで書く必要がある（短い名だと既定のメタデータの同名の型も作られて組めない）。
  - 上流の winmd のフォルダ（27 ファイル）のうち、土台の名前が届くのは `Microsoft.UI.Xaml.winmd` と `Microsoft.UI.winmd` の 2 つだけ。
  - 上流は通知領域のアイコンを Shell が断ると（`NIM_ADD` の失敗）呼び戻しの中で panic する。絵が読めないときと同じく、先に断る必要がある。
  - プロセスの DPI は wintf の `WinApp` が上流と同じ値で先に決めているので、上流の `SetProcessDpiAwarenessContext` は何も変えない。
  - 起動の失敗で `app.run()` より前に戻る道が `fn main` に 2 つ在る。reactor のスレッドを `app.run()` の直前で起こせば、起こした後の出口は終了の 2 本の道だけになる。

### 13.2 試し（`target\design-probe\`・組み立てと生成だけ・窓は出していない）

外からの取り寄せは無い。winmd は、この机の cargo の git の置き場（`windows-rs` の写し）から写した。そのフォルダの git の木のハッシュ `6e34c79412d7c464dae7e911e87fc1ce68b4bea1` は、gap 分析の段で取った上流のコミット `ac9f713f` の木の一覧（`target\gap-reactor-foundation\upstream\tree.json`）の同じフォルダのハッシュと一致し、27 ファイルの blob のハッシュも 1 つずつ一致した（合計 2,511,016 バイト）。

| 試し | 置き場 | 結果 |
| --- | --- | --- |
| 短い名の指示書（`--in winmd --in default`・`DispatcherQueue`・`MenuFlyout` ほか） | `target\design-probe\short.txt` → `out\short.rs` | 【確認済み】作れるが、`Control`・`DispatcherQueue`・`DependencyObject` ほかが `Windows.*` と `Microsoft.*` の両方で 2 回ずつ出る（同じファイルに同名の型）。使えない |
| 名前空間つきの指示書（WinUI 22 行＋Win32 9 個） | `full.txt` → `use\src\bindings.rs` | 【確認済み】1,746 行の 1 ファイル。`--full`・`--modules`・`--compose`・`--implement` なし。束縛が外へ求めるのは `windows_core` と `windows_collections`（`IVector`・6 か所）だけ |
| 組み立て（`windows-reactor = "=0.101.0"`・`windows-core` 0.101・`windows-collections` 0.101・上の束縛） | `target\design-probe\use\` | 【確認済み】x64 の `cargo check` が通る。`aarch64-pc-windows-msvc` の `cargo check` も通る（リンクは未確認）。`cargo tree` で `windows-core` は 0.101.0 の 1 つ |
| 上流の `Application` の実装（通知領域のアイコンを宣言・`create` で自分の束縛の `DispatcherQueue::GetForCurrentThread`） | 同上（`src\lib.rs`） | 【確認済み】型が合って組める |
| スレッドをまたぐ値 | 同上 | 【確認済み】束縛の `DispatcherQueue` は `Send + Sync`。`DispatcherQueueHandler::new` とイベントの受け手（`Click`・`Closed`・`Loaded`）は `Fn + Send + Sync + 'static` の閉包を直に受け、イベントは `EventRevoker` を返す |
| 使っていない名前の警告 | 同上（`dead_code` の allow を外して数えた） | 【確認済み】30 件。全部が試しのコードが呼ばなかった名前の分（Win32 の関数の引数の型・使わなかったメソッド）。生成器が勝手に足す物の警告は 0＝全部の名前を使えば警告 0 を保てる |
| winmd を減らす | `sub_two`（2 ファイル）・`sub_one`（1 ファイル） | 【確認済み】`Microsoft.UI.Xaml.winmd`＋`Microsoft.UI.winmd` の 2 つだけで、27 ファイルのときとバイトで同じ束縛が出る。`Microsoft.UI.Xaml.winmd` だけでは生成器が panic する（型が足りない） |

ソースを読んで確かめたこと:

- 【確認済み】`windows-bindgen` 0.103.1 の `expand_input`: フォルダを入力にすると、その直下の拡張子 `winmd` のファイルだけを読む（ほかのファイルは無視）。
- 【確認済み】上流の `NotifyIconBuilder::build`（`src/native/notifyicon/mod.rs`）: `LoadImageW(NULL, 道, IMAGE_ICON, SM_CXSMICON, SM_CYSMICON, LR_LOADFROMFILE)` → 受け口の窓（題 `windows-notifyicon`・クラス名 `windows-window.Window.0.101.0`・見えない）→ `Shell_NotifyIconW(NIM_ADD)` → `NIM_SETVERSION`。どれかが失敗すると `Err`。呼び手（`src/native/app/application.rs`）は `builder.build().unwrap()`。Explorer の起こし直し（`TaskbarCreated`）の出し直しも `recover().unwrap()`。
- 【確認済み】上流は絵を、宣言を初めて当てたときと、宣言の道が変わったときにだけ読む。同じ道の宣言を返し続ける限り読み直さない。
- 【確認済み】上流の `eprintln!` は、絵・文言の差し替えを Shell が断ったときの 2 か所と、`windows_cast_diagnostics` の cfg の下だけ。
- 【確認済み】`crates/wintf/src/runtime/mod.rs`: `WinApp` の初期化が `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` を呼ぶ（上流と同じ値）。
- 【確認済み】`crates/areka/src/thread_roles.rs`: スレッドの開始のフックは名簿への登録だけで、COM を初期化しない。`reactor` は `actor:reactor` になる。
- 【確認済み】`tools/bindings_api_guard.py`: 見張りの対象は指示書の出力先から自動で決まる。`tools/package.ps1` の取り込み表の拒否は CRT の DLL の前方一致だけで、`api-ms-win-appmodel-runtime-` には当たらない。zip の最上位は許可表。`tools/test-all.ps1` の `x64 workspace tests` は `cargo test --workspace`。
- 【確認済み】`crates/areka/icon/tray.ico` は 17,773 バイト（8 寸法・中身は PNG）。`icons.res` と同じ道具（`tools/app-icon.ps1`）が同じ PNG から作る。
- 【確認済み】上流の道具 `tool-reactor-metadata` の `WINDOWS_APP_SDK_VERSION` は `"2.6.4"`。

### 13.3 形の比べ

| 件 | 案 | 合う点 | 合わない点 |
| --- | --- | --- | --- |
| 主スレッドへ届ける道 | ㋐ `mpsc`＋`delivered()`＋刻みの系 | World を持つ所で届く。World が借りられているあいだ（OS のメニュー・ドラッグ）は刻みが見送られ、空いた刻みで出た順に届く。今の kanade・sylphya・MCP と同じ | 届くのは次の画面更新（最大で 1 周期の遅れ） |
| | ㋑ `spawn_ui`（`PostMessageW`） | メッセージが配られた時点で届く | handler は World を持たない。借りられないあいだの預かり・起こし直し・再入の守りを別に組むことになり、結局 ㋐ の仕組みをなぞる |
| 止める位置 | ㋐ 背景の書き込みの待ちの後に 1 回（依頼＋待ち） | 位置が 1 つ。印と利用者のデータが先に済む | OS のセッションの終了で SHIORI が予算を使い切ると、待たずに打ち切りの記録になる |
| | ㋑ 依頼を後始末の先頭で送り、待ちを ㋐ の位置に置く | 席を降ろすあいだに並んで止まるので、予算の残りが 0 でも止まり切る見込みが上がる。開いている部品が先に消える | 呼ぶ所が道ごとに 2 か所になる |
| | ㋒ 席を降ろす前に止める | — | reactor が止まらないと予算を食い、SHIORI の打ち切りと起動中の印に響く（要件 3.5 に反する） |
| 絵の渡し方 | ㋐ 本体が `include_bytes!`・一時フォルダへ書き出す | zip にファイルを足さない。読み取りだけの走りでも書ける場所 | exe が約 18 KB 増える。一時フォルダに短いあいだファイルが在る |
| | ㋑ exe の資源（組 2）から `.ico` を組み直して書き出す | exe が増えない | `RT_GROUP_ICON` から `.ico` の形へ直すコードと束縛が増える |
| | ㋒ zip に `tray.ico` を足す | 書き出しが要らない | 開発者の承認と配布の検査の変更が要る（要件 8.10・8.11） |
| 在否の確かめ | ㋒（4.2 章）＝上流と同じ 2 つの呼び出しを門に・「無い／足りない」の見分けだけ `GetPackagesByPackageFamily` | 上流と同じ答え。記録に見つけた版を出せる | `AddPackageDependency` を areka と上流が 1 回ずつ呼ぶ（困らないことは未確認） |
| 上流の型の見張り | ㋐ crate の中の字面の検査（綴りを 1 ファイルに限る） | 道具を変えない。`areka-nar` の `lib_tests.rs` と同じ型 | 型の検査ではない（綴りの在りかで守る） |
| | ㋑ `bindings_api_guard.py` を広げる | rustdoc の JSON で型として見る | 判定・較正の検体・自分の検査を変える |

### 13.4 決め

`design.md` の「主な決め」の表が正本。ここには選ばなかった形の理由だけを足す。

- **準備を reactor のスレッドの上で行う**: 在否の確かめと絵の用意は主スレッドで待てない（要件 2.2）。別のスレッドを立てる形と比べて、同じスレッドで順に行う形はスレッドが 1 本で済み、準備の時間が起動の時間の記録にそのまま入る。「reactor のスレッドを起こさず」（要件 2.13・8.2）は「上流の入口を呼ばない」と読んだ（設計討議の問い 1）。
- **帳簿を主スレッドの側に置く**: 受け口の表を主スレッドだけが持てば、reactor のスレッドがどこで終わっても（準備の失敗・入口の失敗・巻き戻り）「残っている受け口」が 1 か所で分かり、ちょうど 1 回を錠なしで保てる。reactor のスレッドの側に表を置く形は、スレッドが死んだときに表ごと失われる。
- **起こす位置を `app.run()` の直前にする**: `WinApp` の直後に起こす形は、その後の起動の失敗の戻り（窓を開けない・起動中の印を書けない）で reactor のスレッドを残したまま `fn main` が戻る。直前に起こせば、止める位置は終了の 2 本の道だけで足りる。
- **Win32 の窓は自分の束縛で作る**: 上流は `windows-window` で土台の窓を作るが、areka は束縛を crate ごとに持つ決まりなので、`windows-window` を直の依存に足さない。
- **winmd は 27 ファイルの全部**: 2 ファイルで足りるが、上流のフォルダをそのまま写せば、版を上げるときはフォルダごとの差し替えで済み、git の木のハッシュで上流と同じことが分かる。差は約 0.6 MB。

### 13.5 まとめ直し（synthesis）

- **一般化**: 「起動中の預かり」「使えないときの即答」「異常な終わりの後始末」「停止の後始末」は、どれも「残っている受け口に 1 回ずつ結果を置く」の言い換えなので、帳簿の 1 つの表と 1 つの操作にまとめた。部品の種類は `PartDescription` の列挙で受け、今は `Menu` だけを持つ（フライアウトは最初に要る spec が足す）。
- **作るか使うか**: スレッドは `areka-actor`、主スレッドの起こしは `delivered()`、役割名は今のフック、束縛は今の道具、実機の走りは `real-run-kit`、見張りは今の段。新しく作るのは帳簿・在否の読み分け・絵の用意・土台の窓・メニューの形の部品だけ。
- **削ったもの**: 見張りの道具の広げ・取り寄せの段・ハッシュの照合・新しい全体テストの段・`windows-window` の直の依存・フライアウトの形・土台を切る利用者向けの設定・起こし直し。

### 13.6 危うい所（実装の段で最初に確かめる・未確認）

- 前面を取らない土台の窓（`WS_EX_NOACTIVATE`）の上で、項目のクリックが届き、押しても前面の窓が変わらないこと。先進坑は「出て隠せた」までで、押していない。
- 外を押す・Esc で閉じる作法。この spec は「閉じたら何も選ばれなかった」を返すだけで、閉じ方は決めない。
- `AddPackageDependency` を 2 回呼ぶ形。困るなら門を `TryCreatePackageDependency` だけにする。
- `tray.ico`（PNG の中身）が `LoadImageW` で小さい寸法として読めること。読めなければ準備が断る。
- areka.exe のマニフェスト（comctl32 の申告だけ）のままで `DesktopWindowXamlSource` が動くこと。
- arm64 の最終のリンクと実機。
- OS のセッションの終了のとき、reactor のスレッドの窓が受ける `WM_ENDSESSION` と停止の順。待ちは上限つき。
- 版が足りないときの `TryCreatePackageDependency` の戻り値（「無い」と同じ値と見ている）。
- 日付つきの nightly で `windows-reactor` を含む rustdoc の JSON が作れること（段 `bindings api guard`）。

### 13.7 設計討議へ上げる問い

`design.md` の「Open Questions / Risks」の 1〜10 が正本。

### 13.8 参照した手引き

- スキル `kiro-spec-design` の `rules/`（`design-principles.md`・`design-discovery-full.md`・`design-synthesis.md`・`design-review-gate.md`）と、ひな形 `.kiro/settings/templates/specs/design.md`・`research.md`。
- steering: `tech.md`（「Windows の API の束縛」・フルテスト・環境変数）・`structure.md`（`areka-mcp`・`areka-actor`・本体・`tool-bindings`・`real-run-kit` の節）・`logging.md`。

### 13.9 出典（この章で足した分）

- `windows-reactor` 0.101.0 の公開ソース: `src/application.rs`・`src/native/app/mod.rs`（`run`・`initialize_ui_thread`・`queue_exit`）・`src/native/app/application.rs`・`src/native/notifyicon/mod.rs`・`src/native/transient_menu.rs`・`src/native/bootstrap.rs`
- `windows-bindgen` 0.103.1 の公開ソース: `src/lib.rs`（`expand_input`・`dead_code`）・`src/cli.rs`
- この作業木: `crates/areka/src/main.rs`・`crates/areka-session/src/session_end.rs`・`body_systems.rs`・`smoke_exit.rs`・`crates/areka-actor/src/{lib,ui,spawn,delivery}.rs`・`crates/wintf/src/ecs/world/{tick_wake,tick_waker}.rs`・`crates/wintf/src/runtime/mod.rs`・`crates/tool-bindings/src/main.rs`・`tools/bindings_api_guard.py`・`tools/package.ps1`・`tools/test-all.ps1`・`crates/areka/icon/README.md`
- この机の cargo の git の置き場の `windows-rs` の写し（`crates/tools/reactor-metadata/winmd`・木のハッシュ `6e34c794…`）

## 14. 設計討議の結果（2026-12-10）

設計の検証（`design-validation.md`）は条件つきの GO。重大な指摘 3 件と、議論なしで直せる指摘 10 件は design.md に反映した。討議で確定した決めは design.md が正本で、ここには根拠だけを書く。

- **通知領域のアイコンの登録が断られたとき**: 上流は登録の失敗（`app/application.rs` の `builder.build().unwrap()`）と Explorer の起こし直しの出し直しの失敗（`recover().unwrap()`）で panic し、呼び戻しの中なのでプロセスごと止まる。準備の段で、通知領域の窓の有無に加えて、見えない状態の登録を試して通ることを確かめ、断られたら起動の上限の内で試し直す。一度の時間切れで落ちることも、その回ずっと「使えない」になることも避けるため。確かめの後の隙と出し直しの失敗は areka の側に止める口が無く、受け入れて「上流に頼る所の一覧」と上流へ返す事実に載せる。要件 2 の 14 を足した。
- **結果を主スレッドへ届ける道**: 知らせで刻みを起こし、起きた刻みの中で汲む（今の kanade・MCP と同じ道）。結果を受ける呼び手は World を要り、World を安全に持てるのは刻みの中だけ。World が借りられているあいだは刻みが見送られ、空いた最初の刻みで出た順に届く（要件 4 の 7 の形）。見回りはせず、届いた結果を後の刻みへ回さない。
- **今あるテストと本物の土台**: `areka.exe` を子として起こすテスト（常時テストと今の実機の試験）は、既定で在否の確かめを「無い」に差し替えて走らせる。全体テストが WinUI3 の窓も通知領域のアイコンも出さないため（要件 11 の 2）。本物の土台を起こすのは専用の実機の試験だけ。
- **先に確かめる前提**: 窓を出す動き（前面を取らない土台の窓の上でクリックが届くか・今のマニフェストで動くか・絵が読めるか・在否の呼び出しの重ね）は設計の段で試していない。実装の最初に実機で確かめ、崩れたときの戻る先を design.md の「先に確かめる前提」に書いた。
- そのほか（止める位置と上限・絵の渡し方・winmd の 27 ファイル・指示書の名前空間つきの書き方・開いている部品が在るときの次の開く仕事・確かめの走りの入口・上流の型の見張り）は design.md の草案のとおり。指示書の書き方に合わせて要件 7 の 5 の文を直した。

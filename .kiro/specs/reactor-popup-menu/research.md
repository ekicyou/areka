# ギャップ分析: reactor-popup-menu

- 日付: 2026-12-11
- 基準: 作業木 `claude/kiro-start-reactor-popup-menu-f5c09e`（main `c742bb6ff` の上・`d02d0417d`）
- 入力: `requirements.md`（生成済み・未承認）・`brief.md`・steering（`product.md`・`tech.md`・`structure.md`・`logging.md`・`roadmap.md` のウェーブ C40 の行）・完了 `reactor-foundation`（`design.md`・`research.md`・`measurements.md`・`upstream.md`）
- 外の資料: 上流 `windows-reactor` 0.101.0 のソース（`C:\rust\cargo\registry\src\…\windows-reactor-0.101.0\src\native\transient_menu.rs`）・Microsoft Learn（`ShouldConstrainPopupsToWorkArea`・アクセスキーの指針）

## 1. 要約

- 土台はそろっている。`areka-reactor` には平らなメニューを `MenuFlyout` で開き、結果をちょうど 1 回主スレッドへ返す道（`Foundation::open`／`close`／`pump` → `PendingOutcome::take`）が在り、areka の側には「汲む系の後で結果を読む系」の前例（`crates/areka/src/reactor/trial.rs`）が在る。計画（`menu/plan.rs` の `PlanEntry`）は描く側の語彙にそのまま写せる形（項目・サブメニュー・区切り線・チェック・使えない印・一意な `u32` の id）で、id は `ItemId(u32)` へそのまま入る。
- 足りないのは 4 つ: ⑴ 記述の語彙（今の `MenuItemDescription` は id と名だけ）と束縛（サブメニュー・区切り線・チェックつきの項目・`IsEnabled`・アクセスキー）、⑵ 結果を待つ形（今の `run_show` は閉じるまで戻らない前提で、`show_task` を実行器に載せている）、⑶ 開いている間の見張り（窓が閉じたら `Foundation::close`）、⑷ Win32 のメニューへ逃げる分かれ道。
- 要件の仮定のうち 3 つは、今のコードの事実とぶつかる: **キーボード**（土台の窓は `WS_EX_NOACTIVATE` で前面を取らない＝キーの入力は前面の窓のスレッド〔キャラクターの窓＝主スレッド〕へ行き、reactor のスレッドの XAML に届かない見込み）、**画面の端**（土台は `ShouldConstrainPopupsToWorkArea(false)`＋`ShouldConstrainToRootBounds(false)`＝制約は「画面全体」でタスクバーの上に重なりうる）、**外を押す**（主スレッドが塞がれなくなるので、外を押した操作は wintf のポインタの配りを通って SHIORI のマウスのイベントになりうる）。
- 進め方の候補は、既存を広げる A（`trigger.rs` に分かれ道と待ちの状態を足す）・新しい部品を作る B（`menu/reactor.rs` のような表示の段を新設）・混ぜる C。どれでも `areka-reactor` の `api.rs`・`reactor_thread/menu.rs`・束縛は広げる。
- 実機でしか分からないこと（キーボードの届き方・外を押した操作の行き先・アクセスキーの文字だけの押し・DPI の違う画面への移り・テーマの追随・重なりの順）は「要調査」として設計の段の最初の確かめに回す。

## 2. 今の資産（Current State）

### 2.1 areka の右クリックメニュー（`crates/areka/src/menu/`）

| ファイル | 行 | 役割と、この spec に効く事実 |
| --- | --- | --- |
| `plan.rs` | 140 | `PlanEntry::{Item{id,label,enabled,checked}, Submenu{label,enabled,children}, Separator}`。id は深さ優先の出現順で 1 から払い出す（`u32`）。項目名は SHIORI のリソース値なら `&` を素通し、既定名なら `escape_ampersand`（`&`→`&&`）。ゴースト名など登記者由来の名に `&` があると `&&` になる＝要件 2.6 は実際に起きる |
| `trigger.rs` | 602 | 解放 → 照会 → `poll_menu_query`（`Input` 段・`dispatch_pointer_events` の後）→ `ReadyMenu` → `spawn_local(show_task)` → `run_show(outer, ready, win32::show)` → `display`（`menu_shown` を出してから表示の関数を呼ぶ）→ `finish`（`Weak<RefCell<EcsWorld>>` を `try_borrow_mut` して動作を 1 回）。表示の関数は引数 `impl FnOnce(HWND,(i32,i32),&MenuPlan)->ShowResult`＝同期で結果を返す形 |
| `trigger.rs` の `InFlightGuard` | — | `Rc<Cell<bool>>` の旗。作ると立ち、`Drop` でだけ降りる。今は `ReadyMenu`→`show_task` が抱え、`run_show` の終わりで落ちる |
| `win32.rs` | 178 | `CreatePopupMenu`／`AppendMenuW`／`TrackPopupMenuEx(TPM_RETURNCMD｜TPM_RIGHTBUTTON｜TPM_LEFTALIGN｜TPM_TOPALIGN)`。表示の前に `SetForegroundWindow(owner)`（KB Q135788）、閉じた後に `PostMessageW(WM_NULL)`。`ShowError::{Build,Track}` を返す。`client_to_screen` もここ |
| `mod.rs` | 444 | `MenuDesk`（`in_flight`・`pending: Option<PendingQuery>`・`to_screen`）。`register_menu_poll` が `poll_menu_query` を `Input` 段へ。`on_char_release` は **クリックの判定（`areka_input::click`）→ メニューの引き金** の順に呼ぶ |
| `*_frame.rs` | — | 動作はどれも塞がない（「インストール…」の書庫選びは別スレッド `install-pick`）。`ghost_frame`・`call_ghost_frame` は「子 0 の使えない見出し」を作ることがある |

記録の語（要件 7.1 の 9 語）は全部 `trigger.rs` に在る。`menu_display_failed`・`menu_build_failed` は `hresult` の欄を持つ。

### 2.2 areka-reactor（完了 `reactor-foundation`）

| ファイル | 行 | 事実 |
| --- | --- | --- |
| `api.rs` | 128 | `PartDescription::Menu(MenuDescription{ items: Vec<MenuItemDescription{id: ItemId, label: String}> })`。`ScreenPoint` は物理ピクセル。`Outcome::{Selected, Dismissed, Failed{detail}, Unavailable(reason), Stopped}` |
| `foundation.rs` | 299 | `open` は帳簿の答えが `Send` なら仕事を送り受け口を返す・`Answered` ならその場で結果入りの受け口を返す。`close` は未決の受け口にだけ `Job::Close`。`pump(now)` が知らせを帳簿に通す |
| `ledger.rs` | 133 | 「起動中」の `open` は**送る**（`Ready` の後に処理される）。起動の上限切れ・起動の失敗では未決の受け口を `Unavailable(理由)` で解く。**「使える」の後にスレッドが終わると、未決の受け口は `Failed{"reactor のスレッドが終わった"}` で解かれ、状態は `Unavailable(EndedWhileRunning)` になる**。`request_stop` は未決を全部 `Stopped` で解く |
| `reactor_thread/menu.rs` | 367 | 1 度に 1 つ（次の `open` は前を `Dismissed` で退かせる）。`build` は `SetWindowPos(HWND_TOPMOST, SWP_NOACTIVATE)`→`MenuFlyout`→`SetPlacement(BottomEdgeAlignedLeft)`→`SetShouldConstrainToRootBounds(false)`→`SetXamlRoot`→項目ごとに `MenuFlyoutItem::SetText`＋`Click`。`ShowAt(anchor)`（`FlyoutShowOptions` は使っていない）。項目 0 は `Failed`。開く前の前面の窓を控え、`reactor_part_opened`／`reactor_part_closed` に `foreground_kept` を出す。`SetForegroundWindow` は呼ばない |
| `reactor_thread/host.rs` | 185 | 2×2 px・`WS_POPUP`・`WS_EX_LAYERED｜TOOLWINDOW｜NOACTIVATE｜TRANSPARENT｜TOPMOST`・不透明度 0。`DesktopWindowXamlSource` に **`SetShouldConstrainPopupsToWorkArea(false)`**。窓の手続きは `WM_CLOSE` を捨てるだけ（`WM_SETTINGCHANGE`・`WM_THEMECHANGED`・`WM_DPICHANGED` は扱っていない） |
| `reactor_thread/mod.rs` | 433 | `run_job` が `Job::Open{part: Menu}` を `MenuPart::open` へ。土台の窓が無ければ `Failed{"the host window is gone"}` |
| `bindings.rs` | 1981 | 生成物。指示書 `crates/tool-bindings/src/areka-reactor.txt` に在るのは `MenuFlyout`・`MenuFlyoutItem::{add_Click, put_Text}`・`IFlyoutBase::{add_Closed, add_Opened, Hide, put_Placement, put_ShouldConstrainToRootBounds, put_XamlRoot, ShowAt}`・`FlyoutPlacementMode::{BottomEdgeAlignedLeft}` まで。**サブメニュー・区切り線・チェック・`IsEnabled`・`AccessKey`・`FlyoutShowOptions`・`ElementTheme` は無い** |

リポジトリの WinUI の winmd（`crates/tool-bindings/winmd/winui/`）には、要る名前が全部在ることを字面で確かめた: `MenuFlyoutSubItem`・`MenuFlyoutSeparator`・`ToggleMenuFlyoutItem`（`put_IsChecked`）・`put_IsEnabled`・`put_AccessKey`・`AccessKeyInvoked`・`put_IsAccessKeyScope`・`FlyoutShowOptions`（`put_Position`・`put_ShowMode`・`put_ExclusionRect`）・`ShowAtWithOptions`・`ElementTheme`・`put_RequestedTheme`。winmd の写し直しは要らない（指示書に名前を足して `cargo run -p tool-bindings` で作り直す）。

### 2.3 areka の土台の窓口（`crates/areka/src/reactor/`）

- `desk.rs`（119）: `ReactorDesk`（`NonSend`・`foundation()` で `&mut Foundation` を貸す）・汲む系 `pump` は `Input` 段で `.in_set(ReactorPumped).after(dispatch_pointer_events)`。`START_LIMIT`＝10 秒・`STOP_LIMIT`＝3 秒。
- `trial.rs`（272）: 結果を読む系を `.after(ReactorPumped)` で足す前例。`MenuItemDescription{id,label}` を組むので、**記述の型を変えるとこのファイルも直す**（brief の触るファイルの一覧に無い）。ほかに型を組むのは `areka-reactor` の `foundation_tests.rs`・`lib_tests.rs`・`reactor_thread_tests.rs`。
- 終了: `areka-session` の `session_end.rs` が `BodySystems::stop_reactor`（本体の `reactor::stop`）を呼ぶ → `Foundation::stop` が未決を `Stopped` で解き、reactor のスレッドの片付けで `MenuPart` の `Drop` が `Hide` する。**要件 5.7（終了でメニューを閉じ、待たない）は土台の道でもう成り立つ**。areka の側は `Stopped` を受けて何もしないだけ。

### 2.4 周りの事実

- **キャラクターの窓は前面を取る窓**: `areka-placement/src/spawn.rs` の拡張の旗は `WS_EX_LAYERED｜TOOLWINDOW｜ACCEPTFILES`（`WS_EX_NOACTIVATE` 無し）。wintf は `WM_MOUSEACTIVATE` を扱わない＝右クリックの押しでキャラクターの窓が前面になる。よって「メニューを開く前の前面の窓」はふつうキャラクターの窓そのもの。
- **前面が移るとキャラクターの側が動く**: wintf は `WM_ACTIVATE(WA_INACTIVE)` で重なりの組の沈みの観測（`ecs/window/zorder_pair_sink.rs`・`zorder_pair_maintain.rs`）とドラッグの取り消し（`ecs/drag/reentry.rs`）を行う。Win32 のメニューは同じスレッドなので前面が移らない。
- **キーの近道**: `menu/shortcut.rs` はキャラクターの窓の `OnKeyDown`（Ctrl+Shift+F12／F10）。前面がキャラクターの窓のままメニューが開いていると、キーはキャラクターの窓へ行く。
- **DPI**: プロセスは wintf の `WinApp` が `PER_MONITOR_AWARE_V2` に決める（完了 `reactor-foundation` の research 2.4 で確認済み）。reactor のスレッドはその後に起き、スレッドの DPI の文脈はプロセスの既定＝同じ。`client_to_screen` の座標（物理）と `ScreenPoint`（物理）は合う。上流は呼ぶたびに `SetThreadDpiAwarenessContext(PMv2)` で囲むが、areka の `host.rs` は囲まない（プロセスの値で足りる）。
- **実測**: 点 (960,568)・主モニタの DPI 192 で出た矩形は毎回 `[940,564,1289,694]`（影の余白を含む）。開いて閉じるまで `foreground_kept=true`。項目のクリックは届いた（`pick`）。**外を押す・Esc・別のアプリへ移る・キーボード・画面の端・DPI の違う画面は見ていない**（`measurements.md`）。
- **上流の同じ仕組み**（`transient_menu.rs`）: 表示の前に `SetForegroundWindow(host)`（注に「通知領域の呼び戻しなら前面の許しを持っている」）。`MenuFlyoutSeparator`・`MenuFlyoutSubItem`（`IsEnabled` は葉にだけ設定・チェックの項目は無い）。テーマは `SystemUsesLightTheme`（Windows の色＝タスクバーの側）を読んで基準の要素に `RequestedTheme` を当て、`WM_SETTINGCHANGE`／`WM_THEMECHANGED` で当て直す。`ShouldConstrainPopupsToWorkArea(false)`。
- **Win32 のメニューの実機の試験**: `crates/areka/tests/ghost_call_real_run.rs` が `#32768` の窓を探して `MN_GETHMENU` で中身を読む。子の areka は `real-run-kit` が既定で `AREKA_REACTOR_RUNTIME=absent` を渡すので、A1 の形ならこの試験は Win32 の道のまま緑を保つ（Win32 を外す後の spec ではこの試験を直す必要がある）。
- **文書**: `tech.md` 205 行「右クリックメニューは OS ネイティブ」・`structure.md` 289 行（`win32` の説明）と 298 行（「右クリックメニュー（`menu/`）は今の Win32 の出し方のまま触らない」）・`roadmap.md` の生きている決まり 6・`dist/README.txt` 441 行「右クリックメニューは Windows の標準の見た目です」・`README.md` 57 行が、着地で書き換わる。

## 3. 要件と資産の対応（Requirement-to-Asset Map）

印: **在る**＝今のまま使える／**足す**＝足りない（Missing）／**要調査**＝実機か資料で確かめる（Unknown）／**制約**＝今の形が縛る（Constraint）

| 要件 | 使える資産 | ギャップ |
| --- | --- | --- |
| 1.1 WinUI3 のメニューで出す | `Foundation::open`・`MenuPart` | **足す**: `trigger.rs` の分かれ道と、記述への写し |
| 1.2 同じ並び・名 | `plan.rs`・`captions.rs` | **在る**（計画をそのまま写す） |
| 1.3 標準の見た目・着せ替えなし | `MenuFlyout` の既定の様式 | **在る** |
| 1.4 アプリの色 | 上流のテーマの追随（読むだけ） | **要調査**: WinUI3 の `Application` が既定で「アプリの色」に従うか・走っている途中の切り替えに追随するか。上流は「Windows の色」を自前で当てている。**制約**: 土台の窓は `WM_SETTINGCHANGE` を扱わない。Win32 の逃げ道のメニューはいつも明るい色（areka は暗い色の手当てをしていない） |
| 1.5 DPI に合わせた大きさ | プロセスの PMv2 | **要調査**: 土台の窓を DPI の違うモニタへ動かした直後の `ShowAt` の倍率（XAML の島の倍率の追随の時機） |
| 2.1 サブメニュー | — | **足す**: `MenuFlyoutSubItem`（束縛と組み立て） |
| 2.2 区切り線 | — | **足す**: `MenuFlyoutSeparator` |
| 2.3 チェック | — | **足す**: `ToggleMenuFlyoutItem`（`IsChecked`）。**要調査**: チェックの無い項目とチェックつきの項目の字下げの揃い（WinUI は兄弟にチェックの項目が在ると全部を字下げする） |
| 2.4 使えない項目・見出し | — | **足す**: `Control::IsEnabled`（葉と見出しの両方）。**要調査**: 子 0 の見出し（今の計画が作る）の出方 |
| 2.5 アクセスキー | — | **足す**: `&` の読み解き。**要調査**: WinUI のアクセスキーは Alt で始まり KeyTip の札で示す作り（Microsoft Learn の指針）で、下線は出ず、開いたメニューで文字だけを押して選べるかは資料に無い |
| 2.6 `&&` | `escape_ampersand` | **足す**: 読み解きの純粋な関数（決定論テスト） |
| 2.7 押した後の動きを 1 回 | `Verdict`（1 回だけ）・`plan.action(id)`・`finish` の中身 | **足す**: `finish` を「World を直に持つ系」から呼ぶ形への書き換え |
| 2.8 id をそのまま運ぶ | `ItemId(u32)` | **在る** |
| 3.1 離した点に左上 | `MenuDesk.to_screen`・`move_to`・`BottomEdgeAlignedLeft` | **在る**（実測で点の近く）。**要調査**: 影の余白を除いた中身の左上と点のずれ |
| 3.2 画面の中・タスクバーに隠れない | — | **制約**: 今は `ShouldConstrainPopupsToWorkArea(false)`×`ShouldConstrainToRootBounds(false)`＝「画面全体」で制約（Microsoft Learn の表）。タスクバーの上に重なりうる。作業域にするには `true` へ。`tasktray-icon` は画面全体が欲しい見込み＝開くたびに選ぶか固定かの決め。**要調査**: 向きの反転（`BottomEdgeAlignedLeft` が下に入らないとき）とサブメニューの反転 |
| 3.3 DPI の違う複数の画面 | PMv2・物理座標 | **要調査**（1.5 と同じ） |
| 3.4 手前に出る | 土台の窓は `HWND_TOPMOST` | **要調査**: 常に手前のキャラクターの窓（`StayOnTop` の窓だけ `WS_EX_TOPMOST`）が開いている間に前へ出し直されたときの上下 |
| 4.1 外を押して閉じる | WinUI の軽い閉じ | **要調査**: 前面を取らない窓の上での軽い閉じが外の押しで働くか（未実測） |
| 4.2 外の押しをキャラクターへ届けない | 旗 `in_flight`（右の解放だけを見る） | **制約**: 主スレッドが回り続けるので、`on_char_release` の先頭のクリックの判定（`areka_input::click`）と押しのイベントは旗を見ない。届けないなら `areka-input` かポインタの配りに旗の門が要る（ウェーブ C40 の約束の一覧に無いファイル） |
| 4.3 Esc | — | **要調査**: キーが XAML に届くか（4.5 と同じ根） |
| 4.4 別のアプリへ移って閉じる | — | **要調査**: 前面を取らない窓では「非活性化」が起きない＝何で閉じるか |
| 4.5 キーボード | — | **制約**: 土台の窓は `WS_EX_NOACTIVATE` で `SetForegroundWindow` を呼ばない。キーの入力は前面の窓のスレッドへ行く。前面を取れば届く見込みだが、完了 `reactor-foundation` の要件 5.3（前面の窓を変えない）と仮定 A4 にぶつかる |
| 4.6 前面の窓を保つ | `foreground` の控えと `foreground_kept` | **在る**（取らない限り）。取る形なら戻しが要る |
| 4.7 何も残さない | 土台の窓は不透明度 0・`WS_EX_TRANSPARENT` | **在る**（閉じた部品は次の `open` まで `shown` に残るが隠れている） |
| 5.1 刻みを止めない | 非同期の橋 | **在る** |
| 5.2 旗を結果まで | `InFlightGuard` | **足す**: 待つ間の置き場（`MenuDesk` に「開いているメニュー」を持つ）と読む系 |
| 5.3 表示中の解放を無視 | `handle_release` の旗の見張り | **在る** |
| 5.4 右ダブルクリックの預かり | `decide`・`finish` の取り出し | **在る**（`finish` の中身を移すときに保つ） |
| 5.5 窓が無くなっていた | `finish` の `menu_window_gone` | **在る** |
| 5.6 開いている間に窓が閉じた | `Foundation::close` | **足す**: 開いている間の窓の在否の見張り |
| 5.7 終了で閉じる・待たない | `Foundation::stop` が `Stopped`・`MenuPart::drop` の `Hide` | **在る**（読む側で `Stopped` を何もしない道にする） |
| 6.1 使えないとき Win32 | `win32::show`・`run_show` | **足す**: 分かれ道。**制約**: Win32 のメニューは塞ぐので、今と同じく実行器のタスクで出す（系の中で出せない） |
| 6.2 起動中 | 帳簿が起動中の `open` を送る | **在る**（待ちは最長 `START_LIMIT`＝10 秒。旗はその間立ちっぱなし） |
| 6.3 失敗は逃げない | — | 分かれ道の決め（7 章の議題 8） |
| 6.4 止まった | `Outcome::Stopped` | **在る** |
| 6.5 知らせない | 土台は記録だけ | **制約**: `roadmap.md` の windows-reactor の列に「無い機械では emo2 の台詞で伝える」と書かれており、仮定 A1 とぶつかる |
| 6.6 同じ並び | 同じ計画 | **在る** |
| 7.1 記録の語を保つ | `trigger.rs` | **在る**（移すときに保つ） |
| 7.2 `menu_shown` に出し方 | — | **足す**: 欄 1 つ。起動中の待ちのとき、いつ出すかの決め |
| 7.3 逃げた理由 | `UnavailableReason`（`Debug`） | **足す**。`logging.md` の水準の表では「フォールバック発生」は `warn!` |
| 7.4 失敗を `menu_display_failed` で | — | **足す**。**制約**: `Outcome::Failed` は `detail` の文字列だけで HRESULT を持たない（今の欄 `hresult` は埋められない）。土台も `reactor_job_failed` を `error!` で出す＝`error!` が 2 行になる |
| 7.5 閉じた結果 | `menu_dismissed`・`menu_selected` | **在る** |
| 8.1 公開の語彙 | `api.rs` | **足す**（`tasktray-icon` も使える形） |
| 8.2 描くことだけ | `structure.md` の境界 | **在る**（`&` の読み解きをどちらに置くかは議題 3） |
| 8.3・8.4 変えない・外さない | — | **在る** |
| 9.1 決定論テスト | `trigger_*_tests.rs` の差し替え口・`ledger_tests`・`menu_tests` の `Verdict` | **足す**: 写し・`&` の読み解き・結果ごとの道・逃げる条件・旗の寿命。開く口も差し替えられる形が要る（今は表示の関数だけが差し替え口） |
| 9.2 全体テストで出さない | 単体テストには `ReactorDesk` が無い・子は `absent` | **在る**（資源が無いときの道を決める） |
| 9.3・9.4 実機 | `reactor_real_run.rs`・`AREKA_REACTOR_RUNTIME=absent`・`ghost_call_real_run.rs` | **足す**: 右クリックから WinUI3 のメニューまでの実機の筋書き |
| 9.5 件 11・12 の書き返し | `popup-menu-shell-look` の brief | 実機の後の作業 |
| 9.6 説明書 | `README.md` 57 行・`dist/README.txt` 441 行 | **足す** |

## 4. 実装の進め方の候補

### 案 A: 既存を広げる（`trigger.rs` の中に分かれ道と待ちを足す）

- `poll_menu_query` が `ReadyMenu` を作った所で、`ReactorDesk` の状態を見て分ける: 「使えない」（または資源が無い）→ 今の `spawn_local(show_task)` で Win32／それ以外 → `Foundation::open` して `MenuDesk` に「開いているメニュー」（要求・計画・受け口・旗）を置く。
- 新しい系 `poll_menu_outcome` を `.after(ReactorPumped)` で足し、結果ごとに `finish` 相当を `&mut World` で直に行う（外の World への弱い参照は要らなくなる）。「使えない」が届いたら同じ計画で `show_task`（Win32）を起こす。開いている間に窓が消えたら `Foundation::close`。
- 計画から記述への写しは `trigger.rs` か `plan.rs` の隣。
- ✅ 触るファイルが少ない・今の試験（`trigger_*_tests.rs`）の差し替え口を延ばせる
- ❌ `trigger.rs`（602 行）が 1,000 行の上限へ近づく・同期の道（Win32）と非同期の道（WinUI3）が 1 ファイルに混ざり、`finish` が 2 つの呼ばれ方を持つ

### 案 B: 表示の段を新しいファイルに分ける

- `menu/reactor.rs`（仮）: 記述への写し・`open`・開いているメニューの置き場・結果を読む系・窓の見張りを持つ。`trigger.rs` は `ReadyMenu` を「表示の段」へ渡すだけにし、Win32 の段（今の `show_task`）とこの段を同じ口で選ぶ。
- `finish` の中身（記録・預かりの捨て・動作）を両方の段が呼べる純粋に近い関数へ分ける。
- ✅ 責務が分かれ、試験も兄弟のファイルに置きやすい・後の `menu-thumbnail-preview` が触る所が見える
- ❌ 新しいファイルと口の設計が要る・`mod.rs` の結線（系の登録）も触る

### 案 C: 混ぜる

- 写しと読み解き（純粋）は新しいファイル、待ちと分かれ道は `trigger.rs` を広げる。`areka-reactor` の側は `api.rs` に語彙を足し、組み立ては `menu.rs` の `build` を再帰にする（上流の `build_menu_items` と同じ形）。
- ✅ 純粋な部分を早く固定できる・差分が段ごとに小さい
- ❌ 待ちの状態がどこに在るかを設計で明示しないと散らばる

### 共通（どの案でも）

- `areka-reactor`: `api.rs` の記述を木の形へ（項目・サブメニュー・区切り線・チェック・使えない印・アクセスキー）・`lib.rs` の再公開・`reactor_thread/menu.rs` の再帰の組み立て・指示書 `areka-reactor.txt` に名前を足して `bindings.rs` を作り直す（`cargo run -p tool-bindings -- --check`）・`menu_tests.rs`。
- 記述の型を変えると `crates/areka/src/reactor/trial.rs` と `areka-reactor` の試験 3 本（`foundation_tests`・`lib_tests`・`reactor_thread_tests`）も直す。
- 土台の窓の設定（作業域・テーマ・前面）を変えるなら `reactor_thread/host.rs` も触る（brief の一覧に無い・ウェーブ C40 のほかの spec とは重ならない）。
- 外の押しを届けない（A5）なら `areka-input` か `menu/mod.rs` の `on_char_release` に旗の門。

### 結果の受け取り方の 2 つ（設計で選ぶ）

- **系で汲む**（`trial.rs` と同じ）: `.after(ReactorPumped)` の系が毎刻み `PendingOutcome::take` を見る。今の `Foundation` のままで足りる。動作は系の中で `&mut World` を直に使う（動作はどれも塞がないことを確かめた）。
- **非同期のタスクで待つ**（今の `show_task` の延長）: `PendingOutcome` に起こしの口（`Waker`）が無いので、`areka-reactor` の `foundation.rs` を変えることになる。

## 5. 規模と危うさ

- **規模: M（3〜7 日・brief の見込み 10〜14 タスクの範囲）**。開く・閉じる・結果を 1 回返す橋は在り、足すのは語彙・組み立て・待ちの状態・分かれ道。外の押しとキーボードの扱い次第で `areka-input`・`host.rs` へ広がる。
- **危うさ: 中〜高**。橋とスレッドは固まっているが、キーボード・外の押し・アクセスキー・DPI の移り・テーマは、前面を取らない窓の上の WinUI3 で誰も確かめていない。答えによって要件（A4・A5・2.5・4.3〜4.5）か、完了 `reactor-foundation` の約束（前面の窓を変えない）を見直す分かれ道がある。

## 6. 設計の段へ持ち越す調べ（Research Needed）

1. 前面を取らない土台の窓の上の `MenuFlyout` に、上下・Enter・Esc・右左の矢印が届くか。届かないとき、`SetForegroundWindow(host)`（`WS_EX_NOACTIVATE` を残したままで効くか・外すか）で届くか、閉じた後に元の前面の窓（ふつうキャラクターの窓）へ戻せるか。前面が移ったときの wintf の重なりの組の沈みの観測の振る舞い。
2. 外を押したとき: メニューが閉じるか・その押しが下の窓（キャラクターの窓・別のアプリ）へ届くか。今の Win32 のメニュー（同じスレッドの持ち主・`SetForegroundWindow` つき）で押しがキャラクターへ届かないことも実機で確かめてから A5 を比べる。
3. 別のアプリへ移ったとき（Alt+Tab・Windows キー・別の窓を押す）に閉じるか。
4. アクセスキー: `AccessKey` を付けた項目が、開いたメニューで文字だけの押しで選ばれるか（Alt が要るか）。KeyTip の札の出方。代わりに reactor の側で `KeyDown` を読んで選ぶ形が要るか。
5. 画面の端: `ShouldConstrainPopupsToWorkArea(true)` での反転とずれ・サブメニューの反転・`ShowAt(anchor)` と `ShowAt(…, FlyoutShowOptions{Position})` のどちらが Win32 の `TPM_LEFTALIGN｜TPM_TOPALIGN` に近いか。
6. DPI の違う画面: 土台の窓を別の DPI のモニタへ動かした直後の `ShowAt` の倍率と位置。追いつかないなら `XamlRoot.Changed` を待つ形が要るか。
7. テーマ: WinUI3 の `Application` の既定が「アプリの色」か・走っている途中の切り替えに自分で追随するか（上流は「Windows の色」を自前で当て直している）。
8. 重なりの順: 常に手前のキャラクターの窓が開いている間に前へ出し直されたとき、メニューの下に回らないか。
9. 子 0 の見出し・使えない見出しの出方（`MenuFlyoutSubItem` の `IsEnabled=false`・子 0）。
10. サブメニューの項目を押したときの `Click` と根の `Closed` の順（`Verdict` は `Click` が先である前提）。

## 7. 設計の判断の項目（要件討議の議題の種）

1. **キーボードと前面の窓**: 仮定 A4（前面を変えない）と要件 2.5・4.3・4.5（キーボード）が同時に成り立たない見込み。選べる形: ⑴ 開くときに土台の窓が前面を取り、閉じたら元の前面の窓へ戻す（上流と同じ・完了 `reactor-foundation` の要件 5.3 の読み替えが要る・キャラクターの窓に非活性化が届く）／⑵ 前面を取らず、キーボードは Esc だけ主スレッドで受けて `Foundation::close`（上下と Enter は諦める）／⑶ 前面を取らず、キーボードの要件を外す。どれを採るかは調べ 1 の答えに強く依る。なお右クリックの押しでキャラクターの窓は既に前面になっているので、A4 の「開く前の前面の窓」はふつうキャラクターの窓。
2. **外を押した操作の行き先（A5）**: 主スレッドが回り続けるので、外の押しがキャラクターの窓に届くと SHIORI のマウスのイベントになる。届けないなら旗の間はキャラクターの窓のポインタのイベントを止める門が要る（`areka-input` か `menu/mod.rs` の `on_char_release`・C40 の約束の一覧に無いファイル）。キー（`OnKeyDown`・近道）も同じ問い。
3. **アクセスキーの形と置き場**: ⑴ WinUI の `AccessKey`（Alt と KeyTip・下線なし）／⑵ reactor の側で文字の押しを読んで選ぶ（Win32 と同じ操作感）／⑶ `&` を外して表示するだけ。読み解き（`&`・`&&`）を areka で行って記述には「表示の文字列＋アクセスキー 1 文字」を渡すか、記述に Win32 の綴りのまま渡して `areka-reactor` で読み解くか（`tasktray-icon` が使う語彙の形が変わる）。
4. **画面の端と作業域**: 今の土台は「画面全体」で制約しタスクバーに重なりうる。要件 3.2 には作業域（`true`）が要る。通知領域のメニュー（`tasktray-icon`）は画面全体が欲しい見込み＝記述に「作業域に収めるか」を持たせるか、右クリックメニュー用に固定で変えるか。置き方（`BottomEdgeAlignedLeft`＋`ShowAt(anchor)` のままか、`FlyoutShowOptions` の位置指定か）。
5. **テーマ（A6）**: 「アプリの色」か「Windows の色」か。走っている途中の切り替えへの追随（土台の窓で `WM_SETTINGCHANGE` を受けるか）。Win32 の逃げ道のメニューは明るい色のまま＝機械によって色が揃わないことを受け入れるか。
6. **起動中の右クリック（A3）**: 帳簿は起動中の `open` を送って `Ready` の後に処理する。待ちは最長 10 秒で、その間は旗が立ちメニューが出ない。起動の失敗で「使えない」が後から届いたとき、遅れて Win32 のメニューを（点も前面の許しも古いまま）出すか、起動中は最初から Win32 で出すか、待ちに上限を別に持つか。
7. **`menu_shown` の時機と欄**: 起動中の待ちのとき「出した」をいつ出すか（`open` の時点か `Opened` の時点か）。土台の `reactor_part_opened` は `debug!` で、areka の `menu_shown` は `info!`。出し方の欄の名と値。
8. **「失敗」の扱い（A2）**: 「失敗」は組み立て・`ShowAt`・`Hide` の失敗、項目 0、土台の窓が無い、**「使える」の後に reactor のスレッドが終わった**（帳簿が `Failed` に写す）から来る。最後の場合はその回はメニューが出ず、次の右クリックからは「使えない」で Win32 に逃げる。失敗のときも Win32 で出し直すかどうか。記録は土台の `reactor_job_failed`（`error!`）と areka の `menu_display_failed`（`error!`）の 2 行になり、`hresult` の欄は埋まらない（`detail` の文字列だけ）。
9. **使えないことを伝えるか（A1・要件 6.5）**: `roadmap.md` の windows-reactor の列は「無い機械では emo2 の台詞で伝える」と書き、仮定 A1 と要件 6.5（伝えない）とぶつかる。どちらに揃えるか（揃えたら他方の文を直す）。逃げた記録の水準（`logging.md` では「フォールバック発生」は `warn!`・右クリックのたびに出すか 1 回だけか）。
10. **結果の受け取り方**: 系で汲む（`trial.rs` と同じ・`Foundation` は今のまま）か、非同期のタスクで待つ（`PendingOutcome` に起こしの口を足す＝`foundation.rs` を変える）か。系で汲むなら動作は系の中で `&mut World` に対して行い、`finish` の外の World への弱い参照の道（`menu_world_unavailable` の「world busy」）は WinUI3 の道では起きなくなる。Win32 の道は塞ぐので今の実行器のタスクのまま残す。
11. **開いている間に窓が閉じたとき（要件 5.6）**: 見張りの置き場（結果を読む系で毎刻み `WindowHandle` の在否を見るか、窓の閉じの道に口を足すか）。
12. **記述の型の変え方**: `MenuItemDescription` を木の形（列挙）へ変えると `trial.rs` と `areka-reactor` の試験 3 本が直る。型の名と形は `tasktray-icon` が積む口になる（要件 8.1）。チェックの項目に `ToggleMenuFlyoutItem` を使うか（押すと見た目の印が反転してから閉じる）。
13. **全体テストと実機の確かめの形（要件 9）**: 開く口も差し替えられる形（今の差し替え口は表示の関数だけ）。実機は `reactor_real_run.rs` に右クリックからの筋書きを足すか、別の試験ファイルを作るか。`ghost_call_real_run.rs` は子が `absent` で走るので Win32 の道のまま緑を保つ（A1 の間）。
14. **steering と決まりの文**: `tech.md` 205 行・`structure.md` 289／298 行・生きている決まり 6（「Win32 標準」→「WinUI3 の標準の `MenuFlyout`」）の書き換えを、この spec の完了で行う。

## 8. 設計の段への推め

- 設計の最初に、調べ 1〜4（キーボード・外の押し・別のアプリへ移る・アクセスキー）を排他テストの机で短く確かめる試し（`AREKA_REACTOR_TRIAL` の筋書きを足す形が近い）を置き、その答えで議題 1〜3 の形を決める。答えが要件か完了 `reactor-foundation` の約束を変えるときは、そこで開発者に戻る。
- 純粋な部分（計画から記述への写し・`&` の読み解き・結果ごとの道・逃げる条件・旗の寿命）は、実機の答えを待たずに決定論テストで固定できる。

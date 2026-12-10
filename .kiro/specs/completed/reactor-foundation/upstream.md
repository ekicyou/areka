# reactor-foundation と上流（windows-reactor）との付き合いの記録

対象の版は `windows-reactor` 0.101.0 と、それが使う `windows-window` 0.101.0。上流のソースは cargo の取り置き（`%CARGO_HOME%\registry\src\index.crates.io-1949cf8c6b5b557f\windows-reactor-0.101.0` ほか）を読んだ。以下の行番号はこの版のもの。上流へは何も書き込んでいない（issue も投稿も無い）。

## 1. 上流に頼る所の一覧と確かめの結果

設計の「上流に頼る所の一覧」の項ごとに、崩れたときに落ちる確かめの名と、5.2 での結果を書く。実機の確かめは `crates/areka/tests/reactor_real_run.rs` の試験で、結果は `measurements.md` の 1 回目〜3 回目の走りから取った。常時の試験の結果は、この記録を書くときに回した `cargo test -p areka-reactor`（92 件緑）のもの。

| 頼っている所 | 落ちる確かめ | 5.2 での結果 |
| --- | --- | --- |
| `Application::create` が reactor のスレッドの上で、XAML の `Application` が出来た後に呼ばれ、その時点で `DispatcherQueue::GetForCurrentThread` が取れる | 実機 `present_cycle_opens_twenty_times_near_the_point_and_stops_cleanly`（`reactor_ready` が出ず `reactor_start_failed`）。`present_block_…`・`present_pick_…` も起動の確かめ（`assert_started_present`）で同じ所を通る | 通った。在る机の 6 回（1 回目の `cycle`・`block`・`pick`、2 回目の `cycle`・`block`、3 回目の `pick`）とも `reactor_ready` が出た |
| 別のスレッドからの入口が、自分の束縛の `DispatcherQueue::TryEnqueue` で足りる | 実機 `present_cycle_…`（部品が開かない） | 通った。1 回目・2 回目の `cycle` とも開くが 20 件 |
| 通知領域のアイコンが在るあいだアプリケーションが自分から終わらず、`context.exit()` で `run_application` が `Ok` で戻る | 実機 `present_cycle_…`（途中で `reactor_ended_unexpectedly`・`reactor_stop_timeout`・終了コード） | 通った。`reactor_ended_unexpectedly` は 0 件、`reactor_stop` は上限の内（`waited_ms=377`／`72`）、終了コード 0 |
| 要る版 `2.6.4` と族の名 `Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe`（`native/bootstrap.rs:5`・`:9` の非公開の定数） | 常時 `lib_tests::upstream_constants_match_ours`（上流のソースを読んで比べる）。比べ方そのものは `lib_tests::upstream_constant_drift_is_red` | 常時の試験は緑。実機では門が `required=2.6.4.0` で `found=2.7.2.0` を見つけ、上流の起動も通った |
| 在否の呼び出しの形（`TryCreatePackageDependency` と `AddPackageDependency`・引数）と、解決できないときに `MessageBoxW` を出すこと（`native/bootstrap.rs:50`・`:82`・`:135〜`） | 常時 `lib_tests::upstream_constants_match_ours` と、同じファイルの目視（版を上げる手順）。実機 `absent_cycle_answers_unavailable_once_without_any_window`（ダイアログの窓 0） | 通った。無い道は 1 回目・2 回目とも `dialogs=0`。在る机では門と上流が 1 回ずつ呼んで `reactor_ready` まで進んだ（6 回） |
| 通知領域のアイコンの絵がファイルの道で、`LoadImageW(LR_LOADFROMFILE, SM_CXSMICON)` で読まれ（`native/notifyicon/mod.rs:34〜52`）、読めないと panic する | 常時 `notify_icon::tests::icon_is_written_and_loads_like_upstream`・`bytes_that_are_not_an_icon_are_refused`。実機 `present_cycle_…`（受け口の窓が 1 つ・`reactor_notify_icon_unavailable` が無い） | 通った。常時の試験は緑。実機は `receivers running=1`、`reactor_notify_icon_unavailable` は 0 件 |
| `Shell_NotifyIconW(NIM_ADD)` が断ると panic する。Explorer の起こし直しの出し直しの失敗でも panic する | 先の確かめ: 常時 `notify_icon::tests::missing_tray_window_is_refused_without_trying_to_register`・`registration_that_passes_at_once_is_accepted`・`registration_that_passes_on_a_later_attempt_is_accepted`・`refused_registration_stops_when_the_start_limit_is_reached`・`refused_registration_stops_when_the_stop_flag_is_raised`・`owner_window_failure_is_refused_at_once`（偽の登録の口）。落ちの報告（`panic_report`）。確かめの後の隙と、出し直しの失敗は残る（受け入れる） | 常時の試験は緑。実機では見えない状態の登録の試しが在る机の 6 回とも通り、断りの記録は 0 件 |
| 見えない状態（`NIS_HIDDEN`）の登録の試しが、通知領域に何も出さない | 実機 `notify_icon::tests::hidden_registration_has_no_place_in_the_notification_area`（コミット `81240a785`・門 `AREKA_REACTOR_REAL_RUN`。見える登録を対照に置き、見えない登録に通知領域の場所が無いことを `Shell_NotifyIconGetRect` で見る。門を開けない常時の走りでは飛ばす） | 通った。実機で、対照の見える登録は `hr=S_OK`・矩形 `{2210,1704,2274,1800}`、見えない登録は `hr=S_FALSE`・矩形がすべて 0 で、Shell は見えない登録に通知領域の場所を与えない。設計（見えない状態の登録の試し）は変えない。詳しくは `measurements.md` の「見えない状態の登録で通知領域に何も見えないこと」の節 |
| 呼び戻しの中の panic は巻き戻らず、プロセスごと止まる（`windows-window` の `window.rs:433〜436` に意図と書かれている） | 落ちの報告（検知の対象外） | 確かめ無し（設計どおり。5.2 の走りで panic は起きていない） |
| 止まるとき通知領域のアイコンが消える（`NotifyIcon` の `Drop` の `NIM_DELETE`、`native/notifyicon/mod.rs:240〜244`） | 実機 `present_cycle_…`（止めた後に受け口の窓が 0） | 通った（`after_stop=0`）。ただしこの確かめが数えるのは受け口の窓で、アイコンそのものは数えていない（4 を見る） |
| 通知領域のアイコンの受け口の窓の題 `windows-notifyicon`（クラス名は `windows-window.Window.0.101.0`） | 実機の確かめの窓の列挙（`reactor_real_run.rs` の `notify_icon_windows`、題で数える） | 通った。走り中 1・止めた後 0 |
| 起動のときのプロセス全体の操作: `SetProcessDpiAwarenessContext(PER_MONITOR_AWARE_V2)`（戻り値は捨てる）・呼んだスレッドの `CoInitializeEx(STA)`（`native/app/mod.rs:1119〜1131`）・`AddPackageDependency` がプロセスのパッケージの並びに Windows App Runtime を足す | 実機 `present_cycle_…` の出た矩形と `reactor_ready`（DPI か STA が崩れると矩形がずれるか起動が失敗する） | 通った。矩形は点 `(960, 568)` に対して `[940, 564, 1289, 694]` で、毎回同じ |
| XAML の `Application` はプロセスに 1 つ | 常時 `foundation::tests::the_production_start_runs_once_per_process`（2 回目の `start` を断る） | 常時の試験は緑 |
| 一部の失敗を `eprintln!` で出す（絵・文言の差し替えの失敗の 2 か所、`native/app/application.rs:200`・`:212`） | 確かめ無し（絵も文言も変えないので通らない） | 確かめ無し（通らない道） |

## 2. 自前で立てる形とフォークの形の見積もり（どちらも実装しない）

数字はすべて見積もり。数えたものは次のとおり。

- `windows-reactor` 0.101.0 の `.rs` は全部で 73,378 行。そのうち生成物（`native/bindings.rs` 31,554・`native/generated.rs` 7,199・`generated_declarations.rs` 7,151・`generated.rs` 3,840・`native/notifyicon/bindings.rs` 157）と `src/tests/` 1,866 を除いた手書きの部分は 21,611 行（ファイルの中の `#[cfg(test)]` の部分を含む）
- `windows-window` 0.101.0 は `window.rs` 520 行・`lib.rs` 8 行・生成の `bindings.rs` 154 行
- areka の側の `crates/areka-reactor` の手書きのコード（試験を除く）は 2,202 行。うち上流を直に呼ぶのは `reactor_thread/app.rs` の 111 行だけ。生成の `bindings.rs` は 1,981 行、指示書 `areka-reactor.txt` は 80 行
- 今の areka が上流に任せている仕事は、`App::run_application` から呼ばれる次の所だけ: 在否と依存の追加（`native/app/mod.rs:1143〜1158`・`native/bootstrap.rs`）・UI のスレッドの初期化（`:1119〜1131`）・XAML の `Application` の合成と起動（`native/app_shim.rs` 75 行・`native/app/mod.rs:635〜709` の `run`）・終わり（`:1196〜1217`）・通知領域のアイコン（`native/notifyicon/mod.rs` の試験を除く約 398 行と、受け口の窓の `windows-window`）・アプリケーションの状態の持ち回り（`native/app/application.rs` 435 行のうちアイコンと終わりの所）。土台の窓・XAML の島・メニューの形の部品は、もう areka の側（`host.rs`・`menu.rs`）にある

### (a) `windows-reactor` を使わずに XAML の土台を自前で立てる形

| 足す所 | 足す行の見積もり | 根拠 |
| --- | --- | --- |
| XAML の `Application` の合成（`IApplicationOverrides` と `IXamlMetadataProvider` を実装し、`XamlControlsXamlMetaDataProvider` に任せる）・`XamlControlsResources` の取り込み | 70〜90 行 | 上流の `app_shim.rs` 75 行 |
| `Application::Start` と `OnLaunched` の中の準備（`SetDispatcherShutdownMode(OnExplicitShutdown)`・`DispatcherQueue` の取得）・終わり（`Application::Exit`、だめなら `PostQuitMessage`）・UI のスレッドの初期化（DPI・STA） | 100〜130 行 | 上流の `run` 75 行・`exit_application`／`exit_ui_thread` 22 行・`initialize_ui_thread` 13 行 |
| 依存の追加 | 0〜10 行 | areka の門（`runtime_check.rs`）がもう `TryCreatePackageDependency`＋`AddPackageDependency` を呼んでいる。上流の `bootstrap.rs` の写しは要らない |
| 通知領域のアイコン（絵を持つ登録・`NIM_SETVERSION`・`TaskbarCreated` の受けと出し直し・`ChangeWindowMessageFilterEx`・受け口の窓・`Drop` の取り消し） | 200〜300 行 | 上流の `notifyicon/mod.rs` の試験を除く約 398 行。受け口の窓は `windows-window` の 520 行でなく、`host.rs` と同じ形の自前の窓（数十行）で足りる。`notify_icon.rs` に持ち主の窓・`NIM_ADD`／`NIM_DELETE`・`LoadImageW` が既にある |
| 束縛の指示書に足す名前 | 20〜30 行（指示書） | `Application`・`IApplicationOverrides`・`IXamlMetadataProvider`・`XamlControlsXamlMetaDataProvider`・`XamlControlsResources`・`ResourceDictionary` の合わせ・`ApplicationInitializationCallback`・`IApplication3`・`DispatcherShutdownMode`・`CoInitializeEx`・`SetProcessDpiAwarenessContext`・`RegisterWindowMessageW`・`ChangeWindowMessageFilterEx`・`NIM_SETVERSION`・`PostQuitMessage` ほか。生成の `bindings.rs` はそのぶん増える（手で持たない） |
| 決定論の試験（登録の順・出し直し・終わりの道） | 150〜250 行 | 上流の `notifyicon/mod.rs` の試験の部分 約 210 行が近い形 |

- 合計の見積もり: 手書きのコードで 400〜550 行、試験で 150〜250 行を足し、`app.rs` の 111 行と `windows-reactor`（＋`windows-window` ほか上流の 6 クレート）への依存を外す
- 持ち続ける手間の見積もり: Windows App SDK の版を上げるたびに、`Application` の合成と起動の手順（`OnLaunched` の中の順・`SetDispatcherShutdownMode`）が変わっていないかを自分で見る。通知領域の作法（`NOTIFYICON_VERSION_4`・`TaskbarCreated`）は OS の約束で動きが少ない。上流の手書き 21,611 行の追従は無くなるが、`windows-reactor` が今後足す部品（窓・宣言の木）は使えない
- 分からない所: 上流の `Application::compose`（`native/bindings.rs:365`）は上流の束縛の生成で出ている。`tool-bindings` の生成で同じ合成の口が出るかは確かめていない。出ないなら、合成の手書きが見積もりより増える

### (b) フォークで同じことをする形

| 直す所 | 足す・変える行の見積もり | 根拠 |
| --- | --- | --- |
| 座標を指定してメニューを出す公開の口（`TransientMenuHost` を公開し、`lib.rs` から出す） | 20〜40 行 | `TransientMenuHost::new`／`show` は `pub(super)`（`native/transient_menu.rs:47`・`:224`）、`lib.rs:38` は `native` から `App`・`ScreenPoint`・`WindowTitleBarHeight` しか出していない |
| 前面を取らない出し方（`SetForegroundWindow` をやめる・`WS_EX_NOACTIVATE` を足す） | 10〜30 行 | 上流の窓は前面を取りにいく（`transient_menu.rs:340`）。窓の旗は `WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_TOPMOST`（`:66`）で、`WS_EX_NOACTIVATE` が無い。areka の要件（前面の窓を変えない）にはこの直しも要る |
| `unwrap` の 2 か所を失敗の知らせに変える（3 を見る） | 20〜40 行 | `native/app/application.rs:242`・`:311` |
| 合計 | 50〜110 行 | |

- 持ち続ける手間の見積もり: 上流の版が出るたびに、手書き 21,611 行（生成物を入れると 73,378 行）のクレートの上へ直しを載せ直し、生成物を作り直し、`windows-window` など一緒に動く上流のクレートの版を揃える。直しの行は少ないが、載せ直しと確かめの手間は版ごとに必ず掛かる
- このリポジトリの決まりとの関係: 外部のクレートはフォークも `[patch]` もせずそのまま使う決まりで、`lib_tests::patch_section_is_red` が `[patch]` を赤にする。フォークの形はこの決まりを変えない限り取れない

## 3. 上流の issue に書ける事実

### 座標を指定して出す公開の口が無いこと

- 公開の型 `Menu`（`declaration.rs:801`）を出せる道は 2 つだけ:
  - 通知領域のアイコンの右クリック（`NotifyIcon::menu`、`application.rs:175`）。出る位置は Shell が知らせた位置（`native/notifyicon/mod.rs:341` の `WM_CONTEXTMENU`）で、`native/app/application.rs:280〜308` が `TransientMenuHost::show` を呼ぶ
  - 部品の要素に付けるメニュー（`MenuExt::menu`、`declaration.rs:2347〜2352`）。右クリック・タッチ・キーの既定の呼び出しで出る（`native/winui/attachments.rs:274` の `SetContextFlyout`）
- 任意の画面の座標に出す仕組み（`TransientMenuHost`、`native/transient_menu.rs`）は在るが `pub(super)` で、外から呼べない
- その仕組みは出すときに前面を取りにいく（`transient_menu.rs:340` の `SetForegroundWindow`。上流の注に、通知領域の呼び戻しなら前面の許しを持っている前提が書かれている）。通知領域の外から、前面の窓を変えずに出したい使い方（デスクトップのマスコットの右クリックのメニュー）には、そのままでは合わない
- areka での実際: 上流の口が無いので、areka は自前の束縛で、前面を取らない土台の窓（`WS_EX_NOACTIVATE`・`WS_EX_TRANSPARENT`・不透明度 0）の上の XAML の島に `MenuFlyout` を置き、`ShowAt` で出している。実機の記録（`measurements.md`）:
  - 点 `(960, 568)`（主モニタの DPI 192）に対して、出た矩形は毎回 `[940, 564, 1289, 694]`
  - 開くまでの時間は、最初の 1 回が 107〜337 ms、2 回目以降が 12〜18 ms
  - 開く前後・閉じた後とも前面の窓は同じ（`foreground_kept=true`）。項目のクリックで選ばれた id が返り、前面の窓はクリックの前後で同じ（`0x1250ed2`）
  - 起動（`reactor_ready`）まで 372〜847 ms
- areka が上流の入口を呼ぶのは、XAML の `Application` を立て、UI のスレッドの `DispatcherQueue` を取るためだけで、通知領域のアイコンは入口を走らせ続けるために置いている（メニューを付けていない）

### 通知領域の登録と出し直しの `unwrap` の 2 か所

- `native/app/application.rs:242` `let native = builder.build().unwrap();` — 通知領域のアイコンを初めて出すとき。`NotifyIconBuilder::build`（`native/notifyicon/mod.rs:270〜283`）は、`RegisterWindowMessageW("TaskbarCreated")` の失敗・絵が読めない（`LoadImageW` が null、`:34〜52`）・文言が 127 字を越えるか NUL を含む・受け口の窓が作れない・`ChangeWindowMessageFilterEx` の失敗・`NIM_ADD` か `NIM_SETVERSION` を Shell が断る（`:90`・`:104`）で `Err` を返し、ここで panic する
- `native/app/application.rs:311` `NotifyIconEvent::Recover => icon.native.recover().unwrap(),` — Explorer が起こし直されて `TaskbarCreated` が届いたとき（`native/notifyicon/mod.rs:293〜294`）。`recover`（`:113〜124`・`:235〜237`）は `NIM_DELETE` の後に `NIM_ADD` と `NIM_SETVERSION` をやり直し、断られると `Err` を返して、ここで panic する
- どちらも UI のスレッドの呼び戻しの中で起きる。`windows-window` の窓の手続きは `catch_unwind` を使わない作りで（`window.rs:433〜436` に意図と書かれている）、panic はプロセスを止める。Explorer の起こし直しの直後は Shell の準備が済んでいないことがあり、出し直しの `NIM_ADD` が断られうる
- 近い所: 絵と文言の差し替え（`application.rs:198`・`:210`）は、Shell が断ったときは `eprintln!` で次の描き直しに回すが、外側の `Result`（絵の読み込みの失敗・文言の形の誤り）は `unwrap` している。areka は絵も文言も変えないので、この道を通らない

## 4. 5.2 で分かった事実

- 通知領域のアイコンの受け口の窓は、題が `windows-notifyicon`（`native/notifyicon/mod.rs:288`）で、クラス名は `windows-window.Window.0.101.0`（`windows-window` の `window.rs:366〜369` が版から組み立てる）。クラス名は版ごとに変わるので、実機の確かめは題で数える
- 上流の窓は、自分で扱わないメッセージを `DefWindowProcW` へ渡す（`window.rs:510`）。areka の土台の窓は、1 回目の走りで外からの `WM_CLOSE`（`taskkill` の `/F` なし）で壊れたため、自前の窓の手続きで `WM_CLOSE` を無視する形に直した（`measurements.md` の 1.5）
- 上流の受け口の窓は、外からの `WM_CLOSE` で壊れる。ソースの読みでは次の順になる（実機では確かめていない）:
  - 受け口の窓の `on_message`（`native/notifyicon/mod.rs:292〜303`）は、`TaskbarCreated` と呼び戻しのメッセージのほかは `None` を返す
  - `window.rs:446` で `closing` を立て、閉じの扱い（`on_close`）が無いので、`window.rs:510` の `DefWindowProcW` へ渡り、`DestroyWindow` になる。`quit_on_close(false)`（`mod.rs:291`）なので `PostQuitMessage` は出ず、アプリケーションは走り続ける
  - `WM_NCDESTROY` で生きている印が落ち（`window.rs:490〜497`）、以後 `hwnd()` は null を返す。止めるときの `NotifyIcon` の `Drop` の `NIM_DELETE` は null の窓で呼ばれ、失敗は捨てられる（`native/notifyicon/mod.rs:130〜141`）ので、アイコンが通知領域に残りうる（Shell は持ち主の窓が無いアイコンを、ポインタが上を通ったときに片付ける）。`TaskbarCreated` も届かなくなり、Explorer の起こし直しの後はアイコンが出し直されない
  - 実機の確かめの「止めた後に受け口の窓が 0」は窓を数えるので、この場合も 0 になり、アイコンが残ったことは見分けられない
- 座標に出す上流の窓（`TransientMenuHost`）も同じく `None` を返す `on_message`（`transient_menu.rs:70〜76`）で、外からの `WM_CLOSE` で壊れる作り。areka はメニューを通知領域のアイコンに付けないので、この窓は作られない（右クリックの知らせは `application.rs:281〜283` で何もせず戻る）

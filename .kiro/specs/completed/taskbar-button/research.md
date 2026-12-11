# ギャップ分析: taskbar-button

- 対象: `.kiro/specs/completed/taskbar-button/requirements.md`（要件 1〜8・仮定 A1〜A4・要件討議の 5 項目）
- 基準のコード: ブランチ `claude/kiro-start-taskbar-button-128ce6`（`main` の `c742bb6f` の上・`cc05652a` で spec を初期化）
- 方法: 既存のコードを読み（wintf の窓の作り方・閉鎖要求の受け口・席の止まりの判定・切替の段・`main.rs`・束縛の指示書・見張りの試験）、要件との差を「無い／不明／制約」で印付けした。外部の振る舞い（Windows 11 のタスクバー・ジャンプリスト・`taskkill`・タスクマネージャー）は一次資料での確かめをしておらず、「要調査」として設計の段へ送る。
- この文書は分析と選択肢であり、決めではない。

## 1. 要約

- **窓 1 枚を足す前例はそろっている**。wintf の窓は `WindowStyle.ex_style` を選べ、`OnCloseRequest`（`WM_CLOSE`）と `OnSessionEnd`（`WM_ENDSESSION`）を部品として差せる。`quit_app` が閉じるのは `GhostWindowMarker` の付いた窓だけ、切替で閉じるのは席の窓だけなので、印の無い窓は切替をまたいで生き残り、`run()` が戻るときに wintf が壊す。
- **「すべて終了」の道 `seat_closing::request_close_all` はそのまま使えるが、穴が 3 つある**。⑴ 送り先の席が 1 つも無い（どれも止まりかけ・席の表が空）と、印 `all` を立てるだけで何も送らず、記録も残さない。⑵ 切替の「起動中のゴーストへ入れる一周」の待ち（`BetweenHold`）の間は、席の送り口 `MouseWiring` が止まった kanade の古い送り口のまま残っており、送りは `warn!` だけで失敗するのに「受け付けた」と数える。その席は止まりかけのまま次のゴーストが起き、以後の「終了」も重なりとして捨てられる。⑶ 窓が 0 枚になるのは「席が 0」ではなく、席は切替の間も席の表に残る（要件 4 の前提の読み替えが要る）。
- **見えない窓をタスクバーに出すときの Windows の側の振る舞いは未確認が多い**（「ウィンドウを閉じる」が見えない `WS_POPUP` に届くか・ボタンの絵の出どころ・Shift＋右クリックの古い窓のメニューの「最大化」・`taskkill` とタスクマネージャーの「タスクの終了」が見えない窓へどう届くか）。要件 8.4 の実機の確かめ 2 件に、いくつか足す必要がありそうだ。
- 規模は **M**（6〜12 タスクの見立てのまま）、危うさは **中**（窓 1 枚は前例どおりだが、切替の途中の閉じ方と Windows の側の振る舞いが未確認）。

## 2. 今のコードの姿

### 2.1 窓の作り方（wintf）

| 項目 | 今の姿 | 場所 |
| --- | --- | --- |
| 窓の宣言 | `Window { title, parent }`＋`WindowStyle { style, ex_style }`＋`WindowPos` を entity に付けると、`create_windows` が次の刻みで作る | `crates/wintf/src/ecs/window/components.rs`・`window_system.rs` |
| 拡張スタイル | 作るときに `WS_EX_LAYERED` を必ず落とし、`WS_EX_NOREDIRECTIONBITMAP` を必ず足す（`compute_ex_style`）。`StayOnTop` があれば `WS_EX_TOPMOST` も足す | `crates/wintf/src/runtime/window_factory.rs` |
| 見せ方 | 作った直後に必ず `ShowWindow(SW_SHOW)`（活性化を伴う）。位置と大きさは `WindowPos` が既定（`CW_USEDEFAULT`）なら OS の既定のまま | 同上 |
| 窓のクラス | ライブラリの共有クラス `wintf-winmsg-executor` 1 つ。`hIcon` は無い | `crates/wintf-winmsg-executor/src/util/window.rs` |
| 付いてくるもの | `Visual`・`WindowPos`・`DPI`・LayoutRoot の子・`HasGraphicsResources`（→ 描画の初期化 `graphics/systems/init.rs` が窓ごとの描画の資源を作る） | `components.rs`（`on_window_add`）・`window_factory.rs` |
| `WM_CLOSE` | entity が `OnCloseRequest` を持てば窓を消さずにその関数を呼ぶ（World 借用中・`info!(os_close_request, entity)`）。持たなければ despawn | `crates/wintf/src/ecs/window_proc/lifecycle.rs` |
| `WM_ENDSESSION` | wParam が真で `OnSessionEnd` を持てば呼ぶ。`WM_QUERYENDSESSION` は既定の手続き（終了を許す） | 同上 |
| 終了の方針 | 本体は `ExitPolicy::Explicit`＝窓 0 でも終わらず、`quit_app` の指示でだけ `run()` が戻る。残った窓は `run()` が壊してから戻る | `crates/areka/src/main.rs`・`crates/wintf/src/runtime/mod.rs` |
| アイコンの口 | wintf に窓のアイコン（`WM_SETICON`・クラスのアイコン）を付ける部品は無い | — |

ゴーストの窓は `WS_POPUP | WS_VISIBLE`＋`WS_EX_LAYERED | WS_EX_TOOLWINDOW | WS_EX_ACCEPTFILES`（`crates/areka-placement/src/spawn.rs`）で、親は無い（持ち主の無い最上位の窓）。

### 2.2 閉鎖要求と終了の道（`areka-session`）

| 道 | 受け口 | 振る舞い |
| --- | --- | --- |
| メニュー「終了」 | `crates/areka/src/menu/mod.rs` の `request_close` → `seat_closing::request_close(world, seat, scope)` | ほかに開いた席があれば `User{scope}`（`OnClose`）、無ければ `UserAll{scope}`（`OnCloseAll`）を送り、席を止まりかけに数える |
| メニュー「すべて終了」 | `crates/areka/src/menu/close_all_frame.rs` → `seat_closing::request_close_all(world, ctx.seat, ctx.scope)` | `refusal_all`（アプリの終わりの最中・すでに「すべて終了」）なら `info!(close_all_duplicate)` で捨てる。そうでなければ印 `all = Some(AllClose{seat, scope})` を立て、止まりかけでない席へ起きた順に `UserAll{scope}` を送る。送り口の無い席は `close_unwired` |
| ゴーストの窓への `WM_CLOSE` | `app_exit::on_ghost_os_close`（`attach_os_close_request` が `Added<WindowHandle>` のゴーストの窓に差す） | 窓の印からスコープと席を読み、メニューの「終了」と同じ `request_close` へ渡す。送り口が無ければ `on_unwired_close`、席の印も無ければ `quit_app(OsClose)` |
| OS のセッションの終了 | `session_end::on_os_session_end`（同じ system がゴーストの窓に差す） | `SessionEnded` の印で 2 回目以降を読み捨てる（同じ関数を別の窓に差しても重ならない） |
| 握手の後 | `seat_closing::on_seat_stopped` | ほかに席が無ければ `ghost_quit::quit_without_reservation` → `quit_app(KanadeStopped(Quit))` |
| 終了の指示 | `app_exit::quit_app` | `GhostWindowMarker` の窓だけを despawn し、最初の出所を `FirstExit` に 1 度だけ書き、`AppExit::request_exit` |

- 「すべて終了」の席の引数 `seat` は、記録・`AllClose` の控え・席の表が無いときの送り先にだけ使う。アプリ全体の入口から呼ぶときの「先頭の席」は `ghost_seats_shutdown::lead_seat(world)`（`pub`）で引ける。
- ゴースト 1 体のとき、「終了」も「すべて終了」も `UserAll` になる（要件 3.4 は今のコードでそのまま満たす）。
- 終了の出所 `ExitOrigin` は網羅の `match` で `fault_of`・`write_failure_of`・`session_mark_verdict` が読むので、出所を足すとコンパイルで漏れが止まる。`real-run-kit` の `close.rs` は出所の綴り `OsClose` を字面で読んでいる。

### 2.3 切替の間の窓と席

- 切替（`ghost_switch_boot.rs` の `switch_to`）は、送り出しの握手の後に **同期で** 前のゴーストを降ろし（`take_down`＝`GhostSeats` からセッションを取り出して `shutdown`）、席の窓を閉じ（`close_windows_for_restart`＝席と結線は残す）、`boot_or_hold` で次を起こす。
- **席は切替の間も `GhostSeatIndex` に残る**。席を表から消すのは `ghost_seats::unseat`（その席だけを降ろすとき）だけ。窓が 0 枚になるのは「その席の窓が閉じてから次の窓が出るまで」で、席が 1 つだけのときにアプリ全体の窓が 0 枚になる。
- 窓が 0 枚の間の小さな段:

| 段 | 窓 | 生きている kanade | 席の送り口 `MouseWiring` | 今のコードで閉じる要求が来たら |
| --- | --- | --- | --- | --- |
| 送り出し（`SendOff`） | 前のゴーストの窓が出ている | 前のゴースト | 前のゴーストのもの（生きている） | 止まりかけに数え、届いた引き継ぎを `drop_switch_for_close` が捨てて止まりとして扱う（既存の道で終わる・前のゴーストの別れの台詞が流れる） |
| 写し待ち（`CopyWait`） | 前のゴーストの窓が出たまま | 無い（止まった後） | 古い送り口（送りは失敗する） | `send` は `warn!(close_request_send_failed)` だけで真を返し、止まりかけに数える。`switch_copy::poll_seat` が止まりかけを見て `drop_switch_for_close` → 終わる（台詞なし） |
| 「起動中のゴーストへ入れる一周」の待ち（`BetweenHold`・本体の `install/overwrite.rs` の `hold_between`） | **0 枚** | 無い | **古い送り口** | **穴**: 止まりかけに数えるが誰も止まらない。展開が終わると `resume_between` → `boot_target` が次のゴーストを起こし、その席は止まりかけのまま残る（以後の「終了」は `close_request_duplicate` で捨てられ、閉じられないアプリになる） |
| 次のゴーストを起こした直後〜窓に HWND が付くまで（数フレーム） | 0 枚 | 次のゴースト（`boot_into` が同期で起こす） | 次のゴーストのもの（`bind_seat_wiring` で差し替え済み） | 次のゴーストへ `OnCloseAll` が送られ、迎え入れの段の止まり（`ghost_switch_target_quit`）として終わる＝**次のゴーストの別れの台詞が流れる** |

- 今は、窓が 0 枚の間に閉鎖要求を受ける窓そのものが無いので、上の穴は表に出ていない。タスクバー用の窓を足すと、この段にも閉鎖要求が届くようになる。
- OS のセッションの終了も同じで、今は窓 0 枚の間の `WM_ENDSESSION` を受ける窓が無い（受け手が差されているのはゴーストの窓だけ）。

### 2.4 本体の置き場と約束

- `crates/areka/src/main.rs` は **700 行**（上限 1,000 行・`log-capture-kit` の `file_length_guard_test.rs`）。`WinApp::with_exit_policy` の直後に系の登録、`prepare_ghost_windows`→`boot_first_ghost`→`commit_ghost_windows`→`reactor::install`→`app.run()`。`run()` の後は `finish_after_run` の中で降ろす・印の始末・背景の仕事を待つ・`ReactorDesk::stop`・告知。
- 本体の束縛の指示書 `crates/tool-bindings/src/areka.txt` に在るのはメニュー・ファイルの選び・WIC・`PostMessageW`・`SetForegroundWindow` など。**窓を作る関数・アイコンを読む関数・`WM_SETICON` は無い**。wintf の指示書には `LoadImageW`・`SendMessageW`・`SetWindowLongPtrW`・`GetSystemMetrics(ForDpi)` が在り、`areka-session` の指示書には `GetModuleHandleW`・`SendMessageW` が在る。
- ウェーブ C40 の約束（`roadmap.md` の C40 の行）: この spec は `crates/areka/src/menu/`・`crates/areka-reactor/`・`Cargo.toml`・`Cargo.lock`・`thread_roles.rs` に触らない。`crates/tool-bindings/src/areka.txt` と作り直す `crates/areka/src/bindings.rs` は**この spec が使ってよい側**（`reactor-popup-menu` はこのウェーブで触らないと約束している）。
- アイコンの資源（`crates/areka/icon/README.md`）: `RT_GROUP_ICON` の **1 番＝アプリのアイコン**（16・20・24・32・40・48・64・256 の 8 寸法・言語 0）。2 番は通知領域用。番号は変えない約束。通知領域のアイコンは今は `areka-reactor` が `tray.ico` をファイルから読んでおり、資源の番号を引くコードはまだ無い（この spec が資源の 1 番を引く最初のコードになる）。

### 2.5 見張りの試験（触れると赤になりうるもの）

| 試験 | 中身 | この spec への効き |
| --- | --- | --- |
| `crates/areka-placement/src/spawn_zorder_pair_deferred_tests.rs` | ゴーストの窓が `WS_EX_TOPMOST`・`WS_EX_APPWINDOW`・最小化のビットを持たず、`WS_EX_TOOLWINDOW` を持つこと。語の走査は配置の crate の名簿の 4 本と `zorder_` で始まる本番ファイルだけ | ゴーストの窓に触らなければ緑のまま。新しい窓のファイルを `zorder_` で始まる名にしない・`areka-placement`／`areka-runtime` に置かない限り走査に入らない |
| `crates/wintf/src/ecs/window/zorder_pair_deferred_vocabulary_tests.rs` | wintf の名簿の 12 本と帯のファイルに「taskbar」「appwindow」「minimize」などの語が無いこと | wintf に手を入れるなら、名簿のファイル（`zorder_*`・`window_band.rs`）以外に置く |
| `crates/areka-placement/src/spawn_assembly_tests.rs`（`no_window_has_ws_ex_topmost`） | ゴーストの窓の `style`／`ex_style` の完全一致 | 同上（触らない） |
| `crates/log-capture-kit/tests/sync_send_guard_test.rs` | 本番ソースの同期の送信（`SendMessageW` など）を許可表の所と回数に限る | `WM_SETICON` を `SendMessageW` で送るなら許可表に行が要る（要件 8.5 の「数の行」の例外に入るかは要確認）。`PostMessageW` なら対象外 |
| `crates/log-capture-kit/tests/bindings_visibility_guard_test.rs` | 束縛の module を `pub` で出さない | 本体の束縛を使うなら `mod bindings` は非公開のまま |
| `crates/log-capture-kit/tests/file_length_guard_test.rs` | 1 ファイル 1,000 行 | `main.rs` に足すのは呼び出し数行 |
| `crates/areka/src/session_tests/readonly_body_tests.rs` ほか | `main.rs` の本文を字面で読む構造の試験 | 既存の呼び出しの順を崩さなければ影響なし |

## 3. 要件と資産の対応表

印: **有**＝今の資産で足りる／**無**＝作る必要がある／**不明**＝要調査／**制約**＝既存の決まりが形を縛る。

| 要件 | 使える資産 | 差 |
| --- | --- | --- |
| 1.1 最初のゴーストの窓より前に出す | `main.rs` の `WinApp` 構築から `commit_ghost_windows` までの間 | **無**: 作る呼び出し。wintf の宣言の窓だと、作られるのは最初の刻みの `create_windows` で、ゴーストの窓との前後は entity の並び次第（**不明**）。Win32 で直に作るなら `run()` の前に確実に出る。起動の失敗（`prepare_ghost_windows` の失敗・`boot_first_ghost` の失敗）の告知の間にボタンが出ているかも決める |
| 1.2・1.7 ちょうど 1 つ・出し直さない | `quit_app` と `close_windows_for_restart` は印の無い窓を消さない | **無**: 窓の印（例 `TaskbarButtonWindow`）と、1 つだけであることを見る試験。**有**: 切替・席の降ろしで消えない性質は既存の消し方から出る |
| 1.3 切替の間も出たまま | 同上 | **有**（印をゴーストの窓の印と分ければ自然に満たす） |
| 1.4 ゴーストの窓は出さない | `spawn.rs` の `WS_EX_TOOLWINDOW` と檻 | **有**（触らない） |
| 1.5・1.6 握手の間は出し、終わったら消す | `quit_app` は握手の後にだけ呼ばれる。`run()` が残りの窓を壊す | wintf の宣言の窓なら **有**。Win32 で直に作るなら壊す呼び出しが **無**（`run()` の後の後始末に 1 つ足す）。`run()` の後の告知（メッセージボックス）の間に窓が残るかも決める |
| 2.1 アプリのアイコンの組（大小） | 資源の 1 番・`LoadImageW`（wintf／reactor の束縛に前例） | **無**: アイコンを読む・付ける口（wintf にも本体にも無い）。**不明**: Windows 11 のタスクバーが窓のアイコンと exe のアイコンのどちらを使うか（まとめた表示では exe の絵が出る見込み）。画面の倍率に合わせる大きさの選び方（`GetSystemMetricsForDpi`／`LR_DEFAULTSIZE`）と、倍率の変わり目で付け直すか |
| 2.2 題名「areka」 | `Window.title` | **有** |
| 2.3 画面に描かない | `WS_EX_NOREDIRECTIONBITMAP` が必ず付く（中身の無い窓は透けて見える） | **不明**: 透けても当たり判定は残るので、大きさを 0 にする・画面の外に置く・最小化のまま保つのどれにするか。wintf の宣言の窓はレイアウトの系（`window_pos_systems.rs`）が `WindowPos` を書き換えうるので、大きさ 0 が保たれるかを確かめる |
| 2.4 通知領域のアイコンは今のまま | `areka-reactor` の `notify_icon.rs` | **有**（触らない） |
| 3.1 OS のメニューが出る | — | **不明**（実機）: `WS_POPUP` で `WS_SYSMENU` の無い見えない窓に「ウィンドウを閉じる」が出て、`WM_SYSCOMMAND(SC_CLOSE)`→`WM_CLOSE` が届くか（brief の確かめ ⑴） |
| 3.2・3.4 「すべて終了」の道へ | `request_close_all`・`lead_seat` | **無**: 窓の `OnCloseRequest` に差す関数（`app_exit.rs` に `on_ghost_os_close` と並べるのが自然）。**制約**: `request_close_all` は席を引数に取る |
| 3.3 握手の後に閉じる | `quit_app` | **有** |
| 3.5 `taskkill`・「タスクの終了」も同じ道 | `OnCloseRequest` は `WM_CLOSE` の出どころを区別しない | **有**（同じ関数で受ける）。**不明**: `/F` なしの `taskkill` が見えない窓にも `WM_CLOSE` を送るか。タスクマネージャーの「タスクの終了」が `WM_CLOSE` の後に待たずに強制終了するか（areka は窓をタスクバーに出すと「バックグラウンド プロセス」から「アプリ」の欄へ移る見込み） |
| 3.6・5.2 重なりを捨てて記録 | `request_close_all` の `close_all_duplicate`・`request_close` の `close_request_duplicate` | **無（一部）**: 送り先の席が 1 つも無い（どれも止まりかけ）とき、`request_close_all` は印を立てて何も送らず、**捨てた記録も残さない**。`taskkill` でゴーストの窓が先に届いた順のときに起きる |
| 3.7 受け付けを出どころつきで記録 | wintf の `os_close_request`（entity だけ）・`close_request_accepted` | **無**: タスクバー用の窓から来たと分かる語（例 `kind="taskbar"`）の `info!` |
| 4.1・4.2 切替の最中に閉じる | 送り出し・写し待ち・迎え入れの段は既存の止まりかけの扱いで終わる | **無**: `BetweenHold` の段（送り口が古い）の扱い。席の表が空のときの扱い。**読み替え**: 迎え入れの直後は次のゴーストが生きているので、別れの台詞は「無い」でなく「次のゴーストが流す」になる（仮定 A3 の書き方と合わない） |
| 4.3 次の起動で正規の終了と扱う | `session_mark_verdict` は `OsClose`・`KanadeStopped(Quit)` を「きれい」に数える | **有**（どちらの出所で終えても印は消える）。**不明**: `BetweenHold` の段で終えると、名簿はすでに切替先へ書き換わり（`roster.replace`）、背景の展開が途中のことがある。展開の仕事が終了の待ち（`exit_wait`）に数えられているか、次の起動で半端なゴーストを起こさないかを確かめる |
| 5.1 重なっても握手は 1 回・終わりは 1 回 | 席ごとの止まりかけの印・`FirstExit` の 1 度書き | **有**（届いた順によらず各席へ送るのは 1 回）。ただし届いた順で `OnClose` と `OnCloseAll` のどちらになるかが変わる（ゴーストの窓が先なら先の席は `OnClose`） |
| 5.3 OS のセッションの終了 | `on_os_session_end` と `SessionEnded` の印 | **有**: タスクバー用の窓にも差せば 2 通目は読み捨てられる。差すと、窓 0 枚の切替の間の `WM_ENDSESSION` も受けられるようになる（今は受ける窓が無い＝今ある穴を塞ぐ副作用。範囲に入れるかは決め） |
| 5.4 メニューの終了の後の「ウィンドウを閉じる」 | `refusal`／`refusal_all` | **有**（メニュー「すべて終了」の後は `close_all`、「終了」の後は止まりかけの席を除いて送り先が無い→上の 3.6 の穴で記録が残らない） |
| 6.1〜6.5 並びを乱さない | ゴーストの窓は持ち主の無い最上位の窓（持ち主の関係を作らなければ、見えない窓の活性化でゴーストの窓は引きずられない） | **不明**（実機・brief の確かめ ⑵）: ボタンのクリックで見えない窓が最前に来たときの見え方。前面のときにもう一度クリックすると OS は最小化しようとする（最小化と戻しの動きの絵が出ないか）。Shift＋右クリックの古い窓のメニュー（元に戻す・移動・サイズ変更・最小化・最大化・閉じる）で「最大化」「サイズ変更」が選べると、見えない窓が画面いっぱいに広がりクリックを吸う恐れ（`WS_MAXIMIZEBOX`・`WS_THICKFRAME` を付けない・`WM_SYSCOMMAND` を絞る）。活性化がゴーストの窓から見えない窓へ移ると、wintf の沈降の観測（`WM_ACTIVATE(WA_INACTIVE)`）が走る（ほかのアプリが前に出たときと同じ） |
| 6.4 Alt+Tab | — | **制約**: 持ち主の無い見える非ツールウィンドウは Alt+Tab に出る。出さないには別の仕組みが要る（下の 5 項） |
| 7.1〜7.4 出せないとき・記録 | wintf の `WindowCreationFailed`＋`error!`（作れないと印を付けて毎刻みの作り直しを止める） | **無**: 原因つきの `error!`（wintf の宣言の窓なら wintf が出す記録で足りるかを確かめる）・アイコンを付けられないときの記録・作った／壊したの `info!` |
| 8.1〜8.3 決定論の試験 | `seat_closing_*_tests.rs` の席の足場・`spawn_zorder_pair_deferred_tests.rs` の窓の型の見方 | **無**: 窓が 1 枚・閉鎖要求が「すべて終了」へ渡る・切替の段ごとの扱い・窓の型（タスクバー用は `WS_EX_TOOLWINDOW` を持たない、ゴーストの窓は持つ）の試験 |
| 8.4 実機の確かめ 2 件 | `real-run-kit`・机の運用 | **不明**: 上の「要調査」のうち実機でしか分からないものを 2 件に足すか |
| 8.5 既存の試験を書き換えない | — | **制約**: `sync_send_guard_test.rs` の許可表に行を足す道を選ぶと、この例外の扱いを決める必要がある |

## 4. 実装の選択肢

### 案 A: wintf の宣言の窓（entity）として作る

- 本体の新しいファイル（例 `crates/areka/src/taskbar_button.rs`＋兄弟の試験）で、`Window { title: "areka" }`＋`WindowStyle { style: WS_POPUP | WS_VISIBLE | WS_SYSMENU, ex_style: 0 }`（`WS_EX_TOOLWINDOW` なし）＋大きさ 0 の `WindowPos`＋`OnCloseRequest`＋`OnSessionEnd`＋印の部品を spawn する。`main.rs` は呼び出し 1 行（壊すのは `run()` に任せる）。
- 閉鎖要求の関数は `areka-session` の `app_exit.rs`（`on_ghost_os_close` の隣）か `seat_closing.rs` に `pub fn` で置き、`lead_seat` の席で `request_close_all` を呼ぶ。切替の段の穴は `seat_closing.rs` で塞ぐ。
- アイコンは `Added<WindowHandle>` を捉える系（`attach_os_close_request` と同じ形）で `LoadImageW`（資源の 1 番・大小）を読み、`WM_SETICON` を付ける。送り方は `PostMessageW`（本体の束縛に在る・同期の送信の見張りの外）か `SendMessageW`（見張りの許可表に行が要る）。束縛は `areka.txt` に `LoadImageW`・`GetModuleHandleW`・`GetSystemMetrics(ForDpi)`・`WM_SETICON`・`ICON_BIG`・`ICON_SMALL`・`IMAGE_ICON` などを足して作り直す。
- ✅ 閉鎖要求・セッションの終了・窓の寿命（`run()` が壊す）・World への入り口が wintf の既存の口で揃う。後続の `taskbar-thumbnail`（`WM_DWMSENDICONICTHUMBNAIL` を UI スレッドの World で受けたい）も、wintf に「窓に関数を差す部品」を 1 つ足す同じ型で続けられる。
- ❌ wintf の窓は描画の資源（`HasGraphicsResources`→窓ごとの描画の初期化）・レイアウト・DPI の追従を必ず連れてくる。見えない窓 1 枚の常駐の費用（メモリ・刻みごとの仕事）を測る必要がある（待機のメモリが最優先の時期）。必ず `SW_SHOW`（活性化つき）で出るので、作る時点によっては起動時に前面を取る。大きさ 0 がレイアウトの系に上書きされないかを確かめる。共有クラスにアイコンが無いので、付け方を別に用意する。

### 案 B: 本体が Win32 で直に作る窓

- 本体の新しいファイルで、自前のクラス（`RegisterClassExW`・`hIcon`／`hIconSm` に資源の 1 番）を登録し、`CreateWindowExW` で大きさ 0 の窓を `run()` の前に作り、`run()` の後の後始末で `DestroyWindow` する。束縛は `areka.txt` に窓とクラスの関数一式を足す。
- 窓の手続きは World を借りられないので、`WM_CLOSE`／`WM_ENDSESSION` を受けたら、⑴ wintf の `EcsWorld` への弱参照を手続きに持たせて借りる（wintf の `wndproc_bridge` と同じ形を本体に写す）か、⑵ 旗や受信端に積んで、毎フレームの系が汲んで `request_close_all` を呼ぶ。`WM_ENDSESSION` は戻った直後に終了させられうるので ⑵ では間に合わず、セッションの終了は ⑴ か「ゴーストの窓に任せる」になる。
- ✅ 描画・レイアウトを連れてこない。出す時点（`run()` の前）とアイコン（クラスに持たせる＝`WM_SETICON` が要らない）を自分で決められる。
- ❌ wintf がすでに持つ「World を借りて関数を呼ぶ」仕組みを本体に二重に持つことになる。壊す呼び出しと、起動の失敗の早い戻りでの片付けを自分で書く。後続の `taskbar-thumbnail` も本体の手続きを広げることになる。束縛の追加が案 A より多い。

### 案 C: 組み合わせ（wintf の窓に、wintf の側で小さな口を足す）

- 案 A の宣言の窓を使い、wintf に「窓のアイコン」の部品（作るときに `WM_SETICON`／クラスのアイコンとは別に付ける）や「描画の資源を作らない」印を足す。本体は宣言と閉鎖要求の結線だけを持つ。
- ✅ 本体の束縛の追加が最小。`taskbar-thumbnail` の口も同じ所に足せる。描画の費用を印で外せる。
- ❌ wintf の窓の作りの共有ファイル（`window_factory.rs`・描画の初期化）に手が入る。並走のウェーブで wintf の `ecs/dola/` を触るのは `element-animation-easing` だけで重なりは無いが、wintf の見張り（`zorder_pair_deferred_vocabulary_tests.rs` の語の走査）の名簿のファイルには「taskbar」などの語を書けない。

### 閉鎖要求の受け手の置き場（どの案でも）

| 置き場 | 内容 | 向き |
| --- | --- | --- |
| `areka-session` の `app_exit.rs` | `on_ghost_os_close` の隣に `on_taskbar_close`（仮）。`lead_seat` で席を引き、`request_close_all` へ渡す。記録は `os_close_request` に `kind="taskbar"` | 閉鎖要求の受け手が 1 か所に集まる。`app_exit.rs` は 373 行で余裕がある |
| `areka-session` の `seat_closing.rs` | 送り先の席が 0 のときの扱い・`BetweenHold` の段の扱い・捨てた記録 | 541 行。止まりの判定の決まりはここが正本 |
| 本体の新しいファイル | 窓の宣言（作る・アイコン）だけ | `main.rs` には呼び出しだけ |

## 5. 要件討議の 5 項目に効く事実

1. **閉じる道は「終了」か「すべて終了」か**: ゴースト 1 体なら、今のコードでは「終了」（`request_close`）も「すべて終了」（`request_close_all`）も `UserAll`（`OnCloseAll`）を送り、結果は同じ。違いは複数のゴーストのときだけ。「すべて終了」は席の引数が要るが、`lead_seat`（終わりを起こした席か、最初に起きた席）で引ける。どちらの道でも最後の出所は `KanadeStopped(Quit)` になり、新しい `ExitOrigin` は要らない（足すなら 3 つの網羅の `match` と `real-run-kit` の綴りの読みに効く）。「すべて終了」の道には、送り先が 0 のときに記録を残さず印だけを立てる穴がある（どちらを選んでも 3.6・5.2 のために直す必要がある）。
2. **切替の最中（窓 0 枚）に閉じたとき**: 「席が 0」は起きない（席は切替の間も表に残る）。窓 0 枚の段のうち、次のゴーストを起こした直後は次のゴーストが生きていて、今の道で次のゴーストの `OnCloseAll` が流れる（仮定 A3 の「台詞なし」と合わない）。台詞を流す相手が本当に居ないのは「起動中のゴーストへ入れる一周」の待ち（`BetweenHold`）と写し待ち（`CopyWait`）で、写し待ちは今の道で終わるが、`BetweenHold` は止まりかけのまま次のゴーストが起き、閉じられなくなる穴がある。`seat_closing.rs` で「生きた kanade の無い席」（`GhostSeats` にセッションが無い・送りに失敗した）を結線の無い席と同じに扱って `quit_app` へ回すか、切替の続きを止めて終えるかが選択肢。`BetweenHold` で終えるときは、名簿がすでに切替先に書き換わっていることと、背景の展開の途中であることの扱いが要る。
3. **ボタンを出し始める時点**: Win32 で直に作るなら `run()` の前（最初のゴーストの窓より確実に前）に出せる。wintf の宣言の窓だと、作られるのはゴーストの窓と同じ最初の刻みで、前後は保証されない（spawn を先にすれば entity の並びで先になる見込みだが要確認）。wintf の窓は `SW_SHOW` で活性化を伴うので、ゴーストの窓より後に作ると起動の直後の前面が見えない窓になる（キーの入力がゴーストの窓へ行かない）。起動の失敗（告知を出して `Err` で戻る道）の間にボタンが出ているかも決める。ゴーストの読み込みの失敗から既定のゴーストへ戻る間は、印の無い窓なので出たままになる。
4. **Alt+Tab の一覧**: 持ち主の無い見える非ツールウィンドウは Alt+Tab に出る。出さずにタスクバーにだけ出す道は、ツールウィンドウのまま `ITaskbarList::AddTab` でボタンを足す形が候補だが、⑴ Windows 11 でツールウィンドウのボタンが出るか、⑵ UI スレッドの COM の部屋（MTA）で使えるか、⑶ エクスプローラーが作り直されたとき（`TaskbarCreated`）に足し直す仕事、⑷ 束縛に `ITaskbarList` を足す、が要る（どれも要調査）。後続の `taskbar-thumbnail` が渡す絵（`DWMWA_HAS_ICONIC_BITMAP`）は Alt+Tab の縮小図にも使われるので、「1 項目出ることを許す」は後続とも筋が合う。
5. **ピン留めしたボタンとの関係（AppUserModelID）**: コードのどこにも `SetCurrentProcessExplicitAppUserModelID` や窓ごとの AppUserModelID の設定は無い。OS の既定では、同じ exe のパスのプロセスの窓がまとまり、ボタンの右クリックの「タスクバーにピン留めする」はその exe を留めるので、同じ場所の `areka.exe` を動かせば留めたボタンとまとまる見込み（別の場所に展開した zip は別のボタン）。名前を明示する（予約の「インストーラー版」の名乗り `Areka.Areka` など）と、ショートカットにも同じ名前を持たせないとまとまらなくなるので範囲が広がる。なお OS のメニューの「アプリ名」の項目を押すと `areka.exe` がもう 1 つ起動する。二重起動を防ぐ仕組みは見当たらない（`CreateMutexW` は更新の窓口だけ）ので、範囲外として記録しておく価値がある。

## 6. 設計の段へ送る決めの項目

1. 窓の作り方: 案 A（wintf の宣言の窓）／案 B（本体が Win32 で直に作る）／案 C（wintf に小さな口を足す）。
2. アイコンの付け方: `WM_SETICON` を `PostMessageW` で送る／`SendMessageW` で送り同期の送信の見張りに行を足す／自前のクラスの `hIcon`・`hIconSm`。画面の倍率で大きさを選ぶか・倍率の変わり目で付け直すか。資源の 1 番を引く最初のコードになるので、`crates/areka/icon/README.md` の「まだ読むコードは無い」の記述をどう直すか。
3. 見えなくする形: 大きさ 0／画面の外／最小化のまま保つ。付けるスタイルのビット（`WS_SYSMENU` を付けるか・`WS_MAXIMIZEBOX`／`WS_THICKFRAME`／`WS_MINIMIZEBOX` を付けない）と、`WM_SYSCOMMAND` のどれを絞るか（古い窓のメニューの「最大化」「サイズ変更」「移動」対策）。
4. 閉鎖要求の受け手の置き場（`app_exit.rs` に `pub fn` を足す）と、記録の語（`kind="taskbar"` など）。
5. 切替の最中の扱い（`seat_closing.rs`）: 生きた kanade の無い席の判定と、`BetweenHold` の段で終えるときの名簿と背景の展開の扱い。要件 4 は要件討議で「どの段でも必ず終わる・生きているゴーストがいればそのゴーストが台詞を流す・いなければ台詞なしで終え、次のゴーストを起こさない」と決めた。
6. 送り先の席が 0 のときの `request_close_all` の扱い（捨てた記録を残す・席の表が空なら `quit_app` で終える）。
7. タスクバー用の窓に `OnSessionEnd` も差す（要件討議で決定・要件 5.4）。差し方だけを設計で決める。
8. 作る時点（`run()` の前か最初の刻みか）と、起動の失敗の告知の間・`run()` の後の告知の間にボタンを出しておくか。
9. 案 A／C を選ぶなら、描画の資源を作るか（見えない窓 1 枚の常駐の費用をどう確かめるか）。
10. 実機の確かめ（要件 8.4）に足すもの: ⑶ ボタンの絵がどの絵になるか（窓のアイコンか exe の絵か）、⑷ `taskkill`（`/F` なし）とタスクマネージャーの「タスクの終了」が見えない窓にどう届くか、⑸ Shift＋右クリックの古い窓のメニューと前面でのクリック（最小化）で見た目が変わらないか。
11. 同期の送信の見張り（`sync_send_guard_test.rs`）の許可表へ行を足すことを、要件 8.5 の「層の検査の一覧と数の行」の例外に入れるか（`SendMessageW` を使う場合だけ）。
12. `/F` なしの `taskkill` でゴーストの窓が先に届くと、先の席には「終了」（`OnClose`）が、残りには「すべて終了」（`OnCloseAll`）が送られうる（届いた順で知らせの種類が変わる）。要件 5.1 は「握手は各ゴースト 1 回」だけを求めるので許すか、タスクバー用の窓が先に受けたときと揃えるかを決める。

## 7. 要調査（設計の段で一次資料か実機で確かめる）

- Windows 11 で、`WS_POPUP` の見えない窓（`WS_SYSMENU` の有無）のボタンの右クリックに「ウィンドウを閉じる」が出て、`WM_SYSCOMMAND(SC_CLOSE)`→`WM_CLOSE` が届くか（brief の確かめ ⑴）。
- ボタンのクリックで見えない窓が前に出たとき、ゴーストの窓の並びと見え方が変わらないか。前面のときのクリックで最小化と戻しの動きの絵が出ないか（brief の確かめ ⑵）。
- まとめた表示・まとめない表示のそれぞれで、ボタンの絵が窓のアイコン（`WM_GETICON`）・クラスのアイコン・exe の絵のどれから来るか。
- `taskkill`（`/F` なし）が `WM_CLOSE` を送る窓の範囲（見えない窓・ツールウィンドウを含むか）。タスクマネージャーの「アプリ」の欄の「タスクの終了」が `WM_CLOSE` の後にどれだけ待つか。
- `ITaskbarList::AddTab` をツールウィンドウに使ったときの Windows 11 の振る舞いと、MTA の UI スレッドでの使い方（Alt+Tab に出さない道を取る場合だけ）。
- wintf の宣言の窓を大きさ 0 で作ったとき、レイアウトの系（`window_pos_systems.rs` の `Changed<GlobalArrangement>`）が大きさを書き換えないか。描画の初期化が作る資源の量。
- 「起動中のゴーストへ入れる一周」の背景の展開が終了の待ち（`exit_wait`）に数えられているか（`crates/areka/src/install/`）。

## 8. 規模と危うさ

- **規模: M（3〜7 日・6〜12 タスク）** — 窓 1 枚と閉鎖要求の結線は前例どおりだが、切替の段ごとの閉じ方（`seat_closing.rs`）と決定論の試験、束縛の追加、実機の確かめ 2〜5 件が載る。
- **危うさ: 中** — 窓の作り方と終了の道は既存の型に乗るが、見えない窓に対する Windows 11 の側の振る舞い（閉じる・絵・古い窓のメニュー・活性化）が未確認で、`BetweenHold` の段の穴は既存の止まりの判定に手を入れる。

## 9. 設計の段への申し送り

- 推しの候補（決めではない）: 窓は wintf の宣言の窓（案 A か、描画の費用が見過ごせなければ案 C）、閉鎖要求の受け手は `app_exit.rs` に足し、切替と送り先 0 の穴は `seat_closing.rs` で塞ぐ。アイコンは `PostMessageW` で `WM_SETICON` を送る形なら同期の送信の見張りに触れずに済む。
- 先に確かめること: 上の「要調査」の 1・2 項（brief の実機の確かめ 2 件）を設計の最初に回し、その結果でスタイルのビットと見えなくする形を決める。
- 触るファイルの見込み: 本体の新しいファイル＋兄弟の試験・`crates/areka/src/main.rs`（数行）・`crates/areka-session/src/app_exit.rs`・`crates/areka-session/src/seat_closing.rs`（＋兄弟の試験）・`crates/tool-bindings/src/areka.txt` と作り直す `crates/areka/src/bindings.rs`・案 C なら wintf の窓の作りのファイル。`crates/areka/src/menu/`・`crates/areka-reactor/`・`Cargo.toml`・`Cargo.lock`・`thread_roles.rs` には触らない。

## 10. 設計の段の調べと決め（2026-12-11・`/kiro-spec-design -y`）

- 発見の種類: 軽い発見（既存の系の拡張）。窓の作り方・閉鎖要求の受け口・切替の段は前例のコードを読み、Windows の側の振る舞いは一次資料（Microsoft Learn・The Old New Thing）を下請けで調べた。実機の実験はしていない。
- 使ったスキルと指針: `kiro-spec-design`（`design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`）、`steering/tech.md` の「Windows の API の束縛」、`steering/logging.md` の水準。

### 10.1 コードで確かめたこと

- `window_pos_sync_system`（`crates/wintf/src/ecs/layout/systems/window_pos_systems.rs`）は配置の幅か高さが 0 以下なら `WindowPos` を書き換えない。0×0 の窓の大きさはレイアウトに上書きされない（§7 の要調査の 6 項目めの答え）。
- wintf の窓の帯（`window_band.rs`）は `StayOnTop` の印、重なりの鎖は席の鍵、`quit_app` は `GhostWindowMarker`、切替の閉じは席の窓だけを標的にする。印の無い窓はどれにも入らない。
- `WinApp::run()` は戻る前に登録表ごと落として残りの窓を `DestroyWindow` する。窓を壊す呼び出しを本体に書く必要は無く、壊した記録は `run()` の後の呼び出しで残す。
- wintf の窓の手続きの配送表に `WM_SYSCOMMAND` の腕は無い（`DefWindowProc` へ渡る）。古い窓のメニューと最小化はスタイルのビットで抑え、外れたときだけ案 C の口を足す。
- 切替の「降ろした後・起こす前」（`BetweenHold`）の席は `GhostSeats` にセッションが無く、切替の予約は送り出しの段のまま残る。写し待ちの席にはセッションが残る。この差で「生きた kanade の無い席」を他の道と混ぜずに見分けられる。
- `take_down_seat` → `ghost_seats::unseat` は切替の予約も消す（`forget_switch_seat`）が、待たせた起こしの材料（`BetweenHold` の `BootPlan`）は消さない。降ろした席を起こさないために `boot_target` に門が要る。
- 終了の門 `install::desk::discard_for_exit` は展開のどの段でも書庫と返信端を捨てる（`resumed` の段を含む）。待たせた起こしは解かない。
- `PostMessageW` は本体の束縛に在り、同期の送信の見張り（`sync_send_guard_test.rs`）の対象外。

### 10.2 一次資料で確かめたこと（下請けの調べ・確度つき）

| 問い | 答え | 確度 |
| --- | --- | --- |
| ボタンが出る窓 | 持ち主の無い・見える（`WS_VISIBLE`）・`WS_EX_TOOLWINDOW` でない窓。`WS_EX_APPWINDOW` で強制。大きさは条件に入らない | 文書（大きさは推定） |
| システムメニューとアイコン | システムメニューの無い窓のボタンはアイコン無しで作られる | 文書（Learn「Managing Taskbar Buttons」） |
| 「ウィンドウを閉じる」 | ジャンプリストに必ず在る。既定の `SC_CLOSE` は `WM_CLOSE` を送る | 文書＋ブログ（届く形は推定＝実機 ⑴） |
| ボタンの絵 | 窓のアイコン → クラスのアイコン の順。まとめた表示ではショートカットか exe の絵 | 文書＋ブログ |
| `WM_SETICON` | 前のアイコンを返す。`SendMessage` 必須とは書かれていない | 文書 |
| 古い窓のメニュー | 箱と枠の無い窓では最小化・最大化・大きさ変えが灰色になる見込み | 推定（実機 ⑸） |
| 活性化と並び | 活性化は同じ種類の窓の中で最上へ出すだけ。最前面の窓は常に上。持ち主の無い窓は独立 | 文書 |
| `taskkill`・「タスクの終了」 | 「タスクの終了」はまず `WM_CLOSE`、強制は `TerminateProcess`。待つ時間は文書に無い。`taskkill`（`/F` なし）の送り先は一次資料なし | ブログ・推定（実機 ⑷） |
| セッションの終了 | 見えない最上位の窓にも届く見込み（メッセージ専用の窓には届かない） | 推定 |
| Alt+Tab | 持ち主の無い非ツールウィンドウは出る。大きさは問わない | ブログ（推定） |
| 縮小図（後続） | 縮小図の大きさは `WM_DWMSENDICONICTHUMBNAIL` の引数で決まり、窓の大きさに依らない。隠す（`DWMWA_CLOAK`）とボタンを失う恐れ | 文書・推定 |

出典: https://learn.microsoft.com/en-us/windows/win32/shell/taskbar ・ https://learn.microsoft.com/en-us/windows/win32/shell/taskbar-extensions ・ https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-seticon ・ https://learn.microsoft.com/en-us/windows/win32/winmsg/wm-geticon ・ https://learn.microsoft.com/en-us/windows/win32/menurc/wm-syscommand ・ https://learn.microsoft.com/en-us/windows/win32/winmsg/window-features ・ https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/nf-dwmapi-dwmseticonicthumbnail ・ https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute ・ https://devblogs.microsoft.com/oldnewthing/20031229-00/?p=41283 ・ https://devblogs.microsoft.com/oldnewthing/20040722-00/?p=38373 ・ https://devblogs.microsoft.com/oldnewthing/20150812-00/?p=91831 ・ https://devblogs.microsoft.com/oldnewthing/20071008-00/?p=24863

### 10.3 §6 の決めの項目への設計の答え

| # | 項目 | 設計の決め | 理由 |
| --- | --- | --- | --- |
| 1 | 窓の作り方 | 案 A（wintf の宣言の窓） | 閉鎖要求・セッションの終了・寿命・World への入り口が既存の口で揃う。wintf も本体の窓の手続きも変えない。後続の縮小図も同じ型で足せる |
| 2 | アイコンの付け方 | `LoadImageW` で組の 1 番を窓の DPI の大小 2 寸法で読み、`WM_SETICON` を `PostMessageW` で送る。倍率の変わり目で付け直さない（討議へ）。`icon/README.md` の注記を直す | 同期の送信の見張りに触れない。初めての付けなので戻り値を失わない |
| 3 | 見えなくする形 | 0×0・(0,0)・`WS_POPUP\|WS_VISIBLE\|WS_SYSMENU`＋`WS_EX_APPWINDOW`。箱と枠は付けない。`WM_SYSCOMMAND` は絞らない（外れたら案 C） | レイアウトが 0×0 を保つ。システムメニューはアイコンと「閉じる」に要る |
| 4 | 受け手の置き場と語 | `app_exit::on_taskbar_close`・`os_close_request` の `kind="taskbar"` | ゴーストの窓の受け手と並ぶ |
| 5 | 切替の最中 | 生きた kanade の無い席（`GhostSeats` が在り・セッション無し・予約あり）を `close_unwired(All)` へ。`boot_target` に門 | 3 つの論理積で他の道を変えない |
| 6 | 送り先 0 | `close_all_duplicate`（`why="no_open_seat"`）を残す。席の表が空なら `quit_app(OsClose)` | 3.6・5.2・5.5 |
| 7 | セッションの終了 | spawn の時に `OnSessionEnd(on_os_session_end)` を付ける | `SessionEnded` の印で 2 通目以降は捨てられる |
| 8 | 作る時点 | `register_systems` の直後に spawn（最初の刻みで作る）。起動の失敗の告知の間は出ない・`run()` の後の告知の間は壊れている | 要件討議の決定 3（前後は問わない） |
| 9 | 描画の資源 | 作らせる（合成の受け口と根の Visual が 1 組・刻みごとの仕事なし） | wintf を変えずに済む。費用は一定で増えない |
| 10 | 実機の確かめ | 要件 8.4 の 5 件を実装のタスクに置き、各々の決めることと外れたときの次の手を設計に書く | — |
| 11 | 同期の送信の見張り | 触らない（`PostMessageW`） | — |
| 12 | 届く順による `OnClose`／`OnCloseAll` | 許す（討議へ） | 要件 5.1 は握手 1 回だけを求める |

### 10.4 まとめ（synthesis）

- 一般化: 「窓に関数を差す部品」を使い回す。後続の縮小図も同じ型で wintf に 1 つ足せばよく、この spec では口を先に作らない。
- 作るか使うか: 窓は wintf、閉じる道は今の `request_close_all`、セッションの終了は今の `on_os_session_end`、窓の破棄は `run()`。`ITaskbarList::AddTab`（Alt+Tab に出さない道）は要件討議で Alt+Tab に出ることを許したので採らない（COM の部屋・`TaskbarCreated` での足し直しが要る）。
- 削ったもの: 自前の窓のクラスと手続き（案 B）、wintf のアイコンの部品と描画を作らない印（案 C）、新しい `ExitOrigin`、`WM_SYSCOMMAND` の絞り込み（実機で外れたときだけ）。

### 10.5 危うさ

- 見えない窓への Windows 11 の振る舞い（「閉じる」の届き方・最小化・古い窓のメニュー・`taskkill`）は推定が残る → 実機の確かめ 5 件と、外れたときの次の手を設計に書いた。
- 起動の直後の前面がタスクバー用の窓になると近道のキーが届かない → ゴーストの窓より先に spawn する。実機 ⑵ で見る。
- 降ろした後・起こす前に閉じると、名簿は切替先を指したまま終わる → 今の終了の門の始末に任せる（討議へ）。

## 11. 設計討議の決定の根拠（2026-12-11）

- `ghost_switch_between.rs` に触る: 閉じた後に切替の続きを止める本質的な場所がここで、C40 のほかの 5 本と触るファイルが重ならない。
- DPI の変化でアイコンを付け直す: wintf の窓に `DPI` の部品がすでに付いており、変化を捉える系 1 本で足りる。付け直さないと倍率の変更でぼやけが残る。`PostMessageW` は前のアイコンを返さないので、取っ手は DPI ごとに覚えて壊さない。
- `taskkill` の届く順で知らせの種類が変わるのを許す: 要件 5.1 は各ゴーストの握手 1 回を求めるだけで、揃えるにはゴーストの窓の受け手まで作り直す。
- 切替の途中で閉じたら次は切替先で起こす: 利用者が選んだ切替先に合う。書き戻しはインストールの窓口へ範囲を広げる。
- `ShowWithoutActivation`: wintf の `create_windows` は archetype の並びで作るので spawn の順は作る順を保証しない（検証の指摘 1）。前面を取らずに出せば、起動の直後の前面は作る順によらず今どおりゴーストの窓が決める。変えるのは `window_factory.rs` の `ShowWindow` の 1 か所と印 1 つ。
- 実機の外れの次の手は実装の中で取る: 表に挙げた手は束縛の追加か小さな口に限られ、設計の骨格を変えない。
- 出所は `OsClose` を使い回す: 次の起動の扱い（`session_mark_verdict`）は同じで、新しい出所は網羅の `match` 3 か所と道具の綴りの読みに波及する。
- 要件 5.5 の読み直し: 検証の指摘 2。「アプリを閉じたい」操作として、まだ動いているゴーストを閉じるのが正しい。同じゴーストへ重ねて送らないことを固定する。


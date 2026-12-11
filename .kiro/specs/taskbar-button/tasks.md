# 実装計画

- 約束（ウェーブ C40）: `crates/areka/src/menu/`・`crates/areka-reactor/`・`Cargo.toml`・`Cargo.lock`・`thread_roles.rs` には触らない。依存のクレートを足さない。
- 既存のテストは書き換えない（要件 8.5。直してよいのは、ソースファイルを足すときに直す層の検査の一覧と数の行だけ）。新しい試験は本番ファイルの兄弟ファイルに置き、本番ファイルには `#[path]` つきの接続の宣言だけを書く。

- [x] 1. 土台: wintf の出し方の印と本体の束縛
- [x] 1.1 (P) wintf に「前面を取らずに出す」印を足し、窓を作った直後の出し方を印で選ぶ
  - 中身の無い印の部品 `ShowWithoutActivation` を窓の部品の並びに足し、`wintf::ecs` から出す（`///` の 1 行つき）
  - 窓を作った直後の `ShowWindow` の出し方を、印を持つ entity なら `SW_SHOWNA`、持たなければ今の `SW_SHOW` にする。選びは小さな純関数にし、`window_factory.rs` の兄弟の試験で両方の枝を固定する（`SW_SHOWNA` は wintf の束縛に在る）
  - 足すファイルは wintf の語の見張りの名簿（`zorder_*`・`window_band.rs`）の外に限る
  - 完了の姿: 兄弟の試験が「印あり → `SW_SHOWNA`・印なし → `SW_SHOW`」で緑になり、wintf の既存の試験（`window_factory_*_tests`・`zorder_pair_deferred_vocabulary_tests` を含む）が書き換えずに緑のまま
  - _Boundary: wintf（窓の部品・window_factory）_
  - _Dispatch: mechanical — 設計が印と選びの形を与えている_
  - _Requirements: 1.1, 6.2, 6.3, 8.5_

- [x] 1.2 (P) 本体の束縛の指示書に名前を足して束縛を作り直す
  - `crates/tool-bindings/src/areka.txt` の `--filter` に設計の「束縛に足す名前」（`GetModuleHandleW`・`GetSystemMetricsForDpi`・`ICON_BIG`・`ICON_SMALL`・`IMAGE_ICON`・`LoadImageW`・`SM_CXICON`・`SM_CYICON`・`SM_CXSMICON`・`SM_CYSMICON`・`WM_SETICON`・`WS_EX_APPWINDOW`・`WS_EX_TOOLWINDOW`・`WS_EX_TOPMOST`・`WS_MAXIMIZEBOX`・`WS_MINIMIZEBOX`・`WS_THICKFRAME`・`WS_POPUP`・`WS_SYSMENU`（`WS_VISIBLE` は 5.2 で外した）、要れば `IMAGE_FLAGS` の使う変種だけ）を足す
  - `cargo run -p tool-bindings -- areka` で `crates/areka/src/bindings.rs` を作り直す（手で書かない）。`mod bindings;` は非公開のまま
  - 使っていない名前の警告は 3.x で名前を使った後に 5.1 で数える（この時点の一時の警告は許す）
  - 完了の姿: `cargo run -p tool-bindings -- --check` が `drift:` を出さずに終わり、作り直した `bindings.rs` に足した名前が在る
  - _Boundary: Bindings（tool-bindings の areka の指示書・本体の bindings.rs）_
  - _Dispatch: mechanical — 指示書への名前の追加と生成器の実行_
  - _Requirements: 2.1, 8.3_

- [x] 2. 終了の受け付け（areka-session）
- [x] 2.1 (P) 「すべて終了」の受け付けの穴 2 つを塞ぎ、閉じた後に起こさない判定を足す
  - 送り先を決めた後に送り先が 0 なら、`close_all_duplicate`（`why="no_open_seat"`）を記録する。`all` の印を立てる今の振る舞いは変えない
  - 「生きた kanade の無い席」（席の表が据わっていて・その席のセッションが無く・その席に切替の予約が在る、の 3 つの論理積）を、送り口の有無より先に `close_unwired(…, CloseScope::All)` へ回す。ほかに席が無ければ `quit_app(OsClose)`、在ればその席だけを降ろす（今の `close_unwired` の振る舞い）
  - `boot_withheld_for_close(world, seat)` を `pub(crate)` で足す: アプリの終わりの最中か、席の表が据わっていてその席が無いときに真。席の表が据わっていない足場では偽
  - 送り口が在るのに届かない今の `send` の振る舞い（`warn!` だけで受け付けたと数える）は変えない
  - 完了の姿: `areka-session` が組め、`seat_closing_*_tests`・`ghost_switch_*_tests`・`app_exit_*_tests` を含む既存の試験が書き換えずに緑のまま
  - _Boundary: CloseAllGaps（seat_closing.rs）_
  - _Dispatch: standard — 設計が条件を与えるが、送り先の決め方への枝の差し込みを組む_
  - _Requirements: 3.6, 4.1, 4.3, 4.4, 5.1, 5.2, 5.5_

- [x] 2.2 (P) タスクバー用の窓の閉鎖要求の受け手を足す
  - `app_exit` に `pub fn on_taskbar_close(world, entity)` を `on_ghost_os_close` の隣に足す
  - `info!(event="os_close_request", kind="taskbar", seat=…)` を残し、`lead_seat` の席・スコープ 0 で `request_close_all` へ渡す。席の表が無いか空なら `quit_app(OsClose)` で直ちに終える。窓は消さない
  - `ExitOrigin::OsClose` の説明に「生きた kanade の無い席を閉じて終えたとき」を足す（種類は足さない）
  - 完了の姿: `areka_session::app_exit::on_taskbar_close` が公開の口として組め、既存の `app_exit_*_tests` が書き換えずに緑のまま
  - _Boundary: TaskbarCloseReceiver（app_exit.rs）_
  - _Dispatch: mechanical — 設計が記録・席・渡し先の形を与えている_
  - _Requirements: 3.2, 3.3, 3.4, 3.5, 3.7_

- [x] 2.3 切替の続きが、閉じた後の席を起こさないようにする
  - `ghost_switch_between` の `boot_target` の頭で `boot_withheld_for_close(world, plan.seat)` を見て、真なら `info!(event="ghost_switch_boot_withheld_for_close", seat=…, ghost=…)` を残して起こさずに戻る（1 か所）
  - 展開の途中で終えたときの書庫と返信端の始末は今の終了の門に任せ、名簿は書き戻さない
  - 完了の姿: 閉じていない席では今どおり起こし、既存の `ghost_switch_between_tests` ほか切替の試験が書き換えずに緑のまま
  - _Depends: 2.1_
  - _Dispatch: mechanical — 設計が呼び出し 1 か所と記録の語を与えている_
  - _Requirements: 4.1, 4.3_

- [x] 2.4 閉じる道と重なりの決定論テスト（受け手・重なり・2 席）
  - 兄弟の試験 `seat_closing_taskbar_tests.rs` を足し、`seat_closing.rs` に `#[path]` の接続の行を足す。既存の席の試験の足場を使う
  - 席 1 つ: `on_taskbar_close` で `UserAll{scope:0}` がちょうど 1 通・`os_close_request` の `kind="taskbar"`・`close_request_accepted`。席 2 つ: 両方へ 1 通ずつ
  - 重なり: 2 回目の `on_taskbar_close` は送らず `close_all_duplicate`。メニューの「終了」（席 1 つ）の後は送らず `why="no_open_seat"`。「すべて終了」の後は `why="close_all"`
  - 席 2 つで席 A をメニューの「終了」で閉じている最中の `on_taskbar_close` は、席 A へ重ねて送らず（`User` の 1 通だけ）、席 B へ `UserAll` を 1 通送る
  - ゴーストの窓の閉鎖要求とタスクバーの閉鎖要求を両方の順で当て、各席への送りが 1 通
  - 完了の姿: 上の各場合が緑で、試験の 1 ファイルが 1,000 行以内
  - _Depends: 2.1, 2.2_
  - _Dispatch: mechanical — 設計の Testing Strategy が期待の値を与えている_
  - _Requirements: 3.2, 3.4, 3.5, 3.6, 3.7, 5.1, 5.2, 5.5, 8.2_

- [x] 2.5 切替の段・起こさない門・セッションの終了の決定論テスト
  - 降ろした後・起こす前（席の表にセッション無し＋予約あり）の席 1 つ: `quit_app(OsClose)`・`FirstExit` が `OsClose`・送り 0
  - 同じ段の席と生きた席の 2 席: 生きた席へ `UserAll`・降ろす席は `close_unwired`。迎え入れの段では次のゴーストへ `UserAll`
  - 門: `quit_app` の後と席を降ろした後で `boot_withheld_for_close` が真・`resume_between` が `boot_into` を呼ばず `ghost_switch_boot_withheld_for_close` を残す。閉じていない席では偽で今どおり起こす
  - 席の表が空なら `quit_app(OsClose)`。タスクバー用の窓とゴーストの窓の両方に `on_os_session_end` を当てても後始末は 1 回（`SessionEnded`）
  - 置き場は 2.4 の `seat_closing_taskbar_tests.rs` への追記。1,000 行を越えるときだけ同じ形のテーマ別の兄弟ファイルへ分ける
  - 完了の姿: 上の各場合が緑で、既存の試験は書き換えずに緑のまま
  - _Depends: 2.3, 2.4_
  - _Dispatch: mechanical — 設計の Testing Strategy が期待の値を与えている_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 5.3, 5.4, 8.2_

- [x] 3. タスクバー用の窓（本体）
- [x] 3.1 タスクバー用の窓を宣言し、作れた・作れなかった・壊れたを記録する
  - 本体に `taskbar_button.rs` を足し、`main.rs` に `mod taskbar_button;` の 1 行を足す
  - 印 `TaskbarButtonWindow` と、設計の表どおりの部品一式（`Name`・印・題名「areka」で親なしの `Window`・`WS_POPUP|WS_SYSMENU`（`WS_VISIBLE` なし・5.2）と `WS_EX_APPWINDOW` の `WindowStyle`・(0,0) で 0×0 の `WindowPos`・`DpiSuggestedRectPolicy::ExternalAuthority`・`ShowWithoutActivation`・`OnCloseRequest(on_taskbar_close)`・`OnSessionEnd(on_os_session_end)`）を返す宣言を作る
  - `install` は印の entity を 1 つ spawn し、系を `FrameFinalize` に足す。系は `Added<WindowHandle>` で `taskbar_button_created`（hwnd つき）、`Added<WindowCreationFailed>` で `error!(taskbar_button_create_failed)` を残し、ボタン無しで続ける（メッセージボックスは出さない）
  - `note_after_run` は、印の entity が `WindowHandle` を持っていれば `taskbar_button_destroyed` を残す
  - 印の entity を消す道は持たない（`quit_app`・切替の窓の閉じの標的にならない）
  - 完了の姿: 本体が組め、`install` を呼んだ World に印の entity がちょうど 1 つ在り、その部品が設計の表と一致する
  - _Depends: 1.1, 1.2, 2.2_
  - _Dispatch: standard — 宣言と記録の系を新しく組む_
  - _Requirements: 1.1, 1.2, 1.3, 1.5, 1.6, 1.7, 2.2, 2.3, 3.1, 5.3, 5.4, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 7.1, 7.3, 7.4_

- [x] 3.2 ボタンにアプリ用のアイコンを窓の DPI で付け、DPI が変わったら付け直す
  - 資源の組の 1 番を、窓の DPI の大小 2 寸法（`SM_CXICON`/`SM_CYICON`・`SM_CXSMICON`/`SM_CYSMICON` を `GetSystemMetricsForDpi`）で `LoadImageW` により読み、`WM_SETICON`（`ICON_BIG`・`ICON_SMALL`）を `PostMessageW` で付ける。同期の送信は使わない
  - HWND が付いた刻みで付け、その後の `Changed<DPI>`（`Added<WindowHandle>` の刻みを除く）で付け直す
  - 読んだ取っ手は DPI を鍵にした小さな表に覚え、同じ DPI に戻ったら読み直さない。壊す呼び出しは持たない
  - 読めない・送れないときは `warn!(taskbar_button_icon_failed, size, error)` を残して付けずに続ける
  - Win32 を呼ぶ所を差し替えられる形にし、兄弟の試験 `taskbar_button_tests.rs` をこのタスクで作って（`taskbar_button.rs` の `#[path]` の行もここで書く）「同じ DPI に戻ったら読み直さない」「DPI の変化で付け直しが走る」を数えて固定する
  - `crates/areka/icon/README.md` の資源の番号の表の、組の 1 番の注記「まだ読むコードは無い」を「タスクバーのボタンのアイコンとして `taskbar_button.rs` が引く」に直す（組の 2 番の注記はそのまま）
  - 完了の姿: DPI の表の試験が緑で、README の組の 1 番の注記が直っている
  - _Depends: 3.1_
  - _Dispatch: standard — DPI の表と付け直しの枝を新しく組む_
  - _Requirements: 2.1, 7.2_

- [x] 3.3 タスクバー用の窓の決定論テスト（型・1 枚・切替と終了で消えない）
  - 3.2 が作った兄弟の試験 `taskbar_button_tests.rs` へ追記する
  - 宣言の型: `ShowWithoutActivation` を持つ・題名「areka」・親なし・型がちょうど `WS_POPUP|WS_SYSMENU`（`WS_VISIBLE` なし・5.2）で `WS_MINIMIZEBOX`・`WS_MAXIMIZEBOX`・`WS_THICKFRAME` を持たない・`WS_EX_APPWINDOW` を持ち `WS_EX_TOOLWINDOW`・`WS_EX_TOPMOST` を持たない・0×0・`OnCloseRequest` と `OnSessionEnd` が `on_taskbar_close`・`on_os_session_end` を指す
  - `install` の後に印の entity がちょうど 1 つ
  - ゴーストの窓を 2 席ぶん置いた World で、切替の窓の閉じ（`close_windows_for_restart`）と `quit_app` の後も印の entity が 1 つ残り、ゴーストの窓は消える
  - 完了の姿: 上の試験が緑で、ゴーストの窓の型の既存の試験（`spawn_zorder_pair_deferred_tests.rs`・`spawn_assembly_tests.rs`）が書き換えずに緑のまま
  - _Depends: 3.1, 3.2_
  - _Dispatch: mechanical — 設計の Testing Strategy が期待の値を与えている_
  - _Requirements: 1.2, 1.3, 1.5, 1.7, 2.2, 2.3, 6.6, 8.1, 8.3, 8.5_

- [x] 4. 本体への結線
- [x] 4.1 起動と終わりの所でタスクバー用の窓を作り、壊れたことを記録する
  - `main.rs` の `register_systems` の直後（`prepare_ghost_windows` より前）に `taskbar_button::install(world)` を、`app.run()` の直後に `taskbar_button::note_after_run(world)` を、それぞれ 1 行で足す（`mod` の行と合わせて 3 行・判定は持たない）
  - `main.rs` の行数は 1,000 行の内（703 行前後）に収める
  - 完了の姿: 本体が組め、`main.rs` の本文を読む構造の試験（`readonly_body_tests`・`zorder_wiring_tests`・`main_winapp_log_tests`）と 1 ファイル 1,000 行の番人が書き換えずに緑のまま
  - _Depends: 3.1, 3.2_
  - _Dispatch: mechanical — 設計が呼び出しの位置と行を与えている_
  - _Requirements: 1.1, 1.6, 7.4_

- [x] 5. 確かめ
- [x] 5.1 束縛と見張りの検査を通す
  - x64 で本体を組み、使っていない束縛の名前の警告を数える。試験だけが使う名前（`WS_EX_TOOLWINDOW`・`WS_EX_TOPMOST`・`WS_THICKFRAME` など）の警告は数と名を記録し、それ以外は 0 にする（`dead_code` の allow や手書きの宣言で逃げない）
  - `cargo run -p tool-bindings -- --check`・同期の送信の見張り・束縛の公開の見張り・1 ファイル 1,000 行の番人・wintf の語の見張り・ゴーストの窓の型の試験を含め、`wintf`・`areka-session`・`areka` の試験が既存のものを書き換えずに緑
  - 本体のソースファイルを数える層の検査が在れば、その一覧と数の行だけを直す（無ければ直さない）
  - 差分に `crates/areka/src/menu/`・`crates/areka-reactor/`・`Cargo.toml`・`Cargo.lock`・`thread_roles.rs` が無いことを確かめる
  - 完了の姿: 上の検査が全部緑で、許した警告の数と名が記録に在る
  - _Depends: 2.5, 3.3, 4.1_
  - _Dispatch: mechanical — 決まった検査を回して数える_
  - _Requirements: 1.4, 2.4, 8.3, 8.5_

- [x] 5.2 実機の確かめ ⑴「ウィンドウを閉じる」と ⑶ アイコン、外れたときの手
  - Windows 11 の実機で本体を動かす（根と一時の置き場はワークツリーの `target\` の下・実機の走りは 1 本ずつ）
  - ⑴ ボタンの右クリックに「ウィンドウを閉じる」が出て、選ぶと `os_close_request kind=taskbar` が記録に出て、別れの台詞の後に終わる。通知領域のアイコンが今のまま 1 つであることも見る
  - ⑴ が外れたら `WS_CAPTION` を足すか `WS_OVERLAPPED` 系へ替えて確かめ直す（3.3 の型の試験の期待もそろえて直す）
  - ⑶ ボタン（まとめない表示）と Alt+Tab にアプリ用のアイコンが出て、まとめた表示で exe の絵が出る。外れたら寸法の選び方を見直し、窓のアイコンが使われなければ `SetClassLongPtrW(GCLP_HICON…)` を検討する（共有クラスのほかの窓への影響を確かめる）
  - 設計の表の範囲を越える外れは、直さずに報告する
  - 完了の姿: ⑴ と ⑶ の結果（合否・取った手）が spec の実装の検証の記録に残り、取った手があればその試験が緑で、5.1 の検査（`tool-bindings --check`・警告の数と名・wintf と areka の試験）を回し直して緑
  - _Depends: 5.1_
  - _Dispatch: standard — 実機の結果に応じて設計の表の手を取る_
  - _Requirements: 2.1, 2.4, 3.1, 3.2, 3.3, 8.4_

- [x] 5.3 実機の確かめ ⑵ 前面と並び・⑸ 古い窓のメニュー、外れたときの手
  - ⑵ 起動の直後の前面がゴーストの窓であること（合格の条件）。ボタンの左クリック（前面のときの 2 度目を含む）と Alt+Tab で、目に見える窓・枠・最小化と戻しの動きの絵が出ず、ゴーストの窓の前後と最前面の並びが変わらず、ゴーストの窓へのクリック・ドラッグ・ホイールがそのまま効く。左クリックの後に前面が見えない窓へ移ることは許す
  - ⑵ で動きの絵が出れば `DWMWA_TRANSITIONS_FORCEDISABLED`（`DwmSetWindowAttribute` を本体の束縛に足す）を付ける。並びが乱れれば wintf に `WM_SYSCOMMAND` を窓に差す部品（案 C・`OnCloseRequest` と同じ型・`zorder_*`・`window_band.rs` の外のファイル）を足して `SC_MINIMIZE`・`SC_RESTORE` を捨てる
  - ⑸ Shift＋右クリックの古い窓のメニューで最大化・大きさ変え・最小化が選べないか、選んでも窓が広がらず、ゴーストの窓の操作を妨げない。「閉じる」は ⑴ と同じ道。外れたら案 C の部品で `SC_MAXIMIZE`・`SC_SIZE`・`SC_MOVE` を捨てる
  - 手を取ったら、その部品の決定論の試験を兄弟ファイルに足す
  - 設計の表の範囲を越える外れは、直さずに報告する
  - 完了の姿: ⑵ と ⑸ の結果（合否・取った手）が spec の実装の検証の記録に残り、取った手があればその試験が緑で、5.1 の検査（`tool-bindings --check`・警告の数と名・wintf と areka の試験）を回し直して緑
  - _Depends: 5.2_
  - _Dispatch: standard — 実機の結果に応じて設計の表の手を取る_
  - _Requirements: 1.1, 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 8.4_

- [x] 5.4 実機の確かめ ⑷ `taskkill` と「タスクの終了」
  - `/F` を付けない `taskkill` とタスクマネージャーの「タスクの終了」で、閉鎖要求がタスクバー用の窓とゴーストの窓に届き、握手が各ゴースト 1 回・終わりが 1 回で、捨てた方の要求が記録に残る
  - 「タスクの終了」が握手を待たずに強制終了するなら、OS の振る舞いとして結果を残す（この spec では直さない）
  - 完了の姿: ⑷ の結果（届いた順・記録の行・合否）が spec の実装の検証の記録に残る
  - _Depends: 5.3_
  - _Dispatch: standard — 実機の走りと記録の照らし合わせ_
  - _Requirements: 3.5, 5.1, 5.2, 8.4_

## 実機の確かめの記録

Windows 11 Pro 10.0.26300・主画面は内蔵の画面。根と記録は `target\taskbar-verify\` の下。run1〜run4 はデバッグ版、run5 はリリース版。

- ⑴ 閉じる道（run1〜run5）: タスクバー用の窓へ `WM_SYSCOMMAND(SC_CLOSE)` を送る（run1・run2・run4）、タスクバーのサムネイルの「×」を押す（run3）、`WM_CLOSE` を直に送る（run5）のどれでも `os_close_request kind="taskbar" seat=1` → 別れの台詞（`talk_done_quit`）→ `app_exit origin=KanadeStopped(Quit) closed=4` → `taskbar_button_destroyed` → `session_mark_cleared` の順に出て、終了コード 0。通知領域のアイコンの窓は 1 枚（窓の一覧で数えた）。合格。
- ⑴ ボタンの右クリックのメニューに「ウィンドウを閉じる」が出るか: 開発者が手で確かめて合格（run6・リリース版・開発者の端末から起動）。run6 の記録は `os_close_request kind="taskbar" seat=1` → `talk_done_quit` → `app_exit origin=KanadeStopped(Quit) closed=4` → `taskbar_button_destroyed` → `session_mark_cleared`・終了コード 0。
- ⑶ アイコン: まとめた表示のボタンと、サムネイルの題名の横と、Alt+Tab の題名の横に、アプリ用のアイコン（`app-*.png` の絵）が出た。アイコンを読めなかったという記録は無い。まとめない表示のボタンは、この Windows の版に結合しない表示の設定が無いので対象外。合格。
- ⑶ で外れが 1 件あった（設計の表の外）: run4 で起動の後にボタンが出なかった。窓の型が `WS_VISIBLE` を持ち、wintf は生成の後の `SetWindowLongPtrW(GWL_STYLE)` でそれを立てるので、窓は見えるのに表示の切り替わりが起きず、シェルが窓の出現を知らない。その後の `ShowWindow(SW_SHOWNA)` は何も変えない。外から `SW_HIDE` → `SW_SHOWNA` で出し直すとボタンが出た。run3 でボタンが出ていたのは別のきっかけ（時の運）。取った手: 窓の型を `WS_POPUP|WS_SYSMENU` にして（`WS_VISIBLE` を外し）、表示は wintf の `ShowWindow(SW_SHOWNA)` に任せる。束縛から `WS_VISIBLE` を外し、型の試験は型の全体の一致で固定した。run5（リリース版）で起動の直後からボタンが出た。リリース版の `areka` の bin の警告は 18 件のまま。
- ⑵ 前面と並び（run4・run6）: 道具の裏の殻から起動した run4 では、OS の前面の取り上げの決まりで前面を取れず判定できなかった。開発者の端末から起動した run6 で、起動の直後の前面がゴーストの窓であることを開発者が確かめて合格。タスクバー用の窓は起動の直後はゴーストの窓より後ろ。ボタンの左クリックを 2 度（2 度目は前面のとき）しても、目に見える窓・枠・最小化と戻しの動きの絵は出ず（クリックの 0.3 秒後の画面で見た）、最小化もされず（`IsIconic` は偽）、前面はタスクバー用の窓へ移り（許す）、ゴーストの窓どうしの前後は変わらなかった。Alt+Tab（Ctrl+Alt+Tab の一覧）で areka を選んでも同じ。ゴーストの窓へのクリックは `OnMouseClick` まで届いた。ドラッグとホイールは道具がゴーストの窓の上をエクスプローラーと見なして許さず、run4 では未確認。run7 で開発者がゴーストをドラッグして動かせた（記録に `mouse_click_not_sent reason="drag"`）。ホイールは目に見える動きが無く、送りの記録は `debug` の段で `RUST_LOG=info` の走りには出ないので、未確認。
- ⑸ Shift＋右クリックの古い窓のメニュー: 開発者が手で確かめて合格（run6）。手は取っていない。
- ⑷ `taskkill`（`/F` なし）: 不合格（要件 3.5・5.1 の `taskkill` の道は、実機では areka に届かない）。デバッグ版（コンソールのサブシステム）でもリリース版（Windows のサブシステム）でも、`taskkill` は「成功」を返すのに記録に `os_close_request` が出ず、areka は動き続けた。同じ殻から起こしたメモ帳は `taskkill` で閉じた。`WM_CLOSE` をタスクバー用の窓へ直に送ると ⑴ と同じ道で終わる（run5）ので、受け手は効いている。原因は、areka のプロセスにある reactor の土台の窓（(0,0) の 1×1・常に手前・`crates/areka-reactor/src/reactor_thread/host.rs`）が `taskkill` の `WM_CLOSE` を受け、`host_window_proc` が捨てていること（reactor-popup-menu の実機の走りで同じ件を見つけ、そちらの記録と照らして一致）。直す場所は `areka-reactor` で、この spec の触らない約束の外。直しは reactor-popup-menu（`.kiro/specs/reactor-popup-menu`）のセッションが、土台の窓で受けた `WM_CLOSE` を reactor のスレッドの外の見えている窓へ送り直す形で作り始めた（そのセッションからの連絡による。この記録の時点ではまだコミットされておらず、その spec の文書にも受け持ちは書かれていない）。届けばこの spec のタスクバー用の窓かゴーストの窓が受け、同じ終了の門を通る。
- ⑷ タスクマネージャーの「タスクの終了」（run7・リリース版・開発者の端末から起動して開発者が押した）: 閉鎖要求の受け付けは合格、きれいな終わりは不合格（OS の振る舞い）。届いた順は、`[WM_CLOSE] os_close_request entity=26v0`（タスクバー用の窓）→ `os_close_request kind="taskbar" seat=1` → `close_request_accepted seat=1 all=true` → `steady_close_pending reason="user"`（話の途中なので握手を待つ）。その約 190 ms 後に SHIORI の手伝いのプロセスが `helper_exited exit=Abnormal(1)` で消え、`shiori_failed` → `app_exit origin=KanadeStopped(Fault(ShioriFault { kind: Disconnected, ... }))` → `taskbar_button_destroyed` → `seat_shut_down path="handshake"` → `session_mark_kept reason="fault"` → `alert scene=ShioriFault` で、終了コード 1。「タスクの終了」はアプリのプロセスの木ごと終わらせるので、子の手伝いのプロセスが握手の前に強制終了された（areka 本体は自分の道で終わった）。別れの台詞は出ず、起動中の印が残るので、次の起動は既定のゴーストで Ref6 付きになる。ゴーストの窓への閉鎖要求の記録は無く、要求はタスクバー用の窓の 1 回だけ。設計の表のとおり OS の振る舞いとして結果を残し、この spec では直さない。実機で areka の未対応のためにうまくいかなかった件なので、完了の棚卸で起票する。

## Implementation Notes
- タスクマネージャーの「タスクの終了」はプロセスの木ごと終わらせるので、SHIORI の手伝いのプロセスが握手の前に消え、`Fault` の終わり・終了コード 1・起動中の印が残る（run7）。この spec の外。完了の棚卸で `/kiro-discovery` に起票する。
- `taskkill`（`/F` なし）が areka に届かない件は reactor の土台の窓が `WM_CLOSE` を捨てているため。直しは reactor-popup-menu が受け持つ（`areka-reactor` はこの spec の触らない約束の外）。完了の棚卸で、reactor-popup-menu が main に入ったかと、入った後に `taskkill` で ⑴ と同じ道で終わるかを確かめる。
- `ghost_switch_between.rs` の `BootPlan`・`BetweenHold` は `pub(super)` で、`seat_closing_taskbar_tests.rs` からは `resume_between` を組めない。2.5 の「門で起こさない」の試験は `ghost_switch_between_close_tests.rs`（`ghost_switch.rs` の `#[path]`）に置いて解決した。
- `seat_closing::notice_tests::close_all_the_last_seat_and_the_app_end_tell_no_one` が並列の負荷の下で 1 回落ち、単独では 3/3 緑（この spec の差分の前から在る時間の揺れ。完了の棚卸で扱う）。
- `areka` の bin の試験の通しで `mcp::dump_balloon::dump_balloon_gpu_tests::arrows_not_yet_composed_wait_for_the_next_frame` が 1 回落ち、単独では緑（GPU の時間の揺れ。この spec の差分と無関係。完了の棚卸で扱う）。
- 5.1: x64 で `crates/areka/src/bindings.rs` の使っていない束縛の警告は 18 件。この spec が足した名前の分は 5 件（試験だけが使う `WS_EX_TOOLWINDOW`・`WS_EX_TOPMOST`・`WS_MAXIMIZEBOX`・`WS_MINIMIZEBOX`・`WS_THICKFRAME`）で、残りの 13 件は spec の前からある別の名前。`tool-bindings --check`・`log-capture-kit` の見張り（`sync_send_guard_test`・`bindings_visibility_guard_test`・`file_length_guard_test`）・`wintf` の語の見張り・`wintf`・`areka-session`・`areka`（bin 1506 件）・`areka-placement` の試験・clippy・fmt は緑で、差分に `menu/`・`areka-reactor`・`Cargo.toml`・`Cargo.lock`・`thread_roles.rs` は無い（`areka-session` の `ghost_session::shell_balloon_switch_session_balloon_tests::script_balloon_switch_round_trips_and_binds_the_next_talk_to_the_new_slot` は並列の負荷で 1 回落ち、単独と通しの再走で緑）。
- 完了の棚卸（2026-12-11）: その場で解決 0 件・申し送り 2 件・起票 1 件。申し送り＝`taskkill`（`/F` なし）が届かない件を `reactor-popup-menu` の brief へ（進行中の他の spec の受け持ちと重なる）。並列の負荷の下でだけ落ちる試験 3 本を `areka-test-parallel-flakes` の brief の件 8 へ（同じ揺れの塊を受け持つ spec がある・確かめに高い負荷の走りを何度も要する）。起票＝「タスクの終了」で手伝いのプロセスが先に終わらされる件を `end-task-helper-tree` へ（直し方が複数あり裁定が要る・確かめに実機の走りを何度も要する）。

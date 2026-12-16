# Brief: tasktray-icon

> **着手できる**（待っていた `reactor-foundation`・`reactor-popup-menu` は着地済み）。トレイは WinUI3 の側（`crates/areka-reactor`）に置く。下の本文には起票のときの前提が残る＝食い違うときは「決めたこと」と末尾の棚卸の節が正しい。
>
> **決めたこと（開発者）**: アイコンは**ゴーストごとに 1 つ**出す（SSP と同じ・2 体動いていれば 2 つ）。文言も右クリックのメニューも、そのアイコンのゴーストのもの。絵も、ゴーストの descript の `icon` の絵を動かさずに出す（無ければ標準のアイコン）＝下の Scope の Out から In へ移した。絵を動かすのは `tasktray-icon-animation`、台本からの差し替えは `tasktray-ghost-icon`。議題 1〜5 の答えは `requirements.md` の「決めたこと」。

> 2026-10-10 `/kiro-discovery`（開発者「タスクトレイの土台仕様を起票したうえで、上流の ukadoc 項目を後続仕様にせよ」「タスクトレイで出てくるべきメニューは今出てるシステムメニューと同じ」）で起票した。roadmap の予約「アプリ層」に名前だけ在った「トレイアイコン」を spec にしたもの。正典は ukadoc MCP で確かめた。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

areka は通知領域（タスクトレイ）にアイコンを出さない。利用者がメニューへ届く入口は、キャラクターの窓の右クリックだけである。キャラクターを見失ったとき・ほかの窓の下に隠れたとき・ゴーストを切り替えている間（窓が 0 枚になる）に、areka へ触る手がかりが画面に無い。動いているかどうかも、キャラクターが見えていなければ分からない。

通知領域の上に乗る ukadoc の項目（ゴーストのアイコン・台本からの差し替え・通知領域からの知らせ・アイコン化）も、土台が無いので 1 つも作れない。

## Current State

- 正典（ukadoc と SSP のヘルプを ukadoc MCP で確かめた。以下は要旨）:
  - descript の `icon,ファイル名`: 「そのゴーストのタスクトレイアイコン」。値が無いときは、ベースウェアの標準アイコンを出す（ukadoc「ゴースト descript.txt」）。
  - `\![set,tasktrayicon,ファイル名.ico,テキスト(,--duration=待機時間(,--runcount=繰り返し回数))]` の説明: アイコンにマウスを重ねたときの文言は、既定で「SSP/[起動中のゴースト名]」。
  - SSP のヘルプ「右クリックメニュー」「よくある質問」: 本体側のキャラクターの右クリックメニューは、アイコンの右クリックでも開く。キャラクターが画面の外へ行ったときの戻し方として案内している。
  - SSP のヘルプ「右クリックメニュー」の「アイコン化」: 最小化から戻すには、アイコンをダブルクリックする。
- areka のコード:
  - `Shell_NotifyIcon` を呼ぶ所は `crates/` に無い。アイコンのハンドル（`HICON`）を作る所も、exe に埋めたアイコンの資源も無い（`crates/areka/build.rs` が埋めるのはマニフェストだけ・リポジトリに `.ico` は 1 つも無い）。
  - 開発者の言う「今出ているシステムメニュー」は、キャラクターの右クリックで出るメニュー（`crates/areka/src/menu/`）。枠は 7 つ（`Frame::ORDER`＝ゴースト・シェル・バルーン・ネットワーク更新・インストール・説明書・終了）。項目は右クリックのたびに `MenuRegistry::snapshot` が供給元を呼んで作る。OS のシステムメニューではない（キャラクターの窓は `WS_SYSMENU` を持たない）。
  - メニューの部品のうち、`MenuRegistry::snapshot`・`captions` の照会と読み取り・`plan::build`・`win32::show`（任意の窓と画面の座標を取る）は、呼び手を選ばない。
  - 一方、依頼の形 `MenuRequest`（`menu/trigger.rs`）は、キャラクターの窓のエンティティ・窓のハンドル・スコープを持ち、窓が消えていれば依頼を捨てる。組み立ての唯一の場所は `handle_release`（右ボタンを放した知らせ）。同時に出せるメニューは 1 つ（`MenuWiring.in_flight`）。
  - `MenuWiring` はゴーストの起動のたびに作り直す（`ghost_session::boot_wired`）。SHIORI が動かない縮退の起動では作られない。
  - アプリの持ち物の窓は無い。ゴーストの切替では、ゴーストの窓を全部消してから作り直すので（`app_exit::close_windows_for_restart`）、窓が 0 枚の間がある。
  - wintf の窓の手続き（`ecs::window_proc::dispatch_window_message`）は決まったメッセージだけを見て、ほかは OS の既定へ流す。独自のメッセージや `RegisterWindowMessageW` の受け口は無い。World を借りている最中に届いたメッセージは、決まった 5 つを除いて配らずに返す（`runtime::wndproc_bridge::make_wndproc`）。
  - ECS の表の外に、自前の手続きを持つ窓を作る口は在る（wintf が `executor` の名前で出し直している外部クレート `wintf-winmsg-executor` の `Window::new_ex`）。OS の部品を ECS の外で持つ前例は、ツールチップの窓（wintf の `ecs/tooltip/os.rs` の `TipWindow`）。
  - 起動中のゴーストの名前は、`mcp::resolve::active`（`crates/areka/src/mcp/resolve.rs`・`ActiveGhost`）で引ける。切替の途中は `None`。起動と切替のたびに `main.rs` の `on_boot_ok` が通る。
  - プロセスの終わりは 1 か所（`app_exit::quit_app` → `AppExit::request_exit`）。`app.run()` が返った直後に片付ける前例は `mcp::close`。
  - キャラクターとバルーンの窓を手前へ出す働き・隠す働き・最小化の状態は、どれも無い。
- 網羅台帳（`doc/ukadoc-coverage/ledger/`）: `icon,ファイル名` は `absent`・持ち主なし。
- 以前の扱い: 完了した `popup-menu-minimal` と `app-lifetime-separation` は、トレイアイコンを範囲の外に置いた（α に含めない）。進行中の `popup-menu-residue` も範囲の外としている。

## Desired Outcome

- 動いているゴーストの数だけ、通知領域にアイコンが出ている（1 体なら 1 つ・2 体なら 2 つ）。ゴーストが増えれば足し、終わればそのアイコンだけを消す。ゴーストの切替をまたいでも消えない。
- アイコンにマウスを重ねると「areka/[そのアイコンのゴースト名]」が出る。ゴーストを切り替えると名前が替わる。
- アイコンを右クリックすると、そのアイコンのゴーストの本体側（さくら側）のキャラクターを右クリックしたときと同じメニューが出る。項目・並び・ゴーストが決めた文言は同じで、選んだ項目は同じに働く。
- エクスプローラーが立ち上げ直されても、アイコンが戻る。
- 終了すると、アイコンが通知領域に残らない。
- 後続の spec が、アイコンの絵と文言の差し替え・通知領域からの知らせ・ダブルクリックの受け口を、この土台の上に足せる。

## Approach

通知領域のアイコンは「アプリの持ち物」として、動いているゴーストごとに 1 つ持つ（知らせの受け口は 1 か所でよい）。ゴーストの窓にはぶら下げない。

- OS の部品を包む所は wintf に置く（見えない窓・アイコンの登録と差し替えと取り消し・エクスプローラーの立ち上げ直しの知らせ・クリックの知らせを出来事にして渡す）。ツールチップの前例と同じ置き方。
- areka は結線だけを持つ。起動のときに据え、`app.run()` が返ったら取り消す。文言は起動と切替のたびに書き直す。
- メニューは作り直さない。今の組み立てと表示をそのまま使い、依頼の形を「キャラクターの窓を持たない呼び手」からも出せるように広げる。

選ばなかった案:

- キャラクターの窓にアイコンをぶら下げる: ゴーストの切替で窓が 0 枚になるのでアイコンが消えて出直す。通知領域での並び順も動く。
- 通知領域用のメニューを別に作る: 開発者の指示（同じメニュー）に反する。項目が 2 か所に分かれる。

## 議題（要件の段で決める）

1. **標準アイコンの絵**（解消・2026-10-10）。絵を作って `areka.exe` に埋める仕事は、前提の spec `areka-P0-app-icon` に切り出した（開発者「より上位に、アプリアイコンとタスクトレイアイコンを作成して areka.exe に埋め込むスペックを用意しないとダメ」）。この spec は、埋めてある通知領域用のアイコンを読んで出すだけ。
2. **左クリックとダブルクリックで何をするか**。正典に在るのは「ダブルクリックでアイコン化から戻す」だけで、アイコン化は後続（`tasktray-minimize`）。土台では、何もしないか、キャラクターとバルーンの窓を手前へ出すか（今は無い働きなので足すことになる）。
3. **ゴーストがメニューを止めているとき**（`popupmenu.visible` による抑止と、右ダブルクリックの送り直し）に、アイコンからの呼び出しにも同じ抑止を当てるか。SSP のヘルプは、アイコンのメニューを「キャラクターを見失ったときの戻し方」として案内している。
4. **ゴーストが居ない間の右クリック**（切替の途中・SHIORI が動かない縮退の起動で `MenuWiring` が無いとき）に、何も出さないか、「終了」だけのメニューを出すか。
5. **アイコンを出さない設定**を持つか。土台は常に出す。SSP の「常にトレイアイコンを表示」の項目（`alwaystrayiconvisiblebutton.caption`）は `tasktray-minimize` の議題。

## Scope

- **In**: 通知領域のアイコンをゴーストごとに 1 つ出す・消す・エクスプローラーの立ち上げ直しで出し直す／exe に埋めてある標準アイコンを読んで出す／マウスを重ねたときの既定の文言と、切替での書き直し／右クリックで今のメニューを出す（依頼の形の広げ方を含む）／左クリックとダブルクリックの受け口（議題 2 の結論まで）／決定論テスト（知らせから動きを決める所・OS の呼び出しは偽の境界）／実機の確かめ／網羅台帳の `icon,ファイル名` の行のうち「値なしは標準アイコン」の分。
- **Out**: アイコンの絵と exe への埋め込み（`areka-P0-app-icon`）／ゴーストが決めるアイコン（descript の `icon`）と `\![set,tasktrayicon,…]`（`tasktray-ghost-icon`）／`\![set,trayballoon,…]` と 2 つのイベント（`tasktray-balloon`）／アイコン化（最小化）と `icon.minimize`（`tasktray-minimize`）／アイコンの動く絵／メニューの項目の追加・オーナードロー／SHIORI のエラーを通知領域で知らせること。

## Boundary Candidates

- wintf の通知領域の部品（見えない窓・アイコンの登録と差し替えと取り消し・立ち上げ直しの知らせ・クリックの知らせ）。
- areka の結線（新しい `crates/areka/src/tray/`・`main.rs` での据え付けと片付け・文言の書き直し）。
- メニューの依頼の形（`crates/areka/src/menu/trigger.rs`・`menu/mod.rs`）。
- exe に埋めてあるアイコンの読み込み（資源の番号は `areka-P0-app-icon` が決める）。

## Out of Boundary

- メニューの項目と供給元（`menu/` の各 `*_frame.rs`）。中身は変えない。
- キャラクターの窓の右クリックの流れ。今の動きを変えない。
- kanade。この spec は SHIORI へ新しいイベントを送らない（メニューの文言の照会は今の経路を使う）。

## Upstream / Downstream

- **Upstream**: `areka-P0-app-icon`（通知領域用のアイコンを `areka.exe` に埋める）。下敷きは完了した `popup-menu-minimal`（メニュー）と `app-lifetime-separation`（プロセスの終わり方）。
- **Downstream**: `tasktray-ghost-icon`・`tasktray-balloon`・`tasktray-minimize`。roadmap の予約「インストーラー版」（同じ絵を使う）。

## Existing Spec Touchpoints

- **Extends**: なし（下敷きの 2 本は完了済みで消化できない＝新しい spec）。
- **Adjacent**: `menu/` を触る `popup-menu-residue`（残件の相乗り先の候補になる）。`main.rs` と `ghost_session` の起動の流れを触る spec（`baseware-root-list`・`mcp-reload` など）。触るファイルの重なりは次の棚卸で測る。

## Constraints

- 通知領域の知らせを取りこぼさない。wintf の窓の手続きは World を借りている最中のメッセージを配らないので、自前の窓で受けて出来事として積む。
- メニューを出すのは UI スレッド。メニューが出ている間も描画が止まらない今の作り（実行器のタスクの中で出す）を保つ。
- 失敗をメッセージボックスで知らせない（開発者の方針）。アイコンを登録できなかったときは記録を残し、エクスプローラーの立ち上げ直しの知らせで出し直す。黙って失敗する経路を作らない（steering `logging.md`）。
- 依存を足さない方向で設計する（ワークスペースの `windows` の機能には `Win32_UI_Shell` が既に入っている）。exe へのアイコンの埋め込みは `areka-P0-app-icon` の仕事で、この spec は `build.rs` に触らない。
- アイコンの大きさは、画面の拡大率に合わせて選ぶ（areka は拡大率に追従する作り）。
- 実機の確かめは、画面のロックを外した机で行う。Windows 11 は既定でアイコンを「隠れているアイコン」に入れるので、確かめの手順にその開き方を書く。
- 異常終了のとき、アイコンは OS が片付けるまで残る（OS の仕様）。既知の制限として書く。

## `reactor-foundation` の要件で決まったこと（申し送り）
- 通知領域のアイコンそのものは `reactor-foundation` が出す（reactor のスレッドを生かし続けるための 1 つ。絵は `areka.exe` に埋めてある通知領域用の絵・文言は固定の「areka」・クリックと右クリックとダブルクリックには何もしない・reactor のスレッドが止まるときに消える）。Desired Outcome の 1 行目「動いている間、アイコンが 1 つ出ている・切替をまたいでも消えない」は土台の側で満たされる。
- この spec が足すのは、その上の働き: マウスを重ねたときの文言の差し替え（「areka/[起動中のゴースト名]」）・右クリックのメニュー・左クリックとダブルクリックの受け口・エクスプローラーが立ち上げ直されたときの出し直し（上流の通知アイコンが自分で出し直すかは確かめていない）。
- 上流（`windows-reactor` 0.101.0）の通知アイコンの口で分かっていること: 絵は `.ico` のファイルの道で渡す（読めないと panic）。メニューは上流の `Menu` の型だけを受け、出すときに前面の窓を取る。隠した状態で出す口は無い。
- Windows App Runtime が無い機械では reactor のスレッドが起きないので、アイコンも出ない。

## `reactor-foundation` の実装で分かったこと（申し送り）
- エクスプローラーの立ち上げ直し: 上流は `NotifyIconEvent::Recover` で `recover()`（消して同じ HICON で足し直す）を呼ぶ（`windows-reactor` 0.101.0 の `native/app/application.rs`・ソースの読みだけ・実機では確かめていない）。絵のファイルは読み込んだ後に消している（`notify_icon::discard`）が、足し直しはファイルを読み直さないので困らない。
- 外からの `WM_CLOSE`（`taskkill` の /F なし など）: 土台の窓（`areka-reactor-host`）は自前の窓手続きで捨てるようにした。上流の通知領域の受け口の窓（題 `windows-notifyicon`）も同じ形で壊れうる（ソースの読みだけ・`.kiro/specs/completed/reactor-foundation/upstream.md`）。外部クレートはそのまま使うので直していない。この spec で受け口の働きを足すときに、壊れたときの振る舞いを見直す論点として渡す。

## `reactor-popup-menu` の要件で分かったこと（申し送り）
- SSP の挙動（開発者の確かめ）: 本体側のメインメニューは、通知領域のアイコンのメニューからも開く。通知領域のアイコンは、同時に動いているゴーストの数だけ出る（ゴースト 2 体ならアイコンも 2 つ）。
- アイコンは**ゴーストごとに 1 つ**出す（開発者の決め）。残る議題（要件・設計の段）: ⑴ `reactor-foundation` が reactor のスレッドを生かすために出しているアイコン 1 つとの関係＝見えるアイコンの数がゴーストの数と合うように、最初のゴーストの分を兼ねさせるか、別に持って見せないか ⑵ ゴーストが 0 体の間（切替の途中・縮退の起動）の扱い（議題 4 と一緒に決める） ⑶ `resident-ghost-rotation` の隠れているゴーストにもアイコンを出すか。
- `reactor-popup-menu` は、WinUI3 のメニューの表示の道（計画から記述への写し・開く仕事・結果を読む系・Win32 のメニューへ逃げる分かれ道）を、ゴーストの席・スコープ・画面の点だけで動く形で作る。収める範囲（作業域か画面全体か）は開くたびに呼び手が選べる。この spec が持つのは、その道を通知領域のアイコンから呼ぶ所（依頼の形をキャラクターの窓を持たない呼び手へ広げる・通知領域の窓を Win32 のメニューの持ち主にする）。
- メニューは areka 全体で一度に 1 つ（通知領域から開いたメニューも数える）。開いている間は、どのゴーストのキャラクターの窓への押しとキーも SHIORI へ届けない。

## 件 1: 外からの閉じる知らせの回し先（2026-12-12 棚卸56で `reactor-popup-menu-followup` の件 4 から移した・区分 B）

- **困りごと**: `/F` の無い `taskkill` や Restart Manager の閉じる知らせが reactor の土台の窓に当たると、一番上に見えている窓へ回る。例: ゴースト 2 体を出しているとき、回った先のキャラクターの 1 席だけが閉じて areka が残る（実機では測っていない見立て）。Windows App Runtime の案内のダイアログに当たると、何も終わらない。
- **今の作り**: reactor の土台の窓（1×1・最前面・ツールの窓）は、外からの `WM_CLOSE`（`/F` の無い `taskkill`・Restart Manager）を捨てずにアプリの窓へ回す（`crates/areka-reactor/src/reactor_thread/host.rs` の `forward_close`・`close_target`）。`close_target` は reactor のスレッドの外で見えている一番上の窓を取る。
  - そこがゴーストの窓でない窓（自分のスレッドで出す Windows App Runtime の案内の作業ダイアログ・wintf のツールチップなど）だと、`WM_CLOSE` はその窓へ届いてアプリは終わらない（`reactor_close_forwarded` の記録は残る）。
  - `taskbar-button` のタスクバー用の窓（`crates/areka/src/taskbar_button.rs`・`WS_POPUP|WS_SYSMENU`・拡張 `WS_EX_APPWINDOW`・0×0・持ち主なし）は `ShowWindow` で出すので見えている窓に数えられるが、最前面の帯に無いので、ふだんはキャラクターの窓（最前面）の方が上にあり、回し先はキャラクターの窓になる見立て（Z の順は測っていない）。キャラクターの窓の `WM_CLOSE` は `on_ghost_os_close` でその席だけを閉じる（`request_close`）。席が 1 つなら終わるが、席が 2 つ以上だと 1 つ閉じるだけで、タスクバー用の窓の `on_taskbar_close`（全部の席に別れを言わせて終わる・`request_close_all`・重なりは `close_all_duplicate` で捨てる）と働きが揃わない。
  - 論点（どれを取るかは設計で決める）: ⑴ メニューを開いたときに控える前面の窓（閉じた後に前面を戻す先・`menu.rs` の `foreground`）を回す先に優先する。⑵ 持ち主の無い `WS_EX_APPWINDOW` の窓（タスクバー用の窓）を回す先に優先する＝`taskkill` の働きが「全部の席に別れを言わせて終わる」に揃う。⑶ 作業ダイアログ（`#32770`）・ツールチップの窓の型を回す先から外す。⑵ は areka-reactor がアプリの窓の型を知る形になるので、窓の拡張の旗だけで選ぶか、回す先を areka の側から渡すかも決める。
  - 参照: `.kiro/specs/completed/reactor-popup-menu/design.md` の XamlHost の節（外からの閉じる知らせの回し・既知の限り）・同 `tasks.md` の Implementation Notes・`completed/taskbar-button/design.md` の閉じる道の節。
- **望む姿**: 回った先がどの窓でも、タスクバーのボタンの「ウィンドウを閉じる」と同じに、全部の席が別れを言ってから終わる。
- **推す案**: ⑵（持ち主の無い `WS_EX_APPWINDOW` の窓を先に選ぶ）。タスクバー用の窓の `on_taskbar_close` は、席の無いときも二重の知らせも受ける。この spec が通知領域の受け口の窓を作るなら、その窓が `WM_CLOSE` を受けたときも同じ所へ回す。
- **触るファイル**: `crates/areka-reactor/src/reactor_thread/{host.rs(318),host_tests.rs(29)}`・`crates/tool-bindings/src/areka-reactor.txt` と `bindings.rs`（窓の拡張の旗か型の名を読む呼び出しを足す）。2〜4 タスク。
- **確かめ**: `taskkill` が送る先はどの窓でもありうるので、キャラクターの窓や通知領域の受け口の窓が先に受けた場合も、実機で 1 度測る。

## 2026-12-12 棚卸56の再測定（main 8db2be08）

- 前提の変化: `reactor-popup-menu`（8db2be08）が着地し、待つものは無くなった＝始められる。計画から記述への写し（`menu/describe.rs`）・WinUI3 と Win32 の分かれ道（`menu/reactor_show.rs`）・結果を読む系・入力の門は在り、収める範囲も `PopupBounds::Monitor` を選べる。アイコンを出す・切り替えで残る・終わると消える・エクスプローラーの立ち上げ直しで戻る、は `reactor-foundation` が済ませたまま（議題 1 も済み）。残るのは文言・右クリックのメニュー・左クリックとダブルクリック・ゴーストが居ない間の扱い・アイコンをゴーストごとに 1 つへ広げること。
- 古くなった記述: Approach と Boundary Candidates の「wintf に置く」「新しい `crates/areka/src/tray/`」は `areka-reactor` と `crates/areka/src/reactor/` に替わった。Current State の「`Shell_NotifyIcon` も `.ico` も無い」「枠は 7 つ」（今 14）、`on_boot_ok` が `main.rs`（今 `crates/areka-session/src/boot_seam.rs`）、Constraints の windows の機能も古い。
- 上流の口（`windows-reactor` 0.101.0 のソースで確かめ直した）: 知らせは左クリック・Enter の `on_activate` だけ。右クリックは宣言した上流の `Menu` が無ければ捨てられ、ダブルクリックと通知の押しは受け口の窓で捨てられる。上流の `Menu` は、開いたことが本体に伝わらず「メニューは一度に 1 つ・開いている間は入力を止める」を守れないので使えない見込み。残る形は ⑴ 同じスレッドの中で上流の受け口の窓（題 `windows-notifyicon`）の手続きの前に自前の受け手を挟む ⑵ アイコンの登録と受け口の窓を `areka-reactor` が自前で持つ（`completed/reactor-foundation/upstream.md` の見積もり 200〜300 行・上流は窓もアイコンも無いと自分から終わるので、生かす 1 つは別に残る）。⑴ なら受け口の窓の `WM_CLOSE` の壊れと、後の `tasktray-balloon`・`tasktray-minimize` の知らせも同じ所で受けられる。どちらも `areka-reactor` の公開の口は同じ。
- 触るファイル（確か）: `crates/areka-reactor/src/{api.rs 163, lib.rs 27, bridge.rs 51, ledger.rs 133, foundation.rs 299}`・`reactor_thread/{app.rs 111, mod.rs 433}`・受け手の新しいファイルか `reactor_thread/notify_icon.rs`（227）・`bindings.rs` と `crates/tool-bindings/src/areka-reactor.txt`・`crates/areka/src/reactor/{mod.rs 16, desk.rs 119}`と新しいファイル・`crates/areka/src/menu/{trigger.rs 640, reactor_show.rs 266, mod.rs 484}`（`MenuRequest` の `entity`・`hwnd` を読まない呼び手）と試験。決め次第: `menu/win32.rs`。
- 触らずに済むファイル: `main.rs`（703・系の登録は `reactor::register` の中）・`taskbar_button.rs`（逃げ道の Win32 のメニューの持ち主の窓に `TaskbarButtonWindow` を使うなら読むだけ）・`mcp/resolve.rs`（名前は `areka_placement::seat::seat_ghost_name` で引ける）・`Cargo.toml`・`Cargo.lock`。
- 規模: 件 1 を入れて 14〜22 タスク（本体 12〜18＝ゴーストごとのアイコンと自前の受け手の分、前より増えた・件 1 が 2〜4）。分割の案: なし。
- 先に要るもの: 無し。同じウェーブに置けない: `reactor-settings-window`（`api.rs`・`lib.rs`・`app.rs`・`reactor_thread/mod.rs`・`menu/mod.rs`）・`reactor-popup-menu-followup`・`menu-thumbnail-preview`・`popup-menu-shell-look`。`taskbar-thumbnail` と `resident-ghost-rotation` とは 0（後の方は裏のゴーストのアイコンを出すかの決めだけ合わせる）。後ろに `tasktray-ghost-icon`・`tasktray-balloon`・`tasktray-minimize`。
- 優先度の区分: A。要件定義のモデル: Opus（受け方の分かれ道は残るが、どちらも `areka-reactor` の中に収まり、自前の束縛と自前の窓の先例〔`host.rs`・`menu.rs`〕がある）。
- 見つけた穴: 文言は 127 字を超えるか NUL を含むと上流が panic する＝ゴースト名を入れる前に切り詰める。絵のファイルは起動の後に消してあるので、ゴーストごとに 2 つめのアイコンを足すなら消す時期も直す（読めないと panic）。

## 申し送り（resident-ghost-rotation より）
- 交代モードが先に着地した（着地の順は開発者の承認で入れ替え）。`crates/areka/src/menu/mod.rs` には枠 `Frame::GhostSwap` が入り、枠は 15 になった。`register_menu_poll`・`trigger.rs`・`reactor_show.rs` には触れていない。
- 隠れているゴーストかは `areka_session::ghost_swap` の問いで分かる（`is_on`・`displayed_seat`）。隠れているゴーストの窓には `wintf::ecs::WindowHidden` が付いていて、手前へ出す操作をしても見えない。左クリックの扱い（表示を替えるか）を決める（論点）。

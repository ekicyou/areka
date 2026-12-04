# ギャップ分析: multi-ghost-closing

- 調べた日: 2026-12-05（ブランチ `claude/kiro-start-multi-ghost-closing-cb5b41`・main `e4522ac0` の上・`multi-ghost-runtime` 着地済み）
- 入力: `requirements.md`（12 要件・未決 12）・`brief.md`（「棚卸㊾の再測定」と `multi-ghost-runtime` からの申し送り）・steering（product / tech / structure・roadmap の「ウェーブ編成」C33）
- 方法: コードを読んだだけ（実機・SSP・areka の MCP は使っていない）。ukadoc は MCP で `OnCloseAll`・`OnClose` を引き直した。

## 1. 要約

- **土台はほぼ揃っている**: 席の表（`GhostSeats`・`GhostSeatIndex`）、席ごとの知らせの受け口、席を降ろす関数 `ghost_seats::unseat`（窓を閉じて席を忘れ、セッションを返す・今は本番の呼び手 0＝テストだけ）、席の窓だけを閉じる `app_exit::close_windows_for_restart`、全部の席を降ろす順 `ghost_seats_shutdown`、検査用の入口で 2 体目を起こす `ghost_seat_extra::boot_extra_seat` が既にある。「1 体だけ降ろす」は新しい仕組みでなく、止まりの捌き方を `quit_app` 一択から「席を降ろす／最後なら `quit_app`」へ分ける仕事が中心。
- **足りないもの**: ⑴ 止まりかけの席を数えて「最後の 1 体」を決める 1 か所 ⑵ kanade の `OnCloseAll`（GET の握手と、OS の終了の NOTIFY）と、それを UI から指示する語彙 ⑶ `quit_app` を直に呼ぶ 9 か所（`ghost_quit.rs` 1・`ghost_switch_notice.rs` 5・`ghost_switch_boot.rs` の `fatal`・`app_exit.rs` の未結線 Alt+F4・ほか）の席ごとの振り分け ⑷ 記憶と起動中の印の並びの形・UI スレッド 1 か所からの書き込み・次の起動での復元 ⑸ メニューの「すべて終了」 ⑹ 席ごとの切り替えの断り（`MultipleSeats`）を外した後の、他の席で動いているゴーストの扱い。
- **一番強い制約は同じウェーブの約束**: 相手（`extra-character-windows`）の持ち物のテスト 3 本（本体の `menu/trigger_wired_tests.rs`・`runtime_tests/spine_third_scope_talk_tests.rs`、areka-input の `seat_route_tests.rs`）が `CloseReason::User { scope }` を組み立てる・照合する。`CloseReason::User` の形（欄を足す）を変えると相手の持ち物が壊れる。さらに `trigger_wired_tests.rs` は「席の索引の無い World でメニューの『終了』を選ぶと `CloseRequest { reason: User { scope: 1 } }` がちょうど 1 件」を固定している。メニューの枠を足すと `menu/captions.rs`（相手が触る）にも必ず触れる。
- **推す方向（設計の段で覆してよい）**: `OnCloseAll` の指示は `CloseReason` に**新しい値を足す**形（`User`・`System` の形は変えない）で運び、areka-input の `send_close_request` の口と相手のテストを無傷に保つ。止まりの捌きは `areka-session` の新しいファイル 1 つ（席の止まりの判定）に集め、既存の `quit_app` 呼び出しをそこへ通す。記憶の並びは既存の鍵のまま、置き場の並び（`areka.baseware.roots`）と同じ「1 本の文字列を `|` で区切る」前例に寄せる案が有力（ただし印は名前を持つので要注意＝§4 の D8）。
- **要調査**: SSP の測り（未決 1・2・3・4・5・9＝議題の前に・本分析では測っていない）、sylphya の書き込みが錠の下で読み直して合わせるか（UI スレッドと席の sylphya が同じ App ファイルを別の鍵で書いてよいか）、`areka.last.*` がゴーストから名前で読める鍵か（並びの形がゴーストに見えるか）、1 体を降ろす join を UI スレッドで行う時間（ほかのゴーストのアニメーションを止めないか）。

## 2. 今の姿（調べた事実）

### 2.1 止まる流れ

| 場所 | 今の振る舞い | この spec で要ること |
|---|---|---|
| `crates/areka-session/src/ghost_quit.rs`（147 行）`run_ghost_quit_phase` | 全部の席の受け口を起きた順に汲み、予約の無い停止の**最初の 1 件**で `quit_app(KanadeStopped)`・その席を `QuitSeat` に残す。2 件目以降は `ghost_quit_extra` の `debug!` で捨てる | 停止 1 件ごとに「その席を降ろす」か「最後なので `quit_app`」かを決める。2 件目以降を捨てる規則は、全員の握手を待つ形（要件 2.6・3.3）に替わる |
| `crates/areka-session/src/ghost_switch_notice.rs`（225 行）`on_ghost_stopped` | 切り替えの予約の下の停止で `quit_app` を 5 か所（予約無し・受理せず止まった・既定の失敗・迎え入れたゴーストの終了 ほか） | 5 か所とも「その席だけ」に振り分ける（要件 6.4・1.5） |
| `crates/areka-session/src/ghost_switch_boot.rs`（330 行）`fatal` | 既定へ戻せない → `quit_app(GhostFallbackFailed)`（告知・終了コード 1） | 要件 6.4 の仮置き＝その席だけを降ろし、席が 0 なら今どおりアプリを終える。**brief の触るファイルに無い** |
| `crates/areka-session/src/app_exit.rs`（367 行）`on_ghost_os_close` | Alt+F4 等。結線済みなら `send_close_request(User{scope})`、未結線なら `quit_app(OsClose)` | 結線済みは「最後の 1 体」の判定を通して `OnClose`／`OnCloseAll` を選ぶ。未結線は要件 5.4（他が居ればその席だけ） |
| 同 `quit_app`・`install_input_hooks`（強制退避） | 全部の席の窓を閉じて `AppExit::request_exit()` | 強制退避・煙・記憶を書けない終わりは今のまま（要件 5.1〜5.3） |
| 同 `close_windows_for_restart` | 席の窓だけを閉じ、窓の一式の状態を外す（終了を指示しない） | 1 体の降ろしに使える（`unseat` が既に使う） |
| `crates/areka-session/src/ghost_seats.rs`（269 行）`unseat` | セッションを取り出し・残りの知らせを汲み（`drain_notices_on_remove`）・窓を閉じ・`forget_seat`（登録済みの忘れ方 8 つを回す） | **本番の呼び手 0**。1 体の降ろしの本体にそのまま使える。取り出したセッションの `shutdown` は呼び手の仕事 |
| `crates/areka-session/src/ghost_seats_shutdown.rs`（116 行） | 降ろす順（`QuitSeat` → 起きた順）・OS の終了で 1 つの期限を順に渡す・結果は全体の 1 つ（`result`・`shiori_cut`） | 要件 4.4・7.5 のために**席ごとの結果**（どの席を打ち切ったか）を返す形が要る |
| `crates/areka-session/src/session_end.rs`（198 行） | OS の終了: 予約を下ろす → 終了相 → `quit_app(SessionEnd)` → 全席を `CloseReason::System` で同期に降ろす → 印の判定（全体で 1 つ） | `OnCloseAll`（system）を足す・印を席ごとに残す |
| `crates/areka/src/main.rs`（645 行）`after_run`・280 行 | `run()` の後に残りの席を `CloseReason::User { scope: 0 }` で降ろす（`ForceQuit` → `OnClose` の NOTIFY） | 「すべて終了」の後は全席が握手で止まっているので空振りする。強制退避などは今のまま（要件 5.1 で `OnCloseAll` を送らない＝ここは `User`／`System` のまま） |
| `crates/areka-session/src/hooks.rs`（121 行） | `SessionHooks`（areka-runtime へ渡す読み書きの口）。**強制退避の道ではない**（強制退避は `app_exit::install_input_hooks`） | brief の「Esc は `hooks.rs` 118 を通る」は古い。触る見込みは低い |
| `crates/areka-session/src/smoke_exit.rs`・`write_failure.rs` | `quit_app(Smoke)`・`quit_app(MemoryWriteFailed)` | 今のまま（要件 5.2・5.3） |
| `crates/areka-session/src/exit_wait.rs`（200 行） | 背景の仕事の門。アプリに 1 つ（`begin_close` で閉じる） | 1 体の降ろしでは門を閉じない（要件 9.5 の仮置き）。席ごとの門は無い |

### 2.2 kanade（終了の握手）

- `CloseReason`（`crates/areka-kanade/src/msg.rs` 36 行・623 行のファイル）は `User { scope: u32 }`／`System` の 2 値。`as_ref_str` で Ref0。`KanadeMsg::CloseRequest { reason }`・`ForceQuit { reason }`。
- 握手の入口は `schedule/steady.rs`（**926 行**＝上限の近く）の `on_close_request`（トーク中は `pending_close` へ記録）→ `begin_close`（`events::on_close` の GET → `Phase::ClosePending`）。
- `schedule/close.rs`（543 行）: `ClosePending` の 204 → 追加のイベント無しで `Unloading{CloseSilent}`（コメントに「OnCloseAll は発行しない」）。値 → `CloseTalkWait`（期限つき）→ `Unloading{Quit}`。
- `schedule/mod.rs`（738 行）`force_quit`: `on_close_notify`（NOTIFY・Ref0 だけ）→ `Unloading{Forced}`。
- `schedule/change.rs`（449 行）: 切り替えの `OnGhostChanging` の 204 → `events::on_close(System)` → `ChangeClosePending`。切り替え中の終了要求は `yield_to_close` で `ClosePending`／`CloseTalkWait` へ合流（`OnClose` は送り済み）。`schedule/boot.rs`（353 行）: 起動中の終了要求は `pending_close` に記録。
- `schedule/events.rs`（**946 行**）: `on_close`・`on_close_notify` がここ。`OnCloseAll` の組み立ては兄弟の新しいファイルへ（brief どおり）。
- `schedule/types.rs`（419 行）: `Phase`（`ClosePending`・`CloseTalkWait`・`ChangeClosePending`・`ChangeCloseTalkWait` ほか）・`pending_close: Option<CloseReason>`。
- `OnCloseAll` の語が出るのは「送らない」ことを固定する所だけ: `close.rs` のテスト（387 行）・`crates/areka-kanade/tests/kanade/close_test.rs`・`close_test_handshake_tests.rs`、`crates/areka-ghost/tests/ghost/spine_e2e_test_tests.rs`（偽の SHIORI の綴りの確かめ）。要件 11.3 の「意図を変えずに書き直してよい」の対象。

### 2.3 `CloseReason` の利用者（ウェーブの約束に関わる）

| ファイル | 持ち主 | 使い方 |
|---|---|---|
| `crates/areka-input/src/lib.rs` 247 `send_close_request(&mut self, reason: CloseReason)` | 相手が触る（約束で**触らない**） | 型を運ぶだけ（`KanadeMsg::CloseRequest { reason }` を組む）。`CloseReason` に値を足しても変更は要らない。`KanadeMsg::CloseRequest` に欄を足すとここが壊れる |
| `crates/areka-input/src/seat_route_tests.rs` 60・64 | 相手の crate（約束で触らない） | `CloseReason::User { scope: 0 }` を組み立てる |
| `crates/areka/src/menu/trigger_wired_tests.rs` 150 | 相手が触る（要件の Adjacent で触らない） | メニューの「終了」→ `CloseRequest { reason: CloseReason::User { scope: 1 } }` が**ちょうど 1 件**（席の索引の無い World・`put_first_seat_map` だけ） |
| `crates/areka/src/runtime_tests/spine_third_scope_talk_tests.rs` 240 | 相手が触る | kanade へ直に `CloseReason::User { scope: 0 }` を送り、`OnClose` の GET を確かめる |
| `crates/areka/src/menu/mod.rs` 432・`app_exit.rs`・`main.rs` 280 | この spec | 送り手 |
| `crates/areka-ghost/tests/ghost/{common, spine_e2e_test_s4_close_handshake, spine_e2e_test_s5_close_deadline}.rs`・`areka/src/runtime_tests/spine*.rs`・`menu/{mod_wiring,seat_pair}_tests.rs` | この spec（相手と重ならない） | 組み立て・照合 |

→ **`CloseReason::User { scope }` に欄を足す案（brief の推す形を素直に読んだもの）は相手の持ち物を 3 本壊す**。値を足す案なら壊れない（§3.1）。

### 2.4 記憶と起動中の印

- 鍵: `PersistKey::LastGhost`（`areka.last.ghost`＝フォルダ名）・`LastRunning`（`areka.last.running`＝**ゴーストの名前**＝`descript.txt` の `name`、無ければフォルダ名・`boot_resolve::running_name`）。どちらも App の範囲の文字列 1 つ（`crates/areka-sylphya/src/persist/mod.rs` 324 行）。表は `[last]`。`keytable.rs` 137・140 に `file("areka.last.ghost")` ほか。
- 書く所（brief より多い）:
  - 起動の前の印: `boot_resolve::write_session_mark`（UI スレッドから実 fs へ直に `save_app`）。
  - 起動の成功: `LastUsed::record_in`（`boot_resolve.rs` 652〜）が**席の sylphya の送り口**で App へ `LastGhost` を投函（検査用の入口の席は書かない）。
  - 定常到達: `ghost_switch_notice.rs` 217 が**席の sylphya の送り口**で App へ `LastRunning` を投函。
  - 切り替えで降ろした直後: `boot_resolve::write_switch_drop`（UI から直に `LastGhost`＝既定・`LastRunning`＝切替先）。呼び手 `ghost_switch_boot.rs` 68。
  - 終わり: `session_mark::settle_session_mark` → `clear_session_mark`（UI から直に `LastRunning` を消す）か `keep_session_mark`。判定 `session_mark_verdict` は**アプリ全体で 1 つ**（最初の出所・倒れた旗・`shiori_cut`・降ろしの成否）。
  - 置き場の並び: `crates/areka/src/roots/edit.rs` 294 が `app_scope_seat` の席の sylphya で App へ書き、無ければ UI から直に書く（コメント「同じファイルを 2 か所から書かない」）。
- 読む所: `boot_config.rs` 278（`read_session_mark` → 前回落ちたゴーストの名前 → `main.rs` の `first_boot_origin` で `OnBoot` の Ref6/7）・`boot_resolve.rs` 578・611（印が在れば最後のゴーストを読まない）・`read_last_ghost`。**`boot_config.rs` は brief の触るファイルに無い**。
- 書き込みの道: `save_scope` は鍵ごとの書き込みを錠（1 秒待つ）の下で行う（`kvs::write_within_wait` → `Store::try_write`）。並びを読み直して足し引きする書き方（読む → 書く）は、書き手が 2 つ以上だと抜ける（要件 7.7 の「書き合いで欠けない」）。
- 並びを 1 本の文字列で持つ前例: `areka.baseware.roots`（`roots/resolve.rs` の `MEMORY_SEPARATOR = '|'`・`encode_memory`／`decode_memory`）。`|` は Windows のフォルダ名に使えないので、**フォルダ名の並びなら**区切りとして安全で、今の 1 つの値もそのまま「1 体の並び」として読める（古い記憶と互換）。印は**名前**を持つので `|` を含みうる（`descript.txt` の `name` は自由）。

### 2.5 席ごとの切り替え

- 入口 `ghost_switch_entry.rs`（333 行）`request_ghost_switch_with` が `seats_running(world) >= 2`（席の索引の数）で `SwitchVerdict::MultipleSeats` を返して断る。外すと、ほかの段（予約・降ろす・迎える）は既に席ごと（`multi-ghost-runtime` で割られた）。
- `SwitchVerdict` は本体の `install/overwrite.rs` 128 が網羅で照合する。値を消す・足すと `overwrite.rs` に触れる（**brief の触るファイルに無い**・相手とは重ならない）。
- 特別な名前（`random`・`sequential`・`lastinstalled`）は `areka_runtime::special_name::resolve_special_name`（areka-runtime＝約束で触らない）が解く。要件 6.5（ほかの席のゴーストを候補から外す）は、`ghost_switch_entry.rs` が渡す目録 `entries` を先に絞れば areka-runtime に触らずに済む。
- 要件 6.3（切り替え先がほかの席で動いている）は `GhostSeats::seat_of_folder` で判定できる（検査用の入口の重複の断り `ExtraSeatRefusal::DuplicateGhost` と同じ判定）。

### 2.6 席を持たない注文と保留（申し送り）

- `ghost_seats::app_scope_seat`（由来が `Startup` の席のうち最も先に起きた席）を使う所: 本体の `install/order_seat.rs`（インストールの注文の宛先）・`update/desk.rs` 316（更新の注文の宛先・**触らない約束**）・`roots/edit.rs` 294（**App の範囲の書き手**）。
- → `app_scope_seat` の意味を「由来を問わず最も先に起きた席」へ広げると、`update/desk.rs` に触れずに更新の宛先も直る。しかし `roots/edit.rs` の書き手まで検査用の入口の席へ広がり、要件 7.9 と食い違う。宛先と書き手を別の関数に分ける要がある（`roots/edit.rs` に触る）。
- 降りた席あての結果: インストールは `install/desk.rs` の `send_held` が `is_gone` で捨てて `install_event_seat_gone`（席つき・ゴースト名なし）。更新は `update/desk.rs` の `send_tail` が席のセッションを引けず `drop_tail(reason="no_ghost")`（**席もゴースト名も無い**）。どちらも触らない約束のファイル。
- 終わりの後始末が読む名前と倒れた旗: `ghost_seats_shutdown::startup_seat`（`session_end.rs` 117・`main.rs` 538）。起動の席が 1 体の終了で降りると `None`＝倒れた旗は偽・告知の名前は無い。

### 2.7 メニュー

- 枠は `menu/mod.rs` の `Frame`（12 値）と `Frame::ORDER: [Frame; 12]`。項目名の表 `menu/captions.rs` の `FRAME_CAPTIONS` は `frame as usize` で引くので、**枠を足すと `captions.rs` と `captions_tests.rs`（表の長さ＝枠の数を固定）に必ず触る**。`menu/plan.rs` の `group_of` も網羅の match。
- 「終了」の動作 `request_close` は席の `MouseWiring::send_close_request(User { scope })` を 1 件送るだけ。
- `dist/README.txt` 166・180 行は「12 の項目」「『終了』: areka を終わります」、393 行は「複数のゴーストを同時に出すことはできません」。

### 2.8 起動での並びの復元

- 1 体目は `main.rs` が起こす。2 体目以降を起こす本番の関数は `ghost_seat_extra::boot_extra_seat`（由来 `TestEntry`・`BootOrigin::Plain` を固定）で、呼び手は本体の `seat_extra_boot.rs`（`--test-extra-ghost`）。由来と起動のイベントの材料を引数に取る形へ広げれば復元に使える。
- 重なりの断り（同じフォルダ）・見つからない・読めない・起きないの記録は既にある（要件 8.2・8.3 の土台）。

### 2.9 ukadoc（MCP で引き直した）

- `OnCloseAll`: 「SSP自体が終了する際に発生」。「すべて終了」・唯一起動中のゴーストの「終了」・OS のシャットダウン。Reference0＝`user`／`system`。Reference1＝**終了操作したメニューが属するキャラクターのスコープ番号**（popupmenu.type に影響される）・Reference2＝**終了操作したウインドウのキャラクターのスコープ番号**。https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnCloseAll
- `OnClose`: 「SSPでは、OnGhostChanging、OnCloseAllに対してスクリプトが返されなかった（204）場合、続けてこのイベントが発生する」。https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnClose
- 沈黙: ほぼ同時の 2 体の「終了」・「すべて終了」でメニューを出していないゴーストの Ref1/2・別れの台詞を同時に流すか・OS の終了での `OnClose` の有無・`\-` で最後の 1 体が止まったとき。要件の未決 1〜4・9 と一致（SSP の測りが要る）。

## 3. 要件ごとの対応（Existing／Missing／Constraint／Research）

| 要件 | 既にある | 足りない | 制約・要調査 |
|---|---|---|---|
| 1 1 体だけの終了 | `unseat`・`close_windows_for_restart`・席ごとの受け口・`forget_seat` の忘れ方 8 つ・MCP の宛先は席の表から引く | 止まりかけの席の集まり・停止 1 件ごとの振り分け・`session.shutdown` の呼び所・1.5 の Fault の扱い（今は `FirstExit` → 告知と終了コード 1）・1.6 の重なった指示の記録 | 1 体を降ろす join を UI スレッドで行う時間（1.2「ほかのアニメーションを止めない」）＝要調査 |
| 2 `OnCloseAll` | `OnClose` の GET の握手・期限・204 の無言終了 | `OnCloseAll` の GET と 204 → `OnClose` の段・UI からの指示の語彙・「すべて終了」で全席へ送る口・全員の握手を待ってから `quit_app` | `steady.rs` 926・`events.rs` 946 行＝足す分は兄弟の新しいファイルへ。2.5 は切り替え中（`ChangeClosePending`＝`OnClose` 送り済み）に最後の 1 体になった場合の規則が無い（§5 の 6） |
| 3 ほぼ同時 | 同じ巡の止まりを席を起きた順に捌く決め | 受け付けた時点で「止まりかけ」に数える 1 か所 | kanade が終了要求を読み捨てる段（起動前の `Idle` など）で印だけが残ると、アプリが終わらない＝要調査（全段の `CloseRequest` の扱いの洗い出し） |
| 4 OS の終了 | 1 つの期限を順に渡す・3 秒・見張りが補助プロセスを終わらせる・席ごとの記録 `seat_shut_down` | `force_quit` で `OnCloseAll` の NOTIFY を先に積む形・席ごとの打ち切りの結果・席ごとの印 | 未決 4（SSP の測り） |
| 5 アプリ全体 | 強制退避・煙・記憶を書けない終わりはそのまま | 5.4（未結線の Alt+F4 で他が居ればその席だけ） | — |
| 6 席ごとの切り替え | 席ごとの予約・段・切替先の起動・既定への戻し | 断りを外す・ほかの席で動いているゴーストの断り・特別な名前の候補の絞り・失敗をその席だけに収める（`ghost_switch_notice.rs` 5 か所・`ghost_switch_boot.rs` の `fatal`）・`write_switch_drop` の並び版 | `SwitchVerdict` の値の名前（`MultipleSeats` の意味が変わる）と `install/overwrite.rs` の網羅の match |
| 7 印と記憶の並び | 起動前の印・定常到達の印・起動の成功の記憶・切り替えの記憶・判定 1 つ | 並びの形・UI スレッド 1 か所からの書き込み・席ごとの印の判定・検査用の入口の除外 | 7.4 と 7.5 の食い違い（§5 の 1）・名前の並びの区切り（§4 D8）・sylphya の錠の下の合わせ方＝要調査 |
| 8 復元と Ref6/7 | `boot_extra_seat`・記録の断り・`first_boot_origin` | 並びを順に起こす呼び所（`seat_extra_boot.rs` の隣）・印の並びから Ref7 を選ぶ | `boot_config.rs` が触るファイルに入る。未決 9（SSP の測り） |
| 9 仕掛かりと宛先 | `install_event_seat_gone`・`exit_wait` の門 | `app_scope_seat` を宛先と書き手に分ける・`startup_seat` の読み手 | 更新の捨てに席とゴースト名が付かない（`update/desk.rs` に触らない約束）＝§5 の 3 |
| 10 メニュー | 「終了」の項目・`closebutton.caption` | 「すべて終了」の項目 | 枠を足すと `captions.rs`（相手）に触れる・`trigger_wired_tests.rs`（相手）が 1 体のときの「終了」の送り物を固定＝§5 の 2 |
| 11 互換 | 1 体の全経路と決定論テスト | 1 体の「終了」と OS の終了で `OnCloseAll` が先に届く分のテストの書き直し | 相手の持ち物のテスト（`spine_third_scope_talk_tests.rs`）は kanade へ `User` を直に送るので、値を足す案なら変わらない |
| 12 検証・文書 | 記録の欄 `seat`・`ghost` の決まり（`completed/multi-ghost-runtime/log-field-check.md`）・1,000 行の見張り | テスト・§8 の行・網羅台帳の `OnCloseAll` の行（`doc/ukadoc-coverage/ledger/shiori.toml` 1874）・README | §8 の OS の終了の行（321 行）は「`OnCloseAll` は送らない」と書く＝直す対象 |

## 4. 実装の方式の選択肢

### D1 `OnCloseAll` の指示を kanade へどう運ぶか

| 案 | 中身 | 利点 | 欠点 |
|---|---|---|---|
| **A 値を足す**（推す） | `CloseReason` に「すべて」の値を足す（例: 利用者の「すべて」はスコープを持つか持たないか、OS の「すべて」）。`User { scope }`・`System` の形は変えない | areka-input の `send_close_request`・相手の 3 本のテストが無傷。kanade へ直に `User` を送る今のテストは `OnClose` のまま（要件 11） | `CloseReason` を網羅で照合する所（`as_ref_str` ほか）に腕が増える。「すべて」と「1 体」を値で分けるので、呼び手が値を選び違える余地がある |
| B 欄を足す | `User { scope, all }`・`System { all }` | 形が素直 | 相手の持ち物 3 本（`seat_route_tests.rs`・`trigger_wired_tests.rs`・`spine_third_scope_talk_tests.rs`）がコンパイルで壊れる＝約束に反する |
| C 別の知らせ | `KanadeMsg` に新しい値（例:「すべて終了の要求」）を足し、UI は席のセッションの kanade の送り口（`GhostSession::kanade`）から送る | `CloseReason` に触れない | `MouseWiring` を通らない 2 本目の終了の道ができる（`menu/mod.rs` の「メニューだけの終了の道は作らない」の方針に反する）。`KanadeMsg` の網羅の match（actor・spine の写し）が増える |

### D2 kanade の段の持ち方

- A: `Phase::ClosePending` に「`OnCloseAll` の応答待ちか」を持たせる（204 なら `OnClose` の GET を送って普通の `ClosePending` へ）。
- B: 新しい段 `CloseAllPending` を足す（`close.rs` の兄弟か `close.rs` の中・`mod.rs` の振り分けと段の名前の表に足す）。
- どちらも `begin_close`（`steady.rs` 926 行）で値を見て `OnCloseAll` を出す分岐が要る。`steady.rs` は 1,000 行に近いので、握手の入口を `close.rs` か新しいファイルへ移す形を設計で選ぶ。`pending_close`・`yield_to_close`・`record_pending_close` は `CloseReason` を運ぶだけなので、案 D1-A なら形はそのまま通る。

### D3「最後の 1 体」の判定の置き場

- 推す形: `areka-session` に新しいファイル（席の止まりの判定）を置き、席ごとの「止まりかけ」の印（席の表の値か `GhostSeatMap`）と、`decide_close(world, seat) -> 1 体／すべて` を持つ。メニュー（`menu/mod.rs` の `request_close`）・Alt+F4（`app_exit.rs` の `on_ghost_os_close`）・「すべて終了」はここを通してから送る。停止の受け手（`ghost_quit.rs`・`ghost_switch_notice.rs`・`ghost_switch_boot.rs`）は同じファイルの `on_seat_stopped(world, seat, origin)` を呼び、「席を降ろす／最後なら `quit_app`」を決める。
- 席の索引が無い World（`trigger_wired_tests.rs` の形）で何を送るかを決めておく要がある（索引が無い＝判定できない → 今と同じ `User` を送る、が相手のテストを無傷に保つ形）。
- 止まりかけの印の残り: kanade が終了要求を読み捨てる段があると印だけが残り、残りのゴーストの「終了」が `OnCloseAll` になった後もアプリが終わらない。`Idle`（起動前）・`Stopped` での `CloseRequest` の扱いを洗い出し、読み捨てる段では印を付けない（または kanade の止まりの知らせで必ず外れる）形を設計で示す。

### D4 1 体の降ろしの join をどこで行うか

- A: UI スレッドで `unseat` → `session.shutdown(reason)`（切り替えの `take_down` と同じ・前例あり）。kanade は握手で止まっているので待つのは SHIORI の後始末と seriko の join。
- B: 取り出したセッションを背景のスレッドで降ろす。UI を塞がないが、降ろし終わりの知らせと、記憶の書き出しの順（印から外すのは降ろし終えた後）を別に組む要がある。
- 要件 1.2（ほかのゴーストのアニメーションを止めない）に効く。所要は実機で測る項目（要調査）。

### D5 メニューの「すべて終了」

| 案 | 中身 | 重なり |
|---|---|---|
| A 枠を足す | `Frame::CloseAll`・`ORDER` を 13・`FRAME_CAPTIONS` に 1 行・`group_of` に 1 腕 | `captions.rs`・`captions_tests.rs`（相手が `UNQUERIED_POPUPMENU_RESOURCES` の TODO を直す見込み）に触る＝相手のセッションと行を分ける約束が要る |
| B 「終了」の枠が 2 項目を返す | `MenuItem` の中身に「横並びの葉の列」を足し、`plan.rs` の `convert` が複数の要素を返す | `captions.rs` に触らない。`plan.rs`・`mod.rs` の形が変わる（相手は触らない） |
| C 相手の着地を待つ | 「すべて終了」だけを後回し | 要件 10 が未達で着地する |

### D6 記憶の並びの形

| 案 | 中身 | 利点 | 欠点 |
|---|---|---|---|
| A 既存の鍵に `|` 区切り | `areka.last.ghost` をフォルダ名の並びにする（置き場の並びと同じ前例） | 古い記憶（値 1 つ）がそのまま 1 体の並びとして読める・鍵が増えない | `areka.last.running` は名前を持つので `|` を含みうる → 印もフォルダ名に替えて Ref7 の名前は次の起動で `descript.txt` から引く／名前を逃がす（エスケープ）／名前とフォルダを組で持つ、のどれかが要る |
| B 新しい鍵 | 並び専用の鍵を足す（例: `areka.last.ghosts`） | 古い鍵の意味を変えない | 古い鍵との二重管理・sylphya の `PersistKey`・`keytable.rs`・`format.rs` の `[last]`・`store/import.rs` に触る |
| C TOML の配列 | 値の型を配列に | 区切りの問題が無い | sylphya の値は文字列 1 つの前提（`PersistKey` の値・kvs）で、変更が大きい |

- `areka.last.*` がゴーストから名前で読める鍵か（`keytable.rs` の `file(...)` が `getproperty` の表か）を確かめる（要調査）。読めるなら並びの形はゴーストに見える。

### D7 App の範囲の書き手を 1 か所に

- A（推す）: 並び・印は UI スレッドから実 fs へ直に書く（`write_session_mark`・`write_switch_drop`・`clear_session_mark` と同じ道）。`LastUsed::record_in` の App の部分（`LastGhost`）と `ghost_switch_notice.rs` 217 の `LastRunning` の投函を UI の書き込みへ移す。置き場の並び（`roots/edit.rs`）は今の書き手（起動の席の sylphya）のままか、同じく UI へ寄せるかを選ぶ。
- B: 「App の範囲を書く席」を 1 つ決め、その席の sylphya へ全部を投函する。席が降りたら書き手を移す（申し送りの「書き手を残った席へ移す」）。
- 同じファイルを UI と席の sylphya が**別の鍵で**書いてよいかは、sylphya の `try_write` が錠の下で読み直して合わせるかで決まる（要調査）。並びの読み直し → 書き戻しは、書き手が 1 つでないと抜ける。

### D8 終わりの印を席ごとに

- `shutdown_all_seats` が席ごとの結果（降ろせたか・打ち切ったか）を返し、`session_mark_verdict` を「アプリ全体の理由（出所・`run()` の失敗）」と「席ごとの理由（打ち切り・降ろしの失敗）」に分ける。印は「きれいに止まらなかった席のゴーストだけを残した並び」になる。
- 途中で失敗（Fault）した席の印を、後のきれいな終わりでどう扱うか（§5 の 1）。

### D9 並びの復元

- `boot_extra_seat` に由来（`Startup` か新しい「復元」）と起動の材料（`BootOrigin`）を引数で渡す形へ広げ、`seat_extra_boot.rs` の隣で並びの 2 体目以降を起こす。1 体目は今の起動の決め方（並びの先頭→ 残りの段）。
- 印が残っていた起動（きれいに終わらなかった）では並びを復元しない（要件 8.5 の仮置き）。

### D10 席を持たない注文の宛先

- `app_scope_seat`（宛先）と「App の範囲の書き手」を 2 つの関数に分ける。宛先の関数の意味を変えるだけで `update/desk.rs`・`install/desk.rs` に触れずに直る（両方とも `order_seat` 経由で `app_scope_seat` を呼ぶ）。書き手は `roots/edit.rs` が呼ぶ側を新しい関数へ替える（`roots/edit.rs` に触る）。

## 5. 要件と食い違う・要件を直すべき見つけ

1. **要件 7.4 と 7.5**: 7.5 は「SHIORI の失敗で止まったゴーストを起動中の印に残す」、7.4 は「アプリがきれいに終わったら起動中の印を消す」。2 体のうち 1 体が途中で失敗し、残りの 1 体が後で「終了」できれいに終わると、7.4 が 7.5 で残した印を消す。きれいな終わりで消すのは「その終わりで止めたゴーストの分」だけ、と書き分ける要がある（8.5・8.6 の Ref7 の出し方にも効く）。
2. **要件 10（とくに 10.2）と同じウェーブの約束**: ⑴ 「すべて終了」の枠を足すと相手の `menu/captions.rs` と `captions_tests.rs` に必ず触れる（未決 10 はこれを予見済み）。⑵ それとは別に、相手の `menu/trigger_wired_tests.rs` が「1 体のときにメニューの『終了』を選ぶと `CloseRequest { reason: CloseReason::User { scope: 1 } }` がちょうど 1 件」を固定している。要件 10.2 で 1 体の「終了」を `OnCloseAll` にするとき、送る値を変えるとこのテストが落ちる。設計は「席の索引の無い World では今と同じ値を送る」か「1 体の判定を kanade に届く値でなく別の形で伝える」か、相手と照合の行を分ける約束を結ぶ必要がある。Boundary Context の「触らないファイル」の列挙に、この照合の事実を書き足すのがよい。
3. **要件 9.1・12.2 と「`update/desk.rs` に触らない」**: 降りた席あてのネットワーク更新の結果は、今 `update/desk.rs` の `drop_tail` が `reason="no_ghost"` で捨てる記録になり、席の識別子もゴーストの名前も付かない。9.1 の「席とゴーストの名前つきで記録」を更新にも求めると `update/desk.rs`（`background-result-tick-wake` と重なる）に触れる。更新は「捨てたことの記録（理由つき）」までに緩めるか、席を降ろす側（この spec の持ち物）で「この席に仕掛かりの更新が在った」ことを名前つきで記録する形にするかを決める。
4. **要件 9.2 の仮置き（由来を問わない）と 7.9**: 宛先を「由来を問わず最も先に起きた席」にするために `app_scope_seat` を広げると、同じ関数を App の範囲の書き手に使っている `roots/edit.rs` が検査用の入口の席から App の範囲を書くようになり、7.9 と食い違う。宛先と書き手を分けることを要件（または設計）で明記し、触るファイルに `roots/edit.rs` を足す。
5. **要件 2.5 と切り替えの途中の終了**: 切り替えの `OnGhostChanging` が 204 のとき kanade は既に `OnClose` を送っている（`ChangeClosePending`）。その間に「終了」でそのゴーストが最後の 1 体になると、`OnCloseAll` を `OnClose` より先に送れない。2.5 の例外（切り替えで `OnClose` を送り済みなら `OnCloseAll` を送らない、など）を決める要がある。
6. **要件 3.1 の「受け付けた時点で止まりかけに数える」と kanade の読み捨て**: kanade が終了要求を読み捨てる段（起動前の `Idle` など）で UI だけが止まりかけに数えると、その席は止まらないまま数えられ、残りの「終了」の後もアプリが終わらない。「受け付けた」を「kanade が握手に入った（または保留に記録した）」と読むか、読み捨てる段を無くすかを要件か設計で決める。
7. **brief の触るファイルの漏れ（要件の Boundary に影響）**: `ghost_switch_notice.rs`（`quit_app` 5 か所）・`ghost_switch_boot.rs`（`fatal`・`write_switch_drop`）・`ghost_switch.rs`・`boot_config.rs`（印を読む）・kanade の `schedule/steady.rs`（926 行・`begin_close`）・`schedule/change.rs`・`schedule/boot.rs`・本体の `install/overwrite.rs`（`SwitchVerdict` の網羅）・`roots/edit.rs`・`seat_extra_boot.rs`・`menu/plan.rs`。どれも相手（`extra-character-windows`）とは重ならないが、`ghost-call` との直列の重なりの見立てに足す。逆に `hooks.rs` は強制退避の道ではない（brief の記述が古い）ので触る見込みが低い。

## 6. 工数とリスク

- **工数: L（1〜2 週）**。brief の見立て 11〜15 タスクに対し、§5 の 7 の漏れ（切り替えの止まり 5 か所・`fatal`・印を読む所・メニューの形）と、記憶の並びを UI 1 か所へ寄せる仕事・席ごとの印・並びの復元で、上限の側（15 前後）に寄る見込み。
- **リスク: 中〜高**。止まりの判定の 1 か所化そのものは既存の前例（席の表・同じ巡の捌き）に乗るが、⑴ 相手の持ち物のテストを壊さずに `OnCloseAll` の指示を運ぶ形 ⑵ 止まりかけの印が残ってアプリが終わらない落とし穴 ⑶ 記憶の並びの書き手の一本化と古い記憶との互換、の 3 点は設計で誤ると後から動かしにくい。

## 7. 設計の段への申し送り（要調査）

- **R1 SSP の測り**（議題の前に・制御側の判断）: 未決 1（ほぼ同時の「終了」）・2（他のゴーストへの Ref1/2）・3（別れの台詞を同時か順か）・4（OS の終了の `OnCloseAll`／`OnClose`）・5（切り替え先がほかの席で動いているときの SSP の振る舞い）・9（2 体を動かしたまま強制終了した次の起動の Ref6/7 と並び）。
- **R2 sylphya の書き込みの合わせ方**: `Store::try_write` が錠の下で記憶のファイルを読み直して鍵ごとに合わせるか。合わせるなら UI と席の sylphya が別の鍵を同じファイルへ書いてよい。合わせないなら App の範囲の書き手を 1 つに限る。
- **R3 `areka.last.*` の見え方**: `keytable.rs` の `file("areka.last.ghost")` 等がゴーストの `getproperty`／`setproperty`（`shiori4-host-requests`）から名前で読める表か。読めるなら並びの形の変更はゴーストに見える振る舞いの変更になる（§8 の行に足す）。
- **R4 1 体の降ろしの所要**: UI スレッドで `session.shutdown` を待つ時間（SHIORI の後始末と seriko の join）が、ほかのゴーストのアニメーションを目に見えて止めないか。切り替えの `take_down` の実測があれば流用できる。
- **R5 kanade の全段の `CloseRequest` の扱い**: `Idle`・`Booting`・`Steady`・選択待ち・切り替えの各段・`Close*`・`Unloading`・`Stopped` で、記録・合流・読み捨てのどれになるかの表（D3 の落とし穴の判定）。

## 8. 次の段

- 要件ディスカッション（`kiro-requirements-discussion`）で §5 の 1〜6 と未決 1〜12 を議題にする（R1 の SSP の測りは議題の前）。
- その後 `/kiro-design multi-ghost-closing` で §4 の D1〜D10 から選ぶ。

## 9. 要件ディスカッションから設計の段へ回す事項

§4 の D1〜D10 と §7 の R2〜R5 に加えて、要件の自明な直し（§5 の 1〜6 を要件へ反映）から出た「どう作るか」を残す。

- **D11 降りた席あての仕事を捨てた記録の置き場**（要件 9.1・12.2）: 本体の `update/desk.rs`（`drop_tail` の `reason="no_ghost"`）・`install/desk.rs` に触らずに、どの席とゴーストあての仕事を捨てたかを辿れる形。候補＝席を降ろす側（この spec の新しい判定のファイル）が、降ろした席の識別子とゴースト名を記録し、捨てる側の記録と時刻・席で突き合わせられるようにする。
- **D12「受け付けた」の意味と読み捨て**（要件 3.1・3.6）: 止まりかけの印をいつ付け、kanade が指示を読み捨てた（起動の前の `Idle` など）ときにどう外すか。§4 の D3 と §7 の R5 の表で決める。
- **D13 席の索引の無い World での「終了」**（要件 10.2・Boundary の相手のテスト）: 相手の `menu/trigger_wired_tests.rs` が固定する「`CloseRequest { reason: User { scope } }` がちょうど 1 件」を保ったまま、1 体のときの「終了」を `OnCloseAll` にする形（§4 の D1-A・D3）。
- **D14 切り替えの途中の終了**（要件 2.5）: `OnGhostChanging` の 204 で `OnClose` を送り済み（`ChangeClosePending`）のゴーストが最後の 1 体になったとき、`OnCloseAll` を送らずにその握手で止める段の作り。
- **D15 メニューの「すべて終了」の形**（要件 10）: §4 の D5。相手の `menu/captions.rs`・`captions_tests.rs` に触らない形（D5-B）を先に検討し、どうしても触るなら相手のセッションと行を分ける約束を結ぶ。

## 10. SSP の測り（SSP/2.9.42・2026-12-05）

- **方法**: SSP の MCP で `えも2DEBUG`（`C:\home\maz\git\ghost_dev\debug\emo2-debug`）から `\![call,ghost,窓際のぱすたさん]`（`C:\wintools\ssp\ghost\pasta-in-windows`）で 2 体にし、右クリックのメニューを画面の操作で押した。届いた要求は、2 体の pasta の記録（`profile/pasta/logs/pasta.log`・debug の段は SHIORI の要求を全部書く）を操作の前に控えたバイト位置から読んだ。排他テストの机を取って行い、終わった後は SSP を `えも2DEBUG` 1 体に戻した。SSP 自身の `ssp_shiori_log.txt` は閉じる場面を含まない古い区間しか無く、根拠に使っていない。
- **測った結果**:

| 操作 | 届いた要求（2 体とも） | そのほか |
|---|---|---|
| 1 体目（スコープ 0）のメニューの「全て終了」 | `OnClose`・Ref0＝`user`・Ref1＝0・Ref2＝0。**`OnCloseAll` は 0 件** | 2 体へ同じ ms に送った。別れの台詞は同時に流れ、それぞれ自分の台詞の後に unload（3.9 秒・6.7 秒） |
| 1 体目の相方（スコープ 1）のメニューの「全て終了」 | `OnClose`・Ref0＝`user`・Ref1＝1・Ref2＝1（**メニューを出していないゴーストにも同じ番号**）。`OnCloseAll` は 0 件 | 同じ ms に送った。unload は 5.7 秒・11.5 秒 |
| 2 体目へ台本の `\-` | 2 体目は unload だけ。1 体目へは何も届かない | 1 体目は動き続けた |
| 唯一起動中のゴーストのメニューの「終了」 | `OnClose`・Ref0＝`user`・Ref1＝0・Ref2＝0。**`OnCloseAll` は 0 件** | SSP が終わった |
| 2 体目から `\![change,ghost,えも2DEBUG]`（切り替え先が別の席で動いている） | どちらにも何も届かない（`OnGhostChanging` 無し） | エラーの記録 0 件・2 体とも動き続けた |
| メニューの形 | — | 1 体のときも 2 体のときも「終了（Ctrl+W）」と「全て終了（Ctrl+Q）」の両方を出す |
| 「全て終了」の後の起動 | 2 体とも普通の `OnBoot` | 2 体の並びを戻した。1 体を `\-` で閉じた後に最後の 1 体を「終了」した次の起動は、その 1 体だけを戻した |

- **ukadoc との食い違い**: ukadoc の `OnCloseAll` は「すべて終了」と唯一起動中のゴーストの「終了」で起きると書くが、SSP/2.9.42 はどちらでも送らなかった（要件 2.1・2.2 の議題）。
- **要件の決めとの照らし合わせ**: 別れの台詞を同時に流す（要件 2.9）・切り替え先が別の席で動いていれば切り替えない（要件 6.3）・きれいな終わりの後に並びを戻す（要件 8.1）・1 体だけきれいに止めたゴーストは並びから外す（要件 7.3）は SSP と一致した。ほかのゴーストへ渡す Ref1・2（要件 2.2＝空）とメニューの「すべて終了」を 2 体以上のときだけ出す形（要件 10.1・10.2）は SSP と違った。

## 11. 設計の段（2026-12-05）

- 発見の種類: 軽い発見（既存の席の土台の拡張）。コードの調べは下請け 2 本（kanade の閉じの段の全段の表・sylphya の書き込みと `areka.last.*` の読み手）と、本体の止まりの出口・メニュー・切り替えの直読み。外部の依存は足さないので外部の調べはしていない。
- 使った規則: `kiro-spec-design` の `design-principles`・`design-discovery-light`・`design-synthesis`・`design-review-gate`、steering の `product`・`tech`・`structure`、テンプレート `design.md`。

### 11.1 §7 の要調査の答え

- **R2 sylphya の書き込み**: 1 回の書き込みは SQLite の 1 トランザクションで、自分の鍵だけを upsert／削除する（`crates/areka-sylphya/src/store/write.rs` の `run_transaction`）。ファイル全体の写しを書き戻さない。別の書き手が別の鍵を書いても消し合わない。同じ鍵を 2 か所から書くと後の書き込みが勝つ。→ App の範囲の 2 つの鍵（`areka.last.ghost`・`areka.last.running`）の書き手を 1 つにすれば足り、置き場の並びは今の書き手のままでよい。
- **R3 `areka.last.*` の見え方**: `keytable.rs` の `file(...)` の行は名前で読む表で、ゴーストの `get_property`（SHIORI のホストの要求）と MCP の `get_property` から読める。書くのは断られる（`FixedWriterOnly`）。→ 値の形の変化はゴーストに見える。§8 に行を足す。
- **R4 1 体の降ろしの所要**: 測っていない（切り替えの `take_down` と同じ形）。設計の未決 7。
- **R5 kanade の全段の終了の指示**: 起動の段は `pending_close` に記録（最後の 1 件が勝つ）・話し中は記録して話の後で握手・切り替えの段は握手へ合流（`OnClose` 送り済みの 2 段では値を捨てて合流）・握手・降ろし・停止の段は `warn!` で捨てる。ゴーストが動き続ける段で捨てる所は無い。→ 「受け付けた時点で止まりかけに数え、止まりの知らせで外す」で 3.6 の取り残しは起きない。`CloseReason` を網羅で照合するのは `as_ref_str` だけ。

### 11.2 設計の決め（D1〜D15 の選び）

| 項 | 選んだ形 | 理由 |
|---|---|---|
| D1 | A 値を足す（`UserAll { scope }`・`SystemAll`、`is_all`・`one`） | 相手の持ち物のテストと `send_close_request` が無傷。壊れる照合は `as_ref_str` だけ |
| D2 | B 新しい段 `CloseAllPending { then }`。`begin_close` を `close.rs` へ移す | 204 の後の `OnClose` の材料を段が持つ。`steady.rs`（926 行）を減らす |
| D3・D12 | `areka-session/src/seat_closing.rs` に判定を集める。送った時点で数え、止まりで外す | 3.4 の 1 か所・R5 の表 |
| D4 | A UI スレッドで降ろす | 切り替えの `take_down` の前例。所要は未決 7 |
| D5・D15 | 新しい枠 `Frame::CloseAll` を自分の `register` で登記（`wire_menu` に足さない） | 相手の `trigger_wired_tests.rs` の項目の列が変わらない。表の 1 行は未決 1 |
| D6 | A 既存の鍵に `|` 区切り。印もフォルダ名の並び | 古い値がそのまま 1 体の並び。名前は `|` を含みうる（未決 4） |
| D7 | A 2 つの鍵の書き手は UI スレッドの席の名簿だけ | R2 で別の鍵の書き手は消し合わない |
| D8 | `shutdown_all_seats` が席ごとの結果を返し、印の判定を全体と席ごとに分ける | 4.4・7.4・7.5 |
| D9 | `boot_extra_seat` に由来を渡し、復元は `Startup` で起こす | 既存の断りの記録を使える（未決 8） |
| D10 | `app_scope_seat` を宛先（由来を問わない）に変え、書き手を `app_scope_writer_seat` に分ける | `update/desk.rs` に触らない（未決 2） |
| D11 | 席の消し方として本体の `install/seat_gone.rs`・`update/seat_gone.rs` を登録し、席の識別子で辿る | 机のファイルに触らない（未決 3） |
| D13 | 席の表の無い World では今と同じ `User { scope }` を 1 件 | 相手の `trigger_wired_tests.rs` の形 |
| D14 | 送り済みの段は今どおり合流（`OnCloseAll` を足さない）。止まりかけの席の切り替えの引き継ぎは切り替えずに止める | 2.5（未決 6） |

- 一般化: 「1 体の終了」「最後の 1 体」「すべて終了」「OS の終了」は、どれも「席ごとに `CloseReason` の値を選んで送り、止まりを 1 か所で振り分ける」の変種として 1 つの判定にまとめた。劇も席なので同じ判定に乗る（3.5）。
- 作るか借りるか: 新しい仕組みは作らない。席の表・`unseat`・切り替えの既定への戻し・sylphya の書き込み・OS の終了の見張りを使う。
- 削ったもの: 席ごとの背景の仕事の門（9.6 で不要）・`KanadeMsg` の新しい値（D1-C）・TOML の配列の値（D6-C）・新しい鍵（D6-B）。

### 11.3 設計の段で見つけた要件の小さな傷

- 要件 9 に「5.」が 2 つあった。設計の議論で後の方を 9.6 に直した。

## 12. 設計の議論（2026-12-05・推奨どおり一括承認）

設計の検証は条件つきの GO（`design-validation.md`）。指摘 1（`OnCloseAll` の返事が `matches!` の段の集まりの漏れで捨てられる）と指摘 2（「すべて終了」の後の並びに最後の 1 体しか残らない）は自明な直しで設計に入れた。指摘 3 は議題 3 で決めた。

| 議題 | 決め | 理由 |
|---|---|---|
| 1 `captions.rs` の 1 行 | `FRAME_CAPTIONS` の末尾に 1 行・テストの表の長さ | 本質的な形を約束を理由に避けない。相手（`extra-character-windows`）は同じファイルの別の項目だけを触ると答えた |
| 2 返事を待つ段の形 | `ClosePending { then: Option<CloseReason> }` | 欄の無い照合がコンパイルの誤りになり、直し漏れをコンパイラが見つける（検証の指摘 1 は型の検査の外で起きた） |
| 3 1 体の降ろしの待ち | 窓と席の外しは UI スレッド・実行系と seriko の join は背景（`seat_reaper`）・アプリの終わりで待ち切る | ほかの席の台詞とアニメーションを止めない（1.2・2.9）。重い待ちを UI スレッドの外へ出す方針 |
| 4 本体の机 | 机に触り、捨てる所の記録に席とゴーストを載せる・`app_scope_seat` を `orderless_target_seat` へ | `background-result-tick-wake` は次のウェーブで並んで走らない。名前が中身と合わなくなったら変える |
| 5 起動中の印の形 | フォルダ名の並び（`|` 区切り）・§8 に行 | 起こす鍵はフォルダ。名前は `|` を含みうる |
| 6 1 体の切り替えの途中の「終了」 | 切り替えずに止める・要件 11.1 に違いとして足す | 利用者が最後に示した意図は「終了」・要件 2.5 |

要件を直した所: 9.1 の括弧書き（捨てる机の記録で辿る）・11.1 の違いの項（議題 6）・境界の節（`captions.rs` の別の行・机に触る）。

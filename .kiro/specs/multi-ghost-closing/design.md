# 設計: multi-ghost-closing

## Overview

**目的**: 2 体以上のゴーストが同じプロセスで動くときの「止まり方と記憶」を作る。1 体の「終了」はそのゴーストの席だけを降ろし、最後の 1 体の「終了」・「すべて終了」・OS のシャットダウンは ukadoc どおり `OnCloseAll` → `OnClose` → 全員の終わりの握手を経てアプリを終える。起動中の印と「最後に使ったゴースト」の記憶は動いていたゴーストの並びを持ち、次の起動で並びを戻す。

**利用者**: SSP から乗り換えて複数のゴーストを並べる利用者と、この止まり方の上に `ghost-call`・`play-package`・`resident-ghost-rotation` を作る開発者。

**変わること**: 今は止まりがどれも `quit_app`（アプリの終了）へ流れる。これを「その席を降ろす」と「最後なのでアプリを終える」に分け、分ける判断を UI スレッドの 1 か所（席の止まりの判定）に集める。kanade には `OnCloseAll` の段を足す。記憶の 2 つの鍵（`areka.last.ghost`・`areka.last.running`）は値の形を並びに広げ、書き手を UI スレッドの 1 か所（席の名簿）にする。1 体だけで動かす今の使い方は、「終了」と OS のシャットダウンで `OnClose` の前に `OnCloseAll` が届くことと、切り替えの途中の「終了」で切り替えずに止まることのほかは変わらない。

### Goals

- 1 体の「終了」・`\-`・SHIORI の失敗で、その席だけを降ろし、ほかの席を止めない（1.x）。
- `OnCloseAll` を ukadoc の 3 つの場面で送り、1 回のアプリの終わりで高々 1 回・`OnClose` より先、を保つ（2.x・4.1）。
- 「最後の 1 体」を受け付けた順で 1 か所だけで決め、1 フレーム遅らせる解を使わない（3.x）。
- OS のシャットダウンの 3 秒の上限を N 体でも保ち、打ち切った席を名前つきで記録して印に残す（4.x）。
- 席ごとの切り替えを許し、失敗をその席だけに収める（6.x）。
- 記憶の並びを 1 か所から書き、次の起動で並びを戻し、Reference6／7 を正しく出す（7.x・8.x）。
- 今ある決定論テストを落とさず、新しい振る舞いを決定論テストで固める（11.x・12.x）。

### Non-Goals

- 他のゴーストを呼ぶ入口・`OnOtherGhostClosed` などの周りへの知らせ（`ghost-call`）。
- 劇を起こす入口（`play-package`）。本 spec の数え方は劇も「1 体」に数える形にするだけ。
- 席の集まり・識別子・窓・結線そのものの作り直し（完了 `multi-ghost-runtime`）。
- 設定画面・タスクトレイ（windows-reactor 待ち）。
- `dist/README.txt` の改訂（利用者の入口は `ghost-call` まで無い・完了の段で `ghost-call` の brief へ申し送る）。

## Boundary Commitments

### This Spec Owns

- **席の止まりの判定**（新しい `crates/areka-session/src/seat_closing.rs`）: 終了の指示の受け付け・止まりかけの席の集まり・「最後の 1 体」の判定・「すべて終了」の一斉の送出・席の止まりを受けて「その席を降ろす／アプリを終える」を決めること。`quit_app` をゴーストの止まりから呼ぶのはこの判定だけになる。
- **kanade の `OnCloseAll` の段**: `CloseReason` に足す 2 つの値（`UserAll { scope }`・`SystemAll`）・`ClosePending` の欄 `then`（`OnCloseAll` の返事待ち）・`OnCloseAll` の組み立て（GET と NOTIFY）・強制終了での `OnCloseAll` の通知の重複の防ぎ。
- **席の名簿**（新しい `crates/areka-session/src/seat_roster.rs`）: App の範囲の記憶 `areka.last.ghost`（並び）と `areka.last.running`（起動中の印の並び）の値の形・唯一の書き手・次の起動の復元の計画・`OnBoot` の Reference7 の選び方。
- **席ごとの切り替えの入口の規則**: 2 体以上の断りを外すこと・切り替え先がほかの席で動いているときの断り・特別な名前の候補の絞り・切り替えの失敗の席ごとの収め方。
- **OS のシャットダウンでの席ごとの結果**（どの席を打ち切ったか）と、それを使う印の判定。
- **メニューの「すべて終了」の枠**（`Frame::CloseAll`）と、「終了」の送り物の選び方。
- **席を持たない注文の宛先**の規則（残っている席のうち最も先に起きた席）と、App の範囲の書き手との分離。
- `doc/COMPAT_ARCHITECTURE.md` §8 の行（直す 2 行・足す行）と、網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `OnCloseAll` の行。

### Out of Boundary

- 席の表・識別子・窓・結線・席ごとの知らせの受け口・`get_active_ghost_list`（完了 `multi-ghost-runtime`）。本 spec は `ghost_seats::unseat` などの既存の口を呼ぶだけ。
- 周りのゴーストへの知らせ（`OnOtherGhostClosed` ほか）と、ゴーストを呼ぶ入口（`ghost-call`）。
- areka-input の `lib.rs`（`send_close_request` の口と `KanadeMsg::CloseRequest` の形）・areka-runtime（`resolve_special_name` を含む）・areka-placement・本体の `menu/trigger_wired_tests.rs`・`runtime_tests/spine_third_scope_talk_tests.rs`・areka-input の `seat_route_tests.rs`・窓の数を固定するテスト・`Cargo.lock`・emo-text（同じウェーブ C33 の `extra-character-windows` との約束）。本体の `menu/captions.rs` は、相手の触る項目（`visible_resource_for`・`query_ids`・`UNQUERIED_POPUPMENU_RESOURCES`）に触らない。「すべて終了」の枠の表 `FRAME_CAPTIONS` の末尾の 1 行と `captions_tests.rs` の表の長さだけを足す（相手と同じファイルの別の行・設計の議論の議題 1）。
- 背景の仕事の門 `exit_wait.rs`（アプリの終わりの待ちは今どおり・席ごとの門は作らない）。
- 強制退避（`app_exit::install_input_hooks`）・煙の確かめ（`smoke_exit.rs`）・記憶を書けない終わり（`write_failure.rs`）の道の中身。
- `dist/README.txt`。

### Allowed Dependencies

- 依存の向きは今のまま: `areka`（本体）→ `areka-session` → `areka-ghost`・`areka-input`・`areka-placement`・`areka-runtime`・`areka-sylphya` → `areka-kanade`。逆向きの依存を足さない。
- `areka-session` から本体の持ち物（インストール・更新の机）へは、既存の拡張の口（`GhostSeatForgetters` の消し方・`BodySystems`）で本体側から差し込む。`areka-session` が本体の型を直に読まない。
- kanade の外から `OnCloseAll` を指示する手段は `CloseReason` の値だけ。`KanadeMsg` に値も欄も足さない。
- 記憶の書き込みは sylphya の `save_scope`／`remove_scope_keys`（鍵ごとの SQLite の upsert・錠の下で 1 秒まで待つ）を使う。新しい保存の仕組みを作らない。
- 新しいクレート・外部の依存は足さない（`Cargo.lock` に触らない）。

### Revalidation Triggers

- `CloseReason` の値・`Phase::ClosePending` の欄 `then`・`KanadeStopCause` の意味を変えるとき（`ghost-call`・`play-package` と、`CloseReason` を組み立てる相手の持ち物のテストが確かめ直す）。
- 席の止まりの判定の口（`request_close`・`request_close_all`・`on_seat_stopped`・`on_seat_lost`）の形を変えるとき（`ghost-call` が周りへの知らせをここに足す）。
- `areka.last.ghost`／`areka.last.running` の値の形を変えるとき（ゴーストと MCP が `get_property` で読める鍵＝ゴーストに見える振る舞い）。
- 席を持たない注文の宛先の規則（`orderless_target_seat` の意味）を変えるとき（`install/order_seat.rs`・`update/desk.rs` が呼ぶ・`update/desk.rs` は次のウェーブの `background-result-tick-wake` も触る）。
- メニューの枠の並び（`Frame::ORDER`）を変えるとき（`extra-character-windows` の `menu/captions.rs`・`captions_tests.rs`）。
- 本体の `main.rs` の起動と後始末の手順を変えるとき（`tick-gate-adoption`・`windows-rs-boundary-prep` と同じファイル）。

## Architecture

### Existing Architecture Analysis

- **席の土台は揃っている**: `GhostSeats`（席ごとのセッション）・`GhostSeatIndex`（起きた順）・席ごとの知らせの受け口・`ghost_seats::unseat`（窓を閉じ、席を忘れ、セッションを返す。本番の呼び手は 0）・`ghost_seats_shutdown`（降ろす順と OS の終了の 1 つの期限）・`ghost_seat_extra::boot_extra_seat`（2 体目以降を起こす本番の関数）。
- **止まりの出口が散らばっている**: ゴーストの止まりから `quit_app` を直に呼ぶ所が `ghost_quit.rs`（1）・`ghost_switch_notice.rs`（5）・`ghost_switch_boot.rs` の `fatal`（1）・`app_exit.rs` の未結線の Alt+F4（1）にある。本 spec はこれを全部、席の止まりの判定へ通す。
- **kanade は 1 つの握手しか知らない**: `begin_close`（`schedule/steady.rs`・926 行）が `OnClose` の GET を送り `ClosePending` へ入る。強制終了 `force_quit` は `OnClose` の NOTIFY だけ。`CloseReason` を網羅で照合するのは `as_ref_str` の 1 か所だけ（値を足しても壊れるのはそこだけ）。
- **kanade は終了の指示を、ゴーストが動き続ける段では捨てない**（コードの全段を確かめた）: 起動の段は `pending_close` に記録、話し中は記録して話の後で握手、切り替えの段は握手へ合流、握手・降ろし・停止の段では `warn!` で捨てる（どれもゴーストは止まりに向かう）。よって「受け付けた時点で止まりかけに数える」は、止まりの知らせで外せば必ず外れる。
- **記憶の書き込みは鍵ごと**: sylphya は SQLite の 1 トランザクションで自分の鍵だけを upsert／削除する。別の書き手が別の鍵を同じファイルへ書いても消し合わない。同じ鍵を 2 か所から書くと後の書き込みが勝つ（`areka.last.*` を今は UI スレッドと席の記憶の書き手の両方が書いている）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Menu[メニュー 終了 と すべて終了] --> Judge
    OsClose[窓への Alt F4] --> Judge
    SessionEnd[OS のセッションの終了] --> Judge
    QuitPhase[終わる相 ghost_quit] --> Judge
    SwitchNotice[切り替えの止まり] --> Judge
    SwitchFatal[切り替えの致命] --> Judge
    Judge[席の止まりの判定 seat_closing] --> Wiring[席の MouseWiring]
    Wiring --> Kanade[席の kanade]
    Kanade --> CloseAll[段 ClosePending then あり]
    CloseAll --> Close[段 ClosePending]
    Kanade --> Notices[席の知らせの受け口]
    Notices --> QuitPhase
    Judge --> Unseat[ghost_seats unseat]
    Judge --> QuitApp[quit_app]
    Judge --> Roster[席の名簿 seat_roster]
    Unseat --> Forgetters[席の消し方 GhostSeatForgetters]
    Forgetters --> DeskGone[本体の机の捨て記録]
    Roster --> AppFile[App の範囲の記憶ファイル]
    BootConfig[起動の決め boot_config] --> Roster
    BootConfig --> Restore[並びの復元 boot_extra_seat]
```

**決めたこと**:
- **形**: UI スレッドの 1 か所の判定（席の止まりの判定）と、UI スレッドの 1 か所の書き手（席の名簿）。kanade は値で指示を受け取る受け身のまま。新しいスレッドは、1 体を降ろすときの join を UI スレッドの外で待つ降ろしの手（`seat_reaper`）だけ。
- **境界**: 「いつ `OnCloseAll` にするか」は UI（判定）が決め、「`OnCloseAll` をどう握手するか」は kanade が決める。判定は kanade の段を読まない。kanade は席の数を知らない。
- **保つ前例**: 同じ巡の止まりを席を起きた順に捌く・降ろす順（終わりを起こした席 → 起きた順）・OS の終了で 1 つの期限を順に渡す・`OnBoot` の `Halted` での既定への戻し。
- **新しい部品の理由**: 判定は「最後の 1 体」を 1 か所で決める要件（3.4）のため。名簿は App の範囲の記憶を 1 か所から書く要件（7.7）のため。どちらも既存のファイルに入れると 1 つのファイルが 2 つの責務を持つ。
- **steering との合い**: 1 ファイル 1,000 行・ログ無しの失敗経路を作らない・メッセージボックスを足さない・1 フレーム遅らせない・ukadoc が正典（SSP/2.9.42 が `OnCloseAll` を送らないのには合わせない）。

### Technology Stack

| 層 | 選んだもの | この spec での役割 | 備考 |
|---|---|---|---|
| 状態の置き場 | bevy_ecs の `World`（既存） | 判定の状態（`SeatClosing`）と名簿（`SeatRoster`）を Resource で持つ | UI スレッドだけが触る |
| 運行 | areka-kanade（既存） | `OnCloseAll` の段と組み立て | 新しい依存なし |
| 記憶 | areka-sylphya（既存・SQLite） | App の範囲の 2 つの鍵の読み書き | 鍵ごとの upsert（研究ログ §11 R2） |
| 記録 | tracing（既存） | 席の識別子とゴースト名を持つ 1 行の記録 | `seat`・`ghost` の欄の決まりを守る |

## File Structure Plan

### Directory Structure

```
crates/areka-kanade/src/schedule/
├── close_all.rs           # 新: ClosePending の then ありの捌き・強制終了で送る通知の列
└── events_close_all.rs    # 新: OnCloseAll の GET と NOTIFY の組み立て（events.rs が上限に近いので兄弟に置く）

crates/areka-session/src/
├── seat_closing.rs        # 新: 席の止まりの判定（受け付け・最後の 1 体・一斉送出・止まりの振り分け）
├── seat_closing_tests.rs  # 新: 判定の決定論テスト（1 体・最後・すべて・ほぼ同時・重なり・未結線）
├── seat_closing_stop_tests.rs # 新: 止まりの振り分けのテスト（`\-`・失敗・握手中の止まり・切り替えとの競合）
├── seat_roster.rs         # 新: App の範囲の記憶の並び（形・唯一の書き手・復元の計画・Reference7）
├── seat_reaper.rs         # 新: 降ろした席の実行系と seriko の join を背景のスレッドで待つ・アプリの終わりで待ち切る
├── seat_reaper_tests.rs   # 新: 降ろしが UI を待たせない・アプリの終わりで待ち切る・上限での打ち切り
└── seat_roster_tests.rs   # 新: 並びの書き込み・古い値の読み・復元の計画・Reference7 の選び

crates/areka/src/
├── menu/close_all_frame.rs       # 新: 「すべて終了」の枠の供給関数と登記
├── menu/close_all_frame_tests.rs # 新: 枠の項目・動作のテスト
├── install/seat_gone.rs          # 新: 席が忘れられたときにインストールの机の仕掛かりを捨てる消し方と記録
└── update/seat_gone.rs           # 新: 同じく更新の机の仕掛かり（今走っている更新の宛先を含む）
```

テストのファイルは今の決まり（実装と同じディレクトリの兄弟・`#[path]`）に従う。上に挙げたほかに、変えたファイルの兄弟のテストを書き直す・足す（Testing Strategy）。

### Modified Files

**areka-kanade**
- `crates/areka-kanade/src/msg.rs` — `CloseReason` に `UserAll { scope: u32 }`・`SystemAll` を足す。`as_ref_str` に 2 腕、`is_all()`・`one()` を足す。`User`・`System`・`KanadeMsg::CloseRequest`／`ForceQuit` の形は変えない。
- `crates/areka-kanade/src/schedule/types.rs` — `Phase::ClosePending` を欄つき `ClosePending { then: Option<CloseReason> }` に変える（`Some` なら `OnCloseAll` の返事待ちで、204 で `OnClose(then)` を送る・`None` なら今の `OnClose` の返事待ち）。欄の無い形で照合していた所（`matches!(.., Phase::ClosePending)` ほか・kanade の中のテストを含む）はすべてコンパイルの誤りになるので、直し漏れはコンパイラが見つける。ふつうは `ClosePending { .. }` で今どおりに扱い、`then` で分けたい所だけ分ける。
- `crates/areka-kanade/src/schedule/mod.rs` — 段の振り分け（`dispatch_phase`）は `ClosePending { .. }` のまま `close::step` へ（`close::step` が `then` で `close_all::step` へ分ける）。段の名前の表（`phase_name`）は `then` が `Some` のとき `CloseAllPending` と出す（記録と打ち切りの段の名前で見分ける）。`force_quit` の送る通知を `close_all::force_quit_calls` から取る。段を `matches!` で集めた判定（返事を待つ段 `awaits_reply`・生きている段か `is_live_phase`）は `ClosePending { .. }` に書き換わるので、`OnCloseAll` の返事待ちも返事を待つ段・閉じの側になる（ここが漏れると返事が `unexpected_reply` で捨てられ、期限の無い段で止まったままになる）。
- `crates/areka-kanade/src/schedule/post_settle.rs` — SHIORI へ送れる段（`can_send`）の `Phase::ClosePending` を `ClosePending { .. }` に書き換える（`OnCloseAll` の返事待ちも送れる段）。
- `crates/areka-kanade/src/schedule/close.rs` — `begin_close` を `steady.rs` からここへ移し、`reason.is_all()` で `OnCloseAll` か `OnClose` かを選ぶ。
- `crates/areka-kanade/src/schedule/steady.rs` — `begin_close` の本体を外し、`close::begin_close` を呼ぶ（行は減る）。
- `crates/areka-kanade/src/schedule/events.rs` — 送ってよいイベントの表 `ALLOWED_EVENT_IDS` に `OnCloseAll` を足し、冒頭の Reference の表に 1 行（約 4 行増・950 行前後）。
- `crates/areka-kanade/src/lib.rs` — `events` の窓口から `on_close_all`・`on_close_all_notify` を出す。
- `crates/areka-kanade/src/shiori/probe.rs` — NOTIFY の `OnCloseAll` を `OnClose` の通知と同じく段の名前で読む（打ち切りの記録の段の名前）。

**areka-session**
- `crates/areka-session/src/ghost_quit.rs` — 予約の無い止まりを `seat_closing::on_seat_stopped` へ渡す。2 件目以降を捨てる規則を外す（全員の握手を待つ）。
- `crates/areka-session/src/ghost_switch_notice.rs` — `quit_app` の 5 か所を判定へ通す。止まりかけの席に届いた切り替えの引き継ぎは切り替えずに止まりとして扱う。定常到達の記憶の `LastRunning` の投函を名簿へ移す。
- `crates/areka-session/src/ghost_switch_boot.rs` — `fatal` を `seat_closing::on_seat_lost` へ通す。`write_switch_drop` の呼び出しを名簿の書き換えへ。SHIORI の失敗からの既定への戻しの入口 `fall_back_seat` を足す。
- `crates/areka-session/src/ghost_switch_entry.rs` — 2 体以上の断りを外す。切り替え先がほかの席で動いているときの断り。特別な名前の前に目録からほかの席のゴーストを外す。
- `crates/areka-session/src/ghost_switch.rs` — `SwitchVerdict::MultipleSeats` を `RunningInOtherSeat` に置き換える。
- `crates/areka-session/src/ghost_session_runtime.rs` — `write_switch_drop` の呼び出しを名簿の書き換えへ。
- `crates/areka-session/src/app_exit.rs` — `on_ghost_os_close` を判定へ通す（結線済みは `request_close`・未結線は `on_unwired_close`）。
- `crates/areka-session/src/session_end.rs` — 判定に「アプリの終わりの最中」を立ててから捌く。全席を `CloseReason::SystemAll` で降ろす。席ごとの結果で印を決める。倒れた旗と名前の読み手を `lead_seat` に。
- `crates/areka-session/src/ghost_seats_shutdown.rs` — `SeatsDown` に席ごとの結果を足す。`startup_seat` を `lead_seat`（終わりを起こした席 → 残りの最も先に起きた席）に置き換える。
- `crates/areka-session/src/session_mark.rs` — 判定をアプリ全体の理由と席ごとの理由に分け、名簿へ渡す。
- `crates/areka-session/src/boot_resolve.rs` — `write_session_mark`・`write_switch_drop`・`clear_session_mark`・`read_session_mark`・`read_last_ghost` を名簿の形（並び）に合わせる。`LastUsed::record_in` から App の範囲の書き込みを外す。
- `crates/areka-session/src/boot_seam.rs` — `record_last_used` の App の範囲の書き込みを外す（ゴーストの範囲だけ）。
- `crates/areka-session/src/boot_config.rs` — 印と記憶を並びで読み、復元の計画（先頭・残り）と Reference7 の名前を返す。`BootResolved` に復元するフォルダの列を足す。
- `crates/areka-session/src/ghost_seat_extra.rs` — `boot_extra_seat` に席の由来を引数で渡す（検査用の入口は `TestEntry`・復元は `Startup`）。App の範囲を書く由来なら、起こす前に名簿へ加える。
- `crates/areka-session/src/ghost_seats.rs` — `app_scope_seat` を `orderless_target_seat`（席を持たない注文の宛先＝残っている席のうち最も先に起きた席・由来を問わない）に名前ごと変え、App の範囲の書き手を選ぶ `app_scope_writer_seat` を足す。
- `crates/areka-session/src/ghost_session_handle.rs` — 降ろす手順を、UI スレッドで済ませる段（loop ticker の Close・送り手と束を落とす）と、背景へ渡す段（実行系の `shutdown`・seriko の join）に分ける（`GhostSession::detach_for_reap`）。今の `shutdown`・`shutdown_within` はこの 2 つを順に呼ぶ形で残す。
- `crates/areka-session/src/lib.rs` — 新しい 3 つのモジュールの宣言。Resource（`SeatClosing`・`SeatRoster`・`SeatReaper`）はそれぞれのモジュールの中で初めて使うときに据える（`ghost_seats` の `GhostSeats` と同じ形）。`ghost_session.rs`・`hooks.rs`・`runtime_boot.rs`・`shell_balloon_switch.rs` には触らない（`extra-character-windows` が触る）。

**areka（本体）**
- `crates/areka/src/menu/mod.rs` — `Frame::CloseAll` と `Frame::ORDER` を 13 に。`request_close` を `seat_closing::request_close` へ通す。
- `crates/areka/src/menu/plan.rs` — `group_of` に `Frame::CloseAll => 3`（「終了」と同じ群）。
- `crates/areka/src/menu/captions.rs` — 相手と同じファイルの別の行（議題 1）: `FRAME_CAPTIONS` の末尾に `(None, Frame::CloseAll, "すべて終了")` の 1 行。兄弟の `captions_tests.rs` の表の長さ。
- `crates/areka/src/install/overwrite.rs` — `SwitchVerdict` の照合の腕の名前を変える。
- `crates/areka/src/roots/edit.rs` — 書き手の席を `app_scope_writer_seat` で選ぶ。
- `crates/areka/src/main.rs` — 最初のゴーストの印を名簿で書く。`seat_extra_boot` の隣で並びの残りを起こす。後始末の `startup_seat` を `lead_seat` に。強制の後始末の `CloseReason::User { scope: 0 }` は変えない。
- `crates/areka/src/seat_extra_boot.rs` — 検査用の入口の由来を渡す。復元の残りを起こす `boot_restored` を足す。
- `crates/areka/src/install/mod.rs`・`crates/areka/src/update/mod.rs` — `seat_gone` のモジュールの宣言と、消し方の登録（`GhostSeatForgetters`）。
- `crates/areka/src/install/desk.rs`・`crates/areka/src/update/desk.rs` — 席あての仕掛かりの欄を兄弟の `seat_gone` から読めるように開く（更新の机が今走らせている注文の宛先の席を含む）。結果を後で捨てる所（`install_event_seat_gone`・`drop_tail(no_ghost)`）の記録に席の識別子とゴーストの名前を足す。`update/desk.rs` の `app_scope_seat` の import と呼び出しを `orderless_target_seat` へ。
- `crates/areka/src/install/order_seat.rs` — `app_scope_seat` を `orderless_target_seat` へ。

**文書**
- `doc/COMPAT_ARCHITECTURE.md` — §8 の OS のシャットダウンの行と終了コードの行を直し、決めた行を足す（12.4）。`areka.last.ghost`・`areka.last.running` の値の形（フォルダ名を起きた順に `|` で並べる・古い 1 つの値の読み）の行も足す。
- `doc/ukadoc-coverage/ledger/shiori.toml` — `OnCloseAll` の行を実装済みに。

## System Flows

### 「終了」と「すべて終了」の受け付け

```mermaid
sequenceDiagram
    participant UI as メニュー または Alt F4
    participant J as 席の止まりの判定
    participant W as 席の MouseWiring
    participant K as 席の kanade
    UI->>J: request_close seat scope
    alt 同じ席が止まりかけ または すべて終了の最中
        J-->>UI: 記録して捨てる
    else 止まりかけでない席がほかに在る
        J->>W: CloseReason User scope
        W->>K: CloseRequest
        J->>J: その席を止まりかけに数える
    else この席が最後の止まりかけでない席
        J->>W: CloseReason UserAll scope
        W->>K: CloseRequest
        J->>J: その席を止まりかけに数える
    end
    UI->>J: request_close_all seat scope
    J->>J: すべて終了の最中を立てる
    loop 止まりかけでない席を起きた順に
        J->>W: CloseReason UserAll scope
        J->>J: 止まりかけに数える
    end
```

- 判定は送った時点で止まりかけに数える（3.1）。指示を受け付けた順で決まるので、ほぼ同時の 2 件は先が `OnClose`・後が `OnCloseAll` になる（3.2）。
- 「すべて終了」の `scope` はメニューを出した窓のスコープ番号で、全員へ同じ値を渡す（2.2）。
- 止まりの判定（`SeatClosing`）を据えていない World では判定できないので、今と同じ `User { scope }` を 1 件送る（相手の `menu/trigger_wired_tests.rs` の形・研究ログ D13）。`SeatClosing` は本番の系の登録（`ghost_seats::install`）が据える。席の表（`GhostSeatIndex`）が無い World も同じ。

### kanade の閉じの段

```mermaid
stateDiagram-v2
    Steady --> ClosePending: CloseRequest User または System で OnClose GET
    state "ClosePending then あり" as CloseAllWait
    Steady --> CloseAllWait: CloseRequest UserAll で OnCloseAll GET
    CloseAllWait --> CloseTalkWait: 台本が返った
    CloseAllWait --> ClosePending: 204 で OnClose GET を同じ Reference で送る then なし
    ClosePending --> CloseTalkWait: 台本が返った
    ClosePending --> Unloading: 204
    CloseTalkWait --> Unloading: 再生の完了か中断か期限
    Unloading --> Stopped
```

- `ClosePending { then: Some(..) }` の 204 で送る `OnClose` は `then`（`UserAll { scope }` なら `User { scope }`）で組むので、Reference0〜2 は `OnCloseAll` と同じ（2.4）。台本が返ったら `OnClose` を送らない（2.3）。
- 握手の入口は今の 3 か所（定常で直ちに・話の後・起動の後の最初の tick）のまま。`pending_close` は `CloseReason` を運ぶだけなので、起動の途中や話し中に届いた `UserAll` も後で `OnCloseAll` になる。
- 切り替えの `OnGhostChanging` が 204 で `OnClose` を送り済みの段（`ChangeClosePending`・`ChangeCloseTalkWait`）へ届いた指示は、今どおり握手へ合流して値を捨てる。よって `OnClose` の後に `OnCloseAll` は送られない（2.5）。

### 止まりの振り分け

```mermaid
flowchart TD
    Stop[席の kanade が止まった] --> Ending{アプリの終わりが始まっている}
    Ending -->|はい| Leave[席を残し全体の後始末に任せる]
    Ending -->|いいえ| Release[止まりかけから外す]
    Release --> Others{ほかに席が在る}
    Others -->|いいえ| Quit[quit_app 出所は kanade の止まり]
    Others -->|はい| Fault{SHIORI の失敗}
    Fault -->|いいえ| Down[その席だけを降ろす]
    Fault -->|はい| Default{既定のゴーストがほかの席に居ない}
    Default -->|居ない| Fallback[その席を既定へ戻す halt]
    Default -->|居る| Down
    Fallback -->|起きなかった| Lost[on_seat_lost]
    Lost --> Others2{ほかに席が在る}
    Others2 -->|はい| Down
    Others2 -->|いいえ| QuitFatal[quit_app 出所は戻せなかった]
    Down --> Roster[名簿を書き換える]
```

- 「ほかに席が在る」は席の表（`GhostSeatIndex`）の席を数える（切り替えの途中でセッションが一時的に外れた席も数える）。止まりかけの席も数えるので、握手の途中の席が残っている間はアプリを終えない（2.6・3.3）。
- 最後の席が `\-` や失敗で止まったときは `OnCloseAll` を送らずに `quit_app`（2.8）。1 体のときの失敗は今と同じく告知と終了コード 1（1.5 の末尾・11.1）。

### OS のセッションの終了

```mermaid
sequenceDiagram
    participant OS as WM_ENDSESSION
    participant SE as session_end
    participant J as 判定
    participant S as 各席のセッション
    OS->>SE: on_os_session_end
    SE->>J: アプリの終わりの最中を立てる
    SE->>SE: 予約を下ろし 届いた知らせを捌き quit_app
    loop 降ろす順に 1 つの期限を渡す
        SE->>S: shutdown_within SystemAll
        S->>S: NOTIFY OnCloseAll system と NOTIFY OnClose system
    end
    SE->>SE: 席ごとの結果で印を決める
```

- 強制終了の段（`force_quit`）は、`reason` が `SystemAll` で、その kanade がまだ `OnClose` も `OnCloseAll` も送っていないときだけ `OnCloseAll` の NOTIFY を `OnClose` の NOTIFY の前に積む（4.1・2.5）。
- 3 秒の上限は今の見張り（`ShioriProbe`）のまま、通知が 2 つになっても合計で数える（4.2）。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 1 体の「終了」で `OnClose` | 判定・メニュー・app_exit | `request_close` | 受け付け |
| 1.2 | その席だけを降ろす | 判定・`ghost_seats::unseat` | `on_seat_stopped` | 振り分け |
| 1.3 | アプリを終えず宛先から外す | 判定・席の表（既存） | `on_seat_stopped` | 振り分け |
| 1.4 | `\-` でその 1 体だけ | 判定 | `on_seat_stopped` | 振り分け |
| 1.5 | 失敗でその席だけ・既定へ戻す | 判定・`fall_back_seat`・`on_seat_lost` | `on_seat_stopped` | 振り分け |
| 1.6 | 重なった「終了」を捨てる | 判定 | `request_close` | 受け付け |
| 1.7 | 降ろした 1 行の記録 | 判定 | `seat_unseated` の記録 | 振り分け |
| 2.1 | 最後の 1 体へ `OnCloseAll` | 判定・kanade の段 | `CloseReason::UserAll` | 受け付け・閉じの段 |
| 2.2 | 「すべて終了」で全員へ同じ Reference1・2 | 判定・`close_all_frame` | `request_close_all` | 受け付け |
| 2.3 | 台本が返れば別れの台詞・`OnClose` を送らない | `close_all.rs` | `ClosePending { then }` | 閉じの段 |
| 2.4 | 204 なら `OnClose` | `close_all.rs` | `then` | 閉じの段 |
| 2.5 | 高々 1 回・`OnClose` より先・送り済みへ送らない | 判定・`yield_to_close`（既存）・`force_quit_calls` | `request_close_all` | 閉じの段・OS の終了 |
| 2.6 | 全員の握手の後にアプリを終える | 判定 | `on_seat_stopped` | 振り分け |
| 2.7 | 「すべて終了」の最中の重なりを捨てる | 判定 | `request_close`・`request_close_all` | 受け付け |
| 2.8 | 最後が `\-`・失敗なら `OnCloseAll` なし | 判定 | `on_seat_stopped` | 振り分け |
| 2.9 | 別れの台詞を互いに待たせない | 判定（一斉に送る）・各席の kanade | `request_close_all` | 受け付け |
| 3.1 | 受け付けた時点で数える | 判定 | `SeatClosing` | 受け付け |
| 3.2 | ほぼ同時の 2 件の順 | 判定 | `request_close` | 受け付け |
| 3.3 | 残りが `\-`・失敗で 0 になったとき | 判定 | `on_seat_stopped` | 振り分け |
| 3.4 | 判定は 1 か所・1 フレーム遅らせない | 判定 | `seat_closing.rs` | 全体 |
| 3.5 | ゴーストと劇を区別しない | 判定（席で数える） | `SeatClosing` | 全体 |
| 3.6 | 握手に入らない指示の止まりかけを外す | 判定・`ghost_switch_notice` | `release` | 振り分け |
| 4.1 | `OnCloseAll`→`OnClose` を NOTIFY で | `session_end`・`close_all.rs` | `SystemAll`・`force_quit_calls` | OS の終了 |
| 4.2 | 3 秒の上限 | `session_end`（既存の見張り） | `shutdown_within` | OS の終了 |
| 4.3 | 降ろす順 | `ghost_seats_shutdown`（既存） | `take_seats_for_exit` | OS の終了 |
| 4.4 | 打ち切った席を記録し印に残す | `ghost_seats_shutdown`・名簿 | `SeatDownOutcome` | OS の終了 |
| 4.5 | メッセージボックスを出さない | `session_end`（既存） | — | OS の終了 |
| 5.1 | 強制退避は今の道で全員 | `app_exit`（既存）・`main.rs` | `quit_app(Escape)` | — |
| 5.2 | 煙の確かめ | `smoke_exit`（既存） | — | — |
| 5.3 | 記憶を書けない終わり | `write_failure`（既存） | — | — |
| 5.4 | 未結線の Alt+F4 | 判定・`app_exit` | `on_unwired_close` | 振り分け |
| 6.1 | 2 体以上で断らない | `ghost_switch_entry` | `request_ghost_switch` | — |
| 6.2 | 今のイベントと席の識別子を保つ | 切り替え（既存） | — | — |
| 6.3 | 切り替え先がほかの席で動いていれば断る | `ghost_switch_entry` | `SwitchVerdict::RunningInOtherSeat` | — |
| 6.4 | 失敗はその席だけ | 判定・`ghost_switch_notice`・`ghost_switch_boot` | `on_seat_lost` | 振り分け |
| 6.5 | 特別な名前の候補からほかの席を外す | `ghost_switch_entry` | 目録の絞り | — |
| 6.6 | 1 体のときは今どおり | 切り替え（既存） | — | — |
| 7.1 | 「最後に使ったゴースト」を並びで | 名簿 | `areka.last.ghost` | — |
| 7.2 | 印を並びで・起こす前に加える | 名簿・`main.rs`・`boot_extra_seat`・切り替え | `SeatRoster::add` | — |
| 7.3 | 1 体のきれいな終了で外す | 判定・名簿 | `SeatRoster::remove_clean` | 振り分け |
| 7.4 | きれいな終わりの並びと印 | 名簿・`session_mark`・判定 | `SeatRoster::finish`・`end_in_all` | 振り分け |
| 7.5 | きれいでない席を印に残す・halt で伝え終えた席は外す | 名簿・判定 | `SeatRoster::fall` | 振り分け |
| 7.6 | 切り替えでその位置だけ書き換える | 名簿・切り替え | `SeatRoster::replace` | — |
| 7.7 | App の範囲を 1 か所から書く | 名簿 | `SeatRoster::write` | — |
| 7.8 | 引数の起動・読み取りだけの起動は触れない | 名簿 | `SeatRoster::enabled` | — |
| 7.9 | 検査用の入口の席を入れない | 名簿・`boot_extra_seat` | 由来 `TestEntry` | — |
| 7.10 | 書けないときの決まり | 名簿・`write_failure`（既存） | `write_failure::fatal` | — |
| 8.1 | 並びを順に全部起こす | `boot_config`・`main.rs`・`seat_extra_boot` | `RestorePlan` | — |
| 8.2 | 見つからない・起きないは飛ばす | `boot_config`・`boot_extra_seat` | `restore_skipped` の記録 | — |
| 8.3 | 重なりは 1 度だけ | 名簿の読み | `restore_duplicate` の記録 | — |
| 8.4 | 引数で決まる起動は復元しない | `boot_config` | — | — |
| 8.5 | 印が在れば復元せず halt と Reference7 | `boot_config`・名簿 | `halted_name` | — |
| 8.6 | 1 体を先にきれいに止めたら Reference7 に載せない | 名簿 | `remove_clean` | — |
| 8.7 | 1 体だった前回からの起動は今どおり | `boot_config`・名簿（古い値の読み） | `decode` | — |
| 9.1 | 降ろす席あての仕事を捨てて記録 | 判定・`install/seat_gone`・`update/seat_gone`・机の捨てる所 | `GhostSeatForgetters` | 振り分け |
| 9.2 | 席を持たない注文を最も先に起きた席へ | `ghost_seats::orderless_target_seat` | — | — |
| 9.3 | 宛先が無ければ捨てて記録 | `install/seat_gone`・`update/seat_gone` | — | — |
| 9.4 | roots の書き手と後始末の読み手を失わない | `app_scope_writer_seat`・`lead_seat` | — | — |
| 9.5 | 宛先と書き手を分ける | `ghost_seats` | `orderless_target_seat`・`app_scope_writer_seat` | — |
| 9.6 | 1 体の降ろしで背景の門を閉じない | 判定（`exit_wait` を呼ばない） | — | 振り分け |
| 10.1 | 「終了」と「すべて終了」を常に出す | `close_all_frame`・メニュー | `Frame::CloseAll` | — |
| 10.2 | 1 体ならどちらも `OnCloseAll` | 判定 | `request_close`・`request_close_all` | 受け付け |
| 10.3 | 項目名 | メニュー | `closebutton.caption`・決まった名前 | — |
| 10.4 | 常に選べる | `close_all_frame` | `enabled: true` | — |
| 11.1 | 1 体の互換 | 全部品 | — | — |
| 11.2 | 1 体で 204 なら今と同じ時点で終える | `close_all.rs`・判定 | — | 閉じの段 |
| 11.3 | 今ある決定論テストを落とさない | テストの書き直し | — | — |
| 12.1 | 決定論テスト | テストの全体 | — | — |
| 12.2 | 黙って捨てない | 判定・名簿・`seat_gone` | 記録の一覧 | — |
| 12.3 | 1,000 行 | File Structure Plan | — | — |
| 12.4 | §8 の行と網羅台帳 | 文書 | — | — |
| 12.5 | メッセージボックスを足さない | 判定・既定への戻し | — | — |

## Components and Interfaces

| 部品 | 層 | 役割 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| `CloseReason` の値 | kanade の型 | `OnCloseAll` の指示を値で運ぶ | 2.1, 2.2, 4.1 | — | State |
| `close_all.rs`・`events_close_all.rs` | kanade の段 | `OnCloseAll` の握手と通知 | 2.3, 2.4, 2.5, 4.1, 11.2 | `close.rs`（P0）・`events.rs`（P0） | State, Event |
| 席の止まりの判定 `seat_closing.rs` | areka-session | 受け付け・最後の 1 体・止まりの振り分け | 1.x, 2.x, 3.x, 5.4, 6.4, 9.1, 9.6 | `GhostSeats`（P0）・`MouseWiring`（P0）・名簿（P0） | Service, State |
| 席の名簿 `seat_roster.rs` | areka-session | App の範囲の記憶の並び | 4.4, 7.x, 8.x | sylphya（P0） | Service, State |
| 席ごとの切り替えの入口 | areka-session | 断りの規則と失敗の収め方 | 6.x | 判定（P1）・名簿（P1） | Service |
| 席ごとの降ろしの結果 | areka-session | OS の終了の席ごとの結果と印 | 4.x, 7.4, 7.5, 9.4 | 名簿（P0） | State |
| 並びの復元 | areka-session・本体 | 前回の並びを起こす | 8.x | 名簿（P0）・`boot_extra_seat`（P0） | Service |
| 「すべて終了」の枠 | 本体のメニュー | 項目と動作 | 10.x, 2.2 | 判定（P0） | — |
| 机の捨て記録 `seat_gone` | 本体 | 降りた席あての仕事を記録して捨てる | 9.1, 9.3, 12.2 | `GhostSeatForgetters`（P0） | Event |

### kanade

#### `CloseReason` の値

| 欄 | 中身 |
|---|---|
| Intent | 「このゴーストだけ」と「すべて」の区別を、今の形を変えずに値で足す |
| Requirements | 2.1, 2.2, 4.1 |

**Responsibilities & Constraints**
- `User { scope }`・`System` の形と `KanadeMsg::CloseRequest { reason }`・`ForceQuit { reason }` の形を変えない（相手の持ち物のテスト 3 本と areka-input の `send_close_request` を無傷に保つ）。
- 「すべて」の値は、kanade の中で `OnCloseAll` を出すかどうかだけに効く。`OnCloseAll` の後の `OnClose` は「1 体」の値で組む。

**Contracts**: State [x]

```rust
pub enum CloseReason {
    User { scope: u32 },
    System,
    /// 最後の 1 体の「終了」・「すべて終了」。`OnCloseAll`（Ref0＝user）を先に送る。
    UserAll { scope: u32 },
    /// OS のセッションの終了。`OnCloseAll`（Ref0＝system）の通知を先に送る。
    SystemAll,
}

impl CloseReason {
    pub fn as_ref_str(self) -> &'static str;  // UserAll → "user"・SystemAll → "system"
    pub fn is_all(self) -> bool;               // UserAll・SystemAll で真
    pub fn one(self) -> CloseReason;           // UserAll{scope} → User{scope}・SystemAll → System・ほかはそのまま
}
```
- 不変条件: `r.one().is_all() == false`。`r.one().as_ref_str() == r.as_ref_str()`。

#### `close_all.rs`・`events_close_all.rs`

| 欄 | 中身 |
|---|---|
| Intent | `OnCloseAll` の GET の握手と、強制終了での通知の列を持つ |
| Requirements | 2.3, 2.4, 2.5, 4.1, 11.2 |

**Responsibilities & Constraints**
- `close::begin_close(state, reason)`（`steady.rs` から移す）: `reason.is_all()` なら `OnCloseAll` の GET を送り `Phase::ClosePending { then: Some(reason.one()) }`、そうでなければ今どおり `OnClose` の GET と `ClosePending { then: None }`。どちらも選択の帳面を消す今の手順を共有する。
- `close_all::step` は `ClosePending { then: Some(..) }` の捌き（`close::step` が `then` で振り分ける）:
  - 台本（Value）→ 今の `ClosePending` の台本と同じく `CloseTalkWait`（期限つき）へ。`OnClose` は送らない。
  - 204 → `events::on_close(then, …)` の GET を送って `ClosePending { then: None }` へ。以後は今の握手と同じ。
  - Tick → `last_now` を進めるだけ。
  - そのほかの入力（重なった終了の指示を含む）→ 今の `ClosePending` と同じく `warn!(close_all_pending_input_ignored)` で捨てる（ゴーストは止まりに向かっている）。
- `close_all::force_quit_calls(state, reason) -> Vec<ShioriCall>`: `reason.is_all()` で、今の段が `OnClose` も `OnCloseAll` も送っていない（`ClosePending { .. }`・`CloseTalkWait`・`ChangeClosePending`・`ChangeCloseTalkWait` のどれでもない）ときだけ、`on_close_all_notify` を `on_close_notify(reason.one())` の前に置く。`force_quit` はこの列の後に今どおり `ShioriUnload` を積む。
- `events_close_all::on_close_all(reason, snapshot) -> ShioriCall`（GET）と `on_close_all_notify(reason, snapshot) -> ShioriCall`（NOTIFY）。Reference は `on_close(reason.one())`・`on_close_notify(reason.one())` と同じ（GET は Ref0・Ref1・Ref2＝スコープ番号、NOTIFY は Ref0 だけ＝今の `OnClose` の通知と同じ）。イベント名は `"OnCloseAll"`。`ALLOWED_EVENT_IDS` に載せないと actor が送出を断るので、`events.rs` の表に足す。

**Contracts**: State [x] / Event [x]
- 送るイベント: `OnCloseAll`（GET・握手）／`OnCloseAll`（NOTIFY・OS の終了）。ukadoc: https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnCloseAll
- 順の保証: 1 つの kanade の中で `OnCloseAll` は高々 1 回、`OnClose` より先。`OnClose` を送り済みの段からは `OnCloseAll` を送らない。

**Implementation Notes**
- 行数: `events.rs` は 946 行なので、組み立ては兄弟の新しいファイルに置き、`events.rs` は表の 1 行と説明の 1 行だけ足す。`steady.rs`（926 行）は `begin_close` を外して減る。
- `close.rs` の「`OnCloseAll` は発行しない」の説明とテストの文言は、「`OnClose` の 204 は追加のイベントを出さない」の意味へ書き直す（`OnClose` の 204 の振る舞いは変わらない）。
- 起動の途中に記録した `pending_close` が残ったまま 2 件目が届く既存の小さな取り残し（研究ログ §11 R5）は、判定が同じ席へ 2 件目を送らないので本 spec では起きない。

### areka-session

#### 席の止まりの判定 `seat_closing.rs`

| 欄 | 中身 |
|---|---|
| Intent | 終了の指示の受け付けと、席の止まりの振り分けを 1 か所で決める |
| Requirements | 1.1–1.7, 2.1, 2.2, 2.5–2.9, 3.1–3.6, 5.4, 6.4, 9.1, 9.6, 10.2, 12.2, 12.5 |

**Responsibilities & Constraints**
- 止まりかけの席の集まりと「すべて終了の最中」「アプリの終わりの最中」を UI スレッドの Resource 1 つで持つ。判定はこの Resource と席の表だけを読む。kanade の段は読まない。
- 数える単位は席（ゴーストか劇かを問わない・3.5）。止まりかけでない席＝席の表に在り、止まりかけの集まりに無い席。
- 送った時点で止まりかけに数え、その席の kanade の止まりの知らせを受けたら必ず外す（3.1・3.6）。kanade は終了の指示を、ゴーストが動き続ける段では捨てない（研究ログ §11 R5 の表）。送れなかった（`MouseWiring` が無い）ときは数えない。
- 1 体の降ろしは、UI スレッドで `ghost_seats::unseat`（窓を閉じ席を外す）→ `session.detach_for_reap()`（loop ticker の Close と送り手を落とす）までを済ませ、残りの実行系の `shutdown` と seriko の join は `seat_reaper::reap` で背景のスレッドへ渡す（ほかの席の台詞とアニメーションを止めない・1.2・2.9）。kanade は握手で止まっているので、背景で待つのは SHIORI の後始末・記憶の書き込みの終わり・seriko の join。背景の仕事の門（`exit_wait`）は閉じない（9.6）。
- メッセージボックスを出さない。告知は今の `quit_app` の後の `main` の道（最後の 1 体の失敗）だけ（12.5）。

**Dependencies**
- Inbound: メニュー・`app_exit`・`ghost_quit`・`ghost_switch_notice`・`ghost_switch_boot`・`session_end` — 指示と止まり（P0）
- Outbound: 席の `MouseWiring::send_close_request`（P0）・`ghost_seats::unseat`（P0）・`quit_app`（P0）・席の名簿（P0）・`ghost_switch_boot::fall_back_seat`（P1）

**Contracts**: Service [x] / State [x]

```rust
#[derive(Resource, Default)]
pub struct SeatClosing {
    closing: Vec<(GhostSeatId, CloseScope)>, // 受け付けた順・送った指示が 1 体（User）か全体（UserAll）か
    all: Option<AllClose>,           // すべて終了の最中（受け付けた席とスコープ）
    app_ending: bool,                // begin_app_ending を呼んだ（OS の終了）。quit_app が済んで FirstExit が在るときも同じに扱う
}

pub enum CloseScope { One, All }

pub enum StopHow { Handshake, ScriptEnd, Fault, Forced, Unwired, Lost }

/// メニューの「終了」・窓への Alt+F4。
pub fn request_close(world: &mut World, seat: GhostSeatId, scope: u32);
/// メニューの「すべて終了」。
pub fn request_close_all(world: &mut World, seat: GhostSeatId, scope: u32);
/// 予約の無い止まり・切り替えの予約の下で切り替えを続けない止まり。
pub fn on_seat_stopped(world: &mut World, seat: GhostSeatId, stopped: KanadeStopped);
/// 既定へ戻せなかった（切り替えの致命・既定の失敗）。
pub fn on_seat_lost(world: &mut World, seat: GhostSeatId, reason: String);
/// kanade と結線していない席の窓への Alt+F4。
pub fn on_unwired_close(world: &mut World, seat: GhostSeatId, scope: u32);
/// 席が止まりかけか（切り替えの止まりが引き継ぎを続けるかを決める）。
pub fn is_closing(world: &World, seat: GhostSeatId) -> bool;
/// アプリの終わりの最中を立てる（session_end が知らせを捌く前に呼ぶ）。
pub fn begin_app_ending(world: &mut World);
```

- `request_close`:
  - 前提: `seat` は指示を受けた窓の席。
  - 止まりの判定（`SeatClosing`）を据えていないか席の表が無い → 今と同じ `User { scope }` を 1 件送る（`debug!(close_judge_unavailable)`）。
  - `seat` が止まりかけ、または `all` が立っている、または `app_ending` → 送らず `info!(close_request_duplicate)`（1.6・2.7）。
  - ほかに止まりかけでない席が在る → `User { scope }`。無い → `UserAll { scope }`（2.1・3.2・10.2）。
  - 送った後に `seat` を止まりかけに数え、`info!(close_request_accepted, seat, ghost, scope, all)`。
- `request_close_all`:
  - `all` か `app_ending` が立っている → `info!(close_all_duplicate)` で捨てる（2.7）。
  - `all` を立て、止まりかけでない席を起きた順に回して `UserAll { scope }` を送り、止まりかけに数える。止まりかけの席へは送らない（2.5・2.6）。`MouseWiring` の無い席は握手できないので、`on_unwired_close` と同じく直ちに降ろす（窓への Alt+F4 の 5.4 と同じ扱い）。
  - 全員へ同じ呼び出しの中で送るので、別れの台詞は互いを待たない（2.9）。
- `on_seat_stopped`:
  - `app_ending` → 席を降ろさず既定へも戻さない（席は全体の後始末 `take_seats_for_exit` が降ろす・4.x の期限の外で join しない）。ほかに席が無ければ今どおり `QuitSeat` を残して `quit_app(KanadeStopped(cause))`（先に届いていた失敗が最初の終了の出所として勝つ・§8 の OS の終了の行）。ほかに席が在れば、`Fault` の席を名簿の `fall` で印に残すだけにして `debug!(seat_stop_left_for_exit)` を残す。
  - 止まりかけから外す。止まり方を決める: `Fault` → `Fault`、`Forced` → `Forced`、止まりかけだった → `Handshake`、ほか → `ScriptEnd`（`\-`）。
  - 席の表にほかの席が無い → `QuitSeat` を残して `quit_app(KanadeStopped(cause))`（今の道・2.8・11.1）。
  - `Fault` で、その席が止まりかけでなく、既定のゴーストがほかの席に居ない → 名簿にその席の失敗を記録してから `ghost_switch_boot::fall_back_seat(world, seat, fallen_name)`（1.5）。止まりかけの席（利用者が閉じようとしていた席）の失敗は既定へ戻さず降ろし、名簿の `fall` で印に残す。
  - それ以外 → その席だけを降ろす（`seat_unseated` の記録）。名簿は、`UserAll` を送った席の握手での止まりなら `end_in_all`（印から外し、「最後に使ったゴースト」の並びに残す＝その終わりで止めたゴースト・7.4・8.1）、`User` の握手と `\-` なら `remove_clean`（7.3）、きれいでない止まりなら `fall`（7.5）。
- `on_seat_lost`: ほかの席が在れば席を降ろし名簿に失敗を記録（`seat_unseated how=lost`）。無ければ今と同じ `quit_app(GhostFallbackFailed)`（告知・終了コード 1）。
- `on_unwired_close`: ほかの席が在ればその席だけを降ろす（`session.shutdown(User { scope })`）。無ければ今と同じ `quit_app(OsClose)`（5.4）。

**記録**（どれも `seat`・`ghost` の欄を持つ・12.2）

| 事象 | event | 水準 |
|---|---|---|
| 受け付けて送った | `close_request_accepted`（`all`・`scope`） | info |
| 重なって捨てた | `close_request_duplicate`・`close_all_duplicate` | info |
| 席を降ろした | `seat_unseated`（`how`・`folder`・`clean`） | info（きれいでない止まり `Fault`・`Forced`・`Lost` は warn） |
| 降ろしに失敗した | `seat_unseat_failed`（`error`） | error |
| 背景で降ろし終えた | `seat_down_ms`（`ms`） | info |
| 背景の降ろしが失敗した | `seat_down_failed`（`error`） | error |
| アプリの終わりで降ろし中の席を打ち切った | `seat_down_cut` | warn |
| 切り替えが止まりかけに勝たなかった | `switch_dropped_for_close` | info |
| アプリの終わりの最中の止まり | `seat_stop_left_for_exit` | debug |

#### 席の名簿 `seat_roster.rs`

| 欄 | 中身 |
|---|---|
| Intent | App の範囲の記憶の並び（2 つの鍵）の形と、唯一の書き手 |
| Requirements | 4.4, 7.1–7.10, 8.1–8.7 |

**Responsibilities & Constraints**
- `areka.last.ghost` と `areka.last.running` を書くのはこの部品だけ（UI スレッドから実 fs へ直に・研究ログ D7-A）。席の記憶の書き手（sylphya の guardian）はこの 2 つの鍵を書かなくなる。sylphya の書き込みは鍵ごとなので、置き場の並び（`areka.baseware.roots`）を今の書き手が書いても消し合わない（研究ログ §11 R2）。
- 1 回の変更で 2 つの鍵を 1 回の `save_app` で書く（片方だけが書かれた状態を作らない）。
- 引数の起動・読み取りだけの起動では何も書かない（7.8）。検査用の入口の席は名簿に入れない（7.9）。
- 書けなければ `write_failure::fatal`（今の決まり・7.10）。

**Contracts**: Service [x] / State [x]

```rust
#[derive(Resource)]
pub struct SeatRoster {
    enabled: bool,
    entries: Vec<RosterEntry>,     // 起きた順
}

struct RosterEntry {
    seat: Option<GhostSeatId>,     // 据える前は None
    folder: String,                // 印に載るゴースト
    last: Option<String>,          // 「最後に使ったゴースト」に載るゴースト（起動の成功の前は None・切り替えの途中は既定）
    state: EntryState,             // Booting / Running / Ended / Fallen
}

impl SeatRoster {
    pub fn add(&mut self, dir: &Path, folder: &str) -> Result<(), PersistFailure>;          // 起こす前（7.2）
    pub fn bind(&mut self, folder: &str, seat: GhostSeatId);                                // 据えたとき
    pub fn running(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure>; // 定常到達（7.1）
    pub fn replace(&mut self, dir: &Path, seat: GhostSeatId, target: &str) -> Result<(), PersistFailure>; // 切り替え（7.6）
    pub fn remove_clean(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure>; // 1 体のきれいな止まり（7.3）
    pub fn end_in_all(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure>; // OnCloseAll の握手での止まり＝アプリの終わりの一部（7.4）
    pub fn fall(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure>;    // きれいでない止まり（7.5）
    pub fn told_by_halt(&mut self, dir: &Path, seat: GhostSeatId) -> Result<(), PersistFailure>; // 既定へ戻して halt で伝え終えた（7.5 但し書き）
    pub fn finish(&mut self, dir: &Path, outcome: &FinishOutcome) -> Result<(), PersistFailure>;   // アプリの終わり（7.4・4.4）
}

pub struct FinishOutcome { pub app_keep: Option<&'static str>, pub unclean_seats: Vec<GhostSeatId> }

pub fn decode(value: &str) -> Vec<String>;                    // '|' で区切る・空は無し・古い 1 つの値は 1 体の並び
pub fn restore_plan(last: &[String], mark_present: bool) -> RestorePlan; // 重なりは 1 度・記録（8.3）
pub fn halted_name(mark: &[String], names: impl Fn(&str) -> Option<String>) -> Option<HaltedName>; // 最も先の 1 つ・ほかは記録（8.5）
```

- 値の書き方:
  - `areka.last.running`＝`state` が `Booting`・`Running`・`Fallen` の項目の `folder` を起きた順に `|` で並べた値（空なら空文字を書き、読みは無しとする）。
  - `areka.last.ghost`＝`state` が `Running`・`Ended` で `last` が `Some` の項目の値を起きた順に `|` で並べた値（`Ended`＝`OnCloseAll` の握手で先に降りた席。「すべて終了」で先に握手を終えた席も並びに残る）。
  - 切り替えの途中の席の `last` は既定のゴースト（今の `write_switch_drop` の 1 席ぶんの規則を席ごとに保つ・11.1）。
- `finish`: `app_keep` が `Some`（アプリ全体の理由＝倒れた旗・出所の無い終わり・最後の 1 体の失敗・切り替えの致命・`run()` の失敗）なら印を今のまま残す。`None` なら `Running` の項目のうち `unclean_seats` に無いものを印から外し、`Fallen` と `unclean_seats` の項目は残す。`areka.last.ghost` は `Running` と `Ended` の項目の並びのまま（7.4）。
- 印の項目はフォルダ名（ゴーストの名前は `|` を含みうるので区切りにできない・研究ログ D6）。Reference7 には起動の決めがフォルダから `descript.txt` の `name` を引いて載せる（無ければフォルダ名）。今の 1 つの値（名前）がフォルダとして見つからなければ、名前としてそのまま Reference7 に載せる（今の値の読み・8.7）。

#### 席ごとの切り替えの入口

| 欄 | 中身 |
|---|---|
| Intent | 2 体以上のときの切り替えの断りの規則と、失敗をその席に収める |
| Requirements | 6.1–6.6, 1.5 |

**Responsibilities & Constraints**
- `request_ghost_switch_with` の `seats_running >= 2` の断りを外す（6.1）。ほかの段は `multi-ghost-runtime` で既に席ごと（6.2）。
- 特別な名前を解く前に、目録 `entries` から「ほかの席で動いているゴースト」を外した写しを渡す（areka-runtime に触らない・6.5）。
- 解いた切り替え先がほかの席で動いていれば（`GhostSeats::seat_of_folder` が自分以外の席を返す）`warn!(ghost_switch_refused, reason="running_in_other_seat")` を残して `SwitchVerdict::RunningInOtherSeat` を返す。何も送らず、求めた席はそのまま（6.3）。
- 切り替えの止まり（`ghost_switch_notice::on_ghost_stopped`）で、席が止まりかけなら引き継ぎがあっても切り替えず、予約を下ろして `seat_closing::on_seat_stopped` へ（2.5・3.6・`switch_dropped_for_close`）。1 体のときも同じ（切り替えずに止まり、アプリを終える・11.1 の違いの 1 つ）。
- `quit_app` を呼んでいた 5 か所と `fatal` は、判定の `on_seat_stopped`／`on_seat_lost` へ。席が 1 つなら判定が今と同じ `quit_app` を呼ぶ（6.6・11.1）。
- `ghost_switch_boot::fall_back_seat(world, seat, fallen_name)`: 予約を「迎え入れ（既定）」の段で置いてから今の `switch_to_default` を呼ぶ（`OnBoot` の Reference6＝`halt`・Reference7＝落ちたゴーストの名前）。既定が定常に入ったら名簿の `told_by_halt`。既定がほかの席で動いているときは呼ばない（判定が席を降ろす・1.5・6.4）。

```rust
pub enum SwitchVerdict {
    Accepted, Busy, NotFound, NoContext, Updating,
    /// 切り替え先がほかの席で動いているので断った（どの席も降ろさない）。
    RunningInOtherSeat { seat: GhostSeatId },
}
```

#### 席ごとの降ろしの結果と後始末の読み手

| 欄 | 中身 |
|---|---|
| Intent | OS の終了とアプリの後始末で、どの席がきれいに降りたかを返す |
| Requirements | 4.1–4.5, 7.4, 7.5, 9.4 |

**Responsibilities & Constraints**
- `shutdown_all_seats` は今の降ろし方・順・1 つの期限のまま、席ごとの結果を返す。打ち切った席は名前ごとに `warn!(seat_shiori_cut)` を残す（4.4）。補助プロセスを終わらせるのは今の見張り。
- `session_end` は捌く前に `seat_closing::begin_app_ending` を呼び、全席を `CloseReason::SystemAll` で降ろす（4.1）。
- `session_mark_verdict` を、アプリ全体の理由（今の `Keep` の語のうち `shiori_cut`・`down_failed` 以外）と、席ごとの理由（打ち切り・降ろしの失敗）に分け、名簿の `finish` に渡す。印の消し方・残し方の判定が 1 か所に通る決まり（§8 の OS の終了の行）を保つ。
- `startup_seat` を `lead_seat`（`QuitSeat` → 残っている席のうち最も先に起きた席・由来を問わない）に置き換え、告知の名前はこの席から読む。倒れた旗は全部の席の論理和で読む（9.4）。

```rust
pub struct SeatDownOutcome { pub seat: GhostSeatId, pub ghost: String, pub ok: bool, pub cut: bool }
pub struct SeatsDown { pub result: windows::core::Result<()>, pub shiori_cut: bool, pub seats: Vec<SeatDownOutcome> }
pub fn lead_seat(world: &World) -> Option<GhostSeatId>;
```

#### 並びの復元

| 欄 | 中身 |
|---|---|
| Intent | 前回きれいに終わった並びを、先頭を起動の席として順に起こす |
| Requirements | 8.1–8.7 |

**Responsibilities & Constraints**
- `boot_config` は印と記憶を並びで読む。印が在れば今どおり記憶を読まず、`halted_name` で Reference7 を決め、ほかに残っていたゴーストを `info!(session_mark_others)` に残し、復元しない（8.5）。
- 印が無く、引数・`--ghost`・`--random`・callghost のどれでもないときだけ、記憶の並びの先頭を今の「最後のゴースト」の段へ渡し、残りを `restore` として返す（8.1・8.4）。先頭が見つからなければ今の残りの段（唯一 → 既定 → 無作為）で起動の席を決める（8.2）。
- 本体の `main.rs` は最初のゴーストを起こした直後（今の `seat_extra_boot::boot_extras` の隣）に `seat_extra_boot::boot_restored(world, &restore)` を呼ぶ。それぞれ `boot_extra_seat(world, dir, GhostSeatOrigin::Startup)`。起動のイベントはふつう（`BootOrigin::Plain`・8.1）。起動の席と同じフォルダ・見つからない・読めない・起きないは今の断りの記録で飛ばす（8.2・8.3）。
- `boot_extra_seat` は、由来が App の範囲を書く（`Startup`）なら、起こす前に名簿の `add` を呼ぶ（7.2）。
- 復元した 2 体目以降の席の由来は `Startup`（ふつうの席。App の範囲から外すのは検査用の入口だけ＝7.9。新しい由来は足さない）。

```rust
pub type BootResolved = (ConfigInputs, GhostDecision, BalloonDecision, Option<String>, ResolvedRoots, Vec<PathBuf>);
pub fn boot_extra_seat(world: &mut World, ghost_dir: &Path, origin: GhostSeatOrigin) -> Result<GhostSeatId, ExtraSeatRefusal>;
```

#### 席を持たない注文の宛先と App の範囲の書き手

| 欄 | 中身 |
|---|---|
| Intent | 宛先と書き手を分け、起動の席が止まった後も宛先を失わない |
| Requirements | 9.2–9.5 |

**Responsibilities & Constraints**
- `app_scope_seat` を `orderless_target_seat` に名前ごと変え、意味を「席を持たない注文と保留の宛先＝席の表の席のうち最も先に起きた席（由来を問わない）」にする（9.2）。呼び手の `install/order_seat.rs`・`update/desk.rs` は名前だけを直す。
- `app_scope_writer_seat` を足す（由来が `Startup` の席のうち最も先に起きた席）。置き場の並びの書き手（`roots/edit.rs`）はこちらを使う。無ければ今の UI スレッドから直に書く腕へ（9.4・9.5）。

### areka（本体）

#### 「すべて終了」の枠

- `Frame::CloseAll` を `Frame::Close` の次に置き、`Frame::ORDER` を 13 に。区切りの群は「終了」と同じ（`group_of`）。
- 供給関数は新しい `menu/close_all_frame.rs` の `register(world)`。ほかの枠と同じく、ゴーストを起こすたびに `main.rs` の登記の並び（`ghost_frame::register` などの隣）から呼ぶ。`wire_menu` には足さない（`wire_menu` の組込は「説明書」と「終了」の 2 項目のまま）。
- 項目: 既定名「すべて終了」・リソース名なし（ukadoc に項目名のリソースは無い・10.3）・常に選べる（10.4）。動作は `seat_closing::request_close_all(world, ctx.seat, ctx.scope)`。
- 「終了」の動作 `request_close` は `seat_closing::request_close(world, ctx.seat, ctx.scope)` を呼ぶだけにする（`MouseWiring` が無いときの今の `warn!` は判定の側が出す）。
- `captions.rs` の表は `frame as usize` で引くので、末尾に 1 行を足す（議題 1）。

#### 机の捨て記録 `install/seat_gone.rs`・`update/seat_gone.rs`

- 席の消し方（`GhostSeatForgetters`）として本体から登録し、席が忘れられるときに、その席あての仕掛かり（インストールの注文の席・席つきの保留・更新の預かりと段・更新の机が今走らせている注文の宛先）を `info!(seat_work_dropped, seat, ghost, kind, stage)` に残す。結果そのものは今どおり机の側が後で捨てる（インストールは `install_event_seat_gone`・更新は `drop_tail(no_ghost)`）。判定の `seat_unseated` の行（席の識別子・ゴーストの名前・フォルダ）と席の識別子で辿れる（9.1）。
- 席が 1 つも残らなくなる忘れ方のときは、席なしの保留（`held.seat == None`）を捨てて `warn!(orderless_dropped)` を残す（9.3）。
- 机のファイル（`install/desk.rs`・`update/desk.rs`）は、兄弟から仕掛かりの欄を読めるように開き、後で結果を捨てる所の記録に席の識別子とゴーストの名前を足す（捨てる机の記録から辿れる・9.1）。

## Data Models

### Domain Model

- **席の止まりかけ**: 席の識別子の集まり。受け付けた時点で入り、その席の kanade の止まりで出る。アプリに 1 つ。
- **すべて終了の最中**: 「すべて終了」を受け付けてからアプリの終わりまで。重なった指示を捨てる根拠。
- **名簿の項目**: 席（据える前は無し）・印のフォルダ・記憶のフォルダ・状態（起動中・動いている・`OnCloseAll` の握手で止まった・きれいでなく止まった）。起きた順の列。

不変条件:
- 止まりかけの席は席の表に在る（席が忘れられたら消し方で外す）。
- 1 つの席へ判定が送る終了の指示は、その席が止まるまでに高々 1 件。
- 名簿の列の順は起きた順で、切り替えでは位置を変えない。

### Logical Data Model（App の範囲の記憶）

| 鍵 | 今の値 | 新しい値 | 古い値の読み |
|---|---|---|---|
| `areka.last.ghost` | フォルダ名 1 つ | フォルダ名を起きた順に `|` で並べた値 | `|` を含まない値は 1 体の並び（同じ意味） |
| `areka.last.running` | ゴーストの名前 1 つ | フォルダ名を起きた順に `|` で並べた値 | フォルダとして見つからない値は名前としてそのまま Reference7 へ |

- `|` は Windows のフォルダ名に使えないので区切りとして安全（置き場の並び `areka.baseware.roots` と同じ前例）。
- どちらも App の範囲・ゴーストと MCP は `get_property` で読める（書けない）。値の形の変化はゴーストに見えるので §8 に行を足す。
- 書き込みは 1 回の `save_app` で 2 つの鍵を upsert する。記憶の並びが空になる書き込みでは `areka.last.ghost` に触れず前の値を残し（定常に着くまで前回の記憶を保つ・11.1）、印が空なら空文字を書く（sylphya の読みは空の印を無しとする・書き込みと削除を 1 回で行う公開の口が無い）。
- 記憶の並びに入るのは、落ちた席（Fallen）を除き記憶の値を持つ項目（切り替えの途中の席は既定の値を持つので入る）。

## Error Handling

### Error Strategy

| 場面 | 振る舞い | 記録 |
|---|---|---|
| 判定の送り先（`MouseWiring`）が無い | 数えない・送らない（未結線なら `on_unwired_close`） | warn `close_no_mouse_wiring` |
| kanade へ送れない（止まった後） | areka-input が warn で流す。止まりの知らせで止まりかけから外れる | 既存の `close_request_send_failed` |
| 1 体の降ろしで `shutdown` が失敗（背景） | 席は忘れてある・名簿は `fall`（印に残す・名簿への書き込みは UI スレッドへ知らせて行う） | error `seat_down_failed` |
| アプリの終わりに降ろし中の席が残る | 今の上限の中で待ち、間に合わなければ打ち切った席として印に残す | warn `seat_down_cut` |
| 既定へ戻せない（ほかに席あり） | その席を降ろして続ける | warn `seat_unseated how=lost` |
| 既定へ戻せない（最後の席） | 今と同じ `quit_app(GhostFallbackFailed)`（告知・終了コード 1） | 既存 |
| 名簿を書けない | `write_failure::fatal`（告知・記録・終了コード 1） | 既存 |
| 復元の 1 体が起きない | 飛ばして続ける | 既存の `extra_seat_*`＋ `restore_skipped` |
| OS の終了の打ち切り | 補助プロセスを終わらせる（既存）・席を印に残す | warn `seat_shiori_cut` |

### Monitoring

- 記録の欄は `multi-ghost-runtime` の決まり（`seat`・`ghost` の欄・`completed/multi-ghost-runtime/log-field-check.md`）に従う。新しい event 名は判定と名簿の表のとおり。

## Testing Strategy

### 単体（決定論・実 GPU 不要）

- `CloseReason`: `as_ref_str`・`is_all`・`one` の全値（`msg.rs` の兄弟テスト）。
- kanade の段（`close_all.rs` の兄弟テスト）: `UserAll` で `OnCloseAll` の GET → 台本で `CloseTalkWait`（`OnClose` 無し・2.3）／204 で `OnClose` の GET（Reference0〜2 が同じ・2.4）／重なった指示は捨てる。`force_quit_calls`: `SystemAll` で `OnCloseAll`→`OnClose` の NOTIFY・`ClosePending`／`ChangeClosePending` からは `OnCloseAll` を足さない（2.5・4.1）。`ALLOWED_EVENT_IDS` の集合のテストに `OnCloseAll`。`OnCloseAll` の返事が段で捌かれる（`awaits_reply` に漏れが無い・捨てられない）こと。`OnClose` を組む所は必ず `one()` を通す（`events::on_close` は `User` のときだけ Ref1・Ref2 を載せる）: `UserAll { scope: 2 }` の 204 の後の `OnClose` に Ref1・Ref2 が載ること。
- 判定（`seat_closing_tests.rs`）: 2 席で 1 席の「終了」→ `User`（1.1）／残りの 1 席 → `UserAll`（2.1）／ほぼ同時の 2 件の両方の順で `UserAll` がちょうど 1 件（3.2）／同じ席の 2 件目を捨てる（1.6）／「すべて終了」で全員へ同じスコープの `UserAll`・止まりかけの席へは送らない（2.2・2.5）／最中の重なりを捨てる（2.7）／止まりの判定を据えていない World（席の表に席が在っても）と席の表の無い World で `User` を 1 件（研究ログ D13）。
- 名簿（`seat_roster_tests.rs`）: `decode` の古い値・空・重なり（8.3）／起こす前の `add`（7.2）／`remove_clean`（7.3）／`end_in_all` の席は印から外れ並びに残る（7.4）／`replace` が位置を保つ（7.6）／`finish` の全体の理由と席ごとの理由（7.4・7.5・4.4）／`halted_name` が最も先の 1 つ（8.5）／引数の起動で書かない（7.8）。
- 切り替えの入口: 2 席で切り替えを受け付ける（6.1）／切り替え先がほかの席で動いていれば断り何も送らない（6.3）／`random` がほかの席のゴーストを選ばない（6.5）。

### 結合（World と偽の SHIORI・`ScriptedShioriBackend`）

- 止まりの振り分け（`seat_closing_stop_tests.rs`）: 2 席で 1 席の握手が終わる → その席だけ降り、もう 1 席の窓・セッションが残り、アプリは終わらない（1.2・1.3）／`\-` でその席だけ（1.4）／失敗で既定へ戻し `OnBoot` の Ref6＝`halt`・Ref7（1.5）／既定がほかの席に居れば降ろして終了コードに映さない（1.5）／止まりかけの席の握手中に残りが `\-` で止まっても、握手の後にアプリが終わる（3.3）／「すべて終了」の 2 席が両方止まった巡でちょうど 1 回 `quit_app`（2.6）／「すべて終了」の 2 席が別々の巡で順に止まっても「最後に使ったゴースト」に 2 体が起きた順で残る（7.4・8.1・SSP/2.9.42 の測り 6）／ほぼ同時の 2 件では `User` の席だけが並びから外れる（7.3・7.4）／止まりかけの席に届いた切り替えの引き継ぎで切り替えない（2.5・3.6）。
- 降ろしの手（`seat_reaper_tests.rs`）: join の止まる偽の実行系で、1 体の降ろしが UI の呼び出しを待たせず、ほかの席の台本が進む（1.2・2.9）／アプリの終わりで降ろし中の席を待ち切る／上限で打ち切った席が印に残り `seat_down_cut` が残る（4.4）。
- OS の終了（`session_end` の兄弟テスト）: 2 席で `OnCloseAll`→`OnClose` の NOTIFY が席ごとに順に・期限は 1 つ（4.1・4.2・4.3）／1 席を打ち切ると、その席だけが印に残り名前が記録される（4.4）。
- 強制退避・煙・記憶を書けない終わりで 2 席とも降り、`OnCloseAll` を送らない（5.1〜5.3）。未結線の窓の Alt+F4 でその席だけ（5.4）。
- 復元（`boot_config` と本体の起動のテスト）: きれいな前回の 2 体の並びを順に起こす（8.1）／1 体が見つからなければ飛ばす（8.2）／印が在れば復元せず Ref6・Ref7（8.5）／1 体を先に止めた前回は Ref7 に載せない（8.6）／`--ghost` で復元しない（8.4）。
- 席の仕掛かり: 席を降ろすとインストールの保留が捨てられ、`seat_work_dropped` と `seat_unseated` が同じ席の識別子を持つ（9.1）／起動の席が降りた後の席なしの注文が残った席へ当たる（9.2）／席が 0 になると席なしの保留を捨てて記録（9.3）／検査用の入口の席だけが残っても置き場の並びを App の範囲の書き手が書かない（9.4・9.5）。
- メニュー: 1 体のとき「終了」「すべて終了」のどちらでも `UserAll`（10.2）／2 体で両方の項目が出る（10.1・10.4）。

### 1 体の互換（11.x）

- 1 体の「終了」から `quit_app` までの今の経路のテスト（`ghost_quit_tests.rs`・`ghost_quit_switch_tests.rs`・本体の `runtime_tests/spine*`・`menu/mod_wiring_tests.rs`・`seat_pair_tests.rs`・`areka-ghost` の `spine_e2e_test_s4_close_handshake`・`s5_close_deadline`）は、メニューか Alt+F4 を通るものだけ `OnCloseAll` の 204 が先に届く形に書き直す（意図は変えない・11.3）。kanade へ直に `User` を送るテスト（相手の持ち物を含む）は変わらない。
- 1 体のとき、切り替えで `OnClose` を送った後に届いた「終了」で、切り替え先を起こさずにアプリが終わる（2.5・11.1）。
- kanade の `OnCloseAll` を「送らない」と固定していたテスト（`close.rs` の `no_content_causes_silent_close`・`close_test_handshake_tests.rs` の 2 本）は `User` を送るので変わらない。説明の文言だけ直す。

### 行数（12.3）

- 新しいファイルはどれも数百行に収める。`events.rs`（946）・`steady.rs`（926）・`actor.rs`（885）には足す分を置かない。行数の見張りのテストの例外表に足さない。

## Migration Strategy

- 記憶の値は古い値をそのまま読める（1 つの値＝1 体の並び・名前の印＝名前のまま Reference7）。新しい形で書くのは、新しい版で最初に書き込むとき。戻す手順は要らない（古い版が新しい値を読むと `|` を含むフォルダ名として見つからず、残りの段で起動する）。

## 設計の議論で決めたこと（2026-12-05・推奨どおり一括承認）

1. **「すべて終了」の項目名**: `menu/captions.rs` の `FRAME_CAPTIONS` の末尾に `(None, Frame::CloseAll, "すべて終了")` を 1 行足し、`captions_tests.rs` の表の長さの期待を直す。`extra-character-windows` が触るのは同じファイルの `visible_resource_for`・`query_ids`・`UNQUERIED_POPUPMENU_RESOURCES` で、`FRAME_CAPTIONS` と枠の数の表には触らない（相手のセッションに確かめた）。どちらも足すだけで、後から着地する側が main を取り込んで合わせる。
2. **`OnCloseAll` の返事を待つ段の形**: 新しい段を足さず、`Phase::ClosePending` を欄つき `ClosePending { then: Option<CloseReason> }` に変える。欄の無い形で照合していた所がすべてコンパイルの誤りになり、直し漏れ（返事が `unexpected_reply` で黙って捨てられる・検証の指摘 1）をコンパイラが見つける。記録の段の名前は `then` が `Some` のとき `CloseAllPending`。
3. **1 体を降ろすときの待ち**: UI スレッドでは窓を閉じ、席を外し、送り手を落とすところまで。実行系（`GhostRuntime`）と seriko の join は背景のスレッドで待ち（`seat_reaper.rs`）、結果を記録する。アプリの終わりは、背景で降ろし中の席を今の上限の中で待つ。
4. **本体の机に触る**: 捨てた仕事は捨てる机（`install/desk.rs`・`update/desk.rs`）の記録に席の識別子・ゴーストの名前・仕事の種類を載せる（今走っている更新の宛先の席を含む）。`app_scope_seat` は中身に合わせて `orderless_target_seat` へ名前を変える。要件 9.1 の括弧書きを直した。
5. **起動中の印の値の形**: フォルダ名を起きた順に `|` で並べる。Reference7 の名前は次の起動で `descript.txt` から引く。値の形の変化は §8 に行を足す。
6. **1 体の切り替えの途中の「終了」**: 切り替えで `OnClose` を送った後に届いた「終了」では切り替えずに、その握手で止める（要件 2.5）。1 体のときの今との違いとして要件 11.1 に足した。

## 残るリスク

- 背景へ送る部品（`GhostRuntime`・seriko の `ActorHandle`）は、目で見た限り `Sender`・`JoinHandle`・`Arc` などで、`Send` を妨げる型（`Rc`・生ポインタ・`HWND`）を持たない。最初のタスクで `fn assert_send<T: Send>()` を当てて確かめる。通らなければ、通らない欄を UI スレッドで先に落とす形へ分ける（UI スレッドで join を待つ形には戻さない）。
- 降ろしの所要は実機で測っていない。背景の降ろしの所要は `seat_down_ms` に残す。

## Supporting References

- 研究ログ `research.md` §11（設計の段の調べと決め・R2／R3／R5 の答え）・§12（設計の議論の決め）。
- ukadoc: `OnCloseAll` https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnCloseAll ・`OnClose` https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnClose

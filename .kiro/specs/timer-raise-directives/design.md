# Design Document: timer-raise-directives

> 2026-12-23・ブランチ `claude/kiro-start-timer-raise-directives`（`6245dc6`）のコードを読んで書いた。この環境では Windows の組み立てとテスト、SSP のどれも動かせないので、動かさないと分からない値は「最初に測ること」に、仮の答えと外れたら直す所を書いた。

## Overview

**目的**: `\![timerraise]`・`\![timernotify]`・`\![timerraiseother]`・`\![timernotifyother]` の 4 つのタグで、指定した時間の後にイベントを起こせるようにする。

**利用者**: 時間をおいて続きを始める台本を書くゴーストの作者と、そのゴーストを使う利用者。

**変わること**: 台本の合図を受ける受け口を 1 つ、席ごとの予約の表を 1 つ足す。時刻が来た予約は、時間なしの 4 つのタグと同じ道で送る。運行表（`areka-kanade`）が受け取る値は `ScriptRaise` の欄が 1 つ変わる。

パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`ghost/`＝`crates/areka-ghost/src/`、`runtime/`＝`crates/areka-runtime/src/`、`session/`＝`crates/areka-session/src/`、`areka/`＝`crates/areka/src/`。

### Goals

- 4 つのタグの予約・上書き・取り消し・繰り返しを、要件どおりに動かす。
- 読み直しの理由ごとに予約を残すか消すかを、1 つの関数の表だけで決める。SSP で測った結果が仮の答えと違っても、その表の行を変えれば済むようにする。
- SHIORI の返事が遅くても、kanade が途中で止まっても、繰り返しの予約が要求を溜めず、送れないまま固まりもしないようにする。
- 時刻の判定を、時計を読まない部品に置き、実際の時間を待たずに試験できるようにする。

### Non-Goals

- `\![timerraiseplugin]`・`\![timernotifyplugin]`、UUID の宛先、`ValueNotify` ヘッダ。
- 時間なしの 4 つのタグの動きの変更。
- 予約を記憶に書くこと。
- `check_script` で、時間や回数の読めない値を知らせること。

## Boundary Commitments

### This Spec Owns

- 4 つのタグの引数の読み取りと、受け口 `TimerRaiseCueSink`。
- 席ごとの予約の表 `RaiseTimers`・`TimerTable` と、その寿命。
- 時刻が来たかの判定、次に UI を起こす時刻、同じ回に来た予約を送る順。
- 読み直しの理由の区分 `Restart` と、残すか消すかの表 `Restart::keeps_timers`。
- 前の回が済んだかを知らせる札 `RaiseRound` と、`ScriptRaise` の欄 `source`。
- `CANONICAL_ROWS` の 4 行と、網羅台帳・§8・`areka-tools.md` の該当の所。

### Out of Boundary

- 自分宛てのイベントを送ってよいかの判断（`kanade/schedule/change.rs` の `drop_reason`）、`SenderType` と安全度の札、返事の再生。`sakura-raise-directive` の決まりのまま使う。
- 宛先の引き方（`session/other_ghost_target.rs`）と、失敗のイベントを返す場面と Reference。`other-ghost-talk` と `ghost-uuid` の決まりのまま使う。
- 切り替えと読み直しの順、`OnDestroy` を送る所（`ondestroy-on-exit`）、更新の知らせの順（`network-update-canon-order`）。
- UI を起こす仕組み（`wintf` の `TickWaker`）。使うだけで変えない。

### Allowed Dependencies

- 依存の向きは今のまま、`dola` → `areka-kanade` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka` とする（右が左を使う）。
- `runtime/timer_raise_cue.rs` は `areka-kanade` の `ShioriMethod`・`sstp::validate_notify`、`other_ghost_cue` の `OtherGhostVerb`、`dola` の時刻、`TickWaker` を使う。World には触らない。
- `session/raise_timer_table.rs` は時計・World・`tracing` を使わない。時刻は引数で受ける。
- kanade に、席・表・`areka-session` の型を持ち込まない。渡すのは中身の無い札だけにする。
- 外のクレートは足さない。

### Revalidation Triggers

- `take_down`・`rebuild_runtime_in_place` のほかに、席の実行系を降ろす道が増えたとき。
- `SwitchInFlight::boot_event` が「ネットワーク更新の読み直しだけ `Some`」でなくなったとき（`network-update-canon-order` の設計は、この約束を保つと決めている）。
- kanade が、1 つのメッセージの処理の中で SHIORI との往復を待たなくなったとき（札の落ちる時点が変わる）。
- `OtherGhostLink` の控えの持ち方か、失敗のイベントの送り方が変わったとき。
- `TickWaker::wake_at` の意味が変わったとき。

## Architecture

### Existing Architecture Analysis

| 今の作り | 場所 | この設計での使い方 |
|---|---|---|
| 受け口は合図を受け、線で UI へ送って `TickWaker::wake()` で起こす | `runtime/other_ghost_cue.rs:81-90` | 同じ形の受け口を 1 つ足す |
| 合図は、予定の時刻 `fire_time`（台本の起点＋書かれた位置）を運ぶ | `crates/dola/src/cue/command.rs:301-333` | 数え始めに使う |
| 起動で作った受信端は、席を据えるまで預かり、据えるときに席の表へ移す | `session/switch_seat.rs:44-54`・`session/other_ghost_line.rs:29-48` | 同じ所で予約の線も移す |
| 他ゴースト宛ては `on_send` が、呼ばれた時に起きている席から宛先を引く | `session/other_ghost_raise.rs:53-94` | 時刻が来たときに呼ぶ |
| 自分宛ては、今のトークの番号が違うと捨てる | `kanade/schedule/script_raise.rs:29-34` | 予約では照合しない形を足す |
| kanade は SHIORI との往復を、1 つのメッセージの処理の中で待つ | `kanade/actor.rs:242-280`・`:539-566` | 処理の終わりを、札が落ちたことで知る |
| 席の実行系を降ろすのは、`take_down` と `rebuild_runtime_in_place` と `unseat` とアプリの終わり | `session/ghost_switch_boot.rs:304`・`session/ghost_session_runtime.rs:78`・`session/ghost_seats.rs`（`unseat`）・`session/ghost_seats_shutdown.rs:63` | 4 か所で予約を片付ける |
| 実行系の `shutdown` は、台本のスレッド（dispatcher）が止まるのを待つ | `ghost/runtime.rs:377` | 戻った後は、線に新しい頼みが来ない |
| 切り替えの予約 `SwitchInFlight` は、受理から定常の知らせまで席の表に在る | `session/ghost_switch_entry.rs`（`accept_switch`）・`session/ghost_switch_notice.rs:146-173` | 読み直しの途中かどうかを読む |
| `wake_at` は最も早い 1 つを預かり、その時刻の後の最初の画面更新で UI を回す | `crates/wintf/src/ecs/world/tick_wake.rs:209-236` | UI が回るたびに次の時刻を預け直す |

### Architecture Pattern & Boundary Map

予約の表は UI スレッドの席の表に置く。宛先の席・読み直しの理由・定常の知らせがどれも UI スレッドに在り、kanade は読み直しのたびに作り直されるためである。

```mermaid
graph TB
    Script[台本のスレッド] --> Sink[TimerRaiseCueSink]
    Sink --> Line[予約の線]
    Line --> Tick[fire_due_timers]
    Tick --> Table[TimerTable]
    Tick --> Own[kanade の ScriptRaise]
    Tick --> Other[on_send_tracked]
    Own --> Round[RaiseRound が落ちる]
    Other --> Round
    Round --> Table
    Restart[take_down と rebuild_runtime_in_place] --> Settle[settle_for_restart]
    Settle --> Table
```

**決めたこと**

1. **置き場は席の表の独立した項目にする**（ギャップ分析の案 C1）。ギャップ分析は `GhostSession` の欄（案 C2）に傾いていたが、更新の読み直しでは `GhostSession` が落ちてから新しいものができるまでの間、表を別の所へ移して持つ必要がある。起動に失敗して既定へ戻るときは、移した表を捨てる処理も要る。席の項目なら、どの読み直しでも表を動かさない。
2. **消し忘れは引数で防ぐ**。案 C1 の弱点は、消す所を書き忘れると前のゴーストの予約が次のゴーストで起きることである。`take_down` が理由 `Restart` を引数で受けるようにし、理由を渡さないとコンパイルが通らない形にする。
3. **残すか消すかは `Restart::keeps_timers` の `match` だけが決める**。読み直しの間に送るのを控えるかも、同じ関数の答えから決める。
4. **受け口は新しく 1 つ足す**。`OtherGhostCueSink` の線に載せると、読み直しの前に予約の頼みだけを汲み出せず、同じ線の喋りの知らせの扱いまで変わる。
5. **前の回が済んだことは、札が落ちたことで知る**。返事を送る形では、kanade が途中で止まったときに「済んだ」が届かない道を別に扱う必要がある。札はメッセージと一緒に落ちるので、送れなかったとき・受信箱に残ったまま kanade が止まったとき・panic したときも、済んだとみなせる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 受け口 | `areka-runtime` | タグの読み取りと UI への送り | 新しい依存なし |
| 予約 | `areka-session`・`bevy_ecs` | 表と `Input` の段の系 | 新しい依存なし |
| 運行 | `areka-kanade` | 番号を照合しない頼みと札 | `std::sync::Arc` だけを使う |
| 時刻 | `dola::now()`・`TickWaker::wake_at` | 判定の「今」と起こし | 既存の口 |

## File Structure Plan

行数は「今 → 見込み」で、2026-12-30 の `main` で数え直した。どれも 1,000 行以下に収める。

### 新しいファイル

| ファイル | 責務 | 見込み |
|---|---|---|
| `kanade/raise_round.rs` | 1 回分の札 `RaiseRound` と見張り `RoundWatch`（テストを中に置く） | 60 |
| `runtime/timer_raise_cue.rs` | 頼みの型 `TimerRequest`、引数を読む `read_timer`、受け口 `TimerRaiseCueSink` | 260 |
| `runtime/timer_raise_cue_tests.rs` | 読み取りの表と受け口 | 320 |
| `session/raise_timer_table.rs` | 予約の表 `TimerTable`（時計も World も使わない） | 200 |
| `session/raise_timer_table_tests.rs` | 表の決まり | 350 |
| `session/raise_timer.rs` | 席の項目 `RaiseTimers`、線の預かりと据え、系 `fire_due_timers`、`Restart` と片付け | 330 |
| `session/raise_timer_tests.rs` | 2〜3 体の世界での送り方・飛ばし・控え・片付け | 450 |
| `kanade/actor_script_raise_tests.rs` | 札が、返事の処理の後に落ちること | 90 |
| `session/raise_timer_restart_tests.rs` | 切り替え・読み直し・更新を通した引き継ぎと片付け | 350 |

### 直すファイル（本番）

| ファイル | 直すこと | 行数 |
|---|---|---|
| `kanade/msg.rs` | `ScriptRaise::talk_id` を `source: RaiseSource` にする | 770 → 785 |
| `kanade/schedule/script_raise.rs` | `Talk` のときだけ番号を照合する。札を殻へ写す `input_of` | 66 → 88 |
| `kanade/actor.rs` | 札を持つ変数 1 行と、`ScriptRaise` の腕の書き換え、テストのファイルの宣言 | 968 → 973 |
| `kanade/lib.rs` | `raise_round` の宣言と公開、`RaiseSource` の公開 | 128 → 132 |
| `ghost/script_raise_sink.rs` | `source: RaiseSource::Talk(talk_id)` を渡す | 136 → 136 |
| `runtime/lib.rs` | `timer_raise_cue` の宣言 | 821 → 823 |
| `runtime/consumer_ledger.rs` | 担当 `TimerRaiseSink`（正典の URL つき）と 4 行 | 468 → 480 |
| `session/lib.rs` | 2 つのモジュールの宣言 | 183 → 189 |
| `session/runtime_boot.rs` | 受け口を列の最後に足し、受信端を預ける | 275 → 283 |
| `session/switch_seat.rs` | `bind_pending_switch_lines` の終わりで予約の線を据える | 152 → 153 |
| `session/other_ghost_raise.rs` | `on_send` を `on_send_tracked` の薄い包みにし、控えに札を持たせる。失敗のイベントの返事を待つ | 299 → 335 |
| `session/other_ghost_line.rs` | `OtherGhostLink` に失敗のイベントを待つ列を足す | 120 → 122 |
| `session/ghost_switch_boot.rs` | `take_down` が `Restart` を受け、降ろした後に `settle_for_restart` を呼ぶ | 472 → 479 |
| `session/ghost_session_runtime.rs` | 古い実行系を降ろした後に `settle_for_restart` を呼ぶ | 292 → 294 |
| `session/ghost_seats_shutdown.rs` | `take_seats_for_exit` の始めで全部の席の予約を消す | 163 → 165 |
| `session/ghost_call_progress.rs` | `other_ghost_line::register` の隣で予約の系を登録する | 1 行 |

`kanade/actor.rs` には `sakura-time-critical` が 1 行、`ondestroy-on-exit` が 2 行、`makoto-dll-host` が数行を足す。足し合わせると 1,000 行に届くおそれが在るので、後から実装する側が数え、超えるならテストのファイルを `kanade/raise_round.rs` から宣言する。

### 直すファイル（テスト）

- `kanade/schedule/script_raise_tests.rs`・`ghost/script_raise_sink_tests.rs`: 欄の名前を直す。期待する動きは変えない。前者に、照合しない頼みのテストを足す。
- `runtime/consumer_ledger_test_support.rs`: 見本を 4 行足す。
- `runtime/script_restriction_tests.rs`: `CommandConsumer` の `match` に `TimerRaiseSink` の腕を足す（`_` の腕が無いので、足さないとコンパイルが通らない）。
- `areka/runtime_tests/consumer_ledger_agreement_tests.rs`: 受け口を 1 つ足し、数を 13 から 14 にする。
- `session/runtime_boot_tests.rs`: 数を 15 から 16 にする。
- `areka/runtime_tests/zorder_wiring_tests.rs`: 受け口の並びの字を直す。
- `areka/tick_gate_config_producers_tests.rs`: `areka-runtime/timer_raise_cue.rs`（`wake()`）と `areka-session/raise_timer.rs`（`wake_at(`）の 2 行を足し、66 から 68 にする。
- `areka/mcp/check_script_judge_tests.rs`: 4 つのタグは知っている命令、プラグイン宛ての 2 つは知らない命令。
- `session/ghost_switch_pair_tests.rs`・`session/ghost_switch_between_tests.rs`: `take_down` の引数を足す。
- `session/boot_switch_notices_tests.rs`: 席の消し方の登録の数を 12 から 13 にし、文に予約の表を足す。
- `session/other_ghost_raise_tests.rs`: 札の付いた送りのテストを足す。

`tasktray-ghost-icon`・`tasktray-balloon` の受け口は `ScriptCueSinks` への登録なので、起動の列の数は増やさない。担当の受け口の数が重なるときは、後から実装する側が直す。

### 直すファイル（文書・実装のときに行う）

- `doc/ukadoc-coverage/ledger/sakura-script.toml` の 4 行、`doc/ukadoc-coverage/roadmap-draft.md` の `[[spec]]` の行と `[briefs].count`、`doc/ukadoc-coverage/briefing-sakura-script.md`（手で直す）、`report/`（生成器で作り直す）。
- `doc/compat-architecture.md` §8。
- `doc/ssp-mcp/areka-tools.md:214` の例を `\![timerraiseplugin,…]` に替える。

## System Flows

### 予約してから起こすまで

```mermaid
sequenceDiagram
    participant T as 台本のスレッド
    participant S as TimerRaiseCueSink
    participant U as fire_due_timers
    participant B as TimerTable
    participant K as kanade
    T->>S: 合図 fire_time つき
    S->>S: 引数を読み 最初の時刻を決める
    S->>U: 予約の線へ送って起こす
    U->>B: 全部の頼みを受け付ける
    U->>B: 今までに時刻の来た分を取り出す
    B-->>U: 送る分と飛ばす分
    U->>K: ScriptRaise と札
    U->>U: 次の時刻を wake_at に預ける
    K->>K: SHIORI との往復を終える
    K-->>B: 札が落ちて 前の回が済む
```

系 `fire_due_timers` は `Input` の段で `dispatch_pointer_events` の後、`drain_other_ghost_lines` の前に走る。後ろに在る今の見回り（`drain_other_ghost_lines` の中の `other_ghost_raise::poll`）が、送れない宛先の失敗を同じ回に片付ける。1 回の仕事は次の順である。

1. `other_ghost_raise::poll` を 1 度呼び、届いている返事を片付けて札を落とす。UI が止まっている間に返事と次の時刻の両方が来たとき、済んだ回を「まだ済んでいない」と見て余分に飛ばさないためである。
2. 席を起きた順に回り、線の頼みを届いた順に全部受け付ける。
3. 控える席（次の節）を除き、時刻の来た予約を全部の席から集める。
4. 予定の時刻の早い順、同じなら受け付けた順に送る。飛ばす回は記録だけ残す。
5. 予約が残っていれば、次に見る時刻を `wake_at` に預ける。予約が無ければ何も預けない。

**頼みを先に扱う**: 取り消しと時刻の到来が同じ回に見つかったときは、取り消しが勝つ。上書きも同じである。受け付けた後にイベントを起こさないことを要件 3.1・3.2 が求めており、要件 2.6 は「最初に調べたときに送る」としか決めていないので、どちらにも反しない。

**次に見る時刻**: 控えていない席では、最も早い予定の時刻にする。控えている席では、予定の時刻が先ならその時刻、もう過ぎていれば今から 50 ミリ秒後にする。

### UI を起こす道と遅れ

| 場面 | 起きること | 根拠 | 送るまでの遅れ |
|---|---|---|---|
| ふだん | 時刻の後の最初の画面更新で送る | `tick_wake.rs:209-236` | 画面更新 1 回分（60 Hz で約 17 ミリ秒） |
| 画面の消灯・ロック・リモートデスクトップ | 画面更新の合図を約 16 ミリ秒ごとの眠りで補う | `crates/wintf/src/runtime/tick_bridge.rs:8-12`・`:118-151` | 約 16 ミリ秒 |
| 右クリックメニューの表示中 | 入れ子の処理の中で UI が回る | `areka/menu/trigger.rs:591`・`:603` | ふだんと同じ見込み【測る】 |
| ウィンドウのドラッグ中 | 画面更新のたびに UI が回る | `crates/wintf/src/ecs/drag/systems.rs:8-19` | ふだんと同じ見込み【測る】 |
| 交代モードで隠れている席 | 起こす仕組みは窓が見えているかを見ない | `tick_bridge.rs` の `tick_one_frame` | ふだんと同じ |
| ほかの席の切り替え・読み直しの間 | UI スレッドが、SHIORI を降ろし終えるまで止まる | `session/ghost_switch_boot.rs:319` | 降ろして起こす時間。戻った後に、過ぎた回をまとめて 1 回送る |
| 別の用の早い時刻が先に来た | その時刻に UI が回り、この系が自分の時刻を預け直す | `tick_wake.rs:209-236` | なし |

要件 2.6 の「時刻が来てから 50 ミリ秒以内に調べる」は、次の時刻に UI を起こすことで満たす。50 ミリ秒ごとに見回る形は採らない。30 分先の予約が 1 つ在るだけで、UI が毎秒 20 回起き続けるためである。

### 読み直しと予約

`Restart` は、席の実行系を降ろす理由を表す。

| `Restart` | 見分け方 | 残すか | 要件 |
|---|---|---|---|
| `FallBack` | `switch_to_default` が直に渡す。予約の段が「迎え入れ（既定）」のときも同じ | 消す | 6.5 |
| `ShioriOnly` | `reload::wants_runtime_only` | 残す | 6.7 |
| `Update` | `SwitchInFlight::boot_event` が `Some` | 残す | 6.3 |
| `ReloadGhost` | `reload::carries_shell_state` | 消す | 6.6 |
| `SameGhost` | 切り替え先のフォルダが前と同じ（上書きインストールなど） | 消す | 6.6 |
| `Switch` | どれでもない | 消す | 6.1 |

表の上から順に見る。`Update` は必ず `ReloadGhost` より先に見る。`network-update-canon-order` の設計では、更新の読み直しも読み直しの窓口を通り、`carries_shell_state` が真になる。逆の順に見ると、更新のたびに予約が消える。シェル・バルーン・descript の読み直しと切り替えは実行系を降ろさず、予約の表にも触らないので、区分に入れない。

- **降ろすとき**: `take_down(world, seat, restart)` と `rebuild_runtime_in_place` は、古い実行系の `shutdown` が戻った後に `settle_for_restart(world, seat, restart)` を呼ぶ。この関数は、線に残った頼みを全部受け付け、線を外し、`keeps_timers` が偽なら表を空にして数を記録する。`shutdown` の後は線に新しい頼みが来ないので、受信端を取り替えても頼みを失わない。席が空で `take_down` がすぐ戻る道でも呼ぶ。
- **控えるとき**: 席に `SwitchInFlight` が在り、その区分が `keeps_timers` なら、その席の予約を取り出さない。更新の読み直しは、話している間に頼まれると台詞の終わりまで kanade が切り替えの保留に入る。保留の間に送ると `drop_reason` が捨てるので、頼んだ時点から控える。
- **コピーを待つ間も控える**: 切り替え先のコピーを待つ段（`CopyWait`）では、前の kanade はもう止まっているのに、席と予約の表はまだ在る。`keeps_timers` の答えに依らず控え、止まったゴーストから他ゴースト宛てのイベントを送らない。残すか消すかは、待ちの後の `take_down` が決める。
- **控えを解くとき**: 新しいゴーストが定常に入ると `end_switch` が `SwitchInFlight` を下ろす。切り替えが中止されたときも下りる。次に見たとき、過ぎた 1 回だけの予約は 1 回、繰り返しは過ぎた回をまとめて 1 回送る（要件 6.4・4.4）。
- **他ゴースト宛ても控える**: 控えている席では、自分宛てと他ゴースト宛てのどちらも送らない。`\![reload,shiori]` も kanade から見ると切り替えの待ちだが、要件 2.8・2.9 の「切り替え」には数えず、要件 6.7 に従う。
- **`\![reload,shiori]` を頼んでから切り替えの予約が立つまで**: 台詞の切れ目を待つ間と、`OnDestroy` の返事を待つ間がこれに当たる。`SwitchInFlight` がまだ無く、kanade も定常なので、ふだんどおり送る。控えるのは `SwitchInFlight` が立った後である。
- **更新の後の起動の台詞**: 控えを解いた時点で起動の台詞が流れていれば、`\![timerraise]` の返事が置き換える。時間なしの `\![raise]` と同じ決まり（要件 2.4）に従う。
- **更新の読み直しに失敗したとき**: 切り替え先を起こせなければ `switch_to_default` が `take_down(.., FallBack)` を呼び、数を記録して消す。既定へ戻せないときは席が降りるので、席の消し方が消す。
- **更新したのに読み直しをしなかったとき**: `SwitchInFlight` が立たないので、予約は続く。

```mermaid
stateDiagram-v2
    [*] --> Counting
    Counting --> Held: 残す読み直しを受理
    Held --> Counting: 定常に入った または 中止
    Held --> Empty: 既定へ戻す
    Counting --> Empty: 消す読み直し または 切り替え
    Empty --> Counting: 新しい予約
    Counting --> [*]: 席が降りた または アプリの終わり
    Held --> [*]: 席が降りた または アプリの終わり
```

### 前の回が済むまで

| 宛先 | 札を持つもの | 落ちるとき |
|---|---|---|
| 自分宛て | `KanadeMsg::ScriptRaise`。処理の間は `kanade/actor.rs` の変数 | SHIORI との往復・翻訳・再生の指示を含む 1 通の処理が終わったとき。送れない・受信箱に残ったまま kanade が止まったときも落ちる |
| 他ゴースト宛て | 送り手の席の控え `PendingTag`。失敗のイベントを送った後は、その返事を待つ列 | 全部の宛先の返事が決まり、失敗が無いとき。失敗が在れば、送り手の kanade が失敗のイベントを処理し終えたとき。宛先が無い・送り手の席の控えが捨てられたときも落ちる |

表は見張り `RoundWatch` だけを持つ。繰り返しの時刻が来たときに札がまだ在れば、その回を飛ばして次の時刻へ進める。60 秒返事をしない SHIORI でも、溜まる要求は 1 件である。

失敗のイベントの返事の台本は、送り手が話している間は待ちの列に入る（`kanade/schedule/other_ghost.rs:91-115`）。「処理が終わる」は列に入れるまでを指し、列の台本が流れ終わるまでは待たない。時間なしのタグの失敗のイベントと同じ所で区切る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 自分宛ての受け付け | TimerCue, TimerDesk | `read_timer`・`TimerSend::Own` | 予約してから起こすまで |
| 1.2 | 他ゴースト宛ての受け付け | TimerCue, TimerDesk | `read_timer`・`TimerSend::Other` | 同上 |
| 1.3 | 数え始めは予定の時刻 | TimerCue | `TimerArm::first_due`＝`fire_time`＋時間 | 同上 |
| 1.4 | 着く前に止まれば受け付けない | 既存の配送（着いた合図だけが届く） | `CueSink::emit` | — |
| 1.5 | 台本が終わっても残す | TimerTable | 表はトークを見ない | — |
| 1.6 | 再生を待たせない | TimerCue | 線へ送るだけで戻る | 予約してから起こすまで |
| 1.7 | 綴り・区切り・空の引数 | TimerCue | `as_command_carrier` の列をそのまま使う | — |
| 1.8 | 起動の挨拶の間も受ける | TimerCue, TimerDesk | 据える前の受信端の預かり | — |
| 2.1 | 自分宛ての送り | TimerDesk, KanadeRaise | `KanadeMsg::ScriptRaise` | 予約してから起こすまで |
| 2.2 | 他ゴースト宛ての送り | TimerDesk, OtherSend | `on_send_tracked` | 同上 |
| 2.3 | 置き換えられても送る | KanadeRaise | `RaiseSource::Timer` | — |
| 2.4 | 再生中でも送り、返事で置き換える | KanadeRaise | 既存の返事の道 | — |
| 2.5 | 返事が無ければ止めない | KanadeRaise | 既存の `on_empty_reply` | — |
| 2.6 | 早く送らない・50 ミリ秒以内に調べる | TimerTable, TimerDesk | `take_due`・`wake_at` | UI を起こす道と遅れ |
| 2.7 | 送る順 | TimerTable, TimerDesk | `Shot::due`・`Shot::serial` | 予約してから起こすまで |
| 2.8 | 待ちの間、自分宛てを送らない | KanadeRaise, TimerTable | `drop_reason`・`script_raise_not_steady` | — |
| 2.9 | 待ちの間も他ゴースト宛ては送る | OtherSend | `on_send_tracked` は送り手の状態を見ない | — |
| 3.1 | 上書きと数え直し | TimerTable | `accept`（項目ごと置き換える） | — |
| 3.2 | 取り消し | TimerTable | `TimerRequest::Cancel` | 予約してから起こすまで |
| 3.3 | 取り消しは回数を読まない | TimerCue | `read_timer` の順 | — |
| 3.4 | 相手の無い取り消し | TimerTable, TimerDesk | `Accepted::NothingToCancel` | — |
| 3.5 | 名前の一致 | TimerTable | `TimerKey` の字面の一致 | — |
| 3.6 | 2 つの組 | TimerTable | `TimerKey::group` | — |
| 3.7 | 宛先で分けない | TimerTable | `TimerKey` に宛先を入れない | — |
| 3.8 | 上限なし | TimerTable | 数を見て断らない | — |
| 3.9 | ゴーストごとに分ける | TimerDesk | 席ごとの項目 | — |
| 4.1 | 1 回だけは消す | TimerTable | `take_due` | — |
| 4.2 | 繰り返しは続ける | TimerTable | `take_due` | — |
| 4.3 | 遅れを積まない | TimerTable | 次の時刻は前の予定から決める | — |
| 4.4 | 過ぎた回をまとめる | TimerTable | 今より後の最も早い予定 | 読み直しと予約 |
| 4.5 | 50 ミリ秒の下限 | TimerCue | `MIN_INTERVAL` | — |
| 4.6 | 前の回が済むまで飛ばす | RaiseRound, TimerTable, OtherSend, KanadeRaise | `RoundWatch::in_progress` | 前の回が済むまで |
| 4.7 | スリープの間は数えない | TimerDesk | `dola::now()` | — |
| 5.1 | 回ごとに宛先を引く | OtherSend | `resolve` | — |
| 5.2 | 引き方は同じ | OtherSend | `resolve` | — |
| 5.3 | 失敗のイベント | OtherSend | `finish` | 前の回が済むまで |
| 5.4 | 受け付けでは宛先を見ない | TimerCue, TimerTable | — | — |
| 5.5 | 見つからなくても残す | TimerTable | 送った結果を表へ戻さない | — |
| 6.1 | 終了・切り替えで消す | RestartRule, TimerDesk | `keeps_timers`・`forget`・`clear_for_exit` | 読み直しと予約 |
| 6.2 | ほかの席を変えない | TimerDesk | 席の項目だけを触る | — |
| 6.3 | 更新の後に引き継ぐ | RestartRule | `Restart::Update` | 読み直しと予約 |
| 6.4 | 更新の間は控える | RestartRule, TimerDesk | `is_held` | 読み直しと予約 |
| 6.5 | 更新の失敗で消す | RestartRule | `Restart::FallBack` | 読み直しと予約 |
| 6.6 | ほかの全体の読み直しで消す | RestartRule | `ReloadGhost`・`SameGhost` | 読み直しと予約 |
| 6.7 | 一部の読み直しで残す | RestartRule | `ShioriOnly` | 読み直しと予約 |
| 6.8 | 記憶に書かない | TimerDesk | World の中だけに持つ | — |
| 7.1 | 外から来た台本も受ける | TimerCue | 出どころで断らない | — |
| 7.2 | 安全度を覚える | TimerCue, TimerDesk | `TimerArm::level` | — |
| 7.3 | 返事の安全度を上げない | KanadeRaise | 既存の `EventId::ScriptRaise` と `lowered_by` | — |
| 7.4 | 外からの上書きと取り消し | TimerTable | `TimerKey` に出どころを入れない | — |
| 8.1 | 読めない時間 | TimerCue | `Unreadable` | Error Handling |
| 8.2 | 読めない回数 | TimerCue | `Unreadable` | Error Handling |
| 8.3 | 空の名前 | TimerCue | `Unreadable` | Error Handling |
| 8.4 | 改行と NUL | TimerCue | `validate_notify` | Error Handling |
| 8.5 | 読めなくても前の予約を保つ | TimerCue | 頼みを送らない | — |
| 8.6 | 予約の記録 | TimerDesk | Monitoring の表 | — |
| 8.7 | 消した数の記録 | TimerDesk | `raise_timer_cleared` | — |
| 8.8 | ダイアログを出さない | TimerCue, TimerDesk | `tracing` だけを使う | — |
| 9.1 | 時間なしのタグを変えない | KanadeRaise, OtherSend | `RaiseSource::Talk`・札なしの `on_send` | — |
| 9.2 | 予約が無ければ仕事をしない | TimerDesk | 次の時刻が無ければ `wake_at` を呼ばない | 予約してから起こすまで |
| 9.3 | `check_script` が知っている | LedgerRows | `CANONICAL_ROWS` の 4 行 | — |
| 9.4 | プラグイン宛ては知らない | LedgerRows | 行を足さない | — |
| 9.5 | 台帳の 4 行 | 文書の直し | — | — |
| 9.6 | `areka-tools.md` の例 | 文書の直し | — | — |
| 9.7 | §8 の記録 | 文書の直し | — | 最初に測ること |
| 9.8 | 決定論のテスト | TimerTable, TimerDesk | 時刻を引数で受ける | Testing Strategy |

## Components and Interfaces

| Component | Layer | ファイル | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|---|
| TimerCue | 受け口 | `runtime/timer_raise_cue.rs` | タグを読み、頼みを UI へ送る | 1.1〜1.4, 1.6〜1.8, 3.3, 4.5, 5.4, 7.1, 7.2, 8.1〜8.5 | `TickWaker`（P0） | Service, Event |
| TimerTable | 予約 | `session/raise_timer_table.rs` | 予約を持ち、時刻の来た分を決める | 1.5, 2.6, 2.7, 3.1〜3.8, 4.1〜4.4, 4.6, 5.5, 7.4 | RaiseRound（P0） | State |
| TimerDesk | 予約 | `session/raise_timer.rs` | 線を汲み、送り、片付ける | 2.1, 2.2, 2.6, 2.7, 3.9, 4.7, 6.1〜6.8, 8.6, 8.7, 9.2 | TimerTable（P0）、OtherSend（P0） | Service, State |
| RestartRule | 予約 | `session/raise_timer.rs` | 読み直しの理由を分け、残すか決める | 6.1, 6.3〜6.7 | `SwitchInFlight`・`reload`（P0） | Service |
| RaiseRound | 運行 | `kanade/raise_round.rs` | 1 回が済んだことを、落ちることで知らせる | 4.6 | なし | State |
| KanadeRaise | 運行 | `kanade/msg.rs`・`kanade/schedule/script_raise.rs`・`kanade/actor.rs`・`ghost/script_raise_sink.rs` | 番号を照合しない頼みを受ける | 2.1, 2.3〜2.5, 2.8, 4.6, 7.3, 9.1 | RaiseRound（P0） | Event |
| OtherSend | ゴースト間 | `session/other_ghost_raise.rs`・`session/other_ghost_line.rs` | 札つきで送り、失敗のイベントの処理まで待つ | 2.2, 2.9, 4.6, 5.1〜5.3, 9.1 | RaiseRound（P0） | Service |
| LedgerRows | 担当の表 | `runtime/consumer_ledger.rs` | 4 つの名前の担当を宣言する | 9.3, 9.4 | なし | State |

### 受け口

#### TimerCue `runtime/timer_raise_cue.rs`

```rust
/// 予約の頼み（台本のスレッド → UI）。
pub enum TimerRequest {
    Arm(TimerArm),
    Cancel { key: TimerKey, talk_id: TalkId },
}

/// 上書きと取り消しの相手を決める鍵。
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct TimerKey { pub group: TimerGroup, pub event: String }

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimerGroup { Own, Other }

#[derive(Debug, Clone, PartialEq)]
pub struct TimerArm {
    pub event: String,
    pub send: TimerSend,
    /// 最初に起こす時刻（合図の予定の時刻＋時間）。
    pub first_due: TimePoint,
    pub wait: TimeSpan,
    pub repeat: bool,
    pub level: SecurityLevel,
    pub talk_id: TalkId,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TimerSend {
    Own { method: ShioriMethod, references: Vec<String> },
    Other { verb: OtherGhostVerb, targets: String, references: Arc<[Arc<str>]> },
}

impl TimerArm { pub fn key(&self) -> TimerKey; }

/// タグの名前から種類を引く（4 つのほかは `None`）。
fn tag_of(name: &str) -> Option<TimerTag>;

/// 引数を読む。`Ok` は頼みと、下限に合わせて直した間隔（直さなければ `None`）。
fn read_timer(
    tag: TimerTag, params: &[&str], fire_time: TimePoint, talk: TalkId, level: SecurityLevel,
) -> Result<(TimerRequest, Option<RaisedInterval>), Unreadable>;

pub struct TimerRaiseCueSink { /* 線の送り端・トークの番号・安全度 */ }
impl TimerRaiseCueSink { pub fn new(tx: Sender<TimerRequest>) -> Self; }
```

`read_timer` は次の順に読み、最初に読めなかった理由を返す。

1. **時間**: 前後の空白を落とし、`i64` として読む。`+5000` は 5000 と読む。無い・空・整数でない・負・ミリ秒から長さへ直せない値は読めない。先例の `parse_balloon_timeout`（`runtime/talk_lifecycle.rs:164`）と同じ読み方で、小数は整数でない扱いにする。
2. **イベント名**: 無い・空は読めない。自分宛てでは `validate_notify` で、空白だけと改行・NUL も断る。取り消しのときは Reference を見ない。
3. 時間が 0 なら `Cancel` を返す。回数は読まない。
4. **回数**: 時間と同じ読み方で、0 は繰り返し、1 以上は 1 回だけにする。無い・空・整数でない・負は読めない。
5. **Reference**: 自分宛てでは改行と NUL を断る。
6. **最初の時刻**: 繰り返しで 50 ミリ秒（`MIN_INTERVAL`）より短い時間は 50 ミリ秒に直す。`fire_time.checked_add` が収まらなければ読めない。

- `BootCueSink` を自分で実装し、`Clone` を持たない。`begin_talk` でトークの番号と安全度を受ける。形は `OtherGhostCueSink` と同じである。
- 4 つのほかの名前は読み飛ばす。プラグイン宛ての 2 つも担当しない。
- `\![parallel]` の区間の中に書かれた 4 つのタグは、`\![raise]` と同じに捨てられ、予約にならない。区間で効くタグの一覧（`crates/areka-sakura/src/parallel.rs` の `APPLIED_COMMANDS`）に無いタグは、受け口へ届く前に警告を残して捨てられるので、足すコードは無い。
- 線が閉じていれば `debug!` を残し、再生を続ける。

### 予約

#### TimerTable `session/raise_timer_table.rs`

```rust
#[derive(Default)]
pub(crate) struct TimerTable { entries: HashMap<TimerKey, Entry> }

struct Entry { arm: TimerArm, due: TimePoint, serial: u64, round: Option<RoundWatch> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Accepted { Set { replaced: bool }, Cancelled, NothingToCancel }

/// 時刻の来た 1 回分。
pub(crate) struct Shot {
    pub arm: TimerArm,
    pub due: TimePoint,
    pub serial: u64,
    /// 送るときに渡す札。`None` は前の回が済んでいないので飛ばす回。
    pub round: Option<RaiseRound>,
}

impl TimerTable {
    pub fn accept(&mut self, request: TimerRequest, serial: u64) -> Accepted;
    pub fn take_due(&mut self, now: TimePoint) -> Vec<Shot>;
    pub fn next_due(&self) -> Option<TimePoint>;
    pub fn len(&self) -> usize;
    /// 全部を捨てて数を返す。
    pub fn clear(&mut self) -> usize;
}
```

- **不変条件**: 鍵 1 つに項目は 1 つ。`take_due(now)` の後、残った項目の `due` はどれも `now` より後にある。
- `accept` の `Arm` は項目ごと置き換え、`round` も空にする。新しい予約には前の回が無い。
- `take_due` は `due <= now` の項目を取り出す。1 回だけの予約は消す。繰り返しは `due + 時間 × n` のうち `now` より後で最も早い時刻へ進める。`n` は割り算で求め、過ぎた回数だけ回さない。次の時刻が型に収まらなければ項目を消す。
- 前の回の札がまだ在る繰り返しは、時刻だけを進めて `round: None` を返す。ほかは新しい札を作り、その見張りを項目に残す。
- 返す順は決めない。並べるのは TimerDesk である。

#### TimerDesk と RestartRule `session/raise_timer.rs`

```rust
/// 席ごとの予約（席の表の 1 項目・記憶に書かない）。
#[derive(Default)]
struct RaiseTimers { rx: Option<Receiver<TimerRequest>>, table: TimerTable }

pub(crate) fn hold(world: &mut World, rx: Receiver<TimerRequest>);
/// 預かった受信端を席へ据える。前の表は残す。
pub(crate) fn bind(world: &mut World, seat: GhostSeatId);
pub(crate) fn register(world: &mut World);

/// 系の中身。次に見る時刻を返す（`None` は起こさなくてよい）。
fn fire_due_with(world: &mut World, now: TimePoint) -> Option<TimePoint>;

/// 席の実行系を降ろす理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Restart { Update, ShioriOnly, ReloadGhost, SameGhost, Switch, FallBack }

impl Restart {
    /// 席の切り替えの予約から理由を読む（予約が無ければ `None`）。
    pub(crate) fn of(world: &World, seat: GhostSeatId) -> Option<Restart>;
    /// 予約を残すか。残すか消すかを決めるのはここだけである。
    fn keeps_timers(self) -> bool;
}

/// 古い実行系を降ろした後に呼ぶ。線に残った頼みを受け付けてから、残すか消す。
pub(crate) fn settle_for_restart(world: &mut World, seat: GhostSeatId, restart: Restart);
/// アプリの終わりに、全部の席の予約を消す。
pub(crate) fn clear_for_exit(world: &mut World);
```

- `keeps_timers` は 6 つの値を全部書き、`_` を置かない。値が増えたら、決めるまでコンパイルが通らない。
- `switch_to` は `Restart::of` の答えを `take_down` へ渡す。この関数は予約が在るときだけ先へ進むので、答えは必ず在る。答えが無いときは `Switch` とみなして消す。`switch_to_default` は `FallBack` を直に渡す。切り替え先を起こせなかった直後は段がまだ「迎え入れ（既定）」に変わっていないので、`Restart::of` では見分けられない。
- 受け付けの番号 `serial` は World の 1 つの数え上げから取る。席をまたいで受け付けた順に並べられる。
- 自分宛ては `other_ghost_raise::send_kanade` で `KanadeMsg::ScriptRaise` を送る。送れなければ `warn!` を残す。札も一緒に落ちる。
- 他ゴースト宛ては、`arm` から `OtherGhostSend` を組み、札を添えて `on_send_tracked` へ渡す。
- 控えの判定 `is_held` は、席の段が `CopyWait` か、席の `SwitchInFlight` の区分が `keeps_timers` のときに真になる。
- 席の消し方 `forget` を `GhostSeatForgetters` に登録する。このときには `seat_ghost_name` が空なので、記録のゴースト名は `unseating_ghost_name` から取る。線に残った頼みも受け付けてから数え、記録して捨てる。
- 系は `dola::now()` を 1 度読んで `fire_due_with` を呼び、答えが在れば `TickWaker::new().wake_at(..)` を呼ぶ。

### 運行

#### RaiseRound `kanade/raise_round.rs`

```rust
/// 予約したイベントの 1 回分の札。全部の写しが落ちたら、その回は済んでいる。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RaiseRound(Arc<()>);
/// 札がまだ在るかの見張り。
#[derive(Debug, Clone)]
pub struct RoundWatch(Weak<()>);

impl RaiseRound { pub fn start() -> (RaiseRound, RoundWatch); }
impl RoundWatch { pub fn in_progress(&self) -> bool; }
```

#### KanadeRaise

```rust
/// 台本が名前を書いたイベントの頼みの出どころ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RaiseSource {
    /// 再生中の台本。今のトークの番号と違えば送らない。
    Talk(TalkId),
    /// 時刻の来た予約。番号を照合しない。
    Timer(RaiseRound),
}

pub struct ScriptRaise {
    pub id: String,
    pub references: Vec<String>,
    pub method: ShioriMethod,
    pub source: RaiseSource,
    pub level: SecurityLevel,
}

// kanade/schedule/script_raise.rs
/// 頼みを入力へ写し、予約の札が在れば写しを `held` に残す。
pub(crate) fn input_of(raise: ScriptRaise, held: &mut Option<RaiseRound>) -> Input;
```

- 番号と札を 1 つの欄にまとめたので、「番号も札も無い」「両方在る」という値を作れない。
- 殻は `held` を、1 通を処理する閉包の変数に置く。変数は `drive_translating` が戻って閉包を抜けるときに落ちる。`on_script_raise` は往復の前に終わるので、入力の中の札だけでは済んだ時点を知らせられない。
- 相と保留の判定（`drop_reason`）と名前の検査は、どちらの出どころでも今の順のまま行う。
- 記録の `talk_id` の欄は、`Timer` では載せない。

### ゴースト間

#### OtherSend `session/other_ghost_raise.rs`

```rust
pub(crate) fn on_send(world: &mut World, sender: GhostSeatId, send: OtherGhostSend);
pub(crate) fn on_send_tracked(
    world: &mut World, sender: GhostSeatId, send: OtherGhostSend, round: Option<RaiseRound>,
);
```

- `on_send` は `round: None` で `on_send_tracked` を呼ぶ。時間なしのタグの動きは変わらない。
- `PendingTag` に `round` を足す。`finish` が失敗のイベントを送るとき、`round` が在れば `KanadeMsg::RaiseEvent` の `reply` に返信端を付け、受信端と札を `OtherGhostLink::failing` に置く。`round` が無ければ今と同じく `reply: None` で送る。
- `reply` の有無で kanade の運行は変わらない。返事を 1 回返すことだけが増える（`kanade/actor.rs:263-274`）。
- `finish` は `failing` に足すため、`&World` でなく `&mut World` を受ける。
- `poll` は `failing` も覗き、返事が来たか返信端が落ちていれば、札ごと捨てる。

### 担当の表

`CommandConsumer::TimerRaiseSink` と、`("timerraise", None)`・`("timernotify", None)`・`("timerraiseother", None)`・`("timernotifyother", None)` の 4 行を足す。`check-script-arg-checks` が先に実装されていれば、4 つの名前を、同 spec が `raise` などに決めた「引数を見ない」表に足し、鍵の数を直す。

## Data Models

- 予約の持ち主は席である。席 1 つに `RaiseTimers` 1 つ、その中に鍵ごとの項目が 0 個以上在る。
- 予約の時刻は `dola::now()` の物差しで持つ。この時計はスリープと休止の間に進まない（`crates/dola/src/time/clock.rs:8-14`）。
- どの値も World の中だけに在り、ファイルにもほかのプロセスにも書かない。

## Error Handling

読めないタグは、受け口が `warn!` を 1 件残して捨てる。UI へは何も送らないので、同じ名前の前の予約と再生中の台本は変わらない。

| 読めない理由（`reason` の値） | 条件 |
|---|---|
| `wait_missing`・`wait_not_integer`・`wait_negative`・`wait_out_of_range` | 時間 |
| `repeat_missing`・`repeat_not_integer`・`repeat_negative` | 時間が 1 以上のときの回数。`i64` に収まらない値は `repeat_not_integer` に含める |
| `event_missing`・`event_blank` | イベント名。`event_blank` は自分宛てだけ |
| `control_character` | 自分宛ての名前か Reference の改行・NUL |

| 起きたこと | 続き |
|---|---|
| 自分宛てを送る先の kanade が止まっている | `warn!` を残す。1 回だけの予約は消え、繰り返しは次の時刻へ進む |
| 終了か切り替えの保留の間に自分宛ての時刻が来た | kanade が理由つきの `script_raise_not_steady`（`warn!`）を残して捨てる。予約の扱いは同じ |
| 送る途中で kanade が止まった | 札が落ち、前の回は済んだ扱いになる。予約の表は読み直しの理由に従って片付く |
| 宛先が見つからない・受けられない | 時間なしのタグと同じ失敗のイベントを返す。繰り返しは残る |

### Monitoring

どの記録にも `seat` と `ghost` を付ける。受け口の 3 件（`raise_timer_unreadable`・`raise_timer_interval_raised`・`raise_timer_line_closed`）は席を知らないので、トークの番号を付ける。

| `event` | 水準 | 載せるもの |
|---|---|---|
| `raise_timer_unreadable` | `warn!` | タグの字面・`reason` |
| `raise_timer_interval_raised` | `warn!` | タグの字面・書かれた値・使う値 |
| `raise_timer_line_closed` | `debug!` | トークの番号 |
| `raise_timer_set` | `debug!` | イベント名・時間・繰り返すか・上書きか・今の予約の数 |
| `raise_timer_cancelled`・`raise_timer_cancel_missed` | `debug!` | イベント名・組。取り消した予約の時間と繰り返すか |
| `raise_timer_fired` | `debug!` | イベント名・時間・繰り返すか・予定からの遅れ |
| `raise_timer_skipped` | `debug!` | イベント名・次の時刻 |
| `raise_timer_send_failed` | `warn!` | イベント名 |
| `raise_timer_cleared` | `info!` | 消した数・理由（1 つ以上消したときだけ） |
| `raise_timer_carried` | `info!` | 残した数・理由（1 つ以上残したときだけ） |

## 最初に測ること

1〜7 は SSP で測り、最初のタスクにする。8〜12 は areka を Windows で動かして測るので、系が動いた直後に行う。結果は `research.md` に版と手順を添えて書き、要件の仮定と違えば開発者に報告して決め直す。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | SSP で回数 0 と 1 のイベントの数（仮定 1） | 0 は繰り返し、1 は 1 回だけ | `timer_raise_cue.rs` の `read_timer` の回数の読み方 |
| 2 | SSP で台詞の途中・`\x`・選択肢の待ちの間に時刻が来たとき（仮定 2） | 待たずに送り、返事が今の台本を置き換える | 待つと分かったら **止めて報告する**。直す所は `fire_due_with` の控える条件に「台本を再生中」を足すこと。表と受け口は変わらない |
| 3 | SSP で 1 ミリ秒の繰り返しの間隔と、返事の遅い SHIORI での重なり（仮定 3） | 間隔は 50 ミリ秒前後。重ねて送らない | 間隔は `MIN_INTERVAL`。重ねて送ると分かっても、要求が溜まるので areka は変えず、§8 に差を書く |
| 4a | SSP の更新の後に予約が残るか・その間に来た時刻（仮定 4） | 残る。読み直しの後に 1 回起きる | 残らなければ ukadoc と違うので報告する。消す決めになれば `keeps_timers` の `Update`。まとめず捨てる決めなら `fire_due_with` の控え |
| 4b | SSP の `\![reload,ghost]` の後（仮定 4） | 消える | `keeps_timers` の `ReloadGhost`。残すにすると、読み直しの間の控えも自動で付く |
| 4c | SSP の `\![reload,shiori]` の後（仮定 4） | 残る | `keeps_timers` の `ShioriOnly` |
| 4d | SSP のシェル・バルーン・descript の読み直しの後（仮定 4） | 残る | `session/reload.rs` の列の終わりに、表を空にする呼び出しを 1 つ足す |
| 4e | SSP の起動中のゴーストへの上書きインストールの後（仮定 4） | 消える | `keeps_timers` の `SameGhost` |
| 5 | SSP がスリープの間を数えるか（仮定 5） | 数えない | 数えると分かっても、選択肢の時間切れなどほかの待ちと揃えるので変えず、§8 に差を書く |
| 6 | SSP で同じ名前を別の宛先・別の種類で予約したとき（仮定 7） | 宛先では分けない。自分宛てと他ゴースト宛ては分ける | `TimerKey` の欄（宛先か種類を足す、または組を外す） |
| 7 | SSP で時間に小数・負・空を書いたとき | 予約しない | `read_timer` の時間の読み方と、要件 8.1 |
| 8 | メニューの表示中・ドラッグ中・消灯中の `raise_timer_fired` の遅れ | どれも 50 ミリ秒以下 | 越える場面が在れば報告する。UI スレッドを使わない形にするなら、`fire_due_timers` の自分宛てだけを刻み役（`ghost/ticker.rs`）へ移す。表と読み取りは変わらない |
| 9 | ほかの席の切り替えの間の遅れ | SHIORI を降ろして起こす時間（数百ミリ秒〜数秒） | 8 と同じ |
| 10 | 50 ミリ秒の繰り返しが 1 本在るときの CPU | 予約が無いときとの差が、毎秒 20 回の UI の回転の分に収まる | 報告する。直す候補は `MIN_INTERVAL` |
| 11 | 更新の読み直しに掛かる時間と、その間に来た予約 | 定常に入ってから 1 回だけ起きる | `is_held` の条件か、控えを解く時点 |
| 12 | クローディアの起動の台詞の後の `OnClaudeCodeBootCheck` | 話し終わりから約 5 秒後に 1 回届く | 数え始め（`TimerArm::first_due`） |

骨組みが変わりうるのは 2 と 4 である。2 は控える条件が 1 つ増え、4 は表の行が変わるだけで、部品の分け方はどちらでも変わらない。

## Testing Strategy

時刻は全部引数で渡し、実際の時間を待つテストは書かない。session・areka のテストは Windows でだけ走る。

### Unit Tests

| 置き場 | 確かめること | 要件 |
|---|---|---|
| `raise_timer_table_tests.rs` | 1 ミリ秒前は出ず、ちょうどと後で出る。1 回だけは 1 度で消える | 2.6, 4.1 |
| 同上 | 繰り返しの次の時刻が、送るのが遅れても元の予定の列に載る。3 回分過ぎたら 1 回だけ出て、次は今より後になる | 4.2〜4.4 |
| 同上 | 上書きで全部の値と時刻が変わる。取り消しで消える。相手の無い取り消し。大文字小文字・別の組・別の宛先 | 3.1〜3.7 |
| 同上 | 札が在る間は飛ばし、落ちたら次の時刻に出る。上書きした予約は前の札を引き継がない | 4.6 |
| 同上 | 1,000 件を受け付ける。時刻の端で溢れない | 3.8, 4.4 |
| `timer_raise_cue_tests.rs` | 読めない形の表（理由つき）と、読める形の境目（前後の空白・`+5000`・時間 0 の回数 0/1/空/不正） | 3.3, 8.1〜8.5 |
| 同上 | 4 つのタグの写し。最初の時刻が届いた時でなく `fire_time` から決まる。空の Reference を数える。1〜49 ミリ秒の繰り返しだけが 50 になる | 1.1〜1.3, 1.7, 4.5 |
| 同上 | `begin_talk` の出どころで安全度が決まる。プラグイン宛てと時間なしのタグを拾わない | 7.1, 7.2, 9.4 |
| `script_raise_tests.rs` | `Timer` は、今のトークの番号が違っても送る。保留と定常以外では送らない。`Talk` の期待値は今のまま | 2.3, 2.8, 9.1 |
| `raise_round.rs` の中 | 写しが 1 つでも在れば続いている。全部落ちたら済む | 4.6 |

### Integration Tests

| 置き場 | 確かめること | 要件 |
|---|---|---|
| `raise_timer_tests.rs` | 4 つのタグの予約が、時間なしのタグと同じメッセージ（種類・Reference・安全度）になる | 2.1, 2.2, 7.2 |
| 同上 | 2 体の予約を、時刻の順、同じなら受け付けた順に送る。片方の席の上書きと取り消しが、もう片方に効かない | 2.7, 3.9, 6.2 |
| 同上 | 同じ回に来た取り消しが時刻の到来に勝つ | 3.2 |
| 同上 | 宛先が居ない繰り返しが失敗のイベントを返し、その返事が来るまで次を飛ばす。後から起きた相手には届く | 4.6, 5.1, 5.3〜5.5 |
| 同上 | 返事と次の時刻が同じ回に届いていたとき、返事を先に片付けて次の回を飛ばさない | 4.4, 4.6 |
| 同上 | kanade の受信端を落とすと札が済み、次の時刻にまた送ろうとする | 4.6 |
| 同上 | 予約が無いときと、最後の予約が済んだ後は `fire_due_with` が `None` を返す | 9.2 |
| `raise_timer_restart_tests.rs` | `keeps_timers` の 6 つの値の表と、`Restart::of` の見分け。起動の知らせと、読み直しの窓口の印の両方を持つ予約は `Update` になる | 6.1, 6.3, 6.5〜6.7 |
| 同上 | 更新: 受理の後に来た時刻は送らず、定常の後に 1 回だけ送る。降ろす直前に着いた頼みも残る。中止でも控えが解ける | 6.3, 6.4 |
| 同上 | コピーを待つ段では、自分宛ても他ゴースト宛ても送らない | 2.9, 6.1 |
| 同上 | 定常の間に SHIORI が失敗し、同じ席で既定のゴーストが起きると消える | 6.1 |
| 同上 | 更新に失敗して既定へ戻ると消え、数の記録が 1 件出る | 6.5, 8.7 |
| 同上 | `\![reload,ghost]`・上書き・切り替え・席の終了・アプリの終わりで消え、数の記録が 1 件ずつ出る | 6.1, 6.6, 8.7 |
| 同上 | `\![reload,shiori]` とシェルの読み直しで残る。交代モードで表示を替えても残る | 6.1, 6.7 |
| `kanade/actor_script_raise_tests.rs` | SHIORI の返事を止めている間は札が在り、返事の処理の後に落ちる。GET と NOTIFY の両方 | 4.6 |

### E2E Tests

| 置き場 | 確かめること | 要件 |
|---|---|---|
| `crates/areka-ghost/tests/ghost/script_raise_e2e_test.rs` に足す | 別の台本の再生中に `Timer` の頼みを入れると GET が届き、返事の台本が置き換える。空の返事では止まらない。外からの安全度の返事は外からの台本として流れる | 2.3〜2.5, 7.3 |
| `check_script_judge_tests.rs` | 4 つのタグに `unknown_command` が出ず、プラグイン宛てには出る | 9.3, 9.4 |

クローディアの実機の確かめは「最初に測ること」の 12 で行う。

## Security Considerations

外から来た台本の予約は、受け付けた時の安全度を予約に写し、送るときにその値だけを使う。時刻が来たときの台本の安全度を読む道は作らない。外から来た台本は、ゴースト自身の予約を取り消せるが（要件 7.4）、起こすイベントの安全度を上げることはできない。

## Performance & Scalability

- 予約が無い間に増える仕事は、UI がほかの理由で回ったときに、席ごとの空の線と空の表を 1 回見ることだけである。UI を起こす回数は増えない。
- 1 回に見る量は予約の数に比例する。上限は置かず、受け付けるたびに数を記録する。
- 控えている席に時刻の過ぎた予約が在る間は、控えが解けるまで UI が毎秒 20 回起きる。更新の読み直しが `\x` の待ちで延びると、その間続く。
- 50 ミリ秒の繰り返しが 1 本在ると、UI と kanade が毎秒 20 回起きる。

## 設計の話し合いで決めたこと

2026-12-23 の設計の話し合いで、7 件とも下の決めで承認された。

| # | 問い | 決め |
|---|---|---|
| 1 | 表の置き場。ギャップ分析は `GhostSession` の欄に傾いていた | 席の表の独立した項目にし、`take_down` の引数で消し忘れを防ぐ |
| 2 | 時刻が来た予約を、50 ミリ秒ごとの見回りで見つけるか | 見回りをせず、次の時刻に UI を起こす。要件 2.6 の文も合わせて直した |
| 3 | 要件 4.6 の「失敗のイベントの処理が終わるまで」が、待ちの列に入った返事の台本の再生まで含むか | 含まない。kanade が返事を受けて列に入れるまでとする。居ない相手への短い繰り返しで失敗のイベントに毎回台詞を返すゴーストでは、長い台詞の間に列が伸びる |
| 4 | 更新の読み直しを `boot_event` で見分けてよいか | よい。型の説明が「更新の読み直しだけが `Some`」と約束しており、`SwitchRequest` に欄を足すと約 30 か所が変わる。2026-12-23 に `main` へ入った `network-update-canon-order` の設計も、起動の知らせを持つのは更新の読み直しだけと決めている。同じ設計で `carries_shell_state` も真になるので、`Restart::of` は `boot_event` を先に見る |
| 5 | 同じ回に取り消しと時刻の到来が見つかったとき | 取り消しを先に扱う |
| 6 | 整数の前後の空白と `+` を認めるか | 認める。areka のほかの時間の引数と同じにする |
| 7 | `\![reload,shiori]` の切り替えの待ちの間は、要件 2.8・2.9（切り替えの待ち）と 6.7（読み直しの間は後で 1 回）のどちらに従うか | 6.7 に従い、自分宛ても他ゴースト宛ても控える。要件 2.8・2.9 に、この待ちを切り替えの待ちに数えないと書いた |

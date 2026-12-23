# Design Document: surface-restore-event

## Overview

トークが終わり、バルーンが 1 つも出ていない状態が 15 秒続いたら、`OnSurfaceRestore` を GET で 1 回送る。返った台本は、ほかのイベントの返事と同じに再生する。使うのは、この返事で普段の表情へ戻すゴーストの作者と、その利用者である。

画面の側は、「どのトークのバルーンが、いつ出て、いつ消えたか」「トークがいつ終わったか」「今のサーフェスの番号」「ゴーストの窓が隠れているか」を 1 件の知らせ `StageFacts` にまとめ、変わったときだけ kanade（運行表のクレート `areka-kanade`）へ送る。送るかどうかは kanade が決め、毎秒の `OnSecondChange` が 204 で返った直後に送る。

SSP で測る値（M1〜M8）は、どれもまだ確かめていない。この設計は仮の答えで組み、外れたときに直す所を「測る値と、外れたら直す所」に書く。この文書を書いた環境（Linux）では、ビルドもテストも実行していない。順序の競合も、コードから読み取ったものである。

### Goals

- 待ちの始まりから 15 秒で 1 回送る。遅れは 1 秒まで。
- 知らせがどの順で届いても、送るかどうかの答えが同じになる。
- 測った値が仮の答えと違っても、判断の表の行を直すだけで済む。

### Non-Goals

- areka が自分で既定のサーフェスへ戻すこと。`OnSurfaceChange`。
- バルーンを隠す時点・喋りタイムアウトの既定値・`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の送り方の変更。
- 喋りタイムアウトの本体設定と、パッシブモードを作ること。

## Boundary Commitments

### This Spec Owns

- `OnSurfaceRestore` を送る・送らない・取り消す判断と、その帳簿（`schedule/surface_restore.rs`）。
- 知らせの型 `StageFacts` と、画面の側でそれを作る相（`frame/stage_facts.rs`）。
- `OnSurfaceRestore` の Reference の組み立てと、記録の語 2 つ。
- 文字の層が最後に全消しを当てた時刻の読み口（`TextLayerRuntime::last_clear_all_at`）。
- 席の窓が隠れているかを画面の側から引く口（`SessionHooks::seat_hidden`）。答えは今ある `ghost_swap::is_hidden` が持つ。

### Out of Boundary

- `schedule/balloon_events.rs` と `State.shown`（3 つのイベントの判断）。読みも書きもしない。
- 見えているバルーンの組 `ExecutionStateUpdate::Balloons` と `Status` の値。
- 返事の台本の再生（`steady.rs` の応答の腕）・翻訳・台本の待ち行列。
- 交代モードの順番と、隠れたゴーストの台本を待たせる決まり。
- `currentghost.scope(ID).surface.num` の答え（`currentghost-property-others`）。

### Allowed Dependencies

- 向きは `areka-kanade`（型と判断）→ `areka-runtime`（事実を作る）→ `areka-session`（口の中身）。逆向きの参照は作らない。
- `areka-kanade` の新しい型が使うのは `areka-talk` の `TalkId` と `dola` の `TimePoint` だけ。`areka-seriko` へは依存しない。
- 外部のクレートも、クレートの間の依存も足さない。`Cargo.toml` は変えない。

### Revalidation Triggers

- トークの始まりが `Action::StartTalk` を通らなくなる。
- 台本の先頭に全消しの合図を付ける決まり（`areka-sakura/src/compile.rs:490-498`）か、`TalkLifecycleSignal` の種類が変わる。
- `OnSecondChange` の後に続けて送るイベントが増える（`minute-hour-events`）。
- 切り替えか終了を途中でやめて定常へ戻る道が増える。
- パッシブモードへ入る道ができる。
- 交代モードのほかに、ゴーストの窓を隠す機能ができる。

## Architecture

### 今の作りで守ること

- kanade の判断は純粋関数 `step` が持ち、時計を読まない。時刻は `Tick`（毎秒）と、知らせが運ぶ値だけから得る。
- 殻は 1 つの一括のうち最後の往復の返事だけを入れ直す（`actor.rs` の `execute_batch`）。1 つの一括に GET を 2 本並べない。
- 往復の間、kanade は次のメッセージを読まない。1 つの `Tick` から始まる往復が全部済んでから、マウスや画面の知らせを処理する。
- 画面の側の台帳は、前と違うときだけ送る。変わらないフレームでは何も確保しない（確保を数えるテストが在る）。
- Rust のファイルは 1,000 行まで。`events.rs` は 1,000 行、`actor.rs` は 988 行である。

### 流れ

```mermaid
graph LR
    Life[talk lifecycle signals] --> Vis[balloon visibility state]
    Text[text layer] --> Phase[stage facts phase]
    Vis --> Phase
    Present[emo presenter] --> Phase
    Swap[ghost swap] --> Hook[session hooks] --> Phase
    Phase -->|StageFacts| Ledger[surface restore ledger]
    Start[start talk at step exit] --> Ledger
    Tick[second change 204] --> Judge[surface restore judge]
    Ledger --> Judge
    Judge -->|GET| Shiori[SHIORI]
```

### 決めたこと

| 決めること | 決定 | 理由 |
| --- | --- | --- |
| 知らせの形 | 1 件にまとめ、増分でなく「今の状態」を運ぶ | 1 件が落ちても、次の知らせで正しくなる。別々に送ると、組み合わせの順が増える |
| 知らせの道 | `KanadeMsg::Stage` を新しく作る | `ExecutionStateUpdate` に足すと、`std` だけに依存する決まりの `status.rs` が `TalkId` と `TimePoint` に依存する。新しい道で `actor.rs` に増えるのは 1 行 |
| 待ちの始まりの時刻 | 画面の側が運ぶ「消えた時刻」と「トークの終わりの時刻」の遅い方 | `TalkDone` は時刻を運ばない。`TalkLifecycleSignal::TalkEnded { at }` は止まった瞬間の時刻を既に運んでいる |
| このトークのバルーンか | 文字の層が当てた全消しの時刻が、トークの始まりの時刻以後か | 次の節 |
| 送る所 | `OnSecondChange` が 204 で返った腕 | `OnSecondChange` を 1 秒も休ませない。YAYA の標準の枠は、秒数が一致した 1 秒だけ動く |
| 取り消す所 | `step` の出口 | どのトークも `Action::StartTalk` になってここを通る |
| サーフェスの番号を読む所 | 画面の側 | kanade に依存を足さず、読み元の差し替えも 1 か所で済む |

**「このトークのバルーン」の見分け方**: 前のバルーンが出ている間に表情だけのトークが始まると、始まりの知らせと全消しの合図は別の道で UI へ届く。フレームの途中に届くと、始まりの知らせだけが先に効き、前のバルーンが新しいトークの物に見えるフレームが 1 つできうる。そのまま知らせると要件 2.2 を破る。全消しの合図はトークの最初の合図なので、その発火時刻は `TalkStarted { at }` と必ず同じである。両方を比べれば、時間の幅を仮定せずに見分けられる。追記の台本（`\C`）は全消しを持たず、前のバルーンを引き継ぐので、始まった時点からこのトークの物とする。追記の始まりの取り違えを時刻で防ぐ今の作り（`BalloonVisibilityState::is_unannounced_append`）と同じ考え方である。

### Technology Stack

今ある Rust（2024 edition）のクレート・bevy_ecs・tracing だけを使う。依存と版は変えない。

## 測る値と、外れたら直す所

**M1〜M8 を SSP で測ることが、実装の最初のタスクである**（5.1）。結果は、SSP の版・設定・手順と一緒に、このフォルダの `ssp-measurements.md` へ書く。測れなかった項目は「未確認」と書く（5.4）。違いが見つかったら `requirements.md` の該当の要件と表、この節を直す（5.2）。正典の記述と違うか、2.3 を外すと同じ返事が繰り返されるときは、決める前に開発者へ報告する（5.3）。

測り方の共通: 台本を 1 本返した後は 204 だけを返す検体を使い、`ssp_shiori_log.txt` に出る `OnSurfaceRestore` の時刻と Reference を見る。喋りタイムアウトの設定値も書く。

| 番号 | 測る台本・操作 | 仮の答え | 外れたら直す所 |
| --- | --- | --- | --- |
| M1 | `\![set,balloontimeout,3000]` を付けた台詞 | 消えた 15 秒後 | `wait_start` の `Gone` の行を「`ended_at`＋既定の待ち時間」と「消えた時刻」の遅い方へ替える。既定の待ち時間は M2 の `default_timeout` と同じ欄で運ぶ |
| M2 | 表情だけの台本（`\0\s[5]\e`）と `\e` だけの台本 | 届かない | 下の「M2 が『届く』だったとき」 |
| M3 | 返事に台詞を含める。返事の末尾に `\![raise,…]` を付け、続きが台詞を出す | どちらの返事の後も届かない。続きのトークの後は、ふつうのトークとして届く | 開発者へ報告してから直す。返事の後にも届くなら、`settle` の表の `restore_reply` の行を消す。続きの後に届かないなら、`RestoreLedger` に「返事から続いている」の印を足し、`settle` で `ActiveTalk.origin` が `SCRIPT_RAISE_ORIGIN` の間は引き継ぐ |
| M4 | 読み終えたバルーンと、話の途中のバルーンをダブルクリック | 閉じた 15 秒後 | 届かないなら、`RestoreLedger` に「利用者が閉じた」の印を足して `user_break::on_user_break` で立て、`judge` に「送らない」の行を足す（交代モードの畳みは kanade の中断を通らないので混ざらない）。起点が違うなら `wait_start` の `Gone` の行 |
| M5 | `\![set,balloontimeout,0]` と `-1` を付けた台詞を置いたままにする。バルーンが残るかも見る | 出ている間は届かない | 届くなら、`BalloonTalk` に待ち時間の欄（M2 と同じ）を足し、`wait_start` の `Showing` の行に「待ち時間がなしのとき」を足す。**返事の後もバルーンが残るなら**、返事の再生の決まり（4.1）に関わるので、直す前に開発者へ報告する |
| M6 | `\1\s[-1]` の後と、相方の居ないゴースト | `-1` | `references` の `None` の行。隠れているのと居ないので答えが違うなら、`StageFacts::surfaces` の要素を 3 つの場合を持つ列挙へ替える |
| M7 | 15 秒をまたいでドラッグし続ける。右クリックのメニューを開いたままにする | どちらの間も届く | `StageFacts` に「操作中」の欄を足し、`judge` の「窓が隠れている」の行に並べる。値は、ドラッグは可視性の相の `observe_dragging`、メニューは `seat_hidden` と同じ形の口で `areka_input::hold::is_held` から取る |
| M8 | `OnSecondChange` に毎秒 `200` と空の `Value` を返す | 届かない | `settle` の「再生の開始」の行に「台本が空なら、前のトークの帳簿を残す」を足す。このゴーストには 204 の腕が来ないので、`after_idle_second` の手順 2 と 3 を別の関数に分け、`on_talk_done`（`schedule/mod.rs`）で空の台本のトークが完了したときにも呼ぶ。呼ぶのは `balloon_events::after_talk_done` の後で、一括に往復がまだ無いときだけとする（GET を 2 本並べない）。空の台本は画面の側の事実を変えないので、知らせは直さない |

どの場合も、変わるのは表の行・知らせと帳簿の欄・判断を呼ぶ所までである。`StageFacts` → 帳簿 → `OnSecondChange` の 204 の後に送る、という骨組みは変わらない（M8 が外れたときだけ、呼ぶ所が 1 つ増える）。M5 で「バルーンが残る」と分かった場合だけは、この spec の外の再生に触れうるので、そこで止めて報告する。

### M2 が「届く」だったとき

要件 2.2 を「トークが終わってから、喋りタイムアウトの時間＋15 秒で送る」へ変える。直す所は次の 4 つである。

| 所 | 直し |
| --- | --- |
| `StageFacts` | `default_timeout: TimeSpan` を足す。画面の側が `balloon_visibility::configured_timeout()`（既定 30 秒か環境変数）を入れる |
| `BalloonTalk` | `timeout: Option<TimeSpan>` を足す。値は `balloon_visibility_wait.rs` の `talk_timeout(state.talk_timeout, configured_timeout())`。台本の `\![set,balloontimeout,…]` を反映し、「タイムアウトなし」は `None` になる。`BalloonVisibilityState::talk_view` が一緒に返す |
| `wait_start` | バルーンを出さなかったトーク（`NotShown` と、事実のトークが帳簿と違う場合）の行を、下の式にする |
| `judge` の `no_balloon` の行 | 「タイムアウトなし」のトークのときだけに狭め、理由の語を `no_timeout` にする |

```text
終わり   = 事実が同じトークなら ended_at、違うなら idle_from（終わった後の最初の Tick）
待ち時間 = 事実が同じトークなら timeout、違うなら default_timeout
始まり   = 終わり ＋ 待ち時間。ほかのトークのバルーンが出ている間は始めず、消えていればその時刻との遅い方
```

`\e` だけの台本は合図を 1 つも出さず、画面の側に届かないので、`default_timeout` と `idle_from` を使う。返事のトーク（2.3）は帳簿を作らないので、この直しの後も繰り返さない。

## File Structure Plan

行数は 2026-12-23 の作業木で数えた。

### 新しいファイル

```
crates/areka-kanade/src/
├── stage_facts.rs                       # StageFacts・BalloonTalk・BalloonStage（型と silent_since だけ）
└── schedule/
    ├── surface_restore.rs               # 帳簿・出口の処理・判断・Reference・GET の組み立て・記録
    ├── surface_restore_tests.rs         # 送る時点・Reference・順の入れ替え
    └── surface_restore_cancel_tests.rs  # 取り消し・送らない場面・記録
crates/areka-runtime/src/frame/
├── stage_facts.rs                       # 事実を集め、変わったときだけ送る
└── stage_facts_tests.rs                 # 純関数 track と、送る・見送る
crates/areka/src/runtime_tests/
└── frame_stage_facts_e2e_tests.rs       # 実フレームで、トークの番号とバルーンの出入り（Windows・GPU。
                                         # frame_visibility_integration_tests.rs の子として登録する）
.kiro/specs/surface-restore-event/
├── ssp-measurements.md                  # M1〜M8 の測り
└── real-machine.md                      # クローディアの実機の確かめ
```

`schedule/events_allowed.rs` は、無ければ作る（「ほかの spec との順」）。

### 変えるファイル

| ファイル | 今の行数 → 見込み | 変えること |
| --- | --- | --- |
| `areka-kanade/src/lib.rs` | 127 → 129 | `pub mod stage_facts;` と再公開 |
| `areka-kanade/src/msg.rs` | 740 → 743 | `KanadeMsg::Stage(StageFacts)` |
| `areka-kanade/src/actor.rs` | 988 → 989 | `KanadeMsg::Stage` を `Input::Stage` へ写す 1 行 |
| `areka-kanade/src/schedule/types.rs` | 481 → 487 | `Input::Stage`、`State::restore` |
| `areka-kanade/src/schedule/mod.rs` | 823 → 828 | モジュールの宣言、`route` の 1 行、`step_with` の `balloon_events::settle` の次の 1 行 |
| `areka-kanade/src/schedule/steady.rs` | 935 → 935 | `on_reply` の `Steady{talk: None}` の `NoContent` の腕が `surface_restore::after_idle_second` を呼ぶ（行の置き換え） |
| `areka-kanade/src/schedule/events.rs` | 1,000 → 減る | 許す名前の表を移した後、冒頭の Reference の表に 1 行 |
| `areka-kanade/src/schedule/events_tests.rs` | 762 → 763 | 許す名前の等値の一覧に 1 語 |
| `areka-emo-text/src/actor.rs` | 888 → 898 | 最後に当てた全消しの時刻の欄と `last_clear_all_at` |
| `areka-runtime/src/balloon_visibility.rs` | 580 → 605 | 欄 `talk_appended` と読み口 `talk_view` |
| `areka-runtime/src/balloon_visibility_decision.rs` | 311 → 313 | 始まりの信号の腕で `talk_appended` を入れる |
| `areka-runtime/src/frame/status_report.rs` | 356 → 370 | `report_balloons` が「1 つでも出ているか」を返し、続けて `stage_facts::report` を呼ぶ |
| `areka-runtime/src/frame/wiring.rs` | 451 → 462 | 台帳の欄と `restart_stage_facts` |
| `areka-runtime/src/frame.rs` | 608 → 609 | モジュールの宣言 |
| `areka-runtime/src/session_hooks.rs` | 82 → 85 | 口 `seat_hidden` と `NO_BODY` の値 |
| `areka-session/src/hooks.rs` | 147 → 148 | `seat_hidden: crate::ghost_swap::is_hidden` |
| `areka-session/src/ghost_session_runtime.rs` | 218 → 222 | SHIORI だけの読み直しで、古い実行系を降ろした後・`boot_runtime` の前に `restart_stage_facts` を呼ぶ（後に呼ぶと、新しい kanade の最初のトークまで見送ってしまう） |
| `areka-runtime/src/spine.rs` | 362 → 363 | 偽の SHIORI が、台本に無い `OnSurfaceRestore` へ `OnBalloonTimeout` と同じに 204 で答える |
| `areka/src/runtime_tests/spine_conformance_judge.rs` | — | 照合の例外の説明に `OnSurfaceRestore` を足す |
| `areka/src/runtime_tests/` の 3 本（`frame/status_report_tests.rs`・`frame_visibility_integration_tests.rs`・`frame_balloon_timeout_notice_e2e_tests.rs`） | — | ほかの知らせで失敗にする `match` に、`KanadeMsg::Stage` を読み捨てる腕を足す。主張は変えない |
| 網羅台帳・`briefing.md`・`report/`・`doc/COMPAT_ARCHITECTURE.md` §8 | — | 「文書」の節 |

## System Flows

### 送るまで

```mermaid
sequenceDiagram
    participant UI as stage facts phase
    participant K as kanade
    participant S as SHIORI
    K->>K: StartTalk N, new watch N
    UI->>K: N Showing
    UI->>K: N Showing, ended at t1
    K->>K: TalkDone N
    UI->>K: N Gone at t2, ended at t1
    loop every second
        K->>S: GET OnSecondChange
        S-->>K: 204
        K->>K: judge with start max of t1 and t2
    end
    K->>S: GET OnSurfaceRestore
    S-->>K: script
    K->>K: StartTalk R, no watch because restore reply
```

### 帳簿の状態

```mermaid
stateDiagram-v2
    [*] --> NoWatch
    NoWatch --> Playing: start talk
    Playing --> Playing: next talk replaces
    Playing --> Over: no current talk
    Over --> Waiting: facts say Gone and ended
    Waiting --> Over: balloon shown again
    Waiting --> NoWatch: sent
    Waiting --> Playing: next talk, log cancelled
    Waiting --> NoWatch: close change reload, log cancelled
    Over --> NoWatch: 15 seconds without balloon, log
    Over --> Playing: next talk
    Playing --> NoWatch: close or change
```

`Waiting` は状態として覚えない。毎回、最後に届いた `StageFacts` から求める。このため、`TalkDone` と画面の知らせがどの順で届いても同じ答えになる。

### 知らせの順と答え

`D`＝`TalkDone(N)`、`出`＝「N・出ている」、`終`＝「N の終わりの時刻」、`消`＝「N・消えた」、`次`＝次のトークの開始。

| 届く順 | 答え |
| --- | --- |
| 出 → 終 → D → 消（時間切れ） | 消えた時刻から数える（1.2） |
| 出 → 消 → 終 → D（台本が途中で消した） | 終わりの時刻から数える（1.4） |
| 出 → 消 → D → 終、出 → 消 → 終 → D（利用者が途中で閉じた） | 止まった時刻から数える（1.3）。閉じた操作との差は、中断が台本のスレッドに届くまでの分だけ |
| D → 出 → 終 → 消（一瞬で終わる台本） | 1 行目と同じ。`D` の時点では何も決めない |
| D だけ・N の知らせが来ない（合図の無い台本・交代モードで捨てられた台本） | 送らない（2.2） |
| D → 「N・出していない」→ 前のバルーンはこのフレームで消える | 送らない（2.2） |
| D → 「前の M・消えた」（`\e` だけの台本の後） | 帳簿は N、事実は M なので送らない（2.2） |
| … → 消 → 次 | 取り消す（2.1） |
| 次 → 消（前のトークの遅れた知らせ） | 帳簿は次のトークなので、効かない |
| 時間切れの知らせ → `OnBalloonTimeout` の返事のトーク → 消 | 同上。返事のトークが始まった時点で `next_talk_started` を 1 回記録する |

### 往復の間に起きること

- `OnSecondChange` の往復の間に届いたクリックは、受信箱で待つ。同じ `Tick` で `OnSurfaceRestore` を送ると決めれば、先に送る。返った台本のトークが始まり、その後でクリックの返事が、今の決まりどおりそのトークを置き換える。クリックの後に `OnSurfaceRestore` の返事が割り込むことは無い。
- `OnSecondChange` が台本を返したら、そのトークが待ちを取り消す。`OnSurfaceRestore` は送らない。
- `OnSurfaceRestore` を送った時点で帳簿は空になる。204・エラー応答・往復の失敗のどれでも送り直さない（4.2）。

## Requirements Traceability

| 要件 | 実現する所 |
| --- | --- |
| 1.1 | `after_idle_second`・`judge`（`RESTORE_WAIT`・`DUE_SLACK`） |
| 1.2, 1.3, 1.4 | `BalloonTalk::silent_since`・`track` |
| 1.5 | `wait_start` の `Showing` の行 |
| 1.6 | 送ると帳簿を空にする |
| 1.7 | `settle` が出口で `Action::StartTalk` を全部拾う |
| 2.1 | `settle` の「再生の開始」の行 |
| 2.2 | `track` の `NotShown`・`judge` の `no_balloon` の行 |
| 2.3 | `settle` の `restore_reply` の行 |
| 2.4 | `halt_reason`。シェルとバルーンの切り替えは当たらない。Reference は最後に届いた `StageFacts` から作る |
| 2.5 | 足すコードなし。`Tick` は画面の操作で止まらない |
| 2.6, 2.7 | `StageFacts::hidden`・`SessionHooks::seat_hidden`・`judge` の「窓が隠れている」の行 |
| 2.8 | `after_idle_second` の目印 |
| 3.1, 3.2, 3.3 | `StageFacts::surfaces`・`references` |
| 4.1 | `steady.rs` の今の応答の腕。`value_replaces_active_talk` に足さない |
| 4.2 | 送ると帳簿を空にする。エラー応答は殻が 204 に写す（`actor.rs` の `round_trip_folding`） |
| 4.3, 4.4, 4.5 | 「記録」の表 |
| 5.1, 5.2, 5.3, 5.4 | 「測る値と、外れたら直す所」・最初のタスク |
| 6.1, 6.2, 6.3 | Testing Strategy |
| 6.4, 6.5 | 「文書」 |

## Components and Interfaces

| Component | 層 | 役割 | 要件 | 主な依存 | Contracts |
| --- | --- | --- | --- | --- | --- |
| `StageFacts` | kanade の型 | 画面の事実 1 件 | 1.2–1.5, 2.2, 2.6, 3.1–3.3 | `TalkId`・`TimePoint`（P0） | Event |
| `surface_restore` | kanade の運行表 | 帳簿・判断・送出・記録 | 1.1–1.7, 2.1–2.8, 3.1–3.3, 4.2–4.5 | `StageFacts`・`step` の出口（P0） | Service, State |
| `frame::stage_facts` | 画面の側 | 事実を作って送る | 1.2–1.5, 2.2, 2.6, 2.7, 3.1–3.3 | `BalloonVisibilityState`・`TextLayerRuntime`・`EmoPresenter`（P0） | Event, State |
| 読み口 3 つ | 文字の層・可視性・口の束 | 全消しの時刻・今のトーク・隠れているか | 2.2, 2.6 | — | Service |

### kanade

#### StageFacts

```rust
/// 画面の側から届く、今の舞台の事実（増分でなく今の状態）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct StageFacts {
    /// 最後に画面へ触れたトークと、そのバルーン。まだ無ければ None。
    pub talk: Option<BalloonTalk>,
    /// スコープ 0 と 1 の今のサーフェス。隠れている・まだ出ていない・スコープが無いは None。
    pub surfaces: [Option<u32>; 2],
    /// 交代モードで、ゴーストの窓が隠れているか。
    pub hidden: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BalloonTalk {
    pub talk_id: TalkId,
    pub balloon: BalloonStage,
    /// トークが止まった時刻。続いている間は None。
    pub ended_at: Option<TimePoint>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BalloonStage {
    /// このトークは、まだバルーンを出していない。
    NotShown,
    Showing,
    /// 出した後で、1 つも出ていない状態になった。
    Gone { at: TimePoint },
}

impl BalloonTalk {
    /// トークが終わっていて、出したバルーンが全部消えた時刻。
    pub fn silent_since(&self) -> Option<TimePoint>;
}
```

- `silent_since` は、`Gone { at }` で `ended_at` があるときだけ、2 つの遅い方を返す。
- 送り手は画面の側の 1 か所だけ。欄のどれかが変わったフレームで 1 件送る。順は受信箱の順で、`BalloonTimeout` と `ExecutionState` との前後には頼らない。
- 時刻の軸は `Tick` と同じ `dola::now` である。

#### surface_restore

| Field | Detail |
| --- | --- |
| Intent | 送るかどうかを決め、送り、理由を残す |
| Requirements | 1.1–1.7, 2.1–2.8, 3.1–3.3, 4.2–4.5 |

```rust
const RESTORE_WAIT: TimeSpan = TimeSpan::from_millis(15_000);
const DUE_SLACK: TimeSpan = TimeSpan::from_millis(100);

/// State::restore。ゴーストごとに新品。
#[derive(Default)]
pub(crate) struct RestoreLedger {
    facts: StageFacts,
    watch: Option<Watch>,
    /// 直前の答えが no_balloon だったか（続く分の記録を debug! に下げる）。
    last_no_balloon: bool,
}

struct Watch {
    talk_id: TalkId,
    /// 再生中のトークが無い状態で step を出たか。
    over: bool,
    /// 終わった後の最初の Tick の時刻。
    idle_from: Option<TimePoint>,
}

enum Verdict {
    /// まだ決まらない（出ている・待っている・窓が隠れている）。
    Pending,
    /// バルーンを出さなかったと決めた。
    NoBalloon,
    Due { start: TimePoint },
}

pub(super) fn on_stage(state: State, facts: StageFacts) -> (State, Vec<Action>);
pub(super) fn settle(state: &mut State, actions: &[Action]);
pub(super) fn after_idle_second(state: State, origin: &'static str) -> (State, Vec<Action>);
fn wait_start(watch: &Watch, facts: &StageFacts) -> Option<TimePoint>;
fn judge(watch: &Watch, facts: &StageFacts, now: TimePoint) -> Verdict;
fn halt_reason(state: &State, actions: &[Action]) -> Option<&'static str>;
fn references(facts: &StageFacts) -> Vec<String>;
```

- **`on_stage`**: 事実を写すだけで、行動を返さない。どの相でも受ける。
- **`wait_start`**: 事実のトークが帳簿と同じなら `BalloonTalk::silent_since` の答え。違えば `None`。
- **`references`**: スコープ 0 と 1 の番号を 10 進で並べる。`None` は `-1`。GET は `EventId::Static("OnSurfaceRestore")` で、このファイルの中で組み立てる。

**`settle`**（`step` の出口で 1 回・上から順に全部見る）

| 順 | 条件 | すること |
| --- | --- | --- |
| 1 | 帳簿があり、再生中のトークが無い | `over` を立てる |
| 2 | 帳簿があり、`halt_reason` が理由を返す | 記録して（下の「閉じるときの記録」）帳簿を空にする |
| 3 | 一括に `Action::StartTalk` がある | 前の帳簿があれば `next_talk_started` で閉じ、新しいトークの帳簿を作る |
| 4 | 3 のトークが `ActiveTalk.origin == "OnSurfaceRestore"` | `restore_reply` を記録し、帳簿を作らない |

- 閉じるときの記録: `over` でなければ（再生中に置き換えられた）書かない。`over` で、事実のトークが帳簿と違うか `NotShown` なら `no_balloon` を書く。それ以外は渡された理由を書く。`Showing` のままでも `ended_at` が無くても書くのは、`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の返事が次のトークを始める時点では、「消えた」の知らせがまだ受信箱に在るためである（時間切れの知らせは `StageFacts` より先に送られ、kanade は返事の再生の開始まで続けて処理する）。読みかけのバルーンが出ている間に次のトークが始まったときも同じ理由が残るが、そのトークの分を送らないと決めたことに変わりはない。
- 台本が名前を書いた `\![raise,OnSurfaceRestore]`・MCP の `raise_event`・ほかのゴーストからのイベントは、`origin` が別の固定の語になる（`actor.rs:544-560`）ので 4 に当たらない（2.3）。
- 翻訳を待つ間は `StartTalk` が一括に無い。翻訳の結果は同じメッセージの処理の中で戻るので、間に `Tick` は入らない。

**`halt_reason`**（上から最初に当たったもの）

| 条件 | 理由 |
| --- | --- |
| 切り替えの相で、再生中のトークが帳簿のトークと同じ（送り出しの台詞そのもの） | なし（帳簿を残す） |
| `pending_close` がある、または相が `ClosePending`・`CloseTalkWait` | `close_started` |
| `pending_change` か `State::change` がある、または切り替えの 4 つの相 | `change_started` |
| 相が `Unloading`・`Stopped` | `unloading` |
| 一括に `OnDestroy` の NOTIFY がある（SHIORI だけの読み直しの始まり） | `reload_started` |

- 起動の相は当たらない。起動の挨拶の帳簿は残る（1.7）。
- ゴーストの読み直しは切り替えとして始まるので、`change_started` になる。
- `pending_close`・`pending_change` は、今の台詞の終わりを待つ終了と切り替えである。控えた時点で帳簿を空にするので、台詞が終わっても送らない（2.4）。
- シェルとバルーンだけの切り替えは、どの行にも当たらない。待ちは続く。
- **切り替えを利用者が中止した後**: 前のトークの待ちは、切り替えが始まった時点で消えている。送り出しの台詞は画面に出たトークなので、帳簿を残し、定常へ戻った後はふつうのトークとして扱う。利用者がバルーンを閉じて止めたのだから、その 15 秒後に送る（1.3）。中止した後に別れの表情のまま残らない。

**`after_idle_second`**（定常で話していないときに 204 が返った腕）

1. `origin` が `OnSecondChange` でない、`last_now` か帳簿が無い → 何もしない。
2. `idle_from` が空なら `last_now` を入れる。
3. `judge` の答えで分ける。`Pending` は何もしない。`NoBalloon` は記録して帳簿を空にする。`Due` は、帳簿を空にし、送った記録を残し、GET を 1 本返す。

`Due` で送る直前に、`steady.rs:117-119` と同じ形の目印（SEAM）を置く: パッシブモードへ入る道ができたら、ここで `not_sent`（`passive`）を記録して帳簿を空にし、送らない。帳簿が空になるので、モードを抜けた後にも送り直さない（2.8）。

**`judge`**（上から最初に当たったもの。`now` は `last_now`）

| 条件 | 答え |
| --- | --- |
| 事実のトークが帳簿と違う、または `NotShown` で、`now` が `idle_from + RESTORE_WAIT` 以後 | `NoBalloon` |
| 同上で、まだ 15 秒たっていない | `Pending` |
| `Showing`、または `ended_at` が無い | `Pending` |
| `now + DUE_SLACK` が `start + RESTORE_WAIT` より前 | `Pending` |
| 窓が隠れている | `Pending`（帳簿を残し、また出た後の最初の秒で送る） |
| 上のどれでもない | `Due` |

**時刻の誤差**: `Tick` は秒の境目を過ぎてから届く。揺れを足すと、境目で比べるだけでは遅れが 1 秒を少し超える。`DUE_SLACK` を引くので、揺れと往復を除いた遅れは 0.9 秒までになり、合わせて 0.1 秒まで 1.1 を守れる。代わりに、最大 0.1 秒早く送りうる。kanade が長く止まって `Tick` が飛んだときは、この上限を守れない。

**待ちの間にバルーンがまた出たとき**: 事実が `Showing` に戻り、待ちも消える。次に消えた時刻から数え直す。シェルの差し替えなどでバルーンが一瞬だけ消えて見えても、出ているバルーンの上で送ることは無い（1.5）。

**記録**（`target: "kanade"`・`info!`）

| `event` | 欄 | 出す時 |
| --- | --- | --- |
| `surface_restore_sent` | `talk_id`・`reference0`・`reference1`・`waited` | 送るとき 1 回（4.3） |
| `surface_restore_not_sent` | `talk_id`・`reason`・`phase` | 1 本のトークにつき高々 1 回（4.4）。`no_balloon` が続くときは、2 本目からを `debug!` で書く |

`reason` は `next_talk_started`・`close_started`・`change_started`・`unloading`・`reload_started`・`no_balloon`・`restore_reply` の 7 つ。`passive` は 2.8 のために空けておく。`no_balloon` は、トークの終わりの時点では決められない（一瞬で終わる台本では、文字が出る前に `TalkDone` が届く）ので、次のトークが始まったときか、15 秒たったときの早い方で書く。待っている間は何も書かない（4.5）。毎秒台本を返すゴーストでは `no_balloon` が毎秒 1 回起きるので、直前の答えも `no_balloon` だったときは `debug!` に下げる（`RestoreLedger::last_no_balloon` で覚え、ほかの答えが出たら下ろす）。

### 画面の側

#### frame::stage_facts

| Field | Detail |
| --- | --- |
| Intent | そのフレームの最後の姿から `StageFacts` を作り、前と違えば送る |
| Requirements | 1.2–1.5, 2.2, 2.6, 2.7, 3.1–3.3 |

```rust
#[derive(Default)]
pub struct StageFactsLedger {
    talk: Option<TrackedTalk>,
    last_sent: Option<StageFacts>,
    /// これ以前に始まったトークは、新しい kanade へ持ち越さない。
    skip_until: Option<TimePoint>,
}

struct TrackedTalk {
    started_at: TimePoint,
    owned: bool,
    fact: BalloonTalk,
}

fn track(
    prev: Option<TrackedTalk>,
    view: Option<TalkView>,
    head_at: Option<TimePoint>,
    showing: bool,
    now: TimePoint,
) -> Option<TrackedTalk>;
```

**`track`**

| 順 | 条件 | すること |
| --- | --- | --- |
| 1 | `view` が無い（まだ何も再生していない・番号が無い） | `None` |
| 2 | 始まりの時刻か番号が前と違う | `NotShown`・`owned = false` から始める |
| 3 | `view.appended`、または `head_at >= view.started_at` | `owned` を立てる（1 度立てたら下ろさない） |
| 4 | `owned` で `showing` | `Showing` |
| 5 | 前が `Showing` で、`showing` でない | `Gone { at: now }` |
| 6 | それ以外 | 前のまま |
| 7 | いつも | `ended_at` に `view.ended_at` を写す |

- `showing` は、見えているバルーンの組が空でないこと。組は `report_balloons` が作った物をそのまま使うので、シェルの中の箱・`\b[-1]`・時間切れ・利用者の中断・交代モードの畳みが、今と同じに反映される。
- 番号だけでなく始まりの時刻でも見分けるのは、SHIORI だけの読み直しの後に番号が 1 から振り直されるためである。
- `hidden` は `SessionHooks::seat_hidden`、`surfaces` は `current_surface_id(shell_target(0・1))` から取る（`ShownSurfaces` が在るときは「ほかの spec との順」）。
- 呼ぶ所は `report_scopes` の最後、文字の層を借りている間である。借りられないフレーム・`FrameTime` の無い World では作らず、次のフレームへ回す。
- 置き場にゴーストが無いフレームは、`last_sent` を変えずに見送る。受け手が消えていたら `error!(stage_facts_send_failed)` を 1 回出し、`last_sent` を進める。送れたら `debug!(stage_facts_reported)`。
- 交代の瞬間は、窓を隠してからフレームの終わりまで、kanade はまだ隠れたと知らない。この間に送っても、返った台本は交代モードの門が待たせるので、隠れた窓は動かない。

**SHIORI だけの読み直し**: `RuntimeWiring` は残り、kanade だけが新しくなる。`restart_stage_facts` は `last_sent` と `talk` を空にし、古い kanade と台本のスレッドを降ろした後の `dola::now()` を `skip_until` に入れる。古いトークの始まりの知らせが受信端に残っていても、必ずこの時刻より前になる。`skip_until` 以前に始まったトークは `view` が無いのと同じに扱う。新しい kanade は次のフレームでサーフェスと隠れているかを受け取り、前の kanade のトークを自分のトークと取り違えない。ゴーストの切り替えでは `RuntimeWiring` ごと新しくなる。

#### 読み口

```rust
// areka-emo-text: TextLayerRuntime
/// 最後に当てた全消しの合図の発火時刻（1 度も無ければ None）。
pub fn last_clear_all_at(&self) -> Option<TimePoint>;

// areka-runtime: BalloonVisibilityState
pub(crate) struct TalkView {
    pub talk_id: TalkId,
    pub started_at: TimePoint,
    pub appended: bool,
    pub ended_at: Option<TimePoint>,
}
pub(crate) fn talk_view(&self) -> Option<TalkView>;

// areka-runtime: SessionHooks（NO_BODY の値は偽）
/// 交代モードで、席の窓を隠しているか。
pub seat_hidden: fn(&World, GhostSeatId) -> bool,
```

全消しの時刻は `apply_cue` の `CueCommand::ClearAll` の腕で入れる。空回しの写しと等値を比べる `TextLayerState` には置かない。

## ほかの spec との順

最初のタスクで、下の「在るか」を見て行を選ぶ。

| 相手 | 在るとき | 無いとき |
| --- | --- | --- |
| `key-press-event`（`events_allowed.rs`） | 末尾に URL と `"OnSurfaceRestore"` の 2 行を足す | `key-press-event/design.md` の「許す名前の表」のとおりに表を移してから 2 行を足す。後に着地する側は、移す作業を省く |
| `shiori-capability-notify` | 許す名前の表が `events.rs` に残っているので、上の「無いとき」を行う。足された `capability` の行も一緒に移す | 後に着地する側は、`events_allowed.rs` の末尾に足す。表を移した後は `baseware_version` を外す必要が無いが、外しても困らない |
| `currentghost-property-others`（`ShownSurfaces`） | `SessionHooks::seriko_sink` で席の `SerikoSink` を引き、`shown_surfaces().surface(0・1)` を読む | `current_surface_id` を読む。向こうが着地するときに、`frame/stage_facts.rs` の読み元を差し替える。この spec の実装の PR で、向こうの `design.md` の「`surface-restore-event`」の行にそう書き足す |
| `minute-hour-events` | 向こうの設計（2026-12-23 の時点で `main` へ入る前の下書き）では、時報 → 分 → 秒の順に、前の返事を受けてから次を送る。`OnSecondChange` は必ず最後なので、その 204 の腕から呼ぶこの設計のままで「どれも台本を返さなかったときだけ、最後に送る」になる。時報か分が台本を返した刻みの `OnSecondChange` は NOTIFY で届くので、この腕は通らない | 同じ腕から呼ぶ。向こうが後に着地しても、呼ぶ所は動かさない。**申し送りは要らない** |
| `sakura-time-critical`・`ondestroy-on-exit` | ぶつからない。出口の処理は `balloon_events::settle` の次に置き、`StartTalk` を読むだけである。終了の `OnDestroy` は降ろす相で出るので `unloading` が先に当たる | 同左 |

URL は、網羅台帳の検査が証拠として拾う形（`// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnSurfaceRestore:1`）で書く。

**2 つの読み元の違い**: 幅か高さが 0 の描けない面では、`current_surface_id` は `None`、`ShownSurfaces` は番号を返す。要件が揃える相手は `surface.num` なので、答えは番号の方とする。`ShownSurfaces` が無い間だけは `-1` になり、その間の違いを §8 に書く。無い番号を `\s` で指したときは、どちらも前の番号のままである（`presenter/show.rs` は合成の失敗で表示も番号も変えない）。

## Error Handling

| 起きること | 扱い |
| --- | --- |
| SHIORI がエラー応答を返す | 殻が `warn!(shiori_error_response)` を出し、204 と同じに扱う。送り直さない |
| 往復そのものが失敗する | 今のほかの GET と同じに終了系列へ進む |
| 画面の知らせが 1 件も届かない | 帳簿と事実のトークが一致しないので送らず、`no_balloon` を記録する |
| トークの終わりの知らせが届かない | 送らない。バルーンの時間切れも同じ信号に頼っており、今もバルーンが残る場面である |

## Testing Strategy

どのテストも時刻を注入し、実際の時間を待たない（6.1）。`surface_restore_*` は最上位の `step` へ入力を順に入れ、`Tick` と 204 の応答で秒を進める。

**`surface_restore_tests.rs`**

1. 時間切れ・`\b[-1]`・利用者の中断（途中と読み終えた後）の 4 つで、待ちの始まりから 14.8 秒の `Tick` では送らず、15 秒を過ぎた最初の `Tick` で 1 回だけ送る。その後 60 秒進めても 2 回目が無い（1.1–1.4, 1.6）。
2. 始まりの時刻を 1 秒の中で 0.1 秒ずつずらし、`Tick` に 0〜100 ミリ秒の揺れを足しても、送る時刻が 14.9〜16.0 秒に収まる（1.1）。
3. 「知らせの順と答え」の表の順を全部入れ、同じ始まりの組では送る `Tick` が同じになる（1.2–1.4, 2.2）。
4. `Showing` のまま 10 分進めても送らない。消えて、出て、また消えたら、最後に消えた時刻から数える（1.5）。
5. 起動の挨拶と、`SstpSend` の台本の後に送る（1.7）。
6. Reference が `["0","10"]`、`None` が `-1`、待ちの間に番号が変われば送る時点の番号になる（3.1–3.3, 2.4）。
7. 返事の台本が再生され、204 とエラー応答では何も始まらず、送り直さない（4.1, 4.2）。
8. 1 つの一括に GET が 1 本だけで、`OnSecondChange` が毎秒 1 回ずつ欠けずに出る。送った ID が `is_allowed_event_id` を満たす。

**`surface_restore_cancel_tests.rs`**

1. 待つ間に、表情だけ・空・`\e` だけの台本が始まると送らず、`next_talk_started` が 1 回（2.1, 4.4）。
2. バルーンを出さないトークの後は送らず、次のトークか 15 秒で `no_balloon` が 1 回。前のトークの「消えた」が後から届いても送らない（2.2）。
3. 台詞を含む `OnSurfaceRestore` の返事の後に送らず、`restore_reply` が 1 回。`\![raise,OnSurfaceRestore]` と `SstpNotify` の返事の後は送る。返事から `\![raise]` で続いたトークの後も送る（2.3）。
4. 終了・切り替え・`OnDestroy` の印の 3 つで、待っている間に始まれば理由が 1 回残る。再生中に控えた終了と切り替えでは、台詞が終わっても送らない（2.4）。
5. 送り出しの台詞を中断して定常へ戻ると、その 15 秒後に送る。切り替えの前のトークの分は送らない（1.3, 2.4）。
6. `hidden` の間は 15 秒を過ぎても送らず、`false` になった次の `Tick` で 1 回送る。隠れている間に次のトークが始まれば送らない（2.6, 2.7, 2.1）。
7. 待つ 15 秒の間、記録が 0 行（4.5）。送った記録が 1 行で、番号を持つ（4.3）。
8. `Showing` のまま `BalloonTimeout` が届き、返事の台本が始まると、送らずに `next_talk_started` が 1 回。`OnBalloonBreak` の返事でも同じ（2.1, 4.4）。
9. 空の台本が毎秒返ると、`no_balloon` の `info!` は最初の 1 回だけで、続きは `debug!` になる（4.4）。

**`stage_facts_tests.rs`**: `track` の表の各行。前のバルーンが残るフレームで始まりの知らせだけが届いた場合に `Showing` にならない（2.2）。追記は始まりから `Showing`。同じ番号で始まりの時刻が違えば作り直す。`restart_stage_facts` の後は前のトークを載せず、サーフェスと隠れているかを送り直す。同じ事実を 2 回送らない。`hidden` と番号だけの変化で送る。

**`areka-emo-text`**: `ClearAll` で時刻が進み、`Clear` と追記では進まない。**`areka-session`**: `seat_hidden` が、交代モードの隠れた席で真、門の無い席と表示中の席で偽。

**実フレーム（Windows・GPU）**: 台詞のバルーンが出ている間に表情だけのトークを流し、`NotShown` のまま終わる。シェルの中の箱・交代の畳みで `Gone` になる。変わらないフレームで確保が増えない。

**変えないことの確かめ**（6.2）: `balloon_events_*_tests.rs` の 5 本と、`areka-runtime` の `balloon_visibility_*` のテストを、中身を変えずに通す。バルーンが時間切れで隠れる時刻を固定する今の通しのテストも、知らせを読み捨てる腕のほかは変えない。

**実機**（6.3）: クローディアを動かし、怒った顔で話し終えた後に普段の表情へ戻ること、30 分で同じトークの分が 2 回届かないことを、記録と一緒に `real-machine.md` へ残す。交代モードで隠して戻す場面も見る。

毎秒の判断は値を比べるだけで、毎フレームの相も `Copy` の値を 1 回比べるだけである。性能の目標は別に置かない。

## 文書

- **網羅台帳**: `shiori.toml` の `OnSurfaceRestore` の行を、実装済みの状態・担当・根拠（URL のある行）に直す。`owner` と、`roadmap-draft.md` の `owner_count` は、実装を始めるときに登記する。`briefing.md` の実装済みと未対応の件数を直し、`report`・`report-summary`・`check` の後に `cargo test -p ukadoc-survey --test consistency` を通す（6.4）。
- **`doc/COMPAT_ARCHITECTURE.md` §8**: M1〜M8 の決めと測った値（未確認ならそう書く）、交代モードで隠れている間の扱い、中止した切り替えの後、描けない面の番号、最大 0.1 秒早く送ること、パッシブモードが無いことを書く。喋りタイムアウトの既定値の行（188 行目）が `OnSurfaceRestore` に触れているので、合わせて直す（6.5）。

## タスクの順

1. M1〜M8 を SSP で測る。「ほかの spec との順」の「在るか」を見て、網羅台帳の `owner` と `owner_count` を登記する。
2. 許す名前の表・`StageFacts`・`KanadeMsg::Stage`。
3. `surface_restore.rs` とテスト。
4. 読み口 3 つ・`frame/stage_facts.rs`・読み直しの送り直し・今のテストの `match` の腕。2 と 3 が決まれば 3 と並べて進められる。
5. 偽の SHIORI・実フレームのテスト。
6. 実機・台帳・§8・相手の spec への書き足し。

規模は M（`brief.md` の見立ては S）。測りと実機の時間は含めていない。

## 設計の議論で決まったこと

2026-12-23 の設計の議論で次のとおり決まった。1〜5 と 7 は、開発者が判断を任せた親セッション（`/kiro-wave`）が承認した。パッシブモード（6）は開発者の決めで、新しい spec へ分けず、この spec が引き受ける。

1. **最大 0.1 秒早く送る**（`DUE_SLACK`）。0 にすると早くは送らないが、`Tick` の揺れの分だけ遅れが 1 秒を超える。
2. **待ちの間にバルーンがまた出たら数え直す**。要件の用語「初めてなった時点」を、「最後に出た後で初めて」と読んだ。文字どおり最初の時点を保つと、出ているバルーンの上で送りうる。
3. **中止した切り替えの送り出しの台詞は、ふつうのトークとして数える**。数えないと、中止した後に別れの表情のまま残る。
4. **描けない面の番号は `surface.num` に合わせる**。`ShownSurfaces` が着地するまでは `-1` になる。差し替えは `currentghost-property-others` が受け持つ。
5. **同じ秒では最後に送る**。`minute-hour-events` は `OnSecondChange` を最後に送る設計なので、どちらが先に着地しても直す所は無い。SSP の測りで向こうの順が変わり、`OnSecondChange` が最後でなくなったら、後に着地した側が「連なりの最後の 204」から呼ぶように直す。
6. **パッシブモードは目印だけを置く**。受け取る spec はまだ無い。目印と §8 の行に残す。
7. **M5 で「届いて、バルーンが残る」と測れたら、実装を止めて開発者へ報告する**。ほかの測りの外れは、この設計の表の行で直せる。

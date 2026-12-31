# Design Document: talk-fast-forward

- 行番号と行数は、2026-12-30 の `4ea9164` でソースを読んだ値である。文書だけのウェーブ（Linux）で書いたので、areka のビルド・テスト・Windows の実機・SSP は動かしていない。dola だけを使う使い捨てのプログラムを 1 本動かした（`research.md` の 8.2 節）。
- 土台は、先に着地する `click-wait-tag` の設計である。まだコードが無いので、同 spec の型と場所は設計書の名前で書く。着地の後に引き直す所は「[着手のときに引き直す所](#着手のときに引き直す所)」に並べた。同 spec の設計書の「トークのスレッド」は、dispatcher のスレッドの `Playback` と読み替える。

## Overview

**Purpose**: 話の途中に普通のバルーンを 1 回クリックすると、次に止まる所か話の終わりまで一度に進むようにする。同じ進み方を、命令 `\![play,fastforward]`・`\![play,fastmode,1]`・`\![play,again]` からも使えるようにする。

**Users**: 台詞を読む利用者、ゴーストの作者、ノベルのゴーストの作者（pasta を使う人）。

**Impact**: 今は、話の途中のクリックで進める手段が無く、3 つの命令はどの受け口も拾わない。この spec の後は、`Playback` が主のトークの起点を前へ動かし、合図を 1 件ずつ「今」の時刻で配る。クリックも命令も使わない再生の時刻・イベント・記録は変わらない。

### Goals

- 途中の字・タグ・イベントを落とさず、書いた順に配る（1.2・9.2）。
- 字・口・時間つきの窓の変化が、進めた時刻にそろって終わる（1.6〜1.8）。
- 出し直しの 1 本の途中の絵を見せない（6.6）。

### Non-Goals

- 要件の Out of scope に在る物。
- キーを押している間だけ速く進める働き。
- 進める範囲や速さの設定。

## Boundary Commitments

### This Spec Owns

- 主のトークを速く進める仕組み: 起点を 1 件ずつ前へ動かす手、速く進めているかの状態、既読スキップモードの入切（`areka-sakura` の `fast_forward.rs`・`playback.rs`・`drive.rs`、`areka-ghost` の `dispatcher.rs`）。待ちを飛ばす仕組みはここだけに置く。
- `\![play,fastforward]`・`\![play,fastmode,…]`・`\![play,again]` の読み（`areka_sakura::play_order`）。出し直しの印の「先頭」の判断 `head_len` は `backlog-marks-rollback` と共有し、先に着地した側が作る。
- 速く進めた所までの合図が終わったという知らせ `CueSink::advanced`。
- クリックで進める伝言 `AdvanceAsk` と、普通のバルーンの「離した」から送る道。
- 時間つきの窓の変化を流れごとに終わりの値へ飛ばす合図 `PositionCue::Conclude`。
- 出し直しで表情と着せ替えを既定へ戻す働き（seriko と文字の層）と、途中の絵を見せない仕組み `AgainHold`。
- 矢印の押下で「前の押下で選択した」の記憶を消すこと（件 A）。

### Out of Boundary

- `\x`・`\![play,next,…]` の止まり方と待ちの解き方（`click-wait-tag`）。この spec は、待ちを解く理由を 2 つ足して同じ口を呼ぶ。
- `\_q` の字の時刻（`sakura-time-directives` が、台本を時刻の表に直すときに決める）。
- `\![play,again]` で音を止めること（`sound-canon-tags`）、1 本を貯めないこと（`backlog-marks-rollback`）、`\![play,…]` の見た目を既定へ戻すこと（ウィンドウモードを作る spec）。どれも、この spec が配る同じ合図を読む。
- 利用者の中断の受理の規則、選択肢とアンカーの確定、網羅台帳の `owner` の登記（実装を始めるときに行う）。

### Allowed Dependencies

- 依存の向きは今のままにする: `dola` → `areka-talk` → `areka-sakura` → `areka-ghost` → `areka-runtime` → `areka-input`・`areka-session` → `areka`。`areka-emo-text` と `areka-seriko` は互いに使わない。
- `Cargo.toml` は変えない。外のクレートも足さない。
- dola に足すのは `CueSink::advanced` と、それを配る口だけにする。`areka-actor` に足すのは、受け口に溜まった数の読み口 `RetainedReceiver::len` だけにする。

### Revalidation Triggers

- `CueSink::advanced` を配る時、または合図の発火時刻が「今」になる決まりが変わるとき（`talk-linked-voice`・`sound-canon-tags`・`backlog-canon-store`）。
- 出し直しの印の「先頭」の表が変わるとき（`backlog-marks-rollback`・`sound-canon-tags`・ウィンドウモードを作る spec）。
- 字を出すか時間を使う命令が `Instruction` に増えるとき（`sakura-time-directives`・`talk-flow-tags`・`sakura-time-critical`・`balloon-inline-image`・`range-choice-tag`）。`match` が止まるので、`head_len` の表に行を足す。
- `Instruction::GenericCommand` のまま字を出すか時間を使う `\![…]` が増えるとき（`sound-canon-tags` の `\![sound,wait]` ほか）。コンパイルは止まらないので、その spec が `head_len` の表に足す。
- 主のトークに新しい区切りが増えるとき（`sound-canon-tags`・`anim-script-control`）。「次の区切りへ進める手順」の表に行を足す。
- 位置の指令の線の順の決まり、または時間つきの変化の印の持ち方が変わるとき（`keyframe-script-control`）。
- UI へ届く線が増えるとき。`AgainHold` が止める線の表に足す。
- `frame_system` が、フレームの頭で 1 回だけ取る事実を増やすとき。`HeldFacts` に足す。

## Architecture

### Existing Architecture Analysis

| 今の作り | 場所 | この設計での使い方 |
|---|---|---|
| `Playback` が主のトークと流れを 1 つの列で、時刻の早い順に 1 件ずつ進める。同じ時刻なら主のトークが先になる | `areka-sakura/src/playback.rs:312`・`:329` | 主のトークを速く進めている間は、次の項目の時刻を「今」とみなす |
| `next_due`・`shift_origin`・`step` は公開されている。起点を動かすと全部の受け口へ `origin_set` が届く | `dola/src/cue/runtime.rs` | そのまま使う |
| 区間の始まりは、主の再生機に最後に登録した受け手 `SectionMark` が拾う | `drive.rs:783` | 同じ形で 3 つの命令を拾う |
| 合図の先渡し `preview` は、受け口を登録する時に、どの合図よりも前に届く | `runtime.rs` の `register_sink` | 出し直しの 1 本が始まることを、最初の合図より前に UI へ伝える |
| 位置の指令は 1 本の線で届き、時間つきの指令は発火時刻の順（同じ時刻は届いた順）に始まる | `frame/drain_resnap.rs`・`frame/timed_window.rs:265-272` | 終わりへ飛ばす合図も同じ線に並べる |
| 時間つきの変化の印は主のトークの番号だけで、流れの変化は 0 になる | `frame/timed_core.rs:84` | 印を `FlowId` に広げる |
| 名指しの既定の面の候補は、スコープ 2 以降だけを考えて組んである | `areka-runtime/src/assets.rs:520` | 0 と 1 も載せ、出し直しの既定の面にも使う |
| 選択の確定は、UI が dispatcher の受け箱へ直に送る | `areka-input/src/choice_drain.rs:37` | 進める伝言も同じ送り口を使う |
| 文字の伝言は、UI のスレッドがフレームの間に受け取る。フレームの途中では受け取らない | `areka-actor/src/ui.rs`・`areka-emo-text/src/actor_held.rs` の `receive_msg` | 表示の指令より後に着くことが在る。受け取ったことを確かめてから開く |
| 作業領域の変化とお座りの相手の変化は、フレームの頭で 1 回だけ取り、引数で席へ渡す | `areka-runtime/src/frame.rs:209-219` | 席の相を飛ばす間は預かる |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Release[balloon release] -->|AdvanceAsk| Dispatcher
    Dispatcher --> Playback
    Playback --> Driver[TalkDriver main]
    Playback --> Flows[ParallelFlow]
    Flows -->|play order| Playback
    Driver -->|play order| Playback
    Driver -->|cue and origin and advanced| Text[text layer]
    Driver -->|cue and origin and advanced| Seriko
    Driver -->|cue and origin and advanced| Move[MoveCueSink]
    Driver -->|preview and advanced| HoldSink[AgainHoldSink]
    HoldSink -->|fence request| Seriko
    HoldSink -->|mark| Text
    Seriko -->|fence| Bridge[PresentBridge]
    Bridge --> Hold[AgainHold]
    HoldSink --> Hold
    Move -->|Conclude| Timed[TimedWindows]
    Text -->|received mark| Frame
    Hold --> Frame[seat phases]
```

**選んだ形**: 速く進めるかを決めるのは `Playback` だけにする。受け口は、合図・起点の知らせ・`advanced` を届いた順に当てる。状態は `TalkDriver`・`Playback`・`DispatcherState` が持ち、判断は新しい純粋なファイルに置く。

**合図を 1 件ずつ今へ寄せる理由**: まとめて飛ぶと、途中の合図の発火時刻が過去になり、アニメーション・区間・窓の変化が途中から始まる（1.5・5.2 に反する）。1 件ずつなら、`\![play,fastmode,0]` も書いた位置で効く。

### 設計の決定

| # | 問い | 決定 | 理由 |
|---|---|---|---|
| 1 | 出し直しだけ、組み立てで長さを 0 にするか | しない。全部を同じ仕組みで進める | 同じ働きを 2 つ作らない。止まる所の後の字（6.4）も同じ状態で足りる |
| 2 | 速く進めたことの知らせ | `CueSink` に `advanced(at)` を足す。既定は何もしない。配るのは、速く進めている主のトークか区間が、区切りに着いた時・終わる時（受け口を落とす前）・`\![play,fastmode,0]` でふつうの速さへ戻る時 | 合図との順が保たれる。合図の数も中断位置の計算も変わらない |
| 3 | 時間つきの変化を飛ばす合図 | 位置の指令の線に `PositionCue::Conclude` を並べる。`MoveCueSink` が、起点が前へ動いた知らせと `advanced` を受けた時に送る。前に送った後で指令を 1 つも送っていなければ送らない | 寿命の知らせに載せると、始まる前に使い切ることと、後の変化まで飛ばすことが起きる。起点が動いた時にも送るのは、`\![move,…,1000]` を 2 つ続けたときに、1 つ目を着かせてから 2 つ目の行き先を求めるためである |
| 4 | 変化の印 | `Transition::flow: Option<FlowId>` にし、dola へ渡す印は変化ごとの通し番号にする。中断が呼ぶ `conclude_talk` は「主のトークの番号が同じ」という条件で同じ口を通る | dola を変えずに、流れでもトークでも選べる |
| 5 | 既読スキップモードの持ち主 | `DispatcherState` が `Rc<Cell<bool>>` を持ち、`Playback` へ複製を渡す | 再生の panic で `Playback` を作り直しても残る（4.8）。ゴーストを降ろすか SHIORI を読み直すと dispatcher ごと消える（4.7） |
| 6 | 既読スキップモードでクリック待ちを解く所 | `Playback` が、待ちの状態を見つけた時に `WaitTracker` の同じ口で解く。理由は `FastMode` | 待ちの印「入る」と「出る」が続けて配られ、kanade の帳簿・`TalkWaitDesk`・記録がふつうに閉じる |
| 7 | 古いクリックの判定 | 伝言に、押した時のトークの番号と、そのトークで解けた待ちの数を載せる。再生の側が「今も同じトークで、数も同じで、止まる所に居ない」ときだけ進める | UI の見ている状態は再生より古いことがある。決める所を 1 つにすると、2 度進まない |
| 8 | 途中の絵を見せない仕組み | `AgainHold`。先渡しに印が在る時から、最初の止まる所までの物が全部の線にそろう時まで、その席の相を回さない。開くのは席の相の頭の判定だけである。上限は 500 ミリ秒 | 線は、取り出さなければそのまま溜まる。画面には前の絵が残る。溜めて当て直す入れ物を作らずに済む。開く所を 1 つにすると、相の途中で開いて一部の線だけが当たることが無い |
| 9 | `\![play,again]` の担当の表 | 3 つの命令とも `CommandConsumer::ScriptCompile` の行にする。`again` はほかの受け口も同じ合図を読む | `\![parallel]` と同じ扱いで、担当の種類を増やさない |
| 10 | 表情と着せ替えの戻し | seriko と文字の層が、それぞれ同じ合図を拾って戻す。候補は同じ `NamingDefaults` を使う | 組み立てはシェルの既定の面を知らない |
| 11 | 止める流れの範囲 | 主のトークを始める時に流れの通し番号を控え、それより小さい番号の流れだけを止める | 印より前に書いたこの 1 本の区間と、後から届いた 1 本が残る |
| 12 | 出し直しの印の「先頭」 | `backlog-marks-rollback` の設計の関数 `head_len` に合わせる。効かない印は合図にしない | 同じ印を 2 つの決まりで見ない。どの受け口も、合図が来たら効くと決めてよい（7.6） |
| 13 | 流れの中の `\![play,fastmode,2]`・`\![play,again]` | 今の「流れで効かないタグ」の警告のままにする | 要件 4.9 が認めている。表（`parallel.rs:39-66`）を変えない |
| 14 | `compile.rs` を先に分けるか | 分けない。足すのは 12 行ほどである。着地後の行数が 985 を超えていたら、`Tracer`（`:129-215`）を `compile_tracer.rs` へ先に移す | 922 行、`click-wait-tag` の後は 970 前後の見込みである |
| 15 | `\![play,fastmode,0]` より前にクリックか進める命令で始まった「進める」 | 続ける。止まる所か 1 本の終わりで下ろす | 1 回の操作の効き目は「次の止まる所まで」である（1.1） |
| 16 | 表示の指令の仕切りを、どの 1 本の物と照らすか | 出し直しの 1 本の番号。`AgainHoldSink` が seriko と文字の送り口の複製を持ち、最初の区切りで番号つきの仕切りと印を送る | 時刻で照らすと、前の 1 本の遅れた仕切りが同じ時刻で通ることが在る。`CueSink::advanced` は時刻しか運ばず、seriko の受け口は番号を持たない |

### Technology Stack

| Layer | Choice | Role | Notes |
|-------|--------|------|-------|
| 時刻の表 | `dola`（既存） | 起点の置き直しと知らせ | `CueSink::advanced` と `CuePlayer::announce_advanced` を足す |
| 受け渡しの型 | `areka-talk`（既存） | `AdvanceAsk` | `std` と `dola` だけ |
| 記録 | `tracing` | 進めた理由と断った理由 | `logging.md` に従う |

## File Structure Plan

### 新しいファイル

| ファイル | 責務 | 見込み |
|---|---|---|
| `crates/areka-sakura/src/play_order.rs` | 3 つの命令の読み `read_play_order`、値の誤りの点、出し直しの印の先頭の判断 `head_len`（先に着地したとき）、合図を拾う受け手 `PlayMark`（`SectionMark` をここへ移して 1 つにする） | 170 |
| `crates/areka-sakura/src/fast_forward.rs` | 起点を今へ寄せる手 `pull`、速く進めているかの状態 `Haste`、クリックと命令の扱いの判断 `judge_advance`（純粋） | 140 |
| `crates/areka-sakura/src/playback_fast.rs` | `Playback` の子モジュール: 命令を当てる手・待ちを解く手・前の流れを止める手・`advance_main` | 180 |
| `crates/areka-runtime/src/again_hold.rs` | `AgainHold`（鍵つきの状態と、開く判定）と受け口 `AgainHoldSink` | 230 |
| `crates/areka-runtime/src/frame/held_facts.rs` | 席の相を飛ばした間の、作業領域とお座りの相手の変化の預かり `HeldFacts`（純粋） | 70 |
| `crates/areka-runtime/src/frame/present_drain.rs` | `drain_resnap.rs` から移す、表示の指令を集めて畳む部分（`PresentDrainBuffers`・`DrainFold`・`drain_present_commands`・`MAX_DRAIN_PER_FRAME`）と、開いたフレームの取り出しの上限 | 150 |
| `crates/areka-runtime/src/frame/move_conclude.rs` | 届いた位置の指令を `Conclude` で切り分ける手と、預かりへの当て方 | 130 |
| `crates/areka-seriko/src/actor_again.rs` | 出し直しの印の腕（着せ替えと面の戻し・しまった着せ替えの破棄） | 90 |
| `doc/play-control.md` | 作者向けの説明（10.1） | — |

テストは、それぞれの兄弟の `*_tests.rs` に置く。`areka-emo-text` に新しいソースファイルは足さないので、同クレートの `lib.rs` の一覧は動かない。

### Modified Files

かっこの数は今の行数である。どれも 1,000 行以下に収まる見込みである。

**`dola`・`areka-talk`・`areka-sakura`**
- `dola/src/cue/sink.rs`（165）・`runtime.rs`（452）: `advanced` と `announce_advanced`。`areka-actor/src/retained.rs`: `RetainedReceiver::len`。
- `areka-talk/src/wait.rs`（`click-wait-tag` が作る）: `AdvanceAsk` と、`WaitCause` の `Command`・`FastMode`。
- `areka-sakura/src/compile.rs`（922）: `head_len` の呼び出し、効かない印を捨てる腕、出し直しの印の合図の `actor` を 0 にすること、値の誤りの警告と点。
- `drive.rs`（820）: `Haste` の欄、`pull`・`announce_advanced`・待ちの状態の読み口、`PlayMark` の登録。`drive_wait.rs`（`click-wait-tag` が作る）: 今の待ちの番号・解けた数・返事待ちかの読み口。
- `playback.rs`（458）: 選びと 1 件進める所の差し込み。`parallel_flow.rs`（170）: `PlayMark` の登録、`pull`、`announce_advanced`。
- `strict.rs`（296）: 検出点 `FastModeUnreadable`。`strict_tap.rs`（230）: `advanced` の中継。`lib.rs`: 公開。

**`areka-ghost`・`areka-kanade`**
- `areka-ghost/src/dispatcher.rs`（730）: `DispatcherMsg::Advance`、既読スキップモードの共有、閉じる時の記録。
- `areka-kanade`: 本体は変えない見込み。テスト `schedule/play_next_parallel_tests.rs` を足す（5.4）。赤になれば `schedule/play_next.rs` の `stamp` を直す。

**`areka-seriko`・`areka-emo-text`**
- `areka-seriko/src/actor.rs`（854）: `SerikoMsg::HoldFence` の腕と、運搬名 `play`・第 1 引数 `again` の腕。`actor_sink.rs`（229）: 仕切りの頼み `send_hold_fence`。`state_cast.rs`（123）: 面の指令を受けたスコープの読み口 `decided_scopes`。`actor_scope.rs`（234）: 既定の面を選ぶ部分を関数に出す。`looper_trigger.rs`（401）・`looper_stage.rs`（275）: 字の行き先を既定の面へ替える口。`output.rs`: `DisplayCommand::HoldFence`。`state.rs`（968）と `looper.rs`（944）には足さない。
- `areka-emo-text/src/sink.rs`（623）: `TextMsg::Advanced`・`TextMsg::HoldMark` と `send_hold_mark`。`actor_held.rs`（232）: `Held::Advanced` と、受け取った最後の印の控えと読み口。`actor.rs`（952）: `SurfaceRef::Default` と控えの欄の 4 行だけ。`lookahead.rs`（448）の `route_cue` と `state_route.rs`（216）: 出し直しの印で行き先を決め直す。

**`areka-runtime`・`areka-session`**
- `areka-runtime/src/move_cue.rs`（809）: `PositionCue::Conclude`・`ConcludeTarget`、`MoveCueSink` の `origin_set`・`advanced`・`\![play,again]`。
- `frame/timed_core.rs`（186）・`timed_window.rs`（680）・`timed_move.rs`（642）: 印を `FlowId` に広げ、`TimedRequest::Conclude` を足す。`frame/move_hold.rs`（731）: 網羅の `match` に腕を足す。
- `frame/drain_resnap.rs`（976 → 約 875）: 集めて畳む部分を `present_drain.rs` へ中身を変えずに移してから、表示と位置の取り出しを `AgainHold::while_open` に入れ、`release_and_apply` を切り分けごとに呼ぶ。`frame/zorder_drain.rs`: 届いた指令を `while_open` の中で先に全部集めてから当てる形にする。`frame/window_state.rs`: もう全部集めてから当てているので（`:89`）、集める所を `while_open` に入れるだけにする。`balloon_visibility_phase.rs`（974）: 寿命の取り出しを `while_open` に入れる（4 行以内）。
- `frame.rs`（621）・`frame/wiring.rs`（475）: `AgainHold` と `HeldFacts` の欄、席の相の頭の判定、預かりの受け渡し。`frame/work_area_sync.rs`（296）: `SnapshotChange` を 1 つにまとめる関数。
- `adapter.rs`（596）: `DisplayCommand::HoldFence` を表示の層へ送らずに `AgainHold` へ渡す。`scope_cue.rs`（205）: `ScopeGate` の `advanced` の中継。
- `assets.rs`（830）・`shell_box_assets.rs`（156）: `NamingDefaults` に 0 と 1 を載せ、文字の層の解決の閉包へ渡す。`lib.rs`（815）: `AgainHold` を作り、`CueSinkSources`・橋渡し・結線へ配る。
- `consumer_ledger.rs`（467）と見本 `consumer_ledger_test_support.rs`、`impact_table.rs`（482）と `impact_table_tests.rs`: 3 行ずつ。
- `areka-session/src/runtime_boot.rs`（275）: 受け口の列の末尾に `AgainHoldSink` を足す。流れ用の列には足さない。

**`areka-input`・`areka`**
- `areka-input/src/balloon_released.rs`（`click-wait-tag` が作る）・`balloon_pressed.rs`（193）・`choice_drain.rs`（500）・`user_break.rs`（460）・`shell_box_handler.rs`（406）。
- `areka-runtime/src/talk_wait.rs`（`click-wait-tag` が作る）: `TalkWaitDesk::passed`。
- `areka/src/mcp/check_script_judge.rs`（187）: 値の誤りの点。
- 数や一覧や字面を固定するテスト: `areka-runtime/src/zorder_wiring_tests.rs`（相の呼び出しの字面）・`areka/src/runtime_tests/{consumer_ledger_agreement_tests.rs, consumer_ledger_parallel_tests.rs, strict_judges_tests.rs, zorder_wiring_tests.rs}`・`areka-session` の `runtime_boot_tests.rs`（受け口は 17 本で最後は他のゴーストとの線、という数と並びの説明）・`areka/src/tick_gate_config_producers_tests.rs`（`TickWaker` を呼ぶファイルに `again_hold.rs` を足す）。

## System Flows

### 次の区切りへ進める手順

`Playback::advance(now)` のくり返しの 1 回は、次の順で行う。主のトークを**速く進めている**とは、`Haste` に「進める」か「出し直し」の印が立っているか、既読スキップモードが入っていることである。

1. 既読スキップモードが入っていて、主のトークが `WaitForInput` で待っていれば、`now` で解く。
2. 次に進める物を選ぶ。速く進めている主のトークは、次の項目の時刻が `now` より後なら `now` とみなす。速く進める区間も同じにする。
3. 選んだ物が速く進めている物なら、`pull(now)` を呼ぶ。次の項目の時刻が `now` より後のときだけ、その差だけ起点を前へ動かす。
4. 1 件進める。
5. 速く進めている物が区切りに着いたか終わったら、`announce_advanced(now)` を配る。`Haste` の「進める」は、止まる所と 1 本の終わりで下ろす。
6. 拾った命令が在れば当てる。
7. 今と同じ後始末（待ちの知らせ・終わり・区間の開始）をする。

`now` は、最後の刻みの時刻と、クリックか解きの時刻の遅い方にする。`Playback` は渡した時刻の最大値を `last_tick` に覚え、次の刻みが古い時刻を運んできても戻さない。`close_main` も同じ値を `close` へ渡す。クリックで進めた後、次の刻みの前に中断しても、出た字が中断位置から漏れない。速く進めていないときの `release` は、今と同じに最後の刻みの時刻まで進める（1.11）。

着いた区切りごとの動きは次のとおりである。

| 区切り | 進める（クリック・命令） | 既読スキップモード | 出し直し |
|---|---|---|---|
| `WaitForInput`（クリック待ち・続き待ち） | 止まり、印を下ろす | 解いて進む | 止まる。解けた後も一度に出す |
| `WaitForChoice` | 止まり、印を下ろす | 止まる | 止まる |
| `WaitForRelease`（`--event=` つきの同期の `\![move]`） | 解きを待つ。印は残し、解けたら進め続ける | 同じ | 同じ |
| `WaitForRelease`（`\![embed]` の返事待ち。`sakura-embed-directive` の着地の後） | 返事を待つ。1 つ目なら印を残し、返事の後の続きも進め続ける。2 つ目なら印を下ろす | 返事を待つ | 「進める」と同じ |
| `WaitForRelease`（続きの命令の返事待ち） | 着かない（手前の `WaitForInput` で止まる） | 返事を待つ | 同左の「進める」と同じ |

### クリックで進める

```mermaid
sequenceDiagram
    participant U as balloon release
    participant D as dispatcher
    participant P as Playback
    participant X as text layer
    participant S as seriko
    participant M as move line
    U->>U: press memo has talk and passed waits
    U->>D: Advance ask
    D->>P: advance_main
    P->>P: judge_advance
    loop until stop or end
        P->>X: origin notice then cue
        P->>S: origin notice then cue
        P->>M: Conclude if a change is pending then cue
    end
    P->>X: advanced
    P->>M: Conclude if a change is pending
    P->>P: settle and notify wait or TalkDone
    X->>X: finish_fades
    M->>M: timed changes jump to end
```

- 伝言を捌く 1 回の中で止まる所まで配り終える。次の刻みを待たない。
- `--event=` つきの同期の `\![move]` では、その区切りで `advanced` を配るので、窓がすぐ行き先へ着き、`OnMoveComplete` が送られる。SHIORI の処理が終わると `ReleaseWait` が届き、残った印で続きを進める（1.4）。
- 文字の列の受け取りが 2 つのフレームに割れると、後のフレームで全部の字がそろう。`advanced` は字の合図の後ろに並ぶので、そろった時には必ず不透明になる。

### 出し直しの 1 本

```mermaid
sequenceDiagram
    participant P as Playback
    participant H as AgainHold
    participant S as seriko
    participant X as text layer
    participant M as move line
    participant F as seat phases
    P->>H: preview has again so begin
    Note over F: phases are skipped and old picture stays
    P->>X: ClearAll then again cue
    P->>S: again cue
    P->>M: Conclude before this talk
    P->>P: stop older flows
    P->>X: following cues at now
    P->>S: following cues at now
    P->>M: following cues at now
    P->>X: advanced
    P->>H: reached at now
    H->>X: hold mark with talk
    H->>S: hold fence with talk
    X->>F: received mark and wake
    S->>H: fence passed the bridge and wake
    F->>F: head check opens
    F->>F: apply all lines in one frame
```

始まりは `preview` で知る。先頭の `ClearAll` より前なので、字だけが消えた絵も出ない。

**開く決まり**: 閉じた物を開くのは、席の相の頭の判定 `blocks` だけにする。ほかの 3 つのスレッドの知らせは、印を書いて次のフレームを起こすだけにする。相の途中で全部の知らせがそろっても、そのフレームでは開かない。開くのは、次の 4 つが全部そろったフレームである。

| 条件 | 知る道 | 無いと起きること |
|---|---|---|
| ⑴ dispatcher が、最初の区切り（1 つ目の `\![embed]` の返事待ちを除く）か終わりまで配り終えた時刻 `at` を知らせた | `AgainHoldSink` の `advanced` | 位置・重なり・常に手前・寿命の線に、まだ続きが在る |
| ⑵ seriko が、その 1 本の番号の仕切りまで捌いた | `PresentBridge` が `HoldFence` を受けた時 | 表示の線に、まだ続きが在る |
| ⑶ 文字の層が、その 1 本の番号の印を受け取った | `TextLayerRuntime` の読み口 | 前の字のまま、面と位置だけが新しい絵が出る |
| ⑷ フレームの時刻が `at` 以上 | `FrameTime` | 文字の層と寿命は、フレームの時刻より後の物を当てない |

- 仕切りと印は、最初の区切りに着いた時に `AgainHoldSink` が送る。seriko と文字の送り口の複製を持ち、その 1 本の合図と同じスレッドから同じ列へ入れるので、必ずその 1 本の合図の後ろに並ぶ。番号で照らすので、前の 1 本の遅れた仕切りでは開かない。
- `click-wait-tag` の仕切り `Fence` と同じ作りだが、別の種類 `HoldFence { talk }` にする。`PresentBridge` が受けて表示の層へは送らない。取り出しを止めている間は、表示の層に当てさせる仕切りでは分からないからである。`EmoPresenter::last_fence` と見える物の判定には影響しない。
- 開いたフレームは、文字・表示・位置・重なり・常に手前・寿命の線を、同じ巡で全部当てる。表示の指令の 1 フレームの上限（1,024 件）は、開いた時に線に在った件数だけ、そのフレームに限って上げる。

**止める線**: 相を回し始めた後に始まりが割り込むと、後ろの取り出しが途中の物を拾う。次の表のとおりに止める。

| 線 | 止め方 |
|---|---|
| 表示・位置・重なり・常に手前・寿命 | 取り出しを `while_open` の中で行い、閉じていれば取り出さない |
| 文字 | 止めなくてよい。UI のスレッドがフレームの間にだけ受け取るので、途中の物は入らない |
| キーフレームの命令（`ScriptMotionCue`。`keyframe-script-control` のコードが在るとき） | 表示の線と同じに止める。閉じていれば、控えは命令を取り出さず、上限でも当てない |
| スコープの名指し（`scope_add.rs:293`） | 止めない。窓の組み立てを頼むだけで、窓は表示の指令を当てるまで出ない。早く頼むほど、窓が早くできる |

**上限と中断**: 最初に止めたフレームから 500 ミリ秒が過ぎたら、⑴〜⑷ を見ずに `warn!`（`again_hold_timeout`）を残して開く。着く前に受け口が落ちたときも、⑴〜⑷ を見ずに次のフレームで開く。`\![embed]` の返事を待つ場合（「`\![embed]` の継ぎ目」）を除くと、始まりから着くまでは 1 回の刻みの中で済み、間に中断や置き換えの伝言は入らないので、これは再生の panic のときだけである。着いた後に中断か置き換えが来たときは、着いた所までが線に在るので、ふつうに開く。閉じている間に次の出し直しの 1 本が始まったら、番号だけを替え、上限の起点は最初のまま変えない。出し直しが続いても、画面が 500 ミリ秒より長く止まることは無い。フレームの時刻が無い世界では、上限を数えられないので止めない。

**飛ばした間の事実**: 作業領域の変化 `SnapshotChange` と、お座りの相手の変化 `Retargeted` は、フレームの頭で 1 回だけ取られ、後からは来ない。飛ばしたフレームの分を `RuntimeWiring` の `HeldFacts` に預け、開いたフレームの分と合わせて 1 回だけ当てる。作業領域は、最初の「前」と最後の「後」を残す。お座りの相手は、窓の集まりを足し合わせ、2 つの真偽を「どちらかが真」でまとめる。装置の作り直しの見張り（`refresh_after_device_change`）は、World に 1 つの控えを使うので、飛ばすフレームでも呼ぶ。最後に当てた絵を出し直すだけで、新しい絵は出ない。

**見せてしまう場合**は次の 4 つで、`doc/play-control.md` に書く。⑴ 最初の止まる所より前に `--event=` つきの同期の `\![move]` が在るとき。窓を動かさないと SHIORI の処理が始まらず、止まったままになるので、その区切りで開く。⑵ その 1 本で初めて名指したスコープの窓。窓は別に組み立てるので、ほかの絵より後に出る。⑶ 上限の時間を過ぎたとき。⑷ 開いたフレームの途中で、次の出し直しの 1 本が始まったとき。後ろの取り出しが止まるので、前の 1 本の絵が一部だけ替わったまま、次の 1 本が開くまで残る。

### `\![embed]` の継ぎ目

`sakura-embed-directive` と、この spec の両方のコードが在るときの決まりである。後に着地した側が全部を足す。相手は `\![embed]` で今のトーク N を閉じ、返事と後ろの台本を、新しい番号 N+1 の続きとして始める。どの行も「返事をタグの所にじかに書いた時と同じに動く」に合わせる。外れるのは、先頭（J3）・越える数（J2）・継ぎ目を越えたクリック（J8）の 3 つである。2026-12-30 に `/kiro-wave` の親セッションが決めた。

| テスト | 決まり | 仕組み | 要件 |
|---|---|---|---|
| J1 | どの進め方でも、返事が届くまで区切りを解かない。「進める」と「出し直し」は、返事の後の続きへ移る | `Haste` を、相手が継ぎ目で控える物（起点・歯止めの答え）と一緒に `Playback` に控える。続きの `start_main` が、合図を配る前に移す。続きの命令の返事や、置き換わった別の 1 本へは移さない。返事を待つ間のクリックと命令は `Run` とし、立った印も移す | 1.1, 3.5, 6.5 |
| J2 | 1 回の「進める」と、1 本の「出し直し」が速さのまま越える `\![embed]` は、1 つまで | `Haste` の 2 つの印のそれぞれに「1 つ越えた」を足す。続きへ移す時に立て、立っている印は次の `\![embed]` の区切りで `advanced` を配った後に下ろす。もう 1 度クリックするか命令に着けば、「越えた」の無い印が新しく立つ。区切りが `\![embed]` の物かは、直前に配った合図が `is_embed` かで見る（合図を拾う受け手 `PlayMark` が控え、`Haste::reached` へ渡す）。`WaitForRelease` だけでは、`--event=` の移動と見分けられない | 1.1, 1.10, 6.3 |
| J3 | `\![embed]` は先頭を終える。返事の中と後ろの `\![play,again]` は効かない | `head_len` の表の行。待つ `\![…]` の判定 `holds_for_release` には相手が足さないので、`is_embed` で見る。続きを組む時は、先頭の長さを 0 にする | 6.1, 6.2 |
| J4 | 既読スキップモードは、入っている間は続きでも効く。1 回の刻みで始まる周は 1 つまでで、中断と終了が効く | 相手の歯止め（始まった刻みと渡す刻みが同じなら、次の刻みで始める）を、速く進めている続きも通る | 4.1, 4.10 |
| J5 | 出し直しの続きは、速さが戻った後も含めて、バックログに貯めない。出し直しの戻し（要件 7）はもう 1 度行わない | `SeamState` に `replay: bool` を足す。組み立てが、効く印を合図にした時か、受け取った値が真の時に真を書き出す。バックログの受け口は、`begin_talk` で受けた付帯情報の値が真なら `replay` を立てる。`\![play,again]` の合図は出し直さない | 6.5, 7.6 |
| J6 | 継ぎ目の前に始めた時間つきの窓の変化も、続きを進めた時に終わりの値へ飛ばす | 主のトークの `MoveCueSink` が、`begin_talk` で継ぎ目の在る付帯情報を受けていれば、続きの最初の合図で、位置の線へ `PositionCue::Inherit { from, to }` を並べ、`unsettled` を真で始める。`each_segment` は `Inherit` でも切り、前の切れ端を当てた後、次の切れ端より前に付け替える。受ける側は、`Main(from)` の印を持つ物を全部 `to` に付け替える。動いている変化・`TimedWindows` に積まれてまだ始まっていない頼み（`TimedRequest`）・預かりの指令・預けられた中断の番号の 4 つである。利用者の中断が飛ばす相手も、じかに書いた時と同じになる | 1.6 |
| J7 | 出し直しの 1 本は、1 つ目の `\![embed]` で返事を待つ間も絵を閉じておき、続きがそろうか上限の時間で開く | 下の「絵の引き継ぎ」 | 6.6 |
| J8 | 押した時と離した時の間に続きが始まったクリックは断る。もう 1 回押せば進む | 今のまま。番号が替わるので、UI は `AimChanged`、伝言が後から着けば `replaced` になる | 2.3 |

**絵の引き継ぎ（J7）**

- `\![embed]` の合図は、トーク N の最後の合図として全部の受け口へ届く。`AgainHoldSink` は、`begin` した複製が最初の `advanced` を受けた時に、最後に受けた合図が `\![embed]` なら、印・仕切り・`reached` を 1 回だけ見送る。返事も後ろも無くて区切りが解けたときは、次の `advanced`（選択肢の待ちか 1 本の終わり）で、ふつうに送る。
- 待つ間のクリックと命令は、もう速く進めている主のトークでは `advanced` を配らない。配ると、見送った次の `advanced` とみなされて開く。
- 相手の `talk_continues` を受けた複製は、落ちても `abandon` を書かない。続きの複製は、`begin_talk` で継ぎ目の在る付帯情報を受けたら `AgainHold::carry(from, to)` を呼ぶ。閉じていて、番号が `from` と同じで、中断が書かれていないときだけ、番号を `to` に替え、`reached` と `fence` を消して真を返す。`since` はそのまま残すので、上限の起点は最初に止めたフレームのままである。
- 真を受けた続きの複製は、先渡しに印が無くても出し直しの 1 本と同じに働く。こちらは `\![embed]` を見送らず、最初の `advanced` で送る。2 つ目の `\![embed]` では速さが戻るので、そこで開く。
- 区切りの知らせより前に読まれた中断と置き換え、ゴーストの停止では、`talk_continues` が呼ばれないので、複製が落ちて次のフレームで開く。返事を待つ間に来た中断は、kanade が続きを始めた後に読む。続きがもう配り終えていればふつうに開き、まだ始まっていなければ、続きの複製が落ちて開く。続きが始まらないか、返事が上限より遅いときは、上限の時間で開く（要件 6.6 の 3 つ目の例外）。もう開いていれば、`carry` は何もしない。

### 出し直しの印の先頭

決まりは、承認済みの設計 `backlog-marks-rollback` の `head_len` にそろえる。同じ署名・同じ表・同じ警告を使う。`head_len` は、先頭を終える最初の命令の添字を返し、無ければ命令の数を返す。その添字より前の印だけが効く。

| 命令 | 先頭を終えるか |
|---|---|
| 字 `Text`、変数 `SystemVar`、選択肢 `Choice`（中身が空でも同じ） | 終える |
| 待ち `Wait`（長さ 0 の `\_w[0]` も同じ） | 終える |
| 台本を待たせる `\![…]`（`timed_directive_of` の `script_wait` が 0 より長いか、`holds_for_release` が真） | 終える |
| `\x`・`\x[…]`（`click-wait-tag` の後は型 `ClickWait` で見る） | 終える |
| `\![embed]`・`\![embedrestart]`（`sakura-embed-directive` の着地の後。今は台本を止めない） | 終える |
| パラレルの流れの中の命令と、パラレルの印 | 終えない |
| それ以外: スコープ・サーフェス・バルーンの面・改行・`\c`・`\C`・`\_l`・`\f`・アンカーの開きと閉じ・`\*`・`\e`・`\-`・読めない `Raw`・出せない字の番号 `CharCodeDropped`・印の字 `\![*]`・ほかの `\![…]` | 終えない |

- `match` に `_` の腕を置かない。`\![…]` の命令が増えた時はコンパイルが止まらないので、「Revalidation Triggers」に載せた。
- 効かない印は合図にせず、1 つの印につき 1 回 `warn!`（`play_again_not_first`）を残す（6.2）。検出点は作らず、`check_script` は知らせない（8.4）。
- 効く印の合図は、`actor` をいつも 0 にして出す。`ScopeGate` は上限を越えるスコープの合図を落とすので、`\p[99999]` の後の印でも全部の受け口へ届くようにするためである。
- 先頭に 2 つ書いてあれば、どちらも効く。`\C` の後ろの印も効き、前の字は残る。
- 先に着地した側が、`head_len` と警告と担当の表の `("play", Some("again"))` の行を 1 つずつ作り、後の側はそれを使う。この spec が先なら `play_order.rs` に置く。後なら `play_backlog.rs` の物を引き、`play_order.rs` には作らない。

## Requirements Traceability

テストの番号は「[Testing Strategy](#testing-strategy)」の表の行を指す。

| Requirement | Summary | Components | Interfaces | テスト |
|---|---|---|---|---|
| 1.1 | 次の止まる所か終わりまで進む | Advance | `pull`・`Haste` | F1・P1 |
| 1.2 | 落とさず書いた順 | Advance | `CuePlayer::step` を 1 件ずつ | P2 |
| 1.3 | 待ちを飛ばす | Advance | 次の項目の時刻を今へ寄せる。音とアニメーションの区切りは後の spec が表に行を足す | P1・後の spec |
| 1.4 | `--event=` の移動 | Advance・MoveConclude | `Haste` を残す・区切りで `advanced` | P3・W4 |
| 1.5 | 音とアニメーションを変えない | Advance | 発火時刻が今になる。止める指令を作らない | P2・E1 |
| 1.6 | 窓の変化を終わりの値へ | MoveConclude・TimedFlow | `PositionCue::Conclude` | W1〜W4 |
| 1.7 | 字を不透明に定位置で | TextAdvanced | `TextMsg::Advanced`・`finish_fades` | X1・N1 |
| 1.8 | 口の動き | Advance | `origin_set`（変更なし） | E2 |
| 1.9 | 時間切れの起点 | Advance | `occupancy_horizon`・`OriginMoved`（変更なし） | P4・E2 |
| 1.10 | 後ろへ残さない | Advance | `Haste` を止まる所で下ろす | P1 |
| 1.11 | 使わない再生を変えない | Advance・PlayOrder | 速く進めていなければ `pull` を呼ばない | P5 |
| 2.1 | 離したら進む | BalloonAdvance・AdvanceGate | `AdvanceAsk` | I1・D1 |
| 2.2 | 引きずりでは進めない | BalloonAdvance | `ReleaseReject::Drag` | I1 |
| 2.3 | 間に止まった・替わった | BalloonAdvance・AdvanceGate | 番号と解けた数の照合 | F2・I1・D1 |
| 2.4 | ダブルクリック | BalloonAdvance | 控えの `consumed` | I2 |
| 2.5 | 1 打目で終わったとき | 変更なし（`user_break.rs`・kanade） | — | I2 |
| 2.6 | `nouserbreakmode` | BalloonAdvance | `PressVerdict::Disabled` は使っていない押下 | I2 |
| 2.7 | 箱と絵では進めない | 変更なし（箱の道は `AdvanceAsk` を作らない） | — | I3 |
| 2.8 | 選択肢とアンカー | BalloonAdvance | 控えの `consumed` | I1 |
| 2.9 | 矢印（件 A） | ArrowPress | `forget_selection` | I4 |
| 2.10 | 全部の場面で同じ | BalloonAdvance・AdvanceGate | 場面を見ない・kanade を通らない | D1・後の spec（`\t`） |
| 2.11 | 選択・返事待ち・話していない間 | AdvanceGate | `judge_advance` の断り | F2・D1 |
| 2.12 | 右・中・ホイール | BalloonAdvance | `ReleaseReject::NotLeft` | I1 |
| 3.1 | 流れからの命令 | PlayMark・Advance | `PlayOrder::FastForward` | P6 |
| 3.2 | 待ちを 1 回だけ解く | Advance | `WaitCause::Command` | P6 |
| 3.3 | 自分に書いた命令 | PlayMark・Advance | 同上 | P6 |
| 3.4 | 進める物が無いとき | Advance | `judge_advance` の断り | F2・P6 |
| 3.5 | 着いた時の 1 本だけ | Advance | その場で当てる・`Haste` は駆動が持つ | P6 |
| 4.1 | 待ちで止まらない | FastMode | 手順の 1 | P7 |
| 4.2 | 続きの命令 | FastMode | `WaitCause::FastMode`・返事待ちは待つ | P7・D2 |
| 4.3 | 選択肢で止まる | FastMode | 区切りの表 | P7 |
| 4.4 | 書いた位置で入切 | PlayMark・FastMode | 1 件ずつ当てる・`advanced` | P8 |
| 4.5 | 流れからの入切 | PlayMark・FastMode | 同上 | P8 |
| 4.6 | 待ちの間に入った | FastMode | 手順の 1 | P8 |
| 4.7 | 切れる時 | FastMode | dispatcher と一緒に消える | D3 |
| 4.8 | 変えない時 | FastMode | `DispatcherState` が持つ | D3 |
| 4.9 | 読めない値 | PlayOrder | `FastModeUnreadable` | C2 |
| 4.10 | 操作を受け付ける | FastMode | 新しい 1 本は次の刻みで始まる | D2 |
| 4.11 | ほかのゴースト | FastMode | dispatcher はゴーストごと | D3 |
| 5.1 | 流れを速く進めない | Advance・TimedFlow | 流れに `pull` を呼ばない・`FlowId` で選ぶ | P9・W2 |
| 5.2 | 進める途中の区間 | SectionPace | 始まる時の入切だけを見る | P9 |
| 5.3 | 既読スキップモードの区間 | SectionPace・MoveConclude | `Entry::fast` | P9・W2 |
| 5.4 | 返事がパラレルの 1 本 | 変更なしの見込み（`split_reply`・`play_next`） | — | K1 |
| 6.1 | 先頭の印 | HeadLen・Advance | `head_len`・`PlayOrder::Again` | C1・P10 |
| 6.2 | 先頭でない印 | HeadLen | 合図にしない・1 つの印につき警告 1 回 | C1 |
| 6.3 | 一度に出す | Advance | `Haste` の「出し直し」 | P10 |
| 6.4 | 止まる所で止まる | Advance | 区切りの表 | P10 |
| 6.5 | 次へ残さない | Advance | 駆動と一緒に落ちる | P10 |
| 6.6 | 途中の絵を見せない | AgainHold | `begin`・`reached`・`fence_passed`・`blocks`・`while_open`・`HeldFacts` | H1〜H6 |
| 7.1 | 表情と着せ替えの既定 | AgainReset・TextDefaultRoute | `NamingDefaults`・`SurfaceRef::Default` | S1・S2・X2 |
| 7.2 | しまった着せ替え | AgainReset | `discard_stowed` | S1 |
| 7.3 | 前の流れを止める | FlowStop | 流れの通し番号 | P11 |
| 7.4 | 残った指令を捨てる | MoveConclude | `ConcludeTarget::Before` | W3 |
| 7.5 | 変化を終わりへ | MoveConclude・TimedFlow | 同上 | W3 |
| 7.6 | ほかの担当も受け取れる | HeadLen・LedgerRow | 効く印だけを `actor` 0 で全部の受け口へ配る | C1・T1 |
| 8.1 | 進めた記録 | Advance・FastMode | 「Monitoring」の表 | P1・P8・P10 |
| 8.2 | 進めなかった記録 | AdvanceGate・BalloonAdvance | 同上 | F2・I1 |
| 8.3 | 正しい形を報告しない | LedgerRow | 3 行 | T1 |
| 8.4 | 値の誤りの診断 | PlayOrder | `FastModeUnreadable` | C2・T1 |
| 9.1 | 模擬の時刻 | 全部 | 時刻は引数で渡す | 全部の表 |
| 9.2 | 中身と順の一致 | Advance | — | P2・E1 |
| 9.3 | 字と口・時間切れ | Advance | — | E2 |
| 9.4 | 押している間の変化 | BalloonAdvance・AdvanceGate | — | F2・I1・I2 |
| 9.5 | 矢印の後のダブルクリック | ArrowPress | — | I4 |
| 10.1 | 作者向けの説明 | 「記録の更新」 | `doc/play-control.md` | 文書の検査 |
| 10.2 | パラレルの説明 | 同上 | `doc/parallel-script.md` | 文書の検査 |
| 10.3 | 互換の記録 | 同上 | `doc/compat-architecture.md` §8 | 文書の検査 |
| 10.4 | 影響の段 | LedgerRow・「記録の更新」 | `doc/impact-tiers.md` | T1 |
| 10.5 | 網羅台帳 | 「記録の更新」 | — | 文書の検査 |
| 10.6 | SSP で測る | 「測って決める値」 | 実装の 1 番目の作業 | 測りの記録 |
| 10.7 | 実機と pasta への知らせ | 「実機で確かめること」 | — | 実機の記録 |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| PlayOrder・HeadLen・PlayMark | `play_order.rs`・`compile.rs`・`strict.rs`・`check_script_judge.rs` | 命令の読み・先頭の判断・合図の拾い | 3.1, 3.3, 4.4, 4.5, 4.9, 6.1, 6.2, 7.6, 8.4 | — | Service |
| Advance | `fast_forward.rs`・`playback_fast.rs`・`playback.rs`・`drive.rs` | 主のトークを速く進める | 1.1〜1.5, 1.8〜1.11, 3.1〜3.5, 6.3〜6.5, 8.1 | PlayOrder・`WaitTracker` (P0) | State |
| FastMode | `dispatcher.rs`・`playback_fast.rs` | 入切と待ちの解き | 4.1〜4.8, 4.10, 4.11 | Advance (P0) | State |
| SectionPace・FlowStop | `playback.rs`・`playback_fast.rs`・`parallel_flow.rs` | 区間の速さと、前の流れの停止 | 5.1〜5.3, 7.3 | Advance (P0) | State |
| AdvancedNotice | `dola` の `sink.rs`・`runtime.rs`、`strict_tap.rs`・`scope_cue.rs` | 知らせと中継 | 1.4, 1.6, 1.7, 6.6 | — | Event |
| AdvanceGate | `areka-talk/src/wait.rs`・`dispatcher.rs`・`fast_forward.rs` | 伝言と、古いクリックの断り | 2.1, 2.3, 2.10, 2.11, 8.2 | Advance (P0) | Event |
| BalloonAdvance | `balloon_released.rs`・`balloon_pressed.rs`・`choice_drain.rs`・`talk_wait.rs`（areka-runtime） | 押下の控えと「離した」 | 2.1〜2.4, 2.6, 2.8, 2.12 | `click-wait-tag` の BalloonRelease (P0) | Service |
| ArrowPress | `user_break.rs`・`balloon_pressed.rs`・`shell_box_handler.rs` | 選択の記憶を消す | 2.9, 9.5 | — | State |
| MoveConclude | `move_cue.rs`・`frame/move_conclude.rs`・`frame/move_hold.rs`・`frame/drain_resnap.rs` | 飛ばす合図を書いた順に当てる | 1.4, 1.6, 5.3, 7.4, 7.5 | AdvancedNotice (P0) | Event |
| TimedFlow | `frame/{timed_core,timed_window,timed_move}.rs` | 流れごとに変化を飛ばす | 1.6, 5.1, 5.3, 7.5 | MoveConclude (P0) | State |
| TextAdvanced・TextDefaultRoute | `sink.rs`・`actor_held.rs`・`lookahead.rs`・`state_route.rs`・`actor.rs`（areka-emo-text）、`shell_box_assets.rs` | フェードの終わりと、既定の面の行き先 | 1.7, 7.1 | AdvancedNotice (P0) | Event |
| AgainReset | `actor_again.rs`・`actor.rs`・`actor_scope.rs`・`state_cast.rs`・`looper_stage.rs`・`looper_trigger.rs`（areka-seriko）、`assets.rs` | 着せ替えと面の戻し | 7.1, 7.2 | PlayOrder (P0) | Service |
| AgainHold・HeldFacts | `again_hold.rs`・`adapter.rs`・`frame.rs`・`frame/{held_facts,wiring,present_drain,drain_resnap,zorder_drain,window_state,work_area_sync}.rs`・`balloon_visibility_phase.rs`・`lib.rs`・`runtime_boot.rs`、`actor_sink.rs`・`actor.rs`・`output.rs`（areka-seriko）、`sink.rs`・`actor_held.rs`・`actor.rs`（areka-emo-text）、`retained.rs`（areka-actor） | 途中の絵を見せない | 6.6 | AdvancedNotice (P0) | State |
| LedgerRow | `consumer_ledger.rs`・`impact_table.rs` | 担当と影響の段 | 7.6, 8.3, 10.4 | — | State |

### 知らせと伝言

#### AdvancedNotice

```rust
// dola
pub trait CueSink { /* 既存 */
    /// 速く進めた再生が、時刻 `at` までにここまでの合図を配り終えた。既定は何もしない。
    fn advanced(&mut self, at: TimePoint) { let _ = at; }
}
impl CuePlayer {
    /// 登録された全部の受け口へ `advanced` を登録順に配る。状態も時刻も変えない。
    pub fn announce_advanced(&mut self, at: TimePoint);
}
```

- 覆いの `StrictTap` と `ScopeGate` は、中の受け口へそのまま渡す。忘れても黙って動くので、テスト N1 で守る。
- 受けて働くのは `EmoTextSink`・`MoveCueSink`・`AgainHoldSink` の 3 つである。文字の流れ用の複製は何も送らない。

#### AdvanceGate

```rust
// areka-talk
/// 普通のバルーンのクリックで主のトークを進める頼み。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdvanceAsk {
    pub talk_id: TalkId,
    /// 押した時までに、そのトークで解けた待ちの数。
    pub passed: u32,
    pub at: TimePoint,
}
pub enum WaitCause { /* 既存の 4 つ */ Command, FastMode }

// areka-ghost
DispatcherMsg::Advance(AdvanceAsk)
```

- dispatcher は、今のトークと番号が違えば `advance_refused`（`reason` = `replaced`・`no_talk`）を残して捨てる。同じなら `Playback::advance_main` を呼ぶ。
- 開始の門が持っている間のトークは、まだ `active` でないので `no_talk` になる。

### 台本の読みと再生

#### PlayOrder・HeadLen・PlayMark

```rust
// play_order.rs
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlayOrder { FastForward, FastMode(bool), Again }

/// `\![play,…]` がこの 3 つの命令ならその読み。`Err` は `fastmode` の値が `1` でも `0` でもない。
pub fn read_play_order(name: &str, raw_args: &[String]) -> Option<Result<PlayOrder, FastModeUnreadable>>;
/// 値の誤りの点（組み立てと `check_script` が共有する）。
pub fn play_order_point(name: &str, raw_args: &[String]) -> Option<DetectionPoint>;

/// 1 本の先頭に当たる命令の数。この添字より前の出し直しの印だけが効く。
pub(crate) fn head_len<'a>(
    reads: impl Iterator<Item = (&'a Instruction, &'a ParallelRead)>,
) -> usize;

/// 再生機に最後に登録する受け手。直前の `step` が配った、区間の始まりか命令を控える。
pub(crate) struct PlayMark(/* Rc<Cell<Option<Marked>>> */);
pub(crate) enum Marked { Section(TimePoint), Order(PlayOrder) }
```

- 値の照らし方は、流れの表と同じ完全一致にする。`1`・`0` の後ろの引数は見ない。省略・空・`2` は `Err` である。
- `Err` のときは、組み立てが `warn!`（`fast_mode_unreadable`・`raw` = 書かれた値）を残す。合図は残るが、`PlayMark` が命令にしないので入切は変わらない。
- 検出点は 1 つ足す。

| 点 | 種類 | 文面 | 出る条件 |
|---|---|---|---|
| `FastModeUnreadable` | `unreadable_argument` | `the read-skip mode takes 1 or 0; playback keeps the current mode` | 主のトークの `\![play,fastmode]` の値が `1` でも `0` でもない |

- `PlayMark` は今まで区間の在る台本にだけ登録していた。これからはいつも登録する。1 件ずつ進めて毎回取り出すので、控えは 1 つで足りる。

#### Advance

```rust
// fast_forward.rs（純粋）
/// 次の項目の時刻が `now` より後なら、その差だけ起点を前へ動かす。待っている・終わった再生機には何もしない。
pub(crate) fn pull(player: &mut CuePlayer, now: TimePoint);

/// 主のトーク 1 本の、速く進める印。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Haste { /* once: bool, again: bool */ }
impl Haste {
    pub(crate) fn ask(&mut self);
    pub(crate) fn replay(&mut self);
    pub(crate) fn is_on(self, fast_mode: bool) -> bool;
    /// 区切りに着いた。止まる所なら「進める」の印を下ろす。
    pub(crate) fn reached(&mut self, state: &CuePlayerState);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdvanceSource { Click { passed: u32 }, Command }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdvanceVerdict { Run, ResolveWait, Refuse(AdvanceRefusal) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum AdvanceRefusal { NoMain, NotStarted, WaitsChanged, Waiting, ChoiceWait, ReplyWait }
/// `state` は始まっていなければ `None`、`passed` は今までに解けた待ちの数。
pub(crate) fn judge_advance(
    source: AdvanceSource, state: Option<&CuePlayerState>, passed: u32, reply_wait: bool,
) -> AdvanceVerdict;

// playback_fast.rs
impl<D> Playback<D> {
    /// 既読スキップモードの入切を呼び手と共有する。
    pub fn with_fast_mode(self, shared: Rc<Cell<bool>>) -> Self;
    /// クリックで主のトークを進める。
    pub fn advance_main(&mut self, ask: AdvanceAsk);
}

// drive_wait.rs（WaitTracker に足す読み口）
pub(crate) fn passed(&self) -> u32;
pub(crate) fn current(&self, talk: TalkId, player: &CuePlayer) -> Option<TalkWaitRef>;
/// 続きの命令の待ちを解いた後の `WaitForRelease` に居るか。
pub(crate) fn awaits_reply(&self, player: &CuePlayer) -> bool;
```

`judge_advance` は、上から順に最初に当たった行を答える。

| 状態 | クリック | 命令 |
|---|---|---|
| 主のトークが無い | `NoMain` | `NoMain` |
| 始まっていない | `NotStarted` | `NotStarted` |
| `WaitForInput` | `Waiting` | `ResolveWait` |
| `WaitForChoice` | `ChoiceWait` | `ChoiceWait` |
| 返事待ち | `ReplyWait` | `ReplyWait` |
| 解けた数が違う | `WaitsChanged` | — |
| そのほか（`--event=` の移動を待つ間を含む） | `Run` | `Run` |

- `ResolveWait` は、今の待ちの番号と理由 `Command` で `WaitTracker::resolve` を呼ぶ。`Haste` は立てないので、続きはふつうの速さで出る（3.2）。
- `Run` は `Haste::ask` の後、`advance` を呼ぶ。`--event=` の移動を待つ間なら、その場で `announce_advanced` を配り、窓を行き先へ着かせる。
- `WaitTracker` の「待ちの始まりと時間切れを見る手」（`after_tick`）は、今までどおり刻みの後に呼ぶ。既読スキップモードで解く前にも 1 回呼び、始まりと終わりの記録の組を保つ。
- `BreakTrail` の計算は変えない。残りの項目の数と、その時の起点を使うからである。

#### FastMode・SectionPace・FlowStop

- `DispatcherState::fast_mode: Rc<Cell<bool>>` は、起動の時に偽で作る。`new_playback` が複製を渡し、panic の後の作り直しでも同じ物を渡す。閉じる時に真なら、`fast_mode_changed`（`cause` = `closed`）を残す。
- 命令 `FastMode(on)` は、値が変わる時だけ記録する。偽へ替わった時に、主のトークがほかの印で速く進んでいなければ、その場で主のトークへ `announce_advanced` を配る。
- 流れの列の要素 `Entry` に `fast: bool` を足す。真にするのは、既読スキップモードが入っている間に始まった、主のトークの区間だけである。後から入切が変わっても動かさない。
- 速く進める区間は、始める時に、区切りか末尾まで続けて配る。だから、区間のタグは、主のトークで区間の後ろに書いたタグより先に当たる。`--event=` の移動で止まれば、解けた後に続きを同じに進める。
- `Main` に `flows_before: u64` を足し、`start_main` の時の次の通し番号を入れる。命令 `Again` では、通し番号がこれより小さい流れを `ParallelEndReason::Stopped` で終える。

### 位置の指令と時間つきの変化

#### MoveConclude

```rust
// move_cue.rs
PositionCue::Conclude { target: ConcludeTarget, at: TimePoint }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConcludeTarget {
    /// この流れが始めた変化。
    Flow(FlowId),
    /// 出し直しの印: `talk` 自身とその区間のほかの、全部の流れの変化。流れの残った指令は捨てる。
    Before { talk: TalkId },
}
impl ConcludeTarget { pub(crate) fn covers(self, flow: Option<FlowId>) -> bool; }

// frame/move_conclude.rs
/// `Conclude` ごとに切って、前から順に `apply` へ渡す。最後の切れ端は空でも渡す。
pub(super) fn each_segment(
    wiring: &RuntimeWiring, arrived: Vec<PositionCue>, apply: impl FnMut(Vec<PositionCue>),
);
```

- `MoveCueSink` は `unsettled: bool` を持つ。時刻の印を持つ指令を送ると立ち、`Flow(自分の流れ)` の `Conclude` を送ると下りる。送るのは、`unsettled` が真で、起点が前へ動いた知らせ（`delta` が負）か `advanced` を受けた時だけである。
- 待ちを解いた時の知らせは起点を後ろへ動かすので、送らない。
- 主のトークの `\![play,again]` の合図では、`Before { talk }` をいつも送る。流れを止めるのはこの合図を配った後なので、止めた流れの指令は必ず `Before` より前に、流れの終わりの知らせ `ParallelEnded` は必ず後に並ぶ。
- `each_segment` は、切れ端を当てた後に `Conclude` を次の順で当てる。⑴ 預かりの中で `covers` が真の指令の長さを 0 にする。`Before` では、対象の流れの指令を捨て、札は `discard_stopped` で片付ける。⑵ `TimedWindows` へ `TimedRequest::Conclude` を渡す。
- 切れ端ごとに判定を呼ぶので、`move_talk_ends_seen` は呼ぶたびに元の値へ戻してから渡す。戻さないと、同じ巡の後の切れ端の指令が、次のトークの終わりまで待つ。
- 切れ端の無い巡は、今と同じに 1 回だけ判定する。
- `at` がフレームの時刻より後なら、そのフレームでは移動が着いたと決まらず、次のフレームで着く。`MoveCueSink` は線へ入れた後に次のフレームを起こすので、必ず次が来る。

#### TimedFlow

```rust
pub struct Transition { /* `talk` の代わりに */ pub flow: Option<FlowId> }
impl TimedCore {
    /// `hit` が真の流れの変化を全部終わりの値へ飛ばし、飛ばした数を返す。
    pub fn conclude_flows(&mut self, hit: impl Fn(FlowId) -> bool, at: TimePoint) -> usize;
}
TimedRequest::Conclude { target: ConcludeTarget, at: TimePoint }
```

- dola へ渡す印は、変化を始めるたびに 1 ずつ増やす番号にする。`TimedCore` が変数ごとに印と流れを覚え、当たった物の印を 1 つずつ `conclude_tagged` へ渡す。
- `TimedWindows::conclude_talk`（中断）は、`Main(talk)` だけに当たる条件で同じ口を呼ぶ。番号 0 と、印の無い変化は、今と同じに飛ばさない。
- `TimedRequest::Conclude` は、時刻 `at` に飛ばした後、倍率と透明度の今の値をその場で確定する。同じ巡で次に始まる変化が、終わりの値から始まるようにするためである。移動は、次の移動の始まりか相の終わりの `arrived` が、着いたとして確定する。
- 知らせ `OnMoveComplete`・位置の記憶・区切りの解き方は、ふつうに着いたときと同じ道を通る。

### 文字の層と seriko

#### TextAdvanced・TextDefaultRoute

- `TextMsg::HoldMark(番号)` は、受け取った時に最後の番号を控えて次のフレームを起こすだけで、当てる列には入れない。`EmoTextSink::send_hold_mark` は「合図を送った」の印を立てないので、`AgainHoldSink` の複製が落ちても `TalkEnded` は出ない。
- `TextMsg::Advanced(at)` は、時刻 `at` の物として合図と同じ列に並ぶ。当てる時に `TextLayerState::finish_fades` を呼ぶ。後から届く字はふつうにフェードする。
- `SurfaceRef` に `Default` を足す。結線の閉包は、`NamingDefaults` のそのスコープの候補のうち、シェルに在る最初の面を返す。無ければ `Unresolved` を返す。
- `route_cue` は、`\![play,again]` の合図で、サーフェスの番号を持つ全部のスコープの行き先を `Default` で決め直す。番号の無いスコープ（`\s[-1]` で隠した人を含む）は変えない。先渡しの空回しも同じ関数を通るので、折り返しの計算と食い違わない。

#### AgainReset

```rust
// actor_scope.rs
/// スコープの既定の面（候補のうち、今のシェルに在る最初の面）。名指しと出し直しが使う。
pub(super) fn default_surface(loop_runtime: &LoopRuntime, scope: &ActorKey) -> Option<u32>;
// state_cast.rs
/// 面の指令を 1 度でも受けたスコープと、今表示しているか（スコープの昇順）。
pub(crate) fn decided_scopes(&self) -> Vec<(ActorKey, bool)>;
// actor_again.rs
pub(super) fn on_again<O: SurfaceOutput>(
    states: &mut ScopeStates, loop_runtime: &mut LoopRuntime, out: &mut O, cue: &TalkCue,
);
```

`on_again` は次の順で行う。

1. `ScopeStates::discard_stowed` を呼ぶ。名札は残る（7.2）。
2. 面の指令を 1 度でも受けた全部のスコープ（`decided_scopes`）の着せ替えを、`replace_dress(scope, ScopeDress::default())` で既定へ戻す。登場の腕（`actor_cast.rs:55-66`）と同じに `bind_arm::redress` で包み、着せ替えを鍵にしたアニメーションの止めと始めも行う。隠れているスコープでは、状態だけが変わり、絵は出ない。
3. 表示中のスコープだけ、面を `default_surface` へ替える（`show_shell`）。候補がシェルに無ければ、面を変えずに `warn!`（`again_default_surface_missing`）を残す。
4. 文字の層と同じ規則で、`talk` の字の数えの行き先と、`\s` の控えを既定の面へ替える。

- `naming_defaults`（`assets.rs:520`）は、スコープ 0 と 1 の候補も必ず `written` に載せる。名指しの既定の面はスコープ 2 以降でしか使わないので、今の動きは変わらない。
- 台本が `\p[n]` で名指しただけで、`\s` を 1 度も書いていないスコープは、seriko では既定の面が出ているが、文字の層は番号を持たない。このときの字は、今と同じに普通のバルーンへ出る。

### 途中の絵を見せない仕組み

#### AgainHold・HeldFacts

```rust
// again_hold.rs
pub const HOLD_LIMIT: TimeSpan = TimeSpan::from_millis(500);

/// 席ごとに 1 つ。dispatcher・seriko・UI の 3 つのスレッドが複製を持つ。
#[derive(Clone, Default)]
pub struct AgainHold(/* Arc<Mutex<Option<Closed>>> */);
/// 閉じている間の印。
struct Closed {
    talk: TalkId,
    /// 最初に止めたフレームの時刻（次の出し直しへ引き継ぐ）。
    since: Option<TimePoint>,
    reached: Option<TimePoint>,
    fence: bool,
    abandoned: bool,
}
impl AgainHold {
    /// 閉じる。もう閉じていれば、`since` だけを残して印を作り直す。
    fn begin(&self, talk: TalkId);
    /// 次の 3 つは、番号が今の `talk` と同じときだけ印を書き、次のフレームを起こす。開きはしない。
    fn reached(&self, talk: TalkId, at: TimePoint);
    fn abandon(&self, talk: TalkId);
    pub(crate) fn fence_passed(&self, talk: TalkId);
    /// `\![embed]` の続きへ番号を引き継ぐ。閉じていて番号が `from` と同じで、中断が無いときだけ真。`reached` と `fence` は消し、`since` は残す。
    fn carry(&self, from: TalkId, to: TalkId) -> bool;
    /// 席の相の頭でだけ呼ぶ。開く時は、ここで印を消して `Opened` を返す。
    pub(crate) fn blocks(
        &self, frame_now: Option<TimePoint>, text_mark: Option<TalkId>, seat: GhostSeatId,
    ) -> HoldAnswer;
    /// 開いている間だけ `take` を呼ぶ。鍵を持ったまま呼ぶので、途中で始まりが割り込まない。
    pub(crate) fn while_open<T>(&self, take: impl FnOnce() -> T) -> Option<T>;
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HoldAnswer { /** 閉じていない */ Open, Blocked, /** この判定で開いた */ Opened }

/// 受け口の列の末尾に置く。seriko と文字の送り口の複製を持つ。
pub struct AgainHoldSink { /* hold, seriko: SerikoSink, text: EmoTextSink, talk, armed */ }

// frame/held_facts.rs
#[derive(Default)]
pub(super) struct HeldFacts { /* work_area: Option<SnapshotChange>, retargeted: Option<Retargeted> */ }
impl HeldFacts {
    pub(super) fn keep(&mut self, work_area: Option<&SnapshotChange>, retargeted: &Retargeted);
    /// 預かりが在れば、このフレームの分と合わせて取り出す。無ければ `None`（呼び手は引数のまま使う）。
    pub(super) fn release(
        &mut self, work_area: Option<&SnapshotChange>, retargeted: &Retargeted,
    ) -> Option<(Option<SnapshotChange>, Retargeted)>;
}
```

- `run_seat_phases` の頭で `blocks` を見る。`Blocked` なら、`HeldFacts::keep` と `refresh_after_device_change` だけを行って戻る。ほかの席は回す。`Opened` なら、表示の線に在る件数（`RetainedReceiver::len`）だけ、そのフレームの取り出しの上限を上げる。
- `AgainHoldSink` は、`preview` に `\![play,again]` の合図が在れば `begin` を呼ぶ。`advanced` を最初に受けた時に、文字へ印、seriko へ仕切りを送ってから `reached` を呼ぶ。`reached` の前に落ちたら `abandon` を呼ぶ。
- 列の末尾に置くのは、`advanced` をほかの受け口より後に受けるためである。`preview` は、全部の受け口の登録が済むまで合図が配られないので、末尾でも最初の合図より前に届く。
- 出し直しでない 1 本では、`preview` に印が無いので `begin` を呼ばず、仕切りも印も送らない。

**起こし忘れの守り**: 印を書いてから `TickWaker::wake` を呼ぶ。判定が先に走っても、後から立った旗で次のフレームが来る。文字の印は、控えてから起こす。閉じている間のフレームは、毎回 `wake_at(最初に止めた時刻 + 上限)` を預け直す。預けられる期限は全体で最も早い 1 つだけで、到来すると消えるからである。`begin` も起こすので、相の途中で閉じたときも、次のフレームが上限の起点を決める。⑷ だけが足りないときは、`wake` で次のフレームを頼む。

**鍵の順**: `while_open` の中では `RetainedReceiver` の鍵を取る。逆の順で 2 つを重ねて持つ所は無い。`PresentBridge` は、線へ入れ終えて受け口の鍵を放してから `fence_passed` を呼ぶ。`while_open` の中では、集めるだけにし、当てない。

### UI の側

#### BalloonAdvance

```rust
// balloon_released.rs（click-wait-tag の WaitPress・judge_balloon_release を広げる）
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PressAim { Wait(TalkWaitRef), Advance { talk: TalkId, passed: u32 } }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct BalloonPress { pub aim: PressAim, pub consumed: bool }
/// 今、押せば何になるか。待ちが在れば `Wait`、話している最中なら `Advance`、ほかは `None`。
pub(crate) fn aim_now(
    wait: Option<TalkWaitRef>, talking: bool, shown: Option<TalkId>, passed: impl Fn(TalkId) -> u32,
) -> Option<PressAim>;
pub(crate) fn judge_balloon_release(
    held: bool, press: Option<BalloonPress>, left: LeftDrag, inside: bool, now: Option<PressAim>,
) -> Result<PressAim, ReleaseReject>;

// areka-runtime/src/talk_wait.rs
impl TalkWaitDesk { /// そのトークで解けた待ちの数（知らない番号は 0）。
    pub fn passed(&self, talk: TalkId) -> u32; }
// choice_drain.rs
impl ChoiceForwarder { pub(crate) fn send_advance(&self, ask: AdvanceAsk) -> bool; }
```

- 押した時と離した時の `aim_now` が同じときだけ働く。違えば `ReleaseReject::AimChanged` で、`Wait` にも `Advance` にもしない（2.3）。`click-wait-tag` の `WaitChanged` は、これに置き換わる。
- 判定の順・引きずり・メニューの門・`consumed` の決め方は `click-wait-tag` のままにする。
- 話している最中かは `UserBreakWiring::talking`、番号は `RuntimeWiring::shown_talk_id` から引く。番号が無ければ控えを作らない。
- 選択肢の待ちと返事待ちでは、UI は `Advance` を送り、再生の側が断る。
- 箱と絵の道は `AdvanceAsk` を作らない（2.7）。

#### ArrowPress

- `UserBreakWiring::forget_selection(&mut self)` を足し、`prev_press_selected` を偽にする。普通のバルーンの矢印（`balloon_pressed.rs:88`）と箱の矢印（`shell_box_handler.rs:226`）が、押下を使い切って戻る前に呼ぶ。

#### LedgerRow

- `("play", Some("fastforward"))`・`("play", Some("fastmode"))`・`("play", Some("again"))` を `ScriptCompile` で足す。`click-wait-tag` の `("play", Some("next"))` と並ぶ。
- `consumer_ledger_agreement_tests.rs` は、担当が組み立ての行を「どの受け口にも届かない」と見る。`\![play,again]` だけは `MoveCueSink` にも届くと、テストの中の 1 か所に理由つきで書く。`sound-canon-tags` と `backlog-marks-rollback` は、行を足さずに同じ所へ受け口を足す。

## 測って決める値

実装の 1 番目の作業で、Windows の PC で開発者の許しを得て SSP を測る。仮の答えと違えば、開発者に諮る（10.6）。どの答えが外れても、起点を寄せる仕組みは変わらない。

| 測る点 | 仮の答え | 違ったときに直す所 |
|---|---|---|
| ⑴ 1 回のクリックで残りの全部が進むか、今の待ち 1 つだけが飛ぶか | 次の止まる所か 1 本の終わりまで進む | `Haste::reached`（下ろす条件に「待ちの合図を 1 つ越えた」を足す） |
| ⑵ ダブルクリックの 1 打目で進むか、その後に届くイベント | 1 打目で進む。話が終わっていれば `OnBalloonClose`、続いていれば `OnBalloonBreak` | `BalloonPress` の `consumed` と、`aim_now` |
| ⑶ 押した時と離した時のどちらで進むか、引きずったときに進むか | 引きずらずに離した時に進む | `judge_balloon_release`（`click-wait-tag` の要件 3.1・3.2 と同時に直す） |
| ⑷ 音とアニメーションの終わりを待つ待ちが飛ぶか | どちらも飛び、音とアニメーションは続く | 「次の区切りへ進める手順」の表に、止まる行を足す（`sound-canon-tags`・`anim-script-control` へ申し送る） |

areka の Windows の実行で確かめる値は次のとおりである。

| 確かめる事 | 仮の答え | 違ったときに直す所 |
|---|---|---|
| 出し直しで絵を止めてから開くまでの時間（`again_hold_opened` の `held_ms`） | 100 ミリ秒より短い | `HOLD_LIMIT`。ふだんの出し直しで上限に当たるなら、値を変える前に止めて開発者へ報告する |
| 合図が数百・字が数千の台本を進めたときの、文字の層と seriko の手間 | 1 フレームに収まる | 続けて届いた起点の知らせを、受け手でまとめて当てる |

## Error Handling

| 起きること | 扱い |
|---|---|
| dispatcher へ進める伝言を送れない | `warn!`（`advance_send_failed`）。ゴーストが止まる途中なので、何もしない |
| 古いクリック・進める物の無い命令 | `debug!`（`advance_refused`）を理由つきで残して捨てる。話は止めない |
| 続きの解きが来ない（`--event=` の移動で SHIORI が止まった） | 今と同じ。`Haste` は残るが、終了と置き換えで駆動と一緒に落ちる |
| 位置の指令の線が切れている | 今の `MoveCueSink` の送りの失敗と同じ記録を残す |
| seriko が止まり仕切りが来ない・文字の印を受け取れない（文字の層が借用中で落とした、取り出しが止まった） | 500 ミリ秒で開く |
| フレームの時刻が無い | `AgainHold` は止めずに開く（`again_hold_timeout` の `missing` = `frame_time`） |
| 閉じている間に作業領域かお座りの相手が変わった | `HeldFacts` に預け、開いたフレームで 1 回だけ窓を置き直す。預かっていた窓が消えていれば、今の相が飛ばす |
| 閉じている間に拡大率が変わった | 預けない。拡大率の相が持つ `SystemState` が、次に回った時に変化を拾う |
| 席の相を飛ばしている間にゴーストを降ろした | 席と一緒に落ちる。終了の判定は席の相より前に在るので、遅れない |
| `AgainHold` の鍵が毒になった | 中身を取り出して続ける（`adapter.rs` の荷物の置き場と同じ） |
| 再生の panic | 今と同じ。受け口が落ちるので、`AgainHold` は次のフレームで開く。既読スキップモードは残る |

### Monitoring

| 記録 | 詳しさ | 欄 | 出す所 |
|---|---|---|---|
| `main_talk_advanced` | `info!` | トークの番号・`cause`（`click`・`command`） | `playback_fast.rs` |
| `advance_refused` | `debug!` | 番号・`cause`・`reason`（`no_talk`・`replaced`・`no_main`・`not_started`・`waits_changed`・`waiting`・`choice_wait`・`reply_wait`） | `playback_fast.rs`・`dispatcher.rs` |
| `balloon_click_not_wait`（`click-wait-tag`） | `debug!` | `reason`（`ReleaseReject` の語・`aim_changed` を足す）。控えの無い時は出さない | `balloon_released.rs` |
| `fast_mode_changed` | `info!` | 番号・`on`・`cause`（`command`・`closed`） | `playback_fast.rs`・`dispatcher.rs` |
| `fast_mode_unreadable` | `warn!` | 書かれた値 | `compile.rs` |
| `again_talk_began` | `info!` | 番号・止めた流れの数・`cause`（`command`） | `playback_fast.rs` |
| `play_again_not_first` | `warn!`（1 つの印につき 1 回） | — | `compile.rs` |
| `again_default_surface_missing` | `warn!` | スコープ・候補 | `actor_again.rs` |
| `again_hold_timeout` | `warn!` | 席・番号・`missing`（`stop`・`display`・`text`・`frame_time`） | `again_hold.rs` |
| `again_hold_opened` | `debug!` | 席・番号・`held_ms`（最初に止めたフレームから開いたフレームまでの時間。上限と同じ起点で数える。止めたフレームが無ければ 0） | `again_hold.rs`。4 つの条件がそろって開いた時だけ |
| `again_flow_moves_dropped` | `info!` | 捨てた数 | `frame/move_conclude.rs` |
| `timed_talk_concluded`（今の記録） | `info!` | 席・対象・飛ばした数 | `frame/timed_window.rs` |

どれもメッセージボックスを出さない。

## Testing Strategy

どのテストも時刻を引数で渡し、実機の時計・画面・SHIORI・スレッドの早さに頼らない。再生のテストは `playback_tests.rs` の足場、層をまたぐテストは `same_script_test_support.rs` の足場を使う。

### 単体テスト

| 番号 | テストの名前 | 確かめること | 要件 |
|---|---|---|---|
| C1 | `again_mark_takes_effect_only_in_the_head` | 「出し直しの印の先頭」の表の全行。効かない印は合図が 0 件で、警告が 1 つの印につき 1 件（2 つなら 2 件）。`\![*]` の後の印は効く（`backlog-marks-rollback` と同じ答え）。`\p[99999]` の後の効く印の `actor` が 0 | 6.1, 6.2, 7.6 |
| C2 | `fast_mode_value_table` | `1`・`0`・省略・空・`2`。組み立てと `check_script` の点が同じ | 4.9, 8.4 |
| F1 | `pull_moves_only_a_future_item` | 前・同じ・後の時刻、待ちの間、項目が尽きた後 | 1.1 |
| F2 | `judge_advance_table` | 上の表の全部の組 | 2.3, 2.11, 3.4, 8.2, 9.4 |
| N1 | `advanced_passes_through_both_covers` | `StrictTap` と `ScopeGate` | 1.7, 6.6 |
| P1 | `advance_runs_to_the_next_stop_once` | 次の刻みの前に中断すると、中断位置が出た字の終わりになる。`\0長い台詞です。\w9続き。\xつぎの頁。` の途中。後ろの字はふつうの間隔。記録 1 件 | 1.1, 1.3, 1.10, 8.1 |
| P2 | `advanced_and_plain_playback_deliver_the_same_cues` | 合図の中身と順が同じ。速い方の発火時刻が全部「今」 | 1.2, 1.5, 9.2 |
| P3 | `advance_continues_after_a_released_move` | `--event=` の移動で止まり、解いた後に同じ止まる所まで進む | 1.4 |
| P4 | `choice_wait_counts_from_the_advanced_time` | `ChoiceWaiting::display_end` が進めた時刻 | 1.9 |
| P5 | `plain_scripts_play_as_before` | 既存の見本で、合図・起点の知らせ・記録が変わらない | 1.11 |
| P6 | `fast_forward_order_table` | 流れから・自分から・待ちの間・選択の間・返事待ち・主のトークなし。次の 1 本を進めない | 3.1〜3.5 |
| P7 | `fast_mode_passes_waits_and_stops_at_choices` | `\x`・続きの命令・選択肢。待ちの印の「入る」と「出る」が 1 組ずつ | 4.1〜4.3 |
| P8 | `fast_mode_takes_effect_where_written` | 入る・切るの前後の字、流れからの入切、待ちの間に入ったとき、記録 | 4.4〜4.6, 8.1 |
| P9 | `sections_and_flows_keep_their_pace` | 進める途中の区間はふつう、既読スキップモードの区間は一度、走っている流れは変わらない | 5.1〜5.3 |
| P10 | `again_talk_is_instant_across_waits_only_once` | 印の後ろ・待ちの後ろが一度に出る。次の 1 本はふつう。記録 | 6.1, 6.3〜6.5, 8.1 |
| P11 | `again_stops_only_older_flows` | 前の 1 本・前の区間を止め、印より前に書いたこの 1 本の区間と、後から届いた 1 本を残す | 7.3 |
| D1 | `advance_message_table` | 番号違い・門が持つ開始・起動と終了の挨拶・待ちの解けた数の違い | 2.1, 2.3, 2.10, 2.11 |
| D2 | `fast_mode_chain_yields_to_other_messages` | 続きの命令で 1 本が続く間に、中断と終了の伝言が次の 1 本より先に捌かれる | 4.2, 4.10 |
| D3 | `fast_mode_lifetime` | 終わり・置き換え・中断・panic・シェルの切り替え・バルーンの切り替えで残り、作り直した dispatcher と、ほかのゴーストでは切。切り替えの 2 行は、`areka-session` の切り替えの足場で見る | 4.7, 4.8, 4.11 |
| W1 | `conclude_lands_as_a_normal_end` | 位置・倍率・透明度・`OnMoveComplete`・位置の記憶。`at` がフレームの時刻より後なら次のフレームで着く | 1.6 |
| W2 | `conclude_selects_by_flow` | 主のトーク・区間・ほかの 1 本。中断の `conclude_talk` は今と同じ | 1.6, 5.1, 5.3 |
| W3 | `again_drops_held_moves_and_concludes_older_changes` | 預かりの指令・札・前の主のトークの変化・この 1 本の区間 | 7.4, 7.5 |
| W4 | `conclude_keeps_the_written_order` | `\![move,…,1000]` を 2 つ続け、2 つ目が自分基準。`\![play,fastmode,0]` の後の `\![moveasync]` はふつうの速さ。預かりの中の移動。同じ巡の後の指令が待たされない | 1.4, 1.6 |
| X1 | `advanced_settles_fades_and_motion_of_arrived_glyphs` | 届いた字は不透明で定位置。後から届く字はフェードする | 1.7 |
| X2 | `again_routes_text_by_the_default_surface` | 既定の面に箱が在る・無い・隠れたスコープ・`\p[n]` で名指しただけのスコープ（普通のバルーンのまま）。空回しと本番の行き先が同じ | 7.1 |
| S1 | `again_resets_dress_and_surface` | 表示中・隠れたスコープ、しまった着せ替え、名札。面は既定のままで、着せ替えに付いた動きだけが在るスコープ（動きが止まる） | 7.1, 7.2 |
| S2 | `default_surface_covers_scope_zero_and_one` | descript に在る・無い・シェルに無い・合成シェル | 7.1 |
| H1 | `hold_opens_only_at_the_head_when_four_facts_meet` | 着いた・仕切り・文字の印・フレームの時刻の全部の順と、1 つずつ欠けた行。前の 1 本の仕切りと印では、同じ時刻でも開かない。頭の判定を呼ぶまで `while_open` は偽。開いた記録が 1 件で、時間が合う | 6.6 |
| H2 | `hold_opens_on_limit_and_on_drop` | 499 と 500 ミリ秒、着く前に受け口が落ちたとき、着いた後の中断、出し直しが続いたときの上限の起点、フレームの時刻が無いとき、記録、起こしの予約の預け直し | 6.6 |
| K1 | `parallel_reply_to_play_next_ends_the_talk` | 今の話が終わり、流れが始まる。続きの 1 本の印が付かない | 5.4 |
| I1 | `balloon_release_table`（`click-wait-tag` の表を広げる） | 押した時と離した時の組・引きずり・右と中・選択の行・番号なし | 2.1〜2.3, 2.8, 2.12, 8.2, 9.4 |
| T1 | 担当の表・影響の段・`check_script`・検出点の表のテスト | 正しい 4 つの綴りで診断 0 件・段は低・`again` は `MoveCueSink` にも届く | 7.6, 8.3, 8.4, 10.4 |

### 結合テスト

| 番号 | 確かめること | 要件 |
|---|---|---|
| E1 | 字・`\s`・着せ替え・`\![raise,…]`・`\-` を含む台本を、ふつうの速さと速く進めた再生で比べる。seriko のアニメーションの始まりが、進めた時刻になる。進める前から動いているアニメーションは、止まりも早まりもせずに続く | 1.5, 9.2 |
| E2 | dispatcher から文字の層・seriko・寿命まで通す。進めた後の字と口の時刻が同じで、口は 1 回だけ動き、バルーンの時間切れは進めた時刻から数える | 1.8, 1.9, 9.3 |
| H3 | 席の相に、出し直しの 1 本の指令を 1 件ずつ、フレームを挟みながら届ける。開くまで絵の書き込みが 0 件で、開いたフレームで全部当たる。ほかの席は回り続ける。途中の絵が出るのは、要件 6.6 の 4 つの例外の行だけであることを、例外ごとの行と、例外の無い行で見る | 6.6 |
| H4 | 相の途中で始まりを割り込ませる。後ろの 5 つの取り出しが何も取らない | 6.6 |
| H5 | 1 フレームの相の途中で、始まり・着いた・仕切りを全部済ませ、文字だけを次のフレームで届ける。文字がそろうまで絵の書き込みが 0 件。席が 2 つの場合、フレームの時刻が `at` より前の行、開いた時に表示の指令が 1,024 件を越える行も見る | 6.6 |
| H6 | 閉じている間に、作業領域の変化を 2 回とお座りの相手の変化を渡す。開いたフレームで窓が 1 回だけ置き直され、最後の作業領域に合う。元へ戻る変化では、辺に吸着する窓を置き直さない。装置の作り直しも失われない。閉じている間に来た窓の置き直し・拡大率・モニターの変化・バルーンの時間切れ・シェルの切り替えが、開いた後に全部効く | 6.6 |
| I2 | ダブルクリック: 話が続くときは中断、1 打目で終わるときは `OnBalloonClose`、`nouserbreakmode` では 2 打とも進める | 2.4〜2.6, 9.4 |
| I3 | 話の途中に箱と絵をクリックする。`OnMouseClick` だけが送られる | 2.7 |
| I4 | 選択肢 → 矢印 → 矢印の外のダブルクリック。普通のバルーンは `OnBalloonClose`、箱はシェルへ届く | 2.9, 9.5 |

音とアニメーションの終わりを待つ待ち（1.3）と `\t` の区間（2.10）は、それを作る spec が後に着地したときに確かめる（9.1）。

### 実機で確かめること（要件 10.7）

普通のバルーンのクリック、箱のクリックに SHIORI が `\![parallel]\![play,fastforward]` を返す形、既読スキップモードの続きの命令、出し直しの印の 4 つを見る。出し直しは画面を録画し、途中の絵が無いことをコマ送りで見る。絵を止めてから開くまでの時間を記録 `again_hold_opened` の `held_ms` で測り、`HOLD_LIMIT` を確定する。結果はこの spec のフォルダに残す。

## Performance & Scalability

- 速く進めていない再生で増える仕事は、1 件ごとの真偽の比べと、`PlayMark` の比べだけである。
- 起点の知らせは、台本の時刻の違う合図の数だけ出る。受け手は 1 件ごとに全部の字を見るので、手間は合図の数と字の数の積になる。実装の時に測る（上の表）。
- `AgainHold` は、フレームごとに鍵を 6 回取る。競うのは、出し直しの 1 本の始まりと終わりだけである。

## 記録の更新

`doc/ssp-mcp/areka-tools.md` と `doc/impact-tiers.md` は、テストが読んで列挙と比べるので、コードと同じタスクで直す。ほかは実装の最後に行う。

| 文書 | 直す所 |
|---|---|
| `doc/play-control.md`（新規）・`doc/README.md` の表 | 3 つの命令の綴り・書ける所・例・飛ばす物と飛ばさない物・切れる時・途中の絵が見える 4 つの場合。`sakura-embed-directive` のコードが在れば、`\![embed]` で返事を待つことと、越える数が 1 つまでであること |
| `doc/parallel-script.md:69` | `\![play,fastforward]`・`\![play,fastmode,…]` を、働きの在る命令の表へ移す |
| `doc/compat-architecture.md` §8 | 普通のバルーンのクリックで進めること、箱のクリックでは進めないこと、ダブルクリックの 1 打目で残りの `\![raise,…]` や `\-` も実行されること、1 打目で終わると `OnBalloonClose` になること、3 つの命令。「設計の討議で決めた事」の 8 件の見え方。測った SSP の版と答えを添える。`sakura-embed-directive` のコードが在れば、`\![embed]` の継ぎ目の決まりのうち見える物（J2・J3・J7・J8）も書く |
| `doc/impact-tiers.md` | 段「低」に 3 行 |
| `doc/ssp-mcp/areka-tools.md` | 検出点と文面の表に 1 行 |
| `book/src/usage.md` | 話の途中のクリックで先へ進むこと |
| `doc/ukadoc-coverage/` | 実装を始める時に、この spec の行が在れば持ち主と注記を直す |
| pasta | spec の名前・入った版・要件 2.1 の動きと、取り決めの「待ちの間のクリックと入力」の文（要件の P8）に「普通のバルーンを除く」を足す頼み |

## ほかの spec との合わせ方

| 相手 | 合わせ方 |
|---|---|
| `click-wait-tag`（設計済み・先に着地） | 同じ時に実装しない。同 spec の `WaitTracker`・`TalkWaitDesk`・`Fence`・`judge_balloon_release` を広げる |
| `backlog-marks-rollback`（設計済み） | `head_len`・警告 `play_again_not_first`・担当の表の行 `("play", Some("again"))` は、先に着地した側が `areka-sakura` と `areka-runtime` に 1 つずつ作り、後の側が使う。行を 2 つ足すと、表を組む時に panic する。同 spec の受け口は、合図が来れば効く印とみなす |
| `backlog-canon-store`（設計済み） | 合図を飛ばさずに順に配るので、同じ項目が貯まる。同 spec の受け口は `advanced` を上書きしない |
| `sakura-time-directives`（設計済み） | `\_q` の字の時刻は、同 spec が時刻の表に直すときに決める。長さ 0 の字も、この spec の手順では「今」の項目として進む。`head_len` は長さでなく命令の種類で見るので、`\_q` の中の字も先頭を終わらせる。同 spec が足す `Instruction` の腕を `head_len` に書く |
| `sound-canon-tags`・`anim-script-control`・`talk-flow-tags` | 足す区切りと待つ命令は、「次の区切りへ進める手順」と「出し直しの印の先頭」の表に行を足し、速く進めている時は `now` で解く。`talk-flow-tags` の `\__w[時間]` は長さを持つ合図なので、足す物は無い。`anim-script-control` の待ちは、`--event=` つきの同期の `\![move]` と同じ `WaitForRelease` で、受け口が 1 回だけ使う札 `ReleaseGuard` で解く（同 spec の設計の Revalidation Triggers）。後に着地した側は次の 2 つを足す。⑴ 区切りの種類を控え、飛ばす待ち（音・アニメーション）と、解けるまで待つ待ち（`--event=` の移動・返事待ち・キーフレームの `--wait`）を見分ける。⑵ 飛ばした区切りの札を無効にし、後から届いた解きを次の区切りに当てない |
| `sakura-time-critical` | `\t` の区間のクリックは kanade を通らないので、そのまま進む。後の側がテストする |
| `sakura-embed-directive`（設計済み） | 「`\![embed]` の継ぎ目」の J1〜J8 のとおり。後に着地した側が全部を足す。J5 は `backlog-marks-rollback` のコードも在るときに要る。相手の文書にも、同じ中身のタスクを書いた |
| `keyframe-script-control`・`balloon-window-keyframe` | キーフレームの命令は、位置の指令の線でなく、型を持つ別の線（`ScriptMotionCue`）で UI へ届く。飛ばす合図と消す合図も、命令との順を保つために、その線に通す。UI の側の口（`ScriptMotionDesk::conclude(hit, at)` と、線の項目 `ScriptMotionCue::Reset` の受け取り）は `keyframe-script-control` が作る。後に着地した側が次を足す。⑴ 受け口 `ScriptMotionSink` に `advanced` の腕を足し、線の項目 `ScriptMotionCue::Conclude { target: ConcludeTarget, at }` を送る。UI は `ConcludeTarget::covers` で流れを選び、その流れの終わりのある変化を終わりの姿へ飛ばす。⑵ `ScriptMotionSink` に `\![play,again]` の腕を足し、`ScriptMotionCue::Reset` を送る。台本の動き・行き先の値・止めた扱いが全部消え、シェルの側の動きは続く。担当の表の行は、`backlog-marks-rollback` の行と同じ決まりで分け合う。⑶ `--wait` の付いた `\![keyframe,…]`・`\![transition,…]` の待ちは、解けるまで待つ種類とする。速く進めている時も `now` で越えず、⑴ でその流れの変化を飛ばす。同 spec の控えが札を解き、台本が進む。⑷ 「次の区切りへ進める手順」と「出し直しの印の先頭」の表に、3 つの命令の行を足す。⑸ 命令の線を「止める線」の表のとおりに止める。⑹ 同 spec は、同じ時刻の表示の指令を `PresentBridge` で 1 通（束）にまとめて送る。`PresentBridge` が仕切り `HoldFence` を受けた時に束が開いていれば、束を線へ入れた後で `fence_passed` を呼ぶ。先に呼ぶと、束が線に入る前に `AgainHold` が開く。⑺ 同 spec は `CueSink` に `caught_up()` を足す。再生が、時刻の来た合図を配り終えて、次の時刻・区切り・終わりのどれかで止まった時の知らせである。この spec の `advanced(at)` は、速く進めた物が区切りに着いたか終わった時だけの知らせで、役目が違う。2 つとも残す。`balloon-window-keyframe` が足す変化も、同じ線と控えに乗る |
| `shell-descript-default-surface` | 既定の面の読みを変えるときは、`naming_defaults` の 1 か所を直せば、出し直しにも効く |
| `balloon-element-order`・`range-choice-tag` ほか、`compile.rs`・`drive.rs`・`dispatcher.rs` を触る spec | 同じウェーブで実装しない |

### 着手のときに引き直す所

| 引き直す物 | 理由 |
|---|---|
| `WaitTracker`（`drive_wait.rs`）の実際の形・置き場・呼ぶ順 | 同 spec の設計は `Playback` より前に書かれた。`settle_after_tick` は今の `drive.rs` に無い |
| `TalkWaitDesk`・`WaitPress`・`judge_balloon_release`・`ReleaseReject`・`balloon_released.rs` の名前と引数 | この spec が型を広げる |
| `DisplayCommand::Fence` と、`PresentBridge` での写し方 | 隣に `HoldFence` を足す |
| `backlog-marks-rollback` が着地しているか | `head_len`・警告・担当の表の行を作るか使うかが決まる |
| `WaitCause` と `areka-talk/src/wait.rs` | 種類を 2 つ足す |
| `lookahead.rs` の `note_cue` が発火時刻を除いて比べること | 比べたままだと、進めるたびに先渡しの列が捨てられる |
| `compile.rs`・`drive.rs`・`drain_resnap.rs`・`actor.rs`（areka-seriko・areka-emo-text）の行数 | 1,000 行の上限。`compile.rs` は決定 14 の数で分けるかを決める |
| 検出点（21 → 26 → 27）・`strict_judges_tests.rs:302` の「⑶ の行数」（今は 22）・影響の段の低（203 → 204 → 207）・受け口の数・`TickWaker` の一覧 | 着地後の値に足す |

## 実装の順とタスクの見積もり

| 順 | まとまり | 数 |
|---|---|---|
| 1 | SSP の測り／着地した `click-wait-tag` との照合と台帳 | 2 |
| 2 | 命令の読みと先頭の判断／値の誤りの検出点と `check_script`／担当の表と影響の段 | 3 |
| 3 | `advanced` と 2 つの中継／主のトークを進める手と命令／既読スキップモード／区間の速さと前の流れの停止 | 4 |
| 4 | 進める伝言と入切の持ち主（dispatcher） | 1 |
| 5 | 文字の層の `advanced`／既定の面の候補と文字の行き先／seriko の戻し | 3 |
| 6 | 変化の印を流れへ広げる／`Conclude` の送りと切り分け／預かりと出し直しの後始末 | 3 |
| 7 | `AgainHold` の状態と受け口・仕切りと文字の印／`present_drain.rs` への移しと 5 つの取り出しの結線／席の相の頭の判定と `HeldFacts` | 3 |
| 8 | 普通のバルーンの「離した」／ダブルクリックと箱の結合テスト／件 A | 3 |
| 9 | 続きの返事がパラレルの 1 本のとき（kanade） | 1 |
| 10 | 層をまたぐテスト（E1／E2） | 2 |
| 11 | 文書／実機と pasta への知らせ | 2 |
| 計 | | **27** |

順 2〜4 の後、5・6・8 は並べて進められる。7 は 5 と 6 の後に行う。

## 設計の討議で決めた事

2026-12-30 に、開発者から承認の判断を任された `/kiro-wave` の親セッションが、8 件とも推奨案で承認した。

| # | 問い | 決め | 理由と、退けた案 |
|---|---|---|---|
| 1 | 出し直しの最初の止まる所より前の、`--event=` つきの同期の `\![move]`（6.6 の例外） | その区切りで途中の絵を見せる | 窓を動かさないと SHIORI の処理が始まらない。退けた案: 閉じている間も位置の相だけを回す |
| 2 | その 1 本で初めて名指したスコープの窓（6.6 の例外） | ほかの絵より後に出てよい | 窓は別に組み立てる。退けた案: 窓ができるまで閉じておく |
| 3 | `\p[n]` で名指しただけのスコープの字（7.1 の例外） | 今と同じに普通のバルーンへ出す | 文字の層は、名指しで出た既定の面を今も知らない。退けた案: 文字の層にも名指しを読ませる |
| 4 | 閉じておく上限（6.6 の例外） | 仮に 500 ミリ秒。実機で測ってから確定する。ふだんの出し直しで当たるなら、値を変える前に止めて開発者へ報告する | 仕切りか文字の印が来ないときに画面を固めない |
| 5 | 開いたフレームの途中で始まる次の出し直し（6.6 の例外） | 前の 1 本の絵が一部だけ替わったまま、次に開くまで残ってよい | 重なるのは、開くのが 50 ミリ秒近く遅れたときだけの見込みである。退けた案: 全部の線に通し番号を付ける |
| 6 | 閉じている間の遅れ | その席の窓の置き直し・拡大率・バルーンの寿命・シェルの切り替えが、上限の時間まで遅れてよい。開いた後に全部効く | 失われる物は無い。退けた案: 途中の絵に関わる相だけを止める |
| 7 | 既定の面の候補がシェルに 1 つも無いスコープ | 面を変えずに警告を残す | 人が消えるほうが困る |
| 8 | 印の字 `\![*]` の後の出し直しの印 | 効く | `backlog-marks-rollback` の承認済みの表にそろえる |

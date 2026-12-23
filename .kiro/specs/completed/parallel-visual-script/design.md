# Design Document: parallel-visual-script

## Overview

**Purpose**: 先頭に `\![parallel]` を書いた台本（パラレルの 1 本）と、台本の中の `\![parallel,1]` から `\![parallel,0]` まで（パラレルの区間）を、主のトークを止めずに再生する。ゴーストの作者は、トークの最中のマウスのイベントに、台詞を消さずに見た目で応えられる。

**Users**: ゴーストの作者と、ノベルの働きを作る SHIORI の pasta（取り決めの依頼 02「パラレル」）が使う。

**Impact**: 台本の再生は、今はトークごとに立つスレッドが 1 本ずつ受け持つ。本設計は、ゴーストに 1 つ在る dispatcher のスレッドが、主のトークの再生機 1 つとパラレルの流れの再生機の列を持ち、全部の合図を時刻の順に配る形へ替える。kanade は、パラレルの 1 本を枠に触らない別の命令で再生の側へ送る。印の無い台本の再生・送るイベント・記録は変えない。

### Goals

- パラレルの 1 本とパラレルの区間を、主のトークの枠・`Status`・バルーン・選択肢の待ちに触らずに再生する（要件 1・2）。
- 主のトークとパラレルの流れの合図を、決まった 1 つの順で配る。刻みの間隔を変えても順は変わらない（要件 5）。
- パラレルの流れで当てるタグと読み捨てるタグを 1 つの表で決め、再生と `check_script` が同じ表を使う（要件 3・4）。
- 流れに書いた `--event=` つきの同期の `\![move]` が、その流れだけを待たせ、その流れだけを再開する（要件 3.6）。
- 本数に上限を置かない（要件 1.6）。

### Non-Goals

- 受け手の新設（`\i[ID]`・`\![anim,…]`・音・切り抜き・`\![play,…]`）。受け手を作る spec が持つ。
- 進める命令と既読スキップモードを主のトークへ効かせる道、出し直しの印で流れを止めること（`talk-fast-forward`）。本設計は「流れを全部止める口」までを作る。
- パラレルの流れに字・バルーン・選択肢を許すこと。
- 複数の流れが同じ物を書いたときに、どちらかだけを残す決まり。
- 主のトークの位置の指令の預かりの判定を作り替えること（今の通し番号の読み方のまま残す）。

## Boundary Commitments

### This Spec Owns

- 印の綴りと読み方: `\![parallel]`（1 本まるごと）・`\![parallel,1]`・`\![parallel,0]`（区間）、印の書き誤りの扱い。
- パラレルの流れで当てるタグの表（`crates/areka-sakura/src/parallel.rs`）と、読み捨ての記録・検出点。
- 流れの識別の型 `ParallelId`・`FlowId`（`areka-talk`）と、それを運ぶ契約（区切りを解く線・移動の終わりの知らせ・時間つきの窓の指令の印）。
- 再生の置き場 `Playback`: 主のトークとパラレルの流れを時刻の順に進める手、流れを全部止める口。
- kanade の入口の分け（`schedule/parallel.rs`）と、`Tag` つきのパラレルの 1 本の完了の知らせ。
- 流れに複製する受け手の並び（`parallel_sinks`）と、受け手の流れ用の口 `BootCueSink::begin_flow`。
- dola の「次に配る項目の時刻」を答える口 `next_due`。
- 作者向けの説明 `doc/parallel-script.md` と、`doc/COMPAT_ARCHITECTURE.md` §8 の行、`doc/ssp-mcp/areka-tools.md` の診断の行。

### Out of Boundary

- 受け手の中身（seriko のサーフェスと着せ替えの当て方・窓の位置と重ね順の当て方）。流れから届いた合図は、主のトークから届いた合図と同じ腕で当たる。
- バルーンの寿命・文字の層・利用者の中断の無効化・ほかのゴーストへの知らせの受け手（`BalloonLifecycleSink`・`EmoTextSink`・`NoUserBreakCueSink`・`OtherGhostCueSink`）の、トークの始まりと終わりを数える働き。本設計は `BalloonLifecycleSink`・`NoUserBreakCueSink`・`OtherGhostCueSink` の動きを変えず、流れに複製しない。`EmoTextSink` には、流れの `\s` だけを運ぶ流れ用の口を足す（下の TextFlow）。
- kanade の相（`Phase`）・`Status` の作り方・台詞の切れ目の見極め・待ちの列・交代モードの順番の決まり。
- 頭の全消しを置く条件と `\C` の働き（`balloon-append-tags`）。
- ゴーストの ticker を止める仕組み。今は無い。足す spec が、パラレルの流れが残る間は止めない条件を持つ。

### Allowed Dependencies

- クレートの依存の向きは今のまま変えない。足す依存は無い。
  - `dola` → `areka-talk` → `areka-sakura` → `areka-ghost` → `areka-runtime` → `areka-session` → `areka`
  - `areka-kanade` は `areka-talk` にだけ依存し、台本の読み手に依存しない。kanade が台本について知ってよいのは、先頭の文字列の判定 `areka_talk::is_parallel_script` だけである。
- `Playback` は `dola::cue::CuePlayer` と今の `TalkDriver` を使う。受け手の型（`BootCueSink`）は知らない。受け手は `areka-ghost` が複製して渡す。
- 外のクレートは足さない。dola の API は壊してよい（使い手はこのリポジトリだけ）。`#[non_exhaustive]` は付けない。
- `balloon-append-tags` の着地したコード（下の「前提と申し送り」）。

### Revalidation Triggers

- `Instruction`（`areka-parsers`）に列挙子を足すとき。`parallel.rs` の読み分けは列挙子を全部並べて書くので、足した spec がコンパイルの誤りで気付き、流れで当てるか読み捨てるかを決める。
- 新しい `\!` の名前を足すとき。流れで当てるなら、当てるタグの表に足し、受け手を `parallel_sinks` に足す。
- 受け手に「複製の寿命をトークの始まりと終わりとして数える」働きを足すとき。その受け手は `parallel_sinks` に入れない。
- `FlowId`・`ParallelId`・`TalkCommand`・`BootCueSink` の形を変えるとき。
- 頭の全消しを置く条件（`compile.rs`）を変えるとき。
- ゴーストの ticker、または dispatcher への刻みを止める条件を足すとき。
- 主のトークを先へ進める働き（`talk-fast-forward`）を足すとき。パラレルの流れの再生機へ配らないことを確かめる。

## Architecture

### Existing Architecture Analysis

- **kanade**: 台本を主のトークとして始める手は `start_talk`（8 か所の呼び手）と、`Action::StartTalk` をじかに組む 4 か所（`boot.rs`・`close.rs` の `start_close_talk`・`change.rs` の 2 か所）である。出口の決まり（翻訳・出どころ・送り手・実行役・封・バルーンのイベントの控え・台本の記録）は `Action::StartTalk` を見て働く。`Status` の `talking` は相からトークの番号が引けるかだけで決まる。
- **再生**: dispatcher は枠 `active` を 1 つ持ち、開始のたびに古い 1 本を閉じて join してから、受け手を複製して新しいトークのスレッドへ渡す。トークのスレッドは使い回しのスレッド（`ActorCarriers`）の上で回る。刻みは dispatcher が今の 1 本へ中継する。
- **受け手**: 21 個を登録の順に全部複製する。うち 5 つ（`BalloonLifecycleSink`・`NoUserBreakCueSink`・`EmoTextSink`・`SerikoSink`・`OtherGhostCueSink`）は、複製の最初の合図と複製が落ちる時を、トークの始まりと終わりとして数える。
- **縛り**:
  - 再生機 `CuePlayer` は受け手を `Send` の縛りなしで持つので、スレッドをまたいで渡せない。strict の覆い `StrictTap` も `Rc` を持つ。
  - 区切りを解く指示・利用者の中断・移動の終わりの知らせは、トークの番号 1 つで相手を決めている。
  - kanade の `schedule/events.rs` は 1,000 行、`actor.rs` は 988 行、`schedule/steady.rs` は 935 行である（`balloon-append-tags` の完了の時の数）。

### 骨格の決め

**案 C を取る。ゴーストに 1 本の再生のスレッドは新しく立てず、今ある dispatcher のスレッドが兼ねる。** トークごとのスレッドは本番の道から無くなる。

理由は設計の必然の 3 つである。

1. **順が作りで決まる**: 合図を受け手の線へ送るスレッドが 1 本だけになる。主のトークと流れの合図の順は、送った順そのもので、鍵や受け渡しの決まりに頼らない（要件 5.1・5.4・5.5・5.7）。受け手の複製が落ちる時の知らせ（トークの終わり）と、次のトークの始まりの知らせの順も、同じスレッドの中の呼び出しの順で決まる。
2. **流れが主のトークと同じ部品で動く**: 流れも `CuePlayer` をそのまま使う。区切りを解く道・起点の置き直し・先渡し・strict の覆いが、主のトークと同じコードで働く（要件 3.2・3.6）。
3. **持ち主が 1 人になる**: 流れの列を持つのは `Playback` だけで、進める役を渡す決まりも鍵も無い。

採らなかった案:

- **案 A（流れごとにスレッド）**: 受け手の受け箱へ入る順が決まらず、要件 5 を満たせない。
- **案 B（置き場を dispatcher と主のトークのスレッドが分け持つ）**: 進める役を渡す時（トークの始まり・終わり・完了の知らせと刻みの行き違い）に、流れが刻みを 1 回落とす場合が残る。流れを置き場へ入れるには `CuePlayer` を `Send` にし、strict の覆いを `Arc<Mutex<…>>` へ替える。区切りを解いた流れをその場で進めるとき、主のトークのスレッドと同時に配らないための鍵の決まりが新しく要る。
- **案 C で再生のスレッドを dispatcher と別に立てる形**: 主のトークを閉じた答えを待ってから次の受け手を複製する往復と、選択肢の待ちを引き継ぐ往復（`balloon-append-tags`）が、スレッドをまたいだまま残る。主のトークの始まりの知らせ（`begin_talk` が送る物）と流れの合図が別のスレッドから出る。

失う物と手当て:

- **panic の閉じ込め**: 今は、トークのスレッドの panic を join が受けて記録し、次のトークは動く。dispatcher のスレッドで再生すると、panic が dispatcher を止める。dispatcher は `Playback` の呼び出しを `catch_unwind` で包み、panic を `error!` で記録して `Playback` を作り直す（「Error Handling」）。
- **台本の読みと compile の時間**: dispatcher のスレッドで行う。その間は刻みの処理が待つ（「Performance」）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph kanade
        Entry[schedule parallel]
        Exit[exit rules]
    end
    subgraph ghost
        Dispatcher[dispatcher thread]
        MainSinks[sinks 21]
        FlowSinks[parallel sinks 6]
    end
    subgraph sakura
        Playback[Playback]
        Driver[TalkDriver main talk]
        Flow[ParallelFlow list]
        Compile[compile and parallel table]
    end
    subgraph dola
        Player[CuePlayer next due]
    end
    subgraph receivers
        Seriko[seriko]
        Window[move zorder windowstate scope]
        Text[text balloon lifecycle user break other ghost]
    end
    Entry --> Exit
    Exit -->|TalkCommand Start or StartParallel| Dispatcher
    Dispatcher -->|clone and begin talk| MainSinks
    Dispatcher -->|clone and begin flow| FlowSinks
    Dispatcher --> Playback
    Playback --> Driver
    Playback --> Flow
    Driver --> Compile
    Flow --> Compile
    Driver --> Player
    Flow --> Player
    MainSinks --> Seriko
    MainSinks --> Window
    MainSinks --> Text
    FlowSinks --> Seriko
    FlowSinks --> Window
    FlowSinks -->|surface only| Text
    Playback -->|TalkDone ChoiceWaiting ParallelDone| Dispatcher
    Dispatcher -->|KanadeMsg| Entry
```

**Architecture Integration**:

- **選んだ形**: 1 本のスレッドの上の、時刻の順の合流。`Playback` が、主のトークの駆動（高々 1 つ）と流れの駆動の列を持ち、「次に配る時刻がいちばん早い物を 1 件進める」をくり返す。
- **境**: kanade は「枠に触るか」だけを決める。`areka-sakura` は「どのタグを当てるか」と「どの順で配るか」を決める。`areka-ghost` は「どの受け手を複製するか」を決める。受け手は流れを区別しない（例外は下の 4 つ）。
- **残す形**: `TalkCommand` は 1 本の線を順に流れる。完了の知らせは dispatcher の受け箱 1 つを通る。受け手は複製ごとに独立で、登録の順に配る。compile は純粋な関数のまま。
- **足す部品の理由**:
  - `Playback`: 複数の再生機を 1 つの順で進める持ち主が要る。
  - `ParallelFlow`: 流れは、選択肢の待ち・完了の知らせ・待ちの引き継ぎを持たない。主のトークの `TalkDriver` より小さい駆動で足りる。
  - `parallel.rs`（読み分け）: compile と `check_script` が同じ答えを使う。
  - `schedule/parallel.rs`: 入口ごとの分けを 1 か所の関数にまとめ、行数の空きの無いファイルには呼び出しだけを足す。
- **流れを知る受け手は 4 つだけ**: `MoveCueSink`（印と札に流れの識別を入れる）・`SerikoSink`（流れ用の複製が、起点の置き直しを送らない）・`EmoTextSink`（流れ用の複製が、`\s` の合図だけを字の行き先の引き直しとして送る）・`ScopeCueSink`（実行役の名前を受ける）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 時刻の表 | `dola`（ワークスペースの版） | `TimedSchedule::next_due`・`CuePlayer::next_due` を足す | 読むだけの口。今の API は変えない |
| 契約の型 | `areka-talk` | `ParallelId`・`FlowId`・`ParallelDone`・`TalkCommand::StartParallel`・先頭の判定 | `ReleaseLine`・`ReleaseHandle` の番号を `FlowId` へ替える |
| 台本の組み立てと再生 | `areka-sakura` | 読み分け・区間の切り出し・`Playback`・`ParallelFlow`・検出点 | 新しいファイル 3 つ |
| 運行 | `areka-kanade` | 入口の分け・出口の決まり・完了の知らせ | 新しい `schedule/parallel.rs` |
| 配送 | `areka-ghost` | dispatcher が `Playback` を持つ。流れ用の受け手の並び | トークのスレッドを使わない |
| 受け手 | `areka-seriko`・`areka-emo-text`・`areka-runtime` | 流れ用の複製・字の行き先の引き直し・位置の指令の預かり・台帳の行 | 受け手の当て方は変えない |
| 検査と文書 | `areka`・`doc/` | `check_script`・作者向けの説明・§8 | — |

## File Structure Plan

### Directory Structure

```
crates/areka-talk/src/
└── parallel.rs                      # ParallelId・FlowId・ParallelDone・PARALLEL_COMMAND・is_parallel_script
crates/dola/src/cue/
├── schedule.rs                      # (変更) TimedSchedule::next_due
└── runtime.rs                       # (変更) CuePlayer::next_due
crates/areka-sakura/src/
├── parallel.rs                      # 印の見分け・当てるタグの表・命令ごとの読み分け read_all
├── parallel_tests.rs
├── compile_parallel_tests.rs        # 区間の切り出し・パラレルの 1 本の組み立て・strict の控え
├── parallel_flow.rs                 # 流れ 1 本の駆動 ParallelFlow
├── parallel_flow_tests.rs
├── playback.rs                      # 再生の置き場 Playback（合流して進める手）
├── playback_tests.rs                # 順と時刻（要件 5）・終わりと止め（要件 6）
└── playback_release_tests.rs        # 区切りを解く道（要件 3.6）
crates/areka-kanade/src/schedule/
├── parallel.rs                      # 入口の分け・開始の組み立て・完了の受け
└── parallel_tests.rs                # 入口の表の 1 行ずつ
crates/areka-ghost/src/
└── dispatcher_parallel_tests.rs     # 流れの開始・全部止める・完了の中継
crates/areka-seriko/src/
└── actor_parallel_tests.rs          # 流れの \s が字の列の行き先を引き直す・字の時刻を動かさない・起点の置き直しを送らない
crates/areka-emo-text/src/
└── sink_parallel_tests.rs           # 流れ用の口が \s だけを送る・トークの終わりを送らない・行き先の引き直し
crates/areka-runtime/src/
├── move_cue_parallel_tests.rs       # 流れの印と札・流れの終わりの知らせ
└── frame/move_hold_parallel_tests.rs
crates/areka/src/
├── mcp/check_script_parallel_tests.rs
└── runtime_tests/parallel_script_tests.rs   # 台本から表示の状態まで（層をまたぐ）
doc/
└── parallel-script.md               # 作者向けの説明
```

試験は実装と同じフォルダの兄弟ファイルに置き、実装のファイルの末尾から `#[path]` でつなぐ。

### Modified Files

行数は `balloon-append-tags` の完了の時のコードで数えた。

- `crates/areka-talk/src/lib.rs`（201）— `parallel` を宣言する。`TalkCommand::StartParallel(StartTalk)` を足す。`ReleaseLine`・`ReleaseHandle` の番号を `FlowId` へ替える。
- `crates/dola/src/cue/{schedule.rs(253), runtime.rs(433)}` — `next_due` を足す。`step` が、止まらずに越えた区切りを 1 件として返す（`StepOutcome::Passed`）。
- `crates/areka-sakura/src/compile.rs`（667）— `scan` が読み分けの表を使い、区間を別の表へ積む。`CompiledTalk::sections`、`compile_parallel`、strict の控えを表ごとに返す。終わりの理由と選択肢の待ち時間は、区間の外の命令だけから読む。
- `crates/areka-sakura/src/append.rs`（35）— `read_append` が、区間の中の命令を除いて読む。
- `crates/areka-sakura/src/strict.rs`（250）— 検出点を 5 つ足す。
- `crates/areka-sakura/src/strict_tap.rs`（229）— 控えを表ごとに持つ型へ替える。
- `crates/areka-sakura/src/drive.rs`（794）— `TalkDriver` に「始める・次の時刻・1 件進める・後始末」の口を分けて出す。`spawn_talk_on`・`talk_handler` を `Playback` の上の包みにする。
- `crates/areka-sakura/src/{lib.rs, contract.rs(102)}` — 宣言と再公開。`SakuraMsg::KeepChoiceWait` を消す（`Playback` の関数の戻り値に替わる）。
- `crates/areka-kanade/src/schedule/types.rs`（481）— `Action::StartParallel`・`Input::ParallelDone`。`Input::MoveComplete` の番号を `FlowId` へ。
- `crates/areka-kanade/src/schedule/mod.rs`（823）— `parallel` を宣言し、`Input::ParallelDone` を回す。
- `crates/areka-kanade/src/schedule/{steady.rs(935), steady_choice_script.rs, sstp.rs, host_complete.rs, boot.rs, close.rs, close_all.rs, change.rs}` — 入口に `parallel.rs` の呼び出しを足す。`steady.rs` に足すのは呼び出しの行だけである。
- `crates/areka-kanade/src/schedule/{talk_origin.rs, other_ghost.rs, talk_meta.rs, script_log.rs}` — 出どころ・送り手・実行役・台本の記録を `StartParallel` にも当てる。
- `crates/areka-kanade/src/schedule/{post_settle.rs, move_complete.rs}` — 降ろす時の札の決め、流れの移動の知らせを通す。`host_complete.rs` の `CompleteState` に `parallel` の欄を足す。
- `crates/areka-kanade/src/actor_move_complete.rs`（47）— 札の番号の読みを `FlowId` へ。
- `crates/areka-kanade/src/msg.rs`（740）— `KanadeMsg::ParallelDone`、`MoveFinished::flow`。
- `crates/areka-kanade/src/actor.rs`（988）— `execute_batch` に腕 1 つ（3 行）と、伝言の写しの 1 行。入らなければ、トークの命令へ写す 3 つの腕を新しい `actor_talk.rs` の関数へ出してから足す。
- `crates/areka-ghost/src/dispatcher.rs`（658）— 枠を番号だけにし、`Playback` を持つ。`DispatcherMsg::StartParallel`・`StopParallel`・`ParallelDone` を足し、`ReleaseWait` の番号を `FlowId` へ替える。
- `crates/areka-ghost/src/dispatcher_hold.rs`（144）— 覚える指示の型を `HeldOrder` へ替える。
- `crates/areka-ghost/src/sink.rs`（288）— `BootCueSink::begin_flow`。
- `crates/areka-ghost/src/runtime.rs`（880）— `GhostBootOptions::parallel_sinks` を dispatcher へ渡す。
- `crates/areka-session/src/runtime_boot.rs`（237）— `parallel_sinks` を組む。
- `crates/areka-session/src/ghost_session_runtime.rs` — 窓を残した作り直しの途中で、止まった流れの位置の指令を捨てる。
- `crates/areka-seriko/src/{actor.rs(791), actor_sink.rs(212)}` — `SerikoMsg::ParallelCue`、`SerikoSink::for_parallel`。`looper.rs` に足すのは `observe_flow_cue` の口だけ。`talk.rs` に、まだ現れていない字の移しと、ちょうどの時刻の字の数え方を足す（`looper_trigger.rs`・`looper_refresh.rs` はその受け渡し）。
- `crates/areka-emo-text/src/{sink.rs(569), actor.rs(888)}` — `EmoTextSink::for_parallel`、`TextMsg::ParallelSurface` と、その受け取り（字の行き先の引き直しと、まだ現れていない字の移し）。受け取りは `actor_held.rs` に足し、中身は今の `\s` の引き直しの関数（`state_route.rs` の `route_surface`）と、新しいファイル `state_reroute.rs` の字の移しを呼ぶ。
- `crates/areka-runtime/src/{move_cue.rs(724), scope_cue.rs(198)}` — `begin_flow`、`CueStamp::flow`、流れの終わりの知らせ。
- `crates/areka-runtime/src/frame/{move_hold.rs(544), move_complete.rs, timed_window.rs, timed_move.rs, wiring.rs}` — 流れが運んだ指令の預かり、番号の型。`drain_resnap.rs`（973）に足すのは引数 1 つの受け渡しだけである。
- `crates/areka-runtime/src/{consumer_ledger.rs(462), consumer_ledger_test_support.rs}` — `parallel` の行。
- `crates/areka/src/mcp/check_script_judge.rs`（155）— 読み分けの表を使う。
- `crates/areka/src/runtime_tests/{consumer_ledger_parallel_tests.rs, strict_judges_tests.rs}` — 当てるタグの表と `parallel_sinks` の突き合わせ、診断の表の行。
- `doc/COMPAT_ARCHITECTURE.md` §8、`doc/ssp-mcp/areka-tools.md` ⑶、`doc/README.md`（案内の表に `parallel-script.md` の行。`log-capture-kit` の `doc_tree_guard_test.rs` が照合する）。

触らないファイル: kanade の `schedule/events.rs`・`translate.rs`・`talk_spoken.rs`・`balloon_events.rs`・`talk_gap.rs`・`wait_queue.rs`、`areka-runtime` の `talk_lifecycle.rs`・`user_break_cue.rs`・`other_ghost_cue.rs`（前の 2 つは説明のコメントだけ直す）、kanade の `choice_carry.rs`、`areka-session` の `ghost_swap/` の全部（例外は Dispatcher の節の「画面に出ていない席」）。

## System Flows

### トークの最中に届いたパラレルの 1 本

```mermaid
sequenceDiagram
    participant S as SHIORI
    participant K as kanade
    participant D as dispatcher
    participant P as Playback
    participant R as receivers
    S-->>K: reply to OnMouseEnter with head mark
    K->>K: parallel start_if keeps phase and ledger
    K->>D: TalkCommand StartParallel
    D->>D: clone parallel sinks and begin_flow
    D->>P: start_parallel compiles and waits for tick
    Note over P: main talk keeps playing
    D->>P: tick now
    P->>R: main cues and flow cues in time order
    P-->>D: ParallelDone when the flow ends
    D-->>K: KanadeMsg ParallelDone
```

- kanade は翻訳（`OnTranslate`）を挟まない。出口の決まりは `StartParallel` に、出どころ・送り手・実行役・台本の記録だけを当てる。
- dispatcher は今のトークを閉じず、開始の門にも問わない。

### 主のトークが開く印に着いた時

```mermaid
sequenceDiagram
    participant P as Playback
    participant M as main player
    participant F as section flow
    participant R as receivers
    P->>M: step at now
    M->>R: cues written before the open mark
    P->>M: step at now
    M->>R: section mark cue
    P->>F: start with origin equal to mark fire time
    P->>F: step while next due equals origin
    F->>R: head cues of the section
    P->>M: step at now
    M->>R: cues written after the close mark
    Note over P: later cues merge by time
```

- 区間の起点は、区間を始める合図の発火時刻（主のトークの起点＋台本の時刻）である。刻みの時刻ではない。
- 区間の頭の合図は、区間を始める合図を配った同じ呼び出しの中で配る。次の刻みを待たない。

### 流れに書いた `--event=` つきの同期の `\![move]`

```mermaid
sequenceDiagram
    participant F as flow player
    participant MV as MoveCueSink flow clone
    participant UI as frame
    participant K as kanade
    participant D as dispatcher
    participant P as Playback
    F->>MV: move cue then barrier stops this flow only
    MV->>UI: PositionCue Move with FlowId Parallel and token
    UI-->>K: MoveFinished with flow and release handle
    K->>K: passes the gate because the flow is parallel
    K-->>UI: OnMoveComplete NOTIFY round trip
    K->>D: release handle sends ReleaseWait with FlowId
    D->>P: release flow at time
    P->>F: resolve_release then advance at last tick
```

- 主のトークとほかの流れの区切りは解かない。相手が居なければ `release_wait_stale` を `debug!` で残して捨てる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 先頭の印の 1 本を流れとして再生 | ParallelTypes, ParallelEntry, Dispatcher, Playback | `is_parallel_script`・`TalkCommand::StartParallel`・`start_parallel` | 1 本 |
| 1.2 | 主のトーク・字・バルーンを止めない | ParallelEntry, Dispatcher, FlowSinks | 枠に触らない開始・`parallel_sinks` | 1 本 |
| 1.3 | 話していない時もバルーンと `talking` を出さない | ParallelEntry, FlowSinks | 相を書かない・寿命の受け手を複製しない | 1 本 |
| 1.4 | 話しているかの判断を流れで変えない | ParallelEntry, Dispatcher, FlowSinks | `Action::StartParallel`・開始の門に問わない | — |
| 1.5 | 先頭より後ろの引数なしの印を読み捨てる | ParallelReader | `ParallelFault::MarkMisplaced` | — |
| 1.6 | 本数に上限なし | Playback, ParallelComplete | `Vec<ParallelFlow>`・`BTreeMap` | — |
| 1.7 | 当てるタグの無い 1 本は何もせず終わる | ScriptCompile, Playback | 空の表は即 `ParallelDone` | — |
| 1.8 | そのゴーストの受け手にだけ当てる | Dispatcher | `Playback` は dispatcher ごと | — |
| 2.1 | 区間を流れとして始め、主は待たない | ScriptCompile, Playback | `CompiledTalk::sections`・区間を始める合図 | 区間 |
| 2.2 | 区間の前後のスコープ | ScriptCompile, CheckScript | 開く印で控え、閉じる印で戻す | — |
| 2.3 | 閉じる印が無ければ台本の終わりまで | ParallelReader, ScriptCompile | 走査の終わりで区間を閉じる | — |
| 2.4 | 入れ子の開く印を読み捨てる | ParallelReader | `ParallelFault::NestedOpen` | — |
| 2.5 | 区間の外の閉じる印・読めない引数 | ParallelReader | `StrayClose`・`MarkArgument` | — |
| 2.6 | 1 本の中の区間の印を読み捨てる | ParallelReader | `ParallelFault::MarkMisplaced` | — |
| 2.7 | 主が印に着く前に終われば始めない | Playback | 区間は合図を配った時にだけ始まる | 区間 |
| 2.8 | 当てるタグの無い区間は始めない | ScriptCompile | 空の区間は合図も表も作らない | — |
| 2.9 | 区間の印を持つ台本は主のトーク | ParallelTypes, ScriptCompile | 判定は先頭の文字列だけ・頭の全消しの条件は変えない | — |
| 2.10 | 区間の中の `\e` で台本の全部を終える | ScriptCompile | `End` で走査を打ち切る | — |
| 3.1 | 当てるタグの表 | ParallelReader | `parallel::verdict` | — |
| 3.2 | 主のトークと同じ受け手・同じ働き | FlowSinks, ParallelFlow | 同じ受け手の複製・`CuePlayer` | — |
| 3.3 | 受け手の無いタグは主と同じ記録 | ParallelReader, ScriptCompile | `Raw` は今の `raw_ignored` | — |
| 3.4 | スコープは流れごと | ScriptCompile | 合図ごとにスコープを写す | — |
| 3.5 | 待ちはその流れだけを遅らせる | ScriptCompile, Playback | 表ごとの時刻・再生機ごとの起点 | — |
| 3.6 | 同期の `\![move]` はその流れだけ再開 | ParallelTypes, MoveFlow, MoveCompleteGate, Playback | `FlowId`・`ReleaseHandle`・`Playback::release` | 同期の移動 |
| 3.7 | 流れの中の `\e` で流れを終える | ScriptCompile | `End` | — |
| 3.8 | 出どころの決まりを流れにも当てる | ParallelEntry, FlowSinks | `talk_origin::stamp`・`begin_flow` の出どころ | — |
| 3.10 | 流れの `\s` で字の行き先を引き直す | SerikoFlow, TextFlow | `SerikoMsg::ParallelCue`・`TextMsg::ParallelSurface` | — |
| 3.9 | 窓の初出で既定のサーフェスを描かない | ScriptCompile, Playback | `surface_follows`・頭の合図を同じ呼び出しで配る | 区間 |
| 4.1 | 表に無いタグを読み捨てる | ParallelReader | `ParallelRead::Discard` | — |
| 4.2 | タグ 1 つに警告 1 件 | ScriptCompile | `parallel_tag_discarded` | — |
| 4.3 | 印の書き誤りに警告 1 件 | ScriptCompile | `parallel_mark_discarded` | — |
| 4.4 | 検査が検出点を返す | StrictPoints, CheckScript | `DetectionPoint` の 5 つ | — |
| 4.5 | 正しい印を知らない命令としない | ParallelReader, CheckScript, Ledger | 印は読み分けが先に受ける・台帳の行 | — |
| 4.6 | メッセージボックスもイベントも使わない | ScriptCompile | 記録と検出点だけ | — |
| 5.1 | 時刻の早い順・結果を残す | Playback | 合流の手 | 1 本・区間 |
| 5.2 | 1 本は届いた後の最初の刻みで始める | Playback, ParallelFlow | `Armed` → 刻みで起点を押す | 1 本 |
| 5.3 | 区間の頭は開く印と同じ時刻 | Playback | 起点＝合図の発火時刻 | 区間 |
| 5.4 | 開く印の前・区間の頭・閉じる印の後の順 | Playback | 始めた直後に頭の合図を配る | 区間 |
| 5.5 | 同じ時刻は主が先・流れは始まった順 | Playback | 並びの鍵（始まった時刻, 通し番号） | — |
| 5.6 | 待ちを丸めない | ScriptCompile, ParallelFlow | 表の相対の時刻をそのまま使う | — |
| 5.7 | 刻みの間隔で順が変わらない | Playback, NextDue | `next_due` で 1 件ずつ選ぶ | — |
| 6.1 | 流れは末尾まで再生 | ParallelFlow | `is_completed` | — |
| 6.2 | 主の終わり・置き換え・中断で止めない | Playback, Dispatcher | `close_main` は主だけ | — |
| 6.3 | 主が止まっていても流れは進む（主のトークの窓の指令にふさがれた同期の `\![move]` は、主のトークの終わりまで待つ） | Playback | 再生機ごとの区切り | — |
| 6.4 | 降ろす時に全部止める | Dispatcher, Playback | `on_close` → `stop_parallel` | — |
| 6.5 | 止めても結果を取り消さない | Playback | 再生機を落とすだけ | — |
| 6.6 | シェル・バルーンの切り替えで止めない | Dispatcher | dispatcher を作り直さない道では何もしない | — |
| 6.7 | 全部止める口 | Dispatcher, Playback | `DispatcherMsg::StopParallel` | — |
| 6.8 | 流れの終わりを主の終わりとしない | FlowSinks, ParallelComplete | 寿命の受け手を複製しない・`TalkDone` を送らない | — |
| 6.9 | 中断で流れの窓の動きを飛ばさない | MoveFlow | 印の主のトークの番号は流れでは無し | — |
| 7.1 | どの入口でも同じ | ParallelEntry | 入口の表 | — |
| 7.2 | 返事は在ったと数え、主には無かったと扱う | ParallelEntry | 入口の表 | — |
| 7.3 | 捨てず待たせずすぐ流す | ParallelEntry | 入口の表（置き換えない出どころ・`nobreak`） | — |
| 7.4 | NOTIFY の返事は読まない | ParallelEntry | 変えない | — |
| 7.5 | 挨拶の返事は台本なしと同じに進める | ParallelEntry | 入口の表（起動・終了・切り替え） | — |
| 7.6 | 始まりと終わりを知らせない | ParallelEntry, FlowSinks | 封をしない・`OtherGhostCueSink` を複製しない | — |
| 7.7 | `OnTranslate` を掛けない | ParallelEntry | `StartParallel` は翻訳の預けに掛からない | — |
| 7.8 | 選択肢の待ちをそのままにする | ParallelEntry, Dispatcher | 帳簿に触らない・主を閉じない | — |
| 7.9 | 交代モードで順番を待たせない | Dispatcher | 開始の門に問わない | — |
| 7.10 | 外からの台本の受け付けの決まり | ParallelEntry | `accepts` を同じに当てる | — |
| 7.11 | `Tag` つきは流れの終わりで完了を送る | ParallelComplete | `completes.parallel`・`ParallelDone` | 1 本 |
| 8.1 | 印の無い台本は今までどおり | ScriptCompile, Dispatcher, Playback | 読み分けは印が無ければ全部 `Main` | — |
| 8.2 | 正典のタグと置き換えの決まりを変えない | ParallelEntry | 分けは `start_talk` の手前 | — |
| 8.3 | §8 の行 | Docs | `doc/COMPAT_ARCHITECTURE.md` | — |
| 8.4 | 作者向けの説明 | Docs | `doc/parallel-script.md` | — |
| 8.5 | 決定論のテスト | 全部 | 「Testing Strategy」 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| ParallelTypes | areka-talk | 流れの識別と先頭の判定 | 1.1, 2.9, 3.6 | なし | Service |
| NextDue | dola | 次に配る項目の時刻を答える | 5.7 | なし | Service |
| ParallelReader | areka-sakura | 命令ごとの読み分け | 1.5, 2.3〜2.6, 3.1, 3.3, 4.1, 4.5 | areka-parsers (P0) | Service |
| ScriptCompile | areka-sakura | 区間の切り出しと 1 本の組み立て | 1.7, 2.1〜2.3, 2.8〜2.10, 3.3〜3.5, 3.7, 3.9, 4.2, 4.3, 4.6, 5.6, 8.1 | ParallelReader (P0) | Service |
| StrictPoints | areka-sakura | 検出点と表ごとの控え | 4.4 | ScriptCompile (P0) | Service |
| ParallelFlow | areka-sakura | 流れ 1 本の駆動 | 3.2, 5.2, 5.6, 6.1 | NextDue (P0) | State |
| Playback | areka-sakura | 主と流れを時刻の順に進める | 1.6, 1.7, 2.1, 2.7, 3.5, 3.6, 3.9, 5.1〜5.5, 5.7, 6.2〜6.5, 6.7, 8.1 | TalkDriver (P0), ParallelFlow (P0) | Service, State |
| ParallelEntry | areka-kanade | 入口の分けと開始の組み立て | 1.1〜1.4, 3.8, 7.1〜7.8, 7.10, 8.2 | ParallelTypes (P0) | Service |
| ParallelComplete | areka-kanade | `Tag` つきの 1 本の完了 | 1.6, 6.8, 7.11 | ParallelEntry (P0) | State |
| MoveCompleteGate | areka-kanade | 流れの移動の知らせを通す | 3.6 | ParallelTypes (P0) | Service |
| Dispatcher | areka-ghost | `Playback` を持ち、流れを始めて止める | 1.1, 1.2, 1.4, 1.8, 6.2, 6.4, 6.6, 6.7, 7.8, 7.9, 8.1 | Playback (P0) | Service, State |
| FlowSinks | areka-ghost・areka-session | 流れに複製する受け手の並び | 1.2〜1.4, 3.2, 3.8, 6.8, 7.6 | BootCueSink (P0) | Service |
| SerikoFlow | areka-seriko | 流れ用の複製 | 3.2, 3.10 | FlowSinks (P0) | Event |
| TextFlow | areka-emo-text | 流れの `\s` で字の行き先を引き直す | 3.2, 3.10 | FlowSinks (P0) | Event |
| MoveFlow | areka-runtime | 流れの印・札・預かり | 3.6, 6.9 | ParallelTypes (P0) | Event, State |
| Ledger | areka-runtime | 台帳の `parallel` の行 | 4.5 | — | — |
| CheckScript | areka | 読み分けの表で診る | 2.2, 4.4, 4.5 | ParallelReader (P0) | Service |
| Docs | doc | 説明と §8 | 8.3, 8.4 | — | — |

### 契約の型（areka-talk）

#### ParallelTypes

| Field | Detail |
|-------|--------|
| Intent | 流れを名指す型と、kanade が使う先頭の判定を置く |
| Requirements | 1.1, 2.9, 3.6 |

```rust
// crates/areka-talk/src/parallel.rs
/// 印の `\!` の名前。
pub const PARALLEL_COMMAND: &str = "parallel";

/// 台本がパラレルの 1 本か。最初の文字から `\![parallel]` で始まるかだけを見る（純粋）。
pub fn is_parallel_script(script: &str) -> bool;

/// パラレルの流れの識別。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum ParallelId {
    /// パラレルの 1 本。番号は kanade がトークと同じ数え手から取る。
    Script(TalkId),
    /// 主のトーク `talk` の `index` 番目（1 から）のパラレルの区間。
    Section { talk: TalkId, index: u32 },
}

/// 合図を運んだ流れ（主のトークか、パラレルの流れ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlowId {
    Main(TalkId),
    Parallel(ParallelId),
}
impl FlowId {
    /// 主のトークならその番号。
    pub fn main_talk(self) -> Option<TalkId>;
}

/// パラレルの 1 本の流れの終わり（再生 → dispatcher → kanade）。区間では送らない。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelDone { pub talk_id: TalkId, pub reason: ParallelEndReason }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ParallelEndReason { Ended, Stopped }

// crates/areka-talk/src/lib.rs
pub enum TalkCommand {
    Start(StartTalk),
    /// パラレルの 1 本を始める（今のトークを閉じない）。`kind` は読まない。
    StartParallel(StartTalk),
    ResolveChoice { talk_id: TalkId, id: String },
    CancelChoice { talk_id: TalkId },
}
pub struct ReleaseLine(Arc<dyn Fn(FlowId, TimePoint) -> bool + Send + Sync>);
pub struct ReleaseHandle { flow: FlowId, line: ReleaseLine }   // flow(&self) -> FlowId
```

- `is_parallel_script` は、入口が `start_talk` へ渡す台本（SEND では改行を除いた後）に当てる。前に `\0`・空白・改行が 1 つでも在れば偽である。
- `StartParallel` の中身は `StartTalk` をそのまま使う。出口の決まりが、主のトークの開始と同じ欄（出どころ・送り手・実行役）へ同じ関数で書ける。
- 区間の番号は再生の側が 1 から振る。kanade の数え手を使わない。

### 時刻の表（dola）

#### NextDue

| Field | Detail |
|-------|--------|
| Intent | 取り出さずに、次に配る項目の時刻を答える |
| Requirements | 5.7 |

```rust
impl<T> TimedSchedule<T> {
    /// 次に取り出す項目（合図か区切り）の、今の起点での絶対の時刻。
    /// 項目を配り終えた後は、占有の終わりの時刻。区切りで止まっている間は `None`。
    pub fn next_due(&self) -> Option<TimePoint>;
}
impl CuePlayer {
    /// 再生中なら時刻の表の `next_due`。待ちの状態と完了の後は `None`。
    pub fn next_due(&self) -> Option<TimePoint>;
}
```

- 答えは呼ぶたびに今の起点から計算する。起点の置き直しと区切りの解きの後も、そのまま正しい。
- 再生機が完了へ移るのは、項目を配り終え、占有の終わりの時刻に `step` を受けた時だけである。だから `next_due` は、配り終えた後も完了するまで占有の終わりの時刻を答える。呼び手は完了を「時刻の在る 1 件」として合流に入れる。
- 値は `TimePoint` の範囲の端へ張り付くことがある。呼び手は「`next_due() <= now` なのに `step(now)` が何も配らない」場合に、その流れをその刻みの候補から外す（終わらないくり返しを作らない）。
- **越えた区切りも 1 件**: `step` は今、止まらずに越える区切り（先に届いた解きを覚えている `WaitForRelease`・選択肢が 1 つも残っていない `WaitForChoice`）の後、同じ呼び出しの中で次の項目まで配る。流れと合流すると、区切りの後ろの合図が、それより早い時刻のほかの流れの合図を追い越す。`step` は区切りを越えた所で `StepOutcome::Passed` を返し、次の項目は次の `step` が配る。`tick` は `Delivered` と `Passed` の間くり返すので、`tick` の結果は今と同じである。
- `pending_payloads` は公開しない。流れが `CuePlayer` を使うので要らない。

### 読み分けと組み立て（areka-sakura）

#### ParallelReader

| Field | Detail |
|-------|--------|
| Intent | 命令 1 つずつに、主のトークの命令か・流れで当てるか・読み捨てるか・印かを答える |
| Requirements | 1.5, 2.3〜2.6, 3.1, 3.3, 4.1, 4.5 |

```rust
// crates/areka-sakura/src/parallel.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParallelRead {
    /// 主のトークの命令（区間の外）。
    Main,
    /// パラレルの 1 本の先頭の印。
    Head,
    /// 区間を開く印。
    Open,
    /// 区間を閉じる印。
    Close,
    /// 流れの命令として当てる。
    Apply,
    /// 読み捨てる。
    Discard(ParallelFault),
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParallelFault {
    /// 流れで効かないタグ。
    Tag,
    /// 効かない位置の印（先頭以外の引数なしの印・パラレルの 1 本の中の区間の印）。
    MarkMisplaced,
    /// 区間の中の開く印。
    NestedOpen,
    /// 区間の外の閉じる印。
    StrayClose,
    /// 引数が `1` でも `0` でもない印。
    MarkArgument,
}

/// 台本の全部の命令の読み分け（命令と同じ長さ・純粋）。`\e` の後ろも答える。
pub fn read_all<'a>(
    instructions: impl Iterator<Item = &'a Instruction>,
    parallel_script: bool,
) -> Vec<ParallelRead>;
```

**読み方**

- `parallel_script` が真（パラレルの 1 本）: 添字 0 の引数なしの印が `Head`。後ろは全部、流れの命令として表を引く。区間の印と、後ろの引数なしの印は `Discard(MarkMisplaced)`。
- 偽（主のトーク）: 区間の外は `Main`。開く印から閉じる印までの中の命令は、流れの命令として表を引く。区間の外の引数なしの印は、添字 0 でも `Discard(MarkMisplaced)`（主のトークとして始まった台本の先頭の印は、`OnTranslate` の結果に付いた印である）。

**当てるタグの表**（流れの命令に引く。`Instruction` の列挙子を全部並べ、`_` の腕を置かない）

| 命令 | 答え |
|---|---|
| `Wait`・`SpeakerScope`・`Surface`・`End` | `Apply` |
| `GenericCommand` で、名前と引数の頭が次のどれかに当たる: `bind`・`bind-noevent`・`anim`・`move`・`moveasync`・`sound`・`\v` の運び手・`set,alignmenttodesktop`・`set,alignmentondesktop`・`set,sticky-window`・`reset,sticky-window`・`execute,resetwindowpos`・`set,zorder`・`reset,zorder`・`set,windowstate`・`set,scaling`・`set,alpha`・`play,pos`・`play,zorder`・`play,scale`・`play,alpha`・`play,crop`・`play,sound,fade`・`play,fastforward`・`play,fastmode,1`・`play,fastmode,0` | `Apply` |
| ほかの `GenericCommand`（`raise`・`notify`・`embed`・`raiseother`・`notifyother`・切り替え・読み直し・`open`・`\j`・`set,choicetimeout`・`set,balloontimeout`・バルーンの位置・プロパティほか） | `Discard(Tag)` |
| `Text`・`SystemVar`・`NewLine`・`Clear`・`Cursor`・`BalloonSurface`・`Font`・`Choice`・`Anchor`・`AnchorEnd`・`Quit`・`CharCodeDropped`・`Append`・`NoChoiceTimeout` | `Discard(Tag)` |
| `Raw`（腕の無いタグ） | `Apply`（合図を作らず、今の `raw_ignored` の警告 1 件が残る） |

- 表は名前と引数の頭の列で持つ（`&[&[&str]]`）。`play,sound,fade` は 3 つ目まで、`play,fastmode,1` は値まで見る。
- **腕の無いタグ**: 書ける物の表の `\i`・`\_v`・`\_V`・`\8`・`\__w` も、読み捨てる物の表の `\x`・`\_q`・`\__v`・`\t` も、今は腕が無く `Raw` になる。主のトークでも流れでも合図にならず、記録は今の `raw_ignored`（綴りの頭つきの警告 1 件）のままである。腕を足す spec が、列挙子を足した時に、流れで当てるか読み捨てるかをこの表に足す。
- 受け手のまだ無い名前（`anim`・`sound`・`play,…`）は `Apply` で、合図は流れの受け手へ配られ、誰も拾わない。主のトークに書いたときと同じである（要件 3.3）。

#### ScriptCompile

| Field | Detail |
|-------|--------|
| Intent | 読み分けの表に従い、主の表・区間の表・パラレルの 1 本の表を組む |
| Requirements | 1.7, 2.1〜2.3, 2.8〜2.10, 3.3〜3.5, 3.7, 3.9, 4.2, 4.3, 4.6, 5.6, 8.1 |

```rust
// crates/areka-sakura/src/compile.rs
pub struct CompiledTalk {
    pub sheet: CueSheet,
    pub end: TalkEndReason,
    /// 開く印の順のパラレルの区間。主の表の i 番目の「区間を始める合図」が i 番目に当たる。
    pub sections: Vec<CueSheet>,
}
pub fn compile(instructions: &[Instruction], vars: &SystemVarSnapshot) -> CompiledTalk;
/// パラレルの 1 本を組む。先頭の印を除き、頭の全消しを置かない。字を当てないので変数の値は受けない。
pub fn compile_parallel(instructions: &[Instruction]) -> CueSheet;
```

待ちを引き継ぐ `compile_carrying` にも同じ `sections` が付く。

**走査の決まり**

- 時刻とスコープを、積む先の表ごとに持つ。区間の中の待ち（`Wait`・時間つきの `\!` の待つ長さ）は区間の時刻だけを進め、主の時刻を進めない。合図を組む関数 `emit` は今のまま 1 つである。
- **開く印**: 今のスコープを控え、区間の表を時刻 0 から始める。
- **閉じる印・走査の終わり**: 区間を閉じ、スコープを控えた値へ戻す。区間の表に合図が 1 つでも在れば、`sections` に足し、主の表の今の時刻へ「区間を始める合図」（運び手の名前 `PARALLEL_COMMAND`・引数 `["1"]`・長さ 0・スコープは控えた値）を 1 つ置く。合図が 1 つも無ければ、表も合図も作らず `debug!`（`parallel_section_empty`）を残す。
- **`\e`**: 区間の中でも走査の全部を打ち切る。区間はそこまでで閉じ、後ろは主のトークも再生しない。
- **`\-`**: 流れの中では読み捨てて走査を続ける。主の表の中では今のまま走査を打ち切る。
- **台本の全部を先に読む判定**: 終わりの理由（`end_reason_of`）と選択肢の待ち時間（`written_choice_timeout`）は、読み捨てる命令からは読まない。区間の中の `\-` は終わりの理由を `Quit` にせず、区間の中の `\*` と `\![set,choicetimeout,…]` は主のトークの待ち時間を変えない。区間の中の `\e` は台本の終わりとして読む。
- **追記の頭の読み**（`read_append`）: 同じ読み分けを通し、区間の中の `\-`・`\q`・待ち時間の指定を除いて読む。kanade が作る帳簿（選択肢の ID・待ち時間・待ちを引き継ぐか）と、再生の側が実際に出す選択肢がそろう。先頭の `\C` の後に区間が続く台本は、今までどおり追記の台本である。`\![parallel]` の後ろに書いた `\C` は、読み捨てる物の表のとおり読み捨てる。
- **同期の `\![move]`**: `--event=` つきなら、積む先の表に `WaitForRelease` の区切りを置く（今の腕のまま）。
- **名指しの先読み**（`surface_follows`）: 今の関数のまま使う。開く印は `\!` として読み飛ばすので、`\p[2]\![parallel,1]\s[20]…` の名指しには「面の指令が続く」の印が付く。区間の中の名指しの先読みは、閉じる印で止める（閉じた後はスコープが戻る）。
- **アンカーの対応の判定**（`pair_anchors`）: 区間の中の命令を除いた列で行う（添字は元のまま）。
- **頭の全消し**: 主の表だけに、`balloon-append-tags` の着地した条件のまま置く。区間を始める合図も合図の 1 つと数える（今も `\![parallel,1]` は運び手の合図である）。区間の表とパラレルの 1 本の表には置かない。
- **読み捨ての記録**: `Discard(Tag)` は `warn!`（`parallel_tag_discarded`・欄 `tag` にタグの名前、`\!` は名前と第 1 引数）を 1 件。続いた `Text` は 1 続きで 1 件にまとめる。印の書き誤りは `warn!`（`parallel_mark_discarded`・欄 `reason` に `misplaced`・`nested_open`・`stray_close`・`argument`）を 1 件。どちらも合図を作らず、走査を続ける。

**Implementation Notes**

- 印の無い台本では、読み分けが全部 `Main` になり、走査は今と同じ合図の列を作る。今の `compile_*_tests` をそのまま通す。
- `scan` の引数に走査の形（主のトーク・パラレルの 1 本）を足す。積む先を替える部分は `parallel.rs` の小さい型へ置き、`compile.rs` を 1,000 行の内に保つ。

#### StrictPoints

| Field | Detail |
|-------|--------|
| Intent | 読み捨てと印の書き誤りの検出点と、表ごとの strict の控え |
| Requirements | 4.4 |

| 検出点 | `kind` | 場合 | `message` |
|---|---|---|---|
| `ParallelTagIgnored` | `ignored` | 流れで効かないタグ | `this tag has no effect in a parallel flow; playback drops it` |
| `ParallelMarkMisplaced` | `ignored` | 効かない位置の印 | `the parallel mark has no effect at this position; playback drops it` |
| `ParallelNestedOpen` | `unpaired_tag` | 区間の中の開く印 | `a parallel section is already open; playback ignores this open mark` |
| `ParallelStrayClose` | `unpaired_tag` | 区間の外の閉じる印 | `no parallel section is open; playback ignores this close mark` |
| `ParallelMarkUnreadable` | `unreadable_argument` | `1` でも `0` でもない引数 | `the parallel mark takes 1 or 0; playback drops it` |

- `kind` の綴りは足さない。`check_script` の利用者は今の 7 つの綴りのまま読める。行は `doc/ssp-mcp/areka-tools.md` ⑶ の 2 つの表に足す（突き合わせの試験 `strict_judges_tests.rs` が在る）。
- 印は読み分けが先に受けるので、`StrictJudges::command_handled` には渡らない。台帳には `parallel` の行（担当 `ScriptCompile`）を足し、台帳を「拾われる `\!` の一覧」のまま保つ。
- **控えの番号**: 合図の順番は表ごとに数える。主の表は今のまま（頭の全消しか追記の合図が順番 0・区間を始める合図も 1 つと数える）。区間の表とパラレルの 1 本の表は、最初の合図が順番 0 である。
- **控えの持ち方**: `compile_strict` は、主の表の控えと、区間ごとの控えの列を返す。流れは自分の控えと自分の覆い `StrictTap` を持ち、流れが末尾まで再生した時に残りを記録する。止められた流れの残りは記録しない（主のトークの打ち切りと同じ）。
- 始まらない区間（合図が 1 つも無い区間）の中の検出点は、主の表の控えへ、開く印の位置の順番で入れる。

#### ParallelFlow

| Field | Detail |
|-------|--------|
| Intent | 流れ 1 本の再生機と受け手を持ち、1 件ずつ進める |
| Requirements | 3.2, 5.2, 5.6, 6.1 |

**State Management**

- 状態は 2 つ。`Armed`（パラレルの 1 本が最初の刻みを待つ・表と受け手を持つ）と `Driving`（`CuePlayer` を持つ）。区間の流れは `Driving` から始まる。
- 口: `arm(now)`（起点を押して再生機を作り、受け手を登録する）・`next_due()`・`step(now) -> StepOutcome`・`release(at)`・`is_completed()`。
- 選択肢の待ち・完了の知らせの送り・待ちの引き継ぎは持たない。完了は `Playback` が見る。
- 流れを落とすと再生機と受け手の複製が落ち、残りの合図は配られない。もう配った合図の結果は取り消さない。

#### Playback

| Field | Detail |
|-------|--------|
| Intent | 主のトークの駆動 1 つと流れの列を持ち、全部の合図を 1 つの順で配る |
| Requirements | 1.6, 1.7, 2.1, 2.7, 3.5, 3.6, 3.9, 5.1〜5.5, 5.7, 6.2〜6.5, 6.7, 8.1 |

**Responsibilities & Constraints**

- 持ち主は dispatcher の状態で、dispatcher のスレッドの中だけで使う（`Send` でない）。
- 主のトークは今の `TalkDriver` が受け持つ。台本の読みと compile・選択肢の待ち・待ちの引き継ぎ・strict・完了の知らせの決まりは変えない。
- 流れの数に上限を置かない。

##### Service Interface

```rust
// crates/areka-sakura/src/playback.rs
/// 区間の流れの受け手を作る口（主のトークの開始ごとに 1 つ）。
pub type SectionSinks = Box<dyn FnMut(ParallelId) -> Vec<Box<dyn CueSink + Send>>>;

pub struct MainStart {
    pub start: StartTalk,
    pub sinks: Vec<Box<dyn CueSink + Send>>,
    pub section_sinks: SectionSinks,
    pub system_vars: SystemVarSnapshot,
    pub strict: Option<StrictHooks>,
}
pub struct ParallelStart {
    pub start: StartTalk,
    pub sinks: Vec<Box<dyn CueSink + Send>>,
    pub strict: Option<StrictHooks>,
}

impl<D> Playback<D>
where
    D: From<TalkDone> + From<ChoiceWaiting>,
{
    /// `done` は主のトークの完了の口（今の `TalkDriver` と同じ）。`parallel_done` はパラレルの 1 本の終わりの口。
    pub fn new(done: Sender<D>, parallel_done: Box<dyn FnMut(ParallelDone)>) -> Self;
    pub fn start_main(&mut self, start: MainStart);
    pub fn start_parallel(&mut self, start: ParallelStart);
    pub fn tick(&mut self, now: TimePoint);
    pub fn resolve_choice(&mut self, id: &str);
    pub fn release(&mut self, flow: FlowId, at: TimePoint);
    /// 主のトークだけを閉じる（`TalkDone{Interrupted}` を 1 回送る）。流れは残る。
    pub fn close_main(&mut self);
    /// 選択肢の待ちを次のトークへ残して主のトークを閉じ、残っている選択肢を返す。
    /// 主のトークがもう終わっていれば `None`。
    pub fn close_main_keeping_choices(&mut self) -> Option<Vec<PendingChoice>>;
    /// 走っている流れを全部止める。パラレルの 1 本ごとに `ParallelDone{Stopped}` を送る。
    pub fn stop_parallel(&mut self);
    pub fn parallel_count(&self) -> usize;
}
```

- Preconditions: `start_main` の前に、呼び手が前の主のトークを `close_main` で閉じている。閉じていなければ `error!` を残して閉じてから始める。
- Postconditions: `TalkDone` は主のトーク 1 本につき高々 1 回、`ParallelDone` はパラレルの 1 本につき高々 1 回、それぞれの口へ送る。
- 主のトークの完了の口の型の縛りは今のまま変えない（ほかのクレートの試験が自分の型で使っている）。dispatcher は `parallel_done` に、自分の受け箱へ `DispatcherMsg::ParallelDone` を入れる閉包を渡す。
- Invariants: 合図を受け手へ送るのは、このオブジェクトを呼んだスレッドだけである。
- `close_main_keeping_choices` は、主のトークの受け手の複製から `choice_wait_kept` を配り、残っている選択肢を写し取ってから、`close_main` と同じに閉じる。最初の刻みの前なら、引き継いだ選択肢をそのまま返す。
- 引き継いだ選択肢つきの開始は、`start_main` に渡す `StartTalk` の `meta.choice_carry` で受ける。別の口は作らない。引き継いだ主のトークに `resolve_choice` が区切りより先に届いたら、今のまま覚え、区切りに着いた `step` の後始末で解く。

##### 進める手（`tick`）

1. **始める**: 最初の刻みを待つ主のトークと、`Armed` の流れ（届いた順）の起点を `now` に押す。流れには「始まった時刻」と通し番号（届いた順に取ってある）が付く。
2. **1 件ずつ配る**: 主のトークと全部の流れのうち、`next_due() <= now` でいちばん時刻の早い物を 1 つ選び、`step(now)` を 1 回呼ぶ。同じ時刻なら主のトークが先、流れどうしは（始まった時刻, 通し番号）の小さい方が先である。`step` が完了を返したら、次の候補を選ぶ前に、その場で 4 の後始末を行う。候補が無くなるまでくり返す。
3. **区間を始める**: 主のトークの `step` が区間を始める合図を配ったら、その場で、n 番目の区間の表に起点（合図の発火時刻）を押し、`section_sinks(ParallelId::Section{..})` の受け手を登録して流れの列へ足す。続けて、その流れを `next_due()` が起点と等しい間だけ進める（区間の頭の合図）。それから 2 へ戻る。
4. **後始末**（完了した物ごとに、完了したその場で行う）: 主のトークは今の後始末（完了なら受け手を落としてから `TalkDone`・選択肢の待ちに入ったら `ChoiceWaiting`）。完了した流れは列から外し、パラレルの 1 本なら `ParallelDone{Ended}` を送る。

- 区間を始める合図を見分けるのは、主の再生機に最後に登録する内側の受け手 1 つである（運び手の名前と引数で見る）。合図は書いた順に 1 回ずつ配られるので、n 番目の合図が n 番目の区間に当たる。
- `resolve_choice` と `release` は、区切りを解いた後、最後に受けた刻みの時刻で 2〜4 を行う。1 は行わない（まだ始まっていない流れを、古い刻みの時刻で始めない）。次の刻みを待たない。
- `release(FlowId::Main(id), at)` は今の主のトークの腕（番号が違えば捨てる）。`release(FlowId::Parallel(id), at)` はその流れだけを解く。相手が居なければ `debug!`（`release_wait_stale`）。
- `start_parallel` は、台本を読んで `compile_parallel` で組む。表が空なら、受け手に何も配らずに `ParallelDone{Ended}` を送って終える。空でなければ `Armed` で列へ足す。
- 流れの列は線形に探す。流れが数百本になって遅いと測れたら、`BinaryHeap` へ替える。

**Implementation Notes**

- `TalkDriver` の `on_tick` を「始める・次の時刻・1 件進める・後始末」に分けて出す。後始末は、覚えた選択で区切りを解いた時に自分で再生機を進めず、次の候補選びへ戻す（続きもほかの流れと時刻の順に並べる）。まとめて呼べば今と同じ動きである。`spawn_talk_on`・`spawn_talk`・`talk_handler` は、`Playback` に主のトーク 1 本を渡す包みとして残す（ほかのクレートの試験が使う）。この包みは `section_sinks` に空の列を返す口を、`parallel_done` に何もしない閉包を渡すので、区間の流れは受け手なしで進む。
- 危うい所: 主のトークの終わりの知らせ（受け手が落ちる時の知らせと `TalkDone`）の順。この知らせは、主の再生機の占有の終わりの時刻の 1 件として合流の順に入る。それより前の時刻の合図は全部その前に、後の時刻の流れの合図は全部その後に並び、刻みの間隔で順は変わらない。試験で固定する。

### 運行（areka-kanade）

#### ParallelEntry

| Field | Detail |
|-------|--------|
| Intent | 台本がパラレルの 1 本なら、枠・帳簿・`prev_talk` に触らない開始へ分ける |
| Requirements | 1.1〜1.4, 3.8, 7.1〜7.8, 7.10, 8.2 |

```rust
// crates/areka-kanade/src/schedule/parallel.rs
/// 番号だけ取り、相・選択肢の帳簿・`prev_talk` に触らずに `Action::StartParallel` を作る。
pub(super) fn start(state: &mut State, script: String, origin: ScriptOrigin) -> (TalkId, Action);
/// 台本がパラレルの 1 本なら `start` の結果、そうでなければ台本を返す。
pub(super) fn start_if(state: &mut State, script: String, origin: ScriptOrigin)
    -> Result<(TalkId, Action), String>;
```

**入口の表**（どの行も、今の「台本を主のトークとして始める」判断より前で分ける）

| 入口 | 台本がパラレルの 1 本のとき |
|---|---|
| 定常の返事の相の腕（`steady.rs` の `on_reply`。アンカーとクリックの段の返事が落ちてくる所を含む） | `[StartParallel]` だけを返す。話していても、置き換えない出どころ（`OnSecondChange` ほか）・拡大率のイベント・`OnRaiseOtherFailure`／`OnNotifyOtherFailure` の返事でも同じで、捨てず、待ちの列へ入れない。段の続きのイベントは、今の作りどおり送られない |
| 選択肢の段の返事（`on_cascade_reply`） | 続きの段（`OnChoiceSelect`）を送らず、`[ResolveChoice, StartParallel]` を返す |
| 選択肢の時間切れの返事（`on_timeout_reply`） | `[CancelChoice, StartParallel]` を返す（台本が返らなかったときと同じ閉じ方） |
| 選択肢の `script:`（`steady_choice_script.rs`） | `[ResolveChoice, StartParallel, 答えの控え]` を返す |
| 外からの台本と SHIORI の post の SEND（`sstp::on_send`） | 受け付けの判定 `accepts` を `nobreak` の判定より先に当てる。受けないなら今の `drop_post`。受けるなら `[StartParallel]`（待ちの列へ入れない・帳簿を消さない・翻訳しない）。`Tag` の札は ParallelComplete へ預ける |
| 外から頼まれたイベントの返事（`sstp::on_notify_reply`） | `[StartParallel]`（`nobreak` でも待ちの列へ入れない） |
| `OnHostComplete` の返事（`host_complete::on_complete_reply`） | 相が生きていれば `[StartParallel]`（待ちの列へ入れない） |
| 起動の挨拶（`boot.rs` の `BootType`・`BootMain`） | 挨拶の台本が無いときの道 `to_baseware_version(state, None, config)` へ進み、一括の頭に `StartParallel` を足す。`BootType` の返事でも `OnBoot` を送らない |
| 終了の挨拶（`close.rs`・`close_all.rs`） | 挨拶なしで降ろす道（`Unloading{CloseSilent}`）へ進み、`StartParallel` を足す。`OnCloseAll` の返事でも `OnClose` を送らない |
| 切り替えの挨拶（`change.rs` の `on_reply_wait`） | 同じく挨拶なしで降ろす道へ進む。`OnGhostChanging` の返事でも `OnClose` を送らない |
| 切り替えを譲った後の返事（`change.rs` の `on_yielded_reply`） | 台本が返らなかったときの道（終了の要求を続ける）へ進み、`StartParallel` を足す |

- **入口が開始に書く印**: strict の印（`sstp.rs` の `mark_strict`）と送り手（同じく `mark_sender`・`steady_choice_script.rs`）は、`Action::StartTalk` だけを見て書いている。`StartParallel` にも書くように、下の「開始の中身を取り出す関数」を使う。
- 待ちの列（`wait_queue.rs`）は変えない。列へ入れる 4 か所が上の表で先に分けるので、パラレルの 1 本は列に入らない。
- NOTIFY で送ったイベントの返事は、今どおり型の上で台本を運ばない。変える所は無い。
- 表に無い相（起動の挨拶の再生中など、今も台本を始めない相）で届いた返事は、今の扱いのままにする。
- **`OnTranslate` の結果の先頭に印が付いた台本**: パラレルの 1 本かどうかは、ここ（翻訳の前）で決まっている。主のトークとして始まった台本は、翻訳の結果が印で始まっても主のトークのまま再生し、compile がその印を読み捨てて記録する（`parallel_mark_discarded`・`reason=misplaced`）。

**出口の決まり**

| 決まり | `StartParallel` への当て方 |
|---|---|
| 出どころ（`talk_origin::stamp`）・送り手（`other_ghost::stamp_sender`）・実行役（`talk_meta::stamp_runner`）・台本の記録（`script_log::record`） | 主のトークの開始と同じに当てる。`Action` から開始の中身を取り出す関数 1 つを `parallel.rs` に置き、4 つの決まりが使う |
| 翻訳（`translate.rs`）・喋った中身の封（`talk_spoken.rs`）・バルーンのイベントの控え（`balloon_events.rs`）・選択肢の待ちの引き継ぎ（`choice_carry.rs`） | 当てない。これらは `Action::StartTalk` だけを見るので、ファイルを変えない |

- `Action::StartParallel(StartTalk)` を `Action::StartTalk` と別の腕にする。今ある決まりと後から足す決まりは、名指ししない限りパラレルの開始に効かない。主のトークを数える側へ黙って入らない。
- `Status`・`OnSecondChange` の GET と NOTIFY の別・台詞の切れ目の見極め・待ちの列の開始は、相だけを読む。`start` は相を書かないので、どれも変わらない。

#### ParallelComplete

| Field | Detail |
|-------|--------|
| Intent | `Tag` つきで届いたパラレルの 1 本の完了を、流れの終わりで送る |
| Requirements | 1.6, 6.8, 7.11 |

**State Management**

- `CompleteState` に `parallel: BTreeMap<TalkId, PostTicket>` を足す。上限は置かない。主のトークの `playing` には触らない。
- `Input::ParallelDone(done)`: 札が在れば取り出して決める。`Ended` は `PostResult::Completed`、`Stopped` は `PostResult::Interrupted`。札が無ければ `trace!` だけを残す。kanade は走っている流れを覚えない。
- 生きている相を出る時（`post_settle::settle_shutdown`）: 残っている札を全部 `Interrupted` で決める。降ろす時は kanade が dispatcher より先に止まり、止められた流れの知らせを受け取れないためである。
- 送り方は今の `OnHostComplete` のまま（Reference0 は命令の名前、Reference1 は `completed` か `interrupted`、`Status` は 200）。

#### MoveCompleteGate

`Input::MoveComplete` の番号を `flow: Option<FlowId>` へ替える。同期の移動の知らせを送らない条件「今のトークの番号でない」は、主のトークの流れ（`FlowId::Main`）と番号なしにだけ当てる。パラレルの流れの移動は、相が定常なら必ず送る。送った後（送らなかった時も）、今のまま札で区切りを解く。

### 配送（areka-ghost・areka-session）

#### Dispatcher

| Field | Detail |
|-------|--------|
| Intent | `Playback` を持ち、主のトークの枠と開始の門を今のまま保ちながら、流れを始めて止める |
| Requirements | 1.1, 1.2, 1.4, 1.8, 6.2, 6.4, 6.6, 6.7, 7.8, 7.9, 8.1 |

**State Management**

- 枠は `active: Option<TalkId>` にする（トークのスレッドの取っ手を持たない）。`talk_carriers` は無くなる。
- 走っているパラレルの 1 本の番号の集まり（`BTreeSet<TalkId>`・上限なし）を持つ。`StartParallel` で足し、`ParallelDone` で外す。`Playback` を作り直す時に、残っている番号へ `Stopped` を送るために使う。
- 完了の口は今のまま自分の受け箱である。`Playback` が送った `TalkDone`・`ChoiceWaiting` は、後の伝言として届く。古いトークの完了を捨てる判定・選択肢の待ちの知らせと押下の選択の順は、今のまま働く。

| 伝言 | 働き |
|---|---|
| `Start`（待ちを引き継がない台本） | 主のトークを閉じる（`close_main`）→ 残していた待ちが在れば、登録の原本の受け手へ `choice_wait_dropped` → 開始の門 → 受け手を複製して `begin_talk` → `start_main`。区間用の受け手を作る口も渡す |
| `Start`（`meta.choice_carry` を持つ追記の台本） | `close_main_keeping_choices` の答えを `wait_kept` と `choice_carry.choices` へ入れる（枠が空で `wait_kept` が在れば、その値を渡す。`None` なら空の列と、今の `choice_wait_already_ended` の記録）→ 開始の門 → 後は上と同じ |
| `ReleaseHeld`・`DropHeld` | 今のまま。放した時は `start_main` の後に、覚えた指示を着いた順に当てる（選択は `resolve_choice`・中断は `close_main`） |
| `Done` | 今の 1 本の完了なら kanade へ送り、枠を空け、残していた待ちの終わりを知らせ、開始の門へ終わりを伝える（スレッドの合流は無くなる） |
| `StartParallel` | 主のトークを閉じない。開始の門に問わない。`parallel_sinks` を複製して `begin_flow(ParallelId::Script(talk_id), 出どころ, 付帯情報)` を呼び、`start_parallel` |
| `Tick` | 枠が空でも `playback.tick(now)` を呼ぶ |
| `ResolveChoice`・`CancelChoice` | 今のまま番号を突き合わせ、`resolve_choice`・`close_main`（枠は完了が届くまで残す） |
| `ReleaseWait { flow, at }` | `playback.release(flow, at)` |
| `StopParallel` | `playback.stop_parallel()` |
| `ParallelDone`（`Playback` の口から自分の受け箱へ届く） | `KanadeMsg::ParallelDone` として kanade へ送る |
| `Close` | 主のトークを閉じ、残していた待ちの終わりを知らせ、流れを全部止め、持っている開始を手放して止まる |

- **開始の門が覚える指示の型**: `dispatcher_hold.rs` に `enum HeldOrder { ResolveChoice(String), Cancel }` を置く。`TalkHold::remember` が受け、`TalkHold::release` が返す。門の決まり（覚える条件・捨てる時・記録）は変えない。
- **区切りを解く線**: 起動の時に、主のトークの並びと同じに、`parallel_sinks` の原本にも `bind_release_line` を呼ぶ。複製はこの線を写すので、流れの `MoveCueSink` も札を作れる。
- `StartParallel` は、`wait_kept`・持っている開始・覚えた指示のどれにも触らない。
- 区間用の受け手を作る口: 主のトークの開始の時に、`parallel_sinks` の複製 1 組と、その台本の出どころ・付帯情報を閉包に持たせる。呼ばれるたびに、その組をもう 1 度複製し、`begin_flow(ParallelId::Section{..}, …)` を呼んで返す。閉包の持つ組は合図を送らないので、落ちても何も知らせない。
- 交代モードで画面に出ていない席でも、流れは受け手へそのまま当たり、窓は隠れたままにする。隠れている間に流れがスコープの窓を新しく出しても見えないことを E2E の試験で固定し、見えるなら席の隠し方の側を直す（この場合だけ、`ghost_swap/` に手を入れる）。
- `StopParallel` は公開の伝言である。出し直しの印とウィンドウモードを出る働きを作る spec が送る。本設計では試験だけが送る。
- シェル・バルーンの切り替えとサーフェスの読み直しは dispatcher を作り直さないので、流れは残る。流れは kanade の相・UI の「話している最中」・交代モードの「再生中」のどれも立てないので、トークの終わりを待つ働きは流れを待たない。

#### FlowSinks

| Field | Detail |
|-------|--------|
| Intent | 流れに複製する受け手を、登録の所で名指しする |
| Requirements | 1.2〜1.4, 3.2, 3.8, 6.8, 7.6 |

```rust
// crates/areka-ghost/src/sink.rs
pub trait BootCueSink: CueSink + Send {
    fn clone_box(&self) -> Box<dyn BootCueSink>;
    fn begin_talk(&mut self, _talk_id: TalkId, _origin: ScriptOrigin, _meta: &TalkMeta) {}
    fn bind_release_line(&mut self, _line: &ReleaseLine) {}
    /// この複製が受け持つパラレルの流れ。流れの複製の直後、最初の合図より前に 1 回だけ呼ぶ。
    /// 流れの複製には `begin_talk` を呼ばない。既定は何もしない。
    fn begin_flow(&mut self, _flow: ParallelId, _origin: ScriptOrigin, _meta: &TalkMeta) {}
}
// crates/areka-ghost/src/runtime.rs
pub struct GhostBootOptions {
    pub sinks: Vec<Box<dyn BootCueSink>>,
    /// パラレルの流れに複製する受け手（登録の順に配る）。
    pub parallel_sinks: Vec<Box<dyn BootCueSink>>,
    // …
}
```

`parallel_sinks` は `runtime_boot.rs` の公開の関数 `parallel_sinks(&CueSinkSources)` が、次の順で組む（突き合わせの試験も同じ関数を使う）。窓の無い倒れ先の起動（`boot_config::ghost_boot_options`）では空にする。

| # | 受け手 | 流れでの働き |
|---|---|---|
| 1 | `ScopeCueSink` | スコープ 2 以降の名指しで窓を出す（主のトークと同じ） |
| 2 | `ScopeGate`（`SerikoSink::for_parallel()`） | サーフェス・着せ替え・名指しの運び手 |
| 3 | `ScopeGate`（`EmoTextSink::for_parallel()`） | `\s` の合図で、字の行き先を引き直す（字・バルーン・トークの始まりと終わりには触らない） |
| 4 | `MoveCueSink` | 位置・大きさ・透明度・並べ直し |
| 5 | `ZOrderCueSink` | 重ね順 |
| 6 | `WindowStateCueSink` | 常に手前・`\v` |

- **5 つの寿命の受け手の扱い**: `BalloonLifecycleSink`・`NoUserBreakCueSink`・`OtherGhostCueSink` は並びに入れず、ファイルも変えない。流れはこの 3 つの線へ 1 件も送らない。`SerikoSink` と `EmoTextSink` は並びに入るが、流れ用の複製が下の SerikoFlow・TextFlow の形で働き、トークの始まりと終わりを知らせない。だから、バルーンの出し入れの状態・トークの終わりの通し番号 `talk_ends`・UI の「話している最中」・文字の層の先渡しと字の出方・`OnOtherGhostTalk` は、流れで動かない。
- `areka-ghost` が足す 4 つ（プロパティ・`\![raise]`）は主のトークの並びにだけ入る。
- `ScopeGate` は内側の受け手を包むので、`begin_flow` を内側へ手で渡す（`begin_talk` と同じ）。既定が「何もしない」で、渡し忘れてもコンパイルが通るため、包まれた `SerikoSink` に `begin_flow` が届くことを配送の試験で固定する。
- 並びの順は主のトークの並びの中の順と同じにする（seriko が先、文字の層が後）。絵の切り替えと字の行き先の引き直しが、主のトークの `\s` と同じ順で届く。
- 突き合わせの試験（`crates/areka/src/runtime_tests/consumer_ledger_parallel_tests.rs`）: 当てるタグの表の行のうち、台帳に担当の在る行は、`parallel_sinks` の受け手 1 つに届くこと。表に無い行は、`parallel_sinks` のどれにも届く前に compile が捨てること。受け手を作る spec が並びに足し忘れると、この試験が落ちる。

### 受け手（areka-seriko・areka-runtime）

#### SerikoFlow

```rust
// crates/areka-seriko/src/actor_sink.rs
impl SerikoSink {
    /// パラレルの流れ用の受け口（複製しても流れ用のまま）。
    pub fn for_parallel(&self) -> Self;
}
// crates/areka-seriko/src/actor.rs
pub enum SerikoMsg {
    // …
    /// パラレルの流れの合図。届いた順に当てる。字の列（`observe_flow_cue`）へ渡すのは `\s` の合図だけ。
    ParallelCue(TalkCue),
}
```

- 流れ用の複製は、合図を `ParallelCue` で送り、起点の置き直しの知らせ（`OriginSet`）を送らない。`OriginSet` は全部のスコープの字の時刻を動かすので、流れの区切りの解きが主のトークの口パクの時刻をずらさないようにする。
- `ParallelCue` は、`Cue` と同じ腕（サーフェス・着せ替え・名指し）で、同じ出力の道へ当てる。
- **流れの `\s` は、字の行き先（普通のバルーンか箱か）を、主のトークに書いた `\s` と同じ決まりで引き直す**（要件 3.2・3.10）。字の行き先を読むのは文字の層と seriko の字の列の 2 つである。seriko は、`ParallelCue` のうち `\s` の合図だけを `observe_flow_cue` へ渡し、字の列の行き先を引き直して、発火時刻にまだ現れていない字を新しい行き先へ移す。ちょうどの時刻に現れる字は、合図の時刻から 1 字ずつ現れる塊の字なら移し、一度に現れる字（選択肢・印）と、前の字に押されて遅れた塊の字と、`\C` の追記が残した字なら残す（追記の字が同じ時刻に続くときも、移すのは追記の側の字だけ）。文字の層も同じ決まりで分ける。文字の層は下の TextFlow で同じ引き直しを行う。2 つの読みは、主のトークの `\s` と同じ関数で行き先を決め、字の分かれ目も同じ決まりで決めるので、そろう。
- `\s` のほかの流れの合図（着せ替え・名指し・待ち）は字の列へ渡さない。字の時刻は、流れのどの合図でも動かさない（試験で固定する）。
- **容量の返し**: 流れ用の複製も、今のまま、落ちる時に `SerikoMsg::TalkEnded` を送る。受け箱は、積み残しが無い時にだけ確保分を返すので、主のトークの合図が流れている最中に届いても何も失わない。流れだけが走り続けるゴーストでも、確保分が返る。seriko の状態は `TalkEnded` で変わらない。

#### TextFlow

```rust
// crates/areka-emo-text/src/sink.rs
impl EmoTextSink {
    /// パラレルの流れ用の受け口（複製しても流れ用のまま）。
    pub fn for_parallel(&self) -> Self;
}
pub enum TextMsg {
    // …
    /// パラレルの流れの `\s` の合図。字の行き先を引き直し、まだ現れていない字を移す。
    ParallelSurface(TalkCue),
}
```

- 流れ用の複製が送るのは、`\s` の合図を写した `ParallelSurface` だけである。ほかの合図・先渡し（`Upcoming`）・選択肢の待ちの始まり・起点の置き直しは送らない。落ちる時にトークの終わり（`TalkEnded`）を送らない。
- 文字の層は `ParallelSurface` を、今の合図と同じ列へ足し、フレームの頭で発火時刻の来た物を届いた順に当てる。当て方は、主のトークの `\s` が通る字の行き先の引き直し（`TextLayerState::route_surface`）と、行き先が替わったときに、発火時刻にまだ現れていない字を新しい行き先へ移すこと（`move_rest`）で、字の出る時刻・合図の長さの数え・選択肢の待ちには触らない。
- **折り返しの組み直し**: 主のトークの先渡しは流れの `\s` を知らない。そこで、流れの `\s` で箱の並びが替わり、主のトークにまだ届いていない合図が残っているときだけ、残りの台本の折り返しを組み直す。続きの行き先が別の場所へ移った字の後ろには、`\C` の追記と同じ境目（`TextItem::Seam`）を置き、もう見えている字を動かさない。まだ現れていない字を移したときは、届いていない合図が無くても組み直し、移した先でもう見えている字の後ろにも境目を置く。どちらでもないとき（トークが終わった・中断した）は組み直さない。
- **見え方**: 主のトークに同じ時刻で `\s` を書いたときと同じになる。箱の無い絵から箱の在る絵へ流れが替えると、後から出る字は、もう届いているひと続きの途中の字も含めて、箱へ出る。もう普通のバルーンに出ていた字は、箱の在る絵が出ている間は隠れ、箱の無い絵へ戻ると出る。pasta の `\p[0]\![parallel,1]\s[3]\![parallel,0]わっ` では、「わっ」は絵 3 の箱へ出る。
- 絵の番号を覚える所（文字の層の字の行き先・seriko の字の列・窓がいま出している絵）が、流れの `\s` の後も 1 つの値にそろう。

#### MoveFlow

- `MoveCueSink` は `begin_flow` で `FlowId::Parallel(id)` を、`begin_talk` で `FlowId::Main(talk_id)` を覚える。
- `CueStamp` の番号を `flow: Option<FlowId>` へ替える。時間つきの窓の変化に付ける番号（利用者の中断が終わりへ飛ばす相手）は `flow.and_then(FlowId::main_talk)` で、流れの変化には番号が付かない。利用者の中断は、主のトークの番号の変化だけを飛ばす（要件 6.9）。
- `ReleaseToken`・`MoveFinished`・`ReleaseHandle` は `FlowId` を運ぶ。
- **位置の指令の預かり**: 「指令を運んだトークが終わったか」は、主のトークが運んだ指令では今のまま通し番号 `talk_ends` で読む。流れが運んだ指令（`\![move]` と並べ直し）は、流れの終わりの知らせで読む。
  - `MoveCueSink` の流れの複製は、指令を 1 つでも送っていれば、落ちる時に同じ線へ `PositionCue::ParallelEnded(ParallelId)` を送る。同じ線なので、その流れの指令の後に必ず届く。
  - 預かりは、終わった流れの集まりを持ち、`PositionCue::carrier()`（時刻の印を持つ指令・並べ直しの指令・`InFlow` の包みが、運んだ流れを答える）がパラレルの流れなら、集まりに在るかで判定する。集まりは、預かっている指令が指していない番号を毎巡捨てる（疎な集まり・増え続けない）。
  - 区切りを解く札を持つ指令は、今のまま合図の終わりの時刻で読む。
  - 流れの同期の `\![move]` が終わりの時刻に着いたのに、前の預かりに塞がれているときは、塞いでいる預かり（ほかの預かりを介して塞ぐ物を含む）のうち、区切りで待っている流れが運んだ物を、流れが終わったと読んで先に当てる。その流れは区切りが解けるまで終わらないので、終わりを待つと互いに待ち続ける。塞いでいない預かりは、流れの終わりまで待つ。塞いでいるのが主のトークの運んだ指令なら、主のトークの終わりを待つ。主のトーク自身の同期の `\![move]` を同じトークの預かりが塞ぐときも、その預かりを先に当てる。
- 窓を残して実行系だけを組み直すとき（SHIORI の読み直し）は、位置の指令の線と預かりが残る。降ろした直後に、止まった流れの預かりと、線に残る指令を、当てずに捨てる（`drop_stopped_flow_moves`・要件 6.4）。もう走っている時間つきの移動は、窓を最後まで動かし、同期の移動の終わりの知らせと区切りの解きだけをやめる（非同期の移動の知らせは、主のトークと同じに送る）。主のトークの指令は順のまま残す。流れの印を持たない種類の指令は、流れの複製だけが `PositionCue::InFlow` で包んで送り、預かりの判定が受け取った時に取り出して、運んだ流れを預かり（`HeldCue.flow`）に残す。終わり済みの流れが残した預かりは、作り直しの後は流れの番号と結び付けない（番号は 1 から振り直されるため・`HeldCue.flow_done`）。
- 流れは `BalloonLifecycleSink` を複製しないので、流れの終わりで `talk_ends` は進まない。主のトークが運んだ指令の判定は、流れが在っても変わらない。

#### Ledger

台帳 `CANONICAL_ROWS` に（`parallel`・選別子なし・`ScriptCompile`）の行を足す。見本（`consumer_ledger_test_support.rs`）にも足す。

### 検査と文書（areka・doc）

#### CheckScript

`diagnose` は、台本が `is_parallel_script` かを見て `read_all` を呼び、命令ごとの答えで分ける。

- `Main`・`Apply`: 今の診断をそのまま行う（流れの `\s` も今のシェルに在るかを診る）。
- `Discard(fault)`: 検出点を 1 件足す。今の診断は行わない。
- `Head`・`Open`・`Close`: 何も足さない（知らない命令としない）。`Open` でスコープを控え、`Close` で戻す。
- `diagnose` は今のまま `\e` で止まらない。再生と違い、`\e` の後ろも読み分けの答えで診る。

#### Docs

- `doc/parallel-script.md`: 印の綴り・2 つの書き方の例・当てるタグと読み捨てるタグ・同じ物を複数の流れが書いたときの結果・止まる時・SSP で同じ台本を流したときの見え方・起動と終了の挨拶の返事に使ったときの進み方・印は綴りどおりに書くこと（`\![Parallel]` や空白の入った綴りは印にならず、普通の台本として今のトークを置き換える）・流れの `\s` が字の行き先を主のトークの `\s` と同じに引き直すこと。
- `doc/COMPAT_ARCHITECTURE.md` §8: 要件 8.3 の項目を 1 行ずつ。
- `doc/ssp-mcp/areka-tools.md` ⑶: 診断の行を 5 つ。

## Data Models

足す型と変える型は「Components and Interfaces」の各節と「Modified Files」に書いた。永続のデータは無い。

**不変条件**

- パラレルの 1 本の番号は、主のトークの番号と同じ数え手から取るので、重ならない。
- kanade の相が指すトークの番号は、パラレルの 1 本の番号にならない。
- 流れの受け手の複製は、`begin_talk` を受けない。主のトークの受け手の複製は、`begin_flow` を受けない。

## Error Handling

### Error Strategy

失敗を黙って捨てない。作者の書き誤りは `warn!` と検出点で知らせ、再生を続ける。作りの誤りは `error!` を残して、その流れだけを終える。メッセージボックスは出さず、SHIORI へイベントを送らない。

### Error Categories and Responses

| 場合 | 記録 | 動き |
|---|---|---|
| 流れで効かないタグ | `warn!`（`parallel_tag_discarded`）・strict と `check_script` の検出点 | そのタグだけを捨て、流れを続ける |
| 印の書き誤り | `warn!`（`parallel_mark_discarded`）・検出点 | その印だけを捨て、台本を続ける |
| 当てるタグの無い区間 | `debug!`（`parallel_section_empty`） | 流れを始めない |
| 相手の居ない区切りの解き | `debug!`（`release_wait_stale`） | 捨てる |
| 札の無い `ParallelDone` | `trace!` | 何もしない（ふつうの道） |
| 流れの再生機を作れない（起点が無い） | `error!`（`parallel_flow_not_built`） | その流れを終え、パラレルの 1 本なら `ParallelDone{Stopped}` |
| `start_parallel` に届いた台本が印で始まらない | `error!`（`parallel_head_missing`） | 再生せず `ParallelDone{Stopped}`（kanade の判定と食い違う作りの誤り） |
| `start_main` の時に前の主のトークが残っている | `error!` | 閉じてから始める |
| `Playback` の呼び出しの中の panic | `error!`（`playback_panicked`） | `Playback` を作り直す。主のトークが在れば `TalkDone{Interrupted}` を kanade へ送り、枠を空け、`Done` と同じ後始末（残していた待ちの終わり・開始の門への終わりの知らせ）をする。流れは全部落ち、走っていたパラレルの 1 本ごとに `ParallelDone{Stopped}` を kanade へ送る |
| 降ろす時に残った `Tag` の札 | 今の完了の記録 | `Interrupted` で `OnHostComplete` を送る |

- panic の閉じ込めは、今のトークのスレッドの join が受け持っている働きを保つための物である。包むのは dispatcher が `Playback` を呼ぶ所だけで、`catch_unwind` の後は古い `Playback` を使わない。

### Monitoring

- 流れの始まりと終わりを `debug!`（`parallel_started`・`parallel_ended`。欄は流れの識別・理由・残りの本数）で残す。
- 台本の読みと compile が 50 ミリ秒（既定の刻み 1 回）以上かかったら `info!`（`talk_compile_slow`・欄は所要と合図の数）を残す。

## Testing Strategy

どの試験も実時間を待たない。時刻は `dola::time::testing` で与え、与えた時刻が観測を追い越さない（刻みを 1 回入れたら、その刻みまでの合図を確かめてから次を入れる）。固定するのは判断の分かれ目で、配線は試験しない。記録は `log-capture-kit` で捕まえる。

### Unit Tests

- **読み分け**（`parallel_tests.rs`・1.5, 2.3〜2.6, 3.1, 4.1, 4.5）: `Instruction` の列挙子を全部、主のトーク・区間の中・パラレルの 1 本の 3 通りで引く。当てるタグの表の全部の行と、境の行（`play,sound` だけ・`play,fastmode,2`・`set,balloonoffset`）。印の書き誤り 4 種と、添字 0 の印が主のトークの走査で読み捨てられること。
- **組み立て**（`compile_parallel_tests.rs`・1.7, 2.1〜2.3, 2.8〜2.10, 3.4, 3.5, 3.7, 3.9, 4.2, 4.3, 5.6）: 区間の待ちが主の時刻を進めないこと。区間の前後のスコープ。閉じる印の無い区間。空の区間で合図も表もできないこと。区間の中の `\e` で後ろが切れること。`\p[2]\![parallel,1]\s[20]` の名指しに印が付くこと。区間の中の同期の `\![move]` の区切りが区間の表に入ること。読み捨ての警告の件数（字は 1 続きで 1 件）。strict の控えが表ごとに番号を持つこと。区間の中の `\-`・`\*`・待ち時間の指定が、主のトークの終わりの理由と待ち時間を変えないこと。印の無い台本の合図の列が今と同じであること（8.1）。
- **`next_due`**（dola・5.7）: 起点の置き直しの後・区切りの間・区切りを解いた後・先に届いた解きを覚えている時・項目が無い時。越えた区切りが `Passed` を返し、同じ呼び出しで次の合図を配らないこと。`tick` の結果が今と同じであること。
- **追記の頭**（`append_tests.rs`・2.9, 4.1）: 区間の中の `\-`・`\q`・`\*` を除いて読むこと。区間の外の物は今までどおり読むこと。
- **入口の表**（kanade の `parallel_tests.rs`・1.3, 1.4, 7.1〜7.8, 7.10, 7.11）: 表の 1 行ずつ、返る一括と、相・帳簿・`prev_talk` が変わらないこと。`Status` の写しが変わらないこと。翻訳の預けに掛からないこと。出どころが外部扱いへ下がること（3.8）。`Tag` の札が `Ended` で `completed`、`Stopped` と降ろす時に `interrupted` になること。流れの同期の移動の知らせが、今のトークが別でも送られること（3.6）。

### Integration Tests

- **順と時刻**（`playback_tests.rs`・5.1〜5.5, 5.7）: 主のトークと流れ 2 本の合図の順を、記録する受け手で読む。同じ時刻の主と流れ。同じ刻みに届いた 2 本。開く印の前・区間の頭・閉じる印の後。先に始まった区間と後から届いた 1 本の同じ時刻の合図。同じ台本を刻み 10・50・200 ミリ秒で流して、合図の順と発火時刻が同じであること。主のトークの終わりの知らせと、その前後の時刻の流れの合図の順が、刻みの間隔で変わらないこと。印の無い台本が `TalkDone` を 1 回送ること。
- **終わりと止め**（`playback_tests.rs`・2.7, 6.1〜6.5, 6.7）: 主が先に終わる・置き換わる・閉じられる場合に流れが残ること。主が選択肢で待つ間に流れが進むこと。主が印に着く前に閉じられたら区間が始まらないこと。`stop_parallel` の後に合図が出ず、パラレルの 1 本ごとに `ParallelDone{Stopped}` が 1 回出ること。流れが先に終わる場合。待ちを残して主を閉じる口が、残っている選択肢を返し、流れを止めないこと。
- **区切りを解く道**（`playback_release_tests.rs`・3.6）: 流れの区切りを解くと、その流れだけが最後の刻みの時刻で続くこと。主のトークの区切りと、ほかの流れの区切りが解けないこと。区切りより先に届いた解き。相手の居ない解きの記録。
- **配送**（`dispatcher_parallel_tests.rs`・1.1, 1.2, 6.4, 7.8, 7.9）: `StartParallel` が主を閉じず、開始の門に問わず、`parallel_sinks` の複製にだけ `begin_flow` を呼ぶこと。主の受け手の複製が流れの合図を受けないこと。`Close` で流れが全部止まること。門が開始を持っている間も流れが始まり、残していた待ちと覚えた指示が変わらないこと。包まれた受け手に `begin_flow` が届くこと。シェル・バルーンの切り替えとサーフェスの読み直しの道で流れが止まらないこと（6.6）。`Playback` の panic の後に、走っていたパラレルの 1 本ごとに `ParallelDone{Stopped}` が出て、次の主のトークと次の流れが始まること。
- **受け手**（seriko・runtime の兄弟の試験・3.2, 6.9）: `ParallelCue` がサーフェスを替え、`\s` の合図で字の列の行き先が主のトークの `\s` と同じに引き直されること。流れの合図が字の時刻を動かさないこと。流れ用の複製が起点の置き直しを送らないこと。文字の層の流れ用の口が `\s` だけを送り、トークの終わりを送らないこと（3.10）。利用者の中断が流れの時間つきの移動を飛ばさないこと。流れが運んだ `\![move]` の預かりが、流れの終わりの知らせで解けること。
- **突き合わせ**（`consumer_ledger_parallel_tests.rs`・3.1, 3.2）: 当てるタグの表と `parallel_sinks`。

### E2E Tests

`crates/areka/src/runtime_tests/parallel_script_tests.rs` で、台本から表示の状態までを与えた時刻で流す。

- 話している最中のパラレルの 1 本で、バルーンの字が残り、主の字が続き、スコープ 0 のサーフェスが替わって戻ること（1.2, 8.5）。
- 話していない時のパラレルの 1 本で、バルーンが出ず、UI の「話している最中」と `talk_ends` が動かないこと（1.3, 6.8）。
- `\p[2]\![parallel,1]\s[20]…` で、スコープ 2 の窓が既定のサーフェスを出さずに `\s[20]` で出ること（3.9）。
- 箱の在る絵へ流れが `\s` で替えた後の主のトークの字が、その絵の箱に出ること。箱の無い絵へ戻すと、普通のバルーンに出ること（3.10）。
- 交代モードで画面に出ていない席に届いたパラレルの 1 本が当たり、窓が隠れたままであること（7.9）。
- ゴーストを降ろすと流れが止まること（6.4）。
- 印の無い台本の表示の列が今と同じであること（8.1）。

`check_script` は `check_script_parallel_tests.rs` で、読み捨てと印の書き誤りの検出点、正しい印に診断が付かないこと、区間の前後のスコープを固定する（4.4, 4.5, 2.2）。

## Performance & Scalability

- **台本の読みと compile**: dispatcher のスレッドで行う。その間、刻みと流れの合図は待つ。合図の発火時刻は起点から計算するので、遅れるのは受け手へ届く実時間だけで、順は変わらない。今も、主のトークの頭の合図は読みと compile の後に出ている。
- **測った所要**（`research.md` の 13 章）: 字とタグの混ざった台本の読みと compile は、release のビルドで 1 万字 1.2 ミリ秒・5 万字 6.2 ミリ秒・20 万字 25 ミリ秒・100 万字 126 ミリ秒である（字の数にほぼ比例）。既定の刻み（50 ミリ秒）を超えるのは約 40 万字からになる。strict の道の所要は測っていない。
- **約 40 万字を超える台本が実際に現れた時の作り替えの形**（今は作らない）: 読みと compile だけを使い回しのスレッドで行い、組んだ表を dispatcher の受け箱へ返す。dispatcher は届いた順に始める（後から届いた台本は、先に届いた台本の表が返るまで始めない）。合図を送るのは dispatcher だけのままなので、順の決まりは変わらない。上限で台本を断ることはしない。
- **流れの数**: 1 件配るたびに流れの列を線形に探す。ホバーの演出の本数（数本）では足りる。

## 前提と申し送り

- **`balloon-append-tags`**: 本設計は、同 spec の完了の時のコードに合わせてある。
  - 頭の全消しを置く条件は `compile.rs` の 1 か所で、「合図が 1 つでも在り、追記の台本でない」。本設計はこの条件を変えず、区間の表とパラレルの 1 本の表は別の表として全消しを置かない。
  - `Instruction::Append`・`Instruction::NoChoiceTimeout` は、流れでは読み捨てる。
  - kanade の `start_talk` は、待っている選択肢の帳簿を控え `choice_left` へ移し、出口の `choice_carry::settle` が次の `StartTalk` へ渡すか捨てる。パラレルの開始は `start_talk` を呼ばないので、帳簿も控えも動かない。
  - 終了か切り替えの控えが在る時の待ちの解除（`release_for_pending`）は、帳簿だけを見る。流れの有無で変わらない。
- **`talk-fast-forward`**: 主のトークを先へ進める働きは `TalkDriver` にだけ当て、流れの再生機へ配らない。出し直しの印は `DispatcherMsg::StopParallel` を使う。既読スキップモードの間の区間の配り方は、`CompiledTalk::sections` を読んで同 spec が決める。
- **`tick-gate-adoption`**: 同 spec が省くのは wintf の画面の更新ごとの巡りで、ゴーストの ticker ではない。流れの受け手は、主のトークと同じ受け手の複製で、送る時に今と同じ起こし（`TickWaker`）を立てる。本設計が足す起こしの条件は無い。ゴーストの ticker は今も止まらないので、流れは刻みを受け続ける。
- **受け手を作る spec**（`seriko-script-triggers`・`sound-canon-tags` ほか）: 腕を足した命令を `parallel.rs` の表で `Apply` にし、受け手を `parallel_sinks` に足す。受け手は流れを区別しなくてよい。
- **pasta との着地の順**: 今の pasta には、区間の印を閉じない不具合が在る（pasta の spec `parallel-mark-close`）。閉じない区間は台本の終わりまで続くので、後ろの台詞と `\-` が読み捨てられ、メニューの「終わる」でゴーストが終了しない場合が出る。areka のパラレルが入る版を出す前に、`parallel-mark-close` を入れた pasta を出し、同梱のゴーストの `pasta.dll` も更新する。版の割り当ては、それぞれの棚卸で決める。
- **pasta の取り決めの章**: 下の「討議で決めたこと」のうち、字の行き先・段の在る挨拶・`interrupted`・区間だけの台本の決めを、pasta の側が版 1 の補足として書く。

## 討議で決めたこと

| 決めた点 | 決め |
| --- | --- |
| 再生のスレッド | dispatcher のスレッドが再生も受け持ち、トークごとのスレッドを本番から外す。再生の中の panic は dispatcher が包んで記録し、`Playback` を作り直す |
| 長い台本の読みと compile | dispatcher のスレッドで行う。50 ミリ秒以上なら記録する。約 40 万字を超える台本が現れた時の作り替えの形は「Performance & Scalability」に書いた（今は作らない） |
| 流れの `\s` と字の行き先 | 主のトークに書いた `\s` と同じ決まりで引き直す（SerikoFlow・TextFlow・要件 3.10） |
| タスクの生成の時期 | `balloon-append-tags` の着地と main の取り込みの後 |
| `Tag` つきのパラレルの 1 本が終わる前に止められた時 | `interrupted` で `OnHostComplete` を送る。終了か切り替えが始まった時に残っていた札も、その時に `interrupted` で決め、送り直さない |
| 位置の指令の預かり | 主のトークが運んだ指令は今の通し番号のまま読む。流れが運んだ指令だけを、流れの終わりの知らせで読む |
| `check_script` の種類の綴り | 新しい綴りを足さず、`ignored`・`unpaired_tag`・`unreadable_argument` に乗せ、検出点を 5 つ足す |
| pasta との着地の順 | areka のパラレルが入る版より前に、`parallel-mark-close` を入れた pasta を出す |
| `OnTranslate` の結果の先頭に印が付いた台本 | 主のトークのまま再生し、印を書き誤りとして読み捨てて記録する |
| 段の在る挨拶の返事 | `OnFirstBoot` などの返事・`OnCloseAll` の返事・`OnGhostChanging` の返事がパラレルの 1 本なら、続きの段（`OnBoot`・`OnClose`）を送らず、挨拶の台本が無いときの道へ進む。終了と切り替えでは、流れは降ろす時に止まる |
| `nobreak` つきで受け付けの外に届いたパラレルの 1 本 | 待ちの列へ入れずに断る（起動の挨拶の間・終了と切り替えの保留の間） |
| 台本を始めない相で届いた返事 | 今の扱いのまま。パラレルの 1 本も始めない |
| 腕の無いタグ（`\x`・`\_q`・`\t` など） | 流れの中でも、今の `raw_ignored` の記録と `unknown_tag` の検出点のまま。腕を足す spec が、読み捨ての表へ移す |
| 交代モードで画面に出ていない席 | 流れは当たり、窓は隠れたまま。見えるなら席の隠し方の側を直す |
| 区間の中の `\-` と、区間だけの台本 | `\-` は読み捨てて走査を続ける。区間だけで出来た台本は主のトークとして扱い、頭の全消しを置く |

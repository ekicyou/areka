# Design Document: keyframe-script-control

## Overview

**Purpose**: 台本の `\![keyframe,start,…]`・`\![keyframe,stop,…]`・`\![transition,…]` を、文法（[doc/keyframe-grammar.md](../../../doc/keyframe-grammar.md)）の 5 章と 6 章のとおりに働かせる。`--wait` を書けば、変化が終わるまで台本を待たせる。

**Users**: 話に合わせてキャラクターを動かしたいゴーストの作者と、その台詞を見る利用者。`balloon-window-keyframe` と `talk-fast-forward` の開発者も、この設計の受け手・台帳・飛ばす口を使う。

**Impact**: 今は、3 つの命令に受け手が無い。この設計は、受け口を 1 つ（`ScriptMotionSink`）、UI の側の控え（`ScriptMotionDesk`）を 1 つ、`element-keyframe-motion` の台帳に台本の層（`ScriptMotions`）を足す。表示の線には「同じ時刻の組」の印を 2 種類足す。3 つの命令を 1 度も書かないゴーストでは、印も合図も流れず、相は頭で抜ける。

`element-keyframe-motion`・`anim-script-control`・`talk-fast-forward` のコードは、この設計を書いた時点で `main` に無い。3 本の設計の文書に合わせて書き、頼る型と関数を「前提が変わったら直す所」に並べた。

### Goals

- 要件 1〜16 を、線を 1 本足し、表示の線に印を足す形で満たす。
- `\s`・着せ替えと 3 つの命令が同じ時刻に並んだとき、新しい絵と動きの始まりを同じフレームに出す。画面の側が途中で取り出しても割れない。
- `--wait` の待ちを、どの道でも 1 回だけ解く。固まりうる道の 1 つずつに、守りとテストを置く。
- 3 つの命令を使わないゴーストの画素・時刻・起床・確保を変えない。

### Non-Goals

- 相手 `balloon`、絵の差し替え（`image`）、道筋、シェル全体の `rotate`・`skew`・`clipping`。
- 先へ進める操作と `\![play,again]` の受け取り。この設計は、飛ばす口と全部を消す口だけを作る。
- 動きの始まりと終わりを知らせるイベント。台本にキーフレームの定義を書くこと。
- シェルの側の動きの決まりの変更。

## Boundary Commitments

### This Spec Owns

- 3 つの命令の読み取り（`ScriptMotionOrder`）と、待つ命令かどうかの判定（`holds_for_release` に足す条件）。
- 受け口 `ScriptMotionSink` と、UI へ運ぶ線の型 `ScriptMotionCue`。
- 同じ時刻の組の印（`BatchOpen`・`BatchClose`）と、組がそろうまで表示の指令を溜める `BatchHold`。
- 配り終えた知らせ `CueSink::caught_up`（dola）と、再生がそれを配る所。
- 台本の層 `ScriptMotions`: 台本の動き・行き先の値・止めた扱い・戻し・台本の変形の中心。相手の名前と定義の名前の引き方。
- UI の側の控え `ScriptMotionDesk`: 届いた命令の順、作成待ちのスコープの預かり、変化ごとの流れの印、待ちの表。
- 台本の層の分の余白の見積もりと、広げる時。
- 飛ばす口（流れを指す）と、全部を消す口。
- キーフレームの終わりの時刻を答える dola の口 `keyframe_end`。
- 受け手の表の 3 行、流れで当てる表の 2 行、引数の診断、影響の段、要件 16 の 5 つの文書。

### Out of Boundary

- 動きの計算・重ね方・単位の換算・シェルの側の動きの始まりと捨てる時（`element-keyframe-motion`）。この設計は、同 spec の関数に入力を足す。
- 値を当てて描くこと、窓を広げることと上限（完了 `element-transform-draw`・`surface-overflow-draw`）。
- 区切り `WaitForRelease` と解きの線（今のコード）。dispatcher は変えない。
- 先へ進める判断 `judge_advance`・`AgainHold`・`PositionCue::Conclude`（`talk-fast-forward`）。
- `\![anim,…]` の待ち（`anim-script-control`）。`SerikoGate` を使わない。
- seriko の面の決め方。seriko は印を順のまま通すだけで、3 つの命令を読まない。

### Allowed Dependencies

依存の向きは今のままで、新しいクレートと新しい外の依存は足さない。

```
dola ─→ areka-talk ─→ areka-sakura ─→ areka-seriko ─→ areka-runtime ─→ areka-session ─→ areka
areka-parsers ─→ areka-emo-atlas ─→ areka-emo-compose ─→ areka-emo-present ─→ areka-runtime
```

- `areka-emo-compose` は流れ・札・線を知らない。台本の層は、変化の番号（`ChangeId`）だけを持つ。
- `areka-seriko` と `areka-emo-present` は、組の番号（`u64`）だけを運ぶ。命令の型を知らない。
- `areka-sakura` は `areka-emo-compose` を引かない。待つ命令かどうかは、字面だけを見る自分の関数で決める。
- `motion/` の中の向きは `script_motion_base → issue → playback → layer → place → span → margin → script_motion_goal → script_motion_pick → script_motion → ledger`。左の物だけを使える。`script_motion_base.rs` は、ほかの部品が分け合う小さい型（`SubjectKey`・`GoalAxis`・`GoalSample`・`ChangeId`・`EndedChange`・`ScriptSpans`）だけを持つ。下の節では、使う所で形を示す。
- 前提: `element-keyframe-motion` のコードが `main` に在ること。実装はその後に始める。

### 隣の spec との分担

着地しているかは、着手のときに調べる。

| 相手 | 分け合う物 | 決まり |
|---|---|---|
| `anim-script-control` | 札 `ReleaseGuard`（`areka-talk/src/release_guard.rs`）・判定 `holds_for_release(name, raw_args)`（`areka-sakura/src/timed.rs`）・受け口 `UnheldReleaseSink`（`areka-ghost`） | 先に着地した側が、同 spec の設計の名前・形・置き場で作る。後の側は、判定に自分の条件を足すだけにする。この設計は 2 つ目の仕組みを作らない |
| `check-script-arg-checks` | `ArgFaults`・検出点 4 つ・`StrictJudges::command_args`・`strict_args.rs` | 先に着地した側が、同 spec の設計の形で作る。この設計は `command_faults` に腕を 1 つ足す |
| `talk-fast-forward` | 飛ばす合図を線に並べること・出し直しの印の受け取り | この設計は、UI の側の口（`conclude`・`ScriptMotionCue::Reset`）を作る。後に着地した側が、`ScriptMotionSink` に `advanced` と `\![play,again]` の腕を足し、線の項目 `ScriptMotionCue::Conclude { target: ConcludeTarget, at }` を足す |
| `talk-fast-forward` | 途中の絵を見せない仕組み `AgainHold` | 表示の線の取り出しを `while_open` に入れる所は同 spec が持つ。`BatchHold` は取り出した後の列を分けるだけなので、置き場は重ならない。上限の定数は、同じ 500 ミリ秒にそろえる |
| `talk-fast-forward` | 待ちの区切りを越える決まり | キーフレームの待ちは「解かれるまで待つ」種類である（`--event=` つきの同期の `\![move]` と同じ）。速く進める側は、区切りを `now` で越えず、その流れの変化を `conclude` で飛ばす。控えが札を解き、台本が進む（要件 10.3）。区切りを `now` で越えると、後から届く札の解きが次の区切りを素通りさせる。同 spec の「次の区切りへ進める手順」と「出し直しの印の先頭」の表に、3 つの命令の行を足す |
| `anim-script-control` | 待つ命令の後ろの面の扱い `surface_follows` | 同 spec の表に、`--wait` の付いた 3 つの命令の行を足す。後に着地した側が足す |
| `sound-canon-tags` | 札に区切りの番号を渡す直し | `anim-script-control` の設計が予定する。着地していれば、`ScriptMotionSink` が作る札にも同じ番号を渡す |
| `balloon-window-keyframe` | 相手 `balloon` | `ScriptMotionOrder` の相手に `Balloon` が在る。同 spec は、`ScriptMotionDesk::apply` の `Balloon` の腕と、`command_faults` の「まだ使えない」を差し替える |
| `element-keyframe-image` | `motion/` の `issue.rs`・`place.rs`・`ledger.rs` | 同じファイルを触るので、実装は順に行う |
| `text-reveal-keyframe` | dola の `facade_keyframe.rs` | 足す関数が違う。同じウェーブで実装しない |

### Revalidation Triggers

- `ShellMotions`・`Playback`・`Layers`・`shell_margin`・`KeyframeMotionPhase` の形が、`element-keyframe-motion` の実装でこの設計と変わったとき（下の「前提が変わったら直す所」）。
- 表示の線（seriko → `PresentBridge` → 取り出し）の順の約束が変わるとき。`BatchHold` は「線は送った順に届く」に頼る。
- 受け口の列の並びが変わるとき。`ScriptMotionSink` は seriko の受け口より前に在る必要がある。
- `CueSink` を包む受け口を足すとき。`caught_up` を中へ渡しているかを確かめる。`anim-script-control` の `SerikoGate` は、`caught_up` を中へ渡し、合図を遅らせないこと。
- 区切りを、札を使わずに越える機能を足すとき（`talk-fast-forward`）。
- `ScriptMotionOrder`・`ScriptMotionCue`・`SubjectKey` が変わるとき → `balloon-window-keyframe`。
- `conclude` の引数か、変化の流れの印の持ち方が変わるとき → `talk-fast-forward`。

## Architecture

### Existing Architecture Analysis

コードを読んで確かめた事実のうち、形を決める物を挙げる。パスは `crates/` からの相対で書く。

- **線が 2 本在る**。`\s` と着せ替えは、台本のスレッド → seriko のスレッド → `PresentBridge` → 表示の線（`RetainedReceiver<PresentCommand>`）と通る。`\!` の受け口（`MoveCueSink`）は、自分の線で UI へ直に送る（`areka-runtime/src/move_cue.rs:773`）。`frame.rs:313` は「別のフレームに割れて届いた場合の隙間はここでは扱わない」と書いている。
- **seriko は面をその場で出す**。`\s`（`areka-seriko/src/actor.rs:705` の `show_shell`）も着せ替え（`actor_bind.rs:142`）も、合図を受けた処理の中で `emit_display` を呼ぶ。遅らせる道は無い。seriko の受け箱に入れた順が、表示の線の順になる。
- **受け口は合図を 1 つずつ、登録の順に受ける**。1 つの合図が全部の受け口に配られてから、次の合図が配られる（`dola/src/cue/runtime.rs:250`）。
- **先渡しが在る**。`CueSink::preview` は、登録のときに、これから届く合図の全部を配る順で渡す（`dola/src/cue/sink.rs:46`）。区切りは含まない。
- **「配り終えた」を知らせる口は無い**。再生は `Playback::advance`（`areka-sakura/src/playback.rs:312`）で、主のトークと流れを 1 件ずつ進める。受け口は、区切りで止まったことも、今の時刻の分が尽きたことも知らない。
- **UI は 1 フレームに 1,024 件まで取り出す**（`areka-runtime/src/frame/drain_resnap.rs:159`）。GPU の装着の前は取り出さない（同 `:68`）。
- **待ちの区切りは在る**。組み立ては、命令の直後に `WaitForRelease` を置ける（`areka-sakura/src/compile.rs:454`）。解く時刻が区切りより後なら、起点がその時刻へ動く（`dola/src/cue/runtime.rs:382`）。区切りは番号を持たないので、2 回解くと次の区切りが素通りする。
- **中断は UI が知る**。可視性の相が `note_user_break(talk)` を呼ぶ（`areka-runtime/src/balloon_visibility_phase.rs:123`）。この相は、キーフレームの相より前に回る。
- **実行系だけを降ろす時の片付けの口が在る**（`areka-session/src/ghost_session_runtime.rs:224` の `drop_stopped_flow_moves`）。
- **定義の表は書いたシェルごとに在る**（`areka-emo-compose/src/keyframe/fold.rs:93` の `table_of`）。相手の行を書いたシェルは、結果の型に残っていない（同 `:26-44`）。
- **dola の飛ばす口は、キーフレームと戻しにも効く**。`conclude_tagged` は、印の合う終わりのある再生を終わりの値にする（`dola/src/runtime/facade_direct.rs:86`）。`start_keyframe` も同じ印を付ける（`facade_keyframe.rs:53`）。
- **終わりの時刻は、無作為の間が残る間は分からない**（`dola/src/runtime/instance_manager/mod.rs:75` の `planned_end`）。外から読む口は `StartResult::end_time` だけである。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Player[CuePlayer on talk thread]
    Sink[ScriptMotionSink]
    Seriko[seriko actor]
    Bridge[PresentBridge]
    Line[present line]
    MotionLine[script motion line]
    Drain[drain phase with BatchHold]
    Desk[ScriptMotionDesk]
    Phase[keyframe motion phase]
    Ledger[ShellMotions with ScriptMotions]
    Looks[set target looks]
    Guard[ReleaseGuard]
    Dispatcher[dispatcher inbox]

    Player -->|cue and caught up| Sink
    Player -->|cue| Seriko
    Sink -->|batch marks| Seriko
    Seriko --> Bridge --> Line --> Drain
    Sink -->|order with guard| MotionLine --> Desk
    Drain -->|closed batches| Desk
    Phase --> Desk
    Desk -->|apply order| Ledger
    Phase --> Ledger --> Looks
    Desk --> Guard --> Dispatcher
```

採る形は、`research.md` の案 C（計算は 1 つ、命令と待ちは別）と、3.1 の案イ（組の印）を直した物である。

- 命令そのものは、型を持つ線で UI へ送る。順と同じフレームを守るのは、表示の線に並べる 2 つの印である。
- 重ね方と再生は `areka-emo-compose/src/motion/` の 1 か所に残る。待ち・流れ・線は `areka-runtime` に置く。

### 主な決め

| # | 決めどころ | 決め | 理由 | 退けた形 |
|---|---|---|---|---|
| 1 | 同じ時刻の組を、誰が作るか | 受け口 `ScriptMotionSink` が作る。開きは先渡しから求め、閉じは「次の合図の時刻が違う」「配り終えた知らせ」「受け口が落ちる」のどれかで送る | 組み立てに印の合図を足すと、合図の数・中断位置の計算・先渡しを読む全部の受け口が変わる。受け口が作れば、3 つの命令の無い台本では何も送らない | 組み立てが印を置く案。命令を並びの末尾へ動かす案（厳しい検査と中断の位置が書いた順とずれる） |
| 2 | 組の終わりを、どう知るか | dola の `CueSink` に `caught_up` を足す。再生は、今の時刻の分を配り終えるたびに配る | 同じ時刻の合図の間に区切り（`\x`・選択待ち・待つ命令）が在ると、後ろの合図は来ない。区切りの種類は増えていくので、受け口が種類を数える形は漏れる。止まった事実を再生が知らせれば、種類を知らなくてよい | 受け口が `holds_for_release` で区切りを推す案（`\s[5]\x\![keyframe,…]` で、`\s[5]` が上限まで出ない） |
| 3 | 印を通す線 | seriko の受け箱。受け口が、合図と同じスレッドから同じ列へ入れる | `\s` と着せ替えは seriko を通る。同じ列に並べれば、表示の線でも面の指令と順が保たれる | 表示の線へ直に入れる案（seriko がまだ捌いていない `\s` を追い越す） |
| 4 | 命令を通す線 | 型を持つ別の線（`ScriptMotionCue`）。組の番号を付け、UI が閉じを読んだフレームで当てる | 層の間は型つきのメッセージで話す。`areka-seriko` と `areka-emo-present` に命令の型と札を持ち込まない。同じ時刻の命令は、面を全部当てた後の絵から相手を探す決まりなので、組の中の順は要らない | 命令を seriko と表示の線に通す案（2 つのクレートが `areka-talk` と命令の型に依存する） |
| 5 | 組がそろう前に、UI が取り出したとき | 開きから後ろの指令を当てずに溜める。追い越しは許さない。上限は 500 ミリ秒 | 面だけを先に当てると、動きの無い姿が 1 フレーム見える。溜めれば、絵と動きがそろう最初のフレームで両方が出る。追い越しを許さなければ、線の順の約束がそのまま残る | 命令の側だけを待たせる案。スコープごとに溜める案（差し替えの合図との順が崩れる） |
| 6 | 台帳の広げ方 | `ShellMotions` のスコープの台帳に `ScriptMotions` を持たせる。流れ・札・線は持たせない | シェルの切り替えで台帳ごと作り直されるので、台本の層も同じ時に消える。重ねる順（元の値 → 行き先 → シェルの側 → 台本）を 1 つの関数が決める | 台本用の台帳を別に作る案（同じ名前を隠す決まりと、分け合う動きの時計が 2 つにまたがる） |
| 7 | 台本の層の見分け | 相手の名前（`SubjectKey`）と定義の名前。絵の道筋では持たない | 要件 8.1 は「同じ名前の相手に引き継ぐ」。名前で持てば、表情が替わっても、見えない間も、同じ物として続く | 道筋で持って、替わるたびに移す案 |
| 8 | 行き先の値の持ち方 | 軸ごとに「元の値の割合」と成分（px・em・割合）の組。相手ごとの `DolaRuntime` 1 つで、直接の変化として動かす | `default` へ向かう変化も、単位の混ざる変化も、`clipping` の 4 辺も、同じ直線の混ぜ合わせで書ける。横だけの命令が縦を変えない | 数 1 つで持つ案（切り抜きの元の値は絵ごとに違うので、`default` との間を混ぜられない） |
| 9 | 戻しの持ち方 | 止めた時の値を控え、当て具合を dola の直接の変化で 0 へ下げる | 台本の動き・シェルの側の動き・分け合う動きの 3 つを、同じ形で戻せる。分け合う動きは、ほかの絵の再生を止めずに、その相手だけを戻せる | dola の `fade_keyframe` を使う案（再生を分け合う相手では使えず、戻しの形が 2 つになる） |
| 10 | 終わりを知る方法 | dola に `keyframe_end` を足し、終わりの時刻か、今の周回の終わりを答えさせる。UI はその時刻に起床を預ける | 終わる時は、決まっているか、周回の終わりに決まる。毎フレーム比べない。隠れている間も、待っている変化だけを刻めば解ける | 毎フレーム値を読んで終わりを探す案 |
| 11 | 待ちを解く処理の置き場 | キーフレームの相の頭。GPU の装着・見えているか・動きの有無より前に回す | 絵を当てる条件に巻き込まれると、待ちが解けない道ができる | 絵を当てた後に解く案 |
| 12 | 飛ばす口と消す口 | `ScriptMotionDesk::conclude(hit, at)` と `ScriptMotionCue::Reset`。中断は、可視性の相の答えから同じフレームで `conclude` を呼ぶ | 飛ばす時を決めるのは `talk-fast-forward` である。線の項目にしておけば、命令との順が保たれる | 位置の指令の線の `Conclude` で一緒に飛ばす案（命令と線が違い、順が割れる） |
| 13 | 合成シェルで、同じ名前の定義が 2 つ当たる相手 | 止めることと隠すことは、定義の名前の綴りで決める。両方に効く | 台本は名前しか書けない。`stop` は名前で止める | 相手の行を書いたシェルの定義だけに効かせる案 |
| 14 | 第 1 引数の大文字と小文字 | 受け手の表の引き方に、選別子の大文字と小文字を区別しない名前の一覧（`keyframe` だけ）を足す | 要件 1.6。表の行は小文字のまま 1 つで済む | 行を大文字の綴りの数だけ足す案 |

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 合図の配り | `dola`（ワークスペースの版） | `CueSink::caught_up`・`CuePlayer::announce_caught_up` | 既定は何もしない |
| 値の時間変化 | `dola` | `start_keyframe`・`start_direct`・`conclude_tagged`・足す `keyframe_end` | 新しい式は足さない |
| 読み手と台本の層 | `areka-emo-compose` | `keyframe/script_motion_order.rs`・`motion/script_motion*.rs` | 外の依存は増えない |
| 印を通す | `areka-seriko`・`areka-emo-present` | 番号だけの印 2 つ | 描く道は変えない |
| 受け口・控え・相 | `areka-runtime` | `ScriptMotionSink`・`ScriptMotionDesk`・`BatchHold` | `Cargo.toml` は変わらない |

## File Structure Plan

かっこの中は行数の見込みか、今の行数。1,000 行に近い `compile.rs`（922）と `drain_resnap.rs`（976）には、下に書いた行数しか足さない。

### 新しいファイル

```
crates/areka-emo-compose/src/
├── keyframe/script_motion_order.rs        # (300) 3 つの命令の読み手。字面だけを読む
├── keyframe/script_motion_order_tests.rs  # (480) 要件 1・14 の表
└── motion/
    ├── script_motion_base.rs              # (90) 分け合う小さい型（SubjectKey・GoalAxis・GoalSample・ChangeId・EndedChange・ScriptSpans）
    ├── script_motion_goal.rs              # (230) 行き先の値。軸・@・default・直接の変化
    ├── script_motion_goal_tests.rs        # (380) 要件 6
    ├── script_motion_pick.rs              # (170) 名前から見えている相手を 1 つ選ぶ・定義を引く順
    ├── script_motion_pick_tests.rs        # (320) 要件 2.1〜2.4・3.1〜3.5
    ├── script_motion.rs                   # (460) ScriptMotions。始める・止める・戻す・隠す・引き継ぐ・飛ばす・消す
    ├── script_motion_tests.rs             # (620) 要件 4・5・7
    └── script_motion_carry_tests.rs       # (480) 要件 8・10・12
crates/areka-runtime/src/
├── script_motion_cue.rs                   # (330) ScriptMotionSink と ScriptMotionCue
├── script_motion_cue_tests.rs             # (520) 組の印の並び・札と区切りの一致
├── frame/script_motion_batch.rs           # (170) BatchHold。溜める・閉じを控える・上限
├── frame/script_motion_batch_tests.rs     # (360)
├── frame/script_motion_desk.rs            # (420) ScriptMotionDesk。順・預かり・流れ・待ち
├── frame/script_motion_desk_tests.rs      # (600) 要件 9・10・11
├── frame_script_motion_tests.rs           # (560) 表示の線と命令の線をフレームごとに見る（要件 2.5・2.6・15.3）
├── frame_script_motion_wait_tests.rs      # (520) 固まりうる道の 1 つずつ（要件 9・15.2）
└── frame_script_motion_quiet_tests.rs     # (260) 使わないゴーストの起床・描き直し・確保（要件 13）
crates/areka-runtime/examples/overflow-probe/
└── script.rs                              # 今のファイルに段を足す（下の「Windows で測る値」）
.kiro/specs/keyframe-script-control/verification/
├── README.md                              # 測った条件・結果。行えない項目は「確かめていない」
└── ghost/                                 # 実機の検体（ワークツリーの target\ へ写して使う）
```

先に着地した側だけが作るファイル: `areka-talk/src/release_guard.rs`・`areka-ghost/src/unheld_release_sink.rs`（`anim-script-control` の設計の形）、`areka-runtime/src/strict_args.rs`（`check-script-arg-checks` の設計の形）。

### 変えるファイル

| ファイル（今の行数） | 変えること | 後の見込み |
|---|---|---|
| `dola/src/cue/sink.rs`（165） | `CueSink::caught_up`（既定は何もしない） | 175 |
| `dola/src/cue/runtime.rs`（452） | 配った印の旗と `announce_caught_up` | 470 |
| `dola/src/runtime/keyframe_types.rs`（214）・`facade_keyframe.rs`（366） | `KeyframeEnd`・`keyframe_end`・自然に終わった時刻の控え | 232・410 |
| `areka-sakura/src/playback.rs`（458）・`drive.rs`（820）・`parallel_flow.rs`（170） | `advance` の終わりで `announce_caught_up` を呼ぶ。駆動と流れは中の再生機へ渡す関数を 1 つずつ持つ | 466・826・176 |
| `areka-sakura/src/strict_tap.rs`（230） | `caught_up` を中へ渡す | 234 |
| `areka-sakura/src/timed.rs`（228） | `script_motion_waits` と、`holds_for_release` の条件 | 262 |
| `areka-sakura/src/compile.rs`（922）・`break_position.rs`（155） | `holds_for_release(name, raw_args)` が無ければ、判定の 1 行を差し替える。行数は増えない | 922・155 |
| `areka-sakura/src/parallel.rs`（238） | 流れで当てる表に `["keyframe"]`・`["transition"]` | 240 |
| `areka-seriko/src/actor.rs`（854）・`actor_sink.rs`（229）・`output.rs`（222） | `SerikoMsg::Batch`・`BatchMarkSender`・`DisplayCommand::BatchOpen`／`BatchClose` | 864・262・232 |
| `areka-emo-present/src/command.rs`（216）と `apply` の腕 | `PresentCommand::BatchOpen`／`BatchClose`。当てる所では何もしない | 226 |
| `areka-emo-compose/src/keyframe/fold.rs`（536）・`mod.rs`（34） | 行を書いたシェル `written_by` を 3 つの型に足す。再輸出 | 552・38 |
| `areka-emo-compose/src/motion/{ledger,layer,playback,issue,margin,span,mod}.rs`（予定 420・230・260・110・280・180・60） | 下の「台本の層」。`ledger.rs` は 520 までに収める | 520・270・300・150・310・200・66 |
| `areka-runtime/src/adapter.rs`（596） | 印 2 つの写し | 606 |
| `areka-emo-present/src/presenter/motion_warp_tests.rs`（予定 500） | 台本の層の画素の確かめ | 620 |
| `areka-runtime/src/frame/keyframe_motion.rs`（予定 260） | 相の頭で控えを回す。抜ける条件。起床に待ちの終わりを足す | 320 |
| `areka-runtime/src/frame/drain_resnap.rs`（976。`element-keyframe-motion` の後は 885） | 受け取りと畳みは 1 つの関数（`drain_present_commands`）に在る。`BatchHold::restore` と `split` を、その関数の中の、受け取った後・畳む前に置く（8 行以内）。着手の時に 960 を越えていたら、畳みの移しを先に済ませる。移し先の名前は、先に着地した設計に従う（`element-keyframe-motion` は `frame/drain_fold.rs`） | 893 |
| `areka-runtime/src/frame/wiring.rs`（475）・`src/lib.rs`（821）・`src/frame/scope_add.rs`（649）・`src/scope_cue.rs`（205） | 欄 3 つ、線の組み立てと `CueSinkSources` の欄、確保しない `is_pending(scope)`、`ScopeGate` の `caught_up` の中継（`anim-script-control` が `SerikoGate` に替えていれば、そちらにも足す） | 482・832・655・209 |
| `areka-runtime/src/balloon_visibility_phase.rs`（974） | 中断の答えを控えへ渡す 2 行 | 976 |
| `areka-runtime/src/consumer_ledger.rs`（468）・`consumer_ledger_test_support.rs`・`impact_table.rs`（482）・`strict_judges.rs`（49） | 3 行と担当 `ScriptMotionSink`、選別子の大文字と小文字、見本、段、引数の答えの写し | 482 ほか |
| `areka-session/src/runtime_boot.rs`（275）・`ghost_session_runtime.rs`（292） | 受け口の列（主と流れ）に 1 つずつ。実行系だけを降ろした後の `forget_stopped_flows` | 281・294 |
| 本体のテスト `areka/src/runtime_tests/consumer_ledger_parallel_tests.rs`・`zorder_wiring_tests.rs`・`mcp/check_script_judge_tests.rs` | 表の行・受け口の並び・診断。`check_script_judge_tests.rs` には自分の試験を足すだけにする。`crate-tangle-tests-home` が先に動かしていれば、動いた先に足す | — |
| `doc/keyframe-grammar.md`・`doc/compat-architecture.md`・`doc/parallel-script.md`・`doc/ssp-mcp/areka-tools.md`・`doc/impact-tiers.md` | 下の「文書」 | — |
| `.kiro/steering/structure.md` | 線と台本の層の置き場 | — |

ほかの仕様との重なり: `talk-fast-forward` と `anim-script-control` は、`compile.rs`・`drive.rs`・`actor.rs`・`drain_resnap.rs`・`runtime_boot.rs` のどれかを触る。`element-keyframe-image` は `motion/` を触る。同じ時に実装しない。

表の「後の見込み」は、隣の仕様がまだ着地していないときの数である。着手の時に数え直す。`areka-seriko/src/actor.rs` と `balloon_visibility_phase.rs` は、隣の仕様の分を足すと 950 行を越える見込みなので、越えていたら、足す前にファイルを分ける。

## System Flows

### 同じ時刻の組

台本 `\s[5]\![keyframe,start,腕,振る,--wait]おわり` の流れを示す。

```mermaid
sequenceDiagram
    participant P as CuePlayer
    participant K as ScriptMotionSink
    participant S as seriko actor
    participant L as present line
    participant M as script motion line
    participant U as UI frame
    P->>K: preview with all cues
    Note over K: surface cue and keyframe cue share one script time
    P->>K: cue surface 5
    K->>S: BatchOpen 7
    P->>S: cue surface 5
    S->>L: BatchOpen 7 then ShowSurface 5
    P->>K: cue keyframe start
    K->>M: Order with batch 7 and ReleaseGuard
    Note over P: stops at WaitForRelease
    P->>K: caught up
    K->>S: BatchClose 7
    S->>L: BatchClose 7
    U->>L: drain
    Note over U: BatchClose 7 not yet read means hold from BatchOpen 7
    U->>L: drain again
    U->>U: apply ShowSurface 5 and note batch 7 closed
    U->>M: take orders
    U->>U: apply order then set looks in the same frame
    U->>P: release at the end time of the motion
```

**受け口の決まり**

- 組の鍵は、流れと台本の時刻（`TalkCue::at`）である。待ちを挟まずに並ぶ合図は同じ `at` を持つ。
- 開く時: 合図を受けた時に組が開いておらず、その合図が 3 つの命令のどれかであるか、先渡しの中で「同じ `at` が続く並びの、最後の 3 つの命令より前」に在る。開きの印を、その合図より前に seriko へ入れる。受け口は seriko の受け口より前に登録するので、印は同じ合図の seriko への伝言より前に並ぶ。
- 閉じる時: 次の合図の `at` が違う（その合図の前に閉じる）・`caught_up` を受けた・受け口が落ちる、のどれか早い時。
- 3 つの命令を持たない台本では、先渡しから求めた範囲が空で、開きも閉じも送らない。確保もしない。
- 同じ並びに `\p[n]` が在っても、組は 1 つである。組は流れごとに作り、スコープでは分けない。
- `--wait` の付いた命令の直後には区切りが在る。再生がそこで止まると `caught_up` が配られ、組が閉じる。区切りの後ろの `\s` は、同じ `at` でも次の組になる。

**UI の決まり**

- 取り出しの相は、前のフレームに溜めた指令と、このフレームに取り出した指令（1,024 件まで）をつなぎ、頭から見る。閉じの届いていない開きを見つけたら、そこから後ろを全部溜める。溜めた指令は、次のフレームで頭に戻る。溜めている間は、ほかのスコープの指令も差し替えの合図（`Rebased`）も追い越さない。
- 閉じを当てる時に、組の番号を控える。命令の線の命令は、送った順に、組が閉じた物から当てる。命令は閉じより先に送られているので、閉じを読んだフレームには必ず届いている。
- 面の指令は取り出しの相が当て、命令は後ろのキーフレームの相の頭で当てる。間に描く所は無いので、新しい絵と動きの値は同じフレームで画面に出る。
- 上限の時計は組ごとに 1 つで、`BatchHold` が持つ。始まりは、その組の開きを表示の線で読んだ時と、その組の命令を控えが初めて見た時の早い方である。500 ミリ秒を過ぎたら、`warn!`（`script_motion_batch_timeout`）を残して開き、溜めた指令と、その組の命令を同じフレームで当てる。後から届いた閉じは読み捨てる。フレームの時刻が無い世界では溜めない。
- GPU の装着の前は、表示の線を取り出さない。命令も当てず、控えの列に置く。装着したフレームで、取り出した面を当てた後に、同じ決まりで当てる。先に当てると、面がまだ線の中に在るので、相手が見つからずに捨てられる。装着の前に席が消えれば、控えごと札が落ちて解ける。
- 作成待ちのスコープの命令は、スコープごとに順のまま預かる。窓ができたフレームで、預かった表示の指令の後に当てる。作れなかったスコープの命令は捨て、札は落ちて解ける。

### 1 フレームの順

```mermaid
flowchart TB
    Drain[drain phase splits and applies present commands]
    Visibility[balloon visibility phase reports user breaks]
    Head[motion phase head]
    Pull[take arrived orders]
    Apply[apply ready orders to ScriptMotions]
    Settle[settle ended changes and release waits]
    Gate{attached and frame time and any motion}
    Margin[margin including script spans]
    Advance[advance and set looks]
    Wake[arm wake for looks and for wait ends]

    Drain --> Visibility --> Head --> Pull --> Apply --> Settle --> Gate
    Gate -->|no| Wake
    Gate -->|yes| Margin --> Advance --> Wake
```

- 「待ちを解く」は、装着・見えているか・シェルの動きの有無より前に回る。「命令を当てる」は、見えているかとシェルの動きの有無より前に回るが、装着の後に限る。
- 線・控え・閉じた組の控えが空で、台本の層が 1 つも無ければ、相の頭は空かどうかの読みだけで戻る。

### 待ちの状態

```mermaid
stateDiagram-v2
    [*] --> Carried: sink makes guard when holds for release
    Carried --> Released: order starts no finite change
    Carried --> Waiting: order starts finite changes
    Waiting --> Waiting: one change ends or is replaced or concluded
    Waiting --> Released: last awaited change ends or is replaced or concluded
    Waiting --> Released: shell replaced or scope gone or reset
    Carried --> Released: cue dropped or batch timed out and applied
    Released --> [*]
```

札は 1 枚で、`release(at)` が札を消費する。使わずに落ちた札は、合図の発火時刻で解く。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.3 | 3 つの命令 | Order・Sink・Desk | `read_script_motion_order`・`ScriptMotionDesk::apply` | 同じ時刻の組 |
| 1.4, 1.5, 1.6, 1.7, 1.8, 1.9 | 値・オプション・大文字と小文字・引用符・中心 | Order | `ScriptMotionOrder`・`read_play_options`・`read_value` | — |
| 2.1, 2.2, 2.4 | 名前で探す・最初の 1 つ・透過度 0% | Pick | `pick_subject` | — |
| 2.3 | 空欄はシェル全体 | Order・ScriptMotions | `SubjectKey::Whole` | — |
| 2.5 | 同じ時刻の `\s` の後の絵から探す・同じフレーム | Sink・BatchHold・Desk | `BatchOpen`／`BatchClose`・`BatchHold::split` | 同じ時刻の組 |
| 2.6 | 初めて出るスコープ | Desk | `parked`・`is_pending` | 同じ時刻の組 |
| 2.7 | 見えていない相手 | Desk・ScriptMotions | `ScriptNote::NotVisible` | — |
| 2.8 | 隠れたシェル全体 | ScriptMotions・Desk | `SubjectKey::Whole`・待ちの起床 | 待ちの状態 |
| 2.9 | `balloon` | Desk・診断 | `OrderTarget::Balloon`・`ArgFaults::unsupported` | — |
| 3.1, 3.2, 3.3, 3.4, 3.5 | 定義の引き方 | Pick・fold | `lookup_definitions`・`written_by` | — |
| 3.6, 3.7 | 受けられる値・使えない名前 | ScriptMotions・issue | `accepts`・`ScriptNote` | — |
| 4.1, 4.2 | 始まりの時刻・オプション | ScriptMotions・playback | `CueStamp::fire_time`・`AppliedKeyframe::new` | — |
| 4.3, 4.4, 4.5 | 重ねる順・始め直し・重ねる | ScriptMotions・ledger | `script_start`・当てた順の列 | — |
| 4.6 | シェルの側の同じ名前を隠す | ScriptMotions・ledger | `hides(name)` | — |
| 4.7, 4.8 | 保つ・トークをまたぐ | ScriptMotions | 台帳の寿命 | — |
| 4.9 | 台本の変形の中心 | ScriptMotions・place | `Subject::origin`・`center_of` | — |
| 5.1, 5.2 | すぐ止める・戻す | ScriptMotions | `script_stop`・`Fade` | — |
| 5.3, 5.4, 5.5, 5.6, 5.7, 5.8 | 名前の有無・止めたまま・見えない相手 | ScriptMotions | `muted`・`script_stop` | — |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7 | 行き先・`@`・`default`・向かい直し・軸 | Goal | `GoalAxis`・`script_goal` | — |
| 6.8 | 重ねる順 | layer・ledger | `Layers::put_goal` | — |
| 6.9 | 立つ位置とタグの値を変えない | 境界 | 値は `Look` だけに入る | — |
| 6.10, 6.11 | 読めない命令・見えない相手の `default` | Order・ScriptMotions | `ScriptOrderNote`・`script_goal` | — |
| 7.1, 7.2, 7.3, 7.4 | 分け合う動き | ScriptMotions・ledger | `ScriptEntry::Shared`・`Fade` | — |
| 8.1, 8.2, 8.3, 8.5 | 引き継ぎ・時計・受けられない先 | ScriptMotions・ledger | `SubjectKey`・`ScriptIssue` | — |
| 8.4 | 窓が見えない間 | ledger・相 | `Presence` | 1 フレームの順 |
| 8.6 | シェル・ゴーストの切り替え | ledger・Desk | `Arc::ptr_eq`・`EndedChange` | 待ちの状態 |
| 8.7 | 出し直しの印 | Desk・ScriptMotions | `ScriptMotionCue::Reset`・`script_clear` | — |
| 8.8 | SHIORI だけの読み直し | Desk | `forget_stopped_flows` | — |
| 9.1, 9.2 | 待つ・待たない | timed・Sink・Desk | `holds_for_release`・`ReleaseGuard`・`Wait` | 待ちの状態 |
| 9.3 | 終わりの時刻から数える | Desk・dola | `ReleaseGuard::release(at)`・`keyframe_end` | — |
| 9.4 | 終わらない動き | Desk | `ScriptNote::EndlessNotAwaited` | — |
| 9.5 | 何も始めなかった | Desk | `release_unstarted` | 待ちの状態 |
| 9.6, 9.7 | 置き換え・切り替え・スコープの消滅 | ScriptMotions・Desk | `EndedChange` | 待ちの状態 |
| 9.8 | 見えなくなっても終わりまで | Desk・相 | `arm_wait_wake` | 1 フレームの順 |
| 9.9 | 1 回のクリック | 境界 | 何も足さない | — |
| 9.10 | 終了と切り替え | `ReleaseGuard` | 送りの失敗を捨てる | — |
| 9.11 | 最後の命令 | 今の区切り | `WaitForRelease` | — |
| 9.12 | 必ず 1 回 | `ReleaseGuard`・Sink | 札と区切りの一致 | 待ちの状態 |
| 9.13 | `\__w` に数えない | 組み立て | 区切りは長さ 0 | — |
| 10.1 | 流れを覚える | Desk | `flows` | — |
| 10.2, 10.3, 10.4 | 飛ばす | Desk・ScriptMotions | `conclude`・`script_conclude` | — |
| 10.5 | 中断 | Desk・可視性の相 | `note_user_break` | 1 フレームの順 |
| 10.6 | 置き換えた流れ | Desk | `flows` の付け替え | — |
| 11.1, 11.2, 11.3, 11.4, 11.5 | パラレルの流れ | Sink・Desk・表 | `begin_flow`・`FlowId::Parallel` | — |
| 12.1, 12.2, 12.3, 12.4, 12.5 | 余白 | margin・ledger・相 | `ScriptSpans`・`ShellMotions::margin` | 1 フレームの順 |
| 13.1, 13.2, 13.3 | 使わないゴースト・起こさない・元の画素 | Sink・BatchHold・Desk・相 | `is_idle`・`Look::is_identity` | 1 フレームの順 |
| 13.4, 13.5 | クリックと書き出し・イベント | 境界 | `set_target_looks` だけを通る | — |
| 14.1, 14.2, 14.3, 14.4 | 警告と読み方 | Order・Desk | `ScriptOrderNote`・`script_motion_ignored` | — |
| 14.5, 14.6 | 調べる記録・知らせ方 | Desk | `debug!` の 3 つの出来事 | — |
| 14.7, 14.8, 14.9 | 検査 | 表・診断 | `CANONICAL_ROWS`・`command_faults` | — |
| 15.1, 15.2, 15.3, 15.4, 15.5 | 自動の確かめ | Testing Strategy | — | — |
| 15.6, 15.7 | 実機の確かめ | Windows で測る値・実機 | `verification/` | — |
| 16.1, 16.2, 16.3, 16.4 | 文書 | 文書 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| dola | dola | 配り終えた知らせ・終わりの時刻 | 2.5, 9.3 | なし | Service |
| Order | areka-emo-compose | 3 つの命令を読む | 1, 14.2〜14.4 | `keyframe` の読み手（P0） | Service |
| timed | areka-sakura | 待つ命令の判定・配り終えた知らせを配る | 9.1, 9.12, 2.5 | dola（P0） | Service |
| Sink | areka-runtime | 命令を運び、組の印を置く | 1, 2.5, 9.12, 11 | `BatchMarkSender`・`ReleaseGuard`（P0） | Event |
| 印の通り道 | areka-seriko・areka-emo-present | 印を順のまま通す | 2.5 | — | Event |
| BatchHold | areka-runtime | 組がそろうまで溜める | 2.5, 15.3 | 表示の線（P0） | State |
| Pick | areka-emo-compose | 相手と定義を引く | 2, 3 | `ShellKeyframes`・`place`（P0） | Service |
| Goal | areka-emo-compose | 行き先の値 | 6 | dola（P0） | State |
| ScriptMotions | areka-emo-compose | 台本の層の状態 | 4, 5, 7, 8, 10, 12 | Pick・Goal・`playback`（P0） | Service, State |
| Desk | areka-runtime | 順・預かり・流れ・待ち | 2.6, 8.7, 8.8, 9, 10, 11 | ScriptMotions・`ReleaseGuard`（P0） | State |
| 相 | areka-runtime | 控えを回し、起こす | 9.8, 13 | Desk・ledger（P0） | Batch |
| 表と診断 | areka-runtime・areka-sakura | 受け手の表・検査 | 14.7〜14.9 | `ConsumerLedger`（P0） | Service |

### dola

```rust
// cue/sink.rs
pub trait CueSink {
    /// 配り終えた知らせ。今の時刻までの合図を配り終え、再生が次の時刻・区切り・終わりのどれかで
    /// 止まった時に呼ばれる。既定は何もしない。
    fn caught_up(&mut self) {}
}

// cue/runtime.rs
impl CuePlayer {
    /// 前に配った後で合図を 1 つでも配っていれば、全部の受け手へ登録の順に `caught_up` を配る。
    pub fn announce_caught_up(&mut self);
}

// runtime/keyframe_types.rs
/// 変数のキーフレームの再生が終わる時。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyframeEnd {
    /// 再生が無く、終わった控えも無い。
    Absent,
    /// 自然に終わった時刻。
    Ended(TimePoint),
    /// 終わる時刻が決まっている。
    At(TimePoint),
    /// 次の周回の間を引いた後に決まる。`lap_end` は今の周回の終わり。
    Undecided { lap_end: TimePoint },
    Endless,
}

// runtime/facade_keyframe.rs
impl DolaRuntime {
    pub fn keyframe_end(&self, variable: &str) -> KeyframeEnd;
}
```

- `announce_caught_up` は、配った印が立っているときだけ受け手を回り、印を下ろす。配っていなければ何もしない。
- dola は、キーフレームの再生が自然に終わった時刻を、変数ごとに 1 つ控える。同じ変数で次の再生が始まるか、`stop_keyframe` が呼ばれたら消す。刻みが終わりを飛び越えても、正しい終わりの時刻を答える。
- `KeyframeEnd::At` は `planned_end` が決まっているとき、`Undecided` は周回の間をこれから引くときに返る。
- 今の値・当て具合・次に変わる時刻の答えは変えない。今のテストは直さずに通す。

### areka-emo-compose

#### Order（`keyframe/script_motion_order.rs`）

```rust
/// 命令の相手。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum OrderTarget { Whole, Named(Arc<str>), Balloon }

/// 3 つの命令の 1 つ。値は読み終えていて、シェルの中身には触れていない。
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptMotionOrder {
    Start { target: OrderTarget, names: Vec<Arc<str>>, play: PlayOptions, origin: Option<[Length; 2]>, wait: bool },
    Stop { target: OrderTarget, names: Vec<Arc<str>>, fade: Option<(TimeSpan, CssEasing)>, wait: bool },
    Goal { target: OrderTarget, value: KeyframeTarget, to: GoalValue, time: TimeSpan, easing: CssEasing,
           origin: Option<[Length; 2]>, wait: bool },
}

/// 行き先。数ごとに、今の値からの差かどうかを持つ。
#[derive(Clone, Debug, PartialEq)]
pub enum GoalValue { Default, Numbers(Vec<GoalNumber>) }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GoalNumber { pub relative: bool, pub value: Length }

/// 使わなかった所。命令 1 回の警告と、検査の答えの両方の材料になる。
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptOrderNote {
    OptionUnreadable(String), OptionUnknown(String), OptionRepeated(String), EmptyName,
    NoNames, TargetMissing, ValueUnreadable, NotScriptCommand,
}

pub fn read_script_motion_order(name: &str, args: &[String]) -> (Option<ScriptMotionOrder>, Vec<ScriptOrderNote>);
```

- 相手の欄は `args[1]`（`transition` は `args[0]`）である。その後ろの `--` で始まる引数は、位置によらずオプションとして読む（1.5）。`--key=値` を名前と値に分けて、今の `read_play_options`・`read_transform_origin`・`read_time` と、dola の CSS の形の読み手へ渡す。
- `--transform-origin` の値は、空白で 2 つに分ける（1.8）。引用符は字句の読み手が外し終えている（1.7）。
- 命令ごとに受けるオプションは、要件 1.9 の表を `const` の表として持つ。表に無い物と、動きの中身を変える物（`start` の `--easing` など）は `OptionUnknown` にする（14.2）。同じオプションは後の物を使い、前を `OptionRepeated` にする（14.3）。
- `start`・`stop`・オプションの名前・`target` の名前・`default`・`infinite`・`balloon`・単位は、大文字と小文字を区別しない。キーフレームの名前と相手の名前は区別する（1.6）。
- `--wait` は、値を持たない `--wait` だけを待つ印として読む。`--wait=…` は `OptionUnknown` である。
- `transition` の値は、空白で数に分け、数ごとに頭の `@` を外してから今の `read_length`・`read_ratio` へ渡す（6.4）。2 つ目を省いたときは、文法 3 章のとおり、`translate` と `skew` は 0、`scaling` は 1 つ目と同じ（`@` も同じ）にする。
- `start` に名前が 1 つも無い・第 1 引数が `start` でも `stop` でもない・`transition` のターゲットか値が無いか読めないときは、`None` を返す（14.4・6.10）。
- 定義の名前と相手の名前が今のシェルに在るかは見ない（14.9）。

#### fold（`keyframe/fold.rs`）

`ElementKeyframes`・`AnimationKeyframes`・`SurfaceKeyframes` に `written_by: SetId` を足す。element とアニメーションは、行を書いたシェル。サーフェスは、借りた行が 1 つでも在れば借りた元のシェル、無ければ自前（決め 4）。畳み込みは、割り当ての途中でこの番号を知っているので、結果へ写すだけである。

#### Pick（`motion/script_motion_pick.rs`）

```rust
/// 台本の層を持つ相手。スコープの中で名前だけで見分ける。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum SubjectKey { Whole, Named(Arc<str>) }

/// 今描いている絵の中から、名前の相手を 1 つ選ぶ。無ければ `None`。
pub(crate) fn pick_subject(shell: &ShellKeyframes, facts: &[PictureFacts], name: &str) -> Option<usize>;

/// 名前 1 つを、当てる定義の並びに解く。
pub(crate) fn lookup_definitions(shell: &ShellKeyframes, written_by: SetId, name: &str) -> Lookup;
pub(crate) enum Lookup { Found(Expansion), Missing }
```

- `pick_subject` は、描いている絵を上から見る。一番上のサーフェス（部品として置かれた物を含む）で、その名前の element が描かれていればそれ、無ければその名前のアニメーションのまとまりを番号の小さい順に見て、描いている最初の 1 つを返す（2.1・2.2）。透過度は見ない（2.4）。
- `lookup_definitions` は、次の順に見て、最初に在った表で `expand` する（3.5）。⑴ 自前の表の、シェルが書いた定義。⑵ `written_by` のシェルの表の、そのシェルが書いた定義。⑶ 最初から使える定義。在った定義が使えなくても、次へ進まない（3.2）。合成の中の名前は、在った表の中で解く（3.3）。
- シェル全体では、`written_by` に、今表示しているサーフェスの物を使う。サーフェスを出していない間は、自前と最初から使える定義だけを見る。

#### Goal（`motion/script_motion_goal.rs`）

```rust
/// 行き先の値を持つ軸。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum GoalAxis { TranslateX, TranslateY, ScalingX, ScalingY, SkewX, SkewY, Alpha, Rotate, Clipping }

/// 軸 1 つの今の値。答えは「元の値 × base ＋ 成分」。
pub(crate) struct GoalSample { pub base: f64, pub px: [f64; 4], pub em: [f64; 4], pub ratio: [f64; 4] }

/// 相手 1 つの行き先の値と、戻しの当て具合を動かす入れ物。
pub(crate) struct Goals { /* DolaRuntime 1 つ・軸ごとの変化の番号 */ }
impl Goals {
    pub fn head_to(&mut self, axis: GoalAxis, to: &GoalValue, time: TimeSpan, easing: &CssEasing,
                   at: TimePoint, change: ChangeId) -> Headed;
    pub fn sample(&self, axis: GoalAxis) -> Option<GoalSample>;
}
pub(crate) enum Headed { Instant, Moving { end: TimePoint, replaced: Option<ChangeId> } }
```

- 軸 1 つは、`base`（元の値の割合。始めは 1）と成分の変数を持つ。`default` は `base` = 1・成分 0、書いた値は `base` = 0・成分 = 値である。`@` の付いた数は、時刻 `at` の値に足す（`base` はそのまま）。
- 1 つの軸の変数は、1 つの `DirectRequest`（始まりを省く・同じ長さと形・印は `ChangeId`）で一緒に動かす。途中で次の命令が来れば、dola がその変数の前の変化を終え、今の値から向かう（6.6）。違う軸の変数には触らない（6.7）。`translate`・`scaling`・`skew` は 2 つの軸へ分ける。
- 長さが 0 なら、その場で値を置き、変化を始めない（6.2・9.5）。
- 終わった軸が `base` = 1・成分 0 なら、その軸を消す（6.5）。
- 形が行き過ぎても、直線の先へそのまま進む。透過度だけは、全部を重ねた後に `layer` が収める。

#### ScriptMotions（`motion/script_motion.rs`）

```rust
/// 終わりのある変化 1 つの番号。dola へ渡す印と同じ数。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ChangeId(pub u64);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EndedChange { pub change: ChangeId, pub at: TimePoint }

/// 命令 1 つを当てた結果。入れ物は呼び手が使い回す。
#[derive(Default)]
pub struct ScriptOutcome {
    /// この命令が始めた、終わりのある変化。
    pub started: Vec<ChangeId>,
    /// この命令で置き換えられたか、消えた変化。
    pub ended: Vec<EndedChange>,
    pub notes: Vec<ScriptNote>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum ScriptNote {
    NotVisible, TargetNotYetUsable, MissingName(String), UnusableName(String), RepeatedName(Arc<str>),
    Unaccepted { name: Arc<str>, target: KeyframeTarget }, TooShortLap(Arc<str>), Rejected(Arc<str>),
    SharedOptionsIgnored(Arc<str>), EndlessNotAwaited(Arc<str>), ScopeMissing,
}

impl ShellMotions {
    /// 命令を当てる。相手を探す前に、`input` の計画で相手の一覧を今の絵にそろえる。
    pub fn script_apply(&mut self, input: MotionInput<'_>, order: &ScriptMotionOrder, at: TimePoint,
                        next_change: &mut u64, out: &mut ScriptOutcome);
    /// `changes` を終わりの姿へ飛ばす。
    pub fn script_conclude(&mut self, changes: &[ChangeId], at: TimePoint, ended: &mut Vec<EndedChange>);
    /// 台本が当てた物を全部消す。`scope` が `None` なら全部のスコープ。
    pub fn script_clear(&mut self, scope: Option<u32>, at: TimePoint, ended: &mut Vec<EndedChange>);
    /// `now` までに終わった変化を片付けて返す。見えていないスコープでは `awaited` の変化だけを刻む。
    pub fn script_settle(&mut self, now: TimePoint, awaited: &dyn Fn(ChangeId) -> bool,
                         ended: &mut Vec<EndedChange>);
    /// 次に片付けが要る時刻。`awaited` の変化と、見えているスコープの変化から求める。
    pub fn script_next_settle(&self, awaited: &dyn Fn(ChangeId) -> bool) -> Option<TimePoint>;
    /// 台本の層が 1 つでも在るか。確保しない。
    pub fn script_active(&self, scope: u32) -> bool;
}
```

スコープの台帳は、相手ごとに次を持つ。台本の層が 1 つも無いスコープは、入れ物を持たない。

| 欄 | 中身 | 消える時 |
|---|---|---|
| `motions` | 台本の動きの列（当てた順）。要素は、自分の再生を持つ動き・スコープの分け合う動きへの参照・戻しの途中のどれか | `stop`・自然な終わり（`fill-mode` が値を残さないとき）・全部を消す口 |
| `goals` | 行き先の値と、戻しの当て具合 | `default` に着いた時・全部を消す口 |
| `muted` | 止めたままにする、シェルの側の定義の名前 | 同じ名前の `start`・全部を消す口 |
| `shell_fades` | 戻しの途中の、シェルの側の動きの値 | 戻しの終わり |
| `origin` | 台本が書いた変形の中心 | `motions` と `goals` が空になった時（4.9） |
| `rejected` | 引き継いだ先が受けられなかった名前（1 度だけ記録するため） | 台帳と同じ |

**台帳の作り直し**: `element-keyframe-motion` の設計では、`has_motion(scope, keyframes)` が、別の `Arc<ShellKeyframes>` を見た時に台帳を作り直す。この作り直しを `ShellMotions::sync_scope(scope, keyframes, ended)` として切り出し、`has_motion` と、控えが命令を当てる前の両方から呼ぶ。先に合わせないと、シェルが替わったフレームに届いた命令が古い台帳に当たり、直後の作り直しで消える。作り直す時と、`retain_scopes` でスコープが消える時は、残っていた変化を全部 `EndedChange` として返す。返す先の入れ物は、`sync_scope` と `retain_scopes` に足す（8.6・9.7）。

**始める**（`Start`）

1. 相手を決める。`Whole` はいつも在る（2.3・2.8）。`Named` は `pick_subject` で探し、無ければ `NotVisible` を返して終える（2.7）。`Balloon` は `TargetNotYetUsable` を返す（2.9）。
2. 名前を 1 つずつ `lookup_definitions` で解き、定義の並びをつなぐ。同じ定義が 2 度出たら、後の 1 つだけを残す（3.4）。
3. 定義ごとに、相手の種類が値を受けるかを `accepts` で見る（3.6）。受けなければ、その定義だけを飛ばす（3.7）。
4. `option,shared` の定義は、スコープの分け合う動きを指す参照を置く。動きが無ければ、時刻 `at` に始める（7.1）。再生のオプションは使わず、`SharedOptionsIgnored` を返す（7.4）。
5. ほかの定義は、`AppliedKeyframe::new(def, &play)` から、始まりを `at` にして再生を作る（4.1・4.2）。dola が拒めば、その定義だけを飛ばす。
6. 同じ名前の要素が `motions` に在れば外し、その変化を `ended` に入れる。新しい要素は列の最後に足す（4.4・決め 17）。`muted` からその名前を外す（5.5）。
7. 上書きした後の回数が決まっていれば、`ChangeId` を振って `started` に入れる。

**止める**（`Stop`）

- 名前を省いたら、`motions` の全部が的である。シェルの側の動きには触らない（5.4）。
- 名前を書いたら、名前を定義の名前に解き（3.3）、`motions` の同じ名前の要素と、シェルの側の同じ名前の動きの両方が的である（5.3）。相手が見えていれば、その名前を `muted` に入れる。今の表情がその名前を当てていなくても入れる（5.5）。
- `fade` が無ければ、的をその場で外す（5.1）。在れば、時刻 `at` の値を控えた戻しに置き換える。当て具合は、`goals` の入れ物の直接の変化で 0 へ下げる（5.2）。戻しは `ChangeId` を持ち、`started` に入る。
- 外した変化は `ended` に入る（9.6）。動いていない名前は何もせず、記録もしない（5.6）。`goals` は変えない（5.7）。
- 相手の名前が見えていないときは、その名前の `motions` が残っていれば同じに止め、残っていなければ `NotVisible` を返す（5.8）。

**行き先**（`Goal`）

- 相手の種類が値を受けなければ、命令の全体を使わない（6.10）。シェル全体は `translate`・`scaling`・`alpha` の仲間だけを受ける。
- 相手の名前が見えていないときは、値が `default` で、その軸の行き先が残っている場合だけ働く（6.11）。
- `Goals::head_to` が `Moving` を返したら、変化を `started` に、置き換えた変化を `ended` に入れる。

**重ねる順**（`ledger.rs` の値を求める所）: 元の値 → `goals`（`Layers::put_goal`）→ シェルの側の動き（参照の順。`muted` の名前と、同じ名前の要素が `motions` に在る名前は飛ばす。戻しの途中の物は、元の位置で控えた値を当てる）→ `motions`（当てた順）。隠している間も、シェルの側の再生は消さず、時計は進む（4.6）。

**相手の一覧**: 台本の層を持つスコープでは、計画が替わるたびに、相手ごとに `pick_subject` をやり直す（8.1）。`Whole` は根のサーフェスに当たる。当たった絵は、シェルの側の参照が無くても、値を渡す相手の一覧に載せる。名前の相手が今の絵に無ければ、どこにも当てず、再生は刻まない（8.3）。ただし、待っている変化は、見えていないスコープと同じに `script_settle` が刻み、終わりの時刻に片付ける（9.8）。当たった先の種類が値を受けなければ当てず、相手と名前につき 1 度だけ `ScriptIssue` を返す（8.5）。

**見えない間**: 台本の動きは、`Gone` でも捨てない。回数の決まった動きも続ける（8.2）。見えている間だけ刻み、戻った時に 1 度の刻みで今の時刻へ進む（8.4）。

**飛ばす**（`script_conclude`）: 自分の再生を持つ動きと行き先は、`conclude_tagged` で終わりの値にする（10.2）。`fill-mode` が値を残さない動きと、戻しは外す。終わらない動きは番号を持たないので、当たらない（10.4）。

**消す**（`script_clear`）: 相手の入れ物を全部捨て、残っていた変化を `ended` に入れる。シェルの側の再生には触らないので、隠していた動きは進んだ時計の所から見える（8.7）。広げた余白は変えない。

#### `motion/` の今の部品に足す物

| ファイル | 足す物 |
|---|---|
| `playback.rs` | `Playback::start` に印（`u64`）の引数。`end(&self) -> KeyframeEnd`（全部の実行系の一番遅い終わり）。`conclude(&mut self)` |
| `layer.rs` | `Layers::put_goal(axis, &GoalSample, basis)`。元の値に `base` を掛け、成分を換算して足す。切り抜きの元の値は `Basis::shown` |
| `issue.rs` | `ScriptIssue { subject: SubjectKey, keyframe: Arc<str>, fault: MotionFault }` と文言 |
| `span.rs`・`margin.rs` | 台本の層の値の範囲 `ScriptSpans` を受け取り、名前の合う相手とサーフェス自身に、シェルの側の範囲の後から重ねる |
| `ledger.rs` | スコープの台帳の欄 `script: Option<Box<ScriptMotions>>`。相手の一覧・重ねる順・捨てる時の `EndedChange`・余白 |

**余白**: 命令が台本の層の値の範囲を広げたときだけ、`ScriptSpans`（相手と軸ごとの最小と最大。シェルが替わるまで狭めない）を広げ、見積もり直す。見積もりは `shell_margin` の歩きに範囲を足した物で、名前の合う相手が在る全部のサーフェスを数える。表情が替わるたびに広げ直さないためである。行き先の範囲は、今の値と行き先の間に、形の行き過ぎを足す。`ShellMotions::margin` は、シェルの側の見積もりと辺ごとに大きい方を採り、どれかの辺が前より大きくなるときだけ値を返す（12.1・12.2・12.4）。相は、見えていない間も余白を渡す（12.5）。上限は `set_target_overflow` が切る（12.3）。

### areka-sakura

```rust
// timed.rs
/// 3 つの命令のうち、終わりを待つ印 `--wait` が付いている物か。字面だけを見る。
pub fn script_motion_waits<S: AsRef<str>>(name: &str, raw_args: &[S]) -> bool;
```

- `keyframe` は第 1 引数が `start` か `stop`（大文字と小文字を区別しない）で、相手の欄より後ろに `--wait` が在るとき真。`transition` は、相手の欄より後ろに `--wait` が在るとき真。
- `holds_for_release(name, raw_args)` は、今の条件（`--event=` つきの同期の `\![move]`）とこの関数の「または」にする。組み立てと中断位置の計算は、この 1 つの関数を呼ぶ。区切りの置き方・控えの数え方・時刻は変えない（9.13）。
- `Playback::advance` は、戻る前に、主のトークと全部の流れの `announce_caught_up` を呼ぶ。合図を配る道は全部 `advance` を通る（`step_main`・`start_section`・`release`・選択の解き）。
- 流れで当てる表に `["keyframe"]` と `["transition"]` を足す（11.1）。

### areka-runtime

#### Sink（`script_motion_cue.rs`）

```rust
/// 台本から UI へ運ぶ、キーフレームの命令の線の項目。
#[derive(Debug)]
pub enum ScriptMotionCue {
    Order {
        scope: u32,
        order: ScriptMotionOrder,
        notes: Vec<ScriptOrderNote>,
        /// 書かれた綴り（記録に出す）。
        spelling: Arc<str>,
        stamp: CueStamp,
        /// 同じ時刻の組。印を送れなかったときは `None`。
        batch: Option<u64>,
        release: Option<ReleaseGuard>,
    },
    /// 台本が当てた物を全部消す（出し直しの印）。
    Reset { stamp: CueStamp, batch: Option<u64> },
}

pub struct ScriptMotionSink { /* 線の送り口・印の送り口・組の番号の数え手・流れ・解きの送り口・先渡しの範囲 */ }
impl ScriptMotionSink {
    pub fn new(tx: Sender<ScriptMotionCue>, marks: BatchMarkSender) -> Self;
}
```

合図 1 つの扱い:

1. 開いている組の `at` と違えば、閉じを送る。
2. 組が開いておらず、開く時（「同じ時刻の組」）に当たれば、新しい番号で開きを送る。番号は、全部の複製が分け合う数え手から取る。印を送れなければ（seriko の受け箱が閉じている）、`warn!`（`script_motion_batch_mark_failed`）を残し、その組の命令は `batch: None` で送る。
3. 3 つの命令でなければ戻る。
4. `holds_for_release` が真なら、`ReleaseGuard::new(ReleaseHandle::new(flow, line), cue.fire_time)` を作る。命令が読めたかどうかに関わらず作る。区切りと札を 1 対 1 にするためである。
5. `read_script_motion_order` が `None` なら、`warn!`（`script_motion_ignored`）を 1 行残して戻る。札は落ちて、発火時刻で解ける。
6. 読めたら、`ScriptMotionCue::Order` を送り、次のフレームを起こす。送れなければ、戻ってきた項目ごと札が落ちる。

- `BootCueSink` を自分で実装する。複製は、流れを空にし、先渡しの範囲と組を持たずに始める。`begin_talk`・`begin_flow`・`bind_release_line` は `MoveCueSink` と同じに受ける。
- 流れか解きの送り口が無いときは、札を作れない。`warn!`（`script_motion_release_unwired`）を残す。起きるのは結線の誤りだけなので、本番の結線で札が付くことをテストで固定する。
- 受け口の列では、`ScopeCueSink` の次、seriko の受け口より前に置く。主のトーク用の列と流れ用の列の両方に入れる。
- 相手が `balloon` の命令も送る。「まだ使えない」と記録するのは UI の側である。

#### 印の通り道

```rust
// areka-seriko: actor_sink.rs
/// 表示の線に、同じ時刻の組の印を並べる送り口。合図と同じ列へ入れる。
#[derive(Clone)]
pub struct BatchMarkSender { /* seriko の受け箱の送り口 */ }
impl BatchMarkSender {
    pub fn open(&self, batch: u64) -> bool;
    pub fn close(&self, batch: u64) -> bool;
}
impl SerikoSink { pub fn batch_marks(&self) -> BatchMarkSender; }
```

- seriko は、`SerikoMsg::Batch { batch, close }` を受けたら、トークの合図と同じ出し口で `DisplayCommand::BatchOpen { batch }` か `BatchClose { batch }` を出す。状態は変えない。
- `PresentBridge` は、同じ番号の `PresentCommand::BatchOpen`／`BatchClose` に写して、トークの列へ送る。
- `EmoPresenter::apply` は、2 つの印で何もしない。印は取り出しの相が読む。
- 取り出しの畳み（同じ対象へ続く `ShowSurface` を最後の 1 件にする）は、印を区切りとして扱う。今の「`ShowSurface` 以外は区切り」の決まりのままである。組の中の `\s[5]…\s[6]` は、間に面の指令しか無いので今と同じに畳まれる。

#### BatchHold（`frame/script_motion_batch.rs`）

```rust
/// 組がそろうまで表示の指令を止めてよい長さ。
pub(super) const BATCH_HOLD_LIMIT: TimeSpan = TimeSpan::from_millis(500);

#[derive(Default)]
pub(super) struct BatchHold { /* 溜めた指令・最初に溜めた時刻・閉じた組・上限で開いた組 */ }
impl BatchHold {
    /// 溜めた指令を `received` の頭へ戻す。
    pub(super) fn restore(&mut self, received: &mut Vec<PresentCommand>);
    /// 閉じの届いていない開きから後ろを溜め、`received` に当てる分だけを残す。溜めている間に
    /// 次に起きる時刻を返す。
    pub(super) fn split(&mut self, received: &mut Vec<PresentCommand>, now: Option<TimePoint>) -> Option<TimePoint>;
    /// 閉じていない組を待っている命令が在ると知らせる。上限の時計を、まだ無ければ始める。
    pub(super) fn note_waiting(&mut self, batch: u64, now: TimePoint);
    /// 閉じを当てた（か、上限で開いた）組か。
    pub(super) fn is_closed(&self, batch: u64) -> bool;
    /// その組の命令を当て終えた。
    pub(super) fn forget(&mut self, batch: u64);
}
```

- `split` は、`received` を頭から 1 度見る。開きの後ろに同じ番号の閉じが在れば通す。無ければ、そこから後ろを溜める。
- 上限を過ぎていたら、その組を「上限で開いた組」に移して通し、次の開きから見直す。
- 閉じた組の番号は、控えがその組の命令を当て終えるまで持つ。命令の無い組（区切りで先に閉じた、面だけの組）の番号は、同じフレームの控えが消す。GPU の装着の後に遅れて読んだ印も同じに消える。
- 溜めた指令の入れ物は、今の取り出しの入れ物と同じに、トークの山の後で待機の大きさへ戻す。
- 出直しの控え（`element-keyframe-motion` の `DrainFold::reappeared`）は、当てる分だけを数える。

#### Desk（`frame/script_motion_desk.rs`）

```rust
pub(super) struct ScriptMotionDesk { /* 届いた命令の列・預かり・流れの表・待ちの表・変化の番号・使い回す入れ物 */ }

impl ScriptMotionDesk {
    /// 線・列・預かり・待ち・閉じた組の控え・台本の層のどれも空か。確保しない。
    pub(super) fn is_idle(&self, rx: &Receiver<ScriptMotionCue>, hold: &BatchHold, motions: &ShellMotions) -> bool;
    /// 相の頭で 1 回呼ぶ。届いた命令を当て、終わった変化の待ちを解き、次に起きる時刻を返す。
    pub(super) fn run(&mut self, ctx: DeskContext<'_>) -> Option<TimePoint>;
    /// `hit` が真の流れの、終わりのある変化を終わりの姿へ飛ばす。
    pub(crate) fn conclude(&mut self, motions: &mut ShellMotions, hit: impl Fn(FlowId) -> bool, at: TimePoint) -> usize;
    /// 実行系だけを降ろした後に呼ぶ。変化の流れの印を外し、待ちの札を落とす。変化は続く。
    pub(crate) fn forget_stopped_flows(&mut self);
}
```

`run` の順:

1. 線の項目を、届いた順に列へ移す。初めて見た時刻を付ける。
2. フレームの時刻が無ければ、列の命令を全部捨てて `warn!`（`script_motion_no_frame_time`）を残す。札は落ちて解ける。
3. 列の頭から、当てられる項目を順に取り出す。装着の前は、どれも取り出さない。装着の後に当てられるのは、組が無い・`BatchHold::is_closed` が真（閉じたか、上限で開いた）のどちらかである。組が閉じていない命令は、`BatchHold::note_waiting(batch, now)` で上限の時計に載せる。頭の項目が当てられなければ、後ろも待つ（線の順を保つ）。
4. 取り出した命令のスコープが作成待ちなら、預かりへ移す（2.6）。作成待ちが解けたスコープの預かりは、対象が在れば順に当て、無ければ `warn!` を残して捨てる。
5. 命令を当てる前に、そのスコープの台帳を今の `Arc<ShellKeyframes>` に合わせる（下の「台帳の作り直し」）。その後で、命令を `ShellMotions::script_apply` へ渡す。時刻は `stamp.fire_time` である。`Reset` は `script_clear(None, …)` を呼ぶ。
6. 結果を待ちと流れの表に写す（下）。命令の `notes` と結果の `notes` を合わせ、1 つでも在れば `warn!`（`script_motion_ignored`）を 1 行だけ残す。スコープ・書かれた綴り・理由の並びを載せる（14.1）。
7. 可視性の相から預かった中断が在れば、そのトークの変化を `conclude` で飛ばす。命令を当てた後に行うので、同じフレームに届いた命令の変化にも当たる。
8. `script_settle` を呼び、終わった変化を待ちの表へ渡す。
9. 待ちの終わりと、見えているスコープの片付けの時刻のうち、一番早い物を返す。

**流れの表**: 始めた変化ごとに、命令の `stamp.flow` を覚える（10.1）。置き換えで生まれた変化は、置き換えた命令の流れになる（10.6）。変化が終われば行を消す。

**待ちの表**: 札を持つ命令ごとに、「待っている変化の番号の並び」と「終わった物の中で一番遅い時刻」を持つ。

| 起きた事 | 扱い |
|---|---|
| 命令が、終わりのある変化を 1 つも始めなかった | 発火時刻で解く（9.5）。相手が見えない・名前が無い・値が読めない・`--time` の無い `stop` と `transition`・止める物が無い、のどれでも同じ |
| 終わらない動きに `--wait` | 待つ並びに入れず、`EndlessNotAwaited` を記録する。回数の決まった動きも在れば、それだけを待つ（9.4） |
| 変化が自然に終わった | 並びから外し、終わりの時刻を控える。空になったら、一番遅い終わりの時刻で解く（9.1・9.3） |
| 変化が置き換えられた（始め直し・`stop`・次の `transition`） | 置き換えた命令の発火時刻を終わりとして、同じに扱う（9.6） |
| 変化が飛ばされた | 飛ばした時刻を終わりとして、同じに扱う（10.3） |
| シェルが替わった・読み直された・スコープが消えた・全部を消した | 台帳が返す `EndedChange` を同じに扱う。時刻はその時である（9.7・8.7） |

待ちが始まった時・解けた時・変化を飛ばした時に、`debug!`（`script_motion_wait_began`・`script_motion_wait_released`・`script_motion_concluded`）を残す。スコープ・相手・名前・理由を載せる（14.5）。

**中断**: 可視性の相は、中断したトークの番号を、時間つきの窓と同じ所からこの控えにも渡す。キーフレームの相の頭が、`conclude(|flow| flow == FlowId::Main(talk), now)` を呼ぶ（10.5）。パラレルの流れの変化には当たらない（11.3）。次のトークに置き換わっただけでは、この道を通らない（4.8）。

**相手 `balloon`**: `script_apply` が `TargetNotYetUsable` を返す。記録の理由は、書き間違い（`NotVisible`）と別の綴りにする（2.9）。

#### 相（`frame/keyframe_motion.rs`）

`element-keyframe-motion` の相に、次を足す。

1. 関数の頭で、`desk.is_idle(…)` が真なら、今の相の続きへそのまま進む。偽なら `desk.run(…)` を呼ぶ。今の「装着の前か、フレームの時刻が無ければ戻る」は、その後ろに置く。
2. スコープを選ぶ条件 `has_motion` を、`has_motion || script_active` にする。
3. 起床は、今の `next` と、`run` が返した時刻の早い方で預ける。待ちの終わりは、`Covered` と `Gone` のスコープでも預ける（9.8）。
4. `sync_scope` と `retain_scopes` が返した `EndedChange` を、控えへ渡す。

#### 表と診断

- 受け手の表に `("keyframe", Some("start"))`・`("keyframe", Some("stop"))`・`("transition", None)` を、担当 `ScriptMotionSink` で足す。`\![keyframe,foo]` は担当が無く、`unknown_command` になる（14.4・14.8）。
- `ConsumerLedger::consumer_of` は、名前が `CASELESS_SELECTOR_NAMES`（`keyframe` だけ）に在るとき、選別子を小文字にして引く（1.6）。
- `command_faults` に腕を足す。`read_script_motion_order` の答えを、次のとおり `ArgFaults` へ写す。

| 読み手の答え | 誤り | 種類 |
|---|---|---|
| `None`（名前が無い・ターゲットか値が無いか読めない） | 断り | `unreadable_argument` |
| `OptionUnreadable` | 置き換え | `unreadable_argument` |
| `OptionUnknown`・`OptionRepeated`・`EmptyName` | 一部を読まない | `unreadable_argument` |
| 相手が `balloon` | 未対応 | `ignored` |

- 定義の名前と相手の名前は診ない（14.9）。厳しい検査を付けた再生も、同じ関数の答えを記録する（14.8）。
- 影響の段は、`\![set,alpha]` と同じ段（低）に 3 行を足す。

## Data Models

### 見分けと寿命

| 物 | 鍵 | 生まれる時 | 消える時 |
|---|---|---|---|
| 組 | 番号（席の中で 1 つずつ増える `u64`） | 受け口が開きを送る時 | 閉じを当て、その組の命令を当て終えた時 |
| 命令 | 線の順 | 受け口が送る時 | 当てた時・捨てた時 |
| 相手の入れ物 | スコープと `SubjectKey` | 最初の命令が状態を残した時 | 状態が空になった時・台帳の作り直し |
| 台本の動き | 相手と定義の名前 | `start` | `stop`・自然な終わり・全部を消す口・台帳の作り直し |
| 終わりのある変化 | `ChangeId`（席の中で 1 つずつ増える） | 回数の決まった動き・長さの在る行き先・戻しが始まる時 | 終わった時・置き換えられた時・飛ばされた時 |
| 待ち | 札 1 枚 | `holds_for_release` が真の合図 | 解いた時（1 回だけ） |

番号で引く表は、使われた番号だけを持つ並びにする。上限は置かない。

### 守る決まり

- 区切り 1 つに札 1 枚。札を作るのは `holds_for_release` が真の合図だけで、作る所は受け口の 1 か所である。
- 命令は、線に入れた順に当てる。組が閉じていない命令が頭に在る間は、後ろも当てない。
- 表示の線の指令は、届いた順に当てる。溜めている間は、何も追い越さない。
- `areka-emo-compose` の台本の層は、時計を読まない。時刻は引数で受ける。

## Error Handling

### Error Strategy

間違えた所だけを使わず、残りを働かせ、命令 1 回につき 1 行の警告を残す。台詞は止めない。メッセージボックスもイベントも使わない（14.6）。

### Error Categories and Responses

| 起きること | 扱い | 記録 |
|---|---|---|
| 命令の全体を読めない（14.4・6.10） | 何もしない。札は発火時刻で解ける | 受け口が `warn!`（`script_motion_ignored`） |
| オプション・名前の一部を使わない（14.2・14.3・3.7） | 使える部分を働かせる | UI が `warn!`（`script_motion_ignored`）を 1 行 |
| 相手の名前が見えていない（2.7） | 何もしない。待たない | 同上（理由 `not_visible`） |
| 相手が `balloon`（2.9） | 何もしない。待たない | 同上（理由 `not_yet_usable`） |
| 引き継いだ先が値を受けない（8.5） | その相手に当てず、時計は進める | 相手と名前につき 1 度 `warn!` |
| 余白が上限を越える（12.3） | 上限まで広げ、動きと待ちは続ける | 今ある `warn!` |
| 組が 500 ミリ秒閉じない | 溜めた指令と命令を当てる | `warn!`（`script_motion_batch_timeout`） |
| フレームの時刻が無い | 命令を捨てる。札は落ちて解ける | `warn!`（`script_motion_no_frame_time`） |
| 線の受信端が消えている | 項目ごと札が落ちる | `warn!`（`script_motion_send_failed`） |

### 台本が固まりうる道

| # | 道 | 守り | テスト |
|---|---|---|---|
| 1 | 命令が何も始めなかった | 待ちの表が、始めた変化が空なら発火時刻で解く | `wait_releases_at_fire_time_when_nothing_started`（相手が見えない・名前が無い・値が読めない・`--time` 無し・止める物が無いの 5 つ） |
| 2 | 命令を読めず、線へ送らなかった | 札は読む前に作り、送らなければ落ちる | `unreadable_waiting_command_still_releases` |
| 3 | UI の受信端が先に消えた | 送れなかった項目ごと札が落ちる | `send_failure_drops_the_guard` |
| 4 | 窓が隠れている・最小化・`\s[-1]`・相手の名前が今の表情に無い | 待ちの終わりを、見え方と別に起床へ預ける。待っている変化だけを刻む | `wait_ends_while_covered`・`wait_ends_while_gone`・`wait_ends_while_subject_absent` |
| 5 | GPU の装着の前 | 命令は控えの列で装着を待ち、装着したフレームで面の後に当てる。待ちを解く処理は装着の判定より前に回る。席が消えれば札が落ちる | `orders_wait_for_attach_then_apply_after_surfaces`・`seat_dropped_before_attach_releases` |
| 6 | フレームの時刻が無い | 命令を捨てて札を落とす | `orders_drop_without_frame_time` |
| 7 | シェルが動きを 1 つも持たない | 相の抜ける条件に台本の層を足す。控えは `has_motion` より前に回る | `wait_on_shell_without_keyframes` |
| 8 | 作成待ちのスコープの窓が作られなかった | 預かりを捨て、札を落とす | `parked_orders_drop_with_failed_scope` |
| 9 | シェルの切り替え・読み直し・スコープの消滅 | 台帳が残りの変化を `EndedChange` で返す | `shell_replace_releases_waits`・`scope_removal_releases_waits` |
| 10 | 結線の無い起動 | `UnheldReleaseSink` が `holds_for_release` で札を作って落とす | `unheld_sink_releases_script_motion_wait` |
| 11 | 組の閉じが届かない（seriko のスレッドが止まった） | 組ごとの 1 つの時計が 500 ミリ秒で開き、溜めた指令と命令を同じフレームで当てる。開きさえ届かなくても、命令を見た時から数える | `order_applies_after_batch_timeout`・`timeout_applies_surfaces_and_orders_together` |
| 12 | 終わらない動きに `--wait` | 待つ並びに入れない | `endless_motion_is_not_awaited` |
| 13 | 待っている変化の置き換え | 置き換えた時刻で終わりとする | `restart_stop_and_next_goal_release_the_wait` |
| 14 | 無作為の間で、終わりが先に決まらない | `KeyframeEnd::Undecided` の周回の終わりに起床し、決まった終わりで解く | `random_gap_wait_releases_at_the_real_end` |
| 15 | 刻みが終わりを飛び越えた | dola が終わった時刻を控える | `sparse_tick_reports_the_exact_end` |
| 16 | 実行系だけを降ろした | 流れの印を外し、札を落とす。新しい流れは解かれない | `forgotten_flows_do_not_release_new_talk` |
| 17 | 利用者の中断 | 変化を飛ばし、札を解く。台本はもう無いので、解きは捨てられる | `user_break_concludes_main_changes_only` |
| 18 | 受け口が seriko より後ろに登録された | 並びをテストで固定する | `script_motion_sink_precedes_seriko` |
| 19 | 区切りと札の数が合わない | 組み立てが区切りを置く命令と、受け口が札を作る合図が一致することを固定する | `barrier_and_guard_agree` |
| 20 | 回数を大きく書いた動き | 書いたとおり待つ。上限は置かない（挨拶の台本は今の 30 秒の期限に任せる。9.10） | `long_count_waits_until_its_end` |

## Testing Strategy

時刻・乱数の種・1em は外から渡す。テストは、実装と同じ場所の兄弟ファイルに置く。名前に仕様名・要件の番号・タスクの番号を入れない。

**dola**
- `caught_up`: 合図を配った刻みの後に 1 回だけ届き、配らなかった刻みでは届かない。区切りで止まった時・末尾に着いた時にも届く。包みの受け口（`StrictTap`・`ScopeGate`）を通る（2.5）。
- `keyframe_end`: 回数 1・固定の間・無作為の間・終わらない動き・飛び越えた刻みの 5 つで、答えと実際の終わりが一致する（9.3）。

**読み手**（`script_motion_order_tests`）
- 要件 1.1〜1.9 の表、14.2〜14.4 の読み方、`"…"` で包んだ形、`--transform-origin` の 2 つの値、`@` の付いた数と省いた 2 つ目（1, 6.4, 14）。
- `script_motion_waits` と読み手の `wait` が、見本の命令の全部で一致する（9.12）。

**台本の層**（`areka-emo-compose`）
- `script_motion_pick_tests`: 固有名・アニメーションの名前・同じ名前が 2 つ・部品の中・透過度 0%。定義の 3 つの順と「在った定義が使えなければ進まない」。シェル全体の `written_by`（2.1〜2.4, 3.1〜3.5）。
- `script_motion_goal_tests`: 今の値から向かう・`default`・`@`・途中の向かい直し・横だけの命令・切り抜きの 4 辺・長さ 0・行き過ぎ（6.1〜6.7, 6.11）。
- `script_motion_tests`: 始め直しと重ねる順、シェルの側の同じ名前を隠して戻す、名前の有無の `stop`、戻し、止めたまま、分け合う動きの出し入れ、台本の中心（4, 5, 7）。
- `script_motion_carry_tests`: 表情をまたぐ引き継ぎ、見えない間の時計、受けられない先の 1 度だけの記録、台帳の作り直しで返る変化、飛ばした後の値、全部を消す口、余白が広がる時と広がらない時（8, 10.2, 10.4, 12）。
- `layer_tests` に、行き先 → シェルの側 → 台本の順で答えが変わる組を足す（6.8, 4.3）。

**受け口**（`script_motion_cue_tests`）
- 台本を再生して、seriko の受け箱と命令の線に並ぶ物を見る。`\s[5]\![keyframe,…]`・`\![keyframe,…]\s[5]`・`\s[5]\x\![keyframe,…]`・`\s[5]\_w[10]\![keyframe,…]`・`\p[1]` をまたぐ並び・`--wait` の後ろの `\s`・パラレルの区間（2.5, 11.1）。
- 3 つの命令の無い台本では、印を 1 つも送らず、確保もしない（13.1）。

**組と控え**（`areka-runtime`）
- `script_motion_batch_tests`: 開きだけ・閉じまで・1,024 件を越える組・2 つの組・上限・フレームの時刻が無い世界・差し替えの合図を挟む並び（2.5, 15.3）。
- `script_motion_desk_tests`: 待ちの表の 6 つの行、流れの表の付け替え、飛ばす口、作成待ちの預かり、実行系だけを降ろした後（9, 10, 11）。
- `frame_script_motion_tests`: 表示の線と命令の線へ、項目を 1 件ずつ分けて入れ、間にフレームを回す。⑴ 開きと面 → フレーム → 命令 → フレーム → 閉じ。⑵ 命令 → フレーム → 開き・面・閉じ。⑶ 全部が 1 フレーム。⑷ 命令の後ろの `\s`。⑸ 初めて出るスコープ。どの並びでも、新しい面を当てたフレームの `Looks` に動きの値が入っていて、それより前のフレームでは面も値も変わらない（2.5, 2.6, 15.3）。
- `frame_script_motion_wait_tests`: 上の「台本が固まりうる道」の 1〜17 を 1 つずつ起こし、台本が最後まで進むことと、解きが 1 回だけ線に入ることを確かめる。待たない条件（`--wait` 無し）も 1 つずつ起こす（9, 15.2）。
- 飛ばす確かめは、`conclude` に流れを渡して行う。先へ進める操作は使わない（10, 15.4）。
- `frame_script_motion_quiet_tests`: 3 つの命令を使わない台本とシェルで、起床・描き直し・確保の回数と画素が、この設計の前と同じ。台本の動きが全部終わった後の画素が、当てる前と同じ（13.1〜13.3, 15.5）。

**描画**（`areka-emo-present`、WARP）
- `element-keyframe-motion` の `motion_warp_tests` に、台本の動きと行き先の値を当てた途中の画素と、`compose_last_shown` が同じ絵を返す確かめを足す。クリックの当たりは、同じ `Look` を読む今の道で決まる（13.3, 13.4）。

**表と診断**
- `consumer_ledger_tests`: 3 行、`\![keyframe,START,…]`、`\![keyframe,foo]`。
- `check_script_judge_tests.rs`: 正しい命令は 0 件、誤りの 4 つの種類、無い名前は 0 件（14.7〜14.9）。

**実機**（`verification/README.md` に結果を書く。行えない項目は「確かめていない」と書き、合格として扱わない）
- 要件 15.6 の ⑴〜⑹。検体はワークツリーの `target\` の下に置く。窓を出すテストは `gui_` で始めて `#[ignore]` を付け、排他で 1 本ずつ走らせる。

## Windows で測る値

S1 と S2 は、組の印を通す最小の道ができた時点で、最初に測る。

| # | 測ること | 仮の答え | 合格の線 | 外れたら直す所 |
|---|---|---|---|---|
| S1 | 開きを読んでから閉じを読むまでに、溜めたフレームの数（60・120 Hz） | ほとんどの組は 0 で、最大 1 | 2 フレームより長く溜める組が無い | `PresentBridge` が、開きから閉じまでを seriko のスレッドの側で溜め、閉じで続けて送る。直すのは `adapter.rs` だけで、UI の溜めは守りとして残す |
| S2 | 窓が全部隠れている間と最小化の間に、`wake_at` で相が回るか | 回る（バルーンの時間切れと同じ仕組み） | 隠した 2 秒の `--wait` が、2 秒から 1 フレームの間に解ける | wintf の tick の門の直しが要る。範囲が wintf に広がるので、直す前に開発者へ報告する |
| S3 | 見えている間に余白を広げた瞬間（キーフレームの無いシェルの最初の `hop`） | 1 コマずれることが、10 回に 1 回ほど在る | 記録するだけ（決め 5 で受け入れている） | — |
| S4 | 命令から、動きが最初に見えるフレームまでの遅れ | 再生の刻み（50 ミリ秒）と 1 フレームの和より短い | 記録するだけ。最初のフレームが 0% より進んでいてよい（決め 13） | — |
| S5 | `transition` を 50 ミリ秒おきに 100 回続けたときの、余白の見積もり直しの回数 | 範囲が広がった回だけ | 範囲が変わらない命令で 0 回 | `ScriptSpans` の比べ方 |

## Performance

- 3 つの命令を使わないゴースト: 受け口は、先渡しで合図の名前を 1 度見るだけで、確保しない。相の頭は、空の線の読みと真偽の読みで戻る。取り出しの相は、印を探す走査を、もう回している列の上で行う。
- 台本の層が在って値が変わらない間: 相は時刻を比べて、預け直すだけで戻る（13.2）。
- 命令 1 つ: 名前の数だけ表を引き、動きを作る。余白は、値の範囲が広がったときだけ見積もり直す。
- 隠れている間の待ち: 待っている変化の終わりか周回の終わりにだけ起き、その変化だけを刻む。

## 文書

実装のときに、次を直す（要件 16）。

**`doc/keyframe-grammar.md`**

- 5 章「台本」に足す: 同じ時刻に並んだ `\s`・着せ替えと命令は、全部を当てた後の絵から相手を探す。命令の後ろに書いた `\s` も数える（決め 11）。同じ名前の相手が 2 つ見えていれば、最初の 1 つだけに当てる（決め 7）。動きの始まりは、台本が命令に着いた時刻である（決め 13）。`--wait` は、命令が何も始めなければ待たない（決め 16）。終わらない動きと並べたときは、回数の決まった動きだけを待つ（決め 9）。待っている変化が置き換えられたら、その時に解ける（決め 10）。隠れたキャラクターの扱い（決め 2）。
- 5 章「借りたサーフェス」に足す: 台本から当てる名前を引く順（決め 4）。
- 5 章「台本から行き先だけを書く」に足す: 倍率と透過度の `@` は足す（決め 15）。台本の `--transform-origin` が効く間（決め 12）。
- 6 章の表に足す: シェルの側と同じ名前の `start`（決め 8）、始め直した動きの重ねる順（決め 17）、出し直しの印（決め 18）、SHIORI だけの読み直し（決め 19）、台本の動きの余白（決め 5）。
- 7 章の「相手の名前が見えていない → 何もしない」に、残っている台本の動きの `stop` と、行き先の値の `default` は働く、と足す（決め 6）。

**`doc/compat-architecture.md` §8**: 「キーフレームの動き」の節に、3 つの命令が使えること、上の決め、まだ使えない相手（`balloon`）と値（シェル全体の `rotate`・`skew`・`clipping`、`image`）、挨拶の台本の待ちは 30 秒の期限で切れること（決め 20）、隠れたときの待ちが `\![anim,…]` と違うこと、同じ時刻の組を 500 ミリ秒まで待つことを載せる。「知らない命令のまま」の記述を除く。

**`doc/parallel-script.md`**: 流れで効くタグの表に 3 つの命令を足す。`--wait` はその流れだけを待たせる。

**`doc/ssp-mcp/areka-tools.md`・`doc/impact-tiers.md`**: 3 つの命令の診断の 4 行と、段を足す。

## 前提が変わったら直す所

`element-keyframe-motion` の実装で、次の名前か形がこの設計と変わったら、右の所を直す。

| 頼る物（同 spec の設計） | 使い方 | 変わったら直す所 |
|---|---|---|
| `ShellMotions`・`MotionInput`・`MotionOutput`・`Presence`・`retain_scopes`・`margin`・`advance` | スコープの台帳に台本の層を足す。作り直しを `sync_scope` に切り出し、それと `retain_scopes` に `EndedChange` の入れ物を足す | `script_motion.rs`・`ledger.rs` に足す所 |
| 台帳を作り直す条件（別の `Arc<ShellKeyframes>`） | 台本の層を消す時（8.6） | 消す所を、同 spec が台帳を捨てる所に合わせる |
| `Playback::{start, tick, sample, next_change}`・`Sampled` | 台本の動きの再生と、戻しの控え | `Playback` に足す 3 つの口 |
| 動き 1 つに `DolaRuntime` を 1〜2 個持つ形 | `keyframe_end`・`conclude_tagged` を実行系ごとに呼ぶ | 実行系を分け合う形になったら、印で選ぶ |
| `Layers::{new, put, look}`・`Basis`・`stack` | 行き先の層を先に置く | `put_goal` |
| `PictureFacts`・`Place`・`applied_at`・`center_of`・`TargetKind`・`accepts` | 相手を選ぶ・種類を見る・中心を替える | `script_motion_pick.rs` |
| `shell_margin`・`span.rs` の範囲の重ね方 | 台本の範囲を足す | `ScriptSpans` を渡す所 |
| `MotionSubject`・`KeyframeMotionPhase`・`run_keyframe_motion_phase`・`arm_wake_at` | 相の頭に控えを置く | `keyframe_motion.rs` に足す 4 つ |
| `drain_fold.rs` へ畳みを移すこと | `drain_resnap.rs` の行数 | 移っていなければ、この設計の最初の実装で移す |
| W1 の結果（値が変わるたびに面を描き直す作り） | 台本の層も `set_target_looks` を通る | 同 spec が合成器で動かす道へ変えたら、台本の層の渡し方を設計し直す |

`anim-script-control` の `ReleaseGuard`・`holds_for_release`・`UnheldReleaseSink` と、`check-script-arg-checks` の `ArgFaults`・`command_faults` は、着地していれば使い、いなければ相手の設計の形で作る。形を変える必要が出たら、相手の設計の文書も直す。

## 危険

- **前提のコードが無い**: 土台の `element-keyframe-motion` は設計だけである。台帳と再生の形が変わると、`motion/` に足す所の全部を引き直す。
- **表示の線を止める**: `BatchHold` は、組がそろうまで席の表示の指令を全部止める。閉じが遅れると、その間は面もバルーンの面も替わらない。S1 を最初に測る。
- **再生の道に手を入れる**: `caught_up` は、全部の台本の再生で呼ばれる。配る所を誤ると、組が閉じない（上限の 500 ミリ秒で開く）。合図を配る全部の口の後で届くことを、dola と `areka-sakura` のテストで固定する。
- **受け口の並び**: `ScriptMotionSink` が seriko より後ろに在ると、開きの印が面の指令の後ろに並び、割れて見える道が残る。

## 未決の問い

設計の話し合いで決める。本文は、それぞれの「仮」で書いた。

| # | 問い | 仮 | ほかの案と、作者・利用者に見える違い | 根拠 |
|---|---|---|---|---|
| 1 | 組がそろうのを待つ間、ほかのスコープの面や差し替えも止めてよいか。上限は 500 ミリ秒でよいか | 全部を止める。上限は 500 ミリ秒 | スコープごとに止める: ほかのキャラクターの表情は遅れないが、差し替えの合図との順が崩れうる。上限を短くする: 遅い PC で、絵と動きが割れて見える回数が増える | `frame/drain_resnap.rs:159-203`・`talk-fast-forward` の `HOLD_LIMIT` |
| 2 | 台本の動きの余白を、どの範囲で見積もるか | その名前の相手が在る全部のサーフェスで見積もる | 今見えている絵だけで見積もる: 窓は狭く済むが、表情が替わるたびに広げ直し、そのたびに 1 コマずれうる | 要件 12.1・12.2、`research.md` 3.3 |
| 3 | 合成シェルで、違うシェルの同じ名前の定義が 1 つの相手に当たっているとき、`stop 名前` と `start 名前` はどちらに効くか | 名前の綴りで決め、両方を止める・隠す | 相手の行を書いたシェルの定義だけに効かせる: 自前で足した同じ名前の動きは、台本から止められなくなる | 文法 5 章「借りたサーフェス」、`keyframe/fold.rs:93` |
| 4 | `--time` つきの `stop` で、戻している間の値 | 止めた時の値のまま、当て具合だけを下げる。分け合う動きでも同じ | 動きを続けながら薄める: 揺れが止まらずに小さくなっていく。分け合う動きではこの形も作れるが、ほかの動きと見え方が分かれる | 要件 5.2・7.2 |
| 5 | 変化の途中の `@`（`@30deg` を 200 ミリ秒おきに 2 回） | その時の値に足す（2 回目の行き先は、途中の角度 + 30 度） | 前の行き先に足す（60 度）: 続けて書いたときの合計が読みやすいが、文法の「今の値からの差」と違う | 文法 5 章、要件 6.4・6.6 |
| 6 | 2 つの値を取るターゲットで、2 つ目を省いた `@`（`\![transition,腕,translate,@10]`） | 文法 3 章のとおり、`translate` と `skew` の 2 つ目は 0（差ではない）、`scaling` は 1 つ目と同じ（差） | 省いた軸は変えない: 横だけ動かす書き方になる。その用途には `translate-x` が在る | 文法 3 章「2 値」 |
| 7 | 相手の語 `balloon` と、値を持つ `--wait=…` | `balloon` は大文字と小文字を区別しない。`--wait=1` は知らないオプションとして無視し、待たない | `Balloon` を固有名として探す: 見つからず「見えていない」と記録される。`--wait=1` を待つ印として読む: 文法に無い書き方を受けることになる | 要件 1.6・1.9 |
| 8 | 1 つの `--wait` の命令が動きを 2 つ始め、片方だけが置き換えられたとき | 残りの動きが終わるまで待つ | 1 つでも置き換えられたら、その時に全部を解く: 待ちが短くなる | 要件 9.6 |
| 9 | 装着の前に届いた `--wait` の命令（ゴーストの切り替えの直後の最初の台本） | 装着まで待ってから当てる。その間は字も出ていない | 500 ミリ秒で打ち切る: 動きを捨てて台本を進めるが、装着の前は字も出ないので、得る物が無い | 検証の重大 1 |
| 10 | 組をそろえる場所 | 今の本文は、UI が表示の線を溜める形（`BatchHold`） | seriko のスレッドの側で開きから閉じまでを束ね、1 通で送る: UI は半端な組を見ないので、表示の線を止める仕組みと上限が要らなくなる | 検証のその他 13・未決の問い 1 |
| 11 | `talk-fast-forward` の設計の文書に、この設計との継ぎ目（飛ばす合図と消す合図を命令の線に通す・待ちの種類）を書き足すか | 書き足す | 書き足さない: 同 spec の実装が、位置の線の `Conclude` で飛ばす形のまま進み、命令との順が割れる | 検証の重大 2 |

# Design Document: balloon-break-position

行番号は 2026-12-23 のブランチ（HEAD `e966dc7`）のソースで確かめた値である。行数・件数と部品の形は、2026-12-27 の `main`（`30f9eab82`）に合わせて直した（`design-validation.md` の「実装前の再検証」）。調べた経過と決めの理由は `research.md` にある。

設計は Linux の環境で書いた。Windows でのビルドとテストは実装の段で行い、実機でも確かめた（`research.md` の「実機での確かめ」）。SSP は 2026-12-27 に測り、結果を「Windows と SSP で測る値」に反映した。リポジトリの外に写しを作って試作し、`areka-sakura` のテストを Linux で動かした。結果は `research.md` 8.2 に書いた。

## Overview

**Purpose**: 話が止まった位置を `OnBalloonBreak` の Reference2 で渡し、ゴーストの作者が続きや言い直しの台詞を書けるようにする。

**Users**: 止められた後の台詞を書くゴーストの作者。

**Impact**: 空だった Reference2 に、台本の先頭からの文字数が入る。台本の再生と、イベントを送る場面は変わらない。

### Goals

- 要件の「中断位置の例」の 9 行を、時計と画面に頼らないテストで満たす。
- ふつうの台本でも strict の台本でも、同じ 1 つの計算で位置を求める。
- 話している間の手間は、命令 1 つにつき小さな控え 1 件だけにする。計算は止めたときに 1 回だけ行う。

### Non-Goals

- 止めた位置から再開する機能、位置をほかのイベントや MCP で使うこと。
- 画面の字と 1 字も違わない位置。字の時刻は最後の刻みで判断する（要件の「達した」）。

## Boundary Commitments

### This Spec Owns

- 中断位置の計算（`areka-sakura` の `break_position.rs`）と、その材料になる命令ごとの控え `ReachMark`。
- 本文の綴りと字の対応を返す関数 `text_char_ends`（`areka-parsers`）。
- `TalkDone::break_position` の意味と、Reference2・記録への写し。

### Out of Boundary

- 合図の並びと時刻、受け手への配り方、strict の記録。どれも変えない。
- `OnBalloonBreak` を送るかどうかの判断と、Reference0・Reference1。
- パラレルの流れの進み具合（着地済みの `parallel-visual-script` が持つ）。

### Allowed Dependencies

- 向きは今のまま: `areka-parsers`・`dola`・`areka-talk` → `areka-sakura` → `areka-ghost`、`areka-talk` → `areka-kanade` → `areka-ghost`。
- 字の時刻は `chunk_reveal_offsets`、字の切り方は `clusters` を使う。同じ式をもう 1 つ書かない。
- 外部のクレートと `Cargo.toml` は変えない。

### Revalidation Triggers

- 1 つの命令が作る項目の最初が、合図でなく区切りになるとき（`click-wait-tag` の `\x` など）。
- 長さ 0 の字を出す命令が増えるとき、文字の層が字の時刻の決め方を変えるとき。
- 主の台本の命令の一部が、主の合図の列に載らなくなるとき（`parallel-visual-script`）。
- 起点を動かす理由が、知らせの待ちの解除のほかに増えるとき。

## Architecture

### Existing Architecture Analysis

| 今の作り | 場所 | この設計での使い方 |
|---|---|---|
| `parse` は `parse_noted` の結果から位置を捨てるだけ | `areka-parsers/src/sakura/parse.rs:22-27` | ふつうの台本も `parse_noted` で読み、結果を持ち続ける |
| ふつうの台本・パラレルの 1 本・それぞれの strict の 4 つの入口が、同じ `scan` を通る | `areka-sakura/src/compile.rs` | 控えを `scan` に置くので、strict でも同じ値になる。控えるのは主の表の命令だけ |
| 最後の刻みの時刻は `Playback` が持ち、`TalkDriver::close` は `Playback::close_main` だけが呼ぶ | `areka-sakura/src/playback.rs` | 止めるときに、最後の刻みの時刻を `close` へ渡す |
| `CuePlayer` は残りの項目を順に取り出す。着いた区切りは残りから外れるが、解かれるまで再生は止まる | `dola/src/cue/schedule.rs:130`・`runtime.rs:220` | 止まっている区切りも「済んでいない」と数える口を足す |
| 知らせの待ちが解けると、起点が後ろへずれる | `runtime.rs:379` | 時刻は台本の時刻で持ち、比べるときに今の起点を引く |
| `\0`・`\1` は合図を作らない | `compile.rs:201-215` | 控えだけを作る |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Reads[parsers parse noted] --> Scan[sakura compile scan]
    Scan --> Sheet[cue sheet]
    Scan --> Marks[reach marks]
    Reads --> Trail[break trail]
    Marks --> Trail
    Sheet --> Player[dola cue player]
    Close[close order] --> Drive[sakura drive]
    Player --> Drive
    Trail --> Drive
    Drive --> Done[talk done with position]
    Hold[ghost dispatcher drop held] --> Done
    Done --> Kanade[kanade balloon events]
    Kanade --> Shiori[OnBalloonBreak Reference2]
```

**選んだ形**: ギャップ分析の案 C。位置の計算を純粋な関数として新しいファイルに置き、運ぶ道は今の型に欄を足す。受け手を増やさないので、再生の順と時刻は変わらない（要件 5.1）。

新しい技術は使わない。依存の追加も無い。

## File Structure Plan

### 新しいファイル

| ファイル | 責務 | 行数の見込み |
|---|---|---|
| `crates/areka-parsers/src/sakura/text_ends.rs` | `text_char_ends` | 40 |
| `crates/areka-parsers/src/sakura/text_ends_tests.rs` | 列の長さと終わりの突き合わせ | 50 |
| `crates/areka-sakura/src/break_position.rs` | `ReachMark`・`BreakTrail` と位置の計算 | 140 |
| `crates/areka-sakura/src/break_position_tests.rs` | 位置の表・区切り・戻らないこと・strict | 250 |

### 直すファイル（本番）

| ファイル | 今 → 見込み | 変更 |
|---|---|---|
| `crates/areka-parsers/src/sakura/mod.rs` | 58 → 61 | 宣言と再公開 |
| `crates/areka-parsers/src/sakura/decode.rs` | 508 → 508 | `decode_char_code` を `pub(super)` にする |
| `crates/dola/src/cue/runtime.rs` | 447 → 452 | `unfinished_items` |
| `crates/areka-talk/src/lib.rs` | 208 → 222 | `TalkDone::new` と欄 |
| `crates/areka-sakura/src/lib.rs` | 66 → 67 | 宣言 |
| `crates/areka-sakura/src/compile.rs` | 849 → 約 895 | 控え・`compile_reads` |
| `crates/areka-sakura/src/drive.rs` | 808 → 約 820 | 材料の保持、`close`、`send_done` |
| `crates/areka-sakura/src/playback.rs` | 数行 | `close_main` が最後の刻みの時刻を `close` へ渡す |
| `crates/areka-ghost/src/dispatcher.rs` | 735 → 約 730 | `on_drop_held` の位置と、`rebuild_playback` の `TalkDone::new` |
| `crates/areka-kanade/src/schedule/balloon_events.rs` | 350 → 363 | `Cause::Break`・`send` |
| `crates/areka-kanade/src/schedule/events.rs` | 810 → 約 815 | 引数 |

見込みは、試作で増えた行数を今の行数に足した概算である。

### 直すファイル（テスト）

| ファイル | 直すこと |
|---|---|
| `TalkDone` を組むテスト 43 ファイルと、`close.rs` の中のテスト | `TalkDone::new` へ替える。下の「移し替え」 |
| `areka-sakura/src/drive_choice_tests.rs:359`・`drive_carry_tests.rs:251`・`:309` | 中断の完了を丸ごと比べるので、位置を足す |
| `areka-kanade/src/schedule/events_balloon_tests.rs`・`events_tests.rs:500` | 引数と、位置つきの組 |
| `areka-kanade/src/schedule/balloon_events_done_tests.rs` | 位置つきの完了、位置の無い完了の警告、記録の欄 |
| `areka-ghost/src/dispatcher_hold_tests.rs` | 捨てた開始の完了が `Some(0)` |
| `crates/areka/src/runtime_tests/append_choice_tests.rs:187` | `""` → `"0"` |
| `crates/areka/src/runtime_tests/append_script_tests.rs` | 通しのテスト 2 本を足す |
| `crates/dola/tests/cue/runtime_test_release_barrier_tests.rs` | `unfinished_items` |

## System Flows

ダブルクリック → kanade が中断を受理 → dispatcher が自分のスレッドで `Playback::close_main` を呼ぶ → 主のトークの駆動が位置を求めて `TalkDone` に載せる → dispatcher がそのまま渡す → kanade が `OnBalloonBreak` を組む。順番は今と同じで、位置を求める 1 手だけが増える。

- 最初の刻みの前（`Armed`）と、dispatcher が開始を持ったまま捨てた場合は、計算せずに `0` を入れる（2.4）。
- 位置を求めてから `CuePlayer` を落とす。受け手を落とす順と、完了を送る順は変えない。

## Requirements Traceability

テストの番号は「Testing Strategy」の表を指す。

| Requirement | Summary | Components | Interfaces | テスト |
|---|---|---|---|---|
| 1.1 | 10 進で入れる | BreakEvent | `on_balloon_break` | K1・E1 |
| 1.2 | 最後に達した字の終わりまで | BreakTrail | `position` の手順 4〜6 | S1・S3 |
| 1.3 | UTF-16 の単位で数える | BreakTrail | 手順 7 | S1 |
| 1.4 | 組み合わせの字は全部数える | BreakTrail・TextEnds | 手順 6 | S1・P1 |
| 1.5 | Reference0 の中で数える | BreakTrail・BreakEvent | `StartTalk.script`・D-8 | K2・E1 |
| 1.6 | 追記は追記の先頭から | BreakTrail | トークごとに 1 つ | S1・E2 |
| 2.1 | 達したタグを含める | ReachMarks | 控えの表 | S1・S2 |
| 2.2 | 待ちの途中のタグを含める | ReachMarks | `items` は最初の合図まで | S1・S2 |
| 2.3 | `\e`・`\-` を含めない | ReachMarks | `scan` は `\e` で止まる | S1 |
| 2.4 | 進む前は `0` | DriveHook・DropHeld | `Some(0)` | S1・G1・E2 |
| 2.5 | 何も起きないタグは後で数える | ReachMarks | 控えを作らない | S1 |
| 2.6 | 始まったパラレルの区間は全部含める | ReachMarks | 控えの表の「区間が始まった」 | S1・S4 |
| 3.1 | `%名前` は 1 字目で全部 | BreakTrail | 手順 5 | S1 |
| 3.2 | `\_u`・`\_m` の綴りの全部 | TextEnds | `text_char_ends` | S1・P1 |
| 3.3 | `\\`・`\%` は 2 文字 | TextEnds | 同上 | S1・P1 |
| 3.4 | 空に置き換わる語はタグと同じ | BreakTrail | `word_glyphs = 0` | S1 |
| 4.1 | 記録に位置を含める | BreakEvent | `balloon_event_sent` の `position` | K1 |
| 4.2 | 分からなければ空と警告 | BreakEvent | `break_position_unknown` | K2 |
| 5.1 | 再生を変えない | ReachMarks・DriveHook | 合図の列に触らない | 既存のテスト |
| 5.2 | 場面とほかの Reference を変えない | BreakEvent | 引数を 1 つ足すだけ | 既存のテスト |
| 5.3 | strict でも同じ値 | ReachMarks | `scan` を共有する | S4 |
| 5.4 | strict の記録を変えない | DriveHook | `StrictTap` へ渡す値は同じ | 既存の strict のテスト |
| 6.1 | 例の表の決定論テスト | — | — | S1 |
| 6.2 | 通しと、分からないとき | — | — | E1・E2・K2 |
| 6.3 | 台帳と数の文書 | 「記録の更新」 | — | `ukadoc-survey` |
| 6.4 | §8 | 「記録の更新」 | — | 文書の見直し |

## Components and Interfaces

| Component | ファイル | Intent | Req | Contracts |
|---|---|---|---|---|
| TextEnds | `text_ends.rs`・`decode.rs`・`mod.rs` | 字ごとの綴りの終わり | 1.4, 3.2, 3.3 | Service |
| UnfinishedItems | `runtime.rs` | 済んでいない項目の数 | 2.1, 2.2 | State |
| ReachMarks | `compile.rs`・`break_position.rs` | 命令ごとの控え | 2.1〜2.6, 5.3 | State |
| BreakTrail | `break_position.rs`・`lib.rs` | 位置の計算 | 1.2〜1.6, 3.1, 3.4 | Service |
| DriveHook | `drive.rs` | 材料を持ち、止めたときに 1 回計算する | 2.4, 5.1, 5.4 | State |
| DonePosition | `areka-talk/src/lib.rs` | 完了の知らせの欄 | 1.1 | Event |
| DropHeld | `dispatcher.rs` | 始まらなかったトークの `0` | 2.4 | Event |
| BreakEvent | `balloon_events.rs`・`events.rs` | Reference2 と記録 | 1.1, 1.5, 4.1, 4.2, 5.2 | Event |

### TextEnds

```rust
/// 本文の命令（`Instruction::Text`）の綴りを読み直し、出る字（スカラー値）ごとに、
/// その字の綴りの終わりをバイトの位置で返す。
pub fn text_char_ends(spelling: &str) -> Vec<usize>;
```

- 事前条件: `spelling` は、`parse_noted` が返した `Text` の `span` で台本を切り出した物。
- 事後条件: 列の長さは `Text` の字の数と同じ。値は増えていき、最後の値は `spelling.len()`。
- 中身: `lex_spanned` で読み直す。文字のトークンは 1 字ずつ進み、`\` なら次の字と合わせて 1 字とする。`\_u`・`\_m` は今の `decode_char_code` に読ませる。サロゲートの組は 2 つのタグで 1 字になる。

### UnfinishedItems

```rust
/// まだ済んでいない項目の数（区切りも数える。止まっている区切りは、解かれるまで済んでいない）。
pub fn unfinished_items(&self) -> usize;   // CuePlayer
```

`schedule.remaining()` に、`current_barrier()` が在れば 1 を足す。止まっている区切りを数えないと、区切りの直後の `\0` が、待っている間に「達した」になる。

### ReachMarks

```rust
/// 命令 1 つに「達した」と言える条件。何も起きない命令には作らない。
pub(crate) struct ReachMark {
    pub read: usize,          // 命令の番号（`parse_noted` の列の添字）
    pub items: usize,         // 済んでいるはずの項目の数
    pub start: TimeSpan,      // 命令が始まる台本の時刻
    pub duration: TimeSpan,   // 命令が使う長さ
    pub scope: u32,           // 命令の字が出る話者（`scan` の `scope`。話者の切り替えなら替わった後）
    pub word_glyphs: usize,   // `%名前` が置き換わった字の数（ほかは 0）
}
// CompiledTalk に `pub(crate) marks: Vec<ReachMark>` を足す。
pub(crate) fn compile_reads(reads: &[Read], vars: &SystemVarSnapshot, carry: Option<&ChoiceCarry>) -> CompiledTalk;
```

`scan` は、命令の頭で `cues.len()`（`before`）と `offset` を覚え、腕を通った後で控えを作る。

| 命令 | 控え | `items` |
|---|---|---|
| 合図を作った | 作る | `before + 1`（最初の合図まで。後ろに続く区切りは含めない） |
| `\0`・`\1` | 作る | `before`（前の項目が全部済み、時刻も来たら達する） |
| 合図を作らなかった（`\*`・知らないタグ・出せない番号・開いていない `\_a` の閉じ・先頭でない `\C`） | 作らない（2.5）。知らない名前の `\![…]` は合図を作るので、作る | — |
| パラレルの区間が始まった（主の表に、区間を始める合図を置いた） | 区間に 1 件だけ作る（2.6）。`read` は閉じる印。`start` と `scope` は主の表の値、`duration` は 0 | 区間を始める合図まで（合図を置く前の主の表の `cues.len()` + 1） |
| `\e`・`\-` とその後ろ | 作らない（2.3） | — |

控えるのは、主の表に積む命令だけである。パラレルの 1 本（`parallel_script`）と、区間の中（`main` が `Some` の間）では作らない。パラレルの印と、流れで読み捨てた命令は `continue` で `match` を通らないので、控えは腕を通った後で作る。例外は区間の 1 件で、`close_section` が合図を置いた直後に作る。閉じる印が無い区間は、走査の後の `close_section` で作り、`read` は `\e` の直前の命令（`\e` が無ければ台本の最後の命令）とする。合図を置かなかった空の区間には作らない。

先頭の全消しを差し込む所で、全部の `items` に 1 を足す。追記の台本は全消しが無いので足さない。走査の後で補うアンカーの閉じと、選択肢の区切りは、命令に当たらないので控えない。

不変条件: `read` は増えていく。`items` と `start` は減らない。

### BreakTrail

```rust
/// 1 つのトークの中断位置を計算する材料。
pub(crate) struct BreakTrail { script: String, reads: Vec<Read>, marks: Vec<ReachMark>, items: usize }

impl BreakTrail {
    pub(crate) fn new(script: String, reads: Vec<Read>, marks: Vec<ReachMark>, items: usize) -> Self;
    pub(crate) fn script(&self) -> &str;
    /// 中断位置を UTF-16 の単位の数で返す。
    /// `unfinished` は済んでいない項目の数、`elapsed` は台本の時刻（最後の刻み − 今の起点）。
    pub(crate) fn position(&self, unfinished: usize, elapsed: TimeDelta) -> usize;
}
```

`items` は合図の表の項目の総数である（区切りを含む）。`elapsed` は、待ちが最後の刻みより後の時刻で解けた直後に負になりうるので、`TimeDelta` で受ける。

**手順**

1. 済んだ数 `done = items − unfinished` を求める。
2. 控えを頭から見て、`mark.items < done`、または `mark.items == done` かつ `mark.start ≤ elapsed` のものを「達した」とする。達した控えは列の頭に固まるので、二分探索で最後の 1 つを取る。無ければ `0` を返す。
3. その命令が出す字の数を求める。`Text` と `\q` の題は `clusters` で数え、`%名前` は `word_glyphs`、印（`\![*]`・`%*`）は 1、ほかは 0（パラレルの区間の 1 件も 0）。0 なら、その命令の `span` の終わりを位置とする。この数を返す `glyphs_of` は、`Instruction` の種類を `match` で全部並べ、`_` の腕を書かない。字を出す命令が増えたときに、組み立てが止まって気付ける。
4. `mark.items < done` なら、字は全部出ている。`span` の終わりを位置とする。等しいときは、前の字の時刻（下の決まり）と一緒に `chunk_reveal_offsets` へ渡し、`mark.start + 隔たり ≤ elapsed` の字を数える。
5. 出た字が 0 なら、1 つ前の控えの `span` の終わりを位置とする（無ければ `0`）。1 字以上なら、`Text` のほかは `span` の終わりを位置とする。
6. `Text` は、出た字が何個の Unicode の文字（スカラー値）でできているかを足し、`text_char_ends` の列でその個数目の終わりを引く。ここで数えるのは、字と綴りを対応させるためで、答えの単位ではない。
7. ここまでの位置はバイトで持つ。最後に `script[..位置].encode_utf16().count()` で UTF-16 の単位の数へ直す（要件 1.3）。

**前の字の時刻**: 達した命令より前の控えを頭からたどり、話者（控えの `scope`）ごとに最後の字の時刻を台本の時刻で持つ。話者の切り替えの控えから話者をたどり直すことはしない（切り替えの控えの作り方を変えても、この計算を壊さないため）。`\c` はその話者の分を消す。知らせの処理を待つ `\![move]`（`holds_for_release`）は、全部の話者の分を消す。

**戻らないこと**: 刻みが進む間、`done` は減らない。字の途中で数えるのは、最後に済んだ項目がその字の合図のときだけである。字の列は必ず塊の終わりまでに出そろうので、後ろの項目が済んでいれば全部出ている。よって位置は「達した命令の終わり」か「字の途中」の大きい方になり、前へ戻らない。待ちが最後の刻みより後の時刻で解けると `elapsed` は戻るが、`done` が 1 増えるので、区切りの前の命令は達したままになる。

**手でたどった例**（時刻は最初の刻みからのミリ秒）

| 台本と止めた時点 | 項目（済んだ数／総数） | 達した最後の命令 | 字の計算 | 位置 |
|---|---|---|---|---|
| `\s[2]あいうえお`・0 | 全消し・表情・文字（3／3） | 文字（`items` 3・時刻 0） | 0・50・… のうち 1 字。5 + 1 | **6** |
| `あ\w9い`・50〜499 | 全消し・文字・待ち・文字（3／4） | `\w9`（`items` 3・時刻 50） | 字なし。終わりまで | **4** |
| `\q[はい,OnYes]\1\e`・待ちの間 | 全消し・選択肢・区切り（2／3。区切りで止まっている） | `\1`（`items` 2・時刻 0） | 字なし。12 + 2 | **14** |
| `\![*]あい`・0 | 全消し・印・文字（3／3） | 文字。前の字は 0 | 「あ」は 50 なので 0 字。印の終わりへ | **5** |
| `\![*]あい`・50 | 同じ | 文字 | 50 で 1 字 | **6** |
| `𠮷野`・0／50 | 全消し・文字（2／2） | 文字 | 1 字・2 字。綴りの終わりは、UTF-16 の単位で 2・3 | **2／3** |
| `あ\\い\%う`・50／100／150 | 全消し・文字（2／2） | 文字 | 綴りの終わりは 1・3・4・6・7 文字目 | **3／4／6** |
| `\_u[0x3042]い`・0 | 全消し・文字（2／2） | 文字 | 1 字目の終わりは 11 文字目 | **11** |
| `%usernameさん`・0（名前は「ポナ」） | 全消し・名前・文字（2／3） | `%username`（`items` 2） | 1 字出たので語の全部 | **9** |
| 同じ・100 | （3／3） | 文字 | 1 字。9 + 1 | **10** |

**知らせを待つ区切り**の例: `あ\![move,--X=10,--time=100,--event=OnX]\0いう`。移動の終わりは 39 文字目。項目は全消し・文字・移動・区切り・文字の 5 個で、`\0` の控えは `items` 4・時刻 150 になる。

| 時点 | 済んだ数 | 台本の時刻 | 位置 |
|---|---|---|---|
| 50 の刻み | 3 | 50 | 39（移動に達した） |
| 9000 の刻み（まだ待っている） | 3（区切りは済んでいない） | 9000 | **39**。時刻だけなら `\0` も達したことになるが、数が足りない |
| 5000 の刻みの後、5010 で解けた | 4 | 140（起点が 4860 へずれた） | **39**。戻らず、`\0`（時刻 150）にもまだ達しない |
| 続けて 5050 の刻み | 5 | 190 | 42（`\0` の 2 文字と「い」） |

### DriveHook

- `on_start` は、ふつうの台本も `parse_noted` で読む。空でない表なら `BreakTrail` を作り、`TalkDriver` の新しい欄 `trail: Option<BreakTrail>` に持つ。`TalkPhase` の形は変えない。
- `strict_arm` は合図の範囲だけ、`section_strict` は区間ごとの控えだけを持つ形にし、台本はどちらも `trail.script()` から借りる。台本の写しは増えない。
- `close` は `last_tick: Option<TimePoint>` を受け取る（持ち主は `Playback`）。`Driving` の腕は、`trail.position(player.unfinished_items(), last_tick - player.origin())` を求めてから `player` を落とす。`last_tick` が `None` なら位置も `None` とする（最初の刻みの後にしか `Driving` にならないので、起きないはず）。`Armed` の腕は `Some(0)` を渡す。
- `send_done` に `break_position: Option<usize>` を足す。自然な終わりは `None`、再生機を作れなかった中断は `Some(0)` とする。
- 話の置き換えと終了の `Close` でも同じ計算が 1 回走る。値は使われないが、分けるほどの手間ではない。

### DonePosition と移し替え

```rust
pub struct TalkDone {
    pub talk_id: TalkId,
    pub reason: TalkEndReason,
    pub quit_reserved: bool,
    /// 中断位置（台本の先頭からの UTF-16 の単位の数）。分からないときと、中断でないときは `None`。
    pub break_position: Option<usize>,
}
impl TalkDone {
    /// 中断位置の無い完了を作る。
    pub fn new(talk_id: TalkId, reason: TalkEndReason, quit_reserved: bool) -> Self;
}
```

組み立ては 46 ファイル・74 か所にある（本番は `drive.rs` 1 か所・`dispatcher.rs` 2 か所）。次の 2 つのコミットに分ける。

1. **移し替えだけ**: `TalkDone::new` を足し（欄はまだ足さない）、74 か所を `TalkDone::new(番号, 理由, 予約)` へ替える。動きは変わらない。どの組み立ても 3 欄を同じ順で書いているので、機械的に替えられる（試作では本番の `drive.rs` を除く 71 か所を 1 本の置き換えで替えられた）。
2. **欄を足す**: 位置を入れる本番の 2 か所（`drive.rs` の `send_done`・`dispatcher.rs` の `on_drop_held`）だけが、`break_position` を書く。再生の panic の後に `rebuild_playback` が組む完了は、位置が分からないので `None` のままにする。

### DropHeld

`on_drop_held` の完了を `TalkDone { break_position: Some(0), ..TalkDone::new(talk_id, TalkEndReason::Interrupted, false) }` にする。

### BreakEvent

- `Cause::Break { scope, position: Option<usize> }` とし、`after_talk_done` が `done.break_position` を入れる。
- `shown_script` の戻り値を `Option<&str>` に替え、控えが無い・番号が違うときは `None` を返す。`send` は、`None` なら Reference0 を空にし、位置も `None` とする（D-8）。台本が空文字列かどうかでは判断しない。`None` なら `warn!`（`target: "kanade"`・`event = "break_position_unknown"`・`talk_id`）を 1 行残し、Reference2 を空にする。Reference は 3 個のままにする。
- 記録 `balloon_event_sent` に欄 `position` を足す。ほかの 2 つのイベントでは `scope` と同じく値が無い。

**組み立ての形（`events.rs`）**:

```rust
/// `OnBalloonBreak`（GET・Ref0=止めたトークの台本・Ref1=スコープ番号の十進・Ref2=中断位置）。
///
/// Reference は常に 3 個。`position` は十進（UTF-16 の単位の数）で、分からなければ空（個数は保つ）。
// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnBalloonBreak:1
pub(crate) fn on_balloon_break(
    script: &str,
    scope: u32,
    position: Option<usize>,
    snapshot: &ExecutionSnapshot,
) -> ShioriCall {
    ShioriCall::Get {
        id: EventId::Static("OnBalloonBreak"),
        references: vec![
            script.to_string(),
            scope.to_string(),
            position.map(|p| p.to_string()).unwrap_or_default(),
        ],
        status: ExecutionStatus::derive(snapshot),
    }
}
```

- 77 行目の表は、`Ref2=空（中断位置は作らない）` を `Ref2=中断位置の十進（分からなければ空）` に替える。

## ほかの spec との合わせ方

| 相手 | 本 spec が先に着地したとき、相手がすること | 相手が先に着地していたとき、本 spec がすること |
|---|---|---|
| `range-choice-tag` | `glyphs_of` に、新しい命令 2 つを 0 字として足す。控えには自動で載り、合図を作らない閉じは控えない | 本 spec が同じ 2 腕を書く。補いの閉じは走査の後なので控えない |
| `sakura-time-critical` | 合図を空にする所で `marks` も空にする | 同じ 1 行を足す。空の表はその場で終わるので、位置の値は変わらない |
| `backlog-canon-store` | 同上（`\__v` だけの台本） | 同上 |
| `balloon-inline-image` | `glyphs_of` に、画像の命令を 1 字として足す。足さないと、長さ 0 の字の直後の画像に続く字で 1 字ずれる | 本 spec が 1 腕を足す。読み込みを待つ間は `Armed` なので位置は `0` になる |
| `click-wait-tag` | 区切りの前に印の合図を作るので、`items` は `before + 1` のままで合う。`glyphs_of` では `ClickWait` を 0 字とする。前の字の時刻は、待ちの命令で全部の話者の分を消す。続きの 1 本は、頭へ差し込む印の分だけ全部の `items` に 1 を足す | 本 spec が同じことを入れる |
| `talk-flow-tags` | `\_s` の組の全員へ置いた字だけは、`items` を作った合図の全部までにし、話者は組の全員とする。残りは相手の設計の「中断位置の控え」に従う | 同じ形で控えと `text_char_ends` を書く |
| `text-combine-upright` | `glyphs_of` で、縦中横のタグの字数を、読み手が返す `text` から `clusters` で数える | 同じ 1 腕を書く |
| `balloon-image-layer` | `glyphs_of` で `PlacedImage` を 0 字とする | 同じ 1 腕を書く |
| `parallel-visual-script`（12-24 着地済み） | — | 区間の中の命令は控えず、始まった区間に 1 件だけ控えを作る（2.6） |

`compile.rs` は、本 spec の後で約 895 行になる。後の spec が 1,000 行を超える見込みなら、`talk-flow-tags` の設計のとおり、選択待ちの時間の読みを別のファイルへ移す。`compile.rs` と `drive.rs` を触る spec と、同時に実装しない。

## 記録の更新

実装の最後に行う。この文書だけのウェーブでは触らない。`owner` と `owner_count` は実装を始めるときに登記する。

| 文書 | 直す所 |
|---|---|
| `doc/ukadoc-coverage/ledger/shiori.toml:1317-1347` | `status = "implemented"`、`owner = "balloon-break-position"`、`note` から縮退を外す |
| 同 `:137-141` | 冒頭の写し（コメント）の状態の文 |
| `doc/ukadoc-coverage/briefing-shiori.md:172-176` | 同じ文。820 行目の追記は書き換えず、日付つきの追記を足す |
| `doc/ukadoc-coverage/briefing.md:984-992` | `implemented` 76 → 77、`degraded` 1 → 0（着手のときに数え直す） |
| 同 4-3 の節（1069-1093） | 0 の欄の数 14 → 15（`degraded` 1 → 2）と、`list_shiori_event` の説明 2 か所 |
| `doc/ukadoc-coverage/roadmap-draft.md` | `areka-P0-balloon-lifecycle-events` の `owner_count` 4 → 3、本 spec の `[[spec]]` の行（`owner_count = 1`）、`[briefs].count` を 1 増やす。「会話」の表と節の件数 |
| `doc/ukadoc-coverage/report/shiori.md`・`summary.md` | `cargo run -p ukadoc-survey -- report` と `report-summary` で作り直す |
| `doc/compat-architecture.md` §8 の 194 行目 | 縮退を外し、下の決めを書く |
| 同 643 行目 | 追記の台本の中断位置も、追記の台本の中で数える |

§8 に書くこと: 要件の「議論で決めたこと」の 7 件、画面との 1 字ほどの差、下の「残る差」の 2 件、SSP で測った結果。SSP の結果には次を書く（値は `research.md` の「SSP の測定」）。

- 測って同じだった所: 数える単位（UTF-16）、待ちのタグを終わりまで含めること、追記の台本だけで数えること。
- SSP と違う所: SSP は先読みした位置を返す。続く本文の終わり、または次のタグの頭（`\s`・`\!` まで。引数の前）になり、続いた `\w9` は後ろの分まで含める。areka は ukadoc の例に合わせ、達した字かタグの終わりを返す。
- SSP と違う所: SSP の Reference0 は `%username` などを置き換えた後の文字列で、位置もその中で数える。areka の Reference0 は綴りを残し、語の綴りの全部を数える。
- 測っていない所: 選択肢の待ちの間（要件 2.3。SSP では止められなかった）、組み合わせの字（要件 1.4）、再生が進む前（要件 2.4）、パラレルの区間（要件 2.6）、空に置き換わる語（要件 3.4）。

**機械の突き合わせ**: `ukadoc-survey` のテストは `briefing-shiori.md` も、台帳の冒頭のコメントも読まない。2 つがずれても赤にならないので、手で同じ文にする。赤になるのは、台帳の項目・`briefing.md` の囲み・`roadmap-draft.md` の数・報告である。試しの写しで台帳の状態と `owner`、囲み、`roadmap-draft.md` を直し、報告を作り直すと、`--test consistency` の 105 本は全部通った。`briefing.md` の 1013 行目の「4 行とも `degraded` が 0 でない」は `descript_*` の 4 ページの文なので、直さない。

## Error Handling

| 起きること | 扱い |
|---|---|
| 完了に位置が無い（利用者の中断と、再生の panic が重なったとき） | Reference2 を空で送り、`break_position_unknown` を残す（4.2） |
| 台本の控えが無い・番号が違う | 今の `balloon_event_script_missing` に加えて、上と同じ扱いにする |
| 綴りの列が字の数より短い（起きないはず） | その `Text` の終わりを位置とする。panic しない |

**残る差（記録して許す）**

- 長さ 0 の字と同じ時刻に文字の行き先の箱が替わる台本では、1 字ずれることがある。`areka-sakura` は箱を知らない（D-3）。パラレルの流れの `\s` が、主のトークの字の行き先を替えたときも同じである。
- 長さ 0 の字の直後で知らせを待ち、50 ミリ秒より早く解けたときは、次の字を最大 50 ミリ秒早く数える。

## Testing Strategy

時計・画面・SHIORI に頼らない。S の列は `talk_handler` へ `Start`・`Tick`・`ReleaseWait`・`Close` を手で渡し、`TalkDone` を見る。

| 番号 | 置き場 | 確かめること | 要件 |
|---|---|---|---|
| P1 | `text_ends_tests.rs` | `\\`・`\%`・`\_u`・`\_m`・サロゲートの組・結合文字・絵文字を混ぜた台本で、列の長さが `Text` の字（スカラー値）の数と同じになり、最後が綴りの終わりになる | 1.4, 3.2, 3.3 |
| D1 | `runtime_test_release_barrier_tests.rs` | 区切りの前・区切りで止まっている間・解いた後の `unfinished_items` | 2.2 |
| S1 | `break_position_tests.rs` | 要件の「中断位置の例」の 9 行、上の手でたどった例、閉じる印の無い区間（`\e` の在るものと無いもの）、当てるタグの無い区間、区間の後ろに台詞が続く台本、`\n`・`\0`、知らない `%名前`、空に置き換わる名前、`\*`・知らないタグ・出せない番号・先頭でない `\C`・開いていない `\_a` の後ろ、`か\_u[0x309A]`、`👨‍👩‍👧`（UTF-16 の単位で 8）、`\Cあい` の表。値は `assert_eq!` で比べ、台本には何も足さずに流す | 1.2〜1.4, 1.6, 2.1〜2.6, 3.1〜3.4, 6.1 |
| S2 | 同じ | 知らせを待つ区切りの表の 4 行 | 2.1, 2.2 |
| S3 | 同じ | 綴りを決まった乱数の種で並べた台本で、刻みと解除を進める間、位置が 1 度も戻らない。台本の終わりに `\q[z,z]\e` を足し、選択肢を待つ間に止めると `\e` の前へ着く | 1.2 |
| S4 | 同じ | S1 の台本を strict でも流し、同じ値になる | 5.3 |
| G1 | `dispatcher_hold_tests.rs` | 捨てた開始の完了が `Some(0)` | 2.4 |
| K1 | `balloon_events_done_tests.rs`・`events_balloon_tests.rs` | 位置 6 の完了で Reference2 が `"6"`、記録の `position` が 6 | 1.1, 4.1 |
| K2 | `balloon_events_done_tests.rs` | 位置の無い完了と、台本の控えの無い完了で、Reference2 が空・Reference が 3 個・警告が 1 行 | 1.5, 4.2, 6.2 |
| E1 | `append_script_tests.rs` | `ScriptRig` で台本を流し、刻みを決めた所でダブルクリックする。SHIORI の代役が受けた Reference0 と Reference2 を見る | 1.1, 1.5, 6.2 |
| E2 | `append_script_tests.rs`・`append_choice_tests.rs:187` | 追記の台本を途中で止めた位置と、最初の刻みの前の `"0"` | 1.6, 2.4 |

5.1・5.2・5.4 は、合図の並び・送る場面・strict の記録を見る今のテストの期待値を変えないことで確かめる。

## Windows と SSP で測る値

2026-12-27 に SSP 2.9.52 で測った。台本ごとの値は `research.md` の「SSP の測定」にある。

| 番号 | 測ったこと | 測る前の答え | SSP の結果 | 設計での扱い |
|---|---|---|---|---|
| M1 | `𠮷` の数え方 | 1 | 2。UTF-16 の単位 | 手順 7 を `encode_utf16().count()` に直した |
| M2 | `あ\w9い` を待ちの間に止める | 4 | 4 | そのまま（`scan` の `items` は `before + 1`）。`\s[2]` の直後だけで止めた値は測っていない |
| M3 | `\q[はい,OnYes]\e` を選択肢の待ちの間に止める | 12（`\1\e` が続く台本は 14）。`\e` は含めない | 測れなかった。余白をダブルクリックしても、話が止まらず、イベントも来なかった。`\q[はい,OnYes]\1\e` は試していない | そのまま（要件 2.3） |
| M4 | 長い `%username` の途中で止める | 語の全部 | Reference0 が置き換えた後の文字列で、その中で数える | そのまま（要件 3.1）。areka の Reference0 は綴りを残す |
| M5 | `\C` で始まる台本の途中で止める | 追記の台本だけ | 追記の台本だけ | そのまま |
| M6 | 台詞の途中で止めたときの値 | 1 字ほどの差を許す | 測った台本では、出た字の終わりでなく、続く本文の終わりか次のタグの頭になった（先読みの位置） | 合わせない。ukadoc の例（「あ」までで 6）に合う今の手順のままにし、違いを §8 に書く |

Windows では、触ったクレートの `cargo test` と、ダブルクリックで止めて記録 `balloon_event_sent` の `position` を見る確認も行う。

## Performance & Scalability

- 話している間に増えるのは、命令 1 つにつき控え 1 件と、`%名前` の字の数え直しだけである。`parse_noted` の結果はトークの終わりまで持つ。
- 止めたときの計算は、台本の長さに比例する 1 回だけである。dispatcher のスレッドで走るので、UI は止まらない。

## 議論で決めたこと

2026-12-23、設計の議題 3 件を推奨案で確定した。承認は、開発者が親のセッションに入力した指示（子の議題は、決めた 3 つの条件に当たらなければ承認する）に基づく。

| 番号 | 議題 | 決め |
|---|---|---|
| 1 | 残る差の 2 件（Error Handling の「残る差」） | 許して、`doc/compat-architecture.md` §8 に書く |
| 2 | `TalkDone` の組み立て（今は 74 か所）の直し方 | 先に `TalkDone::new` へ移し替えるコミットを作り、欄は次のコミットで足す |
| 3 | SSP の値が仮の答えと違ったとき | 止まらずに SSP に合わせて直す。直した所は要件・設計・§8 に書き、最後に報告する。2026-12-27 の測定の結果（開発者が承認した決めではない）: 直したのは数える単位（M1）だけ。SSP の値が ukadoc の例と食い違う所（M6）は ukadoc に合わせ、違いを書いた |
| 4 | パラレルの区間の数え方（2026-12-27、開発者が推奨案を承認） | 始まった区間は、閉じる印までを全部含める（要件 2.6） |

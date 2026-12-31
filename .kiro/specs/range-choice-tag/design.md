# 技術設計: range-choice-tag

> 基準の版は `94209ee`（2026-12-23）。行番号と行数はこの版の物。コードを読んで書いた設計で、ビルドもテストも SSP の測りもしていない。まだ確かめていない点には「未確認」と書く。

## Overview

**Purpose**: `\__q[ID,…]…\__q` で囲んだ範囲の全体を、1 つの選択肢として押せるようにする。待ち、時間切れ、送るイベント、`On` で始まる ID、`script:` は `\q` と同じに働く。旧い書式 `\q[ID][タイトル]` も選択肢として出す。

**Users**: 複数行の文を 1 つの選択肢にしたいゴーストの作者と、旧い書式の辞書を使う利用者。

**Impact**: 今は `\__q` も旧形も「知らないタグ」として捨てられる。この設計は、再生の合図に「範囲の選択肢の開き」と「閉じ」を足し、文字の層がその間の字を選択肢の範囲として記録する。当たりの判定、ホバー、選択のイベント、kanade の待ちは、選択肢の ID か通し番号だけを見るので変えない。

### Goals

- 要件 1〜12 を満たす。
- 選択肢を数える所と、選択肢の合図だけを見る所の全部で、範囲の選択肢を `\q` と同じに扱う。
- 再生の警告、strict の記録、`check_script` の診断が、同じ関数の答えを使う。

### Non-Goals

- 範囲の中の画像（`balloon-inline-image`）、選択肢の飾り（`choice-marker-styling`）、右クリックのコピー（`link-context-copy`）、ホバーの説明（`balloon-link-hover`）、クリック待ち（`click-wait-tag`）。
- `\q[タイトル,ID]` の動きと、角括弧の引数の読み方の変更。
- 追記で字が 1 つも現れずに切られた範囲を、待ちの一覧からも外すこと（要件 8.6 の裁定で認めた限り）。

## Boundary Commitments

### This Spec Owns

- 命令 `Instruction::RangeChoice`・`RangeChoiceEnd` と、旧形の選択肢の読み。
- 合図 `CueCommand::ChoiceBegin`・`ChoiceEnd` と、それを待ちの一覧へ積む決まり。
- 開きと閉じの対の判定を種類ごとに使える形（`pair_tags`）と、空の範囲の判定（`judge_range_choices`）。
- 文字の層の「開いている範囲」を種類ごとに持つ形、範囲の題の作り方、追記で切った後に当たりの写しをそろえる処理。
- `\__q` の診断 4 種と、その文面。
- 網羅台帳の `\__q` と旧形の行、互換の記録の該当する節。

### Out of Boundary

- 当たりの行の作り方とホバーの塗り（`crates/areka-emo-text/src/choice.rs`・`viewbox_draw*.rs`）、当たりの順（`crates/areka-input/src/balloon.rs` の `hit_choice_row`）。今の処理のまま使う。
- kanade の選択のイベントと待ち、`crates/areka-sakura/src/drive.rs`、字句（`lexer.rs`）、口パク（`areka-seriko`）、`\!` の受け手の台帳（`consumer_ledger.rs`）。1 行も変えない。
- アンカーの動き。ただし、共有する処理の直し（下の AppendTrim と SnapshotSync）はアンカーの範囲と題にも効く。

### Allowed Dependencies

- クレートの依存は足さない。向きは今のまま: `areka-parsers`・`dola` → `areka-sakura` → `areka-emo-text`・`areka-ghost`・`areka-runtime` → `areka`。
- `dola` は areka のタグの名前を知らない。足す 2 つの合図は「選択肢の範囲の開きと閉じ」という汎用の意味だけを持つ。
- `areka-emo-text` に新しいソースファイルもテストのファイルも足さない。`lib.rs` の一覧を触らずに済み、「1 ウェーブに 1 本だけの席」も使わない。

### Revalidation Triggers

- 字を出す命令を足すとき（`balloon-inline-image` の画像など）: 空の範囲の判定 `fills_range` に足す。
- 本文を消す命令を足すとき（`click-wait-tag` の `\x` の後の消去など）: 空の範囲の判定の「消した後は数えない」に足す。
- `compile.rs` の `scan` の形を変えるとき（`parallel-visual-script`・`talk-fast-forward`・`talk-flow-tags`）。
- `ChoiceSpan` の列の順か、通し番号が列の添字に等しい決まりを変えるとき。
- `CueCommand` の種類を足すとき（直列化の形と、`dola` の公開 API）。

## Architecture

### Existing Architecture Analysis

- 手本は 2 つある。範囲の作り方はアンカー（`compile.rs:363-415` → `AnchorBegin`／`AnchorEnd` → `state_anchor.rs`）、結果の扱いは `\q`（`compile.rs:264-277` → `Choice` → 待ちの一覧 → kanade）。
- 当たりの行は範囲ごとに独立に作られ（`choice.rs:66-95`）、同じ種類が重なれば後ろの行が勝つ（`balloon.rs:294-308`）。範囲の通し番号は中の `\q` より小さいので、`\q` の字の上では今のコードのまま `\q` が選ばれる。
- 待ちの一覧は `dola` の再生機が持ち、選択肢の合図の `id` だけを積む（`runtime.rs:237-245`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Decode[parsers decode] --> Compile[sakura compile]
    Decode --> Append[sakura append reader]
    Decode --> Check[check script judge]
    Judge[sakura range choice judge] --> Compile
    Judge --> Append
    Judge --> Check
    Pair[sakura anchor pair] --> Judge
    Pair --> Compile
    Pair --> Check
    Compile --> Player[dola CuePlayer]
    Player --> Text[emo text state]
    Player --> Lifecycle[runtime talk lifecycle]
    Player --> Pending[pending choices]
    Pending --> Kanade[kanade choice wait]
    Append --> Kanade
    Text --> Input[input hit test]
    Input --> Kanade
```

**主要な設計判断**（番号は `research.md` 7 節）

| # | 判断 | 理由 |
|---|---|---|
| 1 | 合図は `ChoiceBegin { id, references }`・`ChoiceEnd` の対（案 A） | 種類を全部並べた 4 か所で、足し忘れをコンパイラが知らせる。今ある合図の直列化の形は変わらない |
| 2 | 文字の層では `SpanKind::Choice` のまま、題の作り方を示す欄を `ChoiceSpan` に足す | 済みの境目、当たりの順、選択の送り口がそのまま使える |
| 3 | 空の範囲はコンパイルの前の 1 回の判定で決め、空なら開きも閉じも出さない | 展開後の字を知っているのはこの段だけ |
| 5 | 待ちの一覧へは開きで積む | `\c` の扱いと、閉じる前の押下（要件 8.2）が `\q` と同じになる |
| 8 | 対の判定の走査を 1 つにし、種類は呼び手が渡す | 決まりを 2 か所に持たない |
| 9 | 旧形は `Choice` に「直後で改行する」欄を足して運ぶ（L1） | 選択肢を数える所が増えない。1 つの綴りに 1 つの命令という今の決まりも守れる |
| 10 | 診断の点を 4 つ足す。種類は、崩れ 3 種が `unpaired_tag`、空の範囲が `ignored` | 既にある種類で足りる |
| 12 | 追記の始まりで、当たりの写しの題を状態にそろえる。先に失敗するテストを書く | 下の SnapshotSync |

判断 4・6・7・11・13・14 は要件の討議で決まっている（`research.md` 10 節）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の読み | `areka-parsers`・`areka-sakura`（今のまま） | 命令、対の判定、合図の列 | 依存は変えない |
| 再生 | `dola`（crates.io に公開） | 合図 2 種と待ちの一覧 | 公開 API の追加 |
| 表示 | `areka-emo-text`・`areka-runtime`（今のまま） | 範囲の記録、時間切れの起点 | 依存は変えない |
| 検査 | `areka`（MCP の `check_script`）・`areka-sakura` の strict | 診断 4 種 | 文書の表と同じコミットで変える |

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/sakura/decode_range_choice_tests.rs  # \__q と旧形の読み（mod.rs に登録）
crates/areka-sakura/src/range_choice.rs                       # 対の判定と空の範囲の判定（純粋）
crates/areka-sakura/src/range_choice_tests.rs
crates/areka-sakura/src/compile_range_choice_tests.rs         # 合図の列・補い・警告・区切り・strict の控え
crates/areka/src/runtime_tests/range_choice_tests.rs          # 台本と押下からイベントまで（spine.rs に登録）
```

### Modified Files

行数の上限は 1 ファイル 1,000 行（`crates/log-capture-kit/tests/file_length_guard_test.rs`）。「後」は見込みで、着手時に測り直す。

| ファイル | 今 → 後 | 変えること |
|---|---|---|
| `crates/areka-parsers/src/sakura/model.rs` | 189 → 215 | `Instruction` に 2 種、型 `RangeChoice`、`Choice::line_break` |
| `crates/areka-parsers/src/sakura/decode.rs` | 494 → 510 | `"__q"` の腕 2 つ、`fold_legacy_q` を `decode_legacy_choice` へ替える、`Raw` に畳むと書いた説明と、`decode_passthrough_bare` の説明の例に在る `\__q` を直す |
| `crates/areka-parsers/src/sakura/mod.rs` | — | テストの登録 1 つ |
| `crates/areka-sakura/src/anchor_pair.rs` | 68 → 95 | 走査を `pair_tags` に分ける。型の名前を `PairIssue`・`PairFinding` に替える |
| `crates/areka-sakura/src/range_choice.rs` | 新 → 120 | `judge_range_choices` |
| `crates/areka-sakura/src/compile.rs` | 667 → 760 | 腕 2 つ、`Choice` の腕の改行、`has_choice`、走査の終わりの補い |
| `crates/areka-sakura/src/append.rs` | 35 → 50 | 空でない範囲の ID も集める |
| `crates/areka-sakura/src/strict.rs` | 250 → 300 | 点 4 つ、文面 4 つ、`range_choice_point` |
| `crates/areka-sakura/src/lib.rs` | 54 → 56 | `range_choice` の宣言と再公開 |
| `crates/dola/src/cue/command.rs` | 366 → 390 | 合図 2 種と説明。冒頭の「13 バリアント」を 15 に直す（`crates/dola/src/cue/mod.rs` 12 行目の同じ数も直す） |
| `crates/dola/src/cue/sink.rs` | 165 → 169 | `cue_target_of` の腕 2 つ（`Balloon`）と説明 |
| `crates/dola/src/cue/runtime.rs` | 433 → 437 | `step` で開きを待ちの一覧へ積む |
| `crates/areka-ghost/src/sink.rs` | 288 → 298 | `command_kind` の腕 2 つと、名前のテスト |
| `crates/areka-emo-text/src/state.rs` | 797 → 805 | `ChoiceSpan::gathered`、`open: OpenSpans`、合図の腕 2 つ、不変条件の説明 |
| `crates/areka-emo-text/src/state_anchor.rs` | 118 → 160 | 開いた印を種類ごとに持つ。アンカーと範囲の選択肢の両方を扱う |
| `crates/areka-emo-text/src/state_append.rs` | 144 → 155 | 開いた印を全部外す。題の作り直しの条件を `gathered` に替える。末尾の空の範囲を外す |
| `crates/areka-emo-text/src/state_decoration.rs` | 751 → 751 | `clear_content` が印を全部外す（349 行）。下線の条件 `anchor_is_open`（373 行）は変えない |
| `crates/areka-emo-text/src/actor.rs` | 888 → 891 | 全部の種類を並べた `match`（483-496 行）に 2 種、`settle_late_choice` の条件（507 行） |
| `crates/areka-emo-text/src/actor_append.rs` | 136 → 160 | 切った後に当たりの写しをそろえる |
| `crates/areka-runtime/src/talk_lifecycle.rs` | 389 → 389 | `ChoiceShown` の条件（343 行）と冒頭の説明 |
| `crates/areka/src/mcp/check_script_judge.rs` | 155 → 170 | 判定の列をもう 1 本読む。「診るものの無い命令」の一覧は変えない |
| `crates/areka/src/runtime_tests/spine.rs` | 779 → 781 | テストの登録 |

見落としてもコンパイルが止まらない所は、`compile.rs` の `has_choice`、`append.rs:26`、`runtime.rs:237-245`、`actor.rs:507`、`talk_lifecycle.rs:343`、`state_append.rs:130`、`state_decoration.rs:349` の 7 つである。それぞれに、`\q` を含まない台本のテストを 1 本ずつ置く（Testing Strategy）。

影響が無いと確かめた所: `crates/areka-emo-text/src/lookahead.rs:290-300`（空回しが数えるのは字を足す合図だけ。範囲の字は `Text`・`Choice`・印で届く）、`crates/areka-seriko/src/looper_trigger.rs:291`（`_` の腕で読み飛ばす）。

文書と台帳は「Documents and Ledger」に書く。

## System Flows

### 台本からイベントまで

```mermaid
sequenceDiagram
    participant C as compile
    participant P as CuePlayer
    participant T as emo text
    participant I as input
    participant K as kanade
    C->>C: judge range choices
    C->>P: ChoiceBegin then Text then ChoiceEnd then WaitForChoice
    P->>P: push id at ChoiceBegin
    P->>T: ChoiceBegin opens a span
    P->>T: Text extends range and title
    P->>T: ChoiceEnd closes the span
    P->>K: ChoiceWaiting with pending ids
    I->>T: hit row by ordinal
    I->>K: ChoiceSelection with id and title and references
    K->>P: ResolveChoice
```

### 空の範囲の判定

命令の列を 1 回なめ、開いている範囲ごとに「数えられる字が 1 つでも在ったか」を覚える。

| 命令 | すること |
|---|---|
| `SpeakerScope { n }`（`\0`・`\1`・`\h`・`\u`・`\p[n]`・`\pN`） | 今のスコープを替える（始めは 0。`compile` と同じ） |
| `RangeChoice` | 開いている範囲が字を持たなければ空と記録する。新しい範囲を、今のスコープで開く |
| `RangeChoiceEnd` | 開いている範囲が字を持たなければ空と記録し、閉じる |
| `Clear`（`\c`） | 今のスコープが、範囲を開いた時のスコープなら、その範囲ではもう字を数えない。違うスコープなら何もしない |
| `Text`（空でない）・`SystemVar`（展開した字が空でない）・`Choice`（題が空でない・旧形も同じ）・`GenericCommand` の名前が `*`（`\![*]`・`%*`） | 今のスコープが開いた時のスコープで、まだ `\c` に当たっていなければ「字が在る」とする |
| `End`・`Quit` | 走査を止める |
| ほか | 何もしない |

走査の終わりでも、開いている範囲が字を持たなければ空と記録する。

- `\__q[x]あ\c\__q` は空ではない。開きを出し、`\c` が待ちの一覧から外す（要件 7.1）。`\__q[x]\cあ\__q` は空である。
- 字の行き先が箱かバルーンかは、この段では分からない。途中で行き先が箱へ替わる範囲は空と数えず、時間切れか他の選択肢で終わる（要件 2.5）。
- 環境変数の値は呼び手が答える。`compile` は展開した字、`check_script` と `read_append` は「字が在る」と答える。`read_append` では、値が空の環境変数だけの範囲の ID が候補に余分に載る。押せる行が無いので害は無い。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces |
|-------------|---------|------------|------------|
| 1.1 | 開きを読む | RangeChoiceDecode | `RangeChoice { id, references }` |
| 1.2 | 閉じを読む | RangeChoiceDecode | `RangeChoiceEnd` |
| 1.3 | 区切り・括り・`\]` は `\q` と同じ | RangeChoiceDecode | 字句は変えない（`lexer.rs` の `scan_bracket_args`） |
| 1.4 | 範囲の中の命令は外と同じ | ScriptCompile | ほかの腕を変えない |
| 1.5 | 字にも「知らないタグ」にもしない | RangeChoiceDecode | 素通しの腕を通らない |
| 1.6 | 引数 0 個なら印 | RangeChoiceDecode | `ReadNote::ArgumentDefaulted` |
| 2.1 | 閉じ無しは表示の終わりまで | RangeJudge, ScriptCompile | `PairIssue::Unclosed` |
| 2.2 | 開き直し | RangeJudge, ScriptCompile | `PairIssue::Reopened` |
| 2.3 | 迷子の閉じ | RangeJudge, ScriptCompile | `PairIssue::StrayClose` |
| 2.4 | `\e`・`\-` の後ろは読まない | RangeJudge | 走査がそこで止まる |
| 2.5 | 空の範囲は選択肢にしない | RangeJudge, ScriptCompile | `RangeChoiceIssue::Empty` |
| 2.6 | 中の `\q` は別の選択肢 | OpenSpans | 今の `hit_choice_row`・通し番号の順 |
| 2.7 | アンカーとの重なり | RangeJudge, OpenSpans | 種類ごとの走査と印・今の `hit_choice_row` |
| 3.1 | どの行も同じ選択肢 | OpenSpans | 今の `annotate_lines` |
| 3.2 | 自動改行 | OpenSpans | 字は `Text` のまま届く |
| 3.3 | 帯は `\q` と同じ・字の無い所は外 | OpenSpans | 今の `derive_hit_rows` |
| 3.4 | 現れた字だけ | OpenSpans | 今の `annotate_lines` の打ち切り |
| 3.5 | 送りと一緒に動く | OpenSpans | 今の `to_window_physical` |
| 3.6 | 違う場所の字を含めない | OpenSpans | `extend_open_spans` は追記した場所だけを伸ばす |
| 3.7 | 印の上も押せる | OpenSpans | `extend_open_ranges` |
| 3.8 | 箱・縦書きでも同じ | OpenSpans | 場所の鍵 `PlaceKey` と今の配置 |
| 4.1 | 見えている行を全部強調 | OpenSpans | 今の `decorate_canvas`（通し番号の一致） |
| 4.2 | 外へ出たら消す | — | 今の `hover_action` |
| 4.3 | 乗らない間は見た目を変えない | OpenSpans | 下線はアンカーの印だけを見る |
| 4.4 | 行の間を動いても強調が続く | — | 今の `hover_action` の `Keep` |
| 4.5 | 中の `\q` だけを強調 | OpenSpans | 通し番号が違う |
| 5.1 | 1 回だけ選ばれる | — | 今の `dispatch_selection` |
| 5.2 | ふつうの ID のイベント | OpenSpans | 題と引数を写しへ渡す。今の `plan_cascade` |
| 5.3 | `On` で始まる ID | — | 今の `CascadePlan::Named` |
| 5.4 | `script:` | — | 今の `CascadePlan::Script` |
| 5.5 | 題 | OpenSpans | `extend_open_spans`・`extend_open_ranges` |
| 5.6 | 待ちの前の押下 | — | 今の `ChoiceWait::Closed` |
| 5.7 | 選んだ後の字 | ActorHooks | `settled`・`settle_late_choice` |
| 5.8 | 左ボタンだけ | — | 今の押下の口 |
| 6.1 | 待ちに入る | ScriptCompile, PendingChoices | `has_choice`・`pending_choices` |
| 6.2 | `\q` と 1 つの待ち | PendingChoices | 同じ一覧 |
| 6.3 | 時間切れ | ScriptCompile | 今の `WaitForChoice` |
| 6.4 | `\*`・`choicetimeout` | ScriptCompile | 今の `last_choice_timeout` |
| 6.5 | `choosing` とバルーンの時間切れ | LifecycleHook, PendingChoices | `ChoiceShown` |
| 6.6 | 終了と切り替え | PendingChoices | 今の `release_for_pending` |
| 7.1 | `\c` で消えたら待たない | PendingChoices | 今の `Clear` の腕 |
| 7.2 | 範囲の途中の `\c` | OpenSpans, RangeJudge | `clear_content`・対の判定は `\c` を見ない |
| 7.3 | 違うスコープの `\c` | OpenSpans | 印は場所ごと |
| 7.4 | `\-` で終わる | ScriptCompile | 補いの閉じは区切りの前 |
| 7.5 | 次の台本で消える | OpenSpans | 今の `ClearAll` |
| 7.6 | 中断の後は選べない | — | 今の `end_talk_choice_wait` |
| 8.1 | 表示したまま選べる | PendingChoices | 今の `seed_choices` |
| 8.2 | 追記の範囲も現れた所から選べる | AppendReader, PendingChoices | `AppendHead::choice_ids` |
| 8.3 | 開いた範囲を閉じる | AppendTrim | `start_append` |
| 8.4 | 題を作り直す | AppendTrim, SnapshotSync | `gathered` |
| 8.5 | 閉じた範囲は選べるまま | AppendTrim | 今の `ChoiceWait::Appending` |
| 8.6 | 1 字も現れていなければ残さない | AppendTrim | 今の `trim_spans` |
| 8.7 | 追記の `\c` | PendingChoices | 今の `Clear` の腕 |
| 8.8 | 選んだ後に現れた字 | ActorHooks | `settle_late_choice` |
| 8.9 | 時間切れの当て方 | AppendReader, ScriptCompile | 今の `ChoiceCarry` |
| 9.1 | タイトルだけを出す | LegacyChoiceDecode | `Choice` |
| 9.2 | 同じイベント | LegacyChoiceDecode | `Choice` に写すので下流は同じ |
| 9.3 | タイトルの直後で改行 | LegacyChoiceDecode, ScriptCompile | `Choice::line_break` |
| 9.4 | 通し番号を使わない | LegacyChoiceDecode | 綴りから捨てる |
| 9.5 | ほかは `\q` と同じ | LegacyChoiceDecode | 同上 |
| 9.6 | 範囲の中の旧形 | LegacyChoiceDecode, OpenSpans | 同上 |
| 9.7 | 今と同じに扱う形 | LegacyChoiceDecode | 今の `is_legacy_q_head` |
| 10.1 | 正しい `\__q` は報告しない | CheckScript | 判定の列が空 |
| 10.2 | 崩れと空の範囲の診断 | CheckScript, StrictPoints | `range_choice_point` |
| 10.3 | ID の無い開きの診断 | RangeChoiceDecode, CheckScript | `ReadDefaulted` |
| 10.4 | 旧形を報告しない | LegacyChoiceDecode | 印を付けない |
| 10.5 | strict でも同じ | ScriptCompile, StrictPoints | `Tracer::find` |
| 10.6 | `areka-tools.md` | Docs | 表 3 つ |
| 11.1 | 台帳の `\__q` | Docs | — |
| 11.2 | 台帳の旧形 | Docs | — |
| 11.3 | 互換の記録 | Docs | — |
| 11.4 | 画像の注記 | Docs | — |
| 11.5 | 台帳の検査 | Docs | `cargo test -p ukadoc-survey` |
| 12.1 | 決定論のテスト | Testing Strategy | 時刻は注入する |
| 12.2 | 正典の記述例 | Testing Strategy | `range_choice_tests.rs` |
| 12.3 | 数える 3 つの場面 | Testing Strategy | `\q` の無い台本 |
| 12.4 | 診断と記録 | Testing Strategy | 文書の表を読むテスト |
| 12.5 | 古い前提を残さない | Testing Strategy | 直すテストの一覧 |
| 12.6 | 実機の確かめ | Testing Strategy | — |
| 12.7 | SSP の測り | SSP Measurements | 最初のタスク |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Files |
|-----------|-------|--------|--------------|-------|
| RangeChoiceDecode | parsers | `\__q` を命令にする | 1.1–1.6, 10.3 | `model.rs`・`decode.rs` |
| LegacyChoiceDecode | parsers | 旧形を `Choice` にする | 9.1–9.7, 10.4 | `decode.rs` |
| RangeJudge | sakura | 対の崩れと空の範囲の判定 | 2.1–2.5, 2.7, 7.2 | `anchor_pair.rs`・`range_choice.rs` |
| ScriptCompile | sakura | 命令を合図にする | 1.4, 2.1–2.5, 6.1, 6.3, 6.4, 7.4, 8.9, 9.3, 10.5 | `compile.rs` |
| AppendReader | sakura | 追記の台本の ID を集める | 8.2, 8.9 | `append.rs` |
| StrictPoints | sakura | 診断の点と文面 | 10.2, 10.5 | `strict.rs` |
| PendingChoices | dola | 合図と待ちの一覧 | 6.1, 6.2, 6.5, 6.6, 7.1, 8.1, 8.2, 8.7 | `command.rs`・`sink.rs`・`runtime.rs` |
| OpenSpans | emo-text | 範囲と題の記録 | 2.6, 2.7, 3.1–3.8, 4.1, 4.3, 4.5, 5.2, 5.5, 7.2, 7.3, 7.5, 9.6 | `state.rs`・`state_anchor.rs`・`state_decoration.rs` |
| AppendTrim | emo-text | 追記の始まりで閉じて切る | 8.3–8.6 | `state_append.rs` |
| SnapshotSync | emo-text | 当たりの写しを切った後の状態にそろえる | 8.4 | `actor_append.rs` |
| ActorHooks | emo-text | 選んだ後に届いた範囲を済みにする | 5.7, 8.8 | `actor.rs` |
| LifecycleHook | runtime | バルーンの時間切れの起点 | 6.5 | `talk_lifecycle.rs` |
| CheckScript | areka | 診断の列 | 10.1–10.4 | `check_script_judge.rs` |

Req Coverage に無い 4.2・4.4・5.1・5.3・5.4・5.6・5.8・7.6 は、変えない処理が満たす。テストで確かめる。

### 台本の読み（`areka-parsers`）

#### RangeChoiceDecode

```rust
// model.rs
pub enum Instruction {
    // …今ある種類…
    /// 範囲の選択肢の開き `\__q[ID,…]`（転記のみ）。
    RangeChoice(RangeChoice),
    /// 範囲の選択肢の閉じ（角括弧の無い `\__q`）。開きとの対応は本層では見ない。
    RangeChoiceEnd,
}

/// `\__q[ID,r…]`（範囲の選択肢の開き）の分離保持。
#[derive(Clone, Debug, PartialEq)]
pub struct RangeChoice {
    /// 第 1 引数（ID）。`\__q[]` のように無ければ空の文字列。
    pub id: String,
    /// 第 2 引数以降（記述順・空のトークンも潰さない）。
    pub references: Vec<String>,
}
```

- `decode_bare` に `"__q" => Instruction::RangeChoiceEnd`、`decode_tag` に `"__q" => decode_range_choice(args, notes)` を足す。
- `decode_tag` の `"__q"` の腕の上に、アンカーと同じ形で正典の URL の行（`// ukadoc: …`、台帳の `_5c__q_5bID_2c..._5d:1` の URL）を置く。無いと、台帳を `implemented` にしたときに `ukadoc-survey` が `ImplementedWithoutEvidence` で赤になる。
- `decode_range_choice` は、`args` が空のときだけ `ReadNote::ArgumentDefaulted` を付ける。字句は `\__q[]` を引数 0 個、`\__q[""]` と `\__q[,x]` を空文字列の第 1 引数で渡す（`lexer.rs:395` の読み。今の `\_a` と同じ）。

#### LegacyChoiceDecode

```rust
pub struct Choice {
    pub disp: String,
    pub target: String,
    pub references: Vec<String>,
    /// 題の直後で 1 回改行する（旧仕様の `\q[ID][タイトル]`）。
    pub line_break: bool,
}
```

- 見分け `is_legacy_q_head` と字句 `legacy_q_title_end` は変えない。要件 9.7 の形は今の分岐のまま残る。
- `fold_legacy_q` を `decode_legacy_choice(args, it, end) -> Instruction` に替える。`target` は唯一の引数、`disp` は `[題]` から両端の角括弧を外した字、`references` は空、`line_break` は `true`。印は付けない。通し番号の綴りは捨てる。
- `decode_choice`（`\q[タイトル,ID]`）は `line_break: false`。
- 命令は 1 つ、範囲は `\q0[ID][題]` の全体のまま変わらない。

### 判定（`areka-sakura`）

#### RangeJudge

```rust
// anchor_pair.rs
pub enum PairIssue { Unclosed, Reopened, StrayClose }          // 旧 AnchorIssue
pub struct PairFinding { pub index: usize, pub issue: PairIssue } // 旧 AnchorFinding

pub(crate) enum PairRole { Open, Close }

/// `role` が開きか閉じと答えた命令だけを見て、対の崩れを位置の順に返す。
pub(crate) fn pair_tags<'a>(
    instructions: impl IntoIterator<Item = &'a Instruction>,
    role: impl Fn(&Instruction) -> Option<PairRole>,
) -> Vec<PairFinding>;

pub fn pair_anchors<'a>(
    instructions: impl IntoIterator<Item = &'a Instruction>,
) -> Vec<PairFinding>;   // 引数と答えは今と同じ

// range_choice.rs
pub enum RangeChoiceIssue { Pair(PairIssue), Empty }
pub struct RangeChoiceFinding { pub index: usize, pub issue: RangeChoiceIssue }

/// `\__q` の対の崩れと空の範囲を位置の順に返す（純粋・記録を出さない）。
/// `var_is_empty` は、環境変数を展開した字が空かを名前で答える。
pub fn judge_range_choices<'a>(
    instructions: impl IntoIterator<Item = &'a Instruction> + Clone,
    var_is_empty: impl Fn(&str) -> bool,
) -> Vec<RangeChoiceFinding>;
```

- 「字が在る」と見る命令の判定は、`range_choice.rs` の中の関数 `fills_range(instruction, var_is_empty) -> bool` の 1 か所に置く（上の表の `Text`〜`GenericCommand` の行）。字を足す命令が増えたら、ここへ足す。
- `PairIssue`・`PairFinding`・`RangeChoiceIssue`・`RangeChoiceFinding` はどれも `Debug, Clone, Copy, PartialEq, Eq` を持つ。
- 走査は種類ごとに独立なので、`\__q` と `\_a` が互い違いでも正しく対になる（要件 2.7）。
- `judge_range_choices` は、`pair_tags` の答えに空の範囲（上の表の走査）を足し、位置で安定に並べ替える。事後条件: 同じ位置の順は `Reopened` → `Unclosed` → `Empty`。同じ位置に同じ種類は 2 件付かない。空の範囲の位置は開きの位置。
- 1 つの開きが「閉じ無し」で「空」でもあるとき（`\__q[x]` だけの台本）は 2 件になる。要件 2.1 と 2.5 がそれぞれ 1 件を求めるため（アンカーの重なりと閉じ無しが 2 件になる先例と同じ）。
- 公開名 `pair_anchors` は残す（`doc/ssp-mcp/areka-tools.md` と `doc/anchor-compat.md` が引いている）。型の古い名前を使うのは `compile.rs`・`check_script_judge.rs`・`lib.rs`・`anchor_pair_tests.rs` だけなので、別名は残さず一度に替える。

#### ScriptCompile

`scan` の始めに `judge_range_choices` を 1 回呼び、アンカーと同じに、自分の位置の分を先頭から順に取り出す。今開いている範囲の開きを合図にしたかを `range_shown: bool` で覚える。

| 所 | すること |
|---|---|
| `RangeChoice` の腕 | ① `Reopened` なら警告 `range_choice_reopened` を残し、`range_shown` なら `ChoiceEnd` を出す ② `Unclosed` なら警告 `range_choice_unclosed` ③ `Empty` なら警告 `range_choice_empty` を残し、`range_shown = false` ④ `Empty` でなければ `ChoiceBegin` を出し、`has_choice = true`・`range_shown = true` |
| `RangeChoiceEnd` の腕 | `StrayClose` なら警告 `range_choice_stray_close` だけ。そうでなく `range_shown` なら `ChoiceEnd` を出して `false` に戻す |
| 走査の終わり | `range_shown` が立っていれば `ChoiceEnd` を補う。置く所はアンカーの補い（465 行）の隣で、`WaitForChoice` より前 |
| `Choice` の腕 | 今の合図の後に、`line_break` なら `NewLine { ratio: 1.0 }` を同じ時刻・同じスコープで出す |

- どの合図も長さ 0 で、`offset` を進めない。
- 警告の欄は、開きの 3 つが `index` と `id`、迷子の閉じが `index` だけ（アンカーと同じ）。strict では、それぞれの所で対応する点を `Tracer::find` で控える。順は判定の順のまま。
- 空の範囲だけの台本（`\__q[x]\__q`）は合図が 1 つも無いので、頭の `ClearAll` も置かれず、前の台詞を消さない。今の動きと同じである。
- 環境変数の展開（`resolve_system_var` の 2 つの答えから字を取り出す所）は、`SystemVar` の腕と `var_is_empty` で同じ関数を使う。

#### AppendReader

`read_append` は `judge_range_choices(&instructions, |_| false)` を 1 回呼び、`Empty` でない `RangeChoice` の ID を、`Choice` と同じに台本の順で `choice_ids` へ足す。`\c` を読まないこと、`\e` で止まること、`\-` で `None` を返すことは変えない。

#### StrictPoints

`DetectionPoint` と `ALL` に 4 つを `AnchorStrayClose` の後へ足す。`ALL` の数は今の 16 から 4 増える。

| 点 | `kind` | 文面の定数と英文 |
|---|---|---|
| `RangeChoiceReopened` | `unpaired_tag` | `MSG_RANGE_CHOICE_REOPENED` = `a new \__q range choice opens before the previous one closes; playback closes the previous one here` |
| `RangeChoiceUnclosed` | `unpaired_tag` | `MSG_RANGE_CHOICE_UNCLOSED` = `the \__q range choice is not closed; playback extends it to the end of the script` |
| `RangeChoiceStrayClose` | `unpaired_tag` | `MSG_RANGE_CHOICE_STRAY_CLOSE` = `no \__q range choice is open; playback ignores this close` |
| `RangeChoiceEmpty` | `ignored` | `MSG_RANGE_CHOICE_EMPTY` = `the \__q range choice has no text in the scope where it opens; playback does not make it a choice` |

`pub fn range_choice_point(issue: RangeChoiceIssue) -> DetectionPoint` を置き、`compile` と `check_script` の両方がこれを使う。文面は `:` を含まない（記録の形の約束）。

### 合図（`dola`）

#### PendingChoices

```rust
// command.rs
/// 選択肢の範囲の開き。
///
/// ここから [`CueCommand::ChoiceEnd`] までに流れる文字の全体が 1 つの選択肢になる。
/// `id`・`references` と直列化の規約は [`CueCommand::Choice`] と同じ。待ちの一覧には開きで積む。
ChoiceBegin {
    id: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    references: Vec<String>,
},
/// 選択肢の範囲の閉じ。中身を持たない。
ChoiceEnd,
```

- 直列化の形: `{"ChoiceBegin":{"id":"x"}}`、`{"ChoiceBegin":{"id":"x","references":["a",""]}}`、`"ChoiceEnd"`。`references` のキーが無い資産は空の列として読む。今ある種類の形は変わらない。
- `cue_target_of` はどちらも `Some(CueTarget::Balloon)`。
- `runtime.rs` の `step` は、`Choice { id, .. } | ChoiceBegin { id, .. }` を同じ腕で `PendingChoice { id, scope }` に積む。`ChoiceEnd` は何もしない。`Clear`・`ClearAll`・`seed_choices`・空の一覧では止まらない決まりは、今の処理がそのまま効く。
- **公開 API の申し送り**: `dola` は crates.io に公開しており、`CueCommand` は `#[non_exhaustive]` ではない。種類を 2 つ足すと、全部の種類を並べている利用者のコードは腕を 2 つ足すまでコンパイルできない。実装の PR で、`roadmap.md` の「次のリリースへの申し送り」に 1 項目足す（頭に、その時の最新の版を「`v{その版}` の後」の形で書く）。先例はアンカーの 2 種（`doc/anchor-compat.md` 3.2）。

### 文字の層（`areka-emo-text`）

#### OpenSpans

```rust
// state.rs
pub struct ChoiceSpan {
    // …今ある欄…
    /// 題を、範囲へ足された字から作るか（開きと閉じで囲む `\__q`・`\_a` は真、`\q` は偽）。
    pub gathered: bool,
}

pub struct ActorTextState {
    // anchor_open: Option<usize> を置き換える
    /// 種類ごとの、開いている範囲（`choices` の添字）。
    open: OpenSpans,
}

// state_anchor.rs
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct OpenSpans { anchor: Option<usize>, choice: Option<usize> }

impl ActorTextState {
    pub(super) fn span_begin(&mut self, kind: SpanKind, id: &str, references: &[String]);
    pub(super) fn span_end(&mut self, kind: SpanKind);
    pub(super) fn close_spans(&mut self);                       // 全部の種類
    pub(super) fn extend_open_spans(&mut self, clusters: &[&str]); // 範囲と題
    pub(super) fn extend_open_ranges(&mut self, n: usize);      // 範囲だけ（印）
    pub(super) fn anchor_is_open(&self) -> bool;
}
impl TextLayerState {
    pub(super) fn open_span(&mut self, kind: SpanKind, dest: &PlaceKey, id: &str, references: &[String]);
    pub(super) fn close_span(&mut self, kind: SpanKind, actor: &ActorKey);
}
```

- `ChoiceBegin` は `open_span(SpanKind::Choice, …)`、`ChoiceEnd` は `close_span(SpanKind::Choice, …)` を呼ぶ。開く前の閉じ直しと、宛先に関わらない閉じは、**同じ種類の印だけ**に当てる。`\_a` の開閉は範囲の選択肢の印に触れない。
- `extend_open_spans` と `extend_open_ranges` は、開いている印の両方を伸ばす。`Text`・`Choice`・印の 3 つの腕の、今の呼び出しの場所をそのまま使う。中の `\q` は、範囲を伸ばした後に自分の範囲を列へ足すので、範囲より大きい通し番号になる。
- `clear_content` は `open` を既定に戻す。`\c` の後の閉じは、開いた印が無いので何もしない（要件 7.2）。
- 下線を焼く `push_current_style` は `anchor_is_open` だけを見る。範囲の選択肢の字の見た目は変わらない（要件 4.3）。
- 箱で開いた範囲の途中で行き先がバルーンへ替わり、そこで `\c` が来ると、箱の範囲の印は残る。ただし今の `settle_scope_choices` が同じスコープの全部の場所を済みにするので、後から伸びても押せず、光らない（要件 7.1・7.2 の結果は保たれる）。
- `state.rs:351-354` の不変条件を「`\q` どうし、アンカーどうし、範囲の選択肢どうしは重ならない。範囲の選択肢とアンカーは `\q` を包んでよく、互いに重なってよい」に直す。テスト `choice_anchor_tests.rs:204` の名前と説明も合わせる。
- 開閉の記録は今の `debug!` に種類の欄を足す。空回しの写しでは出さない。

#### AppendTrim

- `start_append` は `anchor_end` の代わりに `close_spans` を呼ぶ。
- `trim_spans` の題の作り直しの条件を `span.kind == Anchor` から `span.gathered` に替える。`\q` の題は今のまま作り直さない。
- 字が 1 つも現れていない範囲は、字を切ったときは今の `partition_point` で列から外れる。字を 1 つも切らないときは `trim_spans` が呼ばれないので残る（例: `\__q[x]\w9あ\__q` の `\w9` の間に追記が始まったとき。「あ」はまだ届いていない）。そこで `start_append` は、切った数に関わらず、列の末尾から「`gathered` が真で、字の範囲が空」の範囲を外し、`settled` を列の長さまでに抑える。末尾からだけ外すので、通し番号と添字は一致したまま。題が空の `\q` は今のまま残す（`an_empty_span_at_the_end_stays_when_nothing_is_cut`）。
- 上の外し方は、字の無いアンカーの範囲にも当たる。もともと押せる行が無いので、見える動きは変わらない。
- `dola` の一覧には残る（要件 8.6 で認めた限り）。

#### SnapshotSync

**疑い（未確認）**: 当たりの写し `choice_snapshot` は、描き直したフレームでだけ作り直される（`actor_present.rs:564-600`）。追記で切るのはまだ見えていない字なので、`\C\e` や別のスコープだけに書く追記では絵が変わらず、切った字の入った古い題が写しに残りうる。残ると、押したときの Reference0 に、表示されなかった字が入る。アンカーでも同じことが起きうる。

- **先にテストを書く**: 本番の提示の道（`actor_frame_memo_tests.rs` の足場）で、範囲の途中まで見せたフレームの後に追記の合図を当て、もう 1 フレーム進めて `choice_hit_rows` の題を見る。期待は「現れていた字だけ」。`\__q` と `\_a` の 2 通り。
- **直し**: テストが失敗したら、`begin_append` の `apply_append` の直後に、写しの全部の行を状態と突き合わせる。通し番号の範囲が在れば `label` を写し、無ければ行を捨てる。矩形は変えない（見えている字は切られない）。
- テストが直しの前から通ったら、直しは入れず、テストだけを残して `research.md` に結果を書く。
- 題が伸びる側は直さない。新しい字が現れるフレームで必ず描き直され、写しの題もそこでそろうため。`\q` か印の直後の `Text` は、最初の字が合図の 50 ms 後に現れるので、その間だけ写しの題は前のまま（まだ見えていない字が入っていないだけ）である。`\__q[x]あ\q[い,y]うえ\__q` の題をテストで確かめる。

#### ActorHooks と LifecycleHook

- `actor.rs:507` と `talk_lifecycle.rs:343` の条件を `CueCommand::Choice { .. } | CueCommand::ChoiceBegin { .. }` に広げる。
- 選んだ時に開いていた範囲は、通し番号が済みの境目より前なので、後から伸びても済みのままである。

### 検査（`areka`）

#### CheckScript

`diagnose` は `judge_range_choices(reads.iter().map(|r| &r.instruction), |_| false)` を読み、`Instruction::RangeChoice(_) | Instruction::RangeChoiceEnd` の腕で、その位置の分を全部 `range_choice_point` で診断にする。ID の無い `\__q[]` は読みの印から `unreadable_argument` になる。旧形は `Choice` の腕に入り、何も出ない。

strict との違いは 1 つ残る。値が空の環境変数だけの範囲は、strict では空、`check_script` では「字が在る」になる（要件 10.2・10.5 のとおり）。

## Data Models

永続の形で変わるのは `CueCommand` の直列化だけで、種類の追加だけである。古い資産はそのまま読める。新しい種類を含む資産は、古い `dola` では読めない。ほかの型はプロセスの中だけの値である。

不変条件:

- `ChoiceSpan::ordinal` は列の添字に等しい。範囲の始まりは列の順に減らない（`trim_spans` の二分探索が使う）。
- 1 つの場所で開いている範囲は、種類ごとに高々 1 つ。`compile` が対にして出すので、全部の場所を合わせても種類ごとに高々 1 つ。
- 待ちの一覧に在って文字の層に押せる行が無いのは、要件 2.5 の行き先の替わりと、要件 8.6 の切り捨ての 2 つだけ。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| 閉じ無し・開き直し・迷子の閉じ・空の範囲 | 上の ScriptCompile の表 | `warn!` を崩れ 1 件につき 1 行 |
| 選択肢の送り先が無い、候補に無い ID | 今の `\q` と同じ | 今のまま |
| 開いた印の無い閉じ（`\c` の後など） | 無視する | `debug!` |

新しい panic は足さない。

## SSP Measurements（最初のタスク・要件 12.7）

`\__q` と旧形のコードを書く前に、Windows の PC で SSP の動きを測り、結果を `research.md` に書く。ここの答えは全部**仮**である。

**測り方**: SSP の MCP（`sakurascript`・`dump_balloon`・`get_status`・`get_log`）を使う。届いたイベントの名前と Reference をそのまま台詞で返す測り用のゴーストを `target\` の下に作り、リポジトリには入れない。選択肢を押すには本物のマウスが要るので、開発者の許しを得てから行う。どの台本も `\0\b[2]\![set,choicetimeout,20000]` を頭に付ける。

| # | 要件 | 測る台本（頭を除く） | 見る事 | 仮の答え | 外れたら直す所 |
|---|---|---|---|---|---|
| M1 | 2.1 | `あ\__q[OnMeasureA,r]いう\nえ\e` | 待ちに入るか。「え」を押して `OnMeasureA` が届くか | 表示の終わりまでが選択肢 | `compile.rs` の補い。閉じが無ければ選択肢にしないなら、`Unclosed` のときも開きを出さない |
| M2 | 2.2 | `\__q[OnMeasureA]あ\__q[OnMeasureB]い\__qう\__qえ\e` | 「あ」「い」「う」「え」のそれぞれで届くイベント | あ＝A、い＝B、うとえ＝ただの字 | **骨組みが変わる**: 入れ子なら、対の判定と `OpenSpans` を積み重ねの形にする |
| M3 | 2.5 | ① `あ\__q[OnMeasureA]\__qい\e` ② `あ\__q[OnMeasureA]\n\__qい\e` | `get_status` に選択待ちが出るか、時間切れが届くか | 待たない | `range_choice.rs` の空の判定と点 `RangeChoiceEmpty` を外す（小さくなる） |
| M4 | 2.6 | `\__q[OnMeasureA]あ\q[い,OnMeasureB]う\__q\e` | 3 つの字のそれぞれで届くイベントと、ホバーの見た目 | あとう＝A、い＝B | 範囲が勝つなら、写しに `gathered` を載せて `hit_choice_row` の順を変える（`areka-input` を触る）。`\q` が範囲を閉じるなら、対の判定で `Choice` も閉じと数える |
| M5 | 3.3 | `\__q[OnMeasureA]あ\nいうえお\_l[120,60]か\__q\e` | 1 行目の「あ」の右、「か」の左の空きを押したときと、ホバーの塗りの形 | 字の上だけ | **骨組みが変わる**: 全体を囲む四角なら、`choice.rs` の当たりとホバーの塗りの両方を、範囲ごとの 1 つの四角にする |
| M6 | 5.5 | `\__q[MeasureA,r]あ\nい%username\![*]\q[う,MeasureB]え\__q\e` | 「あ」を押して届く `OnChoiceSelectEx` の Reference0 | `あい（名前）うえ` | 含める字が違うだけなら `state_anchor.rs` の伸ばし方。台本の全部の字を最初から渡す必要があるなら**骨組みが変わる**: `ChoiceBegin` に題の欄を足す |
| M7 | 9.2 | ① `\q0[MeasureA][はい]\q1[OnMeasureB][いいえ]\e` ② `\q*[1][はい]\q[OnMeasureB][いいえ]\e` | それぞれを押して届くイベントの名前と Reference | ふつうの ID は `OnChoiceSelectEx`、`On` で始まれば同じ名前 | **骨組みが変わる**: ID と同じ名前のイベントを直に送るなら、旧形だという印を `dola` の `Choice` と kanade まで運ぶ |
| M8 | 9.3 | `A\q0[MeasureA][はい]B\q1[MeasureB][いいえ]\nC\e` | A・題・B・C の並びと行 | 題の直後で 1 回改行。続く `\n` も重なる | `Choice` の腕の `NewLine`。題の前でも改行するなら、`Choice` の前にも出す |

「骨組みが変わる」と書いた 4 つ（M2・M5・M6 の後半・M7）で違いが出たら、実装に入らず、開発者へ報告して設計を直す。ほかで違いが出たら、SSP に合わせて直すかを開発者に諮り、`requirements.md` の裁定と右の欄の所だけを直す。

## Testing Strategy

時刻は全部注入し、実時計、画面の操作、SHIORI に頼らない。本番の提示の道を通すテストは、今と同じく実機の GPU を使う。

### 単体

- **読み**（`decode_range_choice_tests.rs`）: 開きと閉じ、付随する引数の空のトークン、`"` の括りと `\]`、`\__q["script:\j[https://example.com/]"]`（1.1〜1.3）。`\__q[]` だけに印、`\__q[,a]` と `\__q[""]` には印が無い（1.6）。`UnknownTag` の印が付かない（1.5）。旧形 4 綴り、空の題、題の中の `%` と `\`、範囲が綴りの全体を覆うこと（9.1・9.4）。`\q*[ID]`・`\q10[ID][題]`・`\q[題]`・`\q[][題]` は今と同じ（9.7）。
- **判定**（`range_choice_tests.rs`）: 崩れ 3 種と `\e`・`\-` の後ろ（2.1〜2.4）。空の範囲は「空の範囲の判定」の表の行ごとに 1 例と、`\1` で書いた字だけ、`\1\c`、値が空の環境変数、`\q[,ID]` だけ（2.5・7.3）。`\__q[x]あ\_a[y]い\__qう\_a` で、どちらの判定も空（2.7）。同じ位置の順。
- **組み立て**（`compile_range_choice_tests.rs`）: 合図の列と時刻、補いの閉じが区切りの前に在ること（7.4）、`\q` の無い台本で区切りが 1 つ出ること（6.1）、空の範囲だけの台本で合図が 0 件のこと、`\*` と `choicetimeout`（6.4）、旧形の `Choice` → `NewLine`（9.3）、警告が崩れ 1 件につき 1 行のこと、strict の控えの順と範囲（10.5）。
- **追記の頭**（`append_tests.rs`）: `\C\__q[x]あ\__q` で ID が載る。空の範囲の ID は載らない（8.2）。
- **再生機**（`runtime_test_choice_delivery_tests.rs`・`runtime_test_carried_choices_tests.rs`）: `ChoiceBegin` だけで区切りに止まる、`Clear` で外れる、違うスコープの `Clear` では外れない（6.1・7.1・7.3・8.7）。直列化の往復と、`references` のキーの有無（`command_tests.rs`）。
- **範囲と題**（`state_anchor_tests.rs`）: 複数の `Text`・改行・`\_l`・環境変数・印・中の `\q` での範囲と題（5.5・3.7）。違うスコープと箱へ出た字（3.6）。`\c` の後（7.2・7.3）。アンカーとの重なり 3 通りで、範囲と下線が互いに影響しない（2.7・4.3）。
- **当たりの行**（`choice_anchor_tests.rs`）: 3 行にわたる範囲、折り返し、`\_l` の飛び、部分表示、縦書き 2 方向（3.1〜3.4・3.8）。範囲の中の `\q` と旧形が別の行になり、`hit_choice_row` で `\q` が勝つ（2.6・9.6。当たりの順は `balloon_pure_core_tests.rs`）。範囲の強調が全部の行に付き、`\q` の強調は `\q` だけに付く（4.1・4.5）。
- **追記の始まり**（`state_append_tests.rs`・`actor_append_tests.rs`）: 途中で切った範囲の終わりと題、`\q` の題は変わらない、1 字も現れていない範囲が消える（字を切ったときと、`\w9` の間で切る字が無いときの両方）、足した字が入らない（8.3〜8.6）。写しの題（SnapshotSync）。
- **済み**（`actor_choice_settle_tests.rs`）: 選んだ後に届いた範囲が済みになる（8.8）。選んだ時に開いていた範囲が、伸びた後も済みのまま（5.7）。
- **時間切れの起点**（`talk_lifecycle_choice_tests.rs`）: `ChoiceBegin` で `ChoiceShown` が 1 回（6.5）。
- **ホバーと押下**（`balloon_hover_flag_tests.rs`・`balloon_pressed_tests.rs`・`shell_box_handler_tests.rs`）: 同じ通し番号の 2 行の間で注入し直さない（4.4）、外で消える（4.2）、どちらの行でも同じ選択が 1 回（5.1）、右と中のボタンでは選ばない（5.8）。

### 層をまたぐテスト（`range_choice_tests.rs`・今の `ScriptRig` を使う）

1. 正典の記述例 `\__q[OnTest,testreference]間にさくらスクリプトも挟める。\n改行、\_l[50,50]カーソル移動も可能\__q`: 全部の行を順に別の起動で押し、`OnTest` の Reference0 が `testreference`（12.2・3.1・5.3）。
2. `\__q[x,r]…\__q` だけの台本: `choosing` → 押下 → `OnChoiceSelectEx`（題・ID・`r`）→ 204 で `OnChoiceSelect`（5.2・6.5）。`script:` の ID（5.4）。
3. 待ちの前の押下が捨てられ、待ちの後に押し直せる（5.6）。時間切れで `OnChoiceTimeout`（6.3）。待ちの間の終了（6.6）。中断の後は選べない（7.6）。次の台本で残らない（7.5）。
4. 待ちの範囲に `\C` を続け、追記の範囲の途中で前の範囲を押す場合と、追記の範囲を押す場合（8.1・8.2）。追記の終わりからの時間切れ（8.9）。どちらも `\q` を含まない台本で行う（12.3）。
5. 旧形の選択肢 2 つの台本: 見える字、改行、押下のイベント（9.1〜9.3・9.5）。

### 文書の表を読むテスト

`strict_judges_tests.rs` は `areka-tools.md` の表を読み、検出点の名前と数、台本ごとの記録の数、行数（今は種類 11・診断 17）を突き合わせる。**点を足すコミットで、文書の 3 つの表と数も一緒に変える。** 分けると赤になる。3 行目（旧形）は読みを変えるコミットで、10 行目は点を足すコミットで替える。`check_script_judge_tests.rs` には足した行ごとのテストを置く（10.1〜10.4）。

### 直す今のテスト（要件 12.5）

- `areka-parsers`: `parse_bare_tag_tests.rs`（10 綴りの一覧から `__q` を外す・`choice_range_pair_shows_only_the_body`・`input_of_bracketless_tags_only_yields_no_text`・205 行）、`parse_noted_tests.rs`（`folded_legacy_q_span_covers_both_brackets`・170-171 行・`raw_iff_unknown_tag_or_unclosed` の材料）、`validation_tests.rs`（旧形の 4 本）、`decode_tests.rs`（`legacy_double_bracket_q_star_to_raw`・`lenient_passthrough_never_aborts_keeps_valid_neighbors`）。
- `Choice { … }` を直に組む所（`areka-parsers` の 10 か所・`areka-sakura` の `compile_arm_tests.rs` の 8 か所）に `line_break: false` を足す。
- `ChoiceSpan { … }` を直に組む所（`areka-emo-text` のテスト。`state_anchor_tests.rs`・`state_cue_apply_tests.rs`・`choice_test_support.rs`・`viewbox_draw_*` ほか）に `gathered` を足す。
- `areka-sakura` の `append_tests.rs` の `head_agrees_with_the_compiled_talk`: 数える合図に `ChoiceBegin` を足し、範囲・空・開き直し・閉じ無しの台本を加える（追記の頭の読みと `compile` の答えがそろうことを守るテスト）。
- `strict_tests.rs`（点の数と文面の一覧）、`check_script_judge_tests.rs` の `row03_legacy_two_bracket_q`。

### 実機の確かめ（要件 12.6）

`target\` の下に配布物と同じ並びのフォルダを作って行う。普通のバルーンとシェルの中の箱のそれぞれで、2 行にわたる範囲のどちらの行を押しても同じイベントが届くことを記録する。本物のマウスの操作は開発者の許しを得てから行う。

## Documents and Ledger（実装のときに行う）

| 文書 | 変えること | 要件 |
|---|---|---|
| `doc/ssp-mcp/areka-tools.md` の `diagnostic-kinds` | 4 行を足す（`unpaired_tag` 3・`ignored` 1）。`ignored` の文面が 2 つになるので、今の行の「場合」を「まだ効かない」、足す行を「空の範囲」にする。`unpaired_tag` の 3 行の「場合」は、アンカーの行と取り違えないよう「範囲の選択肢の閉じが無い」「範囲の選択肢が開いている間の新しい開き」「範囲の選択肢が開いていない所の閉じ」とする。`strict_judges_tests.rs` の `case_of` に 12 行目と足した行を足す | 10.6 |
| 同 `diagnostic-rows` | 3 行目を「題の無い旧形」（`\q*[ID]`／`\q*[ID][題]`）に替える。10 行目の「出る台本」に `\__q[]あ\__q` を足す。末尾に 4 行（下の表）を足す | 10.6 |
| 同 `strict-points` | 4 行を足す。赤と緑の台本は下の表 | 10.6 |
| 同 ⑷「診ていないもの」 | `\e`・`\-` より後ろを診ない物に、`\__q` の対の崩れと空の範囲を足す | 10.6 |
| 同 表の下の説明（126-128 行） | 行の番号と、`\__q` の判定の関数名 `judge_range_choices` | 10.6 |
| `doc/ukadoc-coverage/ledger/sakura-script.toml` の `_5c__q_5bID_2c..._5d:1`（4013 行） | `implemented`・持ち主 `range-choice-tag`。壊れ方とログを今の動きに直す（「debug! 記録」は今の `warn!` とも違う）。`balloon-inline-image` の着地の前なら、範囲の中の画像がまだ押せないと書く | 11.1, 11.4 |
| 同 旧形の行（5393 行） | `alias` のまま、注記を「タイトルだけの選択肢になり、直後で改行する」に直す | 11.2 |
| 同じフォルダの `roadmap-draft.md` の `owner_count` 、`briefing.md` の状態ごとの数、作り直す報告（`briefing-sakura-script.md`・`linkage.md`） | 登記は着手のとき。作り直しは `doc/ukadoc-coverage/README.md` の手順 | 11.5 |
| `doc/compat-architecture.md` §8 | 小見出し「範囲の選択肢（`\__q`）と旧形の選択肢」を足し、裁定（2.1〜2.3・2.5〜2.7・3.3・3.6・5.5・7.2・8.6・9.2〜9.4）を、討議と測りの根拠つきで表にする。要件 2.5 の行き先の替わりと、8.6 の待ちが残る限りも書く。263 行目の「所有先未定」から `\__q` を外す | 11.3 |
| `doc/anchor-compat.md` 3.1（「同じ種類の範囲は重ならず」）と、型の名前・関数の名前を引く行 | 今の形に直す。D-7 は `pair_anchors` のままなので変えない | 11.3 |
| `.kiro/steering/roadmap.md` の「次のリリースへの申し送り」 | `dola` の `CueCommand` に 2 種の追加 | — |

足す 4 行の台本（`diagnostic-rows` と `strict-points` で共通）:

| 点 | 出る台本 | 出ない台本 |
|---|---|---|
| `RangeChoiceUnclosed` | `\__q[x]あ` | `\__q[x]あ\__q` |
| `RangeChoiceReopened` | `\__q[x]あ\__q[y]い\__q` | `\__q[x]あ\__q\__q[y]い\__q` |
| `RangeChoiceStrayClose` | `\__q` | `\__q[x]あ\__q` |
| `RangeChoiceEmpty` | `\__q[x]\__q` | `\__q[x]あ\__q` |

`main` に設計が入っている `seriko-missing-surface-default` は種類の表を 1 行増やし、`font-size-keywords` は 12 行目の台本を替える。どちらも行の番号を変えない。上の行数は、着地している物に足す形で数え直す。

## ほかの spec との合わせ方

2026-12-23 の `origin/main`（`a083c2d`）で、`parallel-visual-script`・`talk-fast-forward`・`talk-flow-tags`・`balloon-inline-image`・`choice-marker-styling` に `design.md` は無い（前の 2 本は `provisional-design.md` だけ）。従うべき決めはまだ無いので、次の形を渡す。

| 相手 | この spec が渡す物 | 先に相手が着地していたら |
|---|---|---|
| `parallel-visual-script`・`talk-fast-forward`・`talk-flow-tags` | `scan` に足すのは、始めの判定 1 回、腕 2 つ、終わりの補いだけ | 相手の `scan` の形に腕を合わせる。区間ごとに合図の列を分ける形なら、判定は主の流れの命令の列に 1 回当てる |
| `balloon-inline-image` | 画像の命令を `fills_range` に足せば、画像だけの範囲が空でなくなる。範囲は `extend_open_ranges(1)` で伸ばし、題には足さない（印と同じ） | この spec が `fills_range` に画像の命令を入れる |
| `choice-marker-styling`・`link-context-copy`・`balloon-link-hover` | 範囲の選択肢は `SpanKind::Choice` で届く。`choice.rs` は変えない | コードに変える所は無い。`link-context-copy` は先に着地するので、範囲の選択肢の右クリックのテストをこの spec が足す（タスク 6.1） |
| `click-wait-tag` | `\x` の後の消去は、空の判定の `\c` と同じに扱う | この spec が判定に足す |

## 着手のときの確かめ

1. `/kiro-validate-design range-choice-tag` で、今のコードとのずれを確かめる。行番号、行数、種類の並び、上の 5 本の設計の有無を引き直す。
2. 台帳の `owner` と `owner_count` を登記する。
3. SSP の測り（M1〜M8）を行い、結果を `research.md` に書く。骨組みが変わる違いがあれば止める。
4. その後で、読み → 判定 → `dola` → 組み立てと strict（文書の表と一緒に）→ 文字の層 → 時間切れの起点 → 層をまたぐテスト → 台帳と互換の記録 → 実機の順に進める。`dola` の種類を足すコミットでは、全部の種類を並べた 4 か所も一緒に直す。`Instruction` の種類を足すコミットでは、`compile.rs` と `check_script_judge.rs` の全部の種類を並べた `match` も一緒に直す。

タスク数の見込みは 13〜18。

## 設計の討議で決まったこと（2026-12-23）

開発者が 5 件の議題を推奨案で一括承認した。

1. **ID を空文字列で書いた旧形 `\q[""][題]`**: 引数が 1 つ在るので旧形と読み、ID が空の選択肢にする（`\q[題,""]` と同じ）。`\q[][題]` は今と同じ（要件 9.7）。
2. **空の範囲の診断の種類**: `ignored` を使う。種類は増やさず、理由は文面で示す。
3. **閉じ無しと空が重なる `\__q[x]`**: 警告と診断を 2 件出す。
4. **写しの題の直し**: アンカーにも効かせる。疑いがテストで確かめられた場合だけ直す。
5. **互換の記録の置き場**: 新しい文書を作らず、`doc/compat-architecture.md` §8 の小見出しに表で置く。

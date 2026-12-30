# 技術設計: talk-flow-tags

> 基準の版は `02d1428`（2026-12-23。ソースは `origin/main` の `42f78cf` と同じ）。行番号と行数はこの版の物。コードを読んで書いた設計で、ビルドもテストも SSP の測りもしていない。確かめていない点には「未確認」と書く。

## Overview

**Purpose**: 台詞の流れを変えるさくらスクリプトのタグ 9 つ（`\_s`・`\_s[ID,…]`、`\_n`、`\__w[時間]`・`\__w[clear]`、`\4`、`\5`、`\![set,autoscroll,…]` の 2 つ、`\_?`、`\_!`）を、ukadoc の文のとおりに働かせる。

**Users**: 声をそろえる掛け合い、折り返さない顔文字、音に合わせた待ち、相方との距離を台本に書くゴーストの作者と、そのゴーストの利用者。

**Impact**: 今は `\!` で始まらない 7 つが「知らないタグ」として捨てられ、`autoscroll` は拾う担当がいない。この設計は、字句・命令・組み立て・文字の層・窓の移動の 5 段に少しずつ足す。dola の合図の型と時計、依存するクレートは変えない。

### Goals

- 要件 1〜10 を満たす。ただし 1.7、4.7 のテスト、2.10 の片方は、要件に書かれたとおり後から着地する側が受け持つ。
- 9 つのタグを含まない台本では、合図の列も字の位置と時刻も今と同じにする。
- SSP で測って仮の答えが違ったとき、直す所が 1 か所で済むようにする。

### Non-Goals

- `\_q`、`\t`、`\x` の働き、`\__w[animation,ID]`、2 人が違う台詞を同時に話すこと。
- `\![move]` の式と時間のオプション、手動の送りの操作と量、矢印の絵の変更。

## Boundary Commitments

### This Spec Owns

- 命令 `Instruction::SyncSpeech`・`WaitFromBase` と、字句 `Token::Verbatim`（素通しの区間）。
- 運搬名 `\_s`・`\_n`・`\4`・`\5` の合図と、その意味。
- 組み立ての間の「話し手の組」（`Speakers`）と「待ちの基準」（`WaitBase`）。
- 字ごとの「折り返さない」の印（`TextItem::Glyph` の欄 `no_wrap`）と、それを配置と区切りが読む決まり。
- 自動の送りの停止（`PlaceScroll` の `Hold`）。
- 相手のスコープからの行き先の計算（`partner_step.rs`）と、`\4`・`\5` を預からない決まり。
- 検出点 `VerbatimUnclosed`・`LegacyVerbatimUnclosed`。網羅台帳の 9 行と互換の記録の行。

### Out of Boundary

- 窓を書く処理（`land_instant`・`land_move`・吸着・バルーンの追従）。`\4`・`\5` は行き先を求めて渡すだけにする。
- 折り返しの式と禁則（`wrap.rs`・`text-typesetting` の計画）。区間の中で呼ばないだけにする。
- 時刻の式 `chunk_reveal_offsets`、dola、kanade、`areka-input`。1 行も変えない。
- バックログの置き場と受け口の作り（`backlog-canon-store`）。

### Allowed Dependencies

- クレートの依存は足さない。向きは今のまま: `areka-parsers`・`dola` → `areka-sakura` → `areka-emo-text`・`areka-seriko` → `areka-runtime` → `areka`。左の層は右の層の名前を知らない。
- `areka-emo-text` に新しいファイルを足さない（テストも）。`lib.rs` の一覧を触らずに済み、「1 ウェーブに 1 本だけの席」も使わない。
- `partner_step.rs` の計算の部分は `World` を読まない。

### Revalidation Triggers

- `Instruction`・`ReadNote`・`TextItem` の種類か欄を足すとき。
- `scan`（`compile.rs`）の字の腕か、`offset` を進める腕を変えるとき。
- 運搬名 `\_s` の引数の意味を変えるとき（読み手は文字の層・口の動き・バックログ）。
- `PlaceScroll` の手動の位置の決まりか、`TalkEnded` を当てる順を変えるとき。
- SSP の測りで、`\5` の止まる位置が窓の端でないと分かったとき。

## Architecture

### Existing Architecture Analysis

- 走査の本体 `lexer.rs:158` の `scan` を、読み手・環境変数の置き換え・プロパティの名前集めが共有する。ここで素通しの区間を読めば、3 つとも同じに働く。
- 組み立ては `compile.rs:145` の `scan` が `scope` と `offset` で進む。合図は 1 人宛てで、同じ時刻の合図は積んだ順に配られる。
- 字の現れる時刻は、文字の層（`state.rs:318`）と口の動き（`areka-seriko/src/talk.rs:113`）が、同じ式で別々に求める。追記の後の最初の字を「塊の頭から」にする仕組みが両方に在る（`restart_at`、`places[..].1 = None`）。
- 配置は毎フレーム、項目の列から組み直す。先読みは区間の全文と届いた項目を値で比べる（`lookahead.rs:109`）。
- 窓の移動の相は、文字の相より前に同じフレームで走る（`frame.rs:310`、`run_text_phase`）。瞬時の移動と同じ時刻の字は、同じフレームで現れる。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Lexer[parsers lexer verbatim] --> Decode[parsers decode]
    Decode --> Compile[sakura compile]
    Decode --> Check[check script judge]
    Flow[sakura talk flow] --> Compile
    Compile --> Player[dola CuePlayer]
    Player --> Text[emo text state]
    Player --> Mouth[seriko talk feed]
    Player --> MoveSink[runtime move sink]
    Text --> Layout[emo text layout]
    Text --> Scroll[emo text scroll hold]
    MoveSink --> Hold[runtime move hold]
    Hold --> Partner[runtime partner step]
    Partner --> Land[existing instant move]
```

**採った形**: 腕は今のファイルに足し、計算と状態は新しいファイルに置く（`research.md` 10 節の案 C）。`compile.rs` を触る設計済みの spec が 6 本あり、`scan` の変更を小さくするため。

| # | 判断 | 理由 | 採らなかった案 |
|---|---|---|---|
| 1 | 素通しの区間は字句 `Token::Verbatim` にし、`decode` で字と印に直す | `\q[ID]\_?[題]\_?` が旧形の選択肢に化けない。診断の位置も区間だけになる | 字のトークンのまま。新しい命令にする |
| 2 | `\_s` の区間を、組を引数に持つ合図 `\_s` で知らせる | 1 字のずれとバックログの両方を 1 つの合図で直せる | 同じ時刻・同じ字の合図から推定する（`\0前\_sあ\_s` で、もう足した字を取り消す処理が要る） |
| 3 | 1 字のずれは、合図 `\_s` を受けた所で「次の字は塊の頭から」にしてそろえる | 追記の仕組みがそのまま使え、受け手に区間の状態が要らない | 式を変える（区間の外の台本も変わる） |
| 4 | 「折り返さない」は字の項目の欄 `no_wrap` に持つ | 先読みの照合、追記の切り、場所ごとの違いが追加なしで合う。直し忘れをコンパイラが知らせる | 入切の項目を足す。字ごとの列を別に持つ |
| 5 | 停止は場所ごとの `PlaceScroll` に持ち、台本の終わりで「届いた字の数まで」の保留に替える | 終わりと同じフレームの最後の字でも、中断の後に現れる残りの字でも動かない | 提示の後に解く（中断の後の字で動く） |
| 6 | `\4`・`\5` は、行き先を画面の座標で求め、今の位置との差を今の瞬時の移動へ渡す | 吸着、バルーンの追従、動いている途中の移動の扱いが `\![move]` と同じになる | 移動の処理をもう 1 つ書く |
| 7 | `\4`・`\5` は預からない | 要件 5.11・5.12。当てる時点の画面だけで決まる | `\![move]` と同じに預かる（後で突然動く） |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の読み | `areka-parsers`・`areka-sakura`（今のまま） | 字句、命令、合図の列 | 依存は変えない |
| 表示 | `areka-emo-text`・`areka-seriko`（今のまま） | 折り返し、送り、字の時刻 | 依存は変えない |
| 窓 | `areka-runtime`・`areka-placement`（今のまま） | 相手からの行き先 | 依存は変えない |
| 検査 | `areka`（MCP）・`areka-sakura` の strict | 診断 | 文書の表と同じコミットで変える |

## File Structure Plan

行数の上限は 1 ファイル 1,000 行（`crates/log-capture-kit/tests/file_length_guard_test.rs`）。「後」はこの spec だけを足した見込みで、着手時に測り直す。

### 新しいファイル

```
crates/areka-sakura/src/talk_flow.rs                     # Speakers と WaitBase、書き損じの警告（約 170 行）
crates/areka-sakura/src/talk_flow_tests.rs
crates/areka-sakura/src/compile_talk_flow_tests.rs       # \_s・\__w・\_n・\4 の合図の列と時刻（compile.rs に登録）
crates/areka-parsers/src/sakura/lexer_verbatim_tests.rs  # 素通しの区間（lexer.rs に登録）
crates/areka-parsers/src/sakura/decode_talk_flow_tests.rs # 命令と印（mod.rs に登録）
crates/areka-runtime/src/frame/partner_step.rs           # 相手からの行き先と適用（約 170 行）
crates/areka-runtime/src/frame/partner_step_tests.rs
crates/areka/src/runtime_tests/talk_flow_tests.rs        # 台本から字・窓・送りまで（spine.rs に登録）
```

### Modified Files

| ファイル（`crates/`） | 今 → 後 | 変えること |
|---|---|---|
| `areka-parsers/src/sakura/model.rs` | 189 → 250 | 命令 2 種、`SyncSpeech`・`BaseWait`・`VerbatimTag`、`ReadNote` 3 種、運搬名 3 つ |
| `areka-parsers/src/sakura/lexer.rs` | 509 → 560 | `Token::Verbatim` と `scan` の読み分け |
| `areka-parsers/src/sakura/decode.rs` | 494 → 565 | 腕と、説明の例に在る `\_n` の直し |
| `areka-parsers/src/sakura/mod.rs` | 55 → 60 | 再公開とテストの登録 |
| `areka-sakura/src/contract.rs` | 102 → 112 | 運搬名 `SYNC_TAG_CARRIER` |
| `areka-sakura/src/compile.rs` | 667 → 745 | 腕、字の相手の列、空の台本の条件、`surface_follows` |
| `areka-sakura/src/drive.rs` | 794 → 802 | 閉じの無い素通しの区間の警告 |
| `areka-sakura/src/strict.rs` | 250 → 290 | 検出点と文面 |
| `areka-sakura/src/lib.rs` | 54 → 57 | 宣言と再公開 |
| `areka-emo-text/src/state.rs` | 797 → 822 | `no_wrap` の欄、区間の入切、合図の腕 2 つ |
| `areka-emo-text/src/state_append.rs` | 144 → 168 | 入切の戻し、`rest_of_run`、次の字を塊の頭から始める処理 |
| `areka-emo-text/src/segment.rs` | 748 → 765 | 折り返さない字で塊を終わらせる |
| `areka-emo-text/src/layout_scan.rs` | 532 → 534 | 印を字の腕へ渡す |
| `areka-emo-text/src/layout_scan_glyph.rs` | 199 → 212 | ③ と ③' の前の判定 |
| `areka-emo-text/src/layout_line_ops.rs` | 118 → 118 | パターンに `..` |
| `areka-emo-text/src/scroll_marker.rs` | 318 → 425 | `Hold` と、停止の間の決まり |
| `areka-emo-text/src/actor_scroll.rs` | 217 → 285 | 停止・解除・終わりの口、引数の読みと警告 |
| `areka-emo-text/src/actor.rs` | 888 → 896 | 層に 1 つの停止の印、`apply_cue` から口を呼ぶ |
| `areka-emo-text/src/actor_held.rs` | 164 → 165 | `TalkEnded` の腕から終わりの口を呼ぶ |
| `areka-emo-text/src/actor_append.rs` | 136 → 138 | 追記の始まりで停止を捨てる |
| `areka-emo-text/src/actor_present.rs` | 962 → 965 | 停止中に初めて使う場所を止めて始める 1 行だけ |
| `areka-emo-text/src/actor_fade.rs` | 150 → 160 | 描画範囲の遠辺を超えた字を動かさない |
| `areka-seriko/src/talk.rs`・`looper_trigger.rs` | 213 → 222・387 → 399 | 合図 `\_s` で組の次の字を塊の頭から始める |
| `areka-runtime/src/move_cue.rs` | 724 → 762 | `PartnerStep`、`PositionCue::Partner`、受け口の腕 |
| `areka-runtime/src/move_cue_place.rs` | 374 → 374 | `window_rect` を `pub(crate)` にする |
| `areka-runtime/src/frame.rs` | 608 → 610 | `partner_step` の宣言 |
| `areka-runtime/src/frame/move_hold.rs` | 562 → 582 | `Partner` を預からない。`ShownRatioSource::visible` |
| `areka-runtime/src/frame/timed_window.rs` | 658 → 680 | 着いている移動を先に着かせる口 `settle_until` |
| `areka-runtime/src/frame/drain_resnap.rs` | 973 → 979 | 腕 1 つ（`partner_step` を呼ぶだけ） |
| `areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs` | 462 → 474・192 → 206 | 表の 5 行と見本 |
| `areka/src/mcp/check_script_judge.rs` | 155 → 178 | 新しい命令の腕、`\e` より後ろの閉じ忘れを出さない |
| `areka/src/runtime_tests/spine.rs` | 779 → 781 | テストの登録 |

- `compile.rs` は、設計済みの `range-choice-tag`（+93）・`backlog-canon-store`（+38）・`balloon-break-position`（+37）・`balloon-inline-image`・`check-script-arg-checks`・`sakura-time-critical`（各 13〜20）が全部先に入ると 960 行前後になる。着手時に 950 行を超える見込みなら、選択待ちの時間の読み（`choice_timeout_of`〜`parse_choice_timeout`・約 70 行）を新しい `choice_timeout.rs` へ移してから始める。
- `drain_resnap.rs` は `balloon-canon-residue` も触る。6 行より多くは足さない。
- `TextItem::Glyph { text }` と書くテストは 13 か所（emo-text 9・ほかのクレート 4）ある。`..` を足す。

文書と台帳は「Documents and Ledger」に書く。

## System Flows

### 同時発話の区間

`\0\![*]\_sあ\q[い,x]う\_sえ` の合図。`offset` は 1 人分だけ進む。

| 時刻 | 合図（相手） | 受け手がすること |
|---|---|---|
| 0 | `\![*]`（0） | スコープ 0 に印。前の字の時刻が 0 になる |
| 0 | `\_s[0,1]`（0 固定） | スコープ 0 と 1 の次の字を、塊の頭から始める |
| 0 | `Text あ`（0）・`Text あ`（1） | どちらも 0 ms に現れる |
| 50 | `Choice い`（0） | 今のスコープだけ |
| 50 | `\_s[0,1]`（0 固定） | `\q` でずれた分をそろえ直す（組は同じ） |
| 50 | `Text う`（0）・`Text う`（1） | どちらも 50 ms に現れる |
| 100 | `\_s`（引数なし・0 固定） | 区間の終わり |
| 100 | `Text え`（0） | 今のスコープだけ |

### 自動の送りの停止

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> On: disable
    On --> Off: enable or next talk or append
    On --> Ending: talk ended
    Ending --> Off: delivered glyphs all shown
    Ending --> Off: new glyph or next talk or append
```

- `On` は「止めた時に見えていた字の数」を持つ。止めた後の最初の提示で、その字の数で決まる先頭の行を手動の位置にする。
- `Ending` は「届いた字の全部の数」を持つ。その数までは、字が現れても手動の位置を捨てない。
- `Off` へ移っても手動の位置は残る。ただし `enable` と次の台本は手動の位置も捨てる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces |
|-------------|---------|------------|------------|
| 1.1 | 台本の終わりで区間と停止を終える | ScriptCompile, ScrollHold | 走査が `\e`・`\-` で止まる・`Hold::Ending` |
| 1.2 | 次の台本へ引き継がない | ScriptCompile, NoWrapState, ScrollHold | `Speakers`・`WaitBase` は台本ごと・`ClearAll` の腕 |
| 1.3 | 追記でも同じ | NoWrapState, ScrollHold | `apply_append`・`begin_append` |
| 1.4 | 残した字の行を変えない | NoWrapState | 字が `no_wrap` を持つ |
| 1.5 | タグを字にしない | TagDecode, VerbatimLexer | 腕が在る |
| 1.6 | `\e` の後ろは働かない | ScriptCompile | 今の `break` |
| 1.7 | `\![embed]` の続きへ引き継ぐ | ScriptCompile, NoWrapState, ScrollHold | 「相手の文書へ足す文」 |
| 2.1 | `\_s` は 0 と 1 | TalkFlow | `Speakers::apply` |
| 2.2 | 並べた番号・重なりは 1 回 | TagDecode | `SyncSpeech::Group` |
| 2.3 | 同じ時刻・組の外へ出さない | ScriptCompile, ChunkAlign | `everyone`・合図 `\_s` |
| 2.4 | 時間は 1 人分 | ScriptCompile | `offset` を 1 回だけ進める |
| 2.5 | 全員に当てる命令 | ScriptCompile | 「相手の表」 |
| 2.6 | 今のスコープだけの命令 | ScriptCompile | 同上 |
| 2.7 | スコープの切り替え | TalkFlow | `Speakers::switch` |
| 2.8 | `\_s` で閉じる | TalkFlow | `Speakers::apply` |
| 2.9 | `\_s[ID,…]` で始め直す | TalkFlow | 同上 |
| 2.10 | バックログは 1 行 | ScriptCompile | 合図 `\_s` の組・「ほかの spec との合わせ方」 |
| 2.11 | まだ出ていない相手 | ScriptCompile | `SCOPE_TAG_CARRIER` |
| 2.12 | 口の動き | ChunkAlign | 今の `observe_talk_cue` |
| 2.13 | 読めない番号 | TagDecode, TalkFlow, StrictPoints | `skipped`・`ReadNote` |
| 2.14 | `\_s[]` | TagDecode | `SyncSpeech::Toggle` |
| 3.1 | 自動で改行しない | NoWrapLayout | ③・③' の前の判定 |
| 3.2 | `\n`・`\_l` は同じ | NoWrapLayout | ほかの腕を変えない |
| 3.3 | はみ出しを見せない | NoWrapLayout, MotionStop | 今の面の大きさと `cut_to`・`line_fades` |
| 3.4 | 見えない字も数える | NoWrapState | 項目・時刻・範囲は今のまま足す |
| 3.5 | 見えない部分は押せない | NoWrapLayout | 今の `to_window_physical`（`choice.rs:402-411`） |
| 3.6 | 行の途中で終わる | NoWrapLayout | 次の字は新しい塊の頭で、今の判定を通る |
| 3.7 | 全部のスコープ | NoWrapState | 入切は層に 1 つ |
| 3.8 | 最初から最後の位置に | NoWrapState | 先読みの全文も同じ印を持つ |
| 4.1 | 足りない分だけ待つ | TalkFlow, ScriptCompile | `WaitBase::remaining` |
| 4.2 | 過ぎていれば待たない | TalkFlow | 同上（0 なら合図を出さない） |
| 4.3 | 経過に含める物 | ScriptCompile | `offset` |
| 4.4 | 始まりに置く | TalkFlow | 初めの値 0 |
| 4.5 | `\__w[clear]` | TalkFlow | `WaitBase::reset` |
| 4.6 | `\c` では置き直さない | ScriptCompile | `Clear` の腕を変えない |
| 4.7 | `\x` の後 | TalkFlow | `WaitBase::reset` を `\x` の腕が呼ぶ |
| 4.8 | 読めない引数 | TagDecode, TalkFlow | `BaseWait::Unreadable`・警告 |
| 4.9 | `\__w[animation,ID]` は今のまま | TagDecode | 素通しの腕 |
| 4.10 | `--event` の止まりは数えない | ScriptCompile | 今の `WaitForRelease` は `offset` を進めない |
| 4.11 | パラレルの流れの中 | TalkFlow, ScriptCompile | 流れごとの `WaitBase` |
| 5.1 | 離れる距離 | PartnerStep | `partner_left` |
| 5.2 | 空きを 0 にする | PartnerStep | 同上 |
| 5.3 | 接していれば動かない | PartnerStep | 同上（`None`） |
| 5.4 | 相手 | PartnerStep | `partner_of` |
| 5.5 | 中心が同じとき | PartnerStep | `partner_left` |
| 5.6 | 終わってから字 | PartnerApply | 相の順（窓 → 文字） |
| 5.7 | 瞬時 | PartnerApply | 長さ 0 の合図・`instant_move` |
| 5.8 | 縦と相手を動かさない | PartnerApply | `y: Fix`・`ignore_sticky_window: true` |
| 5.9 | バルーンの追従 | PartnerApply | 今の `land_instant` |
| 5.10 | 画面の端 | PartnerStep | `partner_left` |
| 5.11 | 表示されていない相手 | PartnerApply, PositionHold | `visible`・預からない |
| 5.12 | 着いた時点の窓 | PartnerApply | `window_rect` |
| 6.1 | 動かさない | ScrollHold | `Hold::On` |
| 6.2 | 全部のスコープ | ScrollHold | 層の印・運搬の相手は 0 固定 |
| 6.3 | 手動の送り | ScrollHold | `step`・`wheel` |
| 6.4 | 位置を保つ | ScrollHold | `observe_visible` |
| 6.5 | 新しい側の矢印 | ScrollHold | `marker_visibility` |
| 6.6 | `enable` | ScrollHold | `resume_autoscroll` |
| 6.7 | 終わりで動かさない | ScrollHold | `Hold::Ending` |
| 6.8 | `\c` | ScrollHold | `forget(Cleared)` |
| 6.9 | 追記の字 | ScrollHold | `begin_append` で `Off`・今の `observe_visible` |
| 6.10 | 読めない第 2 引数 | ScrollHold | 警告 |
| 7.1 | 中のタグを字にする | VerbatimLexer | `Token::Verbatim` |
| 7.2 | `%`・`\\`・`\%` | VerbatimLexer | 原文の切り出し |
| 7.3 | 同じ綴りだけで閉じる | VerbatimLexer | 同上 |
| 7.4 | ふつうの字と同じ | TagDecode | `Instruction::Text` |
| 7.5 | `\e` などを読まない | VerbatimLexer | 命令にならない |
| 7.6 | 閉じ忘れ | VerbatimLexer, TagDecode, TalkFlow | `closed`・警告 |
| 7.7 | 空の区間 | VerbatimLexer | トークンを出さない |
| 7.8 | 角括弧の中は今のまま | VerbatimLexer | `scan_bracket_args` を変えない |
| 8.1 | 正しい台本は報告しない | CheckScript, CommandLedger | 表の行 |
| 8.2 | `\_s`・`\_n` の閉じ忘れは報告しない | CheckScript | 印を付けない |
| 8.3 | `\_?`・`\_!` の閉じ忘れ | StrictPoints, CheckScript | 検出点 2 つ |
| 8.4 | 読めない引数 | StrictPoints, CheckScript | `ArgumentsRefused`・`ArgumentsPartlyIgnored` |
| 8.5 | 区間の中は診ない | VerbatimLexer | 命令にならない |
| 8.6 | strict の記録 | StrictPoints | 今の `Tracer::head` |
| 8.7 | `autoscroll` は診ない | Documents and Ledger | ⑷ の表 |
| 8.8 | `\__w[animation,ID]` | TagDecode | 印 `UnknownTag` |
| 9.1, 9.2, 9.3 | 台帳と互換の記録 | Documents and Ledger | — |
| 10.1, 10.2, 10.3, 10.4 | 決定論のテスト | Testing Strategy | — |
| 10.5, 10.6 | SSP の測り | SSP Measurements | 最初のタスク |
| 10.7 | 実機の確かめ | Testing Strategy | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Files |
|-----------|-------|--------|--------------|-------|
| VerbatimLexer | parsers | 素通しの区間を切り出す | 1.5, 7.1–7.3, 7.5–7.8, 8.5 | `lexer.rs` |
| TagDecode | parsers | 命令と印にする | 1.5, 2.2, 2.13, 2.14, 4.8, 4.9, 7.4, 7.6, 8.8 | `model.rs`・`decode.rs` |
| TalkFlow | sakura | 話し手の組と待ちの基準 | 2.1, 2.7–2.9, 2.13, 4.1, 4.2, 4.4, 4.5, 4.7, 4.8, 4.11, 7.6 | `talk_flow.rs`・`drive.rs` |
| ScriptCompile | sakura | 合図の列 | 1.1, 1.2, 1.6, 1.7, 2.3–2.6, 2.10, 2.11, 4.1, 4.3, 4.6, 4.10, 4.11 | `compile.rs`・`contract.rs` |
| StrictPoints | sakura | 検出点と文面 | 2.13, 8.3, 8.4, 8.6 | `strict.rs` |
| ChunkAlign | emo-text, seriko | 組の次の字を塊の頭から始める | 2.3, 2.12 | `state_append.rs`・`talk.rs`・`looper_trigger.rs` |
| NoWrapState | emo-text | 折り返さない区間と字の印 | 1.2–1.4, 1.7, 3.4, 3.7, 3.8 | `state.rs`・`state_append.rs` |
| NoWrapLayout | emo-text | 印のある字を折り返さずに置く | 3.1–3.3, 3.5, 3.6 | `segment.rs`・`layout_scan*.rs`・`layout_line_ops.rs` |
| MotionStop | emo-text | 描画範囲を超えた字を動かさない | 3.3 | `actor_fade.rs` |
| ScrollHold | emo-text | 自動の送りの停止 | 1.1–1.3, 1.7, 6.1–6.10 | `scroll_marker.rs`・`actor*.rs` |
| PositionHold | runtime | `\4`・`\5` を預からない | 5.11 | `move_cue.rs`・`frame/move_hold.rs` |
| PartnerStep | runtime | 行き先の計算（純粋） | 5.1–5.5, 5.10 | `frame/partner_step.rs` |
| PartnerApply | runtime | 材料を集めて当てる | 5.6–5.9, 5.11, 5.12 | `frame/partner_step.rs`・`frame/drain_resnap.rs` |
| CommandLedger | runtime | 担当の表 | 8.1 | `consumer_ledger*.rs` |
| CheckScript | areka | 診断の列 | 8.1–8.5 | `check_script_judge.rs` |

### 台本の読み（`areka-parsers`）

#### VerbatimLexer と TagDecode

```rust
// model.rs
pub enum Instruction {
    // …今ある種類…
    /// 同時発話の切り替え `\_s`・`\_s[ID,…]`。
    SyncSpeech(SyncSpeech),
    /// 待ちの基準からの待ち `\__w[時間]`・`\__w[clear]`。
    WaitFromBase(BaseWait),
}
pub enum SyncSpeech {
    /// `\_s`・`\_s[]`。
    Toggle,
    /// 並べたスコープ（書いた順・重なりなし・空なら始めない）と、読めずに除いた綴り。
    Group { scopes: Vec<u32>, skipped: Vec<String> },
}
pub enum BaseWait { Until(Duration), Reset, Unreadable { raw: String } }
pub enum VerbatimTag { Current, Legacy }   // `\_?`・`\_!`
pub enum ReadNote {
    // …今ある印…
    /// 引数が無い・読めないので、このタグの働きを行わない。
    ArgumentRefused,
    /// 引数の一部を読まずに働かせる。
    ArgumentPartlyIgnored,
    /// 素通しの区間に閉じが無いので、入力の末尾までを字にした。
    VerbatimUnclosed(VerbatimTag),
}
pub const NO_WRAP_TAG_CARRIER: &str = "\\_n";
pub const STEP_AWAY_TAG_CARRIER: &str = "\\4";
pub const STEP_CLOSE_TAG_CARRIER: &str = "\\5";

// lexer.rs
Token::Verbatim { tag: VerbatimTag, text: String, closed: bool }
```

- `NO_ARG_TAGS` から `_?`・`_!` を外す（`scan` が先に読むので届かない）。
- `scan` は `\_?`（`\_!`）を見たら、同じ 3 文字が次に現れる所までを原文のまま `text` にする。範囲は始めの `\` から閉じの終わりまで。閉じが無ければ入力の末尾までで `closed` は偽。
- 探すときは `\\` と `\%` を 2 文字の組として飛ばす。`\\_?` の中の `\_?` は閉じにならない（決定 1。測り M8）。
- 閉じた区間が空なら、トークンを出さない。閉じの無い区間は、空でも出す（印を運ぶため）。
- `decode_noted` は `Verbatim` を `Text` にする。閉じた区間は隣の字とつなぐ。閉じの無い区間は**前の字とつながず**、1 つの `Read` にして印を付ける。後ろには何も続かないので、直す所は「印があればつながない」の 1 か所で済む。
- 旧形の選択肢の見分け `is_legacy_q_head` は `Token::Text` だけを見るので、素通しの区間は題にならない。

| 綴り | 命令 | 印 |
|---|---|---|
| `\_s`・`\_s[]` | `Toggle` | — |
| `\_s[0,2,3]`・`\_s[0,0,2]` | `Group { [0,2,3] }`・`Group { [0,2] }` | — |
| `\_s[0,x]` | `Group { [0], skipped: [x] }` | `ArgumentPartlyIgnored` |
| `\_s[x]`・`\_s[""]` | `Group { [], skipped: … }` | `ArgumentRefused` |
| `\_n`・`\4`・`\5` | 運搬名の `GenericCommand`（引数なし） | — |
| `\__w[500]`・`\__w[clear]` | `Until(500ms)`・`Reset` | — |
| `\__w`・`\__w[]`・`\__w[-1]`・`\__w[abc]` | `Unreadable` | `ArgumentRefused` |
| `\__w[animation,…]` | 今と同じ `Raw` | `UnknownTag` |

- 数は `\_w`・`\p` と同じ `parse::<u64>()`・`parse::<u32>()` で読む。`u64` に収まらない数は読めない引数とする。
- 実装した腕の上に、正典の URL の行（`// ukadoc: …`）を置く。台帳の検査が根拠として読む。`\_?`・`\_!` の行は `Verbatim` の腕の上に置く。

### 組み立て（`areka-sakura`）

#### TalkFlow（`talk_flow.rs`）

```rust
/// 今のスコープと、同時に話すスコープの組。
pub(crate) struct Speakers { scope: u32, group: Vec<u32>, stale: bool }
pub(crate) enum SyncChange { Opened, Closed, Unchanged }

impl Speakers {
    pub(crate) fn scope(&self) -> u32;
    pub(crate) fn switch(&mut self, scope: u32);
    pub(crate) fn apply(&mut self, tag: &SyncSpeech) -> SyncChange;
    /// 字と、全員に当てる命令の相手。区間の外では今のスコープだけ。
    pub(crate) fn everyone(&self) -> &[u32];
    /// 今のスコープだけに字を足した（組の字の時刻がずれうる）。
    pub(crate) fn note_solo_text(&mut self);
    /// そろえ直しが要るなら 1 度だけ真を返す。
    pub(crate) fn take_stale(&mut self) -> bool;
}

/// `\__w[時間]` が数え始める台本の時刻。
#[derive(Default)]
pub(crate) struct WaitBase(TimeSpan);
impl WaitBase {
    pub(crate) fn reset(&mut self, now: TimeSpan);
    /// 基準から `until` が経つまでの残り（過ぎていれば 0）。
    pub(crate) fn remaining(&self, until: TimeSpan, now: TimeSpan) -> TimeSpan;
}

/// `\e`・`\-` より前に閉じの無い素通しの区間があれば、警告を 1 行残す。
pub(crate) fn warn_unclosed_verbatim(reads: &[Read]);
```

- `apply`: `Toggle` は、区間の外なら組 `[0, 1]` で開き、中なら閉じる。`Group` は、空でなければその組で開き直す。空なら何も変えない。
- `drive.rs` は、strict でない台本も `parse_noted` で読んで `warn_unclosed_verbatim` を呼び、命令だけを `compile_carrying` へ渡す（`parse` は `parse_noted` から命令を取り出しただけの関数）。strict の台本でも同じ関数を呼ぶ。
- `range-choice-tag` の空の範囲の判定も `Speakers` を使えるように、`Instruction` を読まない小さい型にする。

#### ScriptCompile（`compile.rs` の `scan`）

`scope` の変数を `Speakers` に、`offset` の隣に `WaitBase` を足す。

**相手の表**（区間の中。外では全部が今のスコープ）:

| 命令 | 相手 |
|---|---|
| `Text`・`SystemVar`・`NewLine`・`Cursor`・`Clear`・`Font`・`GenericCommand` のうち名前が `*`・`(set, alignmenttodesktop)`・`(set, alignmentondesktop)` | 組の全員（書いた順） |
| `GenericCommand` のうち `\_n`・`(set, autoscroll)` | 0 固定（全部のスコープに効く指定。上限を越えるスコープで書かれても `ScopeGate` に捨てられない） |
| ほか（`Surface`・`BalloonSurface`・`Choice`・`Anchor`・`AnchorEnd`・`Wait`・残りの `GenericCommand`） | 今のスコープ |

| 腕 | すること |
|---|---|
| `SyncSpeech` | `skipped` が空でなければ警告 `sync_scope_unreadable`。`Opened` なら合図 `SYNC_TAG_CARRIER`（引数は組の番号）を相手 0 で出し、続けて、今のスコープでない 2 以上の組の一員ごとに名指しの合図 `SCOPE_TAG_CARRIER`（引数なし）を出す。`Closed` なら引数の無い `SYNC_TAG_CARRIER` を出す |
| `Text`・`SystemVar` | `take_stale` が真なら、先に今の組の `SYNC_TAG_CARRIER` を出し直す。全員に同じ時刻・同じ長さで置き、`offset` は 1 回だけ進める |
| `Choice` | 今の処理の後に `note_solo_text`（区間の外では何もしない） |
| `WaitFromBase` | `Until` は残りが 0 より長いときだけ `Wait` を置いて `offset` を進める。`Reset` は基準を置き直す。`Unreadable` は警告 `wait_from_base_unreadable` だけ |
| `Text` が空（閉じの無い空の素通し） | 合図を出さない |

- 走査の終わりで区間が開いていれば、引数の無い `SYNC_TAG_CARRIER` を補う。置く所はアンカーの補いの隣で、選択待ちの区切りより前。
- 合図 `\_s`（`SyncSpeech` の腕が一緒に出す名指しの合図も含む）と `\_n` は、それだけでは台本を空でなくしない（`\_n\_n\e` だけの台本が前の台詞を消さない。今と同じ）。`backlog-canon-store` の `voice_marks` と同じ条件（合図がこの種類だけなら列を空にし、strict の控えの位置も空にする）で数える。`\4`・`\5`・`autoscroll` だけの台本は、ほかの `\!` と同じに前の台詞を消す。
- `surface_follows` の「時間を使う命令」に `WaitFromBase(Until(_))` を足す。
- strict の控えは合図の数で数えるので、1 つの命令から 2 つ以上の合図を作っても合う。

#### StrictPoints

| 点（`ALL` の末尾に足す） | `kind` | 文面 |
|---|---|---|
| `VerbatimUnclosed` | `unpaired_tag` | `the \_? section is not closed; playback shows everything after it as text` |
| `LegacyVerbatimUnclosed` | `unpaired_tag` | `the \_! section is not closed; playback shows everything after it as text` |
| `ArgumentsRefused` | `unreadable_argument` | `check-script-arg-checks` の `MSG_REFUSED` |
| `ArgumentsPartlyIgnored` | `unreadable_argument` | 同 `MSG_PARTLY_IGNORED` |

後の 2 つは `check-script-arg-checks` の設計が決めた名前と文面である。同 spec が先なら足さずに使う。`read_note_point` に印 3 種の腕を足す。種類は 7 つのまま増えない。

### 文字の層と口の動き

#### ChunkAlign

合図 `\_s` の引数が 1 つ以上あれば、並んだスコープの全部の場所で、次に足す字を塊の頭から始める。引数が無ければ何もしない。

- 文字の層: `restart_at` を今の字の数にする（追記の始まりと同じ）。
- 口の動き: 場所の「前の字の時刻」を `None` にする（同じ）。
- 区間の頭の字は、直前に一度に出た字（`\![*]` や `\q` の題）と同じ時刻に現れる。今は 50 ms 後である。区間の外の字の時刻は変わらない。

#### NoWrapState

```rust
pub enum TextItem {
    Glyph {
        text: Arc<str>,
        /// 折り返さない区間で足された字。
        no_wrap: bool,
    },
    // …ほかは今のまま…
}
impl TextItem {
    pub fn glyph(text: &str) -> TextItem;                         // no_wrap は偽（今のまま）
    pub(crate) fn glyph_in(text: &str, no_wrap: bool) -> TextItem;
}
pub struct TextLayerState { /* … */ no_wrap: bool }                // 層に 1 つ
```

- 合図 `\_n` で入切を反転する。`ClearAll` と `apply_append` で偽に戻す。
- 字を足す 3 つの腕（`Text`・`Choice`・印）が、今の入切を項目に焼く。
- 空回しは状態の写しから始まり、同じ合図で同じ入切になるので、先読みとの照合（`begins_with`）を直す必要は無い。描き直しの鍵 `FrameKey` も、項目の数で足りる。

#### NoWrapLayout

折り返さない字は「塊を終わらせ、計画に入らず、判定なしで置く字」とする。

| 所 | すること |
|---|---|
| `segment_plan`・`BreakMemo::plan` | `no_wrap` の字で run を閉じ、次の run をその字の後ろから始める。塊は作らない |
| `Scan::glyph` | `no_wrap` なら ③ と ③' の両方を飛ばし、`seg_remaining` を 0 にして今の行に置く。判定は `WrapPlan` の枝の前に置く |
| `BreakMemo` の次の run | 折り返さない字も番号を 1 つ使うので、`next_glyph() + 1` から始める（改行の腕の `next_glyph()` と違う） |
| `rest_of_run` | `no_wrap` の字で止まる（境目の `tail` に入れない） |
| `start_append` | 残した最後の字が `no_wrap` なら `Seam` を置かない（`balloon-inline-image` の「塊を終わらせる項目が最後なら置かない」に合わせる。配置は置いても変わらない） |

- 区間の後の字は新しい塊の頭なので、今の判定がそのまま働く。行が折り返しの位置を超えていれば次の行へ送られる（3.6）。
- 描画範囲の外の字は、面の大きさで切れる。余白つきの面では、止まっている字は `cut_to`（`viewbox_diff.rs:115`）が両方の軸で切る。

#### MotionStop

余白つきの面では、動いている字は `cut_to` を通らないので、描画範囲の外に見えうる（未確認。画素のテストで先に確かめる）。`line_fades` は、行の先頭でなく、遠端が `region.inline_limit()` を超える字を動かさない（薄れはそのまま）。区間の外の字は ③' があるので、この条件に当たらない。

#### ScrollHold

```rust
// scroll_marker.rs
enum Hold {
    Off,
    /// 自動の送りを止めている。`glyphs` は止めた時に見えていた字の数。
    On { glyphs: usize },
    /// 台本が終わった。`until` は届いている字の数。
    Ending { glyphs: usize, until: usize },
}
impl PlaceScroll {
    pub(crate) fn held_from_start() -> Self;           // On { glyphs: 0 }
    pub(crate) fn hold(&mut self, glyphs: usize);      // Off のときだけ替える
    pub(crate) fn end_hold(&mut self, until: usize);   // On のときだけ替える
    pub(crate) fn drop_hold(&mut self);                // Off へ。手動の位置は残す
}
// actor_scroll.rs
impl TextLayerRuntime {
    /// `\![set,autoscroll,…]` の合図なら当てる。
    pub(super) fn apply_autoscroll(&mut self, cue: &TalkCue);
    pub(super) fn end_autoscroll_hold(&mut self);
    pub(super) fn drop_autoscroll_hold(&mut self);
}
```

止まっている間（`On` と `Ending`）の決まり。`Off` の決まりは変えない。

| 関数 | 止まっている間 |
|---|---|
| `observe_visible(count)` | 手動の位置を捨てない。`Ending` で `count > until` なら `Off` にして、今の決まりで捨てる |
| `window_for` | 手動の位置が無ければ、先頭から `glyphs` 字までを含む行だけで求めた自動の先頭の行（字が無ければ 0）を手動の位置にする。その時の自動の範囲が字の下がりの分だけ寄っていれば（`slide_ink_inside`）、寄せた送りの量を装置の画素の整数で一緒に覚え、同じ行に居る間はその量で描く（止めた後にあふれても数 px 戻らない。利用者が送ったとき、拡大率が変わったとき、手動の位置を捨てたときに忘れる）。手動の位置が自動の先頭以上なら、自動の先頭に合わせて自動の範囲を返す。`Ending` で見える字が `until` に着いたら `Off` にする |
| `step` の新しい側 | 自動の先頭で止まり、手動のまま残る |
| `forget(Cleared)` | 手動の位置を捨て、`On` の `glyphs` を 0 にする。`Ending` は `Off` にする |
| `forget`（ほかの理由） | 手動の位置を捨てる。`On` は残り、次の提示で `glyphs` から求め直す。`Ending` は `Off` にする |
| `is_manual` | 真（送りの薄れを止める） |

- `marker_visibility` の下の矢印は「手動の位置が自動の先頭より前」に、`has_hidden_lines` は「自動の先頭が 0 より大きい」に替える。`Off` では手動の位置がいつも自動の先頭より前なので、どちらも今と同じ答えになる。
- `disable`: 層の印を立て、文字の状態を持つ全部の場所を、合図の発火時刻に見える字の数で `hold` にする。先に届いた字だけが状態に在るので、同じ時刻の後ろの字は数に入らない。印が立っている間に初めて提示する場所は `held_from_start` で始める。
- `enable`: 印を倒し、全部の場所を `drop_hold` にして手動の位置も捨てる。止まっていなくても同じに働く。
- 台本の終わり: `TalkEnded` を受けた所が（`release_talk` と一緒に）印を倒し、`On` の場所を `end_hold(届いている字の数)` にする。印が立っていて、まだ 1 度も提示していない場所（最初の字と終わりが同じフレームに入った場所）は、`Ending { glyphs: 0, until: 届いている字の数 }` で作る。中断と置き換えでも同じ印 `TalkEnded` が届く。
- `ClearAll` は印を倒し、`drop_hold` の後に今の `forget_all_manual` を呼ぶ。`begin_append` は印を倒して `drop_hold` だけを呼ぶ（手動の位置は、字が増えたときに今の決まりで捨てられる）。
- 第 2 引数が `disable` でも `enable` でもなければ、警告 `autoscroll_unreadable` を残して何もしない。
- `PlaceScroll` は描き直しの鍵に値で入っているので（`actor_frame_whole.rs:165`）、鍵は足さない。

### 窓の移動（`areka-runtime`）

#### PositionHold

```rust
// move_cue.rs
pub enum PartnerStep { Away, Close }                       // `\4`・`\5`
PositionCue::Partner { scope: u32, step: PartnerStep, stamp: CueStamp }
// frame/move_hold.rs
trait ShownRatioSource {
    /// 今、画面に出ているか。
    fn visible(&self, scope: u32) -> bool { self.shown_ratio(scope).is_some() }
}
```

- `MoveCueSink` が運搬名 `\4`・`\5` を選び、`Partner` を今の線へ送る。
- `release_ready` は `Partner` を取り出したら、ほかの判定より先に「今当てる」列へ入れる。同じ巡の指令とは台本の順を保つ。前の巡から預かっている指令は追い越す。そのため、まだ出ていない別の窓を基準にした移動（`\0\![move,…,--base=2]\4` など）や、既定の位置の答えを待つ並べ直しが先に預かられていると、後から当たるそちらの位置が残り、`\4`・`\5` の結果は消える。要件 5.11・5.12（着いた時点で決め、後から当てない）を優先した結果で、`research.md` と互換の記録に残す。
- 本番の `visible` は `EmoPresenter::target_visible` を読む（隠れた窓は偽）。

#### PartnerStep と PartnerApply（`frame/partner_step.rs`）

```rust
/// 作業領域の幅に対する `\4` の距離の割合の分母。
const AWAY_DIVISOR: i32 = 20;
fn partner_of(scope: u32) -> u32;                          // 0 なら 1、ほかは 0
/// 動かした後の左端。動かさないなら `None`。
fn partner_left(step: PartnerStep, me: RectPx, partner: RectPx, area: RectPx) -> Option<i32>;
pub(super) fn apply_partner_step<S: ShownRatioSource + ?Sized>(
    wiring: &RuntimeWiring, shown: &S, seat: GhostSeatId, world: &mut World,
    scope: u32, step: PartnerStep, stamp: CueStamp,
);
```

| 場合 | 動く向き | 目標の左端 |
|---|---|---|
| `Away`・中心が相手より左／右 | 左／右 | 今の左端 ∓ 作業領域の幅 ÷ 20（切り捨て） |
| `Away`・中心が同じ | 空きの広い側。等しければ右 | 同じ |
| `Close`・相手の右に空きを置いて居る | 左 | 相手の右端 |
| `Close`・相手の左に空きを置いて居る | 右 | 相手の左端 − 自分の幅 |
| `Close`・接しているか重なっている | 動かない | — |

- 端で止める: 左へは `min(作業領域の左端, 今の左端)` より左へ行かない。右へは `max(作業領域の右端 − 自分の幅, 今の左端)` より右へ行かない。すでに超えていれば、外の側へは動かず、引き戻しもしない。
- 中心は「左端＋右端」の和で比べる（割り算の丸めを入れない）。
- 動いている途中の窓: 位置の指令の取り出し（`frame.rs:310`）は、時間つきの移動を進める相（同 314）より前に走る。`\0\![move,-300,,1000]\1\5` のように、移動の終わりと同じ時刻に着いた `\5` が途中の位置を読まないよう、矩形を読む前に、自分と相手の両方のスコープで `TimedWindows::settle_until(…, scope, stamp.fire_time)` を呼ぶ。この口は、その時刻までの指令を始め（今の `begin_due`）、着いている移動（今の `arrived`）を着かせる。まだ終わっていない `\![moveasync]` は、今の位置で計算する。
- 適用: 2 つの窓の矩形（`window_rect`）、両方の `visible`、動く窓の作業領域（`work_area_for_window`）を集める。どれかが無ければ、理由（`self_hidden`・`partner_hidden`・`no_window`・`no_work_area`）を `partner_step_skipped` として `info!` で残して終える。上限を越えるスコープも窓が無いのでここへ来る。
- 行き先は `MoveDirective { x: Px(目標の左端 − 今の左端), y: Fix, base: Me, 参照点はどちらも left.top, ignore_sticky_window: true }` にし、拡大率 1・同期・知らせなしで、今の `instant_move` へ渡す。拡大率が 1 なので、差は物理 px のまま届く。`move_applied` の記録の `k` は 1 になる。
- 基準を `Global` にしない理由: 絶対の位置へ書いた軸では、`land_move` の `rebase_shift_axes` が面の `move` のずれを当て直す。`window_rect` の位置にはそのずれが入っているので、二度数えて行き先がずれる。
- `\![set,alignmenttodesktop,left]`・`right` で左右の端に吸い付いた窓は、`\![move]` と同じく横へ動かない。

#### CommandLedger

`CANONICAL_ROWS` に `(\_n, None, TextLayer)`・`(set, autoscroll, TextLayer)`・`(\_s, None, TextLayer)`・`(\4, None, MoveSink)`・`(\5, None, MoveSink)` を足す。`\_s` は組み立てが作る合図で、`\C`・`\p` の行と同じ扱いである（口の動きも読むが、担当は 1 つしか書けない）。

### 検査（`areka`）

- `GenericCommand` の腕は、表の行が在るので `\_n`・`\4`・`\5`・`autoscroll` に何も出さない。
- `SyncSpeech`・`WaitFromBase` は「診るものの無い命令」に足す。書き損じは印から出る。
- `\e`・`\-` を見た後は、`VerbatimUnclosed` の印を診断にしない。ほかの印は今のまま出す。

## Data Models

永続する形は変わらない。`CueCommand` の種類も増えない。

不変条件:

- 話し手の組は空でなければ重なりが無い。合図 `\_s` の引数はその組に等しく、どの台本でも、開いた区間は最後に必ず閉じで終わり、組の替えでは閉じを挟まない。例外は `\![embed]` の継ぎ目で、区切りのトークは閉じを補わず、続きが同じ組の `\_s` から始まる。同じ組の `\_s` が閉じを挟まずに続くのは、そろえ直しである。
- 折り返さない字は `SegmentPlan` のどの塊にも入らない。「全部の字を塊が覆う」という今の説明を「折り返す字の全部を」に直す。
- `Hold` が `Off` のとき、手動の位置は今と同じく自動の先頭より前に在る。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| `\_s[…]` の読めない番号 | その番号だけ除く。全部読めなければ何もしない | `sync_scope_unreadable`（warn・1 つのタグに 1 行） |
| `\__w` の読めない引数 | 待たない。基準も変えない | `wait_from_base_unreadable`（warn） |
| 閉じの無い `\_?`・`\_!` | 末尾まで字にする | `verbatim_unclosed`（warn・台本に 1 行） |
| `autoscroll` の読めない第 2 引数 | 変えない | `autoscroll_unreadable`（warn） |
| `\4`・`\5` の相手か自分が出ていない | 動かさない | `partner_step_skipped`（info・理由つき） |

新しい panic は足さない。

## SSP Measurements（最初のタスク・要件 10.5）

9 つのタグのコードを書く前に、Windows の PC で SSP の動きを測り、`research.md` に書く。ここの答えは全部**仮**である。測り方は `range-choice-tag` の設計の同じ節に従う（SSP の MCP、`target\` の下の測り用のゴースト、本物のマウスは開発者の許しを得てから）。

| # | 測る事 | 見る事 | 仮の答え | 外れたら直す所 |
|---|---|---|---|---|
| M1 | `\1\4` の距離。2 つの画面の幅と 2 つの表示倍率で | 窓の左端の差 | 作業領域の幅の 1/20 | `partner_step.rs` の `AWAY_DIVISOR`。倍率や窓の幅で変わるなら `partner_left` の引数 |
| M2 | `\4` の向き。左右を入れ替えた並びと、重ねた並び | 動いた側 | 中心を比べて離れる側 | `partner_left` の `Away` の行 |
| M3 | `\4`・`\5` にかかる時間。遠い時と近い時 | 動き始めから次の字まで | 瞬時 | 決まった時間: `compile.rs` で `offset` を進め、`partner_step.rs` で `start_move` へ渡す。距離で変わる: `compile.rs` で合図の直後に `WaitForRelease` を置き、`Partner` に札を持たせ、`move_complete.rs` に警告を残さず解く道を足す。どちらも経過（要件 4.3・4.10）を開発者に諮る |
| M4 | `\5` の止まる位置。透明な縁のある絵で | 窓の端か、見えている画素の端か | 窓の端 | **骨組みが変わる**: 見えている画素の端なら、表示層に端を答える口が要る。止めて報告する |
| M5 | 画面の端と、`\p[2]` での `\4`・`\5`。別の画面の相手への `\5` | 止まる所、動くか、相手 | 端で止める。相手は本体側 | `partner_left` の端の決まりと `partner_of`。スコープ 2 以降で何もしないなら `apply_partner_step` の頭で終える |
| M6 | `\![set,autoscroll,disable]` のまま終わった台本の後 | 見えている範囲と、次の台本・`\C` の台本の送り | 戻る。範囲は動かない | `actor_held.rs` の終わりの口。次の台本まで続くなら、`ClearAll`・`begin_append`・`release_talk` の 3 か所で倒すのをやめる |
| M7 | `\_s` の中の `\s[1]`・`\b[2]`・`\q[題,ID]`・`\f[bold,1]` | 2 人のどちらに効くか | `\f` は全員、ほかは今のスコープ | `compile.rs` の「相手の表」の行 |
| M8 | 閉じの無い `\_?`（`\_?\s[1]あ\e`）と、`\_?あ\\_?い\_?` | 出る字 | 末尾まで全部字。`\\_?` は閉じない | `lexer.rs` の `scan` の `Verbatim` の腕と、`decode.rs` の印 |

違いが出たら、違いと、SSP に合わせるかどうかの開発者の決めを `research.md` に書く（10.6）。`requirements.md` の決定の表と右の欄の所だけを直す。

## Testing Strategy

時刻は全部注入し、実時計、画面の操作、SHIORI に頼らない。テストの名前とコメントに、要件の番号と `.kiro` を書かない。

### 単体

- **素通しの区間**（`lexer_verbatim_tests.rs`）: 7.1〜7.3・7.5・7.7・7.8 の例。`%username` が `substitute_system_vars` で置き換わらない。`\\_?` で閉じない。`\_?\C\_?` は追記にならない。`\q[ID]\_?[題]\_?` は旧形にならない。
- **命令と印**（`decode_talk_flow_tests.rs`）: 上の綴りの表の全部の行。閉じの無い区間の範囲が、前の字を含まない（8.3）。
- **話し手と基準**（`talk_flow_tests.rs`）: 開く・閉じる・組を替える・空の組（2.1・2.8・2.9・2.13）。残りの計算と飽和（4.1・4.2・4.5）。
- **合図の列**（`compile_talk_flow_tests.rs`）: 「同時発話の区間」の表。`offset` が人数で変わらない（2.4）。相手の表の全部の行（2.5・2.6）。組の外のスコープ、スコープの切り替え（2.3・2.7）。`\_s[0,2,3]` の名指し（2.11）。`１\_w[1000]２\__w[2500]３` で「３」が 2,500 ms、`\__w[clear]\__w[500]` で 500 ms（4.1・4.5）。`\c` と `--event` の後（4.6・4.10）。`\_n\_n\e` と `\_s[0,2]\_s\e` が空の表になる。strict の控えの位置（8.6）。
- **字の時刻**（`state_reveal_tests.rs`・`areka-seriko` の `talk_tests.rs`）: `\0\![*]\_sあい\_s` と、区間の中の `\q` の後で、2 人の時刻が等しい。文字の層と口の動きの答えも等しい（2.3・2.12）。
- **折り返さない**（`layout_hard_limit_tests.rs`・`layout_seam_tests.rs`・`segment_grow_tests.rs`・`state_append_tests.rs`）: 1 字ずつと文節の両方、横書きと縦書き 2 方向で 1 行のまま（3.1）。`\n`・`\_l`（3.2）。区間の終わりの 2 通り（3.6）。伸ばした計画と `segment_plan` の答えが同じ。追記の後も行が変わらない（1.4）。見える数を 1 つずつ増やしても字が動かない（3.8）。
- **押せる範囲と動き**（`choice_tests.rs`・`actor_fade_tests.rs`）: はみ出した選択肢の行が描画範囲で切れる（3.5）。遠辺を超えた字に動きが付かない（3.3）。
- **送りの停止**（`scroll_marker_tests.rs`・`actor_scroll_tests.rs`・`actor_held_tests.rs`）: 止まっている間の表の全部の行。同じフレームで終わりと最後の字が来る（6.7）。中断の後に残りの字が現れる。`\c`（6.8）、`enable`（6.6）、追記（6.9）、止めた後に初めて使う場所と、提示の前に台本が終わった場所（6.2・6.7）、字の下がりで寄った範囲が止めた後に動かないこと（6.1）、読めない引数（6.10）。`Off` の今のテストは変えずに通る。
- **行き先**（`partner_step_tests.rs`）: 上の表の行ごと、奇数の幅、左右の端、すでに端を超えた窓、負の座標の画面（5.1〜5.5・5.10）。隠れた相手と窓の無い相手では動かず、後から表示しても動かない（5.11）。組に入っていても相手が動かない（5.8）。時間つきの移動の終わりと同じ時刻に着いた `\4`・`\5` を、自分が動いていた場合と相手が動いていた場合で（5.12）。面の `move` のずれが当たっている窓（5.1・5.2）。
- **検査**（`check_script_judge_tests.rs`・`strict_tests.rs`・`strict_judges_tests.rs`）: 8.1〜8.6・8.8 の台本。文書の表との突き合わせ。

### 層をまたぐテスト（`talk_flow_tests.rs`）

1. `\_sせーの！\_s` で、本体側と相方側のバルーンの字と時刻が同じ。
2. `\_n` の長い行と、ukadoc の `autoscroll` の記述例。
3. `\1\4ふん。` で、窓が動いたフレームに字が現れる。バルーンも付いて動く（5.6・5.9）。
4. `表情は\_?\s[1]\_?で変えるよ` で、絵が変わらず字が出る。
5. 9 つのタグを含まない今の検体の台本で、合図の列が変わらない（10.3。今の `compile_*_tests.rs` を直さずに通す）。

### 直す今のテスト（10.4）

`research.md` 13 節の 5 か所と、`TextItem::Glyph { text }` の 13 か所。加えて字句のテスト 3 か所（`lexer_bare_tag_tests.rs:54・56`、`lexer_word_boundary_tests.rs:200` の `_!`・`_?`）を `Token::Verbatim` の期待に直す。`compile_anchor_tests.rs:111` の `\_n` は、まだ持ち主の無い `\__t` に替える。

### 実機の確かめ（10.7）

`target\` の下に配布物と同じ並びのフォルダを作り、`\_s`・`\_n`・`\4`・`\5`・`\![set,autoscroll,disable]` のそれぞれを、普通のバルーンとシェルの中の箱で確かめて記録する。

## Documents and Ledger（実装のときに行う）

| 文書 | 変えること | 要件 |
|---|---|---|
| `doc/ssp-mcp/areka-tools.md` の `diagnostic-kinds`・`strict-points` | 検出点 4 つの行（先に入った分は足さない）。赤の台本は `\_?あ`・`\_!あ`・`\__w[abc]`・`\_s[0,x]`、緑は `\_?あ\_?`・`\_!あ\_!`・`\__w[500]`・`\_s[0,1]` | 8.3, 8.4 |
| 同 `diagnostic-rows` | 閉じの無い `\_?`・`\_!` の 2 行と、読めない `\__w`・`\_s` の 2 行 | 8.3, 8.4 |
| 同 ⑷ | `\![set,autoscroll,…]` の第 2 引数と、`\e`・`\-` より後ろの閉じ忘れを診ないこと | 8.3, 8.7 |
| `doc/ukadoc-coverage/ledger/sakura-script.toml` | 9 行を `implemented`・持ち主 `talk-flow-tags`、注記を今の動きに。`\_s` は別名のまま。数の表と報告は同じフォルダの `README.md` の手順で作り直す | 9.1, 9.3 |
| `.kiro/specs/backlog-canon-store/` の `design.md`・`tasks.md` | 相手がまだ実装されていないときだけ。下の「1 行の形」と、`\_s`・`\_n` を `voice_marks` に数えることを、相手のタスクとして書き足す（申し送りの漏れを防ぐ） | 2.10 |
| `.kiro/specs/completed/balloon-break-position/` の `design.md`・`tasks.md` | 相手がまだ実装されていないときだけ。下の「中断位置の控え」を相手のタスクとして書き足す | 2.3 |
| `.kiro/specs/` の `range-choice-tag`・`sakura-time-critical`・`check-script-arg-checks`・`balloon-inline-image`・`text-typesetting`・`script-impact-tiers`・`overlap-offscreen-events` の `tasks.md` | 相手がまだ実装されていないときだけ。下の表の「相手がすること」を相手のタスクとして書き足す | 10.3 |
| `.kiro/specs/sakura-embed-directive/` の `tasks.md` | 相手がまだ実装されていないときだけ。下の「相手の文書へ足す文」を相手のタスクとして書き足す | 1.7 |
| `.kiro/specs/click-wait-tag/` の `tasks.md`（無ければ `brief.md`） | 相手がまだ実装されていないときだけ。`\x` の腕の 1 行とテストを書き足す | 4.7 |
| `doc/compat-architecture.md` §8 | 決定 1〜16 と 20 のうち正典が黙る点を、根拠と「SSP で測ったか」を付けて表にする。263 行目の「所有先未定」から `\_n`・`\_s`・`\_?`・`\_!` を外す | 9.2 |

点を足すコミットで、文書の表と数も一緒に変える（`strict_judges_tests.rs` が表を読む）。

## ほかの spec との合わせ方

2026-12-23 の `origin/main`（`8c6bf97`）で、`click-wait-tag`・`anim-script-control`・`seriko-script-triggers` は `brief.md` だけ、`parallel-visual-script`・`sakura-time-directives`・`talk-fast-forward` は暫定の設計だけであった。下の表のうち、`script-impact-tiers`・`parallel-visual-script`・`sakura-embed-directive` の行は 2026-12-30 に書き直した。ほかの行は着手のときに引き直す。

| 相手（状態） | 相手が先に着地していたら | この spec が先なら、相手がすること |
|---|---|---|
| `range-choice-tag`（設計済み） | 空の範囲の判定が `Speakers` で字の相手を求める（開いた時のスコープが相手に居るときだけ「字が在る」）。旧形の選択肢の改行は今のスコープだけに置く。対の判定の名前は `PairIssue` に合わせる | 同じ 2 点を、`judge_range_choices` と `Choice` の腕を書くときに入れる |
| `sakura-time-critical`（設計済み） | 頭の判定に「0 より長い `WaitFromBase` は偽」を足す。空の台本の条件に `\_s`・`\_n` を足す | `\t` をこの spec の条件に数える |
| `check-script-arg-checks`（設計済み） | 点 2 つと文面を足さずに使う。「引数を診ない `\!`」の表に `set`・`autoscroll` を足し、鍵を分けるテストの内部用の名前に `\_s`、引数を取らないタグに `\_n`・`\4`・`\5` を足す | 点は残りの 2 つだけを足し、一覧に上の 5 つを入れる |
| `balloon-inline-image`（設計済み） | `TextItem::Image` にも `no_wrap` を足し、画像の合図を組の全員へ同じ時刻に置く（`take_stale` を先に見る）。塊を終わらせる決まりは同じなので、`segment.rs` は変えない | 同じ 2 点を、画像の腕と項目を作るときに入れる |
| `text-typesetting`（設計済み） | 折り返さない字は、`collect_run` でひと続きを閉じて計画に入れない（画像と同じ組）。飛ばす判定は `WrapPlan::Typeset` の枝の前に在り、置くときに `line_full` を消す | 同じ決まりを `collect_run` と `typeset_placement` に入れる |
| `backlog-canon-store`（設計済み） | この spec が受け口と行の型を下の「1 行の形」に広げ、`voice_marks` に `\_s`・`\_n` を数える | 同じ形で始める。`\__v` を、この spec の空の台本の条件に数える |
| `balloon-canon-residue`・`balloon-markers`・`balloon-directional-offset-keys`（設計済み） | `drain_resnap.rs` の行数を測り直す。`ShownRatioSource` と `actor_scroll.rs` は別の所を触るので、並べて足す | 同じ |
| `balloon-font-file`（設計済み） | 重なる所は無い（字の項目と配置の決まりを変えない） | 同じ |
| `balloon-break-position`（設計済み） | 中断位置の控えを下の「中断位置の控え」のとおりに直す。空の台本では `marks` も空にする | 同じ形で控えと `text_char_ends` を書く |
| `script-impact-tiers`（着地済み） | 段を引く `impact_of` の `match` に、`SyncSpeech`（鍵 `_s`）と `WaitFromBase`（鍵 `__w`）を足す。`\_n`・`\4`・`\5` は運搬名の頭の `\` を除いた鍵に当たるので、何も足さない。閉じの無い素通しの区間は字の命令なので、字と同じ「低」のままにする（表のテストが「低」を求める） | — |
| `overlap-offscreen-events`（設計済み） | `settle_until` が着かせた移動の終わりも、今と同じ置き場に積み、`EndedMoves` の道で送る。`\4`・`\5` は瞬時なので `in_motion` に数えない | `settle_until` の後の終わりも同じ道に載せる |
| `timer-raise-directives`（設計済み） | `consumer_ledger.rs` と見本に行を並べて足す | 同じ |
| `click-wait-tag`（brief） | `\x` の腕に `WaitBase::reset(offset)` を 1 行足し、4.7 のテストを書く。続いた後に `Speakers` をスコープ 0 へ切り替える所も合わせる | 左の 1 行とテストを相手が書く |
| `parallel-visual-script`（着地済み） | `Speakers` は主の流れの物として持ち、区間の出入りで脇へ置いて戻す。`WaitBase` は流れごとに持ち、その流れの始まりを 0 とする（主の値は、区間の間は脇へ置く）。区間の中の `\__w[時間]`・`\__w[clear]` は当てる。`\_s`・`\_n`・`\4`・`\5`・`autoscroll` は読み捨てる | — |
| `sakura-embed-directive`（設計済み） | 下の「相手の文書へ足す文」と同じ中身を、この spec が足す | 下の「相手の文書へ足す文」のとおり |
| `sakura-time-directives`（暫定） | `\__w` の残りを `Pace::wait_ms` に、組の字の長さを `Pace::text_ms` に通す。同設計の問い「`\__w` を入れるか」は、この spec が持つことで閉じる | `Pace` を入れるときに 2 か所を通す |
| `anim-script-control`（brief） | `\__w[animation,…]` は向こうの命令が読む。`WaitFromBase` の腕は、第 1 引数が `animation` でないときだけを受け持つ | `decode_tag` の `\__w` の腕の `animation` の枝を埋める |

**中断位置の控え**（`balloon-break-position`）: 2 本のうち後から実装する側が、次のとおりに合わせる。

- 組の全員へ置いた字（そろえ直しの `\_s` が先に付くこともある）は、同じ時刻の合図が 2 つ以上になる。`ReachMark::items` を「最初の合図まで」にすると、出そろう前に全部出たことになるので、この命令だけは「作った合図の全部まで」にする。
- 控えの話者は組の全員とし、前の字の時刻を全員の分だけ更新する。`\_s` の開きとそろえ直しは、組の全員の前の字の時刻を消す。
- `glyphs_of` は `SyncSpeech`・`WaitFromBase` を 0 とする。待たなかった `\__w` と、警告だけの `\_s`・`\__w` は合図を作らないので控えない。
- `text_char_ends` は `Token::Verbatim` を 1 字ずつ進み、最後の字の終わりを閉じの綴りの終わりとする。

**1 行の形**（バックログ・要件 2.10）: 2 本のうち後から実装する側が、次のとおりに広げる。

- `BacklogLine` の `scope` と `surface` を、話し手の列 `speakers: Vec<BacklogSpeaker { scope, surface }>` に替える。ふつうの行は 1 人、同時発話の行は組の順に全員。
- 受け口は合図 `\_s` の引数を今の組として覚える。組が在る間は、組の先頭のスコープの字・改行・区切りだけを読み、ほかの一員の同じ合図を捨てる。`\q` の題は今のスコープの行に足す。
- 同じ組の `\_s` が閉じを挟まずに続いたら、行を分けない。

**相手の文書へ足す文**（`sakura-embed-directive`・要件 1.7）: 2 本のうち後から実装する側が、次のとおりに足す。先に着地するこの spec の側では、何も作らない。

> `talk-flow-tags` の `\_s`・`\_n`・`\![set,autoscroll,disable]` は、フォントなどと同じに継ぎ目で引き継ぐ（作者の台本は 1 本である）。`\__w` の基準は、今の決めのまま続きの始まりで振り出しに戻る。
>
> - `\_s`: `SeamState` に、開いている話し手の組 `speakers: Vec<u32>`（空なら区間の外）を足す。区切りのトークは、組を閉じる合図を補わない。続きは `Speakers` をその組と `scope` から始め、組が空でなければ、追記の合図の次に、組の番号を引数に持つ合図 `\_s` をもう 1 度出す（次の字を塊の頭からそろえる）。名指しの合図は出し直さない。出し直した合図は、strict の控えでは追記の合図と同じく位置なしにする。組を閉じないまま続きが終われば、今の決まりで閉じを補う。
> - `\_n`: 入切は文字の層が持つので、`SeamState` に欄は要らない。`begin_append` が `take_seam` の答えを `apply_append` へ渡し、真の時は折り返さない区間の入切を戻さない。
> - `autoscroll`: `begin_append` は、`take_seam` が真の時に `drop_autoscroll_hold` を呼ばない。停止を解く `end_autoscroll_hold` は `TalkEnded` の腕だけが呼ぶので（`release_talk` の中には無い）、`note_talk_continues` では呼ばない。
> - 継ぎ目の印が無い追記（`\C`）では、今のとおり 3 つとも引き継がない。続きが始まる前に閉じられた時は、補われた追記の合図で、普通の `\C` と同じに解ける。`take_seam` は読むと印を下ろすので、`begin_append` の中で 1 回だけ呼び、答えを 3 つで分け合う（アンカー・`\_n`・`autoscroll`）。
> - テスト（時刻は手で刻む）: ⑴ `\_sあ\![embed,OnX]う\_sえ` に「い」が返ると、「あ」「い」「う」が 2 人に同じ時刻で、「え」が今のスコープだけに出る。返事が無くても「う」が 2 人に出る。⑵ `\_nあ\![embed,OnX]う\_nえ` に長い返事が返っても折り返されず、「え」から折り返す。先読みの全文と届いた字の印が一致する。⑶ 停止したまま継ぎ目を越えて字があふれても範囲が動かず、最後の続きの終わりで停止が解ける。⑷ 普通の `\C` では 3 つとも引き継がない。⑸ 続きの中の `\__w[500]` が、続きの始まりから 500 ms 待つ。

## 着手のときの確かめ

1. `/kiro-validate-design talk-flow-tags` で、今のコードとのずれと、上の表の相手の着地を確かめる。
2. 台帳の `owner` と、`doc/ukadoc-coverage/roadmap-draft.md` の `owner_count` を登記する。
3. SSP の測り（M1〜M8）を行う。M4 で骨組みが変わるなら止めて報告する。
4. 組み立ての順:

| 順 | まとまり | 並べられるか |
|---|---|---|
| 1 | 測りと着手時の突き合わせ | — |
| 2 | 字句・命令・印と検出点（命令を足すと `compile.rs` と検査の `match` が止まるので一緒に直す） | — |
| 3 | `\__w`、`\_s` の組み立て | 2 の後 |
| 4 | 口の動きと字の時刻のそろえ | 3 の後 |
| 5 | `\_n`（状態 → 区切り → 配置と動き） | 2 の後。7 と並べられる |
| 6 | `autoscroll`（純粋な決まり → 口 → 終わりと追記） | 5 の後（同じクレートの `actor.rs`・`state.rs` を触る） |
| 7 | `\4`・`\5`（計算 → 着かせる口と表示の口 → 受け口と適用） | 2 の後。5・6 と並べられる |
| 8 | 検査の文書、バックログの行（相手が先に着地していたら広げ、まだなら相手のタスクへ書き足す） | 3 の後 |
| 9 | 層をまたぐテスト、台帳と互換の記録、実機 | 最後 |

## 設計で決めたこと（2026-12-23 に承認）

1. `\\_?` は素通しの区間を閉じない。`\\` を 2 文字の組として読むため。
2. 区間の頭の字は、直前に一度に出た字と同じ時刻に現れる（1 字分待たせない）。
3. `\![set,autoscroll,enable]` は、止めていないときに書いても、利用者が手動で戻した位置を捨てて最新の行へ送る。
4. `\_s`・`\_n` だけの台本は、前の台詞を消さない。`\4`・`\5`・`autoscroll` だけの台本は、ほかの `\!` と同じに消す。
5. `\4`・`\5` は、起動の直後で絵がまだ出ていないときも捨てる。
6. `\_n` で描画範囲の遠辺を超えた字は、`hop`・`swing` の動きを付けずに置く。

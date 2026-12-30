# Design Document: sakura-time-directives

## Overview

**Purpose**: `\_q`・`\![quicksection,…]`・`\![set,balloonwait,…]` を ukadoc のとおりに働かせる。

**Users**: 文字の出方を台本で決めるゴーストの作者と、`\_q`・`balloonwait` を使う pasta。

**Impact**: 台本を時刻の表に直す時に、字の既定の待ち（1 字 50 ミリ秒）を区間の中では 0 に、`balloonwait` の後ではその値に替える。書かれた待ち（`\w`・`\_w`・時間つきの `\!`）は変えない。3 語を含まない台本の時刻は変わらない。

基準は `b2486e7` のコード。この設計は Linux のコンテナで書いた。Windows のビルド、`areka-emo-text`・`areka-seriko`・`areka-runtime`・`areka` のテスト、SSP の測り、実機の確かめはしていない。「机上」と書いた所は、コードを読んだだけの推論である。

### Goals

- 3 語の読みと、走査の中の速さの状態を 1 つのファイルに置く。
- 字の表示、口パク、後ろのタグ、時間切れ、中断位置を、合図の長さと時刻だけでそろえる。受け手ごとの速さの計算を作らない。
- `check_script` と strict が、再生と同じ読みで同じ誤りを知らせる。

### Non-Goals

- 待ちも飛ばす働き（`\![play,again]`・`\![play,fastforward]`・クリックで進める働き）。`talk-fast-forward` が持つ。そのための口も用意しない。
- 1 字 50 ミリ秒の既定の変更、利用者の設定。
- バックログの受け口。`backlog-canon-store` がまだ無いので、つなぎ方だけを決める。

## Boundary Commitments

### This Spec Owns

- 3 語の値の読み方と、`scan` の中の「区間の入切」「1 字の間隔」。
- 「本文の字と、展開した環境変数の字の長さは、`Pace` を通して決める」という決まり。
- 区間の出入りを受け手へ知らせる合図（運搬名 `\_q`、引数 `1` か `0`）の形と、出す位置。
- 文字の層がその合図で区間の印を立て、下ろすこと。追記の始まりで印を下ろすこと。
- 読めない値の検出点 2 つと文面 1 つ。受け手の表の 3 行。

### Out of Boundary

- `\__w`・`\_s`（`talk-flow-tags`）、`\x`（`click-wait-tag`）、`\t`（`sakura-time-critical`）、`\__v` とバックログ（`backlog-canon-store`）。
- 時刻の表の再生（`dola`）、口パクの式（`areka-seriko`）、1 字ごとの時刻の式（`areka-sakura/src/reveal.rs`）。どれも変えない。
- `\![…]` のほかの引数の検査（`check-script-arg-checks`）。

### Allowed Dependencies

- `areka-parsers` → `areka-sakura` → `areka-emo-text`・`areka-runtime` → `areka` の向きだけ。逆向きの参照を作らない。
- `areka-sakura` が新しく使うのは、既にある `dola::TimeSpan`・`cluster_count`・`tracing` だけ。外のクレートは足さない。
- `areka-parsers` は運搬名と裸の `\_q` の写しだけを持ち、値の意味と区間を知らない。

### Revalidation Triggers

- 運搬名 `\_q` の引数の形、合図を出す位置、相手のスコープ（いつも 0）を変える時 → 文字の層、バックログ、`talk-flow-tags`、`click-wait-tag`。
- `scan` に字を出す腕か、時刻を進める腕が増える時 → `Pace::text_duration` を通すかを見直す。
- 「合図が 1 つも無い台本は空のまま」の決まりを変える時 → 要件 3.14。
- `TextLayerState::reset_reveal` か `apply_append` を変える時 → 要件 3.2。

## Architecture

### Existing Architecture Analysis

- 字の長さを決める所は `compile.rs:364`（`Text`）と `:483`（`SystemVar`）の 2 つだけである。文字の層（`state.rs` の `extend_chunk`）、seriko（`talk.rs`）、中断位置（`break_position.rs:83`）は、合図の発火時刻と長さから字の時刻を求める。長さを替えれば、3 つとも同じだけ変わる。
- `scan`（`compile.rs:221`）のローカル変数は 1 本の終わりで消える。`\e`・`\-` で走査が止まる（`:438`）。
- `\!` は意味を読まずに同じ名前の合図へ写し、受け手が名前で選ぶ。`\v` は、裸のタグを運搬名つきの `GenericCommand` に写す先例である（`decode.rs:287`）。
- 文字の層には `set_instant_section`（`state_reveal_fade.rs:190`）が在り、呼び手が無い。印は `ClearAll` でだけ下りる。
- パラレルの流れは、表 `APPLIED_COMMANDS` に無い `GenericCommand` を読み捨てる（`parallel.rs:41`・`:136`）。

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Script[台本] --> Decode[decode_bare]
    Decode --> Scan[scan]
    Reader[pace_directive_of] --> Scan
    PaceState[Pace] --> Scan
    Scan --> Sheet[合図の列]
    Sheet --> TextLayer[文字の層]
    Sheet --> Seriko[seriko]
    Sheet --> Break[中断位置]
    Sheet -.-> Backlog[バックログ 未実装]
    Reader --> Point[command_point]
    Point --> Strict[strict の記録]
    Point --> Check[check_script]
```

- **採る形**: 台本を時刻の表に直す時に長さを決める（要件の決め A）。`dola` と `areka-seriko` は変えない。
- **新しい部品は `pace.rs` の 1 つ**。値の読みと状態を `compile.rs` の外に置くと、単体で試せて、`compile.rs` を 1,000 行の目安の内（922 → 950 行前後の見込み）に収められる。

### 設計で決めたこと

`research.md` 13 節に残っていた項目の決め。

| # | 項目 | 決め | 根拠 | 採らなかった案 |
|---|---|---|---|---|
| 1 | 区間の知らせ方 | 組み立てが今の入切を求め、合図 `\_q`（`1`＝入、`0`＝切）をスコープ 0 宛てで出す | 反転と値の読みが 1 か所で済む。スコープ 0 なら `ScopeGate`（`scope_cue.rs:130`）に落とされない | 綴りのまま運んで受け手が反転する。`\p[99999]\_q` で落ちて反転がずれる |
| 2 | 合図を出す時 | **次の合図の直前に、前に知らせた状態と違う時だけ出す** | `\_q` だけの台本は合図が 0 件のままになり、要件 3.14 を特別扱いなしで満たす。後ろに何も無い `\_q` の知らせは、受け手に使い道が無い | `\_q` の位置で出し、走査の後で「`\_q` だけなら空にする」。合図、strict の控え、`marks` の 3 つを巻き戻す処理が要る |
| 3 | `\![quicksection,…]` の元の合図 | 今のまま残す。状態が変われば #1 の合図も出る | 消すと `\![quicksection,0]\e` の合図が 0 件になり、前の台詞を消さなくなる（要件 3.14 に反する） | #1 の合図に置き換える |
| 4 | 裸の `\_q` の元の合図 | 出さない。#1 の合図だけ | 今も合図にならない。引数の無い `\_q` が混ざると、受け手が 2 つの形を見分けることになる | 引数なしの `\_q` も運ぶ |
| 5 | 追記で印を下ろす所 | `TextLayerState::apply_append` に 1 行足す | 生の状態は必ずここを通る（`actor_append.rs:89`）。先読みは、追記を当てた後の状態からやり直す（`actor_append.rs:93`）ので、下りた印がそのまま写る | 組み立てが `\C` の後に「切」を出す。3 語の無い台本の合図の列が変わる |
| 6 | 文面 | `balloonwait` は今の `MSG_DEFAULTED`。`quicksection` は新しい `the quick section takes true, 1, false or 0; playback keeps the current state` | 前者は本当に既定へ戻す。後者は状態を変えないので、今の文面では嘘になる | どちらも今の文面 |
| 7 | バックログの判定 | 受け口が先渡し（`CueSink::preview`）の列を 1 回見て決める | 先渡しは、配る前に全部の合図を同じ値で渡す（`dola/src/cue/sink.rs:43-46`）。台本の全体で判定する決め 7 に合い、組み立ては空白や `\__v` を知らずに済む | 組み立てが判定して引数で知らせる。届いた字をためてから決める |
| 8 | `surface_follows`（`compile.rs:774`） | 変えない | 名指しの直後に続く面だけを先読みする印で、`\p[2]\_qあ\s[10]` でも最後の絵は同じ。既定の面が 1 フレーム見えるかは机上では決まらないので、実機で見る | 先読みの中でも区間の入切を数え、長さ 0 の字を飛ばす |
| 9 | 確保を数えるテスト | 台本から `\_q` を外す | 今の `\_q` は合図を作らないので、外しても合図の列と時刻が今と同じになる（要件 3.12）。測りたい物は「長いトークの山が残らないこと」で、字が一度に出ることではない | `\_q` を残し、変更の前後の結果を Windows で比べて上限を決め直す。この組には原因の分からない赤が在り（`alloc-talk-cage-flakes`）、見分けがつきにくい |
| 10 | `command_point` の引数 | `(handled, name, raw_args)` に替え、中で値を読む | 呼び手は 2 か所だけ。読む命令が増えても、引数が増えない | `choice_timeout` の隣に引数を 1 つ足す |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の読みと組み立て | Rust、`areka-parsers`・`areka-sakura` | 3 語の読み、字の長さ | 依存は増えない |
| 文字の層 | `areka-emo-text` | 区間の印 | 既にある口を呼ぶ |

## File Structure Plan

### 新しいファイル

```
crates/areka-sakura/src/
├── pace.rs                 # 3 語の値の読み PaceDirective・pace_directive_of と、速さの状態 Pace
├── pace_tests.rs           # 値の読みの表、Pace の状態
└── compile_pace_tests.rs   # 3 語を含む台本の合図の列と時刻
```

### Modified Files

| ファイル | 変えること |
|---|---|
| `crates/areka-parsers/src/sakura/model.rs` | 運搬名 `QUICK_SECTION_TAG_CARRIER`（`"\\_q"`）を足す |
| `crates/areka-parsers/src/sakura/mod.rs` | その `pub use` |
| `crates/areka-parsers/src/sakura/decode.rs` | `decode_bare` に `"_q"` の腕。`GenericCommand { name: "\\_q", raw_args: [] }` にし、印を付けない |
| `crates/areka-sakura/src/duration.rs` | 1 字の間隔を受ける `text_duration_at` を足し、`text_playback_duration` は既定の間隔でそれを呼ぶ |
| `crates/areka-sakura/src/compile.rs` | `scan` に `Pace` と「知らせた状態」、字の 2 つの腕、`\_q` の腕、`\!` の腕の 1 行、合図を差し込む所。`Tracer::command` の引数を減らす。冒頭の説明を直す |
| `crates/areka-sakura/src/strict.rs` | 検出点 `QuickSectionUnreadable`・`BalloonWaitUnreadable`、文面 1 つ、`command_point` |
| `crates/areka-sakura/src/lib.rs` | `mod pace` |
| `crates/areka-emo-text/src/state_reveal_fade.rs` | `\_q` の合図を読む関数。`set_instant_section` の説明に、追記でも下りることを足す |
| `crates/areka-emo-text/src/state.rs` | `apply_cue` の `Custom` に腕を 1 つ。`instant_section` の説明 |
| `crates/areka-emo-text/src/state_append.rs` | `apply_append` で印を下ろす。冒頭の説明（「現れ方の指示には触れない」）を合わせる |
| `crates/areka-runtime/src/consumer_ledger.rs` | `CANONICAL_ROWS` に 3 行。`TextLayer`・`ScriptCompile` の説明 |
| `crates/areka-runtime/src/consumer_ledger_test_support.rs` | `samples()` に同じ 3 組 |
| `crates/areka/src/mcp/check_script_judge.rs` | `command_point` の呼び方、使わなくなる `use`、冒頭の説明 |

直すテスト:

| ファイル | 直すこと |
|---|---|
| `crates/areka-parsers/src/sakura/parse_bare_tag_tests.rs` | `CANONICAL_BRACKETLESS_SPELLINGS` から `_q` を外して 9 綴りにする。`:50`・`:138`・`:200` の期待と、綴りの表を使うテスト |
| `crates/areka-parsers/src/sakura/parse_word_boundary_tests.rs` | `:94` の期待 |
| `crates/areka-sakura/src/compile_parallel_tests.rs` | `:360` の表から `\_q` を外し、読み捨てのテスト（`each_discarded_tag_…`）の台本へ 3 語を足す |
| `crates/areka-sakura/src/strict_tests.rs` | 検出点 23 個、文面 17 個、`command_point` の表を名前と引数の形にする |
| `crates/areka-sakura/src/break_position_tests.rs` | 3 語を含む台本の中断位置を足す |
| `crates/areka-emo-text/src/state_append_tests.rs` | `:603` の `the_instant_section_carries_over` を「追記で下りる」に直す |
| `crates/areka-emo-text/src/state_reveal_fade_tests.rs` | 合図 `\_q` で印が立ち、下りるテストを足す |
| `crates/areka-runtime/src/same_script_everywhere_tests.rs` | 台本から口が動くまでのテストを 1 本足す |
| `crates/areka/src/mcp/check_script_judge_tests.rs`・`check_script_parallel_tests.rs` | 3 語の正しい形、読めない形、流れの中 |
| `crates/areka/src/runtime_tests/alloc_talk_test_support.rs`・`alloc_talk_ways_tests.rs`・`alloc_talk_shiori_tests.rs` | 台本から `\_q` を外し、「一気に出す」と書いた説明を今の時刻に合わせる |

文書（要件 7。実装のコミットと一緒に変える）:

| ファイル | 変えること |
|---|---|
| `doc/ukadoc-coverage/ledger/sakura-script.toml` | 3 語の 4 行を `implemented` にし、注記を実装後の動きに直す。`\_q` の注記の「debug! 記録」と「語境界の欠陥」も消す。`\![sound,wait]` の持ち主を `sound-canon-tags`、`\![wait,syncobject,…]` の持ち主を空にする。実装済みの 4 行には、`crates/` の側に `ukadoc:` の URL の行が要る（運搬名の定数と、担当の種類の説明に書く）。`sound-canon-tags` は `roadmap-draft.md` に行が無いので足し、`owner_count` を合わせる。報告と数の表は、同じフォルダの `README.md` の手順で作り直す |
| `doc/compat-architecture.md` §8 | `:130` の行に基準「台本の時刻の表（始まり・長さ・区切り）を変える命令だけを、組み立てる時に読む」と 3 語を書く。`:264` の行から `\_q` を外す。正典が黙る点の決め（要件の決め 1〜8・12）を、根拠と「SSP で測ったか」を付けて足す |
| `doc/parallel-script.md` | `:90` の文から `\_q` を外し、4 章の表の「トークの進み方と終わり方」に 3 語を足す |
| `doc/ssp-mcp/areka-tools.md` | 表 `diagnostic-kinds` に文面 1 行、`diagnostic-rows` に 2 行、`strict-points` に 2 行。行の数を書いた文（`:169`・`:171`）も直す。`strict_judges_tests.rs` が 3 つの表を読むので、`strict.rs` と同じコミットで変える |

`areka-emo-text` に新しいファイルは足さない。

## System Flows

例: `あ\_qいう\_w[1000]え\_qお`（1 字 50 ミリ秒）の合図の列。

| 始まり | 長さ | 合図 | スコープ |
|---|---|---|---|
| 0 | 0 | 全消し | 0 |
| 0 | 50 | 字「あ」 | 0 |
| 50 | 0 | `\_q`（`1`） | 0 固定 |
| 50 | 0 | 字「いう」 | 0 |
| 50 | 1,000 | 待ち | 0 |
| 1,050 | 0 | 字「え」 | 0 |
| 1,050 | 0 | `\_q`（`0`） | 0 固定 |
| 1,050 | 50 | 字「お」 | 0 |

1 字ごとの時刻は `reveal.rs` の今の式（前の字の時刻 ＋ 1 字の間隔と、塊の頭の遅いほう）で決まる。区間の直後の字は、区間の最後の字から 1 間隔あけて出る。上の例の「お」は 1,100 ミリ秒に出る。`\_qあ\_qい\s[1]う` では「い」と `\s[1]` が 50 ミリ秒に並び、「う」は 100 ミリ秒に出る。式は、`\_q` を使わない台本と共有しているので変えない。

`scan` が命令 1 つを読む流れ:

```mermaid
flowchart TD
    Read[命令を 1 つ読む] --> Kind{種類}
    Kind -->|裸の quick section| Toggle[Pace の入切を反転]
    Kind -->|bang| Apply[Pace に当て 今までどおり写す]
    Kind -->|字と変数| Length[Pace の長さで合図を積む]
    Kind -->|ほか| Same[今までどおり]
    Toggle --> Emitted{合図を積んだか}
    Apply --> Emitted
    Length --> Emitted
    Same --> Emitted
    Emitted -->|積んでいない| Next[次へ]
    Emitted -->|積んだ| Changed{主の表で 知らせた状態と違うか}
    Changed -->|違う| Insert[その合図の直前に知らせを差し込む]
    Changed -->|同じ| Next
    Insert --> Next
```

- 差し込む所は `match` の後の 1 か所だけで、字、選択肢、印、装飾のどの前にも必ず知らせが先に並ぶ。
- パラレルの区間を読む間（`main` が在る間）は差し込まない。区間の表に主の知らせが混ざらない。
- 1 本の中で、知らせは `1` と `0` が交互に並び、最初は必ず `1` である。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2 | `\_q` の入切 | Decode, Pace, ScriptCompile | `Pace::toggle` | 命令 1 つの流れ |
| 1.3, 1.4 | `quicksection` の開始と終了 | PaceReader, Pace | `PaceDirective::Section` | 同上 |
| 1.5 | 1 つの区間を分け合う | Pace | `instant` 1 つ | 同上 |
| 1.6 | 字を同じ時刻に出す | Pace, ScriptCompile | `Pace::text_duration` が 0 | 合図の列の例 |
| 1.7 | 書かれた待ちは残す | ScriptCompile | 待ちの腕と時間つきの `\!` の腕を変えない | 合図の列の例 |
| 1.8 | ほかのタグの順と働き | ScriptCompile | 同じ時刻の合図は積んだ順に配られる | — |
| 1.9 | スコープ・`\c`・`\x` で切れない | ScriptCompile, `click-wait-tag` との約束 | それらの腕で `Pace` に触れない | — |
| 1.10 | `\_q[` の `[` は字 | 字句（変更なし） | `lexer.rs:99-102` | — |
| 1.11 | 読めない `quicksection` | PaceReader, Pace | `SectionUnreadable`・`quick_section_unreadable` | — |
| 2.1, 2.2, 2.3 | 倍率・`%`・`ms` | PaceReader | `CharWait` | 値の読みの表 |
| 2.4 | 省略と `1` は既定 | PaceReader | `CharWait(既定)` | 同上 |
| 2.5 | 0 は一度に出す | PaceReader, Pace | `CharWait(0)` | 同上 |
| 2.6 | 後の指定で置き換え | Pace | `per_char` を上書き。掛ける相手はいつも既定 | — |
| 2.7 | 書いた位置より後ろの全部のスコープ | Pace, ScriptCompile | 状態は 1 本に 1 つ | — |
| 2.8 | 待ちは変えない | ScriptCompile | 1.7 と同じ | — |
| 2.9 | 区間の中の指定は後で効く | Pace | `instant` と `per_char` を別に持つ | — |
| 2.10 | ミリ秒に丸めない | PaceReader | 100 ナノ秒の単位 | 値の読みの表 |
| 2.11 | 読めない値と範囲の外 | PaceReader, Pace | `CharWaitUnreadable`・`balloon_wait_unreadable` | — |
| 2.12 | 値の書き方 | PaceReader | 値の読みの表 | — |
| 3.1 | 1 本の終わりで戻る | ScriptCompile | `Pace` は `scan` のローカル変数 | — |
| 3.2 | 次の 1 本へ持ち越さない | ScriptCompile, TextLayer | `reset_reveal`・`apply_append` | — |
| 3.3 | `\e`・`\-` の後ろは働かない | ScriptCompile（変更なし） | 走査が止まる | — |
| 3.4 | 毎回同じ時刻 | Pace, PaceReader | 時計を読まない純粋な計算 | — |
| 3.5 | 後ろのタグの時刻 | ScriptCompile | `offset` | 合図の列の例 |
| 3.6 | 時間切れの起点 | `BalloonLifecycleSink`（変更なし） | 合図の終わりの最大 | — |
| 3.7 | 中断位置 | ScriptCompile, `break_position.rs`（変更なし） | `ReachMark` | — |
| 3.8 | 区間の字はフェードも動きもしない | TextLayer | 合図 `\_q` | 合図の列の例 |
| 3.9 | `balloonwait` の 0 はふつうの現れ方 | ScriptCompile, TextLayer | 知らせを出さない | — |
| 3.10, 3.11 | 口パク | `areka-seriko`（変更なし） | 合図の長さから字の時刻を求める | — |
| 3.12 | 3 語の無い台本は変わらない | ScriptCompile | `Pace` が既定のままなら、長さも合図の列も同じ | — |
| 3.13 | 3 語を字にしない | Decode, ScriptCompile | `GenericCommand` は字にならない | — |
| 3.14 | 3 語だけの台本と前の台詞 | ScriptCompile | 設計で決めたこと 2・3 | 命令 1 つの流れ |
| 4.1, 4.2, 4.3, 4.4 | バックログに残す・残さない | 合図 `\_q`、`backlog-canon-store` との約束 | 「ほかの spec とのつなぎ方」 | — |
| 5.1 | 流れの中では読み捨て | `parallel.rs`（変更なし）, Decode | 表に足さない | — |
| 5.2, 5.3 | 区間をまたいで主の速さが続く | ScriptCompile | 区間では `Pace` を読み書きせず、差し込まない | 命令 1 つの流れ |
| 6.1 | 正しい形は報告しない | ConsumerLedger, StrictPoints | 表の 3 行 | — |
| 6.2 | 閉じ忘れは報告しない | StrictPoints | 検出点を作らない | — |
| 6.3 | 読めない値は 1 件 | StrictPoints, CheckScript | `command_point` | — |
| 6.4 | 流れの中は `ignored` | `parallel_fault_point`（変更なし） | — | — |
| 6.5 | strict も同じ | StrictPoints, ScriptCompile | `Tracer::command` | — |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6 | 台帳と文書 | 文書の表のファイル | — | — |
| 8.1, 8.2, 8.3, 8.4 | テスト | テストのファイル | — | — |
| 8.5, 8.6, 8.7 | 測りと実機 | 「SSP の測り」「実機の確かめ」 | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| Decode（`decode.rs`） | areka-parsers | 裸の `\_q` を運搬名へ写す | 1.1, 3.13, 5.1 | — | — |
| PaceReader（`pace.rs`） | areka-sakura | `quicksection` と `balloonwait` の値を読む | 1.3, 1.4, 1.11, 2.1–2.5, 2.10–2.12 | `duration.rs`（P0） | Service |
| Pace（`pace.rs`） | areka-sakura | 区間の入切と 1 字の間隔を持ち、字の長さを答える | 1.1–1.6, 2.5–2.7, 2.9 | PaceReader（P0） | Service, State |
| ScriptCompile（`compile.rs`） | areka-sakura | 合図の列を作る | 1.6–1.9, 2.8, 3.1–3.9, 3.12–3.14, 5.2, 5.3 | Pace（P0） | Event |
| StrictPoints（`strict.rs`） | areka-sakura | 読めない値を検出点にする | 6.1–6.3, 6.5 | PaceReader（P0） | Service |
| TextLayer（`state*.rs`） | areka-emo-text | 合図 `\_q` で区間の印を動かす | 3.2, 3.8, 3.9 | ScriptCompile（P0） | Event, State |
| ConsumerLedger（`consumer_ledger.rs`） | areka-runtime | 3 語に受け手がいると宣言する | 6.1 | — | — |
| CheckScript（`check_script_judge.rs`） | areka | 検出点を診断にする | 6.1–6.4 | StrictPoints（P0） | — |

### areka-sakura

#### PaceReader と Pace

| Field | Detail |
|-------|--------|
| Intent | 値を読む純粋な関数と、1 本の中の速さの状態 |
| Requirements | 1.1–1.6, 1.11, 2.1–2.7, 2.9–2.12 |

##### Service Interface

```rust
/// `quicksection` と `set,balloonwait` の値の読みの結果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PaceDirective {
    /// 瞬間表示の区間の入切。
    Section(bool),
    SectionUnreadable,
    /// 1 字の間隔。
    CharWait(TimeSpan),
    CharWaitUnreadable,
}

/// 2 つの命令のときだけ値を読む。ほかの命令は `None`。記録を出さない。
pub(crate) fn pace_directive_of(name: &str, raw_args: &[String]) -> Option<PaceDirective>;

/// 1 本の中の文字の速さ。
pub(crate) struct Pace {
    instant: bool,
    per_char: TimeSpan,
}

impl Default for Pace { /* 区間の外、既定の間隔 */ }

impl Pace {
    pub(crate) fn instant(&self) -> bool;
    pub(crate) fn toggle(&mut self);
    /// 読めない値なら警告を 1 件残す。
    pub(crate) fn apply(&mut self, directive: PaceDirective, raw_args: &[String]);
    pub(crate) fn text_duration(&self, text: &str) -> TimeSpan;
}

// duration.rs
/// 1 字の間隔を `per_char` としたときの、1 塊の長さ。
pub(crate) fn text_duration_at(text: &str, per_char: TimeSpan) -> TimeSpan;
```

- 命令の見分け: `name == "quicksection"` は引数の先頭を、`name == "set"` で引数の先頭が `balloonwait` なら 2 つ目を読む。それより後ろは見ない。
- `text_duration` は、区間の中なら 0、外なら `per_char × 字の数` を返す。字の数え方は `cluster_count` のまま。`TimeSpan::mul_div(字の数, 1)` を使うので、表せない長さは上限に張り付く。
- `Pace` は待ちの長さを答えない。待ちを変える働きを持たないので、口を置かない。

**`quicksection` の値**（前後の空白を落としてから比べる）

| 値 | 結果 |
|---|---|
| 無い、空、`true`、`1` | `Section(true)` |
| `false`、`0` | `Section(false)` |
| ほか（`2`・`True`・`on`） | `SectionUnreadable` |

**`balloonwait` の値**（前後の空白を落としてから、上から順に当てる）

| 形 | 範囲 | 1 字の間隔 | 例 |
|---|---|---|---|
| 無い、空 | — | 既定（50 ミリ秒） | `\![set,balloonwait]` |
| 半角の数字だけ ＋ `%` | 0〜10000 | 既定 × 値 ÷ 100（`mul_div`） | `150%` → 75 ミリ秒 |
| 半角の数字だけ ＋ `ms` | 0〜10000 | 値のミリ秒 | `20ms` → 20 ミリ秒 |
| 「数字」か「数字.数字」 | 0〜100 | 既定 × 値（`TimeSpan::try_from_secs_f64` で最も近い 100 ナノ秒） | `0.33` → 16.5 ミリ秒 |
| ほか、範囲の外 | — | `CharWaitUnreadable` | `-1`・`101`・`1.5%`・`2.5ms`・`20MS`・`1e2`・`.5`・`+1`・`5 ms`・`１` |

- 字の並びを先に確かめてから数に直す。Rust の `parse` は `+5`・`1e2`・`inf` も読むからである。
- 間隔を 1 回だけ丸め、字の数を整数で掛けるので、丸めの差は積もらない。

**`apply` の働き**

| 指令 | 状態 | 記録 |
|---|---|---|
| `Section(b)` | `instant = b` | — |
| `SectionUnreadable` | 変えない | warn `quick_section_unreadable`（値つき）「値を読めないので、区間の状態を変えない」 |
| `CharWait(t)` | `per_char = t` | — |
| `CharWaitUnreadable` | `per_char` を既定へ戻す | warn `balloon_wait_unreadable`（値つき）「値を読めないので、既定の間隔に戻す」 |

#### ScriptCompile（`scan` の変更）

| Field | Detail |
|-------|--------|
| Intent | `Pace` を持って走査し、字の長さと区間の知らせを合図の列に入れる |
| Requirements | 1.6–1.9, 2.8, 3.1–3.9, 3.12–3.14, 5.2, 5.3 |

- ローカル変数を 2 つ足す: `pace: Pace` と、最後に知らせた入切 `told: bool`（初めは `false`）。`SheetProgress` には入れない。区間の中の 3 語は `ParallelRead::Discard` で腕まで届かないので、脇に置く必要が無い。
- `Text` と `SystemVar` の腕は `text_playback_duration` の代わりに `pace.text_duration` を呼ぶ。
- `GenericCommand` の腕の前に、`name == QUICK_SECTION_TAG_CARRIER` の腕を足して `pace.toggle()` だけを呼ぶ。合図も `Tracer::command` も要らない（受け手の表に行が在るので、検出点は出ない）。
- `GenericCommand` の腕は、`pace_directive_of` の答えが在れば `pace.apply` へ渡す。合図の転記、`script_wait`、`WaitForRelease` は今のまま。
- `match` の後で、この命令が合図を積み、`main` が無く、`pace.instant() != told` なら、`before` の位置に知らせを差し込み、`told` を直して `before` を 1 進める。`before` を進めるのは、`ReachMark::items` が「知らせの次＝その命令の最初の合図」までを指すためである。進めないと、字が配られる前に「達した」と数える。
- 差し込むのは `Tracer::spans_up_to` の前とする。知らせの合図は、直後の命令と同じ台本の範囲を持つ。

##### Event Contract

- 合図: `CueCommand::command_carrier("\\_q", ["1"])` か `["0"]`。長さ 0、スコープ 0。
- 順番: `1` と `0` が交互。最初は `1`。区間が閉じないまま台本が終われば `0` は来ない。
- 位置: その状態で配る最初の合図の直前。後ろに合図が無ければ来ない。
- 受け手が 1 本の始まりで状態を戻す。`ClearAll` か追記の合図 `\C` が始まりの印になる。
- パラレルの区間を開く合図の前には、知らせを出さない。まだ知らせていない変化は、区間が閉じた後の最初の合図の前に出る。その間に主の字は無いので、受け手の働きは変わらない。
- 知らない受け手は、ほかの `\!` と同じに読み飛ばす。

**Implementation Notes**

- 中断位置: `\_q` は合図を作らないので `ReachMark` を持たない。今の `Raw` の `\_q` と同じ扱いである。`\_qあ\_q\w9い` を待ちの間に止めると、`\w9` の終わりまでが中断位置になる（要件 3.7）。
- `text_playback_duration` は残す。既存のテストと emo-text の見本が、既定の長さの計算に使っている。

#### StrictPoints

| Field | Detail |
|-------|--------|
| Intent | 読めない 3 語を検出点にし、再生と検査で同じ答えを返す |
| Requirements | 6.1–6.3, 6.5 |

```rust
pub fn command_point(handled: bool, name: &str, raw_args: &[String]) -> Option<DetectionPoint>;
```

| 条件（上から） | 点 | 種類 | 文面 |
|---|---|---|---|
| 誰も拾わない | `CommandUnhandled` | `unknown_command` | 今のまま |
| `choicetimeout` が読めない | `ChoiceTimeoutUnreadable` | `unreadable_argument` | 今のまま |
| `quicksection` が読めない | `QuickSectionUnreadable` | `unreadable_argument` | `MSG_QUICK_SECTION_UNREADABLE`（新） |
| `balloonwait` が読めない | `BalloonWaitUnreadable` | `unreadable_argument` | `MSG_DEFAULTED` |

- 新しい 2 点は `ALL` の末尾に足し、23 個にする。
- `Tracer::command` は `choice_timeout` を受けなくなる。`scan` が選択待ちの区切りのために読む `written_choice_timeout` は残す。
- 要件 6.2: 閉じの無い区間は検出点を作らない。

### areka-emo-text

#### TextLayer

| Field | Detail |
|-------|--------|
| Intent | 合図 `\_q` で `set_instant_section` を呼ぶ |
| Requirements | 3.2, 3.8, 3.9 |

- `apply_cue` の `Custom` に、運搬名 `\_q` の腕を足す。引数が `1` なら立て、それ以外は下ろす。
- 印が立っている間に足す字は、フェードも動きもしない（`glyph_directive`）。印は文字の層に 1 つで、スコープを問わない。区間の中の選択肢の題と印 `\![*]` も、足す字なので同じ扱いになる。
- `apply_append` の終わりで `instant_section` を下ろす。`reveal_override` は今のまま続ける。
- `balloonwait` の 0 では知らせが来ないので、長さ 0 の字にもふつうの現れ方が当たる。
- 先読みの空回しは、同じ `apply_cue` を状態の写しに使う。別の直しは要らない見込み（机上）。

### areka-runtime

`CANONICAL_ROWS` と `samples()` に足す組:

| 名前 | 選別子 | 担当 | 見本の引数 |
|---|---|---|---|
| `QUICK_SECTION_TAG_CARRIER` | なし | `TextLayer` | なし（台本の綴りは `\_q`。`1` を書くと、見本から作る台本が `\_q[1]` になり、`[1]` が字になる） |
| `quicksection` | なし（引数なしの形が在る） | `ScriptCompile` | `true` |
| `set` | `balloonwait` | `ScriptCompile` | `balloonwait`, `1.5` |

担当の種類は増やさない。`areka` の一致のテストは、2 つの担当を `runtime` の外として扱うので変わらない見込み（机上）。

## ほかの spec とのつなぎ方

どれも実装されていない。後から着地する側がつなぎ、両方がそろう場面の決定論のテストもその側が足す。

| 相手 | この spec が渡す物 | 後から着地する側がすること |
|---|---|---|
| `talk-flow-tags` | `Pace::text_duration`。相手の文書の `Pace::text_ms` はこの関数のこと | `\_s` の字の長さを `text_duration` に通す。`\__w` は `offset` から残りを求めるので、区間の字は経過に入らず、何も通さなくてよい。相手の文書の `Pace::wait_ms` は作らない。「それだけでは台本を空でなくしない合図」に合図 `\_q` も数える（`\_q\_n\_n\e` が前の台詞を消さないようにする） |
| `click-wait-tag` | 区間と間隔は `\x` で変わらない。知らせは `\x` の前後で出し直さない | `\x` の腕で `Pace` と `told` に触れない。`ClearPage` で `reset_reveal` を呼ばない（相手の設計のまま）。続きの 1 本は別の台本なので、既定から始まる |
| `backlog-canon-store` | 合図 `\_q` | 下の判定。加えて、「`\__v` だけの台本」の数えに合図 `\_q` も数える（`\_q\__v[disable]\_q\e` が前の台詞を消さないようにする） |
| `talk-fast-forward` | 区間の字の隔たりは初めから 0、`balloonwait` の字は合図の長さとして表に入っている | 合図を飛ばさず順に配る。知らせの合図も項目の 1 つなので、順に配れば印が正しく動く。`\![play,again]` の「待ちも飛ばす」状態は `instant` と別の変数で持つ（同じ変数にすると、`\_q` の反転で字が 1 字ずつに戻る） |
| `check-script-arg-checks` | `command_point(handled, name, raw_args)` | 相手の `command_points` も `choice_timeout` を受けずにこの形で呼ぶ。「引数を診ない `\!`」の一覧に 3 語を足す。相手が先に着地していたら、受け手の表と `command_point` を変えるコミットで一緒に直す |

**バックログの判定**（要件 4）: `BacklogCueSink` は `preview` の列を先頭から見て、合図 `\_q` で区間の入切を、`\__v` で貯める区間をたどる。数えるのは、`disable` の区間の外にある `Text` と `Choice` の文のうち、空白と改行だけでない物である。

- 数えた物が 1 つ以上在り、全部が区間の中なら、その 1 本の字を貯めない。
- 1 つでも区間の外なら、今の設計どおり、届いた字を順に全部貯める。
- 途中で止められても判定は変わらない。`preview` が来なければ、貯める側に倒す。
- `balloonwait` の 0 は合図 `\_q` を出さないので、ふつうの字として貯まる。

試す台本: `\_qあ\_q`（貯めない）、`\![quicksection,1]あ`（貯めない）、`\_qあ\_qい`（「あい」を貯める）、`\_qあ\_q\w9い` を待ちの間に中断（「あ」を貯める）、`\_q選んで\_q\q[はい,a]`（貯める）、`\_q選んで\q[はい,a]\_q`（貯めない）、`\_qあ\_q\__v[disable]い\__v`（貯めない）、`\_qあ\_q　\n`（貯めない）、`\![set,balloonwait,0]あ`（貯める）。

## Error Handling

- 書き損じは作者の誤りで、再生を止めない。警告は、台本を組み立てる時に命令 1 つにつき 1 件出す。strict の時は、今の `choicetimeout` と同じに、検出点の記録も別の宛先へ 1 件残る。
- 長さが表せない時は上限に張り付く。値の上限（1 字 10 秒）では、ふつうの台本で届かない。
- 流れの中の 3 語は、今の `parallel_tag_discarded` の警告 1 件になる。

## Testing Strategy

### どこで回すか

`areka-sakura` の単体テストは、`research.md` 12 節の手当てをした写しなら Linux でも回せる。合格の判定は、どれも Windows で行う。

### Unit Tests

- **`pace_tests.rs`**: 値の読みの 2 つの表の全部の行（例の列の値を含む）。`100`・`10000%`・`10000ms` は受け、その上は受けない。空白と余分な引数。（1.3, 1.4, 1.11, 2.1–2.5, 2.10–2.12）
- **`pace_tests.rs`**: 区間の中で受けた間隔が、区間の後で効く。2 つ目の倍率が既定に掛かる。（2.6, 2.9）
- **`compile_pace_tests.rs`**: 合図の列を「始まり・長さ・合図」の文字列で比べる。
  - 要件の例の表の 6 行と、正典の記述例 3 つ（8.2, 1.1–1.7, 2.1–2.3）
  - 「System Flows」の例の列（3.5）
  - `\_qあ\1い\cう\s[1]\n` と `\p[99999]\_qあ`（1.8, 1.9, 2.7）、`\_q%username`（1.6）、`\_q\![move,…,--time=…]` の待ち（1.7, 2.8）
  - `\_q\e`・`\_q\_q` は合図 0 件。`\![quicksection,0]\e`・`\![set,balloonwait]\e` は全消しと転記の 2 件（3.14）
  - `\_qあ\_qい\s[1]う` の合図の列と、`chunk_reveal_offsets` で求めた字の時刻（あ 0・い 50・う 100 ミリ秒）（1.2, 3.5, 3.11）
  - `\_qあ\e\_qい` と、`\C\_qあ`（3.1–3.3）
  - `\_qあ\![parallel,1]\s[1]\_w[100]\![parallel,0]い`: 区間の表に知らせが無く、待ちは 100 ミリ秒、「い」は長さ 0（5.2, 5.3）
  - `balloonwait` の 0 の字の前に、合図 `\_q` が無い（3.9）
  - 警告の件数と名前（1.11, 2.11）
- **`break_position_tests.rs`**: `\_qあ\_q\w9い`・`\![set,balloonwait,2]あいう` を途中で止めた位置（3.7）
- **`strict_tests.rs`・`compile_parallel_tests.rs`**: 検出点の表、`command_point` の表、3 語の読み捨て（5.1, 6.3–6.5）
- **`state_reveal_fade_tests.rs`・`state_append_tests.rs`**: 合図 `\_q` の `1` と `0` で、間の字だけがフェードも動きもしない。追記の始まりで印が下り、続く字がふつうに現れる。長さ 0 の塊はふつうの現れ方になる（3.2, 3.8, 3.9）

### Integration Tests

- **`same_script_everywhere_tests.rs`**: `\_qあいう\_q\w9え` を本物の再生機で流す。`talk,1` の口は、「あいう」の時刻に 1 回、「え」の時刻に 1 回だけ始まる（3.10, 3.11, 8.3）
- **`check_script_judge_tests.rs`・`check_script_parallel_tests.rs`**: 正しい 3 語と閉じの無い `\_q` は 0 件。`\![quicksection,2]`・`\![set,balloonwait,101]` は `unreadable_argument` が 1 件ずつ。流れの中は `ignored`（6.1–6.4）
- **`strict_judges_tests.rs`**: 文書の 3 つの表と検出点が合う（変更は文書の側だけ。6.5, 7.5）
- 網羅台帳の検査を、更新の後に通す（7.6）

### 確保を数えるテスト

3 つのファイルの台本から `\_q` を外す。`areka-sakura` で、外す前の今のコードの合図の列と、外した後の合図の列が等しいことは、今の `Raw` の腕（合図を作らない）から分かる。実際にも確かめる: 働きを書く前のコードで、3 つのファイルの台本を `\_q` の在る形と無い形の両方で組み立て、合図の列（始まり・長さ・合図）が等しいことを見て記録に残す。Windows で 3 組を 1 回ずつ回し、赤が出たら `alloc-talk-cage-flakes` に記録の在る赤かどうかを見る。

### SSP の測り（最初のタスク）

Windows の PC で、働きを書く前に測る。測るまでは「仮の答え」で作る。違っていたら記録に残し、SSP に合わせるかを開発者が決める（要件 8.6）。時間は、字の直後に置いた `\![raise,…]` が届く時刻の差で測る案とする（試していない）。

| # | 測る点 | 台本の例 | 仮の答え | 外れたら直す所 |
|---|---|---|---|---|
| 1 | `balloonwait` の端数 | `\![set,balloonwait,0.33]` ＋ 100 字 | 16.5 ミリ秒のまま | PaceReader の数だけの行（1 か所の丸め） |
| 2 | 範囲の外の値 | `101`・`-1`・`10001%`・`10001ms` | 既定に戻す | PaceReader の範囲の判定 |
| 3 | 読めない値 | `abc`・`1.5%`・`.5`・`1e2` | 既定に戻す | PaceReader の形の判定、`Pace::apply` の `CharWaitUnreadable` |
| 4 | 2 人目のスコープへの効き方 | `\0\![set,balloonwait,5]あ\1い` | 全部のスコープ | `Pace::per_char` をスコープごとに持つ |
| 5 | `\![quicksection,2]` | 区間の外と中 | 状態を変えない | PaceReader の表と、新しい文面 |
| 6 | 区間の中の `\c` とスコープの切り替え | `\_qあ\1い`・`\_qあ\cい` | 切れない | `scan` の `Clear`・`SpeakerScope` の腕で区間を終える |
| 7 | `\![quicksection,1]` だけで囲んだ台本のバックログ | `\![quicksection,1]あ\e` | 残さない | 合図 `\_q` に始め方を表す引数を足し、判定で見る |
| 8 | 間隔を変えた直後の字と、区間の直後の字 | `あ\![set,balloonwait,20]い`・`\_qあ\_qい\s[1]う` | 「い」は前の字から、それぞれ 1,000 ミリ秒後と 50 ミリ秒後。後の例では「い」と `\s[1]` が同時 | `reveal.rs` の式。3 つの受け手が使うので、この spec では直さず開発者に諮る |
| 9 | `\_q\e` だけの台本 | 前の台詞を出した後に送る | 前の台詞を消さない | 合図を次の合図まで待たずに、`\_q` の位置で出す |

### 実機の確かめ（Windows）

1. `talk,数値` の口を持つ面に `\_q` の台本を流し、口が最新の区切りで 1 回だけ動く（8.7）。検体は `crates/areka-seriko/tests/fixtures/trigger-intervals/`。
2. `\_qあ\e` のように 1 刻みで終わる台本で、バルーンと字が見え、時間切れまで残る。
3. フェードを有効にして、区間の字がいきなり出る。区間の途中で中断して `\C` の台本を続けると、追記の字がフェードする。
4. `\p[2]\_qあ\s[10]` で、既定の面が一瞬見えるか。見えたら記録し、設計で決めたこと 8 の採らなかった案で直すかを開発者に諮る。

## 実装の順番

1. SSP の測り（上の 9 点）。
2. `pace.rs`・`duration.rs` と、その単体テスト。
3. Decode と `scan`、`compile_pace_tests.rs`。同じコミットで、古い前提の `areka-parsers`・`areka-sakura` のテスト、受け手の表の 3 行、確保を数えるテストの台本を直す（`\_q` が効き始めるのと同時に要る）。
4. 文字の層。2〜3 と別のファイルなので、合図の形が決まった後は並べて進められる。
5. 検出点、`check_script`、`areka-tools.md` の 3 つの表。
6. 口パクを通したテスト。
7. 台帳と残りの文書。
8. 実機の確かめ。

`compile.rs`・`decode.rs`・`consumer_ledger.rs` を触るほかの spec とは、同じウェーブで実装しない。着手の時に行番号と行数を測り直す。

## 討議の結果と、残る仮定

2026-12-30 に、開発者の委任を受けた `/kiro-wave` の親セッションが、下の 1〜5 を推奨案で承認した。

| # | 決め | 残る確かめ |
|---|---|---|
| 1 | 区間の直後の字の時刻は、今の式のままにする | SSP の測りの 8 番。違えば開発者が決める（要件 8.6） |
| 2 | 確保を数えるテストの台本から `\_q` を外す。要件 8.4 を直した | 合図の列が変わらないことの確かめと、Windows の 3 組 |
| 3 | 区間の中の選択肢の題と印 `\![*]` も、フェードも動きもしない。要件 3.8 を直した | 文字の層のテスト |
| 4 | `quicksection` の新しい文面は `the quick section takes true, 1, false or 0; playback keeps the current state` | — |
| 5 | `surface_follows` は変えない | 実機の確かめの 4 番。見えたら開発者に諮る |

残る仮定は、SSP の 9 点の仮の答えである。最初のタスクで測る。

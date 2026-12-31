# 設計: seriko-script-triggers

> 2026-12-23・`c8d5837`（ソースは `main` の `e501787` と同じ）を読んで書いた。行番号はこの木のもの。Windows の組み立てとテストは回していない。seriko の中の決め（排他・`\i` の当て方・`yen-e` の引き金）だけは、リポジトリの外の写しに試作を入れて Linux で動かした。結果は `research.md` の 11 章に在る。

## Overview

**Purpose**: ゴーストの作者が台本の `\i[ID番号]` で、シェルの作者が interval の `yen-e` で、サーフェスアニメーションを始められるようにする。`\i` は番号の代わりに `animation*.name` の名前でも指せる。

**Users**: 台本を書くゴーストの作者、`surfaces.txt` を書くシェルの作者、`check_script` で台本を調べる人。

**Impact**: 今は `\i` が知らないタグとして捨てられ、`yen-e` は再生の表に載らない。この設計の後は、どちらも今の再生の表に入り、呼び出しの `start` や `talk` と同じ決まりで進む。時計は増やさず、1 フレーム遅らせる所も作らない。`\i` も `yen-e` も使わないゴーストの絵・時刻・記録は、要件 7.6 と、面の切り替えの引き継ぎ（要件 8.5 の例外）のほかは変わらない。

### Goals

- `\i[番号]`・`\i[名前]` を、合図の時刻に、その指令で出す絵に載せて始める（要件 1〜3）。
- 書かれた `\e` に着いた時刻に、表示中の全部のスコープの `yen-e` を 1 回始める（要件 5・6）。
- 長さ 0 の排他のアニメーションを、始めた時刻ちょうどには再生中と数える（要件 7.6）。
- 始められない `\i` を、警告・`check_script`・厳しい検査の 3 か所で知らせる（要件 3・8）。

### Non-Goals

- `\i[ID,wait]`・`\__w[animation,ID]`・`\![anim,…]`（受け手: `anim-script-control`）。
- pattern定義の呼び出しと `exclusive` の相手の欄で名前を使うこと、`starttalk`・`endtalk`、旧仕様の `\z`、プロパティからの開始、バルーンの面のアニメーション。
- 台本の進み方と、絵の合成のしかたを変えること。

## Boundary Commitments

### This Spec Owns

- 台本の `\i` を運搬名 `ANIMATION_TAG_CARRIER` の汎用コマンドにすることと、使える形・使えない形の線引き。
- 「書かれた `\e` に着いた」の知らせ: 印（`CompiledTalk::script_end`）、受け口の口（`CueSink::script_end_reached`）、呼ぶ所（`TalkDriver`）。
- 番号と名前から相手を 1 つ選ぶ関数 `AnimationPicks::pick`。seriko の腕・厳しい検査・`check_script` がこれだけを使う。
- interval の語 `yen-e` を、組み合わせも含めて動かす語にすること。
- 排他の判定で、始めた時刻ちょうどを再生中と数えること。終わった排他の区間の控え。
- 診断の種類 `missing_animation` と検出点 `AnimationAbsent`。

### Out of Boundary

- `animation*.name` の行の読み方と置き場（`keyframe-definition` の設計が決めた）。この spec は `AnimationKeyframes::name` を読む。同 spec の実装が無いときだけ、その設計の置き場どおりに名前の分を先に作る（「名前の読み取りが無い場合」）。
- 呼び出しの選び方・`exclusive` の相手の決まり・着せ替えと当たり判定の門。今の関数をそのまま通す。
- 並べて流れる台本の側で `\e` をどう扱うか（`parallel-visual-script`）。
- 無い面の `\s` に代わりの面を出すこと（`seriko-missing-surface-default`）。

### Allowed Dependencies

- 依存の向きは今のまま: `dola` ← `areka-sakura` ← `areka-seriko` ← `areka-runtime` ← `areka`。`areka-parsers` と `areka-emo-compose` は `areka-seriko` より左に在る。クレートも外部の依存も足さない。
- `dola` は `\e` も `\i` も知らない。口の名は「台本の終わりに着いた」とし、時刻だけを渡す。
- `areka-seriko` は実行中に `EmoWorld` を見ない。名前は表を作るときに写す。
- `animation_pick.rs` は `table`・`looper`・`actor` を使わない。逆向きに使われる。

### Revalidation Triggers

- `AnimationPicks::pick` か `AnimationPick` の形を変えたとき → `anim-script-control`。
- `AnimationKeyframes::name` の置き場か、空の名前・後の定義を捨てる決まりを変えたとき（`keyframe-definition`）→ `AnimationTable` への写し。
- `CueSink` に包む受け口を足したとき → `script_end_reached` を中へ渡しているかを確かめる。渡し忘れると記録なしで消える。
- `\e` より後ろまで長さを持つ合図を足したとき → `settle_after_tick` の呼ぶ条件。時刻は台本の中の隔たりから求めるので正しいままだが、呼ばれるのが再生の完了まで遅れる。
- `composite-shell` がスコープごとに違うシェルの表を作るとき → `AnimationTable::picks` と `RuntimeWiring` の写しをスコープ単位にする。
- 面の番号を選び直す段を足したとき（`seriko-missing-surface-default`）→ `check_script` の「面が決まる」の条件。

## Architecture

### Existing Architecture Analysis

| 今の作り | 困ること | 答え |
|---|---|---|
| `\e` の腕は走査を抜けるだけで、何も残さない（`compile.rs:293`） | 書かれた `\e` と、台本の末尾を見分けられない | `scan` が、着いた時の `offset` を `CompiledTalk::script_end` に控える |
| 合図の無い台本は、刻みを待たずに終わる（`drive.rs:298-303`） | トークは時刻を持たない | 知らせに時刻を付けず（`None`）、seriko が自分の直前の刻みの時刻を使う |
| `LoopRuntime::refresh` は `is_continuous` が偽の表で何もせずに戻る（`looper_refresh.rs:85-87`） | `never` だけのシェルで、`\i` の絵が次の刻みまで出ない | 台本から番号を始める呼び出しだけ、この門を通さない |
| `playing_at` は、長さ 0 の再生を始めた瞬間に終わったと見る（`looper_exclusive.rs:28-38`） | 看板の出し替えで前の看板が残る | 始めた時刻ちょうどは再生中と数える |
| 終わった再生は、次の評価で表から消える（`looper_play.rs` の `put_top_play`） | 刻みが先に進んだ後に届く同じ時刻の `\i` が、排他を見落とす | 排他の再生が終わった区間を控え、過去の時刻の判定に使う |
| `has_word` が真の面は、毎刻みの早い抜けに当たらない（`looper.rs:543-566`） | `yen-e` を書いただけの面が、毎刻みの費用を払う | 「判定を通るか」と「刻みで見るか」を分ける |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Script[script text] --> Reader[sakura decode]
    Reader --> Compile[compile scan]
    Compile -->|carrier cue| Player[CuePlayer]
    Compile -->|script_end| Driver[TalkDriver]
    Player --> Sink[SerikoSink]
    Driver -->|script_end_reached| Sink
    Sink --> Inbox[seriko inbox]
    Inbox --> ScriptArm[actor_script]
    ScriptArm --> Pick[AnimationPicks]
    ScriptArm --> Refresh[LoopRuntime refresh_for]
    Refresh --> Plays[TopPlays start]
    Refresh --> Armed[Armed yen_e]
    Table[AnimationTable] --> Pick
    World[EmoWorld keyframes] --> Table
    Pick --> Judge[check_script diagnose]
```

**選んだ形**（`research.md` の番号）:

1. `\e` の知らせは **N2**（受け口の口）。合図を増やさないので、`ClearAll`・`TalkStarted`・厳しい検査の順番・合図ごとの `debug!`・空の台本の表のどれも変わらない。`sakura-time-critical` が固定する `\t\e` の空の表も、`range-choice-tag` が走査の後に補う合図も、この知らせに触れない。
2. `yen-e` は **Y1**（引き金の語）。`Armed`・`fire_top_triggers`・`fire_part_triggers` の道に載せる。再生中なら見送ること・部品・着せ替え・先の 1 回・排他を先に決めることは、今の決まりがそのまま当たる。
3. 排他は **X1**。加えて、終わった区間の控えを持つ。X1 だけでは要件 7.3 を満たさない場合が在った（「排他の数え方」）。
4. 使えない形の `\i` は **R1**（読み手で `Raw` のまま）。
5. 名前は `AnimationTable` へ写す。

**守る型**: 受信箱は届いた順、発行は `emit_display` の 1 か所、番号の小さい順の処理、時刻は渡された値だけを使う。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 新しい依存は無い |
| 時刻 | `dola::{TimePoint, TimeSpan}` | `\e` と `\i` の時刻 | 丸めない |
| 記録 | `tracing` | 警告・調べるときの記録 | `.kiro/steering/logging.md` に従う |

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/sakura/
└── decode_animation_tests.rs        # \i の使える形・使えない形
crates/dola/tests/cue/
└── runtime_test_script_end_tests.rs # announce_script_end の順と時刻・既定は何もしない
crates/areka-sakura/src/
├── compile_script_end_tests.rs      # script_end の印
└── drive_script_end_tests.rs        # 呼ぶ回数・時刻・選択待ちとの前後・中断・空の台本
crates/areka-seriko/src/
├── animation_pick.rs                # AnimationPicks・AnimationPick・pick
├── animation_pick_tests.rs
├── actor_script.rs                  # \i の腕と script_end の腕
├── actor_script_tests.rs            # 合図から指令・警告・知らせの口まで
├── looper_script.rs                 # ScriptStart・LoopRuntime の台本から始める口
├── looper_script_tests.rs           # \i の当て方（never だけのシェル・遅れて届いた合図）
├── looper_script_exclusive_tests.rs # 要件 7（長さ 0・3 つ続けた \i・刻みの割り込み）
├── looper_yen_e_tests.rs            # yen-e の一番上・組み合わせ・刻みの費用
├── parts_yen_e_tests.rs             # 部品の yen-e
└── actor_script_fixture_tests.rs    # 検体の断片を通す
crates/areka-seriko/tests/fixtures/script-triggers/
├── surfaces.txt                     # 9110〜 の面（never・yen-e・名前・組み合わせ）
└── README.md                        # 面の一覧・記録の件数・実機の手順
```

検体の断片を `trigger-intervals/` に足さないのは、同じフォルダの README の件数と `actor_trigger_fixture_tests.rs` の期待を変えないためである。面の番号は、9105〜9109 を空けて 9110 から使う。

### 変えるファイル

行数は今の数 → 見込み。上限は 1,000 行。

| ファイル | 行数 | 中身 |
|---|---|---|
| `crates/areka-parsers/src/sakura/model.rs` | 189 → 200 | `ANIMATION_TAG_CARRIER` |
| `crates/areka-parsers/src/sakura/mod.rs` | — | 再輸出 1 つ |
| `crates/areka-parsers/src/sakura/decode.rs` | 494 → 510 | `\i` の腕・素通しの説明から `\i` を外す |
| `crates/areka-parsers/src/shell/interval.rs` | 143 → 144 | `WORDS` に `yen-e` |
| `crates/dola/src/cue/sink.rs` | 165 → 175 | `script_end_reached` |
| `crates/dola/src/cue/runtime.rs` | 433 → 447 | `announce_script_end` |
| `crates/areka-sakura/src/compile.rs` | 667 → 680 | `script_end` の印 |
| `crates/areka-sakura/src/drive.rs` | 794 → 820 | 欄 `script_end`・呼ぶ所 2 つ |
| `crates/areka-sakura/src/strict_tap.rs` | 229 → 240 | 転送 |
| `crates/areka-sakura/src/strict.rs` | 250 → 260 | `AnimationAbsent`・文面 |
| `crates/areka-runtime/src/scope_cue.rs` | 198 → 202 | 転送 |
| `crates/areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs` | 462 → 463・— | 行 1 つと、その見本の行 |
| `crates/areka-runtime/src/frame/wiring.rs` | 451 → 470 | 選び方の表の写しと読み書きの口 |
| `crates/areka-runtime/src/frame/switch.rs` | 937 → 945 | 差し替えで写しを替える |
| `crates/areka-runtime/src/skin_switch.rs` | — | `SwapFinish::Shell` に欄 1 つ |
| `crates/areka-runtime/src/lib.rs` | 787 → 791 | 起動で写しを入れる |
| `crates/areka-seriko/src/lib.rs` | 93 → 97 | `mod` と再輸出 |
| `crates/areka-seriko/src/table.rs` | 713 → 735 | `LoopTrigger::YenE`・採録・`picks` |
| `crates/areka-seriko/src/table_combination.rs` | 153 → 175 | `judged_each_tick`・`moves_each_tick` |
| `crates/areka-seriko/src/trigger.rs` | 374 → 405 | `StartBasis`・`YenE` の腕・`log_fired` |
| `crates/areka-seriko/src/looper.rs` | 933 → 945 | 欄 `seen_through`・`StartBasis` の受け渡し・`mod` |
| `crates/areka-seriko/src/looper_refresh.rs` | 326 → 355 | `refresh_for` |
| `crates/areka-seriko/src/looper_calls.rs` | 407 → 445 | `start_from_script`・きっかけごとの記録 |
| `crates/areka-seriko/src/looper_exclusive.rs` | 199 → 230 | X1・控えの読み書き |
| `crates/areka-seriko/src/looper_play.rs` | 221 → 232 | 終わりの控えを書く・始めた時刻では外さない |
| `crates/areka-seriko/src/looper_stage.rs` | 243 → 250 | 面を離れたら控えを捨てる |
| `crates/areka-seriko/src/{looper_start,looper_trigger,looper_shared}.rs` | 194・387・177 → ほぼ同じ | `StartBasis`・`holder_at` の引数 |
| `crates/areka-seriko/src/origin.rs` | 319 → 330 | `CellHistory` に排他の区間 |
| `crates/areka-seriko/src/{parts,parts_trigger,parts_refresh,parts_walk,parts_drop}.rs` | 792・190・237・331・324 → parts だけ 805 | `TopOrigin::yen_e`・`moving_visible`・`YenE` の腕 |
| `crates/areka-seriko/src/actor.rs` | 791 → 830 | メッセージ 2 種・腕の振り分け |
| `crates/areka-seriko/src/actor_sink.rs` | 212 → 245 | `\i` の知らせの口・`script_end_reached` |
| `crates/areka-seriko/src/skin_facts.rs` | 131 → 165 | `with_animations`・`animation_missing` |
| `crates/areka-mcp/src/tools/check_script.rs` | 120 → 123 | `Kind::MissingAnimation` |
| `crates/areka/src/mcp/check_script_judge.rs` | 155 → 195 | スコープごとの面・`missing_animation` |
| `crates/areka/src/mcp/check_script.rs` | 81 → 84 | 選び方の表を事実へ足す |

`compile.rs` は、`main` に設計の在る spec が全部入ると 960 行前後になる（`talk-flow-tags` の設計の見積もり）。着手した時に測り、この spec の 13 行で 1,000 行を超えるなら、同 spec の設計が決めた分け方を先に行う。

文書（実装のときに直す）: `doc/ssp-mcp/areka-tools.md`・`doc/compat-architecture.md` §8・`doc/ukadoc-coverage/ledger/{assets,sakura-script}.toml`・`doc/ukadoc-coverage/roadmap-draft.md` の担当の数・`.kiro/specs/completed/parallel-visual-script/brief.md` と `.kiro/specs/anim-script-control/brief.md` の申し送り（まだ写されていなければ）。

名前の読み取りが `main` に無いときは、「名前の読み取りが無い場合」の表のファイルが加わる。

**今の動きを固定していて、期待を直すテスト**:

| テスト | 直す中身 |
|---|---|
| `crates/areka-parsers/src/sakura/{decode_tests,decode_font_tests,parse_noted_tests}.rs` と `crates/areka/src/mcp/check_script_judge_tests.rs`（`row02`）の `\i[…]` を知らないタグの例に使う所 | 別の知らないタグ（`\m[umsg,0,0]`）に替える。`\i[a,b]` の例は変わらない |
| `crates/areka-parsers/src/shell/interval_combination_tests.rs`（`refused_combinations_carry_full_spelling_and_fault`） | `yen-e` の組み合わせを、動く側と `StartWordsTwice` などへ移す |
| `crates/areka-seriko/src/table_always_tests.rs`・`table_combination_tests.rs`・`table_interval_words_tests.rs`・`table_parts_tests.rs`・`table_tests.rs`・`table_trigger_tests.rs`・`table_calls_tests.rs`（1 つずつ） | 「採らない語」の例を `yen-e` から `endtalk` に替える |
| `crates/areka/src/mcp/check_script_judge_tests.rs`・`crates/areka/src/runtime_tests/strict_judges_tests.rs`・`crates/areka-sakura/src/strict_tests.rs` | 種類・表・検出点の数を、着手した時の数に 1 ずつ足す（今の木では、足した後に 12 行・18 行・17 個になる。`check-script-arg-checks` が先なら表は 39 行目・検出点は 21 個） |
| `crates/areka-runtime/src/frame/scope_delta_tests.rs`・`crates/areka/src/runtime_tests/frame/{switch_finish_tests,switch_finish_box_tests,switch_finish_face_tests,switch_cursor_tests}.rs` | `SwapFinish::Shell` に足した欄を組み立てに書く |
| `crates/areka/src/mcp/check_script_judge_tests.rs` の手書きの表 `Table` | `SkinLookup::pick_animation` の実装 |
| `script-impact-tiers` が先に入っていて、`\i` を未実装のタグの例に使うテストが在れば、それ | 別の知らないタグに替える |

seriko の 7 つは、試作で赤になったテストの全部である（`research.md` 11.3）。

## System Flows

### `\i` の流れ

```mermaid
sequenceDiagram
    participant P as CuePlayer
    participant S as SerikoSink
    participant A as actor_script
    participant L as LoopRuntime
    participant O as output
    P->>S: Emote 20 at T
    P->>S: carrier i 61 at T
    S->>A: Cue Emote
    A->>O: Show 20
    S->>A: Cue i 61
    A->>A: surface_of and pick
    A->>L: refresh_for T with Animation 61
    L->>L: triggers and acts up to T
    L->>L: TopPlays start 61 at T
    L->>L: settle and head frame
    L-->>A: Show with frame 61
    A->>O: Show 20 with 61
```

- 2 つの合図は同じ `tick` の中で続けて配られ、受信箱も届いた順なので、`\i` を当てる時には面が替わっている（要件 1.2・1.3）。
- 始まりの時刻は `cue.fire_time`。刻みより前の時刻でも丸めない（要件 9.2）。絵は、今の決まりどおり `max(始まり, 直前の刻み)` の時刻のものを出す。

### `\e` の流れ

```mermaid
sequenceDiagram
    participant D as TalkDriver
    participant P as CuePlayer
    participant T as StrictTap and ScopeGate
    participant S as SerikoSink
    participant A as actor_script
    D->>P: tick now
    P->>S: all cues due by now
    alt completed or waiting for choice
        D->>P: announce_script_end offset
        P->>T: script_end_reached Some time
        T->>S: script_end_reached Some time
        S->>A: ScriptEnd
    end
    D->>D: picked choice or ChoiceWaiting or TalkDone
    A->>A: refresh_for each shown scope with YenE
```

- 合図の無い台本では、`on_start` が登録前の受け口へ `script_end_reached(None)` を直に配ってから、今と同じく `finish_strict` → `TalkDone` へ進む。
- `\e` の知らせは、その刻みで時刻の来た合図をすべて配った後に出る。同じ時刻の `\s`・`\![bind]`・`\i` は、受信箱で必ず先に当たる。

## Requirements Traceability

| 要件 | 要点 | 部品 | 口 |
|---|---|---|---|
| 1.1 | 時刻どおりに 1 回始める | `\i` の腕・`refresh_for`・`start_from_script` | `ScriptStart::Animation` |
| 1.2, 1.3 | `\s` との前後 | 合図の順・受信箱（今の作り） | — |
| 1.4, 1.5, 1.8 | interval を問わず `start` と同じ | `TopPlays::start`・`AnimationPicks` | — |
| 1.6, 7.5 | 頭からやり直す | `TopPlays::start` | — |
| 1.7 | 続けた `\i` | `\i` の腕（1 件ずつ） | — |
| 1.9 | 待たせない | 運搬名の合図（長さ 0） | — |
| 1.10 | 前の台詞を消す | `compile` の `ClearAll`（今の決まり） | — |
| 1.11 | 呼ばれなければ動かない | `CallOnly`（今の作り） | — |
| 2.1〜2.5 | 番号と名前 | `AnimationPicks::pick` | `AnimationPick` |
| 2.6 | 部品は探さない | `\i` の腕（`surface_of` の面だけを引く） | — |
| 3.1, 3.2 | 無いときの警告 | `\i` の腕 | — |
| 3.3, 3.5 | 使えない形 | 読み手の `\i` の腕・`compile` の `raw_ignored` | — |
| 3.4 | 大きすぎる数字 | `AnimationPicks::pick` | `Missing` |
| 4.1〜4.5 | 名前の行 | `keyframe-definition` の読み取りか、「名前の読み取りが無い場合」 | `AnimationKeyframes::name` |
| 4.6 | 読む所は 1 つ | `AnimationTable` は `EmoWorld::keyframes` だけを読む | — |
| 5.1 | 全部のスコープ | `script_end` の腕・`current_surfaces` | `SerikoMsg::ScriptEnd` |
| 5.2 | 最初の `\e` だけ | `scan`・`Option::take` | `script_end` |
| 5.3 | 選択待ちの前に 1 回 | `TalkDriver::settle_after_tick` | `announce_script_end` |
| 5.4, 5.10 | 空の台本・終わりを待たせない | `TalkDriver::on_start`・`seen_through` | `script_end_reached(None)` |
| 5.5, 5.6 | `\e` の無い末尾・`\-`・中断 | `scan`・`on_close` | — |
| 5.7 | 再生中なら続ける | `fire_top_triggers`・`Armed::commit` | — |
| 5.8 | 部品 | `fire_part_triggers`・`TopOrigin::yen_e` | `StartBasis` |
| 5.9, 6.2 | 過ぎた `\e` を始めない | `Armed::next_starts_into`（起点の条件） | `StartBasis::yen_e` |
| 5.11 | 小文字の完全一致 | `table.rs` の採録 | — |
| 6.1, 6.3 | 組み合わせ | `needs_bind`・`once_first`（今の印） | — |
| 6.4, 6.5, 6.6 | 組める範囲 | `interval.rs` の `WORDS` | — |
| 7.1 | 止められて始めない | `holder_at` | `EndedExclusive` |
| 7.2 | 相手を止める | `settle` | — |
| 7.3 | 書いた順 | `holder_at`・終わった区間の控え | `EndedExclusive` |
| 7.4 | 1 つの `\e` で同時 | `start_top_at`（今の順） | — |
| 7.6 | 長さ 0 も再生中 | `playing_at` | — |
| 7.7 | 止めた `always` を消さない | 排他の数え方の始め直し | — |
| 8.1 | 知らないと報告しない | 読み手の腕・受け手の表の 1 行 | — |
| 8.2, 8.5 | 知らせを報告しない・変えない | 受け口の口（合図でない） | — |
| 8.3 | 始めた記録 | `log_fired`・`start_from_script` | — |
| 8.4 | 採録の記録 | `table.rs` の採録 | — |
| 8.6, 8.7 | `missing_animation` | `diagnose`・`animation_missing` | `Kind::MissingAnimation` |
| 8.8 | 厳しい検査 | `SerikoSink::emit_with`・`\i` の腕 | `CueProbe` |
| 9.1, 9.2 | 時刻を渡すテスト | テスト方針 | — |
| 9.3 | 実機 | 検体の断片・「実機の確かめ」 | — |
| 9.4, 9.5, 9.6 | 台帳・§8・道具の文書 | 「文書」 | — |

## Components and Interfaces

| Component | Layer | Intent | Req | 依存（P0） | Contracts |
|---|---|---|---|---|---|
| `\i` の腕（読み手） | parsers | `\i` を運搬名へ写す | 1, 3.3, 3.5, 8.1 | なし | Service |
| 台本の終わりの知らせ | dola・sakura | 書かれた `\e` を 1 回知らせる | 5, 8.2, 8.5 | `CuePlayer` | Event |
| `AnimationPicks` | seriko | 番号か名前から相手を 1 つ選ぶ | 2, 3.1, 3.4, 8.6, 8.8 | `AnimationTable` | Service |
| `actor_script` | seriko | `\i` と `\e` のメッセージを当てる | 1, 3, 5.1, 8.3 | `LoopRuntime` | Event |
| `refresh_for` | seriko | 作り直しの中で台本からの開始を当てる | 1, 5, 9.2 | `TopPlays`・`start_top_at` | Service |
| 排他の数え方 | seriko | 長さ 0 と過ぎた時刻の判定 | 7 | `CellHistory` | State |
| `yen-e` の引き金 | parsers・seriko | 語・組み合わせ・部品 | 5, 6 | `Armed` | State |
| `missing_animation` | seriko・sakura・mcp・runtime | 無い相手を知らせる | 8.6〜8.8 | `AnimationPicks` | Service |

### 台本の読み手

#### `\i` の腕

```rust
/// `\i[ID]`（サーフェスアニメーションの再生）を載せる汎用コマンドの運搬名。
pub const ANIMATION_TAG_CARRIER: &str = "\\i";
```

| 綴り | 答え |
|---|---|
| `\i[61]`・`\i[看板]` | `GenericCommand { name: "\\i", raw_args: ["61"] }` |
| `\i`・`\i[]`・`\i[""]` | `Raw` と `ReadNote::UnknownTag`（今までどおり） |
| `\i[61,wait]`・`\i[61,]` など欄が 2 つ以上 | 同上 |

- 腕は `decode_tag` に置き、「引数がちょうど 1 つで空でない」のときだけ写す。残りは `decode_passthrough_tag` へ流す。裸の `\i` は `decode_bare` の素通しのままにする。
- `\i[""]` を `\i[]` と同じにするのは、空の名前が要件 4.3 で必ず捨てられ、指せる相手が無いためである。
- `\i` の合図は長さ 0 の `GenericCommand` の腕を通るので、`compile` に `\i` のための分岐は要らない。頭の `ClearAll` も今の決まりで付く。`\p[2]\i[5]` は、`surface_follows` が `\i` を読み飛ばすので、今と同じく既定の面を出してから始まる。
- `check-script-arg-checks` が先に入っていれば、`\i` の引数の検査は「誤りなし」（`ArgFaults::NONE`）を返す。
- `anim-script-control` は、この腕の条件を 2 つの欄まで広げればよい。

### 台本の終わりの知らせ

#### 印

```rust
pub struct CompiledTalk {
    pub sheet: CueSheet,
    pub end: TalkEndReason,
    /// 書かれた `\e` に着いたなら、台本の起点からの隔たり。`\e` の無い末尾と `\-` は `None`。
    pub script_end: Option<TimeSpan>,
}
```

`scan` の `Instruction::End | Instruction::Quit => break` を 2 つに分け、`End` の腕だけが今の `offset` を控えて抜ける。走査は最初の `\e` で止まるので 1 つしか残らない。`compile` と `compile_strict` は同じ `scan` を通るので、印も同じになる。

真偽でなく隔たりを持つのは、時刻を再生の占有の終わりに頼らずに求めるためである。

#### 受け口の口

```rust
pub trait CueSink {
    /// 台本が、書かれた終わりの命令に着いた（トークにつき高々 1 回）。`at` は着いた時刻で、`None` は
    /// 再生機が時刻を持たないまま終わる台本（合図が 1 つも無い台本）。既定は何もしない。
    fn script_end_reached(&mut self, at: Option<TimePoint>) {
        let _ = at;
    }
}

impl CuePlayer {
    /// 台本の時刻 `script_time` を今の起点で絶対の時刻に直し、登録順に 1 回ずつ配る。
    pub fn announce_script_end(&mut self, script_time: TimeSpan);
}
```

先例は `choice_wait_began` と `announce_choice_wait` である（`sink.rs:54`・`runtime.rs:190`）。時刻は `origin() + script_time` で、起点の置き直し（待つ指令の解き・`talk-fast-forward`）に付いて動く。

**中へ渡す受け口**: 受け口を包む本番の型は `StrictTap` と `ScopeGate` の 2 つだけである（`impl CueSink` の全部を grep した）。どちらも中の受け口へそのまま渡す。`StrictTap` は検査の控えに触れない。`ScopeGate` はスコープを見ない。

#### 呼ぶ所

`TalkDriver` に欄 `script_end: Option<TimeSpan>` を足し、`on_start` で `CompiledTalk` から写す。知らせるたびに `take()` するので、2 度目は無い。

| 場面 | 呼ぶ所 | 時刻 |
|---|---|---|
| 合図の無い台本 | `on_start` の空の表の枝の先頭。`self.sinks` へ直に配る | `None` |
| ふつうの終わり | `settle_after_tick` の先頭（`is_completed()` が真） | `\e` の時刻 |
| 選択待ち | 同じ所（`WaitingForChoice`）。`resolve_picked` と `ChoiceWaiting` の送り出しより前 | `\e` の時刻 |
| 中断（`on_close`）・`\-`・`\e` の無い末尾 | 呼ばない | — |

- 選択待ちの区切りは台本の末尾に高々 1 つなので、`WaitingForChoice` になった時は `\e` に着いている。待つ指令の区切り（`WaitForRelease`）では呼ばない。
- 引き継いだ選択が区切りで即座に解ける道でも、解く前に呼ぶ。
- `TalkDone` より前に積むので、受信箱では必ず `TalkEnded` より前に着く。
- 合図の無い台本は、`\e` だけの台本に限らない。`\0\e`・`\*\e`・知らないタグだけの台本・（`sakura-time-critical` の後の）`\t\e` も同じ枝を通る。
- 終わりの知らせを送る時機は変わらない（要件 5.10）。

**並べて流れる台本**: `parallel-visual-script` の区間も同じ `scan` を通ると `script_end` を持つ。この知らせを呼ぶのは主の流れの `TalkDriver` だけとし、区間の側は `script_end` を読まない。実装のときに同 spec の `brief.md` へこの条件を書き足す。

#### seriko での受け方

`SerikoSink::script_end_reached` は `SerikoMsg::ScriptEnd { at: Option<TimePoint> }` を、`send`（定常の列）で受信箱へ積む。トークの列に積まないのは、合図の無い台本では `started` が偽のままで、列の容量を返す `TalkEnded` が来ないためである。届く順は列をまたいで送った順になる。`spawn_seriko` の出口も、`TalkLane` を通さず今の `out` のまま使う。送れなければ `origin_set` と同じく `error!` を 1 行残す。

受けた側の決まり:

1. シェルの表が `yen-e` を 1 本も採っていなければ、何もせず戻る。記録も出さない（要件 8.5）。
2. 時刻は `at`、`None` なら `LoopRuntime::seen_through`。これは、処理した刻みの時刻と、作り直しをした出来事の時刻の最大である。seriko の刻みは 16 ミリ秒ごとなので、直前のフレームの時刻に当たる。出来事の時刻を含めるのは、刻みと刻みの間に出した面で始まりが面の見え始めより前にならないようにするため。
3. `seen_through` も `None` なら、`debug!` を 1 行残して戻る。面を出す処理は必ず `refresh` を通って `seen_through` を進めるので、このときに表示中の面は無い。
4. `ScopeStates::current_surfaces(Slot::Shell)` の昇順で、面の在るスコープごとに `refresh_for(…, ScriptStart::YenE)` を呼び、出た指令を `emit_display` で出す。バルーンの面は回さない。

この形にしたので、dispatcher と `StartTalk` は変えない。

### 相手の選び方

```rust
/// 面ごとの、`\i` で指せるアニメーション。シェルの表と一緒に 1 度だけ作る。
#[derive(Debug, Default)]
pub struct AnimationPicks { /* BTreeMap<u32, SurfacePicks> */ }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AnimationPick {
    Found { id: u32 },
    /// 同じ名前が 2 つ以上のアニメーションに付いている。`id` は選んだ番号、`all` は名前の付いた番号の全部（昇順）。
    Shared { id: u32, all: Vec<u32> },
    Missing,
}

impl AnimationPicks {
    pub fn pick(&self, surface_id: u32, text: &str) -> AnimationPick;
}

impl AnimationTable {
    pub fn picks(&self) -> &Arc<AnimationPicks>;
}
```

- `SurfacePicks` は、再生の表に採った番号の集まりと、名前 → 番号の列（採らなかった番号も含む・昇順）を持つ。
- `text` が半角の数字だけなら番号として読む。`u32` に収まらなければ `Missing`。`007` は 7。`+5` は名前として探す。
- それ以外は名前として、大文字と小文字を区別した完全一致で引く。採った番号のうち最小を選び、無ければ `Missing`。名前の付いた番号が 2 つ以上なら `Shared`。
- 「再生できる」は、再生の表に載っていることとする。着せ替えが無効なもの・`always`・当たり判定に乗っている間だけ動くものは載る。`starttalk`・動かさない組み合わせ・コマの無いものは載らない（要件 1.8・A1）。
- `AnimationTable::from_world_and_films` は、表ができた後に `world.keyframes().surface(面)` の `animations` から名前を写す。`SurfaceKeyframes::named()` は使わない。同じ名前の element が在ると element だけを返すためである（要件 2.5）。読み込みの記録は足さない（要件 4.5）。
- 使う所は 3 つ: seriko の `\i` の腕、`check_script`、後の `anim-script-control`。厳しい検査は `\i` の腕の答えをそのまま使う。

### seriko: `\i` の腕

```rust
pub(super) fn on_animation<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    cue: &TalkCue,
    tokens: &[&str],
    probe: Option<&CueProbe>,
);

pub(super) fn on_script_end<O: SurfaceOutput>(
    states: &mut ScopeStates,
    loop_runtime: &mut LoopRuntime,
    out: &mut O,
    at: Option<TimePoint>,
);
```

`\i` の手順:

1. `states.surface_of(スコープ, Shell)` が `None` なら、`event = "animation_no_surface"` の `warn!`（スコープ・書かれた ID）を残して終わる。検査には残さない。
2. `picks.pick(面, ID)` を引く。`Missing` なら `event = "animation_missing"` の `warn!`（スコープ・面の番号・書かれた ID）を残し、`probe` が在れば `DetectionPoint::AnimationAbsent.finding()` を知らせて終わる。
3. `Shared` なら `event = "animation_name_shared"` の `warn!`（名前の付いた番号の全部・選んだ番号）を残して続ける。
4. `refresh_for(スコープ, Shell, cue.fire_time, states, ScriptStart::Animation(id))` を呼び、指令が出れば `emit_display` で出す。`catch_up` は呼ばない。`refresh_for` が、始める前に `fire_time` まで引き金と働きのコマを当てるためである。

`tokens` が 1 つでないか、正準でない合図なら、`bind` の腕と同じく自分宛ての壊れ物として `warn!` を残す。

**厳しい検査の口**: `SerikoSink::emit_with` は、`\i` の合図のときだけ `SerikoMsg::ProbedCue { cue, probe }` を送る。今の面は seriko の本体しか知らないので、判定も本体が行う。先例は、文字の層が箱の有無を後から知らせる `BalloonBoxMissing` である。`ProbedCue` は、`Cue` と同じく `send_burst` で送り、`TalkLane` を通す。

### seriko: 作り直しの中での開始

```rust
/// 作り直しに添える、台本からの開始。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ScriptStart {
    None,
    /// `\i` が選んだ一番上の animation。
    Animation(u32),
    /// 書かれた `\e`。
    YenE,
}

impl LoopRuntime {
    pub(crate) fn refresh_for(
        &mut self,
        scope: &ActorKey,
        slot: Slot,
        at: TimePoint,
        states: &mut ScopeStates,
        start: ScriptStart,
    ) -> Option<DisplayCommand>;
}
```

今の `refresh` は `refresh_for(…, ScriptStart::None)` にする。呼び手とテストは直さない。`refresh` の中身への差し込みは 4 か所である。

| 所 | 変えること |
|---|---|
| 頭 | `seen_through` を `at` まで進める |
| `is_continuous` の門（`:85`） | `ScriptStart::Animation` か、面の切り替えで引き継ぐ再生が在る（`carried` が真・`:70` で求まる）なら通す |
| 引き金の判定（`:139`） | `StartBasis::yen_e` に、`YenE` のときだけ `Some(at)` を渡す。部品には `TopOrigin::yen_e` で渡す |
| その直後 | `Animation(id)` なら `start_from_script` を呼び、`id` を `heads` に足す |

- `start_from_script` は、`TopPlays` を組んで `start` を 1 回呼ぶ自由関数で、`looper_calls.rs` に置く。排他の門・前の時計の控え・止めた `always` の印を消すこと・相手を止めることは、呼び出しの `start` と同じ道を通る。
- 引き継ぎで門を通すのは、始まり方を問わない。`never` や抽選だけのシェルでも `shared-index` の再生が新しい面で続く（今は消える）。抽選だけの今のシェルの見え方も変わるので、要件 8.5 の例外にする。
- `heads` に在る番号は、続く段が頭のコマを同じ指令に載せる。待ちの在る頭は次の刻みが置く（今の決まり）。
- 始めた時刻の働きのコマは、続く `run_top_calls` が当てる。
- 記録は `TopPlays` に、きっかけ（呼び出し・`\i`）の欄を足して分ける。`\i` の文面は「台本の \i で再生を始めた（頭から）」「排他のアニメーションの再生中ゆえ始めない（\i）」の `debug!` で、スコープ・番号・時刻を持つ。呼び出しの文面は変えない（要件 8.3・8.5）。
- `has_trigger` は、作り直しでは「判定を通る語が在るか」（`has_word`）で決める。刻みの `top_kinds` は「刻みで見る語が在るか」（`judged_each_tick`）で決める。

### 排他の数え方

**X1**: `playing_at` で `play.started_at == at` なら真を返す。`holds` を通じて `holder_at`（始めさせない）と `settle`（止める・絵を消す）の両方に効く。

効き方の違い（排他のアニメーションを持つ面だけ）:

| 始まり方と形 | 今 | X1 の後 |
|---|---|---|
| `always` | 始まっていれば再生中 | 同じ |
| 先頭に待ちが在る（`Pending`） | 再生中 | 同じ |
| 長さ 0 の排他の相手が `always` | 止まらない | 止まって、同じ評価の中で同じ時刻に頭から始め直す。消えた絵は指令に載せない |
| 長さ 0（待ち 0 のコマ 1 つ）の抽選・3 語・呼び出し・`\i`・`yen-e` | 1 度も再生中にならず、相手を止めない | 始めた時刻に相手を止め、残った絵も消し、同じ時刻の相手を始めさせない |
| 待ち 0 の `-1` だけのコマ | 相手の絵が残る | 相手の絵が消え、自分は何も出さない |
| `shared-index` の引き継ぎ | 頭のコマから続くときだけ、切り替えの時刻に始まる | その場合だけ、切り替えの時刻に再生中と数える |

**今のテストで期待が変わるものは無い**。試作で X1 だけを入れ、`areka-seriko` の単体 1,108 本と結合 30 本を回した。赤は、環境で動かない 4 本だけで、入れる前と同じだった。

**終わった区間の控え**: X1 だけでは要件 7.3 を満たさない。刻み（16 ミリ秒ごと）が先に進んだ後に、それより前の時刻の合図が届くのはふつうに起きる（トークの刻みは 50 ミリ秒ごと）。`\i[60]\i[61]\i[62]` では、2 つ目を当てる作り直しが 60 の再生を片付け、3 つ目が 60 を見落として始まった（試作で確かめた）。そこで、控えを持つ。

```rust
/// 排他のアニメーションの、自然に終わった再生の区間（animation につき最後の 1 つ）。
#[derive(Clone, Copy, Debug)]
pub(crate) struct EndedExclusive { animation: u32, started_at: TimePoint, ended_at: TimePoint }
```

- 置き場は `CellHistory` の 2 つ目の欄。`holder_at` の呼び手は全部 `history` を持っているので、引数の並びを広げずに渡せる。評価の頭の `clear` では消さず、面を離れた時・表の差し替え・スコープを忘れた時に消す。
- 書くのは `put_top_play` の 2 か所（末尾に着いた・負の番号で止まった）だけ。`settle`・`stop`・門が閉じて終わったものは控えない。
- `holder_at` は、再生中のものに加えて、控えの `started_at <= at` かつ（`at == started_at` か `at < ended_at`）のものも数える。`settle` は控えを見ない。控えを読むときも、`holds` と同じく着せ替えが外れた排他（`undressed`）は数えない。
- 長さ 0 の排他の再生は、始めた時刻と同じ時刻の評価では表から外さない（`put_top_play` の条件に足す）。次の評価が外す。
- 長さ 0 の排他が止めた `always` は、止めた時刻と排他の終わりが同じなので、その評価の終わりに同じ時刻で始め直し、頭のコマを同じ指令に載せる。次の刻みまで待つと、欄が最大 16 ミリ秒ほど消える（検証で動かして確かめた）。この始め直しは `settle` が止めた `always` だけに当て、同じ時刻に後から来るほかの相手を止める決まりは変えない。後から来た長さ 0 の排他にも、同じ形で当たる。長さの在る排他が止めた `always` は、今と同じ `reopened_at` の道で、排他が終わった時刻から始め直す。
- この始め直しは試作で動かしていない。実装では、`always` の欄が 1 度も消えないことを確かめるテストを先に書く。

SSP の測りとの照らし（検体と同じ形の面で、試作で確かめた）:

| 台本 | SSP | 試作 |
|---|---|---|
| `\i[63]` の後、別の時刻に `\i[64]` | 64 だけ（M1） | 後の看板だけ |
| 続けて `\i[63]\i[66]` | 66 は始まらない（M2） | 3 つ続けても先の 1 つだけ。刻みが割り込んでも同じ |
| `\i[63]` の後、別の時刻に `\i[66]` | 63 の絵が消える（M3） | 消え、66 の `-1` で何も無くなる |
| `\i[64]` の後、別の時刻に `\i[63]` | 測っていない | 後の看板だけ |
| 待ち 0 の `-1` だけの排他を `\i` | 測っていない | 前の看板が消える |

### `yen-e` の引き金

**読み手**: `interval.rs` の `WORDS` に `yen-e` を足す。組み合わせの判定は今の順のまま当たる。

| 綴り | 答え |
|---|---|
| `bind+yen-e`・`runonce+yen-e`・`bind+runonce+yen-e`（語の順は問わない） | 動く組み合わせ。始める語は `Other("yen-e")` |
| `yen-e+random,5`・`yen-e+sometimes`・`yen-e+rarely`・`yen-e+periodic,3`・`yen-e+talk,3` | `StartWordsTwice` |
| `yen-e+always`／`yen-e+hover,名前` | `AlwaysWithOther`／`HoverWithOther` |
| `never+…`・`Yen-e+bind` | `UnknownWord`（今までどおり） |

`Interval` に種類は足さない。`Other("yen-e")` のまま運び、seriko の表が小文字の完全一致で見分ける。`always`・`never`・`sometimes` と同じ形で、`model.rs` の 3 つの見分けも、外形の数え方（`bind+talk,数値` と同じ）も変わらない。

**表**: `LoopTrigger::YenE` を足す。採録の記録は 3 語と同じ「引き金の語を採録」の `debug!`（`vocab = "yen-e"`・`value` は無し）で、アニメーション 1 本につき 1 件になる。大文字を含む綴りは今の `debug!` に残る。

バルーンの表のための分岐は作らない。バルーンの面の `surfaces.txt` は element の行だけを合成して読むので（`areka-emo-present/src/balloon.rs:581` の `synthetic_surfaces_txt`）、animation の行はバルーンの表に届かない。`\e` もシェルの面にしか回さない。

**判定**:

```rust
/// 引き金の判定に渡す、文字の窓のほかの材料。
#[derive(Clone, Copy, Default)]
pub(crate) struct StartBasis<'a> {
    pub(crate) binds_on: Option<&'a BindsOn>,
    pub(crate) hovered: Option<TimePoint>,
    /// この評価で当てる `\e` の時刻。刻みでは常に `None`。
    pub(crate) yen_e: Option<TimePoint>,
}
```

今の組 `(binds_on, hovered)` をこの型に替える。引数の数は増えない。`Armed::next_starts_into` の `YenE` の腕は、`yen_e` が在り、起点 `origin` がその時刻以前なら、その時刻を 1 つ返す。

- 起点は、面の見え始めと着せ替えが有効になった時刻の遅い方である。`\e` より後に見えた面・着た服では始まらない（要件 5.9・6.2）。同じ時刻なら始まる。
- 時刻はどこにも覚えない。過ぎた `\e` が後から効くことは無い。
- `runonce+yen-e` の最初の 1 回は、今の `once_first` が起点で鳴らす。同じ評価に `\e` が重なれば `dedup` で 1 つになる。
- 再生中かは `fire_top_triggers` が測る。同じ時刻に `\i` が始めたものは、鳴らした扱いで入れ替えない。
- 1 つの `\e` で排他と相手が同時に来たら、`start_top_at` が排他を先に決める。`refresh_for` は `now` に `\e` の時刻を渡すので、ちょうどの引き金の順がそのまま当たる。
- 始めた記録は `log_fired` に `YenE` の腕（`debug!`・「trigger yen-e を鳴らした」）を足す。

**刻みの費用**: 3 つの問いを分ける。

| 問い | 関数 | `yen-e`・`bind+yen-e` | `runonce+yen-e`・`bind+runonce+yen-e` |
|---|---|---|---|
| 判定を通るか | `has_word`（今の名前） | 真 | 真 |
| 毎刻み判定するか（一番上） | `judged_each_tick`（新設・`top_kinds` が使う） | 偽 | 真（先の 1 回を刻みで判定するため） |
| 見えている部品を毎刻み評価するか | `moves_each_tick`（新設・`moving_visible` が使う） | 偽 | 真 |

`moving_visible` は、入れ物の中に見えている部品の再生中の時計が 1 つでも在れば真を返すように直す（スコープと面の種類を引数に足す）。`yen-e` で始まった部品が途中で止まらないためである。`yen-e` が無い表では、答えは今と変わらない。`has_animated_parts`・`has_triggers`・`is_continuous` には `yen-e` を数える。面に入った時の作り直しと、部品の引き金の構えが要るためで、刻みごとの費用は増えない。

### `missing_animation`

#### 語彙

- `DetectionPoint::AnimationAbsent`（種類 `missing_animation`）を `ALL` の末尾に足す。先に `check-script-arg-checks` の 4 個が入っていれば、その後ろに足す。
- 文面は `MSG_MISSING_ANIMATION = "no such animation on the current surface; playback does not start it"`。`:` を含まない。
- `areka_mcp` の `Kind::MissingAnimation`（`"missing_animation"`）を足し、`check_script_judge.rs` の `kind_of` の一覧に加える。

#### `check_script`

```rust
pub trait SkinLookup {
    /// シェルの面 `surface_id` で `text` が指すアニメーション。事実を持たなければ `None`。
    fn pick_animation(&self, surface_id: u32, text: &str) -> Option<AnimationPick>;
}

impl SkinFacts {
    pub fn with_animations(self, picks: Arc<AnimationPicks>) -> Self;
}

/// 再生と同じ選び方で選べなければ `AnimationAbsent`。
pub fn animation_missing(facts: &dyn SkinLookup, surface_id: u32, text: &str) -> Option<DetectionPoint>;
```

`diagnose` は、スコープごとに「台本で決まった面」の表を持つ。

| 命令 | 表の動き |
|---|---|
| `\s[…]` を、再生と同じ解決器で解いて、そのスコープのシェルに在る番号になった | その番号に決まる。別名・面の名前・キャラクターごとの別名も同じ |
| `\s[-1]` | 決まっていない。面が無いときの `\i` は要件 3.2 で、`missing_animation` ではない |
| `\s` が解けない・シェルに無い番号 | 決まっていない。`missing_surface` が既に出るうえ、代わりの面を出す `seriko-missing-surface-default` の前後で答えが変わる |
| スコープの切り替え（`\0`・`\1`・`\p[n]`） | 見るスコープだけが替わり、表は残る。初めて名指しされたスコープの既定の面は、字面で決まらないとして扱う |
| `\![change,ghost…]`・`\![change,shell…]`・`\+`・`\_+` | 以後の `\i` は診ない（今の `shell_switched`） |
| `\![reload,shell]` | 以後の `\i` も診る。同じ名のシェルを読み直すだけなので、今の `\s` と同じ扱いにする |

`\i[ID]` は、面が決まっているときだけ `animation_missing` を引く。`\e` の後ろも、ほかの種類と同じく診る。名前の重なりは診断にしない。

選び方の表は、シェルの表と同じ `Arc` を使う。`RuntimeWiring` が写しを 1 つ持ち、起動では `lib.rs` が `loop_tables.shell` を動かす前に入れ、シェルの差し替えでは `SwapFinish::Shell` に載せて、表示の層が新しい面へ替わったのを見た同じ相で替える。表を作り直すと読み込みの記録が 2 度出るので、写しにする。`check_script::answer` が `skin_facts_copy::copy(…).with_animations(写し)` で事実に足す。`SerikoSink` へ入れる事実には要らない。

#### 厳しい検査

`\i` の腕が 3.1 で始められなかった時に、合図に付いた `CueProbe` で知らせる。位置と綴りは `CueProbe` が持っている。面が無いとき（3.2）と、排他に止められたとき（7.1）は知らせない。

### 名前の読み取りが無い場合

実装を始める時に `EmoWorld::keyframes()` が `main` に在れば、この節の作業は 0 で、`AnimationTable` への写しだけを行う。無ければ、`keyframe-definition` の設計（同 spec の `design.md` の「keyframe_lines」「applied」「fold」）が決めた置き場と名前で、名前の分だけを作る。

| ファイル | 作る型と関数 | 今は作らない物（`keyframe-definition` が足す） |
|---|---|---|
| `areka-parsers/src/shell/keyframe_lines.rs`（新） | `KeyframeText { surfaces, appends }`・`KeyframeBlock { animations }`・`AnimationKeyframeRow { animation, kind }`・`enum AnimationRowKind { Name(String) }` | `braces`・`balloon_rows`・`miscased_rows`・`elements`・`own`・`row`・`Keyframe` |
| `areka-parsers/src/shell/parse.rs`（88 行） | `ShellText::keyframes`。ブレスごとに `Shell.surfaces`・`Shell.appends` の位置を鍵にして写す | `lex_with_lines` |
| `areka-emo-compose/src/keyframe/mod.rs`・`applied.rs`（新） | `KeyframeReading::{new, fold, finish}`。空の名前と pattern の無い番号を落とし、最後の行を採る | 定義の表・参照・記録 |
| `areka-emo-compose/src/keyframe/fold.rs`（新） | `ShellKeyframes::{surface, surfaces}`・`SurfaceKeyframes { animations }`・`AnimationKeyframes { name }`・`BlockRef`・`KeyframeFold::{begin, apply, into_folded}`・`Folded` | `own`・`elements`・`target`・`named()` |
| `areka-emo-compose/src/fold.rs`（659 行） | `fold_shell_with_keyframes`。先勝ちの判定 `fresh` を同じ走査から渡す | — |
| `areka-emo-compose/src/world.rs`（581 行） | `build_with_keyframes`・`set_keyframes`・`keyframes` | 記録の列 |
| `areka-emo-present/src/shell_target_issue_log.rs`（新） | `shell_target.rs`（992 行）から `log_nest_issue`・`log_shape_issues`・`log_box_issue` を移す | `log_keyframe_issues` |
| `areka-emo-present/src/shell_target.rs` | `ShellTarget::keyframes`・`build_world` で載せる所 | — |
| テスト: `areka-parsers/src/shell/keyframe_lines_tests.rs`・`areka-emo-compose/src/keyframe/{applied_tests,fold_tests}.rs`（新） | 要件 4.1〜4.5 を 1 つずつ（名前が付く・最後の行・空の名前と pattern の無い番号・後の定義・記録 0 件で絵が同じ） | キーフレームの行のテスト |

- 型の名前・欄の名前・鍵の意味は、同 spec の設計と同じにする。足りない欄は同 spec が後から足す。seriko が読むのは `world.keyframes().surface(面).animations[番号].name` だけなので、その時に seriko は直さない。
- 先に実装を始めた方が作り、後の方は続きを足す。どちらが先でも読む所は 1 つになる。
- `keyframe-definition` は、この表の「今は作らない物」を足し、名前の規則とそのテストを引き取る。同じ行を読む所は 1 つのままになる（要件 4.6）。
- 同 spec の実装が先に始まっていたら、この節は行わず、着地を待って写しから始める。

## Data Models

新しく保存する物は無い。実行中に持つ値は次の 4 つである。

| 値 | 持ち主 | 作る時 | 消える時 |
|---|---|---|---|
| `CompiledTalk::script_end` | `TalkDriver` | 台本の開始 | 知らせた時・トークの終わり |
| `AnimationPicks` | `AnimationTable` と `RuntimeWiring`（同じ `Arc`） | シェルの表を作る時 | シェルの差し替え |
| `EndedExclusive` | `CellHistory` | 排他の再生が自然に終わった時 | 面を離れた時・表の差し替え |
| `seen_through` | `LoopRuntime` | 刻みと作り直し | 進むだけ |

## Error Handling

台本の誤りで再生を止めない。どの失敗も記録を残す。

| 場面 | 水準 | 記録 | 検査 |
|---|---|---|---|
| 再生できる相手が無い・数字が大きすぎる | `warn!` | `animation_missing`（スコープ・面・ID） | `missing_animation` |
| 面を表示していない | `warn!` | `animation_no_surface`（スコープ・ID） | なし |
| 名前が重なっている | `warn!` | `animation_name_shared`（番号の全部・選んだ番号） | なし |
| `\i`・`\i[]`・`\i[""]`・欄が 2 つ以上 | `warn!` | 今の `raw_ignored` | 今の `unknown_tag` |
| 排他に止められた | `debug!` | 今の文面のきっかけ違い | なし |
| 時刻も面も無い `\e` | `debug!` | 「刻みの前に台本が終わった」 | なし |
| 受信箱が消えた | `error!` | `origin_set` と同じ形 | なし |

## Testing Strategy

時刻はすべて渡す値で書く（要件 9.1）。足場は `drive_test_support.rs`・`actor_test_support.rs`・`looper_test_support.rs`・`dola::time::testing` を使う。

### 単体

- `decode_animation_tests.rs`: 使える形と使えない形の表の全行。使えない形の印が今と同じこと。
- `compile_script_end_tests.rs`: `あ\w9\e` の隔たり、`\e` が 2 つ、`\-`、末尾、`\e` だけ、`\0\e`。`\e` の有る無しで合図の列が変わらないこと。
- `drive_script_end_tests.rs`: 1 回だけ・最後の合図の後・`TalkDone` と `ChoiceWaiting` の前・選択が済んでも重ねない・`Close` で出ない・空の台本で刻みを待たずに `None` が来る・起点を置き直した後の時刻。`StrictTap` を通しても同じ順で着くこと。
- `scope_cue_tests.rs`: `ScopeGate` が渡すこと。
- `animation_pick_tests.rs`: 数字だけの名前・`007`・`+5`・桁あふれ・大小の違い・重なり（一方が採られない場合を含む）・element と同じ名前。
- `trigger_tests.rs`: `yen_e` と起点の前後（前・同じ・後）、`runonce+yen-e` の重なり。
- `interval_combination_tests.rs`: 組み合わせの表の全行。
- `compile_script_end_tests.rs` に、`あ\i[5]い` と `あい` で後ろの文字の時刻が同じこと（要件 1.9）と、`\i[5]\e` に `ClearAll` が付くこと（要件 1.10）。
- `table_trigger_tests.rs`: `Yen-e` が今の `debug!` に残って採られないこと（要件 5.11）と、`yen-e` の採録の記録がアニメーション 1 本につき 1 件であること（要件 8.4）。

### 部品をまたぐもの

- `looper_script_tests.rs`: `never` だけのシェルで `\i` の絵がその指令に載る・`shared-index` の再生が `\s` の後も続く（`never` だけ・抽選だけ・無関係な面に `runonce` を足した 3 つのシェルで同じ結果）・刻みより前の時刻の `\i`・再生中のやり直し・`always` と着せ替えの無効なもの。
- `looper_script_exclusive_tests.rs`: 上の照らしの表の 5 行を、「刻みが先に進んだ／間に割り込んだ／どちらでもない」の 3 通りで。`\i[60]\e` で 60 の相手の `yen-e` が始まらない。止めた `always` が、排他の終わりの時刻から始め直す。長さ 0 の排他が `\i`・抽選・`talk` で始まったとき、`always` の欄がどの指令でも消えない（直前の刻みより前と後の時刻の両方で）。
- `looper_yen_e_tests.rs`・`parts_yen_e_tests.rs`: 1 フレームの途中の `\e`・再生中は続ける・後で出した面で始まらない・`bind+yen-e` の有効と無効・1 つの `\e` で排他が先・`yen-e` だけの面で刻みが面の作業を作らない・部品の再生が最後まで進む。
- `actor_script_tests.rs`: `\s[20]\i[61]`・`\i[61]\s[5]`・2 つのスコープの `\e`・隠したスコープ・面の無い `\i`・空の台本の時刻・`yen-e` の無い表で記録も指令も 0・始めた記録の欄（スコープ・番号・時刻・きっかけ）が `\i` と `\e` で正しいこと（要件 8.3）。`CueProbe` に届く知らせの中身。
- `check_script_judge_tests.rs`: 18 行目の「出る」「出ない」。面が決まらない 4 つの場合とスコープの往復。
- `strict_judges_tests.rs`: 18 行目と `AnimationAbsent` の行も再生で確かめる。`\s[0]\i[99999]\x` の記録が、順を問わずに `check_script` の診断と同じ集まりになることも確かめる。知らせは seriko のスレッドから来て、記録の捕まえ方（スレッドごと）に入らない。テストの側で、受け取った `CueProbe` を「知らせを線へ送る口」に替えて渡す受け口を `SerikoSink` に被せ、seriko の終わりを待ってから、元の口へテストのスレッドで知らせ直す。シェルの表は、面 0 に `never` の `animation1` を持つ本物を渡す。

### 変えないことの確かめ（要件 8.5）

- `\e` を持つ台本を、`yen-e` の無いシェルと全部の受け口で流し、変更の前と同じ合図・指令・記録になること。`drive_lifecycle_tests.rs`・`compile_sheet_tests.rs` の今の期待は直さない。
- 刻みの確保 0 は今の `looper_alloc_tests.rs` が見る。

### 実機の確かめ（要件 9.3・Windows だけ）

1. `emily4` で `\s[20]\i[61]` を流し、看板が出ること。`\i[64]` の後の `\i[63]` で 63 だけになること。
2. emo2 の写しに `script-triggers/surfaces.txt` を書き足し、`never`・名前・`yen-e`・`bind+yen-e`・部品の面で要件 1・2・5 を確かめる。手順は README に書く。
3. `\s[20]\i[61]` の 2 件の指令の間に、看板の無い絵が見えるかを見る。`\s` の後の着せ替えと同じ形で、合図の順の作りから来る。見えたら記録に残し、開発者に示す。2 件を 1 件にまとめる直しは、`\s` と着せ替えを含む表示の道全体に関わるので、見えたときに開発者が決める。

## 測る事

どれも Windows の SSP でしか測れない。タスクの先頭で測る。A2 と看板の逆の順は、SSP に同梱の `emily4` のままで測れる。A7・A9・A10 は、`yen-e` を持つ面を書き足したシェルを SSP のゴーストの写しに置く必要がある。

| 測る事 | 仮の答え | 測り方 | 外れたら直す所 |
|---|---|---|---|
| A2: 再生中の相手を `\i` でもう一度指す | 頭からやり直す | `emily4` の `\i[66]` を、600 ミリ秒おいて 2 回送り、点滅の回数と終わりの時刻を `dump_surface` の列で見る | `start_from_script` に「再生中なら始めない」の 1 条件 |
| `\i[64]` の後の `\i[63]` | 63 だけ | 別々の台本で送り、`dump_surface` で撮る | `settle` の相手の選び |
| 呼び出しの `start` で同じ時刻に始まる排他の相手 | `\i` の M2 と同じく始まらない | 長さ 0 の排他と相手を `start` で続けて呼ぶ面を足して撮る | `playing_at` の条件を `\i` と `\e` だけに絞る（要件 7.6 の話し合いからやり直す） |
| A7: どのスコープの `yen-e` が動くか | 表示中の全部 | 2 つのスコープに `yen-e` の面を出し、`\0…\e`・`\1…\e`・両方で話す台本を送る | `on_script_end` のスコープの選び。`\e` のときのスコープが要るなら、`script_end` と `script_end_reached` に `ActorKey` を足す |
| A9: `\e` だけの台本 | 動く。バルーンは消えない | 台詞を出したまま `\e` を送る | `on_start` の空の枝の知らせを外す |
| A10: `\e` の無い台本・`\-` | 動かない | 同じ面で `あ` と `あ\e` を比べる | `scan` が末尾でも `script_end` を控える |

どれが外れても、知らせの口・引き金の語・選び方の表という骨組みは変わらない。元のゴーストとシェルには触らず、写しで測る。測れなければ仮の答えのまま実装し、測れなかった項目を `doc/compat-architecture.md` §8 に「測っていない」と書き、実装の最後の報告でも 1 つずつ挙げる。

## 文書

- `doc/compat-architecture.md` §8: 「台本から始めるアニメーション」の節を足し、A1〜A14・SSP の測りの結果・定義の場所を書く。「interval の組み合わせ」の組める範囲に `yen-e` を足す。「animation の option」の `exclusive` に、長さ 0 の数え方と終わった区間の控えを書く。
- `doc/ssp-mcp/areka-tools.md`: ⑶ の種類を 8 つにして `missing_animation` の行を足す。表の 2 行目の例から `\i[5]` を外し、`\m[umsg,0,0]` に替える。18 行目（出る台本 `\s[0]\i[99999]`・出ない台本 `\s[0]\i[1]`）を足す。表の下の `row01`〜`row17`・17 行と書いた所も直す。`check_script` のツールの説明（`crates/areka-mcp/src/tools/check_script.rs`）の無い ID を挙げる所に `\i` を足す。「名前だけ予約した種類」から `missing_animation` を外す。⑷ に、面が字面で決まらない `\i` と切り替えの後の `\i` を足す。⑸ の「診断の基準」の例からも `\i[…]` を外す。⑺ は次を直す。検出点の表に `AnimationAbsent` を足し、種類の数と予約の数を直す。「`check_script` と同じ集まりになる」の条件に「面が台本の字面で決まらない `\i` に、始められない物を持たない」を足す。「記録の順」の例外に、seriko が当てる時に決める `AnimationAbsent` を足す。
- 網羅台帳: `yen-e`・`animation*.name`・`\i[ID番号]` を `implemented`・担当 `seriko-script-triggers` にし、備考を書き直す。`never` は、台本から呼ぶ口が無いと書いた 1 文だけを直す。担当の数を `roadmap-draft.md` に写す。
- 申し送り: 次の文を 2 本の `brief.md` の末尾へ書く。文書だけのウェーブは自分の spec の中しか変えられないので、文面だけをここに置く。`parallel-visual-script` は開発が進んでいるので、実装を待たずに、棚卸かその spec のセッションが写す。
  - `parallel-visual-script`: 「`seriko-script-triggers` が、書かれた `\e` に着いた知らせ（`CueSink::script_end_reached`）を足す。`compile` の `scan` が控える `CompiledTalk::script_end` は、並べて流れる区間にも付く。知らせてよいのは主の流れの `TalkDriver` だけで、区間の側は `script_end` を読まない。読むと、区間が終わるたびに `yen-e` が動く。」
  - `anim-script-control`: 「番号と名前から相手を選ぶときは `AnimationPicks::pick` を使う。`\i[ID,wait]` は、読み手の `\i` の腕の条件を 2 つの欄まで広げて受ける。始めるときは `LoopRuntime::refresh_for` に `ScriptStart` で渡す。」

## Performance & Scalability

- `\e` の知らせは、トークにつき受け口の数だけの空の呼び出しと、受信箱への 1 通である。`yen-e` の無いシェルでは真偽 1 つで戻る。
- `yen-e` だけの面は、刻みの早い抜けに当たる（試作で、面の作業が作られないことを確かめた）。
- 終わった区間の控えは、排他のアニメーション 1 本につき 1 件までで、面を離れると消える。

## Supporting References

- 調べた事・試作の結果・比べた案: `research.md`（2・3・11 章）。
- SSP の測り M1〜M3: `.kiro/specs/completed/seriko-animation-options/research.md` の 8.5 節。
- 名前の置き場: `.kiro/specs/completed/keyframe-definition/design.md`。

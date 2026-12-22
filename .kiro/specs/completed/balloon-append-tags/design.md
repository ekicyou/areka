# Design Document: balloon-append-tags

## Overview

**Purpose**: 台本の先頭に `\C` を書くと前の台詞の続きに字が出るようにし、`\*` を書いた台本の選択肢を時間切れにしない。ぱすたの台詞が話し終えた直後に消える不具合が直る。あわせて、ぱすたで出る要らない警告を 3 種なくす。

**Users**: ぱすたの利用者、`\C`・`\*` を書くゴーストの作者、記録を読む開発者。

**Impact**: 台本の組み立てが頭に必ず置いていた全消し `ClearAll` を、追記の台本では「追記の始まり」の合図 1 つに替える。文字の層、口パク、バルーンの時間切れの判断は、この合図を受けたときに 1 回だけ、決まった処理をする。前の台本の選択肢の待ちは、kanade が新しいトークへ引き継ぐ。

この文書の「追記の台本」「前の台詞」「字の無い台本」「表示の終わったバルーン」は、`requirements.md` の語のとおり。

### Goals

- 要件 1〜11 の 65 項目を満たす。
- 追記の合図を見て動く場所を、層ごとに 1 か所にする。毎フレーム比べて気付く仕組みは作らない。
- 選択肢の待ちが終わる道をすべて挙げ、どの道でも「見えているのに選べない選択肢」と「終わらない待ち」を残さない。

### Non-Goals

- バルーンの部分消去（`\c[char,…]`・`\c[line,…]`）、手動の送り、時刻の指令、既定の待ち時間の値。
- `parallel-visual-script` の印のタグと、並べて再生する仕組み。
- ぱすたの辞書とシェルの変更。

## Boundary Commitments

### This Spec Owns

- 命令 `Instruction::Append`（`\C`）と `Instruction::NoChoiceTimeout`（`\*`）、追記の始まりの合図 `APPEND_TAG_CARRIER`。
- 追記の始まりで各層がすること（下の「追記の始まりで起きること」の表）。
- 選択肢の待ちを次のトークへ引き継ぐ契約（`ChoiceCarry`・`AppendHead`・受け口への 2 つの知らせ）と、`\c` で消えた選択肢を待ちから外す決まり。
- 選択肢の待ちの間に届いた終了とゴーストの切り替えで、待ちを解く決まり。
- 着ていない mustselect のパーツの `0` の扱い、全透明の絵と SHIORI の口の試し読みの記録の水準。
- 網羅台帳の `\C`・`\*` の 2 行と、`doc/COMPAT_ARCHITECTURE.md` §8 の該当する行。

### Out of Boundary

- `\![set,choicetimeout,時間]` と `\![set,balloontimeout,時間]` の読み方、時間切れの数え方、バルーンが現れる契機。どれも今のまま使う。
- SHIORI の口を探す順と、口ごとの読める・読めないの判定。
- 再生の途中の置き換えの規則（どのイベントの返事が今のトークを置き換えるか）。
- `crates/areka-parsers/src/shell/{decode,model,mod}.rs`（`window-snap-other-windows` が触る）。

### Allowed Dependencies

- クレートの依存は 1 つも足さない。向きは今のまま `areka-parsers`・`dola` → `areka-talk` → `areka-sakura`・`areka-kanade` → `areka-ghost` → `areka-runtime`。`areka-emo-text`・`areka-seriko` は `areka-sakura` を見る。
- `areka-kanade` は `areka-sakura`・`areka-parsers` を見ない。台本の頭を読む関数は `KanadeConfig` へ関数の値で渡す（`choice_wake`・`boot_record` と同じ渡し方）。
- `dola` は areka のタグの名前を知らない。足すのは、選択肢の待ちに関わる汎用の口だけにする。

### Revalidation Triggers

- `compile.rs` の「頭で空にするか」の条件を変えるとき（`parallel-visual-script`）。
- `CueSink` に選択肢の待ちの知らせを足す・外すとき、受け口を包む型（今は `ScopeGate` と `StrictTap`）を足すとき。
- `TextItem` の種類を足すとき（区切りと配置の両方が読む）。
- 全透明の絵の記録の形を変えるとき（`element-keyframe-image`）。
- 補助プロセスの標準エラーの行の形を変えるとき。

## Architecture

### Existing Architecture Analysis

- 頭の `ClearAll` を置くのは `crates/areka-sakura/src/compile.rs:472-484` の 1 か所。受けて何かをするのは、文字の層（`state.rs:540`・`actor.rs:459`）、先読み（`lookahead.rs:73,256`）、口パク（`looper_trigger.rs:302`）の 3 つだけである。
- kanade では、置き換えの台本はどの道でも `start_talk`（`schedule/mod.rs:155`）で枠を替え、翻訳を済ませた最終の台本は `step_with` の出口（同 197-230）を通る。翻訳は殻が同じ一括の中で往復させるので（`actor.rs:357-393`）、預けている間にほかの入力は割り込まない。
- 選択肢の待ちは、再生機の区切り、kanade の帳簿 `ChoiceState`、文字の層の「済み」の境目の 3 か所に分かれている。配送係は新しい開始を受けると、古いトークを閉じて終わりを待ってから次を起こす（`dispatcher.rs:327-333,449-465`）。文字の層は、古いトークの受け口が落ちたときの `TalkEnded` で全部の選択肢を済みにする（`actor_held.rs:67-71`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Parser[areka parsers decode] --> Compile[areka sakura compile]
    Parser --> Reader[areka sakura append reader]
    Reader --> Kanade[areka kanade choice carry]
    Kanade --> Dispatcher[areka ghost dispatcher]
    Dispatcher --> Drive[areka sakura drive]
    Compile --> Drive
    Drive --> Player[dola CuePlayer]
    Player --> Text[areka emo text]
    Player --> Seriko[areka seriko]
    Player --> Lifecycle[areka runtime lifecycle]
    Dispatcher --> Text
```

**採った形**: 追記の始まりを運搬名つきの汎用の合図 1 つで知らせる（`research.md` の形 B）。先例は `\f`・`\p`（`contract.rs:80-87`）。

- dola の `CueCommand` に種類を足さない。合図の意味は areka だけのもので、名前で見分ける仕組みがすでにあるため。
- 各層は合図を受けたときだけ動く。前のフレームと比べて追記に気付く処理は作らない。
- 選択肢の待ちの持ち主は kanade である。追記かどうかは kanade が開始の出口で 1 回だけ決め、ほかの層はその結果（`ChoiceCarry` の有無）に従う。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 再生 | `dola`・`areka-sakura`（今のまま） | 合図の組み立てと選択肢の区切り | `dola` の公開の口を 4 つ足す |
| 運行 | `areka-kanade`・`areka-talk`（今のまま） | 選択肢の待ちの引き継ぎ | 依存は変えない |
| 表示 | `areka-emo-text`・`areka-seriko`・`areka-runtime`（今のまま） | 書き足し、口パク、時間切れ | 依存は変えない |

## File Structure Plan

### 新しいファイル

```
crates/areka-sakura/src/append.rs                  # 台本の頭を読む関数（kanade へ渡す）
crates/areka-sakura/src/append_tests.rs
crates/areka-sakura/src/compile_append_tests.rs    # \C・\* の組み立て
crates/areka-sakura/src/drive_carry_tests.rs       # 引き継いだ待ちと早い選択
crates/areka-kanade/src/schedule/choice_carry.rs   # 帳簿を次のトークへ移すか、控えのために解くかの判断
crates/areka-kanade/src/schedule/choice_carry_tests.rs
crates/areka-ghost/src/dispatcher_choice_carry_tests.rs
crates/areka-emo-text/src/state_append.rs          # 追記の始まりの純粋な適用（字を切る・アンカーを閉じる・境目を置く）
crates/areka-emo-text/src/state_append_tests.rs
crates/areka-emo-text/src/actor_append.rs          # 隠れたスコープ、見せた字、選択肢の待ちの状態
crates/areka-emo-text/src/actor_append_tests.rs
crates/areka-emo-text/src/segment_seam_tests.rs    # 書き足しの境目と折り返し
crates/areka-runtime/src/balloon_visibility_append_tests.rs
crates/areka/src/runtime_tests/append_script_tests.rs  # 層をまたぐ流れ
```

### 変えるファイル

| ファイル（今の行数） | 変えること |
|---|---|
| `crates/areka-parsers/src/sakura/model.rs`（185） | 命令 `Append`・`NoChoiceTimeout` を足す |
| `crates/areka-parsers/src/sakura/decode.rs`（490） | `decode_bare` に `"C"`・`"*"` の腕を足す |
| `crates/areka-sakura/src/{contract.rs(91), strict_tap.rs}` | `APPEND_TAG_CARRIER` と `SakuraMsg::KeepChoiceWait` を足し、`StrictTap` が 2 つの知らせを内側へ渡す。`ChoiceCarry`・`AppendHead` を再公開する |
| `crates/areka-sakura/src/compile.rs`（606） | 2 つの腕、頭の全消しの条件、選択待ちの区切りの条件と値 |
| `crates/areka-sakura/src/drive.rs`（696） | 引き継いだ候補を再生機へ渡す、早く届いた選択を覚える |
| `crates/areka-sakura/src/lib.rs`（53） | `append` を宣言する |
| `crates/areka-talk/src/{lib.rs(201), meta.rs(62)}` | `ChoiceCarry`・`AppendHead` の型、`TalkMeta::choice_carry` |
| `crates/dola/src/cue/{runtime.rs(405), sink.rs(159)}` | `seed_choices`、消えた選択肢を列から外す、空の列では止まらない、待ちを残す知らせを配る口、`CueSink` の既定の口 2 つ |
| `crates/areka-kanade/src/msg.rs`（737） | `KanadeConfig::read_append` |
| `crates/areka-kanade/src/schedule/types.rs`（470） | `ChoiceState::{timeout_directive, reached}`、`State::choice_left` |
| `crates/areka-kanade/src/schedule/mod.rs`（807） | `start_talk` が帳簿を控えへ移す、出口で `choice_carry::settle` を呼ぶ |
| `crates/areka-kanade/src/schedule/{steady.rs(932), sstp.rs(335)}` | 開始の前後で帳簿を消していた 3 行を外す、帳簿に指令の値を入れる、終了を控えた直後と区切りに着いた時に待ちを解く |
| `crates/areka-kanade/src/schedule/{change.rs(449), close.rs(577)}` | 切り替えを控えた直後に待ちを解く、帳簿の掃除のコメントを直す |
| `crates/areka-ghost/src/dispatcher.rs`（574） | 古いトークへ待ちを残すよう頼む、始まらなかったときに終わりを受け口へ送る |
| `crates/areka-ghost/src/config.rs`（399） | `read_append` へ `areka_sakura::append::read_append` を入れる |
| `crates/areka-runtime/src/scope_cue.rs` | `ScopeGate` が 2 つの知らせを内側へ渡す |
| `crates/areka-runtime/src/talk_lifecycle.rs`（355） | 追記のトークの始まりを `TalkAppended` で知らせる、待ちの始まりで `ChoiceShown` を送る |
| `crates/areka-runtime/src/{balloon_visibility.rs(551), balloon_visibility_decision.rs(295)}` | `TalkAppended` では、前のトークの待ち時間を既定へ戻さない |
| `crates/areka-runtime/src/{consumer_ledger.rs(461), consumer_ledger_test_support.rs}` | 運搬名 `\C` の行（担当は文字の層）と見本 |
| `crates/areka-emo-text/src/state.rs`（755） | `TextItem::Seam`、合図の腕、切った回数、子の宣言 |
| `crates/areka-emo-text/src/state_reveal_fade.rs`（192） | 現れ方の列を切る |
| `crates/areka-emo-text/src/actor.rs`（893） | 合図の腕から子を呼ぶ、欄の型を替える、押下の口 |
| `crates/areka-emo-text/src/actor_box.rs`（566） | 隠れたスコープの判定と、見えている字の数の上限 |
| `crates/areka-emo-text/src/actor_held.rs`（150） | 2 つの知らせの列への足し方と当て方、進めた時刻を控える |
| `crates/areka-emo-text/src/actor_present.rs`（962） | 区切りの覚えの鍵に切った回数を足す（1 行。行数は増やさない） |
| `crates/areka-emo-text/src/sink.rs`（545） | `TextMsg` に 2 つ足し、`CueSink` の 2 つの口を実装する |
| `crates/areka-emo-text/src/lookahead.rs`（355） | 追記の台本の先渡しを、合図が来るまで控えるだけにする口 |
| `crates/areka-emo-text/src/segment.rs`（698） | 境目で区切る（`segment_plan` と `BreakMemo` の両方） |
| `crates/areka-emo-text/src/{layout_scan.rs(530), layout_line_ops.rs(107)}` | 境目の腕と、塊の幅に切った字の幅を足す処理 |
| `crates/areka-emo-text/src/lib.rs`（683） | 新しいファイルを走査の一覧へ載せる |
| `crates/areka-seriko/src/{talk.rs(207), looper_trigger.rs(376)}` | 現れていない字を、行き先を戻さずに捨てる |
| `crates/areka-seriko/src/bind.rs`（594） | 着ているパーツだけを `MustSelectKept` にする |
| `crates/areka-emo-atlas/src/{lib.rs(398), manifest.rs(514)}` | 全透明の記録を DEBUG 1 つにし、`bind_only_paths` を消す |
| `crates/areka-shiori-host-ipc/src/lib.rs`（651） | 行の水準の印 `HELPER_DEBUG_PREFIX` |
| `crates/areka-shiori-host/src/engine.rs`（183） | 試し読みの失敗を印つきで書き、全部だめなら印なしで書き直す |
| `crates/areka-shiori-client/src/process_host.rs`（505） | 印つきの行を DEBUG で記録する |
| `crates/areka/src/mcp/check_script_judge.rs`（153） | 2 つの命令を「診るものの無い命令」の腕へ足す |
| `doc/ukadoc-coverage/ledger/sakura-script.toml`・`briefing-sakura-script.md` | 2 行の状態と、作り直した報告 |
| `doc/COMPAT_ARCHITECTURE.md` §8 | 要件 9.4 の点と、箱に分かれた選択肢の一部を `\c` で消したとき、台本に書いたゴーストの切り替えと選択肢の行を足す。262 行目（部分消去）の「`\C` は素通し」と、131 行目（`choicetimeout` の重なり）に `\*` を足す直し。262 行目には、追記が末尾のまだ現れていない字だけを切ることも書く。276 行目（戻す操作の時期）と 390 行目（行き先を台詞の頭で既定へ戻す）に、追記の台本では戻さないことを書き足す |

変わる今の試験: `bind_forms_tests.rs`・`bind_spec_tests.rs`（件 3）、`bake_entry_tests.rs`・`animated_tests.rs`・`bake_quiet_tests.rs`・`clip_tests.rs`・`measure_bake_log_tests.rs`・`manifest.rs` の中の `bind_only_paths` の試験（件 4）、`process_host_stderr_tests.rs`・`engine_tests.rs`（件 4）、`ChoiceState` を直に組む kanade の試験 11 ファイル（欄の追加）、終了の要求で帳簿が残ることを見る `steady_choice_timeout_tests.rs` の `close_handshake_transition_clears_choice_ledger`（要件 11 で動きが変わる）。

### 同じウェーブのほかの spec との重なり

ソースのファイルの重なりは 0。一覧（`*-files.md`）に無かったファイルは、`areka-runtime/src/{scope_cue,consumer_ledger}.rs`・`areka-kanade/src/msg.rs`・`areka-ghost/src/config.rs`・`areka-talk`・`areka-shiori-host-ipc` で、どれもほかの 5 本の一覧に無い。文書は `doc/COMPAT_ARCHITECTURE.md` を `freeshell-install` と分け合うが、足す行が離れている。emo-text に新しいソースを足す席は、C45 ではこの spec だけが使う。

## System Flows

### 追記の始まりで起きること

`\C` で始まる台本の合図の列は「追記の合図（時刻 0・長さ 0・スコープ 0）→ 台本の中身 →（要るときだけ）選択待ちの区切り」になる。`ClearAll` は置かない。追記の合図を受けた層がすることは次の表で全部である。

| 層 | すること | しないこと | 要件 |
|---|---|---|---|
| 文字の層 | まだ現れていない字を切る。開いたアンカーを閉じる。前の字との間隔の続きを切る。書き足しの境目を置く | 字・装飾・行き先・現れ方・送りの位置・選択肢を消さない | 1.1、3.1〜3.4、3.8、4.3 |
| 口パク | まだ現れていない字を捨て、次の字を塊の頭から始める | 行き先を戻さない | 3.5、4.3 |
| 時間切れ | 前のトークの待ち時間の値を戻す | 計り直しの起点は変えない（今の決まりのまま） | 2.3 |

切る時刻はどの層も「合図の発火時刻 `fire_time` より後に現れる字」で、ちょうどの時刻の字は残す（口パクの `drop_after`〔`talk.rs:171-190`〕と同じ向き）。

### 選択肢の待ちの引き継ぎ

```mermaid
sequenceDiagram
    participant UI as emo text
    participant D as dispatcher
    participant T1 as old talk
    participant T2 as append talk
    participant K as kanade
    Note over K: ledger is Waiting for old talk
    K->>K: start_talk moves ledger to choice_left
    K->>K: exit reads head of final script and moves ledger to new talk
    K->>D: Start with choice_carry
    D->>T1: KeepChoiceWait with reply then Close
    T1-->>D: choices still waiting in the player
    T1-->>UI: ChoiceWaitKept after its own remaining notices
    T1-->>UI: TalkEnded and choices stay live
    D->>T2: spawn
    T2-->>UI: Upcoming then append cue then text
    alt user picks while the append text is playing
        UI->>D: Choice
        D->>K: Choice accepted by ledger
        K->>D: ResolveChoice
        D->>T2: ResolveChoice kept until the barrier
        T2-->>K: TalkDone at the end of the text
    else text ends first
        T2->>K: ChoiceWaiting with all ids and directive
        K->>K: deadline counted from display_end
        T2-->>UI: ChoiceWaitBegan
    end
```

順の約束:

1. `ChoiceWaitKept` は、**古いトークのスレッドが自分の受け口から**送る。配送係は古いトークの受信箱へ `KeepChoiceWait` と `Close` を続けて入れる（刻みも配送係が送るので、間に挟まらない）。文字の層に着く順は「古いトークの残りの知らせ（`Upcoming`・合図・`ChoiceWaitBegan`）→ `ChoiceWaitKept` → `TalkEnded`」に決まり、次のトークは合流の後に起こすので、その `Upcoming` は必ず後になる。`KeepChoiceWait` は、古いトークの再生機に残っている選択肢の列も配送係へ返す。配送係が受け口の原本から送る形は採らない。別のスレッドで動く古いトークの `Upcoming` や `ChoiceWaitBegan` を追い越し、見えているのに選べない選択肢が残る。
2. kanade は帳簿を開始と同じ一括の中で移す。古い台本の選択肢の押下が、置き換えと行き違って後から着いても、帳簿は新しいトークを指しているので受理される。
3. `ResolveChoice` と次の `Start` の順は、今の契約（`areka-talk/src/lib.rs` の `TalkCommand`）のまま保たれる。

### 選択肢の待ちの状態（文字の層）

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Open: ChoiceWaitBegan
    Open --> Kept: ChoiceWaitKept
    Kept --> Appending: Upcoming of append talk
    Appending --> Open: ChoiceWaitBegan
    Appending --> Kept: ChoiceWaitKept for next append
    Open --> Spent: press
    Appending --> Spent: press
    Kept --> Spent: press
    Open --> Closed: TalkEnded
    Appending --> Closed: TalkEnded
    Spent --> Closed: TalkEnded
    Kept --> Closed: ChoiceWaitDropped
```

- `Closed` へ移るときは必ず全部の場所の選択肢を済みにする。済んだ選択肢は字として残り、強調も押下もされない（今の動き）。
- `Kept` のあいだの `TalkEnded` では済みにしない。`Upcoming` でも閉じない。
- `Appending` と `Kept` の押下では、押した場所だけでなく全部の場所の選択肢を済みにする。追記の字がまだ続いていて、次の `TalkEnded` まで間があるため。`Open` の押下は今のまま、押した場所だけを済みにする。
- `Spent` の後に届いた選択肢の合図は、着いたときに済みにする。`Spent` の後に `ChoiceWaitKept` が届いたとき（押下と置き換えの行き違い）は、その場で全部を済みにし、`Spent` のまま次のトークへ移る（この間の `TalkEnded` では `Closed` へ移らない）。

### 待ちが終わる道の一覧

| 終わる道 | kanade | 再生 | 文字の層 |
|---|---|---|---|
| 追記の字が終わった後に選ぶ | 今のまま（受理 → イベント → `ResolveChoice`） | 区切りが解けて `TalkDone` | 押下と `TalkEnded` で済み |
| 追記の字の途中で選び、SHIORI が台本を返さない | 帳簿を消して `ResolveChoice` だけ送る | 選択を覚え、字を最後まで流し、区切りで止まらずに終わる | 押下で全部済み |
| 追記の字の途中で選び、SHIORI が台本を返す | `ResolveChoice` → `Start`。帳簿は無いので引き継がない | 古い追記のトークは閉じる | 押下で全部済み |
| 追記の `\c` で全部の選択肢が消えた | `TalkDone` で帳簿を消す | 列が空なので区切りで止まらずに終わる | 消えている |
| `\-` で終わる追記の台本が始まる | `read_append` が `None` を返すので引き継がない | `Close`、新しい台本はふつうに終了 | `TalkEnded` で済み（字として残る） |
| 待ちの間に終了かゴーストの切り替えが指示された | 帳簿を消して `CancelChoice`。`TalkDone` で手順を始める | `Close` | `TalkEnded` で済み |
| 終了か切り替えの控えがある台本が区切りに着いた | 帳簿を作らず `CancelChoice` | `Close` | `TalkEnded` で済み |
| 時間切れ | 今のまま（`OnChoiceTimeout` の Reference0 は追記の台本） | 204 なら `CancelChoice` → `Close` | `TalkEnded` で済み |
| 利用者の中断 | 受理した時に帳簿を消す（今のまま） | `Close` | `TalkEnded` で済み、または `ChoiceWaitDropped` |
| 追記でない台本が始まる | 出口で控えを捨てる | `Close` | `TalkEnded` で済み。続く `ClearAll` で消える |
| さらに追記の台本が始まる（`\C` の後の `\C`） | 帳簿をもう一度移す | `Close` | `Kept` のまま続く |
| 終了、ゴーストの切り替え、故障 | 今の掃除の点（`close_handshake_begin`・`change_accepted`・`force_quit`・`unloading_fault`）に加え、控えも捨てる | `Close` | `TalkEnded` か `ChoiceWaitDropped` |
| 引き継ぐ相手が始まらなかった（最初の刻みの前に閉じた、再生機を作れなかった、門が持った開始を捨てた） | `TalkDone` で帳簿を消す | `TalkDone{Interrupted}` | 配送係が `ChoiceWaitDropped` を送って済み |
| 引き継いだ台本の後に `\e` だけの台本が来る | 出口で控えを捨てる | 即座に終わる | 配送係が `ChoiceWaitDropped` を送って済み |
| 引き継ぐ相手が席の門で番を待つ間に選ぶ | 今のまま（受理 → イベント → `ResolveChoice`） | 配送係が ID を開始と一緒に覚え、始まった直後に送る。以後は「追記の字の途中で選び…」と同じ | 押下で全部済み |
| 引き継ぐ相手が席の門で番を待つ間に利用者が中断する | 古いトークの番号の押下も受理し、帳簿を消して `CancelChoice` | 配送係が覚え、始まった直後に `Close`。字は出ない | 配送係がすぐに `ChoiceWaitDropped` を送って済み |

期限なし（`\*` か `\![set,choicetimeout,0]`）の待ちは、選ぶか、中断するか、次の台本か、終了か、ゴーストの切り替えで終わる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 前の台詞を消さず隠さない | ScriptCompile, TextAppend | `APPEND_TAG_CARRIER` | 追記の始まり |
| 1.2 | 最後の字の直後から足す | TextAppend | `apply_append` | 追記の始まり |
| 1.3 | スコープは 0 | ScriptCompile | 走査の始めのスコープ（`compile.rs:134`） | — |
| 1.4 | 前の台詞が無ければふつうの位置 | TextAppend | 空の場所には境目を置かない | — |
| 1.5 | 追記の中の `\c` はふつうに消す | TextAppend | 今の `Clear` の腕 | — |
| 1.6 | どの道でも同じ | ScriptCompile, ChoiceCarry | 道は `StartTalk` で 1 本になる | — |
| 1.7 | 途中の `\C` は効かず字にもならない | SakuraDecode, ScriptCompile | `Instruction::Append` | — |
| 2.1 | 字の無い追記で何も変わらない | TextAppend, SegmentSeam | 境目は配置を変えない | 追記の始まり |
| 2.2 | 重ね直しの台本の指令を全部実行する | ScriptCompile | 頭のほかの合図は今のまま | — |
| 2.3 | 待ち時間の引き継ぎと計り直し | BalloonTimeoutCarry | `TalkAppended` | 追記の始まり |
| 3.1 | 表示済みの字の見た目と位置 | TextAppend, SegmentSeam | `TextItem::Seam` | — |
| 3.2 | 装飾の引き継ぎ | TextAppend | 装飾の状態を戻さない | — |
| 3.3 | 行き先と現れ方の引き継ぎ | TextAppend, LipSyncCut | `reset_routes`・`reset_reveal` を呼ばない | — |
| 3.4 | 足した字だけが 1 字ずつ現れる | TextAppend | 間隔の続きを切る | — |
| 3.5 | 足した字だけで口パク | LipSyncCut | `cut_unrevealed` | 追記の始まり |
| 3.6 | 1 続きとして送る | TextAppend | 今の送りの式（`window_for`） | — |
| 3.7 | 前の選択肢が再生中も後も選べる | ChoiceCarry, TalkDriver, ChoiceWaitState | `ChoiceCarry` | 待ちの引き継ぎ |
| 3.8 | アンカーは押せるまま、足した字を含めない | TextAppend | 開いた印を外す | — |
| 3.9 | 両方の選択肢、1 つで全部終える | TalkDriver, ChoiceCarry, ChoiceWaitState | `seed_choices` | 待ちの引き継ぎ |
| 3.10 | 追記の終わりから数える、値の引き継ぎ | ScriptCompile, ChoiceCarry | `timeout_directive` | 待ちの引き継ぎ |
| 3.11 | 終わった待ちの選択肢は字 | ChoiceCarry, ChoiceWaitState | 引き継がない開始 | 終わる道の一覧 |
| 3.12 | `OnSecondChange` と `Status` | ChoiceCarry | 帳簿が在れば今の `State::snapshot` が出す | 待ちの引き継ぎ |
| 3.13 | `\c` で消した選択肢を待たない | TalkDriver, WaitKeeper | 再生機の列から外す、空なら止まらない | 終わる道の一覧 |
| 3.14 | `\-` の追記は引き継がない | AppendReader, ChoiceCarry | `read_append` が `None` | 終わる道の一覧 |
| 3.15 | 途中で選ばれ台本が無ければ最後まで流す | TalkDriver | 早い選択を覚える | 待ちの引き継ぎ |
| 4.1 | 隠れた台詞と合わせて出す | HiddenScope | 字が増えたときに印を外す | — |
| 4.2 | 字が無ければ隠したまま | HiddenScope | 見えている字の数を隠した時刻で止める | — |
| 4.3 | 現れた字だけ残す | TextAppend, LipSyncCut, HiddenScope | `fire_time` で切る | 追記の始まり |
| 5.1 | 指令だけの台本は今のまま消す | ScriptCompile | 頭の全消しの条件 | — |
| 5.2 | `\e` だけは消さない | ScriptCompile | 合図が無ければ全消しを置かない | — |
| 5.3 | 字を含む台本は消す | ScriptCompile | 同上 | — |
| 6.1 | 時間切れにしない | ScriptCompile | 区切りの値 0（`choice.rs:97` の期限なし） | — |
| 6.2 | 後ろに書いても同じ | ScriptCompile | 走査の後に 1 回だけ入れる | — |
| 6.3 | 次の台本へ残らない | ScriptCompile | 値は走査ごと | — |
| 6.4 | 後に書いた方が勝つ | ScriptCompile | 最後の値を上書き | — |
| 6.5 | 選択肢が無ければ何も変わらない | SakuraDecode, ScriptCompile | 合図を作らない命令 | — |
| 6.6 | 選んだときのイベント | ChoiceCarry | 今の `on_choice` | — |
| 7.1 | 着ていないパーツの `0` は変化なし | BindPolicy | `apply_named_bind` | — |
| 7.2 | 着ているパーツの `0` は警告 1 行 | BindPolicy | `MustSelectKept` | — |
| 7.3 | 状態と絵は同じ | BindPolicy | `Unchanged` になる | — |
| 7.4 | `--dump-bind` も同じ分け方 | BindPolicy | 同じ関数 | — |
| 7.5 | ぱすたの表情替えで 0 行 | BindPolicy | 同上 | — |
| 7.6 | mustselect でなければ脱がせる | BindPolicy | 条件の外 | — |
| 8.1 | 全透明は DEBUG | AtlasBakeLog | 1 つの記録 | — |
| 8.2 | 0 寸は WARN のまま | AtlasBakeLog | 今の分岐 | — |
| 8.3 | 次の口で読めたら DEBUG | HelperLineLevel | `HELPER_DEBUG_PREFIX` | — |
| 8.4 | どの口でも読めなければ WARN | HelperLineLevel | 印なしで書き直す | — |
| 8.5 | 探す順と判定は同じ | HelperLineLevel | `discover.rs` に触らない | — |
| 8.6 | ぱすたの起動で 2 種とも 0 行 | AtlasBakeLog, HelperLineLevel | — | — |
| 9.1 | `unknown_tag` にしない | SakuraDecode, CheckScript | 印 `UnknownTag` を付けない | — |
| 9.2 | 読み捨ての記録を残さない | ScriptCompile | `raw_ignored` を通らない | — |
| 9.3 | 台帳の 2 行 | Docs | — | — |
| 9.4 | §8 の行 | Docs | — | — |
| 10.1 | 決定論の試験 | Testing Strategy | 注入した時刻だけを使う | — |
| 10.2 | 実機: 起動の挨拶 | Testing Strategy | — | — |
| 10.3 | 実機: 再生中のドラッグ | Testing Strategy | — | — |
| 10.4 | 実機: 返事の時間の測り | Testing Strategy | — | — |
| 10.5 | 4 秒以上なら起票 | Testing Strategy | `/kiro-discovery` | — |
| 10.6 | 実機: 再生中の倍率の変化 | Testing Strategy | — | — |
| 10.7 | 実機: 設定メニュー | Testing Strategy | — | — |
| 10.8 | 実機: `\*` の待ちの間の終了 | Testing Strategy | — | — |
| 11.1 | 待ちの間の終了 | WaitRelease | `CancelChoice` | 終わる道の一覧 |
| 11.2 | 待ちの間の切り替え | WaitRelease | 同上 | 終わる道の一覧 |
| 11.3 | 再生の途中の指示 | WaitRelease | 区切りに着いた知らせで解く | 終わる道の一覧 |
| 11.4 | 余計なイベントを送らない | WaitRelease | 帳簿を先に消す | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| SakuraDecode | areka-parsers | 2 つのタグを命令にする | 1.7, 6.5, 9.1 | なし | Service |
| ScriptCompile | areka-sakura | 頭の合図と選択待ちの値を決める | 1.1, 1.3, 1.6, 1.7, 2.2, 3.10, 5.1〜5.3, 6.1〜6.5, 9.2 | SakuraDecode (P0) | Service, Event |
| AppendReader | areka-sakura | kanade が要る頭の中身を読む | 3.7, 3.9, 3.10, 3.14 | ScriptCompile (P0) | Service |
| TalkDriver | areka-sakura・dola | 引き継いだ候補、早い選択、消えた候補 | 3.7, 3.9, 3.13, 3.15 | CuePlayer (P0) | Service, State |
| ChoiceCarry | areka-kanade | 帳簿を移すか捨てるかを決める | 1.6, 3.7, 3.9〜3.12, 3.14, 6.6 | AppendReader (P0) | State |
| WaitRelease | areka-kanade | 終了・切り替えの控えがあれば待ちを解く | 11.1〜11.4 | なし | State |
| WaitKeeper | areka-ghost | 待ちを残す・終える知らせを送る | 3.7, 3.9, 3.11 | ChoiceCarry (P0) | Event |
| TextAppend | areka-emo-text | 書き足しの始まりの適用 | 1.1, 1.2, 1.4, 1.5, 2.1, 3.1〜3.4, 3.6, 3.8, 4.3 | ScriptCompile (P0) | State |
| SegmentSeam | areka-emo-text | 書き足しの境目で塊を切る | 2.1, 3.1 | TextAppend (P0) | State |
| HiddenScope | areka-emo-text | 隠れたスコープの字を扱う | 4.1〜4.3 | TextAppend (P0) | State |
| ChoiceWaitState | areka-emo-text | 選択肢を選べる間を決める | 3.7, 3.9, 3.11 | WaitKeeper (P0) | State |
| LipSyncCut | areka-seriko | 現れていない字を捨てる | 3.3, 3.5, 4.3 | ScriptCompile (P0) | State |
| BalloonTimeoutCarry | areka-runtime | 待ち時間の値を引き継ぐ | 2.3 | ScriptCompile (P0) | Event, State |
| BindPolicy | areka-seriko | 着ていないパーツの `0` | 7.1〜7.6 | なし | Service |
| AtlasBakeLog | areka-emo-atlas | 全透明の記録の水準 | 8.1, 8.2, 8.6 | なし | — |
| HelperLineLevel | shiori-host・client・ipc | 行の水準を伝える | 8.3〜8.6 | なし | Event |
| CheckScript・Docs | areka・doc | 検査と表 | 9.1, 9.3, 9.4 | SakuraDecode (P0) | — |

### 読み手と組み立て

#### SakuraDecode・ScriptCompile

```rust
// areka-parsers: Instruction に足す
/// 前の台詞への書き足し `\C`（先頭に在るときだけ働く・見分けは消費側）。
Append,
/// 選択肢を時間切れにしない `\*`。
NoChoiceTimeout,

// areka-sakura::contract
/// 追記の始まりを運ぶ `CueCommand::Custom` のコマンド名（引数は空）。
pub const APPEND_TAG_CARRIER: &str = "\\C";

// areka-sakura::compile
pub fn compile(instructions: &[Instruction], vars: &SystemVarSnapshot) -> CompiledTalk;
/// `carry` が在れば、選択肢が無くても選択待ちの区切りを最後に置く。
pub fn compile_carrying(
    instructions: &[Instruction],
    vars: &SystemVarSnapshot,
    carry: Option<&ChoiceCarry>,
) -> CompiledTalk;
```

- **先頭の見分け**: 命令の列の添字 0 が `Append` のときだけ追記の台本とする。添字が 1 以上の `Append` は合図を作らず、記録も残さない。
- **合図**: 追記の台本では `Append` の腕が、追記の合図を時刻 0・スコープ 0 で 1 つ出す。`\C\e` だけでも合図が 1 つあるので、即座に終わる空の台本にはならず、時間切れの数え直しと待ちの引き継ぎが働く。
- **頭の全消し**: 今の `if !cues.is_empty()` に「追記の台本でない」を足す。これ以外の条件は変えないので、要件 5.1〜5.3 は今の動きのまま。strict の控えの番号をずらす処理は全消しを置くときだけ走るので、追記の合図は `\C` の命令の範囲を持つ順番 0 になる。
- **`\*`**: 合図を作らず、走査が覚える最後の値を 0（期限なし）で上書きする。`\![set,choicetimeout,0]` へ写すと合図が 1 つでき、`\*\e` だけの台本が前の台詞を消してしまう。
- **最後の値の型**: 「一度も書かれていない」と「時間を省略して既定に戻した」を分けるため、`Option<Option<TimeDelta>>` で覚える。区切りに入れる値は、書かれていればその値、書かれていなければ `carry` の値、`carry` も無ければ未指定。
- **区切りを置く条件**: 選択肢が 1 つでもあるか、`carry` があるとき。strict の台本の `compile_strict` にも同じ `carry` を渡す（合図の列はふつうの組み立てと同じという今の約束を保つ）。

#### AppendReader

```rust
// areka-talk
/// 追記の台本の頭の中身（kanade が次のトークの帳簿を作る材料）。
pub struct AppendHead {
    /// 台本に書かれた選択肢の ID（台本の順）。
    pub choice_ids: Vec<String>,
    /// 最後に書かれた選択肢の待ち時間の指定（`None` は指定なし・`Some(None)` は既定へ戻す）。
    pub choice_timeout: Option<Option<TimeDelta>>,
}
/// 前のトークから引き継ぐ選択肢の待ち。
pub struct ChoiceCarry {
    /// まだ残っている選択肢。kanade は空で作り、配送係が古いトークの再生機から受け取って入れる。
    pub choices: Vec<PendingChoice>,
    /// 前の台本で効いていた待ち時間の指令。
    pub timeout_directive: Option<TimeDelta>,
}

// areka-sakura::append
/// 待ちを引き継ぐ追記の台本なら頭の中身を返す。追記でない台本と、`\-` で終わる追記の台本は `None`
/// （純粋・記録を出さない）。
pub fn read_append(script: &str) -> Option<AppendHead>;

// areka-kanade::KanadeConfig（既定は常に `None` を返す関数）
pub read_append: fn(&str) -> Option<AppendHead>,
```

- `\c` はここでは読まない。どの選択肢が残っているかは再生機の列だけが知り、台本の先読みでは、途中で止まった台本で「まだ消えていない選択肢」を取り違える。
- 先頭の見分けと時間の指定の読みは、`compile` と同じ関数を呼ぶ。`\e`・`\-` で止まるところも同じ。kanade と再生の層が食い違う道を作らない。
- 呼ぶのは、待ちの控えが残っている開始のときだけ。ふだんの台本では読まない。

### 選択肢の待ち

#### ChoiceCarry（kanade）

**持ち主**: 待ちの帳簿は今のまま `State::choice`。足すのは、開始から出口までの間だけ在る控え `State::choice_left: Option<ChoiceState>` と、帳簿の欄 2 つ。`timeout_directive: Option<TimeDelta>` は `ChoiceWaiting` で届いた指令、`reached: bool` は今のトークが区切りに着いたか（`ChoiceWaiting` で作った帳簿は真、引き継いだ帳簿は偽）。

```rust
// schedule/choice_carry.rs
/// 出口で 1 回呼ぶ。最終の台本の再生の開始が一括に在れば、控えを新しいトークへ移すか捨てる。
pub(super) fn settle(state: &mut State, actions: &mut [Action], config: &KanadeConfig);
```

- `start_talk` は枠を替えるときに `state.choice` を控えへ移す。移すのは段が `Waiting` の帳簿だけで、ほかの段は今までどおり消える。`steady_talk_replace`・`sstp_send`・`sstp_notify` の 3 か所の掃除の呼び出しは、この 1 か所に替わる。
- `settle` は `step_with` の中で、列から始めるトークの規則（`post_settle`）の後、喋った中身の封（`talk_spoken::seal`）の前に呼ぶ。
  - 一括に `StartTalk` があり、`read_append` が `Some(head)` を返したら、控えを新しいトークの帳簿にする。候補は「控えの候補＋`head.choice_ids`」、期限は無し、段は `Waiting`、指令は `head.choice_timeout` が在ればその値、無ければ控えの値。帳簿の候補は受理の照合にだけ使う（消えた選択肢が残っていても、文字の層で押せないので届かない）。あわせて `start.meta.choice_carry` に、控えの指令だけを入れる。記録は `info!`（`choice_wait_carried`）1 行。
  - `None` なら控えを捨て、今の `choice_ledger_cleared` を残す。
  - 一括に `StartTalk` が無ければ、翻訳を預けている間だけ控えを残し、ほかは捨てる。
- 再生が終わると、今の `on_choice_waiting` が新しいトークの番号で帳簿を作り直し、期限を `display_end` から数え、起こす頼みを出す。この関数は変えない（欄を 1 つ写すだけ）。
- 帳簿が在る間、`OnSecondChange` は Reference3＝`0` の NOTIFY、`Status` は `talking,choosing` になる（`steady.rs:713-722`・`types.rs` の `snapshot`）。追記の字の再生中も同じ値になる。
- **引き継いだ待ちの間の中断**: 帳簿に、待ちが始まったトークの番号（`since`。引き継ぐときに写す）を持つ。利用者の中断が指す番号が `since` 以上で今のトークより前なら、今のトークを指すものとして受理する。追記の台本が始まる前は、画面がまだ前のトークの番号を返すため。
- 期限を無しにして移すので、前のトークのために頼んであった期限の知らせが後から届いても、時間切れにはならない。

**不変条件**: `meta.choice_carry` が `Some` であることと、kanade の帳簿が新しいトークを指すことは、いつも同時に成り立つ。

#### WaitRelease（kanade）

終了の要求とゴーストの切り替えは、今のトークが在る間は控えられ、`TalkDone` で消化される（`steady.rs:880-889`・`change.rs:49-61`）。選択肢の待ちはトークが終わらない状態なので、控えたまま始まらない。直しは、控えができた時と区切りに着いた時の 2 か所で、同じ関数を呼ぶ。

```rust
// schedule/choice_carry.rs
/// 終了か切り替えの控えが在り、今のトークが選択肢の区切りに着いていれば、帳簿を消して
/// `CancelChoice` を 1 つ返す。どちらかが欠ければ何もしない。
pub(super) fn release_for_pending(state: &mut State) -> Vec<Action>;
```

- **呼ぶ所**: `on_close_request` と `on_change_ghost` が控えた直後と、`on_choice_waiting` が帳簿を作った直後（このときは期限の起こす頼みを出さない）。
- **帳簿の段**: 解くのは `Waiting` で `reached` が真の帳簿だけ。引き継いだ待ちで追記の字がまだ続いている間は、今の決まりどおり字を最後まで流し、区切りに着いた知らせで解く（11.3）。選択か時間切れの返事を待っている段では解かない。その返事はすぐに届き、トークが終わるか次のトークに替わる。
- **後の流れ**: `CancelChoice` は今の中断・時間切れと同じ閉じ口で、`TalkDone{Interrupted}` が返り、`on_talk_done` が今のまま控えを消化する。中断の控え（`user_break_talk`）は作らないので `OnBalloonBreak` は送られず、`\-` の予約も終了の理由を変えない。
- 帳簿を先に消すので、行き違いで届いた選択と期限の知らせは、今の `choice_rejected_no_wait` と期限の判定で落ちる。`close.rs:119-123` の「保留では帳簿を消さない」という決まりは、消すと待ちが解けなくなるためのものなので、`CancelChoice` と必ず組で行うここでは当たらない（コメントも直す）。
- 終了の要求が 2 回続いたときは、2 回目には帳簿が無いので `CancelChoice` は 1 つだけになる。
- **台本に書いた切り替え**: `\![change,ghost,…]` と選択肢を 1 つの台本に書くと、切り替えの指示は再生中に届くので、区切りに着いたところで選択肢を待たずに切り替わる。今は選択肢を選んだ後に切り替わる。作者が切り替えを指示しているのでこの形を採り、§8 に書く（SSP では測っていない）。
- 記録は `info!`（`choice_wait_released`。理由は `close_pending` か `change_pending`）1 行。

#### TalkDriver（sakura・dola）

```rust
// dola::cue::CuePlayer
/// 再生の前に、前の台本から続く選択肢の ID を解決照合の列の先頭へ積む。
pub fn seed_choices(&mut self, choices: Vec<PendingChoice>);

// dola::cue::CueSink（どちらも既定は何もしない）
/// 選択待ちを次の台本へ引き継ぐ（この受け口のトークが終わっても待ちは続く）。
fn choice_wait_kept(&mut self) {}
/// 引き継ぐはずだった選択待ちが、始まらないまま終わった。
fn choice_wait_dropped(&mut self) {}
```

- `Start` で `meta.choice_carry` を取り出し、`compile_carrying` と、最初の刻みの `seed_choices` に渡す。
- `ResolveChoice` が区切りより先に着いたら（`Armed`、または再生中で `choice_carry` が在る）、ID を 1 つ覚えて続ける。区切りに着いた刻みで、`ChoiceWaiting` も待ちの始まりも知らせずに、その ID で解いて同じ時刻のまま進める。ID が照合の列に無ければ `error!` を残し、列の先頭の ID で解く。kanade はすでに待ちを終えているので、ここで止まると終わらないトークになる。
- **消えた選択肢**（3.13）: `PendingChoice` にスコープを足し、`step` が `CueCommand::Clear` を配ったとき、そのスコープの選択肢を列から外す。`ClearAll` なら全部外す。選択待ちの区切りに着いて列が空なら、止まらずに解いて進む。待ちを知らせないので、kanade は `TalkDone` で帳簿を消す。`runtime.rs:228-229` の「選択肢が 1 件も無い区切りでも止まる」という説明も直す。1 つの台本に `\q` と `\c` を書いた場合も、同じ所で直る。
- **箱と `\c`**: 文字の層の `\c` は、スコープの今の行き先（バルーンか箱の一方）だけを消す。再生機はスコープで外すので、同じスコープのバルーンと箱の両方に選択肢があり、片方だけを消したときは、残った方も待ちから外れる。文字の層は、同じ合図でそのスコープのほかの行き先の選択肢も字にし、押せないようにする。箱は areka だけの機能で、待ちが終わらなくなる側には倒れないので受け入れ、§8 に書く。
- `choice_carry` の無いトークでは、今の `warn!` と動きを変えない。
- `SakuraMsg::KeepChoiceWait { reply }` を受けたら、残っている選択肢（再生中なら再生機の列、`Armed` なら引き継いだ列、`Idle` なら空）を `reply` で返し、`choice_wait_kept` を、再生中なら再生機の受け口へ（`announce_choice_wait` と同じ形の口を再生機に足す）、`Armed` ならまだ登録していない `self.sinks` へ配って続ける。待ちの状態は変えない。

#### WaitKeeper（dispatcher）

- 欄 `wait_kept: Option<Vec<PendingChoice>>`（「待ちを残す」と伝えて、まだ終わりを伝えていない間の選択肢の列）を足す。
- `on_start`: `meta.choice_carry` が `Some` で今のトークが在れば、その受信箱へ `SakuraMsg::KeepChoiceWait`、続けて `Close` を入れ、返ってきた列を受け取って合流する。列は `wait_kept` に覚え、`meta.choice_carry.choices` へ入れて次を起こす。古いトークがすでに落ちていて列が返らないときは、空の列として次を起こし、`debug!` を残す（トークの自然な終わりと次の開始の行き違いで起きる。文字の層も `TalkEnded` で全部を済みにしているので、答えは一致する）。引き継いだトークの `TalkDone` を先に受けて `wait_kept` が無くなった後に、引き継ぎつきの開始が着いたときも、空の列として起こす。このとき `choice_wait_dropped` は送り済みなので、もう送らない。今のトークが無い（前の引き継ぎ先が、始まる前に門で待っていた）ときは、覚えている列をそのまま使う。文字の層はすでに `Kept` なので送る物は無い。`None` で `wait_kept` が在れば、閉じた後に `choice_wait_dropped` を呼んで下ろす。`choice_wait_dropped` は、登録された受け口の原本から送ってよい。古いトークは合流が済んでいて、追い越す相手がいない。
- `on_done`（今のトーク）、`on_drop_held`、`on_close` でも、`wait_kept` が在れば `choice_wait_dropped` を呼ぶ。引き継いだトークがふつうに終わった後では、文字の層はすでに全部を済みにしているので、2 度目は何も変えない。
- 席の門が引き継ぎつきの開始を持っている間に、その番号への `ResolveChoice`・`CancelChoice` が届いたら、開始と一緒に 1 つ覚え、始まった直後に送る（中断は `Close` にし、`choice_wait_dropped` はすぐに送る）。開始を捨てたら覚えも捨てる。引き継ぎの無い開始では今のまま。
- 受け口を包む 2 つの型、`ScopeGate`（`scope_cue.rs:140-192`）と `StrictTap`（`strict_tap.rs:100-142`）は、2 つの口を内側へ渡す。

### 文字の層

#### TextAppend

`state_append.rs` に置く。追記の合図は本番だけが当て（`actor_append.rs`）、先読みはその直後に、切った後の状態から残りの合図を今の `advance_state` で流す。切る位置は画面に見せた字で決まり、先読みには分からないためである。

```rust
impl TextLayerState {
    /// 追記の合図を全部の場所へ当てる。`at` は切る時刻をスコープごとに答える（隠れたスコープは隠した時刻、ほかは発火時刻）。
    /// `full` は境目の残りを取る区間の全文（無い場所は届いた字から取る）。
    pub(super) fn apply_append<'a>(&mut self, at: impl Fn(&ActorKey) -> TimePoint, full: impl Fn(&PlaceKey) -> Option<&'a ActorTextState>);
    /// `at` までに見せた字だけが残るよう、字の時刻を先に合わせる（本番の適用だけが呼ぶ）。
    pub(crate) fn fit_to_seen(&mut self, at: TimePoint, seen: impl Fn(&ActorKey) -> Option<TimePoint>);
}
```

`apply_append` が場所ごとにすること:

1. 現れる時刻が `at`（スコープごと）以前の字の数を `keep` とする。`keep` 番目から後ろの項目（字、改行、カーソルの移動）、字の時刻、現れ方、装飾の番号を切る。
2. 範囲の列を合わせる。始まりが `keep` 以上の選択肢とアンカーは、字を切ったときだけ列の後ろから外す。終わりが `keep` を越える範囲は `keep` で止め、アンカーの題は残った字から作り直す。済みの境目は列の長さを越えないようにする。
3. 開いたアンカーの印を外す。
4. 次の塊で「前の字からの間隔」を使わないよう印を付ける。次の塊の字は、塊の頭から現れる。口パクも前の字の時刻を捨てるので、2 つの時刻の列は一致する。
5. 最後に残った項目が字なら `TextItem::Seam` を足す。すでに境目なら足さない（字の無い追記が続いても増えない）。
6. 全体の「切った回数」を 1 つ進める。

装飾の状態、装飾の表、行き先、現れ方の指示、消した回数 `clears` には触らない。前の台本で出した装飾の警告の控えも残るので、同じ誤りの警告は 2 度出ない。

**見せた字を消さない**: 合図の発火時刻は再生の刻みの時刻で、画面が合図を受け取るのは 1〜2 フレーム後になることがある。その間に見せた字を切ると、字が一瞬出て消える。そこで `TextLayerRuntime` は最後に進めたフレームの時刻を控え、`fit_to_seen` で、`at` より後でも見せ終えた字の時刻を `at` に合わせてから切る。口パクには合わせないので、その 1〜2 フレーム分だけ口パクの列の方が短い。口の動きが終わるのが早まるだけで、足した字の起点は両方とも塊の頭なのでずれない。

**先読み**: 追記の台本の先渡し（列の頭が追記の合図）は、`Upcoming` の時点では列だけを控え、区間の全文は前のままにする。合図を当てた直後に今の `rehearse_again` を 1 回呼び、その時点の状態から全文を作る。先に全文を替えると、合図が届くまでのフレームで届いた字と全文が食い違い、警告が出て折り返しも変わる。

#### SegmentSeam

```rust
/// 書き足しの境目（字ではない）。`tail` は、境目で切った字のうち同じひと続きの残り。
TextItem::Seam { tail: Arc<[(Arc<str>, StyleId)]> }
```

- 区切りの計算は、境目をひと続きの終わりとして扱う。前の台詞は、書き足す前と同じ字の列だけで区切られるので、塊の形が変わらない。新しい字は新しいひと続きになる。
- 途中で切ったときは、切る前の塊の形で折り返しが決まっていた。そこで `tail` も一緒に区切りにかけ、残った字の塊の長さに `tail` の分を含める。配置は塊が行に収まるかを測るときに `tail` の幅も足すので、残った字の行は変わらない。`tail` の字そのものは置かない。`tail` は、届いた字ではなく、切る直前に使っていた区間の全文（`lookahead.rs` の `Section`）から取る。塊がタグをまたぐと、届いた字だけでは残りの幅が足りず、残った字の行が動くため。全文を使っていない場所（`Basis::Arrived`）では、届いた字から取る。
- `segment_plan` と `BreakMemo` の両方を直す（答えがいつも同じという今の約束を保つ）。`BreakMemo` の鍵は「消した回数＋切った回数」にする。項目の数だけでは、切って同じ数を足したときに古い区切りを使ってしまう。配置の覚え（`actor_present.rs:848`）の「項目は消すまで増えるだけ」という説明も直す。
- 1 字ずつ折り返す設定では、境目は配置に何もしない。

#### HiddenScope

- `hidden_boxes` を「スコープ → 隠した時刻と、追記を受けたかの印」に替える。隠した時刻は、最後に進めたフレームの時刻を使う。`hide_boxes` の引数は変えない。
- 隠れているスコープの見えている字の数（`balloon_shown_glyphs`）は、隠した時刻で止める。今は、利用者が途中で中断した台詞の残りが、隠れた後も時刻とともに増える。止めれば、字の無い追記が来ても数が増えず、バルーンは隠れたままになる。
- 追記の合図では、隠れたスコープの字を「隠した時刻」までで切り、追記を受けた印を付ける。
- 印の付いたスコープに字が 1 つ足されたら、隠した印を外す。窓は今の「字が増えた」の判定（`balloon_visibility_decision.rs:269`）で出て、箱は今の `desired_view` で出る。表示の判断の側は変えない。
- `ClearAll` と `forget_actor` で消えるのは今のまま。

#### ChoiceWaitState

上の状態図のとおり。`choice_wait_open: bool` を列挙型に替え、`TextMsg` に `ChoiceWaitKept`・`ChoiceWaitDropped` を足す。どちらも時刻を持たず、届いた順の列に並ぶ。押下の判定 `settle_choices_at` の引数と、クリックを受ける範囲の作り方は変えない。

追記の台本の選択肢は、待ちが続いている間なら、現れた時から選べる。kanade の帳簿が追記の台本の選択肢も最初から持つので、文字の層と kanade の答えは一致する。

### 口パクと時間切れ

#### LipSyncCut

`TalkFeed::cut_unrevealed(at)` を足す。中身は今の `restart_all` から行き先の戻しを除いたもの（`drop_after(at, 全部の場所)`）で、`restart_all` はこれを呼ぶ形にする。`observe_talk_cue` は追記の合図の名前で見分け、全部のスコープに当てて数えを揃える。

#### BalloonTimeoutCarry

- `BalloonLifecycleSink::emit` は、トークの最初の合図が追記の合図なら、`TalkStarted` の代わりに `TalkLifecycleSignal::TalkAppended { at, talk_id }` を送る。2 つに分けると、その間で受信が区切られたフレームが、追記をふつうの台詞と取り違える。
- 判断の側は、`TalkStarted` では待ち時間を既定へ戻し、`TalkAppended` では今の値を残す。「時間切れなし」も値の 1 つなので同じに残る。追記の台本に `\![set,balloontimeout,時間]` があれば、後から届く今の知らせが上書きする。
- 計り直しの起点は今のまま（トークの終わりと占有の終わりの早い方）で、追記の台本の終わりから数え始める。満了のフレームに、始まりの知らせより先に次の追記の字が着いたら、そのフレームでは満了させない。
- 引き継いだ選択肢の待ちで終わったトークには、選択肢の合図が無いことがある。今の式では、起点が字の終わりになり、待ちが解けた瞬間にバルーンが時間切れになる。そこで受け口の `choice_wait_began` でも `ChoiceShown` を送り（1 トークに 1 回。時刻は受け口が持つ `TalkClock` の今の時刻）、待ちが解けた時刻から数えさせる。
- 利用者の中断と追記の始まりが同じフレームに着くと、中断の掛け金がトークの始まりで解け、今の `hide_reaches_boxes` は「箱の字は新しい台詞の物」とみなして箱を隠さない。追記では箱の字は前の台詞の物なので、始まりが `TalkAppended` なら箱も隠す（要件 4.2）。
- 箱に届くかは `break_covers_boxes`（箱の字が、中断した台詞の物か）で決める。中断で立て、`TalkStarted` で下ろす（`TalkAppended` では下ろさない）。掛け金が立っているときは、中断したトークの始まりの時刻と追記の始まりの時刻を比べる。追記の方が後でなければ、その追記は中断した台詞の物なので、隠す前に `TextLayerRuntime::close_append` を呼び、足した字も隠す。追記の方が後なら、始まりの知らせがまだ届いていなくても、そのフレームで字を出す。文字の層は中断したトークの始まりの時刻を覚え、その時刻までに始まった追記の合図や字が後のフレームに届いても、隠した印を下ろさない。`hide_boxes` は隠した印が残るかを返し、残るスコープの窓は同じフレームで出し直さない。

### 警告

#### BindPolicy

`apply_named_bind`（`bind.rs:476`）の条件に「今着ている」（`states.worn_binds(scope).contains(id)`）を足す。着ていないパーツは下の `apply_bind` へ流れ、同じ集合なので `Unchanged` になる。状態も絵も変わらず、記録は今の DEBUG だけになる。`--dump-bind` も同じ関数を呼ぶ。

#### AtlasBakeLog

全透明の 2 つの記録を、絵のパスと元の大きさを持つ DEBUG 1 つにする。0 寸の警告は先の分岐なので変わらない。着せ替えからだけの参照を調べる `manifest::bind_only_paths` と、その試験は使い道が無くなるので消す。

#### HelperLineLevel

```rust
// areka-shiori-host-ipc
/// 補助プロセスの標準エラーの行の頭に付ける「DEBUG で記録する」印。
pub const HELPER_DEBUG_PREFIX: &str = "[helper:debug] ";
```

- 補助プロセスは、口ごとの失敗を今と同じ時点で、印つきで書く。読み込みの途中で補助プロセスが落ちても理由が残る。新しい口の関数（`shiori_get_api`）が無くて従来の口へ進むときも、その理由を 1 行書く（要件 8.3）。
- 読めた口が無いと決まったら、ためておいた口ごとの理由を印なしで書き直し、続けて今の最後の失敗を書く。`Discover` の失敗だけでなく、従来の口の読み込みの失敗（`EngineLoadError::Legacy`）でも書き直す。
- 本体は、印で始まる行だけを DEBUG で記録し、印は落とす。ほかの行は今と同じ WARN。
- **版の違う組み合わせ**: 古い補助プロセスは印を付けないので、今と同じ WARN になる。古い本体は印を知らないので、印の付いた行をそのまま WARN で記録する。どちらも行を落とさない。
- **読み込みの途中で落ちたとき**: 先に書いた口の理由は DEBUG に残るだけになる。「どの口でも読めなかった」（要件 8.4）と決まる前に落ちた場合で、落ちたこと自体は今の道で WARN 以上に記録される。

### `parallel-visual-script` が使えるところ

頭の全消しを置くかどうかは、`compile.rs` の 1 つの条件にまとまる。パラレルの台本は、この条件に自分の場合を足せば、追記の合図を出さずに「頭で空にしない」だけを使える。この spec は、そのための口や引数を作らない。

## Data Models

| 型 | 場所 | 足す・変えるもの |
|---|---|---|
| `TalkMeta` | areka-talk | `choice_carry: Option<ChoiceCarry>`（既定 `None`）。トークの始まりに決まり、終わりまで変わらない |
| `ChoiceState` | areka-kanade | `timeout_directive: Option<TimeDelta>`・`reached: bool` |
| `PendingChoice` | dola | スコープ |
| `State` | areka-kanade | `choice_left: Option<ChoiceState>`。1 つの入力の処理と、その中の翻訳の往復の間だけ在る |
| `TalkLifecycleSignal` | areka-runtime | `TalkAppended { at, talk_id }` |
| `TextMsg` | areka-emo-text | `ChoiceWaitKept`・`ChoiceWaitDropped` |
| `TextItem` | areka-emo-text | `Seam { tail }` |

どれもプロセスの中だけの値で、保存される形式は変わらない。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| 引き継いだ待ちで、覚えた選択の ID が照合の列に無い | 列の先頭の ID で解いて終わらせる | `error!` |
| 古いトークが先に終わっていて、選択肢の列が返らない | 空の列で次を起こす | `debug!` |
| 受け口へ待ちの知らせを送れない（文字の層の停止後） | 続ける | 今の `preview`・`choice_wait_began` と同じ `error!` |
| 追記でない台本で帳簿を捨てる | 今のまま | `trace!` `choice_ledger_cleared` |
| 帳簿を引き継いだ | — | `info!` `choice_wait_carried`（古い番号・新しい番号・候補の数・指令） |
| 追記で字を切った | — | `debug!`（場所・残した字の数・切った字の数） |
| SHIORI の口の試し読みの失敗 | 次の口へ | 読めたら DEBUG、読めなければ WARN |

新しい panic は足さない。

## Testing Strategy

時刻はすべて注入し、実時計に頼らない。単体の試験は GPU も通信も使わない。層をまたぐ試験は、今の `runtime_tests` の支え（本物の GPU と `frame_system`）の上で回す。新しい試験は同じフォルダの兄弟ファイルに置く。

### 単体

- **読み手**（1.7、6.5、9.1）: `\C`・`\*` が命令になり、印 `UnknownTag` が付かない。
- **組み立て**（1.1、1.3、1.7、2.2、5.1〜5.3、6.1〜6.5、9.2）: 頭の `\C` で全消しが無く追記の合図が先頭に在る。`XY\CZ` と `\s[0]\CFGH` は全消しが在り、追記の合図が無い。`\*\e` は合図 0 件。`\q[…]\*` と `\![set,choicetimeout,1500]` の前後 2 通り。ぱすたの重ね直しの台本の合図の列。strict の範囲と順番。
- **切る位置**（3.1、3.4、3.8、4.3）: 塊の途中の時刻で切り、残った字・時刻・範囲・題を見る。ちょうどの時刻の字は残る。次の塊が塊の頭から現れる。開いたアンカーに足した字が入らない。
- **口パクとの一致**（3.5、4.3）: 同じ合図の列で、文字の層の字の時刻の列と `TalkFeed` の列が追記の後も同じになる（`fit_to_seen` を通さない条件で比べる。通した場合は、足した字の時刻だけを比べる）。
- **折り返し**（2.1、3.1）: 決まった字幅で、書き足すと塊が行末をまたぐ例と、塊の途中で切った例の 2 つ。前の字の行と位置が変わらない。`BreakMemo` と `segment_plan` が同じ答えを返す。切って同じ数を足したときに、区切りと配置の覚えが古い答えを返さない。
- **隠れたスコープ**（4.1〜4.3）: 途中で中断した台詞に、字の無い追記、字のある追記の順で当てる。前者は数が増えず、後者は見せた字と足した字だけが出る。箱の場所でも同じ。中断と追記が同じフレームに着いたときも、箱が隠れる。
- **待ち時間**（2.3）: 指定あり、時間切れなし、追記側で上書き、追記が続く場合。引き継いだ待ちが解けた時刻から数える。
- **kanade**（3.7、3.9〜3.12、6.6）: 帳簿の引き継ぎ（イベントの返事・SSTP・MCP・翻訳で `\C` が付く／消える場合）、再生中の `Status` と Reference3、`\C` の後の `\C` での値、終わる道の一覧の各行。
- **終了と切り替え**（11.1〜11.4）: 期限あり・期限なしの待ちで、終了と切り替えのそれぞれが `CancelChoice` 1 つと、続く `OnClose`／`OnGhostChanging` になる。再生中の指示は区切りに着いてから解く。引き継いだ待ちの再生中は解かない。終了の要求が 2 回。行き違いの選択と期限の知らせを落とす。
- **再生**（3.7、3.9）: 区切りより早い選択が、`ChoiceWaiting` を出さずに字の終わりで `TalkDone` になる。`\q…\c`、`\C\c`、別のスコープの `\c`、一部だけ消した場合の列と、空の列で止まらないこと（3.13。dola の側にも 1 本置く）。`\C…\-` で終了すること（3.14）。
- **配送係**（3.7、3.11）: 知らせの順（古いトークの残り → `Kept` → `TalkEnded`）、始まらなかった 3 つの場合の `Dropped`。次の追記の開始が、引き継いだトークの「最初の刻み」と「区切りに着く刻み」に重なる 2 通りで、選択肢が選べるまま残る。strict の台本でも同じ順になる。
- **警告**（7.1〜7.6、8.1〜8.5）: 着せる 1 つが先の順で WARN 0 行、着ているパーツの `0` で 1 行。全透明は DEBUG だけ、0 寸は WARN。印つきの行は DEBUG、版 3 で読めた組で WARN 0 行、全部だめな組で口ごとの WARN。

### 層をまたぐ試験

`crates/areka/src/runtime_tests/append_script_tests.rs` で、今の `spine_*` の支えを使い、台本から表示の状態までを注入した時刻で流す。

1. 台詞 → ぱすたの重ね直しの台本 → 時間切れの直前まで表示、時間切れで隠れる（2.1〜2.3、10.2 の流れ）。
2. 台詞の再生の途中に `\CXX` → 現れた字と `XX` だけが残る（4.3）。
3. 選択肢の待ち → `\C\q[…]` → 再生中に前の選択肢を選ぶ → 全部の待ちが終わる（3.7、3.9）。
4. 選択肢の待ち → `\CXX` → 追記の終わりから数えて時間切れ → 選択肢は字として残る（3.10、3.11）。
5. 選択肢の待ち → `\CXX` の最初の刻みの前に中断 → 選べる選択肢が残らない（3.11）。
6. `\q[…]\*` の待ち → 終了の指示 → `OnClose` が送られる（11.1）。

### 実機の確かめ

`target\` の下に配布物と同じ並びのフォルダを作り、ぱすたの最新の版で行う。起こすのは自分が起こした areka だけにする。

- 起動の挨拶の後（10.2）、再生中の `OnMouseDragEnd`（10.3）、再生中の倍率の変化（10.6）、設定メニューの放置（10.7）、`\*` の待ちの間の終了（10.8）。
- `get_log` の `error` に、件 3・件 4 の行が 0 行（7.5、8.6）。
- `get_status` と `sakurascript` を 10 回ずつ送り、返事までの時間を表にする（10.4）。4 秒以上の遅れがあれば `/kiro-discovery` で起票する（10.5）。
- 本物のマウスでのドラッグは開発者の許可を得てから行う。得られなければ `raise_event` で代え、代えたことを記録に書く。

## Performance & Scalability

- 追記 1 回につき、先読みの空回しが 1 回と、配置のやり直しが 1 回走る。ふつうの台本の始まりと同じ量である。
- 字の無い追記が続いても、項目も境目も増えない。追記の台本が字を足し続けたときに 1 つのバルーンの字が増えるのは、SSP と同じ動きなので上限は置かない。
- 待機中に毎フレーム増える仕事は無い。

## 見込みのタスク数

26 前後（上限 30）。内訳は、読み手と検査 1、組み立てと頭の読み 2、dola と再生 2、kanade 3（うち 1 つが終了と切り替え）、配送係と結線 2、文字の層 6、口パク 1、時間切れと受け手の表 2、警告 3、層をまたぐ試験 2、台帳と文書 1、実機の確かめ 1。

## 討議で決めたこと（2026-12-20〜22）

1. **選択肢を消すか終了で終わる追記の台本**: 消えた選択肢は待たず、`\-` で終わる台本は待ちを引き継がない（3.13、3.14）。
2. **同じ行に大きい字を足したとき**: ふつうの台本と同じに行の下端をそろえ、前の字が動くのを認める（3.1）。
3. **追記の台本の選択肢を選べる時期**: 前の待ちが続いている間は、現れた時から（3.9）。
4. **追記の字の途中で選び、ゴーストが台本を返さなかったとき**: 字を最後まで流して終える（3.15）。
5. **待ちに入る前に止められた台本の選択肢**: 字として残す（3.11）。
6. **選択肢を待つ間の終了**: この spec で直す。ゴーストの切り替えも同じ原因で止まるので、同じ関数で直す（要件 11）。

## Risks

危険の大きい所は、文字の層と口パクの切る時刻の一致と、待ちの引き継ぎの後始末の 2 つである。前者は同じ合図の列を両方に流して比べる試験、後者は「待ちが終わる道の一覧」の行ごとの試験で押さえる。

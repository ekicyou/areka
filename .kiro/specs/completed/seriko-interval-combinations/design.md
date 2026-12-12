# Design Document

## Overview

**Purpose**: シェルの `animation*.interval` に `+` で語をつないだ書き方（`bind+always`・`bind+runonce+random,5` など）を、正典（ukadoc）のとおりに動かす。動かさない書き方は、元の綴りと理由を載せた `warn!` を残す。

**Users**: シェルの作者と、網羅台帳で互換の残りを追う開発者。

**Impact**: 今は `bind+random,数値` だけが動き、ほかは既定では見えない `debug!` だけを残して捨てている。この設計は、`+` の読み方を `areka-parsers` の 1 か所に置き、seriko の表の 1 行に「着せ替えが要るか」と「先に 1 回鳴らすか」の 2 つの印を足し、今ある再生の仕組み（抽選・`always`・3 語）をそのまま使う。新しい再生の仕組みは作らない。

### Goals

- 要件 1.1 の表の組み合わせが、一番上のサーフェスでも部品でも同じに動く。
- 動かさない組み合わせは、読み込みのときに 1 回だけ `warn!` を残す。
- 組み合わせを書いていないシェルと、`+` が `bind+random,数値` だけのシェルは、絵・外形・記録・乱数の順が変わらない。例外は 2 つだけで、1 つの命令の途中で外れてまた入った `bind+random` の絵が消える不具合と、`bind` を含まない animation の絵が同じ番号の着せ替えを無効にすると消える不具合を直す。

### Non-Goals

- 単独の語の動きと記録を変えること。新しい語（`yen-e`・`hover` など）を足すこと。
- 始める語の時刻の決まり・外形の求め方・`animation*.option` の `+` を変えること。
- 今の `bind+random,数値` の癖（部品が見えない間に着け直しても時計が続く）を直すこと。要件 6.6・8.1 が「変えない」と決めている。

## Boundary Commitments

### This Spec Owns

- interval の欄の `+` の読み方と、読んだ結果の型（`Interval::Combined`・`Interval::RefusedCombination`）。
- 「着せ替えの種類か」「`always` か」「着せ替えと抽選だけか」の 3 つの見分け。持ち主は `areka-parsers` の `Interval` のメソッドだけにする。
- 組み合わせの animation の、始まり・止まり・始め直し・静止の絵・外形に数える pattern。
- 動かさない組み合わせの記録（文言と出す回数）。
- 着せ替えが有効になった時刻の控え（`binds_on`）の中身と、書き込む場所。

### Out of Boundary

- `crates/areka-seriko/src/` の `actor.rs`・`state.rs`・`actor_shell_arm.rs`・`lib.rs`（同じウェーブの `balloon-switch-missing-face` の持ち場）。1 行も触らない。
- 着せ替えの集合そのもの（`BindSet`・`\![bind,…]` の受け付け・既定の着せ替え）。この spec は読むだけ。
- 抽選の間隔・周期の割り算・文字が現れる時刻の列（`timeline.rs`・`talk.rs`・`pace.rs`・`calls.rs`・`origin.rs`）。
- `yen-e` を含む組み合わせを動かすか（`seriko-script-triggers`）。`hover` の語（`shell-hover-animation`）。

### Allowed Dependencies

- 依存の向きは今のまま: `areka-parsers` → `areka-emo-atlas` → `areka-emo-compose` → `areka-seriko` → `areka-runtime`・`areka`。左のクレートは右を知らない。
- 外部の依存は足さない。`Cargo.toml`・`Cargo.lock` は変えない（8.4）。
- `areka-parsers` は記録を出さない。読んだ綴りと理由を型で渡し、`warn!` は seriko の表が出す。

### Revalidation Triggers

- `Interval` に腕か語を足すとき（`shell-hover-animation`・`seriko-script-triggers`）: `Interval` の 3 つのメソッドと `interval.rs` の語の表を見直す。
- `LoopAnimation` の欄（`needs_bind`・`once_first`）の意味を変えるとき。
- 着せ替えの集合を `actor_bind.rs` を通らずに変える道を足すとき: `note_dressed` を呼ぶ必要が在る。
- 文字の数えの持ち方（`TalkCursor`・`TalkWindow`）を変えるとき。

## Architecture

### Existing Architecture Analysis

- interval を読む所は `areka-parsers` の `normalize_interval` 1 か所で、新しい書式・旧書式・`surface.append*` の全部がここを通る。数値の欄を捨てているのもここだけ。
- 「`bind` の種類か」の見分けは `areka-emo-atlas` と `areka-emo-compose` に写しが在り、`always` の見分けは compose が公開して seriko が借りている。`Interval` は `#[non_exhaustive]` なので、別のクレートの `match` は腕の漏れをコンパイラが教えない。
- seriko の一番上（`looper*.rs`）と部品（`parts*.rs`）は、引き金の状態 `Armed` と判定の関数を共有する。`always`・抽選・3 語のどれも、始まった後のコマの進み方は同じ経路を通る。
- 着せ替えを変える道は、起動の後は `actor_bind.rs` の `on_bind` だけ。見えている面なら、合図の時刻で `refresh` を 1 回呼び、`Show` を 1 つだけ出す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Text[surfaces txt] --> Reader[parsers interval]
    Reader --> Kind[Interval と 3 つの見分け]
    Kind --> Atlas[atlas manifest]
    Kind --> Compose[compose plan extent nesting fold import]
    Kind --> Table[seriko AnimationTable]
    Table --> Warn[読み込みの warn]
    Table --> Top[一番上の再生 looper]
    Table --> Parts[部品の再生 parts]
    BindCue[on bind] --> Dressed[着せ替えの時刻の控え]
    Dressed --> Top
    Dressed --> Parts
    Top --> Show[Show]
    Parts --> Show
    Show --> Compose
```

**Key Decisions**

- **見分けは型の持ち主に置く**。`Interval` のメソッドは `areka-parsers` の中の網羅の `match` で書くので、腕を足すとコンパイルが通らず、見分けの決め忘れに気付ける（`#[non_exhaustive]` は自分のクレートの中では効かない）。ほかのクレートの写しは消す。
- **組み合わせは「単独の語 1 つ ＋ 印 2 つ」で運ぶ**。`Combined` の `word` は単独で書いたときと同じ `Interval` なので、seriko は今の「語 → 引き金」の変換と記録をそのまま通せる。
- **`bind+random,数値` だけは今の型と引き金（`BindRandom`）のまま残す**。乱数の順・記録・部品の時計の癖を変えない（8.1・6.6）ことが、コードを変えないことで示せる。`bind+sometimes` などの新しい抽選は `Random { k }` ＋ `needs_bind` になる。
- **始め直しは「新しく有効になった」の 1 か所で行う**。有効になった番号を控えに入れるときに、その番号の古い印と時計を捨てる。無効になったときの片付けは今の経路（合成に載せない・再生を止める）に任せる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 読み手 | `areka-parsers`（既存） | `+` の読み方と見分け | 新しいファイル 1 つ |
| 素材・合成 | `areka-emo-atlas`・`areka-emo-compose`（既存） | 静止の絵・外形・部品の辺 | 見分けの差し替えだけ |
| 再生 | `areka-seriko`（既存） | 始まり・止まり・始め直し | `lib.rs` を触らない。新しいファイルは親から `#[path]` でつなぐ |
| 記録 | `tracing`（既存） | 読み込みの `warn!` | 外部の依存は足さない |

## File Structure Plan

### New Files

```
crates/areka-parsers/src/shell/
├── interval.rs                       # interval の欄の読み方（decode.rs から移す）と + の読み方・語の表
└── interval_combination_tests.rs     # 要件 1.1 の表の各行と要件 2 の各場合の読み分け
crates/areka-emo-compose/src/
└── combination_tests.rs              # 組み合わせの静止の絵・外形・部品の辺・base の読み替え
crates/areka-seriko/src/
├── table_combination.rs              # table.rs の子: 組み合わせを引き金と印へ写す・採らない理由の文と warn
├── table_combination_tests.rs        # 記録の件数と欄・採る採らない
├── looper_bind.rs                    # looper.rs の子: note_binds・note_dressed・始め直しの後始末・途中で消えたコマの戻し
├── looper_bind_tests.rs              # 一番上の着せ替えの切り替え
├── parts_drop.rs                     # parts.rs の子: Gate・gate・Transient・捨てる処理（移すだけ＋始め直し）
└── parts_bind_tests.rs               # 部品の着せ替えの切り替え
```

`parts.rs` は 965 行、`looper.rs` は 921 行で、上限は 1,000 行。`parts.rs` は動きを変えない移動（`Gate`・`gate`・`Transient`・`log_replaced`・`drop_transient_where`・`drop_unseen_transient`・`close` の約 180 行）を先に 1 タスクで済ませる。

### Modified Files

| ファイル | 変えること | 要件 |
|---|---|---|
| `crates/areka-parsers/src/shell/model.rs` | `Interval` に `Combined`・`RefusedCombination` を足し、`needs_bind`・`is_always`・`is_bind_lottery` を置く。`CombinedInterval`・`RefusedCombination`・`CombinationFault` を定義する | 1.1, 2.1〜2.3, 7.3, 7.4 |
| `crates/areka-parsers/src/shell/decode.rs`・`mod.rs` | `normalize_interval` を `interval.rs` へ移し、公開の型を並べる | 1.7 |
| `crates/areka-parsers/src/shell/decode_interval_trigger_tests.rs` | 「`+` は `Other` のまま」を固定しているテストを新しい読み方へ直す | 9.1 |
| `crates/areka-emo-atlas/src/manifest.rs` | `bind` の種類の写しを `needs_bind()` に替える | 7.5 |
| `crates/areka-emo-compose/src/plan.rs`・`plan_extent.rs`・`nesting.rs`・`nesting_step.rs`・`import.rs`・`fold.rs`・`lib.rs` | 見分けを `Interval` のメソッドに替える（下の表）。`is_bind_interval`・`is_always_interval` は消す | 3.2, 7.1〜7.5 |
| `crates/areka-emo-compose/src/plan_always_tests.rs`・`nesting_film_tests.rs`・`nesting_visible_tests.rs` | 新しい決まりへ直し、動かない例を要件 2 のものへ替える | 9.2 |
| `crates/areka-emo-compose/tests/fixtures/animated-playback/README.md`・`shell/surfaces.txt` | surface11 の説明を「着せ替えが有効な間だけ動く」へ直す。動かさない組み合わせの例は検体に足さず、テストの中の文字列で持つ（この検体は複数のクレートのテストが借りていて、記録の件数が変わりうるため） | 9.2 |
| `crates/areka-seriko/src/table.rs`・`table_import.rs` | `LoopAnimation` に印 2 つ、`AnimationTable` に `has_bound` | 1.6, 2.4〜2.7 |
| `crates/areka-seriko/src/trigger.rs` | 起点の関数・`BindOn`・先の 1 回の判定・文字の数えの起点 | 4.1, 4.2, 4.4〜4.6, 5.1〜5.5 |
| `crates/areka-seriko/src/looper.rs`・`looper_refresh.rs`・`looper_trigger.rs`・`looper_play.rs`・`looper_calls.rs` | 一番上の着せ替えの門・控えを呼ぶ場所 | 3.1〜3.6, 4.*, 5.*, 6.1〜6.5, 8.3 |
| `crates/areka-seriko/src/parts.rs`・`parts_refresh.rs`・`parts_trigger.rs`・`parts_walk.rs` | 部品の着せ替えの門・起点 | 3.*, 4.*, 5.3, 5.4, 6.1, 6.6 |
| `crates/areka-seriko/src/actor_bind.rs` | 当てる前の絵と集合を控え、全部のパーツを当てた後に `note_dressed` を呼ぶ | 4.1, 4.2, 4.8, 6.2, 6.3, 6.6, 8.2 |
| `crates/areka-seriko/src/settle.rs` | 長さを数える animation の条件・書き出しの表の写しで先の 1 回だけを鳴らす | 7.6 |
| `crates/areka-seriko/src/` の `table_always_tests.rs`・`table_interval_words_tests.rs`・`table_trigger_tests.rs`・`settle_tests.rs`・`lib_test_support.rs` と、`LoopAnimation` を直に組むテスト 10 本 | 新しい決まりと新しい欄への追従 | 9.1, 9.2 |
| `crates/areka/src/offline_dump/render_tests.rs` | `settle_time` の引数の追従（本体の `render.rs` は `settle_surface` だけを呼ぶので変わらない） | 7.6 |
| `doc/ukadoc-coverage/ledger/assets.toml` と `doc/ukadoc-coverage/report/` | 台帳の行を直し、報告は `cargo run -p ukadoc-survey -- report`・`report-summary` で作り直す | 9.4, 9.5 |
| `doc/COMPAT_ARCHITECTURE.md` | §8 の決めと出どころ | 9.6 |

## System Flows

### 1 つの台本の命令で着せ替えが入れ替わる（6.2・6.3）

```mermaid
sequenceDiagram
    participant Cue as bind の合図
    participant Arm as actor bind
    participant Run as LoopRuntime
    participant State as ScopeStates
    participant Out as Show
    Cue->>Arm: fire_time
    Arm->>Run: catch_up 合図の時刻まで今の着せ替えで進める
    Arm->>Arm: 今の絵と有効な集合を控える
    Arm->>State: 全部のパーツを当てる
    Arm->>Run: note_dressed 有効になった番号に時刻を付け古い印を捨てる
    Run->>State: 前後とも有効な番号の消えたコマを戻す
    Arm->>Run: refresh 合図の時刻
    Run->>Run: 外れた番号の再生を止める
    Run->>Run: 有効になった番号を合図の時刻で始める
    Run->>Out: 1 件だけ出す
```

- 面が隠れている間は `refresh` を呼ばない（今のまま）。`note_dressed` は隠れていても呼ぶので、隠れている間の付け外しも控えに残る。
- 合図が直前の刻みより遅れて届いたときも、開始の時刻は合図の時刻。置く絵は今の時刻のコマ（今の `refresh` と同じ）。

### 起点の決め方

| 始める語 | 開始の時刻 | 見送る条件 |
|---|---|---|
| `runonce`・先の 1 回 | 起点 | 起点から数えて既に 1 回判定した |
| `periodic` | 起点 ＋ 周期の倍数で最新のもの | その周を既に判定した・その時刻に再生中 |
| `talk` | 起点より後の文字を数えて区切りの文字が現れた時刻 | その時刻に再生中 |
| 抽選 | 毎秒の境目を越えた刻みの時刻（今のまま） | 再生中・着せ替えが無効（乱数を引く前に飛ばす） |
| `always` | その評価の時刻（着せ替えが変わった評価なら合図の時刻） | 既に再生中・`stop` で止めた印が在る・着せ替えが無効 |

**起点**は「見え始めた時刻」と「着せ替えが有効になった時刻」の遅い方で、`bind` を含まなければ見え始めた時刻そのもの。

### 着せ替えが無効の間の刻みの仕事（8.3）

無効の間も、その面の再生の一覧は毎刻み 1 回見る（単独の `always`・`runonce` を持つ面と同じ）。再生を始めず、乱数を引かず、絵の控えが変わらないので `Show` を出さない。したがって合成の作り直しは 0 回。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 動く組み合わせの表 | IntervalReader, TableCombination | `read_interval`, `CombinedInterval` | — |
| 1.2 | 語の順を問わない | IntervalReader | `read_interval` | — |
| 1.3 | 数値は末尾の 1 欄 | IntervalReader | `read_interval` | — |
| 1.4 | 数値の要らない組み合わせは後ろの欄を読まない | IntervalReader | `read_interval` | — |
| 1.5 | 小文字の完全一致 | IntervalReader | 語の表 | — |
| 1.6 | `sometimes`・`rarely` の確率 | TableCombination | 今の読み替え（2・4） | — |
| 1.7 | どの書き場所でも同じ | IntervalReader | `read_interval`（読む所は 1 か所） | — |
| 2.1 | 範囲の外は動かさず `warn!` | IntervalReader, TableCombination | `CombinationFault`, `warn_refused` | — |
| 2.2 | 数値の誤り | IntervalReader, TableCombination | `CombinationFault::BadNumber` | — |
| 2.3 | 数値の欄に語が続く形 | IntervalReader, TableCombination | `CombinationFault::WordAfterNumber` | — |
| 2.4 | pattern定義なし・待ちの合計 0 | TableCombination, ComposeRules | 今の `warn!` | — |
| 2.5 | 読み込み 1 回につき 1 回 | TableCombination | 表を組むときだけ出す | — |
| 2.6 | 動かさない animation は描かない・外形は今のまま | IntervalKind, ComposeRules | `needs_bind`, `is_bind_lottery` | — |
| 2.7 | 単独の語の記録は変えない | IntervalReader, TableCombination | `Interval::Other` の腕は今のまま | — |
| 3.1 | 有効な間の繰り返し | TopPlayback, PartPlayback | `LoopTrigger::Always` | — |
| 3.2 | 無効の間は 1 枚も描かない | ComposeRules, TopPlayback | `needs_bind` の門 | — |
| 3.3 | 有効になった時刻から | TopPlayback, PartPlayback, BindClock | `refresh(at)` | 入れ替え |
| 3.4 | 無効で止めて消す | TopPlayback, PartPlayback | `advance_top_plays`, `gate` | 入れ替え |
| 3.5 | 切り替えは単独の `always` と同じ | TopPlayback, PartPlayback | 今の経路 | — |
| 3.6 | `stop` の後の入れ直し | BindClock | 止めた印を捨てる | — |
| 4.1 | `bind+runonce` | StartJudge, BindClock | `Armed::origin` | 起点 |
| 4.2 | 二重の有効化で始め直さず絵も残す | BindClock | 既に在る番号は書き換えない・消えたコマを戻す | 入れ替え |
| 4.3 | 抽選の組み合わせ | TopPlayback, PartPlayback | 抽選の前の門 | 起点 |
| 4.4 | `bind+periodic` | StartJudge | `Armed::origin` | 起点 |
| 4.5 | `bind+talk` | StartJudge, BindClock | `BindOn::counted`, `TalkWindow::since` | 起点 |
| 4.6 | 無効の間は始めず・引かず・ためない | StartJudge, TopPlayback, PartPlayback | `origin` が `None` | 起点 |
| 4.7 | 無効で止めて消す | TopPlayback, PartPlayback | `advance_top_plays`, `gate` | 入れ替え |
| 4.8 | 最後のコマを残す | TopPlayback, PartPlayback, BindClock | 今の末尾の保持・消えたコマを戻す | 入れ替え |
| 4.9 | 待ちが効く | TableCombination, ComposeRules | 始める語の引き金・静止の手順は純 `bind` だけ | — |
| 5.1 | 1 回の後に抽選 | StartJudge | `once_first` | 起点 |
| 5.2 | 1 回の後にほかの語 | StartJudge | `once_first` | 起点 |
| 5.3 | 再生中は見送る | StartJudge, TopPlayback, PartPlayback | `Armed::commit` | 起点 |
| 5.4 | 部品が見え直したら 1 回 | PartPlayback | `has_word` の後始末 | — |
| 5.5 | `bind` なしの組み合わせ | TableCombination, StartJudge | `needs_bind = false` | 起点 |
| 6.1 | 一番上と部品で同じ | StartJudge, BindClock | 共有の `Armed` と控え | — |
| 6.2 | 同じ表示の更新で最初のコマ | TopPlayback, PartPlayback, BindClock | `refresh(at)` | 入れ替え |
| 6.3 | 1 つの命令の入れ替わり | TopPlayback, PartPlayback, BindClock | `on_bind` の 1 回の発行 | 入れ替え |
| 6.4 | 既定で有効な着せ替え | BindClock | 最初の評価の時刻を付ける | — |
| 6.5 | スコープごと | BindClock | 控えの鍵はスコープ | — |
| 6.6 | 見えない間の付け外し | BindClock, PartPlayback | 新しく有効になった番号の後始末 | — |
| 7.1 | 再生していない間は描かない | ComposeRules | `needs_bind` かつ純 `bind` でない | — |
| 7.2 | 外形が変わらない | ComposeRules | 外形は着せ替えとコマを読まない | — |
| 7.3 | `bind+always` の外形 | ComposeRules | `is_bind_lottery` が偽 | — |
| 7.4 | ほかの組み合わせの外形 | ComposeRules | `is_bind_lottery` | — |
| 7.5 | 呼び出し・`insert`・`base`・読み込みの警告 | ComposeRules, AtlasRule, TopPlayback, PartPlayback | `needs_bind` | — |
| 7.6 | オフラインの書き出し | OfflineSettle | `settle_time` | — |
| 8.1 | 今のシェルを変えない | IntervalKind, TopPlayback, PartPlayback, BindClock | `BindRandom` を残す・`has_bound` の門 | — |
| 8.2 | 1 つの命令の途中で外れた `bind+random` の絵を残す | BindClock | 消えたコマを戻す | 入れ替え |
| 8.3 | 無効の間は絵を作り直さない | TopPlayback, PartPlayback | 控えが変わらない | 無効の間 |
| 8.5 | `bind` を含まない animation の絵は着せ替えに従わない | BindClock | 消えたコマを戻す | 入れ替え |
| 8.4 | 依存を足さない | 全部 | `Cargo.toml` を変えない | — |
| 9.1 | 決定論のテスト | Testing Strategy | — | — |
| 9.2 | 今のテストと検体の直し | Testing Strategy | — | — |
| 9.3 | 実機の確かめ | 実機の確かめ | — | — |
| 9.4 | 台帳の `always` | 台帳と文書 | — | — |
| 9.5 | 台帳のほかの行 | 台帳と文書 | — | — |
| 9.6 | `COMPAT_ARCHITECTURE.md` §8 | 台帳と文書 | — | — |

## Components and Interfaces

| Component | 置き場 | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| IntervalReader | `areka-parsers/src/shell/interval.rs` | 欄を型へ読む | 1.*, 2.1〜2.3, 2.7 | — | Service |
| IntervalKind | `areka-parsers/src/shell/model.rs` | 見分けの唯一の持ち主 | 2.6, 7.*, 8.1 | — | Service |
| AtlasRule | `areka-emo-atlas/src/manifest.rs` | 着せ替えの絵の読み込みの警告 | 7.5 | IntervalKind (P0) | — |
| ComposeRules | `areka-emo-compose/src/` の 6 ファイル | 静止の絵・外形・部品の辺 | 2.4, 2.6, 3.2, 4.9, 7.1〜7.5 | IntervalKind (P0) | — |
| TableCombination | `areka-seriko/src/table.rs`・`table_combination.rs` | 引き金と印へ写す・記録 | 1.1, 1.6, 2.1〜2.7, 4.9, 5.5 | IntervalReader (P0) | Service |
| BindClock | `areka-seriko/src/looper_bind.rs`・`actor_bind.rs` | 有効になった時刻の控えと始め直し | 3.3, 3.6, 4.1, 4.2, 4.5, 4.8, 6.*, 8.2 | TableCombination (P0) | State |
| StartJudge | `areka-seriko/src/trigger.rs` | 起点と 3 語・先の 1 回の判定 | 4.1, 4.4〜4.6, 5.*, 6.1 | BindClock (P0) | Service |
| TopPlayback | `areka-seriko/src/looper*.rs` | 一番上の門 | 3.*, 4.*, 5.3, 6.2, 6.3, 7.5, 8.* | StartJudge (P0) | — |
| PartPlayback | `areka-seriko/src/parts*.rs` | 部品の門 | 3.*, 4.*, 5.3, 5.4, 6.*, 7.5, 8.* | StartJudge (P0) | — |
| OfflineSettle | `areka-seriko/src/settle.rs` | 書き出しの待ち時間 | 7.6 | TableCombination (P0) | Service |

### 読む所

#### IntervalReader・IntervalKind

```rust
#[non_exhaustive]
pub enum Interval {
    // 今の 7 つの腕はそのまま（BindRandom を含む）
    Combined(Box<CombinedInterval>),
    RefusedCombination(Box<RefusedCombination>),
}

pub struct CombinedInterval {
    pub bind: bool,
    pub once: bool,
    /// 始める語を単独で書いたときと同じ値（Combined・RefusedCombination は入らない）。
    pub word: Interval,
}

pub struct RefusedCombination {
    /// `interval` の語の後ろの欄を全部 `,` でつないだ元の綴り（数値の欄を含む）。
    pub spelling: String,
    pub fault: CombinationFault,
}

pub enum CombinationFault {
    EmptyWord,
    UnknownWord,
    DuplicateWord,
    AlwaysWithOther,
    NumberedWordsTwice,
    StartWordsTwice,
    WordAfterNumber,
    BadNumber,
}

impl Interval {
    pub fn needs_bind(&self) -> bool;
    pub fn is_always(&self) -> bool;
    pub fn is_bind_lottery(&self) -> bool;
}
```

**読み方の決まり**（`interval.rs` の `read_interval(fields)`。公開しない）

| 書き方 | 読んだ結果 |
|---|---|
| `bind+random,K`・`random+bind,K`（K は 1 以上） | `BindRandom { k }`（今の型） |
| `bind+always` | `Combined { bind, word: Other("always") }` |
| `bind+sometimes` | `Combined { bind, word: Other("sometimes") }` |
| `bind+runonce` | `Combined { bind, word: Runonce }`（`once` は偽。始める語が `runonce` だけ） |
| `bind+periodic,10` | `Combined { bind, word: Periodic { secs: 10 } }` |
| `bind+runonce+random,5` | `Combined { bind, once, word: Random { k: 5 } }` |
| `runonce+talk,3` | `Combined { once, word: Talk { n: 3 } }` |
| 上のどれにも当たらない `+` | `RefusedCombination` |
| `+` の無い語 | 今のまま。ただし `random`・`periodic`・`talk` の数値の欄が数として読めず `+` を含むときだけ `RefusedCombination`（`WordAfterNumber`） |

理由は上の列挙の順に調べ、最初に当たった 1 つを載せる（`bind+random,5+x` は「数値の後ろに語」と出る）。`random,+5` は今も数として読めるので変わらない。数値を取る語が無い組み合わせは、後ろの欄を見ない。

**見分けの決まり**

| 値 | `needs_bind` | `is_always` | `is_bind_lottery` |
|---|---|---|---|
| `Bind` | 真 | 偽 | 偽 |
| `BindRandom` | 真 | 偽 | 真 |
| `Other("always")` | 偽 | 真 | 偽 |
| `Combined` | `bind` の値 | `word` が `always` | `bind` かつ `once` でなく `word` が `random`・`sometimes`・`rarely` |
| `RefusedCombination` で語の欄がちょうど `bind+random` | 真 | 偽 | 真 |
| ほか | 偽 | 偽 | 偽 |

最後から 2 行目は、今 `BindRandom { k: 0 }` として外形と読み込みの警告に入っている `bind+random,0` を、絵が無く外形は今のまま（2.6）に保つためのもの。

**見分けている所の全部と、直し方**

| 場所 | 今の見分け | 直した後 |
|---|---|---|
| atlas `manifest.rs` `bind_only_paths` | `Bind`・`BindRandom` の写し | `needs_bind()` |
| compose `fold.rs` `normalize_animation` | `is_bind_interval` | `needs_bind()` |
| compose `plan.rs` 重ねる番号の選び | `bind` の種類で有効、または `always` | `needs_bind()` なら有効なときだけ、そうでなければ `is_always()` |
| compose `plan.rs` 無効の番号のコマを落とす所 | `BindRandom` だけ | `needs_bind()` かつ純 `Bind` でない |
| compose `plan.rs` コマの無い `always` の静止の絵 | `is_always_interval` | `is_always()` |
| compose `plan_extent.rs` 数える animation | `bind` の種類か `always` | `needs_bind() \|\| is_always()` |
| compose `plan_extent.rs` 全部の pattern か 1 つか | `always` か純 `Bind` なら全部 | `is_bind_lottery()` なら最小の 1 つ、ほかは全部 |
| compose `nesting.rs` 着せ替えの番号を集める絞り（195 行の付近） | `is_bind_interval` | `needs_bind()` |
| compose `nesting.rs` `bind_random_ids` | `BindRandom` だけ | 名前を `gated_bind_ids` に替え、`needs_bind()` かつ純 `Bind` でないもの全部 |
| compose `nesting.rs` `always_rest` | `is_always_interval` | `is_always()` |
| compose `nesting_step.rs` `always` の静止の辺 | 着せ替えを見ない | 番号が `gated_bind_ids` に在るなら有効なときだけ |
| compose `import.rs` `always` の `import` の静止 | `is_always_interval` | `is_always()` |
| compose `bind_steps.rs`・`import.rs`・seriko `table_calls.rs` の純 `Bind` | `Interval::Bind` だけ | 変えない（待ちを無視する静止の手順と `insert` は純 `bind` のもの・7.5） |
| seriko `table.rs` 語から引き金へ | `Interval` の `match` | 下の TableCombination |

漏れの防ぎ方は 2 つ。`Interval` のメソッドを `areka-parsers` の中の腕を全部書いた `match` にして、腕を足した人に決めさせる。差し替えの後、`areka-parsers` の外で `Interval::BindRandom` と `"always"` を見る所が seriko の表の変換だけになったことを検索で確かめる（テストを除く）。

### 再生の表

#### TableCombination

```rust
pub struct LoopAnimation {
    pub id: u32,
    pub trigger: LoopTrigger,
    /// 着せ替えが有効な間だけ動くか（`BindRandom` は引き金が自分で持つので偽）。
    pub needs_bind: bool,
    /// 見え始めに 1 回鳴らしてから `trigger` の決まりで続けるか。
    pub once_first: bool,
    pub frames: Vec<LoopFrame>,
}

impl LoopAnimation {
    /// `runonce`・`periodic`・`talk` の判定を通るか（先の 1 回を含む）。
    pub(crate) fn has_word(&self) -> bool;
    /// 着せ替えの条件を満たすか（要らなければ常に真）。
    pub(crate) fn dressed(&self, binds: &BindSet) -> bool;
}

impl AnimationTable {
    pub fn from_world(world: &EmoWorld) -> AnimationTable;
    /// `needs_bind` の animation を 1 本でも採ったか。
    pub(crate) fn has_bound(&self) -> bool;
}
```

- `Combined` は、`word` を今の変換へ渡して引き金を得てから印を付ける。`k == 0`・コマなし・待ちの合計 0 の `warn!` は今の文のまま通る（2.4）。待ちの合計が 0 の `bind+always` は表に載らず、静止の絵は合成が有効な間だけ描く。
- `RefusedCombination` は採らず、`warn!`（欄: `surface_id`・`animation_id`・`vocab`・`reason`）を 1 行出す。`reason` は平らな日本語の文（例: 「数値を取る語が 2 つ以上在る」「`always` につなげるのは `bind` だけ」「数値は組み合わせの末尾に書く」）。
- 採った組み合わせは `debug!` を 1 行（元の語と引き金）出す。`bind+random,数値` は新しい行を出さない（8.1）。
- 記録は表を組む関数の中だけで出す。シェルの表は読み込み 1 回に 1 つなので、2.5 の回数になる。
- バルーンの面の定義は areka が絵のファイル名から作る文（`areka-emo-present` の `synthetic_surfaces_txt`・element定義 1 行だけ）なので、バルーンの表に interval の語が来ることは無い。バルーン用の分岐は作らない。
- `is_continuous()` は `has_bound()` でも真になる。着せ替えの変化が必ず `refresh` を通るようにするため（抽選だけの `bind+sometimes` でも無効にした更新で絵が消える）。
- `trigger.is_word()` を見ている所（`top_kinds`・刻みと `refresh` の絞り・`arm_part`・`fire_part_triggers`・`judged_late`・`drop_transient_where`・`has_triggers` の集計）は、全部 `has_word()` に替える。

### 着せ替えの時刻

#### BindClock

```rust
pub(crate) struct BindOn {
    pub(crate) at: TimePoint,
    /// その時までに、その面が数え終えていた文字の数。
    pub(crate) counted: u64,
}
pub(crate) type BindsOn = BTreeMap<u32, BindOn>;

impl LoopRuntime {
    /// 着せ替えを変える命令の前に呼ぶ: 今の絵と有効な集合の控え（要らない表なら `None`）。
    pub(crate) fn before_dressing(&self, scope: &ActorKey, states: &ScopeStates) -> Option<BeforeDressing>;

    /// 着せ替えを変えた直後に呼ぶ。`at` は合図の時刻。面が隠れていてもよい。
    /// 途中で消えたコマを戻したときは、戻した絵の指令を返す。
    pub(crate) fn note_dressed(
        &mut self, scope: &ActorKey, at: TimePoint,
        before: Option<BeforeDressing>, states: &mut ScopeStates,
    ) -> Option<DisplayCommand>;
}
```

**State Management**

- 控えはスコープ → 番号 → `BindOn`。書くのは `looper_bind.rs` の 1 つの関数だけ。有効な番号の集合と比べ、外れた番号を消し、新しい番号に時刻を付ける。既に在る番号は書き換えない（4.2）。
- 新しく書く場所は 2 つ。① `on_bind` で全部のパーツを当てた後（合図の時刻）。② `refresh` の、面が見つかった直後（出来事の時刻）。② は、起動の既定とシェルの差し替えの後のため（6.4・どちらも最初の `\s` か差し替えの `refresh` を通る）。刻みの頭には足さない。
- **1 つの命令の途中で外れてまた入った番号**: 1 つしか選べないカテゴリで B が有効なとき、`\![bind,カテゴリ,,1]` はパーツを順に当てるので、B はいったん外れてまた入る。外れたときに `state.rs` の `drop_residual_frames` が B の残していたコマを取り除く。`note_dressed` は、命令の前後の両方で有効な番号のうち、その面の `needs_bind` の animation と `bind+random`（`BindRandom`）の animation と、着せ替えに従わない（`bind` を含まない）animation について、`before` に在って今は無いコマを戻し、`commit_pattern` で書く（4.2・4.8・8.2・8.5）。着せ替えに従わないものは、命令の後に番号が無効でも戻す。戻したときの指令を `on_bind` の `last_changed` の代わりに使うので、`refresh` が何も返さないときも戻した絵が出る。`state.rs` は触らない。
- コマを戻す所は、見えている面に、有効な番号で絵を出している animation（純 `bind` を除く）が在れば通す（`bind+random` だけのシェルでは `refresh` がすぐ戻るので、戻した指令がそのまま出る）。時刻を書いて古い印を捨てる所は、①② とも表が `has_bound()` のときだけ通す。今の部品の経路の中の呼び出しはその場所に残す。組み合わせの無いシェルでは控えの時刻が 1 つも変わらない（8.1）。
- **新しく有効になった番号の後始末**: その番号の `needs_bind` の animation についてだけ、止めた `always` の印・`runonce` の印・`periodic` の周（一番上と部品）・部品に残っている時計を捨てる。同じ番号でも `needs_bind` でない animation は触らない。再生中の時計を捨てたときは、着せ替えから外れて止めたときと同じ `info!` を残す。
- シェルの差し替えとスコープの削除では、今の `stop_slot_kind`・`retain_scopes` が控えを捨てる。

**Implementation Notes**

- Integration: `actor_bind.rs` に足すのは、控えを取る 1 行と `note_dressed` を呼ぶ数行。同じウェーブの `balloon-switch-missing-face` の持ち場ではない。
- Validation: 着せ替えを変える道が `on_bind` だけであることを、`apply_bind_directive` と `commit_bind` の呼び手の検索で確かめる。
- Risks: 部品が見えていない間に付け外しすると、次の始まりは「見えた時刻と有効になった時刻の遅い方」になる（一番上のサーフェスと同じ読み）。

#### StartJudge

```rust
impl Armed {
    /// 起点。隠れている、または着せ替えが要るのに無効なら `None`。
    pub(crate) fn origin(&self, anim: &LoopAnimation, binds_on: Option<&BindsOn>) -> Option<TimePoint>;

    pub(crate) fn next_starts_into(
        &self, anim: &LoopAnimation, now: TimePoint,
        talk: Option<&TalkWindow<'_>>, binds_on: Option<&BindsOn>, out: &mut Vec<TimePoint>,
    );

    /// 始めるなら、どの語で始まったか（記録に使う）。見送るなら `None`。
    pub(crate) fn commit(
        &mut self, anim: &LoopAnimation, at: TimePoint, playing: bool, binds_on: Option<&BindsOn>,
    ) -> Option<LoopTrigger>;

    pub(crate) fn forget(&mut self, animation_id: u32);
}
```

- `once_first` の animation は、まだ 1 回を判定していなければ起点を先頭に入れ、続けてつないだ語の開始の時刻を入れる。`commit` は、1 回の印が無ければ印を付けて `Runonce` を返し、在ればつないだ語を返す。`next_starts_into` の同じ時刻の重複を除く処理は、起点を入れた後に行う（起点へ丸めた `talk` の開始と先の 1 回が重なって、再生 1 つに記録が 2 行出るのを防ぐ）。再生中なら印と周だけを進めて `None`（5.3）。
- `log_fired` は `anim.trigger` でなく `commit` が返した語で文を選ぶ。先の 1 回は `runonce` と同じ `info!`、`talk` は `debug!` のまま。終わりと停止の記録の水準は、今のまま引き金（つないだ語）で決まる。
- **文字の数え（4.5）**: `TalkWindow` に `since`（その面が数え始めた時刻＝一番上の見え始め）を足す。数えの起点 `base` は、`on.at > since` なら `on.counted`、そうでなければ 0。区切りは `base + k × 数値` 文字目。`base = 0` で今の式と同じになるので、単独の `talk` は変わらない。部品も一番上の窓を借りるので同じ決まりになる。
- 着せ替えの合図が直前の刻みより遅れて届いたとき、その刻みで数え終えた文字は「有効になる前」に入る。文字の列は数えた分を捨てているため。今の単独の `talk` が、遅れて届いた `\s` で持つ決まりと同じで、ずれは遅れた刻みの間に現れた文字の数まで。

### 一番上と部品

#### TopPlayback

- **抽選**: 乱数を引く前に `dressed(binds)` を見て、偽なら飛ばす。`BindRandom` の腕はそのまま。
- **`always`**: `start_top_always` は `dressed` が偽のものを始めない。
- **進行**: `advance_top_plays` の「着せ替えから外れた再生を止める」判定を `always` の分岐より前へ動かし、`needs_bind` にも当てる。再生を捨て、コマと「消えている」の印を外し、今と同じ `info!` を残す。
- **`refresh` の頭のコマ**: 頭のコマを置く番号から、`needs_bind` で無効のものを外す。無効の間に呼ばれた再生は、同じ評価の中で絵に出ずに止まる（7.5・8.3）。`bind+random` の今の動きは変えない。
- 3 語の判定は StartJudge に `binds_on` を渡すだけ。

#### PartPlayback

- `gate` は、`dressed` が偽なら `Gate::Off` を返す。`Off` の時計を捨てる・進めない・書かないは今の経路。新しく見えた部品の 2 段目で頭のコマを置く所だけは今 `Off` を見ていないので、`needs_bind` のものに限って見る。
- 抽選と `once_first` を持つ animation は、部品がまだ構えられていない評価では抽選しない。1 段目の抽選が 2 段目の「先の 1 回」より先に始まるのを防ぐため。次の刻みから普通に抽選する。
- 見えなくなった部品の `once_first` の時計と引き金の状態は、単独の `runonce` と同じに捨てる（5.4）。
- `parts_walk.rs` の辺の起点: `AlwaysRest` の辺も、番号が `gated_bind_ids` に在るなら、着せ替えが有効になった時刻より前には成り立たないとする。純 `bind` の辺の今の扱いと同じ。表に載らない「待ちの合計が 0」の `bind+always` の先の部品にも効く。番号が在るかは compose の `NestTable` に足す 1 つの問い合わせ `is_gated_bind(surface, animation)` で聞く（`nesting_step.rs` も同じものを使う）。

### 書き出し

#### OfflineSettle

```rust
pub fn settle_time(table: &AnimationTable, surface_id: u32, binds: &BindSet) -> TimeSpan;
```

数えるのは、`runonce` か `once_first` を持ち、`dressed(binds)` が真の animation。先の 1 回の長さだけを数え、その後の抽選などは数えない。

`settle_surface` は、回す表の写しの中で `once_first` の animation の引き金を `Runonce` だけに替える。書き出しの最後の刻みは 1 回の終わりの時刻ちょうどなので、替えないと、長さが周期のちょうど倍数の `runonce+periodic,数値` で次の周が始まり、最後のコマの絵が失われる。

### 台帳と文書

- `assets.toml`: `always` を「実装済み」へ移す。`animation*.interval`・`runonce`・`periodic,数値`・`talk,数値`・`random,数値`・`sometimes`・`rarely`・`endtalk`・`starttalk`・`yen-e` の備考を今の動きへ直す。`endtalk`・`starttalk`・`yen-e` の状態と持ち主は変えない。
- `COMPAT_ARCHITECTURE.md` §8: 語の順・組める範囲・動かさない組み合わせの記録・外形・2 つ目からの `base`・`stop` の後の入れ直し・見えない間に付け外しした部品の起点（見えた時刻と有効になった時刻の遅い方）を、正典の 2 つの節の出どころと一緒に載せる。「`bind+always` は駆動しない」「`is_always_interval`」「止めた `always` は面を出し直すまで止まったまま」の記述を直す。

## Error Handling

| 出来事 | 応じ方 | 記録 |
|---|---|---|
| 範囲の外の組み合わせ・数値の誤り | その animation だけを採らない。ほかは動く | `warn!` 1 行（読み込みのときだけ） |
| pattern定義なし・待ちの合計 0 | 単独の語と同じ | 今の `warn!` |
| 再生の間に着せ替えが無効になった | 再生を止めて絵を消す | 今の `info!` |
| 無効の間に呼ばれた | 絵に出さずに止める | 今の `info!` |

落ちる経路は作らない。読み方は必ずどれかの `Interval` を返す。

## Testing Strategy

全部、注入した時刻と決まった乱数で回す。GPU・実時間の待ちは使わない。テストは兄弟のファイルに置く。

### 単体

- 読み分け: 要件 1.1 の表の各行、語の順の入れ替え、要件 2.1〜2.3 の例の全部と理由、2.7 の単独の語が今のままであること（1.1〜1.5, 2.1〜2.3, 2.7）。
- 書き場所 3 つ（`surface*`・`surface.append*`・旧書式）で同じ値になること（1.7）。
- 見分けの表の各行（2.6, 7.3, 7.4）。
- 引き金の判定: 起点 2 通りの大小、無効の間に過ぎた周期と文字をためないこと、先の 1 回 → つないだ語、再生中の見送り、`base` が 0 のときに今の式と同じ答えになること（4.1, 4.4〜4.6, 5.1〜5.3）。
- 表の記録: 1 回だけ出ること、欄に元の綴りが在ること（2.4, 2.5）。

### 結合（seriko の刻みと着せ替えの合図）

- `bind+always`: 無効で 0 枚、有効にした合図の `Show` に最初のコマ、無効の合図で消える、`stop` の後の入れ直し（3.1〜3.6, 6.2）。
- `bind+runonce`: 入れ直しで 1 回、二重の有効化で 0 回、末尾のコマがほかの番号の変化では残ること（4.1, 4.2, 4.7, 4.8）。
- 1 つの命令の入れ替わりで発行が 1 件（6.3）。1 つしか選べないカテゴリ全体を有効にする命令で、前から有効な `bind+runonce` の最後のコマが残り、始め直しが 0 回であること（4.2, 4.8）。同じ命令で、`bind+random,数値` だけのシェルでも、再生中のコマと残していた最後のコマが 1 件の `Show` に載っていること（8.2）。既定で有効・スコープ違い（6.4, 6.5）。
- 隠れている面・見えていない部品での付け外し、部品の見え直し（5.4, 6.1, 6.6）。
- `bind+sometimes` の無効の間に乱数を 1 つも引かないこと。`bind+random,K` だけのシェルで、乱数の順と記録の件数が今のテストのまま通ること（4.3, 4.6, 8.1）。
- 無効の間の刻みで `Show` が 0 件（8.3）。

### 合成

- 静止の絵・外形・部品の辺を、有効と無効の両方で（3.2, 7.1〜7.5）。`bind+random,0` の外形が今と同じこと（2.6）。
- `settle_time` と書き出しの絵。1 回の長さが周期のちょうど倍数の `runonce+periodic,数値` を含む（7.6）。

### 実機の確かめ（9.3）

1. emo2 をワークツリーの `target\` の下へ写し、シェルの `descript.txt` に着せ替えの部品 2 つ（`bind+always` 用と `bind+runonce` 用の番号と名前）を足し、`surfaces.txt` に同じ番号の animation を足す。コマは emo2 に在るサーフェスを指し、待ちは 500 ミリ秒以上にして写しで見分けられるようにする。動かさない組み合わせも 1 つ足す。
2. 記録を取りながら areka を起動し、台本 `\![bind,カテゴリ,パーツ,1]` と `…,0]` を順に送る。
3. 示すもの: 有効の直後・途中・無効の後の絵と、「bind 適用」・`runonce` を鳴らした・再生を停止した・動かさない組み合わせの `warn!`（起動 1 回に 1 行）の記録。

## Performance & Scalability

- 組み合わせを書いていないシェルに足す仕事は、表の真偽 1 つを見る分だけ。
- 無効の間は、単独の `always`・`runonce` を持つ面と同じだけ毎刻み見る。合成・乱数・確保は 0（再生の一覧を見るだけ）。面を丸ごと飛ばす工夫は、要件が求めていないので入れない。

## 後の語の足し方

`shell-hover-animation` の `hover+runonce,名前` は、語の表と値の読み方（末尾の 1 欄）に `hover` を足し、`Combined` の `word` か印を 1 つ増やせば入る。`+` でつなぐ・語の順を問わない・値は末尾に 1 つ、の 3 つは変わらない。この spec では `hover` は知らない語として `warn!` になる。先回りの口は作らない。

## 作業の見立て

タスクは 13 本の見込み（上限 30）。順は番号のとおりで、2・3・4・5 は 1 の後に並べてよい。12 と 13 は 11 の後。

1. 読む所の型・読み方・見分けとテスト
2. atlas・compose の見分けの差し替えとテスト（外形・静止の絵）
3. compose の部品の辺とテスト・検体の直し
4. `parts.rs` の分割（動きを変えない）
5. seriko の表・記録
6. 引き金の判定（起点・先の 1 回・文字の数え）
7. 控えと始め直し（`looper_bind.rs`・`actor_bind.rs`）
8. 一番上の門と刻み・`refresh`
9. 部品の門と起点
10. 一番上と部品の結合のテスト
11. 書き出し
12. 台帳・報告・`COMPAT_ARCHITECTURE.md`
13. 実機の確かめ

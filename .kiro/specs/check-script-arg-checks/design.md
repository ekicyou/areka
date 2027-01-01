# Design Document: check-script-arg-checks

> 2026-12-23・main `4a5ba9d` のコードを読んで書いた。この環境（Linux）では Windows 向けのクレートを組み立てられないので、コードもテストも動かしていない。動かさないと分からない値は「Windows で確かめること」に、仮の答えと外れたときに直す所を書いた。

## Overview

**Purpose**: MCP のツール `check_script` と strict の再生が、`\!`・`\j`・`\f`・`\_l` の引数の誤りも知らせるようにする。

**Users**: 台本を作る AI エージェントとゴーストの作者が、再生する前に、動かない引数に気付くために使う。

**Impact**: 検出点を 4 個足し（16 個から 20 個）、判定の口 `StrictJudges` に引数を渡す関数を 2 つ足す。受け口の中や上のクレートに在る引数の判定を `areka-runtime` の純粋な関数へ移し、受け口と検査が同じ関数を呼ぶ形にする。再生の働きと受け口の記録は変えない。

### Goals

- 要件 2 の表の 11 行の誤りを、`check_script` と strict の再生が同じ種類・位置・綴り・文面・順で返す。
- 受けるか断るかを決める関数を、受け口と検査で 1 つにする。
- 受け口の記録（水準・出所・文・欄）を 1 字も変えない。

### Non-Goals

- 引数の読み方・置き換える値・断る条件の変更。
- 再生のときの状態で決まる誤りの診断（要件 3）。
- 受け手の表 `ConsumerLedger` の行の追加と、未対応の引数の実装。
- MCP のツールの定義（説明の英文）の変更。今の文 `unreadable arguments`・`accepts but ignores` で足りる。

## Boundary Commitments

### This Spec Owns

- 検出点 `ArgumentsRefused`・`ArgumentsDefaulted`・`ArgumentsPartlyIgnored`・`ArgumentsUnsupported` と、足す 2 つの文面。
- 受け口の判定の答えを 4 つの検出点へ写す対応（`strict_args.rs`）と、「未対応」と呼ぶ ukadoc の語の一覧。
- 引数の判定の置き場の移動（切替・更新・インストール・開く系）。
- `doc/ssp-mcp/areka-tools.md` の ⑶・⑷・⑺ のうち引数に関わる所と、移した関数の置き場を書いた文書の行。
- テスト `omitted_or_matching_name_answers_with_the_running_ghost` の直し。

### Out of Boundary

- 受け口の自己選別・送り出し・記録の文。
- 移す関数の中身（読み方・断りの種類）。例外は、受け口の中の判定を関数に取り出すことだけである。
- `ConsumerLedger::canonical` の行。
- ⑷ に並べる「引数を診ない `\!`」の診断。
- `font-size-keywords`・`script-impact-tiers`・`range-choice-tag`・`mcp-shiori-query`・`tasktray-minimize` の範囲。

### Allowed Dependencies

- 向きは今のまま `areka` → `areka-session` → `areka-runtime` → `areka-placement`・`areka-seriko`・`areka-emo-text` → `areka-sakura` → `areka-parsers` とする。左から右へだけ引く。
- `Cargo.toml` は変えない。新しい依存は無い。
- 新しい 5 つのファイル（`strict_args.rs`・`change_args.rs`・`update_args.rs`・`install_args.rs`・`open_args.rs`）は、World・ファイル・OS・記録に触れない純粋な関数だけを持つ。`std::path::Path::is_absolute` は字面だけを見るので使ってよい。

### Revalidation Triggers

- `StrictJudges` の関数を増減したとき（実装は本番 1 つとテスト 7 つ）。
- `DetectionPoint` の数か名前を変えたとき（⑺ の表・`strict_tests.rs`）。
- 対象のタグの判定の関数が新しい答えの枝を持ったとき（`strict_args.rs` の網羅の `match` がコンパイルで止める）。
- `ConsumerLedger` に行を足したとき（⑷ の一覧のテストが赤になり、診るか診ないかを決めることになる）。
- `tasktray-minimize` が `minimize` に対応したとき（`UNSUPPORTED_WINDOW_STATE` と ⑶ の該当行から `minimize` を外す）。
- `font-size-keywords` が `\f[height,…]` の語を実装するとき（`look_class.rs` の分類を引き直す）。

## Architecture

### Existing Architecture Analysis

- `check_script` の `diagnose` と strict の `compile_strict` は、同じ `StrictJudges` に尋ね、同じ `DetectionPoint` を積む。どちらも 1 つの命令に点を何度でも積める（アンカーが既に 2 件積む）。
- strict の控えは、台本を解釈する段（talk スレッド）で取られ、受け口には触れない。窓の有無にも依らない。
- `ArekaStrictJudges`（`areka-runtime`）が本番の実装である。strict は `runtime_boot_options` から、`check_script` は `job` から、同じ `canonical()` で作る。
- 引数の判定は、`areka-runtime` より下に在るもの（移動・重なり・着せ替え・文字）と、上に在るもの（`areka` の更新・インストール、`areka-session` の開く系）と、受け口の中に在るもの（切替・`\![open,readme,…]`・インストールの余り）に分かれている。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Diagnose[check_script diagnose] --> Points[command_points in strict]
    Compile[compile_strict] --> Points
    Points --> Judges[StrictJudges]
    Judges --> Areka[ArekaStrictJudges]
    Areka --> StrictArgs[strict_args]
    Areka --> LookClass[look_class]
    StrictArgs --> PureArgs[change update install open args]
    StrictArgs --> LowerParsers[move zorder bind cursor windowstate parsers]
    Sinks[cue sinks] --> PureArgs
    Sinks --> LowerParsers
    TextLayer[text layer] --> FontApply[apply_font_tag]
    LookClass --> FontApply
```

**Architecture Integration**:

- **選んだ形**: 判定を `areka-runtime` へ下ろし、元の場所から再輸出する（research.md の案 A）。判定を作る所が `canonical()` 1 つのままなので、strict と `check_script` が別の判定を持つ余地が無い。上から渡す形（案 B）は、渡し忘れると無言で 0 件になるので採らない。
- **保つ形**: 受け口は動かさない。記録の出所（tracing の `target`＝モジュールの道）は記録を書くファイルで決まるので変わらない。
- **新しい部品の理由**: `ArgFaults` は 1 つのタグの誤りを真偽 4 つで持つ。同じ組が 2 件になることも、並びが変わることも、型の上で起きない（要件 1.6）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 言語 | Rust（ワークスペースの版のまま） | 判定・検出点・テスト | 新しい依存は無い |
| 記録 | tracing（既存） | 受け口の記録・strict の記録 | 宛先も形も変えない |
| テスト | `log-capture-kit`・`areka-runtime` の `test-support`（既存） | 記録の固定・再生の足場 | `Cargo.toml` は変えない |

## File Structure Plan

行数は `wc -l` の今の値と見込みである。上限は 1 ファイル 1,000 行（`file_length_guard_test.rs`）である。

### 新しいファイル

```
crates/
├── areka-runtime/src/
│   ├── strict_args.rs          # 判定の答え → ArgFaults の対応と「未対応」の語の一覧（約 230）
│   ├── strict_args_tests.rs    # 対応の全部の枝・要件 3 の 0 件（約 330）
│   ├── change_args.rs          # \![change,…] の引数の判定（約 60）
│   ├── update_args.rs          # 更新の 3 つの引数の判定と要求の型（update_cue.rs・update/mod.rs から移す・約 170）
│   ├── install_args.rs         # \![execute,install,…] の引数の判定（judge.rs から移す・約 95）
│   └── open_args.rs            # 開く系の引数の判定と行き先の型（destination.rs から移す・約 260）
├── areka-emo-text/src/
│   └── look_class.rs           # \f の分類（look.rs から移す・約 75）
└── areka/src/
    ├── mcp/check_script_judge_arg_tests.rs        # 要件 2 の表の赤と緑・要件 3 の 0 件（約 300）
    └── runtime_tests/script_arg_effect_tests.rs   # 同じ台本を再生して働きの有無を見る（約 380）
```

**開く系の判定の今の場所（`link-context-copy` からの申し送り・2026-12-31）**: `crates/areka-session/src/readme/destination.rs` は無くなり、判定は `crates/areka-runtime/src/link_destination.rs`（テストは `link_destination_tests.rs`）に在る。行き先の型（`OpenKind`・`Rejection` を含む）と `link_destinations` は `pub` で、`areka-session` の `readme/` と `areka-runtime` の `link_text.rs` が使う。`strip_prefix_ci` は `link_text.rs` も使うので `pub(crate)` である。この文書の `destination.rs` の記述は、移す前の姿を指す。`open_args.rs` を作るか、`link_destination.rs` に関数を足すかは、実装の前にこの spec で決める。

`change_args.rs`・`update_args.rs`・`install_args.rs`・`open_args.rs` に兄弟のテストは作らない。今の `update_cue_tests.rs`・`judge_tests.rs`・`destination_tests.rs`・`change_cue_tests.rs`・`switch_cue_tests.rs` が再輸出を通して同じ関数を確かめ続ける。

### 変えるファイル

| ファイル | 今 → 見込み | 変えること |
|---|---|---|
| `crates/areka-sakura/src/strict.rs` | 250 → 約 350 | 文面 2 つ・検出点 4 個・`ArgFaults`・`StrictJudges` の関数 2 つ・`command_points` |
| `crates/areka-sakura/src/compile.rs` | 667 → 約 680 | `Tracer::command` を `command_points` へ替え、`Cursor` の腕で `cursor_args` を控える |
| `crates/areka-runtime/src/strict_judges.rs` | 49 → 約 65 | 2 つの関数の実装・`FontClass::BadValue` の写し・説明の書き直し |
| `crates/areka-runtime/src/lib.rs` | 787 → 約 798 | 5 つのモジュールの宣言 |
| `crates/areka-runtime/src/change_cue.rs` | 125 → 約 115 | 判定を `parse_change_args` へ。記録はそのまま |
| `crates/areka-runtime/src/switch_cue.rs` | 124 → 約 115 | 同上 |
| `crates/areka-runtime/src/window_state_cue.rs` | 169 → 169 | `parse_window_state` と `ParsedWindowState` を `pub(crate)` にする |
| `crates/areka-runtime/src/move_cue.rs` | 724 → 725 | `mod args` の `MoveNote` を `pub(crate) use` で出す（`strict_args.rs` が網羅の `match` で使う） |
| `crates/areka-seriko/src/bind.rs` | 594 → 約 602 | 公開の関数 `bind_args_malformed` |
| `crates/areka-seriko/src/lib.rs` | — | 上の再輸出 1 行 |
| `crates/areka-emo-text/src/look.rs` | **983** → 約 945 | `FontClass` と `classify_font_tag` を子へ移し、`pub use` する。`FontTagFailure` の説明を直す |
| `crates/areka-emo-text/src/lib.rs` | 702 → 約 703 | 純粋層の一覧 `PURE_SOURCES` に `look_class.rs` を足し、数を 122 → 123 にする |
| `crates/areka-session/src/readme/destination.rs` | 246 → 約 40 | `open_args` の再輸出と `link_destinations` だけを残す |
| `crates/areka-session/src/readme/readme_cue.rs` | 176 → 約 178 | `\![open,readme,…]` の判定を `classify_readme` へ |
| `crates/areka/src/install/judge.rs` | 301 → 約 235 | `ScriptRequest`・`ScriptRefusal`・`script_request`・`is_http` を移し、再輸出する |
| `crates/areka/src/install/install_cue.rs` | 160 → 約 158 | 余りの引数を `unread_arguments` から得る |
| `crates/areka/src/update/mod.rs` | 267 → 約 240 | `TargetKind`・`RawUpdateRequest`・`CURRENT_ALL` を再輸出にする |
| `crates/areka/src/update/update_cue.rs` | 210 → 約 110 | `parse_update_command` を再輸出にする。`Refusal`・`Parsed` はテストだけが名前で使うので `#[cfg(test)]` で再輸出する |
| `crates/areka/src/mcp/check_script_judge.rs` | 155 → 約 160 | `command_points` を使い、`Cursor` の腕を足す |
| `doc/ssp-mcp/areka-tools.md` | 507 → 約 560 | ⑶・⑷・⑺（「文書」の節） |
| `doc/compat-architecture.md`・`doc/ukadoc-coverage/ledger/sakura-script.toml` | — | 移した関数の置き場を書いた行のパスだけ（「文書」の節） |
| `.kiro/steering/structure.md` | — | Runtime Crate の節に「上の層の受け口が使う引数の判定は `*_args.rs` に置く」を 1 行 |

テストのファイルの変更は「Testing Strategy」に書く。`look_class.rs` を足すので、実装するときは roadmap の「1 ウェーブに 1 本だけの席」の ⑵（emo-text に新しいソースファイルを足す spec）を使う。

## System Flows

1 つの `\!` を検査する流れは次のとおり。strict の再生も同じ関数 `command_points` を通る。

```mermaid
flowchart TB
    Tag[command tag] --> Handled{handled by ledger}
    Handled -->|no| Unhandled[CommandUnhandled only]
    Handled -->|yes| Choice[ChoiceTimeoutUnreadable if any]
    Choice --> Args[command_args]
    Args --> Faults[ArgFaults]
    Faults --> Order[refused defaulted partly unsupported]
```

- 誰も拾わない組では `command_args` を呼ばない（要件 1.8）。この決まりは `command_points` の 1 か所だけに置く。
- `\![set,choicetimeout,…]` は対象のタグではないので、`command_args` は「誤りなし」を返す。同じ文面が 2 件並ぶことは無い。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 位置と綴りつきの診断 | `diagnose`・`command_points` | `push_point` | 検査の流れ |
| 1.2, 1.3, 1.4, 1.5 | 4 つの呼び名と種類・文面 | strict の語彙 | `DetectionPoint::kind`・`message` | — |
| 1.6 | 1 組 1 件・固定の順 | strict の語彙 | `ArgFaults::points` | 検査の流れ |
| 1.7 | 誤りが無ければ 0 件 | `strict_args` | `ArgFaults::NONE` | — |
| 1.8 | 誰も拾わない組は今のまま | strict の語彙 | `command_points` | 検査の流れ |
| 1.9 | 種類は 7 つのまま・ほかの診断は不変 | strict の語彙・文書 | `kind`・`command_point` | — |
| 1.10 | 何もさせない・計算の量 | `strict_args`・`look_class` | 純粋な関数だけ | — |
| 2.1 | 表の 11 行 | `strict_args`・`look_class` | 「判定の答えと検出点の対応」の表 | — |
| 2.2 | 受け口と同じ判定 | `*_args.rs`・受け口 | 各判定の関数 | 部品の図 |
| 2.3 | 記録の無い受け入れは 0 件 | `strict_args` | 同上の表の注意 | — |
| 2.4 | 全部断られたら 1 件 | `strict_args` | 「未対応」の語の一覧 | — |
| 3.1 | 状態で決まる誤りは 0 件 | `strict_args` | 字面だけを読む関数 | — |
| 3.2 | `\f[height,…]` の相対 | `look_class` | `classify_font_tag` | — |
| 3.3 | `\_l` の有限でない結果 | `strict_args` | `cursor_faults` | — |
| 4.1, 4.2 | strict と検査が同じ | `compile_strict`・`diagnose` | `command_points`・`cursor_args` | 検査の流れ |
| 4.3 | strict 偽では残さない | `compile_strict` | 控えの連れ `Tracer` が居ない（今のまま） | — |
| 4.4 | 要件 3 は strict でも 0 件 | `ArekaStrictJudges` | 判定が 1 つ | — |
| 4.5 | 窓の無いゴーストでも同じ | `diagnose`・`compile_strict` | 事実に依らない腕 | — |
| 5.1 | 再生と記録は不変 | 受け口・`*_args.rs` | 「記録が変わらないことの根拠」 | — |
| 5.2, 5.3 | 記録の固定 | 受け口のテスト | 「先に固定する記録」 | — |
| 6.1, 6.2, 6.3, 6.4 | 文書 | `areka-tools.md` | 「文書」 | — |
| 7.1, 7.6 | 赤と緑・要件 3 の 0 件 | `check_script_judge_arg_tests.rs`・`strict_args_tests.rs` | — | — |
| 7.2 | 再生での働き | `script_arg_effect_tests.rs` | 「働きを見る足場」 | — |
| 7.3, 7.4, 7.5 | 文書との突き合わせ・混ざった台本 | `strict_judges_tests.rs` | 「⑶ の行と場合の対応」 | — |
| 7.7 | 今のテスト | 全部 | 「期待を変えるテスト」 | — |
| 8.1, 8.2, 8.3, 8.4, 8.5 | ときどき赤になるテスト | `check_script_tests.rs` | `dispatch_and_wait` | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| strict の語彙 | `areka-sakura` | 検出点・文面・誤りの組・判定の口 | 1.1–1.9, 4.1 | なし | Service |
| 台本の解釈と診断 | `areka-sakura`・`areka` | 点を積む 2 か所 | 1.1, 1.8, 4.1–4.5 | strict の語彙（P0） | Service |
| `strict_args` | `areka-runtime` | 判定の答えを誤りの組へ写す | 1.7, 1.10, 2.1–2.4, 3.1, 3.3 | 各判定の関数（P0） | Service |
| 引数の判定の 4 ファイル | `areka-runtime` | 受け口と検査が共有する純粋な関数 | 2.2, 5.1 | `areka-parsers`（P1） | Service |
| `look_class` | `areka-emo-text` | `\f` の分類 | 2.1, 3.2 | `apply_font_tag`（P0） | Service |
| `bind_args_malformed` | `areka-seriko` | 着せ替えの引数の断り | 2.1 | `parse_bind_directive`（P0） | Service |
| 受け口 | `areka-runtime`・`areka-session`・`areka` | 判定を呼び、今の文で記録する | 5.1–5.3 | 引数の判定（P0） | — |
| 文書 | `doc/` | ⑶・⑷・⑺ | 6.1–6.4 | — | — |

### strict の語彙（`crates/areka-sakura/src/strict.rs`）

```rust
pub const MSG_REFUSED: &str =
    "the argument is missing or unreadable; playback ignores this tag";
pub const MSG_PARTLY_IGNORED: &str =
    "part of the arguments is unknown or unused; playback ignores that part";

/// 1 つのタグの引数の誤りの組（同じ種類と文面は 1 件にまとまる）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ArgFaults {
    /// 断り: 再生はこのタグの働きを行わない。
    pub refused: bool,
    /// 置き換え: 読めない引数を既定の値にして働く。
    pub defaulted: bool,
    /// 一部を読まない: 使わない引数を残して働く。
    pub partly_ignored: bool,
    /// 未対応: 正典に在るが areka がまだ受けない。
    pub unsupported: bool,
}

impl ArgFaults {
    pub const NONE: ArgFaults;
    pub const REFUSED: ArgFaults;
    pub const UNSUPPORTED: ArgFaults;
    /// 断り → 置き換え → 一部を読まない → 未対応 の順の検出点。
    pub fn points(self) -> impl Iterator<Item = DetectionPoint>;
}

pub trait StrictJudges: Send + Sync {
    fn command_handled(&self, name: &str, first: Option<&str>) -> bool;
    /// `\f` の引数の分類。診ないものは None。
    fn font(&self, args: &[String]) -> Option<DetectionPoint>;
    /// 誰かが拾う `\!` の引数の誤り（`command_handled` が真の組だけで呼ぶ）。
    fn command_args(&self, name: &str, args: &[String]) -> ArgFaults;
    /// `\_l[x,y]` の引数の誤り。
    fn cursor_args(&self, x: &str, y: &str) -> ArgFaults;
}

/// `\!` 1 つの検出点の列。`compile_strict` と `check_script` の両方がこれだけを呼ぶ。
pub fn command_points(
    judges: &dyn StrictJudges,
    name: &str,
    args: &[String],
    choice_timeout: Option<ChoiceTimeoutDirective>,
) -> impl Iterator<Item = DetectionPoint> + use<>;
```

足す検出点と種類・文面:

| 点（`ALL` の末尾にこの順で足す） | 種類 | 文面 | 要件の呼び名 |
|---|---|---|---|
| `ArgumentsRefused` | `unreadable_argument` | `MSG_REFUSED` | 断り |
| `ArgumentsDefaulted` | `unreadable_argument` | `MSG_DEFAULTED`（今の定数） | 置き換え |
| `ArgumentsPartlyIgnored` | `unreadable_argument` | `MSG_PARTLY_IGNORED` | 一部を読まない |
| `ArgumentsUnsupported` | `ignored` | `MSG_IGNORED`（今の定数） | 未対応 |

- 事前条件: `command_args` は拾われる組でだけ呼ばれる。違反しても panic せず、答えが使われないだけである。
- 事後条件: `command_points` は `command_point`（今のまま残す）の答えの後に `ArgFaults::points` を続ける。`CommandUnhandled` のときは 1 件だけになる。
- 新しい 2 つの関数に既定の実装を付けない。書き忘れをコンパイルで止めるためである。テストの偽物 7 つのうち、覆いの `ThreadJudges` は中の判定へ渡し、`FakeJudges` はテスト用の組を返し、ほかの 5 つは `ArgFaults::NONE` を返す。
- 口を 2 つに分けたのは、`\_l` が名前と引数の列ではなく `x`・`y` で届くからである。`\f` の「断り」は、今の `font` が `ArgumentsRefused` を返せば足りる。
- 文面は `:` を含まない（記録の本文で最初の `: ` までが文面になる約束）。

### 台本の解釈と診断

- `compile.rs` の `Tracer::command` は `command_points` の列を順に `find` へ渡す。`Cursor` の腕は、合図を積んだ後に `cursor_args(x, y).points()` を渡す。`compile`（strict でない再生）では `Tracer` が居ないので何も呼ばない。
- `check_script_judge.rs` の `GenericCommand` の腕は `command_points` の列を `push_point` へ渡す。`Cursor { x, y }` は「診るものの無い命令」の腕から外し、`cursor_args` の腕にする。
- `\+`・`\_+` は `change` の `GenericCommand`（引数 `ghost,random`・`ghost,sequential`）として届くので、名前が在り、0 件になる。
- `check_script` の `kind_of` は点の種類の綴りで引くので、変えない。

### `strict_args`（`crates/areka-runtime/src/strict_args.rs`）

```rust
/// 拾われた `\!` の引数の誤り。対象でないタグは NONE。
pub(crate) fn command_faults(name: &str, args: &[String]) -> ArgFaults;
/// `\_l[x,y]` の引数の誤り。
pub(crate) fn cursor_faults(x: &str, y: &str) -> ArgFaults;
```

`ArekaStrictJudges` は、`command_args` を `command_faults` へ、`cursor_args` を `cursor_faults` へそのまま渡す。

#### 判定の答えと検出点の対応

受けるか断るかは「判定の関数」の答えだけで決める。「語の一覧」は、断られた語か読み飛ばされた語を「未対応」と呼ぶかどうかにだけ使う。

| # | タグ | 判定の関数（受け口も呼ぶ） | 答え → 誤り |
|---|---|---|---|
| 1 | `move`・`moveasync` | `move_cue::parse_move_command(name, 0, args)` | `Cancel` → なし。`notes` の 1 件ごとに: `UnparsableAxis`・`UnknownRefWord`・`Timed(UnparsableDuration・UnreadableEasing・UnknownEase)` → 置き換え。`MalformedArg`・`UnknownKey`・`UnknownOption`・`DuplicateKey`・`Timed(EaseOverridden・DuplicateTime)` → 一部を読まない（`DuplicateTime` は `\![move]` からは出ないが、網羅の `match` のために写す）。`OtherGhostBase` → なし（解く段だけが作る） |
| 2 | `set,zorder` | `areka_placement::zorder_group_ledger::parse_zorder_tokens(&args[1..])` | `Err` → 断り。`Ok` → なし |
| 3 | `bind`・`bind-noevent` | `areka_seriko::bind_args_malformed(args)` | 真 → 断り |
| 4 | `\f` | `look::classify_font_tag(args)`（`font` が呼ぶ） | `BadValue` → `ArgumentsRefused`。ほかは今のまま |
| 5 | `\_l` | `parse_cursor_coord` → `resolve_cursor_axis`（軸ごと） | `Err(Unparsable)`・`Err(CenterAxisMismatch)` → 置き換え。`Err(NonFinite)`・`Ok` → なし |
| 6 | `updatebymyself`・`update`・`updateother` | `update_args::parse_update_command(name, args)` | `Err(Option { found })` → `found` が更新オプションなら未対応、それ以外は断り。`Err(UnknownTarget { found })` → `platform` なら未対応、それ以外は断り。`Err(NoTargets)` → 引数が 1 つ以上在り、その全部が未対応の指定なら未対応、それ以外は断り。`Ok` の `ignored` の 1 件ごとに → 未対応の指定なら未対応、それ以外は一部を読まない |
| 7 | `execute,install` | `install_args::script_request(&args[1..])`・`unread_arguments` | `Err(UnsupportedKind { found })` → 語の一覧に在れば未対応、それ以外は断り。ほかの `Err` → 断り。`Ok` で `unread_arguments` が空でない → 一部を読まない |
| 8 | `change,ghost` | `change_args::parse_change_args(args)` | `None` → 断り。`unknown_options` が空でない → 一部を読まない |
| 9 | `change,shell`・`change,balloon` | 同上 | 同上 |
| 10 | `open,readme` | `open_args::classify_readme(args)` | `Err(extra)` → `extra[0]` が語の一覧に在れば未対応、それ以外は断り |
| 10 | `open,file` ほか 5 つ・`\j` | `open_args::classify(name, args)` | `None`・`Some(Ok)` → なし。`Some(Err)` の `UnsupportedStore(kind)` → 語の一覧に在れば未対応、それ以外は断り。`MissingArgument`・`UnknownJumpId` → 断り |
| 11 | `set,windowstate` | `window_state_cue::parse_window_state(name, args)` | `Unrecognized { value }` → `minimize` なら未対応、それ以外は断り。`Directive { extra }` で `extra` が空でない → 一部を読まない。`NotMine` → なし |

注意:

- 1 行目の `scope` は読みの記録に影響しないので 0 を渡す。`\![move,0,0,0,scren]` の `scren` はほかのゴーストの名前として読まれ、0 件になる（要件 3.1）。
- 5 行目の基点には、どの値も有限の仮の値（基点 0・文字の高さ 1・行送り 1・画像 0）を使う。`Unparsable` と `CenterAxisMismatch` は基点を見る前に決まるので、仮の値は答えに影響しない。
- 11 個の `match` は網羅で書き、`_` でまとめない。判定に枝が増えたときにコンパイルで止めるためである。
- 断られたときは `REFUSED` か `UNSUPPORTED` のどちらか 1 つだけを返す（要件 2.4）。

#### 「未対応」の語の一覧

ukadoc を 2026-12-23 に引いて確かめた。どれも書かれたままの綴りと比べる（大文字小文字を区別する）。

| 定数 | 語 | 使う所 |
|---|---|---|
| `UPDATE_OPTIONS`（`update_args.rs` に今在るもの） | `checkonly`・`testonly`・`recovery`。そのままの語と、`--option=` の後ろがこの語のもの | 6 行目 `Option` |
| `UNSUPPORTED_UPDATE_TARGET` | `platform` | 6 行目 `UnknownTarget` |
| `UNSUPPORTED_OTHER_PREFIXES` | `--plugin=`・`--headline=`・`--language=`（前方一致） | 6 行目 `NoTargets`・`ignored` |
| `UNSUPPORTED_INSTALL_KINDS` | `feed`・`homeurl`・`ical`・`ssf` | 7 行目 |
| `UNSUPPORTED_STORES` | `headline`・`plugin` | 10 行目 `explorer` |
| `README_KINDS` | `ghost`・`shell`・`balloon`・`headline`・`plugin`・`calendar.skin`・`calendar.plugin`・`calendar skin`・`calendar plugin` | 10 行目 `readme` |
| `UNSUPPORTED_WINDOW_STATE` | `minimize` | 11 行目 |

`\![updateother,…]` の引数は、`command_faults` が受け取った元の引数を、`NoTargets` が返ったときだけこの一覧で引き直す。`Refusal::NoTargets` に欄を足すと受け口の記録 `refusal` の字面が変わるので、型は変えない（要件 5.1）。

### 引数の判定（`crates/areka-runtime/src/*_args.rs`）

どのファイルも `pub mod` で宣言し、項目を `pub` にする。上のクレートは元の場所から `pub(crate) use` で再輸出するので、使う側とテストの `use` は変わらない。

```rust
// change_args.rs（新しく取り出す）
/// `\![change,ghost|shell|balloon,名,option…]` の読み。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeArgs<'a> {
    pub name: &'a str,
    pub raise_event: bool,
    /// 知らない option（書かれた順）。
    pub unknown_options: Vec<&'a str>,
}
/// `params[0]` は選別子。名前が無い・空なら None。
/// `--option=raise-event` は選別子が `balloon` のときだけ知らない option になる。
pub fn parse_change_args<'a>(params: &[&'a str]) -> Option<ChangeArgs<'a>>;

// update_args.rs（移す）
pub const NAME_UPDATE_BY_MYSELF: &str;
pub const NAME_UPDATE: &str;
pub const NAME_UPDATE_OTHER: &str;
pub const UPDATE_OPTIONS: [&str; 3];
pub const CURRENT_ALL: [TargetKind; 3];
pub enum TargetKind { Ghost, Shell, Balloon }          // as_ref_str も移す
pub enum RawUpdateRequest { Current(Vec<TargetKind>), Other(Vec<(TargetKind, String)>) }
pub enum Refusal { Option { found: String }, UnknownTarget { found: String }, NoTargets }
pub struct Parsed { pub request: RawUpdateRequest, pub ignored: Vec<String> }
pub fn parse_update_command(name: &str, params: &[&str]) -> Result<Parsed, Refusal>;

// install_args.rs（移す。unread_arguments は新しく取り出す）
pub enum ScriptRequest { Path(PathBuf), Url(String) }
pub enum ScriptRefusal { NotPath { found: String }, Empty, Relative { path: String },
                         BadUrl { found: String }, UnsupportedKind { found: String } }
pub fn script_request(arguments: &[&str]) -> Result<ScriptRequest, ScriptRefusal>;
/// 読まない後ろの引数（`Path` は 3 つ目から・`Url` は 4 つ目から。`arguments` は `path`／`url` から数える）。
pub fn unread_arguments<'a, 'b>(request: &ScriptRequest, arguments: &'a [&'b str]) -> &'a [&'b str];

// open_args.rs（移す。classify_readme は新しく取り出す）
pub enum OpenKind { Url, File, Folder, Mail, Editor }
pub enum Store { Ghost, Balloon, Shell }
pub enum Target { /* 今の 7 つ */ }
pub struct Destination { pub target: Target, pub written: String, pub tag: String }
pub enum Rejection { MissingArgument, UnknownJumpId, UnsupportedStore(String) }
pub struct Rejected { pub tag: String, pub reason: Rejection }
pub fn classify<S: AsRef<str>>(name: &str, args: &[S]) -> Option<Result<Destination, Rejected>>;
pub fn classify_link(url: &str) -> Option<Target>;
/// `params[0]` は `readme`。引数付きなら後ろの引数を添えて断る。
pub fn classify_readme<'a, 'b>(params: &'a [&'b str]) -> Result<(), &'a [&'b str]>;
```

- `unread_arguments` の数え方は、今の受け口の `read`（`Path` は 2・`Url` は 3）と同じである。引数がそれより短いときは空を返す。
- `destination.rs` は `Destination`・`Store`・`Target`・`classify`・`classify_link` を再輸出し、テストだけが使う `OpenKind`・`Rejection` は `#[cfg(test)]` で再輸出する（使われない `use` の警告を避ける）。`link_destinations` は残す。
- `UPDATE_OPTIONS` を使う `is_update_option`、`SHELL_PREFIX`・`BALLOON_PREFIX`・`OPTION_PREFIX`、`strip_prefix_ci`・`classify_jump`・`is_http` は、移した先で private のまま使う。ただし `OPTION_PREFIX` は `strict_args.rs` も使うので `pub(crate)` にする。
- 正典の URL の行は、付いている項目と一緒に移す。

### `look_class`（`crates/areka-emo-text/src/look_class.rs`）

```rust
pub enum FontClass {
    Ignored,
    UnknownKey,
    /// 文字の大きさによらず、値が受け付けられない。
    BadValue,
}
pub fn classify_font_tag(args: &[String]) -> Option<FontClass>;
```

- `look.rs` が `#[path = "look_class.rs"] mod class;` と `pub use class::{FontClass, classify_font_tag};` を持つ。使う側の道 `areka_emo_text::look::…` は変わらない。
- まず今と同じ既定の見た目（12px）に当てる。答えが `BadValue` 以外なら、今と同じ分類を返す。
- `BadValue` のときは、既定の大きさと今の大きさの両方を `f32::MIN_POSITIVE` にした見た目と、`f32::MAX` にした見た目にも当てる。3 つとも `Err` なら `FontClass::BadValue`、1 つでも通れば `None` を返す。

| 台本 | 12 | 最小の正の数 | 最大の有限の数 | 答え |
|---|---|---|---|---|
| `\f[height,-20]` | 断る | 断る | 通る | `None` |
| `\f[height,-5]` | 通る | — | — | `None` |
| `\f[height,0]`・`\f[height,-10%]`・`\f[height,abc]` | 断る | 断る | 断る | `BadValue` |
| `\f[height,3e38%]` | 断る（あふれる） | 通る | 断る | `None` |
| `\f[bold,abc]` | 断る | 断る | 断る | `BadValue` |

この形は `apply_font_tag` の答えだけを使い、値の読みを 2 つ持たない。`HeightSpec` を外へ出す形は、`look.rs` の行を増やし、断る条件を分類の側にも書くことになるので採らない。大きさに依らないキーでは余分に 2 回当てるが、量は引数の長さに比例したままである。

### `bind_args_malformed`（`crates/areka-seriko/src/bind.rs`）

```rust
/// `\![bind,…]` の引数が形の誤り（カテゴリが無い・値が 1・0・空のどれでもない）で断られるか。
pub fn bind_args_malformed(tokens: &[&str]) -> bool;
```

中身は `parse_bind_directive(tokens) == BindDirective::Malformed` だけである。`BindDirective` は公開しない。

### 受け口の変更

| 受け口 | 変えること | 変えないこと |
|---|---|---|
| `ChangeCueSink`・`SwitchCueSink` | 名前と option の読みを `parse_change_args` へ。`None` なら今の「名前なし」の記録、`unknown_options` の 1 件ごとに今の「知らない option」の記録 | 記録の文・欄・順、送る要求 |
| `ReadmeCueSink` | `params.len() > 1` を `classify_readme` の `Err(extra)` へ。欄 `arguments = ?extra` | 同上 |
| `InstallCueSink` | 余りの数え方を `unread_arguments` へ。空でなければ今の記録 | 同上 |
| `UpdateCueSink`・`WindowStateCueSink`・`MoveCueSink`・seriko・文字の層 | 呼ぶ関数の置き場か公開の範囲だけ | 全部 |

#### 記録が変わらないことの根拠

- **出所**: `tracing` の `target` は、マクロを書いたファイルのモジュールの道である。記録を書くファイルはどれも動かさない。`UpdateCueSink` の記録は `areka::update::update_cue`、`InstallCueSink` の記録は `areka::install::install_cue` のままで、`log_history.rs` の規則（`areka::update`・`areka::install`・`UNKEPT_TARGETS`）も当たり続ける。移す関数は記録を書かない。
- **Debug の字面**: `Refusal`・`ScriptRefusal`・`Rejection`・`RawUpdateRequest` は `#[derive(Debug)]` で、字面に型の道を含まない。クレートを移しても同じになる。`&params[1..]` と `extra`、`&[&str]` の `ignored` も同じ型のまま渡す。
- **水準・順**: 知らない option の記録は、今は読みながら、変えた後は読み終えてから出る。間に別の記録は無いので、並びは同じである。

### 文書

**⑶（`areka-tools.md`）**: 文面の表（`diagnostic-kinds`）に 2 行足し、11 行から 13 行にする。

| `kind` | 場合 | `message` |
|---|---|---|
| `unreadable_argument` | 何もしない | `the argument is missing or unreadable; playback ignores this tag` |
| `unreadable_argument` | 一部を読まない | `part of the arguments is unknown or unused; playback ignores that part` |

診ることの表（`diagnostic-rows`）に「タグ × 呼び名」の 21 行を足し、17 行から 38 行にする。タグ × 呼び名で分けると、作者が自分の使うタグの行を引ける。「何を言うか」の欄は、先頭に場合の名前と `: ` を置く。13 行目からは「（値の誤りは診ない）」と `\f[bold,abc]` を除く。

| # | `kind` | 何を言うか | 出る台本 | 出ない台本 |
|---|---|---|---|---|
| 18 | `unreadable_argument` | 既定の値へ落とす: `\![move,…]`・`\![moveasync,…]` の読めない座標・時間・動き方と知らない参照点の語 | `\![move,abc,0]`・`\![move,0,0,abc]`・`\![move,0,0,0,screen,foo]`・`\![moveasync,--X=abc]` | `\![move,10,20]`・`\![moveasync,cancel]` |
| 19 | `unreadable_argument` | 一部を読まない: 同じタグの知らないキー・知らない `--option`・`--` の無い引数・重なったキー・使われない `--ease` | `\![move,--X=1,--foo=2]`・`\![move,--X=1,--option=foo]`・`\![move,--X=1,5]`・`\![move,--X=1,--X=2]`・`\![move,--X=1,--ease=in,--easing=ease-in]` | `\![move,--X=10]` |
| 20 | `unreadable_argument` | 何もしない: `\![set,zorder,…]` の読めない要素・混在・重なり・2 個未満 | `\![set,zorder,0]`・`\![set,zorder,0,x]`・`\![set,zorder,0,s1]`・`\![set,zorder,s0,s0]` | `\![set,zorder,0,1]` |
| 21 | `unreadable_argument` | 何もしない: `\![bind,…]`・`\![bind-noevent,…]` のカテゴリなし・読めない値 | `\![bind]`・`\![bind,服,帽子,2]`・`\![bind-noevent]` | `\![bind,服,帽子,1]`・`\![bind,服,帽子]`・`\![bind,服]` |
| 22 | `unreadable_argument` | 何もしない: `\f` の値の誤り | `\f[bold,abc]`・`\f[bold]`・`\f[color,notacolor]`・`\f[height,0]` | `\f[bold,1]`・`\f[color,red]`・`\f[height,-5]`・`\f[height,-20]` |
| 23 | `unreadable_argument` | 既定の値へ落とす: `\_l[x,y]` の読めない座標・寄せの語の軸違い（その軸は動かさない） | `\_l[abc,0]`・`\_l[centery,0]` | `\_l[10,20]`・`\_l[,@1em]`・`\_l[centerx,centery]` |
| 24 | `unreadable_argument` | 何もしない: 更新の 3 つの知らない対象・対象なし・読めない引数・知らない `--option=` | `\![update,foo]`・`\![update]`・`\![updateother]`・`\![update,ghost,--option=zzz]` | `\![updatebymyself]`・`\![update,ghost+shell]` |
| 25 | `unreadable_argument` | 一部を読まない: `\![updateother,…]` の知らない `--名前=` | `\![updateother,--shell=A,--foo=B]` | `\![updateother,--shell=A]` |
| 26 | `ignored` | 未対応: 更新オプション・`platform`・`--plugin=`・`--headline=`・`--language=` | `\![updatebymyself,checkonly]`・`\![update,ghost+platform]`・`\![updateother,--plugin=P]` | `\![update,all]` |
| 27 | `unreadable_argument` | 何もしない: `\![execute,install,…]` の `path`・`url` 以外、空か相対のパス、空か `http(s)://` で始まらない URL、知らない種別 | `\![execute,install]`・`\![execute,install,path,a.nar]`・`\![execute,install,url,a]`・`\![execute,install,url,https://h/a,zip]` | `\![execute,install,path,C:/a.nar]`・`\![execute,install,url,https://h/a.nar]` |
| 28 | `unreadable_argument` | 一部を読まない: パスか種別より後ろの引数 | `\![execute,install,path,C:/a.nar,x]` | `\![execute,install,url,https://h/a.nar,nar]` |
| 29 | `ignored` | 未対応: 種別 `feed`・`homeurl`・`ical`・`ssf` | `\![execute,install,url,https://h/a,feed]` | `\![execute,install,url,https://h/a.nar,nar]` |
| 30 | `unreadable_argument` | 何もしない: `\![change,ghost,…]` の名前なし | `\![change,ghost]` | `\![change,ghost,B]`・`\+`・`\_+` |
| 31 | `unreadable_argument` | 一部を読まない: 同じタグの知らない option | `\![change,ghost,B,--option=foo]` | `\![change,ghost,B,--option=raise-event]` |
| 32 | `unreadable_argument` | 何もしない: `\![change,shell,…]`・`\![change,balloon,…]` の名前なし | `\![change,shell]`・`\![change,balloon]` | `\![change,shell,B]`・`\![change,balloon,Y]` |
| 33 | `unreadable_argument` | 一部を読まない: 同じタグの知らない option（バルーンでは `--option=raise-event` も） | `\![change,shell,B,--option=foo]`・`\![change,balloon,Y,--option=raise-event]` | `\![change,shell,B,--option=raise-event]` |
| 34 | `unreadable_argument` | 何もしない: 開く系の引数なし、`\j` の知らない形の ID、`explorer`・`readme` の知らない種類 | `\![open,file]`・`\j[nope]`・`\![open,explorer,foo,x]`・`\![open,readme,foo]` | `\![open,readme]`・`\j[http://a/]`・`\![open,explorer,ghost,X]` |
| 35 | `ignored` | 未対応: 種類を書いた `\![open,readme,…]`、`explorer` の `headline`・`plugin` | `\![open,readme,ghost,X]`・`\![open,explorer,plugin,X]` | `\![open,readme]` |
| 36 | `unreadable_argument` | 何もしない: `\![set,windowstate,…]` の第 2 引数なし・知らない語・大文字の混じった綴り | `\![set,windowstate]`・`\![set,windowstate,StayOnTop]` | `\![set,windowstate,stayontop]`・`\![set,windowstate,!stayontop]` |
| 37 | `unreadable_argument` | 一部を読まない: 同じタグの第 3 引数以降 | `\![set,windowstate,stayontop,1]` | `\![set,windowstate,stayontop]` |
| 38 | `ignored` | 未対応: `minimize` | `\![set,windowstate,minimize]` | `\![set,windowstate,stayontop]` |

- 欄の中に `|` を書かない（テストの読み手が `|` で割る）。
- 表の下の説明の「17 行」「`row01`〜`row17`」を、38 行と `check_script_judge_arg_tests.rs` に合わせて直す。

**⑷**: 「各機能の処理が自分で読む引数」と「`\f` の値の誤り」の項を次の 3 つに替える。

1. **引数を診ない `\!`**: 下の表。印 `<!-- unchecked-commands:begin -->`〜`<!-- unchecked-commands:end -->` で挟む。

   | 名前 | 第 1 引数 |
   |---|---|
   | `set` | `scaling`・`alpha`・`balloonoffset`・`balloonalign`・`alignmenttodesktop`・`alignmentondesktop`・`sticky-window`・`balloontimeout`・`property`・`otherghosttalk` |
   | `reset` | `zorder`・`sticky-window` |
   | `open` | `configurationdialog` |
   | `execute` | `resetwindowpos`・`resetballoonpos` |
   | `reload` | `ghost`・`shiori`・`shell`・`balloon`・`descript` |
   | `call` | `ghost` |
   | `get` | `property` |
   | `text` | `reveal` |
   | `enter`・`leave` | `nouserbreakmode` |
   | `lock`・`unlock` | `balloonmove` |
   | `raise`・`notify`・`raiseother`・`notifyother` | — |

2. **引数が、再生のときの状態で決まるもの**: 要件 3 の場合（名前・窓・ファイルが在るか、読み取り専用か、`\f[height,-20]` のような相対の大きさ、`\_l` の数が文字の大きさで有限でなくなる場合）と、`\![move,…]` の基準の書き間違いがほかのゴーストの名前として読まれること。
3. **受け口が記録も残さずに受け入れる引数**: `\![move]` の 7 欄目以降、`\![open,editor]` の表示行、`\![bind,服,,x]` の値、`\![updateother,--shell=]` の空の名前。

今在る「切替の後ろの `\s`・`\b` は診ない」の項に、「名前が無くて断られる切替（`\![change,ghost]`）も、検査では切替に数える」と書き足す。`diagnose` の働きは変えない。作者が名前を足すと後ろの `\s` は切替先のシェルの番号になり得るので、今のシェルで誤りと答えないためである。

**⑺**: `check_script` と同じ集まりになる条件のうち「切替が無い」に、「名前が無くて断られる切替も切替に数える」と書き足す。strict の再生は、断られた切替の後ろの `\s` を記録するためである。検出点の表に 4 行足して 20 行にする。

| 点 | 種類 | 層と分岐 | 記録する条件 | 赤の台本 | 緑の台本 |
|---|---|---|---|---|---|
| ArgumentsRefused | `unreadable_argument`（何もしない） | 台本の解釈: `GenericCommand` の腕（`command_args`）と `Font` の腕（`classify_font_tag` が `BadValue`） | 再生がその命令に届いた | `\![change,ghost]` | `\![change,ghost,B]` |
| ArgumentsDefaulted | `unreadable_argument`（既定の値へ落とす） | 台本の解釈: `GenericCommand` の腕と `Cursor` の腕（`cursor_args`） | 同 | `\_l[abc,0]` | `\_l[10,20]` |
| ArgumentsPartlyIgnored | `unreadable_argument`（一部を読まない） | 台本の解釈: `GenericCommand` の腕 | 同 | `\![change,ghost,B,--option=foo]` | `\![change,ghost,B,--option=raise-event]` |
| ArgumentsUnsupported | `ignored` | 同 | 同 | `\![updatebymyself,checkonly]` | `\![updatebymyself]` |

- 「strict の記録は書かない所」の表から「`\f` の値の誤り（`BadValue`）」の行を除く。文字の層の `apply_font_args` の行の理由に `ArgumentsRefused` を足し、「各受け口・seriko・文字の層が引数の誤りで出す警告」の行（理由: 同じ判定で `Arguments*` が記録済み）を足す。
- 「`ignored` について」を「areka がまだ対応していないタグか引数で、台本の誤りではない」にする。

**置き場を書いた行**: `compat-architecture.md` の「定義点」が `parse_update_command`・`script_request`・`classify`・`classify_jump` を指す 5 行（372・373・374・429・431 行目）と、`sakura-script.toml` の「根拠の場所」が `ScriptRequest::Url`・`classify`・`classify_jump` を指す 7 行（1417・1974・2178・2222・2248・2351・5295 行目）と `parse_update_command` を指す 3 行（3786・3824・3843 行目）のパスを、新しいファイルへ直す。台帳の `owner` は触らない。

## Error Handling

- 判定はどの入力にも値を返し、panic しない。`parse_*` の関数は今も全域である。
- `args[1..]` は、選別子が在ることを `match` の型（`(name, Some("…"))`）で確かめた腕だけで切る。`parse_change_args`・`classify_readme` は空の `params` でも panic しない（`get` で読む）。
- `StrictJudges` が入っていない構成（spine の足場）では、今と同じく strict の記録が残らない。
- 足す記録は無い。`check_script` の `debug!` の件数は、引数の診断を含む数になる。

## Testing Strategy

### 先に固定する記録（取り出しの前に足す）

今のテストのファイルに足し、取り出した後も書き換えない。どのテストも、`CapturedEvent` の `level`・`target`・`message()`・`field_names_sorted()`・欄の値を丸ごと比べる。

| ファイル | 固定する記録 | 台本の引数 |
|---|---|---|
| `change_cue_tests.rs`（139 → 約 190） | `change_ghost_no_name`・`change_cue_unknown_option` | `ghost`・`ghost,`（空の名前）・`ghost,B,--a,--option=raise-event,--b`（2 件の順） |
| `switch_cue_tests.rs`（168 → 約 230） | `switch_cue_no_name`・`switch_cue_unknown_option` | `shell`・`balloon`・`shell,B,--a`・`balloon,Y,--option=raise-event` |
| `readme_cue_tests.rs`（399 → 約 435） | `readme_cue_unsupported` | `readme,ghost,X`・`readme,`（空の種類） |
| `install_cue_tests.rs`（330 → 約 375） | `install_cue_extra_ignored` | `path,絶対,x,y`・`url,URL,nar,x` |
| 同・`update_cue_tests.rs`（300 → 約 335） | `install_cue_bad_path` の `refusal`・`update_cue_refused` の `refusal` | `path,a.nar`・`checkonly`・`foo`・対象なし |

最後の行は要件 5.2 の外だが、クレートを移す型の Debug の字面が変わらないことを確かめるために足す。

### Unit Tests

- `crates/areka-sakura/src/strict_tests.rs`: 20 個の点の名前・種類・文面、`ALL` の順、文面の定数 13 個、`ArgFaults::points` の 16 通り（真偽 4 つの組）の件数と順、`command_points` が拾われない組で `command_args` を呼ばないこと（呼ぶと panic する偽物で確かめる）。
- `crates/areka-sakura/src/compile_strict_tests.rs`: 1 つの `\!` に 2 つの点が同じ範囲・同じ順番で控えられること、`Cursor` の腕の控え、`compile` と `compile_strict` の合図の列が同じこと。
- `crates/areka-runtime/src/strict_args_tests.rs`: 対応の表の全部の枝。受け口と同じ判定の関数の答えを並べて書き、「受ける ⇔ 断り・未対応が立たない」も確かめる。語の一覧の全部の語。`\![updateother,--shell=A,--plugin=P,--foo=B]` が「一部を読まない」「未対応」の 2 つになること。
- `crates/areka-emo-text/src/look_font_tag_tests.rs`: 分類の表に、上の `\f[height,…]` の表の行を足す。

### Integration Tests

- **`check_script_judge_arg_tests.rs`**（要件 7.1・7.6・4.5）: ⑶ の 18〜38 行目の台本ごとに、種類・文面・位置・綴りと、緑の 0 件。複数の誤りの順。要件 3 の各場合の 0 件（`\f[height,-20]`・`\f[height,3e38%]`・`\_l[3e38em,0]`・実在しない名前の切替と着せ替え・`\![set,zorder,7,8]`・`\![move,0,0,0,誰か]`・`\![open,file,無い.txt]`・`\![execute,install,path,C:/無い.nar]`）。事実なし（窓の無いゴースト）でも同じ診断になること。補助の `fires`・`silent`・`rows` は `check_script_judge_tests.rs` のものを `pub(super)` にして使う。
- **`strict_judges_tests.rs`（本体・`doc_tables`）**（要件 7.3〜7.5・4.1・4.2）: 行の数を 38、文面の表を 13 にする。混ざった台本 `\x\s[99999]\![move,--X=abc,--foo=2]\f[bold,abc]\_l[abc,0]\![updateother,--shell=A,--plugin=P,--foo=B]\![nosuch]\![set,windowstate,minimize]\![change,ghost]` で、記録と診断の列が同じことを確かめるテストを足す。`diagnose` は、名前の無い `\![change,ghost]` の後ろでも `\s`・`\b` を診ない（今の働きのまま）。再生では切替が起きず `\s` を記録するので、切替の `\!` は台本の最後に置く。別に `\![change,ghost]\s[99999]` で、診断が 1 件・strict の記録が 2 件になることも確かめ、文書に書く例外を固定する。事実を入れない表情の受け口でも、引数の誤りの記録が同じことを確かめる。
- **⑷ の一覧**（要件 6.3）: `doc_tables` に、`unchecked-commands` の表と受け手の表を突き合わせるテストを足す。受け手の表の鍵（`ledger_keys`・59 個）が、⑷ の表（31 個）・診るもの（20 個）・内部用の名前（`\f`・`\C`・`\p`・`\v`・`\j`・`areka.prop.set` の 6 個）・引数を取らないタグ（`*`・`reloadsurface` の 2 個）に、重なりも漏れも無く分かれることを確かめる。後ろの 3 つはテストの定数に書く。

#### ⑶ の行と場合の対応

テストの `case_of` は、1〜17 行目では今の番号の対応を変えずに使い、18 行目からは「何を言うか」の欄の先頭（最初の `: ` まで）を場合の名前として読む。場合の名前が文面の表に無ければ赤になる。行を足すたびに番号の表を直す形を増やさないためである。`ignored` は文面が 1 つなので、場合を引かない。

#### 働きを見る足場（要件 7.2・`script_arg_effect_tests.rs`）

1 つの関数 `play(script) -> Effects` が、台本を `talk_handler`（strict 偽）で最後まで再生し、受け手に残った働きを返す。受け手は次のとおり本物で組む。

| タグ | 組む物 | 「働いた」と数えること |
|---|---|---|
| `move`・`moveasync` | `MoveCueSink` と受信端 | 位置の指令が届いた |
| `set,zorder` | `ZOrderCueSink` と、窓 0・1 を持つ World（`areka_placement::test_support::spawn_first_seat_windows`）で `areka_runtime::frame::run_zorder_drain_phase` を 1 回 | `ZOrderGroupLedger::groups` が空でない |
| `bind`・`bind-noevent` | `spawn_seriko` と `MockSurfaceOutput`、カテゴリ `服`・パーツ `帽子` を持つ `BindResolver::from_groups` | 台本の前に置いた `\s[0]` の表示の後に、着せ替えの集合が変わった `Show` が届いた |
| `\f` | `spawn_emo_text` と `TextLayerRuntime` | `actor_state("0")` の `current_look` が既定と違う |
| `\_l` | 同上。項目の列を `LayoutEngine::layout`（`FixedMetrics`）へ通す | `\_l` の後ろの字の位置が、`\_l` の無い台本と違う。台本は 2 行目で `\_l` を書く（例: `あ\nい\_l[abc,0]う` と `あ\nいう`）。1 行目では `\_l[abc,0]`・`\_l[centery,0]` の後ろの字が、`\_l` の無いときと同じ位置になるためである |
| 更新・インストール・切替・開く系・`set,windowstate` | `UpdateCueSink`・`InstallCueSink::with_readonly(tx, false)`・`ChangeCueSink`・`SwitchCueSink`・`ReadmeCueSink`・`WindowStateCueSink` と受信端 | 要求か指令が届いた |

- 台本は要件 2 の表の「断り」「未対応」（タグの全部が断られるもの）と「出ない台本」を使う。`move` と `\_l` には「断り」が無いので、「出ない台本」と「置き換え」の台本で働くことを見る。
- 「一部を読まない」の台本でも働くことを、行ごとに 1 つ確かめる。
- 受け口は要求を送るだけで、取りに行く・開く・切り替える相手を組まない。ネット・OS・ファイルには触れない。
- seriko は別のスレッドで動くので、送出端を全部落とし、`ActorHandle::join` で終わりを待ってから `MockSurfaceOutput::records` を読む。文字の層は `pump_until_idle` で捌く。時間では待たない。

### ときどき赤になるテスト（`check_script_tests.rs`・要件 8）

補助を次の形にする。

```rust
/// 空の World で振り分け、上限つきで待った答え（ゴーストの名前, 答え）を返す。
fn dispatch_and_wait(
    active: Option<&ActiveGhost>,
    ghost_name: Option<&str>,
) -> Option<(String, areka_mcp::ToolOutcome)>;
```

- 「その場の答え」と「待った答え」を分けない。`wait_answer(Progress::Unknown)` は届いている答えも拾うので、別のスレッドの答えがいつ届いても同じ値になる（8.1）。
- 起動中の 1 体への解決は `Some(("Emily/Phase4.5", no_window_answer(0)))` で確かめる（8.2）。`NG:` は名前が空で文面も違うので赤になり、届かなければ `None` で赤になる（8.3）。
- 断りの 2 本の期待は `Some((String::new(), outcome::ng(…)))` になる（8.4）。
- 待つ上限は今の `wait_answer` のままで、本番のコードは変えない（8.5）。

### 期待を変えるテスト（要件 7.7）

- `check_script_judge_tests.rs` の `row13_…` から `silent(r"\f[bold,abc]")` を除く。
- `look_font_tag_tests.rs` の `classify_font_tag_…` の `bold,abc`・`height,0`・`name` の 3 行を `Some(FontClass::BadValue)` にする。
- `strict_judges_tests.rs` の行の数（38・13）と、`strict_tests.rs` の点の数（16 → 20）。
- テストの偽物 7 つに関数を足す（期待は変えない）。
- `check_script_tests.rs` の 3 本（要件 8 の形）。使わなくなる `try_outcome` の `use` を除く。
- 点の数「16」・行の数「17 行」を書いた注記（`strict.rs`・`strict_tests.rs`・`check_script_judge_tests.rs` の 2 か所・`strict_judges_tests.rs`）を、20 と 38 に合わせる。

### Windows で確かめること

最初のタスクで測る。どれも骨組みを変える値ではない。

| 確かめること | 仮の答え | 外れたら直す所 |
|---|---|---|
| `C:/a.nar` が `Path::is_absolute` で真になる | 真（標準ライブラリの説明による） | ⑶ の 27・28 行目の例を `C:\a.nar` の綴りにする |
| 今の受け口の記録の文と欄が、コードを読んで書いた期待と同じ | 同じ | 固定のテストの期待を、取り出す前の実物に合わせる（受け口は変えない） |
| `script_arg_effect_tests.rs` の足場が、窓も GPU も使わずに終わる | 終わる（組む物はどれも今のテストが同じ形で使っている） | 該当のタグだけ、持ち主のクレートのテストの足場へ移す |
| `\f` の分類の 3 つの大きさの表 | 表のとおり（f32 の計算で確かめた） | `look_class.rs` の試す大きさ |
| 整形した後の行数 | File Structure Plan の見込み | 900 行を超えたファイルのテストを兄弟へ分ける |

## Performance & Scalability

- 足す計算は、命令 1 つにつき引数を 1 回読むことだけである。`\f` の値の誤りだけは 3 回になる。台本の長さに比例したままで、`check_script` では今と同じ別のスレッドで動く。
- 4 MiB の台本を回す今のテスト（`strict_judges_tests.rs` の `long_script`）が、判定が talk スレッドだけで動くことを確かめ続ける。偽物 `ThreadJudges` の足した 2 つの関数でも、呼んだスレッドを控える。

## 実装の順

1. Windows で確かめること・受け口の記録の固定。
2. 判定の移動と取り出し（クレートごと。ここまで診断は変わらない）。
3. strict の語彙と判定の口、`strict_args`・`look_class`、点を積む 2 か所、⑶・⑺ の表（同じ変更で入れないと、文書を読むテストが赤になる）。
4. 働きを見るテスト・混ざった台本・⑷ の一覧とそのテスト。
5. ときどき赤になるテスト（ほかと独立）。

## 決定とリスク

2026-12-23 の設計ディスカッションで、開発者が次のとおり承認した。未決の問いは無い。


1. **名前を欠いた `\![open,readme,ghost]`**: 「未対応」とする。断る理由にした語 `ghost` が ukadoc に在る（要件 2.4 の決まり）ためである。
2. **`--option=checkonly` を `\![updatebymyself,…]`・`\![update,…]` に、`checkonly` を `\![updateother,…]` に書いた形**: どちらも「未対応」とする。ukadoc は書き方をタグで分けているが、要件 2 の表は「更新オプション」をまとめて未対応としている。
3. **⑷ から除く「引数を取らないタグ」**: `\![*]` と `\![reloadsurface]` だけとする。`\![reset,zorder]`（要件 6.3 の例に在る）や `\![enter,nouserbreakmode]` は、第 1 引数を持ち、後ろに余りを書けるので並べる。
4. **`calendar skin`・`calendar plugin`**: ukadoc がスペース区切りも受け付けると書いているので、「未対応」の語に入れる。
5. **記録の固定の範囲**: 要件 5.2 の 4 つに、クレートを移す断りの型の記録 2 つを足す。
6. **名前の無い切替の後ろの `\s`・`\b`**: 検査の働きは変えず、切替に数えることを ⑷ と ⑺ に書く。

リスク:

- クレートをまたぐ移動で、使われない `use` や公開の範囲の警告が出うる。移動を診断の追加と分けた変更にし、クレートごとに clippy を通す。
- `check_script_judge.rs`・`strict.rs`・`areka-tools.md` を触る spec（`script-impact-tiers`・`range-choice-tag`・`font-size-keywords`・`mcp-shiori-query`）とは、同じウェーブに置かない。

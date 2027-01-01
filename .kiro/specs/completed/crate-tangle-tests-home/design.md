# Design Document

## Overview

**Purpose**: 本体（`crates/areka`）に集まっている下の層のテストを、試す物を持つクレートへ移す。移した後は、別のクレートの名前の付いたテストの木が 1 つも無くなる。

**Users**: areka の開発者（人と AI のセッション）が、直したクレートだけを `cargo test -p <クレート>` で確かめるときに使う。

**Impact**: 4 つの木の 588 本のうち、本体に在る 397 本を areka-session 208 本・areka-runtime 32 本・areka-placement 2 本・本体 155 本に分ける。areka-runtime の `placement_tests/` の 191 本は、同じクレートの中で名前を改める。テストの関数・期待する値・総数は変わらない。本番のコードも変わらない。

本数は着手前の `main` で数えた。実装の始めに数え直し、`research.md` の 14 章の対応表を直す（1.1）。

### Goals

- テストが、試す物の持ち主か、使う物のうち最も上の層のクレートに在る。
- 移した支えが 1 か所だけに在り、下の層のテストが上の層を引かない。
- 前後のテストの一覧が、対応表を通して 1 本ずつ当たる。
- 同じ形の木が再びできたら、`crate-survey gate` が赤になる。

### Non-Goals

- テストの書き直し・統合・削除と、新しいテストの追加。
- 4 つの木に無いテストの置き場の見直し。areka-runtime などの各クレートに前からある、同じ働きの検体の取得や `capture_logs` もまとめない。
- `use super::*` の書き方を全体でそろえること。
- 本番のコードの公開の広さの見直し。

## Boundary Commitments

### This Spec Owns

- 4 つの木のファイルと宣言の行き先。
- 移した支え、`SpineHarness` の受け取り方、`log-capture-kit` の記録の読み手。
- 背骨の 5 つのクレートの `test-support` の行と `[dev-dependencies]`。
- 4 つの木を名指す見張り・道具・文書・コメントの直し。
- `limits.toml` の `test_tree_lines` の行と、背骨の `dep_edge` の行。
- `structure.md` の、またがるテストの置き場の決まり。

### Out of Boundary

- 本番の関数・型・系の登録・記録の文言。
- 未完了の spec の文書（対応表で前の場所から後の場所を引く）。
- `roadmap-history.md`・`doc/ideas/`・`.kiro/specs/completed/`。
- `tools/test-all.ps1` の、確保の 3 組のほかの段。

### Allowed Dependencies

- 層の向きは 本体 → areka-session → areka-input → areka-runtime → areka-interface・areka-placement だけとする。`[dev-dependencies]` も同じ向きに限る。
- `test-support` の下のコードが使ってよいのは、そのクレートの `[dependencies]`（任意の依存を含む）だけである。`sample-ghost-kit`・`log-capture-kit`・`temp-path-kit`・`alloc-count-kit` は `[dev-dependencies]` にだけ置く。
- ワークスペースの外のクレートは足さない。

### Revalidation Triggers

- `SpineKit` の口か `SpineHarness` の欄を変える。
- 背骨のクレートの `test-support` に物を足す。
- 確保を数えるテストの組の名前か、実行ファイルを変える。
- 4 つの木に新しいテストを足した変更を `main` から取り込む。

## Architecture

### Existing Architecture Analysis

- 本体に下の層のテストが在るのは、テストが 3 種の物を使うためである。本体の本番の物、`GhostSession` を席に据える支え、本体の中に在る支え（`SpineHarness`・`session_tests/mod.rs`）。後の 2 つは本体に在る必要が無い。
- 同じクレートは、自分の単体テスト用と依存用で別々に組まれ、型が合わない。下のクレートの単体テストは、上のクレートを `[dev-dependencies]` でも使えない。このため、支えはテストと同じか、下のクレートに在る必要がある。
- 検体のゴーストを借りる支えには前例がある。areka-session の `RigSample`（`ghost_switch_test_support.rs`）は道と預かり物を受け取り、`sample-ghost-kit` を知らない。`SpineHarness` も同じ考え方にする。
- 代わりの親（`runtime_tests/frame.rs` など 9 ファイル）は、`use areka_runtime::…::*;` と子の宣言だけを持つ。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    BodyTests[areka tests]
    SessionTests[areka session tests]
    RuntimeTests[areka runtime tests]
    PlacementTests[areka placement tests]
    SessionSupport[areka session test support]
    RuntimeSupport[areka runtime test support]
    LogKit[log capture kit]
    SampleKit[sample ghost kit]
    BodyTests --> SessionSupport
    BodyTests --> RuntimeSupport
    BodyTests --> LogKit
    BodyTests --> SampleKit
    SessionTests --> SessionSupport
    SessionTests --> RuntimeSupport
    SessionTests --> LogKit
    SessionTests --> SampleKit
    RuntimeTests --> RuntimeSupport
    RuntimeTests --> LogKit
    RuntimeTests --> SampleKit
    PlacementTests --> LogKit
    SessionSupport --> RuntimeSupport
```

**支えの分け方**: 4 つの木の支えは、次の順で行き先を決める。

1. 記録（`CapturedEvent` の列）を読むだけの関数は `log-capture-kit` に置く（4.4）。
2. 検体のゴーストを取得するだけの関数は、2 つ以上のクレートが使うなら `sample-ghost-kit` に置く（4.3 の「今あるテスト専用のクレート」）。
3. 1 つのクレートだけが使うものは、そのクレートの `#[cfg(test)]` の下に置く（4.2）。
4. ほかは、使うクレートのうち最も下のクレートの `test-support` に置く（4.1・4.3）。検体・記録の捕捉・一時フォルダが要るものは、道・預かり物・閉包で受け取る。

4 の支えに検体や記録の捕捉を渡す関数は、使うクレートごとに `#[cfg(test)]` で書く。この関数は渡すことだけを行い、World の組み立て・判定・期待する値を持たない。組み立てと判定は `test-support` に 1 つだけ在るので、4.5 の写しに当たらない。`Emo2` の実装と別名 `SpineHarness` を areka-session と本体に 1 つずつ書くのも、渡すことだけを行うので同じ扱いとする。

**テストの置き場の決め方**: 1.2〜1.7 をそのまま使う。ファイルごとの答えは `research.md` の 14 章にある。確かめて分かった主な点は次のとおり。

- 席を組む支え（`GhostSession::for_test`・`seat_for_test`）を使うテストは areka-session へ移る。`frame_shell_box_{align,arrow,raise}` の 15 本も、親の `Cage::boot` が席を据えるので areka-session である。areka-input へ移るテストは無い。
- `assets_tests` の 2 本は本体に残る。検体を作る `scope_bind_fixture_test_support` が本体の本番の関数 `png_image::encode_png` を使い、中身を変えずには下へ移せない（1.7）。
- `listing_*` の 2 本は `areka_placement::seat::seats_in_map` だけを試すので、areka-placement へ移る。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| テスト | `cargo test`（今のまま） | 単体テスト | `tests/` の統合テストは足さない |
| 計測と門 | `crate-survey`（今のまま） | 前後の数・上限の行 | `limits.toml` に行を足すだけ |
| 突き合わせ | 使い捨ての Python のスクリプト | 前後の一覧と対応表の照合 | `target\` の下で使い、コミットしない |
| 全体テスト | `tools/test-all.ps1` | 確保の 3 組が 0 本なら赤にする | 出力は ASCII |

## File Structure Plan

### Directory Structure

テストのファイルの 1 本ごとの行き先は `research.md` の 14 章にある。ここには、作るフォルダと支えを書く。

```
crates/log-capture-kit/src/
└── read.rs                                 # 記録を読む関数（新規）
crates/sample-ghost-kit/src/
└── emo2.rs                                 # emo2 の検体の取得（新規・本体から）
crates/areka-placement/src/
└── seat_alloc_tests.rs                     # 席の並びの確保の 2 本（新規）
crates/areka-runtime/src/
├── transition_judge_tests/                 # placement_tests/ の改名。判定器と実機のログの確認
├── crate_source_test_support.rs            # crate_source!（areka-session から）
├── frame_gpu_cage_test_support.rs          # gpu_frame_world・boot_wiring・advance_frame・reveal_text
├── frame_scale_notice_cage_test_support.rs # 倍率の知らせの Cage
├── frame/switch_test_support.rs            # shell_built・balloon_built・FRAME_AT
├── consumer_ledger_test_support.rs         # 今あるファイルへ cues_of・row_covers・tag を足す
└── script_impact_test_support.rs           # 台本の再生 replay
crates/areka-session/src/
├── spine_tests/                            # SpineHarness の上のテストと、その支え
│   └── mod.rs                              # Emo2 と子の宣言
├── seated_frame_tests/                     # 席にゴーストを据えて runtime の相を回すテスト
│   └── mod.rs                              # 子の宣言だけ
├── spine_harness_test_support.rs           # SpineKit・SpineHarness（runtime_tests/spine.rs から）
├── spine_harness_helpers_test_support.rs   # boot_finished・opaque_count ほか
├── strict_replay_test_support.rs           # strict の再生と記録の読み（Rec・split_body・facts）
├── reload_test_support.rs                  # 今あるファイルへ、読み直しの土台 Rig ほかを足す
├── shell_balloon_switch_request_test_support.rs # 切替の要求の土台 Rig ほか
└── descript_file_test_support.rs           # write_descript
crates/areka/src/
├── body_switch_tests/                      # 本体の系を登録した World の、切替・起動・読み直し
├── body_rule_tests/                        # 本体のソースと書き込みの口を調べるテスト
├── talk_alloc_tests/                       # 確保を数える 3 組と支え
├── file_tree_test_support.rs               # put_ghost・tree・junction・hold・unwritable・writable
├── memory_test_support.rs                  # save_scope・read_back・publisher_of・routes
└── cli/parse_boot_config_test_support.rs   # resolve_boot_from・no_pick
```

フォルダの名前は次の 2 つの条件で選ぶ。

- `<クレートの名前>_tests` にしない。`crate-survey` の `test_trees` が数える名前である。
- `_tests` で終える。`ukadoc-survey` などは、この綴りでフォルダの中の `spine_conformance_script.rs` や `transition_judge.rs` をテストと見分ける。

`alloc_talk` の組のフォルダは `talk_alloc_tests/` とする。`alloc_talk_tests/` にすると、`tools/test-all.ps1` の絞り込み `alloc_talk_tests::` がフォルダの全部のテストに当たる。中のモジュールの名前（`alloc_talk_tests`・`alloc_talk_shiori_tests`・`alloc_talk_ways_tests`）は変えない。

### Modified Files

**log-capture-kit**
- `src/lib.rs` — `read` の宣言と公開。
- `tests/alloc_count_guard_test.rs` — `KNOWN_DEV_DEPENDENTS` に areka-session と areka-placement を足す。
- `tests/with_default_guard_test.rs`・`tests/file_length_guard_test.rs`・`tests/workspace_scan_test.rs` — 移したファイルの道を書き換える。例外の件数は変えない。

**sample-ghost-kit**
- `src/lib.rs` — `emo2` の宣言。

**areka-placement**
- `src/lib.rs` — `#[cfg(test)]` の `#[global_allocator]`。
- `src/seat.rs` — `seat_alloc_tests` の宣言。
- `Cargo.toml` — `[dev-dependencies]` に `alloc-count-kit`。

**areka-runtime**
- `src/lib.rs` — `placement_tests` の宣言を `transition_judge_tests` に替え、`crate_source_test_support`・`spine_status_ledger_tests` などを宣言する。
- `src/{assets,consumer_ledger,script_impact,switch_assets,zorder_cue}.rs`・`src/frame.rs`・`src/frame/{switch,zorder_drain}.rs` — 移したテストと支えの宣言。
- `src/balloon_visibility.rs` — `phase` を外へ開く条件を `any(test, feature = "test-support")` に替える。今は、機能を付けない単体テストから `balloon_visibility::phase::test_support` を道で引けない。
- `src/frame.rs` — `display_scaling_test_support` を `#[cfg(test)]` に戻す（5.5）。
- `src/frame_transition_{atomicity,branch}_tests.rs`・`src/frame_transition_test_support.rs` — `crate::placement_tests::transition_judge` の道。

**areka-input**
- `src/pointer_test_support.rs` — `IDC_CROSS`・`IDC_HELP` を外へ開く（`switch_cursor` の 1 本が使う）。

**areka-session**
- `src/lib.rs` — `spine_tests`・`seated_frame_tests`・支えの宣言と、`#[cfg(test)]` の `#[global_allocator]`。`crate_source_test_support` の宣言は消す。
- `src/{boot_seam,ghost_quit,ghost_session,log_history,reload,runtime_boot,shell_balloon_switch}.rs` — 移したテストの宣言。
- `src/boot_shell_tests.rs` — `crate_source!` の道。
- `Cargo.toml` — `test-support` と `[dev-dependencies]`。

**areka**
- `src/main.rs` — 3 つの木の宣言を消し、`crash_report_tests`・3 つのフォルダ・支え・`main_*_tests` を宣言する。
- `src/sample_test_support.rs` — `acquire_emo2`・`emo2_root`・`emo2_balloon_root` を消し、`Emo2` と `type SpineHarness` を足す。`switch_rig`・`switch_rig_of` は残す。
- `src/{body_register,session_end_body,shared_shell_users}.rs`・`src/cli/parse.rs`・`src/mcp/check_script_judge.rs`・`src/menu/mod.rs` — 移したテストの宣言。
- 支えの前の道（`crate::session_tests::…`・`crate::runtime_tests::…`）を使う本体のテスト — `use` の行。`events_named` など記録の読み手を使う所が最も多い。
- `src/seat_cues_test_support.rs` — `play_into` を足す。
- `Cargo.toml` — `[dev-dependencies]`。

**道具と文書**
- `tools/test-all.ps1`・`crates/crate-survey/limits.toml`・`.kiro/steering/structure.md`・`doc/compat-architecture.md`・`doc/crate-survey.md`・`doc/emo2-conformance-scope.md`・`doc/ssp-mcp/areka-tools.md`・`doc/` の台帳（`property.toml`・`shiori.toml`）・木の名前を書いたソースのコメント。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces |
|---|---|---|---|
| 1.1 | 数え直して対応表を作る | 対応表・段 0 | `research.md` 14 章 |
| 1.2 | 持ち主のクレートに置く | 対応表 | — |
| 1.3 | 最も上の層に置く | 対応表 | — |
| 1.4 | `src/` の単体テスト | File Structure Plan | — |
| 1.5 | テストの単位で分ける | 対応表・分けるファイルの支え | — |
| 1.6 | 本体に残るテスト | 本体の置き場 | — |
| 1.7 | 支えだけが理由のテスト | 対応表の理由の欄 | — |
| 1.8 | 決まらないテストは報告 | 段 0・段 6 | — |
| 2.1 | 別のクレートの名前の木が無い | File Structure Plan・limits | `test_tree_lines` |
| 2.2 | 判定器を 1 まとまりに | `transition_judge_tests/` | — |
| 2.3 | 本体に残るテストの場所 | 本体の置き場 | — |
| 2.4 | 改名だけで済ませない | 突き合わせ | 後のクレートの欄 |
| 2.5 | 兄弟のファイルの決まり | 対応表 | — |
| 2.6 | 名前の重なり | 対応表 | — |
| 2.7 | 本物の親から宣言する | areka-runtime・areka-session の宣言 | — |
| 2.8 | 代わりの親を作らない | `spine_tests/`・`seated_frame_tests/` | — |
| 2.9 | 本番のビルドに入らない | 宣言の条件 | `#[cfg(test)]` |
| 3.1 | 本体を変えない | SpineHarness・渡す関数 | `type SpineHarness` |
| 3.2 | 本番のコードを変えない | Modified Files | — |
| 3.3 | 前後の一覧を取る | 突き合わせ | `cargo test --workspace -- --list` |
| 3.4 | 1 本ずつ当たる | 突き合わせ | — |
| 3.5 | 取り込んだら前の一覧を取り直す | 突き合わせ | — |
| 3.6 | 同じ前提 | 実行ファイルごとの前提 | — |
| 3.7 | 前提の宣言を足す | 実行ファイルごとの前提 | `#[global_allocator]` |
| 3.8 | 受け手の在るクレートに置く | 段 5・段 6 の確かめ | — |
| 3.9 | 全部通り、警告が増えない | Testing Strategy | — |
| 4.1 | 最も下に 1 つだけ | 支えの行き先の表 | — |
| 4.2 | 1 つのクレートなら `cfg(test)` | 支えの行き先の表 | — |
| 4.3 | 2 つ以上なら `test-support` | 支えの行き先の表 | — |
| 4.4 | 記録の読み手 | log-capture-kit の read | `events_named` ほか |
| 4.5 | 写さない | 支えの分け方 | — |
| 4.6 | 再公開を足さない | 支えの行き先の表 | — |
| 4.7 | 使われない支えを残さない | 段 7 | — |
| 4.8 | 足場は areka-session に 1 つ | SpineHarness | `SpineKit` |
| 4.9 | `[dependencies]` に検体と記録を置かない | SpineHarness・Cargo | — |
| 4.10 | 組む World を保つ | SpineHarness | — |
| 5.1 | 直接使う物だけ | Cargo の表 | — |
| 5.2 | 下の機能は直接付ける | Cargo の表 | — |
| 5.3 | 前後を並べる | 前後の報告 | — |
| 5.4 | 使うコードを示す | Cargo の表 | — |
| 5.5 | 使われない物は戻す | 段 7 | — |
| 5.6 | 使わない行を消す | 段 7 | — |
| 5.7 | 上の層に依存しない | limits | `dep_edge` |
| 5.8 | 本番に入らない | Cargo の表 | — |
| 5.9 | 外のクレートを足さない | Cargo の表 | — |
| 5.10 | lock と通知の文書 | 段 7 | `tools/test-all.ps1 -License` |
| 6.1 | 名指す物の一覧 | 段 0 | — |
| 6.2 | 見張りが同じファイルを調べる | 見張り | — |
| 6.3 | 例外の件数を増やさない | 見張り | — |
| 6.4 | 確保の 3 組を回す | 確保の組の段 | — |
| 6.5 | 0 本なら赤 | 確保の組の段 | — |
| 6.6 | 今も使う文書 | 文書の直し | — |
| 6.7 | 未完了の spec の文書 | 対応表 | `research.md` 14 章 |
| 6.8 | コメント | 文書の直し | — |
| 7.1 | 前後を測る | 前後の報告 | `crate-survey measure` |
| 7.2 | 報告の中身 | 前後の報告 | — |
| 7.3 | `test_tree_lines` の上限 0 | limits | — |
| 7.4 | 門が 0 件 | 段 8 | `crate-survey gate` |
| 7.5 | 置き場の決まりを 1 か所に | steering の直し | — |
| 7.6 | 各クレートの節 | steering の直し | — |
| 8.1 | どの段でも組める | Migration Strategy | — |
| 8.2 | 移動としてたどれる | Migration Strategy | `git mv` |
| 8.3 | 1 つの PR | Migration Strategy | — |
| 8.4 | 重なりを報告する | 段 0 | — |
| 8.5 | 新しいテストも移す | 段 8 | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Contracts |
|---|---|---|---|---|
| read | log-capture-kit | 記録を読む関数 | 4.4 | Service |
| emo2 | sample-ghost-kit | emo2 の検体の取得 | 4.3, 4.5, 4.9 | Service |
| SpineHarness | areka-session | 実 GPU・実 kanade・実 seriko をつないだ足場 | 3.1, 4.8–4.10 | Service |
| 移す支え | 各クレート | 土台の組み立てと再生 | 4.1–4.7 | Service |
| 実行ファイルごとの前提 | 各クレート | 確保器・落ちの報告・錠 | 3.6, 3.7 | — |
| 本体の置き場 | areka | 残る 155 本の場所 | 1.6, 2.3 | — |
| Cargo の表 | 背骨の 5 つ | `test-support` と依存 | 5.1–5.10 | — |
| 見張りと確保の組の段 | 道具 | 調べる範囲と本数を保つ | 6.2–6.5 | — |
| limits | crate-survey | 木と向きの上限 | 5.7, 7.3 | — |
| 突き合わせ | 使い捨て | 前後の一覧の照合 | 2.4, 3.3–3.5 | Batch |

### log-capture-kit

#### read（`src/read.rs`）

`session_tests/mod.rs` の関数を、名前と引数と戻りを変えずに `pub` で置く。クレートの根から公開し、使う側は `log_capture_kit::events_named` のように引く。

```rust
pub fn events_named<'a>(events: &'a [CapturedEvent], event: &str) -> Vec<&'a CapturedEvent>;
pub fn warn_or_worse(events: &[CapturedEvent]) -> Vec<&CapturedEvent>;
pub fn warns(events: &[CapturedEvent]) -> Vec<Option<&str>>;
pub fn levels_of(events: &[CapturedEvent], event: &str) -> Vec<tracing::Level>;
pub fn position_of(events: &[CapturedEvent], event: &str) -> Option<usize>;
pub fn count(events: &[CapturedEvent], event: &str, level: tracing::Level) -> usize;
/// 水準が `level` の件数（`shell_balloon_switch_tests.rs` から）。
pub fn level_count(events: &[CapturedEvent], level: tracing::Level) -> usize;
/// 台本の再生が残した `raw_ignored` の記録が `tag` を名指すことを確かめる（`script_impact_tests.rs` から）。
pub fn assert_ignored_warning(event: &CapturedEvent, tag: &str);
/// `event` の記録の (水準, `reason` の欄, `ghost` の欄)（`reload_tests.rs` の `refuse` から）。
pub fn refusals(events: &[CapturedEvent], event: &str) -> Vec<(tracing::Level, String, String)>;
/// `f` の間に今のスレッドで出た記録を、水準・出所・欄の 1 行ずつで返す（`spine.rs` から）。
pub fn capture_logs<F: FnOnce()>(f: F) -> Vec<String>;
```

ほかのクレートに前からある同じ名前の私有の関数は、4 つの木の外に在るので触らない。

### sample-ghost-kit

#### emo2（`src/emo2.rs`）

```rust
pub fn acquire_emo2() -> SampleRoot;
pub fn emo2_root() -> PathBuf;
pub fn emo2_balloon_root() -> PathBuf;
pub fn emo2_balloon(sample: &SampleRoot) -> PathBuf;
```

- 本体の `sample_test_support.rs` の 3 つと、`ghost_session_switch_tests.rs` の `emo2_balloon` を、中身を変えずに移す。
- 本体と areka-session の両方が使う。最も下の areka-session の `test-support` に置くと、`sample-ghost-kit` を `[dependencies]` に足すことになり 4.9 に反する。
- `emo2_root` が使う読むだけの複製は、前と同じくテストの実行ファイルごとに 1 つである。
- areka-runtime に前からある検体の取得は 4 つの木の外なので残す。

### areka-session

#### SpineHarness（`src/spine_harness_test_support.rs`）

`runtime_tests/spine.rs` を `git mv` で移し、`#[cfg(any(test, feature = "test-support"))] pub mod` で宣言する。型・欄・メソッドは `pub` にする。欄まで公開するのは、本体の `alloc_talk_test_support` が足場を値へ分解するためである。

検体と記録の捕捉は、トレイト `SpineKit` で受け取る。

```rust
/// 足場へ渡す、テストの側だけが引ける物。
pub trait SpineKit {
    /// 足場が落ちるまで持つ検体。
    type Sample;
    /// 起動の記録の無い検体を 1 つ取得する。
    fn acquire() -> Self::Sample;
    /// ゴーストのフォルダ。
    fn folder(sample: &Self::Sample) -> &Path;
    /// 同梱のバルーンのフォルダ。
    fn balloon(sample: &Self::Sample) -> &Path;
    /// `f` の間に今のスレッドで出た記録の行。
    fn capture_lines(f: impl FnOnce()) -> Vec<String>;
}

pub struct SpineHarness<K: SpineKit> {
    // 今の欄を、同じ順で持つ。`sample` の型だけが `K::Sample` になる。
}
```

使うクレートは、渡す物と別名を `#[cfg(test)]` の下に 1 つずつ書く。areka-session は `spine_tests/mod.rs`、本体は `sample_test_support.rs` に書く。

```rust
pub(crate) struct Emo2;
impl SpineKit for Emo2 {
    type Sample = SampleRoot;
    fn acquire() -> SampleRoot { acquire_emo2() }
    fn folder(sample: &SampleRoot) -> &Path { sample.folder() }
    fn balloon(sample: &SampleRoot) -> &Path {
        sample.balloon("emo2-kakukaku").expect("emo2 の同梱バルーン")
    }
    fn capture_lines(f: impl FnOnce()) -> Vec<String> { log_capture_kit::capture_logs(f) }
}
pub(crate) type SpineHarness = areka_session::spine_harness_test_support::SpineHarness<Emo2>;
```

- **本体が変わらない理由**: 別名のおかげで、`SpineHarness::boot("…")`・`SpineHarness::standard_backend("…")`・`let SpineHarness { … } = …` がそのまま通る。変わるのは `use` の行だけである（3.1）。
- **組む物が変わらない理由**: 変えるのは、検体の取得 1 か所・ゴーストの道 3 か所・バルーンの道 2 か所・記録の捕捉 1 か所（`attach_all`）だけである。World・系・席・欄の落ちる順は変えない（4.10）。
- 検体の値で受け取らず型で受け取る。値で受け取ると、`boot` などを呼ぶテストの本体に引数が増え、3.1 に反する。
- `impl StageSink for SpineHarness` は `spine_conformance_support.rs` に在り、足場と同じクレートへ移るので、そのまま書ける。
- `spine_harness_helpers_test_support.rs` の関数のうち、足場を受け取る 4 つは `<K: SpineKit>` を付ける。`opaque_count`・`boot_finished` は変えない。
- ファイルの名前は `_test_support.rs` で終える。ソースを読む見張り（`session_end_deadline_body_tests` ほか）が、この綴りで本番のファイルと分ける。

この形は、写しの作業場で確かめた。足場を移して本体の全部のテストが組め、`alloc_idle` の 7 本と `spine_boot_smoke` の 3 本が areka-session の実行ファイルで通った（`research.md` 13 章）。

#### `spine_tests/` と `seated_frame_tests/`

- `spine_tests/mod.rs` は、`Emo2`・別名・子の宣言と、子が `use super::*` で受け取る `use` の行を持つ。足場の子だったファイルをそのまま受ける。
- `seated_frame_tests/mod.rs` は子の宣言だけを持つ。`use areka_runtime::frame::*;` のような行を持たせると代わりの親になるので、直接の子が自分の `use` を書く（2.8）。`switch_finish_tests`・`frame_shell_box_integration_tests` のように、子のテストを自分で宣言しているテストのファイルは、その組のまま移す。`impl Cage` を持つ組は 1 つのまとまりで移るので、公開を広げない。
- `move_order_tests` は x64 だけで組む印 `#[cfg(all(test, target_pointer_width = "64"))]` を保つ。areka-runtime へ移る `remembered` の 3 本も同じである。

### 移す支えの行き先

| 支え | 使うクレート | 行き先 | 渡す物 |
|---|---|---|---|
| `write_descript` | session・本体 | areka-session の `descript_file_test_support.rs` | — |
| 読み直しの土台 `Rig`・`mcp`・`plant_reload`・`plant_ghost_switch` | session・本体 | areka-session の `reload_test_support.rs` | 根のフォルダと預かり物 `Box<dyn Any>` |
| 切替の要求の土台 `Rig`・`session`・`req`・`name`・`folder`・`PLAIN`・`sent`・`marker_folder`・`absolute` | session・本体 | areka-session の `shell_balloon_switch_request_test_support.rs` | 同上 |
| strict の再生と `Rec`・`split_body`・`facts`・`SHELL` | session・本体 | areka-session の `strict_replay_test_support.rs` | 記録の捕捉は呼ぶ側が包む。`Rec` は水準・出所・欄の列から作る |
| `crate_source!` と、その 2 本のテスト | runtime・session・本体 | areka-runtime の `crate_source_test_support.rs` | — |
| `gpu_frame_world`・`boot_wiring`・`advance_frame`・`reveal_text` | runtime・session | areka-runtime の `frame_gpu_cage_test_support.rs` | ゴーストとバルーンの道 |
| 倍率の知らせの `Cage` | runtime・session | areka-runtime の `frame_scale_notice_cage_test_support.rs` | — |
| `shell_built`・`balloon_built`・`FRAME_AT` | runtime・session | areka-runtime の `frame/switch_test_support.rs`。中で使う `empty_atlas`・`empty_world` は `frame_test_support.rs` に在る同じ中身を引く | — |
| `cues_of`・`row_covers`・`tag` | runtime・session | areka-runtime の `consumer_ledger_test_support.rs` | — |
| 台本の再生（`script_impact` の `play` の中身） | runtime・本体 | areka-runtime の `script_impact_test_support.rs` の `replay` | 記録の捕捉は呼ぶ側が包む |
| `MinimalGhost` | session | areka-session の `#[cfg(test)]` | — |
| `put_ghost`・`tree`・`junction`・`hold`・`unwritable`・`writable` | 本体 | 本体の `file_tree_test_support.rs` | — |
| `save_scope`・`read_back`・`publisher_of`・`routes` | 本体 | 本体の `memory_test_support.rs` | — |
| `remember_shell` | 本体 | `shared_shell_users_memory_tests.rs` に残し、`pub(crate)` に広げる | — |
| `resolve_boot_from`・`no_pick` | 本体 | 本体の `cli/parse_boot_config_test_support.rs` | — |
| `play_into` | 本体 | 本体の `seat_cues_test_support.rs` | — |
| `ghost_a`・`ghost_b`・`lap_rig`・`ask`・`scripted_inputs`・`systems_lens` ほか `ghost_session_switch_tests.rs` の中の支え | 本体 | 今のファイルに残す | — |
| `scope_bind_fixture_test_support` | 本体 | 動かさない | — |
| `put_memory`・`reservation` | session・本体 | `areka_session::session_end::test_support` を直接引く | — |

- `play`・`rig`・`refuse` のように、記録の捕捉か一時フォルダが要る関数は、テストのファイルに同じ名前で残し、中身を「捕まえて支えを呼ぶ」だけにする。テストの本体はその名前を呼び続けられる。
- `crate_source_test_support.rs` は `crate_path` の再公開を持たない（4.6）。使う側は `areka_runtime::source_text_test_support::crate_path` を引く。
- 自分のクレートのファイルを読む所は、今の決まりどおり相対の `include_str!` に書き換える。例は、areka-runtime へ移った `measure_template` が読む `assets.rs` である。

### 実行ファイルごとの前提

| 前提 | areka-placement | areka-runtime | areka-session | areka |
|---|---|---|---|---|
| 数える確保器 | `lib.rs` に足す | 在る | `lib.rs` に足す | `main.rs` に残す |
| 落ちの報告 | 在る | 在る | 在る（`crash_report_tests.rs`） | `runtime_tests/mod.rs` から `crash_report_tests.rs` へ移す |
| 検体の複製 | 在る形 | 在る形 | `sample-ghost-kit` の `emo2` | 同左 |
| 走るときのフォルダ | クレートの根 | 同左 | 同左 | 同左 |

- 足す確保器は `#[cfg(test)] #[global_allocator] static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();` である。本体と同じ書き方にする。
- 確保を数える区間の錠は `alloc-count-kit` が実行ファイルごとに持つ。`alloc_idle` と `alloc_talk` は別の実行ファイルに分かれるが、互いの確保は前と同じく混ざらない。
- 落ちの報告は、areka-session の `crash_report_tests.rs` と同じ形で本体にも 1 本置く。中身は areka-runtime の `crash_report_test_support` を指す。
- 相対の道で開くファイルは `env!("CARGO_MANIFEST_DIR")` から作られている。移した先で深さが変わる `include_str!` の道だけを直す。
- `alloc_idle_tests.rs` の `site_line` は、呼び出しの列から自分のクレートの仕掛けを `areka::_` の綴りで除く。移した先では `areka_session::_` に替える。変わるのは、失敗したときに出す文だけである。
- 1 ファイル 1,000 行の目安に近いファイル（`transition_judge_tests.rs` 999 行・`switch_finish_tests.rs` 986 行・`transition_judge.rs` 982 行）は、直した後の行数を確かめる。本番の `areka-runtime/src/frame/switch.rs` は 988 行あり、足すのはテストの宣言の行だけにして 1,000 行に収める。超えるときはテーマで兄弟のファイルへ分け、例外表へは足さない。

### 本体の置き場

- 試す部品のファイルが本体に在るテストは、その隣に置く。`cli/parse_boot_config_*`・`body_register_*`・`session_end_body_flow_tests.rs`・`shared_shell_users_memory_tests.rs`・`menu/menu_four_scope_tests.rs`・`mcp/check_script_judge_replay_tests.rs`・`main_*_tests.rs` が当たる。
- 本体の系を登録した World で切替・起動・読み直しを通すテストは、`body_switch_tests/` に置く。
- 本体のソースか書き込みの口を調べるテストは、`body_rule_tests/` に置く。
- 確保を数える 3 組は、`talk_alloc_tests/` に置く。

### Cargo の表

`test-support` の行の前と後は次のとおり。

| クレート | 付ける物 | 使うコード |
|---|---|---|
| areka-placement | 無し（変えない） | — |
| areka-runtime | `dep:areka-shiori-client`・`dep:crash-report-kit`・`dep:areka-user-data`・`areka-interface/test-support`・`areka-placement/test-support`・`dola/test-support`（変えない） | `spine.rs`・`crash_report_test_support.rs`・記憶の根を組む支え・席の支え・時刻の支え |
| areka-input | `areka-placement/test-support`（変えない） | 席の窓の支え |
| areka-session | 今の `dep:areka-shiori-client`・`dep:areka-emo-present`・`dep:areka-seriko`・`areka-interface/test-support`・`areka-runtime/test-support` | 切替の足場・倍率の支え・`SeatGhost::for_test` |
| | 足す `dep:areka-emo-compose` | `SpineHarness`（`ComposeMode`）・`strict_replay` |
| | 足す `dep:areka-emo-text` | `SpineHarness`（`spawn_emo_text`）・`strict_replay` |
| | 足す `areka-placement/test-support` | `SpineHarness`（`spawn_first_seat_windows`） |
| | 足す `dola/test-support` | `SpineHarness`（`at_ms`） |

今の行を 1 つずつ外して `cargo check` した結果、`areka-session` の `areka-interface/test-support` だけは外しても組める。areka-runtime の行から付いてくるためである。areka-session のコードが直接使うので残す（5.1・5.2）。

`[dev-dependencies]` の変更は次のとおり。

| クレート | 足す | 確かめて外す |
|---|---|---|
| areka-placement | `alloc-count-kit` | — |
| areka-runtime | — | — |
| areka-session | `alloc-count-kit`・`areka-emo-atlas`（`seated_frame_tests/` が使う）・`dola`（`test-support`） | — |
| areka | `areka-runtime`・`areka-placement`（どちらも `test-support`）。`areka-interface` の `test-support` は、本体のソースが使わないので付けない | `areka-user-data`・`areka-emo-text`・`areka-shiori-client`・`areka-input` の `test-support` のうち、移した後のソースが名指さないもの |

- areka-session の `areka-emo-text`・`areka-emo-compose` は、`[dependencies]` に `optional = true` で足す。`[dev-dependencies]` には今も在る。
- 「配置・実行系の支えは areka-session からだけ連鎖で開く」という本体の `Cargo.toml` のコメントは消す。
- 足す行はどれもワークスペースの中のクレートなので、外のクレートは増えない。

### 見張りと確保の組の段

**見張り**（6.2・6.3）: クレートの `src/` を歩く見張りは、歩く範囲がクレートの `src/` のままなので、移したファイルも調べる。段 0 の一覧で、次の 2 種を分けて控える。

- ファイルの道を書いた例外表。道だけを書き換える。`with_default_guard_test.rs` は `alloc_idle_tests.rs` を areka-session の道へ、`alloc_talk_test_support.rs` を `talk_alloc_tests/` の道へ替え、件数 14 を保つ。
- 本体の `src/` だけを歩く見張り。移したテストのファイルが範囲から出る。テストのファイルを読まない見張りなら変えない。テストのファイルも調べる見張りなら、歩く範囲に移した先のクレートを足す。

テストのファイルも調べる見張りは次の 2 本である。判定と期待する値は変えず、範囲だけを足す（3.1）。

| 見張り | 今の範囲 | 足すクレート |
|---|---|---|
| `readonly_body_tests.rs` の `engage_is_called_only_from_main_and_the_offline_dump` | areka・areka-session | areka-runtime・areka-placement・`log-capture-kit`・`sample-ghost-kit` |
| `readme_body_tests.rs` の `only_the_os_port_spells_shell_execute` | areka・areka-runtime・areka-input・areka-session | areka-placement・`log-capture-kit`・`sample-ghost-kit` |

足すクレートの `src/` に、見張りが違反とする綴りは今は無い。範囲は、ファイルを移した段で足す。段 0 の一覧でほかにも見つかったら、範囲を足さずに開発者へ報告する。

**確保の組の段**（6.4・6.5）: `tools/test-all.ps1` の `$allocTalk` の名前と実行ファイルは変わらない。3 組を回す段の中で、テストのプロセスが終わった後に次を足す。

- 終了コードが 0 で、記録に `^running [1-9]\d* tests?` に当たる行が無ければ、`$global:LASTEXITCODE = 1` にし、`no tests ran: <名前>` を出す。
- ほかの段の判定は変えない。

### limits

`crates/crate-survey/limits.toml` に次の行を足す。

| metric | 鍵 | max |
|---|---|---|
| `test_tree_lines` | 無し（ワークスペース全体） | 0 |
| `dep_edge` | areka-placement → areka-interface・areka-runtime・areka-input・areka-session・areka（`normal` と `dev`） | 0 |
| `dep_edge` | areka-runtime → areka-input・areka-session・areka（同じ） | 0 |
| `dep_edge` | areka-input → areka-session・areka（同じ） | 0 |
| `dep_edge` | areka-session → areka（同じ） | 0 |

理由の欄は、木の行が「テストは試す物の持ち主か、使う物のうち最も上の層のクレートに置く」、向きの行が「背骨のクレートは、テストの依存でも上の層を引かない」とする。`test_tree_lines` の行は、最後の木が消える段で足す。

### 突き合わせ

使い捨ての Python のスクリプトで行う。ほかの作業が後で使う見込みが無いので、`tools/` には置かない。

1. 着手の前に、`cargo test --workspace -- --list` と `cargo test --workspace -- --list --ignored` の出力を、実行ファイルごとに `target\` の下へ控える。後も同じ引数・同じターゲット・同じ環境で取る。
2. `research.md` の 14 章の表から、（前のクレート, 前のモジュール）→（後のクレート, 後のモジュール）の表を作る。分けたファイルは、テストの関数の名前で行き先を決める。
3. 前の一覧の名前を表で読み替え、後の一覧と多重集合で比べる。表に無いテストは、名前が変わらない物として比べる。
4. 余り・不足・総数の差・`#[ignore]` の差がどれも 0 件であることを示す。4 つの木の全部のテストが表のどれかの行に当たり、後のクレートが表と同じことも示す（2.4）。

`main` を取り込んでテストの数が変わったら、取り込んだ `main` で前の一覧を取り直す（3.5）。比べた数と日付は `research.md` に残す。3.4 が総数を同じに保つと決めているので、この spec は新しいテストを足さない。

### 前後の報告

段 0 と段 8 で `crate-survey measure` の JSON を `target\` の下へ控え、差を `research.md` に書く。書く物は、木ごとの行き先と本数、クレートごとのテストの数、`test-support` の行、`[dev-dependencies]` の行、`test_tree_lines` の値である。

### 文書の直し

- **steering**: `structure.md` の「Application Binary」の節から 3 つの木の項を消し、残る 3 つのフォルダを書く。「Placement・Runtime・Input・Session Crate」の節は、`test-support` を付ける相手と `[dev-dependencies]` を着地した形に直す。
- **置き場の決まり**: `structure.md` の兄弟のファイルの決まりの隣に、次の 4 点を 1 か所だけ書く（7.5）。(1) 試す物の持ち主のクレートに置く。(2) 引けない物を使うなら、使う物のうち最も上の層のクレートに置く。(3) 支えは使うクレートのうち最も下に 1 つだけ置く。検体・記録の捕捉は呼ぶ側が渡す。(4) `<クレートの名前>_tests` のフォルダを作らない。`limits.toml` が見張る。
- **台帳とほかの文書**: `doc/` の `property.toml`・`shiori.toml`・`compat-architecture.md` などの道を、14 章の表で書き換える。`crate-survey.md` の木の例は、今は無い名前の例として書き直す。
- **コメント**: 消えた木の名前を書いたコメントを直すか消す。`/comment-cleanup` の決まりに従う。`transition_signoff_procedure_tests.rs` が書く、使い手に見せる走らせ方の道も直す。
- `ukadoc-survey` の一般の例と、areka-ghost・wintf の自分の木の名前は、別の物なので変えない。

## Error Handling

移した先でテストが赤になったときは、次の順で扱う。期待する値は変えない。

| 起きた事 | 扱い |
|---|---|
| 名前が見つからない・曖昧 | 子の `use` の行を直す |
| 知らせの受け手か取り出しの段が無い | 受け手の在るクレートへ置き場を上げ、対応表の理由を直す（3.8） |
| 実行ファイルの前提が無い | 前提の宣言を足し、対応表に書く（3.7） |
| 置き場が決まらない | 移さずに、理由と案を報告する（1.8） |
| 確保の数が前と違う | 確保器と温めの前提を調べる。数は変えない |

## Testing Strategy

この spec は今あるテストを移すので、確かめは「同じテストが同じ前提で走る」ことに絞る。

- **段ごと**: 触ったクレートだけを `cargo test -p <クレート>` で回す。クレートが変わった `use` は `cargo check --workspace --all-targets` で確かめる。警告の数を段 0 と比べる。
- **機能だけの組み立て**: 背骨の 5 つを `cargo check -p <クレート> --features <クレート>/test-support` で 1 つずつ組む。ワークスペース全体で組むと、機能がまとめて付いて足りない依存に気付けない。
- **本番の組み立て**: `cargo build --release -p areka` と `cargo tree -p areka -e normal` で、`sample-ghost-kit`・`log-capture-kit`・`alloc-count-kit`・`crash-report-kit` が本番の依存に無いことを確かめる（5.8・4.9）。
- **確保**: `alloc_idle` の 5 本を areka-session で、`listing_*` の 2 本を areka-placement で、`alloc_talk` の 3 組を本体で回す。
- **道具**: 確保の組の段で、当たらない名前を 1 度だけ渡して赤になることを確かめ、戻す。
- **木の上限**: `test_tree_lines` の行を足した後、`src/` に `session_tests/` を 1 度だけ作って `crate-survey gate` が赤になることを確かめ、戻す。
- **全体テスト**: `/kiro-complete` で 1 回だけ回す。

## Migration Strategy

どの段の終わりでも、ワークスペースが組め、触ったクレートのテストが通る（8.1）。

| 段 | すること | 段の終わりの確かめ |
|---|---|---|
| 0 | 4 つの木を数え直して 14 章の表を直す。前の一覧と `crate-survey` の数を控える。木を名指す物と `src/` を読むテストを一覧にする。走っている spec との重なりを数え、あれば報告する | 前の一覧が在る |
| 1 | 記録の読み手を `log-capture-kit` へ、emo2 の取得を `sample-ghost-kit` へ、`crate_source!` を areka-runtime へ移し、全部の使う側の `use` を直す。本体の落ちの報告を `crash_report_tests.rs` へ移す | 3 つのクレートと背骨のテスト |
| 2 | areka-runtime の `placement_tests/` を `transition_judge_tests/` と兄弟のファイルへ移す | areka-runtime |
| 3 | 本体の `placement_tests/` を areka-runtime と本体へ分け、木を消す | areka-runtime・areka |
| 4 | areka-runtime の `test-support` へ支えを足し、`runtime_tests/` のうち areka-runtime と areka-placement へ行くテストを移す。areka-placement の確保器を据える | areka-placement・areka-runtime・areka |
| 5 | `SpineHarness` を areka-session へ移し、依存を足し、`spine_tests/` を移す。areka-session の確保器を据える。最初に `alloc_idle` が通ることを確かめる | areka-session・areka |
| 6 | `seated_frame_tests/`、`runtime_tests/` の残り、`session_tests/` の順に移し、本体に残る物を新しい場所へ置いて 2 つの木を消す | areka-session・areka |
| 7 | 使われない支えと依存の行を外し、`test-support` の物を `cfg(test)` へ戻す。`Cargo.lock` と `THIRD-PARTY-NOTICES.md` を作り直す | 機能だけの組み立て |
| 8 | `limits.toml`・`tools/test-all.ps1`・文書・steering・コメントを直す。突き合わせと前後の報告を書く。着地の前に取り込んだ `main` の新しいテストを移す | 突き合わせ 0 件・`crate-survey gate` 0 件 |

- 見張りの例外表と、台帳の道のうちテストが読むものは、ファイルを移した段で直す。段 8 まで残すと、間の段が赤になる。`transition_signoff_procedure_tests.rs` が文字列で持つ `src/placement_tests/…` の道は、段 2 で直す。
- まだ組んで確かめていない種類の移動は、段の始めに 1 つずつ組む。段 4 は areka-placement の確保器、段 6 は `seated_frame_tests/`・`session_tests/` のテスト・分けるファイルが当たる。
- 移すコミットでは `git mv` を使い、同じコミットの直しを `use` と宣言の行に限る。ファイルを分けるときは、行が多く残る側を `git mv` で移し、少ない側を新しいファイルにする（8.2）。
- 段は積み重ねるだけで、1 本の spec・1 つの PR で着地する（8.3）。段の途中で止めるときは、その段のコミットを戻す。

## 設計の話し合いで決めたこと

1. **emo2 の取得の置き場**: `sample-ghost-kit` に置く。areka-session に置くと、`[dependencies]` に `sample-ghost-kit` が要り、4.9 に反する。
2. **`crate_source!` の 2 本のテスト**: マクロと一緒に areka-runtime へ移す。対応表に行を足し、突き合わせでも読み替える。
3. **本体の使われない定数**: `switch_cursor` が移ると、本体の生成物 `bindings.rs` の `IDC_CROSS`・`IDC_HELP` を使う所が無くなる。3.2 に従い、`bindings.rs` と `crates/tool-bindings/src/areka.txt` は変えない。`bindings` は使われない物の警告を止めていないので、`main.rs` の `mod bindings;` に `#[cfg_attr(test, allow(dead_code))]` を付け、テストのビルドでだけ止める。通常のビルドは、使われない物の警告を今までどおり出す。
4. **テストのソースも調べる見張りの 2 本**: 歩く範囲に移した先のクレートを足す（「見張りと確保の組の段」の表）。

## Supporting References

- `research.md` 13 章 — 設計の前に組んで確かめた事と、残る確かめ。
- `research.md` 14 章 — ファイルごとの対応表。
- `.kiro/specs/completed/crate-tangle-interface/design.md` — 層の間の決まり。

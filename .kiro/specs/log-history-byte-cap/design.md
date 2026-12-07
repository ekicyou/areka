# Design Document: log-history-byte-cap

> コードは「何の定義か」（型名・関数名・定数名＋ファイルパス）で指し、行番号では指さない。
> 調べの証跡（標準ライブラリの文書と実装の読み・案の比べ）は [research.md](research.md) の「設計の段の調べと決め」にある。本書は結論だけを書く。

## Overview

**Purpose**: MCP の `get_log` が読む記録の履歴（`crates/areka-session/src/log_history.rs` の `History`）に、件数と字数に加えて、種類ごとのバイトの合計の上限（2 MiB）を持たせる。`label`・`name` にも本文と同じ字数の上限を当て、残す文字列が数えたバイト数より大きな領域を握らないようにする。これで、どんな記録が続いても履歴の大きさは決まった値で頭打ちになる。

**Users**: areka を常駐させて使う人は、履歴の費用が中身しだいで膨らまないことを得る。AI エージェントで `get_log` を読む人は、`since_id` の続きの読み方を今と同じに使い続ける。後続の `mcp-user-response` は、同じ形の上限の持ち方を手本にする。

**Impact**: 入れ物の唯一の入口 `History::push` に「3 つの欄を切って縮める」と「件数かバイトの合計が上限を超える間、その種類の最古から捨てる」を足す。`draft` は本文の切り方を共通の関数へ移し、`label`・`name` にも同じ関数を当てる。公開の型（`Draft`・`Record`）の形と `get_log` の入出力は変えない。

### Goals

- 種類ごとに、残す記録の数えたバイト数（`label`・`name`・本文の UTF-8 のバイト数の和）の合計が 2,097,152 バイト以下であることを、入口 1 か所の構造で保つ。
- 残す 3 つの欄はどれも 4,096 字以下（超えたら先頭 4,096 字＋` ...(truncated)`）で、`capacity()` が `len()` に等しい。
- 通し番号・`last_id`・`since_id` の意味と既存のテストの期待を 1 つも変えない。
- 上限の値を取り決めの文書 §5 に書き、文書とコードの値の一致をテストで縛る。

### Non-Goals

- 記録の種類・振り分けの規則・記録を積む側（tracing の層の欄の集め方・取り決めの target を出す行）の変更。
- `get_log` のツールの入出力（`crates/areka/src/mcp/get_log.rs` の本番のコード）の変更。
- 写しの窓（`capture_begin`〜`capture_finish`）の上限。
- 一時の写し（`snapshot` の深い複製・`Fields` の欄の 2 つの形・`get_log` の答えの文字列）の大きさの上限。どれも呼び出しの間だけ生きて溜まらない。
- 確保器の内側の余り（ヒープの塊の頭・粒度の丸め）と、1 件ごとに決まった大きさの部分（番号・時刻・種類・`Arc`・列の枠＝約 112 バイト）。件数の上限で種類ごとに約 0.11 MB に頭打ちになる。
- `UNKEPT_TARGETS` の件（`audit-app-leftovers`）、`mcp-user-response` の利用者の応答の履歴。

## Boundary Commitments

### This Spec Owns

- `crates/areka-session/src/log_history.rs` の上限の部分: 字数の上限の定数（`TEXT_CAP_CHARS`＝今の `BODY_CAP_CHARS` を改名）・印 `TRUNCATED_SUFFIX`・種類ごとのバイトの上限 `PER_KIND_BYTE_CAP`・1 件の最大が上限に収まることのコンパイル時の確かめ・欄を切って縮める関数 `fit_text`・数えたバイト数 `Record::counted_bytes`・`History` の種類ごとの合計の欄 `bytes`・`History::push` の捨てる繰り返し・`draft` の 3 つの欄への `fit_text` の適用。
- 兄弟のテスト: 新しい `crates/areka-session/src/log_history_cap_tests.rs`、`log_history_convention_tests.rs` の文書と定数の一致の試験、`crates/areka/src/mcp/get_log_tests.rs` の上限で捨てた後の `since_id` の試験。
- 取り決めの文書 `doc/ssp-mcp/log-convention.md` §5（上限の節）の書き足し。

### Out of Boundary

- `crates/areka/src/mcp/get_log.rs`・`reload.rs`・`sakurascript.rs`（本番のコード 0 行）。`kanade_fake_test_support.rs`（0 行）。
- `log_history.rs` のうち、`RULES`・`UNKEPT_TARGETS`・`classify`・`body_text`・tracing の層とフィルタ・写しの窓・`local_now`／`local_hms`・`init`・`STORE` の排他の約束（どれも 0 行。`snapshot` の順のテストも触らない）。
- `Draft`・`Record`・`Stamp`・`Kind` の公開の形（欄の型を `Box<str>` 等へ変えない）。
- `Cargo.toml`・`Cargo.lock`（0 行）と、`windows` クレートの新しい呼び出し（0 件）。

### Allowed Dependencies

- 標準ライブラリだけ（`String::truncate`・`String::shrink_to_fit`・`str::char_indices`・`VecDeque`・`Arc`）。新しい依存は 0。
- テストは既存の足場だけ（`log_history` の子モジュールとして非公開の欄を読む・`crates/areka` の `get_log_tests.rs` の `answer` と `History::new()`）。
- **依存の向き**: `get_log` → `log_history`（今のまま）。`log_history` は `mcp` を知らない。`fit_text` と上限の定数は `log_history` の中に閉じる（`pub(crate)`）。

### Revalidation Triggers

- `PER_KIND_BYTE_CAP`・`TEXT_CAP_CHARS`・`TRUNCATED_SUFFIX`・`PER_KIND_CAP` の値を変える → 取り決めの文書 §5（テストが赤にする）と、1 件の最大のコンパイル時の確かめ。
- 数えるバイトの範囲（3 つの欄）を変える、または欄の型を変える → `get_log.rs` の `render`・`get_log_tests.rs`・`mcp-user-response`（同じ形を手本にしている）。
- 捨てる順（同じ種類の列の先頭から）を変える → `since_id` の読み方（要件 3）と `get_log_tests.rs`。
- `windows-rs-migration` がこのファイルを書き換えるときは、`push` と `draft` の上限の部分を同じ形で残す（兄弟のテストが見張る）。

## Architecture

### Existing Architecture Analysis

- 置き場へ入れる口は `History::push` だけで、`rows` は非公開。本番の道（`HistoryLayer::on_event` → `draft` → `record`）も、公開の直の口（`record`・`History::push`）も、全部 `push` を通る。
- `STORE: Mutex<History>` の排他の中では tracing のマクロも呼び手の処理も走らせない約束がある。毒された排他は `lock` が中身を取り出して続ける（`push` に失敗の道が無いことが前提）。
- 今の不具合: `draft` の `body.truncate(cut)` は `capacity` を保つので、長い本文は 4,096 字に切られても元の長さの領域を握ったまま残る。`body_text` の `format!` の伸びでも `capacity` が `len` を上回りうる。直に積む `Draft` の欄の `capacity` は呼び手しだい。

### Architecture Pattern & Boundary Map

既存の形（入口 1 つ・種類ごとの列・先頭から捨てる）を伸ばすだけで、新しい型・新しい本番のファイルは作らない。

```mermaid
flowchart TB
    OnEvent[HistoryLayer on_event] --> Draft[draft]
    Draft -->|3 つの欄に fit_text| Record[record]
    Direct[History push を直に呼ぶテスト] --> Push
    Record -->|STORE の排他| Push[History push]
    Push -->|3 つの欄に fit_text 冪等| Count[last_id を 1 増やし 列の末尾へ積み bytes を足す]
    Count --> Loop{件数 または bytes が上限超え}
    Loop -->|はい| Pop[その種類の列の先頭を捨て bytes を引く]
    Pop --> Loop
    Loop -->|いいえ| Done[振った番号を返す]
```

**Architecture Integration**:
- Selected pattern: 入口 1 か所の不変条件（案 A）＋`draft` での前倒し（案 C の切る所だけ）。`fit_text` は冪等なので、`draft` で切って縮めた欄は `push` で同じ文字列のまま変わらない。本番の道では縮める再確保が排他の外で済み、直に積む口は `push` が守る。`draft` で切った欄（4,096 字＋印）は 4,096 バイトを超えるので、`push` の `fit_text` は先頭 4,096 字を走査し直して印を付け直す（再確保なし・結果は同じ）。この走査の費用は受け入れる（長い欄の記録は稀で、走査は先頭 4,096 字で止まる）。
- Domain/feature boundaries: 上限の規則は `log_history.rs` の中に閉じる。`get_log` は残った記録を読むだけ。
- Existing patterns preserved: 種類ごとの列・`VecDeque` の先頭から捨てる・全種類で 1 本の番号・排他の中で tracing を呼ばない・`push` に失敗の道が無い。
- New components rationale: `fit_text`（3 つの欄と 2 つの口で同じ規則を 1 か所に）、`bytes`（O(1) の合計）、`counted_bytes`（積む時と捨てる時で同じ数え方を 1 か所に）。
- Steering compliance: 依存の追加 0・`windows` の新しい呼び出し 0・兄弟のテスト・1 ファイル 1,000 行の目安。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| Backend / Services | Rust 標準ライブラリ（ワークスペースの stable・2024 edition） | 文字列の切り詰めと確保の縮め・列 | 新しい依存 0。`String::shrink_to_fit` の約束は下の「確保の縮めの約束」 |

## File Structure Plan

### Directory Structure

```
crates/areka-session/src/
├── log_history.rs                    # 上限の定数・fit_text・counted_bytes・History.bytes・push の捨てる繰り返し・draft の適用（変更）
├── log_history_cap_tests.rs          # 新規: バイトの上限・字数の上限・確保の縮めの決定論テスト（子モジュール cap_tests）
├── log_history_tests.rs              # 定数の改名の 1 か所だけ（変更）
├── log_history_capture_tests.rs      # 定数の改名の 2 か所だけ（変更）
└── log_history_convention_tests.rs   # 文書 §5 と定数の一致の試験を足す（変更）
crates/areka/src/mcp/
└── get_log_tests.rs                  # バイトの上限で捨てた後の since_id の試験を足す（変更）
doc/ssp-mcp/
└── log-convention.md                 # §5 に上限の行を書き足す（変更）
```

### Modified Files

- `crates/areka-session/src/log_history.rs` — `BODY_CAP_CHARS` を `TEXT_CAP_CHARS` へ改名し、`PER_KIND_BYTE_CAP` とコンパイル時の確かめ、`fit_text`、`Record::counted_bytes`、`History::bytes`、`push` の新しい形、`draft` の 3 つの欄への適用、`#[path = "log_history_cap_tests.rs"] mod cap_tests;` を足す。`//!` の頭書きの「種別ごとに [`PER_KIND_CAP`] 件まで持つ」の行にバイトの上限を足し、`push` の `///` を新しい振る舞いに合わせる。増えは約 30 行（583 → 約 615 行）。
- `crates/areka-session/src/log_history_tests.rs` — `body_is_cut_after_4096_chars_counting_characters` の `BODY_CAP_CHARS` を `TEXT_CAP_CHARS` へ（期待は変えない）。
- `crates/areka-session/src/log_history_capture_tests.rs` — `BODY_CAP_CHARS` の 2 か所を `TEXT_CAP_CHARS` へ（期待は変えない）。
- `crates/areka-session/src/log_history_convention_tests.rs` — 文書 §5 の節を読み、定数の値（桁区切りの形）と印が書かれていることを確かめる試験 1 本と小さな補助を足す（344 → 約 380 行）。
- `crates/areka/src/mcp/get_log_tests.rs` — バイトの上限で error の列の古い記録が捨てられた履歴を作り、`answer` を `since_id` 付きで呼ぶ試験を足す（464 → 約 520 行）。
- `doc/ssp-mcp/log-convention.md` — §5 の「本文の上限」の行を「本文・表示の語・名の上限」に広げ、「バイトの合計の上限」の行を足す。

## System Flows

上の図が `push` の流れのすべて。決めの要点:
- **積んでから捨てる**: 新しい記録を列の末尾に積み、合計に足した後で、先頭から捨てる。1 件の最大（49,197 バイト）が上限より小さいことをコンパイル時に確かめているので、繰り返しは新しい記録に届く前に必ず止まる（1.4）。
- **捨てるのは同じ種類の列の先頭だけ**: 他の種類の列と合計は触らない（1.5）。列の中の番号は昇順のまま（3.2）。
- **番号は捨てる働きと独立**: `last_id` は `push` の先頭で 1 増えるだけ（3.1・1.7）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 種類ごとの合計 ≤ 2 MiB | `PER_KIND_BYTE_CAP`・`History::bytes`・`Record::counted_bytes`・`History::push` | `push` | 捨てる繰り返し |
| 1.2 | 超えたら最古から捨てる | `History::push` | `push` | 捨てる繰り返し |
| 1.3 | 件数とバイトの両方の内になるまで | `History::push`（条件は `len > PER_KIND_CAP \|\| bytes > PER_KIND_BYTE_CAP`） | `push` | 捨てる繰り返し |
| 1.4 | 積んだ記録は残る | コンパイル時の確かめ・積んでから捨てる順 | `push` | 積んでから捨てる |
| 1.5 | 他の種類を変えない | 種類ごとの列と `bytes[k]` | `push` | 同じ種類だけ |
| 1.6 | ≤ 2,097 バイト/件なら 1,000 件 | `PER_KIND_BYTE_CAP` ≥ 2,097 × 1,000 | `push` | 件数だけが効く |
| 1.7 | 捨てても記録・番号を増やさない | `push` に tracing を置かない・`last_id` は先頭で 1 回だけ | `push` | — |
| 1.8 | 握る大きさ ≤ 数えたバイト数 | `fit_text` の `shrink_to_fit` | `fit_text` | `draft`・`push` の両方 |
| 2.1 | `label` を 4,096 字＋印 | `fit_text`・`TEXT_CAP_CHARS` | `fit_text` | `draft`・`push` |
| 2.2 | `name` を 4,096 字＋印 | `fit_text`・`TEXT_CAP_CHARS` | `fit_text` | `draft`・`push` |
| 2.3 | 本文の上限は今のまま | `fit_text`（今の `draft` の切り方と同じ式） | `draft` | `draft` |
| 2.4 | どの口でも当てる | `History::push` が 3 つの欄に `fit_text` | `push` | 直に積む口 |
| 2.5 | ≤ 4,096 字は変えない | `fit_text` の近道と境 | `fit_text` | — |
| 2.6 | スカラー値で数え 1 字を割らない | `char_indices().nth(TEXT_CAP_CHARS)` の境で切る | `fit_text` | — |
| 3.1 | 通し番号の決まり | `last_id`（変更なし） | `push`・`last_id` | — |
| 3.2 | `since_id` で残りが古い順に欠けず | 先頭からだけ捨てる | `get_log::answer`（変更なし） | — |
| 3.3 | `get_log` の入出力を変えない | `get_log.rs` 0 行 | — | — |
| 3.4 | 最後の番号の後の記録が読める | 1.4 と 3.1 | `push` の返す番号 | — |
| 3.5 | 既存テストを期待を変えずに通す | 既存の記録は小さく件数の上限だけが効く。改名は識別子だけ | — | — |
| 4.1 | 長い 3 つの欄で合計 ≤ 上限を毎回 | `log_history_cap_tests.rs` | — | — |
| 4.2 | 最古から捨て、番号昇順・最新が残る | `log_history_cap_tests.rs` | — | — |
| 4.3 | 他の種類は変わらない | `log_history_cap_tests.rs` | — | — |
| 4.4 | ≤ 2,097 バイトなら 1,000 件 | `log_history_cap_tests.rs` | — | — |
| 4.5 | 字数の境・多バイト・直に積む口 | `log_history_cap_tests.rs` | — | — |
| 4.6 | 捨てた後の `since_id` | `get_log_tests.rs` | `answer` | — |
| 4.7 | 時刻・スレッド・置き場に依らない | 手元の `History::new()` と決まった `Stamp` だけ | — | — |
| 4.8 | 1 ファイル 1,000 行の内 | 新しい兄弟ファイル（約 250 行）・既存ファイルの増えは小さい | — | — |
| 5.1 | 文書にバイトの上限 | `log-convention.md` §5 | — | — |
| 5.2 | 文書に `label`・`name` の上限と `ghost_name` の注意 | `log-convention.md` §5 | — | — |
| 5.3 | 文書とコードの値の一致 | `log_history_convention_tests.rs` の §5 の試験 | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| 上限の定数 | log_history | 字数・印・バイトの上限の値と、1 件の最大が収まることの確かめ | 1.1, 1.4, 1.6, 2.1, 2.2, 2.3, 5.3 | — | State |
| `fit_text` | log_history | 1 つの欄を 4,096 字＋印に切り、確保を長さに縮める（冪等） | 1.8, 2.1, 2.2, 2.3, 2.5, 2.6 | 標準ライブラリ（P0） | Service |
| `draft`（変更） | log_history | 3 つの欄に `fit_text` を排他の外で当てる | 1.8, 2.1, 2.2, 2.3 | `fit_text`（P0） | Service |
| `History`（変更） | log_history | 種類ごとの合計を持ち、件数とバイトの上限の内に保つ | 1.1〜1.7, 2.4, 3.1, 3.2, 3.4 | `fit_text`（P0）・`Record::counted_bytes`（P0） | Service, State |
| 取り決めの文書 §5 | doc | 上限の値と働きを書く | 5.1, 5.2, 5.3 | 定数（P1・テストで縛る） | — |
| 兄弟のテスト | tests | 上限・境・`since_id` を固定する | 3.5, 4.1〜4.8, 5.3 | `History`（P0）・`get_log::answer`（P0） | — |

### log_history

#### 上限の定数

| Field | Detail |
|-------|--------|
| Intent | 上限の値を 1 か所で持ち、1 件の最大が種類ごとの上限に収まることをコンパイル時に確かめる |
| Requirements | 1.1, 1.4, 1.6, 2.1, 2.2, 2.3, 5.3 |

```rust
/// 本文・表示の語・名の上限（`char` の数）。
pub(crate) const TEXT_CAP_CHARS: usize = 4096;
/// 上限を超えた欄の末尾に付ける印。
pub(crate) const TRUNCATED_SUFFIX: &str = " ...(truncated)";
/// 種別ごとに残す記録の、表示の語・名・本文の UTF-8 のバイト数の和の上限。
pub(crate) const PER_KIND_BYTE_CAP: usize = 2 * 1024 * 1024;

// 1 字は最大 4 バイト。積んだばかりの 1 件が上限で捨てられないための前提。
const _: () = assert!(3 * (TEXT_CAP_CHARS * 4 + TRUNCATED_SUFFIX.len()) <= PER_KIND_BYTE_CAP);
```

- `BODY_CAP_CHARS` は本文だけの名で中身と合わなくなるので `TEXT_CAP_CHARS` に改名する（値は同じ）。
- 1,000 件 × 2,097 バイト ＝ 2,097,000 ≤ 2,097,152 なので、1 件 2,097 バイト以下の記録だけなら件数の上限だけが効く（1.6）。

#### `fit_text`

| Field | Detail |
|-------|--------|
| Intent | 1 つの欄を字数の上限に切り、確保を長さに縮める |
| Requirements | 1.8, 2.1, 2.2, 2.3, 2.5, 2.6 |

**Contracts**: Service [x]

##### Service Interface

```rust
/// 欄を [`TEXT_CAP_CHARS`] 字に切って印を付け、確保を長さに縮める。
pub(crate) fn fit_text(s: &mut String) {
    if s.len() > TEXT_CAP_CHARS
        && let Some((cut, _)) = s.char_indices().nth(TEXT_CAP_CHARS)
    {
        s.truncate(cut);
        s.push_str(TRUNCATED_SUFFIX);
    }
    s.shrink_to_fit();
}
```

- Preconditions: なし（どんな `String` でもよい）。
- Postconditions: `s.chars().count() <= TEXT_CAP_CHARS` なら中身は変わらない。超えていれば中身は「元の先頭 `TEXT_CAP_CHARS` 字 ＋ `TRUNCATED_SUFFIX`」。どちらでも `s.capacity() == s.len()`。
- Invariants: 冪等（`fit_text` を 2 度当てても 1 度と同じ）。切った結果の先頭 4,096 字は元の先頭 4,096 字と同じなので、もう一度切っても同じ文字列になる。`draft` と `push` の両方で当てても結果は変わらない。
- バイト数が 4,096 以下なら字数も 4,096 以下なので走査を省く。超える場合の走査は先頭 4,096 字までで止まる（元の長さに比例しない）。
- `shrink_to_fit` は `capacity() > len()` のときだけ再確保する。

**確保の縮めの約束**（1.8 の根拠）: 標準ライブラリの `String::shrink_to_fit` の文書は「この `String` の容量を長さに合わせて縮める」と書き、文書の例は縮めた後の `capacity()` が長さと等しいことを確かめている。`Vec` の文書は「`capacity()` は求めた容量以上・確保器が実際に渡した大きさ以下」を約束する。したがって、縮めた後に `capacity()` が報告するのは、確保器へ求めた大きさ（＝長さ）であり、確保器の内側の丸めは含まない。本 spec は「握る大きさ」を確保器へ求めた大きさ（`capacity()`）で数え、確保器の内側の余りは 1 件ごとに決まった大きさに近い部分として数えない（要件の裁定 3 と同じ扱い）。

#### `draft`（変更）

| Field | Detail |
|-------|--------|
| Intent | 下書きの 3 つの欄に、排他の外で `fit_text` を当てる |
| Requirements | 1.8, 2.1, 2.2, 2.3 |

- 今の本文の切り方（`char_indices().nth(BODY_CAP_CHARS)` → `truncate` → `push_str`）を `fit_text(&mut body)` に置き換える。結果の文字列は今と同じ（2.3・3.5）。
- `label`・`name` も `to_string()` で作った後に `fit_text` を当てる。本番の道では `push` に届く前に 3 つの欄が切れて縮んでいるので、`STORE` の排他の中の `fit_text` は再確保をしない。4,096 字以下の欄は比べるだけで、切った欄は先頭 4,096 字を走査し直して同じ文字列に戻す。
- 署名・`Option<Draft>` を返す形・振り分けは変えない。

#### `History`（変更）

| Field | Detail |
|-------|--------|
| Intent | 種類ごとの列と合計を持ち、件数とバイトの上限の内に保つ |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 2.4, 3.1, 3.2, 3.4 |

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
impl Record {
    /// 上限で数えるバイト数（表示の語・名・本文の UTF-8 の長さの和）。
    pub(crate) fn counted_bytes(&self) -> usize {
        self.label.len() + self.name.len() + self.body.len()
    }
}

pub struct History {
    last_id: u64,
    /// 添え字は `Kind` の宣言順。
    rows: [VecDeque<Arc<Record>>; 5],
    /// 種別ごとの `counted_bytes` の和（`rows` と同じ添え字）。
    bytes: [usize; 5],
}

impl History {
    /// 番号を振って積む。その種別の件数かバイトの和が上限を超えたら、最古から捨てて収める。
    /// 振った番号を返す。
    pub fn push(&mut self, at: Stamp, mut draft: Draft) -> u64 {
        for s in [&mut draft.label, &mut draft.name, &mut draft.body] {
            fit_text(s);
        }
        self.last_id += 1;
        let k = draft.kind as usize;
        let record = Arc::new(Record { id: self.last_id, at, kind: draft.kind,
            label: draft.label, name: draft.name, body: draft.body });
        self.bytes[k] += record.counted_bytes();
        self.rows[k].push_back(record);
        while self.rows[k].len() > PER_KIND_CAP || self.bytes[k] > PER_KIND_BYTE_CAP {
            let Some(old) = self.rows[k].pop_front() else { break };
            self.bytes[k] -= old.counted_bytes();
        }
        self.last_id
    }
}
```

- Preconditions: なし（`Draft` の欄は任意の長さ・任意の容量でよい）。
- Postconditions: 積んだ記録はその種類の列の末尾にある。その種類の `rows[k].len() <= PER_KIND_CAP` かつ `bytes[k] <= PER_KIND_BYTE_CAP`。他の種類の列と合計は変わらない。残る全記録の 3 つの欄は `capacity() == len()`。
- Invariants: すべての `k` で `bytes[k]` は `rows[k]` の `counted_bytes` の和に等しい。列の番号は昇順。`last_id` は `push` 1 回で 1 だけ増え、捨てても減らない。`push` は tracing のマクロを呼ばず、パニックの道を持たない（`pop_front` の `None` は `break` で抜ける。`lock` の毒からの回復の前提をそのまま保つ）。
- `new()` は `bytes: [0; 5]` を足すだけで `const fn` のまま。
- 捨てた記録の `Arc` を `snapshot` が握っていれば、その写しが落ちるまで生きる。これは呼び出しの間の一時の写しで、溜まらない（Non-Goals）。

##### State Management

- State model: `History` は `STORE: Mutex<History>` の中にだけあり、`bytes` も同じ排他で守る。
- Concurrency strategy: 今のまま（`record`・`snapshot`・`last_id` の 3 か所だけが排他を握る）。排他の中の追加の仕事は、本番の道では 4,096 字以下の欄の比べと、切った欄の先頭 4,096 字の走査し直し（再確保なし）と、O(1) の足し引きと、捨てる件数ぶんの `pop_front`（償却で 1 件あたり O(1)）。

**Implementation Notes**
- Integration: 既存の呼び手（`record`・`get_log_tests.rs` の `push`・`kanade_fake_test_support.rs` の `record_one`・既存のテストの `draft_of`）は署名が同じなので変えない。
- Validation: `log_history_cap_tests.rs` は子モジュールなので `bytes` を直に読み、列から数え直した和と比べる。
- Risks: `bytes` の足し引きの漏れ → 毎回の数え直しの比較で捕まえる。

### doc

#### 取り決めの文書 §5

`doc/ssp-mcp/log-convention.md` の「## 5. 上限・`RUST_LOG`・通し番号」の箇条を次の形にする（語は文書の今の書き方に合わせる）。

- **件数の上限**（今のまま）。
- **バイトの合計の上限**（新しい行）: 種別ごとに 2,097,152 バイト（2 MiB）。数えるのは記録 1 件の表示の語・名・本文の UTF-8 のバイト数の和で、番号・時刻・種別は数えない。新しい記録を積んで件数かバイトの合計が上限を超えたら、その種別のいちばん古い記録から、両方が上限の内に収まるまで捨てる。他の種別は減らない。積んだばかりの記録は捨てない（1 件の最大は 49,197 バイトで、上限より十分小さい）。
- **本文・表示の語・名の上限**（今の「本文の上限」の行を広げる）: 本文・`label`・`name` のどれも 4,096 文字（バイト数でなく文字数）。超えた分は捨て、末尾に ` ...(truncated)` を付ける。4,096 文字を超える名のゴーストは、記録の名が切られるので、`get_log` の `ghost_name` で絞り込んでも当たらない。
- **`RUST_LOG` と独立**・**通し番号**・**時刻**（今のまま）。

## Data Models

### Domain Model

- 集約: `History`（通し番号 1 本＋種類ごとの列 5 本＋種類ごとの合計 5 つ）。
- 不変条件: 種類ごとに 件数 ≤ 1,000・合計 ≤ 2,097,152・合計 ＝ 列の `counted_bytes` の和・番号は昇順。記録の 3 つの欄はどれも 4,096 字（＋印）以下で `capacity() == len()`。
- `Record`・`Draft` の欄の形は変えない（`String` のまま）。

## Error Handling

### Error Strategy

失敗の道は足さない。上限で捨てるのは失敗ではなく、件数の上限と同じ「古い順」の働きなので、ログも印の記録も出さない（1.7）。`fit_text` の再確保が確保に失敗した場合は、標準ライブラリの既定（確保の失敗の扱い）に任せる。今の `String` の操作と同じ扱いで、`push` に新しいパニックの道は無い。

### Monitoring

足さない。履歴の大きさの上限は、決定論テストと取り決めの文書で示す。

## Testing Strategy

すべて手元の `History::new()` と決まった `Stamp` だけを使い、`STORE`・時刻・スレッドに依らない（4.7）。

### Unit Tests（`crates/areka-session/src/log_history_cap_tests.rs`・子モジュール `cap_tests`）

1. **長い 3 つの欄を積み続けても合計が上限の内**（4.1・1.1・1.8）: 4 バイトの字（`𠮷`）・3 バイトの字（`あ`）・1 バイトの字を混ぜ、4,096 字を超える `label`・`name`・本文の記録を、件数の上限とバイトの上限の両方を超えるまで（例: 1,100 件）同じ種類へ積む。積むたびに、`rows[k]` から数え直した和が `PER_KIND_BYTE_CAP` 以下で、`bytes[k]` と等しいこと、残る全記録の 3 つの欄が `capacity() == len()` かつ 4,096 字＋印以下であることを確かめる。入力の一部は `String::with_capacity` で長さより大きな容量を持たせ、縮める働きを通す。
2. **最古から捨て、番号は昇順・最新が残る**（4.2・1.2・1.4）: 大きな記録（1 件 49,197 バイト前後）を積み、捨てた後の列の番号が連続した昇順で、先頭が捨てられた分だけ進み、末尾が最後に積んだ番号であることを確かめる。
3. **他の種類は変わらない**（4.3・1.5）: 先に status・network に数件積んで列を写し取り、script に上限を超えるまで大きな記録を積んだ後、写しと同じであることと、それらの `bytes` が変わらないことを確かめる。
4. **2,097 バイト以下なら 1,000 件残る**（4.4・1.6）: `label`・`name`・本文の和がちょうど 2,097 バイトの記録を 1,001 件以上積み、1,000 件残り、合計が `PER_KIND_BYTE_CAP` 以下であることを確かめる。
5. **字数の境と直に積む口**（4.5・2.1〜2.6）: `fit_text` を直に、4,096 字ちょうど（変えない・容量だけ縮む）・4,097 字（切って印）・4 バイトの字の 4,097 字（字の境で切れ、結果が「`𠮷`×4,096＋印」）で確かめ、冪等であることも確かめる。`History::push` へ直に、長い `label`・`name` を持つ `Draft` を渡して、残る記録が切られていることを確かめる（`draft` を通らない口）。
6. **捨てる働きは番号を進めない**（1.7・3.1）: 上限で捨てる `push` の前後で `last_id` がちょうど 1 だけ増えること。
6a. **1 回の `push` で何件も捨てる**（1.2・1.3・1.4・4.1・4.2）: 1 件 2,097 バイトの記録を 1,000 件積んだ列へ 49,197 バイトの記録を 1 件積み、その 1 回で複数件が捨てられ、件数とバイトの両方が上限の内で、最後に積んだ記録が残ることを確かめる（繰り返しを `if` に戻すと赤になる）。
6b. **バイトの上限で抑えられた列が件数の上限へ戻る**（1.3・1.6・4.4）: バイトの上限で件数が 1,000 を下回っている列へ、小さな記録を積み続け、最後は件数の上限だけが効いて 1,000 件残ることを確かめる。

### Integration Tests

7. **文書 §5 と定数の一致**（5.3・5.1・5.2、`log_history_convention_tests.rs`）: 取り決めの文書を読み、「## 5.」から「## 6.」の前までの節に、`PER_KIND_CAP`・`PER_KIND_BYTE_CAP`・`TEXT_CAP_CHARS` を 3 桁区切りにした数（`1,000`・`2,097,152`・`4,096`）と、定数から計算した 1 件の最大 `3 * (TEXT_CAP_CHARS * 4 + TRUNCATED_SUFFIX.len())` を 3 桁区切りにした数（`49,197`）と、`TRUNCATED_SUFFIX` が書かれていることを確かめる。値を変えて文書を直さなければ赤になる。
8. **上限で捨てた後の `since_id`**（4.6・3.2・3.4、`crates/areka/src/mcp/get_log_tests.rs`）: error の列に大きな記録を積んで古い記録を捨てさせ、`answer` を `since_id` に「捨てた記録の番号（または 0）」を渡して呼ぶと残る記録だけが古い順に返ること、ある `push` の返した番号を `since_id` に渡すとその後に積んだ記録だけが返ることを確かめる。
9. **既存のテスト**（3.5）: `log_history_tests.rs`・`log_history_convention_tests.rs`・`log_history_capture_tests.rs`・`get_log_tests.rs`・`raise_event_tests.rs`・`sakurascript_tests.rs` を期待を変えずに通す（改名は識別子だけ）。

### Performance

- 本番の道の `push` の追加の費用は、3 つの欄の比べ（長さと容量）と足し引き、それに `draft` で切った欄があれば 1 欄につき先頭 4,096 字の走査し直し（再確保なし。1 件で最大 3 × 4,096 字）。`draft` の追加の費用は、4,096 バイトを超える欄の先頭 4,096 字の走査と、余りのある欄の再確保 1 回（排他の外）。

## Security Considerations

イベント名（`label`）とゴーストの名（`name`）は、SSTP や MCP の `raise_event` から外が長さを決められる。本 spec でどちらも 4,096 字で頭打ちになり、外から履歴を膨らませる道が閉じる。

## Open Questions / Risks

設計ディスカッションで確定した点。

1. **1.8 の固定は `capacity() == len()`**: `String::shrink_to_fit` の文書の約束に拠る。確保器の内側の丸めは数えない。将来の標準ライブラリで `capacity()` が確保器の余りを映すように変わると、この試験は赤になる（そのときに書き方を見直す）。
2. **鍵の中の `fit_text` の走査し直しは受け入れる**: 判定を細工して飛ばさない。
3. **`mcp-user-response` へ伝える中身**: 切る所（`draft` と `push` の両方・冪等）・数え方（3 つの欄の長さの和を種類ごとに足し引き）・縮め方（`shrink_to_fit`）・捨て方（積んでから先頭を捨てる）・1 件の最大のコンパイル時の確かめ・1.8 の試験の書き方（`capacity() == len()`）の 6 点を、設計の確定時に共有のメモへ追記してそのセッションへ知らせる。

## Supporting References

- 1 件の最大: 3 欄 × (4,096 字 × 4 バイト ＋ 印 15 バイト) ＝ 3 × 16,399 ＝ 49,197 バイト。上限 2,097,152 バイトの内に約 42 件残る（4 バイトの字だけの最悪の場合）。
- 5 種類の合計の最大: 5 × 2,097,152 ＝ 10,485,760 バイト（約 10.5 MB）＋決まった大きさの部分 5 × 約 0.11 MB。

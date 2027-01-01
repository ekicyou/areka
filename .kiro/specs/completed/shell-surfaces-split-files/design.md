# Design Document: shell-surfaces-split-files

## Overview

**Purpose**: シェルのフォルダの `surfaces***.txt` を全部読み、1 つのシェルの設定にまとめる。SSP 向けに定義を分けて書いたシェルの当たり判定・着せ替え・アニメーションが、areka でも欠けずに動く。

**Users**: 分けて書いたシェルの作者と、そのシェルを使うゴーストの利用者。

**Impact**: 読み込みの入口（`load_shell_target_with`）が `surfaces.txt` 1 つを開いて読む所を、「名前を選ぶ → 並べる → 順に開く → 1 回の読みで 1 つの `Shell` にする」に替える。`animation-sort` はシェルに 1 つの値のままで、最後に書いたファイルの値を使う。

`main` の `69fb9a8e7`（2026-12-31）のコードに合わせてある。借りる相手のシェルの読み（`shell_weave_read.rs`）も、同じ読み手に替える。

requirements.md の表の仮の答え 1〜5 は、SSP 2.9.53 で測り、外れた点を直してある（「測りと、外れたら直す所」）。

### Goals
- 分けたファイルを決まった順で読み、`surfaces.txt` だけのときと同じ畳み込みに流す。
- `charset`・`version` を、書いたファイルごとに扱う。`animation-sort` は、最後に書いたファイルの値をシェル全体に使う。
- 読んだ順・開けないファイル・崩れのファイル名・使わなかった `animation-sort` を記録に残す。
- 借りる相手のシェルの分けたファイルも、同じ決まりで読む。
- 分けたファイルの無いシェルの結果を変えない。

### Non-Goals
- `surfacetable.txt`・`makoto.dll`・メニュー用の画像を読むこと。
- `collision-sort` を並びに使うこと。値は、続けて書いたときと同じく最後の行のものを運ぶだけにする。
- 二重定義・無い面への追記・箱・描けない行・カーソル・文字コードの警告にファイル名を足すこと。
- `alias.txt` の読みを変えること。
- 1 つのファイルの中の足し方を SSP に合わせること（同じ animation 番号の `interval` を書き直した `surface` ブレスの勝ち負けと、element の重なりの順。§8 に違う点として書く）。

## Boundary Commitments

### This Spec Owns
- `surfaces***.txt` の名前の判定・読む順・開けないときの扱い（`shell_target_surfaces_files.rs`）。
- 複数の文面を 1 つの `Shell` にする入口 `parse_files` と、崩れと文面の番号の組 `FileIssue`。
- 2 つ以上のファイルが書いた `animation-sort` から、シェルに 1 つの値を決めること。
- 知らない `animation-sort` と、使わなかった `animation-sort` の記録。
- キーフレームの行の身元に足すファイルの番号（`KeyframeRow.file`）と、上書きの見出しのファイルの番号（`LentTargets.file`）。

### Out of Boundary
- 同じ番号の足し方（`add_lines`）・追記の条件・別名の後勝ち・箱の決め。今の決めをファイルの順に当てはめるだけで、中身は変えない。
- 読めない行・読まなかったキーの新しい記録（`config-parse-diagnostics`）。
- 借りた相手のシェルを混ぜる決まり（完了 `composite-shell`）。同じ名前のキーフレームの勝ち負け（完了 `keyframe-definition`）。どちらも、読む順に流すだけで今の決まりが効く。

### Allowed Dependencies
- 向きは今のまま `areka-parsers` → `areka-emo-compose` → `areka-emo-present`。新しいクレートも外部の依存も足さない。
- `areka-parsers` は文面だけを受け、ファイル名もフォルダも知らない。ファイルは番号（渡した順・0 始まり）で指す。番号を名前に直すのは `areka-emo-present` だけとする。
- `areka-emo-compose` は記録を `ShapeIssue` で返し、読み込みの記録を自分では出さない（今の約束）。

### Revalidation Triggers
- `FileIssue` の形を変えるとき → `config-parse-diagnostics`・借りる相手の読み（`shell_weave_read.rs`）。
- 読む順を変えるとき → キーフレームと `animation-sort` の後勝ちと、ツールチップの番号（`textlist.index`）。
- `Shell.animation_sort` の意味を変えるとき → 合成の計画（`plan*.rs`）と、借りる相手の順（`LenderFacts.animation_sort`）。

## Architecture

### Existing Architecture Analysis

- 本番で `surfaces.txt` を開くのは 2 か所。シェル自身は `load_shell_target_with`（`crates/areka-emo-present/src/shell_target.rs` 443〜469 行）で、起動・切り替え・採寸・オフラインの書き出しが全部通る（公開の入口は `load_shell_target_from` ほか）。借りる相手は `read_shell`（`shell_weave_read.rs`）。
- 借りる書き方（`LentText`）とキーフレームの転記（`KeyframeText`）は、`Shell` の並びの添字で行を指す。1 つの `Shell` と 1 つの `Reading` に続けて読むので、添字はずれない。
- キーフレームの行は「書いたシェルと行の番号」で見分ける。ファイルが 2 つになると、違うファイルの同じ番号の行を取り違える。
- 畳み込み（`crates/areka-emo-compose/src/fold.rs` の `fold_shell_with_keyframes`）は `Shell.definitions` を登場順にたどる。ファイルの順に列を続ければ、足し方・追記・別名の今の決めがそのまま効く。
- `parse_all`（`crates/areka-parsers/src/shell/parse.rs`）の状態のうち、範囲の幅の合計（`Reading.range_width`）はファイルをまたいで続け、字句の状態と新旧の書式の控え（`FormatSeen`）はファイルごとに切る。
- `shell_target.rs` は 990 行、`shell/decode.rs` は 961 行で、1 ファイル 1,000 行の上限（`file_length_guard_test.rs`）に近い。

### Architecture Pattern & Boundary Map

```mermaid
flowchart TB
    subgraph present [areka-emo-present]
        list[list_file_names 今のまま]
        files[surfaces_files 名前 順 開く]
        entry[load_shell_target_with]
        alias[alias_file 今のまま]
        digit[digit_image]
        lender[read_shell 借りる相手]
        log[記録]
    end
    subgraph parsers [areka-parsers]
        parse[parse_files]
    end
    subgraph compose [areka-emo-compose]
        fold[fold_shell_with_keyframes]
        plan[plan 今のまま]
    end
    entry --> list
    list -->|names| files
    files -->|文面の列| parse
    parse -->|ShellText FileIssue| files
    files -->|読んだ名前 と ShellText| entry
    entry --> alias --> digit --> fold
    fold --> plan
    entry -->|FileIssue と名前| log
    files -->|読んだ名前| log
    lender --> list
    files -->|相手の読んだ名前 と ShellText| lender
    lender -->|相手の animation_sort 今のまま| plan
```

**決めたこと**（比べた案は `research.md` の 4・5・12 節）

| 決め | 選んだ形 | 理由 |
|---|---|---|
| まとめ方 | 1 回の読みに文面を順に流す（案 C） | 位置のずらしも上限の受け渡しも要らない。文面をつなぐ案は 3.5・3.6・3.7・4.4・4.5 を満たせない |
| 入口の形 | 関数 `parse_files` 1 つ。読み手の構造体は公開しない | 状態は関数の中の変数で足りる |
| 崩れとファイル | `FileIssue { file, issue }` | `ShellIssue` の全部の種類に欄を足さずに済む |
| `animation-sort` の決め方 | 今の `Shell.animation_sort` を、後のファイルが上書きする | SSP はシェルに 1 つで、最後に書いたファイルが勝つ。合成の段も借りた面の順も今のコードのままで足り、面ごとの欄も定義の列の切れ目も要らない |
| 使わなかった `animation-sort` の知らせ | `parse_files` が見分けて、`ShellIssue` の種類として返す | 知らない値の知らせ（3.6）と同じ道で、ファイルの名前が付き、採寸の読みで止まり、相手のものは debug になる |
| 読みの記録 | `read_surfaces_files` は出さず、事実を返す | シェル自身は info・warn、相手は debug と、水準が呼び手で変わる |
| `surfaces.txt` の開き方 | 一覧に無くても直に開く | フォルダは今と同じ失敗になり（4.3）、シンボリックリンクは今と同じに読める |

### Technology Stack

既存の Rust のクレートだけを使う。新しい依存は無い。

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 転記 | `areka-parsers` | 文面の列 → `Shell` | 記録もファイルの読みもしない |
| 面の表 | `areka-emo-compose`（`bevy_ecs`） | ファイルの順に続く定義の畳み込み・キーフレームの行の身元 | 並べ方の決まりは変えない |
| 読み込み | `areka-emo-present`（`tracing`） | 名前・順・開く・記録 | Windows でだけ組める |

## File Structure Plan

### 新しいファイル
```
crates/areka-parsers/src/shell/
└── parse_files_tests.rs                    # parse_files のテスト（文面だけ）
crates/areka-emo-compose/src/
└── fold_files_tests.rs                     # ファイルをまたぐ重なり・追記・並べ方のテスト
crates/areka-emo-present/src/
├── shell_target_surfaces_files.rs          # 名前を選ぶ・並べる・開く・読みの記録
└── shell_target_surfaces_files_tests.rs    # フォルダから読むテスト（接続の宣言は上のファイルの末尾）
```

### 変えるファイル

| ファイル（`crates/` の下・かっこは今の行数） | 変える所 |
|---|---|
| `areka-parsers/src/shell/parse.rs`（122） | `ShellText<I>`・`FileIssue`・`parse_files` を足し、`parse_all` を「文面 1 つの `parse_files`」にする |
| `areka-parsers/src/shell/model.rs`（877） | `ShellIssue::UnknownAnimationSort`・`ShellIssue::OverriddenAnimationSort`。`Shell.animation_sort` の説明に「最後に書いたファイルの値」を足す |
| `areka-parsers/src/shell/decode.rs`（961） | `Reading::finish` を、締めた後に `formats` が既定へ戻る形にする（ファイルごとに 1 回呼ぶ）。今のファイルの番号を持ち、`LentTargets` に入れる。`decode_sort_key` が、そのファイルの書いた `animation-sort` を `Reading` にも控える |
| `areka-parsers/src/shell/keyframe_lines.rs`（238） | `KeyframeRow.file` と、番号を受ける引数 |
| `areka-parsers/src/shell/lender.rs`（309） | `LentTargets.file` |
| `areka-parsers/src/shell/mod.rs`（160） | 公開する名前とテストの接続 |
| `areka-emo-compose/src/plan_order.rs` | 知らない値を合成のたびに残す `debug!` を消す。並べ方は変えない |
| `areka-emo-compose/src/keyframe/fold.rs`・`keyframe/applied.rs` | 行の身元を（シェル, ファイル, 行の番号）にする |
| `areka-emo-compose/src/plan_issues.rs`（93） | `UnknownAnimationSort` を外す（冒頭と `shape_issues` の説明も直す） |
| `areka-emo-present/src/shell_target.rs`（990） | 443〜469 行を呼び出しに替え、記録 3 か所を直す。`SURFACES_TXT` も移すので、行数は今より減る。冒頭と `load_shell_target` の説明の「`surfaces.txt` 1 つ」も直す |
| `areka-emo-present/src/shell_target_digit_image.rs`（204） | `resolve_digit_images`・`settle_clips`・`settle_rows` の `issues` の型と、`retain_mut` の中の分解 |
| `areka-emo-present/src/shell_target_issue_log.rs`（268） | キーフレームの行のファイル名。`UnknownAnimationSort` を外す |
| `areka-emo-present/src/shell_weave_read.rs`（324） | `read_surfaces_files` を呼ぶ。`ReadShell` に、読んだ名前・飛ばしたファイルを足し、`issues` を `Vec<FileIssue>` にする |
| `areka-emo-present/src/shell_weave_log.rs`（611） | 相手の崩れのファイル名、読んだ順と飛ばしたファイルの `debug!`。相手の知らない `animation-sort` の専用の記録は、崩れの記録に移るので消す |
| `areka-emo-present/src/shell_weave_override.rs`（722）・`shell_weave_override_log.rs`（282） | `OverrideNote.file` と、記録の `file` 欄の名前。`ShapeIssue` の分かれも直す |
| 今あるテスト | `plan_issues_tests.rs`・`shell_target_shape_issues_tests.rs`・`shell_load_transcript_tests.rs`（知らない値の記録の出どころと文言）、`shell_weave_log_tests.rs`（相手の知らない値の文言）、`KeyframeRow`・`LentTargets` を直に書く `issue_tests.rs`・`lender_tests.rs` |

実装を始めた後に直す文書: `doc/ukadoc-coverage/ledger/assets.toml`（本 spec の 4 行）・`doc/compat-architecture.md` §8 と、キーフレームの表の「分けた `surfaces*.txt`」の行。

## System Flows

`read_surfaces_files` が 1 つのファイルごとに決めること:

```mermaid
flowchart TB
    A[一覧から名前を選ぶ] --> B{surfaces.txt が一覧に在るか}
    B -->|無い| C[surfaces.txt の名前を足す]
    B -->|在る| D[名前の順に並べる]
    C --> D
    D --> E[順に開く]
    E -->|開けた| F[charset ごとに文字に直し 列へ足す]
    E -->|surfaces.txt が無い| G[飛ばす]
    E -->|surfaces.txt のほかの失敗| H[Read で終える 記録は呼び手]
    E -->|分けたファイルの失敗| I[控えて 飛ばす 記録は呼び手]
    F --> J[parse_files]
    G --> J
    I --> J
```

- `surfaces.txt` かどうかは、英字の大小を区別せずに比べる。一覧に `Surfaces.txt` とあれば、候補の名前を `surfaces.txt` に置き換え、今と同じ名前で開いて記録する（同じファイルを 2 度読まず、分けたファイルの無いシェルの記録も変わらない）。`surfaces.txt` も一覧に在るとき（大小を分けるフォルダ）は、置き換えずに分けたファイルとして読む。
- 記録は `records.emits()` のときだけ出す。読み込みを `Err` で終える `error!` は今と同じく常に出す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces |
|-------------|---------|------------|------------|
| 1.1, 1.2, 1.3 | 名前の判定 | surfaces_files | `select_surfaces_files`・`list_file_names`（フォルダを外す） |
| 1.4, 1.5, 1.6 | 順 | surfaces_files | `select_surfaces_files` |
| 1.7 | `surfaces.txt` が無い | surfaces_files | `read_surfaces_files` |
| 2.1, 2.2, 2.3, 2.5 | まとめる・重なり | parse_files・fold | `Shell.definitions` の順 |
| 2.4 | 追記 | parse_files・fold | 今の `fold_append` |
| 2.6 | `alias.txt` との重なり | entry | まとめた後に今の `merge_shell_alias_file` |
| 2.7 | 数字だけの欄 | digit_image | まとめた後に `resolve_digit_images` |
| 2.8 | どの道でも同じ | entry | 入口が 1 つ |
| 2.9 | 分けたファイルが無い | parse_files・plan_order・surfaces_files | 文面 1 つの `parse_files`・記録の分かれ |
| 2.10, 4.10 | 借りる相手 | lender・surfaces_files | `read_shell`・`ReadShell` |
| 3.1, 3.2 | `charset` | surfaces_files | ファイルごとに `charset::decode` |
| 3.3 | `animation-sort` と部品の面・借りた面 | parse_files（plan と lender は今のまま） | `Shell.animation_sort`・`LenderFacts.animation_sort` |
| 3.4 | 画像だけの面への追記 | parse_files | `Shell.animation_sort` |
| 3.5 | `version` | parse_files | ファイルごとの `Reading::finish` |
| 3.6 | 知らない値 | parse_files・entry | `ShellIssue::UnknownAnimationSort` |
| 3.7 | 使わなかった設定 | parse_files・entry・lender | `ShellIssue::OverriddenAnimationSort` |
| 4.1, 4.2, 4.3 | 読みの記録と失敗 | surfaces_files | `read_surfaces_files` |
| 4.4 | 崩れ・キーフレームの行・見出しのファイル名 | parse_files・entry・lender | `FileIssue`・`message_in`・`KeyframeRow.file`・`OverrideNote.file` |
| 4.5 | 閉じていないブレス | parse_files | ファイルごとの `lex` |
| 4.6, 4.9 | 面が無い・画像だけ | entry・surfaces_files | `ReadFiles` の記録の口 |
| 4.7 | 幅の上限 | parse_files | `Reading` を続けて使う |
| 4.8 | 記録なしの読み | surfaces_files・entry | `LoadRecords` |
| 5.1, 5.2 | テスト | Testing Strategy | |
| 5.3 | SSP の測り | 測りと、外れたら直す所 | |
| 5.4, 5.5 | 実機・置き場所 | Testing Strategy の「実機」 | |
| 6.1, 6.2, 6.3, 6.4 | 文書 | 着地のときの文書 | |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| parse_files | parsers | 文面の列を 1 つの `Shell` にする | 2.1〜2.5, 2.9, 3.3〜3.7, 4.4, 4.5, 4.7 | lexer・decode（P0） | Service |
| fold・plan_order・plan_issues | compose | ファイルの順に続く定義を今の決めで畳む。知らない値の記録を手放す | 2.3, 2.4, 2.9, 3.6, 4.4 | parse_files（P0） | State |
| surfaces_files | present | 名前・順・開く・読みの記録 | 1.1〜1.7, 3.1, 3.2, 4.1〜4.3, 4.8, 4.9 | list_file_names・parse_files（P0） | Service |
| lender | present | 相手の分けたファイルを読み、記録を debug で出す | 2.10, 3.3, 3.6, 3.7, 4.4, 4.10 | surfaces_files（P0） | Service |
| entry・digit_image | present | つなぐ・残りの記録 | 2.6〜2.8, 3.6, 3.7, 4.4, 4.6, 4.8 | 上の 3 つ（P0） | Service |

### areka-parsers

#### parse_files

```rust
/// 1 回の読みの結果。`I` は崩れ 1 件の形。
pub struct ShellText<I = ShellIssue> { /* 今のほかの 8 つの欄 */ pub issues: Vec<I> }

/// 崩れと、それが在った文面の番号（渡した順・0 始まり）。
#[derive(Clone, Debug, PartialEq)]
pub struct FileIssue { pub file: usize, pub issue: ShellIssue }

/// デコード済みの文面を渡した順に読み、1 つのシェルにまとめる（失敗しない・決定論）。
pub fn parse_files<'a>(texts: impl IntoIterator<Item = &'a str>) -> ShellText<FileIssue>;

/// 今のまま。文面 1 つの `parse_files` から番号を外したもの。
pub fn parse_all(input: &str) -> ShellText;
```

行の身元と見出しにも、同じ番号を持たせる。

```rust
pub struct KeyframeRow { /* 今の 3 つの欄 */ pub file: usize }
pub struct LentTargets { /* 今の 2 つの欄 */ pub file: usize }
```

- キーフレームの行の比べ方は（シェル, ファイル, 行の番号）にする。直す所は、固有名を採った行（`SurfaceState.takers`）、`Merged` の鍵、`KeyframeReading::finish` の鍵と並べ替えである。
- `KeyframeText::{surfaces, appends}` の鍵と `LentText` の添字は、続けて読む `Shell` の位置なので、直さなくてよい。

既定の型引数を使うので、`ShellText` と書いている今のコードとテストは変わらない。

```rust
pub enum ShellIssue { /* 今の種類 */
    /// `animation-sort` の値が `ascend`／`descend` でないので `descend` として組む（warn）。
    UnknownAnimationSort { value: String },
    /// 後に読んだファイルが違う順を書いているので、このファイルの `animation-sort` を使わない（warn）。
    OverriddenAnimationSort,
}
```

**ファイルごとにすること**
- 字句に分ける。閉じていないブレスは、今の 1 ファイルのときと同じく、そのファイルの終わりで中身を落とす。行の番号はファイルの頭から数える。
- `version` の宣言と新旧の書式を締める（今の `Reading::finish`）。
- そのファイルが書いた `animation-sort` の最後の値を控える。知らない値なら、ここで崩れを積む。
- 積んだ崩れに、そのファイルの番号を付ける。

**ファイルをまたいで続けること**
- `Shell` の列・箱・描けない行・カーソル・ツールチップ・キーフレーム・借りる書き方の列と、範囲の幅の合計（画像の側と箱の側の両方）。
- `Shell.animation_sort`。今と同じく、書いた行が前の値を上書きするので、最後に書いたファイルの値が残る。書いていないファイルは値を変えない。

**全部のファイルを読んだ後にすること**
- `animation-sort` を書いたファイルのうち、効く順が `Shell.animation_sort` の効く順と違うものへ、`OverriddenAnimationSort` を 1 件ずつ、そのファイルの番号を付けて積む。効く順は「`Ascend` か、それ以外か」で比べる（書いていない・空・知らない値は `descend`）。1 つのファイルの中で 2 度書いた分は、最後の行だけを見る。

**約束**
- `Shell.collision_sort` は最後に書いた行の値になる。使う所は無い。
- 値の欄が空の `animation-sort,` は、今と同じく `Shell.animation_sort` を `None`（既定の `descend`）に戻す。前のファイルの `ascend` も打ち消す（SSP も同じ）。崩れは積まない。

### areka-emo-compose

#### fold・plan_order・plan_issues

- `fold_shell_with_keyframes` は変えない。定義の列がファイルの順に続くので、足し方・追記・別名の今の決めがそのまま効く。
- 並べ方の道も変えない。自前の面は、部品の面も土台を置き換える `base` の面も、`EmoWorld::animation_sort`（シェルに 1 つの値）で並ぶ。借りた面は `Lenders::animation_sort` が相手の `LenderFacts.animation_sort` で並べる。その値は相手の `Shell.animation_sort` の写しなので、相手のファイルが 2 つ以上でも、相手を単体で使うときと同じ順になる。
- `ShapeIssue::UnknownAnimationSort` を外す。知らない値は `ShellIssue` として読みの側が返す。
- 知らない値を合成のたびに残していた `debug!`（`plan_order.rs` の `match level.sort` の最後の枝）を消す。知らない値を `descend` として並べる動きは変えない。
- キーフレームの行の身元（`keyframe/fold.rs`・`keyframe/applied.rs`）は、上の `KeyframeRow.file` を使う。

### areka-emo-present

#### surfaces_files（`shell_target_surfaces_files.rs`）

```rust
/// 名前の一覧から読む候補を選び、読む順に並べる（fs に触らない）。
/// `surfaces.txt` に当たる名前が無ければ `surfaces.txt` を足し、大小だけ違えば `surfaces.txt` に置き換える。
pub(super) fn select_surfaces_files(names: &[String]) -> Vec<&str>;

/// 読んだファイルの名前（読んだ順）と、面が無いときの記録に要る事実。
/// `FileIssue::file` は `names` の位置。
pub(crate) struct ReadFiles {
    pub names: Vec<String>,
    /// 開けないので飛ばした、分けたファイル。
    pub skipped: Vec<(PathBuf, std::io::Error)>,
    /* 分けたファイルの有無・surfaces.txt の missing／empty */
}

impl ReadFiles {
    pub fn log_read(&self, shell_dir: &Path);                     // 4.1 の info!・4.2 の warn!
    pub fn log_no_surface(&self, shell_dir: &Path);               // error!（常に出す）
    pub fn log_image_only(&self, shell_dir: &Path, surfaces: usize); // info!
}

/// 選んで、順に開いて、1 つのシェルに読む。`surfaces.txt` が在るのに開けなければ `ShellLoadError::Read`。記録は出さない。
pub(crate) fn read_surfaces_files(
    shell_dir: &Path, names: &[String],
) -> Result<(ReadFiles, ShellText<FileIssue>), ShellLoadError>;
```

- **名前の判定**: 英字の大小を区別せずに `surfaces` で始まり `.txt` で終わる。`surfacetable.txt` は `surfaces` で始まらないので外れる。
- **順の鍵**: 候補の名前が `surfaces.txt` なら最初にする。残りは、`char::to_ascii_lowercase` でそろえた字を先頭から比べる。両方が ASCII の数字の並びに当たったら、頭の `0` を除いた桁数、次に字の順で比べる（整数に直さないので、桁数の上限が無い）。数字とほかの字は文字コードで比べる。最後まで等しければ、頭の `0` の数が違う最初の並びで `0` の多い方を先にし、それも同じなら元の綴りを比べる。同じ綴りの名前は 1 つのフォルダに 2 つ無いので、順は必ず 1 つに決まる。
- **フォルダ**: `list_file_names` が一覧から外すので、分けたファイルの名前のフォルダは候補にならない。`surfaces.txt` という名前のフォルダは、候補に足した `surfaces.txt` を開く所で失敗し、`Read` になる。今ある 3 つのテストがそのまま通る。
- **消えたとき**: `surfaces.txt` の `NotFound` は、今と同じく「無い」として続ける。分けたファイルは、一覧の後に消えた場合も「開けない」として warn を残す。

#### entry・digit_image（`shell_target.rs`・`shell_target_digit_image.rs`）

- 443〜469 行は `read_surfaces_files` の呼び出しになる。失敗の `error!` は、今と同じ文言でここが出す。その後の順（`alias.txt` → 数字だけの欄 → 面が無いか）は変えない。
- `resolve_digit_images` と `settle_clips` は `&mut Vec<FileIssue>` を受け、`issue` の欄だけを今と同じに書き換えるか取り除く。崩れも定義もファイルの順に並ぶので、突き合わせの順は変わらない。
- 崩れの記録は `issue.message()` を `issue.message_in(名前)` に替える。
- 知らない `animation-sort` と使わなかった `animation-sort` も `FileIssue` なので、崩れの記録と同じ所で名前が付く。使わなかった分は列の最後に積むが、数字だけの欄の突き合わせは自分の種類（`ElementOption`）だけを見るので影響しない。
- `log_keyframe_issues` と `log_overrides` も、読んだ名前の列を受ける。

#### lender（`shell_weave_read.rs`・`shell_weave_tables.rs`・`shell_weave_log.rs`・`shell_weave_override*.rs`）

- `read_shell` は `read_surfaces_files` を呼ぶ。`ShellLoadError::Read` は、今と同じ `Unreadable`（パスと理由）に直す。
- `ReadShell` は読んだ名前と飛ばしたファイルを持ち、`shell_weave_log.rs` が、相手のフォルダを添えた `debug!` にする。相手の崩れとキーフレームの行は、相手の名前の列で名前に直す。
- 相手の順は、今と同じく `read.shell.animation_sort` を `LenderFacts` へ写す。
- `OverrideNote.file` は `Option<usize>`。見出しが `LentText.overrides` に在れば、その番号を入れる。合成シェルが割り当てた番号を偶然に直に書いた見出しは、そこに無いので `None` になる。記録は、読んだファイルが 1 つならその名前を、2 つ以上で `None` なら欄を出さない。
- `file` 欄の無い記録（断った別名の行など）は変えない。

## 記録

| 要件 | 水準 | 欄 | 文言 |
|---|---|---|---|
| 4.1 | info | `shell_dir`・`files` | `shell: 分けた surfaces のファイルを含めて、この順に読んだ`（分けたファイルを 1 つ以上**読めた**とき） |
| 4.2 | warn | `path`・`error` | `shell: 分けた surfaces のファイルが開けないので飛ばして続ける` |
| 4.3 | error | `path`・`error` | 今のまま |
| 3.6 | warn | − | `shell: {file} の animation-sort の値 `{value}` が ascend／descend でないので descend として組む` |
| 3.7 | warn | − | `shell: {file} の animation-sort は、後に読んだファイルが違う順を書いているので使わない` |
| 4.4 | 今のまま | 上書きの見出しは `file` | 今の文言か `file` 欄の `surfaces.txt` の所にファイルの名前が入る |
| 4.10 | debug | `folder` と、上の行の欄 | 上の行と同じ文言（相手の分） |
| 4.9 失敗 | error | `shell_dir`・`files` | `shell: シェルに面が 1 つも無い（読んだ surfaces のファイルのどれも面を定義せず、面の画像も無い）` |
| 4.9 画像だけ | info | `shell_dir`・`files`・`surfaces` | `shell: 読んだ surfaces のファイルのどれも面を定義しないので、面の画像だけで面を組んだ` |

- 4.9 の 2 つは、分けたファイルが一覧に在るとき（開けなかった場合を含む）だけこの文言にする。無いときは今の文言と欄 `surfaces_txt` のままにする（2.9）。
- 採寸の読み（`LoadRecords::Quiet`）では、3.6・3.7・4.4 は今ある `if records.emits()` の中で出すので止まる。4.1・4.2 の `log_read` も、入口が同じ条件の中で呼ぶ。
- 宛先は今と同じ `areka_emo_present::shell_target`。兄弟のファイルから出すときは `target:` で指す（`shell_target_alias_file.rs` と同じ）。

## 測りと、外れたら直す所

### 回し方

`ssp.exe --option bootunlock,standalone,readonly --offline-dump "<検体>" --dump-output-dir "<出力>" --dump-error-log "<出力>\log.csv"`。検体と出力はワークツリーの `target\` の下に置き、起動中の SSP には触れない。絵は 1 色塗りにして、書き出した PNG の画素で読む。SSP の版を結果と一緒に控える。

**検体の並びの見せ方**: 画面を 6 つの升に分け、4 枚の絵から取れる 6 組を 1 升に 1 組ずつ割り当てる。どの絵も、自分が入る組の升だけを塗り、ほかの升は透明にする。どの 2 枚の上下も画素で読めるので、一番上の 1 枚だけでなく全体の並びが分かる。

### 5 点の測りと、結果ごとの直し

結果の全文と画素は `research.md` の 15 節（1・2・4・5）と 16 節（3）に在る。

| # | 測り方 | SSP 2.9.53 の結果 | 直した所 |
|---|---|---|---|
| 1 順 | 7 つと 22 個の名前のファイルが、同じ面の同じ番号を違う絵で書く。残った絵と、二重定義の記録に載る「先に定義された位置」の両方から順を読む | `surfaces.txt` がいつも最初。残りは英字を小文字にそろえ、数字の並びを数として比べる | `select_surfaces_files` の鍵。要件 1.4・1.5 |
| 2 重なり | 同じ面の element・animation・collision を 2 つのファイルに書き、同じ中身を 1 つのファイルに続けて書いたものと比べる | 2 つに分けても、続けて書いても同じ。1 つのファイルの中の足し方に、areka と違う所が 2 つ在る（後の `surface` ブレスが `interval` を書くと後の定義に置き換わる・element は書いた順に重なる） | なし。違う 2 つは変えず、§8 に書く。要件 2.3 に記した |
| 3 `animation-sort` | 下の「3 の検体」 | **シェルに 1 つ**で、最後に書いたファイルの値が全部の面に効く | 下の「小さい形」。要件 3.3・3.4・3.7・4.10 |
| 4 後のファイルの面への追記 | `surfaces.txt` の `surface.append200` が、`surfaces2.txt` で初めて定義される面 200 を指す | 効かない | なし |
| 5 開けない | `[IO.File]::Open(path, 'Open', 'Read', 'None')` で 1 つのファイルを掴んだまま回す | 読み込みは失敗しない。記録を残さず、そのファイルと、順がそれより後のファイルを読まない。`surfaces.txt` だけが開けないときは、残りを全部読む | なし。警告して残りを全部読む形を保ち（話し合いの決め 1）、§8 に【SSP と違う】点として書く |

**3 の検体**: 番号の小さい順に赤 1・緑 2・青 3・黄 4 のアニメーションを重ねる。`descend` なら 1→2→3→4 の順に上へ、`ascend` なら逆になる。`surfaces.txt`／`surfaces2.txt` の宣言は、`descend`／`ascend`・`ascend`／`descend`・`ascend`／なし・なし／`ascend` の 4 組。

| 面 | 中身 |
|---|---|
| A | `surfaces.txt` だけが 1〜4 を書く |
| B | `surfaces2.txt` だけが 1〜4 を書く |
| C | `surfaces.txt` が 1・3、`surfaces2.txt` の追記が 2・4 を書く |
| D | `surfaces.txt` の面が、部品として B を置く |
| E | 画像だけで在る面へ、`surfaces2.txt` の追記が 1〜4 を書く |

| 宣言の組 | A〜E の並び | 分かること |
|---|---|---|
| `descend`／`ascend` | 全部 `ascend` | 値はシェルに 1 つ。最初のファイルでも、最初に書いたファイルでもない |
| `ascend`／`descend` | 全部 `descend` | 同上 |
| `ascend`／なし | 全部 `ascend` | 書いていないファイルは値を戻さない |
| なし／`ascend` | 全部 `ascend` | 最後に書いたファイルが勝つ |

### `animation-sort` がシェルに 1 つと分かったので採った小さい形

`Shell.animation_sort` を続けて上書きする。並べ方の値を面にも定義の列にも持たせないので、`areka-emo-compose` の変更は、キーフレームの行の身元、`ShapeIssue::UnknownAnimationSort` を外すこと、`plan_order.rs` の知らない値の `debug!` を消すことの 3 つになる。

正典は「それぞれのファイルで異なる設定が可能」と書くが、SSP の `animation-sort` はファイルごとに分かれない。areka は SSP に合わせ、使わなかった設定を 3.7 の warn で作者に知らせる。

## Error Handling

- 読み込みの失敗は今の 3 つ（`List`・`Read`・`Empty`）のまま。新しい失敗は足さない。
- 分けたファイルの失敗は、ファイル 1 つの中に留める。開けないファイルは飛ばし、崩れたファイルは読めた分を使う。
- 番号から名前を引く所は、作り上はずれない（`parse_files` へ渡した列と `names` は同じ順・同じ数）。

## Testing Strategy

**どこで動くか**: 2026-12-23 にクラウドの Linux で確かめた。`cargo check -p areka-parsers` は通る。テストは `areka-parsers` も含めてどれも組めない（`areka-parsers` は開発用の依存 `sample-ghost-kit` → `areka-nar` が Windows の口を使う。`areka-emo-compose`・`areka-emo-present` は `areka-emo-atlas` が Linux で組めない）。下のテストは全部 Windows の PC で回す。Linux で見られるのは、`areka-parsers` の型の確かめと行数だけである。

**単体: `parse_files_tests.rs`**
1. `parse_all(s)` と `parse_files([s])` の `Shell` が等しく、崩れの番号が全部 0 になる（2.9）。
2. 2 つの文面の面・追記・別名・箱・お座り位置が、続けて書いた文面と同じ結果になる（2.1・2.2・2.5）。
3. 前の文面が閉じていないブレスで終わっても、後の文面の面が読める。崩れの番号と行がその文面のものになる（4.4・4.5）。
4. 幅の合計の上限を 2 つの文面で越えると、越えた側の番号で崩れが 1 件出る。箱の側も同じ上限で止まる（4.7）。
5. 旧書式の文面と新しい書式の文面が 1 つずつなら `MixedFormats` が出ない。`version` の食い違いは文面ごとに 1 件出る（3.5）。
6. `Shell.animation_sort`: `descend`／`ascend`・`ascend`／`descend`・`ascend`／なし・なし／`ascend`・`ascend`／空の 5 組で、最後に書いた文面の値になる（空は `None`）。知らない値の崩れに番号が付き、書いた文面ごとに 1 件になる（3.3・3.6）。
7. ツールチップ・キーフレーム・借りる書き方が、続けて書いた文面と同じ並びと添字になる。キーフレームの行と上書きの見出しに、その文面の番号が付く（2.2・4.4）。
8. 使わなかった `animation-sort`: `ascend`・`descend`・`ascend` の 3 つの文面で、2 つ目の番号の `OverriddenAnimationSort` が 1 件だけ出る。同じ順・宣言が 1 つだけ・文面 1 つの中の書き直しでは 0 件。知らない値の後の文面が `ascend` なら、`UnknownAnimationSort` と両方が出る（3.6・3.7）。

**単体: `fold_files_tests.rs`**（文面 → `parse_files` → `EmoWorld` → 計画）
1. 1 つ目が `descend`、2 つ目が `ascend` を書くと、1 つ目だけの面・2 つ目だけの面・2 つにまたがる面が全部 `ascend` の並びになる。宣言を入れ替えると全部 `descend` になる。2 つ目に宣言が無ければ、1 つ目の値のままになる（3.3）。
2. 部品として置いた面の中と、`base` で置き換えた面の中も、同じ 1 つの値で並ぶ（3.3）。
3. 画像だけの面へ 2 つ目が追記した面も、同じ 1 つの値で並ぶ（3.4）。
4. 借りた面は、自前のファイルが違う順を書いても、行を足しても、相手の値で並ぶ（3.3）。
5. 後のファイルで初めて定義される面への追記は効かず、今の記録が 1 行出る（2.4）。同じ面の 2 つの定義は、同じ番号の element と collision が両方残り、animation は前の方が残る（2.3）。
6. 2 つの文面の同じ行の番号に、同じ固有名を書いた element の行が在ると、取り合いの記録が出る。同じ番号の違う間違いは、別々の記録になる（4.4）。

**結合: `shell_target_surfaces_files_tests.rs`**
1. `select_surfaces_files`: 1.4・1.5 の例の名前、SSP で測った 22 個の名前の順（`research.md` 15.5）、`u64` に収まらない長さの数字、大小だけ違う名前（`Surfaces.txt` だけなら `surfaces.txt` になって最初に来る）、当てはまらない名前（1.3 の例）、控えの名前。入力の並びを全部入れ替えても同じ結果（1.1〜1.6）。
2. 分けたファイルだけのシェルが組める（1.7）。分けたファイルの当たり判定と面が、`load_shell_target` と `load_shell_target_quiet` の両方で同じに返る（2.1・2.8）。
3. Shift_JIS の `surfaces.txt` と `charset,UTF-8` の `surfaces2.txt` の日本語の当たり判定の名前が、どちらも読める（3.1・3.2）。
4. 開けない分けたファイル: `OpenOptions::share_mode(0)` で掴んだまま読む。warn 1 行と `path`、残りの面が、順が後のファイルの面も含めて読めることを見る（4.2）。開く関数を差し替える口は作らない。
5. `surfaces.txt` という名前のフォルダが、分けたファイルが在っても `Read` になる（4.3）。
6. `alias.txt` と分けたファイルの同じ別名は、分けたファイルが勝つ（2.6）。`surfaces.txt` の数字だけの欄が、`surfaces2.txt` の面を指す（2.7）。書き換えた欄の崩れに正しいファイル名が残る（4.4）。
7. 記録: 読んだ順の info 1 行（4.1）、崩れ・知らない値・使わなかった設定のファイル名（3.6・3.7・4.4）、面が無い 2 つの場合の文言（4.6・4.9）。全部を起こすシェルを記録なしで読むと、記録が 0 行になる（4.8）。
8. 借りる相手: 相手の `surfaces2.txt` だけに在る面を借りられる（2.10）。2 つのファイルが違う `animation-sort` を書いた相手で、借りた面の順が、相手を単体で使うときと同じになる。面を置き換えても、絵だけの面に足しても、相手の順のまま（3.3）。相手の読んだ順・開けないファイル・崩れ・使わなかった `animation-sort` が `debug!` に出て、`warn!` には出ない（4.10）。`surfaces2.txt` に書いた見出しの相手が無いとき、`file` 欄が `surfaces2.txt` になる（4.4）。

- どのテストも、分けたファイルを読まなければ落ちる値を見る（5.2）。「記録が出ない」だけを見るテストには、出る場合の対を必ず付ける。
- 合成の確保の数は、今ある `crates/areka-emo-present/src/presenter/show_alloc_tests.rs` ほかが変わらず通ることで確かめる。基準の数を増やさない。
- `file_length_guard_test.rs` が通ること。

**実機**（PC・5.4・5.5）: `2024_12_iyago` を `target\` の下の根へ写し、シェル `master` を読む。`surfaces2.txt` の追記が指す面で、`surfaces.txt` の当たり判定と重ならない点を選び、`頭` が返る MCP の答えかログを残す。4.1 の info で 3 つのファイルの順も控える。`surfaces3.txt` の中身と、各ファイルの `charset`・descript の有無は未確認なので、ここで見る。

## 着地のときの文書

- 網羅台帳: `ukadoc:manual_shell` の注記から「分割された追加ファイルを読む経路が無い」を外し、残りの 3 つは残す。同じ注記の「`shell_target::SURFACES_TXT` が指す 1 つの surfaces.txt」も、読むファイルが増え、定数が移るので直す。状態は変えない（6.1）。`charset,文字コード`・`version,*` の注記はファイルごとの扱いに、`animation-sort,ソート順序` の注記はシェルに 1 つ（最後に書いたファイルの値）の扱いに直す（6.2）。
- `doc/compat-architecture.md` のキーフレームの表の「分けた `surfaces*.txt`」の行: 読むようになったことと、読む順で最後の定義が勝つことに直す。
- `doc/compat-architecture.md` §8: 仮の答え 1〜5 の 5 点に、決めと SSP の版・測りの結果を書く（6.3）。1・3・4 は SSP と同じ。3 には、正典の「それぞれのファイルで異なる設定が可能」と SSP の動きが違うことも書く。【SSP と違う】を付けるのは次の 3 つ。
  - 5 開けない分けたファイル: SSP は記録なしに、そのファイルと順が後のファイルを読まない。areka は warn を残して残りを全部読む。
  - 2 のうち、同じ animation 番号: SSP は、後の `surface` ブレスが `interval` の行を書くと後の定義に置き換える。areka は前の定義を使う（1 つのファイルの中でも同じ）。
  - 2 のうち、element の重なり: SSP は書いた順、areka は番号の順（1 つのファイルの中でも同じ）。
- ほかの行は直さない（6.4）。網羅台帳の `owner` は `animation-sort,ソート順序` の 1 行だけに登記した（2026-12-31）。`charset` の行には別の担当が居て、`version` の行の注記は `seriko-legacy-pattern-format` を担当と書き、ページ全体の行は担当を置かない決まりのため。

## ほかの spec との継ぎ目

先に設計が `main` に入った方の決めに従う。`composite-shell`・`shell-tooltip`・`keyframe-definition` は着地したので、上の設計に取り込んだ。

| spec | 継ぎ目 |
|---|---|
| `config-parse-diagnostics` | 新しい崩れは `ShellIssue` の種類として積む。ファイルの番号は `parse_files` が付けるので、読み手の中で気にしなくてよい。`collision-sort` の知らない値を知らせるなら、3.6 と同じ所（ファイルを締める所）に置く |
| `element-keyframe-image` | 本 spec の着地を待って実装する。`shell_target*.rs`・`shell_weave.rs` は、本 spec の後の形で読む |

## Performance & Scalability

- 読み込み: フォルダの走査は増やさない。開く回数は、分けたファイルの数だけ増える。
- 合成: 上の「fold・plan_order・plan_issues」のとおり並べ方の道を変えないので、確保は増えない。

## 話し合いの決めと危うさ

設計の話し合いの決め（2026-12-23 開発者・4 件とも推奨案で承認）:

1. **開けない分けたファイル**: SSP の測りの結果によらず、警告して続ける。SSP は記録なしに後のファイルも読まないので、違う点として §8 に書く。
2. **シンボリックリンクの分けたファイル**: 面の画像と同じく読まない。記録も残さない。`surfaces.txt` だけは直に開くので、今と同じくリンクでも読める。
3. **知らない `animation-sort` の記録**: 読み込みの warn 1 回に寄せる。値は文言の中に入れ、合成のたびの `debug!` は無くす。要件 2.9 の例外に加えた。`plan_issues_tests.rs` の `composing_unknown_sort_repeatedly_adds_no_warn` は「warn も debug も出ず、絵が毎回同じ」に直す。
4. **3.6 と 3.7 の両方が当てはまるとき**: 両方の警告を出す。

実装の前の突き合わせの決め（2026-12-31 開発者・4 件とも推奨案で承認）:

5. **借りる相手の分けたファイル**: 同じ決まりで読む。記録は `debug!`。
6. **借りたサーフェスの順**: 相手のシェルを単体で使うときの順のままにする。`animation-sort` がシェルに 1 つなので、今の `LenderFacts.animation_sort` で足りる。
7. **使わなかった `animation-sort`**: 合成シェルの順と相手の順が違うことは知らせない。
8. **上書きの見出しの記録**: 実際のファイル名を `file` 欄に入れる。

危うさ: 読む順は名前の比べ方で決まり、`animation-sort` も最後に読んだファイルで決まる。SSP で測っていない名前（とても長い数字・`0` が 2 つ以上付いた数字どうし・ASCII の外の英字の大小）では、SSP と順が違うかもしれない。

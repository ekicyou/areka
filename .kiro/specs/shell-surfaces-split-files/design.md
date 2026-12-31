# Design Document: shell-surfaces-split-files

## Overview

**Purpose**: シェルのフォルダの `surfaces***.txt` を全部読み、1 つのシェルの設定にまとめる。SSP 向けに定義を分けて書いたシェルの当たり判定・着せ替え・アニメーションが、areka でも欠けずに動く。

**Users**: 分けて書いたシェルの作者と、そのシェルを使うゴーストの利用者。

**Impact**: 読み込みの入口（`load_shell_target_with`）が `surfaces.txt` 1 つを開いて読む所を、「名前を選ぶ → 並べる → 順に開く → 1 回の読みで 1 つの `Shell` にする」に替える。`animation-sort` はシェルに 1 つの値から、面ごとの値に変わる。

`main` の `69fb9a8e7`（2026-12-31）のコードに合わせてある。借りる相手のシェルの読み（`shell_weave_read.rs`）も、同じ読み手に替える。

この設計は、SSP で測っていない仮の答え 1〜5（requirements.md の表）の上に書く。実装の先頭で測り、外れた点は「測りと、外れたら直す所」の表に従って直す。

### Goals
- 分けたファイルを決まった順で読み、`surfaces.txt` だけのときと同じ畳み込みに流す。
- `charset`・`version`・`animation-sort` を、書いたファイルごとに扱う。
- 読んだ順・開けないファイル・崩れのファイル名・効かなかった `animation-sort` を記録に残す。
- 借りる相手のシェルの分けたファイルも、同じ決まりで読む。
- 分けたファイルの無いシェルの結果を変えない。

### Non-Goals
- `surfacetable.txt`・`makoto.dll`・メニュー用の画像を読むこと。
- `collision-sort` を並びに使うこと。値は、続けて書いたときと同じく最後の行のものを運ぶだけにする。
- 二重定義・無い面への追記・箱・描けない行・カーソル・文字コードの警告にファイル名を足すこと。
- `alias.txt` の読みを変えること。

## Boundary Commitments

### This Spec Owns
- `surfaces***.txt` の名前の判定・読む順・開けないときの扱い（`shell_target_surfaces_files.rs`）。
- 複数の文面を 1 つの `Shell` にする入口 `parse_files` と、崩れと文面の番号の組 `FileIssue`。
- 定義の列の中のファイルの切れ目 `DefRef::File` と、面ごとの並べ方 `SurfaceMaster.animation_order`。
- 知らない `animation-sort` と、効かなかった `animation-sort` の記録。
- キーフレームの行の身元に足すファイルの番号（`KeyframeRow.file`）と、上書きの見出しのファイルの番号（`LentTargets.file`）。
- 借りたサーフェスごとの重なりの順の表（`Lenders` の `orders`）。

### Out of Boundary
- 同じ番号の足し方（`add_lines`）・追記の条件・別名の後勝ち・箱の決め。今の決めをファイルの順に当てはめるだけで、中身は変えない。
- 読めない行・読まなかったキーの新しい記録（`config-parse-diagnostics`）。
- 借りた相手のシェルを混ぜる決まり（完了 `composite-shell`）。同じ名前のキーフレームの勝ち負け（完了 `keyframe-definition`）。どちらも、読む順に流すだけで今の決まりが効く。

### Allowed Dependencies
- 向きは今のまま `areka-parsers` → `areka-emo-compose` → `areka-emo-present`。新しいクレートも外部の依存も足さない。
- `areka-parsers` は文面だけを受け、ファイル名もフォルダも知らない。ファイルは番号（渡した順・0 始まり）で指す。番号を名前に直すのは `areka-emo-present` だけとする。
- `areka-emo-compose` は記録を `ShapeIssue` で返し、読み込みの記録を自分では出さない（今の約束）。

### Revalidation Triggers
- `DefRef::File` の意味（番号・値）か、`FileIssue` の形を変えるとき → `config-parse-diagnostics`・借りる相手の読み（`shell_weave_read.rs`）。
- 読む順を変えるとき → キーフレームの後勝ちと、ツールチップの番号（`textlist.index`）。
- `SurfaceMaster` の欄か `Shell.animation_sort` の意味を変えるとき → 合成の計画（`plan*.rs`）と seriko。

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
        plan[plan 部品ごとの並び]
        shape[shape_issues]
    end
    entry --> list
    list -->|names| files
    files -->|文面の列| parse
    parse -->|ShellText FileIssue| files
    files -->|読んだ名前 と ShellText| entry
    entry --> alias --> digit --> fold
    fold -->|SurfaceMaster.animation_order| plan
    fold -->|効かなかったファイルの番号| shape
    shape --> log
    files -->|読んだ名前| log
    lender --> list
    files -->|相手の読んだ名前 と ShellText| lender
    lender -->|サーフェスごとの順| plan
```

**決めたこと**（比べた案は `research.md` の 4・5・12 節）

| 決め | 選んだ形 | 理由 |
|---|---|---|
| まとめ方 | 1 回の読みに文面を順に流す（案 C） | 位置のずらしも上限の受け渡しも要らない。文面をつなぐ案は 3.3・3.5・4.4・4.5 を満たせない |
| 入口の形 | 関数 `parse_files` 1 つ。読み手の構造体は公開しない | 状態は関数の中の変数で足りる |
| 崩れとファイル | `FileIssue { file, issue }` | `ShellIssue` の全部の種類に欄を足さずに済む |
| `animation-sort` の運び方 | 定義の列に切れ目 `DefRef::File` を置く（案 S2） | `Shell` に欄を足すと、直に書くテスト 15 か所前後が壊れる。文面が 1 つなら切れ目を置かないので、`Shell` は今と等しい |
| 面ごとの値の置き場所 | `SurfaceMaster` の欄 | 合成の段は `master` を既に借りている。表を引かず、確保もせず、部品の面は自分の値を読む。直に書く所は本番の 4 か所だけで、テストには無い |
| 借りたサーフェスの順 | `Lenders` に「割り当てた番号 → 順」の表を足し、相手の最初のファイルの値と違うサーフェスだけを載せる | 今の決まり（置き換えても、絵だけのサーフェスに足しても、相手の順）がそのまま残る。写した定義の前後に切れ目を差し込む案は、置き換えたサーフェスの順が自前に変わる。相手のファイルが 1 つなら表は空 |
| 読みの記録 | `read_surfaces_files` は出さず、事実を返す | シェル自身は info・warn、相手は debug と、水準が呼び手で変わる |
| `surfaces.txt` の開き方 | 一覧に無くても直に開く | フォルダは今と同じ失敗になり（4.3）、シンボリックリンクは今と同じに読める |

### Technology Stack

既存の Rust のクレートだけを使う。新しい依存は無い。

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 転記 | `areka-parsers` | 文面の列 → `Shell` | 記録もファイルの読みもしない |
| 面の表 | `areka-emo-compose`（`bevy_ecs`） | 面ごとの並べ方・効かない設定の検出 | |
| 読み込み | `areka-emo-present`（`tracing`） | 名前・順・開く・記録 | Windows でだけ組める |

## File Structure Plan

### 新しいファイル
```
crates/areka-parsers/src/shell/
└── parse_files_tests.rs                    # parse_files のテスト（文面だけ）
crates/areka-emo-compose/src/
└── fold_files_tests.rs                     # 面ごとの並べ方・部品・効かない設定のテスト
crates/areka-emo-present/src/
├── shell_target_surfaces_files.rs          # 名前を選ぶ・並べる・開く・読みの記録
└── shell_target_surfaces_files_tests.rs    # フォルダから読むテスト（接続の宣言は上のファイルの末尾）
```

### 変えるファイル

| ファイル（`crates/` の下・かっこは今の行数） | 変える所 |
|---|---|
| `areka-parsers/src/shell/parse.rs`（122） | `ShellText<I>`・`FileIssue`・`parse_files` を足し、`parse_all` を「文面 1 つの `parse_files`」にする |
| `areka-parsers/src/shell/model.rs`（877） | `AnimationOrder`・`SortOrder::animation_order`・`DefRef::File`・`ShellIssue::UnknownAnimationSort`。`Shell.animation_sort` の説明を「最初のファイルの値」に直す |
| `areka-parsers/src/shell/decode.rs`（961） | `Reading::finish` を、締めた後に `formats` が既定へ戻る形にする（ファイルごとに 1 回呼ぶ）。今のファイルの番号を持ち、`LentTargets` に入れる |
| `areka-parsers/src/shell/keyframe_lines.rs`（238） | `KeyframeRow.file` と、番号を受ける引数 |
| `areka-parsers/src/shell/lender.rs`（309） | `LentTargets.file` |
| `areka-parsers/src/shell/mod.rs`（160） | 公開する名前とテストの接続 |
| `areka-emo-compose/src/normalized.rs`（127） | `SurfaceMaster.animation_order` |
| `areka-emo-compose/src/fold.rs`（727） | 今のファイルの設定を持って列をたどり、面を作る所で値を入れ、行を足す所で違いを控える |
| `areka-emo-compose/src/base_image.rs` | 画像だけの面に既定の値を入れる（1 行） |
| `areka-emo-compose/src/world.rs`（649） | `ShellSettings.animation_sort` と `EmoWorld::animation_sort` を消し（この関数を指す説明が `world.rs` 57 行・`normalized.rs` 5 行・`plan.rs` 316 行に在るので、一緒に直す）、効かなかったファイルの番号のリソースを足す |
| `areka-emo-compose/src/plan.rs`・`plan_base.rs`・`plan_order.rs` | `Walk.sort` を消す。`Level.sort` は `AnimationOrder` にし、`lenders().animation_order(番号, master.animation_order)` を入れる |
| `areka-emo-compose/src/lenders.rs` | `Lenders.orders` と、それを載せる `with_orders`。`animation_sort` を `animation_order` に替える。`LenderFacts.animation_sort` は、相手の最初のファイルの値として残す |
| `areka-emo-compose/src/keyframe/fold.rs`・`keyframe/applied.rs` | 行の身元を（シェル, ファイル, 行の番号）にする |
| `areka-emo-compose/src/plan_issues.rs`（93） | `UnknownAnimationSort` を外し、`IgnoredAnimationSort` を足す（冒頭の説明も直す） |
| `areka-emo-present/src/shell_target.rs`（990） | 443〜469 行を呼び出しに替え、記録 3 か所を直す。`SURFACES_TXT` も移すので、行数は今より減る。冒頭と `load_shell_target` の説明の「`surfaces.txt` 1 つ」も直す |
| `areka-emo-present/src/shell_target_digit_image.rs`（204） | `resolve_digit_images`・`settle_clips`・`settle_rows` の `issues` の型と、`retain_mut` の中の分解 |
| `areka-emo-present/src/shell_target_issue_log.rs`（268） | キーフレームの行のファイル名。`UnknownAnimationSort` を外し、`IgnoredAnimationSort` を足す |
| `areka-emo-present/src/shell_weave_read.rs`（324） | `read_surfaces_files` を呼ぶ。`ReadShell` に、読んだ名前・飛ばしたファイル・サーフェスごとの順を足し、`issues` を `Vec<FileIssue>` にする |
| `areka-emo-present/src/shell_weave_tables.rs`（164）・`shell_weave.rs`（857） | 相手のサーフェスごとの順を、割り当てた番号の表に直して `with_orders` へ渡す |
| `areka-emo-present/src/shell_weave_log.rs`（611） | 相手の崩れのファイル名、読んだ順と飛ばしたファイルの `debug!`。相手の知らない `animation-sort` の専用の記録は、崩れの記録に移るので消す |
| `areka-emo-present/src/shell_weave_override.rs`（722）・`shell_weave_override_log.rs`（282） | `OverrideNote.file` と、記録の `file` 欄の名前。`ShapeIssue` の分かれも直す |
| 今あるテスト | `plan_issues_tests.rs`・`shell_target_shape_issues_tests.rs`（知らない値の記録の出どころと文言）、`world.rs` の中のテスト（消した口の分）、`shell_weave_log_tests.rs`（相手の知らない値の文言）、`KeyframeRow`・`LentTargets` を直に書く `issue_tests.rs`・`lender_tests.rs` |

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
| 2.9 | 分けたファイルが無い | parse_files・surfaces_files | 切れ目を置かない・記録の分かれ |
| 2.10, 4.10 | 借りる相手 | lender・surfaces_files | `read_shell`・`ReadShell` |
| 3.1, 3.2 | `charset` | surfaces_files | ファイルごとに `charset::decode` |
| 3.3 | `animation-sort` と部品の面・借りた面 | parse_files・fold・plan・lender | `DefRef::File`・`animation_order`・`Lenders::with_orders` |
| 3.4 | 画像だけの面への追記 | fold | `fold_append` の新設の枝 |
| 3.5 | `version` | parse_files | ファイルごとの `Reading::finish` |
| 3.6 | 知らない値 | parse_files・entry | `ShellIssue::UnknownAnimationSort` |
| 3.7 | 効かない設定 | fold・plan_issues・entry | `ShapeIssue::IgnoredAnimationSort` |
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
| parse_files | parsers | 文面の列を 1 つの `Shell` にする | 2.1〜2.5, 2.9, 3.3, 3.5, 3.6, 4.4, 4.5, 4.7 | lexer・decode（P0） | Service |
| fold・plan・plan_issues | compose | 面ごとの並べ方と、効かない設定の検出 | 2.3, 2.4, 3.3, 3.4, 3.7 | parse_files（P0） | State |
| surfaces_files | present | 名前・順・開く・読みの記録 | 1.1〜1.7, 3.1, 3.2, 4.1〜4.3, 4.8, 4.9 | list_file_names・parse_files（P0） | Service |
| lender | present | 相手の分けたファイルを読み、記録を debug で出す | 2.10, 3.3, 4.4, 4.10 | surfaces_files（P0） | Service |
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
/// アニメーションの並べ方として働く値（未指定と知らない値は `Descend`）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnimationOrder { Ascend, #[default] Descend }

impl SortOrder { pub fn animation_order(&self) -> AnimationOrder; }

pub enum DefRef { /* 今の 4 種 */
    /// ここから `file` 番目のファイルの定義。値はそのファイルが書いた `animation-sort`（書いていなければ `None`）。
    File { file: usize, animation_order: Option<AnimationOrder> },
}

pub enum ShellIssue { /* 今の種類 */
    /// `animation-sort` の値が `ascend`／`descend` でないので `descend` として組む（warn）。
    UnknownAnimationSort { value: String },
}
```

**ファイルごとにすること**
- 字句に分ける。閉じていないブレスは、今の 1 ファイルのときと同じく、そのファイルの終わりで中身を落とす。行の番号はファイルの頭から数える。
- `version` の宣言と新旧の書式を締める（今の `Reading::finish`）。
- `animation-sort` を決める。ファイルの中では今と同じく最後の行が勝つ。descript はファイルのどこにも書けるので、切れ目の値は読み終えてから入れる。
- 積んだ崩れに、そのファイルの番号を付ける。知らない `animation-sort` の崩れもここで積む。

**ファイルをまたいで続けること**
- `Shell` の列・箱・描けない行・カーソル・ツールチップ・キーフレーム・借りる書き方の列と、範囲の幅の合計（画像の側と箱の側の両方）。

**約束**
- `DefRef::File` は 2 つ目以降のファイルの頭に必ず 1 つ在る。読む側は切れ目を数えず、`file` の値を使う（測り 4 の直しで列を並べ直しても、番号がずれない）。
- 最初のファイルの値は、今と同じく `Shell.animation_sort`（原文つき）が持つ。後のファイルは書き換えない。
- `Shell.collision_sort` は最後に書いた行の値になる。使う所は無い。
- 値の欄が空の `animation-sort,` は、今と同じく書いていないものとして扱う。

### areka-emo-compose

#### fold・plan・plan_issues

```rust
pub struct SurfaceMaster { /* 今の 4 つの欄 */
    /// この面のアニメーションの並べ方（最初に定義したファイルの設定）。
    pub animation_order: AnimationOrder,
}

pub enum ShapeIssue { /* UnknownAnimationSort を外す */
    /// `file` 番目のファイルの `animation-sort` が、違う並べ方の面へ足した行に効かない。
    IgnoredAnimationSort { file: usize },
}
```

**畳み込みが持つ今のファイル**: 番号と、書いた `animation-sort`（`Option<AnimationOrder>`）。最初は 0 と `Shell.animation_sort`、`DefRef::File` に当たるたびにその 2 つの値へ替える。

| 所 | すること |
|---|---|
| 面を新しく作る（`fold_plain_surface` の新設の枝・`fold_append` の画像だけの面の枝） | 今のファイルの値（書いていなければ `Descend`）を `animation_order` に入れる。3.4 は後の枝だけで満たす |
| 在る面へ 1 行以上を足す（`add_lines` を呼ぶ 2 か所） | 面が自前で（`Lenders::lent` が `None`）、今のファイルが `animation-sort` を**書いていて**、値が面の `animation_order` と違えば、ファイルの番号を集合に控える。面の値は変えない |
| 画像だけの面を作る（`apply_base_images`） | `Descend` を入れる。アニメーションが無いので、並べ方は使われない |

- 番号の集合は `BTreeSet<usize>` のリソースに置き、`shape_issues` が番号の昇順に `IgnoredAnimationSort` を 1 件ずつ、列の先頭に返す。集合なので、面がいくつ在ってもファイルごとに 1 件になる。
- 知らない値は `Descend` として比べる。知らない値を書いたファイルが `ascend` の面へ足せば、3.6 と 3.7 の両方が出る。
- 借りた面の順は、`Lenders::animation_order` が決める。自前の面なら `master.animation_order`、借りた面なら `orders` の値、無ければ `LenderFacts.animation_sort`（書いていないか知らない値なら `Descend`）。`fold` が借りた面の `master` に入れた値は使わない。
- `orders` に載せるのは、相手のブレスが定義する面のうち、相手の面の表での `animation_order` が、相手の最初のファイルの値と違うものだけにする。絵だけの面は載せない（今と同じく、相手の最初のファイルの値になる）。
- 合成の段は、段ごとに自分の番号と `master` から順を引く。部品の面も、土台を置き換える `base` の面も、段ごとに自分の `master` を持つので、自分の設定で並ぶ。
- 合成の道に確保は足さない。合成シェルでなければ、表の引きも今より増えない。走査の頭で借りていた `Walk.sort` が無くなる。
- 知らない値を合成のたびに残していた `debug!`（`plan_order.rs` の `match level.sort` の最後の枝）は、値が 2 つに決まるので無くなる。読み込みの warn が 1 回出る。

### areka-emo-present

#### surfaces_files（`shell_target_surfaces_files.rs`）

```rust
/// 名前の一覧から読む候補を選び、読む順に並べる（fs に触らない）。
/// `surfaces.txt` に当たる名前が無ければ `surfaces.txt` を足し、大小だけ違えば `surfaces.txt` に置き換える。
pub(super) fn select_surfaces_files(names: &[String]) -> Vec<&str>;

/// 読んだファイルの名前（読んだ順）と、面が無いときの記録に要る事実。
/// `FileIssue::file` と `ShapeIssue::IgnoredAnimationSort::file` は `names` の位置。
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
- **順の鍵**: `(名前を to_ascii_uppercase したもの, 元の名前)` の組を `str` として比べる（UTF-8 のバイトの順は文字コードの順と同じ）。
- **フォルダ**: `list_file_names` が一覧から外すので、分けたファイルの名前のフォルダは候補にならない。`surfaces.txt` という名前のフォルダは、候補に足した `surfaces.txt` を開く所で失敗し、`Read` になる。今ある 3 つのテストがそのまま通る。
- **消えたとき**: `surfaces.txt` の `NotFound` は、今と同じく「無い」として続ける。分けたファイルは、一覧の後に消えた場合も「開けない」として warn を残す。

#### entry・digit_image（`shell_target.rs`・`shell_target_digit_image.rs`）

- 443〜469 行は `read_surfaces_files` の呼び出しになる。失敗の `error!` は、今と同じ文言でここが出す。その後の順（`alias.txt` → 数字だけの欄 → 面が無いか）は変えない。
- `resolve_digit_images` と `settle_clips` は `&mut Vec<FileIssue>` を受け、`issue` の欄だけを今と同じに書き換えるか取り除く。崩れも定義もファイルの順に並ぶので、突き合わせの順は変わらない。
- 崩れの記録は `issue.message()` を `issue.message_in(名前)` に替える。
- `log_shape_issues` は読んだ名前の列も受ける。シェル自身の番号は、`ReadFiles.names` で名前に直す。
- `log_keyframe_issues` と `log_overrides` も、読んだ名前の列を受ける。

#### lender（`shell_weave_read.rs`・`shell_weave_tables.rs`・`shell_weave_log.rs`・`shell_weave_override*.rs`）

- `read_shell` は `read_surfaces_files` を呼ぶ。`ShellLoadError::Read` は、今と同じ `Unreadable`（パスと理由）に直す。
- `ReadShell` は読んだ名前と飛ばしたファイルを持ち、`shell_weave_log.rs` が、相手のフォルダを添えた `debug!` にする。相手の崩れとキーフレームの行は、相手の名前の列で名前に直す。
- サーフェスごとの順は、`read_shell` が既に組んでいる相手の面の表から引く。`tables::lenders` が、割り当てた番号の表に直す。
- `OverrideNote.file` は `Option<usize>`。見出しが `LentText.overrides` に在れば、その番号を入れる。合成シェルが割り当てた番号を偶然に直に書いた見出しは、そこに無いので `None` になる。記録は、読んだファイルが 1 つならその名前を、2 つ以上で `None` なら欄を出さない。
- `file` 欄の無い記録（断った別名の行など）は変えない。

## 記録

| 要件 | 水準 | 欄 | 文言 |
|---|---|---|---|
| 4.1 | info | `shell_dir`・`files` | `shell: 分けた surfaces のファイルを含めて、この順に読んだ`（分けたファイルを 1 つ以上**読めた**とき） |
| 4.2 | warn | `path`・`error` | `shell: 分けた surfaces のファイルが開けないので飛ばして続ける` |
| 4.3 | error | `path`・`error` | 今のまま |
| 3.6 | warn | − | `shell: {file} の animation-sort の値 `{value}` が ascend／descend でないので descend として組む` |
| 3.7 | warn | `file` | `shell: このファイルの animation-sort は、ほかのファイルが先に定義した違う並べ方の面には効かない` |
| 4.4 | 今のまま | 上書きの見出しは `file` | 今の文言か `file` 欄の `surfaces.txt` の所にファイルの名前が入る |
| 4.10 | debug | `folder` と、上の行の欄 | 上の行と同じ文言（相手の分） |
| 4.9 失敗 | error | `shell_dir`・`files` | `shell: シェルに面が 1 つも無い（読んだ surfaces のファイルのどれも面を定義せず、面の画像も無い）` |
| 4.9 画像だけ | info | `shell_dir`・`files`・`surfaces` | `shell: 読んだ surfaces のファイルのどれも面を定義しないので、面の画像だけで面を組んだ` |

- 4.9 の 2 つは、分けたファイルが一覧に在るとき（開けなかった場合を含む）だけこの文言にする。無いときは今の文言と欄 `surfaces_txt` のままにする（2.9）。
- 採寸の読み（`LoadRecords::Quiet`）では、3.6・3.7・4.4 は今ある `if records.emits()` の中で出すので止まる。4.1・4.2 の `log_read` も、入口が同じ条件の中で呼ぶ。3.7 の検出は畳み込みの中で毎回動くが、`shape_issues` を呼ばないので記録にならない。
- 宛先は今と同じ `areka_emo_present::shell_target`。兄弟のファイルから出すときは `target:` で指す（`shell_target_alias_file.rs` と同じ）。

## 測りと、外れたら直す所

### 回し方

`ssp.exe --option bootunlock,standalone,readonly --offline-dump "<検体>" --dump-output-dir "<出力>" --dump-error-log "<出力>\log.csv"`。検体と出力はワークツリーの `target\` の下に置き、起動中の SSP には触れない。絵は 1 色塗りにして、書き出した PNG の画素で読む。SSP の版を結果と一緒に控える。

**検体の並びの見せ方**: 画面を 6 つの升に分け、4 枚の絵から取れる 6 組を 1 升に 1 組ずつ割り当てる。どの絵も、自分が入る組の升だけを塗り、ほかの升は透明にする。どの 2 枚の上下も画素で読めるので、一番上の 1 枚だけでなく全体の並びが分かる。

### 5 点の測りと、結果ごとの直し

「直す所」の要件は、結果が仮の答えと違ったときに、テストの期待と一緒に直す。

| # | 測り方 | SSP の結果 | 直す所 |
|---|---|---|---|
| 1 順 | `surfaces.txt`・`surfaces2.txt`・`surfaces10.txt`・`surfaces-a.txt`・`surfaces_a.txt`・`surfacesa.txt`・`surfacesB.txt` が、同じ面の同じ animation 番号（`always`）を違う色で書く。先勝ちで残った色のファイルを除いて繰り返し、全部の順を出す。先勝ちかどうかは二重定義の記録（先に定義された位置が載る）でも確かめる。英字の大小をそろえるなら `surfacesa` が `surfacesB` より先、そろえないなら後になる | 仮の答えのとおり | なし |
| | | 数字を数として比べる・別の文字の順 | `select_surfaces_files` の鍵だけ。要件 1.4・1.5 |
| | | `surfaces.txt` がいつも最初 | 同じ関数の鍵の先頭に「`surfaces.txt` か」を足す。要件 1.5 |
| 2 重なり | 同じ面の element・animation を 2 つのファイルに書く。どちらのファイルにも、共通の番号の行（位置をずらす）と、片方だけの番号の行を 1 つずつ書く（両方残るのか、置き換わるのかを見分ける）。collision は二重定義の記録の有無だけを見る（PNG には出ない） | 仮の答えのとおり | なし |
| | | 後のファイルのブレスが、前のファイルの定義を置き換える・後のファイルの animation が勝つ | `fold.rs` の `fold_plain_surface`（置き換え）か `add_lines`（後勝ち）。面を最後に書いたファイルの番号を畳み込みの中の表に持ち、違うファイルのときだけ分ける。シェル内バルーンの箱は別の列で足すので、`BoxDefinition` にファイルの番号を足し、`boxes.rs` の `distribute` も同じ決めにする。要件 2.2・2.3 |
| 3 `animation-sort` | 下の「3 の検体」 | 下の表 | 下の表 |
| 4 後のファイルの面への追記 | `surfaces.txt` の `surface.append200` が、`surfaces2.txt` で初めて定義される面 200 を指す | 効かない | なし |
| | | 効く | `parse_files` の最後で、追記とそのお座り位置を面の定義の後ろへ並べ直す。箱の追記（`boxes.rs`）も同じ順にする。同じファイルの中の前後には今の決めが在るので、並べ直すのはファイルをまたぐ分だけにする。移した追記の前後には、元のファイルの番号と値を持つ `DefRef::File` を置く。要件 2.4 |
| 5 開けない | PowerShell の `[IO.File]::Open(path, 'Open', 'Read', 'None')` で `surfaces2.txt` を掴んだまま回す | 読めた分で続ける（記録の有無は問わない） | なし |
| | | シェルの読み込みに失敗する | なし。警告して続ける形を保ち、§8 に【SSP と違う】点として書く（設計の話し合いの決め 1） |

1 の測りは「先に読んだ animation が勝つ」ことに頼る。2 の結果が違ったら、1 の色の読み方も直す。

**3 の検体**: 番号の小さい順に赤 1・緑 2・青 3・黄 4 の `always` を重ねる。`descend` なら 1→2→3→4 の順に上へ、`ascend` なら逆になる。`surfaces.txt` は `descend`、`surfaces2.txt` は `ascend` を書く。宣言を入れ替えた組と、`surfaces2.txt` に宣言が無く `surfaces.txt` が `ascend` の組、`surfaces.txt` に宣言が無く `surfaces2.txt` が `ascend` の組も作る（全部で 4 組）。

| 面 | 中身 |
|---|---|
| A | `surfaces.txt` だけが 1〜4 を書く |
| B | `surfaces2.txt` だけが 1〜4 を書く |
| C | `surfaces.txt` が 1・3、`surfaces2.txt` の追記が 2・4 を書く |
| D | `surfaces.txt` の面が、部品として B を置く |
| E | 画像だけで在る面へ、`surfaces2.txt` の追記が 1〜4 を書く |

| SSP の結果 | 見分け方 | 直す所 |
|---|---|---|
| 最初に定義したファイル（仮の答え） | A・C は `descend`、B・D・E は `ascend` | なし |
| その面に最後に触れたファイル | C が `ascend` | `fold.rs` の、行を足す所で控える代わりに `animation_order` を書き換える（1〜2 行）。宣言の無いファイルが触れたときに既定へ戻すかは、`surfaces2.txt` に宣言の無い組の C で決める。3.7 は「前のファイルの設定が効かない」記録に変わる。要件 3.3・3.4・3.7 |
| 部品は表示中の面に従う | D だけが `descend` | `plan.rs` の `Walk` に根の面の値を持たせ、`Level` へ渡す。要件 3.3 の最後の文 |
| 画像だけの面は既定のまま | E だけが `descend` | `fold_append` の新設の枝で `Descend` を入れる。要件 3.4 |
| 宣言の無いファイルが前の設定を引き継ぐ | 宣言の無い組の B が `ascend` | `parse_files` が切れ目に入れる値。要件 3.3 |
| **シェルに 1 つ** | A〜E が全部同じ | 下の「小さい形」。要件 3.3・3.4・3.7 |
| **アニメーション 1 つずつが、書いたファイルに従う** | C が `descend` でも `ascend` でもない並び（宣言を入れ替えた組の C も見る） | **実装を止めて開発者に報告する** |

表に無い結果も、最後の行と同じ扱いにする。アニメーション 1 つずつの形は、値を持つ所が面からアニメーションに移り、設定の違うアニメーションどうしの前後の決めも要るので、この設計では受けられない。測りで得た並びの全部を報告に載せる。

### `animation-sort` がシェルに 1 つと分かったときの小さい形

`parse_files`・`FileIssue`・`surfaces_files`・lender の読み・`KeyframeRow.file`・`LentTargets.file`・3.6 の記録は、この文書のまま作る。次は**作らない**: `DefRef::File`・`AnimationOrder`・`SurfaceMaster.animation_order`・`Lenders.orders`・`IgnoredAnimationSort`。`areka-emo-compose` の変更は、キーフレームの行の身元、`ShapeIssue::UnknownAnimationSort` を外すこと、`plan_order.rs` の知らない値の `debug!` を消すことの 3 つになる（知らない値を `descend` として並べる動きは、今のまま在る）。`composing_unknown_sort_repeatedly_adds_no_warn` の期待も、話し合いの決め 3 のとおりに直す。

勝つファイルは 4 組の絵で見分ける。最初のファイルと最初に書いたファイルの違いは、`surfaces.txt` に宣言の無い組に出る（前者は全部 `descend`、後者は全部 `ascend`）。

| 勝つファイル | `Shell.animation_sort` の作り方 |
|---|---|
| 最後に書いたファイル | 続けて上書きするだけ（ファイルごとの出し入れをやめる） |
| 最初のファイル | 2 つ目以降の値を捨てる |
| 最初に書いたファイル | 値が空のときだけ入れる |

3.7 は「2 つのファイルが違う値を書いた」記録に意味が変わる。負けたファイルは `parse_files` の中で分かるので、`ShellIssue` の種類を 1 つ足して 3.6 と同じ道で出す。

この分かれがあるので、タスクは「測り → 名前・順・まとめる読み → `animation-sort`」の順に並べる。面ごとの `animation-sort` に、測りより先に手を付けない。

## Error Handling

- 読み込みの失敗は今の 3 つ（`List`・`Read`・`Empty`）のまま。新しい失敗は足さない。
- 分けたファイルの失敗は、ファイル 1 つの中に留める。開けないファイルは飛ばし、崩れたファイルは読めた分を使う。
- 番号から名前を引く所は、作り上はずれない（`parse_files` へ渡した列と `names` は同じ順・同じ数）。

## Testing Strategy

**どこで動くか**: 2026-12-23 にクラウドの Linux で確かめた。`cargo check -p areka-parsers` は通る。テストは `areka-parsers` も含めてどれも組めない（`areka-parsers` は開発用の依存 `sample-ghost-kit` → `areka-nar` が Windows の口を使う。`areka-emo-compose`・`areka-emo-present` は `areka-emo-atlas` が Linux で組めない）。下のテストは全部 Windows の PC で回す。Linux で見られるのは、`areka-parsers` の型の確かめと行数だけである。

**単体: `parse_files_tests.rs`**
1. `parse_all(s)` と `parse_files([s])` の `Shell` が等しく、`DefRef::File` が無い（2.9）。
2. 2 つの文面の面・追記・別名・箱・お座り位置が、続けて書いた文面と同じ結果になる。比べる前に `DefRef::File` を除く（2.1・2.2・2.5）。
3. 前の文面が閉じていないブレスで終わっても、後の文面の面が読める。崩れの番号と行がその文面のものになる（4.4・4.5）。
4. 幅の合計の上限を 2 つの文面で越えると、越えた側の番号で崩れが 1 件出る。箱の側も同じ上限で止まる（4.7）。
5. 旧書式の文面と新しい書式の文面が 1 つずつなら `MixedFormats` が出ない。`version` の食い違いは文面ごとに 1 件出る（3.5）。
6. 切れ目の値: 書いた・書いていない・知らない値の 3 通り。知らない値の崩れに番号が付く（3.3・3.6）。
7. ツールチップ・キーフレーム・借りる書き方が、続けて書いた文面と同じ並びと添字になる。キーフレームの行と上書きの見出しに、その文面の番号が付く（2.2・4.4）。

**単体: `fold_files_tests.rs`**（文面 → `parse_files` → `EmoWorld` → 計画）
1. `surfaces.txt` 役が `descend`、2 つ目が `ascend` の面の並びが、面ごとに違う（3.3）。
2. `descend` の面が `ascend` のファイルの部品を置くと、部品の中だけが逆に並ぶ。`base` で置き換えた面も同じ（3.3）。
3. 画像だけの面へ 2 つ目が追記すると、2 つ目の設定になる（3.4）。
4. 違う設定の面 3 つへ追記しても `IgnoredAnimationSort` は 1 件。同じ設定・宣言なし・別の面だけを定義する場合は 0 件（3.7）。
5. 後のファイルで初めて定義される面への追記は効かず、今の記録が 1 行出る（2.4）。同じ面の 2 つの定義は、同じ番号の element と collision が両方残り、animation は前の方が残る（2.3）。
6. 2 つの文面の同じ行の番号に、同じ固有名を書いた element の行が在ると、取り合いの記録が出る。同じ番号の違う間違いは、別々の記録になる（4.4）。
7. 借りた面の順は `orders` の値、無ければ相手の値になる。違う設定の自前のファイルが借りた面へ足しても、`IgnoredAnimationSort` は 0 件（3.3・3.7）。

**結合: `shell_target_surfaces_files_tests.rs`**
1. `select_surfaces_files`: 1.4・1.5 の例の名前、大小だけ違う名前（`Surfaces.txt` だけなら `surfaces.txt` になる）、当てはまらない名前（1.3 の例）、控えの名前。入力の並びを全部入れ替えても同じ結果（1.1〜1.6）。
2. 分けたファイルだけのシェルが組める（1.7）。分けたファイルの当たり判定と面が、`load_shell_target` と `load_shell_target_quiet` の両方で同じに返る（2.1・2.8）。
3. Shift_JIS の `surfaces.txt` と `charset,UTF-8` の `surfaces2.txt` の日本語の当たり判定の名前が、どちらも読める（3.1・3.2）。
4. 開けない分けたファイル: `OpenOptions::share_mode(0)` で掴んだまま読む。warn 1 行と `path`、残りの面が読めることを見る（4.2）。開く関数を差し替える口は作らない。
5. `surfaces.txt` という名前のフォルダが、分けたファイルが在っても `Read` になる（4.3）。
6. `alias.txt` と分けたファイルの同じ別名は、分けたファイルが勝つ（2.6）。`surfaces.txt` の数字だけの欄が、`surfaces2.txt` の面を指す（2.7）。書き換えた欄の崩れに正しいファイル名が残る（4.4）。
7. 記録: 読んだ順の info 1 行（4.1）、崩れ・知らない値・効かない設定のファイル名（3.6・3.7・4.4）、面が無い 2 つの場合の文言（4.6・4.9）。全部を起こすシェルを記録なしで読むと、記録が 0 行になる（4.8）。
8. 借りる相手: 相手の `surfaces2.txt` だけに在る面を借りられる（2.10）。2 つのファイルの順が違う相手で、借りた面の順が、相手を単体で使うときと同じになる。面を置き換えても、絵だけの面に足しても、今と同じ順のまま（3.3）。相手の読んだ順・開けないファイル・崩れが `debug!` に出て、`warn!` には出ない（4.10）。`surfaces2.txt` に書いた見出しの相手が無いとき、`file` 欄が `surfaces2.txt` になる（4.4）。

- どのテストも、分けたファイルを読まなければ落ちる値を見る（5.2）。「記録が出ない」だけを見るテストには、出る場合の対を必ず付ける。
- 合成の確保の数は、今ある `crates/areka-emo-present/src/presenter/show_alloc_tests.rs` ほかが変わらず通ることで確かめる。基準の数を増やさない。
- `file_length_guard_test.rs` が通ること。

**実機**（PC・5.4・5.5）: `2024_12_iyago` を `target\` の下の根へ写し、シェル `master` を読む。`surfaces2.txt` の追記が指す面で、`surfaces.txt` の当たり判定と重ならない点を選び、`頭` が返る MCP の答えかログを残す。4.1 の info で 3 つのファイルの順も控える。`surfaces3.txt` の中身と、各ファイルの `charset`・descript の有無は未確認なので、ここで見る。

## 着地のときの文書

- 網羅台帳: `ukadoc:manual_shell` の注記から「分割された追加ファイルを読む経路が無い」を外し、残りの 3 つは残す。同じ注記の「`shell_target::SURFACES_TXT` が指す 1 つの surfaces.txt」も、読むファイルが増え、定数が移るので直す。状態は変えない（6.1）。`charset,文字コード`・`version,*`・`animation-sort,ソート順序` の注記をファイルごとの扱いに直す（6.2）。
- `doc/compat-architecture.md` のキーフレームの表の「分けた `surfaces*.txt`」の行（921 行目）: 読むようになったことと、読む順で最後の定義が勝つことに直す。
- `doc/compat-architecture.md` §8: 仮の答え 1〜5 の 5 点に、決めと SSP の版・測りの結果を書く（6.3）。測れなかった点は理由を書く。
- ほかの行は直さない（6.4）。網羅台帳の `owner` は `animation-sort,ソート順序` の 1 行だけに登記した（2026-12-31）。`charset` の行には別の担当が居て、`version` の行の注記は `seriko-legacy-pattern-format` を担当と書き、ページ全体の行は担当を置かない決まりのため。

## ほかの spec との継ぎ目

先に設計が `main` に入った方の決めに従う。`composite-shell`・`shell-tooltip`・`keyframe-definition` は着地したので、上の設計に取り込んだ。

| spec | 継ぎ目 |
|---|---|
| `config-parse-diagnostics` | 新しい崩れは `ShellIssue` の種類として積む。ファイルの番号は `parse_files` が付けるので、読み手の中で気にしなくてよい。`collision-sort` の知らない値を知らせるなら、3.6 と同じ所（ファイルを締める所）に置く |
| `element-keyframe-image` | 本 spec の着地を待って実装する。`shell_target*.rs`・`shell_weave.rs` は、本 spec の後の形で読む |

## Performance & Scalability

- 読み込み: フォルダの走査は増やさない。開く回数は、分けたファイルの数だけ増える。
- 合成: 上の「fold・plan・plan_issues」のとおり、確保は増えない。

## 話し合いの決めと危うさ

設計の話し合いの決め（2026-12-23 開発者・4 件とも推奨案で承認）:

1. **開けない分けたファイル**: SSP の測りの結果によらず、警告して続ける。SSP が失敗にするなら、違う点として §8 に書く。
2. **シンボリックリンクの分けたファイル**: 面の画像と同じく読まない。記録も残さない。`surfaces.txt` だけは直に開くので、今と同じくリンクでも読める。
3. **知らない `animation-sort` の記録**: 読み込みの warn 1 回に寄せる。値は文言の中に入れ、合成のたびの `debug!` は無くす。要件 2.9 の例外に加えた。`plan_issues_tests.rs` の `composing_unknown_sort_repeatedly_adds_no_warn` は「warn も debug も出ず、絵が毎回同じ」に直す。
4. **3.6 と 3.7 の両方が当てはまるとき**: 両方の警告を出す。

実装の前の突き合わせの決め（2026-12-31 開発者・4 件とも推奨案で承認）:

5. **借りる相手の分けたファイル**: 同じ決まりで読む。記録は `debug!`。
6. **借りたサーフェスの順**: `Lenders` の表に持つ。写した定義の前後に `DefRef::File` を差し込む形は採らない。
7. **効かなかった `animation-sort`**: 借りたサーフェスには出さない。
8. **上書きの見出しの記録**: 実際のファイル名を `file` 欄に入れる。

危うさ: 仮の答え 3 が外れると作り直しになるのは、`animation-sort` の部分だけである。測りを先に行い、その部分を最後のタスクに置いて抑える。

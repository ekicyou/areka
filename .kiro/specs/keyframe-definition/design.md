# 設計: keyframe-definition

## Overview

**Purpose**: シェルの作者が `surfaces.txt` に書いたキーフレームの定義と参照を、型の付いた値にして動かす側の spec へ渡す。読めない所はそこだけ無視し、行を名指して記録する。

**Users**: キーフレームを書くシェルの作者（記録を見て書き間違いを直す）と、`element-keyframe-motion`・`element-keyframe-image`・`keyframe-script-control`・`balloon-window-keyframe`・`text-reveal-keyframe`・`puppet-keyframe-param` の開発者（渡された値で動きを作る）。

**Impact**: 今はキーフレームのブレスと `animation*.keyframe`・`animation*.name` の行が記録なしで捨てられ、element の行の `--name`・`--keyframe` などは「描画に映さない」の警告にまとめられる。本設計では、`areka-parsers` が行を写し、`areka-emo-compose` が値にして、面の表 `EmoWorld` に載せる。画面の見え方は変わらない。

### Goals

- `keyframe.名前` のブレスの全部の行を `KeyframeDef` に読み、名前で引けるようにする（要件 1〜7）。
- 3 か所の参照・固有名・変形の中心を、サーフェスごとの `SurfaceKeyframes` にする（要件 8〜11）。
- 無視した所を、見出し・行の番号・行の原文・理由つきの警告で、1 行の同じ間違いにつき 1 件残す（要件 12）。
- キーフレームを書いていないシェルの絵・再生・記録を変えない（要件 14）。

### Non-Goals

- 絵を動かすこと・描くこと、`image` の値が指す絵やサーフェスが在るかの判定。
- 台本の `\![keyframe,…]`・`\![transition,…]` を読むこと（値とオプションの読み手だけを、台本の側から呼べる形で置く）。
- `offset-path` の道筋を使うこと。
- 名前を `\i`・`\![anim,…]`・`\![bind,…]` で使うこと。
- 分けた surfaces のファイルを読むこと。

## Boundary Commitments

### This Spec Owns

- `surfaces.txt` のキーフレームの行の転記（`KeyframeText`）と、行の身元（`KeyframeRow`）。
- 数・時間・割合・長さ・角度・`target`・点・再生のオプション・変形の中心の読み手。`surfaces.txt` にもサーフェスにも結び付かない。
- 定義の表（`KeyframeTable`）: 後勝ち・合成・循環・使えない定義・最初から使える `hop` と `swing`。
- サーフェスごとの表（`SurfaceKeyframes`）: element・サーフェス自身・アニメーションの参照と名前。
- `animation*.name` を読むこと。`seriko-script-triggers` の設計は 2026-12-23 の時点で `origin/main` に無い（brief だけ）ので、置き場は本設計が決める。同 spec は `AnimationKeyframes::name` を使う。
- キーフレームの記録の種類（`KeyframeFault`）と文言。

### Out of Boundary

- 相手が受けられない `target` と、1 回が 100 ミリ秒より短い `infinite` の記録（`element-keyframe-motion`）。
- `em`・`%` を画素の数へ直すこと、`--transform-origin` の既定、`alpha` を 0〜1 に収めること（動かす側）。
- `resolve_digit_images` に `image` の値を通すこと（`element-keyframe-image`）。本設計は、面の表を組む前に値を読める順にするところまでを持つ。
- バルーンの `descript.txt` からブレスの行を集めること（`text-reveal-keyframe`）。
- 正典の `--clipping`・`--alpha`・`--scaling` の読み方と、animation の先勝ち・追記の決まり。

### Allowed Dependencies

依存の向き（左の物だけを使える）:

```
dola ─────────────┐
areka-parsers ─→ areka-emo-atlas ─→ areka-emo-compose ─→ areka-emo-present ─→ areka-runtime
```

- 足す依存は `areka-emo-compose` → `dola` の 1 本だけ。使うのは `CssEasing`・`TimeSpan`・`TimeDelta`・`TimeScale`・`runtime::{FillMode, IterationCount, IterationDelay}`。
- `areka-parsers` は `dola` を知らない。値の意味は読まず、行と欄の区切りだけを写す。
- `keyframe/` の中の向きは `number → values → play → definition → table → applied → fold`。`issue` は全部から使われる。
- `number`・`values`・`play` は、`Shell`・`EmoWorld`・`KeyframeRow` を使わない。

### Revalidation Triggers

- `KeyframeDef`・`KeyframeValue`・`PlayOptions`・`TargetKeyframes` の欄を変えたとき → 動かす側の全部。
- `ElementKey` の数え方か `PathStep::Element` の数え方を変えたとき → `element-keyframe-motion`・`keyframe-script-control`。
- `KeyframeReading` を作る所と面の表を組む所の順を変えたとき → `element-keyframe-image`。
- `KeyframeBrace` の形を変えたとき → `text-reveal-keyframe`。
- `surfaces.txt` を 2 つ以上のファイルに分けて読むようになったとき（`shell-surfaces-split-files`）→ 行の番号だけでは身元が一意でなくなるので、`KeyframeRow` にファイルを足す。
- `seriko-script-triggers` の設計が、本設計より先に別の置き場で `main` に入ったとき → `animation*.name` の置き場をそちらに合わせる。

## Architecture

### Existing Architecture Analysis

`balloon.名前` のブレスの作りに乗せる。`areka-parsers` は行を写すだけで失敗せず、`areka-emo-compose` が確かめて表と報告を返し、記録は `areka-emo-present` の読み込みの入口が出す。今の作りのままでは足りない所と、本設計の答えは次のとおり。

| 今の作り | 困ること | 答え |
|---|---|---|
| `decode_elements` が番号の順に並べ替える | 読んだ順で先の `--name` を選べない | 並べ替える前の行を、`Element` と別の並び（`KeyframeBlock`）に写す |
| `Token::Brace` が行の番号と原文を捨てる | 行の身元と `image` の綴りが残らない | `lex_with_lines` が、行の番号と原文を別の並びで返す。`Token` の形は変えない |
| 畳み込みの記録がサーフェスごとに出る | 1 行の間違いが何件にもなる | 行を読む段はサーフェスへ広げる前に 1 度だけ走らせ、広げてから分かる間違いは行の番号で 1 件にまとめる |
| 先勝ち・追記の条件・行の数の上限を `fold_shell_with` が決める | 別の所で畳むと判定がずれる | 同じ走査の中から `KeyframeFold` を呼ぶ |
| スコープごとに面の表を組み直す | 同じ計算と同じ値が増える | 1 度だけ作り、`RegionMasks` と同じく `Arc` を全部の面の表に載せる |

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Text[surfaces txt] --> Lexer[lexer with lines]
    Lexer --> Decode[decode to Shell]
    Lexer --> Lines[keyframe_lines]
    Decode --> Reading
    Lines --> Table[KeyframeTable]
    Table --> Reading[KeyframeReading]
    Reading --> Fold[KeyframeFold]
    Decode --> FoldShell[fold_shell_with]
    FoldShell --> Fold
    Fold --> Result[ShellKeyframes]
    Fold --> Issues[KeyframeIssue list]
    Result --> World[EmoWorld]
    Issues --> Log[shell_target_issue_log]
    World --> Motion[downstream specs]
    Table --> ImageSpec[element-keyframe-image]
```

**選んだ形**: `research.md` の案 A（parsers が写し、compose が値にする）。

**主な決め**:
1. 参照を `Element`・`Animation` の欄にしない。どちらも直に組む所が 40 か所以上在るので、番号で引く別の表にする。
2. dola の型をそのまま値に使う。動かす側は `KeyframeRequest` を組むときに移し替えなくてよい。
3. 記録は `ShellIssue` に足さず、`KeyframeIssue` として返す。`ShellIssue` は parsers の型で、合成を解いた後の間違いを持てない。並びは `KeyframeIssue` の中で行の番号の順にし、`ShellIssue` とは混ぜない。
4. 合成を解いた列は表に持たず、参照を読むときに求める。表に持つと、合成が多いシェルで値の数が合成の数の 2 乗になる。
5. 循環の判定は、面の入れ子で使っている `nesting_scc::cycle_classes` を使う。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 新しい外部のクレートは無い |
| 時刻と形 | `dola`（ワークスペースの版） | CSS の形・時刻・回数・間・`fill-mode` の型 | `areka-emo-compose` の `[dependencies]` に `dola = { workspace = true }` を足す。`Cargo.lock` が変わるので、依存を足す 1 本だけの席を取る。`THIRD-PARTY-NOTICES.md` は変わらない見込みで、確かめていない |
| 記録 | `tracing` | 読み込みの警告 | 重さは全部 `warn` |

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/shell/
├── keyframe_options.rs          # オプションの並びを名前と値に分ける。element の行で新しいオプションの欄を見分ける
├── keyframe_options_tests.rs
├── keyframe_lines.rs            # KeyframeText とその中の型・ブレス 1 つの転記
└── keyframe_lines_tests.rs

crates/areka-emo-compose/src/keyframe/
├── mod.rs                       # 公開の口の再輸出だけ
├── number.rs                    # CSS の数・単位・時間・範囲・割合・回数
├── number_tests.rs
├── values.rs                    # KeyframeTarget・Length・KeyframeValue と値の読み手
├── values_tests.rs
├── play.rs                      # PlayOptions・変形の中心
├── play_tests.rs
├── definition.rs                # ブレス 1 つを KeyframeDef か合成か使えない定義にする
├── definition_tests.rs          # 行・点・形
├── definition_unusable_tests.rs # 使えない定義・後の行が勝つ・余った欄
├── table.rs                     # KeyframeTable・合成を解く・hop と swing
├── table_tests.rs
├── applied.rs                   # AppliedKeyframe・参照の行を 1 行ずつ読む・KeyframeReading
├── applied_tests.rs
├── fold.rs                      # サーフェスへの割り当て・固有名の重なり・ShellKeyframes
├── fold_tests.rs
├── issue.rs                     # KeyframeIssue・KeyframeFault・UnusableReason・文言
├── issue_tests.rs
└── keyframe_grammar_tests.rs    # 文法の例と 7 章の間違いを parse_all から通す（接続は mod.rs）

crates/areka-emo-present/src/
├── shell_target_issue_log.rs    # shell_target.rs から移す記録の関数 3 つと、log_keyframe_issues
└── shell_target_keyframe_tests.rs # 読み込みの入口で、記録の件数と「変えない」ことを見る
```

### 変えるファイル

- `crates/areka-parsers/src/shell/lexer.rs` — `is_brace_name` に、`keyframe.` で始まる名前を英字の大小を区別せずに足す（`Keyframe.hop1` も見出しに選び、記録できるようにする）。`lex_with_lines` を足し、`lex` はその 1 つ目の答えを返す。
- `crates/areka-parsers/src/shell/parse.rs` — `ShellText` に `keyframes: KeyframeText` を足し、ブレスごとに転記を呼ぶ。
- `crates/areka-parsers/src/shell/decode.rs` — element の番号と描画メソッドを見る条件を `image_element_number` として切り出し、`keyframe_lines.rs` と分け合う。読み方は変えない。
- `crates/areka-parsers/src/shell/element_options.rs` — `read_options` で、新しいオプションの欄に「使った」の印を付ける。
- `crates/areka-parsers/src/shell/cursor.rs` — 見出しが `keyframe.` で始まるブレスを外す。
- `crates/areka-parsers/src/shell/mod.rs` — `mod` と再輸出。
- `crates/areka-emo-compose/Cargo.toml`・`Cargo.lock` — `dola`。
- `crates/areka-emo-compose/src/lib.rs` — `pub mod keyframe;` と、冒頭の「制約」の依存の一覧。
- `crates/areka-emo-compose/src/fold.rs`（659 行） — 3 引数の `fold_shell_with` は残し、中身を `fold_shell_with_keyframes` に移す（今のテストの呼び出しは直さない）。`fold_plain_surface`・`fold_append` に `BlockRef` を渡す。
- `crates/areka-emo-compose/src/world.rs`（581 行） — `build_with_keyframes`・`set_keyframes`・`keyframes`。
- `crates/areka-emo-present/src/shell_target.rs`（992 行） — 先に `log_nest_issue`・`log_shape_issues`・`log_box_issue` を `shell_target_issue_log.rs` へ移して約 180 行空ける。その後 `KeyframeReading` を作る所・`ShellTarget` の欄・`build_world` で載せる所を足す。

文書（実装のときに直す。文書だけのウェーブの間は触らない）:

- `doc/COMPAT_ARCHITECTURE.md` §8 — 文法の置き場所・`surfaces.txt` で読む書き方・細部の決め・まだ動かないこと。
- `doc/keyframe-grammar.md` — `requirements.md` の「決めたこと」1〜9・12・14 のうち文法に無い物を 2・3・5・7 章へ。公開の文書なので、areka の内部の事情は書かない。
- `doc/ukadoc-coverage/ledger/assets.toml` の `animation*.name` の行 — 「読まない」の備考を書き直す。状態は `vocabulary-only`、担当は `keyframe-definition` とする（名前を使う命令は `seriko-script-triggers` が作るため）。担当の数は `roadmap-draft.md` にも反映する。
- `.kiro/steering/tech.md` の「dola を引く crate」、`.kiro/steering/structure.md` の `areka-emo-compose` の節。
- `.kiro/specs/element-keyframe-motion/brief.md` — 受けられない `target` と、短すぎる `infinite` の記録の申し送り。

## System Flows

### 読み込みの順

```mermaid
sequenceDiagram
    participant Entry as load_shell_target_with
    participant Parsers as parse_all
    participant Reading as KeyframeReading
    participant World as EmoWorld
    participant Fold as KeyframeFold
    Entry->>Parsers: text
    Parsers-->>Entry: shell and keyframes
    Entry->>Entry: resolve_digit_images
    Entry->>Reading: new keyframes and shell
    Reading-->>Entry: table and read rows
    Entry->>World: build_with_keyframes
    World->>Fold: apply per surface
    Fold-->>World: ShellKeyframes and issues
    World-->>Entry: world and issues
    Entry->>Entry: log issues once
```

- `KeyframeReading::new` は面の表を組む前に終わる。`element-keyframe-image` は、この直後に `reading.table().iter()` で `image` の値を集め、焼く一覧と読み分けに足せる。
- `resolve_digit_images` は element の欄を書き換えるだけで、行の数と順は変えない。`KeyframeBlock` の行と `Shell` の対応は保たれる。
- `load_shell_target_quiet` も同じ値を作り、記録だけを出さない。
- `EmoWorld::build` など今の入口は、`KeyframeReading` を受けない。その面の表の `keyframes()` は、`hop` と `swing` だけの表と空のサーフェスの表を返す。この既定の `Arc<ShellKeyframes>` は `static` の `LazyLock` で 1 度だけ作り、全部の面の表で分け合う。`KeyframeTable` の `hop` と `swing` の読みも 1 度だけになる（`read` は既定の表を写して始める）。

### 畳み込みへの差し込み

```rust
/// `fold_shell_with_keyframes(world, shell, records, None)` と同じ。
/// 本番の `world.rs` は下の関数を直に呼ぶので、呼び手はテストだけになる。
#[cfg(test)]
pub(crate) fn fold_shell_with(world: &mut World, shell: &Shell, records: Records);

pub(crate) fn fold_shell_with_keyframes(
    world: &mut World,
    shell: &Shell,
    records: Records,
    keyframes: Option<&mut KeyframeFold<'_>>,
);
```

`keyframes` には `KeyframeReading::fold` の答えを渡す。参照の行が 1 つも無いかは、`fold` だけが見る。`DefRef::Surface(index)`・`DefRef::Append(index)` の `index` から `BlockRef` を作り、`fold_plain_surface`・`fold_append` に渡す。

1. `fold_plain_surface`・`fold_append` で、`may_copy` が真を返した後に 1 度 `begin(block, elements)` を呼ぶ。上限を越えて捨てる見出しでは呼ばない。
2. 番号ごとに `apply(id, fresh)` を呼ぶ。`fresh(animation)` は「その番号がこのサーフェスにまだ無い」。既に在るサーフェスでは `!numbers.animations.contains(&animation)` を渡し、`add_lines` より**前**に呼ぶ。新しく作るサーフェスでは常に真を渡す。
3. `surface.append*` の対象が無い番号では呼ばない。

キーフレームの行は全部のブレスに在るとは限らないが、`begin` と `apply` は全部のブレスで呼ぶ。同じ番号の element が何行目かを数えるためである。手間は、面の表へ写す行の数に比例する。

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| lexer | parsers | 行の番号と原文を残す | 1.1, 1.2, 1.13, 3.9, 12.1 | なし | Service |
| keyframe_options | parsers | オプションを名前と値に分ける | 8.14, 8.15, 8.18, 8.20, 14.4 | element_options（P0） | Service |
| keyframe_lines | parsers | 行を写す | 1.1, 1.13, 1.15, 8.17, 9.1, 9.6, 10.1, 10.3, 10.6, 10.7 | lexer・decode（P0） | State |
| number | compose | 数・時間・割合を読む | 2.1〜2.11 | dola（P0） | Service |
| values | compose | `target` と点の値を読む | 3.1〜3.14 | number（P0） | Service, State |
| play | compose | 再生のオプションと変形の中心を読む | 8.3〜8.11 | number・dola（P0） | Service, State |
| definition | compose | ブレス 1 つを定義にする | 1.3〜1.12, 4.1〜4.14, 5.1〜5.3 | values・play（P0） | Service |
| table | compose | 名前で引き、合成を解く | 6.1〜6.8, 7.1〜7.7 | definition・nesting_scc（P0） | Service, State |
| applied | compose | 参照の行を 1 度だけ読む | 5.4, 5.5, 8.1〜8.19, 9.2, 9.6, 10.1〜10.4, 10.7, 12.6 | table（P0） | Service |
| fold | compose | サーフェスへ割り当てる | 8.13, 8.16, 9.1〜9.5, 10.5, 11.1〜11.7 | applied（P0）・`fold_shell_with`（P0） | Service, State |
| issue | compose | 記録の種類と文言 | 12.1〜12.4, 12.6 | なし | State |
| shell_target_issue_log | present | 記録を出す | 12.1, 12.3, 14.1 | issue（P0） | Service |

### areka-parsers

#### lexer

```rust
/// 閉じたブレス 1 つの、行の番号（1 始まり）と原文（前後の空白を除いた物）。
pub(crate) struct BraceLines<'a> {
    pub(crate) heading: (usize, &'a str),
    /// `Token::Brace` の `body` と同じ並び・同じ長さ。
    pub(crate) body: Vec<(usize, &'a str)>,
}

/// 2 つ目の答えは `Token::Brace` の登場順に 1 つずつ。
pub(crate) fn lex_with_lines(input: &str) -> (Vec<Token>, Vec<BraceLines<'_>>);
```

`Token` の形を変えないので、今の字句のテストは直さない。

#### keyframe_options

```rust
/// 名前つきのオプション 1 つ。値は、次の `--` で始まる欄の手前まで。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OptionWord {
    /// `--` を含む、書かれたままの綴り。
    pub name: String,
    pub values: Vec<String>,
}

/// 欄の並びをオプションに分ける。最初の `--` より前の欄は含めない。
pub(crate) fn option_words(fields: &[String]) -> Vec<OptionWord>;

/// element の行の座標より後ろの欄のうち、キーフレームのオプションに属する欄の範囲（登場順）。
pub(crate) fn element_keyframe_spans<S: AsRef<str>>(fields: &[S]) -> Vec<Range<usize>>;
```

`element_keyframe_spans` の決まり（名前の英字の大文字と小文字は区別しない）:

1. 行に `--name`・`--keyframe`・`--transform-origin` が 1 つも無ければ、空を返す。再生のオプションだけの行は、今までどおり「描画に映さない」の記録になる（要件 8.20、14.1）。
2. 1 つでも在れば、`--name`・`--keyframe`・`--transform-origin` と再生のオプション 6 つを、それぞれ次の `--` の手前まで範囲にする。
3. `--easing`・`--composition`・`--option`・`--target` は、最初の `--keyframe` より後ろに在るときだけ範囲にする。前に在れば知らないオプションとして今の記録に残る。
4. 正典の 3 つと、知らないオプションは範囲にしない。`--keyframe,A,--alpha,128,--delay,1s` の `--delay` は A の組に入る。

`read_options` はこの範囲の欄に「使った」の印を付け、転記は同じ範囲から `OptionWord` を作る。2 か所で決まりが分かれないように、範囲を求める関数は 1 つにする。

#### keyframe_lines

```rust
/// 記録で名指す行。`line` は読んだ文面の 1 始まりの番号で、行の身元になる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KeyframeRow {
    /// ブレスの見出し（`heading_text` と同じく 64 字で切る）。
    pub heading: Arc<str>,
    pub line: usize,
    /// 行の原文（前後の空白だけを除く）。
    pub text: Arc<str>,
}

/// 見出しが `keyframe.` で始まる（英字の大小は問わない）か、`keyframe` だけのブレス 1 つ。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeBrace {
    pub head: Arc<KeyframeRow>,
    pub rows: Vec<Arc<KeyframeRow>>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ElementKeyframeRow {
    pub number: u32,
    /// このブレスの中の、同じ番号の画像の element の行の何行目か（0 始まり）。
    pub nth: u32,
    pub method: String,
    pub words: Vec<OptionWord>,
    pub row: Arc<KeyframeRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AnimationKeyframeRow {
    pub animation: u32,
    pub kind: AnimationRowKind,
    pub row: Arc<KeyframeRow>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AnimationRowKind { Name(String), Keyframe(Vec<OptionWord>) }

/// `surface*` か `surface.append*` のブレス 1 つの、キーフレームに関わる行（書いた順）。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyframeBlock {
    pub elements: Vec<ElementKeyframeRow>,
    /// `keyframe,名前…` の行。
    pub own: Vec<(Vec<OptionWord>, Arc<KeyframeRow>)>,
    pub animations: Vec<AnimationKeyframeRow>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyframeText {
    pub braces: Vec<KeyframeBrace>,
    /// 鍵は `Shell.surfaces` の位置。関わる行の無いブレスは載せない。
    pub surfaces: BTreeMap<usize, KeyframeBlock>,
    /// 鍵は `Shell.appends` の位置。
    pub appends: BTreeMap<usize, KeyframeBlock>,
    /// バルーンを置く element の行のうち、キーフレームのオプションが在る物。
    pub balloon_rows: Vec<Arc<KeyframeRow>>,
    /// 頭が `keyframe` か `animation<番号>.keyframe` と、英字の大小だけ違う行。
    pub miscased_rows: Vec<Arc<KeyframeRow>>,
}
```

- `parse_all` は `decode_token` の前後で `shell.surfaces.len()`・`shell.appends.len()` を比べ、増えた方の最後の位置を鍵にする。番号が 1 つも読めない見出しのブレスは今の `UnreadableNumber` が記録するので、ここでも写さない。
- サーフェスの行と `animation*.keyframe` の行は、頭の `keyframe` を `OptionWord { name: "--keyframe", … }` に直して写す。読む側は 3 か所を同じ形で受け取る。
- `nth` は、キーフレームのオプションが無い行も、描けない語（`blend-*` など）の行も数える。描く側と同じ数え方にするためである。描画メソッドが画像の語でない行と、番号が読めない行は `Element` にならないので数えない。
- `animation*` の番号が読めない行は `decode_animations` が既に記録しているので、写さない。
- `own` に入れるのは、最初の欄が `keyframe` と完全に一致する行。英字の大小だけが違う行（`Keyframe,…`・`animation10.Keyframe,…`・`Animation10.keyframe,…`）は `miscased_rows` に入れる。`animation*.Name` は写さない（要件 14.2）。`animation*.name`・`animation*.keyframe` では `saw_modern` を呼ばない（要件 10.6）。

### areka-emo-compose: 値の読み手

`number`・`values`・`play` は、区切った後の文字を受け、`KeyframeRow` を知らない。`keyframe-script-control` は `--time=400ms` を `OptionWord { name: "--time", values: ["400ms"] }` にして渡す。`"--transform-origin=50% 100%"` は、台本の側が空白で 2 つに分けて渡す。

#### number

```rust
/// 読めない値。理由は記録で行ごと示すので持たない。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Unreadable;

pub fn read_time(text: &str) -> Result<TimeSpan, Unreadable>;        // 負は Unreadable
pub fn read_delay(text: &str) -> Result<TimeDelta, Unreadable>;      // 負を受ける
pub fn read_iteration_delay(text: &str) -> Result<IterationDelay, Unreadable>;
pub fn read_rate(text: &str) -> Result<TimeScale, Unreadable>;       // 0 以下は Unreadable
pub fn read_iteration_count(text: &str) -> Result<IterationCount, Unreadable>;
pub fn read_fill_mode(text: &str) -> Result<FillMode, Unreadable>;
pub fn read_easing(text: &str) -> Result<CssEasing, Unreadable>;     // CssEasing の FromStr に渡すだけ
```

- **数の字句**: 頭から `[+-]? (数字+ (. 数字+)? | . 数字+) ([eE] [+-]? 数字+)?` を ASCII だけで切り出す。単位は、その直後に続く ASCII の英字の並びか、`%` 1 つ。その後ろに残った字は呼び手が見る（範囲のほかは、残りが在れば読めない）。`2s-6s` は、数 `2`・単位 `s`・残り `-6s` になる。`e` の後ろに数字が無ければ指数ではない（`1em`）。`1.`・`inf`・全角の数字は読めない。
- **10 の累乗の掛け算は字句の段で行う**: 値を求めるときに指数を足した文字を 1 度だけ `f64` にする（`%` は −2、ミリ秒を秒にするときは −3）。読んでから 100 で割ると `33.3%` と `0.333` が違う数になる。2026-12-23 に `f64` で確かめた。書かれた指数か、足した後の指数が `i32` に収まらなければ `Unreadable`（`1e99999999999999999999` など）。
- 有限でない数は `Unreadable`。時刻の型に収まらない時間は dola の `TimeRangeError` を `Unreadable` にする。100 ナノ秒より細かい端数は dola の型の決まりで丸まる。
- **範囲**: 数と単位を頭から 1 つ読み、残りが空なら `Fixed`、`-` で始まれば後ろも 1 つ読んで `Range`。前だけに単位が在れば読めない。どちらかが負か、最小が最大より大きければ読めない。`-` の前後の空白は受けない。
- **間の 0**: 定義に書かないときの値は `IterationDelay::None`。`0` と `0-0` も `None` にして、同じ「間が無い」を 1 つの値にする。当てる側に `0` と書けば `PlayOptions::iteration_delay` は `Some(IterationDelay::None)` で、書かれていない `None` とは見分けられる。
- **回数**: `infinite`（大小を区別しない）か、`+` を付けてもよい数字だけの並びで、`u32` に収まる 1 以上の数。`3.0` と `1e1` は CSS の整数ではないので読めない。

#### values

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axes { Both, X, Y }

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum KeyframeTarget {
    Translate(Axes), Scaling(Axes), Alpha, Rotate, Skew(Axes), Clipping, Image,
}

/// `Ratio` は相手の幅か高さに対する割合で、`Length::value` は 1 が全部。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LengthUnit { Px, Em, Ratio }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Length { pub value: f64, pub unit: LengthUnit }

/// 点の値。`Default` のほかの種類は `KeyframeTarget` で 1 つに決まる。
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq)]
pub enum KeyframeValue {
    /// 当てていないときの値。
    Default,
    Length(Length), LengthPair([Length; 2]),
    Ratio(f64), RatioPair([f64; 2]),
    Degrees(f64), DegreesPair([f64; 2]),
    /// 左・上・右・下。
    Edges([Length; 4]),
    /// 書かれた綴りのまま。
    Image(String),
}

pub enum TargetFault { NotYetUsable, Unknown }

/// `fields` は `target` の後ろの欄の全部。2 つ目の答えは使わなかった欄が在るか。
pub fn read_target(fields: &[&str]) -> Result<(KeyframeTarget, bool), TargetFault>;
pub fn read_value(target: &KeyframeTarget, text: &str) -> Result<KeyframeValue, Unreadable>;
pub fn read_length(text: &str, em: bool) -> Result<Length, Unreadable>;
```

| `target` | 値の種類 | 受ける単位 |
|---|---|---|
| `translate`／`-x`・`-y` | `LengthPair`／`Length` | 無し（px）・`px`・`em`・`%` |
| `scaling`／`-x`・`-y` | `RatioPair`／`Ratio` | 無し・`%` |
| `alpha` | `Ratio` | 無し（1 を超えたら読めない）・`%` |
| `rotate`、`skew`／`-x`・`-y` | `Degrees`、`DegreesPair`／`Degrees` | `deg`。0 だけは無しでもよい |
| `clipping` | `Edges` | 無し（px）・`px`・`%` |
| `image` | `Image` | 綴りのまま。空は読めない |

- 2 つの値は ASCII の空白で分ける。2 つ目が無ければ、`translate` と `skew` は 0、`scaling` は 1 つ目と同じ。個数が合わなければ読めない。
- `default` は大小を区別せず、全部の `target` で先に見る。
- `puppet-keyframe-param` は `KeyframeTarget` に種類を足し、`read_target` で 2 つ目の欄を読めばよい。`fields` に全部の欄を渡すのはこのためである。

#### play

```rust
/// 当てる側の再生のオプション。`None` は書かれていない。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayOptions {
    pub time: Option<TimeSpan>,
    pub rate: Option<TimeScale>,
    pub delay: Option<TimeDelta>,
    pub iteration_count: Option<IterationCount>,
    pub iteration_delay: Option<IterationDelay>,
    pub fill_mode: Option<FillMode>,
}

/// 並びの中の再生のオプションだけを読む。間違いは、行を付けずに理由だけを返す。
pub fn read_play_options(words: &[OptionWord]) -> (PlayOptions, Vec<KeyframeFault>);

/// 値が 2 つに足りないか読めなければ `Unreadable`。3 つ目からの欄は呼び手が記録する。
pub fn read_transform_origin(values: &[String]) -> Result<[Length; 2], Unreadable>;
```

同じオプションが 2 つ在れば、読めるかどうかに関わらず後の物を使い、前の物を記録する。後の物が読めなければ「書かれていない」になる。定義の行の決まり（要件 1.8・1.10）と同じである。

### areka-emo-compose: 定義と表

#### definition

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Composition { Add, Replace }

#[derive(Clone, Debug, PartialEq)]
pub struct KeyframePoint {
    /// 0〜1。
    pub offset: f64,
    pub value: KeyframeValue,
    /// この点から次の点までの形。`None` は形を使わない点（`100%` の点と `image`）。
    pub easing: Option<CssEasing>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeDef {
    pub name: Arc<str>,
    pub target: KeyframeTarget,
    pub composition: Composition,
    pub time: TimeSpan,
    pub rate: TimeScale,
    pub delay: TimeDelta,
    pub iteration_count: IterationCount,
    pub iteration_delay: IterationDelay,
    pub fill_mode: FillMode,
    pub shared: bool,
    /// 時刻の昇順。最初は 0、最後は 1。同じ時刻は無い。
    pub points: Vec<KeyframePoint>,
}
```

ブレス 1 つを読む手順:

1. 行の原文を最初のカンマで「頭」と「残り」に分ける。欄の前後の空白は除く。頭は大小を区別しない。
2. `keyframe` の行が 1 つでも在るかを先に見る。在れば合成とし、`keyframe` のほかの行は、頭を知っているか・重なっているかを見ずに、1 行に 1 件 `LineInComposite` だけを記録する。`keyframe` の行の名前を書いた順に並べて返し、読み終える。空の名前は `EmptyNameField`。
3. 合成でなければ、全部の行を頭で分ける。`frame` は書いた順の列に、ほかの知っている頭は最後の行だけを残し、前の行に `RepeatedLine` を記録する。知らない頭は `UnknownLine`。頭が `%` の付いた数なら、代わりに `PointWithoutHead` にして、`frame,` が抜けていることを示す。
4. `target` を読む。無いか知らなければ使えない定義。`offset-distance`・`offset-distance-rotate` なら `NotYetUsable` を 1 件だけ記録して終える。`offset-path` の行には別の記録を出さない。ほかの `target` に在る `offset-path` は `UnknownLine` にする。
5. ほかの行を読む。読めなければ `UnreadableLine` を記録して「書かないとき」の値を使う。`time` の行そのものが無いときだけ `TimeMissing` を、見出しの行に付けて記録する。
6. `easing` と `composition` は `target` の後に決める。`image`・`clipping` の `composition,add` は `CompositionUnused`、`image` の `easing` は `EasingUnused`。`image`・`clipping` の `composition` は書かれていなくても `Replace` にする。
7. 点を読む。`image` は `frame,時刻,残り全部`、ほかは `frame,時刻,値[,残り全部が形]`。時刻は `%` の付いた 0〜1 の割合だけ。点が読めないときは形を見ない。
8. 点を時刻で安定して並べ、同じ時刻は後の行を残して前の行に `PointRepeated` を記録する。−0 は 0 に直してから比べる。
9. 使える点が 1 つも無ければ使えない定義。在れば、`0%` と `100%` に無い点を `Default` で足す。
10. 形を決める。`100%` の点と `image` は `None`。ほかは点の形、`easing` の行、`ease` の順。点の形が読めなければ、その区間は `easing` の行を見ずに `ease` にする。`100%` の点の形は読まず、記録しない。
11. `option,shared` は、回数が `Infinite` のときだけ `shared` にする。

余った欄は `ExtraFields` を記録し、前の欄は使う。残りを丸ごと読む値（`easing`・点の形・`image`）には当てない。使えない定義と決まった後は、`target` に頼る点の行を個別に記録しない。

#### table

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyframeOrigin { Builtin, Shell }

#[derive(Clone, Debug, PartialEq)]
pub enum KeyframeBody {
    Motion(Arc<KeyframeDef>),
    /// 無い名前と使えない名前を除いた並び。中身は `expand` で求める。
    Composite(Vec<Arc<str>>),
    Unusable(UnusableReason),
}

#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeEntry { pub origin: KeyframeOrigin, pub body: KeyframeBody }

/// 定義の表。`default()` は `hop` と `swing` だけ。
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeTable { /* BTreeMap<Arc<str>, KeyframeEntry> */ }

/// 名前の並びを解いた結果。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Expansion {
    /// 当てる順。同じ定義は最後の 1 つだけ。
    pub defs: Vec<Arc<KeyframeDef>>,
    pub missing: Vec<String>,
    pub unusable: Vec<String>,
    /// 後にも出てくるので使わなかった名前（書かれた名前か、合成の中の名前）。
    pub repeated: Vec<String>,
}

impl KeyframeTable {
    /// `braces` は読んだ順。`surfaces.txt` のほかの文面から作った物でもよい。
    pub fn read(braces: &[KeyframeBrace]) -> (KeyframeTable, Vec<KeyframeIssue>);
    /// `None` は無い名前。使えない定義は `Unusable` で返る。
    pub fn get(&self, name: &str) -> Option<&KeyframeEntry>;
    pub fn iter(&self) -> impl Iterator<Item = (&str, &KeyframeEntry)>;
    /// 台本からも呼ぶ。1 回で見る名前は、`names` と合成の行の名前の合計を越えないので、上限は無い。
    pub fn expand<S: AsRef<str>>(&self, names: &[S]) -> Expansion;
    /// 見る名前が `limit` を越えたら、途中で止めて `None`。`Some` の 2 つ目は見た名前の数。
    pub(crate) fn expand_within(&self, names: &[String], limit: usize) -> Option<(Expansion, usize)>;
}
```

表を作る手順:

1. `hop` と `swing` の文字列（文法の 2 章と同じ）を定数で持ち、`parse_all` を通して同じ読み手で読む。
2. シェルのブレスを見出しで確かめる。名前は見出しの行の原文の `keyframe.` より後ろ。空・カンマを含む・`--` で始まる・`keyframe.` の部分が小文字でない・`.名前` が無い見出しは、定義にせず記録する。
3. 同じ名前は最後のブレスだけを読む。前のブレスの見出しの行に `Replaced` を 1 件記録し、中身は読まない。
4. シェルの定義で `hop`・`swing` を置き換える。使えない定義でも置き換え、記録は使えない理由だけにする。
5. 使える合成を求める。使える `Motion` から、その名前を含む合成へ逆向きにたどり、届いた合成だけが使える。届かない合成は `Unusable(NoUsableNames)`。
6. 合成の名前から番号の図を作り、`cycle_classes` に渡す。`closes` が真の名前が「自分に戻る名前」である。`keyframe` の行 1 つにつき 1 件、戻る名前を並べた `CompositeCycle` を記録する。循環する合成が 2 つ在れば、それぞれの行に 1 件ずつ出る。見始めた名前で件数は変わらない。
7. 循環でない名前のうち、無い物と使えない物を行ごとに `MissingName`・`UnusableName` で記録し、並びから除く。循環する名前は並びに残す。

**合成を解く手順（`expand`）**: 再帰を使わず、後ろの名前から見る。

```
stack ← [ (名前なし, names, 位置 = names の長さ) ]
while stack の一番上が在る:
    位置が 0 なら取り出し、合成なら「済み」にして続ける
    位置を 1 つ減らし、その名前 n を見る
        無い・使えない           → missing / unusable へ
        Motion、初めて           → 出す
        Motion、もう出した        → repeated へ
        合成、まだ見ていない      → 「途中」にして stack に積む
        合成、途中（戻る所）      → 飛ばす
        合成、済み               → repeated へ
出した列を逆順にして返す
```

- 名前 n を見るたびに 1 と数える。`expand` は `expand_within` を上限なしで呼ぶ。
- 手間は、たどれる合成の行の名前の数に比例し、倍々に増えない。`defs` の長さは定義の数を越えない。
- 答えは「1 つずつ全部並べてから、同じ定義は最後の 1 つを残す」のと同じになる。設計の段で 6 万個の小さな図を作り、Python で書いた 2 つの手順の答えが全部一致した。Rust の実装では確かめていない。
- 合成の中の無い名前は表を作るときに除かれるので、`missing`・`unusable` に載るのは `names` に直に書かれた名前だけになる。

### areka-emo-compose: 参照と畳み込み

#### applied

```rust
/// 参照 1 つ分。`option,shared` の定義では `options` は必ず空。
#[derive(Clone, Debug, PartialEq)]
pub struct AppliedKeyframe {
    def: Arc<KeyframeDef>,
    options: PlayOptions,
}

impl AppliedKeyframe {
    /// `def.shared` なら `options` を捨てる。
    pub fn new(def: Arc<KeyframeDef>, options: &PlayOptions) -> Self;
    pub fn def(&self) -> &Arc<KeyframeDef>;
    pub fn options(&self) -> &PlayOptions;
}

/// 相手 1 つに当てる物。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TargetKeyframes {
    /// 当てる順。同じ定義は 1 つだけ。
    pub applied: Vec<AppliedKeyframe>,
    /// 書かれていなければ `None`。
    pub transform_origin: Option<[Length; 2]>,
}

/// 面の表を組む前に済む読み取りの全部。
pub struct KeyframeReading {
    table: Arc<KeyframeTable>,
    /// 鍵は `Shell.surfaces`・`Shell.appends` の位置。
    surfaces: BTreeMap<usize, ReadBlock>,
    appends: BTreeMap<usize, ReadBlock>,
    /// 上限に向けて使った数。
    expanded: usize,
    issues: Vec<KeyframeIssue>,
}

/// ブレス 1 つの、読み終えた行（element・サーフェス自身・アニメーション）。
pub(crate) struct ReadBlock { /* 中身は「ブレスごとの決まり」 */ }

impl KeyframeReading {
    pub fn new(text: &KeyframeText, shell: &Shell) -> KeyframeReading;
    pub fn table(&self) -> &KeyframeTable;
    /// `KeyframeFold` を作る唯一の口。`surfaces` と `appends` の両方が空なら `None`。
    pub(crate) fn fold(&self) -> Option<KeyframeFold<'_>>;
    /// 表・割り当てた結果・記録を 1 つにまとめる。`folded` が `None` でも、定義の記録は返る。
    pub(crate) fn finish(self, folded: Option<Folded>) -> (ShellKeyframes, Vec<KeyframeIssue>);
}
```

1 行を読む手順（3 か所で同じ）:

1. `OptionWord` を頭から見る。`--name`（element の行だけ）・`--transform-origin` は行に 1 つで、2 つ以上なら最後を使い、前を `RepeatedOption` で記録する。
2. `--keyframe` で組を始める。空の名前は除いて `EmptyNameField` を記録し、名前が 1 つも残らなければ `NamelessKeyframe` を記録して、次の `--keyframe` までの再生のオプションも捨てる。
3. 最初の `--keyframe` より前の再生のオプションは `OptionBeforeKeyframe`。組の中の `--easing`・`--composition`・`--option`・`--target` は `OptionNotOverridable`。それ以外の知らない名前は `UnknownOption`（サーフェスとアニメーションの行だけに届く）。`--name` もこの 2 か所では `UnknownOption` になる。
4. 固有名は最初の値。空なら `EmptyElementName`、`balloon` と完全に一致すれば `ReservedName` を記録し、固有名を付けない。
5. 組ごとに `expand_within` を、上限の残りを渡して呼び（下の「参照を解く量の上限」）、`missing`・`unusable`・`repeated` を行に付けて記録する。
6. 組に再生のオプションが在り、解いた列に `shared` の定義が在れば、その名前を並べた `SharedPlayOptions` を 1 件記録する。

ブレスごとの決まり:

- element: `is_implemented_name(method)` が偽の行は読まずに飛ばし、記録もしない（要件 8.19。今の「描けない」の記録だけが残る）。
- `balloon_rows` は 1 行に 1 件 `OnBalloon`、`miscased_rows` は 1 行に 1 件 `RowNotLowercase`。どちらも参照にしない。
- animation: `Shell` の同じブレスの同じ番号に pattern が 1 つも無ければ、`keyframe` の行に `NoPattern` を記録して使わず、`name` の行は記録なしで捨てる。`name` は、空でない最後の行を使う。`name` の行の余った欄も記録しない（要件 14.2）。
- 同じブレスの同じ番号の `keyframe` の行は、書いた順に 1 つの `TargetKeyframes` にまとめる。
- サーフェス自身の行は、ブレスをまたぐので読んだ組のまま持ち、`fold` でまとめる。

**行をまとめる手順（`merge_rows`）**: 全部の行の組を書いた順につなぎ、後ろから見て、同じ名前の定義は最初に会った物だけを残す。残らなかった定義の名前と、使わなかった `--transform-origin` を、書かれていた行ごとに返す。オプションは残った方の組の物を使う。

**参照を解く量の上限**: `const MAX_EXPANDED_NAMES: usize = 1 << 18;`（262,144）。シェル 1 つの合計で、次の 2 つを足して数える。値の数でなく見た名前を数えるのは、重なりの記録（`repeated`）と手間も抑えるため。

| 数える物 | 越えたとき |
|---|---|
| 行を読む段: 全部の組で `expand_within` が見た名前（合成の中の名前と、重なって使わなかった名前を含む） | その行の組を全部使わず、行に `TooManyApplied` を 1 件記録する。その行の名前の記録（`MissingName` など）は出さない。固有名と変形の中心は残す |
| 割り当てた後: サーフェス自身のブレスの列 1 種類ごとに、`merge_rows` がつなぐ定義（一番小さいサーフェスの番号の順に数える） | その列のサーフェスの、サーフェス自身の参照を空にし、変形の中心は残す。列の中の `keyframe` の行ごとに `TooManyApplied` を足す |

越えた分は合計に足さない。後の行や列は、残りに収まれば使う。`KeyframeReading` は、使った数を `expanded: usize` に持って `KeyframeFold` へ渡す。

#### fold

```rust
/// `PathStep::Element` と同じ数え方。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElementKey { pub number: u32, pub nth: u32 }

#[derive(Clone, Debug, PartialEq)]
pub struct ElementKeyframes { pub name: Option<Arc<str>>, pub target: Arc<TargetKeyframes> }

/// アニメーションの番号ごとの、pattern の外の事実。
#[derive(Clone, Debug, PartialEq)]
pub struct AnimationKeyframes { pub name: Option<Arc<str>>, pub target: Arc<TargetKeyframes> }

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SurfaceKeyframes {
    /// サーフェス自身。
    pub own: Option<Arc<TargetKeyframes>>,
    pub elements: BTreeMap<ElementKey, ElementKeyframes>,
    pub animations: BTreeMap<u32, AnimationKeyframes>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NamedTarget { Element(ElementKey), Animation(u32) }

impl SurfaceKeyframes {
    /// element が在ればそれだけ。無ければ、その名前のアニメーションを番号の小さい順に全部。
    pub fn named(&self, name: &str) -> impl Iterator<Item = NamedTarget> + '_;
}

/// 1 つのシェルのキーフレームの全部。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ShellKeyframes {
    table: Arc<KeyframeTable>,
    surfaces: BTreeMap<u32, SurfaceKeyframes>,
}

impl ShellKeyframes {
    pub fn table(&self) -> &KeyframeTable;
    /// 何も書かれていないサーフェスは `None`。
    pub fn surface(&self, id: u32) -> Option<&SurfaceKeyframes>;
    pub fn surfaces(&self) -> impl Iterator<Item = (u32, &SurfaceKeyframes)>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum BlockRef { Surface(usize), Append(usize) }

pub(crate) struct KeyframeFold<'a> {
    reading: &'a KeyframeReading,
    /// `begin` で替わる: 今のブレス・番号ごとの element の行の数・このブレスで見たサーフェス。
    block: Option<BlockRef>,
    block_counts: HashMap<u32, u32>,
    seen: HashSet<u32>,
    surfaces: BTreeMap<u32, SurfaceState>,
    /// 鍵は（行の番号, 間違いの種類）。
    merged: BTreeMap<(usize, MergedKind), MergedIssue>,
}

/// 割り当てた結果（借用を持たない）。
pub(crate) struct Folded {
    surfaces: BTreeMap<u32, SurfaceKeyframes>,
    issues: Vec<KeyframeIssue>,
}

impl KeyframeFold<'_> {
    pub(crate) fn begin(&mut self, block: BlockRef, elements: &[Element]);
    pub(crate) fn apply(&mut self, id: u32, fresh: impl Fn(u32) -> bool);
    pub(crate) fn into_folded(self) -> Folded;
}

impl EmoWorld {
    /// `emit_records` は面の表を組む今の記録を出すかだけを決める。キーフレームの記録は必ず返す。
    pub fn build_with_keyframes(
        shell: &Shell,
        images: &BTreeMap<u32, String>,
        reading: KeyframeReading,
        emit_records: bool,
    ) -> (EmoWorld, Vec<KeyframeIssue>);
    pub fn set_keyframes(&mut self, keyframes: Arc<ShellKeyframes>);
    pub fn keyframes(&self) -> &Arc<ShellKeyframes>;
}
```

`build_with_keyframes` は `reading.fold()` → `fold_shell_with_keyframes` → `into_folded` → `reading.finish(folded)` の順に呼ぶ。`SurfaceState` が持つ途中の値は、element の番号ごとの行の数・固有名を採った行（名前 → 行の番号）・サーフェス自身の行を持つブレスの列・でき上がった element とアニメーションの表である。

- **`begin`**: ブレスの中の element の番号ごとの行の数を数える。このブレスで見たサーフェスの番号の集まりを空にする。
- **`apply(id, fresh)`** は次の順に進む。
  1. ブレスの element の行を書いた順に見る。鍵は `ElementKey { number, nth: そのサーフェスの今までの行の数 + 行の nth }`。面の表は番号で安定して並べ替えるので、この鍵は並べた後の位置と一致する。
  2. 固有名は、まだ採られていなければ採る。採った行の番号が同じなら（`surface0,0` のように同じ番号が 2 度在る見出し）、名前を付けず記録もしない。違う行が採っていれば、名前を付けず `NameTaken` をまとめに足す。
  3. 固有名も参照も変形の中心も残らない element は表に載せない。
  4. このブレスでこの番号を初めて見たときだけ、サーフェス自身の行を持つブレスとして列に足す。
  5. `fresh(番号)` が真のアニメーションだけを表に足す。偽なら捨て、記録しない（今の先勝ちの警告が出る）。
  6. element の番号ごとの行の数を足す。
- **`into_folded`**: サーフェス自身は、ブレスの列が同じサーフェスをまとめて、上限を見てから 1 度だけ `merge_rows` にかけ、`Arc` を分け合う。element の固有名と同じ名前のアニメーションが在れば、アニメーションの `name` の行に `NameSharedWithAnimation` を足す。アニメーションの名前は消さない。

**1 行 1 件のまとめ**: 広げてから分かる間違いは、鍵を（行の番号・間違いの種類）にした表に、名前の集まり・一番小さいサーフェスの番号・サーフェスの数を足していく。`into_folded` で 1 件の `KeyframeIssue` にする。同じ行がサーフェスによって違う名前で負けても、全部の名前が 1 件に載る。

`KeyframeReading::finish` は、`KeyframeReading` と `Folded` の記録を合わせる。行を読む段で出た `AppliedTwice`・`OriginOverridden`・`TooManyApplied` と、割り当てた後に同じ行で出た同じ種類は 1 件にする。名前は同じ物を 1 つにして合わせ、`surfaces` は `None` にする（行だけで分かる間違いは、サーフェスを絞らずに直せるため）。割り当てた後にだけ出た記録は `Some` のまま残す。最後に、行の番号で安定して並べる。同じ行の中は、読んだ順のままにする。

#### issue

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct KeyframeIssue {
    pub row: Arc<KeyframeRow>,
    pub fault: KeyframeFault,
    /// サーフェスへ割り当ててから分かった間違いだけが持つ。
    pub surfaces: Option<IssueSurfaces>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct IssueSurfaces { pub first: u32, pub count: u32 }

impl KeyframeIssue {
    /// `file` は読んだファイルの名前。
    pub fn message_in(&self, file: &str) -> String;
}
```

```rust
/// 定義が使えない理由。`KeyframeBody::Unusable` も同じ型を使う。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnusableReason { NoTarget, UnknownTarget, NotYetUsable, NoPoints, NoUsableNames }

/// `Vec<String>` は、1 行の同じ種類の名前をまとめた物。`String` は、オプションか固有名 1 つ。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum KeyframeFault {
    // ブレスと定義
    EmptyName, NameHasComma, NameStartsWithDashes, HeadingNotLowercase, HeadingWithoutName,
    Replaced, Unusable(UnusableReason), TimeMissing,
    // 定義の行
    UnknownLine, RepeatedLine, ExtraFields, LineInComposite,
    /// 代わりに使う「書かないとき」の値の綴り（`ease`・`100%` など）。`option` の行は `None`。
    UnreadableLine { fallback: Option<&'static str> },
    CompositionUnused, EasingUnused, SharedNotInfinite,
    PointUnreadable, PointWithoutHead, PointRepeated, PointEasingUnreadable,
    // 名前
    CompositeCycle(Vec<String>), MissingName(Vec<String>), UnusableName(Vec<String>),
    EmptyNameField,
    // 参照の行のオプション
    OptionUnreadable(String), RepeatedOption(String), UnknownOption(String),
    OptionBeforeKeyframe(String), OptionNotOverridable(String), NamelessKeyframe,
    EmptyElementName, ReservedName, SharedPlayOptions(Vec<String>), OnBalloon, NoPattern,
    /// 頭の `keyframe` か `animation*.keyframe` に大文字が在る。
    RowNotLowercase,
    // 相手の中の重なりと上限
    TooManyApplied, AppliedTwice(Vec<String>), OriginOverridden, NameTaken(String),
    NameSharedWithAnimation(String),
}

/// 割り当てた後にも出る 5 種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MergedKind { AppliedTwice, OriginOverridden, NameTaken, NameSharedWithAnimation, TooManyApplied }
```

文言の形: `shell: {file} の {line} 行目（ブレス `{heading}`）の `{text}` は{理由}ので{どうしたか}`。`surfaces` が在れば、後ろに `（サーフェス {first} ほか {count - 1} 個）` を付ける。1 個なら `（サーフェス {first}）`。

| 種類（`KeyframeFault`） | 付ける行 | 使わない物 | 要件 |
|---|---|---|---|
| `EmptyName`・`NameHasComma`・`NameStartsWithDashes` | 見出し | ブレス | 1.11 |
| `HeadingNotLowercase`・`HeadingWithoutName` | 見出し | ブレス。`keyframe.名前` と小文字で書くことを示す | 1.13, 1.15 |
| `RowNotLowercase` | その行 | 行。小文字で書くことを示す | 9.6, 10.7 |
| `Replaced` | 前の見出し | 前のブレス | 7.2 |
| `Unusable(UnusableReason)` | 見出し | 定義。`NotYetUsable` は「まだ使えない」と書く | 3.12, 3.13, 4.14, 6.7 |
| `UnknownLine`・`UnreadableLine`・`RepeatedLine` | その行 | 行。`UnreadableLine` は代わりの値も書く | 1.8, 1.9, 1.10, 4.10, 5.3 |
| `ExtraFields` | その行 | 余った欄 | 1.12 |
| `TimeMissing` | 見出し | なし。長さは 0 | 1.5 |
| `CompositionUnused`・`EasingUnused` | その行 | 行 | 3.14, 4.12 |
| `SharedNotInfinite` | その行 | 行 | 5.2 |
| `PointUnreadable`・`PointWithoutHead`・`PointRepeated` | その行 | 点 | 3.4, 3.11, 4.2, 4.4, 4.13 |
| `PointEasingUnreadable` | その行 | 形 | 4.9 |
| `LineInComposite` | その行 | 行 | 6.2 |
| `CompositeCycle(名前)` | `keyframe` の行 | 戻る名前 | 6.4 |
| `MissingName(名前)`・`UnusableName(名前)`・`EmptyNameField` | 参照か合成の行 | 名前 | 6.5, 7.7 |
| `OptionUnreadable(名前)`・`RepeatedOption(名前)`・`UnknownOption(名前)` | その行 | オプション | 8.7, 8.8, 8.11, 8.18 |
| `OptionBeforeKeyframe(名前)`・`OptionNotOverridable(名前)`・`NamelessKeyframe` | その行 | オプションか組 | 8.9, 8.10, 8.12 |
| `EmptyElementName`・`ReservedName` | その行 | 固有名 | 8.12, 11.6 |
| `AppliedTwice(名前)`・`OriginOverridden` | 負けた行 | 前の参照か変形の中心 | 8.13, 9.3, 10.2 |
| `TooManyApplied` | その行 | 参照の全部。固有名と変形の中心は使う | 12.6 |
| `SharedPlayOptions(名前)` | その行 | その定義に効くオプション | 5.4 |
| `OnBalloon` | その行 | キーフレームのオプションの全部 | 8.17 |
| `NoPattern` | その行 | 参照 | 10.4 |
| `NameTaken`・`NameSharedWithAnimation` | 後の行か、アニメーションの `name` の行 | 固有名か、キーフレームの相手としての名前 | 11.1, 11.3 |

オプションの名前を持つ種類は、オプションごとに 1 件とする。

### areka-emo-present

`load_shell_target_with` は、`resolve_digit_images` の後に `KeyframeReading::new(&keyframes, &shell)` を作り、`build_core` に渡す。`build_core` は `build_with_keyframes` で面の表を組み、`world.keyframes().clone()` と記録の列を `ShellTarget` に持つ。

```rust
impl ShellTarget {
    /// このシェルのキーフレーム（組む面の表すべてが同じ実体を分け合う）。
    pub fn keyframes(&self) -> &Arc<ShellKeyframes>;
}
```

- `build_world` は `set_region_masks` と同じ所で `set_keyframes` を呼ぶ。2 度目からの面の表では畳み直さない。
- 記録は `records.emits()` のときだけ、`ShellIssue` の次に `log_keyframe_issues` が全部 `warn!` で出す。
- テスト用の `build_shell_target`・`build_shell_target_with_boxes` は、空の `KeyframeText` から作った `KeyframeReading` を渡す。

## 動かす側への渡し方

| 相手 | 渡す物 |
|---|---|
| `element-keyframe-motion` | `EmoWorld::keyframes().surface(id)`。element は `ElementKey`＝`PathStep::Element { number, nth }`、アニメーションは番号、サーフェス自身は `own`。部品として置かれたサーフェスも、その番号で同じ値を引く |
| `element-keyframe-image` | 面の表を組む前の `KeyframeReading::table().iter()` から `KeyframeValue::Image` を集める。読み分けの結果は、綴りを鍵にした自分の表に持つ |
| `keyframe-script-control` | `KeyframeTable::get`（無い名前と使えない定義の見分け）・`expand`・`AppliedKeyframe::new`・`read_play_options`・`read_transform_origin`・`read_target`・`read_value`・`read_easing`・`SurfaceKeyframes::named`。`transition` の `@` は、読む前に台本の側で外す |
| `text-reveal-keyframe` | `KeyframeBrace` を自分で作り、`KeyframeTable::read` に渡す。`KeyframeEntry::origin` で、最初から使える `hop`・`swing` かを見分ける |
| `puppet-keyframe-param` | `KeyframeTarget`・`KeyframeValue` に種類を足せる。`read_target` は残りの欄も受け取る |
| `balloon-window-keyframe` | `KeyframeDef` と `KeyframeTable::expand` |
| `seriko-script-triggers` | `SurfaceKeyframes::animations` の `name`。重なった名前も数字だけの名前も、そのまま残る |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2 | ブレスと見出し | lexer, keyframe_lines | `is_brace_name`, `KeyframeBrace` | 読み込みの順 |
| 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 1.10, 1.12 | 行の読みと既定 | definition, number | `KeyframeDef`, `UnreadableLine` | ブレスを読む手順 |
| 1.11, 1.13, 1.14, 1.15 | 名前と見出しの検査 | table | `is_brace_name`, `KeyframeTable::read` | 表を作る手順 |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.9 | 数・時間・割合 | number | `read_time` ほか | — |
| 2.10 | 大文字と小文字 | number, values, definition, keyframe_options, keyframe_lines | 各読み手 | — |
| 2.11 | どこでも同じ値 | number, values, play | 行を知らない読み手 | — |
| 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.10, 3.11 | `target` と値 | values | `read_target`, `read_value` | — |
| 3.9 | `image` の綴り | lexer, definition, values | `BraceLines`, `KeyframeValue::Image` | ブレスを読む手順 |
| 3.12, 3.13, 3.14 | 使えない `target`・効かない重ね方 | definition | `UnusableReason`, `CompositionUnused` | ブレスを読む手順 |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9, 4.10, 4.11, 4.12, 4.13, 4.14 | 点と形 | definition | `KeyframePoint` | ブレスを読む手順 |
| 5.1, 5.2, 5.3 | `option,shared` | definition | `KeyframeDef::shared` | ブレスを読む手順 |
| 5.4, 5.5 | 分け合う定義への参照 | applied | `AppliedKeyframe::new` | 1 行を読む手順 |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7, 6.8 | 合成 | definition, table, applied | `expand`, `cycle_classes` | 合成を解く手順 |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6 | 名前の表 | table | `KeyframeTable`, `KeyframeOrigin` | 表を作る手順 |
| 7.7 | 引けない名前 | applied, issue | `MissingName`, `UnusableName` | 1 行を読む手順 |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6, 8.7, 8.8, 8.9, 8.10, 8.11, 8.12 | element の行 | keyframe_options, applied, play | `OptionWord`, `PlayOptions` | 1 行を読む手順 |
| 8.13 | 2 度当て | table, applied, fold | `repeated`, `merge_rows` | 行をまとめる手順 |
| 8.14, 8.15, 8.20 | 正典のオプションとの並び・今の記録のままの行 | keyframe_options | `element_keyframe_spans` | — |
| 8.16 | 固有名の無い element | keyframe_lines, fold | `ElementKey` | `apply` |
| 8.17 | バルーンの行 | keyframe_lines, applied | `balloon_rows` | — |
| 8.18, 8.19 | 知らないオプション・描けない行 | applied | `UnknownOption`, `is_implemented_name` | 1 行を読む手順 |
| 9.6, 10.7 | 頭が大文字の行 | keyframe_lines, applied | `miscased_rows`, `RowNotLowercase` | ブレスごとの決まり |
| 9.1, 9.2, 9.3, 9.4, 9.5 | サーフェス自身 | keyframe_lines, applied, fold | `SurfaceKeyframes::own` | 畳み込みへの差し込み |
| 10.1, 10.2, 10.3, 10.4, 10.5, 10.6 | アニメーション | keyframe_lines, applied, fold | `AnimationKeyframes`, `fresh` | 畳み込みへの差し込み |
| 11.1, 11.2, 11.3, 11.4, 11.5, 11.6, 11.7 | 固有名の重なり | applied, fold | `named`, `NameTaken` | `apply`, `into_folded` |
| 12.1, 12.2, 12.3, 12.4 | 記録 | issue, fold, shell_target_issue_log | `KeyframeIssue`, `KeyframeFault` | 1 行 1 件のまとめ |
| 12.6 | 参照を解く量の上限 | table, applied, fold | `MAX_EXPANDED_NAMES`, `expand_within` | 参照を解く量の上限 |
| 12.5 | 相手が受けられない値 | fold | 参照をそのまま渡す | — |
| 13.1, 13.3, 13.4 | 定義と参照の値 | definition, table, applied | `KeyframeDef`, `AppliedKeyframe`, `get` | — |
| 13.2, 13.5, 13.6 | サーフェスごとの値と決まった順 | fold | `ShellKeyframes`（`BTreeMap`） | `into_folded`, `finish` |
| 14.1, 14.2, 14.3, 14.4 | 変えない | keyframe_options, fold, shell_target_issue_log | `KeyframeReading::fold` | 畳み込みへの差し込み |
| 15.1, 15.2, 15.5 | 文書と台帳 | File Structure Plan の「文書」 | — | — |
| 15.3, 15.4 | テスト | Testing Strategy | — | — |

## Error Handling

- 読み手は失敗を返さず、パニックもしない。使えない所を除いた値と、`KeyframeIssue` の列を返す。シェルの読み込みを止める間違いは無い。
- 記録は全部 `warn!`。次の 5 つでは、キーフレームの記録を足さない。
  - 先勝ちで捨てたアニメーションの行と、無い番号への追記（今の警告が出る）。
  - 描けない描画メソッドの element の行（今の「描けない」が出る）。
  - 写す行の数の上限を越えた見出し（今の `error!` が出る）。
  - 番号が 1 つも読めない見出しと、読めない animation の番号（今の `UnreadableNumber` が出る）。
  - 要件が記録しないと定めた所（`100%` の点の形、使わない `animation*.name`、頭が大文字の `animation*.Name`）。
- 参照を解く量の上限を越えた行も、ほかの行と同じ `warn!` を 1 行に 1 件残し、読み込みを続ける。
- サーフェスに届かない行も、行を読む段の間違いは記録する。書き間違いは、どのサーフェスに効くかに関わらず直す必要があるためである。

## Testing Strategy

全部、文字列から値を作る決定論のテスト。時刻・乱数・画面・ファイルを使わない。`shell_target_keyframe_tests.rs` だけは、今の `shell_target_*_tests.rs` と同じ偽の復号器と一時フォルダを使う。

**単体**
- `number_tests`: `600ms`＝`0.6s`＝`600`、`33.3%`＝`0.333`、`2-6s`・`500ms-2s`・`2-6`・`2s-6`（読めない）、`.5`・`1e3ms`・`1.`・`inf`・全角・収まらない指数・`iteration-delay` の `0` と `0-0`・`u32` を越える回数・時刻の型を越える時間（2.1〜2.9、1.6、1.7）。
- `values_tests`: 13 個の `target` ごとの単位・個数・2 つ目の省略・`default`、`alpha` の `1.5`・`150%`・`-10%`、`0200` の綴り（3.1〜3.11）。
- `definition_tests`・`definition_unusable_tests`: 点が `target` より前、`50%` と `50.0%`、端の補い、形の 3 段の順、`cubic-bezier(…)` のカンマ、`image` の `a, b.png` の綴り、`shared` と回数、同じ行が 2 つ、使えない定義の 4 つの理由（1.3〜1.12、3.9、3.12〜3.14、4.1〜4.14、5.1〜5.3）。
- `table_tests`: 合成と書き並べた参照が同じ値になる、循環（自分だけ・2 つ・入れ子の中）の件数が定義の順に依らない、1 万段の合成が終わる、各段が次を 2 度含む 60 段の合成で `defs` が 1 つ、`expand_within` が残りちょうどで `Some`・1 つ足りないと `None`、小さな図の全部の並びで「全部並べてから最後を残す」素朴な手順と一致する、`hop`・`swing` の記録が 0 件で、同じ文字をシェルに書いた値と等しい（6.1〜6.8、7.1〜7.6）。
- `applied_tests`: 組の効く範囲、`--keyframe,A,--keyframe,--delay,200ms` で A に遅れが付かない、名前の無い・読めない・重なった・前に在るオプション、`shared` の定義だけオプションを捨てる、描けない語の行で記録 0 件。頭が大文字のサーフェスと `animation*` の行が 1 件ずつ、`animation10.Name` は 0 件。上限を超える参照の行は `TooManyApplied` が 1 件で、固有名と変形の中心が残り、後の小さな行は使われる。上限ちょうどは全部使われる（8.1〜8.20、5.4、5.5、9.6、10.7、12.6）。

**畳み込み（`fold_tests`）**
- `element2,--name,腕` の後に `element1,--name,腕` を書くと element2 が採られる。追記とのあいだでも同じ（11.1、11.2）。
- `ElementKey` が、面の表の列を `push_static_element_ops` と同じ数え方で数えた位置と一致する。番号の重なり・`surface0,0`・追記・描けない行を混ぜる（8.16）。
- `surface0-99` の 1 行の間違いと、100 個のサーフェスで起きる固有名の重なりが、それぞれ 1 件（12.4）。
- pattern の無い番号の `name`・`keyframe` の後のブレスの本物のアニメーションが生きる。先勝ちで捨てた番号の名前と参照が残らない（10.3〜10.5）。
- サーフェス自身の行が、同じ番号の後のブレスと追記をまたいで並ぶ。2 度当てと変形の中心は後が勝つ。行の中とブレスの間の両方で重なった行も 1 件。割り当てた後に上限を越えた列では、参照が空で変形の中心が残り、行ごとに 1 件（12.6、9.1〜9.5、8.13）。

**文法と読み込み**
- `keyframe_grammar_tests`: 文法の 2・3・5 章の例を、要件 15.3 の補いだけを足して書き写し、記録が 0 件。7 章の表のうち読むだけで起きる間違いを 1 つずつ書き、記録が 1 件ずつ（15.3、15.4）。
- `shell_target_keyframe_tests`: 記録に見出し・行の番号・原文が載る。`load_shell_target_quiet` は記録 0 件で値が等しい。2 度読んで値と記録の順が等しい。`build_world` が同じ `Arc` を載せる（12.1、13.6）。
- 変えないこと: キーフレームの無い検体（`vendors/sample_ghost` の窓口から引く）で、`ShellText` のほかの欄・`SurfaceMaster`・記録が、キーフレームの行を足す前と後で等しい。`animation*.name` だけのシェルで記録 0 件、面の表が同じ。`--alpha,50,--foo,--time,5` だけの element の行で `NotDrawn` の原文が今と同じ（14.1〜14.4）。
- `lexer_tests` に、見出しと `{` の間のコメントを挟んだ `keyframe.hop1` と `Keyframe.hop1`、`cursor_tests` に `keyframe.押す.cursor` を足す（1.2）。

確かめは `cargo test -p areka-parsers -p areka-emo-compose -p areka-emo-present` と `cargo check --workspace --all-targets`。Windows の組み立てとテストは、この文書を書いた時点では走らせていない。

## Performance & Scalability

- キーフレームの行が 1 つも無いシェルでは、`KeyframeFold` を作らない。増える手間は、字句の段で行の番号と原文の借用を並べる分と、`hop`・`swing` を読む分だけになる。
- 参照の値の数は、倍々には増えないが、最悪で（組の数）×（定義の数）になる。element とアニメーションの参照は行ごとに 1 つを `Arc` で分け合うので、サーフェスの数は掛からない。サーフェス自身の参照は、当たるブレスの列が違うサーフェスごとに 1 つ増える（列が同じサーフェスは分け合う）。合計は `MAX_EXPANDED_NAMES` で抑える。`AppliedKeyframe` を欄の大きさから 96 バイトと見積もると、使い切っても約 25 MB になる。
- 見込み: 定義 1,000・合成 1,000・参照の行 1,000 のシェルで、読み込みの増える分は 100 ミリ秒より短い。実装の後に測り、越えたら `MAX_EXPANDED_NAMES` の値を下げる。直すのは定数 1 つで済む。

## 決めたこと（2026-12-23 の設計の話し合い）

開発者が全議題を推奨案で承認した。

1. 再生のオプションだけの element の行は、今の「描画に映さない」の記録のままにする（要件 8.20）。
2. 回数の `3.0`・`1e1` は読めない値にする。CSS の整数と同じ。
3. 範囲の `-` の前後の空白は受けない。
4. まとめた記録には、一番小さいサーフェスの番号と、残りの個数を載せる。
5. 循環の記録は、循環する合成の `keyframe` の行 1 つにつき 1 件。
6. 後の定義に負けたブレスの中身は読まず、置き換えの 1 件だけを記録する。
7. `.名前` の無い見出しは、定義にせず記録する（要件 1.15）。
8. 網羅台帳の `animation*.name` は `vocabulary-only` にする。
9. 頭が大文字の `keyframe`・`animation*.keyframe` の行は、使わずに記録する（要件 9.6、10.7）。
10. 参照を解く量に、シェル 1 つで 262,144 の上限を置く（要件 12.6）。

## 危険

- `shell_target.rs` から記録の関数を移すタスクは、同じファイルを触る spec とぶつかる。実装の最初に行い、移すだけのコミットにする。
- 上限の値と読み込みの時間は、実装の後に測るまで見積もりのままになる。

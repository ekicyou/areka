# Design Document: choice-marker-styling

## Overview

**Purpose**: 選択肢の印の見た目を、台本の `\f[cursor*]` 10 項目とバルーンの descript.txt の `cursor.*`・`cursor.notselect.*` で変えられるようにする。

**Users**: 場面ごとに選択肢の見せ方を変えたいゴーストの作者と、SSP 用に作ったバルーンを使うバルーンの作者。

**Impact**: 今の文字の層は、マウスの乗った選択肢だけに、塗りの色と文字の色の 2 色を 1 行に 1 組だけ持つ。これを、選択肢ごとの「塗り・枠・下線・文字の色」の 4 つに置き換える。定義の値は今と同じく描くときに重ね、台本の値は選択肢を足すときに写す。

関数と型の名前と行数は `51b6da6e5` の版で確かめ直した（初めの版は `46cb3a5`）。本書の Rust の型は組み立てて確かめていない。

### Goals

- 台本の 10 項目が、項目ごとに定義の値を上書きし、`default` と戻す操作で消える。
- 4 つの形状を、選択中と非選択中、横書きと縦書き、普通のバルーンと箱のすべてで描く。
- 印の指定が無いバルーンと台本では、画面を 1 画素も変えない。
- `anchor-style-canon` が、3 状態の印に同じ型を使える。

### Non-Goals

- 選択、イベント、当たり判定、時間切れ（変えない）。
- `\q`・`\__q` の解釈、`\f[anchor*]` と `anchor.*`、選択肢の文字の影、マウスカーソルの画像。
- 残る 11 個の描画方法の再現（`none` と同じ描き方にして記録する）。

## Boundary Commitments

### This Spec Owns

- 印の値の型（形状・描画方法・上書き・定義の値・描く結果）と、2 段の重ね方。置き場所は `color.rs`。
- `cursor.*` と `cursor.notselect.*`（影の 8 行を除く）の読み取りと、書かれていない項目の値。
- `\f[cursor*]` の 12 個のキーの解釈と記録。
- 枠と印の下線を描くこと。行の中の選択肢ごとに違う印を描くこと。
- `\f[color,default.cursor]` と `\f[color,default.cursornotselect]` が引く色。

### Out of Boundary

- 選択肢の範囲の列（`ChoiceSpan`）の作られ方。本 spec は欄を 1 つ足すだけで、`\__q` の範囲を開くときに同じ写しをするのは `range-choice-tag` の仕事である。
- アンカーの上書きと、選択中でないアンカーの見た目。本 spec のアンカーは、マウスが乗ったときに選択肢の定義の値で描くだけである。
- 選択肢の当たりの行（`derive_hit_rows`）と帯の寸法（`line_bands`）。読むだけで変えない。
- 文書だけのこのウェーブでの、網羅台帳・`doc/`・ソースの変更（実装のときに行う）。

### Allowed Dependencies

- `areka-parsers` の `BalloonCursor`・`CursorColor`・`BalloonModel`。
- `\f` の色の読み方（`parse_color`）、戻す操作（`reset_look_to`）、箱への写し（`take_script`・`replay`）、記録済みの集合（`warned`）。
- 下線の道（`collect_underlines`・`stroke_rect`・`pull_inside_at`・`pull_window`・`stroke_overhang`）。
- 新しいクレートへの依存は足さない。`areka-emo-text/src` に本番の新しいファイルを足さない。

### Revalidation Triggers

- `ChoicePaint`・`MarkerOverride`・`MarkerDef` の形が変わったとき（`anchor-style-canon`）。
- `ChoiceSpan` の欄が変わったとき（`range-choice-tag`）。
- `LookLayers` の選択肢の文字の色の形が変わったとき（`text-align-shadow-canon`・`font-size-keywords`）。
- 描画方法のうち、計算どおりに描く名前の範囲が変わったとき（`anchor-style-canon`）。

## Architecture

### Existing Architecture Analysis

今の流れは次のとおり。

- `ResolvedChoiceStyle::resolve` が定義を（塗り, 文字）の 2 色へ落とす。
- `decorate_canvas` が、マウスの乗った選択肢のある行だけに `ChoiceLineContent.highlight` を 1 組焼く。
- `line_draw` が、その組から塗りの矩形と文字の色を作る。途中の字のある行は、`mark_fading` と `hover_text_id` が同じ組をもう 1 度読む。

守る決まりは 4 つある。

- 純粋層（`color.rs`・`look.rs`・`state*.rs`・`canvas.rs`・`choice.rs`）は `windows` 系に依存しない（`lib.rs` のテストが見張る）。
- 1 ファイルは 1,000 行まで。今は `look.rs` が 983 行、`actor_present.rs` が 932 行。
- 配置の覚え（`FrameKey`）は選択肢の数などを数で比べる。選択肢の中身が後から変わると、鍵を足さない限り描き直されない。
- 行の記録の鍵（`LineKey`）は `ResidentContent` を丸ごと比べる。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Descript[descript cursor and notselect] --> Parser[balloon parser]
    Parser --> Def[MarkerDef selected and idle]
    Script[font tag cursor keys] --> Look[TextLook marker]
    Look --> Span[ChoiceSpan marker copy]
    Def --> Paints[choice paints]
    Span --> Paints
    Hover[hover ordinal] --> Paints
    Paints --> Canvas[ChoiceRowSegment paint]
    Canvas --> Ranges[marker ranges]
    Ranges --> Still[settled line drawing]
    Ranges --> Fade[fading line drawing]
```

依存の向きは `color.rs` → `look.rs` → `state*.rs` → `canvas.rs` → `choice.rs` → `actor_*.rs`・`viewbox_draw*.rs`（右が左を使う）。印の型をいちばん左の `color.rs` に置くので、輪は生まれない。

**決めたこと**

| 事柄 | 決め | 理由 |
|---|---|---|
| 実行時の値の置き場 | `TextLook` に欄 `marker` を足す | 戻す操作と箱への写しが `TextLook` を丸ごと扱うので、3 か所を直さずに一緒に動く。`TextLook` の注記も、選択肢の印をここへ足すと書いている |
| 字の番号への影響 | `look_to_push`（今から足す字の見た目を作る関数）が、`marker` を空にした写しを返す | 印の指定だけで字が「既定と違う見た目」になると、装飾の無い行の道から外れ、要件 2.8 を守れない。字を別の場所へ移す `state_reroute.rs` の `take_rest` も、同じ関数の答えを表の見た目と比べるので、番号を引く所だけで空にすると食い違う |
| 選択肢ごとの値の置き場 | `ChoiceSpan` に上書きだけを写す | `\c`・`\C`・済みの扱いに付いていく。数で比べる鍵のままで足りる。後に書いた `\f` が先の選択肢を変えない（要件 1.7）。字と一緒に別の場所へ移るときの扱いは「状態と写し」に書く |
| 定義の値を重ねる時 | 配置を作り直すとき（`choice_paints`） | バルーンが替わったとき、指定の無い項目だけが新しい定義の値になる（要件 1.9） |
| 描く結果の持ち方 | `ChoiceRowSegment` に `ChoicePaint` を持たせ、`hovered` と `highlight` を消す | 同じ意味の欄を 2 つ持たない。途中の字の道も同じ値を読む |
| 型の置き場 | `color.rs`（370 行 → 約 620 行） | 5 項目のうち 3 つは色、描画方法は塗りの色の計算で、正典も形状と色を同じ注で決めている。`choice.rs` に置くと `look.rs` → `choice.rs` → `state.rs` → `look.rs` の輪ができる。新しいファイルは、1 ウェーブに 1 本の席を使うので足さない |

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 読み取り | `areka-parsers`（既存） | `cursor.notselect.*` を足す | 依存は足さない |
| 純粋層 | Rust 標準だけ | 値の解釈と重ね | `windows` 系に依存しない |
| 描画 | Direct2D・DirectWrite（既存） | 矩形の塗り・下線の幾何 | 新しい API は呼ばない |

## File Structure Plan

新しいソースファイルは無い。テストのファイルを 3 本足す。`tests/` の 1 本は、`lib.rs` の一覧に載せない（一覧は `src/` だけを読む）。`src/` の 2 本（`viewbox_draw_marker_underline_tests.rs`・`actor_choice_marker_tests.rs`）は、今のテストのファイルに収まらないため足し、`lib.rs` の一覧に載せる。

### Modified Files（ソース）

| ファイル | 今の行 | 見込み | 変えること |
|---|---:|---:|---|
| `crates/areka-parsers/src/balloon/model.rs` | 862 | 889 | `BalloonModel` に `cursor_notselect: BalloonCursor` と `with_cursor_notselect`・`cursor_notselect()` を足す。`pen_color` の説明の「描画は参照しない」を直す |
| `crates/areka-parsers/src/balloon/parse.rs` | 264 | 300 | `cursor.notselect.*` の 10 個のキーを読む |
| `crates/areka-emo-text/src/color.rs` | 370 | 620 | 印の値の型・名前の表・上書きの解釈・重ね（`MarkerDef::paint`）。色の語の解決（`ColorSpec::resolve`）。理由の定数 `REASON_VALUE_COUNT` を `look.rs` から移す（`look.rs` が引く向きにする） |
| `crates/areka-emo-text/src/look.rs` | 983 | 990 以下 | `TextLook.marker`・`LookLayers.cursor_text` の型・`cursor*` の振り分け・`Note::MarkerMethodFallback`。`UNOWNED_KEYS` から 12 個を外す |
| `crates/areka-emo-text/src/state.rs` | 806 | 811 | `ChoiceSpan.marker` と、`Choice` の適用での写し |
| `crates/areka-emo-text/src/state_anchor.rs` | 118 | 119 | アンカーの空の上書き |
| `crates/areka-emo-text/src/state_reroute.rs` | 150 | 157 | 移る選択肢の上書きを、字と同じ決まりで移った先に合わせる |
| `crates/areka-emo-text/src/state_decoration.rs` | 771 | 805 | `look_to_push` が `marker` を空にする。描画方法の縮退の記録。アンカーの色の語の記録のキーを `tokens[0]` にする |
| `crates/areka-emo-text/src/canvas.rs` | 614 | 605 | `ChoiceRowSegment.paint`。`HighlightPaint`・`hovered`・`highlight` を消す |
| `crates/areka-emo-text/src/choice.rs` | 794 | 793 | `ResolvedChoiceStyle` を定義の値の 2 つ組に替える。`choice_paints`・`cursor_fallbacks`。`decorate_canvas` の引数 |
| `crates/areka-emo-text/src/draw.rs` | 518 | 520 | `cursor_text` を選択中と非選択中の組で渡す |
| `crates/areka-emo-text/src/actor_decoration.rs` | 364 | 349 | `resolve_with_background` の引数。警告を 1 つの形にまとめる |
| `crates/areka-emo-text/src/actor_attach.rs`・`actor_box.rs` | 439・706 | 同じ | `cursor_fallbacks` の呼び出し |
| `crates/areka-emo-text/src/actor_present.rs` | 932 | 936 | `choice_paints` の呼び出し |
| `crates/areka-emo-text/src/viewbox_draw_decoration.rs` | 401 | 479 | 行の中の印の区間（`marker_ranges`）と、作者の下線から印の分を除く計算 |
| `crates/areka-emo-text/src/viewbox_draw_render.rs` | 780 | 824 | 帯と枠の矩形・文字の色・印の下線・`needs_exact` の判定 |
| `crates/areka-emo-text/src/viewbox_draw_record.rs` | 609 | 615 | 帯と下線を描く所・寄せの鍵・字の絵の使い回しへ渡す矩形（`reuse`） |
| `crates/areka-emo-text/src/viewbox_draw_fade.rs` | 767 | 773 | 選択肢ごとの文字の色・印の下線 |
| `crates/areka-emo-text/src/draw_line_store.rs` | 274 | 330 | 印の下線の矩形とはみ出しの覚え |

`look.rs` の見込みの内訳: 減るのは `UNOWNED_KEYS` の 12 行と `apply_color` の約 12 行、増えるのは欄・`Hash`・既定で 5 行、振り分けで 10 行、`LookLayers::words` で 9 行、`Note` で 3 行、型の替わりで 3 行。995 行を超えそうなら、`UNOWNED_KEYS` と `is_unowned` を `balloon_overrides.rs`（`look.rs` の補助で、同じ一覧を注記で参照している）へ移す。

### テスト

| ファイル | 今の行 | 使い方 |
|---|---:|---|
| `crates/areka-emo-text/tests/choice_marker_pixels_test.rs`（新規） | — | 変更の前と後の画素の書き出しと比べ |
| `crates/areka-emo-text/tests/fixtures/emo2-choice/descript-cursor.txt`・`tests/line_pitch_readback_test.rs`・`src/actor_test_support.rs` | — | 線の色を塗りの色と同じにする |
| `crates/areka-emo-text/tests/support/mod.rs` | 708 | `Band` に枠の太さの欄を足す |
| `crates/areka-emo-text/src/color_tests.rs` | 423 | 名前の表・上書きの解釈・重ね |
| `crates/areka-emo-text/src/choice_style_resolve_tests.rs` | 270 | 定義の値・縮退の値 |
| `crates/areka-emo-text/src/choice_decorate_tests.rs` | 716 | `choice_paints` と選択肢ごとの印 |
| `crates/areka-emo-text/src/viewbox_draw_choice_hover_tests.rs` | 414 | 枠と下線の画素 |
| `crates/areka-emo-text/src/viewbox_draw_fade_tests.rs` | 935 | 今の表の `HOVER` を新しい形へ直し、組を 1 つだけ足す |
| `look_font_tag_tests.rs`・`look_font_tag_value_tests.rs`・`state_decoration_tests.rs`・`state_decoration_carry_tests.rs`・`state_decoration_reset_tests.rs`・`actor_decoration_tests.rs`・`actor_box_sync_tests.rs` | — | キーの母数（31 → 19）・色の語・戻す操作・箱への写し・記録の腕の数・警告の文面 |
| `crates/areka-emo-text/src/actor_parallel_split_tests.rs` | 639 | 流れの `\s` で移る字と選択肢を、本文に `\s` を書いた台本と比べる（`\f[cursor*]` つきの場面を足す） |
| `tests/choice_fixture_test.rs`・`tests/emo2_fixture_e2e_test.rs`・`tests/staysee_balloon_fixture/script.rs` | — | `ResolvedChoiceStyle` の期待値 |
| `crates/areka-parsers/src/balloon/model_tests.rs`・`parse_tests.rs` | 752・919 | 読み取り。`parse_tests.rs` は残り 81 行なので、表 1 つで 10 個のキーを確かめる |

### 文書（実装のときに直す）

- `doc/ukadoc-coverage/ledger/sakura-script.toml`（10 行）・`assets.toml`（21 行）
- `doc/compat-architecture.md` §8、`doc/anchor-compat.md` の 2.1 の 8（マウスが乗ったアンカーの見た目に枠と下線が加わる）
- 互換の記録には、反転の印のバルーンで `\f[cursormethod,notcopypen]` を書くと、塗りが選択中の文字の色と同じになって字が見えないことも書く（要件 4.8 のとおりの動き）

## System Flows

台本の指定が選択肢に届くまで:

```mermaid
sequenceDiagram
    participant Cue as cue
    participant State as ActorTextState
    participant Look as TextLook
    participant Span as ChoiceSpan
    participant Frame as present
    Cue->>State: font tag cursorstyle underline
    State->>Look: set marker selected shape
    Cue->>State: Choice
    State->>Span: copy marker overrides
    State->>State: intern look without marker
    Frame->>Span: read overrides
    Frame->>Frame: layer over definition and pick by hover
```

重ねの順は「上書き → 定義の値」で、項目ごとに独立に見る。

1 行の描きの順: 帯と枠（選択肢の列の順）→ 字 → 下線 → 行の中の印。今の順と同じで、枠は帯の直後に入る。

## Components and Interfaces

| Component | Layer | Intent | Requirements | Contracts |
|---|---|---|---|---|
| 定義の読み取り | `areka-parsers` | 非選択中の 10 個のキーを運ぶ | 2.2, 2.6 | State |
| 印の値（`color.rs`） | 純粋 | 名前・上書き・定義の値・重ね | 1.1〜1.4, 2.3〜2.5, 3.1〜3.4, 3.7, 3.8, 4.1〜4.4, 4.7, 4.8, 5.1〜5.8 | Service |
| `\f` の振り分け（`look.rs`） | 純粋 | キーを印の値へ渡す | 1.3, 5.1〜5.9 | Service |
| 状態と写し（`state*.rs`） | 純粋 | 寿命・写し・記録 | 1.5〜1.9, 4.6, 6.2 | State |
| 定義の値の解決（`choice.rs`） | 純粋 | 定義 → `MarkerDef`、選択肢 → `ChoicePaint` | 2.1〜2.5, 2.7, 3.13, 6.1〜6.3 | Service |
| 定義の警告（`actor_decoration.rs`） | 結線 | 縮退と知らない値の記録 | 2.7, 4.5, 4.9, 7.7 | Service |
| 行の描き（`viewbox_draw_*.rs`） | COM | 帯・枠・下線・文字の色 | 3.1〜3.12, 4.8, 6.4〜6.6 | Service |
| 下線の覚え（`draw_line_store.rs`） | COM | 印の下線の範囲 | 3.5, 3.12 | State |

### 純粋層

#### 印の値（`color.rs`）

```rust
pub type Rgb = (u8, u8, u8);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerShape { Square, Underline, SquareUnderline, None }

impl MarkerShape {
    /// 小文字の完全一致（descript の側は、小文字に直してから渡す）。
    pub fn parse(word: &str) -> Option<MarkerShape>;
    pub fn has_rect(self) -> bool;
    pub fn has_underline(self) -> bool;
}

/// 矩形の中の塗り方。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MarkerMethod {
    /// `none`・`copypen`。
    Plain,
    Black,
    White,
    /// `notcopypen`。
    Inverted,
    Nop,
    /// 計算に背景の色が要る 11 個（`Plain` と同じに塗り、呼び手が記録する）。
    Fallback,
}

impl MarkerMethod {
    /// SetROP2 の 16 個と `none`。小文字の完全一致。
    pub fn parse(word: &str) -> Option<MarkerMethod>;
    /// 塗る色（`None` は塗らない）。
    pub fn fill(self, brush: Rgb) -> Option<Rgb>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerItem { Shape, Brush, Font, Pen, Method }

/// 1 つの状態の上書き。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerOverride {
    pub shape: Option<MarkerShape>,
    pub brush: Option<Rgb>,
    pub font: Option<Rgb>,
    pub pen: Option<Rgb>,
    pub method: Option<MarkerMethod>,
}

/// 選択肢の 2 つの状態の上書き（空が既定）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ChoiceMarkerOverride {
    pub selected: MarkerOverride,
    pub not_selected: MarkerOverride,
}

/// 選択肢の文字の色の語が引く色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorText { pub selected: Rgb, pub not_selected: Rgb }

/// 色の語が引く色の一式（`LookLayers::words` が組む）。
#[derive(Clone, Copy, Debug)]
pub struct ColorWords { pub default: Rgb, pub disable: Rgb, pub cursor: CursorText }

impl ColorSpec {
    /// 色と、アンカーの語を既定の色で代えたか。
    pub fn resolve(self, words: &ColorWords) -> (Rgb, bool);
}

/// 上書きを入れた結果のうち、記録が要るもの。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerSet { Done, MethodFallback, AnchorColorAsDefault }

impl MarkerItem {
    /// `style`・`color`・`brushcolor`・`fontcolor`・`pencolor`・`method`（接頭辞を除いた残り）。
    pub fn of_suffix(suffix: &str) -> Option<MarkerItem>;
}

impl MarkerOverride {
    /// 1 項目を入れる。`Err` のとき自分は変わらない。
    pub fn set(&mut self, item: MarkerItem, values: &[&str], words: &ColorWords)
        -> Result<MarkerSet, &'static str>;
}

impl ChoiceMarkerOverride {
    /// `\f` の 1 件。`cursor*` の 12 個のキーでなければ `None`。
    pub fn apply(&mut self, key: &str, values: &[&str], words: &ColorWords)
        -> Option<Result<MarkerSet, &'static str>>;
}

/// 印の文字の色の決まり方。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerFont {
    /// その文字の元の色のまま。
    Original,
    Fixed(Rgb),
    /// 矩形を塗るときだけこの色（反転の印）。塗らないときは元の色のまま。
    OnFill(Rgb),
}

/// 1 つの状態の定義の値（書かれていない項目を埋めた後）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkerDef {
    pub shape: MarkerShape,
    pub brush: Rgb,
    pub font: MarkerFont,
    pub pen: Rgb,
    pub method: MarkerMethod,
}

/// 1 つの選択肢を描く結果。全部 `None` なら素の行と同じ描きになる。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ChoicePaint {
    pub fill: Option<Rgb>,
    pub frame: Option<Rgb>,
    pub underline: Option<Rgb>,
    /// `None` は文字の元の色のまま。
    pub text: Option<Rgb>,
}

impl MarkerDef {
    /// 上書きを重ねて描く結果を決める。
    pub fn paint(&self, over: &MarkerOverride) -> ChoicePaint;
    /// 定義の値だけで描いたときの文字の色。`Original` は `plain`。
    pub fn text_or(&self, plain: Rgb) -> Rgb;
}
```

`MarkerDef::paint` の決まり:

1. `shape`・`brush`・`method` は、上書きが在ればそれ、無ければ定義の値。
2. `pen` も同じ。書かれていない線の色は `ResolvedChoiceStyle::resolve` が定義の値だけで決めておくので、上書きした塗りや文字の色は影響しない（要件 1.1）。
3. `fill` は、形状に矩形が在るときだけ `method.fill(brush)`。
4. `frame` は、形状に矩形が在り、`fill` が `Some(pen)` でないときだけ `Some(pen)`。塗らないとき（`nop`）は枠を描く。
5. `underline` は、形状に下線が在るときだけ `Some(pen)`。
6. `text` は、上書きが在ればそれ。無ければ `Fixed(c)` は `Some(c)`、`OnFill(c)` は `fill` が在るときだけ `Some(c)`、`Original` は `None`。

`MarkerOverride::set` の決まり:

- どの項目でも、値がちょうど `default` 1 つなら `None` に戻す（要件 1.4）。
- 形状と描画方法は値がちょうど 1 つで、`parse` を通ったものだけを受ける。
- 色は `parse_color` で読み、`ColorSpec::resolve` で色に決めてから入れる。語のまま持たない（要件 1.9）。
- 塗りと線では、`default.plain`・`default.cursor`・`default.cursornotselect` を `Err` にする（要件 5.8）。
- `apply` は `cursornotselect` を `cursor` より先に見る。

`anchor-style-canon` は `MarkerOverride` を 3 つ、`MarkerDef` を 3 つ使えばよい。状態の数を持つ型は `ChoiceMarkerOverride` だけで、共有する型には状態の名前を入れない。

#### `\f` の振り分け（`look.rs`）

```rust
pub struct TextLook { /* 今の欄 */ pub marker: ChoiceMarkerOverride }
pub struct LookLayers { pub default: TextLook, pub disable: TextLook, pub cursor_text: CursorText }
impl LookLayers { pub fn words(&self) -> ColorWords; }
pub enum Note { /* 今の値 */ MarkerMethodFallback }
```

- `apply_font_tag` は、`height`・`color`・`name` の後、`is_unowned` の前に `current.marker.apply(…)` を呼び、結果を `Note` か `FontTagIssue` へ写す。引数の形は変わらない。
- `layers.default` と `layers.disable` の `marker` はいつも空である。だから `\f[default]`・`\f[disable]`・台本の先頭のどれでも上書きが消える（要件 1.5、決め 8）。
- `cursor*` が `Note::Unowned` を返さなくなるので、`classify_font_tag` は 12 個のキーを「効かない」と答えない（要件 5.9）。描画方法の縮退も「効かない」には数えない。
- `UNOWNED_KEYS` は 23 個になる。

#### 状態と写し（`state.rs`・`state_anchor.rs`・`state_decoration.rs`）

```rust
pub struct ChoiceSpan { /* 今の欄 */ pub marker: ChoiceMarkerOverride }
```

- `CueCommand::Choice` の適用は、`decor.current.marker` を `ChoiceSpan.marker` へ写す。`anchor_begin` は空を入れる（要件 6.2）。
- `look_to_push` は、`marker` が空でなければ写しの `marker` を空にして返す。番号を引く `intern_current_look` と、移る字の見た目を比べる `take_rest` の両方がこの答えを使うので、装飾の表には印の値が入らず、比べも食い違わない。
- **流れの `\s` で選択肢が別の場所へ移るとき**（`state_reroute.rs` の `take_spans`）: 移る選択肢（`SpanKind::Choice` だけ）の `marker` が、移る前の場所の今の上書きと同じ値なら、移った先の場所の今の上書きに替える。違う値なら保つ。字の見た目の決まりと同じで、本文に `\s` を書いた台本と結果がそろう（要件 1.8）。アンカーは空のまま移す（要件 6.2）。`place_span` が前に残した範囲へつなぐときは、残した側の値を使い、`marker` をつなぐ条件に入れない。選択肢をつなぐのは、同じ選択肢の切れ端どうしのときだけである（表示文が同じ・残した範囲が空でない・長さの和が表示文の字の数以下）。ID と引数が同じ別の選択肢は、隣り合っても 2 つのまま保つ。
- `Note::MarkerMethodFallback` の腕は、新しい種別 `RECORD_MARKER_METHOD`（値 2）で `warned` を引き、専用の文面で警告する。今の `warn_once` の文面は「適用できない」なので使わない。
- `Note::AnchorColorAsDefault` の腕は、固定の `"color"` の代わりに `tokens[0]` をキーにする。`\f[color,…]` の記録は変わらない。

不変条件: `ChoiceSpan.marker` は、流れの `\s` で別の場所へ移るときのほかは、足した後に変わらない。移るときは `cuts`（字を切った回数）が進む。だから `FrameKey` に欄を足さなくてよい。

#### 定義の値の解決（`choice.rs`）

```rust
/// 選択肢の印の定義の値（バルーン 1 つに 1 組）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ResolvedChoiceStyle { pub selected: MarkerDef, pub not_selected: MarkerDef }

impl ResolvedChoiceStyle {
    pub fn resolve(selected: &BalloonCursor, not_selected: &BalloonCursor, font_color: Rgb)
        -> ResolvedChoiceStyle;
    pub fn cursor_text(&self, plain: Rgb) -> CursorText;
}

/// 選択肢の列と 1:1 の描く結果。
pub fn choice_paints(spans: &[ChoiceSpan], hover: Option<usize>, style: &ResolvedChoiceStyle)
    -> Vec<ChoicePaint>;

pub fn decorate_canvas(canvas: ContentCanvas, segments: &[LineChoiceSegment],
    paints: &[ChoicePaint], region: &TextRegion, mode: WritingMode, bands: &[LineBand])
    -> ContentCanvas;

/// 定義に書かれた値のうち、そのとおりに描けないもの。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct CursorFallback {
    pub(crate) key: &'static str,
    pub(crate) value: String,
    pub(crate) reason: &'static str,
}
pub(crate) fn cursor_fallbacks(model: &BalloonModel) -> Vec<CursorFallback>;
```

選択中の定義の値:

- 選択中の `cursor.*` が 1 つも無ければ反転の印: `Square`・塗り＝`font_color`・線＝`font_color`・文字＝`OnFill(補色)`・`Plain`。`cursor.notselect.*` の有無は見ない。
- 1 つでも在れば、形状の既定は `Square`、塗りの欠けた成分は 127,127,0 の同じ成分、描画方法の既定は `Plain`（記録なし）。文字は、色が 1 成分でも在れば `Fixed`（欠けた成分は `font_color` の同じ成分）、1 つも無ければ `Original`（要件の決め 11）。線の欠けた成分は、`cursor.font.color.*` の同じ成分が書かれていればそれ、無ければ決まった塗りの同じ成分。

非選択中の定義の値:

- 形状の既定は `None`、塗りと線の欠けた成分は `font_color` の同じ成分、描画方法はいつも `Plain`（正典に項目が無い）。
- 文字は、色が 1 成分でも在れば `Fixed`（欠けた成分は `font_color` の同じ成分）、1 つも無ければ `Original`。

`choice_paints` の決まり:

- `hover` が自分の番号なら `style.selected.paint(&span.marker.selected)`。種類は問わない（要件 6.1）。`hover` は、済んだ選択肢を除いた後の値を受け取る（今の `frame_key` のまま・要件 3.13）。
- それ以外の選択肢は `style.not_selected.paint(…)`、それ以外のアンカーは `ChoicePaint::default()`（要件 6.3）。
- `ChoicePaint.text` が `None` なら、字ごとの元の色が残る。字の見た目は引かない。

`draw.rs` の `resolve_with_background` は、`cursor_text` を `ResolvedChoiceStyle::cursor_text(color)` から取る。定義の値で塗らないバルーンでは、普通の文字の既定の色になる（要件 5.4・5.5）。

### 描画の層

#### 行の中の印の区間（`viewbox_draw_decoration.rs`）

```rust
/// 行の中で、印が決める文字の色と下線の区間（重なりは無い・位置の順）。
#[derive(Default)]
pub(crate) struct MarkerRanges {
    pub text: Vec<(DWRITE_TEXT_RANGE, Rgb)>,
    pub underlines: Vec<(DWRITE_TEXT_RANGE, Rgb)>,
}
pub(crate) fn marker_ranges(glyphs: &[PositionedGlyph], segments: &[ChoiceRowSegment]) -> MarkerRanges;
/// `ranges` から `cut` と重なる所を除く。
pub(crate) fn without_marked(ranges: &[DWRITE_TEXT_RANGE], cut: &[(DWRITE_TEXT_RANGE, Rgb)])
    -> Vec<DWRITE_TEXT_RANGE>;
```

- 字が区間に入るかは、今の `segment_text_range` と同じく字の中央で決める。`segment_text_range` は、この関数が置き換えて消す。
- 長さ 0 の字（折り返しで消した空白）は飛ばす。DirectWrite に長さ 0 の範囲を渡さない。
- 字ごとに、列の後ろの選択肢の `Some` を採る。色が同じで隣り合う字は 1 つの区間にまとめる。
- **重なりの決め（アンカーが選択肢を包むとき）**: 列の順に重ね、後ろが上になる。アンカーは範囲が開いたときに列へ入るので、包む側が先に描かれ、中の選択肢の印がその上に載る。中の選択肢の `None` の項目は、アンカーの値を隠さない。下線はどの字にも 1 本だけになる（要件 3.6・6.4）。

#### 行の描き（`viewbox_draw_render.rs`・`viewbox_draw_record.rs`）

```rust
pub(super) struct LineDraw {
    // hover: Option<ChoiceHover> を次の欄に替える
    /// 帯と枠の矩形（描く順・画像の画素）。
    pub(super) bands: Vec<(RectF, D2D1SolidColorBrush)>,
    pub(super) strokes: Vec<LineStroke>,
    // 残りの欄は今のまま
}

/// 塗る下線 1 本。
pub(super) struct LineStroke {
    pub rect: RectF,
    /// 区間の字に差さっている効果の筆（途中の字の見分けに使う）。
    pub effect: Option<ID2D1Brush>,
    /// 印の線の色の筆（作者の下線は `None`）。
    pub pen: Option<ID2D1Brush>,
}

/// 矩形の内側に接する、太さ 1 画像画素の 4 本（重ならない）。
fn frame_rects(outer: RectF) -> [RectF; 4];
```

- 帯は今の `highlight_rect` のまま。`fill` を 1 枚塗り、`frame` が在れば `frame_rects` の 4 本を続けて積む。辺が 2 画像画素より短い矩形では、4 本が矩形の外へ出ないように切る。
- 枠は装置の画素へ寄せない（帯と同じ縁の塗り方）。
- 文字の色は `MarkerRanges.text` の順に `SetDrawingEffect` を呼ぶ。全域の解除と装飾の色を先に焼く順は変えない。
- 下線は 2 回に分けて集める。作者の下線は `without_marked(line.underlines, …)`、印の下線は `MarkerRanges.underlines` の区間ごとに `collect_underlines` を呼び、`pen` を付ける。位置と太さは同じ関数から出るので、`\f[underline,1]` と一致する（要件 3.5）。面の内側への寄せも同じ式を通す。
- `bake_tile` と `bake_fade_tile` は `bands` を順に塗る。下線の筆は `pen` → `effect` → 既定の文字の筆の順に選ぶ。
- `needs_exact`（行の絵を寸ちょうどで借りるかの判定）は、`bands` か `strokes` が空でなければ真にする。枠と印の下線もこの 2 つの欄に入るので、縁の画素が絵の寸で変わらない。
- `ViewboxExecutor::reuse` は、`bands` の矩形を枠も含めて全部 `Reuse::new` へ渡す。塗らない枠だけの印でも、覚えた字の絵を枠の上へ重ねてよいかを正しく判定できる。
- 印の無い行と、全部 `None` の行では、筆も矩形も下線も作らない（要件 2.8）。

#### 下線の覚え（`draw_line_store.rs`）

行の覚えは、文字・装飾の番号・拡大率が同じ間は使い回す。印の下線はマウスの出入りで変わるので、同じ鍵に入れると行の TextLayout を毎回作り直すことになる。そこで、印の下線の幾何だけを別の鍵で持つ。

```rust
impl LineLayoutStore {
    /// 印の下線の幾何を覚える。区間か拡大率が前と違うときだけ `measure` を呼ぶ。空の区間は消す。
    pub(crate) fn measure_marker_strokes(&mut self, index: usize, ranges: &[(u32, u32)], scale: f32,
        measure: impl FnOnce(&IDWriteTextLayout)
            -> Result<(LineOverhang, Vec<StrokeRect>), TextLayerError>)
        -> Result<(), TextLayerError>;
    pub(crate) fn marker_strokes(&self, index: usize) -> &[StrokeRect];
    // overhang(index) は、行の実測と印の下線の欄ごとの大きい方を返す
}
```

- 呼ぶのは `line_overhang` の 1 か所。行の範囲を決める前に、毎フレーム通る所である。下線の無い行は区間を空にして、測りに行かない。
- 行を作り直すか捨てると、印の下線の覚えも消える。次のフレームで測り直す。
- `sync_lines` は、`strokes` と `marker_strokes` の両方で `pull_window` を呼び、先に在った答えを鍵に入れる（どちらも同じ範囲を返す）。
- 行の範囲は、いま描く印から決める。選択中と非選択中の広い方は取らない。範囲が変わる行は `ChoicePaint` も変わるので、行の絵ごと焼き直され、前の印は残らない（要件 3.12）。

#### 途中の字（`viewbox_draw_fade.rs`）

今の道は「マウスの乗った選択肢の文字の色は 1 行に 1 つ」を前提にしている。これを区間ごとの色に替える。

- `mark_fading` は `marker_ranges(…).text` を引いて、字ごとの色を決める。
- `ReplacedEffect::Hover` を `ReplacedEffect::Marker([u32; 4])`（色のビット）に替える。同じ濃さの字でも、色の違う 2 つの選択肢の字は別の見分けの筆になる。
- `hover_text_id` を、色ごとの筆の同一性の列（`Vec<(IUnknown, [u32; 4])>`）を返す関数に替え、`line_pieces` がそれを引く。
- **濃さの決め**: 矩形と枠は、その選択肢の字と同じ濃さで描くが、字の動き（位置と傾き）には従わない。選択中と非選択中で決まりを分けない。1 つの区間の字の濃さがそろわないときは、最も濃い字に合わせる。矩形と枠は字より下に重ねる。濃さだけが変わるフレームでは、絵を焼き直さない。下線は、作者の下線と同じく、その下の字の濃さと動きに従う。`LineStroke.effect` で字の見分けの筆を引き、塗る筆だけを `pen` にする。まだ見えていない字の所には、今の `annotate_lines` のとおり印を描かない（要件 3.11）。
- **継ぎ目の決め**: 今の `round_seams` は、見分けの筆が違い、差す前の効果が同じ 2 片を「1 本だった線」とみなして端を丸める。線の色が字の色と別になるので、次の 3 つを足す。
  - `LinePiece` に `pen: Option<[u32; 4]>`（印の線の色のビット。作者の線は `None`）を足し、`round_seams` は `pen` も同じ 2 片だけをつなぐ。色の違う印の下線どうしと、作者の下線と印の下線は、つながない。
  - `line_pieces` は、差す前の効果（`before`）の色を、塗る筆からでなく、区間の効果の筆（`LineStroke.effect`）から読む。見えている字の片と途中の字の片が同じ値になる。
  - 色のビットは、`Decoration` と同じく、合成の色空間へ直した後の筆の色から取る。`ReplacedEffect::Marker`・`LinePiece.pen`・色ごとの筆の列の 3 つで同じにする。

### 結線の層

#### 定義の警告（`actor_decoration.rs`・`actor_attach.rs`・`actor_box.rs`）

```rust
pub(super) fn warn_cursor_fallback(balloon: &str, now: &[CursorFallback],
    previous: Option<&[CursorFallback]>);
```

- `now` のうち、`previous` に同じ `key` と `value` が無いものだけを 1 件ずつ警告する。普通のバルーンと箱の呼び方と回数の決まりは今と同じ。
- 欄は `balloon`・`key`・`value`・`reason`。文面から「M1 未対応」を消し、下線の形の警告は無くなる（要件 7.7）。
- `cursor_fallbacks` が返すのは、知らない `cursor.style`・知らない `cursor.notselect.style`・縮退する `cursor.blendmethod`・知らない `cursor.blendmethod` の 4 種。形状に関わらず返す（要件 4.5）。

## Data Models

永続する値は無い。寿命は次のとおり。

| 値 | 持ち主 | 消える時・変わる時 |
|---|---|---|
| 定義の値（`ResolvedChoiceStyle`） | `ResolvedBalloonText` | バルーンか面が替わって解き直したとき |
| 実行時の値（`TextLook.marker`） | 場所ごとの `Decoration` | 戻す操作・`default`。`\c` では残る。箱への写しは `\f` の指定の列を当て直して作る |
| 選択肢の上書き（`ChoiceSpan.marker`） | `ActorTextState.choices` | 選択肢と一緒に消える |
| 描く結果（`ChoicePaint`） | `FrameMemo` の canvas | 配置を作り直すとき |

バルーンが替わったとき、表示済みの選択肢は写した値を保つ。替わった後に足す選択肢では、ほかの `\f` と同じく、語で書いた色を新しい定義で引き直す（`Decoration::rebase` の今の決まり）。

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| `\f[cursor*]` の値が無い・多い・読めない・使えない語 | その項目を変えずに続ける | `warn!`（actor・key・value・reason）。同じ指定は 1 台本に 1 度 |
| 台本の描画方法が 11 個のどれか | 受け取って `none` と同じに塗る | `warn!`（同じ欄・専用の文面）。同じ指定は 1 台本に 1 度 |
| 色の値がアンカーの語 | 既定の色で代える | `\f[color,…]` と同じ文面で、キーだけ実際のもの |
| 定義の知らない形状・描画方法、縮退する描画方法 | 既定で描く | `warn!`（balloon・key・value・reason）。値が決まったときに 1 度 |
| 定義の色が数でない | 書かれていない成分とみなす | 今の読み手が残す（`get_scalar`） |
| 筆・下線の幾何・効果の設定の失敗 | そのフレームを見送り、行の覚えを捨てる | 今の `device_err` と `forget` の道 |

panic する道は足さない。`choice_paints` は字の範囲を引かないので、空の範囲（`text` が空の選択肢）でも落ちない。

## Testing Strategy

### 変更の前の画素を残す手順（最初のタスク・Windows）

ソースを変える前に、次の順で行う。

1. テスト用の定義に線の色を足し、塗りの色と同じにする。対象は `descript-cursor.txt`・`line_pitch_readback_test.rs` の中の定義・`actor_test_support.rs` の `cursor_model`。今のコードは線の色を読まないので、今のテストは緑のままになる。
2. `tests/choice_marker_pixels_test.rs` を足す。形は `tests/pixel_snapshot_real_gpu.rs` と同じで、環境変数で選んだ `target\` の下のフォルダ（`before` か `after`）へ場面ごとの画素を書き、比べるテストは 1 画素でも違えば赤にする。どちらも、先例と同じく `#[ignore]` を付けて全体のテストから外し、手で走らせる。同じファイルを変更の前と後の両方で組み立てるので、変わる型（`HighlightPaint`・`ResolvedChoiceStyle`・`decorate_canvas`）には触れず、定義の文字列・合図・`inject_choice_hover` だけで場面を作る。
3. `before` を書く。この時点の版をコミットの本文に残す。
4. 実装の後に `after` を書いて比べる。

場面は、反転の印・線の色が塗りと同じ `square`・`cursor.style,none`・アンカーの 4 つを、マウスが無い／乗ったで分け、横書きと縦書き・拡大率 1.0 と 1.25 で描く。加えて、途中の字のある選択肢と箱を 1 つずつ描く。

画素は GPU と書体で変わるので、書き出した絵はリポジトリに入れない。後まで残る見張りは純粋層に置く。変更の前の `ResolvedChoiceStyle::paint` が返した（塗り, 文字）を、要件の「今と変わる所」に当たらない定義について表として書き写し、同じ定義の `ChoicePaint` が `fill` と `text` で一致し、`frame` と `underline` が `None` であることを確かめる（要件 7.4）。

### 純粋層

- 10 項目 × 定義の有無 × 上書きの有無 × `default` での復帰を、`apply_font_tag` → `MarkerDef::paint` で確かめる。片方の状態の上書きが、もう片方を変えないことも見る（7.1・1.1〜1.4）。
- 17 個の名前それぞれの塗る色と縮退の有無。大文字を台本で拒み、定義で受けること（7.3・4.1〜4.4・4.9）。
- 書かれていない項目: 色の一部だけ・`style,none` で文字の色が無い・線の色が無く文字の色を台本で変えた・反転の印で形状だけを `underline` に変えた・`square` だけの定義（塗りと線が 127,127,0 で枠は出ず、文字は元の色のまま）・塗りも文字も無い定義の塗りを台本で変えた（線は 127,127,0 のまま枠として出る）・非選択中の `square` だけの定義（塗りと線が普通の文字の色）（1.1・2.3〜2.5）。
- 値の誤り: 無い・多い・読めない・塗りと線の色に `default.cursor`。項目が変わらず、記録が 1 件になること（5.1〜5.8）。
- `\f[color,default.cursornotselect]` の新しい色（5.5。今の期待値 `look_font_tag_value_tests.rs` の 261 行目を直す）。
- `\f[cursorstyle,…]` の後の普通の字の番号が 0 のままであること（2.8）。流れの `\s` で別の場所へ移した字でも同じになること。
- 流れの `\s` で移った選択肢の上書きが、本文に `\s` を書いた台本と同じになること。スコープに従う箱と、箱に閉じる箱の両方で見る。移る前に `\f[cursor*]` を書き替えた選択肢は、写した値を保つこと。アンカーは空のままであること（1.7・1.8・6.2）。
- 選択肢の後の `\f`・`\c`・`\f[default]`・`\f[disable]`・台本の先頭・別のスコープ・箱への写し（1.5〜1.8）。
- 表示中にバルーンが替わったとき、上書きした項目が残り、ほかが新しい定義の値になること。替わった後に足した選択肢では、語で書いた色が新しい定義の色になること（1.9）。
- 1 行に 2 つの選択肢・2 行にまたがる選択肢・済んだ選択肢・アンカーが包む選択肢の `ChoicePaint` と区間（3.9・3.10・3.13・6.1〜6.4）。
- `check_script` の分類が 12 個のキーで `None` になること（5.9）。

### 画素（Windows・実 GPU）

- 4 つの形状 × 選択中と非選択中 × 横書きと縦書きで、塗り・枠・下線の位置と色を読み戻す。枠の内側の 1 画素と、その内側の塗りを分けて見る（7.2・3.1〜3.5・3.8）。
- 印の下線の位置と太さが、同じ文字の `\f[underline,1]` と一致すること。作者の下線の在る選択肢で線が 1 本になること（3.5・3.6）。
- マウスが離れた後の画素が、乗る前と一致すること。形状が下線の印を、面の下端の行（縦書きは左端の列）で確かめる（3.12）。
- 途中の字で、色の違う 2 つの選択肢が 1 行に在るとき、不透明度 1 の重ねが焼き分けない行と一致すること（3.11）。
- `round_seams` の今の試験の表に 2 行を足す: `\f[color,red]` の選択肢の途中で下線が 1 本につながること、線の色の違う 2 つの選択肢の下線がつながらないこと（3.5・3.10）。
- 色つきの絵文字と枠だけの印（描画方法 `nop`）が重なる行で、覚えた字の絵を使うときと使わないとき（`REUSE_OFF`）の画素が一致すること（3.1・3.8）。
- 消した空白を端に含む選択肢で、印の区間に長さ 0 の範囲が出ないこと（3.9）。
- `ChoicePaint::default()` の選択肢の行が、選択肢の無い同じ文字の行と 1 画素も違わないこと。手で走らせる前後の比べと違い、全体のテストで毎回確かめる（2.8・7.4）。
- `emo2`: 線の色が 65,0,0 なので枠が出る。`assert_hover_band` は `Band` の枠の太さで、塗りの縦の範囲を上下 1 画素ずつ狭めて比べる。

### 記録

- 定義の警告は、普通のバルーンと箱で 1 件ずつ、値の同じ解き直しで 0 件。下線の形では 0 件（4.5・7.7）。
- 台本の描画方法の縮退は、同じ指定の 2 回目で 0 件、次の台本でもう 1 件（4.6）。

## Windows で測る値

どれも仮の答えで進められ、外れても型と流れは変わらない。

| 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|
| 拡大率 1.25・1.5 で、枠の 4 辺が同じ太さに見えるか | 装置の画素へ寄せず、太さは 1 画像画素のまま | `frame_rects`（拡大率を渡して寄せる）。帯そのものは動かさない |
| 半端な位置の縁で、帯の色が枠の外側ににじむか | 気にならない（帯の全面を塗り、その上に枠を重ねる） | `line_draw` の帯の矩形を、枠が在るときだけ内側へ縮める |
| 印の下線が、面の下端と縦書きの左端で欠けないか | 作者の下線と同じ寄せで足りる | `measure_marker_strokes` の測りと `pull_window` の呼び出し |
| 非選択中の矩形が、字より先に濃く見えるのが不自然か | 不自然と判断し、字と同じ濃さにする（開発者の決め） | `mark_fading`・`bake_fade_tile` の帯の塗り先 |
| 印の下線の在る行の焼き直しの時間 | 今と同じ桁（増えるのは区間ごとの `Draw` 1 回） | 区間をまとめて 1 回で集める |

骨組みを変えうる値は見つからなかった。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces |
|---|---|---|---|
| 1.1, 1.2 | 項目ごとの上書き | 印の値・`\f` の振り分け | `ChoiceMarkerOverride::apply`・`MarkerDef::paint` |
| 1.3 | 別名は同じ項目 | 印の値 | `MarkerItem::of_suffix` |
| 1.4 | `default` で消す | 印の値 | `MarkerOverride::set` |
| 1.5 | 戻す操作 | 状態と写し | `reset_look_to`（今のまま） |
| 1.6 | `\c` で保つ | 状態と写し | `clear_content`（今のまま） |
| 1.7 | 先の選択肢を変えない | 状態と写し | `ChoiceSpan.marker` |
| 1.8 | スコープと箱 | 状態と写し | `Decoration`・`take_script`（今のまま）・`take_spans` |
| 1.9 | バルーンの替わり | 状態と写し・定義の値の解決 | `choice_paints` |
| 2.1 | 選択中の定義 | 定義の値の解決 | `ResolvedChoiceStyle::resolve` |
| 2.2 | 非選択中の定義 | 定義の読み取り・定義の値の解決 | `cursor_notselect` |
| 2.3, 2.4 | 書かれていない項目 | 定義の値の解決・印の値 | `MarkerDef` |
| 2.5 | 反転の印 | 定義の値の解決・印の値 | `MarkerFont::OnFill` |
| 2.6 | 面ごとの上書き | 定義の読み取り | `map_merged`（統合の後の表を引く） |
| 2.7 | 知らない形状 | 定義の値の解決・定義の警告 | `cursor_fallbacks` |
| 2.8 | 画素を変えない | 状態と写し・行の描き | `look_to_push`・`ChoicePaint::default` |
| 3.1, 3.3, 3.4 | 矩形と枠の有無 | 印の値・行の描き | `MarkerDef::paint`・`bands` |
| 3.2, 3.5 | 下線 | 行の描き・下線の覚え | `marker_ranges`・`collect_underlines` |
| 3.6 | 下線は 1 本 | 行の描き | `without_marked` |
| 3.7 | 文字の色の優先 | 印の値・行の描き | `MarkerRanges.text` |
| 3.8 | 枠の太さと省き方 | 印の値・行の描き | `frame_rects` |
| 3.9, 3.11 | 折り返し・途中の表示 | 定義の値の解決・行の描き | `annotate_lines`（今のまま） |
| 3.10 | 1 行に 2 つ以上 | 定義の値の解決・行の描き | `ChoiceRowSegment.paint` |
| 3.12 | 切り替えと消し残し | 下線の覚え・行の描き | `measure_marker_strokes`・`LineKey` |
| 3.13 | 済んだ選択肢 | 定義の値の解決 | `choice_paints` の `hover` |
| 3.14 | 当たりと配置を変えない | 境界の外 | `derive_hit_rows`・`line_bands`（今のまま） |
| 4.1 | 名前の受け取り | 印の値 | `MarkerMethod::parse` |
| 4.2, 4.3, 4.4 | 塗る色 | 印の値 | `MarkerMethod::fill` |
| 4.5, 4.9 | 定義の記録 | 定義の警告 | `cursor_fallbacks`・`warn_cursor_fallback` |
| 4.6 | 台本の記録 | 状態と写し | `Note::MarkerMethodFallback` |
| 4.7, 4.8 | 描画方法は矩形の中だけ | 印の値 | `MarkerDef::paint` の 3〜6 |
| 5.1, 5.2, 5.3 | 色の書き方 | 印の値 | `parse_color`・`ColorSpec::resolve` |
| 5.4, 5.5 | 選択肢の色の語 | 印の値・定義の値の解決 | `CursorText`・`MarkerDef::text_or` |
| 5.6 | アンカーの色の語 | 印の値・状態と写し | `MarkerSet::AnchorColorAsDefault` |
| 5.7, 5.8 | 値の読み方と誤り | 印の値 | `MarkerOverride::set` |
| 5.9 | `check_script` | `\f` の振り分け | `classify_font_tag`（今のまま） |
| 6.1, 6.2, 6.3 | アンカー | 定義の値の解決・状態と写し | `choice_paints` |
| 6.4 | アンカーの下線との重なり | 行の描き | `without_marked` |
| 6.5, 6.6 | 箱・縦書き | 全部の層 | 同じ道を通る |
| 7.1, 7.2, 7.3, 7.4 | テスト | テスト | Testing Strategy |
| 7.5, 7.6 | 台帳と互換の記録 | 文書 | File Structure Plan の「文書」 |
| 7.7 | 警告の文面 | 定義の警告 | `warn_cursor_fallback` |

## Open Questions / Risks

設計の話し合いで決めたこと（1〜7 は 2026-12-23、8 は 2026-12-30 の開発者の承認）。後で変えるなら、右の所だけを直す。

| # | 決め | 直す所 |
|---|---|---|
| 1 | 反転の印のバルーンで `\f[cursorcolor,…]` だけを書くと、線はバルーンの文字の色のまま枠として見える（要件の「当該の項目だけ」のとおり） | `ResolvedChoiceStyle::resolve` の反転の印の `pen` |
| 2 | 書かれていない線の色は、定義の値だけで決める（正典の書き直しに合わせて 2026-12-31 に改めた） | `ResolvedChoiceStyle::resolve` の `pen` |
| 3 | アンカーが選択肢を包むときは、中の選択肢の印が上 | `marker_ranges` と `bands` の順 |
| 4 | 途中の字では、矩形と枠は字と同じ濃さ（動かない）、下線は字と同じ濃さと動き | `line_pieces`・`bake_fade_tile` |
| 5 | バルーンが替わった後に足す選択肢では、語で書いた色を新しい定義で引き直す | `Decoration::rebase`（ほかの `\f` も一緒に変わる） |
| 6 | 変更の前の画素はリポジトリに入れず、同じ PC での前後の比べと、純粋層の表で見張る | `choice_marker_pixels_test.rs` |
| 7 | 文字の色が書かれていない選択中の印は、文字を元の色のままにする（同上） | `ResolvedChoiceStyle::resolve` の `font` |
| 8 | 流れの `\s` で別の場所へ移る選択肢は、字と同じ決まりで、移った先の今の上書きに合わせる | `state_reroute.rs` の `take_spans` |

危険:

- `ChoiceSpan`・`ChoiceRowSegment`・`ChoiceLineContent` や、それを使う `LineDraw` を直に組むか書き替えるテストが 19 本のファイルに在り、直す量が多い。そのうち `viewbox_draw_glyph_reuse_tests.rs` は 996 行で、行を増やせない。型の替わりだけのタスクを、動きを変えるタスクと分ける。
- `look.rs` は 1,000 行の直前に残る。次に触る spec（`anchor-style-canon` ほか）は、`\f` の値の解釈を別のファイルへ分けてから足す見込みである。
- 隣の行との枠の重なりは、行送りの比が 1 より小さいときに起きる。今の帯と同じで、本 spec では直さない。

# Design Document: text-typesetting

## Overview

**Purpose**: バルーンのキー `line_break` と `hanging_punctuation` で、禁則・英数字の並び・切れ目の空白・句読点のぶら下げを、バルーンの作者が選べるようにする。縦書きの句読点・括弧・長音符の字形をテストで見張る。
**Users**: 縦書きや狭いバルーンで台詞を読む人、台本とバルーンの作者、areka の開発者。
**Impact**: `areka-emo-text` の折り返しに計画の種類を 1 つ足す。キーが既定の値（`anywhere`・`none`）なら、今の 2 つの計画（`CharByChar`・`Segmented`）をそのまま通る。

折り返しの計算は「切れ目から次の切れ目まで」を 1 つの**単位**とし、単位の先頭の字で、単位の遠端を測って置くか送るかを決める。今の文節の折り返しと同じ方式で、見えている字の数に結果が左右されない。

### Goals

- 要件 2 の表・要件 3〜6 の分け方を、横書きと 2 つの縦書きで同じ計算にする。
- 字の届き方と `\C` の書き足しで、表示済みの字を動かさない。
- 既定の経路のコードと出力を変えない。

### Non-Goals

- 縦中横・字の向き・括弧の詰め（`text-combine-upright`）、ルビ・字間（`text-ruby`）、行の中の画像（`balloon-inline-image`）。
- 字間の調整、ハイフネーション、欧文・日本語以外の単語の区切り（ハングルやキリル文字は、要件 2.2 のとおり字の間を切れ目にする）。

## Boundary Commitments

### This Spec Owns

- 2 つのキーの転記・値の型・解決・警告。
- 字の分類の表と、隣り合う 2 字の間が切れ目かの判定（`kinsoku.rs`）。
- 字の列から単位と文節の列を作る計算（`typeset_plan.rs`）と、それを使う配置の腕（`layout_scan_typeset.rs`）。
- 収まらず表示しない空白を、配置の結果でどう表すかの決まり（空文字・送り幅 0 の字）。
- `TextItem::Seam` が単位をどう切るかの決まり（「つなぎ目の決まり」の節）。
- 縦書きの字形の画素のテスト。

### Out of Boundary

- `wordwrappoint`・`validrect` の解決、`\n`・`\_l`・スクロール・表示の時刻の計算。
- BudouX の区切りの中身。使うのは区切りの位置だけで、呼ぶのは今と同じく `segment.rs` だけにする。
- `TextItem` の種類と、`Seam` を作る側（`state_append.rs`）。どちらも変えない。
- 同梱のバルーンの定義（11.5）。

### Allowed Dependencies

- 依存の向きは `areka-parsers` → `wrap`（値）→ `kinsoku`（表）→ `typeset_plan`（計画）→ `layout`（配置）→ `lookahead` → `actor*`（結線）。左の部品は右の部品を参照しない。`typeset_plan` は `segment` と `state` も参照してよい。
- 新しい外部クレートは足さない。`unicode-linebreak` は設計時の照合にだけ使い、製品にもテストにも入れない。
- 新しい純粋層のファイルは `windows` 系の名前を参照しない。

### Revalidation Triggers

- `TextItem` に種類を足す、または `Seam.tail` の要素の型を変える（`text-ruby`・`balloon-inline-image`・`text-combine-upright` が当たる）。
- 字の送り幅の測り方を変える（字間・括弧の詰め）。単位の遠端と配置の両方に、同じ測り方を効かせる必要がある。
- 「行の字を順に数えた番号＝字の通し番号」の前提を変える。
- 切れ目の表か、空白を消す決まりを変える。

## Architecture

### Existing Architecture Analysis

- 折り返しの判定は `layout_scan_glyph.rs` の ③ の 1 か所にあり、`WrapPlan` で分かれる。判定の後に、必ず絶対上限の判定 ③' を通る。
- 1 字ずつの折り返しでも、区間の全文は `TalkLookahead` に届いている。使っていないだけである。
- `annotate_lines`・`fill_line_ink`・`line_fades` は、行の字を順に数えた番号を字の通し番号とみなす。消した空白を列から抜くと、後ろの字の装飾と選択肢がずれる。
- 既存のテストは `arrange_lines` の引数、`TalkLookahead::basis` の引数と答え、`BreakMemo` の欄、`BalloonModel::new` の引数を直に使う。11.2 を守るため、この 4 つの形は変えない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Parse[balloon parse and model] --> Values[wrap Typesetting]
    Values --> Resolved[ResolvedBalloonText]
    Values --> Note[note_typesetting_declarations]
    Resolved --> Arrange[actor_arrange]
    Kinsoku[kinsoku table] --> Plan[typeset_plan]
    Segment[segment run_starts] --> Plan
    Lookahead[lookahead full text] --> Arrange
    Plan --> Lookahead
    Plan --> Arrange
    Arrange --> Layout[layout WrapPlan]
    Layout --> OldArm[CharByChar and Segmented]
    Layout --> NewArm[layout_scan_typeset]
    NewArm --> Lines[PositionedLine]
    Lines --> Readers[choice fade ink draw]
```

**決めたこと**（番号は `research.md` 7 節の項目）

| 項目 | 決定 | 理由 |
|---|---|---|
| 1 計算方法 | 単位の先決め（4.1 節の ⓐ） | 「あふれたら最後の切れ目まで戻る」計算と同じ結果になる（使い捨てのモデルで約 5.7 万例を比べ、差は 0） |
| 2 置き場所 | 案 C。本番の新しいファイルは 4 本（表・計画・配置の腕・`arrange_lines` の移し先） | 既定の経路を触らず、測り方は共有する |
| 3 表 | 手書き。字の範囲ではなく一覧を `match` で持つ | 要件の表はどのクレートの答えとも違う |
| 4 文節との 2 段 | 計画が「文節の列」と「単位の列」を別に持つ。境の移動は計画を作るときに 1 回だけ行う | 配置の腕は境の決まりを知らなくて済む |
| 5 BudouX の空白 | 専用の処理を作らない。空白の前は切れ目でないので、要件 3.2 の移動で境が空白の後ろへ移る | 決まりが 1 つで済む |
| 6 消した空白 | 空文字・送り幅 0 の字として、前の行の末尾に残す | 通し番号がずれず、行の文字列に空白が入らないので下線も伸びない |
| 7 ぶら下げと `tail` | 単位に「末尾の字がぶら下げの対象か」を持たせ、`tail` の字も含めて決める | 要件 8.3 |
| 8 覚えた計画 | `Section` に欄を足し、設定（`TypesetRule`）を鍵として一緒に持つ。違えば作り直す | 設定だけが変わると、同じ区間に違う計画が要る |
| 9 全文が無いとき | 配置のたびに全部作り直す。覚えは持たない | 本番ではまれで、字数に比例する軽い計算である。後ろだけ直す仕組みは食い違いを生みやすい |
| 10 値の持ち方 | 1 つの束 `Typesetting { line_break, hanging }` を、`wrap` と並ぶ 1 つの欄に置く | 2 つのキーは独立に働くが、どちらかが既定でなければ新しい経路に入るので、判定を 1 か所にできる |
| 11 警告 | 同じ形の関数を `wrap.rs` に分け、呼ぶ所は `note_direction_declarations` と同じ 2 か所にする | 書字方向の矛盾の判定と混ざらない |
| 12 字形の判定 | 案ア（墨の位置と縦横比）。游ゴシック 40px | 「字形の見張り」の節 |
| 13 `actor_present.rs` の空き | `arrange_lines` を `actor_arrange.rs` へ移し、`actor_present.rs` から再公開する | 約 70 行空く。既存の参照は変わらない |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 解析 | `areka-parsers` | 2 つのキーの生の文字列を写す | 既存の `with_*` の形 |
| 文字の層 | `areka-emo-text`・`budouy` 0.2.2 | 判定・計画・配置 | 依存は増えない |
| 描画 | DirectWrite（既存） | 変更なし | 新しい呼び出しは無い |

## File Structure Plan

行数は 2026-12-23 の実測と、足した後の見込み。

### 新しいファイル（`crates/areka-emo-text/`）

```
src/
├── kinsoku.rs                      # 字の分類と、2 字の間が切れ目かの判定（表の全部）
├── kinsoku_tests.rs                # 表の行 × 3 つの値、英数字の並び、空白をはさむ対
├── typeset_plan.rs                 # 字の列 → 単位と文節の列。Seam の処理と境の移動
├── typeset_plan_tests.rs           # 境の移動・Seam・空白・ぶら下げの印
├── layout_scan_typeset.rs          # 配置の腕（layout_scan.rs の子）
├── layout_typeset_tests.rs         # 追い出し・長い並び・空白・\n・\_l・3 つの書字方向
├── layout_typeset_hang_tests.rs    # ぶら下げと、禁則・空白・文節との組み合わせ
├── layout_typeset_seam_tests.rs    # \C の全数検査
├── actor_arrange.rs                # actor_present.rs から移す arrange_lines
├── actor_typeset_tests.rs          # 分かれて届く台本・全文なし・設定の変更・選択肢・箱
└── actor_typeset_warn_tests.rs     # 警告の件数と文言
tests/
├── vertical_glyph_form_readback_test.rs    # 縦書きの字形の見張り
└── typeset_drop_space_readback_test.rs     # 消した空白の下線と、ぶら下げた字の欠けの画素
```

`areka-parsers`: `src/balloon/typesetting_tests.rs`（転記のテスト）。

### 変えるファイル

| ファイル（`crates/areka-emo-text/src/`） | 行数 | 変える所 |
|---|---|---|
| `wrap.rs` | 177 → 約 330 | 値の型・解決・警告の関数 |
| `segment.rs` | 748 → 約 765 | 1 続きの字の区切りの頭を返す `run_starts` を足す |
| `layout.rs` | 629 → 約 640 | `WrapPlan::Typeset`、「未実装」とした説明 |
| `layout_scan.rs` | 532 → 約 540 | 欄 `line_full`、子の宣言、「未実装」とした説明 |
| `layout_scan_glyph.rs` | 199 → 約 215 | ③ に腕を 1 つ足す |
| `layout_line_ops.rs` | 118 → 約 145 | 遠端の計算から「最後の 1 字の手前まで」も返す `unit_extent` |
| `layout_styled.rs` | 191 → 約 195 | `fill_line_ink` が空文字の字を測らず、番号だけ進める |
| `choice.rs` | 791 → 約 797 | `annotate_lines` が、空文字の字だけの範囲を出さない |
| `actor_fade.rs` | 150 → 約 154 | 空文字の字を途中の字に入れない |
| `viewbox_draw_decoration.rs` | — | `style_runs_into` が長さ 0 の区間を作らない |
| `lookahead.rs` | 394 → 約 450 | `typeset_basis` と `Section` の欄 |
| `actor.rs` | 888 → 約 892 | `ResolvedBalloonText` の欄 `typesetting` |
| `actor_present.rs` | 962 → 約 895 | `arrange_lines` を移し、再公開する |
| `actor_decoration.rs`・`actor_attach.rs`・`actor_box.rs` | 360・430・582 → 各 +2〜15 | 解決と警告の呼び出し |
| `region.rs`・`region_inline_limit_tests.rs` | 468・— | `region.rs` の説明だけ直す。テストの説明文の「未実装」は 11.2 により残す |
| `lib.rs` | 702 → 約 745 | 宣言と一覧。純粋層の数は 122 → 131、除外の一覧に `actor_typeset_*` の 2 本 |

ほかに `crates/areka-parsers/src/balloon/model.rs`（828 → 約 864）・`parse.rs`（259 → 約 264）・`mod.rs`、`doc/COMPAT_ARCHITECTURE.md` §8。実機の記録は `.kiro/specs/text-typesetting/verification/real-machine.md` に置く。

## 字の分類と切れ目の判定（`kinsoku.rs`）

| Field | Detail |
|---|---|
| Intent | 1 つの字の分類と、隣り合う字の間が切れ目かを答える |
| Requirements | 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 4.1, 4.2, 4.3, 4.4, 4.5, 4.7 |

```rust
pub(crate) struct CharTraits { row: Row, kind: RunKind }
pub(crate) fn traits_of(cluster: &str) -> CharTraits;
/// `at` は 1..traits.len()。`rule` は Anywhere でないこと（呼び手が分ける）。
pub(crate) fn may_break(traits: &[CharTraits], at: usize, rule: LineBreakRule) -> bool;
pub(crate) fn is_hanging_mark(cluster: &str) -> bool;
```

- `Row` は要件の表の行（下の一覧）、`RunKind` は英数字の並びの中での役目（字母・数字・引用符・`-`・`/`・そのほかの記号・`’`・通貨と符号・なし）を表す。1 字が両方を持つ（`,` はイであり、並びの記号でもある）。
- 装飾・書字方向は引数に無いので、2.4・2.5 は型で保たれる。
- 1 つの見た目の字は先頭の符号で分類する。ただし、先頭が半角の英数字・記号で、組の中に U+FE0F か U+20E3 があるもの（`1️⃣`）は、普通の字とする。

### 字の一覧

照合したデータは、JLReq の文字クラス表（`w3c/jlreq`）、CSS Text の草案（`w3c/csswg-drafts`）、`unicode-linebreak` 0.1.5 の Unicode 15.0 のデータ、東アジアの字幅（Unicode 15.1）である。どれも作業用の場所で機械的に取り出した。

| 行 | 選び方 | 字（符号） |
|---|---|---|
| ア | JLReq cl-02 と、UAX #14 の CL・CP のうち字幅が F・W・H の字の和から、イを除く（39 字） | `)` 0029 `]` 005D `}` 007D `»` 00BB `’` 2019 `”` 201D 〉 232A ⦆ 2986 `〉` 3009 `》` 300B `」` 300D `』` 300F `】` 3011 `〕` 3015 `〗` 3017 `〙` 3019 `〛` 301B `〞` 301E `〟` 301F `）` FF09 `］` FF3D `｝` FF5D `｠` FF60 `｣` FF63／縦書き用と小さい形: FE11 FE12 FE18 FE36 FE38 FE3A FE3C FE3E FE40 FE42 FE44 FE48 FE5A FE5C FE5E |
| イ | 要件の表の 8 字と、要件 6.7 が挙げる残りの 5 字（13 字） | `,` 002C `.` 002E `、` 3001 `。` 3002 `，` FF0C `．` FF0E `｡` FF61 `､` FF64／060C 06D4 FE50 FE51 FE52 |
| ウ | 要件の表（5 字） | `!` 0021 `/` 002F `:` 003A `;` 003B `?` 003F |
| エ | JLReq cl-01 と、UAX #14 の OP のうち字幅が F・W・H の字の和（36 字） | `(` 0028 `[` 005B `{` 007B `«` 00AB `‘` 2018 `“` 201C 〈 2329 ⦅ 2985 `〈` 3008 `《` 300A `「` 300C `『` 300E `【` 3010 `〔` 3014 `〖` 3016 `〘` 3018 `〚` 301A `〝` 301D `（` FF08 `［` FF3B `｛` FF5B `｟` FF5F `｢` FF62／縦書き用と小さい形: FE17 FE35 FE37 FE39 FE3B FE3D FE3F FE41 FE43 FE47 FE59 FE5B FE5D |
| オ | 要件の表（2 字・同じ字どうしだけ） | `—` 2014 `―` 2015 |
| カ | 要件の表（2 字） | 00A0 2060 |
| キ | UAX #14 の CJ の全部（60 字）と、単独の濁点・半濁点 4 字 | ひらがな 3041 3043 3045 3047 3049 3063 3083 3085 3087 308E 3095 3096／カタカナ 30A1 30A3 30A5 30A7 30A9 30C3 30E3 30E5 30E7 30EE 30F5 30F6／`ー` 30FC／31F0〜31FF（16 字）／半角 FF67〜FF70（10 字）／1B132 1B150 1B151 1B152 1B155 1B164 1B165 1B166 1B167／`゛` 309B `゜` 309C `ﾞ` FF9E `ﾟ` FF9F |
| ク | 要件の表（6 字） | `々` 3005 `〻` 303B `ゝ` 309D `ゞ` 309E `ヽ` 30FD `ヾ` 30FE |
| ケ | 要件の表（10 字） | `‼` 203C `⁇` 2047 `⁈` 2048 `⁉` 2049 `・` 30FB `！` FF01 `：` FF1A `；` FF1B `？` FF1F `･` FF65 |
| コ・サ | 要件の表（2 字） | `‥` 2025 `…` 2026 |
| シ（後置） | UAX #14 の PO のうち字幅が A・F・W（CSS の定義のとおり・10 字） | `°` 00B0 `‰` 2030 `′` 2032 `″` 2033 `‵` 2035 `℃` 2103 `℉` 2109 `﹪` FE6A `％` FF05 `￠` FFE0 |
| シ（前置） | UAX #14 の PR のうち字幅が A・F・W（CSS の定義のとおり・9 字） | `¤` 00A4 `±` 00B1 `€` 20AC `№` 2116 `﹩` FE69 `＄` FF04 `￡` FFE1 `￥` FFE5 `￦` FFE6 |
| ス | 要件の表（2 字） | `‐` 2010 `–` 2013 |
| セ | 要件の表（3 字） | `〜` 301C `゠` 30A0 `～` FF5E |

- **ア・イ・ウ・エ・オ・カ・サは、3 つの値で同じ答え（禁止）になる**。だから `︑`（FE11）のような字がアとイのどちらに入っても結果は変わらない。
- **英数字の並びの字**: U+0021〜U+007E、字母（A〜Z・a〜z・U+00C0〜U+024F から `×` 00D7 と `÷` 00F7 を除く・U+1E00〜U+1EFF）。`’` は両隣が字母のときだけ並びに入る。
- **通貨と符号**（4.3）: 並びの中の `-` `+` `$` に加え、`£` 00A3 `¥` 00A5 `±` 00B1 `€` 20AC。
- **全角の字**（スの `loose` の条件）: 分類がキか普通の字で、U+2E80〜U+A4CF・U+AC00〜U+D7A3・U+F900〜U+FAFF・U+FF01〜U+FF9F・U+1F300〜U+1FAFF・U+20000〜U+3FFFF に入るもの。
- **入れない字**: `〼` 303C、`⋯` 22EF、`‽` 203D、縦書き用の `︕` `︖` `︙`、`㎏` などの組み文字、欧文と数学だけで使う括弧（字幅 N・Na）。要件の表の閉じた行に無いか、`など` の資料の範囲の外なので、普通の字として扱う。

### 判定の順

`a`・`b` は切れ目の候補の前後の字。上から順に当て、最初に当たった行で決める。

| 順 | 条件 | 答え |
|---|---|---|
| 1 | `b` が半角の空白 | 切らない（空白は前の字に付ける） |
| 2 | `a` が半角の空白で、`b` がカ | 切らない |
| 3 | `a` が半角の空白 | 空白の列の手前の字と `b` の対が、ア・イ・ウ・エに当たれば切らない。当たらないか、手前の字が無ければ切る |
| 4 | `a` か `b` がカ、`b` がア・イ・ウ、`a` がエ | 切らない |
| 5 | `a` か `b` が `"` か `'` | 切らない |
| 6 | `a` が `’` で、その前と `b` が字母 | 切らない |
| 7 | 両方が並びの字 | `a` が `-` で前と `b` が字母なら切る。`a` が `/` で、前と `b` の両方が数字ではないなら切る。ほかは切らない |
| 8 | `a` が通貨と符号で、`b` が半角の数字 | 切らない |
| 9 | 両方が同じダッシュ | 切らない |
| 10 | `b` がリーダー | `a` もリーダーで、値が `loose` のときだけ切る |
| 11 | `b` がス | 値が `loose` で、`a` が全角の字のときだけ切る |
| 12 | `b` がシの後置・キ・ク・ケ、または `a` がシの前置 | `loose` だけ切る |
| 13 | `b` がセ | `strict` 以外で切る |
| 14 | そのほか | 切る |

例（`normal`）: `well-|known`、`and/|or`、`https://|ex.com/|a`、`10-20`、`don’t |stop`、`今|日|は |well-`、`¥1,000|円`、`『本』」|だ`。

## 単位と文節の計画（`typeset_plan.rs`）

| Field | Detail |
|---|---|
| Intent | 字の列と設定から、配置が先決めする単位と文節の列を作る |
| Requirements | 3.1, 3.2, 3.3, 4.6, 5.1, 6.7, 6.8, 6.9, 6.10, 7.1, 7.3, 8.1, 8.2, 8.3, 8.6, 8.7, 8.9 |

```rust
pub struct TypesetRule { pub wrap: WrapMode, pub typesetting: Typesetting }   // Copy + Eq。覚えの鍵
pub(crate) struct Unit {
    start: usize,   // 先頭の字の通し番号
    body: usize,    // 末尾の空白を除いた字数（tail の字も数える。0 は空白だけの単位）
    hang: bool,     // body の最後の字をぶら下げてよい
    run: bool,      // body に英数字の並びの字がある（要件 4.6）
}
pub struct TypesetPlan { phrases: Vec<Unit>, units: Vec<Unit>, drop_spaces: bool }

pub fn typeset_plan(items: &[TextItem], rule: TypesetRule) -> TypesetPlan;
impl TypesetPlan {
    fn phrase_at(&self, serial: usize) -> Option<Unit>;
    fn unit_at(&self, serial: usize) -> Option<Unit>;
    fn may_hang(&self, serial: usize) -> bool;   // serial が、hang の付いた単位の body の最後の字か
}
```

作り方:

1. 字の列を、`\n`・`\_l`・`Seam` で**ひと続き**に分ける。`Seam` で終わるひと続きは、後ろに `tail` をつなぐ。
2. ひと続きごとに切れ目を求める。`anywhere` では全部の字の間を切れ目にする。
3. 切れ目から次の切れ目までを単位にする。`anywhere` 以外では、末尾の空白を `body` から外す（`drop_spaces` が真）。
4. `hang` は、`allow-end` で `body` の最後の字が要件 6.7 の句読点なら真にする。単位の後ろはいつも切れ目なので、6.8 の条件は自然に満たされる。
5. 文節の折り返しが有効なら、`segment::run_starts` で境を求め、下の決まりで移してから文節の列にする。無ければ `phrases` は空にする。
6. 通し番号を持つ字で始まらない単位と文節（`tail` の中で始まるもの）は捨てる。

**不変条件**: 文節の境はいつも単位の境でもある。単位は 1 つのひと続きを越えない。同じ字の列と同じ設定なら、同じ計画になる。

### 文節の境の移動（要件 3.2）

`anywhere` では移さない。ほかの値では、境が切れ目なら動かさず、切れ目でなければ次のように移す。

- 境の直前の字（間の空白は飛ばす）がエかシの前置なら、手前で最も近い切れ目へ移す。
- それ以外は、後ろで最も近い切れ目へ移す。
- ひと続きの頭か終わり（`Seam` の手前では `tail` の終わり）まで切れ目が無ければ、その境は無くなる。
- 移した先が同じになった境は 1 つにまとめる。前後が入れ替わったときも、並べ直して重なりを除くだけでよい（どれも切れ目だからである）。

BudouX の答えを使って追った結果（`|` が境）:

| 台詞 | 元の境 | `normal` で移した後 |
|---|---|---|
| `イイジャン！‥‥ええと、` | `イイジャン！\|‥‥ええと、` | `イイジャン！‥‥\|ええと、` |
| `今日は well-known な「本」です。` | `今日は\| well-known な\|「本」です。` | `今日は \|well-known な\|「本」です。` |
| `「「え？」」と、（笑）` | `「\|「え？」」と、\|（笑）` | `「「え？」」と、\|（笑）`（手前に切れ目が無く、境が無くなる） |
| `5‰と10％と℃` | `5‰と\|10％と\|℃` | `5‰と\|10％と℃`（後ろに切れ目が無く、境が無くなる） |
| `人々がヽ(´ー｀)ノと` | `人々が\|ヽ(´ー｀)ノと` | `人々がヽ\|(´ー｀)ノと` |

`loose` では `‥` と `‥` の間が切れ目なので、1 つ目の境は `イイジャン！‥|‥ええと、` へ移る。表のコが `loose` で「可」と定めるとおりの結果である（未決事項 3）。

## 配置の腕（`layout_scan_typeset.rs`）

| Field | Detail |
|---|---|
| Intent | 計画に従って、1 字ごとに「置く・行を送ってから置く・表示しない」を決める |
| Requirements | 3.1, 3.3, 3.4, 3.5, 3.6, 4.6, 5.1, 5.2, 5.3, 5.4, 5.5, 6.4, 6.5, 6.6, 6.9, 6.11, 8.1, 8.2, 8.4, 8.5, 8.8, 9.5 |

```rust
// layout.rs
pub enum WrapPlan<'a> { CharByChar, Segmented(&'a SegmentPlan), Typeset(&'a TypesetPlan) }
// layout_scan_typeset.rs（`WrapPlan::Typeset` のときだけ呼ぶ）
enum Placement { Stay, Feed, Drop }
fn typeset_placement(&mut self, plan: &TypesetPlan, text: &str, advance: f32) -> Placement;
// layout_line_ops.rs
struct UnitExtent { before_last: f32, end: f32 }   // 配置と同じ順の足し算
```

`limit = min(soft, hard)`（折り返し基準と絶対上限の近い方）とする。**単位が位置 `p` から入る**とは、`end <= limit`、または「`hang` が真で、`before_last <= limit` かつ `end <= hard`」のことである。`end` は `body` までを測り、末尾の空白を含めない。

```mermaid
flowchart TD
    A[字が来る] --> B{先決めした残りがあるか}
    B -- ある --> Stay[置く]
    B -- 無い --> C{半角の空白か}
    C -- はい --> D{行が空 または 入って 印も無い}
    D -- はい --> Stay
    D -- いいえ --> Drop[表示しない 印を立てる]
    C -- いいえ --> E{印が立ち 行に字があるか}
    E -- はい --> F[行を送り 行頭から判定する]
    E -- いいえ --> G[今の位置から判定する]
    F --> H{文節が入るか}
    G --> H
    H -- 入る --> Reserve[残りを先決めする]
    H -- 行頭からなら入る --> Feed[行を送って先決めする]
    H -- 入らない --> I{単位が入るか}
    I -- 入る --> Reserve
    I -- 行頭からなら入る --> Feed
    I -- 入らず 英数字の並びを含まない --> J[行を送り 1 字ずつ置く]
    I -- 入らず 英数字の並びを含む --> K[今の位置から 1 字ずつ置く]
```

- 「行を送る」は、どの場合も今の行に字があるときだけ行う。`\_l` の直後のように行が空なら、その位置から 1 字ずつ置く（今の長い文節と同じ。3.4・3.5）。
- **1 字ずつ置く**ときは、字の遠端が `limit` を超えたら行を送る。ただし `may_hang` の字は、手前が `limit` 以内で遠端が `hard` 以内なら置く。単位の途中の字には先頭の判定が無いので、この枝に落ちる。
- **表示しない空白**は、`text` が空文字、送り幅が 0、位置が今の行末の字として今の行に足す。通し番号は 1 つ進める。行の丈には数えず、③' も通さない。表示の時刻の計算には触れない（5.5）。
- 印（`Scan` の欄 `line_full`）は、空白でない字を置くとき、または行が空のときに消す。だから `\n`・`\_l` の後ろへは持ち越さず、`Seam` は越えて持ち越す（8.8）。
- 収まる空白は、行末でも今と同じ幅で置く。
- ③' はそのまま残し、最後に絶対上限を守る。

### 手で追った例

幅は全角を 1 とし、断りの無いものは `normal`・ぶら下げなし。`/` は行の境。

| 場合 | 入力と幅 | 結果 |
|---|---|---|
| 要件 11.4・文節 | `イイジャン！‥‥ええと、`・9 | `イイジャン！‥‥`/`ええと、` |
| 同・1 字ずつ | 同上 | `イイジャン！‥‥え`/`えと、` |
| 同・`anywhere` | 同上 | 文節: `イイジャン！`/`‥‥ええと、`。1 字ずつは上の行と同じ |
| `ー` の前 | `それはコーヒーだよ`・5 | `それはコー`/`ヒーだよ` |
| `「` の後 | `彼は「コーヒー」と言う`・3 | `彼は`/`「コー`/`ヒー」`/`と言う` |
| BudouX の空白 | `今日は well-known な「本」です。`・8・文節 | `今日は `/`well-known な`/`「本」です。` |
| 1 行に入らない文節 | 同上・6 | `今日は well-`/`known な`/`「本」です。` |
| 英文 | `The quick brown fox jumps`・5.5 | `The quick `/`brown fox `/`jumps` |
| 長すぎる並び | `価格は0123456789円`・8 | `価格は0123456789`/`円`。幅 4 の `0123456789」` は `01234567`/`89」` |
| 長すぎる記号の列 | `あ。。。。。。い`・3 | `あ。。`/`。。。`/`。い`（全体が 1 つの単位） |
| 空白と閉じ括弧 | `ああ 」い`・2.5 | `あ`/`あ 」`/`い`（`あ 」` が 1 つの単位）。幅 2 では単位が 1 行に入らず `あ`/`あ `/`」い`（3.4） |
| ぶら下げ | `あい。うえ`・基準 2・上限 3 | `あい。`/`うえ`。上限 2.5 なら `あ`/`い。`/`うえ` |
| ぶら下げと禁則 | `あい。」うえ`・2・3 | `あ`/`い。`/`」う`/`え`（`い。」` は 1 行に入らない）。`anywhere` なら `あい。`/`」う`/`え` |
| ぶら下げと空白 | `あい。 うえ`・2・3 | `あい。`/`うえ`（空白は消す） |
| ぶら下げは 1 字 | `あい。。うえ`・2・3・`anywhere` | `あい。`/`。う`/`え` |
| 文節の末尾 | `今日はいい天気です。明日も`・9・10・文節 | `今日はいい天気です。`/`明日も` |

使い捨ての Python のモデルに乱数の台詞を流し、次を確かめた。製品のコードではないので、同じ確かめを Rust のテストに移す。

- 切れ目まで戻る素朴な計算との差: 57,436 例で 0。
- 見える字の数を 1 つずつ増やしたときに動いた字: 206,016 通りで 0。
- つなぎ目を任意の位置に置いて書き足したときに動いた字: 0。絶対上限を超えた字: 0。
- `anywhere` でぶら下げが起きない条件での、今の 2 つの計画との差: 0。

## つなぎ目の決まり（`TextItem::Seam` が単位を切る形）

後に続く `text-ruby`・`balloon-inline-image`・`text-combine-upright` は、この節に従う。

### 本 spec の単位の切れ方

1. **つなぎ目は必ず切れ目である**。前後の字が何であっても、表を引かない。単位・文節・英数字の並びはつなぎ目で終わり、足した字は新しい単位で始まる（8.4・8.5・8.6・8.7・8.9）。
2. **残った側は、切る前の長さで測る**。計画は `tail` をつないだ字の列から作るので、単位の `body`・`hang`・`run` も、移した文節の境も、切る前と同じになる。だから同じ所で行が分かれる（8.3）。`tail` の字は通し番号を持たず、置かれない。
3. **先決めした残りはつなぎ目で捨てる**。`layout_scan.rs` の `Seam` の腕（`seg_remaining = 0`）をそのまま使う。
4. **消した空白の印はつなぎ目を越える**。残った側の末尾で空白を消していれば、足した字は次の行から始まる。

| 残った字 ＋ `tail` | 足した字・幅 | 結果 |
|---|---|---|
| `あいうす` ＋ `。` | `です`・4 | `あいう`/`すです`（`す` は動かない） |
| `あいうえ` | `。だ`・4・上限 5・ぶら下げ | `あいうえ。`/`だ` |
| `あいうえ` | `」だ`・同じ条件 | `あいうえ`/`」だ` |
| `あいう。`（ぶら下げ済み・3 と 4） | `。え` | `あいう。`/`。え`（2 字目はぶら下げない） |
| `値は12` ＋ `3` | `456円`・4 | `値は12`/`456円` |
| `イイジャン！` ＋ `‥‥ええと、` | `はい`・9・文節 | `イイジャン！はい`（境は `tail` の中へ移っている） |
| `ab` | ` い`・1 | `ab`/`い`（空白は消す） |

### 後の spec が使う口

口は **`typeset_plan.rs` の中で `TextItem` の列を `CharTraits` の列へ写す 1 つの関数**（`collect_run`）である。`TextItem` を `_` を使わずに場合分けし、種類を足すとコンパイルが通らなくなるようにする。後の spec が決めて書くことは次の 4 つに限る。

| 決めること | 守ること |
|---|---|
| 自分の項目の前後の分類 | 新しい分類を足さずに済むなら、普通の字（前後とも切れ目）を使う。`balloon-inline-image` の画像 1 つはこれで足りる |
| 自分の項目の中で切ってよいか | 1 つの項目の中は切れ目にしない。親文字のように字が続く項目は、字の間を「切らない」とする印を `collect_run` で足す |
| `tail` に何を残すか | `tail` の要素（今は字と装飾番号の組）で幅を測れない項目は、`tail` の要素の型を広げる。測れない要素を黙って落としてはいけない（残った字が動く） |
| 幅の測り方 | 単位の遠端（`unit_extent`）と配置が、同じ関数で同じ順に足す |

つなぎ目は項目と項目の間にだけ入る。1 項目が 1 つの表示単位なら、つなぎ目がその途中に入ることはない。字ごとに現れる項目の途中に入ったときも、上の 1〜4 がそのまま当てはまる。

## 値と警告（`wrap.rs`・`areka-parsers`）

| Field | Detail |
|---|---|
| Intent | キーの生の値を写し、値の型へ解き、読めない値を 1 件だけ知らせる |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 6.1, 6.2, 6.3, 6.10 |

```rust
// areka-parsers: BalloonModel
fn with_line_break_raw(self, raw: Option<String>) -> Self;         fn line_break_raw(&self) -> Option<&str>;
fn with_hanging_punctuation_raw(self, raw: Option<String>) -> Self; fn hanging_punctuation_raw(&self) -> Option<&str>;

// wrap.rs
pub enum LineBreakRule { Anywhere /* 既定 */, Loose, Normal, Strict }
pub enum HangingPunctuation { None /* 既定 */, AllowEnd }
pub struct Typesetting { pub line_break: LineBreakRule, pub hanging: HangingPunctuation }
impl Typesetting {
    pub fn resolve(model: &BalloonModel) -> Typesetting;   // 記録しない。読めない値は既定にする
    pub fn is_default(self) -> bool;                       // 真なら今の経路
}
pub(crate) struct TypesettingDecl { /* 2 つの生の値 */ }
pub(crate) fn note_typesetting_declarations(model: &BalloonModel, previous: Option<&TypesettingDecl>);
```

- 優先順は `parse.rs` の 2 層の合わせに任せる。箱は `areka-emo-compose` が同じ `parse` を呼ぶので、変更は要らない（1.5）。
- 警告は、前が無いか生の値が違うときに、キーごとに 1 件出す。本体側・相方側は `actor_attach.rs` の `remember_inputs`、箱は `actor_box.rs` の `set_box_layout`（前を渡さない）が呼ぶ。`remember_inputs` に渡す前の宣言は、書字方向と合わせて 1 つの組にし、引数の数を増やさない。
- `ResolvedBalloonText` の欄 `typesetting` は `PartialEq` で比べられる。値が変わると登録し直しと配置の覚え（`FrameMemo`）が外れ、折り返し直す（1.6）。

## 全文への接続（`actor_arrange.rs`・`lookahead.rs`）

| Field | Detail |
|---|---|
| Intent | 設定に応じて、今の経路か新しい計画かを選び、全文があれば全文で計画する |
| Requirements | 1.3, 1.6, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 11.1 |

```rust
impl TalkLookahead {
    /// 全文が使えるなら、全文とその計画。使えなければ None（場所と区間ごとに 1 件だけ warn）。
    fn typeset_basis(&mut self, place: &PlaceKey, arrived: &ActorTextState, rule: TypesetRule)
        -> Option<(&ActorTextState, &TypesetPlan)>;
}
```

- `arrange_lines` は `typesetting.is_default()` なら今の場合分けをそのまま通す。そうでなければ `typeset_basis` に聞き、`None` なら届いた字で `typeset_plan` を作る。1 字ずつの折り返しも、この道では全文を使う（7.2）。
- `Section` に `typeset: Option<(TypesetRule, TypesetPlan)>` を足す。鍵が今の設定と違えば作り直す。今の `plan` は字の列だけで決まるので、鍵は要らない。先渡しの列が無くて全文が残ったまま面を切り替えたときも、これで古い計画を使わない。
- 全文が使えるかの判定と、記録済みの印は `basis` と共有する。`basis` の文言は変えず、新しい道では「禁則・ぶら下げで区間の全文を使えない」という文で記録する。
- 全文が無いときは、後から届いた字で単位が伸び、表示済みの字の行が変わりうる。要件 7.4 が許す範囲である。

## 表示しない空白を読む側

| 読む所 | 空文字の字の扱い |
|---|---|
| `inline_marker::line_text_into` | 変更なし。行の文字列に何も足さないので、下線もアンカーの線も伸びない |
| `viewbox_draw_decoration::style_runs_into` | 長さ 0 の区間を作らない。DirectWrite に長さ 0 の範囲を渡さずに済む |
| `layout_styled::fill_line_ink` | 測らず、通し番号だけ進める |
| `actor_fade::line_fades` | 途中の字に入れない |
| `choice::annotate_lines` | 範囲がその行で空文字の字だけなら、範囲を出さない（9.3） |
| `choice::glyph_cells` | 変更なし。送り幅 0 を今も除いている |

空文字の字は既定の経路に現れないので、これらの分岐は既定の表示に影響しない。ぶら下げた句読点は普通の字として行に入り、押せる範囲・帯・行の矩形に自動で含まれる（9.1・9.2・9.4）。

## 縦書きの字形の見張り

| Field | Detail |
|---|---|
| Intent | 縦書き用の字形でなくなったら失敗する画素のテスト |
| Requirements | 10.1, 10.2, 10.3, 10.4, 10.5 |

`tests/vertical_glyph_form_readback_test.rs` に、字 1 つを描いて墨の外接の矩形を取り、判定の関数 `is_vertical_form(字, 墨の矩形, 字の枠) -> Result<(), String>` に渡すテストを置く。書体は游ゴシック、大きさは 40px（墨の線が太くなり、端の丸めの影響が小さい）。書体が無ければ失敗にする。

| 字 | 縦書き用と判定する条件（仮） | 横書きの絵で期待する結果 |
|---|---|---|
| `、` `。` | 墨の中心が字の枠の右上の 4 分の 1 | 左下なので「違う」 |
| `ー` | 墨の高さが幅の 2 倍以上 | 横長なので「違う」 |
| `（` `）` | 墨の幅が高さの 2 倍以上 | 縦長なので「違う」 |
| `「` | 墨が字の枠の下半分にあり、幅が高さの 1.2 倍以上 | 上側にあり縦長なので「違う」 |
| `」` | 墨が字の枠の上半分にあり、幅が高さの 1.2 倍以上 | 下側にあり縦長なので「違う」 |

- 2 つの縦書きで全部の字を判定し、失敗の文に字と書字方向を入れる。横書きの絵を同じ関数へ渡し、全部の字で「違う」になることも確かめる。
- 既存の `decoration_readback/vertical.rs` は変えない。
- 横書き用の字形を 90 度回した絵は、`ー` `（` `）` では見分けない（10.2 の対象は、回されずに描かれた場合である）。

## Windows でしか確かめられない値

最初のタスクで測る。**骨組みを変えうる値は無い**。折り返しの計算は純粋層で閉じ、DirectWrite の新しい呼び出しを使わないためである。

| 測る事 | 仮の答え | 外れたら直す所 |
|---|---|---|
| 上の表のしきい値と、字ごとの墨の位置 | 表のとおり | `is_vertical_form` のしきい値。位置で分けられない字は、縦横比だけにする |
| 游ゴシック 40px で墨が字の枠に収まるか | 収まる | 字の枠の余白か、字の大きさ |
| 空文字の字が末尾にある行を描けるか | 描ける。文字列は空白の無い行と同じになる | `viewbox_draw_decoration.rs` と、行の字の列を読む描き手 |
| 消した空白の所に下線・帯が出ないか | 出ない | 同上 |
| 欄を足した後も既存のテストが通るか | 通る | 既存のテストが使う形を変えてしまった所 |

`areka-emo-text` はこの環境で組み立てられないので、始める前に Windows で今のテストを 1 回通し、基準の結果を取る。

## Error Handling

- 読めない値: 既定の値で続け、`warn!` に値を入れる。
- 全文が無い・食い違う: 届いた字で続け、場所と区間ごとに `warn!` を 1 件出す。
- 計画に載っていない通し番号（起こらない想定）: 1 字ずつ置く枝に落ちる。字は欠けず、絶対上限も守られる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2 | 値の受け付けと既定 | 値と警告 | `Typesetting::resolve` | — |
| 1.3 | `anywhere` は今と同じ | 全文への接続 | `Typesetting::is_default`・`TypesetPlan.drop_spaces` | — |
| 1.4 | 警告 1 件 | 値と警告 | `note_typesetting_declarations` | — |
| 1.5 | 読む場所と優先順 | `areka-parsers` | `with_line_break_raw` | — |
| 1.6 | 切り替えで折り返し直す | 値と警告・全文への接続 | `ResolvedBalloonText.typesetting`・`Section.typeset` | — |
| 2.1, 2.2, 2.6 | 切れ目の表・空白をはさむ対 | 字の分類 | `may_break` | 判定の順 |
| 2.3 | 見た目の字を割らない | 字の分類 | `traits_of`（項目 1 つ＝1 字） | — |
| 2.4, 2.5 | タグ・書字方向に依らない | 字の分類 | `may_break` の引数 | — |
| 3.1, 3.3, 3.4 | 追い出しと切れ目の無い行 | 配置の腕 | `typeset_placement` | 配置の流れ |
| 3.2 | 文節の境の移動 | 計画 | `typeset_plan` | 文節の境の移動 |
| 3.5, 3.6 | 絶対上限・行末の空き | 配置の腕 | ③'（既存） | 配置の流れ |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.7 | 英数字の並び | 字の分類 | `may_break` | 判定の順 5〜8 |
| 4.6 | 長すぎる並び | 計画・配置の腕 | `Unit.run` | 配置の流れ |
| 5.1, 5.2 | 切れ目の空白 | 計画・配置の腕 | `Unit.body`・`Placement::Drop`・`line_full` | 配置の流れ |
| 5.3, 5.4 | 残す空白 | 配置の腕・字の分類 | 行が空なら置く・U+3000 は普通の字 | 配置の流れ |
| 5.5 | 時刻を変えない | 配置の腕 | 通し番号を保つ | — |
| 5.6 | `anywhere` の空白 | 計画 | `drop_spaces` が偽 | — |
| 6.1, 6.2, 6.3 | ぶら下げのキー | 値と警告 | 1.1〜1.5 と同じ | — |
| 6.4, 6.5, 6.6 | ぶら下げの条件 | 配置の腕 | `UnitExtent`・`may_hang` | 配置の流れ |
| 6.7 | 1 字だけ・対象の字 | 字の分類・配置の腕 | `is_hanging_mark`・`before_last <= limit` | — |
| 6.8, 6.9, 6.10 | 禁則・文節・`anywhere` との組み合わせ | 計画 | `Unit.hang` | — |
| 6.11 | 余分に切り取らない | 配置の腕 | `end <= hard`（文字の面の内側） | — |
| 7.1, 7.2, 7.3, 7.6 | 字を動かさない | 全文への接続・計画 | `typeset_basis` | — |
| 7.4 | 全文が無いとき | 全文への接続 | `typeset_basis` の `None` | — |
| 7.5 | 時刻を変えない | 全文への接続 | 見える数は届いた字から出す（既存） | — |
| 8.1, 8.2 | `\n`・`\_l` を越えない | 計画 | ひと続きの分け方 | — |
| 8.3, 8.4, 8.6, 8.7, 8.9 | 残った字を動かさない | 計画 | `Seam.tail` をつなぐ | つなぎ目の決まり 1〜3 |
| 8.5, 8.8 | つなぎ目の直後の句読点・空白 | 配置の腕 | `hang`・`line_full` | つなぎ目の決まり 1・4 |
| 9.1, 9.2, 9.4 | 押せる範囲 | 表示しない空白を読む側 | `annotate_lines`（既存） | — |
| 9.3 | 消した空白に割り当てない | 表示しない空白を読む側 | 空文字の字 | — |
| 9.5 | スクロール | 配置の腕 | `visible_window`（既存・変更なし） | — |
| 10.1, 10.2, 10.3, 10.4 | 字形の見張り | 縦書きの字形の見張り | `is_vertical_form` | — |
| 10.5 | 字形と位置を変えない | 縦書きの字形の見張り | 描画の設定を触らない・既存の `vertical.rs` | — |
| 11.1, 11.2 | 既定と既存のテストの維持 | 全文への接続 | 今の経路・変えない 4 つの形 | — |
| 11.3, 11.4 | 決定論のテスト | Testing Strategy | `FixedMetrics` | — |
| 11.5 | 同梱のバルーンに書かない | Out of Boundary | — | — |
| 11.6 | §8 の記録 | `doc/COMPAT_ARCHITECTURE.md` | — | — |
| 11.7 | 実機の記録 | `verification/real-machine.md` | — | — |

`doc/COMPAT_ARCHITECTURE.md` §8 には 1 行を足し、「折返し基準 `wordwrappoint` と描画範囲 `validrect` の二段構え」の行の「未実装で、引受先は…」を直す。載せる内容は要件 11.6 のとおりで、CSS との違いには次を挙げる。① 既定は `auto` でなく `anywhere`。② サを `loose` でも禁止する。③ `～` を `〜` と同じに扱う。④ 英数字の並びと空白の扱いは CSS の別のプロパティの範囲だが、`line_break` に連動させる。

## Testing Strategy

字幅は `FixedMetrics`（半角は 0.5 字・全角は 1 字）を使う。

### Unit Tests

- `kinsoku_tests`: 表のア〜セの一覧の全部の字を 3 つの値で判定する（2.1・2.2）。`example.com`・`10-20`・`foo_bar`・`don’t`・`well-|known`・`and/|or`・`2026/12/23`・`-5`・`¥100`・`50%`・`"あ"`・`１|２`（4.1〜4.5・4.7）。`あ 」`・`「 あ`・`あ  。`（2.6）。`1️⃣`・`‼️`・`か゚`（2.3）。
- `typeset_plan_tests`: 「文節の境の移動」の表の全部、境が隣と重なる・無くなる場合（3.2）。`tail` に入った句読点で `hang` が決まること、境が `tail` へ移ること（8.3）。
- `layout_typeset_tests`: 「手で追った例」のうちぶら下げの無い行を 3 つの書字方向で（3.1・3.3・3.4・4.6・5.1〜5.4）。`\n`・`\_l` の直後の句読点と空白（8.1・8.2・5.3）。装飾の違う字の間でも切れ目が同じこと（2.4）。素朴な計算（切れ目まで戻る）との突き合わせを、決まった種の乱数の台詞で行う。
- `layout_typeset_hang_tests`: ぶら下げの行の全部と、折り返し基準＝絶対上限・基準が上限の外の場合に起きないこと（6.4〜6.10）。その条件で `anywhere` の出力が今の 2 つの計画と等しいこと。
- `layout_typeset_seam_tests`: つなぎ目の表の全部。台詞・切る位置・幅・設定・書字方向の全数で、残った字の行と位置が動かないこと（8.3〜8.9）。つなぎ目 2 つ以上（8.9）。
- `typesetting_tests`（`areka-parsers`）: 転記・後勝ち・ブレスの本体・書かない場合（1.5）。

### Integration Tests

- `actor_typeset_tests`: `EMO2_BOOT_TALK` を分かれて届く形で流し、要件 11.4 の行と、字が動かないことを `reveal_violations` で確かめる（7.1〜7.3）。先渡しを落として、字が欠けず `warn` が 1 件（7.4）。全文が残ったまま設定だけを変え、計画が新しくなること（1.6）。本体側・相方側・箱を違う設定で同時に流す（7.6）。
- 同じファイル: 2 行に分かれた選択肢、ぶら下げた句読点を含む選択肢、消した空白を含む選択肢の範囲・当たり（9.1〜9.4）。行が増えたときのスクロール（9.5）。消した空白の後ろの字の装飾とフェードが正しい字に付くこと（5.5）。
- `actor_typeset_warn_tests`: 装着・同じ値での付け直し・拡大率の変化・別の読めない値・箱で、件数と値を確かめる（1.4・6.3）。

### Pixel Tests（Windows）

- `vertical_glyph_form_readback_test`: 上の節（10.1〜10.4）。
- `typeset_drop_space_readback_test`: 下線つきの字の後ろで空白を消した行と、空白の無い行の画素が同じこと（9.3）。ぶら下げた句読点の画素が、絶対上限まで折り返し基準を広げたバルーンの同じ字と同じこと（6.11）。

### 実機

`wordwrappoint.y` を `validrect` の下端より 1 字分以上内側に置いた縦書きの定義を `verification/` に作り、要件 11.7 を確かめる。検体 `emo2-vertical` は差が 4px しか無いので、そのままでは使えない。

## 未決事項

どれも仮の決めで設計を閉じてある。

| 番号 | 事項 | 仮の決めと理由 |
|---|---|---|
| 1 | イの行は 8 字だけを挙げ、要件 6.7 の残りの 5 字（U+060C・U+06D4・U+FE50〜FE52）を挙げていない | イに入れる。ぶら下げる句読点が、禁則では行頭に来うることになるのを避ける |
| 2 | 単独の濁点・半濁点（`゛` `゜` `ﾞ` `ﾟ`）は表に無い | キに入れる。UAX #14 が行頭に置かない分類で、`あ゛ーっ` の書き方が台詞に出る |
| 3 | `loose` では `‥‥` の間が切れ目なので、文節の境が `‥\|‥` へ移る | 要件 3.2 の「最寄り」と表のコのとおりにする。避けるなら、境を移すときだけリーダーの間を飛ばす |
| 4 | 4.3 の通貨記号は `$` `¥` だけを挙げる | `£` `€` `±` も同じに扱う（JLReq cl-12 と UAX #14 の PR） |
| 5 | 台詞の先頭などの空白が、続けて行に入りきらない場合 | 入る分は幅のある字として置き、入らない分は要件 5.2 のとおり消す |

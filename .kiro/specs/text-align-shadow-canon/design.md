# Design Document: text-align-shadow-canon

## Overview

**Purpose**: `\f[align]`・`\f[valign]` の寄せと、`\f[shadowcolor]`・`\f[shadowstyle]`・descript の影のキーを、横書きと 2 つの縦書きで効かせる。`\_l` で前の行へ戻ったときのあふれの判定も直す。

**Users**: 台詞を寄せたい・字に影を付けたいゴーストの作者、影を定義に書くバルーンの作者、SSP 向けの台本を areka で読む利用者。

**Impact**: 寄せは配置の層（`layout*.rs`）で字の位置に足し込む。描画・押せる範囲・帯・下線は今も字の位置を読むので、`align` のために描く層は変えない。`valign` と影だけが描く層を変える。寄せも影も指定が無い行は、今と同じ道を通り、画素も変わらない。

型と関数は `dee69ba9` の版のソースで確かめた。この環境は Linux なので、ビルド・テスト・画素は**どれも確かめていない**。本書の Rust は口とデータの形だけで、組み立てていない。

### Goals

- 要件 1〜11 をすべて満たす。
- 指定の無い台詞の字の位置と画素を変えない。
- 1 字ずつ出ている途中で、寄せた字を動かさない。
- `choice-marker-styling` の型に影の欄を 1 つ足すだけで、選択肢とアンカーの影をつなぐ。

### Non-Goals

- 白抜き（`\f[outline]`）・上下付き・両端揃え・影のぼかしと濃さ。
- 訪問済みかどうかの判定、選択肢とアンカーの印の形と色。
- 折り返す所の決め方、`\_l` の座標の読み方、同梱のバルーンの書き換え。

## Boundary Commitments

### This Spec Owns

- 行ごとの寄せの値（`LinePlacement`）と、それを運ぶ項目 `TextItem::Placement`。左寄せへ戻す決まり。
- 寄せの量の計算（`layout_align.rs`）と、字ごとの厚みの向きのずれ `PositionedGlyph::block_shift`。
- 見える窓の式（`layout_window.rs` へ移して、戻った行の枝を足す）と、手動の送りで数える行の並び。
- 影の値（`color.rs`・`look_shadow.rs`）と描き方（`viewbox_draw_shadow.rs`）。
- 影の 28 キー（`font.*` 4・`disable.font.*` 4・選択肢 8・アンカー 12）の値の意味。読み取りが無い 20 キーは読み取りも足す。
- `look.rs` から `\f` の値の解釈を分けること（先に着地した spec が分けていれば、それを使う）。

### Out of Boundary

- 選択中・非選択中の選び方と `MarkerDef`・`MarkerOverride` の形（`choice-marker-styling`）。本 spec は `ChoicePaint` に欄を 1 つ足すだけである。
- 訪問済みの判定（`anchor-style-canon`）。本 spec は、判定の答えを受ける引数を用意する。
- ルビの影と、ルビの幅の数え方（`text-ruby`）。
- 折り返しの計画（`segment.rs`・`typeset_plan.rs`）の答え。`TextItem::Placement` を読み飛ばす腕だけを足す。
- 文書だけのこのウェーブでの、ソース・`doc/`・網羅台帳の変更（実装のときに行う）。

### Allowed Dependencies

- `choice-marker-styling` が決める `ColorWords`・`ColorSpec::resolve`・`ChoicePaint`・`choice_paints`・`marker_fallbacks`・`warn_marker_fallback`（後の 2 つの名前は `anchor-style-canon` が付けた）。同 spec の実装が `main` に入ってから始める。
- 区間の全文 `TalkLookahead`（`usable_section`）、書き足しの境目 `Seam.tail`、`run` の区切りの計算（`segment_plan`・`typeset_plan`）。
- 行の描き手 `Painter`・`MarkShift`、行の範囲 `LineOverhang`、行の記録の鍵 `LineKey`。
- 新しいクレートへの依存も、新しい Windows の API の束縛も足さない。

### Revalidation Triggers

- `TextItem` の種類が増えたとき、または `Seam.tail` の型が変わったとき（`balloon-inline-image`・`text-combine-upright`・`text-ruby`）。
- `ChoicePaint`・`choice_paints` の形が変わったとき（`choice-marker-styling`・`anchor-style-canon`）。
- `PositionedGlyph` の欄か、`VisibleWindow` を決める式が変わったとき（`balloon-scroll-fade` の道・`text-combine-upright`）。
- `Painter` の入口（`draw_layout_as`・`draw_layout_split_at`）の引数が変わったとき。

## Architecture

### Existing Architecture Analysis

- 字の位置は `PositionedGlyph::inline_pos` と行の矩形だけに載る。描画・押せる範囲・帯・下線・字の動きは、どれもこの 2 つを読む。
- 配置は見える字の数で走査を止める（`layout_scan_glyph.rs`）。1 字ずつの折り返しは、届いた字だけを使う（`actor_arrange.rs`）。
- 配置の覚え `FrameKey` は、項目の数・見える字の数などを数で比べる。`\f` だけが届いても、項目が増えなければ並べ直さない。
- 1 行は 1 つの `IDWriteTextLayout` で、基線は 1 本である。見えている行は `DrawTextLayout` か、自前の受け手 `Painter` で描く。
- 行の記録の鍵 `LineKey` は `ResidentContent` を丸ごと比べる。`PositionedGlyph` か `ChoicePaint` の欄が変われば、その行だけが焼き直される。

守る決まり: 純粋層は `windows` 系に依存しない。1 ファイルは 1,000 行まで。`src/` にファイルを足したら `lib.rs` の一覧と数を直す。`lib.rs` にファイルを足せる spec は 1 ウェーブに 1 本で、本 spec はその席を使う。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Tag[font tag align and valign] --> State[placement state]
    State --> Items[TextItem Placement]
    Ahead[full text of section] --> Scan[layout scan]
    Items --> Scan
    Scan --> Lines[positioned lines]
    Lines --> Window[visible window]
    Lines --> Hit[hit rows and bands]
    Lines --> Draw[line drawing]
    ShadowTag[font tag shadow] --> Look[TextLook shadow]
    Descript[descript shadow keys] --> Look
    Descript --> Spans[span shadows]
    Spans --> Paint[ChoicePaint shadow]
    Look --> Draw
    Paint --> Draw
    Draw --> Pass[shadow pass then glyph pass]
```

依存の向きは `color.rs` → `look_shadow.rs`・`line_placement.rs` → `look.rs`・`look_font_tag.rs` → `state*.rs` → `layout*.rs` → `canvas.rs`・`choice.rs` → `actor_*.rs`・`viewbox_draw*.rs`（右が左を使う）。

**決めたこと**

| 事柄 | 決め | 理由 |
|---|---|---|
| 寄せの値の持ち方 | 字の列の項目 `TextItem::Placement` | 項目の数が増えるので、字の続かない `\f[align]` でも覚えの鍵が変わる（1.5）。`\C` の切り落としと全文との照合にも自動で付いていく |
| 左寄せへ戻す所 | 状態の層だけ。`\n` と効果のある `\_l` の直後に、左寄せの `Placement` を積む | 走査と状態の 2 か所に同じ決まりを書かない |
| 寄せの量を決める所 | 走査の中で行を閉じるとき | `\_l[@…]` の起点は、寄せた後の位置である（3.10）。後から行をずらす方法では起点を出せない |
| 途中の字 | 最後の行だけ、止まった所から行の終わりまで読み進めて幅を測る | 増える手間は 1 行の残りの字の分だけになる |
| 折り返しの判定 | 寄せる前の位置のまま行う | 行の分け方が変わらない（1.13） |
| `valign` | 字ごとの厚みの向きのずれを純粋層で決め、描き手が走りの原点へ足す | TextLayout を作り直さない。行の矩形は変わらない（4.8） |
| 前の行へ戻ったときの窓 | 始まりが直前の行より前へ戻った行があるときだけ、新しい枝を通す | 5.7 を、今の式を 1 字も変えずに守れる |
| 影の描き方 | 字を描く前に、同じ TextLayout をもう 1 度 `Draw` し、`Painter` の影の回で単色に描く | 効果も打ち消し線も受け手の側で無視できる。字を描く呼び出しは今のまま残る |
| 字ごとの影の持ち方 | `TextLook.shadow` には台本が書いた項目だけを持ち、定義の影は `LookLayers` の別の欄に置く。描くときに重ねる | 決まった値を字に焼くと、台本が書いたかどうかが失われ、出ている字がバルーンの切り替えに付いてこない（7.7）。選択肢の影の「書かれていない項目」も決められない（9.4） |
| 影の境目 | 走りを受け手の中で字の位置ごとに分ける | 影の境目に筆を差すと、DirectWrite がカーニングを切って字が動き、8.6 を破る |
| 選択肢とアンカーの影 | `ChoicePaint.shadow` に「書かれた項目だけの上書き」を置く | 書かれていない項目は字ごとの影のままになる（9.4） |
| 端数の丸め | 中央揃えの位置も、影のずれも、装置の画素へ丸めない | 要件の「前後の空きを等しくする」「拡大率に合わせて広げる」を文面どおり満たす。にじみは Windows で測る |

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 読み取り | `areka-parsers`（既存） | 選択肢とアンカーの影の 20 キーを生の文字列で運ぶ | 依存は足さない |
| 純粋層 | Rust 標準だけ | 寄せの状態・配置・窓・影の値 | `windows` 系に依存しない |
| 描画 | Direct2D・DirectWrite（既存） | `DrawGlyphRun` で影を描く | 使う API は `Painter` が今呼んでいるものだけ |

## File Structure Plan

行数は `dee69ba9` の `wc -l`。「見込み」は、`choice-marker-styling` が先に着地した後の数を含む。

### 新しいファイル

```
crates/areka-emo-text/src/
├── look_font_tag.rs               # look.rs から移す: Note・FontTagIssue・classify_font_tag・apply_font_tag と各キーの解釈（約 620）
├── look_shadow.rs                 # 定義の影の読み（read_shadow）・SpanShadows・\f の影の語（約 190）
├── look_shadow_tests.rs
├── line_placement.rs              # LineAlign・LineValign・LinePlacement と語の読み（約 80）
├── state_placement.rs             # 寄せの状態の子: 項目を積む時・左寄せへの戻し（約 110）
├── state_placement_tests.rs
├── layout_align.rs                # 寄せの量・切られた行の幅・valign のずれ（約 260）
├── layout_align_tests.rs          # align と \_l を 3 つの書字方向で。指定の無い台詞の位置の表
├── layout_align_seam_tests.rs     # 途中の字・\C・折り返しの 3 種
├── layout_valign_tests.rs         # 基線が箱の下端と違う計測器
├── layout_window.rs               # layout.rs から移す: 見える窓。戻った行の枝と行の並び（約 260）
├── layout_window_tests.rs
├── block_shift.rs                 # 行の中のずれの区間と、線の分け方（純粋・約 100）
├── block_shift_tests.rs
├── viewbox_draw_shadow.rs         # 影の区間の組み立てと影の回（COM・約 260）
├── viewbox_draw_shadow_tests.rs
└── actor_align_tests.rs           # 分かれて届く台本・覚え・箱・押せる範囲・切り替え
crates/areka-emo-text/tests/
├── text_align_readback_test.rs    # 寄せと valign の画素
└── text_shadow_readback_test.rs   # 影の画素
crates/areka-parsers/src/balloon/
├── span_shadow.rs                 # SpanShadowRaw（5 組の FontShadowRaw・約 70）
└── span_shadow_tests.rs           # 20 キーの読み取り・面ごとの上書き
```

`lib.rs`（763 行）の一覧: `PURE_SOURCES` に、`viewbox_draw_shadow*.rs` と `actor_align_tests.rs` を除く 14 本を足し、数の検査を 135 → **149** にする。`SOURCES_OUTSIDE_THE_PURE_SCAN` に残りの 3 本を足す。先に別の spec が数を変えていたら、その時点の数に 14 を足す。

### Modified Files（ソース）

| ファイル | 今 | 見込み | 変えること |
|---|---:|---:|---|
| `areka-parsers/src/balloon/model.rs` | 862 | 910 | `span_shadow_raw` の欄・`with_*`・読み口 |
| `areka-parsers/src/balloon/parse.rs` | 264 | 320 | 影の 4 キーを接頭辞で引く関数を作り、5 組に使う |
| `areka-parsers/src/balloon/mod.rs` | — | +3 | `span_shadow` の公開 |
| `look.rs` | 983 | 480 | `\f` の解釈を `look_font_tag.rs` へ移す。`TextLook.shadow`（台本の上書き）・`Hash`・`LookLayers.shadow`（定義の影） |
| `balloon_overrides.rs` | 95 | 125 | 影の 4 キー × 2 層をトークン列へ写す。`TODO` を消す |
| `state.rs` | 806 | 830 | `TextItem::Placement`・`written` の欄。字を足す 3 か所と `NewLine`・`Cursor` の腕からの呼び出し |
| `state_decoration.rs` | 771 | 815 | `Decoration.placement`・`ScriptDelta.placement`・`Note` の腕・`reset_look_to` からの呼び出し・試験用の写し `take_script_replay_all` への `placement` |
| `state_append.rs`・`state_reroute.rs` | 180・150 | 195・165 | `Placement` の読み飛ばし、切った後の `written` の引き直し、流れの `\s` で残る側の境目 |
| `segment.rs`・`typeset_plan.rs` | 756・210 | 760・215 | `Placement` を読み飛ばす腕。`TypesetPlan` に作った規則を持たせる |
| `lookahead.rs`・`actor_arrange.rs` | 448・87 | 460・105 | 寄せのある場所だけ、1 字ずつの折り返しでも全文を使う |
| `layout.rs` | 648 | 510 | 窓の式を移す。`PositionedGlyph.block_shift` |
| `layout_scan.rs`・`layout_scan_glyph.rs`・`layout_scan_typeset.rs` | 538・208・116 | 585・225・117 | 行の寄せの状態・行を閉じる 1 か所・読み進め |
| `layout_styled.rs`・`layout_line_ops.rs` | 182・145 | 215・146 | 届いた項目の数を受ける入口。インクの計算にずれを足す |
| `scroll_marker.rs` | 318 | 330 | 行の番号でなく、位置の順の番号で送る |
| `scroll_fade.rs`・`actor_scroll_fade.rs`・`viewbox_draw_nodes.rs` | 106・282・326 | 100・281・335 | 押し出された行の見分けを、番号から位置へ替える |
| `canvas.rs` | 614 | 625 | `ChoicePaint` の型の受け渡しは変えない。窓より前の行かの判定。`RESERVED_EFFECT_SHADOW` を消す |
| `color.rs` | 370（後 620） | 670 | 影の値の型（`ShadowStyle`・`TextShadow`・`ShadowOverride`）と `ChoicePaint.shadow`。`ChoicePaint` と同じファイルに置くので、`look_shadow.rs` との輪ができない |
| `choice.rs` | 794 | 815 | `ResolvedChoiceStyle.shadows`・`choice_paints` で影を選ぶ・警告の列に影を足す |
| `actor_fade.rs` | 153 | 156 | 字の動きの中心に `block_shift` を足す |
| `viewbox_draw_decoration.rs` | 401（後 475） | 480 | 選択肢の区間を影にも引けるようにする |
| `viewbox_draw_render.rs` | 780（後 825） | 895 | `LineDraw.shadows`・`LineDraw.block`、範囲の広げ、下線の分け、丸の印の影 |
| `viewbox_draw_record.rs` | 609 | 650 | 影の回の呼び出し、`valign` の行の描き道、下線の寄せの答え |
| `viewbox_draw_fade.rs`・`viewbox_draw_pose.rs` | 767・372 | 785・378 | 影の回、動く字の枠に影の分を足す |
| `viewbox_draw_glyphs.rs` | 956 | 985 | 影の回の入口と、`block` のずれ。990 行を越えたら `MarkShift`（約 70 行）を `viewbox_draw_pose.rs` へ移す |

`viewbox_draw_underline.rs`（966 行）・`viewbox_draw_glyph_reuse.rs`（924 行）・`actor.rs`（952 行）・`actor_present.rs`（932 行）には足さない。

### Modified Files（テスト）

| ファイル | 直すこと |
|---|---|
| `PositionedGlyph` を直に組む 9 本（`choice_decorate_tests.rs`・`viewbox_test_support.rs`・`choice_test_support.rs`・`draw_line_store_tests.rs`・`inline_marker_tests.rs`・`viewbox_line_range_tests.rs`・`viewbox_draw_color_emoji_tests.rs`・`viewbox_draw_test_support.rs`・`viewbox_draw_nodes*_tests.rs`）と `canvas.rs` の中のテスト | `block_shift: 0.0` を足すだけ |
| `PushPermit` を直に組む 5 本（`actor_scroll_fade_tests.rs`・`scroll_fade_tests.rs`・`viewbox_draw_picture_life_tests.rs`・`viewbox_draw_sync_tests.rs`・`viewbox_draw_nodes*_tests.rs`） | 消す欄を外すだけ |
| `state_decoration_tests.rs`・`state_decoration_reset_tests.rs`・`state_decoration_carry_tests.rs`・`state_decoration_incremental_tests.rs`・`look_font_tag_tests.rs` | 「受け取るだけのキー」の見本を `align` から `anchorstyle` へ替える。`align` は新しい期待値にする。`anchor-style-canon` が先に着地していたら、見本を替えずに仕組みごと消す |
| `look_font_tag_value_tests.rs`・`look_tests.rs`・`balloon_overrides_tests.rs` | 影と寄せの値、「影のキーを渡さない」期待値 |
| `layout_cursor_overflow_tests.rs` | `backward_line_after_overflow_…` の窓を `{ 1, −12.0 }` にする |
| `layout_test_support.rs` | 基線の割合を変えた計測器 `RaisedMetrics` を足す |
| `choice_style_resolve_tests.rs`・`choice_decorate_tests.rs`・`actor_decoration_tests.rs`・`scroll_marker_tests.rs` | 影の上書き、警告の件数、位置の順の送り |
| `tests/choice_marker_pixels_test.rs`（`choice-marker-styling` が作る） | 大きさの混ざる行の場面を足し、前後の画素を比べる |
| `state_append_tests.rs`・`layout_typeset_seam_tests.rs`・`segment.rs` の中のテスト | `TextItem` を全部の種類で場合分けしている所に `Placement` の腕を足す |
| `areka/src/mcp/check_script_judge_tests.rs` | `\f[align,center]` を「出ない台本」へ移す |

### 文書（実装のときに直す）

- `doc/compat-architecture.md` §8: 「`\f[align]`／`\f[valign]`／下線の縦書き写像」の行を実装済みに直し、決めの表の内容を足す（11.7）。SC8 の答えも書く。設計で決めた次の 4 つも書く: ⑴ 丸い印の影は不透明で、半透明の丸を通して透けて見える。⑵ 横書きの `valign` は、書体の候補列と大きさが同じ字の組ごとに基線を測る。⑶ 流れの `\s` で移った字は移った先の寄せに従い、残った字は動かない（切れた印を置くのは寄せの指定がある場所だけ）。⑷ descript の影の語は大文字と小文字を区別しない。
- `doc/anchor-compat.md`: アンカーの影の選び方（選択中・非選択中・訪問済み）と、訪問済みの判定が無い間は非選択中の値で描くこと。
- `doc/ssp-mcp/areka-tools.md` の 153 行目（診断の 12）: `\f[align,center]` を「出ない台本の例」へ移す。`strict_judges_tests.rs` がこの表を読むので、コードと同じコミットで直す。
- 網羅台帳 `doc/ukadoc-coverage/ledger/sakura-script.toml`: `align`・`valign`・`shadowcolor`・`shadowcolor,none`・`shadowstyle` の 5 行の `status` と `note`。
- 同 `assets.toml`: `font.shadow*` 4 行と `disable.font.*` 1 行の `status` と `note`。`cursor.font.shadow*`・`cursor.notselect.font.shadow*` の 8 行は `owner` を `choice-marker-styling` から、`anchor.*.font.shadow*` の 12 行は `anchor-style-canon` から、どちらも `text-align-shadow-canon` へ替え、`status` と `note` も直す。訪問済みの 4 行は、判定が無い間は「値を読むが、非選択中の値で描く」と書く。
- `canvas.rs`・`look.rs`・`balloon_overrides.rs` の `//!` のうち、影と寄せを「未実装」とする文。

## System Flows

`\f[align,right]` が届いてから字が動くまで:

```mermaid
sequenceDiagram
    participant Cue as cue
    participant State as ActorTextState
    participant Arrange as arrange_lines
    participant Scan as Scan
    Cue->>State: font tag align right
    State->>State: push Placement item
    State->>Arrange: item count changed
    Arrange->>Scan: full text and arrived count
    Scan->>Scan: ignore Placement not arrived yet
    Scan->>Scan: read on to line end without showing
    Scan->>Scan: close line and add shift
```

行を閉じる順は「寄せの量を決める → 字の位置と矩形に足す → 今の位置に足す → 保留の改行 → 保留の `\_l`」とする。今の位置に足してから `\_l` を当てるので、行内の向きを省いた `\_l[,20]` は、寄せた後に見えている字の終わりから始まる（3.8）。

1 行の描きの順: 帯と枠 → 影 → 字 → 下線 → 印。

## Components and Interfaces

| Component | Layer | Intent | Requirements | Tasks |
|---|---|---|---|---:|
| 測りと基準 | 記録 | SSP と Windows の値を測り、変更の前の画素を残す | 11.11 | 2 |
| `\f` の解釈の分割 | 純粋 | `look.rs` の余地を作る（動きは変えない） | — | 1 |
| 影の値 | 純粋 | 台本と定義の影を `TextLook` に載せる | 6.1〜6.11, 7.1〜7.7 | 2 |
| 寄せの状態 | 純粋 | 寄せを項目として積み、戻し、写す | 1.8, 1.9, 1.14, 1.15, 3.1〜3.3, 4.5, 4.10, 4.11, 10.3〜10.8, 10.11 | 2 |
| 寄せの配置 | 純粋 | 行の寄せの量を決め、字の位置に足す | 1.1〜1.13, 2.1〜2.7, 3.1〜3.11, 10.9, 10.10 | 4 |
| `valign` | 純粋と COM | 字ごとのずれを決め、描く | 4.1〜4.9, 10.1, 10.2 | 3 |
| 見える窓 | 純粋と結線 | 戻った行のある窓と、位置の順の送り | 5.1〜5.8 | 2 |
| 影の描き | COM | 字の前に影を焼く | 8.1〜8.13 | 3 |
| 選択肢とアンカーの影 | 読み取り・純粋・COM | 20 キーを状態ごとの影にする | 9.1〜9.12 | 2 |
| 通しのテスト | テスト | 分かれて届く台本・箱・指定の無い台詞 | 11.1〜11.6, 11.10 | 2 |
| 記録と実機 | 文書 | §8・表・台帳・実機の確かめ | 11.7〜11.9 | 2 |
| **合計** | | | | **25** |

見積もりの幅は 25〜28 である。増えうるのは `valign` の描き（下線の見え方で +1）、影の描き（縁取りの時間で +1）、SSP の測りで決めが変わったときの直し（+1）。

### 純粋層

#### 影の値（`color.rs`・`look_shadow.rs`・`look.rs`・`balloon_overrides.rs`）

```rust
// color.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum ShadowStyle { #[default] Offset, Outline }

/// 重ねた後の影（色が無ければ描かない）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct TextShadow { pub color: Option<Rgb>, pub style: ShadowStyle }

/// 書かれた項目だけの影（`None` は書かれていない項目。`color` の `Some(None)` は `none`）。
/// 台本の指定と、選択肢・アンカーの定義の値に使う。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ShadowOverride { pub color: Option<Option<Rgb>>, pub style: Option<ShadowStyle> }

impl ShadowOverride {
    pub fn over(self, base: TextShadow) -> TextShadow;
    /// 自分に無い項目を `other` で埋める。
    pub fn or(self, other: ShadowOverride) -> ShadowOverride;
}

// look_shadow.rs
/// 読めなかった定義の値 1 件（記録は呼び手）。
pub(crate) struct ShadowIssue { pub key: &'static str, pub value: String, pub reason: &'static str }

/// 影の 4 キーを読む（`font.`・`disable.font.` と、選択肢・アンカーの 5 組が使う唯一の読み手）。
pub(crate) fn read_shadow(keys: ShadowKeys, raw: &FontShadowRaw) -> (ShadowOverride, Vec<ShadowIssue>);

// look.rs
pub struct TextLook { /* 今の欄 */ pub shadow: ShadowOverride }   // 台本が書いた項目だけ
pub struct LookLayers { /* 今の欄 */ pub shadow: TextShadow }      // バルーンの定義の影
```

`read_shadow` の決まり:

- 色の 3 つのどれかが `none` なら `Some(None)`。どれも無ければ `None`。3 つとも 0〜255 なら `Some(Some(色))`。どれでもなければ `None` と警告 1 件（値は `10,,30` の形）。
- 形態は `offset`・`outline`。ほかの語は `None` と警告 1 件。descript の語は、`choice-marker-styling` の `cursor.style` と同じく小文字に直してから比べる。

`\f` の決まり:

- `shadowcolor`: 値がちょうど `none` なら `color` を `Some(None)` にする。`default`・`default.plain` は `None`（書かれていない）へ戻す。`disable` は、`\f[color,disable]` と同じく、タグの時点の無効表示の層の影の色を入れる。残りは `parse_color` と `ColorSpec::resolve` に任せ、`\f[color,…]` と同じ色にする（6.2・6.6）。アンカーの語の記録も `\f[color,…]` と同じになる。
- `shadowstyle`: `offset`・`outline` は `Some`、`default` は `None`、`disable` はタグの時点の無効表示の層の形態を入れる。
- どちらも、読めないときは `Err` を返し、今の `warn_once` が 1 台詞に 1 度残す。

重ねる順は「選択肢・アンカーの値 → 台本の値 → 今の定義の値」で、描くときに 1 か所（`line_draw`）で決める。式は `ChoicePaint.shadow.over(look.shadow.over(layers.shadow))` である。出ている字も `layers.shadow` を引き直すので、バルーンが替わると、台本が書いていない項目だけが新しい定義の値になり、`\f[shadowcolor,none]` を書いた字には影が付かないままになる（7.7）。

`balloon_overrides::overrides` は、`read_shadow` の答えを `["shadowcolor", r, g, b]`・`["shadowcolor", "none"]`・`["shadowstyle", 語]` に直して 2 つの列へ積む。`LookLayers::from_balloon` は、既定の層に当てた影を取り出して `LookLayers.shadow` に入れ、`default.shadow` を空に戻す。無効表示の層は、取り出す前の既定の層の写しから始めて `disable.font.` の値を当て、両方の項目を書いた形で `disable.shadow` に持つ。書かれていない項目は `font.` の値になる（7.4）。警告はここで出す。定義を解き直したときにだけ通るので、回数は `disable.font.color` と同じになる。面ごとの設定と箱の定義は、統合の後の 1 枚の表から読むので、優先順はほかの `font.*` と同じである（7.6）。

**番号と描き直し**: `StyleTable::intern` は変えない。`\f[shadowstyle,outline]` だけの字は 0 でない番号になるが、影の指定がある台詞だけの話なので 11.1 には触れない。影の色が決まらない字の影は描かない（6.8）。定義の影は `ResolvedFont.looks` の中に在り、`sync_lines` は今も `ResolvedFont` が替わると全部の行を焼き直す（`viewbox_draw_record.rs` の `same_input`）ので、描き直しの条件は足さない。

#### 寄せの値と状態（`line_placement.rs`・`state_placement.rs`）

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LineAlign { #[default] Left, Center, Right }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LineValign { Top, Center, Bottom }

/// 行の寄せの指定（既定は左寄せと、`valign` の指定なし）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LinePlacement { pub align: LineAlign, pub valign: Option<LineValign> }

pub enum TextItem {
    /* 今の 4 種 */
    /// 行の寄せの指定（序数を取らない・ひと続きを区切らない）。
    Placement(LinePlacement),
}
pub enum Note { /* 今の値 */ Align(LineAlign), Valign(Option<LineValign>) }

pub struct Decoration { /* 今の欄 */ placement: LinePlacement }   // 台本が今望む寄せ
pub struct ActorTextState { /* 今の欄 */ written: LinePlacement } // 項目の列の終わりで効いている寄せ
```

`balloon-inline-image` が後の spec に求める 4 つへの答え: 取る序数は 0。折り返しの塊は終わらせない。`\C` で切れる単位にはならない（字と一緒に残るか消える）。`Seam.tail` には入らない。

項目を積む決まり（`sync_placement`）:

1. `placement` と `written` が同じなら何もしない。違えば `Placement(placement)` を積み、`written` をそろえる。
2. 呼ぶのは 3 か所。`\f` を当てた後と一括の戻しの後（**項目の列が空なら積まない**）、`\n`・効果のある `\_l` の後、字を足す直前。列が空のときは次の字の直前で積まれるので、`\c` の後も指定が残り（4.5・10.5）、字の無い場所に面は作られない。
3. `\n` と効果のある `\_l` は、自分の項目を積んだ後に `placement.align` を左寄せにしてから 1 を通す。`valign` は変えない。効果があるかは `CursorCoord` の種類だけで決める（X は `CenterY`・Y は `CenterX` と、省略・読めない値が効果なし）。
4. `apply_font_tag` は寄せの値を `Note` で返すだけで、`TextLook` に触れない。`applied` を当て直しても `Note` は捨てられるので、`\n` で戻した寄せはよみがえらない。
5. `reset_look_to` は `placement` を既定に戻す。`\f[default]`・`\f[disable]`・台本の先頭・外からの戻しが、どれもここを通る（10.3・10.4）。
6. 行き先が替わるときは `ScriptDelta` が `placement` も運ぶ。運ぶ条件は今の `font.follow` のまま（10.7）。`has_script` は `placement` が既定でないときも真にする。

`\C` と流れの `\s`:

- `start_append` は、項目を切った後に、列の最後の `Placement` から `written` を引き直す。`placement` は保つ（10.8）。
- `push_seam` は、最後の項目が `Placement` なら、その前の項目が字かどうかで決める。`rest_of_run` は `Placement` を読み飛ばす。
- 流れの `\s` で字が移る（`take_rest`）直前に、移った先で `sync_placement` を 1 回呼ぶ（写しで届いた寄せを先に積まないと、次の字が届いたときに移った字が動く）。`Placement` も字と一緒に移る。移った字は、移った先の列の `written` の寄せに従う。移した後は、両方の列で `written` を引き直す。残る側に `Placement` が 1 つでもあれば、移した字を `tail` に持つ `Seam` を残る側へ置く。これで残った行は、切る前の幅で位置が決まる（10.11）。`Placement` の無い場所では境目を置かず、今の動きを変えない。

#### 寄せの配置（`layout_scan*.rs`・`layout_align.rs`）

```rust
struct Scan<'a, 'w> { /* 今の欄 */
    /// 届いた項目の数（これ以後の `Placement` は読み飛ばす）。
    arrived: usize,
    /// 今の行の寄せと、保留の改行・`\_l` の後の行の寄せ。
    place: LinePlacement,
    next_place: Option<LinePlacement>,
    /// 見える数に達した後、行の終わりまで読み進めている間の（見せる字の数, その終わりの位置）。
    overrun: Option<(usize, f32)>,
    /// 今の行の終わりにある境目の残りの字（保留の改行も `\_l` も無いときに、この行へ字か届いた `Placement` が入ったら消す）。
    cut: Option<Arc<[(Arc<str>, StyleId)]>>,
    /// 行ごとの `valign`（`lines` と 1:1）。
    valigns: Vec<Option<LineValign>>,
}

/// 行の字を行内の向きへ動かす量（0 以上）。`limit` は折り返し基準と絶対上限の近い方。
pub(super) fn align_shift(align: LineAlign, glyphs: &[PositionedGlyph], end: f32, limit: f32) -> f32;

impl LayoutEngine {
    /// 本番の入口。今の `layout_styled` は `arrived` を全部の数にしてこれを呼ぶ。
    pub(crate) fn layout_placed(/* layout_styled の引数 */, arrived: usize) -> Vec<PositionedLine>;
}
```

`align_shift` の決まり:

1. 行の始まりは最初の字の位置とする。`\_l` の後の行では着地した位置、折り返しの後の行では行頭になる（3.4・3.6・3.7・3.9）。書字方向ごとの分岐は無い（1.4）。
2. 行の終わりは最後の字の終わりとする。それが `limit` を越え、最後の字が行の最初の字でなく、最後の字の始まりが `limit` 以下なら、最後の字はぶら下がった句読点なので、その始まりを行の終わりとする（1.11）。ほかの折り返しの決まりでは、2 字目以降が `limit` を越えて置かれることは無い。空文字の字（切れ目で消した空白）は最後の字に数えない（1.12）。
3. 空き＝`limit` − 行の終わり。右寄せは空き、中央揃えは空きの半分、左寄せは 0。負なら 0（1.10・3.11）。

`Placement` の腕: `arrived` 以後なら読み飛ばす（2.3）。保留の改行か `\_l` があれば `next_place` に、無ければ `place` に入れる（1.9）。行がちょうど埋まった所では、次の字がまだ置かれていないので、埋まった行の `place` に入る（1.5）。折り返しでは `place` を保つ（1.7）。

行を閉じる所は、今の 4 か所を `close_line` 1 つにまとめる。`close_line` は寄せの量を字の `inline_pos` と行の矩形に足し、`inline_pos` にも足し、`valigns` に 1 つ積む。`cursor_move` の下見は、保留の改行が無ければ、今の行の寄せの量を足した位置を起点にする（3.10）。

途中の字:

- 見える数に達したとき、保留があるか行が空なら、今と同じく走査を終える。届いた `Placement` が 1 つも無い台詞でも同じである。
- それ以外では `overrun` に入り、同じ腕で字を置き続ける。行を閉じる所・改行・`\_l` に来たら終える。行の厚みは、読み進めた字では変えない（4.9）。
- `finish` は、読み進めた字まで含めた幅で寄せの量を決めてから、見せる字の数へ切り詰める。

全文の選び方（`actor_arrange.rs`）: 1 字ずつの折り返しで、届いた項目に左寄せでない `Placement` が在るときだけ、`usable_section` で全文を取る。全文が無いか食い違えば、届いた字で並べ、（場所, 区間）ごとに 1 度だけ警告を残す（2.6）。文節と禁則の折り返しは今も全文を使うので、`arrived` を渡すだけになる。

切られた行の幅（10.10）: 行を閉じるときに `cut` が残っていれば、後ろに同じ行の字は無い。`layout_align.rs` の `extended_line` が、最後のひと続きの字と `tail` をつないだ短い列を作り、同じ規則で区切りを計算し直し（`segment_plan` か `typeset_plan`）、今の `Scan` の写しで `tail` を `overrun` として読み進める。その字の並びと終わりで `align_shift` を呼ぶので、切る前と同じ量になる。計算し直すのは、寄せてある行が `\C` で切られ、違う行に字が続くときだけである。`TypesetPlan` は作った規則 `rule` を持つ。

#### `valign`（`layout_align.rs`・`block_shift.rs`）

```rust
pub struct PositionedGlyph { /* 今の欄 */
    /// 行の厚みの向きのずれ（image px・横書きは下、縦書きは右が正・指定なしは 0）。
    pub block_shift: f32,
}

/// 行の中の、同じずれの区間（表示しない空白と印の字は飛ばし、後ろの字のずれに従う）。
pub(crate) struct BlockShifts { /* (文字の位置, 行内の始まり, ずれ) の列。全部 0 なら空 */ }
impl BlockShifts {
    pub(crate) fn of(glyphs: &[PositionedGlyph]) -> BlockShifts;
    pub(crate) fn is_empty(&self) -> bool;
    pub(crate) fn at(&self, position: u32) -> f32;
    /// 線 1 本を区間で切り、区間のずれだけ動かす。
    pub(crate) fn split(&self, rect: StrokeRect, origin: (f32, f32), mode: WritingMode) -> Vec<StrokeRect>;
}
```

行の厚みを `L`、字の大きさを `h` とする。横書きの `B` は行の基線（`fill_line_ink` が今出している、字の基線の最大）、`b` は**書体の候補列と大きさが同じ字の組だけを 1 行に置いたときの基線**で、その行の同じ組の字の基線の最大とする。

| 書字方向 | 始まりの側 | 中央 | 終わりの側 |
|---|---|---|---|
| `horizontal_tb` | `top`: `b − B` | `b − B + (L − h)/2` | `bottom`: `b − B + (L − h)` |
| `vertical_rl` | `top`（右）: `+(L − h)/2` | 0 | `bottom`（左）: `−(L − h)/2` |
| `vertical_lr` | `top`（左）: `−(L − h)/2` | 0 | `bottom`（右）: `+(L − h)/2` |

- 縦書きの列は今、em の箱の中央を列の中央に置く。だから式に書体は出ない。
- 行の字の書体と大きさが全部同じなら、`L = h` と `b = B` でずれは 0 になる（4.6）。`b` を字ごとに測らないのは、代わりの書体で出る字だけが動くのを防ぐためである。組の鍵に `FontKey` を使わないのは、太字と斜体を含み、太字だけが違う字が動くからである。
- 計算は走査の後に行ごとに 1 度行い、`valign` の無い行では飛ばす（4.7）。矩形は変えない（4.8）。
- 横書きのインク（`ink_overhang`・`ink_top_inset`）は、字ごとの基線にずれを足してから今の式で出す（4.8 の後半）。
- 丸の印と絵の印は行の厚みの中央に置かれるので、書字方向によらず `−(L − h)/2`・0・`+(L − h)/2`（`vertical_rl` は逆の符号）とする。

描く側:

- `Painter::glyph_origin` が、`MarkShift` に加えて `BlockShifts::at` を足す。大きさか書体の違う字は必ず別の走りで届くので、走りの単位で足りる。
- `BlockShifts` が空でない行は、`DrawTextLayout` でなく `draw_layout_as` で描く。空の行は今の道のまま。
- 下線は、集めた矩形を `split` で切って動かす。打ち消し線は `Painter::strike` が同じ `split` を使う。`sync_lines` が下線の寄せの答えを出すときも、覚えた線を `split` してから渡す。
- 行の範囲は、ずれの最大と最小の分だけ厚みの向きへ広げる。
- 動く字の中心（`glyph_pose`）と、丸の印の枠に `block_shift` を足す。
- 押せる範囲と帯は行の厚み全体のまま動かない（10.1）。

#### 見える窓（`layout_window.rs`・`scroll_marker.rs`）

`visible_window`・`visible_window_scaled`・`slide_ink_inside`・`block_origin`・`block_offset_at` を、`layout.rs` から中身を変えずに移す。

```rust
impl LayoutEngine {
    /// 始まりが直前の行より前へ戻った行があれば、行を始まりの位置の順に並べた番号の列
    /// （同じ位置の行は、番号のいちばん小さい 1 つ）。無ければ `None`。
    pub(crate) fn turned_back_rows(lines: &[PositionedLine], mode: WritingMode) -> Option<Vec<usize>>;
}
```

戻った行があるときの決まり（座標は、行送りの向きを正とする今の正規化のまま）:

1. あふれは、全部の行の遠い端の最大 `F` で判定する。越えていなければ送らない（5.1）。
2. 先頭の行は、位置の順の列で `F` が収まるいちばん手前の行とする。その始まりが最新の行の始まりより先なら、最新の行を先頭にする（5.3）。
3. 送りの量は、今と同じ `block_offset_at` で決める（5.5）。
4. 横書きのインクの寄せは、窓の中に収まる行のうちいちばん下まで出る行で見る。1 行先へ進めるときは、位置の順の列で 1 つ進め、最新の行の始まりは越えない。

戻る前に先頭だった行は、戻った後も `F` が収まるいちばん手前の行なので、戻った行の始まりがその行より前でない限り、送りの位置は変わらない（5.2）。描く行は今も面と交わるかで集めるので、5.4 に手は要らない。

番号の順を前提にしていた 4 か所:

| 所 | 直し方 |
|---|---|
| `window_for`・`PlaceScroll`（手動の送り） | `manual`・`auto_first`・`page_lines` を、位置の順の列の中の番号とする。戻った行が無ければ行の番号と同じ値になる（5.7・5.8） |
| `marker_visibility`（上の矢印） | 見えている先頭の、位置の順の番号が 0 より大きいか |
| `sync_lines`（下線の寄せ） | `canvas.rs` に `before_window(canvas, first, index, mode)` を足す。番号が `first` より小さければ「始まりが `first` 以前」、大きければ「始まりが `first` より前」の行を外す。戻った行が無ければ今の `index < first` と同じ答えになる |
| `pushed`（押し出された行の薄れ） | 番号でなく、行の範囲が今の送りの位置で面の始まりの側の外にあるかで見る。`PushPermit.first_visible_line` は消す |

### 描画の層

#### 影の描き（`viewbox_draw_shadow.rs`）

```rust
/// 影のある字の区間（文字の位置・筆・形態）。重なりは無く、位置の順。
pub(super) struct ShadowSpan { pub range: DWRITE_TEXT_RANGE, pub brush: ID2D1SolidColorBrush, pub style: ShadowStyle }

pub(super) struct LineDraw { /* 今の欄 */ pub(super) shadows: Vec<ShadowSpan>, pub(super) block: BlockShifts }

/// 影の回: 今の的に影だけを描く。`marked` は途中の字の描き先（無い行は空）。
pub(super) fn draw_shadows(/* draw_layout_split_at と同じ的・行・原点・変換 */
    marked: &[(&ID2D1SolidColorBrush, GlyphTarget<'_>)], shift: &MarkShift,
    block: &BlockShifts, shadows: &[ShadowSpan]) -> Result<()>;

/// ずらす量の列（image px）。`Offset` は (1, 1) の 1 つ、`Outline` は周りの 8 つ。
fn offsets(style: ShadowStyle) -> &'static [(f32, f32)];
```

- `draw_shadows` は `Painter` に影の区間を持たせて `Draw` を 1 回通す。`viewbox_draw_shadow.rs` は `viewbox_draw_glyphs.rs` の子のモジュールにし、`Painter` の私有の欄を使う（`viewbox_draw_glyph_reuse.rs` と同じ形）。
- 影の回の受け手は、走りを `clusterMap` で影の区間ごとに分け、区間の頭の送り幅の和だけ原点を進め（右から左の走りでは引き）、ずらす量ごとに `DrawGlyphRun` を呼ぶ。打ち消し線は何もしない（8.9）。
- 縦書きの回転の行列は、分ける前の走りの原点で 1 度だけ作り、進めた原点は回す前の座標で渡す。進めた原点で行列を作り直すと位置がずれる。
- ずらしは、縦書きの回転と拡大の**後**に、装置の座標へ `量 × k` の平行移動として掛ける。3 つの書字方向で同じ向きにずれ（8.1）、拡大率に合わせて広がる（8.3）。
- 色つきの字形に分けず、`ColorPath::Mono` と同じ呼び方で描く。絵文字は書体の単色の字形になり、無ければ何も描かれない（8.8）。太字・斜体・縦書き用の字形は走りに入っているので、字と同じ形になる（8.13）。
- `bake_tile` は帯の後・字の前に呼ぶ（8.4・8.5）。`bake_fade_tile` も同じ順で、`marked` を渡して呼ぶ。途中の字の影はその字の絵に焼かれるので、薄れと動きが字とそろい、薄い字を通して影は見えない（8.11）。押し出しの薄れは行の節の不透明度なので、影も同じ濃さになる（8.12）。
- `shadows` が空の行では、筆も作らず、影の回も呼ばない（11.1）。

影だけが違う隣り合う装飾の区間は、書体・大きさ・色・下線の設定へ渡す前に `line_styles_into` で 1 つにまとめる。影の境目は影の区間だけが持つので、影だけの違いで下線が 2 本に分かれない（8.6）。

影の区間は `line_draw` が組む。行の装飾の区間ごとに `TextLook.shadow` を今の定義の影 `LookLayers.shadow` に重ね、選択肢かアンカーの中の字には `ChoicePaint.shadow` を重ねる。1 つの字が両方に入るときは、`choice-marker-styling` の印と同じく列の後ろを上にし、書かれていない項目は下の値を残す。既定だけの行でも、`LookLayers.shadow` に色があれば区間は 1 つできる。

数え入れ:

- 行の範囲: `line_overhang` の答えを、`offset` なら右と下へ、`outline` なら 4 辺へ 1 画像画素広げる。`PositionedLine::ink_overhang` には足さないので、窓の寄せも行の位置も変わらない（8.6）。
- 描画範囲の外へ出た影は、今の文字の区画の縁で切れる（8.7）。面は広げない。
- 動く字の枠 `glyph_cell` は、行の中の向きに影の分を足す。
- 影のある行では、覚えた絵文字の絵を使い回さない（`reuse` に `None` を渡す）。影が先に塗ってあると、8 ビットの合成では使い回した絵と直に描いた絵の画素が一致しない恐れがある。

丸の印の影: `MarkerPaint::Dot` に影を持たせ、`dot_bitmap` が同じ絵の中に、ずらした丸を影の色で先に塗る。覚えの鍵に影の色と形態を足す。絵の印には影を付けない。

### 選択肢とアンカーの影

```rust
// areka-parsers
pub struct SpanShadowRaw { pub cursor: FontShadowRaw, pub cursor_not_selected: FontShadowRaw,
    pub anchor: FontShadowRaw, pub anchor_not_selected: FontShadowRaw, pub anchor_visited: FontShadowRaw }

// look_shadow.rs
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct SpanShadows { pub cursor: ShadowOverride, pub cursor_not_selected: ShadowOverride,
    pub anchor: ShadowOverride, pub anchor_not_selected: ShadowOverride, pub anchor_visited: ShadowOverride }
impl SpanShadows {
    pub(crate) fn resolve(raw: &SpanShadowRaw) -> (SpanShadows, Vec<ShadowIssue>);
}

// choice.rs・color.rs
pub struct ResolvedChoiceStyle { /* selected・not_selected */ pub shadows: SpanShadows }
pub struct ChoicePaint { /* fill・frame・underline・text */ pub shadow: ShadowOverride }
fn span_shadow(shadows: &SpanShadows, kind: SpanKind, hovered: bool, visited: bool) -> ShadowOverride;
```

- `resolve` は、`anchor_not_selected` の無い項目を `anchor` の項目で埋める（9.10）。ほかの埋め方はしない。残った「書かれていない」は、描くときに字の影で埋まる（9.4・9.9・9.11）。
- `span_shadow` は、アンカーでは「乗っている → `anchor`」「訪問済み → `anchor_visited`」「それ以外 → `anchor_not_selected`」の順で選ぶ。
- `choice_paints` は、印の答えを出した後に `paint.shadow` へ `span_shadow` の答えを入れる。描画方法は見ない（9.8）。選択中でないアンカーは、影のほかは `ChoicePaint::default()` のままになる。
- `ShadowOverride::default()` は「字の影のまま」なので、20 キーの無いバルーンでは `ChoicePaint` の描きは変わらない。
- 読めない値は `marker_fallbacks` の列に足す。普通のバルーンと箱で、値が変わったときに 1 度だけ警告する今の決まりをそのまま使う（9.7・9.12）。
- `MarkerDef`・`MarkerOverride` には触れない。

## 隣の spec との着地の順

`choice-marker-styling` は先に着地している前提である。着手のときに `ChoicePaint`・`choice_paints`・`marker_fallbacks`・`ColorWords` の形を確かめる。ほかは、先に `main` へ入った設計が共有の部品を決め、後の側が合わせる。

### 訪問済みの影（9.11）と `anchor-style-canon`

**約束: 訪問済みの影は、2 つの spec のうち後から着地する側がつなぐ。** 同 spec の要件・設計・タスクは `main` に入った（#835・2026-12-30）。その文書は影の 12 行を本 spec へ渡しているが、訪問済みの影をつなぐ作業は書いていない。本 spec が先に着地するときは、実装の最後に同 spec の `design.md` と `tasks.md` へ申し送りを書く。

| 順 | 本 spec がすること | `anchor-style-canon` がすること |
|---|---|---|
| 本 spec が先 | 台帳の 12 行の `owner` を本 spec へ替える。12 キーを読み、`SpanShadows.anchor_visited` に持つ。`choice_paints` は `span_shadow` の `visited` に `false` を渡す。訪問済みのアンカーは非選択中の影になる。台帳の訪問済みの 4 行にそう書く | `choice_paints` の `false` を自分の判定（`VisitedAnchors`）の答えに替え、テストを 1 つ足し、台帳の 4 行の備考を直す。`owner` は替わっているので触らない。影の値の型と読み取りには触れない。「受け取るだけのキー」の仕組みを消す（下） |
| 本 spec が後 | `span_shadow` の `hovered`・`visited` に、同 spec の `choice_paints` が選んだ `AnchorState` を写して渡す。`ChoicePaint` に `shadow` を足す。台帳の 12 行を全部「効く」と書く（`owner` は同 spec が替えている）。「受け取るだけのキー」の仕組みを消す（下） | 影の 12 キーを読まず、`ChoicePaint` に影の欄を作らない |

同 spec は `ChoicePaint.underline` を `Option<MarkerPen>`（字の色も表せる形）に替え、選択中でないアンカーにも `ChoicePaint::default()` でない値を返す。本 spec は `shadow` だけを書き足し、ほかの欄を読まないので、どちらが先でも影響しない。同 spec の「アンカーの指定が無いバルーン」は影の 12 キーを数えないので、影だけを書いたバルーンでも、アンカーの下線は今のままになる。`look.rs` は、本 spec が先なら `look_font_tag.rs` へ分かれていて、同 spec はその中の同じ所を直す。

**「受け取るだけのキー」の仕組みの後始末**: `UNOWNED_KEYS` は今 35 個で、`choice-marker-styling` が 12 個、同 spec が 19 個、本 spec が 4 個を外すと 0 個になる。一覧を空にする側（後から着地する側）が、`UNOWNED_KEYS`・`is_unowned`・`Note::Unowned`・`Decoration.unowned`・`unowned_vocab` と、それだけを見るテストを消す。本 spec が先なら `anchor*` の 19 個が残るので、テストの見本を `anchorstyle` へ替える。本 spec が後なら見本にするキーが無いので、仕組みごと消す。

### そのほか

| spec | 本 spec が後のとき | 本 spec が先のとき |
|---|---|---|
| `font-size-keywords` | 同 spec の大きさの表と読み（`look.rs` か `look_height.rs`）ごと `look_font_tag.rs` へ移す。`areka-tools.md` の行は `\f[sub,1]` だけを「出る台本」に残す | 同 spec は `look_font_tag.rs` を直す。見本の行から `\f[align,center]` は既に外れている |
| `text-combine-upright` | 影は、行の字の影の回の直後に `LineDraw::overlays` にも描く（写しの行列に同じずらしを掛ける）。重ねの写しに `block_shift` を足す。範囲には重ねのインクと影の分を足す。`extended_line` の計画の作り直しは、同 spec の計画と `tail` の印を通す。空文字の字は `align_shift` が既に飛ばす | 上の 4 つを同 spec がする。`Placement` は塊を区切らない項目として読み飛ばす |
| `balloon-inline-image` | `TextItem` の分岐に `Placement` の腕を足す。画像は送り幅を持つ字として寄せの幅に入る。画像の `block_shift` は 0、影の区間には入れない | 同 spec は `Placement` を、序数を取らず塊を終わらせない項目として扱う |
| `text-ruby` | ルビで広がった送り幅は、字の `advance` に入っていれば寄せの幅に入る。行末の字間を同 spec が幅から除くなら、`align_shift` の「行の終わり」に同じ除き方を足す。ルビに影は付けない | 同 spec が `align_shift` と影の区間を読み、ルビの扱いを決める |
| `balloon-font-file` | 変えることは無い。書体の候補列と大きさで組を分けられることだけを確かめる | 同じ |

## Data Models

永続する値は無い。寿命は次のとおり。

| 値 | 持ち主 | 消える時・変わる時 |
|---|---|---|
| 台本が望む寄せ `placement` | `Decoration` | 戻す操作。`align` だけは `\n` と効果のある `\_l`。`\c` では残る |
| 書かれた寄せ `written` と `TextItem::Placement` | `ActorTextState` | 内容と一緒に消える |
| 台本の影の指定 | `TextLook.shadow` | 戻す操作。`\n`・`\_l`・`\c` では残る（6.11） |
| 定義の影 | `LookLayers.shadow`・`ResolvedChoiceStyle.shadows` | バルーンか面が替わって解き直したとき |
| 寄せの量・ずれ | `PositionedLine`・`PositionedGlyph` | 配置を作り直すとき |

不変条件: `written` は、いつも項目の列の最後の `Placement` の値（無ければ既定）と等しい。空回しの写しも同じ手順を通るので、届いた列は全文の先頭と一致する。

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| `align`・`valign`・`shadowcolor`・`shadowstyle` の値が無い・多い・読めない | 当該の項目を変えずに続ける | `warn!`（actor・key・value・reason）。同じ指定は 1 台詞に 1 度 |
| 定義の影の色が一部だけ・読めない語 | 書かれていないとみなす | `warn!`（キー・値・理由）。定義を解き直したときに 1 度 |
| 寄せのある行で全文が使えない | 届いた字の幅で寄せる | `warn!`。（場所, 区間）ごとに 1 度 |
| 寄せの量が有限の数でない | 0 とする | 送りの側が今残している `warn!` だけ |
| 影の筆の生成・影の回の失敗 | そのフレームを見送る | 今の `device_err` の `error!` |

panic する道は足さない。

## SSP と Windows で測る値

### SSP で測るもの（正典に文が無い決め）

実装の最初のタスクで測る（11.11）。測り方は共通で、SSP に試験用のゴーストとバルーン（横書き 1 つ・`vertical,1` を 1 つ。`validrect`・`wordwrappoint` は切りのよい数にし、背景は単色）を入れ、台本を流して MCP の `dump_balloon`（拡大と透過の前の絵）の画素を数える。結果は `verification/ssp-measure.md` に、SSP の版・台本・画素の値で残す。

| 決め | 仮の答え | 測り方 | 違ったら直す所 |
|---|---|---|---|
| 1（SC8） | 縦書きの字下げは Y | 縦書きで `\_l[-40,60]\f[align,center]あいう`。中央が Y=60 から数えた範囲か、X の量だけずれるかを見る | `layout_align.rs` の `align_shift` に渡す行の始まり |
| 5 | 右端は折り返し基準と絶対上限の近い方 | `wordwrappoint` を `validrect.right` より 40 内側にして `\f[align,right]` | `align_shift` に渡す `limit`（`close_line` の 1 か所） |
| 6 | 字下げは着地した行だけ。右端は動かない | `\_l[60,]\f[align,right]` と、折り返す長さの `\_l[60,]\f[align,center]` | `close_line`（着地の位置を折り返しの後まで保つ欄を足す） |
| 7 | 行の厚みの中でそろえる。指定なしは今のまま | `\f[height,40]大\f[height,16]小` に `valign` の 3 値と指定なし。1 行だけの台詞で、行がバルーンの中を動くかも見る | 値の違いだけなら `layout_align.rs` の表。**塊が動くなら下の「骨組みを変えうるもの」** |
| 8 | いちばん先の行まで見せる | あふれる台詞の後に `\_l[,@-2lh]` で戻って字を書く。別に、10 行書いた後に先頭まで戻って 3 行書き、書いたばかりの行が全部見えるかも見る | `layout_window.rs` の戻った行の枝 |
| 9 | `offset` は右下 1 画素、`outline` は 1 画素、不透明 | 24 画素の `■` に黄色の影。縦書きでも測る | `viewbox_draw_shadow.rs` の `offsets`。濃さは影の筆の色 |
| 10 | 下線・打ち消し線・画像に影は付かない。絵文字の影は 1 色 | 下線・打ち消し線・`\_b[…,inline]`・絵文字に影を付ける | `Painter::strike` の影の枝と、`line_draw` の下線。画像は `balloon-inline-image` の塗り |
| 11 | `default`・`disable` は指定なしへ戻す | `\f[align,right]あ\f[align,default]い` | `line_placement.rs` の語の読み |
| 12 | `\f[default]` は出ている同じ行も戻す | `\f[align,right]あ\w9\w9\f[default]い` を、待ちの前後で写す | `state_placement.rs` の、一括の戻しからの呼び出し |
| 14 | ぶら下げた句読点は幅に数えない | SSP にぶら下げが在るかを先に見る。在れば、句点がちょうど越える長さで `right` | `align_shift` の決まり 2 |
| 15 | `vertical_lr` の `top` は左 | **測れない**。`vertical_lr` は areka 独自で、SSP に無い | `layout_align.rs` の表の 1 行 |

### Windows で測るもの

2 つ目のタスクで、最小の描きの試しを作って測る。どれもこの環境では**確かめていない**。

| 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|
| `DrawGlyphRun` を単色で呼んだときの絵文字の形（Segoe UI Emoji、輪郭の無い絵文字の書体） | 線画の字形が出る。輪郭が無ければ何も出ず、影なしになる（決め 17 のとおり） | 出た形が四角などの誤った形なら、`viewbox_draw_shadow.rs` で、色つきで単色の輪郭の無い走りを飛ばす |
| 縁取りで 40 字の行を焼く時間 | 4 ms 以下（60 fps の 1 フレームの 4 分の 1） | `viewbox_draw_shadow.rs`: 影を 1 度だけ透明な絵に描き、その絵を 8 回ずらして置く |
| 影のある行で、絵文字の使い回しを止める時間 | 気にならない | `bake_tile`・`bake_fade_tile` の `reuse` の条件 |
| 中央揃えの半端な位置と、1.25・1.5 倍の影のにじみ（開発者が実機で見て、丸めるかを決める） | 丸めない | 位置は `align_shift` の終わり、影は `offsets` に `k` を掛ける所で丸める。押せる範囲は同じ位置を読むのでずれない |
| `valign` で基線が段になる行の下線と打ち消し線の見え方 | 字ごとの段になり、太さと位置は DirectWrite が行で平均した値のまま | `block_shift.rs` の `split`（区間ごとに下線を集め直す形へ替える） |
| 大きさの違う字の、今の実際のそろえ方 | 横書きは基線、縦書きは列の中央 | `layout_align.rs` の表の基準 |
| 影の行の、走りを分けた字の位置 | 字と同じ | `viewbox_draw_shadow.rs` の区間の原点の足し算 |

### 骨組みを変えうるもの

- **決め 7 だけが、設計の一部の骨組みを変えうる**。SSP の `valign` が行の塊をバルーンの中で動かすなら、`block_shift`・`BlockShifts`・`Painter` への足し込みは要らなくなり、代わりに見える窓の送りの量へ足す形になる。その場合は `valign` の 3 タスクを始める前に実装を止めて開発者へ報告し、要件 4 と本書を直す。`align` と影の設計は変わらない。だから `valign` は、測りの後、影の描きより後に置く。
- ほかの決めと Windows の値は、表の「直す所」だけで済む。

## Testing Strategy

位置のテストは `FixedMetrics` と `RaisedMetrics`（基線が大きさの 0.8 倍・書体名ごとに割合を変えられる）で、横書きと 2 つの縦書きを同じ表で回す。

### 変更の前に残すもの（最初の 2 タスク）

- 指定の無い台詞の位置の表。大きさと書体の違う字が並ぶ行・折り返し・改行・`\_l`・途中の見える数を、3 つの書字方向 × 3 つの折り返しで今のコードから書き出し、`layout_align_tests.rs` に定数で置く（11.1・11.10）。
- Windows の画素。`tests/choice_marker_pixels_test.rs` の書き出しと比べの仕組みに場面を足し、変更の前の絵を手元に残す。

### 純粋層

- `align`: 右・中央・左・語の誤り・`default`。1 行に 2 つ、改行の前後、折り返しの前後、行がちょうど埋まった所、行の幅が範囲より広い、消した空白、ぶら下げ（1.1〜1.15）。
- `\_l`: 着地した位置からの中央・右、折り返しの後、行内の向きを省く、`@` の起点、効果の無い `\_l[,]`、範囲の終わりを越えた着地（3.1〜3.11）。
- 途中の字: 見える数を 0 から全部まで 1 ずつ増やし、同じ寄せの間は、出た字の位置が 1 度も変わらないこと。まだ届いていない `Placement` が効かないこと。3 つの折り返しで見る（2.1〜2.5）。全文を渡さないときと、食い違う全文を渡したときに、字の数が減らないこと（2.6）。
- `\C`: 中央揃えの行を途中で切り、`\n` の後に足した字で、残った字の位置が変わらないこと。折り返す文節の途中・禁則のひと続きの途中でも同じこと。同じ行に足したときは、つないだ幅の位置になること（10.9・10.10）。`\C\nか` のように改行から始まる追記でも同じこと。流れの `\s` で残った字が動かないこと、空の箱へ移った字が次の字で動かないこと（10.11）。
- 状態: `\n` の後にバルーンの 2 層を差し替えても、前の `align` がよみがえらないこと（`applied` の当て直し）。箱への写し、`font.follow`、`\c` の後の保持、`\f[default]`・`\f[disable]`（10.3〜10.8）。
- `valign`: `RaisedMetrics` で `bottom` と指定なしが違う位置になること。書体と大きさが同じ行では、色が違っても 0 になること。太字だけが違う行と、代わりの書体で出る字のある行でも 0 になること。書体だけが違う行。行の矩形が変わらないこと。インクの寄せの量が動いた後の字で決まること。印の字で始まる区間（4.1〜4.11）。
- 窓: 4 行であふれた後に 2 行目へ戻ると送りが保たれること。最新の行が範囲の始まりより手前に戻る場合。負の改行。戻った行が無い、大きさの混ざる台詞で今の式と同じ答えになること。手動の送りが位置の順に動き、最後が自動の位置と一致すること。3 つの書字方向（5.1〜5.8）。
- 影の値: 色の書き方・`none`・`default`・`disable`・形態だけの指定と、後からの色の指定。定義の一部だけ・`none`・読めない値・無効表示の層・面ごとの上書き・箱（6.1〜6.11・7.1〜7.7）。
- 選択肢とアンカーの影: 20 キーの有無 × 乗っているか × 訪問済みで `span_shadow` と `ChoicePaint.shadow` を見る。`none`、書かれていない項目、アンカーが選択肢を包む場合、`cursor.blendmethod` が在る場合（9.1〜9.12）。定義に `cursor.font.shadowcolor.*` だけが在り、台本が `\f[shadowstyle,outline]\q[はい,OnYes]` のとき、乗せた選択肢が縁取りになること（9.4）。
- 検査の答え: 4 つのキーの読める値が `ignored` にならないこと（11.3）。

### 結線（`actor_align_tests.rs`）

- 正典の記述例を、本番と同じくタグごとに分かれた合図で流す。3 行の位置と、3 行目が最後のタグの時刻に右へ動くことを見る（11.5）。
- **覚えの確かめ**: 字を全部出した後に `\f[align,right]` だけが届いたフレームで、並べ直されて字と押せる範囲が動くこと。次のフレームでは並べ直されないこと（1.5・10.2）。
- 表示中に面・バルーン・字の大きさの定義を替えると、新しい範囲で決め直されること（2.7）。
- 寄せの無い台詞で、全文の警告が増えないこと。
- 影の無いバルーンで `\f[color,red]注意\f[color,default]です\f[shadowcolor,none]が` を出した後、影のあるバルーンへ替えると、「注意」「です」に影が付き、「が」に付かないこと。逆向きの切り替えでも、定義の影だけが消えること（7.7）。

### 画素（Windows）

- `offset` と `outline` の画素を、横書きと 2 つの縦書き・拡大率 1.0 と 2.0 で読み戻す。隣の字の上に影が載らないこと。隣の行が欠けないこと。描画範囲の外に影が出ないこと。絵文字の影が 1 色であること（11.6・8.1〜8.9）。
- 影だけが違う隣り合う 2 字で、字の画素が影なしと一致すること（走りを分けても字が動かない・8.6）。既定でない大きさと下線つきの字、右から左の字、縦書きの英数字の途中で影が変わる場面も見る（8.13）。
- 途中の字: 不透明度 0.5 の字と影が、不透明の絵を 0.5 で置いた画素と一致すること。動いている字で影の端が欠けないこと（8.10〜8.13）。
- 選択肢に乗る前と離れた後の画素が一致し、押せる範囲が変わらないこと（9.6）。
- `valign` の行の下線・打ち消し線・帯。寄せた行の選択肢の帯と字のずれ（10.1）。
- `ChoicePaint::default()` の行と、指定の無い行の画素が、変更の前と一致すること（11.1）。

### 記録

- 実機で中央・右・2 つの影・選択肢のホバーを横書きと縦書きで表示し、欠けと押せる範囲のずれが無いことを `verification/signoff.md` に残す（11.9）。

## Requirements Traceability

| Requirement | Components | Interfaces |
|---|---|---|
| 1.1, 1.2, 1.3, 1.10, 1.11, 1.12 | 寄せの配置 | `align_shift` の決まり 1〜3 |
| 1.4 | 寄せの配置 | 行内の向きの座標だけを使う |
| 1.5, 1.6, 1.7 | 寄せの配置・寄せの状態 | `Placement` の腕・`FrameKey.items` |
| 1.8, 1.9 | 寄せの状態・寄せの配置 | `sync_placement` の 3・`next_place` |
| 1.13 | 寄せの配置・計画 | 折り返しは寄せる前の位置で判定・`Placement` を読み飛ばす |
| 1.14, 1.15 | 寄せの状態 | `Note::Align`・`warn_once` |
| 2.1, 2.2, 2.4 | 寄せの配置 | `overrun` |
| 2.3 | 寄せの配置 | `arrived` |
| 2.5 | 寄せの配置 | 見える数の決め方（今のまま） |
| 2.6 | 寄せの配置 | `usable_section` と届いた字 |
| 2.7 | 寄せの配置 | `FrameMemo.input`（今のまま） |
| 3.1, 3.2, 3.3 | 寄せの状態 | `\_l` の効果の見分け |
| 3.4, 3.5, 3.6, 3.7, 3.9, 3.11 | 寄せの配置 | `align_shift` |
| 3.8, 3.10 | 寄せの配置 | `close_line`・`cursor_move` の下見 |
| 4.1, 4.2, 4.3, 4.6, 4.7 | `valign` | ずれの表 |
| 4.4, 4.5, 4.10, 4.11 | 寄せの状態 | `LinePlacement.valign` |
| 4.8, 4.9 | `valign` | 矩形は変えない・`fill_line_ink`・見えている字の厚み |
| 5.1, 5.2, 5.3, 5.5, 5.6, 5.7 | 見える窓 | `turned_back_rows`・`visible_window_scaled` |
| 5.4 | 見える窓 | `collect_lines`（今のまま） |
| 5.8 | 見える窓 | `window_for`・`PlaceScroll` |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6 | 影の値 | `apply_font_tag` の `shadowcolor` |
| 6.7, 6.8, 6.9 | 影の値 | `shadowstyle`・`ShadowOverride::over` |
| 6.10, 6.11 | 影の値 | `warn_once`・`Decoration`（今のまま） |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6 | 影の値 | `read_shadow`・`overrides` |
| 7.7 | 影の値・影の描き | `LookLayers.shadow`・描くときの重ね・`same_input`（今のまま） |
| 8.1, 8.2, 8.3 | 影の描き | `offsets` |
| 8.4, 8.5 | 影の描き | 描く順 |
| 8.6, 8.7 | 影の描き | `line_overhang`・文字の区画の縁 |
| 8.8, 8.9, 8.13 | 影の描き | 影の回の受け手 |
| 8.10, 8.11, 8.12 | 影の描き | `bake_fade_tile` の `marked` |
| 9.1, 9.2, 9.3, 9.4, 9.5, 9.8 | 選択肢とアンカーの影 | `span_shadow`・`ShadowOverride::over` |
| 9.6 | 選択肢とアンカーの影 | `ChoicePaint.shadow` が鍵に入る |
| 9.7, 9.12 | 選択肢とアンカーの影 | `marker_fallbacks` |
| 9.9, 9.10, 9.11 | 選択肢とアンカーの影 | `SpanShadows::resolve`・`span_shadow` の `visited` |
| 10.1, 10.2 | 寄せの配置・`valign` | `inline_pos` を読む今の道・`BlockShifts::split` |
| 10.3, 10.4, 10.5, 10.6, 10.7 | 寄せの状態 | `reset_look_to`・`sync_placement`・`ScriptDelta` |
| 10.8, 10.9, 10.10 | 寄せの状態・寄せの配置 | `start_append`・`extended_line` |
| 10.11 | 寄せの状態 | `take_rest` の境目 |
| 11.1, 11.2, 11.10 | 通しのテスト | 位置の表・画素の比べ |
| 11.3 | 影の値・寄せの状態 | `classify_font_tag` |
| 11.4, 11.5, 11.6 | 通しのテスト | Testing Strategy |
| 11.7, 11.8 | 記録と実機 | File Structure Plan の「文書」 |
| 11.9 | 記録と実機 | `verification/signoff.md` |
| 11.11 | 測りと基準 | 「SSP と Windows で測る値」 |

## Implementation Order

1. SSP の測り → 2. Windows の測りと変更の前の基準。
3. `look.rs` の分割（動きを変えない 1 コミット）。
4. 影の値 → 影の描き → 選択肢とアンカーの影。
5. 寄せの状態 → 寄せの配置 → 見える窓。
6. `valign`（影の描きの後。`Painter` の同じ所を触るため）。
7. 通しのテスト → 記録と実機。

4 と 5 は同じファイルをほとんど触らないので、`state_decoration.rs` の欄だけを先にそろえれば並べて進められる。

## 設計の討議で決めたこと

2026-12-30 の設計の討議で、7 件を推奨案で確定した（開発者から承認を任された `/kiro-wave` の親セッションが承認）。後で変えるときは、右の所だけを直す。

| # | 決め | 理由 | 直す所 |
|---|---|---|---|
| 1 | 丸の印の影は不透明の影の色で描く。丸は不透明度 0.64 なので、重なる所では影が透けて見える | 決め 9 は「影の色は不透明」、決め 10 は「印の字を含む」と書く | `dot_bitmap` |
| 2 | 中央揃えの位置と影のずれを、装置の画素へ丸めない | 要件の文面どおりになる。`choice-marker-styling` の枠も丸めない | `align_shift`・`offsets` |
| 3 | 横書きの `valign` の基準は、同じ書体と大きさの字をまとめて測った基線 | 字ごとに測ると、代わりの書体で出る字だけが動き、4.6 と合わなくなる | `layout_align.rs` |
| 4 | `\C` の後、字より先に `\f[align,…]` か `\f[default]` が残った行に効いたときは、残った字の幅だけで決め直す | 右寄せで、出ない字の分だけ右に空きが残るのを避ける | `Scan.cut` を消す条件 |
| 5 | 流れの `\s` で残る側に境目を置くのは、寄せの指定が在る場所だけ | 寄せの無い台詞の折り返しを変えない | `take_rest` |
| 6 | 縁取りを焼く時間の目安は、40 字の行で 4 ms 以下 | 要件に数が無い | 「Windows で測るもの」の表 |
| 7 | descript の影の語は、大文字と小文字を区別しない | `choice-marker-styling` の `cursor.style` とそろう | `read_shadow` |

危険:

- `valign` は SSP の動きを確かめていない。測りを先に置いて手戻りを抑える。
- `Painter` を変える spec が並ぶと、`viewbox_draw_glyphs.rs` が 1,000 行を越える。着手のときに行数を測り直す。
- 押し出された行の見分けを番号から位置へ替える。今の `balloon-scroll-fade` のテストが、期待値を変えずに通ることを条件にする。

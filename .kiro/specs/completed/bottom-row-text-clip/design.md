# 設計: bottom-row-text-clip

## Overview

**Purpose**: バルーンの台詞を読む利用者に、最下行の字の下の部分（`g`・`y` などのベースラインより下へ伸びる所）を欠けさせずに見せる（件 1）。あわせて、同じ文字の層に残る拾い残し（差し込み口の付け替えの守り・右から左の下線の檻・下線の矩形を決める関数の使われない引数・箱の押下の後の記録の無い道・validrect の近い辺が画像の外へ解ける道）を片づける（件 2〜6）。

**Users**: バルーンの台詞を読む利用者（件 1・件 6）と、文字の層を保守する開発者（件 2〜5）。

**Impact**: 横書きの見える窓は、今の数え（行の矩形の下端）で先頭の行と送りを決めた後、最下行の**字が実際に塗るインクの下端**が境界を越えた分だけ全体を上へ寄せる（寄せきれなければ 1 行送る）。インクは配置の時点で計測器（`GlyphMetrics`）が字ごとに答え、配置の結果（`PositionedLine`）に載る。寄せは描く拡大率の装置の画素へ切り上げるので、見える窓に拡大率を渡す口（`LayoutEngine::visible_window_scaled`・`scroll_marker::window_for` の `contract`）を足す。validrect の左と上は解く所で画像の端（0）に切る。

### Goals

- 最下行の字の下の部分が文字の領域の下端で欠けない（実 GPU の読み戻しで欠けた画素 0）。
- 数え方を純粋層（配置と見える窓）に置き、本番と純粋な檻（`kero_menu_capacity_test.rs` など）が同じ数え方を見張る。
- 1 フレーム遅らせる形を取らない。数えるのに新しい行の TextLayout を作らない（今の字ごとの試しの TextLayout から読む）。
- 件 2〜6 を、それぞれ 1 か所の直しと檻で閉じる。

### Non-Goals

- 文字の面を validrect より広げること（09-05 の裁定）。
- 縦書きの数え方（縦書きの字のはみ出しは範囲外。縦書きの行のインクの量は 0 のまま）。
- 下線の引き方・行の高さと行送り・折り返しの基準・字の形。
- 手動の送り（矢印）の位置の決め方（`block_offset_at` は変えない）。

## Boundary Commitments

### This Spec Owns

- 横書きの行の「インクの遠い側の量」（`PositionedLine::ink_overhang`）の定義と、それを配置で埋める仕組み。
- `GlyphMetrics` の字ごとのインクの問い（`horizontal_ink`・`horizontal_ink_styled`）と、その本番の答え（`DWriteMetrics` の試しの TextLayout から読む）。
- `visible_window` の横書きの寄せ（最下行のインクの下端が境界を越えた分だけ全体を上へ寄せる・装置の画素へ切り上げる）。
- 付けた文字の区画の持ち主（差し込み口）と今の結線の突き合わせ（件 2 の守り）。
- `underline::stroke_rect` の引数の形（`origin` を外す）。
- 箱の押下の後に「済み」にできない道の記録（`areka-input` の `dispatch_selection`）。
- `TextRegion::resolve` での近い辺（左・上）の切りと、その作者向けの警告。
- `doc/COMPAT_ARCHITECTURE.md` §8 の 2 か所（最下行の SSP との違いの新しい行・縦書きの列の上限の行の但し書き）。

### Out of Boundary

- 下線の位置と寄せ（`underline.rs` の `pull_inside*`）・下線の見た目（`anchor-style-canon`・`choice-marker-styling`）。
- 行送りの値と行の矩形の丈（`text-ruby` が `line_height` で変える）。
- 見える窓の他の拡張（`balloon-scroll-fade`・`balloon-markers`・`text-align-shadow-canon`）。
- 行の TextLayout の生成とキャッシュ（`draw_line_store.rs`）・描き替えの範囲（`LineOverhang`）。この spec は数えるのに行の TextLayout を使わない。
- 縦書きの字の欠け・右から左の段落を本番で作ること（`DirectionRecipe` は横書きに左から右だけ）。
- 箱の押下の入口（`shell_box_handler.rs` の `locate`・`read_point`）と、箱の檻が `RuntimeWiring` 無しで回る形。

### Allowed Dependencies

- 純粋層（`layout.rs`・`layout_scan.rs`・`layout_styled.rs`・`region.rs`）は `windows` を使わない（`lib.rs` の `PURE_SOURCES` の決まり）。インクは `GlyphMetrics` の口からだけ入る。
- COM 層（`draw_metrics.rs`）は今の試しの TextLayout（`create_line_layout`）と `wintf::com::dwrite::DWriteTextLayoutExt` を使う。新しい依存は足さない。
- 提示（`actor_present.rs`）は `surface.rs` の公開の口だけを使う。
- 入力の層（`areka-input`）は今の `tracing` の記録だけを足す。

### Revalidation Triggers

- `PositionedLine` の形（欄の追加）を変えたとき: `PositionedLine` を字面で組む所（`canvas.rs` の檻・`choice_test_support.rs`）と、行を作る spec（`text-ruby`・`text-typesetting`）。
- `GlyphMetrics` に口を足したとき: 計測器を包む実装（`kero_menu_capacity_test.rs` の `LegacyPitchMetrics` など）は既定の実装（インク 0）を受け継ぐ。本物の値が要る包みは自分で委ねる。
- `visible_window` のあふれ判定を変えたとき: `balloon-scroll-fade`・`balloon-markers`・`text-align-shadow-canon`（見える窓を変える spec）と `text-ruby`（行送り）。インクの量は行ごとの欄なので、行送りが変わっても同じ口で済む。
- `TextRegion::left()`・`top()` の値が変わる入力（近い辺が画像の外のバルーン）: 文字の面の位置・面の中の座標を引く所（`actor_present.rs`・`canvas.rs`・`choice.rs`）は同じ口を通るので変更は要らないが、新しい読み手を足す spec は切った値を受ける。
- `stroke_rect` の引数の形: 下線の見た目を変える spec（`anchor-style-canon`・`choice-marker-styling`）。

## Architecture

### Existing Architecture Analysis

- 「最下行が収まるか」は `LayoutEngine::visible_window`（`layout.rs`・純粋）が決め、横書きは `far = rect.bottom`（行の上端＋その行の字の em の最大値）と `region.bottom()` を比べる。本番は `scroll_marker::window_for` → `visible_window`（`actor_present.rs` の提示）。手動の送りと `page_lines` も同じ答えから作る。
- 文字の面は validrect（遠い辺は画像で切った値）ちょうど。面の下端より下へ塗る字は面で切れる。
- 字の送り幅は `GlyphMetrics::advance`／`advance_styled` で測る。本番の `DWriteMetrics` は「計測鍵と字」ごとに 1 度だけ試しの TextLayout（行と同じ生成口 `create_line_layout`・行送りの軸の箱＝字の大きさ）を作り、送り幅を覚える。この TextLayout はインクの下端と基線も持っている。
- 行の TextLayout（描く段・`draw_line_store.rs`）は `GetOverhangMetrics` を測るが、描く段は `visible_window` より後にあり、しかも下線の線のはみ出しを合わせて持つ（下線の有無で数えが変わってはならない）。数えには使わない。
- 文字の面の位置・面の中の座標は、どれも `TextRegion::left()`・`top()` を引く（`actor_present.rs`・`canvas.rs`・`choice.rs`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Probe[DWriteMetrics probe layout] --> InkQuery[GlyphMetrics horizontal ink]
    InkQuery --> LayoutPost[layout post pass]
    LayoutPost --> Lines[PositionedLine ink overhang]
    Lines --> Window[visible_window]
    Window --> WindowFor[scroll_marker window_for]
    WindowFor --> Present[actor_present]
    Present --> Draw[ViewboxExecutor render]
    Resolve[TextRegion resolve near edge clip] --> LayoutPost
    Resolve --> Present
    Resolve --> RegWarn[registration warn once]
    Present --> SlotGuard[slot owner guard]
```

**Architecture Integration**:
- 選んだ形: **案 A（純粋層で数える）**。インクは配置の時点で計測器が答え、行の欄に載る。見える窓は欄を読むだけ。寄せを装置の画素へ切り上げるため、本番の `window_for` は描く拡大率（`ScaleContract`）を受けて `visible_window_scaled` を呼ぶ。拡大率を持たない呼び手（試験の 30 か所余り）は今の `visible_window`（拡大率 1.0）のまま。
- 境界: インクを測るのは COM 層の計測器だけ、組み合わせ（行ごとの最大）は純粋層、数えるのは見える窓だけ。
- 守る今の形: 計測器の注入点の決まり（「metrics 依存の唯一の口」）・字ごとの計測の記憶（台詞の切れ目で捨てる規則）・見える窓の純関数（失敗経路なし）・警告は登録口で値の変わり目に 1 回（`warn_ignored_origin` の前例）。
- 新しい物の訳: `GlyphInk`（字ごとの答えの型）・`PositionedLine::ink_overhang`（行ごとの答え）・`TextRegion::clipped_near`（切った事実を登録口へ運ぶ）・`TextSurface::slot_owner`（守りが持ち主を問う口）。どれも 1 つの要件のための最小の口。
- steering: 純粋層に `windows` を入れない・ログの無い失敗の道を作らない（件 4・件 6 の警告・件 2 の作り直しの記録）・GPU のテストは実 GPU・1 ファイル 1,000 行以下。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 文字の計測 | DirectWrite（`windows` 0.62・ワークスペースのピン） | 字ごとの基線とインクの下端（`GetLineMetrics`・`GetOverhangMetrics`）を今の試しの TextLayout から読む | 新しい依存なし |
| 描画の檻 | Direct2D・実 GPU（`GraphicsCore`） | 読み戻しで欠けた画素・下線の位置を比べる | WARP は使わない |
| 記録 | `tracing` | 件 2・件 4・件 6 の記録 | `logging.md` の決まり |

## File Structure Plan

### Modified Files（本番）

- `crates/areka-emo-text/src/layout.rs` — `GlyphInk` 型（`ink_top` を含む）、`GlyphMetrics::horizontal_ink`・`horizontal_ink_styled`（既定の実装）、`PositionedLine::ink_overhang`・`ink_top_inset` 欄、横書きの見える窓の寄せ（`slide_ink_inside`）と拡大率を受ける `visible_window_scaled`。
- `crates/areka-emo-text/src/scroll_marker.rs` — `window_for` が描く拡大率（`&ScaleContract`）を受け、自動の窓を `visible_window_scaled` で決める。
- `crates/areka-emo-text/src/layout_scan.rs` — `finish_line` が欄を 0 で作る。`layout_inner` の終わりで、横書きのときだけ行ごとにインクの量を埋める（後の 1 回の走査）。
- `crates/areka-emo-text/src/layout_styled.rs` — `glyph_style_ink`（字 1 つの見た目を引いて問う・`glyph_style_advance` と同じ分け方）と `line_ink_overhang`（行ごとの組み合わせ）。
- `crates/areka-emo-text/src/draw_metrics.rs` — `DWriteMetrics` の記憶の値を「送り幅」から「送り幅・基線・インクの下端」へ広げ、2 つの口を上書きする。
- `crates/areka-emo-text/src/region.rs` — `resolve` で `left`・`top` を 0 に切り、切った解決値を `clipped_near` に載せる。
- `crates/areka-emo-text/src/actor_decoration.rs` — `warn_clipped_near_edges`（近い辺を切った作者向けの警告・`warn_ignored_origin` の隣）。
- `crates/areka-emo-text/src/actor_attach.rs` — 登録口で `warn_clipped_near_edges` を呼ぶ（1 行）。
- `crates/areka-emo-text/src/actor_box.rs` — 箱の登録で `warn_clipped_near_edges` を呼ぶ（1 行）。
- `crates/areka-emo-text/src/actor_present.rs` — 付けた区画の持ち主が今の差し込み口と違えば捨てて作り直す守り（件 2）。面の切りの古くなる注記（「左と上は切らない」）を直す。`window_for` へ描く拡大率を渡す。
- `crates/areka-emo-text/src/surface.rs` — `TextSurface::slot_owner`（差し込み口の区画なら持ち主・箱なら `None`）。
- `crates/areka-emo-text/src/underline.rs` — `stroke_rect` から `origin` を外す（件 5）。突き合わせで右から左がずれていれば同じ関数を直す（件 3・Requirement 4.3）。
- `crates/areka-emo-text/src/viewbox_draw_render.rs` — `stroke_rect` の呼び手 2 か所。
- `crates/areka-input/src/balloon.rs` — `dispatch_selection` の `runtime` が `None` の枝で、選択肢のときだけ `error!`（件 4）。

### Modified Files（檻・試験の支え）

- `crates/areka-emo-text/src/layout_visible_window_tests.rs` — インクで数える純粋な檻（偽の計測器）。
- `crates/areka-emo-text/src/viewbox_draw_line_gap_band_tests.rs` — 件 1 の実 GPU の読み戻しの檻（面を高くした対照との比べ）・`DWriteMetrics` の字ごとのインクの実測・下線の有無で配置が同じこと。モジュールの頭の表に行を足す。
- `crates/areka-emo-text/tests/kero_menu_capacity_test.rs` — 本体側（面 0・4 行）と相方側（3 行）の実物の資産で、仮名だけの最下行は寄せも送りもせず、`g`・`y` の最下行は先頭の行を送らずに越えの分（拡大率 1.0 の画素へ切り上げ）だけ寄せること。
- `crates/areka-emo-text/src/actor_underline_present_tests.rs` — 期待値の書き換え（Requirement 8.4・下の「期待値の変わる檻」）。
- `crates/areka-emo-text/src/canvas.rs`（中の檻）・`crates/areka-emo-text/src/choice_test_support.rs` — `PositionedLine` の字面に欄を足す。
- `crates/areka-emo-text/src/actor_region_collapse_present_tests.rs` — 件 2 の守りの檻・件 6 の面の位置と当たりの一致の檻。
- `crates/areka-emo-text/src/region_tests.rs` — 件 6 の解く所の切りの檻。
- `crates/areka-emo-text/src/actor_region_warn_tests.rs` — 件 6 の警告が 1 回の檻（887 行＋約 60 行）。
- `crates/areka-emo-text/src/underline_tests.rs` — `stroke_rect` の新しい形（0 でない原点の 5 か所は原点を `baseline_origin` に足した値で書き直す）。
- `crates/areka-emo-text/src/viewbox_draw_underline_tests.rs` — 右から左の横書きの下線の実 GPU の檻（件 3）・`stroke_rect` の呼び手 4 か所。
- `crates/areka-emo-text/src/viewbox_draw_decoration_tests.rs` — `stroke_rect` の呼び手 1 か所（973 行・1 行の変更）。
- `crates/areka-input/src/balloon_choice_settle_tests.rs` — 件 4 の檻。
- 期待値が変わったときだけ: `crates/areka-emo-text/tests/scale_invariance_test.rs`・`tests/pipeline_test.rs`・`tests/areka_balloon_fixture/wrapping.rs`・`tests/staysee_balloon_fixture/wrapping.rs`（実の計測器で `visible_window` を呼ぶ）。

### Modified Files（文書）

- `doc/COMPAT_ARCHITECTURE.md` §8 — 新しい行「最下行の字の下の部分（descent）と validrect の下端」（SSP 2.9 系は外へ描いて送らない・areka は見えている行をまとめて上へ寄せ、寄せきれないときだけ 1 行送る）。203 行の「縦書きで列が並ぶ範囲の上限＝`validrect.left`」に「画像の外へ解けたときは画像の端」の但し書き。
- `doc/ukadoc-coverage/ledger/assets.toml` — `validrect.left`・`validrect.top` の項の `note` の「記録」に、画像の外へ解けたときの `warn!` を書く（項の書き方の決まり「正典から外れた値を書いたときに記録が出る項目では、その記録をこの下の行に書く」）。
- `.kiro/steering/roadmap.md` C31 の ⑥ の行 — 一覧の外で触るファイル（下の「ウェーブの一覧への書き足し」）。設計の討議で一覧が決まった後に書き足す。

新しいソースファイルは足さない（`lib.rs` の席を取らない）。

### ウェーブの一覧への書き足し（C31 ⑥ の外で触る emo-text のファイル）

`layout_scan.rs`・`layout_styled.rs`・`draw_metrics.rs`・`actor_decoration.rs`・`actor_attach.rs`・`actor_box.rs`、檻の `layout_visible_window_tests.rs`・`viewbox_draw_line_gap_band_tests.rs`・`viewbox_draw_underline_tests.rs`・`viewbox_draw_decoration_tests.rs`・`underline_tests.rs`・`region_tests.rs`・`actor_region_warn_tests.rs`・`actor_region_collapse_present_tests.rs`・`actor_underline_present_tests.rs`・`choice_test_support.rs`・`tests/kero_menu_capacity_test.rs`。同じ C31 の他の 5 本は emo-text に触らないので、重なりは 0（一覧に足す記録だけ）。`scroll_marker.rs` は `window_for` に描く拡大率を渡す口を足す（寄せを装置の画素へ切り上げるため）。

## System Flows

```mermaid
sequenceDiagram
    participant Present as actor_present
    participant Layout as LayoutEngine
    participant Metrics as DWriteMetrics
    participant Window as visible_window
    Present->>Layout: layout_styled when memo key changed
    Layout->>Metrics: advance per glyph
    Layout->>Metrics: horizontal ink per glyph after scan
    Metrics-->>Layout: baseline and ink bottom from cached probe
    Layout-->>Present: lines with ink overhang
    Present->>Window: window_for lines region mode
    Window-->>Present: first visible line and offset
    Present->>Present: render with window in same frame
```

- インクは配置（memo の作り直し）の中で決まり、同じフレームの見える窓の決めに使われる。1 フレーム遅れない。
- 計測は「計測鍵と字」ごとに 1 度（送り幅と同じ試しの TextLayout から読む）。台詞の切れ目の捨て方も送り幅と同じ。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 実 GPU で欠けを測る（下線の区間・下線の無い字・高い面の対照） | BottomRowInkCage | 読み戻し・`visible_window` | 檻 |
| 1.2 | 3 つの位置と欠けた画素の量を記録 | BottomRowInkCage | 檻の失敗の文・Implementation Notes | 檻 |
| 1.3 | 下線の無い字で欠けないなら見立てを記録し直す | BottomRowInkCage | 手順 | 檻 |
| 1.4 | 直した後に実機で撮る | Validation Hooks | MCP `dump_balloon` | 実機 |
| 1.5 | 実機の根は `target\` の下 | Validation Hooks | 手順 | 実機 |
| 2.1 | インクの下端で数え、越えた分だけ寄せる（寄せきれなければ送る） | LineInkCount・DWriteInkProbe | `GlyphMetrics::horizontal_ink*`・`PositionedLine::ink_overhang`・`ink_top_inset`・`visible_window_scaled` | 配置→見える窓 |
| 2.2 | 欠けた画素 0 | LineInkCount・BottomRowInkCage | 読み戻し | 檻 |
| 2.3 | 面を広げない | LineInkCount（面に触れない） | `actor_present.rs` の面の寸は不変 | — |
| 2.4 | 下線の有無で行の位置と数を変えない | DWriteInkProbe（試しに下線を焼かない）・BottomRowInkCage | 計測鍵に下線が入らない | 檻 |
| 2.5 | 字の形とほかの行の位置は同じ | LineInkCount（送りの量の式は不変） | `block_offset_at` | — |
| 2.6 | 行の数が変わる台詞の記録 | 期待値の変わる檻・Implementation Notes | 手順 | 檻 |
| 2.7 | 最下行の字の下の部分が面の内側で塗られる檻 | BottomRowInkCage | 読み戻し | 檻 |
| 2.8 | インクが内側なら送らない | LineInkCount・VisibleWindowInkCage・`kero_menu_capacity_test.rs` | `visible_window` | 檻 |
| 2.9 | SSP との違いを §8 に記録 | CompatDocs | §8 の新しい行 | — |
| 3.1 | 付け替えの道を読んで記録 | SlotOwnerGuard（設計の記録） | 本書「件 2 の読み」 | — |
| 3.2 | 差し込み口が替われば外して作り直す | SlotOwnerGuard | `TextSurface::slot_owner` | 提示 |
| 3.3 | 付け替えの檻 | SlotOwnerGuard | 檻 | 提示 |
| 4.1 | 右から左の下線を D2D の下線と実 GPU で比べる | RtlUnderlineCage | `shoot_d2d`・`collect_underlines`・`stroke_rect` | 檻 |
| 4.2 | ずれたら赤・軸と量を示す | RtlUnderlineCage | 失敗の文 | 檻 |
| 4.3 | ずれていたら直す | StrokeRectShape | `stroke_rect` | — |
| 4.4 | 縦書きの檻と同じ道具・ベースラインの決めを踏まえる | RtlUnderlineCage | `shoot_d2d`・offset の戻し | 檻 |
| 5.1 | `origin` を外す | StrokeRectShape | `stroke_rect(raw)` | — |
| 5.2 | 使い道を決めた場合 | StrokeRectShape（使い道は作らない＝適用しない） | — | — |
| 5.3 | 本番の下線の位置を変えない | StrokeRectShape | 本番は (0,0) だった | — |
| 6.1 | 済みにできない道を `error!` で 1 回 | SettleSkipLog | `dispatch_selection` | 押下 |
| 6.2 | アンカーでは出さない | SettleSkipLog | 種類の分け | 押下 |
| 6.3 | 送り出しと記録は今のまま | SettleSkipLog | — | 押下 |
| 6.4 | 檻 | SettleSkipLog | `balloon_choice_settle_tests.rs` | 檻 |
| 7.1 | 近い辺を解く所で 0 に切り、全部が同じ値を使う | NearEdgeClip | `TextRegion::resolve`・`left()`・`top()` | 解く→配置・提示 |
| 7.2 | 作者の誤りとして警告を 1 回 | NearEdgeClip・NearEdgeWarn | `TextRegion::clipped_near`・`warn_clipped_near_edges` | 登録口 |
| 7.3 | 面を validrect より広げない | NearEdgeClip | 面＝切った validrect | — |
| 7.4 | 画像の中に解けるなら今と同じ | NearEdgeClip | `max(0)` は非負に恒等 | — |
| 7.5 | 面の位置と当たりの座標が一致する檻 | NearEdgeClip | 檻 | 提示 |
| 7.6 | §8 の行に但し書き | CompatDocs | §8 | — |
| 8.1 | 縦書き・下線・行送り・折り返しを変えない | LineInkCount（横書きだけ） | 縦書きの欄は 0 | — |
| 8.2 | 画素の檻は実 GPU | 全部の画素の檻 | `GraphicsCore` | — |
| 8.3 | 兄弟のテストへ足し、新しいソースを足さない | File Structure Plan | — | — |
| 8.4 | 今の檻を緑に保つ・意図した期待値は理由を添えて書き換え | 期待値の変わる檻 | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| LineInkCount | 純粋層（配置・見える窓） | 行のインクの量を埋め、横書きの最下行のインクの越えの分だけ見える窓を寄せる | 2.1, 2.2, 2.3, 2.5, 2.8, 8.1 | GlyphMetrics (P0) | Service, State |
| DWriteInkProbe | COM 層（計測器） | 字ごとの基線とインクの下端を試しの TextLayout から読む | 2.1, 2.4 | DirectWrite (P0) | Service |
| SlotOwnerGuard | 提示（ECS） | 付けた区画の持ち主が今の差し込み口と違えば作り直す | 3.1, 3.2, 3.3 | TextSurface (P0) | State |
| StrokeRectShape | COM 層の純粋な写し | `stroke_rect` から使われない引数を外す・右から左のずれがあれば直す | 4.3, 5.1, 5.2, 5.3 | — | Service |
| SettleSkipLog | 入力の層 | 済みにできない道の記録 | 6.1, 6.2, 6.3, 6.4 | tracing (P2) | Event |
| NearEdgeClip | 純粋層（領域） | 近い辺を解く所で 0 に切り、切った事実を運ぶ | 7.1, 7.3, 7.4, 7.5 | — | Service, State |
| NearEdgeWarn | 登録口 | 切った事実を作者向けに 1 回警告する | 7.2 | NearEdgeClip (P0) | Event |
| CompatDocs | 文書 | §8 と台帳の記録 | 2.9, 7.6 | — | — |
| BottomRowInkCage・VisibleWindowInkCage・RtlUnderlineCage | 檻 | 件 1・件 3 の確かめ | 1.1, 1.2, 1.3, 2.2, 2.4, 2.7, 2.8, 4.1, 4.2, 4.4, 8.2 | 実 GPU (P0) | — |

### 純粋層

#### LineInkCount

| Field | Detail |
|-------|--------|
| Intent | 横書きの行ごとに「字のインクの下端が行の矩形の下端からどれだけ外か」と「行の矩形の上端から字のインクの上端まで」を埋め、見える窓がそれで寄せる |
| Requirements | 2.1, 2.2, 2.3, 2.5, 2.8, 8.1 |
| Files | `layout.rs`・`layout_scan.rs`・`layout_styled.rs`・`scroll_marker.rs` |

**Responsibilities & Constraints**
- 配置（`layout_inner`）の終わりに、`mode == HorizontalTb` のときだけ、行ごとに `ink_overhang` と `ink_top_inset` を埋める。縦書きは 0 のまま（Requirement 8.1）。
- 字ごとの見た目の引き方は `glyph_style_advance` と同じ: 番号列が無い経路と既定の番号の字は `horizontal_ink(text, font_height)`、それ以外は `horizontal_ink_styled(text, look)`。目印の字は `inline_marker::stand_in` で全角の空白として問う（送り幅と同じ）。
- 行の組み合わせ（`line_ink_overhang`）: 行の字 g について `B = max(baseline_g)`・`D = max(ink_bottom_g − baseline_g)`、`ink_overhang = B + D − (rect.bottom − rect.top)`。基線は行の中で揃うので、行の字のインクの下端は「行の上端＋行の基線＋字の下がりの最大」。単一の見た目の行では DirectWrite の行の組み方と一致する。`ink_overhang` は 0 以上に切る（設計の討議 2）。`ink_top_inset = max(0, B − max(baseline_g − ink_top_g))`（行の矩形の上端から字のインクの上端まで）。
- 見える窓（`visible_window_scaled`・`slide_ink_inside`）: (a) 今の数え（行の矩形の下端）で先頭の行と送りの量を決める。(b) 最後の行の `rect.bottom + ink_overhang` が境界を越えた量 `need`（`ink_overhang` を上限）だけ送りの量を負へ足し、その位置を描く拡大率の装置の画素へ上向きに切り上げる（`floor((送り − need) × k) ÷ k`）。描く段は送りの量を `round` で確定するので、端数のままだと丸めが寄せを戻す。(c) 切り上げた寄せで先頭の行の `rect.top + ink_top_inset` が境界の上端より上に出るなら、寄せずに 1 行先へ進め、その位置で (b) をやり直す。`need` が 0 以下なら窓はそのまま（既定の計測器の窓は 1 ビットも変わらない）。
- `visible_window(lines, region, mode)` は拡大率 1.0 の `visible_window_scaled`。本番の `window_for` は描く拡大率を渡す。
- 送りの量の式（`block_offset_at`）・`near`・縦書きの 2 方向・手動の送りの位置は変えない（Requirement 2.5・8.1）。
- 字の形・行の位置・面の寸に触れない（Requirement 2.3・2.5）。

**Contracts**: Service [x] / State [x]

##### Service Interface（`layout.rs`）

```rust
/// 横書きの字 1 つ（クラスタ）を単独の行に置いたときの、基線とインクの下端（行の箱の上端から・image px）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GlyphInk {
    pub baseline: f32,
    /// 字のインクの上端（行の箱の上端から）。
    pub ink_top: f32,
    pub ink_bottom: f32,
}

pub trait GlyphMetrics {
    // 既存の口は変えない。
    /// 横書きの字の基線とインクの上端・下端（既定＝インクの上端は em の箱の上端、基線とインクの下端は em の箱の下端＝インク 0）。
    fn horizontal_ink(&self, _text: &str, font_height: f32) -> GlyphInk {
        GlyphInk { baseline: font_height, ink_top: 0.0, ink_bottom: font_height }
    }
    /// 見た目込みの横書きの字の基線とインクの下端（既定は大きさだけ見て `horizontal_ink` へ委ねる）。
    fn horizontal_ink_styled(&self, text: &str, look: &TextLook) -> GlyphInk {
        self.horizontal_ink(text, look.height)
    }
}

pub struct PositionedLine {
    pub rect: LineRect,
    pub glyphs: Vec<PositionedGlyph>,
    /// 行送りの軸の遠い側で、行の字のインクの端が行矩形の遠い辺からどれだけ外にあるか（image px・0 以上・内側は 0）。
    /// 横書きだけ測る（縦書きは 0）。
    pub ink_overhang: f32,
    /// 行矩形の上端から字のインクの上端までの量（0 以上・横書きだけ・縦書きは 0）。
    pub ink_top_inset: f32,
}

impl LayoutEngine {
    /// 拡大率 1.0 の見える窓（`visible_window_scaled` に 1.0 を渡したのと同じ）。
    pub fn visible_window(lines: &[PositionedLine], region: &TextRegion, mode: WritingMode) -> VisibleWindow;
    /// 拡大率 `contract` で描くときの見える窓（寄せを装置の画素へ切り上げる）。
    pub fn visible_window_scaled(lines: &[PositionedLine], region: &TextRegion, mode: WritingMode, contract: &ScaleContract) -> VisibleWindow;
}

// scroll_marker.rs
pub fn window_for(lines: &[PositionedLine], region: &TextRegion, mode: WritingMode, scroll: &mut PlaceScroll, contract: &ScaleContract) -> (VisibleWindow, Option<StopReason>);
```

- Preconditions: 計測器は配置と同じもの（本番は `render.metrics`）。
- Postconditions: 既定の実装の計測器（`FixedMetrics` と試験の偽の計測器）では全行 `ink_overhang == 0`・`ink_top_inset == 0`＝今の窓と 1 ビットも違わない。寄せた窓の送りの量に描く拡大率 k を掛けた値は整数（描く段の `round` が寄せを戻さない）。
- Invariants: `visible_window` は失敗経路を持たない純関数のまま。境界ちょうどは「超えていない」（`<=`）のまま。

##### State Management
- `ink_overhang` は配置の結果の一部で、memo（`FrameMemo::lines`）と一緒に作り直される。別の覚えは持たない。

**Implementation Notes**
- Integration: `PositionedLine` を字面で組む所（`layout_scan.rs::finish_line`・`canvas.rs` の檻 2 か所・`choice_test_support.rs`）に `ink_overhang: 0.0`・`ink_top_inset: 0.0` を足す。`window_for` の呼び手（本番の `actor_present.rs` と試験）は描く拡大率を渡す（試験は 1.0）。試験の `visible_window` の呼び手は変えない。
- Validation: 純粋な檻（VisibleWindowInkCage）と、実の計測器を使う `kero_menu_capacity_test.rs` が本番と同じ数え方を見張る。
- Risks: 見た目の違う字が混ざる行は「行の基線＝字ごとの基線の最大」の模型に依る（DirectWrite の既定の行間の組み方）。単一の見た目の行は一致する。混ざる行は OPEN QUESTION 3。

#### NearEdgeClip

| Field | Detail |
|-------|--------|
| Intent | validrect の左と上を解く所で画像の端（0）に切り、切った解決値を登録口へ運ぶ |
| Requirements | 7.1, 7.3, 7.4, 7.5 |
| Files | `region.rs` |

**Responsibilities & Constraints**
- `resolve` で `left = resolve_or(...)` の直後に負なら 0 に切る（`top` も同じ）。書き始めの角・`origin` の範囲・折り返し・`inline_limit`・見える窓の境界（縦書き右から左の `-region.left()`）は切った値から作られる（Requirement 7.1）。
- 面の位置と面の中の座標は今も全部 `left()`・`top()` を引く（`actor_present.rs`・`canvas.rs`・`choice.rs`）ので、その 3 ファイルに変更は要らない（Requirement 7.1・7.5）。
- 非負の解決値では `max(0)` は恒等（Requirement 7.4）。面は切った validrect のまま（Requirement 7.3）。
- 純粋層は記録を書かない。切った事実だけを運ぶ。

**Contracts**: Service [x] / State [x]

```rust
impl TextRegion {
    /// 画像の外へ解けたので 0 に切った近い辺の解決値（左, 上。画像の中に解けた辺は `None`）——作者向けの警告を書く登録口専用。
    pub(crate) fn clipped_near(&self) -> (Option<f32>, Option<f32>);
}
```

#### SlotOwnerGuard（件 2）

| Field | Detail |
|-------|--------|
| Intent | 付けた文字の区画の持ち主（差し込み口）が今の結線の差し込み口と違えば、古い差し込み口から外して作り直す |
| Requirements | 3.1, 3.2, 3.3 |
| Files | `actor_present.rs`・`surface.rs` |

**件 2 の読み（Requirement 3.1 の記録）**: 描画の資源が付いたまま差し込み口の entity が替わる本番の道は無い。再追従（`actor_attach.rs::refresh_actor_binding`）は結線全体を鍵に比べ、替われば資源を退役（次の提示の頭で `discard`）か、潰れた範囲の枝で `discard` する。箱の同期（`actor_box.rs::sync_boxes`）は結線が違えば `unregister_box` で `discard` してから登録し直す。箱の表の差し替え・装置の作り直しは全部 `discard`。`discard` が外すのは資源が覚えた持ち主（`TextSurface::release` の `self.owner`）。残る道は、公開の `register_actor` を装着済みの actor へ別の差し込み口で直に呼ぶ形だけで、本番の呼び手は無い（`register_actor_view` 経由の装着 1 回だけ）。

**Responsibilities & Constraints**
- 提示の「付けた区画は位置と寸だけを合わせる」枝で、`render.surface.slot_owner()` が `Some(owner)` かつ `owner != binding.slot` なら、`render.discard(world)` で古い差し込み口から外し、同じフレームの装着の枝で新しい差し込み口へ作り直す（1 フレーム遅れない・呼び手の気配りに頼らない）。
- 箱の区画（持ち主は箱の entity）は比べない（`slot_owner() == None`）。
- 作り直すときに `warn!`（本番では通らない道を通った事実・`actor`・`place`・古い差し込み口・新しい差し込み口）を 1 回。作り直した後は持ち主が一致するので繰り返さない。

```rust
impl TextSurface {
    /// 差し込み口に付けた区画ならその差し込み口（箱の区画は `None`）。
    pub(crate) fn slot_owner(&self) -> Option<Entity>;
}
```

### COM 層

#### DWriteInkProbe

| Field | Detail |
|-------|--------|
| Intent | 字ごとの基線とインクの下端を、送り幅と同じ試しの TextLayout から読んで覚える |
| Requirements | 2.1, 2.4 |
| Files | `draw_metrics.rs` |

**Responsibilities & Constraints**
- 記憶の値を `Option<f32>`（送り幅）から `Option<GlyphProbe>`（送り幅・基線・インクの上端と下端）へ広げる。試しの TextLayout（`create_line_layout`・行送りの軸の箱＝その見た目の大きさ・方向のレシピ込み）を作った同じ時に、`GetLineMetrics` の 1 行目の `baseline` と、`GetOverhangMetrics()` の `top`・`bottom`（箱の辺から外へ正）を読み、`ink_top = −top`・`ink_bottom = 箱の丈 + bottom` とする。新しい TextLayout は作らない。
- インクの無い字（空白など）は `ink_top = ink_bottom = baseline` とする（インクの無い行が「収まる」に倒れないため）。空の箱の判定は実装で `GetOverhangMetrics` の返り値を確かめて決め、檻で固定する。
- 試しの TextLayout には下線を焼かない・計測鍵（`FontKey`）に下線は入らない＝下線の有無でインクの答えは変わらない（Requirement 2.4）。
- 既定の見た目は `advance` と同じ経路（束縛書式）を通る。測れなかったとき（記憶が `None`・書式が作れない）は既定の実装の値（インク 0）に縮退する。失敗の `error!` は試しの生成の所で既に 1 回出ている（ログの無い失敗の道を作らない）。
- 台詞の切れ目の捨て方（`sync_talk`）は今の規則のまま値ごと捨てる。
- `unsafe` の `GetLineMetrics` には `// SAFETY:` を書く。

```rust
struct GlyphProbe {
    advance: f32,
    baseline: f32,
    ink_top: f32,
    ink_bottom: f32,
}

impl GlyphMetrics for DWriteMetrics {
    fn horizontal_ink(&self, text: &str, font_height: f32) -> GlyphInk;
    fn horizontal_ink_styled(&self, text: &str, look: &TextLook) -> GlyphInk;
}
```

**Implementation Notes**
- Integration: `cached_probe_count`（試験用）は成功した記憶を数える意味のまま。
- Validation: `viewbox_draw_line_gap_band_tests.rs` で Yu Gothic UI 28 の `g`・`y` は `ink_bottom − baseline` が正で em の箱の下端を越え、仮名は下がりが小さいことを実測で固定する。
- Risks: `GetOverhangMetrics` は字の形の箱（design の値）から測る。アンチエイリアスの縁が 1 画素未満はみ出しうる。欠けの檻は対照との差を既存の許し（各成分 4/255）で数える。

#### StrokeRectShape（件 3・件 5）

| Field | Detail |
|-------|--------|
| Intent | `stroke_rect` から本番でいつも (0,0) の `origin` を外す。右から左の突き合わせでずれがあれば同じ関数で直す |
| Requirements | 4.3, 5.1, 5.2, 5.3 |
| Files | `underline.rs`・`viewbox_draw_render.rs` |

```rust
pub(crate) fn stroke_rect(raw: &UnderlineRaw) -> StrokeRect;
```

- 本番の呼び手 2 か所は (0,0) を渡していたので、外しても位置は変わらない（Requirement 5.3）。行の原点は `collect_underlines` が `baseline_origin` に焼いたまま。Requirement 5.2（使い道を決めた場合）は使い道を作らないので当たらない。
- 右から左の腕（`left = x`・`right = x + width`＝DirectWrite が渡す原点は線の左端）は、RtlUnderlineCage が D2D の線と食い違えば直す（Requirement 4.3）。

### 入力の層

#### SettleSkipLog（件 4）

| Field | Detail |
|-------|--------|
| Intent | 選択を送れた後に文字の層が見つからず「済み」にできないことを記録する |
| Requirements | 6.1, 6.2, 6.3, 6.4 |
| Files | `crates/areka-input/src/balloon.rs` |

**Contracts**: Event [x]

- 発火: `dispatch_selection` で送出に成功し、`runtime` が `None`、かつ `kind == SpanKind::Choice`。
- 記録: `tracing::error!(event = "balloon_choice_settle_skipped", actor, box, scope, id, "...")` を 1 回（近くの `balloon_runtime_borrow_failed` と同じ重さ・同じ形）。
- アンカーでは出さない（`settle_after_selection` が選択肢以外を何もしないのと同じ分け）。
- 選択の送出と後の `info!`（選択の記録）は今のまま（Requirement 6.3）。

### 登録口

#### NearEdgeWarn

| Field | Detail |
|-------|--------|
| Intent | `TextRegion::clipped_near` を読み、値が新しく決まったときだけ作者向けに `warn!` |
| Requirements | 7.2 |
| Files | `actor_decoration.rs`・`actor_attach.rs`・`actor_box.rs` |

**Contracts**: Event [x]

```rust
pub(super) fn warn_clipped_near_edges(balloon: &str, resolved: &ResolvedBalloonText, previous: Option<TextRegion>);
```

- 件数は `warn_ignored_origin` と同じ規則: バルーンは前の解決値と同じなら書かない（装着 1 件・同じ値の再追従 0 件）。箱は `box_definition_warned` の門の中（箱の名ごとに 1 回）。
- 欄: `balloon`・`key`（`validrect.left`／`validrect.top`）・`resolved`（切る前の負の値）・`clipped`（0）・画像の大きさ。
- 毎フレーム呼ばれる解決関数には書かない（§8 の決まり）。

### 文書

#### CompatDocs

- §8 の新しい行（Requirement 2.9）: 沈黙＝ukadoc は validrect を「テキストを描画してよい範囲」とだけ書き、字の下の部分に黙る。areka の決め＝最下行の字のインクの下端が境界を越えた分だけ見えている行をまとめて上へ寄せ、寄せきれないときだけ 1 行送る（面は validrect ちょうど）。SSP の測り（2026-12-03・えも2DEBUG＋emo2-kakukaku・7 行目の字の下の部分を y=168〜171 に描き、送らない）と、写さない理由（validrect の外へ描く・09-05 の裁定）。檻は関数名で指す。
- 203 行の但し書き（Requirement 7.6）: 「validrect が画像の外へ解けたときは画像の端（0）」。

## Data Models

### Domain Model

- `GlyphInk`（値）: 字 1 つの基線とインクの下端。計測鍵と字の組で決まる。
- `PositionedLine::ink_overhang`（値）: 行の字のインクの遠い側の量。配置の結果の一部。
- `TextRegion::clipped_near`（値）: 切った近い辺の解決値。`TextRegion` の等しさに入る（登録口の「前と同じ」の判定がそのまま使える）。

## Error Handling

- 計測の失敗（試しの TextLayout が作れない・`GetLineMetrics`／`GetOverhangMetrics` の失敗）: 試しの所で `error!`（`device_err`）を 1 回、記憶に `None`、インクは既定（0）へ縮退。数えは今の矩形の数えに戻るだけで、描画は続く。
- 件 2 の守り: 作り直しは `warn!` を 1 回。装着の失敗は今の装着の門（`surface_failed`）がそのまま扱う。
- 件 4: `error!` を 1 回。選択の送出は取り消さない。
- 件 6: `warn!` は登録口で値の変わり目に 1 回。純粋層は記録しない。

## Testing Strategy

### 純粋な檻（GPU 無し）

1. `layout_visible_window_tests.rs`（VisibleWindowInkCage）: 偽の計測器で字ごとに下がりとインクの上端を持たせ、(a) 最下行のインクが境界を越えれば越えた分だけ全体を寄せる（`slide_ink_inside`・Requirement 2.1）、(a') 寄せると最上行のインクの上端が境界の上に出るなら 1 行送り、その位置で寄せ直す、(a'') 端数の越えの寄せは描く拡大率の装置の画素へ切り上げ、最上行の余地もその量で確かめる（`ink_top_inset`）、(b) インクが境界の内側なら寄せも送りもしない（Requirement 2.8）、(c) 既定の計測器では今の期待値のまま（`ink_overhang == 0`・`ink_top_inset == 0`）、(d) 縦書き 2 方向は欄が 0 で今と同じ（Requirement 8.1）、(e) 手動の送りの位置は寄せない。
2. `region_tests.rs`: 左・上が画像の外へ解ける validrect で `left()`・`top()` が 0、書き始めの角と `origin` の範囲も切った値、`clipped_near` が切る前の値を持つ。画像の中の validrect では今と同じ（Requirement 7.1・7.4）。
3. `actor_region_warn_tests.rs`: 近い辺を切ったバルーンの装着で `warn!` 1 件、同じ値の再追従で 0 件、箱は箱の名ごとに 1 件（Requirement 7.2）。
4. `underline_tests.rs`: `stroke_rect(raw)` の新しい形で、今の 5 か所の期待値（原点を `baseline_origin` に足した値）が同じ矩形になる（Requirement 5.3）。
5. `crates/areka-input/src/balloon_choice_settle_tests.rs`: `runtime = None` で選択肢を送ると `balloon_choice_settle_skipped` が 1 件、アンカーでは 0 件、選択の `info!` は両方で出る（Requirement 6.1〜6.4）。

### 実の計測器の檻（DirectWrite・GPU 無し）

6. `tests/kero_menu_capacity_test.rs`: 本体側（面 0・Yu Gothic UI 28・4 行）と相方側（3 行）で、最下行が仮名だけなら寄せも送りもせず、`g`・`y` を含めば先頭の行を送らずに越えの分（拡大率 1.0 の画素へ切り上げ）だけ寄せる（Requirement 2.1・2.8）。相方側のメニュー 3 行が送られないことは今の檻が実の計測器のまま見張る。
7. `viewbox_draw_line_gap_band_tests.rs`: `DWriteMetrics::horizontal_ink` が Yu Gothic UI 28 で `g`・`y` は em の箱の下端より下、仮名は下がりが小さい・空白は `ink_bottom == baseline`。同じ台詞を下線ありと無しで配置し、行（`rect`・`ink_overhang`）と見える窓が同じ（Requirement 2.4）。

### 実 GPU の読み戻しの檻

8. `viewbox_draw_line_gap_band_tests.rs`（BottomRowInkCage・Requirement 1.1・1.2・1.3・2.2・2.7）: emo2-kakukaku の面 0 に相当する寸（文字の領域 320×122・Yu Gothic UI 28・拡大率 1.0・1.25・1.5・2.0・2.5・3.0）で、最下行が (a) 下線の区間の中の `gy` を含む字、(b) 下線の無い `gyjpq`、(c) 仮名だけ、(d) 漢字だけ、(e) 句読点 `。」）` の台詞を、描く拡大率の見える窓（`visible_window_scaled`）で描き、同じ窓で面を下へ 16 画素高くした対照と比べる。欠けた画素＝対照で面の下端より下にある字の画素（(a) は対照の下線の矩形の行を除く）。期待はどれも 0。直す前はこの檻が (a)(b) で赤になり、失敗の文に行の矩形の下端・対照のインクの下端・文字の領域の下端・欠けた画素の数を出す（Requirement 1.2 の記録はこの数を Implementation Notes に写す）。(c) が直す前から 0 であることも確かめる（Requirement 1.3）。
9. `viewbox_draw_underline_tests.rs`（RtlUnderlineCage・Requirement 4.1・4.2・4.4）: 縦書きの檻と同じ `shoot_d2d` で、(a) 右から左の段落のアラビア文字、(b) 左から右の段落の中のアラビア文字の区間（本番の形）を、areka の塗り方（`collect_underlines` → `stroke_rect` → `FillRectangle`）と D2D 自身の下線（`SetUnderline` を焼いた `DrawTextLayout`）で描く。行内の軸は覆う画素の範囲が同じ、行送りの軸は areka の線を DirectWrite の `offset` だけ下げた位置で D2D の線と各成分 4/255 以下で一致（「線の上端＝ベースライン」の決めを戻して比べる）。ずれたら軸と量を失敗の文に出す。(b) で `DrawUnderline` に右から左が届くかを記録する。
10. `actor_region_collapse_present_tests.rs`: (件 2・Requirement 3.3) 装着済みの actor へ別の差し込み口で `register_actor` を呼んで提示し、古い差し込み口に文字の区画が残らず、新しい差し込み口に描かれ、`warn!` が 1 件。(件 6・Requirement 7.5) 近い辺が画像の外へ解けるバルーンで、文字の面の位置（`set_offset` の値）と選択肢の当たりの行の矩形が切った値（0）から作られて一致する。

### 期待値の変わる檻（Requirement 8.4・2.6）

- 寄せで期待を書き換えた檻は無い（research.md 14.1 節）。実の計測器で `visible_window` を呼ぶ `kero_menu_capacity_test.rs`・2 つの fixture の `wrapping.rs` と、偽の計測器の `scale_invariance_test.rs`・`pipeline_test.rs` は期待のまま緑。見える行の数が変わった台詞も無い。
- `actor_underline_present_tests.rs` の「収まらない形」（普通のバルーン・箱・1 字ずつ）は、最下行を `H_LINES` にし面の高さを 121 にして作り直した（設計の討議で決めたこと 3・research.md 14.1 節）。「実機の形」（122）は最下行が仮名で寄せないので期待のまま。

## Validation Hooks（実機）

- 直した後（Requirement 1.4・1.5）: debug 版の `areka.exe` を、根・検体・一時フォルダをワークツリーの `target\` の下の絶対で短いパスに置いて起こし、emo2-kakukaku・拡大率 2.0 で最下行に `g`・`y` を置いた台詞を MCP の `dump_balloon` で撮り、最下行の字の下の部分が欠けていないことを記録する。止めるプロセスは自分が起こしたものだけ。

## Open Questions / Risks

1. **［決定済み・設計の討議 2］行の矩形は越えるがインクは収まる最下行**（ＭＳ ゴシックのようにインクが em の箱の中に収まる書体）: Requirement 2.1 のとおりインクだけで数えると、今は送っていた行を送らなくなり、見える行が 1 つ増える（Requirement 2.6 で許し・記録する）。Requirement 2.8 の「直しの前と同じ行の数」はこの場合だけ食い違う。**仮置き**: インクだけで数える（`far = rect.bottom + ink_overhang`・`ink_overhang` は負になりうる）。代わりに `max(rect.bottom, インクの下端)` とすれば今の送りは残るが、Requirement 2.1 の「行の矩形の下端でなく」から外れる。
2. **［決定済み・設計の討議 1／下の「討議で決めたこと」と research.md 13 節の測りが優先］相方側のメニュー 3 行**: 3 行目のインクの下端は仮名と漢字なら約 131（境界 133 の内側）の見込みで、送られない。実の計測器の檻で送られると分かったら、10 月のメニューの不具合と同じ見え方なので、期待値を書き換えずに止めて開発者へ報告する（**仮置き**: 送られない）。
3. **［決定済み・設計の討議 4＝字ごとの模型］見た目の違う字が混ざる行**（`\f[height]`・`\f[name]`）: 字ごとの試しから「行の基線＝字ごとの基線の最大・下がり＝字ごとの下がりの最大」で組む模型は、DirectWrite の既定の行間の組み方に沿うが、行の TextLayout を直に測るのではない。**仮置き**: 字ごとの模型を採る（新しい TextLayout を作らない・同じ台詞の中で測りが記憶に乗る）。行の TextLayout で正確に測るなら、配置の時点で装飾を焼いた行の TextLayout を作る口が要り、描く段の生成と二重になる。
4. **［決定済み・設計の討議 5＝そのまま］箱の檻が `RuntimeWiring` 無しで回る形**（`shell_box_handler_tests.rs`）: 件 4 の記録を足すと、箱の選択肢の押下の檻のたびに `error!` が 1 件出る（記録を名前で数える檻なので赤にはならない）。**仮置き**: 箱の檻はそのままにする（入口の形は範囲外）。
5. Risk — アンチエイリアスの縁: インクは字の形の箱から測るので、縁の薄い画素が面の下端の 1 行に残りうる。欠けの檻は対照との差を 4/255 の許しで数え、赤になったら許しでなく数え方（下端の切り上げ）を議題に戻す。
6. Risk — `actor_region_warn_tests.rs` は 887 行で、足す檻を約 60 行に抑える（1 ファイル 1,000 行の番人）。収まらなければ同じ題の兄弟（`actor_decoration_tests.rs`）へ置く。
7. Risk — `viewbox_draw_underline_tests.rs`（703 行）と `viewbox_draw_line_gap_band_tests.rs`（527 行）も、檻を足すと 1,000 行の番人に近づく。タスクに足す行数の見積りを書き、越えるなら同じ題の兄弟の試験のファイル（今あるもの）へ分ける。

## 設計の討議で決めたこと（2026-12-03・開発者「承認」）

上の本文と食い違うときはこの節が優先する。

1. **直す前の測りを最初のタスクにし、止まる条件を広げる**: 試験の 6（`kero_menu_capacity_test.rs`）と 8（BottomRowInkCage）に、最下行が漢字だけ・句読点（`。」）`）を含む・英大文字と数字だけの台詞を本体側と相方側の両方で足し、`DWriteMetrics::horizontal_ink` の実測値と境界との差を失敗の文に出す。`g`・`y` を持たない日本語の最下行で本体側の 4 行か相方側の 3 行が送られると分かったら、期待値を書き換えずに止めて開発者へ返す。**→ 討議の直後に測った（research.md 13 節）。漢字の 6 割以上で本体側の 4 行が送られる見込みで、止まる条件に当たった。件 1 の直し方は 8 の寄せに決めた。**
2. **数えは送りが増える向きだけ**: `ink_overhang` を 0 以上に切る（`far = max(rect.bottom, rect.top + インクの下端)`）。既定の書体のバルーンは 1 ビットも変わらない。Requirement 2.1 の文言をこれに合わせた。
3. **下線を内側へ寄せる檻の作り直し**: `actor_underline_present_tests.rs` の寄せの檻は、最下行を `H_LINES`（インクの下端≒基線）にし、面の高さを「`H` のインクの下端 ≦ 面の下端 ＜ 下線の下端」となる値（実測の基線と線の太さから決める）にして、檻の頭でその前提を assert する。「実機の形」（122）は 1 の測りに従う。
4. **見た目が混ざる行**: 字ごとの模型（行の基線＝字ごとの基線の最大・下がり＝字ごとの下がりの最大）を採る。
5. **箱の檻**: `RuntimeWiring` 無しで回る形はそのまま（件 4 の `error!` が檻のたびに 1 件出るが、名前で数えるので赤にならない）。
6. **件 6 の警告の回数**: `warn_ignored_origin` の前例どおり「前の解決値と違えば 1 回」。面を行き来して値が変われば再び出る。Requirement 7.2 の「同じ面で 1 回」はこの読みで満たす。
7. **ウェーブの一覧**: 「ウェーブの一覧への書き足し」の節のファイルを roadmap の C31 の ⑥ の行に書き足した。
8. **件 1 の直し方を「寄せ」に替えた（2026-12-03・開発者「推奨で」・research.md 13 節の測りによる）**: インクの下端で数えて 1 行送る形は、本体側の日本語の台詞のほとんどを 4 行→3 行にするので採らない。見える窓は次の順で決める。
   - (a) 今の数え（行の矩形の下端）で先頭の行と送りの量を決める。
   - (b) 最後の行の字が塗る下端 `far = rect.bottom + ink_overhang`（`ink_overhang` は 0 以上）が境界を越えた量 `need` だけ、送りの量に足して全体を上へ寄せる。
   - (c) 寄せた後に先頭の行の字のインクの上端が境界の上端より上に出るなら、寄せをやめて今の送りで 1 行先へ進め、その位置で (b) をやり直す。
   - 型: `GlyphInk` にインクの上端 `ink_top`（行の箱の上端から）を足し、`PositionedLine` に `ink_top_inset`（行の矩形の上端から字のインクの上端までの量・0 以上・横書きだけ・既定の計測器では 0）を足す。どちらも同じ試しの TextLayout の `GetOverhangMetrics().top` から読む（新しい TextLayout は作らない）。
   - 寄せは見える窓の送りの量（`offset`）に入るので、字・当たり・選択肢の帯・下線・カーソルは今の送りと同じ道で一緒に動く（Requirement 2.10）。既定の計測器ではインクが 0 なので寄せは起きず、今の檻はそのまま通る。
   - 手動の送り（矢印）の位置の決め方（`block_offset_at`）は変えない。寄せは最新の行を見せる位置（今の自動の追従と、手動の送りの最後の位置）にだけ足す。どちらに足すかの細部はタスクで決め、檻で固定する。
   - 檻: 純粋な檻に「寄せで収まる」「寄せきれず 1 行送る（最上行にインクの上端が浅い字）」「内側なら寄せない」を足す。実 GPU の欠けの檻（試験の 8）は寄せた見える窓で欠けた画素 0 を確かめ、`kero_menu_capacity_test.rs` は本体側 4 行・相方側 3 行が `g`・`y` の最下行でも送られないことを確かめる。
   - 止まる条件: 本番の計測器の実測で、本体側の 4 行か相方側の 3 行が `g`・`y` を含む最下行で寄せきれずに送られると分かったら、期待値を書き換えずに止めて開発者へ返す。
   - SSP の振る舞い（validrect の外まで描いて送らない）は解き方の一案にすぎず、ukadoc が決めたものではない。§8 の行には、ukadoc の沈黙・areka の解き方（寄せ）・SSP の測りを並べて書く。

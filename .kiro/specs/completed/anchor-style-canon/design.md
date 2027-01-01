# Design Document: anchor-style-canon

## Overview

**Purpose**: アンカー（`\_a`）の見た目を、選択中・非選択中・訪問済みの 3 つの状態ごとに、台本の `\f[anchor*]` 15 項目と `\f[anchor.font.color]`、バルーンの descript.txt の `anchor.*` で変えられるようにする。押したアンカーの飛び先を覚え、訪問済みの見た目で描く。

**Users**: リンクの見せ方を場面ごとに変えたいゴーストの作者、SSP 用に作ったバルーンを使うバルーンの作者、読んでいない話を選びたい利用者。

**Impact**: 今のアンカーの下線は、字を足すときに字の見た目へ書き込んでいる。これをやめ、`choice-marker-styling` が作る印の道（塗り・枠・下線・文字の色）で描くときに決める。

`choice-marker-styling` を本書では「先行 spec」と呼ぶ。先行 spec は `main` の `d20c0058b`（#936）で着地した。共有する部分は、先行 spec の実装に従う。

関数と型の名前と行数は、先行 spec の枝の `e2b5f3ccd`（2026-12-31・`main` の `69fb9a8e7` を取り込み済み）のソースで確かめた。着地した `d20c0058b` の `crates/` と `tools/` は、`e2b5f3ccd` と 1 バイトも違わない。ビルドとテストは Windows でしか動かないので、本書の Rust の型は組み立てて確かめていない。画素も見ていない。

### Goals

- 台本の 16 項目が、状態と項目ごとに定義の値を上書きし、`default` と戻す操作で消える。
- `anchor.*` の 31 項目を、「値の決まり方」の表のとおりに 3 つの状態へ解く。
- 押した飛び先が、ゴーストが起きている間、どのスコープとどのバルーンでも訪問済みになる。
- `anchor.*` を 1 つも書いていないバルーンと、アンカーの指定の無い台本では、画面を 1 画素も変えない。

### Non-Goals

- アンカーの範囲・当たり判定・クリック・イベント、選択肢の印、アンカーの文字の影の 12 行。
- 先行 spec が再現しない 11 個の描画方法の再現、縦書きの下線を列の右側へ移すこと。
- 訪問済みの記録をファイルに残すこと、ゴーストへ知らせること。

## Boundary Commitments

### This Spec Owns

- アンカーの 3 つの状態の上書きと、`\f[anchor*]` 18 個のキーと `anchor.font.color` の解釈。
- `anchor.*` の影を除く 31 項目の読み取りと、書かれていない項目の値。
- 押した飛び先の記録、その寿命、状態の選び分け。
- `default.anchor`・`default.anchornotselect`・`default.anchorvisited` が引く色。
- 「字の色で引く印の下線」の表し方（先行 spec の `ChoicePaint.underline` の型を広げる）。

### Out of Boundary

- 先行 spec の型と描き方のうち、上の下線の型のほかの部分。食い違いが見つかれば先行 spec の決めに合わせる。
- 選択肢の定義の値（`ResolvedChoiceStyle`）の決め方。本 spec は選択中の値を読むだけである。
- アンカーの範囲の列の作られ方（`state_anchor.rs` の開き・伸ばし・閉じ）。欄に上書きを写すだけで、範囲は変えない。
- 押下の判定（`click_selection`）と kanade への送り方。
- 文書だけのこのウェーブでの、ソース・網羅台帳・`doc/`・ほかの spec の文書の変更。

### Allowed Dependencies

- 先行 spec の `MarkerOverride`・`MarkerItem`・`MarkerDef`・`MarkerFont`・`MarkerMethod`・`MarkerShape`・`ColorWords`・`ChoicePaint`・`choice_paints`・`MarkerRanges`・`LineStroke`・`measure_marker_strokes`。
- `areka-parsers` の `BalloonCursor`・`CursorColor`・`BalloonModel`。
- `areka-input` から `TextLayerRuntime` への今ある向きの呼び出し（`dispatch_selection` → `settle_after_selection`）。
- 新しいクレートへの依存は足さない。純粋層（`lib.rs` の `PURE_SOURCES`）は `windows` 系に依存しない。

### Revalidation Triggers

- 先行 spec の着地した形（`d20c0058b`）を、ほかの spec が変えたとき（「先行 spec の実装との照合」の節）。
- `ChoiceSpan.marker` の型が変わったとき（`range-choice-tag`）。
- `LookLayers`・`TextLook` の欄が変わったとき（`text-align-shadow-canon`・`font-size-keywords`）。
- `dispatch_selection` の場所か引数が変わったとき（`link-context-copy`・`balloon-link-hover`）。
- `TextLayerRuntime` を作る所が `areka_runtime::prepare_runtime` の 1 か所でなくなったとき（訪問済みの寿命が変わる）。

## 先行 spec の実装との照合（2026-12-31）

先行 spec の枝の `e2b5f3ccd` と照合し、着地した `d20c0058b` でもう一度、下の表を 1 行ずつ照合した。違う所は無い（`research.md` 13 節）。

| 事柄 | 実装の形 | 本設計での扱い |
|---|---|---|
| 線の色 | `MarkerDef.pen` は、欠けた成分を埋めた後の `Rgb`。書かれていたかは見分けられない | 選択肢の選択中の線の色が要る所では `cursor.pen` をそのまま使う。要件の表の「選択肢の選択中の印の線の色（定義の値）」に当たる |
| 文字の色 | 書かれていなければ `MarkerFont::Original`。書かれた項目が 1 つも無い定義の反転の印だけが `MarkerFont::OnFill` | 補色の要否は「`MarkerFont::Fixed` でない」で決めるので、条件は変わらない |
| 描く結果 | `MarkerDef::paint(&self, over)`。字の元の色は受け取らない | 字の元の色を使う計算は `AnchorStyle::paint` の中で済ませる |
| 印の下線の色 | `ChoicePaint.underline` は `Option<Rgb>` | 本 spec が `Option<MarkerPen>` へ替える |
| 色の語 | `ColorSpec::resolve` は色と、アンカーの語を代えたかの組を返す。`LookLayers.cursor_text` は `CursorText` | `AnchorText` を並べて足し、組をやめて色だけを返す |
| 定義の警告 | `cursor_fallbacks(&BalloonModel) -> Vec<CursorFallback>`。`CursorFallback` は `key`・`value`・`reason` を持つ | 改名して 4 つのキーを足す |
| 印の上書きを空にする所 | `look_to_push` | 同じ関数から下線を外す |
| 流れの `\s` で移る選択肢 | `take_spans` が、元の場所の今の上書きと同じ値の選択肢を、移った先の今の上書きに替える。`place_span` は `is_rest_of_choice` で同じ選択肢の続きだけをつなぐ | アンカーにも同じ規則を当てる。比べるのは種類ごとの欄だけにする（「状態と写し」） |
| 途中の字の塗りと枠 | その範囲の最も濃い字と同じ濃さで、どの字よりも下に描く（`viewbox_draw_fade.rs` の `fading_boxes`） | アンカーの塗りと枠も同じ道を通るので、変えない |

先行 spec は `cursor.*` の既定を 2026-12-30 の ukadoc に合わせた（塗りは 127,127,0、文字は元の色のまま、線は書かれた文字の色か塗りの色）。アンカーの指定が無いバルーンの選択中は、選択肢の選択中の `MarkerDef` を丸ごと受け取るので、直す所は無い。`anchor.*` の既定は、`requirements.md` の表が 2026-12-30 の ukadoc と一致することを確かめた。

## Architecture

### Existing Architecture Analysis

- 押せる範囲は、選択肢もアンカーも `ActorTextState.choices`（`ChoiceSpan` の列）に並ぶ。アンカーが開くと `anchor_begin` が空の範囲を足し、追記のたびに終わりが伸びる。
- アンカーの下線は、`look_to_push` が見た目の写しに立て、字の番号に入る。`line_styles_into` が下線の区間を集め、`line_draw` が字に差した筆の色で塗る。
- 先行 spec の後は、`choice_paints` が範囲ごとに `ChoicePaint` を決め、`ChoiceRowSegment.paint` に入る。アンカーは、マウスが乗ったときだけ選択肢の定義の値を使い、ほかは `ChoicePaint::default()` である。
- 配置は `FrameKey` が前と同じなら作り直されない。`FrameKey` はフレーム全体の門（`actor_frame_whole.rs`）にも入る。
- 押下は、普通のバルーン（`balloon_pressed.rs`）と箱（`shell_box_handler.rs`）のどちらも `dispatch_selection` を通る。左ボタンのときだけ呼ばれる。
- 1 ファイルは 1,000 行まで。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Descript[descript anchor keys] --> Parser[balloon parser]
    Parser --> Style[AnchorStyle written values]
    CursorDef[choice selected MarkerDef] --> Style
    Script[font tag anchor keys] --> Look[TextLook marker]
    Look --> Span[ChoiceSpan marker copy]
    Press[left press dispatch] --> Visited[visited anchors]
    Style --> Paints[choice paints]
    Span --> Paints
    Hover[hover ordinal] --> Paints
    Visited --> Paints
    Visited --> Key[FrameKey visited count]
    Key --> Paints
    Paints --> Lines[marker line drawing]
```

純粋層の依存の向きは `color.rs` → `anchor_look.rs` → `look.rs` → `state*.rs` → `canvas.rs` → `choice.rs` → `actor_*.rs`・`viewbox_draw*.rs`（右が左を使う）。`anchor_look.rs` が使うのは `color.rs` と `areka-parsers` だけなので、輪は生まれない。

**決めたこと**（`research.md` 8 節の 1〜7）

| # | 事柄 | 決め | 理由 |
|---|---|---|---|
| 1 | 3 状態の上書きの持ち方 | 選択肢とアンカーの上書きを並べて持つ `MarkerOverrides` を作り、`TextLook.marker` と `ChoiceSpan.marker` の型をこれに替える。範囲を足すときは、種類によらず丸ごと写す | 欄を足す形だと、`look.rs`（残り十数行）と `ChoiceSpan` を直に組む 16 か所のテストの全部に行が増える。種類ごとの enum は `ChoiceSpan.kind` と同じことを 2 度持つ。描くときに種類で片方だけを読むので、写しに余分が在っても結果は変わらない |
| 2 | 字の色で引く下線 | `ChoicePaint.underline` を「決まった色」と「字の色」の 2 通りにする。字の色の区間は、作者の下線の区間と合わせて 1 回で集める | 今の画素を保つには字ごとの色が要る。字の見た目に下線を立てる今の形を残すと、要件 4.13 の窓が残り、字を足すときに定義の有無を知る必要も出る。1 回で集めるのは、隣の作者の下線との間に継ぎ目を作らないためである |
| 3 | 補色 | `AnchorStyle::paint` が、`MarkerDef::paint` の答えを見て補う | 選択肢には要らない規則なので、共有する `MarkerFont` に値を足さない |
| 4 | 書かれた値と解いた値 | 書かれた値だけを `ResolvedBalloonText` に持ち、描く結果を決めるときに毎回解く | `\f[anchor.font.color]` と範囲の先頭の字の色で答えが変わるので、解いた値を持っても使えない場面がある。計算は範囲ごとに数回の比べで、配置を作り直すときだけ走る |
| 5 | 訪問済みの置き場所 | `TextLayerRuntime` の欄。書くのは `dispatch_selection` の後の 1 か所。文字の層が無いか借りられないときは `error!` を残す | ランタイムはゴーストを起こすときに `areka_runtime::prepare_runtime` だけが作るので、寿命が要件 3.7・3.8 と一致する。`TextLayerState` に置くと、先渡しの空回しのたびに写しが増える |
| 6 | 新しいファイル | 純粋層に `anchor_look.rs` を 1 つ足す | アンカーの決めと表のテストが 1 か所に集まる。`choice.rs` に置くと、`look.rs` → `choice.rs` → `state.rs` → `look.rs` の輪ができる |
| 7 | 色の語の型 | `LookLayers` と `ColorWords` にアンカーの 3 色の欄 `AnchorText` を足す。`LookLayers::from_balloon` の引数は変えず、`draw.rs` が後から入れる | `research.md` は選択肢の色と 1 つの型にまとめる案だった。それだと `from_balloon` を呼ぶ 12 か所を全部直すことになる。欄を足す形なら、直に組む 3 か所のテストで済む |

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 読み取り | `areka-parsers`（既存） | `anchor.*` の 31 項目 | 依存は足さない |
| 純粋層 | Rust 標準だけ | 上書き・定義の値・飛び先の記録 | `windows` 系に依存しない |
| 描画 | Direct2D・DirectWrite（既存） | 先行 spec の描き方 | 新しい API は呼ばない |
| 入力 | `areka-input`（既存） | 押した飛び先を文字の層へ渡す | 依存の向きは今のまま |

## File Structure Plan

「先行の後」は `e2b5f3ccd` の行数、「本 spec の後」は見込みである。

### New Files

- `crates/areka-emo-text/src/anchor_look.rs`（約 330 行） — アンカーの上書き・書かれた値・描く結果の決め方・飛び先の記録（純粋層）。
- `crates/areka-emo-text/src/anchor_look_tests.rs`（約 450 行） — 「値の決まり方」の表と上書きの組み合わせ。
- `crates/areka-parsers/src/balloon/anchor_tests.rs`（約 90 行） — 31 項目と面ごとの上書き。
- `crates/areka-emo-text/src/actor_parallel_split_anchor_tests.rs`（約 200 行） — 流れの `\s` で移るアンカーと選択肢の上書き、移った字の書体。`actor_parallel_split_tests.rs` が 948 行なので分ける。`actor_held.rs` と `lib.rs` の一覧に登録する。

### Modified Files（ソース）

| ファイル | 先行の後 | 本 spec の後 | 変えること |
|---|---:|---:|---|
| `crates/areka-parsers/src/balloon/model.rs` | 877 | 923 | `BalloonAnchor` と、`BalloonModel` の `with_anchor`・`anchor()` |
| `crates/areka-parsers/src/balloon/parse.rs` | 300 | 365 | `anchor.*` の 31 項目の読み取り。「拾わない例」の注記を直す |
| `crates/areka-parsers/src/balloon/mod.rs` | 41 | 45 | 型の公開とテストの登録 |
| `crates/areka-emo-text/src/color.rs` | 720 | 740 | `MarkerPen`・`AnchorText`・`complement`。`ColorSpec::resolve` が色だけを返す。`MarkerSet::AnchorColorAsDefault` を消す |
| `crates/areka-emo-text/src/look.rs` | 986 | 966 | `TextLook.marker` の型、`LookLayers.anchor_text`、`words`。`UNOWNED_KEYS` から 19 個を外す（残りは 4 個）。`Note::AnchorColorAsDefault` を消す |
| `crates/areka-emo-text/src/state.rs` | 812 | 812 | `ChoiceSpan.marker` の型 |
| `crates/areka-emo-text/src/state_anchor.rs` | 120 | 120 | `anchor_begin` が今の上書きを写す |
| `crates/areka-emo-text/src/state_decoration.rs` | 802 | 787 | `look_to_push` から下線と引数を外す。アンカーの色の語の警告を消す |
| `crates/areka-emo-text/src/state_reroute.rs` | 166 | 175 | `look_to_push` の呼び出し。移るアンカーの上書きを移った先に合わせ、比べを種類ごとの欄にする。続きのアンカーをつなぐ条件に上書きの一致を足す |
| `crates/areka-emo-text/src/choice.rs` | 794 | 816 | `choice_paints` のアンカーの腕と引数。縮退の一覧に `anchor.*` の 4 キー |
| `crates/areka-emo-text/src/draw.rs` | 516 | 521 | `anchor_text` を入れる |
| `crates/areka-emo-text/src/actor.rs` | 951 | 956 | `ResolvedBalloonText.anchor_style`・`TextLayerRuntime.visited_anchors` の 2 欄 |
| `crates/areka-emo-text/src/actor_decoration.rs` | 352 | 356 | `anchor_style` の解決。警告の関数の名前 |
| `crates/areka-emo-text/src/actor_attach.rs`・`actor_box.rs` | 439・706 | 同じ | 縮退の型と関数の名前 |
| `crates/areka-emo-text/src/actor_choice_wait.rs` | 160 | 180 | 押したアンカーを覚える口 |
| `crates/areka-emo-text/src/actor_present.rs` | 934 | 941 | `choice_paints` の引数、`FrameKey.visited` |
| `crates/areka-emo-text/src/viewbox_draw_decoration.rs` | 499 | 515 | 印の下線の色の型。作者の下線と字の色の下線を合わせる計算 |
| `crates/areka-emo-text/src/viewbox_draw_render.rs` | 811 | 815 | 下線を集める 2 回の入力 |
| `crates/areka-emo-text/src/lib.rs` | 765 | 772 | モジュールと純粋層の一覧に 2 ファイル |
| `crates/areka-input/src/balloon.rs` | 461 | 480 | 送れた後に飛び先を渡す。失敗の記録 |

- 1,000 行に近いのは `look.rs`・`actor.rs`・`actor_present.rs`・`model.rs` の 4 つで、どれも収まる見込みである。`look.rs` が 995 行を超えたら、先行 spec の逃がし方（`UNOWNED_KEYS` と `is_unowned` を `balloon_overrides.rs` へ移す）を使う。
- `dispatch_selection` と `settle_after_selection` は、どちらも `crates/areka-input/src/balloon.rs` に在る。
- `actor_frame_whole.rs` は `FrameKey` を丸ごと比べるので変えない。

### テスト

| ファイル | 今の行 | 使い方 |
|---|---:|---|
| `crates/areka-emo-text/tests/choice_marker_pixels_test.rs`（先行 spec が作った） | 243 | アンカーの場面を足し、前後の画素を比べる |
| `crates/areka-emo-text/src/state_anchor_tests.rs` | 591 | 字の番号に下線が入る期待値（`underlines` を使う件）を、入らない形へ直す。上書きの写し・装着より先に届いた字を足す |
| `crates/areka-emo-text/src/choice_anchor_tests.rs` | 361 | `choice_paints` の 3 状態、選択肢を包むアンカー |
| `crates/areka-emo-text/src/actor_parallel_split_tests.rs` | 948 | 字の番号の下線を見る期待値だけを直し、件は足さない。流れの `\s` で移った字の書体（開いているアンカーと閉じたアンカーの両方で、まだ現れていない字だけが箱の書体になり、現れた字と、移さない台本の字は変わらないこと）は、新しい `actor_parallel_split_anchor_tests.rs` で見る |
| `crates/areka-emo-text/src/look_font_tag_tests.rs`・`look_font_tag_value_tests.rs`・`state_decoration_tests.rs`・`state_decoration_reset_tests.rs` | 612・535・719・745 | キーの母数（19 → 4）、色の語、戻す操作、記録の腕の数 |
| `crates/areka-emo-text/src/state_append_tests.rs` | 716 | 追記の台本で、アンカーの字の番号に下線が入る期待値（`an_open_anchor_is_closed_and_takes_no_added_text`）を、入らない形へ直す |
| `crates/areka-emo-text/src/color_tests.rs`・`choice_decorate_tests.rs`・`choice_style_resolve_tests.rs`・`actor_choice_marker_tests.rs`・`state_decoration_carry_tests.rs` | 934・772・409・683・662 | 型と関数の名前の替わりに合わせる（`MarkerPen`・`MarkerOverrides`・`ColorSpec::resolve`・`choice_paints`・`marker_fallbacks`）。選択肢の期待する色は変えない |
| `crates/areka-emo-text/src/actor_frame_memo_tests.rs` | 416 | 訪問済みで配置が作り直される 1 件 |
| `crates/areka-emo-text/src/actor_decoration_tests.rs`・`actor_box_sync_tests.rs` | 393・807 | 定義の警告、箱への写し、バルーンの替わり |
| `crates/areka-emo-text/src/viewbox_draw_choice_hover_tests.rs` | 727 | 3 状態の画素（実 GPU） |
| `crates/areka-emo-text/src/actor_underline_present_tests.rs` | 958 | 期待値は変えずに通す（アンカーの下線が作者の下線と同じ画素になることの見張り）。残り 42 行なので件を足さない |
| `crates/areka-input/src/balloon_choice_settle_tests.rs` | 237 | 飛び先の記録と、記録できないときの警告 |
| `crates/areka-parsers/src/balloon/parse_tests.rs` | 961 | 「非モデル化」の説明だけを直す |

### 文書（実装のときだけ直す）

- `doc/ukadoc-coverage/ledger/sakura-script.toml`（16 行）・`assets.toml`（31 行）。影の 12 行の持ち主を `text-align-shadow-canon` へ替えるのも、このときに行う。
- `doc/anchor-compat.md` の 2.1 の 8・9 と 3 節。読みにくいまま残る 2 つの見え方（「Open Questions / Risks」の 3 と 4）と、流れの `\s` の例外（同 5）も書く。
- `doc/compat-architecture.md` §8 の `\f[color,default.anchor]` の行。

## System Flows

押してから訪問済みの見た目になるまで:

```mermaid
sequenceDiagram
    participant User
    participant Input as dispatch_selection
    participant Kanade
    participant Runtime as TextLayerRuntime
    participant Frame as present
    User->>Input: left press on anchor
    Input->>Kanade: send selection
    alt sent
        Input->>Runtime: mark_anchor_visited id and references
        Runtime->>Runtime: add if new
        Frame->>Runtime: read visited count in FrameKey
        Frame->>Frame: rebuild paints for every place
    else receiver gone
        Input->>Input: log error and do not mark
    end
```

- 状態は、範囲ごとに「マウスが乗っている → 選択中」「飛び先を覚えている → 訪問済み」「ほか → 非選択中」の順に決める。
- 色の優先は、状態ごとのキー → `\f[anchor.font.color]` → 定義の値。書かれた順は見ない。

## Components and Interfaces

| Component | Layer | Intent | Requirements | Contracts |
|---|---|---|---|---|
| 定義の読み取り | `areka-parsers` | 31 項目を運ぶ | 2.1, 2.2, 2.3, 2.7 | State |
| アンカーの上書き（`anchor_look.rs`） | 純粋 | 19 個のキーを 3 状態の値にする | 1.1〜1.8, 5.5, 6.1, 6.2, 6.5 | Service |
| 定義の値（`anchor_look.rs`） | 純粋 | 書かれた値と上書きから描く結果を決める | 1.5〜1.7, 2.1〜2.6, 4.1〜4.3, 5.1〜5.3, 6.3 | Service |
| 飛び先の記録（`anchor_look.rs`・`actor_choice_wait.rs`） | 純粋・結線 | 押した飛び先を覚える | 3.4〜3.8 | State |
| 色の語（`color.rs`・`look.rs`・`draw.rs`） | 純粋 | アンカーの 3 つの語を定義の色へ | 6.3, 6.4, 6.6 | Service |
| 状態と写し（`state*.rs`） | 純粋 | 寿命・範囲への写し・下線を字へ書き込むのをやめる | 1.9〜1.14, 4.6, 4.11, 4.13 | State |
| 状態の選び分け（`choice.rs`・`actor_present.rs`） | 純粋・結線 | 3 状態から選び、描き直す | 3.1〜3.3, 3.6, 3.10, 4.7〜4.10 | Service |
| 印の下線（`viewbox_draw_*.rs`） | COM | 字の色の下線を引く | 2.9, 4.1, 4.4, 4.5 | Service |
| 定義の警告（`choice.rs`・`actor_decoration.rs`） | 結線 | 縮退と知らない値の記録 | 2.8, 5.4, 5.6 | Service |
| 押下の結線（`areka-input`） | 入力 | 送れた押下の飛び先を渡す | 3.4, 3.9 | Event |

### 読み取り（`areka-parsers`）

```rust
/// アンカーの 3 つの状態の印（`blendmethod` は `selected` にだけ入る）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BalloonAnchor {
    pub selected: BalloonCursor,
    pub not_selected: BalloonCursor,
    pub visited: BalloonCursor,
}
impl BalloonModel {
    pub fn with_anchor(self, anchor: BalloonAnchor) -> Self;
    pub fn anchor(&self) -> &BalloonAnchor;
}
```

- `parse.rs` は、形状のキー 1 つと色のキー 9 個（`&'static str` の配列）を渡すと `BalloonCursor` を返す非公開の関数を 1 本足し、3 回呼ぶ。`get_scalar` のキーは `&'static str` なので、接頭辞から文字列を組む形にはしない。
- 面ごとの設定ファイルの優先は、統合した後の表を引く今の道に任せる。数として読めない色は、今の読み手が `KeyIssue` に残し、書かれていない成分とみなす。

### 純粋層

#### 印の値に足すもの（`color.rs`）

```rust
/// 印の下線の色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerPen {
    Fixed(Rgb),
    /// 字に差した色（作者の下線と同じ決め方）。
    Glyph,
}
pub struct ChoicePaint { /* fill・frame・text は先行 spec のまま */ pub underline: Option<MarkerPen> }

/// アンカーの色の語が引く色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AnchorText { pub selected: Rgb, pub not_selected: Rgb, pub visited: Rgb }
pub struct ColorWords { /* 先行 spec の欄 */ pub anchor: AnchorText }
impl ColorSpec { pub fn resolve(self, words: &ColorWords) -> Rgb; }
pub enum MarkerSet { Done, MethodFallback }
```

- `MarkerDef::paint` は `underline` に `MarkerPen::Fixed(線の色)` を返す。選択肢の結果は変わらない。
- 先行 spec が反転の印のために作る補色（`255 − 成分`）は、`color.rs` の `complement` に置いて両方が使う。

#### アンカーの上書き（`anchor_look.rs`）

```rust
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct AnchorMarkerOverride {
    pub selected: MarkerOverride,
    pub not_selected: MarkerOverride,
    pub visited: MarkerOverride,
    /// `\f[anchor.font.color]`。
    pub font: Option<Rgb>,
}

/// 台本の印の上書きの一式（`TextLook` と `ChoiceSpan` が持つ）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct MarkerOverrides { pub choice: ChoiceMarkerOverride, pub anchor: AnchorMarkerOverride }

impl MarkerOverrides {
    /// `\f` の 1 件。`cursor*` の 12 個と `anchor*` の 19 個のどれでもなければ `None`。
    pub fn apply(&mut self, key: &str, values: &[&str], words: &ColorWords)
        -> Option<Result<MarkerSet, &'static str>>;
}
```

- キーは `anchor.font.color` の完全一致、`anchornotselect`、`anchorvisited`、`anchor` の順に見る。残りの綴りは `MarkerItem::of_suffix` が読む。
- 値の読み方は全部 `MarkerOverride::set` に任せる。`anchor.font.color` は `MarkerItem::Font` として読み、結果を `font` に入れる。だから書き方・`default` での消去・誤りの理由が `\f[cursor*]` とそろう。
- `look.rs` の `apply_font_tag` は先行 spec の `current.marker.apply(…)` の行のままで、型だけが替わる。

#### 定義の値と描く結果（`anchor_look.rs`）

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AnchorState { Selected, NotSelected, Visited }

/// バルーンに書かれたアンカーの値（書かれていない項目を埋める前）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnchorStyle {
    /// `None` はアンカーの指定が無いバルーン。
    written: Option<WrittenAnchor>,
    /// 選択肢の選択中の定義の値。
    cursor: MarkerDef,
    /// 普通の文字の色。
    plain: Rgb,
}

impl AnchorStyle {
    pub fn resolve(anchor: &BalloonAnchor, cursor: MarkerDef, plain: Rgb) -> AnchorStyle;
    /// 色の語が引く色。
    pub fn words(&self) -> AnchorText;
    /// 1 つのアンカーの描く結果。`originals` は範囲の字の元の色（重なりを除く）。先頭の字の色を先頭に置く。
    pub fn paint(&self, state: AnchorState, over: &AnchorMarkerOverride, originals: &[Rgb]) -> ChoicePaint;
}
```

`WrittenAnchor` は非公開で、状態ごとの形状（`Option<MarkerShape>`）・塗り・線・文字の色（`CursorColor`）と、描画方法 1 つを持つ。31 項目が全部 `None` のときだけ `written` が `None` になる。知らない形状や描画方法も「書いた」に数える。

以下の `original` は `originals` の先頭（範囲が空なら普通の色）を指す。`paint` は、内側の関数 `def(state, over.font, original)` で状態の `MarkerDef` を作り、`MarkerDef::paint` に状態の上書きを重ね、最後に下線と補色を直す。

**指定のあるバルーンの `MarkerDef`**。`S` は `\f[anchor.font.color]` の色、`T` は「`S`、無ければ `anchor.font.color.*` の値、どちらも無ければ無し」。

| 項目 | 選択中 | 非選択中 | 訪問済み |
|---|---|---|---|
| 形状 | 書かれた値、無ければ `Underline` | 書かれた値、無ければ `None` | 書かれた値、無ければ `None` |
| 塗り | 書かれた値、無ければ普通の色 | 書かれた値、無ければ選択中の塗りが書かれていればその値、無ければ普通の色 | 書かれた値、無ければ普通の色 |
| 文字 | `T`、無ければ `Original` | `S`、書かれた値、`T` の順。無ければ `Original` | 書かれた値、無ければ (`T`×2＋普通の色)÷3 |
| 線 | 書かれた値、`T` の順。無ければ `cursor.pen` | 書かれた値、選択中の線が書かれていればその値、の順。無ければ非選択中の文字の色（`Original` なら `original`） | 書かれた値、無ければ訪問済みの文字の色 |
| 描画方法 | `anchor.blendmethod`、無ければ `Plain` | 同じ | 同じ |

- 一部の成分だけが書かれた色は、欠けた成分を「その項目が 1 つも書かれていないときの色」の同じ成分で埋める。その色が `Original` のときは普通の色の成分を使う。例えば、選択中の線の色が 1 つも書かれておらず、`anchor.font.color.r` だけが在るとき、線の G と B は、`anchor.font.color.*` が無いときに使う `cursor.pen` の成分になる。
- 訪問済みの式は `mix_disabled(T, 普通の色)` で計算する（同じ式・切り捨て）。`T` が無ければ 0,0,0、定義の `anchor.font.color.*` の欠けた成分は 0 とする。訪問済みの文字の色が 1 成分でも書かれていれば、式の中で `S` を使わない（要件 1.7）。
- `MarkerDef.pen` は 3 成分とも決めた値で埋める。先行 spec の `marker_def`（選択肢の既定で埋める関数）は使わない。

**指定の無いバルーンの `MarkerDef`**

| 項目 | 選択中 | 非選択中と訪問済み |
|---|---|---|
| 形状 | `cursor` の形状。下線が無ければ下線を足した形状 | `Underline` |
| 塗り・描画方法 | `cursor` の値 | 普通の色・`Plain` |
| 文字 | `S`、無ければ `cursor` の値 | `S`、無ければ `Original` |
| 線 | `cursor.pen` | 非選択中の文字の色と同じ |
| 下線の色 | 下線を足したときは字の色。`cursor` に下線が在れば線の色 | 字の色 |

**最後に直すこと**

1. 「下線の色」が字の色で、台本が線の色を指定しておらず、`paint` の答えに下線が在るときは、下線を `MarkerPen::Glyph` にする。ただし状態ごとの文字の色のキーが在るときは、上書きからそのキーだけを除いて決めた文字の色（補色も当てた後の `text`、無ければ `original`）を `MarkerPen::Fixed` に入れる。状態ごとのキーで線の色を変えないためである（要件 1.5）。`MarkerDef::text_or` は台本の形状と描画方法を見ないので、ここでは使わない。使うと、反転の印のバルーンで `\f[anchorstyle,underline]\f[anchorfontcolor,red]` を書いたとき、下線が背景に近い補色になって見えなくなる。
2. 塗りが在り、文字の色が指定されておらず、文字の色が塗りと同じなら、文字を塗りの補色にする（要件 4.3）。`text` が在ればそれを比べ、無ければ `originals` のどれか 1 つでも塗りと同じかを見る。同じ色の字が途中に 1 字でも在れば、範囲の全部を補色にする。「指定されていない」（`auto_text`）は次のとおり。
   - どの状態でも、状態ごとの文字の色のキーが在れば指定されている。
   - 指定のあるバルーンの選択中は `T` が無いとき、非選択中は `S`・書かれた値・`T` のどれも無いとき、訪問済みは書かれた値が無いとき。
   - 指定の無いバルーンの非選択中と訪問済みは、`S` が無いとき。
   - 指定の無いバルーンの選択中は、`S` が無く、`cursor` の文字の色が書かれておらず（`MarkerFont::Original` か `MarkerFont::OnFill`）、台本の選択中の上書きが 1 つ以上在るとき。上書きが無ければ今の画素を保つ（要件 2.9）。

`words` は、指定の無いバルーンでは 3 つとも普通の色を返す。指定のあるバルーンでは、`S` の無い `def` の文字の色が `Fixed` ならその色、ほかは普通の色を返す。

#### 色の語（`look.rs`・`draw.rs`）

- `LookLayers` に `anchor_text: AnchorText` を足す。`from_balloon` は既定の文字の色を 3 つとも入れて返し、`ResolvedFont::resolve_with_background` が `AnchorStyle::words()` の値で置き換える。`LookLayers::words` が `ColorWords` へ渡す。
- 定義が替わると `LookLayers` の比べで違いが分かり、今の `Decoration::set_layers` が語を引き直す。
- 代用が無くなるので、`Note::AnchorColorAsDefault` とその腕を消す。`classify_font_tag` の形は変えない。19 個のキーは `Note::Unowned` を返さなくなり、「効かない」と診断されない（要件 6.6）。

#### 状態と写し（`state*.rs`）

- `look_to_push(&self) -> Cow<'_, TextLook>` は、`marker` が空でなければ空にした写しを返すだけになる。下線は立てない。`\f` で飾っていないアンカーの字は番号 0（既定）になり、定義を受け取った後は、その定義の書体と大きさで描かれる（要件 4.13）。
- `anchor_begin` は `self.decor.current.marker` を範囲へ写す。`CueCommand::Choice` の適用も同じ値を写す。写した後は、流れの `\s` で別の場所へ移るときのほかは変えない（要件 1.11）。先行 spec はアンカーに空を入れるので、そのテストの期待値を直す。選択肢の上書きがアンカーに効かない決め（先行 spec の要件 6.2）は、`choice_paints` が種類を見て片方だけを読むことで守る。
- **流れの `\s` で別の場所へ移るとき**（`state_reroute.rs` の `take_spans`）: 移るアンカーの上書きが、移る前の場所の今の上書きと同じなら、移った先の今の上書きに替える。違えば保つ。選択肢と字の見た目の決まりと同じで、本文に `\s` を書いた台本と結果がそろう（要件 1.12）。元の場所に残る側は変えない。
- 上の比べと置き換えは、種類ごとの欄だけで行う。選択肢は `marker.choice`、アンカーは `marker.anchor` を見る。`MarkerOverrides` を丸ごと比べると、選択肢を足した後に `\f[anchor*]` を書いただけで値が違うとみなされ、選択肢の印が変わる（要件 1.13）。
- `place_span` は、アンカーでは ID と引数に加えて `marker.anchor` も同じときだけ、前の範囲へつなぐ。見た目の違う 2 つのアンカーを 1 つにしないためである。選択肢の条件（`is_rest_of_choice`）は変えない。
- 戻す操作・`\c`・スコープ・箱への写しは、`TextLook` を丸ごと扱う今の仕組みのまま効く。

#### 飛び先の記録（`anchor_look.rs`・`actor_choice_wait.rs`）

```rust
/// 押したことのある飛び先（ID と続く引数の組）。
#[derive(Debug, Default)]
pub struct VisitedAnchors(Vec<(String, Vec<String>)>);
impl VisitedAnchors {
    /// 新しく足したら `true`。
    pub fn insert(&mut self, id: &str, references: &[String]) -> bool;
    pub fn contains(&self, id: &str, references: &[String]) -> bool;
    pub fn len(&self) -> usize;
}

impl TextLayerRuntime {
    /// 押したアンカーの飛び先を覚える（新しいときだけ `debug!` を残す）。
    pub fn mark_anchor_visited(&mut self, id: &str, references: &[String]);
    /// 覚えているか（ほかのクレートのテストの読み口）。
    pub fn anchor_visited(&self, id: &str, references: &[String]) -> bool;
}
```

- 比べは文字列の完全一致で、並びも見る。数は利用者が押した異なる飛び先の数なので、線形に探し、上限は置かない。
- `forget_actor`・`\c`・台詞の頭・定義の差し替えでは消さない。ランタイムが作り直されたときだけ空に戻る。
- 不変条件: 記録は増えるだけなので、数が同じなら中身も同じである。

#### 状態の選び分け（`choice.rs`・`actor_present.rs`）

```rust
pub fn choice_paints(spans: &[ChoiceSpan], hover: Option<usize>, style: &ResolvedChoiceStyle,
    anchor: &AnchorStyle, visited: &VisitedAnchors, looks: &GlyphStyles<'_>) -> Vec<ChoicePaint>;
```

- 選択肢は先行 spec のまま `span.marker.choice` を使う。アンカーは状態を決めて `anchor.paint(state, &span.marker.anchor, 範囲の字の元の色)` を呼ぶ。
- `FrameKey` に `visited: usize`（覚えた飛び先の数）を足す。全部の場所の配置が 1 度作り直され、`LineKey` の比べで見た目の変わった行だけが焼き直される。
- `AnchorStyle` は、`ResolvedFont::resolve_with_background`（色の語のため）と `ResolvedBalloonText::resolve_with_background`（描くため）が 1 度ずつ解く。選択肢の定義の値と同じ形である。`ResolvedBalloonText.anchor_style` は `FrameMemo::matches` の比べに入るので、バルーンが替われば描き直される。

### 描画の層

#### 印の下線（`viewbox_draw_decoration.rs`・`viewbox_draw_render.rs`）

```rust
pub(crate) struct MarkerRanges {
    pub text: Vec<(DWRITE_TEXT_RANGE, Rgb)>,
    pub underlines: Vec<(DWRITE_TEXT_RANGE, MarkerPen)>,
}
/// 作者の下線から決まった色の印の下線を除き、字の色の印の下線を足した区間（位置の順・重なりは無い）。
pub(crate) fn glyph_underlines(author: &[DWRITE_TEXT_RANGE],
    marks: &[(DWRITE_TEXT_RANGE, MarkerPen)]) -> Vec<DWRITE_TEXT_RANGE>;
```

- `glyph_underlines` は、先行 spec の `without_marked` を置き換える。
- `line_draw` は、1 回目に `glyph_underlines` の答えを集める（`LineStroke.pen` は `None` ＝字に差した筆で塗る）。2 回目に `Fixed` の区間だけを `pen` つきで集める。アンカーが `\f[underline,1]` の字に続くときも、今と同じく 1 本の線として集まる。
- 印の文字の色は、下線を集める前に差し終えている。だから `Glyph` の下線は、アンカーの文字の色にも、アンカーが包む選択肢の文字の色にも付いていく。今の動きと同じである。
- はみ出しと寄せ（`measure_marker_strokes`・`pull_window`）には、`Fixed` と `Glyph` の両方の区間を渡す。
- 途中の字の道（`viewbox_draw_fade.rs`）は変えない。`pen` が `None` の線は、作者の下線と同じに扱われる。
- 飾りの無いアンカーの行は「既定だけの行」（`LineStyles.default_only`）になり、行の箱の寸が `block_extent(run.size)` から `font.height` へ替わる。値は同じはずだが、`f32` の引き算の丸めだけ違いうる（「Windows で測る値」の 1）。

### 結線の層

#### 定義の警告

- 先行 spec の `CursorFallback`（`key`・`value`・`reason`）・`cursor_fallbacks`・`warn_cursor_fallback` を、`MarkerFallback`・`marker_fallbacks`・`warn_marker_fallback` へ改名し、`anchor.style`・`anchor.notselect.style`・`anchor.visited.style`（知らない値）と `anchor.blendmethod`（縮退する値・知らない値）を足す。
- 回数の決まりと欄（`balloon`・`key`・`value`・`reason`）は同じ。警告の文面の「選択肢の印」は、アンカーにも当てはまる言い方へ直す。`anchor.blendmethod` は 3 つの状態に効くが、キーが 1 つなので警告も 1 件である。

#### 押下の結線（`areka-input/src/balloon.rs`）

```rust
pub(super) fn settle_after_selection(runtime: &Rc<RefCell<TextLayerRuntime>>, place: &PlaceKey,
    kind: SpanKind, id: &str, references: &[String]);
```

- `dispatch_selection` は、送る前に引数の写しを取り、送れたときだけ呼ぶ。種類がアンカーなら `mark_anchor_visited` を呼ぶ。
- 文字の層が無いときのアンカーの腕は、今は何も残さない。`error!`（`event = "balloon_anchor_visited_skipped"`）を残す形に変え、`dispatching_an_anchor_without_a_text_layer_logs_no_error` の期待値を直す。
- 押した後に描くための起床は足さない。選択肢の済みと同じく、押下を処理した回の提示が拾う。

## Data Models

永続する値は無い。

| 値 | 持ち主 | 消える時・変わる時 |
|---|---|---|
| 書かれた値（`AnchorStyle`） | `ResolvedBalloonText` | バルーンか面が替わって解き直したとき |
| 実行時の値（`TextLook.marker.anchor`） | 場所ごとの `Decoration` | 戻す操作・`default`。`\c` では残る |
| 範囲の上書き（`ChoiceSpan.marker`） | `ActorTextState.choices` | 範囲と一緒に消える |
| 覚えた飛び先（`VisitedAnchors`） | `TextLayerRuntime` | ゴーストの終わり・読み直し・交代（ランタイムの作り直し）。SHIORI だけの読み直しでは残る |

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| 19 個のキーの値が無い・多い・読めない・使えない語 | その項目を変えずに続ける | 先行 spec の `warn!`（actor・key・value・reason）。同じ指定は 1 台本に 1 度 |
| 台本の描画方法が 11 個のどれか | `none` と同じに塗る | `Note::MarkerMethodFallback` の `warn!`。同上 |
| `anchor.*` の知らない形状・描画方法、縮退する描画方法 | 書かれていないときの値で描く | `warn!`（balloon・key・value・reason）。値が決まったときに 1 度 |
| `anchor.*` の色が数でない | 書かれていない成分とみなす | 今の読み手が残す（`KeyIssue`） |
| 選択を送れない | 訪問済みにしない | 今の `anchor_selection_send_failed` |
| 送れたが、文字の層が無いか借りられない | 訪問済みにできないまま続ける。同じアンカーをもう 1 度押せば覚える | `error!` 1 件 |

panic する道は足さない。

## Testing Strategy

### 変更の前の画素を残す（最初のタスク・Windows）

1. 先行 spec の着地した形と「先行 spec の実装との照合」を照合する（済み。違う所は無い）。
2. `tests/choice_marker_pixels_test.rs` にアンカーの場面を足す。`anchor.*` の無い定義で、反転の印・矩形・印なし・下線の 4 つの `cursor.style` を、マウスが無い／乗ったで描く。文字は次の形を含める。
   - 範囲の中で色が変わる・大きさが変わる・`\f[underline,0]` が在る
   - `\f[underline,1]` の字のすぐ後ろにアンカーが続く
   - 選択肢を包み、中の選択肢にマウスが乗る
   - 2 行に折り返す・面の下端（縦書きは左端）の行・途中の字
3. 横書きと縦書き、拡大率 1.0 と 1.25、箱 1 つで `before` を書き、書いた版をコミットの本文に残す。ソースを変えるのはその後にする。
4. 実装の後に `after` を書いて比べる（2.9・8.5）。

### 純粋層

- 「値の決まり方」の表の全部の欄を、定義の有無・`S` の有無で確かめる。色の一部だけ・`anchor.blendmethod` だけ・知らない形状だけのバルーンも見る（8.2・2.4・2.5・2.8）。
- 16 項目 × 定義の有無 × 上書きの有無 × `default` での復帰。`\f[anchor.font.color]` と状態ごとのキーの順を入れ替えても同じ結果になること。`\f[anchor.font.color]` が線の色と訪問済みの色を決め直し、`anchor.visited.font.color.r` だけが在れば訪問済みを変えないこと（8.1・1.1〜1.8）。反転の印のバルーンで `\f[anchorstyle,underline]\f[anchorfontcolor,red]` を書いても、下線の色が `anchorfontcolor` の無いときと同じになること（1.5）。
- 指定の無いバルーンで、上書きの無い 3 状態の `ChoicePaint` が、非選択中と訪問済みは下線（字の色）だけ、選択中は選択肢の結果に字の色の下線を足したものになること（2.6・2.9）。`before` と違い、全体のテストで毎回確かめる。
- 補色: `anchor.style,square` だけの定義で選択中と非選択中が、普通の色が黒の `anchor.visited.style,square` で訪問済みが補色になること。`\_a[x]\f[color,red]注意\f[color,default]説明\_a` のように 2 字目以降だけが塗りと同じ色でも補色になること。文字の色を書けば補色にしないこと。`cursor.brush.color.*` が黒だけのバルーンの選択中は、上書きが無ければ変わらないこと（4.3・2.9）。
- `emo2`・`StayseeBalloon`・`claudia` の `anchor.*` の値から、`research.md` 4.7 節の表の色と形になること。
- 範囲への写し: 開いた後の `\f`、`\c`、戻す操作、別のスコープ、箱、バルーンの替わり（1.9〜1.14）。選択肢の `ChoicePaint` が `\f[anchor*]` で変わらないこと（1.13）。
- 流れの `\s` で移ったアンカーの上書きが、本文に `\s` を書いた台本と同じになること。スコープに従う箱と、箱に閉じる箱の両方で見る。移る前に `\f[anchor*]` を書き替えたアンカーは、写した値を保つこと（1.12）。選択肢の後に `\f[anchor*]` を書いても、移った選択肢の上書きが変わらないこと（1.13）。
- 装着より先に届いたアンカーの字の番号が 0 であること（4.13）。アンカーの中の `\f[underline,false]` で印の下線が消えず、`anchornotselectstyle,none` で作者の `\f[underline,1]` が残ること（4.5・4.6）。
- 訪問済み: ID だけ・引数だけ・引数の並びの違いを別の飛び先とみなすこと。`\c`・台詞の頭・`forget_actor`・定義の差し替えで残ること。新しいランタイムでは空であること（3.2・3.5・3.7・3.8）。
- `\f[color,default.anchor]` ほか 2 つと、`\f[cursorfontcolor,default.anchor]` が定義の色になり、警告が 0 件であること。指定の無いバルーンでは普通の色になること（6.3・6.4）。
- 19 個のキーの誤りの記録と、`check_script` の分類（6.5・6.6）。

### 結線と押下

- 同じ飛び先を持つ別のスコープと箱の配置が、押した後のフレームで作り直され、訪問済みの `ChoicePaint` になること（3.6・3.10）。違う飛び先の行は焼き直されないこと。
- 普通のバルーンと箱の左押しで覚え、右と中のボタン・送れなかった押下では覚えないこと。席のランタイムを新しいものに差し替えると、同じ飛び先が非選択中から始まること。2 つの席の記録が混ざらないこと（8.3・3.4・3.8・3.9）。
- 定義の警告が普通のバルーンと箱で 1 件ずつ、同じ値の解き直しで 0 件（2.8・5.4・5.6）。台本の縮退は同じ指定の 2 回目で 0 件（5.5）。

### 画素（Windows・実 GPU）

- 3 つの状態 × 4 つの形状 × 横書きと縦書きで、塗り・枠・下線の位置と色、文字の色を読み戻す。箱は状態ごとに 1 つの形状で同じ結果になることを見る（8.4・7.1・7.2）。
- 選択中から訪問済みへ移った後に、前の矩形と下線が残らないこと（3.10）。
- 実機の確かめ（8.6）は、`emo2`・`StayseeBalloon`・`claudia`（横書きと、縦書きに書き替えた写し）・`areka-balloon` で、同じ飛び先を 2 度出す台本を流し、見る・乗せる・押す・もう 1 度出す、の順に人が見る。

## Windows で測る値

どれも仮の答えで進める。1〜3 は最初のタスクで書いた `before` と、下線の結線の直後に比べる。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| 1 | 飾りの無いアンカーの行の箱の寸が `font.height` に替わっても、画素が変わらないか（縦書きは列の基線に効く） | 変わらない | `line_styles_into`: 字の色の印の下線が在る行だけ `block_extent(run.size)` を渡す |
| 2 | 接する 2 つの区間を続けて渡しても、DirectWrite が今と同じ本数と太さの下線を教えるか | 教える（下線の有無は字ごとの状態で、描くのは 1 回） | `glyph_underlines`: 接する区間を 1 つにまとめる |
| 3 | はみ出しの覚えが行の覚えから印の覚えへ移っても、面の端の行の画素が変わらないか | 変わらない | `measure_marker_strokes` に渡す区間（作者の下線も合わせて測る） |
| 4 | 押した直後に、同じ飛び先のほかのアンカーが次の描画で替わるか | 替わる（`FrameKey.visited` で足りる） | `actor_frame_whole.rs` の門の鍵 |
| 5 | `StayseeBalloon` の訪問済み（0,66,153）を非選択中（0,80,180）と見分けられるか | 見分けにくいが、正典の式のまま出す | 直さない。互換の記録に書く |

骨組みを変えうる値は見つからなかった。1〜3 が外れて右の列でも直らないときは、`MarkerPen::Glyph` の区間を行の見た目の側（`LineStyles.underlines`）へ足せば、行の覚えも集め方も今の道に戻る。型・状態の決め方・記録は変わらない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces |
|---|---|---|---|
| 1.1, 1.2, 1.3 | 3 状態の上書き | アンカーの上書き | `MarkerOverrides::apply` |
| 1.4 | 別名は同じ項目 | アンカーの上書き | `MarkerItem::of_suffix` |
| 1.5 | `anchor.font.color` | アンカーの上書き・定義の値 | `AnchorMarkerOverride.font`・`AnchorStyle::paint` |
| 1.6 | 状態ごとのキーが優先 | 定義の値 | `MarkerDef::paint`（上書きが先） |
| 1.7 | 訪問済みの色が書かれているとき | 定義の値 | `AnchorStyle::paint` の表 |
| 1.8 | `default` で消す | アンカーの上書き | `MarkerOverride::set` |
| 1.9 | 戻す操作 | 状態と写し | `reset_look_to`（今のまま） |
| 1.10 | `\c` で保つ | 状態と写し | `clear_content`（今のまま） |
| 1.11 | 開いた後の指定 | 状態と写し | `anchor_begin`・`ChoiceSpan.marker` |
| 1.12 | スコープと箱 | 状態と写し | `Decoration`・`take_script`（今のまま）・`take_spans` |
| 1.13 | 選択肢を変えない | 状態の選び分け・状態と写し | `MarkerOverrides` の 2 欄・`choice_paints`・`take_spans` |
| 1.14 | バルーンの替わり | 状態の選び分け | `ResolvedBalloonText.anchor_style` |
| 2.1, 2.2, 2.3 | 3 状態の定義の値 | 定義の読み取り・定義の値 | `BalloonAnchor`・`AnchorStyle::resolve` |
| 2.4, 2.5 | 書かれていない項目と成分 | 定義の値 | `AnchorStyle::paint` の表 |
| 2.6 | 指定の無いバルーン | 定義の値 | `AnchorStyle.written` が `None` |
| 2.7 | 面ごとの上書き | 定義の読み取り | `map_merged`（今のまま） |
| 2.8 | 知らない形状 | 定義の警告 | `marker_fallbacks` |
| 2.9 | 画素を変えない | 定義の値・印の下線 | `MarkerPen::Glyph`・`glyph_underlines` |
| 3.1, 3.2, 3.3 | 状態の選び方 | 状態の選び分け | `choice_paints`・`AnchorState` |
| 3.4 | 押したら覚える | 押下の結線・飛び先の記録 | `dispatch_selection`・`mark_anchor_visited` |
| 3.5 | 同じ飛び先 | 飛び先の記録 | `VisitedAnchors::contains` |
| 3.6 | 表示中のアンカーへ | 状態の選び分け | `FrameKey.visited` |
| 3.7, 3.8 | 覚える期間 | 飛び先の記録 | `TextLayerRuntime` の寿命・`prepare_runtime` |
| 3.9 | 右と中のボタン | 押下の結線 | `on_balloon_pointer_pressed`・箱の押下（今のまま） |
| 3.10 | 切り替えと消し残し | 状態の選び分け | `FrameKey.visited`・`LineKey` |
| 4.1 | 4 つの形状 | 定義の値・印の下線 | `MarkerDef::paint`・`frame_rects` |
| 4.2 | 文字の色の優先 | 印の下線 | `MarkerRanges.text` |
| 4.3 | 補色 | 定義の値 | `AnchorStyle::paint` の「最後に直すこと」の 2 |
| 4.4, 4.5 | 作者の下線との重なり | 印の下線 | `glyph_underlines` |
| 4.6 | `\f[underline,false]` | 状態と写し | `look_to_push` |
| 4.7, 4.8 | 折り返し・1 行に 2 つ以上 | 状態の選び分け | `annotate_lines`・`ChoiceRowSegment.paint` |
| 4.9 | 選択肢を包むとき | 状態の選び分け | `marker_ranges` の列の順 |
| 4.10 | 途中の表示 | 状態の選び分け | `annotate_lines`（今のまま） |
| 4.11 | 閉じた後 | 状態と写し | `look_to_push`・範囲の終わり |
| 4.12 | 押せる範囲と配置 | 境界の外 | `derive_hit_rows`・`line_bands`（今のまま） |
| 4.13 | 先に届いた字 | 状態と写し | `look_to_push` |
| 5.1, 5.2 | 描画方法 | 定義の値 | `MarkerMethod`・`MarkerDef::paint` |
| 5.3 | 3 状態に効く | 定義の値 | `WrittenAnchor` の描画方法 |
| 5.4, 5.6 | 定義の記録 | 定義の警告 | `marker_fallbacks`・`warn_marker_fallback` |
| 5.5 | 台本の記録 | アンカーの上書き | `Note::MarkerMethodFallback` |
| 6.1, 6.2 | 値の書き方 | アンカーの上書き | `MarkerOverride::set` |
| 6.3, 6.4 | アンカーの色の語 | 色の語 | `AnchorStyle::words`・`ColorSpec::resolve` |
| 6.5 | 誤り | アンカーの上書き | `MarkerOverride::set` |
| 6.6 | `check_script` | 色の語 | `classify_font_tag`（今のまま） |
| 7.1 | 箱 | 全部の層 | 箱も同じ `resolve_with_background` と `choice_paints` を通る |
| 7.2 | 縦書き | 印の下線 | 先行 spec と同じ道を通る |
| 8.1, 8.2, 8.3, 8.4, 8.5, 8.6 | テストと実機 | テスト | Testing Strategy |
| 8.7, 8.8 | 台帳と互換の記録 | 文書 | File Structure Plan の「文書」 |

## Open Questions / Risks

設計の話し合いで決めたこと（1〜6 は 2026-12-30、7 は 2026-12-31 に承認）。後で変えるなら、右の所だけを直す。

| # | 決め | 理由 | 直す所 |
|---|---|---|---|
| 1 | 指定の無いバルーンで、状態ごとの文字の色のキーだけを書いたアンカーの中に色の違う字が在るとき、下線は先頭の字の色 1 色にする | 先行 spec の決め 2（線の色は先頭の字の色）と同じ。字ごとに元の色で引くには、描く側が元の色をもう 1 度引く必要がある。指定が無いときの字ごとの色は保つ | `AnchorStyle::paint`・`marker_ranges` |
| 2 | 補色にするかどうかは、範囲の字のどれか 1 つでも塗りと同じ色かで決め、範囲の全部を補色にする | 読めない字を残さず、1 つのアンカーの文字の色を途中で変えない | `AnchorStyle::paint` |
| 3 | 補色にしても線の色は変えない。`anchor.style,square+underline` だけを書き、`cursor.*` を書いていないバルーンの選択中では、下線が塗りと同じ色になって見えない | 要件 4.3 は文字だけを挙げている。文字は読める | `AnchorStyle::paint` |
| 4 | 指定の無いバルーンの選択中は、台本の上書きが無ければ補色にしない。`cursor.brush.color.*` に黒だけを書いたバルーンでは、今と同じく黒い矩形に黒い字になる | 要件 4.3 と 2.9 が両方当てはまるので、画素を変えない方を採る | `auto_text` の条件 |
| 5 | 台本の並行する流れの中の `\s` が、まだ現れていない字を箱へ移すとき、飾りの無いアンカーの字は、開いていても閉じていても、箱の書体と大きさになる。今は、下線が書き込まれているのでバルーンの書体のまま移る。開いているアンカーの前の字も同じである | 下線を字へ書き込むのをやめると、アンカーの無い台本と同じ動きになる。要件 2.9 の例外にし、ほかの場面では変わらないことをテストで固定する | `state_reroute.rs` の `take_rest` |
| 6 | 送れたのに文字の層が無いとき、アンカーでも `error!` を残す（今は残さない） | 記録の無い失敗の道を作らない | `dispatch_selection` |
| 7 | 流れの `\s` で別の場所へ移るアンカーは、選択肢と同じ決まりで、移った先の今の上書きに合わせる | 字の見た目と選択肢がこの決まりなので、アンカーだけ違うと 1 つの箱で見た目が混ざる | `state_reroute.rs` の `take_spans` |

危険:

- 画素が変わらないことは Windows でしか確かめられない。`before` を書く前にソースを変えると、比べる相手が無くなる。
- 先行 spec が直すテストの多くを、本 spec がもう 1 度直す。型の替わりだけのタスクを、動きを変えるタスクと分ける。
- 装着より先に `\f` で飾った字は、アンカーの外と同じく装着前の既定のまま残る。要件 4.13 の範囲の外である。

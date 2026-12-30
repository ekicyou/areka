# Design Document: text-ruby

パスは、特に書かないときは `crates/areka-emo-text/src/` の下を指す。行番号と行数は、2026-12-30 に枝の先頭 `a606d4f` で確かめた。

## Overview

**Purpose**: 台本の `\![text,ruby,親文字,ルビ]` でルビを、バルーンのキー `line_height`・`letter_spacing` で行と字の間隔を、作者が決められるようにする。
**Users**: 台詞を読む人、当て読みを書くゴーストの作者、組み方を決めるバルーンの作者。
**Impact**: `areka-emo-text` の配置に「字ごとの空き」と「字が受け持つルビ」を足す。タグもキーも無い台詞は、今の配置と描画の道をそのまま通る。

親文字は今と同じ 1 字 1 項目の字として届き、時刻・口パク・題・中断位置は今の仕組みで合う。ルビは、親文字の通し番号の範囲に結び付けた控えとして状態に持ち、配置のときに受け持ちの親文字へ配る。描くときは、ルビの字を 1 字ずつの小さな TextLayout で行の絵に重ねる。

### Goals

- 組・行の間隔・字の間隔を、横書きと 2 つの縦書きで 1 つの配置の計算に乗せる。
- 1 字ずつの表示、`\C` の書き足し、パラレルの `\s` で、見えている字を動かさない。
- タグもキーも無い台詞の行・位置・画素・時刻を変えない。

### Non-Goals

- 圏点、青空文庫式の書き方、ルビの揃え方の選択、熟語ルビの自動分割、両側のルビ、ルビの大きさ・位置・書体のキー。
- 禁則・ぶら下げ・切れ目の空白の決まり（`text-typesetting`）、縦中横・字の向き・括弧の詰め（`text-combine-upright`）、影（`text-align-shadow-canon`）。
- 長い台詞の折り返しの重さを今より減らすこと（重くしないことだけを確かめる）。

## Boundary Commitments

### This Spec Owns

- タグ `\![text,ruby,…]` の引数と `\q` の題の中のルビの読み方、合図の並び、受け手の表の行、検査の答え。
- キー `line_height`・`letter_spacing` の転記・値の型・解決・警告と、行送り・字の間の空きの式への結線。
- 組の控え（`state_ruby.rs`）と、消去・`\C`・先読み・移し替えでのそろえ方。
- 組の長さ・字ごとの空き・ルビの受け持ちの計算（`layout_ruby.rs`）と、行の分け方の「組」の段。
- ルビの描き、行の外に出たルビの切り方、行の間が狭いときの記録。

### Out of Boundary

- 切れ目の表（`kinsoku.rs`）と文節の求め方（`segment.rs`）。
- `TextItem` の種類と `Seam.tail` の型。どちらも変えない。
- 字の現れる時刻の計算（`RevealSchedule`）・口パク・現れ方の姿。
- 角括弧の引数の区切り方と `Instruction`・`CueCommand` の形。
- あふれの判定と自動スクロールの位置。ルビは数えない。
- 同梱のバルーンの定義。

### Allowed Dependencies

- 前提は `text-typesetting`・`text-reveal-fade`・`text-reveal-dance`・`balloon-break-position` で、どれも着地している。
- 依存の向きは `areka-parsers` → `areka-sakura::text_tag` → `spacing`（値）→ `state_ruby`（控え）→ `typeset_plan` → `layout`（`layout_ruby`・`layout_spaced`）→ `lookahead` → `actor*` → `viewbox*`（描画）。左の部品は右の部品を参照しない。
- 新しい外部クレートと新しい束縛は足さない。`IDWriteTextLayout1::SetCharacterSpacing` の束縛は `bindings.rs:3494` に在り、公式の文書では前側・後ろ側の間隔を「読む順で字の前・後」に付ける。

### Revalidation Triggers

- `PositionedGlyph` の `space`・`ruby` の形、または「`advance` は組の空きを含み、字の間隔と、切れた組の後ろの空きは `space.gap` に在る」の決まりが変わる → `text-combine-upright`・`balloon-inline-image`・`text-align-shadow-canon`・`choice-marker-styling`。
- `GlyphMetrics` に既定の中身つきの関数が増える → `SpacedMetrics` に委譲を足す（コンパイラは教えない）。
- `Seam`・`push_seam`・`rest_of_run` の意味が変わる → 本 spec の控え。
- `RevealSchedule` の序数の数え方が変わる → ルビの受け持ち。

## Architecture

### Existing Architecture Analysis

- 台本の命令は `compile.rs` の `scan` が合図に直す。`\!` は長さ 0 の汎用の合図 1 つになり、後ろの字を遅らせない（`compile.rs:444`）。
- `state.rs` は 1 書記素を 1 項目・1 番号にし、時刻・装飾の番号も同じ番号で持つ。
- 折り返しは、禁則とぶら下げが既定なら計画（`TypesetPlan`）を通らない（`actor_arrange.rs:50`）。
- 行送りの式は `TextLayerConfig::line_pitch`（`state.rs:85`）の 1 つで、配置は `line_pitch_of`（`layout_styled.rs:180`）だけを通る。帯の上限（`choice.rs:237`）とプロパティ `lines`（`balloon_props_derive.rs:85`）も同じ式を読む。
- 行は 1 つの TextLayout で描かれ、配置の `inline_pos` は描画で使われない（`layout_scan.rs:499`）。
- 既存のテストは `layout`・`layout_styled`・`typeset_plan`・`arrange_lines`・`segment_advance_sum`・`line_bands`・`choice_ranges`・`needs_margin`・`line_layout_with_strokes`・`cut_to` を直に呼ぶ。要件 11.2 のため、これらの引数は変えない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    TagReader[text_tag reader] --> Compile[compile carrier and Text cue]
    TagReader --> Check[check_script and strict]
    Compile --> State[state and RubyMarks]
    Keys[balloon parse keys] --> Spacing[spacing values]
    Spacing --> Metrics[SpacedMetrics]
    State --> Plan[typeset_plan with groups]
    Plan --> Shapes[layout_ruby shapes]
    Metrics --> Layout[layout scan]
    Shapes --> Layout
    Layout --> Glyph[PositionedGlyph space and ruby]
    Metrics --> Bands[choice line_bands]
    Glyph --> LineDraw[character spacing and ruby paint]
    Glyph --> Tight[tight gap record]
```

**決めたこと**（番号は `research.md` 9 節の項目）

| 項目 | 決定 | 理由 |
|---|---|---|
| 1 合図 | 今の汎用の合図（長さ 0）の直後に、親文字の `Text` を 1 つ出す。`\q` の題は、`Choice.text` を親文字だけにし、直前に運搬名 `\q` の合図を組ごとに 1 つ出す | 口パク・題・バックログ・時刻の受け手を 1 つも直さない。`text-combine-upright` と同じ形である |
| 1 中断位置 | 組の命令の「済んでいるはずの項目の数」を、出した合図の数にする | 今の「命令 1 つにつき 1」（`compile.rs:622`）では、親文字の途中でもタグの終わりを答える |
| 2 組の持ち方 | 状態は番号の範囲の控え `RubyMarks`、配置の結果は字ごとの欄 `space`・`ruby` | `TextItem` と `Seam.tail` の型、時刻、装飾が今のまま動く |
| 3 計画を通す条件 | 区間の全文か届いた字の控え `RubyMarks` が空でなければ（`groups` か `tails` に組が在れば）`Typeset` の道を通す | 組の後ろの字で前の字の行が変わりうるので、届く前から同じ道を通す。`\C` で組が丸ごと切れた後も、残った字が動かない |
| 4 組の段 | 「文節 → 単位 → 組 → 1 字」の順に試す | 組の前後の字がくっついた長い単位でも組が割れない |
| 5 切れた組 | 切った親文字を控えに残し、空きと受け持ちは元の組から計算する | 残った字だけで組み直すと、残った字が動く |
| 6 行送り | 測り手を呼び出しの間だけ包む `SpacedMetrics` が、書かれた行送りと字の間隔を答える | 配置・`\n`・`\_l`・帯が読む口が今のまま替わる。描き手に古い値が残らない |
| 7 字間 | 行の TextLayout の字間（`SetCharacterSpacing`）で、配置の位置へ合わせる | 下線・当たり・動きが 1 つの行から出る |
| 8 ルビの描き | ルビの字ごとの小さな TextLayout を、印と同じ順の数え方で字の絵へ振り分ける | ルビの筆を自分で選ぶので、ホバーの色が付かない。字間の効き方にも頼らない |
| 9 切り抜き | 行が見えている先頭の行より前か、文字の領域と重なっているかで、ルビを「描かない・領域で切る・面の端まで描く」に分ける | 自動・手動のどちらの送りでも、隠れた行のルビが残らない |
| 10 字の枠 | 横書きの字の枠は、基線の `0.88 × 字の大きさ` 上から始まるとする | 和文の書体の普通の比。測りで外れたら式の定数だけを替える |
| 11 あふれ | ルビを、あふれの判定と `ink_top_inset` に数えない | 決め 5（1 行目を動かさない）を保つ |
| 12 狭いときの記録 | 配置を作り直したフレームだけで、場所ごとに 1 件を `warn!` で残す | 毎フレームの手間が増えない |

採らなかった案: `TextItem` に組の種類を足す案は、序数を数える全部の所と、`TextItem::Glyph` を書く 33 ファイルに及ぶ。ルビだけを別の行にする案は、行の番号で動くスクロール・薄れ・当たりを崩す。行の中の物（`IDWriteInlineObject`）にする案は、下線・色・当たりを作り直す。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 解析 | `areka-parsers` | 2 つのキーの生の文字列、引数の字ごとの綴りの終わり | 依存は増えない |
| 台本 | `areka-sakura` | 引数と題の読み、合図、中断位置、検出点 | 依存は増えない |
| 文字の層 | `areka-emo-text` | 控え・計画・配置・描画 | 依存は増えない |
| 描画 | DirectWrite・Direct2D（既存） | 字間、半分の大きさの TextLayout | 束縛は増えない |

## File Structure Plan

上限は 1 ファイル 1,000 行である。「先約」は、`main` に設計が在る未実装の spec が先に足した場合の見込みを指す。

### 新しいファイル

```
crates/areka-emo-text/src/
├── spacing.rs                    # LineHeight・LetterSpacing・TextSpacing（値・解決・警告・約 190）
├── spacing_tests.rs
├── state_ruby.rs                 # RubyMarks・RubyGroup・合図の受け取り・切り・移し（state.rs の子・約 260）
├── state_ruby_tests.rs
├── layout_spaced.rs              # SpacedMetrics（layout.rs の子・約 80）
├── layout_ruby.rs                # 字ごとの空きとルビの位置（layout.rs の子・約 260）
├── layout_ruby_tests.rs          # 形・行の分け方・3 つの書字方向
├── layout_ruby_seam_tests.rs     # つなぎ目の全数検査
├── layout_spacing_tests.rs       # 行送りと字の間隔の配置
├── viewbox_ruby.rs               # 行のルビを描く範囲の判定（純粋・約 90）
├── viewbox_ruby_tests.rs
├── viewbox_draw_spacing.rs       # 行の TextLayout に字間を付ける（COM・約 130）
├── viewbox_draw_ruby.rs          # ルビの小さな TextLayout・はみ出し・描き（COM・約 280）
├── viewbox_draw_ruby_tests.rs
├── actor_ruby.rs                 # 行の間が狭いときの記録（約 110）
├── actor_ruby_tests.rs           # 分かれて届く台本・\C・\s・選択肢・現れ方・スクロール・折り返しの時間の測り
└── actor_spacing_tests.rs        # 2 つのキーの切り替え・場所ごとの独立・警告の件数・帯と当たり
crates/areka-emo-text/tests/
└── ruby_readback_test.rs         # ルビの墨の位置・余白・線・途中のフェード・字間
crates/areka-parsers/src/balloon/spacing_keys_tests.rs
crates/areka-sakura/src/
├── text_tag.rs                   # ruby の引数と題の読み手（約 170）
├── text_tag_tests.rs
├── compile_text_tag.rs           # 組と題を合図に直す（compile.rs の子・約 110）
└── compile_text_tag_tests.rs
.kiro/specs/text-ruby/verification/
├── wrap-time.md                  # 折り返しの時間（要件 11.8）
└── real-machine.md               # 実機の記録（要件 11.10）
```

`lib.rs` の一覧は、`PURE_SOURCES` に `spacing`・`state_ruby`・`layout_ruby`・`viewbox_ruby` の本体とテスト、`layout_ruby_seam_tests.rs`、`layout_spaced.rs`、`layout_spacing_tests.rs`、`actor_ruby.rs` の 12 本を足し、数の検査（`lib.rs:685`）を 135 → **147** にする。`SOURCES_OUTSIDE_THE_PURE_SCAN` には残りの 5 本（`viewbox_draw_spacing.rs`・`viewbox_draw_ruby.rs`・`viewbox_draw_ruby_tests.rs`・`actor_ruby_tests.rs`・`actor_spacing_tests.rs`）を足す。先に別の spec が数を変えていたら、その時点の数に 12 を足す。

### Modified Files（`crates/areka-emo-text/src/`）

| ファイル | 行数 | 変える所 |
|---|---|---|
| `state.rs` | 806 → 約 835（先約 900） | 欄 `ruby`・`pending_ruby`、合図の腕、`Text`・`Choice` の腕で組を控える |
| `state_append.rs` | 180 → 約 200 | `push_seam` に続きの組の列を渡す。`start_append` で組を切る |
| `state_reroute.rs` | 150 → 約 160 | `take_rest` で組を分けて移す |
| `state_decoration.rs` | 771 → 772 | `clear_content` で控えを消す |
| `reveal_fade.rs` | 139 → 139 | `TEXT_COMMAND` を `areka-sakura` から再公開する |
| `lookahead.rs` | 448 → 約 480 | `begins_with` に控えを足す。`has_ruby` を足す。`typeset_basis` が控えつきの計画を作り、記録の文を選ぶ |
| `typeset_plan.rs` | 210 → 約 275 | `content_plan`、組の中の「切らない」印、文節の境の移動、`group_at` |
| `layout.rs` | 648 → 約 690 | `GlyphSpace`・`PositionedGlyph` の 2 欄、`GlyphMetrics` の口 2 つ |
| `layout_scan.rs` | 538 → 約 570 | 欄 `line_end`・`gap`・`shapes`、つなぎ目の腕 |
| `layout_scan_glyph.rs` | 208 → 約 235 | 空き込みの送り幅、字の間隔、組の途中で行を送らない門 |
| `layout_scan_typeset.rs` | 116 → 約 150 | 「組」の段 |
| `layout_line_ops.rs` | 145 → 約 185 | `unit_extent` に字の間隔と空き |
| `choice.rs` | 794 → 約 800 | 帯の上限を `band_limit` で引く。箱の字の矩形に字の間隔を含める |
| `canvas.rs` | 614 → 約 618 | 2 欄の写し |
| `actor.rs` | 952 → 約 962（先約 975） | `ResolvedBalloonText` の欄 `spacing`、記録の印の欄 |
| `actor_arrange.rs` | 87 → 約 115 | 経路の選び分け、`SpacedMetrics` で包む |
| `actor_present.rs` | 932 → 約 942 | 帯へ包んだ測り手を渡す、記録の呼び出し |
| `actor_attach.rs`・`actor_box.rs`・`actor_decoration.rs` | 439・706・364 → 各 +3〜10 | 解決、警告の呼び出し、記録の印を下ろす |
| `actor_margin.rs` | 178 → 約 185 | 余白の要る条件と、警告の文「動く字とルビ」 |
| `draw_line_store.rs` | 274 → 約 305 | 鍵に字の空きの列を足した口 |
| `viewbox_diff.rs` | 204 → 約 215 | 切る矩形を受ける口 `cut_to_rect` |
| `viewbox_draw.rs` | 454 → 約 465 | 小さな TextLayout の覚えの欄と片付け |
| `viewbox_draw_render.rs` | 780 → 約 815（先約 875） | 字間の結線、`LineDraw::rubies`、ルビのはみ出し |
| `viewbox_draw_record.rs` | 609 → 約 640 | 行ごとのルビの範囲と切り抜き、ルビの描き |
| `viewbox_draw_nodes.rs`・`viewbox_fade.rs` | 326・134 → 各 +5〜10 | ルビを足す前の範囲の控えと、押し出しの判定。途中の字の絵を使い回す判定 |
| `viewbox_draw_fade.rs` | 767 → 約 785 | 途中の字の絵へのルビの描き、動く字の枠 |
| `viewbox_draw_decoration.rs` | 401 → 約 410 | `apply_font_ranges` の 1 区間の本体を関数に分ける（動きは同じ） |
| `lib.rs` | 763 → 約 850（先約込みで 965） | 宣言と一覧 |

触らない: `look.rs`（983）・`viewbox_draw_underline.rs`（966）・`viewbox_draw_glyphs.rs`（956）・`segment.rs`（756）・`actor_fade.rs`・`viewbox_draw_pose.rs`・`draw_metrics.rs`。

ほかのクレート:

- `areka-parsers`: `balloon/model.rs`（862 → 約 890・先約 910）と `balloon/parse.rs` に生の値 2 つ。`sakura/lexer.rs`（509）と `sakura/text_ends.rs`（38）に引数の字の終わり。`sakura/mod.rs` の公開。
- `areka-sakura`: `compile.rs`（922 → 約 945・先約 985）は呼び出しと `surface_follows` の腕、`break_position.rs`（155 → 約 175）、`strict.rs`（296 → 約 335）、`contract.rs`（運搬名の定数）、`lib.rs`。
- `areka-runtime`: `consumer_ledger.rs`・`consumer_ledger_test_support.rs` に 2 行ずつ、`impact_table.rs` に 1 行、`balloon_props_derive.rs` の `lines`。
- `areka`: `mcp/check_script_judge.rs`（187 → 約 200）。テストは `mcp/dump_balloon_gpu_tests.rs` に 1 本。
- 文書: `doc/compat-architecture.md` §8、`doc/impact-tiers.md`、`doc/parallel-script.md`（流れの中では働かないタグの表）、`doc/ssp-mcp/areka-tools.md`。

`compile.rs`・`lib.rs` は、先約が全部着地すると 1,000 行に近づく。後に着地して超える見込みになったら、`compile.rs` は `Tracer`、`lib.rs` は一覧のテストを子のファイルへ移してから足す。コードのコメントとテストの名前には、この spec と要件の番号を書かない。

## System Flows

### 組の合図から行まで

```mermaid
sequenceDiagram
    participant S as compile
    participant A as apply_cue
    participant L as lookahead
    participant P as content_plan
    participant Y as layout
    S->>A: 汎用の合図 text ruby
    A->>A: pending_ruby に積む
    S->>A: Text 親文字
    A->>A: 字を足し RubyMarks に組を控える
    L->>A: 空回しも同じ apply_cue を通る
    L->>P: 区間の全文と控え
    P->>Y: 単位と文節と組
    Y->>Y: 組の形を測り 字ごとに空きとルビを配る
```

### 行の分け方（計画を通す道）

```mermaid
flowchart TD
    A[文節か単位が入るか] -- 入る --> R[残りを先決めする]
    A -- 入らない --> G{組の始まりの字か}
    G -- いいえ --> C[今の 1 字ずつの決まり]
    G -- はい --> H{組は行頭からなら入るか}
    H -- 入らない --> S[今の位置から親文字を 1 字ずつ置く]
    H -- 入る --> U{英数字の並びでない単位の始まりで 行に字があるか}
    U -- はい --> N
    U -- いいえ --> F{今の位置に入るか}
    F -- 入る --> K[組を先決めして置く]
    F -- 入らず 行に字がある --> N[行を送り 組を先決めして置く]
    F -- 入らず 行が空 --> K
```

- 組と前後の字がくっついて 1 つの長すぎる単位になり、単位が組で始まるときは、今の長すぎる単位と同じに行を送ってから組を置く。ただし、組だけでも 1 行に入らないときは送らず、今の行の続きから置く（要件 4.4。手前で空白を表示しなかったときは、今と同じく行を送ってから、行頭から 1 字ずつ置く）。
- `\_l` の直後は行が空なので、入らない組もその位置に分けずに置く。このときだけ、組の途中では絶対上限の門（`layout_scan_glyph.rs:151`）を通さない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 組を足す | タグの読み手・合図・組の控え | `read_ruby`・`RubyMarks::add` | 合図から行まで |
| 1.2, 1.3 | 小文字の一致・囲み | タグの読み手 | `read_ruby`（囲みは字句が外す） | — |
| 1.4, 1.5, 1.6 | 書き間違い | タグの読み手・合図 | `RubyFault` | — |
| 1.7 | `%` を展開しない | 合図 | 引数をそのまま渡す | — |
| 1.8 | キーに依らない | 全文への接続 | 組が在れば計画を通す | — |
| 1.9 | 字の行き先 | 組の控え | `Text` の宛先（既存） | — |
| 1.10 | ほかの `\![text,…]` | タグの読み手・受け手の表 | `(text, ruby)` の行だけを足す | — |
| 2.1, 2.9, 2.10 | 大きさ・見た目・向き | 組の形・ルビの描き | 半分の `TextLook`・行と同じ書字方向の設定 | — |
| 2.2, 2.3 | 右側・上側 | ルビの描き | ルビを置く所の表 | — |
| 2.4, 2.5, 2.6, 2.7, 2.8 | 並べ方と組の長さ | 組の形 | `GroupShape` | — |
| 2.11 | 向きの切り替え | 組の形・全文への接続 | 配置のたびに測る・`FrameMemo`（既存） | — |
| 3.1 | 行送りを変えない | 組の形 | 行の丈にルビを入れない | — |
| 3.2, 3.5 | 行の間に描く・重ねて描く | ルビの描き | 行の絵の重ね合わせ（既存） | — |
| 3.3 | 領域の外のルビ | ルビの範囲・ルビの描き | `needs_margin`・`ruby_reach` | 3 段の切り抜き |
| 3.4 | 狭いときの記録 | 狭い行の記録 | `note_tight_ruby` | — |
| 4.1, 4.2 | 組を分けない・送る | 計画・行の分け方 | `group_at`・`unit_extent` | 行の分け方 |
| 4.3, 4.8 | 切れ目の分類・ぶら下げない | 計画 | `collect_run`・`Unit::hang` | — |
| 4.4, 4.5 | 1 行に入らない組 | 行の分け方 | 「組」の段 | 行の分け方 |
| 4.6 | 文節の境 | 計画 | `phrase_starts` | — |
| 4.7 | 縦中横 | 着地の順 | 塊を 1 字と数える | — |
| 5.1, 5.2, 5.3 | 同じ時刻・不透明度・動き | 組の形・ルビの描き | `PositionedGlyph::ruby` | — |
| 5.4 | 時刻と字数 | 合図 | `text_playback_duration`（既存） | — |
| 5.5, 5.6 | 最初から最終の位置 | 全文への接続・組の形 | `typeset_basis` | — |
| 5.7, 5.8 | 途中で切る・動かさない | 組の控え | `RubyGroup::cut`・`tails` | つなぎ目の表 |
| 5.9, 5.10 | 足した字の位置 | 行の分け方 | つなぎ目の腕 | つなぎ目の表 |
| 5.11 | パラレルの `\s` | 組の控え | `RubyMarks::split_off` | — |
| 6.1, 6.8 | 範囲と題 | 合図・組の控え | `extend_open_anchor`・`annotate_lines`（既存） | — |
| 6.2 | `\q` の題 | タグの読み手・合図 | `read_title`・運搬名 `\q` | — |
| 6.3 | 帯と押せる範囲 | 組の形・帯 | `advance` が空きを含む | — |
| 6.4 | ホバーの色 | ルビの描き | ホバーしていないときの色の筆 | — |
| 6.5 | 線 | 字間 | 行の TextLayout の線 | — |
| 6.6 | スクロール | ルビの範囲 | `ruby_reach` | 3 段の切り抜き |
| 6.7 | `dump_balloon` | ルビの描き | 同じ描き手（既存） | — |
| 6.9 | バックログ | 合図・着地の順 | `Text`・`Choice.text` は親文字だけ | — |
| 6.10 | 中断位置 | 中断位置 | `glyphs_of`・`bracket_arg_char_ends` | — |
| 7.1, 7.2, 7.3, 7.4 | 値と行送りの式 | 間隔の値 | `LineHeight::pitch` | — |
| 7.5, 7.6, 7.7 | 使う所・変えない所 | 測り手の包み | `SpacedMetrics::line_pitch` | — |
| 7.8, 7.9 | 帯の高さ | 帯 | `band_limit` | — |
| 7.10 | `lines` | プロパティ | `derive_face_props` | — |
| 8.1, 8.2 | 値と既定 | 間隔の値 | `LetterSpacing::gap` | — |
| 8.3, 8.4, 8.5, 8.6 | 間隔の足し方 | 字の間隔の配置 | `Scan::gap`・`gap_after` | — |
| 8.7 | 縦中横の塊 | 着地の順 | 塊を 1 字と数える | — |
| 8.8 | 親文字の間 | 組の形 | `GroupShape` | — |
| 8.9 | 帯・当たり・線 | 帯・字間 | `glyph_cells`・字間の式 | — |
| 8.10 | つなぎ目 | 字の間隔の配置 | `Scan::gap` はつなぎ目を越える | — |
| 8.11 | 時刻を変えない | 字の間隔の配置 | `RevealSchedule` を触らない | — |
| 8.12 | `char_width` | プロパティ | 変えない | — |
| 9.1, 9.2 | 読む場所と独立 | キーの転記・間隔の値 | `with_line_height_raw`・`ResolvedBalloonText::spacing` | — |
| 9.3, 9.4, 9.5 | 読み方と警告 | 間隔の値 | `note_spacing_declarations` | — |
| 9.6 | 表示中の変更 | 全文への接続 | `FrameMemo` の入力の比べ（既存） | — |
| 10.1, 10.4 | 受け手の表 | 検査 | `CANONICAL_ROWS` | — |
| 10.2, 10.3 | 引数の診断 | 検査 | `ruby_points` | — |
| 11.1, 11.2 | 既定と既存のテスト | 全文への接続・字間 | 変えない引数の一覧 | — |
| 11.3, 11.4, 11.5, 11.6 | テスト | Testing Strategy | `FixedMetrics`・`assert_real_font_present`（既存） | — |
| 11.7, 11.8, 11.9, 11.10 | 同梱・時間・§8・実機 | Out of Boundary・§8 に書くこと・Testing Strategy | `verification/` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| タグの読み手 `text_tag.rs` | `areka-sakura` | 引数と題を 1 か所で読む | 1.2〜1.7, 1.10, 6.2 | `parse_noted`（P0） | Service |
| 合図 `compile_text_tag.rs` | `areka-sakura` | 組と題を合図に直す | 1.1, 1.4〜1.7, 5.4, 6.2, 6.8, 6.9 | タグの読み手（P0） | Event |
| 中断位置 `break_position.rs` | `areka-sakura` | 親文字の途中の位置を答える | 6.10 | 字句の走査（P0） | Service |
| 検査 | `areka-sakura`・`areka-runtime`・`areka` | 受け手の表と引数の診断 | 10.1〜10.4 | タグの読み手（P0） | Service |
| キーの転記 | `areka-parsers` | 2 つの生の値 | 9.1 | — | State |
| 間隔の値 `spacing.rs`・`layout_spaced.rs` | 純粋層 | 値の型・解決・警告・測り手の包み | 7.1〜7.10, 8.1〜8.6, 9.2〜9.5 | キーの転記（P0） | Service |
| 組の控え `state_ruby.rs` | 純粋層 | 組の範囲を字とそろえて持つ | 1.1, 1.9, 5.7, 5.8, 5.11 | `state.rs`（P0） | State |
| 計画 `typeset_plan.rs` | 純粋層 | 組を割らない単位と文節を作る | 4.1, 4.3, 4.6, 4.8 | 組の控え（P0） | Service |
| 組の形 `layout_ruby.rs` | 純粋層 | 字ごとの空きとルビの位置 | 2.1, 2.4〜2.8, 5.1〜5.3, 8.8 | `GlyphMetrics`（P0） | Service |
| 字の間隔と行の分け方 | 純粋層 | 走査の変更 | 4.2, 4.4, 4.5, 5.5, 5.9, 5.10, 8.3〜8.10 | 計画・組の形（P0） | State |
| 全文への接続 | 結線層 | 経路を選び、全文で計画する | 1.8, 2.11, 5.5, 5.6, 9.6, 11.1 | 先読み（P0） | Service |
| 帯とプロパティ | 純粋層・`areka-runtime` | 帯の上限・箱の当たり・`lines` | 6.3, 7.8〜7.10, 8.9, 8.12 | 包み（P0） | Service |
| 字間 `viewbox_draw_spacing.rs` | COM 層 | 行の字を配置の位置へ合わせる | 6.5, 8.9 | `SetCharacterSpacing`（P0） | Service |
| ルビの描き `viewbox_draw_ruby.rs` | COM 層 | 小さな TextLayout を重ねる | 2.1〜2.3, 2.9, 2.10, 3.2, 3.3, 3.5, 5.1〜5.3, 6.4, 6.7 | `create_line_layout`（P0） | Service |
| ルビの範囲 `viewbox_ruby.rs`・`actor_margin.rs` | 純粋層・結線層 | 領域の外のルビと隠れた行 | 3.3, 6.6 | 行の範囲（P0） | Service |
| 狭い行の記録 `actor_ruby.rs` | 結線層 | 1 回だけ知らせる | 3.4 | 配置の結果（P0） | State |

### 台本の読みと合図（`areka-sakura`）

#### タグの読み手

```rust
// text_tag.rs
pub const TEXT_COMMAND: &str = "text";
pub const RUBY_ARG: &str = "ruby";
pub struct RubyTag<'a, S> {
    pub base: Option<&'a str>,   // 無い・空・空白（半角・全角）だけなら None
    pub ruby: Option<&'a str>,   // 同上
    pub extra: &'a [S],          // ルビの後ろの使わない引数
}
/// 名前が `text` で第 1 引数が `ruby` のときだけ Some（小文字の完全一致）。
pub fn read_ruby<'a, S: AsRef<str>>(name: &str, raw_args: &'a [S]) -> Option<RubyTag<'a, S>>;

pub enum RubyFault { NoBase, NoRuby, Extra }
impl<S> RubyTag<'_, S> { pub fn fault(&self) -> Option<RubyFault>; }   // 先に当たった 1 つだけ

pub struct TitleRuby { pub start: usize, pub len: usize, pub ruby: String }   // text の書記素の番号
pub struct Title {
    pub text: String,                        // 組を親文字に替えた題
    pub groups: Vec<TitleRuby>,
    pub faults: Vec<(RubyFault, String)>,    // 書かれた綴りつき
}
pub fn read_title(disp: &str) -> Title;
```

- `read_title` は、題の中の `\![text,ruby` を左から探し、見つけた位置から `parse_noted` に読ませて、最初の命令が閉じた `read_ruby` の形なら組として取り出す。角括弧の読み方を写さないので、囲みと `\]` の決まりが本文と同じになる。
- 閉じていない綴りとほかのタグの綴りは、字のまま残す。この綴りを含まない題は写しを 1 つ作るだけで返す。
- 親文字の無い組だけの題は、`Title::text` が空になる。`Choice` はそのまま出し、文字の層は今の空の題と同じに、字の無い範囲を記録して警告を残す（決め 16）。運搬名 `\q` の合図は出さない。
- 題は `"…"` で囲む必要がある。親文字に `,` が在るときは、中の `"` を二重にする（`\q["\![text,ruby,""1,000"",せん]",ID]`）。
- `TEXT_COMMAND` は `reveal_fade.rs:9` から移し、元の場所から再公開する。

#### 合図

| 命令 | 合図の並び | 時刻 |
|---|---|---|
| `\![text,ruby,永久,とわ]` | 汎用の合図 `text` `[ruby, 永久, とわ]`（今と同じ）→ `Text("永久")` | 後ろの字を `text_playback_duration("永久")` だけ進める |
| 親文字が無い | 汎用の合図だけ | 進めない |
| ルビが無い | 汎用の合図 → `Text(親文字)`。文字の層は組を作らない | 同上 |
| `\q["\![text,ruby,命,ひととき]へ",ID]` | 運搬名 `\q` `[0, 1, ひととき]` → `Choice { text: "命へ" }` | 進めない |

- 運搬名 `\q` の引数は、始まりの書記素の番号・親文字の書記素の数・ルビの 3 つで、組 1 つに 1 つ出す。名前が `\` で始まる `\!` は台本から書けないので（`doc/compat-architecture.md` の「名前が `\` か `areka.` で始まる `\!`」の行）、作者の台本とは混ざらない。名前は `contract.rs` の定数 `CHOICE_RUBY_CARRIER` に置く。段の表は頭の `\` を外して `\q` の行を引く（`impact_table.rs` の `impact_of_command`）。
- 警告は `compile` の段だけで出す。イベントは `ruby_base_missing`・`ruby_text_missing`・`ruby_extra_ignored` で、欄 `tag` に書かれた引数の列（題では綴り）、最後の 1 つは欄 `extra` に使わない引数を入れる。`check_script` は `compile` を呼ばないので、検査で警告は出ない。
- 親文字の在る組は、`surface_follows` で「時間を使う命令」に入れる。
- パラレルの流れの中の組は、今の `read_in_flow`（`parallel.rs`）が読み捨てる。変更は要らない。

#### 中断位置

- `compile.rs:622` の `items` を、親文字の在る組では「`before` ＋ 出した合図の数」にする。ほかの命令は今の式のままにする。区切りを伴う命令は 1 つと数える今の決まりに頼っているためである。

| `永久`（始まり 0 ms）を読む時 | 済んだ項目 | 答え |
|---|---|---|
| 汎用の合図と `Text` が届いた直後（0 ms） | `before + 2` | 「永」の綴りの終わり |
| 50 ms | `before + 2` | タグの終わり |

- `glyphs_of` は、組では親文字の書記素の数、`Choice` では `read_title(disp).text` の書記素の数を返す。
- 親文字の途中では、綴りの中の字の終わりを `bracket_arg_char_ends(綴り, 2)` で引く。最後の字まで達していれば `span.end` を返す。題の字は一度に現れるので、今と同じに `span.end` になる。

```rust
// areka-parsers sakura/text_ends.rs
/// 角括弧のタグの綴りを読み直し、`arg` 番目の引数の字（スカラー値）ごとの綴りの終わりを返す。
pub fn bracket_arg_char_ends(spelling: &str, arg: usize) -> Vec<usize>;
```

`arg` は角括弧の中の 0 からの番号である（`text` が 0、`ruby` が 1、親文字が 2）。`lexer.rs` の `scan_bracket_args` に「字を 1 つ足した」ことを知らせる閉包の口を足し、字句の走査はそれを捨て、この関数だけが記録する。区切りの決まりを 2 か所に書かないためである。

#### 検査

- 受け手の表に `("text", Some("ruby"), TextLayer)` と `(CHOICE_RUBY_CARRIER, None, TextLayer)` の 2 行とそれぞれの見本、段の表に「文字」の `text,ruby` を「低」で足す。
- `strict.rs` に、`RubyFault` から検出点を引く `ruby_points(name, args)` と `title_points(disp)` を置き、`compile` の `Tracer` と `check_script_judge.rs` の両方が呼ぶ。題の誤りの範囲は `\q` のタグ全体になる。

| 誤り | 検出点（`check-script-arg-checks` と同じ名前） | 文面の定数 |
|---|---|---|
| `NoBase` | `ArgumentsRefused` | `MSG_REFUSED` |
| `NoRuby` | `ArgumentsDefaulted` | `MSG_DEFAULTED`（既存） |
| `Extra` | `ArgumentsPartlyIgnored` | `MSG_PARTLY_IGNORED` |

### 2 つのキー（`spacing.rs`・`layout_spaced.rs`・`areka-parsers`）

```rust
// BalloonModel
fn with_line_height_raw(self, raw: Option<String>) -> Self;     fn line_height_raw(&self) -> Option<&str>;
fn with_letter_spacing_raw(self, raw: Option<String>) -> Self;  fn letter_spacing_raw(&self) -> Option<&str>;

// spacing.rs
pub enum LineHeight { Normal /* 既定 */, Ratio(f32), Px(f32) }        // Copy + PartialEq
impl LineHeight { pub fn pitch(self, normal: f32, font_height: f32) -> f32; }
pub enum LetterSpacing { Normal /* 既定 */, Em(f32), Px(f32) }
impl LetterSpacing { pub fn gap(self, font_height: f32) -> f32; }     // Normal は 0
pub struct TextSpacing { pub line_height: LineHeight, pub letter: LetterSpacing }
impl TextSpacing { pub fn resolve(model: &BalloonModel) -> TextSpacing; }   // 記録しない
pub(crate) struct SpacingDecl { /* 2 つの生の値 */ }
pub(crate) fn note_spacing_declarations(model: &BalloonModel, previous: Option<&SpacingDecl>);
```

- 数は、`+` `-` `.` と半角の数字だけでできていて、`f32` として読めて有限のものに限る。`1e3`・`inf`・全角の数字は読めない値になる。
- `line_height` は `normal`・0 より大きい数・0 より大きい数＋`px`、`letter_spacing` は `normal`・数＋`em`・数＋`px`・値が 0 の数を受ける。
- `resolve` は読めない値を `Normal` にするだけで、警告は `note_spacing_declarations` が書く。形と呼ぶ所は `note_typesetting_declarations` と同じで、`remember_inputs`（`actor_attach.rs:264`）と `set_box_layout`（`actor_box.rs:49`）の 2 か所である。前の宣言は `Declarations`（`actor_attach.rs:55`）の組に 3 つ目として足す。
- 優先順は `parse.rs` の 2 層の合わせに任せる。箱も同じ `parse` を通るので、`balloon.*`ブレスの変更は要らない。
- `ResolvedBalloonText` に欄 `spacing: TextSpacing` を足す。`PartialEq` で比べられるので、値が変わると登録し直しと配置の覚え（`FrameMemo`）が外れ、並べ直す。

#### 測り手の包み

```rust
// layout.rs の GlyphMetrics（既定の中身つき。既存の実装とテストの測り手は変えない）
/// 大きさ `font_height` の字の後ろに足す間隔。既定は 0。
fn letter_gap(&self, _font_height: f32) -> f32 { 0.0 }
/// 強調の帯の丈の上限。既定は行送り。
fn band_limit(&self, font_height: f32) -> f32 { self.line_pitch(font_height) }

// layout_spaced.rs
pub(crate) struct SpacedMetrics<'a> { base: &'a dyn GlyphMetrics, spacing: TextSpacing }
```

`SpacedMetrics` は次の 3 つだけを自分で答え、ほかは全部 `base` へ渡す。

| 関数 | 答え | `48px` と 28px の字 | `1.9` と 27px の字 |
|---|---|---|---|
| `line_pitch(h)` | `line_height.pitch(base.line_pitch(h), h)` | 48 | 51.3 |
| `band_limit(h)` | 既定の行送りと上の値の小さい方 | 30（書かないときと同じ） | 29 |
| `letter_gap(h)` | `letter.gap(h)` | — | — |

- 配置の `line_pitch_of` を読む所（自動の折り返し・`\n`・`\_l` の下見・`lh` の係数）は、1 行も変えずに新しい行送りになる。`lh` は今と同じくバルーンの既定の大きさを渡すので、要件 7.3 の後半を満たす。
- `line_bands`（`choice.rs:215`）は、横書きの上限を `line_pitch` でなく `band_limit` で引く。`highlight_band_extent` の下限は字の大きさのままなので、行送りが狭いときも帯は字より低くならない（要件 7.9）。縦書きの帯は字の大きさだけで決まり、変わらない。
- 包みを作るのは `arrange_lines` の中と、`present_actor` が `choice_ranges` を呼ぶ所の 2 か所である。呼び出しの間だけ生きるので、描き手を捨てずに値が替わっても古い値が残らない。
- `derive_face_props` は `lines` を `text.spacing.line_height.pitch(config.line_pitch(h), h)` で数える。`char_width` は送り幅だけを測るので変わらない。

### 組の控え（`state_ruby.rs`）

```rust
/// 番号の範囲は、今ある字の通し番号。
pub(crate) struct RubyGroup {
    pub start: usize,
    pub kept: usize,                         // 残っている親文字の数（1 以上）
    pub cut: Vec<(Arc<str>, StyleId)>,       // 切られた親文字（切られていなければ空）
    pub ruby: Arc<[Arc<str>]>,               // 元の組のルビの全部
}
/// つなぎ目の残り（`Seam.tail`）の中の、まだ届いていなかった組。
pub(crate) struct TailRuby { pub at: Range<usize> /* tail の添字 */, pub ruby: Arc<[Arc<str>]> }

#[derive(Clone, Debug, Default, PartialEq, Eq)]   // TypesetPlan が Eq なので、RubyGroup・TailRuby にも Eq を付ける
pub(crate) struct RubyMarks {
    groups: Vec<RubyGroup>,                  // start の昇順・重ならない
    tails: BTreeMap<usize, Vec<TailRuby>>,   // つなぎ目の手前の字の数 → その tail の組
}
pub(crate) struct PendingRuby { start: usize, len: usize, ruby: Arc<[Arc<str>]> }   // 次の字の列の中の番号
```

`ActorTextState` に欄 `ruby: RubyMarks`、`TextLayerState` に欄 `pending_ruby: Vec<PendingRuby>` を足す。

- **控える**: 汎用の合図 `text` と運搬名 `\q` の合図を `read_ruby` などで読み、`pending_ruby` に積む。`apply_cue` は始めに `pending_ruby` を取り出し、来た合図が `Text`・`Choice` なら足した字の番号へ直して `groups` に入れ、`\q` の合図なら後ろへ積み足し、ほかの合図なら捨てる。途切れた台本の組が次の台詞に付かない。
- **表示するルビ**: どのルビを出すかは控えに持たない。`kept` と受け持ちから決まるので、切るときに食い違わない。受け持ちは「`i × (kept + cut の数) ÷ ルビの数`」で、いつも元の組の数で割る。

控えを字とそろえる所は次の 5 つで、ほかには無い。

| 所 | すること |
|---|---|
| `clear_content`（`state_decoration.rs:358`） | 空にする。`\c` と台詞の頭の両方が通る |
| `start_append`（`state_append.rs:87`） | 残す数 `keep` より後ろの組を捨てる。`keep` をまたぐ組は `kept` を縮め、切った字を `cut` の頭へ移す。`tails` は鍵が `keep` 以下の物だけを残す |
| `push_seam`（同 `:107`・3 つの呼び手） | `tail` と同じ字の列を同じ順にたどり、その中で**始まる**組を `tails` に入れる。古いつなぎ目に当たったら、その `tails` もつなぐ。始まりが `tail` の前に在る組は `cut` が持つので入れない |
| `take_rest`（`state_reroute.rs:58`） | `keep` より後ろの組を、番号をずらして移す。またぐ組は 2 つに分け、移した側の `cut` は空にする。移した範囲のつなぎ目は今と同じく捨てるので、その `tails` も捨てる |
| `begins_with`（`lookahead.rs:124`） | 届いた `groups` が全文の先頭と同じで、届いた `tails` が全文にも同じ中身で在ることを足す |

- 空回し（`rehearsal_copy`）は同じ `apply_cue` を通るので、全文にも同じ控えができる。組は 1 つの合図で全部届くので、届いた側だけに組の一部が在ることは無い。
- **パラレルの `\s`**（要件 5.11）: 元の場所は `\C` と同じに切る。新しい場所へは、移った親文字と、それが受け持つルビだけを新しい組として置き、受け持ちを数え直す。受け持つルビが無ければ組にしない。続きの場所のつなぎ目は、今の `pin_arrived_runs` が前の全文から置く。

#### `\C` のつなぎ目（`TextItem::Seam`）が組を切る形

`Seam` は今と同じく字と字の間に入り、`tail` には残りの親文字が普通の字として入る。組の途中に入ったとき、控えの側が次を保つ。

1. **組は `Seam` で終わる**。足した字は組に入らず、新しい単位で始まる。
2. **残った親文字の空きと受け持ちは、元の組から計算する**。`cut` が切った字を持つので、元の組の長さが測れる。
3. **単位・文節の長さは、`tail` をつないだ元の長さで測る**。`tail` の頭の `cut` の分は組の空きつきで、`tail` の中で始まる組は `tails` を見て組の長さで足す。
4. **受け持ちの親文字が残っていないルビは出さない**。
5. **足した字は、残った最後の親文字の終わりと、残ったルビの終わりの遠い方の後ろから置く**。組が全部残ったときは、今と同じく組の終わりの後ろから置く。足した字が行に入らないか行頭に置けないときは、`text-typesetting` の要件 8.4・8.5 に従い、残った字を動かさずにつなぎ目で行を分ける。続けて書いたときと行が変わることがあり、全数検査の期待もこれに合わせる。

幅は全角を 1 とし、`[ ]` は親文字の位置と長さ、`{ }` はその字の始まりから測ったルビの位置である。

| 前の台詞と切る時 | 残る字 | 足した字「う」の始まり |
|---|---|---|
| `永久`＋`えいきゅうにし`（組の長さ 3.5）の「永」 | `[0, 1.75]{0, 0.5, 1, 1.5}` | 2（ルビの終わり。親文字の終わりは 1.75） |
| `永久`＋`とわに`（組の長さ 2）の「永」 | `[0, 1]{0.083, 0.75}` | 1.25 |
| 同じ・`letter_spacing,0.1em`（組の長さ 2.1） | `[0, 1]{0.1, 0.8}` | 1.4（1.3 ＋ 間隔 0.1） |
| `永久` が全部残る | 切る前と同じ | 組の終わり |

- 使い捨ての Python のモデル（禁則は小さい表・台詞 40,000 本・切り方 216,029 通り）で、残った字とルビの行・位置が変わった例、1 行に入る組が割れた例、行頭でない字が上限を超えた例は 0 件だった。`cut` を持たない形では 95,918 件、`tails` を持たない形では 493 件で字が動いた。空白を消す場合・文節・`\_l` は入っていないので、同じ確かめを Rust のテストに移す。

### 計画（`typeset_plan.rs`）

```rust
pub fn typeset_plan(items: &[TextItem], rule: TypesetRule) -> TypesetPlan;            // 今のまま（組なし）
pub(crate) fn content_plan(content: &ActorTextState, rule: TypesetRule) -> TypesetPlan;  // 控えつき
impl TypesetPlan {
    pub(crate) ruby: RubyMarks;                                  // 欄（組の無い計画では空）
    pub(crate) fn group_at(&self, serial: usize) -> Option<Unit>;    // serial で始まる組
    pub(crate) fn in_group(&self, serial: usize) -> bool;
}
```

- `collect_run` は、組の中の字の間に「切らない」印を付ける。`anywhere` でも同じにする。組の始まりと終わりの切れ目は、両端の親文字の `CharTraits` をそのまま使う。
- 親文字の中の半角の空白は、全角の空白と同じ普通の字として分類する。切れ目の空白として消えたり、単位の長さから外れたりしない。
- 単位の最後の字が組の字なら `hang` を立てない。組の直後の句読点は組の外なので、今の決まりでぶら下がる。
- 文節の境（`run_starts` の答え）が組の中に落ちたら、組の直後へ移す。ひと続きの終わりに当たれば捨てる。その後で、今の境の移動を当てる。
- 鍵 `TypesetRule` は変えない。行送りと字の間隔は計画に効かない。

`text-typesetting` の「後の spec が使う口」への答え:

| 決めること | 答え |
|---|---|
| ひと続きを終わらせるか | 終わらせない。親文字は普通の `Glyph` である |
| 前後の分類 | 前は始めの親文字、後ろは終わりの親文字の分類 |
| 中で切ってよいか | 切らない。`collect_run` で印を付ける。1 行に入らない組だけ、配置の「組」の段が 1 字ずつ置く |
| `tail` に何を残すか | 字と装飾の番号のまま。組は `RubyMarks` の `cut` と `tails` が持つ |
| 幅の測り方 | `unit_extent` と配置が、同じ `GroupShape` の空き込みの送り幅と同じ `gap_after` を、同じ順で足す |

`balloon-inline-image` の「後の spec が従う決まり」3 への答えは「種類を足さない」である。親文字は 1 項目 1 序数のままで、同 6（序数を 2 つ以上取る項目）には当たらない。

### 組の形（`layout_ruby.rs`）

```rust
// layout.rs
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GlyphSpace {
    pub lead: f32,    // 字の手前の空き（advance に含む）
    pub trail: f32,   // 字の後ろの空き（advance に含む）
    pub gap: f32,     // 同じ行の次の字の始まり −（この字の始まり ＋ advance）。次の字が無いか、何も足していなければちょうど 0
}
pub struct RubyChar { pub text: Arc<str>, pub offset: f32 /* 親文字の inline_pos から */, pub advance: f32 }
pub struct PositionedGlyph { /* 既存の欄 */ pub space: GlyphSpace, pub ruby: Option<Arc<[RubyChar]>> }

// layout_ruby.rs
pub(super) struct GroupShape { /* 字ごとの (lead, trail, advance) と、受け持ちごとの RubyChar の列 */ }
pub(super) struct RubyShapes { /* 組と、tail の中の組の GroupShape */ }
impl RubyShapes {
    pub(super) fn measure(items: &[TextItem], marks: &RubyMarks, /* 字の測りの引数 */) -> RubyShapes;
}
```

組 1 つの計算は次のとおりである。`S` は親文字を並べた長さ、`R` はルビを並べた長さ、`W` は組が行の中で取る長さとする。

1. 親文字の幅は今の `glyph_style_advance`、ルビの幅は同じ見た目の大きさを半分にした `TextLook` で `advance_styled` に聞く。
2. `S` ＝ 親文字の幅の和 ＋ 字の間の `gap_after`、`R` ＝ ルビの幅の和、`W` ＝ `max(S, R)`。
3. 並びを「広げる単位」に分ける。半角の英数字と記号（U+0021〜U+007E）の続きと、その間に挟まれた半角の空白は 1 つの単位、ほかは 1 字が 1 単位である。
4. 短い方の単位の数を `n` とし、`g ＝ (W − 短い方の長さ) ÷ n` を求め、各単位の両側に `g ÷ 2` ずつ空ける。字の間は `g`、両端はその半分になる。
5. 親文字の `advance` は「空き ＋ 字の幅 ＋ 空き」とする。続く親文字の `advance` は隙間なくつながるので、帯・押せる範囲・動きの中心は今の式のままで組の長さに合う。
6. ルビの各字を、受け持ちの親文字の始まりからの差 `offset` に直す。

| 例（幅は全角を 1） | `W` | 親文字の始まりと長さ | ルビの位置（組の頭から） |
|---|---|---|---|
| `命`＋`ひととき` | 2 | 命 `0〜2`（空き 0.5 ずつ） | 0, 0.5, 1, 1.5 |
| `永久`＋`とわ` | 2 | 永 `0〜1`・久 `1〜2`（空き無し） | 0.25, 1.25 |
| `永久`＋`えいきゅうにし` | 3.5 | 永 `0〜1.75`・久 `1.75〜3.5` | 0, 0.5, 1, … 3 |
| `ABC`＋`えーびーしー` | 3 | A の前と C の後ろに 0.75 ずつ | 0, 0.5, … 2.5 |

- `R <= S` の組では空きが全部 0 になり、親文字はタグなしと同じ幅で並ぶ（要件 2.7）。
- 形は字の番号ごとの答えで、行や `\C` で切れても変えない。1 行に入らない組を 1 字ずつ置くときも、同じ空き込みの幅で置き、ルビは受け持ちの親文字に付いていく。このとき行の端の字のルビは、ルビ 1 字分に満たない長さだけ、字の終わりより先へ出ることがある。
- 測るのは配置 1 回につき組ごとに 1 回で、幅は計測器の控えから引く。

### 字の間隔と行の分け方（`layout_scan*.rs`・`layout_line_ops.rs`）

`Scan` に 3 つの欄を足す。

| 欄 | 意味 |
|---|---|
| `line_end` | 今の行で最後に置いた字の終わり。行を閉じるときの行の終わりに使う |
| `gap` | 次の字が同じ行に続くときに空ける長さ |
| `shapes` | 組の形（組の無い計画では空） |

- 字を置いたら `line_end ＝ 位置 ＋ advance` とし、`gap ＝ gap_after(大きさ, 字の幅)` を求め、`gap` が 0 でなければ `inline_pos ＝ line_end ＋ gap`、0 なら `inline_pos ＝ line_end` とする。間隔が 0 のときは足し算をしないので、今の出力とビットまで同じになる。
- `gap_after(h, w)` は `max(letter_gap(h), −w)` である。`w` は組の空きを含まない字の幅で、組の形の計算も同じ関数を使う。負の間隔で字が後戻りしない（要件 8.5）。
- 次の字を同じ行に置いたときだけ、手前の字の `space.gap` に `gap` を書く。行末の字の `gap` は 0 のままで、行頭の字の前には何も足さない。
- 折り返しの判定は今の式のまま `inline_pos ＋ advance` を比べる。`inline_pos` は間隔を足した位置なので、後ろの間隔は数に入らない（要件 8.4）。ぶら下げの判定に使う `before_last` だけは `line_end` にする。
- `unit_extent` は、最初の字の手前の位置を `start` と別の引数で受け、1 字だけの単位の `before_last` に使う。今の行の続きから測るときは `line_end`、行頭から測るときと行が空のときは `start` と同じ値を渡す。句読点だけの単位も、間隔のせいでぶら下げを断られない。
- `unit_extent` は、字と字の間に同じ `gap_after` を同じ順で足し、組の字は `shapes` の送り幅で足す。`segment_advance_sum` は組を渡さずに同じ関数を通るので、文節の折り返しにも字の間隔が効く。
- `\_l` の `@` の基点と、`\_l` が行内の位置を指定しないときの次の字の位置は、行に字が在れば `line_end` とする。切れた組のつなぎ目の直後だけは、残ったルビの終わりとする（要件 5.10）。どちらも字の間隔を挟まない（`\_l` は行を閉じるため）。
- `Seam` の腕は、手前の字が切れた組の字で、残ったルビの終わりが `line_end` より遠ければ、その差と `max(gap, 0)` の和を新しい `gap` とし、`inline_pos ＝ line_end ＋ gap` とする。負の間隔は、ルビが字の終わりより先へ出ているつなぎ目では当てない（足した字がルビに重なるため。要件 5.10）。`line_end` は動かさない。正の `gap` は残るので、つなぎ目にも字の間隔が入る（要件 8.10）。新しい `gap` は次の字を置いたときに手前の字の `space.gap` へ入るので、字間（`apply_spacing`）が同じ位置に描く。配置だけを動かすと、描いた字がルビに重なる。
- 表示しない空白（`push_unshown`）は `line_end` の位置に幅 0 で置き、`line_end` と `gap` を変えず、手前の字の `space.gap` にも書かない。帯・押せる範囲・下線は空白の手前で終わる。

### 全文への接続（`actor_arrange.rs`・`lookahead.rs`）

```rust
impl TalkLookahead {
    /// 場所の今の区間の全文の控えが空でないか（全文が無いか、届いた内容と食い違えば偽）。
    pub(crate) fn has_ruby(&self, place: &PlaceKey, arrived: &ActorTextState) -> bool;
}
```

- `arrange_lines` は、`typesetting` が既定でも、`has_ruby` が真か、届いた字の控えが空でなければ（同じ `RubyMarks::is_empty` で見る）、`TypesetRule { wrap, typesetting }` で `Typeset` の道を通す。どちらでもなければ今の場合分けのままにする。`\C` が組の直前で切ると、組は `tails` にだけ残る。`groups` だけを見ると今の道に落ち、`tail` をルビの無い幅で測るので、残った字が前の行へ戻ることがある。
- `has_ruby` は `has_motion` と同じく、先に控えが空かを見てから届いた内容と比べる。組の無い台詞に手間が増えない。
- `anywhere` の `Typeset` が今の 2 つの計画と同じ行になることは、`text-typesetting` がモデルで差 0 と確かめている。`layout_ruby_tests` で、組の無い行が今の計画と同じになることを確かめる。
- `typeset_basis` は `content_plan` で計画を作る。全文が使えないときの記録は今と同じ 1 件で、`typesetting` が既定のときだけ文を「ルビの組の折り返しで区間の全文を使えない」にする。全文が無いときは届いた字で計画する。組は 1 つの合図で全部届くので、形は変わらない。
- 配置の覚えの鍵（`FrameKey`）には何も足さない。組は必ず親文字と一緒に増え、減るときは消した回数か切った回数が進む。

### 帯とプロパティ

- 帯と押せる範囲は `annotate_lines`（`choice.rs:67`）が「始めの字の位置〜終わりの字の終わり」で作るので、字の間隔の所で途切れず、組の空きを含む。
- 箱の当たり `glyph_cells`（`choice.rs:431`）は字ごとの矩形なので、行の向きの終わりを `advance ＋ max(gap, 0)` にして、字の間も受ける。
- `line_bands` と `lines` は「測り手の包み」に書いた。

### 字間（`viewbox_draw_spacing.rs`）

```rust
/// 空きか間隔のある字だけの (字の番号, 空きのビット)。どの字にも無ければ空。
pub(super) fn space_key(glyphs: &[PositionedGlyph]) -> Vec<(u32, [u32; 3])>;
/// フォントの範囲指定の後に 1 度だけ呼ぶ。
pub(super) fn apply_spacing(layout: &IDWriteTextLayout, glyphs: &[PositionedGlyph]) -> Result<(), TextLayerError>;
```

- 行に空きか間隔のある字が 1 つでも在れば、行の全部の字について、手前側の字間を `lead`、後ろ側を「`advance ＋ gap − lead −` DirectWrite の字の幅」にする。行の中の字の位置が、カーニングの分も含めて配置の位置と一致する。
- 1 つの表示の字が DirectWrite の複数のまとまりに分かれるとき（部品の絵文字など）は、手前側を最初、後ろ側を最後のまとまりにだけ付ける。
- `LineLayoutStore` に、字の空きの列を鍵に加えた口 `line_layout_spaced` を足し、今の `line_layout_with_strokes` は空の列を渡して委ねる。`letter_spacing` だけ、またはルビだけが変わった行を、古い間隔のまま使い回さない。
- 列が空の行は今の短い道（`line_layout`）を通る。列のある行は、装飾が無くても通さない。
- 下線は字間を付けた後に集めるので、組の長さの全部に 1 本で引かれる。下線の終わりの字の後ろに間隔（切れた組の後ろでは、ルビの終わりまでの空きを含む）が在れば、線はその間隔の分だけ伸びる。CSS の `letter-spacing` と同じ見え方である。

### ルビの描き（`viewbox_draw_ruby.rs`）

```rust
pub(super) struct RubyGlyph { layout: IDWriteTextLayout, baseline: f32, overhang: LineOverhang }
pub(super) struct RubyPaint { glyph: u32 /* 行の中の受け持ちの字 */, origin: Vector2, layout: IDWriteTextLayout, brush: D2D1SolidColorBrush }
```

**小さな TextLayout**: ルビ 1 字ごとに `create_line_layout`（`draw.rs:446`）で行と同じ書字方向に作り、箱の寸を字の大きさの半分 `r` にする。見た目は、親文字の `TextLook` の大きさを半分にし、下線と打ち消し線を外した物を `apply_font_ranges` の 1 区間分の処理で焼く。書体・太さ・斜体・フォントファイルは行と同じ決まりで選ばれる。縦書きの向きは `mixed` のままになる。覚えは「ルビの字・装飾の番号」を鍵に描き手ごとに持ち、書式の変更・消去・台詞の終わりで捨てる。

**置く所**: `P` は親文字の行の中の位置、`s` は親文字の大きさ、`r ＝ s ÷ 2`、`T` は列の幅、`L` は行の TextLayout の基線、`l` は小さな TextLayout の基線とする。行の左上を原点とする。

| 書字方向 | 小さな TextLayout の左上 | 意味 |
|---|---|---|
| 縦書き 2 つ | `( T/2 + s/2,  P + offset )` | 列の真ん中に在る字の枠の右の辺に接する |
| 横書き | `( P + offset,  L − 0.88·s − 0.12·r − l )` | 基線から 0.88 字分上の、字の枠の上の辺に接する |

- 大きさの違う字が同じ行に在っても、縦書きは列の真ん中、横書きは基線で字がそろうので、同じ式が使える。
- 隣の行の字の枠は、行送りから字の大きさを引いた長さだけ離れる。だから行の間がルビの大きさ以上なら重ならない（要件 3.2）。

**色と途中の字**: 筆は、ホバーしていないときの親文字の色である（決め 14）。範囲の色が無ければ親文字の装飾の色、装飾も無ければバルーンの字の色になる。今のコードで範囲に色が付くのはホバー中だけなので、装飾の色を見れば足りる。`choice-marker-styling` か `anchor-style-canon` が着地していれば、`choice_paints` をホバーなしで求めた答え（選択中でない・訪問済み）の文字の色を先に見る。この色は行の鍵（`LineKey` と `same_content`）でも比べる。ホバー中に押したアンカーは、ホバーの見た目が同じまま、ルビの色だけが訪問済みに替わるためである。行に差した効果は読まないので、ホバーの色は付かない。`LineDraw` に `rubies: Vec<RubyPaint>` を足し、字と打ち消し線の後、下線の前に描く。途中の字がある行では、行の中の印と同じく、受け持ちの字の番号が属する集まりの絵へ描く。だから不透明度と動きが親文字と 1 つになり、見分けの筆は要らない。

**数え入れ**:

- 動く字の枠: `mark_fading` が作る字の行の向きの区間に、受け持つルビの始まりと終わりを足す。行に直交する向きは、行の範囲の全部を取る今の決まりで足りる。
- 絵の形の字形・色つきの字形: 小さな TextLayout も `row_faces` で見て、行の答えと合わせる。

### 領域の外のルビと隠れた行（`viewbox_ruby.rs`・`actor_margin.rs`）

切れる所は 3 つ在る。

| 段 | 今 | 本 spec |
|---|---|---|
| ① 行の範囲 `line_range` | 行の箱と、行の TextLayout のインク | ルビを描く行では、ルビの枠とインクで `LineOverhang` を広げる。隣の行の範囲と重なってよい |
| ② 面の余白 `needs_margin` | 動きが在るときだけ付ける | 届いた字か区間の全文の控えが空でない場所でも付ける（`has_ruby` と同じ判定。`tails` だけのときも余白が付くが、見え方は変わらない） |
| ③ 落ち着いた字の切り抜き `cut_to` | 余白が在っても文字の領域で切る | ルビを描く行のうち下の `Free` の行だけ、ルビの側と行の向きの 2 辺を面の端まで広げる |

```rust
pub(crate) enum RubyReach { Hidden, Region, Free }
/// `line` は送りの位置で置いた行の箱（文字の領域の座標・物理 px）、`region` は文字の領域の寸。
/// `shown` は、行の番号が見えている先頭の行（`first_visible_line`）以上かどうか。
pub(crate) fn ruby_reach(line: PxRect, region: (u32, u32), mode: WritingMode, shown: bool) -> RubyReach;
```

| 答え | 条件 | ルビ |
|---|---|---|
| `Hidden` | 行の箱が文字の領域と重ならない | 描かない（範囲を広げない） |
| `Free` | 重なっていて `shown` が真。左から右の縦書きではさらに、行の箱の右の辺が領域の中に在る（1 物理 px までの丸めは中とみなす） | 面の端まで描く |
| `Region` | 重なっていて、`Free` でない | 文字の領域の中だけに描く |

- 始まりの側を行の箱で見ない。横書きは最下行のインクを収めるために窓を上へ寄せ（`layout.rs:522` の `slide_ink_inside`）、見えている先頭の行の箱が、インクの上の空きの分まで領域の上へ出るためである。箱で見ると、その行のルビが欠ける。
- 判定は `sync_lines` が送りの位置を決めた後に行う。ルビのはみ出しは行のはみ出しと別の列に集めておき（組の無いフレームでは空）、判定の後で合わせる。自動で送られた行も、矢印とホイールで隠れた行も、同じ 1 つの式で決まる。左から右の縦書きで、左へ隠れた列のルビが見えている列の手前に残ることも無い。
- 広げる辺をルビの側に限るのは、下（縦書きでは次の列の側）へはみ出た本文を、余白に出さないためである。左から右の縦書きではルビの側と列の進む側が同じなので、右の辺が中に在る列だけに限る。
- 行の鍵 `LineKey` に、その行のルビを描くか（`Hidden` でないか）の印を足し、途中の字の絵を使い回す判定 `same_content`（`viewbox_fade.rs`）でも比べる。途中の字の絵は行の範囲で焼くのに、覚えの鍵に範囲が無いためである。`Hidden` の行では `LineDraw::rubies` を空にする。
- 押し出されて薄れる行（`text_scroll_out`）の切り直し `recut` は変えない。領域の外へ出たルビは、行が押し出された時に消え、本文だけが薄れる。
- 押し出しの判定 `push_cause` には、ルビを足す前の行の範囲を渡す。`LineSpec` と `LineNodes` の控えに、足す前の範囲を 1 つ足す。左から右の縦書きでは、足した後の範囲が領域に残り、本文が薄れずに消えるためである。
- 余白込みの大きさが上限を超える場所では、今の `text_area` が余白を 0 にし、面ごとに 1 度警告する。文を「余白を付けず、動く字とルビを文字の領域の縁で切る」に替える。
- 余白つきの面は文字の領域より大きいので、ルビを使う台詞では面のメモリが増える。動きを使う台詞と同じ量である。

### 狭い行の記録（`actor_ruby.rs`）

```rust
/// 行の間がルビより狭い最初の組の (行の間, ルビの大きさ)。
fn tight_ruby(lines: &[PositionedLine], mode: WritingMode, size_of: &dyn Fn(StyleId) -> f32) -> Option<(f32, f32)>;
```

- ルビの側の隣の行を見る。横書きと右から左の縦書きでは前の行、左から右の縦書きでは次の行である。隣の行が無い行と、行の向きの範囲が重ならない行（`\_l` で同じ高さに置いた行など）は見ない。
- 行の間 ＝ 2 つの行の矩形の間 ＋ 親文字の枠と行の矩形の差（横書きは「行の丈 − 字の大きさ」、縦書きはその半分）とする。
- 記録は `warn!` で、欄に場所の名前・`line_gap`・`ruby_size` を持ち、文に「`line_height` で行の間を広げられる」を入れる。
- 1 回だけにする印は `TextLayerRuntime` の `BTreeSet<PlaceKey>` に置く。下ろすのは、バルーンの装着（`register_actor_binding`・`set_box_layout`）と、登録し直しで `line_height` の値が変わった時である。描き手（`ActorRender`）に置くと、拡大率が変わるたびに繰り返す。
- 呼ぶのは、`present_actor` が配置を作り直したフレームだけである。

## 着地の順と重なり

順は決めない。**後に着地する方**がすることを書く。どちらの場合も、同じ物を 2 つ作らない。

| spec | 本 spec が先のとき、同 spec がすること | 本 spec が後のとき、本 spec がすること |
|---|---|---|
| `text-combine-upright`: 合図と読み手 | `text_tag.rs` に `read_combine_upright`、`compile_text_tag.rs` に合図、`items` と `glyphs_of` に自分の枝を足す | 同 spec の `text_tag.rs` に `read_ruby`・`read_title` を足す。中断位置の `items` の直しは、同 spec が済ませていなければ本 spec が両方の分を行う |
| 同: 計画と送り幅 | `formed_plan` を作るとき `content_plan` を置き換え、控えも渡す。`form_width` の答えを `GroupShape` の「字の幅」に使う | `content_plan` を作らず、`formed_plan` に控えを足す。空きは `form_width` の答えの外側に足す |
| 同: 字の手前の量と字間 | `GlyphForm::before` を作らず、`space.lead` に `−before` を入れる。字間は `apply_spacing` を使う | `space.lead` を作らず、`GlyphForm::before` に `−lead` を入れる。`trail` と `gap` の欄だけを足し、同 spec の字間の式に加える |
| 同: 縦中横の塊（4.7・8.7） | 組の「字」を塊で数え、受け持ちと広げる単位を塊ごとにする。塊の頭の字にルビと空きを付け、2 字目以降には空きも間隔も付けない。`split_off` の受け持ちも塊で数える | 同じことを本 spec が行う |
| 同: 重ねの描き | `OverlayDraw` は自分で作る。筆の効果を読む作りはルビと違うので、部品を共有しない | 同左 |
| `GlyphMetrics` に関数を足す spec（同 spec ほか） | `SpacedMetrics` に委譲を足す | 今在る関数の全部を委譲する |
| `balloon-inline-image` | 項目の種類が増えても控えは変わらない。画像は `Scan::glyph` を通るので、字の間隔は画像にも付く。行送りは今の式どおり、数だけの `line_height` は行の丈に掛かり、`px` は画像が高くてもその値のままにする | 番号を `takes_ordinal` で数える。画像は組に入らない |
| `check-script-arg-checks` | `ruby_points`・`title_points` を自分の `command_args`・`ArgFaults` へ移す。検出点と文面は同じ名前なので足さない | `command_faults` に `text,ruby` の腕を足し、`Choice` の腕で `title_points` を呼ぶ。文書 ⑶ の表に 3 行を足す |
| `range-choice-tag` | `fills_range` で、親文字の在る組を「字が在る」に数える。`\__q[x]\![text,ruby,命,ひととき]\__q` を空の範囲と判じないためである。題は `Text` の字から作るので変えない | `fills_range` に同じ枝を足す |
| `choice-marker-styling` | 枠と矩形は字より先に描かれ、ルビを隠さない。帯の寸は書かないときと同じである。選択中の色はルビに付けず、選択中でない範囲の文字の色はルビにも付ける（`choice_paints` をホバーなしで求めた答えを筆に使う） | 同じことを本 spec が行う |
| `anchor-style-canon` | 選択中でない・訪問済みのアンカーの文字の色を、同じ道でルビにも付ける。訪問済みのアンカーでは、ホバー中も訪問済みの色のままにする | 同じことを本 spec が行う |
| `sakura-time-directives` | 組の親文字の `Text` の長さも `Pace::text_duration` で求める。差し込む知らせの合図の分だけ、組の `items` の始まりをずらす | 同じことを本 spec が行う |
| `talk-flow-tags` | `\_s` の中では、汎用の合図 `text,ruby` と親文字の `Text` を、話し手 1 人ごとに続けて出す（`pending_ruby` は次の合図が字でないと捨てるため、全員の合図の後に全員の字を並べない）。`items` は出した合図の全部を数える。`\_n` の中の組は計画に入れず、1 字ずつの判定も「組」の段も通さずに今の行に置く。空きとルビは組の形のまま付ける。組の途中を `\C` で切ったときは、最後の字が折り返さない字でも `Seam` を置く（置かないと、足した字が残ったルビに重なる） | 同じことを本 spec が行う |
| `click-wait-tag` | `ClearPage` の腕で、消去と同じ道（`clear_content`）を通して控えを空にし、`pending_ruby` も捨てる | 同じことを本 spec が行う |
| `text-reveal-keyframe` | ルビは受け持ちの字の絵に入っているので、大きさと `alpha` はそのまま効く。伸び縮みさせた枠がルビの幅を含むことだけを確かめる | 同じことを本 spec が確かめる |
| `balloon-font-file` | `apply_font_ranges` の 1 区間の処理に `SetFontCollection` を足せば、ルビにも効く | 同じ処理を通す。`try_create_format` の引数は増やさない |
| `backlog-canon-store` | 組と題の親文字だけが貯まるテストを足す | 同じテストを足す |
| `text-align-shadow-canon`: 寄せの量 | ルビは親文字の位置からの差で置かれるので、行を動かせば付いてくる。寄せの幅は組の空きを含み、行末の間隔を含まない。`align_shift` は、`\_l` の先に分けずに置いた組の最後の字を、ぶら下げた句読点と読まない | 同じことを本 spec が行う。`Placement` は番号を取らないので、組の番号に数えない |
| 同: 切られた行の幅 | `extended_line` の計画の作り直しに `RubyMarks` の `cut` と `tails` を渡す。渡さないと、組の途中で切った行の幅が変わり、残った字が動く | 同じことを本 spec が行う |
| 同: `valign` と影 | 親文字の `block_shift` をルビの位置・行の範囲・動く字の枠と、狭い行の記録の「行の間」の式にも足す。ルビに影は付けない | 同じことを本 spec が行う |

`viewbox_draw_record.rs`・`viewbox_draw_render.rs`・`layout_scan_*.rs`・`state.rs` を変える spec とは、同時に実装しない。

## Error Handling

- 使えないタグの引数: 台本の再生を続け、`warn!` を 1 件残す。
- 読めないキーの値: `normal` で続け、`warn!` に値を入れる。
- 区間の全文が無い・食い違う: 届いた字で続け、場所と区間ごとに `warn!` を 1 件出す（今の決まり）。
- 字間・小さな TextLayout の生成や描画の失敗: 今の行の描きと同じく `error!` を残し、その行のフレームを見送る。
- 控えと字がずれた場合（起こらない想定）: 番号が字の数を超える組は形を作らず、親文字を普通の字として置く。

## Windows でしか確かめられない値

最初のタスクで測る。**骨組みを変える値は無い**。位置と長さは純粋層が決め、外れたときに替えるのは表に書いた所だけである。

| 番号 | 測る事 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| R1 | 横書きと 2 つの縦書きで、手前側・後ろ側の字間（正と負）が、字の位置と送り幅に書いた分だけ効くか。英字の並びの後ろに空きのある組が現れたとき、先に見えていた英字が動かないか | 効く・動かない（横書きの後ろ側の負は `viewbox_draw_glyphs_tests.rs:369` が使っている） | `apply_spacing`: 字間を付けず、字の位置の戻し（`MarkShift`）と同じ道で字を配置の位置へ動かす。英字だけが動くなら、控えが空でない場所では空きの無い行にも `apply_spacing` を通す |
| R2 | 字間で広げた所に、下線と打ち消し線が続くか | 続く | 下線は配置の幅から矩形を作る。打ち消し線は同じ矩形を areka が塗る |
| R3 | 横書きの字の枠の上の辺が、基線の `0.88·s` 上か（游ゴシック・ＭＳ ゴシック・メイリオ） | 差は字の大きさの 3% 以内 | `viewbox_draw_ruby.rs` の定数 0.88・0.12 を、書体の値から出す比に替える |
| R4 | 半分の大きさの字の幅が、描いた幅と合うか（ＭＳ ゴシックの絵の字形を含む） | 合う（同じ大きさの書式で測る） | ルビの測りの書式 |
| R5 | 字の大きさ 12px・20px・27px のルビが読めるか | 読める | 要件 2.1（決め 6）の見直しを開発者に求める |
| R6 | 跳ね・揺れの途中のルビが、枠で欠けないか | 欠けない | `mark_fading` の区間の足し方 |
| R7 | 行の並べ方 1 回の最大の時間（前・後・ルビ入り） | 測りのばらつきの中に収まる | `RubyShapes` を計画と一緒に覚え、幅の測りが変わったときだけ作り直す |

`areka-emo-text` はこの環境で組み立てられないので、始める前に Windows で今のテストを 1 回通し、基準の結果と R7 の「前」の値を取る。

## Performance & Scalability

- 組の無い台詞に足される仕事は、`has_ruby` の控えの確かめと、字ごとの「間隔は 0 か」の比べだけである。
- 組の在る台詞では、計画は今と同じく区間の全文に 1 回だけ作る。配置 1 回につき、組の数と字の数に比例する形の計算が足される。
- 要件 11.8 の測りは、今の `measure_the_slowest_wrap_of_a_long_talk`（`actor_typeset_tests.rs:701`）と同じ箱・同じ 100 回の移し替えで、10 字ごとに 2 字の親文字と 4 字のルビの組を 1 つ入れた 1,000 字の台本を足す。前・後・ルビ入りを同じ PC で 5 回ずつ測り、最大の値と幅を `verification/wrap-time.md` に残す。ルビ入りの最大が、ルビの無い台本の 5 回の幅を超えたら R7 の直しを行う。

## Testing Strategy

字幅は `FixedMetrics`（半角は 0.5 字・全角は 1 字）を使う。

### Unit Tests

- `text_tag_tests`・`compile_text_tag_tests`: 囲み・空・全角の空白だけ・大文字・余り（1.2〜1.6）。`あ\![text,ruby,永久,とわ]い` の時刻が `あ永久い` と同じこと（5.4）。題の組 2 つ・入れ子の囲み・閉じていない綴り・ほかのタグの綴り（6.2）。警告の件数と欄。
- `break_position_tests`（追加）: 組の 1 字目・2 字目の時刻、囲んだ親文字 `"1,000"`、`""` と `\]` を含む親文字、組の次の字（6.10）。`bracket_arg_char_ends` の列の長さが、字句の答えの字数と同じこと。
- `spacing_keys_tests`・`spacing_tests`: 受け付ける値と、9.4 が挙げる読めない値の全部。2 層の後勝ちとブレスの本体（9.1）。`SpacedMetrics` が、関数ごとに違う値を返す測り手の答えをそのまま返すこと。
- `state_ruby_tests`: 消去・行き先の切り替え・印の直後が字でないとき（1.9）。空回しとの一致。つなぎ目が組の前・途中・直後・2 つ以上のときの `cut` と `tails`（5.7）。`\s` での分かれ方と、受け持つルビが無い側（5.11）。
- `layout_ruby_tests`: 「組の形」の表の全部を 3 つの書字方向で（2.4〜2.8）。組の前後の切れ目、`「[命]。`、文節の境が組の中に落ちる台詞、1 行に入らない組と 1 字の組、`\_l` の直後、`anywhere` で組の無い行が今と同じこと（4.1〜4.6・4.8）。
- `layout_ruby_seam_tests`: 台詞・切る位置・足す字・幅・禁則・字の間隔の全数で、残った字とルビの行・位置が変わらないこと。足した字がルビと重ならないこと。ルビと足した字は、行の向きで重ならないことを見る。同じ行で隣り合うどの 2 字でも「次の字の始まり ＝ 始まり ＋ `advance` ＋ `space.gap`」が成り立つこと（5.8〜5.10・11.4）。表示しない空白の手前で帯と `space.gap` が伸びないこと。つなぎ目の直後の `\_l[@0,@0]` と `\_l[,20]` の位置。負の間隔でも足した字がルビに重ならないこと。
- `layout_spacing_tests`: `line_height` の数・`px`・`normal` を、自動の折り返し・`\n[half]`・`\_l[,1lh]`・大きさの違う字で（7.2〜7.6）。`letter_spacing` の `em`・`px`・負・後戻りの止め・印・絵文字の組・行頭と行末・ぶら下げ・つなぎ目（8.3〜8.6・8.10）。間隔 0 でビットまで同じこと（8.2）。
- `viewbox_ruby_tests`: 3 つの書字方向で、送りの前後と手動の送りの `Hidden`・`Region`・`Free`（3.3・6.6）。インクの空きが 0 でない測り手で窓を上へ寄せたとき、見えている先頭の行が `Free` のままであること（`FixedMetrics` は 0 なので、これだけでは分からない）。
- `strict_tests`・`check_script_judge_tests`（追加）: 10.1〜10.4 と、題の誤り。
- `balloon_props_lines_tests`（追加）: `48px` と `1.9` の行の数（7.10）、`letter_spacing` で `char_width` が変わらないこと（8.12）。

### Integration Tests

- `actor_ruby_tests`: 組を含む台本を分かれて届く形で流し、見えている字とルビが動かないこと（5.5・5.6）。文節の折り返しで、組が届く前の字の行が後で変わらないこと。全文なしで記録が 1 件のこと。`\C`・遅れたフレーム・中断の後の `\C`・パラレルの `\s`（5.7〜5.11）。アンカーと `\q` の題・押せる範囲・引数（6.1〜6.3・6.8）。面と向きの切り替え（2.11）。狭いときの記録の件数を、装着・同じ値・値の変更・拡大率の変更で（3.4）。送られた行のルビ（6.6）。文節の折り返しで禁則とぶら下げが既定のとき、`あ[永久]`（組の長さ 3.5）が次の行へ送られた後、「あ」だけ残して `\C` で切り、組の無い字を足しても「あ」の行が変わらないこと（5.8）。左から右の縦書きで、ルビの在る列が押し出されたときに本文が薄れること。薄れの途中でホイールを戻したとき、隠れていた行のルビが出ること。
- `actor_spacing_tests`: 本体側・相方側・箱に違う値を書いて同時に流すこと（9.2）。表示中の値だけの変更（9.6）。警告の件数（9.4・9.5）。`line_height` を広げても帯と当たりが同じこと、狭めたときの帯（7.8・7.9）。箱の字の間の当たり（8.9）。

### Pixel Tests（Windows・游ゴシックが無ければ失敗）

- `ruby_readback_test`: `命`＋`ひととき`、`永久`＋`とわ` を 3 つの書字方向で描き、ルビの墨が親文字の墨より右・上に在り、重ならないこと（11.5）。1 行目のルビが余白に出て、画像の外に出ないこと（3.3）。行の間が 2px のとき、重なった両方の字の墨が残ること（3.5）。ホバー中のルビの色（6.4）。空きのある組の下線が 1 本で続くこと（6.5）。途中のフェードと跳ねで、ルビが親文字と同じ濃さ・同じずれになること（5.2・5.3）。`letter_spacing` の字の位置が配置と合うこと（8.9）。`永久`＋`とわに` を「永」で切って「う」を足したとき、行の向きの「う」の墨の位置が、配置の `inline_pos` に置いた「う」1 字の墨の位置と合うこと（5.10）。ルビは行に直交する向きに離れているので、墨の重なりでは誤りを見分けられない。
- `dump_balloon_gpu_tests`（追加）: 書き出した絵に、余白へ出たルビと行・字の間隔が入ること（6.7）。
- 既定のバルーンの画素が変わらないことは、既存の画素のテストが見る（11.1・11.2）。

### 実機

`verification/` に縦書きの定義（字の大きさ 27px・`line_height,48px`・`letter_spacing,0.08em`）を置き、要件 11.10 を確かめる。見込みは、列の間隔が 48px、字送りが 29.16px、列の間が 21px でルビが 13.5px である。

## §8 に書くこと（`doc/compat-architecture.md`）

1 行を足し、値・既定・読めない値の扱い・`\C` のつなぎ目・行を広げずにはみ出させること・ルビには `line_height` を書くよう勧めること・areka 独自の語なのでほかのベースウェアでは働かないこと・題の中のルビの書き方を書く。今の 2 行も直す。「`font.height` の意味・行送りの式・行間の既定」の行には `line_height` で替えられることを、「折返し基準と描画範囲の二段構え」の行には、ルビも画像の範囲まで描くことを足す。

| CSS との違い | 理由 |
|---|---|
| `line_height` を足りなくしても行が広がらない | 列の幅を一定に保つ（`brief.md` の確定事項） |
| 1 行目を `line_height` の分だけ下げない（決め 5） | `\_l[0,0]` と既存の余白の決め方を変えない |
| ルビを隣の字に掛けない（決め 4） | 後から足した字で、見えている字が動かない |
| 1 行に入らない組だけ、親文字の間で分ける（決め 8） | 字を描画範囲の外へ出さない |
| `%` と、`line_height` の `em` を受けない（決め 9） | 数だけの値と同じ意味で、書き方が 2 つになる |

見え方の決めとして、次も同じ行に書く。

- 英単語の間の半角の空白（`New York`）は、広げるときも空けず、並びをまとめて中央に置く。
- 1 行に入らない組を分けたときは、元の組の間隔のまま置く。行の端で、ルビが 1 字分に満たない長さだけ親文字より先へ出ることがある。
- `text_scroll_out` で薄れる行では、文字の領域の外へ出たルビが先に消え、本文だけが薄れる。
- `line_height` の倍率と `px` の選び方: 参考資料の列の間隔（27px の字で 48px）にするなら `line_height,48px` と書く。`1.9` は 27px の字では 51.3px になり、48px にはならない（倍率なら約 1.78）。字の大きさを替えても同じ割合にしたいときは倍率、間隔を決め打ちしたいときは `px` を使う。

## タスクの見積もり

分け方は `tasks.md` を見る。1 本ずつ、1 つの結果を単独で確かめられる大きさに分ける。

2 つのキー（要件 7〜9）を先に作り、ルビ（要件 1〜6・10）を後にする。ルビの側が字間の描きを使うためである。

## 設計の討議で決めたこと

2026-12-30 の設計の討議で決めた（開発者に判断を任された `/kiro-wave` の親セッションが承認した）。後で変えるときは右の所だけを直す。

| # | 決めたこと | 変えるときに直す所 |
|---|---|---|
| 1 | 行の間が狭いときの記録は `warn!` で出す。既定の行の間は 2px なので、`line_height` を書かずにルビを使うと、2 行目以降にルビが来た時にほぼ必ず 1 件残る | `actor_ruby.rs` の記録の段 |
| 2 | `\_l` で跳んだ先に入らない組は、分けずにその位置へ置き、はみ出させる（要件は行に字が在る場合だけを決めている） | 「組」の段の最後の枝 |
| 3 | 英字の並びに挟まれた半角の空白（`New York`）は、並びの一部として空けない | 「組の形」の 3 |
| 4 | 1 行に入らない組を 1 字ずつ置くとき、行の断片ごとに並べ直さず、元の組の空きのまま置く。行の端でルビが字の終わりより先へ出ることがある | `GroupShape` の作り方 |
| 5 | ルビを使う台詞では、場所の面にいつも余白を付ける（ルビが領域の外に出るかどうかを先に調べない） | `needs_margin` |
| 6 | 押し出されて薄れる行のルビは、領域の外へ出た時点で消える | `recut` |
| 7 | 下線の終わりの字の後ろの間隔にも線が引かれる | 下線の区間の作り方 |
| 8 | 選択肢とアンカーのルビは、ホバーしていないときの親文字の色で描く（要件の決め 14。タスク分解のやり直しで足した） | ルビの筆の引き方 |

## Risks

- 触るファイルが多く、`text-combine-upright` とほぼ重なる。2 本を続けて実装するときは、後の側が設計の「着地の順と重なり」を先に読み直す。
- `SpacedMetrics` は、`GlyphMetrics` に既定の中身つきの関数が増えたときに、黙って既定の答えを返す。

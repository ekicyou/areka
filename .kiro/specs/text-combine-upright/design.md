# Design Document: text-combine-upright

## Overview

**Purpose**: 台本の `\![text,combine-upright,…]` とバルーンの 3 つのキー（`text_combine_upright`・`text_orientation`・`text_spacing_trim`）で、縦中横・字の向き・括弧の詰めを、作者が選べるようにする。
**Users**: 縦書きのバルーンで台詞を読む人、台本とバルーンの作者、areka の開発者。
**Impact**: `areka-emo-text` の配置に「字ごとの組み方」を足す。キーが既定の値で、縦書きの区間にタグの塊も無ければ、今の配置と描画をそのまま通る。

字の項目は今の並びのまま持ち、配置のときだけ 1 字分へ畳む。塊・立てた字・倒した字は、行の中の位置を空けておき、横組みの小さな絵を変換して重ねる。位置と送り幅は純粋層で決まるので、DirectWrite の動きが期待と違っても、直すのは描き方の 1 ファイルで済む。

### Goals

- 塊・向き・詰めを、横書きと 2 つの縦書きで 1 つの配置の計算に乗せる。
- 1 字ずつの表示と `\C` の書き足しで、見えている字を動かさない。
- 既定の経路のコードと出力を変えない。

### Non-Goals

- 禁則・ぶら下げ・切れ目の空白の決まり（`text-typesetting`）、ルビ・字間（`text-ruby`）、文中の画像（`balloon-inline-image`）、影（`text-align-shadow-canon`）。
- 書体が持つ半角・3 分の 1 幅の字形、CSS の `text-autospace`、両端揃え。

## Boundary Commitments

### This Spec Owns

- タグ `\![text,combine-upright,…]` の引数の読み方と合図の並び、受け手の表の行、検査の答え。
- 3 つのキーの転記・値の型・解決・警告。
- 塊の範囲の控え、数字の並びの判定、括弧の詰めの表と判定、縦書きで倒れる字の表（`form_plan.rs`・`orientation_table.rs`）。
- 見える字の数を塊の頭まで戻す関数（`shown_count`）と、それを読む 6 か所の結線。
- 送り幅を答える関数（`layout_form.rs`）と、重ねの描き（`viewbox_draw_form.rs`）。

### Out of Boundary

- 切れ目の表（`kinsoku.rs`）と、単位・文節の作り方。塊をどう見せるかだけを足す。
- `TextItem` の種類と `Seam.tail` の型。どちらも変えない。
- 字の現れる時刻の計算（`RevealSchedule`）と口パク。
- 縦書きの行の書式。`create_line_layout` の方向レシピと機能の組は変えない。
- 同梱のバルーンの定義（12.7）。

### Allowed Dependencies

- 前提は `text-typesetting` の実装が先に着地していること。
- 依存の向きは `areka-parsers` → `glyph_form`（値）→ `orientation_table`（表）→ `form_plan`（組み方の計画）→ `typeset_plan` → `layout` → `lookahead` → `actor*` → `viewbox_draw*`（描画）。左の部品は右の部品を参照しない。`form_plan` は `state` を参照してよい。
- 引数の読み手は `areka-sakura` に置き、`areka-emo-text`・`areka-runtime`・`areka` が使う。
- 新しい外部クレートは足さない。DirectWrite の束縛は 4 つ足す（下の「測る側」と「描画」）。

### Revalidation Triggers

- `GlyphForm` か `PositionedGlyph::form` の形、または「`PositionedGlyph::text` は行に描く文字列そのもの」の決まりが変わる → `text-ruby`・`text-align-shadow-canon`・`choice-marker-styling`。
- `form_width` の足し方が変わる → `text-ruby` の字間。
- `text-typesetting` の `Unit`・`UnitExtent`・`line_full` の意味が変わる → 本 spec の配置。
- 利用者の操作を待つタグの合図の形が変わる → `mark_user_wait` の呼び手。

## Architecture

### Existing Architecture Analysis

- `state.rs` は 1 書記素を 1 項目・1 番号にし、時刻も 1 字ずつ持つ。向きと設定は知らない。
- 見える字の数を読むのは 6 か所: `arrange_lines`・`frame_key`（`actor_present.rs`）、`refresh_shown_boxes`・`balloon_shown_glyphs`（`actor_box.rs`）、`start_append`（`state_append.rs`）、`fade_window`（`state_reveal_fade.rs`）。
- 行の TextLayout は 1 行に 1 つで、描画の範囲指定は `PositionedGlyph::text` の UTF-16 の長さを数えて作る。行の中の印は、全角の空白に読み替えて位置を空け、後から絵を重ねている。
- 既存のテストは `Seam.tail` を 2 つ組で読んで値を比べ、`PositionedGlyph` を 10 ファイルで直に組み立てる。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    TagReader[text_tag reader] --> Compile[compile carrier and Text cue]
    TagReader --> Check[check_script and strict]
    Compile --> State[state and FormMarks]
    Keys[balloon parse keys] --> Values[glyph_form values]
    Values --> FormPlan[form_plan]
    State --> FormPlan
    Table[orientation_table] --> FormPlan
    FormPlan --> Typeset[typeset_plan]
    FormPlan --> Shown[shown_count]
    Typeset --> Layout[layout_scan_typeset and layout_form]
    Shown --> Readers[arrange append fade box visibility]
    Layout --> Lines[PositionedGlyph form]
    Lines --> Draw[viewbox_draw_form]
```

**決めたこと**（番号は `research.md` 9 節の項目）

| 項目 | 決定 | 理由 |
|---|---|---|
| 1 塊の持ち方 | 字は 1 字 1 項目のまま。タグの塊は番号の範囲を `ActorTextState` の欄 `FormMarks` に控える。数字の塊は計画のときに求める | 横書きは控えを読まないだけで、タグなしと同じになる。向きの切り替えで状態を作り直さない |
| 2 合図 | 長さ 0 の汎用の合図の直後に `Text` を 1 つ出す。読み手は `areka-sakura/src/text_tag.rs`、警告は `compile` の段だけで出す | 口パク・先読み・バックログ・アンカーの題は `Text` をそのまま読む。空回しは `compile` を通らないので警告が二重にならない |
| 3 組み方の渡し方 | 計画は `TypesetPlan` の欄 `forms`、配置の結果は `PositionedGlyph` の欄 `form: Option<Arc<GlyphForm>>` | `WrapPlan` と `arrange_lines` の形が変わらない。普通の字は `None` で、写しの手間が増えない |
| 4 重ね方 | 空けた字の `text` を全角の空白にし、元の字は `GlyphForm` に持つ | 文字の範囲・下線・強調・見分けの筆を数える今のコードが、1 行も変えずに合う |
| 5 立てる字 | 重ねで描く。`SetVerticalGlyphOrientation(STACKED)` は使わない。立てる字は表で選ぶ | 塊と同じ描き方で足りる。`STACKED` は記号・`…` の扱いと送り幅がどれも未確認で、測りの結果で選ぶ字が変わる |
| 6 基線と中央 | 倒した字の基線は、今の縦書きの行で `A` が置かれる基線を書体ごとに 1 回測って合わせる。塊の中央も同じ値から出す | `mixed` の英字と 1 本の線にそろう。定数を持たない |
| 7 詰めの描き方 | 行の TextLayout の字間（`SetCharacterSpacing`）で詰める。効かない向きの字だけ、縦組みの重ねに替える | 下線・強調・当たりが 1 つの行から出る |
| 8 送り幅の関数 | `form_width` 1 つ。単位の遠端・先読み・配置が同じ関数を呼ぶ | 判定と配置の足し算が食い違わない |
| 9 行末の順 | そのまま → 詰める → ぶら下げる → 次の行へ送る。詰めたら `line_full` を立てる | 9.1・9.3 のとおり |
| 10 計画の入力 | `typeset_plan(items, rule)` は残し、`ActorTextState` を受ける入口 `formed_plan` を足す。鍵は `TypesetRule` に欄 `forms: FormRule` を足す | 装飾・範囲・塊の控えは状態にある。既存のテストの呼び方が変わらない |
| 11 `tail` の印 | `Seam` には足さず、`FormMarks` にそろいの列を持つ（`research.md` の ②） | 型を広げると、`tail` を 2 つ組で読む既存のテストの期待値まで変わる。12.2 が許すのは組み立ての追記だけである |
| 12 見える字の数 | 純粋な関数 `shown_count` 1 つ。`fade_window` は配置の結果から塊を知る | 6 か所の答えが同じになる |
| 13 フェード | `line_fades` が、塊の最後の字の値を、塊の頭の字に付ける | 時刻も現れ方も最後の字のものになる（4.5） |
| 14 鍵 | 測りの控えと書式の鍵は変えない。行の TextLayout の鍵に組み方の列を足す | 向きを書式に焼かず、横組みの幅は別の計測器が答えるため |
| 15 `BalloonModel` | 3 つの生の値を 1 つの束 `GlyphFormKeys` にし、型は別ファイルに置く | `model.rs` は先約の後で約 900 行になる。束なら +18 行で済む |
| 16 重なる 4 つの spec | 「着地の順と重なり」の節 | — |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 台本 | `areka-sakura` | 引数の読み・合図・検出点 | 依存は増えない |
| 解析 | `areka-parsers` | 3 つのキーの生の文字列 | 既存の `with_*` の形 |
| 文字の層 | `areka-emo-text` | 計画・配置・測り・重ね | 依存は増えない |
| 描画 | DirectWrite・Direct2D（既存） | 字間・横組みの小さな TextLayout | 束縛を `tool-bindings` で作り直す |

## File Structure Plan

行数は 2026-12-23 の `wc -l` と、足した後の見込み。`(先約 N)` は、`main` に設計がある未実装の spec が先に足した場合の数である。上限は 1 ファイル 1,000 行。

### 新しいファイル

```
crates/areka-emo-text/src/
├── glyph_form.rs               # 3 つのキーの値の型・解決・警告、FormRule、GlyphForm（約 230）
├── glyph_form_tests.rs
├── orientation_table.rs        # 縦書きで倒れる字・立てない字の表（約 150）
├── orientation_table_tests.rs
├── form_plan.rs                # 塊・向き・詰めを字ごとに決める計画と shown_count（約 420）
├── form_plan_tests.rs
├── state_form_marks.rs         # FormMarks（state.rs の子・約 170）
├── state_form_marks_tests.rs
├── layout_form.rs              # form_width と、置いた字に付ける GlyphForm（layout.rs の子・約 220）
├── layout_form_block_tests.rs  # 塊と行の分け方・3 つの書字方向
├── layout_form_trim_tests.rs   # 詰めの表・行頭と行末・ぶら下げ
├── layout_form_seam_tests.rs   # \C の全数検査
├── glyph_run_probe.rs          # 基線と縦の送り幅を測る受け手（COM・約 170）
├── viewbox_draw_form.rs        # 重ねの控え・変換・描き・インク・字間（COM・約 380）
├── viewbox_draw_form_tests.rs
├── actor_form_tests.rs         # 分かれて届く台本・\C・切り替え・箱・フェード
└── actor_form_warn_tests.rs    # 警告の件数と文言
crates/areka-emo-text/tests/
├── text_combine_readback_test.rs       # 塊の墨・飾り・強調・途中のフェード
└── text_orientation_trim_readback_test.rs  # 3 つの向きと、詰めた括弧の墨
crates/areka-parsers/src/balloon/
├── glyph_form_keys.rs          # GlyphFormKeys（約 40）
└── glyph_form_keys_tests.rs
crates/areka-sakura/src/
├── text_tag.rs                 # combine-upright の引数の読み手（約 60）
├── text_tag_tests.rs
└── compile_text_tag_tests.rs   # 合図の並び・時刻・警告
```

`lib.rs` の一覧: `PURE_SOURCES` に先頭の 12 本（`glyph_form.rs`〜`layout_form_seam_tests.rs`）を足し、数の検査を 131 → **143** にする（131 は `text-typesetting` の後の数で、今は 122）。先に別の spec が数を変えていたら、その時点の数に 12 を足す。`SOURCES_OUTSIDE_THE_PURE_SCAN` には残りの 5 本を足す。ファイル名を `draw` で始めないので、`DRAW_FACADE_SOURCES` は変わらない。

### 変えるファイル（`crates/areka-emo-text/src/`）

| ファイル | 行数 | 変える所 |
|---|---|---|
| `state.rs` | 797 → 約 822（先約 870） | 欄 `form_marks`、合図の腕、`Text` の腕で範囲を控える |
| `reveal_fade.rs` | 139 → 約 139 | `TEXT_COMMAND` を `areka-sakura` から再公開する |
| `state_append.rs` | 144 → 約 175 | `apply_append_keeping`、控えの切り落とし |
| `state_decoration.rs` | 751 → 約 752 | `clear_content` で控えを消す |
| `lookahead.rs` | 394 → 約 490（`text-typesetting` 込み） | `begins_with` に控えを足す。`typeset_basis` が `formed_plan` を使う |
| `typeset_plan.rs` | 未作成 → +70 | `TypesetRule.forms`・`TypesetPlan.forms`・`formed_plan`・`collect_run` の印・文節の境 |
| `layout.rs` | 629 → 約 670 | `PositionedGlyph::form`、`GlyphMetrics` の口 3 つ |
| `layout_scan_typeset.rs` | 未作成 → +110 | 判定を、状態を変えない `decide` と適用に分ける。詰め・塊の 2 字目以降の枝 |
| `layout_scan_glyph.rs` | 199 → 約 225 | `Typeset` の腕だけ、送り幅を判定の後に受け取る |
| `layout_line_ops.rs` | 118 → 約 170 | `UnitExtent` に詰めた遠端、行頭かどうかの引数 |
| `canvas.rs` | 614 → 約 618 | `form` の写し |
| `actor.rs` | 888 → 約 896 | 欄 `forming`、`shown_glyphs_at` |
| `actor_arrange.rs` | 未作成 → +35 | 経路の選び分けと `shown_count` |
| `actor_present.rs` | 962 → 約 897（`text-typesetting` 込み） | `frame_key` の見える数 |
| `actor_box.rs`・`actor_attach.rs`・`actor_decoration.rs` | 582・430・360 → 各 +5〜12 | 見える数、解決、警告の呼び出し |
| `actor_append.rs`・`actor_fade.rs` | 136・150 → 約 160・175 | 残す数を渡す、塊のフェード |
| `draw_metrics.rs` | 735 → 約 800 | 横組みの計測器、縦の送り幅、詰めてよいかの答え |
| `draw_line_store.rs` | 274 → 約 295（先約 360） | 鍵に組み方の列 |
| `viewbox_draw.rs` | 430 → 約 440 | 重ねの覚えの欄と、書式の変更・台詞の終わりでの片付け |
| `viewbox_draw_render.rs` | 756 → 約 785（先約 840） | `LineDraw::overlays`、短い道の条件 |
| `viewbox_draw_record.rs`・`viewbox_draw_fade.rs`・`viewbox_draw_pose.rs` | 496・749・356 → 各 +10〜20 | 重ねの呼び出しとインクの数え入れ |
| `writing.rs` | 476 → 約 462 | 予約の定数 2 つと「予約だけ」の説明を消す |
| `lib.rs` | 702 → 約 815（先約込みで 870） | 宣言と一覧 |

触らない: `look.rs`（983）・`viewbox_draw_glyphs.rs`（941）・`choice.rs`（791）・`segment.rs`（748）・`draw.rs`（518）。

ほかのクレート: `areka-parsers/src/balloon/model.rs`（828 → 約 846・先約 920）・`parse.rs`（259 → 約 263）・`mod.rs`、`areka-sakura/src/compile.rs`（667 → 約 700・先約 885）・`strict.rs`（250 → 約 285）・`lib.rs`、`areka-runtime/src/consumer_ledger.rs`（462 → 約 467）・`consumer_ledger_test_support.rs`（192）、`areka/src/mcp/check_script_judge.rs`（155 → 約 160）、`crates/tool-bindings/src/areka-emo-text.txt` と作り直す `bindings.rs`、テストだけを足す `areka/src/mcp/dump_balloon_gpu_tests.rs`、`doc/compat-architecture.md` §8、`doc/ssp-mcp/areka-tools.md`。実機の記録は `.kiro/specs/text-combine-upright/verification/real-machine.md` に置く。

コードのコメントとテストの名前には、この spec と要件の番号を書かない（`CLAUDE.md` の決まり）。

## タグの読み取りと合図（`areka-sakura`）

**役目**: 引数を 1 か所で読み、再生と検査に同じ答えを渡す。**要件**: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 4.3, 4.4, 11.1, 11.2, 11.3, 11.4

```rust
// text_tag.rs
pub const COMBINE_UPRIGHT_ARG: &str = "combine-upright";
pub const TEXT_COMMAND: &str = "text";
pub struct CombineUprightTag<'a, S> {
    pub text: Option<&'a str>,   // 無い・空・半角の空白だけなら None
    pub extra: &'a [S],          // 使わない引数
}
/// 名前が `text` で第 1 引数が `combine-upright` のときだけ Some（小文字の完全一致）。
pub fn read_combine_upright<'a, S: AsRef<str>>(name: &str, raw_args: &'a [S]) -> Option<CombineUprightTag<'a, S>>;
```

- 引数の型を `S: AsRef<str>` にするのは、`compile` は `String` の列を、文字の層は `as_command_carrier()` の `&str` の列を渡すためである。
- 命令の名前 `text` の定数は、`reveal_fade.rs` の `TEXT_COMMAND` をここへ移し、`reveal_fade.rs` から再公開する。
- `compile` の `GenericCommand` の腕は、今の汎用の合図（長さ 0）を出した後、`text` があれば同じ時刻に `Text` の合図を足し、その長さだけ時刻を進める。長さは地の文と同じ `text_playback_duration` で決まる。
- `text` が `None` なら合図は 1 つだけになる。中身のある台本として数えられるので、前の台詞を消すかどうかは、働かないほかの `\!` と同じになる。
- 警告は `compile` で出す。イベントは `combine_upright_empty` と `combine_upright_extra` で、欄 `tag` に書かれた引数の列、後者は欄 `extra` に使わない引数を入れる。文字列が空なら、余りがあっても前者の 1 件だけにする。`check_script` は `compile` を呼ばないので、検査で警告は出ない。
- `surface_follows` では、`text` のあるこのタグを「時間を使う命令」に入れる（`\p[2]\![text,combine-upright,12]\s[0]` の `\s` を、名指しに続く面の指定とみなさない）。
- 引数の `%` は展開されない。`\![text,combine-upright,%month]` は `%month` の 6 字を塊にする（§8 に書く）。
- 受け手の表に `("text", Some("combine-upright"), TextLayer)` の行と見本を足す。`(text, reveal)` の行は変えない。選別子がほかの `\![text,…]` は、表に無いので今と同じ答えになる。
- 検査の答えは、`text` が `None` なら断り（`ArgumentsRefused`）、`extra` があれば一部を読まない（`ArgumentsPartlyIgnored`）。両方なら断りだけを出す。

ほかの受け手が見るもの: 口パク（`looper_trigger.rs`）は `Text` を地の文として読み、汎用の合図は今も数えない。バックログも `Text` だけを貯める。どちらにも変更は要らない。

## 塊と待ちの控え（`state_form_marks.rs`）

**役目**: タグの塊の範囲・利用者の待ちの位置・切った字の印を、字の番号で控える。**要件**: 1.9, 2.11, 3.7, 3.8, 3.9, 4.10, 4.11, 4.12, 6.1

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct FormMarks {
    combined: Vec<Range<usize>>,              // タグの塊（番号の昇順・重ならない）
    waits: Vec<usize>,                        // この番号の字の手前に利用者の待ちがある
    tails: BTreeMap<usize, Vec<TailMark>>,    // つなぎ目の手前に残った字の数 → tail の字ごとの印
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct TailMark {
    span_edge: bool,   // 前の字との間に選択肢・アンカーの端がある
    wait: bool,        // 前の字との間で数字の並びを区切る
    block: TailBlock,  // None / Start（タグの塊の始まり）/ Inside（塊の続き）
}
impl TextLayerState { pub(crate) fn mark_user_wait(&mut self); }
```

- **塊の印**: 汎用の合図を読み手に渡し、`text` があれば `TextLayerState` の印 `combine_next` を立てる。`apply_cue` は始めに印を取り出して下ろし、来た合図が `Text` のときだけ、足した字の番号の範囲を `combined` に入れる。ほかの合図が来たら捨てるので、途切れた台本の印が次の台詞に残らない。
- **時間の待ち・表情**: 文字の層に項目も印も作らない。だから `1\w92` の `1` と `2` は隣り合い、3.8 を満たす。
- **利用者の待ち**: `\x` の合図は、いつもスコープ 0 に宛てて届き、今の `apply_cue` は読み飛ばす。待つ間はどのスコープの字も出ないので、`mark_user_wait` は**全部の場所**の `waits` に、その時の字の数を足す。呼ぶのは、`apply_cue` が `\x` の「入る」の印を読む腕 1 か所である。`click-wait-tag` の `WaitMarks` は実行側だけが持ち、空回しを通らない。そこから呼ぶと、届いた側だけに `waits` が付いて `begins_with` が偽になり、全文を使えなくなる。本 spec が先に着地する間は呼び手が無いので、`#[cfg(test)]` を付ける。
- `clear_content` で全部消える。`begins_with` は 3 つの列の先頭の一致も見る。空回しも同じ `apply_cue` を通るので、全文にも同じ控えができる。
- **`\C`**: `start_append` は `combined` を残す数で切り、`waits` と前の `tails` は、番号・鍵が残す数以下の物だけを残す。途中で切れた塊は、残った字だけの塊になる（4.12）。`tail` と同じ字の列を同じ順にたどって `tails` を作る。古いつなぎ目に当たったら、その `tails` もつなぐ。項目の最後が字のときだけつなぎ目を置くので、1 つの数に 2 つの列は付かない。
- 全文が無いときの `tail` は、先頭の印の `wait` を必ず立てる。見えている数字だけで決めた向き（次の節）を、切った後も変えないためである。

## 組み方の計画（`form_plan.rs`・`orientation_table.rs`）

**役目**: 字ごとに、塊・向き・詰めを決める。見える字の数を塊の頭まで戻す。**要件**: 2.1, 2.2, 2.6, 2.7, 2.8, 2.10, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 3.10, 3.11, 4.1, 4.2, 4.6, 4.7, 4.8, 4.9, 4.10, 4.11, 4.12, 4.13, 7.2, 7.3, 7.5, 7.6, 7.7, 7.8, 7.9, 7.11, 8.3, 8.5, 8.6, 8.9, 8.10, 9.6

```rust
// glyph_form.rs
pub struct GlyphForming { pub combine: CombineUpright, pub orientation: TextOrientation, pub trim: SpacingTrim }
pub struct FormRule { vertical: bool, combine: CombineUpright, orientation: TextOrientation, trim: SpacingTrim, em_bits: u32 }  // Copy + Eq。覚えの鍵
impl GlyphForming { pub fn rule(self, mode: WritingMode, em: f32) -> FormRule; }   // 横書きでは combine と orientation を既定にする

// form_plan.rs
pub(crate) enum Known { Full, Shown(usize) }     // 全文か、見えている字までか
pub(crate) enum Role { Plain, Standing, Lying, BlockHead { glyphs: usize, drawn: Arc<str> }, BlockRest }
pub(crate) struct TrimPlan { side: TrimSide, pair: bool, at_head: HeadTrim, at_end: bool }
pub(crate) struct GlyphPlan { role: Role, trim: TrimPlan }
pub(crate) struct FormPlan { glyphs: Vec<GlyphPlan>, tails: BTreeMap<usize, Vec<GlyphPlan>> }
pub(crate) fn form_plan(content: &ActorTextState, rule: FormRule, known: Known) -> FormPlan;
pub(crate) fn shown_count(arrived: &ActorTextState, full: Option<&ActorTextState>, visible: usize, rule: FormRule) -> usize;
```

字の大きさの比べ（8.5）では、既定の装飾の字は `em_bits`、ほかは `content.styles()` の大きさを使う。`em_bits` を鍵に入れるのは、既定の大きさが変わると比べの答えが変わるためである。

### 塊の決め方

縦書きだけで行う。`combined` の範囲はいつも塊にする。`digits N` では、次の順に数字の並びを決める。

1. 字の列を、`\n`・`\_l`・画像・タグの塊・`waits`・つなぎ目で分ける。印 `\![*]` は数字でない字なので、自然に区切れる。`Seam` の手前は `tail` をつないで数え、`tail` は `tails` の印に従う。
2. 半角の数字 1 字だけの項目が続く、いちばん長い範囲を並びにする（`1️⃣` は数字に数えない）。
3. 並びの中の隣り合う 2 字の間で、装飾の番号が違うか、選択肢・アンカーの範囲の端があれば、塊にしない。
4. 並びの隣が `,` か `.` で、そのすぐ向こうも同じ区切りの中の半角の数字なら、塊にしない。装飾の変わり目は 3.9 の区切りではないので、ここでは見ない。
5. 残った並びが N 桁以下なら塊にする。

`digits 2`・全文ありで追った例（`[ ]` が塊）:

| 入力 | 結果 | 決め手 |
|---|---|---|
| `12月3日` | `[12]月[3]日` | 1 桁も立つ |
| `2026/12/23` | `2026/[12]/[23]` | `/` は並びに入らない |
| `10,000`・`3.5`・`1.2.3` | どれも塊にしない | 両側が数字の `,` `.` 1 つ |
| `第1.`・`1,`（後ろに数字が無い） | `第[1].`・`[1],` | はさまれていない |
| `1,,2` | `[1],,[2]` | `,` が 2 つ |
| `1\w92` | `[12]` | 時間の待ちは無いものとして数える |
| `1\x[noclear]2`・`10\x[noclear],000` | `[1][2]`・`[10],000` | 利用者の待ちで区切る |
| `1\f[bold,1]2`・`1\_a[OnX]2\_a` | どちらも塊にしない | 見た目・範囲の端 |
| `10\f[bold,1],\f[bold,0]000` | 塊にしない | `,` の手前の装飾は区切りではない |
| `1\![text,combine-upright,2]3` | `[1][2][3]` | タグの塊で区切る |
| `%month`（12 月） | `[12]` | 展開した字は `Text` で届く |

`\C` の前後（縦書き・`digits 2`）:

| 前の台詞と切る時 | 残る字と `tail` | 足した字 | 結果 |
|---|---|---|---|
| `123`・`1` が見えた時 | `1` ＋ `23` | `4` | `1`（倒れたまま）`[4]`。長さは 3 と数える |
| `10,000`・`10` が見えた時 | `10` ＋ `,000` | `円` | `10円`（`10` は倒れたまま） |
| `12`・見え終えた後 | `12` ＋ 無し | `34` | `[12][34]`。つなぎ目をまたがない |
| `10`・見え終えた後 | `10` ＋ 無し | `,000` | `[10],000`。つなぎ目が区切りなので、はさまれていない |
| `12`・`1` の時刻だけ過ぎた時 | 残らない | `あ` | `あ`。塊は丸ごと消える（4.9） |
| 横書きで `[12]` のタグを `1` で切り、縦書きへ | `1` ＋ `2`（`Inside`） | — | `[1]`（4.12）。自動の `12` でも、長さを 2 と数えて `[1]` になる |

**全文が無いとき**は、数字の並びを見えている字（`Known::Shown`）だけで決める。`1` が見えたら `[1]`、`2` が見えたら `[12]`、`3` が見えたら 3 字とも倒れる。`,` の後に `0` が見えた時も、その場で決め直す。まだ見えていない字と塊を作らないので、見えた字を消さずに済む（4.7）。タグの塊は 1 つの合図で全部届くので、全文が無くても丸ごと待つ。

### 見える字の数

`shown_count` は、見える数 `visible` の境が塊の中に落ちたら塊の頭まで戻し、そうでなければ `visible` を返す。横書きでは、いつも `visible` を返す。

| 読む所 | 使い方 |
|---|---|
| `arrange_lines` | 配置へ渡す数。フレームの中で 1 回だけ求める |
| `frame_key` | `TextLayerRuntime::shown_glyphs_at(place, at)` を呼ぶ。配置の覚えの鍵になる |
| `refresh_shown_boxes`・`balloon_shown_glyphs` | 同じ関数。塊だけで始まる台詞では 0 になり、箱もバルーンも出ない（`balloon_visibility_phase.rs` は変えない） |
| `begin_append` | `fit_to_seen` で時刻をそろえた後の数を、場所ごとに求めて `apply_append_keeping` へ渡す。見せ終えた塊は残り、途中の塊は消える |
| `line_fades` | 配置の行から塊を知る（下の「フェードと動き」） |

- `shown_glyphs_at` は、場所の `layout_input` から書字方向・設定・字の大きさを、`lookahead.full_text` から全文を引く。箱は、中断などで隠れると登録が外れて `layout_input` を失うが、字は残り、`\C` の書き足しは登録し直しより先に届く。だから `layout_input` の無い箱では、登録を外しても残る `box_resolved` から引く。どちらにも無い場所だけ、時刻だけの数を返す。
- 境の手前の字がタグの塊の途中か半角の数字のときだけ全文を引く。ほかの字では 1 字を見るだけで返る。全文の最後の字まで見えていれば、全文を引かずに `visible` を返す。
- 字の増えないフレームでも呼ばれるので、答えを場所ごとに 1 つ覚える。鍵は、見える数・項目の数・`rewrites_at`・`lookahead_rev`・`FormRule` とする。当たったフレームでは、照合も確保もしない。
- `TextLayerState::visible_glyphs` は変えない（既存のテストが時刻だけの数として読む）。`apply_append` も残し、数を直さない `apply_append_keeping` として呼ぶ。
- **表示中に縦書きへ替わったとき**: 横書きで `1` だけ見えていた `[12]` は、縦書きでは `2` の時刻まで出ない。要件 4.13 のとおりである。横書きへ替われば、時刻どおり `1` が出る。
- 口パクの側は、`\C` のとき塊の 1 字目を「現れた字」として残す。文字の層と 1 字ずれるが、追記の始まりで両方とも字の間隔を頭から数え直すので、後の時刻は同じになる。

### 字の向き

- **立てる字**（`upright`）: 「`mixed` で倒れる字」のうち、下の「立てない字」を除いた物を `Standing` にする。かな・漢字・全角の括弧は `Plain` のままで、`mixed` と同じ描き方になる（7.5）。
- **倒す字**（`sideways`）: U+0020〜U+007E と、ラテン文字（U+00A0〜U+024F・U+1E00〜U+1EFF のうち、下の表で倒れる字）は `Plain` のままにする。`mixed` でもう倒れており、詰め（`kern`）と合字も残る。ほかの字は全部 `Lying` にする。
- 塊・印 `\![*]`・全角の空白は、どの値でも向きを変えない。半角の空白は `upright` でも今の幅を保つ（立てても見た目が無く、単語の間だけが広がるため）。

「`mixed` で倒れる字」は、Unicode 15.0 の Vertical_Orientation が `R` の字とする。`U`・`Tu`・`Tr` の範囲をつなぐと 89 個で、表はこれを持つ（この環境の perl の `Unicode::UCD` から取り出した。手順は `research.md` 11 節）。

| 立てない字 | 範囲 | 理由 |
|---|---|---|
| ダッシュ・リーダー・引用符・矢印・罫線 | U+2010〜2015、2018〜201F、2025、2026、2190〜21FF、2500〜257F | 日本語の書体が縦書き用の字形を持つ。倒した形が縦書き用の形と同じになるので、`mixed` のまま描けば 7.3 を満たす |
| 半角カナの `｢` `｣` `ｰ` | U+FF62・FF63・FF70 | 同上 |
| つながる文字 | アラビア・シリア・ターナ・ンコ・マンダ（U+0600〜08FF）、モンゴル（1800〜18AF）、パスパ（A840〜A87F）、表示形（FB50〜FDFF・FE70〜FEFC）、アドラム（1E900〜1E95F） | 1 字ずつ立てると字がつながらない |

表に無い字は、書体に縦書き用の字形があっても `Standing` にする。表の字の縦書き用の字形を書体が持たないときは、`mixed` と同じく、横書きの字形を時計回りに 90 度倒した形になる（向きの特別な処理は要らない）。

### 括弧の詰め

組は要件 8 の表の字を `match` で持つ。半角の開き括弧は `(` `[` `{` `｢` `⦅`、閉じ括弧は `)` `]` `}` `｣` `⦆` とする。塊の中の字・印・画像は組に入れず、隣に来たら「そのほかの字」として扱う。隣はつなぎ目を越えて見る。`\n`・`\_l`・画像は越えない。

| 組 | 計画で決まること（`pair`） | 配置で決まること |
|---|---|---|
| 開き | `trim-all`、または直前が 8.5 の字 | 行頭では `pair` を使わず、`trim-start`・`trim-all` なら詰める |
| 閉じ | `trim-all`、または直後が 8.5 の字 | 直後の字が同じ行に残るときだけ `pair` を使う。行末では収まらないときだけ詰める |
| 中点 | `trim-all` だけ（前後 4 分の 1 ずつ） | なし |

## 送り幅と配置（`layout_form.rs`・`layout_scan_typeset.rs`）

**役目**: 組み方ごとの送り幅を 1 つの関数で答え、詰めと塊を含めて字を置く。**要件**: 2.2, 2.3, 4.10, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 6.2, 6.6, 7.4, 7.6, 7.10, 8.2, 8.4, 8.5, 8.6, 8.7, 8.8, 8.11, 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7, 9.8, 12.1

```rust
// layout.rs の GlyphMetrics（どれも既定の中身つき。既存の実装とテストの測り手は変えない）
fn advance_lying(&self, text: &str, look: &TextLook) -> f32;      // 横組みの送り幅。既定は advance_styled
fn advance_standing(&self, text: &str, look: &TextLook) -> f32;   // 縦の送り幅。既定は look.height
fn can_trim(&self, text: &str, look: &TextLook, lying: bool) -> bool;  // 既定は「水」との差が height/100 以下か

// layout_form.rs
enum Edge { Head, Inner, End }      // 行頭 / 途中 / 行末に収める
struct FormWidth { before: f32, advance: f32 }   // before は手前から削る量
/// 送り幅を答えるただ 1 つの関数。next_stays は、直後の字が同じ行に残るか。
fn form_width(&self, at: GlyphAt, edge: Edge, next_stays: bool) -> FormWidth;

// layout_scan_typeset.rs
/// 位置と行の状態だけから答える。Scan を変えない。
fn decide(&self, plan: &TypesetPlan, at: GlyphAt, from: LineSpot) -> Decision;   // { feed, reserve }
// layout_line_ops.rs
struct UnitExtent { before_last: f32, end: f32, end_trimmed: f32 }
```

**送り幅**（`base` は組み方の元の幅）:

| 組み方 | `base` |
|---|---|
| `Plain` | 今と同じ `glyph_style_advance` |
| `Standing`・`Lying` | `advance_standing`・`advance_lying` |
| `BlockHead`・`BlockRest` | 字の大きさ・0 |

詰めは `base` から引く。開きと閉じは `base/2`、中点は前後に `base/4` ずつで、`can_trim` が偽なら 0 とする。墨の位置を動かすのは `before`（開きと中点）だけである。

### 判定の順

`limit` は折り返し基準と絶対上限の近い方、`p` は今の位置とする。`text-typesetting` の流れ図の「入る」を次のように広げる。

- **単位・文節が入る**: `end <= limit`、`end_trimmed <= limit`、または `hang` で `before_last <= limit` かつ `end_trimmed <= hard`。`end_trimmed` は、最後の字が詰められる「閉じ」ならその字を半分にした遠端で、ほかは `end` と同じである。
- 遠端は、行頭から測るときは始めの字を `Edge::Head`、今の位置から測るときは `Edge::Inner` で足す。ただし行が空なら（台詞の先頭・`\n`・`\_l` の直後）、今の位置から測るときも `Edge::Head` にする。単位の中の隣り合う字は同じ行に残るものとして足す。
- **1 字ずつ置くとき**は、「閉じ」を半分の幅で比べる。

「閉じ」を置く幅は、上から順に当てて決める。

| 順 | 条件 | 幅 | `line_full` |
|---|---|---|---|
| 1 | `trim-all` | 半分 | — |
| 2 | `pair` で、`decide(次の字, p + 半分)` が「行を送らない」 | 半分 | — |
| 3 | `p + 全部 <= limit` | 全部 | — |
| 4 | `p + 半分 <= limit` | 半分（9.1） | 立てる |
| 5 | ぶら下げの条件を満たす | 半分（9.3） | — |
| 6 | 行頭の 1 字 | 全部 | — |

- 順 4 が起きるのは、単位の最後の字か、長すぎる単位を 1 字ずつ置くときだけで、どちらも直後で行を分けてよい。
- 順 2 が次の字の行き先を先に聞くのは、詰めるのが「同じ行で隣り合う 2 字」に限られるためである。1 字ずつの比べは半分の幅で行い、次の次の字を見ないので、問いは 1 段で終わる。`decide` は項目の列と計画だけを読み、見える字の数を読まない。
- つなぎ目の直前の字では、直後の字を「足した字」とし、無ければ「隣なし」とする。その字を置くかどうかの判定は、`tail` をつないだ計画のまま行う。
- **塊の 2 字目以降**（`BlockRest`）は、空文字・送り幅 0 の字として今の行の末尾に足し、③' を通さない。③' を通すと、行頭の塊が上限を超えたときに 2 字目だけが次の行へ送られる。表示しない空白と同じ枝を使い、`line_full` には触れない。
- 塊は、単位の途中でも 1 字として置く。だから長すぎる並びでも塊は割れない（5.6）。

### 塊の切れ目（`typeset_plan.rs`）

- `collect_run` は、塊の始めの字と終わりの字の `CharTraits` をそのまま使い、塊の中の間に「切らない」印を付ける。`anywhere` でも同じにする。塊の端の半角の空白は描かないので、その位置の分類は、いちばん近い描く字の物にする。
- 塊の字は空白として消さず、`hang` の対象にもしない（5.7）。
- 文節の境は、`run_starts` の答えが塊の中に落ちたら塊の直後へ移し、その後で今の移動の決まりを当てる。`anywhere` でも、塊の直後へ移すことだけは行う。
- 向きと詰めは `CharTraits` に影響しない（7.10・8.11）。

### 手で追った例

幅は全角を 1 とし、断りの無いものは `line_break,normal`・ぶら下げなし。`/` は行の境。使い捨ての Python のモデルの出力である（塊の行は手で追った）。

| 場合 | 入力・`limit`（上限） | 結果 |
|---|---|---|
| 閉じ＋開き・`normal` | `あ」「い` | `「` が 2.0 から幅 0.5、`い` は 2.5 から |
| 閉じ＋閉じ・`normal` | `あ」、い` | `」` が幅 0.5、`、` は 1.5 から |
| かなの前・`normal` と `trim-all` | `「」っ` | `っ` は 2.0 から。`trim-all` では 1.0 から |
| 行頭・`trim-start` | `「（あ）」` | `「` `（` が 0.5 ずつ、`あ` は 1.0 から |
| 行末・`normal` | `あい」うえ`・2.5 | `あい」`/`うえ`（`」` は幅 0.5） |
| 行末の余り・`normal` | `あい」iう`・2.75 | `あい」`/`iう`（空きが 0.25 残っても `i` を続けない） |
| 詰めても入らない・`normal` | `あい」うえ`・2.25 | `あ`/`い」`/`うえ`（`」` は幅 1） |
| 組だが行が分かれる・`normal` | `あ」「いう`・2 | `あ」`/`「い`/`う`（`」` も `「` も幅 1） |
| `anywhere`・`normal` | `あい」、う`・2.75 と 3 | `あい」`/`、う`。3 なら `あい」、`/`う`（`」` `、` は 0.5 ずつ） |
| ぶら下げ・`normal` | `あい。うえ`・2（2.5） | `あい。`/`うえ`（`。` は幅 0.5）。上限が 2.25 なら `あ`/`い。`/`うえ` |
| 行頭に来ない塊 | `やった[!?]`・3 | `やっ`/`た[!?]` |
| 塊と 1 行に入らない並び | `abc[12]`・1.5・上限 1.5 | `abc`/`[12]`（塊は割れない） |

つなぎ目:

| 残った字 ＋ `tail` | 足した字・`limit` | 結果 |
|---|---|---|
| `あ」` ＋ `う` | `、い` | `」` の幅だけが 0.5 になり、`、` は 1.5 から。`」` の墨は動かない |
| `あ」` ＋ `「う` | `い` | `い` は 2.0 から |
| `あい」` ＋ `、` | `う`・2.5・`anywhere` | `あい」`/`う`。幅を戻すと 3.0 になるので詰めたままにする |

### 見えている字が動かない理由

字の位置を決めるのは、手前の字の幅・行の境・自分の `before` の 3 つである。

1. **見える字が増えたとき**: 計画も `decide` も全文と `tail` だけから決まり、見える数を読まない。見える数は、どこまで置くかだけを決める。
2. **`\C` で切ったとき**: 残った字の行は `tail` をつないだ計画で決まるので、切る前と同じになる。`before` は直前の字と行頭かどうかだけで決まる。切ると変わりうるのは最後に残った「閉じ」の幅だけで、その字の墨は動かず、位置が変わるのは足した字である。
3. 塊は `shown_count` で丸ごと残るか消える。残った数字の長さは、切る前の長さで数える。

モデルに乱数の台詞 15 万本を流し、900,411 通りの切り方と書き足しで確かめた。残った字の行・位置・墨のずれが変わった例、同じ行の組の詰めを間違えた例、上限を超えた例は、どれも 0 件だった。③' が働いた例も 0 件である。ただし、塊・長すぎる英数字の並び・切れ目で消す空白と、詰めとの組み合わせは、このモデルに入っていない。製品のコードではないので、同じ確かめを Rust のテストに移す。

## 値と警告（`glyph_form.rs`・`areka-parsers`）

**役目**: キーの生の値を写し、値の型へ解き、読めない値を 1 件だけ知らせる。**要件**: 3.1, 3.2, 7.1, 8.1, 8.2, 10.1, 10.2, 10.3, 10.4, 10.5, 10.7

```rust
// areka-parsers: balloon/glyph_form_keys.rs
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GlyphFormKeys { pub combine_upright: Option<String>, pub orientation: Option<String>, pub spacing_trim: Option<String> }
// BalloonModel
fn with_glyph_form_keys(self, keys: GlyphFormKeys) -> Self;   fn glyph_form_keys(&self) -> &GlyphFormKeys;

// glyph_form.rs
pub enum CombineUpright { None /* 既定 */, Digits(DigitLimit /* 2〜4 */) }
pub enum TextOrientation { Mixed /* 既定 */, Upright, Sideways }
pub enum SpacingTrim { SpaceAll /* 既定 */, Normal, TrimStart, TrimAll }
impl GlyphForming { pub fn resolve(model: &BalloonModel) -> GlyphForming; }   // 記録しない
pub(crate) fn note_forming_declarations(model: &BalloonModel, previous: Option<&GlyphFormKeys>);
```

- 語は完全一致で照らす。`digits 2` は空白 1 つを含む 1 つの語として照らすので、`digits  2` は読めない値になる。値の前後の空白は、読み手が先に落とす。
- 3 つのキーは同じ 1 枚の表から引くので、2 層の合わせと箱の `balloon.*`ブレスは `line_break` と同じ優先順になる。片方の層に 1 つだけ書いたキーも、キーごとに勝つ。
- 警告の出し方は `note_typesetting_declarations` と同じ形にする。前が無いか生の値が違うときに、キーごとに 1 件出す。呼ぶのは `remember_inputs`（本体側・相方側）と `set_box_layout`（箱）の 2 か所で、合わせて 3 キー × 3 つの場所になる。前の宣言は、同 spec が作る 1 つの組に入れる。
- 横書きで効かないキーが書かれていても、読める値なら警告しない（3.11・7.11）。
- `ResolvedBalloonText` の欄 `forming` は `PartialEq` で比べられる。値が変わると配置の覚え（`FrameMemo`）が外れ、並べ直す（10.6・2.11）。

## 全文への接続（`actor_arrange.rs`・`lookahead.rs`）

**役目**: 今の経路か計画を通す経路かを選び、全文があれば全文で計画する。**要件**: 2.10, 2.11, 4.6, 4.7, 9.4, 9.5, 10.3, 10.6, 10.7, 12.1

`arrange_lines` は、次のどれかなら `WrapPlan::Typeset` を通す。どれでもなければ今の場合分けのままにする。

- `text-typesetting` の設定が既定でない。
- `text_spacing_trim` が `space-all` でない。
- 縦書きで、`digits N` か、`mixed` でない `text_orientation` が書かれている。
- 縦書きで、区間の全文（無ければ届いた字）にタグの塊がある。

`line_break` が `anywhere` の `Typeset` が今の 2 つの計画と同じ行になることは、`text-typesetting` がモデルで差 0 と確かめている。だから、塊のある台詞でも塊の無い行は変わらない。

`typeset_basis` の引数と答えは変えない。鍵 `TypesetRule` に `forms` が入るので、向きや設定が変わると計画を作り直す。全文が無いときは、`formed_plan` を `Known::Shown(visible)` で毎回作る。食い違いの警告は同 spec の 1 件で足りるので、足さない。

## 測る側（`draw_metrics.rs`・`glyph_run_probe.rs`）

**役目**: 横組みの幅・縦の送り幅・倒した字の基線を、書体から答える。**要件**: 7.4, 7.6, 8.8, 9.2

- **横組みの幅**: `DWriteMetrics` が、同じ書体と台帳で横書き用の計測器を 1 つ、初めて要るときに作って持つ。測りの条件（`ProbeCond`）には書字方向が入っているので、控えは混ざらない。鍵を変えずに済む。
- **縦の送り幅**: 横組みの 1 字を `Draw` に通し、走りの書体の顔と字形の番号を受け取る。顔が縦の寸を持てば `advanceHeight`、持たなければ字の大きさを答える。測った値は、見た目と字ごとに台詞のあいだ覚える。
- **倒した字の基線**: 縦書きの行の設定で `A` を 1 字組み、走りの原点を読む。行の左の辺からの距離を字の大きさで割った比 `b` を、書体の顔ごとに覚える。測れなければ `warn` を 1 件残して 0.12（游ゴシックの実測）を使う。
- **詰めてよいか**: 既定の答えは「水」との比べだけである。詰めると墨が重なる書体が見つかったら、`DWriteMetrics` の `can_trim` にインクの測りを足す（8.8 の後半）。

足す束縛: `IDWriteFontFace::GetDesignGlyphMetrics`、`IDWriteFontFace1::HasVerticalGlyphMetrics`、`DWRITE_GLYPH_METRICS`、`IDWriteTextLayout::GetDrawingEffect`。指示書に名前を足して作り直す。

## 重ねの描き（`viewbox_draw_form.rs`）

**役目**: 空けた位置に、横組みの小さな TextLayout を変換して重ねる。詰めた字の字間を行に付ける。**要件**: 2.1, 2.3, 2.4, 2.5, 2.7, 2.8, 2.9, 4.5, 6.1, 6.2, 6.3, 6.4, 6.5, 6.7, 7.2, 7.3, 7.6, 7.8, 8.4

```rust
// glyph_form.rs
pub struct GlyphForm { pub overlay: Option<Overlay>, pub before: f32 }
pub struct Overlay { pub text: Arc<str>, pub facing: Facing }
pub enum Facing { Combined { glyphs: usize }, Standing, Lying }

// viewbox_draw_form.rs
pub(super) struct OverlayDraw { layout: IDWriteTextLayout, place: Matrix3x2, position: u32, ink: D2D_RECT_F, color_em: f32 }
```

**行の側**: 重ねる字の `PositionedGlyph::text` は全角の空白になる。フォントの範囲指定の後に、`form` のある字ごとに、前側の字間を `−before`、後ろ側を「`advance` −（クラスタの幅 − `before`）」にする。重ねる空白も詰めた括弧も同じ式で、行の中の幅が配置の送り幅と一致する。

**重ねの側**: 小さな TextLayout は、その字の見た目（書体・大きさ・太字・斜体）の書式で横組みに作る。下線と打ち消し線は付けない。線は行の側の空白に引かれ、前後の字とつながる（6.3・6.4）。

- 塊の中身 `Overlay::text` は、計画が作った `drawn` を使う。両端の半角の空白を除き、残りが 2 字以上なら U+FF01〜U+FF5E を U+0021〜U+007E に替えた文字列である。1 字だけの全角の字（`Ａ`）は替えない。
- 選択肢やアンカーの引数は状態の題から作るので、置き換えの影響を受けない（6.5）。

**置く所**: `W` は列の幅、`p` は字の行内の位置、`s` は字の大きさ、`a` は送り幅、`w`・`y0` は小さな TextLayout の幅と基線、`b` は上の比とする。小さな TextLayout の点 `(x, y)` を次へ写す。

| 種類 | 写した先 | 意味 |
|---|---|---|
| 塊 | `( W/2 + c·(x − w/2),  p + (1−b)·s + (y − y0) )`、`c = min(1, s/w)` | 横だけ縮める。字の枠の下辺が基線の `b·s` 下に来るので、漢字の枠と中央が重なる |
| 立てる | `( W/2 + (x − w/2),  p + (a−s)/2 + (1−b)·s + (y − y0) )` | 縮めない |
| 倒す | `( W/2 − s/2 + b·s − (y − y0),  p − before + x )` | 時計回りに 90 度。基線は `mixed` の英字と同じ線になる |

例（游ゴシック 20px・列の幅 20・`b` = 0.12）: `12` の幅が 22px なら `c` = 0.909 になり、基線は塊の上端から 17.6px に来る。

**色と途中の字**: 描くたびに、行の TextLayout の空白の位置から `GetDrawingEffect` で筆を読み、小さな TextLayout に差してから、今の受け手（`draw_layout_as`・`draw_layout_split_at`）に「写しの行列 × 今の変換」を渡して描く。装飾の色・強調の色・見分けの筆がそのまま効き、色つきの字形も今の道で描ける。描いた後は効果を外し、DC の変換を戻す。描く順は「帯 → 行の字 → 重ね → 線 → 印」とする。`bake_tile`・`bake_fade_tile` は、行の字を描いた直後に同じ関数を呼ぶ。

**数え入れ**:

- はみ出し: 小さな TextLayout のインクを写した矩形で、行の `LineOverhang` を広げる。行の範囲が広がるので、墨は切れない。
- 動く字の枠: `glyph_pictures` が、同じ筆の重ねのインクを字のインクに足す。
- 絵の形の字形: 小さな TextLayout も `draws_bitmap_glyphs` で見て、行の答えと合わせる。

**覚え**:

- 行の TextLayout の鍵に、`form` のある字の番号と `GlyphForm`・送り幅の列を足す。空白だけでは `12` と `34` を見分けられないためである。`form` の無い行は空の列になり、今と同じに当たる。
- `form` のある行は、装飾が無くても `line_layout` の短い道を通さない。
- 小さな TextLayout は「文字列・見た目」を鍵に、描き手ごとに覚える。書式が変わったときと、台詞の終わりの片付け（`shrink_talk_work`）で捨てる。
- 拡大率は変換に入るだけなので、鍵に入れない。

**フェードと動き**（`actor_fade.rs`）: 塊の頭の `Facing::Combined { glyphs }` から塊の最後の番号を求め、最後の字の不透明度・動き・経過を頭の字に付ける。頭と途中の字は飛ばす。動きの中心は頭の字の送り幅（1 字分）から出るので、正方形の中央になる。

**ほかの読み手**: 押せる範囲と帯は `inline_pos` と `advance` から出るので、塊では 1 字分の正方形の全部になる。空文字の字の扱いは `text-typesetting` が用意する。`dump_balloon` は画面と同じ描き手を通る。

**詰めの重なり**: 倒した字（`Lying`）の詰めは、重ねる位置を `before` だけ手前へずらす。ずらした先は元の空きなので、墨は欠けない。

## Windows でしか確かめられない値

最初のタスクで測る。**骨組みを変える値は無い**。位置と送り幅は純粋層が決め、外れたときに替えるのは表に書いた 1 か所だけである。

| 番号 | 測る事 | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| M1 | 前側の負の字間で、墨が手前へ寄り、送り幅が減るか（横書き・2 つの縦書き） | そうなる。後ろ側の負の値は、横書きで効くことを既存のテストが見ている | `viewbox_draw_form.rs`: その字を、行と同じ向きの 1 字の重ねに替え、`before` だけずらす |
| M2 | 後ろ側の字間で、全角の空白を任意の幅にできるか（縦書き） | できる | 同: 字間を付けず、行の字の位置を `MarkShift` と同じ道で配置の位置へ直す |
| M3 | 半角の字の縦の送り幅（游ゴシック・ＭＳ ゴシック・メイリオ） | 字の大きさと同じ | `advance_standing`。0 か 2 倍を超える値なら、字の大きさにする |
| M4 | `mixed` で倒れる字の一覧と、立てない字が縦書き用の字形を持つか | Unicode の `R` と同じ。持つ | `orientation_table.rs` の表 |
| M5 | 倒した「あ」の基線が、隣の `A` とそろうか。塊の墨の中心 | そろう。15% 以内 | 比 `b` の求め方 |
| M6 | 行末の全角の空白に、下線と打ち消し線が引かれるか | 引かれる | 同じ行の線を、塊の送り幅まで延ばす片を足す |
| M7 | 縮めた塊が読めるか（3 桁・4 桁・大きさ 12 と 20） | 読める | 要件 2.4・2.6 を直す |
| M8 | 詰めると墨が隣に重なる書体・太字 | 主な書体では無い | `can_trim` にインクの測りを足す |
| M9 | `sideways` の 400 字の台詞で、重ねの作成と描きの時間 | 気にならない | 小さな TextLayout の覚えを場所をまたいで共有する |

`areka-emo-text` はこの環境で組み立てられないので、始める前に Windows で今のテストを 1 回通し、基準の結果を取る。

## 着地の順と重なり

`text-typesetting` は先に着地している前提である。ほかは順を決めない。**後に着地する方**がすることを書く。

| spec | 後に着地する方がすること |
|---|---|
| `balloon-inline-image` | 本 spec が後なら、`form_plan` と `state_form_marks` が番号を `takes_ordinal` で数え、画像を区切りにする。同 spec が後なら、`form_plan` の場合分けに画像の腕を足す（`_` を書かないので、コンパイルが止まる）。同 spec の「後の spec が従う決まり」3 への答え: 項目の種類は足さない。塊の字はひと続きを終わらせない。`\C` で切れる単位は、縦書きでは塊・横書きでは 1 字。`tail` には字のまま入り、塊の印は `FormMarks` が持つ |
| `check-script-arg-checks` | 本 spec が後なら、同 spec の `command_faults` に 1 腕と、文書 ⑶ の表に 2 行を足す。本 spec が先なら、`ArgumentsRefused`・`ArgumentsPartlyIgnored` を同じ名前・文面で `strict.rs` に足し、`compile_strict` と `check_script` が読み手の答えから点を作る。同 spec はそれを自分の `command_args` に移す |
| `script-impact-tiers` | `IMPACT_ROWS` に `text,combine-upright` の行を「低」で足す |
| `balloon-break-position` | `glyphs_of` が、読み手の `text` を `clusters` で数えて返す。本 spec の後は `text` の字の数だけ進む |
| `click-wait-tag` | `TextLayerState::apply_cue` に「入る」の印（`WaitMark::Enter`）を読む腕を足し、そこから `mark_user_wait` を呼んで `#[cfg(test)]` を外す。`WaitMarks` からは呼ばない。空回しと届いた側で `waits` が一致するテストを足す。同 spec の `ClearPage` の腕が `clear_content` を呼べば、塊の控えも消える |
| `range-choice-tag` | 範囲の選択肢の中のタグの塊について、押せる範囲・題・引数の統合テストを足す（6.1・6.5）。コードの変更は要らない |
| `backlog-canon-store` | `\![text,combine-upright,12]` の `12` が台詞の字として貯まるテストを足す（11.4）。コードの変更は要らない |
| `emo-text-color-glyph-reuse` | 重ねの描きの呼び出しを、新しい引数に合わせて「使い回さない」で渡す |
| `balloon-markers` | `bake_tile` から切り出す `draw_line_text` の直後で、重ねを描く |
| `choice-marker-styling` | 強調の筆が `SetDrawingEffect` で差されることを確かめる。重ねはそこから筆を読む |

`viewbox_draw_record.rs`・`viewbox_draw_render.rs` を変える 4 つの spec とは、同時に実装しない。

`text-typesetting` の「後の spec が使う口」の 5 つへの答え: ①ひと続きを終わらせない。②前は始めの字、後ろは終わりの字の分類。③中では切らない。④`tail` の型は変えず、印は `FormMarks`。⑤幅は `form_width`。

## Error Handling

- 読めないキーの値: 既定の値で続け、`warn!` に値を入れる。
- 使えないタグの引数: 台本の再生を続け、`warn!` を 1 件残す。
- 全文が無い・食い違う: 見えている数字だけで塊を決める。記録は `text-typesetting` の 1 件に任せる。
- 小さな TextLayout の生成・描画の失敗: 今の行の描きと同じく `error!` を残し、その行のフレームを見送る。
- 計画に無い番号（起こらない想定）: 普通の字として、今の幅で置く。

## §8 に書くこと（`doc/compat-architecture.md`）

1 行を足し、値・既定・読めない値の扱い・`\C` の扱い・「areka 独自の語なので、ほかのベースウェアでは字が出ない恐れがある」ことと、CSS との違いを書く。

| CSS との違い | 理由 |
|---|---|
| 書体の半角・3 分の 1 幅の字形を使わず、横だけ縮める（決定 1） | 書体によって見た目が変わらない |
| `10,000`・`3.5` の数字を組まない（決定 7） | 1 か所だけ止める手段が台本に無い |
| 詰めの値は 4 つで、`trim-both`・`auto` は受けない（決定 9） | 行末は `normal` の「収まらないときだけ」で足りる |
| `text_combine_upright` に `all` を書けない（決定 12） | 行の字が全部 1 字分に縮む |
| タグの中の `%` の変数を展開しない（決定 13）。数字の変数には `text_combine_upright` を使う | ほかの `\!` のタグの引数と同じにする |
| `\C` のつなぎ目と、`\x` などの待ちで、数字の並びを区切る | 見えている字を動かさない・押されるまで字を隠さない |
| `upright` で立てない字を固定の表で決める（決定 14） | 書体ごとに字の向きが変わらない |
| `upright` でも半角の空白の幅を広げない（決定 14） | 英単語の間が広がりすぎる |
| 塊の両端の半角の空白を描かず、2 字以上の塊では全角の英数字を半角の形で並べる | CSS では、空白の扱いは別のプロパティ、全角の置き換えは `text-transform` との組み合わせの話である |
| 詰めで動くのは後ろの字だけにする（決定 10） | 1 字ずつの表示の途中で字を動かさない |

「予約だけ」とする記述は、§8 には今は無く、`writing.rs` の定数と説明にある。両方とも消す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7 | タグの読み・警告 | タグの読み取り | `read_combine_upright` | 合図＋`Text` |
| 2.2, 2.3 | 1 字分の送り幅・列の幅 | 送り幅と配置 | `form_width`・行の丈は字の大きさ | — |
| 2.7, 2.8 | 半角の形・端の空白 | 計画・重ねの描き | `BlockHead::drawn` | — |
| 2.1, 2.4, 2.5, 2.6, 2.9 | 中央・縮め・見た目 | 重ねの描き | 塊の写し・`GetDrawingEffect` | 置く所 |
| 2.10, 2.11, 4.4, 10.6 | 横書き・切り替え | 計画・全文への接続 | `GlyphForming::rule`・`FormRule`（鍵） | — |
| 3.7, 3.8, 3.9 | 区切り | 計画・塊の控え | `TailMark`・`mark_user_wait` | 塊の決め方 1・3 |
| 3.3, 3.4, 3.5, 3.6, 3.10 | 数字の並び | 計画 | `form_plan`・展開した `Text`（既存） | 塊の決め方 |
| 4.1, 4.2 | 塊は一度に現れる | 見える字の数 | `shown_count` | 6 か所の表 |
| 4.3 | 後ろの時刻・口パク | タグの読み取り | `text_playback_duration` | — |
| 4.5 | 現れ方 | 重ねの描き（フェードと動き） | `line_fades` | — |
| 4.13 | 表示中に縦書きへ替わる | 見える字の数 | `shown_count` | 6 か所の表の下 |
| 4.8, 4.9, 4.10, 4.11, 4.12 | つなぎ目 | 見える字の数・塊の控え | `apply_append_keeping`・`tails` | `\C` の表 |
| 5.1, 5.3, 5.4, 5.5 | 塊の切れ目 | 塊の切れ目 | `collect_run` | — |
| 6.1, 6.2 | 押せる範囲・帯・下線 | 重ねの描き（ほかの読み手） | `annotate_lines`（既存） | — |
| 5.2, 5.6, 5.7, 6.6 | 送る・割らない・ぶら下げない・スクロール | 送り幅と配置 | `decide`・`BlockRest`・`visible_window`（既存） | 判定の順 |
| 6.3, 6.4, 6.5, 6.7 | 線・引数・`dump_balloon` | 重ねの描き | 行の空白の線・`ChoiceSpan::label`（既存）・同じ描き手 | — |
| 7.2 | `mixed` は今と同じ | 重ねの描き・計画 | `Role::Plain`・書式を変えない | — |
| 7.3, 7.5, 7.7 | 立てる字 | 計画・重ねの描き | `Role::Standing`・表 | 置く所 |
| 7.6 | 倒す字 | 計画・測る側・重ねの描き | `Role::Lying`・`advance_lying` | 置く所 |
| 7.8, 7.9, 7.10 | 塊・印・画像の向き、切れ目 | 計画・塊の切れ目 | `Role` の決め方・`CharTraits` に向きが無い | — |
| 3.11, 7.11 | 横書きでは働かない | 計画・値と警告 | `GlyphForming::rule` | — |
| 3.1, 3.2, 7.1, 8.1, 8.2 | 3 つのキーの値と既定 | 値と警告・全文への接続 | `CombineUpright`・`TextOrientation`・`SpacingTrim` | — |
| 8.4 | 空きだけを取る | 送り幅と配置・重ねの描き | `FormWidth`・字間 | — |
| 8.3, 8.5, 8.6, 8.9, 8.10, 8.11 | 隣との組・3 方向・設定の独立 | 計画・送り幅と配置 | `TrimPlan` | 判定の順 2 |
| 7.4, 8.8 | 縦の送り幅・詰めない字 | 測る側 | `advance_standing`・`can_trim` | — |
| 8.7, 9.1, 9.3 | 行頭・行末・ぶら下げ | 送り幅と配置 | `Edge::Head`・`end_trimmed`・`line_full` | 判定の順 3〜5 |
| 4.6, 4.7, 9.4, 9.5 | 分かれて届く・全文なし | 計画・全文への接続 | `Known`・`typeset_basis` | — |
| 9.6, 9.7 | つなぎ目 | 送り幅と配置 | `next_stays`・`tails` | つなぎ目の表 |
| 9.2, 9.8 | 判定と描画が同じ幅・時刻を変えない | 送り幅と配置・重ねの描き | `form_width`・`RevealSchedule` を触らない | — |
| 10.1, 10.2, 10.3, 10.4, 10.5, 10.7 | 読む場所・独立・警告 | 値と警告 | `GlyphFormKeys`・`note_forming_declarations` | — |
| 1.8, 11.1, 11.2, 11.3 | ほかの `\![text,…]`・引数の診断 | タグの読み取り・受け手の表 | `(text, combine-upright)` の行・`ArgumentsRefused`・`ArgumentsPartlyIgnored` | — |
| 1.9, 11.4 | 字の行き先・バックログ | 塊の控え・タグの読み取り | `CueCommand::Text`（既存の宛先） | — |
| 12.1, 12.2 | 既定と既存のテストの維持 | 全文への接続 | 今の経路・変えない形 | — |
| 12.3, 12.4, 12.5, 12.6 | 決定論と画素のテスト | Testing Strategy | `FixedMetrics`・`assert_real_font_present` | — |
| 12.7, 12.8, 12.9 | 同梱に書かない・§8・実機の記録 | Out of Boundary・§8 に書くこと・実機 | `verification/real-machine.md` | — |

## Testing Strategy

字幅は `FixedMetrics`（半角は 0.5 字・全角は 1 字）を使う。

### Unit Tests

- `text_tag_tests`・`compile_text_tag_tests`: 囲み・空・空白だけ・余り・大文字（1.1〜1.5）。`あ\![text,combine-upright,12]い` の合図の時刻が `あ12い` と同じこと（4.3）。警告の件数と、`surface_follows` の答え。
- `glyph_form_tests`・`glyph_form_keys_tests`: 3 つのキーの受け付ける値と、10.4 が挙げる読めない値の全部。2 層の後勝ちとブレスの本体（10.2）。
- `orientation_table_tests`: `A`・`…`・`—`・`ｱ`・`あ`・`「`・アラビア文字・半角の空白の答え（7.3・7.5）。範囲が昇順で重ならないこと。
- `form_plan_tests`: 「塊の決め方」の 2 つの表の全部。開き・閉じ・中点の全部の字と、8.5 の組の全部（大きさが同じ・大きい・小さい）。全文なしで 1 字ずつ見せ、見えた字が減らないこと（4.7）。
- `state_form_marks_tests`: 印の直後が `Text` でないとき・`\c`・箱への切り替え。`mark_user_wait` が全部の場所に付くこと（3.9）。空回しとの一致。つなぎ目が 2 つ以上。`\C` の後に、残す数より後ろの `waits`・`tails` が残らないこと。
- `layout_form_block_tests`: 5.1〜5.7 を 3 つの書字方向で。行頭の塊が上限を超えても 2 字目が離れないこと。横書きで、タグのある列と無い列の行が等しいこと（2.10）。
- `layout_form_trim_tests`: 「手で追った例」の全部を 3 つの書字方向で。幅が「水」と違う字を返す測り手で、詰めないこと（8.8）。設定の組み合わせ（8.11）。
- `layout_form_seam_tests`: つなぎ目を塊の前・途中・ちょうど・後と、括弧の連続の途中に置く（12.4）。台詞・切る位置・足す字・幅・設定の全数で（塊・長すぎる英数字の並び・切れ目で消す空白と、詰めとの組み合わせを含む）、残った字の行・位置・`before`・塊かどうかが変わらないこと。

### Integration Tests

- `actor_form_tests`: 塊で始まる台詞で、`balloon_shown_glyphs` と箱の写しが塊の時刻まで 0 のこと（4.2）。`1\w92` を分かれて届く形で流し、`1` が単独で見えないこと（4.6）。`\C` を塊の途中・ちょうどの時刻・遅れたフレームで当てること（4.8・4.9）。縦書きの箱で、塊の途中で中断して隠した後に `\C` で書き足すと、塊が残らないこと（4.9）。縦書きの `digits` で、字の増えないフレームが確保をしないこと。表示中の縦書きと横書きの切り替え（2.11）。設定だけの変更（10.6）。本体側・相方側・箱を違う設定で同時に流すこと（10.3）。
- 同じファイル: アンカーの中の塊の範囲と当たり（6.1）、題（6.5）、塊のフェードと跳ね（4.5）、行が増えたときのスクロール（6.6）。
- `actor_form_warn_tests`: 装着・同じ値での付け直し・別の読めない値・箱で、3 つのキーの件数を確かめる（10.4・10.5）。

### Pixel Tests（Windows・游ゴシックが無ければ失敗）

- `text_combine_readback_test`: `12`・`123`・`!?` の墨が正方形に収まり、中心の差が 15% 以内（12.5）。塊の下線が前後とつながる 1 本であること（6.3）。強調の色・途中のフェード・拡大率 1.5 で墨が欠けないこと。
- `text_orientation_trim_readback_test`: 3 つの向きで `A` と「あ」の墨の縦横比（12.5）。倒した「あ」と `A` の基線（M5）。詰めた `「` `」` `、` の墨の面積が、詰めない時と同じこと（8.4）。横書きと 2 つの縦書きで行う。
- 既定のバルーンの画素が変わらないことは、既存の画素のテストが見る（12.1）。

### 実機

`verification/` に置いた縦書きの定義で、要件 12.9 を確かめる。`「」っ` の空きは、`space-all` で約 15px、`trim-all` で約 5px になる見込みである（`」` の後ろの半字分 10px が取れる）。

## タスクの見積もり

合計 **29**。内訳: 測りと束縛 2、キーの読み取り 2、タグと検査 2、状態の控え 2、計画 4（向きの表・数字の塊・括弧の組・単位と文節への反映）、配置 3（送り幅と塊・詰めの判定・つなぎ目の全数検査）、測る側 1、描画 4（字間と行の鍵・重ねの部品・記録への結線・途中の字への結線）、結線 4（経路と全文・見える数の読み手・`\C` で残す数・フェードと動き）、仕上げ 5（統合テスト・画素のテスト 2・§8 と予約の片付け・実機）。

上限の 30 に収まるので、分けない。タスクを書く段で 30 を超えたら、要件 8・9（括弧の詰め）を切り出す。境は `form_plan` の `TrimPlan`・`end_trimmed`・字間で、約 9 タスクになる。

## 次の棚卸へ渡すこと

そのまま貼れる文で書く。

- **`text-ruby`**: 「`text-combine-upright` の設計が `main` に在る。親文字とルビの中に縦中横を使えるかを決めること。字間は、同 spec の `form_width`（`layout_form.rs`）が返す送り幅に、塊を 1 字として 1 回だけ足す。塊の 2 字目以降は送り幅 0 の字なので、字間を足さない。親文字の途中でつなぎ目が切れるときの印は、`Seam.tail` の型を広げずに `FormMarks` と同じ形の列で持てる。」
- **`text-align-shadow-canon`**: 「影は、行の字と同じ順で `viewbox_draw_form.rs` の重ねにも付ける。重ねは `LineDraw::overlays` に、写しの行列とインクの矩形を持つ。影の分だけ、行の範囲の広がりにもこの矩形を足すこと。」
- **`range-choice-tag`**: 「`text-combine-upright` より後に着地するなら、範囲の選択肢の中に `\![text,combine-upright,12]` を置き、1 字分の正方形の全部が押せることと、題と引数に `12` が入ることのテストを足す。先に着地するなら、`text-combine-upright` が足す。」
- **`backlog-canon-store`**: 「`text-combine-upright` より後に着地するなら、`\![text,combine-upright,12]` の `12` が台詞の字として貯まるテストを足す。字は `CueCommand::Text` で届くので、コードの変更は要らない。」
- **`click-wait-tag`**: 「`text-combine-upright` より後に着地するなら、`TextLayerState::apply_cue`（`state.rs`）に「入る」の印（`WaitMark::Enter`）を読む腕を足し、そこから `mark_user_wait` を呼んで、その関数の `#[cfg(test)]` を外す。`WaitMarks` からは呼ばない（空回しに印が付かず、全文を使えなくなる）。空回しと届いた側で控えが一致するテストも足す。呼ばないと、縦書きの `digits` で `1\x[noclear]2` の `1` が、押されるまで見えない。」
- **`balloon-break-position`・`script-impact-tiers`・`check-script-arg-checks`・`emo-text-color-glyph-reuse`・`balloon-markers`**: 「`text-combine-upright` の `design.md`「着地の順と重なり」の、自分の行を行うこと。」

## 設計の討議で決めたこと（2026-12-23）

開発者の委任を受けた親セッションが、6 件とも推奨案のとおり承認した。

| 番号 | 決めたこと | 理由 |
|---|---|---|
| 1 | `upright` で立てない字は、書体に尋ねず固定の表で決める。要件 7.3 もこの形に直した | 書体によって字の向きが変わらず、決まった字幅のテストで判定できる |
| 2 | 利用者の待ち（`\x`）で数字の並びを区切る仕組みとテストは、本 spec が作る。呼び出しは、本 spec と `click-wait-tag` のうち後に着地する方が足す | 今は `\x` で待たないので、区切る必要がまだ無い |
| 3 | 要件 12.2 の例外に、診断の表・検出点・影響の段の表について、足した分の数と一覧の直しを加える。ほかの期待値は変えない | 数を変えない形では 11.2 を満たせない |
| 4 | `upright` の半角の空白は、今の幅のままにする | 英単語の間が広がりすぎる |
| 5 | 横書きで `1` だけ見えている `[12]` は、縦書きへ替わると `2` の時刻まで隠す（要件 4.13） | 出した塊の形を後から変えない |
| 6 | 塊の端に半角の空白があるときの切れ目は、描く字のうち端の字で決める | 描かない空白のせいで切れ目が変わらない |

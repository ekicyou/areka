# Design Document: emo-text-color-glyph-reuse

## Overview

**Purpose**: 色つきの字形（カラー絵文字）を 1 回描いたら GPU の絵として覚え、2 回目からはその絵を置く。見た目は 1 画素も変えない。あわせて、行や矢印を記録するたびに作っていた絵を使い回し（件 1）、読まれない `author_dpi` を消す（件 2）。

**Users**: 絵文字を含む台詞を読む利用者と、メモリの増えを抑えたい開発者が使う。バルーンの作者とゴーストの作者がすることは無い。

**Impact**: 変わるのは `crates/areka-emo-text` の中だけである。色つきの字形を含む `U8` の行は、`DrawTextLayout` から行の字の受け手（`draw_layout_as`）へ移る。行の絵・残りの絵・字の絵・動いている字の絵・続きの絵は、使い終わると控えへ戻る。台詞の切れ目と同じフレームに同じ行がまた出るときは、その行を記録し直さない。

画素・インク・走り・時間の前提は、実のハードウェア GPU で測って確かめた。答えと、それが決めた形は「実機で測った答え」に、数と測り方は `research.md` §15〜§17 に、残す比べの見本は §18 に在る。

この文書で足す語（ほかは `requirements.md` の語を使う）:

- **描き手**: `ViewboxExecutor`。文字の場所（普通のバルーン・箱）ごとに 1 つある。
- **絵の置き場**: 字の絵の覚えと絵の控えを持つ入れ物（`PictureStore`）。World に 1 つある。
- **札**: ある絵が使用中であることを示す `Arc<()>`。絵を使う側が写しを持つ。
- **場所の絵**: 文字の場所 1 つの取っ手（`PlacePictures`）。覚えと控えの取っ手と、矢印の絵を持つ。文字の層の本体（`TextLayerRuntime`）が持ち、描き手が作り直されても残る。
- **単位**: 1 枚の字の絵に焼く字形の並び。字形 1 つか、走り 1 本の全部。
- **場所**: 単位を描くときの変換（6 つの値）と原点（2 つの値）。どれもビットで比べる。文字の場所（バルーン・箱）とは別の物で、紛れる所では「描く場所」と書く。
- **切り替わり**: D2D が、少しずれた位置に別の字の絵を使い始める境。1 画素に 4 つ在る。
- **字形の種類**: 字形が、塗りの木 1 つだけの色つきか、ほかの使い回せる色つきか、確かめていない形式の色つきか、単色かの 4 つ（`GlyphClass`）。描く場所と拡大率に依らない。
- **焼く下敷き**: 字の絵を焼くための作業の絵。行の絵と同じ左上を持ち、右と下に余りを持つ。
- **インクの矩形**: 字形の色の付く画素を囲む、整数の物理ピクセルの矩形。

### Goals

- 覚えにある色つきの字形を、今の道と受け手の道の両方で描き直さない（1.1・1.3・8.10）。当たるのは、描く場所まで同じときである。
- 使い回さない描きと 1 バイトも違わない（2.1）。一致しない場面は前の手順で描く（2.5）。
- 覚えと控えの量を、出ているバルーン全部の合計で上限の内に保つ（3.1）。
- 台詞の切れ目の後に、画素も時刻も変えずに省ける記録し直しを省く（5.7）。
- 温めの後の同じトークで、温めた絵がどれも上限に収まっていれば、色つきの字形と矢印のための絵を 1 枚も作らない（5.3）。

### Non-Goals

- 単色の字・字の配置・フェードと動きの決まり・絵文字の色の扱いの変更。CPU で字を描く道。
- wintf の描画面の入れ物と、GPU ドライバ・D2D の中の直し。
- 文字の場所の間での字の絵の共有（設計の話し合いの議題 5）と、描く場所の違う字の間での共有（画素が変わりうる）。

## Boundary Commitments

### This Spec Owns

- 字の絵の覚え: 鍵・単位・インクの矩形・置いてよいかの判定・上限・回収。
- 絵の控え: 寸の決まり・貸し出しと返却の時期・上限・回収。
- `U8` の行を `DrawTextLayout` と受け手のどちらで描くかの振り分け。
- 矢印の絵の覚えと、丸の印の絵の寿命。
- `ScaleContract` の形（拡大率だけを持つ）。
- 字形の種類の表。
- 台詞の切れ目で、行の鍵を忘れるかどうかの決まり。
- 画素・寿命・上限・回数の檻と、前後の測りの記録。

### Out of Boundary

- 途中の字の分け方（`LineFade`・`plan_pictures`・`share_pictures`）と薄れの台帳の決まり。絵の入れ物の型だけを替える。
- 描画の木の組み直し（wintf の `update_draw_trees`）。順番に頼るが、変えない。
- 行の中の印の絵（`marker_bitmap_for`）。もう 1 枚を覚えて返している。
- `tools/perf` の道具。使うだけで変えない。

### Allowed Dependencies

- 依存の向き: `region` → `viewbox_draw_pictures`（絵の置き場と `GlyphClass`） → `viewbox_draw_underline`（走査と `glyph_class`） → `viewbox_draw_glyphs` と子の `reuse` → `viewbox_draw_{record,fade,pose}` → `viewbox_draw_nodes` → `marker_surface` → `actor_*`。右の物だけが左の物を使う。例外は、今ある `viewbox_draw_render` → `marker_bitmap`（`marker_surface.rs`）と `viewbox_draw_underline` → `viewbox_draw_glyphs`（`MarkShift`）、それに `viewbox_draw_pictures` → `viewbox_draw_record`（`target_props` と、テストの切り替え `REUSE_OFF`）の呼び出しである。
- 絵の置き場が使うのは、D2D と DirectWrite の型、`bevy_ecs` の `World`、wintf の色空間の型と関数（`ComposeMode`・`intermediate_format`・`pixel_bytes`）、矩形の型 `PxRect`、行の記録の `target_props`、`windows_core`、記録の `tracing` である。行・台詞・トークは知らない。
- クレートは足さない。本番のコードのために足す束縛は `ID2D1DeviceContext::GetImageWorldBounds` だけである（生成済み）。テストだけが使う名前は、同じ指示書に書き、生成器で作って足してよい。`Flush`・`CopyFromBitmap`・`IDWriteFontFace5::Equals` は使わない。
- wintf に頼るのは次の順番だけである: 1 回の tick の中で、`Update`（`present_frame`）→ `PreRenderSurface`（`update_draw_trees`）→ `RenderSurface` と進む。

### Revalidation Triggers

- `RecordedLine`・`FadeRow`・`GlyphBitmaps` の形、または節の中身を替える所が増えたとき（控えへ戻す時期が変わる）。
- `present_frame` を 1 回の tick に 2 回以上呼ぶ形、または `update_draw_trees` より後で呼ぶ形になったとき。
- 命令の列を描画の木のほかに写して持つ所ができたとき。
- 行の絵へ、字より先に塗る物が増えたとき（置いてよいかの判定の入力が変わる）。
- 行の鍵（`LineKey`）に入らない入力が、行の描きに増えたとき（台詞の切れ目で行を残す決まりが壊れる）。
- `ScaleContract::new` を使う spec。引数が 1 つになる。

## Architecture

### Existing Architecture Analysis

- 今の道は `record_line_with` → `bake_tile`。`U8` は `DrawTextLayout`、`F16` は `draw_layout`（`ColorPath::Art`）で描く。
- 受け手の道は `record_fade_line` → `bake_fade_tile` → `draw_layout_split_at`。
- どちらの道も、字形の走りは `Painter::glyph_run` を通る（`U8` の今の道だけが通らない）。使い回しはここに 1 か所だけ挟む。
- 命令の列は絵を参照で持つ（公式の資料で確認）。行の絵へ描き込んだ字の絵は、命令の列に残らない。
- `viewbox_draw_glyphs.rs` は 941 行で、残りは 59 行である。使い回しの本体は子のファイルに置く。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    World[World] --> Store[PictureStore]
    Runtime[TextLayerRuntime] --> Place[PlacePictures per place]
    Place --> Layer[LayerPictures]
    Place --> Arrow[ArrowPictures]
    Executor[ViewboxExecutor] --> Layer
    Layer --> Store
    Record[bake_tile] --> Layer
    Fade[bake_fade_tile] --> Layer
    Record --> Painter[Painter]
    Fade --> Painter
    Painter --> Reuse[glyph reuse]
    Reuse --> Layer
    Record --> Nodes[LineNodes]
    Fade --> Nodes
    Nodes --> Holds[LinePictures on node]
    Holds -. hold .-> Store
    Marker[MarkerSurface] --> Arrow
```

- 形: 今の部品の間に、絵の置き場 1 つと、受け手の子 1 つを足す。口（trait）は足さない。
- 字の絵は「描き込んだら終わり」なので札を要らない。命令の列が参照する絵だけが札を持つ。
- 札は `Arc<()>` で、節の部品には札だけを載せる。D2D の物を載せないので、新しい `unsafe impl` は要らない。

### 設計で決めたこと（1〜13 は `research.md` §11 の項目、14〜16 は測りから足した項目）

| # | 項目 | 決めたこと | 理由 |
|---|---|---|---|
| 1 | 位置の扱い | 描く場所が同じときだけ当てる。鍵に、変換の 6 つの値と単位の原点の 2 つの値のビットを全部入れる。焼くときは行と同じ変換・同じ原点で描き、インクの所を切り出す | 端数だけの鍵も、整数の位置まで入れた鍵も、切り替わりの近くで画素が違った（最大 163 階調）。ビットまで同じ描きだけが、測った全部で違う画素 0 だった |
| 2 | 覚える単位 | 色つき（と見えない字形）だけの走りで、字形 1 つを先に試す。走りの中でインクが重なったら、走り 1 本の全部を 1 つの単位にする。それも置けなければ前の手順で描く。単色の見える字形か、確かめていない形式の字形が 1 つでも混ざる走りは、分けずに走り全体を前の手順で描く | 縦書きで隣り合う絵文字はインクを少し共有する。混ざった走りを分けて描くと、切り替わりのごく近くで後ろの数字の画素が違った |
| 3 | 一致しない場面の見分け方 | 矩形の判定（判定 1）。同じ的に先に在るインク（帯・単色の字・前の色つきの字形）の矩形と重なったら置かない。ただし、塗りの木の字形 1 つの単位は、単色の字だけの走りのインクとなら重なっても置く。行を丸ごとは外さない | CPU だけで決まり、GPU を待たない。帯の外の絵文字は帯のある行でも使い回せる。単色の字の上に塗りの木の字形 1 つを置いても、画素は 53,576 通りで 1 バイトも違わなかった（そのうち 31,926 通りは同じ画素で重なる）。COLR の層と、中で字形が重なる走りは、単色の字の上でも違うので許さない |
| 4 | `U8` で受け手へ移す行 | 色つきの字形を 1 つでも持つ行だけ。行を記録する前の走査に、字形の種類を見る段を足す。種類は `TranslateColorGlyphRun` に字形 1 つの走りで聞き、答えを顔と字形の番号の組で覚える | 顔だけを見ると、絵文字の書体の数字だけの行まで移り、1.7 に反する。字形ごとの `GetGlyphImageFormats` は、色つきの字形にも「形式なし」と答えたので使えない |
| 5 | `F16` の置き方 | 8 ビットの sRGB の絵で覚え、続きの絵へ置く。ガンマは今と同じく続きの絵ごとに外す | 今と同じ 8 ビットの値から同じ計算に入る。測った見本（帯の上を含む）では、続きの絵に先に在る色つきの字形と重ならない単位は、塗りの木でも COLR の層でも違う画素 0 だった。重なる単位は COLR の層で違ったので、判定 1 で外す |
| 6 | 鍵と顔の同一性 | 下の `GlyphKey`。顔は COM の物の番地で見分け、覚えが顔を持ち続ける | 持ち続ける間は番地が使い回されない。同じ書体の飾りなら、台詞・向き・2 つの道をまたいで同じ COM の物が届いた |
| 7 | 返却の仕組み | 札（`Arc<()>`）。置き場が、自分の札だけが残った絵を「空き」と見る。空きにするのは、その場所の次のフレームの始まりだけ | 節の消え方に依らない。前の tick の木の組み直しが済んでいるので、古い列から参照されない |
| 8 | 控えの寸と上限 | 収まる絵のうち面積が最小の物を貸す（寸ちょうどに作った絵は、ほかの使い道には最後に貸す）。作るときは縦横とも 32 の倍数へ切り上げる。動いている字の絵と、下線・打ち消し線・選択の帯・画像の印のような矩形を塗る絵と、96 画素を越える字か、確かめていない形式の字形を描く絵だけは、寸の完全一致で貸し、切り上げずに作る。上限は使っていない絵の合計 16 MiB と 256 枚。字の絵の覚えは 8 MiB と 256 件 | 行は字が足されるたびに伸びるので、寸の完全一致では当たらない。動いている字は傾けて置くので、1 画素大きい絵でも画素が違う。矩形の縁が画素の途中に来ると、縁の濃さが描き先の寸で 1 段階変わる |
| 9 | 持ち主 | 置き場は World に 1 つ。取っ手は文字の層の本体が場所（`PlaceKey`）ごとに持ち、描き手へ写しを渡す。上限と回収は全部の合計で行い、貸すのは同じ場所の絵だけにする | 3.1 は合計の上限を、3.6 は場所ごとの片付けを求める。描き手に持たせると、シェル内バルーンでは台詞の切れ目に描き手ごと捨てられ（`sync_box_bindings` → `unregister_box`）、1.6 と 5.3 に反する |
| 10 | 失敗した回の取り消し | 仮の登録は作らない。場所のフレームが `Err` なら、その場所の覚えと控えを全部捨てる | 失敗は装置の失敗で、まれである。どの絵が描きかけかを追う仕組みより小さい |
| 11 | 丸の印と矢印 | 丸の印は台詞の切れ目で空にしない。64 枚に達したら、次の 1 枚を足す前に空にする。矢印は場所の絵が上と下で 1 枚ずつ持つ | 丸の鍵は中身だけで決まる。矢印は種類が 2 つしかない。シェル内バルーンでは丸の印の覚えだけが描き手と一緒に消えるが、前と同じ枚数で、増えない |
| 12 | テストの口と数え | `PictureStore` に `#[cfg(test)]` の欄（使い回しの入切・壊し方・作った数と貸した数）を持たせる | 1 つの実行体で前後を入れ替えられる。貸した数が「この spec の前の手順なら作った枚数」に等しい |
| 13 | 着地の順 | 測り → 直す前の見え方の檻 → 字の絵の覚え → 矢印・丸の印・省ける記録し直し → 控え → 件 2 → 時間の測り → メモリの確かめ | 画素の危険と寿命の危険を分けて確かめる。記録し直しの省きは控えより先に入れる（5.7）。件 2 は独立だが 33 ファイルに触るので、ほかの差分と混ぜない |
| 14 | インクの切り出し | 焼く下敷きから、小さな絵を的にして `DrawBitmap`（元の矩形つき・1:1・`NEAREST_NEIGHBOR`）で描く | 描いている途中の `CopyFromBitmap` は、前に `Flush` を呼ばないと空の絵になる。`DrawBitmap` は同じ描きの中で続けてよく、束縛も足さない。違う画素は 0 だった |
| 15 | 外れた回の問い合わせ | 測りと焼きで、`TranslateColorGlyphRun` の 1 回の列挙を共有する | 描く場所ごとに覚えるので、外れる回は端数だけの鍵より多い。問い合わせは描き直しとほぼ同じ時間が掛かり、測りの形（2 回聞く）では外れた回が描き直しの 1.9〜2.3 倍だった。共有したときの時間も画素も測っておらず、縮む量は推定である。画素が違えば、測りと焼きで 1 回ずつ列挙する形へ戻す（「焼き方」） |
| 16 | 種類の答えを持つ所 | 顔と字形の番号の組で引く表を、文字の場所ごとに持つ | 「字形の種類の表」（置き場の層） |

**要件 5.7（記録し直しを省く）**: 省ける場面が 1 つ在る。**台詞の切れ目と同じフレームで、同じ行の番号に、同じ中身の行がまた出るとき**である。まるごと一度に出るメニューを、一部だけ変えて出し直す台詞がこれに当たる。

- 今は `request_clear` が `forget_lines` を立て、次の `sync_lines` が行の鍵を全部忘れる。忘れるのは、装飾の表の番号が台詞ごとに振り直され、番号だけでは同じ見た目と言えないためである。
- 番号を見た目へ引き直して比べれば、同じかどうかは分かる。`LineKey` は中身・効果・原点・拡大率・下線の寄せ・途中の字・切り抜きを持ち、行の外の入力（既定の書式・印の見た目・向き）は `line_input` が、合成の色空間は `set_compose_mode` が見ている。書体の集まりは描き手の寿命の間、同じ物を使う。残る違いは、装飾の番号の意味と、書体の名前の並びがどの顔に解けるかの 2 つである（名前は台詞ごとに引き直し、GDI の名前の答えは替わりうる）。
- そこで、台詞の切れ目では「途中の字を持つ行」と「装飾の番号の意味が変わった字を持つ行」の鍵だけを忘れる。残した行は、鍵が同じなら節をそのまま使う。

形は「省ける記録し直し」（RecordPaths）に書く。ほかの候補は省けない。

- 途中の字が落ち着いて今の道へ戻る回: 残りの絵と今の道の行の絵は、インクの重なる画素で違いうる。
- 途中の字の不透明度・姿だけが変わる回: 命令の列の中身が変わる。絵はもう焼き直していない。
- 押し出された行の切り抜きだけが変わる回（`recut`）: 命令の列が置く範囲が変わる。
- 下線の寄せが変わる回: 下線の画素が変わる。
- 送りだけのフレーム: もう `LineKey` の比べで省いている。
- 拡大率・合成の色空間・既定の書式の替わり: 画素が変わる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 描画 | Direct2D・DirectWrite（今の束縛） | 字の絵を焼いて置く | 本番のために足す束縛は `GetImageWorldBounds` だけ。ほかに足すのは、テストだけが使う名前 |
| 実行の土台 | `bevy_ecs`（今の版） | 置き場を NonSend の資源、札を節の部品にする | 使い方の先例は wintf の `insert_non_send` |
| 測り | `tools/perf/talk-rig.ps1 -WithStack` | メモリの確かめ | 変更なし |

## File Structure Plan

### 新しいファイル（どれも `crates/areka-emo-text/src/`）

| ファイル | 責務 | 行数 |
|---|---|---|
| `viewbox_draw_pictures.rs` | 絵の置き場 `PictureStore`・場所ごとの取っ手 `LayerPictures`・札・字形の種類の表・上限と回収 | 628 |
| `viewbox_draw_glyph_reuse.rs` | `viewbox_draw_glyphs.rs` の子。鍵を作る・走りを見分ける・インクを測って焼く・置いてよいかを決める・置く | 924 |
| `viewbox_draw_pictures_tests.rs` | 置き場の檻（貸し出し・返却・上限・使った順・失敗・片付け） | 932 |
| `viewbox_draw_glyph_reuse_tests.rs` | 鍵・単位・インク・判定・走りの見分けの檻 | 996 |
| `viewbox_draw_reuse_pixels_tests.rs` | 絵文字と飾りの行の、受け手と `DrawTextLayout` の画素の比べ（実 GPU） | 366 |
| `viewbox_draw_reuse_rows_tests.rs`・`viewbox_draw_reuse_runs_tests.rs` | 使い回しの有り無しの画素の檻（実 GPU）。行を本番の描き手で描く比べと、走りを受け手へ直に渡す比べ | 285・810 |
| `viewbox_draw_glyph_bake_tests.rs`・`viewbox_draw_glyph_ink_tests.rs`・`viewbox_draw_glyph_place_tests.rs` | 焼く・先に在るインク・走りの見分けのテスト | 452・678・390 |
| `viewbox_draw_picture_life_tests.rs` | 寿命の檻（3 つの場面と較正） | 937 |
| `actor_picture_count_tests.rs` | 回数の檻（同じトークのくり返し・矢印・描き直しの回数 0） | 463 |
| `actor_repeat_talk_tests.rs`・`actor_talk_boundary_tests.rs` | 同じトークをくり返したときに作る絵の数と、台詞の切れ目と同じフレームにまた出た行を記録し直さないこと | 406・251 |
| `viewbox_draw_reuse_art_tests.rs`・`viewbox_draw_reuse_limit_tests.rs` | 続きの絵と焼く下敷きの使い直しと、字の絵の覚えを上限で手放した後の画素 | 269・264 |

どれも COM を触るか COM の物を持つので、`lib.rs` の `SOURCES_OUTSIDE_THE_PURE_SCAN` に載せる。`PURE_SOURCES` の母数 126 は変えない。

### 変えるファイル

| ファイル（この spec の前の行数） | 変えること | 増えの見込み |
|---|---|---|
| `viewbox_draw_glyphs.rs`（941） | `Painter` に使い回しの欄、`glyph_run` に使い回しの呼び出し、`to_art` を控えからの借りへ、`close` に置く範囲。本番の呼び手が無くなる `draw_layout` は `#[cfg(test)]` にする | +35〜45（1,000 以下。越えそうなら子のファイルへ移す） |
| `viewbox_draw_underline.rs`（738） | 走査の答えを `RowFaces` にする。字形 1 つの種類を聞く関数 `glyph_class` を足す | +60 |
| `viewbox_draw_record.rs`（496） | `bake_tile` の振り分けと、控えからの借り。丸の印の上限。台詞の切れ目で忘れる行を選ぶ | +45 |
| `viewbox_draw_fade.rs`（749） | `bake_fade_tile` の借り。`FadeRow` の絵を `Picture` にする | +15 |
| `viewbox_draw_pose.rs`（356） | `GlyphBitmaps` の絵を `Picture` にし、`place` が札を返す | +12 |
| `viewbox_draw_nodes.rs`（310） | `RecordedLine` に札の欄。`draw_content` が部品 2 つを返す。鍵を選んで忘れる `forget_where` | +25 |
| `viewbox_diff.rs`（185） | 行の字の装飾が 2 つの表で違うかを答える `LineKey::restyled` | +15 |
| `viewbox_draw_render.rs`（756） | `render_styled_in` でフレームの始まり・終わり・失敗を置き場へ知らせる | +10 |
| `viewbox_draw.rs`（430） | `LayerPictures` の欄、前の同期の装飾の表の欄、`new_shared` の引数（置き場の型に合わせて `pub(crate)` へ狭める）、`request_clear` で丸の印を空にせず `forget_lines` を立てない | +20 |
| `viewbox_draw_test_support.rs`（676） | 画素の比べの共通の形 `same_pixels`・`same_colr_pixels`・`differs` と、切り替わりを探す `switches` | +120 |
| `actor.rs`（888） | 取っ手の型 `PlacePictures` と、場所の絵の表（`place_pictures`）の欄 | +12 |
| `actor_decoration.rs`（360）・`actor_present.rs`（962） | 描き手と印の面を作るとき、場所の絵を渡す。装置の替わりで表を空にする | +10・+8 |
| `actor_forget.rs`（75）・`actor_box.rs`（582） | actor を忘れるときと、箱の定義を入れ替えるとき（`set_box_layout`）に、当たる場所を表から外す | +1・+1 |
| `marker_surface.rs`（428） | `ArrowPictures`（上と下の矢印の絵の覚え）と、それを受け取る口 | +35 |
| `lib.rs`（716） | 一覧に 16 行 | +16 |
| `region.rs`（468）と `ScaleContract::new` の呼び手（33 ファイル・91 か所） | 件 2 | 減る |
| `crates/tool-bindings/src/areka-emo-text.txt`・`bindings.rs` | `GetImageWorldBounds` は生成済み。製品のコードのために足す物はもう無い。テストだけが使う名前は、要るときに一覧へ足して道具で作り直す | 0 |

`RecordedLine` を組む既存のテスト（`viewbox_draw_rig_tests.rs`・`viewbox_draw_nodes_tests.rs`・`viewbox_draw_nodes_scroll_fade_tests.rs`・`surface_tests.rs`）は、空の札の列を足すだけで、期待する値は変えない。`bitmap_faces` を読む `viewbox_draw_glyphs_split_tests.rs`・`viewbox_draw_pose_tests.rs` の呼び出しも、新しい型に合わせる。`viewbox_draw_underline_tests.rs`（999 行）は `UnderlineRecorder` を欄ごとに組むので、欄を 1 つ足すと 1,000 行ちょうどになる。ほかは足さない。

記録し直させるために `request_clear` を使う既存のテスト（`viewbox_draw_inline_marker_tests.rs` の、作れない印の絵のテスト）は、同じ中身の行が残るようになると空振りする。期待する値は変えず、`forget_lines` を直に立てる形へ替える。使い回しのテストの `Talk::show_again` と、ホバーの付け外しのテストも同じである。

## 実機で測った答え

実のハードウェア GPU（WARP を使わない）で、実装の前に測った。機械は 1 台、色つきの書体は Segoe UI Emoji だけである。

| # | 測ったこと | 答え | 設計での扱い |
|---|---|---|---|
| M1 | 小さな絵へ整数だけずらして焼いた画素が、行の絵に描いた画素と一致するか | **外れた。** 端数だけの鍵も、整数の位置を足した鍵も、縦書きの 125%・150% の切り替わりの近くで違った。変換と原点のビットまで同じ描きは 0 | **直した。** 描く場所が同じときだけ当てる。鍵は `transform` と `origin`、焼き方は「行と同じ変換で描いて切り出す」（決めたこと 1・`GlyphKey`・`bake_unit`） |
| M2 | インクの矩形を、足りなくも広すぎもなく測れるか | 仮の答えどおり。命令の列の `GetImageWorldBounds` は 91,200 か所で足りない画素 0、広すぎる量は最大 16 画素。`GetGlyphRunWorldBounds` は色つきの字形で最大 15 画素足りない | `GetImageWorldBounds` を使う。左右か上下が逆の矩形は「インクが無い」と読む（「インクの測り方」） |
| M3 | 走りを字形ごとに分けて描いても一致するか | 色つきだけの走りは一致した。**単色と絵文字の混ざった走りは外れた**（12😀34 で 256 回のうち 2 回） | **直した。** 混ざった走りは分けず、走り全体を前の手順で描く（決めたこと 2・`place_run`） |
| M4 | 帯の上・重なりで、直に描くのと置くのとが違うか | 仮の答えどおり違う。塗りの木では、中で重なる走りを `U8` の帯か単色の字の上へ置いたとき。COLR の層では、帯・単色の字・ほかの色つきの字形に重ねたとき。矩形が重ならないときと、塗りの木の字形 1 つを単色の字の上へ置いたときは 0 | 重なりの判定を残す（`clear_of`）。較正は違いの出る見本だけで行う |
| M5 | 台詞をまたいで同じ顔が同じ COM の物で届くか | 仮の答えどおり届く | 番地で見分ける（決めたこと 6） |
| M6 | 大きい絵の一部を使っても、消して使い直しても同じか | 字だけの行の絵と続きの絵は同じ。**動いている字は、傾けて置くと 1 画素大きい絵でも違う。下線・打ち消し線・選択の帯・画像の印のある行は、縁の画素が違うことがある（6.3 で測った。字だけの行と丸の印は違わない）。100 画素を越える字も違う** | **直した。** 動いている字の絵と、矩形を塗る絵と、96 画素を越える字の絵だけ、寸の完全一致で貸し、切り上げずに作る（決めたこと 8・`take`） |
| M7 | 当たった回の手間 | 色つきの走りに聞かなければ、描き直しの 3〜34%。**毎回すべての走りに聞くと、描き直しと同じ**（92〜103%）。外れた回は 1.9〜2.3 倍 | **直した。** 種類の答えを顔と字形の番号の組で覚え、当たる行では聞かない。外れた回の問い合わせは 1 回にし、画素が違えば 2 回へ戻す（決めたこと 15・16） |
| M8 | COLR の層でも M1・M3 が成り立つか | 仮の答えどおり。ただし、重なる字形を分けて置くと違う。SVG・PNG・JPEG・TIFF・BGRA8 は、持つ書体が無く測っていない | `REUSABLE_FORMATS` は COLR と塗りの木のまま。測っていない形式は入れない。重なりの判定が前提になる |
| M9 | 字形ごとの `GetGlyphImageFormats` と `TranslateColorGlyphRun` の答えが同じか | **外れた。** 前者は、色つきの字形 3,487 個のすべてに 0 と答えた。顔の全体への問い合わせは正しい | **直した。** 顔の全体への問い合わせで先に絞り、`TranslateColorGlyphRun` で見分ける（`glyph_class`・`RowFaces`） |
| M10 | 絵文字と打ち消し線・効果の色のある `U8` の行で、受け手と `DrawTextLayout` が一致するか | 仮の答えどおり一致する | `bake_tile` に例外の枝は要らない。9.5 の檻で固定する |
| M11 | 同じ字形の鍵が、今の道と受け手の道で同じか | 測った範囲（3 つの書体・大きさ 16・`U8`）で、横書きは同じ。**縦書きは、フェードの途中だけ、走りの先頭でない字形の変換と原点が違う。** 切り替わりの近くでは、2 つの道が描く画素そのものが違う | **直した。** 計算の順をそろえても消えないので、別の描く場所として別に覚える（「2 つの道の共有」） |

COLR の層では、同じ直の描きをくり返しても、ごくまれに画素が違った（`F16` で 24,704 回のうち 2 回。`U8` でも 1 回在ったと推定する）。塗りの木では 0 回だったが、測った見本での結果に留まる。テストでの扱いは「まれに違う画素」に書く。

**先へ進めずに止める条件（1.9）の判定**: どちらにも当たらない。

- 「3 つの測り方がどれもインクを正しく囲めず、M3 も外れたとき」: `GetImageWorldBounds` は 91,200 か所のすべてで足り、色つきだけの走りでは M3 も成り立った。並んだ色つきの字形を使い回す道が在る。
- 「走り 1 本を行の絵と同じ変換・同じ位置で焼いて透明な所へ置いても、一致しないとき」: 切り替わりの両側を含めて、違う画素は 0 だった。

**描く場所まで鍵に入れることの影響**

- **当たる回数**: 見本の 3 つの台詞を 32 通りの組み合わせで流した数では、初めて流すときの当たりは、端数だけの鍵の 86.8%、くり返すときは 100%、合わせて 93.9% である。差は、合わせて数えれば 1 割に満たない。初めての分だけで数えれば 1 割を越えるが、端数だけの鍵は 2.1 を満たさないので選べない。
- **字が足されて行が伸びる**: 行の左上と原点は変わらないので、変換も原点も同じで当たる。行の絵の寸は鍵に入れない（寸だけが違っても画素は同じ）。字や下線の張り出しで行の範囲の左か上が動いた回だけは、区切りの平行移動が変わって外れる。
- **送り**: 行の範囲の計算に送りの位置は入らず、送りは節が受け持つ。送っても描く場所は変わらない。
- **記録し直し**: 同じ行の記録し直しは、同じ場所で当たる。
- **次の台詞**: 同じ行・同じ桁に同じ字形が出れば当たる。同じ台詞のくり返しは、覚えが上限に収まっていれば全部当たるので、温めの後の回数の決まり（5.3・5.4）は成り立つ。台詞の切れ目を挟まずに続けて足すと、行の位置が変わって外れる。
- **覚えの件数**: 同じ字形でも、描く場所ごとに 1 件になる。件数の見積もりは「Performance & Scalability」に書く。

## System Flows

### 色つきの字形の走り 1 本

```mermaid
flowchart TD
    Start[glyph run] --> On{reuse on}
    On -- no --> Old[draw whole run as before]
    On -- yes --> Class[look up class of every glyph]
    Class --> Mixed{plain or unproven glyph in run}
    Mixed -- yes --> Old
    Mixed -- no --> Each[find or bake each color glyph]
    Each --> Clear{ink rects clear}
    Clear -- yes --> Put[place pictures in order]
    Clear -- no --> Whole[find or bake whole run]
    Whole --> Clear2{ink rect clear}
    Clear2 -- yes --> Put
    Clear2 -- no --> Old
    Put --> Note[note ink on target]
    Old --> Note
```

- 「重ならない」は、単位どうし・今の的に先に在るインクのどれとも交わらないことである。例外は 1 つで、単位が塗りの木の字形 1 つのとき、単色の字だけの走りのインクとの交わりは数えない。帯・打ち消し線・混ざった走り・測っていないインク・色つきの字形との交わりは数える。
- **見えない字形**は、種類が単色で、`GetGlyphRunWorldBounds` の矩形が空のもの（空白など）である。飛ばして、走りの判定に数えない。
- **混ざった走り**: 見える単色の字形か、確かめていない形式の字形が 1 つでも在れば、走り全体を前の手順で描く（2.5）。部分の走りには分けない。
- 色つきの字形が 1 つも無い走りも、走り全体を前の手順で描く。
- 走りが右から左（`bidiLevel` が奇数）のときは、字形ごとの試しを飛ばし、走りの単位だけを試す。
- 字形が 1 つの走りでは、走りの単位を試さない（字形の単位と同じ物になる）。
- 筆が単色でないときは、走り全体を前の手順で描く。
- 字の大きさ × 拡大率が 96 画素を越える走りは、走り全体を前の手順で描く。D2D は約 100 画素を越える字を輪郭で描くとみられ、縁の濃さが描き先の寸で変わるので、小さな絵へ焼くと数バイト違う。
- 大きすぎて絵を覚えられない単位か、焼く下敷きの右か下からはみ出す単位が 1 つでも在れば、走り全体を前の手順で描く。
- 置くかどうかは、今の的へ何かを描く前に決める。前の手順へ移るときも、焼いた絵は覚えに残す（次に重ならなければ使える）。

### 控えの絵の一生

```mermaid
stateDiagram-v2
    [*] --> Lent: take
    Lent --> Freed: all holds dropped
    Freed --> Idle: next begin_frame of the place
    Idle --> Lent: take
    Freed --> [*]: end_frame over cap
    Idle --> [*]: end_frame over cap
    Lent --> [*]: failure or scale change or place gone
    Idle --> [*]: scale change
```

- `Freed` の絵は貸さない。この tick の描画の木に、その絵を参照する古い命令の列が残っているためである。描画の木は、`Update` の後・描く前に必ず作り直すので、描き手を捨てた同じ回に新しい描き手が借りても、古い列は描かれない。
- 続きの絵と焼く下敷きは命令の列に参照されないので、`EndDraw` が通ったら `Idle` へ直に戻す。
- `Lent` から消えるのは、置き場が追うのをやめることを指す。絵そのものは、命令の列が参照する間は生きる。二度と貸されないので、書き換わることは無い。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2 | 覚えた絵を置く・無ければその場で描いて覚える | GlyphReuse, PictureStore | `place_run`, `bake_unit`, `remember` | 走り 1 本 |
| 1.3 | 2 つの道で共有 | GlyphReuse, RowFaces | `Painter::glyph_run` の 1 か所。鍵の同じ字形で成り立つ（「2 つの道の共有」） | 走り 1 本 |
| 1.4 | 色空間・書字方向・場所 | GlyphReuse, LayerPictures | `GlyphKey` | − |
| 1.5 | 違う見た目は別の字形 | GlyphReuse | `glyph_key`（変換・原点のビットを含む） | − |
| 1.6 | 台詞をまたぐ | PictureStore, PlacePictures | `place_pictures`。`request_clear` は覚えに触らない | − |
| 1.7 | 単色の字は同じ画素・色の無い行は同じ手順 | RowFaces, RecordPaths | `row_faces`, `glyph_class` | − |
| 1.8, 1.9 | 最初に測る・止める条件 | 実機で測った答え | M1〜M11 と判定 | − |
| 2.1〜2.5 | バイトの一致と前の手順への戻り | GlyphReuse | `clear_of`, `REUSABLE_FORMATS`, 混ざった走りの戻り | 走り 1 本 |
| 2.6, 2.8 | 画素の檻・書体が無ければ失敗 | Pixel cage | `require_font`, `same_pixels` | − |
| 2.7 | 既存の檻が緑 | RecordPaths | 期待値と除く画素を変えない | − |
| 3.1〜3.4 | 合計の上限・使った順・大きすぎる絵 | PictureStore | `remember`, `end_frame` | 控えの一生 |
| 3.5 | 色空間・拡大率の替わり | GlyphReuse, PictureStore | `GlyphKey`, `begin_frame` の拡大率と色空間の比べ | 控えの一生 |
| 3.6 | 装置・場所の片付け | PlacePictures, LayerPictures | 表から外す 3 か所, `Drop` | 控えの一生 |
| 3.7 | 失敗した回 | LayerPictures | `fail` | 控えの一生 |
| 3.8 | 上限の檻 | Store cage | − | − |
| 4.1〜4.5 | 参照中は書かない・返す時期 | PictureStore, NodeHolds | `begin_frame`, `LinePictures` | 控えの一生 |
| 4.6 | 前の中身を残さない | RecordPaths | 借りた後の `Clear` | − |
| 4.7 | 寿命の檻 | Life cage | `Fault::LendHeld` | − |
| 4.8 | 上限で手放しても変わらない | GlyphReuse | 字の絵は描き込むだけ | − |
| 5.1 | 控えを使う | PictureStore | `take` | 控えの一生 |
| 5.2 | 矢印の絵 | ArrowPictures, PlacePictures | `MarkerSurface::draw` | − |
| 5.3, 5.4, 5.5 | 温めの後の回数 | Count cage | `made`, `lent`, `Fault::MakeOne` | − |
| 5.6 | 1 フレームも遅らせない | GlyphReuse | その場で焼いて置く | 走り 1 本 |
| 5.7 | 省ける記録し直し | RecordPaths, NodeHolds | `forget_where`, `restyled` | − |
| 6.1〜6.8 | メモリの確かめ | Memory check | `talk-rig.ps1 -WithStack` | − |
| 7.1〜7.5 | `author_dpi` を消す | ScaleContract | `ScaleContract::new` | − |
| 8.1〜8.9 | 前後の時間 | Timing check | `REUSE_OFF` | − |
| 8.10 | 描き直しの回数 0 | Count cage | `glyphs_drawn` | − |
| 9.1, 9.2 | 時刻とフレームの起こしを変えない | PictureStore | 起こしの口を持たない | − |
| 9.3 | GPU で描く | GlyphReuse | D2D の呼び出しだけ | − |
| 9.4 | クレート・行数 | File Structure Plan | − | − |
| 9.5 | 直す前の見え方の檻 | Pixel cage | 着地の順の 2 | − |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| PictureStore・LayerPictures | 置き場 | 覚えと控えを持ち、上限と返却を守る | 1.6, 3.1〜3.7, 4.1〜4.5, 5.1 | D2D（P0） | Service, State |
| PlacePictures | 文字の層の本体 | 描き手が作り直されても、場所の覚え・控え・矢印を残す | 1.4, 1.6, 3.5, 3.6, 5.2, 5.3 | LayerPictures・ArrowPictures（P0） | State |
| GlyphReuse | 受け手の子 | 色つきの走りを、覚えた絵で描けるか決めて描く | 1.1〜1.5, 2.1〜2.5, 4.8, 5.6, 9.3 | LayerPictures（P0） | Service |
| RowFaces | 走査 | 行に色つきの字形が在るかを答える | 1.3, 1.7 | `IDWriteFontFace4`・`IDWriteFactory4`（P0） | Service |
| RecordPaths | 行の記録 | 控えから借り、描き方を振り分け、省ける記録し直しを省く | 1.7, 2.7, 4.6, 5.7 | GlyphReuse・LayerPictures（P0） | − |
| NodeHolds | 節 | 命令の列と札を一緒に替える | 4.1〜4.5 | PictureStore（P0） | State |
| ArrowPictures | 印の面 | 矢印の絵を覚える | 5.2, 5.3 | `marker_bitmap`（P0） | State |
| ScaleContract | 純粋層 | 拡大率だけを持つ | 7.1〜7.5 | なし | Service |

### 置き場の層

#### PictureStore・LayerPictures（`viewbox_draw_pictures.rs`）

**Responsibilities & Constraints**

- `PictureStore` は World の NonSend の資源（`Rc<RefCell<PictureStore>>`）で、最初に描き手を作るときに入れる。ゴーストの席は World を分け合うので、合計の上限はプロセスのバルーン全部に掛かる。
- `LayerPictures` は場所ごとに 1 つの取っ手である。`TextLayerRuntime` の `place_pictures: HashMap<PlaceKey, PlacePictures>` が持ち、描き手は `Rc` の写しを持つ。無ければ、描き手を作るときに入れる。
- 取っ手の型は `actor.rs` に置く（絵の置き場は矢印を知らない）: `struct PlacePictures { layer: Rc<LayerPictures>, arrows: Rc<ArrowPictures> }`。
- 場所の絵を表から外すのは次の 3 つだけである: 装置の替わり（`drop_renders_after_device_change` で全部）・actor を忘れるとき（`forget_actor`）・箱の定義の入れ替え（`set_box_layout` で箱の場所の全部）。台詞の切れ目・箱を隠す・サーフェスの切り替え・拡大率の替わりでは外さない。
- 借り・覚え・片付けは、自分の `LayerId` の物だけを相手にする。上限の回収だけが、場所をまたいで古い物から手放す。
- スレッド: 置き場・描き手・節は UI スレッドだけが触る。D2D の工場は `MULTI_THREADED` だが、直列化に頼る使い方は足さない。COM の物を別のアパートメントへ渡さない。
- 同じ `ID2D1Device` の装置の文脈（DC）どうしは絵を分け合えるが、描き先としては 1 つの描き手の DC だけが使う。記録した命令の列を wintf の DC が再生するのは今と同じである。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
pub(crate) type SharedPictures = Rc<RefCell<PictureStore>>;

/// World の置き場（無ければ入れる）。
pub(crate) fn pictures_in(world: &mut World) -> SharedPictures;

/// 札。節の部品に載せるので `Send + Sync`（中身は `Arc<()>` だけ）。
#[derive(Clone)]
pub(crate) struct PictureHold(Arc<()>);

/// 借りた絵。`bitmap` は頼んだ寸以上（`Moving` は頼んだ寸ちょうど）で、中身は不定。
#[derive(Clone)]
pub(crate) struct Picture {
    pub bitmap: ID2D1Bitmap1,
    pub hold: PictureHold,
}

/// 絵を使う所（数えの種類）。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum PictureUse { Row, Rest, Group, Moving, Art, Bake }

/// 字形の種類（描く場所・拡大率・筆に依らない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GlyphClass {
    /// 色つきで、塗りの木 1 つだけで描く。
    PaintTree,
    /// ほかの色つきで、どの部分も一致を確かめた形式。
    Color,
    /// 色つきだが、確かめていない形式を含む（か聞けない）。
    Unproven,
    /// 色の形式の部分が無い。
    Plain,
}

pub(crate) struct LayerPictures { /* store: SharedPictures, layer: LayerId */ }

impl LayerPictures {
    pub fn new(store: &SharedPictures) -> LayerPictures;
    /// この場所の `Freed` の絵を `Idle` にする。拡大率か合成の色空間が前の回と違えば、
    /// 控えを全部捨てる（字の絵の覚えは鍵で分かれるので残し、上限で回収する）。
    pub fn begin_frame(&self, scale: f32, compose: ComposeMode);
    /// 使っていない絵を、上限に収まるまで古い順に手放す。
    pub fn end_frame(&self);
    /// この場所の覚えと控えを全部捨てる。
    pub fn fail(&self);
    pub fn take(
        &self,
        dc: &ID2D1DeviceContext,
        size: (u32, u32),
        format: DXGI_FORMAT,
        of: PictureUse,
        exact: bool,
    ) -> windows_core::Result<Picture>;
    /// 札の残っていない続きの絵と焼く下敷きを `Idle` に戻す（`EndDraw` が通った後だけ呼ぶ）。
    pub fn finish_art(&self);
    /// 表に在る種類。無ければ `ask` で聞いて覚える（聞く間は置き場を借りたままにしない）。
    pub fn class(&self, face: &IDWriteFontFace, glyph: u16, paint_tree: bool,
                 ask: impl FnOnce() -> GlyphClass) -> GlyphClass;
    pub fn glyph(&self, key: &GlyphKey) -> Option<GlyphKind>;
    /// 覚える。1 件で上限を越えるなら絵を捨て、インクだけを覚えて `false`。
    pub fn remember(&self, key: GlyphKey, entry: GlyphEntry) -> bool;
}

impl Drop for LayerPictures { /* 自分の LayerId の物を全部手放す */ }

```

- Preconditions: `take` は `begin_frame` の後に呼ぶ（呼ばなくても正しいが、控えに当たらない）。
- Errors: `take` は記録を残さずに返す。`error!` は呼び手の `device_err` が 1 行だけ残す（3.7）。
- 字形の種類の表は 1 つの場所で 4,096 件まで。達したら、次の 1 件を足す前に空にする。絵を持たないので、3.1 の量には入らない。
- Postconditions: `take` の絵は、ほかの誰の札も付いていない。呼び手は描く前に全面を `Clear` する（4.6）。
- Invariants: 札が置き場のほかに 1 つでも在る絵は貸さない（4.1）。`end_frame` の後、使っていない絵は 16 MiB・256 枚以下、字の絵の覚えは 8 MiB・256 件以下である（3.1）。

##### State Management

```rust
struct RowPicture { bitmap: ID2D1Bitmap1, hold: PictureHold, layer: LayerId, format: DXGI_FORMAT,
                    size: (u32, u32), bytes: u64, of: PictureUse, exact: bool, idle: bool, used: u64 }

pub(crate) struct GlyphEntry {
    /// 鍵の番地を使い回させないために持つ。
    face: IDWriteFontFace,
    kind: GlyphKind,
    /// 絵の量（絵が無ければ 0）。
    bytes: u64,
    used: u64,
}

pub(crate) enum GlyphKind {
    /// 使い回せる。`cut` は、行の絵の画素の座標でのインクの矩形（左と上は 0 で切る）。
    /// `bitmap` が無いのは、インクだけを覚えたもの（大きすぎる単位・混ざった走り。いつも前の手順で描く）。
    Color { cut: PxRect, bitmap: Option<ID2D1Bitmap1> },
    /// 的の中にインクが無い（飛ばす）。
    Blank,
}

#[derive(Clone, PartialEq, Eq, Hash)]
pub(crate) struct GlyphKey {
    layer: LayerId,
    face: usize,
    glyphs: Box<[u16]>,
    advances: Box<[u32]>,          // f32 のビット（単位が字形 1 つなら空）
    offsets: Box<[(u32, u32)]>,
    em: u32, sideways: bool, bidi: u32, measuring: i32,
    transform: [u32; 6],           // 描くときの変換の全部（回転・拡大・平行移動）のビット
    origin: (u32, u32),            // 単位の原点（変換を掛ける前）のビット
    brush: [u32; 4],               // 焼くときの筆の色
    art: bool,                     // F16 か
    paint_tree: bool,
}
```

- `RowPicture` の空きは `Arc::strong_count(&hold.0) == 1` で見る。数は UI スレッドの上だけで変わる。
- 使った順は、借りと当たりのたびに進む 1 つの `u64` の数で比べる。
- 太字と斜体は、DirectWrite が顔の物に持たせるので `face` に入る。
- 控えを貸す条件は、同じ文字の場所・同じ形式・縦横とも収まること。寸ちょうどに作った絵は、寸の完全一致を求める使い道が待つので、ほかの使い道には、ほかに収まる絵が無いときだけ貸す。残りの中で面積が最小の物を選ぶ。新しく作る寸は、32 の倍数へ切り上げてから装置の上限で切る。
- 寸の完全一致を求める借りには、縦横とも同じ寸の絵だけを貸し、無ければ切り上げずに作る。求めるのは、動いている字の絵と、矩形（下線・打ち消し線・選択の帯・画像の印）を塗る絵と、字の大きさ × 拡大率が 96 画素を越える字を描く絵と、確かめていない形式（SVG・PNG・JPEG・TIFF・BGRA8）の字形を持つか、形式の読めない顔で描く絵である。矩形の縁が画素の途中に来ると、縁の濃さが描き先の寸で変わるので、大きい絵に描くと 4.6 を満たさない。矩形を塗るかは、借りる前に行の持ち物で決め、迷うときは塗る側に倒す。線の在る行が 1 字ずつ伸びる台詞は、その回だけは控えに当たらない。
- 動いている字の絵は、傾けて `LINEAR` で置くことがあり、寸が 1 画素違うだけで画素が変わる。今は傾いていない字も、同じ絵のまま後で傾くことがある（`GlyphBitmaps::reuse` は姿を見ない）ので、傾きを見て分けない。
- `transform` と `origin` は `to_bits()` のまま比べる。丸めや、0 と −0 をそろえることはしない。
- インクの無い単位と、上限より大きい単位と、後ろの色つきの走りのために測った混ざった走り（「インクの覚え方」）は、インクだけを覚える。次からは測り直さない。絵は持たないが、256 件には数える。
- 焼く下敷きの寸は鍵に入れない。寸だけが違っても画素は同じである。

**字形の種類の表**

- 顔（番地と、番地を使い回させないための COM の物）・字形の番号・塗りの木を使うか、で引く。描く場所・拡大率・筆・合成の色空間は入れない。塗りの木の段（paint feature level）も入れない。段は装置で決まり、装置が替われば表ごと捨てる。
- 持ち方の候補は 3 つ在った。
  - 行ごとに持つ形は、次の台詞で必ず聞き直す。
  - 字の絵の覚え（`GlyphKey`）から読む形は、描く場所が変わるたびに聞き直す。走査の側に、まだ決まっていない変換と筆が要る。単色の字形の答えまで残すと、絵のための 256 件を使ってしまう。
  - **顔と字形の番号の組で持つ形を採る。** 種類は字形の性質で、描く場所に依らない。1 回聞けば、文字の場所が片付くまで聞かない。
- 種類を聞くのは、初めて見る字形 1 つにつき 1 回である。その回は、焼くための列挙と合わせて 2 回になる。字形 1 つの問い合わせは、測った行の値の 6 分の 1 から約 0.65 ms と推定する。この形のままの時間は測っていない（8.1 の測りで確かめる）。
- `fail` と `Drop` で一緒に捨てる。

**Implementation Notes**

- Integration: `LayerPictures` の `Drop` は、表と描き手の両方の `Rc` が落ちたときに動く。上の 3 つの所で表から外せば、描き手も同じ所で捨てられるので、覚えと控えは全部手放される（3.6）。
- Integration: 拡大率が変わると描き手だけが作り直され、同じ場所の絵を受け取る。控えは次の `begin_frame` が拡大率の違いを見て捨てる（3.5）。捨てた絵は貸さないだけで、前の描き手の節が参照する間は生きる。
- Integration: 箱の描き手が捨てられた同じ回に新しい描き手が始まると、前の節の札はもう落ちているので、その絵を同じ回に貸しうる。節は消えていて戻らず、絵へ描くのは `Update`、木の組み直しは `PreRenderSurface`、描画は `RenderSurface` なので、古い列が書き換わった絵を描くことは無い。寿命の檻で確かめる。
- Integration: `render_styled_in` が、始めに `begin_frame`（拡大率と合成の色空間を渡す）、`Ok` なら `end_frame`、`Err` なら `fail` を呼ぶ。`fail` は `error!` を足さない（失敗した所が 1 行残している）。
- 描き手を片付けるとき（`ActorRender::discard`）も、節と描き手を落とした後に `end_frame` を呼ぶ。後に描くものが無いフレームでも、使っていない絵を上限に収めるためである。差し込み口が先に消えた描き手（`drop_if_slot_gone`）では呼ばない。その場所の控えは `forget_pictures` が捨て、ほかの actor の退役した描き手の分は、次に描けたフレームか片付けで収まる。
- Validation: `viewbox_draw_pictures_tests.rs`。
- Risks: 上限の数は仮である。温めの後の同じトークで、控えか覚えがあふれたら、定数だけを直す。

### 受け手の層

#### GlyphReuse（`viewbox_draw_glyph_reuse.rs`・`viewbox_draw_glyphs.rs` の子）

**Responsibilities & Constraints**

- `Painter::glyph_run` が、`TranslateColorGlyphRun` の前に `place_run` を呼ぶ。真なら描き終えている。偽なら、今の手順をそのまま続ける。
- 使い回しの入力は `Option<Reuse>` で渡す。色つきの字形の無い行は `None` で、受け手は今と同じ手順だけを通る（1.7）。

```rust
/// 使い回しの入力。`under` は字より先に塗った所（帯）の、的の物理ピクセルの矩形。
/// 帯があるのは行の絵と残りの絵だけで、字の絵と動いている字の絵では空にする。
/// `edged` は、行が、縁の画素が的の絵の寸で変わりうる描きを含むか（続きの絵を区切りと同じ寸で借りる）。
pub(in super::super) struct Reuse { pub pictures: Rc<LayerPictures>, pub under: Vec<PxRect>, pub edged: bool }

impl Painter {
    /// 走りを覚えた絵で描けたら真。偽のとき、的・変換・開いている続きの絵は呼ぶ前のまま。
    fn place_run(&self, origin: Vector2, turned: &Matrix3x2, mode: DWRITE_MEASURING_MODE,
                 run: &DWRITE_GLYPH_RUN, brush: &ID2D1Brush) -> Result<bool>;
    /// 単位を 1 回だけ色の部分へ分け、インクを測り、焼いて切り出す。`tile` は区切りの寸
    /// （`Painter` が持つ。借りた行の絵の寸ではない）。
    /// `None` は、焼く下敷きの右か下からはみ出した単位（覚えず、前の手順で描く）。
    fn bake_unit(&self, unit: &Unit, tile: (u32, u32)) -> Result<Option<GlyphKind>>;
    /// 今の的に先に在るインクと交わらないか。`over_text` なら、単色の字だけの走りとの交わりは数えない。
    fn clear_of(&self, ink: PxRect, over_text: bool) -> Result<bool>;
    /// 今の的にインクを足す。
    fn note_ink(&self, ink: Ink) -> Result<()>;
}

/// 的に先に在るインク 1 つ。
pub(super) enum Ink {
    Rect(PxRect),
    /// 単色の字だけの走りの矩形。塗りの木の字形 1 つの単位は、この上に置ける。
    Plain(PxRect),
    /// 前の手順で描いた、まだ測っていない走りの写し。`clear_of` が要るときに測り、`Rect` へ替える。
    Run(Unit),
    /// 測れない（的の全部と見る）。
    All,
}
```

**単位と位置**

- `Unit` は、単位を描くのに要る物の写しである: 顔・字形の番号・送り・ずれ・変換・原点・筆・測り方。DirectWrite が渡す走りは受け手から戻ると無効になるので、参照では持たない。
- 字形 1 つの単位は、走りの原点に、前の字形の送りの和を足した所を原点にする。`glyphOffsets` はそのまま渡す。
- 鍵には、`turned` の 6 つの値と、単位の原点の 2 つの値を、ビットのまま入れる。装置の座標の端数や整数の位置へは直さない。直すと、切り替わりの上で区別が消える。
- 送りの和で求めた原点で描いた画素は、色つきだけの走りでは、走りをまとめて描いた画素と一致した。

**焼き方**: 次の順で行う。`TranslateColorGlyphRun` を呼ぶのは 1 回だけである（下の「列挙を分ける形」へ戻した場合を除く）。

1. 焼く下敷き（`PictureUse::Bake`・`B8G8R8A8`・乗算済み α）を借り、透明に消す。左上は行の絵の区切りと同じ。寸は、区切りの寸の右と下に `ceil(2 × em × k)` ずつ足し、装置の上限で切る。行の絵より大きくてよい。
2. 単位を色の部分へ分け、部分ごとに、命令の列と焼く下敷きの両方へ同じ呼び出しで描く。変換は `turned`、原点は単位の原点のまま。呼び出しは今の `color_part` と共有し、描き先だけを引数にする。`F16` の筆の色の扱い（`srgb_brush`）も同じである。
3. 命令の列を閉じ、`GetImageWorldBounds` でインクの矩形を求めて外向きに丸める。左右か上下が逆なら、インクは無い。
4. 矩形の左と上を 0 で切る。残りが空なら `Blank`。右か下が下敷きの寸を越えるなら `None`。
5. 切った矩形と同じ寸の絵を作って的にし、透明に消し、恒等の変換・`DrawBitmap`（元の矩形つき・不透明度 1・`NEAREST_NEIGHBOR`）で写す。
6. 的と変換を呼ぶ前へ戻す。失敗した回も戻す。

置くときは、恒等の変換・`NEAREST_NEIGHBOR`・1:1 で、`cut` の左上へ置く。

- 小さな絵へずらして直に焼く形は使わない。整数だけずらしても、装置の上の位置の最後の桁が変わり、切り替わりの近くで画素が違う。
- 焼く下敷きの右と下の余りは、行の範囲の終わりをまたぐ字形のためである。左と上は区切りの縁で必ず切れる（その分は行の絵にも描かれない）ので、余りを持たない。
- **列挙を分ける形**: 測りでは、命令の列への描きと下敷きへの描きで 1 回ずつ列挙した。1 回の列挙を 2 つの的へ描く形は測っていないので、焼いて置く檻（塗りの木と COLR の層）で確かめる。バイトの比べが違えば、段 2 を、命令の列のために 1 回、下敷きのために 1 回列挙する、測ったとおりの形へ替える。そのときの外れた回は、測りと同じ描き直しの 1.9〜2.3 倍に戻る。
- 焼く下敷きは控えから借り、同じ描きの中では消して使い直す。

**インクの測り方**: 色つきの単位と、混ざった走りは、命令の列の `GetImageWorldBounds` で測る。単色の走りは `GetGlyphRunWorldBounds` を外向きに 1 画素広げる。描いている最中に的を命令の列へ替えることは、公式の資料が許している。

**走りの見分け**

- 走りの全部の字形の種類を、`LayerPictures::class` で引く。無ければ `glyph_class` で聞く。
- 種類が `PaintTree` か `Color` の字形だけ（見えない字形は飛ばす）なら使い回しを試す。`Unproven` か、見える `Plain` が 1 つでも在れば、前の手順へ返す。
- 例: 絵文字の書体を指定した横書きの「12😀34」は 1 本の混ざった走りで、前の手順で描く。同じ文字でも、MS Gothic・Yu Gothic UI を指定した行と、縦書きの行では数字と絵文字が別の走りになる。横書きの絵文字は覚えを使う。縦書きの `U8` では、単色の字のすぐ後ろの絵文字は前の字とインクが重なる（MS Gothic・等倍で、数字の画素は 44 まで、絵文字の画素は 41 から。「あ😀漢」も同じ）。塗りの木の絵文字なら覚えを使い、COLR の層の絵文字は前の手順で描く。縦書きの `F16` では、単色の字が続きの絵に入らないので、覚えを使う。
- 代わりの書体の絵文字が何本の走りに分かれるかは、DirectWrite が決める。決まりを仮定せず、届いた走りごとに同じ判定をする。

**2 つの道の共有**

- 今の道と受け手の道は、同じ `Painter::glyph_run` を通り、同じ関数で鍵を作る。鍵が同じ字形は、どちらの道で覚えた絵でも当たる。
- 横書きは、測った範囲（MS Gothic・Yu Gothic UI・Segoe UI Emoji、大きさ 16、`U8`）では、フェードの途中と落ち着いた後で、どの字形の鍵も同じだった。ほかの条件で鍵が違っても、覚えに当たらず焼き直すだけで、画素は変わらない。
- 縦書きは、走りの先頭の字形だけが同じになる。フェードの途中は走りが切れ、先頭でない字形に掛かる変換と原点が、落ち着いた後と違うためである。切り替わりの近くでは 2 つの道が描く画素も違うので、同じ絵を使えば 2.1 に反する。1.3 は見た目の同じ字形を共有する決まりなので、別の字形として覚える（1.5）。
- 結果として、縦書きのフェードでは、先頭でない字形を、途中の場所と落ち着いた場所で 1 回ずつ、合わせて 2 回焼く。同じ台詞の 2 回目からは、どちらも当たる。

**インクの覚え方**

- `Canvas` に「的と矩形」の列を持つ。的は、開いている続きの絵、または今の的である。
- `U8`: 帯の矩形で始め、単色の走り・色つきの走り・その場で塗る打ち消し線を足す。
- `F16`: 判定に入れるのは、続きの絵へ描いた物だけである。色つきの字形は続きの絵へ描き、単色の字は続きの絵を閉じて行の絵へ描くので、続きの絵を開くたびに空から始まる。帯と単色の字は判定に入らない。
- 前の手順で描いた、色つきの字形を含む走りは、次の順で決める。
  1. `F16` で、描き終えたときに続きの絵が閉じていれば（最後の部分が単色の走り）、何も足さない。部分の順は字の順ではない: 「12😀34」は、単色の部分が先に 1 つ、色つきの部分がその後に来るので、開いたまま終わる。
  2. 走り 1 本か、中の全部の字形のインクがもう測ってあれば、その矩形を足す（重なって倒れた色つきだけの走り）。
  3. 確かめていない形式の字形を含む走りは、的の全部を足す（`Ink::All`）。この形式では、`GetImageWorldBounds` が足りることを確かめていない。
  4. ほかは、走りの写しを足す（`Ink::Run`）。混ざった走りと、焼く下敷きからはみ出した走りがこれに当たる。
- 写しを測るのは、同じ的へ後ろの色つきの走りを置こうとして、`clear_of` が呼ばれたときである。写しを 1 回だけ色の部分へ分けて命令の列へ描き、`GetImageWorldBounds` を外向きに丸めた矩形に替える。`F16` では、行の絵へ描かれた単色の部分を除く。単色の部分に当たるたびに命令の列を空から始め直し、最後の単色の部分より後の色つきの部分だけを測る。
- 測った数は、色つきの単位と単色の単位を別々に測ったもので（91,200 か所で足りない画素 0）、混ざった走りをまとめて測ってはいない。矩形が足りることは、部品のテストで読み戻した画素と比べて確かめる。
- 測れなかったときだけ、写しを `Ink::All` に替える。その後の字形は前の手順へ倒れる。

**混ざった走りを測る手間**: 分けて測ると、`TranslateColorGlyphRun` が 1 回増え、その走りの描き直しとほぼ同じ時間が掛かる（§17.7 からの推定）。記録のたびに払わないよう、次の 2 つで減らす。

- 後ろに色つきの走りが来なければ測らない。払うのは、走りの写しを作る手間だけである。
- 測った矩形は、走り 1 本の鍵（`GlyphKey`）で、絵の無い `GlyphKind::Color` として覚える。同じ場所の記録し直しと次の台詞では、鍵を引くだけになる。焼く下敷きからはみ出した走りは覚えない（下敷きの寸は鍵に無く、行が伸びれば焼けるようになる）。単色でない筆の走りも、鍵を作れないので覚えない。

**続きの絵**

- 受け手には区切りの寸を渡す。`to_art` は、借りた行の絵の寸（区切りより大きいことがある）でなく区切りの寸で、控えから `PictureUse::Art` で借り、閉じた後も `Canvas` に持って、同じ描きの中の次の続きに使い直す。使い直す前に `Clear` する。
- 借りた絵は行より大きいことがある。`close` の `DrawImage` に、行の寸の範囲を渡す。

**Implementation Notes**

- Integration: `Painter` の `unsafe impl Send`・`Sync` の `// SAFETY:` に、`Rc` の置き場と走りの写しも、描いたスレッドの外へ出ないことを書き足す。`Rc` の写しは `Draw` の 1 回の間だけ持つ。置き場の借りは 1 回の呼び出しの中で返し、D2D を呼ぶ間は持たない。
- Validation: 画素の檻と `glyphs_drawn` の数え。
- Risks: 初めて描く字形のある行は重くなる。問い合わせを 2 回した測りでは、描き直しの 1.9〜2.3 倍だった。採った形の量は 8.7 で記録する。
- Risks: COLR の層のまれに違う描きを焼くと、その絵は手放すまで使われる。使い回さない描きでも同じ違いが出るので、直す対象にしない。

#### RowFaces（`viewbox_draw_underline.rs`）

```rust
/// 行の字形の走りの顔と字形の形。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct RowFaces {
    /// どれかの顔が絵の形の字形を持つ（か読めない）。今の `draws_bitmap_glyphs` の答え。
    pub bitmap: bool,
    /// どれかの字形が色つき（か読めない）。
    pub color: bool,
    /// 縁の画素が的の絵の寸で変わりうる描きを含む: 打ち消し線の矩形・輪郭で塗る大きな字・
    /// 変わらないことを確かめていない形式の字形を持つ（か形が読めない）顔。
    pub edged: bool,
}
pub(crate) fn row_faces(layout: &IDWriteTextLayout, scale: f32, origin: (f32, f32),
                        class: &mut dyn FnMut(&IDWriteFontFace, u16) -> GlyphClass)
    -> Result<RowFaces, TextLayerError>;

/// 一致を確かめた形式だけ。
const REUSABLE_FORMATS: DWRITE_GLYPH_IMAGE_FORMATS =
    DWRITE_GLYPH_IMAGE_FORMATS_COLR | DWRITE_GLYPH_IMAGE_FORMATS_COLR_PAINT_TREE;

/// 字形 1 つの走りを `TranslateColorGlyphRun` へ渡して種類を聞く。
/// `paint` は塗りの木の段（`ID2D1DeviceContext7::GetPaintFeatureLevel`）。塗りの木を頼まないなら `None`。
pub(crate) fn glyph_class(factory: &IDWriteFactory2, face: &IDWriteFontFace, glyph: u16,
                          paint: Option<DWRITE_PAINT_FEATURE_LEVEL>) -> GlyphClass;
```

- 走査の受け手は、顔の全体への `GetGlyphImageFormats`（引数なし）が色の形式を含む走りの、顔と字形の番号だけを集める。種類を引くのは走査の後で、色つき（`PaintTree`・`Color`・`Unproven`）が 1 つ見つかれば残りは引かない。色の無い書体だけの行では、1 回も聞かない。
- 種類は `LayerPictures::class` を通して引くので、当たる行では `TranslateColorGlyphRun` を呼ばない。
- `glyph_class` の決まり: `DWRITE_E_NOCOLOR` か、色の形式の部分が 1 つも無ければ `Plain`。部分が塗りの木 1 つだけなら `PaintTree`。ほかで、色の形式の部分がどれも `REUSABLE_FORMATS` の内なら `Color`。ほかと、聞けなかったときは `Unproven`。書体が持つ形式ではなく、部分ごとの形式で決める。頼む形式と段は、描くとき（`Painter::translate`）と同じにする。
- `paint` は呼び手が渡す。`IDWriteFactory8` と `ID2D1DeviceContext7` の両方が在るときだけ、装置の文脈から取った段を `Some` で渡し、`IDWriteFactory8` の口で聞く。`None` なら `IDWriteFactory4` の口で、塗りの木を頼まずに聞く。種類の表の `paint_tree` は `paint.is_some()` である。
- 字形 1 つずつ聞くのは、COLR の層の部分が元の字形ではなく層の字形の番号を持ち、走り全体の答えからは字形ごとの種類を決められないためである。
- `glyph_inks` も同じ `RowFaces` を返す。`PicturePlan::bitmap_faces` は `faces: RowFaces` に替える。`range_independent` の決まりは `faces.bitmap` を使い、今と変えない。

### 行の記録と節の層

#### RecordPaths（`viewbox_draw_record.rs`・`viewbox_draw_fade.rs`）

`bake_tile` の振り分け:

| 合成の色空間 | 色つきの字形 | 描き方 |
|---|---|---|
| `U8` | 無い | `DrawTextLayout`（今と同じ） |
| `U8` | 在る | `draw_layout_as`（`ColorPath::Direct`・使い回しあり）。打ち消し線・効果の色が在っても同じ |
| `F16` | 無い | `draw_layout_as`（`ColorPath::Art`・使い回しなし＝今と同じ） |
| `F16` | 在る | `draw_layout_as`（`ColorPath::Art`・使い回しあり） |

- 色つきの字のオプションが無いときは、今と同じ描き方のままにする。
- `bake_fade_tile` は、`plan.faces.color` が真の行だけ `Reuse` を渡す。
- 絵を作っていた 4 か所（行の絵・残りの絵・字の絵・動いている字の絵）は `LayerPictures::take` に替える。動いている字の絵のほかは、絵が区切りより大きいことがあるが、`put_still` と `place` はもう元の矩形を渡しているので、置く所は変えない。
- `EndDraw` が通ったら `finish_art` を呼ぶ。
- 丸の印の絵は命令の列に参照されないので、控えには入れない。`dots` が 64 枚なら、足す前に空にする。

**省ける記録し直し**（5.7）

```rust
/// viewbox_draw_nodes.rs: 条件に合う行の鍵だけを忘れる。
pub(crate) fn forget_where(&mut self, stale: impl Fn(&LineKey) -> bool);
/// viewbox_diff.rs: 行のどれかの字で、装飾の番号の指す見た目が 2 つの表で違うか。
pub(crate) fn restyled(&self, before: &StyleTable, now: &StyleTable, default: &TextLook) -> bool;
```

- `request_clear` は `forget_lines` を立てない。ほかの物（行の配置・筆・途中の字の絵）は今と同じく捨てる。
- 台詞の切れ目で、前の台詞の書体の名前の並びのどれかが別の顔に解けたときは、全部の行の鍵を忘れる。
- `sync_lines` は、消去の要求（`planner.clear_pending()`）が立っている回に、`key.fade().is_some()` か `key.restyled(前の表, 今の表, 既定)` が真の行だけを忘れる。比べる「前の表」は、描き手が最後に成功した同期の表の写しを持つ。表は 1 つの台詞の間は足すだけなので、写しは中身が変わった回だけ取り直す。
- `forget_lines` が立っているか、既定の書式・印・向きが変わった回は、今と同じく全部を忘れる。記録の失敗も今と同じ。
- 途中の字を持つ行は残さない。その絵の覚えは切れ目で捨てるので、鍵が同じでも焼き直す（既存の檻が固定している）。
- **消去の要求が立っていて行が 1 つでも在る回は、何も書かなくても `sync_lines` は真を返す。** 当たり行の写しは消去のときに外されていて、`present_actor` は真のときだけ作り直す。偽を返すと、残した行の選択肢が押せなくなる。
- 残した行の節・命令の列・札には触らない。画素も、映る時刻も変わらない。

#### NodeHolds（`viewbox_draw_nodes.rs`）

```rust
pub(crate) struct RecordedLine {
    pub list: D2D1CommandList,
    pub content: PxRect,
    pub range_independent: bool,
    /// 命令の列が参照する絵の札。
    pub holds: Vec<PictureHold>,
}

/// 節の命令の列が参照する絵の札。
#[derive(Component)]
pub(crate) struct LinePictures(Vec<PictureHold>);

fn draw_content(recorded: RecordedLine) -> (VisualDrawContent, LinePictures);
```

命令の列と札はいつも同じ `insert` で替わり、節が消えると一緒に落ちる。3 種類の絵の返る時期は次のとおりで、どれも札の数だけで決まる（4.5）。

| 絵 | 札を持つ所 | `Freed` になる時 |
|---|---|---|
| 行の絵 | 節 | 節の中身が替わるか、節が消えた時。押し出された行は、薄れの期限・戻り・全部の放しで節が消えた時（4.3） |
| 残りの絵 | 節と `FadeRow` | 焼き直しで両方が替わった時 |
| 字の絵・動いている字の絵 | 節と `FadeRow` | 分け方が変わって `reuse` が捨て、節も新しい列に替わった時。落ち着くだけの回は `FadeRow` が持ち続ける（4.4） |

`request_clear`・`forget_fade_pictures`・`retire_fade_pictures` が `FadeRow` を先に捨てても、節の札が残るので絵は貸されない。

### 印の面と拡大率

#### ArrowPictures（`marker_surface.rs`）

```rust
/// 場所の矢印の絵（上と下で 1 枚ずつ）。テストでは、作った枚数の欄 `made` も持つ。
pub(crate) struct ArrowPictures { held: RefCell<[Option<(Arc<MarkerImage>, ComposeMode, ID2D1Bitmap1)>; 2]> }
```

`MarkerKind` で引き、`Arc` と合成の色空間が同じなら覚えた絵を使う。違えば作り直して入れ替える。`MarkerSurface` は `Rc<ArrowPictures>` を持ち、場所の絵の物を `pub(crate)` の口で受け取る（`attach` と `draw` の公開の形は変えない）。描き手と印の面が作り直されても、絵は残る。作った後は描き込まないので、いくつの命令の列から参照されてもよい。作れなかった絵は覚えず、今と同じく `Err` を返す。

#### ScaleContract（`region.rs`）

```rust
pub struct ScaleContract { pub scale: f32 }
impl ScaleContract { pub fn new(scale: f32) -> Self; }
```

不正な値の `warn!` と 1.0 への縮退は変えない（7.2）。`author_dpi_defaults_to_96` を消し、`scroll_marker_tests.rs` の `UNIT` から欄を消す。ほかのテストは引数だけを直す。直す前に `git grep` で呼び手と読み手を数え直し、本番の読み手か `crates/areka-emo-text` の外の呼び手が在れば止めて報告する（7.5）。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| 絵を作れない・描く途中の失敗・`EndDraw` の失敗 | フレームは `Err`。`fail` がその場所の覚えと控えを捨てる。`sync_lines` が鍵を忘れ、次のフレームで全部の行を描き直す | 失敗した所の `error!` 1 行（今の `device_err`） |
| インクを測れない（色つきの単位） | 上と同じ | 同上 |
| 単色の走りか、前の手順で描いた走りのインクを測れない | 的の全部をインクと見て、後ろの色つきの走りを前の手順へ倒す | `debug!` |
| 字形の種類を聞けない | `Unproven` と見る。行は受け手へ回し、走りは前の手順で描く（画素は同じ） | 記録しない（今の `note_face` と同じ） |
| 置き場をもう借りている（作りの誤り） | その回は使い回さずに描く。`Drop` の中では何もしない | `error!` |

`update_draw_trees` は、もう在る木では前の `unit_rect` を使うので、図形を作れずに古い列が残ることは無い（`crates/wintf/src/ecs/graphics/visual/systems.rs`）。

## Testing Strategy

使い回しの入切は、`#[cfg(test)]` のスレッドごとの切り替え `REUSE_OFF`（`viewbox_draw_record.rs`）で行う。真にすると、どの行も色つきの字形の無い行として記録するので色つきの行も前の手順で描き、`take` はいつも新しい絵を作る。

数えは `PictureStore` の `#[cfg(test)]` の欄で行う: `made` と `lent`（`PictureUse` の種類ごとの、作った数と貸した数）・`glyphs_drawn`（色つきの字形を描いた数。インクを測るための命令の列への描きは数えない）・`glyphs_placed`（覚えを使った数。覚えた絵を的へ置いた回数で、インクだけの件を引いた回は数えない）・`inks_measured`（インクを測った回数）・字の絵の覚えの件数と量。丸の印は今の `dots_baked`、矢印は `ArrowPictures` に足す `made` で数える（印の面は作り直されるので、面の側では数えない）。

較正は `PictureStore` の `#[cfg(test)]` の欄 `fault: Fault` で行う。値は `None`・`LendHeld`（札の残る絵も貸す）・`IgnoreInk`（重なりの判定をしない）・`DropPlace`（変換の平行移動と原点を鍵に入れない）・`MakeOne`（控えに在っても 1 回だけ作る）である。壊した走りで比べが食い違うことを、同じテストの中で確かめる。

**まれに違う画素**: COLR の層では、同じ直の描きをくり返しただけで、まれに画素が違った。塗りの木では、測った見本 1 つで、`U8`・`F16` とも 24,576 回のうち 0 回だった。バイトの一致を求めるテストは、次の共通の形（`viewbox_draw_test_support.rs`）を使い分ける。

- `same_pixels`（COLR の層の見本のほかの全部）: 1 回でも違えば、その場で失敗させる。見本の名前と違う画素の数を添える。描き直して比べることはしない。控え・手放し・寿命の誤りは、いつも出るとは限らず、空の置き場から始め直すと、誤りを起こした状態が消えるためである。
- `same_colr_pixels`（COLR の層の見本だけ）: 違ったら両方を空の置き場から描き直し、3 回とも違ったときだけ失敗させる。違った回は、見本の名前と違う画素の数を出力に残す。使い回しに関係の無い直の描きどうしでも違うので、1 回の違いでは誤りと言えないためである。たまにしか出ない誤りは、この形では見逃しうる。控え・手放し・寿命のテストには使わない。
- 塗りの木のテストが 1 度だけ赤になり、次の走りで緑になったときも、回し直して済ませず、原因を調べる。
- `differs`（較正）: 3 回とも違うことを求める。まれな違いを合格に数えない。
- `switches`（切り替わりを探す）: 塗りの木で、同じ位置を 2 回描いて比べる。違えば、位置を添えて失敗させる。1 つの刻みで調べる回数に上限を置き、越えたら位置を添えて失敗させる（`research.md` §18.4）。
- 主な見本は塗りの木で描く。COLR の層は、`Painter` の塗りの木の口を外すテストの切り替えで、少ない見本だけを別のテストに分け、`same_colr_pixels` で比べる。
- 数えの固定（`glyphs_drawn`・`made`）は、画素の描き直しと混ぜない。

### Unit Tests

- 置き場（`viewbox_draw_pictures_tests.rs`）: 札の残る絵を貸さない・`Freed` をその回に貸さない・収まる最小の絵を選ぶ・動いている字の絵は同じ寸だけを貸し、頼んだ寸ちょうどで作る・字形の種類は 1 度だけ聞く・ほかの場所の絵を貸さない・拡大率か色空間が替わったら前の控えを貸さない・使った順に手放す・`fail` と `Drop` で 0 になる・上限より大きい字の絵を覚えない（3.1〜3.3・3.6・3.7・4.1・4.2）。
- 上限の檻: 上限を小さくした置き場で、上限を越える種類の絵文字を順に描き、毎フレームの終わりの量と、手放した字形を描き直した画素を確かめる。2 つの場所の合計でも確かめる（3.8）。
- 鍵と単位（`viewbox_draw_glyph_reuse_tests.rs`）: 変換の 6 つの値と原点の 2 つの値のどれか 1 つが 1 ビットでも違えば別の鍵になる。太字・縦書き・色空間・筆の色でも同じ。焼く下敷きの寸が違っても同じ鍵になる。半画素ずれた 2 か所に置く見本で、`DropPlace` は画素が食い違う（1.5）。
- 先に在るインク: 混ざった走りの矩形が、読み戻した画素を切り替わりの両側で囲む。混ざった走りの後ろの色つきの走りは、離れていれば「置く」、重なれば「置かない」になる。後ろに色つきの走りが無ければ測らず、同じ場所の 2 回目も測らない（`inks_measured` で見る。2.3・2.5）。
- 2 つの道の共有: 横書きでは、フェードの途中で覚えた絵が落ち着いた後の今の道で当たり、`glyphs_drawn` が 0 になる。逆の順でも同じ。縦書きでは、走りの先頭の字形が当たり、先頭でない字形は初めての回だけ焼く。同じ台詞の 2 回目は、どちらの向きも 0 になる（1.3）。縦書きの先頭でない字形の見本は、1 本の走りで重ならない、絵文字の書体の 1️⃣2️⃣ で組む。
- 省ける記録し直し: 切れ目と同じフレームに同じ行が出ると `line_records` が増えず、選択肢の当たり行は残る。違う行・途中の字を持つ行・番号の意味が変わった行は記録し直す。残した回の画素は、新しく付けた区画の 1 フレーム目と一致する（5.7）。
- 走査: 絵文字の書体の数字だけの行は `color` が偽で、`DrawTextLayout` を通る。単色の書体だけの行は 1 回も種類を聞かない（1.7）。

### Pixel Tests（実 GPU・`viewbox_draw_reuse_{pixels,rows,runs}_tests.rs`）

- 組み合わせ: `U8`・`F16` × 横書き・縦書き × 拡大率 1.0・1.25・1.5・2.0。「使い回しなし」「初めて」「覚えた後」の 3 つをバイトで比べる（2.1・2.2・2.6）。
- 見本と位置は `research.md` §18 をもとに組む。行の描きを受け手へ直に渡すテストでは、切り替わりの両側の位置を必ず含める。描き手を通すテストでは、位置は配置が決めるので、拡大率と行の並びで散らす。
- 見本: 端数の位置の違う所に置いた絵文字・単色の字の間の絵文字・並んだ絵文字・つないだ絵文字（`FAMILY`）・字間を詰めて重ねた並び・ホバーの帯の上・帯の縁をまたぐ所・打ち消し線・下線・右から左の走り・途中の字を持つ行（薄れ・動き）（2.3・2.4）。
- 走りの見本: ❤️・1️⃣・👨‍👩‍👧・国旗・「12😀34」。「12😀34」は、MS Gothic・Yu Gothic UI では、縦横とも、`U8`・`F16` とも絵文字が覚えを使う（1.1）。絵文字の書体を指定した横書き（混ざった走り）では前の手順になる（2.5）。どちらも数で確かめる。
- 混ざった走りの後ろの見本（書体は Segoe UI Emoji・横書き）: 「12😀34ああ🍎」は、「12😀34」が前の手順、離れた 🍎 が覚えを使う。「12😀🍎」は、🍎 だけに効果の色を付けて走りを切り、字間を 10 広げると 🍎 が覚えを使い、10 詰めると前の手順になる。`F16` の「12😀」は続きの絵が開いたまま終わるので、`F16` でも先に在るインクを見ていることが分かる。走りが見込みどおり分かれることも確かめる（1.1・2.5）。
- 見本ごとに、覚えを使った数（`glyphs_placed`）と前の手順へ倒れた数を明示の数で固定する。どれも倒れて緑になる空振りを防ぐ。
- 較正: `IgnoreInk` は、違いの出る見本だけで食い違いを確かめる。`U8`・塗りの木で、帯の上の、中で字形が重なる走り（縦書きの 😀🍎🌈・字間を 10 詰めた 😀🍎🌈・👨‍👩‍👧）と、単色の字の上の、中で重なる走り（█👨‍👩‍👧）である。COLR の層では、単色の字の上の字形 1 つ（█🫧）も使う。帯の上の字形 1 つや、`F16` の重なりは、塗りの木では判定を外しても違わないので、画素の較正に使わず、「置かなかった数」を固定する。
- 書体が無ければ、名前を添えて失敗する（2.8）。飛ばす形の `installed` は写さない。
- 直す前に足す檻（9.5・`research.md` §18.3）: 絵文字と打ち消し線・効果の色・縦書きの組み合わせで、`U8` の `DrawTextLayout` と `ColorPath::Direct` がバイトで一致すること。既存の見本には、絵文字と打ち消し線の組が無い。
- 既存の檻（`tests/reveal_*`・`tests/scroll_fade_*`・`viewbox_draw_*_tests.rs`）は、期待する値と除く画素を変えずに緑にする（2.7）。

### Life Tests（`viewbox_draw_picture_life_tests.rs`）

- 押し出された行が薄れている間に新しい行を描く。フェードの途中で字が足される。動いている字が落ち着く。どれも、前から見えている行の画素が変わらない。
- 3 つとも `LendHeld` で画素が食い違う（4.7）。
- 箱の描き手が捨てられた同じ回に新しい描き手が控えから借りても、描かれる画素が崩れない（4.1）。
- 上限を 0 にして字の絵を手放しても、表示中の行の画素が変わらない（4.8・`viewbox_draw_reuse_limit_tests.rs`）。
- 控えから借りた絵と新しい絵で、行の画素がバイトで一致する（4.6）。

### Count Tests（`actor_picture_count_tests.rs`・`actor_repeat_talk_tests.rs`・`marker_surface_tests.rs`）

- 同じトーク（絵文字・印・フェード・動き・矢印を含む）を 4 回流し、2 回目から後の作った数を固定する。`made` が数えるのは `PictureUse` の 6 種類で、矢印の絵は `ArrowPictures` の `made`、丸の印の絵は描き手の `dots_baked` で別に数える。流れの始めには必ず切れ目を置き、行が同じ場所に来るようにする。仮の数はどれも 0 である。違えば、2 回目から後が同じ数で `lent` より少ないことを確かめ、実の数で固定する。色つきの字形・続きの絵・焼く下敷き・矢印が 0 でなければ、要件 5.3 に反するので直す。
- `lent` は、同じ記録の回数をこの spec の前の手順で描いたときに作る枚数に等しい（焼く下敷きは新しい種類なので除く）。`made` の合計が `lent` の合計より少ないことも確かめる（5.4）。
- 2 回目から後の `glyphs_drawn` は 0（8.10）。前の手順へ倒れる並び（混ざった走り・先に在るインクと重なって置けない走り）は覚えに無い字形なので、この台本には入れない。走りの中だけで重なる並びは、走りの単位で覚えを使うので入れてよい。
- 温めの後の、覚えの件数と量（場所の合計）を出力に出して記録する。縦書きの絵文字の書体で 😀🍎🌈 を 1 字ずつ現す台詞（走りの単位が字のたびに増える並び）も流し、2 回目の `glyphs_drawn` が 0 であることと、増えた件数を記録する。
- 台本には、パラレルの流れの `\s` で、まだ現れていない字が別の場所へ移る形（`state_reroute.rs`）を入れない。覚えは場所ごとなので、移った先で初めて描く字形は焼き直しになる。
- シェル内バルーンで、`ClearAll` の後のフレームに文字が届く台詞をくり返しても、2 回目から後の `glyphs_drawn` と矢印の `made` は 0（1.4・1.6・5.3）。同じフレームに届く形だけでは、描き手が残って空振りする。
- 装置の替わり・actor を忘れる・箱の定義の入れ替えの後は、その場所の覚えと控えが 0 になる（3.6）。
- `MakeOne` で数が 1 つ増え、比べが食い違う（5.5）。
- 覚えと控えが在っても、中身の変わらないフレームは今の門（`frame_gate_hits`）で抜ける（9.2）。

## 前後の測り

### Timing check（8.1〜8.9）

- 使い捨ての `#[ignore]` のテストを `src/` に置き、`REUSE_OFF` の `true` と `false` を回ごとに逆の順で入れ替える。`true` は、色つきの行も `DrawTextLayout`、控えも使わない＝この spec の前の手順である。本線には残さない。
- 見本・組・回数は `text-reveal-fade` の `research.md` §9.2 と同じにし、絵文字 6 つの行を足す。`debug`・`U8` で測る。
- 1 フレームの時間と、字形を描く呼び出し（`DrawTextLayout`・`draw_layout_as`・`draw_layout_split_at`）の時間を、「覚えにある字形だけの行」と「初めての字形を含む行」に分けて採る。
- 測る間だけ負荷テストの机（`--desk test,sole`）を取る。
- 「初めての字形を含む行」では、種類の問い合わせ・焼きの手間がそれぞれ見えるように、字形が初めての回と、描く場所だけが初めての回を分けて採る。
- 判定は要件 8.5 の中央値の比べで行う。満たさない組は数を開発者に示す。測った数と測っていないもの（`F16`・release）は `research.md` に残す。

### Memory check（6.1〜6.8）

1. 開発者に、管理者の端末で `tools/perf/heap-trace-broker-install.ps1` を 1 回走らせるよう頼み、済んだことを確かめる。
2. `talk-rig.ps1 -WithStack` を 1 本採る。失った buffer か event が 0 でなければ判定に使わず、採り直すか報告する。
3. 87 B と 224 B の 1 トークあたりの数を、行の記録と矢印に分けて、3 回の記録と並べて `research.md` に書く。
4. 1.8 個・0.46 個を両方とも下回れば「減った」と書く。そうでなければ「減ったとは言えない」と書き、残った経路と作る回数の前後を開発者に示して判断を待つ。実装は取り下げず、上限や画素の決まりも自分の判断では変えない。

## 着地の順

| 段 | 中身 | タスクの数 |
|---|---|---|
| 1 | M1〜M11 の測りと、止める条件の判定 | 4 |
| 2 | ファイルの骨・直す前の見え方の檻（9.5）・`RowFaces` | 3 |
| 3 | 置き場の「覚え」の側・鍵・場所の絵の持ち主 | 3 |
| 4 | インク・判定・焼いて置く。2 つの道への結線。画素の檻と上限の檻 | 6 |
| 5 | 矢印と丸の印・省ける記録し直し | 3 |
| 6 | 置き場の「控え」の側・札・6 種類の絵の借り。寿命の檻・回数の檻 | 7 |
| 7 | 件 2 | 1 |
| 8 | 時間の測り・メモリの確かめ・単色の字に重なる塗りの木の字形 1 つの例外（8.4）・締め | 4 |

合計は 31 である。段 3〜4 の間は、行の絵を今までどおり作る。段 6 で初めて寿命の危険が入る。

## Performance & Scalability

- 当たった字形の手間は、種類の表の引き当て・鍵の引き当て・矩形の比べ・`DrawBitmap` 1 回である。`TranslateColorGlyphRun` は呼ばない。単色の走りへの問い合わせは、受け手の今の手順の中に残る。混ざった走りの後ろでは、場所ごとに初めの 1 回だけ、混ざった走りを測る問い合わせが増える。
- 覚えの量の目安（計算だけで、測っていない）: 字の絵 1 枚は、大きさ 16・k 1.0 で約 4 KB、大きさ 24・k 2.0 で約 12 KB である（測った隙間と送りから計算）。8 MiB には大きい方でも約 700 枚が入るので、字形 1 つの単位だけなら、先に効くのは 256 件の上限になる。
- 覚えの件数の目安: 見本の台詞（絵文字 7〜8 つ）では、描く場所まで鍵に入れると、1 つの台詞の初回に平均 7.5 件（96 回で 720 件）増えた。これは字形 1 つの単位だけを、1 つの場所で数えた値で、256 件は約 34 の台詞に当たる。次の分は数えていないので、実際に覚えていられる台詞はこれより少ない。
  - 走り 1 本の単位（下の項）。
  - インクだけの件（インクの無い単位・混ざった走り）。
  - 256 件を分け合う、ほかのバルーン。
  - 縦書きのフェードで、途中の場所と落ち着いた場所に 1 件ずつ要る、走りの先頭でない字形。
- あふれても画素は変わらず、失うのは使い回しの効きと、作る絵の枚数の少なさ（5.4）である。手放した字形は描き直す（3.4）。1 つの台詞の中の描き直しと、近いうちにくり返す台詞が当たれば効きの大半は残ると見て、上限は変えない。回数の檻で実の件数を記録し、温めの後の同じトークであふれたら、数だけを直す。
- **1 字ずつ伸びる走りの単位**: 縦書きの 😀🍎🌈 のようにインクが重なる走りは、字が足されるたびに別の走りになり、鍵も替わる。n 個の絵文字を 1 つずつ現すと、字形の単位が n 件、2 個目からの走りの単位が n − 1 件増える（計算だけ）。途中の長さの絵は、その台詞の中ではもう当たらない。それでも、ほかと同じく覚える。
  - 同じ台詞をくり返すと、途中の長さも同じ順に現れて当たる。覚えなければ、2 回目も字のたびに焼き直しになり、5.3 と 8.10 に反する。描く時点では、その走りがまだ伸びるかも分からない。
  - 台詞がくり返されなければ、途中の長さは二度と使われず、使った順で先に手放される。いま記録し直している行の絵は、当たるたびに使った順が新しくなるので、途中の長さより後まで残る。
  - 目安（計算だけ）: 8 個が 1 本に並ぶ台詞は 15 件で、256 件は約 17 の台詞に当たる。大きさ 24・k 2.0 では 1 つの台詞が約 0.45 MB になり、8 MiB は約 18 の台詞に当たるので、2 つの上限にほぼ同時に届く。
  - 初めて現すときは、字のたびに走り 1 本を焼くので、使い回さない描きより重い。軽くなるのは、並びが伸び終わった後の描き直しと、2 回目の台詞からである。
  - くり返す台詞の全部が上限に入らないと、使った順で手放す決まりでは、当たる前に手放し続けることがある。この場合も画素は変わらない。ただし、1 字現すたびに字形の絵と走りの絵の 2 枚を焼くことがあり、1 つの台詞で作る絵の枚数がこの spec の前より多くなりうる。要件 5.4 は温めた絵がどれも上限に収まる場合の決まりなので、この場合には掛からない。見本の台詞であふれるかは、回数の檻で確かめる。
- 控えの量の目安: 800×80 画素の行の絵は、`U8` で約 250 KB、`F16` で約 500 KB である。待機中も、場所が片付くまで最大 16 MiB を持ち続ける。
- `F16` の 1 行に色つきの続きが何度も現れても、続きの絵は 1 枚で足りる。

## 設計の話し合いで決めたこと

2026-12-23 に開発者が、すべて推奨案で一括承認した。

| # | 論点 | 決めたこと |
|---|---|---|
| 1 | シェル内バルーンの覚えが台詞ごとに消える | 文字の層の本体が、場所ごとに覚え・控え・矢印を持つ |
| 2 | 位置の扱いと、測りの合格の線 | M1 は違う画素 0 だけを合格とする。測りで端数だけの鍵が外れたので、描く場所が同じときだけ当てる形にする。2 つの道の鍵は M11 の答えに従う |
| 3 | 使い回せない字形が混ざった走り | 見えない字形は飛ばす。見える単色の字形の混ざった走りは、分けると画素が変わりうると分かったので、走り全体を前の手順で描く |
| 4 | 上限の数 | 覚え 8 MiB・256 件、使っていない控え 16 MiB・256 枚。枚数は、48 字が 1 字ずつ動いて現れる行（144 枚を順に使う）が収まる数で、小さい絵 256 枚の GPU のメモリは実測から約 1.5 MB。ふだん効くのは量の上限 |
| 5 | 場所の間で字の絵を分け合うか | 分け合わない |
| 6 | 重なった並びで走りの単位を試すか | 色つきだけの走りで試す |
| 7 | 失敗した回の扱い | その場所の覚えと控えを全部捨てる |

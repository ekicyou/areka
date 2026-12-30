# Design Document: balloon-image-layer

## Overview
**Purpose**: ゴーストの作者が `\_b[ファイルパス,x,y]` で書いた画像を、バルーンの絵の座標に置く。文字の下か上か、スクロールに付いて動くか動かないかを選べる。exe/dll に入っているアイコンと TIFF のページを、座標の画像と文中の画像の両方で読めるようにする。

**Users**: 台詞の背景や重ね絵を使うゴーストの作者と、その台詞を読む利用者が使う。

**Impact**: 今は「知らないタグ」として捨てている座標の形を、文中の画像と同じ合図 `\_b` で運ぶ。文字の並び（`TextItem`・序数・折り返し）には触れない。座標の画像の無い台本は、合図も並びも画素も変わらない。

- 「上流」は `.kiro/specs/balloon-inline-image/` を指す。**上流はまだコードになっていない**。上流の型と関数の名前は、上流の `design.md` に書かれたものである。
- コードの行と関数は、2026-12-23 の作業ブランチ（`0a34cf7`）で読んで確かめた。その後に着地した `parallel-visual-script`（`9f4e417`）は、触る所の差だけを見て「ほかの設計との合わせ方」に足した。Windows のビルド・テスト・SSP は**どれも動かしていない**。確かめていない点は【未確認】と書き、「実装で最初に測ること」に集めた。

### Goals
- 座標の 3 つの形・`fixed`・`background`・`foreground`・リソース・TIFF のページを読む。
- 文字の下の画像は、半透明のバルーンでもバルーンの絵の不透明度を変えない（3.3）。
- フレームの刻みがどこに当たっても、画像が同じ位置に落ち着く（4.2）。
- 画像だけの台詞でも、文字のある台詞と同じにバルーンを出す（7.9）。

### Non-Goals
- 文中の画像の並び（上流が持つ）。
- 画像の URL・プラグインのフォルダの探索・パスの中の環境変数・PSD などのレイヤー名・動く画像の再生。
- 箱とシェルの絵の前後（`balloon-element-order` が持つ）。

## Boundary Commitments

### This Spec Owns
- `\_b[…]` を文中・座標・読めない形に振り分ける関数と、リソースの指し方の読み（`image_form.rs`）。
- 命令 `Instruction::PlacedImage` と、長さ 0 の `\_b` の合図。
- exe/dll からアイコン 1 つを取り出して画素にする読み手（`areka-emo-atlas` の `icon`）と、TIFF のページを選ぶ口。
- 場所ごとの座標の画像の列 `PlacedImages`（時刻・寿命・送りの基準）と、「場所に見せる物が在るか」を答える 3 つの関数。
- 座標の画像を描く段・まとめの節・窓の子の面（`placed_image_layer.rs`・`actor_placed_image.rs`）。
- `dump_balloon` に座標の画像を重ねること。
- 台帳の座標の 3 行と `inline` の 3 行の注記、`doc/compat-architecture.md` §8 の行。

### Out of Boundary
- 上流の部品のうち、読み込みのスレッド・支度を待つ口（`CueSink::prepare`・`is_ready`）・束の届け方・`TextItem::Image`。変えずに使う。
- 文字の行の描画（`viewbox_draw_*`）。使わなくなる型の印の腕を消すほかは触らない。
- `DrawPlan`・`DrawNodes`・合成メモ。バルーンの絵の計画に画像を入れない。
- `balloon_visibility_*`（判断の式）。渡す数の中身だけが変わる。
- 上流の文書。要件の決めが替わることは、PR の本文で次の棚卸へ申し送る。

### Allowed Dependencies
- 依存の向きは今のまま: `areka-parsers` → `dola` → `areka-sakura` → `areka-emo-atlas`・`areka-emo-present` → `areka-emo-text` → `areka-runtime` → `areka-session` → `areka`。左の crate は右の crate を引かない。
- 上流の `InlineImageTag`・`InlineImage`・`InlineImages`・`InlineImageSink`・`load_images`・`ImageFiles`・`ElementDecoder::decode_bytes`・`log_head`。
- wintf の `VisualTransform`・`VisualGroup`・`VisualDrawContent`・`OwnSurface`・`MixMode`（どれも今ある公開の型）。
- 外部クレートは足さない（`Cargo.lock` は動かない）。`areka-emo-atlas` にテスト用の機能 `test-support` を足し、`areka-runtime`・`areka` の `[dev-dependencies]` から付ける。
- アイコンの読みに Windows の API を使わない。WIC を使うのは、PNG の中身と TIFF だけである。

### Revalidation Triggers
- 上流の `InlineImageTag`・`InlineImages` の鍵・`ImageFiles`・`BytesError` が、設計と違う形で着地した → `image_form.rs`・読み込みのつなぎ。
- 窓の子の並びの式が変わる → 「窓の子の並び」。
- `emo-surface` の子が「まとめの節 1 つ」でなくなる → 文字の下の画像の置き場所。
- 見える字の数の数え方が変わる → `shown_things`。
- `arrange_lines` の引数か置き場が変わる → 送りの基準。

## Architecture

### Existing Architecture Analysis
- 文字の面は文字の領域（validrect）の大きさで切れ、原点もその左上である。座標の画像はバルーンの絵の左上から数えて絵の全体に描くので、この面には置けない。
- バルーンの絵は `emo-surface` の描画面 1 枚に描かれ、子は原寸のまとめの節 `emo-surface-group` 1 つである（`mount.rs:190-222`）。同じ描画面の節は、後の子ほど手前に描かれる。
- wintf の `VisualGroup` は、中身を透明な 1 枚に描いてから、指定の重ね方で親へ重ねる（`visual/group.rs`）。`SOURCE_ATOP` のまとめを重ねる WARP のテストが既に在る（`composite_group_tests.rs` の `source_atop_group_redraws_its_rect_clip_and_matches_full_bytes`）。
- 矢印の面は窓の直接の子で、文字の面の直前に在る（`marker_surface.rs`）。差し込み口が隠れても残るので、見えるかどうかを自分で合わせている（`actor_present.rs:633-642`）。
- 文字の提示は、入力が前と同じなら抜ける（`actor_present.rs:87`・`actor_frame_whole.rs`）。文字の範囲が潰れた場所は描かずに戻る（`actor_present.rs:263-269`）。座標の画像はこの 2 つの後ろに置けない（3.11）。
- 画像の合図が届くと、`TextLayerState` の中の束から引ける（上流の `InlineImages`）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Parsers[areka-parsers]
        Form[image form]
        Tag[InlineImageTag]
    end
    subgraph Sakura[areka-sakura]
        Compile[compile and strict points]
    end
    subgraph Atlas[areka-emo-atlas]
        Icon[icon reader]
        Page[tiff page]
    end
    subgraph Runtime[areka-runtime]
        Load[inline image load]
        Resource[load resource]
        Phases[visibility and text phases]
    end
    subgraph EmoText[areka-emo-text]
        State[PlacedImages]
        Shown[shown things]
        Stage[placed image stage]
        Layer[placed image layer]
    end
    subgraph Present[areka-emo-present]
        Picture[balloon picture surface]
    end
    Dump[dump balloon]
    Form --> Tag
    Tag --> Compile
    Tag --> Load
    Tag --> State
    Load --> Resource
    Resource --> Icon
    Load --> Page
    Compile --> State
    Load --> State
    State --> Shown
    Shown --> Phases
    State --> Stage
    Stage --> Layer
    Layer --> Picture
    Layer --> Dump
```

矢印は、値か呼び出しの流れる向きである。

**Architecture Integration**:
- 型: 「画像を手に入れる所」（読み・リソース・束）と「置いて描く所」（列・段・面）を、上流の束 `InlineImages` で切る。前半は文中の画像だけで確かめられ、後半は画像の出どころを知らない。
- 保つ形: 純粋な計算と COM の分離、`PlaceKey` の表、入力が同じなら書かない守り、記録してから返す失敗。
- 新しい部品の理由: 座標の画像は文字の提示の門と潰れの判定の外で描くので、文字の段と別の段が要る。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 台本の読み | `areka-parsers`（既存） | 振り分け・座標・リソースの番号 | 純粋 |
| アイコン | 自前の純粋な Rust（`std::io::{Read, Seek}`） | PE の資源の木・大きさの選び・BMP の画素 | `unsafe` も Windows の API も使わない |
| 画像 | WIC（既存） | アイコンの中の PNG・TIFF のページ | 束縛に `IWICBitmapDecoder::GetFrameCount` を足す |
| 描画 | wintf の節・Direct2D（既存の束縛） | まとめの節と画像の節 | 新しい束縛は無い |

## 主な決定

`research.md` §10 の 15 項目への答えである。比べた案は `research.md` §4〜§7 と §12 に置く。

| # | 項目 | 決定 | 理由 |
|---|---|---|---|
| 1 | 文字の下の画像の描き場所 | 案 C。`emo-surface` の 2 番目の子に `SOURCE_ATOP` のまとめの節を 1 つ足し、その中に画像の節を並べる | 半透明でも 3.3 を満たすのはこの案だけ。絵の α が変わらないので、当たりも変わらない（3.10） |
| 2 | 文字の上と箱の描き場所 | 案 B。窓の子の面を文字の面の直前（上）に、箱の下の画像は箱の文字の面の直後に置く。画像の在る間だけ持つ | 矢印の面と同じ形。中の画像の節は 1 と同じ作り |
| 3 | `areka-emo-present` の受け口 | `TextSlotView::picture()` が `emo-surface` の実体を答えるだけ。節を足すのも消すのも文字の層 | 差し替えで絵の面が替わると、装着先の値（`TextSlotBinding`）が変わり、段が作り直す。入れ直しの専用の道が要らない |
| 4 | 状態の持ち方と「見せる物が在るか」 | T1。`ActorTextState` に欄 `placed: PlacedImages`。答える口は `has_content`（在るか）・`content_count`（在る数）・`shown_things`（時刻までに見せる物の数）の 3 つ。数え方の本体は `placed_image.rs` の純粋な関数 1 つに置く | 文字の並びに触れないので 1.5・11.5 が作りで満ちる |
| 5 | スクロールの基準と丸め | Q を時刻で行う。画像の現れる時刻までに現れた字で並べた自動の送りを基準にする。`x × k` を画素に丸めてから送りを足す | 下の「スクロールの基準」 |
| 6 | 振り分けと命令・合図 | `image_form.rs` の純粋な関数 1 つ。命令は `Instruction::PlacedImage { args }`、合図は同じ運搬名 `\_b` で長さ 0。受け手は同じ関数で見分ける | 命令を分けると `check_script` などの漏れをコンパイラが止める。運搬名が同じなら、担当の表と読み込みは変えずに済む |
| 7 | 資源の取り出し方 | R1（自前の PE の読み手）。頼まれた番号か ID が無いときは `SystemResources\<名>.mun` を読む | 指されたファイルを実行ファイルとして開かないので、6.12 が作りで満ちる。`.mun` も同じ読み手で読める |
| 8 | アイコンの絵から画素 | S2。BMP の絵は自前で読み、PNG だけ `decode_bytes` へ渡す | 6.10 の決まり（全部 0 なら抜き型）を WIC の動きに頼らずに満たし、Windows に依らずテストできる |
| 9 | TIFF のページの口 | `ElementDecoder::decode_page_bytes`（既定の中身つき）を足す。上限の鍵にページとリソースの番号を足す | `decode_bytes` の形と上流のテストを変えない |
| 10 | 大きい exe の読み方 | `ImageFiles::open` が返す `Read + Seek` から、要る所だけ読む。256 MiB は取り出すアイコンのデータに当てる | exe 全体をメモリへ読まない（6.14） |
| 11 | `dump_balloon` の重ね方 | 文字の下に画像が在るときだけ、背景の画素を「画面の絵の面の写し」に替える | 画面と同じ画素になる。CPU で `SOURCE_ATOP` を計算し直さない |
| 12 | 窓の子の並び | 場所が窓の子に持つ面を手前と奥に分けて数える関数を 1 つ置き、並びの式はそれを足すだけにする | `balloon-markers`・`balloon-element-order` の式のどちらにも同じ形で入る |
| 13 | `actor_present.rs` の切り出し | しない（+8 行の見込み）。着手時に 985 行を超えていたら、`arrange_lines` を `actor_arrange.rs` へ移す | 移し先は `text-typesetting` の設計が決めた名前。先に移っていれば何もしない |
| 14 | `ImageSeam`・`FixedOverlaySeam` | 2 つとも消す | 使わない型の説明が、別の置き場所を約束したまま残る |
| 15 | 2 本に分けるか | 分けない（要件の議題 13）。タスクを「画像を手に入れる所」→「置いて描く所」の順に並べる | 前半は、後半を待たずに文中の画像だけで確かめ終えられる。`research.md` §13 |

### 文字の下の画像の重ね方
まとめの中では画像どうしを `SOURCE_OVER` で重ね、まとめ全体を `SOURCE_ATOP` でバルーンの絵へ重ねる。バルーンの絵の色と不透明度を `Cb`・`αb`、画像を順に 1・2 とすると、答えの色は `Cb(1−α1)(1−α2) + αb(C1(1−α2) + C2)`、不透明度は `αb` になる（色は乗算済み）。画像を 1 枚ずつ `SOURCE_ATOP` で重ねたときと同じ式である。

この形で次が決まる。
- フェードは画像の節の `Visual.opacity` で当てる。層がまとめの中に閉じるので、`SOURCE_ATOP` は壊れない。
- スクロールは画像の節の位置（`Arrangement.offset`）を書くだけで、命令の列を記録し直さない。
- `emo-surface` は k 倍で描かれる。まとめの節に `VisualTransform` で `1/k` の拡大を付け（節の描画は `Arrangement.scale` を読まない・`visual/world_visual.rs:330-335`）、中の座標を物理の画素にする。送りの整数の画素がそのまま使え、画像も元の大きさから 1 度だけ伸ばされる。バルーンのタグの倍率は縦横同じ正の値なので（`tag_scale.rs:141`）、`1/k` は 1 つの数で足りる。
- まとめの中の節は、自動で別の描画面へ上がらない。バルーンの絵のまとめも、後ろに `SOURCE_OVER` でない中身が在ると上がらない（`promotion_shape.rs` の `later_overlap`）。絵の面は 1 枚のままになる見込みで、WARP で確かめる【未確認】。

**SSP の測りが仮の答えと違うとき**: 直すのはまとめの節の重ね方の定数 1 つ（`UNDER_MIX`）と要件 3.3 である。「透けた所でも画像が見える」なら `SOURCE_OVER` にする。このときバルーンの絵の α が画像の所で増えるので、3.10 を守るための当たりの直しが要る。測りの答えが出た時点で要件へ戻し、当たりの扱いを決めてから進む。

### スクロールの基準
画像 1 つの位置は、`round(x × k)` に「基準の送り − 今の送り」を文字の行と同じ向きで足したものである。`fixed` なら足さない。今の送りは、文字の描き手が面に反映した `scroll_state().committed`（文字の描き手が無ければ 0）を読む。手で戻したときも同じ値が変わるので、画像も一緒に動く。

基準は**画像の現れる時刻までに現れた字で並べたときの、自動の送りの位置**とする。「画像より前に書かれた字の数」では決めない。長さ 0 の合図なので、次の字は画像と同じ時刻に現れる。`…\n\n\_b[a.png,10,10]次` のように次の字で行が増えて送りが起きると、書かれた順の数を基準にした画像は、初めて見えたフレームでもう 2 行ずれている。要件 4.2 の「見えているバルーンの座標」に合うのは時刻の方である。

時刻の数は、追記で字の時刻が置き直されると変わる（`fit_to_seen` は見せ終えた字の時刻を追記の時刻へそろえる）。そこで、追記を当てる直前に、現れた画像ごとに「その画像の時刻までに現れた字の数」を、時刻をそろえる前の時刻の列で数えて画像に固定する。追記の時刻までの数ではない。固定した後は時刻を見ない。

フレームが飛んでも、時刻と字の数だけで決まるので答えは同じになる。計算は、`FrameKey`（`actor_present.rs:845`）と同じ入力（字の数・項目の数・追記の切れ目 `cuts`・配置の入力・拡大率・全文の先読みの番号・消した回数）のどれかが変わったときだけ行う。先読みの無い台本では、後から届く字で折り返しが変わるので、項目の数も要る。

### 見せる物の数え方
`research.md` §3.4 の 12 か所の扱いを次に決める。右の欄に挙げた口のほかに、画像の有無を見る式を書かない。

| 読む所 | 使う口 |
|---|---|
| `balloon_shown_glyphs`（隠した時刻で止める所も同じ）・`refresh_shown_boxes`・`observe_visible` へ渡す数 | `shown_things` |
| `box_still_shown`・`sync_boxes`・`sync_box_bindings` の 2 か所・`glyphs_at`（追記で足された物の数） | `has_content`・`content_count` |
| `next_reveal`（`scale_text.rs`） | 字の時刻の列と、`PlacedImages::times` の両方を渡す |
| `PlaceFrame`（`actor_frame_whole.rs`） | 現れた画像の数の欄を 1 つ足す。画像が現れたフレームで門が開き、箱の写しと手動の送りの判断が走る |
| `balloon_visibility_decision.rs` | 変えない（数だけを受け取る） |
| `balloon_places`・`place_frame` の「対象か」 | 変えない。座標の画像は別の段が描くので、文字の無い場所に文字の面を作らない |
| `ActorTextState::is_empty`・`lookahead.rs` | 読み手は全文の先読みだけで、先読みは文字の並びだけを扱うので、今のコードのままなら変えない。上流が `lookahead.rs:290-298` の「字を足した」の判定に運搬名 `\_b` を足すので、`form` が `Inline` の物だけに絞る条件を 1 つ足す |

箱の写し（`refresh_shown_boxes`）は、提示に成功した場所に加えて、画像の現れた箱も見る。文字の範囲が潰れた箱は文字の提示が「描かなかった」と答えるためである。

`shown_things` は「その時刻までに見える字の数 ＋ 現れた画像の数」を返す。`text-combine-upright` が先に着地していれば、字の数は `shown_glyphs_at` の答えを使う。

### 窓の子の並び
手前から次の順に固定する（括弧の物は、在るときだけ）。

- 普通のバルーン: 矢印 →（状態の印の面）→（文字の上の画像）→ 差し込み口 → `emo-surface`（中の 2 番目の子が、文字の下の画像のまとめ）
- 箱 1 つ: 矢印 →（状態の印の面）→（文字の上の画像）→ 箱の文字の面 →（文字の下の画像）

`window_children_of(place) -> PlaceWindowChildren { front, text, back }` が、場所が持つ面の数を答える。`box_child_index` は、手前の箱の 3 つの数の和と、自分の `front` だけ後ろへずらす。`marker_child_index` は、文字の上の画像の面が在ればその直前を答える。文字の範囲が潰れた箱は `text` が 0 で、画像の面だけを持つ。

### ほかの設計との合わせ方
設計が `main` に在る相手の決めに従う。

| 相手 | 分け合う所 | 先に着地していたら | 後から着地するなら |
|---|---|---|---|
| `balloon-inline-image` | 部品の全部 | **必ず先**。`/kiro-validate-design` で型の形を確かめる | — |
| `balloon-markers` | 窓の子の並び・`marker_child_index`・`box_child_index`・`dump_balloon_layers.rs`・`actor_box.rs`・`actor.rs`・`scale_text.rs` | 状態の印の面を `front` に数え、画像の上の面をその奥に挿す。`LayerKind` に `Picture`・`PlacedOver` を足す | 相手の「自分より奥の物のうち最も手前の物の直前」に、画像の上の面が入る。相手の `LayerKind` へ、この spec の 2 つを移す |
| `balloon-element-order` | 箱の挿す位置の式・`VisualMount`・`sync_boxes` | 「すぐ奥の層」基準の式に、奥の箱の 3 つの数の和と自分の `back` を足す。箱を動かすときは画像の面も一緒に動かす。普通のバルーンの窓は層を分けないので、`picture()` は層 0 を答える | 相手の「面の数（文字の面と印の面）」を `window_children_of` に替える |
| `text-typesetting` | `arrange_lines` の移し先 | `actor_arrange.rs` の側で、見える数を引数に受ける形へ分ける | 分けた 2 つの関数ごと移る |
| `text-combine-upright` | 見える字の数（`shown_glyphs_at`・`shown_count`）・`apply_append_keeping` | `shown_things` の字の数に使う。基準の計算も `shown_count` を通した数で並べる。追記の画像の切り方を `apply_append_keeping` に入れる | 相手が数を直す 2 か所（`balloon_shown_glyphs`・`refresh_shown_boxes`）は `shown_things` の中の 1 か所になる |
| `text-ruby` | 設計が無い | 座標の画像は `TextItem` でないので掛からない | 同じ |
| `choice-marker-styling` | `actor_present.rs`（+4）・`canvas.rs`・`viewbox_draw_fade.rs` | 行の場所だけを合わせる。`ImageSeam` の削除は腕 2 つ | 同じ |
| `balloon-font-file` | `actor_box.rs`・`actor.rs`・`actor_present.rs`（増えない） | 行の場所だけ | 同じ |
| `emo-text-color-glyph-reuse` | `actor_present.rs`（+8）・`marker_surface.rs`（`ArrowPictures`）・`actor.rs` | 絵の置き場 `PictureStore` は字と矢印の物なので使わない。座標の画像は段の一覧に持つ | 同じ |
| `balloon-delete`・`zorder-front-back` | 重なりなし（`areka/balloon_delete`・`areka-placement` を触る。emo-text・台本の読み・`dump_balloon` に触らない） | — | — |
| `parallel-visual-script`（着地済み・`9f4e417`） | 流れで当てる命令の網羅の `match`（`areka-sakura/src/parallel.rs` の `read_in_flow`・`tag_name`）・`compile.rs`（848 行）・`state*.rs` | パラレルの流れの中では、文字・`\_l`・`\f` と同じに `PlacedImage` を読み捨てて記録する（`false`・綴りは `\_b`）。`doc/parallel-script.md` の「読み捨てるタグ」に 1 つ足す | — |
| `click-wait-tag` | 矢印の `present_markers` を `actor_marker.rs` へ移す・待ちの印の面・`EmptyPages` | 待ちの印の面を `front` に数える。画像の足された所で `EmptyPages::text_added` を通し、`page_cleared`・`head_cleared` へ渡す `had_text` を `has_content` で求める。台詞の途中の全消去の合図 `ClearPage` でも、全部の場所の画像を文字と一緒に消す。`dump_balloon` の待ちの印の層は、文字の上の画像の手前に置く | 相手が同じ 4 つを入れる |
| `sakura-embed-directive` | `\![embed]` の続きの始まり（`Playback::start_main`）と、画像の支度の待ち（`CueSink::prepare`・`is_ready`）・`actor.rs` の切り出し | 続きをすぐ始める道でも、`start_main` で支度を頼む。`is_ready` が偽なら、起点を押さず `advance_to_last_tick` も呼ばずに、ふつうの開始と同じ道で次の刻みへ回し、読み終えた後の最初の刻みで始める（5.5）。`actor_slot.rs` が在れば、`TextSlotBinding::picture` はそこに足す | 相手が、続きをすぐ始める前に `is_ready` を見る。文中の画像でも同じ（PR の本文で相手へ渡す） |
| `text-reveal-keyframe` | `state_reveal_fade.rs` の `finish_fades`・`lookahead.rs`・`actor.rs` | 座標の画像には、作者の決めた動きを当てない。フェードだけを使う（7.3） | 相手が同じ事を確かめる |
| `talk-fast-forward` | 速く進めた時の `TextMsg::Advanced` → `finish_fades` | `finish_fades` が画像も「いきなり」にするので、足す物は無い。速く進めた時に画像も出し切ることを確かめる | 同じ |
| `talk-flow-tags` | `\_s` の組・`compile.rs` | 座標の画像の合図も、文中の画像と同じに組の全員へ置き、7.12 のテストを足す | `\_s` は今のコードでは効かないので、相手が腕と 7.12 のテストを足す（PR の本文で `talk-flow-tags` へ渡す） |
| `range-choice-tag`・`balloon-break-position`・`script-impact-tiers` | 命令の網羅の `match` | `PlacedImage` は字に数えない（`fills_range` は偽・`glyphs_of` は 0 字・鍵は `_b`） | 相手の `match` でコンパイルが止まる |

`PURE_SOURCES` の数は、どの順でも「その時点の数 ＋ 5」にする。`9f4e417` の時点で 126 なので、上流の 8 を足した後なら 134 → **139** である。`crate-tangle-src-folders` が先なら、同じ名前のファイルを相手の決めたフォルダに置く。

`actor_present.rs` は今 962 行である。増える見込みは、上流 1〜2・`choice-marker-styling` 4・`emo-text-color-glyph-reuse` 8・`talk-flow-tags` 3・この spec 8 で、全部入っても 987 行になる。`text-typesetting` は約 67 行、`click-wait-tag` は `present_markers` の分を減らす。

## File Structure Plan

行数は 2026-12-23 の `wc -l`。上限は 1 ファイル 1,000 行。

### 新しいファイル
```
crates/
├── areka-parsers/src/sakura/
│   ├── image_form.rs                 # ImageForm・IconRef: 文中・座標・読めない形の振り分けと、整数・リソースの番号の読み
│   └── image_form_tests.rs
├── areka-sakura/src/
│   └── compile_placed_image_tests.rs # 長さ 0 の合図・点・記録
├── areka-emo-atlas/src/
│   ├── icon.rs                       # load_icon・IconError（組を選び、画素にする）
│   ├── icon/
│   │   ├── pe_resources.rs           # PeResources: 見出し・区画・資源の木を Read + Seek で読む
│   │   ├── pe_resources_tests.rs
│   │   ├── group.rs                  # 組の目録と、32×32 に近い絵の選び
│   │   ├── group_tests.rs
│   │   ├── dib.rs                    # BMP の絵 → 乗算済み BGRA（抜き型・全部 0 の α）
│   │   ├── dib_tests.rs
│   │   └── pe_test_support.rs        # テスト用の PE をバイトで組む（機能 test-support）
│   ├── icon_tests.rs
│   └── decode/wic_arm_page_tests.rs  # TIFF のページ
├── areka-runtime/src/
│   ├── inline_image_load_resource.rs # リソースの道: 場所・.mun・範囲の読み・失敗の理由（inline_image_load の子）
│   └── inline_image_load_resource_tests.rs
├── areka-emo-text/
│   ├── src/
│   │   ├── placed_image.rs           # PlacedImage・PlacedImages・置き場所の計算・見せる物の数（純粋）
│   │   ├── placed_image_tests.rs
│   │   ├── state_placed_image.rs     # 合図の適用・消去・追記・時刻の置き直し（state の子・純粋）
│   │   ├── state_placed_image_tests.rs
│   │   ├── actor_placed_image.rs     # 段 present_placed_images・基準の計算・面の入れ替え（actor_present の子）
│   │   ├── actor_placed_image_tests.rs
│   │   ├── placed_image_layer.rs     # COM: まとめの節・画像の節・窓の子の面・描く道具・読み戻し
│   │   └── placed_image_layer_tests.rs
│   └── tests/placed_image_readback_test.rs # WARP の読み戻し
└── areka/src/
    ├── mcp/dump_balloon_placed_gpu_tests.rs
    └── runtime_tests/placed_image_script_tests.rs  # 台本からの通し
```

`areka-emo-text/src/lib.rs` の一覧: `PURE_SOURCES` に `placed_image.rs`・`placed_image_tests.rs`・`state_placed_image.rs`・`state_placed_image_tests.rs`・`actor_placed_image.rs` の 5 本。`SOURCES_OUTSIDE_THE_PURE_SCAN` に残りの 3 本。emo-text の「1 本だけの席」を使う。

### Modified Files

**画像を手に入れる所**
- `areka-parsers/src/sakura/inline_image.rs`（上流の新しいファイル）— `InlineImageTag` に振り分けの答え・リソース・`--source`・`fixed`・上下を足す。
- `areka-parsers/src/sakura/{model.rs（189）, decode.rs（494）, mod.rs}` — `Instruction::PlacedImage` と `_b` の腕。
- `areka-sakura/src/compile.rs`（667）— 腕 1 つ（約 12 行）。着手時に 950 行を超える見込みなら、`talk-flow-tags` の設計が決めた切り出し（`choice_timeout.rs`）を先に行う。`parallel-visual-script` の着地で 848 行に増えたので、上流の分を足した後に余裕が 100 行を切る見込みである。
- `areka-sakura/src/strict.rs`（250）— `inline_image_points` の条件と、読めない引数の文面。
- `areka-seriko/src/looper_trigger.rs`（387）— 上流が足す `\_b` の腕に、文中の画像だけを数える条件 1 つ。
- `areka/src/mcp/check_script_judge.rs`（155）— 腕 1 つ。
- `areka-emo-atlas/src/decode.rs`（612）・`decode/wic_arm.rs`（360）・`lib.rs`・`Cargo.toml`、`crates/tool-bindings/src/areka-emo-atlas.txt` と作り直す `bindings.rs` — ページの口と `GetFrameCount`。
- `areka-runtime/src/inline_image_load.rs`（上流の新しいファイル）— リソースとページの枝・`ImageFiles::open`・上限の鍵・記録の欄 `at`。
- `areka-runtime/Cargo.toml`・`areka/Cargo.toml` — `[dev-dependencies]` の `areka-emo-atlas` に `test-support`。

**置いて描く所**
- `areka-emo-present/src/presenter/read.rs` — `TextSlotView::picture()`。`mount.rs` は「唯一の子」という説明文 2 か所（`:16`・`:98`）だけを直す（`surface_entity()` は在る）。
- `areka-emo-text/src/state.rs`（797）— 欄 `placed`・合図の腕・`apply_origin_notice` の 1 行・子の宣言。
- `areka-emo-text/src/state_decoration.rs`（751）— `clear_content` の 1 行。
- `areka-emo-text/src/state_reveal_fade.rs` — `finish_fades` が画像も「いきなり」にする。
- `areka-emo-text/src/state_append.rs`（144）— `fit_to_seen`・`start_append` で画像の列を扱う呼び出し。
- `areka-emo-text/src/actor.rs`（888）— `TextSlotBinding::picture`・欄 `placed_layers`。
- `areka-emo-text/src/actor_present.rs`（962）— `present_frame` から段を呼ぶ・`observe_visible` へ渡す数・`arrange_lines` を見える数で呼べる形に分ける・子の宣言。
- `areka-emo-text/src/actor_frame_whole.rs`（214）・`actor_append.rs`（136）・`actor_box.rs`（582）・`actor_fade.rs`（150）— 「見せる物の数え方」と「窓の子の並び」、`wants_next_frame` に途中の画像を足す。
- `areka-emo-text/src/{surface.rs, surface_window_child.rs, surface_tests.rs, canvas.rs, viewbox_draw_fade.rs, viewbox_draw_frame_render_tests.rs}` — 使わない型の印 2 つを消す。
- `areka-emo-text/src/lookahead.rs`（394）— 「字を足した」の判定を文中の画像だけに絞る（上流の形を着手時に確かめる）。
- `areka-runtime/src/frame/scale_text.rs`（373）— `next_reveal` へ画像の時刻も渡す。
- `areka/src/mcp/dump_balloon.rs`（249）— 重ねる面。

**触らない**: `balloon_visibility_phase.rs`（973）・`balloon_visibility_decision.rs`・`look.rs`・`viewbox_draw_glyphs.rs`・`consumer_ledger.rs`。

**記録（実装の終わり）**: `doc/ukadoc-coverage/ledger/sakura-script.toml`・`doc/compat-architecture.md` §8・`doc/ssp-mcp/{areka-tools.md, dump-images-diff-areka.md}`・`doc/parallel-script.md`。

## System Flows

### 1 フレームの順

```mermaid
sequenceDiagram
    participant Advance as advance phase
    participant State as TextLayerState
    participant Vis as visibility phase
    participant Text as present frame
    participant Stage as placed image stage
    participant Wintf as wintf render
    Advance->>State: apply due cues
    Vis->>State: shown things
    Text->>Text: text layout and committed scroll
    Text->>Stage: present placed images
    Stage->>State: visible images and base counts
    Stage->>Stage: positions opacity and layers
    Wintf->>Wintf: redraw changed surfaces
```

段は文字の提示の後に走るので、同じフレームの送りの位置を読む。文字の提示が門で抜けたフレームでも段は走る。座標の画像も面も無ければ、最初の比べだけで戻る。

### リソース 1 つの判定の順

```mermaid
flowchart TD
    A[書かれた引数] --> B[番号とパスに分ける]
    B --> C{座標か引用符が読めないか}
    C -->|はい| X[出せない]
    C -->|いいえ| D{URL か}
    D -->|はい| X
    D -->|いいえ| E{外部扱いで ネットワークのパスか}
    E -->|はい| X
    E -->|いいえ| F[talk path で解いて開く]
    F -->|無い| X
    F -->|PE として読めない| X
    F --> G{番号か ID の組が在るか}
    G -->|はい| J
    G -->|いいえ| H[SystemResources の mun を開く]
    H -->|無い| X
    H --> I{番号か ID の組が在るか}
    I -->|無い| X
    I -->|はい| J[32 に近い絵と大きさの上限]
    J -->|越える| X
    J --> K[画素にする]
```

ファイルに触るのは `F` が初めてで、番号を外したパスの判定 `E` はその前にある（6.14）。ここから先は上流の切り抜き・拡大縮小へ進む。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 座標に 1 つ置く | ImageForm, PlacedState | `Instruction::PlacedImage` | |
| 1.2 | `opaque` の形 | InlineImageTag | `alpha` | |
| 1.3 | オプションを全部当てる | InlineImageTag | `read` | |
| 1.4 | 名前の読み方 | InlineImageTag | 上流の `read` | |
| 1.5 | 文字の位置を変えない | PlacedState | `items`・序数に触れない | |
| 1.6 | 原点は絵の左上 | PlacedGeometry | `place_at` | |
| 1.7 | 縦書きでも同じ向き | PlacedGeometry | `place_at` は書字方向を送りにだけ使う | |
| 1.8 | 負の数 | ImageForm, PlacedGeometry | `PlacedAt { x: i32, y: i32 }` | |
| 1.9 | 読めない座標 | ImageForm | `FormFault::Coordinates` | 判定の順 |
| 1.10 | 拡大率 | PlacedGeometry | `ScaleContract` | |
| 2.1 | 番号つきの文中の画像 | ImageForm | `image_head` | |
| 2.2 | 整数 3 つ | ImageForm | `image_head` | |
| 2.3 | 整数 2 つと 1 つ | ImageForm | `image_head` | |
| 2.4 | 引用符の中の番号 | ImageForm | `image_head` | |
| 2.5 | 引用符の無い base64 | ImageForm | `FormFault::UnquotedBase64` | |
| 3.1 | 文字の下 | PlacedLayer | `emo-surface` の 2 番目の子 | 1 フレームの順 |
| 3.2 | 文字の上 | PlacedLayer | 差し込み口の直前の面 | |
| 3.3 | 不透明度を保つ | PlacedLayer | `UNDER_MIX`＝`SOURCE_ATOP` | |
| 3.4 | 透けた所でも見える | PlacedLayer | 別の面・`SOURCE_OVER` | |
| 3.5 | 後に書いた方 | InlineImageTag | `ImageLayer` | |
| 3.6 | 絵の大きさで切る | PlacedLayer | 面の寸＝`image_limit` | |
| 3.7 | 後の画像が手前 | PlacedLayer | 節の順＝列の順 | |
| 3.8 | 矢印と印が手前 | WindowOrder | `window_children_of` | |
| 3.9 | 箱の下の画像 | PlacedLayer | 箱の文字の面の直後の面・`SOURCE_OVER` | |
| 3.10 | 押せる場所を変えない | PlacedLayer | `HitTest::none()`・絵の α を変えない | |
| 3.11 | 文字の範囲が無い | PlacedStage | 潰れの判定の外 | 1 フレームの順 |
| 4.1 | 文字と一緒に動く | PlacedGeometry, PlacedStage | `committed` | 1 フレームの順 |
| 4.2 | 送った後に出る | PlacedStage | `base_position` | |
| 4.3 | `fixed` | PlacedGeometry | `place_at` | |
| 4.4 | 上下の両方に効く | PlacedGeometry | 上下を見ない | |
| 4.5 | 送りを変えない | PlacedState | 配置に入らない | |
| 4.6 | 範囲の外でも描く | PlacedLayer | 薄れの入力を持たない | |
| 4.7 | 自動へ戻す | ShownThings | `observe_visible(shown_things)` | |
| 5.1 | 読み方は上流と同じ | InlineImageLoad | 上流の `load_images` | |
| 5.2 | 透過 | InlineImageLoad | 上流の `InlineImageAlpha` | |
| 5.3 | 切り抜きと拡大縮小 | InlineImageTag | `crop`・`placed_size` | |
| 5.4 | 上限と合計 | InlineImageLoad | 同じ運搬名なので 1 つの合計 | |
| 5.5 | 始まりだけ待つ | InlineImageLoad | 上流の `is_ready`。`\![embed]` の続きは「ほかの設計との合わせ方」 | |
| 6.1 | 番号 | PeResources, IconPixels | `IconRef::Index` | 判定の順 |
| 6.2 | リソース ID | PeResources | `IconRef::Id` | 判定の順 |
| 6.3 | 両方で使える | ResourceLoad | 束へ同じ `InlineImage` | |
| 6.4 | 番号なしは 0 番 | InlineImageTag | `IconRef::Index(0)` | |
| 6.5 | `--source` の番号 | InlineImageTag | `source_index` | |
| 6.6 | 番号が勝つ | InlineImageTag | `SourceUnused` | |
| 6.7 | 32×32 に近い絵 | IconGroup | `choose` | |
| 6.8 | TIFF のページ | PageDecoder | `decode_page_bytes` | |
| 6.9 | 使わない `--source` | InlineImageTag, InlineImageLoad | `SourceUnused`・`SourceUnreadable` | |
| 6.10 | アイコンの透過 | IconPixels | `dib_to_bgra` | |
| 6.11 | 無い番号・ページ | ResourceLoad | `IconError`・`BytesError::NoPage` | 判定の順 |
| 6.12 | プログラムを動かさない | PeResources | ファイルとして読むだけ | |
| 6.13 | 場所の範囲 | ResourceLoad | 上流の `resolve_in(MasterOnly)` | |
| 6.14 | 上限とネットワーク | ResourceLoad | `is_remote_path`・データの長さ | 判定の順 |
| 6.15 | 別のファイルのアイコン | ResourceLoad | `mun_path` | 判定の順 |
| 7.1 | 後ろの字を遅らせない | compile | 長さ 0 | |
| 7.2 | 前の字より先に出さない | PlacedState | `reveal_at` | |
| 7.3 | フェード | PlacedStage | `fade_opacity` | |
| 7.4 | `\c` | PlacedState | `clear_content` | |
| 7.5 | 新しいトーク | PlacedState | `ClearAll` | |
| 7.6 | 追記 | PlacedState | `PlacedImages::cut` | |
| 7.7 | 取り除かない | PlacedState | 列に足すだけ | |
| 7.8 | 面の切り替え | PlacedStage | 状態は残り、面だけ作り直す | |
| 7.9 | 画像だけの台詞 | ShownThings | `shown_things`・`has_content` | |
| 7.10 | 出せない画像だけ | PlacedState | 束に無ければ足さない | |
| 7.11 | 画像だけでも押せる | ShownThings | `refresh_shown_boxes`・`shown_things` | |
| 7.12 | `\_s` の組の全員 | compile, PlacedState | 組の全員への合図（文字と同じ道） | |
| 8.1 | 理由の記録 | InlineImageLoad | `inline_image_unavailable` | |
| 8.2 | 止めない | InlineImageLoad | 失敗は束に無いだけ | |
| 8.3 | 扱わない指し方 | InlineImageTag, InlineImageLoad | `url`・`environment_variable` | |
| 8.4 | 知らないオプション | compile | `inline_image_option_ignored` | |
| 8.5 | 1 度・256 文字 | InlineImageLoad | `log_head` | |
| 8.6 | 文中のリソース | ResourceLoad | 上流 9.1 の道 | |
| 9.1 | 知らないタグと言わない | ImageForm | `UnknownTag` の印を付けない。パラレルの流れの中は、読み捨ての 1 件だけを答える | |
| 9.2 | 読めない引数 | StrictPoints | `InlineImageUnreadable` | |
| 9.3 | 無視した | StrictPoints | `InlineImageIgnored` | |
| 9.4 | ファイルを見ない | StrictPoints | 引数だけを読む | |
| 9.5 | `dump_balloon` | DumpLayers | 背景 → 文字 → 上の画像 → 印 → 矢印 | |
| 10.1 | 座標の 3 行 | 記録の作業 | 台帳 | |
| 10.2 | `inline` の 3 行 | 記録の作業 | 台帳 | |
| 10.3 | 対応表 §8 | 記録の作業 | 「記録に書くこと」 | |
| 10.4 | `check_script` の説明 | 記録の作業 | `areka-tools.md` | |
| 11.1 | 位置と見た目 | Testing Strategy | | |
| 11.2 | スクロール | Testing Strategy | | |
| 11.3 | 残り方と画像だけ | Testing Strategy | | |
| 11.4 | リソース | Testing Strategy | `pe_test_support` | |
| 11.5 | 画像の無い台本 | Testing Strategy | | |
| 11.6 | SSP の測り | 実装で最初に測ること | | |
| 11.7 | 実機 | Testing Strategy | | |

## Components and Interfaces

部品とファイルの対応: ImageForm＝`image_form.rs`／InlineImageTag＝`inline_image.rs`（parsers）／compile と StrictPoints＝`compile.rs`・`strict.rs`・`check_script_judge.rs`／PeResources＝`icon/pe_resources.rs`／IconGroup＝`icon/group.rs`／IconPixels＝`icon.rs`・`icon/dib.rs`／PageDecoder＝`decode.rs`・`wic_arm.rs`／InlineImageLoad＝`inline_image_load.rs`／ResourceLoad＝`inline_image_load_resource.rs`／PlacedState＝`state_placed_image.rs`／PlacedGeometry・ShownThings＝`placed_image.rs`／PlacedStage＝`actor_placed_image.rs`／PlacedLayer＝`placed_image_layer.rs`・`presenter/read.rs`／WindowOrder＝`actor_box.rs`／DumpLayers＝`dump_balloon.rs`（`balloon-markers` の後は `dump_balloon_layers.rs`）。

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| ImageForm・InlineImageTag | areka-parsers | 引数を読む唯一の関数 | 1.1〜1.4, 1.8, 1.9, 2, 3.5, 6.4〜6.6, 6.9 | 上流の `InlineImageTag` (P0) | Service |
| compile・StrictPoints | areka-sakura・areka | 長さ 0 の合図と点 | 7.1, 8.4, 9.1〜9.4 | InlineImageTag (P0) | Event |
| PeResources・IconGroup・IconPixels | areka-emo-atlas 純粋 | アイコン 1 つを画素にする | 6.1, 6.2, 6.7, 6.10〜6.12 | `decode_bytes`（PNG だけ・P1） | Service |
| PageDecoder | areka-emo-atlas | TIFF のページ | 6.8, 6.11 | WIC (P0) | Service |
| InlineImageLoad・ResourceLoad | areka-runtime | 場所・上限・記録 | 5, 6.3, 6.9, 6.11〜6.15, 8 | `talk_path` (P0) | Batch |
| PlacedState | areka-emo-text 純粋 | 画像の列と寿命 | 1.1, 1.5, 4.5, 7.2, 7.4〜7.7, 7.10 | `TextLayerState` (P0) | State |
| PlacedGeometry・ShownThings | areka-emo-text 純粋 | 置き場所と数 | 1.6〜1.8, 1.10, 4, 7.9 | `ScaleContract` (P0) | Service |
| PlacedStage | areka-emo-text 結線 | 毎フレームの段 | 3.11, 4.1, 4.2, 7.3, 7.8 | `arrange_lines` (P0) | Service |
| PlacedLayer・WindowOrder | areka-emo-text COM | 節と面 | 3.1〜3.10, 4.6 | wintf (P0) | Service |
| DumpLayers | areka | 書き出し | 9.5 | PlacedLayer (P0) | Service |

### 台本の読み

#### ImageForm と InlineImageTag

| Field | Detail |
|---|---|
| Intent | `\_b[…]` の引数を読み、形・指し方・オプションを返す唯一の純粋な関数 |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.8, 1.9, 2.1, 2.2, 2.3, 2.4, 2.5, 3.5, 5.3, 6.4, 6.5, 6.6, 6.9 |

```rust
// image_form.rs
pub enum ImageForm { Inline, Placed(PlacedAt), Unreadable(FormFault) }
pub struct PlacedAt { pub x: i32, pub y: i32 }
pub enum FormFault { Coordinates, UnquotedBase64 }
/// リソースの番号（0 から数えた順番）か、リソース ID。
pub enum IconRef { Index(u32), Id(u32) }
pub(crate) struct ImageHead<'a> {
    /// リソースの番号を外したパス（番号が無ければ書かれたまま）。
    pub path: &'a str,
    pub executable: bool,
    pub icon: Option<IconRef>,
    pub form: ImageForm,
    /// オプションの始まる添字。
    pub options_from: usize,
}
pub(crate) fn image_head<'a>(args: &[&'a str]) -> ImageHead<'a>;

// inline_image.rs（上流の型へ足す）
pub struct InlineImageTag<'a> {
    pub form: ImageForm,
    /// 座標の形だけが読む（文中の画像では使わない）。
    pub fixed: bool,
    pub layer: ImageLayer,
    // 上流の欄: source / alpha / faults
}
pub enum ImageLayer { Under, Over }
pub enum InlineImageSource<'a> {
    // 上流の種類: Empty / File / Data / Unsupported（`ExecutableResource` は無くす）
    /// `page` は `--source` の値（`File` は拡張子が TIFF のときだけ `Some`・`Data` はそのまま）。
    File { written: &'a str, environment: bool, page: Option<u32> },
    Data { payload: Option<&'a str>, written: &'a str, page: Option<u32> },
    /// `path` は番号を外したパス（場所とネットワークの判定はこれだけを読む）。`written` は番号を付けた形で、記録だけに使う。
    Resource { path: &'a str, written: Cow<'a, str>, environment: bool, icon: IconRef },
}
pub enum InlineImageFault<'a> {
    // 上流の種類
    Coordinates,
    UnquotedBase64,
    SourceUnreadable { value: &'a str },
    SourceUnused { value: &'a str },
}
```

`image_head` は次の順で見る。どの行も先に当たった物を採る。

| 順 | 条件 | 答え |
|---|---|---|
| 1 | 最初の欄が `data:` で始まり、`,` を含まず、`;base64` で終わる（大小無視） | `UnquotedBase64` |
| 2 | 最初の欄の最後の `,` より前が `.exe`・`.dll` で終わり、後ろが整数 | その整数が番号か ID。2 番目の欄からを 4 で読む |
| 3 | 最初の欄が `.exe`・`.dll` で終わる | 続く整数の欄を 3 つまで数える。3 つ＝番号・x・y／2 つ＝x・y／1 つで次が `inline`＝番号つきの文中の画像／0 で次が `inline`＝番号なしの文中の画像／ほかは `Coordinates` |
| 4 | ほか | 2 番目の欄が `inline`（大小無視）なら文中。そうでなければ 2・3 番目の欄を整数として読み、読めなければ `Coordinates` |

- 整数は、前後の空白を除いて `str::parse::<i32>` に渡す（`+5`・`010` を読み、桁あふれは読めない）。負の数は絶対値の ID、`-0` は 0 番になる。
- 引用符の有無は見ない（字句の段で消えている・`lexer.rs:376-436`）。`\_b["D:\a.exe",20,inline]` も 2.1 と同じに読む。
- `--option=background` と `foreground` は、後に書いた方を採る。`--source` が 2 つ以上あれば、上流の切り抜きと同じに最後の 1 つを使う。
- `--source` の扱い: exe/dll で番号が無ければ番号／番号が在れば `SourceUnused`／拡張子が `.tif`・`.tiff` のファイルならページ／ほかのファイルなら `SourceUnused`／base64 は崩れにせず `page` に入れる（中身を見る読み込みの側が決める）。0 以上の整数でなければ、どの場合も `SourceUnreadable`。
- 事後条件: 全部の入力に答えを返す（失敗しない・panic しない・記録を出さない）。上流の「`args[1]` は `inline`」という事前の条件は外れる。

#### compile と点

| Field | Detail |
|---|---|
| Intent | 座標の形を長さ 0 の合図にし、崩れを記録と strict へ出す |
| Requirements | 7.1, 8.4, 9.1, 9.2, 9.3, 9.4 |

- `decode` の `_b` の腕は、`form` が `Inline` なら上流の `Instruction::InlineImage`、ほかは `Instruction::PlacedImage { args }` にする。「知らないタグ」の印は付けない。角括弧の無い `\_b` は、今の道（知らないタグ）に残す。
- 合図は `\_b` の運搬名と台本の引数そのまま。長さは 0 で、`offset` を進めない。`surface_follows` の「時間を使う命令」に入れない。
- 読めない座標でも合図を作る。理由を記録するのは読み込みの側だけなので、合図が無いと 8.1 の記録が出ない。
- `looper_trigger.rs` の上流の腕は、`InlineImageTag::read(args).form` が `Inline` のときだけ `push_mark` を呼ぶ。口の動きの数えが 1 字ずれないためである。

| 点 | 足す条件 |
|---|---|
| `InlineImageUnreadable` | `Coordinates`・`UnquotedBase64`・`SourceUnreadable` |
| `InlineImageIgnored` | `SourceUnused`。`Unsupported` から exe/dll が消え、URL だけが残る |

読めない引数の文面は、文中の画像に限らない `an argument of this image is unreadable; playback ignores it or leaves the image out` に替える。点の名前は上流のまま使う。

### リソースと TIFF

#### PeResources・IconGroup・IconPixels

| Field | Detail |
|---|---|
| Intent | 実行ファイルとして開かずに、アイコン 1 つを乗算済み BGRA で返す |
| Requirements | 6.1, 6.2, 6.7, 6.10, 6.11, 6.12, 6.14 |

```rust
// icon.rs
pub enum IconError {
    /// PE として読めない・資源の木が壊れている。
    NotExecutable { detail: String },
    /// その番号か ID の組が無い（組が 1 つも無いときを含む・別のファイルを見る合図）。
    Missing,
    /// 呼び手が大きさを断った。
    Refused,
    /// 絵として読めない・データが上限を越える。
    Unreadable { detail: String },
}
/// `limit` は 1 つの資源のデータの上限（バイト）。`admit` は画素を確保する前にちょうど 1 度呼ぶ。
pub fn load_icon(
    file: &mut (impl Read + Seek),
    which: IconRef,
    limit: u64,
    png: &dyn ElementDecoder,
    admit: &mut dyn FnMut(u32, u32) -> bool,
) -> Result<DecodedImage, IconError>;
```

- **木の読み**: 見出し → 区画の表 → 資源の木の 3 段だけをたどる（種類 14 の組・種類 3 の絵）。位置は区画の範囲とファイルの長さで確かめ、外れたら `NotExecutable`。段の数が決まっているので循環しない。1 つの段の項の数は 16 ビットの数 2 つの和までで、読む量も決まる。
- **番号**: 組の並び順（名前つきが先、番号つきが後）を 0 から数える。**ID**: 番号つきの組だけが当たる。言語の違う物は、木の中で最初の 1 つを使う。
- **大きさ**: 目録の幅と高さ（0 は 256）で `|幅−32| + |高さ−32|` が最小の絵を選ぶ。同じなら面積の大きい方、次に色数の多い方（色の深さの欄が 0 なら色の数の欄から求める）。
- **BMP の絵**: 1・4・8・16・24・32 ビットの圧縮なしだけを読む。高さは抜き型を含む値の半分で、下の行から並ぶ。32 ビットで α が 1 つでも 0 でなければ α を使い、全部 0 なら抜き型を使う。ほかの深さは抜き型を使う。色は乗算して返す。高さが奇数・0・負、見出しが 40 バイト未満、色の表が長すぎる、1 行の長さがあふれる絵は、`admit` を呼ぶ前に `Unreadable` にする。
- **PNG の絵**: 先頭の署名で見分け、`decode_bytes` へ渡して PNG の透過のまま使う。
- 上流の透過の指定（抜き色・`opaque`）は通さない（6.10）。

#### PageDecoder

```rust
pub enum BytesError { Refused, Unreadable { source: String }, /* 足す */ NoPage }
pub trait ElementDecoder {
    /// メモリの中の画像の `page` 枚目（0 から）。既定は 0 なら `decode_bytes`、ほかは `NoPage`。
    fn decode_page_bytes(
        &self,
        bytes: &Arc<[u8]>,
        page: u32,
        admit: &mut dyn FnMut(u32, u32) -> bool,
    ) -> Result<DecodedImage, BytesError>;
}
```

`WicDecoderArm` は `GetFrameCount` で枚数を確かめてから `GetFrame(page)` を読む。呼び手は TIFF だけに使う。

#### InlineImageLoad・ResourceLoad

| Field | Detail |
|---|---|
| Intent | リソースとページを上流の読み込みの道へ入れ、理由を 1 度だけ記録する |
| Requirements | 5.1, 5.2, 5.3, 5.4, 5.5, 6.3, 6.8, 6.9, 6.11, 6.12, 6.13, 6.14, 6.15, 8.1, 8.2, 8.3, 8.5, 8.6 |

```rust
pub(crate) trait ImageFiles {
    // 上流の口: exists / read
    fn open(&self, path: &Path) -> std::io::Result<Box<dyn ReadSeek>>;
}
pub(crate) trait ReadSeek: Read + Seek {}
pub(crate) struct LoadJob {
    // 上流の欄
    /// Windows のフォルダ（`SystemRoot`・無ければ別のファイルを見ない）。
    pub windows_dir: Option<PathBuf>,
}
/// OS がアイコンを移した別のファイルの場所。`path` が Windows のフォルダ・その `System32`・`SysWOW64` の
/// 直下に無ければ `None`。
pub(crate) fn mun_path(path: &Path, windows_dir: &Path) -> Option<PathBuf>;
```

- **ネットワークの確かめ**: `is_remote_path`・`resolve_in`・`mun_path` へ渡すのは `InlineImageSource::Resource` の `path`（番号を外したパス）だけである。読み込みの側は番号を外し直さない。外部扱いの台本では、`exists`・`open`・`read` のどれよりも前に断る。`.mun` のフォルダは `windows_dir` から作り、台本から入るのは、既に開けたファイルの名前だけである。
- **`.mun`**: `load_icon` が `Missing` を返したときだけ、`windows_dir\SystemResources\<ファイル名>.mun` を同じ読み手で開く。dll の中に頼まれた組が在れば、そちらを使う。`mun_path` は `windows_dir`（OS の `SystemRoot`）とファイル名の最後の 1 段だけから場所を作り、ファイル名に区切りや `..` が残っていれば `None` を返す。台本の引数・`ghost/master`・`%名前%` は場所に関わらない。
- **読む量**: 要る所だけを `Seek` で読む。256 MiB は資源 1 つのデータに当て、exe 全体の大きさでは断らない。
- **合計の鍵**: 上流の「同じ画像」の鍵に、リソースの番号か ID と、ページを足す。
- **base64 の `--source`**: 先頭の 4 バイトが `II*\0` か `MM\0*` ならページとして使い、違えば `inline_image_option_ignored` を残して 1 枚目を出す。
- 座標の画像も同じ合図の名で集まるので、合計・待ち方・束は上流のまま使える。画素は、合計の鍵（指し方・透過・番号・ページ）ごとに `Arc` を 1 つだけ持つ。座標だけが違う画像は引数が違うが、同じ画素を共有する。D2D の絵も、画素の `Arc` と切り抜きの組ごとに 1 つにする。

### 文字の層（純粋）

#### PlacedState

| Field | Detail |
|---|---|
| Intent | 場所ごとの座標の画像の列を持ち、字と同じ場面で消し、切り、時刻を動かす |
| Requirements | 1.1, 1.5, 4.5, 7.2, 7.4, 7.5, 7.6, 7.7, 7.10 |

```rust
pub struct PlacedImage {
    pub image: Arc<InlineImage>,
    pub at: PlacedAt,
    pub fixed: bool,
    pub layer: ImageLayer,
    /// 足した時点の台本の現れ方の指示（`None` は場所の既定）。
    pub reveal: Option<RevealMode>,
    /// 追記で固定した、基準の字の数。
    pub settled_glyphs: Option<usize>,
}
/// 台本の順。`times` は `images` と同じ長さで、減らない並び。
pub struct PlacedImages { /* images: Vec<PlacedImage>, times: Vec<TimePoint> */ }
impl PlacedImages {
    pub fn times(&self) -> &[TimePoint];
    pub fn visible(&self, frame_now: TimePoint) -> usize;
}
impl TextLayerState {
    /// 場所に見せる物（文字か画像）が在るか。まだ現れていない物も数える。
    pub fn has_content(&self, place: &PlaceKey) -> bool;
    /// 場所に在る物の数（字 ＋ 画像。まだ現れていない物も数える）。
    pub fn content_count(&self, place: &PlaceKey) -> usize;
}
impl TextLayerRuntime {
    /// 時刻までに見せる物の数（見える字 ＋ 現れた画像）。字の数え方が `text-combine-upright` で
    /// runtime の側（`shown_glyphs_at`）へ移るので、こちらに置く。
    pub fn shown_things(&self, place: &PlaceKey, frame_now: TimePoint) -> usize;
}
```

| 場面 | 画像の列 |
|---|---|
| 合図 | `form` が `Placed` で束に画像が在れば、今の行き先の場所へ 1 つ足す。時刻は「合図の時刻・最後の字の時刻・最後の画像の時刻」の一番遅いもの |
| `\c`・`ClearAll` | `clear_content` で空にする。行き先でない場所の画像は残る（7.4） |
| 追記の前（`fit_to_seen` の頭） | 現れた画像の `settled_glyphs` が無ければ、その画像の時刻までに現れた字の数を、そろえる前の時刻の列で数えて入れる。その後、字と同じ式で時刻をそろえる |
| 追記（`start_append`） | 時刻が追記の時刻（隠れたスコープは隠した時刻）より後の画像を捨てる。`cut` の数は字の数のまま変えない |
| 時刻の置き直し（`apply_origin_notice`） | `shift_after` と同じ式で動かす |

- 空回しの写しにも画像が足されるが、全文の一致の判定（`begins_with`）は字の列と装飾だけを比べるので、結果は変わらない。
- `fit_to_seen` は字の数え方を引数（関数）で受ける。`text-combine-upright` の後は、組んだ字の数え方を渡す。
- 不変条件: `items`・`reveal`・`glyph_styles`・`choices` に触らない。

#### PlacedGeometry

```rust
/// 画像の左上（面の左上を原点とする物理の画素）。
pub fn place_at(
    at: PlacedAt,
    k: f32,
    fixed: bool,
    mode: WritingMode,
    base: i32,
    committed: i32,
) -> (i64, i64);
```

- `x × k`・`y × k` を画素に丸めてから、`block_axis_vector` で書いた「基準 − 今」の送りを、行の送りの節と同じ向きに足す。大きさ（`size × k`）は丸めない（上流と同じ）。
- 答えが面と重ならない画像には節を作らない。`i32` の端の座標でもあふれないよう `f64`・`i64` で計算する。

### 文字の層（結線と描画）

#### PlacedStage

| Field | Detail |
|---|---|
| Intent | 文字の提示の後に、画像の位置と不透明度を決めて面へ写す |
| Requirements | 3.11, 4.1, 4.2, 4.7, 7.3, 7.8 |

```rust
/// `present_frame` が文字の提示の後に呼ぶ。座標の画像も面も無ければ何もしない。
pub(super) fn present_placed_images(
    runtime: &mut TextLayerRuntime,
    world: &mut World,
    frame_now: TimePoint,
) -> Result<(), TextLayerError>;
/// 見える数を渡して行を並べる（今の `arrange_lines` は、時刻から数を求めてこれを呼ぶ）。
pub(super) fn arrange_shown(/* arrange_lines と同じ引数 */ visible: usize) -> Option<Vec<PositionedLine>>;
```

- 対象は、装着先が在り（`routing`）、現れた画像を 1 つ以上持つ場所。文字の描き手の有無と、文字の範囲の潰れを見ない。
- **面の入れ替え**: 面を作ったときの装着先・寸・原点・色空間と、`GraphicsCore` の変わった番号（change tick）を覚え、今の値と違えば作り直す。対象でなくなった場所の面は消す。`\b[n]`・バルーンの差し替え・箱の登録の外れ・actor を忘れる口が、この比べで片付く。既に消えた実体には何もしない。
- **装置の作り直し**: `emo-surface` の実体は装置が替わっても残る（`areka-emo-present/src/presenter/refresh.rs:175-226`）ので、装着先の比べでは気付けない。`GraphicsCore` の番号が変わったら、節・まとめ・面・D2D の絵の一覧・描く道具を全部捨て、装置が使えるようになってから作り直す。`GraphicsCore` は、文字の提示と同じ `with_graphics_core`（`actor_present.rs:215`）で借りる。
- **箱の前後の入れ替わり**: `unregister_box`（`actor_box.rs:532`）と `set_box_layout`（`:46`）で、その箱の画像の面も捨てる。残すと、2 つの箱の element番号が入れ替わったとき、文字の面だけが新しい位置へ挿し直され、「文字の下」の画像が文字の手前に残る。`balloon-element-order` が箱を作り直さずに動かすなら、同じ所で画像の面も動かす。
- **基準**: `settled_glyphs` か、画像の時刻までに見える字の数で `arrange_shown` を呼び、`visible_window_scaled` の送りを読む。字の数が 0 か、文字の描き手が無ければ 0。答えは画像ごとに覚える。
- **不透明度**: `fade_opacity(frame_now, 現れた時刻, 指示か場所の既定)`。動き（`motion`）は読まない。`finish_fades` は、その時点の画像の指示も「いきなり」にする。
- **見えるか**: 差し込み口が見えない間は、窓の子の面の `Visual.is_visible` を偽にする。節は残すので、`dump_balloon` は隠れたバルーンでも文字と同じに最後の絵を読める。
- 途中のフェードが在る間は `wants_next_frame` が真を返す。
- 装着先がまだ無い場所は次のフレームで試し直す。窓を作っている途中（`expected` に在る）なら、文字の提示と同じく次の画面の更新を予約する。画像だけの台詞では、文字の側が予約を置かないためである。装着先が見つからない警告も文字の道に在る（`actor_present.rs:143-148`）ので、段が場所ごとに 1 度だけ出す（`unresolved_warned` を使う）。
- 失敗はその場所の画像だけに閉じる。上限を越えた寸など、入力で答えの決まる失敗は、入力が変わるまで試し直さない。

#### PlacedLayer と WindowOrder

| Field | Detail |
|---|---|
| Intent | 文字の下と上の画像を、同じ作りの画像の節で描く |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.6, 3.7, 3.8, 3.9, 3.10, 4.6 |

```rust
/// 文字の下の画像を、バルーンの絵へ重ねる重ね方（直すのはここ 1 か所）。
const UNDER_MIX: MixMode = MixMode::Composite(D2D1_COMPOSITE_MODE_SOURCE_ATOP);

/// 描く画像 1 つ（値が前と同じなら書かない）。
pub struct PlacedPicture { pub image: Arc<InlineImage>, pub at: (i64, i64), pub opacity: f32 }
/// 親の節と、その下の画像の節（列の順）。親は、絵の面ならまとめの節、窓の子の面なら面そのもの。
struct PictureNodes { /* parent: Entity, nodes, 最後に描いた列と k */ }
/// 窓の子の面と、その中の画像の節。
pub struct PlacedSurface { /* owner: Entity, size, nodes: PictureNodes */ }
/// 場所 1 つの下と上。
pub struct PlacedLayers { under: Option<UnderLayer>, over: Option<PlacedSurface> }
enum UnderLayer { OnPicture(PictureNodes), Surface(PlacedSurface) }

// areka-emo-present
impl TextSlotView {
    /// バルーンの絵の描画面の実体（文字の下の画像を最後の子として置く）。
    pub fn picture(&self) -> Entity;
}
```

- `TextSlotBinding` に `picture: Option<Entity>` を足す。`from_view` が入れ、`new` は `None` にする（箱の装着先は `new` で作るので、いつも `None`）。
- **下（普通のバルーン）**: `binding.picture` の最後の子に、`UNDER_MIX`・拡大 `1/k` のまとめの節を置く。**下（箱）・上**: 矢印の面と同じ形の窓の子（`OwnSurface`・`HitTest::none()`・寸は `image_limit × k`・位置は `box_origin × k`）に、画像の節をそのまま並べる。重ね方が `SOURCE_OVER` なので、まとめは要らない（作業用の絵 1 枚分のメモリを省く）。
- 画像の節は、命令の列（切り抜いた絵を `size × k` へ描く・反転と補間は上流の決め）・位置・不透明度を持つ。位置と不透明度が変わるだけなら命令の列を作り直さない。
- D2D の絵は、上流の「切り抜いた画素から絵を作る関数」と一覧の型を使い、段が 1 つ持つ。今の節に無い絵は捨てる。描く道具（専用の D2D の文脈）は `GraphicsCore` から作り、装置が替われば捨てる。
- 当たりを持つ節は 1 つも置かない。下の画像は絵の α を変えないので、`HitTest::surface_alpha()` とシェルの名前の解決も変わらない。
- 全部の画像が消えたら、まとめの節と面を消す。

**Implementation Notes**
- Integration: 並びは `window_children_of` を通して決める（「窓の子の並び」）。
- Validation: 面の寸が上限（`over_surface_limit`）を越えたら描かず、記録は 1 回にする。
- Risks: 下の画像が在る間、送りとフェードのたびに `emo-surface` の全体が描き直される（`SOURCE_OVER` でない重ね方は、面の全体に及ぶと数えられる・`diff.rs` の `item_bounds`）。

### 書き出し

#### DumpLayers
- 重ねる順は、背景 → 文字 → 文字の上の画像 →（状態の印）→ 矢印。
- 文字の下の画像が在るときだけ、背景を `binding.picture` の描画面の写しに替える。今の縮める関数（`overlay_text`）で、透明から始めた原寸の画布へ重ねる。写しには画像が入っている。
- 読む口は `PlacedLayers` の公開の関数にし、絵の面も画像の面もそこから読む（今の `begin_owner_read` は crate の中だけの口・`surface.rs:79`）。`PendingReadBack` に寸を答える `size` を足し、重ねる側は寸を計算し直さない。描画面の寸は切り上げで、丸めた寸と 1 画素ずれるためである。
- 文字の面が無くても、画像が在れば重ねる。節の無い面は読み戻しを積まない（読み戻しが来ず、答えが返らないため）。
- 箱の画像は、箱の文字と同じに含めない。

## Error Handling

画像 1 つの失敗はその画像だけに閉じ、台本は続ける。上流の理由に次を足す。

| 理由（欄 `reason`） | 起きる条件 | 要件 |
|---|---|---|
| `coordinates_unreadable` | x か y が無い・読めない | 1.9 |
| `base64_needs_quotes` | 引用符の無い base64 | 2.5 |
| `not_executable` | PE として読めない | 6.11 |
| `resource_missing` | 番号か ID のアイコンが無い（別のファイルも無いときを含む） | 6.11 |
| `page_missing` | TIFF のページが無い | 6.11 |

- 上流の `executable_resource` は使わなくなる。
- 欄 `written` には、リソースなら番号を付けた形（`D:\a.exe,20`）を書く。
- イベント `inline_image_unavailable` に欄 `at`（書かれた x と y・文中の画像では空）を足す。`last_tried` は、`.mun` まで見たときは `.mun` の場所になる。
- `inline_image_option_ignored`・`inline_image_option_unreadable` に `--source` の分が加わる。

## 実装で最初に測ること

実装の最初に次の順で測り、答えを `research.md` に残す。要件の答えと違えば、要件を直してから進む。

### Windows の技術の確かめ

**骨組みに響くのは T1 だけである**。T1 が外れたら、残りのタスクへ進む前に止めて開発者に報告する。要件 3.3 はそのまま残す。

| # | 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|---|
| T1 | `emo-surface` の 2 番目の子に `SOURCE_ATOP` のまとめを置いたとき、絵の面が 1 枚のままで、α が 0・127・128・255 の所の値が変わらないか（WARP と実の GPU）。バルーンの絵のまとめが既に別の面に上がっている所へ画像が現れたときの、最初のフレームも見る | 変わらない | 文字の下の画像も窓の子の面にする。`UnderLayer::OnPicture` を、バルーンの絵の形で切り抜く面へ替える。`areka-emo-present` に絵の計画をもう 1 組写す口が要る。半透明の所では 3.3 を満たせず、要件の見直しが要る |
| T2 | 送りとフェードの間の、バルーンの絵の描き直しの時間 | 1 フレームの全部が予算（画面の更新が 60 Hz のときの 16.7 ミリ秒）に収まる | `PlacedLayer` だけ。まとめに矩形の切り抜きを付け、描き直す範囲を画像の範囲へ狭める |
| T3 | `C:\Windows\System32\shell32.dll` に組が無く、`SystemResources\shell32.dll.mun` が同じ読み手で読め、番号と ID が OS の答え（`ExtractIconExW`・`FindResourceW`）と合うか | 合う | 場所の規則は `mun_path` だけ。形式が違えば、`PeResources` の内側を `LoadLibraryExW`（データとして開く）に替える。口 `load_icon` は変わらない |
| T4 | 組の並び順が OS の番号と合うか（`areka.exe` と、名前つきの組を持つ exe） | 合う | `PeResources` の番号の数え方 |
| T5 | 32 ビットで α が全部 0 の絵を、OS が抜き型で描くか | 描く | `dib.rs` の 1 つの条件 |
| T6 | 待機中のフレームが確保なしで回るか | 回る | `PlacedStage` の入れ物の使い回し |

### SSP の測り（11.6）

| 測ること | 仮の答え | 外れたら直す所 |
|---|---|---|
| x,y の原点（1.6・1.7） | バルーンの絵の左上 | `place_at` に文字の描き始めの点を足す |
| 負の数（1.8） | 左と上へずらす | `place_at` |
| `centerx`・`5em`・`50%`・`@10`・小数・空（1.9） | 読めない | `image_head` の整数の読みと `PlacedAt` の型 |
| 文字を描く範囲の外（3.6） | 絵の中なら描く | `PlacedLayer` の寸（まとめの節の切り抜き） |
| `background` で透けた所（3.3） | 画像も透ける | `UNDER_MIX`（「文字の下の画像の重ね方」） |
| 半透明の絵の上の `background` の画素（3.3） | 絵と同じ不透明度 | 同じ |
| `foreground` で透けた所（3.4） | 画像が見える | 上の面の画像の節の重ね方 |
| `background` と `foreground` の両方（3.5） | 後に書いた方 | `InlineImageTag::read` の 1 か所 |
| 画像どうしの前後（3.7） | 後の画像が手前 | 節の順 |
| 矢印との前後（3.8） | 矢印が手前 | `window_children_of` |
| スクロールで動く向きと量（4.1） | 文字と同じ | `place_at` |
| スクロールした後に出した位置（4.2） | 見えている座標 | 基準の字の数を求める 1 か所。書かれた順の数か 0 に替える |
| 枠の上へ出た画像と行の薄れ（4.6） | 描き続け、薄れは当てない | `PlacedStage` の不透明度・まとめの切り抜き |
| 手で戻している間（4.7） | 自動へ戻す | `observe_visible` へ渡す数 |
| 文字を描く範囲が無いバルーン（3.11） | 描く | `PlacedStage` の対象の条件 |
| 画像が出るのにかかる時間（7.1） | 0 文字分 | `compile` の長さと、口の動きの条件 |
| 座標の画像だけの台詞（7.9） | バルーンが出る | `shown_things` に画像を足さない |
| 話の途中の面の切り替え（7.8） | 残る | `PlacedStage` の面の入れ替え |
| `D:\a.exe,20,10`（2.3） | 座標 | `image_head` の表の 3 行目 |
| 番号を書かない exe/dll（6.4） | 0 番 | `InlineImageTag::read` |
| 番号と `--source` の両方（6.6） | 番号 | 同じ |
| 大きさの違う絵（6.7） | 32×32 に近い絵 | `IconGroup::choose` |
| リソースの透過（6.10） | アイコンのとおり | `load_icon` の後に上流の透過を通す |
| `shell32.dll,20`（6.15） | エクスプローラーと同じ絵 | T3 |

SSP の測りで骨組みが変わる値は無い。

## Testing Strategy

見た目と WIC のテストは Windows でしか走らない。アイコンの読み手・振り分け・列・置き場所は、GPU も COM も使わない。

### Unit Tests
- `image_form_tests.rs`: 要件 2 の例の全部と、`+5`・`010`・` 10 `・`-0`・桁あふれ・整数 4 つ・`inline` が 4 番目・引用符の中の番号・`.EXE`・`\_b[]`（1.8・1.9・2.1〜2.5）。`--source` の表の全部、`background` と `foreground` の順（3.5・6.4〜6.6・6.9）。
- `pe_resources_tests.rs`: 32 ビット・64 ビットの見出し、名前つきと番号つきの組、番号と ID、言語 2 つ、組が無い、途中で切れたファイル、範囲の外を指す項（6.1・6.2・6.11）。プログラムの区画に「動けば分かる」中身を置いた PE でも、読むのは資源の範囲だけであることを、読まれた位置の記録で確かめる（6.12）。256 MiB を超える長さを名乗る読み手から、アイコンを読める（6.14）。
- `group_tests.rs`・`dib_tests.rs`: 16・32・48・256 の組、正方形でない絵の同点、色数の同点（6.7）。1・4・8・16・24・32 ビット、α が全部 0、抜き型の無い絵、壊れた見出しと寸（6.10・6.11）。
- `inline_image_load_resource_tests.rs`: 外部扱いの台本で、ネットワークのパスの exe/dll に `exists`・`open`・`read` が 0 回（`\_b[\\srv\s\a.exe,1,10,20]`・`\_b["\\srv\s\a.exe,1",10,20]`・`\_b[//srv/s/a.exe,1,inline]`・`\\?\…`）。`.mun` へ移る条件（組が無い・番号か ID が無い）、頼まれた組が dll に在れば移らないこと、Windows のフォルダの外の dll（`ghost/master\shell32.dll`・`D:\System32\shell32.dll`）では移らないこと、`..` や `/` を含む書き方でも開く場所が `SystemResources` の直下だけであること。1 つの exe の 2 つのアイコンが別に数えられること。同じ画像を 100 か所に置いても画素の `Arc` が 1 つであること。理由ごとの記録が 1 度（6.11〜6.15・8.1・8.5・8.6）。
- `state_placed_image_tests.rs`: 画像を挟んだ台本の `items`・時刻・装飾の番号が、画像を除いた台本と等しい（1.5・11.5）。`\c` の行き先・`ClearAll`・追記の前後とちょうど・隠れたスコープ・時刻の置き直し（7.2・7.4〜7.7）。追記で時刻がそろっても基準の数が変わらない（4.2）。束に無い画像は列に入らない（7.10）。
- `placed_image_tests.rs`: 位置の表（負・拡大率 1.25・縦書き 2 方向・`fixed`・`i32` の端）、`shown_things` と `has_content`（1.6〜1.8・4.1・4.3・7.9）。

### Integration Tests
- `compile_placed_image_tests.rs`・`check_script_judge_tests.rs`: 後ろの字の時刻が画像の無いときと同じ（7.1）。strict と `check_script` が同じ点を返す（9.1〜9.4）。口の動きの数えが変わらない。
- `actor_placed_image_tests.rs`: スクロールした後に出した画像の位置が、フレームを 1 つずつ進めても 1 度に飛ばしても同じ（4.2）。手で戻す・出直す（4.7）。潰れた範囲（3.11）。面の切り替え・差し替えの後の作り直し（7.8）。装着先を変えずに装置だけを替えたときの作り直し。箱の並びが矢印・上の画像・文字・下の画像の順（3.8・3.9）。同じ位置の 2 つの箱の element番号が、面の切り替えで入れ替わった後の並び（`\s[0]` で A＝10・B＝5、`\s[1]` で A＝5・B＝10）。
- `placed_image_script_tests.rs`: 画像だけの台詞で、普通のバルーンと箱が出て同じ決まりで消える。隠れたバルーンへの画像だけの追記で出直す（7.9・11.3）。画像だけで出たバルーンと箱を押すと、文字のある台詞と同じイベントが届く（7.11）。`\_s[0,1]` の間の画像が両方のバルーンに出て、組の外のバルーンには出ない（7.12）。テスト用の exe を文中と座標の両方で出す（6.3）。画像と文中の画像を足した合計の上限（5.4）。
- 座標の画像の有無で、選択肢の当たりの写しと送るイベントが同じ（3.10）。
- 待機中のフレームの確保の数（T6）。

### 見た目（WARP の読み戻し）
- `placed_image_readback_test.rs`: 文字の下・上・2 枚の重なり・負の座標・はみ出し・縦書き・箱（11.1）。バルーンの絵の α が 0・半分・255 の 3 つの帯の上で、下の画像の α が絵と同じで、色が式と 1 階調以内で合う（3.3）。同じ帯の上で、上の画像は自分の α で出る（3.4）。拡大率 1・1.25・2。フェードの途中（7.3）。
- `dump_balloon_placed_gpu_tests.rs`: 書き出しの絵と画面の面を重ねた絵が合う（9.5）。画像だけの台詞と、隠れたバルーン。拡大率 1.25 と、端数の出る寸。
- 今ある読み戻しのテストの期待値を変えない（11.5）。

### 実機（11.7）
横書きと縦書きのバルーンで、背景の絵・重ね絵・`shell32.dll` のアイコンを含む台詞を出し、`dump_balloon` の絵の位置・大きさ・順・透明度が画面と合うことを見る。

## Security Considerations
- 指された exe/dll は、読み取りだけで開くふつうのファイルとして扱う。OS の読み込み口（`LoadLibrary` の仲間）を通さないので、`DllMain` などが動く道が無い。
- 外部から届いた台本のネットワークのパスは、番号を外したパスの字面で、在る無しの確かめより前に断る。
- 壊れた PE は、全部の位置と長さを確かめてから読む。確保する量は、項の数・データの上限・画素の上限で決まる。
- アイコンの画素は画面に出るだけで、ゴーストへも記録へも返らない。

## Performance & Scalability
- 座標の画像の無いフレームの増分は、段の最初の比べと、鍵の欄 1 つの比べだけである。
- 文字の上の画像は、バルーンの絵の大きさの面を 1 枚足す（箱は最大 2 枚）。画像の在る間だけ持つ。
- 基準の計算は、画像が現れたときと配置の入力が変わったときに、配置を 1 回ずつ余分に行う。

## 記録に書くこと（実装の終わり）

- 台帳 `sakura-script.toml`: 着手時に座標の 3 行の `owner` を登記する。終わりに `status` を実装した状態へ直す。`x,y` の行は別名のままにし、注記の「Raw へ落とす」「扱いは根と変わらない」を、実装の後の動きに直す。
- `doc/compat-architecture.md` §8 に 1 行ずつ足す: 座標の原点と読み方／重なりの順と不透明度／スクロールの基準／リソースの見分け方・番号・ID・大きさ・透過・`.mun`／`--source` を使う所と使わない所／作らない物 3 つ。
- 作らない物の理由: **URL** は、待ち時間で台詞が遅れることと、利用者の IP アドレスが相手の選んだサーバーに伝わること。**プラグインのフォルダ** は、areka に仕組みが無く、探すフォルダが無いこと。**環境変数** は、上流の要件 9.4 で作らないと決めたこと（2026-12-23 の開発者の決め）。
- **上流の決めが替わることの申し送り**: 記録のタスクで、要件「上流の決めから変える所」の 6 行（`--source` を無視する決めを含む）を PR の本文に書き、次の棚卸（`/kiro-next`）へ渡す。上流の文書は書き換えない。

## Risks
- 上流がコードになっていない。型の形が変わっていれば、「画像を手に入れる所」のつなぎを直す。
- 画像と次の字の合図は同じ時刻だが、別々に届く。間にフレームが入ると、画像が 1 フレームだけ送りの前の位置に見えることがある。次のフレームで同じ位置に落ち着く。
- `foreground` の画像とバルーンの絵は別の面なので、重なった画素を画面の合成の前に読む手段が無い。テストは面ごとの写しを重ねて確かめる。
- 追記を重ねると、消えるまで画像が溜まる（7.7 で受け入れた）。

## 討議で決めたこと（2026-12-23）

親セッションが、開発者の指示に基づいて 7 件とも推奨案で承認した。

1. **文字の下の画像の描き方**: バルーンの絵の面の中に `SOURCE_ATOP` で重ねる。T1 が外れたら、要件 3.3 を変えずに止めて開発者に報告する。要件を見直すかどうかは開発者が決める。
2. **4.2 の基準**: 画像の現れる時刻に見えている字で決める。SSP の答えが違えば、基準の字の数を求める 1 か所だけを替える（書かれた順の字の数、または 0）。
3. **画像だけで出たバルーンと箱**: 文字のあるときと同じに押せる（要件 7.11）。
4. **`.mun`**: 頼まれた番号か ID が dll に無ければ見る。場所は Windows の決まったフォルダだけにする。OS の答えと違えば、`load_icon` を呼び直す条件 1 か所を直す。
5. **`ImageSeam`・`FixedOverlaySeam`**: 消す。上流の設計の「座標の形のために残す」とは食い違うので、PR の本文で次の棚卸へ渡す。
6. **読めない引数の文面**: 文中の画像に限らない文に替える。
7. **`\_s` の組**: 全員のバルーンに置く（要件 7.12）。

2026-12-30 に、親セッションが次の 4 件を推奨案で確定した。`\![embed]` の続きの画像は、読み終えるまで次の刻みへ回す（要件 5.5）。要件 9.1 に、パラレルの流れの中で読み捨てる場合の例外を書く。T2 の予算は 16.7 ミリ秒とする。「ほかの設計との合わせ方」に、`sakura-embed-directive`・`text-reveal-keyframe`・`talk-fast-forward` の行と、`click-wait-tag` の `ClearPage`・待ちの印の層を足す。

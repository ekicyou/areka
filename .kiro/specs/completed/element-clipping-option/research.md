# ギャップ分析: element-clipping-option

- 日付: 2026-12-03（基準のコード: ワークツリー `claude/kiro-start-element-clipping-option-cccd5e`・main `85f5cd9c` の上）
- 入力: `requirements.md`（生成済み・未承認）・`brief.md`（「2026-12-03 棚卸㊼の再測定」の節を最新とする）・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C31 の行）
- 方針: 決めは出さず、選べる形と根拠を並べる。描画は GPU（D2D）だけで、画素を CPU で切り出した別の絵を作る案は最初から外す。

## 1. 分析の要約

- **読み手はもう足りている**。`Element.options`（`ElementOptions(String)`）が座標の後ろの欄を `,` でつないだ原文で運んでいる（`crates/areka-parsers/src/shell/decode.rs` 201 行）。要件 1 はほぼ今のままで満たせる。足りないのは `--clipping` の意味を読む所で、どこにもない。意味は合成の入口 `normalize_element`（`crates/areka-emo-compose/src/fold.rs` 548 行）で落ちている（`NormalizedElement` にオプションの欄が無い）。
- **「動かさない」はほぼ 1 行で済む**。動く絵の親の `ElementId` は 0 番のコマで、「1 枚へ縮めた絵」と同じ絵になる（`image_arm_tests.rs` の `first_frame_matches_frame_zero`）。`film::decompose`（`crates/areka-emo-compose/src/film.rs`）は element ごとに `Film` へ替えるので、切り抜きを持つ element をそこで外せば、要件 4.1〜4.4（同じ絵を切り抜き無し・`import` で使うと動く）がアトラスに触らずに成り立つ。動く GIF はもともと親が 1 枚目（4.2）。
- **切り抜きの口も在る**。`PlanItem::Image.range` → `draw_nodes.rs` の `spawn_clip`（wintf の `ClipShape::Rectangle` の節）で、`local()` が「絵の位置 − 範囲の左上」を子の位置にする。だから「切り抜きの左上を X・Y に置く」読みも「絵は X・Y のまま、見える所だけ絞る」読みも表せる。足りないのは、範囲を `replace` 以外でも付けることと、外形（`plan_extent.rs`・`plan_bounds.rs`）を切り抜いた後の大きさで数えること。
- **案は 3 つ**: A＝アトラスに「切り抜いた見え方」のエントリを足す（頁の画素は共有し、`uv_rect` を狭めるだけ）。B＝描くときに範囲の節で切る（今の `range` の口）。C＝絵の葉（command list）を元の矩形つきで録る。3 案とも `emo2` の焼いた表は変わらない。違いは、①`reduce` などの範囲を持たない重ね方の答え、②差分の描き直しの範囲、③近く入る element ごとの行列の変換（`--scaling`）との相性、の 3 点に出る（§4）。
- **調べること**: ①正典の位置の読み（§3・要件の段で確かめる）②拡大の下で縁の色がにじむか ③範囲を持たない重ね方が切り抜きの外へ効くか ④記録を「読み込み 1 回に 1 件」にする置き場（`shell_target.rs` は 973 行で、並走の `balloon-webp-names` も触る）。

## 2. 今の資産（要件との対応）

| 要件 | 今の資産 | ギャップ |
|---|---|---|
| 1.1 欄を順と原文のまま保つ | `ElementOptions(String)`（`model.rs` 89〜103 行）。`decode_elements` が `fields[5..].join(",")`。既存テスト `element_carries_options_after_coordinates_verbatim` | **制約**: 字句の段（`lexer.rs` の `split_csv`）が欄ごとに前後の空白を切る。`[`〜`]` の中の `,` は区切らない。「書かれた文字列のまま」は「欄ごとに前後の空白を切った後の原文」と読むことになる |
| 1.2 オプション無しの読みを変えない | 今と同じ（空文字列） | 無し |
| 1.3 名前の比べ方＝描画メソッドの語と同じ | `is_image_element_method`（`element_method_words.rs` 117 行）は大文字小文字を区別する完全一致。pattern定義の語は `pattern_word`／`same_canonical` で大文字小文字と `-`・`_` を無視する（別の規則） | **未実装**（`--clipping` を見分ける所が無い）。どちらの規則にそろえるかは仮定どおり討議の 1 |
| 2.1〜2.6 値の読み・崩れの記録 | 無し。崩れの記録の前例は `ShellIssue`（`model.rs` 359 行・`message_in` で「ファイル・見出し・原文」を名指す）。`shell_target.rs` 451〜458 行が読み込み 1 回につき全部を `warn!`／`error!` で出す | **未実装**。`ShellIssue` に足せば `shell_target.rs` を触らずに 1 回 1 件で出る（`ShellIssue` を網羅で match しているのは parsers の中だけ） |
| 3.1・3.2 矩形の中だけを X・Y に | `PlanItem::Image{transform, range}` と `draw_nodes.rs` の切り抜きの節（`spawn_clip`・`local`） | **未実装**。範囲は今 `replace`（`BoundedSourceCopy`）だけに付く（`plan_mix.rs` 141 行） |
| 3.3 すべての描画メソッドで同じ規則 | 計画の重ね方 `Mix` は全部の描ける語に在る（`draw_plan.rs` の `mix_of`） | **不明**: 範囲を持たない D2D の重ね方（`DESTINATION_IN`＝`reduce`・`SOURCE_IN`・`SOURCE_OUT`・`DESTINATION_ATOP`・`SOURCE_COPY`）は絵の外の画素にも効く。案 B（範囲の節）なら切り抜きの外は守られ、案 A・C（小さな絵）なら外まで効く。答えが案で変わる（§4・討議の議題） |
| 3.4 `replace` の範囲 | `range = (X, Y, 原寸)`（`plan_mix.rs` 141〜146 行） | 範囲を「切り抜いた絵の範囲」へ替える。3.5 のはみ出しの帯を範囲に含めるかで答えが変わる（§4） |
| 3.5・3.6 はみ出し・重ならない | 無し | **未実装**。外形の数え方は、幅 0 の原寸でも `(X, Y)` を外形に足す（`plan_extent.rs` 168 行の `merge`）。3.6／5.2 の「数えない」は飛ばす分岐を明示しないと満たせない |
| 3.7 element の番号の順 | `push_static_element_ops`（`plan.rs`）が層の順で並べる | 無し（どの案でも順は変わらない） |
| 4.1〜4.4 動く絵を動かさない | `film::decompose` は element ごと・束縛の後。`import` は `import.rs` が `atlas.resolve` で別に引く。`is_animated_gif` の印は焼く側に在る | 1 条件を足すだけ（`decompose` で切り抜きの element を外す）。アトラスで分ける必要は無い（brief の「鍵を分ける形が要る」は古い見立て） |
| 4.5 切り抜き違い | 無し | 案 A は鍵ごと、案 B・C は element ごとの値で自然に分かれる |
| 4.6 動かさない旨の `debug!` | 記録の前例は `FilmSheets.skipped`（記録は seriko の表が出す） | **制約**: seriko の `table.rs` は同じウェーブの `seriko-trigger-lottery-gaps` が触る。compose の記録は「面の表がスコープの数だけ組まれる」ので重複しやすい（`film.rs` の冒頭）。置き場は §5 の調べること |
| 5.1・5.2 外形 | `plan_extent.rs`（168 行）と `plan_bounds.rs`（137〜139 行）がどちらも `atlas.entry(id).original` を `X,Y` に足す | 案 B・C では 2 か所を切り抜きを知る形へ直す（`plan_bounds.rs` は brief の触るファイルの一覧に無い）。案 A では直しが要らない |
| 5.3 当たり判定は変えない | `collision*` はサーフェスの座標のまま | 無し |
| 5.4 クリックの透過・`dump_surface` | 両方とも描画面の入れ物の α を読む（COMPAT §8 の当たりの行・`crates/areka/src/mcp/dump_surface.rs`）。CPU の合成の道は無い | 無し（GPU で描けば自然に従う） |
| 6.1 描画に映さないオプションの記録 | 無し | **未実装**。`ShellIssue` の道で出せる |
| 6.2 入れ子の面の `--clipping` | 入れ子の判定は `nesting.rs` の `element_kind`（触れない）。同じ判定（空でない半角の数字だけ）が `asis.rs` の `surface_number` にも在る | 読み手の側で同じ判定をすれば `nesting.rs` を触らずに記録を出せる |
| 7.1 `emo2` の焼いた表をバイトで同じに | `emo2_golden.rs` は「組・相対パス・配置」だけを写す（`kind` は写さない）。`emo2` に `--clipping` は無い | 3 案とも、切り抜きの無いシェルでは鍵も番号も変わらない |
| 7.4 記録の捕捉 | `log_capture.rs` が atlas・compose に在る | 無し |
| 8.1〜8.4 台帳と §8 | `assets.toml` 7046〜7061 行の `element*` の行（担当 `draw-methods-canon`・状態 `degraded`）。COMPAT §8 の 555 行に「`element-clipping-option` が着地するまで残る」 | 書き足しと書き改め（行が決まっている） |

## 3. 位置の読み（要件 3.2）が正典と今の置き方に合うか

**正典の字面は二通りに読める**。element定義の項は「左、上、右、下で指定された矩形部分のみを描画する」とだけ書き、矩形をどこに置くかを書かない。例 `element0,overlay,face.png,0,0,--clipping,10,10,50,50` は X・Y が 0 なので、どちらの読みでも同じ絵になり、決め手にならない。

- 読み 1（要件の読み・切り抜いて置く）: 矩形の左上を X・Y に置く。
- 読み 2（絞るだけ）: 絵は今までどおり X・Y に置き、矩形の外を描かない（矩形の左上は X＋左・Y＋上に来る）。

読み 1 を支える根拠は 3 つある。

- element定義の `--scaling` の項の「clippingと併用した場合は切り抜いた範囲に対して拡大縮小する」と「（clipping後の）元画像」。切り抜いた結果を 1 枚の元画像として扱う、と読める（要件の引用どおり）。
- 兄弟の項 `\_b[ファイルパス,x,y,オプション…]` の記述例（ukadoc の文書 MCP で 2026-12-03 に引いた）。「画像の横100～150pixel縦30～90pixelの範囲を…表示する」で、文脈は「バルーン内座標X:10,Y:20に」。範囲を指定の座標に出す読みに近い（ただし別の入口で、書き方も `--clipping=左 上 右 下` と違う）。
- brief の困りごと「1 枚の大きな画像から部品を切り抜いて並べる」は読み 1 でないと成り立たない（読み 2 だと作者は X に −左を書くことになる）。

**今の置き方との関係**。今の `PlanItem::Image.transform` は「絵の原寸の左上」を X・Y に置く（切り詰めた縁は葉の中の `trim_offset` で戻す）。`replace` の範囲も `(X, Y, 原寸)`。読み 1 を取ると、絵の位置を `(X−左, Y−上)` へずらし、範囲を `(X, Y, 切り抜いた大きさ)` にすることになる。範囲の左上を `(X＋左, Y＋上)` に置いて絵の位置を X・Y のまま残すと、読み 2 になる。`draw_nodes.rs` の `local()` は「絵の位置 − 範囲の左上」を子の位置にするので、表示の側はどちらの読みも受けられる。**どちらの読みかは計画を作る側の 1 か所で決まる**。要件 3.2 と「今の置き方」は食い違わないが、範囲の口をそのまま使うと読み 2 に化けやすいので、3.2 のテスト（7.3 の画素の確かめ）で読み 1 を固めておく必要がある。

**旗**: 正典の element定義の項だけでは読み 1 を確定できない。areka の決め（`ukadoc` で読めない所は議題の前に SSP の MCP で測る）に照らすと、要件の討議の前に SSP で 1 回測る（例: `element0,overlay,big.png,0,0,--clipping,10,10,50,50` と X・Y を 20,20 にした行を並べて `dump_surface` で比べる）か、上の根拠で閉じるかを議題に上げる価値がある。右・下の端を含むか（幅＝右−左か右−左＋1 か）も同じ測りで分かる。

## 4. 実装の形の候補

### 共通の部分（3 案とも同じ）

- `--clipping` を読む小さな関数（4 つの整数・不足・数でない・左≥右・重複・入れ子の面・ほかのオプションの欄）。置き場の候補は 2 つ。
  - **parsers の新しいファイル**（例 `shell/element_options.rs`）。読みと `ShellIssue` の記録を同じ所に置ける。`shell_target.rs` の既存の繰り返しが 1 回 1 件で出す。ただし「parser は転記層」の決まりとの関係を決める必要がある（`collisionex` の読みと崩れの記録は parsers に前例が在る）。
  - **compose**（`normalize_element` で読む）。決まりに素直だが、記録を 1 回 1 件にする口が compose に無い。
- `NormalizedElement` に切り抜きの値（例 `clip: Option<ClipRect>`）を足す。構造体を作るのは `fold.rs` の 1 か所と `base_image.rs` の 1 か所だけ。
- `film::decompose` で切り抜きのある element を `Film` にしない（1 条件）。
- 台帳の `element*` の行・COMPAT §8 の 1 節と 555 行の書き改め。

### 案 A: アトラスに「切り抜いた見え方」のエントリを足す

- **形**: マニフェストが `--clipping` の element から（組・相対パス・種類・矩形）の鍵を集め、焼いて詰めた後に、親の `Placement`（`uv_rect`・`trim_offset`）と矩形の交わりから、**頁の画素を共有したまま** `uv_rect` を狭めたエントリを鍵の後ろへ足す（画素は写さない・算術だけ）。`AtlasKey` は `PictureKind` に切り抜きの variant を足すか、鍵に `clip` の欄を足す。`bind_atlas` が element の矩形で引き分ける。`asis` の絵にも同じ見え方が要る。
- **触るファイル**: atlas の `manifest.rs`・`table.rs`・`lib.rs`（＋新しいファイル）、compose の `atlas_bind.rs`・`fold.rs`・`normalized.rs`・`film.rs`。`plan.rs`・`plan_mix.rs`・`plan_extent.rs`・`plan_bounds.rs`・`draw_nodes.rs`・`gpu_atlas.rs` は触らない（葉は `uv_rect`・`trim_offset` をそのまま描く・外形と `replace` の範囲は `original` をそのまま使う）。
- ✅ 計画・表示・外形が今の形のまま。切り抜いた絵が「1 枚の元画像」になるので、正典の「（clipping後の）元画像」と、近く入る element ごとの行列の変換（`--scaling`）にそのまま乗る。差分の描き直しの範囲は、切り抜いた大きさになる。
- ✅ 動く絵は親（0 番のコマ）から見え方を作るので、見え方には動きが付かない（`decompose` の条件も要らない見込み）。
- ❌ アトラス（素材の層）が element定義のオプションの意味を持つ。`AtlasKey` の形を変える（テストの鍵の字面が多い）。
- ❌ 範囲を持たない重ね方（`reduce` ほか）は小さな絵として効く＝切り抜きの外まで効く。はみ出し（3.5）の左・上の空いた帯は `original` に入るので、`replace` の範囲がその帯まで消す。
- ❌ 拡大の下では、`uv_rect` の縁の外（同じ絵の切り抜きの外の画素）が LINEAR の補間でにじむ。詰めの padding が効かない。

### 案 B: 描くときに範囲の節で切る（今の `range` の口）

- **形**: `BlitOp` に切り抜きの値を足し（`plan.rs` の構造体と静的 element の組み立ての 1 か所。`plan_always.rs` の 2 か所は `None`）、`plan_mix::push_items` が絵の位置を `(X−左, Y−上)` に、範囲を「切り抜きと絵の交わり」にする（`replace` ならその範囲が置き換えの範囲を兼ねる）。`draw_nodes.rs` はそのまま（範囲が在れば切り抜きの節の中に置く）。外形は `plan_extent.rs`・`plan_bounds.rs` を、切り抜きを知る形へ直す。
- **触るファイル**: compose の `fold.rs`・`normalized.rs`・`film.rs`・`plan.rs`（数行・883 行→900 行の手前）・`plan_always.rs`・`plan_mix.rs`・`plan_extent.rs`・`plan_bounds.rs`・`draw_plan.rs`（`range` の文書）。アトラスは触らない。
- ✅ アトラスも焼いた表も一切変わらない。`asis` の絵は原寸が同じなので、同じ式で切れる。
- ✅ 範囲を持たない重ね方は切り抜きの節の中に閉じる（切り抜きの外を壊さない）。
- ❌ 絵の節の `local_aabb` は元の大きな絵のまま。差分の描き直しが「交わる件を丸ごと描く」（`wintf-visual-damage-redraw` の Risks R1）とき、大きな 1 枚から部品を多く切るシェルで描き直しが膨らむかもしれない。
- ❌ element ごとに切り抜きの節（wintf の Visual）が 1 つ増える。
- ❌ 行列の変換（`--scaling`）が入ると、切り抜きの節と絵の節の両方に変換を当てる形を考え直す必要がある（memory「今の描画の形に合わせた特別な仕組みを推さない」に注意）。
- ❌ 切り抜きの節は `D2D1_ANTIALIAS_MODE_PER_PRIMITIVE`（`emit.rs` 323 行）なので、整数でない拡大の下では縁が半透明になりうる。

### 案 C: 絵の葉を元の矩形つきで録る（ハイブリッド）

- **形**: `PlanItem::Image` に「元の絵の矩形」（例 `source: Option<IRect>`）を足し、`gpu_atlas.rs` が（`ElementId`, 矩形）ごとの葉を録る（`DrawBitmap` の元の矩形を狭めるだけ）。絵の大きさは切り抜いた大きさ。外形は案 B と同じく compose で直す。
- **触るファイル**: 案 B の compose の分＋ `draw_plan.rs`（項の欄）・`draw_nodes.rs`・`gpu_atlas.rs`。アトラスは触らない。
- ✅ アトラスを変えずに、「切り抜いた絵が 1 枚の元画像」（案 A の長所）と、差分の範囲が切り抜いた大きさになることを両立する。
- ❌ 葉の控えが `ElementId` の密な Vec なので、別の控えが要る。`PlanItem` の欄が増え、表示の側のテストへ広がる。
- ❌ 範囲を持たない重ね方と、拡大の下の縁のにじみは案 A と同じ。

### 3 案の違いの早見

| 観点 | A（アトラスの見え方） | B（範囲の節） | C（葉の元の矩形） |
|---|---|---|---|
| アトラス・焼いた表 | 鍵が増える（切り抜き無しなら同じ） | 変わらない | 変わらない |
| 外形の直し | 要らない | `plan_extent`・`plan_bounds` | `plan_extent`・`plan_bounds` |
| `reduce` などの効く範囲 | 切り抜きの外まで | 切り抜きの中だけ | 切り抜きの外まで |
| 差分の描き直しの範囲 | 切り抜いた大きさ | 元の大きな絵（要確かめ） | 切り抜いた大きさ |
| 行列の変換（`--scaling`）との相性 | 良い | 考え直しが要る | 良い |
| 並走の約束に触れるか | 触れない | 触れない（`plan.rs` は数行・上限の手前） | 触れない（`balloon-webp-names` は `draw_nodes.rs`・`gpu_atlas.rs` に触らない約束） |

## 5. 調べること（設計の段へ持ち越す）

1. **位置の読みと端の扱いの測り**（§3）: SSP の MCP で 1 回測るか、根拠で閉じるか。右・下の端を含むかも同じ測りで分かる。
2. **範囲を持たない重ね方の答え**: 今の `reduce`（`DESTINATION_IN`）などは絵の外の画素に何をしているか（`draw-methods-canon` の WARP のテスト `draw_methods_composite_warp_tests.rs` で確かめる）。切り抜いた element で SSP がどう描くかは正典に無い。
3. **拡大の下の縁**: 案 A・C の `uv_rect` を狭めた `DrawBitmap`（LINEAR）と、案 B の切り抜きの節（PER_PRIMITIVE）の、DPI の拡大の下での縁の画素。切り抜きの外の色がにじむか。
4. **差分の描き直しの範囲**（brief の `wintf-visual-damage-redraw` の申し送り）: 案 B で、切り抜きの節の下の絵の件の範囲が、切り抜く前か後か。
5. **記録の置き場**: 2.4〜2.6・6.1・6.2 は `ShellIssue` の道で `shell_target.rs` を触らずに出せる。3.6（重ならない＝絵の大きさが要る）と 4.6（動く絵か＝焼いた後でないと分からない）は焼いた後でないと決まらない。`shell_target.rs`（973 行・`balloon-webp-names` も触る）・seriko の `table.rs`・compose の `plan_issues.rs`（どちらも `seriko-trigger-lottery-gaps` が触る）を避けて、読み込み 1 回に 1 件で出す口を探す。compose の `Records` の資源は在るが、面の表はスコープの数だけ組まれる。
6. **動く絵の 1 枚目**: 親の 0 番のコマと縮めた 1 枚が同じ絵であることは `first_frame_matches_frame_zero` が固めている。上限を越えて縮んだ絵・`asis` の絵でも同じ答えになるかを、設計で確かめる。

## 6. 規模と危うさ

- **規模: M（3〜7 日・9〜13 タスクの見込みどおり）**。読み・記録・`decompose` の条件・外形・計画の 4〜5 か所と決定論のテストで、どの案でも新しい仕組みの規模にはならない。
- **危うさ: 中**。既存の口（範囲の節・`decompose`・`ShellIssue`）が在り技術は既知。ただし、正典の位置の読みが字面で決まらないこと、範囲を持たない重ね方の答えが案で変わること、拡大の下の縁、記録の置き場が並走の約束に挟まれていること、の 4 点に判断が要る。

## 7. 設計の段への申し送り

- 「動かさない」は `film::decompose` の 1 条件で足り、アトラスの鍵を分ける必要は無い（brief の「鍵を分ける形が要る」は古い）。`import` との使い分け（4.4）もアトラスに触らずに成り立つ。
- 選ぶ軸は「切り抜いた絵を 1 枚の元画像として扱うか（A・C）、描く所で絞るか（B）」。正典の `--scaling` の文と近く入る行列の変換は前者に寄る。`reduce` などの範囲は後者のほうが局所的になる。
- `plan.rs`（883 行）に足すのは `BlitOp` の欄と組み立ての数行に留め、型や読みは兄弟のファイルへ置く。`nesting.rs` は触らない（入れ子の判定は `asis.rs` と同じ数字だけの判定を別に持つ）。
- 外形を案 B・C で直すなら、`plan_extent.rs` と `plan_bounds.rs` の 2 か所が要る（brief の一覧に `plan_bounds.rs` が無い）。幅 0 の原寸でも `(X, Y)` が外形に入る今の `merge` に注意する（3.6・5.2）。
- `balloon-inline-image` の brief が「`--clipping` の書き方の読みを共有できるか」を挙げている。書き方が `--clipping,左,上,右,下`（element定義）と `--clipping=左 上 右 下`（`\_b`）で違うので、共有できるのは「4 つの値の矩形と、その崩れの規則」の部分だけ。

## 8. SSP の測り（2026-12-03・要件の討議の議題 1 の承認による）

- **測り方**: SSP（`C:\wintools\ssp`）に入っている検体のゴースト「あるとてすと」（`alto_test`・作者名 testing）に一時的なシェル `clip-probe` を足し、MCP の `\![call,ghost,あるとてすと]` で呼んで `\![change,shell,clip-probe]` で切り替え、`dump_surface`（surface を指定＝初期状態の単独描画）で撮って画素を PIL で読んだ。終わったらシェルを `master` に戻してゴーストを閉じ、足したシェルを消した。起動中の「えも2DEBUG」には触れていない。reload はしていない。
- **検体**: `q.png`＝400×400 の 4 つの 200×200 の区画（左上 赤・右上 緑・左下 青・右下 黄）。`base.png`＝600×600 の白。どちらも左上の画素が SSP の透過色の扱いを受けた（赤の区画と黒の罫が透明になった）が、答えの読みには差し支えない。各面は `element0,overlay,base.png,0,0` の上に下の element1 を置いた（11・20 は base 無し）。

| 面 | element1 | SSP の答え | SSP の記録 |
|---|---|---|---|
| 0 | `overlay,q.png,100,100` | q の全体が (100,100)〜(499,499) | — |
| 1 | `…,100,100,--clipping,100,100,300,300` | 色の範囲 x 100〜299・y 100〜299（緑が x 200〜299・y 100〜199）＝**矩形の左上を X・Y に置く**・**幅＝右−左（右・下の端を含まない）** | — |
| 2 | `…,--clipping,300,300,500,500`（右・下がはみ出す） | 黄の 100×100 が (100,100)〜(199,199)＝重なる部分だけを位置を保って描く | — |
| 3 | `…,--clipping,100,100,300`（欄の不足） | q の全体＝書かれていない扱い | Error「clipping parameter too few 定義ミスです。」 |
| 4 | `…,--clipping,100,a,300,300`（数でない） | 範囲 x 100〜299・y 100〜399＝`a` を 0 として読んだ | Warning「定義ミスです。」 |
| 5 | `…,--clipping,300,100,100,300`（左 > 右） | element1 を描かない | Error「Element1 存在していません。:q.png」 |
| 6 | `…,--clipping,0,0,200,200,--clipping,200,200,400,400`（重複） | 黄の 200×200 が (100,100)＝**最後の `--clipping` を使う** | 記録なし |
| 7 | `…,--Clipping,100,100,300,300`（大文字） | 面 1 と同じ＝**名前の大小を区別しない** | 記録なし |
| 8 | `…,--clipping,500,500,600,600`（まったく重ならない） | element1 を描かない | Error「Element1 存在していません。」 |
| 10 | `…,--clipping,200,0,200,400`（幅 0） | element1 を描かない | Error「Element1 存在していません。」 |
| 11 | base 無しで `element0,overlay,q.png,0,0,--clipping,100,100,300,300` | 絵の α の範囲は (0,0)〜(199,199)。`dump_surface` の絵の大きさはどの面も 600×600 で、外形（窓の大きさ）はこの道具では測れなかった | — |
| 12 | `reduce,q.png,100,100`（切り抜き無し） | q の外の base が透明になる（α の範囲 102〜499） | — |
| 13 | `reduce,q.png,100,100,--clipping,100,100,300,300` | 切り抜いた絵の外（q の中でも矩形の外）の base まで透明になる＝**切り抜いた絵を 1 枚の画像として重ねる** | — |
| 14 | `overlay,20,100,100,--clipping,…`（ファイル名の欄が数字） | element1 を描かない | Error「Element1 存在していません。:20」＝数字をファイル名として読む |
| 15 | `…,--clipping,100,100,300,300,--alpha,128` | 面 1 と同じ範囲が半透明＝続くオプションと取り違えない | — |
| 16 | `replace,q.png,100,100,--clipping,300,300,500,500` | 黄の 100×100 だけを置き換え、はみ出した帯の base は残る | — |
| 17 | `…,--clipping, 100 ,100,300,300`（欄の前後の空白） | 面 1 と同じ | — |

- **要件への映し**: 正典に反する答えは無かったので、要件の討議の結論 1 のとおり要件を SSP に合わせた（1.3・2.3・2.4・2.5・2.7・2.6・3.2〜3.6）。案の選びへの効き目: 面 13 で、範囲を持たない重ね方は「切り抜いた絵を 1 枚の元画像として」効く（§4 の案 A・C の答え。案 B のまま描くと矩形の外の base が残り SSP と違う）。面 16 で、`replace` の範囲ははみ出した帯を含まない。

## 9. 設計の段の調査と決め（2026-12-03・`/kiro-spec-design -y`）

- **発見の種類**: light（既存の仕組みの拡張）。調べたのはコードの継ぎ目だけで、外部のライブラリは足さない（D2D の組み込みの Crop 効果だけを新しく使う）。
- **使った手引き**: `kiro-spec-design` の rules（design-principles・design-discovery-light・design-synthesis・design-review-gate）と、テンプレート（design・research）。

### 9.1 継ぎ目の確かめ

- **束縛から先は `ElementId` しか見ない**: `plan_mix.rs`（`replace` の範囲＝`atlas.entry(op.element).original`）・`plan_extent.rs` と `plan_bounds.rs`（外形＝束縛した絵の `original`）・`plan_cap.rs`（画素の数え＝`placement` の `uv_rect`・`trim_offset`）・`film::decompose`（`atlas.animation(id)`）・`gpu_atlas.rs`（葉＝`ElementId` ごと・`leaves` は `atlas.len()` の長さ）。束縛を「切り抜いた絵のエントリ」へ向ければ、計画・外形・表示の形を変えずに「1 枚の元画像」として流れる。
- **末尾に並ぶ追加のエントリの前例**: 動く絵の 2 枚目以降のコマは親と同じ `AtlasKey` を持って表の末尾に並び、`resolve` は最小の番号＝親を返す（`table.rs` の `with_frames`）。切り抜いた絵のエントリも同じ形にすれば、`AtlasKey`・`PictureKind` の形も、テストの鍵の字面も変えない。
- **記録の置き場**: 読み手の `ShellIssue` は入口（`shell_target.rs` 451〜458 行）の今の繰り返しが読み込み 1 回につき 1 件ずつ出す。`Reading` が今のブレスの見出しの原文を持つ（`collision_ex` の前例）。3.6（画像の大きさが要る）と 4.6（動く絵か）は焼いた後でないと決まらないが、焼く段（`bake_core`）は読み込みにつき 1 回で `Records::Emit`／`Quiet` を持つので、ここで出せば 1 回 1 件になる。合成の束縛は面の表を組むたびに走り、面の記述子を番号ごとに広げた後なので、記録の置き場に向かない。
- **焼く一覧**: 入口の `build_core` は `shell.surfaces`（`surface*` の行）の画像の element定義だけを `SurfaceSet` に渡し、`surface.append*` の行は渡さない（入れ子の面の行も外す）。`surface.append*` だけに在る絵は今も焼かれない（既存の穴・設計の OPEN QUESTION 3）。
- **`Element` の字面**: `Element {` の字面は 81 か所。欄を足さず、`ElementOptions::clipping()` で原文から読む形にした。`NormalizedElement` の字面は compose の 3 ファイル 5 か所だけなので欄を足す。
- **`DrawBitmap` の元の矩形と拡大**: 葉は 96 DPI の恒等で記録し、木を描くときに拡大（試験では 1.0・1.25・1.5）がかかる。`DrawBitmap` の元の矩形は拡大の下で矩形の外の画素も補間に使う（D2D は `DrawSpriteBatch` にだけ `D2D1_SPRITE_OPTIONS_CLAMP_TO_SOURCE_RECTANGLE` を持つ）。通常のエントリは詰めの透明の余白が受けるが、切り抜いた絵のエントリの隣は同じ絵の矩形の外の画素なので、縁に外の色が出る（3.1 に反する）。Crop 効果の `D2D1_BORDER_MODE_SOFT` は外を透明として扱い、切り抜いた大きさの画像ファイルと同じ縁になる。
- **1 枚目**: 動く絵の親は 0 番のコマで、縮めた 1 枚と同じ絵（`first_frame_matches_frame_zero`）。コマを読まない道は `animated.rs` の `shrink`（動きの 1 枚目 → 今までの 1 枚読み → 失敗）をそのまま使う。

### 9.2 案の評価（§4 の案 A・B・C の決め）

| 観点 | A（アトラスの切り抜いた絵のエントリ） | B（範囲の節） | C（葉の元の矩形） |
|---|---|---|---|
| SSP の面 13（`reduce` が外まで効く） | 合う | 合わない | 合う |
| SSP の面 16（`replace` は帯を含まない） | `original`＝交わり＋位置のずれで合う | 範囲の選びで合う | 合う |
| 計画・外形・画素の数えの形 | 変えない | `plan_extent`・`plan_bounds`・`plan_mix` | `PlanItem`・`plan_extent`・`plan_bounds`・`draw_nodes`・`gpu_atlas` |
| 近く入る行列の変換（`--scaling` の「clipping 後の元画像」） | エントリの `original` がそのまま元画像 | 節と絵の 2 つに変換を当て直す | 項の元の矩形と変換を合わせて持つ |
| 差分の描き直しの範囲 | 切り抜いた大きさ | 元の大きな絵 | 切り抜いた大きさ |
| 拡大の下の縁 | Crop 効果で外を透明に | 節の縁（PER_PRIMITIVE）の半透明 | 案 A と同じ手当てが要る |

- **選んだ案: A**。SSP の答えに合うのは A と C。A は切り抜いた絵が自分の `ElementId` と `original` を持つので、計画・外形・`replace` の範囲・画素の数え・`asis`・差分の描き直し・近く入る行列の変換が「別の 1 枚の画像」と同じ道を通る（形の必然で選んだ。タスクの数・触るファイルの数は根拠にしていない）。
- §4 で挙げた A の弱みは次のとおり手当てした: ①鍵の形 → コマの前例どおり末尾に並べ、`(親, 矩形)` の索引で引く ②アトラスが持つ意味 → 綴りの読みは読み手、アトラスは型つきの矩形と画像の交わりの算術だけ ③はみ出した帯 → `original` は交わり、ずれは合成が位置に足す ④縁のにじみ → 表示が切り抜いた絵の葉だけ Crop 効果で記録する。

### 9.3 合成の 3 つのレンズ（synthesis）

- **一般化**: 「切り抜いた絵」は「同じ頁の画素を共有する別のエントリ」の一種で、動く絵のコマ（末尾に並ぶ別のエントリ）と同じ型で表せる。`--scaling` などの行列の変換が入っても、エントリの `original` を元画像の大きさとして使えばよい。インターフェースは `clipped(親, 矩形)` の 1 つに留め、汎用の「派生エントリ」の仕組みは作らない。
- **作るか採るか**: 縁の外を透明にする処理は D2D の組み込みの Crop 効果を採る（自前のシェーダや余白つきの写しは作らない・CPU で切り出さない）。`--clipping` の読みは既存の字句の段の欄をそのまま使い、新しい字句解析を作らない。
- **簡素化**: 計画の項に欄を足す（案 C）・範囲の節を足す（案 B）は不要になった。`AtlasKey` に欄を足すのもやめた。読み手の `Element` に欄を足さず `ElementOptions::clipping()` にした。記録の置き場は既存の `ShellIssue` の道と焼く段の `Records` だけで、新しい記録の口は作らない。

### 9.4 読み手に綴りの読みを置く理由（転記層の決まりとの関係）

- 読み手は「意味を読まない転記層」だが、`collisionex` は読み手が欄を型つきの形へ起こし、使えない行を `ShellIssue` で返す前例がある。`--clipping` の 4 つの値・欄の不足・数でない値・重複・入れ子の面は、どれも綴りの段の崩れで、見出しの原文を持つのは読み手だけ。
- 意味の段（どこに置くか・描くか・動かすか・外形）は下流が持つ: 交わりの算術と 3.6・4.6 は焼く段、位置のずれと束縛は合成、縁の扱いは表示。読み手の `clipping()` は空の矩形も返し、描かない判断は下流がする。

### 9.5 危うさ

- Crop 効果の道と `DrawBitmap` の道の等倍の答えが、バイトで一致しない見込みは低いが確かめていない（設計の Risks・実装の最初の WARP の檻で確かめる）。
- 合成の色空間 F16 の直した葉は Crop 効果を含む葉を効果に通す（WARP の檻を 1 つ足す）。
- `surface.append*` の行だけの `--clipping` は焼く一覧に乗らない（既存の穴・OPEN QUESTION 3）。
- 欄を `,` で分け直すので、`[`〜`]` の中の `,` を含む欄は 2 つに割れる（element定義のオプションにその書き方は無い）。

## 10. 設計の討議: 切り抜いた動く絵を動かす（2026-12-03）

### 10.1 決め

- 開発者の決め（設計の討議・2026-12-03）: `--clipping` の element定義が動く絵（APNG・動く WebP）を指すときは、1 枚目で止めない。どのコマも同じ切り抜きの矩形で切り抜き、元の動く絵と同じコマの順と待ち時間で動かす。動く GIF は今までどおり 1 枚目だけ（切り抜いても静止画）。要件は 4.1〜4.7 と討議の結論 7 に書き直し済み。
- 正典の読み: ukadoc の element定義の `--clipping` の項の「これを使用するとアニメーション読み込みは無効となる」は、SSP のつくりで切り抜きの道を通ると動く絵として読まれない、という結果の説明と読み、areka の要件とはしない。areka の側に動く絵を切り抜けない理由は無い。`doc/COMPAT_ARCHITECTURE.md` §8 に正典の文と理由を添えて登記する（要件 8.1・8.3・8.4）。

### 10.2 コードで確かめたこと

- 動く絵のコマはどれもアトラスの別のエントリで、自分の置き場を持つ（`crates/areka-emo-atlas/src/animated.rs` の `append_frames`・2 枚目以降のコマは親と同じ `AtlasKey` で表の末尾に並ぶ）。コマごとに切り詰めるので、`placement`（`trim_offset` を含む）はコマごとに違う。
- どのコマも原寸が同じ: `animated::load` は全コマが見出しの寸法（`info.width`×`info.height`）と同じことを確かめ、違えば動く絵として読まずに 1 枚へ縮める。切り詰めの `original` は常に原画像の寸法（`trim.rs`）。ゆえに切り抜きの交わりと切り抜いた絵の `original` はどのコマも同じになる。
- `AtlasTable::animation(id)` は `Animation { frames, delays_ms, loop_count }` を返し、`frames[0]` が親。`with_frames` は「2 枚以上・待ち時間と同じ数・0 番が親・表の内」を `assert!` する（`table.rs`）。
- `film::decompose`（`crates/areka-emo-compose/src/film.rs` 80 行あたり）は束縛した番号で `atlas.animation(id)` を引き、`film::check` は「0 番が自分・どのコマの原寸も 0 番と同じ」を見る。切り抜いた絵の 0 番のコマに `Animation` を登記すれば、`film.rs` を変えずに切り抜いた動く絵が子（`FilmId` は切り抜いた絵の番号）として動く。
- `import`（`import.rs`）は `atlas.resolve`（親）で引いて `animation(親)` を使うので、切り抜かずに動く（要件 4.4）。切り抜き無しの element定義も親へ束縛するので全体が動く（4.3）。
- `asis`: `atlas_bind.rs` は通常の絵と `asis` 用の絵の両方が `animation` を持つとき、コマどうしを `zip` で `AsisPictures` に対応させる。切り抜いた絵も同じ形で対応させる。
- 上限: 上限の判定は鍵ごとに元の動く絵で行われ、越えたら親は `animation` を持たない 1 枚になる。切り抜いた絵は画素を持たないので判定に効かない（要件 4.7）。
- 表示のテストの道具は `presenter_test_support` の `set_film` で子のコマを選べる（WARP の檻でコマ 0・1 を描き分けられる）。

### 10.3 設計で変えたこと

- 「`--clipping` だけで使う動く絵のコマを読まない」部品（StillFrames: `still_paths`・`animated::load` の `frames` 引数・`Loaded::Stopped`・`stopped` の集合）と、4.6 の「動く絵を動かさない」`debug!` を外した。`animated.rs` は触らないファイルに戻した。設計の OPEN QUESTION 1（StillFrames を入れるか）は消し、残りを繰り上げた。
- 切り抜いた絵を作る段（ClipViewBuilder）は、親が動く絵ならコマごとに同じ矩形で `view_entry` を当てたエントリを作り、0 番のコマの切り抜いた絵に親の待ち時間・繰り返し回数を写した `Animation` を登記する（`bake_core` が動く絵のコマの `Animation` に続けて `with_frames` へ渡す）。番号は動く絵のコマの後ろで、`(親, 矩形)` ごとに 0 番、続けて 1 番以降。矩形と重ならないコマは `placement = None` の全透明のコマで、順と待ち時間を保つ（要件 4.6）。
- `is_clipped_view` はコマの切り抜いた絵も含み、表示はどのコマの葉も Crop 効果で記録する。
- 新しい論点（設計の OPEN QUESTION 4）: 同じ動く絵を切り抜き無しと `--clipping` で使い、その動く絵が分解されない（待ち時間の合計 0 など）とき、seriko の分解しなかった絵の `warn!` が同じ相対パスで子ごとに出る。仮定は受け入れる（`film.rs`・seriko の `table.rs` は触らない）。

## 11. 設計の討議の決め（2026-12-03・開発者が推奨どおり承認）

- 拡大の下の縁は、WARP の檻を表示の最初のタスクで先に立てて確かめる。赤なら GPU の `CopyFromBitmap` で透明の余白つきの専用ビットマップへ替える（設計の Risks）。
- 焼く一覧に `surface.append*`ブレスの画像の element定義を足す（`shell_target.rs` の数行）。`surface.append*`ブレスの `--clipping` が消えることと、`surface.append*`ブレスにだけ出る画像が描かれない既存の穴を一緒に直す。要件 7.1 に例外を足した。`shell_target.rs` は同じウェーブの `balloon-webp-names` も触るので、触る行を知らせた。
- 最後の `--clipping` の値が足りないときは、その前の 4 つそろった `--clipping` を使う。**SSP では測っていない**（§8 の測りに含めなかった）。
- 焼く段の記録の見出しは面の記述子から組み立てる（原文の空白は再現しない）。
- 分解されない切り抜いた動く絵の `warn!` が子ごとに出ることは受け入れる。
- `balloon-webp-names` の返事（2026-12-03）: 同じセッションが `shell_target.rs` で触るのは 10・41・70 付近・90 行目だけで、焼く一覧（608〜620 行）とは重ならず、行数も増やさない。

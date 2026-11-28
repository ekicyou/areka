# Requirements Document

## Project Description (Input)

- **困っている人**: ゴーストの作者と利用者。`blend-*`（加算・乗算・スクリーン・覆い焼きなど、画像編集ソフトのレイヤーの合成にあたる描画メソッド）で書いた element定義・pattern定義・着せ替えが描かれず、その部品やコマや着せ替えが消える。開発者にとっては、ブレンドの種類の一覧が正典より少ない（areka は 19 種・ukadoc は 28 種）。
- **今の状態**: `draw-methods-canon`（2026-11-28 着地）で、シェルの合成は GPU（D2D）の描画の木へ移った。描く道は「面ごとの描く計画（語 → 重ね方の写し 1 か所）→ 描画の木の節（重ね方 → D2D の写し 1 か所）→ wintf が GPU で描く」の 3 段である。読み手は `blend-*` の語（新書式 55・旧い別名 2）を落とさずに運び、合成は「描けない語」として計画に入れず、読み込みの入口が 1 行 1 件の `warn!` を出す。wintf の描く中身には D2D の重ね方 13 種とブレンド 26 種の口が既にあるが、計画の重ね方には重ね方の 5 つしか無く、ブレンドの腕が無い。ブレンドの種類の一覧は 19 種のままである。
- **変えたいこと**: D2D の合成の規則（重ね方 13 種・ブレンド 26 種）を、ukadoc に無いものも含めて全部、element定義・pattern定義・着せ替えで GPU で描く。areka の正規の名は `d2d-<D2D の列挙値の名>` とし、ukadoc の語はその別名にして、D2D の合成であることを名前で明かす。D2D に無い ukadoc 独自の合成は描かず、別の spec に分けて起票する。語ごとの画素を決定論のテストで固定し、網羅台帳の 57 行と `doc/COMPAT_ARCHITECTURE.md` §8 を今の働きに合わせ、実機で確かめる。

（出どころ: `.kiro/specs/draw-methods-blend/brief.md`。最新の測りは同 brief の「2026-11-28 棚卸㊺の再測定」と「申し送り（draw-methods-canon より）」の節。原則は 2026-11-28 の要件の討議で開発者が足した。）

## Introduction

本仕様は、シェルの `surfaces.txt` の描画メソッドに、D2D の合成の規則を正規の名で足し、ukadoc の `blend-*` の語（新書式・`-fast` 付き・旧い別名）と今の重ね方の語をその別名として描けるようにする。今描けている重ね方の語（`overlay`・`overlay-fast`・`interpolate`・`replace`・`asis`・`reduce`）と pattern定義の `base` は完了 `draw-methods-canon` が描き、この仕様の後も同じ画素を保つ。

**原則**（開発者の決め）:

- **D2D の合成の規則は全部載せる・ukadoc に無くても載せる**。対象は D2D の重ね方（`D2D1_COMPOSITE_MODE` の 13 種）と Blend 効果のブレンド（`D2D1_BLEND_MODE` の 26 種）で、見え方の定義はどちらも D2D である。
- **D2D に無い ukadoc 独自の合成は載せず、別の spec に分けて起票する**（光る 2 種・議題 6）。
- **自前の効果（pixel shader）は今回は作らない。ただし後で足せる余地を残す**（描く計画の重ね方と描画の木の節の形を、D2D の組み込みの合成に閉じた形にしない）。
- **正規の名は `d2d-<D2D の列挙値の名>`**。列挙値の名から接頭辞（`D2D1_COMPOSITE_MODE_`・`D2D1_BLEND_MODE_`）を外し、小文字にして `_` を `-` にする（`D2D1_COMPOSITE_MODE_SOURCE_OVER` → `d2d-source-over`・`D2D1_BLEND_MODE_LINEAR_DODGE` → `d2d-linear-dodge`）。2 つの規則を組むときは列挙値の名を並べる（議題 1）。ukadoc の語は正規の名へ写す別名として読み、areka の型・記録・台帳・文書は正規の名で語る。

正典は ukadoc の `descript_shell_surfaces` の描画メソッドと `blend-*` の語ごとの項である（ukadoc の文書 MCP で `blend-` を引いた 57 件・brief の要約による。要件の作成と討議の時点で ukadoc の MCP が応答しなかったため、逐語の引き直しは議題 8）。要点（要約）:

- **種類は 28**: `blend-add`・`blend-multiply`・`blend-screen`・`blend-overlay`（SSP 2.8.36）／`blend-color`・`blend-color-dodge`・`blend-hard-light`・`blend-hue`・`blend-luminosity`・`blend-saturation`・`blend-soft-light`（2.8.39）／`blend-color-burn`・`blend-darken`・`blend-darker-color`・`blend-difference`・`blend-divide`・`blend-exclusion`・`blend-hard-mix`・`blend-lighten`・`blend-lighter-color`・`blend-linear-burn`・`blend-linear-light`・`blend-pin-light`・`blend-subtract`・`blend-vivid-light`（2.8.40）／`blend-dither`（2.8.44）／`blend-add-glow`・`blend-color-dodge-glow`（2.8.46）。
- **`-fast` 付きは 27**: `blend-dither` にだけ `-fast` が無い（見出し `blend-dither-fast` は ukadoc に無い）。`-fast` 付きは「ベースのレイヤの不透明度に応じて重ねる」。振る舞いは `overlay-fast` と同じで外形は変わらず、上書きの代わりにその種類の合成を行う。名前の「fast」は歴史の都合で、速いわけではない。
- **旧い別名は 2**: `overlaymultiply`＝`blend-multiply-fast`、`overlayscreen`＝`blend-screen-fast`。
- 各語の説明は「新しいレイヤを○○合成で重ねる。画像編集ソフト（Photoshop など）の○○のレイヤーの合成にあたる」の形で、**式は載っていない**。光る 2 種（`blend-add-glow`・`blend-color-dodge-glow`）は CLIP STUDIO PAINT の「加算（発光）」「覆い焼き（発光）」にあたると書く。`blend-dither` は「ディザ合成で重ねる」とだけ書く。
- どの語も、着せ替え・element定義でも使える。シェルの descript.txt に `seriko.use_self_alpha,full` を置くことを勧めている。
- 描画メソッド全般の決まり（ベースレイヤと新規レイヤ・新規レイヤの範囲の外は何も合成しない・最初の element ではほとんどの語が `base` と同義）は、完了 `draw-methods-canon` の要件の Introduction の要約のとおり。

**D2D の重ね方 13 種と ukadoc の別名**（今の重ね方の語を別名にするのは議題 2）:

| D2D の列挙値 | 正規の名 | ukadoc の別名 |
|---|---|---|
| `SOURCE_OVER`(0) | `d2d-source-over` | `overlay` |
| `DESTINATION_OVER`(1) | `d2d-destination-over` | `interpolate` |
| `SOURCE_IN`(2) | `d2d-source-in` | − |
| `DESTINATION_IN`(3) | `d2d-destination-in` | `reduce` |
| `SOURCE_OUT`(4) | `d2d-source-out` | − |
| `DESTINATION_OUT`(5) | `d2d-destination-out` | − |
| `SOURCE_ATOP`(6) | `d2d-source-atop` | `overlay-fast`・`overlayfast` |
| `DESTINATION_ATOP`(7) | `d2d-destination-atop` | − |
| `XOR`(8) | `d2d-xor` | − |
| `PLUS`(9) | `d2d-plus` | − |
| `SOURCE_COPY`(10) | `d2d-source-copy` | − |
| `BOUNDED_SOURCE_COPY`(11) | `d2d-bounded-source-copy` | `replace`（新規レイヤの範囲の外を変えない＝今の「`SOURCE_COPY` を範囲で切る」と同じ答え） |
| `MASK_INVERT`(12) | `d2d-mask-invert` | − |

`asis`（新規レイヤの透過を無視する）と `base` は D2D の 1 つの規則に当たらないので、ukadoc の語のまま残す。

**D2D のブレンド 26 種と ukadoc の別名**（`-fast` の別名は `d2d-<ブレンド>-source-atop`＝D2D のブレンドを D2D の `SOURCE_ATOP` で閉じる組・議題 1）:

| D2D の列挙値 | 正規の名 | ukadoc の別名 | D2D の列挙値 | 正規の名 | ukadoc の別名 |
|---|---|---|---|---|---|
| `MULTIPLY` | `d2d-multiply` | `blend-multiply` | `OVERLAY` | `d2d-overlay` | `blend-overlay` |
| `SCREEN` | `d2d-screen` | `blend-screen` | `SOFT_LIGHT` | `d2d-soft-light` | `blend-soft-light` |
| `DARKEN` | `d2d-darken` | `blend-darken` | `HARD_LIGHT` | `d2d-hard-light` | `blend-hard-light` |
| `LIGHTEN` | `d2d-lighten` | `blend-lighten` | `VIVID_LIGHT` | `d2d-vivid-light` | `blend-vivid-light` |
| `DISSOLVE` | `d2d-dissolve` | `blend-dither`（`-fast` 無し） | `LINEAR_LIGHT` | `d2d-linear-light` | `blend-linear-light` |
| `COLOR_BURN` | `d2d-color-burn` | `blend-color-burn` | `PIN_LIGHT` | `d2d-pin-light` | `blend-pin-light` |
| `LINEAR_BURN` | `d2d-linear-burn` | `blend-linear-burn` | `HARD_MIX` | `d2d-hard-mix` | `blend-hard-mix` |
| `DARKER_COLOR` | `d2d-darker-color` | `blend-darker-color` | `DIFFERENCE` | `d2d-difference` | `blend-difference` |
| `LIGHTER_COLOR` | `d2d-lighter-color` | `blend-lighter-color` | `EXCLUSION` | `d2d-exclusion` | `blend-exclusion` |
| `COLOR_DODGE` | `d2d-color-dodge` | `blend-color-dodge` | `HUE` | `d2d-hue` | `blend-hue` |
| `LINEAR_DODGE` | `d2d-linear-dodge` | `blend-add` | `SATURATION` | `d2d-saturation` | `blend-saturation` |
| `COLOR` | `d2d-color` | `blend-color` | `LUMINOSITY` | `d2d-luminosity` | `blend-luminosity` |
| `SUBTRACT` | `d2d-subtract` | `blend-subtract` | `DIVISION` | `d2d-division` | `blend-divide` |

例: `blend-multiply-fast`・`overlaymultiply` → `d2d-multiply-source-atop`、`overlayscreen` → `d2d-screen-source-atop`。光る 2 種（`blend-add-glow`・`blend-color-dodge-glow` とその `-fast` 付きの 4 綴り）は D2D に当たらず、この仕様では描かない。

受益者はゴーストの作者と利用者であり、この仕様での「目に見える成果」は次のとおり。

- ukadoc の `blend-*` の 26 種・`-fast` 付き 25・旧い別名 2 つで書いた部品・コマ・着せ替えが描かれる。
- D2D の重ね方とブレンドを、正規の名（`d2d-*`）で `surfaces.txt` に書ける（議題 5）。
- それらの行について、読み込みのときの「描けない描画メソッド」の記録が出なくなる。
- 窓が透けて見える所のクリックの透過と、触った所の当たり判定の名前が、合成の後の見え方に従う。
- 今描けているシェル（重ね方の語と `base` だけのシェル）の見え方は変わらない。

本文の語: 「ベースレイヤ」「新規レイヤ」「新規レイヤの範囲」は正典の語。「合成の答え」はサーフェスを組んだ結果の絵（画面に出る絵）。「正規の名」は `d2d-*` の語、「別名」は正規の名へ写す ukadoc の語。「D2D の重ね方の語」は `D2D1_COMPOSITE_MODE` の 13 の正規の名とその別名。「ブレンドの語」は `D2D1_BLEND_MODE` の 26 の正規の名・`d2d-*-source-atop` の 25・それらの別名。「`-source-atop` の語」は `d2d-*-source-atop` とその別名（`blend-*-fast`・旧い別名 2）、「`-source-atop` でないブレンドの語」はそれ以外のブレンドの語。「光る 2 種」は `blend-add-glow`・`blend-color-dodge-glow` とその `-fast` 付きの 4 綴り。「議題 n」は末尾の「議題」の節の番号。

## Boundary Context

- **In scope**:
  - D2D の重ね方 13 種とブレンド 26 種の正規の名（`d2d-*` の 13＋26＋`-source-atop` の 25＝64 綴り）と、ukadoc の別名（`blend-*` の 53 綴り・今の重ね方の語 6 綴り）を、規則と組へ解くこと。`blend-dither-fast` と光る 2 種を描かないこと。
  - それらの語を「描ける語」にし、element定義・通常のアニメーションの pattern定義・着せ替えの pattern定義・入れ子の面を指す語で、GPU で描くこと。
  - `-source-atop` の語を、D2D のブレンドと D2D の `SOURCE_ATOP` の組で描くこと（wintf に描く口が足りなければ、その口を wintf に足すことを含む）。
  - 自前の効果を後で足せる余地を、描く計画の重ね方と描画の木の節の形に残すこと（今回は作らない）。
  - 読み手の語の表（`crates/areka-parsers/src/shell/element_method_words.rs` とその兄弟のテスト）に正規の名を足すこと（議題 5）。
  - 見え方の定義を D2D とすることと、正典が黙っている所の決めを §8 に記すこと。
  - ukadoc 独自の合成（光る 2 種）を別の spec に分けて起票すること（議題 6）。
  - 決定論のテスト（語ごとの画素）・ブレンドの語を「描けない語の例」として使っている今のテストの書き直し・網羅台帳の 57 行・§8・語の表の説明の直し・実機の確かめ。
- **Out of scope**:
  - D2D に無い ukadoc 独自の合成（光る 2 種）を描くこと・自前の効果（pixel shader）を作ること（別の spec）。
  - 読み手（`crates/areka-parsers/`）のうち語の表の外（`decode.rs`・`model.rs` ほか）・「描けるか」の 1 か所の門の形・pattern定義の `base`・`asis`（完了 `draw-methods-canon`）。今の重ね方の語の画素は変えない。
  - `move` とアニメーションを呼ぶ語（`seriko-pattern-calls`）・`auto`（`element-clipping-option` の後の別件）・element定義のオプションの働き（`element-clipping-option`）。
  - α の宣言の読み方（完了 `self-alpha-declaration`）。正典は `blend-*` に `seriko.use_self_alpha,full` を勧めるが、areka は宣言の読み方を変えない。
  - 外形の求め方（`extent-element-offset`）・合成の精度（f16＝`compose-f16-precision`）・表示の段（窓・スワップチェーン）。
- **Adjacent expectations**:
  - 上流（どれも完了・決めはそのまま引き継ぐ）: `draw-methods-canon`（語を運ぶ読み手・「描けるか」の 1 か所・描く計画と描画の木の節・まとめの節・画面と同じ合成の答えを読むクリックの透過と当たり判定の名前と `dump_surface`・WARP の画素の檻）・`wintf-d2d-composite-rules`（節ごとの重ね方 13 種とブレンド 26 種の口・描画面ごとの入れ物・読み戻し）・`self-alpha-declaration`。
  - 下流: `animated-image-import`（`method.rs`・seriko の `table.rs` を後で触る）・`compose-f16-precision`（この仕様の後）・ukadoc 独自の合成の別の spec（この仕様が残す余地の上に自前の効果を足す）。
  - 同じウェーブ（C29）の約束: 新しい WARP の画素のテストのファイルは emo-present の `draw_nodes.rs` から宣言し、emo-present の `shell_target.rs` に触らない（`mount.rs` は `balloon-text-visual-tree` の持ち分なので触らない）。読み手は語の表 `element_method_words.rs` とその兄弟のテストだけに触る（`decode.rs`・`model.rs` は `ghost-alias-file` の持ち分なので触らない）。`log_firing_tests.rs` は直すが、`extent-element-offset` の記録のテストは別のファイル。seriko の `table.rs` はテストの期待 1 か所だけ。§8 と網羅台帳は別々の行だけ（許す重なり）。wintf に口を足すときは wintf の中で閉じる（C29 で wintf の描く中身を直すのはこの仕様だけ・`balloon-text-visual-tree` は wintf を使うだけで `visual/draw/`・`draw_content.rs` に触らない。口を足すと `MixMode` を見る所＝`draw/` の各ファイル・`promotion_shape.rs`・`world_visual.rs` まで届きうる）。

## Requirements

### Requirement 1: 語の表（正規の名と別名）

**Objective:** ゴーストの作者として、ukadoc に載っている語でも D2D の名でも、書いた語を areka がどの D2D の合成か読み違えずに受け取ってほしい。それにより、SSP 向けに書いたシェルの語が一つも落ちず、areka がどの D2D の合成で描くかが名前で分かるため。

#### Acceptance Criteria

1. The areka shall 合成の規則として D2D の重ね方 13 種とブレンド 26 種（Introduction の 2 つの表）をちょうど持ち、それより多くも少なくも持たない。
2. The areka shall 規則ごとの正規の名を `d2d-<D2D の列挙値の名>`（Introduction の変換の規則）、ブレンドと `SOURCE_ATOP` の組の正規の名を `d2d-<ブレンドの列挙値の名>-source-atop`（`dissolve` を除く 25）とし、型・記録・網羅台帳・文書で合成を指すときはこの正規の名を使う。
3. When 描画メソッドの語が ukadoc の別名（Introduction の 2 つの表の別名の列）であるとき, the areka shall その語を表のとおりの正規の名として解き、正規の名と同じに描く（例: `blend-add` → `d2d-linear-dodge`・`blend-divide-fast` → `d2d-division-source-atop`・`overlaymultiply` → `d2d-multiply-source-atop`）。
4. When 描画メソッドの語が正規の名であるとき, the areka shall element定義・pattern定義のどちらでも、その語を別名と同じに解いて描く（議題 5）。
5. If 描画メソッドの語が `blend-dither-fast`（区切りを変えた綴りを含む）であるとき, the areka shall その語を未知の語として扱い、描かない（正典に無い組を読まない）。
6. If `blend` または `d2d` で始まるが、正規の名にも別名にも当たらない語が書かれているとき, the areka shall その語を未知の語として扱い、ほかの規則として描かない。
7. The areka shall 語の比べ方を完了 `draw-methods-canon` の決めのまま保つ（element定義は書かれた綴りの完全一致・pattern定義は今の正規化の規則）。

### Requirement 2: D2D の重ね方の語の見え方

**Objective:** ゴーストの作者として、`d2d-xor`・`d2d-plus` など ukadoc に無い D2D の重ね方も、D2D の定義どおりに描かれてほしい。それにより、D2D の合成を名前のとおりに使えるため。

#### Acceptance Criteria

1. The areka shall D2D の重ね方の語の見え方を、D2D の `DrawImage` にその重ね方を渡した答え（Microsoft の `D2D1_COMPOSITE_MODE` の文書の定義）とし、§8 に「重ね方の見え方は D2D の定義に従う」と記す。
2. When ukadoc に別名の無い D2D の重ね方の語（`d2d-source-in`・`d2d-source-out`・`d2d-destination-out`・`d2d-destination-atop`・`d2d-xor`・`d2d-plus`・`d2d-source-copy`・`d2d-mask-invert`）で合成するとき, the areka shall 新規レイヤの範囲の外への効き方も D2D の定義のとおりにする（議題 3）。
3. The areka shall 今の重ね方の語（`overlay`・`overlay-fast`・`overlayfast`・`interpolate`・`replace`・`reduce`）を正規の名の別名にしても、その語で書いたシェルの合成の答えをこの仕様の前と同じ画素に保つ（議題 2）。

### Requirement 3: `-source-atop` でないブレンドの語の見え方

**Objective:** ゴーストの作者として、`blend-multiply` などで書いた部品が、D2D の同じ種類のブレンドと同じに見えてほしい。それにより、画像編集ソフトで作った見た目に近いものが、公開された 1 つの定義で毎回同じに出るため。

#### Acceptance Criteria

1. The areka shall `-source-atop` でないブレンドの語の見え方を、D2D の Blend 効果のその種類の定義（Microsoft の「Blend effect」の文書の式・W3C Compositing and Blending と同じ形）とし、§8 に「ブレンドの見え方は D2D の定義に従う」と記す。
2. When `-source-atop` でないブレンドの語で、ベースレイヤと新規レイヤがどちらも不透明な所を合成するとき, the areka shall その所の色を、その種類の D2D の式でベースレイヤの色と新規レイヤの色から求める（例: `blend-multiply` でベースレイヤの赤 200・新規レイヤの赤 100 の所は、赤 200×100÷255 ≈ 78）。
3. When `-source-atop` でないブレンドの語で、ベースレイヤが全透明な所に新規レイヤが来たとき, the areka shall D2D の定義のとおり、その所に新規レイヤを `overlay` と同じに載せる。
4. When `-source-atop` でないブレンドの語で、新規レイヤが全透明な所、または新規レイヤの範囲の外を合成するとき, the areka shall ベースレイヤをそのまま残す。
5. When `-source-atop` でないブレンドの語で、ベースレイヤか新規レイヤが半透明な所を合成するとき, the areka shall D2D の定義のとおり、合成の後の不透明度を `overlay` と同じ（新規レイヤの不透明度＋ベースレイヤの不透明度×（1−新規レイヤの不透明度）・ベースレイヤ 40%・新規レイヤ 50% の所は 70%）にする。
6. When 語が `d2d-dissolve`（別名 `blend-dither`）であるとき, the areka shall D2D の `DISSOLVE` の定義（画素の座標を種にした決定論の擬似乱数で、新規レイヤを載せるか載せないかを不透明度に応じて分ける）で描き、同じ入力からは毎回同じ画素を出す（フレームごとに画素が揺れない）。
7. The areka shall 規則ごとの見え方を、element定義・通常のアニメーションの pattern定義・着せ替えの pattern定義のどれでも同じ規則で決める（違うのはベースレイヤが何かだけ・Requirement 6）。

### Requirement 4: `-source-atop` の語の見え方

**Objective:** ゴーストの作者として、`blend-*-fast` と旧い別名で書いた部品が、ベースの絵の形からはみ出さずに合成されてほしい。それにより、影や光を土台の形の中だけに乗せられるため。

#### Acceptance Criteria

1. The areka shall `-source-atop` の語の見え方を、同じ種類の D2D のブレンドの答えを、D2D の重ね方 `SOURCE_ATOP` でベースレイヤへ閉じたもの（W3C Compositing and Blending の source-atop とブレンドの一般式）とし、§8 に記す（議題 1）。
2. When `-source-atop` の語でベースレイヤが不透明な所を合成するとき, the areka shall その所を、同じ種類の `-source-atop` でない語で不透明なベースレイヤに合成したときと同じ色にする。
3. When `-source-atop` の語でベースレイヤが全透明な所を合成するとき, the areka shall その所に何も合成せず、全透明のまま残す。
4. The areka shall `-source-atop` の語で合成した後の不透明度を、どの所でもベースレイヤの不透明度のままにする（外形を変えない・正典「`overlay-fast` と同じ」）。
5. When `-source-atop` の語で新規レイヤが半透明な所、全透明な所、または新規レイヤの範囲の外を合成するとき, the areka shall 新規レイヤの不透明度が低いほど合成を薄く効かせ、全透明な所と範囲の外ではベースレイヤをそのまま残す。
6. The areka shall `-source-atop` の語を、D2D の組み込みの合成（Blend 効果・`BlendImage`・重ね方）の組み合わせだけで描く。

### Requirement 5: D2D に無い ukadoc 独自の合成と、後で足す余地

**Objective:** ゴーストの作者として、areka が描かない語を書いたときは、描かないことが記録と文書で分かってほしい。開発者として、それを後で描く spec が、今回の形を作り直さずに自前の効果を足せてほしい。

#### Acceptance Criteria

1. When 語が光る 2 種（`blend-add-glow`・`blend-add-glow-fast`・`blend-color-dodge-glow`・`blend-color-dodge-glow-fast`）であるとき, the areka shall その部品またはコマを描かず、今と同じく読み込み 1 回につき 1 行 1 件、どのサーフェス・どの行・どの語かが分かる `warn!` を出し、読み込みを失敗にしない。
2. The areka shall 光る 2 種を、近い D2D の規則（`d2d-linear-dodge`・`d2d-color-dodge`・`d2d-plus` ほか）へ読み替えて描かない。
3. The areka shall 光る 2 種の網羅台帳の行を「D2D に無い ukadoc 独自の合成で、この仕様では描かない」とし、それを描く別の spec の名を書く。§8 に同じ決めを記す。
4. The areka shall 描く計画の重ね方と描画の木の節を、D2D の組み込みの規則でない合成（自前の効果）の腕を後で足せる形にし、その腕を足すときに今の規則の腕・別名の表・「描けるか」の 1 か所の形を作り直さずに済むようにする（今回は自前の効果を作らない）。
5. The areka shall ukadoc 独自の合成を描く別の spec を、この仕様の要件の討議のあいだに `/kiro-discovery` で起票し、その brief に光る 2 種の 4 綴り・この仕様が残す余地・正典の要点を書く（議題 6）。

### Requirement 6: どこで描くかとベースレイヤ

**Objective:** ゴーストの作者として、どの語を element定義・アニメーションのコマ・着せ替え・入れ子の面のどこに書いても同じ決まりで描かれてほしい。それにより、どこに書いたかで見え方が変わらないため。

#### Acceptance Criteria

1. When element定義の画像の行が正規の名か別名で書かれているとき, the areka shall その element を、番号の順に直前までの合成の答えをベースレイヤにして合成する（完了 `draw-methods-canon` の Requirement 3.1 の決まり）。
2. When 通常のアニメーションのコマ、または着せ替えの pattern が正規の名か別名で書かれているとき, the areka shall そのコマまたは pattern を、完了 `draw-methods-canon` の Requirement 3.2・3.3 のベースレイヤの決まりのまま合成する。
3. When ブレンドの語や D2D の重ね方の語が入れ子の面（別のサーフェスの合成の答え）を指しているとき, the areka shall 入れ子の面の合成の答えを 1 枚の絵として、その絵をその規則で合成する（今の「描けない語で外さず中身を普通に重ねる」扱いから替える・正典「element合成の結果が一枚の画像のように扱われる」と完了 `draw-methods-canon` の Requirement 2.7 の形に揃える）。
4. When 最初の element（ベースレイヤが空）が正規の名か別名で書かれているとき, the areka shall 新規レイヤを色と不透明度のままベースレイヤへ写す（`-source-atop` の語・`d2d-source-atop` ほか D2D の定義では何も載らない語も描く・正典の「ほとんどのものが `base` と同義」と、完了 `draw-methods-canon` が SSP の測りで `overlay-fast` を最初の element で描くと決めた Requirement 3.4 に揃え、別名と正規の名で答えを分けない・議題 4）。
5. The areka shall 合成した部品について、ベースレイヤの外にはみ出す新規レイヤの扱いと、サーフェスの外形の求め方を今のまま変えない（外形は `extent-element-offset` の持ち分）。
6. The areka shall 今の重ね方の語と `base` だけで書いたシェルの合成の答えを、この仕様の前と同じ画素に保つ。

### Requirement 7: 記録

**Objective:** ゴーストの作者として、描けるようになった語では警告が出ず、描かない語を書いたときだけ一度分かってほしい。それにより、記録を読んで直すべき所だけが目に入るため。

#### Acceptance Criteria

1. When この仕様で描けるようになった語の element定義の行または pattern定義を読み込むとき, the areka shall その行について「描けない描画メソッド」の記録を出さない。
2. When `blend-dither-fast`・規則に当たらない `blend-*`／`d2d-*` など未知の語の行を読み込むとき, the areka shall 今と同じく読み込み 1 回につき 1 行 1 件、どのサーフェス・どの行・どの語かが分かる `warn!` を出し、その部品またはコマを描かず、読み込みを失敗にしない。
3. The areka shall 「描けるか」の答えを、正規の名と別名についても語ごとの 1 か所から出し、読み込みの記録・合成・当たり判定・外形の求め方のどれも同じ答えを使う（完了 `draw-methods-canon` の Requirement 6.1）。
4. If 動いている Windows がブレンドを描く口を持たないとき（今の wintf の `BlendImage` なら Windows 10 1903 より前）, the areka shall ブレンドの部品を `-source-atop` でない語は `d2d-source-over`、`-source-atop` の語は `d2d-source-atop` と同じに描き、`error!` を 1 度だけ残し、panic にしない（今の wintf の扱いを `-source-atop` の語へ広げる）。
5. While 同じシェルを表示しているあいだ, the areka shall 合成のたびや `always` のアニメーションの周ごとに、合成についての `warn!` 以上の記録を出し直さない。

### Requirement 8: 画面と同じ答えを読む働きと描き直し

**Objective:** 利用者として、この仕様の語で描いた所でも、見えている絵とクリックの通り方・触った所の名前・書き出した画像が食い違わないでほしい。それにより、透けて見える所で下の窓が押せ、MCP で見る絵が画面と同じになるため。

#### Acceptance Criteria

1. When マウスがこの仕様の語で合成した所の上にあるとき, the areka shall その点で画面に出ている合成の答えの不透明度が 0.5 未満ならクリックを下の窓へ通し、0.5 以上なら窓で受ける（`-source-atop` の語でベースの外形に切り抜かれた所・`d2d-dissolve` で載らなかった所・D2D の重ね方で消した所を含む・完了 `draw-methods-canon` の Requirement 7.1）。
2. When 当たり判定の名前を求めるとき, the areka shall クリックの透過と同じ合成の答えで「不透明度 0.5 未満の点は当たり無し」を確かめ、2 つの判定が同じ点で食い違わないようにする。
3. When MCP の `dump_surface` または窓を出さない書き出し（`--offline-dump`）でこの仕様の語を含むサーフェスを書き出すとき, the areka shall 画面に出る合成と同じ描き方で描いた画素を返し、今の応答の形を変えない。
4. When この仕様の語を含むサーフェスの一部だけが変わったとき, the areka shall 範囲だけを描き直した答えを、サーフェス全体を描き直した答えとバイト単位で一致させる（`d2d-dissolve` の模様と、範囲の外へ効く D2D の重ね方を含む）。
5. The areka shall この仕様の語を含むサーフェスでも、フレームを 1 つ遅らせる形を取らず、合成の答えを今の重ね方の語と同じフレームで画面に出す。

### Requirement 9: 決定論のテスト

**Objective:** 開発者として、語ごとの画素がテストで固定されていてほしい。それにより、後の合成の変更（f16 の精度・element ごとの行列の変換・自前の効果の追加など）で見え方が黙って変わらないため。

#### Acceptance Criteria

1. The areka shall ブレンドの 26 種のそれぞれと、`-source-atop` の 25 のそれぞれについて、ベースレイヤが不透明・半透明・全透明の所、新規レイヤが半透明・全透明の所、新規レイヤの範囲の外の所の画素を、決定論のテストで固定する（`d2d-dissolve` は、同じ入力で 2 回描いた画素が一致することと、新規レイヤが不透明な所・全透明な所の画素を固定する）。
2. The areka shall D2D の重ね方 13 種のそれぞれについて、同じ所の組と新規レイヤの範囲の外の所の画素を、決定論のテストで固定する。
3. The areka shall 合成の答えの画素のテストを、CPU の描き手（WARP）で、色の各成分の許容差 1 で固定する（`tech.md` の Testing）。範囲だけの描き直しの一致（Requirement 8.4）はバイト単位で固定する。
4. The areka shall 正規の名の 64 綴りと別名の 59 綴り（`blend-*` 53・今の重ね方の語 6）がそれぞれ期待の規則と組へ解け、`blend-dither-fast`・光る 2 種の 4 綴り・規則に当たらない `blend-*`／`d2d-*` が描けない語になることを、テストで固定する。
5. The areka shall 入れ子の面をこの仕様の語で指したときの画素（Requirement 6.3）と、最初の element がこの仕様の語のときの画素（Requirement 6.4）を、テストで固定する。
6. When 今のテストがブレンドの語を「描けない語の例」として使っているとき（emo-compose の `method.rs`・`draw_plan.rs`・`draw_plan_tests.rs`・`log_firing_tests.rs`・`plan_issues_tests.rs` の該当テスト・emo-present の `shell_target_element_base_tests.rs` の `blend-multiply` の行の `warn!` の期待・seriko の `table.rs` の期待 1 か所。一覧は `research.md` §2.7）, the areka shall その例を、この仕様の後も描けない語（光る 2 種・`auto`・未知の語）に替えてテストの確かめる中身を保つか、描く答えの期待に直す。
7. The areka shall 描ける語の行で「描けない描画メソッド」の記録が 0 件になり、光る 2 種と未知の語の行で 1 行 1 件のまま出ること（Requirement 5.1・7.1・7.2）を、テストで固定する。

### Requirement 10: 台帳・文書・実機の確かめ

**Objective:** 開発者として、どの語が描けるか、どの D2D の合成で描くかが台帳と文書に正しく載り、実機で確かめられていてほしい。それにより、網羅の報告と実際の働きが食い違わないため。

#### Acceptance Criteria

1. The areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `blend-*` の 55 行と旧い別名 2 行を、この仕様の後の働き（今の描く道＝計画 → 描画の木の節 → GPU）と、その語が写る正規の名に合わせて書き直し、外れた CPU の転写（`plan::flatten_surface`・`blit::execute`・「`overlay` だけを実装済み」ほか）の名指しを残さない。光る 2 種の 4 行は Requirement 5.3 のとおりに書く。今の重ね方の語の行には、写る正規の名を足す。
2. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に、正典が式を書かない所と黙っている所の areka の決め（見え方は D2D の定義に従う・正規の名 `d2d-*` は areka の語で SSP は知らない・`-fast` は D2D のブレンドを `SOURCE_ATOP` で閉じる組・`blend-dither`＝`d2d-dissolve`・`replace`＝`d2d-bounded-source-copy`・ukadoc に無い D2D の重ね方の範囲の外への効き方・光る 2 種を描かない・入れ子の面と最初の element の扱い・ブレンドを描く口を持たない Windows の扱い）を行として足す。
3. The areka shall 合成の規則の一覧と語の表の説明（「19 種」「描けるのは `overlay` だけ」「下流の `blit` 実行器」など、今の働きと合わない記述）を、この仕様の後の働きと正規の名に合わせる。
4. When この仕様の語を書いたシェルを実機の areka で表示したとき, the areka shall 画面に出る絵と `dump_surface` の画素を、決定論のテストの見本と同じ見え方にし、読み込みのときの描ける語についての「描けない描画メソッド」の `warn!` を 0 件にする（確かめに使うシェルは議題 7）。

## 討議で決めたこと

- **D2D の合成の規則は全部載せる・D2D に無い ukadoc 独自の合成は別の spec**（開発者の原則）。光る 2 種は描かない。
- **自前の効果は今回は作らない・後で足せる余地を残す**（開発者の原則・Requirement 5.4）。
- **正規の名は `d2d-<D2D の列挙値の名>`・ukadoc の語は別名**（開発者の原則・Introduction の変換の規則）。
- **`blend-dither` は `d2d-dissolve`（D2D の `DISSOLVE`）**（開発者が承認）: Photoshop の Dissolve の日本語の名が「ディザ合成」で、ukadoc の他の語も Photoshop の名に揃っている。D2D の文書は `DISSOLVE` を「今の画素の場面の座標 XY を種にした決定論の擬似乱数 rand(XY)・[0,1] に偏り無く散る」で定める（式は文書では図）。座標の取り方（入れ子・拡大・範囲だけの描き直しで模様がずれないか）は設計の研究の項目（`research.md` §8 の R1）。

## 議題（要件の討議で決める）

番号は本文の「議題 n」。各項に推奨を書く。

1. **`-fast` の語を対象に入れ、正規の名を `d2d-<ブレンド>-source-atop` にするか**: `-fast` は D2D の 1 つの規則ではないが、D2D のブレンドと D2D の `SOURCE_ATOP` の 2 つの規則の組で、自前の効果なしに描ける（`research.md` §4.3 の F2）。推奨＝入れる。名は 2 つの列挙値の名を並べた `d2d-multiply-source-atop`（`overlay-fast` が `d2d-source-atop` になるのと同じ読み）。入れないなら `-fast` の 25 と旧い別名 2 は ukadoc 独自の合成として別の spec へ回す。
2. **今の重ね方の語を D2D の重ね方の別名にするか**: 推奨＝する（`overlay`→`d2d-source-over`・`overlay-fast`/`overlayfast`→`d2d-source-atop`・`interpolate`→`d2d-destination-over`・`reduce`→`d2d-destination-in`・`replace`→`d2d-bounded-source-copy`）。今の描き方がちょうどその D2D の規則なので、画素は変わらない（Requirement 2.3）。`asis`・`base` は 1 つの規則に当たらないので ukadoc の語のまま。しないなら正規の名はブレンドだけになり、`d2d-source-over` と `overlay` が別の語として並ぶ。
3. **ukadoc に別名の無い D2D の重ね方の、新規レイヤの範囲の外への効き方**: `d2d-source-in` などは、D2D では絵の外の所のベースも消す（範囲の外に効く）。ukadoc の一般の決まりは「範囲の外は何も合成しない」。推奨＝D2D の定義のまま（範囲の外にも効く）。正規の名は D2D の規則そのものだから。`reduce`（`d2d-destination-in`）は正典も範囲の外を透明として扱うので、今と同じ。他の形＝範囲の外で切る（D2D の規則と答えが変わる）。
4. **最初の element の決まりを正規の名にも当てるか**: D2D の定義では、空のベースへ `d2d-source-atop` を重ねると何も載らない。ukadoc の決まりでは、最初の element はほとんど `base` と同義で、`overlay-fast` も描く。推奨＝当てる（別名と正規の名で答えを分けない・Requirement 6.4）。他の形＝正規の名は D2D のまま（`overlay-fast` と `d2d-source-atop` で最初の element の答えが変わる）。
5. **正規の名を `surfaces.txt` に書けるようにするか**: 推奨＝書ける（element定義のために読み手の語の表 `element_method_words.rs` に 64 綴りを足す。同じウェーブで他の仕様が持つのは `decode.rs`・`model.rs` で、この表は持ち分の外）。SSP は `d2d-*` を知らないので、書いたシェルは SSP では描かれない（§8 に記す）。他の形＝areka の内側の名（型・記録・台帳・文書）だけにする。
6. **ukadoc 独自の合成の別の spec の起票**: 推奨＝光る 2 種の 4 綴りを描く spec を、別のセッションで `/kiro-discovery` を回して起票し、その PR で `main` へ入れる（この仕様の着地を待たずに台帳と roadmap に載る）。brief には、この仕様が残す自前の効果の余地（Requirement 5.4）・正典の要点・CLIP STUDIO PAINT が式を公開していないこと・SSP で測る候補を書く。他の形＝このブランチで起票し、この仕様の PR で一緒に入れる。
7. **実機の確かめのシェル**: 推奨＝SSP の環境は変えず、ワークツリーの `target\` の下に試験用のシェルを作り、実機の areka で表示して `dump_surface` で確かめる（検体の `.nar` 10 個と試験の資材に `blend-*` は 0 件＝`research.md` §2.8・見え方の定義は D2D なので決めに SSP の測りは要らない）。他の形＝SSP にも同じシェルを置いて見比べ、差を §8 に記す（SSP の reload が要る）。
8. **ukadoc の逐語の引き直し**: ukadoc の文書 MCP は、接続の一覧では「つながっている」と出るのに、どの道具（検索・カテゴリの一覧）も「サーバーが応答しない」で返る（2026-11-28・下請けと合わせて 10 回ほど）。Web の移転先は 404、古い英訳には `blend-*` の項が無い。網羅台帳の目録（`catalog.toml`）で 57 の見出しと版の番号だけを確かめた。推奨＝brief の要約のまま進め、設計の段の初めに MCP で引き直し、違う所があれば要件を直す。

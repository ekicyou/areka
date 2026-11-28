# Requirements Document

## Project Description (Input)

- **困っている人**: ゴーストの作者と利用者。`blend-*`（加算・乗算・スクリーン・覆い焼きなど、画像編集ソフトのレイヤーの合成にあたる描画メソッド）で書いた element定義・pattern定義・着せ替えが描かれず、その部品やコマや着せ替えが消える。開発者にとっては、ブレンドの種類の一覧が正典より少ない（areka は 19 種・ukadoc は 28 種）。
- **今の状態**: `draw-methods-canon`（2026-11-28 着地）で、シェルの合成は GPU（D2D）の描画の木へ移った。描く道は「面ごとの描く計画（語 → 重ね方の写し 1 か所）→ 描画の木の節（重ね方 → D2D の写し 1 か所）→ wintf が GPU で描く」の 3 段である。読み手は `blend-*` の語（新書式 55・旧い別名 2）を落とさずに運び、合成は「描けない語」として計画に入れず、読み込みの入口が 1 行 1 件の `warn!` を出す。wintf の描く中身にはブレンド（26 種）の口が既にあるが、計画の重ね方には重ね方の 5 つしか無く、ブレンドの腕が無い。ブレンドの種類の一覧は 19 種のままで、足りない 9 種（`add-glow`・`color-dodge-glow`・`dither`・`linear-burn`・`linear-light`・`pin-light`・`soft-light`・`subtract`・`vivid-light`）とその `-fast` 付きは種類として解けない。
- **変えたいこと**: ukadoc が書く `blend-*` の 28 種と、`-fast` 付きの 27、旧い別名 2 つ（`overlaymultiply`・`overlayscreen`）を、element定義・pattern定義・着せ替えで GPU で描く。正典に無い組（`blend-dither-fast`）は読まない。語ごとの画素を決定論のテストで固定し、網羅台帳の 57 行と `doc/COMPAT_ARCHITECTURE.md` §8 を今の働きに合わせ、実機で確かめる。

（出どころ: `.kiro/specs/draw-methods-blend/brief.md`。最新の測りは同 brief の「2026-11-28 棚卸㊺の再測定」と「申し送り（draw-methods-canon より）」の節。）

## Introduction

本仕様は、シェルの `surfaces.txt` の描画メソッドのうち、`blend-*` の語（新書式・`-fast` 付き・旧い別名）を描けるようにする。重ね方の語（`overlay`・`overlay-fast`・`interpolate`・`replace`・`asis`・`reduce`）と pattern定義の `base` は完了 `draw-methods-canon` が描き、この仕様の後も同じ見え方を保つ。

正典は ukadoc の `descript_shell_surfaces` の描画メソッドと `blend-*` の語ごとの項である（ukadoc の文書 MCP で `blend-` を引いた 57 件・brief の要約による。要件の作成の時点で ukadoc の MCP が応答しなかったため、逐語の引き直しは討議の前に行う＝議題 9）。要点（要約）:

- **種類は 28**: `blend-add`・`blend-multiply`・`blend-screen`・`blend-overlay`（SSP 2.8.36）／`blend-color`・`blend-color-dodge`・`blend-hard-light`・`blend-hue`・`blend-luminosity`・`blend-saturation`・`blend-soft-light`（2.8.39）／`blend-color-burn`・`blend-darken`・`blend-darker-color`・`blend-difference`・`blend-divide`・`blend-exclusion`・`blend-hard-mix`・`blend-lighten`・`blend-lighter-color`・`blend-linear-burn`・`blend-linear-light`・`blend-pin-light`・`blend-subtract`・`blend-vivid-light`（2.8.40）／`blend-dither`（2.8.44）／`blend-add-glow`・`blend-color-dodge-glow`（2.8.46）。
- **`-fast` 付きは 27**: `blend-dither` にだけ `-fast` が無い（見出し `blend-dither-fast` は ukadoc に無い）。`-fast` 付きは「ベースのレイヤの不透明度に応じて重ねる」。振る舞いは `overlay-fast` と同じで外形は変わらず、上書きの代わりにその種類の合成を行う。名前の「fast」は歴史の都合で、速いわけではない。
- **旧い別名は 2**: `overlaymultiply`＝`blend-multiply-fast`、`overlayscreen`＝`blend-screen-fast`。
- 各語の説明は「新しいレイヤを○○合成で重ねる。画像編集ソフト（Photoshop など）の○○のレイヤーの合成にあたる」の形で、**式は載っていない**。光る 2 種（`blend-add-glow`・`blend-color-dodge-glow`）は CLIP STUDIO PAINT の合成にあたると書く。`blend-dither` は「ディザ合成で重ねる」とだけ書き、あたる編集ソフトの名も無い。
- どの語も、着せ替え・element定義でも使える。シェルの descript.txt に `seriko.use_self_alpha,full` を置くことを勧めている。
- 描画メソッド全般の決まり（ベースレイヤと新規レイヤ・新規レイヤの範囲の外は何も合成しない・最初の element ではほとんどの語が `base` と同義）は、完了 `draw-methods-canon` の要件の Introduction の要約のとおり。

受益者はゴーストの作者と利用者であり、この仕様での「目に見える成果」は次のとおり。

- `blend-*` の 28 種・`-fast` 付き 27・旧い別名 2 つで書いた部品・コマ・着せ替えが描かれる。
- それらの行について、読み込みのときの「描けない描画メソッド」の記録が出なくなる。
- 窓が透けて見える所のクリックの透過と、触った所の当たり判定の名前が、ブレンドの後の見え方に従う。
- 今描けているシェル（重ね方の語と `base` だけのシェル）の見え方は変わらない。

本文の語: 「ベースレイヤ」「新規レイヤ」「新規レイヤの範囲」は正典の語。「合成の答え」はサーフェスを組んだ結果の絵（画面に出る絵）。「ブレンドの語」は `blend-*` の新書式 55 の綴りと旧い別名 2 つ。「種類」は 28 のブレンドの種類（`add`〜`vivid-light`）。「`-fast` でない語」「`-fast` の語」は、ブレンドの語を `-fast` の有無で分けたもの（旧い別名は `-fast` の語）。「D2D に無い 3 種」は `dither`・`add-glow`・`color-dodge-glow`（`-fast` 付きを含む）。「仮定 n」は末尾の「仮定と議題」の節の番号。

## Boundary Context

- **In scope**:
  - ブレンドの種類の一覧を 28 種にし、ブレンドの語の 57 の綴りを種類と `-fast` の有無へ解くこと。正典に無い組（`blend-dither-fast`）を読まないこと。
  - ブレンドの語を「描ける語」にし、element定義・通常のアニメーションの pattern定義・着せ替えの pattern定義・入れ子の面を指す語で、GPU で描くこと。
  - `-fast` の語の「ベースの不透明度に応じて重ね、外形を変えない」形と、D2D に無い 3 種の描き方（どちらも wintf に描く口が足りなければ、その口を wintf に足すことを含む・仮定 5・6）。
  - 種類ごとの見え方の決め（正典が式を書かないので、採る式の出どころ）と、正典が黙っている所の決めを §8 に記すこと。
  - 決定論のテスト（語ごとの画素）・ブレンドの語を「描けない語の例」として使っている今のテストの書き直し・網羅台帳の 57 行・§8・語の表の説明の直し・実機の確かめ。
- **Out of scope**:
  - 読み手（`crates/areka-parsers/`）が描画メソッドの語を運ぶこと・「描けるか」の 1 か所の門の形・重ね方の語・pattern定義の `base`（完了 `draw-methods-canon`）。読み手の語の表は今のまま使う（`blend-dither-fast` は既に含まない）。
  - `move` とアニメーションを呼ぶ語（`seriko-pattern-calls`）・`auto`（`element-clipping-option` の後の別件）・element定義のオプションの働き（`element-clipping-option`）。
  - α の宣言の読み方（完了 `self-alpha-declaration`）。正典は `blend-*` に `seriko.use_self_alpha,full` を勧めるが、areka は宣言の読み方を変えない。
  - 外形の求め方（`extent-element-offset`）・合成の精度（f16＝`compose-f16-precision`）・表示の段（窓・スワップチェーン）。
- **Adjacent expectations**:
  - 上流（どれも完了・決めはそのまま引き継ぐ）: `draw-methods-canon`（語を運ぶ読み手・「描けるか」の 1 か所・描く計画と描画の木の節・まとめの節・画面と同じ合成の答えを読むクリックの透過と当たり判定の名前と `dump_surface`・WARP の画素の檻）・`wintf-d2d-composite-rules`（節ごとの重ね方とブレンド 26 種の口・描画面ごとの入れ物・読み戻し）・`self-alpha-declaration`。
  - 下流: `animated-image-import`（`method.rs`・seriko の `table.rs` を後で触る）・`compose-f16-precision`（この仕様の後）。
  - 同じウェーブ（C29）の約束: 新しい WARP の画素のテストのファイルは emo-present の `draw_nodes.rs` から宣言し、emo-present の `shell_target.rs` に触らない（`mount.rs` は `balloon-text-visual-tree` の持ち分なので触らない）。読み手（`crates/areka-parsers/`）に触らない。`log_firing_tests.rs` は直すが、`extent-element-offset` の記録のテストは別のファイル。seriko の `table.rs` はテストの期待 1 か所だけ。§8 と網羅台帳は別々の行だけ（許す重なり）。wintf に口を足すときは wintf の中で閉じる（C29 で wintf の描く中身を直すのはこの仕様だけ・`balloon-text-visual-tree` は wintf を使うだけで `visual/draw/`・`draw_content.rs` に触らない。口を足すと `MixMode` を見る所＝`draw/` の各ファイル・`promotion_shape.rs`・`world_visual.rs` まで届きうる）。

## Requirements

### Requirement 1: ブレンドの語の表

**Objective:** ゴーストの作者として、ukadoc に載っているブレンドの語なら、どの綴りで書いても areka が種類を読み違えずに受け取ってほしい。それにより、SSP 向けに書いたシェルの語が一つも落ちないため。

#### Acceptance Criteria

1. The areka shall ブレンドの種類として ukadoc の 28 種（`add`・`add-glow`・`color`・`color-burn`・`color-dodge`・`color-dodge-glow`・`darken`・`darker-color`・`difference`・`dither`・`divide`・`exclusion`・`hard-light`・`hard-mix`・`hue`・`lighten`・`lighter-color`・`linear-burn`・`linear-light`・`luminosity`・`multiply`・`overlay`・`pin-light`・`saturation`・`screen`・`soft-light`・`subtract`・`vivid-light`）をちょうど持ち、それより多くも少なくも持たない。
2. When 描画メソッドの語が `blend-<種類>` または `blend-<種類>-fast`（`dither` を除く 27 種）であるとき, the areka shall その語を、書かれた種類と `-fast` の有無のとおりに解く。
3. When 描画メソッドの語が `overlaymultiply` または `overlayscreen` であるとき, the areka shall それぞれ `blend-multiply-fast`・`blend-screen-fast` と同じに解き、同じに描く。
4. If 描画メソッドの語が `blend-dither-fast`（区切りを変えた綴りを含む）であるとき, the areka shall その語を未知の語として扱い、ブレンドとして描かない（正典に無い組を読まない）。
5. If `blend` で始まるが種類が 28 種のどれでもない語が書かれているとき, the areka shall その語を未知の語として扱い、ほかの種類として描かない。
6. The areka shall 語の比べ方を完了 `draw-methods-canon` の決めのまま保つ（element定義は書かれた綴りの完全一致・pattern定義は今の正規化の規則）。

### Requirement 2: `-fast` でない語の見え方

**Objective:** ゴーストの作者として、`blend-multiply` などで書いた部品が、画像編集ソフトの同じ名前のレイヤーの合成と同じに見えてほしい。それにより、編集ソフトで作った見た目を ukadoc の語で書けば areka でも同じに出るため。

#### Acceptance Criteria

1. When `-fast` でない語（D2D に無い 3 種を除く 25 種）で、ベースレイヤと新規レイヤがどちらも不透明な所を合成するとき, the areka shall その所の色を、その種類の合成の式（仮定 2 で決めた出どころの式）でベースレイヤの色と新規レイヤの色から求める（例: `blend-multiply` でベースレイヤの赤 200・新規レイヤの赤 100 の所は、赤 200×100÷255 ≈ 78）。
2. When `-fast` でない語で、ベースレイヤが全透明な所に新規レイヤが来たとき, the areka shall その所に新規レイヤを `overlay` と同じに載せる（仮定 3）。
3. When `-fast` でない語で、新規レイヤが全透明な所、または新規レイヤの範囲の外を合成するとき, the areka shall ベースレイヤをそのまま残す。
4. When `-fast` でない語で、ベースレイヤか新規レイヤが半透明な所を合成するとき, the areka shall 種類の合成の色と、重ならない側の色を、それぞれの不透明度に応じて混ぜ、合成の後の不透明度を `overlay` と同じ（新規レイヤの不透明度＋ベースレイヤの不透明度×（1−新規レイヤの不透明度）・ベースレイヤ 40%・新規レイヤ 50% の所は 70%）にする（仮定 3）。
5. The areka shall `-fast` でない語で合成した部品の外形と不透明度の広がりを、同じ絵を `overlay` で合成したときと同じにする（仮定 3）。
6. The areka shall 種類ごとの見え方を、element定義・通常のアニメーションの pattern定義・着せ替えの pattern定義のどれでも同じ規則で決める（違うのはベースレイヤが何かだけ・Requirement 5）。

### Requirement 3: `-fast` の語の見え方

**Objective:** ゴーストの作者として、`blend-*-fast` と旧い別名で書いた部品が、ベースの絵の形からはみ出さずに合成されてほしい。それにより、影や光を土台の形の中だけに乗せられるため。

#### Acceptance Criteria

1. When `-fast` の語でベースレイヤが不透明な所を合成するとき, the areka shall その所を、同じ種類の `-fast` でない語で不透明なベースレイヤに合成したときと同じ色にする。
2. When `-fast` の語でベースレイヤが全透明な所を合成するとき, the areka shall その所に何も合成せず、全透明のまま残す。
3. When `-fast` の語でベースレイヤが半透明な所を合成するとき, the areka shall ベースレイヤの不透明度が高いほど種類の合成を濃く効かせる。
4. The areka shall `-fast` の語で合成した後の不透明度を、どの所でもベースレイヤの不透明度のままにする（外形を変えない・正典「`overlay-fast` と同じ」）。
5. When `-fast` の語で新規レイヤが半透明な所、全透明な所、または新規レイヤの範囲の外を合成するとき, the areka shall 新規レイヤの不透明度が低いほど合成を薄く効かせ、全透明な所と範囲の外ではベースレイヤをそのまま残す。

### Requirement 4: D2D に無い 3 種

**Objective:** ゴーストの作者として、`blend-dither`・`blend-add-glow`・`blend-color-dodge-glow`（と `-fast` 付き）で書いた部品も描かれてほしい。それにより、新しい SSP の語を使ったシェルの部品も消えないため。

#### Acceptance Criteria

1. The areka shall D2D に無い 3 種も、ほかの種類と同じく GPU で描く（CPU で合成しない・仮定 4・6）。
2. When 語が `blend-add-glow`・`blend-color-dodge-glow` またはその `-fast` 付きであるとき, the areka shall 正典が「あたる」と書く CLIP STUDIO PAINT の合成（加算（発光）・覆い焼き（発光））の見え方で描き、採った式とその出どころを §8 に記す（仮定 4）。
3. When 語が `blend-dither` であるとき, the areka shall 正典の「ディザ合成で重ねる」を、areka が決めて §8 に記した規則で描き、同じ入力からは毎回同じ画素を出す（フレームごとに画素が揺れない・仮定 4）。
4. Where 要件の討議で D2D に無い 3 種のどれかを描かないと決めたとき, the areka shall その語を描けない語として今の記録（読み込み 1 回につき 1 行 1 件の `warn!`）を保ち、網羅台帳のその行を未対応と書く（仮定 4 の代案）。
5. The areka shall D2D に無い 3 種の `-fast` 付きを、Requirement 3 の `-fast` の形（ベースの不透明度に応じて重ね、外形を変えない）で描く。

### Requirement 5: どこで描くかとベースレイヤ

**Objective:** ゴーストの作者として、ブレンドの語を element定義・アニメーションのコマ・着せ替え・入れ子の面のどこに書いても同じ決まりで描かれてほしい。それにより、どこに書いたかで見え方が変わらないため。

#### Acceptance Criteria

1. When element定義の画像の行がブレンドの語で書かれているとき, the areka shall その element を、番号の順に直前までの合成の答えをベースレイヤにしてブレンドで合成する（完了 `draw-methods-canon` の Requirement 3.1 の決まり）。
2. When 通常のアニメーションのコマ、または着せ替えの pattern がブレンドの語で書かれているとき, the areka shall そのコマまたは pattern を、完了 `draw-methods-canon` の Requirement 3.2・3.3 のベースレイヤの決まりのままブレンドで合成する。
3. When ブレンドの語が入れ子の面（別のサーフェスの合成の答え）を指しているとき, the areka shall 入れ子の面の合成の答えを 1 枚の絵として、その絵をブレンドで合成する（今の「語で外さず中身を普通に重ねる」扱いから替える・正典「element合成の結果が一枚の画像のように扱われる」と完了 `draw-methods-canon` の Requirement 2.7 の形に揃える）。
4. When 最初の element（ベースレイヤが空）がブレンドの語であるとき, the areka shall 新規レイヤを色と不透明度のままベースレイヤへ写す（`-fast` の語も描く・正典の「ほとんどのものが `base` と同義」と、完了 `draw-methods-canon` が SSP の測りで `overlay-fast` を最初の element で描くと決めた Requirement 3.4 に揃える。正典は `-fast` の語を「`overlay-fast` と同じ」と書く）。
5. The areka shall ブレンドの語で合成した部品について、ベースレイヤの外にはみ出す新規レイヤの扱いと、サーフェスの外形の求め方を今のまま変えない（外形は `extent-element-offset` の持ち分）。
6. The areka shall 重ね方の語と `base` だけで書いたシェルの合成の答えを、この仕様の前と同じ画素に保つ。

### Requirement 6: 記録

**Objective:** ゴーストの作者として、描けるようになったブレンドの語では警告が出ず、描かない語を書いたときだけ一度分かってほしい。それにより、記録を読んで直すべき所だけが目に入るため。

#### Acceptance Criteria

1. When この仕様で描けるようになったブレンドの語の element定義の行または pattern定義を読み込むとき, the areka shall その行について「描けない描画メソッド」の記録を出さない。
2. When `blend-dither-fast` や種類の無い `blend-*` など、未知の語の行を読み込むとき, the areka shall 今と同じく読み込み 1 回につき 1 行 1 件、どのサーフェス・どの行・どの語かが分かる `warn!` を出し、その部品またはコマを描かず、読み込みを失敗にしない。
3. The areka shall 「描けるか」の答えを、ブレンドの語についても語ごとの 1 か所から出し、読み込みの記録・合成・当たり判定・外形の求め方のどれも同じ答えを使う（完了 `draw-methods-canon` の Requirement 6.1）。
4. If 動いている Windows がブレンドを描く口を持たないとき（今の wintf の `BlendImage` なら Windows 10 1903 より前）, the areka shall ブレンドの部品を `-fast` でない語は `overlay`、`-fast` の語は `overlay-fast` と同じに描き、`error!` を 1 度だけ残し、panic にしない（今の wintf の扱いを `-fast` の語へ広げる・仮定 6）。
5. While 同じシェルを表示しているあいだ, the areka shall 合成のたびや `always` のアニメーションの周ごとに、ブレンドについての `warn!` 以上の記録を出し直さない。

### Requirement 7: 画面と同じ答えを読む働きと描き直し

**Objective:** 利用者として、ブレンドで描いた所でも、見えている絵とクリックの通り方・触った所の名前・書き出した画像が食い違わないでほしい。それにより、透けて見える所で下の窓が押せ、MCP で見る絵が画面と同じになるため。

#### Acceptance Criteria

1. When マウスがブレンドの語で合成した所の上にあるとき, the areka shall その点で画面に出ている合成の答えの不透明度が 0.5 未満ならクリックを下の窓へ通し、0.5 以上なら窓で受ける（`-fast` の語でベースの外形に切り抜かれた所を含む・完了 `draw-methods-canon` の Requirement 7.1）。
2. When 当たり判定の名前を求めるとき, the areka shall クリックの透過と同じ合成の答えで「不透明度 0.5 未満の点は当たり無し」を確かめ、2 つの判定がブレンドの所でも同じ点で食い違わないようにする。
3. When MCP の `dump_surface` または窓を出さない書き出し（`--offline-dump`）でブレンドの語を含むサーフェスを書き出すとき, the areka shall 画面に出る合成と同じ描き方で描いた画素を返し、今の応答の形を変えない。
4. When ブレンドの語を含むサーフェスの一部だけが変わったとき, the areka shall 範囲だけを描き直した答えを、サーフェス全体を描き直した答えとバイト単位で一致させる。
5. The areka shall ブレンドの語を含むサーフェスでも、フレームを 1 つ遅らせる形を取らず、合成の答えを重ね方の語と同じフレームで画面に出す。

### Requirement 8: 決定論のテスト

**Objective:** 開発者として、ブレンドの語ごとの画素がテストで固定されていてほしい。それにより、後の合成の変更（f16 の精度・element ごとの行列の変換など）でブレンドの見え方が黙って変わらないため。

#### Acceptance Criteria

1. The areka shall 28 種のそれぞれと、`-fast` の 27 のそれぞれについて、ベースレイヤが不透明・半透明・全透明の所、新規レイヤが半透明・全透明の所、新規レイヤの範囲の外の所の画素を、決定論のテストで固定する。
2. The areka shall 合成の答えの画素のテストを、CPU の描き手（WARP）で、色の各成分の許容差 1 で固定する（`tech.md` の Testing）。範囲だけの描き直しの一致（Requirement 7.4）はバイト単位で固定する。
3. The areka shall ブレンドの語の 57 の綴り（新書式 55・旧い別名 2）がそれぞれ期待の種類と `-fast` の有無へ解け、`blend-dither-fast` と種類の無い `blend-*` が未知の語になることを、テストで固定する。
4. The areka shall 入れ子の面をブレンドの語で指したときの画素（Requirement 5.3）と、最初の element がブレンドの語のときの画素（Requirement 5.4）を、テストで固定する。
5. When 今のテストがブレンドの語を「描けない語の例」として使っているとき（emo-compose の `method.rs`・`draw_plan.rs`・`draw_plan_tests.rs`・`log_firing_tests.rs`・`plan_issues_tests.rs` の該当テスト・emo-present の `shell_target_element_base_tests.rs` の `blend-multiply` の行の `warn!` の期待・seriko の `table.rs` の期待 1 か所。一覧は `research.md` §2.7）, the areka shall その例を、この仕様の後も描けない語（`auto`・未知の語）に替えてテストの確かめる中身を保つか、ブレンドを描く答えの期待に直す。
6. The areka shall ブレンドの語の行で「描けない描画メソッド」の記録が 0 件になり、未知の語の行で 1 行 1 件のまま出ること（Requirement 6.1・6.2）を、テストで固定する。

### Requirement 9: 台帳・文書・実機の確かめ

**Objective:** 開発者として、どのブレンドの語が描けるかが台帳と文書に正しく載り、実機で確かめられていてほしい。それにより、網羅の報告と実際の働きが食い違わないため。

#### Acceptance Criteria

1. The areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `blend-*` の 55 行と旧い別名 2 行を、この仕様の後の働き（今の描く道＝計画 → 描画の木の節 → GPU）に合わせて書き直し、外れた CPU の転写（`plan::flatten_surface`・`blit::execute`・「`overlay` だけを実装済み」ほか）の名指しを残さない。描かないと決めた語が残れば、その行を未対応と書く。
2. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に、正典が式を書かない所と黙っている所の areka の決め（採った式の出どころ・`-fast` でない語の透明なベースレイヤの扱い・D2D に無い 3 種の描き方・入れ子の面と最初の element の扱い・ブレンドの描き方を持たない Windows の扱い）を行として足す。
3. The areka shall ブレンドの種類の一覧と語の表の説明（「19 種」「描けるのは `overlay` だけ」「下流の `blit` 実行器」など、今の働きと合わない記述）を、この仕様の後の働きに合わせる。
4. When ブレンドの語を書いたシェルを実機の areka で表示したとき, the areka shall 画面に出る絵と `dump_surface` の画素を、決定論のテストの見本と同じ見え方にし、読み込みのときのブレンドの語についての「描けない描画メソッド」の `warn!` を 0 件にする（確かめに使うシェルは仮定 10）。

## 仮定と議題（要件の討議で決める）

番号は本文の「仮定 n」。各項に、下書きで採った形（仮定）と、討議で決めること（議題）を書く。

1. **語の表の範囲**: 仮定＝種類 28・`-fast` 27・旧い別名 2 の 57 綴りをちょうど読み、`blend-dither-fast` は element定義でも pattern定義でも未知の語にする（Requirement 1.4）。読み手の語の表は既に `blend-dither-fast` を含まないので、pattern定義の正規化の側（`blenddither` ＋ `fast`）でだけ弾く形が要る（`research.md` §4.5）。**確定**（brief の Desired Outcome どおり・議題にしない）。
2. **式の出どころ（brief の議題 2）**: 仮定＝D2D に当たる 25 種は、Direct2D のブレンドの効果の定義（`D2D1_BLEND_MODE`・Photoshop 相当の式）を採り、§8 に「種類ごとの式は D2D の定義に従う」と記す（`blend-add`＝Linear Dodge・`blend-subtract`＝Subtract・`blend-divide`＝Division ほか）。整数の丸めは GPU の描き方に任せ、テストは WARP の ±1 で固める（CPU の整数の道は 2026-10-15 に退いた）。議題＝この出どころでよいか。D2D の定義と SSP の画素が目に見えて違う種類があるかを、議題の前に SSP の MCP で測るか。
3. **`-fast` でない語で、ベースレイヤが透明・半透明な所（brief の議題 3）**: 仮定＝正典が黙っているので、D2D のブレンドの効果（W3C の合成と同じ形）のまま、ベースが全透明な所は新規レイヤを `overlay` と同じに載せ、合成の後の不透明度と外形は `overlay` と同じにする（Requirement 2.2・2.4・2.5）。議題＝この形でよいか。SSP の振り分けが違えば（たとえばベースの透明な所に何も載らない）、SSP の MCP で測ったうえで正典の沈黙として §8 にどちらを採ったか記す。
4. **D2D に無い 3 種（brief の議題 1・4）**: 仮定＝3 種とも描く（Requirement 4）。描き方は GPU の自前の効果（画素の式を持つ D2D のカスタムの効果）。
   - `blend-add-glow`・`blend-color-dodge-glow`: CLIP STUDIO PAINT の「加算（発光）」「覆い焼き（発光）」にあたる式を採る。発光の 2 種が普通の加算・覆い焼きとどこで違うか（新規レイヤの半透明な所の効き方と見込む）は正典に無く、CLIP STUDIO PAINT の公開の説明か SSP の測りで決める。
   - `blend-dither`: 正典は「ディザ合成」とだけ書く。仮定＝新規レイヤの不透明度を、画素の位置で決まる固定の模様の閾値で「全く載せない／不透明に載せる」の 2 つに分けてから `overlay` で重ねる（同じ入力から毎回同じ画素・フレームごとに揺れない）。候補は ⑴ 位置で決まる固定の模様（組織的ディザ）、⑵ D2D の `DISSOLVE`（決定論かを確かめる）、⑶ SSP の MCP で測った振る舞いに合わせる。
   - 代案＝3 種のどれかを描かず、描けない語の記録を保って台帳に未対応と書く（Requirement 4.4）。
   - 議題＝描くか、描くならそれぞれの式（と出どころ）。自前の効果を作るなら設計の段は Fable（wintf に前例が無い・brief の「要件定義のモデル」）。
5. **`-fast` の形（brief の「見つけた穴」）**: 仮定＝`-fast` の語は「ブレンドの答えをベースの不透明度で切り抜く」形で GPU で描く（Requirement 3）。今の wintf の描く中身のブレンドはふつうのブレンドだけで、ベースの α を保つ口が無い見込みなので、要れば wintf の `draw_content.rs`・`draw/emit.rs` に口を足す（範囲に含める・Boundary Context）。議題＝wintf に口を足すことでよいか（ウェーブの約束では C29 でここを触るのはこの仕様だけ）。どの組み合わせで描くかは設計の段。
6. **wintf を触る範囲と、ブレンドの描き方を持たない Windows**: 仮定＝自前の効果（仮定 4）と `-fast` の口（仮定 5）は wintf に置く。ブレンドの描き方を持たない Windows（1903 より前）では、今の wintf の扱い（`SOURCE_OVER` で描き `error!` を 1 度）を保ち、`-fast` の語だけは外形を保つため `overlay-fast` と同じに描く（Requirement 6.4）。議題＝`-fast` の語の落とし先を `overlay-fast` にすることでよいか（今の wintf は `-fast` を知らないので、変えないなら `overlay` と同じに描かれ外形がはみ出す）。
7. **入れ子の面を指すブレンドの語**: 仮定＝入れ子の面の合成の答えを 1 枚の絵としてブレンドで重ねる（Requirement 5.3）。今は描けない語で指された入れ子の面を語で外さず普通に重ねている（`plan_mix.rs` の `NestWord::of`）。**確定**（正典「一枚の画像のように扱われる」と完了 `draw-methods-canon` の Requirement 2.7 の形に揃える・議題にしない。今の道では `mix_of` がブレンドを返せば入れ子はまとめの節になる＝`research.md` §4.7）。
8. **最初の element がブレンドの語のとき**: 仮定＝`-fast` の語も含めて新規レイヤを色と不透明度のまま写す（Requirement 5.4）。完了 `draw-methods-canon` が `overlay-fast` を最初の element で描くと決めた形（同 Requirement 3.4・SSP の測り `research.md` §10.1）に揃える。**確定**（正典は `-fast` の語を「`overlay-fast` と同じ」と書き、その `overlay-fast` は完了 `draw-methods-canon` が SSP の測りで最初の element で描くと決めた＝同じ扱いに揃える・議題にしない）。
9. **ukadoc の逐語の引き直し**: 要件の作成の時点で ukadoc の文書 MCP が応答せず、ukadoc の Web の頁も移転先が 404 だった。本文の正典の要点は brief の要約（ukadoc の文書 MCP で 57 件を引いたもの）に拠る。議題＝討議の前に ukadoc の MCP で `blend-*`・`-fast`・旧い別名・`blend-dither` の項を逐語で引き直し、要約と違う点があれば要件を直す（特に `-fast` の項の「外形は変わらず」の文と、`blend-*` が pattern定義（通常のアニメーション）でも使えると書いてあるか）。
10. **実機の確かめに使うシェル**: 仮定＝検体（`vendors/sample_ghost/` の 7 体）に `blend-*` を書いたシェルがあればそれを使い、無ければ試験用のシェルをワークツリーの `target\` の下に作って areka で表示し、`dump_surface` で確かめる（Requirement 9.4）。議題＝検体に `blend-*` を使うシェルがあるか（設計の段で検体を調べる）、無いときに試験用のシェルで足りるか。SSP と見比べるか（見比べるなら SSP の MCP で同じシェルを撮る）。
11. **規模**: 仮定＝分けない（brief の「分割の案: 無し（18 まで）」）。9〜13 タスク、D2D に無い 3 種を自前の効果で描くなら 14〜18。**確定**（議題にしない）。

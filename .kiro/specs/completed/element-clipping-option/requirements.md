# Requirements Document

## Project Description (Input)

- **困っている人**: シェルの作者と、そのシェルを使う利用者。element定義の末尾にオプション `--clipping,左,上,右,下` を書いても、areka はそれを読まず、画像の全体を描く。1 枚の大きな画像から部品を切り抜いて並べるシェルは、切り抜かれずに全体が重なって出る。
- **今の状態**: 読み手は座標の後ろの欄を `,` でつないだ原文の文字列としてオプションを運ぶが、どこも意味を読まない（合成の入口で落ちる）。動く絵（APNG・動く WebP）は、element定義に `--clipping` が付いていても動く絵として読まれて動く。正典は「`--clipping` を使うとアニメーション読み込みは無効」と書く（SSP のつくりの説明と読み、areka は切り抜いたまま動かす＝討議の結論の 7）。網羅台帳の `element*` の行は「縮退」で、注記は `--clipping` を読まないずれを記している。
- **変えたいこと**: `--clipping,左,上,右,下` を付けた element定義は、画像のその矩形だけを element定義の X・Y の位置に描く。`--clipping` を付けた element定義が動く絵を指すときは、どのコマも同じ矩形で切り抜いて、動く絵のまま動かす。同じ画像を切り抜き無し・切り抜き違い・`import` で使っても、それぞれが正しく出る。読めない値は黙って捨てずに記録する。

（出どころ: `.kiro/specs/element-clipping-option/brief.md`。最新の測りは同 brief の「2026-12-03 棚卸㊼の再測定」の節で、それより前の節の古い記述〔アトラスの鍵の形・ファイルの重なり・外形を求める場所〕はこの節が上書きする。申し送りは同 brief の「wintf-visual-damage-redraw より」「draw-methods-canon より」の節。）

## Introduction

本仕様は、シェルの `surfaces.txt` の element定義のオプション `--clipping,左,上,右,下` を、ukadoc の定義どおりに描けるようにする。受益者はシェルの作者と利用者であり、目に見える成果は次のとおり。

- `--clipping` を付けた element定義は、画像の指定した矩形だけを、element定義の X・Y に矩形の左上を合わせて描く。
- `--clipping` を付けた element定義が動く絵を指すときは、どのコマも同じ矩形で切り抜き、切り抜いた動く絵として動かす（正典の「アニメーション読み込みは無効」とは違う areka の裁量。§8 に登記する）。
- 同じ画像を、切り抜き無しの element定義・切り抜き違いの element定義・pattern定義の `import` で使っても、それぞれが自分の定義どおりに出る。
- `--clipping` の値が読めないときと、`--clipping` 以外のオプション（areka がまだ描画に映さないもの）が書かれているときは、どの行かが分かる記録を残す。
- `--clipping` を使わないシェルの見え方と焼いた表は変わらない。

正典は ukadoc の `descript_shell_surfaces` の element定義の項である（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#element-star>。2026-12-03 に ukadoc の文書 MCP で引き直した・対応: Materia / SSP / CROW）。本仕様が拠る箇所の逐語:

- 「--clipping,左,上,右,下: [SSP 2.8.15～]左、上、右、下で指定された矩形部分のみを描画する。これを使用するとアニメーション読み込みは無効となる。」（例: `element0,overlay,face.png,0,0,--clipping,10,10,50,50`）
- 「複数指定する場合は「element0,overlay,face.png,0,0,--clipping,10,10,50,50,--alpha,128」のように続けて記述できる。」
- `--scaling` の項の「clippingと併用した場合は切り抜いた範囲に対して拡大縮小する」「（clipping後の）元画像」。切り抜いた結果がそのまま 1 枚の元画像として扱われ、その元画像が X・Y に置かれる、と読める根拠。
- element定義の項の冒頭「複数の画像を合成し、その合成結果をベースサーフェスとして一枚の画像のように扱う」。
- 当たり判定は `collision*,始点X,始点Y,終点X,終点Y,ID`（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#collision-star>）で、サーフェスの座標で直接書く。element定義の画像の大きさとは関わらない。

正典は、矩形の右・下の端を含むか、画像の外へはみ出す矩形、左 ≥ 右、欄の不足、数でない値、`--clipping` の重複を書いていない。本仕様はこれらを areka の裁量で決め、`doc/COMPAT_ARCHITECTURE.md` §8 に記す（決めは末尾の「討議の結論」）。

本文の語: 「切り抜きの矩形」は `--clipping` の 4 つの値（左・上・右・下）が画像の座標で表す矩形。「切り抜いた絵」は画像のうち切り抜きの矩形と画像が重なる部分。「`--clipping` の element定義」は `--clipping` を読めた element定義。「動く絵」は `animated-image-decode` が全コマを読む APNG と動く WebP。「1 枚目」は `animated-image-decode` が動く絵を 1 枚に縮めるときと同じ絵。「合成の答え」はサーフェスを組んだ結果の絵（画面に出る絵）。「外形」はサーフェスの絵の広がり（合成の答えの大きさ）。

## Boundary Context

- **In scope**:
  - element定義のオプションの並びから `--clipping` とその 4 つの値を読むこと。
  - `--clipping` の element定義で、画像の切り抜きの矩形だけを、element定義の X・Y に描くこと（areka が描く画像の element定義の描画メソッドすべてで）。
  - `--clipping` の element定義が動く絵を指すとき、どのコマも同じ矩形で切り抜いて動かすこと（正典の「アニメーション読み込みは無効」から外れる areka の裁量）。
  - 同じ画像を切り抜き無し・切り抜き違い・`import` で使い分けたときに、それぞれが正しく出ること。
  - 切り抜いた後の大きさで外形を数えること。
  - 読めない `--clipping` と、描画に映さないオプションの記録。
  - 決定論のテスト・網羅台帳の `element*` の行・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - `--alpha`・`--source`・`--scaling` を描画に映すこと（オプションの原文を運ぶところまで。描画への反映は別に起票する）。
  - さくらスクリプト `\_b[...]` の `--clipping=左 上 右 下`（バルーンの画像の貼り付け＝別の入口・書き方も違う）。
  - 描画メソッドを新しく描けるようにすること（どの描画メソッドを描くかは完了 `draw-methods-canon`・`draw-methods-blend` の決めのまま）。
  - 動く絵の再生そのもの・`import`・interval `always` の仕組み（完了 `animated-image-playback`・`animated-image-import`）。
  - ファイル名の欄がサーフェスの番号の element定義（入れ子の面）を切り抜くこと（討議の結論の 2）。
- **Adjacent expectations**:
  - 上流（どれも完了・決めはそのまま引き継ぐ）: `animated-image-decode`（動く絵の全コマの読み込みと 1 枚へ縮めた絵）・`animated-image-playback`（動く絵を element定義ごとに部品へ分解して動かす仕組み）・`animated-image-import`（`import` の先の画像を焼く一覧へ足す仕組み・動く GIF を 1 枚目だけで描く印）・`surface-element-nesting`（element定義で面を置く）・`draw-methods-canon`（オプションの原文の転記・描く計画の矩形の範囲・表示の矩形の切り抜き）・`extent-element-offset`（element の X,Y を外形に数える）。
  - 描き直しの範囲: 切り抜きを足す・変える・外す回の差分の描き直しは完了 `wintf-visual-damage-redraw` が扱い、全部描いた答えとバイトで一致することはその spec のテストが固めている。本仕様は描き直しの範囲の手当てを持たない。
  - 描画は GPU（D2D）で行う前提を変えない。切り抜きのために画素を CPU で切り出した別の絵を作らない。
  - 同じ時期の並走の約束: areka-emo-compose の `nesting.rs` は `seriko-trigger-lottery-gaps` が触るので、本仕様は触らない。触るファイルは brief の「2026-12-03 棚卸㊼の再測定」の一覧の範囲に収め、1,000 行に近いファイル（areka-emo-compose の `plan.rs`）へは足さず兄弟のファイルへ置く。`windows-rs-migration` とは並べない。

## Requirements

### Requirement 1: オプションの並びの転記

**Objective:** 後で `--alpha`・`--scaling` などを引き受ける開発者として、element定義の座標より後ろの欄が落ちずに運ばれてほしい。そうすれば読み手を作り直さずに次のオプションを足せる。

#### Acceptance Criteria

1. The areka shall element定義の座標（X・Y）より後ろの欄を、書かれた順と書かれた文字列（欄ごとに前後の空白を切った後の原文。surfaces.txt の字句の読みの決まりのまま）で保ち、`--clipping` 以外のオプションも名前と値を落とさない。
2. The areka shall オプションの無い element定義の読み方と、読んだ結果を、この仕様の前から変えない。
3. The areka shall オプションの名前（`--clipping` ほか）を、ASCII の大文字小文字を区別しない完全一致で比べる（SSP は `--Clipping` を `--clipping` と同じに読む。`research.md` §8）。

### Requirement 2: `--clipping` の値の読み取り

**Objective:** シェルの作者として、`--clipping,左,上,右,下` を ukadoc の書き方のまま書けば切り抜かれてほしい。読めない書き方をしたときは、どこが悪いかを知りたい。

#### Acceptance Criteria

1. When element定義のオプションの並びに `--clipping` の欄があり、その直後の 4 つの欄がどれも整数であるとき, the areka shall その 4 つを順に左・上・右・下として読み、画像の座標の矩形とする。
2. When `--clipping` の後ろにほかのオプション（例: `--alpha,128`）が続くとき, the areka shall `--clipping` の 4 つの値とほかのオプションを取り違えずに読む。
3. The areka shall 切り抜きの矩形を、左・上の端を含み右・下の端を含まない矩形（幅＝右−左・高さ＝下−上）として扱う（SSP の測りと同じ。`research.md` §8）。
4. If `--clipping` の直後の欄が 4 つに足りないとき, the areka shall その `--clipping` を書かれていないものとして扱い（画像の全体を描き、動く絵なら今までどおり動かす）、シェルのファイル・サーフェスの見出し・element の番号・オプションの原文を添えた `warn!` を、シェルを読み込む 1 回につき 1 行 1 件出す（SSP も全体を描く。`research.md` §8）。
5. If 切り抜きの矩形が左 ≥ 右、または上 ≥ 下であるとき, the areka shall その element定義を何も描かず（外形にも数えない）、2.4 と同じ欄を添えた `warn!` を出す（SSP もその element定義を描かない。`research.md` §8）。
6. If 1 つの element定義に `--clipping` が 2 つ以上あるとき, the areka shall 最後の `--clipping` を使い、前のものを使わないことを同じ欄を添えた `warn!` で記録する（SSP は最後のものを使う。`research.md` §8）。
7. If `--clipping` の 4 つの値のどれかが整数として読めないとき, the areka shall その値を 0 として読み、2.4 と同じ欄を添えた `warn!` を出す（SSP は読めない値を 0 として描き、警告を出す。`research.md` §8）。

### Requirement 3: 切り抜いた絵の置き方と描き方

**Objective:** シェルの作者として、1 枚の大きな画像から部品を切り抜いて、element定義の X・Y に並べたい。そうすれば部品ごとに画像ファイルを分けなくて済む。

#### Acceptance Criteria

1. When `--clipping` の element定義を描くとき, the areka shall 画像のうち切り抜きの矩形の中だけを描き、矩形の外の画素を合成の答えに出さない。
2. When `--clipping` の element定義を描くとき, the areka shall 切り抜きの矩形の左上の画素（画像の座標で（左, 上））を、element定義の X・Y（面の座標）に置く（SSP の測りと同じ。`research.md` §8）。
3. The areka shall 切り抜きを、areka が描く画像の element定義のすべての描画メソッド（重ね方の語・`base`・`blend-*`・`replace`・`asis` ほか）で同じ規則で効かせる。切り抜いた絵は 1 枚の元画像として扱い、描画メソッドの重ね方はその元画像に対して今までどおり効かせる（範囲を持たない重ね方の答えは、切り抜いた絵と同じ大きさの画像ファイルを X・Y に置いたときと同じにする。討議の結論の 3）。
4. When 描画メソッドが `replace` の `--clipping` の element定義を描くとき, the areka shall 置き換える範囲を、切り抜いた絵が X・Y に置かれる範囲にする。
5. If 切り抜きの矩形の一部が画像の外にはみ出すとき, the areka shall 画像と重なる部分だけを、3.2 の位置関係を保ったまま描き、はみ出した部分には何も描かない（はみ出した帯は元画像に含めない。討議の結論の 2）。
6. If 切り抜きの矩形が画像とまったく重ならないとき, the areka shall その element定義を何も描かず、シェルのファイル・サーフェスの見出し・element の番号・切り抜きの矩形・画像の大きさを添えた `warn!` を、シェルを読み込む 1 回につき 1 件出す（討議の結論の 2）。
7. The areka shall `--clipping` の element定義の切り抜いた絵を、同じサーフェスのほかの element定義の上下の順（element の番号の順）を変えずに合成する。

### Requirement 4: 切り抜いた動く絵

**Objective:** シェルの作者として、`--clipping` を付けた element定義が APNG・動く WebP を指したら、切り抜いたまま動いてほしい。そうすれば動く絵の部品も 1 枚の大きな画像から切り出して並べられる。

#### Acceptance Criteria

1. When `--clipping` の element定義が動く絵を指すとき, the areka shall どのコマも同じ切り抜きの矩形で切り抜き（3.1〜3.5 の規則をコマごとに当てる）、元の動く絵と同じコマの順と待ち時間で動かす。
2. When `--clipping` の element定義が動く GIF を指すとき, the areka shall 今までどおり 1 枚目だけを使い、それを切り抜いて描く。
3. When 同じ動く絵を、`--clipping` の element定義と、切り抜きの無い element定義の両方が指すとき, the areka shall 切り抜きの無い element定義は今までどおり全体を動かし、`--clipping` の element定義は切り抜いた動く絵として動かす。
4. When 同じ動く絵を、`--clipping` の element定義と pattern定義の `import` の両方が指すとき, the areka shall `import` の取り込んだアニメーションは今までどおり切り抜かずに動かし、`--clipping` の element定義は切り抜いた動く絵として動かす（`--clipping` は書かれた element定義だけに効く）。
5. When 同じ画像を、切り抜きの矩形が違う 2 つ以上の element定義が指すとき, the areka shall それぞれの element定義を自分の切り抜きの矩形で描く。
6. If 動く絵のコマの一部で切り抜きの矩形と描く画素が重ならないとき, the areka shall そのコマを全透明のコマとして順と待ち時間を保ち、動く絵の再生を止めない（コマの大きさはどのコマも同じ切り抜いた大きさ）。
7. The areka shall 動く絵の画素の上限の判定（上限を越えたら 1 枚に縮める）を、切り抜く前の元の動く絵について今までどおり行い、縮めた動く絵を指す `--clipping` の element定義は縮めた 1 枚を切り抜いて描く。

### Requirement 5: 外形と当たり

**Objective:** シェルの作者として、切り抜いた部品の大きさでサーフェスの広がりが決まってほしい。切り抜く前の大きな画像の全体の大きさで窓が広がってほしくない。

#### Acceptance Criteria

1. When `--clipping` の element定義を含むサーフェスの外形を求めるとき, the areka shall その element定義の広がりを、切り抜いた絵が X・Y に置かれる範囲（3.5 で画像の外を除いた範囲）として数え、画像の全体の大きさで数えない。
2. If 切り抜きの矩形が画像とまったく重ならないとき、または 2.5 で描かないとき, the areka shall その element定義を外形に数えない。
3. The areka shall サーフェスの当たり判定（`collision*`・`collisionex*` ほか）の範囲を、`--clipping` の有無で変えない（正典は当たり判定をサーフェスの座標で直接書く）。
4. The areka shall クリックの透過と `dump_surface` を、切り抜いた後の合成の答えに従わせる（切り抜かれて描かれない画素は透過として扱う）。

### Requirement 6: 描画に映さないオプションと入れ子の面の記録

**Objective:** シェルの作者として、areka がまだ描画に映さないオプションを書いたときに、黙って無視されたのか読まれたのかを区別したい。

#### Acceptance Criteria

1. When element定義のオプションの並びに、`--clipping` とその 4 つの値のほかの欄（`--alpha`・`--source`・`--scaling`・未知の名前のオプションと、どのオプションの名前にも続かない欄）があるとき, the areka shall それらを描画に映さず、シェルのファイル・サーフェスの見出し・element の番号・映さなかった欄の原文を添えた記録を、シェルを読み込む 1 回につき 1 行 1 件出す（記録の段は `warn!`。描けない描画メソッドの記録と同じ段。討議の結論の 4）。
2. When ファイル名の欄がサーフェスの番号の element定義（入れ子の面）に `--clipping` が書かれているとき, the areka shall その `--clipping` を書かれていないものとして扱い（面を切り抜かずに置く）、シェルのファイル・サーフェスの見出し・element の番号・オプションの原文を添えた `warn!` を出す（討議の結論の 2）。
3. The areka shall 6.1・6.2 の記録を出しても、その element定義とほかの element定義の描画を止めない。

### Requirement 7: 変わらないことと決定論のテスト

**Objective:** 利用者として、`--clipping` を使わないシェルの見え方が変わらないでほしい。開発者として、切り抜きの決めがテストで固まっていてほしい。

#### Acceptance Criteria

1. The areka shall オプションの無いシェル（適合ゴースト `emo2` のシェルを含む）について、焼いた表（`emo2` の照合の行）と合成の答えを、この仕様の前とバイトで同じにする。ただし `surface.append*`ブレスにだけ出る画像は、焼く一覧に入って描かれるようになる（今まで描かれなかった既存の穴を直す・設計の討議の決め 2）。
2. The areka shall 次の決めを、実 GPU の画面や外のゴーストに頼らない決定論のテストで固める: 2.1〜2.7 の読み方、3.2 の位置、3.5・3.6 のはみ出し、4.1・4.3〜4.7 の切り抜いた動く絵と使い分け、5.1・5.2 の外形、6.1・6.2 の記録。
3. The areka shall 3.1・3.2 の「矩形の中だけが X・Y に出る」ことを、切り抜いた後の合成の答えの画素で確かめるテストを持つ。
4. Where 記録（`warn!`・`debug!`）が出ることをテストで確かめるとき, the areka shall プロジェクトのログの捕捉の決まり（対照の記録を伴う捕捉）に従い、「出ていない」の主張が捕捉 0 件のまま緑にならないようにする。

### Requirement 8: 互換の記録と網羅台帳

**Objective:** 互換の監査をする開発者として、`--clipping` の扱いと areka の裁量が、網羅台帳と対応表から読めてほしい。

#### Acceptance Criteria

1. When 本仕様が着地したとき, the areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `element*` の行の注記に、`--clipping` を読んで描くことと、`--clipping` の element定義の動く絵は切り抜いたまま動かすこと（正典の「アニメーション読み込みは無効」と違う areka の裁量）を書き足し、「`--clipping` を読まない」とした前の注記を古くなったと記す。
2. When 本仕様が着地したとき, the areka shall 同じ注記に、`--alpha`・`--source`・`--scaling` は原文を運ぶだけで描画に映さず、6.1 の記録を出すことを書く。
3. When 本仕様が着地したとき, the areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に、正典が書いていない点の areka の裁量（右・下の端の扱い・読めない値・左 ≥ 右・はみ出し・重複・入れ子の面・外形の数え方・オプションの名前の比べ方・切り抜いた動く絵を動かすこと）を、根拠（SSP の測りに合わせた所はその旨）と出典 spec を添えて 1 節で登記する。
4. When 本仕様が着地したとき, the areka shall §8 の「動く絵と `always` の再生」の節にある「`--clipping` のずれは `element-clipping-option` が着地するまで残る」の記述を、「`--clipping` の element定義の動く絵は切り抜いたまま動かす（正典と違う areka の裁量）」と書き改める。

## 討議の結論（2026-12-03・開発者が推奨どおり一括で承認）

1. **正典が書いていない点は SSP で測ってから決める**（2026-12-03 に SSP 2.9 系で測った。測り方と答えは `research.md` §8）。SSP の答えは正典に反しないので、本書をそれに合わせた: 切り抜きの左上を X・Y に置く（3.2）・右・下の端は含まない（2.3）・はみ出しは重なる部分だけを位置を保って描き、`replace` もはみ出した帯を置き換えない（3.5・3.4）・欄の不足は書かれていない扱い（2.4）・数でない値は 0（2.7）・左 ≥ 右と重ならない矩形は描かない（2.5・3.6）・重複は最後のもの（2.6）・名前は大文字小文字を区別しない（1.3）・`reduce` は切り抜いた絵を 1 枚の画像として矩形の外まで効く（3.3）。SSP が記録を出さない重複にも、areka は 2.6 の `warn!` を出す（名前の大小の違いは誤りとして扱わず記録しない）。
2. **測りで決まらなかった所の既定（areka の裁量）**: 入れ子の面の element定義の `--clipping` は切り抜かず `warn!`（SSP はファイル名の欄の数字をファイル名として読み「存在していません」とする＝入れ子の面そのものが SSP に無いので、起票はしない）。外形の大きさは `dump_surface` の絵の大きさが 600×600 のまま変わらず測れなかったので、正典の読み（5.1）で決める。
3. **効かせる描画メソッド**: areka が描く画像の element定義のすべての描画メソッドに効かせる。切り抜いた絵は 1 枚の元画像として扱う（3.3）。
4. **描画に映さないオプションの記録**: シェルを読み込むたびにその行について `warn!` を 1 件（6.1）。
5. **外形は切り抜いた後の大きさで数える**: `--clipping` を使うシェルで窓が今より小さくなることを受け入れる（5.1）。当たり判定は変わらない（5.3）。
6. **同じ画像を切り抜き違い・`import` で使うときの持ち方**は、要件では見え方（4.3〜4.5）だけを決め、持ち方は設計の段で決める（ギャップ分析 `research.md` の案 A・B・C）。画素を CPU で切り出す案は採らない。
7. **`--clipping` の element定義の動く絵は切り抜いたまま動かす**（2026-12-03・設計の討議で開発者が決めた）。ukadoc の「これを使用するとアニメーション読み込みは無効となる」は、SSP のつくりで切り抜きの道を通ると動く絵として読まれない、という結果の説明と読む。areka の側に動く絵を切り抜けない理由は無く（動く絵のコマはどれもアトラスの 1 枚の絵で、切り抜きの計算をコマごとに当てられる）、作者の意図にも「切り抜いた絵を 1 枚の元画像として扱う」決め（3.3）にも、動かす方が沿う。SSP 向けのシェルで動く絵を `--clipping` したものは SSP では止まり areka では動く違いが出るが、止めたい作者は静止画を使うのが普通なので受け入れる。§8 に正典の文と理由を添えて登記する（8.1・8.3・8.4）。
8. **`surface.append*`ブレスの画像も焼く**（2026-12-03・設計の討議）。今の読み込みは `surface*`ブレスの絵だけを焼くので、`surface.append*`ブレスの `--clipping` は切り抜いた絵が作られず消え、`surface.append*`ブレスにだけ出る画像はもともと描かれない。根から直し、7.1 に例外を足した。

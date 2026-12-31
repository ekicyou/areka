# Requirements Document

## Project Description (Input)
シェルの作者は、絵をイージングの効いた動きで動かすために、`surfaces.txt` へ `keyframe.hop1{ … }` の定義を書き、element の行に `--keyframe,hop1` と書いて当てたい。今の areka は、キーフレームのブレスと `animation*.keyframe`・`animation*.name` の行を記録なしで捨てる。element の行の `--name`・`--keyframe` などは「描画に映さない」の警告にまとめるだけで、意味を読まない。動かす側の spec（`element-keyframe-motion`・`element-keyframe-image`・`keyframe-script-control`・`balloon-window-keyframe`）がそれぞれ自分で文字を読み始めると、同じ書き方の読みが食い違う。

この spec は、`doc/keyframe-grammar.md` の 2 章・3 章・5 章の `surfaces.txt` の側・7 章に書かれた定義と参照を読み、確かめ、型の付いた値にして動かす側へ渡す。読めない所は 7 章のとおりにそこだけ無視して記録し、残りは使えるようにする。絵を動かすこと・描くこと・台本の命令は作らない。

## Introduction
この spec は v0.4.5「キーフレームの動き」のうち、書き方を読む部分を受け持つ。着地しても画面の見え方は変わらない。シェルの作者に見えるのは、書き間違えた行を名指す記録である。動かす側の spec は、この spec が渡す値だけを使い、`surfaces.txt` の文字を読まない。

文法の決まりは `doc/keyframe-grammar.md`（以下「文法」）に従う。文法に書いていない細部は、2026-12-23 の要件の話し合いで決めた。決めと理由は末尾の「決めたこと」に在る。

この文書で使う語:
- **定義**: `keyframe.名前` のブレス 1 つ。動かす値と点を書いた物と、ほかの名前を並べた**合成**の 2 種類がある。
- **参照**: 定義の名前を書いて、相手に当てる所。element の行の `--keyframe`、サーフェスブレスの `keyframe,名前`、`animation*.keyframe` の 3 か所。
- **相手**: 参照が当たる物。element、サーフェス自身、アニメーションのまとまりの 3 種類。
- **点**: `frame,時刻,値[,形]` の行 1 つ。
- **形**: イージング関数。
- **再生のオプション**: `--time`・`--rate`・`--delay`・`--iteration-count`・`--iteration-delay`・`--fill-mode` の 6 つ。
- **組**: 1 つの `--keyframe`（サーフェスブレスとアニメーションの行では行の頭の `keyframe` も）から、次の `--keyframe` の手前までに書いた、名前の並びと再生のオプション。
- **固有名**: element の行の `--name` で付けた名前。
- **使えない定義**: 名前は在るが、当てても動かせないと決めた定義。
- **記録**: シェルを読み込んだときに残す警告。借りた相手のシェルの行だけは、警告でなく詳細記録（`debug`）にする（要件 16）。
- **合成シェル**: ほかのシェルのサーフェスを借りて使うシェル（`doc/composite-shell.md`）。借りられる側を**相手のシェル**、借りる側の作者が書いた物を**自前**と呼ぶ。

## Boundary Context
- **In scope**: キーフレームのブレスの全部の行の読み取り、`target` 13 種類の値と単位、点の並べ替えと後勝ち、CSS の形、`option,shared` の印、合成と循環、最初から使える `hop` と `swing`、3 か所の参照、`--name`、`--transform-origin`、`animation*.name`、固有名の重なり、7 章の記録、合成シェルが借りたサーフェスのキーフレーム、読んだ値の受け渡し、互換の対応表への書き足し、決定論のテスト。
- **Out of scope**: 絵を動かすこと、描くこと、画像の読み込み、無い画像の判定、台本の `\![keyframe,…]`・`\![transition,…]` の引数の読み、`offset-path` の道筋を使うこと（書き方だけ決まっていて、作るのは後の段）、正典の `--scaling`・`--alpha`・`--clipping` の読み方の変更、`\i`・`\![anim,…]`・`\![bind,…]` で名前を使うこと、分けた surfaces のファイルを読むこと。
- **Adjacent expectations**:
  - `em`・`%` を画素の数へ直すこと、変形の中心を書かないときの既定（絵の真ん中・足元）を当てること、`alpha` を 0%〜100% に収めることは、相手の大きさや途中の値を知っている動かす側が受け持つ。
  - 1 回の時間が 100 ミリ秒より短い `infinite` の動きは、動きを再生する側（`dola-keyframe-playback` の口）が断り、その記録は動かす側が残す。
  - `image` の値が指すサーフェスや画像が在るかの判定は、`element-keyframe-image` が受け持つ。
  - `keyframe-script-control` と `text-reveal-keyframe` は、値・時間・割合・形・再生のオプションの読み方をこの spec と共有する。
  - `animation*.name` の読み取りは `seriko-script-triggers` と共有する。先に main へ入った設計が決め、後の方はそれを使う。

## Requirements

### Requirement 1: キーフレームのブレスの読み取り
**Objective:** As a シェルの作者, I want `keyframe.名前` のブレスに書いた動きの決まりが全部読まれること, so that CSS の `@keyframes` の知識で動きを定義できる

#### Acceptance Criteria
1. When `surfaces.txt` に `keyframe.名前` を見出しとする閉じたブレスが在るとき, the areka shall それをその名前の定義として読む。
2. When キーフレームのブレスの見出しと `{` の間にコメントとして扱う行が在るとき, the areka shall ほかの読めるブレスと同じ決まりで見出しを選ぶ。
3. The areka shall ブレスの中の行を、書いた順に関わらず同じ意味に読む。点の行が `target` の行より先に在っても、その `target` の値として読む。
4. When `composition`・`time`・`rate`・`delay`・`iteration-count`・`iteration-delay`・`fill-mode`・`easing` の行が書かれていないとき, the areka shall それぞれ `add`・0・`100%`・0・1・0・`none`・`ease` として扱う。
5. If 合成でない定義に `time` の行が無いとき, then the areka shall 長さを 0 として扱い、その定義を記録する。
6. The areka shall `iteration-count` に 1 以上の整数か `infinite` だけを受ける。
7. If `rate` が 0 以下か、`time` が負か、`iteration-delay` が負か、`iteration-delay` の範囲の最小が最大より大きいとき, then the areka shall その行を読めない行として扱う。
8. If `target`・`frame`・`option` のほかの行の値が読めないとき, then the areka shall その行だけを無視して「書かないとき」の値を使い、記録する。
9. If 知らない名前の行が在るとき, then the areka shall その行だけを無視して記録する。
10. If `frame` と `keyframe` のほかの同じ名前の行が 1 つのブレスに 2 つ以上在るとき, then the areka shall 後の行を使い、使わなかった行を記録する。
11. If 名前が空か、名前にカンマを含むか、名前が `--` で始まるとき, then the areka shall そのブレスを定義にせず記録する。
12. If 行・オプション・`--name`・`--transform-origin` に決まった数より多い欄が在るとき（カンマから後ろを丸ごと読む値を除く）, then the areka shall 余った欄だけを無視して記録し、残りを使う。
13. If `Keyframe.名前` のように `keyframe.` の部分に大文字を含む見出しのブレスが在るとき, then the areka shall それを定義にせず、小文字で書くことを示す記録を残す。
14. The areka shall 定義の名前を、大文字と小文字を区別した完全一致で見分ける。
15. If 見出しが `keyframe` だけか、`keyframe` の後ろに `.名前` でなくカンマの欄が続くとき（`keyframe` に大文字を含む物も同じ）, then the areka shall そのブレスを定義にせず、`keyframe.名前` と書くことを示す記録を残す。

### Requirement 2: 時間・割合・数の書き方
**Objective:** As a シェルの作者, I want 時間と割合と数がどこに書いても同じに読まれること, so that 1 度覚えた書き方をすべての行とオプションで使える

#### Acceptance Criteria
1. When 時間が `ms` か `s` の付いた数、または単位の無い数で書かれているとき, the areka shall それぞれミリ秒・秒・ミリ秒として読む。
2. When `iteration-delay` が `最小-最大` で書かれ、両方に単位が在るとき, the areka shall それぞれの単位で読む。
3. When `iteration-delay` が `最小-最大` で書かれ、後ろの数だけに単位が在るとき, the areka shall 前の数にも同じ単位を使う。
4. When `iteration-delay` が `最小-最大` で書かれ、どちらにも単位が無いとき, the areka shall 両方をミリ秒として読む。
5. If 範囲の前の数だけに単位が在るとき, then the areka shall その値を読めない値として扱う。
6. When 割合が `%` の付いた数か、1 を全部とする小数で書かれているとき, the areka shall どちらも 1 を全部とする同じ数にして渡す。`0.5` と `50%` は同じ値になる。
7. The areka shall 時間と数の端数を、整数のミリ秒や整数の画素へ丸めずに渡す。
8. The areka shall 数の書き方として、CSS の数（符号・小数・`.5`・指数）を受ける。
9. If 数が全角の数字を含むか、有限でないか、時間や回数として扱える大きさを越えるとき, then the areka shall その値を読めない値として扱う。
10. The areka shall キーフレームのブレスの中の行の名前・オプションの名前・決まった語・単位について、英字の大文字と小文字を区別しない。ブレスの見出しと、サーフェスブレスの `keyframe`・`animation*.keyframe`・`animation*.name` の行の頭は、今の行の頭の読み方に合わせて小文字だけを受ける。
11. The areka shall 時間・割合・数・値・形・再生のオプションの同じ文字列を、`surfaces.txt` の定義・参照・台本のどこから読むときも同じ値にする。

### Requirement 3: `target` と値の単位
**Objective:** As a シェルの作者, I want 動かす値ごとに決まった単位で点の値を書けること, so that 位置・大きさ・角度・濃さ・絵の差し替えを同じ点の書き方で定義できる

#### Acceptance Criteria
1. The areka shall `target` として `translate`・`translate-x`・`translate-y`・`scaling`・`scaling-x`・`scaling-y`・`alpha`・`rotate`・`skew`・`skew-x`・`skew-y`・`clipping`・`image` の 13 個を受ける。
2. When `target` が `translate` の仲間のとき, the areka shall 値を単位の無い数・`px`・`em`・`%` で受け、単位の無い数は `px` として、`em` と `%` は単位を付けたまま渡す。
3. When `target` が `scaling` の仲間か `alpha` のとき, the areka shall 値を割合として読む。`scaling` の仲間の負の割合は受ける。
4. If `target` が `alpha` で、値が `%` の無い 1 を超える数のとき, then the areka shall その点を無視して記録する。
5. When `target` が `alpha` で、値が負か `100%` を超えるとき（前項の場合を除く）, the areka shall 書かれた値のまま渡す。
6. When `target` が `rotate` か `skew` の仲間のとき, the areka shall 値を `deg` の付いた数で受け、0 だけは単位が無くても受ける。
7. When `target` が 2 つの値を取る `translate`・`skew`・`scaling` のとき, the areka shall 空白で区切った 2 つの値を読み、2 つ目が無ければ `translate` と `skew` は 0、`scaling` は 1 つ目と同じ値にする。
8. When `target` が `clipping` のとき, the areka shall 空白で区切った左・上・右・下の 4 つの値を、単位の無い数・`px`・`%` で受ける。
9. When `target` が `image` のとき, the areka shall 点の行の 2 つ目のカンマから後ろの全部を 1 つの値として読み、書かれた綴りのまま渡す。`0200` を `200` に直さない。
10. When 点の値が `default` のとき, the areka shall どの `target` でも「当てていないときの値」の印にして渡す。
11. If 値の個数か単位がその `target` の決まりに合わないとき, then the areka shall その点だけを無視して記録する。
12. If `target` の行が無いか、知らない `target` が書かれているとき（合成を除く）, then the areka shall その定義を使えない定義とし、記録する。
13. If `target` が `offset-distance` か `offset-distance-rotate` のとき, then the areka shall その定義を使えない定義とし、書き間違いと見分けられる「まだ使えない」の記録を定義 1 つにつき 1 件残す。
14. When `target` が `clipping` か `image` で `composition,add` が書かれているとき, the areka shall いつも置き換えとして扱い、`composition` の行が効かないことを記録する。

### Requirement 4: 点と形
**Objective:** As a シェルの作者, I want 点を好きな順に書き、区間ごとに CSS の形を付けられること, so that 動きの緩急を細かく決められる

#### Acceptance Criteria
1. The areka shall 点の時刻として `0%`〜`100%` の数（小数を含む）を受ける。
2. If 点の時刻に `%` が無いか、時刻が `0%`〜`100%` の外のとき, then the areka shall その点だけを無視して記録する。
3. The areka shall 点を時刻の順に並べて渡す。
4. If 同じ時刻の点が 2 つ以上在るとき, then the areka shall 後の行の点を使い、使わなかった点を記録する。`50%` と `50.0%` は同じ時刻とみなす。
5. When `0%` か `100%` の点が無いとき, the areka shall その時刻に値が `default` の点が在るものとして渡す。
6. When `target` が `image` でないとき, the areka shall 点の行の 3 つ目のカンマから後ろと、`easing` の行の 1 つ目のカンマから後ろを、括弧の中のカンマで分けずに 1 つの形として読む。
7. The areka shall 形として、CSS のイージング関数 `linear`・`ease`・`ease-in`・`ease-out`・`ease-in-out`・`step-start`・`step-end`・`cubic-bezier()`・`steps()`・`linear()` だけを受ける。
8. The areka shall 各区間の形を、その区間の始まりの点の形、`easing` の行の形、`ease` の順に決めて渡す。
9. If 点の形が読めないとき, then the areka shall 点の値は使い、その区間の形を `ease` にして記録する。
10. If `easing` の行の形が読めないとき, then the areka shall `easing` の行の代わりに `ease` を使い、記録する。
11. When `100%` の点に形が書かれているとき, the areka shall その形を使わず、記録しない。形が読めないときも同じにする。
12. When `target` が `image` で `easing` の行が書かれているとき, the areka shall その行を使わずに記録する。
13. If 点の行が読めないとき（`frame` の無い `50%,-10` を含む）, then the areka shall その行だけを無視して記録し、残りの点を使う。
14. If 合成でない定義に使える点が 1 つも残らないとき, then the areka shall その定義を使えない定義とし、記録する。

### Requirement 5: 動きを分け合う印（`option,shared`）
**Objective:** As a シェルの作者, I want 終わらない動きに「分け合う」と書けること, so that 表情を替えてもまばたきや呼吸の拍子が揃う

#### Acceptance Criteria
1. When `iteration-count,infinite` の定義に `option,shared` が書かれているとき, the areka shall その定義に「分け合う」の印を付けて渡す。
2. If `infinite` でない定義に `option,shared` が書かれているとき, then the areka shall その行だけを無視して記録し、定義の残りは使う。
3. If `option` の行の値が `shared` でないとき, then the areka shall その行だけを無視して記録する。
4. If 「分け合う」の印の付いた定義への参照に再生のオプションが効いているとき, then the areka shall その定義については再生のオプションを無視して記録し、同じ組のほかの名前には効かせる。
5. The areka shall 「分け合う」の印の付いた定義への参照でも、相手に書かれた `--transform-origin` をそのまま渡す。

### Requirement 6: 合成
**Objective:** As a シェルの作者, I want いくつかのキーフレームに 1 つの名前を付けられること, so that よく使う組み合わせを 1 語で当てられる

#### Acceptance Criteria
1. When 定義に `keyframe,名前,名前…` の行が在るとき, the areka shall その定義を合成として読み、参照したときの結果を、並べた名前を書いた順に当てたときと同じにする。`keyframe` の行が 2 つ以上在るときは、全部の行の名前を書いた順に並べる。
2. If 合成に `keyframe` のほかの行が在るとき, then the areka shall その行を無視して記録する。合成に `time` と `target` が無いことは記録しない。
3. The areka shall 合成の中に合成の名前を書くことを受ける。
4. If 合成をたどって自分に戻る名前が在るとき, then the areka shall 戻る所のその名前だけを無視して記録し、残りの名前を使う。
5. If 合成に、無い名前か使えない定義の名前が在るとき, then the areka shall その名前だけを無視して記録し、残りの名前を使う。
6. When 合成への参照に再生のオプションが書かれているとき, the areka shall 合成が含む定義のそれぞれに効かせる。「分け合う」の印の付いた定義は要件 5 の 4 に従う。
7. If 合成に使える名前が 1 つも残らないとき, then the areka shall その合成を使えない定義とし、記録する。
8. The areka shall 合成が何段に重なっていても、どの順で書かれていても、読み込みを終える。同じ合成を何度も含む書き方で、読み込みの時間と渡す値の数を倍々に増やさない。

### Requirement 7: 名前の引き方と、最初から使える名前
**Objective:** As a シェルの作者, I want 定義をどこに書いても名前で引け、`hop` と `swing` は書かずに使えること, so that ファイルの並びを気にせず、すぐに動きを当てられる

#### Acceptance Criteria
1. The areka shall 定義が参照より後に書かれていても、その名前を引けるようにする。
2. If 同じ名前の定義が 2 つ以上在るとき, then the areka shall 読み込んだ順で最後の定義を丸ごと使い、前の定義と混ぜず、置き換えたことを記録する。
3. The areka shall 文法の 2 章に書かれた `hop` と `swing` の定義を、シェルに定義が無くても使えるようにする。
4. The areka shall `hop` と `swing` を、シェルに同じ文字列を書いたときと同じ値にする。
5. When シェルに `hop` か `swing` の定義が在るとき, the areka shall シェルの定義を使い、記録しない。
6. If シェルの `hop` か `swing` が使えない定義のとき, then the areka shall 最初から使える定義へ戻さず、使えない定義として扱う。
7. If 参照に、無い名前か使えない定義の名前が在るとき, then the areka shall その名前だけを無視し、無い名前か使えない定義かを見分けられる記録を残し、並べた残りの名前を使う。

### Requirement 8: element の行の参照
**Objective:** As a シェルの作者, I want element の行に固有名・当てる動き・変形の中心を書けること, so that 絵 1 枚ごとに動きを付け、台本からも指せる

#### Acceptance Criteria
1. When element の行に `--name,固有名` が在るとき, the areka shall その element に固有名を付けて渡す。
2. When element の行に `--keyframe,名前,名前…` が在るとき, the areka shall 次の `--` で始まる欄の手前までを名前の並びとして読み、書いた順に渡す。
3. When 組に再生のオプションが在るとき, the areka shall その組の全部の名前に効かせ、ほかの組には効かせない。
4. When 1 つの行に `--keyframe` が 2 つ以上在るとき, the areka shall 全部の組を書いた順に当てたものとして渡す。
5. When 行に `--transform-origin,x,y` が在るとき, the areka shall 組の区切りに関わらず相手 1 つの変形の中心として読み、値を単位の無い数・`px`・`%` で受けて渡す。`%` は割合として渡す。
6. When `--transform-origin`・再生のオプションが書かれていないとき, the areka shall 「書かれていない」と分かる形で渡す。
7. If `--transform-origin` の値が 2 つ揃わないか読めないとき, then the areka shall そのオプションだけを無視して記録する。
8. If 再生のオプションの値が、要件 1 の 6・7 と要件 2 の決まりで読めないとき, then the areka shall そのオプションだけを無視して記録し、名前は当てる。
9. If 最初の `--keyframe` より前に再生のオプションが在るとき（20 の行を除く）, then the areka shall そのオプションを無視して記録する。
10. If 組に `--easing`・`--composition`・`--option`・`--target` が在るとき, then the areka shall 動きの中身は上書きできないものとして、そのオプションを無視して記録する。
11. If 1 つの組に同じ再生のオプションが 2 つ以上在るか、1 つの行に `--name` か `--transform-origin` が 2 つ以上在るとき, then the areka shall 後の物を使い、使わなかった物を記録する。
12. If `--name` の後ろに名前が無いとき, then the areka shall そのオプションだけを無視して記録する。`--keyframe` の後ろに名前が無いときは、次の `--keyframe` までの再生のオプションごと無視して記録し、前の組には効かせない。
13. If 同じ相手に同じ定義が 2 度以上当たるとき（合成を解いた後の重なりを含む）, then the areka shall 後に当てた方だけを残し、前の方を無視して記録する。
14. The areka shall 正典のオプションと新しいオプションがどの順に並んでいても、両方を読む。
15. The areka shall この要件で読むオプションを「描画に映さない」の記録に含めない（20 の行を除く）。
16. The areka shall 固有名の無い element を、element の番号と、同じ番号の行の中の何行目かで見分けられるようにする。何行目かの数え方は、絵を描く側が今使っている数え方と同じにする。
17. If 画像でもサーフェスでもなくバルーンを置く element の行に `--name`・`--keyframe`・`--transform-origin` が在るとき, then the areka shall それらを使わずに記録し、バルーンは今までどおりに置く。
18. If サーフェスブレスの `keyframe` か `animation*.keyframe` の行に、要件 8 で決めていないオプション（正典の `--clipping` などを含む）が在るとき, then the areka shall そのオプションだけを無視して記録する。element の行の知らないオプションは、今の「描画に映さない」の記録に残す。
19. When 描けない描画メソッドのために element の行が丸ごと使われないとき, the areka shall 今の「描けない」の記録だけを残し、その行の参照と固有名の記録を重ねない。
20. When element の行に `--name`・`--keyframe`・`--transform-origin` が 1 つも無いとき, the areka shall その行の再生のオプションを、今の「描画に映さない」の記録のまま残し、ほかの記録を足さない。

### Requirement 9: サーフェス自身への参照
**Objective:** As a シェルの作者, I want サーフェスブレスに `keyframe,名前` と書けること, so that 表情全体に呼吸のような動きを付けられる

#### Acceptance Criteria
1. When `surface*` か `surface.append*` のブレスに `keyframe,名前…` の行が在るとき, the areka shall 見出しが指すそれぞれのサーフェス自身を相手とする参照として渡す。
2. The areka shall この行の頭の `keyframe` を最初の組の始まりとし、2 組目からの `--keyframe`・再生のオプション・`--transform-origin` を、要件 8 と同じ決まりで読む。
3. When 同じサーフェスに `keyframe` の行が 2 つ以上当たるとき（同じ番号の後のブレスと追記を含む）, the areka shall 読んだ順に全部を並べて当てたものとし、`--transform-origin` は後の物を使い、使わなかった物を記録する。
4. The areka shall `surface.append*` に書いた `keyframe` の行を、同じブレスの element の行と同じ条件でサーフェスへ足す。
5. When 子エレメントとして置かれたサーフェスに `keyframe` の行が在るとき, the areka shall そのサーフェスを単独で出すときと同じ値を渡す。
6. If サーフェスブレスの行の頭が `keyframe` と英字の大文字と小文字だけ違うとき, then the areka shall その行を参照として使わず、小文字で書くことを示す記録を 1 行につき 1 件残す。

### Requirement 10: アニメーションの行の参照と名前
**Objective:** As a シェルの作者, I want アニメーションのまとまりに名前と動きを付けられること, so that 着せ替えの帽子などをまとめて動かせる

#### Acceptance Criteria
1. When `animation*.keyframe,名前…` の行が在るとき, the areka shall そのアニメーションのまとまりを相手とする参照として渡し、組・再生のオプション・`--transform-origin` を要件 9 の 2 と同じ決まりで読む。
2. When 同じアニメーションに `animation*.keyframe` の行が 2 つ以上在るとき, the areka shall 書いた順に全部を並べて当てたものとし、`--transform-origin` は後の物を使い、使わなかった物を記録する。
3. When `animation*.name,名前` の行が在るとき, the areka shall そのアニメーションに名前を付けて渡す。同じブレスの同じ番号に 2 行以上在るときは後の行を使う。名前が空の行と、同じブレスの中で pattern が 1 つも無い番号の行は使わず、その行のために新しいアニメーションを作らない。名前の後ろの余った欄は無視する。どの場合も新しい記録を残さない。
4. If `animation*.keyframe` を書いた番号に、同じブレスの中で pattern が 1 つも無いとき, then the areka shall 参照を無視して記録し、その行のために新しいアニメーションを作らない。
5. When 同じサーフェスの同じ番号のアニメーションが後のブレスや追記で定義されたとき, the areka shall 今の先勝ちの決まりに従い、後の定義の `animation*.name` と `animation*.keyframe` も pattern と一緒に捨てる。
6. The areka shall `animation*.name` と `animation*.keyframe` の行を、アニメーションの新旧の書式の判定に数えない。
7. If 行の頭が `animation*.keyframe` と英字の大文字と小文字だけ違うとき, then the areka shall その行を参照として使わず、小文字で書くことを示す記録を 1 行につき 1 件残す。`animation*.name` と大文字と小文字だけ違う行は、使わず、記録もしない。

### Requirement 11: 固有名の重なり
**Objective:** As a シェルの作者, I want 同じ名前を 2 度付けたときの勝ち負けが決まっていて知らされること, so that 台本の命令がどの絵に効くかを予測できる

#### Acceptance Criteria
1. If 1 つのサーフェスの中の 2 つ以上の element に同じ固有名が付いているとき（後のブレスと追記で足した行を含む）, then the areka shall element の番号の大小ではなく、読んだ順で先の行の固有名を採り、記録する。
2. When 固有名が重なりで採られなかったとき, the areka shall その element の参照と `--transform-origin` は使い、固有名の無い element として見分ける。
3. If 1 つのサーフェスの中で、element の固有名とアニメーションの名前が同じとき, then the areka shall キーフレームの相手としては element を採り、記録する。アニメーションの名前は、`\i` などの正典の使い方のために残して渡す。
4. When 1 つのサーフェスの中の 2 つ以上のアニメーションが同じ名前を持つとき, the areka shall 全部の名前を残して渡し、記録しない。どれを先に採るかは、文法の 5 章の「animation の番号の小さい順」に従う側が決める。
5. The areka shall 別のサーフェスの同じ固有名を重なりとして扱わない。
6. If 固有名が、台本で相手を表す語 `balloon` と同じとき, then the areka shall その固有名だけを無視して記録する。
7. The areka shall 固有名を、大文字と小文字を区別した完全一致で見分ける。

### Requirement 12: 読めない所の記録
**Objective:** As a シェルの作者, I want 無視された所が全部記録に残ること, so that 動かない理由を記録だけで見つけられる

#### Acceptance Criteria
1. When この文書で「記録する」と定めた事が起きたとき, the areka shall 書かれていたブレスの見出し・行の原文・無視した理由を持つ警告を残す。相手のシェルに書かれた行の重さは、要件 16 の 6 に従う。
2. If 書かれたキーフレームの定義・行・オプション・名前のどれかを使わないとき, then the areka shall 必ず記録を残す。この文書が記録しないと定めた場合だけを例外とする。先勝ちで捨てたアニメーションの定義と、無い番号への追記は、今の警告を記録とみなし、その文面と件数を変えない。
3. The areka shall 読めない所を無視した後も、同じ行・同じ定義・ほかの定義の読める所を使い、シェルの読み込みを続ける。
4. The areka shall 1 つの行の同じ間違いを、その行の見出しが指すサーフェスの数に関わらず 1 件だけ記録する。
5. When 相手が受けられない `target` の定義（アニメーションやサーフェス自身に当てた `image`、サーフェス自身に当てた `rotate` など）が参照されているとき, the areka shall 参照をそのまま渡す。無視と記録は、相手が何を受けられるかを知っている動かす側が行う。
6. If 1 つのシェルの参照を定義に解く量（合成シェルでは、自前の行は自前が使った量だけ、相手の行は借りた分も足した合計）が、areka の決めた上限を越えるとき, then the areka shall 越えた行の参照だけを使わずに 1 行につき 1 件記録し、その行の固有名と変形の中心、上限に収まるほかの行の参照を使う。使わなかった行を解くのに掛けた量も、同じ上限まで別に数え、その合計が上限に届いた後は、合成を参照する行の参照も同じように使わずに記録する。合成でない定義だけを参照する行は、上限に収まれば使う。

### Requirement 13: 動かす側への受け渡し
**Objective:** As a 動かす側の spec の開発者, I want 確かめ終わった値を受け取れること, so that `surfaces.txt` の文字を読まずに動きを作れる

#### Acceptance Criteria
1. The areka shall 定義について、`target`・重ね方・1 回の長さ・速さ・遅れ・回数・間・動いていない間の値・並べた点・区間ごとの形・「分け合う」の印を、文字列を読み直さずに使える値で渡す。`image` の値だけは書かれた綴りを渡す。
2. The areka shall サーフェスごとに、element・サーフェス自身・アニメーションのそれぞれの固有名か名前・参照の並び・変形の中心を渡す。
3. The areka shall 参照の並びを、合成を解いた後の定義の名前と、それぞれに効く再生のオプションで渡す。
4. The areka shall 参照されていない定義と合成も、名前で引けるようにして渡す。
5. The areka shall `--name` か `--transform-origin` だけを書き `--keyframe` を書いていない element についても、固有名と変形の中心を渡す。
6. When 同じシェルを 2 度読み込んだとき, the areka shall 同じ値と同じ順の記録を返す。

### Requirement 14: 今までのシェルを変えない
**Objective:** As a 利用者, I want 今あるシェルが今までと同じに動くこと, so that 更新で見え方や記録が変わらない

#### Acceptance Criteria
1. While シェルにキーフレームのブレス・3 か所の参照・`--name`・`--transform-origin` が 1 つも書かれていないとき（頭の英字の大文字と小文字だけが違う物と、`.名前` の無い見出しも、書かれている物に数える）, the areka shall 絵・外形・当たり判定・アニメーションの再生・読み込みの記録を、この spec の前と同じにする。
2. When 前項のシェルに `animation*.name` の行が在るとき, the areka shall 名前を渡すことのほかは何も変えず、新しい記録を残さない。
3. When シェルにこの spec の書き方が在るとき, the areka shall 絵・外形・当たり判定・アニメーションの再生を、その書き方を除いたシェルと同じにする。
4. The areka shall 正典のオプション `--clipping`・`--alpha`・`--scaling` の読み方と記録を変えない。

### Requirement 15: 文書とテスト
**Objective:** As a 開発者, I want 決めた事が互換の対応表と決定論のテストに残ること, so that 後の spec が同じ読み方を前提にできる

#### Acceptance Criteria
1. When この spec の実装が着地したとき, the areka shall `doc/compat-architecture.md` §8 に、文法の置き場所・`surfaces.txt` で読む書き方・この spec で決めた細部・まだ動かないことを載せている。
2. If 要件の話し合いで決めた細部が文法の文書に無いとき, then the areka shall 実装の着地までに `doc/keyframe-grammar.md` にもその細部を載せている。
3. The areka shall 文法の 2 章・3 章・5 章に書かれた `surfaces.txt` の例（道筋の例を除く）を、例が参照していて例の中に無い名前の定義・アニメーションの pattern・行を囲むブレスを補ったうえで、記録なしで読めることをテストで確かめる。
4. The areka shall 文法の 7 章の表のうち `surfaces.txt` を読むだけで起きる間違いの全部と、要件 14 の「変えない」ことを、時刻・乱数・画面に頼らないテストで確かめる。
5. When この spec の実装が着地したとき, the areka shall 正典の網羅台帳の `animation*.name` の行を、実装した読み方に合わせている。

### Requirement 16: 借りたサーフェスのキーフレーム
**Objective:** As a 合成シェルの作者, I want 借りたサーフェスの動きが相手を単体で使うときと同じに渡ること, so that 名前の重なりを気にせずにほかのシェルを借りられる

#### Acceptance Criteria
1. When 上書きしていない借りたサーフェスを読んだとき, the areka shall 相手を単体で読んだときと同じ定義・再生のオプション・固有名・アニメーションの名前・変形の中心を、そのサーフェスの値として渡す。
2. The areka shall 参照の行の名前を、その行を書いたシェルの定義から引く。合成シェルの作者が借りたサーフェスへ書き足した行は自前の定義から、相手がさらに借りた先の行はその先のシェルの定義から引く。シェルが定義した `hop`・`swing` は、そのシェルの行だけに効く。
3. The areka shall 違うシェルの同じ名前の定義を、別の定義として扱う。1 つの相手に両方が当たっても 2 度当て（要件 8 の 13）とみなさず、`option,shared` の動きも分け合わない。どちらのシェルも置き換えていない `hop`・`swing` は、同じ定義とみなす。
4. When 借りたサーフェスに自前の行を書き足したとき, the areka shall 相手の行を先、自前の行を後の順で扱う。固有名の重なり（要件 11）と、サーフェス自身の参照と変形の中心（要件 9）の勝ち負けは、この順で決める。
5. When 借りたサーフェスを、合成シェルか間の相手が置き換えているとき, the areka shall 置き換えられた相手の行の参照と名前を渡さない。
6. When 相手のシェルに書かれた行について「記録する」と定めた事が起きたとき, the areka shall 警告の代わりに、相手のフォルダを添えた詳細記録（`debug`）を、1 行の同じ間違いにつき 1 件残す。同じ相手を何度借りても、そのサーフェスを何枚使っても、件数は増えない。自前の行の間違いは、借りたサーフェスで起きた物も警告のままにする。
7. The areka shall 参照を解く量の上限（要件 12 の 6）を、自前の行から先に使う。

## 決めたこと（2026-12-23 の要件の話し合い）

開発者が全議題を推奨案で承認した。

1. **同じ定義の 2 度当て**（要件 8 の 13）: 後の 1 つだけを残し、前を記録する。文法の 6 章で、同じ名前をもう一度 `start` しても重ならないことに揃える。解いた値の数も倍々に増えない（要件 6 の 8）。
2. **重複と半端な書き方**（要件 1 の 10〜12、6 の 1、8 の 7・9・11・12、9 の 3、10 の 2）: 同じ行・オプションは後が勝ち、前を記録する。`keyframe` の行だけは、合成・サーフェス・アニメーションのどこでも全部を並べて当てる。余った欄はその欄だけ、名前の無い `--keyframe` は後ろのオプションごと無視する。`--transform-origin` は 2 つとも必ず書く。
3. **pattern の無い番号の `animation*.keyframe`**（要件 10 の 4・5）: 記録して無視し、空のアニメーションを作らない。空を作ると、後に在る本物が先勝ちで捨てられるため。追記から動きだけを足す書き方は使えない。
4. **`animation*.name`**（要件 10 の 3、11 の 3・4）: キーフレームの相手は element を採るが、アニメーションの名前も `\i` などのために残す。アニメーション同士の同じ名前は全部残す。今あるシェルに新しい記録を出さない。`seriko-script-triggers` の設計が先に main へ入れば、それに合わせる。
5. **固有名の無い element の見分け**（要件 8 の 16）: 番号と「同じ番号の中の何行目か」。描く側の今の数え方と同じ。追記で前に行が増えると見分けが変わる点は、固有名を書いて避けてもらう。
6. **`balloon`**（要件 8 の 17、11 の 6）: 固有名 `balloon` と、バルーンを置く element の行に書いた新しいオプションは、無視して記録する。
7. **数の範囲と表記**（要件 1 の 6・7・13・14、2 の 5・8・10、3 の 5、11 の 7）: 範囲は再生の部品（dola）が受ける範囲と同じで、CSS の 0 回と小数の回数は受けない。決まった語と単位は大文字でもよく、作者が付けた名前は区別する。`alpha` の `150%` は渡し、動かす側が収める。
8. **効かない行**（要件 3 の 14、4 の 11・12）: `image`・`clipping` の `composition,add` と、`image` の `easing` は記録する。`100%` の点の形は、CSS でも普通に書かれて害が無いので記録しない。
9. **使える点が無い定義**（要件 4 の 14、7 の 6）: 使えない定義として記録する。シェルの `hop`・`swing` がこれに当たっても、最初から使える定義へ戻さない。間違いに気づけなくなるため。
10. **動かす側が残す記録**（要件 12 の 5）: 相手が受けられない `target` と、1 回が 100 ミリ秒より短い `infinite`。受けられる値は相手で決まり、1 回の長さは当てる側のオプションで変わるため。`time` の書き忘れはここで記録する。`element-keyframe-motion` の brief への申し送りが要る。
11. **分けた surfaces のファイルにまたがる同名の定義**（要件 7 の 2）: 読み込んだ順で最後の定義が勝つ。効くのは `shell-surfaces-split-files` が着いてから。

次の 4 つは、2026-12-23 の設計の話し合いで足した。開発者が推奨案で承認した。

12. **`.名前` の無い見出し**（要件 1 の 15）: 定義にせず記録する。書き間違いを黙って捨てないため。
13. **再生のオプションだけの element の行**（要件 8 の 20）: 今の「描画に映さない」の記録のままにする。今あるシェルの記録を変えないため（要件 14 の 1）。
14. **頭が大文字の参照の行**（要件 9 の 6、10 の 7）: 使わずに記録する。行の頭は小文字だけを受ける決まり（要件 2 の 10）は変えない。`animation*.name` は、今あるシェルに新しい記録を出さないため除く（要件 14 の 2）。
15. **参照を解く量の上限**（要件 12 の 6）: 1 MB ほどの `surfaces.txt` でメモリを使い切らないため。設計で決めた値は 262,144 で、実装の後に測り、読み込みが 100 ミリ秒以上延びたら下げることにしていた。2026-12-31 に測ると、上限を使い切るシェルが約 100 ミリ秒延びたので、131,072 に下げた。合成の解き方の決まり（要件 6 の 8）は変えない。

次の 2 つは、2026-12-30 に設計を `main` と突き合わせて足した。開発者が推奨案で承認した。

16. **借りたサーフェスのキーフレーム**（要件 16 の 1〜5・7）: 相手を単体で使うときと同じ動きを渡し、名前は行を書いたシェルの定義から引く。上書きしていない借りたサーフェスは単体と同じ絵とアニメーションで動く、という `doc/composite-shell.md` の約束に揃える。
17. **相手のシェルの書き間違い**（要件 16 の 6）: 詳細記録にする。借りる側の作者には直せず、警告にすると自分の間違いが埋もれるため。合成シェルのほかの崩れの記録と同じ分け方にする。

次の 2 つは、2026-12-31 に実装の途中で足し、同じ日に開発者が認めた。

18. **断った行に掛けた量の上限**（要件 12 の 6 の後半）: 上限で断られる行を並べるだけで、読み込みに何分も掛かるのを防ぐため。値は 15 と同じ 131,072 にする。ふつうのシェルでは届かない。自前の行は、自前の行が使った量だけで 15 の上限を見る（要件 16 の 7）。相手の行が先に多くを使っても、自前の行は断られない。相手の行は、借りた分も足した合計で見る。このため、合成シェルで使った行の合計は、多くても 15 の 2 倍になる。1 つのサーフェスに自前と相手の `keyframe` の行が在るときは、越えた側の参照だけを使わない。
19. **記録に載せる名前の長さ**（要件 12）: 1 つの名前が 64 文字を越えるときは、頭の 64 文字に `…` を付けて載せる。長い名前で記録が膨らむのを防ぐため。

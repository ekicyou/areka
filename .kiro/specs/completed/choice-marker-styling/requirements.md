# Requirements Document

## Project Description (Input)

- **困っている人**: 選択肢（`\q`）の見た目を台本やバルーンの定義で変えたい、ゴーストとバルーンの作者。
- **今の状況**: areka は `\f[cursor*]` 10 項目を受け取って保持するだけで、見た目を変えない。バルーンの descript.txt も、選択中の塗りの色と文字の色しか効かない。下線の形（`underline`・`square+underline`）は塗りに置き換わり、枠の線の色（`cursor.pen.color.*`）は使われず、非選択中の指定（`cursor.notselect.*`）は読まれない。
- **変えたいこと**: `\f[cursor*]` 10 項目が、descript の指定の上書きとして選択中・非選択中の両方で効くようにする。下線と枠を描き、`default` で descript の値へ戻す。詳細は同じフォルダの `brief.md` にある。

## Introduction

本書は、選択肢の印（選択肢マーカー）の見た目を、台本の `\f[cursor*]` 10 項目とバルーンの descript.txt の `cursor.*` で変えられるようにする。

```
\f[cursorstyle,underline]\f[cursorpencolor,0,255,0]\q[はい,OnYes]\n
\f[cursorstyle,default]\f[cursorpencolor,default]\q[いいえ,OnNo]
```

この台本では、「はい」にマウスを乗せると緑の下線が出る。「いいえ」にマウスを乗せると、バルーンの定義どおりの印が出る。今の areka は、どちらにもバルーンの定義の塗りだけを出す。

### 用語

- **選択中**: マウスが乗っている選択肢。**非選択中**はそれ以外の選択肢。
- **印**: 選択肢に重ねる見た目の一式。形状・塗りの色・線の色・文字の色・描画方法の 5 つからなる。
- **塗り**: 印の矩形の中の色（ukadoc の「矩形内の色」・brush）。**線**は矩形の枠と下線（pen）。
- **定義の値**: バルーンの descript.txt（面ごとの設定ファイルで上書きした後）の `cursor.*` と `cursor.notselect.*` から決まる印の値。書かれていない項目は、下の「値の決まり方」の表の値になる。
- **実行時の値**: `\f[cursor*]` が指定した値。
- **戻す操作**: `\f[default]`・`\f[disable]`・新しい台本の始まり。

### 正典（ukadoc）が決めていること

| 事柄 | 正典の記述 | 出どころ（ukadoc の id） |
|---|---|---|
| 形状の語 | `square`: 矩形を表示／`underline`: 下線を表示／`square+underline`: 矩形と下線を表示／`none`: 表示しない／`default`: バルーン設定の標準に戻る | `list/sakura-script/choice-marker/note-1` |
| 色の書き方 | `R,G,B`・`R%,G%,B%`・`#` の 16 進・色名・`default`・`disable`・`default.anchor`／`.anchornotselect`／`.anchorvisited`／`.cursor`／`.cursornotselect`／`.plain`。「いずれにも当てはまらない値…は無視される」 | 同上 |
| 色の `default` | 「指定した文字をその文字のデフォルト色に戻す。デフォルト色は、バルーンのdescript.txtに定義されたものなど(未定義時黒)」 | 同上 |
| 色の `default.plain`・`default.cursor`・`default.cursornotselect` | 「※選択肢・アンカーの文字の色に対してのみ指定可能」 | 同上 |
| 色の `disable` | 「無効表示用の色に設定できる」 | 同上 |
| 描画方法 | 「形状がsquareまたはsquare+underlineの場合のみ有効。Win32APIのSetROP2関数で使用できる全オペレータが指定可能。defaultでバルーン設定の標準に戻る」。「R2_」を含まない小文字の名前で書く | `…/choice-marker/f-cursormethod`・`…/f-cursornotselectmethod` |
| `copypen` | 「cursorbrushcolorの色がそのまま描画される」 | `…/choice-marker/f-cursormethod` |
| 線の色 | 「矩形枠および下線の色」 | `…/choice-marker/f-cursorpencolor`・`descript/balloon/descript-txt/cursor.pen.color.r` |
| descript の既定（選択中） | `cursor.style`＝`square`・`cursor.blendmethod`＝`notmaskpen`・`cursor.brush.color.*`＝127,127,0・`cursor.font.color.*`＝`font.color.*`・`cursor.pen.color.*`＝`cursor.font.color.*`、それもなければ `cursor.brush.color.*` | `descript/balloon/descript-txt/cursor.*` |
| descript の既定（非選択中） | `cursor.notselect.style`＝`none`・`cursor.notselect.brush.color.*`・`cursor.notselect.font.color.*`・`cursor.notselect.pen.color.*`＝どれも `font.color.*` | `descript/balloon/descript-txt/cursor.notselect.*` |
| 文字の色と描画方法 | `cursor.font.color.*` は「ラスタオペレーションコマンドが無い場合使用」 | `descript/balloon/descript-txt/cursor.font.color.r` |

descript の既定は、ukadoc が 2026-12-24 に SSP の実装（2.9.53）に合わせて書き直した後の値である。

正典には、非選択中の描画方法を descript で決める項目（`cursor.notselect.blendmethod`）が無い。

### 値の決まり方

印の値は項目ごとに、実行時の値、定義の値の順に見て、先に在る方を使う。定義に書かれていない項目の値は次のとおり（**太字**は正典と違うか、正典に無い areka の決め）。

| 項目 | 台本のキー | 選択中（書かれていないとき） | 非選択中（書かれていないとき） |
|---|---|---|---|
| 形状 | `cursorstyle`／`cursornotselectstyle` | `square` | `none`（印を出さない） |
| 塗りの色 | `cursorcolor`・`cursorbrushcolor`／`cursornotselectcolor`・`cursornotselectbrushcolor` | 127,127,0 | バルーンの普通の文字の色 |
| 文字の色 | `cursorfontcolor`／`cursornotselectfontcolor` | **その文字の元の色のまま**（決め 11） | **その文字の元の色のまま**（今と同じ・決め 2） |
| 線の色 | `cursorpencolor`／`cursornotselectpencolor` | 書かれた選択中の文字の色、それも無ければ選択中の塗りの色 | バルーンの普通の文字の色 |
| 描画方法 | `cursormethod`／`cursornotselectmethod` | **`none`**（決め 1） | `none` |

選択中の `cursor.*` が 1 つも書かれていないバルーンでは、今と同じ反転の印（塗り＝バルーンの文字の色・文字＝その補色）を選択中の定義の値とし、線の色は塗りと同じにする（枠が見た目に出ない）。実行時の値によって塗りの矩形を描かなくなるときは、文字の色を補色にせず、その文字の元の色のままにする（補色だけが残ると、背景に紛れて読めなくなる）。

### 今と変わる所（台本に `\f[cursor*]` が無くても変わるもの）

- 選択中の `cursor.*` を一部だけ書いたバルーンでは、書かれていない塗りの色が黒から 127,127,0 に、書かれていない文字の色が黒から元の色に変わる。色の一部の成分だけを書いたときも、残りの成分が正典の既定に変わる。検体と同梱のバルーンに、当てはまる物は無い。
- `cursor.style` が矩形の形で、線の色が塗りの色と違うバルーンでは、選択中の印に枠が出る。検体の `emo2`・`StayseeBalloon`・`claudia`・`bottle` と、同梱の `areka-balloon` が当てはまる。
- `cursor.style` に下線の形を書いたバルーンでは、下線が出る。`underline` では塗りが消える。
- `cursor.notselect.*` を書いたバルーンでは、非選択中の選択肢の見た目が変わる。検体の `claudia` は、非選択中の文字の色が定義の色になる。同梱のぱすたさんのバルーン `pasta_tategaki` は、枠と塗りが同じ色で、非選択中の文字も普通の文字と同じ色なので、普通の選択肢は変わらない。台本の `\f[color,…]` で色を付けた選択肢だけが、非選択中に定義の色になる（決め 7）。
- `cursor.style,none` と `cursor.font.color.*` を並べて書いたバルーンでは、選択中の文字の色が変わる（決め 6）。
- `cursor.blendmethod` に `black`・`white`・`notcopypen`・`nop` を書いたバルーンでは、塗りが変わる（決め 1）。
- 台本の `\f[color,default.cursornotselect]` は、今は選択中の文字の色になるが、非選択中の文字の色になる。
- `cursor.style,none` と `cursor.font.color.*` を並べて書いたバルーンでは、台本の `\f[color,default.cursor]` が、普通の文字の色でなく定義の色になる。

### areka の決め（2026-12-23 開発者の承認。1・2・11 は、書き直された ukadoc に合わせて 2026-12-31 に改めた）

`brief.md` と正典だけでは決まらず、要件の話し合いで決めたこと。

1. **描画方法の再現の範囲**: 描く先の色に依らない 5 つ（`black`・`white`・`copypen`・`notcopypen`・`nop`）だけを正典どおりに描き、残りの 11 は `none` と同じ描き方へ縮退して記録する。`anchor-style-canon` も同じ決めを使う。同梱の `areka-balloon` と検体の `bottle` は `cursor.blendmethod,mergepennot` を書いているので、縮退の側に入り、塗りと文字の色は今と変わらない。`mergepennot` は、白い地の上では計算の結果が塗りの色と同じになる。正典は `cursor.font.color.*` を「ラスタオペレーションコマンドが無い場合使用」と書くが、描画方法が在っても文字の色の指定を使う。描画方法が書かれていないときの正典の既定 `notmaskpen` も縮退の側の名前なので、`none` として描き、記録は残さない。（要件 4）
2. **非選択中の指定が無いとき**: 形状は正典どおり `none`、文字は元の色のままにする。正典の文字の色の既定は `font.color.*` で、色を付けていない選択肢では同じ色になる。台本の `\f[color,…]` で付けた色は残る。（要件 2）
3. **descript の非選択中の指定を範囲に入れる**: `\f[cursornotselect*,default]` の戻り先になるため。影の 8 行（`cursor.font.shadow*`・`cursor.notselect.font.shadow*`）は範囲に入れない。（要件 2）
4. **実行時の値が効く範囲**: `\f[cursor*]` より後に書いた選択肢だけに効き、表示済みの選択肢は変えない。1 つの台本の中で選択肢ごとに印を変えられる。（要件 1）
5. **アンカーのホバー**: 定義の値から決まる選択中の印を、選択肢と同じく使う。実行時の値と非選択中の値はアンカーに効かせない。（要件 6）
6. **形状が `none` でも文字の色は効く**: 検体の `claudia` が `cursor.notselect.style,none` と `cursor.notselect.font.color.*` を並べて書いているため。（要件 3）
7. **選択肢の文字の色の優先**: 印に文字の色が指定されていれば、台本の `\f[color,…]` より印の文字の色を優先する。（要件 3）
8. **`disable` の一括**: `\f[disable]` は、印を定義の値へ戻す（無効表示用の印は作らない）。（要件 1）
9. **縦書きの下線の側**: `\f[underline,1]` の下線の今の位置（列の左側）に合わせる。`brief.md` は列の右側と書くが、文字の下線は左に出ることが `doc/compat-architecture.md` に記録されている。（要件 3）
10. **既存のバルーンに枠が出る**: 正典どおり、線の色が塗りの色と違えば枠を出す。太さと位置は正典に無いので、画像の 1 画素・矩形の内側とする。（要件 3）
11. **選択中の文字の色が書かれていないときも、元の色のまま**: 決め 2 と同じ形にする。正典の既定は `font.color.*` で、違いが出るのは台本の `\f[color,…]` で色を付けた選択肢だけである。（要件 2）

## Boundary Context

- **In scope**:
  - `\f[cursor*]` 10 項目（キーの綴りは別名を含めて 12）を、項目ごとに定義の値の上書きとして効かせること。
  - descript の `cursor.style`・`cursor.pen.color.*`・`cursor.blendmethod` と、`cursor.notselect.*` のうち影を除く 10 項目を効かせること。
  - 枠と下線を描くこと。下線の形を塗りへ置き換える今の縮退と、その警告をなくすこと。
  - 描画方法の名前を受け取り、再現しない名前を記録つきで縮退させること。
  - 普通のバルーンと、シェルの中のバルーン（箱）の両方。横書きと縦書きの両方。
  - 網羅台帳と互換の記録の更新（実装のときに行う）。
- **Out of scope**:
  - 選択肢の選択・イベントの発火・当たり判定・時間切れ。
  - 選択肢の範囲を作るタグ（`\q`・`\__q`）の解釈。`\__q` は `range-choice-tag` が持つ。
  - アンカーの見た目の指定（`\f[anchor*]`・`anchor.*`）。`anchor-style-canon` が持つ。
  - 選択肢の文字の影（`cursor.font.shadow*`・`cursor.notselect.font.shadow*` の 8 行）。網羅台帳の持ち主は今は本 spec だが、影の描画は `text-align-shadow-canon` が作る。
  - マウスカーソルの画像（`cursor,ファイル名`・`mousecursor.*`）。
- **Adjacent expectations**:
  - `anchor-style-canon`: 本 spec が先に設計を `main` に入れるので、「定義の値と実行時の値の 2 段で印を決める形」と「描画方法の名前の扱い」は本 spec の決めを使う。
  - `text-decoration-canon`（完了）: `\f` の色の読み方、戻す操作、記録の出し方をそのまま使う。
  - `areka-P0-balloon-text-bugs`（完了）: 下線の位置と太さは、文字の下線と同じ決め方を使う。
  - `text-align-shadow-canon`: 影の 8 行を引き取るかどうかは未定（決め 3。次の棚卸へ報告する）。同 spec の `brief.md` が挙げる影は `font.shadow*` と `disable.font.shadow*` だけで、この 8 行を挙げていない。

## Requirements

### Requirement 1: 台本からの上書きと復帰

**Objective:** ゴーストの作者として、選択肢の印の見た目を台本で変え、バルーンの定義の見た目へ戻したい。場面ごとに選択肢を目立たせられるようにするためである。

#### Acceptance Criteria

1. When 台本が `\f[cursorstyle,…]`・`\f[cursorcolor,…]`・`\f[cursorbrushcolor,…]`・`\f[cursorfontcolor,…]`・`\f[cursorpencolor,…]`・`\f[cursormethod,…]` のどれかを正しい値で指定したとき, the areka の文字の層 shall その後に書かれた選択肢の、選択中の印の当該の項目だけを指定の値にする（線の色の指定が無いときの線の色は、文字の色の実行時の値ではなく定義の値に従う）。
2. When 台本が `\f[cursornotselectstyle,…]`・`\f[cursornotselectcolor,…]`・`\f[cursornotselectbrushcolor,…]`・`\f[cursornotselectfontcolor,…]`・`\f[cursornotselectpencolor,…]`・`\f[cursornotselectmethod,…]` のどれかを正しい値で指定したとき, the areka の文字の層 shall その後に書かれた選択肢の、非選択中の印の当該の項目だけを指定の値にする。
3. The areka の文字の層 shall `cursorcolor` と `cursorbrushcolor`、`cursornotselectcolor` と `cursornotselectbrushcolor` をそれぞれ同じ項目として扱い、後に書かれた方の値を使う。
4. When 1 つの項目に値 `default` が指定されたとき, the areka の文字の層 shall その項目の実行時の値を消し、以後の選択肢ではその項目を定義の値で描く。
5. When 戻す操作が行われたとき, the areka の文字の層 shall 10 項目すべての実行時の値を消す。
6. When 台本が `\c` で内容を消したとき, the areka の文字の層 shall 実行時の値を保つ。
7. When 選択肢より後に書かれた `\f[cursor*]` が効くとき, the areka の文字の層 shall 先に書かれたその選択肢の印を変えない。
8. The areka の文字の層 shall 実行時の値をスコープごとに持ち、あるスコープの `\f[cursor*]` で別のスコープの選択肢の印を変えない。箱での効く場所の分け方は、ほかの `\f` と同じにする。
9. When 選択肢の表示中にバルーンが替わったとき, the areka の文字の層 shall 表示済みの選択肢では、実行時の値がある項目は、指定したときに決まった値（語で書いた色は、そのとき決まった色）を保ち、ほかの項目は新しいバルーンの定義の値で描く。替わった後に足す選択肢では、語で書いた色を、ほかの `\f` と同じく新しい定義で決め直す。

### Requirement 2: バルーンの定義の値

**Objective:** バルーンの作者として、descript.txt に書いた選択肢の印の指定が、選択中と非選択中の両方で効いてほしい。SSP 用に作ったバルーンが、areka でも作者の意図した見た目になるようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall 選択中の印の定義の値を、`cursor.style`・`cursor.brush.color.*`・`cursor.pen.color.*`・`cursor.font.color.*`・`cursor.blendmethod` から決める。
2. The areka の文字の層 shall 非選択中の印の定義の値を、`cursor.notselect.style`・`cursor.notselect.brush.color.*`・`cursor.notselect.pen.color.*`・`cursor.notselect.font.color.*` から決める。
3. If 項目が書かれていないとき, then the areka の文字の層 shall その項目に「値の決まり方」の表の値を使う。
4. If 1 つの色の R・G・B のうち一部だけが書かれているとき, then the areka の文字の層 shall 書かれていない成分に、選択中の塗りの色では 127,127,0 の、非選択中の塗りの色と両方の状態の文字の色ではバルーンの普通の文字の色の、選択中の線の色では書かれた `cursor.font.color.*`（無ければ選択中の塗りの色）の、非選択中の線の色ではバルーンの普通の文字の色の、それぞれ同じ成分を使う。
5. Where バルーンが選択中の `cursor.*` を 1 つも書いていない, the areka の文字の層 shall 選択中の印を今と同じ反転の見た目で描く。ただし、実行時の値によって塗りの矩形を描かなくなるときは、文字をその元の色のままで描く。
6. When 面ごとの設定ファイルが `cursor.*` か `cursor.notselect.*` を書いているとき, the areka の文字の層 shall その面では、descript.txt の値より面ごとの設定ファイルの値を優先する。
7. If `cursor.style` か `cursor.notselect.style` の値が正典の 4 つ（大文字と小文字は区別しない）のどれでもないとき, then the areka の文字の層 shall その項目が書かれていないときの形状で描き、バルーンの名前と元の値を警告に残す。
8. While 台本とバルーンのどちらにも「今と変わる所」に当てはまる指定が無く、台本に `\f[cursor*]` も無い間, the areka の文字の層 shall 選択肢とアンカーの見た目を今と 1 画素も変えない。

### Requirement 3: 形状・線・文字の色

**Objective:** ゴーストとバルーンの作者として、矩形・下線・その両方・印なしの 4 つの形を、指定した色で出したい。押せる場所の見せ方をバルーンの絵に合わせられるようにするためである。

#### Acceptance Criteria

1. While 印の形状が `square` か `square+underline` である間, the areka の文字の層 shall 選択肢の範囲に、中を要件 4 の描画方法で塗った矩形と、線の色の枠を描く。
2. While 印の形状が `underline` か `square+underline` である間, the areka の文字の層 shall 選択肢の文字に、線の色の下線を引く。
3. While 印の形状が `underline` である間, the areka の文字の層 shall 塗りの矩形も枠も描かない。
4. While 印の形状が `none` である間, the areka の文字の層 shall 塗りの矩形も枠も下線も描かない。
5. The areka の文字の層 shall 印の下線を、`\f[underline,1]` の下線と同じ位置と太さで引く（横書きは文字の下、縦書きは今と同じ列の左側・決め 9）。
6. If 選択肢の文字に作者の `\f[underline,1]` の下線と印の下線の両方があるとき, then the areka の文字の層 shall 下線を 1 本だけ、線の色で引く。
7. When 印の文字の色が「その文字の元の色のまま」以外に決まるとき, the areka の文字の層 shall 形状に関わらず、選択肢の文字をその色で描き、台本の `\f[color,…]` の色より優先する。
8. The areka の文字の層 shall 枠を、選択肢の矩形の内側に、バルーンの画像の 1 画素の太さで描く。線の色が矩形の中を塗った色と同じときは、枠を描かない。
9. When 1 つの選択肢が 2 行以上に折り返されたとき, the areka の文字の層 shall 行ごとに印を描く。
10. When 1 つの行に 2 つ以上の選択肢が並んだとき, the areka の文字の層 shall 選択肢ごとに、その選択肢の値と状態で印を描く。
11. While 選択肢の文字が 1 字ずつ表示されている途中である間, the areka の文字の層 shall まだ見えていない文字の所に印を描かない。文字がフェードで濃くなる途中では、塗り・枠・下線を文字と同じ濃さで描く。文字に動きが在っても、塗りと枠は動かさない。
12. When マウスが選択肢に乗るか離れたとき, the areka の文字の層 shall その選択肢の印を選択中と非選択中の間で切り替え、前の印を画面に残さない。
13. While 選択肢が済んでいる（押した後か、トークが終わった後の）間, the areka の文字の層 shall その選択肢を非選択中の印で描く。
14. The areka の文字の層 shall 印の形状によって、選択肢を押せる範囲と文字の配置を変えない。

### Requirement 4: 描画方法

**Objective:** ゴーストとバルーンの作者として、`cursormethod` と `cursor.blendmethod` に書いた正しい名前が誤りとして扱われず、再現できないときはそれが分かるようにしたい。見た目が SSP と違う理由をログで突き止められるようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall 描画方法の名前として、SetROP2 の 16 個（`black`・`notmergepen`・`masknotpen`・`notcopypen`・`maskpennot`・`not`・`xorpen`・`notmaskpen`・`maskpen`・`notxorpen`・`nop`・`mergenotpen`・`copypen`・`mergepennot`・`mergepen`・`white`）と `none` を、台本と descript の両方で受け取る。
2. While 描画方法が `none` か `copypen` である間, the areka の文字の層 shall 矩形の中を塗りの色のまま塗る。
3. While 描画方法が `black`・`white`・`notcopypen`・`nop` のどれかである間, the areka の文字の層 shall 矩形の中を、それぞれ黒で塗る・白で塗る・塗りの色の各成分を反転した色で塗る・塗らない。
4. While 描画方法が要件 4.2 と 4.3 に無い 11 個のどれかである間, the areka の文字の層 shall `none` と同じ描き方をする。
5. When 要件 4.4 の縮退に当たる名前をバルーンの定義から受け取ったとき, the areka の文字の層 shall 形状に関わらず、バルーンの名前と描画方法の名前を警告に残し、同じ値の間はくり返さない。
6. When 要件 4.4 の縮退に当たる名前を台本から受け取ったとき, the areka の文字の層 shall 形状に関わらず、スコープ・キー・描画方法の名前を警告に残し、同じ台本の同じ指定ではくり返さない。
7. While 印の形状が `underline` か `none` である間, the areka の文字の層 shall 描画方法を見た目に使わない。
8. The areka の文字の層 shall 描画方法を矩形の中だけに使い、枠・下線・文字の色を変えない。
9. If `cursor.blendmethod` の値が要件 4.1 のどの名前でもない（大文字と小文字は区別しない）とき, then the areka の文字の層 shall `none` として描き、バルーンの名前と元の値を警告に残す。

### Requirement 5: 台本の値の読み方と誤り

**Objective:** ゴーストの作者として、値の書き方がほかの `\f` と同じであり、書き間違えたときに理由が分かるようにしたい。1 か所の誤りで台本の残りが崩れないようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall 色の 8 つのキー（別名を含む）の値を、`\f[color,…]` と同じ書き方（`R,G,B`・`R%,G%,B%`・`#` の 16 進・色名・語）で受け取る。
2. When 色の値が `disable` のとき, the areka の文字の層 shall `\f[color,disable]` と同じ無効表示用の色を使う。
3. When 文字の色の 2 つのキーの値が `default.plain` のとき, the areka の文字の層 shall バルーンの普通の文字の既定の色を使う。
4. When 文字の色の 2 つのキーの値が `default.cursor` のとき, the areka の文字の層 shall 選択中の文字の色の定義の値を使い、定義の値が「その文字の元の色のまま」ならバルーンの普通の文字の既定の色を使う。
5. When 文字の色の 2 つのキーの値が `default.cursornotselect` のとき, the areka の文字の層 shall 非選択中の文字の色の定義の値を使い、定義に書かれていなければバルーンの普通の文字の既定の色を使う。この扱いは `\f[color,default.cursornotselect]` にも当てはめる。
6. When 色の値が `default.anchor`・`default.anchornotselect`・`default.anchorvisited` のどれかのとき, the areka の文字の層 shall `\f[color,…]` に同じ値を書いたときと同じ色を使い、同じ警告を残す。
7. The areka の文字の層 shall `cursorstyle`・`cursornotselectstyle`・`cursormethod`・`cursornotselectmethod` の値を、小文字の完全一致で読む。
8. If `\f[cursor*]` の値が無い・多い・読めないとき、または塗りか線の色に `default.plain`・`default.cursor`・`default.cursornotselect` が書かれたとき, then the areka の文字の層 shall その項目の値を変えず、キー・値・理由を警告に残し、台本の再生を続ける。
9. When 開発者が `\f[cursor*]` を含む台本を `check_script` で調べたとき, the areka shall 正しいキーを「効かない」と診断しない。

### Requirement 6: アンカー・箱・ほかの表示との関係

**Objective:** 利用者として、選択肢の印が増えても、アンカーと箱の見え方が食い違わないようにしたい。押せる所をどのバルーンでも同じ見方で見分けられるようにするためである。

#### Acceptance Criteria

1. When マウスがアンカーに乗ったとき, the areka の文字の層 shall 選択中の印の定義の値で強調を描く。
2. The areka の文字の層 shall `\f[cursor*]` の実行時の値と、非選択中の印の値を、アンカーに使わない。
3. While マウスがアンカーに乗っていない間, the areka の文字の層 shall アンカーの見た目を今のまま保つ。
4. If 選択中の印の下線とアンカーの下線が同じ文字に重なるとき, then the areka の文字の層 shall 下線を 1 本だけ、選択中の印の線の色で引く。
5. The areka の文字の層 shall 要件 1〜5 を、普通のバルーンと箱の両方で同じ結果にする。
6. The areka の文字の層 shall 要件 1〜5 を、横書きと縦書きの両方で満たす。

### Requirement 7: 決定論テストと記録

**Objective:** 開発者として、印の決まり方と描かれた結果を実機なしで確かめ、互換の状態を台帳で読めるようにしたい。後から見た目が変わったときに、テストで気づけるようにするためである。

#### Acceptance Criteria

1. The 決定論テスト shall 10 項目のそれぞれについて、定義の値の有無・実行時の値の有無・`default` での復帰の組み合わせを確かめる。
2. The 決定論テスト shall 4 つの形状について、選択中と非選択中、横書きと縦書きの描画結果（塗り・枠・下線の位置と色）を確かめる。
3. The 決定論テスト shall 描画方法の 17 個の名前すべてについて、描く色と、縮退の警告の有無を確かめる。
4. The 決定論テスト shall 要件 2.8 の条件で、描画結果が、変更の前に記録した描画結果と一致することを確かめる。
5. When 実装が終わったとき, the 網羅台帳 shall `\f[cursor*]` の 10 行と、descript の `cursor.*`・`cursor.notselect.*` の影を除く 21 行の状態と備考を、実際の動きに合わせて示す。
6. When 実装が終わったとき, the 互換の記録 shall 正典に無い areka の決め（「areka の決め」の各項）を示す。
7. The areka の文字の層 shall 下線の形を塗りへ置き換えたことの警告を出さず、残る縮退の警告に「M1 未対応」の語を使わない。

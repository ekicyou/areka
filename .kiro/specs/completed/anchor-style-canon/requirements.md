# Requirements Document

## Project Description (Input)

- **困っている人**: アンカー（`\_a`・本文中の押せるリンク）の見た目を台本やバルーンの定義で変えたい、ゴーストとバルーンの作者。
- **今の状況**: areka は `\f[anchor*]` と `\f[anchor.font.color]` を受け取って保持するだけで、見た目を変えない。バルーンの descript.txt の `anchor.*` は読まない。アンカーは、マウスが乗っていなければ下線、乗れば選択肢と同じ強調の 1 種類だけで出る。押したことのあるアンカーも見分けられない。
- **変えたいこと**: 選択中・非選択中・訪問済みの 3 つの状態ごとに、台本と descript の指定を効かせる。一度押したアンカーを訪問済みの見た目にする。詳細は同じフォルダの `brief.md` にある。

## Introduction

本書は、アンカーの見た目を、台本の `\f[anchor*]` 15 項目と `\f[anchor.font.color]`、バルーンの descript.txt の `anchor.*` で変えられるようにする。

```
\f[anchornotselectstyle,underline]\f[anchornotselectpencolor,0,128,0]\_a[Hint]ヒント\_aを見る？\n
\f[anchor.font.color,red]\_a[Help]使い方\_a
```

この台本では、「ヒント」に緑の下線が出て、「使い方」の文字が赤くなる。今の areka は、どちらにも文字の色の下線だけを出す。

見た目の決め方の多くは `choice-marker-styling`（選択肢の印）と同じである。同 spec が決めたことは作り直さずに使い、本書にはアンカーで違う所を書く。使い回す決めは「`choice-marker-styling` から使うもの」にまとめた。

### 用語

- **選択中**: マウスが乗っているアンカー。
- **訪問済み**: 利用者が押したことのある飛び先（下の「同じ飛び先」）のアンカーで、マウスが乗っていないもの。
- **非選択中**: 選択中でも訪問済みでもないアンカー。
- **同じ飛び先**: `\_a` の ID と、続く引数がすべて同じもの。
- **印**: アンカーに重ねる見た目の一式。形状・塗りの色・線の色・文字の色・描画方法の 5 つからなる。塗りは矩形の中の色（brush）、線は矩形の枠と下線（pen）を指す。
- **定義の値**: バルーンの descript.txt（面ごとの設定ファイルで上書きした後）から決まる印の値。書かれていない項目は「値の決まり方」の表の値になる。
- **実行時の値**: `\f[anchor*]` と `\f[anchor.font.color]` が指定した値。
- **アンカーの指定が無いバルーン**: `anchor.*` のうち、影を除く 31 項目を 1 つも書いていないバルーン。
- **戻す操作**: `\f[default]`・`\f[disable]`・新しい台本の始まり。

### 正典（ukadoc）が決めていること

2026-12-30 に ukadoc の本文を引いて確かめた。

| 事柄 | 正典の記述 | 出どころ（ukadoc の id） |
|---|---|---|
| 状態 | 「選択中アンカーの形状を変更」「非選択中アンカーの形状を変更」「訪問済みアンカーの形状を変更」。塗り・線・文字の色と描画方法も同じ 3 つに分かれる | `list/sakura-script/choice-marker/f-anchorstyle`・`…/f-anchornotselectstyle`・`…/f-anchorvisitedstyle` ほか |
| 形状と色の書き方 | 選択肢の印と同じ補足を使う | `list/sakura-script/choice-marker/note-1` |
| 色の `default.anchor`・`default.anchornotselect`・`default.anchorvisited` | それぞれ「選択時のアンカー」「非選択時のアンカー」「訪問済みのアンカー」の「デフォルト文字色に変更」。「通常文字列に使用可能になった」 | 同上 |
| 色の `default.cursor`・`default.cursornotselect`・`default.plain` | 「※選択肢・アンカーの文字の色に対してのみ指定可能」 | 同上 |
| 描画方法 | 「形状がsquareまたはsquare+underlineの場合のみ有効。Win32APIのSetROP2関数で使用できる全オペレータが指定可能。defaultでバルーン設定の標準に戻る」 | `…/f-anchormethod`・`…/f-anchornotselectmethod`・`…/f-anchorvisitedmethod` |
| `\f[anchor.font.color]` | 「アンカー文字色を変更」。例は「色変え前のアンカー」「色変え後のアンカー」 | `list/sakura-script/font/f-anchor.font.color` |
| descript の描画方法 | `anchor.blendmethod` の 1 つだけで、「アンカーのラスタオペレーションコマンド」と書く。既定は `none` | `descript/balloon/descript-txt/anchor.blendmethod` |
| 文字の色と描画方法 | `anchor.notselect.font.color.*` は「ラスタオペレーションコマンドが無い場合使用」 | `…/anchor.notselect.font.color.r` |

descript の項目が書かれていないときの正典の値は次のとおり。

| 項目 | 選択中（`anchor.*`） | 非選択中（`anchor.notselect.*`） | 訪問済み（`anchor.visited.*`） |
|---|---|---|---|
| 形状 | `underline` | `none` | `none` |
| 塗りの色 | 「font.color.rの値」 | 「anchor.brush.color.rの値、それもなければfont.color.rの値」 | 「font.color.rの値」 |
| 文字の色 | 「font.color.rの値」 | 「anchor.font.color.rの値、それもなければfont.color.rの値」 | 「（anchor.font.color.r×2＋font.color.r）÷3。anchor.font.colorの指定がなければ、その分は0として計算する」 |
| 線の色 | 「anchor.font.color.rの値、それもなければcursor.pen.color.rの値」 | 「anchor.pen.color.rの値、それもなければanchor.notselect.font.color.rの値」 | 「anchor.visited.font.color.rの値」 |

正典が書いていないことは次のとおり。

- 訪問済みになる時と、いつまで覚えるか。何をもって同じアンカーとみなすか。
- 訪問済みのアンカーにマウスが乗ったとき、選択中と訪問済みのどちらで描くか。
- `anchor.blendmethod` が 3 つの状態のどれに効くか。
- `\f[anchor.font.color]` がどの状態に効くか。
- 縦書きで下線を引く側、枠と下線の太さ、÷3 の端数の扱い。

### 値の決まり方

印の値は項目ごとに、実行時の値、定義の値の順に見て、先に在る方を使う。定義に書かれていない項目の値は次のとおり（**太字**は正典と違うか、正典に無い areka の決め）。「在れば」は、バルーンに書かれていることを指す。

| 項目 | 台本のキー | 選択中 | 非選択中 | 訪問済み |
|---|---|---|---|---|
| 形状 | `anchorstyle`／`anchornotselectstyle`／`anchorvisitedstyle` | `underline` | `none` | `none` |
| 塗りの色 | `anchorcolor`・`anchorbrushcolor`／`anchornotselectcolor`・`anchornotselectbrushcolor`／`anchorvisitedcolor`・`anchorvisitedbrushcolor` | バルーンの普通の文字の色 | `anchor.brush.color.*` が在ればその値、無ければ普通の文字の色 | 普通の文字の色 |
| 文字の色 | `anchorfontcolor`／`anchornotselectfontcolor`／`anchorvisitedfontcolor`（と `anchor.font.color`） | **その文字の元の色のまま**（決め 4） | `anchor.font.color.*` が在ればその値、無ければ**その文字の元の色のまま**（決め 4） | （`anchor.font.color.*`×2＋普通の文字の色）÷3。`anchor.font.color.*` が無ければその分は 0。**端数は切り捨てる** |
| 線の色 | `anchorpencolor`／`anchornotselectpencolor`／`anchorvisitedpencolor` | `anchor.font.color.*` が在ればその値、無ければ選択肢の選択中の印の線の色（定義の値） | `anchor.pen.color.*` が在ればその値、無ければ非選択中の文字の色 | 訪問済みの文字の色 |
| 描画方法 | `anchormethod`／`anchornotselectmethod`／`anchorvisitedmethod` | `none` | **選択中の定義の値と同じ**（決め 7） | **選択中の定義の値と同じ**（決め 7） |

アンカーの指定が無いバルーンでは、上の表でなく、今と同じ見た目を定義の値にする（決め 1）。

- 選択中: 選択肢の選択中の印の定義の値。その形状に下線が無ければ、文字と同じ色の下線を足す（今は、マウスが乗っている間も下線が残るため）。台本が `\f[anchor.font.color,…]` を指定したときは、文字と、足した下線がその色になる。選択肢の印から来た塗り・枠・下線の色は変えない。
- 非選択中と訪問済み: 形状は `underline`、文字はその文字の元の色のまま、線は文字と同じ色（1 つの範囲に色の違う文字が在れば、文字ごとにその色）、塗りの色は普通の文字の色、描画方法は `none`。台本が `\f[anchor.font.color,…]` を指定したときは、どちらの文字と線もその色になる。

### 今と変わる所（台本に `\f[anchor*]` と `\f[anchor.font.color]` が無くても変わるもの）

- `anchor.font.color.*` を書いて `anchor.notselect.style` を書いていないバルーンでは、アンカーの文字がその色になり、マウスが乗っていないときの下線が消える。マウスが乗ると、選択肢と同じ矩形の強調でなく、下線が出る。検体の `emo2` と `StayseeBalloon` が当てはまる。
- `anchor.*` を 3 つの状態とも書いたバルーンでは、状態ごとの色と下線になる。検体の `claudia` では、下線の形はどの状態でも同じで、文字と線の色が変わる。
- アンカーの指定があるバルーンでは、押したアンカーの見た目が変わる。
- 台本の `\f[color,default.anchor]`・`default.anchornotselect`・`default.anchorvisited` は、今は普通の文字の色になるが、定義のアンカーの文字の色になる。

同梱の `areka-balloon` と検体の `bottle` は `anchor.*` を書いていないので、変わらない。

### `choice-marker-styling` から使うもの

次の決めは同 spec のとおりにし、本書では決め直さない。同 spec の要件の番号をかっこに書く。

- 定義の値の上に実行時の値を項目ごとに重ねる形、`default` と戻す操作、`\c`、スコープと箱の分け方、バルーンが替わったときの扱い（要件 1）。
- 色の一部だけが書かれたときの成分ごとの決め方、面ごとの設定ファイルの優先、知らない形状の扱い（要件 2.4・2.6・2.7）。
- 矩形・枠・下線の位置と太さ、下線を 1 本にすること、折り返しと途中の表示（要件 3）。
- 描画方法の 17 個の名前と、再現する 5 つ、残る 11 個の縮退と記録（要件 4）。
- 値の書き方、誤りの記録（要件 5）。

### areka の決め（2026-12-30 承認）

`brief.md` と正典だけでは決まらず、要件の話し合いで決めたこと。開発者が任せた `/kiro-wave` の親セッションが、推奨案で承認した。

1. **アンカーの指定が無いバルーンは今の見た目のまま**: 正典の既定は、選択中が `underline`、非選択中が `none` である。そのまま使うと、`anchor.*` を書いていないバルーンでは、アンカーがほかの文字と見分けられなくなる。そこで、1 項目も書いていないバルーンだけは、開発者が 2026-10-10 に認めた見た目（`doc/anchor-compat.md` の 2.1 の 8）を保つ。1 項目でも書いたバルーンには正典の既定を使う。選択肢の反転の印（`choice-marker-styling` の要件 2.5）と同じ分け方である。`anchor.blendmethod` だけを書いたバルーンも「書いた」に数える。このバルーンでの `default.anchor` ほか 2 つの色の語は、普通の文字の色にする（選択肢の選択中の文字の色を使うと、矩形の無い所で読めない）。（要件 2・6）
2. **訪問済みを覚える期間**: ゴーストが起きている間ずっと覚え、ゴーストが終わるか別のゴーストに替わると忘れる。ファイルには残さない。押すとたいてい次の台詞に替わるので、表示中の台詞の間だけ覚える形では、訪問済みの見た目がほとんど出ない。（要件 3）
3. **訪問済みの見分け方**: ID と続く引数がすべて同じなら、同じ飛び先とみなす。正典の例（`\_a[OnHint,0]` と `\_a[OnHint,1]`）のように、引数だけが違うアンカーは別の話へ進むためである。文字・スコープ・バルーンの違いは見ない。（要件 3）
4. **文字の色が書かれていないとき**: 選択中と非選択中では、正典の「普通の文字の色」でなく、その文字の元の色のままにする。台本の `\f[color,…]` で色を付けたアンカーが今と同じ色で出る。`choice-marker-styling` の決め 2 と同じ。（要件 2）
5. **塗りと文字が同じ色になるとき**: 正典の既定では、塗りの色も文字の色も普通の文字の色になり、`anchor.style,square` だけを書いたバルーンで文字が読めない。文字の色を台本もバルーンも指定しておらず、塗った色と同じになるときは、塗った色の補色で文字を描く。訪問済みの式で決まった色も、指定が無いときに含める。（要件 4）
6. **選択中と訪問済みが重なるとき**: 選択中で描く。押せる所にマウスが乗ったことを、いつも同じ見た目で伝えるためである。（要件 3）
7. **`anchor.blendmethod` の効く範囲**: 3 つの状態すべてに効かせる。正典は「選択中アンカーの」でなく「アンカーの」と書き、非選択中の文字の色の説明でもラスタオペレーションコマンドに触れているためである。選択肢の側は非選択中に効かせないので、そこは違う。（要件 2・5）
8. **`\f[anchor.font.color]` の効く範囲**: 選択中と非選択中の文字の色を変える。`anchor.font.color.*` をもとに決まる線の色と訪問済みの文字の色も、この色から決め直す。状態ごとのキー（`anchorfontcolor` ほか）があれば、書いた順に関わらずそちらを優先する。（要件 1）
9. **実行時の値が効く範囲**: `\f[anchor*]` より後に開いたアンカーだけに効く。表示済みのアンカーと、開いている途中のアンカーは変えない。`choice-marker-styling` の決め 4 と同じ。（要件 1）
10. **文字の色の優先**: 印の文字の色が決まっていれば、範囲の外と中のどちらに書いた `\f[color,…]` よりも優先する。`choice-marker-styling` の決め 7 と同じ。（要件 4）
11. **縦書きの下線の側**: `\f[underline,1]` の今の位置（列の左側）に合わせる。`brief.md` は列の右側と書くが、`choice-marker-styling` の決め 9 と同じにする。（要件 4）
12. **影の 12 行を範囲に入れない**: `anchor.font.shadow*`・`anchor.notselect.font.shadow*`・`anchor.visited.font.shadow*` は、影の描き方を作る `text-align-shadow-canon` へ渡す。選択肢の影の 8 行と同じ扱いである。（Boundary Context）

## Boundary Context

- **In scope**:
  - `\f[anchor*]` 15 項目（別名を含めて 18 のキー）と `\f[anchor.font.color]` を、定義の値の上書きとして効かせること。網羅台帳の 16 行に当たる。
  - descript の `anchor.*` のうち、影を除く 31 項目を効かせること（`anchor.blendmethod` と、3 つの状態ごとの `style`・`brush.color.*`・`pen.color.*`・`font.color.*`）。
  - 押したアンカーの飛び先を覚え、訪問済みの見た目で描くこと。
  - `default.anchor`・`default.anchornotselect`・`default.anchorvisited` を、定義のアンカーの文字の色にすること。
  - 普通のバルーンと、シェルの中のバルーン（箱）の両方。横書きと縦書きの両方。
  - 網羅台帳と互換の記録の更新（実装のときに行う）。
- **Out of scope**:
  - アンカーの読み取り・範囲・当たり判定・クリック・イベントの送出（`areka-P0-anchor-tag-canon` で完了）。変えない。
  - 選択肢の印（`\f[cursor*]`・`cursor.*`）。`choice-marker-styling` が持つ。
  - アンカーの文字の影の 12 行（決め 12）。
  - 描画方法のうち、`choice-marker-styling` が再現しないと決めた 11 個の再現。
  - 訪問済みの記録を、ゴーストの再起動の後まで残すこと。訪問済みかどうかをゴーストへ知らせること。
  - 縦書きの下線を列の右側へ移すこと。
- **Adjacent expectations**:
  - `choice-marker-styling`: 先に実装が着地していること。本 spec は、印の値の重ね方・矩形と枠と下線の描き方・描画方法の名前の扱いを使い、同じものを 2 つ作らない。同 spec の要件 6.1〜6.3（アンカーは選択肢の選択中の印を使い、ほかは今のまま）は、本 spec の着地でアンカーの指定が無いバルーンだけに残る。同 spec の要件 5.6（アンカーの色の語を普通の色で代えて警告する）も、本 spec の着地で無くなる。
  - `text-align-shadow-canon`: 影の 12 行を引き取る。同 spec の `brief.md` は、まだこの 12 行を挙げていない。
  - `range-choice-tag`: `\__q` の範囲は選択肢であり、本 spec の印は使わない。
  - `areka-P0-anchor-tag-canon`（完了）: 既定の見た目（`doc/anchor-compat.md` の 2.1 の 8）と、範囲の中の `\f[underline,false]` の扱い（同 9）を、本 spec の決めで置き換える。

### 網羅台帳の持ち物（59 行）の分け方

| 台帳 | 行 | 数 | 扱い |
|---|---|---:|---|
| さくらスクリプト | `\f[anchorstyle]`・`\f[anchorcolor]`（別名 `anchorbrushcolor`）・`\f[anchorfontcolor]`・`\f[anchorpencolor]`・`\f[anchormethod]` | 5 | 本 spec |
| さくらスクリプト | `\f[anchornotselectstyle]`・`\f[anchornotselectcolor]`（別名 `anchornotselectbrushcolor`）・`\f[anchornotselectfontcolor]`・`\f[anchornotselectpencolor]`・`\f[anchornotselectmethod]` | 5 | 本 spec |
| さくらスクリプト | `\f[anchorvisitedstyle]`・`\f[anchorvisitedcolor]`（別名 `anchorvisitedbrushcolor`）・`\f[anchorvisitedfontcolor]`・`\f[anchorvisitedpencolor]`・`\f[anchorvisitedmethod]` | 5 | 本 spec |
| さくらスクリプト | `\f[anchor.font.color]` | 1 | 本 spec |
| descript | `anchor.blendmethod` | 1 | 本 spec |
| descript | `anchor.style`・`anchor.notselect.style`・`anchor.visited.style` | 3 | 本 spec |
| descript | `anchor.brush.color.r/g/b`・`anchor.notselect.brush.color.r/g/b`・`anchor.visited.brush.color.r/g/b` | 9 | 本 spec |
| descript | `anchor.pen.color.r/g/b`・`anchor.notselect.pen.color.r/g/b`・`anchor.visited.pen.color.r/g/b` | 9 | 本 spec |
| descript | `anchor.font.color.r/g/b`・`anchor.notselect.font.color.r/g/b`・`anchor.visited.font.color.r/g/b` | 9 | 本 spec |
| descript | `anchor.font.shadowcolor.r/g/b`・`anchor.notselect.font.shadowcolor.r/g/b`・`anchor.visited.font.shadowcolor.r/g/b` | 9 | `text-align-shadow-canon` へ渡す |
| descript | `anchor.font.shadowstyle`・`anchor.notselect.font.shadowstyle`・`anchor.visited.font.shadowstyle` | 3 | `text-align-shadow-canon` へ渡す |

## Requirements

### Requirement 1: 台本からの上書きと復帰

**Objective:** ゴーストの作者として、アンカーの見た目を状態ごとに台本で変え、バルーンの定義の見た目へ戻したい。場面に合わせてリンクを目立たせたり、控えめにしたりできるようにするためである。

#### Acceptance Criteria

1. When 台本が `\f[anchorstyle,…]`・`\f[anchorcolor,…]`・`\f[anchorbrushcolor,…]`・`\f[anchorfontcolor,…]`・`\f[anchorpencolor,…]`・`\f[anchormethod,…]` のどれかを正しい値で指定したとき, the areka の文字の層 shall その後に開いたアンカーの、選択中の印の当該の項目だけを指定の値にする。
2. When 台本が `anchornotselect` で始まる 6 つのキー（`style`・`color`・`brushcolor`・`fontcolor`・`pencolor`・`method`）のどれかを正しい値で指定したとき, the areka の文字の層 shall その後に開いたアンカーの、非選択中の印の当該の項目だけを指定の値にする。
3. When 台本が `anchorvisited` で始まる 6 つのキー（`style`・`color`・`brushcolor`・`fontcolor`・`pencolor`・`method`）のどれかを正しい値で指定したとき, the areka の文字の層 shall その後に開いたアンカーの、訪問済みの印の当該の項目だけを指定の値にする。
4. The areka の文字の層 shall 3 つの状態のそれぞれで、`color` と `brushcolor` で終わる 2 つのキーを同じ項目として扱い、後に書かれた方の値を使う。
5. When 台本が `\f[anchor.font.color,…]` を正しい値で指定したとき, the areka の文字の層 shall その後に開いたアンカーの、選択中と非選択中の文字の色を指定の色にし、「値の決まり方」の表が `anchor.font.color.*` を引く所でもこの色を使う。線の色の指定が無い非選択中の線の色も、この色にする（状態ごとの文字の色のキーでは、線の色を変えない）。
6. While `\f[anchor.font.color]` と、状態ごとの文字の色のキー（`anchorfontcolor`・`anchornotselectfontcolor`・`anchorvisitedfontcolor`）の両方に実行時の値がある間, the areka の文字の層 shall 書かれた順に関わらず、その状態では状態ごとのキーの色を使う。
7. If `anchor.visited.font.color.*` の R・G・B のどれかが定義に書かれているとき, then the areka の文字の層 shall `\f[anchor.font.color]` によって訪問済みの文字の色を変えない。
8. When 1 つの項目に値 `default` が指定されたとき, the areka の文字の層 shall その項目の実行時の値だけを消し、以後のアンカーではその項目を、残る実行時の値と定義の値から決める。
9. When 戻す操作が行われたとき, the areka の文字の層 shall 15 項目と `\f[anchor.font.color]` の実行時の値をすべて消す。
10. When 台本が `\c` で内容を消したとき, the areka の文字の層 shall 実行時の値を保つ。
11. When アンカーが開いた後に `\f[anchor*]` か `\f[anchor.font.color]` が書かれたとき, the areka の文字の層 shall そのアンカーの印を、範囲が閉じる前でも後でも変えない。
12. The areka の文字の層 shall 実行時の値をスコープごとに持ち、あるスコープの指定で別のスコープのアンカーの印を変えない。箱での効く場所の分け方は、ほかの `\f` と同じにする。
13. The areka の文字の層 shall `\f[anchor*]` と `\f[anchor.font.color]` の実行時の値で、選択肢の印を変えない。
14. When アンカーの表示中にバルーンが替わったとき, the areka の文字の層 shall 表示済みのアンカーでは、実行時の値がある項目は指定したときに決まった値を保ち、ほかの項目は新しいバルーンの定義の値で描く。

### Requirement 2: バルーンの定義の値

**Objective:** バルーンの作者として、descript.txt に書いたアンカーの指定が 3 つの状態で効いてほしい。SSP 用に作ったバルーンが、areka でも作者の意図した見た目になるようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall 選択中の印の定義の値を、`anchor.style`・`anchor.brush.color.*`・`anchor.pen.color.*`・`anchor.font.color.*`・`anchor.blendmethod` から決める。
2. The areka の文字の層 shall 非選択中の印の定義の値を、`anchor.notselect.style`・`anchor.notselect.brush.color.*`・`anchor.notselect.pen.color.*`・`anchor.notselect.font.color.*`・`anchor.blendmethod` から決める。
3. The areka の文字の層 shall 訪問済みの印の定義の値を、`anchor.visited.style`・`anchor.visited.brush.color.*`・`anchor.visited.pen.color.*`・`anchor.visited.font.color.*`・`anchor.blendmethod` から決める。
4. If 項目が書かれていないとき, then the areka の文字の層 shall その項目に「値の決まり方」の表の値を使う。
5. If 1 つの色の R・G・B のうち一部だけが書かれているとき, then the areka の文字の層 shall 書かれていない成分に、その項目が書かれていないときに使う色の同じ成分を使い、その色が「その文字の元の色のまま」なら普通の文字の色の成分を使う。訪問済みの文字の色の式では、`anchor.font.color.*` の書かれていない成分を 0 とする。
6. Where バルーンにアンカーの指定が無い, the areka の文字の層 shall 「値の決まり方」の下に書いた、今と同じ見た目を定義の値にする。
7. When 面ごとの設定ファイルが `anchor.*` を書いているとき, the areka の文字の層 shall その面では、descript.txt の値より面ごとの設定ファイルの値を優先する。
8. If `anchor.style`・`anchor.notselect.style`・`anchor.visited.style` の値が正典の 4 つ（大文字と小文字は区別しない）のどれでもないとき, then the areka の文字の層 shall その項目が書かれていないときの形状で描き、バルーンの名前・キー・元の値を警告に残す。
9. While バルーンにアンカーの指定が無く、台本にも `\f[anchor*]`・`\f[anchor.font.color]`・アンカーの色の語（`default.anchor` ほか 2 つ）が無い間, the areka の文字の層 shall アンカーとほかの文字の見た目を、アンカーを押す前も後も、本 spec の実装の前と 1 画素も変えない（例外は、要件 4.13 の場合と、並行する流れの `\s` で箱へ移る、まだ現れていないアンカーの字の場合の 2 つだけとする。後の場合は、アンカーでない字と同じく、箱の書体と大きさで描く）。

### Requirement 3: 状態の選び方と訪問済み

**Objective:** 利用者として、押したことのあるリンクと、まだ押していないリンクを見分けたい。同じ話を何度も開かずに、読んでいない話を選べるようにするためである。

#### Acceptance Criteria

1. While マウスがアンカーに乗っている間, the areka の文字の層 shall 訪問済みかどうかに関わらず、そのアンカーを選択中の印で描く。
2. While マウスが乗っていないアンカーの飛び先が、覚えている飛び先と同じである間, the areka の文字の層 shall そのアンカーを訪問済みの印で描く。
3. While マウスが乗っていないアンカーの飛び先が、覚えている飛び先のどれとも違う間, the areka の文字の層 shall そのアンカーを非選択中の印で描く。
4. When 利用者がアンカーを左ボタンで押し、それがアンカーの選択になったとき, the areka shall ゴーストが何を返すか、何も返さないかに関わらず、その飛び先を訪問済みとして覚える。
5. The areka shall ID と続く引数がすべて（並びと綴りを含めて）同じアンカーだけを、同じ飛び先とみなす。
6. When 飛び先が訪問済みになったとき, the areka の文字の層 shall 表示中の同じ飛び先のアンカーを、スコープ・普通のバルーン・箱の違いに関わらず、訪問済みとして扱う。
7. While 同じゴーストが起きている間, the areka shall 台詞・バルーン・シェルが替わっても、SHIORI だけを読み直しても、`\c` や戻す操作があっても、覚えた飛び先を忘れない。
8. When ゴーストが終わるか、読み直されるか、別のゴーストに替わったとき, the areka shall 覚えた飛び先を忘れ、次に起きたゴーストのアンカーを非選択中から始める。
9. When 右ボタンか中ボタンでアンカーが押されたとき, the areka shall その飛び先を訪問済みにしない。
10. When アンカーの状態が替わったとき, the areka の文字の層 shall 印を新しい状態のものに切り替え、前の印を画面に残さない。

### Requirement 4: 形状・線・文字の色

**Objective:** ゴーストとバルーンの作者として、アンカーを矩形・下線・その両方・印なしの 4 つの形で、指定した色で出したい。リンクの見せ方をバルーンの絵に合わせられるようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall アンカーの範囲に、4 つの形状の矩形・枠・下線を、`choice-marker-styling` の要件 3.1〜3.5 と 3.8 と同じ規則（枠は矩形の内側に 1 画素、下線は `\f[underline,1]` と同じ位置と太さ、縦書きは列の左側）で描く。
2. When 印の文字の色が「その文字の元の色のまま」以外に決まるとき, the areka の文字の層 shall 形状に関わらず、アンカーの文字をその色で描き、範囲の外と中に書かれた `\f[color,…]` の色より優先する。
3. If 矩形の中を塗り、文字の色を台本もバルーンも指定しておらず（訪問済みの式で決まった色は、指定に数えない）、塗った色と文字の色が同じになるとき, then the areka の文字の層 shall 文字を、塗った色の補色で描く。
4. If アンカーの文字に作者の `\f[underline,1]` の下線と印の下線の両方があるとき, then the areka の文字の層 shall 下線を 1 本だけ、印の線の色で引く。
5. While 印の形状が `none` か `square` である間, the areka の文字の層 shall 作者の `\f[underline,1]` の下線を消さない。
6. If アンカーの範囲の中に `\f[underline,false]` が書かれているとき, then the areka の文字の層 shall 印の下線を、印の形状だけに従って引く。
7. When アンカーが 2 行以上に折り返されたとき, the areka の文字の層 shall 行ごとに印を描く。
8. When 1 つの行に 2 つ以上のアンカーや選択肢が並んだとき, the areka の文字の層 shall それぞれの値と状態で印を描く。
9. When アンカーが選択肢を包んでいるとき, the areka の文字の層 shall 選択肢の印をアンカーの印の上に描き、選択肢の印に決まった色が無い項目ではアンカーの印を見せる。
10. While アンカーの文字が 1 字ずつ表示されている途中である間, the areka の文字の層 shall まだ見えていない文字の所に印を描かない。
11. The areka の文字の層 shall アンカーが閉じた後の文字に、印の色と下線を残さない。
12. The areka の文字の層 shall 印と状態によって、アンカーを押せる範囲と文字の配置を変えない。
13. If `\f` で飾っていないアンカーの文字が、バルーンの定義を文字の層が受け取るより先に届いたとき, then the areka の文字の層 shall 定義を受け取った後は、そのアンカーの文字を、ほかの文字と同じ書体と大きさで、そのバルーンの印を付けて描く。

### Requirement 5: 描画方法

**Objective:** ゴーストとバルーンの作者として、アンカーの描画方法に書いた名前が選択肢と同じ意味で効き、再現できないときはそれが分かるようにしたい。見た目が SSP と違う理由をログで突き止められるようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall `anchormethod`・`anchornotselectmethod`・`anchorvisitedmethod`・`anchor.blendmethod` で、`choice-marker-styling` の要件 4.1 と同じ 17 個の名前を受け取り、同じ 5 つを再現し、残る 11 個を `none` と同じに描く。
2. While 印の形状が `underline` か `none` である間, the areka の文字の層 shall 描画方法を見た目に使わない。
3. The areka の文字の層 shall `anchor.blendmethod` の値を 3 つの状態すべての定義の値にし、状態ごとの実行時の値があればその状態だけ実行時の値を使う。
4. When 再現しない 11 個の名前を `anchor.blendmethod` から受け取ったとき, the areka の文字の層 shall 形状に関わらず、バルーンの名前と描画方法の名前を警告に 1 件残し、同じ値の間はくり返さない。
5. When 再現しない 11 個の名前を台本から受け取ったとき, the areka の文字の層 shall 形状に関わらず、スコープ・キー・描画方法の名前を警告に残し、同じ台本の同じ指定ではくり返さない。
6. If `anchor.blendmethod` の値が 17 個の名前のどれでもない（大文字と小文字は区別しない）とき, then the areka の文字の層 shall `none` として描き、バルーンの名前と元の値を警告に残す。

### Requirement 6: 台本の値の読み方と誤り

**Objective:** ゴーストの作者として、値の書き方が選択肢の印と同じであり、書き間違えたときに理由が分かるようにしたい。1 か所の誤りで台本の残りが崩れないようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall 19 個のキー（`\f[anchor*]` の 18 個と `anchor.font.color`）の値を、対応する `\f[cursor*]` のキーと同じ書き方で受け取る。`anchor.font.color` は文字の色のキーとして扱う。
2. When 文字の色の 4 つのキー（状態ごとの 3 つと `anchor.font.color`）の値が `default.plain`・`default.cursor`・`default.cursornotselect` のどれかのとき, the areka の文字の層 shall `\f[cursorfontcolor,…]` に同じ値を書いたときと同じ色を使う。
3. When 台本の色の値が `default.anchor`・`default.anchornotselect`・`default.anchorvisited` のどれかのとき, the areka の文字の層 shall それぞれ選択中・非選択中・訪問済みの文字の色の定義の値を使い、それが「その文字の元の色のまま」か、バルーンにアンカーの指定が無ければ、バルーンの普通の文字の既定の色を使う。
4. The areka の文字の層 shall 要件 6.3 を、`\f[color,…]` と、`\f[cursor*]`・`\f[anchor*]` の色のキーと `\f[anchor.font.color]` のすべてに当てはめ、アンカーの色の定義がまだ無いという警告を出さない。
5. If 19 個のキーの値が無い・多い・読めないとき、または塗りか線の色に `default.plain`・`default.cursor`・`default.cursornotselect` が書かれたとき, then the areka の文字の層 shall その項目の値を変えず、キー・値・理由を警告に残し、台本の再生を続ける。
6. When 開発者が `\f[anchor*]` か `\f[anchor.font.color]` を含む台本を `check_script` で調べたとき, the areka shall 正しいキーを「効かない」と診断しない。

### Requirement 7: 箱と書字方向

**Objective:** 利用者として、どのバルーンでも同じ見方でリンクを見分けたい。普通のバルーンと箱、横書きと縦書きで見え方が食い違わないようにするためである。

#### Acceptance Criteria

1. The areka の文字の層 shall 要件 1〜6 を、普通のバルーンと箱の両方で同じ結果にする。
2. The areka の文字の層 shall 要件 1〜6 を、横書きと縦書きの両方で満たす。

### Requirement 8: 確かめと記録

**Objective:** 開発者として、印の決まり方と描かれた結果をテストで確かめ、互換の状態を台帳で読めるようにしたい。後から見た目が変わったときに、テストで気づけるようにするためである。

#### Acceptance Criteria

1. The 決定論テスト shall 15 項目と `\f[anchor.font.color]` について、定義の値の有無・実行時の値の有無・`default` での復帰の組み合わせを確かめる。
2. The 決定論テスト shall 「値の決まり方」の表の全部の欄と、アンカーの指定が無いバルーンの定義の値を確かめる。
3. The 決定論テスト shall 訪問済みになる条件・同じ飛び先の見分け方・忘れる時（要件 3.4〜3.9）を、押した飛び先とゴーストの切り替えを与えて確かめる。
4. The 決定論テスト shall 3 つの状態と 4 つの形状について、横書きと縦書き、普通のバルーンと箱の描画結果（塗り・枠・下線の位置と色、文字の色）を確かめる。
5. The 決定論テスト shall 要件 2.9 の条件で、描画結果が、変更の前に記録した描画結果と一致することと、要件 2.9 の 2 つの例外では例外に書いたとおりの書体と大きさになることを確かめる。
6. Where 実機の Windows の画面で確かめる, the areka shall 検体の `emo2`・`StayseeBalloon`・`claudia`（横書きと縦書き）と同梱の `areka-balloon` で、アンカーを見る・マウスを乗せる・押す・同じ飛び先をもう一度出す、の順に状態が替わり、文字が読めることを人が確かめられる状態にする。
7. When 実装が終わったとき, the 網羅台帳 shall 「網羅台帳の持ち物」の表で本 spec とした 47 行の状態と備考を、実際の動きに合わせて示す。`\f[anchor*]` の行の備考にある、実態と合わないログの記述も直す。
8. When 実装が終わったとき, the 互換の記録 shall 正典と違うか正典に無い areka の決めを示し、`doc/anchor-compat.md` の 2.1 の 8 と 9 を新しい決めに置き換える。読みにくいまま残る見え方（`anchor.*` が無く `cursor.brush.color.*` が黒だけのバルーンの選択中と、`anchor.style,square+underline` だけを書いたバルーンの下線）も示す。

> 要件 8.4 と 8.5 の画素の確かめと、要件 8.6 は、Windows の実機が要る。Linux の環境では実行できない。

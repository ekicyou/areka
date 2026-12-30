# Requirements Document

## Project Description (Input)

- **困っている人**: 台詞を中央や右に寄せたい、字に影や縁を付けたいゴーストの作者。字の影をバルーンの定義に書くバルーンの作者。SSP 向けに書かれた台本を areka で読む利用者。
- **今の状況**: areka は `\f[align]`・`\f[valign]`・`\f[shadowcolor]`・`\f[shadowstyle]` を受け取るだけで、表示を変えない。バルーンの descript.txt の `font.shadowcolor.*`・`font.shadowstyle` も読むだけで使わない。`\_l` で前の行へ戻ると、それまで見えていた行の送りが戻り、下の行が表示範囲の外に残る。
- **変えたいこと**: 寄せ 2 項目と影 3 項目を、横書きと 2 つの縦書きで正典どおりに効かせる。`\_l` の直後の左寄せへの戻しと、`\_l` の後の中央揃えの字下げを効かせ、縦書きでの字下げの軸（疑義 SC8）を決める。前の行へ戻ったときのあふれの判定を直す。

元の資料は同じフォルダの `brief.md`（後の日付の節が前の記述に優先する）。

## Introduction

```
\f[align,center]これは中央揃え。\n
\f[align,right]これは右揃え。\n
\f[shadowcolor,#ffff00]\f[shadowstyle,outline]黄色の縁取り
```

今の areka では、3 行とも左に寄り、影も縁も出ない。本書が扱うのは、この台本を ukadoc の定めどおりに表示することである。

### 用語

- **行**: 画面の 1 行。縦書きでは列を指す。自動の折り返しで分かれた行は、別の行と数える。
- **行内の向き**: 字が進む向き。横書きは左から右、縦書きは上から下。
- **折り返し基準**: `wordwrappoint`（縦書きは `.y`）。**絶対上限**: `validrect` の遠い辺（横書きは右、縦書きは下）。
- **描画範囲**: `validrect` の矩形。
- **寄せの範囲**: 1 行の始まりの位置から、折り返し基準と絶対上限のうち近い方まで。字を寄せるときの幅になる。
- **行の始まりの位置**: 字を寄せないときに行の最初の字が置かれる位置。`\_l` で行内の向きの位置を動かした行では、その着地の位置。
- **行の厚み**: 行に直交する向きの寸法。その行でいちばん大きい字の大きさ。
- **意図的な改行**: 台本の `\n`（`\n[half]`・`\n[数値]` を含む）と、効果のある `\_l`。自動の折り返しと、文節の折り返しは含まない。
- **影**: 字の形をした 1 色の絵を、字の下に敷いたもの。形態は `offset`（右下にずらす）と `outline`（縁取り）の 2 つ。
- **区間の全文**: 1 つの場所で、内容の消去から次の消去までに出る字の全部。再生の前に台本から分かる（`text-typesetting` と同じ語）。
- **戻す操作**: `\f[default]`・`\f[disable]`・新しい台本の始まり（追記の台本 `\C` を除く）。

### 正典（ukadoc）が決めていること

2026-12-30 に ukadoc の検索（MCP）で本文を読み、原文のまま写した。

| 事柄 | 正典の記述 | ukadoc の id |
|---|---|---|
| `align` の値と効く間 | 「文字列の右寄せ(\f[align,right])・中央揃え(\f[align,center])・左寄せ(\f[align,left])を設定する。この設定は、次の\nや\_lなどの「意図的な改行」が来るまで影響する。」「このタグを使わないときは左寄せ。」 | `list/sakura-script/font/f-align` |
| `align` の途中の指定 | 「文字等の追加の途中でこのコマンドを実行すると、すでに追加された同じ行に属する文字列も移動される。」記述例「\f[align,left]左揃えのつもりが\w9\w9\f[align,right]右揃えに。」 | 同上 |
| `align` と `\_l` | 「\_lタグが来た場合は左寄せに戻る。また、\_lタグで移動後に\f[align]タグで中央揃えを設定した場合、\_lタグのX座標分インデント処理されたと仮定して中央揃え処理される。」 | 同上 |
| `align` の縦書き | 「縦書きモードの場合は、left＝上寄せ、right＝下寄せ、center＝縦中央寄せとなる。」 | 同上 |
| `valign` | 「文字列の下揃え(\f[valign,bottom])・縦中央揃え(\f[valign,center])・上揃え(\f[valign,top])を設定する。文字等の追加の途中でこのコマンドを実行すると、すでに追加された同じ行に属する文字列も移動される。alignと異なり、\nや\_lではリセットされない。」 | `list/sakura-script/font/f-valign` |
| `valign` の縦書き（さくらスクリプトの項） | 「縦書きモードの場合は、top＝左寄せ、bottom＝右寄せ、center＝横中央寄せとなる。」 | 同上 |
| `valign` の縦書き（バルーンの項） | 「\f[align,～]は列内での字寄せ（left＝上寄せ、right＝下寄せ）、\f[valign,～]は行の厚み方向の寄せ（top＝右寄せ、bottom＝左寄せ）になる。」 | `descript/balloon/descript-txt/vertical` |
| `\_l` | 「\_l実行直後には、トラブル防止のため行揃えが左揃えにリセットされる点に注意。必要に応じて再度指定しなおすこと。」「(省略): 移動しない。X,Y両方ともに省略すると無効果。」「@XX: 現在の文字描画位置からの相対座標となる。」 | `list/sakura-script/balloon-text/_l-x-y` |
| 影の色 | 「文字の陰落ち色を変更。」記述例「\f[shadowcolor,default]バルーンのデフォルト色に戻す。」 | `list/sakura-script/font/f-shadowcolor` |
| 影をなくす | 「文字の陰落ち色を無効化。」記述例「\f[shadowcolor,none]文字の影自体をなくして表示。」 | `list/sakura-script/font/f-shadowcolor-none` |
| 影の形態 | 「文字の陰落ち表現の形態を変更する。offsetで右下にずれた表示、outlineで縁取りした表示になる。」記述例「\f[shadowstyle,default]\f[shadowcolor,default]バルーンのデフォルトに戻す。」 | `list/sakura-script/font/f-shadowstyle` |
| 定義の影の色 | 「フォントの陰落ち色赤(0～255) noneで無効化」「既定値: none」（`.g`・`.b` も色の名前のほかは同文） | `descript/balloon/descript-txt/font.shadowcolor.r` |
| 定義の影の形態 | 「既定値: offset（font.shadowcolorの指定がなければ、影は付かない）」 | `descript/balloon/descript-txt/font.shadowstyle` |
| 無効表示の影 | 「「フォント定義」には、font.ではじまる各定義をそのまま定義できる。」「ほかは、font.で始まる同じ名前の項目の値」 | `descript/balloon/descript-txt/disable.font` |
| 選択肢の影 | `cursor.font.shadowcolor.r`:「選択肢マーカーの影色赤(0～255)ラスタオペレーションコマンドが無い場合使用。既定値: font.shadowcolor.rの値」。`cursor.notselect.font.shadowcolor.r`:「非選択中の選択肢の影色赤(0～255)既定値: font.shadowcolor.rの値」 | `descript/balloon/descript-txt/cursor.font.shadowcolor.r`・`…/cursor.notselect.font.shadowcolor.r` |
| アンカーの影 | `anchor.font.shadowcolor.r`:「アンカーの影色赤(0～255)」「既定値: font.shadowcolor.rの値」。`anchor.notselect.…`:「非選択中アンカーの影色赤(0～255)」「既定値: anchor.font.shadowcolor.rの値、それもなければfont.shadowcolor.rの値」。`anchor.visited.…`:「訪問済みアンカーの影色赤(0～255)」「既定値: font.shadowcolor.rの値」（`.g`・`.b`・`shadowstyle` の既定値の順も同じ） | `descript/balloon/descript-txt/anchor.font.shadowcolor.r`・`…/anchor.notselect.font.shadowcolor.r`・`…/anchor.visited.font.shadowcolor.r` |
| 色の書き方 | `R,G,B`・`R%,G%,B%`・`#` の 16 進・色名・`default`・`disable`・`default.anchor` ほか。「いずれにも当てはまらない値…は無視される」 | `list/sakura-script/choice-marker/note-1` |
| 値の無い `\f` | 「\f[bold]のように2番目以降の引数を省略したタグは、\f[default]と\f[disable]を除いて何もしない。」 | `list/sakura-script/font/index` |
| 全部を戻す | 「全てのバルーン属性をデフォルトに戻す。」 | `list/sakura-script/font/f-default` |

`valign` の縦書きの向きは、正典の 2 つのページで逆になっている（疑義 SC1）。バルーンの項の側を採る決めは `areka-P0-balloon-vertical-canon` で済んでいて、本書は審議し直さない。

### 正典に書かれていないこと

次の事柄は正典に記述が無い。SSP の実際の動きも、この環境では確かめられない（**未確認**）。

- 寄せるときの右端（折り返し基準か、`validrect` の辺か）。
- 1 字ずつ出している途中の、寄せた行の字の位置。
- 縦書きでの `\_l` の後の中央揃えの字下げの軸（疑義 SC8）と、右寄せでの字下げの扱い。
- `valign` を指定しないときのそろえ方。`align`・`valign` に `default`・`disable` を書いたときの扱い。
- 影をずらす量、縁の太さ、影の濃さ、影が下線・打ち消し線・絵文字に付くか、縦書きでずらす向き。
- 表示範囲からあふれた後に `\_l` で前の行へ戻ったとき、どこまで送った状態で見せるか。

### 決め

`brief.md` と正典だけでは決まらない事柄の答えである。2026-12-30 の要件の討議で、全件を推奨案で確定した（開発者から承認を任された `/kiro-wave` の親セッションが承認）。本文の **決め N** はこの表を指す。

正典に文が無い決め 1・5〜12・14・15 は、SSP の実際の動きを確かめていない。実装の最初のタスクで SSP を測り、違っていたら直す。直す所は設計に書く。

| 番号 | 答え | 理由 | 関わる要件 |
|---|---|---|---|
| 1 | SC8: 縦書きの字下げの量は、行内の向きの座標（Y）から取る | 横書きの X は行内の向きの座標である。縦書きで X のまま取ると、列の並ぶ向きの量で字を上下に動かすことになる | 3 |
| 2 | 1 字ずつ出している途中の寄せは、区間の全文から分かる、その行の最後までの幅で決める | 出た字だけの幅で決めると、字が増えるたびに同じ行の字が左右へ動く | 2 |
| 3 | 影と縁のはみ出しは、最下行の字の下端の越え（`bottom-row-text-clip` の数え方）に含めない。描画範囲の外へ出た影は切れる | 「下線の有無で行の位置と入る行の数を変えない」（2026-10-16 の裁定）にそろえ、影の有無で行の位置を変えない | 8 |
| 4 | 選択肢の影の 8 キー（`cursor.font.shadow*`・`cursor.notselect.font.shadow*`）を本 spec で引き取る | `choice-marker-styling` は引き取りを本 spec へ渡した。影を描く部品は本 spec が作る | 9 |
| 5 | 寄せる幅の右端は、折り返し基準と絶対上限のうち近い方 | 自動で折り返した行の右端と、右寄せの右端がそろう | 1 |
| 6 | 字下げは、`\_l` の着地した行だけに効く。右寄せの右端は動かさない | 自動で折り返した次の行は、今も字下げの無い位置から始まる | 3 |
| 7 | `valign` は行の厚みの中での字のそろえ方で、行の位置・行の厚み・行送りを変えない。指定が無いときは今の表示（横書きは基線のそろえ、縦書きは列の中央のそろえ）のまま | バルーンの項の「行の厚み方向の寄せ」に従う。`brief.md` の「寄せは行矩形を行送り軸の方向へも動かす」は採らない（理由は表の下） | 4 |
| 8 | 前の行へ戻ったときは、新しい行が見える範囲で、いちばん先の行まで見えるように送る | 今は送りが 0 に戻り、見えていた行が範囲の外へ出る | 5 |
| 9 | `offset` は画像の 1 画素ぶん右と下へずらす（3 つの書字方向で同じ）。`outline` の太さは画像の 1 画素。影の色は不透明 | 正典に数が無い。「右下」は画面の向きと読む | 8 |
| 10 | 影は字（印の字・絵文字を含む）だけに付け、下線・打ち消し線・塗りの帯・画像には付けない。絵文字の影は 1 色で描く | 正典は「文字の陰落ち」と書く | 8 |
| 11 | `align`・`valign` は `default`・`disable` も受け、寄せを指定しない状態へ戻す | ほかの `\f` のキーと書き方をそろえる | 1・4 |
| 12 | `\f[default]`・`\f[disable]` は、その行の寄せも戻し、出ている同じ行の字を動かす | 「全てのバルーン属性をデフォルトに戻す」に従う | 10 |
| 13 | `\C` で足した字が、寄せてある行に続くときは、残った字も動く | 正典の「すでに追加された同じ行に属する文字列も移動される」に従う | 10 |
| 14 | ぶら下げた句読点は、寄せの幅に数えない | CSS（`css-text-3` の原稿・2026-12-30 取得）は、行に収まらずにぶら下がった分を寄せの計算に入れない | 1 |
| 15 | `vertical_lr` の `valign` は、行の始まる側を `top` とする（`top`＝左、`bottom`＝右） | SC1 の決めの理由は「列送りが左向きだから `top` は右」である。列送りが右向きなら逆になる。`vertical_lr` は areka 独自で、正典に記述が無い | 4 |
| 16 | アンカーの影の 12 キー（`anchor.font.shadow*`・`anchor.notselect.font.shadow*`・`anchor.visited.font.shadow*`）も本 spec で引き取る | `anchor-style-canon` は決め 12 で本 spec へ渡した。値の読み取りと状態ごとの影は、選択肢の 8 キーと同じ形である | 9 |
| 17 | 絵文字の影は、書体が持つ単色の字形を影の色で描く。単色の字形が無ければ影を付けない | `brief.md` の「単色のブラシで描く」に従う。カラーの絵の外形を使うには、絵を 1 枚余分に作る仕組みが要る。字形は Windows で最初に測る | 8 |
| 18 | 前の行へ戻ったときの送りの計算は、`\_l` か負の改行で戻った行があるときだけ変える。矢印の送りは画面の位置の順に動かす | 全部の台詞の計算を変えると、大きさの違う行が並ぶ台詞の表示が、`\_l` が無くても変わる | 5 |
| 19 | 流れの `\s` で行の途中から別の場所へ移った字は、移った先の行の寄せに従う。残った字は動かさない | 追記（`\C`）の「残った字の位置を変えない」にそろえる | 10 |

**決め 7 で `brief.md` の読みを変えた理由**: `brief.md` の追加登記 4 は、`valign` が行の矩形ごと行送りの向きへ動かすと読んでいた。正典は、動くものを「すでに追加された同じ行に属する文字列」と書き、向きを「行の厚み方向の寄せ」と書く。行の塊をバルーンの中で動かす指定なら、「同じ行に属する」という限定に意味が無い。そのため、1 つの行の厚みの中で字をそろえる指定と読む。

## Boundary Context

- **In scope**:
  - `\f[align]`・`\f[valign]` を、横書き（`horizontal_tb`）と 2 つの縦書き（`vertical_rl`・`vertical_lr`）で効かせること。
  - `\_l` の直後の左寄せへの戻し、`\_l` の後の字下げ、SC8 の決め。
  - `\_l` で前の行へ戻ったときの、あふれの判定と送りの位置。
  - `\f[shadowcolor]`・`\f[shadowcolor,none]`・`\f[shadowstyle]` と、descript の `font.shadowcolor.*`・`font.shadowstyle`・`disable.font.shadowcolor.*`・`disable.font.shadowstyle`。
  - descript の `cursor.font.shadow*`・`cursor.notselect.font.shadow*` の 8 キー（**決め 4**）と、`anchor.font.shadow*`・`anchor.notselect.font.shadow*`・`anchor.visited.font.shadow*` の 12 キー（**決め 16**）。
  - 普通のバルーンと、シェル内バルーンの両方。
  - 台本の検査の答え、網羅台帳、互換の記録の更新（実装のときに行う）。
- **Out of scope**:
  - `\f[outline]`（白抜き）・`\f[sub]`・`\f[sup]`。`shadowstyle` の `outline` とは別の項目である。
  - 両端揃え、字間の調整、バルーンの中での文章全体の上下の中央寄せ。
  - アンカーが訪問済みかどうかの記録と判定、アンカーの印の形・塗り・線・文字の色（`anchor-style-canon`）。
  - 選択肢の印の形・塗り・線・文字の色と、非選択中かどうかの判定（`choice-marker-styling`）。
  - 折り返し基準・`validrect` の意味、折り返す所の決め方、`\_l` の座標の読み方。
  - 下線を引く位置、影のぼかし、影の濃さや量を変えるキー。
  - 同梱のバルーンの定義の書き換え。
- **Adjacent expectations**:
  - `text-typesetting`（完了）: 区間の全文を先に知る仕組みと、ぶら下げた句読点・消した空白の扱いを使う。「出た字を後から動かさない」約束を、寄せた行でも守る。
  - `bottom-row-text-clip`（完了）: 最下行の字の下端が欠けないように窓を寄せる決まりと、文字の面を描画範囲より広げない決まりを変えない。
  - `balloon-scroll-fade`（完了）: 押し出された行の薄れと手動の送りは、要件 5 で決まる送りの位置に従う。
  - `text-reveal-fade`・`text-reveal-dance`（完了）: 影は、字の薄れと動きに合わせて現れる。
  - `balloon-append-tags`（完了）: 「残った字の位置を変えない」約束に、寄せの指定がある行の例外を足す（**決め 13**）。
  - `choice-marker-styling`: 選択中・非選択中の 2 つの状態の値の決まり方を使う。同 spec の実装が先に `main` に入る前提で、要件 9 をその上に足す。
  - `text-combine-upright`: 同 spec が先に着地していれば、縦中横の塊と、向きや詰めを変えた字にも同じ形の影を付ける。
  - `balloon-inline-image`・`text-ruby`: 先に着地していれば、画像とルビの幅を寄せの幅に含める。画像には影を付けない（`balloon-inline-image` 要件 8 の決めに合わせる）。ルビの影は `text-ruby` が決める。
  - `anchor-style-canon`: 訪問済みかどうかの判定は同 spec が作る。訪問済みの影は、同 spec と本 spec のうち後から着地する側がつなぐ（要件 9.11）。
  - `font-size-keywords`: 同 spec の文書は、`\f[align,center]` を「受け取るだけのキー」の見本に使う。本 spec が着地した後は `\f[sub,1]` だけが見本になる。

## 規模

見積もりは 26〜35 タスク（寄せと追加登記 14〜19・影 7〜9・選択肢とアンカーの影 3〜5・記録と実機の確かめ 2）。分割はしない（要件の討議の決め）。範囲を削らずに 1 本の上限 30 以内を目指す。収まらないときは、タスクを確定する前に数と内訳を報告する。

## Requirements

### Requirement 1: 行内の寄せ（`\f[align]`）

**Objective:** As a ゴーストの作者, I want 台詞を行の中央や右に寄せられること, so that 見出しや署名を意図した位置に置ける

#### Acceptance Criteria

1. When 台本に `\f[align,right]` が現れた, the areka shall その行の最後の字の終わりを、寄せの範囲の終わり（**決め 5**）に合わせる。
2. When 台本に `\f[align,center]` が現れた, the areka shall その行の字の並びを、寄せの範囲の中央に置く（前後の空きを等しくする）。
3. When 台本に `\f[align,left]` が現れた, the areka shall その行の最初の字を、行の始まりの位置に置く。
4. While 書字方向が縦書き（`vertical_rl`・`vertical_lr`）である, the areka shall `left` を上寄せ、`right` を下寄せ、`center` を縦中央寄せとして 1.1〜1.3 を当てる。
5. When 行の途中で `\f[align,…]` が現れた, the areka shall そのタグの時刻に、すでに出ている同じ行の字も新しい寄せの位置へ動かす。その後に字が続かなくても動かす。行が字でちょうど埋まり、次の字がまだ置かれていないときは、埋まった行を「同じ行」とする。
6. When 1 つの行に `\f[align,…]` が 2 つ以上現れた, the areka shall 最後に現れた指定をその行の全部の字に当てる。
7. While 寄せの指定が効いている, when 行が自動で折り返された, the areka shall 折り返した次の行にも同じ寄せを当てる。折り返しの後に現れた `\f[align,…]` では、それより前の行を動かさない。
8. When 意図的な改行が現れた, the areka shall 次の行の寄せを左寄せに戻し、改行の前の行の寄せは変えない。
9. When `\n` の後、次の字より前に `\f[align,…]` が現れた, the areka shall その指定を改行の後の行だけに当てる（`\n\f[align,right]これは右揃え。` の「これは…」だけが右に寄る）。
10. If 行の字の幅が寄せの範囲より広い, then the areka shall 行を寄せずに、行の始まりの位置から置く。
11. When 行末の句読点がぶら下がった, the areka shall その句読点の幅を除いて寄せの位置を決め、句読点を直前の字に続けて置く（**決め 14**）。
12. The areka shall 折り返しで消した空白を寄せの幅に数えず、表示する空白（行頭・行末の空白を含む）を幅のある字として数える。
13. The areka shall 寄せの指定によって、行を分ける所・行の数・行送りを変えない。
14. When `\f[align,default]` または `\f[align,disable]` が現れた, the areka shall `\f[align,left]` と同じに扱う（**決め 11**）。
15. If `\f[align,…]` の値が読めない（知らない語・大文字を含む語・値が 2 つ以上・値が無い）, then the areka shall 今の寄せを変えずに再生を続け、受け取った値を含む警告を 1 つの台詞で 1 度だけ残す。

### Requirement 2: 1 字ずつの表示の途中で、寄せた字を動かさない

**Objective:** As a 台詞を読む人, I want 中央や右に寄せた行の字が、続きの字が出るたびに横へ動かないこと, so that 読んでいる位置を見失わない

本要件は**決め 2** による。

#### Acceptance Criteria

1. While 台詞を 1 字ずつ出している, when 右寄せか中央揃えの行に字が足された, the areka shall 先に出た同じ行の字を動かさない。
2. The areka shall 寄せた行の各字を、その行の字が全部出たときの位置に、最初から表示する。まだ出ていない字の場所は空けておく。
3. When まだ現れていない `\f[align,…]` が同じ行の後ろにある, the areka shall そのタグの時刻が来るまで、前の指定の寄せで表示する。
4. The areka shall 2.1〜2.3 を、1 字ずつの折り返し・文節の折り返し・禁則の折り返しのどれでも満たす。
5. The areka shall 寄せのために、字の表示の時刻を早めも遅らせもしない。
6. If 区間の全文が知らされていない、または届いた字と食い違う, then the areka shall 届いた字の幅で寄せの位置を決め、字を 1 つも失わずに表示を続ける。このときに限り、後から届いた字で同じ行の字が動くことを許す。
7. When 面・バルーン・字の大きさの定義が表示中に変わった, the areka shall 変わった後の寄せの範囲で、寄せの位置を決め直す。

### Requirement 3: `\_l` の後の寄せ

**Objective:** As a ゴーストの作者, I want `\_l` で位置を決めた字と寄せの指定が、正典どおりに組み合わさること, so that 絵の枠や表に合わせて字を置ける

#### Acceptance Criteria

1. When X と Y の少なくとも片方で移動が成り立つ `\_l` が現れた, the areka shall その後の字の寄せを左寄せに戻し、書かれた座標に字を置く。
2. When `\_l` の前の行に `\f[align,…]` が効いていた, the areka shall `\_l` の前の行の寄せを変えない。
3. When 効果の無い `\_l`（`\_l[,]` など、どちらの向きにも動かないもの）が現れた, the areka shall 寄せを変えない。
4. When `\_l` の後に `\f[align,center]` が現れた, the areka shall `\_l` の着地した位置を行の始まりの位置とし、そこから寄せの範囲の終わりまでの中央に行を置く。
5. When `\_l` の後に `\f[align,right]` が現れた, the areka shall 行の最後の字の終わりを、`\_l` が無いときと同じ寄せの範囲の終わりに合わせる（**決め 6**）。
6. While 書字方向が横書きである, the areka shall 3.4 の行の始まりの位置を、着地した X 座標とする。
7. While 書字方向が縦書きである, the areka shall 3.4 の行の始まりの位置を、着地した Y 座標とする（**決め 1**・疑義 SC8 の決め）。
8. When `\_l` が行内の向きの座標を省いた（横書きの `\_l[,20]`、縦書きの `\_l[20,]`）, the areka shall `\_l` の時点で、寄せた後に画面に出ている最後の字の終わりを、着地した位置とみなす。
9. When `\_l` の後の行が自動で折り返された, the areka shall 折り返した次の行には字下げを当てず、`\_l` の無い行と同じ寄せの範囲を使う（**決め 6**）。
10. When 寄せてある行の後に、相対の座標（`@`）の `\_l` が現れた, the areka shall 寄せた後に画面に出ている最後の字の終わりを、相対の起点にする。
11. If `\_l` の着地した位置が寄せの範囲の終わりを越えている, then the areka shall 寄せを当てずに、着地した位置から字を置く。

### Requirement 4: 行の厚みの向きの寄せ（`\f[valign]`）

**Objective:** As a ゴーストの作者, I want 大きさの違う字が並ぶ行で、小さい字を上・中央・下にそろえられること, so that 注記や掛け声を意図した高さに置ける

本要件は**決め 7** による。

#### Acceptance Criteria

1. When `\f[valign,top]`・`\f[valign,center]`・`\f[valign,bottom]` のどれかが現れた, the areka shall 横書きで、その行の各字を、字の大きさの箱の上端・中央・下端が行の厚みの上端・中央・下端に合う位置に置く。
2. While 書字方向が `vertical_rl` である, the areka shall `top` を右寄せ、`bottom` を左寄せ、`center` を横中央寄せとして 4.1 を当てる（疑義 SC1 の決め）。
3. While 書字方向が `vertical_lr` である, the areka shall `top` を左寄せ、`bottom` を右寄せ、`center` を横中央寄せとして 4.1 を当てる（**決め 15**）。
4. When 行の途中で `\f[valign,…]` が現れた, the areka shall すでに出ている同じ行の字も、新しい位置へ動かす。
5. When 意図的な改行か `\c` が現れた, the areka shall `valign` の指定を保ち、次の行にも当てる。
6. While 行の字の大きさと書体が全部同じである, the areka shall `valign` のどの指定でも、字を指定が無いときと同じ位置に置く。
7. While `valign` の指定が無い, the areka shall 大きさの違う字が並ぶ行を、本 spec の前と同じそろえ方で表示する。
8. The areka shall `valign` の指定によって、行の位置・行の厚み・行送り・あふれの判定に使う行の端を変えない。最下行の字の下端が欠けないように窓を寄せる量は、`valign` で動いた後の字の形で決める。
9. When 行に、それまでより大きい字が足された, the areka shall 大きくなった行の厚みで 4.1 の位置を決め直す（今も、大きい字が足されると行の厚みは変わる）。
10. When `\f[valign,default]` または `\f[valign,disable]` が現れた, the areka shall `valign` を指定が無い状態に戻す（**決め 11**）。
11. If `\f[valign,…]` の値が読めない, then the areka shall 今の指定を変えずに再生を続け、要件 1.15 と同じ決まりで警告を残す。

### Requirement 5: 前の行へ戻ったときのあふれの判定

**Objective:** As a 台詞を読む人, I want あふれた台詞の途中で字の位置が前の行へ戻っても、見えていた行が消えないこと, so that 台詞の続きを読める

今は最新の行の端だけであふれを判定する。4 行目が範囲の外に出て 1 行送った後に `\_l` で 2 行目の高さへ戻ると、送りが 0 に戻り、4 行目が範囲の外に残る。本要件は**決め 8** による。

#### Acceptance Criteria

1. While `\_l` か負の改行（`\n[-100]` など）で、始まりが直前の行の始まりより前へ戻った行がある, the areka shall 行の書かれた順によらず、行送りの向きにいちばん先まで伸びた行の端で、あふれを判定する。
2. When あふれた後に `\_l` か負の改行で前の行へ戻って字を書いた, the areka shall 戻った行が描画範囲の中に全部見える限り、送りの位置を戻る前のまま保つ。
3. If いちばん先の行まで見せると最新の行が描画範囲の始まりの側へ出てしまう, then the areka shall 最新の行が全部見えるところまでで送りを止める。
4. While 5.2 か 5.3 の送りの位置にある, the areka shall 描画範囲に入る行を、書かれた順によらず全部表示する。
5. The areka shall 送りを今と同じく行の単位で行い、送った後の先頭の行の始まりを、描画範囲の始まりに合わせる。
6. The areka shall 5.1〜5.5 を、横書きと 2 つの縦書きで、それぞれの行送りの向きで満たす。
7. While 前の行へ戻った行が無い, the areka shall 送りの位置を本 spec の前と同じにする。
8. The areka shall 手動の送り（矢印・ホイール）の最後の位置を、5.1〜5.5 で決まる自動の送りの位置と同じにし、1 回の送りで動かす行を、画面の位置の順で選ぶ。

### Requirement 6: 影の指定（`\f[shadowcolor]`・`\f[shadowstyle]`）

**Objective:** As a ゴーストの作者, I want 字の影の色と形を台本で変え、なくし、元に戻せること, so that 場面に合わせて字を目立たせられる

#### Acceptance Criteria

1. When `\f[shadowcolor,色指定]` が現れた, the areka shall それより後の字に、指定した色の影を付ける。前の字の影は変えない。
2. The areka shall `\f[shadowcolor,…]` の色を、`\f[color,…]` と同じ書き方（`R,G,B`・`R%,G%,B%`・`#` の 16 進・色名）で受け付ける。
3. When `\f[shadowcolor,none]` が現れた, the areka shall それより後の字に影を付けない。
4. When `\f[shadowcolor,default]` が現れた, the areka shall 影の色を、バルーンの定義の `font.shadowcolor.*` の値へ戻す。定義に影の色が無ければ、影を付けない。
5. When `\f[shadowcolor,disable]` が現れた, the areka shall 影の色を、無効表示の影の色（要件 7.4）にする。それが無ければ、影を付けない。
6. When `\f[shadowcolor,…]` に `default.anchor`・`default.anchornotselect`・`default.anchorvisited`・`default.cursor`・`default.cursornotselect` が書かれた, the areka shall `\f[color,…]` で同じ語が表す文字の色を、影の色にする。`default.plain` は `default` と同じに扱う。
7. When `\f[shadowstyle,offset]` または `\f[shadowstyle,outline]` が現れた, the areka shall それより後の字の影を、右下にずれた影または縁取りにする。
8. While 影の色が無い, when `\f[shadowstyle,…]` が現れた, the areka shall 形態だけを覚え、影を付けない。後から影の色が指定されたら、覚えた形態で影を付ける。
9. When `\f[shadowstyle,default]` または `\f[shadowstyle,disable]` が現れた, the areka shall 影の形態を、バルーンの定義の値または無効表示の値に戻す。
10. If `\f[shadowcolor,…]`・`\f[shadowstyle,…]` の値が読めない, then the areka shall 影の指定を変えずに再生を続け、受け取った値を含む警告を 1 つの台詞で 1 度だけ残す。
11. When `\n`・`\_l`・`\c` が現れた, the areka shall 影の指定を保つ。

### Requirement 7: バルーンの定義の影

**Objective:** As a バルーンの作者, I want 字の影を descript.txt に書いて効かせられること, so that 背景の絵の上でも読める字にできる

#### Acceptance Criteria

1. When descript.txt に `font.shadowcolor.r`・`.g`・`.b` の 3 つが 0〜255 の数で書かれている, the areka shall 台本に影の指定が無い字に、その色の影を付ける。
2. When `font.shadowcolor.*` が 1 つも書かれていない, or 3 つのどれかに `none` が書かれている, the areka shall 台本に影の指定が無い字に影を付けず、警告を残さない。
3. When `font.shadowstyle` が書かれていない, the areka shall 影の形態を `offset` とする。
4. When `disable.font.shadowcolor.*` または `disable.font.shadowstyle` が書かれている, the areka shall `\f[disable]` の後の字の影に、その値を使う。書かれていない項目には、同じ名前の `font.` の項目の値を使う。
5. If 影の色の 3 つのうち一部だけが数で書かれ、`none` が無い, or 数や語が読めない, then the areka shall その項目を書かれていないものとして扱い、キーと値を含む警告を、定義を読み直したときに 1 度だけ残す。
6. The areka shall 7.1〜7.5 のキーを、面ごとの設定ファイルとシェル内バルーンの定義からも、ほかの `font.*` のキーと同じ優先順で読む。
7. When 面かバルーンが切り替わった, the areka shall 台本で影を指定していない字の影を、切り替えた後の定義の値にし、台本で指定した影を保つ。

### Requirement 8: 影の描き方

**Objective:** As a 台詞を読む人, I want 影が字の後ろに出て、字の形と位置を変えないこと, so that 影のある字を今と同じ読みやすさで読める

#### Acceptance Criteria

1. While 影の形態が `offset` である, the areka shall 字の形の影を、バルーンの画像の 1 画素ぶん右と 1 画素ぶん下へずらして描く。3 つの書字方向で同じ向きにずらす（**決め 9**）。
2. While 影の形態が `outline` である, the areka shall 字の形の周りの 8 方向に、バルーンの画像の 1 画素ぶんの太さの縁を描く（**決め 9**）。
3. The areka shall ずらす量と縁の太さを、バルーンの表示の拡大率に合わせて広げる。
4. The areka shall 1 つの行の中で、影を全部の字より下に描く。隣の字の影で字を隠さない。薄れて現れる途中の字と、動いている途中の字の影は、この決まりから除く（8.11 を優先する）。
5. The areka shall 影を、選択肢とアンカーの塗りの帯より上に描く。
6. The areka shall 影のために、字の位置・送り幅・折り返し・行送り・見える行の選び方・選択肢を押せる範囲を変えない（**決め 3**）。
7. The areka shall 行の範囲からはみ出した影を切らず、描画範囲の外へ出た影だけを切る（**決め 3**）。行頭の字の縁と最下行の字の縁が、描画範囲の端で欠けることを許す。
8. The areka shall 絵文字の影を、書体が持つ単色の字形を影の色で描いたものにし、絵文字の色を影に使わない。書体に単色の字形が無い絵文字には、影を付けない（**決め 17**）。
9. The areka shall 下線・打ち消し線・画像に影を付けない（**決め 10**）。
10. When 字が現れる, the areka shall 影をその字と同じ時刻に出す。まだ現れていない字の影を描かない。
11. While 字が薄れて現れる途中、または動いている途中である, the areka shall 字と影を 1 つの絵として、同じ不透明度・位置のずれ・傾きで描く。薄い字を通して、字の下の影の部分を見せない。
12. When 影のある行が送りで押し出されて薄れる, the areka shall 影も行と同じ濃さで薄れさせる。
13. While 太字・斜体・縦書き用の字形のどれかが字に効いている, the areka shall 影にも同じ字の形を使う。

### Requirement 9: 選択肢とアンカーの影

**Objective:** As a バルーンの作者, I want 選択肢とアンカーの字の影を状態ごとに決められること, so that 塗りの帯の上でも字が読める

本要件は**決め 4** と**決め 16** による。

#### Acceptance Criteria

1. When descript.txt に `cursor.font.shadowcolor.*` が書かれている, the areka shall 選択中の選択肢の字の影を、その色にする。
2. When descript.txt に `cursor.font.shadowstyle` が書かれている, the areka shall 選択中の選択肢の字の影を、その形態にする。
3. When descript.txt に `cursor.notselect.font.shadowcolor.*` または `cursor.notselect.font.shadowstyle` が書かれている, the areka shall 非選択中の選択肢の字の影に、その値を使う。
4. When 8 キーのどれかが書かれていない, the areka shall その項目について、その字が選択肢でないときの影の値（台本の指定があればその値、無ければ `font.shadow*` の値）を使う。
5. When 8 キーの色に `none` が書かれている, the areka shall その状態の選択肢の字に影を付けない。
6. When マウスが選択肢に乗った、または離れた, the areka shall 影を新しい状態の値で描き直し、字の位置を変えない。
7. If 8 キーの値が読めない, then the areka shall 要件 7.5 と同じ決まりで扱う。
8. The areka shall 描画方法（`cursor.blendmethod`）が書かれていても、9.1・9.2 の値を使う（`choice-marker-styling` が選択肢の文字の色で採った決めにそろえる）。アンカーの影でも `anchor.blendmethod` の有無によらず 9.9〜9.11 の値を使う。
9. When descript.txt に `anchor.font.shadowcolor.*` または `anchor.font.shadowstyle` が書かれている, the areka shall 選択中（マウスが乗った）アンカーの字の影に、その値を使う。書かれていない項目は、その字がアンカーでないときの影の値を使う。
10. When descript.txt に `anchor.notselect.font.shadowcolor.*` または `anchor.notselect.font.shadowstyle` が書かれている, the areka shall 非選択中のアンカーの字の影に、その値を使う。書かれていない項目は、`anchor.font.` の同じ項目の値を使い、それも無ければ、その字がアンカーでないときの影の値を使う。
11. Where アンカーが訪問済みかどうかの判定（`anchor-style-canon`）がある, the areka shall 訪問済みで選択中でないアンカーの字の影に、`anchor.visited.font.shadowcolor.*`・`anchor.visited.font.shadowstyle` の値を使う。書かれていない項目は、その字がアンカーでないときの影の値を使う。判定が無い間は、キーを読み取り、非選択中の値で描く。
12. The areka shall 9.5〜9.7 を、アンカーの 12 キーにも当てる。

### Requirement 10: ほかの表示との組み合わせ

**Objective:** As a 台詞を読んで選ぶ人, I want 寄せた字と、押せる場所や飾りがずれないこと, so that 選択肢を押し間違えない

#### Acceptance Criteria

1. While 行が寄せられている, the areka shall 選択肢とアンカーの押せる範囲・塗りの帯・下線・打ち消し線を、行内の向きでは画面に出ている字の位置に合わせる。行の厚みの向きでは、押せる範囲と帯は行の厚み全体のままとし、`valign` で動かさない。
2. When 表示中の `\f[align,…]`・`\f[valign,…]` で字が動いた, the areka shall 押せる範囲も同じフレームで動かす。
3. When 戻す操作が行われた, the areka shall 寄せを指定が無い状態に、影をその操作の戻し先（既定か無効表示）の値に戻す。
4. When 行の途中で `\f[default]` または `\f[disable]` が現れた, the areka shall 出ている同じ行の字の寄せも戻し、出ている字の影は変えない（**決め 12**）。
5. When `\c` が現れた, the areka shall `align` の指定を保つ（`\c` は意図的な改行に数えない）。
6. The areka shall 寄せと影の指定を、スコープごとに独立に持つ。
7. The areka shall シェル内バルーンにも要件 1〜9 を当て、台本の指定がどの箱に効くかを、`\f[color]` など今ある字の指定と同じ決まり（`font.follow`）にする。
8. When 追記の台本（`\C`）が始まった, the areka shall 前の台本の終わりで効いていた寄せと影の指定を引き継ぎ、残った字の寄せと影を変えない。
9. When 追記の台本の字か `\f[align,…]` が、残った字と同じ行に足された, the areka shall 残った字も含めて、その行の寄せの位置を決め直す（**決め 13**）。その行が左寄せのままなら、残った字を動かさない。
10. When 追記の台本の字が、残った字と違う行に足された, the areka shall 残った字の行内の位置を変えない。前の台本が行の途中で切れたときは、切る前の行の幅で決めた位置を保つ。
11. When 流れの `\s` で、行の途中から後ろの字が別の場所へ移った, the areka shall 移った字に移った先の行の寄せを当て、残った字の行内の位置を変えない（**決め 19**）。

### Requirement 11: 指定の無い表示の維持・記録・確かめ

**Objective:** As a 既存のゴーストの利用者, I want 寄せと影を使わない台詞の見え方が変わらないこと, so that 更新しても見慣れた表示が保たれる

#### Acceptance Criteria

1. While 台本とバルーンの定義に寄せと影の指定が無く、`\_l` で行送りの向きへ戻らない, the areka shall 字の行・位置・描いた画素を、本 spec の前と同じにする。
2. The areka shall 既存の決定論のテストを、期待値を変えずに成功させる。次の期待値だけは、本 spec の決めに合わせて直す: 寄せ・影のキーを「受け取るだけ」と確かめるもの、影のキーを渡さないと確かめるもの、要件 5 の今の値を固定しているもの、ソースファイルの一覧と数を持つ見張り、`doc/ssp-mcp/areka-tools.md` の `ignored` の見本の表（`\f[align,center]` を挙げている）を読むもの。
3. When 台本の検査（`check_script`）か厳しい再生（`strict`）が、読める値の `\f[align,…]`・`\f[valign,…]`・`\f[shadowcolor,…]`・`\f[shadowstyle,…]` を調べた, the areka shall 「受け取るだけで表示を変えない」（`ignored`）と答えない。
4. The areka の決定論のテスト shall 要件 1〜5 と要件 10 の位置の決まりを、決まった字幅で、横書きと 2 つの縦書きのそれぞれで判定する。
5. The areka の決定論のテスト shall 正典の記述例「\f[align,center]これは中央揃え。\n\f[align,right]これは右揃え。\n\f[align,left]左揃えのつもりが\w9\w9\f[align,right]右揃えに。」を本番と同じく分かれて届く形で流し、3 行の位置と、3 行目が最後のタグの時刻に右へ動くことを確かめる。
6. The areka の決定論のテスト shall 影の 2 つの形態を、描いた画素で、横書きと 2 つの縦書きのそれぞれで判定する。絵文字の影が 1 色であることと、影のある行の隣の行が欠けないことも確かめる。
7. When 本 spec の実装が終わった, the `doc/compat-architecture.md` §8 shall 決めの表の内容（SC8・寄せの範囲・途中の字の位置・`valign` の既定・ずらす量と縁の太さ・前の行へ戻ったときの送り）を示し、寄せを「未実装」とする記述を残さない。
8. When 本 spec の実装が終わった, the 網羅台帳 shall さくらスクリプトの寄せと影の 5 行、descript の `font.shadow*` の 4 行、`cursor.font.shadow*`・`cursor.notselect.font.shadow*` の 8 行、`anchor.font.shadow*`・`anchor.notselect.font.shadow*`・`anchor.visited.font.shadow*` の 12 行、`disable.font.*` の 1 行の状態と備考を、実際の動きに合わせて示す。
9. When 本 spec の実装が終わった, the spec の記録 shall Windows の実機で、中央揃え・右寄せ・2 つの形態の影・選択肢のホバーを横書きと縦書きで表示し、字の欠けと押せる範囲のずれが無いことを確かめた結果を示す。
10. The areka の決定論のテスト shall 寄せと影を 1 つも指定しない台詞の字の位置が、本 spec の前と同じであることを、大きさと書体の違う字が並ぶ行を含めて、横書きと 2 つの縦書きのそれぞれで確かめる。`valign` のテストは、基線が字の下端と違う字幅の計測器を使い、`bottom` と指定なしの違いを見分ける。
11. The 実装の最初のタスク shall 決め 1・5〜12・14・15 のうち SSP で表示して確かめられるものを SSP で測り、結果を spec の記録に残し、違っていた決めと直した所を示す。

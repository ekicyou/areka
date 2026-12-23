# Requirements Document

## Project Description (Input)

- **だれが困っているか**: バルーンの作者、ゴーストの作者、そのゴーストの利用者。
- **今の状況**: バルーンの descript.txt に書いた次の鍵を、areka は 1 つも読まない。
  - `onlinemarker.*`（通信中の印）
  - `number.*`（ファイル受信の進み具合の字）
  - `sstpmarker.*`・`sstpmessage.*`（SSTP で届いた台詞の印と、送り主の表示）

  台本の `\![set,balloonnum,…]` も何も起こさない。通信中かどうかを利用者は画面で見分けられない。リポジトリの検体のバルーン（`areka-balloon`・`StayseeBalloon`・`bottle`・`emo2-kakukaku`）は、どれも印の絵と位置を持つのに、使われていない。
- **何を変えるか**: 通信中の印（1 枚の動く絵で持つ場合を含む）と、進み具合の字を、バルーンの定義どおりに出す。SSTP の印と送り主は、描けるようにして、値を受け取る口だけを作る。MCP から届いた台本では今から出し、ほかの SSTP は `sstp-receive` が値をつないだ後に出る。普通のバルーンにもシェル内バルーン（箱）にも同じ規則を使う。

出どころは `brief.md`（後の節が前の節を上書きする）。範囲は「2026-10-23 棚卸㉙の追記」「2026-12-04 棚卸㊽の再測定」と、それより後の申し送りで決まる。区分は A（開発者の指示）。矢印・手動スクロール・クリック待ちの印は範囲に入らない。

この文書は文書だけのウェーブ（クラウドの Linux）で書いた。Windows での実行と SSP での測りはしていない。

## Introduction

### 正典が書いていること（ukadoc・2026-12-23 に MCP で取得）

| 記号 | 項目 | 逐語（抜き書き） | 既定値 |
| ---- | ---- | ---- | ---- |
| C1 | `onlinemarker.filename` | 「オンライン表示の画像ファイル名を指定する。拡張子は不要。例えばonlineと設定すると、online0・online1・online2…の順に画像を読み込み、オンライン中にアニメーション表示する。」 | 「online / 個別 : onlines,onlinek,onlinep*def」 |
| C2 | `onlinemarker.interval` | 「オンライン表示のアニメーション表示切り替え間隔。負荷が必要以上に増えるのを避けるため、50ミリ秒未満は設定できない。」 | 「500ミリ秒」 |
| C3 | `onlinemarker.x`・`.y` | 「オンライン表示のX座標。」「オンライン表示のY座標。」 | 「不明」 |
| C4 | `sstpmarker.filename` | 「SSTPマーカーの画像ファイル名を指定する。拡張子は不要。」 | 「sstpまたはsstp_new / 個別 : sstp_news,sstp_newk,sstp_newp*def」 |
| C5 | `sstpmarker.x`・`.y` | 「SSTPマーカーのX座標。」「SSTPマーカーのY座標。」 | 「不明」 |
| C6 | `sstpmessage.x`・`.y` | 「SSTPメッセージの表示開始位置X座標。」「…表示開始位置Y座標。」 | 「不明」 |
| C7 | `sstpmessage.xr` | 「SSTPメッセージの表示終了位置X座標。左起点。（※負値を指定すると右起点）横書き（verticalが0）のときのみ使用される。」 | 「不明」 |
| C8 | `sstpmessage.yb`（SSP 2.8.83） | 「SSTPメッセージの表示終了位置Y座標。上起点。（※負値を指定すると下起点）縦書き（verticalが1）のときのみ使用され、横書きでは無視される。」 | 「不明」 |
| C9 | `sstpmessage.font.*` | `name`「SSTPメッセージに使用するフォント。」・`height`「高さ方向の大きさ(単位はピクセル：ポイントではない)」・`color.r/g/b`「(0～255)」 | `name`＝「ＭＳ ゴシック」・`height`＝「10」・`color.r`＝「0」・`color.g`＝「0」・`color.b`＝「192」 |
| C10 | `number.xr`・`number.x`（`.x` は SSP 2.8.83） | `xr`「カウンタ数値のX座標。右起点。number.xと同じもの。」、`x`「横書き（verticalが0）では数値の右端（＝数値が伸びていく先の端）を指す。縦書きでは数値が置かれる列の位置になり、…」 | 「不明」 |
| C11 | `number.y`・`number.yb`（`.yb` は SSP 2.8.83） | `y`「横書き（verticalが0）では数値の上端を指す。縦書きでは数値の下端になる（縦書きの数値は下端を基準に上へ向かって伸びる）。」、`yb`「number.yと同じもので、縦書きで下端が基準になることを明示したい場合のための別名。」 | 「不明」 |
| C12 | `number.font.*` | `name`「カウンタ数値に使用するフォント。」・`height`「(単位はピクセル：ポイントではない)」・`color.r/g/b`「(0～255)」 | `name`＝「ＭＳ ゴシック」・`height`＝「10」・`color.r/g/b`＝どれも「0」 |
| C13 | 座標の脚注 *1 | 「マイナス座標を指定するとベースとなる画像の右下からの相対座標となる。何かの理由でどうしてもマイナス座標を指定したい場合は、--数値、と指定すること（マイナス2つ）。」 | — |
| C14 | `\![set,balloonnum,ファイル名,現在の数,最大数]` | 「ファイル受信時に表示されるデータ書式を表示する。表示先は現在のスコープが所属するバルーン。各引数は省略可。消去する場合は全引数を省略するか空欄にする。」「ゴースト終了か、ネットワーク更新など本来この部分を使う機能が発動するまで有効。」 | — |
| C15 | `\![set,balloonmarker,マーカー表示文字列]` | 「SSTP受信時に表示するマーカー文字列を表示する。表示先は現在のスコープが所属するバルーン。表示文字列は省略可。消去する場合は引数を省略するか空欄にする。」「ゴースト終了か、SSTP受信など本来この部分を使う機能が発動するまで有効。」「消去は「このタグで指定した文字列を取り消す」という意味で、マーカーそのものを隠すものではない。SSTPで受信したスクリプトの再生中に消去すると、既定の送信元表示（from 送信元）に戻る。また、SSTPやSHIORIのMarkerヘッダでマーカー文字列が指定されている場合はそちらが優先され、このタグの指定は表示されない。」 | — |
| C16 | `\![enter,onlinemode]`・`\![leave,onlinemode]` | `enter`「オンラインマーカーを強制的に表示する。相方側に表示内容があり、本体側バルーンに表示内容がない場合でも、本体側バルーンが表示される。ゴースト終了まで有効。」、`leave`「オンラインマーカーを強制的に非表示にする。」 | — |
| C17 | `vertical` | 「座標自体は今までどおりバルーン画像の左上を原点として書けばよい。」「SSTPマーカーの送信元表示とネットワーク更新の進捗表示も縦書きで描画される。」 | 「0（横書き）」 |
| C18 | バルーンのフォルダの構成 | `online*.png`「ネットワーク情報受信中に表示される画像。番号順にアニメーションを繰り返す。」、`sstp_new*.png`「SSTP受信時に、送信者情報などを表示する際に使用される画像（sstp.pngと異なりこの用途専用）。」 | — |
| C19 | `overlay_outside_balloon` | 「数値が1だった場合は、オンライン表示・SSTPマーカー等の画像パーツをバルーンの外にも描画できるようにする。」 | 「0」 |

### 正典が書いていないこと

印の座標が無いときの置き場、進み具合の字の並べ方、通信中の印を出すバルーンの選び方、1 枚の動く絵の扱いは、正典に無い。この文書では答えを決めて下の「決めたこと」に並べ、測って直しうる所に【仮定】の印を付けた。SSP で測って決める点は要件 12 に集めた。

### 検体（リポジトリの中のバルーン）

| バルーン | オンラインの印 | SSTP の印 | 座標（descript.txt） |
| ---- | ---- | ---- | ---- |
| `areka-balloon`（既定） | `online0.webp` 1 枚（77×36・3 コマ・1 コマ 300 ミリ秒・終わりなし） | `sstp.png` | `onlinemarker` 4,-39・`sstpmarker` 10,-15・`sstpmessage` 20,-17・`number.xr` -25・`number.y` -18。面ごとの上書きあり（`onlinemarker.x` は面 0 で 3、面 1 で 12） |
| `bottle`（`dot_sakura` の同梱） | `online0`〜`online15` の PNG 16 枚と、番号の無い `online.png` | `sstp.png` | `areka-balloon` と同じ（面ごとの上書きも同じ） |
| `StayseeBalloon` | `online0`〜`online8` の PNG 9 枚 | `sstp.png` | `onlinemarker` 122,-160・`sstpmarker` 16,-35・`sstpmessage` 28,-37・`number.xr` -38・`number.y` -37 |
| `emo2-kakukaku`（`emo2` の同梱） | `online0`〜`online3` の PNG 4 枚 | `sstp.png` と `sstp_new.png` の両方 | `onlinemarker` 16,6・`sstpmarker` 17,-17・`sstpmessage` 30,-18・`number.xr` -29・`number.y` -18。本体の面 0 で上書きあり（`onlinemarker` 236,22 など） |
| `claudia`・`claudia_vertical`（`claudia` の同梱） | `online0`〜`online3`（本体）と `onlineb0`〜`onlineb3`（相方）の PNG 4 枚ずつと、番号の無い `online.png`・`onlineb.png` | `sstp.png`（本体）と `sstpb.png`（相方） | `claudia` は `onlinemarker` 26,-24・`sstpmarker` 26,-20・`sstpmessage` 38,-22・`number.xr` -28・`number.y` -20。`claudia_vertical` は 17,-33・17,-29・29,-31・-22・-31。どちらも `onlinemarker.interval,400` |

`onlinemarker.interval` と名前の鍵（`onlinemarker.filename`・`sstpmarker.filename`）を書いた検体は `claudia` の 2 つだけで、名前の鍵は相方の面ごとの設定ファイル（`balloonk0s.txt` など）に在る。縦書きの別名の鍵（`number.yb`・`sstpmessage.yb`）を書いた検体は無い。

### 用語

- **状態の印**: この spec が出す 4 つ（オンラインの印・進み具合の字・SSTP の印の絵・送り主の字）をまとめた呼び名。
- **普通のバルーン**: バルーンのフォルダの絵で出る窓。**箱**: シェルが定義するシェル内バルーン。
- **通信中**: ネットワーク更新の標準の手続きの間と、URL からのインストールの取得の間。今の SHIORI の `Status` に `online` が載る区間と同じ。

## 決めたこと（2026-12-23 要件の討議・開発者が推奨案を一括で承認）

本文の【決め・Qn】は下の答えのこと。【仮定】と【仮定・Qn】は、SSP で測って違えば直す所（要件 12.2）。

| 番号 | 決め | 理由 | 測るか | 本文 |
| ---- | ---- | ---- | ---- | ---- |
| Q1 | `\![enter,onlinemode]`・`\![leave,onlinemode]` をこの spec で持つ。字の無い本体側のバルーンは、本体側以外が見えている間だけ開き、一緒に閉じる。本体側の今の面が箱を持つときは開かない | 引き受ける spec が無い。通信をせずに印を確かめる手段にもなる | — | 5 |
| Q2 | `\![set,balloonmarker,…]` をこの spec で持つ | 引き受ける spec が無い。描く仕組みは送り主の表示と同じ。`dump_balloon` の `hide` が除く相手でもある | — | 9 |
| Q3 | areka 自身のネットワーク更新の進み具合も、同じ場所に出す | 正典はこの場所を「ネットワーク更新など本来この部分を使う機能」と書く（C14） | — | 7 |
| Q4 | 0 番の 1 枚だけの動く絵は、絵の中の時間割りで動かす。`onlinemarker.interval` は使わない。1 コマは最短 50 ミリ秒とする。2 枚以上の連番に混ざった動く絵は 1 枚目のコマだけを使う | `areka-balloon` の印はコマの時間を絵の中に持つ。`interval` は絵の「切り替え」の間隔（C2）で、1 枚なら切り替えが無い。50 ミリ秒の下限は正典の負荷の理由（C2）にそろえる | — | 4 |
| Q5 | 通信中の印は、表示中で印の絵と座標がそろったバルーンすべてに、どのゴーストでも出す。通信だけを理由に隠れたバルーンは開かない | 個別の既定名は本体以外にも出る前提の名前。今の `Status` の `online` も全部のゴーストに載る | 測る | 3・5 |
| Q6 | 座標が無ければ、出さずに記録を残す | 正典は「不明」。矢印では SSP に既定の置き場があったので、測ったら置き換える | 測る | 1.6 |
| Q7 | 進み具合の字は `テスト表示 1/5` の形で並べ、ネットワーク更新では 1 から数える | 正典は「データ書式」とだけ書く | 測る | 6.3・7.1 |
| Q8 | 通信中の `\![leave,onlinemode]` は印を隠し、次の通信が始まったら普段の出方へ戻す | 隠したままにすると、後の通信が見えなくなる | — | 5.4 |
| Q9 | `\![set,balloonmarker,…]` だけのときも SSTP の印の絵を出す | 正典の `hide` の説明が、このタグの表示を「SSTPマーカー」に含める | 測る | 9.2 |
| Q10 | `overlay_outside_balloon` は持たない。バルーンの絵の外は切る | 窓の大きさを変える別の仕事になる | — | 10.3 |
| Q11 | MCP の `sakurascript` で届いた台本は SSTP で届いたと扱い、送り主を `MCP (local)` とする。SHIORI が自分で送った台本（post）は扱わない。brief の「画面に出るのは SSTP の受信の後」を改めた | SSP 2.9.07 の実測で、MCP の台本に `from MCP (local)` が出た（`completed/areka-P0-mcp-dump-images/research.md` 8.1） | 実測済み | 8.8 |
| Q12 | 既定バルーンの説明書（`readme.txt`）の「areka でまだ出ないもの」の節を直し、書庫を作り直す | 今の文は古い（矢印は既に出る） | — | 11.6 |
| Q13 | 台詞が箱に出ているスコープでは、進み具合の字とマーカーの文字列も箱に出す | 箱を持つ面では普通のバルーンが開かず、固定すると字がどこにも出ない | — | 6.10・7.1・9.1 |
| Q14 | SSTP の印は、本体と、その台本が切り替えたスコープに出す。印だけを理由にバルーンは開かない | 字の無い台本でも本体側の絵に印が写った実測がある（Q11 と同じ出どころ） | 測る | 8.2 |
| Q15 | spec は分けず 1 本で進める（討議のときのタスクの見込みは 14〜18。分解した結果は 28） | 面・状態・鍵の部品を共有する | — | — |

## Boundary Context

- **In scope**:
  - `onlinemarker.{filename,x,y,interval}`・`sstpmarker.{filename,x,y}`・`number.{xr,x,y,yb}`・`number.font.*`・`sstpmessage.{x,xr,y,yb}`・`sstpmessage.font.*` の読み取り（面ごとの設定ファイルと、箱の定義を含む）。
  - オンラインの印と SSTP の印の絵の名前の選び方（本体・相方・三人目以降と旧名）。
  - 通信中にオンラインの印を出して動かすこと。1 枚の動く絵を含む。
  - `\![set,balloonnum,…]` と、ネットワーク更新の進み具合の字（Q3）。
  - SSTP の印と送り主の表示、その値を受け取る口（今は MCP の台本だけが値を渡す・Q11）。
  - `\![enter,onlinemode]`・`\![leave,onlinemode]`（Q1）と `\![set,balloonmarker,…]`（Q2）。
  - MCP の `dump_balloon` の絵に写すことと、`hide` で除くこと。
- **Out of scope**:
  - 矢印と手動スクロール（完了 `balloon-scroll-arrows`）、クリック待ちの印 `clickwaitmarker.*`（`click-wait-tag`）、行の中の印 `\![*]`（完了）。
  - SSTP の受信（`sstp-receive`）。SHIORI の応答の `Marker`・`MarkerSend` ヘッダを読むこと（持ち主なし。口は文字列を受けられる形にする）。
  - `overlay_outside_balloon`（Q10）。
  - 面の偶奇・`defaultsurface`・入力の箱の絵（`balloon-canon-residue`）。
  - フォントファイルの読み込み（`balloon-font-file`）、縦中横と禁則（`text-typesetting`）。
  - OS の通知（`tasktray-balloon`。名前は似ているが、バルーンの窓とは別の物）。
  - `\![execute,http-get,…]` などの通信のタグ（areka に無い）と、そのオプション `--nodescript`。
  - ネットワーク更新のイベントの順（`network-update-canon-order`）。
- **Adjacent expectations**:
  - `sstp-receive`: この spec の口へ、送り主の名前・`Marker` の文字列・表示の要否（`Option: nodescript`）を渡す。先に着地した側が口を置く。
  - `balloon-font-file`: `number.font.name`・`sstpmessage.font.name` にフォントファイルを書けるようにする。この spec は、台詞の書体と同じ選び方を使うので、着地の順はどちらでもよい。
  - `click-wait-tag`・`balloon-canon-residue`・`talk-fast-forward`: 印の絵の選びの表、または台本の命令の受け取り手の表を共有する。先に設計が `main` に入った側の決めに従う。
  - `network-update-canon-order`: 同じファイルの取り直しや順が変わっても、進み具合の字は「今ダウンロードを始めたファイル」を映すだけなので変えずに済む。
  - `ukadoc-catalog-refresh`: `number.x`・`number.yb`・`sstpmessage.yb` は、網羅台帳の元になる写しに載っていない。台帳の行は同 spec が写しを更新した後に足す。
  - 網羅台帳の持ち主の登記は、実装を始めるときに行う（文書だけのウェーブの約束）。

## Requirements

### Requirement 1: 状態の印の鍵を読む

**Objective:** As a バルーンの作者, I want descript.txt に書いた状態の印の位置・書体・間隔が読まれること, so that SSP 向けに作ったバルーンが areka でも作ったとおりに見える

#### Acceptance Criteria

1. When バルーンが読み込まれた, the areka shall descript.txt の状態の印の鍵（Boundary Context の In scope の 1 つ目）を読み、書かれていない書体と間隔には正典の既定値（C2・C9・C12）を使う。
2. When 面ごとの設定ファイル（`balloons*s.txt` など）に状態の印の鍵が書かれている, the areka shall その面を出す間、descript.txt の値をその値で上書きする。自分の設定ファイルを持たない面には、面 0 の設定（descript.txt に面 0 の設定ファイルを重ねた値）を使う。
3. When シェル内バルーンの定義に状態の印の鍵が書かれている, the areka shall 同じ読み方で読み、箱の大きさをバルーンの絵の大きさとみなして座標を求める。
4. The areka shall 座標を脚注 *1（C13）のとおりに読む。0 以上は左上から、マイナスは右端・下端から、`--数値` はマイナスの座標そのものとする。
5. The areka shall `number.x` と `number.xr`、`number.y` と `number.yb` をそれぞれ同じ鍵の別名として扱う。同じファイルに両方が書かれているときは `number.xr`・`number.y` を使い【仮定】、面ごとの設定ファイルに書かれた方は、どちらの名前でも descript.txt の値に勝つ。
6. If 印か字の x と y の片方でも書かれていない, then the areka shall その印や字を出さず、足りない鍵の名前を記録に残す【仮定・Q6】。
7. If 座標・大きさ・色・間隔の値が数として読めないか、色が 0〜255 の外、または字の大きさが 0 以下である, then the areka shall その鍵を書かれていないものとして扱い、鍵の名前と値を警告として記録に残す。
8. If `onlinemarker.interval` に 50 未満の数が書かれている, then the areka shall 50 ミリ秒として扱い、警告として記録に残す【仮定】。
9. The areka shall 状態の印の鍵を持たないバルーンの見え方を、この spec の前から変えない。

### Requirement 2: 印の絵を選ぶ

**Objective:** As a バルーンの作者, I want 本体・相方・三人目以降で別々の印の絵を用意でき、無ければ共通の絵が使われること, so that 正典どおりの名前で作ったバルーンがそのまま動く

#### Acceptance Criteria

1. While `onlinemarker.filename` が書かれていない, the areka shall オンラインの印の名前を次の順で探す。本体は `onlinep0def`→`onlines`→`online`、相方は `onlinep1def`→`onlinek`→`onlinep0def`→`onlines`→`online`、三人目以降は `onlinep{n}def`→`onlinek`→`onlinep0def`→`onlines`→`online` とする（矢印の絵と同じ順）。
2. While `sstpmarker.filename` が書かれていない, the areka shall SSTP の印の名前を次の順で探す。本体は `sstp_newp0def`→`sstp_news`→`sstp_new`→`sstp`、相方は `sstp_newp1def`→`sstp_newk`→本体の順、三人目以降は `sstp_newp{n}def`→`sstp_newk`→本体の順とする。`sstp_new` と `sstp` の両方があれば、この用途専用の `sstp_new` を使う【仮定】。
3. Where 名前の鍵が書かれている, the areka shall その名前を順の先頭に置く。If その名前の絵が無い, then the areka shall 残りの順で探し直し、警告として記録に残す。
4. When オンラインの印を選ぶ, the areka shall 0 番の絵がある最初の名前を採り、その名前の 0 番から番号が途切れる手前までを 1 組の連番とする。別の名前の絵で欠けた番号を埋めない【仮定】。
5. The areka shall 番号の無い絵（例 `online.png`）をオンラインの印に使わない。
6. The areka shall 絵の名前を大文字と小文字を区別せずに照らし、`.png` と `.webp` を受け、同じ名前で両方あれば `.png` を採る（今のバルーンの絵と同じ）。
7. When 箱の印の絵を選ぶ, the areka shall シェルのフォルダを先に探し、無ければそのスコープが使っているバルーンの印の絵を使う（矢印と同じ）。
8. If 印の絵が 1 枚も見つからない, then the areka shall その印を出さず、字（進み具合・送り主）は絵の有無に関わらず出す。
9. If 連番の途中の絵が読めない, then the areka shall 場所と理由を警告として記録に残し、読めた絵だけで動かす。

### Requirement 3: 通信中にオンラインの印を出す

**Objective:** As a ゴーストの利用者, I want 通信中であることがバルーンの印で分かること, so that ゴーストが待っている理由が分かり、通信の途中で areka を終えずに済む

#### Acceptance Criteria

1. While 通信中で、バルーン（箱を含む）が表示されている, the areka shall そのバルーンにオンラインの印を、要件 1 の座標を左上として出す。
2. When 通信中にバルーンが新しく表示された, the areka shall 次の描画でそのバルーンに印を出す。
3. When 通信が成功・失敗・中断のどれかで終わった, the areka shall 次の描画でオンラインの印を消す。
4. While 複数の通信が重なっている, the areka shall 最後の通信が終わるまで印を出し続ける。
5. While 通信中で、どのバルーンも表示されていない, the areka shall 印を出すためだけにバルーンを表示しない【仮定・Q5】。
6. While 通信中で、複数のゴーストが起動している, the areka shall どのゴーストの表示中のバルーンにも印を出す【仮定・Q5】。

### Requirement 4: オンラインの印を動かす

**Objective:** As a バルーンの作者, I want オンラインの印を連番の絵でも 1 枚の動く絵でも持てること, so that 古い作りのバルーンはそのまま動き、新しいバルーンは絵を 1 枚で済ませられる

#### Acceptance Criteria

1. While 連番が 2 枚以上のオンラインの印が出ている, the areka shall 0 番から番号の順に `onlinemarker.interval` の間隔で絵を替え、最後の次は 0 番へ戻る。
2. While 連番が 0 番の 1 枚だけで、その絵が動く絵（動く WebP・APNG）である, the areka shall 絵の中に書かれたコマの時間で動かし、50 ミリ秒未満のコマは 50 ミリ秒とする【決め・Q4】。
3. Where 要件 4.2 の印に `onlinemarker.interval` も書かれている, the areka shall 絵の中の時間を使い、`onlinemarker.interval` を使わなかったことを記録に残す【決め・Q4】。
4. If 2 枚以上の連番に動く絵が混ざっている, then the areka shall その絵の 1 枚目のコマを静止画として使い、そのことを記録に残す【決め・Q4】。
5. While 連番が 0 番の 1 枚だけで、その絵が静止画である, the areka shall その絵を動かさずに出す。
6. When 動く絵の繰り返しの回数が決まっている, the areka shall その回数を守って最後のコマで止め、印が次に出るときに最初から動かす（バルーンの面の動く絵と同じ決まり）。
7. When 印が出た, the areka shall 0 番の絵（動く絵なら 1 枚目のコマ）から始める。
8. The areka shall 出すべき絵を、印が出てから実際に過ぎた時間で決める。画面の更新が遅れても、遅れを後の絵へ持ち越さない。
9. While オンラインの印が出ていない, the areka shall 印の絵を替えるための描き直しをしない。

### Requirement 5: 台本でオンラインの印を出し入れする【決め・Q1】

**Objective:** As a ゴーストの作者, I want 台本でオンラインの印を出し入れできること, so that ゴースト自身の通信や演出に、バルーンの印を使える

#### Acceptance Criteria

1. When 台本の `\![enter,onlinemode]` が再生された, the areka shall 通信中かどうかに関わらず、そのゴーストの表示中のバルーンにオンラインの印を出す。
2. While `\![enter,onlinemode]` が有効で、同じゴーストの本体側以外のバルーンだけが表示されている, the areka shall 本体側のバルーンも表示して印を出し（C16）、本体側以外のバルーンがすべて閉じたら本体側も閉じる。本体側の今の面が箱を持つときは、本体側のバルーンを表示しない【決め・Q1】。
3. The areka shall `\![enter,onlinemode]` の効果を、台詞が終わっても次の台詞が始まっても保ち、`\![leave,onlinemode]` かゴーストの終了（読み直しと切り替えを含む）で終える。
4. When 台本の `\![leave,onlinemode]` が再生された, the areka shall そのゴーストのオンラインの印を消す。通信中であれば、次の通信が始まるまで消したままにする【決め・Q8】。
5. The areka shall この 2 つのタグで、SHIORI へ渡す `Status` の `online` を変えない。
6. The areka shall この 2 つのタグで、ほかのゴーストのオンラインの印を変えない。

### Requirement 6: 台本で進み具合の字を出す

**Objective:** As a ゴーストの作者, I want `\![set,balloonnum,…]` でファイル受信の表示の場所に字を出せること, so that ゴースト自身の処理の進み具合を、台詞と混ぜずに見せられる

#### Acceptance Criteria

1. When 台本の `\![set,balloonnum,ファイル名,現在の数,最大数]` が再生された, the areka shall その字を、今のスコープのバルーンの `number.*` の位置・書体・色で出す。前の字があれば置き換える。
2. The areka shall この字を、本体・相方・三人目以降のどのスコープにも、スコープごとに別々に持つ。
3. The areka shall 字を「ファイル名」「空白 1 つ」「現在の数/最大数」の順に 1 行で並べる。省かれた引数の分は出さず、数が 1 つだけなら `/` を付けず、名前か数の片方だけなら空白を付けない【仮定・Q7】。
4. If 現在の数か最大数に数でない文字列が書かれている, then the areka shall その文字列をそのまま出す【仮定】。
5. When 引数がすべて省かれた、または空の `\![set,balloonnum]`・`\![set,balloonnum,,,]` が再生された, the areka shall 今のスコープの字を消す。
6. While バルーンが横書きである, the areka shall 字の右端を `number.xr`、上端を `number.y` に合わせ、字が増えたら左へ伸ばす。
7. While バルーンが縦書きである, the areka shall 字を縦書きで描き、下端を `number.y` に合わせて、字が増えたら上へ伸ばす。`number.xr` は字の列の右端とする【仮定】。
8. The areka shall この字を、台詞の消去・次の台詞の始まり・バルーンの表示と非表示をまたいで保ち、ゴーストの終了（読み直しと切り替えを含む）か、ネットワーク更新が同じ場所を使い始めたときに捨てる。
9. While 今のスコープのバルーンが表示されていない, when `\![set,balloonnum,…]` が再生された, the areka shall 字を覚え、バルーンを表示せず、次に表示されたときに字を出す【仮定】。
10. While 今のスコープの台詞が箱に出ている, the areka shall 進み具合の字を普通のバルーンでなくその箱に、箱の `number.*` の位置・書体で出す【決め・Q13】。台詞の行き先が替わったら、字も移す。

### Requirement 7: ネットワーク更新の進み具合を出す【決め・Q3】

**Objective:** As a ゴーストの利用者, I want ネットワーク更新がどのファイルの何番目まで進んだかがバルーンで分かること, so that 更新の残りの見当が付く

#### Acceptance Criteria

1. When ネットワーク更新がファイルのダウンロードを始めた, the areka shall 更新を起こしたゴーストの本体側のバルーンに、そのファイル名（更新の一覧に書かれた相対パス）・何番目か（1 から数える）・更新するファイルの総数を、要件 6.3 の並べ方と `number.*` の位置・書体で出す。箱との出し分けは要件 6.10 と同じとする。
2. When 次のファイルのダウンロードが始まった, the areka shall 字をそのファイルの物に置き換える。
3. When 更新が進み具合の字を使い始めた, the areka shall そのゴーストの台本が `\![set,balloonnum,…]` で出した字を全スコープで捨て、更新の後も戻さない（C14）。
4. When 1 回の更新で取り直す対象が全部終わった（成功・失敗・中断のどれでも）, the areka shall 進み具合の字を消す。対象と対象の間では消さない。
5. While 本体側のバルーンが表示されていない, the areka shall 進み具合を出すためだけにバルーンを表示しない【仮定】。
6. If 更新するファイルが 0 件である, then the areka shall 進み具合の字を出さない。
7. While 更新が進み具合の字を使っている, when 台本の `\![set,balloonnum,…]` が再生された, the areka shall 台本の字を出し、次のファイルのダウンロードが始まったら進み具合の字へ置き換える【仮定】。

### Requirement 8: SSTP の印と送り主を描き、値を受け取る口を持つ

**Objective:** As a SSTP の受信を後で作る開発者, I want SSTP で届いた台詞の印と送り主を描く側が先にできていること, so that 受信を作るときに、値を渡すだけで画面に出せる

#### Acceptance Criteria

1. The areka shall 台詞ごとに「SSTP で届いたか」「送り主の名前」「マーカーの文字列（省ける）」「SSTP の表示を出すか」を受け取る口を持つ。
2. While SSTP で届いた台詞がバルーンに出ていて、SSTP の表示を出す指定である, the areka shall 本体と、その台本が切り替えたスコープの、表示中のバルーン（台詞が箱に出ていればその箱）に、SSTP の印の絵を `sstpmarker.x`・`.y` の位置に出す。印を出すためだけにバルーンを表示しない【仮定・Q14】。
3. While 要件 8.2 の条件が成り立つ, the areka shall `sstpmessage.*` の位置・書体・色で字を 1 行出す。マーカーの文字列が渡されていればその文字列、無ければ `from 送り主の名前` とする（C15）。
4. While バルーンが横書きである, the areka shall 送り主の字を `sstpmessage.x` から右へ書き、`sstpmessage.xr`（無ければバルーンの絵の右端【仮定】）を越える分を切る。`sstpmessage.yb` は使わない。
5. While バルーンが縦書きである, the areka shall 送り主の字を縦書きで、字の列の左端を `sstpmessage.x` に合わせ【仮定】、`sstpmessage.y` から下へ書き、`sstpmessage.yb`（無ければバルーンの絵の下端【仮定】）を越える分を切る。`sstpmessage.xr` は使わない。
6. If 送り主の名前かマーカーの文字列に改行が含まれる, then the areka shall 改行を空白 1 つに替えて 1 行で出す【仮定】。
7. When SSTP でない次の台詞が始まった、またはそのバルーンの表示が終わった, the areka shall SSTP の印と送り主の字を消す。`\C` で前の台詞に続ける台本も「次の台詞」と数える。
8. When MCP の `sakurascript` で台本が届いた, the areka shall その台本を「SSTP で届いた」、送り主の名前を `MCP (local)` として口へ渡す。While SSTP の受信が areka に無い, the areka shall それ以外の台本（SHIORI が自分で送った台本を含む）をすべて「SSTP でない」として扱う【決め・Q11】。
9. The areka shall 口へ値を直接渡す決定論のテストで、要件 8.2〜8.7 を示す。

### Requirement 9: 台本でマーカーの文字列を出す【決め・Q2】

**Objective:** As a ゴーストの作者, I want `\![set,balloonmarker,…]` でバルーンの下側に短い文字列を出せること, so that 台詞の本文と分けて、出どころや補足を見せられる

#### Acceptance Criteria

1. When 台本の `\![set,balloonmarker,マーカー表示文字列]` が再生された, the areka shall その文字列を、今のスコープのバルーンに `sstpmessage.*` の位置・書体・色で出す（切り方は要件 8.4〜8.6、箱との出し分けは要件 6.10 と同じ）。
2. While 要件 9.1 の文字列が出ている, the areka shall SSTP の印の絵も出す【仮定・Q9】。
3. When 引数が省かれた、または空の `\![set,balloonmarker]` が再生された, the areka shall このタグで指定した文字列を取り消す。SSTP で届いた台詞の途中なら `from 送り主の名前` の表示へ戻す（C15）。
4. While SSTP で届いた台詞にマーカーの文字列が渡されている, the areka shall 渡された文字列を出し、このタグの文字列を出さない（C15）。SSTP の表示を出さない指定なら、どちらの文字列も出さない。
5. When SSTP で届いた台詞が始まった, the areka shall それまでにこのタグで指定した文字列を捨てる（C15）。
6. The areka shall このタグの文字列を、台詞の消去・次の台詞の始まり・バルーンの表示と非表示をまたいで保ち、ゴーストの終了（読み直しと切り替えを含む）で捨てる。
7. The areka shall このタグでバルーンを表示させず、スコープごとに別々の文字列を持つ。

### Requirement 10: 状態の印の見え方と、ほかの働きへの影響

**Objective:** As a ゴーストの利用者, I want 状態の印がバルーンの絵にそろって見え、台詞やクリックの邪魔をしないこと, so that 印が増えても今までと同じに読めて操作できる

#### Acceptance Criteria

1. The areka shall 状態の印をバルーンの絵と台詞の字より手前に出し、台詞を描いてよい範囲の外でも、バルーンの絵の中にある分は切らずに出す（矢印と同じ）。
2. The areka shall 状態の印の位置と大きさを、バルーンの絵と同じ拡大率で出す。拡大率が変わったら、次の描画で合わせる。
3. The areka shall 状態の印のうち、バルーンの絵（箱なら箱）の外に出る分を描かない（C19 の既定値 0）。
4. When `\b[ID]` などでバルーンの面が替わった, the areka shall 新しい面の鍵で状態の印を出し直し、出ている字の中身を変えない。
5. The areka shall 状態の印の座標を、縦書きでもバルーンの絵の左上を原点として読む（C17）。
6. When 状態の印の上で左ボタンが押された、またはホイールが回された, the areka shall 印が無いときと同じに扱う（早送り・選択肢・リンク・矢印・バルーンを閉じる働きを変えない）。
7. The areka shall 状態の印を台詞の字に数えない。バルーンが出る条件（要件 5.2 を除く）・時間切れ・スクロールの矢印が出る条件は、印の有無で変わらない。
8. When 普通のバルーンが MCP の `dump_balloon` で `hide` 無しに撮られた, the areka shall 出ている状態の印をすべて、画面と同じ位置で写す。
9. When `dump_balloon` の `hide` に `balloonmarker` が指定された, the areka shall SSTP の印の絵と、送り主の字・`\![set,balloonmarker]` の字を除いた絵を返す。
10. When `dump_balloon` の `hide` に `balloonnum` が指定された, the areka shall 進み具合の字を除いた絵を返す。ネットワーク更新の字も除く【仮定】。
11. When `hide` 付きで撮られた, the areka shall 画面の表示を変えず、`hide` で指定していない印（オンラインの印を含む）を絵に残す。

### Requirement 11: 記録と文書

**Objective:** As a areka の開発者, I want 印が出ない理由を記録から見分けられ、正典に無い決めが文書に残ること, so that 作者の問い合わせに答えられ、後の spec が同じ調べを繰り返さずに済む

#### Acceptance Criteria

1. When オンラインの印か SSTP の印の絵を選んだ, the areka shall スコープ・採った名前・枚数（無ければそのこと）を debug の水準で 1 回記録に残す。
2. When 状態の印を出し始めた、または消した, the areka shall スコープ・印の種類・きっかけを debug の水準で記録に残す。絵の切り替えごとの記録は残さない。
3. The areka shall この spec の台本の命令を「知っている命令」として扱い、台本の検査と記録で未知の命令と答えない。
4. The この spec shall 正典に無い点で areka が決めたこと（「決めたこと」の表）を、測った SSP の版と答えを添えて互換の対応表に載せる。
5. The この spec shall 網羅台帳の対象の行の持ち主・状態・注記を実装の後の姿に直す。`\![set,balloonmarker]` の注記の「続きがあることを示す印の文字」と、`\![set,balloonnum]` の注記の「何枚目かを示す表示」は、今の正典（C14・C15）と違うので書き直す。
6. The この spec shall 既定バルーンの説明書の「areka でまだ出ないもの」の節から、出るようになった印と数字と、今は使われている「面 1 以降の面別の設定」の行を除く【決め・Q12】。
7. The この spec shall MCP の `dump_balloon` と SSP との差の文書のうち、「送り主の印と `balloonnum` の文字は描いておらず、写らない」と書く行を、今の姿に直す。

### Requirement 12: SSP での測りと受け入れの確認

**Objective:** As a areka の開発者, I want 正典に無い振る舞いを SSP で測り、実機で見え方を確かめること, so that 仮の決めが外れたまま着地しない

#### Acceptance Criteria

1. The この spec shall 実装の最初に、Windows の PC で開発者の許しを得て、次の点を SSP で測る。
   - ⑴ `onlinemarker`・`sstpmarker`・`sstpmessage`・`number` の座標が無いときの置き場（Q6）
   - ⑵ `\![set,balloonnum,…]` の字の並べ方。引数を省いた形と、数でない値を含む（Q7）
   - ⑶ `\![enter,onlinemode]` と通信中に、どのスコープのバルーンに印が出るか（Q5）
   - ⑷ `\![set,balloonmarker,…]` だけで印の絵が出るか（Q9）
   - ⑸ `sstpmessage.xr` が無いときの切れる位置
   - ⑹ 縦書きでの `number.*`・`sstpmessage.*` の置き場
   - ⑺ `.webp` の名前の印（動く 1 枚を含む）を SSP が読むか
   - ⑻ `sstp.png` と `sstp_new.png` の両方があるときに使われる絵
   - ⑼ `onlinemarker.interval` に 50 未満を書いたときの間隔
   - ⑽ 字の無い台詞や、相方だけが話す台詞が SSTP で届いたとき、どのスコープのバルーンに SSTP の印が出るか
2. If 測りの答えが【仮定】と違った, then the この spec shall 要件を SSP に合わせて改訂するか、areka の決めとして残すかを開発者に諮り、結果を要件と互換の対応表に残す。
3. The この spec shall 次の点を、実機を使わない決定論のテストで固定する。鍵の読み（要件 1）、絵の選び（要件 2）、経過時間から選ぶ絵（要件 4）、台本の命令で変わる状態（要件 5・6・9）、更新の進み具合（要件 7）、`dump_balloon` の `hide`（要件 10.8〜10.11）、SSTP の印を出すスコープと MCP の台本の扱い（要件 8.2・8.8）。
4. The この spec shall 検体の表のバルーンで、絵の選びの答え（`areka-balloon` は 1 枚の動く絵、`bottle` は 16 枚、`StayseeBalloon` は 9 枚、`emo2-kakukaku` は 4 枚と `sstp_new`、`claudia` の相方は `onlineb` の 4 枚と `sstpb`）をテストで固定する。
5. When 実装が終わった, the この spec shall 実機で、既定のバルーンと `emo2-kakukaku` にオンラインの印・進み具合の字・マーカーの文字列が出ることと、MCP の台本で `from MCP (local)` が出ることを、撮った絵で確かめる。

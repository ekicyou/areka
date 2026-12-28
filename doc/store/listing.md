# ストアの掲載情報

Microsoft Store の申請で、開発者が Partner Center（ストアの開発者向けの管理画面）に入れる文と、画面で選ぶ項目の答えの案です。見出し 1 つが、画面の欄 1 つに当たります。

## 使い方

- `text` の囲みの中を、そのまま欄に写します。囲みの外は、開発者向けの説明です。
- 掲載情報のページは、言語ごとに分かれています。日本語の文を日本語のページに、英語の文を英語のページに入れます。パッケージの言語は日本語だけなので、英語のページは「Store listings」の「Manage additional languages」で足します。
- ◆ の付いた見出しは、Windows の通知の働きに触れる下書きです。働きが `main` に入った後に、実際の動きと照らして直します。それまでは申請に使いません。
- 初回の申請では、「What's new in this version」を空にします。
- パッケージの名前や製品 ID など、ストアが割り当てた値は、この文書に書きません。

欄の上限と決まりは次のとおりです（2026-12-28 に確かめました）。

| 欄 | 上限と決まり | 出どころ |
|---|---|---|
| 説明 | 10,000 字。書式なしの文だけ。URL は入れない | [Add and edit Store listing info](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-and-edit-store-listing-info) |
| 短い説明 | 1,000 字。画面によっては先頭の 270 字だけが出るので、270 字より短くする | 同じページ |
| 主な機能 | 20 個まで、1 個 200 字まで。行頭の記号は付けない | 同じページ |
| 検索の語 | 7 個まで、1 個 40 字まで、全部で 21 語まで | [Add additional information](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-additional-information) |
| 検索の語 | 値段の語と、ほかの製品の名前を入れない | [Microsoft Store Policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) の 10.1.3 |
| 追加のライセンス条項 | 10,000 字。URL を 1 つだけ入れるとリンクになり、文を入れると書式なしで出る | [Add additional information](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/add-additional-information) |
| 画面の写し | PNG、1366×768 以上、50 MB 以下。1 枚以上、10 枚まで。添える文は 200 字まで | [Add app screenshots, images, and trailers](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/screenshots-and-images) |

## 掲載情報のページ（Store listings）

### 名前（Product name）

日本語と英語のどちらのページでも、予約した名前から選びます。

```text
areka
```

### 説明（Description）◆

通知に触れているのは、日本語の「主な機能」と英語の「Main features」の、それぞれ最後の項目です。

日本語:

```text
areka は、デスクトップにキャラクターを表示する Windows 用のアプリです。

キャラクターは吹き出しで話し、マウスで触ると反応します。話す内容と反応のしかたは、キャラクターによって違います。areka では、デスクトップに住むキャラクターを「ゴースト」と呼びます。絵や台詞は、それぞれのゴーストの作者が作った物で、areka はそれを動かします。

2 つのゴースト「えも？？」と「窓際のぱすたさん」が最初から入っているので、入れてすぐに使えます。初めての起動では「えも？？」が出ます。

【主な機能】
・「伺か」用に配られているゴーストを、後から入れて使えます。キャラクターの見た目（シェル）と吹き出し（バルーン）も足せます。
・ゴースト・シェル・バルーンを、右クリックメニューから切り替えられます。配布元に新しい版があるときは、メニューから更新できます。
・2 つ以上のゴーストを並べて表示できます。1 つずつ交代で表示する「交代モード」もあります。
・ゴーストの大きさを、25% から 400% の間で変えられます。
・Claude Desktop（別に入れる AI のアプリ）とつなぎ、AI からゴーストに話させることができます。
・ほかのアプリが出した Windows の通知を、ゴーストに渡せます。右クリックメニューの「通知を受け取る」を選ぶまで、通知は読まれません。反応するかどうかと、話す内容は、ゴーストによって違います。

【お使いになる前に】
・α 版（開発の途中の版）です。今後、動きが変わることがあります。「伺か」用のゴーストの中には、表情や演出の一部が欠けたり、一部の働きが使えなかったりする物があります。
・画面の文と、最初から入っているゴーストの台詞は、日本語だけです。
・Windows 11 以降の 64 ビット版（x64・arm64）で動きます。Windows 10 には対応していません。
・後から入れるゴーストは、それぞれの作者が作った物で、中にプログラムを含むことがあります。入手元を確かめて、信頼できる物だけを入れてください。
・areka をアンインストールすると、後から入れたゴーストと、areka の記憶も一緒に消えます。メニューの「置き場」で足したフォルダの中の物と、一時ファイルは残ります。

areka は無料で、広告もアプリ内の購入もありません。
```

English:

```text
areka is a Windows app that displays characters on your desktop.

The characters talk in speech bubbles and react when you touch them with the mouse. What they say and how they react depends on the character. In areka, a character that lives on your desktop is called a "ghost". The artwork and lines are made by each ghost's own author, and areka runs them.

Two ghosts, "えも？？" (Emo??) and "窓際のぱすたさん" (Pasta in Windows), are included, so you can start right after installation. "えも？？" appears the first time you start areka.

IMPORTANT: The user interface and the lines spoken by the included ghosts are in Japanese only.

MAIN FEATURES
- Install more ghosts made for "Ukagaka", a Japanese style of desktop characters. You can also add new looks for characters (shells) and speech bubbles (balloons).
- Switch ghosts, shells, and balloons from the right-click menu. When their distributor offers a new version, you can update them from the menu.
- Show two or more ghosts side by side, or use the rotation mode to show one ghost at a time.
- Change the size of a ghost between 25% and 400%.
- Connect Claude Desktop (an AI app you install separately) and let the AI make a ghost talk.
- Pass Windows notifications from other apps to your ghosts. No notification is read until you choose "通知を受け取る" (Receive notifications) in the right-click menu. Whether a ghost reacts, and what it says, depends on the ghost.

BEFORE YOU INSTALL
- areka is an alpha version, which means it is still in development. Its behavior may change. With some ghosts made for "Ukagaka", some expressions, effects, or functions are missing.
- areka runs on 64-bit Windows 11 or later (x64 and arm64). Windows 10 is not supported.
- Ghosts you add are made by their own authors and may contain programs. Check where they come from, and install only ghosts you trust.
- Uninstalling areka also deletes the ghosts you added and the data areka has saved. Items in folders you added with "置き場" (Folders) in the menu, and temporary files, remain.

areka is free, with no ads and no in-app purchases.
```

### 短い説明（Short description）

日本語:

```text
デスクトップで暮らすキャラクターと過ごすアプリです。吹き出しで話しかけてきて、マウスで触ると応えます。キャラクターは後から増やせます。α 版で、画面の文と同梱のキャラクターの台詞は日本語だけです。
```

English:

```text
Keep company with characters who live on your desktop. They talk to you, respond to your touch, and you can add more of them. Alpha version. The user interface and the included characters' lines are in Japanese only.
```

### 主な機能（Product features）◆

1 行を 1 つの欄に入れます。通知に触れているのは最後の行です。

日本語:

```text
デスクトップのキャラクターと、吹き出しやマウスでやり取りする
「伺か」用に配られているゴースト（キャラクター）を、後から入れて増やす
見た目（シェル）と吹き出し（バルーン）を替える
ゴースト・シェル・バルーンを、メニューから新しい版に更新する
2 つ以上のゴーストを並べる、または 1 つずつ交代で表示する
ゴーストの大きさを 25% から 400% の間で変える
Claude Desktop（別に入れる AI のアプリ）から、ゴーストに話させる
選んだときだけ Windows の通知をゴーストに渡す（反応はゴーストによって違う）
```

English:

```text
Interact with desktop characters through speech bubbles and the mouse
Add more ghosts (characters) made for "Ukagaka"
Change a character's look (shell) and speech bubble (balloon)
Update ghosts, shells, and balloons from the menu
Show two or more ghosts side by side, or one at a time in rotation
Change the size of a ghost between 25% and 400%
Let Claude Desktop (an AI app you install separately) make a ghost talk
Pass Windows notifications to your ghosts, only if you choose to (reactions depend on the ghost)
```

### 検索の語（Keywords）

1 行を 1 つの語として入れます。この欄の前の名前は「Search terms」です。

日本語:

```text
デスクトップマスコット
デスクトップキャラクター
デスクトップアクセサリー
マスコット
キャラクター
ゴースト
吹き出し
```

English:

```text
desktop mascot
desktop character
desktop companion
mascot
character
ghost
speech bubble
```

「伺か」は、ほかのソフトの名前としても使われてきたので入れていません。

### 追加のライセンス条項（Additional license terms）

空にすると、ストアの標準の条項（Standard Application License Terms）が使われます。areka 本体の MIT ライセンスと、同梱物の作者の条件を示すために、次の文を入れます。同梱物の条件は、`dist/README.txt` の「同梱物とライセンス」と同じ内容にします。

日本語:

```text
1. areka 本体

areka 本体は、次の MIT ライセンスで配布します。このライセンスは本体だけのもので、下の 2 の同梱物には及びません。

MIT License

Copyright (c) 2026 ekicyou

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

本体が使っているライブラリの著作権表示とライセンスは、右クリックメニューの「情報」の「バージョン情報」で読めます。

手の形のカーソル 2 つの絵は、Ideogram で作りました（fal 経由で生成・Powered by Ideogram）。本体の一部として MIT ライセンスで配ります。

2. 同梱のゴースト・シェル・バルーン

同梱のゴースト・シェル・バルーンは、それぞれの作者の条件に従います。

・ゴースト「えも？？」の辞書とスクリプト
　作者: えちょ（ekicyou）。ゴーストの中に利用条件の記載はありません。

・「えも？？」のシェル「コンフィズリー」
　作者: ゆゆぴか。「えも？？」の絵として使えますが、シェルを抜き出して利用することはできません。作者は、フリーシェルとしての再配布、伺か関連物以外での使用、商用利用、立ち絵の左右反転を禁じています。

・「えも？？」のシェル「City-Pop'n」
　作者: 大槻。作者は、改変や転用、伺かのゴースト以外での使用を自由としています。ただし、「コンフィズリー」と 1 つのシェルにまとまっているため、シェルごと抜き出して利用することはできません。

・ゴースト「窓際のぱすたさん」の辞書とスクリプトと、中に入っている縦書きのバルーン
　作者: えちょ（ekicyou）。ゴーストの中に利用条件の記載はありません。

・「窓際のぱすたさん」のシェル「ぱすた」
　作者: TH。「窓際のぱすたさん」のために描き下ろされた絵です。ゴーストの作者が、改変を含む許諾を受けて使っています。ほかの用途に使うときの条件の記載はありません。

・ゴーストの中の SHIORI「pasta.dll」
　作者: ekicyou。MIT ライセンスです。

・バルーン「emo2-kakukaku」
　作者: ekicyou。画像素材は「フキダシデザイン」の物で、その利用規約に従います。areka と「えも？？」のバルーンとして使えますが、画像を抜き出して利用することはできません。

・バルーン「areka バルーン」
　作者: ekicyou。絵と設定ファイルは CC0 1.0 です。

・バルーン「Balloon for Staysee Syncfield」
　作者: ぽな。CC0 1.0 です。

出どころと作者のサイトは、次のページの「同梱物とライセンス」にあります。
https://github.com/ekicyou/areka/blob/main/dist/README.txt

3. 後から入れる物

利用者が後から入れるゴースト・シェル・バルーンは、それぞれの作者の条件に従います。
```

English:

```text
1. areka itself

areka itself is distributed under the following MIT License. This license covers areka itself only. It does not cover the included items listed in section 2.

MIT License

Copyright (c) 2026 ekicyou

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.

To read the copyright notices and licenses of the libraries areka uses, open the right-click menu and choose "情報" (Information), then "バージョン情報" (Version information).

The images of the two hand-shaped cursors were made with Ideogram (generated via fal, Powered by Ideogram). They are distributed under the MIT License as part of areka itself.

2. Included ghosts, shells, and balloons

The included ghosts (characters), shells (their looks), and balloons (speech bubbles) are subject to the terms of their respective authors.

- Dictionaries and scripts of the ghost "えも？？"
  Author: えちょ (ekicyou). The ghost contains no statement of its terms of use.

- Shell "コンフィズリー" of "えも？？"
  Author: ゆゆぴか. It may be used as the artwork of "えも？？", but the shell may not be extracted and used separately. The author prohibits redistributing it as a free shell, using it for anything not related to Ukagaka, commercial use, and flipping the character artwork horizontally.

- Shell "City-Pop'n" of "えも？？"
  Author: 大槻. The author freely permits modification, reuse, and use outside Ukagaka ghosts. However, because it is combined with "コンフィズリー" into a single shell, that shell may not be extracted and used separately.

- Dictionaries and scripts of the ghost "窓際のぱすたさん", and the vertical-text balloon inside it
  Author: えちょ (ekicyou). The ghost contains no statement of its terms of use.

- Shell "ぱすた" of "窓際のぱすたさん"
  Author: TH. The artwork was drawn for "窓際のぱすたさん". The author of the ghost uses it with permission, which includes permission to modify it. There is no statement of terms for other uses.

- SHIORI "pasta.dll" inside the ghosts
  Author: ekicyou. MIT License.

- Balloon "emo2-kakukaku"
  Author: ekicyou. The image material comes from "フキダシデザイン" (Fukidashi Design) and is subject to its terms of use. It may be used as a balloon of areka and "えも？？", but the images may not be extracted and used separately.

- Balloon "areka バルーン"
  Author: ekicyou. The images and settings files are under CC0 1.0.

- Balloon "Balloon for Staysee Syncfield"
  Author: ぽな. CC0 1.0.

The sources and the authors' websites are listed in the section "同梱物とライセンス" (Included items and licenses) of the following page, in Japanese.
https://github.com/ekicyou/areka/blob/main/dist/README.txt

3. Items you add

Ghosts, shells, and balloons that you add yourself are subject to the terms of their respective authors.
```

### 画面の写し（Screenshots）

日本語と英語のページに、同じ画像を 1 回ずつ上げます。画像は [images/pasta-desktop.png](images/pasta-desktop.png) に置き、同梱のゴースト「窓際のぱすたさん」を写します。

画像に添える文（日本語）:

```text
同梱のゴースト「窓際のぱすたさん」をデスクトップに表示したところ
```

画像に添える文（English）:

```text
The included ghost "窓際のぱすたさん" (Pasta in Windows) on the desktop. Its lines are in Japanese.
```

## プロパティのページ（Properties）

このページの欄は、言語で分かれていません。

### プライバシーポリシーの URL（Privacy policy URL）

「個人の情報を読む・集める・送るか」の質問には「Yes」と答えます。areka は Windows の通知を読む権限を宣言していて、デスクトップのアプリには、ポリシーが必ず要るためです（[Privacy policy and support info](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/support-info)、[Microsoft Store Policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies) の 10.5.1）。

```text
https://ekicyou.github.io/areka/privacy.html
```

### Web サイト（Website）

```text
https://ekicyou.github.io/areka/
```

### 分類（Category）

| 項目 | 答えの案 | 理由 |
|---|---|---|
| 1 つ目の分類（Category） | Entertainment | キャラクターの見た目と会話を楽しむアプリである。下位の分類（Subcategory）はない |
| 2 つ目の分類（Secondary category） | Personalization。下位の分類は選ばない | デスクトップの見た目を変えたい人も探す。Ringtones + sounds・Themes・Wallpaper + lock screens のどれにも当たらない |

「Games」は選びません。勝ち負けや遊びの規則がなく、「Games」で公開すると、後からほかの分類に変えられないためです（[Categories and subcategories](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/categories-and-subcategories)）。

## 価格と公開のページ（Pricing and availability）

### 価格（Pricing）

| 項目 | 答えの案 | 理由 |
|---|---|---|
| 価格（Base price） | Free | areka は無料で配る。同梱のシェル「コンフィズリー」の作者が、商用利用を禁じている |
| 無料の試用（Free trial） | 設定しない | 有料の版がない |

### 市場（Markets）

| 項目 | 答えの案 | 理由 |
|---|---|---|
| 公開する市場 | 初めの設定のまま、全部の市場。後から増える市場にも出す | 国や地域を限る理由がない。日本語だけであることは、説明の文で伝える |

市場は、年齢の区分や各地の決まりによって、ストアの側で外されることがあります（[Define markets](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/market-selection)）。

## 年齢の区分のページ（Age ratings）

### 年齢の区分の質問 ◆

質問は IARC（年齢の区分を決める国際的な団体）の物で、最初に選ぶ分類によって変わります（[Generate age ratings](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/age-ratings)）。質問の全文は申請の画面でだけ読めるので（[IARC の FAQ](https://globalratings.com/faq/)）、次の表は、聞かれる見込みの事柄と答えの案です。**画面の質問の文は、この表と違うことがあります。** 質問の横の説明を読み、「事実」の列に合う答えを選びます。表にない事柄を聞かれたときは、推測で答えずに、実際の動きを調べます。

通知に触れているのは、「個人の情報を第三者に渡すか」の行です。

| 聞かれる見込みの事柄 | 答えの案 | 事実 |
|---|---|---|
| アプリの種類 | ゲーム・SNS・ブラウザーのどれでもない、そのほかのアプリ | キャラクターを表示するアプリで、利用者どうしのやり取りも、Web ページを表示する機能もない |
| 暴力 | 絵と動き: ない。言葉: 冗談として出る。人を刺す・斬るなどの強い語も含む | 同梱のゴーストの絵に、暴力や血はない。「えも？？」の台詞は、動作の語の一覧から選んだ語を、人の名前などと組み合わせて冗談にする。一覧には、棒で殴る、背中から刺す、首の骨を折る、膝の皿を割る、通行人を斬る、燃やす、自爆するなどがある |
| 怖がらせる内容 | ない。軽い怪談の冗談だけ | 「えも？？」の台詞に、幽霊や怪談を題材にした冗談がある。驚かせる絵や音はない |
| 性的な内容・裸 | 裸と性行為の絵や描写: ない。性的な冗談と性的な語: ある。14 歳とされるキャラクターと、学校に通うキャラクターについての物も含む | **「えも？？」**: キャラクターの「むらさき」は、辞書で 14 歳とされている。もう一方の「エモ」は、年齢の記載がない。性的な内容は、次の 4 種類である。<br>(1) 胸に触ったときの台詞。「むらさき」の胸に触ると、それを冗談にした台詞が返る。触られた「むらさき」が嬉しそうだと「エモ」がからかう物と、「むらさき」の体の幼さを言う物を含む。「エモ」の胸に触ったときの冗談もある。<br>(2) 「むらさき」の胸の大きさと成長の冗談。「むらさき」が自分で尋ねる物と、「エモ」がからかう物があり、行事の話にも出る。<br>(3) 台詞に入る語の一覧にある性的な語。台詞は、一覧から無作為に選んだ 1 語を入れて作る。体の場所の一覧に、胸や乳房とその一部を指す語と、伏せ字の語がある。能力・特技・人柄・形容の一覧に、性の経験がない人を指す語を使った語、胸の大きさと胸を大きくすることの語、服を脱いだ体を言う語、性的な場面に偶然出会うことを言う語、性的な魅力を言う形容の語、浮気の語がある。怪奇の一覧に、性に関わる言い伝えのある魔物の名前がある。これらの語の多くは、「むらさき」が自分について話す台詞に入る。夢で自分の体に物が生えた話、自分に目覚めた力、習いたい事や極めたい事、自分の特技、将来の夢、人に似ている所の台詞である。「エモ」が「むらさき」に当てはめる台詞、利用者の体について言う台詞、人の名前の一覧と組み合わせて、その人のあだ名や特技として言う台詞にも入る。人の名前の一覧は、アニメや漫画の登場人物と配信者の名前と見られ、子どもの登場人物と見られる名前を含む。<br>(4) そのほか。男性どうしの恋愛を描く作品の役割を尋ねる冗談、昔のお色気の芸の台詞の引用、「むらさき」が着替えを見ないように言う台詞がある。恋人・デート・結婚・浮気の語も出る。<br>**「窓際のぱすたさん」**: 「ぱすた」の年齢は、辞書に書かれていない（台詞では「年齢不詳」と名乗る）。胸に触ると、服を脱がすことを冗談にした台詞が返る。スカートと靴下の間の太ももに触ったときの台詞と、胴に触ったときの胴回りの台詞もある。会話には、年上の男性が「ぱすた」に服を脱ぐように言う冗談、薄着の冗談、「愛人関係」の語が出る。薄着の冗談は、縦書きの試し用の場面にも同じ物がある。「ぱすた」の服がキャミソールだけだという台詞、利用者をのぞくという台詞、性欲をほのめかす台詞もある。「ぱすた」と「ギャル」が胸の大きさを話す冗談もある。「ギャル」は、宿題や体育祭の話をする、学校の生徒として書かれている。「ギャル」とは、自分を写した写真を送り合う話と、告白された話もする。学校に通う「男の子」との会話にも、薄着と下着の冗談がある。「男の子」が「ぱすた」を食事に誘い、「ぱすた」がまだ早いと返す会話もある。語の一覧に、性的な語は見つかっていない |
| 乱暴な言葉 | 強いののしりの語: ない。軽いからかい: ある | 「おバカ」などの語が出る |
| 酒・たばこ・薬物 | 使う場面: ない。言葉: 少し出る | 「えも？？」の台詞に入る語の一覧に、「香り煙草」「栄養酒づくり」「魔薬」などがある |
| 賭け事 | ない | 賭け事も、それをまねた遊びもない。「ガチャ」という語は台詞に出る |
| 差別する内容・犯罪の描写 | 差別: 見つかっていない。犯罪: 絵はない。言葉は冗談として出る | 「えも？？」の台詞に、詐欺の電話を題材にした冗談がある。台詞に入る特技と能力の語の一覧に、ストーカー・窃盗・銀行強盗・鍵開け・ハッキング・脱獄・暗殺の語がある。「窓際のぱすたさん」には、「ぱすた」がほかの会社のサーバーに無断で入る・サーバーを暗号化する・他人のパスワードを知っている・カメラを乗っ取る・盗み聞きをするという冗談がある。会社への侵入をねらう「ハッカー」との会話もある。やり方の説明はない |
| 利用者どうしのやり取り、利用者が作った物の共有 | ない | areka に、利用者どうしが話す機能や、作った物を見せ合う機能はない。後から入れるゴーストは、利用者が別の所で手に入れて入れる |
| 位置の情報をほかの利用者に見せるか | 見せない | areka に、位置の情報を読む機能はない |
| 個人の情報を第三者に渡すか | 渡ることがある | areka は、情報を開発者へ送らない。ゴーストのプログラムは、利用者の操作などを受け取る。利用者が選んだときは、通知の送り元の名前・題・本文も受け取る。ゴーストの作者は、受け取った物を外へ送る作りにもできる。利用者がつないだ AI のアプリにも、記録などが渡る。詳しくは[プライバシーポリシー](https://ekicyou.github.io/areka/privacy.html)にある |
| デジタルの品物の購入、中身が分からない品物の購入 | ない | 購入の機能はない |
| 制限のないインターネットの閲覧 | できない | areka の中に Web ページを表示する機能はない。リンクは、Windows の既定のブラウザーで開く |
| 広告 | ない | 広告を出す機能はない |

- **提出の前に、開発者が決めること: 次の 3 つを、どうするか。**
  1. 14 歳とされる「むらさき」についての性的な冗談。胸に触ったときの台詞と、胸の大きさや成長の冗談である。
  2. 「えも？？」の語の一覧にある性的な語。「むらさき」が自分について話す台詞にも、人の名前と組み合わせる台詞にも、無作為に入る。
  3. 学校の生徒として書かれている「ギャル」が出る胸の冗談と、学校に通う「男の子」との薄着と下着の冗談。

  勧める対応は、提出の前に、同梱のゴーストから該当の台詞と語を消すか、別の内容に変えることです。
  - 「事実」の列に書いた性的な内容は、次のファイルで見つかりました。
    - 「えも？？」の辞書: `touch.pasta`・`skit.pasta`・`event.pasta`・`ochi.pasta`・`talk.pasta`・`hour.pasta`・`system.pasta`・`install.pasta`・`word.pasta`。性的な語があるのは `word.pasta` で、その語が入る台詞は `talk.pasta`・`ochi.pasta`・`event.pasta`・`hour.pasta`・`skit.pasta` にあります。
    - 「窓際のぱすたさん」の辞書: `touch.pasta`・`talk_ojisan.pasta`・`talk_gal.pasta`・`talk_boy.pasta`・`talk_poem.pasta`・`tategaki.pasta`・`ball.pasta`・`event.pasta`。
  - `word.pasta` は、手で直さないファイルです。先頭の説明に、`tools/word-dic-converter/word.csv` から自動で作ると書いてあります。`word.csv` は配布物に入っていないので、語は、「えも？？」を作っている元のフォルダーの `word.csv` で直し、`word.pasta` を作り直します。
  - このファイルの一覧は、2026-12-28 の調べで見つかった物で、全部とは限りません。調べでは、2 つのゴーストの辞書にある語の一覧を全部読み、性的な語のある一覧を使う台詞を全部たどり、残りの台詞に 1 回ずつ目を通しました。**提出の前に、開発者が 2 つのゴーストの辞書を通して読み、ほかに該当する台詞や語がないかを確かめます。**
  - [Microsoft Store Policies](https://learn.microsoft.com/en-us/windows/apps/publish/store-policies)（版 7.20）の 11.15「Child Safety」は、子どもを搾取・虐待する内容を利用者が作る・上げる・配ることのできる製品を、すぐに削除すると定めています。当たる行為の例に、未成年を性的に扱うこと（Sexualization of a minor）と、子どもへの不適切な働きかけ（体に触るなど）が挙がっています。未成年を性的に扱うことの例は、子どもの性的虐待を描くか勧める画像です。
  - 認定の担当者は、11.15 のほかに、次の 2 つの項を当てはめることもあります。11.7「Adult Content」は、普通の人がポルノか露骨な性表現と考える内容を、製品に入れることと表示することを禁じています。11.9「Excessive Profanity and Inappropriate Content」は、度を越した卑語や必要のない卑語と、普通の人がわいせつと考える内容を禁じています。
  - 同梱のゴーストの冗談は、文字の台詞です。11.15・11.7・11.9 に当たるかどうかを、この文書では判断していません。認定の担当者が当たると判断すると、areka の公開を断られることがあります。
- 「事実」の列のうち、性的な内容の行は上の調べで書きました。ほかの行は、同梱のゴーストの台詞の語を検索し、絵を見て書いていて、台詞を 1 行ずつ確かめてはいません。**提出の前に、2 つのゴーストの作者である開発者が、台詞に合う答えかを確かめます。** 「窓際のぱすたさん」は、配布物を作るときに公開の最新版が入るので、その版で確かめます。
- 後から入れるゴーストの中身は、作者が決めます。areka は、中身を調べたり、年齢で分けたりしません。画面にこれを聞く質問があれば、このとおりに答えます。
  - **ポリシーの 11.11.3 に当たるかを、開発者が提出の前に確かめます。** 11.11.3 は、付いた区分より上の年齢に向く内容（利用者が作った物や、Web から届く物など）を製品が提供するなら、利用者が選んだときだけ受け取れるようにすることを求めています。その方法は、内容の絞り込みか、既にあるアカウントでのサインインです。areka には、どちらの機能もありません。
- 同梱のゴーストの台詞や絵を変えて答えが変わるときは、質問に答え直します。

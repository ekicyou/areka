# Requirements Document

## Project Description (Input)

- **困っている人**:
  - 着せ替えのあるシェルを使う利用者。右クリックメニューに着せ替えの項目が無く、自分では着せ替えられない。
  - 着せ替えのメニューをシェルの `descript.txt` に書いた作者（`sakura.menu,auto`・`sakura.menuitem*` など）。書いた行が areka では使われない。
- **今の状況**: 着せ替えを変えられるのは、台本の `\![bind,…]` だけである。ゴースト「窓際のぱすたさん」は 20 個近い着せ替えと `sakura.menu,auto` を持つが、areka のメニューには何も出ない。SSP では「着せ替え」から選べる。
- **変えたいこと**: 右クリックメニューに「着せ替え」のサブメニューを足す。並びはシェルの書いたとおりにし、今着ている物に印を付け、選ぶとその場で着せ替わるようにする。
- 詳細は同じフォルダの `brief.md`（末尾の「2026-12-28 棚卸67の再測定」が、前の節に勝つ）。

## Introduction

この spec は、右クリックメニューに「着せ替え」の見出しを足し、右クリックしたキャラクターの着せ替えを利用者が選べるようにする。

spec の名前は `popup-menu-shell-look` だが、シェルの `menu.*` による見た目（色・絵・字）は作らない。開発者が、メニューを自前で描くこと（オーナードロー）を予約のままにすると決めたからである。

例: `sakura.menu,auto` と、「目」の「びっくり」「にっこり」、「ボール」の「妹」「男の子」を書いたシェルで、本体側のキャラクターを右クリックする。

1. 「シェル」の下の「着せ替え」を開くと、「目」と「ボール」の見出しが、シェルに書かれた順に並ぶ。
2. 「目」を開くと、2 つのパーツが並び、今着ている方に印が付いている。
3. 「びっくり」を選ぶと、メニューが閉じ、目が替わる。
4. もう一度開いて「びっくり」を選ぶと、外れる（「目」に `mustselect` が無いとき）。

### 用語

- **着せ替えの項目**: シェルが名前を付けて定義した着せ替えの 1 つ（キャラクター・カテゴリ名・パーツ名の組）。
- **着せ替えの一覧**: 今のシェルで、そのキャラクターが選べる着せ替えの項目を全部並べたもの。`composite-shell` が作った一覧を使う。
- **着せ替えのメニュー**: 右クリックメニューの「着せ替え」の見出しと、その下に並ぶ行。
- **自動の並び**: 着せ替えの一覧から areka が組む並び。
- **手書きの並び**: シェルの `menuitem*`・`menuitemex*` から組む並び。
- **表示の指定**: シェルの `sakura.menu`・`kero.menu`・`char*.menu`。

### 正典の文（2026-12-30 に引いた）

`sakura.` の行を挙げる。`kero.`（相方側）と `char*.`（3 人目以降）の文も、対象のキャラクターのほかは同じである。

| 項目 | 文 |
|---|---|
| [`sakura.menu,autoまたはhidden`](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#sakura.menu) | 「シェルの本体側の着せ替えメニューの表示。autoで自動表示、hiddenで非表示。」既定値「なし（sakura.menuitem*とsakura.menuitemex*の指定に従って表示する）」 |
| [`sakura.menuitem*,ID`](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#sakura.menuitem-star) | 「着せ替えメニュー上の*の位置にそのアニメーションIDの着せ替えを表示。*は0から始まる通し番号。(本体側)」「IDの代わりに「-」を指定すると、その位置に仕切り線表示。」既定値「なし（SSPでは、この項目もsakura.menuitemex*も一つもなければ、すべての着せ替えを表示する）」 |
| [`sakura.menuitemex*,メニュー名,ID`](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#sakura.menuitemex-star) | 「着せ替えメニュー上の*の位置にそのアニメーションIDの着せ替えを「メニュー名」で示した階層以下に表示。*は0から始まる通し番号。(本体側)」仕切り線と既定値は `menuitem*` と同じ |
| [`sakura.bindgroup*.name,カテゴリ名,パーツ名,サムネイル名`](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#sakura.bindgroup-star-.name) | 「アニメーションID*番のパーツにカテゴリ名とパーツ名を定義。(本体側)」「オーナードローメニューの着せ替えに表示するために必要。」既定値「なし（名前のない着せ替えは使えない）」 |
| [`sakura.bindoption*.group,カテゴリ名,オプション`](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#sakura.bindoption-star-.group) | 「mustselectでパーツを必ず1つ選択、multipleで複数のパーツを選択可能。オプションは+区切りで複数可。」既定値「選択解除可能、複数選択不可」 |
| [「シェルオーバーライド」](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#caption_override) | 着せ替え（`menuitem`・`sakura.menu` など）は「シェル側だけに書く」 |
| [「着せ替えの設定」](https://ukatech.shillest.net/ukadoc-spec/dev_bind.html) の手書きの例 | 「上例だと本体側着せ替えメニューの表示は、上から順に黒服、黒リボン、（セパレータ）、エプロンドレス、白リボンとなります。」（どれもパーツ名で、カテゴリの見出しは無い） |
| [`dressuprootbutton.caption`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#dressuprootbutton.caption) | 「着せ替えの名称。」 |
| [`OnDressupChanged`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnDressupChanged) の Reference4 | 「スクリプトから実行された時はscript、メニューから実行された時はuser [2.5.90～]」 |
| [SSP ヘルプ「右クリックメニュー」](https://ukatech.shillest.net/ukadoc-ssp/howto/rclick/) の「着せ替え 【サブ】」 | 「着せ替えに対応しているシェルのときに選べます。そのキャラクターが持っている着せ替えを切り替えます。」（【サブ】は、サブキャラクターのメニューにも出る項目。並びは「シェル」「着せ替え」「バルーン」の順） |

### SSP の記録で分かっていること

`completed/areka-P0-pasta-in-windows-verification/ssp-measurement.md` の段 6（SSP 2.9.23・ぱすた・`sakura.menu,auto`）による。

- 着せ替えのメニューに、口・目・眉・うで・まばたき・ボール・「閉じる - 赤」が並んだ。カテゴリの並ぶ決まりと、仕切り線の有無は書かれていない。
- 目 → びっくり を選ぶと姿が変わり、同じ項目をもう一度選ぶと外れた。
- 切り出した記録に `OnDressupChanged` は無い。ただし `dressup-change-events` は、この記録に要求が全部残っていたかは分からない、としている。
- ぱすたは毎分の応答で着せ替えを着せ直すので、選んだ着せ替えは長くは残らない。areka で比べるときは、選んだ直後の姿を見る。

### 今の areka（main `51b6da6`）

- メニューの枠に着せ替えは無く、`menu`・`menuitem*`・`menuitemex*` を読む所も無い。
- サブメニューの中に区切り線を置く形は無い。
- 着せ替えの一覧（カテゴリ名・パーツ名・選び方・着ているか）は在る。並びはシェルに書かれた順で、同じ名前は 1 つにまとまっている。
- `mustselect` と `multiple` を両方書いたカテゴリは、`multiple` として扱い、全部外せる。
- `dressuprootbutton.caption` は、ゴーストへ問い合わせてよい名前の表に入っていない。
- `dressup-change-events` は設計が `main` に在り、まだ実装していない。

### 仮の答え（SSP で測って確かめる）

次の値は、この文書を書いた環境（Linux）では測れず、**どれも確かめていない**。各要件では【仮 S1】のように印を付ける。

| 番号 | 測ること | 仮の答え | 根拠 |
|---|---|---|---|
| S1 | メニューから選んだときに `OnDressupChanged` と `OnNotifyDressupInfo` が届くか。台本が流れている間でもすぐ届くか。台本が変えた分と重なったらどうなるか（`dressup-change-events` の M9） | 届く。台本が流れている間は、終わるまで待ち、台本の分と 1 つにまとめて届く | 届くことは正典の Reference4。時機は areka の案。`dressup-change-events` の要件 7.2 は、メニューができるまでの時機だけを決め、M9 の仮の答えは「すぐ届く」と逆である。決めはこの spec に任されている |
| S2 | 自動の並びの順と、区切り線の有無 | カテゴリもパーツもシェルに書かれた順。区切り線は無い | areka の案。`dressup-change-events` の一覧と同じ順 |
| S3 | 自動の並びで、パーツが 1 つだけのカテゴリの出し方 | 見出しを作らず「カテゴリ名 - パーツ名」の 1 行にする | SSP の記録の「閉じる - 赤」からの推測 |
| S4 | 手書きの並びの行の名前 | パーツ名だけ | 正典の「着せ替えの設定」の例 |
| S5 | 同じメニュー名の `menuitemex*` が離れた番号に在るときと、`menuitem*` と `menuitemex*` が同じ番号を使うとき | 前者は最初の位置の 1 つの見出しにまとめる。後者は両方出し、`menuitem*` を先にする | areka の案 |
| S6 | `mustselect` のカテゴリで、今着ているパーツを選ぶとどうなるか。`mustselect+multiple` ではどうか | 前者は着たまま変わらない。後者は着脱が替わる | 正典の「必ず1つ選択」「複数のパーツを選択可能」 |
| S7 | 着せ替えの項目が 1 つも無いキャラクターで、「着せ替え」がどう出るか | 選べない見出しで出る | SSP ヘルプの「対応しているシェルのときに選べます」 |

### 要件の討議に回すこと

`brief.md` と正典だけでは決まらない点を、次の仮定で書いた。どれも開発者の承認はまだ無い。

| 番号 | 問い | この文書の仮定 | 要件 |
|---|---|---|---|
| Q1 | 台本が流れている間に選んだとき、イベントをすぐ送るか | 台本の終わりまで待つ。姿はすぐ変える。S1 が違えば、送り方を変える前に開発者へ報告する。変えるには kanade を直す必要があり、「kanade には触らない」とした再測定の範囲を超える | 4.6 |
| Q2 | 「着せ替え」の見出しを `dressuprootbutton.caption` で変えられるようにするか | する。ほかの見出しと同じ扱いになる。ただし、問い合わせてよい名前の表（kanade の中）に 1 行足すので、上と同じ範囲を超える | 1.5 |
| Q3 | `mustselect+multiple` のカテゴリの選び方。申し送りの「`mustselect` はいつも着る」をそのまま当てると、2 つ目に着た物を外せない | `multiple` が在れば、着脱を替える | 4.4 |
| Q4 | 着せ替えの項目が無いキャラクターで、見出しを出すか | 選べない見出しで出す。空の「シェル」「バルーン」と同じ形になる | 1.4 |
| Q5 | 合成シェルで、表示の指定と手書きの並びを誰の `descript.txt` から読むか | 合成シェル自身の分だけ。番号も自身の番号として読む。手書きの並びが在れば、借りた着せ替えはメニューに出ない | 3.8 |
| Q6 | メニュー名の無い手書きの行と、端や連続の `-` をどう出すか | 使えない行は飛ばして記録する。先頭・末尾・連続の `-` は、メニューのほかの区切り線と同じ決まりで 1 本にまとめるか省く。正典の「その位置に仕切り線表示」より狭い | 3.5・3.6 |
| Q7 | 「着せ替え」の見出しの場所とアイコン | 「シェル」のすぐ下（SSP ヘルプの順）。絵は `popup-menu-redesign` の画風で作り、実装の前に開発者が選ぶ | 1.2・1.6 |
| Q8 | SHIORI のリソースで返る `menu.*` と、おすすめのサイト（検体 `claudia`）を範囲に入れるか | 入れない。`menu.*` はオーナードローと同じ扱い、おすすめのサイトは着せ替えと関わらない。棚卸67が決めた範囲（着せ替えのメニューだけ）のとおりである。`popup-menu-extra-resources` が残した ⑵ と同じ仕事だが、向こうは完了していて、今の受け持ちは無い | Boundary Context |
| Q9 | `bindgroup*.name` のサムネイルをメニューに出すか。正典は「サムネイルはメニュー選択時のガイドとして表示されます。」と書く | 出さない（`brief.md` の 2026-12-27 の申し送り） | Boundary Context |
| Q10 | `auto` と手書きの並びを両方書いたシェルで、どちらを使うか | `auto`。正典は「autoで自動表示」と書き、プロパティ `sakura.bind.menu` の項も `auto` を「自動列挙モード」と呼ぶが、両方書いたときのことは書いていない | 2.1 |

ギャップ分析（`research.md` の 5 章・6 章）で見つかった問いを足す。

| 番号 | 問い | 推奨案 | 要件 |
|---|---|---|---|
| Q11 | 連れ（`bindgroup*.addid`）としてだけ着ている項目を選んだら、どうなるか。`dressup-change-events` の要件 11.6 では、元を着ている間は脱げない | 印は付ける。選んでも姿は変わらず、記録だけを残す | 4.1〜4.3 |
| Q12 | メニューを開いている間に、選んだ項目が一覧から消えたらどうするか。合成シェルでは、サーフェスが替わって一覧から消えても、名前は定義に残る | 今のシェルの定義に名前が無いときだけ、何もしない。名前が在れば着せ替える | 4.7 |
| Q13 | 手書きの並びで、カテゴリの違う同じパーツ名が同じ段に並ぶとき | そのまま同じ文字で並べる。分けたい作者は `menuitemex*` で見出しを分けられる | 3.3・3.7 |
| Q14 | この spec の名前が担当に入っている `menu.*` の 21 行（網羅台帳）をどうするか | 担当を空に戻し、オーナードローが予約であることを備考に書く | 7.5 |

## Boundary Context

- **In scope**:
  - 右クリックメニューの「着せ替え」の見出しと、その下の並び（自動・手書き・非表示）。
  - `sakura.`・`kero.`・`char*.` の `menu`・`menuitem*`・`menuitemex*` の読み。
  - 今着ている物の印と、選んだときの着せ替え。
  - サブメニューの中の区切り線。
  - SSP での測り（S1〜S7）、決定論のテスト、実機の確かめ、網羅台帳と説明書。
- **Out of scope**:
  - メニューを自前で描くこと。`menu.*` の色・絵・字は、`descript.txt` からも SHIORI のリソースからも使わない。
  - おすすめのサイトなど、着せ替えと関わらないメニューの項目。
  - 着せ替えの項目のサムネイル。
  - 着せ替えの当て方（排他・`mustselect`・`bindgroup*.addid`）と、2 つのイベントの中身。
  - 着せ替えの保存と「最初の姿に戻す」（`dressup-state-save`）。
  - プロパティ `*.bind.menu` の読み書き、`*.popupmenu.type`・`*.popupmenu.applybindtoself`、`\![open,dressupexplorer]`。
  - メニューを出す・閉じる流れと、ほかの項目の並び。
- **Adjacent expectations**:
  - `dressup-change-events`: 先に着地させる。項目を選んだら、向こうの利用者の操作の受け口（`change_by_user`）へ、カテゴリ名とパーツ名で渡す。`\![bind,…]` の合図は組まない。組むと利用者の操作と見分けられず、Reference4 が `user` にならず、保存もされない。向こうの SSP の測りで受け口の形が変わりうるので、この spec の実装の前に設計の検証をかけ直す。
  - `dressup-state-save`: この spec の後に着地し、着せ替えのメニューの末尾に区切り線と「最初の姿に戻す」を足す。サブメニューの中の区切り線と、非表示のときに見出しごと出さないことを、この spec に頼る。
  - `composite-shell`（着地済み）: 一覧の範囲・順・同じ名前のまとめ方は、向こうの要件 9 に従う。
  - `popup-menu-redesign`（着地済み）: 行の高さと余白・アイコンの画風・並びの決まりに従う。
- **Constraints**:
  - このウェーブは文書だけを変える。網羅台帳の `owner` の登記は、実装を始めるときに行う。

## Requirements

### Requirement 1: 「着せ替え」の見出し
**Objective:** As a 利用者, I want 右クリックしたキャラクターの着せ替えがメニューに在ること, so that 台本を待たずに自分で着せ替えられる

#### Acceptance Criteria
1. When 利用者がキャラクターを右クリックしてメニューを開いた, the areka shall そのキャラクターの着せ替えだけを「着せ替え」の見出しの下に出す。本体側・相方側・3 人目以降のどれでも同じとする。
2. The areka shall 「着せ替え」の見出しを、1 段目の「シェル」のすぐ下に置く。
3. When 利用者が通知領域のアイコンからメニューを開いた, the areka shall 本体側の着せ替えを出す。
4. If そのキャラクターに出せる着せ替えの項目が 1 つも無い, the areka shall 「着せ替え」を選べない見出しで出す。要件 2.2 の非表示のときを除く。【仮 S7】
5. When ゴーストが SHIORI リソース `dressuprootbutton.caption` に文言を返した, the areka shall 見出しの名前にその文言を使う。返さないときは「着せ替え」とし、使えない文言の扱いはほかの見出しと同じにする。
6. The areka shall 「着せ替え」の見出しに、ほかの見出しと画風のそろった、開発者が選んだアイコンを付ける。
7. The areka shall 着せ替えのメニューの行を、ほかの行と同じ高さと余白で出し、この項目だけの寸法を作らない。
8. While Windows App Runtime が使えず Windows の標準のメニューが出る, the areka shall 着せ替えのメニューを同じ並び・名前・印・区切り線で出す。アイコンは、ほかの行と同じく出さない。

### Requirement 2: 表示の指定
**Objective:** As a シェルの作者, I want メニューに出すか・自動で並べるかを `descript.txt` で決められること, so that SSP 向けに書いたシェルが areka でも同じに働く

#### Acceptance Criteria
1. When そのキャラクターの表示の指定が `auto` である, the areka shall 手書きの並びが在っても使わず、自動の並びを出す。
2. When そのキャラクターの表示の指定が `hidden` である, the areka shall 「着せ替え」を見出しごと出さない。
3. When そのキャラクターの表示の指定が無く、手書きの並びが 1 行でも在る, the areka shall 手書きの並びを出す。
4. When そのキャラクターの表示の指定も手書きの並びも無い, the areka shall 自動の並びを出す。
5. The areka shall 表示の指定と手書きの並びを、シェルの `descript.txt` からキャラクターごとに読み、ほかのキャラクターの指定を当てない。
6. If 表示の指定の値が `auto` でも `hidden` でもない, the areka shall 指定が無いものとして扱い、キーと値を記録に残す。

### Requirement 3: 並び
**Objective:** As a シェルの作者, I want 自動の並びが分かりやすく、手書きの並びが書いたとおりに出ること, so that 利用者が目当ての着せ替えを見つけられる

#### Acceptance Criteria
1. When 自動の並びを出す, the areka shall 着せ替えの一覧の項目を全部、カテゴリごとの見出しの下にパーツ名で並べる。カテゴリもパーツも一覧の順とし、区切り線は入れない。【仮 S2】
2. When 自動の並びのカテゴリにパーツが 1 つしか無い, the areka shall カテゴリの見出しを作らず、「カテゴリ名 - パーツ名」の 1 行で出す。【仮 S3】
3. When 手書きの並びを出す, the areka shall `menuitem*` と `menuitemex*` を合わせて番号の小さい順に並べ、番号が抜けていても続ける。`menuitem*` の項目は「着せ替え」のすぐ下に、パーツ名で出す。`menuitem*` と `menuitemex*` が同じ番号を使っていれば両方を出し、`menuitem*` を先にする。【仮 S4・S5】
4. When `menuitemex*` の行を出す, the areka shall 「着せ替え」の下にメニュー名の見出しを作り、その中にパーツ名で出す。同じメニュー名の行は、最初の行の位置の 1 つの見出しにまとめる。【仮 S5】
5. When 手書きの並びの ID が `-` である, the areka shall その位置に区切り線を出す。`menuitemex*` の `-` は、そのメニュー名の見出しの中に出す。先頭と末尾には出さず、続いた `-` は 1 本にする。
6. If 手書きの行の ID が、番号でも `-` でもない・そのキャラクターの `bindgroup*.name` に無い・メニュー名が空、のどれかである, the areka shall その行だけを飛ばし、キーと値と理由を記録に残して、残りの行を出す。
7. The areka shall カテゴリ名とパーツ名の両方が同じ項目を、同じ見出しのすぐ下に 2 つ以上並べず、最初の 1 つだけを出す。
8. Where 今のシェルが合成シェルである, the areka shall 表示の指定と手書きの並びを合成シェル自身の `descript.txt` だけから読み、手書きの ID を合成シェル自身の番号として項目の名前に直す。借りた相手の指定は使わない。

### Requirement 4: 選んだときの着せ替え
**Objective:** As a 利用者, I want 選んだ着せ替えがすぐ姿に出ること, so that 見ながら好きな組み合わせを選べる

#### Acceptance Criteria
1. When 利用者がメニューを開いた, the areka shall その時の着せ替えの一覧から項目を作り直し、今着ている項目に印を付ける。連れとしてだけ着ている項目（`bindgroup*.addid`）にも付ける。
2. When 利用者が印の無い項目を選んだ, the areka shall そのキャラクターにその項目を着せる。複数を選べないカテゴリでは、着ていた別のパーツを外す。
3. When 利用者が `mustselect` の無いカテゴリの、印の付いた項目を選んだ, the areka shall その項目を外す。
4. When 利用者が `mustselect` のカテゴリの、印の付いた項目を選んだ, the areka shall その項目を着たままにし、着る操作として受け口へ渡す。ただし `multiple` も書かれたカテゴリでは、要件 4.3 と同じに外す。【仮 S6】
5. When 利用者が着せ替えの項目を選んだ, the areka shall 台本が流れていても終わりを待たずに姿を変え、流れている台本を止めない。
6. When 利用者の選択で着せ替えが変わった, the areka shall 利用者の操作による変化として `OnDressupChanged`（Reference4 は `user`）と `OnNotifyDressupInfo` が届くようにする。送る時機は `dressup-change-events` の要件 3 に従い、台本が流れていれば、その終わりを待つ。【仮 S1】
7. If 選んだ項目が、メニューを開いている間に無くなった（シェルやサーフェスの切り替えなど）, the areka shall 姿を変えず、項目の名前と理由を記録に残す。

### Requirement 5: 失敗と記録
**Objective:** As a 利用者と areka の開発者, I want 着せ替えの一覧に問題があってもメニューが使え、理由が記録に残ること, so that ほかの操作が巻き添えにならず、原因を調べられる

#### Acceptance Criteria
1. If 着せ替えの一覧を受け取れない, the areka shall 「着せ替え」を選べない見出しで出し、ほかの項目は通常どおり使える状態でメニューを開き、理由を記録に残す。
2. While 着せ替えの一覧の返事が来ない, the areka shall 設計で決めた上限の時間で待つのをやめ、要件 5.1 のとおりにメニューを開く。
3. When 利用者が着せ替えの項目を選んだ, the areka shall キャラクターの番号・カテゴリ名・パーツ名・着せたか外したかを記録に残す。
4. The areka shall 表示の指定と手書きの並びの問題（要件 2.6・3.6）を、シェルを読み込むたびに 1 回だけ記録し、メニューを開くたびには記録しない。

### Requirement 6: SSP での測りと仮の答えの直し
**Objective:** As a areka の開発者, I want 仮の答えを SSP で確かめてから実装を決めること, so that 推測の並びや動きを SSP と同じ物として公開しない

#### Acceptance Criteria
1. When 実装を始める, the 実装の担当者 shall 並びと選び方を作る前に S1〜S7 を SSP で測り、SSP の版・手順・結果を spec のフォルダに記録する。測りには、`descript.txt` を書き足した写しのシェルを使い、イベントの中身は `ssp_shiori_log.txt` で読む。
2. If 測った値が仮の答えと違う, the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す。
3. If S1 が仮の答えと違うか、測った値が正典の文と違う, the 実装の担当者 shall 値を決める前に開発者へ報告する。
4. If 測れない項目が残った, the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない。

### Requirement 7: テスト・実機の確かめ・文書
**Objective:** As a areka の開発者, I want 並びと選び方がテストと文書に残ること, so that 後の変更で壊れたら気づけ、利用者にも使い方が伝わる

#### Acceptance Criteria
1. The areka のテスト shall 画面・実物の SHIORI・実際の時刻に頼らずに、要件 1〜5 の並び・印・選んだときの操作・失敗を確かめる。スコープ 0・1・2 と、`auto`・`hidden`・手書き・指定なし、合成シェルを含める。
2. The areka のテスト shall カテゴリの 4 種（オプションなし・`mustselect`・`multiple`・両方）で、印の有る項目と無い項目を選んだ結果を確かめる。
3. The areka のテスト shall 「着せ替え」を足しても、ほかの項目の順・名前・動作が変わらないことを確かめる。
4. When 実装が終わった, the 実装の担当者 shall 実機で、ぱすたの着せ替えのメニューから「目」の「びっくり」を選び、姿が変わり、もう一度選ぶと外れることを、選んだ直後の写しで確かめて記録に残す。
5. When 実装が終わった, the 網羅台帳 shall `menu`・`menuitem*`・`menuitemex*` の 9 行（`sakura.`・`kero.`・`char*.`）と `dressuprootbutton.caption` の行に、実装の状態と根拠を持つ。
6. When 実装が終わった, the `doc/compat-architecture.md` §8 shall S1〜S7 の決めと根拠と、SSP と違う所を持つ。
7. When 実装が終わった, the 利用者向けの説明 shall マニュアルの右クリックメニューの章（`book/src/usage-menu.md`）に「着せ替え」の使い方を持つ。`doc/settings-map.md` は「着せ替え」を「予定の項目」から「今の項目」へ移す。

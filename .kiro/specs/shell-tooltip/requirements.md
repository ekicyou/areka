# Requirements Document

## Project Description (Input)

- **困っている人**:
  - シェルとゴーストの作者。当たり判定に添えた説明（`surfaces.txt` の tooltipブレス・SHIORI リソース `tooltip`・プロパティ `currentghost.seriko.tooltip.*`）が、areka ではどれも働かない。
  - 利用者。キャラクターのどこに触れると何が起きるかを、触れる前に知る方法が無い。
- **今の状況**:
  - `surfaces.txt` の読み手は tooltipブレスを読まず、記録も残さない。
  - `tooltip` は語の表に名前が在るだけで、ゴーストへ問い合わせない。
  - プロパティの 5 行は、読むと値なし、書くと「運行の値」として断られる。
  - カーソルが当たり判定の上で止まったかを測る時計は、完了 `mouse-hover-event` が作った。
  - ツールチップを WinUI3 で出す部品はまだ無い。土台（`areka-reactor`）は在る。
- **変えたいこと**:
  - 当たり判定の上でカーソルを止めると、シェルかゴーストの決めた説明がツールチップで出る。
  - 台本からプロパティで説明を替えたり消したりできる。
  - tooltipブレスの読めない行は記録に残る。
- 詳細は同じフォルダの `brief.md`（末尾の「2026-12-23 棚卸60の再測定」が最新）。

## Introduction

キャラクターの当たり判定の上でカーソルを止めたときに、説明の文字をツールチップで出す。文字の出どころは、シェルの定義（tooltipブレスと、プロパティによる差し替え）と、ゴーストの答え（SHIORI リソース `tooltip`）の 2 つ。描画には windows-reactor（WinUI3）を使う（棚卸54の決め）。

### 正典の文（ukadoc・2026-12-23 に MCP で引いた）

- `surfaces.txt` の概要（ https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#introduction_surfaces.txt ）: 「当り判定にカーソルを乗せ続けた時に表示されるツールチップ」
- tooltipブレスの行「当たり判定名,表示内容」（同じ頁の `#entry`）: 「当たり判定の上に来た時に表示するツールチップのテキストを設定。」「既定値: 挙動なし」
- tooltipブレスの記述例（同じ頁の `#introduction_tooltipbrace`）: 見出し `sakura.tooltips`、行の例 `Head,つつかれると痛いです。`、「相方側の設定はkero.tooltips、char*.tooltips」
- SHIORI リソース `tooltip`（ https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#tooltip-tooltip ）: 「シェルにおけるツールチップ内容の取得。」「シェルのサーフェスにマウスカーソルが乗った際に通知。」「シェル側設定がある場合はそちらが優先される。」
  - Reference0「マウスカーソルの x 座標（ローカル座標）」
  - Reference1「マウスカーソルの y 座標（ローカル座標）」
  - Reference2「常に0。」
  - Reference3「本体の場合は0、相方の場合は1。SSP/CROWでは2以降もある。」
  - Reference4「当たり判定の識別子。」
  - Reference5「常に0。」
- プロパティ（ https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html ・SSP 2.3.83）。`currentghost.seriko.tooltip.scope(ID)` に続く名前は次の 5 つ。
  - `.textlist(当たり判定名).text`: 「指定した当たり判定名のツールチップ表示文字列。」「空文字列を指定してSETすると、ツールチップ定義削除扱いとなり、ツールチップを表示しないようにできる。」「[SET有効]」。記述例は、値を渡すと「ツールチップを「頭をなでる」に変更」、空なら「定義削除となり表示されなくなる」
  - `.textlist.index(ID2).text`: 「ツールチップ定義リスト内の指定した位置のツールチップ文字列。」「[SET有効]」
  - `.textlist(当たり判定名).name`: 「指定した当たり判定名の当たり判定名。index指定との互換用の記述であり、特に意味はない。」
  - `.textlist.index(ID2).name`: 「ツールチップ定義リスト内の指定した位置の当たり判定名。」
  - `.textlist.count`: 「ツールチップ定義リストの数。」

この文から、`brief.md` の順（プロパティ → tooltipブレス → SHIORI）を次のように読み直した。プロパティは tooltipブレスと別の出どころではなく、同じ「ツールチップ定義リスト」を実行中に書き換える。だから優先順は「シェルの定義リスト → SHIORI」の 2 段になる。リストは tooltipブレスで始まり、SET で変わる。

### SSP の測り（完了 spec の記録）

`.kiro/specs/completed/mouse-hover-event/research.md` 7 節（SSP 2.9.x・2026-12-19）に、次の記録がある。

- 当たり判定の中で止まると、`OnMouseHover` に続けて同じミリ秒に `tooltip` の問い合わせが来た（OS の設定は 400 ミリ秒、実測は 444〜505 ミリ秒）。
- `OnMouseHover` は、当たり判定に入るたびに多くて 1 回。当たり判定の無い所と、ボタンを押した後は来なかった。

ツールチップが実際に出た時刻・位置・消えた時刻は、どの spec でも測っていない。

### 用語

- **キャラクターの窓**・**当たり判定に居る**・**止まる**・**止まったと見なす時間**・**送れない場面**: `mouse-hover-event` の要件の用語と同じ。止まったと見なす時間は、利用者の OS の設定の「マウスを止めたと見なす時間」（Windows の既定は 400 ミリ秒）。
- **滞在**: カーソルが 1 つの当たり判定に入ってから出るまでの間。
- **定義リスト**: スコープごとの、当たり判定名と表示する文字の組の並び。シェルの読み込みで tooltipブレスから作られ、プロパティの SET で変わる。
- **ツールチップの部品**: 文字と画面の場所を受け取ってツールチップを出し、求められたら消す部品。後の `balloon-link-hover` も使う。

### 要件の段の仮定

正典が黙る点は、次の案で要件を書いた。どれも要件の話し合いで決める。

| 番号 | 案 | 根拠 | 当たる要件 |
| --- | --- | --- | --- |
| 仮定 1 | SET で定義を消した当たり判定は、定義が無いのと同じに扱う。ゴーストが `tooltip` に答えれば、その文字を出す | 正典は「定義削除扱い」と書き、カーソルの同じ形のプロパティも空の SET で「シェルの標準カーソルの表示に戻す」。一方「表示されなくなる」の文は、問い合わせもしない読み方もできる | 2.3・4.5 |
| 仮定 2 | プロパティの 5 行は、値を返すのも SET も本 spec が作る | `currentghost-property-others` は棚卸60で「読み手は `shell-tooltip`」「値なしのまま登記する」と書いた。値と SET は同じ定義リストを使う | 4 |
| 仮定 3 | Windows App Runtime の無い機械ではツールチップを出さず、記録だけを残す | 完了 `wintf-tooltip` は自分で範囲と待ち時間（設定の 2 倍）を持ち、出る時機と消える時機が 2 通りになる。説明が出なくても、ほかの操作はできる | 7 |
| 仮定 4 | 止まったと見なす時間の 1 倍で、`OnMouseHover` と同じ機会に出す | SSP は `OnMouseHover` と同じミリ秒に `tooltip` を問い合わせる | 5.1〜5.4 |
| 仮定 5 | 出たツールチップは時間では消さない。当たり判定を出る・ボタンを押すなどで消す | 完了 `wintf-tooltip` の決めと同じ。SSP は未測定 | 5.5・5.6 |
| 仮定 6 | 名前の付いた当たり判定の上だけで出し、問い合わせる | `OnMouseHover` は当たり判定の外では来ない（SSP の測り）。ただし YAYA の資料には「当たり判定のない箇所は「tooltip[キャラクター番号]」」とあり、外でも問い合わせる版があった可能性がある | 3.1・5.3 |
| 仮定 7 | 文字の中の `\n` だけを改行と読み、ほかの `\` や `%` の書き方は字のまま出す | YAYA の資料「改行は「\n」で行う」。ukadoc は黙っている | 6.1〜6.3 |
| 仮定 8 | SET の結果は、シェルを読み込み直すまで保つ。終了をまたいで保存しない | 正典は「ベースウェアが起動中に保持している各種パラメータ」とだけ書く | 4.9 |
| 仮定 9 | 定義リストの番号は 0 から、`surfaces.txt` に書いた順 | 同じ正典の `currentghost.sound.index(ID)` が「0,1,2...」と数える。`tooltip` の項は黙っている | 4.2 |
| 仮定 10 | 定義リストの当たり判定名は、半角の英字の大小を区別せずに引く | areka のプロパティ名の読み手（`crates/areka-sylphya/src/key.rs`）は、括弧の中の名前も小文字に畳む。区別すると `textlist(Head)` が `Head` の行に届かない。カーソルの定義は綴りどおりに引く決めなので、そこと違う形になる | 1.6・4.3・4.4 |

## Boundary Context

- **In scope**:
  - tooltipブレス（`sakura.tooltips`・`kero.tooltips`・`char*.tooltips`）の読み取りと、読めない行の記録。
  - SHIORI リソース `tooltip` の問い合わせ。
  - プロパティ `currentghost.seriko.tooltip.*` の 5 行の値と SET。
  - キャラクターの窓の上でツールチップを出し、消すこと。
  - `balloon-link-hover` と分け合うツールチップの部品。
  - 決定論のテスト、実機の確かめ、網羅台帳の 7 行、`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - バルーンのツールチップ・`balloon_tooltip`・`OnChoiceHover`・`OnAnchorHover`（`balloon-link-hover`）。
  - カーソルの形（`shell-mouse-cursor` が着地済み）と、`currentghost.seriko.cursor.*`（`currentghost-property-others`）。
  - 当たり判定の形と解き方・出入りの決まり・`OnMouseHover` の送り方。
  - `surfaces.txt` 以外の `surfaces***.txt` の読み込み（`shell-surfaces-split-files`）。
  - 通知領域のアイコンの文言（`tasktray-icon` が着地済み）。
  - ツールチップの文字の大きさ・色・待ち時間を利用者が変える設定。
- **Adjacent expectations**:
  - `mouse-hover-event` が作った、滞在と止まったと見なす時間の決まりをそのまま使う。
  - `currentghost-property-others` は、本 spec の 5 行に値も SET も足さない。網羅台帳の 5 行の持ち主は今その spec なので、本 spec の実装のときに改める。
  - `balloon-link-hover` は、本 spec が決めるツールチップの部品を使い、別の部品を作らない。待ち時間と文字の決め方はあちらが決める。
  - `shell-surfaces-split-files` が分けたファイルを読むようになったら、その中の tooltipブレスも同じ決まりで読まれる。

## Requirements

### Requirement 1: tooltipブレスの読み取り

**Objective:** As a シェルの作者, I want `surfaces.txt` に書いた当たり判定の説明が読まれること, so that SSP 向けに作ったシェルの説明がそのまま出る

#### Acceptance Criteria

1. When シェルを読み込んだ, the areka shall `sakura.tooltips`（スコープ 0）・`kero.tooltips`（スコープ 1）・`char<数>.tooltips`（その数のスコープ）の行を、当たり判定名と表示する文字の組として定義リストに入れる。
2. The areka shall 行の最初の `,` より前を当たり判定名、後ろの全部を表示する文字とし、文字の中の `,` とその前後の空白を書かれたとおりに残す（行の両端と、当たり判定名の前後の空白は除く）。
3. If tooltipブレスの行に `,` が無い・当たり判定名が空・表示する文字が空のどれかに当たる, the areka shall その行を使わず、ブレスの見出し・行の原文・理由を警告として記録し、同じブレスのほかの行は使う。
4. If 見出しが `.tooltips` で終わり、要件 1.1 の 3 つの形のどれでもない, the areka shall そのブレスを使わず、見出しを警告として記録する。
5. If 同じスコープに同じ当たり判定名の行が 2 つ以上ある, the areka shall 後に書いた行の文字を使い、定義リストではその名前を 1 件と数え、使わなかった行を警告として記録する。
6. The areka shall 定義リストの当たり判定名を、サーフェスの当たり判定名・プロパティ名の中の当たり判定名・同じスコープのほかの行の当たり判定名のどれと比べるときも、半角の英字の大文字と小文字を区別せずに突き合わせる（仮定 10）。`name` で返す名前は、tooltipブレスに書かれた綴りにする。
7. The areka shall 今のどのサーフェスにも無い当たり判定名の行も、記録せずに定義リストに入れる（サーフェスが替わると使われることがある）。
8. The areka shall tooltipブレスの有無と中身によって、サーフェス・当たり判定・アニメーション・カーソルの定義の読み取り結果を変えない。

### Requirement 2: 出す文字の決め方

**Objective:** As a シェルとゴーストの作者, I want シェルの定義とゴーストの答えのどちらが出るかが正典どおりに決まること, so that 両方を用意しても SSP と同じ説明が出る

#### Acceptance Criteria

1. When ツールチップを出す機会（要件 5）が来て、そのスコープの定義リストに当たり判定名の文字がある, the areka shall その文字を出し、ゴーストへ `tooltip` を問い合わせない。
2. When ツールチップを出す機会が来て、定義リストにその当たり判定名が無い, the areka shall ゴーストへ `tooltip` を問い合わせ、返った文字を出す。
3. When プロパティの SET で定義を消した当たり判定で機会が来た, the areka shall 定義が初めから無い当たり判定と同じに要件 2.2 に従う（仮定 1）。
4. If 定義リストにもゴーストの答えにも文字が無い, the areka shall ツールチップを出さない。
5. The areka shall 定義リストをスコープごとに分け、あるスコープの定義を別のスコープに使わない。

### Requirement 3: ゴーストへの `tooltip` の問い合わせ

**Objective:** As a ゴーストの作者, I want 当たり判定で止まったときに `tooltip` が正典の Reference で届くこと, so that 時刻や気分に合わせた説明を辞書から返せる

#### Acceptance Criteria

1. When 要件 2.2 で問い合わせる, the areka shall その窓のゴーストへ `tooltip` を、Reference0・1＝カーソルの x・y（`OnMouseHover` と同じ座標）、2＝0、3＝スコープの番号、4＝当たり判定名、5＝0 で 1 回送る。
2. When 同じ止まりで `OnMouseHover` と `tooltip` の両方を送る, the areka shall `OnMouseHover` を先に送る。
3. While 答えを待っている, the areka shall 画面の描画・マウスの操作・トークの再生を止めない。
4. When 答えが届いた時点で、カーソルが同じ滞在に在り、問い合わせてから要件 5.5 の消すきっかけが 1 つも起きていない, the areka shall 返った文字を出す。
5. If 答えが届く前に滞在が終わった、または要件 5.5 の消すきっかけが起きた, the areka shall 答えを捨て、後の滞在にも出さない。
6. If 答えが空か、値なし（204）である, the areka shall ツールチップを出さず、警告を記録しない。
7. If 問い合わせが失敗した, the areka shall ツールチップを出さず、スコープ・当たり判定名・理由を記録する。
8. While ゴーストが起動中・終了中・切り替え中でリソースの問い合わせに答えられない, the areka shall `tooltip` を送らず、ツールチップを出さない。
9. The areka shall `tooltip` の答えを台本として再生しない。

### Requirement 4: プロパティ `currentghost.seriko.tooltip.*`

**Objective:** As a ゴーストの作者, I want 台本から当たり判定の説明を読み、替え、消せること, so that 場面に合わせてシェルの説明を変えられる

#### Acceptance Criteria

1. When `currentghost.seriko.tooltip.scope(ID).textlist.count` が読まれた, the areka shall そのスコープの定義リストの件数を返す（定義の無いスコープは 0）。
2. When `textlist.index(ID2).name` か `textlist.index(ID2).text` が読まれた, the areka shall 定義リストの ID2 番目（0 から・`surfaces.txt` に書いた順）の当たり判定名か文字を返す（仮定 9）。
3. When `textlist(当たり判定名).name` か `textlist(当たり判定名).text` が読まれた, the areka shall その名前の定義の、当たり判定名か文字を返す（名前が数字だけのときも番号ではなく名前として引く）。
4. When `textlist(当たり判定名).text` に空でない文字が SET された, the areka shall その当たり判定の文字を替え、定義が無ければリストの末尾に足す。
5. When `textlist(当たり判定名).text` か `textlist.index(ID2).text` に空の文字が SET された, the areka shall その定義をリストから消し、件数と後ろの番号を詰める。
6. When `textlist.index(ID2).text` に空でない文字が SET された, the areka shall ID2 番目の定義の文字を替える。
7. If 読む相手の定義が無い, the areka shall 値なしを返す。
8. If SET の番号が定義リストの範囲の外, the areka shall 何も変えず、プロパティ名を警告として記録する。
9. The areka shall SET の結果を、そのゴーストのシェルを読み込み直す（起動・シェルの切り替え・読み直し）まで保ち、読み込み直したら tooltipブレスの内容へ戻す。終了をまたいで保存しない（仮定 8）。
10. When SET が済んだ, the areka shall 次にツールチップを出す機会から新しい文字を使い、既に出ているツールチップの文字は変えない。
11. The areka shall 5 行の値と SET を、今あるプロパティの読み書きのどの道（`%property`・`\![get,property]`・`\![set,property]`・MCP のツールなど）からも同じに働かせる。
12. If `count` か `name` に SET された, the areka shall 今と同じに断り、値を変えない（正典に SET の定めが無い）。
13. The areka shall あるゴーストの SET で、同時に動いているほかのゴーストの定義リストを変えない。

### Requirement 5: 出す時機と消す時機

**Objective:** As a 利用者, I want 止めたときだけ説明が出て、離れたらすぐ消えること, so that 触れる所を確かめられ、操作の邪魔にならない

#### Acceptance Criteria

1. When カーソルが当たり判定の上で止まったと見なす時間のあいだ動かなかった, the areka shall `OnMouseHover` と同じ機会に、要件 2 で決めた文字のツールチップを出す（仮定 4）。
2. The areka shall 1 回の滞在で多くて 1 回だけ機会を持ち、消えた後は、当たり判定を出て入り直すまで出さない。
3. While カーソルが名前の付いた当たり判定の外か、絵の透けた所に居る, the areka shall ツールチップを出さず、`tooltip` を問い合わせない（仮定 6）。
4. While ボタンを押している（ドラッグ中を含む）、または送れない場面（右クリックのメニューが開いている・窓が隠れているなど）にある, the areka shall ツールチップを出さない。その後の数え直しは `OnMouseHover` と同じにする。
5. When 次のどれかが起きた, the areka shall 出ているツールチップを消す: カーソルが当たり判定を出た、または窓の外へ出た・マウスのボタンを押した・右クリックのメニューが開いた・窓が隠れた、または閉じた・窓の位置か大きさが変わった・シェルかゴーストの切り替えや終了が始まった。
6. While 要件 5.5 のどれも起きていない, the areka shall ツールチップを時間では消さず、同じ当たり判定の中でカーソルが動いても、出したままにする（仮定 5）。
7. When カーソルが止まっている間にサーフェスが替わった, the areka shall まだ出していなければ、出す時点のサーフェスの当たり判定名で文字を決める。既に出していれば、カーソルが次に動いて当たり判定を出たと分かるまで消さない（`mouse-hover-event` の決め 7 と同じ）。
8. While ゴーストがトークを再生している, the areka shall 再生していないときと同じにツールチップを出す。

### Requirement 6: 文字と見た目と場所

**Objective:** As a 利用者, I want 説明が読みやすい大きさで、カーソルの近くの見える場所に出ること, so that どの画面でも内容を読み切れる

#### Acceptance Criteria

1. The areka shall 文字の中の `\n`（`\` と `n` の 2 字）と改行の文字を、改行として出す（仮定 7）。
2. The areka shall `\n` のほかの `\` で始まる書き方と `%` で始まる書き方を、解釈せず字のまま出す（仮定 7）。
3. The areka shall 要件 6.1・6.2 の読み方を、tooltipブレス・プロパティ・SHIORI の答えのどの文字にも同じに使う。プロパティが返す文字は、改行に直す前の文字にする。
4. The areka shall 文字の周りの余白を WinUI の標準のツールチップより広げず、作者が書いていない空の行・見出し・飾りを足さない。
5. When 1 行が標準のツールチップの幅の上限を超える, the areka shall 折り返して出す（切れ目の無い長い文字列も幅の中で折り返す）。
6. If 文字がカーソルの在る画面の作業域（タスクバーを除いた範囲）に入りきらない, the areka shall ツールチップを作業域の中に収め、入らない分を出さない。
7. When ツールチップを出す, the areka shall 出す時点のカーソルの近くで、カーソルの指す点を覆わず、カーソルの在る画面の作業域からはみ出さない場所に、その画面の拡大率に合う大きさで出す。
8. The areka shall 要件 6.7 を、主画面の上や左に置いた画面（座標が負になる画面）でも満たす。
9. While ツールチップが出ている, the areka shall 前面の窓とキーボードの入力先を変えず、ツールチップをキャラクターの窓より手前に出す（「常に手前に表示」のときも同じ）。
10. The areka shall ツールチップを出し入れすることで、`OnMouseEnter`・`OnMouseLeave`・`OnMouseMove` などのマウスのイベントを余分に送ったり、送らなくしたりしない。
11. When ツールチップが出ている間に利用者がマウスのボタンを押した, the areka shall その 1 回目の押下から、クリック・ドラッグ・右クリックのメニューをツールチップが無いときと同じに働かせる。

### Requirement 7: ツールチップを出せないとき

**Objective:** As a Windows App Runtime を入れていない利用者, I want ツールチップが出ないほかは今と同じに使えること, so that ランタイムの有無で操作が止まらない

#### Acceptance Criteria

1. If 描画の土台が使えない（Windows App Runtime が無い・版が足りない・起こせなかった・途中で終わった）, the areka shall ツールチップを出さず、別の見た目の代わりも出さない（仮定 3）。
2. When 土台が使えないためにツールチップを出せない最初の機会が来た, the areka shall 理由を 1 回だけ記録し、同じ理由では繰り返し記録しない。
3. While 土台が使えない, the areka shall `tooltip` を問い合わせない。プロパティの値と SET（要件 4）と tooltipブレスの記録（要件 1）は、土台が使えるときと同じに働かせる。
4. While 土台が起動の途中にある, the areka shall その間の機会ではツールチップを出さず、起動が済んだ後にさかのぼって出さない。
5. If 土台は使えるのにツールチップを出すことに失敗した, the areka shall 理由を記録し、キャラクターの表示とマウスの操作を続ける。
6. The areka shall ツールチップを出せないことを、ダイアログやゴーストの台詞で利用者に知らせない。

### Requirement 8: 分け合うツールチップの部品

**Objective:** As a `balloon-link-hover` を作る開発者, I want 文字と場所を渡すだけでツールチップを出し消しできる部品, so that バルーンのツールチップが同じ見た目と動きになり、作り直しが要らない

#### Acceptance Criteria

1. When 呼び手が文字と画面の場所（物理ピクセル）を渡した, the ツールチップの部品 shall 要件 6.4〜6.9 のとおりにツールチップを出し、出たか・出せなかったか（理由つき）を呼び手に返す。
2. When 呼び手が、自分の出したツールチップを消すよう求めた, the ツールチップの部品 shall それを消す。求めが届いた時点で別のツールチップに替わっていれば、何もしない。
3. When 出ている間に次のツールチップを出すよう求められた, the ツールチップの部品 shall 前のものを消して新しいものを出し、同時に 2 つ以上出さない（別のゴーストや別の種類の窓からの求めでも同じ）。
4. The ツールチップの部品 shall 渡された文字の改行の文字だけを改行として扱い、`\n` の書き方・当たり判定・スコープ・SHIORI・バルーンの意味を知らない（それらは呼び手が読む）。
5. The ツールチップの部品 shall 出す時機と消す時機を自分では決めず、呼び手の求めに従う。ただし土台が止まるときは自分で消す。
6. The ツールチップの部品 shall WinUI3 のどの種類の部品で描くかを呼び手に見せない（種類を替えても呼び手を変えずに済む）。

### Requirement 9: 記録・確かめ・網羅台帳

**Objective:** As a 開発者, I want 出ない理由が記録で分かり、決めた動きがテストと実機で確かめられること, so that 作者の問い合わせに答えられ、後の変更で壊れたら気付ける

#### Acceptance Criteria

1. When ツールチップを出す機会が来た, the areka shall 詳しい記録の段（既定では出ない段）に、スコープ・当たり判定名・文字の出どころ（定義リスト・SHIORI・なし）と、出したか・出さなかった理由を残す。
2. The areka shall 警告（要件 1.3〜1.5）を、シェルの読み込み 1 回につき同じ行で 1 回だけ記録する。
3. The areka shall 次の点を決定論のテスト（実時間を待たない）で固定する: tooltipブレスの 3 つの見出し・読めない行・`,` を含む文字・重なった行、定義リストと SHIORI の優先順、`tooltip` の Reference 6 つと `OnMouseHover` との順、遅れた答えを捨てること、当たり判定名の大小の違う綴りで引けること、プロパティ 5 行の読みと SET・消した後の件数と番号・シェルを替えた後の戻り、出す時機（ちょうどの時刻と 1 ミリ秒前）・1 滞在 1 回・消すきっかけのそれぞれ、改行の読み方、土台が使えないときに問い合わせも表示もしないこと。
4. When 実機で確かめる, the 確かめの記録 shall 次を示す: 当たり判定で止めると文字が出て、離れると消える・ツールチップの上へカーソルが来ても出入りのイベントが乱れない・前面の窓が替わらない・1 回目の押下が効く・主画面より上に置いた画面（y が負）で場所が合う・拡大率の違う画面で大きさと場所が合う・土台を使えない状態にした起動では何も出ず記録が残る。
5. If 主画面より上に置いた画面で場所がずれた, the 本 spec shall ずれを自分の範囲で直す（ツールチップの部品は本 spec が作るため）。
6. The 網羅台帳 shall 実装の時点で、tooltipブレスの「当たり判定名,表示内容」・SHIORI リソース `tooltip`・`currentghost.seriko.tooltip.*` の 5 行の計 7 行を実物に合わせ、持ち主を本 spec にする。
7. The `doc/COMPAT_ARCHITECTURE.md` §8 shall 実装の時点で、正典が黙る点の決め（上の仮定のうち確定したもの）と、SSP と違うと分かった点を載せる。

## 未決の点（要件の話し合いで決める）

1. SET で消した当たり判定で、ゴーストへ `tooltip` を問い合わせるか（仮定 1）。
2. プロパティ 5 行の値と SET を本 spec が作ることでよいか（仮定 2）。
3. Windows App Runtime の無い機械で、出さずに記録だけにするか、`wintf-tooltip` で出すか（仮定 3）。
4. `OnMouseHover` と同じ時機（設定の 1 倍）でよいか（仮定 4）。
5. 時間で消さないこと、窓が動いたら消すことでよいか（仮定 5・要件 5.5）。
6. 当たり判定の外で問い合わせないことでよいか（仮定 6）。
7. `\n` だけを読むか。末尾の `\e` などを除くか（仮定 7）。
8. SET の結果をシェルの読み込み直しで捨てること、番号を 0 から数えることでよいか（仮定 8・9）。
9. 当たり判定名の大文字と小文字を区別しないことでよいか（仮定 10）。

SSP で測れば決まるのは 1・4〜9。このセッションでは Windows が動かないので測っていない。

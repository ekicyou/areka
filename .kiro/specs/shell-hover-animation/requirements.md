# Requirements Document

## Project Description (Input)

- **困っている人**: マウスが当たり判定に乗っている間だけ見た目を変えたいシェルの作者（例: 頭に乗るとイヤイヤする・× の印に乗ると赤くなる）と、それを使うゴースト「窓際のぱすたさん」。
- **今の状況**: ukadoc の interval の語にマウスの語は無く、乗っている間だけ見た目を変えるには SHIORI の `OnMouseEnter`／`OnMouseLeave` で `\![bind]` を返すしかない。マウスのイベントへの返事は今のトークを置き換えるので、ゴーストはトークの最中は返事を控えるしかなく、ぱすたはトークの最中に × を赤くできない。
- **変えたいこと**: シェルの書き方だけで、名前の付いた当たり判定に乗っている間だけ動くアニメーションを書けるようにする。書き方は interval の新しい語と、bindgroup の「乗っている間だけ ON」の鍵の 2 つ。トークの最中もトークを止めずに見た目が替わる。

## Introduction

本書は、シェルの当たり判定にマウスが乗っている間だけ動くアニメーションについて、書き方・動き・記録・文書を定める。ukadoc に無い areka 独自の書き方で、シェルの作者に向けた公開の約束になる。

### 2 つの書き方（brief で開発者が決めたこと）

| 書き方 | 例 | 向いている絵 |
|---|---|---|
| interval の新しい語 | `animation1500.interval,hover,閉じる` | 動く絵（イヤイヤ）と 1 枚絵の両方 |
| bindgroup の新しい鍵 | `sakura.bindgroup1500.hover,閉じる` | 今の着せ替え（`interval,bind`＋bindgroup）をそのまま使う絵 |

interval の語は、乗っている間ループする形と、乗るたびに 1 回だけ再生する形を書き分ける。

### ぱすたの今のシェル（brief の Current State より）

- 当たり判定 `collision20,430,22,476,54,閉じる`。
- 赤い × は `animation1500.interval,bind`・`animation1500.pattern0,overlay,1510,0,0,0`（surface1510 は赤い × だけ不透明な 1 枚絵）。
- `sakura.bindgroup1500.name,閉じる,赤`（既定は OFF）。
- したいこと: 乗っている間ずっと赤い ×、離れたら元の灰色の ×。

本書の書き方では、ぱすたは `sakura.bindgroup1500.hover,閉じる` を 1 行足すか、interval を `hover,閉じる` に替えるだけでこれを書ける。ぱすたのシェルを書き換えるのはぱすたの側の仕事で、本書の範囲の外である。

### 用語

- **乗る・離れる**: カーソルが、今の面の名前の付いた当たり判定の上に入ること・その上から出ること。SHIORI の `OnMouseEnter`／`OnMouseLeave` と同じ出入りを指す。
- **hover の語**: interval の語 `hover`（決め A1）。
- **乗っている間ループ**: `hover,名前`。乗っている間繰り返し、離れたら止めて消す。
- **乗るたびに 1 回**: `hover+runonce,名前`（語の順は問わない・決め A1）。
- **hover の鍵**: descript.txt の `<スコープ>.bindgroupN.hover,名前`（決め A1）。
- **乗っている間の絵**: hover の語の animation が描く絵と、hover の鍵で ON になった着せ替えの絵。

### 要件の討議で決めたこと

brief が決めきっていなかった所は、要件の討議で次のとおり決めた。各要件の文の後ろに決めの番号を添えた。

- **A1 語の形**: interval の語は `hover`、1 回だけの形は `seriko-interval-combinations` の `+` のつなぎ方に合わせて `hover+runonce`、bindgroup の鍵は `.hover`。当たり判定の名前は 1 つだけ書け、省けない。つなげる語は `runonce` だけ。ukadoc の `mousehover*`（cursorブレス）と `OnMouseHover` の hover は「当たり判定の上でしばらく動かさない」の意味で、本書の `hover` は「乗っている間」（CSS の `:hover` と同じ）の意味になる。この違いは `doc/COMPAT_ARCHITECTURE.md` §8 に書く（要件 9.3）。
- **A10 同じ組の hover の鍵が 2 行**: descript.txt のほかの鍵（`.name`・`.default`）と同じく後の行が勝つ。重複そのものの記録は descript.txt 全体の読み方の話で、本書では足さない。
- **A2 面が替わったとき**: マウスを止めたまま面が替わったら、最後に見たカーソルの位置で新しい面の当たり判定を見直し、変わっていれば出入りとして扱う。
- **A3 台本の `\![bind]` と hover の鍵**: 見た目は「着ている」か「乗っている」のどちらかなら ON にする。hover の鍵は着ている状態そのものを変えない。
- **A4 ループの形の止め方**: 離れたら途中のコマでもすぐ止めて消す。
- **A5 1 回の形の途中で離れたとき**: 最後まで再生する。再生の途中でもう一度乗っても始め直さない。
- **A6 窓が隠れたとき**: 乗っている間に窓が隠れたら、離れたとして扱う。
- **A7 外形**: hover の語の animation は全部の pattern を外形に数え、乗り降りで窓の大きさを変えない。
- **A8 部品**: 入れ子の部品（子のサーフェス）に書いた hover の語も、その窓の当たり判定に従って動く。
- **A9 bindoption**: hover の鍵で ON にした見た目には、bindoption の `exclusive`・`mustselect` を当てない。

## Boundary Context

- **In scope**:
  - interval の hover の語（乗っている間ループ・乗るたびに 1 回・当たり判定の名前）の読み方と動き。
  - bindgroup の hover の鍵の読み方と動き。
  - 乗る・離れるの判定（窓から出たとき・面が替わったとき・窓が隠れたときを含む）と、それをアニメーションの側へ知らせること。
  - トークの最中も止まらずに動くこと。
  - 読めない書き方・どの面にも無い当たり判定の名前の記録（黙って捨てない）。
  - 決定論のテスト・実機の確かめ・`doc/COMPAT_ARCHITECTURE.md` §8 への登記と作者向けの説明・SSP での見え方の測り。
- **Out of scope**:
  - SHIORI のイベント `OnMouseEnter`／`OnMouseLeave`（`mouse-click-wheel-events` が着地済み）と `OnMouseHover`（`mouse-hover-event`）。本書はこれらの送り方・送る時機を変えない。
  - カーソルの形（`shell-mouse-cursor`）・ツールチップ（`shell-tooltip`）・バルーンの上のホバー（`balloon-link-hover`）。
  - 台本の `\i[ID]`（`seriko-script-triggers`）と `\![anim,…]`（後の spec）。
  - 当たり判定の解き方そのもの（`collision`・`collisionex` の読みと、どの当たり判定が手前かの決まり）。今の解き方の答えをそのまま使う。
  - 乗ってから何ミリ秒か待って始める、のような待ち。
  - ぱすたのシェルの書き換え（ぱすたの持ち物）。
  - 右クリックメニューの着せ替えの項目・着せ替えの保存・着せ替えの変化のイベント（`dressup-change-events`）。hover の鍵はどれも変えない（要件 4）。
  - `+` のつなぎ方の決まりそのもの（`seriko-interval-combinations` が決めた。本書はそれに語を 1 つ足すだけ）。
- **Adjacent expectations**:
  - 乗る・離れるの判定は、`mouse-click-wheel-events` が作った窓ごとの見張りの答えを使う。SHIORI へ送る出入りと同じ当たり判定の出入りを見る。
  - `mouse-hover-event` も同じ見張りのファイルを触る。同じウェーブには置かない（ロードマップのウェーブ C43／C44）。
  - 本書に書いていない再生の細部（コマの進み・待ち・`-1`・pattern定義からの呼び出し・`stop`）は、ループの形は単独の `always`、1 回の形は単独の `runonce` の決まりに従う。
  - ロードマップのウェーブ C43 の表で、この spec が触ってよいのは入力（`crates/areka-input` の見張りの 2 ファイルと `Cargo.toml`）・シェルの読み手（`areka-parsers` の interval と bindgroup の読み）・seriko の表と再生のファイル群・`doc/COMPAT_ARCHITECTURE.md` §8 である。同じウェーブのほかの 5 本とは触るファイルが重ならない。ギャップ分析は、この一覧の外に手が届く所を 3 つ挙げた（外形の数え方 `crates/areka-emo-compose/src/plan_extent.rs`・hover の鍵を seriko へ運ぶ `crates/areka-seriko/src/bind.rs`・読み直しの持ち越し `crates/areka-runtime/src/shell_carry.rs`）。どれも同じウェーブのほかの 5 本とは重ならない。`plan_extent.rs` は要件 8.3（決め A7）で触ることが決まった。残りの 2 つは設計の段で決める。一覧の外を触るときは、ロードマップのウェーブの表の触るファイルの欄も直す。

## Requirements

### 要件 1: interval の hover の語の読み方

**Objective:** As a シェルの作者, I want interval に当たり判定の名前を添えた語を書けること, so that 乗っている間だけ動くアニメーションを、ゴーストの台本を書かずにシェルだけで書ける。

#### Acceptance Criteria

1. When interval の語の欄が `hover` で、次の欄に当たり判定の名前があるとき, the areka shall その animation を「乗っている間ループ」として読む（例: `animation1500.interval,hover,閉じる`）（決め A1）。
2. When interval の語の欄が `hover` と `runonce` を `+` でつないだもので、次の欄に当たり判定の名前があるとき, the areka shall その animation を「乗るたびに 1 回」として読み、語の順を問わない（`hover+runonce,頭` と `runonce+hover,頭` は同じ）（決め A1）。
3. The areka shall 当たり判定の名前を、collision定義・collisionex定義に書いた名前と、大文字・小文字を含めた完全一致で見比べる。
4. The areka shall hover の語を、`surface*`ブレス・`surface.append*`ブレス・旧書式の `*interval` のどこに書いても同じに読む。
5. If hover の語の名前の欄が無い、または空なら, then the areka shall その animation を動かさず、要件 6.1 の `warn!` を出す（決め A1）。
6. If hover の語の名前の欄の後ろにさらに欄があるなら（例: `hover,頭,胸`）, then the areka shall その animation を動かさず、要件 6.1 の `warn!` を出す（決め A1）。
7. If hover の語に `runonce` のほかの語をつないだなら（例: `bind+hover,閉じる`・`hover+always,頭`・`hover+random,5`）, then the areka shall その animation を動かさず、要件 6.1 の `warn!` を出す（決め A1）。
8. The areka shall hover の語を含まない interval の読み方・動き・記録を変えない。

### 要件 2: 乗っている間ループ

**Objective:** As a シェルの作者, I want 乗っている間だけ絵を出し続けられること, so that 頭に乗っている間イヤイヤさせたり、× に乗っている間だけ赤くしたりできる。

#### Acceptance Criteria

1. When カーソルが、今の面にある名前の当たり判定に乗ったとき, the areka shall その面の「乗っている間ループ」の animation を最初のコマから始める。
2. While カーソルがその当たり判定に乗っている間, the areka shall 最後のコマの後は最初のコマへ戻って繰り返す（単独の `always` と同じ進み方）。
3. While カーソルがその当たり判定に乗っている間, the areka shall pattern定義が 1 つだけの animation（1 枚絵）の絵を出し続ける。
4. When カーソルがその当たり判定から離れたとき, the areka shall 再生を途中のコマでもすぐ止め、その animation の絵を消す（決め A4）。
5. When 離れた後にもう一度乗ったとき, the areka shall 最初のコマから始め直す。
6. While カーソルが同じ名前の当たり判定の上を動いている間（同じ名前の当たり判定が 2 つ以上あり、その間を移る場合を含む）, the areka shall 乗ったままとして扱い、再生を始め直さない。
7. While カーソルがその当たり判定に乗っていない間, the areka shall その animation の絵を、最初のコマを含めて 1 枚も描かない。

### 要件 3: 乗るたびに 1 回

**Objective:** As a シェルの作者, I want 乗るたびに 1 回だけ動く絵を書けること, so that 頭に乗ったときに 1 回だけ首を振らせられる。

#### Acceptance Criteria

1. When カーソルが、今の面にある名前の当たり判定に乗ったとき, the areka shall その面の「乗るたびに 1 回」の animation を最初のコマから 1 回だけ再生する。
2. When 再生の途中でカーソルが離れたとき, the areka shall 再生を止めずに最後まで進める（決め A5）。
3. When 再生の途中で離れてもう一度乗ったとき, the areka shall 再生を始め直さない（決め A5）。
4. When 1 回の再生を終えた後、離れてもう一度乗ったとき, the areka shall 最初のコマからもう 1 回再生する。
5. The areka shall 1 回の再生を終えた後の絵を、単独の `runonce` の再生を終えた後と同じに扱う。

### 要件 4: bindgroup の hover の鍵

**Objective:** As a シェルの作者, I want 今の着せ替えの組に「乗っている間だけ ON」を 1 行で足せること, so that `interval,bind` と bindgroup で作った今のシェルを書き換えずに使える。

#### Acceptance Criteria

1. When descript.txt に `<スコープ>.bindgroupN.hover,名前` があるとき（例: `sakura.bindgroup1500.hover,閉じる`）, the areka shall 着せ替えの組 N をその名前の当たり判定に結び付けて読む（スコープの頭は `.name`・`.default` と同じものを受け付ける）（決め A1）。
2. While カーソルがその当たり判定に乗っている間, the areka shall 着せ替えの組 N を着ていないときでも、`bind` を含む interval（`bind` 単独と `bind` の組み合わせ）の animation N を、着ているときと同じに動かす。
3. When カーソルがその当たり判定から離れたとき, the areka shall animation N の見た目を、着せ替えの組 N の着ている・着ていないの状態どおりに戻す。
4. While 着せ替えの組 N を着ている間, the areka shall 乗っている・乗っていないに関係なく、animation N を着ているときと同じに動かす（決め A3）。
5. The areka shall hover の鍵による ON を、着せ替えの組の着ている・着ていないの状態と、ゴーストを読み直したときに持ち越す着せ替えの状態のどちらにも反映しない（右クリックメニューの着せ替えの項目と着せ替えの保存は今は無い。作られたときも hover の鍵の ON を含めない）（決め A3）。
6. The areka shall hover の鍵による ON・OFF を、着せ替えの変化として SHIORI へ知らせない。
7. The areka shall hover の鍵による ON に、bindoption の `exclusive`・`mustselect` を当てない（同じカテゴリのほかの組を外さない）（決め A9）。
8. If hover の鍵の名前が空なら, then the areka shall その行を読まず、要件 6.1 の `warn!` を出す。
9. If 同じスコープの同じ組 N に hover の鍵が 2 行以上あるなら, then the areka shall descript.txt のほかの鍵と同じく後の行を使う（決め A10）。

### 要件 5: 乗る・離れるの判定

**Objective:** As a シェルの作者とゴーストの利用者, I want 乗る・離れるが見たとおりに遅れずに決まること, so that 絵が残ったり出遅れたりしない。

#### Acceptance Criteria

1. The areka shall 乗る・離れるを、SHIORI の `OnMouseEnter`／`OnMouseLeave` と同じ当たり判定の出入りで決める（当たり判定の手前・奥の決まりも同じ）。
2. When 当たり判定が変わるカーソルの動きを受けたとき, the areka shall その動きを受けた処理の中で乗る・離れるを決めてアニメーションの側へ知らせ、次の入力・次のフレームを待たない。
3. The areka shall SHIORI へ送るマウスの知らせの間引き（止まっている間の動きを落とす仕組み）で、乗る・離れるの知らせを落とさない。
4. When カーソルが窓の外へ出たとき, the areka shall その窓で乗っていたすべての当たり判定から離れたとして扱う。
5. When マウスを止めたまま面が替わったとき, the areka shall 最後に見たカーソルの位置で新しい面の当たり判定を見直し、名前が変わっていれば離れる・乗るとして扱う。この見直しはアニメーションの側だけに効かせ、SHIORI へ送る出入り（カーソルが動いたときだけ確かめる・`mouse-click-wheel-events` の決まり）の控えを書き換えない（決め A2）。
6. When カーソルが乗っている間にその窓が隠れたとき（交代モードで隠れた窓を含む）, the areka shall 離れたとして扱い、乗っている間の絵を消す（決め A6）。
7. While 右クリックメニューが開いている間, the areka shall 乗る・離れるの判定を止めない（メニューを開いたまま離れても、乗っている間の絵を残さない）。
8. The areka shall 乗る・離れるを窓ごとに分けて扱い、ある窓の当たり判定に乗ったことで、ほかの窓（ほかのスコープ・バルーン）の絵を変えない。
9. The areka shall SHIORI へ送る `OnMouseEnter`／`OnMouseLeave` の中身と時機を、本書の前と変えない。

### 要件 6: 読めない書き方とどこにも無い名前の記録

**Objective:** As a シェルの作者, I want 書き間違いが記録に出ること, so that 「書いたのに何も動かず、何も言われない」にならない。

#### Acceptance Criteria

1. If 要件 1.5〜1.7・4.8 のどれかに当たるなら, then the areka shall 面の番号（bindgroup の鍵ではスコープと組の番号）・animation の番号・元の綴り・読まない理由を載せた `warn!` を出す。
2. If hover の語・hover の鍵に書いた名前の当たり判定が、そのシェルのどの面の collision定義・collisionex定義にも無いなら, then the areka shall その名前と、書いた面・animation の番号（または組の番号）を載せた `warn!` を出す。
3. If hover の鍵の組 N に当たる `bind` を含む interval の animation が、そのシェルのどの面にも無いなら, then the areka shall スコープと組の番号を載せた `warn!` を出す。
4. The areka shall 6.1〜6.3 の `warn!` を、シェルの読み込み 1 回につき項目ごとに 1 回だけ出す（乗る・離れるのたびに出す記録は 0 件）。
5. The areka shall 大文字を含む `Hover` などの綴りを、知らない語として今の決まりどおりに扱う（hover の語として読まない）。

### 要件 7: トークの最中も動くこと

**Objective:** As a ゴーストの作者, I want トークの最中も乗っている間の絵が替わること, so that お別れの演出などのトークを止めずに × を赤くできる。

#### Acceptance Criteria

1. While トークの再生中（文字の表示中・クリック待ち・選択肢の表示中を含む）, the areka shall 要件 2〜5 の動きを、トークのないときと同じに行う。
2. The areka shall 乗っている間の絵を替えるために、SHIORI へ何も送らず、再生中のトークを止めず、置き換えない。
3. When トークの台本が面を切り替えたとき, the areka shall 要件 8.1 のとおり新しい面で乗っている間の絵を扱う。

### 要件 8: 面の切り替え・部品・外形

**Objective:** As a シェルの作者, I want 面が替わっても、入れ子の部品でも、乗っている間の絵が見たとおりに出ること, so that 面ごとに書いた絵が混ざったり切れたりしない。

#### Acceptance Criteria

1. When 面が替わったとき, the areka shall 前の面の乗っている間の絵を消し、新しい面で乗っている当たり判定に結び付いた animation を、乗ったときと同じに始める（要件 5.5 の見直しの結果に従う）（決め A2）。
2. Where 入れ子の部品（element定義の子のサーフェス）に hover の語の animation があるとき, the areka shall その窓の今の当たり判定に従って、一番上の面と同じに動かす（決め A8）。
3. The areka shall hover の語の animation の全部の pattern を面の外形に数え、乗る・離れるで窓の大きさを変えない（決め A7）。
4. The areka shall hover の鍵を書いた animation N の外形の数え方を、hover の鍵が無いときと変えない。

### 要件 9: SSP との互換と文書

**Objective:** As a シェルの作者, I want 同じシェルを SSP でも使え、areka の独自の書き方を文書で引けること, so that areka 向けに 1 行足しても SSP で壊れず、書き方を自分で調べられる。

#### Acceptance Criteria

1. The areka shall hover の語・hover の鍵を含むシェルを読んでも、同じファイルのほかの行の読み方を変えない。
2. The areka shall SSP（2.9 系）に hover の語・hover の鍵を含むシェルを読ませたときの見え方（その行を読み飛ばしてほかの行を生かすか）を測り、結果を `doc/COMPAT_ARCHITECTURE.md` §8 の行に書く。
3. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 に、hover の語・hover の鍵の書き方・動き・記録を「areka が決めた点」として、シェルの作者が書き方を引ける例（ぱすたの × の例を含む）を添えて登記する。ukadoc の `mousehover*`・`OnMouseHover` の hover（しばらく動かさない）と、本書の `hover`（乗っている間）の意味の違いも書く（決め A1）。
4. The areka shall 網羅台帳（ukadoc の項目ごとの対応表）に新しい行を足さない（ukadoc に無い書き方なので台帳の項目は無い）。ただし、interval の組み合わせで使える語を列挙している既存の行（`doc/ukadoc-coverage/ledger/assets.toml`）と `doc/COMPAT_ARCHITECTURE.md` §8 の「組める範囲」の文は、hover の語を足した後の範囲に合わせて直し、台帳の報告を作り直す。

### 要件 10: 確かめ

**Objective:** As a 開発者, I want 動きを決定論のテストと実機で確かめられること, so that 後の spec が同じファイルを触っても壊れたことに気付ける。

#### Acceptance Criteria

1. The areka shall 次の場面を、実際のマウスと時計を使わない決定論のテストで確かめる: 乗る・離れる・同じ名前の間の移動・窓の外へ出る・面が替わる（止めたまま）・窓が隠れる・メニューが開いている間・トークの最中・入れ子の部品・ループの形・1 回の形・hover の鍵・台本の `\![bind]` との重なり・要件 6 の各記録。
2. The areka shall 要件 2・4・7 の見た目を、画面のロックを外した机の実機で、カーソルを動かして確かめる（排他テストの机で順を取る）。

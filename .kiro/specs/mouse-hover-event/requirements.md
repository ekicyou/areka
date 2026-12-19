# Requirements Document

## Project Description (Input)

- **困っている人**: `OnMouseHover` に返事を用意したゴーストの作者と、そのゴーストを使う利用者。キャラクターの当たり判定の上でカーソルを止めて待っても、areka は SHIORI へ何も知らせない。返事は 1 度も呼ばれず、「何も喋らない」という形でだけ現れる。記録にも出ない（網羅台帳の `ukadoc:list_shiori_event:OnMouseHover:1` は `absent`・持ち主なし・priority A12）。
- **今の状況**:
  - kanade の送ってよいイベントの表に `OnMouseHover` は無く、組み立てる関数も無い。
  - カーソルがキャラクターの窓のどの当たり判定の上に居るかは、入力の見張り（`mouse-click-wheel-events` が作り、`shell-hover-animation` が見た目の名前と画面座標を足した）が毎回の刻みで追っている。止まったかどうかの時計は無い。
  - カーソルの形の `mousehover*`（`shell-mouse-cursor`）は、OS の「マウスを止めたと見なす時間」（Windows の既定は 400 ミリ秒）で止まったと見なしている。SHIORI へは何も送らない。
  - カーソルがキャラクターの窓の上で止まっていても、`OnMouseMove` の道は毎回の刻みで当たり判定を解き直している（`idle-cpu-load` の申し送り・直しは `deferred-hit-test.patch` に用意してあり、採っていない）。
- **変えたいこと**:
  - キャラクターの窓の上でカーソルが止まったら、正典の Reference の並びで `OnMouseHover` が届く。
  - 止まってから送るまでの時間・繰り返し・当たり判定の外・ボタンを押している間・ドラッグ中・トークの最中の扱いを、SSP で測った値に合わせて決め、`doc/COMPAT_ARCHITECTURE.md` §8 に書く。
  - 網羅台帳の行が実物と合い、決定論のテストで「止まると 1 回送る」「動いている間は送らない」「当たり判定の識別子と座標」が固定される。
- 詳細は同じフォルダの `brief.md`（末尾の「2026-12-19 棚卸58の再測定」が最新）と、見送った直しの説明 `deferred-hit-test.md`。

## Introduction

正典（ukadoc「SHIORI Event」の `OnMouseHover`・ https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseHover ）は「マウスが静止している際に発生。」とだけ書く。Reference0／1＝カーソルの x／y（ローカル座標）・2＝常に 0・3＝本体 0／相方 1（SSP/CROW では 2 以降もある）・4＝当たり判定の識別子・5＝常に 0・6＝入力の種類（`touch`・`pen`・`eraser`・`mouse`）。

正典は次の点に黙っている。本書はこれらを決め、決めた中身を `doc/COMPAT_ARCHITECTURE.md` §8 に書く（要件 7）。正典が黙る所は SSP の振る舞いを一次情報とする。

- 何ミリ秒止まれば起きるか。
- 1 回止まるごとに 1 回か、止まり続ける間繰り返すか。
- 当たり判定の外（キャラクターの窓の上だが、名前の付いた当たり判定の無い所）で起きるか。
- ボタンを押している間・ドラッグ中・トークの最中に起きるか。

SSP の振る舞いは要件の段で測った（2026-12-19・`research.md` 7 節）。SSP は、当たり判定の中で動いてから止まると約 450〜500 ミリ秒で `OnMouseHover` を 1 回送り、同じ当たり判定に居る間は 2 回目を送らない。当たり判定の外・ボタンを押している間は送らず、トークの最中は送る。

### 用語

- **キャラクターの窓**: シェルの絵を出す窓。本体（スコープ 0）・相方（スコープ 1）・スコープ 2 以降の全部を指す。バルーンの窓は含めない。
- **窓の上に居る**: areka が `OnMouseEnterAll` を送ってから `OnMouseLeaveAll` を送るまでの間。今の見張りの「窓の上に居る」と同じ範囲で、本書はこの範囲を変えない。
- **当たり判定に居る**: areka がその当たり判定の名前で `OnMouseEnter` を送ってから `OnMouseLeave` を送るまでの間。今の見張りの出入りと同じ範囲で、出入りはカーソルが動いたときだけ決まる（止まっている間に面が替わっても出入りは送らない・`doc/COMPAT_ARCHITECTURE.md` §8）。本書はこの範囲を変えない。
- **止まる**: 当たり判定に居るカーソルが、止まったと見なす時間のあいだ動かないこと。
- **止まったと見なす時間**: 要件 2.1 で決める時間。
- **送れない場面**: 右クリックのメニューが開いている間・窓が隠れている間・席のマウスの知らせを止めている間（ゴーストの切り替えで窓を隠している間・交代モードで隠れている席）・終了の手続きやゴーストの切り替えを待っている間。今の areka がほかのマウスのイベントを送らない場面と同じ。

### 要件の段の決め

正典が黙る点は、SSP の測り（`research.md` 7 節）を一次情報として、要件の討議で次のとおり決めた。各要件の文の後ろに決めの番号を添えた。

| 番号 | 決めの中身 | SSP との関係 | 当たる要件 |
| --- | --- | --- | --- |
| 決め 1 | 名前の付いた当たり判定の上でだけ送る。当たり判定の無い所・絵の透けた所では送らない | 同じ | 1.2・1.6・4.3 |
| 決め 2 | 当たり判定に居る間に多くて 1 回送る。止まり続けても、同じ当たり判定の中で動いてまた止まっても 2 回目は送らない。当たり判定を出て、入り直したら（同じ名前でも）また送れる | 同じ | 1.1・1.3・1.4・2.3・4.4 |
| 決め 3 | 当たり判定へ入った動きのまま止まったときも、その動きから数える | 違う（SSP は判定の中でもう 1 度動くまで数えない）。違いは §8 に書く | 2.5 |
| 決め 4 | 止まったと見なす時間は、カーソルの形の `mousehover*` と同じ「利用者の OS の設定の時間」（Windows の既定は 400 ミリ秒） | 近い（SSP は 444〜505 ミリ秒。OS の設定に従うかは未確認） | 2.1・2.3 |
| 決め 5 | ボタンを押している間（ドラッグ中を含む）は送らない。当たり判定に居る間にボタンを押したら、放した後も、その当たり判定を出るまで送らない | 同じ | 3.1・3.2 |
| 決め 6 | 送れない場面の間に時間が経っても送らず、覚えもしない。場面が終わった時点でカーソルが当たり判定に居て、その当たり判定でまだ送っていなければ、その時点から数え直す | 測っていない | 3.3・3.4 |
| 決め 7 | 止まっている間に面が替わっても数え直さない。送るときは送る時点の面で当たり判定を決め、そこに当たり判定が無ければ送らない。面が替わって名前が替わっても、当たり判定へ入り直したとは見なさない | 測っていない | 4.1〜4.4 |
| 決め 8 | 見送った直し（止まったカーソルの当たり判定を `OnMouseMove` の道で解き直さない）を本書で採る。`OnMouseMove` の送り方が前と同じことをテストで示し、CPU の比べはしない | SSP に無い | 6・7.5 |

トークの最中も送る（要件 3.5）は SSP と同じで、測りで確かめた。

## Boundary Context

- **In scope**:
  - キャラクターの窓の当たり判定の上で止まったときの `OnMouseHover` の送出（Reference の並び・時機・回数・送らない場面）。
  - 止まったかどうかの判定と、その時計。
  - kanade の送ってよいイベントの表への `OnMouseHover` の追加と、その組み立て。
  - 止まったカーソルの当たり判定を `OnMouseMove` の道で解き直さない直し（決め 8）。
  - 網羅台帳の行、`doc/COMPAT_ARCHITECTURE.md` §8 の行、決定論のテスト。
- **Out of scope**:
  - `OnMouseEnter`／`OnMouseLeave`・`OnMouseEnterAll`／`OnMouseLeaveAll`・単押しのクリック・ホイール（`mouse-click-wheel-events` が着地済み）。本書はこれらの送り方・送る時機を変えない。
  - SSP が `OnMouseHover` の直後に送る `tooltip` の照会と、ツールチップ（`shell-tooltip`）。当たり判定に乗っている間だけ動くシェルのアニメーション（`shell-hover-animation` が着地済み）・カーソルの形（`shell-mouse-cursor` が着地済み）。
  - バルーンの窓の上のホバー。今の areka はバルーンの窓のマウスを SHIORI へ送らず、本書もそれを変えない。
  - タッチ・ペン・消しゴムの入力の見分け。Reference6 はほかのマウスのイベントと同じく `mouse` にする。
  - 当たり判定の解き方そのもの（どの位置をどの当たり判定と見るか）と、`OnMouseMove` の間引きの決まり。
- **Adjacent expectations**:
  - 止まったかどうかの判定は、入力の見張りが追っている「窓の上に居るか・どの当たり判定の上か」をそのまま使う。見張りの出入りの決まりは変えない。
  - 送る道は、ほかのマウスのイベント（`OnMouseEnter` など）と同じ道を使う。返事の台本の扱い（再生・今のトークとの関係・`Status` の欄）もそれと同じ。
  - 後の `shell-tooltip` は、本書の止まったと見なす時間の決めを使う見込み。
  - ロードマップのウェーブ C44（棚卸58）で、この spec が触ってよいのは入力の見張りの 2 ファイル（`crates/areka-input/src/{char_watch,hover_region}.rs`）・見送った直しの 3 ファイル（`crates/areka-input/src/{lib,throttle,char_pointer_tests}.rs`）・kanade の `msg.rs` と `schedule/{mouse_events,events}.rs`・兄弟のテスト・網羅台帳の `OnMouseHover` の行・`doc/COMPAT_ARCHITECTURE.md` §8 の末尾の行である。設計の段の決めしだいで、OS の知らせかカーソルの形に関わる 2 ファイル（`crates/wintf/src/ecs/cursor/answer.rs`・`crates/areka-input/src/cursor_answer.rs`）と、OS の時間の読み口（`crates/tool-bindings/src/areka-input.txt` と生成物）にも触る。同じウェーブの `end-task-helper-tree` は kanade の `msg.rs` に触らない約束で、`msg.rs` を変えるのは本書だけである。`schedule/events.rs` は 994 行で、足すのは語 1 つと ukadoc の行だけにする（1,000 行の目安を超えない）。

## Requirements

### Requirement 1: 止まったときの `OnMouseHover` の送出

**Objective:** As a ゴーストの作者, I want キャラクターの当たり判定の上でカーソルを止めたら `OnMouseHover` が届くこと, so that 辞書に用意した「じっと見つめられた」ときの返事が SSP と同じに呼ばれる

#### Acceptance Criteria

1. When キャラクターの窓の当たり判定に居るカーソルが止まったと見なす時間のあいだ動かず、その当たり判定に入ってからまだ `OnMouseHover` を送っていない, the areka shall その窓のスコープについて `OnMouseHover` を SHIORI へ送る（決め 2）。
2. When `OnMouseHover` を送る, the areka shall Reference0／1 に止まった位置の x／y を `OnMouseMove` と同じ座標の取り方（サーフェスの座標）で、Reference2 に `0`、Reference3 にその窓のスコープ、Reference4 にその位置の当たり判定の名前、Reference5 に `0`、Reference6 に `mouse` を入れる。
3. While カーソルが同じ当たり判定に居る, the areka shall 止まり続けても、その当たり判定の中で動いてまた止まっても、2 回目の `OnMouseHover` を送らない（決め 2）。
4. When `OnMouseHover` を送った後にカーソルがその当たり判定を出て、当たり判定へ入り直し（同じ名前でも別の名前でも）、止まった, the areka shall もう 1 回 `OnMouseHover` を送る（決め 2）。
5. While カーソルが動き続けている, the areka shall `OnMouseHover` を送らない。
6. If カーソルが窓の上の、名前の付いた当たり判定の無い所で止まった, the areka shall `OnMouseHover` を送らない（決め 1）。
7. If 止まったと見なす時間が経つ前に、カーソルが当たり判定か窓の上から出た, the areka shall 出た当たり判定について `OnMouseHover` を送らない。
8. The areka shall 本体・相方・スコープ 2 以降の、どのキャラクターの窓でも同じ決まりで `OnMouseHover` を送る。

### Requirement 2: 止まったと見なす時間と時機

**Objective:** As a 利用者, I want カーソルを止めてから決まった時間で反応が来ること, so that 止めるたびに反応の早さがばらつかず、カーソルの形の変わり方とも食い違わない

#### Acceptance Criteria

1. The areka shall 止まったと見なす時間を、カーソルの形の `mousehover*` と同じ時間（利用者の OS の設定の「マウスを止めたと見なす時間」・Windows の既定は 400 ミリ秒）にする（決め 4）。
2. The areka shall 送る期限を、最後に動いた時刻に止まったと見なす時間を足した時刻として描画の回の区切りに丸めずに決め、ほかに入力も描画も無い間も、期限の後の最初の回で `OnMouseHover` を送る（次の入力を待たない）。
3. When `OnMouseHover` を送る, the areka shall 同じ止まりについて、カーソルの形も `mousehover*`（シェルに在れば）へ替わる状態にする（2 つの「止まった」を食い違わせない。カーソルの形が替わっても `OnMouseHover` を送るとは限らない・決め 2・決め 4）。
4. When 止まったと見なす時間が経つ前にカーソルが動いた, the areka shall 動いた時点から時間を数え直す。
5. When カーソルが当たり判定へ入った動きのまま止まった, the areka shall その動きの時刻から止まったと見なす時間を数える（決め 3）。

### Requirement 3: 送らない場面

**Objective:** As a ゴーストの作者, I want ボタンを押している間やメニューが開いている間には `OnMouseHover` が来ないこと, so that ドラッグやクリックやメニューの操作の途中と直後に、止まったときの返事が割り込まない

#### Acceptance Criteria

1. While マウスのボタンを押している（ドラッグ中を含む）, the areka shall `OnMouseHover` を送らない（決め 5）。
2. When 当たり判定に居る間にボタンを押した, the areka shall ボタンを放した後も、その当たり判定を出るまで `OnMouseHover` を送らない（決め 5）。
3. While 送れない場面（右クリックのメニューが開いている・窓が隠れている・席のマウスの知らせを止めている・終了の手続きやゴーストの切り替えを待っている）にある, the areka shall ほかのマウスのイベントと同じ所で `OnMouseHover` を止めて送らず、止まったと見なす時間が経ったことを後で送るために覚えもしない（決め 6）。
4. When 送れない場面が終わった時点で、カーソルが当たり判定に居て、その当たり判定でまだ `OnMouseHover` を送っていない, the areka shall その時点から止まったと見なす時間を数え直し、その間動かなければ `OnMouseHover` を 1 回送る（決め 6）。
5. While ゴーストがトークを再生している, the areka shall ほかのマウスのイベントと同じに `OnMouseHover` を送る（SSP も `Status: talking` で送る）。

### Requirement 4: 止まっている間に面が替わったとき

**Objective:** As a ゴーストの作者, I want 止まっている間に表情が替わっても、届く当たり判定の名前が今の絵と合っていること, so that 返事の中で使う当たり判定の名前が、利用者に見えている絵とずれない

#### Acceptance Criteria

1. When カーソルが止まっている間に、その窓の面が替わった, the areka shall 止まったと見なす時間を数え直さない（決め 7）。
2. When 面が替わった後に `OnMouseHover` を送る, the areka shall Reference4 を、送る時点の面でカーソルの位置にある当たり判定の名前にする（決め 7）。
3. If 送る時点の面で、カーソルの位置に名前の付いた当たり判定が無い, the areka shall `OnMouseHover` を送らない（決め 1・決め 7）。
4. When 面が替わって、カーソルの位置にある当たり判定の名前が替わった, the areka shall 当たり判定へ入り直したとは見なさず、`OnMouseHover` を送った後ならカーソルが動いて当たり判定を出入りするまで 2 回目を送らない（決め 2・決め 7）。

### Requirement 5: 返事の扱いと記録

**Objective:** As a ゴーストの作者・開発者, I want `OnMouseHover` の返事がほかのマウスのイベントと同じに扱われ、送ったことが記録で分かること, so that 返事が出ないときに、送っていないのか返事が無いのかを記録から見分けられる

#### Acceptance Criteria

1. When SHIORI が `OnMouseHover` にさくらスクリプトを返した, the areka shall その台本を、ほかのマウスのイベント（`OnMouseEnter` など）の返事と同じ決まりで再生する。
2. When `OnMouseHover` を送った, the areka shall ほかのマウスのイベントと同じ記録の行に、イベント名・スコープ・当たり判定の名前を出す。
3. The areka shall `OnMouseHover` を送ってよいイベントとして扱い、「送ろうとして断られた」記録を出さない。

### Requirement 6: 止まったカーソルの当たり判定の解き直しをやめる

**Objective:** As a 利用者, I want カーソルをキャラクターの上に置いたままにしても CPU を余計に使わないこと, so that 止まっているカーソルのために毎回の刻みで同じ当たり判定を解き直す費用（`idle-cpu-load` の周 3 で毎秒約 120 回）が無くなる

#### Acceptance Criteria

1. While カーソルがキャラクターの窓の上で同じ位置に止まっている, the areka shall `OnMouseMove` を送るかを決めるための当たり判定を、動いた直後の 1 回のほかは解き直さない（決め 8）。`OnMouseHover` を送る時点・面が替わった時点の解き直しは、この決まりに含めない。
2. The areka shall この直しの前と後で、`OnMouseMove` を送るかどうか・送る内容（座標・当たり判定の名前）・間引きの決まりを変えない（決め 8）。
3. When カーソルが動いた, the areka shall 動いた位置の当たり判定を解き、今までと同じに `OnMouseMove` の間引きへ渡す（決め 8）。

### Requirement 7: 正典が黙る所の決め・網羅台帳・テスト

**Objective:** As a 開発者, I want 決めた振る舞いが SSP の測りに裏付けられて文書に残り、テストで固定されること, so that 後の spec（`shell-tooltip` ほか）が同じ決めを使え、変えたときにテストが赤になる

#### Acceptance Criteria

1. The areka shall 正典が黙る点（止まったと見なす時間・回数・当たり判定の外・ボタンを押している間とドラッグ中・トークの最中・送れない場面の後・面が替わったとき）を、SSP で測った振る舞い（`research.md` 7 節）を一次情報として、上の決め 1〜7 のとおりにする。
2. The areka shall `doc/COMPAT_ARCHITECTURE.md` §8 の表の末尾に、決め 1〜7 の中身と、SSP と違う点（決め 3: SSP は当たり判定へ入った後に判定の中でもう 1 度動くまで数えない）とその理由を書く。
3. The areka shall 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `ukadoc:list_shiori_event:OnMouseHover:1` を `implemented`・持ち主 `mouse-hover-event` に改め、note を実物に合わせる。
4. The areka shall 決定論のテスト（実時間を待たず、時刻を外から与える）で、少なくとも次を固定する: 止まったと見なす時間がちょうど経った時点で 1 回送ること・その 1 ミリ秒前には送らないこと・止まり続けても、同じ当たり判定の中で動いてまた止まっても 2 回目を送らないこと・当たり判定を出て入り直せばもう 1 回送ること・当たり判定へ入った動きのまま止まっても送ること・動いている間は送らないこと・Reference3 と Reference4 と座標の値・当たり判定の無い所では送らないこと・ボタンを押している間と、押した後に同じ当たり判定に居る間は送らないこと・送れない場面では送らず、場面が終わった時点から数え直すこと・面が替わったときは送る時点の面で当たり判定を決めること。
5. The areka shall 止まったカーソルの当たり判定を `OnMouseMove` の道で 1 回しか解かないことと、`OnMouseMove` の送る列が直しの前と同じであることをテストで固定する（決め 8）。

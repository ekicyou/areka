# Requirements Document

## Project Description (Input)
**誰が困っているか**: キャラクターを一時的に画面から片付けたい利用者と、最小化に合わせて動きや絵を変えたいゴーストの作者。

**今の状況**: areka には最小化が無く、片付けるには終了するしかない。台本の `\![set,windowstate,minimize]` は警告を 1 行残すだけで何も起きない。`OnWindowStateMinimize`・`OnWindowStateRestore` は一度も SHIORI へ届かず、descript の `icon.minimize` と SHIORI のリソース `hidebutton.caption` も使われない。

**何を変えるか**: メニューの「アイコン化」か台本のタグで、そのゴーストのキャラクターとバルーンを画面から消し、通知領域のアイコンから元に戻せるようにする。消えるときと戻ったときのイベントを SHIORI へ送り、消えている間はアイコンを `icon.minimize` の絵にする。メニューの項目名はゴーストが決められるようにする。

## Introduction
この spec は、ゴーストを終了させずに画面から片付け、通知領域のアイコンから戻す働きを作る。

例: 利用者が「えみり」を右クリックして「アイコン化」を選ぶと、キャラクターとバルーンが消える。通知領域のアイコンは残り、絵が `icon_minimize.ico` に、文言が「areka[Minimize]/[ゴーストの名前]」に替わる。アイコンをクリックすると、えみりが元の位置に戻り、`OnWindowStateRestore` に返した台詞を話す。

基にした資料は `brief.md` で、食い違う所は後の日付の節を優先した。brief と正典だけでは決まらない点は、末尾の「決めたこと」に置いた（2026-12-30 の要件の話し合いで、開発者から承認を任された親セッションが、全部を推奨案で承認した）。

この文書で使う語:

- **アイコン化**: ゴーストの窓を画面から隠し、通知領域のアイコンだけを残すこと。正典の「最小化」に当たる。Windows の最小化の操作は使わない。
- **ゴーストの窓**: そのゴーストの全部のキャラクターの窓とバルーンの窓。設定の窓・説明書の窓・タスクバー用の見えない窓は含まない。
- **アイコン**: areka が通知領域に、起きているゴーストごとに 1 つ出すアイコン。
- **アイコンのクリック**: アイコンの左クリック。キーボードでアイコンを選んで Enter キーかスペースキーを押す操作を含む。
- **アイコン化のタグ**: `\![set,windowstate,minimize]`。
- **理由**: `OnWindowStateMinimize`・`OnWindowStateRestore` の Reference0 に入れる語。
- **差し替え**: 台本の `\![set,tasktrayicon,…]` で替えたアイコンの絵か文言（`tasktray-ghost-icon`）。
- **交代モードで隠れている**: 交代モードで、表示中のゴーストでないために窓が出ていない状態。アイコン化とは別の状態である。

## 正典と検体で確かめたこと
2026-12-30 に ukadoc と SSP のヘルプを引き直し、`vendors/sample_ghost/` の検体の辞書を読んだ。

| 項目 | 分かったこと | 出どころ |
| --- | --- | --- |
| タグ | 「最小化する。」だけで、戻すタグは無い | ukadoc `\![set,windowstate,minimize]` |
| 最小化のイベント | 「最小化が指示された際に発生。※SSPのみ設定で喋らせることが可能。」 | ukadoc `OnWindowStateMinimize` |
| 復帰のイベント | 「最小化が解除された際に発生。」Reference0 は「最小化された理由」で、戻した操作の種類ではない | ukadoc `OnWindowStateRestore` |
| 理由の語 | `system`・`script`・`sakuraapi`・`user`（メニュー操作）の 4 つ | 同上 |
| 最小化のときの台詞 | 設定「最小化時に喋らない」は「最小化される直前に喋る」のを無効にする。最小化の間の話を決める設定ではない。既定値の記述は無い | SSP のヘルプ「設定：ゴースト(1)」 |
| 最小化の間の話 | 正典に決まりは無い。華和梨の文書は「OnSecondChangeが最小化しているときも発生する」とし、台詞が捨てられるかを Reference3 で見分けるよう勧める。SSP の BTS 0000286 は、最小化の間は `OnSoundStop` が NOTIFY で届くと書く。どちらも「最小化の間は話せない」と読める | 華和梨の文書「自発トーク」・`bts-ledger.md` |
| 検体の作り | YAYA の検体（claudia・konnoyayame・emily4）の土台は、`Status` に `minimizing` が在ると話せないと見なす。claudia ではその判定で雑談を止める | 各検体の `shiori3.dic`・`yaya_shiori3.dic` |
| ほかの系統の検体が黙る条件 | pasta（emo2・pasta-in-windows）は `Status` の `minimizing` を見て何も出さない。里々（R_POST_and_KOMAINU）は Reference3 だけを見る。華和梨（dot_sakura）はどちらも見ず、`OnWindowStateMinimize` を受けて自分で止まる。pasta と里々は文書で確かめ、同梱の DLL では確かめていない | `research.md` 5.1 |
| 話せないときの `OnSecondChange` | 「トーク再生不能な時は、Reference3が0になった上でNOTIFYでイベント通知される。返されたスクリプトは無視される。」 | ukadoc `OnSecondChange` |
| 検体の復帰の台詞 | claudia・konnoyayame・emily4・`dot_sakura`・里々の標準テンプレートが `OnWindowStateRestore` に台詞を持つ | 各検体の辞書 |
| 検体の最小化の台詞 | claudia は台詞を持つが、「SSP の設定で『最小化時に喋る』が有効なときだけ表示される」と書き、理由が `script` か `sakuraapi` なら黙る。`dot_sakura` は台詞を返さず、時刻を覚えるだけ | 同上 |
| 戻し方 | 「通知領域（タスクトレイ）に表示されているアイコンをダブルクリックします。」 | SSP のヘルプ「右クリックメニュー」 |
| 絵 | `icon.minimize` の既定値は「iconの指定」。動く画像も指せる（SSP 2.9.40） | ukadoc `icon.minimize` |
| 文言 | 既定は最小化の間「SSP[Minimize]/[起動中のゴースト名]」 | ukadoc `\![set,tasktrayicon,…]` |
| 項目名 | `hidebutton.caption` は「アイコン化の名称。」 | ukadoc SHIORI Resource |
| 「常にトレイアイコンを表示」 | `alwaystrayiconvisiblebutton.caption` の対応は Materia と CROW だけで、SSP は入っていない。SSP ではメニューの項目でなく本体設定の項目である | ukadoc SHIORI Resource・SSP のヘルプ「設定：一般」 |
| モード | パッシブモードは「最小化できない。」、台本からは可能。インダクションモードは「最小化可能。」 | ukadoc PassiveMode・InductionMode |
| ほかのゴーストからの呼び出し | 相手が最小化中なら `minimized` で失敗する | ukadoc `OnRaiseOtherFailure`・`OnNotifyOtherFailure` |

## Boundary Context
- **In scope**:
  - ゴーストごとのアイコン化と、元に戻すこと。
  - 入口: メニューの項目「アイコン化」・アイコン化のタグ・アイコンのクリック。
  - `OnWindowStateMinimize`・`OnWindowStateRestore` の送出と、`Status` の `minimizing`。
  - アイコン化の間のアイコンの絵（`icon.minimize`）と文言。
  - メニューの項目名（`hidebutton.caption`）。
  - `\![raiseother]`・`\![notifyother]` の相手がアイコン化しているときの失敗の理由 `minimized`。
  - 簡易ユーザー切り替えに合わせたアイコン化（理由 `system`）と、戻ったときの自動の戻し。
  - 説明書・互換の記録・網羅台帳・決定論テスト・実機の確かめ。
- **Out of scope**:
  - アイコンを出すこと・残すこと・右クリックのメニューの開き方（着地済みの `tasktray-icon`）。
  - 台本でアイコンの絵と文言を差し替えること（`tasktray-ghost-icon`）、アイコンの絵を動かす仕組み（`tasktray-icon-animation`）、通知（`tasktray-balloon`）。
  - 全画面のアプリに合わせた自動の最小化と `OnFullScreenAppMinimize`・`OnFullScreenAppRestore`。
  - `OnSessionDisconnect`・`OnSessionReconnect` と、利用者の切り替えを OS から受け取ること（`os-state-events`）。Sakura API からの最小化（理由 `sakuraapi`）。
  - メニューの「常にトレイアイコンを表示」と、アイコンを出さない設定。
  - 「最小化時に喋らない」の設定、アイコン化のキーボードショートカットとホットキー。
  - 全部のゴーストをまとめてアイコン化する操作。
  - `ValueNotify` ヘッダ。
- **Adjacent expectations**:
  - `tasktray-icon`（着地済み）は、左クリックで見えている窓を手前へ出し、ダブルクリックで窓を戻す働きをこの spec に残した。この spec は、アイコン化していないゴーストの左クリックを変えない。
  - `stay-on-top-directives`（着地済み）は、`\![set,windowstate,…]` の受け手と「常に手前」の状態を持つ。この spec は同じタグの第 2 引数に `minimize` を足し、「常に手前」の働きを変えない。
  - `popup-menu-redesign`（着地済み）は、メニューの並び・行の高さ・余白・アイコンの画風を決めた。この spec はそれに従う。
  - `resident-ghost-rotation`（着地済み）は、交代モードで窓を隠す。どちらかの理由で隠れていれば窓は出ない。
  - `tasktray-ghost-icon`（要件・設計・タスクは承認済み、実装は前）が先に着地する。アイコン化の間も差し替えが優先することは、その spec が決めた。作るのはこの spec である。
  - `tasktray-balloon`（承認済み、実装は前）は、窓が見えない間も通知を出し、通知を押しても窓を出さない。この spec はこの決まりを変えない。
  - `surface-restore-event`（承認済み、実装は前）はパッシブモードを作る。利用者のアイコン化はパッシブモードの間だけ断る。後に着地した側がつなぐ。
  - `tasktray-icon-animation` は、アイコンの絵を動かす仕組みを作る。descript の `icon.minimize.interval` は**後に着地する側**が結ぶ。この spec が後ならこの spec が、先なら `tasktray-icon-animation` が結ぶ。
  - `check-script-arg-checks` は、`check_script` が誤りとして返す第 2 引数から `minimize` を外す。
  - `os-state-events`（承認済み、実装は前）は、利用者の切り替えの OS の知らせを受け取り、強制の最小化をこの spec の持ち物としている。この spec は向こうの設計を変えず、向こうが受け取った知らせに要件 13 をつなぐ。つなぐのは後に着地した側である。

## Requirements

### Requirement 1: アイコン化で画面から消える
**Objective:** As a 利用者, I want ゴーストを終わらせずに画面から片付けられること, so that 作業の邪魔になるときだけ隠し、起動し直さずに戻せる

#### Acceptance Criteria
1. When ゴーストがアイコン化したとき, the areka shall そのゴーストの窓を全部同時に消し、アイコンを残す。
2. When あるゴーストがアイコン化したとき, the areka shall ほかのゴーストの窓・話・アイコンを変えない。
3. While ゴーストがアイコン化している間, the areka shall 新しく出すことになった窓（次の台詞のバルーン・`\p[n]` で増えたキャラクター・シェルの切り替えで作り直した窓）を、一瞬も画面に出さない。
4. While ゴーストがアイコン化している間, when 台本の `\v`・`\![set,windowstate,stayontop]`・`\![set,windowstate,!stayontop]`・重なりの順の指定、または「話すときに手前に出る」の働きが起きたとき, the areka shall 窓を出さず、覚える状態だけを、アイコン化していないときと同じに変える。
5. When ゴーストがアイコン化したとき, the areka shall そのゴーストのキャラクターとバルーンに出ているツールチップを消す。
6. When ゴーストがアイコン化したとき, the areka shall 消えた窓にキーボードの入力を渡し続けない（アイコン化の後の Alt+F4 で、見えないゴーストが終わらない）。
7. While ゴーストがアイコン化している間, the areka shall そのゴーストの姿をタスクバーのボタンの縮小表示に出さない。縮小表示の相手がそのゴーストのときは、交代モードで隠れているときと同じに空の絵にする。
8. While 利用者がどれかのゴーストのメニューを開いているか、そのゴーストの窓をドラッグしている間, when 台本がアイコン化のタグに達したとき, the areka shall 台本を止めず、その操作が済んでからアイコン化する。
9. When 窓が消えたことを理由に、マウスが窓の外へ出た・バルーンが閉じたと見なせるとき, the areka shall それを知らせるイベント（`OnMouseLeave`・`OnBalloonClose`・`OnBalloonTimeout` など）を送らない。

### Requirement 2: 元に戻す
**Objective:** As a 利用者, I want アイコンのクリック 1 回でゴーストが元の姿に戻ること, so that 隠す前と同じ場所で続きから使える

#### Acceptance Criteria
1. While ゴーストがアイコン化している間, when 利用者がそのアイコンをクリックしたとき, the areka shall アイコン化を終え、そのゴーストの窓を出す。
2. When 利用者がアイコン化しているゴーストのアイコンをダブルクリックしたとき, the areka shall 1 回のクリックと同じ結果にし、`OnWindowStateRestore` を 1 回だけ送る。
3. When 窓を戻すとき, the areka shall アイコン化の前に見えていたキャラクターを同じ位置に出す。アイコン化の間に、台本が動かした・シェルや表示倍率が替わった・モニタの構成や拡大率が替わったときは、アイコン化していなければ居た位置に出す。
4. When 窓を戻すとき, the areka shall そのゴーストの窓どうしの前後の順と「常に手前」の状態を、アイコン化の前の順と状態に、アイコン化の間の台本の指定を当てたものにする。
5. When 窓を戻すとき, the areka shall そのゴーストの窓を、アイコン化していないときの左クリックと同じ出方で、ほかのアプリの普通の窓の手前へ出す。
6. When 窓を戻すとき, the areka shall 最初に見えるフレームから、その時点の表情・着せ替え・大きさの絵を出し、アイコン化の前の絵や空の窓を見せない。
7. When 窓を戻すとき, the areka shall その時点で開いているはずのバルーンだけを出す。アイコン化の間に時間切れか台本で閉じたバルーンは出さない。
8. While ゴーストがアイコン化していない間, when 利用者がそのアイコンをクリックしたとき, the areka shall 今の左クリックと同じ働きをし、`OnWindowStateRestore` を送らない。アイコン化を待っている頼み（1.8・4.8・8.3）が在れば捨て、後から窓を消さない。
9. When 利用者がアイコン化しているゴーストのアイコンを右クリックしたとき, the areka shall アイコン化していないときと同じにメニューを開き、選んだ項目を働かせる。項目を選んだだけでは窓を戻さない（要件 3.3・9.1・9.10 のときを除く）。

### Requirement 3: メニューの「アイコン化」
**Objective:** As a 利用者, I want 右クリックメニューから片付けと戻しを選べること, so that 台本を書かなくても、マウスでもキーボードでも操作できる

#### Acceptance Criteria
1. The areka shall 右クリックメニューの「情報」の次に、項目「アイコン化」を 1 つ出す。
2. When アイコン化していないゴーストのメニューで「アイコン化」が選ばれたとき, the areka shall そのゴーストを、理由を `user` としてアイコン化する。
3. While ゴーストがアイコン化している間, the areka shall アイコンから開いたメニューの「アイコン化」に印を付け、選ばれたら要件 2 と同じに元へ戻す。
4. When ゴーストが `hidebutton.caption` に空でない文字列を返したとき, the areka shall その文字列を、ほかの項目名と同じ決まりで項目名に使う。返さなければ「アイコン化」とする。
5. The areka shall 「アイコン化」の行の高さ・余白・アイコンの画風を、メニューのほかの項目と同じにし、この項目だけの寸法を作らない。
6. Where Windows の標準の見た目のメニューが出るとき, the areka shall 同じ位置に同じ項目名・同じ印・同じ選べる選べないの状態で「アイコン化」を出す。
7. Where パッシブモードが在るとき, while ゴーストがパッシブモードの間, the areka shall アイコン化していないゴーストの「アイコン化」を選べない状態で出し、メニューを開いた後にモードへ入ったときも、選んだ時点のモードで断って記録する。インダクションモードだけの間は断らない。
8. Where パッシブモードが在るとき, while パッシブモードのゴーストがアイコン化している間, the areka shall 利用者が元に戻す操作を断らない。

### Requirement 4: 台本からのアイコン化
**Objective:** As a ゴーストの作者, I want 台本のタグでゴーストを片付けられること, so that 「隠れていて」と頼まれた場面などを SSP と同じ書き方で作れる

#### Acceptance Criteria
1. When 台本の再生がアイコン化のタグに達したとき, the areka shall その台本を喋るゴーストを、理由を `script` としてアイコン化する。タグの前の文字と待ち時間は、先に再生し終える。
2. When アイコン化のタグの後ろに台本が続いているとき, the areka shall 止めずに、窓が消えたまま続きを再生する。
3. While ゴーストがすでにアイコン化している間, when アイコン化のタグに達したとき, the areka shall 何も変えず、`OnWindowStateMinimize` を送らず、最初の理由を保つ。
4. When MCP の道具やほかの入口から届いた台本がアイコン化のタグを含むとき, the areka shall ゴースト自身の台本と同じに扱う。
5. When どのスコープの中にアイコン化のタグが書かれていても, the areka shall そのゴーストの窓を全部隠す。
6. The areka shall 第 2 引数を、小文字の `minimize` と完全に同じ綴りのときだけアイコン化のタグとして受ける。第 3 引数から後ろは使わずに記録する。
7. Where パッシブモードが在るとき, while パッシブモードの間, when 台本がアイコン化のタグに達したとき, the areka shall 断らずにアイコン化する。
8. When 起動の挨拶の台本がアイコン化のタグを含むとき, the areka shall そこまでの台詞を見せ、SHIORI がイベントを受け取れるようになってから 4.1 と同じにアイコン化し、`OnWindowStateMinimize` を落とさない。
9. The areka shall MCP の `check_script` で、アイコン化のタグを今と同じく担当の在るタグとして扱う。`check-script-arg-checks` が先に着地しているときは、未対応の第 2 引数の一覧から `minimize` を外す。

### Requirement 5: アイコン化の間の話と時計
**Objective:** As a ゴーストの作者と利用者, I want アイコン化の間もゴーストの時間が正しく進むこと, so that 戻したときに、時刻や話の進み具合が食い違わない

#### Acceptance Criteria
1. When ゴーストがアイコン化したとき, the areka shall 再生中の台本を中断せず、一時停止もせず、窓が見えているときと同じ速さで最後まで再生する。
2. While ゴーストがアイコン化している間, the areka shall `OnSecondChange` を今と同じ間隔で送る。再生中の台本が無くても、NOTIFY・Reference3＝0 で送り、返事の台本を再生しない。GET か NOTIFY かを「今、話せるか」で決めているほかの時刻のイベントも、同じ判断にする。
3. While ゴーストがアイコン化している間, when SHIORI・MCP・ほかのゴーストから新しい台本が届いたとき, the areka shall 今の決まりのまま窓を出さずに再生し、台本が届いたことを理由に元へ戻さない。
4. While ゴーストがアイコン化している間, the areka shall 音声・`\![raise,…]` などの窓を使わないタグを、窓が見えているときと同じに働かせる。
5. While ゴーストがアイコン化している間, the areka shall バルーンと選択肢の時間切れを今と同じに数え、時間切れのイベントも今と同じに送る。
6. When 選択肢が出たままアイコン化し、時間切れの前に元へ戻したとき, the areka shall 選択肢を、押せる状態で出す。
7. When ゴーストを元に戻すとき, the areka shall キャラクターのアニメーションを、アイコン化の間も時間が進んでいたものとして今の時刻の絵から続け、止まっていた分を早回しで見せない。

### Requirement 6: SHIORI へ伝えること
**Objective:** As a ゴーストの作者, I want 片付けられたことと戻されたことが SHIORI に届くこと, so that 雑談を控えたり、戻ったときに挨拶したりできる

#### Acceptance Criteria
1. When アイコン化を始めるとき, the areka shall `OnWindowStateMinimize` を NOTIFY で送る指示を 1 回出してから、返事を待たずに窓を消し、返された台本を再生しない。
2. When 元に戻って窓を出したとき, the areka shall `OnWindowStateRestore` を GET で 1 回送り、返された台本を、ほかのイベントの返事と同じ決まりで再生する。終了・切り替え・SHIORI の読み直しの途中で SHIORI がイベントを受け取れないときは、窓は待たせずに出し、イベントは送れるようになってから送る。その前にゴーストが終わるか替わったら送らない。
3. The areka shall `OnWindowStateMinimize` の Reference0 に、利用者の操作なら `user`、台本のタグなら `script`、利用者の切り替えなら `system` を入れ、`OnWindowStateRestore` の Reference0 には、そのアイコン化を始めたときの理由を入れる。
4. While ゴーストがアイコン化している間, the areka shall そのゴーストの SHIORI への要求の `Status` に `minimizing` を、正典の一覧の順で載せる。
5. The areka shall `OnWindowStateMinimize` と `OnWindowStateRestore` の要求には `minimizing` を載せない。
6. When アイコン化しているゴーストについて MCP の `get_status` が呼ばれたとき, the areka shall `minimizing` を返す。
7. While 受け手のゴーストがアイコン化している間, when ほかのゴーストの `\![raiseother]` か `\![notifyother]` が届いたとき, the areka shall 受け手の SHIORI へ送らず、送り手への `OnRaiseOtherFailure`・`OnNotifyOtherFailure` で、その受け手の理由を `minimized` とする。`timecritical`・`passivemode`・`inductionmode` にも当たるときは、そちらを先に採る。
8. When 交代モードの表示の切り替えで窓が隠れたか出たとき, the areka shall `OnWindowStateMinimize` も `OnWindowStateRestore` も送らず、`minimizing` も変えない。

### Requirement 7: アイコン化の間のアイコン
**Objective:** As a 利用者とゴーストの作者, I want アイコンを見ればゴーストが片付けられていると分かること, so that 終わったのか隠れているのかを迷わない

#### Acceptance Criteria
1. When ゴーストがアイコン化したとき, the areka shall アイコンの絵を descript の `icon.minimize` のファイルの絵に替える。
2. If `icon.minimize` が書かれていないか、そのファイルが使えないとき（見つからないときと、絵として読めないときの両方）, the areka shall `icon` の絵を、それも使えなければ標準のアイコンを出す。使えない理由（ゴースト・ファイル・理由）は警告として記録する。
3. The areka shall `icon.minimize` のファイルの探し方・受け付ける種類・ゴーストのフォルダの外を断る決まり・寸法と余白を、`icon` と同じにする。
4. While ゴーストがアイコン化している間, the areka shall アイコンの既定の文言を「areka[Minimize]/[ゴーストの名前]」にし、長さと制御文字の決まりは今の文言と同じにする。
5. While 台本が絵か文言を差し替えている間, the areka shall アイコン化していても差し替えた側を出し続け、差し替えていない側だけを 7.1〜7.4 に従わせる。
6. While ゴーストがアイコン化している間, when 差し替えが取り消されたとき, the areka shall 絵を 7.1・7.2 の絵に、`--reset` なら文言も 7.4 の文言にする。
7. When 元に戻ったとき, the areka shall 絵と文言を、アイコン化していないときのものに戻す。差し替えは保つ。
8. Where アイコンの絵を動かす働き（`tasktray-icon-animation`）が在るとき, when `icon.minimize` が動く画像のとき, the areka shall `icon.minimize.interval` の決まりで、`icon` と同じに動かす。その働きが無い間は、1 コマ目を動かさずに出し、`icon.minimize.interval` が書かれていたことを記録する。
9. While ゴーストがアイコン化している間, when エクスプローラーが立ち上げ直されたか、拡大率が変わったか、descript が読み直されたとき, the areka shall アイコン化の間の絵と文言でアイコンを出し直し、アイコン化を続ける。

### Requirement 8: 戻せなくならないこと
**Objective:** As a 利用者, I want 隠したゴーストを必ず呼び戻せること, so that 見えないゴーストが動き続け、終わらせることも戻すこともできない状態にならない

#### Acceptance Criteria
1. While ゴーストのアイコンが通知領域に出ていない間（Windows App Runtime が無い・土台が止まった・そのゴーストのアイコンだけ登録を断られている）, the areka shall メニューの「アイコン化」を選べない状態で出す。「登録を断られている」とは、時計の試し直しが 5 回続けて外れた（約 10 秒）ことをいい、8.4 も同じとする。回数は実機で確かめる。
2. If 8.1 の間に台本がアイコン化のタグに達したとき, the areka shall アイコン化せず、イベントも送らず、理由を含む警告を記録し、台本の続きを再生する。
3. While アイコンの土台がまだ起動中の間, when 台本がアイコン化のタグに達したとき, the areka shall 台本を止めずにアイコン化を預かり、アイコンが出たらアイコン化し、使えないと決まったら 8.2 と同じにする。
4. If 理由が `user` か `script` のアイコン化の間に、アイコンが使えなくなったとき（エクスプローラーの立ち上げ直しで一時的に消えたときと、断られた登録を試し直している途中を除く）, the areka shall そのゴーストを自動で元に戻し、`OnWindowStateRestore` を送り、理由を記録する。画面が切り離されている間（要件 13）は戻さず、利用者が戻った後に戻す。
5. While ゴーストがアイコン化している間, the areka shall タスクバーの areka のボタンの「ウィンドウを閉じる」を、今と同じに働かせる。

### Requirement 9: 切り替え・終了・複数のゴースト
**Objective:** As a ゴーストを切り替えて使う利用者, I want アイコン化の間に切り替えや終了をしても、どのゴーストが見えるはずかが決まっていること, so that 選んだゴーストが出てこないまま待つことが無い

#### Acceptance Criteria
1. When アイコン化しているゴーストが別のゴーストに切り替わったか、ゴーストが読み直されたか、異常で止まって代わりが起きたとき, the areka shall 新しく起きたゴーストの窓を見える状態で出し、`OnWindowStateRestore` を送らない。
2. When アイコン化している間に、シェルかバルーンの切り替えか読み直し・SHIORI だけの読み直し・descript の読み直しが済んだとき, the areka shall アイコン化を続ける。
3. When アイコン化しているゴーストが終わるか切り替わるとき, the areka shall `OnClose`・`OnGhostChanging` などを今と同じに送り、別れの台詞を窓を出さずに再生し、終わったら今と同じに閉じるか切り替える。
4. While ゴーストの切り替え・ゴーストの読み直し・終了の途中の間, when アイコン化が選ばれたか、台本がアイコン化のタグに達したとき, the areka shall アイコン化せず、理由を記録する。
5. When アイコン化しているゴーストから「他のゴーストを呼ぶ」が選ばれたとき, the areka shall 呼ばれたゴーストを見える状態で起こし、呼んだゴーストはアイコン化を続ける。
6. When areka が起動したとき, the areka shall 前の回にアイコン化していたゴーストも、見える状態で起こす。
7. While 交代モードの間, the areka shall アイコン化をゴーストごとの別の状態として保ち、「表示中で、かつアイコン化していない」ゴーストの窓だけを出す。交代モードの順番と占有の決まりは変えない。
8. While 交代モードで隠れているゴーストがアイコン化している間, when そのアイコンがクリックされたとき, the areka shall アイコン化だけを終えて `OnWindowStateRestore` を送り、表示中のゴーストを替えない。
9. When アイコン化している間に areka が終わったとき, the areka shall 記憶している窓の位置を、アイコン化のために書き換えない。
10. While 交代モードの間, when ゴーストの切り替えか「他のゴーストを呼ぶ」の相手がアイコン化しているとき, the areka shall 相手を元に戻して `OnWindowStateRestore` を送り、表示中にする。

### Requirement 10: 今の動きを変えないこと
**Objective:** As a アイコン化を使わない利用者, I want 今までと同じに動くこと, so that この機能のために、ほかの使い方が変わらない

#### Acceptance Criteria
1. While どのゴーストもアイコン化していない間, the areka shall 窓・アイコン・イベント・`Status` を、メニューの項目が 1 つ増えることを除いて、この spec の前と同じに保つ。
2. The areka shall 交代モードで窓を隠す・出す動きを、どのゴーストもアイコン化していないときは変えない。
3. The areka shall `\![set,windowstate,…]` の第 2 引数が `stayontop`・`!stayontop`・`minimize` のどれでもないときの扱い（状態を変えずに警告を記録する）を変えない。
4. The areka shall 設定の窓・説明書の窓を、アイコン化で消さない。
5. The areka shall アイコン化したこと・戻したこと・断ったことを、メッセージボックスで利用者に知らせない。

### Requirement 11: 記録と検証
**Objective:** As a areka の開発者とゴーストの作者, I want 隠れた理由と戻った理由が記録とテストで確かめられること, so that ゴーストが見えない原因をすぐに見分けられる

#### Acceptance Criteria
1. When ゴーストがアイコン化したか元に戻ったとき, the areka shall ゴーストの名前と理由、戻したきっかけ（クリック・メニュー・アイコンが使えなくなった・利用者の切り替えから戻った・交代モードの名指し）を記録する。
2. When アイコン化を断ったか、預かったか、すでにアイコン化していたので何もしなかったとき, the areka shall ゴーストの名前と理由を記録する。
3. The areka shall 次のそれぞれを、本物の通知領域に頼らない決定論テストで確かめる: 3 つの入口・イベントの順と回数と Reference0・`Status`・2 体のうち片方だけが消えること・隠れている間に作った窓が出ないこと・絵と文言と差し替えの優先・要件 8・要件 9・要件 13 の各場面・交代モードとの組み合わせ。
4. The areka shall 時間に関わる要件 5 を、実際の時間を待たないテストで確かめる。
5. The areka shall 2 つのイベントの `Status` に `minimizing` が載るかと、`OnWindowStateMinimize` が GET か NOTIFY かを、実装の最初に SSP の実物で測り、違ったときは 6.1・6.4・6.5 を直す。
6. The areka shall 次のそれぞれを、画面のロックを外した Windows 11 の実機で確かめ、結果を残す: 検体 `emily4` で `icon.minimize` の絵に替わり、復帰の台詞が出ること・位置と前後の順と「常に手前」が戻ること・戻した最初のフレームに古い絵や空の窓が無いこと・アイコン化の間に拡大率の違うモニタへ構成が替わった後の戻り・エクスプローラーの立ち上げ直しの後の戻り・キーボードだけでのアイコン化と戻し。
7. The areka shall 今ある決定論テストを、「最小化は無い」と確かめているものを除いて、意図を変えずに全部通す。

### Requirement 12: 説明書・互換の記録・網羅台帳
**Objective:** As a 利用者と開発者, I want アイコン化の使い方と areka の決めが文書に載っていること, so that 消えたゴーストの戻し方が分かり、正典に無い決めの根拠を後から追える

#### Acceptance Criteria
1. The 利用者向けの説明書（`dist/README.txt`・`book/`） shall アイコン化のしかた・アイコンのクリックで戻ること・アイコンが「^」の中に入っていることがあること・アイコンの出ないパソコンでは使えないことを載せる。
2. The 互換の記録（`doc/compat-architecture.md`） shall 「決めたこと」のうち正典と違うものと正典に無いもの（`OnWindowStateMinimize` の返事の台詞を見せないこと・1 回のクリックで戻すこと・アイコンが無いと断ること・`OnWindowStateRestore` を送れるまで待つことがあること・順番待ちの台本が復帰の台詞に替わること・`OnSessionReconnect` の後に `OnWindowStateRestore` を送ることなど）を理由とともに載せ、「アイコンの左クリックとダブルクリック」と「窓を見せていないゴーストのアイコン」の行を新しい働きに合わせる。
3. The 網羅台帳 shall `\![set,windowstate,minimize]`・`OnWindowStateMinimize`・`OnWindowStateRestore`・`icon.minimize`・`hidebutton.caption` と、`Status`・`OnSecondChange`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure` の該当する記述を、実物の動きに合わせる。
4. The 網羅台帳 shall `alwaystrayiconvisiblebutton.caption` の行に、対応しないことと、その理由（areka はアイコンをいつも出すこと・正典の対応が Materia と CROW だけであること）を書く。

### Requirement 13: 利用者を切り替えたときの最小化
**Objective:** As a ゴーストの作者, I want Windows の利用者の切り替えで最小化と復帰のイベントが届くこと, so that SSP 向けの辞書が、席を外したことと戻ったことを同じに扱える

#### Acceptance Criteria
1. Where 利用者の切り替えの知らせ（`os-state-events`）が在るとき, when areka の動いている画面が切り離されたとき, the areka shall アイコン化していないゴーストを全部、理由を `system` としてアイコン化する。
2. When 切り離された画面に利用者が戻ったとき, the areka shall 理由が `system` のゴーストだけを自動で元に戻し、`OnWindowStateRestore` を送る。
3. While 画面が切り離されている間, the areka shall 先に `user` か `script` でアイコン化していたゴーストを変えず、イベントも送らない。戻ったときも自動では戻さない。アイコンが使えなくなっても同じとし、8.4 の自動の戻しは利用者が戻った後に行う。
4. The areka shall 要件 13.1 のアイコン化を、アイコンが出ていないことやパッシブモードを理由に断らない。
5. While 画面が切り離されている間, when 新しく起きたゴーストが在るとき, the areka shall そのゴーストをアイコン化せず、戻ったときも `OnWindowStateRestore` を送らない。
6. While 利用者の切り替えの知らせが無い間, the areka shall 要件 13 のほかの働きを、今と同じに保つ。

## 決めたこと
2026-12-30 の要件の話し合いで、全部を承認した。番号は `research.md` の Q1〜Q14 と同じである。

| # | 決めること | 決めた答え | 理由 | 採らなかった案 | 要件 |
| --- | --- | --- | --- | --- | --- |
| Q1 | アイコン化の間、話と時計を止めるか | 時計は止めない。`OnSecondChange` を NOTIFY・Reference3＝0 で送り、自分からは話させない。流れている台本と、外から届いた台本は止めない。止めて再開する仕組みは作らない | **brief（2026-12-23）の推し「話も時計も止めない」から変えた。** 正典の `OnSecondChange` は「トーク再生不能な時は、Reference3が0になった上でNOTIFYでイベント通知される」と書き、華和梨の文書と検体の作りも、最小化の間を話せない時と扱う。brief の案では、Reference3 だけを見る里々の検体が見えないまま話し続け、claudia の砂時計の知らせは誰にも見えずに消える。`Status` の `minimizing` と Reference3＝1 が 1 つの要求の中で食い違う。brief が避けたかった「止めて再開する時刻の決まり」は、この答えでも要らない | 何も変えない／台本も止めて戻したときに再開する | 5.1〜5.3・5.5 |
| Q2 | `OnWindowStateMinimize` の返事の台詞を見せるか | NOTIFY で送り、見せずにすぐ消す。互換の記録に載せる | 正典は話せるのを「SSPのみ設定で」とし、claudia の辞書も設定が有効なときだけと書く。選んだ瞬間に消える方が、片付けたい利用者の意図に合う | GET で送り、台詞が終わってから消す（「行ってまいります」が見える。片付くまで数秒かかり、待つ間の操作の決まりが要る）／理由が `user` のときだけ、台詞を見せてから消す | 6.1 |
| Q3 | 1 回のクリックで戻すか | 戻す。ダブルクリックでも同じ | brief の推し。着地済みの左クリック「手前に出す」と揃う | SSP のヘルプのとおりダブルクリックだけで戻す | 2.1 |
| Q4 | 戻したときの、ほかのアプリの窓との前後 | 普通の窓の手前へ出す | 後ろに戻ると、戻ったことが分からない。brief の「元の重なり順に戻る」は、ゴーストの窓どうしの順と「常に手前」のことと読んだ | ほかのアプリとの前後も、消す前の順に戻す | 2.5 |
| Q5 | 項目の位置と、アイコン化の間の見え方 | 「情報」の次。アイコン化の間は印を付け、選ぶと戻る | SSP の並び「情報・Language・アイコン化」に合う。印は「交代モード」と同じ形 | 「終了」のまとまりの先頭に置く／アイコン化の間は項目名を「元に戻す」に替える（ゴーストの決めた項目名と両立しない）／アイコン化の間は選べない | 3.1・3.3 |
| Q6 | `Status` の `minimizing` をこの spec で足すか。2 つのイベント自身に載せるか | 足す。2 つのイベントには載せない | 検体の YAYA の土台が見ている。復帰の要求に載せると、話せないと判断される恐れがある。SSP の実物は未確認なので、実装の最初のタスクで測る。違ったら 6.4・6.5 と、この行と、互換の記録を直す | 足さない／`OnWindowStateMinimize` には載せる。SSP の実物は確かめていない | 6.4・6.5 |
| Q7 | アイコン化の単位 | ゴーストごと | brief の推し。正典の「ゴーストを最小化します」と、ゴーストごとのアイコンに合う | 全部まとめて／ゴーストごとに加えて「すべてアイコン化」を足す | 1.2 |
| Q8 | 「常にトレイアイコンを表示」を作るか | 作らない。リソースも対応しないと書く | areka はアイコンをいつも出し、消すとアイコン化から戻せなくなる。SSP もこのリソースに対応していない | 設定の窓に項目を足す | 12.4 |
| Q9 | 簡易ユーザー切り替えのとき、理由 `system` でアイコン化するか | する。戻ったら自動で戻す | 正典が両方のイベントの発生を書いている。brief の範囲には無かったが、承認済みの `os-state-events` がこの spec の持ち物としていて、外すと持ち主が居なくなる | 作らない | 13 |
| Q10 | `\![raiseother]`・`\![notifyother]` の `minimized` をこの spec で作るか | 作る | brief は「多重ゴーストが前提」として外したが、着地済みの `other-ghost-talk` が「その状態を作る spec が載せる」と決めている | 範囲から外し、アイコン化している相手にも今までどおり送る | 6.7 |
| Q11 | アイコンが無いとき | アイコン化を断る。途中で無くなったら自動で戻す。そのゴーストのアイコンだけ登録を断られたときも含める。理由 `system` は自動で戻るので断らない | アイコンが唯一の戻し口なので、隠すと戻せない | 断らず、タスクバーの areka のボタンなど別の戻し口を作る | 8.1〜8.4 |
| Q12 | アイコン化の間の切り替えと終了 | 次のゴーストは見える状態で起きる。別れの台詞は、見えないまま最後まで再生する | 自分で選んだゴーストは見えるはず。「常に手前」と台本の差し替えも、同じ時点で消える。ネットワーク更新の読み直しでも出てくる | 次のゴーストもアイコン化のまま／読み直しだけアイコン化を続ける／別れの台詞を再生せずに閉じる／先に元へ戻して見せる | 9.1・9.3 |
| Q13 | アイコン化のまま終了した次の起動 | 見える状態で起こす | 起動したのに何も出ないと、失敗に見える | アイコン化のまま起こす（位置と同じに記憶する） | 9.6 |
| Q14 | 交代モードとの組み合わせ | 2 つの状態を別々に持つ。順番と占有は変えない | どちらの決まりも変えずに済む。アイコン化したゴーストに順番が回ると、その間は誰も見えない | アイコン化しているゴーストを順番から外す／交代モードでは表示中のゴーストを片付けると全員を隠す | 9.7・9.8・9.10 |

2026-12-30 の設計の話し合いで、次も決めた。

| # | 決めること | 決めた答え | 理由 | 要件 |
| --- | --- | --- | --- | --- |
| K1 | アイコンの登録を「断られている」とみなす境 | 時計の試し直しが 5 回続けて外れたとき | 試し直しに終わりが無い。短いと、エクスプローラーの立ち上げ直しの途中で勝手に戻る | 8.1・8.4 |
| K2 | SHIORI が受け取れない間に戻したとき | 窓はすぐ出し、イベントは送れるまで待つ | 利用者の操作にすぐ応え、イベントも落とさない | 6.2 |
| K3 | 画面が切り離されている間にアイコンが使えなくなったとき | 利用者が戻った後に戻す | 誰も見ていない間にイベントを送らない | 8.4・13.3 |
| K4 | 順番待ちの台本を持つゴーストを戻したとき | 復帰のイベントを送る。返った台本は、待っていた台本に替わる | `\![raiseother]` の先例と同じ | 9.8 |
| K5 | ほかのゴーストのメニューが開いている間の、台本のアイコン化 | 待つ | メニューの開閉の印がアプリに 1 つしか無く、害は少し待つことだけ | 1.8 |
| K6 | 利用者が戻ったときの順 | `OnSessionReconnect` → `OnWindowStateRestore`。両方が台本を返したら後の方が残る | `os-state-events` の設計を変えずにつなげる | 13.2 |
| K7 | アイコン化を待っている間のアイコンのクリック | 待っている頼みを捨てる | 捨てないと、手前に出した窓が後から消える | 2.8 |

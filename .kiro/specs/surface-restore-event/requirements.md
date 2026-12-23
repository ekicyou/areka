# Requirements Document

## Project Description (Input)

- **困っている人**:
  - 利用者。話し終えたゴーストが、最後の表情のまま次に話すまで立ち続ける。
  - ゴーストの作者。辞書に `OnSurfaceRestore` の返事（普段の表情に戻す台本）を書いても、一度も呼ばれない。記録も残らない。
- **今の状況**（2026-12-23・main `e501787` で確かめた）:
  - `crates/` に `OnSurfaceRestore` は無い。網羅台帳の行は `absent`・担当なし。
  - 時間切れでバルーンが隠れたこと、利用者がバルーンを閉じたことは、イベントを送る側へ届いている。
- **変えたいこと**:
  - 話し終えてバルーンが消え、15 秒たつと、`OnSurfaceRestore` が GET で 1 回だけ届き、返った台本がふつうの返事と同じに再生される。
  - 待つ間に次のトークが始まったら、前のトークの分は送られない。
  - 表情を戻すだけの台本を再生した後に、`OnSurfaceRestore` が繰り返し届かない。
- **足したこと**（2026-12-23 の開発者の決定）: パッシブモードとインダクションモードも、この spec で作る。正典は、この 2 つのモードの間 `OnSurfaceRestore` が来ないと定める。今の areka は `\![enter,passivemode]` を読み飛ばすので、作者が大事な場面で利用者の操作を止めようとしても、何も起きない。
- 詳細は同じフォルダの `brief.md`。

## Introduction

`OnSurfaceRestore` は、トークの後に 1 度だけ届くイベントである。areka はこれを送り、返った台本を再生する。どの表情へ戻すかはゴーストの台本が決める。

例: 検体「悪役令嬢クローディア」が怒った顔で話し終えると、30 秒後にバルーンが消え、その 15 秒後に `OnSurfaceRestore` が届く。辞書は `\0\s[0]\1\s[10]\e` を返し、2 人とも普段の表情に戻る。

パッシブモードは、台本が `\![enter,passivemode]` で始める、利用者の操作の一部を止める状態である。`\![leave,passivemode]` かゴーストの終了まで続く。インダクションモードは、そのうち時間切れ・最小化・終了を許す。

例: ゴーストが問題を出す前にパッシブモードへ入ると、利用者が答えを選ぶまで選択肢は消えず、ダブルクリックでも話は止まらず、メニューの「終了」と「ゴースト」は選べない。答えの後の台本が `\![leave,passivemode]` を再生すると、元に戻る。

### 正典と、ほかの資料から分かっていること

2026-12-23 に ukadoc と SSP のヘルプを引き直した。

| 項目 | 分かっていること | 出どころ |
| --- | --- | --- |
| 回数 | 「トーク後一定時間経過後に一度発生。」 | [OnSurfaceRestore](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnSurfaceRestore) |
| 時点 | 「SSPの場合は本体設定の喋りタイムアウトで設定された秒数+１５秒後に発生（つまりバルーンが閉じてから１５秒後）。」 | 同上 |
| 設定が 0 のとき | 「※喋りタイムアウト設定が０のときだけOnSurfaceRestoreが発生するまでバルーンが表示され続ける。」 | 同上 |
| Reference | Reference0「本体側の現在サーフェス。」・Reference1「相方側の現在サーフェス。」 | 同上 |
| 台本での指定 | 「0または負数でタイムアウトなし。」「そのスクリプト中のみ有効。」 | [\\![set,balloontimeout,時間]](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-set-balloontimeout) |
| 本体設定 | 喋りタイムアウトは「標準＝15秒」で、台本の指定とは別の設定である | [SSP のヘルプ「喋り/バルーン」](https://ukatech.shillest.net/ukadoc-ssp/config/talk/) |
| パッシブモード | 「OnSurfaceRestoreが来ない。」 | [PassiveMode](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-leave-passivemode.note) |
| 2 つのモードの寿命 | 「ゴースト終了まで有効。」 | [\\![enter,passivemode]](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-enter-passivemode)・[\\![enter,inductionmode]](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-enter-inductionmode) |
| 制限の相手 | 「ユーザの操作の制限で、さくらスクリプトで実行した場合は可能。」制限は 17 個で、要件 2.8・8〜10 と、Boundary Context の「止める相手が無いもの」の表に写した | PassiveMode |
| インダクションモード | パッシブモードから「タイムアウト発生。」「最小化可能。」「終了可能。」（とコミュニケートボックス）の制限を外したもの | [InductionMode](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-leave-inductionmode.note) |
| トークできるか | 「cantalk は常に false。(OnSecondChange および OnMinuteChange 自体は来る)」 | PassiveMode |
| ドラッグ | 「ただしパッシブモードでは抑制される。」 | [OnMouseDragStart](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMouseDragStart)・[OnMouseDragEnd](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnMouseDragEnd) |
| ほかのゴーストからのイベント | 失敗の理由は `passivemode`・`inductionmode` | [OnRaiseOtherFailure](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnRaiseOtherFailure)・[OnNotifyOtherFailure](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnNotifyOtherFailure) |
| 抜け出せないとき | メニューの「制限モード強制解除」は、2 つのモードを「強制的に終了します」。「適切なタイミングで解除されなければ、実質的な操作不能状態に陥る可能性がある」ためで、開発者用機能がオンのときだけ出る | [SSP のヘルプ「開発者向けヘルプ」](https://ukatech.shillest.net/ukadoc-ssp/dev/) |
| メニュー | 「情報」の項目はモードにかかわらず選べる。「ゴースト再読み込み」「本体更新をチェック」「アドレスバー」などは選べない | [SSP のヘルプ「情報メニュー」](https://ukatech.shillest.net/ukadoc-ssp/about/information/)・[「機能メニュー」](https://ukatech.shillest.net/ukadoc-ssp/functions/) |

正典は次の点に触れていない。バルーンを出さないトークの後・利用者がバルーンを閉じた後・台本で待ち時間を変えたトークの後・返事の台本を再生した後の扱い。仮の値は、次の資料をもとに置いた。どれも SSP を測った値ではない（クローディアの記録だけは SSP の実測）。

- **SSP の再生の記録**（`brief.md`）: クローディアの `OnSurfaceRestore` は 37 分で 15 回で、繰り返し送られてはいない。SSP がどう止めているかは分からない。
- **BTS 0000418**（`areka-P0-ssp-bts-salvage` の `bts-ledger.md`）: 毎秒アイコンを差し替える台本を返すと、`OnSurfaceRestore` が届かなくなる。文字の無い台本でも、待ちは取り消されると読める。
- **ninix-kagari**（SSP とは別のベースウェア・`lib/ninix/sakura.rb`）: 台本の後に本体か相方が既定のサーフェスでなければ、20〜30 秒の待ちを経て 1 回送る。パッシブモードでは送らない。
- **検体の辞書**: 「．さくら」は Reference0・1 の番号で、返す台詞を選ぶ（`TalkReturn` に番号を付けた項目を引く）。

2 つのモードについて、正典は OS の終了・Alt+F4・「すべて終了」・複数のモードが重なったとき・抜けた後の時間切れに触れていない。ほかの資料から分かったことは次のとおり。

- **ninix-kagari**（同じファイル）: タグの位置に来た時点で入る。パッシブモードの間、選択肢とバルーンは時間切れにならず、`OnSecondChange`・`OnMinuteChange` の返事の台本は再生しない。
- **検体の辞書**: クローディア・エミリ（emily4）・紺野ややめの 3 体が入れている「あやりりす」に、「パッシブモード」の設定がある。辞書を読むと、抜けるタグは次に組み立てた台本に付く。つまりモードはトークをまたいで続き、抜けるにはクリックなどのイベントに返事を返せる必要がある。3 体の台詞がこの設定を使うかは確かめていない。
- **BTS の台帳**（`bts-ledger.md`）: 2 つのモードに触れる行は無い。

### 用語

- **トーク**: areka が再生する 1 本の台本。SHIORI の返事のほか、外のツールから届いた台本も含む。文字の無い台本も、中身が空の返事（200 で台本が空）も 1 本と数える。台本の無い返事（204）は数えない。
- **バルーン**: キャラクターのバルーンの窓と、シェルの中に描かれたバルーン。
- **待ち**: `OnSurfaceRestore` を送るまでの 15 秒。
- **制限モード**: パッシブモードとインダクションモードの総称（SSP のヘルプと同じ呼び方）。
- **待ちの始まり**: トークが終わっていて、バルーンが 1 つも出ていない状態になった時点。待つ間にバルーンがまた出たら、最後に消えた時点から数え直す。

### 仮の答え（SSP で測って確かめる）

2026-12-23 の要件の議論で、M1〜M8 の仮の答えのまま進めると決まった。M9〜M17 は制限モードの分で、同じ日の議論で仮の答えのまま進めると決まった（議論の承認は、開発者が判断を任せた親セッションによる）。M12・M15・M16 は正典が書いていない点の読みなので、測った値が違えば、要件と設計を SSP に合わせて直す。値は、この文書を書いた環境（Linux）では測れず、**どれも確かめていない**。各要件では【仮 M1】のように印を付ける。

| 番号 | 測ること | 仮の答え | 根拠 |
| --- | --- | --- | --- |
| M1 | 台本で待ち時間を 3 秒にしたトークの後、いつ届くか | バルーンが消えた 15 秒後（話し終えてから 18 秒） | 正典の「つまりバルーンが閉じてから１５秒後」。「本体設定の秒数＋15 秒」と読むと、設定の秒数で数えることになる |
| M2 | バルーンを出さないトーク（表情だけの台本）の後に届くか | 届かない | `brief.md` の「表情を戻すだけの台本の後に繰り返さない」。表情だけを変える返事の後も戻らない弱みがある。「届く」と測れたら、2.2 を「トークが終わってから、喋りタイムアウトの時間＋15 秒で送る」へ変える |
| M3 | `OnSurfaceRestore` の返事が台詞を含むとき、その後にまた届くか | 届かない | 正典の「一度発生」。届くと、台詞を返す辞書が何もしなくても話し続ける。返事の台本が `\![raise]` で続けたトークの後に届くかも、合わせて測る |
| M4 | 利用者がバルーンを閉じた後に届くか | 閉じた 15 秒後に届く | 正典の「バルーンが閉じてから１５秒後」 |
| M5 | 台本で「タイムアウトなし」にしたトークの後に届くか。届くとき、バルーンは消えるか | バルーンが出ている間は届かない。利用者が閉じれば、その 15 秒後に届く | 台本の「タイムアウトしない」を守る。返事の台本を再生すると、前のバルーンが消えてしまう |
| M6 | 隠れているサーフェスと、相方の居ないゴーストの Reference | `-1` | `currentghost-property-others` の要件 3.5 と揃える |
| M7 | ドラッグの間・右クリックのメニューが開いている間に届くか | 届く | areka の毎秒の `OnSecondChange` は、どちらの間も送っている |
| M8 | `OnSecondChange` に毎秒 200 で空の台本を返すゴーストに届くか | 届かない | areka は空の返事も 1 本のトークとして再生する。BTS 0000418 では、台本を毎秒返すと届かない |
| M9 | 台本の途中に書いた `\![enter,passivemode]` は、いつ効くか | 再生がタグの位置に来た時点 | 正典の記述例の「ここから、最小化も終了も出来ない」と ninix-kagari。同じ記述例に「さくらスクリプトの再生後」ともあり、台本の終わりとも読める |
| M10 | インダクションモードの間、`OnSurfaceRestore`・`OnMouseDragStart`・`OnMouseDragEnd` が届くか | 届かない | InductionMode が外す制限に、どれも入っていない |
| M11 | パッシブモードを抜けた後、残っているバルーンと選択肢がいつ時間切れになるか | 抜けた時点から、そのトークの待ち時間を数え直す | areka の今の作りは、ドラッグの間に止めた計測を、ドラッグの後に数え直す |
| M12 | パッシブモードの間に、読み終えたバルーンをダブルクリックすると閉じるか | 閉じる | 止める台本が無い。`\![enter,nouserbreakmode]` でも、話し終えた後は閉じられる |
| M13 | 台本が待ち時間を指定したトークも、パッシブモードの間は時間切れにならないか。バルーンと選択肢の両方を見る | ならない | 正典の制限に例外の記述が無い |
| M14 | 2 つのモードに両方入ると、制限・`Status`・片方だけ抜けた後はどうなるか。`\t` の区間にも入っているとき、`OnRaiseOtherFailure` の理由はどれか | モードを別々に数え、パッシブモードの制限が勝つ。`Status` には両方載せる。理由は `timecritical`・`passivemode`・`inductionmode` の順で最初に当たったもの | 正典の `Status` は 2 つを別の語として並べる。理由の順は `OnRaiseOtherFailure` の記述の順 |
| M15 | パッシブモードの間、メニューのどの項目が選べないか。Alt+F4 と、別のゴーストから選んだ「全て終了」はどうなるか | 選べないのは要件 10.1 の項目。Alt+F4 は効かない。「全て終了」では、パッシブモードのゴーストだけが残り、ほかのゴーストには `OnCloseAll` でなく `OnClose` が届く | 正典の「ゴーストを切り替えられない」「終了できない」「ネットワーク更新できない」。「インストール…」は、無視されるファイルのドロップと同じ働きをする |
| M16 | パッシブモードの間、クリック・なでなで・ホイールのイベントが GET で届くか。ドラッグの途中で出入りしたとき、開始と終了のどちらが届くか。`OnOtherGhostClosed` のように、ベースウェアが自分から送るほかのイベントも届くか | GET で届く。ドラッグは、起きた時点のモードで決める。ほかのイベントも届く | 正典はドラッグだけを抑える。「あやりりす」は、返事ができないと抜けられない |
| M17 | `\![reload,shiori]` と `\![reload,ghost]` の後にモードが残るか | 残らない | 「ゴースト終了まで有効」。読み直した辞書は、入ったことを覚えていないことがある |

## Boundary Context

- **In scope**:
  - `OnSurfaceRestore` を送る時点・送らない場面・取り消し、Reference0 と Reference1、返った台本の再生。
  - 制限モードの出入り・寿命・`Status`・制限のうち areka に相手が在るもの・「制限モード強制解除」。
  - SSP での測り（M1〜M17）と、仮の答えの直し。
  - 決定論のテスト・クローディアでの実機の確かめ・網羅台帳の `OnSurfaceRestore` と制限モードの行・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - areka が自分で既定のサーフェスへ戻すこと。
  - `OnSurfaceChange`。きっかけが別で、使う検体も見ていない。
  - バルーンを隠す時点・喋りタイムアウトの既定値（30 秒）・`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の送り方。どれも、制限モードの外では変えない（制限モードの間は要件 9）。
  - 喋りタイムアウトの本体設定を作ること。areka にこの設定は無いので、正典の「設定が 0 のとき」の動きも入れない。
  - 正典の制限のうち、areka に止める相手が無いもの（下の表）。止める相手の機能は、この spec では作らない。
  - `\![enter,onlinemode]`・`\![enter,selectmode,…]`・`\![enter,collisionmode]` と、開発者用機能の本体設定。
  - 制限モードの間に、マウスのドラッグのほかのイベントを抑えること。窓のドラッグ・右クリックのメニューを開くこと・選択肢とアンカーを選ぶことは、どちらのモードでも今までどおり働く。
- **Adjacent expectations**:
  - `currentghost-property-others`: 今のサーフェスの番号は、向こうの `currentghost.scope(ID).surface.num` と同じ答えにする。幅か高さが 0 の描けないサーフェスだけは、今使える読み口と向こうの読み口で答えが違うので、設計で決める。
  - `key-press-event`・`shiori-capability-notify`: 送ってよいイベントの名前の一覧に、同じく名前を足す。同時に実装しない。
  - `tasktray-icon-animation`: 毎秒アイコンを差し替える台本で待ちが取り消される点は、台本を使わない動くアイコンとして向こうが解く。
  - 交代モード（`resident-ghost-rotation`・完了）: 隠れたゴーストの台本を待たせる決まりは変えない。表示を替える順番は、表示中のゴーストが制限モードの間だけ変える（10.8）。はじめは「制限モードでも止めない」と決めたが、取り消した。モードの間は雑談の返事が無いので、隠れたゴーストは自分の台本で画面へ戻れず、場面の途中で消えたままになるためである。どのゴーストも終わらせないので、正典の「オートチェンジ」には当てない。
  - `sakura-time-critical`: `\t` の区間と制限モードは別に数える。向こうの要件 5 の断り方・理由の返し方と同じ形にし、終了か切り替えを待つゴーストの理由は、どちらの spec でも今のままとする。
  - `minute-hour-events`: `OnMinuteChange` と `OnHourTimeSignal` を作る。向こうの「トークを再生できる」は、制限モードの間は「できない」になる（8.1・8.2）。後に着地した側がつなぐ。
  - `other-ghost-talk`（完了）: 要件 3.10 が、理由 `passivemode`・`inductionmode` を「その状態を作る spec」へ任せている。この spec がそれに当たる。

正典の制限のうち、areka に止める相手が無いもの（2026-12-23 に `crates/` で確かめた）:

| 正典の制限 | areka の今 | 足す spec |
| --- | --- | --- |
| 最小化できない（パッシブモードだけ） | 最小化が無い | `tasktray-minimize`。先に着地した側は、相手が無い前提で作る。後に着地した側が、利用者の最小化をパッシブモードの間だけ止める |
| nar のダブルクリックのインストールは、ゴーストにイベントが来ない | 起動中の areka へ書庫を渡す口が無い。2 つ目の areka が入れ、起動中のゴーストへイベントは届かない（正典と同じ結果） | `double-boot-guard`（設計済み）。引き渡された書庫は入れ、制限モードのゴーストへインストールのイベントを送らない。後に着地した側がつなぐ |
| メールチェック・ヘッドラインセンス・オートチェンジ・アンインストールをしない | どれも無い | 無い。止める相手が無いだけなので、申し送らない |
| コミュニケートボックスは閉じられ、また開かない | 入力の箱が無い | 当てはまらない。正典が Materia だけの制限とする |

## Requirements

### Requirement 1: トークの後に `OnSurfaceRestore` を 1 回送る

**Objective:** As a 利用者, I want 話し終えてしばらくたったゴーストが普段の表情に戻ること, so that 怒った顔や泣き顔のまま立ち続けない

#### Acceptance Criteria

1. When 待ちの始まりから 15 秒たった, the areka shall `OnSurfaceRestore` を GET で 1 回送る。遅れは 1 秒までとする。毎秒の合図の揺れを吸うため、最大 0.1 秒は早く送ってよい
2. When バルーンが時間切れで消えた, the areka shall 消えた時点を待ちの始まりとする。台本が待ち時間を変えたトークでも同じとする【仮 M1】
3. When 利用者がバルーンを閉じた, the areka shall 閉じた時点を待ちの始まりとする。話の途中で止めたときも、読み終えて閉じたときも同じとする【仮 M4】
4. When トークが出したバルーンが、トークの終わる前に台本の指示で消えていた, the areka shall トークが終わった時点を待ちの始まりとする
5. While トークが終わった後もバルーンが 1 つでも出ている, the areka shall 待ちを始めない（例: カーソルがバルーンの上に在る・台本が「タイムアウトなし」を指定した）【仮 M5】
6. The areka shall 1 本のトークについて `OnSurfaceRestore` を 2 回以上送らない
7. The areka shall 起動の挨拶と、外のツールから届いた台本も、1.1〜1.6 のトークとして扱う

### Requirement 2: 送らない場面と取り消し

**Objective:** As a ゴーストの作者, I want 話の途中や表情を戻した後に `OnSurfaceRestore` が届かないこと, so that 次の台詞が途切れず、同じ返事が繰り返されない

#### Acceptance Criteria

1. When 待つ間に次のトークが始まった, the areka shall 前のトークの待ちを取り消す。次のトークがバルーンを出さない場合も、中身が空の返事の場合も同じとする【仮 M8】
2. If トークがバルーンを 1 度も出さず、そのまま終わった, then the areka shall そのトークについて `OnSurfaceRestore` を送らない【仮 M2】。`\e` だけの台本のように画面に触れないトークの後に、前のトークのバルーンが消えたときも同じとする
3. If トークが `OnSurfaceRestore` の返事である, then the areka shall そのトークについて `OnSurfaceRestore` を送らない。台詞を含む返事でも同じとする【仮 M3】。返事の台本が `\![raise]` で続けた別のトークと、台本や外のツールが名指しで起こした `OnSurfaceRestore` の返事は、ふつうのトークとして扱う
4. When ゴーストの終了・切り替え・読み直しが始まった, the areka shall 待ちを取り消す。今の台詞の終わりを待つ終了と切り替えでも、`OnSurfaceRestore` を送らない。シェルやバルーンだけの切り替えでは待ちを続け、Reference には送る時点の番号を入れる。送り出しの台詞の途中で利用者がバルーンを閉じて切り替えが中止されたら、その台詞はふつうのトークとして扱う
5. While 利用者がドラッグしているか、右クリックのメニューを開いている, the areka shall 待ちを延ばさず、15 秒たったら送る【仮 M7】
6. While 交代モードでゴーストの窓が隠れている, the areka shall そのゴーストへ `OnSurfaceRestore` を送らない
7. When 交代モードで隠れていたゴーストの窓が、次のトークを始めずにまた出て、待ちの始まりから 15 秒たっている, the areka shall `OnSurfaceRestore` を 1 回送る。表示の切り替えで畳まれたバルーンは、畳まれた時点で消えたものとする
8. While 制限モードの間, when 待ちの始まりから 15 秒たった, the areka shall `OnSurfaceRestore` を送らずに待ちを終え、モードを抜けた後にも送り直さない（インダクションモードの分は【仮 M10】）。待ちの途中でモードを抜けたら、残りを待って送る

### Requirement 3: Reference の並び

**Objective:** As a ゴーストの作者, I want 今のサーフェスの番号が正典の並びで届くこと, so that どの表情から戻るかで返事を選べる

#### Acceptance Criteria

1. The areka shall Reference0 に本体側（スコープ 0）、Reference1 に相方側（スコープ 1）の、送る時点で出ているサーフェスの番号を 10 進の数で入れる
2. When サーフェスが別名で選ばれている, the areka shall 別名でなく、実際に出ているサーフェスの番号を入れる
3. If そのスコープのサーフェスが隠れている・まだ出ていない・スコープが無い, then the areka shall `-1` を入れる【仮 M6】

### Requirement 4: 返事の扱いと記録

**Objective:** As a ゴーストの作者, I want 返事がほかのイベントと同じに扱われ、送ったかどうかを記録で追えること, so that 表情が戻らないときに原因を調べられる

#### Acceptance Criteria

1. When SHIORI が `OnSurfaceRestore` に台本を返した, the areka shall `OnBalloonTimeout` の返事と同じ決まりで再生する
2. If SHIORI が台本を返さないかエラーを返した, then the areka shall サーフェスを変えず、同じトークについて送り直さない
3. When `OnSurfaceRestore` を送った, the areka shall 送ったことと Reference の値を記録に 1 回残す
4. When 待ちを取り消したか、2.2・2.3・2.8 で送らないと決めた, the areka shall 理由を記録に 1 回残す
5. While 待っている, the areka shall 待っていることを毎秒は記録しない

### Requirement 5: SSP での測りと仮の答えの直し

**Objective:** As a areka の開発者, I want 仮の答えを SSP で確かめてから実装を決めること, so that 推測のままの値を正典の振る舞いとして公開しない

#### Acceptance Criteria

1. When 実装を始める, the 実装の担当者 shall 送る時点と送らない場面を作る前に M1〜M8 を、制限モードを作る前に M9〜M17 を SSP で測り、SSP の版・設定・手順・結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す
3. If 測った値が正典の記述と違うか、2.3 を外すと同じ返事が繰り返される, then the 実装の担当者 shall 決める前に開発者へ報告する
4. If 測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない

### Requirement 6: テストと台帳

**Objective:** As a areka の開発者, I want 送り方がテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria

1. The areka のテスト shall 実際の時間を待たずに、要件 1〜4 の送る時点・送らない場面・取り消し・Reference の値と、要件 7〜11 の制限を、モードの内と外の両方で確かめる
2. The areka のテスト shall バルーンを隠す時点と、`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の送り方が、変更の前と同じであることを、制限モードの外で確かめる
3. When 実装が終わった, the 実装の担当者 shall クローディアを実機で動かし、表情が戻ること・`OnSurfaceRestore` が繰り返し届かないことを確かめて記録する
4. When 実装が終わった, the 網羅台帳 shall `OnSurfaceRestore` の行に実装済みの状態と根拠を持つ
5. When 実装が終わった, the `doc/COMPAT_ARCHITECTURE.md` §8 shall 正典が触れていない点（M1〜M17・交代モード・要件 11）の決めと根拠を持ち、SSP と違う所があれば違いも持つ

### Requirement 7: 制限モードの出入りと寿命

**Objective:** As a ゴーストの作者, I want 台本で制限モードに出入りできること, so that 大事な場面の始まりから終わりまで、トークをまたいで利用者の操作を止められる

#### Acceptance Criteria

1. When 再生が `\![enter,passivemode]` か `\![enter,inductionmode]` の位置に来た, the areka shall そのゴーストをそのモードに入れる【仮 M9】
2. When 再生が `\![leave,passivemode]` か `\![leave,inductionmode]` の位置に来た, the areka shall そのモードだけを終える
3. While 制限モードの間, the areka shall トークが終わっても、次のトークに置き換わっても、交代モードで窓が隠れても、モードを続ける
4. When ゴーストが終了したか、別のゴーストへ切り替わったか、ゴーストか SHIORI が読み直された, the areka shall 2 つのモードを終える【仮 M17】。シェルやバルーンだけの切り替えと読み直しでは続ける
5. If 入っているモードの `enter` か、入っていないモードの `leave` が再生された, then the areka shall モードを変えず、回数も数えない
6. While 2 つのモードに両方入っている, the areka shall パッシブモードの制限を当てる【仮 M14】
7. The areka shall モードをゴーストごとに持ち、あるゴーストのモードでほかのゴーストの操作を止めない
8. While 制限モードの間, the areka shall 台本の指令と、MCP・SHIORI の post からの頼みを止めない（例: `\-` での終了・`\![change,ghost,…]`・`\![updatebymyself]`・`\![execute,install,…]`）

### Requirement 8: 制限モードの間に SHIORI へ伝えること

**Objective:** As a ゴーストの作者, I want 制限モードの間は雑談が割り込まず、モードの中であることを辞書やほかのゴーストが知れること, so that 場面の途中で関係の無い話が始まらない

#### Acceptance Criteria

1. While 制限モードの間, the areka shall `OnSecondChange` を毎秒 NOTIFY で送り、Reference3 を `0` にし、返事の台本を使わない。話していないときも同じとする
2. Where areka が `OnMinuteChange` を送る, while 制限モードの間, the areka shall 8.1 と同じ形で `OnMinuteChange` を送る
3. While パッシブモードの間, the areka shall SHIORI への要求の `Status` に `passive` を載せる。インダクションモードの間は `induction` を載せる。並びは正典の一覧の順とし、話していないのに `talking` を載せない
4. While 制限モードの間, when 利用者が窓のドラッグを始めたか終えた, the areka shall `OnMouseDragStart`・`OnMouseDragEnd` を送らず、後からも送らない（インダクションモードの分は【仮 M10】、途中で出入りしたときは【仮 M16】）
5. While 制限モードの間, the areka shall ドラッグのほかのマウスのイベント・選択肢とアンカーのイベントを、今までどおり GET で送り、返った台本を再生する【仮 M16】
6. While 受け手が制限モードの間, when ほかのゴーストの `\![raiseother]` か `\![notifyother]` が届いた, the areka shall 受け手の SHIORI へ送らず、送り手の `OnRaiseOtherFailure`・`OnNotifyOtherFailure` の Reference0 のその受け手の理由を、パッシブモードなら `passivemode`、インダクションモードなら `inductionmode` とする【仮 M14】。受け手が終了か切り替えを待っているときは、理由を今のままとする
7. When 制限モードの間に MCP の `get_status` が呼ばれた, the areka shall 8.3 と同じ語を返す
8. While 制限モードの間, the areka shall areka が自分から送るほかの GET のイベント（例: `OnOtherGhostClosed`・`OnOtherGhostBooted`）を今までどおり送り、返った台本を再生する【仮 M16】

### Requirement 9: 台本の中断と時間切れ

**Objective:** As a ゴーストの作者, I want パッシブモードの間は台本が途中で止まらず、選択肢とバルーンが消えないこと, so that 利用者が読み終えて答えるまで場面が続く

#### Acceptance Criteria

1. While 制限モードの間, when 台本の再生中か選択肢の待ちの間に利用者がバルーンをダブルクリックした, the areka shall 台本を止めず、バルーンも隠さない
2. While 制限モードの間, when 話し終えた後のバルーンを利用者がダブルクリックした, the areka shall 今までどおりバルーンを閉じ、`OnBalloonClose` を送る【仮 M12】
3. While パッシブモードの間, the areka shall 選択肢を時間切れにせず、`OnChoiceTimeout` を送らない。台本が時間を指定したときも同じとする【仮 M13】
4. While パッシブモードの間, the areka shall バルーンを時間切れで隠さず、`OnBalloonTimeout` を送らない。台本が時間を指定したときも同じとする【仮 M13】
5. When パッシブモードを抜けた時点で選択肢の待ちかバルーンの表示が続いている, the areka shall 抜けた時点から、そのトークの待ち時間を数え直す【仮 M11】。「タイムアウトなし」のトークは、抜けた後も時間切れにしない
6. While インダクションモードだけの間, the areka shall 選択肢とバルーンを、モードの外と同じに時間切れにする

### Requirement 10: 利用者の操作の制限

**Objective:** As a ゴーストの作者, I want 場面の途中でゴーストが終了したり替わったりしないこと, so that 話の進み具合と画面が食い違わない

#### Acceptance Criteria

1. While 制限モードの間, when そのゴーストの右クリックのメニューが開いた（通知領域のアイコンから開いたときを含む）, the areka shall 「ゴースト」・「ネットワーク更新」・「インストール…」を選べない状態で出す。パッシブモードの間は「終了」と「すべて終了」も同じとする【仮 M15】。ほかの項目は、モードの外と同じに選べる
2. When メニューを開いた後、項目を選ぶ前にモードが変わった, the areka shall 選んだ時点のモードで、10.1 の項目を実行するか決める
3. While 制限モードの間, when ファイルかフォルダがそのゴーストの窓に落とされた, the areka shall `OnFileDrop2`・`OnDirectoryDrop` を送らず、書庫も入れない
4. While パッシブモードの間, when そのゴーストの窓が OS から閉じる要求（Alt+F4 など）を受けた, the areka shall 終了を始めず、`OnClose` も送らない【仮 M15】
5. When ほかのゴーストのメニューの「すべて終了」か、タスクバーからの閉じる要求を受けた, the areka shall パッシブモードのゴーストを残し、ほかのゴーストだけを終了する。残すゴーストが在るとき、ほかのゴーストは 1 体ずつの「終了」と同じに扱う（`OnClose` を送り、次の起動では起こさない）【仮 M15】。例外は 10.9
6. When モードに入る前に、終了・切り替え・更新・インストールの頼みを受け付けていた, the areka shall その手続きを最後まで続ける
7. When 制限モードのために操作を断った, the areka shall 操作の種類とモードの名前を記録に 1 回残す
8. While 交代モードで表示中のゴーストが制限モードの間, the areka shall 待ち行列の順番による表示の切り替えだけを待たせ、表示中のゴースト自身の待っている台本を、ほかのゴーストの台本より先に再生する。名指しの切り替え（「他のゴーストを呼ぶ」・台本の `\![change,ghost,…]` など）は止めない。モードを抜けたら、待ち行列の順番へ戻る
9. If パッシブモードのゴーストのキャラクターの窓が 1 枚も見えず、通知領域のアイコンも使えない, then the areka shall 「すべて終了」とタスクバーからの閉じる要求で、そのゴーストも終了する

### Requirement 11: 制限モードから抜け出す道

**Objective:** As a 利用者, I want 台本がモードを抜け忘れても操作を取り戻せること, so that 終了できないゴーストが画面に残り続けない

#### Acceptance Criteria

1. While 制限モードの間, when そのゴーストのメニューが開いた, the areka shall 「制限モード強制解除」を選べる状態で出す。モードの外では出さない。開発者用機能の設定は areka に無いので、どの利用者にも出す
2. When 利用者が「制限モード強制解除」を選んだ, the areka shall そのゴーストの 2 つのモードを終え、10.1 の項目をまた選べるようにする。再生中の台本は止めない
3. Where ゴーストが `leavepassivebutton.caption` に空でない値を返す, the areka shall その値を 11.1 の項目の名前に使う
4. When OS がセッションの終了（シャットダウン・再起動・ログオフ）を伝えた, the areka shall 制限モードの間も、今までどおりゴーストを終わらせる
5. When 利用者が強制退避（Ctrl+Shift+左ダブルクリック）をした, the areka shall 制限モードの間も、今までどおり終了する
6. If 制限モードのゴーストの SHIORI が失敗したか応えなくなった, then the areka shall モードの外と同じに、既定のゴーストへ戻すか終了する
7. Where 通知領域のアイコンが使えない, while 制限モードの間, when そのゴーストの窓が右クリックされた, the areka shall ゴーストが `popupmenu.visible` に `0` を返すかどうかに関わらず、メニューを出す

### Requirement 12: 制限モードの記録・テスト・台帳

**Objective:** As a areka の開発者, I want 制限モードの働きと、モードの外が変わらないことを確かめられること, so that 後から機能を足したときに制限の漏れに気づける

#### Acceptance Criteria

1. When 制限モードに入ったか抜けた, the areka shall モードの名前と、きっかけ（台本・強制解除・ゴーストの終わり）を記録に 1 回残す
2. The areka のテスト shall モードに 1 度も入らないゴーストで、要件 8〜10 に挙げたイベント・時間切れ・メニュー・終了が、変更の前と同じであることを確かめる
3. The areka のテスト shall 要件 11 の抜け出す道のそれぞれが、パッシブモードの間に働くことを確かめる
4. When MCP の `check_script` が 4 つの綴り（`enter`・`leave` と 2 つのモードの組）を含む台本を受けた, the areka shall 担当の無い命令として報告しない
5. When 実装が終わった, the 実装の担当者 shall 実機で、制限の間のメニュー・Alt+F4・バルーンと、強制解除の後に終了できることを確かめて記録する
6. When 実装が終わった, the 網羅台帳 shall 4 つの綴りと `leavepassivebutton.caption` の行に実装済みの状態と根拠を持ち、`Status`・`OnMouseDragStart`・`OnMouseDragEnd`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure`・`OnSecondChange` の行と `doc/ssp-mcp/get-status-diff-areka.md` に、制限モードの扱いを持つ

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
- 詳細は同じフォルダの `brief.md`。

## Introduction

`OnSurfaceRestore` は、トークの後に 1 度だけ届くイベントである。areka はこれを送り、返った台本を再生する。どの表情へ戻すかはゴーストの台本が決める。

例: 検体「悪役令嬢クローディア」が怒った顔で話し終えると、30 秒後にバルーンが消え、その 15 秒後に `OnSurfaceRestore` が届く。辞書は `\0\s[0]\1\s[10]\e` を返し、2 人とも普段の表情に戻る。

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

正典は次の点に触れていない。バルーンを出さないトークの後・利用者がバルーンを閉じた後・台本で待ち時間を変えたトークの後・返事の台本を再生した後の扱い。仮の値は、次の資料をもとに置いた。どれも SSP を測った値ではない（クローディアの記録だけは SSP の実測）。

- **SSP の再生の記録**（`brief.md`）: クローディアの `OnSurfaceRestore` は 37 分で 15 回で、繰り返し送られてはいない。SSP がどう止めているかは分からない。
- **BTS 0000418**（`areka-P0-ssp-bts-salvage` の `bts-ledger.md`）: 毎秒アイコンを差し替える台本を返すと、`OnSurfaceRestore` が届かなくなる。文字の無い台本でも、待ちは取り消されると読める。
- **ninix-kagari**（SSP とは別のベースウェア・`lib/ninix/sakura.rb`）: 台本の後に本体か相方が既定のサーフェスでなければ、20〜30 秒の待ちを経て 1 回送る。パッシブモードでは送らない。
- **検体の辞書**: 「．さくら」は Reference0・1 の番号で、返す台詞を選ぶ（`TalkReturn` に番号を付けた項目を引く）。

### 用語

- **トーク**: areka が再生する 1 本の台本。SHIORI の返事のほか、外のツールから届いた台本も含む。文字の無い台本も、中身が空の返事（200 で台本が空）も 1 本と数える。台本の無い返事（204）は数えない。
- **バルーン**: キャラクターのバルーンの窓と、シェルの中に描かれたバルーン。
- **待ち**: `OnSurfaceRestore` を送るまでの 15 秒。
- **待ちの始まり**: トークが終わっていて、バルーンが 1 つも出ていない状態になった時点。待つ間にバルーンがまた出たら、最後に消えた時点から数え直す。

### 仮の答え（SSP で測って確かめる）

2026-12-23 の要件の議論で、開発者は次の仮の答えのまま進めることを承認した。値は、この文書を書いた環境（Linux）では測れず、**どれも確かめていない**。各要件では【仮 M1】のように印を付ける。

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

## Boundary Context

- **In scope**:
  - `OnSurfaceRestore` を送る時点・送らない場面・取り消し、Reference0 と Reference1、返った台本の再生。
  - SSP での測り（M1〜M8）と、仮の答えの直し。
  - 決定論のテスト・クローディアでの実機の確かめ・網羅台帳の `OnSurfaceRestore` の行・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - areka が自分で既定のサーフェスへ戻すこと。
  - `OnSurfaceChange`。きっかけが別で、使う検体も見ていない。
  - バルーンを隠す時点・喋りタイムアウトの既定値（30 秒）・`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の送り方。どれも変えない。
  - 喋りタイムアウトの本体設定を作ること。areka にこの設定は無いので、正典の「設定が 0 のとき」の動きも入れない。
  - パッシブモードを作ること。2026-12-23 の時点で、areka にこのモードへ入る道は無い。
- **Adjacent expectations**:
  - `currentghost-property-others`: 今のサーフェスの番号は、向こうの `currentghost.scope(ID).surface.num` と同じ答えにする。幅か高さが 0 の描けないサーフェスだけは、今使える読み口と向こうの読み口で答えが違うので、設計で決める。
  - `key-press-event`・`shiori-capability-notify`: 送ってよいイベントの名前の一覧に、同じく名前を足す。同時に実装しない。
  - `tasktray-icon-animation`: 毎秒アイコンを差し替える台本で待ちが取り消される点は、台本を使わない動くアイコンとして向こうが解く。
  - 交代モード（`resident-ghost-rotation`・完了）: 表示を替える順番と、隠れたゴーストの台本を待たせる決まりは変えない。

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
8. Where areka がパッシブモードを持つ, the areka shall パッシブモードの間に 15 秒たった分を送らず、モードを抜けた後にも送り直さない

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

1. When 実装を始める, the 実装の担当者 shall 送る時点と送らない場面を作る前に M1〜M8 を SSP で測り、SSP の版・設定・手順・結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す
3. If 測った値が正典の記述と違うか、2.3 を外すと同じ返事が繰り返される, then the 実装の担当者 shall 決める前に開発者へ報告する
4. If 測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない

### Requirement 6: テストと台帳

**Objective:** As a areka の開発者, I want 送り方がテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria

1. The areka のテスト shall 実際の時間を待たずに、要件 1〜4 の送る時点・送らない場面・取り消し・Reference の値を確かめる
2. The areka のテスト shall バルーンを隠す時点と、`OnBalloonTimeout`・`OnBalloonClose`・`OnBalloonBreak` の送り方が、変更の前と同じであることを確かめる
3. When 実装が終わった, the 実装の担当者 shall クローディアを実機で動かし、表情が戻ること・`OnSurfaceRestore` が繰り返し届かないことを確かめて記録する
4. When 実装が終わった, the 網羅台帳 shall `OnSurfaceRestore` の行に実装済みの状態と根拠を持つ
5. When 実装が終わった, the `doc/COMPAT_ARCHITECTURE.md` §8 shall 正典が触れていない点（M1〜M8・交代モード）の決めと根拠を持ち、SSP と違う所があれば違いも持つ

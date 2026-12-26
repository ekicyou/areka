# Requirements Document

## Project Description (Input)
**誰が困っているか**: 2 体以上のゴーストを同時に起こして使う利用者と、正典の「コミュニケート」で掛け合いを書くゴーストの作者。

**今の状況**: コミュニケートは、SHIORI が応答の `Reference0` に相手の名前を書くと、台本を再生し終えた後で相手に `OnCommunicate` が届く仕組みである。areka は応答の `Reference0` 以降を読み捨て、`OnCommunicate` も、話しかける相手を辞書が知るための `otherghostname` も送らない。このため、辞書に掛け合いを書いたゴーストを並べても会話が始まらない。

**何を変えるか**: 応答に宛先のある台本を再生し終えたら、起きている相手へ `OnCommunicate` を送り、相手の返事を再生する。返事にも宛先があれば会話を続ける。起きているゴーストの顔ぶれを `otherghostname` で知らせる。宛先が居ないときは、記録を残して何も送らない。応答の `Marker` と `MarkerSend` の文字列をバルーンのマーカーに出す。SHIORI/2.x のゴーストとの会話は、SSP で書き方を測ってから足す。

## Introduction

例: 里々のゴースト「ポスト」が「こんにちは、Claudiaさん。」という台本に `Reference0: Claudia` を付けて返す。ポストが話し終えると、クローディアに `OnCommunicate`（Reference0＝`ポスト`、Reference1＝その台本）が届く。クローディアは「ごきげんよう、ポスト。」と返し、その応答にも `Reference0: ポスト` があるので、話し終えると今度はポストに `OnCommunicate` が届く。どちらかが宛先を書かなくなった所で会話が終わる。

### この文書で使う語

- **宛先**: SHIORI の応答の `Reference0` の値。話しかける相手の本体側名。
- **追加の情報**: SHIORI の応答の `Reference1` 以降の値。
- **送り手**・**受け手**: 宛先のある応答を返したゴーストと、`OnCommunicate` を受けるゴースト。
- **本体側名**・**ゴースト名**: `descript.txt` の `sakura.name` と `name`。
- **起きているゴースト**・**受け付けられない席**・**隠れているゴースト**: 完了 spec `.kiro/specs/completed/other-ghost-talk/requirements.md` の「この文書で使う語」と同じ。
- **再生し終える**: 台本を途中で止められたり置き換えられたりせずに、最後まで再生すること。`\-` に着いて終わる台本を含む。選択肢のある台本は、選ばれるか時間切れになるまで終わらないので含まない。

### 正典（2026-12-23 に ukadoc を引いた）

| 番号 | 項目 | 書かれていること |
|---|---|---|
| 正典 1 | [SHIORI/3.0 の応答](https://ukatech.shillest.net/ukadoc-spec/spec_shiori3.html#response) の `Reference0` | 「コミュニケートを送りたい場合、ゴーストの\0側の名前。」 |
| 正典 2 | 同じ頁の `Reference1～` | 「コミュニケートの追加情報。」「レスポンスのReference1＝SSTP CommunicateのReference0＝受け手のOnCommunicateのReference2」 |
| 正典 3 | 同じ頁の `Age` | 「コミュニケートの世代数。初回はゼロ。やりとりを重ねるたびに+1。」「SSP拡張だが、実質はSHIORI/2.x互換処理。」 |
| 正典 4 | 同じ頁の `Marker` と `MarkerSend` | `Marker`＝「バルーンマーカー(バルーン下側の追加情報)に表示したい文字列。」、`MarkerSend`＝「コミュニケート中に「相手側に」表示したいバルーンマーカー文字列。」「SSTPのMarkerヘッダとして送信される。」 |
| 正典 5 | [`OnCommunicate`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnCommunicate) | 「CommunicateBox、または他ゴーストからスクリプトを渡された際に発生。」Reference0＝「Boxからはuser、ゴーストからはゴーストの本体側名。」、Reference1＝「スクリプトの内容。」、Reference*＝「拡張情報。」 |
| 正典 6 | [SSTP の `COMMUNICATE`](https://ukatech.shillest.net/ukadoc-spec/spec_sstp.html#method_communicate) | 「SHIORI/3.0のレスポンスReference0での送信の場合は、SSTP送信タイミングはSakuraScriptを再生し終わった時となります。」 |
| 正典 7 | 同じ頁の `Surface` | 「送信元ゴーストのコミュニケート送信時点（≒スクリプト実行終了時点）での\0と\1のサーフィス番号。OnCommunicateイベントでSurfaceヘッダとして渡される。」例は `Surface: 5,11` |
| 正典 8 | [`otherghostname`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#otherghostname) | 「他に起動しているゴーストの本体側名を通知。[NOTIFY]」Reference*＝「バイト値1区切りにされた、他に起動しているゴーストの本体側名、本体側サーフェス番号、相方側サーフェス番号。」 |
| 正典 9 | [SHIORI/3.0 の要求](https://ukatech.shillest.net/ukadoc-spec/spec_shiori3.html#request) の `SenderType` | 「communicate: コミュニケート仕様によって起こされたイベント。」 |
| 正典 10 | [`OnTranslate`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnTranslate) の Reference1 と [`OnOtherGhostTalk`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnOtherGhostTalk) の Reference2 | 「コミュニケートの場合、communicate。」 |
| 正典 12 | [`\![set,balloonmarker]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-set-balloonmarker) | 「SSTPで受信したスクリプトの再生中に消去すると、既定の送信元表示（from 送信元）に戻る。」「SSTPやSHIORIのMarkerヘッダでマーカー文字列が指定されている場合はそちらが優先され、このタグの指定は表示されない。」 |
| 正典 11 | [`sstp.allowcommunicate`](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#sstp.allowcommunicate) | 「0でCOMMUNICATEを受けない。デフォルトは1。」 |

正典は、途中で止まった台本の扱い・受け手が話している間の扱い・同じ本体側名が 2 体居るときの選び方・宛先が居ないときの知らせ・`otherghostname` を送る時点を書いていない。要求の側の `Age` の見出しは、正典の要求の一覧に無い。`\![raiseother]` の宛先は「ゴースト名」で、コミュニケートの宛先（本体側名）とは違う。

### SSP の記録（リポジトリに在るもの）

- 起動のとき、`otherghostname` は `capability` の後、起動の台詞を求めるイベントの前に来た（`.kiro/specs/completed/ghost-call/research.md` 9.1）。
- 呼ばれたゴーストは、起動の台詞を終える前（`OnGhostCallComplete` の約 3 秒前）に、ほかのゴーストの `otherghostname` に現れた（同 9.3）。閉じたゴーストは、`OnOtherGhostClosed` の後に消えた（同 9.4）。切り替えでは、新しいゴーストが `OnOtherGhostChanged` より前に現れた（同 9.5）。
- 顔ぶれが変わらない間も `otherghostname` は何度も来ていた（同 9.7。`.kiro/specs/completed/shiori2-protocol/research.md` の数えでは 1 回の測りで 22 回）。何をきっかけに来たかは記録に無い。
- SHIORI/2.x の相手へは、`NOTIFY OtherGhostName SHIORI/2.3` という別の書き方で送った（同じ `research.md` の測 5）。

**SSP がコミュニケートを送るときの要求の中身と時点は、リポジトリのどこにも記録が無い。**この環境は Linux なので、SSP も areka も動かして確かめていない。

### SHIORI/2.x のコミュニケートについて分かっていること

正典（ukadoc）に 2.x の書き方の項目は無い。どれも読んだだけで、動かして確かめていない。

- [華和梨の文書](https://ukatech.shillest.net/kawari-docs/shiori/system-entries/): 応答の `To` は「SHIORI/2.3b 話しかけたいゴースト名。"stop"で打ち切り。」。
- [同じ文書の別の頁](https://ukatech.shillest.net/kawari-docs/shiori/callbacks/): コミュニケートは `GET Sentence` の SHIORI/2.3b で呼ばれ、イベントの応答（SHIORI/2.2）とは別の入口になる。
- SSP の記録: 顔ぶれの通知は `NOTIFY OtherGhostName SHIORI/2.3` で送られた（要件の上の節「SSP の記録」）。中身の見出しは写していない。

### 検体の辞書を読んで分かったこと

`vendors/sample_ghost/` の `.nar` を展開して辞書を読んだ。動かしてはいない。

- **クローディアと紺野ややめは、`otherghostname` だけでは話しかけを始めない。** 話しかける相手を選ぶ `AYATEMPLATE.GetRandomSakuraName`（`dic/normal/yaya_tmpl_util.dic`）は、`SHIORI3FW.RefreshFMOTable` が在ればその結果だけを使う。この関数は、2 体が読み込むシステム辞書（`yaya_base/optional.dic`）に在る。この関数は、`hwnd` の通知で受けた自分の窓の番号と同じ行を一覧から除く（areka は `hwnd` も送っていない）。関数は FMO（起きているゴーストの一覧を置く、アプリの間の共有メモリ。[正典](https://ukatech.shillest.net/ukadoc-spec/spec_fmo_mutex.html#fmo)）を読むが、areka は FMO を作っていない。辞書のとおりなら、メニューの「他のゴーストと話す」は「誰もいませんわね。」と答え、応答に宛先が付かない。
- クローディアは、話しかけられれば返事をする。台本に「こんにちは」か「こんばんは」があれば、返事にも宛先を付ける。
- 里々のポスト（`R_POST_and_KOMAINU`）は、`otherghostname` で知った相手に話しかける。起きているゴーストが居れば、メニューから始められる。
- `emily4` は、`otherghostname` の Reference をバイト値 1 で割って先頭の名前を使い、応答の `Reference1` に `ECHO/1.0`、`Reference2` に台本を書く。受け取る側は `OnCommunicate` の Reference2 と Reference3 を読む（正典 2 の番号のずれと同じ）。
- 里々は、同じ話の繰り返しを自分で見つけて打ち切る（里々の文書「コミュニケート」の「ループの打ち切り」）。

### 決めたこと

**範囲の追加（2026-12-23 開発者「両方とも引き受ける」）**: `Marker`・`MarkerSend` と、SHIORI/2.x の相手とのコミュニケートも、本 spec が持つ。

正典と brief で決まらない所を、2026-12-23 の要件の話し合いで次のとおり決めた（開発者が承認）。

| 番号 | 決めたこと | 理由 | 使う要件 |
|---|---|---|---|
| 決め 1 | FMO は `ghost-fmo` で作る（brief を本 spec と一緒に起票した）。クローディアから話しかけて会話が往復することの実機の確かめも、同 spec へ移す。本 spec の実機の確かめは、ポストから話しかけてクローディアが答える組で行う | FMO は SSP のゴーストや外のアプリにも見える共有メモリで、影響の範囲がコミュニケートと違う | 8.4 |
| 決め 2 | 会話の回数に上限を置かない。`Age` は読まず、送らない | 止めるかはゴーストが決める。`OnCommunicate` の要求に `Age` を載せる決まりは正典に無い。利用者が会話を止める手段は要件 2.3 が残す | 3.6 |
| 決め 3 | 最後まで再生した台本の宛先へ送る。`\-` で終わる台本・別れの台詞・切り替えの送り出しの台詞・順番を待ってから再生した台本も同じ。中断・置き換え・故障と、選択肢のある台本では送らない | 正典 6 の「再生し終わった時」に合わせる | 1.2・2.1・2.3・2.4 |
| 決め 4 | 受け手が話している間も待たせずに送り、返事で今の台本を置き換える。ふつうの起動の台詞の途中も同じ | `\![raiseother]` と同じ決まりにそろえる | 4.1・4.2 |
| 決め 5 | `otherghostname` は、SHIORI が読み込まれたときと、顔ぶれか本体側名が変わったときに送る。サーフェスの番号だけの変化・「すべて終了」・アプリの終わりでは送らない。本体側名の無いゴーストは載せない | 検体の YAYA の 3 つの辞書は番号を使わず、里々も名前だけを覚える（里々の文書「NOTIFY の保存」）。SSP はもっと多く送っているが、きっかけの記録が無い。名前の無いゴーストには話しかけようが無い | 5.2・5.3・5.5・5.11 |
| 決め 6 | 同じ本体側名が 2 体以上なら 1 体だけに送る。交代モードなら表示中のゴースト、ほかは起きた順の先頭 | `\![raiseother]` の同じ名前の決まりと同じ | 1.5 |
| 決め 7 | Reference1 は、窓に出した台本（`OnTranslate` の後）にする | `OnOtherGhostTalk` の Reference4 と同じ決め（`doc/compat-architecture.md` §8） | 3.1 |
| 決め 8 | 届かなかったことは記録だけに残し、送り手へイベントで知らせない | 正典にコミュニケートの失敗のイベントが無い。`OnRaiseOtherFailure` は `\![raiseother]` のもの | 6.1 |
| 決め 9 | SHIORI/2.x の相手とのコミュニケートは本 spec が持ち、SSP で測ってから要件・設計・タスクをまとめる。本 spec で続けるか分けるかも、測った後に決める（要件 10）。それまでは、応答の宛先を読まず、areka からは `OnCommunicate` も `otherghostname` も送らない。台本や MCP が名前を書いて頼んだ分は、今のまま通す | 2.x は宛先の見出し（`To`）も通知の書き方も 3.0 と違い、全体の記録が無い | 7.1・7.4・10 |
| 決め 10 | 受け手が `sstp.allowcommunicate,0` を書いていれば、送らずに記録する | 正典 6 は応答の `Reference0` での送信も `COMMUNICATE` の頁で扱う。無視すると作者の意思に反する | 4.6 |
| 決め 11 | `SenderType` は `internal,communicate`、`Sender` は送り手の本体側名、`Surface` の表示していない側の番号は `-1` にする | `\![raiseother]` の `internal,raise` と、測った `Sender` に倣う。`-1` は要件 5.3 にそろえる | 3.3・3.4 |
| 決め 12 | 台本の無い応答（204・空の台本）に宛先が在っても送らない。204 の宛先は記録もしない | 再生し終える台本が無い。204 の宛先は、kanade に届く前に応答ごと捨てられる | 2.5・6.3 |
| 決め 13 | `MarkerSend` が無ければ、受け手の返事の台詞に `from 送り手の本体側名` を出す | 正典 6 は応答の `Reference0` での送信も SSTP の `COMMUNICATE` として扱い、正典 12 は SSTP の台詞の既定の表示を「from 送信元」とする | 9.3 |
| 決め 14 | 受け手の返事に `Marker` が在れば、送り手の `MarkerSend` より優先する | 正典に順の決まりが無い。`Marker` は、その台詞のために受け手の作者が書いた字である | 9.4 |
| 決め 15 | マーカーは、次の台詞が始まるまで出す。`\C` で続ける台詞も「次の台詞」と数える | 正典は消える時を書いていない。`balloon-markers` の決めと同じ | 9.6 |

決め 13〜15 は、範囲を広げた後の話し合い（2026-12-23）で決めた。

SSP で測れば決まるのは、決め 3・4・5・6・7・11・12・13〜15 である。測ることを実装の最初のタスクに置き、違えば該当の要件だけを直す。決め 3 と 4 が違ったときは設計の骨組みも変わるので、開発者に報告してから直す。

### brief の記述のうち、今の `main`（`e501787`）で違うもの

- 「in-process の SHIORI と helper の両方の道」: 本番に in-process の道は無い。SHIORI4 も helper のプロセスを通る。応答の読みは SHIORI/3.0 と SHIORI4 で `read_header_fields`（`crates/areka-shiori-client/src/shiori3.rs`）を分け合う。2.x も同じ関数を通り、後から欄を消す（`crates/areka-shiori-client/src/shiori2.rs`）。このため要件 7.1 は、新しい欄も同じ所で消して満たす。
- 「相手へ届ける道は、`\![raiseother]` と同じものを使う」: 届ける口は使えるが、宛先の引き方は同じにできない。`other_ghost_target.rs` はゴースト名で引き、本体側名では引かない。
- 「クローディアのメニューから会話が往復することを実機で確かめる」: 上の「検体の辞書を読んで分かったこと」のとおり、FMO が無いと始まらない見込み。この確かめは `ghost-fmo` へ移した（決め 1）。
- brief に無い正典の決まりが 2 つある。`Surface` の見出し（正典 7）と、`OnTranslate`・`OnOtherGhostTalk` の種類の語 `communicate`（正典 10）である。後者は `other-ghost-talk` が「出どころの spec が着地したときに、その spec が足す」と渡している。
- 「`ALLOWED_EVENT_IDS` に `OnCommunicate` の行が要る」（brief の「Existing Spec Touchpoints」）: ゴーストからの分は許可の表を引かないので要らない。
- `ValueReply`・`OtherGhostEvent`・`SenderWord::Communicate` は brief のとおり在る。`crates/areka-kanade/src/actor.rs` は 984 行から 988 行に増えた。`schedule/events.rs` は 1,000 行のまま。

## Boundary Context

- **In scope**:
  - SHIORI/3.0 と SHIORI4 の応答の `Reference0` 以降の読み取り。
  - 再生し終えた後の宛先への `OnCommunicate`、その返事の再生、続く会話。
  - `otherghostname`。
  - `OnTranslate` の Reference1 と `OnOtherGhostTalk` の Reference2 の `communicate`（ゴーストからの分）。
  - 受け手の descript の `sstp.allowcommunicate`（ゴースト同士のコミュニケートの分だけ）。
  - 応答の `Marker` と `MarkerSend` の読み取りと、マーカーへ出す文字列の受け渡し。描くのは `balloon-markers`。
  - SHIORI/2.x の相手とのコミュニケートと顔ぶれの通知。**持ち主は本 spec。SSP で測ってから要件・設計・タスクを足す。**本 spec で続けるか分けるかは、測った後に開発者が決める。
  - 届かなかったときの記録・決定論のテスト・実機の確かめ・網羅台帳と `doc/compat-architecture.md` の該当の行。
- **Out of scope**:
  - 利用者の入力欄からの `OnCommunicate`（`balloon-communicatebox`）。
  - areka の外のアプリや SSP のゴーストとの SSTP の `COMMUNICATE`（`sstp-receive` が分けて起票する候補に置いている。`sstp.allowcommunicate` の読み取りは、そのとき本 spec のものを使える）。
  - `Age`（決め 2）。
  - FMO と `hwnd` の通知、クローディアから話しかける実機の確かめ（`ghost-fmo`。決め 1）。
  - UUID での宛先（`ghost-uuid`）。
  - `ownerghostname` など、areka がまだ送っていないほかの通知。
- **Adjacent expectations**:
  - `other-ghost-talk`（完了）: `\![raiseother]`・`\![notifyother]`・`OnOtherGhostTalk` の動きは、Reference2 に語が増えるほかは変えない。
  - `shiori-capability-notify`: 応答の `Reference*` は、同 spec の要件 2.3 では「読み飛ばしている見出し」に在る。本 spec が読むようにするので、対応の表へ「載せない見出し」として移す。正典は `Reference0` を拡張と記していないため、`capability` では知らせない。`Surface` も正典の SHIORI の頁に無い見出しなので、同じく載せない見出しに加える。応答の `Marker` と `MarkerSend` は正典が SSP 拡張と記すので、「知らせる見出し」（`response.marker`・`response.markersend`）として足す。並びの中の位置は、同 spec の SSP の測りに合わせる。どれも、忘れると同 spec の突き合わせのテストが失敗する。後に着地する側が合わせる。
  - `sakura-time-critical`: `\t` の区間は同 spec が作る。先に着地していれば、要件 4.4 が働く。後に着地するときは、同 spec の要件 5 の断りがコミュニケートにも当てはまることを同 spec の実装で確かめる。
  - `currentghost-property-others`: 台本の順で決まる今のサーフェスの表を作る。要件 3.3 の番号はこれを読むので、**先に実装する**。`minute-hour-events` も先に実装する。
  - `balloon-markers`: マーカーの絵と字を描き、台詞ごとの表示の値を受ける口を作る。本 spec はその口に値を渡すだけで、描く側は作り直さない。**先に実装する**。
  - `surface-restore-event`: パッシブモードとインダクションモードを作る。受け手がモードの間のコミュニケートは、`\![raiseother]` の断りと同じに扱う見込みで、SSP で測って確かめる（要件 8.3）。後に着地した側がつなぐ。
  - `property-catalog-lists`: `activeghostlist` の顔ぶれは MCP の `get_active_ghost_list` に合わせる。`otherghostname` の顔ぶれは、終わったゴーストを `OnOtherGhostClosed` の直前に外す同 spec の設計と食い違わないようにする。
  - `ondestroy-on-exit`・`key-press-event`: 起動と終了の並びや、送ってよいイベントの表に触る。同時に実装しない。新しいイベントは `schedule/events.rs` に足さず、新しいファイルに置く。
  - `ghost-fmo`: 起きているゴーストの一覧を、FMO と `otherghostname` で食い違わせない。本 spec が作る顔ぶれの変化の口を使う。
  - `balloon-communicatebox`: 種類の語 `communicate` を利用者の入力にも付ける。先に着地した側が語を足す。
  - このウェーブは文書だけを変える。台帳と `doc/` の更新は実装のときに行う。

## Requirements

### Requirement 1: 応答の宛先を読み、相手を決める
**Objective:** As a ゴーストの作者, I want 応答に書いた本体側名の相手へ話しかけたい, so that SSP 向けに書いた掛け合いの辞書が areka でもそのまま動く

#### Acceptance Criteria
1. When SHIORI が台本を求めるイベントに台本を返し、その応答に空でない `Reference0` が在る, the areka shall `Reference0` を宛先、`Reference1` 以降を追加の情報として、その台本と一緒に覚える。
2. The areka shall 宛先を、どのイベント（ランダムトーク・選択肢・マウス・`\![raise]`・`OnCommunicate` など）への応答からも同じに読み、順番を待ってから再生する台本の宛先も失わない（決め 3）。
3. The areka shall 資源の問い合わせ・[NOTIFY]・`OnTranslate` への応答の `Reference0` 以降を使わない。
4. The areka shall 宛先を、送り手を除く起きているゴーストの本体側名と字面で突き合わせて受け手を決め、ゴースト名やフォルダ名では引かない。
5. When 本体側名が宛先と一致するゴーストが 2 体以上起きている, the areka shall 1 体だけを受け手にし、交代モードなら表示中のゴースト、それ以外は起きた順の先頭を選ぶ（決め 6）。
6. The areka shall 受け手を、送り手が台本を再生し終えた時点の起きているゴーストから決める。

### Requirement 2: 話し終えたときに送る
**Objective:** As a 利用者, I want 相手が話し終わってから次のゴーストが答えてほしい, so that 2 体の会話を順に読める

#### Acceptance Criteria
1. When 送り手が宛先のある台本を再生し終える, the areka shall その後に送り手が終わる・切り替わる場合も含めて、受け手へ `OnCommunicate` を 1 回送る（決め 3）。
2. While 送り手が宛先のある台本を再生している, the areka shall その宛先へ `OnCommunicate` を送らない。
3. If 送り手の宛先のある台本を利用者が中断する, the areka shall その宛先へ `OnCommunicate` を送らない（決め 3）。
4. If 送り手の宛先のある台本が、別の台本での置き換え・選択肢の選択か時間切れ・SHIORI の故障・送り手の終了か切り替えで再生し終えずに終わる, the areka shall その宛先へ `OnCommunicate` を送らない（決め 3）。
5. If 宛先のある応答に台本が無い（204、または空の台本）, the areka shall `OnCommunicate` を送らない（決め 12）。
6. When 送り手が `OnCommunicate` を送った後に別の台本を始める, the areka shall 送った `OnCommunicate` とその返事を取り消さない。
7. When 送り手が `OnCommunicate` を送る, the areka shall 受け手の返事を待たずに送り手の動きを続ける。

### Requirement 3: `OnCommunicate` の中身と返事
**Objective:** As a 受け手のゴーストの作者, I want 誰が何を話しかけたかを正典どおりの形で受け取りたい, so that 相手と話の中身に合わせて返事を書ける

#### Acceptance Criteria
1. When 受け手へ `OnCommunicate` を送る, the areka shall [GET] で送り、Reference0 に送り手の本体側名、Reference1 に送り手が窓に出した台本の全文を載せる（決め 7）。
2. When 送り手の応答に追加の情報が在る, the areka shall 応答の `Reference1` を `OnCommunicate` の Reference2 に、`Reference2` を Reference3 に、というように番号を 1 つずつ増やして載せ、途中に抜けた番号が在れば抜けたまま送る。
3. When 受け手へ `OnCommunicate` を送る, the areka shall 台本を再生し終えた時点の送り手の本体側と相方側のサーフェスの番号を、`Surface` の見出しにカンマ区切りで載せ、表示していない側は `-1` とする（正典 7・決め 11）。
4. When 受け手へ `OnCommunicate` を送る, the areka shall `Sender` を送り手の本体側名、`SenderType` を `internal,communicate` にする（決め 11）。
5. While 送り手の台本が `SecurityLevel: external` の扱いである, when その台本の宛先へ `OnCommunicate` を送る, the areka shall `SecurityLevel` を `external` で送る。
6. When 受け手が `OnCommunicate` に台本を返す, the areka shall その台本を受け手の窓で再生し、応答に宛先が在れば要件 1 と 2 をくり返す。回数の上限は置かない（決め 2）。
7. When 受け手が `OnCommunicate` に 204・空の台本・エラーの応答を返す, the areka shall 会話をそこで終え、ほかのイベントへの同じ応答と同じに扱う。
8. When `OnCommunicate` への返事の台本を翻訳に出す, the areka shall `OnTranslate` の Reference1 に `communicate` を載せる（正典 10）。
9. When `OnCommunicate` への返事の台本を喋ったことを `OnOtherGhostTalk` で知らせる, the areka shall Reference2 に `communicate` を、ほかの種類の語と一緒に正典の並びの順で載せる（正典 10）。

### Requirement 4: 受け手の状態に合わせる
**Objective:** As a 複数のゴーストを起こしている利用者, I want 話しかけられたゴーストがほかの掛け合いと同じ決まりで答えてほしい, so that 終了・切り替え・交代モードの途中でも動きが乱れない

#### Acceptance Criteria
1. While 受け手が別の台本（ふつうの起動の台詞を含む）を再生している, when 受け手に宛てた `OnCommunicate` を送る時が来る, the areka shall 待たせずに送り、返った台本で受け手の今の台本を置き換える（決め 4）。
2. If 受け手が受け付けられない席に居る、または呼ばれて起動の台詞を終えていない, the areka shall `OnCommunicate` を送らない。
3. While 交代モードである, the areka shall 隠れているゴーストへの `OnCommunicate` と返事の台本の順番を、`\![raiseother]` と同じに扱う（`other-ghost-talk` の要件 4.3〜4.7）。
4. While 受け手が `\t` の区間の間である, the areka shall 受け手へ `OnCommunicate` を送らず、受け手の台本を続ける。
5. When 要件 4.2・4.4・4.6 で送らなかった, the areka shall 後で送り直さない。
6. If 受け手の descript に `sstp.allowcommunicate` が 0 と書いてある, the areka shall 受け手へ `OnCommunicate` を送らない（決め 10）。

### Requirement 5: 起きているゴーストの顔ぶれを知らせる
**Objective:** As a ゴーストの作者, I want 隣に誰が居るかを辞書で知りたい, so that 話しかける相手を選べる

#### Acceptance Criteria
1. When ふつうの起動・呼び出し・切り替え・ネットワーク更新の後の起動・ゴーストか SHIORI の読み直しで SHIORI が読み込まれる, the areka shall 起動の台詞を求めるイベントより前に、`otherghostname` を [NOTIFY] で 1 度送る。
2. When 起動・終了・切り替え・呼ばれたゴーストが起動の途中で止まることでほかの起きているゴーストの顔ぶれが変わる、または読み直しでほかのゴーストの本体側名が変わる, the areka shall 顔ぶれの変わった後の `otherghostname` を、残りの起きているゴーストへ 1 度ずつ送る。
3. The areka shall `otherghostname` の Reference に、受け取るゴーストを除く起きているゴーストを起きた順に 1 体 1 つずつ、本体側名・本体側のサーフェスの番号・相方側のサーフェスの番号をバイト値 1 で区切って載せる。表示していない側の番号は `-1` とし、本体側名の無いゴーストは載せない（決め 5）。
4. When 要件 5.3 で載せるゴーストが 1 体も居ない, the areka shall Reference の無い `otherghostname` を送る。
5. When ほかのゴーストのサーフェスの番号だけが変わる, the areka shall `otherghostname` を送らない（決め 5）。
6. The areka shall 起動の台詞の途中のゴーストを顔ぶれに含め、終わったゴーストと起動の途中で止まったゴーストを含めない。
7. When ゴーストの終了を `OnOtherGhostClosed` で知らせる, the areka shall 残りのゴーストへ `OnOtherGhostClosed` を送った後に `otherghostname` を送る。
8. When SHIORI が `otherghostname` に台本やエラーの応答を返す, the areka shall 台本を再生せず、起動と終了の残りの順をそのまま続ける。
9. If 顔ぶれが変わったときに、残りのゴーストが起動の台詞の途中などで通知を受けられない, the areka shall 受けられるようになった時に、間に何度変わっていても、その時点の最新の顔ぶれを 1 度だけ送る。
10. While 交代モードである, the areka shall 隠れているゴーストへも、順番を待つ台本の有無を問わず `otherghostname` を送る。
11. When 「すべて終了」かアプリの終わりでゴーストが終わる, the areka shall 残りのゴーストへ `otherghostname` を送らない（決め 5）。

### Requirement 6: 届かないときと記録
**Objective:** As a ゴーストの作者, I want 話しかけが届かなかった理由を記録で知りたい, so that 名前の書き違いか、相手が居ないのかを見分けられる

#### Acceptance Criteria
1. If 宛先に一致する起きているゴーストが居ない（送り手自身の本体側名だけが一致するときを含む）, the areka shall 何も送らず、送り手のゴースト名と宛先と理由を警告として記録し、失敗のイベントもダイアログも出さない（決め 8）。
2. If 受け手が見つかったが、要件 4.2・4.4・4.6、または受け手の SHIORI の停止で届けられない, the areka shall 送り手・受け手・理由を記録する。
3. When 要件 2.3 か 2.4、または空の台本を理由に宛先へ送らずに終える, the areka shall 送り手・宛先・理由を記録する。
4. When `OnCommunicate` を送る, the areka shall 送り手・受け手と、その会話の何回目の話しかけか（初回は 0）を記録する。
5. If 台本か追加の情報に、見出しの値として送れない文字（改行・NUL）が在る, the areka shall その文字を取り除いて送り、取り除いたことを記録する（`\![raiseother]` の Reference と同じ）。

### Requirement 7: 今の動きを変えない
**Objective:** As a 利用者, I want 掛け合いを使わないゴーストがこれまでどおり動いてほしい, so that 更新の後も安心して使える

#### Acceptance Criteria
1. If 相手が SHIORI/2.x である, the areka shall 応答の宛先を読まず、コミュニケートの `OnCommunicate` と顔ぶれの `otherghostname` を送らず、送らなかったことを記録する。この決まりは、要件 10 で 2.x の分を足すまでとする（決め 9）。
2. Where 相手が SHIORI4 である, the areka shall SHIORI/3.0 の相手と同じに宛先を読み、同じ中身の `OnCommunicate` と `otherghostname` を送る。
3. When 応答に `Reference0` が無い, the areka shall その台本を今と同じに再生し、再生し終えた後に何も送らない。
4. The areka shall `\![raiseother]`・`\![notifyother]` の宛先の引き方・`SenderType`・失敗のイベントと、台本や MCP が `OnCommunicate`・`otherghostname` の名前を書いて頼んだイベントの扱いを、SHIORI/2.x の相手でも変えない。
5. The areka shall `otherghostname` を足した後も、起動と終了のほかのイベントの互いの順と中身を変えない。

### Requirement 8: 確かめと文書
**Objective:** As a areka の開発者, I want 会話の往復をテストと実機で確かめ、決めを文書に残したい, so that 次にコミュニケートに触る人が今の決まりを読める

#### Acceptance Criteria
1. The 決定論のテスト shall 2 体の偽の SHIORI で、宛先のある台本・`OnCommunicate`・宛先のある返事・2 回目の `OnCommunicate`・宛先の無い返事で終わるまでの 1 本の会話を確かめる。
2. The 決定論のテスト shall 中断・置き換え・選択肢のある台本・`\-` で終わる台本・宛先が居ない・`sstp.allowcommunicate,0`・SHIORI/2.x の相手・受け付けられない席・同じ本体側名の 2 体・隠れているゴーストの各場合と、`otherghostname` の起動・呼び出し・切り替え・終了・「すべて終了」・本体側名の変更・遅らせた通知の各場合を確かめる。
3. When 実装を始める, the 開発者 shall 「決めたこと」のうち SSP で測れるものと、受け手がパッシブモード・インダクションモードの間の扱いを測り、違った要件を実装の前に直す。
4. When 実装が済む, the 開発者 shall ポストとクローディアを areka に並べ、ポストのメニューから始めた会話が往復し、クローディアの返事で終わることを実機で確かめる（決め 1）。
5. When 実装が済む, the 網羅台帳 shall `OnCommunicate`・`otherghostname` と応答の `Reference0`・`Reference1～`・`Marker`・`MarkerSend` と `sstp.allowcommunicate` の行の状態を実際の対応に合わせ、`OnCommunicate` の行には利用者の入力欄からの分が未対応かどうかも書く。
6. When 実装が済む, the 網羅台帳 shall `OnOtherGhostTalk` の行の「`communicate` は出どころが無く入らない」という記述を、ゴーストからのコミュニケートで入るという記述に改める。
7. When 実装が済む, the `doc/compat-architecture.md` shall 正典に無く areka が決めた所（「決めたこと」の表）を、根拠と、SSP で測ったかどうかを添えて書く。

### Requirement 9: バルーンのマーカーに文字列を出す
**Objective:** As a ゴーストの作者, I want 応答に書いた短い文字列をバルーンのマーカーに出したい, so that 誰からの話しかけか、何の話かを、台詞の本文と分けて見せられる

#### Acceptance Criteria
1. When SHIORI が台本と一緒に空でない `Marker` を返す, the areka shall その台本を再生し始めるときに、その文字列をそのゴーストのバルーンのマーカーに出す。
2. When 宛先のある台本の応答に空でない `MarkerSend` が在り、受け手が `OnCommunicate` に台本を返す, the areka shall その返事を再生し始めるときに、`MarkerSend` の文字列を受け手のバルーンのマーカーに出す。
3. When `MarkerSend` の無い `OnCommunicate` に受け手が台本を返す, the areka shall その返事を再生し始めるときに、`from ` に送り手の本体側名を続けた文字列を受け手のバルーンのマーカーに出す。送り手に本体側名が無ければ何も出さない（決め 13）。
4. When 受け手の返事の応答に空でない `Marker` が在る, the areka shall `MarkerSend` と送り手の名前の代わりに、`Marker` の文字列を出す（決め 14）。
5. If 応答に宛先が無い、または要件 2・4・6 で `OnCommunicate` を送らない, the areka shall `MarkerSend` を使わない。
6. The areka shall 要件 9.1〜9.4 の文字列を次の台詞が始まるまで出す。`Marker` と `MarkerSend` の文字列は `\![set,balloonmarker]` の字より優先し、`from 送り手の本体側名` は `\![set,balloonmarker]` の字が在ればそれに譲る（決め 15・正典 12）。
7. The areka shall 資源の問い合わせ・[NOTIFY]・`OnTranslate` への応答の `Marker` と `MarkerSend` を使わない。
8. The areka shall `Marker` も `MarkerSend` も無い、コミュニケートでない台詞のマーカーを、`balloon-markers` の動きから変えない。

### Requirement 10: SHIORI/2.x の相手とのコミュニケートを、測ってから足す
**Objective:** As a SHIORI/2.x のゴーストの利用者, I want 古い規格のゴーストも会話に加わってほしい, so that 手元のゴーストの組み合わせを選ばずに掛け合いを楽しめる

#### Acceptance Criteria
1. When 実装を始める, the 開発者 shall SSP と SHIORI/2.x のゴーストで、応答の宛先の見出し（`To` など）・`OnCommunicate` に当たる要求・`OtherGhostName` の通知・返事の続き方と打ち切り方を測り、要求と応答の全文を `research.md` に残す。
2. When 測りが終わる, the 開発者 shall 2.x の分の要件・設計・タスクをまとめ、本 spec で続けるか別の spec に分けるかを決めて承認してから、2.x の分の実装を始める。
3. If 測っても書き方が決まらない, the 開発者 shall 2.x の分の実装を始めずに止め、分かった事と分からない事を開発者に報告する。
4. The 本 spec shall 要件 10.2 の決定が済むまで完了とせず、本 spec で続けると決めたら 2.x の分を実装し終えるまで完了としない。別の spec に分けると決めたら、その spec の brief が在ることを完了の条件に加える。

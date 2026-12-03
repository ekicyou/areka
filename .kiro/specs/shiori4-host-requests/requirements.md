# Requirements Document

> 本文の実物の確認は **2026-12-03・本ブランチ**（main `85f5cd9c`）のもの。コードは「何の定義か」（型名・関数名＋ファイルパス）で指し、行番号では指さない。
> SHIORI とベースウェアが交わす語（`getproperty`・`setproperty`・post の `SEND`／`NOTIFY`・`OnHostComplete`・`Reason`）の正本は上流 `ekicyou/shiori4` の `doc/host-protocol.md`（以下「host-protocol」）。SSTP・SHIORI/3.0・プロパティシステムの語の意味は ukadoc。本書はそれらを写さず、章の番号で参照する。
> 範囲は `brief.md` のとおり、`shiori4-api`（着地済み）→ **本 spec** → `shiori4-com-retire` の 2 本目。
> brief と正本だけでは決まらなかった所は、2026-12-03 の要件討議で決めた。決めは末尾の「確定事項」にまとめてある。

## Project Description (Input)

- **誰が困っているか**: SHIORI からベースウェアへ問い合わせたいゴーストの作者（プロパティの読み書き・台本の再生・イベントの依頼）。たとえば、裏のスレッドで通信を終えた SHIORI が「今のトークを切らずに、終わったら結果をしゃべらせたい」とき。
- **今どうなっているか**: `shiori4-api` で v4 の SHIORI からの問い合わせ・post・log は親（areka の本体）まで届くようになったが、本体の受け側は既定の断りのまま（問い合わせは 400＋`Reason: forbidden`、post は警告を残して捨てる、log だけ記録に出る）。再生を待たせる列は areka のどこにも無く、トークの枠は 1 つで、外からの台本は必ず割り込む。
- **何を変えるか**: 本体の受け側の中身を書く。`getproperty`／`setproperty` は、台本の指令や MCP と同じ名前の解決と許可の判定を通す。post の `SEND`／`NOTIFY` は「同じプロセスからの SSTP」として、MCP の `sakurascript`／`raise_event` と同じ入口と安全度の扱いを通す。`SEND` は既定で割り込み、`Option: nobreak` のときだけ今のトークが終わるまで待つ。そのための待ちの列を作る。`Tag` 付きの post の結果は、再生が終わった時に `OnHostComplete` で返す。詳細は `brief.md`。

## Introduction

本 spec は、v4 の SHIORI からベースウェアへの 3 つの口（同期の問い合わせ・post・log）に **areka の本体が答える中身**を入れる。

| SHIORI がすること | areka の今 | 本 spec の後 |
|---|---|---|
| `getproperty` でプロパティを読む | 400＋`Reason: forbidden` | 値が在れば 200＋`Value`、無ければ 204 |
| `setproperty` でプロパティを書く | 400＋`Reason: forbidden` | 書ければ 204、書けない名前は 400＋`Reason: forbidden` |
| post の `SEND` で台本を再生させる | 警告を残して捨てる | 既定は今のトークに割り込んで再生。`Option: nobreak` なら今のトークの終わりまで待つ |
| post の `NOTIFY` でイベントを起こさせる | 警告を残して捨てる | そのイベントを同じ SHIORI に送り、応答の台本を再生する |
| post に `Tag` を付けて結果を知る | 何も返らない | `OnHostComplete` がちょうど 1 つ返る（`completed`／`interrupted`／204／400） |
| log | 記録に出る | 変えない |

### 具体例

1. SHIORI がトークの途中で `Command: SEND`・`Script: \0\s[0]お知らせです。\e`・`Tag: 7` を post する → 今のトークは切られ、お知らせが流れる。最後まで流れたら、SHIORI に `OnHostComplete`（`Tag: 7`・`Status: 200`・`Reference0: SEND`・`Reference1: completed`）が届く。
2. 同じ post に `Option: nobreak` を付ける → 今のトークは最後まで流れ、その後にお知らせが流れる。待っている間に利用者がゴーストを切り替えたら、お知らせは流れず、`OnGhostChanging` より前に `OnHostComplete`（`Status: 204`）が届く。
3. `Tag: 7` の SEND のトークの途中で、SHIORI が別の SEND を post する → `Tag: 7` の `OnHostComplete` は `Reference1: interrupted` を運ぶ。SHIORI がそれに台本を返しても、割り込んだ側のトークは切られず、その台本は後ろで待つ。

### 今ある土台

- **受け側の口**: `HostRequestSink`（`crates/areka-shiori-client/src/host_sink.rs`・`request`／`post`／`log`）と既定の `RejectingHostSink`。口の約束（SHIORI を待つ者を待たない・`post`／`log` はすぐ戻る・入れ子で呼ばれうる）と、運びの順の約束は `shiori4-api` の設計にある。
- **名前で読み書きする道**: 書きは `Kvs::set` と結果の 4 区分 `WriteOutcome`（`crates/areka-sylphya/src/kvs.rs`）・鍵の表 `rule_of`（`keytable.rs`）。読みは `SylphyaReader::resolve_dotted_str`（`reader.rs`）。
- **外からの台本とイベントの入口**: `on_send`・`on_notify`・`on_notify_reply`・受け付けの判定 `accepts`（`crates/areka-kanade/src/schedule/sstp.rs`）。出どころの札は `ScriptOrigin::MCP_SEND`（`internal`・`local`）・`MCP_NOTIFY`（`external,sstp`・`local`）（`crates/areka-talk/src/origin.rs`）。
- **無いもの**: 再生を待たせる列・再生の終わりを依頼の主へ知らせる道・`OnHostComplete`（コードに 0 件）。

## Boundary Context

- **In scope**:
  - v4 の SHIORI からの `getproperty`／`setproperty` に、ほかの入口（台本の指令・MCP）と同じ解決と判定で答えること。
  - post の `SEND`／`NOTIFY` を読み、MCP と同じ入口と安全度の扱いで再生・送出すること。`Option` の `nobreak`・`notranslate`・`strict` を読むこと。
  - 再生を待たせる列（`nobreak` の SEND・`nobreak` の NOTIFY の応答・`OnHostComplete` の応答）と、その並びの決まり。
  - `Tag` 付きの post の結果を `OnHostComplete` で返すこと（出す時・中身・終了や切り替えとの順）。
  - post から起きた要求に付ける `SenderType`・`SecurityLevel`。
  - 断った・捨てた・失敗したことを記録に残すこと。
- **Out of scope**:
  - host-protocol の語と SHIORI4 の ABI を決めること（正本は shiori4）。
  - SHIORI の読み込み・helper・親と helper の間の運び・受け側の口の形（`shiori4-api`・着地済み）。
  - COM の面と同じプロセスで読む試験用の道の撤去、その道への受け側の結線（`shiori4-com-retire`）。
  - SSTP の受け口そのもの（`sstp-receive`）。
  - 台本の指令によるプロパティの読み書き（着地済みの `property-query-channels`）と、名前ごとの書ける・書けないの決め（鍵の表）を変えること。
  - 32bit の SHIORI/3.0 の DLL からのプロパティの読み取り（`property-ipc-transport`）。SHIORI/3.0 と v3 互換モードの SHIORI は問い合わせ・post の口を持たない。
  - `\t`（タイムクリティカルセクション）そのものの実装（`sakura-time-critical`）。
  - pasta を v4 に対応させること・SSP を動かして挙動を確かめること。
  - MCP の `sakurascript`／`raise_event` に待つ指定（`nobreak`）を足すこと。
  - 台本の `\![raise]` そのものと、それで起きたイベントに付ける `SenderType`（`sakura-raise-directive`。areka にまだ無い）。
  - `\x` の待ち（`talk-fast-forward`。areka にまだ無い）。
- **Adjacent expectations**:
  - `sstp-receive` は、後で同じ待ちの列に SSTP の `nobreak` を乗せる。本 spec は列の決まりを「誰が入れたか」に依らない形で定める。
  - `sakura-time-critical` が `\t` を入れるとき、post の SEND は `\t` の中でも割り込める（host-protocol 5.2）。本 spec は `\t` を扱わないが、この決まりを後の spec へ申し送る。
  - `shiori4-com-retire`・`multi-ghost-runtime`・`ghost-call` は同じファイルに触るので、本 spec の着地の後に走る。
  - `sakura-raise-directive` が `\![raise]` を入れるとき、post の `SEND` の台本の中の `\![raise]` で起きたイベントには `SenderType: internal,raise`・`SecurityLevel: local` を付ける。本 spec は台本の出どころを再生の層まで運ぶ所までを受け持つ。
  - `talk-fast-forward` が `\x` の待ちを入れるとき、`\x` で待っているトークは「まだ終わっていない」（列は進まず、完了も出ない）。
  - 同じウェーブの約束: 本 spec は `Cargo.lock` に触らない。

## Requirements

### Requirement 1: `getproperty` でプロパティを読める
**Objective:** As a ゴーストの作者, I want v4 の SHIORI から台本を通さずにベースウェアのプロパティを読めること, so that 応答を組み立てている最中に、今の値を見て台本を決められる

#### Acceptance Criteria
1. When v4 の SHIORI が `ID: getproperty` と `Reference0: <名前>` の問い合わせを出し、その名前のプロパティが在るとき, the areka shall 200 と `Value: <値>` で答える。
2. When 問い合わせの名前のプロパティが無いとき, the areka shall 204 で答える（断りの 400 と分ける）。
3. The areka shall `getproperty` の名前の解決を、台本の `\![get,property]` と MCP の `get_property` が同じ名前を読むときと同じ結果にする（問い合わせた SHIORI のゴーストを尋ねた主として解く）。
4. The areka shall `getproperty` の名前の大文字小文字を区別せずに読む（host-protocol 3.4）。畳むのは半角の英字だけで、ほかの入口と同じ 1 つの畳みを通す。
5. When 値が CR・LF を含むとき, the areka shall それらを取り除いた値を返す（host-protocol 3.5）。
6. If `getproperty` の問い合わせに `Reference0` が無いとき, the areka shall 400（`Reason` 無し）で答える。
7. The areka shall `getproperty` で読むことを断る名前を新しく作らない（ほかの入口で読める名前は読める）。
8. If `getproperty` の名前が書式として読めないとき, the areka shall ほかの入口と同じく「無い」として 204 で答え、警告として記録に残す（`getproperty` だけの書式の検査を持たない）。

### Requirement 2: `setproperty` でプロパティを書ける
**Objective:** As a ゴーストの作者, I want v4 の SHIORI から台本を通さずにプロパティを書けること, so that 台本の指令を再生させずに設定を変えられる

#### Acceptance Criteria
1. When v4 の SHIORI が `ID: setproperty`・`Reference0: <名前>`・`Reference1: <値>` の問い合わせを出し、その名前が名前で書ける鍵のとき, the areka shall 値を書いて 204 で答える。
2. The areka shall `setproperty` の書ける・書けないの判定と書き先を、台本の `\![set,property]` と MCP の `set_property` と同じ 1 つの判定で決め、`setproperty` だけの許可の表を持たない。書く層は、台本の `\![set,property]` と同じゴーストの層とする（層を言う語を足さない）。
3. If 名前が名前で書けない鍵（読めない名前を含む）のとき, the areka shall 書かずに 400＋`Reason: forbidden` で答える。
4. If 書こうとして書けなかった（覚える値の保存の失敗など、areka の中の失敗）とき, the areka shall 500 で答え、エラーとして記録に残す。
5. If 読み取りだけの走りのために書き込みを控えたとき, the areka shall 書かずに 400＋`Reason: forbidden` で答え、控えたことを記録に残す。
6. If `setproperty` の問い合わせに `Reference0` または `Reference1` が無いとき, the areka shall 400（`Reason` 無し）で答える。`Reference1` が在って値が空のときは、空の値の書き込みとして 1〜5 に従う。
7. When `setproperty` が 204 で答えた後に同じ名前を読むとき, the areka shall どの入口（`getproperty`・`\![get,property]`・MCP の `get_property`）からも書いた値を返す。

### Requirement 3: 問い合わせに答える間の決まり
**Objective:** As a ゴーストの作者, I want 問い合わせがいつも決まった形で、SHIORI を止めずに返ること, so that 応答を見分けて書け、問い合わせで SHIORI が固まらない

#### Acceptance Criteria
1. If 問い合わせの `ID` が `getproperty`・`setproperty` のどちらでもない（0.0.1 の `property` を含む）、または `ID` が無いとき, the areka shall 400（`Reason` 無し）で答える。
2. The areka shall 問い合わせに答える間に、その SHIORI へ新しい要求を送らず、その SHIORI の応答を待たない（SHIORI は呼び出しの中に居て、呼び返しは禁じられている）。
3. If areka の中の事情で答えを作れないとき, the areka shall 500 で答える（SHIORI の誤りの 400 と分ける）。
4. While ゴーストの起動の途中（SHIORI の load の中）・終了や切り替えの途中に問い合わせが来たとき, the areka shall その時点で読める値・書ける鍵について Requirement 1・2 のとおり答え、答えを作れなければ 500 で答える。
5. The areka shall 問い合わせを断った・失敗したとき、その `ID`・名前・結果を記録に残す（値は残さない）。

### Requirement 4: post を読んで受け付ける
**Objective:** As a ゴーストの作者, I want post を SSTP と同じ語で書けること, so that SSTP を知っていれば新しい語を覚えずに使える

#### Acceptance Criteria
1. When v4 の SHIORI が post を出したとき, the areka shall `Command` の値で `SEND` か `NOTIFY` かを決め、`SEND` は `Script`、`NOTIFY` は `Event` と `Reference*` を読む。
2. The areka shall post の宛先を、post した SHIORI のゴーストに固定し、SSTP の宛先の指定（`IfGhost`・`Ghost` など）と `Sender`・`Charset` を読まない。
3. The areka shall `Option` の値をカンマ区切りで読み、`nobreak`・`notranslate`・`strict` を ukadoc の SSTP のとおりに効かせ、`nodescript` とそれ以外の語（ukadoc の `notify` を含む）を無視する。
4. If `Command` が無い、`SEND`・`NOTIFY` のどちらでもない、`SEND` に `Script` が無い、`NOTIFY` に `Event` が無い、または `NOTIFY` のイベント名か Reference が MCP の `raise_event` と同じ検査を破っているとき, the areka shall その post を不正として何も再生も送出もせず、警告として記録に残す（`Tag` 付きなら Requirement 9 の 400）。
5. The areka shall `SEND` の post が `Event` を、`NOTIFY` の post が `Script` を併せて持っていても、それを読まない（ukadoc の SSTP の「イベントが台本を返さなければ `Script` へ戻る」は行わない）。
6. The areka shall `NOTIFY` のイベント名に制限を掛けない（台本の `\![raise]` と同じ）。安全上の理由で断るときの形は 400＋`Reason: forbidden` とし、本 spec では断るイベント名を置かない。
7. The areka shall post を受け取った所で、再生の終わりや SHIORI の応答を待たずにすぐ戻る（SHIORI のスレッドと、次の post の受け取りを止めない）。
8. The areka shall post を SHIORI が出した順に扱う。
9. The areka shall `NOTIFY` の `Reference*` を番号 0〜999 の範囲で読み、範囲の外の番号の行は読まずに警告として記録に残す（その post は断らない）。

### Requirement 5: post の `SEND` の台本を再生する
**Objective:** As a ゴーストの作者, I want SHIORI のイベントの応答を待たずに、好きな時に台本を再生させられること, so that 裏の仕事の結果を、イベントに頼らずにしゃべらせられる

#### Acceptance Criteria
1. When `Option: nobreak` の無い `SEND` の post を受け付けたとき, the areka shall 今流れているトークに割り込んで、その台本を新しいトークとして再生する（MCP の `sakurascript` と同じ入口・同じ割り込み方）。
2. The areka shall post の `SEND` の割り込みの強さを Owned SSTP と同じにする（選択肢の最中・利用者の中断を封じたトークの最中でも置き換える＝今の MCP の `sakurascript` と同じ）。
3. When `Option: nobreak` の `SEND` の post を受け付けたとき, the areka shall 今のトークに割り込まず、Requirement 7 の待ちの列の決まりで再生する。
4. The areka shall post の `SEND` の台本の安全度を、新しい規則を作らずに MCP の `sakurascript` の台本と同じ扱い（`SecurityLevel` は `local`）にする。
5. Where post が `Option: strict` を持つとき, the areka shall その台本を MCP の `sakurascript` の strict と同じ扱いで再生する。
6. Where post が `Option: notranslate` を持つとき, the areka shall その台本を翻訳のイベント（`OnTranslate`）に通さずに再生する。持たないときは MCP の `sakurascript` と同じく翻訳に通す。
7. When `Script` の値が CR・LF・NUL を含む、または空であるとき, the areka shall MCP の `sakurascript` が同じ台本を受けたときと同じ扱いにする。
8. If `Option: nobreak` の無い `SEND` を受け付けた時に、ゴーストが台本を受けられない状態（起動の手順の途中・終了や切り替えの手順の途中）であるとき, the areka shall その台本を再生せずに捨て、記録に残す（`Tag` 付きなら Requirement 9 の 204）。

### Requirement 6: post の `NOTIFY` でイベントを起こす
**Objective:** As a ゴーストの作者, I want SHIORI の裏のスレッドから自分へイベントを起こせること, so that 裏の仕事の結果を、SHIORI のスレッドのイベントとして安全に受け取れる

#### Acceptance Criteria
1. When `NOTIFY` の post を受け付けたとき, the areka shall `Event` の名前と `Reference*` をそのまま載せたイベントを、post した SHIORI へ送る（`Option: nobreak` が在ってもイベントの送出は待たせない）。
2. When そのイベントに SHIORI が空でない台本を返し、post に `Option: nobreak` が無いとき, the areka shall 今のトークに割り込んでその台本を再生する（MCP の `raise_event` の応答と同じ入口・同じ割り込み方）。
3. When そのイベントに SHIORI が空でない台本を返し、post に `Option: nobreak` が在るとき, the areka shall その台本を今のトークに割り込ませず、Requirement 7 の待ちの列の決まりで再生する（host-protocol 5.6）。
4. When そのイベントに SHIORI が台本を返さない（204・空・エラー応答）とき, the areka shall 何も再生せず、今のトークを続ける。
5. The areka shall `Option: strict`・`Option: notranslate` を、応答の台本に Requirement 5 の 5・6 と同じに効かせる。
6. If `NOTIFY` を受け付けた時に、ゴーストがイベントを受けられない状態（起動の手順の途中・終了や切り替えの手順の途中）であるとき, the areka shall そのイベントを送らずに捨て、記録に残す（`Tag` 付きなら Requirement 9 の 204）。

### Requirement 7: 再生を待たせる列
**Objective:** As a ゴーストの作者, I want 「今のトークを切らずに、終わったら再生する」が決まった順で起きること, so that 裏の仕事の知らせが、会話を壊さずに 1 つも失われず順に流れる

待ちの列に入る台本（以下「待つ台本」）は次の 3 つである。⒜ `Option: nobreak` の `SEND` の台本。⒝ `Option: nobreak` の `NOTIFY` で起こしたイベントの応答の台本。⒞ `OnHostComplete` の応答の台本（Requirement 9 の 9）。

#### Acceptance Criteria
1. When 待つ台本が来た時に、流れているトークが無く、列に先に待つ台本も無いとき, the areka shall その台本をすぐ新しいトークとして再生する。
2. When 待つ台本が来た時に、トークが流れている、または列に先に待つ台本が在るとき, the areka shall 今のトークを切らずに、その台本を列の最後に置く。
3. The areka shall 列の順を、列に入った順にする。入る時は、⒜ は post を受け付けた時、⒝・⒞ は SHIORI の応答を受け取った時とする。
4. When 流れているトークが終わったとき（最後まで流れた・利用者が中断した、のどちらでも）, the areka shall 列の先頭の台本を 1 つ取り出し、新しいトークとして再生する。
5. When 列に待つ台本が在る間に、割り込む台本（`nobreak` の無い `SEND`・`nobreak` の無い `NOTIFY` の応答・通常のイベントの応答・MCP の `sakurascript`／`raise_event`）が来たとき, the areka shall 今どおり今のトークを置き換えて割り込む台本を再生し、列の中身と順を変えず、割り込んだトークが終わった後に列の先頭から続ける。
6. The areka shall 列から取り出して再生を始めたトークを、ほかのトークと同じに扱う（割り込まれうる・利用者が中断できる）。途中で切られたトークを列へ戻さず、もう一度は再生しない。
7. The areka shall 列に待つ台本が在ることを理由に、通常のイベントの送出と、その応答の再生を遅らせない。今のトークを置き換えない応答（`OnSecondChange` など）の扱いも変えない。
8. When 終了・ゴーストの切り替え・SHIORI の降ろしの手順が始まったとき, the areka shall 列に待つ台本を全部、再生せずに捨てる。その後に届いた待つ台本も捨てる。
9. While ゴーストの起動の手順の途中（起動の挨拶のトークが終わるまで）であるとき, the areka shall ⒜ の台本を捨てずに列に置き、起動の挨拶のトークが終わった後に再生する。
10. The areka shall 列に置ける台本の数に上限を置かない。
11. The areka shall 待つ台本を列に置いた・列から再生を始めた・捨てた、のそれぞれを記録に残す（捨てたときは理由と件数）。

### Requirement 8: 切られた側への知らせ
**Objective:** As a ゴーストの作者, I want 自分の台本が切られたときに届く知らせが、切った相手で決まっていること, so that 利用者の中断と、自分の依頼による割り込みを取り違えない

#### Acceptance Criteria
1. When post の `SEND`・`NOTIFY` の応答の台本が、流れているトークに割り込んだとき, the areka shall 切られた側のために `OnBalloonBreak` を出さない（ukadoc の `OnBalloonBreak` は SSTP 以外で切られた時のイベント。host-protocol 5.5）。
2. When 通常のイベントの応答として流れていたトークが、post の台本に切られたとき, the areka shall 切られたことを SHIORI へ何も知らせない。
3. When `Tag` 付きの `SEND` から始まったトークが途中で切られたとき, the areka shall その post の `OnHostComplete` で `Reference1: interrupted` を知らせる（Requirement 9）。
4. When 利用者がトークを中断したとき, the areka shall 今どおり `OnBalloonBreak` を出す。そのトークが `Tag` 付きの `SEND` から始まったものなら、`OnBalloonBreak` と、その post の `OnHostComplete`（200＋`Reference1: interrupted`）の両方を、この順で出す。`OnBalloonBreak` の応答の台本は今どおりすぐ再生し、`OnHostComplete` の応答の台本は Requirement 9 の 9 のとおり列で待たせ、どちらも失わない。
5. When 利用者の中断で `OnBalloonBreak` を出さない場面（終了の要求を控えている間など）であるとき, the areka shall それでも `Tag` 付きの `SEND` のトークの `OnHostComplete` を出す。

### Requirement 9: `Tag` 付きの post の結果を `OnHostComplete` で返す
**Objective:** As a ゴーストの作者, I want 依頼した台本が最後まで流れたか・切られたか・流れなかったかを知れること, so that 続きの台本を出す・やり直す・あきらめる、を SHIORI の側で決められる

#### Acceptance Criteria
1. The areka shall `Tag` 付きの post 1 つにつき、`OnHostComplete` をちょうど 1 つ、post した SHIORI へ送る（2 つ送らない。送れずに終わる場合は Requirement 10 の 4 だけ）。`Tag` の無い post には送らない。
2. The areka shall `OnHostComplete` に、host-protocol 6.2 のヘッダ（`ID: OnHostComplete`・post の `Tag` を一字も変えない `Tag`・結果のステータスコードの `Status`・post の `Command` の値の `Reference0`）を付け、ベースウェアの状態を表す `Status` を付けない。
3. When `Tag` 付きの `SEND` の台本が最後まで再生されたとき, the areka shall 再生が終わった時に、`Status: 200`・`Reference1: completed` の `OnHostComplete` を送る。
4. When `Tag` 付きの `SEND` から始まったトークが、再生の途中で切られたとき（別の台本の割り込み・通常のイベントの応答による置き換え・利用者の中断・終了や切り替え、のどれでも）, the areka shall 切られた時に、`Status: 200`・`Reference1: interrupted` の `OnHostComplete` を送る。
5. When `Tag` 付きの `SEND` の台本を一度も再生せずに捨てたとき（列で待つ間の終了・切り替え、台本を受けられない状態）, the areka shall `Status: 204`・`Reference1` 無しの `OnHostComplete` を送る。204 と `interrupted` の分かれ目は、その台本のトークの再生を始めたかどうかとする（始めた後に切られたら、画面に出る前でも 4 の `interrupted`）。
6. When `Tag` 付きの `NOTIFY` のイベントに SHIORI が答えたとき（台本を返したかどうかに依らない）, the areka shall 応答の台本の再生の終わりを待たずに、`Status: 200`・`Reference1` 無しの `OnHostComplete` を送る。イベントを送らずに捨てたときは `Status: 204` を送る。
7. If `Tag` 付きの `NOTIFY` のイベントの SHIORI との往復が失敗したとき, the areka shall `Status: 500` の `OnHostComplete` を送る（送れなければ Requirement 10 の 4）。
8. If `Tag` 付きの post が不正（Requirement 4 の 4）であるとき, the areka shall `Status: 400`（`Reason` 無し）の `OnHostComplete` を送る。安全上の理由で断ったときは `Status: 400` に `Reason: forbidden` を付ける。`Command` が無い post の `Reference0` は空の値とする。
9. When SHIORI が `OnHostComplete` に空でない台本を返したとき, the areka shall その台本を今のトークに割り込ませず、Requirement 7 の待ちの列の決まりで再生する（`interrupted` の知らせへの応答が、割り込んだ側のトークを置き換えないため。host-protocol 6.5）。台本を返さないときは何も再生しない。
10. The areka shall `OnHostComplete` を応答の要る要求（request）として送る。
11. The areka shall `Tag` のヘッダが在って値が空の post を、`Tag` 付きの post として扱う。

### Requirement 10: 完了の知らせの順と、終了・切り替えとの前後
**Objective:** As a ゴーストの作者, I want 完了の知らせが決まった順で、終了のイベントより前に届くこと, so that 終了の処理に入る前に、出した依頼の後始末を済ませられる

#### Acceptance Criteria
1. The areka shall `OnHostComplete` を、結果が決まった順に 1 つずつ SHIORI へ送る。
2. The areka shall `OnHostComplete` を送るために、流れているトークの再生も、列の次の台本の再生の開始も待たせない（`interrupted` の知らせは、割り込んだトークの再生中に SHIORI へ届く）。
3. When 終了・ゴーストの切り替えの手順が始まったとき, the areka shall 列で捨てた `Tag` 付きの post の `OnHostComplete`（204）と、その時に流れていた `Tag` 付きの `SEND` のトークの `OnHostComplete`（200＋`interrupted`）を、終了のイベント（`OnClose`・`OnGhostChanging` など）より前に SHIORI へ送る。
4. If SHIORI を降ろす手順が始まっていて `OnHostComplete` を送れない、または SHIORI との往復が失敗したとき, the areka shall 送り直さず、送れなかった `Tag` の件数を記録に残す（host-protocol 6.8）。
5. When SHIORI を降ろした後・読み直した後に、前の SHIORI が出した post の結果が決まったとき, the areka shall その `OnHostComplete` を新しい SHIORI へ送らない。
6. When 終了・切り替えの手順の途中に届いた `OnHostComplete` の応答の台本が在るとき, the areka shall それを再生せずに捨てる。

### Requirement 11: post から起きた要求に付けるヘッダ
**Objective:** As a ゴーストの作者, I want 自分の post から起きたイベントを、外から来たイベントと見分けられること, so that 自分の依頼は信用して扱い、外からの依頼とは分けて書ける

#### Acceptance Criteria
1. When post の `NOTIFY` で起こしたイベントを SHIORI へ送るとき, the areka shall `SenderType: internal` と `SecurityLevel: local` を付ける（MCP の `raise_event` が付ける `external,sstp` とは別にする）。
2. When `OnHostComplete` を SHIORI へ送るとき, the areka shall `SenderType: internal`・`SecurityLevel: local`・`SecurityOrigin: null` を付ける。
3. When post の `SEND`・`NOTIFY` の応答の台本を翻訳のイベントに通すとき, the areka shall その要求に、先頭の語が `internal` の `SenderType` と `SecurityLevel: local` を付ける。
4. The areka shall これらの要求を、ほかの要求と同じ共有の組み立て（必ず付ける 5 つのヘッダと並び）で作る。

### Requirement 12: log と記録
**Objective:** As a areka を動かして調べる人, I want SHIORI の log と、post・問い合わせの行方が記録で追えること, so that 「依頼したのに流れない」を記録だけで切り分けられる

#### Acceptance Criteria
1. When v4 の SHIORI が log を出したとき, the areka shall 今どおり、その段階（error・warn・info・debug）に合う段階で記録に出す。
2. The areka shall post ごとに、受け付けた・不正で断った・捨てた（理由つき）・再生を始めた・結果（`completed`／`interrupted`／204／400／500）を、どの post の話か（`Command` と `Tag` の有無）が分かる形で記録に残す。
3. The areka shall 記録を残さずに post を失う道を持たない。
4. The areka shall 台本の本文とプロパティの値を、info 以上の段階の記録に載せない。

### Requirement 13: 今ある動きを変えない
**Objective:** As a 今あるゴーストの利用者, I want この機能を使わないゴーストの動きが変わらないこと, so that 今のゴーストがそのまま動く

#### Acceptance Criteria
1. While SHIORI が post も問い合わせも出さないとき, the areka shall トークの再生・割り込み・イベントの送出の動きを、本 spec の前と同じにする（待ちの列は空のまま働かない）。
2. The areka shall MCP の `sakurascript`／`raise_event` の動き（必ず割り込む・結果の返し方・付ける `SenderType`）を変えない。
3. The areka shall SHIORI/3.0 の DLL と v3 互換モードの SHIORI のゴーストの動きを変えない（これらは問い合わせ・post の口を持たない）。
4. The areka shall 同じプロセスで SHIORI を読む試験用の道には、受け側をつながない（`shiori4-com-retire` が消す道）。
5. The areka shall 本 spec の順の約束（Requirement 7・9・10）を、実際の時間の経過に頼らない決定論の試験で確かめられる形にする。

## 確定事項（要件討議 2026-12-03）

brief と正本（host-protocol・ukadoc）だけでは決まらなかった所。開発者が全部を下の「決め」で承認した。

| 番号 | 論点 | 決め | 効く所 |
|---|---|---|---|
| Q1 | 列に入る台本の種類。brief は「`nobreak` の SEND」と「`OnHostComplete` の応答」の 2 つと書くが、host-protocol 5.6 は NOTIFY の応答にも「既定は割り込み・`nobreak` なら待つ」を当てはめる | 正本に合わせて 3 つ（`nobreak` の NOTIFY の応答を足す）。イベントの送出そのものは待たせない | 6.1・6.3・7 |
| Q2 | 「今のトークが終わった」「再生が終わった」の時点 | 台本を最後まで実行し終えた時（バルーンが閉じるのを待たない）。選択肢を出して待っているトーク・`\x` で待っているトークは、まだ終わっていない。利用者の中断でも「終わった」として列が進む | 7.4・9.3 |
| Q3 | 列に待つ台本が在る間に割り込む台本・通常のイベントの応答が来たときの列の扱い | 列は捨てずにそのまま残し、割り込んだトークの後に先頭から続ける。通常のイベントの応答は今どおり割り込む（列の後ろへ回さない） | 7.5・7.7 |
| Q4 | 起動の手順の途中（起動の挨拶が終わるまで）に来た post | `nobreak` の SEND は捨てずに待たせ、挨拶の後に再生する。`nobreak` の無い SEND と NOTIFY は、今の MCP と同じく受け付けずに捨てる（`Tag` 付きなら 204） | 5.8・6.6・7.9 |
| Q5 | 列の上限。暴走した SHIORI が `nobreak` の SEND を出し続けると列が伸び続ける | 上限を置かない（上限で断らない）。件数は記録で追える | 7.10 |
| Q6 | 利用者の中断で `OnBalloonBreak` と `OnHostComplete`（`interrupted`）の両方を出すときの順 | `OnBalloonBreak` が先、`OnHostComplete` が後。2 つの応答の台本はどちらも失わない（前者はすぐ再生・後者は列）。`OnBalloonBreak` を出さない場面でも `OnHostComplete` は出す | 8.4・8.5 |
| Q7 | 204（一度も再生しなかった）と 200＋`interrupted`（途中で切られた）の分かれ目。受け付けた後・翻訳のイベントの応答を待つ間に別の台本に置き換えられた場合 | **確認済み（ギャップ分析）**: 翻訳は受け付けと同じ処理の中で済むので「待つ間に置き換えられる」は起きない。分かれ目は「再生を始めたか」 | 9.4・9.5 |
| Q8 | `getproperty` の名前の大文字小文字。host-protocol 3.4 は区別しないと定めるが、ほかの入口（`\![get,property]`・MCP）の今の扱いは未確認 | **確認済み（ギャップ分析）**: どの入口も同じ畳み（半角の英字だけ）を通るので食い違いは無い | 1.3・1.4 |
| Q9 | 読み取りだけの走りで書き込みを控えたときの `setproperty` の答え（MCP は専用の文で答える） | 400＋`Reason: forbidden`（書かなかった＝204 にしない） | 2.5 |
| Q10 | ukadoc の SSTP の `Option: notify`（応答不要のイベントとして送る）。host-protocol 4.4 の表に無い | 知らない語として無視する | 4.3 |
| Q11 | `SEND` に `Event`、`NOTIFY` に `Script` が併せて在る post（ukadoc の SSTP は「イベントが台本を返さなければ `Script` へ戻る」）。host-protocol 4.2 は SEND＝`Script`・NOTIFY＝`Event` だけを定める | 併せて在る方は読まない | 4.5 |
| Q12 | 安全上の理由で断る `NOTIFY` のイベント名（`OnHostComplete` 自身・`OnClose` など）を置くか | 置かない（`\![raise]` と同じく制限なし）。断る形（400＋`Reason: forbidden`）だけ決めておく | 4.6・9.8 |
| Q13 | `Command` の無い `Tag` 付きの post の `OnHostComplete` の `Reference0` | 空の値 | 9.8 |
| Q14 | `Tag` のヘッダが在って値が空の post | `Tag` 付きとして扱う（空の `Tag` を返す） | 9.11 |
| Q15 | 終了・切り替えの時に流れていた `Tag` 付きの SEND のトークの完了（`interrupted`）を、終了のイベントより前に出すか（host-protocol 6.8 が定めるのは捨てた分の 204 だけ） | 前に出す（「ちょうど 1 つ」を守り、降ろす前に届ける） | 10.3 |
| Q16 | 起動の途中（SHIORI の load の中）の `getproperty`／`setproperty` | その時点で読める・書けるものについて普通に答える。特別な断りは作らない | 3.4 |
| G1 | `setproperty` の書く層（`setproperty` は層を言えない） | 台本の `\![set,property]` と同じゴーストの層 | 2.2 |
| G2 | 書式の読めない名前の `getproperty` | ほかの入口と同じく 204＋警告の記録（400 にしない） | 1.8 |
| G3 | 台本の `\![raise]` に付ける `internal,raise`（`\![raise]` は areka にまだ無い） | 本 spec の要件から外し、`sakura-raise-directive` へ申し送る | Boundary Context |

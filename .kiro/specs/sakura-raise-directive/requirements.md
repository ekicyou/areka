# Requirements Document

## Project Description (Input)
**誰が困っているか**: ゴーストの作者。台本の途中や末尾で自分の SHIORI にイベントを起こす正典のタグ `\![raise,イベント名,r0,r1,…]` で、1 つの台詞の後に次のイベントの台詞を続ける書き方をしている（wiki の作例の文書で里々 8 件・YAYA 2 件＝弱い代理の数）。SSP 向けの pasta のノベル（演劇）も、1 本の末尾を `\x\![raise,OnPlayNext]` の形で出す。

**今の状況**: areka では `\![raise,…]` が動かない。タグは読み飛ばされ、その先の台本が始まらない（黙って壊れる）。網羅台帳の行は `absent`・持ち主なし。兄弟の `\![notify,…]` も同じ。近い道は 2 つ在る（台本の `\![get,property,…]` が台本の受け口から運行の係へ頼んで SHIORI へ GET を送る道と、MCP の `raise_event` がイベント名と Reference の列を送る道）。台本の出どころ（安全度を含む）は再生の層まで届いている。

**何を変えるか**: `\![raise,イベント名,r0,r1,…]` を正典どおりに動かす。台本がタグに着いた時に、自分の SHIORI へそのイベントを送り、引数を Reference0 から順に載せる。返った台本はふつうの返事と同じに再生し（今の台本を置き換える）、何も返らなければ何も起きない。置き換えられた台本のまだ着いていない `\![raise]` は実行しない。外から来た台本の `\![raise]` は台本の安全度に従う。読めない形は、トークを止めずに記録する。許可したイベントの表は触らず、任意の名前を名前と Reference の検査だけで通す。正典のタグの意味は変えない。

## Introduction

本 spec は、areka（ベースウェア）で台本が自分の SHIORI にイベントを起こす正典のタグ `\![raise,イベント名,r0,r1,…]`（と、要件討議で決まれば兄弟の `\![notify,…]`）を受け持つ。areka の芯である「イベントを投げ、さくらスクリプトが返ったら再生する」輪を、台本の側から回す正典の道具であり、その輪の決まり（返事の台本は今の台本を置き換える）を変えずに載せる。

意味論は ukadoc を正典とする。

- ukadoc（`\![raise,イベント名,r0,r1,r2...]`・https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-raise-r0-r1-r2 ）: 「イベントを実行する。第3引数以降はReference0以降に順番に格納される。」
- ukadoc（`\![notify,イベント名,r0,r1,r2...]`）: raise と同じで、違いは返した値が反映されないことだけ。
- ukadoc（SHIORI/3.0 の request の `SenderType`）: `raise` は「`\![raise]`タグによって起こされたイベント」。`SecurityLevel` は `SenderType` の internal／external とは別の概念。
- ukadoc（`\t`）: `\t` を途中で解きたいときは `\![raise,イベント名]` で一旦スクリプトを終わらせて別のイベントを起こす、と書く（台本の途中の `\![raise]` の後ろの扱いの手がかり。要件討議の議題 2）。

ukadoc で読めない点（台本の途中の `\![raise]` の後ろが続くか・返事が届くまでの見え方・外から来た台本の `\![raise]` に付く札・起動の挨拶の間の扱い）は areka が決め、`doc/COMPAT_ARCHITECTURE.md` §8 に行として残す。brief の決まりにより、これらは議題にする前に SSP の MCP で測った（2026-12-07・結果は `research.md` 9 節）。

**仮置きの印**: brief から決まらない点は、受け入れ基準の頭に **［仮置き Qn］** を付けて推定で書いた。n は末尾の「要件討議へ持ち越す点」の番号に対応する。

## Boundary Context

- **In scope**:
  - 台本の `\![raise,イベント名,r0,r1,…]` の受け取りと、自分の SHIORI へのイベントの送出（Reference0 からの引数・書かれた名前のまま）。
  - 返った台本の再生（ふつうの返事と同じ置き換え）と、置き換えられた台本のまだ着いていない `\![raise]` を送らないこと。
  - 送るイベントに付ける出どころの札（`SenderType: internal,raise`・台本の安全度に従う `SecurityLevel`）。v4 の SHIORI の post の `SEND` の台本の中の `\![raise]` を含む（`shiori4-host-requests` からの申し送り）。
  - 外から来た台本（MCP など）の `\![raise]` の扱いと、`\![raise]` を通して台本の安全度が上がらないこと。
  - 読めない形（イベント名が無い・空・改行や NUL を含む）と送れない場面の記録（トークを止めない・メッセージボックスを出さない）。
  - ［仮置き Q1］兄弟の `\![notify,イベント名,r0,r1,…]`（返事を使わない形）。
  - `check_script` の命令の表と見本・網羅台帳（`sakura-script.toml` の `\![raise,…]` の行〔と `\![notify,…]` の行〕）・`doc/COMPAT_ARCHITECTURE.md` §8 の行・決定論のテスト。
- **Out of scope**:
  - `\![raiseother,…]`・`\![notifyother,…]`・`\![raiseplugin,…]`・`\![notifyplugin,…]`・`\![timerraise,…]`・`\![timernotify,…]` の系（どれも持ち主なし）。
  - `\![embed,…]`（`sakura-embed-directive`）。
  - ノベルの「続きを示すキューコマンド」（`\![play,next,…]`）・目印（`\![play,mark,…]`）・バックログ（pasta の取り決めを待つ受け口・`backlog-marks-rollback` ほか）。本 spec はそれらが後で同じ道を使えるよう、名前を書かれたまま送る道を用意するだけで、`play` の命令は足さない。
  - 許可したイベントの表（ベースウェアが自分で起こす固定名のイベントの表）の決まり。広げも縮めもしない。
  - 返った台本の再生の仕方（置き換え）の決まりそのもの。
  - MCP の `raise_event` の振る舞い（起動の挨拶の間に断る・付ける札）。
- **Adjacent expectations**:
  - `\![get,property,…]` と MCP の `raise_event` が使う、任意の名前の検査（名前が空でない・改行と NUL を含まない）と同じ検査で名前と Reference を確かめる。
  - 台本の出どころ（安全度を含む）は、すでに再生の層まで運ばれている（`shiori4-host-requests` の作り）。本 spec はそれを読んで札を決める。
  - pasta の取り決め（取り決めの版 1・依頼 01・06）: 正典の `\![raise,…]` に書いた名前を正典のまま送り、固定のイベント名（`OnPlayNext`・`OnPlayRollback` など）を areka に覚えさせず、正典の `\x`・`\![raise]` の意味を変えない。
  - `talk-fast-forward`（`\x` の待ち）: 末尾の `\x` の後ろの `\![raise]` は、`\x` の待ちが解けてから着く。
  - `script-impact-tiers`・`check-script-arg-checks`: `check_script` の表に `\![raise]` が知っている命令として載ることを前提にしてよい。

## Requirements

### Requirement 1: `\![raise]` で自分の SHIORI へイベントを送る
**Objective:** As a ゴーストの作者, I want 台本の `\![raise,イベント名,r0,…]` に着いた時に自分の SHIORI へそのイベントが届くこと, so that 1 つの台詞の後に次のイベントの台詞をつなぐ SSP 向けの書き方がそのまま動く

#### Acceptance Criteria
1. When 再生中の台本が `\![raise,イベント名,r0,r1,…]` に着いたとき, the areka shall その台本を再生しているゴーストの SHIORI へ、そのイベント名で返事を求める要求（GET）を 1 回送り、第 3 引数以降を Reference0 から順に載せる。
2. The areka shall イベント名を台本に書かれた綴りのまま送り、許可したイベントの表に無い名前も、`On` で始まらない名前も、そのことを理由に断らない。
3. The areka shall 特定のイベント名（`OnPlayNext` など）を特別な名前として扱わず、どの名前も同じ決まりで送る。
4. The areka shall 引数の区切りと逃がし（`"` で囲んだ引数の中の `,`・`""` で表す `"`）を正典のさくらスクリプトの決まりどおりに解き、`\![raise,OnTest,"100,2"]` の Reference0 を `100,2` にする。
5. The areka shall 台本に書かれた引数の数のまま Reference を載せ、空の引数も 1 つの Reference（空の文字列）として数える（SSP も同じ。`\![raise,OnX,a,,"b,c"]` は Reference0＝`a`・Reference1＝空・Reference2＝`b,c`）。
6. The areka shall 台本が `\![raise]` に着く前の部分（文字の表示・待ち・`\x` のクリック待ち）を済ませてからイベントを送り、着く前には送らない。
7. When 1 本の台本が 2 つ以上の `\![raise]` に着いたとき, the areka shall 着いた順にイベントを送る。
8. ［仮置き Q6］ When 台本が `\![raise]` に着いた後、そのイベントを送る前に、その台本が終わった・利用者の操作で打ち切られたとき, the areka shall 着いた `\![raise]` を取り消さずにそのイベントを送る。

### Requirement 2: 返った台本と、`\![raise]` の後ろの台本
**Objective:** As a ゴーストの作者, I want `\![raise]` で起こしたイベントの返事が、ふつうのイベントの返事と同じに再生されること, so that 正典どおりに話がつながり、areka だけの意味に振り回されない

#### Acceptance Criteria
1. When `\![raise]` で送ったイベントに SHIORI が空でない台本を返したとき, the areka shall それをふつうのイベントの返事と同じに再生する（再生中の台本があればそれを置き換え、終わっていれば新しいトークとして始める）。
2. When `\![raise]` で送ったイベントに SHIORI が台本を返さなかったとき（204・空の値）, the areka shall 新しく何も再生せず、`\![raise]` を含む台本の再生を止めない。
3. ［仮置き Q2］ While `\![raise]` で送ったイベントの返事がまだ再生に届いていない間, the areka shall `\![raise]` の後ろの台本を続けて再生し、返った台本が置き換えた時点で後ろを止める。
4. When `\![raise]` を含む台本が別の台本に置き換えられたとき, the areka shall その台本のまだ着いていない `\![raise]` のイベントを送らない。
5. The areka shall `\![raise]` に正典に無い意味を足さない（返事が届くまで話が続いていると扱う・返事を待つ印やクリック待ちを出す、をしない）。
6. If `\![raise]` で送ったイベントで SHIORI が失敗したとき, the areka shall ふつうのイベントで SHIORI が失敗したときと同じに扱い、`\![raise]` だけの特別な扱いを足さない。

### Requirement 3: 送るイベントの出どころの札
**Objective:** As a ゴーストの作者と SHIORI の作者, I want `\![raise]` で起きたイベントに正典どおりの札が付くこと, so that SHIORI が「台本のタグで起きたイベント」と出どころの安全度を見分けられる

#### Acceptance Criteria
1. The areka shall `\![raise]` で起きたイベントに `SenderType: internal,raise` を付ける（ukadoc の `SenderType` の `raise`）。
2. The areka shall `\![raise]` で起きたイベントの `SecurityLevel` を、`\![raise]` を含む台本の安全度のまま付ける（自分の SHIORI の返事の台本・v4 の SHIORI の post の `SEND` の台本・MCP の `sakurascript` の台本・MCP の `raise_event` の返事の台本は `local`、外から来たと扱う台本〔今は SHIORI の返事の `SecurityLevel: external` で下がった台本〕は `external`）。
3. When v4 の SHIORI が post の `SEND` で流した台本の中の `\![raise]` でイベントを送るとき, the areka shall `SenderType: internal,raise` と `SecurityLevel: local` を付ける。
4. The areka shall SHIORI の版ごとの今の札の書き方の決まり（2.x の SHIORI へは `SenderType` を書かない など）を変えず、`\![raise]` のイベントもその決まりで書く。
5. The areka shall `\![raise]` から返った台本の安全度を、`\![raise]` を含む台本の安全度より上げない（返事の `SecurityLevel` で下がることはある）。

### Requirement 4: 外から来た台本の `\![raise]`
**Objective:** As a 利用者, I want 外から来た台本が `\![raise]` を通して安全度の制限を逃れられないこと, so that 外からの台本がゴーストに自分の台本として振る舞わせられない

#### Acceptance Criteria
1. ［仮置き Q3］ While 再生中の台本が外から来たと扱う台本である間, when `\![raise]` に着いたとき, the areka shall それを断らずにイベントを送り、`SecurityLevel: external` を付けて SHIORI が判断できるようにする（ukadoc に `\![raise]` を外からの台本で無効とする記述は無い）。
2. When 外から来たと扱う台本の `\![raise]` から台本が返ったとき, the areka shall その台本を外から来たと扱う台本として再生する（台本の出どころで断るタグは、その台本の中でも断る）。

### Requirement 5: 読めない形と送れない場面
**Objective:** As a ゴーストの作者と areka の開発者, I want 読めない `\![raise]` や送れない場面で、トークが止まらず理由が記録に残ること, so that 失敗が黙って消えず、利用者の作業も止まらない

#### Acceptance Criteria
1. If `\![raise]` のイベント名が無い・空・空白だけのとき, the areka shall イベントを送らず、台本の再生を止めず、タグの中身と台本の出どころが分かる形で警告として記録する。
2. If `\![raise]` のイベント名か Reference に改行（CR・LF）か NUL が含まれるとき, the areka shall イベントを送らず、台本の再生を止めず、どの検査に掛かったかが分かる形で警告として記録する。
3. ［仮置き Q5］ While ゴーストの切り替えか終了が進んでいる間、またはゴーストの起動が済んでいない間, when `\![raise]` に着いたとき, the areka shall イベントを送らず、台本の再生を止めず、送らなかった理由を記録する。
4. ［仮置き Q4］ While 起動の挨拶（`OnBoot` などの返事）の台本を再生している間, when `\![raise]` に着いたとき, the areka shall それを断らずにイベントを送る（MCP の `raise_event` が起動の挨拶の間を断る決まりとは別にする）。
5. The areka shall 送れなかった・送らなかったことをメッセージボックスやダイアログで知らせない。
6. The areka shall `\![raise]` を送らなかったどの道でも、記録を 1 件以上残す（記録の無い失敗の道を作らない）。

### Requirement 6: `\![notify]`（返事を使わない兄弟）
**Objective:** As a ゴーストの作者, I want 台本の `\![notify,イベント名,r0,…]` で、返事を使わない知らせを自分の SHIORI へ送れること, so that SSP 向けに書いた知らせの台本が黙って壊れない

［仮置き Q1］本要件は `\![notify]` を範囲に入れる前提で書いた。要件討議で外すと決まれば、本要件を消し、Boundary Context の Out of scope へ移す。

#### Acceptance Criteria
1. When 再生中の台本が `\![notify,イベント名,r0,r1,…]` に着いたとき, the areka shall その台本を再生しているゴーストの SHIORI へ、そのイベント名で返事を求めない知らせ（NOTIFY）を 1 回送り、第 3 引数以降を Reference0 から順に載せる。
2. The areka shall `\![notify]` で送ったイベントに SHIORI が返した値を再生せず、`\![notify]` を含む台本の再生を止めない。
3. The areka shall `\![notify]` の名前の綴り・引数の解き方・着いた時に送ること・置き換えられた台本のまだ着いていない `\![notify]` を送らないこと・読めない形と送れない場面の扱い・`SecurityLevel` の付け方を、`\![raise]`（要件 1・2.4・3.2〜3.4・5）と同じにする。
4. The areka shall `\![notify]` で起きたイベントに `SenderType: internal,raise` を付ける（ukadoc の `SenderType` に notify の語は無い。SSP も `internal,raise` を付ける）。
5. If SHIORI の版の今の決まりで知らせ（NOTIFY）を送れないとき, the areka shall 送らず、台本の再生を止めず、送らなかった理由を記録する。

### Requirement 7: `check_script`・網羅台帳・互換の文書
**Objective:** As a ゴーストの作者と areka の開発者, I want `\![raise]` の対応が道具と文書に正しく出ること, so that 台本の検査と互換の確かめがずれない

#### Acceptance Criteria
1. When `check_script` に `\![raise,…]` を含む台本が渡されたとき, the areka shall `\![raise]` を知らない命令として答えず、知っている命令として扱う（ゴーストは何もしない・イベントも送らない）。
2. Where `\![notify]` を範囲に入れたとき, the areka shall `check_script` で `\![notify,…]` も知っている命令として扱う。
3. The areka shall 網羅台帳の `\![raise,イベント名,r0,r1,r2...]` の行（範囲に入れたときは `\![notify,…]` の行も）を、実装した状態と持ち主に直す。
4. The areka shall ukadoc で読めない点として areka が決めたこと（`\![raise]` の後ろの台本の扱い・起動の挨拶の間と切り替え・終了の途中の扱い・外から来た台本の `\![raise]` の札と返った台本の安全度・空の引数の数え方・着いた後に台本が終わったときの扱い・〔範囲に入れたときは〕`\![notify]` の札）を、`doc/COMPAT_ARCHITECTURE.md` §8 に行として足す。

### Requirement 8: 記録・今の振る舞いの保持・検証
**Objective:** As a areka の開発者, I want `\![raise]` のどの判断も記録とテストで確かめられ、使わない台本の振る舞いが変わらないこと, so that 新しい道が今の輪を壊さない

#### Acceptance Criteria
1. When `\![raise]` のイベントを送ったとき, the areka shall イベント名・Reference の数・付けた札（`SenderType`・`SecurityLevel`）が分かる形で記録する。
2. While 台本が `\![raise]`（範囲に入れたときは `\![notify]`）を含まない間, the areka shall イベントの送出・返事の再生・台本の置き換えを今と同じに保つ。
3. The areka shall 許可したイベントの表を変えず、ベースウェアが自分で起こす固定名のイベントの扱いを今と同じに保つ。
4. The areka shall 次の分かれ目を決定論のテストで固める: 送る・送らない（読めない形・送れない場面・起動の挨拶の間）、Reference の並びと逃がし・空の引数、付ける札（自分の返事・v4 の post の `SEND`・MCP の `sakurascript`・外から来た台本）、返った台本による置き換えと返事が無いときの続き、置き換えられた台本のまだ着いていない `\![raise]` を送らないこと、返った台本の安全度を上げないこと、`check_script` の答え。

## 要件討議へ持ち越す点（仮置き）

本書の作成ではどれも開発者に聞いていない。各点に推定で書いた仮置きと、議題にする前の SSP の MCP での測りが要るかを記す（brief の Constraints「ukadoc で読めない点は、議題にする前に SSP の MCP で測る」）。

| # | 点 | 仮置き（本書の書き方） | SSP での測り | 掛かる基準 |
|---|---|---|---|---|
| Q1 | 兄弟の `\![notify,…]` を本 spec に入れるか（brief は「要件の段で決める」） | 入れる。返事を使わないだけの兄弟で、網羅台帳でも `\![raise]` と同じ働きとして結ばれている（タスクは 1〜2 増える見込み） | 不要（入れるかの決め） | 要件 6・7.2・7.3 |
| Q2 | 台本の途中の `\![raise]` の後ろは続くか（ukadoc は書かない。`\t` の項は「一旦スクリプトを終了させ」と書く） | 返った台本が置き換えるまで後ろを続ける。返事が無ければ最後まで続ける | 測った: 204 なら続く。台本の返事なら SSP は次の明示の待ちまでの残りを一気に流し、その中の `\![raise]` も送ってから切り替える | 要件 2.3 |
| Q3 | 外から来たと扱う台本（今は SHIORI の返事の `SecurityLevel: external` で下がった台本・将来の SSTP。MCP の `raise_event` の返事は `local` なので当たらない）の `\![raise]` をどう扱うか | 断らずに送り、`SecurityLevel` を台本のまま（外なら `external`）付け、返った台本の安全度を上げない | 測った: MCP の `sakurascript` の台本の `\![raise]` は SSP でも `internal,raise`＋`local` | 要件 3.2・3.5・4 |
| Q4 | 起動の挨拶の台本の中の `\![raise]` を送るか（MCP の `raise_event` は起動の挨拶の間を断る） | 送る（作者が自分の台本から起こすので外からの割り込みとは違う） | 望ましい（`OnBoot` の返事の `\![raise]` が SSP で届くか） | 要件 5.4 |
| Q5 | ゴーストの切り替え・終了の途中、起動が済む前の `\![raise]` | 送らず、記録する（返った台本を再生する場が無い） | 望ましい（`OnClose` の返事の `\![raise]` が SSP で届くか） | 要件 5.3 |
| Q6 | 台本が `\![raise]` に着いた後、送る前に台本が終わった・打ち切られたとき | 着いたものは送る（「着いた＝実行した」） | 不要（areka の中の順の決め） | 要件 1.8 |
| Q7 | `\![notify]` に付ける `SenderType`（ukadoc に notify の語は無い） | `internal,raise` | 測った: SSP も `NOTIFY`＋`internal,raise`＝解けた | 要件 6.4 |
| Q8 | 空の引数（`\![raise,OnX,,b]`・末尾の `,`）を Reference として数えるか | 数える（Reference0＝空・Reference1＝`b`） | 測った: SSP も数える＝解けた | 要件 1.5 |

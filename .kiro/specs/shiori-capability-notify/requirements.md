# Requirements Document

## Project Description (Input)
ゴーストの作者と SHIORI の作者は、ベースウェアがどの見出しを送り、どの見出しを読めるかを、正典の `capability` で知る。areka はこれを送っていないので、辞書は areka の対応状況が分からない。記録も出ない。areka の開発者にも、後で見出しを足したときに「読める」と相手へ伝える道が無い。`capability` を SHIORI の実行の始めに [NOTIFY] で送り、areka が実際に送る・読む見出しだけを並べる。一覧と実物がずれたらテストが赤になるようにする。SHIORI/2.x の相手へは送らない。

## Introduction

`capability` は、ベースウェアが対応している SHIORI の見出しを並べて、ゴーストへ知らせる通知である。例えば YAYA のシステム辞書は、届いた並びを `SHIORI3FW.Capability` に入れる（検体 `konnoyayame`・`claudia`・`emily4` の辞書で確かめた）。里々は `response.errorlevel` が並んでいるかを見て、辞書のエラーを応答の見出しで返すか、ダイアログで出すかを決める（里々の文書「NOTIFY の保存」「ログ・デバッグ」）。

本 spec は、この通知を SHIORI の読み込みのたびに 1 度送る。見出しの読み書きは変えない。

### 正典と SSP の記録

- ukadoc `capability`（<https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#capability>）: 「SHIORI拡張実装状態を通知。[NOTIFY]」。Reference* は「実装レベルに応じて下記がReferenceに1つずつ送られる。」で、中身は `request.(ヘッダ名小文字)`（例 `request.status`）と `response.(ヘッダ名小文字)`（例 `response.marker`）。
- ukadoc SHIORI/3.0「実装対応状況の検知」（<https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#capability>）: 「拡張ヘッダの実装対応状況については、ID: capabilityでSHIORI実行の初期に通知される。」
- SSP の起動の並び（`.kiro/specs/completed/ghost-call/research.md`「起動の順」）: `OnInitialize` → `ownerghostname` → `basewareversion` → `capability` → `otherghostname` → … → `OnGhostCalled`（204 なら `OnBoot`）。
- SSP の読み直し（`.kiro/specs/completed/areka-P0-mcp-reload/research.md` 10.2）: `\![reload,ghost]` と `\![reload,shiori]` のどちらでも `capability` を送る。`username` などの資源の問い合わせは、`\![reload,ghost]` の記録では情報の通知の後に来る。
- SSP の 2.x の相手（`.kiro/specs/completed/shiori2-protocol/research.md` の測 5）: `basewareversion` と `capability` は送らない。

**SSP が `capability` に並べた Reference の中身は、リポジトリのどこにも記録が無い。**本書の一覧は正典の文から決めたもので、測っていない。

### 決めと、実装で確かめること

要件の話し合い（2026-12-23・開発者が推奨案を一括で承認）で、次の 4 つを決めた。

| 番号 | 決め | 使う要件 | 実装で確かめること |
|---|---|---|---|
| 決め 1 | 送る時点は `OnInitialize` の直後で、`username` の問い合わせと起動の台詞より前にする。`basewareversion` は今の場所（起動の台詞の返事の後）から動かさない。このため `basewareversion` との前後だけは SSP と逆になる | 1.1・1.2 | なし |
| 決め 2 | 一覧には、正典が「SSP拡張」と記す見出しだけを載せる。`Charset`・`Sender`・要求の `SecurityLevel`・`ID`・`Reference*`・`Value` は載せない | 2.1〜2.4 | SSP の記録（Windows が要る。実装の最初のタスク）。違えば要件 2.5 のとおり一覧だけを直す |
| 決め 3 | SHIORI4 の相手へも、3.0 の相手と同じ中身で送る。brief は 3.0 の相手だけを書いているが、SHIORI4 が運ぶ見出しは 3.0 と同じで、`basewareversion` も今は両方へ送っている | 1.1・3.3 | なし |
| 決め 4 | `response.errorlevel` と `response.errordescription` を載せる。areka はこの 2 つを読む。`ErrorLevel` の付いた応答は、状態が 200 でも台詞を捨てて返事なしとして扱う（`doc/COMPAT_ARCHITECTURE.md` の「SHIORI のエラー応答」の行）が、これは `capability` を送らない今も起きている（`research.md` 4 章）。里々のソースでは、載せれば今と同じ動きになり、載せずに送るとエラーをダイアログで出す。実機の動きは確かめていない | 2.1 | 里々の検体での実機の確かめ |

## Boundary Context

- **In scope**:
  - `capability` の組み立てと送出（ふつうの起動・切り替え・呼び出し・ネットワーク更新の後の起動・ゴーストと SHIORI の読み直し）。
  - 対応している見出しの一覧と、一覧と実物の突き合わせのテスト。
  - SHIORI/2.x の相手へ送らないこと。
  - 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `capability` の行と、`doc/COMPAT_ARCHITECTURE.md` の該当の記述。
- **Out of scope**:
  - 見出しの読み書きそのもの。今読んでいない `Marker`・`ValueNotify`・`BalloonOffset`・`Age` などの対応を含む。
  - `ErrorLevel` の付いた 200 の応答で台詞が消える不具合の直し。別の spec `shiori-error-level-keep-value` に切り出した。
  - `basewareversion` を送る時点の変更と、areka がまだ送っていない `ownerghostname`・`otherghostname` などの通知。
  - `ArekaScript:` の見出しの読み取り（`areka-script`）。
  - ゴーストの側の対応状況を調べること。
- **Adjacent expectations**:
  - 見出しを足す spec（`areka-script`・`balloon-markers` など）は、読み書きを足すときに一覧にも足す。足し忘れは要件 4 のテストが知らせる。
  - `minute-hour-events` など、起動と定常の進行に触る spec とは同時に実装しない。`crates/areka-kanade/src/schedule/events.rs` はちょうど 1,000 行で上限に達しており、送ってよい名前を 1 つ足すにも先に減らす必要がある。
  - このウェーブは文書だけを変える。台帳と `doc/` の更新は実装のときに行う。

## Requirements

### Requirement 1: SHIORI の実行の始めに 1 度送る
**Objective:** As a ゴーストの作者, I want ベースウェアの対応状況を最初の台詞より前に受け取りたい, so that 起動の台詞から対応状況に合わせた返事を書ける

#### Acceptance Criteria
1. When SHIORI が読み込まれて `OnInitialize` の通知が済む, the areka shall `capability` を [NOTIFY] で 1 度送る。
2. The areka shall `capability` を、`username` の問い合わせと、起動の台詞を求めるどのイベント（`OnFirstBoot`・`OnBoot`・`OnGhostChanged`・`OnGhostCalled`・ネットワーク更新の起動の知らせ）よりも前に送る。
3. When ゴーストの切り替え・呼び出し・ネットワーク更新の後の起動で SHIORI が読み込まれる, the areka shall ふつうの起動と同じ中身の `capability` を同じ順で送る。
4. When ゴーストまたは SHIORI の読み直しで SHIORI が読み込み直される, the areka shall ふつうの起動と同じ中身の `capability` を `OnInitialize` の後に 1 度送る。
5. While 同じ SHIORI が読み込まれたままである, the areka shall `capability` を 2 度目以降は送らない。

### Requirement 2: 実際に送る・読む見出しだけを並べる
**Objective:** As a SHIORI の作者, I want areka が本当に扱う見出しだけを知りたい, so that 効かない見出しを返したり、来ない見出しを待ったりしないで済む

#### Acceptance Criteria
1. The areka shall `capability` の Reference に、次の 6 つを 1 つずつ、この順で 0 番から番号を空けずに載せる: `request.securityorigin`・`request.sendertype`・`request.status`・`response.securitylevel`・`response.errorlevel`・`response.errordescription`（決め 2・決め 4）。
2. The areka shall 要求で送る見出しを `request.`、応答で読む見出しを `response.` で始め、見出しの名前を小文字で書く。
3. The areka shall 読み飛ばしている応答の見出し（`Marker`・`MarkerSend`・`ValueNotify`・`BalloonOffset`・`Age`・`Sender`・`Reference*`・`X-SSTP-PassThru-*`）と、送っていない要求の見出し（`BaseID`・`X-SSTP-PassThru-*`）を `capability` に載せない。
4. The areka shall 正典が拡張と記していない見出し（要求の `Charset`・`Sender`・`SecurityLevel`・`ID`・`Reference*` と、応答の `Charset`・`Value`）と、ukadoc に無い見出し（`OnHostComplete` に付ける `Tag`）を `capability` に載せない（決め 2）。
5. If SSP の要求を測った結果が要件 2.1・2.4 の線引きや並びと違う, the areka shall 載せる見出しの種類と並びを SSP に合わせ、そのときも areka が扱わない見出しは載せない。

### Requirement 3: 相手の SHIORI の版に合わせる
**Objective:** As a 古い SHIORI のゴーストの利用者, I want 相手が知らない通知を送らないでほしい, so that SSP と同じに動く

#### Acceptance Criteria
1. If 相手が SHIORI/2.x である, the areka shall `capability` を送らず、送らなかったことを `basewareversion` と同じ形の記録に 1 行残す。
2. When SHIORI/2.x の相手へ `capability` を送らずに済ませる, the areka shall 起動の残りの順をそのまま続ける。
3. Where 相手が SHIORI4 である, the areka shall SHIORI/3.0 の相手と同じ中身の `capability` を同じ順で送る（決め 3）。

### Requirement 4: 一覧と実物のずれを見つける
**Objective:** As a areka の開発者, I want 見出しを足したり外したりしたときに一覧の直し忘れを知りたい, so that ゴーストへ嘘の対応状況を知らせない

#### Acceptance Criteria
1. If areka が要求に書く見出しに、一覧にも「載せない見出し」（要件 2.4）にも無いものがある, the 突き合わせのテスト shall 失敗する。
2. If areka が応答から読む見出しに、一覧にも「載せない見出し」にも無いものがある, the 突き合わせのテスト shall 失敗する。
3. If 一覧に、areka が要求に書かない見出し、または応答から読まない見出しがある, the 突き合わせのテスト shall 失敗する。
4. The areka shall 対応している見出しの一覧を 1 か所だけに持ち、送る `capability` の中身をその一覧から作る。
5. The 突き合わせのテスト shall 実物の SHIORI と窓を使わずに実行できる。

### Requirement 5: 起動を妨げない
**Objective:** As a 利用者, I want 通知が 1 つ増えても今のゴーストがこれまでどおり起動してほしい, so that 更新の後も安心して使える

#### Acceptance Criteria
1. When SHIORI が `capability` に台詞の付いた応答を返す, the areka shall その台詞を再生しない。
2. If SHIORI が `capability` にエラー応答（400・500・`ErrorLevel` 付き）を返す, the areka shall 起動の残りの順をそのまま続ける。
3. If `capability` を送る途中で通信が切れる、または応答の期限が切れる, the areka shall `OnInitialize` が同じ理由で失敗したときと同じに扱う。
4. While `capability` の応答を待っている, When 終了の指示が届く, the areka shall 起動のほかの待ちと同じく指示を控え、起動が済んでから終了の手順を始める。
5. The areka shall `capability` を足した後も、`OnInitialize`・`username`・起動の台詞を求めるイベント・`basewareversion` の互いの順と中身を変えない。
6. When `capability` を送る, the areka shall ほかのイベントと同じ送出の記録（メソッド・ID・Reference・実行状態）を残す。

### Requirement 6: 対応状況の文書を合わせる
**Objective:** As a areka の開発者, I want 文書が実装と同じことを書いていてほしい, so that 次に見出しを足す人が今の決まりを読める

#### Acceptance Criteria
1. When 実装が済む, the 網羅台帳 shall `capability` の行を実装済みとし、送る時点・中身・2.x の相手へ送らないことを書く。
2. When 実装が済む, the `doc/COMPAT_ARCHITECTURE.md` shall SHIORI/2.x の節の「`capability` は、areka が今どのゴーストへも送っていない」という記述を、3.0 と SHIORI4 の相手へ送り 2.x の相手へは送らないという記述に改める。
3. When 実装が済む, the `doc/COMPAT_ARCHITECTURE.md` shall 載せる見出しの線引きと、`basewareversion` との前後が SSP と違うことを、根拠と、SSP で測ったかどうかを添えて書く。

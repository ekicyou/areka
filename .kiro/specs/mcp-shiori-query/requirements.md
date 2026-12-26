# Requirements Document

## Project Description (Input)

**誰の何が困っているか**: MCP で areka につなぐ AI エージェントは、ゴースト（SHIORI）に情報を問い、答えをデータとして受け取れない。

**今の状態**: `raise_event` は SSTP の NOTIFY に当たり、返った台本を再生して、結果の本文にも台本を入れる。台本は喋るためのもので、データの口ではない。引数も SSP の定義で固定されている。`get_property` はベースウェアの値を読むもので、SHIORI の中には届かない。areka は、外のアプリとゴーストがデータを往復させる正典の口 `X-SSTP-PassThru-*` を、要求にも書かず、応答からも読まない。

**何を変えるか**: areka 独自のツール `query_shiori` を 1 本足す。振る舞いは `raise_event` と同じにし、`X-MCP-PassThru-*` のヘッダの往復を足す。エージェントが渡した組をゴーストへの要求に付け、ゴーストが応答に付けた `X-MCP-PassThru-*` をエージェントへ返す。

## Introduction

作法は正典の `X-SSTP-PassThru-*` を写し、名前の頭だけを経路に合わせる（開発者裁定・2026-10-05）。データはヘッダで返り、台本が空ならゴーストは喋らない。

例: エージェントが `query_shiori` に `event: "OnAgentQuery"`・`passthru: {"Command": "status"}` を渡すと、ゴーストには次の要求が届く（ほかのヘッダは省いた）。

```
GET SHIORI/3.0
ID: OnAgentQuery
X-MCP-PassThru-Command: status
```

ゴーストが `SHIORI/3.0 204 No Content` に `X-MCP-PassThru-Result: 好感度=80` を付けて返すと、ゴーストは喋らず、エージェントは次の結果を受け取る。

```
OK:status=204 headers=1; the ghost returned no script.
{"name":"X-MCP-PassThru-Result","value":"好感度=80"}
```

用語:

- **組**: `X-MCP-PassThru-` の後ろに付ける名前（**名前の後半**）と値の 1 組。
- **データのヘッダ**: 応答のヘッダのうち、名前が `X-MCP-PassThru-` で始まるもの。
- **返った台本**: 応答の `Value` のうち、空でないもの。SHIORI/2.x では `Sentence`、`event` が SHIORI のリソースの名前（`username` など）のときは `String` から読む。
- **エラー応答**: areka が今エラーとして扱う応答。状態が 400 か 500 のもの、または `ErrorLevel` の付いたもの。SHIORI/2.x の応答では、areka は `ErrorLevel` を読まないので、状態だけで決まる。

### 正典の原文

出典は ukadoc の写し（MCP `ukadoc`・2026-12-23 に読んだ）。

| 所（doc id） | 原文 |
|---|---|
| SHIORI/3.0 の要求（`ukadoc:spec/shiori3/request`） | 「X-SSTP-PassThru-(任意の文字列) [SSP 2.5.05～拡張]: SSTPからイベント通知が来た場合に限り、SSTPのリクエストヘッダ内で"X-SSTP-PassThru-"ではじまるものがそのまま通知される。SSTP以外の時は追加されない。」 |
| SHIORI/3.0 の応答（`ukadoc:spec/shiori3/response`） | 「X-SSTP-PassThru-(任意の文字列) [SSP 2.5.03～拡張]: SSTPからイベント通知が来た場合のレスポンスに限り、このヘッダがSSTPのレスポンスにそのまま追加される。SSTP以外の時は無視される。複数のヘッダを指定可能だが、複数返したい場合はヘッダ名を変えること。（旧ヘッダ名：X-SSTP-Return- は廃止予定）」 |
| SSTP の要求・応答（`ukadoc:spec/sstp/req_res`） | 「文字コード変換等最低限の処理が行われるだけで、(任意の文字列)の部分や中身はそのまま中継される。」 |
| SSTP の SEND（`ukadoc:spec/sstp/method_send`） | 「SENDとNOTIFYは同一の処理として扱われる。」「Eventヘッダでイベントを送信しSHIORI応答でスクリプトを得る」 |

**「`X-` で始まるヘッダは自由に名付けてよい」と書いた原文は、写しの中に見つからなかった。**`X-`・`X-SSTP`・`PassThru`・「拡張ヘッダ」・「独自ヘッダ」で探した。したがって `X-MCP-PassThru-*` は正典の定めではなく、伺かの**慣わし**に従った areka の独自拡張として扱う。慣わしの例には、`X-SSTP-PassThru-*` のほかに、pasta が自分で決めて使う `X-Error-Reason`・`X-Warn-Reason`・`X-Pasta-Time` がある（`pasta:lua/shiori-events:res`・`:reg`）。

### SHIORI ごとに、任意の名前のヘッダを読めるか・返せるか

どれも文書か辞書を読んだ結果で、実際に動かして確かめていない。

| SHIORI | 要求のヘッダを読む | 応答のヘッダを返す |
|---|---|---|
| YAYA | **読める**。システム辞書が全部のヘッダを `var.req.key`・`var.req.value` に残す（検体 `konnoyayame` の `shiori3.dic` 453〜471 行。文書には載っていない）。辞書の `request` を自分で書くなら `PARSEHEADER` でも読める（`yaya:functions/PARSEHEADER`）。`X-SSTP-PassThru-` で始まるものだけは変数 `PassThru_Ins.*` にもなるが、`X-MCP-PassThru-*` はならない（同 1180〜1187 行） | **返せる**。「SHIORI3FW.PushAdditionalReturn(ヘッダ名, 値) 任意のレスポンスヘッダを追加する」（`yaya:system/yaya-shiori3-dic`） |
| 里々 | **読める**。（ヘッダ名）が「リクエストのヘッダの値」に展開される。「ほかの名前より後に判定される」（`satori:system/names-state`） | **返せる**。「＄返信ヘッダ「名前」 応答に、任意のヘッダを付けます。」（`satori:system/vars-misc`）。台本が空で 204 になる応答にも残るかは**不明** |
| 蒼空 | **読める見込み**。`Shiori.Headers` に「汎用的なヘッダ情報が連想配列で格納されています」（`aosora:07_05_Shiori`）。任意の名前を含むとは明記されていない | **不明**。文書に在るのは `Reference` を返す `Shiori.ResponseReference` だけ |
| 湊 | **不明**。文書に在るのは `reference`・`status` だけ（`minato:talk/now`） | **不明**。応答のヘッダを足す手段は文書に無い |
| 華和梨 | **読める**。`System.Request.*` が「SHIORI/2.x、SHIORI/3.0、SAORI/1.0において、本体が送ってきたヘッダに対応します」（`kawari:shiori/system-entries`） | **返せる**。`System.Response.*` が「本体に返すレスポンスヘッダに対応します」（同）。文書は Phase 8 のもので、手元の検体の 7.4 で同じことができるかは**不明** |
| pasta | **読める**。`act.req.dic` が「すべてのヘッダ（ヘッダ名 → 値…）」（`pasta:lua/shiori-events:reg`） | **返せる**。`RES.ok(value, dic)`・`RES.no_content(dic)` の `dic` は「追加するヘッダの表」（`pasta:lua/shiori-events:res`）。値の CR・LF は空白になる |

6 つのうち 4 つ（YAYA・里々・華和梨・pasta）は、文書か辞書の上では要求と応答の両方を扱える。

### 決めたこと（2026-12-23 の要件の話し合い）

brief.md が決めていない点を、次のように決めた。番号は `K<n>`。

| # | 議題 | 決め | 理由 | 要件 |
|---|---|---|---|---|
| K1 | SHIORI/2.x のゴーストにも組を付けるか | 付ける。応答からも読む | 華和梨の文書は 2.x でも任意のヘッダを扱えると書く。組はエージェントが渡したときだけ付くので、今のゴーストの動きは変わらない。付けないと、渡したデータが届かなかったことを別に知らせる仕組みが要る。SSP が 2.x の相手にどうするかは測っていない | 2.5 |
| K2 | 結果の形 | 1 行目に状態、続けてデータのヘッダを 1 つ 1 行の JSON、最後に `raise_event` と同じ `Script: ` の行 | `check_script` の「1 行目＋ JSON の行」と `raise_event` の `Script: ` の両方に揃う。JSON なので、値に `:` や引用符が在っても名前と値の区切りが曖昧にならない | 4 |
| K3 | 組の渡し方 | 引数 `passthru` に、名前の後半をキー、値を文字列とするオブジェクトで渡す | 名前の重なりが起きにくく、エージェントが書きやすい | 1.2 |
| K4 | 名前の後半に使える文字 | 空白と `:` を除く、印字できる ASCII だけ | `:` と空白は、読む側でヘッダの名前が切れる。ASCII の外の文字は、ゴーストの文字コードで表せないと別の名前に化ける。正典は「任意の文字列」とだけ書く | 3.1 |
| K5 | 値に、ゴーストの文字コードで表せない文字が在るとき | 今の Reference と同じく、数値文字参照に置き換えて送り、ログに残す。結果には書かない | 正典の「文字コード変換等最低限の処理」に当たる。イベント名・Reference と扱いを分けない | 2.4 |
| K6 | エラー応答 | `NG:`・`isError: true` にし、データのヘッダも返す | `raise_event` は「台本なし」と答えるので、エージェントが失敗に気付けない。YAYA や湊は 200 の応答にも `ErrorLevel` を付けることがあり、そのときもデータは失わせない。`ErrorLevel`・`ErrorDescription` の中身は結果に入れず、今までどおりログで見る | 4.4 |
| K7 | SHIORI のリソース（`username` など）を直接読む形 | 採らない。名前で断りもしない | 正典に無い。`event` にリソースの名前を渡すと、`raise_event` と同じく、返った値を台本として再生する | 5.4 |
| K8 | `strict` の引数 | 持たない | brief の入力は 4 つ。台本の誤りを調べるなら `raise_event` を使える | 1.2 |
| K9 | `capability` に `X-MCP-PassThru-*` を載せるか | 載せない | 正典の `capability` が並べるのは正典の拡張ヘッダで、`shiori-capability-notify` の決め 2 もそれだけを載せる | Boundary |
| K10 | 400・500 のほかの 4xx・5xx（404・503 など） | 今の areka の扱いに合わせて `OK:` とし、番号で伝える | areka はエラーとせず、台本が在れば再生する。`NG:` にすると「再生したのに失敗」という答えが起こる | 4.3 |
| K11 | SHIORI4 の負の状態（SHIORI の中の異常） | `NG:status=<負の番号> headers=0; the ghost returned an error.` | `raise_event` は「台本なし」と答えるので、失敗に気付けない | 4.12 |
| K12 | 10 秒の時間切れの後 | 動きは `raise_event` と同じ（取り消さない）。ツールの説明に、時間切れでもゴーストに届いていることがあると書く | すでに SHIORI へ渡った要求は取り消せない。知らずに送り直すと 2 回届く | 4.10・6.1 |

## Boundary Context

- **In scope**:
  - areka 独自のツール `query_shiori` 1 本。
  - 要求への組の付加と、応答からのデータのヘッダの取り出し。頭の文字列を経路ごとに替えられること。
  - `doc/ssp-mcp/areka-tools.md`・サーバーの指示文・help・`doc/compat-architecture.md`・網羅台帳の更新（実装のときに行う。このウェーブは文書だけ）。
  - 決定論テストと、答える検体のゴーストを使った実機の確かめ。
- **Out of scope**:
  - `raise_event` の定義・振る舞い・答えの文を変えること。
  - SSTP の受信（`sstp-receive`）と、`X-SSTP-PassThru-*` を実際に送る・返すこと。
  - SHIORI のリソースを外から直接読む形（K7）。
  - ghost_terminal の `ShioriEcho` 系のイベントを areka が送ること。
  - どのイベントにどんなヘッダで答えるかの約束。ゴーストの作者とエージェントの間で決める。
  - `ErrorLevel` の付いた 200 の応答で台本が消える不具合の直し（`shiori-error-level-keep-value`）。
- **Adjacent expectations**:
  - `mcp-kanade-tools`（完了）の、外から頼まれたイベントの受け付けの条件・再生の規則を、そのまま使う。
  - `sstp-receive` は、本 spec の運ぶ仕組みを、頭を `X-SSTP-PassThru-` に替えて使う。
  - `shiori-capability-notify` は、areka が読み書きする見出しと一覧の突き合わせのテストを置き、末尾の変わる名前を一覧に書く仕組みは、要る spec が足すと決めている。本 spec と同 spec の後に実装する方が、`X-MCP-PassThru-` を「載せない見出し」として一覧に足す（K9）。
  - `shiori-error-level-keep-value` が着地すると、エラー応答の範囲が狭まる。本 spec の結果は、そのときの areka の扱いに従う。
  - `script-impact-tiers`・`check-script-arg-checks`・`range-choice-tag`・`zorder-property`・`shell-tooltip`・`timer-raise-directives` は `areka-tools.md` を触るので、同じウェーブに置かない。

## Requirements

### Requirement 1: ゴーストへ問うツール

**Objective:** As a MCP で areka につなぐ AI エージェント, I want ゴーストのイベントを、データを添えて呼べること, so that ゴーストの持つ情報を問える

#### Acceptance Criteria

1. The areka shall SSP と同じ 10 本と今ある独自の 3 本の後ろに、ツール `query_shiori` を 1 本足し、前の 13 本の定義と並びを変えない。
2. The areka shall `query_shiori` の引数を次の 4 つとする。

   | 名前 | 型 | 必須 | 意味 |
   |---|---|---|---|
   | `event` | 文字列 | 必須 | SHIORI のイベント名 |
   | `references` | 文字列の配列 | 任意 | Reference0 から順の値 |
   | `passthru` | 文字列を値に持つオブジェクト | 任意 | 組。キーが名前の後半、値がヘッダの値 |
   | `ghost_name` | 文字列 | 任意 | 宛先のゴースト。解き方はほかのツールと同じ |

3. When `query_shiori` が呼ばれ、引数に誤りが無く、宛先のゴーストがイベントを受け付けられる, the areka shall 宛先のゴーストの SHIORI へ、そのイベントを、応答を求める要求（`GET`）として 1 回だけ送る。
4. The areka shall 要求の `Sender`・`SenderType`・`SecurityLevel`・`Status` と Reference を、同じ引数の `raise_event` と同じにする。
5. If `event` が無い、または引数の型が表と違う（`passthru` がオブジェクトでない・値に文字列でないものが在る場合を含む）, the areka shall SHIORI を呼ばず、JSON-RPC の `-32602` で答える。

### Requirement 2: 組をゴーストへ届ける

**Objective:** As a ゴーストの作者, I want エージェントの渡したデータが、決まった名前のヘッダで届くこと, so that ghost_terminal 向けの答えとエージェント向けの答えを、名前で書き分けられる

#### Acceptance Criteria

1. When `passthru` に組が在る, the areka shall 組ごとに、名前が `X-MCP-PassThru-（名前の後半）` のヘッダを 1 行ずつ要求に付ける。名前の後半の綴り（大文字と小文字を含む）と値は変えない。ヘッダの並びは約束しない。
2. When `passthru` が無い、または空である, the areka shall `X-MCP-PassThru-` で始まるヘッダを付けず、同じ引数の `raise_event` と同じ要求を送る。
3. The areka shall 組を、頼まれたイベントの要求だけに付ける。返った台本を翻訳にかける要求（`OnTranslate`）・台本が起こした別のイベント・ほかのツールが頼んだ要求には付けない。
4. If 組の値に、宛先のゴーストの文字コードで表せない文字が在る, the areka shall Reference と同じ扱い（数値文字参照への置き換えと、ログの記録）で送る。
5. Where 宛先のゴーストが SHIORI/2.x か SHIORI4 で話す, the areka shall SHIORI/3.0 の相手と同じ名前と値で組を届け、応答のデータのヘッダも同じに読む。
6. The areka shall `X-SSTP-PassThru-` で始まるヘッダを、`query_shiori` の要求に付けない。
7. The areka shall ヘッダを運ぶ仕組みを、名前の頭を替えるだけで別の経路（将来の SSTP の受信）が使える形にし、`X-MCP-PassThru-` と別の頭の両方を決定論テストで確かめる。

### Requirement 3: 壊れたヘッダを送らない

**Objective:** As a ゴーストの作者, I want エージェントの渡した値が、要求の別の行やほかのヘッダに化けないこと, so that 届いた要求をそのまま信じて読める

#### Acceptance Criteria

1. If 名前の後半が空である、または空白・`:`・制御文字・ASCII の外の文字を含む, the areka shall SHIORI を呼ばず、`NG:`・`isError: true` で、どの名前が使えないかを答える。
2. If 名前の後半が `X-MCP-PassThru-` で始まる（大文字と小文字は区別しない）, the areka shall SHIORI を呼ばず、`NG:`・`isError: true` で、頭を除いた名前だけを渡すよう答える。
3. If 大文字と小文字の違いを除いて同じになる名前の後半が 2 つ以上在る, the areka shall SHIORI を呼ばず、`NG:`・`isError: true` で、重なった名前を答える。綴りまで同じキーが 2 つ在る JSON は、受け取った時点で後の値だけが残るので、断る対象にしない。
4. If 組の値に CR・LF・NUL のどれかが在る, the areka shall 取り除かずに断り、SHIORI を呼ばず、`NG:`・`isError: true` で、どの名前の値かを答える。
5. The areka shall 値に在るほかの制御文字（バイト値 1 など）・空の値・前後の空白を断らず、そのまま送る。
6. If `event` が空か空白だけである、または `event` か `references` に CR・LF・NUL が在る, the areka shall SHIORI を呼ばず、`raise_event` と同じ文で答える。

### Requirement 4: 答えをデータとして返す

**Objective:** As a MCP で areka につなぐ AI エージェント, I want 応答の状態・データ・台本を、取り違えずに読み分けられること, so that ゴーストの答えをそのまま次の判断に使える

#### Acceptance Criteria

1. When ゴーストが応答を返した, the areka shall 応答のデータのヘッダを全部、応答に現れた順に、1 つにつき 1 行の JSON `{"name":"<ヘッダの名前の全体>","value":"<値>"}` で返す。同じ名前が 2 つ以上在っても全部返す。欄の並びは約束しない。
2. The areka shall データのヘッダかどうかを、大文字と小文字を区別せずに名前の頭で見分け、返す名前は応答の綴りのままにする。値は、頭の半角の空白とタブだけを `Value` と同じく落とし、ほかは変えず、長さで切らない。
3. When ゴーストがエラー応答でない応答を返した, the areka shall `isError: false` で、1 行目を次のとおりにする。`<状態>` は応答の状態の番号そのまま、`<n>` はデータのヘッダの行の数。

   | 返った台本 | 1 行目 |
   |---|---|
   | 在る | `OK:status=<状態> headers=<n>; the ghost returned a script and it is being played.` |
   | 無い | `OK:status=<状態> headers=<n>; the ghost returned no script.` |

4. If ゴーストがエラー応答を返した, the areka shall `isError: true` で、1 行目を `NG:status=<状態> headers=<n>; the ghost returned an error.` とし、データのヘッダの行も 4.1 のとおり返す。
5. When areka が返った台本の再生を始めた, the areka shall データのヘッダの行の後ろに、`Script: <返った台本>` の行を 1 行足す。それ以外のときは `Script: ` の行を付けない。
6. The areka shall 行の区切りを、`raise_event` の結果と同じ CR LF にする。
7. If `query_shiori` への応答に `X-SSTP-PassThru-*` が在る, the areka shall 結果に入れず、返さなかったヘッダの名前を debug のログに 1 件残す。
8. When 応答の状態が 204 である, the areka shall 200 のときと同じようにデータのヘッダを読んで返す。
9. If 宛先が見つからない・起動や終了や切替の途中で受け付けられない・SHIORI との通信が失敗した, the areka shall 同じ場合の `raise_event` と同じ `NG:` の文で答える。
10. If 10 秒のうちに応答が無い, the areka shall `NG:areka did not respond within 10 seconds` で答える。頼みは取り消さず、後から返った台本は再生する。待つ間も、画面の描画・ほかのゴースト・宛先のゴーストに聞かないツールを止めない。同じゴーストに聞くツール（`get_status`・`sakurascript`・`raise_event` など）は、`raise_event` の応答を待つ間と同じく待たされる。
11. If 応答の状態の番号が読めない, the areka shall `NG:the ghost returned an unreadable response.`・`isError: true` で答える。
12. If SHIORI4 のゴーストが負の状態を返した, the areka shall `isError: true` で `NG:status=<負の番号> headers=0; the ghost returned an error.` と答える。

### Requirement 5: 台本の扱いを `raise_event` に揃える

**Objective:** As a areka を常駐させている利用者, I want 問い合わせで返った台本が、今までのイベントの台本と同じに再生されること, so that ツールが増えてもゴーストの振る舞いに戸惑わない

#### Acceptance Criteria

1. When ゴーストが台本を返した, the areka shall `raise_event` で返った台本と同じ規則（再生中の台本の中断・翻訳・選択肢の取り下げ・安全度）で再生する。
2. When ゴーストが台本を返さなかった, the areka shall 何も喋らせず、再生中の台本・選択肢・表情を変えない。
3. The areka shall 台本を返したのに再生しない、という `query_shiori` だけの決まりを持たない。
4. When `event` が SHIORI のリソースの名前（`username` など）である, the areka shall ほかのイベントと同じに扱い、返った値を台本として再生する。値だけを読む特別な道は持たない。
5. The areka shall 同じイベントへの `raise_event` の要求・再生・答えを、本 spec の前と同じにする。`raise_event` への応答に `X-MCP-PassThru-*` が在っても、`raise_event` の答えに足さない。
6. The areka shall ログの上で、`query_shiori` が始めたトークを `raise_event` が始めたトークと見分けられるようにする。

### Requirement 6: 案内と文書

**Objective:** As a AI エージェントとゴーストの作者, I want 使い方と、できること・できないことが文書に在ること, so that 実装を読まずに、問う側と答える側の両方を書ける

#### Acceptance Criteria

1. The `query_shiori` の定義とサーバーの指示文 shall 次のことを英文で伝える: SSP に無い areka 独自のツールであること、データはヘッダで返ること、ゴーストが台本を返すと再生され、今の台本を中断すること、答えられるのは `X-MCP-PassThru-*` に対応したゴーストだけであること、時間切れの答えが返っても、イベントはゴーストに届いていて後から喋ることがあること。
2. The help のページ shall `query_shiori` の名前と日本語の 1 行を、ほかの独自のツールと同じ所に載せる。
3. When 実装が済む, the `doc/ssp-mcp/areka-tools.md` shall `query_shiori` の節（引数・断る条件・答えの文・例・`raise_event` との使い分け）を持ち、独自のツールの本数と並びの記述を実物に合わせる。ツールを足す手順の表（⑹）には、隠れているゴーストへ送るかを決める振り分けの行を足す（今の表から漏れている）。
4. When 実装が済む, the `doc/ssp-mcp/areka-tools.md` shall ゴーストの作者に向けて、SHIORI ごとの読み方と返し方を、本書の表をもとに書く。動かして確かめたものと、文書で読んだだけのものと、不明のものを区別する。
5. When 実装が済む, the `doc/compat-architecture.md` shall `X-MCP-PassThru-*` が正典に無い areka の独自拡張であること、名前を分けた理由、`X-` の名付けは慣わしで原文が見つからなかったことを書き、8 章の SHIORI/2.x の要求と応答の見出しの表にも行を足す。
6. When 実装が済む, the 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` shall `X-SSTP-PassThru-*` の要求側と応答側の 2 行に「運ぶ仕組みは在る・SSTP の受信は無い」と書き、状態は未対応（`absent`）のままにする。

### Requirement 7: 確かめ

**Objective:** As a areka の開発者, I want 往復の決まりがテストと実機の両方で確かめられていること, so that 後で SSTP の受信を足すときに、壊れたことに気付ける

#### Acceptance Criteria

1. The areka の決定論テスト shall 実物の SHIORI と窓を使わずに、要件 1〜5 の要求の中身・断る条件・答えの文・再生の有無を固定する。
2. The areka の決定論テスト shall SHIORI/3.0・SHIORI4・SHIORI/2.x の 3 つの話し方で、組が要求に載り、データのヘッダが応答から読めることを固定する。
3. The `raise_event` を固定している今のテスト shall 書き換えずに緑のままとする。
4. When 実装が済む, the 実機の確かめ shall Windows で、`X-MCP-PassThru-*` に答える検体のゴーストを使い、⑴ ヘッダだけを返すと喋らずにデータが届くこと、⑵ 台本とヘッダの両方を返すと喋ってデータも届くこと、の 2 つを確かめて記録する。
5. If 実機で確かめていない SHIORI が在る, the 記録 shall その SHIORI の名前と、確かめていないことを書く。

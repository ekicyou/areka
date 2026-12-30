# Requirements Document

## Project Description (Input)

- **だれが困っているか**: SSTP を送る道具やほかのアプリの利用者と、SSTP を前提にした返事を書くゴーストの作者。
- **今の状況**: areka は SSTP を受けない。番号 9801 などで待ち受けてはいるが、読めるのは MCP の HTTP だけで、`SEND SSTP/1.4` で始まる要求は途中で切れる。そのため、道具から台詞を出させることも、イベントを送ることもできない。作者は `Option: nobreak`・`SenderType: sstp`・`OnSSTPBreak`・`sstp.allowcommunicate` の動きを確かめられず、SSTP で届いた台詞の印（`balloon-markers`）に入れる値も無い。
- **何を変えるか**: MCP と同じ番号で Socket の SSTP/1.x と SSTP over HTTP を受け、`SEND`・`NOTIFY`・`COMMUNICATE`・`EXECUTE`・`GIVE` を起動中のゴーストへ渡し、正典の形で応答を返す。SSTP で届いた台詞は、出どころと送り主の名前を持つ。

出どころは `brief.md`（後の節が前の節を上書きする）。brief の「分割の案」と Out の節は、分けずに 1 本で持つという 2026-12-30 の指示で置き換えた。この文書は文書だけのウェーブ（クラウドの Linux）で書いた。Windows での実行と SSP での測りはしていない。

## Introduction

この spec は SSTP の受信の全部を持つ。外すのは、既に在る別の spec が持つ物だけである。例えば、手元の道具が次の要求を areka の番号へ送ると、起動中のゴーストが台詞を喋り、道具には `SSTP/1.4 200 OK` が返る。

```
SEND SSTP/1.4
Charset: UTF-8
Sender: SampleApp
Script: \h\s[0]こんにちは。\e

```

### 正典が書いていること（ukadoc・2026-12-30 に MCP で取得）

出どころは、C1〜C12・C21・C24〜C28 が [SSTP/1.x](https://ukatech.shillest.net/ukadoc-spec/spec_sstp.html)、C13〜C15 が [SHIORI/3.0](https://ukatech.shillest.net/ukadoc-spec/spec_shiori3.html)、残りは行に書いた項目。

| 記号 | 項目 | 逐語（抜き書き） |
| ---- | ---- | ---- |
| C1 | 概要 | 「ポート9801または9821(SSPのみ)をリスニングしており」「現在は設定を変更しない限りlocalhost限定でのリスニングとなり、端末外部からは通信できません。」 |
| C2 | 要求の形 | 「改行コードはCR+LF。」「リクエストの最後は空行（前行の終端と合わせて(CR+LF)x2）で終わる。」「リクエストのCharset指定は必須で、指定が無い場合はエラーとなるか、OS標準指定の文字コードとして解釈されます。」「バージョン番号に依存する解釈はしないこと。」 |
| C3 | SEND と NOTIFY | 「SENDとNOTIFYは同一の処理として扱われる。両者に機能上の差異はない。」「Eventに対するSHIORI応答がスクリプトを返さなかった場合、Scriptヘッダのスクリプトにフォールバックする。」「対象ゴーストが未指定の場合、現在起動中のゴーストが対象となる。」 |
| C4 | `Sender` | 「SenderとUser-Agentの両方が未指定の場合、400 Bad Requestとなる。」「特殊値としてSender: Firstが使用できる。指定すると、初回起動時のゴースト（さくら）を対象にする。」 |
| C5 | 宛先 | `ReceiverGhostName`「requestを送るべきゴーストの\0名を示す。」「名前の代わりにUUIDを書いても、そのUUIDのゴーストに決まる」、`Ghost`「ゴースト名（descript.txtのname）で対象ゴーストを指定する。」「ReceiverGhostHWnd・ReceiverGhostUUID・ReceiverGhostNameを複数指定した場合は、この順に評価し、最初に見つかったゴーストを使う。」「見つからなかった場合は、404 Not Foundで即時エラー終了する。」、同じ UUID が複数なら「表示中のゴースト、なければ起動中のゴーストの並びの先頭のもの」 |
| C6 | `IfGhost` | 「最初のIfGhostより前に記述されたScriptはデフォルトスクリプトとなる。」「「\0側名,\1側名」形式の場合、両方の名前が一致する必要がある。」「「\0側名」のみの場合、\0側名の一致だけで選択される。」「いずれにも一致しない場合、デフォルトスクリプトが使用される。ただし、ゴースト側が「未指定SSTP拒否」設定の場合はデフォルトスクリプトも使用されない。」「さくら」「エミリ」「えみりぃ」は「そのスクリプトはデフォルトスクリプトとしても機能する。」 |
| C7 | `Option` | `nodescript`「バルーンのSSTP表示を無効にする(リモートからのSSTPは無効)」、`notranslate`「OnTranslateやMAKOTOでのトランスレート処理を行わない」、`nobreak`「現在実行中のスクリプトを中断せず、終わるまで待つ」、`strict`「SakuraScriptの解釈に失敗した箇所をエラーログに記録する。」「SENDのスクリプトと、NOTIFY/GIVEでゴーストが返したスクリプトに有効」、`notify`「SHIORIイベントをnotifyモード（応答不要）で送信する。また、スクリプトがValueNotifyヘッダで返された場合と同じように強制的に扱われる。」 |
| C8 | `SecurityLevel`・`SecurityOrigin` | 「DirectSSTP、または127.0.0.1等明らかにローカルから来たリクエストのみ有効。」、`SecurityOrigin`「特に指定がない場合は、nullが指定されたものとみなされる。」 |
| C9 | 応答 | `Script`「実際に再生されたスクリプト。改行は除去される。」「SHIORIカスタムヘッダ: SHIORIの応答に含まれるヘッダが透過される。」 |
| C10 | 状態の番号 | 「200 OK: 正常終了（返り値つき）」「204 No Content: 正常終了（返り値なし）」「210 Break: …EntryつきのSEND/1.xなど極めて限られた状況に限り、通常は即時200か204リターン。」「400…リクエストに何かしらカバーしきれない不備がある」「404…該当ゴーストがインストールや起動がされていない」「408…ゴースト/SHIORI側と通信できない時など」「409 Conflict: \tタグなどの割り込み禁止状態か、他のリクエストの処理中」「413…SSTPリクエストが長すぎて処理を拒否した」「420 Refuse: ゴースト側の設定の都合で受信拒否された」「500…処理しきれなかった」「501 Not Implemented: 未実装のコマンドなどが含まれて処理できなかった」「503…処理系内部の都合でSSTPを受け付けられない状態」「505…SSTPのバージョンがおかしい（1.0未満、3.0以上など）」「512 Invisible: 最小化などでゴーストが表示されておらず、何も処理できない状態」 |
| C11 | keep-alive（SSP 2.9.03） | 「requestに Connection: keep-alive ヘッダを付けたときだけ接続が維持されます」「SSTP/1.xのみが対象です。」「requestにConnectionヘッダがあった場合、responseにも必ずConnectionヘッダが付きます。」「秒数(SSP 2.9.03では5秒)の間に次のrequestが無ければ、SSP側から切断されます。」「パイプライン非対応」 |
| C12 | `Entry`・`ID` | `Entry`「エントリデータ。SHIORIに渡される。」、`ID`（Owned SSTP）「\tなどの割り込み禁止状態でも強制的に割り込み再生を可能とする。」 |
| C13 | `X-SSTP-PassThru-*` | 要求「SSTPからイベント通知が来た場合に限り、…そのまま通知される。」、応答「このヘッダがSSTPのレスポンスにそのまま追加される。SSTP以外の時は無視される。」 |
| C14 | `SenderType` | 「external: アプリケーション外部からのイベント。」「sstp: SSTPによって起こされたイベント。」 |
| C15 | `SecurityLevel`（SHIORI） | 「local: 実行中の端末内からの通知。」「SenderTypeがexternalでもSecurityLevelがlocalとなる場合がある。」 |
| C16 | [`OnSSTPBreak`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnSSTPBreak) | 「SSTPがブレイクされた際に発生。」Reference0「中断の操作が起きたスクリプト。」・1「…バルーンのスコープ番号。」・2「中断位置。スクリプト先頭からの文字数で表現。」 |
| C17 | [`OnBalloonBreak`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnBalloonBreak) | 「SSTP以外でブレイクされた際に発生。」 |
| C18 | [`sstp.allowunspecifiedsend`](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#sstp.allowunspecifiedsend) | 「0でゴーストを指名しないSSTPを受けない。」既定値は 1 |
| C19 | [`OnTranslate`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnTranslate) の Reference1 と [`OnOtherGhostTalk`](https://ukatech.shillest.net/ukadoc-spec/list_plugin_event.html#OnOtherGhostTalk) の Reference2 | 「SSTP SENDの場合、sstp-send。」「Owned SSTPの場合、owned。」「非ローカルSSTPの場合、remote。」 |
| C20 | [`\![set,balloonmarker]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-set-balloonmarker) | 「既定の送信元表示（from 送信元）」「SSTPやSHIORIのMarkerヘッダでマーカー文字列が指定されている場合はそちらが優先され」 |
| C21 | `COMMUNICATE` | 「ゴーストに外部から任意の文字列を与えて、反応させることができます。」「SSTPなのでゴースト側で受理されない場合があります。」「SSTP Reference0 = SHIORI Reference2。」、`Surface`「OnCommunicateイベントでSurfaceヘッダとして渡される。」 |
| C22 | [`OnCommunicate`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnCommunicate) | Reference0「Boxからはuser、ゴーストからはゴーストの本体側名。」・1「スクリプトの内容。」 |
| C23 | [`sstp.allowcommunicate`](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#sstp.allowcommunicate)・[`sstp.alwaystranslate`](https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#sstp.alwaystranslate) | 「0でCOMMUNICATEを受けない。」既定値は 1。「1でSSTPオプションにかかわらず常時MAKOTOトランスレート+SHIORI OnTranslateを実行。」既定値は 0 |
| C24 | `GIVE`（旧仕様） | `Document`「ユーザーコミュニケートと同じ扱いとなり、OnCommunicateイベントが発生する。」、`Song`「OnMusicPlayイベントが発生し、Reference0がSongヘッダに指定された文字列となる。」 |
| C25 | `EXECUTE` | 「このメソッドの実行では、ゴーストは喋りませんが、内部状態が書き換わる可能性があります。」「大かっこ指定の代わりにReference0～のヘッダでパラメータを指定することもできる。」命令ごとの文は下の「EXECUTE の命令」 |
| C26 | 追加データ | 「ヘッダ終了後空行を一つ挟み、追加データが入り、さらに空行が1つ入って終了となる。」、接続を保つ応答では「必ずCharsetとContent-Lengthヘッダが付き、追加データの後ろに空行は付きません。」 |
| C27 | SSTP over HTTP | 「/api/sstp/v1 に Content-Type: text/plainでHTTP/1.1でPOSTしてください。」「SSTPがエラーでもHTTPは200 OKな点に注意してください。」「Content-Lengthヘッダは必須で、無ければエラーになります。」「Originヘッダがlocalhostを指していない場合は、強制的にリモートアドレスからのSSTPリクエストとして扱われ、SakuraScriptタグや実行できるSSTPメソッドに強い制約がかかり、かつSecurityLevelヘッダも無視されます。」「この制約は、HTTPのOriginがlocalhost、かつSSTPのSecurityLevelがlocalの場合のみ緩和されます。」 |
| C28 | `ID` の値と [`uniqueid`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#uniqueid) | 「SHIORI uniqueidで送られてきたIDか、FMOの識別ID(SSPのみ)を指定すると、各種セキュリティチェックやロック等を無視して、本SSTPをゴースト内部での処理と同じ優先度で扱う。」、`uniqueid`「unique IDを通知。[NOTIFY]」 |
| C29 | [`OnSSTPBlacklisting`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnSSTPBlacklisting) | 「最終クライアントのブラックリスト行きが指示された際に発生。」対応は Materia だけ |

**`INSTALL` というメソッドは、正典に無い。**ukadoc の SSTP/1.x の頁が並べるのは `NOTIFY`・`SEND`・`COMMUNICATE`・`EXECUTE`・`GIVE` の 5 つで、頁の中にも `INSTALL` の語は無い。brief が `INSTALL` を挙げた出どころは分からない。

### EXECUTE の命令（ukadoc に在る 33 個のすべて）

「在る」は areka に既に働きが在り、この spec が答えをつなぐ物。「待つ」は、名前を挙げた spec が中身を作り、後に着地した方がつなぐ物で、着地するまで 501 を返す。「無い」は areka に働きが無く、右の欄のとおりに答える物。

| 命令 | 答える中身（正典） | 区分 | 元になる物・断る番号 |
| ---- | ---- | ---- | ---- |
| `GetName` | 宛先のゴーストの `\0名,\1名` | 在る | descript の名前 |
| `GetNames` | インストール済みのゴーストの `\0名` の一覧。改行区切り、空行で終端 | 在る | インストール済みのゴーストの目録と descript |
| `GetGhostName`・`GetShellName`・`GetBalloonName` | 宛先のゴーストと、使用中のシェル・バルーンの `name` | 在る | 起動中のゴーストの値 |
| `GetGhostNameList`・`GetShellNameList`・`GetBalloonNameList` | `name` の一覧。シェルは宛先のゴーストの分 | 在る | 目録 |
| `GetVersion`・`GetShortVersion` | ベースウェアの版。後者はピリオド区切りの番号だけ | 在る | `basewareversion` で知らせている値 |
| `GetStatus` | 実行の状態。`scriptbusy` を含む | 在る | MCP の `get_status` と同じ判定 |
| `GetProperty`・`SetProperty` | プロパティの読みと書き | 在る | `\![get,property]`・`\![set,property]` の働き |
| `MoveAsync` | `\![moveasync]` と同じ | 在る | 同じタグの働き |
| `DumpSurface` | 合成済みのサーフェスの画像を、指定したフォルダへ書く | 在る（書き出しは足す） | MCP の `dump_surface` の合成。`アニメーションID` は 501 |
| `GetFMO` | areka のゴーストの分の FMO の中身 | 待つ | `ghost-fmo`（中身の行を作る） |
| `GetGhostUUIDList`・`GetBalloonUUIDList`・`GetShellUUIDList` | 名前の一覧と同じ並びの UUID | 待つ | `ghost-uuid`（計算を作り、つなぎは後に着地した方と決めている） |
| `GetGhostMetaInfoList`・`GetBalloonMetaInfoList`・`GetShellMetaInfoList` | metainfo フォルダの URL。無ければ空行 | 待つ | `ghost-uuid`（`metainfo`・`githubrepo` を読む） |
| `SetTrayIcon` | `\![set,tasktrayicon]` と同じ | 待つ | `tasktray-ghost-icon` |
| `SetTrayBalloon` | `\![set,trayballoon]` と同じ | 待つ | `tasktray-balloon` |
| `GetHeadlineNameList`・`GetPluginNameList` | ヘッドラインとプラグインの一覧 | 無い | 200 で 0 件の一覧。areka はどちらも扱わないので、認識している数は 0 である |
| `SetTimeShift` | 現在時刻の仮想的な変更 | 無い | 420。正典は、許可の起動オプションを付けない起動では「何もせず、420で失敗し、エラーログに警告を記録する」と定め、areka にはそのオプションが無い |
| `Quiet`・`Restore` | 16 秒か `Restore` まで黙る | 無い | 501 |
| `CompressArchive`・`ExtractArchive` | フォルダの圧縮と書庫の解凍 | 無い | 501 |
| `SetCookie`・`GetCookie` | 送り主ごとの保存領域の書きと読み | 無い | 501 |

### 今の areka（2026-12-30 に `main` のコードを読んだ）

- 待ち受けは MCP の 1 つ。番号の決まりは、9801 と 9821 の早い者勝ち、塞がっていれば隣の番号、`--sstp-listen` か `AREKA_MCP_PORT` で明示、127.0.0.1 だけ、である。
- 外からの台本とイベントを受ける口、`nobreak` の台本を待たせる列、`notranslate`・`strict` の扱い、`X-…-PassThru-*` をゴーストと往復させる仕組みは在る。使うのは MCP と SHIORI の post だけである。
- 2 体以上のゴーストを同時に起動できる。中断のイベント `OnBalloonBreak` は、中断位置まで送っている。
- MCP の `sakurascript` と SHIORI の post は、Owned SSTP と同じ強さで扱っている。`uniqueid` は送っていない。
- 書庫のインストールは、台本の `\![execute,install,path,…]`・`\![execute,install,url,…]`、窓への投げ込み、メニュー、起動の引数で行える。
- HTTP の口は、`Origin` がこの PC の中でない要求を 403 で拒む。`/api/sstp/v1` は 404 になる。
- 次の 3 つは文書だけで、コードはまだ無い: 台詞の印（`balloon-markers`）・`\t` の割り込みの禁止（`sakura-time-critical`）・ゴーストの UUID（`ghost-uuid`）。ゴースト同士の会話（`ghost-communicate`）と FMO（`ghost-fmo`）も、コードは無い。

### 用語

- **SSTP の要求**: 最初の行が `<メソッド> SSTP/<版>` の要求。**送り主**: `Sender` の値。無ければ `User-Agent` の値。
- **SSTP の台詞**: この spec の受け口で受けた要求が始めた台詞。要求の `Script` の台本と、要求が送らせたイベントへの応答の台本の両方を指す。MCP の台本を含まない。
- **名指し**: `ReceiverGhost*`・`Ghost`・`Sender: First`・一致した `IfGhost` のどれかで宛先が決まること。
- **喋らせる要求**: `SEND`・`NOTIFY`・`COMMUNICATE`・`GIVE`。
- **リモートの要求**: 出どころのレベルが `external` の要求（要件 9.2・16.5）。
- **Owned の要求**: 正しい `ID` を持つ要求（要件 17）。

## 決めたこと

2026-12-30 の要件の話し合いで、全部を下の答えに決めた。本文の【Qn】は、その文の根拠になる行を指す。「測る」は、正典が決めていないので SSP で測る議題である。測った結果が違えば直す。測る事・今の答え・違ったときに直す所は、設計の 1 つの表にまとめ、測ることをタスクの先頭に置く。

| 番号 | 議題 | 答え | 理由 | 測るか | 本文 |
| ---- | ---- | ---- | ---- | ---- | ---- |
| Q1 | `INSTALL` メソッド | 正典に無いので、知らないメソッドと同じに 501 を返す。インストールは、`SEND` で `\![execute,install,…]` を送る今の道を使う | ヘッダの形も応答も決めようが無い。形を作ると areka だけの拡張になる | — | 10.1 |
| Q2 | 名指しが無く、2 体以上が起動しているときの宛先 | MCP で `ghost_name` を省いたときと同じにする。交代モードなら表示中のゴースト、ほかは最後に起動したゴースト | 正典は「現在起動中のゴースト」とだけ書く。同じ番号の 2 つの口で宛先が違うと分かりにくい | 測る | 5.1 |
| Q3 | 起動していないゴーストを `Ghost`・`IfGhost` で名指しされたとき | 起動せず、`Ghost` なら 404 | SSP の「一切起動しない」の設定に当たる。SSP の通常の設定は、`Ghost` と `Script` が在るときに一時的に起動するので、既定とは違う。一時的に起動して、喋り終えたら閉じる働きは areka に無い | — | 5.6 |
| Q4 | `IfGhost` が宛先も決めるか | 決める。書かれた順に見て、最初に一致した起動中のゴーストを宛先にする。どれも一致せず既定の台本も `Event` も無ければ 404 | 正典は台本の選び方だけを書く。複数の起動で既定の宛先だけを照らすと、名前の合うゴーストが居るのに喋らない | 測る | 5.7・6.6 |
| Q5 | `Sender: First` の宛先 | 起動中のうち、最初に起動したゴースト | 「初回起動時のゴースト（さくら）」に当たる物が areka に無い | 測る | 5.8 |
| Q6 | `Charset` が無い要求 | OS の標準の文字コードとして読み、受ける | 正典は両方を許す。古い道具の要求を断らずに済む | — | 2.4 |
| Q7 | `Entry` と 210 | **解が分かっていない。**`Entry` は読まずに記録し、台詞の終わりを待たずに応答する。210 は返さない | 正典の記述は C12 と C10 の 1 文ずつで、値の形も返す中身も無い。SSP のヘルプは、選んだ選択肢を送り手へ返す間、ほかの SSTP を止めると書く。台詞の終わりを要求に結びつける仕組みの一部（`Tag` 付きの post）は在るので、応答を持ち越すことは作れる。決められないのは、`Entry` の値の形と、選んだ選択肢を応答のどこに書くかである | 測る | 3.5・7.7 |
| Q8 | 応答の `Script` に載せる台本と、200・204 の分け方 | 翻訳を済ませた台本を載せる。`nobreak` で待つ台本は翻訳の前なので、待つ台本をそのまま載せる。台本か運ぶヘッダが在れば 200、どちらも無ければ 204 | 「実際に再生されたスクリプト」。運ぶヘッダも返り値に当たる | 測る | 3.3・3.4 |
| Q9 | 「SHIORIカスタムヘッダ」の範囲 | `X-SSTP-PassThru-*` だけを返す | C13 が、SSTP の応答に足すと名指しするのはこの頭だけ | 測る | 9.6 |
| Q10 | `SecurityLevel` を省いたときと、`remote` を付けるとき | Socket では、省けば `local`。`external` と書かれたら `external` に下げ、`remote` もそのときだけ付ける | 待ち受けは 127.0.0.1 だけなので、C15 の「実行中の端末内」に当たる。brief の申し送りの「SSTP で届いた台本に `remote`」は、C19 の「非ローカルSSTP」と合わない | 測る | 9.2・9.4 |
| Q11 | `Option: notify` | イベントを NOTIFY で送り、`Script` のうち正典が `ValueNotify` で許すタグで areka が持つ物だけを、今の台詞を替えずに実行する。SHIORI の応答の `ValueNotify` 見出しは読まない | 台詞の外でタグだけを実行する仕組みは、`\![parallel]` の流れとして在る。許すタグの表を別に足せば乗る。`ValueNotify` 見出しは SHIORI/3.0 の働きで、SSTP ではない | — | 8.6 |
| Q12 | 受け付けられないときの番号 | `\t` の区間は 409、起動・終了・切り替えの途中は 503 | C10。`\t` の区間は `sakura-time-critical` が作るので、後に着地した方がつなぐ | — | 10.3・10.4 |
| Q13 | `OnSSTPBreak` を送る範囲 | この spec の受け口で受けた台詞だけ（Owned の要求を含む）。MCP の台本の中断は、今の `OnBalloonBreak` のまま | brief の「MCP の動きは変えない」 | 測る | 11.1・11.2 |
| Q14 | `Marker` が両方に在るときの順と、送り主の表示 | 応答の台本では SHIORI の応答の `Marker`、無ければ要求の `Marker`。どちらも無ければ `from 送り主`。名前に ` (local)` を足さない | `ghost-communicate` の設計の順と合う。MCP の実測は `from MCP (local)` だが、名前の一部か SSP が足した語かが分からない | 測る | 12.2・12.3 |
| Q15 | `ReceiverGhostHWnd` | 受けて、起動中のゴーストの本体側の窓の番号と照らす | brief の範囲は `ReceiverGhostName` だけだが、正典の評価の順の先頭に在る。無視すると別のゴーストが喋る | — | 5.2 |
| Q16 | `ID`（Owned SSTP） | 持つ。SHIORI の読み込みごとに推測できない値を作って `uniqueid` で知らせ、`ID` と一致すれば Owned とする（Socket だけ）。`ghost-fmo` の識別 ID も、Socket の要求でだけ受ける。宛先の指定が無ければ、その ID のゴーストを宛先にする | C28 だけで決められ、同じ強さの扱いは MCP で既に在る。`uniqueid` を持つ spec は無い。宛先の決め方は正典に無い。FMO の ID は形が決まっていて推測できるので、HTTP で受けると `external` の要求が Owned に上がる。`uniqueid` の ID も、漏れると Web ページの台本がゴーストの内部と同じ強さで動く | 測る | 17 |
| Q17 | `sstp.alwaystranslate` | 持つ。`OnTranslate` はこの spec が通し、MAKOTO は `makoto-dll-host` の着地の後に同じ決まりで通す | 同 spec の要件は、SSTP の受け口が無いことを理由に外している。することは `notranslate` を無視するだけ | — | 8.2 |
| Q18 | 交代モードで隠れているゴーストを名指しされたとき | 512 を返さず、MCP と同じにする。順番を待つ台本が無ければ受けて待たせ、既に在れば 409 で断る | 隠れたゴーストの台詞を 1 つだけ待たせ、2 つ目を断る決まりが MCP に在る。409 は C10 の「他のリクエストの処理中」に当たる | — | 5.10 |
| Q19 | 正典に数や形が無い所 | 要求の上限 4 MiB（MCP と同じ。HTTP でも同じ）、要求がそろうまで 30 秒、ゴーストの返事まで 10 秒（MCP と同じ）、同時に保つ接続 16、`Reference` の番号は 1023 まで。切断する応答の末尾にゼロ終端を付けない | 数が無いと確かめられない。ゼロ終端は、C2 の形では要らない | — | 2.7〜2.9・3.6・4.4・10.6 |
| Q20 | `COMMUNICATE` の `OnCommunicate` の Reference0 | `Sender` の値をそのまま入れる。大文字と小文字を問わず `user` なら `user` とする | C22 は箱からの分を `user` と書き、C21 の例は `Sender: User` | 測る | 13.2 |
| Q21 | `sstp.allowunspecifiedsend` が効く範囲 | 喋らせる要求のすべて。`EXECUTE` には効かせない | C18 は「SSTP」とだけ書く。一覧や版を問う命令を断ると、道具がゴーストを探せない | 測る | 10.2 |
| Q22 | `GIVE` に `Document` と `Song` が両方在るとき・`sstp.allowcommunicate` との関係 | `Document` を使い、`Song` を使わなかったことを記録する。`sstp.allowcommunicate` は `GIVE` に効かせない | 旧仕様で、正典に決まりが無い。C23 は `COMMUNICATE` だけを名指す | — | 14.3・14.4 |
| Q23 | areka に働きが無い命令 | ヘッドラインとプラグインの一覧は、200 で 0 件を返す。`SetTimeShift` は 420、残りの 6 つは 501 で断る。働きは作らない | どの命令も持つ spec が無い。`Quiet` は台詞の進行に新しい状態が、`SetCookie` は送り主ごとの保存の場所が要る。501 は C10 の「未実装のコマンド」の番号 | — | 15.8 |
| Q24 | `EXECUTE` の細目 | 無いプロパティの読みは 204、書けない名前か空の値の書きは 400、リモート不可の命令は 420。`GetVersion` は `areka/<版>` | 204 と空の値の 400 は、華和梨の文書が SSP の動きとして書く。420 は `SetTimeShift` のリモートの決まりに倣う | 測る | 15.4〜15.7 |
| Q25 | SSTP over HTTP で、この PC の外の `Origin` を持つ要求 | 今の MCP の口と同じに 403 で拒む。**正典と違う** | 正典はリモートとして受け、「強い制約」をかけるが、制約の中身を書いていない。今の areka が出どころで止めるタグは `\![enter,nouserbreakmode]` だけなので、受けると、開いた Web ページが台本からインストールや設定の書き込みを起こせる。受けるには、リモートの台本に許すタグを決める新しい設計が要る | 測る | 16.4 |
| Q26 | `OnSSTPBlacklisting` | 送らない | 「指示」の操作が正典に無く、対応は Materia だけ。areka の送り手は常に 127.0.0.1 なので、載せると全部の道具が止まる | — | 11.7 |
| Q27 | `DumpSurface` の出力先と数 | ゴースト・シェル・バルーンを置くフォルダの下だけ。外なら 400 とし、エラーログに記録する | 正典の `\![execute,dumpsurface]` の制限と同じ。番号は書かれていない | 測る | 15.10 |
| Q28 | 「待つ」の命令を、だれがつなぐか | この spec の実装のときに働きが在ればこの spec がつなぐ。無ければ、働きを作る spec がつなぐ。`ghost-fmo`・`tasktray-ghost-icon`・`tasktray-balloon` への申し送りは、この spec の承認の後に書く | この spec が先に着地すると、3 本の文書のままでは、だれもつながない | — | 15.9 |

## Boundary Context

- **In scope**:
  - Socket の SSTP の受け口（MCP と番号を共有する）と、SSTP/1.x の要求の読みと応答の組み立て。keep-alive を含む。
  - SSTP over HTTP（`/api/sstp/v1`）。
  - `SEND`・`NOTIFY`・`COMMUNICATE`・`EXECUTE`・`GIVE`。正典に無い `INSTALL` は断り方だけを決める（Q1）。
  - 共通のヘッダ（`Charset`・`Sender`・`User-Agent`・`SecurityLevel`・`SecurityOrigin`・`Option`・`X-SSTP-PassThru-*`・`ReceiverGhost*`・`Marker`）と、Owned SSTP の `ID`・`uniqueid`。
  - descript の `sstp.allowunspecifiedsend`・`sstp.allowcommunicate`・`sstp.alwaystranslate`。
  - `OnSSTPBreak`。SSTP の台詞の出どころと送り主を、台詞の印・`OnTranslate`・`OnOtherGhostTalk`・影響の記録へ渡すこと。
  - 網羅台帳と説明の文書の更新、決定論のテスト、実機の確かめ（実装のときに行う）。
- **Out of scope**（持ち主の spec と、その文書の根拠）:
  - Direct SSTP の受け口と、SSP のゴーストへの送信: `direct-sstp`（brief「この spec は `WM_COPYDATA` の入れ物・窓から席を引くこと・返事の送りだけを足す」「相手のベースウェアのゴーストを引く所と、COMMUNICATE の送信」）。`COMMUNICATE` を受けて返った台本に、areka の外のゴーストへの宛先が在るときの送り返しも含む。
  - FMO を書くことと、その 1 組の中身: `ghost-fmo`（要件 1・2）。
  - UUID と metainfo の計算: `ghost-uuid`（In scope「ゴースト・シェル・バルーンの UUID の計算」）。
  - プロパティの一覧の根の値: `property-catalog-lists`（In scope「`ghostlist`・`activeghostlist`・`balloonlist` の値」）。
  - areka のゴースト同士の会話と `otherghostname`: `ghost-communicate`（要件 1〜5）。
  - 通知領域のアイコンの差し替えと知らせの働き: `tasktray-ghost-icon`・`tasktray-balloon`（それぞれの In scope）。
  - 台詞の印の絵と字: `balloon-markers`（要件 8）。`\t` の区間: `sakura-time-critical`（要件 1〜3）。MAKOTO の変換: `makoto-dll-host`（要件の In scope）。
  - 利用者の入力欄からの `OnCommunicate`: `balloon-communicatebox`（brief の In）。再生中の曲を areka が見つけて知らせること: `now-playing-events`（brief の Out が「SSTP で届く分は `sstp-receive`」と書く）。
  - 台本の実行の前に利用者へ尋ねること: `script-consent-window`（brief の Downstream に「将来の SSTP の受信」）。
- **この spec が「しない」と決めた物**（渡し先は無い）: 名指しされたゴーストの一時的な起動（Q3）・`Entry` と 210（Q7）・働きの無い `EXECUTE` の命令（Q23）・この PC の外からの要求（Q25）・`OnSSTPBlacklisting`（Q26）・IPv6 の待ち受け。
- **Adjacent expectations**:
  - `balloon-markers`: 台詞の印の絵と字は同 spec が描く。この spec は値だけを渡す。先に着地した側が口を置く。
  - `ghost-communicate`: 台詞の印の値はゴースト同士の会話でも使う。この spec は、`OnSSTPBreak` を送るかを、印の値でなく台詞の出どころで決める。`sstp.allowcommunicate` の読み取り・`OnCommunicate` の `Surface` の見出し・種類の語 `communicate` は両方の spec が使うので、先に着地した方が作り、後の方が使う。
  - `ghost-uuid`: UUID の計算は同 spec の物を使う。後に着地した方が宛先につなぐ。
  - `sakura-time-critical`: `\t` の区間は同 spec が作る。Owned でない SSTP の 409 は、同 spec がこの spec に任せている。
  - `direct-sstp`: この spec の要求の読み・メソッドの扱い・応答の組み立てを使う。同 spec が持ち主を待っている `COMMUNICATE` の受け取りは、この spec が持つ。
  - `ghost-fmo`・`ghost-uuid`・`tasktray-ghost-icon`・`tasktray-balloon`: 「EXECUTE の命令」の表の「待つ」の命令は、後に着地した方がつなぐ。そう決めているのは `ghost-uuid` だけで、ほかの 3 本の文書にはまだ書いていない（Q28）。
  - `property-ipc-transport`: SHIORI からのプロパティの同期の読みは、`EXECUTE` の `GetProperty` と `direct-sstp` の組み合わせで形になる見込み。同 spec の判断は変えない。
  - `double-boot-guard`: 2 つ目に起動した areka からの引き渡しの口は、SSTP の代わりにしない。
  - 完了 `mcp-shiori-query`: ヘッダを運ぶ仕組みを、頭を `X-SSTP-PassThru-` に替えて使う。
  - 完了 `script-impact-tiers`: SSTP の送り手を、影響の記録で MCP と区別できる呼び名にする。

## Requirements

### Requirement 1: MCP と同じ番号で SSTP を受ける

**Objective:** As a SSTP を送る道具の利用者, I want areka が SSP と同じ番号で SSTP を受けること, so that 道具の設定を変えずに areka のゴーストへ送れる

#### Acceptance Criteria

1. When 待ち受けの番号に接続が来て、最初の行が `<メソッド> SSTP/<版>` の形である, the areka shall その要求を SSTP として扱う。
2. When 最初の行が 1.1 の形でない, the areka shall 今までどおり HTTP として扱い、MCP と help の答えを変えない。
3. The areka shall SSTP と MCP を同じ 1 つの番号で待ち受け、番号の決まり（9801 と 9821 の早い者勝ち・塞がっているときの隣の番号・起動の引数と環境変数での指定・待ち受けない指定）を変えない。
4. The areka shall SSTP を 127.0.0.1 だけで受ける。
5. While ある接続が要求の途中で止まっているか、応答を待っている, the areka shall ほかの SSTP と MCP の接続を受け、ゴーストの描画と入力を止めない。
6. When areka が終了する, the areka shall 開いている SSTP の接続を待たずに待ち受けを閉じる。

### Requirement 2: 要求を読む

**Objective:** As a SSTP を送る道具の作者, I want 正典の形の要求が読まれ、誤った要求には理由の分かる番号が返ること, so that 道具の誤りに気づける

#### Acceptance Criteria

1. The areka shall 改行を CR+LF、要求の終わりを空行とし、ヘッダの名前の英字の大文字と小文字を区別せずに読む。
2. The areka shall 版が 1.0 以上 3.0 未満の要求を同じ決まりで読み、版で解釈を変えない（要件 4.5 を除く）。If 版がその外か、数として読めない, then the areka shall 505 を返す。
3. When `Charset` が書かれている, the areka shall 要求の全体をその文字コードで読む。ヘッダが何行目に在っても同じとする。
4. If `Charset` が無い, then the areka shall OS の標準の文字コードとして読む【Q6】。
5. If `Charset` の値が知らない文字コードであるか、要求にその文字コードとして読めないバイトが在る, then the areka shall 400 を返す。
6. If `Sender` と `User-Agent` が両方とも無いか空である, then the areka shall 400 を返す。When `Sender` が無く `User-Agent` が在る, the areka shall `User-Agent` の値を送り主とする。
7. If 要求が 4 MiB を越えた, then the areka shall 413 を返して切断する。残りは要求として読まない【Q19】。
8. If 接続の始まりから 30 秒以内に最初の要求がそろわない, then the areka shall 408 を返して切断する【Q19】。ただし、SSTP か HTTP か見分けの付かないまま 30 秒を過ぎた接続には、応答を返さずに切断する。
9. If `:` の無い行か、番号が 1024 以上の `Reference` が在る, then the areka shall 400 を返す【Q19】。
10. If 要求が終わる前に送り手が切断した, then the areka shall ゴーストに何もさせず、記録を残す。
11. When 知らないヘッダか、使わないヘッダが在る, the areka shall 要求を断らずに読み進め、その名前を記録に残す。
12. When 1 つの要求に誤りが複数在る, the areka shall 版、メソッド、形と必須のヘッダ、宛先、ゴーストの設定、ゴーストの状態の順に調べ、最初に見つけた誤りの番号を返す。ただし `EXECUTE` では、リモート不可の命令の 420（15.7）と、答えが 501 か 420 に決まっている命令の番号（15.8・15.9・15.11）を、宛先より先に返す。
13. When 要求の終わりの後に余分なバイトが在る, the areka shall 接続を保たないならそれを無視して応答を返す。接続を保つなら、次の要求の前に在る NUL と空行だけを読み飛ばす。

### Requirement 3: 応答を返す

**Objective:** As a SSTP を送る道具の作者, I want 結果が正典の形の応答で返ること, so that 道具が成否と再生された台本を読める

#### Acceptance Criteria

1. The areka shall 要求 1 つごとに応答を 1 つ返す（要件 2.8 の見分けの付かない接続・2.10・4.6 を除く）。応答は `SSTP/1.4 <番号> <語>` の行、ヘッダ、空行の順とし、改行は CR+LF とする。追加データが在れば、その後に追加データと空行を続ける（C26）。
2. The areka shall 応答に `Charset` を付け、要求と同じ文字コードで書く。If 要求の文字コードを決められない, then the areka shall UTF-8 で書く。
3. When 要求が台詞を始めたか、待つ台本に入れた, the areka shall 200 と、改行を除いた台本を載せた `Script` を返す。始めた台詞では翻訳を済ませた台本、待つ台本では待つ台本をそのまま載せる【Q8】。
4. When 要求を受け付けたが、始める台本も返すヘッダも無い, the areka shall 204 を返す。When 台本は無いがゴーストが返したヘッダが在る, the areka shall 200 とそのヘッダを返す【Q8】。
5. The areka shall 台詞の再生の終わりを待たずに応答する。210 は返さない【Q7】。
6. The areka shall 応答を 3.1 の空行で終え、後ろに余分なバイトを付けない【Q19】。
7. If 応答の文字に、応答の文字コードで表せない物が在る, then the areka shall その文字を `?` に替えて返し、記録を残す。
8. When 応答を返した, the areka shall 要件 4 で接続を保つ場合を除いて切断する（Socket の SSTP）。
9. When 要求を最後まで読まずに断って切断する, the areka shall 応答が送り手に届くように、決まった長さと時間の中で残りのバイトを捨ててから接続を閉じる。
10. If 応答を返す前に送り手が切断した, then the areka shall 始めた台詞を取り消さず、返せなかったことを記録に残す。

### Requirement 4: 接続を保って続けて受ける

**Objective:** As a 短い間隔で SSTP を送る道具の作者, I want 1 本の接続で要求を続けて送れること, so that 送るたびに接続し直さずに済む

#### Acceptance Criteria

1. When SSTP/1.x の要求に `Connection: keep-alive` が在る, the areka shall 応答に `Connection: keep-alive` と `Keep-Alive: timeout=5` を付け、接続を保って次の要求を受ける（C11）。
2. When 要求に `Connection` が無い, the areka shall 応答に `Connection` と `Keep-Alive` を付けず、応答の後に切断する。
3. When `Connection` の値が `keep-alive` でない, the areka shall 応答に `Connection: close` を付け、応答の後に切断する。
4. While 16 本の接続を保っている, when 新しい接続の要求に `Connection: keep-alive` が在る, the areka shall 要求を処理し、応答に `Connection: close` を付けて切断する【Q19】。
5. When SSTP/1.x でない要求に `Connection` が在る, the areka shall それを無視して応答の後に切断する（C11）。
6. While 接続を保っている, if 応答の後の 5 秒間に次の要求がそろわない, then the areka shall 応答を返さずに切断する。
7. If 要求を最後まで読めずに断った（要件 2.7・2.8 など）, then the areka shall 接続を保たずに切断する。
8. When 接続を保つ応答に追加データが在る, the areka shall `Content-Length` に追加データの長さを書き、追加データの後ろに空行を付けない（C26）。

### Requirement 5: 宛先のゴーストを決める

**Objective:** As a 2 体以上のゴーストを起動している利用者, I want 要求が名指したゴーストへ届くこと, so that 別のゴーストが代わりに喋らない

#### Acceptance Criteria

1. When 要求が宛先を名指していない, the areka shall 交代モードなら表示中のゴースト、ほかは最後に起動したゴーストを宛先にする【Q2】。
2. When `ReceiverGhostHWnd` が在る, the areka shall 値を符号なしの 10 進の整数として読み、起動中のゴーストの本体側の窓の番号と一致したゴーストを宛先にする【Q15】。
3. When `ReceiverGhostName` が在る, the areka shall 起動中のゴーストの本体側の名前と照らし、一致したゴーストを宛先にする。
4. Where ゴーストの UUID を計算できる（`ghost-uuid` が着地している）, the areka shall `ReceiverGhostUUID` と、`ReceiverGhostName`・`IfGhost` に書かれた UUID を、起動中のゴーストの UUID と照らす。計算できないうちは、書かれた UUID をどのゴーストとも一致しないものとして扱う。
5. When `ReceiverGhostHWnd`・`ReceiverGhostUUID`・`ReceiverGhostName` の 2 つ以上が在る, the areka shall この順に調べて最初に見つかったゴーストを宛先にする。If どれでも見つからない, then the areka shall 404 を返し、ほかの決め方へ進まない（C5）。
6. When `ReceiverGhost*` が無く `Ghost` が在る, the areka shall 起動中のゴーストの descript の `name` と照らして宛先を決める。If 一致が無い, then the areka shall ゴーストを起動せずに 404 を返す【Q3】。
7. When `ReceiverGhost*` と `Ghost` が無く `IfGhost` が在る, the areka shall `IfGhost` を書かれた順に見て、最初に一致した起動中のゴーストを宛先にする。一致が無ければ 5.1 で決める【Q4】。
8. When `SEND` か `NOTIFY` で上のどの指定も無く `Sender: First` が在る, the areka shall 起動中のうち最初に起動したゴーストを宛先にする【Q5】。
9. The areka shall 名前を、前後の空白を除き、半角の英字の大文字と小文字を同じとみなして照らす。When 同じ名前か UUID のゴーストが 2 体以上居る, the areka shall 表示中のゴースト、無ければ起動した順で先のゴーストを選び、記録を残す。
10. When 宛先が交代モードで隠れているゴーストである, the areka shall 順番を待つ台本が無ければ、要求を受けて MCP から届いた台本と同じに待たせる。If 順番を待つ台本が既に在り、喋らせる要求が届いた, then the areka shall ゴーストに何もさせずに 409 を返す【Q18】。
11. If 起動中のゴーストが 1 体も居ないときに、宛先を名指さない要求が届いた, then the areka shall 503 を返す。
12. The areka shall 読み直しか切り替えの途中のゴーストも、起動中のゴーストとして宛先の照らし合わせに含める。宛先がそのゴーストに決まったら 10.3 に従う。

### Requirement 6: ゴーストごとの台本を選ぶ

**Objective:** As a SSTP を送る道具の作者, I want ゴーストごとに違う台本を 1 つの要求に書けること, so that そのゴーストの口調で喋らせられる

#### Acceptance Criteria

1. The areka shall `IfGhost` と、その次に来た `Script` を 1 組とし、`IfGhost` の次でない `Script` を既定の台本とする（C6）。
2. When `IfGhost` の値が `名前1,名前2` の形である, the areka shall 宛先の本体側の名前と相方側の名前の両方が一致したときだけその組を選ぶ。値が名前 1 つなら、本体側の名前だけで選ぶ。
3. When 宛先に一致する組が 2 つ以上在る, the areka shall 先に書かれた組の台本を使う。
4. When 宛先に一致する組が無い, the areka shall 既定の台本を使う。既定の台本が無く、本体側の名前が「さくら」「エミリ」「えみりぃ」の組が在れば、その台本を使う（C6）。
5. While 宛先のゴーストの descript で `sstp.allowunspecifiedsend` が 0 である, if `IfGhost` が在ってどれも宛先に一致しない, then the areka shall 6.4 の台本を使わない（C6）。
6. If 使う台本も `Event` も無い, then the areka shall `IfGhost` が在れば 404【Q4】、無ければ 400 を返す。ただし 6.5 で台本を使わなかったときは 420 を返す。

### Requirement 7: 台本を喋らせ、イベントを送る

**Objective:** As a SSTP を送る道具の利用者, I want 道具から台詞を出させ、イベントを知らせられること, so that ほかのアプリの出来事にゴーストが反応する

#### Acceptance Criteria

1. The areka shall `SEND` と `NOTIFY` を同じ決まりで扱う（C3）。
2. When `Event` が無く台本が決まった, the areka shall その台本を宛先のゴーストの新しい台詞として始める。今の台詞が在れば置き換える。
3. When `Event` が在る, the areka shall その名前のイベントを `Reference*` を添えて宛先のゴーストへ応答の要る形（GET）で送り、応答の台本を新しい台詞として始める。応答の台本が在れば要求の台本を使わない。
4. If `Event` への応答に台本が無い（エラーの応答を含む）, then the areka shall 6 で決まった台本を新しい台詞として始める。その台本も無ければ、今の台詞を続ける。
5. The areka shall `Reference*` の番号と値を変えずに渡し、抜けた番号は空の値として渡す。
6. If `Event` の値が空であるか、ゴーストへ渡す値（`Event`・`Reference*`・送り主・`Surface`・`Marker`・`SecurityOrigin`）に CR・LF・NUL のどれかが在る, then the areka shall イベントを送らずに 400 を返す。
7. When `Entry` が在る, the areka shall 使わずに記録を残し、残りのヘッダで要求を処理する【Q7】。
8. When SSTP の台本が始まる, the areka shall 翻訳（`OnTranslate`）を、ほかの台本と同じ決まりで通す（要件 8.2 を除く）。
9. The areka shall 台本の先頭が `\![parallel]` の SSTP の台本を、MCP から届いた同じ台本と同じに再生する。

### Requirement 8: `Option` に従う

**Objective:** As a SSTP を送る道具の作者, I want 台本の扱い方を選べること, so that 今の台詞を邪魔せずに足したり、台本の誤りを調べたりできる

#### Acceptance Criteria

1. The areka shall `Option` をカンマ区切りの語の並びとして読み、前後の空白と英字の大文字小文字の違いを無視する。When 知らない語が在る, the areka shall その語だけを無視して記録を残す。
2. When `notranslate` が在る, the areka shall 要求が始めた台本を翻訳に通さない。While 宛先のゴーストの descript で `sstp.alwaystranslate` が 1 である, the areka shall `notranslate` を無視して翻訳に通す【Q17】。
3. When `nobreak` が在る, the areka shall 今の台詞を続け、台本を待つ台本の最後に入れて、今の台詞と先に待つ台本の後に再生する。`Event` は待たせずに送り、応答の台本だけを待たせる。
4. When `strict` が在る, the areka shall 要求の台本とイベントへの応答の台本について、MCP の `strict` と同じ検査を行い、見つけた誤りをエラーログに記録する。応答の番号は変えない。
5. When `nodescript` が在り、出どころのレベルが `local` である, the areka shall その台詞の SSTP の印と送り主を出さない。レベルが `external` なら `nodescript` を無視する（C7）。
6. When `notify` が在る, the areka shall イベントを応答の要らない形（NOTIFY）で送り、要求の台本からは、正典が `ValueNotify` で許すタグのうち areka が持つ物（`\![raise]`・`\![raiseother]`・`\![notify]`・`\![notifyother]`・`\![get,property]`・`\![set,property]`）だけを、今の台詞を替えずに実行する。ほかの字とタグは無視して記録を残す。応答は 3.4 に従い、実行した台本を返さない。`\![raise]` への応答の台本は、台本の `\![raise]` への応答と同じに扱い、今の台詞を替えてよい【Q11】。
7. If ゴーストの終了か切り替えで、待つ台本が再生されずに捨てられた, then the areka shall 捨てたことを記録に残す。

### Requirement 9: 出どころとヘッダをゴーストへ渡す

**Objective:** As a ゴーストの作者, I want 要求がどこから来たかを SHIORI で見分けられ、道具とデータをやり取りできること, so that 外からの要求だけ返事を変えられる

#### Acceptance Criteria

1. When SSTP の要求によるイベントをゴーストへ送る, the areka shall 要求の送り主を `Sender`、`SenderType` を `external,sstp` とする。`OnCommunicate` では `external,sstp,communicate` とする。
2. The areka shall `SecurityLevel` を、要求に `external` と書かれていれば `external`、`local` と書かれているか無ければ `local` とする【Q10】。HTTP で届いた要求は 16.5、Owned の要求は 17.4 で決める。If ほかの値が書かれている, then the areka shall `external` とし、値を記録に残す。
3. The areka shall 要求の `SecurityOrigin` をそのまま SHIORI の要求の `SecurityOrigin` に書き、無ければ `null` とする。
4. When 要求の `Script` の台本を翻訳に通すかほかのゴーストへ喋りを知らせる, the areka shall 種類の語を `sstp-send` とし、レベルが `external` のときだけ `remote` を足す。`owned` は付けない【Q10】。`OnTranslate` は areka が起こすイベントなので、その `Sender` と `SenderType` は今のままとする。
5. When 要求に `X-SSTP-PassThru-` で始まるヘッダが在る, the areka shall `Event` の要求に、名前と値を変えずに付ける（文字コードの変換と、頭の部分の英字の大小を除く）。`Event` が無ければ使わない。
6. When `Event` への応答に `X-SSTP-PassThru-` で始まるヘッダが在る, the areka shall 名前と値を変えずに SSTP の応答へ付ける。ほかのヘッダは付けない【Q9】。
7. While 要求のレベルが `external` である, when ゴーストの応答の `SecurityLevel` が `local` である, the areka shall 応答の台本のレベルを `external` のままにする。
8. The areka shall Owned の要求でない SSTP の台詞の台本を、Owned でない SSTP の台本として扱い、正典が通常の SSTP での使用を禁じるタグ（`\![enter,nouserbreakmode]` など、areka が既に止めている物）を実行しない。
9. When SSTP の台詞が影響の大きいタグを実行した, the areka shall 影響の記録に、SSTP で届いたことと送り主の名前が分かる呼び名を書き、MCP の道具と区別する。
10. If 運ぶヘッダの名前がゴーストへの要求に書けない形であるか、同じ名前（英字の大小を区別しない）が 2 つ在る, then the areka shall その行（同じ名前なら後の行）だけを渡さず、名前を警告として記録に残す。

### Requirement 10: 受け付けないとき・答えられないとき

**Objective:** As a SSTP を送る道具の作者, I want 受け付けられなかった理由が番号で分かること, so that 送り直すか、あきらめるかを決められる

#### Acceptance Criteria

1. When 正典に無いメソッド（`INSTALL` を含む）の SSTP の要求が届いた, the areka shall ゴーストに何もさせずに 501 を返し、メソッドの名前と送り主を記録に残す【Q1】。
2. If 宛先のゴーストの descript で `sstp.allowunspecifiedsend` が 0 で、喋らせる要求が宛先を名指していない【Q21】, then the areka shall ゴーストに何もさせずに 420 を返す。ほかに起動中のゴーストが居ても、代わりの宛先を探さない。
3. While 宛先のゴーストが起動の挨拶・終了・切り替え・読み直しの途中である, if `nobreak` の無い喋らせる要求が届いた, then the areka shall ゴーストに何もさせずに 503 を返す【Q12】。`nobreak` 付きの台本は、SHIORI の post の `nobreak` と同じ決まりで受け、受けられなければ 503 を返す。
4. Where `\t` の区間が在る（`sakura-time-critical` が着地している）, while 宛先のゴーストが区間の間である, if Owned でなく `nobreak` の無い喋らせる要求が届いた, then the areka shall イベントも送らずに 409 を返し、今の台詞を続ける【Q12】。
5. If ゴーストとのやり取りが失敗したか、処理の途中でゴーストが止まった, then the areka shall 500 を返す。
6. If ゴーストの返事が 10 秒以内に来ない, then the areka shall 408 を返す。既にゴーストへ渡した要求は取り消さず、後から届いた応答の台本は再生する。`EXECUTE` でも、始めた書き込みや書き出しは取り消さない【Q19】。
7. The areka shall SSTP の要求の誤りや失敗で、areka もゴーストも終了させない。

### Requirement 11: SSTP の台詞の中断を `OnSSTPBreak` で知らせる

**Objective:** As a ゴーストの作者, I want 利用者が SSTP の台詞を途中で止めたことを、自分の台詞の中断と分けて知れること, so that 正典どおりに書いた `OnSSTPBreak` の返事が働く

#### Acceptance Criteria

1. When 利用者が SSTP の台詞を中断した, the areka shall `OnBalloonBreak` の代わりに `OnSSTPBreak` をそのゴーストへ送り、応答の台本を再生する。Reference0〜2 は `OnBalloonBreak` と同じ値（止めた台本・スコープの番号・中断位置）とする【Q13】。
2. When 利用者が SSTP の台詞でない台詞（MCP から届いた台本を含む）を中断した, the areka shall 今までどおり `OnBalloonBreak` を送る【Q13】。
3. The areka shall `OnSSTPBreak` を送る時と送らない時（終了の途中など）を、`OnBalloonBreak` の今の決まりと同じにする。
4. When SSTP の台詞が別の台本に置き換えられた, the areka shall `OnSSTPBreak` を送らない。
5. When SSTP の台詞を読み終えた利用者がバルーンを閉じた, the areka shall 今までどおり `OnBalloonClose` を送る。
6. The areka shall SSTP の台詞かどうかを台詞の出どころで決め、画面に出す印の値の有無で決めない。
7. The areka shall `OnSSTPBlacklisting` を送らない【Q26】。

### Requirement 12: 台詞の印と送り主を渡す

**Objective:** As a ゴーストの利用者, I want 外の道具が出した台詞だと画面で分かること, so that ゴースト自身の台詞と区別できる

#### Acceptance Criteria

1. Where バルーンに SSTP の印を出せる（`balloon-markers` が着地している）, when SSTP の台詞が始まる, the areka shall 「SSTP で届いた」こと・送り主の名前・マーカーの文字列・表示の要否（8.5）を、印を描く側へ渡す。
2. When 要求の `Script` の台本が始まる, the areka shall 要求の `Marker` の値をマーカーの文字列とする。無ければマーカーの文字列を渡さず、送り主の名前（`from 送り主` と出る）だけを渡す【Q14】。
3. When 要求によるイベントへの応答の台本が始まる, the areka shall 応答の `Marker`、要求の `Marker` の順に、先に在る方をマーカーの文字列とする。応答の `Marker` を areka が読めないうちは、要求の `Marker` だけを見る【Q14】。While 8.5 で印を出さない台詞である, the areka shall 応答に `Marker` が在っても印も字も出さず、応答の `Marker` で送り主の名前を消さない。
4. When `nobreak` で待った SSTP の台本が始まる, the areka shall その要求の値を渡す。前に再生した台詞の値を使わない。
5. While バルーンに SSTP の印を出せない, the areka shall 要求を同じに受け付け、台詞を再生する。

### Requirement 13: `COMMUNICATE` で話しかける

**Objective:** As a ほかのアプリの利用者, I want 道具から言葉を送ってゴーストに返事をさせられること, so that 話しかける道具を areka でも使える

#### Acceptance Criteria

1. When `COMMUNICATE` の要求が届いた, the areka shall 宛先のゴーストへ `OnCommunicate` を応答の要る形（GET）で送り、応答の台本を、`Event` への応答の台本と同じ決まり（要件 7・8）で新しい台詞として始める。
2. The areka shall `OnCommunicate` の Reference0 を送り主【Q20】、Reference1 を `Sentence` の値、Reference2 以降を要求の Reference0 以降（番号を 2 つ増やす）とする（C21）。
3. When 要求に `Surface` が在る, the areka shall その値を変えずに `OnCommunicate` の要求の `Surface` の見出しに書く。
4. If `Sentence` が無いか空である, then the areka shall ゴーストに何もさせずに 400 を返す。
5. If 宛先のゴーストの descript で `sstp.allowcommunicate` が 0 である, then the areka shall ゴーストに何もさせずに 420 を返す。
6. When `OnCommunicate` への応答の台本を翻訳に通すかほかのゴーストへ喋りを知らせる, the areka shall 種類の語に `communicate` を入れる。レベルが `external` なら `remote` も足す。
7. When `OnCommunicate` への応答に、起動中の areka のゴーストへの宛先が在る, the areka shall ゴースト同士の会話（`ghost-communicate`）と同じ決まりで扱う。
8. The areka shall SHIORI/2.x のゴーストにも、`COMMUNICATE` と `GIVE` の `OnCommunicate` を送る。
9. When `Option` に `substitute` が在る, the areka shall 知らない語として扱う（正典が「SSP未実装」と書く旧仕様）。

### Requirement 14: `GIVE` を受ける

**Objective:** As a 古い SSTP の道具の利用者, I want 旧仕様の `GIVE` を送る道具にもゴーストが反応すること, so that 作り直されない道具も使い続けられる

#### Acceptance Criteria

1. When `Document` を持つ `GIVE` の要求が届いた, the areka shall 宛先のゴーストへ、Reference0 を `user`、Reference1 を `Document` の値とした `OnCommunicate` を送る（C22・C24）。
2. When `Song` を持つ `GIVE` の要求が届いた, the areka shall 宛先のゴーストへ、Reference0 を `Song` の値とした `OnMusicPlay` を送る（C24）。
3. When `Document` と `Song` が両方在る, the areka shall `Document` だけを使い、記録を残す【Q22】。If どちらも無い, then the areka shall 400 を返す。
4. The areka shall `GIVE` を `sstp.allowcommunicate` で断らない【Q22】。
5. The areka shall `GIVE` のイベントへの応答の台本を、`Event` への応答の台本と同じ決まり（要件 7・8）で扱う。

### Requirement 15: `EXECUTE` に答える

**Objective:** As a ゴーストの情報を使う道具の作者, I want 起動中のゴーストや一覧を問い合わせ、台本を使わずに命令できること, so that ゴーストを喋らせずに道具と連携できる

#### Acceptance Criteria

1. The areka shall 命令の名前を `Command` の値から読む。パラメータは、`Command` の大かっこの中のカンマ区切りか、`Reference0` 以降から読む。両方在れば大かっこの中を使う。`Command` が無いか空なら 400 を返す。
2. When 「EXECUTE の命令」の表で「在る」の命令が届いた, the areka shall 表の中身を追加データとして 200 で返す。返す値の無い命令が成功したときは 204 を返す。`GetStatus` は、当てはまる状態が無くても 200 とする。
3. The areka shall `EXECUTE` で台詞を始めず、今の台詞を止めず、台詞の印を変えない。
4. When 一覧の命令に答える, the areka shall 改行区切りで返す。`name` の無い物はフォルダの名前で返し、`GetNames` では本体側の名前の無いゴーストを除き、最後を空行で終える。並びは名前の一覧と UUID・metainfo の一覧で同じにし、インストールの中身が変わらなければ毎回同じにする。`GetVersion` は `areka/<版>`、`GetShortVersion` は `<版>` とする【Q24】。
5. When `GetProperty` が届いた, the areka shall 宛先のゴーストから見えるプロパティの値を返す。If その名前の値が無い, then the areka shall 204 を返す【Q24】。
6. When `SetProperty` が届いた, the areka shall 台本の `\![set,property]` と同じ決まりで書き、書き終えてから 204 を返す。If 値が空であるか、その名前に書けない, then the areka shall 書かずに 400 を返す【Q24】。
7. If 正典が「リモート不可」とする命令がリモートの要求で届いた, then the areka shall 何もせずに 420 を返す【Q24】。`GetFMO` には、パスを除き、窓の番号を伏せて答える。
8. When 表で「無い」の命令が届いた, the areka shall 何もせずに表の答えを返し、命令の名前を記録に残す。`SetTimeShift` ではエラーログに警告を残す【Q23】。
9. When 表に無い命令が届いた, the areka shall 501 を返す。When 表で「待つ」の命令が、元になる働きの着地の前に届いた, the areka shall 501 を返す。Where その働きが着地している, the areka shall 表の中身を返すか、同じ働きのタグと同じ決まりで実行する【Q28】。
10. When `DumpSurface` が届いた, the areka shall 指定されたスコープとサーフェスの画像を PNG で書き終えてから 204 を返す。パラメータは、正典の並び順と `--dir=` などの形の両方で読む。If 書き出すファイルの道（`prefix`・`..`・リンクを解いた後の道）が、1 枚でもゴースト・シェル・バルーンを置くフォルダの外になる, then the areka shall 1 枚も書かずに 400 を返し、エラーログに記録する【Q27】。
11. When `DumpSurface` に `アニメーションID` が在る, the areka shall 1 枚も書かずに 501 を返す。サーフェスの並びの `__system_surface_all__` と `__system_surface_defined__` は、正典の `\![execute,dumpsurface]` と同じ意味で読む。並びが無ければ何も書かずに 204 を返し、存在しない番号は飛ばして記録に残す。
12. When `MoveAsync` が届いた, the areka shall 台本の `\![moveasync]` と同じ決まりで窓を動かし始め、動き終わりを待たずに 204 を返す。If パラメータを読めない, then the areka shall 400 を返す。
13. While areka が読み取り専用で起動している, the areka shall `EXECUTE` で利用者のファイルと記憶に書かない。`DumpSurface` と、書けなかった `SetProperty` には 420 を返す。

### Requirement 16: SSTP over HTTP を受ける

**Objective:** As a JavaScript で道具を作る作者, I want HTTP で SSTP を送れること, so that ソケットを直に使えない環境からも送れる

#### Acceptance Criteria

1. When `/api/sstp/v1` に POST が届いた, the areka shall 本文を SSTP の要求として読み、Socket の SSTP と同じ決まり（要件 2〜15・17）で処理し、SSTP の応答を `Content-Type: text/plain` の本文に入れて返す。
2. The areka shall SSTP の応答が誤りの番号でも、HTTP の番号を 200 とする（C27）。本文が 4 MiB を越えたときも、HTTP の 200 に SSTP の 413 を載せる。本文の終わりは `Content-Length` で決め、最後の空行が無くても読む。
3. If `Content-Length` が無い, then the areka shall 411 を返す。If POST でない, then the areka shall 405 を返す。If `Content-Type` が `text/plain`（`charset` などの付記が在ってもよい）でない, then the areka shall 415 を返す。If `Host` が今の MCP の口の検査を通らない, then the areka shall 今までどおり 403 を返す。本文は SSTP の `Charset` で読む。どれでもゴーストに何もさせない。
4. If `Origin` がこの PC の中（`localhost`・`127.0.0.1`・`[::1]`）でない, then the areka shall MCP の口と同じ 1 つの検査で 403 を返し、ゴーストに何もさせない【Q25】。
5. The areka shall 出どころのレベルを、`Origin` がこの PC の中で、かつ要求の `SecurityLevel` が `local` のときだけ `local` とし、ほか（`Origin` が無いときを含む）は `external` とする（C8・C27）。`external` の台本で使えるタグの制限は、9.8 の今の制限だけとし、新しくは足さない【Q25】。
6. The areka shall `SecurityOrigin` を HTTP の `Origin` の値とし、要求の本文の `SecurityOrigin` を使わない。`Origin` が無ければ `null` とする（C8）。
7. When `Origin` がこの PC の中である, the areka shall その `Origin` のページが応答を読めるように、HTTP の応答で許可を返す。
8. The areka shall 接続を保つかを HTTP の決まりだけで決め、本文の SSTP の `Connection` を無視する（C27）。

### Requirement 17: Owned SSTP を受ける

**Objective:** As a ゴーストの作者, I want ゴースト自身の部品が送った SSTP を、ゴーストの内部の処理と同じに扱わせられること, so that 自分の道具からの台詞が、外からの要求と同じ制限で断られない

#### Acceptance Criteria

1. When SHIORI が読み込まれた（読み直しを含む）, the areka shall 推測できない新しい ID を作り、Reference0 に入れて `uniqueid` を応答の要らない形（NOTIFY）で送る。
2. When Socket で届いた要求の `ID` が、起動中のゴーストに最後に知らせた ID と一致した, the areka shall その要求を Owned の要求とする。HTTP で届いた要求では、`Origin` がこの PC の中でも、どの ID も一致とみなさない【Q16】。
3. Where areka が FMO を書く（`ghost-fmo` が着地している）, the areka shall 起動中のゴーストの FMO の識別 ID が `ID` に書かれた要求も、Owned の要求とする【Q16】。
4. When Owned の要求が届いた, the areka shall レベルを `local` とし、`sstp.allowunspecifiedsend`・`sstp.allowcommunicate`・`\t` の区間を理由に断らず、台本を MCP の `sakurascript` と同じ強さで再生する。種類の語には `owned` を足す。
5. When Owned の要求が宛先を名指していない, the areka shall ID の持ち主のゴーストを宛先にする【Q16】。
6. If `ID` がどのゴーストの ID とも一致しないか、`ID` を持つ要求が HTTP で届いた, then the areka shall 要求を断らず、普通の SSTP として扱い、一致しなかったことを記録に残す。
7. The areka shall 要求の `ID` の値と、17.1 で作った ID を、記録に書かない（`ghost-fmo` が自分の ID を書く記録は変えない）。

### Requirement 18: 記録・文書・確かめ

**Objective:** As a areka の開発者, I want SSTP の働きと今の働きが、テストと実機の両方で確かめられていること, so that `direct-sstp` がこの上に安全に足せる

#### Acceptance Criteria

1. When SSTP の要求に応答した, the areka shall 送り主・メソッド・宛先のゴースト・返した番号を 1 件の記録に残す。400 番台と 500 番台では、断った理由も残す。
2. The areka shall MCP の道具の定義・答え・宛先の決まり・割り込みの決まりを変えない。
3. The areka shall SHIORI の post とゴースト自身の台詞の動きを変えない。
4. The 決定論のテスト shall 次を固定する: 要求の読み（UTF-8 と Shift_JIS・ヘッダの順・壊れた要求・上限）、応答の組み立て、最初の行での SSTP と HTTP の振り分け、接続を保つ場合と切る場合、宛先と `IfGhost` の選び方、`Option` の各語、要件 10 の番号、`COMMUNICATE` と `GIVE` が送るイベントの中身、「EXECUTE の命令」の表の全部の行の答え、HTTP の口の番号とレベル、Owned の判定、`OnSSTPBreak` と `OnBalloonBreak` の分かれ方、`X-SSTP-PassThru-*` の往復。
5. When 実装が済む, the 実機の確かめ shall SSTP の送り手から 5 つのメソッドを Socket で、`SEND` を HTTP でも areka へ送り、台詞が出ること・応答が返ること・同じ番号で MCP も答えることを、1 体と 2 体の起動の両方で示す。
6. When 実装が済む, the 網羅台帳 shall SSTP の要求と応答・`X-SSTP-PassThru-*` の 2 行・`SecurityOrigin`・`uniqueid`・`OnSSTPBreak`・`OnSSTPBlacklisting`・`sstp.allow*` の 2 行・`sstp.alwaystranslate`・`OnCommunicate` の行を実際の対応に合わせ、対応していない命令とヘッダを `note` に書く。
7. When 実装が済む, the 説明の文書 shall 起動の引数の説明・影響の記録の呼び名の表・`doc/compat-architecture.md` を直す。`doc/compat-architecture.md` には、この文書で areka が決めた点と、SSP で測った結果を書く。次の 2 つは、正典と違う動きとして理由を添えて書く: ⑴ `Entry` を使わず 210 を返さないこと（値の形と返す中身が正典に無い。資料か SSP の測りが得られたら見直す）、⑵ `Origin` がこの PC の中でない HTTP の要求を 403 で拒むこと。`Origin` がこの PC の中のページからはインストールのタグまで動くことを、利用者向けの説明にも書く。
8. The areka shall 「測る」と書いた議題のうち、実装の前に SSP で測れた物を結果に合わせて直し、測れなかった物を文書に残す。

# ギャップ分析: sstp-receive

2026-12-30 に、クラウドの Linux で `main` 相当のコードと文書を読んだ結果である。ビルド・テスト・Windows での実行・SSP での測りはしていない。要件はまだ承認されていない。

パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`talk/`＝`crates/areka-talk/src/`、`mcp/`＝`crates/areka-mcp/src/`、`app/`＝`crates/areka/src/`、`runtime/`＝`crates/areka-runtime/src/`、`session/`＝`crates/areka-session/src/`。行番号は今のコードのもの。

## 1. 要約

- **再生の側は土台が在る。** 台本とイベントの入口、待ちの列、翻訳、組のヘッダの往復、中断の知らせは kanade に在る。足すのは、頼み手の種類、要求の `Script` への切り替え、応答に載せる台本の取り出しである。
- **まるごと無いのは線の側である。** SSTP の読みと応答、最初の行での振り分け、接続を保つこと、MCP の道具でない要求を UI スレッドへ渡す道、`EXECUTE` の大半が無い。
- **要件に直すべき点が 14 件在る**（9 章）。重いのは、⑴ 交代モードで隠れたゴースト（5.10）、⑵ 読み直しの途中のゴースト（10.3）、⑶ 413 の応答が相手に届かない（2.7）、⑷ `external` の台本に実行の制限がほぼ無い（16.5）、⑸ `DumpSurface` の `prefix` で出力先の外へ書ける（15.10）、の 5 つである。
- **この spec の中で解けないと分かった物は `Entry` の形だけである**（Q7）。応答を台詞の終わりまで待つ仕組みは作れるが、`Entry` の値の形と返す中身が正典に無い。
- **規模は XL、危険は中から高。** 目安は 41〜54 タスク。

## 2. 今のコード

### 2.1 待ち受けと HTTP

| 事実 | 根拠 |
| ---- | ---- |
| 受けた接続を、中身を見ずに全部 hyper の HTTP/1.1 へ渡す | `mcp/server.rs:166` の `accept_loop` |
| tokio は `mcp` スレッドの中の 1 スレッドだけ。終了では、開いた接続を待たずに捨てる | `mcp/server.rs` の `run` |
| `Origin` と `Host` の検査は、パスを見る前に全部へかかる | `mcp/dispatch.rs:88`、`mcp/gate.rs` の `check` |
| `Host` が無いか、この PC の中でなければ 403 | 同上。HTTP の SSTP にもかかるが、要件には書かれていない |
| 本文の上限は 4 MiB。越えると HTTP の 413 | `mcp/dispatch.rs:29` |
| UI スレッドへの橋は道具の型に固定されている | `mcp/tools/bridge.rs` の `ToolRequest`（`ToolCall`）と `ReplyTo`（`ToolOutcome`） |
| 上限は 10 秒。過ぎても頼みは取り消さず、後の返事を捨てる | `mcp/tools/mod.rs:38` の `REPLY_WAIT`、`bridge.rs` の `call` |

`areka-mcp` は「ワークスペース内の依存は `areka-actor` だけの葉」と `structure.md` に書かれている。`StatusCode` を使うのは `dispatch.rs` だけ、という決まりも在る。

### 2.2 本体の側

| 事実 | 根拠 |
| ---- | ---- |
| 起動中のゴーストは起きた順で、実行系の無い席を数えない。読み直しの途中と切り替えの途中の席は入らない | `app/mcp/resolve.rs:41` の `active` |
| 読み直しの途中を数える `active_or_reloading` は `get_status` だけが使う。本体側名は `None` になる | `app/mcp/resolve.rs:71` |
| 名指しが無ければ、表示中の席、無ければ最後の席 | `app/mcp/resolve.rs:218` の `resolve_displayed` |
| `ghost_name` は、`name`・本体側名・フォルダのどれでも当たる | 同上。SSTP のように `name` だけ、本体側名だけで照らす関数は無い |
| 隠れていて台本が順番を待っている席には、台本もイベントも送らずに断る | `app/mcp/mod.rs:129`、`session/ghost_swap/mod.rs:91` の `withhold_event` |
| 後から答える置き場は `ToolOutcome` に固定されている | `app/mcp/mod.rs:168` の `later` |

### 2.3 kanade

| 事実 | 根拠 |
| ---- | ---- |
| 頼みの入れ物は `SstpAsk`。出どころ・送り手・`strict`・`nobreak`・`notranslate`・組を持つ | `kanade/schedule/sstp.rs:34` |
| 作り手は MCP の 3 つと SHIORI の post だけ。`KanadeMsg` の側は `strict` しか運ばない | 同 `:50-100`、`kanade/msg.rs:343-358` |
| 受け付けの判定は、定常で、起動の挨拶でなく、終了と切り替えの保留が無いこと | `kanade/schedule/sstp.rs:132` の `accepts` |
| `nobreak` の台本は、起動の途中でも列に入る | 同 `:196` の `queue_send` と `is_live_phase`（`kanade/schedule/mod.rs:499`） |
| `nobreak` でも、イベントは `accepts` が偽なら送らない | 同 `:259` の `on_notify` |
| 応答に台本が無ければ何もしない。要求の `Script` へ切り替える道は無い | 同 `:378` |
| 結果の台本は SHIORI が返したまま（翻訳の前）。SEND の結果は台本を持たない | `kanade/sstp.rs` の `SstpNotifyOutcome`・`SstpSendOutcome` |
| 翻訳は同じ依頼の処理の中で終わり、返事はその後に 1 回送られる | `kanade/actor.rs` の `drive_translating` |
| `X-SSTP-PassThru-` の頭は、応答から集める一覧に既に在る | `crates/areka-shiori-client/src/pass_thru.rs` |
| 組の検査は 1 つ誤ると全体を断る | `kanade/pass_thru.rs:30` の `PassThru::new` |
| `SecurityOrigin` は常に `null`。型も `&'static str` | `kanade/request_origin.rs:44`・`:116` |
| 送り主の名は `Areka`・`Mcp`・`Ghost` の 3 つ | 同 `SenderName` |
| 最後に再生した台詞の送り手と出どころは、中断のときに読める | `kanade/schedule/balloon_events.rs` の `ShownTalk`（`origin`・`sender`） |

`OnCommunicate`・`OnMusicPlay`・`uniqueid`・`OnSSTPBreak`・応答の `Marker`・`ValueNotify`・`sstp.allow*` を扱うコードは、本番のどこにも無い。任意の名前のイベントは `EventId::Sstp` と `EventId::PassThru` が許可の表を通らずに送れるので、前の 2 つを送るのに許可の表の行は要らない。

### 2.4 1,000 行に近いファイル

`kanade/actor.rs` 968、`kanade/schedule/steady.rs` 954、`kanade/schedule/mod.rs` 831、`kanade/schedule/events.rs` 815、`kanade/msg.rs` 770。`actor.rs` には 3 本の SSTP の腕が在るので、腕を足す前に `actor_sstp.rs` へ移す必要が在る。

## 3. 要件と資産の対応

印: 無＝作る、足＝今の物を広げる、制＝ほかの決まりに縛られる、調＝調べが要る。

| 要件 | 今在る物 | ギャップ |
| ---- | ---- | ---- |
| 1 番号の共有 | `accept_loop`・`port.rs` | 足: 最初の行を見て分ける。番号の決まりは触らない |
| 2 要求の読み | `areka-shiori-client` の `Charset`（encoding_rs） | 無: 読み手。無: OS の標準の文字コードでの読み |
| 3 応答 | なし | 無: 組み立て。足: 翻訳の後の台本を kanade から返す |
| 4 接続を保つ | なし（HTTP の分は hyper が持つ） | 無: 続けて読む輪・本数・待ち時間 |
| 5 宛先 | `resolve.rs` | 足: 窓の番号・本体側名だけ・`name` だけの照合、読み直しの途中の席 |
| 6 `IfGhost` | descript の `sakura_name`・`kero_name`（`GhostNames`） | 無: 組と選び（純粋な関数） |
| 7 台本とイベント | `on_send`・`on_notify` | 足: 要求の `Script` への切り替え |
| 8 `Option` | `nobreak`・`notranslate`・`strict` は在る | 無: `notify`。足: `sstp.alwaystranslate`・`nodescript` |
| 9 出どころ | `ScriptOrigin`・`PassThru`・`script_restriction.rs` | 足: Owned でない SSTP の値、送り主、`SecurityOrigin`、種類の語、影響の呼び名 |
| 10 断り | `accepts` と結果の型 | 足: 503・409・500・408 を分ける |
| 11 中断 | `balloon_events.rs` の `Cause::Break` | 足: 名前の選び分け |
| 12 印 | 設計だけ（`balloon-markers`） | 制: 5 章 |
| 13・14 `COMMUNICATE`・`GIVE` | 任意の名前の GET | 足: `Surface` の見出し、descript の読み取り |
| 15 `EXECUTE` | 6 章 | 無: 命令の読みと振り分け。足: 個々の働き |
| 16 HTTP | `dispatch.rs`・`gate.rs` | 足: パス 1 つ。制: 検査がパスより前に在る |
| 17 Owned | `SstpKind::Owned`・`ScriptOrigin::MCP_NOTIFY` | 無: ID の作り・控え・`uniqueid` の通知 |
| 18 記録と確かめ | 記録の決まり・`testkit.rs` の手書きの HTTP | 足: SSTP の送り手のテストの部品 |

### 実装で間違えやすい所

1. **要求の `Script` に切り替えた台本は、今のままでは翻訳されない。**翻訳へ預ける出口の規則は、応答が台本のときだけ働く（`kanade/schedule/translate.rs` の `capture`）。応答が台本なしのときは、`on_send` と同じく `translate::defer` を直に呼ぶ必要が在る。
2. **種類の語は送り手の名前で決まっている。**`kanade/schedule/talk_spoken.rs:58` は、送り手が MCP の `sakurascript` かどうかだけを見て上書きする。`OnTranslate` の Reference1 も固定の文字列 `sstp-send,owned` である（`kanade/schedule/events.rs:682`）。両方を、頼みが持つ種類から作る形に替える。
3. **捨てた post の見分けは送り主が `Areka` かどうかである**（`kanade/schedule/sstp.rs:228`）。Owned の SSTP に `Areka` を使うと、post として扱われる。
4. **`OnSSTPBreak` の台本は、記録に出さない一覧にも足す。**`kanade/private_event.rs:6` の `SCRIPT_CARRIERS` に無いと、通知の文を含む台本が記録に出る。
5. **`nobreak` を受けられたかの答えは、`accepts` では決められない。**列に入れたかどうかを別に返す必要が在る。
6. **`TalkSender` の種類を足すと、`match` の在る所は 3 か所止まる**: `runtime/script_impact.rs:27`、`talk/meta.rs:75`、`kanade/schedule/sstp.rs:107`。`matches!` を使う `talk_spoken.rs:59` と `session/ghost_swap/board.rs:76` は止まらないので、目で見る。
7. **タグの制限は、そのまま効く。**`ScriptOrigin::is_external_treated` は、レベルが `local` でも Owned でない SSTP なら真になる（`talk/origin.rs:192`）。9.8 は `SstpKind::NotOwned` を入れるだけで満たせる。

## 4. 受け口の作り方

### 4.1 最初の行の見分け

| 案 | 中身 | 良い点 | 悪い点 |
| ---- | ---- | ---- | ---- |
| A 覗くだけ | `TcpStream::peek` で行がそろうまで見る | 読んだ分を戻す手間が無い | 途中まで届いた状態では `peek` がすぐ返り続け、CPU が空回りする。待ち時間を挟むと遅れる |
| B 読んで継ぎ足す | 判断に要る分だけ読み、`Cursor` と残りの流れをつないで hyper へ渡す | 空回りしない。tokio の `chain` と `join` だけで書ける | tokio の機能 `io-util` を `areka-mcp` の `Cargo.toml` に足す |
| C 別の番号 | SSTP だけの待ち受けを作る | 振り分けが要らない | 要件 1.3 に反する |

**B を勧める。**判断は、最初の空白の次の 5 バイトが `SSTP/` かで付く。5 バイトのどこかが違った時点で HTTP へ渡せば、今の HTTP の動きは変わらない。hyper の待ち時間は渡した後に始まるので、見分けの間にも上限の時間が要る。

ブラウザの HTTP の要求は必ず `POST /… HTTP/1.1` で始まり、`SSTP/` の形にはならない。よそのページが Socket の SSTP を装う道は無い。

### 4.2 SSTP の読み書きを置くクレート

| 案 | 良い点 | 悪い点 |
| ---- | ---- | ---- |
| A `areka-mcp` の中の `sstp/` | クレートが増えない。受け口と近い | `direct-sstp` は窓の側から同じ読み手を使う。`areka-session` に置くことになれば、MCP のサーバー一式に依存する |
| B 新しい葉のクレート（例 `areka-sstp`。依存は encoding_rs と、標準の文字コードを引く Win32 だけ） | 純粋な関数だけになり、`direct-sstp` がどこに在っても使える | `structure.md`・`tech.md` の登記が 1 つ増える |
| C `areka-shiori-client` に足す | 文字コードの型 `Charset` をそのまま使える | SHIORI の通信と無関係の物が入る |

**B を勧める。**`crates/crate-survey/limits.toml` の今の 5 行（型の再公開と、`areka-placement` の依存）には、どの案も触れない。`crate-tangle-interface` が足す行も背骨の依存だけである。ヘッダ・`Option`・`IfGhost`・`EXECUTE` のパラメータの読みまで B に置けば、Windows なしのテストで固められる。

### 4.3 だれが要求を実行するか

| 案 | 中身 | 良い点 | 悪い点 |
| ---- | ---- | ---- | ---- |
| A MCP の道具に写す | `ToolCall::Sakurascript` などに直して今の `dispatch` へ渡す | 新しい道が要らない | `Option`・送り主・組・番号の区別を運べない。`NG:` の文から番号を作ることになる。18.2 の「MCP を変えない」も守りにくい |
| B 橋だけを分け合う | `ReplyTo`・`Pending`・`later` の返事の型を総称にし、SSTP の受け口と振り分けは `app/sstp/` に新しく作る | 待ちの上限・捨てる決まり・終了の途中の扱いを写さずに済む | MCP の共有ファイル（`bridge.rs`・`mcp/mod.rs`・`resolve.rs`）の型が少し変わる |
| C 橋も別に作る | 今の橋を写す | MCP に 1 行も触らない | 同じ仕組みが 2 つになる |

**B を勧める。**kanade へ送って後から答える `ask_kanade` も、記録の名と返事の型を外から渡せば両方で使える。

kanade の側は、SSTP の頼みを運ぶ `KanadeMsg` を 1 つ足す。中身は、台本・イベント・`Reference`・`Option`・送り主・出どころ・印・組・`Surface` を持つ値 1 つと、返信端である。MCP の 3 つの依頼は変えない。

### 4.4 全体の進め方

- **案 1 今の物を広げる**: 4.2 の A と 4.3 の A。新しいファイルは少ないが、要件 3・9・10 を満たせない。
- **案 2 全部新しく作る**: 4.2 の B と 4.3 の C。MCP から離せるが、宛先・待ちの上限・終了の扱いが 2 組になる。
- **案 3 混ぜる（勧める）**: 線の読み書きと `EXECUTE` は新しく作り、橋・宛先・kanade の腕は今の物を広げる。

## 5. 隣の spec との約束と食い違い

設計が `main` に在るもの。どれもコードはまだ無い。

| spec | 守る約束 | 食い違い・直す所 |
| ---- | ---- | ---- |
| `balloon-markers` | `SstpAsk::show` と `Waiting::show`（`Option<SstpShow>`）に、`sender`・`marker`・`visible` を入れる。文字の層には触らない（設計 966〜1001 行） | 要件 12 と合う。`nodescript` は `visible: false`。空の文字列は「無い」と同じ扱い |
| `ghost-communicate` | `Annotated` と `split_notes` で `Marker` を読む。`SpokenKinds::communicate`、`MountModel::allow_communicate` を使う | **食い違い**: `marker_show` の表は、コミュニケートでないイベントの応答に `Marker` が在ると、`sender` を空、`visible` を真で上書きする（設計 551〜557 行）。このままでは、SSTP の応答で送り主が消え、`nodescript` も効かない。SSTP の頼みでは `ask.show` の `marker` だけを替える行を足す |
| 同上 | `CommunicateHead` が `Surface` を運ぶ | `OtherGhost` のイベントだけの欄である。SSTP の `OnCommunicate` は、`Surface` と `X-SSTP-PassThru-*` の両方を運ぶので、`EventId` の側に置き場が要る |
| 同上 | 2.x の SHIORI には、ゴースト同士の `OnCommunicate` を送らない（`v3_only`） | 外から頼まれた分は止めない（設計 396〜397 行）。SSTP の `COMMUNICATE` は 2.x にも `OnCommunicate` として届く。要件に書かれていない |
| `ghost-uuid` | 席の `RunningUuid::uuid` と比べる。一覧は `UuidKeys` から答える。後に着地した方がつなぐ（設計 510 行） | 要件 5.4・15.9 と合う。`UuidKeys` の写しを返す口は、使う側が足す |
| `ghost-fmo` | 識別 ID は `areka_fmo_head_{プロセス番号}_{load}`。`load` は SHIORI の読み込みごとに増える（設計 86・407 行） | **食い違い 2 つ**: ⑴ 形が決まっているので推測できる。17.1 の「推測できない」の意味が 17.3 で弱まる。⑵ 同 spec は `fmo_rows_written` にこの ID を書く（設計 462 行）。17.7 の「`ID` の値を記録に書かない」と合わない |
| `sakura-time-critical` | 区間の判定は `kanade/schedule/time_critical.rs` の `stage`。`accepts` には足さない | 409 は、`stage` が `Inside` かどうかを見る別の判定にする。`accepts` に足すと MCP と post も断られ、同 spec の 4.2 に反する |
| `overlap-offscreen-events` | `accepts` から `is_greeting` を取り出す（設計 100・175 行） | 同じ関数に触る。後の側が合わせる。中身の食い違いは無い |
| `file-watch-directives` | `\![execute,filewatch,…]` を、外部扱いの台本では断る（`enforced: true`） | Owned でない SSTP に自動で効く。`EventId` の送出の檻を `actor_egress.rs` へ移すので、檻に腕を足す場所が変わる |
| `makoto-dll-host` | 翻訳の口 `TranslateSeams` の中で MAKOTO を呼ぶ | `notranslate` と `sstp.alwaystranslate` は、口を呼ぶかどうかだけを決める。つなぎの作業は要らない。MAKOTO の待ちは 10 秒の上限に入る |
| `tasktray-balloon`・`tasktray-ghost-icon` | タグの読み取りと、席ごとの送り口 | 読み取りの関数は `pub(crate)` なので、`EXECUTE` から呼ぶには公開が要る。前者は「外から来た台本」を `TalkSender::Tool` で見分ける（設計 679 行）ので、SSTP の種類の行が要る |
| `property-catalog-lists` | 入っているゴーストとバルーンの控え `GhostLists` を持つ | 着地していれば `GetGhostNameList` と `GetBalloonNameList` に使える。無ければ、UI スレッドでフォルダを読む `list_ghosts`（`crates/areka-ghost/src/catalog_roots.rs:186`）になる。同 spec は、遅い置き場が UI を止めることを避けている |

### `crate-tangle-interface`（作業中）で古くなる名前

> 今の形: `crate-tangle-interface` は着地済みで、下の表は「着地した後」の列が今の名前である。`mcp::register` は `body_register.rs` の `register_body` が呼ぶ。

| 今の名前 | 着地した後 |
| ---- | ---- |
| `GhostSeats` → `GhostSession` の `runtime()`・`kanade()`・`names()`・`ghost_dir()` | `areka-interface` の `seat_ghost`・`seat_kanade` と `SeatGhost`。`resolve.rs` と、SSTP の新しい入口の全部が当たる |
| `areka_session::reload::ReloadInFlight` | `areka-interface` の `reload_in_flight.rs` |
| `session/ghost_swap/` の盤（`withholds_events`・`is_hidden`） | `areka-interface` の `SwapBoard` |
| `BodySystems::after_input` を通した `mcp::register` | 束が消える。本体が自分の系を自分で登録する |
| 受け口の送出端の束 `CueSinkSources` の持ち主 | `SeatedSession`（`EXECUTE` の `MoveAsync` が使う） |

`runtime/script_impact.rs`・`script_restriction.rs`・`move_cue.rs`、`areka-kanade`、`areka-talk`、`areka-mcp` は動かない。この spec の設計は、同 spec の着地の後の名前で書くのがよい。

## 6. `EXECUTE` の命令ごとの資産

| 命令 | 使える物 | 足す物 |
| ---- | ---- | ---- |
| 名前を 1 つ返す 4 つ | `GhostNames`（`crates/areka-parsers/src/package/model.rs:96`）・`currentghost.*` のプロパティ | 読みだけ |
| 名前の一覧 4 つ | `list_ghosts`・`list_balloons`・`list_all_shells`・`sakura_name` | 並べるだけ。走査を UI スレッドの外へ出すかは設計で決める |
| 版 2 つ | `KanadeConfig` の `baseware_version`・`baseware_name` | 読みだけ |
| `GetStatus` | `KanadeMsg::StatusQuery` と `StatusQueryReply::render`（`app/mcp/get_status.rs`） | 返事の写しだけ |
| `GetProperty` | `sylphya_reader().resolve_dotted_str`（`app/mcp/get_property.rs`） | 返事の写しだけ。kanade を通らない |
| `SetProperty` | 書きの列 `app/write_queue.rs` と、`WriteOutcome`（書けた・断った・読み取り専用） | `\![set,property]` と同じ層（`ghost_layer_port`）で書き、結果を番号に写す |
| `MoveAsync` | `MoveCueSink`（`runtime/move_cue.rs:430`）。合図 1 つを渡せば、読みと送りを行う | 受け口を台本の外から作って呼ぶ道。読めなかったことを 400 にするには、`parse_move_command` の結果を先に見る |
| `DumpSurface` | 単体の合成（`app/mcp/dump_surface.rs`）・PNG（`app/png_image.rs`）・番号の並びの読み（`app/offline_dump/surface_list.rs`） | 複数枚の書き出し・出力先の検査・ゼロ位置の切り出し・`__system_surface_all__` と `__system_surface_defined__` |

正典の命令は 33 個で、要件の表と数も名前も合った。

## 7. 未決の議題への答え

根拠が要件の仮の答えを変えるか、強めるものだけを書く。書いていない Q1・Q5・Q6・Q10・Q12・Q15・Q17・Q20〜Q23・Q26・Q28 には、新しい材料が無かった。

| 番号 | 判定 | 根拠 |
| ---- | ---- | ---- |
| Q2 | 仮の答えのまま | 正典に決まりは無い。`resolve_displayed` がそのまま使える |
| Q3 | 理由を直す | SSP のヘルプ「設定：接続(2)」は、通常の設定を「SSTPの Ghost ヘッダでゴーストを指定し、Script ヘッダでスクリプトを渡したときだけ起動する」と書く。「一切起動しない」は既定ではない。仮の答えは SSP の既定と違うと書く必要が在る |
| Q4 | 仮の答えのまま。測る | 正典は、複数の起動での宛先を書いていない |
| Q7 | **強まる。範囲は広がる** | 7.1 |
| Q8 | 作れる | 翻訳は同じ依頼の中で終わるので、再生の開始の台本を返事に載せられる。`nobreak` の扱いも仮の答えのままでよい |
| Q9 | 仮の答えのまま。測る | `method_send` の頁は「SHIORIの応答に含まれるヘッダが透過される」と広く書く。今の仕組みが集めるのは 2 つの頭だけで、広げるには応答の読み手を変える |
| Q11 | **この spec の中で作れる** | 7.2 |
| Q13 | 仮の答えのまま。作れる | `ShownTalk` の送り手で分けられる |
| Q14 | 変わる所が在る | `balloon-markers` は MCP の名前を `MCP (local)` に固定した。SSTP の送り主にも付くかは測るまで分からない。5 章の `ghost-communicate` との食い違いも直す |
| Q16 | **`uniqueid` は作れる。FMO の ID は受け方を狭める案を足す** | 7.3 |
| Q18 | **直す必要が在る** | MCP は、隠れていて台本が待っている席への要求を断る（9 章の 1） |
| Q19 | 直す必要が在る | 応答の後に残ったバイトの扱いが無い（9 章の 3） |
| Q24 | 強まる | 華和梨の `getproperty` は「存在しないプロパティ(204)」、`setproperty` は「SSPは空の値を受け取らず、400になる」と書く。`GetVersion` の形だけは材料が無い |
| Q25 | **今の案でよい。ただし理由を直す** | 7.4 |
| Q27 | **作れる。検査を足す** | 7.5 |

### 7.1 Q7（`Entry` と 210）

- SSP のヘルプは、`Entry` の有無によらず「選択肢付きのSSTP」について書いている。「送信元に選択した選択肢を送り返すために、選択肢を選択するまで他のSSTPが来ても再生されない状態になる」が通常で、「選択肢付きSSTPでブロックしない」を ON にすると変えられる。
- 仮の答え（すぐ応答する）は、この設定を ON にした SSP に近い。SSP に在る動きなので採れる。ヘルプの注意も当たる: 選択肢を返してもらう前提の道具は動かない。
- **仕組みは作れる。**台本の終わりを依頼に結びつける控えは、`Tag` 付きの post のために在る（`kanade/schedule/host_complete.rs` の `CompleteState`）。最後まで再生したか、割り込まれたかも分かる。選んだ選択肢は選択の帳簿が知っている。
- **解が無いのは形である。**`Entry` の値の書き方、選んだ選択肢を応答のどこに書くか、210 を返す条件は、正典にも SSP のヘルプにも無い。旧い SSTP/1.2 の説明が在る外のサイト（`usada.sakura.vg`）は、この環境から届かなかった。測るか、開発者が資料を示すまで決められない。
- 採る場合は、応答が台詞の終わりまで延び、10 秒の上限（10.6）・切断・待つ列・切り替えの全部と組み合わさる。**新しい約束なので、上のモデルで設計する理由になる。**

### 7.2 Q11（`Option: notify`）

「台本の一部のタグだけを、今の台詞の外で実行する」仕組みは、パラレルの 1 本として既に在る。`Action::StartParallel` は、今の台詞・選択肢・待つ列に触らず、翻訳もしない。流れで使えるタグの表は `crates/areka-sakura/src/parallel.rs:41` の `APPLIED_COMMANDS` である。

| 案 | 中身 | 評価 |
| ---- | ---- | ---- |
| A 表に足す | `get,property`・`set,property`・`raiseother`・`notifyother` を今の表に足す | パラレルの台本の動きが変わる。18.3 に反する |
| B 別の表を使う（勧める） | 再生の開始に「notify の台本」の印を足し、同じ読み分けで別の表を引く | 2〜3 タスク。並行の形は新しくない |
| C 作らない | `notify` を知らない語として扱う | 要求の台本が今の台詞を切るので、送り手の意図と逆になる |

イベントを NOTIFY で送る道は、任意の名前の NOTIFY を組む所だけが無い。`\![sound]`・`\![set,trayicon]`・`\![timerraiseother]` は、正典の表に在るが areka に受け口が無い。8.6 が名前を並べているので、それらが着地するたびに古くなる。

### 7.3 Q16（`uniqueid` と Owned）

- ID を UI スレッドの側で作り、席に置いてから起動の入力として kanade へ渡せば、判定はその場で終わる。SHIORI の読み直しでも起動の入力は組み直される。新しい並行の形は要らない。
- 推測できない値は、OS の乱数（`rand` の `rngs::SysRng`）から 16 バイトを直に取って作る。`rand` はワークスペースに在るので、`areka-kanade` の依存に 1 行足すだけで済む。標準の `RandomState` は、暗号に使える強さを標準ライブラリが約束していないので使わない。
- `uniqueid` を送る時点は正典に無い。起動の台本の前に置くのが自然だが、起動の並びを固定するテストが多く、`ghost-communicate` の `BootLineup` や `os-state-events` の相とも並ぶ。
- FMO の ID を受けるのは正典どおりである。同じ PC の中のアプリは、もともと `SecurityLevel: local` を名乗れるので、増える危険は小さい。ただし HTTP では、`Origin` の無い要求が ID を当てるだけで `external` から Owned に上がる。FMO の ID を Socket だけで受ける案を議題に足す。
- **確かめが要る場面**: Owned の主な使い道は、SHIORI や SAORI が自分のゴーストへ送ることである。SHIORI が返事を作る途中で同期に送ると、kanade はその SHIORI を待っているので、`SEND` は 10 秒後の 408 まで返らない。届いた台本は後で再生される（10.6）。`GetProperty` と一覧は kanade を通らないので、すぐ返る。正典の 409 には「他のリクエストの処理中」が在る。kanade が往復の中に居ることを見て、台本だけを列に預けてすぐ答える案も在るが、受け付けの約束が変わる。

### 7.4 Q25（この PC の外の `Origin`）

- 仮の答え（403）で、この spec は閉じられる。今の検査がそのまま使える。
- ただし理由は半分しか当たらない。正典の「強い制約」は、**この PC の中の `Origin` でも `SecurityLevel: local` が無ければ**かかる（「Originがlocalhost、かつSSTPのSecurityLevelがlocalの場合のみ緩和」）。16.5 の `external` の要求は受けるのに、`external` の台本が使えるタグの制限は、今は `\![enter,nouserbreakmode]` の 1 つだけである（`runtime/script_restriction.rs`）。`external` でも `\![execute,install,…]` は動く。
- 制限を作る材料は在る。タグごとの影響の段の表（`runtime/impact_table.rs`）が、低・中・高を既に分けている。

| 案 | 中身 | 規模と危険 |
| ---- | ---- | ---- |
| A 403 のまま（仮の答え） | 外の `Origin` を断る。`external` の制限は足さないと明記する | 0 タスク。正典と違う |
| B 制限だけ作る | `external` の SSTP では、段が中か高のタグを実行しない。外の `Origin` は 403 のまま | 2〜3 タスク。段の表は記録のために作られたので、止める目的で足りるかを全部の行で見る必要が在る |
| C 正典どおり受ける | B に加え、外の `Origin` を `external` として受け、`EXECUTE` のリモート不可も効かせる | 4〜5 タスク。開いた Web ページの全部が相手になる。**新しい安全の約束なので、上のモデルで設計する理由になる** |

A を勧める。B は話し合いで決める。

### 7.5 Q27（`DumpSurface`）

- 仮の答えは正典と合う。`\![execute,dumpsurface]` の頁は「出力先が制限範囲外の場合は何も出力せず、エラーログに記録される」と書く。
- 置き場の並びは `areka-session` の `roots/` に在るので、出力先が中に在るかを調べられる。
- 抜けは `prefix` である。今の `png_path`（`app/offline_dump/render.rs:136`）は、頭の文字列の `\` と `/` を出力先からの相対の道にする。`prefix` に `..\..\` を書けば外へ出られるので、最後のファイルの道で検査する。`..` とリンクを解いた後の道で比べることも要る（正典は `ExtractArchive` で同じ穴を塞いだと書いている）。

## 8. 設計で決めること

1. SSTP の読み書きを新しい葉のクレートに置くか（4.2）。
2. 返事の橋を総称にして MCP と分け合うか（4.3）。
3. SSTP の頼みを運ぶ `KanadeMsg` の形と、返事の型（始めた台本・列に入れた台本・応答のヘッダ・断りの種類）。
4. `actor.rs` の SSTP の腕を先に移すか。
5. `RequestOrigin` に `SecurityOrigin` をどう持たせるか。今の定数を保つなら、省ける欄を足す。
6. 送り主の種類（`SenderName`）と送り手の種類（`TalkSender`）の新しい値と、影響の記録の呼び名（例 `sstp:<送り主>`）。
7. 種類の語 `SpokenKinds` の分け方。今の 1 つの真偽を、`sstp-send`・`owned`・`remote` に分ける。`communicate` は `ghost-communicate` と同じ欄にする。
8. `Surface` と組の両方を運ぶイベントの形（5 章）。
9. 起動の並びの中で `uniqueid` を送る位置。
10. 名前の一覧の走査を、どのスレッドで行うか。
11. `external` の台本の制限を作るか（7.4）。
12. SHIORI の返事の途中に届いた `SEND` の扱い（7.3）。
13. `crate-tangle-interface` の着地を実装の着手の条件にするか。
14. `balloon-markers` と `ghost-communicate` が先に着地したときと、後のときの、それぞれの作業の分け方。

### 設計の前に調べること

- 切断のときに残ったバイトが在ると、Windows で応答が失われるか。残りを読み捨てる長さと時間。
- OS の標準の文字コードの引き方。`CP_ACP` を読む関数は `areka-shiori-client` の非公開の物だけである。
- `Entry` と、選択肢の在る台本への SSP の応答（測りか、旧い仕様の資料）。
- `Charset` の付いた `Content-Type`（`text/plain; charset=…`）を SSP が受けるか。

## 9. 要件の不備

1. **5.10・Q18 が、そのままでは両立しない。**5.10 は「要求を断らず、MCP から届いた台本と同じ」と書くが、MCP は、隠れていて台本が順番を待っているゴーストへの要求を断る（`app/mcp/mod.rs:129`）。断る番号を 10 章に足すか、MCP と違って受けると書く。断るなら、正典の「他のリクエストの処理中」に当たる 409 が合う。
2. **10.3 と 5 章で、読み直しの途中の答えが食い違う。**10.3 は 503 と書く。読み直しの途中の席は実行系が無いので、起動中の一覧に入らない（`resolve.rs:41`）。名指しなら 5.5・5.6 で 404、名指しなしでは別のゴーストに届くか 5.11 の 503 になる。切り替えの途中の席も同じである。どの番号にするかと、`IfGhost` の相手に数えるかを決める。
3. **2.7 と 4.7 の応答が、相手に届かないことが在る。**「残りを読まずに切断する」と、読んでいないバイトが残ったまま閉じるので、OS が接続をリセットし、413 が失われうる。応答を書き、書きの側を閉じ、上限の時間と長さの中で残りを捨ててから閉じる、と直す案を勧める。要求の空行の後に余分なバイト（ゼロ終端など）を付ける古い道具でも同じことが起きる。その余分なバイトの扱いも書かれていない。
4. **16.5 が `external` の台本に何を許すかを書いていない。**Q25 の理由（Web ページがインストールを起こせる）は、`external` で受ける要求にも当たる（7.4）。
5. **15.10 が `prefix` で外へ書けることを塞いでいない**（7.5）。サーフェスの並びを省いたときの答えも無い。正典は「何も出力されない」と書く。204 か 400 かを決める。`__system_surface_all__` と `__system_surface_defined__`、存在しない番号の扱いも無い。
6. **9.1 が、要求の `Script` を翻訳に通すときの `OnTranslate` の見出しを決めていない。**MCP の台本では `SenderType` は `internal` である（`talk/origin.rs:138`・SSP の実測）。SSTP の台本で `external,sstp` にするのか、`Sender` に送り主を書くのかを書く。
7. **7.6 が CR と LF を挙げていない。**改行は CR+LF だけなので、値の中に単独の CR や LF が入りうる。kanade の検査は CR・LF・NUL の 3 つを断る（`kanade/sstp.rs` の `validate_notify`）。3 つとも 400 と書く。`Sender`・`Surface`・`Marker`・`SecurityOrigin` の中の CR・LF・NUL も決める。
8. **9.10 の「同じ名前」の比べ方が無い。**今の検査は英字の大小を区別しない。9.6 の「名前を変えずに」も、今の作りは頭の部分を決まった綴りで書き直す。
9. **16.2 と、本文が 4 MiB を越えたときの答えが合うか決まらない。**16.2 なら HTTP は 200 で中身が SSTP の 413、今の口なら HTTP の 413 になる。本文が空行で終わらないとき（長さは `Content-Length` で分かる）に受けるか、`Host` が無いときの 403 も書かれていない。
10. **16.3 の `text/plain` の範囲が無い。**`text/plain; charset=UTF-8` を受けると明記する。本文の読みは、SSTP の `Charset` に従う。
11. **17.3 と 17.1・17.7 が、`ghost-fmo` の設計と合わない**（5 章）。17.7 は「この spec が知らせた ID」に限るか、同 spec に記録を変えてもらう。
12. **12.3 が、`nodescript` の応答に `Marker` が在るときを決めていない。**8.5 が勝つと書く。`balloon-markers` の決め（表示しない台詞では文字列も出さない）と合う。
13. **確かめられない書き方が在る。**1.5 の「描画と入力を止めない」には、名前の一覧の走査や `DumpSurface` が UI スレッドを使う長さの目安が無い。15.4 の一覧の並び順は「目録」とだけ在り、`GetNames` が空行で終わることは表にしか無い。10.6 は、`EXECUTE` で 10 秒を越えたときに、後から書き終えることが在ると書いていない。
14. **Q3 の理由が SSP の既定と違う**（7 章）。Q11 の「新しい設計になる」と、Q7 の「応答を台詞の終わりまで持ち越す新しい約束が要る」は、仕組みの一部が既に在ることを書き足す。

矛盾が無いことを確かめた所: 正典の抜き書き C1〜C29 のうち、SSTP の頁と `OnSSTPBreak`・`uniqueid`・`sstp.allowunspecifiedsend` は、引き直した文と合った。`EXECUTE` の 33 個も合った。18.6 の網羅台帳の行は、`uniqueid`・`OnSSTPBreak`・`OnSSTPBlacklisting`・`SecurityOrigin`・`spec_sstp` の 2 行・`sstp.*` の 3 行が在る。

## 10. 規模と危険

| 区分 | 規模 | 危険 | 理由 | タスクの目安 |
| ---- | ---- | ---- | ---- | ---- |
| SSTP の読みと応答（要件 2・3・6） | M | 低 | 純粋な関数で、入出力をテストで固定できる | 5 |
| 受け口・接続を保つ・HTTP・橋（1・4・16） | M | 中 | 切断の動きは Windows でしか確かめられない | 5〜6 |
| 本体の入口・宛先・断り・記録（5・10・18.1） | M | 中 | 交代モードと読み直しの組み合わせが多い | 4〜5 |
| kanade の頼みと返事（3.3・7・8・9・10） | L | 中〜高 | 翻訳・待つ列・複数の spec が同じ関数に触る | 7〜8 |
| 出どころ・種類の語・中断・印（9・11・12） | M | 中 | 隣の 2 本の着地の順で作業が変わる | 4〜5 |
| `COMMUNICATE`・`GIVE`（13・14） | S | 低 | イベントを組むだけ。`ghost-communicate` の部品を使う | 2〜3 |
| `EXECUTE`（15） | L | 中 | 命令が多く、書き出しと移動は台本の外から呼ぶ道が新しい | 6〜8 |
| Owned と `uniqueid`（17） | S〜M | 中 | 起動の並びのテストを広く直す | 3 |
| `Option: notify`（8.6） | S | 中 | パラレルの読み分けに表を足す | 2〜3 |
| 隣の spec とのつなぎ（5.4・10.4・15.9・17.3） | S〜M | 中 | 着地している数で変わる | 0〜4 |
| 台帳・文書・実機（18） | S〜M | 中 | 1 体と 2 体、Socket と HTTP を回す | 3〜4 |

合計は 41〜54 タスク、規模は XL（2 週間以上）、危険は中〜高である。要件は開発者の指示どおり 1 本で持つ。着手の順は、読みと応答 → 受け口 → kanade の頼み → 本体の入口、とすると、`SEND` が端から端まで通ってから残りのメソッドを足せる。

## 11. 上のモデルで設計する理由になる所

| 所 | 要るとき | 理由 |
| ---- | ---- | ---- |
| `Entry` と 210、選択肢の返し | Q7 で「作る」に変えたときだけ | 応答の寿命が、台詞・待つ列・切り替え・切断をまたぐ新しい約束になる |
| この PC の外の `Origin` を受ける | Q25 で案 C を選んだときだけ | 開いた Web ページの全部を相手にする安全の約束になる |
| SHIORI の返事の途中に届いた `SEND` を、408 より早く受ける | 8 章の 12 で「早く答える」を選んだときだけ | kanade の外で受け付けを決めることになり、順の約束が変わる |

仮の答えのまま進めるなら、どれも要らない。待つ列・返事の橋・パラレルの流れは今の形に乗るので、Opus で足りる見込みである。

## 12. 確かめていないこと

- ビルドとテスト。行番号と型は目で読んだだけである。
- hyper へ継ぎ足した流れを渡す書き方。部品の名前は tokio の知識で書いた。`areka-mcp` での組み立ては試していない。
- SSP の実際の動き。「測る」の議題は 1 つも測っていない。
- `makoto-dll-host`・`property-catalog-lists`・`tasktray-*` の設計は、SSTP に関わる所だけを検索して読んだ。

## 13. 設計のための調べ（2026-12-30・設計の段）

- **対象**: 今在る受け口・kanade・MCP の広げ方（統合の調べ）。要件は承認済み。
- **読んだ物**: `areka-mcp`・`areka-kanade`・`areka-talk`・`areka-ghost`・`areka-runtime`・`areka` の該当のソース、隣の spec 12 本の設計、ukadoc の SSTP の頁（`req_res`・`method_send`・`method_execute`・`http`）、`\![execute,dumpsurface]`、SHIORI/3.0 の応答、`uniqueid`。
- **使ったスキル**: `kiro-spec-design`（手順と規則）、`japanese-writing`（文の決まり）。

### 13.1 この文書の前の章から変わった所

| 章 | 前の見立て | 設計の段で分かったこと |
| ---- | ---- | ---- |
| 7.2（`Option: notify`） | パラレルの流れに別の表を足せば乗る（2〜3 タスク） | **乗らない。**流れの受け口の並び（`crates/areka-session/src/runtime_boot.rs:126` の `parallel_sinks`）に、`raise`・`notify`・`raiseother`・`notifyother`・`get,property`・`set,property` の受け口が 1 つも無い。`ScriptRaiseCueSink` は `begin_talk` の番号が無いと送らず、kanade は今のトークの番号と違う `ScriptRaise` を捨てる。再生を通さず、タグごとの働きを直に呼ぶ形に変えた |
| 7.3（`uniqueid` の位置） | 起動の並びを固定するテストが多く、危険は中 | 殻は一括の最後の往復の答えだけを入れ直す（`actor.rs` の `execute_batch`）。`OnInitialize` の答えの一括の先頭に NOTIFY を足せば、相は増えない。設定の既定を「送らない」にすると、kanade のテストの並びも変わらない |
| 4.3（橋） | `bridge.rs` の型を総称にする | 型の引数に既定の `ToolOutcome` を付ければ、今の呼び手は書き換えずに済む |
| 8 章の 3（結果の型） | 腕と殻の両方で受け付けを判定する | `nobreak` では食い違う。腕が結果を `State` に置き、殻が 1 度だけ読む形にした |
| 6 章（`SetProperty`） | `ghost_layer_port` で書く | `app/settings/apply.rs:106` の `seat_kvs` が、終了で書きを待つ札まで持つ。これを使う |

### 13.2 見つけた危ない所

1. **書きの列の送り口を実行系の外に置くと、終了が終わらない。**`GhostRuntime` の終了は、送り口が全部落ちて列が終わるのを `join` で待つ（`crates/areka-ghost/src/runtime.rs:448`）。`GhostRuntime` や UI が複製を持つと止まる。
2. **`DumpSurface` の `prefix` には 3 つの抜けが在る。**`..`、絶対の道（`Path::join` が元の道を捨てる）、`:`（NTFS の別の流れ）。最後のファイルの道で調べる。
3. **要求の台本へ切り替えたとき、応答の元のイベントが付いてしまう。**`step_with` は、応答の入力から元のイベントを控えて再生の開始へ付ける。切り替えたときは付けない印が要る。
4. **post の見分けが送り主の名前で行われている**（`kanade/schedule/sstp.rs:228`）。SSTP の台本の `OnTranslate` は `Sender: areka` を名乗るので、送り手の種類で見分ける形に直す。
5. **`uniqueid` の値は、今のままだと trace の記録に出る。**`shiori_request` が Reference を全部書くためである。ほかの記録・`get_log`・panic の知らせ・補助プロセスの記録には、要求の中身を書く所が無かった。
6. **areka の合成は、原点より左と上を初めから切る**（`crates/areka-emo-compose/src/plan_bounds.rs` の説明）。`DumpSurface` の `ゼロ位置切り出し` は、0 でも 1 でも同じ絵になる。

### 13.3 まとめ直し

- **一般化**: `COMMUNICATE` と `GIVE` は「決まった名前のイベントを 1 つ送る要求」で、`SEND` の `Event` の特別な場合である。読みの段で同じ値に直し、後ろの道を 1 つにした。応答の台本・待つ列・断り・印・中断は、分けて作らなくてよい。
- **作るか使うか**: SSTP の読み書きを行う既製のクレートは使わない（新しい外部クレートを足さない決まり）。文字コードは `encoding_rs`、接続は tokio、HTTP は hyper、組のヘッダは `PassThru`、書きは `seat_kvs` と `write_queue`、絵は `compose_alone` と `encode_png` を使う。
- **簡単にした物**: メソッドごとの kanade の依頼、`Option: notify` のための再生の種類、一覧の写し、`EventId` の新しい種類、要求の生の記録は作らない。

### 13.4 設計の決め

| 決め | 選んだ形 | 引き換え |
| ---- | ---- | ---- |
| クレート | `areka-sstp`（encoding_rs だけ） | `structure.md` の登記が 1 つ増える |
| HTTP と Owned | HTTP では、どの ID でも Owned にしない | 正典と違うかは測るまで分からない。要件 17.2 の直しが要る |
| 一覧の走査 | 頼まれるたびに、名前つきのスレッドでフォルダを読む | 遅い置き場では 408 になりうる。UI は止まらない |
| ID の作り | OS の乱数（`rand` の `rngs::SysRng`）から 128 ビット | `areka-kanade` の依存に `rand` が 1 行増える。乱数を取れないときは `uniqueid` を送らず、どの ID も一致させない |
| 種類の語 | `Event` の応答には付けない | MCP の `raise_event` とそろう。SSP の値は未測 |

### 13.5 設計の審査の結果

- 1 回目で直した所: `SetProperty` と `Option: notify` の書きの道（13.2 の 1）、HTTP の `SecurityOrigin` の元、要件との対応表のまとめ。
- 2 回目: 要件の 150 の項目が全部、対応表に在る。境界・ファイルの置き場・部品の名前の抜けは無い。
- 要件の作り直しが要る矛盾は無い。設計の答えと文が合わない所は 17.2・17.3・17.6・Q16 だけで、`design.md` の「未決の点」の 1 に直しの文を書いた。

### 13.6 確かめていないこと

- ビルドとテスト。型・関数・行番号は目で読んだだけである。
- `tokio::io::join` と `chain` でつないだ流れを hyper へ渡せること（tokio 1.54.1・hyper 1.13.1）。
- `surfaces*.txt` に書かれた番号だけを集める関数が、今の公開の口から作れるか。
- Windows での切断の動きと `GetACP` の値、SSP の動きの全部。

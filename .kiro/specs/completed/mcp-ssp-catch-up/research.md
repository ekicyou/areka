# ギャップ分析: mcp-ssp-catch-up

> 2026-12-06・`/kiro-validate-gap`・基準は main `28f5e9e0` の上の spec 初期化（`bdb30c33`）。要件は未承認（requirements-generated）。本書は情報と選択肢を並べ、決めは要件の討議と設計の段へ渡す。

## 1. 分析の要約

- **定義の層は差し替えだけで済む**。`get_status`・`dump_balloon` の `DEFINITION` は逐語の文字列で、定義の一致のテスト（`tools_tests.rs` の `definitions_are_verbatim_copies_of_saved_list`）は保存の JSON を 1 か所（`testkit.rs` の `SAVED_LIST`）から読む。中継（areka-mcp-bridge）は `all_specs()` から組み込みの一覧を作るので手を入れなくてよい。保存の JSON（2.9.42 の生の応答）はまだリポジトリに無く、SSP から取り直す作業が要る。
- **`talking` は kanade の中では「受け付けてから再生が終わるまで」をすでに覆っている**。kanade は `SstpSend` を受けた処理の中で相を `Steady{talk: Some}` にしてから返事を送るので、`sakurascript` の `OK` の直後の `get_status` には `talking` が出る。`scriptbusy` が `talking` と違ってくるのは、(i) 待ちの列（`State.waits`）に台本があるのに再生の枠が空の間、(ii) 読み直しの間、の 2 つに限られる。
- **読み直しの間の印は本体の側（areka-session の `ReloadInFlight`）にあり、kanade には無い**。shell・balloon・descript の読み直しでは kanade は替わらず、ghost・shiori の読み直しでは古い kanade が止まってから新しい kanade が起きる。今の `get_status` は、読み直しの多くの時間で「空（idle）」を返し、古い kanade が止まってから切替先を起こすまでの間は `NG:` を返す。
- **`hide` の知らない値は、今の検査（`check.rs`）では断れない**。SSP 2.9.42 の `hide` の schema は `{"type":"array","items":{"type":"string"}}` で `enum` を持たない（定義は逐語なので足せない）。`-32602` で断るには、定義と別の場所に値の表を持つ口が要る。
- **`dump_balloon` は今も「呼ばれた時点の文字の面」を読み戻して重ねている**（背景は最後に表示した絵）。areka は `balloonmarker`・`balloonnum` をまだ描かないので、`hide` 付きの絵は `hide` 無しの絵と同じになる。描き直しの経路を新しく作るか、今の重ね合わせに「除く層」の継ぎ目を置くかが設計の分かれ目。

## 2. 今の姿（調べた事実）

### 2.1 MCP の定義と検査（`crates/areka-mcp`）

| 物 | 場所 | 事実 |
|---|---|---|
| 定義 | `tools/get_status.rs`（34 行）・`tools/dump_balloon.rs`（40 行）の `DEFINITION` | 2.9.05 の逐語。doc コメントが `tools-list-ssp-2.9.05.json` を指す（10 本の全ファイルが同じ書き方） |
| 並び | `tools/mod.rs`（243 行）の `TABLE`（10 本）→ `OWN_TABLE`（2 本） | コメント「並びの正本＝SSP 2.9.05」。2.9.42 で並びと名前は同じ（brief の実測） |
| 定義の一致のテスト | `tools/tools_tests.rs` の `definitions_are_verbatim_copies_of_saved_list`・`tools_own_socket_tests.rs` | 保存は `testkit.rs` の `SAVED_LIST`（`doc/ssp-mcp/tools-list-ssp-2.9.05.json`）。差し替えは定数 1 行 |
| 引数の詰め替え | `dump_balloon::Args { scope, ghost_name }`（`PartialEq, Eq`） | 構造体のリテラルで組む所が 9 か所（areka-mcp 2 ファイル・本体の mcp の 5 ファイル）。欄を足すと全部に波及する |
| 検査 | `check.rs`（97 行）の `check_arguments(schema, args)` | 必須 → 型 → `items.type` → 値（`enum`）。`enum` は**欄の値そのもの**にだけ効き、配列の要素の `enum` は見ない。ツールの名前は受け取らない |
| `-32602` | `handler.rs`（178 行）の `ToolRoute::new_dyn` の中 | `check_arguments` の `Err(reason)` を `ErrorData::invalid_params(reason, None)` にする（`message`＝英文の理由・`data` なし）。ツールの処理（`ToolHandler`）は `ToolOutcome` しか返せないので、`-32602` を出せるのはこの検査の段だけ |
| 中継 | `areka-mcp-bridge/src/service.rs` | 組み込みの一覧は `areka_mcp::tools::all_specs()`。控え（cache）に古い一覧が残っていれば、areka が居ないときはそれを返す（次に areka とつながった時に入れ替わる） |

SSP 2.9.42 の `dump_balloon` の `hide`（このセッションの MCP クライアントに出た schema）:

```json
"hide": {"type": "array", "items": {"type": "string"}, "description": "Optional: items to leave out; ..."}
```

注意: 同じ表示で `scope` が `"type": "number"` になっていたが、保存の 2.9.05 は `"integer"`。brief の機械の突き合わせでは違いは 2 つだけだったので、クライアントが型を書き換えて見せている見込みが高い。**保存の JSON はクライアント経由でなく、`POST /api/mcp/v1` の生の応答から取る**必要がある（Research Needed R1）。

### 2.2 `get_status` の今の答え（本体 `crates/areka/src/mcp`）

- `get_status.rs`（44 行）: 宛先の席の kanade へ `KanadeMsg::StatusQuery` を送り、返った `ExecutionStatus` の `render()` を本文にする（`later` で毎フレーム覗く）。
- 宛先の解決 `resolve.rs`（199 行）の `active(world)` は、**実行系（`session.runtime()`）のある席だけ**を数える。kanade へ送れない・返信端が落ちたときは「降りた」の文言（`ghost_name` ありなら `NG:Cannot find active ghost from specified name`、省略なら `NG:Specified ghost is not active`）。待ちの上限（10 秒）を超えれば `NG:areka did not respond within 10 seconds`。
- 振り分け `mod.rs`（167 行）の `drain` は Input 段の `dispatch_pointer_events` の後。読み直しの窓口の `areka_session::reload::drain` も同じ段の同じ位置で、**2 つの系の前後は決まっていない**。

### 2.3 kanade の台本の待ちと再生の状態（`crates/areka-kanade`）

| 物 | 場所 | 事実 |
|---|---|---|
| 再生の枠 | `schedule/types.rs`（422 行）の `Phase::Steady { talk: Option<ActiveTalk> }` など | `talk_active_of(phase)`（`schedule/mod.rs`）＝再生中のトークの番号が引けること。`StartTalk` を出した時点で立ち、`TalkDone` で下りる。`\x` のクリック待ち・選択肢の待ち（`\q`）の間もトークは終わっていないので立ったまま |
| 待ちの列 | `State.waits: WaitQueue`（`schedule/wait_queue.rs` 94 行） | 積むのは `nobreak` の SEND（`sstp.rs` の `queue_send`）・SSTP の post（`sstp.rs` 280 行）・`OnHostComplete` の後の台本（`host_complete.rs`）。MCP の `sakurascript`（`SstpAsk::mcp_send`）は `nobreak` でないので積まず、普段の状態なら今のトークを置き換えて**すぐ始める** |
| 列から始める所 | `schedule/post_settle.rs` の `start_queued` | 各 `step` の出口で、`Phase::Steady{talk: None}` かつ 終了・切替の保留なし・台詞の切れ目の見張りなし のときだけ先頭を始める。SHIORI との往復は殻（`drive_translating`）が同じ知らせの中で回し、応答を入れ直した `step` の出口でも `start_queued` が走る |
| 状態の問い合わせ | `actor.rs`（890 行）151 行・`answer_status`（378 行〜）、`msg.rs`（650 行）313 行 `StatusQuery { reply: ReplySender<ExecutionStatus> }` | 状態機械を通さず殻がその場で答える。知らせと知らせの間の状態を読む（往復の最中には答えない） |
| 返事の時点 | `actor.rs` 230 行〜 | `SstpSend`・`SstpNotify`・`RaiseEvent` の返事は、その知らせの処理（応答の入れ直しと動作の実行）が済んでから 1 回だけ送る |
| 状態の語 | `status.rs`（387 行） | `ExecutionStatus::derive(&ExecutionSnapshot)` が正典の 10 語の写像の唯一の持ち主。SHIORI の `Status` ヘッダ（`shiori/real.rs` が `render()` 済みの値を載せる）と MCP の `get_status` が同じ値を使う。`scriptbusy` の語は無い |

**(a) の答え**: 台本の待ちと再生の状態は kanade の `State`（`phase` の再生の枠と `waits`）にある。kanade の中では、`TalkDone` を処理する `step` の出口で次の台本を始めるので、知らせの間から見て「列に台本があるのに枠が空」になるのは、`start_queued` が止められている間（起動の各段・台詞の切れ目の見張り中〔shiori の読み直しの `AwaitTalkGap`〕・終了や切替の保留中）に限られる。普段の「台本の合間」で `talking` が落ちることは、今の areka ではほぼ起きない。SSP の「受け付けてから再生が始まるまで `talking` が消える」に当たる隙間も、kanade の `talking` には無い（`StartTalk` の時点で立つ）。

### 2.4 読み直しの流れ（`crates/areka-session/src/reload.rs` 829 行）

- 唯一の入口 `request_reload(world, seat, req)`。受理すると同じ呼び出しの中で席の表に `ReloadInFlight`（`pub` の型・`pub` の欄）を置く。断り（`Refused`）・終了の途中（`Closing`）では置かない。MCP の `reload` は窓口の返りを待ってから `OK:` を返すので、`OK` の後の `get_status` からは必ず印が見える。
- 印が下りる所: ghost・shiori は切替の終わり `on_switch_end`（新しい kanade の `KanadeNotice::Steady` を本体が汲んだ時点、または失敗・既定へ戻る・横取り）、shiori の切れ目に達しなかったとき `poll_destroy`、shell・balloon・descript は `skin_phase_ended`／`advance_skins`／`end_skins`、終了の片付け `discard_for_exit`。成功でも失敗でも必ず下りる。
- ghost・shiori の段:
  1. （shiori だけ）`AwaitingDestroy`: 古い kanade に `AwaitTalkGap`（`OnDestroy` を NOTIFY）を送り、切れ目を待つ。
  2. 切替の予約（`accept_switch`・`raise_event: false`）→ 古い kanade は黙って降りて止まる（送り出し）。
  3. `switch_to`（同期・UI スレッド）: 降ろす → 起こす（`boot_into`／shiori は `rebuild_runtime_in_place`）。起動の挨拶の一周（`overwrite_between`）が保留すれば、席が空のままフレームをまたぐ。
  4. 迎え入れ: 新しい kanade が起動の各段を進み、定常で `KanadeNotice::Steady` → 本体が印を下ろす。
- shell・balloon・descript の段: kanade はそのまま、本体が差し替えの列を進める（複数フレーム）。

**(b) の答え（今の `get_status` の答え）**:

| 読み直しの段 | 今の答え | 理由 |
|---|---|---|
| shiori の切れ目待ち・送り出し（古い kanade が生きている間） | 古い kanade の状態（台詞が無ければ**空**＝idle） | 問い合わせは古い kanade に届く |
| 古い kanade が止まってから `switch_to` まで | `NG:`（「降りた」の文言・`isError: true`） | 実行系は席に残るので宛先は解けるが、kanade の送り口が閉じている |
| 古い kanade が SHIORI との往復（`OnDestroy`・`unload`）の最中 | 返事待ち。長ければ `NG:areka did not respond within 10 seconds` | 殻は往復の間ほかの知らせを処理しない |
| `switch_to` の保留で席が空のとき | `NG:`（宛先が見つからない） | `active()` が実行系の無い席を数えない |
| 迎え入れ（新しい kanade） | 新しい kanade の状態（起動の各段では `talking` 無し＝多くは**空**） | 印はまだ立っているが、`get_status` は印を読まない |
| shell・balloon・descript の差し替え中 | kanade の状態（多くは**空**） | kanade は替わらない |

`get-status-diff-areka.md` の行「ゴーストの切替の途中に届いた呼び出し＝`NG:`」はこの 2〜3 行目に当たる。どの対象でも「読み直しの間ずっと何かが立つ」ことは今は無い（Requirement 3 の全部が新しい仕事）。

### 2.5 `dump_balloon`（本体 `mcp/dump_balloon.rs` 234 行・`dump_balloon_overlay.rs` 74 行）

- 背景: 表示の層の「最後に表示した絵」（`presenter.last_shown`、装置が替わって合成のメモが捨てられていれば `compose_last_shown` で組み直す）。隠していても残る。
- 文字: 呼ばれた時点の普通のバルーンの文字の面を GPU から読み戻す（待たずに後のフレームで覗く）。
- 矢印: 出ていれば印の面（`marker_surface`）も同じ時点で読み戻す。
- 重ね合わせ・PNG は別のスレッド。画面の表示は変えない（読むだけ）。
- 成功の本文は `dump_surface_judge.rs` の `balloon_text(scope)`＝`balloon of scope N as last drawn (before scaling and transparency; kept even if the balloon is hidden now)`。

**(c) の答え**: 新しく描き直す経路は無い。返すのは「最後に表示した背景」＋「呼ばれた時点の文字の面と矢印の面」の重ね合わせで、文字と矢印は今の状態、背景は最後に表示した状態。`balloonmarker`・`balloonnum` は描いていない（`balloon-markers` の持ち物）ので、`hide` の値で除く層は今は 1 つも無い。

### 2.6 引数の誤りの今の出し方（**(d) の答え**）

- 型・必須・値の誤りは `check_arguments` が英文の理由を返し、`handler.rs` が JSON-RPC の `-32602`（`message`＝理由の文・`data` なし）にする。文の形は `missing required argument: <名>`・`argument <名> must be <型>`・`argument <名> must be array of <型>`・`argument <名> must be one of <値, …>`。`failed to deserialize parameters:` で始めない約束がある（rmcp が `isError` の結果へ変えるため）。
- `hide` を今渡すと、`properties` に無い欄は見ないので**黙って無視**され、`hide` 無しと同じ答えになる（要件の「知らない引数として扱う」はこの意味）。
- SSP は `{"code":-32602,"message":"Invalid params","data":"Invalid params"}`。SSP と文が違うまま残す前例として、負のスコープ（SSP は `Invalid params`・areka は `NG:` の結果）が `dump-images-diff-areka.md` に載っている。

### 2.7 SHIORI 側の値（Requirement 4）

- `Status` ヘッダ: `shiori/real.rs` が `ExecutionStatus::render()` を載せる。`derive` に手を入れなければ `scriptbusy` は混じらない。
- `currentghost.status`: **今の areka には実装が見当たらない**（`areka-sylphya`・`areka-ghost`・`areka-session` を探して該当の鍵なし。`currentghost-property-others` は未完了の spec で、brief に「同じ値を読む」とある）。Requirement 4.2・7.3 の「`currentghost.status` に出ない」は、今は読める値が無いので、テストの形（読めない・または後で入る値が `ExecutionStatus` 由来であること）を決める必要がある。

### 2.8 文書

- `doc/ssp-mcp/areka-tools.md`（384 行）は **areka 独自のツール（`check_script`・`set_property`）の説明**で、`get_status`・`dump_balloon` の節は無い。Requirement 6.2 の「利用者向けの MCP の説明（`areka-tools.md` など）に `scriptbusy`・`hide` を書く」の置き場は議題（下の D12）。14・27・323 行の「省くと起動中の 1 体」は Requirement 6.3 のとおり古い。
- `tools-list-ssp-2.9.05.json` を指すのは 43 ファイル（コード 12・`doc/` 6・完了した spec の文書が多数）。
- `dump-images-diff-areka.md` の「バルーンの窓の印」の行と補足は「矢印も読まない」と書いているが、今のコードは矢印の印の面を重ねている（古い記述・本 spec の文書の更新で一緒に直せる）。

## 3. 要件と資産の対応（ギャップの印）

| 要件 | 使える資産 | ギャップ |
|---|---|---|
| 1.1〜1.2 定義と並び | `DEFINITION` 2 本・`TABLE` | 逐語の差し替え（**Missing**: 2.9.42 の生の保存） |
| 1.3 全文の保存 | — | **Missing**: SSP の生の `tools/list` の取得（測りの調整つき）。**Unknown**: R1 |
| 1.4〜1.5 出典とテスト | `SAVED_LIST`・定義の一致のテスト | 定数 1 行と doc コメント 10 本・`mod.rs` のコメント |
| 2.1〜2.4 `scriptbusy` | `talk_active_of`・`waits` | **Missing**: `scriptbusy` の導きと MCP への運び（状態の問い合わせの返事の形）。**Constraint**: 10 語の写像（`derive`）を変えない |
| 2.5 `\x` | トークの枠が立ったまま | 追加の仕事なし（テストで固定するだけ） |
| 2.6〜2.7 書式・並び | `render()` | 末尾へ足すだけ（並びは前提のまま・SSP で測る） |
| 2.8 席ごと | 宛先の席の kanade だけに問う | 追加の仕事なし |
| 3.1〜3.4 読み直しの間 | `ReloadInFlight`（受理で置き・終わりで必ず下ろす） | **Missing**: 本体の `get_status` が印を読む口（`reload.rs` に問う関数 1 つ）。古い kanade が止まった間・往復の最中・席が空の間の答え方（**Constraint**: `NG:` と 10 秒の上限を出さない） |
| 3.3 名前の解決 | `resolve::active` | **Gap**: 席が空の間（保留のとき）は名前で引けない。印の `ghost` 欄で引くかを決める |
| 3.5 終わった後の `raise_event` | 印は `KanadeNotice::Steady` を汲んでから下りる | 追加の仕事なし（新しい kanade は定常）。テストで固定 |
| 3.6 断り | 断りでは印を置かない | 追加の仕事なし |
| 3.7 出どころ・対象 | 窓口は 1 本 | **Unknown**: 台本の `\![reload,…]` は受信端 → 次の Input 段の取り出しまで印が無い（その間に `TalkDone` で idle に見えうる） |
| 3.8〜3.9 | — | 答え方の決め次第（D4） |
| 4.1〜4.3 | `derive` を触らない | **Unknown**: `currentghost.status` の未実装（2.7） |
| 5.1〜5.4 `hide` の成功 | 今の重ね合わせ・`balloon_text` | **Missing**: `hide` の詰め替え・本文の分岐・除く層の継ぎ目 |
| 5.5・5.10 知らない値 | `check.rs`・`handler.rs` の `-32602` | **Missing**: 配列の要素の値の表（定義の外に持つ）。**Constraint**: 定義は逐語なので `enum` を足せない |
| 5.6 型の誤り | `items.type` の検査が既にある | 追加の仕事なし（`argument hide must be array of string` が出る） |
| 5.7〜5.9 | 断りの道は共通 | 空の配列・重複の扱いを決める（前提のまま・SSP で測る） |
| 6.x 文書 | `survey.md`・diff の 2 本 | **Missing**: 2.9.42 の節・差の行。置き場の議題（D12） |
| 7.x テスト | `status_query_test.rs`・`get_status_tests.rs`・`kanade_fake_test_support.rs`・`reload_test_support`・`check_tests.rs` | 「列の台本の合間（`talking` 無し・`scriptbusy` 有り）」は MCP の `sakurascript` では作れない（積まない）。kanade の単体で列と止めた条件を組むか、`nobreak` の SEND で作る |

**(e) 触る見込みのファイルの行数（1,000 行の決まり）**

| ファイル | 今の行数 | 見込み |
|---|---|---|
| `areka-mcp/src/tools/{get_status,dump_balloon}.rs` | 34・40 | 定義の差し替え・`hide` の詰め替え（余裕） |
| `areka-mcp/src/tools/mod.rs` | 243 | 表の型を変えるなら数行（`string_list` が既にある） |
| `areka-mcp/src/check.rs`・`handler.rs` | 97・178 | 値の表の検査 10〜20 行（余裕） |
| `areka-mcp/src/testkit.rs` | 354 | 1 行 |
| 本体 `mcp/get_status.rs`・`dump_balloon.rs`・`dump_balloon_overlay.rs` | 44・234・74 | 余裕 |
| 本体 `mcp/resolve.rs`・`mod.rs` | 199・167 | 読み直し中の席を引くなら数十行（余裕） |
| kanade `actor.rs` | **890** | 足す分は兄弟の `actor_*.rs`（`answer_status` を移す）＋ `lib.rs`（112）に mod 1 行 |
| kanade `msg.rs` | 650 | 返事の型の 1 欄・1 行 |
| kanade `status.rs` | 387 | 触らない案・別の型を置く案の両方あり |
| kanade `schedule/types.rs`・`wait_queue.rs` | 422・94 | 導きの関数 1 つ（余裕） |
| areka-session `reload.rs` | 829 | 問う関数 1 つ（5〜10 行） |
| テスト `status_query_test.rs`・`get_status_tests.rs`・`resolve_tests.rs`・`mcp_tests.rs` | 312・179・506・448 | 増える分は兄弟のテストファイルへ |

## 4. 実装の選択肢

### 4.1 `scriptbusy` の導きと運び

- **案 A（状態の問い合わせの返事を広げる）**: `StatusQuery` の返事を `ExecutionStatus` から「`ExecutionStatus` ＋ `script_busy: bool`」の組へ替える。導きは kanade の `State` に関数 1 つ（`talk_active_of(&phase) || !waits.is_empty()` を基に）。本体の `get_status` は `render()` の後ろに `scriptbusy` を足す。
  - ✅ 1 回の問い合わせで同じ時点の値がそろう（旗どうしが食い違わない）・10 語の写像に触らない・`sstp-receive` がそのまま使える
  - ❌ 返事の型を使う所（`resolve_tests.rs`・`get_status_tests.rs`・`status_query_test.rs`・kanade の殻のテスト）が全部変わる・`msg.rs` に触る（ghost-call とは約束で分けてある）
- **案 B（`status.rs` に MCP 用の別の型）**: `ExecutionSnapshot` に欄を足さず、`status.rs` に「MCP へ返す集合」の型を置き、`render_for_mcp` が 10 語＋`scriptbusy` を出す。
  - ✅ 語の綴りと並びの決まりが 1 か所に集まる
  - ❌ SHIORI へ出る型と見分けが付きにくく、誤って `Status` ヘッダへ載る道を作りやすい（Requirement 4 の守りが型でなく使い方頼み）
- **案 C（別の知らせを足す）**: `KanadeMsg::ScriptBusyQuery` を新設して 2 回問う。
  - ✅ 既存の返事の型に触らない
  - ❌ 2 つの答えが別の時点になる（`talking` 無し・`scriptbusy` 無しの直後に台本が始まる、などの食い違い）。推しにくい

導きの中身で決めること: `waits` のほかに数えるもの（翻訳の待ち `translate` は再生の枠が既に立つので不要の見込み・`pending_change`／`pending_close` で保留された列は切替や終了で捨てられる・`completes.pending`〔`OnHostComplete`〕は台本でない）。

### 4.2 読み直しの間の `scriptbusy`

前提: 印は本体の `ReloadInFlight` にしか無く、kanade では作れない（shell・balloon・descript では kanade は替わらず、ghost・shiori では古い kanade が止まる）。どの案でも `reload.rs` に「席が読み直しの途中か」を問う関数を 1 つ足し、本体の `get_status` が宛先の席でそれを読む。

- **案 R1（印があれば kanade に問わずに答える）**: 印が立っていれば本文を `scriptbusy` だけにして、その場で答える。
  - ✅ 古い kanade が止まった間・往復の最中・新しい kanade の起動中のどれでも `NG:` と 10 秒の上限が出ない（Requirement 3.2 を構造で守る）・決定論テストが簡単
  - ❌ 読み直しの間は `balloon(…)` など他の旗が消える（SSP は `talking,scriptbusy`）。Requirement 3.8 とは合うが「他の旗」の扱いを決める必要がある
- **案 R2（kanade に問い、答えに足す・答えが無ければ `scriptbusy` だけ）**: 印が立っていても kanade に問い、返れば 10 語＋`scriptbusy`、送れない・落ちたら `scriptbusy` だけ。
  - ✅ shell・balloon・descript の読み直しでは他の旗も出る
  - ❌ 古い kanade が SHIORI と往復している間（`OnDestroy`・`unload`）は返事が来ず、10 秒の上限に掛かりうる。上限を読み直しの間だけ短くするなどの特別な扱いが要る。`ask_kanade` の「降りた」の分岐を `get_status` 用に変える
- **案 R3（対象で分ける）**: shell・balloon・descript は R2、ghost・shiori は R1。
  - ✅ kanade が確実に生きている対象だけ他の旗を残す
  - ❌ 分岐が増え、対象ごとに答えの形が変わる

席が空の間（`switch_to` の保留）の宛先の解決（Requirement 3.3）: `resolve::active` は実行系の無い席を数えない。読み直しの印のある席を `get_status` だけ数える（名前は印の `ghost` 欄で引く）か、保留は読み直しでは起きないと確かめて解決に手を入れないか（Research Needed R4）。

### 4.3 `hide` の値の検査と `-32602`

- **案 H1（検査だけに使う値の表を `check.rs` に置く）**: `handler.rs` が `check_arguments` の後に、ツールの名前で引く表（例: `("dump_balloon", "hide", &["balloonmarker", "balloonnum"])`）を照らす関数を呼ぶ。値の表の正本は `tools/dump_balloon.rs` の定数。
  - ✅ 定義（逐語）に触らない・`handler.rs` は数行・既存の文の形（`argument hide must be …`）に乗る
  - ❌ 値の表がツールの名前の文字列で結ばれる
- **案 H2（行に検査の口を持たせる）**: `TABLE`／`OWN_TABLE` の行に「値の検査」の関数を足し、`ToolSpec` か登録表を通して `handler.rs` へ運ぶ。
  - ✅ ツールの持ち物がツールのファイルに閉じる
  - ❌ 表の型・`register_rows`・`ToolRegistry`・中継が使う `all_specs` に波及する
- **案 H3（検査用の schema を定義から作る）**: 逐語の定義に、検査のときだけ `items.enum` を重ねた schema を持ち、`check.rs` に配列の要素の `enum` の検査を足す。
  - ✅ `check.rs` の決まり（必須 → 型 → 値）の中に収まり、今後のツールにも使える
  - ❌ 公開する schema と検査の schema が 2 つになる（食い違いの檻が要る）

`message` の文は、SSP と同じ `Invalid params`（`data` も同じ）か、areka の決まりの理由の文か（Requirement 5.5 の前提）。負のスコープで SSP と違う文を残した前例がある。

### 4.4 `hide` 付きの絵

- **案 D1（今の重ね合わせを使い、除く層の継ぎ目を置く）**: `hide` を受けたら本文だけを「redrawn from its current state …」に替え、絵は今の重ね合わせ（背景＋今の文字の面＋矢印）。除く項目は層の列から外す形の継ぎ目を置き、今は外す層が無い。
  - ✅ 新しい描画の経路が要らない（GPU の読み戻しと既存の重ね合わせのまま）・`balloon-markers` が印を別の層で描けば、その層を外すだけで効く
  - ❌ 背景は「最後に表示した絵」なので、隠しているバルーンでは「今の状態から描き直した」と厳密には言えない（SSP が隠れたバルーンで何を返すかは未実測）
- **案 D2（今の状態から新しく描き直す）**: バルーンの背景と文字を、画面と別の描画面へ GPU（D2D）で描き直し、指定の項目を描かない。
  - ✅ SSP の文言の意味に厳密に合う
  - ❌ 文字の配置を画面と別に描き直す経路が要る（大きい・本 spec の 7〜10 タスクの見立てを超える見込み）。描く項目が今は無いので、今の段では D1 と同じ絵になる

どちらでも CPU で絵を描く案にはしない（読み戻した面の重ね合わせは今の仕組みのまま）。

### 4.5 全体の組み合わせ

| 組み | 中身 | 向き |
|---|---|---|
| 拡張（Option A 相当） | 案 A ＋ R1 ＋ H1 ＋ D1 | 既存のファイルに小さく足す。新しいファイルは kanade の `actor_status.rs`（`actor.rs` の上限のため）と 2.9.42 の保存だけ |
| 新設（Option B 相当） | 案 B ＋ R2 ＋ H2 ＋ D2 | MCP 用の状態の型・検査の口・描き直しの経路を新しく持つ。規模が大きい |
| 混成（Option C 相当） | 案 A ＋ R3 ＋ H3 ＋ D1 | 状態は拡張、検査は汎用の仕組みとして新設 |

## 5. 規模と危うさ

- **規模: M（3〜7 日）** — 定義・検査・答えの文はどれも既存の型に沿うが、kanade の返事の型の変更が複数のテストへ波及し、読み直しの間の答えは段ごとの事実（古い kanade の停止・往復・保留）を決定論テストで押さえる必要がある。
- **危うさ: 中** — 読み直しの各段の時間の並び（取り出しの系の前後が決まっていない・台本の `\![reload]` から取り出しまでの隙間・保留で席が空になる場合）に確かめが要る。定義と `hide` の部分は低い。

## 6. 並走のウェーブ（C35）との重なり

- `ghost-call`: kanade は向こうが `change.rs`・`schedule/boot.rs`、こちらが `msg.rs`・`actor.rs`・`lib.rs`（＋`status.rs`・`schedule/types.rs` か `wait_queue.rs`）。areka-session は向こうが `ghost_seats.rs`・`ghost_switch_entry.rs` ほか、こちらは `reload.rs` だけ。本書の案はどれも約束の内（`schedule/boot.rs`・`change.rs` に触らない）。読み直しの終わりは `ghost_switch_notice.rs` の `KanadeNotice::Steady` に乗るが、こちらは読むだけで触らない。
- `windows-rs-boundary-prep`: 重なり 0（本体の `main.rs` に触らない）。
- `idle-memory-growth`: 重なり 0。SSP の MCP を測る走りは時間をずらす（伝言で合わせる）。
- `areka-mcp` の `tools/bridge.rs`・`server.rs` には触らない（案 H2 は登録表に波及するが `bridge.rs` には届かない形で組める）。

## 7. 設計の段への申し送り

### 決めの候補（要件の討議の議題になるもの）

1. `scriptbusy` の運び方: 案 A（問い合わせの返事を広げる）・案 B（`status.rs` に MCP 用の型）・案 C（別の知らせ）。
2. `scriptbusy` に数えるもの: 再生の枠と待ちの列のほか、保留・見張りで止まった列をどう扱うか。
3. 読み直しの間の答え方: 案 R1（`scriptbusy` だけ・kanade に問わない）・R2（問って足す）・R3（対象で分ける）。Requirement 3.8 の前提（`talking` を立てない）と「他の旗」の扱いが連動する。
4. 読み直しの間の宛先の解決: 印のある席を `get_status` だけ数えるか。
5. 台本の `\![reload,…]` の受け付けまでの隙間（受信端 → 次の Input 段）と、`reload::drain` と `mcp::drain` の前後を決めるか。
6. `hide` の値の検査の置き場: 案 H1・H2・H3。
7. `-32602` の `message` の文: SSP と同じ `Invalid params` か、areka の理由の文か。
8. `hide` の空の配列・重複の答え（前提のまま SSP で測るか）。
9. `hide` 付きの絵: 案 D1（今の重ね合わせ＋除く層の継ぎ目）・案 D2（描き直しの経路）。隠しているバルーンでの答え。
10. `tools-list-ssp-2.9.05.json` を残すか（完了した spec と `survey.md` の 2.9.05 の節が指している）。
11. `currentghost.status` が未実装であることを踏まえた Requirement 4.2・7.3 のテストの形。
12. 利用者向けの説明の置き場: `areka-tools.md` は独自のツールの文書なので、`scriptbusy`・待ち方・`hide` を `get-status-diff-areka.md`・`dump-images-diff-areka.md`・`survey.md` に書くか、`areka-tools.md` に共通の節を足すか。
13. Requirement 7.1 の「列の台本の合間」を作る手段（kanade の単体で組む・`nobreak` の SEND で作る）。MCP の `sakurascript` だけでは列が生まれない。

要件の討議で確定したもの（requirements.md に反映済み）: 7＝areka の理由の文（違いは差の一覧へ）・8＝空の配列は `hide` 無しと同じ・重複は 1 回と同じ・大小文字は問わない（§9 の実測）・10＝2.9.05 の保存は残す。3 のうち「読み直しの間は `scriptbusy` を必ず含め、`talking` は立てない」は要件で決まり、他の旗を含めるかは設計に残る。

### Research Needed

- **R1**: SSP 2.9.42 の `tools/list` を生の HTTP 応答で取る（クライアントの表示では `scope` が `number` に見えた。brief の突き合わせと照らす）。測るときはぱすたの開発のセッションに一声かけ、`idle-memory-growth` の走りと時間をずらす。
- **R2**: SSP で測る残り（要件の前提）: 旗の並び（`scriptbusy` の位置）・`reload` の対象ごとの `get_status`（shell・balloon・descript でも `scriptbusy` が立つか）・読み直しの間の他の旗・`hide` の空の配列・重複・大小文字・隠したバルーンへの `hide`。
- **R3**: 新しい kanade の `Boot` の知らせが、本体が席を見せる前に kanade の受け口へ入っているか（迎え入れの直後の `get_status`／`raise_event` が起動の前の `Phase::Idle` を読まないこと）。印で覆うなら影響は無いが、印が下りた後の `raise_event` の確かさの根拠になる。
- **R4**: 読み直しの `switch_to` で `overwrite_between` が保留する（席が空のままフレームをまたぐ）場合が実際にあるか。
- **R5**: 実機の確かめ（要件に実機の受け入れ条件は無い）を、emo2 の実走で `reload` → `get_status` の推移を記録する形で行うか。

## 8. 文書の状態と次の段

- 分析の方法: 要件・brief・steering（product・roadmap のウェーブ C35 の行と重なりの行。tech・structure は MCP に関わる決まりが無いことを前提に深くは読んでいない）を読み、コードを Grep／Read で追った。外の依存の調べは不要だった（SSP の `hide` の schema だけ、このセッションの MCP クライアントの表示で確かめた）。
- 次の段: 要件の討議（`/kiro-requirements-discussion mcp-ssp-catch-up`）で上の決めの候補を扱い、承認の後に `/kiro-design mcp-ssp-catch-up`。

## 9. SSP の MCP の実測（2026-12-06・要件の討議の前）

ukadoc が黙る所（MCP は ukadoc に載らないので `survey.md` の実測が正本）を、要件の討議の前に SSP の MCP で測った。SSP は落としてあったので起こし、測り終えて SSP 自身の終わり方（`\-`）で落とした。ゴーストは emo2（「えも？？」）1 体。`reload` は打っていない（SSP で `reload` を打つのは 1 回ごとに開発者の許可が要る）。版は読んでいない（`dump_balloon`・`get_status` の説明文はクライアントの表示で brief の 2.9.42 の逐語と同じ）。同じウェーブの `idle-memory-growth` とぱすたの開発のセッションには測る前に伝え、どちらも SSP を使っていないことを確かめた。

| 測ったこと | 送ったもの | SSP の答え | 要件への効き |
|---|---|---|---|
| 旗の並び | 起動の台詞の再生中に `get_status` | `talking,balloon(0=0/1=0),scriptbusy` | `scriptbusy` は `balloon(…)` の後ろ＝Requirement 2.7 の前提どおり |
| `\x` のクリック待ち | `\0\s[0]測りのテストやで。\x\e` → `get_status` 2 回 | 2 回とも `talking,balloon(0=0),scriptbusy` | クリック待ちは再生中＝Requirement 2.5 どおり |
| 選択肢の待ち | `\0\s[0]えらんでな。\n\q[はい,…]\q[いいえ,…]\e` → `get_status` | `choosing,balloon(0=0)`（`talking` も `scriptbusy` も無い） | 選択肢の待ちは台本の再生が終わった扱い。areka は選択肢の待ちの間も再生の枠が立ったまま（§2.3）なので、枠から導くと SSP と違う答えになる |
| `raise_event` の直後 | `OnMouseDoubleClick`（Reference4 `Head`）→ 直後に `get_status` | `OK:the ghost returned a script and it is being played.` の後、`talking,balloon(0=0),scriptbusy` | `raise_event` の `OK` の直後も必ず見える（ukadoc が保証を書くのは SEND だけ） |
| 列の台本の合間 | `sakurascript` を 2 本続けて送り `get_status` | 2 本とも `OK`、直後は `talking,balloon(0=0),scriptbusy`。合間は手の問い合わせでは捉えられなかった | 正典（ukadoc の GetStatus）の記述に従う |
| `hide` が空の配列 | `hide: []` | `OK:balloon of scope 0 as last drawn (before scaling and transparency; kept even if the balloon is hidden now)`＋絵 | `hide` 無しと同じ文＝Requirement 5.8 の前提どおり |
| `hide` の重複 | `hide: ["balloonmarker","balloonmarker"]` | `OK:balloon of scope 0 redrawn from its current state without the hidden items (before scaling and transparency)`＋絵 | 1 回と同じ＝Requirement 5.9 の前提どおり |
| `hide` の大小文字 | `hide: ["BalloonMarker"]` | `OK:balloon of scope 0 redrawn from its current state without the hidden items (before scaling and transparency)`＋絵 | **大小文字を問わず受ける**＝Requirement 5.10 の前提（綴りの完全一致だけ受ける）と違う |
| `hide` が配列でない | `hide: "balloonmarker"` | クライアント（Claude Code の MCP クライアント）が送る前に断った。SSP には届いていない | 測れず。生の HTTP で測るなら設計か実装の段 |

測れていないもの: `reload` の対象ごとの `get_status`（Requirement 3.7・3.8・読み直しの間の他の旗）・`tools/list` の生の応答（§7 の R1）・隠したバルーンへの `hide`。

### 9.2 設計の段の追加の測り（2026-12-06・SSP 2.9.42〔`initialize` の `serverInfo.version`〕・emo2 1 体）

開発者の承認を得て、`reload` を 4 回（ゴースト・シェル・バルーン・descript）打った。SHIORI の `reload` は打っていない（ぱすたの開発のセッションの実測がある）。生の HTTP（`curl`・`POST http://127.0.0.1:9801/api/mcp/v1`・`MCP-Protocol-Version: 2025-06-18`）で、`reload` の答えが返った時点から `get_status` を間を空けずに 25 秒問い続け、答えが変わった所だけを控えた（1 回の問い合わせに 60〜150ms かかるので、それより短い隙間は捉えられない）。測る前に `idle-memory-growth` とぱすたの開発のセッションに伝え、終わって `\-` で SSP を落とした。

| 対象 | `reload` の答え | その後の `get_status`（`reload` の答えからの経過） |
|---|---|---|
| shell | `OK:reload requested. It runs asynchronously; …`（62ms） | +106ms で空（idle）。旗は捉えられない |
| balloon | 同じ文（61ms） | +77ms で空。旗は捉えられない |
| descript | 同じ文（96ms） | +165ms で空。+7.4 秒からのトーク（`talking,scriptbusy` → `talking,balloon(1=0),scriptbusy` → … → `balloon(0=0/1=0)`）は読み直しと別のランダムトークと見られる |
| ghost | 同じ文（67ms） | +84ms〜約 0.9 秒は `NG:Cannot find active ghost from specified name`（`isError: true`）、+928ms に `talking,scriptbusy`、+1048ms で空 |

- SSP のシェル・バルーン・descript の読み直しは 100ms ほどで済み、その間の旗はこの測り方では見えない。ゴーストの読み直しの間、SSP は `get_status` に `NG:` で答える。「`talking` と `scriptbusy` が両方消えるまで待つ」待ち方は、SSP のゴーストの読み直しでは `NG:` の間に抜けうる。areka は要件どおり、対象を問わず読み直しの間ずっと `scriptbusy` を返す（Requirement 3.2・3.7）。違いは `get-status-diff-areka.md` に書く。
- `tools/list` の生の応答: 10 本・名前と並びは 2.9.05 と同じ。違いは `get_status` の説明文（`scriptbusy` の句）と `dump_balloon` の `inputSchema` の `hide`（`scope` と `ghost_name` の間・`{"type":"array","items":{"type":"string"},"description":…}`）の 2 つだけ。`scope` は `integer` のまま（クライアントの表示の `number` は書き換え）。`result` を `doc/ssp-mcp/tools-list-ssp-2.9.42.json` に保存した。
- `hide` の型の誤り: `hide:"balloonmarker"`・`hide:[1]` はどちらも `{"code":-32602,"message":"Invalid params","data":"Invalid params"}`。


## 10. 設計の段の調べと決め（2026-12-06・`/kiro-spec-design -y`）

### 10.1 要約

- **調べの種類**: 軽い調べ（既存の仕組みの拡張）。外の依存は足さないので外部の調べはしていない。コードを Grep／Read で追い、§2〜§7 の事実を確かめ直した。
- **使ったスキル・指針**: `kiro-spec-design` の規則（設計の原則・軽い調べ・統合・審査の門）。領域のスキル（描画・UI）は関わる所が無いので読んでいない。
- **主な新しい事実**:
  - 選択待ちの帳簿 `State.choice` は、台本を終わりまで表示した知らせ（`choice_waiting_established`・`steady.rs`）で置かれる。よって「再生の枠が立ち、選択待ちでない」が SSP の「台本の再生中」に当たる（選択肢の待ちは再生の終わった後）。
  - 台本の `\![reload,…]` の受け口（`areka-runtime` の `reload_cue.rs`）は、再生のスレッド（台本ごとの再生の actor）から受信端へ送る。`TalkDone` は同じ再生の actor → dispatcher → kanade と流れ、UI を通らない。受け口の送りは `TalkDone` より前。
  - `ReloadInFlight` は `pub` の型・`pub` の欄で、`areka_placement::seat::in_seat_map` で本体から読める。`reload.rs` に問う関数を足さなくてよい。`reload::drain` も `pub`。
  - `StatusQuery` の返信端を使う所: kanade の殻と 3 つのテスト、本体の `get_status`・`resolve_tests`・`check_script_tests`、areka-session の `ghost_switch_talk_clock_tests.rs`（型は推論で受けるので変更不要）。
  - `-32602` を出せるのは `handler.rs` の検査の段だけ（`dispatch.rs` の `-32602` は `params` の形の検査で、ツールの引数は見ない）。`-32602` のテストは `handler_tests.rs` にある。
  - 保存の JSON（2.9.05）は `tools/list` の `result`（`{"tools":[…]}`）の形。SSP の輸送は無状態の単発の JSON 応答（survey §2）なので、生の HTTP で `tools/list` を 1 回送れば取れる。

### 10.2 決め（design.md に反映）

| 決め | 選んだもの | 選ばなかったもの | 理由 |
|---|---|---|---|
| `scriptbusy` の運び方 | 案 A: `StatusQuery` の返事を `StatusQueryReply { status, script_busy }` へ（新しい `status_query.rs`） | 案 B（`status.rs` に MCP 用の型）・案 C（別の知らせ） | 1 回の問い合わせで同じ時点の値がそろう。`scriptbusy` は `ExecutionState` の語でないので SHIORI へ出る型に入りようが無い（4.x を型で守る）。`status.rs` は無改変 |
| `scriptbusy` に数えるもの | `(talk_active && !choice_active) || 列に台本 || 翻訳の待ち` | 枠だけ・枠＋列だけ | 選択肢の待ちは SSP の実測（§9）で台本の終わった後。列は正典（合間で消えない）。翻訳の待ちは「受け付けて再生前」の意味で数える（重なっても害なし） |
| 判定の置き場 | kanade の `status_query.rs` の純粋な関数（`State` の既存の欄を読むだけ） | `schedule/types.rs` に `State::script_busy` | 運行表（`schedule/`）に触らない。同じウェーブの `ghost-call` とファイルが重ならない |
| `actor.rs` の行数 | `answer_status` を `status_query::answer` へ移す | `actor.rs` の中で直す | 890 行で上限に近い。腕は 1 行の呼び出しになる |
| 読み直しの間の答え | 案 R1: 印があれば kanade に問わず `scriptbusy` だけ | R2（問って足す）・R3（対象で分ける） | `NG:` と待ちの上限を構造で出さない（3.2）。3.8・3.10 の範囲。設計の討議の問い 1 |
| 台本の読み直しの隙間 | kanade の返事が届いた時に `reload::drain` してから印を読む | 受け口に未受理の数を持たせる・一瞬の空を受け入れる・系の順を決める | 送りの順（受け口の送り → `TalkDone` → kanade の返事）により、返事を受けた時点で要求は受信端にある。1 フレーム待つ形でなく順の決め。`runtime_boot.rs`（`ghost-call` の持ち場）に触らない。設計の討議の問い 2 |
| 読み直し中の宛先 | `get_status` だけ `active_or_reloading`（印のある席も数える・名前は印の `ghost` 欄） | 解決に手を入れない | 3.3。読み直しで実行系の無いままフレームをまたぐかは未確かめ（R4）だが、起きなければ一覧は `active()` と同じ |
| `reload.rs` | 触らない（`in_seat_map` と `drain` を使う） | 問う関数を 1 つ足す | 型も欄も `pub` で、読むだけで足りる |
| `hide` の値の検査 | 案 H1: `handler.rs` が `tools::check_values(name, args)` を呼ぶ・値の表の正本は `HideItem` | H2（行に検査の口）・H3（検査用の schema） | `-32602` は検査の段でしか出せない。H2 は `ToolSpec`・中継に波及、H3 は schema が 2 つになる |
| `-32602` の文 | `argument hide items must be one of balloonmarker, balloonnum` | SSP と同じ `Invalid params` | 要件 5.5（areka の理由の文・違いは差の一覧へ） |
| `hide` の絵 | 案 D1: 今の重ね合わせのまま本文だけ分ける。層に `hide` を渡す口は今は置かない | D2（描き直しの経路）・除く層の継ぎ目を先に置く | 層で組む areka では項目を除く＝層を外す。印の層はまだ無いので継ぎ目は使い手が居ない。`balloon-markers` が層を足すときに `Args::hide` を読む |
| `currentghost.status` のテスト | 再生中に `get_property` で読んだ答えに `scriptbusy` が無いこと（今は名前が無い `NG:`）を固定 | テストを置かない | 4.2・7.3。実装する spec へ Revalidation Triggers で申し送る |
| 利用者向けの説明の置き場 | `areka-tools.md` に「SSP と同じツールの使い方」の節を足し、差は 2 つの差の一覧へ | 新しい文書 | 要件 6.2 が `areka-tools.md` を挙げている |

### 10.3 統合の 3 つの見方

- **一般化**: `StatusQueryReply` と `render` は、後の `sstp-receive`（EXECUTE GetStatus）がそのまま使える形にした（口を一般化し、SSTP の実装はしない）。
- **作るか採るか**: 新しいクレートは採らない。MCP の検査・返信端・席の表は既存の仕組みに乗る。保存の JSON は SSP の生の応答を採る。
- **簡素化**: `reload.rs` への問う関数・系の登録の順の変更・`hide` の層の継ぎ目・`schedule/` への関数は、どれも要らないので置かない。

### 10.4 危うさ

- 受け口の送りが `TalkDone` より前という前提が崩れると、台本の `\![reload,…]` の直後に一瞬の空の答えが出うる → 実装の段で配線を読み、決定論テストで固定する。
- 返事の型の変更が kanade・本体のテストへ波及する → 型を推論で受ける所は変更不要。
- 2.9.42 の生の `tools/list` に、クライアント経由の突き合わせで見えなかった違いがあるかもしれない → 定義の一致のテストが見つける。
- 読み直しの対象ごとの SSP の測り（3.7）は設計の段で済ませた（§9.2）→ areka の振る舞いは変えず、差の一覧へ書く。

## 11. 設計の討議で確定したこと（2026-12-06）

7 議題をすべて推奨案で確定した（design.md「設計の討議で確定したこと」）。根拠の要点:

- 台本の読み直しの隙間は、`reload::drain` 全体を呼ぶと `poll_destroy` まで進み、読み取りのツールがゴースト切替の予約を起こしうる（design-validation.md の指摘 1・`reload.rs` 153〜180 行）。要求の受け渡しだけを `accept_script_requests` に切り出し、印（窓口が置く一次情報源）を読む形にした。
- SSP の測り（読み直しの対象ごと・2.9.42 の `tools/list` の生の応答・`hide` に配列でない値）は、設計の段で 1 回の SSP の起動にまとめる（`reload` 4 回は開発者の承認済み）。結果は §9 に足す。

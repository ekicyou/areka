# ギャップ分析: shiori-capability-notify

- 調べた日: 2026-12-23（作業木 `0ee16e3c`）
- 対象: `requirements.md`（未承認）と今のコード
- 方法: コードと文書を読んだ。areka も SSP も動かしていない。Windows の実測は 0 件。
- 外の資料: ukadoc・里々の文書（ukadoc の MCP）、里々のソース（`ukatech/satoriya-shiori` の `master`）、検体の `.nar` の中の YAYA の辞書

## 1. 要点

- 起動の手順は 1 本しか無い。ふつうの起動・切り替え・呼び出し・ネットワーク更新・読み直しの全部が同じ `BootInit` を通るので、送る所は 1 か所で足りる。
- 足りない物は 4 つ: 見出しの一覧、`capability` の組み立てと送出、2.x へ送らない 1 行、突き合わせのテスト。どれも手本が在る。
- 本番のコードは小さい。手間の多くはテストの直しにある。台本に無い NOTIFY で panic する偽の SHIORI が 2 つ在り、起動の並びを丸ごと比べるテストも多い。
- `ErrorLevel` の付いた 200 の応答は、今も台詞が消える。**これは `capability` を送る前から起きる**（検体の YAYA の辞書 3 本は、`capability` を見ずに `ErrorLevel` と台詞を一緒に返す）。仮 4 は、この前提で決め直す必要がある（4 章）。
- 推す形は案 C（一覧は `areka-shiori-client` の新しいファイル、組み立ては kanade の新しいファイル、送出は新しい相 1 つ）。規模 S・リスク 中。

## 2. 今のコード

### 2.1 SHIORI を読み込む道

本番で SHIORI の回り役を起こすのは `crates/areka-ghost/src/runtime.rs:747` の `spawn_shiori_actor` だけ。どの道も kanade を新しく起こして `Boot` を 1 回送る。違うのは `BootOrigin` の値だけ。

| 道 | `BootOrigin` | 作る所 | 起動の根 |
|---|---|---|---|
| ふつうの起動・前回落ちた | `Plain`・`Halted` | `crates/areka/src/main.rs:519`・`areka-session/src/ghost_switch_boot.rs:211` | `OnFirstBoot`／`OnBoot` |
| 切り替え | `ChangedFrom` | `ghost_switch_boot.rs:103` | `OnGhostChanged` |
| 呼び出し | `Called`（ほかの席は `Plain`） | `ghost_call_progress.rs:186` | `OnGhostCalled` |
| ネットワーク更新 | `Updated` | `ghost_switch_boot.rs:102` | 渡された名前（`OnUpdateComplete` など） |
| `\![reload,ghost]` | `Reloaded{Ghost}` | `areka-session/src/reload.rs:562` | なし |
| `\![reload,shiori]` | `Reloaded{Shiori}` | `ghost_session_runtime.rs:163` | なし（`OnInitialize` の Ref0＝`reload`） |

全部が `boot_start`（`schedule/boot.rs:45`）→ `on_reply` の `Phase::BootInit` の腕を通る。`Boot` は `Idle` でしか受けないので、1 回の読み込みで 2 度送ることは無い。要件 1.1〜1.5 はこの 1 か所で満たせる。

今の並び: `OnInitialize` → `username` → 既定位置の先読み（16 語）→ 起動の根 →（204 なら `OnBoot`）→ `basewareversion`。読み直しは先読みの後すぐ `basewareversion`。

### 2.2 進行の決まり

- **1 度に 1 つしか待たない**。`actor.rs` の `execute_batch` は、バッチの最後の往復の結果だけを状態機械へ戻す。NOTIFY を 2 つ同じバッチに入れると、1 つ目の失敗が消える。
- **新しい相は `awaits_reply`（`schedule/mod.rs`）にも足す**。ここは `matches!` なので、足し忘れてもコンパイルが通る。そのとき通信の失敗は故障へ進まず、起動が途中で止まる（要件 5.3 に反する）。`phase_label`・`is_live_phase`・`dispatch_phase` は `match` で網羅するので、足し忘れるとコンパイルが止まる。
- **エラー応答は起動を止めない**。NOTIFY の応答は `client.rs` の `notify_with_headers` が読まずに捨てる。要件 5.1・5.2 は今の作りで満たす。
- **終了の指示**は、起動のどの相でも `pending_close` に控える（要件 5.4）。
- **送出の記録** `shiori_request` は `round_trip_raw` が全部のイベントに出す（要件 5.6）。

### 2.3 `events.rs` の 1,000 行

`crates/areka-kanade/src/schedule/events.rs` はちょうど 1,000 行で、上限は `crates/log-capture-kit/tests/file_length_guard_test.rs` が見張る。`capability` には、許可の表の 2 行（URL と名前）と、冒頭の Reference の表の 1 行が要る。先に 3 行以上を減らす。

減らし方の手本は `events_close_all.rs`。組み立てだけを別のファイルに置き、`lib.rs` の `events` から同じ名前で公開している。

### 2.4 見出しを書く所・読む所（`crates/areka-shiori-client/src/`）

| 向き | 所 | 見出し |
|---|---|---|
| 要求（3.0） | `shiori3.rs` の `build_request` | `Charset` |
| 要求（3.0・SHIORI4） | `push_header_lines` | `SecurityLevel`・`SecurityOrigin`・`Sender`・`SenderType`・`Status`（在るときだけ）・`ID`・`Reference*` |
| 要求（追加の行） | `push_header_lines` が `RequestHeaders.extra` を書く | 名前を決めるのは kanade。今は `OnHostComplete` の `Tag` と `Status`（`areka-kanade/src/host_post.rs` の `HEADER_TAG`・`HEADER_STATUS`、運ぶのは `msg.rs:499` の `extra_headers`） |
| 応答（3.0） | `scan_charset_header`・`read_header_fields` | `Charset`・`Value`・`ErrorLevel`・`ErrorDescription`・`SecurityLevel` |
| 応答（SHIORI4） | `shiori4.rs` が `read_header_fields` を呼ぶ | 上から `Charset` を除いた 4 つ |

- 要件 2.1 の 6 つは、上の表と合う。3.0 と SHIORI4 で拡張の見出しに差は無いので、仮 3（同じ中身を送る）はコードの事実と合う。
- `areka-shiori-client` の型を使ってよいのは、kanade では `shiori/real.rs` だけ。ただし `events.rs` は `ABSENT_REFERENCE` を `crate::shiori::real` 経由で使っており、一覧も同じ道で渡せる。

### 2.5 SHIORI/2.x

`shiori2.rs:106` の `Method::Notify if id == "basewareversion" => None` に `capability` を足せば足りる。`encode_for` が DEBUG の `shiori2_event_not_sent` を 1 行出し、`notify` は `Ok(())` を返すので、起動はそのまま進む（要件 3.1・3.2）。kanade は版を知らないまま送出を試みるので、TRACE の `shiori_request` は 2.x でも 1 行出る（`basewareversion` と同じ）。

### 2.6 文字コードの交渉

`crates/areka-ghost/src/shiori_wiring.rs:255` 付近の注記は、文字コードを採用する前に既定の `Charset` を名乗る要求を「3 本」と書いている。`capability` を `username` の前に足すと 4 本になる。中身は ASCII だけなので、値は化けない。注記は直す。

## 3. 要件と今のコードの対応

| 要件 | 今 | 差 |
|---|---|---|
| 1.1〜1.5 送る時点と回数 | 起動の道は 1 本 | **無い**: 送出。並びは 1 か所で決まる |
| 2.1〜2.4 中身 | 見出しの読み書きは在る | **無い**: 一覧 |
| 2.5 SSP に合わせる | 記録なし | **未確認**: SSP の Reference の中身（Windows が要る） |
| 3.1・3.2 2.x | `basewareversion` の行が在る | **無い**: 1 行 |
| 3.3 SHIORI4 | `push_header_lines` を共に使う | 差なし |
| 4.1 書く見出し → 一覧 | `build_request` は純粋な関数 | **無い**: テスト。`extra` の名前は kanade に在る（**制約**） |
| 4.2 読む見出し → 一覧 | 名前は `if` の並びに直に書いてある | **制約**: 外から呼ぶだけでは、読む名前を数え上げられない（5.2） |
| 4.3 一覧 → 実物 | 書く側・読む側とも呼べば分かる | **無い**: テスト |
| 4.4 一覧は 1 か所 | — | **無い**: 一覧の置き場 |
| 4.5 窓を使わない | 書き手も読み手も Win32 を使わない | 差なし（クレートのビルドの条件は今のまま） |
| 5.1・5.2・5.4・5.6 | 今の作りで満たす | 差なし |
| 5.3 失敗の扱い | `awaits_reply` が決める | **制約**: 新しい相を足し忘れない |
| 5.5 ほかの順を変えない | — | テストの期待に 1 行ずつ入る（6 章） |
| 6.1〜6.3 文書 | 台帳は `absent`、COMPAT は「送っていない」 | **無い**: 更新（7 章） |

## 4. `ErrorLevel`（仮 4）

### 4.1 今の areka は台詞を捨てる

`client.rs:463` の `map_get_result` は、`status == 400 || status == 500 || error_level.is_some()` を先に見て `Err` を返す。応答が 200 で `Value` が在っても、`Value` はここで消える。kanade の `round_trip_folding` が 204 と同じに写し、WARN の `shiori_error_response` を 1 行残す。`client_tests.rs` の `map_get_result_200_with_error_level_is_error` がこの形を固定している。`OnTranslate` だけは、訳を捨てて元の台詞で進む。

正典はこの扱いを求めていない。ukadoc の SHIORI/3.0 の response は、レベルを次のように定める。

> - info: 情報。エラーではない。
> - warning: 警告。記述ミスなどがあり、処理は停止していないが対処したほうがいいもの。
>
> このヘッダがある場合は、ユーザーになにかしらのエラーが起きたことが通知される。

台詞を捨てるとは書いていない。areka は `info` でも捨てる。

### 4.2 YAYA のゴーストでは、もう起きる

検体の `claudia`・`konnoyayame`・`emily4` のシステム辞書は、GET の応答で `Value` を書いた後に、新しいエラーが在れば `ErrorLevel` と `ErrorDescription` を足す（`claudia` では `yaya_base/shiori3.dic` の 659〜683 行）。`SHIORI3FW.Capability` は値を受けるだけで、この判定には使わない。したがって、辞書のエラーが新しく出た回の台詞は、**`capability` を送っていない今も**消える（コードと辞書を読んだ結論。実機では確かめていない）。

### 4.3 里々: 文書とソース

文書（ukadoc の MCP・`satori:shiori/protocol`）:

> ErrorLevel / ErrorDescription: エラー通知（ベースウェアが capability で response.errorlevel を通知したときだけ。ShioriLint の結果は通知の有無に関係なく返ります）

文書（`satori:system/vars-debug`）:

> 対応していないときは、エラーがダイアログボックスで表示されます。

ソース（`master`）は、文書と 1 点違う。

- 見出しで返すかどうかの旗 `log_mode` は、**初めから真**（`satoriya/_/Sender.h` の `error_buf`。注記は「初期logmodeはtrueでないとload時をカバーできない」）。
- 旗が変わるのは `capability` を受けたときだけ。Reference に `response.errorlevel` が在れば真、無ければ偽（`satori_CreateResponce.cpp`）。偽にすると、溜めたエラーを `MessageBox` で出す。
- 旗が真でエラーが在れば、状態や `Value` に関わらず `ErrorLevel`（値は `critical`）を足す（`satori_AnalyzeRequest.cpp`）。`Value` は消さない。

このソースのとおりなら、結果は次のようになる。

| areka の通知 | 里々の動き | areka での見え方 |
|---|---|---|
| `capability` を送らない（今） | 見出しで返す | 台詞が消える |
| `response.errorlevel` を載せて送る | 見出しで返す | 今と同じ（台詞が消える） |
| `response.errorlevel` を載せずに送る | ダイアログを出す | helper の中でモーダルのダイアログが開き、閉じるまで応答が返らない。応答の期限は既定 60 秒（`process_host.rs:70`）で、過ぎると故障の扱いになる見込み（推定） |

**載せても今より悪くならず、載せないと悪くなる見込み**である。`requirements.md` の仮 4 の「ダイアログの代わりに、その台詞が消えるおそれがある」は、このソースとは合わない。

確かめていないこと:

- 検体 `R_POST_and_KOMAINU` の `satori.dll` の版が、このソースと同じ動きをするか。
- 仮 4 は、この `satori.dll` に `response.errorlevel` の文字列が在ると書いている。今回、ファイルのバイト列をそのまま探すと `errorlevel`・`ErrorLevel`・`capability` は 0 件だった。圧縮された DLL の可能性があるが、調べていない。要件の書き手が何で確かめたかを添える必要がある。

### 4.4 直すなら小さい

| 案 | 中身 | 規模 |
|---|---|---|
| E1 そのまま | 6 つを載せ、`ErrorLevel` の扱いは変えない。台詞が消える不具合は別の spec に起こす | 0 |
| E2 この spec で直す | `map_get_result` のエラーの条件を、400・500 か「`ErrorLevel` が在って `Value` が無い」に狭める。200 で `Value` が在れば台詞を返し、WARN を 1 行残す | 本番は `client.rs` の 1 関数と記録 1 行。逆にするテスト 1 件、足すテスト 2〜3 件、COMPAT の「SHIORI のエラー応答」の行、台帳の `ErrorLevel`・`ErrorDescription` の 2 行 |
| E3 載せない | `response.errorlevel`・`response.errordescription` を外す | 0。ただし里々でダイアログが出る見込み |

E2 は、要件の Out of scope（「`ErrorLevel` の付いた応答の扱いの変更」）と、開発者の裁定（2026-09-24・`areka-P0-shiori-fault-notice`）の行に触る。裁定が決めたのは「エラー応答を致命の失敗にしない」ことで、E2 はその向きと食い違わない。ただし「`ErrorLevel` 付きは 204 と同じ」という文は変わるので、開発者の承認が要る。

E2 の影響は `username` などの資源の問い合わせにも及び、値が使われるようになる。他のゴーストへの NOTIFY の判定（`read_notify_status`）は別の関数なので変わらない。

## 5. 作り方の案

### 5.1 送出の作り

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| A 今のファイルを広げる | 組み立ても `events.rs`、一覧は `shiori3.rs`。相 `BootCapability` を足す | 新しいファイルが無い | `events.rs` に入らない。先に何かを移す必要がある |
| B 相を足さない | `BootDefaultPositions` と同じ形の `Action` を作り、`actor.rs` の中で往復する | 状態機械のテストの直しが少ない | 失敗を状態機械へ返す道を別に作らないと要件 5.3 を満たせない。`actor.rs` は 988 行で余りが 12 行 |
| **C 分けて足す（推す）** | 一覧は `areka-shiori-client/src/capability.rs`（新）。組み立ては `schedule/events_baseware.rs`（新）。`baseware_version` もそこへ移し、`events.rs` を約 16 行減らして 3 行足す。`boot.rs` に相を 1 つ足す | 失敗・終了の指示・記録が今の仕組みのまま効く。`minute-hour-events` を待たずに済む | 起動の段が 1 つ増え、応答を順に渡すテストに 1 行ずつ足す |

`OnInitialize` と `capability` を同じバッチに並べる形は、2.2 の決まり（最後の結果しか残らない）に反するので候補から外した。

許可の表 `ALLOWED_EVENT_IDS` ごと移す手もある。約 200 行減るが、台帳の注記と多くの brief が `events.rs の ALLOWED_EVENT_IDS` と書いており、直す文書が増える。

### 5.2 突き合わせのテスト

**書く側（要件 4.1・4.3）** は、呼べば分かる。`status` を `Some` にし、欄を全部埋めて `build_request` を呼び、出た行の名前を集めて一覧と比べる。入れ物を `..` を使わずに組めば、欄を足した人はコンパイルが止まって気づく。

`extra` の名前は kanade が決めるので、`areka-shiori-client` のテストからは見えない。

| 案 | 中身 | 注意 |
|---|---|---|
| X1 | kanade にもテストを 1 本置き、`EventId::HostComplete` の `extra_headers` の名前が一覧か「載せない見出し」に在ることを確かめる | テストが 2 つのクレートに分かれる。一覧は 1 つのまま |
| X2 | `areka-shiori-client` の「載せない見出し」に `Tag` を書くだけ | 後の spec が `extra` に名前を足しても赤にならない。要件 4.1 を満たさない |

`mcp-shiori-query` は `extra` に `X-MCP-PassThru-*` を足す見込みなので、X1 が要る。末尾が変わる名前は前方一致で「載せない見出し」に書く形になる。`OnHostComplete` の `Status` は意味が違う（完了の結果）が、名前は `request.status` と同じなので照合は通る。

**読む側（要件 4.2・4.3）** は、一覧の名前を持つ応答を渡して読めることなら確かめられる。逆の向き（読む名前が全部一覧に在るか）は、呼ぶだけでは分からない。

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| R1 読み手を表から動かす | `read_header_fields` が、名前と欄を結ぶ 1 つの表を引く。一覧の `response.` はその表から作る | ずれようが無い | 読み手の本体に触る（要件の「見出しの読み書きは変えない」に近い）。2.x の値の見出しの差し替えと `Charset` の別の道が残る |
| R2 ソースを読む | テストが `include_str!("shiori3.rs")` で `eq_ignore_ascii_case("…")` の名前を集める | 本番に触らない。`client_tests.rs:372` に同じ手の先例が在る | 書き方が変わると集められない。0 件なら赤にする備えが要る |
| R3 型で気づかせる | `HeaderFields`・`ParsedResponse` を `..` なしで分解し、欄の数と一覧を比べる | 簡単 | 欄を作らずに読む見出しは見逃す |
| R4 正典の名前を全部渡す | ukadoc の応答の見出しを 1 つずつ渡し、結果が変わるものを数える | 本番に触らない | 正典に無い名前（`ArekaScript` など）は、表に足すまで見逃す |

推すのは R2 と R3 の組み合わせ。R1 が最も確かだが、本番の読み手を変えることを認めるかの判断が要る。

### 5.3 一覧の形

`areka-shiori-client` に、向き・名前・載せるかどうかを持つ定数の表を 1 つ置く。例: `{ side: Request, name: "SecurityOrigin", announced: true }`。送る文字列は、`announced` の行を小文字にして作る。「載せない見出し」も同じ表に入るので、テストも送出も 1 つの表を使う（要件 4.4）。

## 6. 直すテスト

数は検索で数えた目安。実行していない。

### 6.1 台本に無い NOTIFY で panic する偽の SHIORI（2 つ）

- `crates/areka-runtime/src/spine.rs`（`ScriptedShioriBackend`。`areka-session`・`areka` も使う）
- `crates/areka-ghost/tests/ghost/spine_e2e_test.rs`（同じ名前の別の型）

`OnInitialize` を台本に書く所は 24 ファイル・28 か所ある。**どちらの `build()` にも、`username` と既定位置の語を補う処理が在る**（後者は既定位置だけ）。同じ所で `capability` を 1 件補えば、この 28 か所の大半は直さずに済む。

### 6.2 起動の並びをそのまま比べるテスト

| 所 | ファイル | 目安 |
|---|---|---|
| kanade の状態機械（応答を順に渡す） | `schedule/` の `boot_test_support`・`boot_reply_branch_tests`・`boot_root_tests`・`boot_reload_tests`・`boot_sequence_tests`・`external_state_tests`（4 つの経路）・`translate_test_support`・`translate_tests`・`translate_path_tests`・`script_log_tests`・`start_kind_tests`・`talk_meta_tests`・`talk_record_tests`・`post_settle_idle_tests` | 14 ファイル・約 20 か所に 1 行ずつ |
| 相の一覧を持つテスト | `actor_resources_tests`・`close_all_tests`・`external_state_tests`・`helper_exit_tests`・`host_complete_reply_tests`・`boot_sequence_tests`・`translate_test_support` | 7 ファイル |
| 許可の表の逐語の写し | `events_tests.rs`（`allowed_event_ids_are_exactly_…` と `every_construction_function_…`） | 2 件 |
| kanade の殻と結合 | `actor_tests.rs`・`tests/kanade/full_run_test.rs`・`tests/kanade/prefetch_test.rs` | 3 件 |
| ghost の結合 | `spine_e2e_test.rs` の `expected_boot_prefix_with`・`emo2_greeting_e2e_test.rs` | 2 か所 |
| session・areka の切り替えと更新 | `shell_balloon_switch_session_{balloon,abort,lap}_tests`・`ghost_switch_boot_event_tests`・`ghost_call_flow_tests`・`ghost_session_switch_tests`・`ghost_session_switch_fallback_tests`・`shell_balloon_switch_session_update_tests`・`worker_path_tests`・`desk_reload_tests` | 10 ファイル・約 25 か所。多くは `with_boot_default_positions`（`ghost_switch_test_support.rs`）で期待を作るので、この関数で `username` の前に 1 行足せれば 1 か所で済む見込み |
| 番号で切り出すテスト | `worker_path_tests.rs:286`（`[5 + …]`）・`spine_boot_smoke_tests.rs`（`boot_len`） | 2 件 |
| 一周の照合 | `areka/src/runtime_tests/spine_conformance_script.rs`（呼び出しの列と `Status` の列） | 2 つの表 |

GET だけを比べるもの（`actor_resources_boot_tests`・`translate_test`）と、`basewareversion` が在るかだけを見るもの（約 20 か所）は変わらない。

## 7. 文書

- 台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `capability` の行を `implemented` にする。同じファイルの「群 4」の件数（25）と `ALLOWED_EVENT_IDS` の説明、`briefing-shiori.md` の一覧も古くなる。`ukadoc-survey` で作り直す文書かどうかは実装のときに確かめる。
- `events.rs` から `baseware_version` を移すなら、台帳の `basewareversion` の「構築関数」の行も直す。
- `doc/compat-architecture.md` の「送らない行」（999 行）を要件 6.2 のとおり直す。§8 に、線引きと、`basewareversion` との前後の違いを足す。

## 8. ほかの spec との境

| spec | 重なり | 扱い |
|---|---|---|
| `minute-hour-events` | `events.rs` を減らし、許可の表に 2 行足す | 同時に走らせない。案 C ならどちらが先でもよい |
| `os-state-events`・`desktop-change-events`・`now-playing-events`・`surface-restore-event`・`key-press-event`・`ghost-communicate` | 許可の表 | 同じウェーブに置かない（各 brief の決まりと同じ） |
| `ondestroy-on-exit` | `schedule/{mod,close,change}.rs`。`mod.rs` に両方が触る | 同時に走らせない。許可の表は触らない |
| `balloon-markers` | brief に「見出し」・`capability` の記述は無い。応答の `Marker` を読むなら一覧に足す | 突き合わせのテストが知らせる |
| `mcp-shiori-query`・`sstp-receive` | `extra` に行を足す・応答の見出しを増やす | 先に着地した側の表に、後の側が足す |
| `areka-script` | `response.arekascript` を足す。この spec を前提にする | 正典に無い名前なので、R4 だけのテストでは見逃す |

## 9. 要件の間違い・無理のある所

1. **仮 4 の説明**: 台詞が消える原因を `capability` の通知としているが、YAYA では通知が無くても起きる。里々もソースでは同じ（4.2・4.3）。
2. **仮 4 の「`satori.dll` に文字列が在る」**: 今回の探し方では 0 件で、再現しなかった（4.3）。
3. **要件 4.2**: 満たせるが、読み手を呼ぶだけのテストでは無理。R1〜R4 のどれかを選ぶ（5.2）。
4. **要件 2.3・2.4 の抜け**: 応答の `Sender` と `Reference*` は areka が読まないが、どちらの項にも出てこない。読まないので一覧には載らず、動きは変わらない。文を足すかだけの話。
5. ほかに、今のコードで作れない要件は見つからなかった。

## 10. 規模とリスク

- **規模: S（1〜3 日・3〜5 タスク）**。本番は 6 ファイルほどで、手本が全部在る。テストの直しが多い。E2 を入れても S に収まる。
- **リスク: 中**。起動の並びは全部のゴーストが通る。`awaits_reply` の足し忘れはコンパイラが見つけない。SSP の中身が未確認で、後で一覧が変わる見込みがある。

## 11. 要件の話し合いで決めること

1. **仮 4**: E1（載せる・扱いはそのまま）、E2（載せて、台詞を残すように直す）、E3（載せない）のどれか。推すのは載せること。直しをこの spec に入れるか別に起こすかは、開発者が決める。
2. **仮 1**: `capability` は `OnInitialize` の直後、`basewareversion` は今の場所のままでよいか。SSP は `basewareversion` → `capability` の順で、どちらも起動の台詞の前。
3. **仮 3**: SHIORI4 へも同じ中身で送るか。コードの差は無い。
4. **仮 2**: 載せるのは「SSP拡張」の見出しだけでよいか。ukadoc の `capability` の項は、小文字にする例に「SecurityLevel→securitylevel」を挙げる。応答の `SecurityLevel` は拡張、要求の `SecurityLevel` は拡張ではないので、どちらの例かは読み取れない。
5. **要件 4.2 の確かめ方**: 読み手を表から動かすこと（R1）を認めるか、本番に触らない形（R2＋R3）にするか。
6. **`extra` の見出し**: kanade にもテストを 1 本置くか（X1）。
7. **`events.rs` の減らし方**: この spec で `baseware_version` を移すか、`minute-hour-events` を先にするか。

## 12. 設計と実装へ持ち越す調べ物

- **SSP が `capability` に並べる中身と順**（Windows と SSP が要る。実装の最初のタスク）。
- **里々の検体での実機の確かめ**: エラーの出る辞書で、台詞・ダイアログ・応答の見出しがどうなるか。
- SSP が、200 で `Value` と `ErrorLevel` の両方が在る応答の台詞を再生するか（E2 の根拠になる）。
- 台帳と `briefing-shiori.md`・`linkage.md` の件数を直す手順。

## 13. 設計へ送る判断（要件の話し合いの前に整理）

11 章のうち、次の 3 つは作り方の判断なので設計で決める。

- 要件 4.2 の確かめ方（11 章の 5）。本番の読み手に触らない R2＋R3 を第一の案とする。
- `extra` の見出しの確かめ（11 章の 6）。X1 を第一の案とする。
- `events.rs` の減らし方（11 章の 7）。この spec で `baseware_version` を新しいファイルへ移す案を第一とする。

9 章の 1・2・4 は `requirements.md` に反映した（仮 4 の説明を改め、再現しなかった `satori.dll` の文字列の記述を外し、要件 2.3 に応答の `Sender`・`Reference*` を足した）。

## 14. 要件の話し合いの決め（2026-12-23・開発者が推奨案を一括で承認）

本文の「仮 1〜4」は、`requirements.md` の「決め 1〜4」にあたる。

- 11 章の 1: 2 つのエラーの見出しを載せる。台詞が消える不具合の直し（E2）は、別の spec `shiori-error-level-keep-value` に切り出した。
- 11 章の 2: `OnInitialize` の直後に送る。`basewareversion` は動かさない。
- 11 章の 3: SHIORI4 の相手へも同じ中身を送る。
- 11 章の 4: 正典が「SSP拡張」と記す見出しだけを載せる。SSP の中身は実装の最初に測る。

## 15. 設計の記録（2026-12-23・作業木 `a0364bf`）

### 15.1 調べ方

- 種類: 今の仕組みの拡張なので、軽い調査で足りる。外の技術の調べは無い。
- 使ったスキル: `kiro-spec-design`（境界を先に決める・設計の関門）、`japanese-writing`（文の書き方）。
- 2〜6 章のうち、設計が頼る事実をコードで読み直した。areka も SSP も動かしていない。

### 15.2 読み直して分かったこと

- 2.2・2.3・2.4・2.5 章の記述は今のコードと合う。`events.rs` は 1,000 行のままである。
- 応答の見出しの名前を `eq_ignore_ascii_case("…")` で書く所は、`shiori3.rs` の 4 か所だけ。`shiori4.rs` は `read_header_fields` を呼ぶ。`Value` だけは引数 `value_header` で渡る。R2 の検査はこの形に合わせ、名前でない引数が 1 か所だけであることも数える。
- `OnHostComplete` の追加の見出しは `schedule/host_complete.rs` の `complete_call` だけが作り、`host_complete_tests.rs` が既に中身を取り出している。X1 のテストはここに足す。
- `with_boot_default_positions` を `["GET username"]` だけで呼ぶ所が `ghost_switch_reload_tests.rs` に 2 か所在る。`GET username` の直前に差し込む形なら、どちらも壊れない（GET だけを調べているため）。
- `translate_tests.rs` の `reply_whose_batch_sends_the_next_get_notes_that_get` は、`OnInitialize` の応答がすぐ GET を出すことを前提にしている。応答を 1 つ足すだけでなく、間の NOTIFY では控えが無いことも書き直す。
- 今の areka は台本の `\![notify,ID,…]` を NOTIFY で送る（`schedule/script_raise.rs`）。里々の動きは、この spec のコードを書く前に確かめられる。
- SSP の記録は、SHIORI/3.0 のゴースト `emily4` の `ssp_shiori_log.txt` で取れる（`completed/ghost-call/research.md` 9 章の測り方）。

### 15.3 まとめ直し（synthesis）

- **一般化**: 「載せる見出し」「載せない見出し」「突き合わせの基準」は、1 つの表の見方の違いである。表 1 つに `announced` の印を付けて済ませる。
- **作るか、在るものを使うか**: 起動の相・`awaits_reply`・`pending_close`・`shiori_request`・`shiori2_event_not_sent` は在るものを使う。新しく作るのは表と組み立ての関数 1 つだけ。
- **減らしたもの**: 前方一致の行（今は使う見出しが無い）、版ごとの中身の分岐（3.0 と SHIORI4 で差が無い）、`capability` 専用のログ（送出の記録が在る）。

### 15.4 決め

| 決め | 選んだもの | 理由 |
|---|---|---|
| 送出の作り | 案 C | 5.1 章のとおり |
| `baseware_version` の移し方 | `events_baseware.rs` へ移し、`events.rs` から再び公開する | 呼び手と既存のテストの `events::baseware_version` を直さずに済む。`events_close_all.rs` は `lib.rs` から直に公開しているので、その点だけ手本と違う |
| 読む側の突き合わせ | R2＋R3 | 本番の読み手に触らない。欄も足さず比べ方も変えた読み方は見つけられない |
| `extra` の突き合わせ | X1 に、`EventId` の全種類の `match` を足す | `extra_headers` は `_ => &[]` で受けるので、別の種類が見出しを運び始めても `OnHostComplete` だけのテストでは気づけない |
| 表の対象 | 3.0 と SHIORI4 | 2.x の相手へは `capability` を送らない（仮定） |

### 15.5 リスク

- SSP の中身が仮の答えと違う → 直す所を、表と期待値のテスト 1 つに限った。
- `awaits_reply` の足し忘れ → `failure_test.rs` の期限切れのテストで見つける。
- 直すテストの見落とし → Windows で動かしていないので残る。実装のときに、触ったクレートのテストで見つかる。

## 16. 設計の話し合いの決め（2026-12-23・開発者が推奨案を一括で承認）

- 里々の測りが見込みと違ったら、実装へ進まず開発者に報告する。起動で応答が止まるおそれがあるため。
- 読む見出しの突き合わせは R2＋R3 のままにする。読み手を表から動かす R1 は、全部のゴーストが通る処理を書き換えるので採らない。
- 2.x だけの見出しは表に入れない。2.x の相手へは `capability` を送らないため。

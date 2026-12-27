# ギャップ分析: mcp-shiori-query

- 調べた日: 2026-12-23（main `e501787` の上の作業木 `69d1ba8`）
- 対象: `requirements.md`（未承認）と今のコード
- 方法: コードと文書を読んだ。areka も SSP も動かしていない。**ビルドとテストも走らせていない**（この環境は Linux で、Windows 向けの確かめができない）。「赤になる」「コンパイルが止まる」は、コードから読んだ見込みである。
- 外の資料: ukadoc の SHIORI/3.0 の要求と応答の 2 節は、MCP `ukadoc` で読み直し、要件の引用と同じだと確かめた。SSTP の 2 節と、SHIORI ごとの表（YAYA・里々ほか）は読み直していない。

## 1. 要点

- 要求の側は小さい。追加のヘッダを書く入れ物 `RequestHeaders.extra` が在り、SHIORI/3.0 と SHIORI4 には今も書ける。足りないのは、SHIORI/2.x で書くことと、値の検査である。
- 応答の側が大きい。状態の番号とヘッダは、`areka-shiori-client` から MCP の答えまでの 5 つの段で、順に捨てられている（3 章）。
- 応答を運ぶ型を広げると、直す箇所が多い。`ShioriOutcome` の `Value` と `NoContent` は 85 ファイルの 355 行に出てくる。しかも要件 7.3（`raise_event` を固定しているテストを書き換えない）とぶつかる。
- `actor.rs`（988 行）は、設計が main に在る 4 本の spec がすでに残りの行を使う予定である。この spec は、足す前に減らす必要がある（6 章）。
- 要件の誤りは 5 件、決まっていない点は 5 件見つけた（8 章）。
- 推す組み合わせは、線の層に「状態とヘッダを返す新しい手」を足し、kanade では要求に付けた受け取り口へ書く形（4 章の B2 と R4）。規模 M・リスク 中。

## 2. 今のコード

### 2.1 `raise_event` の道

| 段 | 所 | すること |
|---|---|---|
| MCP の入口 | `crates/areka-mcp/src/tools/raise_event.rs`・`check.rs`・`handler.rs` | 引数の検査と詰め替え |
| 待ち | `crates/areka-mcp/src/tools/bridge.rs` の `call` | 最長 10 秒待つ |
| 振り分け | `crates/areka/src/mcp/mod.rs:89` の `dispatch` | 宛先を決め、`withhold_event` で断るかを見る |
| 処理 | `crates/areka/src/mcp/raise_event.rs` | `validate_notify` → `ask_kanade` → `later` |
| kanade の殻 | `crates/areka-kanade/src/actor.rs:219` | 受け付けの判定を控え、`Input::SstpNotify` へ写す |
| 運行表 | `schedule/sstp.rs:221` の `on_notify`・`:261` の `on_notify_reply` | GET を 1 つ作る。台本が返れば新しいトークを始める |
| 往復 | `actor.rs:669` の `round_trip_folding`・`:712` の `round_trip_raw` | 名前の検査・Reference の掃除・送受・エラー応答の写し |
| SHIORI の回り役 | `shiori/real.rs:330` の `handle_call` | `ShioriBackend::get_with_headers` を呼ぶ |
| 線の層 | `crates/areka-shiori-client/src/client.rs:176` | 要求を組んで送り、応答を読む |
| 返事 | `actor_sstp.rs` の `first_reply_of`・`answer` | `SstpNotifyOutcome` を 1 回返す |

### 2.2 使える物

- **追加のヘッダの行**: `RequestHeaders.extra` を `push_header_lines` が `ID` の直後に書く（`shiori3.rs:144`）。中身は `EventId::extra_headers()`（`msg.rs:499`）が決め、今は `HostComplete` だけが返す。
- **MCP の部品**: `ask_kanade` と `KanadeAsk`（`resolve.rs`）は、返事の型を選ばない。文言は `NOT_NOW`・`UNAVAILABLE`、独自のツールの表は `OWN_TABLE`、値の検査の口は `check_values` を使える。
- **頼み手の情報**: `SstpAsk`（`schedule/sstp.rs:29`）を値で組むのは同じファイルの関数だけで、テストは関数を呼ぶ。欄を足しても今のテストは壊れない。
- **既定の実装を持つ手を足す先例**: `ShioriBackend::notify_reading_status_with_headers`。roadmap の 520 行目も、`ShioriBackend` の引数を変えずに既定つきの新しい手を足す形を推している。

### 2.3 ツールを 1 本足す手順

`doc/ssp-mcp/areka-tools.md` の ⑹ に表が在る。ただし**表に載っていない所が 1 つ在る**。`crates/areka/src/mcp/mod.rs:93` の `let event = match &call` は、交代モードで隠れているゴーストへ送るかを決める。`_ => None` の腕が在るので、足し忘れてもコンパイルは止まらない。足し忘れると、`raise_event` が断る場面で `query_shiori` だけが届き、要件 4.9 に反する。

## 3. 応答の側: どこで何が消えるか

| 段 | 所 | 残る物 | 消える物 |
|---|---|---|---|
| 1. 読み | `shiori3.rs:341` `read_header_fields` | 状態・`Value`・`ErrorLevel`・`ErrorDescription`・`SecurityLevel` | ほかのヘッダは読み飛ばす（`:364` の注記）。3 つの版が全部ここを通る |
| 2. 判定 | `client.rs:462` `map_get_result`・`:477` `map_get_reply` | 値と `SecurityLevel` | 200・311・312 の区別。204 は `Ok(None)` になり、値を入れる `ValueReply` ごと無くなる |
| 3. 写し | `real.rs:330` `handle_call`・`:288` `map_error` | `Value`・`NoContent`・`Failed(Status{番号})`・`Failed(Shiori)` | 成功の状態の番号。SHIORI4 の負の状態と読めない応答は、どちらも `Failed(Shiori)` |
| 4. 往復 | `actor.rs:669` `round_trip_folding` | 204 と同じ `NoContent` と、印 `Folded{status}` | エラーの中身（WARN `shiori_error_response` だけに残る） |
| 5. 返事 | `actor_sstp.rs` `first_reply_of`・`answer` | `Script`・`NoScript`・`NotAccepted`・`Failed` | `Folded.status`。`raise_event` の返事では読まない |

段 1 だけ直しても足りない。204 の応答のヘッダは、段 2 の戻り値の型に置き場が無い。

## 4. 応答を運ぶ形の案

段 1〜2（線の層）、段 3 の入口（`ShioriBackend`）、段 3〜5（kanade の中）の 3 つに分けて比べる。

### 4.1 線の層: どう読むか

| 案 | 中身 | 良い点 | 困る点 |
|---|---|---|---|
| E1 | `ParsedResponse` に欄を足し、頭が一致するヘッダをいつも集める | 1 回で読める。`shiori-capability-notify` の突き合わせのテスト（`ParsedResponse` を `..` なしで分解）が足し忘れを知らせる | `ParsedResponse` を値で組むテスト（`client_tests.rs`・`shiori3_tests.rs`・`shiori4_tests.rs` の 12 か所）を直す。ほかの GET でも頭の比較が 1 回増える |
| E2 | 頼まれたときだけ、別の関数でヘッダの行を読む | ほかの GET は何も変わらない。今のテストも直さない | 復号が 2 回になるか、復号した文字を分け合う手直しが要る。突き合わせのテストが見つけられない読み方になる |
| E3 | 知らないヘッダを全部集め、上の層で選ぶ | 線の層が頭の文字列を知らずに済む | どの応答でも確保が増える。`alloc_talk_shiori_tests.rs` は本番の `parse_response` を通してトークごとの確保を数えるので、赤になる見込み |

- E1 は、一致したヘッダが無ければ `Vec` の確保が起きない。
- 要件 4.7 は、返さなかった `X-SSTP-PassThru-*` の名前を記録するよう求める。返す頭（`X-MCP-PassThru-`）のほかに、記録だけする頭も線の層へ渡すか、線の層で両方を集める必要がある。
- `shiori-capability-notify` のテストは、`shiori3.rs` と `shiori4.rs` の `eq_ignore_ascii_case(` の数を数える。頭の比較にこの名前を使うと、そのテストが赤になる。同じ変更で直す。

### 4.2 `ShioriBackend` の入口

本番とテストを合わせて 30 の実装が在る（26 ファイル）。

| 案 | 中身 | 今の実装への影響 |
|---|---|---|
| B1 | `get_with_headers` の戻り値を、状態とヘッダを持つ型に替える | 上書きしている実装（本番 1・テスト 5 ほど）と、`map_get_reply` を使う `alloc_talk_test_support_shiori.rs` を直す |
| **B2** | 新しい手を 1 つ足す。既定は `get_with_headers` を呼び、値が在れば 200、無ければ 204、`ShioriError::Status` ならその番号とみなし、ヘッダは空にする | 0。本番の `ShioriConnection` だけが上書きする。`--option dontloadmodule` の `EmptyShiori` も、既定のまま `status=204 headers=0` と答えられる |
| B3 | `ValueReply` と `ShioriError::Status` に欄を足す | 値で組んでいるテストを直す。それでも 204 の置き場が無いので、単独では足りない |

B2 なら、ほかの GET（起動・毎秒・マウス・翻訳・資源の問い合わせ）は今の手のままで、動きも型も変わらない。`real_resource_mark_tests.rs` は、手ごとに `self.client(id, true)` を通ることをソースの文字で確かめている。新しい手の行をここに足す。

### 4.3 kanade の中

| 案 | 中身 | 直す箇所 | 要件 7.3 |
|---|---|---|---|
| R1 | `ShioriOutcome` の `Value`・`NoContent`・`Failed` に欄を足す | 85 ファイル・355 行のうち、値で組む所と分解する所 | 反する |
| R2 | `ShioriMsg::Request` の返信端を、結果と事実の組にする | 偽の SHIORI のほぼ全部（`ShioriMsg::Request` は 24 ファイル） | 反する。`actor_sstp_tests.rs`・`actor_raise_reply_tests.rs` の偽の SHIORI が `ShioriOutcome` を直に返している |
| R3 | `ShioriMsg` に問い合わせ用の種類を足す | `match` で全種類を挙げる偽の SHIORI に腕を足す（`actor_raise_reply_tests.rs` を含む） | 広く読むと反する |
| **R4** | 要求に「事実の受け取り口」を付ける。殻が口を作って `EventId` の新しい種類に持たせ、`handle_call` が返事より先に状態とヘッダを書き、返事を組む所が読む | `EventId` を網羅する `match`（`msg.rs` 1・`request_origin.rs` 1・`actor.rs` 2）と `handle_call` | 守れる |

- **R4 の困る点**: 名前を表す型 `EventId` が、書き換わる口を抱える。`EventId` は `Clone`・`PartialEq`・`Debug` を持つので、口の比べ方（中身を見ずに等しいとする、など）を決める必要がある。翻訳の出どころの控え（`SourceEvent`）にも写しが残るが、`OnTranslate` の要求は別の種類（`EventId::Translate`）なので、組は付かない（要件 2.3）。
- **R4 の良い点**: `ShioriMsg`・`ShioriOutcome`・`BatchResult`・往復の関数の形が変わらない。エラー応答を 204 に写す今の扱いもそのまま使える。
- 口に何も書かれないまま `NoContent` が届いたときの答えは、設計で決める。読めない応答（要件 4.11）と負の状態（8.2 の U1）も、口に種類として書けば見分けられる。

### 4.4 kanade の入口と返事の型

次の 3 つは**欄も種類も足せない**。`raise_event` のテストが `..` なしで組み立てや分解をしているためである。

| 型 | `..` なしで使うテスト |
|---|---|
| `KanadeMsg::SstpNotify` | `areka/src/mcp/raise_event_tests.rs:50`・`actor_sstp_tests.rs:65`・`actor_host_complete_tests.rs:127` ほか |
| `Input::SstpNotify` | `actor_sstp_tests.rs`・`schedule/sstp_notify_tests.rs` ほか |
| `EventId::Sstp(名前, 出どころ)` と `events::sstp_notify` の引数 | `sstp_tests.rs`・`request_origin_tests.rs`・`real_headers_tests.rs` ほか |

`SstpNotifyOutcome` に種類を足すと、`raise_event.rs` の網羅の `match` に起きない腕が要る。したがって次の形が合う。

- `KanadeMsg` に新しい種類を足し、返事も新しい型にする。
- `Input::SstpNotify` はそのまま使い、組と口は `SstpAsk` の新しい欄で運ぶ。
- 組が在る・口が在るときの要求は `schedule/sstp.rs` の中で組む（brief の「棚卸60の再測定」と同じ）。`events.rs`（1,000 行ちょうど）には触らない。

## 5. 要件ごとの突き合わせ

印: ○＝今の仕組みで満たせる、△＝足す所が決まっている、✕＝無い、？＝動かして確かめる必要がある。

| 要件 | 今在る物 | 足りない物 | 印 |
|---|---|---|---|
| 1.1 | `OWN_TABLE`・`rows()` | 1 行と、本数を固定したテストの直し（7.1） | △ |
| 1.2・1.5 | `check_arguments`・`check_values` | `matches_type`（`check.rs:73`）は `object` を知らず、調べずに通す。`passthru` の型と値の型は `check_values` の腕で調べるか、`check.rs` に足す | △ |
| 1.3・1.4 | `RequestOrigin::MCP_NOTIFY`・`State::snapshot` | 無し。`EventId` に種類を足すなら `of_event` に腕を足す | ○ |
| 2.1 | `extra`（3.0・SHIORI4） | `EventId::extra_headers` の腕 | △ |
| 2.2 | `extra` が空なら行は出ない | 無し | ○ |
| 2.3 | 翻訳は別の `EventId` | 固定するテスト | ○ |
| 2.4 | 要求の全文を 1 回で符号化し、`note_request` が記録する | 無し。`extra` も同じ全文に入る | ○ |
| 2.5 | 3.0 と SHIORI4 は書ける | `shiori2.rs:116` の `build_request` は `extra` を書かない。応答は `parse_response_with` を通るので 4.1 の読みがそのまま効く | ✕（要求） |
| 2.7 | — | 頭の文字列を引数で渡す形 | ✕ |
| 3.1〜3.5 | `LINE_BREAKERS` | 組の検査。**往復の手前の掃除 `clean_references`（`actor.rs:833`）は Reference しか見ない**。`extra` は CR・LF も素通りする | ✕ |
| 3.6 | `validate_notify` と `raise_event.rs` の文 | 文を分け合う形（今は `raise_event.rs` の中に直に在る） | △ |
| 4.1〜4.5・4.8・4.11 | — | 3 章と 4 章のとおり | ✕ |
| 4.6 | `raise_event.rs` の `SCRIPT_LINE_BREAK` | 分け合う形。`check_script` は LF なので、独自のツールどうしで区切りが違う | △ |
| 4.7 | — | 名前の記録 | ✕ |
| 4.9・4.10 | `ask_kanade`・`later`・`bridge::call` | `dispatch` の `event` の腕（2.3） | △ |
| 5.1〜5.5 | `on_notify_reply` をそのまま通る | 無し | ○ |
| 5.6 | `TalkSender::Tool(名前)` | 名前はトークの付帯情報に入るだけで、**kanade の記録のどれにも出ない**。`areka::log::script` の語は `Ghost:<イベント名>` で、`raise_event` と同じになる（`script_log.rs:55`）。`sstp_notify_sent`・`sstp_notify_talk` に道具の名前の欄を足せば見分けられる | △ |
| 6.1〜6.6 | ⑹ の手順・help は `OWN_TABLE` から組む | 文 | △ |
| 7.1・7.2 | `spawn_fake_shiori`・`HeaderRecorder` などの偽物 | 応答のヘッダを返す偽物 | △ |
| 7.4 | 検体の DLL 3 つ（`areka-shiori-testdll*`）は固定の応答だけ | 答える検体のゴースト。窓とトークの確かめには、辞書を書ける SHIORI（YAYA・里々・pasta のどれか）が要る | ？ |

## 6. ファイルの行数

上限は 1,000 行で、`crates/log-capture-kit/tests/file_length_guard_test.rs` が見張る。

| ファイル | 今 | この spec で触るか |
|---|---|---|
| `kanade/actor.rs` | 988 | 触る。下を見る |
| `kanade/schedule/events.rs` | 1,000 | 触らない |
| `kanade/msg.rs` | 740 | 新しい `KanadeMsg` と `EventId` の種類 |
| `kanade/shiori/real.rs` | 670 | 新しい手と `handle_call` |
| `kanade/schedule/sstp.rs` | 333 | `SstpAsk` の欄と要求の組み立て |
| `kanade/actor_sstp.rs` | 116 | 返事の組み立て |
| `shiori-client/client.rs`・`shiori3.rs` | 491・386 | 読みと新しい手 |

**`actor.rs` の残り 12 行は、設計が main に在る spec がほぼ使う**。`currentghost-property-others`（2 行）・`ondestroy-on-exit`（2 行）・`sakura-time-critical`（1 行）・`makoto-dll-host`（数行）である。この spec は差し引き 0 行以下に収める必要がある。

- **減らし方 1**: `KanadeMsg::SstpSend`・`SstpNotify` の 2 つの腕（207〜232 行の 26 行）の中身を `actor_sstp.rs` へ移す。先例は `actor_other_ghost::input_of`。新しい腕を足しても 988 行を下回る見込み。
- **減らし方 2**: 往復の関数の組（663〜893 行）を新しいファイルへ移す。約 230 行減るが、ほかの spec の設計が指す行がずれる。

R4 なら、`EventId` の 2 つの `match` は今の `Sstp` の腕に `|` でつなげば行が増えない。R2 は往復の関数を触るので行が増える。

## 7. 影響を受けるテストと、ほかの spec

### 7.1 直すことになるテスト

| テスト | 固定していること | すること |
|---|---|---|
| `areka-mcp/src/tools/tools_own_tests.rs` | 13 本・11〜13 本目の名前 | 14 本目を足す |
| `areka-mcp/src/tools/tools_own_socket_tests.rs` | `tools/list` の 13 本（2 か所）・指示文の逐語（`FIVE_SENTENCES`） | 14 本と 6 文にする |
| `kanade/shiori/real_resource_mark_tests.rs` | 手ごとの組み立て | 新しい手の行を足す |
| 値で `ParsedResponse` を組むテスト | 欄の全部 | E1 を採るなら 12 か所に欄を足す |

**直さずに済む見込みのもの**: `help_tests.rs`（表から読む）・`areka-mcp-bridge` の `service_tests.rs`（本数を固定しない）・`check_tests.rs`（SSP の 10 本と `check_script` だけを見る）・`consumer_ledger.rs` のテスト（`\!` の表なので、ツールは関わらない）・`request_origin_tests.rs` の `only_host_complete_carries_extra_headers`（今の種類だけを見る。名前は実物と合わなくなる）。クレートの公開の型を一覧で固定するテストは見つからなかった。

### 7.2 設計が main に在る spec

どれもタスクまで承認済みで、実装はまだである。

| spec | 重なる所 | 合わせ方 |
|---|---|---|
| `shiori-capability-notify` | 見出しの表 `KNOWN_HEADERS` と突き合わせのテスト。`EventId` の全種類・`ParsedResponse` の全欄を挙げるので、種類か欄を足すとコンパイルが止まる | 後に実装する方が、表に「頭だけ一致すればよい行」の仕組みと、要求・応答の 1 行ずつ（載せない）を足す。同 spec の設計は、この仕組みを要る spec に任せると書いている。K9 と矛盾しない |
| `makoto-dll-host`・`sakura-time-critical` | `actor.rs` の行数だけ | 6 章 |
| `sakura-time-critical` | MCP は `\t` の区間でも割り込めると決めている | `query_shiori` も同じ `accepts` を通るので、`raise_event` と揃う |
| `balloon-markers` | `SstpAsk` に欄 `show` を足し、`mcp_send` だけが値を入れる | 新しい組み立ての関数は `None` にする（`raise_event` と同じ） |
| `key-press-event` | `events.rs` の表を別のファイルへ移す | 重ならない |
| `zorder-property`・`check-script-arg-checks` | `areka-tools.md` | 違う節だが、同じ文書を触る。`check-script-arg-checks` は同じウェーブに置かないと決めている。`zorder-property` は本 spec の要件の「同じウェーブに置かない」の一覧に無い |

### 7.3 設計がまだの spec

| spec | 重なる所 |
|---|---|
| `shiori-error-level-keep-value` | `map_get_result` のエラーの条件を狭める。新しい手がエラーかどうかを自分で決めると、判定が 2 か所に分かれて食い違う。**判定は `map_get_result` の結果から取る**ようにすれば、どちらが先でも合う。着地すると、200 で `Value` と `ErrorLevel` が在る応答は `OK:` になり、エージェントは `ErrorLevel` が付いていたことを知れなくなる（8.2 の U5） |
| `script-impact-tiers` | `areka-tools.md` だけ |
| `parallel-visual-script` | `on_reply` の置き換えの決め所。`on_notify_reply` を変えなければ重ならない |
| `sstp-receive` | 頭を替えて同じ仕組みを使う。SSTP の応答は状態の番号も返すので、口に入れる事実（状態・ヘッダ・エラーか）はそのまま使える。`drop_post` は頼み手が `Areka` かどうかで post を見分けるので、`query_shiori` の頼み手を `Mcp` のままにする |

## 8. 要件の確かめ

### 8.1 事実の確かめ

| 主張 | 結果 |
|---|---|
| エラー応答は 204 と同じ扱いに写される | 正しい（`actor.rs:669`〜701） |
| `extra` は SHIORI/2.x の要求に書かれない | 正しい（`shiori2.rs:116` 以降に `extra` が無い）。書くようにしても `OnHostComplete` には影響しない。post の受信窓は SHIORI4 の接続だけが持つ（`shiori_wiring.rs:222`〜230） |
| `extra` の CR・LF は守られていない | 正しい（`actor.rs:833` は Reference だけを見る） |
| `check.rs` は `object` を調べない | 正しい（`check.rs:73`〜79） |
| 2.x の台本は `Sentence` で返る | **一部違う**（下の F1） |

**直した方がよい記述**

- **F1**（用語「返った台本」）: 2.x の相手では、`event` が資源の名前（`username` など）のとき、要求は `GET String` になり、値は `Sentence` でなく `String` から読む（`real.rs:172`・`shiori2.rs:100`〜103）。要件 5.4 の「返った値を台本として再生する」は、このままでも満たせる。
- **F2**（用語「エラー応答」）: 2.x の相手では `ErrorLevel` を読まない（`shiori2.rs:181`）。「`ErrorLevel` の付いたもの」がエラーになるのは 3.0 と SHIORI4 だけである。
- **F3**（要件 4.10）: 「ほかの MCP の呼び出しを止めない」は、同じゴーストの kanade へ聞くツールには当てはまらない。kanade は SHIORI の返事を同期で待つので、その間 `get_status`・`sakurascript`・`raise_event` は待たされる。画面の描画、kanade に聞かないツール、ほかのゴーストは止まらない。`raise_event` も同じである。
- **F4**（要件 3.3）: 綴りまで同じキーが 2 つ在る JSON（`{"A":"1","A":"2"}`）は、`serde_json` が後の値で上書きしてから渡すので、断れない。断れるのは大文字と小文字だけが違うときである。`serde_json` の並びを保つ機能も使っていない（`Cargo.lock` の依存に `indexmap` が無い）ので、要求のヘッダはキーの順に並び、エージェントが書いた順にはならない。
- **F5**（要件 6 の漏れ）: `doc/compat-architecture.md` の 8 章には、SHIORI/2.x の要求と応答の見出しの表が在る。K1 を採るなら、この表にも行を足す。`areka-tools.md` の ⑹ の表にも、2.3 で挙げた `dispatch` の `event` の腕を足す。

### 8.2 決まっていない点

- **U1**: SHIORI4 の SHIORI が負の状態（中の panic など）を返したときの答え。`shiori4.rs:29` が `ShioriError::Abi` にし、`raise_event` は「台本なし」と答える。要件 4.4 は 400・500・`ErrorLevel` だけ、4.11 は番号が読めないときだけを書く。
- **U2**: 400 と 500 のほかの 4xx・5xx（404・503 など）。areka は今これらをエラーとせず、`Value` が在れば再生する。要件どおりなら `OK:status=503 …` と答える。
- **U3**: 10 秒を過ぎた後のこと。`NG:areka did not respond within 10 seconds` と答えた後も、頼みは取り消されない。ゴーストは後からイベントを受け取り、台本が返れば喋る。`raise_event` も同じだが、エージェントが同じ問いを送り直すと 2 回届く。案内に書くかを決める。
- **U4**: 台本が返った後、翻訳の往復で通信が切れたとき。返事は 1 回の処理が全部済んでから送るので、ゴーストのデータが届いていても `NG:` だけになる（`actor_sstp.rs` の `answer` の `stopped`）。`raise_event` と揃えるなら今のままでよい。
- **U5**: `shiori-error-level-keep-value` の着地の後に、`ErrorLevel` をエージェントへ知らせるか。

### 8.3 忙しい・切替中・居ない・遅いときの動き

`query_shiori` が `ask_kanade`・`accepts`・`later` を通り、`dispatch` の `event` の腕にも入れば、どの場合も `raise_event` と同じになる。

| 場合 | 決める所 | 答え |
|---|---|---|
| 再生中・選択肢の最中 | `accepts` は見ない | 受け付け、台本が返れば置き換える |
| 起動の挨拶・終了・切替の途中 | `schedule/sstp.rs:105` `accepts` | `NG:the ghost cannot accept a script now` |
| 交代モードで隠れ、台本が順番待ち | `dispatch` の `withhold_event` | 同上。**腕の足し忘れに注意** |
| 宛先が居ない | `resolve_displayed` | `NG:Cannot find active ghost …`・`NG:Specified ghost is not active` |
| 通信が切れた | kanade が止まる | 宛先が居ないときと同じ文 |
| 10 秒を過ぎた | `bridge::call` | `NG:areka did not respond within 10 seconds`。待つ側の居ない組は `poll_later` が捨てる |

## 9. 実装の進め方の案

| 案 | 中身 | 良い点 | 困る点 |
|---|---|---|---|
| A. 今の型を広げる | E1＋B1＋R1（か R2）。`raise_event` と同じ知らせに欄を足す | 事実が型で最後まで運ばれ、口が要らない | 直すテストが多い。要件 7.3 に反する。承認済みの spec と重なる行が増える |
| B. 別の道を作る | 問い合わせ専用の知らせ・往復・返事を新しく作る | 今の道に触らない | 受け付け・中断・翻訳の規則が 2 か所に分かれ、要件 5 の「同じ規則」を守り続けにくい |
| C. 今の道に、口だけ足す | E1＋B2＋R4。入口と返事は新しい型、間は `on_notify`・`on_notify_reply` をそのまま通る | 再生の規則が 1 か所のまま。直すテストが少なく、`actor.rs` の往復も変えない | `EventId` が口を抱える |

**推し: C**。要件 5（規則を揃える）と 7.3（テストを書き換えない）を両方守れるのは C だけである。決めるのは設計の段。

- **規模: M**（3〜7 日）。手本はどの段にも在るが、5 つの段とテストに渡る。brief の 9〜13 タスクと合う。
- **リスク: 中**。行数の余りと、`shiori-capability-notify` との着地の順で手直しが出る。線の形は純粋な関数のテストで固められる。

## 10. 決めること

### 利用者（エージェント・ゴーストの作者）から見える動きが変わるもの

1. SHIORI4 の負の状態の答え（U1）。候補: `NG:status=-1 …` と番号を出す／4.11 と同じ文にする／`raise_event` と同じ「台本なし」にする。
2. 400・500 のほかの 4xx・5xx を `OK:` とするか（U2）。候補: 今の areka の扱いのまま／`query_shiori` だけ `NG:` にする。後者は「再生したのに `NG:`」が起こりうる。
3. 10 秒の後も頼みが生きていることを、ツールの説明に書くか（U3）。
4. エラー応答の `ErrorLevel`・`ErrorDescription` を答えに入れるか（U5）。今の要件は入れない。
5. SHIORI/2.x の相手にも組を付けるか（K1）。コードの上では数行で、危ない所は見つからなかった。
6. 綴りまで同じキーの重なりは断れないことを、要件と文書でどう書くか（F4）。
7. `passthru` の型違いの文。`check_arguments` の形に合わせるなら `argument passthru must be object`。値が文字列でないときの文も決める。

### 中の作りだけのもの

8. 応答の読み方（E1〜E3）と、`X-SSTP-PassThru-*` の名前を拾う場所。
9. `ShioriBackend` の新しい手の形と、既定が返す状態（200・204 とみなす）。
10. kanade の中の運び方（R1〜R4）。R4 なら、口の置き場と、`EventId` の等しさの決め方。
11. エラーかどうかの判定を `map_get_result` 1 か所に保つ方法（`shiori-error-level-keep-value` と食い違わせない）。
12. `actor.rs` の減らし方（6 章）。
13. 組の検査の置き場。MCP の側で断るほかに、往復の手前でも `extra` の CR・LF・NUL を断る守りを置くか。Reference には入口と往復の手前の 2 段の守りが在る。
14. `passthru` の型の検査を、`check.rs`（`object` を足す）と `check_values`（ツールの腕）のどちらに置くか。
15. 記録で道具を見分ける欄の置き場（`sstp_notify_sent`・`sstp_notify_talk`）。`areka::log::script` の語は、文書とテストが固定しているので変えない。

## 11. 設計の段へ持ち越す調べもの

- **Research Needed**: 実機の確かめに使う検体。`X-MCP-PassThru-*` を読んで返す辞書を、どの SHIORI で書くか。里々は、台本が空の 204 にヘッダが残るかが分からない。
- **Research Needed**: YAYA の検体 `konnoyayame` は `vendors/sample_ghost/konnoyayame.nar` に在る（前の版の「この環境に無い」は誤り）。展開して `shiori3.dic` を読み、要件の行の番号（453〜471・1180〜1187 行）が合うことを確かめた。
- **Research Needed**: `shiori-capability-notify` と本 spec のどちらを先に実装するか。後の方が、頭だけで比べる行の仕組みを作る。
- **Windows で確かめること**: 7.1 の「直さずに済む見込み」と、確保を数えるテスト（`alloc_talk_*`）が E1 で変わらないこと。

## 12. 設計の段の調べと決め（2026-12-23）

### 12.1 したこと

- 種類: 今ある仕組みへの追加（軽い調べ）。コードを読み直し、`actor.rs` の写しに変更を入れて `rustfmt` で行数だけを測った。ビルドとテストは走らせていない。
- 使ったスキルと使い方: `japanese-writing`（文書の文体）・`pasta-lua-coding`（検体の台本のモジュール名・起動の順）。
- 読んだ外の資料（MCP `ukadoc`・同日）: `pasta:lua/shiori-events:res`・`:reg`・`pasta:internals/shiori:処理とデータの流れ`・`yaya:system/yaya-shiori3-dic`。

### 12.2 前の章の直し

- **4.3 の推し（R4）は採らない**。前の章が挙げていない案が 1 つ在った。`ShioriProbe` は、SHIORI の回り役が返事より先に書き、kanade の殻が返事の後に読む置き場として、もう使われている（手伝いの死の旗）。本番のつなぎも済んでいる（`crates/areka-ghost/src/runtime.rs` 747・783 行）。ここに事実の置き場を足せば、`EventId` は純粋な値のままで、`ShioriOutcome` と `ShioriMsg` も変わらない。これを R8 とする。
- R8 も含めて、要件 7.3 を守れる案は 3 つある（R4・R5・R8）。R5（`ShioriOutcome` に種類を足す）は `raise_event` のテストには当たらないが、本番の 4 つの `match` と `real_tests.rs` に、来ないはずの腕が要る。
- 6 章の「減らし方 1」（2 つの腕を移す）は採らない。腕の分け方を保って移すと、行はほとんど減らない。代わりに、`round_trip_folding` の中のエラー応答の写しを、印の型 `Folded` が在る `actor_sstp.rs` へ移す。新しい腕を足した後で 988 → 972 行になる（写しで測った）。
- 7.1 の「`ParsedResponse` を値で組む 12 か所」は正しい（`client_tests.rs` 10・`shiori3_tests.rs` 1・`shiori4_tests.rs` 1）。
- `handle_call` を直に呼ぶテストは無いので、引数を足せる。
- `areka` のクレートは `serde_json` に依存していない。JSON の行は `areka-mcp` の側で組む（先例は `check_script::render`）。

### 12.3 まとめ方（設計の 3 つの見方）

- **一般化**: 「頭・組・分け方」を 1 つの型 `PassThru` に持たせた。`X-SSTP-PassThru-*` は頭を替えるだけで通る。実装は MCP の経路だけにし、SSTP の頭はテストで確かめる。
- **作るか使うか**: 新しい依存は要らない。受け付け・再生・翻訳・待ち・宛先の解き方は、今の `raise_event` の部品を使う。
- **簡単にする**: 負の状態・ふつうのエラー・成功を、`Answered { status, headers, is_error }` の 1 つにまとめた。答えの文も同じ式で出る。`passthru` の型の検査は `check.rs` の一般の規則に足し、ツールごとの検査を作らない。

### 12.4 検体の選び方

> **2026-12-23 に改めた**: pasta の 1 つだけでなく、pasta・YAYA・里々・華和梨の 4 つで確かめる。どれも検体が `vendors/sample_ghost/` に在ると分かったためである。置き方と見込みは design.md の「実機の確かめ」が正本で、下の表は最初に選んだときの記録である。

| 候補 | 要求の見出しを読む | 204 に見出しを足す | 判断 |
|---|---|---|---|
| pasta（emo2） | 文書に在る（`act.req.dic`） | 文書に在る（`RES.no_content(dic)`） | **採る**。書庫 `vendors/sample_ghost/emo2.nar` がリポジトリに在り、作者は開発者。`scripts/main.lua` を持たないので足しても上書きにならない（書庫を開いて確かめた） |
| YAYA（紺野ややめ） | システム辞書にだけ在る | 文書は任意の見出しを足せると書くが、204 のときは書いていない | 予備 |
| 里々 | 文書に在る | 不明 | 採らない |
| 華和梨 | 文書に在る | 不明 | 採らない |

### 12.5 残る危なさ

- 置き場のつなぎ忘れはコンパイルで分からない。`areka-ghost` のつなぎのテストで見つける。
- Windows で確かめていない事は、設計の「測る値と仮の答え」に書いた。

## 13. 検体の起動と、見出しの読み取りの実測（2026-12-27）

コードを書く前に、今の areka で確かめた。design.md の「測る値と仮の答え」の 1〜3 の結果である。

### 13.1 pasta（emo2）

**結果**: 1 も 2 も仮の答えのとおりだった。検体の台本も、使う検体も変えない。

| 測る値 | 結果 |
|---|---|
| 1. `scripts\main.lua` を足して起動するか | 起動する。`OnFirstBoot` の挨拶が再生され、`\-` で終了コード 0 で終わった |
| 1. ログの誤り | areka・pasta とも ERROR は 0 件。WARN は下の 3 件で、台本の読み込みの失敗は無い |
| 2. 見出しが綴りのまま読めるか | 読める。`act.req.dic["SecurityOrigin"]` は `null`（文字列）、`act.req.dic["SenderType"]` は `external,sstp` だった。小文字の `securityorigin` で引くと `nil` になるので、大文字と小文字は区別される |

- **測り方**: `emo2.nar` を `target\` の下へ展開した写しに、`doc/ssp-mcp/query-shiori-probe/main.lua` を `scripts\main.lua` として置いた。debug 版の areka を `PASTA_DEBUG` を消して起こし、その areka の MCP（待受の持ち主のプロセス番号を確かめた）へ `raise_event` を送った。
- **読む側に使った台本**: 写しの `main.lua` の末尾にだけ、`act.req.dic` の全部の名前と値を台本にして返すイベント `OnMcpProbeRead` を足した。リポジトリの台本には入れていない。返った台本は次のとおり（後ろの 3 つは、名前を指定して引いた値）。

```text
\0Charset=UTF-8 / ID=OnMcpProbeRead / SecurityLevel=local / SecurityOrigin=null / Sender=MCP / SenderType=external,sstp / Status=balloon(0=0/1=0) / SecurityOrigin->null / SenderType->external,sstp / securityorigin->nil\e
```

- **WARN の 3 件**: `emo2-kakukaku` の折り返し位置が描画範囲の外に在る（バルーンの定義による）、`OnMcpProbeError` がわざと返した 500、pasta の保存ファイルがまだ無い（写しが新しいため）。

リポジトリの台本の 3 つのイベントも、`raise_event` で送って答えを見た。

| イベント | `raise_event` の答え |
|---|---|
| `OnMcpProbeData` | `OK:the ghost returned no script.` |
| `OnMcpProbeTalk` | `OK:the ghost returned a script and it is being played.` と `Script: \0データも返すよ。\e` |
| `OnMcpProbeError` | `OK:the ghost returned no script.`（ログに 500 の WARN が 1 件） |

**まだ確かめていないこと**: 今の `raise_event` の要求には、名前にハイフンを含む見出しが無い。`X-MCP-PassThru-*` を読めることと、応答の見出しが areka まで届くことは、実装の後の実機の確かめで見る。

### YAYA・里々・華和梨に共通の測り方と結果の表

「測る値と仮の答え」の 3 の結果を、13.2 から 13.4 に SHIORI ごとに書く。3 つとも、自作の辞書を足した写しが起動し、`Sender` を読めた。返す側は、DLL の答えまでを確かめた。

- **置き方**: 書庫を `target\` の下へ展開した写しに、`doc/ssp-mcp/query-shiori-probe/` の辞書を置いた。読む側を試すイベント `OnMcpProbeRead` は写しにだけ足し、リポジトリの辞書には入れていない。
- **areka での確かめ**: debug 版の areka を写しごとに起こし、MCP の `raise_event` でイベントを送った。どの写しも起動のトークを再生し、終了コード 0 で終わった。辞書の読み込みの失敗を示すログは無い。
- **DLL だけの確かめ**: 今の areka は `X-MCP-PassThru-*` を送れない。そこで、32 ビットの PowerShell から検体の DLL を読み込み、`X-MCP-PassThru-Command: status` を加えた要求を直に渡して、応答の全文を見た。窓は出さない。areka がこの応答のヘッダを受け取って返す所は、実装の後の実機の確かめで見る。

DLL が返した応答は次のとおり。「見出し」は `X-MCP-PassThru-Result` と `X-SSTP-PassThru-Hidden` の 2 つを指す。

| イベント | YAYA | 里々 | 華和梨 7.4 |
|---|---|---|---|
| `OnMcpProbeData` | 204・見出し 2 つ | 204・見出し 2 つ | 204・見出し 2 つ（13.4 の回り道） |
| `OnMcpProbeTalk` | 200・台本・見出し 2 つ | 200・台本・見出し 2 つ | 200・台本・見出し 2 つ（同じ回り道） |
| `OnMcpProbeError` | 400・見出し 2 つ | 省いた（204・見出し 0） | 省いた（204・見出し 0） |
| `Result` の値 | `受け取った値=status` | `受け取った値=status` | `受け取った値=(なし)`（要求の見出しを読めない） |

areka の `raise_event` の答えは、3 つとも `OnMcpProbeData` と `OnMcpProbeError` が `OK:the ghost returned no script.`、`OnMcpProbeTalk` が `OK:the ghost returned a script and it is being played.` だった。

### 13.2 YAYA（claudia）

**結果**: 起動する。要求の見出しは全部読める。204 にも見出しが残る。仮の答えのとおりだった。

- **辞書**: `mcp-probe.dic`（UTF-8）を `dic\normal\mcp-probe.dic` に置く。
- **読む側**: `var.req.key` に名前、`var.req.rawvalue` に値が、同じ順で入る。`ASEARCH` で名前の位置を引く。areka で返った台本は次のとおり（最後は、今の areka が送らない見出しの位置を引いた値で、`-1` は「無い」）。

```text
\0Charset=Shift_JIS / SecurityLevel=local / SecurityOrigin=null / Sender=MCP / SenderType=external,sstp / Status=balloon(0=0/1=0) / ID=OnMcpProbeRead / X-MCP-PassThru-Command:-1\e
```

- **返す側**: `SHIORI3FW.PushAdditionalReturn` で足す。
- **エラー応答**: イベントの関数から状態の番号は選べない。検体の `shiori3.dic` は、GET と NOTIFY のほかの要求に 400 を返し、そのときも足した見出しを付ける。そこで、イベントの名前を読み替える関数（`OnGhostEventTranslate` で始まる名前）の中で `REQ.COMMAND` を変えて 400 を作った。areka のログにも、400 を受けた WARN が 1 件出た。**番号は 500 でなく 400 なので、実装の後の実機の確かめでは `NG:status=400` を期待する。**

### 13.3 里々（R_POST_and_KOMAINU）

**結果**: 起動する。要求の見出しを読める。204 にも見出しが残る。仮の答えのとおりだった。

- **辞書**: `dic-mcp-probe.txt`（UTF-8）を同じ名前で置く。名前が `dic` で始まるので、設定を足さなくても読まれる。
- **読む側**: `（Sender）` のように、見出しの名前をかっこで囲む。areka で返った台本は次のとおり。

```text
\0\s[0]\1\s[10]\1\n\0Sender=MCP / SenderType=external,sstp / SecurityOrigin=null / SecurityLevel=local / Command=（X-MCP-PassThru-Command） / req=（request.Sender）\e
```

- **見出しが無いとき**: 上の `Command=` のように、かっこの付いた名前がそのまま残る。組を付けずに `OnMcpProbeData` を呼ぶと、`Result` は `受け取った値=（X-MCP-PassThru-Command）` になる。
- **返す側**: `＄返信ヘッダ「名前」` に、タブで区切って値を書く。
- **エラー応答**: 辞書から状態の番号を選ぶ書き方が文書（`satori:shiori/protocol`）に無いので、`OnMcpProbeError` を省いた。

### 13.4 華和梨 7.4（dot_sakura）

**結果**: 起動し、areka は SHIORI/2.x で話した（`GET Version` の答えが `SHIORI/2.6 200 OK`）。読めたのは `Sender` だけで、任意の要求の見出しは読めない。任意の見出しを返す正規の手段も無いが、回り道で返せる。

- **辞書**: `mcp-probe.txt`（Shift_JIS）を同じ名前で置き、写しの `kawari.ini` に `dict : mcp-probe.txt` を 1 行足す。
- **読む側**: `${system.Sender}` は `MCP` になった。同じ形で試した `${system.SecurityLevel}`・`${system.Status}`・`${system.X-MCP-PassThru-Command}` と、Phase 8 の書き方の `${System.Request.Sender}` は空になった。読み込んだ DLL の中の文字列にも、`System.Request` は無い。areka で返った台本は次のとおり。

```text
\0Sender=MCP / SecurityLevel= / Status= / Phase8= / Command=\e
```

- **返す側**: 7.4 は、`system.BalloonOffset` の値を応答の `BalloonOffset` に書く。この値に改行（`$(chr 13)$(chr 10)`）を入れ、続きに見出しを 2 行書いた。204 でも 200 でも残る。応答には `BalloonOffset: 0,0` も付く。
- **`Result` の値**: 要求の見出しを読めないので、辞書に `受け取った値=(なし)` と書いてある。この検体で確かめられるのは、SHIORI/2.x の応答から見出しを受け取る所と、areka が組を付けて送っても答えが返る所である。
- **エラー応答**: 作る手段が見つからないので、`OnMcpProbeError` を省いた。
- **WARN**: 台本を返すたびに、`OnTranslate` へ 400 が返る。areka は元の台本で再生を続ける。辞書を足したこととは関係なく、起動のトークでも出る。

### 13.5 4 つの SHIORI に `query_shiori` で問い合わせた結果

**結果**: 4 つとも、ゴーストが足した `X-MCP-PassThru-Result` が答えに入った。要件 7.4 の 2 つは pasta で満たした。areka の側の誤りは見つからず、本番のコードは直していない。

- **測り方**: 13.1 から 13.4 と同じ写しを作り直し、リポジトリの辞書だけを足した。debug 版の areka を検体ごとに起こし、起動のトークが終わってから `query_shiori` を送った。どの areka も `\-` で終了コード 0 で終わった。
- **組**: 特に書かない限り、`passthru: {"Command":"status"}` を付けた。

| SHIORI | `OnMcpProbeData` | `OnMcpProbeTalk` | `OnMcpProbeError` | `Result` の値 |
|---|---|---|---|---|
| pasta | `OK:status=204 headers=1` | `OK:status=200 headers=1`・台本を再生 | `NG:status=500 headers=1` | `受け取った値=status` |
| YAYA | `OK:status=204 headers=1` | `OK:status=200 headers=1`・台本を再生 | `NG:status=400 headers=1` | `受け取った値=status` |
| 里々 | `OK:status=204 headers=1` | `OK:status=200 headers=1`・台本を再生 | 省いた（`OK:status=204 headers=0`） | `受け取った値=status` |
| 華和梨 7.4 | `OK:status=204 headers=1` | `OK:status=200 headers=1`・台本を再生 | 省いた（`OK:status=204 headers=0`） | `受け取った値=(なし)` |

- **組を付けない `OnMcpProbeData`**: `Result` は、pasta・YAYA・華和梨が `受け取った値=(なし)`、里々が `受け取った値=（X-MCP-PassThru-Command）` だった。pasta・YAYA・里々の値は組の有無で変わるので、組の値を読んで返している。
- **YAYA の 400**: 応答に `Charset` の行が無いが、日本語の値は壊れずに届いた。
- **里々の 204**: 台本の無い応答にも見出しが残り、areka まで届いた。
- **華和梨の SHIORI/2.x**: 組を付けた `GET Sentence` に答えが返り、応答の見出しも届いた（要件 2.5）。要求の見出しを読めないのは 13.4 のとおり SHIORI の側の限りである。

**再生中のトークが切れないこと**: 約 8 秒のトークを `sakurascript` で始め、約 1.5 秒後に問い合わせた。トークの最後には `\![raise,OnMcpProbeTailA]` を書いてあり、このイベントが SHIORI へ送られれば、最後まで再生されたと分かる。

| 途中で送ったもの | 結果（4 つとも同じ） |
|---|---|
| `OnMcpProbeData` と `OnMcpProbeError` | 直後の `get_status` は `talking` のまま。トークの開始から約 8.2 秒後に `OnMcpProbeTailA` が送られた |
| `OnMcpProbeTalk`（比べるため。最後のイベントは `OnMcpProbeTailB`） | `OnMcpProbeTailB` は送られず、返った台本が始まった。再生中のトークは中断された |

**`X-SSTP-PassThru-Hidden`**: どの答えにも出なかった。DEBUG の `pass_thru_other_route` は、見出しを返した問い合わせ 1 回につき 1 件で、名前だけが載った。pasta と YAYA は 7 件、里々と華和梨は 5 件（`OnMcpProbeError` の 2 回は見出しが無いので 0 件）である。この記録の target は `shiori-actor` なので、見るには `RUST_LOG` に `shiori-actor=debug` が要る。

**WARN と ERROR**: ERROR は 4 つとも 0 件。WARN の原因は次のとおりで、`query_shiori` の動きを誤らせたものは無い。

| 検体 | WARN | 件数 | 原因 |
|---|---|---|---|
| pasta・YAYA | `shiori_error_response`（500・400） | 各 2 | 検体の辞書。`OnMcpProbeError` がわざと返した |
| 華和梨 | `OnTranslate` へ 400 | 6 | SHIORI の側。DLL に `TRANSLATE Sentence SHIORI/2.6` だけを直に渡しても 400 が返る。areka は元の台本で再生を続ける |
| 華和梨 | 知らないタグ `\t` を捨てる | 2 | areka の側。`\t` に未対応（`sakura-time-critical` が作る）。起動のトークで出た |
| YAYA・里々・華和梨 | `helper_stderr` | 各 1 | 誤りではない。補助のプロセスが起動時に標準エラーへ書く 1 行を、areka が WARN で残す |
| YAYA | Shift_JIS として不正なバイト | 5 | 検体のバルーン。`charset` の行が無い UTF-8 の定義ファイルを、既定の Shift_JIS で読んだ。SHIORI の応答ではない |
| 里々・華和梨 | バルーンの面が本体側の絵になった | 各 2 | 検体のバルーン。`\1` 側の絵が無い面がある |
| 里々・華和梨 | `cursor.blendmethod` を `none` として扱う | 各 2 | areka の側。`mergepennot` に未対応 |
| pasta | 折り返し位置が描画範囲の外 | 1 | 検体のバルーンの定義 |

**確かめていないこと**: 蒼空と湊は検体が無いので確かめていない。任意の見出しを返す手段も文書に見つからない。

## 台帳の担当の決め（2026-12-27）

- 決め: `X-SSTP-PassThru-*` の 2 行の `owner` は空のままにする。
- 理由: 2 行は本 spec の後も `absent` のままで、対応済みにするのは `sstp-receive` である。本 spec を `owner` にすると、完了した spec が未対応の行の担当に残る。
- 採らなかった案: 今 `sstp-receive` を `owner` にする。要件も無い spec の件数を `roadmap-draft.md` に登記することになり、同じファイルを直す `balloon-break-position` とも重なる。

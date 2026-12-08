# ギャップ分析: sakura-raise-directive

- 分析日: 2026-12-07
- 基準: ワークツリー `claude/kiro-start-sakura-raise-directive-840a84`（HEAD `0693ec41e`・main `8dfc7a88b` の上）
- 入力: `requirements.md`（未承認の下書き・仮置き Q1〜Q8 つき）・`brief.md`（末尾の「2026-12-07 棚卸51の再測定」）・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C36 の行と約束 ⑴〜⑺・`logging.md`）
- やり方: コードを 1 行ずつ追って、要件と brief が言うコードの事実を確かめた。SSP の MCP での測りはしていない（「調べが要る点」に回した）。

---

## 1. 分析の要約

- **骨組みは全部ある。** 台本の受け口（`PropGetCueSink`）→ kanade の伝言（`KanadeMsg::PropertyEvent`）→ 運行表の腕（`change::on_property_event`）→ 任意の名前の GET（`EventId::Property`・`validate_notify` の検査）→ ふつうの定常の返事の腕で置き換え、という `\![get,property]` の道が、そのまま `\![raise]` の手本になる。足りないのは「`\![raise]` を拾う受け口」「台本の安全度を運んで札（`SenderType: internal,raise`・`SecurityLevel`）にする出どころの種類」「台帳の 1 行」の 3 つ。
- **台本の出どころは受け口まで届く。** dispatcher はトークの起動ごとに `BootCueSink::begin_talk(talk_id, origin, meta)` を呼ぶ（翻訳で下がった後の値）。ただし手本の `PropGetCueSink` は `Clone` の一括の実装に乗っていて `begin_talk` を受けない。`\![raise]` の受け口は `NoUserBreakCueSink` と同じく `BootCueSink` を自分で実装する形になる。
- **置き換えられた台本のまだ着いていない `\![raise]` は、今の作りで送られない**（dispatcher が新しいトークを起こす前に古いトークの糸を閉じて合流する）。要るのはテストだけ。一方で、**着いた後・kanade が処理する前に別の入力で置き換えられた**ときの扱いと、**空の値（200・`Value` が空）の返事**の扱いは、今の作りのままだと要件 2.2 と食い違う。要件討議の議題に回す。
- **候補の形は 3 つ**: A＝`PropGetCueSink` と `PropertyEvent` を広げる、B＝プロパティの道と並べて新しい受け口・伝言・出どころの種類を足す、C＝受け口は新しく、kanade 側は「台本から起こす任意の名前のイベント」として `PropertyEvent` を一般化する。どれもウェーブ C36 の約束（`windows` を使うファイル・`Cargo.toml`・`Cargo.lock` に触らない、`areka-runtime` に新しいファイルを足さない）に収まる。
- **規模は M・リスクは低〜中。** 触るファイルは roadmap の ④ の一覧より多い（kanade の `actor.rs`・`schedule/{types,mod,change}.rs`、本体の `mcp/check_script_judge_tests.rs`、`consumer_ledger_test_support.rs`）。どれも `windows` を使わず、ほかの C36 の spec の持ち場でもない。

---

## 2. 今の資産（コードを追って確かめたもの）

| 資産 | 場所（行数） | 何をしているか | `windows` の使用 |
|---|---|---|---|
| `\![get,property]` の受け口 `PropGetCueSink` | `crates/areka-ghost/src/prop_get_sink.rs`（157） | 名前 `get`・第 1 引数 `property` で自己選別。イベント名が無い・空・空白だけは `warn!` で送らない。`validate_notify` で CR・LF・NUL を検査し、`KanadeMsg::PropertyEvent { id, references }` を送る（待たない）。`#[derive(Clone)]`＝`BootCueSink` の一括の実装に乗り、`begin_talk` は既定の空 | 無し |
| 受け口の登録 | `crates/areka-ghost/src/runtime.rs`（871）の 773〜786 行 | `spawn_kanade_translating` の直後・`spawn_dispatcher` の直前に `PropSetCueSink`・`PropGetCueSink`・`ScriptPropSetCueSink` を `options.sinks` へ積む。`kanade_tx` はここでだけ手に入る | 無し |
| 受け口の契約 `BootCueSink` | `crates/areka-ghost/src/sink.rs` | `clone_box` と `begin_talk(talk_id, ScriptOrigin, &TalkMeta)`。dispatcher の `on_start`（`dispatcher.rs` 281〜308 行）が古いトークを `Close`＋`join` してから新しいトークの複製を作り、`begin_talk` に `start.origin` を渡す | 無し |
| `begin_talk` を受ける前例 | `crates/areka-runtime/src/user_break_cue.rs`（`NoUserBreakCueSink`・`Clone` を持たず `BootCueSink` を自分で実装・既定の出どころは `ScriptOrigin::GHOST`）、`scope_cue.rs` | 出どころをトークごとに控える形 | `user_break_cue.rs` は wintf の `TickWaker` を使う（UI 向け）。触らない |
| `\![call,ghost]` の受け口 `CallCueSink` | `crates/areka-runtime/src/call_cue.rs`（112）・登録は `crates/areka-session/src/runtime_boot.rs` 100 行 | 名前を UI（窓の側）へ送り `TickWaker` で起こす。**kanade へは届かない**（登録の時点で `kanade_tx` が無い） | `call_cue.rs` は `windows` 無し・`wintf` を使う |
| kanade の伝言 | `crates/areka-kanade/src/msg.rs`（653） | `KanadeMsg::PropertyEvent { id, references }`・`SstpNotify`（MCP の `raise_event`）・`RaiseEvent`（UI からの汎用の通知・許可表のみ・GET/NOTIFY を選べる）。`EventId` は `Static`・`Choice`・`Sstp(String, RequestOrigin)`・`Translate(RequestOrigin)`・`Property(String)`・`HostComplete`・`NumberedResource` | 無し |
| 運行表の判断 | `crates/areka-kanade/src/schedule/change.rs`（449）の `on_property_event` と `drop_reason` | 定常でない・終了の保留・切替の保留なら `warn!` で捨てる（積まない）。`validate_notify` をもう一度通して GET を 1 つ返す。起動の挨拶の再生中は**捨てない**（`drop_reason` は挨拶を見ない） | 無し |
| 外から頼まれたイベントの判断 | `crates/areka-kanade/src/schedule/sstp.rs`（332）の `accepts`・`on_notify`・`on_notify_reply` | MCP の `raise_event` の道。`accepts` は起動の挨拶（`BOOT_GREETING_ORIGIN`）の再生中も断る。返事の腕は `has_script` で空の値を「台本なし」とみなす（ふつうの定常の腕とは違う） | 無し |
| GET の組み立て | `crates/areka-kanade/src/schedule/events.rs`（**986**・上限 1,000 の手前）の `sstp_notify`・`property_event`・`ALLOWED_EVENT_IDS`（127 行）。分けた前例 `schedule/events_close_all.rs`（31） | 出どころの種類ごとに `EventId` を作る唯一点を置く | 無し |
| 出どころの札 | `crates/areka-kanade/src/request_origin.rs`（124）の `RequestOrigin::of_event`（網羅の `match`・既定の腕なし）・`base_of`・`wire` | `EventId` ごとに `Sender`・`SenderType`・`SecurityLevel` を決める。返事のトークの出どころは `base_of(id).lowered_by(応答のレベル)`（`schedule/translate.rs` 119 行・`talk_origin::stamp`） | 無し |
| 出どころの語彙 | `crates/areka-talk/src/origin.rs`（194） | `SenderWord::Raise`（`"raise"`）は定義と語のテストだけで、使う所は無い。`ScriptOrigin` の定数は `GHOST`・`MCP_SEND`・`HOST_POST`・`MCP_NOTIFY`・`PROPERTY`。`is_external_treated` は「レベルが `External`」か「Owned でない SSTP」 | 無し |
| 送出の檻と記録 | `crates/areka-kanade/src/actor.rs`（871）の 494〜505 行（返事の名札）・700〜714 行（`EventId` ごとの送出の許可・網羅の `match`）・647〜659 行（`shiori_request` の `trace!` に `sender_type`・`security_level`） | 新しい `EventId` を足すと 2 か所の `match` が直しを求める | 無し |
| SHIORI のエラー応答の写し | `actor.rs` の `round_trip_request`（576〜615 行） | 400・500 などは GET なら `NoContent`、NOTIFY なら `Notified` に写して会話を続ける。輸送の失敗（接続・期限切れ・通信・内部）は `Failed` のまま定常でも Fault＝ゴーストが降りる | 無し |
| 版ごとの札の書き方 | `crates/areka-shiori-client/src/shiori2.rs`（114 行の注記）・`shiori4.rs`（`shiori3::push_header_lines` を使う） | 2.x はどの要求にも `SenderType` を書かない。v4 は 3.0 と同じ見出しを書く。2.x へ NOTIFY を送れないのは名前が `basewareversion` のときだけ（`route` が `None`・`shiori2_event_not_sent` の `debug!`・kanade には `Notified` で返る） | 無し |
| 引数の解き方 | `crates/areka-parsers/src/sakura/lexer.rs` の `scan_bracket_args`（366〜435 行） | `,` で分ける。先頭の `"` で囲んだ中の `,` は保護、`""` は `"`、途中の `"` はただの字。空の引数を残す（`\![raise,OnX,,b]`→`["OnX","","b"]`・`\![raise,OnX,]`→`["OnX",""]`） | 無し |
| 消費者台帳 | `crates/areka-runtime/src/consumer_ledger.rs`（411）の `CANONICAL_ROWS`・`CommandConsumer`、見本 `consumer_ledger_test_support.rs`（165）、本体の合わせの檻 `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs`（272・`runtime_sink_of` の網羅の `match`） | `check_script` と strict の判定が「担当がいるか」をこの表で引く。`("get", Some("property"), PropertyRead)` は「runtime の外の担当」の前例 | `consumer_ledger.rs` の `windows` の字は `windowstate` の文字列だけ（クレートは使わない） |
| 出どころで止める表 | `crates/areka-runtime/src/script_restriction.rs` の `RESTRICTIONS`（5 行） | ukadoc を全件たどった 5 行に `\![raise]` は無い（外からの台本で断る記述が無い、の裏づけ） | 触らない |

---

## 3. 要件と資産の対応

印: **在る**＝今の資産でそのまま満たす／**足す**＝足りない（Missing）／**未決**＝決めが要る（Unknown）／**制約**＝守る縛り（Constraint）

| 要件 | 対応する資産 | 印 | 注 |
|---|---|---|---|
| 1.1 着いたら GET を 1 回・第 3 引数以降を Reference0 から | `PropGetCueSink` の形・`as_command_carrier` の (名前, 引数列) | **足す** | 受け口と kanade の道。引数列の先頭がイベント名、残りが Reference |
| 1.2・1.3 書かれた綴りのまま・許可表に依らない・特別な名前なし | `EventId::Property` と同じ「`validate_notify` だけで通す」送出の檻（`actor.rs` 700〜714 行） | **足す**（形は在る） | `ALLOWED_EVENT_IDS` は触らない |
| 1.4 引数の逃がし | `scan_bracket_args` | **在る** | 先頭の `"` だけがクォート |
| 1.5 空の引数を数える（Q8） | `scan_bracket_args` が空の引数を残す | **在る** | 仮置きの書き方は今の字句の決まりと同じ。仕事は 0（テストだけ） |
| 1.6 着く前に送らない・`\x` の後 | cue は再生の時刻に配られる・`\x` の待ちの後ろの cue は解けてから | **在る** | テストで固める |
| 1.7 着いた順 | 受け口は 1 本の糸から順に `send` する・kanade の受け箱は 1 本 | **在る** | |
| 1.8 着いた後に台本が終わった・打ち切られた（Q6） | 受け口は着いた時点で送る。トークの完了の知らせは dispatcher 経由なので、`\![raise]` の伝言が先に kanade に並ぶ | **在る**（ただし議題 4） | 「別のトークに置き換えられた」場合は 4 章の議題 |
| 2.1 返事はふつうと同じ（置き換え） | 定常の返事の腕・`value_replaces_active_talk` | **在る** | 返事の名札（`actor.rs` 494〜505 行）を新しい種類に足す |
| 2.2 返事なし（204・**空の値**）なら何もしない | 204 は**在る**。**空の値は今の定常の腕だと `""` を再生して今のトークを置き換える**（`schedule/mod.rs` の `has_script` の注記） | **未決** | 議題 3。MCP の `raise_event` の腕（`sstp::on_notify_reply`）は空を「台本なし」にしている |
| 2.3 返事が届くまで後ろを続ける（Q2） | GET の往復は kanade の糸で閉じ、台本の糸は再生を続ける | **在る** | SSP での測りが要る |
| 2.4 置き換えられた台本のまだ着いていない `\![raise]` は送らない | dispatcher の `on_start` が古い糸を閉じて合流（残りの cue は配られない） | **在る** | テストで固める |
| 2.5 正典に無い意味を足さない | — | **制約** | |
| 2.6 失敗はふつうと同じ | `round_trip_request` のエラー応答の写し・輸送の失敗の Fault | **在る** | 輸送の失敗ではゴーストが降りる（ふつうのイベントと同じ） |
| 3.1 `SenderType: internal,raise` | `SenderWord::Raise` は在るが使う所が無い | **足す** | `RequestOrigin::of_event` の新しい腕 |
| 3.2 `SecurityLevel` は台本の安全度のまま | `begin_talk` の `origin` | **足す**＋**未決** | 受け口が `begin_talk` を受ける形にする。`level` を使うか `is_external_treated()` を使うか（議題 2） |
| 3.3 v4 の post の `SEND` の中の `\![raise]` は `internal,raise`＋`local` | `ScriptOrigin::HOST_POST`（Owned・`local`）が `begin_talk` へ届く | **在る**（3.1・3.2 ができれば） | `crates/areka-ghost/tests/ghost/shiori4_host_sink_e2e_test.rs` が通し試験の前例 |
| 3.4 版ごとの書き方を変えない | `shiori2.rs`（`SenderType` を書かない）・`shiori4.rs` | **在る** | |
| 3.5 返事の安全度を上げない | `base_of(id).lowered_by(応答のレベル)` | **足す**（形は在る） | `EventId` の新しい種類が出どころのレベルを抱えれば満たす |
| 4.1 外からの台本の `\![raise]` は断らず `external` を付ける（Q3） | `script_restriction.rs` に `\![raise]` の行は無い | **足す**（3.2 と同じ） | SSP での測りが要る |
| 4.2 外からの台本の返事は外からの扱い | 3.5 と同じ | **足す** | |
| 5.1・5.2 読めない形は送らず記録 | `validate_notify`（空・空白だけ→`EmptyEvent`、CR・LF・NUL→`ControlCharacter`） | **在る**（使い回す） | |
| 5.3 切替・終了の途中・起動前は送らず記録（Q5） | `drop_reason`（定常でない・終了の保留・切替の保留） | **在る**（使い回す） | |
| 5.4 起動の挨拶の間は送る（Q4） | `drop_reason` は挨拶を見ない。挨拶は `BootVersion{talk: Some}` で始まるが、`basewareversion` の返事を同じ伝言の処理の中で受けて定常へ移る（`actor.rs` の `drive_translating` が `last_reply` を受け箱より先に戻す） | **在る**（ただし議題 6） | |
| 5.5・5.6 メッセージボックスを出さない・記録を必ず残す | `PropGetCueSink`・`on_property_event` の `warn!` の形 | **在る**（使い回す） | |
| 6.x `\![notify]`（Q1） | `ShioriCall::Notify`・定常の `Notified` は何もしない（`schedule/mod.rs` の `steady_notify_reply`） | **未決**（入れるなら**足す**） | 同じ受け口で名前を見分け、伝言に GET/NOTIFY の別を載せれば足りる |
| 6.4 notify の `SenderType`（Q7） | `SenderWord` に notify の語は無い | **未決** | SSP での測りが要る |
| 6.5 版で NOTIFY を送れないとき記録 | 2.x へ `basewareversion` の名前で送るときだけ。shiori-client が `debug!`（`shiori2_event_not_sent`）を残し、kanade には `Notified` が返る | **在る**（ほぼ起きない） | 議題 5 |
| 7.1・7.2 `check_script` で知っている命令 | `ConsumerLedger::canonical` の行 | **足す** | `crates/areka/src/mcp/check_script_judge_tests.rs` の `ordinary_script_reports_only_the_raise_nobody_handles` が「`\![raise]` は担当なし」を固定している＝直しが要る |
| 7.3 網羅台帳 | `doc/ukadoc-coverage/ledger/sakura-script.toml` の raise の行（2631 行・`absent`・`owner=""`・`links=[]`）と notify の行（1827 行・`absent`・raise へ `same-feature`） | **足す** | raise の行は notify へ `links` を返していない（片側だけ） |
| 7.4 §8 の行 | `doc/COMPAT_ARCHITECTURE.md` §8（123 行〜・表） | **足す** | 行を足すだけ（約束 ⑺） |
| 8.1 送ったときの記録 | `actor.rs` の `shiori_request`（`trace!`・`sender_type`・`security_level` つき）、`PropGetCueSink` の `property_get_sent`（`debug!`） | **足す**（形は在る） | |
| 8.2・8.3 使わない台本と許可表を変えない | — | **制約** | |
| 8.4 決定論のテスト | `prop_get_sink_tests.rs`・`change_property_tests.rs`・`request_origin_tests.rs`・`dispatcher_begin_talk_tests.rs`・台帳の合わせの檻 | **足す**（形は在る） | |

---

## 4. 要件と brief が言うコードの事実の確かめ

### 4.1 正しかったもの

- `\![get,property]` の受け口は `crates/areka-ghost/src/prop_get_sink.rs`、登録は `crates/areka-ghost/src/runtime.rs` の 778 行（ファイルは 871 行）。brief の Current State の `crates/areka/src/session/` は古い（brief 自身が 12-07 の節で直している）。
- `CallCueSink` は `crates/areka-runtime/src/call_cue.rs`、登録は `crates/areka-session/src/runtime_boot.rs`（100 行）。
- `msg.rs` 653 行・`schedule/events.rs` 986 行・`ALLOWED_EVENT_IDS` は `events.rs` 127 行。
- MCP の `raise_event` は `crates/areka/src/mcp/raise_event.rs` で `validate_notify` を通して `KanadeMsg::SstpNotify` を送る。起動の挨拶の間は `sstp::accepts` で断る。
- 台本の出どころは `areka_talk::StartTalk::origin`（`ScriptOrigin`）で再生の層まで届き、dispatcher が `begin_talk` で受け口へ渡す。
- `SenderWord::Raise` は `areka-talk` の定義と語のテストの中だけ。
- 2.x の SHIORI へは `SenderType` を書かない（`shiori2.rs` 114 行）。v4 は 3.0 と同じ見出しを書く。
- MCP の `sakurascript` の台本（`MCP_SEND`）と v4 の post（`HOST_POST`）は `local`。
- `\![get,property]` と MCP の `raise_event` の名前の検査は同じ `validate_notify`（名前が空か空白だけ・名前か Reference に CR・LF・NUL）。
- 網羅台帳の raise と notify の行は `absent`・持ち主なし。
- `\![raise]` を外からの台本で無効とする記述は、ukadoc を全件たどった `script_restriction.rs` の表に無い。

### 4.2 誤り・不正確なもの

1. **Q3 の「外から来た台本（MCP の `raise_event` の返事・…）」は今のコードと合わない。** MCP の `raise_event` の返事の台本の出どころは `ScriptOrigin::MCP_NOTIFY`＝`SenderType: external,sstp`・Owned・**`local`** で、`is_external_treated()` は偽。要件 3.2 の決まりどおりなら、その台本の `\![raise]` には `SecurityLevel: local` が付く。今「外から来たと扱う台本」になるのは、SHIORI の返事の `SecurityLevel: external` で下がった台本（と、選択肢の出どころが見つからないときの倒し）だけで、SSTP の受け口はまだ無い。
2. **要件 2.2 の「空の値なら何もしない」は、今の定常の返事の腕と食い違う。** 200 で `Value` が空なら shiori-client は `Some("")` を返し、kanade は `ShioriOutcome::Value("")` として受ける。定常の腕は空の台本も再生して今のトークを置き換える（`schedule/mod.rs` の `has_script` の注記「定常はどの Value も再生し…空の台本 `""` は翻訳を飛ばして再生する」）。手本の `PropertyEvent` も同じ。要件 2.1（ふつうと同じ）と Boundary（置き換えの決まりは変えない）に従うと、空の値は今のトークを止める。204（`Value` の行が無い応答もここ）は要件どおり何もしない。暫定の検証（`doc/ideas/novel-play-flow-provisional/provisional-design-validation.md` 116 行）も同じ点を指摘している。
3. **roadmap の ④ の「触るファイル」は足りない。** 実際には次も要る（どれも `windows` を使わず、ほかの C36 の spec の持ち場でもない）:
   - kanade: `actor.rs`（`KanadeMsg` から `Input` への写し・返事の名札・送出の許可の網羅の `match` の 3 か所）、`schedule/types.rs`（`Input` の種類）、`schedule/mod.rs`（振り分けの 1 腕）、`schedule/change.rs`（判断）。約束 ⑷「kanade は ④ だけ」の内なので問題は無い。
   - 本体: `crates/areka/src/mcp/check_script_judge_tests.rs`（「`\![raise]` は表に担当が無い」を固定した既存のテストの直し）。
   - `areka-runtime`: `consumer_ledger_test_support.rs`（見本の行）。既存のファイルの直しなので「新しいファイルを足さない」には触れない。
   - 形によっては `crates/areka-talk/src/origin.rs`（`ScriptOrigin` の定数を足すなら）。kanade の中で組めば触らずに済む。
4. **手本の `PropGetCueSink` は台本の出どころを受けていない。** `#[derive(Clone)]` で一括の実装に乗るため `begin_talk` は空のまま。`\![raise]` の受け口は `Clone` を持たず `BootCueSink` を自分で実装する（前例 `NoUserBreakCueSink`）。brief の「`prop_get_sink.rs` の型」はこの点で写せない。

### 4.3 名前のぶつかり（誤りではないが設計で避ける）

- kanade には既に `KanadeMsg::RaiseEvent`・`Input::RaiseEvent`・`events::raise`・`change::on_raise_event` がある（UI からの汎用の通知の入口・許可表のイベントだけ）。`\![raise]` の新しい道は別の名前にする。
- `areka_parsers::sakura::RAISE_TAG_CARRIER` は `\v`（窓を手前へ出す指令）の運搬名で、台帳の行 `(RAISE_TAG_CARRIER, None, WindowStateSink)` もこれ。`\![raise]` の運搬名の定数を足すなら別の名前にする。運搬名の字が `"raise"` と `"\\v"` で違うので、台帳の一意性の檻には掛からない。

### 4.4 確かめられなかったもの

- ukadoc の `\t` の項の「`\![raise,イベント名]` で一旦スクリプトを終わらせる」の文言（コードの事実ではない。要件討議の前に ukadoc で引き直す）。
- SSP での振る舞い（Q2・Q3・Q4・Q5・Q7・Q8・空の値の扱い）。測っていない。

---

## 5. 実装の案

どの案でも共通の部分:

- 受け口: 運搬名 `raise`（入れるなら `notify` も）を名前だけで選ぶ。引数列の先頭がイベント名、残りが Reference。`validate_notify` で検査し、破れたら `warn!` で送らない。台本の出どころは `begin_talk` で控え、伝言に載せる。送れなければ `warn!`（`PropGetCueSink` と同じ段の分け方）。
- 登録: `crates/areka-ghost/src/runtime.rs` の `PropGetCueSink` の隣（`kanade_tx` が在る唯一の所）。`crates/areka-session/src/runtime_boot.rs` は `kanade_tx` を持たないので使えない（brief の「`areka-runtime/src/lib.rs` へ足さない」とも合う）。
- 台帳: `CommandConsumer` に「runtime の外の担当」を 1 つ足し、`("raise", None, …)`（と `("notify", None, …)`）を足す。本体の合わせの檻の `runtime_sink_of` に `None` の腕を足す。見本の表に行を足す。`check_script_judge_tests.rs` の既存のテストを直す。
- 文書: 網羅台帳の 2 行、`doc/COMPAT_ARCHITECTURE.md` §8 の行。

### 案 A: 既存を広げる（`PropGetCueSink` と `PropertyEvent` に相乗り）

- 触るファイル: `prop_get_sink.rs`（受け口に raise の選別と `begin_talk` を足す＝`Clone` を外して `BootCueSink` を自分で実装）、`runtime.rs`（登録はそのまま）、`msg.rs`（`PropertyEvent` に GET/NOTIFY と出どころの欄を足す）、`EventId::Property` に種類とレベルを足す、`request_origin.rs`・`actor.rs`・`schedule/change.rs`・`events.rs`（986 行に足す＝上限を越える見込み）、台帳・文書。
- 良い所: 新しいファイルがほぼ要らない。
- 悪い所: `\![get,property]` の受け口と出どころ（`internal,property`）の意味が混ざる。完了済みの機能（`prop_get_sink_tests.rs` 278 行・`change_property_tests.rs` 190 行）の作りを変える。`events.rs` が 1,000 行を越えるので結局分けが要る。
- ウェーブの約束: 収まる（どのファイルも `windows` 無し）。

### 案 B: プロパティの道と並べて新しく足す

- 触るファイル:
  - `areka-ghost`: 新しい受け口のファイル（と兄弟のテスト）、`lib.rs` の `mod` の 1 行、`runtime.rs` の登録の数行。
  - kanade: `msg.rs`（新しい伝言＝名前・Reference・GET/NOTIFY・出どころのレベル、`EventId` の新しい種類＝名前とレベルか `RequestOrigin`）、`request_origin.rs`（`of_event` の腕＝送り手 `areka`・`internal,raise`・SSTP でない・台本のレベル）、`actor.rs`（3 か所）、`schedule/types.rs`・`schedule/mod.rs`・`schedule/change.rs`（`drop_reason` を使い回す判断）、GET/NOTIFY の組み立ては新しいファイル（前例 `events_close_all.rs`）。
  - 台帳・合わせの檻・見本・`check_script_judge_tests.rs`・網羅台帳・§8。
- 良い所: 前例（`PropertyEvent`・`EventId::Sstp(String, RequestOrigin)`）をそのまま写せる。既存の道を変えない。受け口を単独で試験できる。
- 悪い所: kanade の中に `PropertyEvent` とほぼ同じ腕がもう 1 本できる（判断・組み立て・送出の檻の腕）。
- ウェーブの約束: 収まる。新しいファイルは `areka-ghost`（④ だけに許された所）と kanade だけ。`areka-runtime` は既存の 2 ファイル（`consumer_ledger.rs`・`consumer_ledger_test_support.rs`）の直しだけ。

### 案 C: 受け口は新しく、kanade は「台本から起こす任意の名前のイベント」に一般化

- 触るファイル: 案 B の受け口・台帳・文書に加えて、kanade の `PropertyEvent`／`EventId::Property` を「台本から起こすイベント（種類＝property／raise、GET/NOTIFY、出どころのレベル）」へ一般化し、判断・組み立て・送出の檻の腕を 1 本にする。`prop_get_sink.rs` は送る伝言の形だけ直す。
- 良い所: kanade の腕が 1 本で済む。pasta の取り決めの「続きの命令（`\![play,next,…]`）と目印（`\![play,mark,…]`）も `\![raise]` と同じ道で書かれた名前のまま送る」に、後で同じ口で乗れる。
- 悪い所: 完了済みの `\![get,property]` の道とそのテストを作り直す。`SenderType` の語（`property`／`raise`）を伝言の種類で選ぶ所が要る。
- ウェーブの約束: 収まる（案 B と同じファイルの集まり＋`prop_get_sink.rs`・`prop_get_sink_tests.rs`・`change_property_tests.rs`）。

### 案の比べ

| | A 広げる | B 並べる | C 一般化 |
|---|---|---|---|
| 既存の道の作りを変えるか | 変える（受け口も kanade も） | 変えない | kanade 側を変える |
| `events.rs` の上限 | 越える見込み（分けが要る） | 新しいファイルで避ける | 新しいファイルで避ける |
| 後の `\![play,next/mark]` との相性 | 混ざる | もう 1 本足すことになる | 同じ口に乗る |
| C36 の約束 | 収まる | 収まる | 収まる |
| `windows` を使うファイルに触るか | 触らない | 触らない | 触らない |

---

## 6. 規模とリスク

- **規模: M**（3〜7 日）。前例の写しが中心で、新しい仕組みは無い。受け口・kanade の道・出どころの札・台帳・文書・テストで 7〜10 タスク（brief の見立てと合う）。`\![notify]` を入れても、同じ受け口と伝言で GET/NOTIFY を分けるだけなので 1 タスク前後しか増えない。
- **リスク: 低〜中**。道は前例どおりで、`windows` にも描画にも触らない。中の理由は、返事の空の値と、置き換えの後に遅れて処理される `\![raise]` の 2 点で、要件の決め次第で kanade の返事の腕に `\![raise]` だけの分かれを足すことになる（議題 3・4）。

---

## 7. 設計の段への申し送り

### 推す方向（決めではなく材料）

- 受け口は `areka-ghost` の新しいファイルで、`BootCueSink` を自分で実装して `begin_talk` の出どころを控える（`NoUserBreakCueSink` の形）。登録は `runtime.rs` の `PropGetCueSink` の隣。
- kanade は案 B か案 C。どちらでも `EventId` の新しい種類（か一般化した種類）は**出どころのレベルを抱える**（暫定の検証の「`Raise(String)` のままだと外の台本の止めを抜けられる」の指摘への答え）。`RequestOrigin::of_event` の網羅の `match` が足し忘れを止める。
- GET/NOTIFY の組み立ては `events.rs` へ足さず新しいファイルへ（986 行）。
- 判断は `drop_reason` を使い回し、起動の挨拶の間は送る（`sstp::accepts` は使わない）。

### 調べが要る点（Research Needed）

1. SSP の MCP での測り（brief の決まり「議題にする前に測る」）: Q2（途中の `\![raise]` の後ろ・空の返事のとき・台本の返事のとき）、Q3（外から来た台本の `\![raise]` に付く `SenderType` と `SecurityLevel`）、Q4（`OnBoot` の返事の `\![raise]`）、Q5（`OnClose` の返事の `\![raise]`）、Q7（`\![notify]` の `SenderType`）、Q8（空の引数）、空の値（200・`Value` が空）の返事のときに `\![raise]` の後ろが続くか。測りは `ghost\master\ssp_shiori_log.txt` の差分と MCP の `raise_event` で台本の原文を取る形が前例。
2. 起動の挨拶の `BootVersion{talk: Some}` から定常への移りが、挨拶の最初の cue の `\![raise]` より必ず先に済むこと（`actor.rs` の `drive_translating` が返事を受け箱より先に戻す作りで成り立つ見込み）を、運行表のテストで固める。
3. ukadoc の `\t` の項の文言の引き直し。

---

## 8. 要件討議への議題（設計の決め）

> 要件討議（2026-12-07）での振り分け: 1・2・7・8・9・10 は設計の段（`/kiro-design`）で決める。3・4・5・6 は開発者への議案にした。

1. **kanade の道の形**: 案 B（プロパティの道と並べる）か案 C（`PropertyEvent` を「台本から起こす任意の名前のイベント」へ一般化し、後の `\![play,next/mark]` も同じ口に乗せる）か（案 A は既存の意味が混ざり `events.rs` も越えるので推しにくい）。
2. **送る `SecurityLevel` の決め方と、返事へ引き継ぐ形**: 台本の `level` をそのまま使うか、`is_external_treated()`（レベルが `external` か Owned でない SSTP）で決めるか。今は Owned でない SSTP の出どころが無いので結果は同じだが、SSTP の受け口が入った時に安全度が上がる道を残さないのは後者。`EventId` に載せるのはレベルだけか、`RequestOrigin` 丸ごとか（`EventId::Sstp` と同じ持ち方）。
3. **空の値（200・`Value` が空）の返事**: 要件 2.1（ふつうと同じ＝今は空の台本で置き換わり、`\![raise]` の後ろが止まる）と要件 2.2（空の値なら何もしない）が今の作りでは食い違う。(a) 2.2 を 204 だけに狭め、空の値はふつうの決まりに従う、(b) `\![raise]` の返事にだけ MCP の `raise_event` と同じ `has_script` の判断を足す、のどちらか。SSP の測り（Q2）で決める。
4. **着いた後・kanade が処理する前に、別の入力（クリック・選択など）で台本が置き換えられた `\![raise]`**: 今の作りでは送られ、その返事が置き換えた側の新しいトークを置き換える。(a) 送る（Q6 の「着いた＝実行した」をここにも広げる）、(b) 伝言にトークの番号を載せ、kanade の今のトークと違えば送らずに記録する（暫定の検証の向き）。「台本が終わった・打ち切られた（トークが無い）」ときは (b) でも送るのか、も合わせて決める。
5. **`\![notify]` を入れるか（Q1）**: 同じ受け口と伝言に GET/NOTIFY の別を載せるだけで、増えるのは 1 タスク前後。入れるなら要件 6.5（版で NOTIFY を送れないとき）は、2.x へ `basewareversion` の名前で送るときだけ起き、shiori-client の `debug!` が既に残る（kanade には `Notified` が返るので kanade では見分けられない）ことを踏まえて、受け入れ基準を直すか消すか。
6. **起動の挨拶の間（Q4）と起動前（Q5）の線**: 挨拶の最初の `\![raise]` は、作りの上では定常へ移った後に kanade へ着く見込み。この見込みに頼ってテストで固めるか、`BootVersion{talk: Some}` でも送ると明示に書くか。
7. **受け口が `begin_talk` を受ける前の既定の出どころ**: 登録した原本は配られないので本番では起きないが、既定を `ScriptOrigin::GHOST`（`NoUserBreakCueSink` と同じ）にするか、外からの扱いへ倒すか。
8. **`raise` の札の定数の置き場**: `areka-talk` の `origin.rs` に `ScriptOrigin` の定数（か関数）を足すか、kanade の `request_origin.rs` の中で組むか（前者は roadmap の ④ の一覧に無いファイルが 1 つ増える）。
9. **記録の段**: 送ったときは `debug!`（`property_get_sent` と同じ）でよいか。送らなかったどの道も `warn!` 1 件（要件 5.6）。kanade の `shiori_request` の `trace!` が `SenderType`・`SecurityLevel` を既に残すので、要件 8.1 の「札が分かる形」をどちらで満たすか。
10. **台帳の担当の名前と行**: 「runtime の外の担当」の新しい種類の名前、`raise`・`notify` を選別子なし（名前だけ）の行で足すこと。既存の `check_script_judge_tests.rs` の「`\![raise]` は担当が無い」のテストを、別の担当の無い命令に差し替えるか、`\![raise]` が知っている命令になったことを確かめる形に直すか。

---

## 9. SSP の MCP での測り（2026-12-07・要件討議の前）

- 対象: SSP（`C:\wintools\ssp\ssp.exe`・開発者が起動していたもの）＋ゴースト「窓際のぱすたさんDEBUG」（`C:\home\maz\git\ghost_dev\debug\pasta-in-windows-debug`）。reload・設定変更・ゴースト切替はしていない。
- 方法: `mcp__ssp__sakurascript` で台本を送り、ゴーストの `ghost\master\ssp_shiori_log.txt` を送る前のバイト位置から読んで、SHIORI へ送られた要求を数えた。

| # | 送った台本（MCP＝外から） | SHIORI へ送られたもの（時刻） | 読み取り |
|---|---|---|---|
| 1 | `\0raise-probe-A\![raise,OnArekaRaiseProbe,a,,"b,c"]raise-probe-B\e` | `OnTranslate`（Sender: MCP・SenderType: internal・SecurityLevel: local）→ 0.68 秒後に `GET OnArekaRaiseProbe`（Sender: SSP・**SenderType: internal,raise**・**SecurityLevel: local**・Reference0=`a`・**Reference1=空**・Reference2=`b,c`） | 空の引数も Reference に数える。`"…"` の中の `,` は 1 つの引数。MCP の台本からの raise も `local` |
| 2 | `\0probe2-A\![raise,P1]probe2-B\![raise,P2]probe2-C\e`（P1・P2 は 204） | P1（04.167）→ P2（04.568） | 204 なら台本は続き、次の raise は文字送りの後に送られる |
| 3/4 | `\![raise,OnAiTalk]`・`\![raise,OnAITalk]` | どちらも送られ 204（このゴーストは答えない） | 名前は綴りのまま送る |
| 5 | `\0probe5-A\![raise,OnChoiceTimeout]probe5-B\![raise,P5]probe5-C\e`（OnChoiceTimeout は 200 で台本を返す） | OnChoiceTimeout 200（28.974）→ **P5 が 5ms 後に送られた**（28.979）→ 返った台本の `OnTranslate`（28.986・SenderType: internal,raise・Reference2=OnChoiceTimeout） | 返事が台本でも、明示の待ちの無い残りは一気に流れ、その中の raise は送られた |
| 6 | `\0probe6-A\![raise,OnChoiceTimeout]\_w[3000]probe6-B\x\![raise,P6]probe6-C\e` | OnChoiceTimeout 200（56.689）→ 返った台本の `OnTranslate`（56.695）。**P6 は送られない** | 明示の待ち（`\_w`）の所で返った台本へ切り替わり、後ろは捨てられた |

| 7 | `\0probe7-A\![notify,OnChoiceTimeout,a]probe7-B\![raise,P7]probe7-C\e` | **`NOTIFY` OnChoiceTimeout**（SenderType: **internal,raise**・SecurityLevel: local・Reference0=`a`・応答 204）→ 0.43 秒後に P7 | notify は NOTIFY のメソッドで送り、札は raise と同じ `internal,raise`。台本は止まらず続く |

- 読み取りのまとめ（要件の仮置きへの効き）:
  - Q8（空の引数）: SSP も空の引数を 1 つの Reference に数える＝仮置きどおり。
  - Q7（`\![notify]` の札）: SSP は `NOTIFY` のメソッド・`SenderType: internal,raise`＝仮置きどおり。返事を待たず台本は続く。
  - Q3（外からの台本）: MCP の `sakurascript` の台本の `\![raise]` は、SSP でも `internal,raise`＋`local`（外の札を引き継がない）。areka の `MCP_SEND`（`local`）と同じ。
  - Q2（途中の `\![raise]` の後ろ）: 204 なら後ろはふつうの速さで続く。返事が台本なら、SSP は**次の明示の待ち（`\_w`・`\x`）までの残りを一気に流し、その中の `\![raise]` も送ってから**返事へ切り替える（例 5）。待ちの後ろは捨てる（例 6）。ukadoc はこの切り替えの所を書かない。
  - 返った台本の翻訳の要求（`OnTranslate`）も SSP は `SenderType: internal,raise` で送る（翻訳の札の決まりの話で、本 spec の範囲外）。
- ukadoc の `\t` の項（https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#t ）を引き直した: 「どうしても途中で解除したい場合は、\![raise,イベント名]を用いて一旦スクリプトを終了させ、別のイベントを発生させる。」＝返事の台本で今の台本が終わる、という読みの裏づけ（4.4 の 1 点目は解けた）。
- 測れなかったもの: 200 で `Value` が空の返事（このゴーストに空を返す口が無い）。
- 測らなかったもの: 起動の挨拶（OnBoot の返事）の中の raise・OnClose の返事の中の raise（測るにはゴーストの起動し直し＝reload かゴースト切替が要り、毎回の許可が要る）。SHIORI 2.x の場合の札。

---

## 10. 設計の段（2026-12-07・`/kiro-design`）

- 発見の種類: light（既存の系の拡張・新しい依存なし・外の資料は ukadoc と 9 節の SSP の測りで足りる）。調べの下請けは起こさず、コードを本文で読んだ。
- 読んだ決まり: steering（`product.md`・`tech.md`・`structure.md`・`logging.md`・`roadmap.md` の C36 の約束 ⑴〜⑺）、開発者の裁定（「イベントを投げ、台本が返ったら再生する」輪を壊さない・遅らせる解を取らず状態の形で解く・あるべき姿で選び作業の量を根拠にしない・`\!` の命令は汎用キャリアを名前で選ぶ・名前は 1 語の検索で一揃いを引ける形）。使ったスキル: `kiro-spec-design`（設計の原則・light の発見・合成・レビューの関門）。

### 10.1 コードで確かめた事実（設計の根拠）

- トークの番号は kanade が振る（`schedule/mod.rs` の `take_talk_id`）。dispatcher は `StartTalk` の番号をそのまま `BootCueSink::begin_talk` へ渡す（`dispatcher.rs` の `on_start`）。kanade は今のトークの番号を `current_talk_id(&phase)` で引ける（`Steady{Some}`・`BootVersion{Some}`・別れの台詞の 3 相）。＝要件 1.9 に要る「トークの識別」は既に在り、新しい識別子は要らない。
- 受け口の伝言は台本のスレッドから kanade の受け箱へ直に入り、トークの完了の知らせより先に並ぶ（同じトークの中の前後）。置き換えを起こす入力（クリック・選択）が先に並んでいたときだけ、伝言の処理の時点で今のトークが別になる。
- kanade は `drive_translating` で、往復の返事と翻訳の結果を受け箱の次の伝言より先に処理する。起動の挨拶（`BootVersion{talk: Some}`）は `basewareversion` の返事で同じ処理の中で定常へ移るので、挨拶の台本からの伝言は必ず定常で判断される。
- 返事の振り分けは `&'static str` の名札（`actor.rs`）。定常の腕は名札が `OnSecondChange`・`OnShellScaling`・`OnBalloonScaling` でなければ台本で置き換える（`events::value_replaces_active_talk`）。空の値も台本として再生する（`has_script` の注記）。
- `schedule` の子の module は `current_talk_id`（`mod.rs` の非公開の関数）を使える。`change::drop_reason` は兄弟の module からは見えないので `pub(super)` が要る。
- 受け口が載せる `talk_id` と `TalkId` は `areka_sakura::contract` 経由で同じ型（`areka-talk`）。

### 10.2 8 章の議題（設計で決める分）の決め

| # | 議題 | 決め | 理由 |
|---|---|---|---|
| 1 | kanade の道の形 | 案 B（並べる）。伝言は「台本が名前を書いたイベント」の一般の形（`KanadeMsg::ScriptRaise(ScriptRaise)`）にし、後の `\![play,next/mark]` が乗れる口にする | `\![get,property]` の返しとは、Reference の作り方・置き換えの照合・空の値・札・GET/NOTIFY の全部の軸で違い、1 本にまとめても判断・返事・札の全部に種類の分岐が残る。pasta の取り決めは続きの命令を「`\![raise]` と同じ道」で送るので、乗る口は `ScriptRaise` |
| 2 | 送る `SecurityLevel` | 台本の出どころの `is_external_treated()` で `External`／`Local` を決め、伝言と `EventId` にはレベルだけを載せる | Owned でない SSTP が入った時に `local` で送る道を残さない。`SenderType` と SSTP でないことは `\![raise]` で決まっている |
| 6 | 起動の挨拶の間 | 作りの保証（`drive_translating`）に頼り、`BootVersion` で送る腕は足さない。通しの試験で固める | `BootVersion` で GET を送ると、その返事が `basewareversion` の返事として起動の腕に取られる |
| 7 | `begin_talk` の前の既定 | 番号の無い間は送らずに `warn!`（既定の出どころを持たない） | 番号の無い伝言を作らない。本番では起きない |
| 8 | 札の定数の置き場 | `areka-talk` の `ScriptOrigin::RAISE` | `SenderWord::Raise` と前例 `PROPERTY` が同じファイル・`origin.rs` の「下流は語の組を定数で足す」。`areka-talk` は `windows` を使わず、同じウェーブのほかの spec の持ち場でもない |
| 9 | 記録の段 | 送った＝kanade の `debug!`（札の 2 語を載せる）・置き換えで送らない＝`info!`・ほかの送らない道＝`warn!` | 置き換えは利用者の操作の結果で失敗ではない。送ったことの札は `shiori_request` の `trace!` に頼らず判断の場所で残す |
| 10 | 台帳の担当と行 | `CommandConsumer::ScriptRaise`・行 `("raise", None, …)`・`("notify", None, …)`。`check_script_judge_tests.rs` の既存の試験は担当の無い別の正典の命令へ差し替える | 名前だけで選ぶ（選別子なし）。既存の試験の意図（担当の無い命令だけを報告する）を保つ |

要件討議で決まった 3・4・5 の実装:

- 3（200 で値が空）: 運行表の振り分け（`route`）に、名札 `SCRIPT_RAISE_ORIGIN` で値が空の返事を受ける腕を 1 本足す。`steady.rs` は触らない（同じウェーブの `mcp-user-response` の持ち場の見込み）。
- 4（着いた後・送る前の置き換え）: 伝言の `talk_id` と `current_talk_id` を照らす。違う番号のトークが今のトークなら送らない。無いか同じなら送る。
- 5（送る場面）: `change::drop_reason` を使い回す（相・終了の保留・切替の保留）。外からと扱う台本でも断らない。

### 10.3 合成（設計の合成の 3 つの見方）

- 一般化: `\![raise]` と `\![notify]` は同じ伝言の GET/NOTIFY の別。後の `\![play,next/mark]` も同じ伝言に乗れる（名前を書かれたまま送る）。伝言の形だけを一般にし、`play` の判断は足さない。
- 作るか使うか: 新しい仕組みは作らない。受け口の形（`NoUserBreakCueSink` の `BootCueSink` の自前の実装）・名前の検査（`validate_notify`）・相の判断（`drop_reason`）・置き換え（定常の返事の腕と dispatcher）・札（`RequestOrigin::of_event`）を使う。
- 削ったもの: 受け口の既定の出どころ（番号が無ければ送らないので要らない）、`EventId` に `RequestOrigin` 丸ごとを持たせること（レベルだけで足りる）、`events.rs` への構築関数（新しいファイルの中に置く）、起動の挨拶の相で送る腕、`\![get,property]` の道の作り直し。

### 10.4 ウェーブ C36 の約束との突き合わせ

- 触るファイルに `windows` クレートを使うものは無い（`grep windows` の当たりは `consumer_ledger.rs`・`consumer_ledger_test_support.rs`・`check_script_judge_tests.rs` の `windowstate` の文字列だけ）。`Cargo.toml`・`Cargo.lock` は触らない。
- `areka-runtime` は既存の 2 ファイルの直しだけ。`areka-ghost` の新しいファイル（受け口・試験・通しの試験）は ④ に許された所。
- kanade の `schedule/events.rs`（986 行）・`steady.rs`・`anchor.rs`・`steady_choice_script.rs` は触らない。kanade の新しいファイルは `schedule/script_raise.rs` とその試験。
- roadmap の ④ の一覧に無いファイル: `areka-talk/src/origin.rs`（と試験）・kanade の `actor.rs`・`lib.rs`・`schedule/{types,mod,change}.rs`・`request_origin_tests.rs`・本体の `check_script_judge_tests.rs`・`areka-ghost/tests/ghost.rs`。どれも `windows` を使わず、同じウェーブのほかの spec の持ち場に無い。

### 10.5 残るリスク

- 「置き換えられた」の照合は「今のトークが別の番号か」なので、台本が終わった後・伝言の処理の前に別の台本が始まった場合も送らない側に入る。受け箱の順から、利用者の入力で置き換えた場合のほかは起きない見込み。
- 空の返事の腕は返事の名札（`&'static str`）の照らし方に乗る。名札の仕組みが変われば作り直し。

### 10.6 起動の記録を書く時点（設計の検証の重大な指摘 1・設計討議で決めた）

- 指摘: 初回起動の記録（`areka.boot.count`）は挨拶の末尾に添えた cue（`first_boot_epilogue`）が流れた時にだけ書かれる。本 spec で挨拶の途中の `\![raise]` の返事が挨拶を置き換えると、記録が書かれず、起動のたびに `OnFirstBoot` が繰り返される（クリック・打ち切りの同じ穴は前から在る）。
- 決め（開発者の承認・案 b）: 記録を挨拶を最後まで流すことから切り離し、挨拶がどう終わっても（最後まで流れた・置き換えられた・打ち切られた・挨拶が無い）書く。書く時点は kanade が既に 1 回だけ判断している所（`schedule/talk_record.rs` の `observe_boot_talk` が `BootTalkEnded` を出す所）。
- コードで確かめたこと:
  - `observe_boot_talk` は `step` の毎回の後段で呼ばれ、定常・終了と切替の保留なし・今のトークが挨拶でない、で 1 回だけ知らせを返す。見張りは `to_baseware_version` の `begin_boot` で必ず立つので、席の数・`areka-session` の控え（`ArrivalPending`）の有無に関わらず、どの起動でも出る。204 の 2 回続き・読み直しの起動でも、定常に入った `step` で出る。終了・切替の相へ入ったら見張りを外して出さない（今の epilogue も、閉じる・切り替える返事で挨拶が置き換えられて流れないので、書かれないのは今と同じ）。
  - 今の書き手は `PropSetCueSink`（`publisher.persist_put(PersistScope::Ghost, …)`・問い手は使わない）。新しい書き手も同じ `persist_put` を呼ぶので、読み取り専用の置き場・書けないときの扱いは sylphya の中で同じになる。
  - `first_boot_epilogue` を空でなくするのは `apply_boot_record_gate` だけ。`EpilogueCommand`・`StartTalk::epilogue`・`append_epilogue`・空の台本のトークの腕は、この記録のほかに使い手が無い。
- 書き手の置き場の比べ:
  - kanade の見張りが `Action::RecordBoot` を出し、殻が設定の欄 `KanadeConfig::boot_record`（`areka-ghost` が初回のときだけ据えるクロージャ）を呼ぶ（採用）。時点を決める所と書かせる所が 1 か所。kanade は sylphya を知らないまま（前例 `ResourceSink`・`choice_wake`）。spawn の 3 関数の引数は変えない。
  - `areka-session` の `on_notice` の `BootTalkEnded` の腕で、席の実行系の `sylphya_publisher()` へ書く（不採用）。通知の受け手が無い起動では書かれない・読み（`runtime.rs`）と書きが別の層に割れる・初回かどうかを通知か実行系に載せ直す要がある。
  - `areka-ghost` で kanade の通知を中継する糸を足して書く（不採用）。公開の `GhostHandles` に欄が増え、それを分解する試験が全部変わる。
- 撤去: 書く道を 1 本にするため、epilogue の仕組みを全部除く。触るファイルは `areka-talk`・`areka-sakura`・`areka-kanade`・`areka-ghost`・`areka-seriko` の試験の共通部品・本体の試験に及ぶが、どれも欄・腕・試験を消すだけで、`windows` クレートを使うファイルは無い（当たりはスライスの `.windows(2)` だけ）。`PropSetCueSink`（`areka.prop.set`）は台本から書ける命令として残す。
- 振る舞いの差: 初回で起動の根も `OnBoot` も 204 のとき、空の台本のトークを起こさなくなり、`basewareversion` の `Status: talking` の行が無くなる（ふつうの 204 の起動と同じ）。
- 残る点: 挨拶の途中で閉じた・切り替えたときは書かない（今と同じ）。変えるなら見張りを外す所で `RecordBoot` を出す 1 か所。

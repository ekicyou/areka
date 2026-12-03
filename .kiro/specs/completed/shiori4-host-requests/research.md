# ギャップ分析: shiori4-host-requests

> 調べた日: 2026-12-03・本ブランチ（main `85f5cd9c` の上）。コードは読んだだけで、テストは回していない。
> 行番号はこの日のもの。設計のときに動いていたら、関数名・型名で引き直すこと。
> 語の正本は上流 `shiori4` の `doc/host-protocol.md`（以下「host-protocol」）。
> この文書は選べる形と根拠を並べる。決めるのは要件討議と設計。

## 1. まとめ

- **問い合わせ（`getproperty`／`setproperty`）は、今ある口を呼ぶだけで足りる。** 読みは `SylphyaReader::resolve_dotted_str`、書きは `Kvs::set` と `WriteOutcome` の 4 区分が、そのまま host-protocol の 200／204／400＋`forbidden`／500 に写る。名前の大文字小文字は、どの入口も通る `parse_dotted` が半角の英字を小文字へ畳んでいるので、今も区別していない（Q8 は食い違い無し）。
- **post の入口は、kanade の `on_send`／`on_notify`／`on_notify_reply` に乗せられるが、そのままでは使えない所が 5 つある。** 出どころの札が MCP に固定・返事（`ReplySender`）が必須・`notranslate` の道が無い・`Tag` と結果の `Status` を載せるヘッダの席が無い・`OnHostComplete` が送ってよい名前の表に無い。
- **待ちの列と完了の知らせは、kanade に何も無い。** 作る所ははっきりしている（トークの終わり＝`steady::on_talk_done`、置き換え＝`start_talk`）。ただし kanade の殻は「一括を全部実行し、最後の往復の答えだけを入れ直す」形なので、`OnHostComplete` の往復と、割り込んだ台本の翻訳の往復を 1 つの一括に並べると、片方の答えを失う。ここが設計のいちばんの山。
- **要件が前提にしているが、今のコードに無いものが 2 つある。** 台本の `\![raise]`（要件 11.2）と `\x` の待ち（Q2 の一部）。どちらも再生の層に実装が無い。
- **`Cargo.lock` に触らずに済む道は在る。** `shiori4_host` を引いているのは `areka-shiori-client` だけなので、post の解析に要る物はそこから公開し直す。kanade は `areka-shiori-client` も `areka-sylphya` も引かない決まりなので、解析と読み書きは `areka-ghost` の受け側で済ませ、kanade へは解析済みの値だけを渡す。

## 2. 頼まれた 3 つの事実

### 2.1 kanade は「トークが終わった」をどう決めているか（Q2）

**決め手は再生の層が送る `TalkDone` で、バルーンが閉じるのを待たない。**

| 場面 | 今の動き | 根拠 |
|---|---|---|
| 最後まで流れた | 再生器が占有の終わり（最後の合図の時刻＋その長さ）に届いた時に `TalkDone{Ended}` を 1 回送る。バルーンの表示が残っていても送る | `crates/areka-sakura/src/drive.rs:357-373`（`settle_after_tick`）・`crates/dola/src/cue/runtime.rs:223-225` |
| 選択肢を出して待っている | 再生器は `WaitingForChoice` で止まり、完了にならない（`TalkDone` は出ない）。代わりに `ChoiceWaiting` を 1 回送る。kanade の枠は埋まったまま | `drive.rs:354-356`・`drive.rs:408-451`・`crates/areka-kanade/src/schedule/mod.rs:227-253` |
| 選択された | `ResolveChoice` で再生が進み、残りが終われば `TalkDone{Ended}`。応答の台本が在れば、その台本が枠を置き換える | `drive.rs:515-528`・`schedule/steady.rs:756-768` |
| 選択肢の時間切れ（応答なし） | `Action::CancelChoice` → 再生の層が `TalkDone{Interrupted}` → 枠が空く | `steady.rs:599-656`・`schedule/mod.rs:483-489` |
| 利用者の中断（バルーンの左ダブルクリック） | `Action::CancelChoice` で止め、`TalkDone{Interrupted}` を受けて枠を空け、その後に `OnBalloonBreak` を 1 本足す | `schedule/user_break.rs:25-87`・`drive.rs:465-498`・`schedule/mod.rs:449-493`・`schedule/balloon_events.rs:142-179` |
| 別の台本に置き換えられた | kanade は `start_talk` で枠を書き換えるだけ。古いトークの `TalkDone` は配送の側が古い番号として捨て、kanade には届かない（届いても `prev_talk` との照合で捨てる）。**切られた側のために何かをする所は今は無い** | `schedule/mod.rs:134-152`（`start_talk`）・`schedule/mod.rs:495-514` |
| `\x` の待ち | **再生の層に実装が無い。** 受け皿の `BarrierKind::WaitForInput` は dola に在るが、作る所が `areka-sakura` に 1 つも無い | `crates/dola/src/cue/command.rs:76-82`（定義だけ）。`areka-sakura/src`・`areka-parsers/src` に `WaitForInput`・`resolve_click` は 0 件 |
| バルーンが閉じた・時間切れで隠れた | トークの終わりとは別の知らせ（`BalloonTimeout`）。`OnBalloonClose`／`OnBalloonTimeout` を送るかどうかにだけ使い、枠には関わらない | `schedule/balloon_events.rs:192-259` |

枠が空く所（＝列の先頭を取り出せる所）は次のとおり。

- 普段: `steady::on_talk_done`（`schedule/steady.rs:837-855`）。`Ended` と `Interrupted` のどちらもここへ来て `Steady{talk: None}` になる。終了の要求を保留していれば、ここで `OnClose` の握手を始める（`steady.rs:844-846`）。
- 起動の挨拶: 2 通りある。挨拶が `basewareversion` の応答より先に終われば `boot::on_talk_done`（`schedule/boot.rs:316-318`）で `BootVersion{talk: None}`（まだ普段の状態ではない）。後なら挨拶を持ったまま `Steady` へ移り（`boot.rs:116`）、`steady::on_talk_done` で空く。

要件への効き:

- Q2 の仮定「最後まで実行し終えた時・バルーンが閉じるのを待たない・選択肢の待ちは終わっていない・利用者の中断でも進む」は、今の `TalkDone` の意味と一致する。新しい時点を作らずに書ける。
- Q2 の「`\x` で待っているトークは終わっていない」は、今は試せない（`\x` が無い）。`\x` を入れる spec が `WaitForInput` を使えば、`TalkDone` が出ないので自然に成り立つ。本 spec では申し送りにとどまる。
- 「切られた」ことを kanade が知る所は `start_talk` だけ。`Tag` 付きの SEND のトークの `interrupted`（要件 8.3・9.4）は、`start_talk` が枠を書き換える所で拾うことになる。再生の層の `TalkDone{Interrupted}` は使えない（置き換えのときは届かない）。

### 2.2 プロパティの名前は大文字小文字を区別しているか（Q8）

**区別していない。どの入口も同じ 1 つの関数で畳んでいる。**

- 畳む所: `parse_dotted`（`crates/areka-sylphya/src/key.rs:113-131`）と `parse_seg`（`key.rs:134-178`）。各部分の名前と括弧の中を、半角の英字だけ小文字にする（`key.rs:146-147`・`173`）。全角の英字・かな・前後の空白は変えない。
- 檻: `crates/areka-sylphya/src/key_case_fold_tests.rs`（`BASEWARE.NAME` と `baseware.name` が同じ結果・語彙の表は小文字だけ）。
- 入口ごとの道:

| 入口 | 呼ぶ所 | 畳みを通るか |
|---|---|---|
| MCP の `get_property` | `crates/areka/src/mcp/get_property.rs:43-45` → `resolve_dotted_str`（`crates/areka-sylphya/src/reader.rs:103-117`） | 通る（`reader.rs:104`） |
| 台本の `\![get,property]` | `crates/areka-ghost/src/prop_get_sink.rs:115` → 同じ `resolve_dotted_str` | 通る |
| MCP の `set_property` | `crates/areka/src/mcp/set_property.rs:181` → `Kvs::set`（`crates/areka-sylphya/src/kvs.rs:63-65`） | 通る（番人の側 `crates/areka-sylphya/src/actor.rs:458`・`475`） |
| 台本の `\![set,property]` | `crates/areka-ghost/src/prop_write_queue.rs:104` → 同じ `Kvs::set`（層は `PersistScope::Ghost`） | 通る |
| 書ける・書けないの判定 | `rule_of`（`crates/areka-sylphya/src/keytable.rs:155-189`） | 通る（`keytable.rs:156`。`SET_EFFECTIVE` との照合も `eq_ignore_ascii_case`・`keytable.rs:164`） |

要件への効き:

- 要件 1.4（区別せずに読む）は、同じ口を呼べば何も足さずに満たす。Q8 の「ほかの入口と食い違うなら」は起きない。
- 畳むのは半角の英字だけ。括弧の中のゴースト名（`ghostlist(えも2DEBUG)`）も畳む。host-protocol 3.4 は「区別しない」としか言わないので、全角の英字を畳まないことは areka の今の決めのまま、と要件に書き添えるかは討議で。

### 2.3 MCP の `raise_event` は `external,sstp` を付けているか（Q11 相当・要件 11）

**付けている。出どころは「イベントの種類」から決まり、呼び手が選べない。**

- 入口: `crates/areka/src/mcp/raise_event.rs:58` が `KanadeMsg::SstpNotify`（`crates/areka-kanade/src/msg.rs:310-315`）を送る。
- 運行表: `sstp::on_notify`（`schedule/sstp.rs:106-124`）が `events::sstp_notify`（`schedule/events.rs:824-834`）で `EventId::Sstp(名前)` の GET を作る。
- 札: `RequestOrigin::of_event`（`crates/areka-kanade/src/request_origin.rs:52-70`）が、`EventId::Sstp(_)` なら `Sender: MCP`・`ScriptOrigin::MCP_NOTIFY`（`request_origin.rs:59-62`）を返す。`MCP_NOTIFY` は `external,sstp`・Owned・`local`（`crates/areka-talk/src/origin.rs:147-155`）。
- 実機の檻: `crates/areka/tests/emo2_mcp_real_run.rs:313`（`sender=MCP`・`sender_type=external,sstp`・`security_level=local`）。
- 応答の台本の札も固定: `on_notify_reply` が `ScriptOrigin::MCP_NOTIFY` と送り手 `raise_event` を書く（`schedule/sstp.rs:148-151`）。応答の翻訳（`OnTranslate`）の札は `RequestOrigin::for_translated` が元のイベントから引くので、やはり `external,sstp`（`request_origin.rs:79-84`）。
- SEND の側も固定: `on_send` が `ScriptOrigin::MCP_SEND`（`internal`・Owned・`local`）と送り手 `sakurascript` を書き（`schedule/sstp.rs:73-80`）、翻訳の札は `RequestOrigin::MCP_SEND_TRANSLATE`＝`Sender: MCP`（`request_origin.rs:46-49`・`schedule/events.rs:860-866`）。

post の NOTIFY を同じ入口に通して `internal` を付けるのに要るもの:

1. **出どころを運ぶ席。** 今は `EventId` の種類が札を決めるので、次のどちらかが要る。
   - ⒜ `EventId` に post 用の種類を足す（例: post の NOTIFY 用）。`of_event` は既定の腕を持たない（`request_origin.rs:53`）ので、足すとコンパイラが `of_event`・殻の `origin` の写し（`crates/areka-kanade/src/actor.rs:509-517`）・送出の檻・`as_str` の全部を直させる。
   - ⒝ `EventId::Sstp` に出どころ（誰が頼んだか）を持たせる。作る所は `events::sstp_notify` の 1 か所。
2. **新しい出どころの定数。** `ScriptOrigin` に post 用（`internal`・Owned・`local`）を足す。`MCP_SEND` と中身は同じだが、名前が MCP なので別の定数にするか名前を改めるかは設計で。`areka-talk` の doc は「下流は語の組を定数で足し、型の形は変えない」と言っている（`origin.rs:4`）。
3. **`Sender` の値。** `SenderName` は `Areka`／`Mcp` の 2 つ（`request_origin.rs:12-17`）。post は `areka`（host-protocol 6.2 の例）。
4. **応答待ちの控えに出どころと `nobreak` と `Tag` を持たせる。** `NotifyStage` は今 `strict` だけ（`schedule/sstp.rs:96-99`）。`on_notify_reply` が札・送り手・割り込むか待つかを控えから読む形にする。
5. **入口のメッセージ。** `KanadeMsg::SstpNotify` は `reply` が必須（`msg.rs:314`）。post は返事を待てない（受け側の口の約束＝`crates/areka-shiori-client/src/host_sink.rs:14-18`）。返事の無い形が要る（下の 4.2）。
6. **MCP の動きを変えない（要件 13.2）。** `raise_event` の `external,sstp` は実機の檻で固定されているので、上の 1〜4 は「足す」だけにし、MCP の道の値は変えない。

## 3. 要件と今ある物の対応

凡例: **在る**＝呼ぶだけ／**直す**＝今ある物に手を入れる／**無い**＝新しく作る／**前提なし**＝要件が当てにしている物が今は無い。

| 要件 | 今ある物 | 区分 | 足りない所 |
|---|---|---|---|
| 1 `getproperty` | `resolve_dotted_str`（`reader.rs:103`）・問い手 `ghost_asker_id`（`runtime.rs:692` で既に手元に在る） | 在る | 受け側での解析（`ID`・`Reference0`）と答えの組み立て。値の CR・LF の取り除き（1.5）。書式の読めない名前は今 `NotFound`（＝204）になる（`reader.rs:106-115`）。400 にするかは討議 |
| 2 `setproperty` | `Kvs::set`（`kvs.rs:63`）・`WriteOutcome`（`kvs.rs:18-27`）・`rule_of`（`keytable.rs:155`） | 在る | `WriteOutcome` → ステータスの写し（`Written`→204・`Refused`→400＋`forbidden`・`Failed`→500・`Withheld`→Q9）。**書く層**（`setproperty` は層を言えない。台本の指令は `PersistScope::Ghost` 固定＝`prop_write_queue.rs:104`、MCP は引数で選ぶ） |
| 3 問い合わせの間の決まり | 受け側の口 `HostRequestSink::request`（`host_sink.rs:21`）。受信スレッドは落ちても 500 を返す（`host_inbox.rs:179-193`）・期限は 10 秒（`areka-shiori-host-ipc/src/frames.rs:55`） | 在る | sylphya の番人は SHIORI を待たないので、3.2（呼び返さない）は構造で満たす。書きは錠を最長 1 秒待つ（`areka-sylphya/src/store/mod.rs:27`）＝期限より十分短い。番人が止まっていれば `Failed(Stopped)`（`kvs.rs:100`）→ 500 |
| 4 post を読む | `HostRequestSink::post`（`host_sink.rs:23`）・`shiori4_host::protocol` の `Headers`・定数（`areka-shiori-client` だけが引く） | 無い | 解析（`Command`・`Script`・`Event`・`Reference*`・`Option`・`Tag`）。`validate_notify`（`crates/areka-kanade/src/sstp.rs:43-50`）は kanade に在り、運行表の腕がもう一度かける（`schedule/sstp.rs:116`）。**kanade の送り口は受け側より後に作られる**（下の 4.1） |
| 5 SEND の再生 | `on_send`（`schedule/sstp.rs:56-93`）。CR・LF・NUL の取り除き・選択肢の帳簿の掃除・strict の印・翻訳への預けまで在る | 直す | 出どころと送り手が MCP に固定（`sstp.rs:77`・`80`）。`notranslate` の道が無い（コードに 0 件。`translate::defer` を飛ばす腕が要る）。受け付けない時は黙って捨てるだけ（`sstp.rs:61-64`）で、`Tag` の 204 を出す所が無い。`nobreak` の分かれが無い |
| 6 NOTIFY | `on_notify`・`on_notify_reply`（`schedule/sstp.rs:106-161`） | 直す | 2.3 の 1〜6。応答待ちの控え `state.sstp_notify` は 1 つだけ（`schedule/types.rs:259`）で、殻が往復を同期で済ませるので重ならない |
| 7 待ちの列 | 無し。枠は 1 つ（`Phase::Steady{talk}`）。空く所は `steady::on_talk_done`（`steady.rs:837`） | 無い | 列そのもの・取り出す所・捨てる所（終了・切り替え・降ろし）・起動の挨拶の後（2.1 の 2 通り）。`steady.rs` は 926 行なので新しいファイルへ |
| 8 切られた側への知らせ | `OnBalloonBreak` は利用者の中断の控えが在るときだけ出る（`balloon_events.rs:152-156`）。置き換えでは控えが無いので出ない | 在る | 8.1・8.2 は今のままで満たす（足さないことが要件）。8.4 の順（`OnBalloonBreak` → `OnHostComplete`）は、`after_talk_done` が GET を一括の末尾に 1 本足す形（`balloon_events.rs:177`）とぶつかる（下の 4.4） |
| 9 `OnHostComplete` | 無し（コードに 0 件）。`shiori4_host::protocol::host_complete` は上流に在る | 無い | 送ってよい名前の表に無い（`schedule/events.rs:125` の `ALLOWED_EVENT_IDS`）。**`Tag` と結果の `Status` を載せる席が無い**（`ShioriCall` は `id`・`references`・ベースウェアの状態の `status` だけ＝`msg.rs:400-411`。線の組み立て `push_header_lines` も 4 つのヘッダ＋`Status`＋`ID`＋`Reference*` だけ＝`areka-shiori-client/src/shiori3.rs:116-146`）。`Tag` と Tag 付きのトークの番号の対応の帳簿 |
| 10 順と終了との前後 | 終了の握手は `begin_close`（`steady.rs:880-890`）・切り替えは `schedule/change.rs`・強制終了は `force_quit`（`schedule/mod.rs:400-412`） | 無い | 終了のイベントより前に `OnHostComplete` を並べる所。SHIORI を読み直した後の古い `Tag` を送らない（10.5）は、kanade がゴーストごとに作り直されるなら帳簿ごと消えるので構造で満たす見込み（設計で確かめる） |
| 11 付けるヘッダ | 共有の組み立て `push_header_lines`（`shiori3.rs:116`）・v4 は同じ物を使う（`shiori4.rs:9-20`）・札は `RequestOrigin::wire`（`request_origin.rs:87-94`・`SecurityOrigin` は常に `null`） | 直す | 11.1・11.3・11.4 は 2.3 の出どころの席で満たす。**11.2（`\![raise]` に `internal,raise`）は前提なし**: 台本の `\![raise]` の実装が再生の層に無い（`areka-sakura/src`・`areka-parsers/src`・`areka-ghost/src` に `raise` の語は 0 件。`SenderWord::Raise` は定義だけで、使う所が無い＝`areka-talk/src/origin.rs:70`） |
| 12 log と記録 | log は `RejectingHostSink::log` が段階ごとに出している（`host_sink.rs:56-63`） | 在る | 新しい受け側が同じ写しを持つ（既定の実装を呼ぶか、関数に出して共有する）。post の行方の記録は新しく書く |
| 13 今の動きを変えない | MCP の道（`mcp/sakurascript.rs:62`・`mcp/raise_event.rs:58`）・`InProc` の腕（`runtime.rs:711-713`）は受け側を取らない | 在る | 列が空のときに `on_talk_done` などの動きが変わらないことの檻。決定論の試験は運行表の純粋な `step`（`schedule/mod.rs:164`）で書ける |

## 4. つなぐ上での制約

### 4.1 受け側は kanade の送り口より先に作られる

- 受け側を渡す所は `runtime.rs:704-709`（`ShioriWiring::Helper` の腕）。kanade の送り口 `kanade_tx` ができるのは `runtime.rs:753`。
- 同じ形の先例が同じ関数に在る: SHIORI の死活の知らせは、先に作った線 `down_tx`／`down_rx`（`runtime.rs:700`）へ送り、kanade ができた後に中継（`spawn_relay`・`runtime.rs:785-786`）でつないでいる。受け側もこの線（または同じ形の線）へ `KanadeMsg` を送れば、後から受け取る仕組みを新しく作らずに済む。
- 問い合わせに要る `sylphya_reader` と問い手は、708 行より前に手元に在る（`runtime.rs:690-694`）。

### 4.2 kanade の入口は返事を返す形

- `KanadeMsg::SstpSend`／`SstpNotify` は `reply` が必須（`msg.rs:302-315`）。殻は一括の処理の後に必ず 1 回返す（`actor.rs:251-253`・`actor_sstp.rs:78-107`）。
- 受け側の `post` は「すぐ戻る・shiori アクターを待つ者を待たない」（`host_sink.rs:14-18`）。返事の端を作って捨てれば待たずに済む（殻は受け手が居なくても `debug!` だけで続ける＝`actor_sstp.rs:104-106`）が、結果は `OnHostComplete` で返すので、返事の無い別のメッセージを足す方が形は素直。どちらにするかは設計。

### 4.3 殻は「一括を全部実行し、最後の往復の答えだけを入れ直す」

- `drive_translating`（`actor.rs:305-363`）と `execute_batch`（`actor.rs:473-558`）。SHIORI への往復は同期で、kanade は 1 つのメッセージを処理し終えるまで次を読まない。翻訳（`OnTranslate`）も同じ一括の中で済む（`actor.rs:521-526`）。
- ここから出ること:
  - **良い面**: post は kanade の受け箱に 1 つずつ並ぶので、要件 4.8（出した順）と 10.1（決まった順）は受け箱の順で満たせる。Q7 の「翻訳の応答を待つ間に別の台本に置き換えられた」は起きない（翻訳は同じメッセージの処理の中で終わる）。204 と `interrupted` の分かれ目は「再生の開始（`StartTalk`）を出したかどうか」で足りる。
  - **山**: SEND が `Tag` 付きのトークに割り込むとき、1 つの一括に `OnHostComplete`（`interrupted`）の GET と、割り込んだ台本の翻訳の往復が並ぶ。入れ直せるのは最後の 1 つだけなので、`OnHostComplete` の応答の台本（要件 9.9 で列へ入れる）か翻訳の結果のどちらかを失う。
  - 終了のときは逆に都合がよい: `OnHostComplete` を `OnClose` の GET より前に並べれば、入れ直されるのは `OnClose` の答えだけで、`OnHostComplete` の応答は捨てられる（要件 10.6 のとおり）。
- 送出の檻 `round_trip_request`（`actor.rs:597-626`）は、SHIORI のエラー応答を GET なら 204 に写す。要件 9.7 の「往復の失敗＝500」は、写す前の結果（`round_trip_raw`）で見分ける必要がある。

### 4.4 `OnBalloonBreak` と `OnHostComplete` の順（要件 8.4・Q6）

- 利用者の中断では、`after_talk_done` が一括の末尾に `OnBalloonBreak` の GET を 1 本足す（`balloon_events.rs:177`）。その応答は入れ直され、台本が在れば新しいトークになる。
- `OnBalloonBreak` → `OnHostComplete` の順で 2 本並べると、入れ直されるのは `OnHostComplete` の答えで、`OnBalloonBreak` の応答の台本を失う。4.3 の山と同じ形。
- `OnBalloonBreak` は、終了の要求を保留しているときなどは送らない（`balloon_events.rs:163-168`）。そのときも `OnHostComplete` は出す必要がある（要件 9.1）。

### 4.5 「終了・切り替えが始まった」の時点が 2 つある

- 再生中に終了の要求が来ると、kanade は握手を始めず `pending_close` に控えるだけで、トークの終わりを待つ（`steady.rs:867-870`）。切り替えも同じく保留がある（`schedule/change.rs` の `has_pending`・`consume_pending`）。
- `accepts`（`schedule/sstp.rs:40-48`）は、保留が在れば「受け付けない」と答える。つまり今の MCP は保留の時点で断っている。
- 要件 7.8・10.3 の「手順が始まったとき」を、保留を控えた時にするか、握手の GET を出す時（`begin_close`）にするかで、列を捨てる時と 204 を出す時が変わる。後者なら、終了のイベントの直前に並べる形が 4.3 の「都合がよい」に乗る。

### 4.6 クレートの向き

- kanade は `areka-shiori-client` を引かない（`msg.rs:14-17`）・`areka-sylphya` を引かない（steering `structure.md` の sylphya の節）。→ post の解析とプロパティの読み書きは `areka-ghost` の受け側で済ませ、kanade へは解析済みの値を渡す。`OnHostComplete` の `Tag`・`Status` は kanade が値を持ち、線へ書くのは `areka-shiori-client` の共有の組み立て。
- `areka-ghost` は `shiori4_host` を引いていない（`crates/areka-ghost/Cargo.toml`）。`areka-shiori-client` は引いている（`crates/areka-shiori-client/Cargo.toml:16`）が、`protocol` を公開し直してはいない（`lib.rs:52-66`）。→ `areka-shiori-client` から `protocol`（または要る関数だけ）を公開し直せば、`Cargo.lock` は変わらない。
- 「host-32 は後付け・kanade の変更は切り離す向きでだけ」（brief）。`Tag`・`Status` の席を `ShioriCall` に足すのは v4 だけの語を kanade に入れることになる。SHIORI/3.0 の DLL には `OnHostComplete` を送らないので、席は汎用の「追加のヘッダ」として足すのが向きに合う。

### 4.7 ファイルの大きさ（1,000 行の目安）

`schedule/steady.rs` 926・`schedule/events.rs` 941・`actor.rs` 873・`runtime.rs` 860・`schedule/mod.rs` 687・`msg.rs` 610・`schedule/types.rs` 407・`schedule/sstp.rs` 169。足す物は新しいファイルへ（列・完了の帳簿・受け側）。`events.rs` と `steady.rs` と `actor.rs` には数行しか足せない。

## 5. 進め方の案

### 案 A: 今ある入口を広げる

`KanadeMsg::SstpSend`／`SstpNotify` に出どころ・`nobreak`・`notranslate`・`Tag` の欄を足し、`on_send`／`on_notify`／`on_notify_reply` の中で分ける。列と完了の帳簿は `schedule/sstp.rs` の隣の新しいファイルに置き、`start_talk` と `steady::on_talk_done` から呼ぶ。

- 良い所: 入口が 1 つのまま（要件 5.1「MCP と同じ入口」に字面で合う）。`sstp-receive` が後で同じ欄を使える。
- 悪い所: MCP の呼び手 2 か所と、`SstpSend`／`SstpNotify` を使うテストの全部に欄が増える。`reply` が必須のままだと post の側で端を捨てることになる。MCP の動きを変えない檻（要件 13.2）を、同じ腕の中の分かれで守ることになる。

### 案 B: post 専用の入口を新しく作る

`KanadeMsg` に post 用のメッセージ（返事なし・解析済み）を足し、運行表に post 用の腕を新しいファイルで書く。掃除・採番・翻訳への預けは `on_send` などの中身を小さい共通の関数に出して両方から呼ぶ。

- 良い所: MCP の道に手が入らない。返事の無い形が素直。
- 悪い所: 「同じ入口」ではなく「同じ中身」になる。共通の関数に出し損ねると、CR・LF の取り除きや選択肢の帳簿の掃除が 2 か所で食い違う。`sstp-receive` が来たとき入口が 3 つになる。

### 案 C: 入口は別・中身は 1 つ（混ぜる形）

メッセージは post 用を足す（返事なし）。運行表の入力（`Input`）は `SstpSend`／`SstpNotify` に「頼んだ者」の値（MCP か post か・`nobreak`・`notranslate`・`Tag`）を 1 つ持たせ、腕は 1 つのまま。MCP の殻の腕は今の値を詰めるだけ。列・完了の帳簿・`OnHostComplete` の組み立ては新しいファイル。

- 良い所: 判断（受け付け・掃除・置き換え・列）が運行表の 1 か所に在り、`sstp-receive` は「頼んだ者」を 1 つ足すだけ。返事の有無は殻で分かれる。
- 悪い所: 運行表のテストの入力の組み立てに欄が増える（補助の関数で吸える）。設計で「頼んだ者」の型をきちんと決める必要がある。

### 列と完了の持ち方（どの案でも要る決め）

| 論点 | 選べる形 |
|---|---|
| `OnHostComplete` の往復の扱い（4.3 の山） | ⒜ 殻が一括の結果を「最後の 1 つ」でなく種類ごとに持てるようにする。⒝ `OnHostComplete` は割り込みの一括に入れず、kanade が自分の受け箱へ「次に送る」メッセージを置いて、次の番で 1 本ずつ送る（順は受け箱が守る）。⒞ `OnHostComplete` を NOTIFY で送る（host-protocol 6.1 は許すが、応答の台本が無くなるので要件 9.9・9.10 を変えることになる） |
| 列の置き場 | 運行表の `State` に持つ（純粋な `step` で決定論の試験が書ける＝要件 13.5 に合う）／殻に持つ（試験は殻の結合になる） |
| `Tag` 付きのトークの見分け | 枠（`ActiveTalk`）に post の控えを持たせる／番号と `Tag` の表を別に持つ |

## 6. 規模と危うさ

- **規模: L（1〜2 週間）。** 受け側と問い合わせは S（呼ぶだけ）。post の入口の広げ方は M。列・完了の知らせ・終了との前後は、殻の「最後の往復だけ入れ直す」形に手を入れるか避けるかの設計を含み、運行表の檻（決定論の試験）が多い。brief の見立て「8〜11 タスク」と合う。
- **危うさ: 中〜高。** 新しい技術は無い。危ういのは順の約束で、4.3 の山（1 つの一括に往復が 2 つ）と 4.5（始まった時点）を取り違えると、応答の台本を失うか、`OnHostComplete` が 2 つ出る・1 つも出ない、になる。MCP の動きは実機の檻（`emo2_mcp_real_run.rs`）で固定されているので、壊せば気付ける。

## 7. 要件討議へ持っていく論点

要件の未決事項（Q1〜Q16）に、調べて分かったことを足す。新しい論点は G で始める。

1. **Q2（終わった時点）**: 今の `TalkDone` の意味（占有の終わり・バルーンを待たない・選択肢の待ちは未完・中断でも空く）で書ける。`\x` は今は無いので、本 spec では試せない（申し送り）。
2. **Q8（大文字小文字）**: 食い違い無し。どの入口も `parse_dotted` で半角の英字を畳む。全角の英字は畳まないままでよいかだけ確かめる。
3. **Q7（204 と `interrupted` の分かれ目）**: 翻訳は同じメッセージの処理の中で済むので、「翻訳を待つ間に置き換えられた」は起きない。分かれ目は「再生の開始を出したか」で足りる。再生の層が最初の合図を配る前（`Armed`）に置き換えられた場合を kanade は見分けられない（古いトークの知らせは届かない）ので、それも `interrupted` になる。
4. **Q4・Q15（起動・終了との前後）**: 「始まった」を保留の時点にするか握手の時点にするか（4.5）。起動の挨拶の終わりは 2 通り在り（2.1）、`BootVersion{talk: None}` の間はまだ普段の状態でない＝列の先頭を出せるのは `Steady` に入ってから。
5. **Q6（`OnBalloonBreak` と `OnHostComplete` の順）**: 順そのものより、2 本の往復の応答の台本を両方生かすかどうかが効く（4.4）。`OnBalloonBreak` を送らない場面（終了の保留など）でも `OnHostComplete` は出す。
6. **Q9（読み取りだけの走り）**: `WriteOutcome::Withheld` で見分けられる（`kvs.rs:25-26`）。MCP は専用の文で断っている（`mcp/set_property.rs:130-139`）。
7. **G1: `setproperty` の書く層。** 台本の `\![set,property]` と同じ `Ghost` の層にするか。要件 2.2「同じ 1 つの判定」は判定の話で、層は書いていない。
8. **G2: 書式の読めない名前の `getproperty`。** 今の読みの口は「無い」と同じに扱う（＝204）。400 にするなら受け側で先に `parse_dotted` をかける。
9. **G3: 要件 11.2（`\![raise]` に `internal,raise`）。** 台本の `\![raise]` が今は無い。要件から外して申し送るか、「`\![raise]` が入った時に満たす」と書き直すか。出どころ（`StartTalk::origin`）は再生の層まで運ばれているので、後の spec が読める。
10. **G4: `notranslate`。** 今は道が無い（新しく作る）。MCP の `sakurascript` には足さない（境界の外）ことを確かめる。
11. **G5: `OnHostComplete` の往復の形（4.3 の山）。** 5 の表の ⒜⒝⒞。⒞ は要件 9.9・9.10 を変える。
12. **G6: `Tag`・結果の `Status` の席。** `ShioriCall` と共有の組み立てに「追加のヘッダ」の席を足す。host-protocol 6.2 の例は `ID` の後に `Tag`・`Status` を置く。今の組み立ては `Status` を `ID` の前に書く（`shiori3.rs:134-140`）。並びをどこまで例に合わせるか（host-protocol 2.2 が求めるのは「`SecurityLevel` は `ID` より前」だけ）。
13. **G7: `OnHostComplete` を NOTIFY の post で起こせてしまう（Q12）。** 制限を置かないなら、SHIORI は自分で偽の完了を作れる（害は自分に返るだけ）。送ってよい名前の表との関係（`EventId::Sstp` は表を通らない）。
14. **G8: 応答の台本の `SecurityLevel`。** SHIORI の応答が `SecurityLevel: external` を返すと、台本は外部扱いへ下がる（`translate.rs:302-306`・`talk_origin`）。post の NOTIFY・`OnHostComplete` の応答にも同じ下げを効かせる（今の仕組みのまま）でよいか。
15. **G9: 受け付けない時の MCP との差。** 今の `on_send`／`on_notify` は受け付けないとき黙って何もしない（`debug!` だけ）。post は `nobreak` なら列へ・`Tag` 付きなら 204、と分かれる。「MCP と同じ入口」と言いつつ、ここは post だけの動きになる。

## 8. 設計へ持ち越す調べ物

- 殻の一括の結果を種類ごとに持つ形（5 の ⒜）にした場合の、既存の殻のテスト（`actor_*_tests.rs`）への効き。
- 切り替えの相（`schedule/change.rs`）で、送り出しの台詞の前後に `OnHostComplete` を並べられる所。強制終了（`force_quit`）で `OnClose` の NOTIFY の前に並べる形。
- 配送の側（`areka-ghost` の dispatcher）が古いトークを閉じる順と、kanade が `interrupted` を出す時の前後（要件 10.2 は再生を待たせないことだけを求める）。
- `shiori4_host::protocol` の `Headers` が `Reference*` を番号順に取り出せるか・欠番の扱い（`KanadeMsg` の `references` は欠番を空文字列で詰める決まり）。上流の関数を読んで確かめる。
- ゴーストの切り替え・読み直しで kanade と受け側が作り直されるか（要件 10.5 を構造で満たせるか）。
- `sakura-time-critical`・`sstp-receive` への申し送りの文（`\t` の中でも割り込める・`\x` の待ちと列・SSTP の `nobreak` が同じ列に乗る）。

## 9. 要件討議の結果（2026-12-03）

- 7 の論点のうち、Q 番号と G1・G2・G3・G7 は要件の「確定事項」で決まった。G3 のとおり要件 11.2 は外したので、要件 11 の番号は 1 つずつ詰まっている（この文書の「11.2」は外す前の番号）。
- 設計へ回したもの: G5（`OnHostComplete` の往復の形）・G6（`Tag`・`Status` の席）・G8（応答の `SecurityLevel` の下げ＝今の仕組みのまま）・G9（受け付けない時の MCP との差）・5 の入口の案 A〜C・4.5（始まった時点）・4.1（結線）。

## 10. 設計の調べと決め（2026-12-03）

> 設計の段（`/kiro-spec-design`）で足した。調べ方は「今ある仕組みへの足し込み」の軽い調べに、殻と運行表の読み込みを足したもの。外の新しい依存は無い。使った手引きは `kiro-spec-design` の規則（設計の原則・軽い調べ・まとめ直し・レビューの関門）だけで、ほかの領域のスキルは要らなかった。

### 10.1 まとめ

- **Feature**: `shiori4-host-requests`
- **Discovery Scope**: Extension（今ある受け側の口・運行表・共有の組み立てへ足す）
- **Key Findings**:
  - 殻の「最後の往復の答えだけ入れ直す」は変えずに済む。完了の知らせを「ほかの往復が尽きた一括にだけ 1 本足す」と決めれば、1 つの依頼の処理の中で、どの答えも失わずに順に送れる。
  - 「切られた」は腕ごとに拾わなくてよい。`step` の入口で再生中の控えを取り出し、出口で枠と見比べれば、どの置き換えの道も 1 か所で拾える。
  - `Tag`・結果の `Status` の席は、`areka-shiori-client` の `RequestHeaders`（「後続の spec は欄を足す」と書いてある入れ物）に汎用の行の列を足せば足りる。`ShioriCall` の形は変えない。

### 10.2 上流 `shiori4_host::protocol` の面（0.1.1・`C:\home\maz\git\shiori4\shiori4\src\protocol.rs`）

- `Headers::parse(&str)`: CRLF・LF のどちらでも読む。空行と `:` の無い行は無視。値は `:` の後の先頭の空白だけを除く。
- `Headers::get(name)`: 名前は大文字小文字を区別しない。同じ名前が複数なら最初のもの。値が空の行は `Some("")`（＝空の `Tag` は「在る」と読める）。
- `Headers::reference(n)`: `Reference{n}` を `get` で引くだけ。番号順に並べて返す口は無い。全部を取るには `Headers::iter()`（出た順の `(名前, 値)`）を回して自分で番号を読む。欠番の扱いは決めていない。
- 定数: host-protocol 第 8 章の表のとおり（`ID_GETPROPERTY`・`HEADER_TAG`・`COMMAND_SEND`・`OPTION_NOBREAK`・`OUTCOME_COMPLETED` ほか）。
- `getproperty_response(Option<&str>) -> ShioriResponse`: `Some` は 200＋`Value`（CR・LF を除く）、`None` は 204。
- `rejection_response(Option<&str>) -> ShioriResponse`: 400。`Some` なら `Reason` を付ける。
- `host_complete(post, sender, status, refs, reason) -> Option<String>`: post の原文から `Tag` と `Command` を引き継ぎ、`Sender`・`SenderType: internal`・`SecurityLevel: local`・`SecurityOrigin: null`・`ID`・`Tag`・`Status`・`Reference0..`・`Reason` の並びでヘッダ部分の全文を作る。`Tag` が無ければ `None`。
- `HeaderWriter::push`: 値の CR・LF を取り除く。
- `Headers::parse` は `str::lines()` で切るので、行の途中に残った CR 単独は値に残る。

### 10.3 決め

#### 決め 1: `OnHostComplete` の往復は、ほかの往復が尽きた一括に 1 本ずつ足す（G5）

- **背景**: 殻は一括の最後の往復の答えだけを入れ直す。割り込みの一括に翻訳の往復と `OnHostComplete` の往復を並べると、片方の答えを失う（4.3）。利用者の中断でも `OnBalloonBreak` と並ぶ（4.4）。
- **比べた案**:
  1. 殻が一括の結果を種類ごとに持つ — 殻の繰り返しと、運行表の「応答の入力は 1 つ」の前提（応答待ちの控え・元のイベントの控え）を全部作り直すことになる。
  2. kanade が自分の受け箱へ「次に送る」を置く — メッセージをまたぐので、先に受け箱に居た終了の要求が先に処理され、`OnClose` より後に完了が出うる。順を守るには結局、状態に控えを持って終了の所で先に出す仕組みが要る。
  3. `OnHostComplete` を NOTIFY で送る — 応答の台本が無くなり、要件 9.9・9.10 を変える。
  4. 運行表の状態に完了の控えを持ち、`step` の出口で「一括に往復が無いときだけ 1 本足す」。
- **採った形**: 4。1 つの依頼の処理は往復の無い一括で終わるので、控えは同じ依頼の処理の中で必ず空になる。終了・切り替えの始まりでは、最初の往復の前へ全部並べる（答えは殻が捨てる＝要件 10.6 のとおり）。
- **根拠**: 殻の形と、運行表の「一括の往復の答えは 1 つ」の前提をどちらも保つ。順は純粋な `step` の列で試せる。メッセージをまたがないので、後回しにして順をごまかす形にならない。
- **引き換え**: 完了の知らせは、同じ依頼の処理の中のほかの往復（翻訳・`OnBalloonBreak` とその応答の翻訳）の後になる。host-protocol は時刻を決めておらず、決まった順（要件 10.1）は保つ。
- **確かめること**: 依頼の処理の始まりで完了の控えが空であること（殻の「最初の一括の往復の写し」に紛れない）。

#### 決め 2: 「切られた」は `step` の入口と出口の見比べで決める

- **背景**: 枠を書き換える所は `start_talk` の呼び手の全部と、相の遷移（終了・切り替え・強制終了・故障）。置き換えられたトークの `TalkDone` は kanade に届かない（2.1）。
- **比べた案**: `start_talk` と各遷移に手を入れる／枠（`ActiveTalk`）に post の控えを持たせて書き換えの所で拾う／入口で控えを取り出し、出口で今の枠の番号と見比べる。
- **採った形**: 見比べ。入力がそのトークの `TalkDone`（`Ended`・`Quit`）なら `completed`、枠の番号が違えば `interrupted`。
- **根拠**: 拾い漏れが構造で起きない（新しい置き換えの道が足されても同じ規則に掛かる）。`steady.rs`・`boot.rs`・`close.rs`・`change.rs` に触らない。
- **引き換え**: 再生の層では最後まで流れたが、`TalkDone` が届く前に枠が置き換えられたトークは `interrupted` になる。

#### 決め 3: 「終了・切り替えが始まった」は握手の往復を出す時（4.5）

- **比べた案**: 要求を控えた時（`pending_close`・`pending_change`）／握手を始める時（生きている相から出る時）。
- **採った形**: 握手を始める時。
- **根拠**: 控えた切り替えは取りやめになりうる（終了の要求が勝つ・台本の `\-` が勝つ）。控えた時に列を捨てると、起きなかった切り替えのために台本を失う。握手の一括の先頭へ完了を並べる形は、殻が答えを捨てる性質とそのまま合う。
- **引き換え**: 控えの間に来た `nobreak` の SEND は列へ入り、握手の始まりで 204 になる。

#### 決め 4: 入口は案 C（メッセージは別・運行表の腕は 1 つ・「頼んだ者」を値で運ぶ）

- **比べた案**: A（今のメッセージを広げる）・B（post 専用の腕を作る）・C。
- **採った形**: C。`KanadeMsg::HostPost`（返事なし）を足し、運行表の入力は `SstpSend`／`SstpNotify` に `SstpAsk`（出どころ・送り手・strict・`nobreak`・`notranslate`・控え）を持たせる。出どころは `EventId::Sstp` と `ScriptSource::SstpSend` に載せる（`EventId::Translate` が出どころを抱える先例と同じ形）。
- **根拠**: 受け付け・掃除・置き換えの判断が 1 か所に残り、CR・LF の取り除きや選択肢の帳簿の掃除が 2 か所で食い違わない。`sstp-receive` は値を 1 つ足すだけになる。受け付けない時の MCP との差（G9）は、値（`nobreak`・控え）から出る。
- **引き換え**: `Input::SstpSend`／`SstpNotify`・`EventId::Sstp`・`ScriptSource::SstpSend` を組む既存のテストに引数が増える。MCP の値を詰める補助の関数で吸う。

#### 決め 5: `Tag`・結果の `Status` は `RequestHeaders::extra` で運ぶ（G6）

- **比べた案**: `ShioriCall` に欄を足す（本番 44 か所・テスト 127 か所の組み立てに効く）／`ShioriCall` の状態の `Status` の席に結果の番号を入れる（`ExecutionStatus` に逐語の値の形を足すことになり、状態の語彙の型に別の意味が混ざる）／`EventId` の新しい種類に追加のヘッダを持たせ、線では `RequestHeaders` の汎用の行として書く。
- **採った形**: 3 つ目。`EventId::HostComplete(Vec<(String, String)>)` と `RequestHeaders::extra`。行は `ID` の直後に書く。
- **根拠**: 並びが host-protocol 6.2 の例と同じになる。状態の `Status` の席は空の集合のままなので、「ベースウェアの状態の `Status` を付けない」が構造で守られる。v4 だけの語は線の組み立てに入らない（汎用の行）。
- **引き換え**: kanade が `OnHostComplete`・`Tag`・`Status`・`completed`・`interrupted` の綴りを定数で持つ（kanade は `shiori4_host` を引けない）。綴りは `areka-ghost` の試験で上流の定数と照らす。

#### 決め 6: 上流の `host_complete` は使わない（作るか借りるか）

- **借りるもの**: `Headers`（解析）・定数・`getproperty_response`・`rejection_response`。`areka-shiori-client` が `host_protocol` の名で公開し直す（`Cargo.lock` は変わらない）。
- **借りないもの**: `host_complete`。要件 11.4 は「ほかの要求と同じ共有の組み立て」を求める。`host_complete` はヘッダ部分の全文を別の並びで作り、post の原文を要る。kanade は原文を持たない（解析済みの値だけを受ける）。
- **作るもの**: 待ちの列・完了の帳簿・出口の規則。同じ働きの物は areka にも上流にも無い。

#### 決め 7: 列の台本の翻訳は、再生の直前に通す

- **比べた案**: 列へ入れた時に翻訳しておく／取り出した時に翻訳する。
- **採った形**: 取り出した時。
- **根拠**: 翻訳の手前の環境変数の展開は「再生を始める時点の値」で行うのが今の決まり（台本を組む時点で値を決める流れ）。列で待つ間に値が変わりうる。`OnTranslate` の `Status` も再生を始める時点の状態から導く。

#### 決め 8: 応答の `SecurityLevel` の下げは今の仕組みのまま（G8）

- 割り込む応答は今の `talk_origin::stamp`。列へ入る応答は、腕が同じ式（基本の出どころを応答のレベルで下げる）で下げた値を列の台本に持たせる。翻訳の応答による下げは `translate::on_done` の今の道を通る。

### 10.4 まとめ直し（3 つの見方）

- **広く見る**: 「待つ台本」3 種（`nobreak` の SEND・`nobreak` の NOTIFY の応答・`OnHostComplete` の応答）は、「始めるのに要る物をそろえた台本 1 つ」の同じ形。列は誰が入れたかを見ない。入口ごとの違いは `SstpAsk` 1 つ。
- **作るか借りるか**: 決め 6。
- **削る**: 断る `NOTIFY` の名前の表・`Reason: forbidden` の完了を作る道・列の上限・`OnHostComplete` を NOTIFY で送る切り替え・殻の作り直し、は作らない。受け側は名前の表も許可の表も持たない。

### 10.5 危うさと手当て

- **1 つの一括に答えを使う往復が 2 つ並ぶ** — 規則 ⑶⑷ は「一括に往復が無いとき」だけ動く。筋書きの試験で一括の中身を見る。
- **完了が 2 つ出る・1 つも出ない** — 控えが結果になる所を、腕・規則 ⑴・規則 ⑵ の 3 か所に限り、筋書きの全部で `Tag` ごとの数を数える。
- **MCP の動きが変わる** — MCP の頼みは `nobreak`・`notranslate`・控えを持たないので新しい枝へ入らない。出どころの値は今の定数のまま。実機の檻 `emo2_mcp_real_run.rs` は変えない。
- **列が空のときに今の筋書きが変わる** — 列も控えも空なら出口の規則は何も変えない、を試験で固定する。
- **既存のテストの組み立ての引数が増える** — 補助の関数で吸う。`EventId::Sstp(_)` の照合は `EventId::Sstp(_, _)` へ機械的に直す。
- **`runtime.rs`（860 行）・`actor.rs`（873 行）・`events.rs`（941 行）** — 足すのは数行。中身は新しい兄弟ファイル。

### 10.6 設計討議へ持っていく論点

`design.md` の末尾「未決事項」の 14 件（仮の決めつき）。

## 11. 設計討議の結果（2026-12-03）

- design.md の「確定事項」1〜17 を開発者が一括で承認した。
- 下書きから改めた所は 1 つ: 台詞の切れ目を待つ操作（`AwaitTalkGap`）と列は、操作が先。呼び手はゴーストの切り替え（`areka-runtime` の `frame/switch.rs`）・再読み込み（`areka-session` の `reload.rs`）・シェルやバルーンの切り替え（`shell_balloon_switch.rs`）で、どれも利用者の操作。列に上限が無いので、列が先だと利用者の操作が SHIORI 次第で止まる。
- 設計の検証の指摘 3 件: 課題 1 は規則 ⑵′ と終了の上限の試験、課題 2 は受け側の `close`、課題 3 は境界の文の直し（kanade は今も `areka-shiori-client` を `shiori/real.rs` で引いている）で閉じた。
- 要件に 1 行足した: 4.9（`Reference*` の番号は 0〜999）。番号の位置へ置いて欠番を空で埋める形なので、番号の天井が要る。
- 実装で確かめる項: `talk_gap` の待ちの控えを規則 ⑶ の条件に読む形・`Kvs::set` が読めない名前を `Refused` で返すこと・読み直しで kanade の `State` が作り直されること（要件 10.5）。

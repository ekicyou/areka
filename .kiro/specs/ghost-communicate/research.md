# ギャップ分析: ghost-communicate

- 調べた日: 2026-12-23（作業木 `3a8546e`。ソースは `main` の `e501787` と同じ）
- 入力: `requirements.md`（8 要件・仮の決め 12・未承認）、`brief.md`、steering（product・tech・structure は該当する行だけ、roadmap は 118〜140 行と該当行）、同じウェーブで `main` に入った 8 本の spec の設計（4 章）
- 方法: コードと検体の辞書を読み、ukadoc を MCP で引いた。**Linux なので、Windows の組み立て・テスト・SSP の測りはしていない。**この文書の「見込み」は、動かして確かめていない事を指す。
- パスの省略: `client/`＝`crates/areka-shiori-client/src/`、`kanade/`＝`crates/areka-kanade/src/`、`session/`＝`crates/areka-session/src/`

## 1. 要約

- **相手へ届ける口・返事の再生・交代モードの返事の列は、もう在る。** `OtherGhostEvent` に送り手の名前を付けて送れば、受け手の受け付けの判断、返事での置き換え、待ち行列の先頭側への割り込みが `\![raiseother]` と同じに働く。
- **宛先を運ぶ道は、読み取りから席まで全部が無い。** 応答の `Reference*` は `client/shiori3.rs` で捨てられ、`ValueReply`・`ShioriOutcome::Value`・トークの控え・`KanadeNotice` のどれにも入れ物が無い。
- **「再生し終えた」を正しく見分けられるのは kanade だけである。** 席へ届く `OtherGhostCue::Ended` は、置き換えでも同じ形で来る。
- **`otherghostname` を起動の途中で送るには、起こす前に顔ぶれを渡す必要がある。** 顔ぶれを知るのは UI のスレッド、起動の並びを進めるのは kanade のスレッドである。送る位置は、文字コードが決まる `username` の照会より後でないと、日本語の名前が化ける見込み。
- **要件には、書いたままでは満たせない所と、読み方が 2 通りある所がある**（6 章に 9 件）。

## 2. 要件の記述の確かめ

| 記述 | 結果 | 根拠 |
|---|---|---|
| 応答の `Reference0` 以降を捨てている | 正しい | `client/shiori3.rs:341-367` が読むのは値・`ErrorLevel`・`ErrorDescription`・`SecurityLevel` だけ |
| SHIORI/3.0 と SHIORI4 は読み手を分け合い、2.x は別 | **一部違う** | v4 は `client/shiori4.rs:39` で `read_header_fields` を呼ぶ。2.x も `client/shiori2.rs:179` の `parse_response_with` から**同じ関数を通り**、後から 3 つの欄を `None` に戻している。`Reference*` の欄を足すと 2.x でも読めてしまうので、同じ所で消す（要件 7.1） |
| `other_ghost_target.rs` はゴースト名で引く | 正しい | `session/other_ghost_target.rs:49-66`。同じ名前の決め（表示中の席、無ければ起きた順の先頭）も在る |
| `\![raiseother]` は受け手が話していても待たせない | 正しい | `drop_reason` は `Steady` なら通す（`kanade/schedule/change.rs:108`）。返事は `value_replaces_active_talk` で置き換える |
| areka は FMO を作っていない | 正しい | `crates/` に FMO を読み書きする行は 0 件。在るのは `--fmo-name` を「受け取るが対応しない」とする 1 行だけ（`crates/areka/src/cli/parse.rs:99`） |
| `SenderWord::Communicate` が在る | 正しい。使う所は無い | `crates/areka-talk/src/origin.rs:73,85` |
| `Surface` と `Age` は、正典の要求の一覧に無い | 正しい | ukadoc の `request` の頁。`Surface` は SSTP の頁にだけ在る |
| 起動のとき `otherghostname` は `capability` の後 | 正しい | `.kiro/specs/completed/ghost-call/research.md` 215 行 |
| クローディアは `otherghostname` だけでは話しかけない | 辞書の字のとおりなら正しい | `yaya_tmpl_util.dic` 246〜261 行。`SHIORI3FW.RefreshFMOTable` が在れば `ghostexlist` を見ない。紺野ややめも同じ |
| ポストから始めた会話はクローディアの返事で終わる（8.4） | 辞書の字のとおりなら正しい見込み | ポスト「こんにちは、Claudiaさん。」→ クローディア「ごきげんよう、ポスト。」（宛先あり）→ ポスト（`＊「　ポスト　狛犬`・宛先あり）→ クローディア「何かおっしゃいまして？」（宛先なし）。`OnCommunicate` は 3 回。里々の点数の付け方は確かめていない |

brief の「`ALLOWED_EVENT_IDS` に `OnCommunicate` の行が要る」は、ゴーストからの分では当たらない。`EventId::OtherGhost` は許可の表を引かない（`kanade/actor.rs:807`）。`otherghostname` は、送り方によって要る（7.4 節の 5-a では要る。5-b でも `EventId::Static` で送るなら要る）。

## 3. 今の姿

### 3.1 応答の値が kanade に届くまで

`parse_response_with` → `ParsedResponse` → `map_get_reply` → `ValueReply { value, security_level }`（`client/request_headers.rs:44`）→ `handle_call` → `ShioriOutcome::Value(String, SecurityLevel)`（`kanade/shiori/real.rs:348`・`kanade/msg.rs:538`）→ `Input::ShioriReply` → `step`。

- **204 では、`map_get_result` が値ごと捨てて `Ok(None)` を返す**（`client/client.rs:470`）。応答に `Reference0` が在っても kanade は知らない。`Value` の行が無い 200 も同じ。
- `ShioriOutcome::Value(` を書く行は、本番 28・テスト 143。`Input::ShioriReply {` は本番 29・テスト 134。組の形を変えると、ほとんどのテストのファイルに触る。
- `OnTranslate` と資源の照会は、別の往復で終わり、台詞の応答として `step` に入らない（`kanade/actor_translate.rs`・`kanade/actor_resources.rs`）。起動の `username` は `step` に入るが、再生を始めない。要件 1.3 は「再生の開始に付ける」作りにすれば満たせる。

### 3.2 台本の終わり方

`TalkEndReason` は `Ended`・`Quit`（`\-`）・`Interrupted` の 3 値で、kanade の `on_talk_done`（`kanade/schedule/mod.rs:577`）が今のトークの番号と突き合わせる。

| 終わり方 | kanade に届くもの | 席に届く `OtherGhostCue::Ended` |
|---|---|---|
| 最後まで再生した | `Ended` | 来る |
| `\-` に着いた | `Quit` | 来る |
| 利用者の中断 | `Interrupted`＋`user_break_talk` の控え | 来る（`was_broken` が真） |
| 選択肢の時間切れ・終了や切り替えの要求で選択肢の待ちを解いた | `Interrupted`（控えなし） | 来る（`was_broken` は偽） |
| 別の台本で置き換えた | 届かない。行き違いで古い `Ended` が届くと `talk_done_stale` で捨てる | 来る（`was_broken` は偽） |
| 交代モードの待ち行列から捨てた | `Interrupted` | 来ない（始まっていない） |

- `OtherGhostCue::Ended` は受け口が落ちるときに送られる（`crates/areka-runtime/src/other_ghost_cue.rs:144`）。終わりの種類は持たないので、**上の表の 1 行目と 4・5 行目を見分けられない**。
- 選択肢のある台本は、選ばれるか時間切れになるまで待ち、`Ended` では終わらない。選ばれると次の台本に置き換わる。
- post の `Tag` の完了は、`Ended` と `Quit` の両方を「再生し終えた」と数える（`kanade/schedule/post_settle.rs:24-31`）。
- 窓に出した台本（翻訳の後）は `State::spoken` の `SpokenTalk::script` に残る（`kanade/schedule/talk_spoken.rs:50`）。要件 3.1 の Reference1 に使える。

### 3.3 相手へ届ける道

> 今の形: 交代モードの盤は `areka-interface/src/swap_board/board.rs`（`Board`・`admit`・`turn_due`）。

`OtherGhostEvent { id, references, method, from, level, reply }` を `send_kanade` で送る。`from` が `Some` のとき、次が今のまま働く。

- `Sender` が送り手の本体側名になる（`kanade/request_origin.rs:84`）。`SenderType` は `internal,raise` に固定なので、`internal,communicate` への分かれ目が要る。
- 返事の台本の送り手が `TalkSender::Ghost` になり（`kanade/schedule/other_ghost.rs:60`）、交代モードで返事の列に入る（`session/ghost_swap/board.rs:75`）。要件 4.3 に足す働きは無い。
- 受け付けられない席は `recipients`（`session/other_ghost_notice.rs:15`）で外れる。起動の台詞の途中は、呼ばれた席なら同じ関数で外れる。ふつうの起動の席は外れないが、台詞が返ってから少しすると kanade は `Steady` に入り、**起動の台詞の再生中でもイベントを受ける**（`kanade/schedule/boot.rs` の `BootVersion` の腕）。
- `sakura-time-critical` の設計は、`from` が `Some` のイベントを区間の間に断る（同 design の OtherGhostRefusal）。`OtherGhostEvent` を使えば、着地の順がどちらでも要件 4.4 を満たす。

今の形では運べないもの:

- `Surface` の見出し。`ID` の直後に足す仕組み `extra_headers` は在るが、値を返すのは `HostComplete` だけ（`kanade/msg.rs:499`）。
- **抜けた番号。**`clean_references`（`kanade/actor.rs:833`）は、欠番の印を `OnTranslate` の添字 1 でしか通さず、ほかでは空文字に置き換えて警告を出す。要件 3.2 のためには、ここに例外が要る。
- 会話の何回目か（要件 6.4）。

### 3.4 起きているゴーストの顔ぶれが変わる所

顔ぶれは `GhostSeats`（席ごとのセッション）と `GhostSeatIndex`（起きた順・`GhostSeatNames`）で決まる。

| 出来事 | 通る所 | 備考 |
|---|---|---|
| 1 体目の起動 | `crates/areka/src/main.rs:577` → `seat_session` → `put_session` | 起こした後に席ができる |
| 前回の並びの残り・検査用の 2 体目以降 | `crates/areka/src/seat_extra_boot.rs` → `boot_extra_seat` → `put_session` | 1 体ずつ続けて起こす。先の席はまだ起動中 |
| 呼び出し・交代モードの表示の切り替え | `session/ghost_call_progress.rs:194` → 同上 | |
| 切り替え・既定へ戻す・ゴーストの読み直し | `take_down`（`session/ghost_switch_boot.rs:304`）→ `reseat_session` → `put_session` | 間はセッションが無い。同じ席・同じ順 |
| SHIORI だけの読み直し | `rebuild_runtime_in_place`（`session/ghost_session_runtime.rs`） | 席は残る。ほかから見た顔ぶれは変わらない |
| 1 体の終了・故障 | `take_down_seat`（`session/seat_closing.rs:441`）→ `unseat` | `OnOtherGhostClosed` を送ってから `unseat` |
| 「すべて終了」・アプリの終わり | `take_down_seat`（`CloseScope::All`）・`take_seats_for_exit` | `OnOtherGhostClosed` を送らない |
| descript の読み直しで名前が変わる | `rewrite_seat_names`（`session/reload.rs:742`） | 席は同じで本体側名が変わりうる |

入りは `put_session`、出は `unseat`、名前は `rewrite_seat_names` の 3 か所にまとまっている。`property-catalog-lists` の設計も、`put_session`・`unseat`・`forget_session`・`take_down` に `settle` を置く。同じ所を触るので、後に着地する側が合わせる。

### 3.5 起動の台詞より前に NOTIFY を送れる所

`capability` が着地した後の並びは、`OnInitialize` → `capability`（相 `BootCapability`）→ `username`（`BootPrefetch`）→ 既定位置の照会 → 起動の根か `OnBoot` → `basewareversion` である。読み直しは、既定位置の照会の後に `basewareversion` へ進む。

- **文字コード**: 応答の `Charset` を採るのは GET だけで、最初の GET は `username` である（`doc/compat-architecture.md` 288 行）。UTF-8 と宣言していないゴーストでは、`username` より前の要求は Shift_JIS を名乗る。前の 2 件は中身が ASCII なので害が無いが、`otherghostname` には日本語の名前が入る。SSP の並び（`capability` の後・起動の台詞の前）は、`username` の後に置いても守られる。
- **失敗の扱い**: 殻が状態機械へ戻すのは、1 つの一括の最後の往復の結果だけである。`[NOTIFY otherghostname, GET 起動の根]` と並べると、前者の通信の失敗は後者の結果に隠れる。`shiori-capability-notify` はこの理由で相を足した。`ondestroy-on-exit` は並べる形を採り、途中の失敗を記録する働きを別に足す。
- **顔ぶれの渡し方**: kanade は起こされるとすぐに `Boot` を処理する。UI からの後追いの知らせは、起動の並びに間に合うとは限らない。

### 3.6 定常で NOTIFY を送る道

`KanadeMsg::RaiseEvent`（NOTIFY）は許可の表に在る名前だけを送り、定常以外と、終了・切り替えの保留中は捨てて積まない（`kanade/schedule/change.rs:88`）。要件 5.9 の「受けられるようになった時に 1 度送る」仕組みは無い。

### 3.7 サーフェスの番号

- UI には `EmoPresenter::current_surface_id`（`crates/areka-emo-present/src/presenter/read.rs:238`）が在り、隠れていれば `None`。席の表の `RuntimeWiring::presenter` から引ける。
- **台本の最後の `\s[…]` の直後は、古い番号を返しうる。**kanade の知らせを扱う相は、表示の指令を取り出す毎フレームの相より前に走る（`session/ghost_quit.rs:118`）。
- `currentghost-property-others` の設計は、台本の順で決まる今のサーフェスの表 `ShownSurfaces` を作る。隠れている側は `None`。これが先に着地していれば、要件 3.3 の「再生し終えた時点」の番号を取り違えずに引ける。
- 交代モードで隠すのは窓だけ（`WindowHidden`）で、サーフェスの番号は残る。

## 4. 同じウェーブの設計との突き合わせ

### 4.1 分け合う所

| spec | その設計の決め | 本 spec がすること |
|---|---|---|
| `key-press-event` | 許可の表を `kanade/schedule/events_allowed.rs` へ移し、後の spec は末尾に行を足す | `otherghostname` を足すならここへ。URL は網羅台帳の検査が拾う形で書く |
| `shiori-capability-notify` | 扱う見出しの表を `client/capability.rs` に置く。読む見出し・`extra` の見出しを足したら 1 行足す。`EventId` に欄を足したら突き合わせのテストに値を足す | 応答の `Reference` と要求の `Surface` を「載せない」で足す。応答の `Reference` は前方一致で読むため、ソースの文字の検査では見つからない。`ParsedResponse` に欄を足せばコンパイルが止まるので、忘れることは無い |
| 同上 | 2.x へ送らない名前を `client/shiori2.rs` の `route` に足す | 4.2 節のとおり、`OnCommunicate` は同じやり方にできない |
| `sakura-time-critical` | `from` が `Some` の `OtherGhostEvent` を断り、`OtherGhostOutcome::TimeCritical` を返す | `OtherGhostEvent` を使い、記録の理由に加える |
| `ondestroy-on-exit` | 新しいイベントの組み立てを `events_destroy.rs` に置く。`other_ghost_notify_unreadable` を `notify_reply_unreadable` に変える | 同じ置き方にする。記録の名前を当てにしない |
| `property-catalog-lists` | 終わったゴーストを `OnOtherGhostClosed` の**直前**に一覧から外す | `otherghostname` は `unseat` の後に送る。知らせを受けた台本が 2 つの一覧を比べても食い違わない |
| `makoto-dll-host` | 台詞は `OnTranslate` の後に MAKOTO を通る。`boot_wired` の引数を `BootParts` に束ねる | Reference1 は MAKOTO の後の台本になる。起動へ顔ぶれを渡す欄は `BootParts` の形に合わせる |
| `balloon-markers` | `Marker`・`MarkerSend` は同 spec の範囲外 | 本 spec が読み、同 spec の `TalkMeta::sstp` へ値を渡す（2026-12-23 に範囲へ足した） |
| `currentghost-property-others` | `ShownSurfaces` | 3.7 節 |

### 4.2 SHIORI/2.x へ送らない決まりの置き場所

`route` は要求の名前だけを見る。`OnCommunicate` を「送らない名前」に加えると、2.x のゴーストが自分の台本に書いた `\![raise,OnCommunicate]` と、MCP の `raise_event` で頼まれた `OnCommunicate` も届かなくなる。これは今の動きを変える。`otherghostname` も `\![notify,otherghostname]` で同じことが起きるが、そう書く台本はほとんど無い見込み。

避けるには、要求に「コミュニケートか」の印を付ける（資源の照会は `for_resource()` で同じことをしている）か、kanade へ相手の版を教える。版を知るのは `ShioriConnection` だけで、kanade の運行表は知らない。

## 5. 要件と今のものの対応

印: ◎＝在るものが使える、△＝在るものを広げる、×＝無い、？＝測りか決めが要る

| 要件 | 印 | 今のもの | 足りないもの |
|---|---|---|---|
| 1.1・1.2 | × | — | 応答の読み、宛先の入れ物、再生の開始への付与。すぐに始まらず待つ列へ入る返事（`nobreak` 付きの post など）は `Waiting` にも要る |
| 1.3 | ◎ | 往復が別 | — |
| 1.4・1.5・1.6 | △ | `by_name` | 本体側名で引く口。送り手を外す |
| 2.1・2.2 | × | `on_talk_done` | 再生し終えた時に席へ知らせる道 |
| 2.3・2.4 | ◎？ | 終わり方の 3 値 | `Quit` と選択肢の扱い（6 章） |
| 2.5・6.3 の 204 | × | `Ok(None)` | 204 の `Reference0` を運ぶ道（6 章） |
| 2.6・2.7 | ◎ | 送りは一方向 | — |
| 3.1・3.4・3.5 | △ | `OtherGhostEvent`・`SpokenTalk` | `internal,communicate` への分かれ目 |
| 3.2 | × | 欠番の印 | `clean_references` の例外、番号の上限 |
| 3.3 | △ | `extra_headers`・サーフェスの番号 | `OtherGhost` での見出し。隠れている側の書き方が未定 |
| 3.6・3.7 | ◎ | 返事の道 | — |
| 3.8 | × | Reference1 は欠番（`kanade/schedule/events.rs:858`） | コミュニケートのときだけ `communicate` |
| 3.9 | △ | `SpokenKinds`・`kinds_wire` | 1 つの印と並びの 2 番目 |
| 4.1〜4.5 | ◎ | 3.3 節 | 起動の台詞の途中（ふつうの起動）の断りだけ足す |
| 5.1 | × | `capability` の後の並び | 起動へ顔ぶれを渡す道、送る位置 |
| 5.2・5.6・5.7・5.10 | × | 3 か所の出入り口 | 送る働き。`withhold_event` は通さない |
| 5.3・5.4 | △ | 起きた順・本体側名・番号 | 組み立て |
| 5.8 | ◎ | NOTIFY の応答は読まない | — |
| 5.9 | × | — | 遅らせて送る仕組み |
| 6.1・6.2 | △ | `by_name`・`settle` の記録 | 文言と理由 |
| 6.4 | × | — | 何回目かを会話に沿って運ぶ欄 |
| 6.5 | ◎ | `clean_references` | — |
| 7.1 | △ | 2.x の道 | 4.2 節 |
| 7.2 | ◎ | v4 は同じ読み手と書き手 | — |
| 7.3〜7.5 | ◎ | — | 起動の並びのテストの期待値は変わる |
| 8.1・8.2 | △ | `session/other_ghost_round_trip_tests.rs`・`other_ghost_world_test_support.rs` | 2 体の偽の SHIORI で往復する土台は在る |
| 8.3・8.4 | ？ | — | Windows |

## 6. 要件に見つけた問題

1. **要件 6.3 のうち 204 の分は、今の型では書けない。**204 の応答の `Reference0` は `client/client.rs:470` で消える。記録するには `ValueReply` を 204 でも返す形に変えるか、読み取りの層で記録する。空の台本（200）の分は書ける。
2. **`\-` で終わる台本の扱いが決まっていない（2.1 と 2.4）。**最後まで再生しているので「再生し終える」の定義に当たるが、送り手はこの後終わる。`OnClose` の別れの台詞、切り替えの送り出しの台詞も同じで、要件 1.2 は「どのイベントへの応答からも」読むとしている。
3. **選択肢のある台本が、どの要件にも当たらない。**文字は全部出ていても、時間切れは `Interrupted`、選んだときは置き換えになる。2.3 は「利用者が中断」、2.4 の一覧にも時間切れは無い。
4. **要件 5.2 と 5.7 が、`OnOtherGhostClosed` を送らない終わり方で食い違う。**呼ばれて起動の台詞を終えないまま止まった席（`SeatEnd::CallBooting`）と「すべて終了」では、`OnOtherGhostClosed` を送らない。5.2 は送ると読め、5.7 は「送った後に」とだけ書く。
5. **要件 3.3 に、表示していない側の番号の書き方が無い。**5.3 には `-1` と在る。どちらも正典に無い areka の決め。
6. **要件 7.1 を名前だけで判断すると、7.3・7.4 の「今の動きを変えない」に反する**（4.2 節）。
7. **要件 5.2 は、descript の読み直しで本体側名が変わったときを書いていない。**
8. **要件 4.2 の「起動の台詞の途中」は、仮 4 の「`\![raiseother]` と同じ決まり」と食い違う。**ふつうの起動の台詞の再生中は、`\![raiseother]` は届いて台詞を置き換える（3.3 節）。
9. **冒頭の「brief の記述のうち違うもの」の「2.x は別の口で読む」は、正しくは「2.x も同じ関数を通り、後から欄を消す」**（2 章）。要件の結論は変わらない。

## 7. 進め方の案

### 7.1 宛先を kanade まで運ぶ

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| 1-a | `ShioriOutcome::Value` に 3 つ目の値を足す | 型で漏れなく届く | 171 行に触る。`actor.rs`・`steady.rs` は上限に近い |
| 1-b | 返事の往復の型に宛先を添え、殻が `step` の直前に `State` の欄へ置く。`step` の出口で再生の開始に付ける | 今の `match` に触らない。殻が `State` を書く先例は `helper_gone`（`kanade/actor.rs:402`）と `sync_online` | 付与を忘れてもコンパイルが通る。`actor.rs` に数行要る |
| 1-c | `Value` の 2 つ目を「レベルと宛先」の 1 つの型にまとめる | 1 回の変更で、後の `Marker`・`Age` も入る | 触る行は 1-a と同じ |

宛先は `ValueReply` に足す。読み手は「番号と値」の並びで持ち、**番号に上限を置く**。応答に `Reference4000000000` と書かれたとき、番号の数だけ場所を取ると、メモリを使い切る。

### 7.2 再生し終えたことを席へ伝える

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| 2-A | kanade が宛先をトークの番号つきで控え、今のトークの `Ended` で新しい `KanadeNotice` を送る | 終わり方を正しく知る所で決まる。置き換え・中断・故障が 1 か所で落ち、理由も記録できる | `KanadeNotice` に 1 種類増える（受けるのは `session/ghost_switch_notice.rs:142`） |
| 2-B | `SpokenTalk` に宛先を載せ、`OtherGhostCue::Ended` で送る | 新しい道が要らない | 置き換えと最後までの再生を見分けられない（3.2 節）。受け口の契約に終わり方を足すことになり、`areka-sakura`・`areka-ghost` まで広がる |
| 2-C | kanade から相手の kanade へ直に送る | UI を通らない | kanade は席も顔ぶれも知らない |

2-A では、席の側に新しいファイル（例 `session/communicate.rs`）を置き、受け手を引いて `OtherGhostEvent` を送る。

### 7.3 `OnCommunicate` の形

- 3-a: `OtherGhostEvent`・`OtherGhostId` に「種類」の欄を足す（`Raise` か、`Surface` と回数を持つ `Communicate`）。3.3 節の働きが全部そのまま使える。書いている所は本番 10・テスト 14 行。
- 3-b: `EventId` に新しい種類を足す。`\t` の断り・返事の列・エラー応答の写しを、もう 1 度書くことになる。

`OnTranslate` の `communicate` は、`EventId` の種類から決めれば、`\![raise,OnCommunicate]` を取り違えない。`balloon-communicatebox` は利用者の入力でも同じ語を付けるので、種類の判定を 1 つの関数にしておくと足しやすい。

### 7.4 `otherghostname`

**起動のとき**

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| 4-a | 起こす前に UI が顔ぶれを作り、起動の設定（`KanadeConfig`）へ入れる。`username` の応答の後、起動の根と同じ一括に並べる | 相が増えない | 通信の失敗が隠れる（3.5 節） |
| 4-b | 4-a と同じ渡し方で、相を 1 つ足す | `capability` と同じ形で失敗を扱える | `awaits_reply` などの直しと、起動の応答を順に渡すテスト 14 ファイルの直しが、`capability` に続いて 2 度目になる |

設定へ入れる所は、起動の入口 3 つ（`session/ghost_session.rs` の結線と倒れ先、`rebuild_runtime_in_place`）である。

**顔ぶれが変わったとき**

| 案 | 中身 | 良い所 | 悪い所 |
|---|---|---|---|
| 5-a | 席の側が `RaiseEvent` で送り、受けられなければ席の側が覚えて、`Steady`・`BootTalkEnded`・`ChangeCancelled` の知らせで送り直す | kanade に触らない | 相を推し量ることになる。送ってから捨てられるまでの行き違いを、返事を待って扱う必要がある |
| 5-b | 新しい `KanadeMsg` で最新の顔ぶれを渡し、kanade が「まだ送っていない最新の 1 つ」を持つ。定常で、一括に往復が無いときに送る | 相を知る所が決めるので行き違いが無い。何度変わっても最後の 1 つで済む。一括に往復が無いときだけ足す先例は `post_settle` の `send_next_completion` | `msg.rs`・`types.rs` に欄が増える。遅らせた分のサーフェスの番号は、渡した時のものになる |

どちらでも、送る前に「前に送った本体側名の並び」と比べれば、読み直しのように中身が同じときに送らずに済む。切り替えの間のセッションが無い時間に送ると、`emily4` は消えた名前を「終了した」と数えて台詞を予約する（`aya_systemex.dic` 298〜327 行）。`put_session` の後に 1 回だけ送れば起きない。

### 7.5 組み合わせ

| 組 | 中身 | 規模 | 危なさ |
|---|---|---|---|
| **広げる**（1-a・2-B・3-a・4-a・5-a） | 今の型と道を広げる | L | 高い。2-B が要件 2.4 を満たすには、再生の層の契約を変える |
| **新しく作る**（1-b・2-A・3-b・4-b・5-b） | コミュニケートの道を別に作る | L | 中。`\![raiseother]` と同じ決まりを 2 か所に持つ |
| **混ぜる**（1-b か 1-c・2-A・3-a・4-a か 4-b・5-b） | 届ける道は使い回し、宛先の控えと顔ぶれの知らせは新しいファイルに置く | M〜L（1 週間前後・13〜16 タスク） | 中。範囲は広いが、どれも先例の在る形 |

設計へは「混ぜる」を勧める。brief の見立て M（10〜15 タスク）の上の端に当たる。大きくなる見込みなら、`otherghostname` と `OnCommunicate` は互いのコードをほとんど使わないので、タスクの段で 2 つの塊に分けて進められる。

## 8. ファイルの行数

| ファイル | 今 | 見込み |
|---|---|---|
| `kanade/schedule/events.rs` | 1,000 | 足さない。`on_translate` の Reference1 は行数を変えずに直すか、組み立てを新しいファイルへ移す |
| `kanade/actor.rs` | 988 | `clean_references` の例外と、1-b の欄の受け渡しで 10 行ほど。上限に着くので、`clean_references` を別のファイルへ移すのが先になる |
| `kanade/schedule/steady.rs` | 935 | 触らずに済む見込み |
| `crates/areka-ghost/src/runtime.rs` | 891 | 設定へ入れる 1〜2 行。`makoto-dll-host` も 60 行まで足す |
| `kanade/schedule/mod.rs` | 823 | 10〜20 行 |
| ほかの触るファイル | 750 以下 | 余裕が在る |

`put_session` で送ると、席を据える既存のテストの多くで、偽の kanade に知らせが 1 件増える。直す数は数えていない。

## 9. 設計へ持ち越す調べ

どれも SSP か Windows が要り、まだ測っていない。骨組みが変わるのは 1 と 2 である。

1. 宛先のある台本に `\-` や選択肢が在るとき、中断したとき、別の台本に替えたときに、SSP が `OnCommunicate` を送るか。
2. 受け手が話している間に届いた `OnCommunicate` を、SSP が待たせるか。待たせるなら、要件 4.1 と、待つ列が要る。
3. SSP が送る `OnCommunicate` の見出し全部（`Sender`・`SenderType`・`Surface`・`Age`）と、隠れている側の番号。
4. `otherghostname` を送るきっかけ、`-1` の書き方、ほかに誰も居ないときに送るか。
5. 本体側名が同じ 2 体が居るときの宛先。
6. `otherghosttalk` が `after` の受け手への `OnOtherGhostTalk` と、同じ相手への `OnCommunicate` の前後。areka では `OnOtherGhostTalk` が先に届く見込みで、その返事は `OnCommunicate` の返事に置き換わる。
7. YAYA の `READFMO` が、FMO の無いときに空の文字列を返すこと（仮 1 の前提）。

## 10. 決めが要ること

要件の話し合い・設計の話し合いへ渡す。推奨は案であり、決めではない。設計で決めるのは 6（置き場所だけ）・8・9・10・11・12・14、ほかは要件の話し合いで決めた。

**要件の話し合いの結果（2026-12-23）**: 1・2・3・4・5・6・7・13・15・16 は推奨どおり（13 は載せない、15 は待つ列に入る返事まで含める）。結果は `requirements.md` の「決めたこと」に在る。

1. **`\-` で終わる台本・別れの台詞・送り出しの台詞の宛先へ送るか**（6 章の 2）。推奨: 最後まで再生したなら送る。post の完了の数え方とそろう。
2. **選択肢のある台本の宛先**（6 章の 3）。推奨: 送らない。要件 2.4 に「選択肢の時間切れ」を足す。
3. **204 に付いた宛先の記録**（6 章の 1）。推奨: 要件 6.3 から 204 を外す。台本が無い応答の宛先に困る作者は少ない。
4. **`OnOtherGhostClosed` を送らない終わり方での `otherghostname`**（6 章の 4）。推奨: 呼ばれた席が途中で止まったときは送る。「すべて終了」とアプリの終わりでは送らない。
5. **`Surface` の、隠れている側の番号**（6 章の 5）。推奨: `-1`。
6. **2.x へ送らない判断の置き場所**（6 章の 6）。推奨: 要求に印を付け、台本や MCP が名前を書いた分は今のまま通す。
7. **本体側名が変わったときの `otherghostname`**（6 章の 7）。推奨: 顔ぶれの変化に数える。
8. **応答の `Reference` の番号の上限**（7.1 節）。推奨: 置く。値は設計で決める。超えた分は捨てて警告を残す。
9. **`otherghostname` の位置**（3.5 節）。推奨: `username` の応答の後。要件 5.1 は今の書き方のままでよい。
10. **宛先の運び方**（7.1 節の 1-b か 1-c）。1-b は触る行が少なく、1-c は後の `Marker`・`MarkerSend` に広げやすい。
11. **起動のときに相を足すか**（7.4 節の 4-a か 4-b）。`capability` の設計は、同じ理由で足す方を採った。
12. **遅らせた通知の持ち主**（7.4 節）。推奨: kanade（5-b）。
13. **`sakura.name` の無いゴースト**。席の本体側名は空文字になる。`otherghostname` に空の名前で載せるか、載せないかを決める。宛先に引かれることは無い（空の `Reference0` は宛先にしない）。
14. **サーフェスの番号の出どころ**。`ShownSurfaces` を待つか、今の `current_surface_id` で始めて「最後の `\s[…]` の直後は古い番号になりうる」と書くか。
15. **MCP の `raise_event` と SHIORI の post への応答の宛先**。要件 1.2 の字のとおりなら送る。`nobreak` で待つ列に入る返事まで含めるかを決める。
16. **ふつうの起動の台詞の途中の受け手へ送るか**（6 章の 8）。要件 4.2 のとおり断るなら、`\![raiseother]` に無い判断を足す。そろえるなら、要件 4.2 を「呼ばれて起動の台詞を終えていない席」に狭める。推奨: そろえる。
17. **`sstp.allowcommunicate` の読み取り**（要件 4.6）。受け手の descript の値を、席の側のどこで読むか。今は `crates/` に読む行が無い。

## 11. 設計の段で調べたこと（2026-12-23）

- 種類: 今の仕組みへの追加（Extension）。軽い調べ（`design-discovery-light.md`）で足りた。外の技術もクレートも足さない。
- 使った手引き: `kiro-spec-design` の 4 つの規則、`japanese-writing`。ukadoc は `OnOtherGhostTalk` の Reference2 の並びを引き直した（`break`・`communicate`・`sstp-send`・`owned`・`remote`・`notranslate`・`plugin-script`・`plugin-event`）。
- 突き合わせた設計: `main` に在る 7 本（`shiori-capability-notify`・`key-press-event`・`sakura-time-critical`・`ondestroy-on-exit`・`makoto-dll-host`・`property-catalog-lists`・`currentghost-property-others`）。`minute-hour-events`・`os-state-events`・`surface-restore-event`・`overlap-offscreen-events`・`dressup-change-events`・`timer-raise-directives`・`file-watch-directives`・`mcp-shiori-query` は、まだ設計が無い。

### 11.1 コードを読んで新しく分かったこと

| 分かったこと | 根拠 | 設計への効き |
|---|---|---|
| 再生の層は、受け口を落としてから `TalkDone` を送る | `crates/areka-sakura/src/drive.rs` の `settle_after_tick`（説明にも書いてある） | 喋り終えた知らせは、必ず `TalkDone` より先に席の線に在る。話し終えた知らせを捌く前に線を汲めば、9 章の 6 の前後を決められる |
| 席の線を汲む系は `Input` の段、kanade の知らせを捌く系は `Update` の段で走る | `session/other_ghost_line.rs` の `register`・`session/ghost_quit.rs` の `register_ghost_quit_phase` | 何もしないと、`OnCommunicate` が先、`OnOtherGhostTalk` が後になる巡が在る。9 章の 6 の「先に届く見込み」は、いつも成り立つわけではなかった |
| 止まった知らせは、降ろした後に同じ送り端から出る | `kanade/actor.rs` の `execute_batch`（`StopSelf`）・`kanade/actor_stop.rs` | 知らせを一括の先頭に置けば、送り手の席が消える前に捌ける |
| 結果を待つ控えは送り手の席に在り、席が消えると捨てられる | `session/other_ghost_line.rs` の `forget` | 別れの台詞の後の結果を記録できない。控えを World に置く |
| 切り替えの途中で、セッションの無い席が数フレーム残ることがある | `session/ghost_switch_between.rs` の `boot_or_hold` | その間に配ると、切り替え中のゴーストが一度消える。配るのを止める |
| `boot_runtime` は、ふつうの起動・切り替え・呼び出し・SHIORI だけの読み直しの全部が通る | `session/runtime_boot.rs`・`session/ghost_session_runtime.rs` | 7.4 節の「起動の入口 3 つ」は、ここ 1 つで足りる。倒れ先は 1 体目だけが通り、顔ぶれは空である |
| `boot_with_gate` の引数は 7 つで、clippy の上限に着いている | `crates/areka-ghost/src/runtime_gate.rs` | `makoto-dll-host` と同じ名前の束 `BootParts` にする |
| `GhostBootOptions` を直に組む所は 30 を超える | `grep` | 欄を足さない |
| 選択肢を選んだ後、返事が 204 だと、同じトークが終わりまで進む | `kanade/schedule/steady.rs` の `on_cascade_reply`（`ResolveChoice` だけを返す） | `TalkDone` だけを見ると、選択肢のある台本でも送ってしまう。`ChoiceWaiting` が届いた時に控えを捨てる |
| 元のイベントの控えは、値の掃除の前の Reference を写す | `kanade/schedule/translate.rs` の `note_last_round_trip` | 欠番の印（NUL）が `OnTranslate` の Reference3 に混ざる。控える時に空の値に替える |

### 11.2 まとめ直し（synthesis）

- **一般化**: 顔ぶれの変化は `otherghostname` だけでなく FMO も使うので、口（`ghost_lineup::changed`）を配り先から分けた。中身は今要る分だけにした。種類の語の判定は 1 つの関数（`translate_kind`）にし、利用者の入力の分を足せる形にした。
- **作るか、使うか**: 受け手の断り・返事での置き換え・交代モードの列・`\t` の断りは、`OtherGhostEvent` の今の道を使う。新しく作るのは、宛先の控えと顔ぶれの知らせだけである。
- **範囲の追加（2026-12-23）**: この章を書いた後に、開発者の決定で `Marker`・`MarkerSend` と SHIORI/2.x の相手が範囲に入った。`Marker` の入れ物は `design.md` の「MarkerShow」に在る。
- **減らしたもの**: `\![raiseother]` と共通の結果の控え、kanade に 2.x を教える欄は作らない。

### 11.3 決め

10 章の 6・8・9・10・11・12・14・17 は、`design.md` の「主な決め」で決めた。10 は、挙げてあった 1-b と 1-c のどちらでもなく、`ShioriOutcome` に種類を 1 つ足して殻で分ける形にした。1-b の「触る行が少ない」と、1-a の「型で気づける」の両方を取れる。

### 11.4 危なさ

- 起動の並びのテストを、`capability` に続いてもう一度直す。先に着地した側の共有の関数に足せば、直す所は減る。
- 決め 3 と 4 は SSP で測っていない。外れたときに直す所は、それぞれ `verdict` の表と、受け手の kanade の `on_event` に収めた。

# ギャップ分析: timer-raise-directives

- 日付: 2026-12-23
- 対象のコード: ブランチ `claude/kiro-start-timer-raise-directives`（`872f3b6`）
- 入力: `requirements.md`（分析のときは未承認。2026-12-23 に承認された）・`brief.md`・`product.md`・`tech.md`・`structure.md`・`roadmap.md` の「文書だけのウェーブの約束」と「分け合う所」
- 方法: コードと、`main` に入っている設計の読み取り、ukadoc の引き直し。Windows でのビルドとテスト、SSP での測りはしていない。実行して確かめる必要がある点には【未確認】と書く。

パスの省略: `kanade/`＝`crates/areka-kanade/src/`、`ghost/`＝`crates/areka-ghost/src/`、`runtime/`＝`crates/areka-runtime/src/`、`session/`＝`crates/areka-session/src/`、`areka/`＝`crates/areka/src/`。

## 1. 要約

- 時間なしの 4 つのタグの受け取りから送出までは揃っていて、そのまま使える。足りないのは、予約の表、時刻が来たことを知らせる仕組み、更新の後の引き継ぎの 3 つである。
- 自分宛てのイベントを予約したトークの番号つきで `KanadeMsg::ScriptRaise` に載せると、トークが替わった後は捨てられる（`kanade/schedule/script_raise.rs:29-34`）。番号を見ずに送る形が要る。
- 予約の表の置き場は、kanade・ゴーストごとの刻み役・UI スレッドの席の 3 つが候補になる。`\![reload,shiori]` でも kanade と刻み役は作り直されるので（`session/ghost_session_runtime.rs:78-214`）、前の 2 つでは引き継ぎの場面が増える。
- 要件には、今のコードと合わない所や、決めが足りない所がある。大きいのは、更新の読み直しを待つ間に 1 回だけの予約が消えること（2.8 と 6.4）、他ゴースト宛てのタグが終了の待ちの間も今は送られること（2.8）、返事待ちの回を飛ばす決めが `\![timerraise]` にしか無いこと（4.6）の 3 つである。
- 規模は M、危険は中。新しい外部の依存は要らない。

## 2. 今のコードの調べ

### 2.1 自分宛て: `\![raise]`・`\![notify]`

1. 受け口 `ScriptRaiseCueSink` が、名前で合図を拾う（`ghost/script_raise_sink.rs:33-61`）。
2. トークの番号と出どころは、トークが始まるときに `begin_talk` で受ける（同 `:129`）。`is_external_treated()` が真なら `SecurityLevel::External`、ほかは `Local` になる（同 `:71`）。
3. 名前が空か空白だけなら `warn!` で捨てる（同 `:77-91`）。名前か Reference に CR・LF・NUL があれば捨てる（同 `:94`。検査は `kanade/sstp.rs:43-52`）。
4. `KanadeMsg::ScriptRaise { id, references, method, talk_id, level }` を kanade の受信箱へ送る（同 `:106`。型は `kanade/msg.rs:413-423`）。
5. 運行表 `on_script_raise` が、次の順に止める（`kanade/schedule/script_raise.rs`）。
   - `:25` 定常以外、終了の保留中、切り替えの保留中（`drop_reason`・`kanade/schedule/change.rs:108-118`）。
   - `:29-34` 今のトークの番号が、頼みの番号と違う。今のトークが無ければ止めない。
   - `:35` 名前と Reference の検査。
6. `EventId::ScriptRaise(名前, 安全度)` で GET か NOTIFY を送る。`SenderType` は `internal,raise` で、安全度は `lowered_by` で下がる（`kanade/request_origin.rs:80-83`）。

**わかったこと**

- 5 の 2 番目の判定のため、予約したイベントには今の形を使えない（要件 2.3）。直し方は、`talk_id` を `Option` にして `None` なら照合しない、または予約用のメッセージを別に足す、の 2 つがある。前者は変更が少なく、`kanade/actor.rs` の分岐が増えない。どちらでも、時間なしのタグは今までどおり番号を渡す（要件 9.1）。
- 検査・札・空の返事・返事による置き換え・返事の安全度は、同じ道を通れば要件 2.1・2.4・2.5・7.2・7.3 を満たす。`\x` と選択肢の待ちの間に届いた返事も、今の `\![raise]` と同じに今のトークを置き換える。
- イベント名の長さの上限は、受け口にも kanade にも無い。`On` で始まるかも見ない。固定名の許可の表（`kanade/schedule/events.rs`・1,000 行ちょうど）に足す行は無い。
- 起動の挨拶の間も送れる。kanade は挨拶の開始と `basewareversion` の往復を 1 つのメッセージの処理で済ませ（`kanade/actor.rs:336-409`）、次のメッセージを読むときには定常に入っている（要件 1.8 と合う）。

### 2.2 他ゴースト宛て: `\![raiseother]`・`\![notifyother]`

1. 受け口 `OtherGhostCueSink` が合図を拾う（`runtime/other_ghost_cue.rs:158-159`）。断るのは、イベント名が空文字列のときだけである（同 `:94`）。
2. `OtherGhostCue::Send(OtherGhostSend { verb, targets, event, references, level, talk_id })` を席の線へ送り、`TickWaker::wake()` で UI を起こす（同 `:81-90`・`:103-112`）。
3. UI スレッドの入力の段で、席ごとに線を汲む（`session/other_ghost_line.rs:85-95`）。
4. `on_send` が、その時に起きているゴーストから宛先を引いて送る（`session/other_ghost_raise.rs:53-94`・`session/other_ghost_target.rs:28-48`）。
5. 結果を待つ控えを席に置き、毎回の見回りで返事を読む。失敗があれば `OnRaiseOtherFailure` か `OnNotifyOtherFailure` を送り手へ送る（`session/other_ghost_raise.rs:159-295`）。

**わかったこと**

- 時刻が来たときに `on_send` を呼べば、宛先は毎回引き直され、失敗のイベントも同じになる（要件 5.1〜5.3・5.5）。`ghost-uuid` が `resolve` に足す UUID の段も、直しなしで効く（要件 5.2）。
- `OtherGhostSend::talk_id` は記録にだけ使われる（`runtime/other_ghost_cue.rs:31-32`）。トークが替わっても捨てられない。
- `on_send` は送り手が終了や切り替えを待っているかを見ない。送り手の状態を見るのは、失敗のイベントを返すときだけである（`session/other_ghost_raise.rs:257`）。
- 名前が空白だけのイベントは、送った後に受け手の kanade が断り（`kanade/schedule/other_ghost.rs:32-35`）、送り手へ `notfound` の失敗が返る。
- Reference の改行と NUL は、断らずに取り除いて送る（`doc/compat-architecture.md` §8 の other-ghost-talk の決めた事項 8）。

### 2.3 合図が届く時刻

- 台本の再生は、dispatcher が受ける 50 ミリ秒ごとの刻みで進む（`ghost/ticker.rs:66-75`）。合図は `fire_time`（台本の起点＋書かれた位置の時刻）を持つ（`crates/dola/src/cue/command.rs:301-316`）。
- 合図が受け口に届くのは、`fire_time` 以降の最初の刻みである。`\_w[ミリ秒]` などで刻みの間に来た合図は、最大で約 50 ミリ秒遅れて届く。
- 数え始めを `fire_time` にすると、台本の作者が書いた間隔が正確になる。受け口が受けた時刻にすると、刻みの分だけ予定が後ろへずれる。前者では、50 ミリ秒より短い 1 回だけの予約が、届いた時点で時刻を過ぎていることがある。

### 2.4 起こす仕組み

| 仕組み | 場所 | 使えるか |
|---|---|---|
| 刻み役の 1 回だけの起こし | `ghost/ticker.rs:25-31`・`:190-252` | 選択肢の時間切れが使っている。枠は 1 つで、新しい頼みが古い頼みを置き換える。同じ枠を分け合うと、互いの起こしが消える。別の枠を足せば使える |
| dispatcher の 50 ミリ秒の刻み | `ghost/ticker.rs:66-75` | 今も動き続けているので起こす回数は増えない。遅れは最大で約 50 ミリ秒になり、要件 2.6 の上限に余りが無い |
| kanade の毎秒の Tick | `kanade/msg.rs:225` | 粗すぎる。選択肢の時間切れでは、起こしの線が無いときの代わりに使われている |
| UI の `TickWaker::wake_at` | `crates/wintf/src/ecs/world/tick_waker.rs:46-48` | `dola::now()` の時刻で預ける。その時刻の後の最初の画面更新で UI を回す。60 Hz なら遅れは約 17 ミリ秒 |

- `wake_at` が預かるのはプロセス全体で最も早い 1 つだけである（`crates/wintf/src/ecs/world/tick_wake.rs:209-236`）。別の用の早い締め切りが預けられると、後の締め切りは残らない。早い方で UI が 1 度回るので、使う側は、起きるたびに自分の次の時刻を預け直す（先例: `session/ghost_swap/director.rs:76-79`）。
- 時計は `dola::now()` の 1 つで、スリープと休止の間は進まない（`crates/dola/src/time/clock.rs:8-14`）。要件 4.7 は、この時計で数えればそのまま満たせる。

### 2.5 終了・切り替え・読み直しで残るもの

> 今の形: `SwitchInFlight` は `areka-interface/src/switch_in_flight.rs`。

| 出来事 | 道 | kanade・刻み役 | `GhostSession` | 席の表の項目 |
|---|---|---|---|---|
| ゴーストの終了 | `session/ghost_seats.rs:257-270`（`unseat`） | 消える | 消える | 登録した消し方で消える |
| ほかのゴーストへの切り替え | `session/ghost_switch_boot.rs:16-133`（`switch_to`） | 消える | 消える（`take_down`・`:304-338`） | **残る** |
| `\![reload,ghost]` | 同じ（`session/reload.rs:388-446`） | 消える | 消える | **残る** |
| ネットワーク更新の後の読み直し | 同じ（`areka/update/desk.rs:178-234`） | 消える | 消える | **残る** |
| 起動中のゴーストへの上書きインストール | 同じ（`areka/install/overwrite.rs:109-118`） | 消える | 消える | **残る** |
| `\![reload,shiori]` | `session/ghost_session_runtime.rs:78-214` | **消える** | 残る | 残る |
| シェル・バルーン・descript の読み直しと切り替え | `session/reload.rs:600-664` | 残る | 残る | 残る |
| 既定のゴーストへの戻し | `session/ghost_switch_boot.rs:141-230` | 消える | 消える | **残る** |

- `OtherGhostLink` は席の表に在るが、結び直すたびに作り直される（`session/other_ghost_line.rs:34-48`）。予約の表をこの中には置けない。
- 更新の読み直しは、`SwitchInFlight::boot_event` が `Some` なら見分けられる（`session/ghost_switch.rs:57-59`・`ghost_switch_boot.rs:100-112`）。更新の手続きは総括を必ず列に入れてから頼むので（`areka/update/procedure.rs:174-183`）、今は必ず `Some` になる。上書きインストールでは `None` である。
- `network-update-canon-order` は、更新の後の知らせの順と読み直しの回数を変える予定である。`boot_event` の有無に頼るより、「更新の読み直し」と分かる値を切り替えの予約に足す方が、後の変更で壊れにくい。
- 更新したのに読み直しをしない場面がある（終了の途中・切り替えの途中・引数で起動したゴーストなど。`areka/update/desk.rs:348-375`）。予約には触らずに済む。
- 新しいゴーストが定常に入ると、切り替えの予約が下りる（`session/ghost_switch_notice.rs:142-173`）。要件 6.4 の「イベントを受けられるようになってから」は、この時点で判定できる。

### 2.6 返事待ちと、溜まるメッセージ

- kanade は SHIORI との往復を自分のスレッドで待つ（`kanade/actor.rs:539-566`）。翻訳も同じである。待つ間は次のメッセージを読まない。GET の期限は既定で 60 秒である（`crates/areka-shiori-client/src/process_host.rs:70`）。
- このため kanade の中では「前の回の返事がまだ届いていない間に次の時刻が来た」という状態を観測できない。表が kanade の外に在ると、返事を待つ間に要求が受信箱へ溜まる。50 ミリ秒の繰り返しで 60 秒待てば 1,200 件になる。
- `ScriptRaise` には返信端が無い（`kanade/msg.rs:354`）。外から要件 4.6 を守るには、処理が済んだ印を返す口が要る。他ゴースト宛てには返信端が在る（`kanade/other_ghost.rs:18`）。
- 失敗のイベントの返事は、今のトークが終わるまで待ちの列に入る（`kanade/schedule/other_ghost.rs:91-115`）。列の長さに上限は無い。居ない相手への短い繰り返しを続けると、長い台詞の間に列が伸び続ける。

### 2.7 名前の表・検査・文書

- `CANONICAL_ROWS` に 4 行足すと、`check_script` と strict の記録は知っている命令として扱う（`runtime/consumer_ledger.rs`・`runtime/strict_judges.rs:31`）。`timerraiseplugin` の行が無ければ、要件 9.4 も満たす。
- 一緒に直すテスト:
  - 見本の表 `runtime/consumer_ledger_test_support.rs`（表の行と見本の一致を見る）。
  - `areka/runtime_tests/consumer_ledger_agreement_tests.rs` の `runtime_sink_of`。`areka-runtime` に受け口を足すなら「13」も変わる。
  - 受け口を足すなら `session/runtime_boot_tests.rs:147` の「17」と、並びを字で比べる `areka/runtime_tests/zorder_wiring_tests.rs:50`。
- 出どころで断る表 `runtime/script_restriction.rs` に行は要らない。ukadoc に断る記述が無い。
- 文書: `doc/ukadoc-coverage/ledger/sakura-script.toml:3586-3673` の 4 行、`doc/ukadoc-coverage/briefing-sakura-script.md` と `report/`（生成器の出力）、`doc/ssp-mcp/areka-tools.md:177`、`doc/compat-architecture.md` §8。
- 整数の読み方の先例は、前後の空白を落としてから読む（`areka-sakura` の `parse_choice_timeout`・`runtime/talk_lifecycle.rs` の `parse_balloon_timeout`）。ミリ秒を長さに直すと、範囲の外は `Err` になる（`crates/dola/src/time/convert.rs:49`）。時刻に足すときは `checked_add` が使える。

### 2.8 行数と 1,000 行の上限

上限は `crates/log-capture-kit/tests/file_length_guard_test.rs` が見張る（`structure.md`）。

| ファイル | 今の行数 | 余り |
|---|---|---|
| `kanade/schedule/events.rs` | 1,000 | 0（触らない） |
| `kanade/actor.rs` | 988 | 12。`sakura-time-critical` が 1 行、`makoto-dll-host` が数行を使う |
| `ghost/runtime.rs` | 891 | 109 |
| `session/reload.rs` | 847 | 153 |
| `kanade/schedule/mod.rs` | 823 | 177 |
| `session/ghost_session.rs` | 763 | 237 |
| `kanade/msg.rs` | 740 | 260 |
| `areka/mcp/check_script_judge_tests.rs` | 608 | 392 |
| `session/ghost_switch_boot.rs` | 469 | 531 |
| `runtime/consumer_ledger.rs` | 462 | 538 |
| `ghost/ticker.rs` | 336 | 664 |
| `session/other_ghost_raise.rs` | 299 | 701 |
| `session/runtime_boot.rs` | 238 | 762 |
| `runtime/other_ghost_cue.rs` | 179 | 821 |
| `ghost/script_raise_sink.rs` | 136 | 864 |

問題になるのは `actor.rs` だけである。

## 3. 要件と、使える部品の対応

印: **在る**＝今の部品で足りる／**無い**＝新しく作る／**制約**＝今の作りに合わせる所がある／**不明**＝測るか決める。

| 要件 | 使える部品 | 足りない所 | 印 |
|---|---|---|---|
| 1.1・1.2・1.7 | 汎用の命令の合図・引数の解き方 | 4 つのタグの読み取り | 無い |
| 1.3 | `TalkCue::fire_time` | 数え始めを `fire_time` にするか、届いた時にするか | 制約 |
| 1.4〜1.6 | 合図は着いたときにだけ配られる | 表をトークの外に置く | 無い |
| 1.8 | 起動の挨拶の間も受け口は動く | なし | 在る |
| 2.1・2.5 | `on_script_raise` | 番号を照合しない頼み | 無い |
| 2.2・5.1〜5.5 | `on_send`・`resolve`・`poll` | 時刻が来たときに呼ぶ所 | 在る |
| 2.3 | — | `script_raise.rs:29-34` に掛からない形 | 制約 |
| 2.4 | 返事による置き換え | なし。SSP の振る舞いは測っていない | 不明 |
| 2.6 | 2.4 節の 4 つの仕組み | 選ぶこと。実際の遅れの測り | 不明 |
| 2.7・3・4.1〜4.5 | — | 予約の表と時刻の判定（純粋な関数） | 無い |
| 2.8 | `drop_reason` | 他ゴースト宛てと、更新の読み直しの待ち | 制約 |
| 4.6 | — | 処理が済んだ印。置き場によって形が変わる | 制約 |
| 4.7 | `dola::now()` | なし | 在る |
| 6.1・6.2・6.8 | 席の消し方・`take_down` | 置き場に合わせた片付けと記録 | 無い |
| 6.3・6.4 | `boot_event`・定常の知らせ | 引き継ぎと、起動が済むまでの保留 | 無い |
| 6.5・6.6 | `switch_to_default`・`switch_to` | 理由ごとの消し分け | 無い |
| 6.7 | シェルとバルーンは実行系を残す | `\![reload,shiori]` は実行系を作り直す | 制約 |
| 7 | `is_external_treated`・`lowered_by`・返事の出どころ | 安全度を予約に写す | 在る |
| 8 | `warn!`・`debug!` の書き方の先例 | 読めない形の判定と記録 | 無い |
| 9.1〜9.4 | 名前の表 | 4 行と見本 | 在る |
| 9.5〜9.7 | 台帳・道具の文書・§8 | 書き換え | 無い |
| 9.8 | 運行表のテスト・`ghost_switch_boot_event_tests.rs`・`other_ghost_world_test_support.rs` | 時刻を引数で渡す作り | 無い |

## 4. 実装の進め方の候補

どの案でも、予約の表は時計を読まず、時刻を引数で受ける 1 つの部品にする。口は「受け付ける・取り消す・時刻の来た分を取り出す・次に起こす時刻」の 4 つで足りる。違うのは持ち主である。

### 案 A: kanade に持たせる（今の部品を広げる）

- 受け口が予約を kanade へ送り、運行表の `State` が表を持つ。起こしは刻み役に別の枠を足し、`choice_wake` と同じ中継で頼む。
- 自分宛ては、運行表の中でそのまま GET か NOTIFY にする。他ゴースト宛ては `KanadeNotice` などで UI へ渡し、`on_send` を呼ぶ。

良い点:

- 終了と切り替えでは、kanade ごと消えるので片付けが要らない。
- 往復を待つ間は次の時刻も読まないので、要件 4.6 の状態が生まれず、溜まるのは起こしの 1 件だけになる。
- 運行表のテストの道具で、時刻を渡す決定論のテストを書ける。

悪い点:

- 更新の読み直しと `\![reload,shiori]` の両方で、表を取り出して次の kanade へ渡す口が要る。取り出すのは降ろす前でなければならない。
- `kanade/actor.rs` の余りは 12 行で、ほかの 2 つの spec と分け合う。
- 他ゴースト宛てのために、kanade が UI の仕事を中継する。kanade は宛先のゴーストを知らない。

### 案 B: ゴーストごとの刻み役に持たせる（新しい部品）

- 表を持つ部品を `areka-ghost` に置き、刻み役のスレッドで `recv_timeout` に締め切りを混ぜる。自分宛ては kanade へ、他ゴースト宛ては渡された閉包で UI へ送る。`areka-ghost` は `areka-runtime` の型を知らないので、閉包が要る（先例は `spawn_loop_ticker` の `deliver`）。

良い点:

- 遅れが最も小さい。UI が固まっていても、自分宛ては時刻どおりに送れる。
- kanade の変更は、番号を照合しない頼みだけで済む。

悪い点:

- 実行系と一緒に消えるので、引き継ぎの場面は案 A と同じだけ在る。
- 要件 4.6 のために、処理が済んだ印を kanade から受ける口が要る。
- 刻み役は起動の最後に作られ（`ghost/runtime.rs:817-823`）、受け口より後になる。中継を 1 つ足す。
- 多くのテストは `TickerMode::Disabled` で刻み役を動かさない。通しのテストに別の口が要る。

### 案 C: UI スレッドの席に持たせる（新しい部品と今の部品の組み合わせ）

- 受け口が予約を線で UI へ送る。UI は入力の段で線を汲み、時刻の来た分を送り、次の時刻を `wake_at` に預ける。自分宛ては `KanadeMsg::ScriptRaise`、他ゴースト宛ては `on_send` をそのまま使う。
- 表の置き場は 2 通りある。
  - **C1: 席の表の独立した項目。** 更新と `\![reload,shiori]` で何もしなくても残る。切り替え・`\![reload,ghost]`・上書きインストール・既定への戻しでは、明示して消す。消し忘れると、前のゴーストの予約が次のゴーストで起きる。
  - **C2: `GhostSession` の欄。** `\![reload,shiori]` では残り、降ろすときは自動で消える。引き継ぎを書くのは更新の 1 か所だけになる。`backlog-canon-store` が同じ置き場を選んでいる。書き忘れたときの結果は「予約が消える」で、C1 より害が小さい。

良い点:

- 宛先の引き直し・失敗のイベント・読み直しの理由・定常に入った知らせが、どれも UI スレッドに在る。
- 刻み役・dispatcher・`kanade/actor.rs` を触らずに済む。

悪い点:

- UI スレッドが止まっている間は送れない。`take_down` は SHIORI を降ろし終えるまで UI スレッドで待つので（`session/ghost_switch_boot.rs:319`）、1 体の切り替えの間は、ほかのゴーストの予約も遅れる。
- 要件 4.6 のために、処理が済んだ印を kanade から受ける口が要る。
- 画面が消えている間・メニューやドラッグの間の画面更新の間隔【未確認】。
- 線に残った予約の頼みは、受信端を取り替えると捨てられる（`session/switch_seat.rs:53`）。取り替える前に汲む順を決める。

### 比べ

| 観点 | 案 A | 案 B | 案 C（C2） |
|---|---|---|---|
| 送るまでの遅れ（詰まりなし） | 数ミリ秒 | 数ミリ秒 | 画面更新 1 回分（60 Hz で約 17 ミリ秒） |
| 待機中の仕事（予約なし） | なし | なし | 入力の段で空の表を 1 回見る |
| 50 ミリ秒の繰り返しの間 | kanade が毎秒 20 回起きる | 刻み役と kanade が起きる | UI も毎秒 20 回起きる |
| `\![reload,shiori]` | 引き継ぎが要る | 引き継ぎが要る | そのまま残る |
| 更新の読み直し | 引き継ぎが要る | 引き継ぎが要る | 引き継ぎが要る |
| 返事待ちの回を飛ばす | 作りで満たす | 印が要る | 印が要る |
| 宛先のゴースト | UI へ中継 | UI へ中継 | その場で引ける |
| 触る主なファイル | `actor.rs`・`msg.rs`・`schedule/`・`ticker.rs`・`runtime.rs`・session | `ticker.rs`・`runtime.rs`・session・小さく `msg.rs` | 受け口・session・小さく `msg.rs` |

【未確認】遅れと CPU は読み取りからの見積もりで、測っていない。どの案も、予約が無い間に起こす回数は今と変わらない見込みである。

### 規模と危険

- **規模: M（3〜7 日）**。表と読み取りは小さいが、終了・切り替え・4 種類の読み直しと、更新の引き継ぎの通しのテストに手間が掛かる。
- **危険: 中**。使う技術は今の木に在る。読み直しの場面の消し分けと、SSP で測っていない 6 つの点が残る。

## 5. 要件の文のうち、直すか決めを足す所

| # | 要件 | 問題 | 根拠 | 直し方の候補 |
|---|---|---|---|---|
| R1 | 2.8 | 「時間なしのタグと同じにイベントを送らず」は、他ゴースト宛てでは事実と違う。今の `\![raiseother]` は送り手が終了や切り替えを待っていても送る | `session/other_ghost_raise.rs:53-94` に送り手の状態の判定が無い。自分宛てだけ `kanade/schedule/script_raise.rs:25` が止める | 自分宛てに絞り、他ゴースト宛ては送ると書く。または、予約では両方止めると決めて違いを書く |
| R2 | 2.8 と 6.4 | 更新の読み直しも kanade から見ると切り替えの待ちである。話している間に頼まれると、台詞の終わりまで保留になる。この間に時刻が来た 1 回だけの予約は、2.8 に従うと消え、6.4 の「読み直しの後に 1 回」を満たせない | `areka/update/desk.rs:200-207`・`kanade/schedule/change.rs:58-63`・`:108-118` | 2.8 の「切り替え」から更新の読み直しを除き、6.4 の始まりを「読み直しを頼んだ時」と書く |
| R3 | 6.4 と 6.7 | `\![reload,shiori]` でも kanade は作り直され、その間は送れない。6.7 は予約を残すとだけ書き、その間に来た時刻の扱いが無い | `session/ghost_session_runtime.rs:78-214` | 6.4 と同じ扱いを 6.7 にも書く |
| R4 | 4.6 | 対象が `\![timerraise]` だけで、残りの 3 つは要求が溜まる。NOTIFY も同じ往復で待つ | `kanade/actor.rs:539-566`・`:669-677` | 4 つのタグに広げ、「前の回の処理が済んでいない間」と書く |
| R5 | 4.5・5.3 | 居ない相手や 204 を返す相手への短い繰り返しでは、失敗のイベントも同じ間隔で起き、返事が待ちの列に溜まる | `session/other_ghost_raise.rs:240-294`・`kanade/schedule/other_ghost.rs:91-115` | 前の回の失敗のイベントが済むまで次を送らない、または今の決まりのまま受け入れると書く |
| R6 | 6.1 | 交代モードでの「切り替え」は表示の交代で、どのゴーストも降ろさない。6.1 をそのまま読むと、隠れただけで予約が消える | `session/ghost_switch.rs:83-85`・`session/ghost_switch_entry.rs:217-219` | 「降ろされて、ほかのゴーストに替わったとき」に直し、表示の交代では残すと書く |
| R7 | 6.6 | 起動中のゴーストへの上書きインストールが名前で挙がっていない。文の上では「更新でない理由」に入り、消える | `areka/install/overwrite.rs:109-114` | 例に足すか、更新と同じに引き継ぐと決める |
| R8 | 8.3 | 他ゴースト宛てで空白だけの名前は、時間なしのタグでは送った後に失敗のイベントが返る。8.3 は予約の時点で断るので、時間なしのタグと違う | `runtime/other_ghost_cue.rs:94`・`kanade/schedule/other_ghost.rs:32-35` | 違うことを承知で 8.3 を残し、そう書く |
| R9 | 1.3・2.6 | 数え始めが「合図の時刻」か「届いた時」かで、短い予約の遅れが変わる。合図の時刻から数えると、50 ミリ秒未満の 1 回だけの予約は、上限の 50 ミリ秒を越えて遅れることがある | `crates/dola/src/cue/command.rs:301-316`・`ghost/ticker.rs:66-75` | 数え始めを決め、2.6 に「予約の頼みが届いた後」と条件を足す |
| R10 | 2.6 | 「処理が詰まっていないとき」の中身が無く、決定論のテストでは確かめられない | GET の待ちは最大 60 秒（`process_host.rs:70`） | 詰まりの例（SHIORI の返事待ち・切り替え中）を挙げ、測る項目に分ける。テストでは「時刻が来た最初の見回りで送る」を見る |
| R11 | 8.1・8.2 | 前後の空白や `+5000` を整数と読むかが無い | 先例は空白を落とす（`areka-sakura` の `parse_choice_timeout`） | 先例に合わせると書く |

実現できない要件は無い。ukadoc の引用と引数の並びは、引き直した本文と合っていた。

## 6. 同じウェーブの設計との重なり

> 今の形: 起動の列のテストの数は 15、席の消し方は `areka-session` の分が 12（`boot_switch_notices_tests.rs`）・本体の分が 4（`body_register_tests.rs`）。`body_systems.rs` は無い。

| spec | 重なる所 | 扱い |
|---|---|---|
| `sakura-time-critical` | `kanade/msg.rs`・`actor.rs`（988→989）・`schedule/mod.rs`・`schedule/other_ghost.rs`・`other_ghost_raise.rs`・`consumer_ledger.rs`。`\t` の区間にいる受け手は、ほかのゴーストのイベントを `timecritical` で断る | 決まりはぶつからない。区間が止めるのはマウスのイベントだけで、自分宛ての予約は送られる。`on_send` を使えば断りの理由も同じになる |
| `ghost-uuid` | `other_ghost_target.rs` の宛先の引き方 | `on_send` を呼べば自動で効く。`\![timerraiseother]` は同 spec の対象外と書いてある |
| `tasktray-ghost-icon` | 受け口の数（13→14・17→18）・`runtime_boot.rs`・`body_systems.rs`・`consumer_ledger.rs` | 受け口を足すなら同じ数を直す。後から実装する側が合わせる |
| `check-script-arg-checks` | 名前の表の鍵の数（59）と、引数を見ない命令の表（31）を合わせて確かめるテストを足す。`raise` などの 4 つは「見ない」に入る | 後から実装する側が 4 行と数を直す。読めない時間を `check_script` で知らせるかは、この spec の決めが要る |
| `balloon-markers`・`balloon-inline-image`・`backlog-canon-store` | `consumer_ledger.rs` と見本の表・`runtime_boot.rs` | 行を足すだけで、名前はぶつからない |
| `backlog-canon-store` | `GhostSession` に置き場を持たせる（`\![reload,shiori]` で残る） | 案 C2 と同じ形で、先例にできる |
| `ondestroy-on-exit` | `session/reload.rs`（847→853）・`kanade/schedule/change.rs`・切り替えの要求の型 | `OnDestroy` を送る間に予約のイベントは送られない（定常でないため）。案 A で降ろす前に表を取り出すなら、同じ所を触る |
| `makoto-dll-host` | `kanade/actor.rs` | 案 A だけが行の余りを取り合う |
| `range-choice-tag` | なし（同 spec は `consumer_ledger.rs` と kanade を変えない） | — |
| `network-update-canon-order`（設計はまだ無い） | 更新の後の読み直しの回数と順 | 「更新の読み直し」と分かる値を、切り替えの予約に持たせると影響が小さい |

「分け合う所」に、本 spec の名前は無い。

## 7. 設計の段への申し送り

### 勧める案

案 C2 を先に検討する。宛先の引き直し・読み直しの理由・定常の知らせが同じスレッドに揃い、`\![reload,shiori]` で引き継ぎが要らず、行の余りの少ない `actor.rs` を避けられる。UI スレッドの詰まりによる遅れを受け入れられないなら、案 A に替える。最後の選択は設計で行う。

### 決めること

1. 予約の表の持ち主と置き場（案 A・B・C1・C2）。
2. 数え始めの時刻（合図の `fire_time` か、届いた時）。
3. 番号を照合しない頼みの形（`talk_id` を `Option` にするか、別のメッセージか）。
4. 前の回が済んだ印の形（返信端か、落ちたら済んだと分かる札か）。
5. 更新の読み直しの見分け方（`boot_event` か、新しい値か）と、保留を解く時点。
6. 受け口の分け方。新しい受け口を足すか、今の 2 つを広げるか。後者は受け口の数が変わらないが、自分宛ての受け口は `areka-ghost` に在り、案 C では UI へ送る線を渡す必要がある。
7. 線に残った頼みを、受信端の取り替えの前に汲む順。取り消しと時刻の到来が同じ回に来たときは、頼みを先に扱うか、時刻の順に扱うか。
8. （決定）予約の数に上限は置かない（要件 3.8）。

9. 整数の読み方。前後の空白を落とすか、`+5000` を整数と読むか（既定の見立ては、先例の `parse_choice_timeout` に合わせる）。
10. `check_script` で読めない時間を知らせるか（既定の見立ては、`check-script-arg-checks` が `raise` などの 4 つに決めた「引数を見ない」に合わせる）。

要件の精査で直した所: R1・R2・R6・R8・R9・R10 は `requirements.md` を直した。R3・R4・R5・R7 と 8. の上限は、要件の話し合い（2026-12-23・8 件とも推奨案で承認）で決め、`requirements.md` に書いた。

### 測ること【Research Needed】

- SSP: `requirements.md` の表の 1〜5 と 7。骨組みが変わりうるのは 4（読み直しの後に予約が残るか）である。
- SSP: `\![timerraise]` の時間に小数・負・空を書いたとき。
- areka（Windows）: 案 C のとき、メニューの表示中・ドラッグ中・画面の消灯中に、`wake_at` の後で実際に何ミリ秒遅れるか。
- areka（Windows）: 50 ミリ秒の繰り返しが 1 本在るときの CPU。
- areka（Windows）: 更新の読み直しに掛かる時間と、その間に時刻が来た予約が起動の後に 1 回だけ起きること。

## 8. 設計の段の調べ（2026-12-23）

- **種類**: 今の仕組みを広げる機能なので、統合の所に絞った調べ（light）を行った。新しい外部の依存は無く、ウェブの調べはしていない。
- **使ったスキル**: `kiro-spec-design`（統合の調べ・まとめの 3 つの見方・設計の関門）、`japanese-writing`（文の書き方）。
- **確かめ方**: コード（`6245dc6`）と、`main` に在る設計の読み取りだけである。Windows と SSP では何も動かしていない。

### 8.1 調べてわかったこと

| 点 | わかったこと | 根拠 |
|---|---|---|
| 席の実行系を降ろす道 | `take_down`（呼び手は `switch_to` と `switch_to_default` の 2 つ）・`rebuild_runtime_in_place`・`unseat`・`take_seats_for_exit` の 4 つ。アプリの終わりは席の消し方を呼ばないので、数の記録を別に入れる必要がある | `session/ghost_switch_boot.rs:73`・`:204`・`session/ghost_seats_shutdown.rs:63-90` |
| 線に残る頼み | `shutdown` は dispatcher の終わりを待つので、戻った後に汲めば全部拾える。降ろす前に汲むと、降ろす間に着いた頼みを失う | `ghost/runtime.rs:377` |
| 降ろしてから起こすまでの間 | 上書きの口が待たせると、降ろした後に UI が何度か回る。他のゴーストとの線をこの間に汲み尽くすと、残った喋りの知らせの扱いが変わる。予約の線は分ける方がよい | `session/ghost_switch_between.rs` の `boot_or_hold` |
| 更新の見分け | `SwitchRequest::boot_event` の説明が「ネットワーク更新の読み直しだけが `Some`」と書いている。`ondestroy-on-exit` は、`SwitchRequest` に欄を足すと約 30 か所が変わるとして避けた | `session/ghost_switch.rs:57-59`・同 spec の設計 |
| 予約の立つ時点 | `accept_switch` は kanade へ要求を送った後、同じ処理の中で `SwitchInFlight` を立てる。UI の系はこの間に割り込めない | `session/ghost_switch_entry.rs` の `accept_switch` |
| 既定へ戻す途中の段 | 切り替え先を起こせなかった直後は、段がまだ「送り出し」で `boot_event` も残っている。予約の中身だけを見ると更新と取り違える | `session/ghost_switch_between.rs` の `boot_target` |
| 済んだ時点 | `ScriptRaise` の中身は、運行表が往復の前に使い終える。札を入力の中だけに置くと、往復の前に落ちる | `kanade/schedule/script_raise.rs:17-58`・`kanade/actor.rs:242-265` |
| 失敗のイベントの返事 | `RaiseEvent` の `reply` は運行の判断を変えず、処理の後に 1 回返る。落ちれば受け手にわかる | `kanade/actor.rs:263-274`・`crates/areka-actor/src/reply.rs:36-54` |
| 消灯・メニュー・ドラッグ | 消灯では約 16 ミリ秒の眠りで補う。メニューの表示中も UI が回るとコードの説明にある。ドラッグ中は画面更新ごとに回る。実際の遅れは【未確認】 | `crates/wintf/src/runtime/tick_bridge.rs:8-12`・`areka/menu/trigger.rs:603`・`crates/wintf/src/ecs/drag/systems.rs:8-19` |
| 起こす側の一覧 | `wake()`・`wake_at(` を使う本番ファイルは、テストの一覧に載せないと赤になる | `areka/tick_gate_config_producers_tests.rs:19`・`:476-499` |

`ondestroy-on-exit` の設計は、`accept_switch` の引数・`ChangeRequest` の欄・`kanade/actor.rs` の 2 行を変える。`take_down` と `SwitchInFlight` は変えないので、この設計の継ぎ目とぶつからない。`backlog-canon-store` は `GhostSession` に欄を足し、`rebuild_runtime_in_place` に置き場を渡し直す行を足す。同じ関数に触るが、行は別である。`property-catalog-lists` は `take_down` の終わりに 1 行を足す。どちらも順に依存しない。

### 8.2 案の選び直し

| 観点 | C1（席の表の項目）**採用** | C2（`GhostSession` の欄） |
|---|---|---|
| 更新の引き継ぎ | 動かさない | 降ろす前に取り出し、起きるまで別の所に持ち、新しい `GhostSession` へ入れる。起こせなければ捨てる |
| `\![reload,shiori]` | 動かさない | 動かさない |
| 消し忘れ | `take_down` の引数で防ぐ | 起きない |
| 仮定 4 が外れたとき | 表の 1 行 | 引き継ぐ道を理由ごとに足すか外す |
| 起動の前の受信端 | 席の項目に置ける | `GhostSession` ができた後に入れる |

`backlog-canon-store` が C2 の形を選んだのは、全体の読み直しで必ず捨てるためである。予約は更新で引き継ぐので、同じ理由は当てはまらない。

### 8.3 まとめの 3 つの見方

- **一般化**: 4 つのタグは「送り方」だけが違う 1 つの予約とみなせる。更新・`\![reload,shiori]`・全体の読み直しは「降ろす理由」と「残すか」の表 1 つにまとめた。控えるかも同じ表から決まる。
- **作るか使うか**: 起こしは `TickWaker::wake_at`、送りは `on_send` と `ScriptRaise`、時計は `dola::now()` を使う。新しく作るのは、表・受け口・札の 3 つだけである。`StatusQuery` を後ろに続けて送り、その返事で済んだと知る案は、kanade を変えずに済むが、名前と違う使い方になるので採らなかった。
- **減らしたもの**: 刻み役の枠、kanade の新しいメッセージ、`SwitchRequest` の欄、`OtherGhostSend` の欄、控えの旗。控えは `SwitchInFlight` の有無から毎回求める。

### 8.4 7 節の「決めること」への答え

> 今の形: 起動の列のテストの数は 15、席の消し方は `areka-session` の分が 12（`boot_switch_notices_tests.rs`）・本体の分が 4（`body_register_tests.rs`）。`body_systems.rs` は無い。

| # | 決め |
|---|---|
| 1 | 案 C1。UI スレッドの席の表 |
| 2 | 合図の `fire_time` |
| 3 | `talk_id` を `source: RaiseSource`（`Talk`／`Timer`）に替える。`Option` 2 つより、ありえない組を作れない |
| 4 | 落ちたら済んだとわかる札。他ゴースト宛ては、失敗のイベントの返事を待ってから落とす |
| 5 | `boot_event` で見分ける。保留は `SwitchInFlight` が下りたときに解ける |
| 6 | 新しい受け口を 1 つ足す（13→14・17→18） |
| 7 | 実行系の `shutdown` の後に汲む。同じ回では頼みを先に扱う |
| 9 | 前後の空白を落とし、`+5000` も読む |
| 10 | 知らせない |

### 8.5 危険と備え

- UI スレッドが止まると送れない。遅れを `raise_timer_fired` に載せ、測った値が悪ければ自分宛てだけを刻み役へ移せるように、表を時計と World から切り離した。
- `network-update-canon-order` が `boot_event` の意味を変えると、更新で予約が消える。`Restart::of` の見分けを表のテストで固定し、Revalidation Triggers に書いた。
- `kanade/actor.rs` は 4 つの spec が行を足す。この設計が足すのは 1 行である。

### 8.6 設計の関門

- 機械の確かめ: 要件の 66 個の基準が全部、対応の表に在る。境界の 4 つの節と、ファイルの表は埋まっている。部品はどれもファイルを持つ。
- 1 回目で直した所: `ghost_seats.rs` の場所の誤り、札のテストのファイルが表に無かったこと、`\![reload,shiori]` の待ちが要件 2.8・2.9 と 6.7 のどちらに従うかが書かれていなかったこと。
- 要件に戻す必要のある矛盾は見つからなかった。読み方を決めた所は、設計の「設計の話し合いで決めたこと」に 7 件書いた。

### `network-update-canon-order` の設計との突き合わせ（2026-12-23）

この spec のタスク分解の後に、同 spec の設計が `main` に入った（#729）ので読み比べた。コードはまだ変わっていない。

- 同 spec は、更新の読み直しを読み直しの窓口（`reload.rs` の `start_switch`）に通す。更新の読み直しでも `carries_shell_state` が真になる。
- 起動の知らせ（`boot_event`）を持つのは更新の読み直しだけ、という約束は保たれる。
- この spec の設計は `carries_shell_state` を先に見ていたので、両方が着地すると更新のたびに予約が消えた。`boot_event` を先に見る順に直した。今のコードでも、着地の順がどちらでも正しく見分けられる。

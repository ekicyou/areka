# ギャップ分析: balloon-link-hover

- 対象: `requirements.md`（草案・開発者の承認前）と、2027-01-01 時点のこのワークツリー（`b08ef32ad`）。
- 方法: コードの読み取り、grep、行数の計測、ukadoc の MCP の検索。ビルド、テスト、SSP、ゴーストは動かしていない。「実機で未確認」と書いた点は、コードから読み取っただけである。
- この文書は案と事実を並べる。決めるのは要件の討議と設計の段である。
- パスは、断りが無ければ `crates/` の下を指す。

## 1. 分析の要約

- 部品はほぼそろっている。足りないのは、リンクの滞在を数える見張り、2 つのイベントと 1 つのリソースの許可、ツールチップの番（`TooltipTurn`）をリンクでも使えるようにする変更である。`areka-reactor` は変えずに済む見込みが高い。
- ツールチップの番はプロセスに 1 つで、報告の受け口も 1 つである。番を複製すると、互いの報告を読み捨てる。番は共有するしかない。
- キャラクターの見張りは箱のリンクを見ていない。リンクの下に当たり判定があれば、`OnMouseHover` も `tooltip` の問い合わせも今は起きる。要件 2.6 には変更が要る。
- `OnMouseHover` と同じ扱いにすると、ホバーの返事の台本は選択肢を消す。ただし `\C` で始まる返事だけは待ちを引き継ぐ。要件 1.5 はこの例外に触れていない。
- 案は C（新しいファイルに見張り、番は共有）が証拠に最も合う。規模は M、リスクは中。

## 2. 今の作り

### 2.1 マウスが止まってからツールチップが出るまで（キャラクター側）

1. `char_watch`（`areka-input/src/char_watch.rs:85`）が、毎回の刻みで `dispatch_pointer_events` より先に走る。
2. `collect_overs`（同 `:109`）が、`PointerState` を持つ窓のうちキャラクターの窓だけを集める。バルーンの窓は `char_scope` で落ちる。
3. `watch_seat`（同 `:276`）が窓の中の位置の変化を見て（`:339`）、当たり判定を解き、`tooltip_turn::advance`（`:433`）と `watch_rest`（`:436`）を呼ぶ。
4. `watch_rest`（`:486`）が純関数 `plan_rest`（`hover_region.rs:201`）で時計を進める。期限が来たら `send_rest`（`:524`）が `OnMouseHover` を送り、`tooltip_turn::opportunity`（`:556`）を呼ぶ。
5. 番が `tooltip` を問い合わせ、答えが届くと `TooltipOrder::Show` を出す。描くのは `areka-reactor` である。

答えが届いた後の刻みは保証されている。`ReplySender` は落ちるときに `delivery::delivered()` を呼ぶ（`areka-actor/src/reply.rs` の `Drop`、`delivery.rs:30`）。

### 2.2 要件と今ある物の対応

印は、**在る**（そのまま使える）、**Missing**（作る）、**Constraint**（今の作りが制約になる）、**Unknown**（調べが要る）。

| 要件 | 今ある物 | 差 |
|---|---|---|
| 1.1〜1.3 イベントと Reference | `select_ex_get`（`areka-kanade/src/schedule/events.rs:602`）、`ChoiceHitRow` | **Missing**: 2 つの名前が `ALLOWED_EVENT_IDS` に無い。送る側も無い |
| 1.4 実行しない | ホバーは押下の道を通らない | 在る |
| 1.5・1.6 返事の扱い | `steady.rs:826-857` | 在る。`\C` の例外は 3 節 a |
| 1.7 時間の区間 | 未着地 | **Constraint**: 先方の止め方は `Input::Mouse` だけに効く |
| 1.8 土台が無くても送る | `send_rest` は土台を見ずに送る | 同じ形で作れる |
| 2.1〜2.4・2.9・2.10 時計 | `RestClock`・`plan_rest` | 時計は在る。**Missing**: リンクの滞在を持つ表と、リンクの同一性の鍵 |
| 2.5 動くまで機会を設けない | 窓の中の位置で「動いた」を決める | **Constraint**: 6 節の「決める項目」3 |
| 2.6・2.7 箱の上の優先 | ホイールだけが箱を見る（`char_watch.rs:571`） | **Missing** |
| 2.8 重なり | `hit_choice_row`（`balloon.rs:294`）は選択肢を先に取る | 在る |
| 3.1・3.9 問い合わせ | `ReferencedResourceQuery`（`areka-kanade/src/msg.rs:31`） | **Missing**: `ALLOWED_RESOURCE_IDS` に `balloon_tooltip` が無い |
| 3.3・3.8 行き先 | `link_targets`（`areka-runtime/src/link_text.rs:18`） | 在る。**Missing**: 行の結合と、改行・タブを空白に替える処理 |
| 3.6 答えの改行 | `display_text`（`tooltip_turn.rs:475`） | 在る |
| 3.7 失敗でも行き先 | 今の番は失敗で終わる（`tooltip_turn.rs:250-267`） | **Missing** |
| 4.1〜4.3・4.6 出し入れ | `end_cause`・`advance`・`opportunity` | 番は在る。**Constraint**: キャラクターの窓と当たり判定が前提 |
| 4.4・4.5・4.8 見た目と窓 | `areka-reactor/src/reactor_thread/tooltip.rs` | 在る。**Unknown**: 切れ目の無い長い URL の折り返し、バルーンとの重なりの順 |
| 5.1〜5.5 出せないときと記録 | `TooltipAvailability`、`log_outcome` | 在る。記録の名前は `shell_tooltip_*` で、リンク用は **Missing** |
| 6.1 テスト | `tooltip_turn_state_tests.rs` の代役、`balloon_test_support.rs` | 土台は在る |
| 6.3・6.4 文書 | 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml:1150`・`:1800`・`:12095` | 3 行とも持ち主が空。`doc/anchor-compat.md:116` に申し送りの行が在る |

## 3. 調べた点の答え

### a. 選択肢の待ちの間に、ホバーの返事が台本を返したとき

**今の台詞と選択肢は置き換わる。** 再生中の返事は `steady.rs:826-838` へ来る。`value_replaces_active_talk`（`events.rs:143-152`）が偽を返すのは `OnSecondChange`・`OnShellScaling`・`OnBalloonScaling`・`OnRaiseOtherFailure`・`OnNotifyOtherFailure` の 5 つだけで、ほかは全部置き換える。例外は、返った台本が `\C` で始まるときである。このときは `choice_carry.rs:20` の `read_append` が働き、待ちを新しい台詞へ引き継いで、時間切れを数え直す。

204 なら何も変えず（`steady.rs:857`）、失敗なら警告を残して今の台詞を続ける（`:858`）。

ほかの扱いの費用は次のとおり。

| 扱い | 手本 | 費用と欠点 |
|---|---|---|
| `OnMouseHover` と同じ（仮 2） | 既定の腕 | 運行の決まりは変えない。作者が台本を返すと選択肢が消える |
| 話している間は捨てる | 倍率の 2 語（`steady.rs:840-843`） | 述語と腕に名前を 2 つずつ足す。選択肢の待ちは必ず再生中なので、待ちの間の返事はいつも捨てられる |
| 選択肢の待ちの間だけ捨てる | なし | `state.choice` を見る条件を `steady.rs` に足す。同ファイルは 954 行で上限に近い |
| 台詞の後に再生する | 送れなかった知らせの 2 語（`:845-848`） | 腕に 2 語足す。待ちが終わってから、古いホバーの返事が流れる |
| NOTIFY で送る | `ShioriMethod::Notify` | 呼び手の指定だけで済む。返事は再生されない |

正典はこの関係に黙っている。

### b. 箱のリンクの上で、キャラクター側も働くか

**働く（コードの読み取り・実機で未確認）。** `watch_rest` と `send_rest` は箱を見ずに当たり判定を解く（`char_watch.rs:502`・`:533`）。箱のリンクの上で止まるのは `OnMouseMove` だけである（`lib.rs:521-524`）。この組み合わせを見るテストは無い。

最も小さい直し方は、見張りの中で `box_link_under`（`shell_box_handler.rs:244`）を引き、`watch_rest` の `in_region` を「当たり判定が在り、かつリンクの上でない」に変えることである。`plan_rest` は `in_region` が偽なら `spent` を変えずに時計だけ止める（`hover_region.rs:211`）ので、要件 2.7 の「使ったものとしない」も満たす。

もう 1 か所の変更が要る。キャラクターのツールチップが出ている間に同じ当たり判定の中のリンクへ動くと、`same_stay` は `rest.spent` だけを見る（`tooltip_turn.rs:197-219`）ので、ツールチップは消えない。リンクの機会が来れば置き換わるが、答えも行き先も無いリンクでは残り続ける。

`OnMouseEnter`・`OnMouseLeave`、カーソルの形、アニメーションの反応も箱のリンクの上で働き続ける。

### c. 描き直しの後も「同じリンク」と決められるか

**決められる。** 行は変化のある提示のたびに作り直される（`areka-emo-text/src/actor_present.rs:566-601`）が、`ordinal` は場所の中で追記だけされる並びの番号で（`state.rs:354-380`）、描き直しや文字の追加では変わらない。アンカーの `label` は文字が増えると伸びるので、鍵に入れてはいけない。

`link_press.rs:17-26` の `PressedLink`（席・場所・種類・`ordinal`・ID・引数）は、この条件を満たす鍵を既に持つ。ただし作るのは `link_at`（同 `:50`）だけで、コピーの候補が無いリンクには `None` を返す。ホバーは候補が無いリンクでもイベントを送るので、鍵の部分を切り離す必要がある。

限界が 2 つある。

- `\c` の後は番号が 0 に戻る（`actor.rs:498-519`）。同じ選択肢を出す次の台詞では、鍵が等しくなる。
- `\s` で範囲が別の場所へ移ると、番号が変わる（`state_reroute.rs:121-139`）。

### d. 複数行と長い文字

**部品が処理済みである。** 表示の文字は改行の文字だけで行を分ける（`areka-interface/src/tooltip.rs`）。描く側は折り返しありで幅の上限は 320 DIP（`areka-reactor/src/reactor_thread/tooltip.rs:44`・`:296-304`・`:346-349`）、作業域の高さに収まらなければ行の単位で切る（`:249-251`・`:317-325`）。

足りないのは文字を渡す側である。`show`（`tooltip_turn.rs:349`）はいつも `display_text` を通し、`\n` の 2 字を改行に変える。行き先はこれを通してはいけない（要件 3.8）。

切れ目の無い長い URL の折り返しは測っていない（調べ 1）。

### e. 番を共有できるか

**共有できる。複製はできない。** 番の置き場 `TooltipTurns`（`tooltip_turn.rs:54`・`:120-130`）と報告の受け口はプロセスに 1 つで、`progress`（`:138-142`）は自分の番号以外の報告を読み捨てる。2 つの番が別々に読むと、互いの報告を失う。

1 つに絞る役は `opportunity`（`:152`）が持つ。新しい機会が来ると、席をまたいで前の番を `Replaced` で終える。描く側も前の物を隠す（`areka/src/reactor/tooltip.rs:132-133`）。

キャラクターに固有で、広げる必要がある所は次のとおり。

- 番が持つ `scope` と `region`
- `hidden` の判定。`CharWindowMarker` が無い窓を隠れたものと見なす（`:206-207`）ので、バルーンの窓ではすぐ終わる
- `same_stay` の出どころ（キャラクターの滞在の表）
- `ask`（`:321-330`）の固定の名前 `"tooltip"` と Reference
- 答えが無いときの終わり方（`:250-267`）。リンクでは行き先へ進む
- 記録の名前 `shell_tooltip_*`

`show`、`cursor_box`、土台の有無、`leaving`、`drop_orphan`、出している間の進め方はそのまま使える。

描く側は注文を `InputSlot::AfterCharWatch`、つまり見張りの直後に受け取る。移動と離脱のハンドラから注文すると次の刻みまで待つ。リンクの見張りは `watch_seat` の中で `advance` と `watch_rest` より前に呼ぶ形が合う。この形なら、brief が挙げた `balloon_moved.rs` と `balloon_exit.rs` は変えずに済む見込みである。

### f. `OnChoiceSelectEx`・`OnAnchorSelectEx` の Reference

`select_ex_get`（`events.rs:602-618`）が `[文字, ID, 引数…]` をそのまま並べる。引数が無ければ Reference2 以降は無く、空の引数は空のまま残る。値は `ChoiceHitRow` の `label`・`id`・`references` から `click_selection`（`balloon.rs:366`）を経て届く。

`select_ex_get` は kanade の中だけで使える。入力側で同じ行から同じ並びを 1 回作り、イベントと `balloon_tooltip` の両方へ渡せば、要件 1.3 と 3.1 を同時に満たす。

### g. `balloon_tooltip` の「答えなし」

| 届く物 | 元の応答 | 今の番の扱い | 要件 |
|---|---|---|---|
| `Value("")` | 値が空の 200 番台 | `no_answer` | 3.3（空） |
| `NoContent` | 204、または値の見出しが無い応答 | `no_answer` | 3.3（無い） |
| `Failed` | 400、500、値を使わない `ErrorLevel`、時間切れなどの呼び出しの失敗 | 警告と `query_failed` | 3.7 |
| `None` | 終了・切り替えの保留中で送らなかった（`actor_resources.rs:86-112`） | `not_sent` | **書かれていない** |
| 返信端が落ちた | kanade が終わった | `not_sent` | **書かれていない** |

応答の写しは `areka-shiori-client/src/client.rs:579-594`（`map_get_result`）と `areka-kanade/src/schedule/resources.rs:169-185`（`outcome_of`）にある。311・312 など 204・400・500 以外の応答は、値が在れば `Value` になる。

許可表に名前を足し忘れると `Failed("resource_id_not_allowed…")` になる（`actor_resources.rs:121-129`）。

### h. 行数と、ほかの spec との重なり

上限は 1 ファイル 1,000 行で、テストも含む（`log-capture-kit/tests/file_length_guard_test.rs`）。

| ファイル | 今の行数 | 見込み |
|---|---|---|
| `areka-input/src/tooltip_turn.rs` | 498 | 案 A で約 650。余裕あり |
| `areka-input/src/char_watch.rs` | 670 | 呼び出しと判定だけなら余裕あり |
| `areka-input/src/balloon.rs` | 461 | 変えない見込み |
| `areka-input/src/shell_box_handler.rs` | 473 | 変えないか、数行 |
| `areka-input/src/link_press.rs` | 140 | 鍵の切り離しだけ |
| `areka-kanade/src/schedule/events_allowed.rs` | 200 | 名前を 2 つ |
| `areka-kanade/src/schedule/resources.rs` | 351 | 名前を 1 つと、件数の説明 |
| `areka-kanade/src/schedule/steady.rs` | **954** | 触らない案を勧める |
| `areka-input/src/tooltip_turn_state_tests.rs` | 844 | 新しいテストは別ファイルへ |
| `areka-input/src/shell_box_handler_tests.rs` | 796 | 同上 |

| spec | 状態 | 重なり |
|---|---|---|
| `anchor-style-canon` | タスクまで承認済み・未着地 | `areka-input/src/balloon.rs` の `dispatch_selection` と `settle_after_selection`（同 design.md:185・188・472）。この spec が `balloon.rs` を変えなければ、ソースの重なりは無い。roadmap はこの spec より先の着地を求める（`roadmap.md:122`） |
| `range-choice-tag` | 同上 | `areka-input` と kanade のソースは変えない（同 design.md:38・638）。範囲の選択肢は `SpanKind::Choice` で届くので、そのまま働く見込み。重なるのは `balloon_pressed`・`shell_box_handler` などのテスト |
| `sakura-time-critical` | 同上 | `steady.rs` と `mouse_events.rs`。時間の区間の止め方が関わる（6 節の「決める項目」4） |

## 4. 正典の確かめ

ukadoc の色の 2 項は、どちらもアンカーを挙げている。`requirements.md` の読みは正しい。

- `balloon_tooltip.font.color`（SSP 2.9.54）: 「バルーン選択肢・アンカー上のツールチップの文字色の取得。枠線も同じ色になる。」「balloon_tooltipがテキストを返したときに通知。」「Reference0以降: balloon_tooltipと同じ。」
- `balloon_tooltip.background.color`（SSP 2.9.54）: 「バルーン選択肢・アンカー上のツールチップの背景色の取得。balloon_tooltipがテキストを返したときに通知。」「Reference0以降: balloon_tooltipと同じ。」
- `balloon_tooltip`: 「バルーン選択肢上のツールチップ内容の取得。」「選択肢にマウスカーソルが乗った際に通知。」

色は `balloon_tooltip` が文字を返したときだけ尋ねる決まりである。アンカーの色を尋ねる場面があるなら、アンカーでも `balloon_tooltip` を尋ねていることになる。

## 5. 実装の案

### 案 A: 今のファイルを広げる

`char_watch.rs` にリンクの滞在を、`tooltip_turn.rs` にリンクの番と文字の決め方を足す。

- ✅ 新しいファイルが無く、報告の受け口と刻みの順をそのまま使える
- ❌ `tooltip_turn.rs` が約 650 行になり、対象ごとの分岐が混ざる
- ❌ `char_watch.rs` がバルーンの窓も扱い、名前と中身が合わなくなる

### 案 B: リンク用の見張りと番を別に作る

- ✅ キャラクター側のコードとテストに触れない
- ❌ 番と報告の受け口が 1 つしかないので、そのままでは動かない（3 節 e）。動かすには受け口を分ける変更が要り、利点が消える
- ❌ 要件 2.6・4.6 のために、結局はキャラクター側との調停が要る

### 案 C: 見張りは新しいファイル、番は共有

- 新しいファイル（例 `areka-input/src/link_hover.rs`）が、カーソルの下のリンク、滞在の鍵、`RestClock`、イベントの送出、出す文字の決め方を持つ。
- `watch_seat` が `tooltip_turn::advance` と `watch_rest` の前にそれを呼び、「リンクの上か」を受け取る。バルーンの窓は `collect_overs` が落とすので、集める処理も要る。
- `TooltipTurn` は対象の種類（当たり判定かリンク）を持つ。違いは、滞在の確かめ、問い合わせの中身、答えが無いときの進み方の 3 つに絞る。

長所と短所は次のとおり。

- ✅ 時計、番、描く部品を使い回し、対象ごとの決まりはファイルで分かれる
- ✅ `balloon.rs`・`steady.rs`・`areka-reactor` を変えずに済む見込み
- ❌ 番の型を変えるので、今のキャラクター側のテストで動きが変わらないことを確かめる必要がある

### kanade への入口（どの案にも共通）

| 案 | 中身 | 長所 | 短所 |
|---|---|---|---|
| K1 | 今ある `KanadeMsg::RaiseEvent`（`msg.rs:305`、`schedule/change.rs:88`） | 許可表に 2 語足すだけ。返事は a と同じ腕へ流れる | 定常以外や保留中は `warn!` で捨てる。マウスの送出の共通の道を通らないので、送れない場面の確かめと利用者の操作の履歴は別に要る |
| K2 | 専用の `KanadeMsg` を新しいファイルに足す | 記録と止める条件を専用にできる | 状態機械の入力、腕、テストが増える |
| K3 | `MouseEventKind` に足す | 時間の区間の止めがそのまま効く | マウスのイベントの Reference は 7 個の固定で、形が合わない |

### 規模とリスク

| 案 | 規模 | リスク | 理由 |
|---|---|---|---|
| A | M | 中 | 変更は少ないが、2 つの対象の分岐が 1 つのファイルで絡む |
| B | L | 高 | 報告の受け口から作り直す |
| C | M | 中 | 今ある型の上に足す。番の変更が着地済みのキャラクター側に触れる |

## 6. 設計の段へ渡すこと

勧める形は案 C と K1 の組み合わせである。

### 決める項目

項目 2 と 9 は要件の討議で決まった。2 は `OnMouseHover` と同じに置き換え、`\C` の返事だけ待ちを引き継ぐ（要件 1.5）。9 は行き先を出す（要件 3.7）。アンカーでも `balloon_tooltip` を尋ねる（要件 3.1）。

1. **kanade への入口**: K1 か K2。K1 なら、送れない場面の確かめを入力側で先に行い、`warn!` が日常的に出ないようにする。
2. **返事の扱い**: 3 節 a の 5 つのどれか。`\C` の返事をどうするかも含む。
3. **「動いた」の決め方**: 今は窓の中の位置の変化で決め、窓を初めて見たときも動いたことにする（`char_watch.rs:339`）。この決め方では、止まったカーソルの下にバルーンが出るか動いてくると、時計が始まりうる。要件 2.5 を満たすには、画面の座標で比べるか、初めて見たときを動きに数えない必要がある。
4. **時間の区間の止めの置き場**: `sakura-time-critical` は `Input::Mouse` の道だけを止め、ほかの道は通す（同 design の 4.4）。K1・K2 では、後に着地した側が 2 つのイベントの止めを足す。
5. **番の広げ方**: 対象の種類の持ち方と、記録の名前（`shell_tooltip_*` をそのまま使うか、共通の名前に変えるか）。
6. **リンクの鍵**: `PressedLink` から切り離す形。同じ選択肢を出す次の台詞を新しいリンクと見なすなら、台詞の番号（`RuntimeWiring::shown_talk_id`）を足す。
7. **箱のリンクの確かめの置き場**: `watch_rest` の前で 1 回だけ引くか。出ているキャラクターのツールチップを、リンクへ入った時点で消すか。
8. **文字の準備**: 答えは `display_text` を通し、行き先は改行とタブだけを空白に替えて `\n` でつなぐ。準備の場所を番の外へ出すか。
9. **送らなかった場合**（`None`・返信端が落ちた）に行き先を出すか。
10. **利用者の操作の履歴**: `OnMouseHover` は MCP の `wait_user_response` の履歴に入る。2 つのイベントも入れるか。
11. **着地の順**: `anchor-style-canon` は roadmap の順のとおり先。`sakura-time-critical` との順は決まっていない。

### 調べが要ること（Research Needed）

1. 切れ目の無い長い URL が 320 DIP の幅で折り返すか（要件 4.5）。
2. 止まったカーソルの下で窓が出るか動いたとき、`WM_MOUSEMOVE` が届くか（要件 2.5）。届いた移動は位置が同じでも溜めに積まれる（`wintf/src/ecs/window_proc/mouse_move.rs:353`）。
3. バルーンが手前へ上げ直された後も、ツールチップがその手前に残るか（要件 4.4）。
4. 箱のリンクの上で `OnMouseHover` が届くこと（3 節 b）の実機での確かめ。
5. SSP が、アンカーで `balloon_tooltip` を尋ねるか、ホバーの返事を待ちの間にどう扱うか。この分析では SSP を動かしていない。

### 一緒に直す一覧

- 許可表の固定テスト: `resources.rs` の 29 名のテスト、`events_tests.rs`、`areka-kanade/tests/kanade/steady_test.rs`
- イベントの一覧を名指しするほかのファイル: `areka-session/src/spine_tests/spine_conformance_script.rs`、`areka/src/install/desk_seat_pair_tests.rs`、`ukadoc-survey/src/evidence/candidates_tests.rs`
- 網羅台帳の 3 行、`doc/compat-architecture.md` §8、`doc/anchor-compat.md:116`、`book/`

## 7. `requirements.md` の食い違いと抜け

9 件とも、要件の討議で `requirements.md` に反映した。3 の「動いた」の決め方だけは設計の段で決める。

1. **1.5 と `\C`**: 1.5 は「`OnMouseHover` の返事と同じ決まり」と「待ちは置き換わる」を並べる。同じ決まりなら、`\C` で始まる返事は待ちを引き継ぐ。
2. **1.5 と 3.1・4.1**: `OnChoiceHover` に台本を返すと選択肢が消えるので、同じ機会のツールチップは出ないか、すぐ消える。作者が両方に答えると説明が見えない。このことが書かれていない。
3. **2.5 と今の時計**: 「カーソルが動くまで機会を設けない」は、今の「動いた」の決め方では満たせない場合がある（6 節の「決める項目」3）。
4. **2.6 の範囲**: `OnMouseEnter`・`OnMouseLeave`、カーソルの形、アニメーションの反応をどうするか書かれていない。
5. **2.6 と出ているツールチップ**: 当たり判定のツールチップが出た後にリンクへ入ったとき、いつ消すかが読み取れない。「ツールチップを出さず」は、出ている物を消すとも読める。
6. **2.7 の戻り**: 当たり判定の機会を使った後にリンクへ入って戻ったとき、もう 1 回機会が来るのかが書かれていない。今の時計のままなら来ない。
7. **3.7 の抜け**: 送らなかった場合と返信端が落ちた場合が無い（3 節 g）。4.1 の「送れない場面」で番が終わるなら実害は小さい。
8. **3.1 と正典の時機**: 正典は「乗った際」、要件は止まったとき。冒頭の表は正典の文を引くが、止まったときに尋ねるのが areka の決めであることを書いていない。要件 6.4 の互換の記録に載せる対象である。
9. **仮 1 と正典**: 4 節のとおり、正典の色の項はアンカーでも尋ねる形を前提にしている。要件に注記は在るが、決めは残っている。

## 8. 設計の段の調べと決め

種別は既存の仕組みの拡張（Light Discovery）。外部のライブラリは足さないので、ソースと隣の spec の文書だけを読んだ。使ったスキルは `kiro-spec-design` と `japanese-writing`。ビルド、テスト、ゴーストの起動はしていない。

### 6 節の項目の決め

| 6 節の番号 | 決め | 根拠 |
|---|---|---|
| 1 入口 | K1（`RaiseEvent`・GET・返信端なし）。送れない場面は入力側の止まりの時計の門で止める | `change.rs:88` の `warn!` は、門を通った後の入れ違いと、起動の挨拶の初めのごく短い間だけになる |
| 2 返事 | 定常の応答の腕に任せる | `RaiseEvent` の応答は `OnMouseHover` と同じ腕に届く |
| 3 動いた | 窓の中の位置と画面の位置の両方が変わったとき。初めて見た窓は、ほかの窓の前の刻みの位置と比べる | `PointerState` に画面の位置が無く、窓だけが動くと窓の中の位置が古いまま残る |
| 4 時間の区間 | 後に着地した側が `on_raise_event` の `drop_reason` の次で止める | `withholds_mouse` は `steady::on_mouse` だけに在る |
| 5 番 | 対象を `Region` と `Link` の型にする。当たり判定の記録の名前は変えず、リンクは `link_tooltip_*` | 実機の走りが `shell_tooltip_*` の字面を読む（`tooltip_hover.rs`） |
| 6 鍵 | `PressedLink` と、場所の内容が消された回数 | `\c` と次の台詞で進み、`\C` では進まない。`shown_talk_id` は `\C` でも変わる |
| 7 箱 | 席の見張りの前に 1 回引き、`Over.on_link` で渡す。入った刻みに消す | `plan_rest` の `closed` に載せると、使い切りの印が保たれる |
| 8 文字 | 出どころごとに準備してから `show` へ渡す | 行き先の `\n` の 2 字を改行にしないため |
| 9 送らなかった場合 | 行き先を出す | 要件 3.7 |
| 10 履歴 | 入れない | 下の訂正 |
| 11 順 | `anchor-style-canon` と同じ所を触らない | 同 design は `balloon.rs` を直し、この spec は触らない |

### 訂正

- 6 節の項目 10 の「`OnMouseHover` は MCP の `wait_user_response` の履歴に入る」は誤りである。`user_response.rs:101` が `MouseEventKind::Hover` で `None` を返すので、止まったことも出入りも入らない。

### まとめ方の検討

- **一般化**: 当たり判定とリンクは、機会、問い合わせ、表示、消去の流れが同じである。違いは対象の型 1 つに集めた。滞在は、当たり判定では出入りのイベントとアニメーションに結び付くので、共通にしない。
- **作るか使うか**: 止まりの時計、点の下のリンク、行き先、注文の線、Reference つきの照会は、どれも着地済みの物を使う。新しく作るのは、リンクの滞在と、動いたかの判定だけである。
- **減らした物**: kanade の新しい知らせの型、番の 2 つ目、OS のカーソルの位置の読み取り、`HoverState` の欄の追加は入れない。

### 選ばなかった案

- **`GetCursorPos` を毎 tick 読む**: ほかのアプリの上で動いた後にバルーンが下へ出ると、止まっていても動いたと数える。
- **初めて見た窓をいつも動いたと数える**（今の当たり判定の決め方）: 止まったカーソルの下にバルーンが出ると機会が来て、要件 2.5 に反する。
- **箱のリンクの間、`plan_rest` に「当たり判定の外」と渡す**: 使い切りの印は保たれるが、リンクが消えた後に数え直しが始まらず、要件 2.7 の「今と同じに働かせる」から外れる。

### 実機で確かめること（6 節の調べが要ること）

- 長い URL の折り返し: 描く側は幅の上限 320 と `TextWrapping::Wrap` を使う（`areka-reactor/src/reactor_thread/tooltip.rs:44`・`:300`）。切れ目の無い字で折り返すかは、実機の走りで見る。
- 止まったカーソルの下で窓が動いたときの `WM_MOUSEMOVE`: 届いても届かなくても、上の決め方では動いたことにならない。
- バルーンの上げ直しとの重なり、箱のリンクの上のイベント: 実機の走りで見る。
- SSP の振る舞いは測っていない。互換の記録にそう書く。

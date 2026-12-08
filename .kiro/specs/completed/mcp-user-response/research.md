# ギャップ分析: mcp-user-response

> 2026-12-07 `kiro-validate-gap`。基準は作業木の `e27f6f6bb`（main `8dfc7a88b` の上に spec の初期化だけ）。
> 入力: `requirements.md`（生成済み・未承認）・`brief.md` の最後の節「2026-12-07 棚卸51の再測定」・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C36 ⑥）。
> この文書は情報と選択肢を並べる。決めは要件の議論（`kiro-requirements-discussion`）と設計の段に回す。

## 1. 要約

- **土台はそろっている**: MCP の独自ツールの足し方は `doc/ssp-mcp/areka-tools.md` の ⑹ に手順があり（`OWN_TABLE` に 1 行・`ToolCall` の変種・`dispatch` の腕）、続き読みの形（種別・`since_id`・`max_count`・1 行の書式）は `get_log` がそのまま手本になる。後から答える口 `McpLater` も在り、`dump_surface`・`dump_balloon`・`sakurascript` などが使っている。
- **マウスの送りは 1 か所に集まっている**: クリック・ダブルクリック・ホイール・ドラッグ・移動はすべて `MouseWiring::send_mouse`（`crates/areka-input/src/lib.rs:288`）を通って kanade へ渡る。選択とアンカーは `choice_drain.rs` の `drain_choice_selections` が席ごとに送る。
- **一番大きい穴は「受け付けたか」を入力の側が知らないこと**: 選択の受理・棄却も、マウスの知らせを本当に SHIORI へ送ったか（`OnMouseClick` まで進んだか）も kanade の中で決まり、入力の側（`areka-input`）には返ってこない。kanade に触れないこのウェーブでは、要件 1.6（捨てられた押下を記録しない）と 3.1〜3.6（「SHIORI へ送った」を記録の条件にする）を字のとおりには満たせない（§4 の衝突 1・2）。
- **並走の約束の上の制約**: 候補の本番ファイル（`choice_drain.rs`・`drag.rs`・`lib.rs`・`click.rs`・`wheel.rs`・`handler.rs`・`tools/mod.rs`・`mcp/mod.rs`）はどれも `windows` クレートを使っていない（`lib.rs`・`balloon.rs` の `seat_windows` は `areka_placement` の mod 名で `windows` クレートではない）。ただし右ダブルクリックの送り手 `crates/areka/src/menu/trigger.rs`・兄弟の試験 `click_tests.rs`・`drag_test_support.rs` は `windows` を使うので触れない。時刻は `SystemTime` からの協定世界時の手計算になる（先例 `crates/areka-impl-watch/src/status.rs:269` の `civil`）。
- **規模と危険**: 規模 M（12〜18 タスクの見立てのまま）。危険は中（受理の揃え方と待ちの仕組みに設計の判断が要る。技術は既知）。

## 2. いまの姿（調べた所）

### 2.1 MCP の側

| 所 | 中身 | この spec との関係 |
|---|---|---|
| `crates/areka-mcp/src/tools/mod.rs:36` | `REPLY_WAIT = 10 秒`（本番は `crates/areka/src/main.rs:153` が渡す） | ツール 1 回の上限。`bridge::call`（`tools/bridge.rs:134` の `tokio::time::timeout`）がこの時間で `Pending` を落とし、以後の答えは捨てられる。待つ時間の上限はこの内に余裕を見て置く（要件 5.5・仮定 A8） |
| `crates/areka-mcp-bridge/src/config.rs:19` | 中継の上限 30 秒 | 10 秒より長いので中継は直さない（`structure.md` の中継の規律 ⑷ は `REPLY_WAIT` より長く待つツールのときだけ） |
| `tools/mod.rs:102` `OWN_TABLE: [_; 2]` | 独自のツールの表（`check_script`・`set_property`） | 1 行足し、長さを 3 へ。help（`help.rs`）と中継の組み込みの一覧（`all_specs`）は同じ表を読むので手で 2 か所に書く所は無い |
| `tools/mod.rs` `check_values` | 名前で振り分ける値の検査（今は `dump_balloon` の `hide` だけ） | 種別の名前の列・負の数の拒み（要件 8.1・8.2）はここへ腕を足す。`check.rs` の `check_arguments` は `enum` を配列の要素には当てず（`check.rs:56`）、`minimum` も見ないため |
| `crates/areka-mcp/src/handler.rs` `INSTRUCTIONS` | 4 文。独自ツールの案内が 2 文 | 要件 9.2 で 1 文足す。字のまま比べる試験 `tools_own_socket_tests.rs` の `FOUR_SENTENCES`（270 行付近）を直す。中継の試験は定数を読むので直さない |
| `tools/tools_own_tests.rs`・`tools_own_socket_tests.rs` | 本数 12・11 本目と 12 本目の名前を字で見る | 13 本へ。名前の重複 0 の検査が SSP の 10 本との重なりを見張る（要件 9.4 はこれで満たせる） |
| `crates/areka/src/mcp/mod.rs` | 受け口 `McpInbox`・後から答える置き場 `McpLater`・`dispatch` の網羅の `match`・`close` | `ToolCall` の変種を足すと `dispatch` の `match` が足し忘れをコンパイルで知らせる。`close`（59 行）は `McpLater` を外して預かった `ReplyTo` を落とす＝待ちの途中の終了は「areka is shutting down」になる（要件 5.9 はこの形で満たせる） |
| `mcp/mod.rs:139` `poll_later` | 預かった組を毎フレーム覗き、残る間は `TickWaker::new().wake()`（160 行）で次のフレームを起こす | 待ちを `McpLater` に預けると、待っている間は毎フレーム起きる（要件 5.8 は「待ちが 1 つも無い間」だけを縛るので違反ではないが、待機のメモリの対策の最中に毎フレームの仕事を足す形になる） |
| `crates/areka/src/mcp/get_log.rs` | 種別 → ゴースト → `since_id` → `max_count` の順の絞り込みと 1 行の書式 | 手本。ただし `ghost_name` は `resolve::resolve(.., Omitted::Reject)`（40 行）で解くので、**動いていないゴースト名はエラー**（`CANNOT_FIND`）。負の `since_id`・`max_count` は「絞らない」でエラーにしない |
| `crates/areka/src/mcp/resolve.rs` `listed_value` | 一覧に出す名＝descript の `name`、無ければルートフォルダの絶対パス | 記録に積むゴースト名と照らす相手 |

### 2.2 履歴の手本（`crates/areka-session/src/log_history.rs`・写すだけ・触らない）

- 形: プロセスに 1 つの `static STORE: Mutex<History>`。`History` は全種別で 1 本の通し番号（`last_id` は減らず使い回さない）と、種別ごとの `VecDeque<Arc<Record>>`（上限 `PER_KIND_CAP = 1000`）。読みは `snapshot(kind)` が排他の中で `Arc` を写し、深い複製は排他の外。
- 時刻は `windows::Win32::System::SystemInformation::GetLocalTime`（23 行・347 行・543 行）＝**写せない**（並走の約束 ⑵）。
- バイトの上限は無い（`log-history-byte-cap` が同じウェーブで足す）。こちらは要件 7.2 で自前に持つ。2 本の上限の決まり（全体の古い順に捨てるか、種別の中で捨てるか）を揃えるかは設計の判断。

### 2.3 選択とアンカーの道

```
バルーンの押下（balloon_pressed.rs）→ dispatch_selection（balloon.rs）→ ChoiceSelectionInbox
  → drain_choice_selections（choice_drain.rs・Input 段・席ごと）→ DispatcherMsg::Choice／Anchor
  → dispatcher（areka-ghost）→ kanade の on_choice／on_anchor（受理か棄却かはここで決まる）
```

- `choice_drain.rs` は「判断・フィルタ・重複排除をしない」と明記し（冒頭の doc）、届いたものを全件送る。席（`seat`）は手元にあり、`areka_placement::seat::seat_ghost_name(world, seat)` で名を引ける。記録の項目（種類・ID・ラベル・引数・`scope`）は `ChoiceSelection` にそろっている。
- kanade の選択の棄却（`crates/areka-kanade/src/schedule/steady.rs:225-300`）: 選択待ちの帳簿が無い・帳簿のトークが今のトークと違う・段の進行中（二重の確定）・候補に無い ID の 4 つ。非定常の相では `schedule/mod.rs` が先に棄却する。どれも `warn!` を残すだけで、入力の側へは返らない。
- 入力の側に在る近い手がかり: 文字の層の `TextLayerRuntime::settle_choices_at`（`crates/areka-emo-text/src/actor.rs:569`）は、私有の欄 `choice_wait_open`（文字の線の `ChoiceWaitBegan` で真）が偽なら何もしない＝「選択待ちの前の押下」を見分けている。ただし欄は外から読めず、結果も返さない。
- アンカーの棄却は「定常でない」の 1 つだけ（`schedule/anchor.rs` の `on_anchor`）。

### 2.4 `\q[…,script:…]` の今の振る舞い

- 判定は `script_body`（`crates/areka-kanade/src/schedule/choice.rs:44`・`id.strip_prefix("script:")`・大文字小文字を区別）と `plan_cascade`。
- `script:` の後が空: SHIORI へイベントを送らず、新しいトークも始めず、`ResolveChoice` だけを出す（`steady.rs` の `CascadePlan::Script` の腕・`steady_choice_script.rs` の `begin` が `None`）。記録は `warn!(event = "choice_script_empty")`。
- `script:` の後がある: 新しいトークとして再生する（`choice_script_started`）。
- **3 番目以降の引数がある**: どちらの場合も `warn!(event = "choice_script_unused_args")`（`steady_choice_script.rs:31`）を残す。warn は `log_history` の振り分けで **error 種別**になる＝要件 2.3 の「`\q[タイトル,script:,r2,r3]` で答えを見分ける」使い方は、選ぶたびに `get_log` の error に 1 行ずつ積む。
- つまり要件 2.1・2.2・2.4 は今の kanade のままで満たせる。入力の側が `script:` の印（要件 1.3・1.4）を付けるには、`"script:"` の綴りを `areka-input` に**もう 1 か所**持つ必要がある（kanade の関数は `pub(crate)`）。

### 2.5 マウスの道

| 種別 | 送る所 | 入力の側で送らない場合 | kanade の側で送らない場合 |
|---|---|---|---|
| クリック | `click.rs` `on_char_pointer_released` → `MouseEventKind::ButtonUp { button, second_of_double }` | 他の窓・箱の選択肢・ドラッグ・窓の外（`judge_release`） | 非定常・閉じの握手の保留・切替の保留（`steady.rs:76-94`）。さらに `OnMouseUp` に台本が返ると `OnMouseClick` へ進まない（`mouse_events.rs` の `mouse_click_chain_stopped`）。2 回目の解放は `OnMouseClick` の系を送らない（`plan_click`） |
| ダブルクリック | `lib.rs` `send_double_click`（左は即・右は預かってメニュー側 `crates/areka/src/menu/trigger.rs:384` が `send_pending_right_double_click` で送る） | 中・拡張ボタン・預かりを捨てたとき | 同上（非定常・保留） |
| ホイール | `char_watch.rs:254-256`（間引きの純関数は `wheel.rs` の `plan_wheel`） | 100 ms の溜め・合計 0 | 同上 |
| ドラッグ | `drag.rs` `notify_drag` | 対象違い・スコープなし・窓の位置なし | 同上 |
| 移動 | `lib.rs` `plan_and_send_move`（スコープごとに 100 ms の間引き `throttle.rs:23`） | 間引き | 同上 |
| 出入り（範囲外） | `char_watch.rs:65-67`（`"hover"`） | — | — |

- 5 種別とも最後は `MouseWiring::send_mouse(&self, input, kind_name)`（`lib.rs:288`）を通る。ここに 1 か所で積めば要件 3.7（送った値と記録の値の一致）は形で保たれる。ただし `MouseWiring` は席もゴースト名も持たず、`send_pending_right_double_click(&mut self, ..)`（`lib.rs:315`）は World を持たない呼び手（`trigger.rs`＝`windows` を使うので触れない）から呼ばれる。
- `MouseWiring` は `wire_mouse_input`（呼び手 `crates/areka-session/src/ghost_session_runtime.rs:37`）で作られ、`seat_route::bind_pending_input`（`seat_route.rs:74`・World と席を持つ）が席の表へ移す。
- 入力の側で分かるのは「kanade へ渡した」まで。「SHIORI へ送った」は分からない。

### 2.6 出どころ（エージェントが出した台本か）

- MCP の `sakurascript` は `KanadeMsg::SstpSend` で送り、kanade の中で `SstpAsk::mcp_send`（`schedule/sstp.rs:45`・`RequestOrigin::MCP_SEND_TRANSLATE`・`TalkSender::Tool("sakurascript")`）が付く＝**kanade の中では出どころを区別している**。
- しかしその印はトークの選択肢の帳簿にも、文字の層にも、`ChoiceSelection` にも載らない。入力の側で見分ける道は今は無い（仮定 A2 のとおり `script:` の印で見分けるしかない）。将来 kanade に触れる spec なら、受理の時点で出どころを付けられる。

### 2.7 その他

- `\__q` は今の areka で**選択肢にならない**: `crates/areka-parsers/src/sakura/decode.rs:469` が「知らないタグ」として `Raw` にする。作るのは未着手の `range-choice-tag`（同じウェーブに置けない相手）。
- 時刻: `areka-input` の依存に時刻のクレートは無く、`Cargo.toml` に触れないので足せない。`std::time::SystemTime` → UNIX 秒 → 協定世界時の暦への手計算（先例 `areka-impl-watch/src/status.rs:269`・依存にできないので写す）。`get_log` は現地時刻を分まで出すので、2 つのツールで時刻の見え方が違う。
- ゴースト名: `seat_ghost_name` が返す `GhostSeatNames.name` は「descript の `name`、無ければ**フォルダ名**」（`crates/areka-session/src/ghost_seats.rs:150`）。MCP の `listed_value` は「`name`、無ければ**ルートの絶対パス**」。`name` の無いゴーストで食い違う。
- `structure.md:416` の「本番のツールは `tools::all_entrances` の 11 本」は既に古い（今 12 本）。この spec で 13 本になる。

## 3. 要件と資産の対応

| 要件 | 使える資産 | 穴 | 印 |
|---|---|---|---|
| 1.1〜1.2 選択・アンカーの記録 | `choice_drain.rs` の `ChoiceSelection`・`seat_ghost_name` | 履歴の入れ物（新規）・積む 1 行 | Missing |
| 1.3〜1.4 `script:` の印 | kanade の `script_body` の綴り | 入力の側に同じ綴りを持つ（2 か所目） | Missing／Constraint |
| 1.5 全部を記録 | — | — | 済み（入力の側で積めば自然に全部） |
| 1.6 捨てられた押下を記録しない | 文字の層の `choice_wait_open`（私有） | 入力の側は受理を知らない。kanade に触れない | **Constraint（衝突 1）** |
| 2.1〜2.2・2.4 `script:` の扱い | kanade の今の振る舞い | 無し（変えない） | 済み |
| 2.3 `script:,r2,r3` の引数を記録 | `ChoiceSelection.references` | 選ぶたびに `choice_script_unused_args` の警告が error の記録に積まれる | Constraint |
| 2.5 アンカーに `script:` を設けない | kanade の `plan_anchor` | 無し | 済み |
| 3.1〜3.5 マウスの記録 | `send_mouse` の 1 か所・各呼び手 | 「SHIORI へ送った」は入力の側で分からない。積む所でゴースト名が要る | **Constraint（衝突 2）**・Missing |
| 3.6 送らなかった操作を記録しない | 入力の側の判定（`judge_release`・間引き） | kanade の側の棄却は見えない | Constraint（衝突 2） |
| 3.7 値の一致 | 同じ `MouseInput` から積む | — | 形で満たせる |
| 4.1〜4.11 読むツール | `get_log` の絞り込みと書式・`OWN_TABLE` | 新しいツール 2 ファイル＋兄弟の試験 | Missing |
| 4.6・8.3 動いていないゴースト名 | — | `get_log` は動いていない名をエラーにする（仮定 A4 の「`get_log` と同じく」と食い違う）。独自の照合が要る | **Constraint（衝突 3）** |
| 4.8 時刻（協定世界時） | `SystemTime` | 暦の手計算 | Missing |
| 5.1〜5.6 待つ | `McpLater`・`TickWaker::wake_after` | 待ちの置き場と期限 | Missing（設計の判断） |
| 5.7 再生を止めない | 待ちは MCP のスレッドと UI の覗きだけ | — | 形で満たせる |
| 5.8 待ちが無い間は毎フレームの仕事をしない | `McpLater` は空なら起こさない | — | 満たせる |
| 5.9 終了で打ち切り | `mcp::close` が置き場を外す | 別の置き場を作るなら `close` に足す | 満たせる |
| 6.1〜6.4 振る舞いを変えない | 積むのは送った後に横で | — | 満たせる |
| 7.1〜7.6 上限・取りこぼし | `History` の形 | 種別ごと 256・全体 1 MiB・1 項目 1,024 文字・取りこぼしの印（種別ごとに捨てた番号の最大を持つなど） | Missing |
| 8.1〜8.2 引数の誤り | `check_values`（`dump_balloon` の先例） | 腕を 1 本足す。負の数は `get_log` と違ってエラー | Missing |
| 8.4 ゴースト 0 体 | 履歴はゴーストの外 | — | 満たせる |
| 9.1〜9.4 説明と文書 | `areka-tools.md` ⑹・`SUMMARY_JA`・`INSTRUCTIONS` | 文と節を足す・試験の字の比べを直す | Missing |
| 要件 1.1 の `\__q` | — | `\__q` は今は選択肢にならない（`range-choice-tag` 待ち） | Unknown／Constraint |

## 4. 要件と並走の約束・今のコードの衝突

1. **捨てられた押下（要件 1.6・仮定 A3）**: 受理・棄却は kanade の `on_choice`（`steady.rs:225-300`）と `schedule/mod.rs` の相の判定で決まり、入力の側へ返らない。`choice_drain.rs` は全件を素通しする設計（冒頭の doc）。kanade はこのウェーブでは触れない（C36 の約束 ⑷）。入力の側だけでできるのは近似（§5 の案 A-1・A-2）で、「選択待ちの前の押下」は文字の層の私有の欄 `choice_wait_open`（`areka-emo-text/src/actor.rs:316`）を外へ出せば揃えられるが、`busy`・候補に無い ID・トークの食い違い・非定常は揃わない。しかも `areka-emo-text` の `actor.rs` は ⑥ の触るファイルの一覧に無い（`windows` は使っていないので約束 ⑵ には触れない。③ `dwrite-metrics-cache-cap` は同じクレートの `draw_metrics.rs` で、ファイルは重ならない）。
2. **マウスの「送った」（要件 3.1〜3.6）**: 入力の側は `MouseInput` を kanade へ渡すまでしか知らない。kanade は非定常・閉じの保留・切替の保留で捨て（`steady.rs:76-94`・`schedule/mod.rs:247-258`）、クリックは `OnMouseUp` に台本が返ると `OnMouseClick` を送らず（`mouse_events.rs`）、2 回目の解放は `OnMouseClick` の系を送らない（`plan_click`）。要件の契機「`OnMouseClick` を送った」は入力の側では観測できない。言い換え（「areka がゴーストへクリックの知らせを渡した」）にするか、kanade の着地を待つかの判断が要る。
3. **動いていないゴースト名（要件 8.3・仮定 A4）**: 仮定 A4 は「`get_log` と同じく、動いていないゴースト名でもエラーにしない」と書くが、`get_log` は動いていない名を `resolve(.., Omitted::Reject)`（`crates/areka/src/mcp/get_log.rs:40`）で解き、`Cannot find active ghost from specified name` で断る。要件 8.3 を保つなら、このツールは `resolve` を使わず、記録に積んだ名との直の照合（大文字小文字・前後の空白・本体側名・パスの扱い）を自前で持つ。仮定 A4 の文言は直す必要がある。
4. **右ダブルクリックの送り手が `windows` を使う**: `crates/areka/src/menu/trigger.rs:384` は `windows` クレートを使う（約束 ⑵ で触れない）。積む所を `send_pending_right_double_click` の呼び手に置けないので、`areka-input` の中（`send_mouse` か `send_pending_right_double_click` の中身）で積む必要があり、そこでは World が無い＝ゴースト名を `MouseWiring` に持たせる（`seat_route::bind_pending_input` で入れる）などの形が要る。
5. **触るファイルの一覧との食い違い**: ホイールを kanade へ渡すのは `wheel.rs` ではなく `char_watch.rs:254-256`（`wheel.rs` は間引きの純関数だけ）。`char_watch.rs` は `windows` を使っていないが、roadmap の ⑥ の一覧に無い。案 A-1 なら `balloon.rs` か `areka-emo-text/src/actor.rs` も一覧の外。
6. **兄弟の試験が `windows` を使う**: `crates/areka-input/src/click_tests.rs`・`drag_test_support.rs`・`cursor_answer_tests.rs` は `windows` クレートを使う。積む 1 行の試験は新しい兄弟のファイルに置き、`windows` を使わない形で組む（既存の支えを読むだけなら新しい `use windows` にはならない）。`choice_drain.rs` の試験は本番ファイルの中の古い形（`mod tests { … }`）で、新しい試験は兄弟のファイルへ置く規約（`structure.md` の Unit Tests）。
7. **`\__q`（要件 1.1）**: 今の areka では `\__q` は知らないタグ（`decode.rs:469`）。選ばれることが無いので、この spec の中では確かめられない。`range-choice-tag` の着地で自然に積まれる（`SpanKind::Choice` に乗るなら）。要件から外すか「着地したら積まれる」と書くかの判断。
8. **`script:,r2,r3` の警告（要件 2.3）**: kanade は引数つきの `script:` を選ぶたびに `choice_script_unused_args` を warn で残す（`steady_choice_script.rs:31`）＝`get_log` の error に 1 行。kanade に触れないので消せない。要件 2.3 の使い方を勧めるか、案内（要件 9.1・9.3）でラベルや ID の本文で見分ける形（`\q[はい,script:]` のラベルで見分ける・`script:\![raise,…]` は使わない など）を勧めるかの判断。
9. **時刻（要件 4.8・仮定 A5）**: 協定世界時は標準ライブラリで出せる（衝突ではない）。ただし `get_log` は現地時刻・分まで、こちらは協定世界時・秒まで、と 2 つの areka 独自の読み口で時刻の形が違う。

## 5. 実装の案

### 5.1 履歴の置き場

- **案 H-1 `areka-input` の新しいファイルに `static` の置き場（`log_history` と同じ形）**: 積む所に World が要らないので、`send_mouse`（`&self`）でも積める。読む側（`crates/areka/src/mcp/` の新しいファイル）は `areka_input` の関数を呼ぶだけ。試験は入れ物の型を直に作って確かめる（`History::new()` と同じ）。✅ 積む所の自由が大きい・手本と同じ形。❌ プロセスに 1 つの状態（並走する試験の間で混ざる→試験は入れ物の型で確かめ、置き場の口は薄く）。
- **案 H-2 World の資源（UI スレッドの `Resource`）**: 読む側も積む側も UI スレッド。✅ 試験の World ごとに分かれる。❌ `send_mouse`・`send_pending_right_double_click` は World を持たないので積めない（衝突 4）＝呼び手ごとに積む（5 か所＋右ダブルクリックの道は別の手当て）。
- **案 H-3 置き場を `areka-session` に置く**: `areka-session` は `areka-input` の上の層で、入力の側から積めない（brief の判断どおり外す）。

### 5.2 選択の受理を揃える（衝突 1）

- **案 A-0 押下を全部積む（要件 1.6 を改める）**: `choice_drain.rs` で送った後に積む。記録の意味は「利用者が押した」になり、kanade が捨てた押下（選択待ちの前・二重）も積まれる。✅ 最小・kanade の判断を複製しない。❌ エージェントが「選ばれた」と誤読しうる（再生の途中で押された選択肢など）。
- **案 A-1 文字の層の「選択待ち」で揃える**: `TextLayerRuntime` に `choice_wait_open` を読む口を足す（または `settle_choices_at` が済ませたかを返す）、`dispatch_selection`（`balloon.rs`）でその答えを `ChoiceSelection` に添える／選択待ちの前の押下を積まない。✅ 主な食い違い（待ちの前の押下）を除ける・二重の押下は既に済みの行が押せなくなる仕組みで出にくい。❌ `areka-emo-text/src/actor.rs`・`balloon.rs` が触る一覧の外（衝突 5）。kanade の残りの棄却（候補に無い ID・トークの食い違い・非定常）は揃わない。文字の線と kanade の順の微妙な食い違いが残る。
- **案 A-2 記録に「受理は未確定」の印を付ける**: 押下を全部積み、文字の層の答えを「待ちの中か」の欄として添える。エージェントが読み分ける。✅ 情報を捨てない。❌ 読む側が判断を持つ。
- **案 A-3 kanade の着地を待つ**: kanade の受理の点（`choice_accepted`・`anchor_accepted`）から知らせを出す。✅ 要件 1.6 と 3.x を正しく満たす・出どころ（MCP の台本か）も付けられる。❌ このウェーブでは不可（約束 ⑷）。spec を止めるか、範囲を割るかになる。
- 却下に近い案: tracing の `choice_accepted` の出来事を記録の層で拾う（ログを API にする・`log_history.rs` の層の仕組みを写すことになる）。

### 5.3 マウスの「送った」（衝突 2）

- **案 M-1 「kanade へ渡した」を記録の契機にする（要件 3.x の言い換え）**: `send_mouse` が成功した後に積む。クリックは `ButtonUp` を「クリック」として積み、2 回目の解放か（`second_of_double`）を添える（`OnMouseClick` まで進んだかは載らない）。
- **案 M-2 呼び手ごとに積む**: 5 か所（`lib.rs` の移動とダブルクリック・`click.rs`・`drag.rs`・`char_watch.rs`）で World からゴースト名を引いて積む。右ダブルクリックは `send_pending_right_double_click` の中で積む必要があり、案 H-1＋`MouseWiring` の名の欄が要る。
- **案 M-3 `send_mouse` の 1 か所で積む**: `MouseWiring` に席かゴースト名を持たせる（`bind_pending_input` で入れる）。呼び手を変えずに 5 種別と右ダブルクリックを覆う。出入り（`"hover"`）は種別で外す。✅ 1 か所・取りこぼしが出ない。❌ `MouseWiring` の形が変わる（試験の構築子 `with_clock` などに波及）。ゴースト名の替わり（読み直しで名が変わる）を `bind` の時点で固める。

### 5.4 待つ

- **案 W-1 `McpLater` に預ける**: 覗く関数が「条件に合う記録の最新番号が `since_id` を超えたか・期限を過ぎたか」を見る。✅ 既存の口・`close` で終了中の答えになる。❌ 待っている間は `poll_later` が毎フレーム起こす（`mod.rs:160`）＝最長 N 秒の毎フレームの仕事。待機のメモリの対策（最優先）の測りと重ならないか確かめが要る。
- **案 W-2 待ちの置き場を別に持ち、積んだときと期限に起こす**: `crates/areka/src/mcp/` の新しいファイルに待ちの列を持ち、積む側が `TickWaker::new().wake()`、期限は `TickWaker::wake_after`（`char_watch.rs` に先例）。答えは MCP の受け口を汲む系（`drain`）で返す。✅ 待っている間も毎フレーム起きない。❌ `mcp/mod.rs` の `close` と `drain` に足す・置き場が 2 つになる。
- **案 W-3 MCP のスレッド（tokio）で待つ**: 履歴の置き場に `Condvar`／通知を持たせ、`areka-mcp` の側で待つ。❌ `areka-mcp` は `areka-actor` だけに依存する葉（`structure.md:415`）で、履歴を読めない。登録の口（`all_entrances`）の形を変える要がある。推さない。
- 上限: `REPLY_WAIT`（10 秒）の内。往復と UI スレッドの 1 フレームの遅れを見て 8〜9 秒が候補（仮定 A8）。

### 5.5 全体の組み方

- **案 A（既存を伸ばす）**: `choice_drain.rs`・`lib.rs` などに履歴の型まで書き込む。❌ `choice_drain.rs` は 500 行で「判断しない」設計の層。推さない。
- **案 B（新しい部品）**: `areka-input` に履歴の新しいファイル（入れ物・上限・取りこぼし・時刻）と兄弟の試験、`areka-mcp` にツールの定義、`crates/areka/src/mcp/` に答えと待ち。既存のファイルには積む 1 行と登録の行だけ。
- **案 C（組み合わせ・推す形の候補）**: 案 B の部品に、積む所は案 M-3（`send_mouse`）＋`choice_drain.rs` の 1 行、受理は案 A-0 か A-1（議題）、待ちは案 W-1 か W-2（設計の判断）。

## 6. 規模と危険

- **規模: M**（12〜18 タスク）。履歴の入れ物と上限（試験を含めて 3〜4）・積む所（3〜4）・ツールの定義と答え（3〜4）・待ち（2〜3）・文書と案内（1〜2）。brief の見立てと同じ。
- **危険: 中**。技術は既知の形（`log_history`・`get_log`・`McpLater`）だが、受理の揃え方（衝突 1・2）は要件の意味を変えうる判断で、待ちの仕組みは待機のメモリの対策と同じ時期に毎フレームの仕事を足しうる。

## 7. 設計へ持ち越す調べもの（Research Needed）

1. `ChoiceWaitBegan`（文字の線）と `Input::ChoiceWaiting`（kanade）の順の関係: 文字の層が「待ちの中」と見た押下を kanade が「待ちの前」として捨てる窓があるか（案 A-1 を取るときだけ）。
2. 席のゴースト名の替わり: 読み直し・切替で `GhostSeatNames` が替わるとき、`MouseWiring` が作り直されるか（案 M-3 で名を `bind` の時点で固めるときの前提）。
3. 待ちを `McpLater` に預けた場合の毎フレームの確保（覗く関数の中で確保が出ないか）と、`idle-alloc-churn` の測りとの重なり。
4. 協定世界時の暦の計算の試験（うるう年・2100 年など・先例の `civil` の試験の有無）。
5. 全体 1 MiB の数え方（文字列の長さの合計か、入れ物の確保も含めるか）を `log-history-byte-cap` の設計と揃えるか。

## 8. 要件の議論へ渡す議題（答えで作業が変わるもの）

1. **選択の受理をどこで揃えるか**（衝突 1）: 案 A-0（押下を全部積み、要件 1.6 を「押した」の意味へ改める）／案 A-1（文字の層の選択待ちで揃える・一覧の外の 2 ファイルに触れる）／案 A-3（kanade の着地を待つ＝このウェーブから外す）。
2. **マウスの記録の契機**（衝突 2）: 「SHIORI へ送った」を「kanade へ渡した」に言い換えるか。クリックに「2 回目の解放か」を添え、`OnMouseClick` まで進んだかは載らないと書くか。
3. **動いていないゴースト名**（衝突 3）: 要件 8.3（エラーにしない）を保ち仮定 A4 の「`get_log` と同じく」を直すか、`get_log` と同じくエラーにするか。名の照合の規則（本体側名・ルートのパス・`name` の無いゴーストのフォルダ名とパスの食い違い）。
4. **`script:,r2,r3` を勧めるか**: 選ぶたびに error の記録に警告が 1 行積まれる。案内ではラベルで見分ける形を勧めるか。
5. **`\__q` を要件に残すか**: 今は選択肢にならない（`range-choice-tag` 待ち）。
6. **時刻の形**: 協定世界時・秒まで（仮定 A5）でよいか。`get_log` の現地時刻・分までとの違いを案内に書くか。
7. **触るファイルの一覧の改め**: `char_watch.rs`（ホイールの送り）を加え `wheel.rs` を外す。案 A-1 なら `balloon.rs`・`areka-emo-text/src/actor.rs` を加える（同じウェーブの ③ とはファイルが重ならないことを確かめて roadmap の ⑥ の行を直す）。
8. **待ちの仕組み**（設計の判断だが要件 5.8 の読み方に関わる）: 待っている間の毎フレームの起こしを許すか（案 W-1）、積んだときと期限だけ起こすか（案 W-2）。待つ時間の上限の値（8〜9 秒）。
9. **負の数の扱い**: `get_log` は負の `since_id`・`max_count` を「絞らない」で通す。この spec は要件 8.2 でエラーにする（揃えないことを確かめる）。
10. **取りこぼしの印の粒度**: 種別で絞って読むとき、別の種別の捨てた記録で「取りこぼし」と言わないよう、種別ごとに捨てた番号を持つか（要件 7.4 の読み方）。

## 9. 次の段

- 要件の議論（`/kiro-requirements-discussion mcp-user-response`）で §8 の議題を決め、`requirements.md` を直す（特に 1.6・3.1〜3.6・8.3・仮定 A3／A4）。
- そのうえで `/kiro-design mcp-user-response`。設計の段では §7 の調べものと、§5 の案 C の組み合わせを詰める。

## 10. 要件の議論から設計へ回した事項

1. **待ちの仕組み**: 要件 5.8 を「待っている間も、積んだときと期限のほかに起きない」と改めた（変わった時点が分かるので押し出しで起こす）。§5.4 の案 W-2（積む側が起こし、期限は `TickWaker::wake_after`）を土台に詰める。案 W-1（`poll_later` の毎フレームの覗き）は取らない。待つ時間の上限の値（8〜9 秒の候補）も設計で決める。
2. **履歴の置き場と積む所**: §5.1 の案 H-1（`areka-input` の新しいファイルの置き場）と §5.3 の案 M-3（`send_mouse` の 1 か所＋`choice_drain.rs` の 1 行）を土台に、`MouseWiring` にゴースト名を持たせる形（§7 の 2）を詰める。選択とアンカーの受理をどの段で拾うかは要件の議題 1 の答えで決まる。
3. **ゴースト名の値**: 記録に積む名を MCP の一覧の値（`listed_value`＝`name`、無ければルートの絶対パス）と揃えるか（`seat_ghost_name` は `name` が無いとフォルダ名）。照合の規則は要件の議題の答えに従う。
4. **バイトの数え方と握る大きさ**: `log-history-byte-cap` の要件（同じウェーブ）と同じく、数えるのは文字列の UTF-8 の長さの和、切った後は確保を縮めて数えた長さより大きな領域を握らない形にそろえる。
5. **協定世界時の暦の計算と試験**（§7 の 4）。
6. **触るファイルの一覧の改め**: `char_watch.rs` を加え `wheel.rs` を外す（§4 の 5）。議題 1・3 の答えで kanade・文字の層に触れるなら、そのファイルも加える。roadmap の C36 ⑥ の行は設計の確定で直す。
7. **steering の古い本数**: `structure.md` の「本番のツールは 11 本」（今 12 本・この spec で 13 本）を実装で直す。
8. **要件の議論の決めが設計へ渡すもの**: 選択・アンカーは kanade が受けたものだけ（決め D3）＝受けを拾う段（kanade の受理の点・`ResolveChoice` の流れ・文字の層）を設計で比べる。「使われない引数」の警告を止める（決め D4）＝`crates/areka-kanade/src/schedule/steady_choice_script.rs` に触れる。kanade に触れるなら、同じウェーブで kanade を触る `sakura-raise-directive`（`msg.rs`・`schedule/events.rs`・`request_origin.rs`）とファイルが重ならないことを確かめ、伝言で順を合わせて roadmap の C36 の約束 ⑷ の行を直す。

## 11. 設計の段の調べと決め（2026-12-07 `kiro-spec-design`）

### 11.1 要約

- **Feature**: `mcp-user-response`
- **Discovery Scope**: Extension（既存の kanade・入力の層・MCP の層への追加）。調べは light（新しい外部の依存なし・Web の調べは不要）。
- **使ったスキル・規則**: `kiro-spec-design` の `design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`。兄弟 spec のメモ `log-history-byte-cap-shape-for-mcp-user-response.md`（「設計の段で確定した形」の節）を写した（コードは共有しない）。
- **主な発見**:
  - kanade の受理の点（`steady.rs` の `on_choice` の受理の腕・`anchor.rs` の `on_anchor`）は sibling の持ち場の外だが、副作用は `Action`（`schedule/types.rs`）と殻（`actor.rs` の `execute_batch`）を通す作りで、どちらも `sakura-raise-directive` の持ち場。
  - kanade から UI 側への既存の線 `KanadeNotice` は、受け手の網羅の `match`（`areka-session/src/ghost_session_handle.rs` の `notice_kind`）が `windows` を使うファイルにあり、変種を足せない。
  - `KanadeConfig::ghost_name` は `get_active_ghost_list` と同じ一覧の値（`areka_ghost::config::listed_name`）を既に持つ。kanade にはプロセスに 1 つの静的な値の先例（`online::PROCESS`）がある。
  - マウスの 5 種別と出入りは全部 `MouseWiring::send_mouse` を通る。`wire_mouse_input` の本番の呼び手 `areka-session/src/ghost_session_runtime.rs` は実行系（`mount()`）を持つ。
  - 受理の一括は `[ShioriRequest]`・`[ResolveChoice, StartTalk?]` で、棄却は「状態不変・`Action` 無し」。`Action` を網羅で読む本番のコードは `execute_batch` だけ（試験は 3 ファイル）。
  - `ReplyTo` は `Send` で後から送れる。`McpLater` は残る間は毎フレーム tick を起こす。`TickWaker::wake_after` は全体で最も早い 1 つだけを預かる。
  - `areka` にも `areka-input` にも `serde_json` は無い（`Cargo.toml` に触れないので足せない）＝答えの文字列の逃がしは手で書く。

### 11.2 受理を拾う段の比べ（決め D3）

| 案 | 中身 | 長所 | 短所 | 結論 |
|---|---|---|---|---|
| K-1 `Action::Answered`＋殻が外の口へ | 受理の腕が一括の末尾に `Answered` を足し、殻が `ghost_name` を添えて kanade の `OnceLock<fn>` の口へ渡す。口は入力の層が設置する | 一次情報（受理）そのもの・状態機械は純粋なまま・`script:` の判定を写さない（`plan_cascade` の結論を使う） | `types.rs`・`actor.rs`（sibling の持ち場）に足す・受理の一括を丸ごと照合する既存の試験を直す | **採る** |
| K-2 `KanadeNotice` に変種 | 既存の kanade → UI の線に乗せる | 席とゴーストが UI 側で分かる | 受け手の網羅の `match` が `windows` を使うファイル（触れない） | 却下 |
| K-3 `ResolveChoice` の流れ | 解決の指示を拾う | kanade を触らない | ラベル・引数・席が無い・カスケードの後まで遅れる・アンカーに無い | 却下 |
| K-4 一括が空でないことから受理を推す | `step` の出口で入力と一括を見る | `Action` を足さない | 暗黙の推論・`schedule/mod.rs`（sibling）を触る | 却下 |
| K-5 受理の腕から直に静的な口を呼ぶ | `steady.rs` の中で `publish` | `types.rs`・`actor.rs` を触らない | 状態機械が副作用を持つ・ゴースト名が手元に無い | 却下 |
| K-6 tracing の `choice_accepted` を層で拾う | ログを API にする | kanade を触らない | 記録の絞りに依存・引数の列を運べない | 却下 |

- 置く順: `Answered` は受理の一括の**末尾**。殻は順に実行するので、SHIORI への GET を出した後に積む＝要件 6.4 を構造で満たす。

### 11.3 履歴の置き場（§5.1 の H-1 を採る）

- 置き場は `areka-input` の新しいモジュール `user_response`（`static Mutex`）。kanade は依存の向きで届かないので、kanade の口（関数ポインタ）へ `push_answer` を設置する（`wire_mouse_input` が冪等に呼ぶ）。
- 記録の本体は kanade の型をそのまま持つ（`ResponseBody::Answer(AcceptedAnswer)`・`ResponseBody::Mouse(MouseInput)`）＝写しの型を作らず、要件 3.8 の値の一致を形で保つ。
- 上限の形は兄弟 `log-history-byte-cap` の確定した形に揃える: `fit_text`（1,024 字＋` ...(truncated)`＋`shrink_to_fit`・冪等）を記録を作る所で当てる・種別ごとの `bytes` を積む／捨てるで加減・積んでから「件数か バイトが上限を超える間」先頭を捨てる・tracing を呼ばない・const の確かめ・試験で `capacity() == len()`。
- 違い: 積む入口が `push_answer`／`push_mouse` の 2 つだけで、どちらも記録を作るのが置き場のモジュールの中なので、`push` 側で 2 度当てる必要は無い。ゴースト名は `Arc<str>`（読むだけの値を共有）。
- 引数の数に上限が無いと「積んだばかりは残す」と「256 KiB 以下」が両立しない。32 個に絞る仮定を置き、議題にした（設計の OPEN QUESTION 2）。

### 11.4 待ち（§10.1 の W-2 を詰めた）

- 置き場は本体の World の NonSend `ResponseWaits`。`mcp::install` が置き、`close` が外す（`ReplyTo` が落ちて "areka is shutting down"）。
- 積む側は「起こす種別の集合」`wake_kinds` に入る種別のときだけ `TickWaker::new().wake()` を呼ぶ（待ちが無い・見ていない種別では起こさない）。期限は `wake_after`。覗きは `drain` の末尾で、置き場が空なら即抜ける。`wake_after` は最も早い 1 つだけを預かるので、覗くたびに残る最も早い期限を入れ直す。
- 登録は「起こす集合を先に入れてから照会」の順で、照会と積みの間に積まれた記録で起こされない窓を作らない。
- 却下: `McpLater`（待つ間は毎フレーム起きる）・MCP のスレッドで `Condvar` で待つ（`areka-mcp` は履歴を知らない葉）・待ちごとにスレッドを起こす（ゴースト名の解決は UI スレッドの World が要り、置き場が 2 か所に割れる）。
- 上限 `WAIT_CAP` は 8 秒（`REPLY_WAIT` 10 秒に 2 秒の余裕を const で確かめる）。

### 11.5 ゴースト名

- 答えは kanade の `KanadeConfig::ghost_name`（一覧の値）。マウスは `wire_mouse_input` に名の引数を足し、`ghost_session_runtime.rs` が `areka_ghost::config::listed_ghost_name(runtime.mount())`（`pub` にする）を渡す＝両方とも実行系の起動の時点の同じ作りの値。`seat_ghost_name`（`name` が無いとフォルダ名）は使わない（§2.7 の食い違いを避ける）。
- 照合は `resolve(.., Omitted::Reject)` で解いた `listed_value` に `fit_text` を当ててから比べる（記録の名と同じ切り方）。

### 11.6 Synthesis（一般化・作るか借りるか・簡素化）

- 一般化: 選択肢とアンカーは同じ「受けた答え」1 つの型（`AnswerKind` で分ける）。マウスの 5 種別は `MouseInput` 1 つ。種別の名前の列は 1 か所（`ResponseKind`）。
- 借りる: 暦の計算は `areka-impl-watch` の `civil` を写す（依存にしない）。続き読みの形は `get_log`、ゴースト名の解決は `resolve`、独自ツールの登録は `OWN_TABLE`、起こしは `TickWaker`。
- 簡素化: `choice_drain.rs`・`click.rs`・`drag.rs`・`wheel.rs`・`char_watch.rs` に積む行を置かない（積む所は kanade の受理の点と `send_mouse` の 2 か所だけ）。`script:` の綴りを入力の層に持たない。記録の写しの型を作らない。

### 11.7 危険と手当て

- sibling `sakura-raise-directive` と `types.rs`・`actor.rs` が重なる → 足すだけの小さな変更に留め、着地の順を進行役が合わせる（設計の OPEN QUESTION 1）。
- プロセスに 1 つの状態（kanade の口・履歴）が試験の間で混ざる → 型を直に作る試験を主にし、置き場を通す試験は固有のゴースト名で自分の記録だけを見る。
- `idle-alloc-churn` との重なり → 待ちが無い間の毎フレームの追加は置き場の取り出し 1 回（確保 0）。移動の記録の確保は利用者が動かしている間だけ。
- roadmap の C36 ⑥ の触るファイルの一覧が変わる（加: kanade の 6 ファイルと試験・`areka-session` の 2 ファイル・`areka-ghost/src/config.rs`。外: `choice_drain.rs`・`drag.rs`・`click.rs`・`wheel.rs`）→ 設計の確定で直す。

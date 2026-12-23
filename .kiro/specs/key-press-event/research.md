# ギャップ分析: key-press-event

- 調べた日: 2026-12-23（`main` に spec の初期化のコミット `5fe9930` を足した時点）
- 調べ方: コードを読んだ。Linux のコンテナなので、ビルド・テスト・窓の動き・SSP の測りはどれも実行していない。窓の動きのうち「未確認」と書いたものは、コードと Microsoft の文書から読んだだけである。
- 要件は未承認（`spec.json` の `approvals.requirements.approved` が `false`）。この文書は決定ではなく、要件の議論の材料である。

## 1. まとめ

- **送る道はほぼ在る。** wintf の `OnKeyDown`、席とスコープを引く `seat_scope`、メニューの門 `hold::is_held`、送り口 `KanadeMsg::RaiseEvent` をつなげば届く。
- **キャラクターの窓もバルーンの窓もキーを受けられる。** どちらにも活性化を止める指定が無く、同じ受け手が付いている。バルーンの窓の要件は空振りにならない。
- **返事を待っている間の繰り返しを省く要件（3.4）は、kanade を直さずに実装できる。** `RaiseEvent` に返信端を付け、次の押下で `try_recv` を見ればよい。
- **`lParam` の下位 16 ビットは累計ではない。** 押しっぱなしの回数（Reference2）は areka が数える。
- **足りないもの**: キー名の表、回数と返事待ちの状態、許す名前の表の置き場、近道の繰り返しの見分け。
- **要件で決めたい点**: 最初の押下を送らなかったキーの繰り返し、修飾キーだけの繰り返し、タスクバーのボタンを押した後のキー、World の借用中に失うキーの記録（8 章）。

## 2. 今のコード

### 2.1 どの窓がキーを受けるか

| 調べたこと | 結果 | 根拠 |
| --- | --- | --- |
| 窓の様式 | キャラクターの窓もバルーンの窓も `WS_POPUP \| WS_VISIBLE` と `WS_EX_LAYERED \| WS_EX_TOOLWINDOW \| WS_EX_ACCEPTFILES`。`WS_EX_NOACTIVATE` は無い | `crates/areka-placement/src/spawn.rs:633-634` |
| クリックでの活性化 | `WM_MOUSEACTIVATE` を扱う所は無く、既定の手続きへ渡る。押した窓が活性化し、キーの入力先になる見込み（未確認） | `crates/wintf/src/ecs/window_proc/mod.rs:67-113` の配送表 |
| 生成時の表示 | `ShowWithoutActivation` の印が無ければ `SW_SHOW`。ゴーストの窓にこの印は無い | `crates/wintf/src/runtime/window_factory.rs:64` |
| 受け手 | `GhostWindowMarker` を持つ全部の窓（キャラクターとバルーン）に `OnKeyDown(on_ghost_key_down)` が付く。テストも両方を確かめている | `crates/areka/src/menu/shortcut.rs:101-107`・`shortcut_tests.rs` の `receivers_go_on_every_ghost_window_only`・呼び手は `crates/areka/src/main.rs:429-435` |
| 窓を作り直したとき | 起こし直しも同じ閉包を通るので、新しい窓にも付く | `crates/areka/src/main.rs:430-435` |
| バルーンが前面のまま隠れるとき | 同じ回に出す組のキャラクターの窓があれば、前面をそこへ渡す。無ければ渡さない | `crates/wintf/src/ecs/window/window_hidden.rs:28-29,90` |
| タスクバーのボタンの窓 | 別の見えない窓で、`WS_EX_APPWINDOW` を持つ。`GhostWindowMarker` が無いので受け手は付かない。ボタンを押した後に前面をゴーストの窓へ渡すコードは見つからない | `crates/areka/src/taskbar_button.rs:124-151` |

最後の行のとおり、タスクバーのボタンを押した後のキーは、ゴーストの窓を一度クリックするまで `OnKeyPress` にならない見込みである（未確認）。ゴーストの窓は `WS_EX_TOOLWINDOW` なので、Alt+Tab でも選べない。

### 2.2 キーのメッセージ

- `WM_KEYDOWN` と `WM_SYSKEYDOWN` は、どちらも `deliver_key_down` から受け手へ渡る（`crates/wintf/src/ecs/window_proc/keyboard.rs:25,52,98`）。Alt+Enter・F10・Alt の単独の押下も受け手に届く。
- 受け手が偽を返すと既定の手続きが動き、真を返すと動かない（`keyboard.rs:122`）。`OnKeyPress` を送っても偽を返せば、要件 4.6 を満たす。
- Alt+F4 は既定の手続きから `WM_CLOSE` になり、`on_ghost_os_close` が終了の握手へ進む（`crates/areka-session/src/app_exit.rs:305`）。
- **Alt+Space**: ゴーストの窓は `WS_SYSMENU` を持たない。窓のメニューは今も開かない見込みである（未確認）。要件 4.4 と M8 の「窓のメニューを開く OS の操作のため」という理由は、当たらないかもしれない。
- **Alt+Enter**: Microsoft の文書は、`DefWindowProc` が TAB と ENTER で `WM_SYSCOMMAND` を作ると書いている。偽を返したときに警告音が鳴るかは未確認である。
- **Esc**: `WM_KEYDOWN` は、ドラッグを取り消した後で受け手を呼ぶ（`keyboard.rs:34-46`・テスト `esc_still_cancels_the_drag_before_delivery`）。要件 4.5 は今の順のまま満たせる。
- **キーを離したこと**: `WM_KEYUP`・`WM_SYSKEYUP` は扱っていない。ただし `KeyDown.repeat`（`lParam` の 30 ビット目）が偽なら最初の押下と分かるので、要件 2.6 の数え直しに離した知らせは要らない。
- **フォーカスを失ったとき**: `WM_ACTIVATE` の非活性化で行うのは、ドラッグの取り消しと重なりの目印だけである（`keyboard.rs:152`）。押したまま別の窓から移ってくると、最初の押下を見ないまま繰り返しだけが届く。
- **日本語入力**: IME を切る呼び出し（`ImmAssociateContext` など）はリポジトリに無い。メッセージループは `TranslateMessage` を呼ぶ（`crates/wintf-winmsg-executor/src/lib.rs:194`）。仮想キー 229 は `wParam` のまま受け手へ届く見込みで、`key_down_from` は値を選り分けない（未確認）。
- **修飾キー**: `WM_KEYDOWN` の `wParam` は左右の区別の無い 16・17・18 で、修飾キーの状態は `GetKeyState` で読む（`keyboard.rs:67-76`）。修飾キーそのものを押したときは、そのキーも「押されている」になる見込みで、M4 の仮の答えと合う。

**記録に残らずに失うキー**: 窓の手続きの入口 `make_wndproc` は、World が借用中なら `dispatch_window_message` を呼ばずに戻る（`crates/wintf/src/runtime/wndproc_bridge.rs:65-93`）。このとき Esc 以外のキーは何も記録されない（`crates/wintf/src/ecs/drag/reentry.rs:38,53`）。`deliver_key_down` が出す `key_down_dropped` の `warn!`（`keyboard.rs:103-113`）は、入口で先に戻るので、本番の道ではまず出ない。要件 5.5 をこの場合にも当てるなら、wintf の入口に手を入れる必要がある。

### 2.3 押しっぱなしの回数

Microsoft の文書（[WM_KEYDOWN](https://learn.microsoft.com/windows/win32/inputdev/wm-keydown)・[WM_SYSKEYDOWN](https://learn.microsoft.com/windows/win32/inputdev/wm-syskeydown)。本文は MicrosoftDocs/win32 のリポジトリで読んだ）は、下位 16 ビットを次のように書いている。

> The repeat count for the current message. … If the keystroke is held long enough, multiple messages are sent. However, the repeat count is not cumulative.

- この値は「この 1 通が何回分か」である。押し続けても増えないので、そのまま Reference2 に入れることはできない。
- `brief.md` の再測定は「`KeyDown` が `lParam` の下位 16 ビットを読んでいない」を穴としているが、読んでも累計は得られない。
- areka が数えれば、`KeyDown` の今の欄（`vk` と `repeat`）だけで足りる。アプリの処理が遅れて OS が複数の繰り返しを 1 通にまとめたときだけ、数が実際より小さくなる。
- まとまった分も数えるなら、`KeyDown` に欄を足す。`KeyDown` は crates.io に出している wintf の公開の型で、`#[non_exhaustive]` が無い。欄を足すと、この型を組み立てている利用者のコードが壊れる。リポジトリの中では `keyboard_tests.rs` と `shortcut_tests.rs` の 2 か所を直す。

### 2.4 汎用の送り口 `KanadeMsg::RaiseEvent`

| 場面 | 動き | 根拠 |
| --- | --- | --- |
| 許す名前の表に無い | `warn!` を出して捨てる。返信端には `NotAllowed` | `crates/areka-kanade/src/schedule/change.rs:88-97` |
| 定常でない（起動中など） | `warn!`（`raise_event_not_steady`）を出して捨てる。積まない。返信端には `NotSteady` | `change.rs:98-101,108-118` |
| 定常だが、終了か切り替えを待っている | 上と同じ。理由は `close_pending`・`change_pending` | `change.rs:111-114` |
| 台詞の再生中・クリック待ち | 送る。台本が返れば今の台詞を置き換える | `crates/areka-kanade/src/schedule/steady.rs:811-823`・`events.rs:333-342` |
| 選択肢の表示中 | 送る。選択の応答待ちでなければ帳簿を戻し、ふつうの応答として扱う。台本が返れば選択肢ごと置き換える | `steady.rs:789-791`・`schedule/mod.rs:165-188` |
| 台本が返らない（204） | 何も変えない。返信端には `NoReply` | `steady.rs:808,842` |
| ほかの要求の処理中 | kanade は 1 通ずつ同期で処理する。後の依頼は受信箱に届いた順に並ぶ | `crates/areka-kanade/src/actor.rs:185-275,340-` |

- 返事の道と置き換えの決まりはマウスと同じなので、要件 3.1〜3.3 は今のまま満たせる。
- 受信箱は届いた順に処理されるので、要件 3.6 も送るだけで満たせる。
- **3.4 の見分け**: `reply: Some(tx)` を付けると、依頼の処理（翻訳と再生の開始まで）が済んだ後に、返事がちょうど 1 回返る（`actor.rs:265-274`・型は `crates/areka-kanade/src/change.rs:130`）。UI の側で受け口を持ち、次の押下で `try_recv` を呼べば、`Ok(None)` は待ち中、`Ok(Some(_))` は済み、`Err(Dropped)` は会話の終わりと分かる（`crates/areka-actor/src/reply.rs:82`）。毎刻みの見張りは要らない。
- 受信箱は順番どおりなので、最後に送った分の受け口だけを持てばよい。それが済んでいれば、前の分も済んでいる。
- したがって `msg.rs`・`actor.rs`・`schedule/{mod,steady}.rs` に触らない約束は守れる。同じ形の先例は `crates/areka/src/menu/reset_pos_frame.rs` の `raise_reset_window_pos` にある。
- kanade は断るたびに `warn!` を 1 行出す。終了待ちの間にキーを押し続けると、繰り返しの回数だけ行が増える。返信端の `NotSteady` を見て、そのキーの繰り返しを送らないようにすれば止められる。

マウスの移動は、送る前に UI の側で間引いている。位置が変わり、かつ当たり判定が変わったか 100 ミリ秒たったときだけ送る（`crates/areka-input/src/throttle.rs:30-79`）。返事を待っているかどうかは見ない。kanade の側にまとめる仕組みは無い。

### 2.5 送り先・メニュー・入力欄

- **送り先**: `seat_scope(world, entity)` が窓から席とスコープを返す（`crates/areka-placement/src/seat.rs:120`）。`GhostSeats` からその席の送り口を取る（先例は `crates/areka/src/file_drop.rs:120-172`）。要件 1.5・2.7 に足りる。
- **メニュー**: WinUI のメニューも Win32 のメニューも、開いている間は `hold` の門を閉じる（`crates/areka/src/menu/reactor_show.rs:224,242`・`trigger.rs:538`）。キーは `areka_input::hold::is_held()` を見ればよい（要件 5.2）。reactor の土台が起動中でメニューがまだ見えない間は、門を閉じない。
- **メニューを閉じたキー**: Esc や Enter を押したままメニューを閉じると、前面がゴーストの窓へ戻った後に、そのキーの繰り返しが届くことがある（未確認）。
- **入力欄**: まだ無い。設定の窓と説明書の窓は別の窓なので、そこで打ったキーは `OnKeyDown` に来ない。要件 5.1 は、入力欄がゴーストの窓と別の窓でフォーカスを持つかぎり、足すコード無しで満たせる。
- **キー名の表**: リポジトリに無い。`VK_*` を使うのは近道・ドラッグ・テストだけである。正典の一覧（2026-12-23 に確認）は、本書の要件の引用と合っていた。

### 2.6 許す名前の表

- `ALLOWED_EVENT_IDS` は `schedule/events.rs:128` にある 1 本の `&[&str]` で、`lib.rs:94` から公開している。ファイルはちょうど 1,000 行である。
- 判定は `is_allowed_event_id`（`events.rs:314`）と `allowed_static`（`events.rs:322`）の 2 つを通る。
- `events_tests.rs:186-` は表の全部を並びごと等値で確かめる。`resources.rs:279` は表の全部を回し、`tests/kanade/steady_test.rs:228-235` は判定の関数と表の両方を使う。
- 網羅台帳の証拠は、ソースに書いた正典の URL を行番号なしで拾う。表を別のファイルへ移しても、拾う仕組みは壊れない見込みである。台帳の文章には `events.rs の ALLOWED_EVENT_IDS` と書いた行が多く残る。

## 3. 要件と今のコードの対応

印: 済＝今のコードで足りる、欠＝作る、制約＝今の作りが縛る、要調査＝値や動きが分からない。

| 要件 | 印 | 使えるもの・足りないもの |
| --- | --- | --- |
| 1.1・1.3・1.4 | 欠（小） | `OnKeyDown` の受け手から送る 1 本の道 |
| 1.2 | 欠（小）・要調査 M5 | `KeyDown.repeat` で分かる |
| 1.5 | 済 | `seat_scope` と `GhostSeats` |
| 1.6 | 済 | 窓へのメッセージだけを使う。タスクバーのボタンの窓のキーは送られない（2.1） |
| 2.1〜2.3 | 欠・要調査 M1 | 仮想キーから名前を引く表。OS の鍵盤の配置を引く API は要らない |
| 2.4・2.8・2.9 | 欠（小）・要調査 M4 | `KeyDown` の欄をつなげるだけ |
| 2.5・2.6 | 欠・要調査 M2 | 直前のキーと回数を持つ状態 |
| 2.7 | 済・要調査 M3 | `seat_scope` はバルーンの窓でもスコープを返す |
| 3.1〜3.3・3.6 | 済 | `RaiseEvent` の今の動き |
| 3.4・3.5 | 欠（小）・要調査 M5 | 返信端と `try_recv`。回数は送らない繰り返しでも増やす |
| 4.1 | 済・要調査 M6 | 近道の受け手が真を返す |
| 4.2 | 欠（小） | `shortcut_of` は繰り返しで `None` を返し、受け手は偽で抜ける（`shortcut.rs:41-54`）。後ろに送る道を足すだけでは、近道の繰り返しが届いてしまう。繰り返しを問わない見分けが要る |
| 4.3・4.6 | 済 | 偽を返す |
| 4.4 | 欠（小）・要調査 M8 | `alt` と仮想キーで外す |
| 4.5 | 済 | 今の順 |
| 4.7 | 制約 | `fullscreen-consent` は brief だけで、キーは未定。近道の見分けを 1 か所に置いておけば足せる |
| 5.1 | 済（今は対象なし） | `inputbox-user-input` が別の窓にすることが前提 |
| 5.2 | 欠（小） | `hold::is_held` |
| 5.3 | 済 | kanade が捨てて `warn!` を出す。終了・切り替えを待つ間も同じ |
| 5.4 | 欠（小）・要調査 M7 | 名前の無いキーとして 229 が入る |
| 5.5 | 一部欠 | 送り口なし・送れない・`NotSteady` は記録できる。World の借用中は wintf の入口で記録なしに失う（2.2） |
| 5.6 | 済 | 状態を持ち越さない作りにする |
| 6.1〜6.4 | 要調査 | Windows と SSP が要る。実装の最初のタスクに置く |
| 7.1〜7.3 | 欠 | 6 章 |
| 7.4・7.5 | 欠 | 文書だけのウェーブでは触らず、実装のときに書く |

## 4. 作り方の案

### 4.1 受け手と送る道

| 案 | 中身 | よい点 | 困る点 |
| --- | --- | --- | --- |
| A | `menu/shortcut.rs`（111 行）に送る道・状態・キー名の表を足す | 新しいファイルが無い | 近道と SHIORI への知らせが 1 つのファイルに混ざる。`menu/` に置く理由が無い |
| B | 新しいモジュールを受け手にし、近道の判定を先に呼ぶ。キー名の表・回数の判断・送る道を分ける | 判断を純関数にでき、`fullscreen-consent` のキーも足しやすい | 受け手を付ける所と、受け手の関数を確かめるテストが移る |
| C | 受け手は `shortcut.rs` に残し、近道でなかったキーだけを新しいモジュールへ渡す | 今の近道とテストをほとんど変えない | 窓の受け手の名前が近道のままになる |

推す案は C である。`OnKeyDown` は窓 1 つに受け手が 1 つなので、どの案でも入口は 1 つになる。C は要件 7.3（近道の働きを変えない）を確かめやすい。

別の道として、kanade に `KanadeMsg::Key` を足し、マウスと同じ形にする案もある。`msg.rs`・`actor.rs`・`schedule/mod.rs` に触るので brief の約束を破り、`parallel-visual-script` と重なる。`RaiseEvent` で要件を満たせるので、選ぶ理由が無い。

### 4.2 押しっぱなしの回数

| 案 | 中身 | 触る所 |
| --- | --- | --- |
| a（推す） | areka が直前のキーと回数を持つ。`repeat` が偽なら 1、同じキーの繰り返しなら 1 増やす | areka だけ |
| b | 上に加え、`KeyDown` に「この 1 通の回数」を足し、その分だけ増やす | wintf の `keyboard.rs`・`components.rs`（公開の型が変わる） |

a なら wintf に触らない。M2 を測るときに、SSP がまとめられた繰り返しをどう数えるかまで見て決められる。

### 4.3 許す名前の表

| 案 | 中身 | よい点 | 困る点 |
| --- | --- | --- | --- |
| ア | 表を丸ごと新しいファイルへ移し、`events.rs` から再び公開する | `events.rs` が 180 行ほど減り、後の spec も楽になる。公開の名前は変わらない | 新しいファイルが、表に足す全部の spec の重なる所になる |
| イ | 新しいイベントの名前を持つ 2 本目の表を新しいファイルに置き、2 つの判定が両方を見る | 移す行が少ない | `ALLOWED_EVENT_IDS` だけを読む 3 か所のテストが、新しい名前を見落とす。`events.rs` の行数を増やさずに直す工夫が要る |
| ウ | `minute-hour-events` が時間のイベントを切り出すのを待ち、空いた所へ 1 行足す | この spec の変更が最小になる | 実装の順が縛られる |

推す案はアである。ただし「先に設計が `main` に入った方の決めに従う」ので、設計を書く時点で `minute-hour-events` などの設計を確かめる。今の `main` に、この表を触る spec の `design.md` は無い。新しいファイルを `schedule/mod.rs` で宣言すると約束に触れるので、`events.rs` の子モジュールとして宣言する形を設計で検討する。

## 5. 規模と危なさ

- **規模: S〜M（3〜5 日）**。新しい仕組みは無い。SSP の測りと、値が違ったときの直しが幅になる。
- **危なさ: 低〜中**。送る道は使われている。前面の移り方・IME・Alt の組み合わせは、実機でしか確かめられない。

触る見込みのファイル（推す案の組み合わせ）:

- `crates/areka/src/menu/shortcut.rs` と兄弟のテスト
- `crates/areka/src/` の新しいモジュールとテスト
- `crates/areka-kanade/src/schedule/events.rs`・表を移す新しいファイル・`events_tests.rs`
- 実装のときの文書: `doc/ukadoc-coverage/ledger/shiori.toml` の 1 行・`doc/COMPAT_ARCHITECTURE.md` §8

`brief.md` が挙げた wintf の 2 ファイル・`tool-bindings/src/areka.txt`・`areka/src/bindings.rs` は、この組み合わせなら要らない。World の借用中の記録（8 章の議題 5）を足すときだけ、`wndproc_bridge.rs` に触る。

## 6. テスト

- **窓からのメッセージ**: `dispatch_window_message` に `WM_KEYDOWN`・`WM_SYSKEYDOWN` を直接渡すテストが在る（`keyboard_tests.rs`）。wintf を変えなければ直さなくてよい。
- **送る場面と値**: `shortcut_tests.rs` は、本物の窓を作らずに World・ゴーストの窓の組・`mpsc` の受信端を置き、受け手の関数を直接呼ぶ。同じ形で、届いた `RaiseEvent` の名前・Reference・方式を確かめられる。返事待ちは、受け取った `reply` を返すか持ったままにすれば、時計も待ちも無しに再現できる。
- **複数のゴースト**: 席を 2 つ置く先例は `crates/areka/src/menu/seat_pair_tests.rs` にある。
- **返事の再生**: kanade の側は `actor_raise_reply_tests.rs` と `raise_event_tests.rs` が在る。`OnKeyPress` の名前で 1 本足せば足りる。
- **直すテスト**:
  - `events_tests.rs` の等値の一覧に `OnKeyPress` を足す（表の置き場によっては比べ方も変える）。
  - `shortcut_tests.rs` の `other_keys_are_not_consumed` は、近道でないキーで何も送られず、記録も出ないことを確かめている。このキー（Ctrl＋Shift＋Alt＋F12）は送る側になるので、期待を直す。
  - 近道の繰り返しで何も送らないテストを足す。

この環境では、どのテストも実行していない。

## 7. 同じウェーブとの重なり

| 相手 | 重なる所 |
| --- | --- |
| `minute-hour-events` | `events.rs` を先に減らすと書いている。表の置き場を先に決めた方に従う |
| `os-state-events`・`surface-restore-event`・`dressup-change-events`・`overlap-offscreen-events`（仕様1）、`inputbox-user-input` | 許す名前の表に行を足す |
| `parallel-visual-script`（PC で開発中） | kanade の置き換えの決め所（`steady.rs` と `value_replaces_active_talk`）。この spec は触らないが、向こうの直しでキーの返事の再生のしかたが変わりうる |
| `popup-menu-redesign`（実装済み・未マージ） | `menu/` と門の開け閉め。`hold::is_held` が残るかを、実装の前に確かめる |
| `fullscreen-consent` | areka が使うキー |

今回は文書だけなので、マージでぶつかるファイルは無い。重なりは実装の順で解く。

## 8. 要件の議論に渡す点

### 要件の書き方が合わない、または足りない所

- **4.4・M8**: ゴーストの窓は窓のメニューを持たないので、Alt+Space を外す理由が当たらない見込みである。
- **5.5**: World の借用中のキーは、今のコードでは記録なしに失う。文面どおりに満たすには wintf を直す。
- **4.2**: 近道を押した後、F12 を押したまま Ctrl を先に離すと、修飾キーの付かない F12 の繰り返しになる。「areka が使うキーの繰り返し」に入るかが書かれていない。
- **1.2 と 5.3 の間**: 起動中に押したキーを、定常になっても押し続けていた場合の繰り返しを送るかが書かれていない。
- **5.3**: 終了や切り替えの依頼を受けて、今の台詞の終わりを待っている間も kanade は捨てる。「途中」にこの間を含むと書いた方がよい。

実装できない要件は無かった。

### 議題

1. **最初の押下を送らなかったキーの繰り返し**。メニューを閉じた Esc、近道の F12、起動中から押していたキー、ほかの窓から押したまま移ってきたキーが当たる。推す案: 最初の押下を送っていないキーの繰り返しは送らない。1 つの決まりで 4 つとも片づき、終了待ちの間の `warn!` の繰り返しも止まる。
2. **修飾キーだけの繰り返し**。1.2 と 1.3 を合わせると、Ctrl を押している間も届き続ける。また Ctrl＋Shift＋F12 や Alt+F4 を押す途中の `control`・`shift`・`alt` は必ず届く。推す案: 仮の答えのまま送り、M5 で修飾キーの繰り返しも測る。
3. **押し続けると台詞が先へ進まないこと**。繰り返しに毎回台本を返すゴーストでは、返事のたびに今の台詞が置き換わる。推す案: 要件のままにし、SSP の測りで違えば直す。辞書は Reference2 で見分けられる。
4. **Alt+Space を外すか**。推す案: M8 で測るまで今の仮の答えを残し、理由だけを直す。
5. **World の借用中に失うキーの記録**。推す案: wintf の入口に記録を 1 つ足す。代わりの案は、5.5 を「areka の受け手まで届いた押下」に限ること。後者なら wintf に触らない。
6. **タスクバーのボタンを押した後のキー**。今の作りではどのゴーストにも届かない見込みである。推す案: 範囲外と書き、SSP の測りに加えて結果で決める。
7. **押したまま別のゴーストの窓へ移ったときの回数**。回数と返事待ちを、全体で 1 つ持つか席ごとに持つか。推す案: キーと回数は全体で 1 つ、返事待ちは席ごと。議題 1 の決まりなら、移った先の席へは次の最初の押下から送る。
8. **まとめられた繰り返しの数え方**（4.2 の a と b）。推す案: a。
9. **許す名前の表の置き場**（4.3）。推す案: ア。設計で決める。
10. **打ったキーをログに残すか**。送るたびに仮想キーを `info!` で残すと、押しっぱなしで行が増え、押したキーの列がログのファイルに残る。推す案: 送れたことは `debug!` にし、`info!` 以上は送れなかった理由だけにする。

### 測りに足す項目

- M1: 半角/全角・Caps Lock・かなのキーが、日本語の鍵盤で実際に何番で届くか。一覧の番号（25・20・21）と違う番号で届けば、名前ではなく数になる。
- M1: Print Screen の押下が `WM_KEYDOWN` として届くか。離した知らせしか届かなければ、`printscreen` は送られない。
- M2: 押したまま別の窓から移ってきたときの Reference2。
- M5: 修飾キーだけを押し続けたときと、返事が遅いときの届き方。
- M8: Alt+Enter で警告音が鳴るか。areka の窓でも確かめる。
- 番号なし: タスクバーのボタンを押した後のキーの届き先。

## 9. 設計へ持ち越すこと

- 推す組み合わせ: 4.1 の C、4.2 の a、4.3 のア。
- 骨組みが変わる値は M5 だけである。SSP が返事を待つ間の繰り返しをためて送るなら、返事待ちの判断を作り直す。M1〜M4・M6〜M8 は、表の値か条件の 1 行の直しで済む。

### 設計で決めること（要件の精査で振り分けた分）

次の 5 件は作り方の判断なので、要件の議論には出さず、設計で決める。

1. 受け手と送る道の置き場（4.1。推す案は C）。
2. 押しっぱなしの回数の数え方（8 章の議題 8・4.2。推す案は a＝1 通を 1 回と数え、wintf の公開の型を変えない）。
3. 回数と返事待ちの持ち方（8 章の議題 7。推す案は、キーと回数を全体で 1 つ、返事待ちを席ごと）。
4. 許す名前の表の置き場（8 章の議題 9・4.3。推す案はア。先に設計が `main` に入った spec の決めに従う）。
5. 近道の見分けの作り（近道の繰り返しと、後から足す全画面の戻るキーを、同じ 1 か所で見分ける）。

### 要件の議論の結果（2026-12-23・開発者が全議題を推奨案で承認）

- 8 章の議題 1〜3・5・6・10 は推す案のとおり。議題 4 は Alt+Space を送る側に変えた（送らない OS の操作は Alt+F4 だけ）。
- 議題 5 により、wintf の入口（`crates/wintf/src/runtime/wndproc_bridge.rs`）に失った押下の記録を足す。

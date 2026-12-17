# Brief: mouse-hover-event

> 2026-10-24 起票（`/kiro-discovery`）。出どころは `dpi-realign-remembered-chain` のタスク 6.3 の実機の確かめ。開発者「マウスホバーのイベントも出て無いですよね。これもスペックは存在するか？」→ `OnMouseEnter`／`OnMouseLeave` は `mouse-click-wheel-events` の範囲、`OnMouseHover` だけ持ち主が無いと答えたところ、開発者「OnMouseHover を /kiro-discovery で起票して。」

## Problem

キャラクターの当たり判定の上でカーソルを止めて待っても、areka は SHIORI へ何も知らせない。`OnMouseHover` に返事を用意したゴーストは、その返事が 1 度も呼ばれず、「何も喋らない」という形でだけ現れる。記録にも出ない（網羅台帳の note のとおり、組み立てる所が無い）。

## Current State

- 正典（ukadoc「SHIORI Event」の `OnMouseHover`・https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseHover ）: 「マウスが静止している際に発生。」Reference0／1＝カーソルの x／y（ローカル座標）・2＝常に 0・3＝本体 0／相方 1（SSP/CROW では 2 以降もある）・4＝当たり判定の識別子・5＝常に 0・6＝入力の種類（`touch`・`pen`・`eraser`・`mouse`）。**何ミリ秒止まれば起きるか・1 回止まるごとに 1 回か繰り返すか・当たり判定の外で起きるか・ドラッグ中やトークの最中に起きるかには黙る**。
- 網羅台帳（`doc/ukadoc-coverage/ledger/shiori.toml` の `ukadoc:list_shiori_event:OnMouseHover:1`）: `absent`・持ち主なし・priority A12・values「触れ合い」。
- kanade の送ってよいイベントの表 `ALLOWED_EVENT_IDS`（`crates/areka-kanade/src/schedule/events.rs`）にこの名前は無く、組み立てる関数も無い。
- 当たり判定の上の出入りを追う所は、`mouse-click-wheel-events`（v0.1.0・作業中）が `crates/areka/src/input_events/` に作る予定（案 `hover_region.rs`）。`OnMouseEnter`／`OnMouseLeave` もそこが送る。静止の判定はその上に乗る。
- カーソルの動きは `crates/areka/src/input_events/mod.rs` の `on_char_pointer_moved` が受け、`OnMouseMove` を間引いて送る（`input_events/throttle.rs`）。
- ぱすた（`pasta-in-windows`）の辞書は `OnMouseHover` を使わない＝v0.1.0 のゴール「ぱすたが SSP と同じに動く」には当たらない。

## Desired Outcome

- キャラクターの当たり判定の上（と、判定の無い所の扱いは要件の段で決める）でカーソルが止まったら、正典の Reference の並びで `OnMouseHover` を送る。
- 止まってから送るまでの時間・繰り返し・ドラッグ中とトークの最中の扱いを、SSP で測った値に合わせて決めてある（正典が黙る所は SSP を一次情報とする）。
- 網羅台帳の行を `implemented`（持ち主 `mouse-hover-event`）へ改め、決定論のテストで「止まると 1 回送る」「動いている間は送らない」「当たり判定の識別子と座標」を固定する。

## Approach

- **最初の段は SSP で測ること**（開発者の機械の SSP・`ghost\master\ssp_shiori_log.txt` の差分で要求を読む・reload を打つときは毎回許可を取る）: ⑴ 止まってから `OnMouseHover` が来るまでの時間 ⑵ 止まり続けたとき繰り返すか ⑶ 当たり判定の無い所で来るか（Reference4 は空か）⑷ ドラッグ中・ボタンを押している間・トークの最中に来るか ⑸ `OnMouseMove` との並び。答えで決める（要件の段の裁定）。
- 静止の判定は、`mouse-click-wheel-events` が作る「今どの当たり判定の上か」を追う所に時計を足す形を推す。時刻は正確に扱う（areka の設計の大原則・待ち時間は丸めない）。
- 送る経路は `mouse-click-wheel-events` が足す単押しのクリックと同じ（kanade の `MouseEventKind` と `ALLOWED_EVENT_IDS` に 1 つ足す）。

## Scope

- **In**: `OnMouseHover` の発火（キャラクターの窓）・SSP での測り・静止の判定と時計・kanade への 1 語の追加・網羅台帳の行・決定論のテスト・`doc/COMPAT_ARCHITECTURE.md` §8 の行（正典が黙る所の決め）。
- **Out**: `OnMouseEnter`／`OnMouseLeave`・単押しのクリック・ホイール（`mouse-click-wheel-events`）。`OnMouseEnterAll`／`OnMouseLeaveAll`。ホバーで見た目を変えるシェルのアニメーション（`shell-hover-animation`）・カーソルの形（`shell-mouse-cursor`）・ツールチップ（`shell-tooltip`）。バルーンの上のホバー（決めるなら要件の段で）。

## Boundary Candidates

- 静止の判定（時計と「動いたら数え直す」）: `input_events/` の当たり判定の追跡の上。
- イベントの組み立て: kanade の `schedule/events.rs` と `msg.rs` の `MouseEventKind`。

## Out of Boundary

- 当たり判定の解決そのもの（`emo2_boot/hit_region.rs`）は変えない。
- `OnMouseMove` の間引き（`throttle.rs`）の決まりは変えない。

## Upstream / Downstream

- **Upstream**: `mouse-click-wheel-events`（当たり判定の上の出入りを追う所・クリックと同じ送り方を先に作る）。
- **Downstream**: `shell-tooltip`（止まって待つ時間の決めを共有できる見込み）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `mouse-click-wheel-events`（`input_events/`・kanade の `msg.rs`・`schedule/events.rs` を分け合う＝その着地の後に置く）・`shell-hover-animation`・`shell-mouse-cursor`・`shell-tooltip`（同じ追跡を読む）。

## Constraints

- 優先度の区分: A（開発者が起票を頼んだ）。版: v0.1.0 には入れない（ぱすたは使わない）。どの版に置くかは次の棚卸（`/kiro-next`）で決める。
- 先に要るもの: `mouse-click-wheel-events` の着地（同じファイルを触る＝同じウェーブに置かない）。測りは開発者の機械の SSP。
- 規模の見立て: S（4〜6。SSP の測り 1・静止の判定 1〜2・kanade 1・台帳と記録とテスト 1〜2）。
- 要件定義のモデル: Opus（先例＝`mouse-click-wheel-events` の単押しのクリック）。

## 版

- v0.4.0。同じ版の `shell-hover-animation`（当たり判定に乗っている間だけ動くアニメ）と、カーソルが当たり判定の上に居るかの判定を分け合う＝要件の段でどちらが持つかを決める。

## 申し送り（idle-cpu-load より）
- **事実**: カーソルがキャラ窓の上で止まっていても、`dispatch_pointer_events` は毎 tick `OnPointerMoved` を配り、`crates/areka-input/src/lib.rs` の `on_char_pointer_moved` がそのたびに当たり判定（`hit_region_client`）を解き直す。位置が変わっていないので、結果は間引き（`throttle.rs` の `plan_mouse_move`）が捨てる。上の Current State の `crates/areka/src/input_events/` は、今は `crates/areka-input/src/` にある。
- **測った費用**: `idle-cpu-load` の改善ループの周 3 の 4 本は、カーソルがキャラ窓の不透明部に載ったまま走り、`[hit_region_client]` の DEBUG 行が毎秒約 120 行出た。同じコードの定常のアイドル CPU は、カーソルあり 5.44%・カーソルなし 3.75%（どちらも平均）。ただし印ありの走りで、DEBUG 行を書く費用が大きく混ざっている＝当たり判定だけの費用は分けて測れていない。
- **直し**（実装とテストは済み・採っていない）: `MouseMoveThrottle::seen_at(pos)` を足し、その scope の間引きが同じ位置を見ていれば、`on_char_pointer_moved` は当たり判定を解く前に false を返す。間引きと同じ位置の比べを使うので、返り値・間引きの状態・送るものは前と同じ（`OnMouseMove` の間引きの決まりは変えない）。テストは `char_pointer_tests.rs` の `a_resting_cursor_is_resolved_once` と `skipping_a_resting_cursor_sends_what_the_throttle_alone_would` の 2 本（`cargo test -p areka-input` 316 本緑・判定の前の返しを無効にすると 2 本とも赤）。差分は同じフォルダの `deferred-hit-test.patch`、説明は `deferred-hit-test.md`。
- **採るのに要るもの**: カーソルをキャラ窓の上に置いた A/B の走り。`tools/perf` の A/B と最終判定はカーソルを窓の外（(8,8)）に置いて走るので、この差を見られない。カーソルを置く場所を選ぶ口（例 `-CursorAt client:<x>,<y>`）は今の道具に無い。
- **この spec との関わり**: 静止の判定は、止まっている間も「今どの当たり判定の上か」を要る。この直しを採るなら、止まっている間は最初に解いた結果（間引きが覚えている当たり）を読み、毎 tick 解き直さない形で組める。

## 2026-12-18 棚卸57の再測定（main 94a0b0fa3）

- **前提の変化**: `resident-ghost-rotation` の着地で、交代モードの隠れている席は `MouseWiring::set_muted` でマウスの知らせを trace の記録だけ残して捨てる（`crates/areka-input/src/lib.rs` の `send_mouse`）。止まっている最中に席が隠されると、時間が来ても届かない＝メニューが開いている間（`hold.rs`）と同じく、「送った」と覚えて 1 回ぶんを失うか、開いた後に数え直すかを要件で決める。入力の側のほかのファイル（`char_watch.rs`・`hover_region.rs`・`hold.rs`・`cursor_answer.rs`・`throttle.rs`）と kanade の `msg.rs`・`schedule/{events,mouse_events}.rs` は変わっていない。
- **触るファイル**: `crates/areka-input/src/{char_watch.rs(326), hover_region.rs(120)}`・`crates/areka-kanade/src/msg.rs`(675・`HoverEdge` に 1 値)・`schedule/mouse_events.rs`(252・腕 1 つ)・`schedule/events.rs`(986・`ALLOWED_EVENT_IDS` に 1 語＝1,000 行の手前)・兄弟のテスト・網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の `OnMouseHover` の項目（3910 行目・持ち主が空＝この spec の名を書く）・`doc/COMPAT_ARCHITECTURE.md` §8。依存は増えない。
- **決めしだいで触るファイル**: OS の通知に乗るなら `crates/wintf/src/ecs/cursor/answer.rs`(273)・`crates/areka-input/src/cursor_answer.rs`(224)。見送った直しを採るなら `crates/areka-input/src/{lib.rs(651), throttle.rs(212)}`・`char_pointer_tests.rs`(390)＝`deferred-hit-test.patch` は今の main にもそのまま当たる（`lib.rs` は 51 行ずれ・`on_char_pointer_moved` は 490 行目）。
- **規模**: 5〜7 タスク（直しを採るなら +1）。**分割の案**: 無し。**まとめ**: 無し。
- **先に要るもの**: 働きは無し（先頭）。SSP の測りは開発者の機械の SSP で、カーソルを当たり判定の上に置く画面の操作が要る（排他テストの机で順を取る）。
- **重なり**（同じウェーブに置けない）: `shell-hover-animation`・`shell-tooltip`（`char_watch.rs`・`hover_region.rs`。働きの依存は無く順だけ。こちらが小さく「止まった」の決めを持つので先を推す）・`other-ghost-talk`（`msg.rs`・`schedule/events.rs`）・`parallel-visual-script`（`schedule/events.rs`）・`talk-fast-forward`・`key-press-event`（`msg.rs`）・`dressup-change-events`・`inputbox-user-input`（`events.rs`）。seriko の spec とは 0。`end-task-helper-tree` とは、あちらが止まり方の種類を増やさないなら 0。
- **優先度の区分**: A（開発者が起票を頼んだ）。**要件定義のモデル**: Opus（先例＝出入りの見張りとホイールの待ち）。
- **静かな机・全体テストの比べ・長い走り**: 本体は要らない。見送った直しは、振る舞いが同じことをテストで示して CPU の比べなしで採るか、採らずに残すかを要件で決める。
- **見つけた穴（止まったと見なす時間には前例が在る）**: `shell-mouse-cursor` が、カーソルの形 `mousehover*` のために「止まった」を OS の通知（`WM_MOUSEHOVER`・利用者の設定の時間・既定 400 ミリ秒）で決めている（`crates/wintf/src/ecs/cursor/answer.rs` の `on_mouse_hover`・`crates/areka-input/src/cursor_pick.rs` の `CursorTrigger::Hover`・SSP の時間は測れていない）。この通知に乗るか、見張りに自分の時計を足すかを SSP の測りの後に決め、2 つの「止まった」を食い違わせない。
- **古くなった記述**: Current State の `crates/areka/src/input_events/`（作業中）は着地して `crates/areka-input/src/{hover_region,char_watch}.rs`。Out of Boundary の `emo2_boot/hit_region.rs` は `crates/areka-runtime/src/hit_region.rs`。

# ギャップ分析: mouse-hover-event

> 2026-12-19・`kiro-validate-gap`。基にしたコミット: `0841f3383`（main `1bdfd4a89` の上に spec の初期化）。要件は `requirements.md`（未承認・仮定 A〜H つき）。

## 0. 要約

- 送る道はほぼ揃っている。入力の見張り（`crates/areka-input/src/char_watch.rs` の `watch_seat`）が窓ごとの控え `HoverState`（`hover_region.rs`）を毎刻み持ち、kanade は出入りの 4 語と同じ腕（`schedule/mouse_events.rs` の `on_mouse_extended`）で GET を 1 本積める。足りないのは「止まった」を決める時計と、kanade の 1 語だけ。
- 「止まった」の前例は 2 つある。カーソルの形は OS の通知 `WM_MOUSEHOVER`（`TrackMouseEvent(TME_HOVER, HOVER_DEFAULT)`）で決め、wintf のツールチップは自分の時計で `SPI_GETMOUSEHOVERTIME` を読んで数える。どちらに寄せるかで、要件 2.3（2 つの「止まった」を食い違わせない）の満たし方が変わる。
- 見張りの「動いた」は窓の中の位置の比べなので、ドラッグ中（窓がカーソルについて動き、窓の中の位置が変わらない）は「止まっている」に見える。ボタンを押している状態を別に読まないと、ドラッグの途中で `OnMouseHover` が出る。
- 見送った直し（`deferred-hit-test.patch`）は今の main にそのまま当たる（`git apply --check` が通る）。採っても見張りの時計とは干渉しない。
- 規模は S〜M（5〜7 タスク・直しを採れば +1）、危険は中（SSP の測りの答えで要件が動く・OS の通知との食い違い）。

## 1. 今ある物の調べ

### 1.1 入力の見張り（`crates/areka-input/src/`）

- `char_watch.rs`（519 行）: `Input` の段で `dispatch_pointer_events` の前に毎刻み走る排他の系。`collect_overs`（99〜130 行）が `PointerState` の持ち主からキャラクターの窓を引き、`watch_seat`（264〜469 行）が席ごとに出入り・seriko 向けの名前・ホイールを決める。
  - 「動いた」は `prev.client != o.client`（327 行）＝窓の client 物理 px の比べ。動かず、ホイールも無ければ当たり判定を解かずに次の窓へ進む（340 行）。
  - ドラッグ中は `WindowDragging` か `news.drag_ended` を見て画面座標だけ写し直す（330〜339 行）。窓の中の位置は変わらないので `moved` は偽のまま。
  - 止まっている窓の面が替わった・隠れた・また見えたときは、seriko 向けの名前だけを解き直す（398〜419 行・`recheck_region`）。`HoverState.region` は替えない（出入りはカーソルが動くまで送らない＝§8 の決め）。
  - ホイールの溜めは `wiring.now_ms` の時刻で期限を決め、最も早い期限で `TickWaker::new().wake_after(...)` を預け直す（422〜468 行）。止まったの時計を足すなら、この `earliest` に混ぜられる。
  - 窓の知らせ `WindowNews`（132〜180 行）: `recheck`（面の印 `ShownSurface` が替わった・`WindowHidden` が外れた）・`hidden`（`WindowHidden` が付いた）・`drag_ended`（`WindowDragging` が外れた）。
- `hover_region.rs`（153 行）: `HoverState { scope, client, surface, region, anim_region, screen }` と純関数 `plan_hover`・`plan_anim`。表に在る＝窓の上に居る（`OnMouseEnterAll` から `OnMouseLeaveAll` まで）。窓を出ると控えごと消える（`char_watch.rs` 305〜319 行）ので、要件 1.7（出たら送らない）は控えに時計を持たせれば自然に満たせる。
- `lib.rs`（651 行）: `MouseWiring` が送り口・間引き・時刻 `now_ms`（差し替えられる・`with_clock` 140 行）・押下の控え `presses`・出入りの控え `hover`・ホイールの溜め `wheel`・`muted` を持つ。
  - `send_mouse`（316〜344 行）が送れない場面の門を持つ: メニューの門 `hold::is_held()`・席の `muted`・送り口の失敗。どれでも `false` を返す。
  - `on_char_pointer_moved`（490〜521 行）は毎刻み当たり判定を解き、間引き（`throttle.rs` の `plan_mouse_move`）が位置の同じ回を捨てる。これが要件 6 の対象。
- `cursor_answer.rs`（224 行）・`cursor_pick.rs`（192 行）: カーソルの形。`plan_cursor` の `CursorTrigger::Hover`（135〜142 行）は、押していない（`Hold::Free`）かつ当たり判定の上（`Spot::Region`）のときだけ `Hold::Resting(Hover)` にする。当たり判定の無い所（`Spot::Plain`）では形を替えない。
- 押している状態の読み口: `PointerState` は押した刻み・放した刻みの旗しか持たない（`wintf/src/ecs/pointer/types/mod.rs` 96〜131 行）。押し続けを知る手段は 3 つある。
  - `wintf::ecs::drag::read_drag_state(|s| s.is_button_held())`（左だけ・`drag/state/mod.rs` 111・149 行）。
  - `MouseWiring.presses`（押下で書き、放しで消す・`click.rs`）。窓の外へ出ると右・中・拡張は捨てる（`char_watch.rs` 38〜44・316〜318 行）。
  - `GetAsyncKeyState`（カーソルの形 `wintf/src/ecs/cursor/answer.rs` 141〜147 行・ツールチップ `tooltip/os.rs` 57〜62 行が使う）。`areka-input` の束縛には無い。

### 1.2 OS の通知（`WM_MOUSEHOVER`）の今の扱い

- 掛ける所: `crates/wintf/src/ecs/cursor/answer.rs` の `on_set_cursor`（179〜223 行）。`plan_set_cursor`（49〜74 行）が `rearm_hover` を立てるのは、当たりが `HTCLIENT`・答えが `CursorReply::Show`・引き金が移動の 3 つが揃ったときだけ。`TME_HOVER | TME_LEAVE` と `HOVER_DEFAULT`（利用者の OS の設定の時間）で掛ける。
- 掛からない場面（ブリーフの「透けた所では掛けられない」を確かめた結果）:
  - 絵の透けた所（`see_through`）→ 答えは `Keep` → 掛けない。
  - 答えが `None`（席にマウスの結線が無い・`ShellCursorAssets` が無い・`CharCursors` が無い）→ 掛けない。OS の通知に乗ると、カーソルの形の資源が無い席では `OnMouseHover` が黙って出なくなる。
  - 当たり判定の無い所（`Spot::Plain`）は矢印を `Show` するので掛かる。
- 受ける所: `window_proc/mod.rs` 84 行 → `on_mouse_hover`（226〜229 行）→ `push_cursor_rc(Hover)`。世界を借りられないと trace を残して捨てる（257〜268 行）。カーソルの下の窓がその窓でないと何もしない（`push_allowed`）。知らせは areka 側の `CursorQuery` の関数（`answer_char_cursor`）に引き金 `Hover` として届くだけで、`char_watch` には届かない。
- 刻みの起こし: `WM_MOUSEHOVER` は `POINTER` の旗で刻みを起こす（`world/tick_wake.rs` 299 行）。
- 透けた所の実際: `WM_NCHITTEST` は当たりが無ければ `HTTRANSPARENT` を返し、左を押している間だけ `HTCLIENT` を返す（`pointer/nchittest_cache.rs` 24〜30・136〜140 行）。したがって透けた所で窓が移動の知らせを受けるのは、ほぼ左を押している間だけである。押している間は送らない（仮定 D）ので、透けた所で掛からないことの実害は小さい。ただし当たりの関数が窓そのものを返す場合（`Over.transparent`・`see_through` の `owner == window`）の起こり方は確かめていない（下の Research Needed 2）。

### 1.3 wintf の配りとドラッグ

- `dispatch_pointer_events`（`pointer/dispatch/mod.rs` 212 行〜）は位置が変わらない刻みでも `OnPointerMoved` を毎刻み配る（コメントに理由: 止まったカーソルの下で出直したバルーンの強調を立て直すため）。ドラッグ中も `PointerState` が在る限り配り続ける（左を押している間は透けた所でも `HTCLIENT`）。
- `PointerState` にメッセージの時刻は無い。見張りが「動いた」を知るのは、その動きを含む刻みの時点になる。

### 1.4 時計と起こし

- `TickWaker::wake_after(Duration)`（`world/tick_waker.rs` 36〜41 行）は「今から `after` 経った後の最初の画面更新」で刻みを回す。預かりは全体で最も早い 1 つ。締め切りの計算は丸めないが、送る時点は締め切りの後の最初の画面更新になる（vsync 1 回ぶん以内の遅れ）。
- `FrameTime`（`graphics/core.rs` 362 行・`dola::TimePoint`）は `shell-hover-animation` が seriko へ送る時刻に使う。入力の時刻は `MouseWiring.now_ms`（`Instant` からの ms）で、ホイールの溜めもこちらを使う。steering（`tech.md` 67 行）は入力の時刻を `Instant` のままでよいとする。
- 自分の時計の前例: wintf のツールチップ（`tooltip/turn.rs` 158〜203 行）は、範囲に入った回に `os::read_hover_time()`（`tooltip/os.rs` 73〜93 行・`SPI_GETMOUSEHOVERTIME`・読めなければ代わりの値と 1 回だけ `warn`）を読み、`arm_after` で締め切りを預ける。待ち時間は設定の 2 倍（WinUI 3 に倣う）。`read_hover_time` は `pub(crate)`。
- `areka-input` の束縛（`bindings.rs`・指示書 `crates/tool-bindings/src/areka-input.txt`）には `SystemParametersInfoW` と `SPI_GETWHEELSCROLLLINES` が既に在る。`SPI_GETMOUSEHOVERTIME` を足すのは指示書に 1 行と生成のし直し。読み方の手本は `balloon_wheel.rs` の `os_wheel_lines`（93〜115 行）。

### 1.5 kanade（`crates/areka-kanade/src/`）

- `msg.rs`: `MouseEventKind`（147〜167 行）に `Hover(HoverEdge)`、`HoverEdge`（181〜186 行）は出入りの 4 語。
- `schedule/steady.rs` の `on_mouse`（77 行〜）: 閉じの握手の保留（`pending_close`）と切り替えの保留（`pending_change`）の間は GET を出さずに trace で捨てる（78〜95 行）。`ButtonUp`・`Wheel`・`Hover(_)` は `mouse_events::on_mouse_extended` へ渡す（133〜135 行）。
- `schedule/mouse_events.rs`（252 行）: `Hover(edge)` の腕（120〜129 行）が名前を選び、`events::mouse_get(id, x, y, "0", scope, region, "0", ..)` で Reference を組み、`debug_sent` で `mouse_event_sent` を残す。`OnMouseHover` の Reference は正典で出入りと同じ並び（Ref2＝0・Ref5＝0・Ref6＝`mouse`）なので、この腕に名前を 1 つ足せば組める。
- `schedule/events.rs`（994 行）: `ALLOWED_EVENT_IDS`（127 行〜）に `OnMouseHover` が無い。冒頭の doc の表（74 行）にも出入りの 4 語の行がある。足すのは語 1 つ＋ukadoc の行 1 つ（＋doc の表に書くなら 1 行）で 996〜997 行。
- 話している最中の返事: 台本が返れば今の台詞を置き換える（`steady.rs` 749・808〜817 行・`value_replaces_active_talk` の 1 か所）。`OnMouseEnter` と同じ扱いになる。
- `MouseEventKind` を網羅して読む所は kanade の外にもある: `crates/areka-input/src/user_response.rs` 101 行（応答の履歴・`Hover(_)` は積まない）・`crates/areka/src/mcp/wait_user_response.rs` 297 行（`Hover(_)` は書かない）。`HoverEdge` に値を足せばどちらも `Hover(_)` の腕が拾い、触らずに済む。`MouseEventKind` に腕を足すと 2 ファイルと `mouse_events.rs` 131〜137 行の「来ないはずの腕」に手が入る。

### 1.6 見送った直し（要件 6）

- `deferred-hit-test.patch` は今の作業木に当たる（`git apply --check` 通過を確かめた）。`MouseMoveThrottle::seen_at` を足し、`on_char_pointer_moved` が解く前に返す。テスト 2 本つき。
- 見張りの時計とは別の道（`on_char_pointer_moved` は `OnMouseMove` の道・見張りは `char_watch`）なので、干渉しない。見張り自身は止まっている間すでに解き直していない（340 行）。

### 1.7 文書・台帳・前の測り

- 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` 3910 行: `status = "absent"`・`owner = ""`・`priority = "A12"`。
- `doc/COMPAT_ARCHITECTURE.md` §8 466 行: カーソルの形の「止まったと見なす時間」は `HOVER_DEFAULT`（既定 400 ミリ秒）で、「OS の通知（`WM_MOUSEHOVER`）で決める・ボタンを押している間は止まったと見なさない」。SSP の時間は測れなかったと書く。462 行: 止まったまま面が替わっても出入りは次に動くまで送らない。
- 完了 `mouse-click-wheel-events` の `research.md` 9 節: SSP 2.9.x で、止まって約 0.5 秒で `OnMouseHover` と `tooltip` の照会が来た（1 回の目視・時間の測りではない）。測り方は排他テストの机＋Win32 の `SendInput`。computer-use のカーソル移動は SSP に届かなかった。
- 後の `shell-tooltip`（brief）は `HoverState` を読むだけで、止まったの決めを共有する見込み。wintf のツールチップは設定の 2 倍を待つので、`OnMouseHover`（1 倍の見込み）と時間が揃わない点は `shell-tooltip` の側の議題になる。

## 2. 要件ごとの資産の対応

| 要件 | 使える物 | 足りない物・制約 |
| --- | --- | --- |
| 1.1 止まったら送る | `HoverState`・`watch_seat` の毎刻み・`send_mouse` | **Missing**: 止まった時計（控えの時刻・締め切り・送ったかの印）。**Missing**: kanade の 1 語 |
| 1.2 Reference の並び | `mouse_get` が出入りと同じ並びを組む・`resolve_hit_owned` の `surface_point` | 無し（`OnMouseMove` と同じ座標の取り方は `HitRegion.surface_point`） |
| 1.3／1.4 1 回だけ・動けばもう 1 回 | 控えの「動いた」の比べ（327 行） | **Missing**: 送った印（控えに 1 つ）。**Constraint**: OS の通知に乗るなら、意味の無い `WM_MOUSEMOVE` で掛け直されて 2 回目が来うる（§3.3） |
| 1.5 動いている間は送らない | 同上 | 「動いた」の定義（1px か OS の矩形か）が案で変わる（§3.2） |
| 1.6 当たり判定の外 | `Spot::Plain` でも OS の通知は掛かる・見張りは `region: None` を持つ | 無し |
| 1.7 出たら送らない | 窓を出ると控えが消える | 無し |
| 1.8 どの窓でも | 控えは窓ごと | 無し |
| 2.1 OS の設定の時間 | ツールチップの `read_hover_time`（wintf 内）・`areka-input` の束縛の `SystemParametersInfoW` | **Missing**: `areka-input` から読む口（束縛の 1 語か wintf の口の公開）。**Unknown**: SSP の約 0.5 秒と 400 ミリ秒の関係 |
| 2.2 丸めずに・入力が無くても送る | `TickWaker::wake_after`・`WM_MOUSEHOVER` の起こし | **Constraint**: 送る時点は締め切り後の最初の画面更新。自分の時計の数え始めは動きを見た刻み（メッセージの時刻は持っていない） |
| 2.3 カーソルの形と食い違わせない | 両方とも OS の設定の時間 | **Constraint**: 2 つの時計を別々に持つと、数え始め・動いたの定義・掛け直しの時点がずれる（§3.2・§3.3） |
| 2.4 動いたら数え直す | 327 行の比べ | 無し |
| 3.1／3.2 押している間・放した後 | `read_drag_state`（左）・`presses`・放しの旗（`PointerState.released`・見張りは配りの前に走るので読める）・`news.drag_ended` | **Missing**: 押し続けの判定を見張りで読む口。**Constraint**: ドラッグ中は窓の中の位置が変わらず「止まっている」に見える |
| 3.3／3.4 送れない場面 | `send_mouse` の門（メニュー・`muted`）・`news.hidden`／`recheck` | **Constraint**: kanade の `pending_close`／`pending_change` は入力の層から見えない（§3.4）。**Unknown**: メニューが開いている間・また見えた後に `PointerState` が残るか |
| 3.5 トークの最中 | 出入りと同じ道 | 返事の台本は今の台詞を置き換える（`OnMouseEnter` と同じ）。SSP の振る舞いは未測 |
| 4.1〜4.3 面が替わったとき | `news.recheck`・`recheck_region` | **Missing**: 送る時点の当たり判定（`HoverState.region` は面が替わっても替えない作り）。要件 6.1 の文言との関係（§3.5） |
| 5.1〜5.3 返事・記録・許可 | `on_mouse_extended`・`debug_sent`・`ALLOWED_EVENT_IDS` | **Missing**: 語 1 つ。`events.rs` は 1,000 行の手前 |
| 6.1〜6.3 解き直しをやめる | `deferred-hit-test.patch`（当たる・テスト 2 本） | 採るかの裁定だけ |
| 7.1〜7.5 測り・§8・台帳・テスト | `with_clock`・`char_watch_tests.rs`（459 行）・`hover_region_tests.rs`（193 行） | **Missing**: SSP の測り（開発者の機械・排他テストの机）。**Constraint**: OS の時間の読み口をテストで差し替える口が要る |

## 3. 要件の仮定と実物の食い違い・気付いた点

### 3.1 ドラッグ中は「止まっている」に見える（仮定 D が必須になる）

ドラッグは窓をカーソルについて動かすので、`PointerState.client_point` は変わらない。見張りの比べ（327 行）は偽になり、自分の時計なら押したまま 400 ミリ秒でドラッグの途中に送ってしまう。押し続けの判定は要件 3.1 のためだけでなく、ドラッグの最中の誤送を防ぐためにも要る。カーソルの形の側は `Hold::Pressed` で同じ問題を避けている（`cursor_pick.rs` 137 行）。

### 3.2 「動いた」の定義が 2 つある

- 見張り: 窓の client 物理 px が 1 でも変われば動いた。
- OS の通知: `TrackMouseEvent` を掛けた点を中心にしたホバーの矩形（`SPI_GETMOUSEHOVERWIDTH`／`HEIGHT`・既定 4×4 px）の内に留まれば止まり。ただし今のカーソルの形は移動の `WM_SETCURSOR` のたびに掛け直すので、実際は「移動の知らせが来るたびに数え直し」に近い（掛け直しで時計が戻るかは Research Needed 1）。

自分の時計を足すとき、カーソルの形と揃えたいなら、どちらかの定義へ寄せる必要がある。

### 3.3 OS の通知に乗ると 2 回目が来うる

カーソルの形の掛け直しは「移動の `WM_SETCURSOR` で `Show`」だけが条件で、位置が変わったかを見ない（`plan_set_cursor`）。窓の重なりが替わったときなどに位置の同じ `WM_MOUSEMOVE` が来ると掛け直され、止まったままでも 2 回目の `WM_MOUSEHOVER` が来る。形には害が無いが、`OnMouseHover` は要件 1.3 に反する。OS の通知に乗る案でも、控えに「この止まりで送った」印を持つ必要がある。

### 3.4 kanade の保留中は入力の層から見えない

閉じの握手と切り替えの保留中は kanade が GET を捨てる（`steady.rs` 78〜95 行）。入力の層の `send_mouse` は送り口へ積めた時点で `true` を返すので、そこで捨てられた分を「送れなかった」と知る手段が無い。ただし保留の後はゴーストが替わる（結線が作り直され控えが消える）か終わるので、要件 3.4 の「数え直し」が要る場面は実際には残らない。要件 3.3 の「送れない場面」のうち、入力の層が見分けるのはメニュー・隠れた窓・`muted` の 3 つとし、kanade の 2 つは今の捨て方に任せる、という書き分けが考えられる。

### 3.5 要件 4.2 と 6.1 の文言

4.2 は「送る時点の面で、カーソルの位置にある当たり判定」を求める。面が替わっていれば送る時点か面が替わった時点で解き直しが 1 回要る。6.1 の「動いた直後の 1 回のほかは解き直さない」は `OnMouseMove` の毎刻みの解き直しを指す意図と読めるが、字面では止まった時計の解き直しも禁じるように読める。`shell-hover-animation` も面が替わったときに解き直している（398〜419 行）。6.1 の対象を `OnMouseMove` の道に絞る書き方が要る。

### 3.6 送れない場面の後の数え直しの起点

- 隠れた窓: `WindowHidden` が付く（`news.hidden`）・外れる（`news.recheck`）の知らせで数え直せる。
- メニュー: 門（`hold`）が閉じている間に締め切りが来たとき、`send_mouse` は `false` を返す。そこで「送った」とすれば 3.3（覚えない）は満たすが、3.4（終わった時点から数え直す）の起点が要る。SSP ではメニューが窓を覆うと `OnMouseLeave`／`OnMouseLeaveAll` が来た（前の測り）。areka でもメニューの間に控えが消えるなら、閉じた後は入り直しとして自然に数え直る。確かめていない（Research Needed 3）。

### 3.7 ブリーフの古い記述

ブリーフの Current State の `crates/areka/src/input_events/` は着地して `crates/areka-input/src/{hover_region,char_watch}.rs`（ブリーフ末尾の再測定のとおり）。要件はすでに新しい場所で書いてある。

## 4. 実装の案

### 案 A: 見張りに自分の時計を足す（既存の部品を広げる）

- `HoverState` に「止まり始めた時刻」と「この止まりで送ったか」を足し、`watch_seat` の上に居る窓の回で締め切りを確かめて送る。締め切りの起こしはホイールの `earliest` に混ぜる。時刻は `wiring.now_ms`、時間は `SPI_GETMOUSEHOVERTIME` を数え始めごとに読む（ツールチップと同じ）。
- 押し続けは `read_drag_state`（左）＋`presses`（右・中・拡張）か、`GetAsyncKeyState`。放した刻みと `news.drag_ended` で数え直す。
- 送る時点に当たり判定を 1 回解く（面が替わっていれば今の面で）。
- 触るファイル: `char_watch.rs`・`hover_region.rs`・兄弟のテスト・kanade の `msg.rs`（`HoverEdge` に 1 値）・`mouse_events.rs`（腕に 1 名）・`events.rs`（語 1 つ）。OS の時間の読み口のために `crates/tool-bindings/src/areka-input.txt` と生成物 `bindings.rs`（または wintf の `tooltip/os.rs` の公開）。
- ✅ 決定論のテストが書きやすい（`with_clock`・OS の時間の差し込み口を `MouseWiring` に持たせれば `char_watch_with` の署名は変えずに済む。署名を変えると `areka`・`areka-session` のテスト 5 ファイルに波及する）。
- ✅ カーソルの形の資源・世界の借用に左右されない。
- ❌ カーソルの形の `mousehover*` とは別の時計になる。数え始め（見張りは動きを見た刻み・OS はメッセージの時点）と「動いた」の定義（§3.2）が少しずれ、要件 2.3 を字面どおりには保証できない。
- ❌ `char_watch.rs` は 519 行で、時計の分を足しても 1,000 行には遠いが、`watch_seat` は既に長い。止まったの判断は `hover_region.rs` の純関数に置くのが今の形に合う。

### 案 B: OS の `WM_MOUSEHOVER` に乗る

- wintf の `on_mouse_hover` の知らせを areka の見張りまで運ぶ。運び方は 2 通り: ①wintf に新しい受け手（例: 窓の entity への印か、`OnPointer*` と同じ形の受け手）を足す ②areka の `answer_char_cursor` が引き金 `Hover` を受けたことを `CharCursors` に書き、見張りが読む。
- ✅ 時間は OS が数えるので、要件 2.2 の「丸めない」と 2.3 の「同じ止まり」を一番強く満たす。
- ❌ 掛かるのは答えが `Show` のときだけ（§1.2）。カーソルの形の資源が無い席・答えの関数が無い世界では黙って送らない。
- ❌ 世界を借りられないときの知らせは捨てられる（`push_cursor_rc`）。形なら次の移動で直るが、`OnMouseHover` は 1 回ぶん失う。
- ❌ 意味の無い移動で掛け直され 2 回目が来うる（§3.3）ので、控えの印は結局要る。
- ❌ 押している間も移動の `WM_SETCURSOR` で掛け直される（押下の形も `Show`）。押し続けの判定は結局要る。
- ❌ 決定論のテストは「知らせが来た」を差し込む形になり、時間そのもの（ちょうど 400 ミリ秒で 1 回・その 1 ミリ秒前は送らない＝要件 7.4）は OS の仕事なのでテストで固定できない。
- 触るファイル: 案 A の kanade 側に加え、`crates/wintf/src/ecs/cursor/answer.rs`・`crates/areka-input/src/cursor_answer.rs`（①なら wintf の配りの部品も）。

### 案 C: 見張りの時計を 1 つの元にし、カーソルの形もそこから出す（混ぜる）

- 案 A の時計で「止まった」を決め、送るのと同じ回に `wintf::ecs::cursor::answer::push_cursor(world, window, CursorTrigger::Hover)`（公開済み・`areka-runtime` の `shell_cursor_assets.rs` 219 行が `Refresh` で使う前例あり）を呼んで形を替える。`on_set_cursor` の `TME_HOVER` の掛け直しはやめる（`TME_LEAVE` は `mouse_move.rs` の `track_mouse_leave` が別に掛けている）。
- ✅ 2 つの「止まった」が定義上 1 つになり、要件 2.3 を構造で満たす。時間・動いたの定義・押している間の扱いを 1 か所で決め、テストで固定できる。
- ✅ 後の `shell-tooltip` も同じ時計を読める。
- ❌ 完了 `shell-mouse-cursor` の決め（§8 466 行「OS の通知で決める」）を改める。`wintf` の `answer.rs`（`rearm_hover` の削除）と `answer_tests.rs`、§8 の 466 行の書き換えが要る。C44 の触ってよいファイルでは「OS の知らせに乗る場合の 2 ファイル」として挙がっているので、範囲の中で収まる見込み。
- ❌ 形の替わる時点が OS の数え方から見張りの数え方（動きを見た刻みから数える）に変わる。差は 1 フレーム以内。

### 案ごとの比べ（要約）

| 観点 | 案 A | 案 B | 案 C |
| --- | --- | --- | --- |
| 要件 2.3（食い違わせない） | 近いが字面では保証しない | 強い | 構造で保証 |
| 要件 7.4（時間をテストで固定） | できる | できない（OS の仕事） | できる |
| 黙って送らない場面 | 無し | 形の資源が無い席・世界が借りられない回 | 無し |
| 触るファイルの増え | 束縛 1〜2 | wintf と cursor_answer | wintf の `answer.rs`・§8 の 1 行 |
| 完了 spec の決めの改め | 無し | 無し | `shell-mouse-cursor` の §8 466 行 |

## 5. 規模と危険

- **規模: S〜M（5〜7 タスク・直しを採れば +1）**。kanade は語 1 つと腕 1 名で済み、見張りに時計 1 つ・押し続けの判定・テストが主な仕事。SSP の測りが 1 タスク。
- **危険: 中**。SSP の測りの答え（時間・繰り返し・判定の外・ドラッグ中・トークの最中）で要件の仮定が動く。カーソルの形との揃え方（案の選び）で完了 spec の決めに手が入りうる。技術そのものは今の部品の組み合わせで、新しい依存は無い。

## 6. 設計への申し送り

### Research Needed（設計の段で調べる）

1. `TrackMouseEvent(TME_HOVER)` を止まったまま掛け直すと、OS の時計は最初から数え直すか（案 A でカーソルの形とのずれがどれだけ出るか・案 B の 2 回目の起こり方）。Microsoft の文書と実機の短い測りで確かめる。
2. キャラクターの窓で当たりの関数が窓そのものを返す場面（`Over.transparent`・`see_through` の `owner == window`）が、左を押している間のほかにあるか。
3. 右クリックのメニューが開いている間（Win32 のメニューの入れ子のループ）に刻みが回るか、`PointerState` と控えが残るか。メニューを閉じた後、動かさずに居るときに入り直しとして数え直るか。
4. 隠れた窓がまた見えたとき、カーソルが動かなくても `WM_MOUSEMOVE` が来て `PointerState` が立つか（要件 3.4 の起点）。
5. SSP の約 0.5 秒が OS の設定（`SPI_GETMOUSEHOVERTIME`）に従うのか固定なのか。OS の設定を変えて SSP の時間が動くかを測る（設定を戻す手順込み・開発者の許可の上で）。
6. 送る時点の遅れ: `wake_after` の締め切りから最初の画面更新までの遅れが、要件 2.2 の「丸めずに」として許されるか（ホイールの溜めと同じ扱い）。

### SSP の測りの段取り（要件 7.1）

- 前の測り（完了 `mouse-click-wheel-events` の 9 節）と同じ: 排他テストの机を取り、Win32 の `SendInput` で動かし、`ghost\master\ssp_shiori_log.txt` の差分で数える。computer-use のカーソル移動は SSP に届かない。reload を打つときは毎回許可を取る。
- 測る点: ⑴ 止まってから `OnMouseHover` までの時間（SHIORI 呼出ログの時刻・数回）⑵ 止まり続けたときの繰り返し ⑶ 当たり判定の外・Reference4 ⑷ 押したまま止める・ドラッグの途中で止める・放した後 ⑸ トークの最中 ⑹ `OnMouseMove` との並び ⑺ 止まっている間に面が替わったとき ⑻ メニューを閉じた後。

## 決めの項目（要件討議へ）

1. **止まった時計の持ち方**: 案 A（見張りに自分の時計）・案 B（OS の `WM_MOUSEHOVER` に乗る）・案 C（見張りの時計を 1 つの元にし、カーソルの形の `mousehover*` もそこから出して `TME_HOVER` をやめる）のどれにするか。要件 2.3 の「食い違わせない」を構造で保証するか、近似でよいか。
2. **「動いた」の定義**: 窓の client 物理 px が 1 でも変われば動いた（今の見張り）か、OS のホバーの矩形（既定 4×4 px）の内は止まりとみなすか。
3. **要件 2.2 の「丸めずに」の範囲**: 数え始めを見張りが動きを見た刻みにしてよいか。送る時点が締め切り後の最初の画面更新になる遅れを、要件の文で許すと書くか。
4. **押し続けの読み方**: `read_drag_state`（左）＋`presses`（右・中・拡張）か、`GetAsyncKeyState`（束縛を 1 語足す）か。ドラッグ中は窓の中の位置が変わらないので、どちらかは必ず要る。
5. **送れない場面の分け方**: 入力の層が見分けるのをメニュー・隠れた窓・`muted` の 3 つとし、kanade の保留（閉じの握手・切り替え）は今の捨て方に任せる、と要件 3.3／3.4 に書き分けるか。門で送れなかった回を「送った」と覚えるか。
6. **kanade の値の置き場所**: `HoverEdge` に 5 つ目の値を足す（`user_response.rs`・`mcp/wait_user_response.rs` は触らずに済み、応答の履歴に載らない）か、`MouseEventKind` に新しい腕を足す（名前は正確だが C44 の範囲の外の 2 ファイルに手が入る）か。あわせて `wait_user_response` の履歴に `OnMouseHover` を載せるか。
7. **要件 4.2 と 6.1 の文言の整理**: 送る時点・面が替わった時点の 1 回の解き直しを 6.1 の例外と書くか、6.1 の対象を `OnMouseMove` の道に絞るか。
8. **見送った直しを採るか（仮定 H）**: パッチは今の main に当たる。採るなら `lib.rs`・`throttle.rs`・`char_pointer_tests.rs` に触る。
9. **OS の時間の読み口**: `areka-input` の束縛に `SPI_GETMOUSEHOVERTIME` を足す（`crates/tool-bindings/src/areka-input.txt` と生成物）か、wintf の `tooltip/os.rs` の `read_hover_time` を公開するか。テストの差し込み口は `MouseWiring` に持たせるか（`char_watch_with` の署名を変えると 5 ファイルのテストに波及する）。
10. **トークの最中の返事**: 返事の台本は今の台詞を置き換える（`OnMouseEnter` と同じ）。SSP の測りでこれと違えば要件 3.5 を改める。
11. **SSP の測りの項目と順**: 上の ⑴〜⑻。とくに ⑴ の時間が OS の設定に従うか（Research Needed 5）で要件 2.1 が決まる。

## 7. SSP の測り（2026-12-19）

### 7.1 段取り

- SSP（`C:\wintools\ssp`）に `\![call,ghost,．さくら]` で `．さくら`（`dot_sakura`・華和梨・SHIORI/2.x・SHIORI 呼出ログ有効）を呼び足した。シェルは `surface0` が 228×338 で、窓は 2 倍の拡大（456×676）。当たり判定は `Head`（74,64–142,89）・`Face`（79,115–133,146）・`Bust`・`Mouse`。
- 排他テストの机を取り、Python の ctypes で `SendInput`（`MOVE|ABSOLUTE|VIRTUALDESK`・per-monitor DPI）を送った。15 ミリ秒おきに 10 歩で歩かせ、最後の一歩の直後の時刻を控えた。送られた要求は `ghost\master\ssp_shiori_log.txt` の差分で読んだ（時刻はミリ秒）。reload・設定の変更はしていない。終わった後は両方のゴーストを `\-` で閉じて SSP を落とした。
- OS の「マウスを止めたと見なす時間」（`SPI_GETMOUSEHOVERTIME`）はこの機械で 400 ミリ秒。設定を変えて SSP の時間が動くかは測っていない（OS の設定を変えるため）。

### 7.2 答え

| 測った場面 | SSP の振る舞い |
| --- | --- |
| 当たり判定の中で動いてから止まる | 最後の動きから 444・455・462・471・487・495・505 ミリ秒（7 回）で `OnMouseHover` が 1 回来た。続けて `tooltip` の照会（`GET Sentence`・`ID: tooltip`）が同じミリ秒に来た |
| 止まり続ける | 2 回目は来ない（3〜4 秒。11-17 の古い記録では 16 秒） |
| 送った後、同じ当たり判定の中で動いてまた止まる | 来ない（4 回止めて 0 回）。当たり判定の無い所を通って同じ判定へ入り直すと、また来る |
| 当たり判定へ入った動きのまま止まる（入った後に判定の中で 1 度も動かない） | 来ない（3〜4 秒。古い記録では窓の外から入って 6 秒・15 秒） |
| 窓の上の、当たり判定の無い不透明な所で止まる | 来ない（3 秒。古い記録では約 750 ミリ秒を 3 回） |
| 絵の透けた所 | 窓から出た扱い（`OnMouseLeaveAll`）で、来ない |
| 当たり判定の中で動いた直後に左ボタンを押し、動かさず 2 秒押し続ける | 来ない。`OnMouseDown`→`OnMouseUp`→`OnMouseClick` だけ |
| 放した後に判定の中で動いて止まる | 来ない（2 秒）。押した後は、その判定を出て入り直すまで来ない |
| トークの最中（`\_w[7000]` の台本の再生中） | 来る（487 ミリ秒・`Status: talking,balloon(0=0)`） |
| Reference | R0／R1＝止まった位置のサーフェス座標（最後の動きの位置）・R2＝0・R3＝スコープ・R4＝当たり判定の名前・R5＝0・R6＝`mouse`。正典の並びどおり |

### 7.3 読み

- SSP の `OnMouseHover` は「当たり判定に入るたびに、多くて 1 回」。止まるたびではない。
- 数え始めは「当たり判定に入った後の、判定の中での動き」。入った動きそのものでは数え始めない。実際のマウスは 1 回の動きで判定へ入って止まることはまず無いので、利用者に見える差は小さく、`SendInput` の跳びで目立った癖と読める。
- 時間は 400 ミリ秒＋約 50〜100 ミリ秒。OS の `WM_MOUSEHOVER`（既定 400 ミリ秒）に乗り、記録を書くまでの遅れが足されている形と合う。OS の設定に従うかは確かめていない。
- 押すと、その判定に居る間の 1 回ぶんを使い切る（放しても戻らない）。
- トークの最中でも送る。

### 7.4 要件の仮定との照合

| 仮定 | 測りの答え |
| --- | --- |
| A（OS の設定の時間） | 合う（400 ミリ秒＋遅れ）。OS の設定に従うかは未確認 |
| B（止まるごとに 1 回） | 違う。当たり判定に入るごとに 1 回 |
| C（判定の外でも送る・R4 は空） | 違う。判定の外では送らない |
| D（押している間は送らず、放してから数え直す） | 前半は合う。後半は違う（放しても、その判定に居る間は送らない） |
| E（トークの最中も送る） | 合う |
| F・G・H | 測っていない（F・G は areka の作りの話、H は SSP に無い） |

## 8. 要件討議での振り分け（2026-12-19）

上の「決めの項目」のうち、how に当たるものは設計の段（`/kiro-design`）で決める。

- **設計に回す**: 1 止まった時計の持ち方（案 A／B／C。要件 2.3 をどう満たすか）・2 「動いた」の定義（1 px か OS のホバーの矩形か）・4 押し続けの読み方・6 kanade の値の置き場所（`HoverEdge` か `MouseEventKind` か・`wait_user_response` の履歴に載せるか）・9 OS の時間の読み口とテストの差し込み口・Research Needed 1〜4・6。
- **要件で直した**: 3（要件 2.2 を「期限は丸めずに決め、期限の後の最初の回で送る」に改めた・ホイールの溜めと同じ）・5 の前半（要件 3.3 を「ほかのマウスのイベントと同じ所で止める」に改めた）・7（要件 6.1 の対象を `OnMouseMove` の道に絞った）・10（SSP もトークの最中に送ると測れた）・11（7 節で測った）。
- **要件討議の議題にした**: 5 の後半（送れない場面の後）・8（見送った直し）と、7 節の測りで仮定と違った点。

## 9. 設計の段の調べと決め（2026-12-19・`kiro-spec-design`）

### 9.1 要約

- **調べの種類**: 既存の仕組みの拡張（light）。外部の依存は足さない。調べは作業木のコードを読むことで済ませ、Web の調べとサブエージェントは使っていない。
- **使ったスキルと規則**: `kiro-spec-design` の規則（design-principles・design-discovery-light・design-synthesis・design-review-gate）と、文の書き方の `japanese-writing`。
- **新しく分かったこと**:
  - `PointerState` の `left_down`〜`xbutton2_down` は「この刻みに押しが届いた」旗で、配り（`dispatch_pointer_events`）の後に下ろされる（`crates/wintf/src/ecs/pointer/types/mod.rs`）。見張りは配りの前に走るので、押した刻みを読める。押し続けは `MouseWiring.presses`（鍵＝窓とボタン・押しで書き放しで消す・`click.rs`）で分かる。左のドラッグの間も左の控えは残る。
  - `wintf::ecs::cursor::answer::push_cursor(world, window, trigger)` は公開済みで、`areka-runtime` の `shell_cursor_assets.rs` と wintf の `clickthrough/controller.rs` が使う。`CursorQuery` の資源が無い世界では何もしない（見張りのテストはこの資源を入れない）。
  - 離脱の見張り `TME_LEAVE` は wintf の `mouse_move.rs` の `track_mouse_leave` が `WM_MOUSEMOVE` のたびに掛ける。カーソルの形の `TME_HOVER` を残しても外しても、出入りの知らせは変わらない。
  - `HoverEdge` を網羅して読む所は kanade の `schedule/mouse_events.rs` だけ。`crates/areka-input/src/user_response.rs` と `crates/areka/src/mcp/wait_user_response.rs` は `Hover(_)` の腕で受けるので、値を足しても触らずに済む。
  - 見張りのテスト（`char_watch_tests.rs`）が時計を進める幅は最大 200 ミリ秒。テストの止まったと見なす時間を 400 ミリ秒にしても、今のテストに `OnMouseHover` は混ざらない見込み。

### 9.2 8 節で設計に回した項目の答え

| 項目 | 決め | 理由 |
| --- | --- | --- |
| 1 時計の持ち方 | 案 A に「送る回にカーソルの形へ `CursorTrigger::Hover` を押す」を足した形（以下、案 A'）。`OnMouseHover` は見張りの時計だけで決める。カーソルの形は今までどおり OS の `WM_MOUSEHOVER` でも替わる | 要件 2.3 は「送る ⇒ 形も止まった状態」の向きだけを求め、逆（形だけ替わる）を許す。案 A' は送る回に形を押すので、この向きを作りで満たす。wintf の `answer.rs` と §8 の既存の行（466 行）を変えずに済む。案 C は議題に残す |
| 2 「動いた」の定義 | 窓の client 物理 px が 1 でも変われば動いた（今の見張りの比べのまま） | 出入り・`OnMouseMove` の間引きと同じ物差しになり、テストで境目を固定できる。OS のホバーの矩形（既定 4×4 px）は議題に残す |
| 4 押し続けの読み方 | その刻みの押しの旗（`PointerState`）か、その窓の押下の控え（`MouseWiring.presses`）が在れば「押している」 | 押しと放しは知らせが在る（プッシュで読める）。`GetAsyncKeyState` の束縛を足さずに済み、テストは決定論で書ける |
| 6 kanade の値の置き場所 | `HoverEdge` に 5 つ目の値 `Rest` を足す。応答の履歴（`wait_user_response`）には載せない | Reference の並びが出入りと同じで、腕は名前を 1 つ足すだけ。C44 の範囲の外の 2 ファイルに触らない。出入りも履歴に載せていない |
| 9 OS の時間の読み口とテストの差し込み口 | `areka-input` の束縛の指示書に `SPI_GETMOUSEHOVERTIME` を足す。`MouseWiring` に関数ポインタ `hover_ms` を持たせ、`new` は OS を読む関数、テストの構築子 `with_clock` は 400 を返す関数を入れる | wintf の `tooltip/os.rs` は C44 の範囲の外。`char_watch_with` の署名を変えないので、本体と `areka-session` のテストへ波及しない |
| Research Needed 1 | 案 A' では答えが設計を変えない | 形は OS の時計のままで、送る回に形を押す |
| Research Needed 2 | 透けた所（持ち主が窓そのもの）は当たり判定無しとして数えない | 今の見張りと同じ扱い。SSP も透けた所では窓から出た扱い（7.2 節） |
| Research Needed 3・4 | 作りで両方の場合を受ける。控えが消えれば入り直しとして数え、控えが残れば門が開いた後の最初の刻みから数え直す | 門が開いた後に刻みが来ないと数え直しが遅れる。実機で短く確かめる（議題） |
| Research Needed 6 | 要件 2.2 の改めで、期限の後の最初の刻みで送ることが決まっている | ホイールの溜めと同じ |

### 9.3 合成（一般化・作るか採るか・簡素化）

- **一般化**: 出入りと止まりは、どちらも「当たり判定に居る間（滞在）」の上の出来事である。止まりの時計を `HoverState` の 1 欄にし、滞在が替わったとき（`plan_hover` が当たり判定の名前の変化を見たとき）に時計を戻す。後の `shell-tooltip` も同じ控えを読めるが、そのための読み口は作らない。
- **作るか採るか**: OS の `WM_MOUSEHOVER` を `OnMouseHover` の元には採らない。カーソルの形の資源が無い席と世界を借りられない回で黙って送らない、時間をテストで固定できない、意味の無い移動で掛け直される、送れない場面の後の数え直しの起点を作れない、の 4 つが理由である。自前の時計は既存の部品（`MouseWiring.now_ms`・`TickWaker::wake_after`・ホイールの溜めの最も早い期限）の組み合わせで済む。
- **簡素化**: 案 C の「`TME_HOVER` をやめて形も見張りの時計から出す」は要件 2.3 の向きに要らないので採らない。止まりの判断は純関数 1 つ（`plan_rest`）、状態は `HoverState.rest` の 1 欄、OS の時間の差し込みは関数ポインタ 1 つにする。

### 9.4 危険と手当て

- **門が開いた後に刻みが来ない**: メニューが閉じた・隠れた窓がまた見えた後、カーソルが動かず、ほかの起こしも無いと、数え直しが次の刻みまで遅れる。メニューの門（`hold.rs`）で刻みを起こすのは C44 の範囲の外。OS が窓の入れ替わりで送る `WM_MOUSEMOVE` で刻みが回る見込みで、実装の段の実機の短い確かめで決める。
- **面が替わった後のカーソルの形**: カーソルの形の控え（`cursor_pick` の `WindowCursor.spot`）は次の移動まで古い面のままなので、面が替わって当たり判定が現れた所では、送る回に形を押しても `mousehover*` に替わらないことがある。形の側の決まり（`shell-mouse-cursor`）で、本書は変えない。
- **押下の控えが残り続ける**: 放しが届かず控えが残ると、その窓では出るまで送らない。左は捕捉で放しが届き、右・中・拡張は窓を出ると捨てる（`char_watch.rs`）ので、残り続ける道は見つかっていない。
- **既存のテストの起こしの検査**: 当たり判定の上で止まるテストでは、止まりの期限が起こしの預かりに混ざる。ホイールの期限（100 ミリ秒）より遅いので最も早い期限は変わらないが、「何も預けていない」を確かめるテストがあれば直す。

## 10. 設計の討議の決め（2026-12-19）

`design.md` の「設計の討議の決め」が正本。検証（`design-validation.md`）の指摘 3 件はすべてそこで閉じた。

- 指摘 1（止まったまま面が替わると形が `mousehover*` にならない）→ `answer_char_cursor` が `Hover` のときに今の面で当たりを引き直す。
- 指摘 2（門が開いた後に刻みが来ない）→ 門が開く所（`HoldGuard::drop`・`set_muted(false)`）で刻みを起こす。開く時点が分かっているので、見に行く形（100 ミリ秒ごとの起こし）は取らない。
- 指摘 3（左の押下の控えが残ると、その窓で送らなくなる）→ 押しているかを OS のボタンの今の状態（`GetAsyncKeyState`）で読み、areka の控えを読まない。

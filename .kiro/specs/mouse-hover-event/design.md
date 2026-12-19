# 設計: mouse-hover-event

## Overview

**Purpose**: キャラクターの窓の当たり判定の上でカーソルを止めたとき、areka が SHIORI へ `OnMouseHover` を正典の Reference の並びで送る。`OnMouseHover` に返事を用意したゴーストは、SSP と同じ場面で返事を呼ばれる。

**Users**: `OnMouseHover` を使うゴーストの作者と、そのゴーストの利用者。後の `shell-tooltip` は、本書が決めた「止まったと見なす時間」と滞在ごとの時計を読む見込み。

**Impact**: 入力の見張り（`crates/areka-input/src/char_watch.rs` の `watch_seat`）が窓ごとに持つ控え `HoverState` に、当たり判定の滞在ごとの時計を 1 欄足す。期限はホイールの溜めと同じ起こし（`TickWaker::wake_after`）で預け、期限の後の最初の刻みで送る。kanade は出入りの値 `HoverEdge` に 5 つ目の値を足して `OnMouseHover` を組み立てる。あわせて、止まったカーソルの当たり判定を `OnMouseMove` の道で毎刻み解き直す費用を、用意済みの直し（`deferred-hit-test.patch`）で無くす。

### Goals

- 名前の付いた当たり判定に居る間、止まったと見なす時間（利用者の OS の設定）のあいだ動かなければ、その滞在で 1 回だけ `OnMouseHover` を送る（要件 1・2）。
- ボタンを押している間・押した後の同じ滞在・送れない場面では送らず、場面が終わった刻みから数え直す（要件 3）。
- 止まっている間に面が替わっても数え直さず、送る時点の面で当たり判定を決める（要件 4）。
- 送る回には、カーソルの形も `mousehover*` の状態へ替える（要件 2.3）。
- 決定論のテストで、期限ちょうどに 1 回・1 ミリ秒前は 0 回などを固定する（要件 7.4・7.5）。

### Non-Goals

- `OnMouseEnter`／`OnMouseLeave`・`OnMouseEnterAll`／`OnMouseLeaveAll`・クリック・ホイールの送り方と時機の変更。
- SSP が `OnMouseHover` の直後に送る `tooltip` の照会と、ツールチップ（`shell-tooltip`）。
- カーソルの形が OS の `WM_MOUSEHOVER` で替わる今の仕組み（`shell-mouse-cursor`）の変更。
- バルーンの窓の上のホバー・タッチとペンの見分け・当たり判定の解き方・`OnMouseMove` の間引きの決まり。

## Boundary Commitments

### This Spec Owns

- 当たり判定の滞在ごとの止まりの時計（`HoverState.rest`）と、それを進める純関数 `plan_rest`。滞在が替わったときに時計を戻す決まり（`plan_hover` の中）。
- 見張りの止まりの回: 期限の確かめ、送る時点の当たり判定の解き直し、`OnMouseHover` の送り、送る回のカーソルの形の押し、期限の起こしの預け。
- OS の「マウスを止めたと見なす時間」の読み口（`os_hover_ms`）と、テストの差し込み口（`MouseWiring.hover_ms`）。
- ボタンを押しているかの読み口（`os_buttons_held`・OS のボタンの今の状態）と、テストの差し込み口（`MouseWiring.buttons_held`）。
- 送りの門が開くとき（メニューの門の取っ手を落とす・席の `muted` を解く）に刻みを 1 回起こすこと（`hold.rs` の `HoldGuard::drop`・`MouseWiring::set_muted`）。
- カーソルの形の答え（`answer_char_cursor`）が `Hover` を聞かれたときに、今の面で当たりを引き直すこと（要件 2.3）。
- kanade の値 `HoverEdge::Rest` と、その組み立て（イベント名 `OnMouseHover`）、送ってよいイベントの表への追加。
- 止まったカーソルの当たり判定を `OnMouseMove` の道で解き直さない直し（`MouseMoveThrottle::seen_at`・`on_char_pointer_moved` の早い戻り）。
- `doc/COMPAT_ARCHITECTURE.md` §8 の末尾の 1 行と、網羅台帳の `ukadoc:list_shiori_event:OnMouseHover:1` の項目。

### Out of Boundary

- 出入りの決まり（`plan_hover` の送る出入りとその順）。本書は `plan_hover` に時計を戻す 1 か所を足すだけで、送る出入りを変えない。
- 送りの門（`MouseWiring::send_mouse` のメニューの門・`muted`）と kanade の保留中の捨て方（`schedule/steady.rs`）。本書はそのまま通る。
- カーソルの形の決め方（`cursor_pick.rs` の `plan_cursor`）と、wintf の `on_set_cursor` の `TME_HOVER` の掛け直し（`crates/wintf/src/ecs/cursor/answer.rs`）。本書は公開の `push_cursor` を呼び、`cursor_answer.rs` で `Hover` のときの当たりを引き直すだけ。
- メニューの門の閉じ方（`hold::engage` の呼び手）・窓の隠し方・席の `set_muted` の呼び手。本書は門が開く 2 か所に刻みの起こしを足すだけ。
- 応答の履歴（`user_response.rs`・本体の `mcp/wait_user_response.rs`）。`OnMouseHover` は出入りと同じく履歴に載せない。
- 当たり判定の解き方（`areka_runtime::hit_region`）と `OnMouseMove` の間引きの決まり（`plan_mouse_move` の規則）。

### Allowed Dependencies

- `areka-input` → `areka-kanade`（既存・`HoverEdge`・`MouseInput`）・`wintf`（既存・`PointerState`・`WindowHidden`・`TickWaker`・`wintf::ecs::cursor::answer::push_cursor`・`CursorTrigger`）・`areka-runtime`（既存・`HitRegion`）。
- `areka-input` の非公開の束縛に `SPI_GETMOUSEHOVERTIME`・`GetAsyncKeyState`・`VK_LBUTTON`・`VK_RBUTTON`・`VK_MBUTTON`・`VK_XBUTTON1`・`VK_XBUTTON2` を足す（指示書 `crates/tool-bindings/src/areka-input.txt`）。束縛の型は crate の外へ出さない。
- 依存の向き: `areka-kanade` → `areka-input` の向きは足さない。kanade は入力の層を知らない。外部 crate は足さない。

### Revalidation Triggers

- `HoverState` の形・`plan_hover` の滞在の区切り方が変わったとき → `shell-tooltip`（同じ控えを読む）と本書の時計を確かめ直す。
- `HoverEdge` の値が増減したとき → kanade の `mouse_events.rs` と、`Hover(_)` で受ける `user_response.rs`・`mcp/wait_user_response.rs` を確かめ直す。
- `PointerState` の押しの旗を下ろす時機、または見張りと配り（`dispatch_pointer_events`）の順が変わったとき → 押した刻みの読み方を確かめ直す。
- `MouseWiring::send_mouse` の門の条件が増えたとき → 見張りの「門が閉じている」の判定（`MouseWiring::is_closed`）を揃える。
- カーソルの形の `CursorTrigger::Hover` の意味が変わったとき → 送る回の形の押し（要件 2.3）を確かめ直す。

## Architecture

### Existing Architecture Analysis

- 見張りは `Input` の段で `dispatch_pointer_events` の前に毎刻み走る排他の系で、席ごとに `watch_seat` を回す。窓ごとの控え `HoverState` が表に在る間が「窓の上に居る」（`OnMouseEnterAll` から `OnMouseLeaveAll` まで）。窓を出ると控えは消える。
- 「動いた」は `prev.client != o.client`（窓の client 物理 px）。動かずホイールも無い窓は当たり判定を解かない。
- 時刻は `MouseWiring.now_ms`（`Instant` からの ms・テストは `with_clock` で差し替える）。ホイールの溜めは期限を `now_ms` で決め、最も早い期限で `TickWaker::new().wake_after(..)` を預ける。
- 送りは `MouseWiring::send_mouse` の 1 か所で、メニューの門（`hold::is_held()`）と `muted` で止める。kanade は閉じの握手と切り替えの保留の間、マウスの GET を trace で捨てる。
- カーソルの形は wintf の `on_set_cursor` が移動のたびに `TME_HOVER | TME_LEAVE` を掛け、`WM_MOUSEHOVER` で `CursorTrigger::Hover` を `CursorQuery`（areka の `answer_char_cursor`）へ渡す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    WinMsg[Win32 mouse messages] --> Pointer[wintf PointerState]
    Pointer --> Watch[char_watch watch_seat]
    Watch --> HoverPlan[hover_region plan_hover]
    Watch --> RestPlan[hover_region plan_rest]
    Watch --> Resolve[resolve_hit_owned]
    Watch --> Send[MouseWiring send_mouse]
    Watch --> CursorPush[wintf push_cursor Hover]
    Watch --> Waker[TickWaker wake_after]
    Send --> Kanade[kanade on_mouse_extended]
    Kanade --> Shiori[SHIORI GET OnMouseHover]
    CursorPush --> CursorAnswer[answer_char_cursor]
    Pointer --> MoveHandler[on_char_pointer_moved]
    MoveHandler --> Throttle[throttle seen_at and plan_mouse_move]
```

**Architecture Integration**:
- **選んだ形**: 案 A'（見張りの自前の時計で `OnMouseHover` を決め、送る回にカーソルの形へ `Hover` を押す）。比べは `research.md` 4 節と 9.2 節。
- **境界の分け方**: 止まりの判断は `hover_region.rs` の純関数、Win32 と世界に触る所（OS の時間の読み・形の押し・起こし）は `char_watch.rs` に置く。出入りの `hover_region.rs`／`char_watch.rs` の分け方と同じ。
- **残す形**: `HoverState` の窓ごとの控え・`plan_*` の純関数・`send_mouse` の門・ホイールの最も早い期限の起こし・`MouseWiring` の差し替えの口（`now_ms` と同じ形）。
- **新しい部品の理由**: 時計（`RestClock`）は要件 1.3・1.4・3.2 の「滞在ごとに 1 回」を持つ所が要るため。OS の時間の読み口は要件 2.1 のため。
- **steering との合い方**: 入力の時刻は `Instant` のままでよい（`tech.md`）。束縛は crate ごとに非公開（指示書 1 行）。時刻は丸めない（期限は ms の和で決め、刻みに丸めない）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 入力の層 | `areka-input`（ワークスペース）・bevy_ecs 0.20 | 止まりの時計・送り・起こし | 新しい依存は無い |
| 窓とカーソル | `wintf`（ワークスペース） | `PointerState`・`TickWaker`・`push_cursor` | 公開の口を呼ぶだけで変えない |
| SHIORI の組み立て | `areka-kanade`（ワークスペース） | `HoverEdge::Rest` → `OnMouseHover` | `events.rs` は 996 行（1,000 行の手前） |
| Win32 | `SystemParametersInfoW(SPI_GETMOUSEHOVERTIME)`・windows-bindgen 0.103 | 止まったと見なす時間 | 指示書に 1 語足して束縛を作り直す |

## File Structure Plan

### Directory Structure

```
crates/areka-input/src/
├── hover_region.rs            # HoverState.rest・RestClock・RestPhase・RestSighting・RestPlan・plan_rest
├── hover_region_tests.rs      # plan_rest の規則ごとのテスト・HoverState の組み立てに rest を足す
├── char_watch.rs              # 止まりの回（watch_rest）・os_hover_ms・push_hover_cursor・起こしの共有
├── char_watch_rest_tests.rs   # 新規: 見張りを注入の時計で回す止まりのテスト（要件 7.4）
├── lib.rs                     # MouseWiring.hover_ms・buttons_held・is_closed・set_muted の起こし・on_char_pointer_moved の早い戻り
├── hold.rs                    # HoldGuard::drop で刻みを起こす
├── cursor_answer.rs           # Hover を聞かれたら今の面で当たりを引き直す
├── throttle.rs                # MouseMoveThrottle::seen_at
├── char_pointer_tests.rs      # 解き直しを省くテスト 2 本（用意済みの直し）
└── bindings.rs                # 生成物: SPI_GETMOUSEHOVERTIME・GetAsyncKeyState・VK_* を足す
crates/tool-bindings/src/areka-input.txt   # 指示書: 同上
crates/areka-kanade/src/
├── msg.rs                     # HoverEdge::Rest
└── schedule/
    ├── mouse_events.rs        # Rest → "OnMouseHover"
    ├── mouse_events_tests.rs  # OnMouseHover の Reference のテスト
    ├── events.rs              # ALLOWED_EVENT_IDS に OnMouseHover・冒頭の表の行に名前を足す
    └── events_tests.rs        # 許可表のテストの列に OnMouseHover を足す
doc/COMPAT_ARCHITECTURE.md                 # §8 の表の末尾に 1 行
doc/ukadoc-coverage/ledger/shiori.toml     # OnMouseHover の項目を implemented に
```

### Modified Files

- `crates/areka-input/src/hover_region.rs` — 止まりの時計の型と純関数 `plan_rest` を足す。`plan_hover` は、新しい控えを作るときと当たり判定の名前が替わったときに `rest` を既定へ戻し、それ以外は前の `rest` を写す。
- `crates/areka-input/src/char_watch.rs` — `Over` に「この刻みに押しが届いた」旗 `pressed` を足す。`watch_seat` の、出入りと seriko の名前の後・ホイールの吐き出しの前に、上に居る窓ごとの止まりの回を足す。期限はホイールの期限と同じ `earliest` に混ぜ、1 つの `wake_after` で預ける。OS の時間を読む `os_hover_ms` と、送る回にカーソルの形を押す `push_hover_cursor`（テストの差し込みつき）を置く。`char_watch_rest_tests.rs` を `#[cfg(test)]` の兄弟として登録する。
- `crates/areka-input/src/lib.rs` — `MouseWiring` に `hover_ms: fn() -> u64`（`new` は `char_watch::os_hover_ms`、`with_clock` は 400 を返す関数）と `buttons_held: fn() -> bool`（`new` は `char_watch::os_buttons_held`、`with_clock` は偽を返す関数）を足す。門の判定 `is_closed()` を足す。`set_muted` は真から偽へ替わったときに `TickWaker::new().wake_after(Duration::ZERO)` で刻みを起こす。`on_char_pointer_moved` に用意済みの直しの早い戻りを入れる。
- `crates/areka-input/src/hold.rs` — `HoldGuard::drop` で門を開いた後、`TickWaker::new().wake_after(Duration::ZERO)` で刻みを起こす（メニューを閉じた後、カーソルが動かなくても数え直しが始まる）。`hold_tests.rs` に 1 本足す。
- `crates/areka-input/src/cursor_answer.rs` — `answer_char_cursor` で `ask.trigger` が `CursorTrigger::Hover` のとき、`plan_cursor` へ渡す前の控えの当たり（`spot`）を今の面で引き直したものに替える（止まったまま面が替わっても、送る回の形が `mousehover*` になる）。`cursor_answer_tests.rs` に 1 本足す。
- `crates/areka-input/src/throttle.rs` — 用意済みの直しの `seen_at` と、`plan_mouse_move` の `moved` をそれで書く。
- `crates/areka-input/src/char_pointer_tests.rs` — 用意済みの直しのテスト 2 本。
- `crates/areka-input/src/hover_region_tests.rs` — `HoverState` の組み立てに `rest` を足し、`plan_rest` のテストを足す。
- `crates/areka-input/src/char_watch_rest_tests.rs`（新規）— 見張りの止まりのテスト。`char_watch_tests.rs` と同じ偽の窓と注入の時計を使い、同じ錠で順に回す。
- `crates/areka-input/src/char_watch_tests.rs`・`char_watch_anim_tests.rs` — 今の期待が止まりの送りや起こしと食い違ったときだけ直す（9.4 節の見込みでは直しは無い）。
- `crates/tool-bindings/src/areka-input.txt`・`crates/areka-input/src/bindings.rs` — `SPI_GETMOUSEHOVERTIME`・`GetAsyncKeyState`・`VK_LBUTTON`・`VK_RBUTTON`・`VK_MBUTTON`・`VK_XBUTTON1`・`VK_XBUTTON2` を足し、`cargo run -p tool-bindings -- areka-input` で作り直す。
- `crates/areka-kanade/src/msg.rs` — `HoverEdge` に `Rest` を足し、`HoverEdge` と `MouseEventKind::Hover` の doc に `OnMouseHover` を足す。
- `crates/areka-kanade/src/schedule/mouse_events.rs` — `Hover(edge)` の腕の名前の表に `HoverEdge::Rest => "OnMouseHover"` を足す。
- `crates/areka-kanade/src/schedule/mouse_events_tests.rs` — `OnMouseHover` の Reference のテストを足す。
- `crates/areka-kanade/src/schedule/events.rs` — `ALLOWED_EVENT_IDS` に ukadoc の行と `"OnMouseHover"` の 2 行を足す。冒頭の表は出入りの行の名前の列に `OnMouseHover` を足す（行は増やさない）。
- `crates/areka-kanade/src/schedule/events_tests.rs` — 許可表に出入りの語を並べるテストがあれば `OnMouseHover` を足す。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の表の末尾に 1 行（下の「§8 に書く行」）。
- `doc/ukadoc-coverage/ledger/shiori.toml` — `ukadoc:list_shiori_event:OnMouseHover:1` を `status = "implemented"`・`owner = "mouse-hover-event"` に改め、note を実物（送る場面・送らない場面・定義点）に書き直す。

## System Flows

### 滞在ごとの止まりの時計

```mermaid
stateDiagram-v2
    [*] --> Settled
    Settled --> Counting: moved in region
    Counting --> Counting: moved
    Counting --> Settled: due and send or no region now
    Counting --> Paused: gate closed or hidden
    Paused --> Counting: gate open again
    Settled --> Spent: button held in region
    Counting --> Spent: button held in region
    Counting --> Spent: sent
    Spent --> [*]: leave region or window
```

- `Spent` は `RestClock.spent = true` の状態で、滞在が替わる（当たり判定の名前が動きで替わる・窓を出る）まで残る。図では読みやすさのために状態として描いた。
- 規則の順（`plan_rest`）: 当たり判定に居ない → 数えない。使い切った → 数えない。押している → 使い切る。門が閉じている → 止めて覚えない。動いた・止めから戻った → 今から数え直す。期限が来た → 送る回にする。

### 止まってから送るまで

```mermaid
sequenceDiagram
    participant OS as Win32
    participant W as char_watch
    participant R as plan_rest
    participant TW as TickWaker
    participant K as kanade
    participant C as push_cursor
    OS->>W: WM_MOUSEMOVE into region at tick t0
    W->>R: moved now t0
    R-->>W: Wait due t0 plus hover
    W->>TW: wake_after hover
    TW->>W: first tick after due
    W->>R: not moved now t1
    R-->>W: Due
    W->>W: resolve region at current surface
    W->>K: MouseInput Hover Rest
    W->>C: push_cursor Hover
    K->>K: GET OnMouseHover
```

- 期限は「動いたのを見た刻みの `now_ms`」＋止まったと見なす時間で、刻みに丸めない。送るのは期限の後の最初の刻み（要件 2.2）。`PointerState` はメッセージの時刻を持たないので、数え始めは動きを見た刻みの時刻とする（ホイールの溜めと同じ）。
- 送る時点に当たり判定を 1 回だけ解き直す（要件 4.2）。解いた名前が無ければ送らない（要件 4.3）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 止まったら滞在で 1 回送る | RestClock・WatchRest | `plan_rest`・`send_mouse` | 時計・送るまで |
| 1.2 | Reference の並び | WatchRest・kanade 組み立て | `MouseInput`・`mouse_get` | 送るまで |
| 1.3 | 2 回目を送らない | RestClock | `RestClock.spent` | 時計 |
| 1.4 | 出て入り直せばもう 1 回 | HoverPlan の時計の戻し | `plan_hover` | 時計 |
| 1.5 | 動き続ける間は送らない | RestClock | `plan_rest`（moved で数え直す） | 時計 |
| 1.6 | 当たり判定の無い所では送らない | RestClock・WatchRest | `plan_rest`（in_region）・送る時点の解き直し | 時計 |
| 1.7 | 期限の前に出たら送らない | 既存の控えの削除・RestClock | `plan_hover`（窓を出ると控えが消える） | 時計 |
| 1.8 | どの窓でも同じ | WatchRest | 窓ごとの `HoverState` | 送るまで |
| 2.1 | OS の設定の時間 | HoverTimeSource | `os_hover_ms`・`MouseWiring.hover_ms` | 送るまで |
| 2.2 | 丸めない期限・入力が無くても送る | RestClock・WatchRest | `RestPhase::Counting { due_ms }`・`wake_after` | 送るまで |
| 2.3 | 送る回に形も止まった状態 | WatchRest | `push_hover_cursor` → `push_cursor(.., Hover)` | 送るまで |
| 2.4 | 動いたら数え直す | RestClock | `plan_rest`（moved） | 時計 |
| 2.5 | 入った動きから数える | RestClock・HoverPlan | `plan_hover` が `rest` を戻した後の `plan_rest`（moved） | 時計 |
| 3.1 | 押している間は送らない | RestClock・WatchRest | `RestSighting.held` | 時計 |
| 3.2 | 押したら出るまで送らない | RestClock | `RestClock.spent` | 時計 |
| 3.3 | 送れない場面で止めて覚えない | RestClock・WatchRest | `RestSighting.closed`・`MouseWiring::is_closed`・`WindowHidden` | 時計 |
| 3.4 | 場面が終わった刻みから数え直す | RestClock | `RestPhase::Paused` → `Counting` | 時計 |
| 3.5 | トークの最中も送る | kanade 組み立て | 出入りと同じ道（`on_mouse_extended`） | 送るまで |
| 4.1 | 面が替わっても数え直さない | RestClock | 面の知らせを `plan_rest` に渡さない | 時計 |
| 4.2 | 送る時点の面で名前を決める | WatchRest | 送る時点の `resolve_hit_owned` | 送るまで |
| 4.3 | 送る時点に当たり判定が無ければ送らない | WatchRest | 解いた `region` が `None` なら送らない | 送るまで |
| 4.4 | 面で名前が替わっても入り直しでない | HoverPlan・RestClock | `HoverState.region` は動いたときだけ替わる | 時計 |
| 5.1 | 返事を出入りと同じに再生 | kanade 組み立て | `on_mouse_extended` の `Hover` の腕 | 送るまで |
| 5.2 | 送った記録の行 | kanade 組み立て | `debug_sent`（`mouse_event_sent`） | 送るまで |
| 5.3 | 送ってよいイベント | kanade 許可表 | `ALLOWED_EVENT_IDS` | — |
| 6.1 | 止まったカーソルを解き直さない | MoveSkip | `MouseMoveThrottle::seen_at`・`on_char_pointer_moved` | — |
| 6.2 | `OnMouseMove` の送り方を変えない | MoveSkip | `plan_mouse_move` の規則は不変 | — |
| 6.3 | 動いた位置は解いて間引きへ | MoveSkip | `resolve_hit_owned` → `plan_and_send_move` | — |
| 7.1 | 決め 1〜7 のとおり | RestClock・WatchRest | 上の各行 | 時計 |
| 7.2 | §8 に書く | 文書 | `doc/COMPAT_ARCHITECTURE.md` §8 | — |
| 7.3 | 網羅台帳 | 文書 | `shiori.toml` の項目 | — |
| 7.4 | 決定論のテスト | テスト | `char_watch_rest_tests.rs`・`hover_region_tests.rs`・kanade のテスト | — |
| 7.5 | 解き直しと送る列のテスト | テスト | `char_pointer_tests.rs` の 2 本 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| RestClock（`hover_region.rs`） | 入力・純関数 | 滞在ごとの止まりの時計を進める | 1.1, 1.3, 1.5, 1.6, 2.2, 2.4, 2.5, 3.1〜3.4, 4.1, 7.1 | なし | Service, State |
| HoverPlan の時計の戻し（`hover_region.rs`） | 入力・純関数 | 滞在が替わったら時計を戻す | 1.4, 1.7, 2.5, 4.4 | RestClock (P0) | State |
| WatchRest（`char_watch.rs`） | 入力・系 | 期限を確かめ、送り、形を押し、起こしを預ける | 1.1, 1.2, 1.6, 1.8, 2.2, 2.3, 3.1, 3.3, 4.2, 4.3 | RestClock (P0)・`send_mouse` (P0)・`push_cursor` (P1)・`TickWaker` (P0) | Service |
| HoverTimeSource（`char_watch.rs`・`lib.rs`） | 入力・Win32 | OS の止まったと見なす時間を読む | 2.1 | `SystemParametersInfoW` (P0) | Service |
| MoveSkip（`lib.rs`・`throttle.rs`） | 入力・ハンドラ | 止まったカーソルの解き直しを省く | 6.1〜6.3, 7.5 | `MouseMoveThrottle` (P0) | Service |
| kanade 組み立て（`msg.rs`・`mouse_events.rs`・`events.rs`） | kanade | `HoverEdge::Rest` を `OnMouseHover` の GET にする | 1.2, 3.5, 5.1〜5.3 | `mouse_get` (P0) | Event |

### 入力の層（`areka-input`）

#### RestClock

| Field | Detail |
|-------|--------|
| Intent | 当たり判定の滞在ごとに、止まりの期限と「1 回を使い切ったか」を持ち、1 刻みぶん進める |
| Requirements | 1.1, 1.3, 1.5, 1.6, 2.2, 2.4, 2.5, 3.1, 3.2, 3.3, 3.4, 4.1, 7.1 |

**Responsibilities & Constraints**
- 窓 1 つの `HoverState` の欄 `rest` として持つ。窓を出ると控えごと消える（要件 1.7）。
- 面が替わった・隠れたの知らせ（`WindowNews`）は受けない。面が替わっても数え直さない（要件 4.1）。隠れたことは `closed` として受ける。
- 時刻は `MouseWiring.now_ms` の物差し（ms）で持つ。期限は `now_ms + hover_ms` で、刻みに丸めない。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
/// 滞在 1 つの止まりの時計。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct RestClock {
    /// この滞在の 1 回を使い切ったか（送った・ボタンを押した）。
    pub spent: bool,
    pub phase: RestPhase,
    /// この滞在で使う止まったと見なす時間（滞在で初めて数え始めるときに 1 回だけ読む）。
    pub hover_ms: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum RestPhase {
    /// 数えていない（次に動くまで待つ）。
    #[default]
    Settled,
    /// 送れない場面の間（場面が終わった刻みから数え直す）。
    Paused,
    /// 期限（`now_ms` の物差しの ms）。
    Counting { due_ms: u64 },
}

/// 1 刻みぶんの見え方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct RestSighting {
    pub now_ms: u64,
    /// この刻みに窓の client 物理 px が 1 でも変わった（控えが無かった刻みも含む）。
    pub moved: bool,
    /// この刻みに押しが届いた、または OS のボタンの今の状態でどれかが押されている。
    pub held: bool,
    /// 送りの門が閉じている（メニュー・muted）か、窓が隠れている。
    pub closed: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RestPlan {
    /// 何もしない。
    Idle,
    /// 期限まで待つ（呼び手が起こしを預ける）。
    Wait { due_ms: u64 },
    /// 期限が来た（呼び手が送る時点の当たり判定を解いて送る）。
    Due,
}

/// 前の時計と今の見え方から、次の時計とすることを返す。`hover_ms` は滞在で初めて数え始めるときだけ呼ぶ。
pub(super) fn plan_rest(
    prev: RestClock,
    in_region: bool,
    seen: RestSighting,
    hover_ms: impl FnOnce() -> u64,
) -> (RestClock, RestPlan);
```

- **規則（上から順に最初に当たったもの）**:
  1. `!in_region`（`HoverState.region` が `None`）→ `phase = Settled`・`Idle`（要件 1.6）。
  2. `prev.spent` → `phase = Settled`・`Idle`（要件 1.3・3.2）。
  3. `seen.held` → `spent = true`・`phase = Settled`・`Idle`（要件 3.1・3.2）。
  4. `seen.closed` → `phase = Paused`・`Idle`（要件 3.3: 期限を覚えない）。
  5. `seen.moved` か `prev.phase == Paused` → `phase = Counting { due_ms: now_ms + h }`・`Wait`（要件 2.4・2.5・3.4）。`h` は `prev.hover_ms`、無ければ `hover_ms()` を呼んで控える。
  6. `Counting { due_ms }` で `now_ms >= due_ms` → `phase = Settled`・`Due`（要件 1.1・2.2）。
  7. `Counting { due_ms }` → `Wait { due_ms }`。
  8. `Settled` → `Idle`。
- **事前条件**: `seen.now_ms` は前の刻みの値より小さくない（`now_ms` は単調）。
- **事後条件**: `Due` を返した後の `phase` は `Settled`。`spent` を真にするのは規則 3 と、`Due` の後に呼び手が送ったときだけ。
- **不変条件**: `spent` が真の間、`phase` は `Settled`。`Paused` から数え直す期限は、門が開いた刻みの `now_ms` から数える。

##### State Management

- `HoverState` に `pub rest: RestClock` を足す。`plan_hover` が次の控えを作るとき、前の控えが無い・当たり判定の名前が前と違うなら `RestClock::default()`、同じなら前の `rest` を写す（下の HoverPlan）。
- 控えは UI スレッドの `MouseWiring`（NonSend）の中で、見張りの系だけが書く。

**Implementation Notes**
- Validation: `hover_region_tests.rs` に規則 1〜8 を 1 本ずつと、境目（`due_ms - 1` で `Wait`・`due_ms` で `Due`）を置く。
- Risks: 規則の順を入れ替えると、押した後に門が開いた刻みで数え直してしまう（規則 3 と 4・5 の順）。テストで順を固定する。

#### HoverPlan の時計の戻し

| Field | Detail |
|-------|--------|
| Intent | 当たり判定の滞在が替わったら止まりの時計を戻す |
| Requirements | 1.4, 1.7, 2.5, 4.4 |

**Responsibilities & Constraints**
- `plan_hover` の `HoverSighting::Over` の枝で、次の控えの `rest` を「前の控えが在り、名前が同じなら前の `rest`、それ以外は既定」にする。送る出入り（`HoverSend` の列）は変えない。
- `HoverState.region` は動いたときだけ替わる（面が替わっても替えない）ので、面で名前が替わっても滞在は替わらない（要件 4.4）。
- 当たり判定 A から無しを通って A へ戻ると、名前が 2 回替わるので時計は既定へ戻る（要件 1.4）。窓を出て入り直したときは控えが新しく作られる。

**Contracts**: State [x]

**Implementation Notes**
- Validation: `hover_region_tests.rs` に「同じ名前の中の移動で `rest` を写す」「名前が替わると既定へ戻す」「初めての控えは既定」を足す。

#### WatchRest

| Field | Detail |
|-------|--------|
| Intent | 見張りの毎刻みで、上に居る窓ごとに時計を進め、期限が来たら送る時点の当たり判定で `OnMouseHover` を送り、形を押し、次の期限で起こしを預ける |
| Requirements | 1.1, 1.2, 1.6, 1.8, 2.2, 2.3, 3.1, 3.3, 4.2, 4.3 |

**Responsibilities & Constraints**
- 走る所: `watch_seat` の中で、出入り（`plan_hover`）と seriko の名前を決めた後、ホイールの溜めを吐き出す前。表に残った控えのうち、この刻みにカーソルが上に居る窓（`overs`）だけを見る。
- 窓ごとの見え方:
  - `moved`: 同じ刻みの出入りの比べ（`moved_windows`）と同じ値。
  - `held`: `Over.pressed`（`PointerState` の `left_down`〜`xbutton2_down` のどれか）か、`(wiring.buttons_held)()`（OS のボタンの今の状態）。areka の押下の控え（`MouseWiring.presses`）は読まない（押したまま Alt+Tab などで左の控えが残る道があり、残るとその窓で送らなくなるため）。
  - `closed`: `MouseWiring::is_closed()`（`hold::is_held() || muted`）か、窓に `WindowHidden` が在る。
- `Due` のとき:
  1. 窓が透けた所（`Over.transparent`）なら送らない。
  2. `resolve_hit_owned(world, window, scope, client.0, client.1)` を 1 回だけ呼び、今の面の当たり判定を解く（要件 4.2）。
  3. `region` が `None` なら送らず、`debug!(event = "mouse_hover_not_sent", reason = "no_region", scope)` を残す（要件 4.3）。
  4. `region` が在れば `MouseInput { scope, x, y: hit.surface_point, region, kind: MouseEventKind::Hover(HoverEdge::Rest) }` を `send_mouse(input, "hover_rest")` で送り、`rest.spent = true` にする（要件 1.1・1.2・1.3）。送れたら `push_hover_cursor(world, window)` を呼ぶ（要件 2.3）。
- `Wait { due_ms }` は、ホイールの期限と同じ `earliest` に混ぜ、`watch_seat` の終わりに 1 回だけ `TickWaker::new().wake_after(Duration::from_millis(earliest - now_ms))` で預ける（要件 2.2）。`Wait` は `now_ms < due_ms` のときだけ返るので、差は常に正。
- 門が閉じている間の止めは `plan_rest` が持つ（覚えない）。送りそのものは `send_mouse` の 1 か所の門を今までどおり通る。

**Dependencies**
- Inbound: `char_watch_with`（毎刻みの系）— 呼び手 (P0)
- Outbound: `MouseWiring::send_mouse` — 送り (P0)、`resolve_hit_owned` — 送る時点の当たり判定 (P0)、`TickWaker::wake_after` — 期限の起こし (P0)、`wintf::ecs::cursor::answer::push_cursor` — 形の押し (P1)
- External: なし

**Contracts**: Service [x]

##### Service Interface

```rust
/// 送る回にカーソルの形へ「止まった」を押す（テストでは差し込みで受ける）。
fn push_hover_cursor(world: &World, window: Entity);
```

- `push_cursor(world, window, CursorTrigger::Hover)` を呼ぶ。`CursorQuery` が無い・カーソルの下の窓が違う・答えが `Show` でないときは何もしない（wintf の決まり）。形は `plan_cursor` の `Hover` の規則（押していない・当たり判定の上なら `Resting(Hover)`）で決まる。
- `#[cfg(test)]` の差し込み（`char_watch_anim_tests` の `tap_send` と同じ形）で、テストは呼ばれた窓を数える。

**Implementation Notes**
- Integration: `Over` の組み立て（`collect_overs`）で `PointerState` の押しの旗を読む。見張りは配りの前に走るので、押した刻みの旗はまだ下りていない。
- Validation: `char_watch_rest_tests.rs`（Testing Strategy）。
- Risks: 面が替わった後はカーソルの形の控えの当たりが古い。`cursor_answer.rs` が `Hover` のときに引き直すので、送る回の形は今の面で決まる（設計の討議の決め 5）。

#### HoverTimeSource

| Field | Detail |
|-------|--------|
| Intent | 利用者の OS の「マウスを止めたと見なす時間」を ms で読み、テストでは固定の値に差し替える |
| Requirements | 2.1 |

**Responsibilities & Constraints**
- `MouseWiring` に `hover_ms: fn() -> u64` を足す。`MouseWiring::new` は `char_watch::os_hover_ms`、テストの構築子 `with_clock` は 400 を返す関数を入れる。テストは crate の中から欄を書き換えて別の値を使える。
- `os_hover_ms` は `SystemParametersInfoW(SPI_GETMOUSEHOVERTIME, 0, &mut u32, 0)` を呼ぶ（`os_wheel_lines` と同じ形・`// SAFETY:` つき）。読めなければ 400 を返し、`warn!(event = "mouse_hover_time_unreadable", ..)` をプロセスで 1 回だけ残す。
- 読むのは滞在で初めて数え始めるとき（`plan_rest` の規則 5）の 1 回だけで、`RestClock.hover_ms` に控える。滞在の中で動くたびには読まない。設定が変われば次の滞在から使う。

**Contracts**: Service [x]

##### Service Interface

```rust
/// OS のマウスを止めたと見なす時間（ms）。読めなければ 400。
pub(crate) fn os_hover_ms() -> u64;

/// OS のボタンの今の状態で、左・右・中・拡張のどれかが押されているか（`GetAsyncKeyState` の上位ビット）。
pub(crate) fn os_buttons_held() -> bool;

impl MouseWiring {
    /// 送りの門が閉じているか（メニュー・muted）。`send_mouse` の門と同じ条件。
    pub(crate) fn is_closed(&self) -> bool;
}
```

**Implementation Notes**
- Integration: 指示書 `crates/tool-bindings/src/areka-input.txt` の `--filter` に `SPI_GETMOUSEHOVERTIME` を足し、`cargo run -p tool-bindings -- areka-input` で `bindings.rs` を作り直す。`cargo run -p tool-bindings -- --check` と `cargo check -p areka-input --lib --tests` の使っていない名前の警告 0 を確かめる。
- Risks: `is_closed` と `send_mouse` の門の条件がずれると、門で捨てた回を時計が「送った」と数える。`is_closed` は `hold::is_held() || self.muted` と書き、`send_mouse` は理由ごとの記録を残すため今の形のままにする。メニューの門と `muted` のそれぞれで「期限を過ぎても送らず、門が開いた刻みから数え直す」テスト（`char_watch_rest_tests.rs`）が、2 つの条件が揃っていることを確かめる。

#### MoveSkip（用意済みの直し）

| Field | Detail |
|-------|--------|
| Intent | 止まったカーソルに毎刻み配られる `OnPointerMoved` で、当たり判定を解く前に返す |
| Requirements | 6.1, 6.2, 6.3, 7.5 |

**Responsibilities & Constraints**
- `deferred-hit-test.patch` をそのまま当てる。`MouseMoveThrottle::seen_at(pos)` は前に見た位置が同じかを返し、`plan_mouse_move` の `moved` も同じ関数で書く。`on_char_pointer_moved` は、その scope の間引きが同じ位置を見ていれば解かずに `false` を返す。
- 返り値・間引きの状態・送る `OnMouseMove` は直しの前と同じ（要件 6.2）。動いた位置は今までどおり解いて間引きへ渡す（要件 6.3）。
- 見張りの止まりの回の解き直し（送る時点の 1 回）はこの道の外で、要件 6.1 の対象に含めない。

**Contracts**: Service [x]

**Implementation Notes**
- Validation: パッチのテスト 2 本（`a_resting_cursor_is_resolved_once`・`skipping_a_resting_cursor_sends_what_the_throttle_alone_would`）。早い戻りを外すと 2 本とも赤になることを確かめる。
- Risks: パッチの基にしたコミット（`911963323`）の後に `lib.rs` が変わっていれば当たらない。今の main には当たる（`research.md` 1.6 節）。

### kanade（`areka-kanade`）

#### kanade 組み立て

| Field | Detail |
|-------|--------|
| Intent | 入力の層の `Hover(HoverEdge::Rest)` を `OnMouseHover` の GET にする |
| Requirements | 1.2, 3.5, 5.1, 5.2, 5.3 |

**Responsibilities & Constraints**
- `HoverEdge` に `Rest` を足す（doc: 止まった＝`OnMouseHover`）。`MouseEventKind::Hover` の doc の名前の列にも足す。
- `on_mouse_extended` の `Hover(edge)` の腕で `HoverEdge::Rest => "OnMouseHover"`。Reference は出入りと同じ `events::mouse_get(id, x, y, "0", scope, region, "0", ..)`（Ref2＝0・Ref5＝0・Ref6＝`mouse`）。記録は同じ `debug_sent`（`mouse_event_sent`・イベント名・スコープ・当たり判定の名前）。
- `ALLOWED_EVENT_IDS` に ukadoc の行（`// ukadoc: https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html#OnMouseHover:1`）と `"OnMouseHover"` を足す。`events.rs` は 996 行になる。
- 閉じの握手と切り替えの保留の間の捨て方、返事の台本の再生（今の台詞を置き換える）、`Status` の欄は出入りと同じ道を通るので変えない（要件 3.3・3.5・5.1）。

**Contracts**: Event [x]

##### Event Contract

- Published: SHIORI `GET SHIORI/3.0`・`ID: OnMouseHover`・Reference0＝x・Reference1＝y（縮約後サーフェス px）・Reference2＝`0`・Reference3＝スコープ・Reference4＝当たり判定の名前・Reference5＝`0`・Reference6＝`mouse`。
- Subscribed: `KanadeMsg::Mouse(MouseInput { kind: MouseEventKind::Hover(HoverEdge::Rest), .. })`。
- 順と届き方: 1 つの窓の滞在につき多くて 1 回。同じ刻みの出入りより後に送る（出入りを先に決める `watch_seat` の順）。kanade の保留の間は捨てる（ほかのマウスのイベントと同じ）。

**Implementation Notes**
- Validation: `mouse_events_tests.rs` に `OnMouseHover` の Reference の並びのテスト、`events_tests.rs` の許可表のテストに名前を足す。
- Risks: なし（`HoverEdge` を網羅して読む所は `mouse_events.rs` だけ）。

## Data Models

### Domain Model

- **滞在**: 1 つの窓で、`OnMouseEnter` から `OnMouseLeave` まで（`HoverState.region` が同じ名前の `Some` である間）。止まりの時計は滞在ごとに 1 つ。
- **不変条件**:
  - 1 つの滞在で送る `OnMouseHover` は多くて 1 回（`spent`）。
  - 滞在の中で押しが届くか、OS のボタンの状態で押されていれば、その滞在の 1 回は使い切る（押したまま当たり判定へ入ったときも同じ）。
  - 送れない場面の間は期限を持たない（`Paused`）。
  - 期限を持つのは、当たり判定に居て、使い切っておらず、門が開いている間だけ。

### Logical Data Model

- `HoverState`（窓ごと・鍵＝キャラクターの窓の entity）に `rest: RestClock` を足す。ほかの欄（`scope`・`client`・`surface`・`region`・`anim_region`・`screen`）は変えない。
- `MouseWiring` に `hover_ms: fn() -> u64` と `buttons_held: fn() -> bool` を足す。ほかの欄は変えない。
- `HoverEdge` に `Rest` を足す。`MouseEventKind` の腕は増やさない。

### §8 に書く行

`doc/COMPAT_ARCHITECTURE.md` §8 の表の末尾に、次の中身の行を 1 つ足す（列は既存の行と同じ: 正典が黙る点・areka の決め・根拠・spec）。

- **正典が黙る点**: `OnMouseHover` の時間・回数・当たり判定の外・ボタンとドラッグ・トークの最中・送れない場面の後・面が替わったとき。
- **areka の決め**: 決め 1〜7（名前の付いた当たり判定の上だけ・滞在ごとに多くて 1 回・入った動きからも数える・OS の設定の時間・押したらその滞在は送らない・送れない場面では覚えず終わった刻みから数え直す・面が替わっても数え直さず送る時点の面で名前を決める）。送る回にカーソルの形も `mousehover*` の状態にする。
- **根拠**: SSP 2.9.x の測り（2026-12-19・`research.md` 7 節）。**SSP と違う点**: SSP は当たり判定へ入った後に判定の中でもう 1 度動くまで数えない。areka は入った動きから数える。実際のマウスが 1 回の動きで判定へ入って止まることはまず無く、SSP の振る舞いは `SendInput` の跳びで目立った癖と読めるため、決まりを 1 つ減らす方を採る。定義点＝`crates/areka-input/src/hover_region.rs`（`plan_rest`）・`crates/areka-input/src/char_watch.rs`。
- **spec**: mouse-hover-event（要件 1〜4・7.2）。

## Error Handling

### Error Strategy

- OS の時間が読めない: 400 ミリ秒で続け、`warn!` をプロセスで 1 回だけ残す（`os_hover_ms`）。
- 送りの失敗（kanade が止まった後の `Sender` の失敗）: `send_mouse` が今までどおり `warn!` を残す。時計はその滞在を使い切ったとする（止まった kanade へ送り直さない）。
- 送る時点に当たり判定が無い: 送らず `debug!(event = "mouse_hover_not_sent", reason = "no_region")` を残す。その止まりは終わり、次に動くまで数えない。
- kanade の保留（閉じの握手・切り替え）の間: kanade が trace で捨てる（今の決まり）。入力の層はその滞在を使い切ったとする。保留の後はゴーストが替わるか終わり、結線ごと作り直されるので、数え直しは新しい控えで始まる。

### Monitoring

- 送った記録は kanade の `mouse_event_sent`（イベント名 `OnMouseHover`・スコープ・当たり判定の名前）。`RUST_LOG=areka_kanade=debug` で読める。
- 送らなかった記録は入力の層の `mouse_hover_not_sent`（`reason = "no_region"` か `"transparent"`）。メニュー・ミュート・窓が隠れている間は時計を止めるだけで、送りの 1 か所まで行かないのでログは出ない。

## Testing Strategy

### Unit Tests（`hover_region_tests.rs`）

- `plan_rest` の規則 1〜8 を 1 本ずつ: 当たり判定に居ない・使い切った・押した（`spent` が立つ）・門が閉じた（`Paused`・期限を捨てる）・動いた（`due = now + hover`）・`Paused` から戻った（門が開いた刻みから数える）・期限ちょうど（`Due`）・期限の 1 ミリ秒前（`Wait`）。
- 規則の順: 押した後に門が閉じて開いても数え直さない（3 が 4・5 より先）。
- `plan_hover` の時計の戻し: 同じ名前の中の移動で写す・名前が替わると既定・A → 無し → A で既定・初めての控えは既定。

### Integration Tests（`char_watch_rest_tests.rs`・見張りを注入の時計と偽の窓で回す）

- 要件 7.4 の列: 期限ちょうどに 1 回・1 ミリ秒前は 0 回・止まり続けても 2 回目なし・同じ当たり判定の中で動いて止まっても 2 回目なし・出て入り直すともう 1 回・入った動きのまま止まっても送る・動き続ける間は送らない・Reference3／Reference4／座標（縮約後の値）・当たり判定の無い所では送らない。
- ボタン: 押した刻み（`PointerState.left_down`）で使い切り、放した後も同じ当たり判定では送らない・出て入り直せば送る。`buttons_held` の差し込みで押した扱いの間に当たり判定へ入っても送らない。areka の押下の控えが残っていても、ボタンが放されていれば送る。
- 送れない場面: `hold::engage()` の間は期限を過ぎても送らず、取っ手を落とした後の最初の刻みから 400 ミリ秒で送る。`set_muted(true)` と `WindowHidden` も同じ。取っ手を落としたとき・`set_muted(false)` のときに刻みの起こしが預けられる（`tick_waker::testing` の錠の中で読む）。
- カーソルの形の答え（`cursor_answer_tests.rs`）: 止まったまま面が替わり、`Hover` を聞かれたら今の面の当たりで `mousehover*` の形を選ぶ。
- 面が替わったとき（`SWAPPED`）: 数え直さない・送る名前は替わった後の名前・替わった後に当たり判定が無ければ送らない・名前が替わっても 2 回目は送らない。
- 起こし: 動いた刻みに `due - now` の起こしが預けられる（`tick_waker::testing` の錠の中で読む）。
- 形の押し: 送った回にだけ `push_hover_cursor` の差し込みが呼ばれる（要件 2.3）。
- 本体・相方の 2 窓で、それぞれのスコープで 1 回ずつ送る（要件 1.8）。

### kanade Tests（`mouse_events_tests.rs`・`events_tests.rs`）

- `Hover(HoverEdge::Rest)` が `OnMouseHover` の GET になり、Reference0〜6 が正典の並び（Ref2＝0・Ref5＝0・Ref6＝`mouse`）であること。
- `is_allowed_event_id("OnMouseHover")` が真で、「送ろうとして断られた」記録が出ないこと（要件 5.3）。

### `OnMouseMove` の道（`char_pointer_tests.rs`）

- パッチのテスト 2 本（要件 7.5）。早い戻りを外して 2 本とも赤になることを確かめる。

### 退行の確かめ

- `cargo test -p areka-input`・`-p areka-kanade` と、入力の結線を使う `areka`・`areka-session` のテスト。今の期待が止まりの送りや起こしと食い違ったテストは、新しい送りが要件どおりかを確かめてから期待を直す。
- `cargo run -p tool-bindings -- --check`・束縛の公開の口の見張り（`tools/bindings-api-guard.ps1 -Package areka-input`）。

### 実機の短い確かめ（10 分ほど・1 回）

- メニューを閉じた後と、隠れた窓がまた見えた後に、カーソルを動かさずに居て `OnMouseHover` が 1 回届くこと（Research Needed 3・4）。メニューは門の起こしで届く。隠れた窓がまた見えた後に刻みが回らず届かなければ、窓を見せる所でも同じ形で刻みを起こす。

## Performance & Scalability

- 見張りの増えは、上に居る窓ごとに刻み 1 回の純関数の呼び出しだけ。当たり判定の解き直しは止まり 1 回につき 1 回。
- 止まっている間は期限の 1 回だけ刻みを起こし、それまで刻みを回さない（毎刻みの確かめで刻みを起こさない）。
- 用意済みの直しで、止まったカーソルの `OnMouseMove` の道の当たり判定の解き直し（`idle-cpu-load` の周 3 で毎秒約 120 回）が 0 になる。CPU の比べはしない（決め 8）。

## 設計の討議の決め（2026-12-19）

1. **時計の持ち方**: 案 A'（`OnMouseHover` は見張りの時計で決め、送る回にカーソルの形へ `Hover` を押す。OS の `TME_HOVER` は残す）。完了済みのカーソルの形の決め（§8）と wintf を変えずに、要件 2.3 を満たす。
2. **「動いた」の定義**: 窓の client 物理 px が 1 でも変われば動いた（今の見張りと同じ）。カーソルの形の側も移動のたびに `TME_HOVER` を掛け直すので、実際の振る舞いは揃う。
3. **門が開いた後の刻み**: 門が開く所（`HoldGuard::drop`・`set_muted(false)`）で刻みを 1 回起こす（知らせで起こす）。`hold.rs` は C44 の触ってよいファイルの外だが、同じウェーブのほかの 5 本は触らない。隠れた窓がまた見えた後は実機の短い確かめで見る。
4. **押しているかの読み方**: OS のボタンの今の状態（`GetAsyncKeyState`）と、この刻みの押した旗。areka の押下の控えは読まない。
5. **止まったまま面が替わったときの形**: `answer_char_cursor` が `Hover` を聞かれたら今の面で当たりを引き直す（要件 2.3 を面が替わった場合にも保つ）。
6. **細かい仮定**: ⑴ 押したまま当たり判定へ入ったら、その滞在は使い切る。⑵ kanade の保留中に期限が来た回は、kanade が捨て、入力の層は使い切ったとする（保留の後は結線ごと作り直される）。⑶ 送る時点に当たり判定が無ければ、その止まりは終わり、次に動くまで数えない。⑷ `OnMouseHover` は応答の履歴（`wait_user_response`）に載せない。

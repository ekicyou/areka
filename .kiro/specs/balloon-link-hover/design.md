# Design Document: balloon-link-hover

行番号は、このブランチのソースを読んで確かめた値である。ビルドとテストは実行していない。調べた経過は `research.md` にある。

**検証した時点の `main`**: `d206c1c908dfbd6602cad4c191163de1fa5e5dcf`（`design-validation.md`）。`c2eb114ce` までの変更は突き合わせ済み（`tasks.md` の Implementation Notes）。

## Overview

**Purpose**: リンクの上でマウスを止めた利用者に、ゴーストの説明かリンクの行き先をツールチップで見せる。止まったことは `OnChoiceHover`・`OnAnchorHover` でゴーストへ届ける。

**Users**: 押す前に行き先を確かめたい利用者と、選択肢やアンカーに説明を添えたいゴーストの作者が使う。

**Impact**: マウスの見張り（`char_watch`）は、今はキャラクターの窓だけを見る。これに、普通のバルーンと箱のリンクの滞在を見る部分を足す。ツールチップの番（`TooltipTurn`）は、対象が当たり判定かリンクのどちらかになる。当たり判定のツールチップの動きと記録は変えない。

### Goals

- 普通のバルーンと箱のどちらでも、1 回の滞在に 1 回だけ機会を設ける。
- イベント、`balloon_tooltip` の問い合わせの順に送る。答えが無ければ行き先を出す。
- 着地済みの部品（止まりの時計、番、ツールチップの注文、行き先の決め方）をそのまま使う。

### Non-Goals

- `OnChoiceEnter`・`OnAnchorEnter`、ツールチップの色の 2 つのリソース。
- 行き先の読み方と、ツールチップの見た目の変更。
- リンクの強調と、左クリック・右クリックの働きの変更。

## Boundary Commitments

### This Spec Owns

- リンクの滞在の判定（どのリンクの上か・カーソルが動いたか・機会を使ったか）。置き場は `crates/areka-input/src/link_hover.rs`。
- `OnChoiceHover`・`OnAnchorHover` の送出と、許可表の 2 語。
- `balloon_tooltip` の問い合わせと許可表の 1 語、答えと行き先のどちらを出すかの決め。
- ツールチップの番の対象の型（`TurnTarget`）。
- 記録 `link_hover_opportunity`・`link_tooltip_*`。

### Out of Boundary

- 止まりの時計の規則（`plan_rest`）。呼ぶだけで、中身は変えない。
- ツールチップを描く側（`areka-reactor`）と、注文・報告の型（`areka-interface/src/tooltip.rs`）。
- 行き先の決め方（`link_targets`）と、左クリックの選択（`balloon.rs` の `dispatch_selection`・`settle_after_selection`）。
- 時間の区間の判定（`sakura-time-critical` の `time_critical::stage`）。
- MCP の `wait_user_response` の履歴。

### Allowed Dependencies

- `areka-input` から `areka-emo-text`（当たりの行・消した回数）、`areka-runtime`（`link_targets`・`RuntimeWiring`）、`areka-kanade`（`KanadeMsg`）、`areka-interface`（注文の線）、`wintf`（`PointerState`・`WindowPos`・`TickWaker`）への、今ある向きの依存だけを使う。クレートの依存は足さない。
- `areka-kanade` は `areka-input` を知らない。

### Revalidation Triggers

- `ChoiceHitRow` の欄か、当たりの順（`hit_choice_row`）が変わったとき。
- `\c` と台詞の始まりで進む回数（`TextLayerState::clears_at`）の進め方が変わったとき。
- `KanadeMsg::RaiseEvent` と `ReferencedResourceQuery` が同じ受け口で届いた順に処理されなくなったとき。
- `sakura-time-critical` が着地したとき（「時間の区間との結び付き」の節）。
- `range-choice-tag` が、範囲の選択肢を `SpanKind::Choice` 以外で渡すとき。

## Architecture

### Existing Architecture Analysis

| 今ある物 | 場所 | この spec での扱い |
|---|---|---|
| 毎 tick の見張り。`dispatch_pointer_events` の前に回る | `char_watch.rs:52`・`:92` | リンクの滞在の 2 つの呼び出しを足す |
| 止まりの時計 `plan_rest`。使い切り・門・押下・期限を決める純関数 | `hover_region.rs` | 変えずに使う |
| ツールチップの番。プロセスに 1 つ | `tooltip_turn.rs` の `TooltipTurns` | 対象を 2 種に広げる |
| 点の下のリンク | `balloon_pressed.rs` の `balloon_link_under`、`shell_box_handler.rs:244` の `box_link_under` | 候補の無いリンクも返す形に直して使う |
| 行き先 | `areka-runtime/src/link_text.rs` の `link_targets` | 変えずに使う |
| イベントの汎用の入口 | `areka-kanade/src/msg.rs` の `KanadeMsg::RaiseEvent`、`schedule/change.rs:88` | 変えずに使う |
| Reference つきのリソースの照会 | `actor_resources.rs:86` の `answer_referenced` | 変えずに使う |

`link_at` は、行き先も題も無いリンクを `None` にする（`link_press.rs:50`）。コピーには正しいが、イベントは候補の無いリンクでも送るので、絞り込みを右クリックの側へ移す。

### Architecture Pattern & Boundary Map

```mermaid
graph TD
  Pointer[PointerState] --> Watch[char_watch]
  Watch --> LinkHover[link_hover]
  Watch --> Rest[watch_rest]
  Rows[ChoiceHitRow] --> LinkHover
  LinkHover --> Clock[plan_rest]
  Rest --> Clock
  LinkHover -->|RaiseEvent| Kanade[kanade]
  LinkHover --> Turn[tooltip_turn]
  Rest --> Turn
  Turn -->|ReferencedResourceQuery| Kanade
  Turn --> Targets[link_targets]
  Turn -->|TooltipOrder| Reactor[areka-reactor]
```

- 選んだ形: 滞在は新しいファイルへ分け、番は 1 つを共有する。滞在を `HoverState` に混ぜると、キャラクターの出入りのイベントとリンクの出入りが同じ状態を書き合う。番を 2 つに分けると、同時に 1 つだけ出す決まり（4.6）を 2 か所で守ることになる。
- 新しい部品は `link_hover.rs` の 1 つだけ。
- ファイルは 1,000 行まで、テストは兄弟のファイルに置く。

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 入力 | `areka-input`（既存） | 滞在・送出・番 | 依存を足さない |
| 運行 | `areka-kanade`（既存） | 許可表の 3 語 | 状態機械は変えない |
| 文字 | `areka-emo-text`（既存） | 消した回数の読み口を `pub` にする | `state.rs` の `clears_at` |
| 表示 | `areka-reactor`（既存・windows-reactor） | ツールチップを描く | 変更なし |

## File Structure Plan

### New Files

| ファイル | 見込みの行数 | 役割 |
|---|---|---|
| `crates/areka-input/src/link_hover.rs` | 260 | リンクの滞在、動いたかの判定、イベントの送出 |
| `crates/areka-input/src/link_hover_tests.rs` | 940 | 滞在と送出のテスト（普通のバルーンと箱） |
| `crates/areka-input/src/tooltip_turn_link_tests.rs` | 450 | 番のリンク側のテスト（答え・行き先・消すきっかけ・記録） |
| `crates/areka-input/src/link_hover_region_tests.rs` | 300 | 箱のリンクと、下の当たり判定のテスト |
| `crates/areka-input/src/link_hover_crossing_tests.rs` | 590 | 対象をまたぐ動き、ツールチップの有る無しの比べ、表示層が隠したバルーンのテスト |
| `crates/areka/tests/reactor_real_run/link_hover.rs` | 540 | 実機の走り `gui_tooltip_link_hover_` |
| `crates/areka/tests/reactor_real_run/link_hover_tests.rs` | 100 | 実機の走りの支度のテスト（areka を起こさない） |

### Modified Files

| ファイル | 今の行数 | 見込み | 変更 |
|---|---|---|---|
| `crates/areka-input/src/char_watch.rs` | 670 | 700 | `link_hover` の宣言と 2 つの呼び出し。`Over` に `on_link`。`watch_rest` の門 |
| `crates/areka-input/src/tooltip_turn.rs` | 498 | 640 | `TurnTarget`、リンクの入口、文字の準備、リンクの記録 |
| `crates/areka-input/src/lib.rs` | 679 | 693 | 窓が隠れているかの `window_hidden` |
| `crates/areka-input/src/link_press.rs` | 140 | 150 | `LinkAt` が行の写しを持つ。候補の絞り込みを右クリックの判定へ移す |
| `crates/areka-input/src/balloon_pressed.rs` | 264 | 266 | `record_link` で候補の無いリンクを除く |
| `crates/areka-input/src/shell_box_handler.rs` | 473 | 475 | `press_with_point` で候補の無いリンクを除く |
| `crates/areka-emo-text/src/state.rs` | 812 | 812 | `clears_at` を `pub` にする |
| `crates/areka-kanade/src/schedule/events_allowed.rs` | 200 | 205 | `OnChoiceHover`・`OnAnchorHover` |
| `crates/areka-kanade/src/schedule/resources.rs` | 351 | 355 | `balloon_tooltip`。名前の数の 29 を 30 にする（説明と固定のテスト） |
| `crates/areka-kanade/src/schedule/events.rs` | 815 | 816 | 説明の表に 1 行 |
| `crates/areka-kanade/src/schedule/events_tests.rs` | 764 | 766 | 許可表の固定のテスト |
| `crates/areka-kanade/src/actor_resources_referenced_tests.rs` | 337 | 400 | イベント、問い合わせの順のテスト |
| `crates/areka-kanade/src/schedule/change_tests.rs` | 576 | 640 | 返事の置き換え・`\C`・204 のテスト |
| `crates/areka-input/src/link_press_tests.rs` | 279 | 285 | 候補の読み方が変わる 2 本 |
| `crates/areka-input/src/tooltip_turn_state_tests.rs` | 844 | 846 | `Over` の欄が 1 つ増える。期待する値は変えない |
| `crates/areka-input/src/char_watch_tests.rs` | 470 | 470 | 文字の層を借りられない記録が 2 件になるので、ホイールの 1 件を見分ける |
| `crates/areka-input/src/shell_box_margin_tests.rs` | 384 | 384 | 絵の支度 `shell_assets` を `pub(crate)` にする |
| `crates/areka/src/tick_gate_config_producers_tests.rs` | 514 | 519 | 起こす側の一覧に `link_hover.rs` |
| `crates/areka/tests/reactor_real_run/tooltip.rs` | 899 | 902 | 実機の走りの宣言 |
| `crates/areka/tests/reactor_real_run/desktop.rs` | 429 | 435 | 外れた答えの行を集める `missed` |
| `crates/areka/tests/reactor_real_run/tooltip_hover.rs` | 892 | 961 | 支度・検体・見た目の記録を、リンクの走りと共有する。終わりに前面を元の窓へ返す |
| `crates/areka/tests/reactor_real_run/tooltip_order.rs` | 144 | 154 | 重なりの読みを、バルーンの窓でも使えるようにする |
| `crates/areka/tests/support/bindings.rs`・`crates/tool-bindings/src/areka.dev.txt` | 1,283・155 | 1,284・156 | `SetForegroundWindow` |
| `doc/testing.md` | 299 | 300 | 実機の走りの説明 |
| `doc/ukadoc-coverage/ledger/shiori.toml` | 16,328 | 16,340 | 3 行（`:1150`・`:1800`・`:12095`） |
| `doc/ukadoc-coverage/` の `briefing.md`・`report/shiori.md`・`report/summary.md`・`roadmap-draft.md` | — | — | 台帳の 3 行に合わせて、報告を作り直し、件数と spec の行を合わせる |
| `doc/compat-architecture.md` | 1,238 | 1,264 | §8 に「ツールチップ（リンクの説明）」の節 |
| `doc/anchor-compat.md` | 157 | 157 | `:144` の行 |
| `book/src/usage-menu.md` | 273 | 290 | 「リンクの行き先をコピーする」の手前に 1 項 |
| `book/src/install.md` | 394 | 395 | Windows App Runtime の有る無しの表に「リンクの説明」の行 |
| `.kiro/specs/sakura-time-critical/brief.md` | 94 | 104 | 時間の区間で 2 つのイベントを止める 5 項の申し送り |

### 変えないことを確かめるファイル

- `crates/areka-kanade/tests/kanade/steady_test.rs`: 許可表を読んで照らすだけで、名前を並べていない。
- `crates/areka-session/src/spine_tests/spine_conformance_script.rs`・`crates/areka/src/install/desk_seat_pair_tests.rs`・`crates/ukadoc-survey/src/evidence/candidates_tests.rs`: 許可表の名前を挙げるが、全部の一覧ではない。
- `crates/areka-input/src/balloon.rs`: `anchor-style-canon` が直すので触らない。
- `crates/areka-kanade/src/schedule/steady.rs`（954 行）: 触らない。

## System Flows

### 機会が来てから文字が出るまで

```mermaid
sequenceDiagram
  participant W as char_watch
  participant L as link_hover
  participant T as tooltip_turn
  participant K as kanade
  participant R as areka-reactor
  W->>L: look
  W->>W: 席ごとの見張り
  W->>L: step
  L->>K: RaiseEvent OnChoiceHover
  L->>T: 機会を渡す
  T->>K: ReferencedResourceQuery balloon_tooltip
  K-->>T: 答え
  T->>R: Show
  L->>T: 滞在が終わった
  T->>R: Hide
```

- イベントと問い合わせは、同じ `MouseWiring.sender` から続けて送る。kanade は受け口の知らせを 1 つずつ処理し、`RaiseEvent` の GET の往復を終えてから次を取り出す。このため SHIORI へは必ずイベントが先に届く。同じ作りの `OnMouseHover` と `tooltip` の順は、`actor_resources_referenced_tests.rs` の `the_query_reaches_shiori_after_on_mouse_hover_and_starts_no_script` が固定している。
- イベントに台本が返ると、問い合わせの答えより先に台詞が替わりうる。替わればリンクが消え、番は「答えの前に終わった」か「出した後に消した」で終わる（4.1・4.3）。

### 1 tick の順

1. `link_hover::look` が、カーソルの居る窓ごとに点の下のリンクを引く。
2. キャラクターの窓の `Over` に、箱のリンクの上かどうか（`on_link`）を書く。
3. 席ごとの見張り（今の処理）が回る。リンクの上なら、当たり判定の番を終え、止まりの時計を止める。
4. `link_hover::step` が滞在を進め、リンクの番を進め、期限が来ていれば機会を始める。
5. `tooltip_turn::drop_orphan`（今の処理）。

待ちがあれば、`step` は `TickWaker::wake_after(期限 − 今)` を預ける。ほかに何も動いていなくても、期限で tick が回る。預かりは全体で最も早い 1 つだけが残る（`wintf/src/ecs/world/tick_waker.rs`）ので、見張りの側の預けと合わせる処理は要らない。答えの到着と、メニューが閉じたことは、今の仕組みで tick を起こす。

当たりの行は見張りの後に作り直されるので、リンクが消えたことは次の tick で分かる。ほかに何も動いていないときは心拍（画面の更新 30 回ごと・`tick_gate.rs` の `TICK_HEARTBEAT_FRAMES`）まで待つので、ツールチップが消えるのは最大で約 0.5 秒遅れる（設計の決め D）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | `OnChoiceHover` を 1 回送る | LinkHover・許可表 | `send_event` | 機会の図 |
| 1.2 | `OnAnchorHover` を 1 回送る | LinkHover・許可表 | `send_event` | 機会の図 |
| 1.3 | Reference は選んだときと同じ | LinkHover・LinkAt | `link_references` | — |
| 1.4 | ID を実行しない | LinkHover | `RaiseEvent` に 2 語だけを渡す | — |
| 1.5 | 返事は `OnMouseHover` と同じ | 許可表・kanade の今の腕 | `value_replaces_active_talk` | 機会の図 |
| 1.6 | 204 なら何も変えない | kanade の今の腕 | `steady.rs` の `NoContent` | — |
| 1.7 | 時間の区間では 2 つのイベントだけ止める | 時間の区間との結び付き | `on_raise_event` | — |
| 1.8 | 土台が無くてもイベントを送る | LinkHover | イベントを番より前に送る | 機会の図 |
| 2.1 | 1 回の滞在に 1 回 | LinkHover | `plan_rest` | 1 tick の順 |
| 2.2 | 入り直せば新しい機会 | LinkHover | `LinkStay` | — |
| 2.3 | 左クリックが当たる間だけ | LinkAt | `balloon_link_under`・`box_link_under` | — |
| 2.4 | 描き直しで数え直さない | LinkHover | 滞在の鍵 | — |
| 2.5 | 動かないカーソルの下では設けない | LinkHover | 動いたかの判定・`entered` | — |
| 2.6 | 箱のリンクの上では当たり判定を止める | `Over.on_link` | `watch_rest`・`advance` | 1 tick の順 |
| 2.7 | 当たり判定の 1 回を保つ | `Over.on_link` | `plan_rest` の `closed` | — |
| 2.8 | 選択肢がアンカーに勝つ | LinkAt | `hit_choice_row` | — |
| 2.9 | 押したら出るまで設けない | LinkHover | `RestSighting::held` | — |
| 2.10 | 送れない場面の後に数え直す | LinkHover | `RestSighting::closed` | — |
| 3.1 | `balloon_tooltip` を 1 回尋ねる | TooltipTurn・許可表 | `ask` | 機会の図 |
| 3.2 | 答えを出す | TooltipTurn | `proceed` | — |
| 3.3 | 行き先を全部出す | TooltipTurn | `destination_text` | — |
| 3.4 | どちらも無ければ出さない | TooltipTurn | `destination_text` | — |
| 3.5 | 色を尋ねない | 許可表 | 許可表に色の 2 語を入れない | — |
| 3.6 | 答えの改行の読み方 | TooltipTurn | `display_text` | — |
| 3.7 | 失敗しても行き先を出し、警告する | TooltipTurn | `link_tooltip_query_failed` | — |
| 3.8 | 行き先は書かれたまま | TooltipTurn | `destination_text` | — |
| 3.9 | 待つ間に何も止めない | TooltipTurn | `try_recv` | 機会の図 |
| 4.1 | 消すきっかけ | TooltipTurn・LinkHover | `end_cause` | — |
| 4.2 | 時間や描き直しで消さない | TooltipTurn・LinkHover | 滞在の鍵 | — |
| 4.3 | 遅れた答えを捨てる | TooltipTurn | `proceed` の `Asking` | — |
| 4.4 | 出す場所と重なり | TooltipTurn・areka-reactor | `show` | — |
| 4.5 | 折り返しと見た目 | areka-reactor（変更なし） | `TextWrapping::Wrap` | — |
| 4.6 | 同時に 1 つ | TooltipTurn | `TooltipTurns` | — |
| 4.7 | 1 回目の押下が届く | areka-reactor（変更なし） | 見張りは押下を取らない | — |
| 4.8 | 前面・入力先・強調を変えない | areka-reactor（変更なし）・LinkHover | 読むだけで `choice_hover` に触らない | — |
| 5.1 | 土台が無ければ尋ねない | TooltipTurn | `TooltipAvailability` | — |
| 5.2 | 起動中の機会は出さない | TooltipTurn | `TooltipAvailability::Starting` | — |
| 5.3 | 出す失敗は警告 | TooltipTurn | `link_tooltip_show_failed` | — |
| 5.4 | 利用者に知らせない | TooltipTurn | 記録だけを残す | — |
| 5.5 | 機会ごとの記録 | LinkHover・TooltipTurn | `link_hover_opportunity`・`link_tooltip_opportunity` | — |
| 6.1 | 決定論テスト | テスト | `link_hover_tests.rs`・`tooltip_turn_link_tests.rs` | — |
| 6.2 | 実機の確かめ | 実機の走り | `gui_tooltip_link_hover_` | — |
| 6.3 | 台帳の 3 行 | 文書 | `shiori.toml` | — |
| 6.4 | 互換の記録 | 文書 | `compat-architecture.md`・`anchor-compat.md` | — |
| 6.5 | マニュアル | 文書 | `book/src/usage-menu.md` | — |

## Components and Interfaces

| Component | ファイル | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| LinkAt | `link_press.rs`・`balloon_pressed.rs`・`shell_box_handler.rs` | 点の下のリンクを引く | 1.3, 2.3, 2.8 | `hit_choice_row`（P0） | Service |
| LinkHover | `link_hover.rs`・`char_watch.rs` | 滞在と送出 | 1.1〜1.8, 2.1〜2.10, 5.5 | `plan_rest`（P0）・LinkAt（P0） | Event, State |
| TooltipTurn | `tooltip_turn.rs` | 問い合わせ、文字の決め、出し消し | 3.1〜3.9, 4.1〜4.8, 5.1〜5.5 | `link_targets`（P0）・kanade（P0） | Service, State |
| 許可表 | `events_allowed.rs`・`resources.rs` | 3 語を通す | 1.1, 1.2, 3.1, 3.5 | なし | Event |
| 文書と実機 | 「File Structure Plan」の `doc/`・`book/`・`reactor_real_run/` | 記録と確かめ | 6.2〜6.5 | なし | — |

### 入力（`areka-input`）

#### LinkAt

```rust
pub(crate) struct LinkAt {
    pub key: PressedLink,
    /// 当たった行の写し（題と、コピーの候補の元）。
    pub row: ChoiceHitRow,
}
```

- `PressedLink` の欄は `pub(crate)` にする。番が種類と ID を読む。
- `link_at` は、当たった行があれば候補の有無を見ずに返す。コピーの候補は `copy_candidates(&link.row)` で求める。
- 右の押下を控える 2 か所（`record_link`・`press_with_point`）と、離した時の `judge_release` は、候補が空のリンクを今と同じに「リンクなし」と扱う。右クリックの動きは変わらない。
- `balloon_link_under`・`box_link_under` は、話し終えた後の矢印の画素を今のとおり除く。左クリックがリンクに当たる所と一致する（2.3）。選び終えた選択肢は行の写しに入らない（`actor_present.rs` の `is_settled_choice`）ので、ここで引かれない。
- 当たりの順は `hit_choice_row` のままで、選択肢、アンカーの順になる（2.8）。

#### LinkHover

| Field | Detail |
|---|---|
| Intent | カーソルの居る窓ごとに、リンクの滞在と止まりの時計を持つ |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.7, 1.8, 2.1, 2.2, 2.4, 2.5, 2.6, 2.7, 2.9, 2.10, 4.1, 5.5 |

##### State

```rust
/// カーソルの居る窓ごとの控え（World の資源・鍵は窓の entity）。
#[derive(Resource, Default)]
struct LinkHovers(HashMap<Entity, Seen>);

struct Seen {
    /// 前に見た窓の中の位置。
    client: (i64, i64),
    /// `client` が変わった刻みと、ドラッグの間に写した画面の位置。
    screen: (i64, i64),
    stay: Option<LinkStay>,
}

struct LinkStay {
    link: PressedLink,
    /// その場所の内容が消された回数。
    clears: u64,
    /// カーソルが動いてこのリンクの上に居ることが分かったか。
    entered: bool,
    rest: RestClock,
}

/// 1 刻みぶんの、カーソルの居る窓 1 つの見え方。
pub(super) struct LinkSight {
    window: Entity,
    seat: GhostSeatId,
    client: (i64, i64),
    pressed: bool,
    link: Option<(LinkAt, u64)>,
}

pub(super) fn look(world: &mut World) -> Vec<LinkSight>;
pub(super) fn step(world: &mut World, sights: Vec<LinkSight>, drag_ended: &HashSet<Entity>);
```

- 鍵は窓なので、`WM_MOUSELEAVE` が 1 刻み遅れて 2 つの窓に `PointerState` が在っても、互いの控えを壊さない。
- `look` は `PointerState` の持ち主から窓を引き、`BalloonWindowMarker` の窓なら `balloon_link_under`、`CharWindowMarker` の窓なら `box_link_under` を呼ぶ。`hit_choice_row` の外の所では `link` が `None` になる。
- カーソルの居なくなった窓の控えは、その刻みに捨てる。

##### 動いたかの判定（2.5）

`PointerState` には窓の中の位置しか無い。画面の位置は `window_origin + client` で求める（`char_watch.rs:199`）。

| 窓の控え | 動いたと見なす条件 |
|---|---|
| 在る | `client` が変わり、かつ画面の位置が控えの `screen` と違う |
| 無い | 隠れていない（`window_hidden` が偽の）ほかの窓の控えが前の刻みに 1 つ以上在り、どの `screen` とも違う |

- 画面の位置は、`client` が変わった刻み、窓を初めて見た刻み、窓のドラッグの間と終わった刻みに控え直す。ドラッグは `client` を変えずに窓とカーソルを一緒に動かすので、控え直さないと、放した後に下へ出たバルーンを「動いた」と誤る。見分け方は今の見張りと同じ（`WindowDragging` と、`char_watch` が集める `drag_ended`）で、集めた値を `step` へ渡す。取り外しの読み手は増やさない。
- 台本などが窓を動かしても `client` が古い間は控えを書き換えない。このため、窓が動いた直後も、その後に届く `WM_MOUSEMOVE` で `client` だけが変わったときも、動いたことにならない。
- 止まったカーソルの下にバルーンが出たときは、キャラクターの窓から移れば画面の位置が同じで、窓の外から移れば控えが無い。どちらも動いたことにならない。
- **設計の決め A**: areka の窓の外から入った最初の刻みは、動いたと数えない。次に 1 px 動けば数え始める。
- 当たり判定の側の「動いた」（`char_watch.rs:339`）は変えない。

##### 滞在の始まりと終わり（2.1・2.2・2.4）

- 鍵は `PressedLink`（席・場所・種類・通し番号・ID・引数）と `clears`。どれかが違えば新しい滞在になる。題は鍵に入れない。アンカーの文字が増えても同じリンクだからである。
- `clears` は `\c` と、台詞の始まりの全消去で進む（`state.rs` の `Clear`・`ClearAll`）。次の台詞が同じ選択肢を出しても新しいリンクになる。`\C` で続く台本では進まないので、滞在が続く。
- `\0`・`\1` や `\s` で別の場所へ書かれたリンクは、場所が違うので新しいリンクになる。
- 複数の行にまたがるリンクは、どの行でも鍵が同じなので 1 つの滞在である。
- 新しい滞在は `entered = false` と初期値の時計で始まる。動いた刻みに `entered` を真にする。

##### 止まりの時計

`entered` が偽の間は `plan_rest` を呼ばない。ただし、この刻みに押下が届いていれば `spent` を真にする。真になった後は、次の見え方で `plan_rest` を呼ぶ。

| `RestSighting` の欄 | 値 |
|---|---|
| `now_ms` | 席の `MouseWiring.now_ms` |
| `moved` | 上の判定 |
| `held` | この刻みに押下が届いた |
| `closed` | `MouseWiring::is_closed()`、`window_hidden(窓)`、`tooltip_turn::leaving(席)`、まだ使っていない滞在で `buttons_held()` が真、のどれか |

- ボタンが押されたままなだけでは `spent` にせず、放すまで時計を止める。前のリンクを押した指が上がる前に次の台詞が同じ所へ選択肢を出しても、その選択肢の 1 回は残る（2.1・2.9）。
- `now_ms` は、滞在の在る席だけで、1 刻みに 1 回読む。
- `window_hidden(窓)`（`crates/areka-input/src/lib.rs`）は、`WindowHidden` が在るか、表示層が窓の絵を隠している（バルーンの窓は `balloon_target(スコープ)`、キャラクターの窓は `shell_target(スコープ)` の `target_visible` が `Some(false)`）なら真を返す。`\b[-1]` と自動で閉じる相は絵を隠すだけで、`WindowHidden` を付けず、当たりの行と `PointerState` も残すので、`WindowHidden` だけでは分からない。表示層に相手が居ない `None` は隠れていないと見なす。
- 止まったと見なす時間は `MouseWiring.hover_ms` で、`OnMouseHover` と同じ。
- 送れない場面では時計が `Paused` になり、終わった刻みから数え直す（2.10）。`entered` が偽なら数え直さない。メニューが開いている間に別のリンクが下へ来た場合がこれに当たり、2.5 に従う。
- 期限が来たら、`spent` を真にしてから機会を始める。

##### 機会の始まり

1. `link_references(&row)` で `[題, ID, 引数…]` を 1 回作る。引数が無ければ 2 つだけで、空の引数は空のまま残る（1.3）。
2. `KanadeMsg::RaiseEvent { id, references, method: Get, reply: None }` を送る。`id` は種類から選ぶ 2 語のどちらかだけである（1.4）。
3. `link_hover_opportunity` を記録する。
4. 送れたかに関わらず `tooltip_turn::link_opportunity` へ渡す。

`RaiseEvent` を選ぶ理由は、`OnMouseHover` と同じ定常の応答の腕（`steady.rs`）に届き、返事の置き換え・`\C`・204 の扱いが同じになることである（1.5・1.6）。`MouseInput` に種類を足すと、座標の無いイベントに座標の欄が残る。

`on_raise_event` は、定常でないときと終了・切り替えの保留中に `warn!` を出して捨てる（`change.rs:88`）。入力側が `closed` で先に止めるので、日常の操作では出ない。出るのは、知らせが受け口で待つ間に終了か切り替えが始まったときと、起動の挨拶の再生が始まってから SHIORI が `basewareversion` に答えるまで（`boot.rs` の `BootVersion`）に機会が来たときだけである。後者では問い合わせも送られず、番は行き先を出す。

##### 当たり判定との関係（2.6・2.7）

`Over` に `on_link: bool` を足す。

- `tooltip_turn::advance`: `same_stay` を「`spent` かつ `on_link` でない」にする。リンクへ入った刻みに、当たり判定のツールチップが `LeftRegion` で消える。
- `watch_rest`: `on_link` の間は `held` を偽、`closed` を真として `plan_rest` へ渡す。`OnMouseHover` は送られず、リンクの上の押下で当たり判定の 1 回を使うこともない。`spent` は変わらないので、使った後に戻っても 2 回目は来ない。使う前なら、リンクを出た刻みから数え直す。
- `plan_hover`・`plan_anim`・カーソルの形の処理には `on_link` を渡さない。出入りのイベントとアニメーションは変わらない。

#### TooltipTurn

##### 型の変更

```rust
struct TooltipTurn {
    seat: GhostSeatId,
    window: Entity,
    target: TurnTarget,
    source: TextSource,
    step: TurnStep,
}

enum TurnTarget {
    Region { scope: u32, region: String },
    /// `references` は付随する引数だけ（題を入れると、URL の題を行き先と取り違える）。
    Link { kind: SpanKind, id: String, references: Vec<String> },
}

enum TextSource { None, Definition, Shiori, Destination }

/// リンクの機会（`references` はイベントに載せた列と同じ）。
pub(super) fn link_opportunity(
    world: &mut World, seat: GhostSeatId, window: Entity, client: (i64, i64),
    link: &PressedLink, references: Vec<String>,
);
/// リンクの番を 1 刻み進める。`seen` は番の窓の今の見え方（カーソルが居なければ `None`）。
pub(super) fn advance_link(world: &mut World, seen: Option<LinkSeen>);
/// リンクの番が出ている窓（無ければ `None`）。`step` がこの窓の見え方だけを写して渡す。
pub(super) fn link_window(world: &World) -> Option<Entity>;

pub(super) struct LinkSeen { client: (i64, i64), pressed: bool, spent: bool }
```

- 今の `opportunity(world, seat, over, hit, region)` と `advance(world, seat, overs)` の引数は変えない。今のテストは `Over` の欄が 1 つ増えるほかは、そのまま通る。
- `proceed` と `show` が `Over` から読むのは、窓と窓の中の位置だけである。引数を `Result<(i64, i64), EndCause>` と `(窓, 位置, 文字)` に替え、2 つの対象で共有する。
- 前の番を `Replaced` で終える処理、`leaving`、`TooltipAvailability` の 3 分岐は、2 つの入口が同じ関数を通る（4.6・5.1・5.2）。使えないときは今と同じ `Declined` を送り、問い合わせない。
- `advance` は対象が `Region` の番だけ、`advance_link` は `Link` の番だけを進める。`drop_orphan` は両方を見る。

##### 対象ごとの違い

| 項目 | `Region`（今のまま） | `Link` |
|---|---|---|
| 初めの文字 | 定義リスト、無ければ問い合わせ | いつも問い合わせ |
| 問い合わせ | `tooltip`・6 つの Reference | `balloon_tooltip`・イベントと同じ Reference |
| 答えが無いか空 | 終える（`no_answer`） | 行き先。無ければ終える（`no_answer`） |
| 失敗か時間切れ | 警告して終える | 警告して、行き先。無ければ終える |
| 送らなかった・返信端が落ちた | 記録して終える（`not_sent`） | 警告して、行き先。無ければ終える |
| 同じ滞在か | `MouseWiring.hover` の `spent` | その窓の滞在の `spent` |
| 滞在を出たときの原因名 | `LeftRegion` | `LeftLink` |
| 記録の名前 | `shell_tooltip_*` | `link_tooltip_*` |

- 新しい滞在の時計は `spent` が偽で始まる。リンクが替わると `spent` が偽になり、番は終わる。番の側で鍵を比べる必要は無い。
- 窓が隠れたかは、`window_hidden(窓)` が真か、`CharWindowMarker` と `BalloonWindowMarker` のどちらも無いかで決める。キャラクターの窓では、`\s[-1]` で絵だけを隠したときも隠れたと見る（完了のときに足した。それまでは当たり判定のツールチップが残った）。見張りは表示の相より前に回るので、バルーンが隠れたことは次の刻みで分かる。
- 消すきっかけの順（`end_cause`）は変えない。きっかけを答えより先に見るので、滞在が終わった後に届いた答えも行き先も出ない（4.3）。番を捨てると受け口も消え、後の滞在には使われない。

##### 文字の準備

`show` は受け取った文字を変えずに注文へ入れる。準備は出どころごとに、呼ぶ前に済ませる。

| 出どころ | 準備 |
|---|---|
| 定義リスト・ゴーストの答え | 今の `display_text`（`\n` の 2 字と CR・CRLF を改行にする） |
| 行き先 | `destination_text` |

```rust
/// 行き先を 1 行に 1 つずつ並べる。無ければ `None`。
fn destination_text(kind: SpanKind, id: &str, references: &[String]) -> Option<String>;
```

`link_targets` の順のまま、それぞれの中の CRLF・CR・LF・タブを空白 1 つに替え、`\n` でつなぐ。`\` と `n` の 2 字には触らない（3.8）。行き先は答えが使えないと決まった時点で求める。

##### 記録

| event | 段階 | 欄 |
|---|---|---|
| `link_hover_opportunity` | debug | `seat`・`kind`・`id`・`sent`（イベント名。送れなければ空）・`reason` |
| `link_tooltip_opportunity` | debug | `seat`・`kind`・`id`・`source`（`none`・`shiori`・`destination`）・`shown`・`reason` |
| `link_tooltip_hidden` | debug | `seat`・`kind`・`id`・`cause` |
| `link_tooltip_query_failed` | warn | `seat`・`kind`・`id`・`reason`（失敗の理由か `not_sent`） |
| `link_tooltip_show_failed` | warn | `seat`・`kind`・`id`・`reason` |

`kind` は `choice` か `anchor`。時間の区間で止めた理由は kanade の記録 `mouse_time_critical` に残る。

### 運行（`areka-kanade`）

#### 許可表

- `ALLOWED_EVENT_IDS` の `OnMouseHover` の次に `OnChoiceHover`・`OnAnchorHover` を、`ALLOWED_RESOURCE_IDS` の末尾に `balloon_tooltip` を、ukadoc の URL の注記つきで足す。`balloon_tooltip.font.color`・`balloon_tooltip.background.color` は足さない（3.5）。
- `value_replaces_active_talk` は、挙げた例外のほかを置き換える作りなので、変えない。

#### 時間の区間との結び付き（1.7）

`sakura-time-critical` の `withholds_mouse` は `steady::on_mouse` だけを止め、`RaiseEvent` を通す。後に着地した側が、次の 1 か所とテストを足す。

- 場所: `schedule/change.rs` の `on_raise_event` の、`drop_reason` の次。
- 条件: `id` が `OnChoiceHover` か `OnAnchorHover` で、`time_critical::stage(&state)` が `Stage::Outside` でない。
- 動き: 状態を変えず、空の一括を返す。積まないので、区間の後にも送られない。
- 記録: `debug!(target: "kanade", event = "mouse_time_critical", id, reason)`。`reason` は `time_critical`（`Inside`）か `time_critical_starting`（`Starting`）。
- テスト: `change_tests.rs` に、2 つのイベントが `Starting` と `Inside` で送られず、`Outside` で送られること、同じ状態で `balloon_tooltip` の照会が送られることを足す。

この spec が先に着地したときは、区間が areka に無いので 1.7 の対象が無い。完了の時に `sakura-time-critical` の brief へ上の 5 項を書き写す。`ReferencedResourceQuery` は状態機械を経ないので、どちらの順でも止まらない。

#### 利用者の操作の履歴

2 つのイベントは MCP の `wait_user_response` の履歴に入れない。`OnMouseHover` も入っていない（`user_response.rs:101` が `MouseEventKind::Hover` で `None` を返す）。`RaiseEvent` は `send_mouse` を通らないので、除く処理は要らない。

## Error Handling

| 起きること | 扱い |
|---|---|
| 文字の層を借りられない | 今の `error!` を残し、リンクなしとして扱う |
| イベントを送れない（kanade が止まった） | `link_hover_opportunity` に `not_sent`。番へは進む |
| 問い合わせの失敗・時間切れ・送られない | `warn!` を 1 件残し、行き先へ進む |
| 土台が使えない・起動中 | イベントだけ送る。`link_tooltip_opportunity` に `unavailable` か `starting` |
| 表示の失敗 | `warn!` を 1 件残し、番を終える |
| 席が消えた | `drop_orphan` が番を終える |

どれもダイアログと台詞を出さない（5.4）。

## Testing Strategy

時計は注入し、ツールチップの側は今の代役（`tooltip_turn::state_tests` の `install_fake`）を使う。当たりの行は提示で作られるので、普通のバルーンは `link_press_balloon_tests.rs` と同じ `gpu_balloon_world`、箱は `shell_box_margin_tests.rs` の `Stage` で作る。

### 滞在と送出（`link_hover_tests.rs`）

普通のバルーンと箱、選択肢とアンカーの 4 通りを回す。

- 399 ms では何も届かず、400 ms でイベント、`balloon_tooltip` の順に 1 回ずつ届く（1.1・1.2・2.1・3.1）。
- Reference が題・ID・引数で、空の引数が残る。`script:` と `On` の ID でもイベント名は 2 語だけ（1.3・1.4）。
- 土台が無くてもイベントが届き、問い合わせは届かない（1.8・5.1）。
- 止まり続けても 2 回目が無く、出て入り直すと届く（2.1・2.2）。
- 数えている間の描き直しで期限が延びない。アンカーの文字が増えても同じ（2.4）。
- 2.5 の 6 つの場合: キャラクターの窓をドラッグして放した後、止まったカーソルの下にバルーンが出る。止まったカーソルの下にバルーンが出る。窓だけが動き、`client` は古いまま。窓が動いた後に `client` だけが変わる。リンクが消える。次の台詞が同じ選択肢を同じ所に出す。どれも届かず、1 px 動いて 400 ms で届く。
- 再生中・待ちの間・台詞の後で届き、選び終えた選択肢では届かない（2.3）。重なりでは選択肢だけが届く（2.8）。
- 押して放した後は出るまで届かない（2.9）。前のリンクのボタンを押したまま次の台詞の選択肢へ替わったときは、放した後に動いて止まると届く（2.1）。メニュー・隠れ・切り替えの後は、終わった時刻から 400 ms で届く（2.10）。
- 箱のリンクの上で `OnMouseHover` と `tooltip` が届かず、`OnMouseEnter`・`OnMouseLeave` は届く。使う前と使った後のどちらも、リンクを出た後の当たり判定の動きが 2.7 のとおり（2.6・2.7）。
- 期限の前にほかの仕事が無くても起こしが預けられている（2.1）。

### 番（`tooltip_turn_link_tests.rs`）

- 答え、空、204、失敗、送られない、返信端が落ちた、のそれぞれと、行き先の 0・1・2 個の組み合わせで、出る文字と警告（3.2・3.3・3.4・3.7）。
- `\n` の 2 字は答えでは改行になり、`C:\new\memo.txt` では変わらない。行き先の改行とタブは空白 1 つになる（3.6・3.8）。
- 待つ間に出ず、滞在が終わった後の答えが捨てられる（3.9・4.3）。
- 消すきっかけを 1 つずつ。同じリンクの中の移動と描き直しでは消えない（4.1・4.2）。
- リンクから当たり判定、当たり判定からリンク、リンクからリンクで、前の物が消えてから次が出る（4.6）。
- 起動中・使えない・表示の失敗（5.1・5.2・5.3）。記録の欄（5.5）。

今の `tooltip_turn_state_tests.rs`・`char_watch_tooltip_tests.rs` の期待する値は 1 つも変えない。当たり判定の動きが変わっていないことは、これで確かめる。

### kanade

- 許可表の固定のテスト 2 本（1.1・1.2・3.1・3.5）。
- `OnChoiceHover` の返事が待ちを置き換え、`\C` なら引き継ぎ、204 なら待ちと期限が変わらない（1.5・1.6）。
- 本物の殻で、SHIORI に `OnChoiceHover`、`balloon_tooltip` の順に届き、答えが台本の形でも再生されない（3.1・3.6）。

### 実機（6.2）

`gui_tooltip_link_hover_` の走りで、行き先が出て消える・答えが代わりに出る・箱・`\v` でバルーンが手前へ上がった後の重なり・`\b[-1]` でバルーンが隠れると消える・長い URL の折り返し（4.5）・1 回目の左クリック（4.7）・前面の窓（4.8）を 1 回ずつ測る。カーソルは、リンクへ入った後にもう 1 px 動かす（設計の決め A）。主画面より上の画面は、画面の並びを読み、y が負の画面があるときだけ測る。無ければ「測れない」と残す。結果は `research.md` に書く。

## ほかの spec との重なり

| spec | 重なり | 後に着地した側がすること |
|---|---|---|
| `anchor-style-canon` | `areka-input` では `balloon.rs` の `dispatch_selection` だけを直すので、同じ所を触らない。`state.rs` はどちらも触る。この spec は 1 語だけ | なし |
| `range-choice-tag` | 範囲の選択肢は `SpanKind::Choice` の行で届く | 範囲の選択肢のホバーのテストを 1 本足す |
| `sakura-time-critical` | `change.rs` の `on_raise_event` | 「時間の区間との結び付き」の 5 項 |

## 設計の討議で決めたこと

| 番号 | 決め | 例 |
|---|---|---|
| 設計の決め A | areka の窓の外から入った最初の刻みは動いたと数えない。OS のカーソルの位置を毎回読めば、別のアプリの上で動かした後にバルーンが下へ出たときを誤って数える | デスクトップから 1 回の移動でリンクへ飛び、そのまま止まると、何も出ない。1 px 動くと 400 ms 後に出る |
| 設計の決め B | 隠れたバルーンがまた出たとき、OS が `PointerState` を外していれば 2.5、残していれば 2.10 に従う | 選択肢の上で止まったままバルーンが隠れて、また出る。外れていれば動くまで出ず、残っていれば出た時刻から数え直す。どちらでもよい。箱は隠れるとリンクも当たりから消えるので、同じリンクが戻っても新しい滞在になり、2.5 に従う |
| 設計の決め C | 動かないカーソルの下から箱のリンクが消えたら、下の当たり判定はその時刻から数え直す | 頭に重なる箱の選択肢の上で止まっている間に台詞が終わると、400 ms 後に頭の `OnMouseHover` が届く |
| 設計の決め D | リンクが消えたかバルーンが隠れた後、ほかに動く物が無ければ、ツールチップは心拍まで残る。早めるための起こしは足さない | 台詞が終わって選択肢が消え、絵も止まっているとき、説明だけが最大で約 0.5 秒残る |

## タスク分解への申し送り

`tasks.md` の最初のタスクに、着地後の設計の確かめを置く。ほかの全タスクは、このタスクの後に始める。

- **いつ**: 実装の前に待つ相手（`anchor-style-canon`）が着地し、開発者が `/kiro-impl` を打った後に 1 回だけ。
- **担当**: `/kiro-impl` の進行役が自分で行う。開発者との話し合いになりうるので、下請けに出さない。タスクにもそう書く。
- **中身**: 冒頭の「検証した時点の `main`」から後の `main` の変更のうち、この文書が名指すファイルと関数を突き合わせる。
- **行番号や件数のずれ**: その場で文書を直して進める。
- **型や関数の形・処理の順・要件に響くずれ**: `/kiro-validate-design balloon-link-hover` を実行し、議題を開発者に示して止まる。
- **完了の条件**: 見た範囲（コミットの始めと終わり）と結果を `tasks.md` の Implementation Notes に残す。ずれが無ければ「無い」と書く。

この設計は、まだ `main` に無いコードに頼らない。差分の確かめだけで足りる。

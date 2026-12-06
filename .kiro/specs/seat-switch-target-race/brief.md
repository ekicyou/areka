# Brief: seat-switch-target-race

## Problem
2 体以上のゴーストが動いているとき、ある席の切り替え（または既定のゴーストへの戻し）を受け付けてから、切り替え先を実際に起こす（`boot_into`）までの間がある。その間に、ほかの席が同じ既定・同じ切り替え先への切り替えを受け付けると、同じゴーストが 2 つの席で二重に起きうる。細い競合で、まだ実機では見ていない。

## Current State
- `areka-session` の `default_elsewhere`（席を既定へ戻すときに「既定はほかの席に居るか」を見る判定）は、今動いている席しか見ない。
- `ghost_switch_entry.rs` の `other_seat_of`（切り替えを受け付けるときに「行き先はほかの席に居るか」を見る判定）も同じ。
- どちらも、切り替えの途中の席の行き先を数えない。
- 出どころは `multi-ghost-closing` の完了の棚卸。実装の注に、細い競合として残してある。

## Desired Outcome
同じゴーストが 2 つの席で同時に起きることが無い。受け付けの入口と既定へ戻す処理の両方が、同じ規則で判定する。判定の分かれ目は決定論のテストで固める。

## Approach
直し方は 2 通りあり、振る舞いが違う。要件の段で開発者の裁定を仰ぐ。
- (i) 切り替えの途中の行き先も「居る」と数える。相手の切り替えが失敗すると、落ちた席は既定へ戻れずに降ろされる。
- (ii) `boot_into` の時点で確かめ直し、後から来た方を断るか、行き先を変える。受け付け済みの切り替えの結果が変わる。

## Scope
- **In**: 受け付けの入口（`other_seat_of`）と既定へ戻す処理（`default_elsewhere`）の判定の規則をそろえること、二重起動の競合を再現する決定論のテスト。
- **Out**: 1 体だけのときの振る舞い。`ghost-call`（呼ぶ働き）の新しい入口。ただし `ghost-call` が同じ判定を使うなら、規則は共有する。

## Boundary Candidates
- 席の行き先の判定（「ほかの席に居る」の定義）を 1 か所にまとめる。

## Out of Boundary
- 席の結線や窓の作りかた（`multi-ghost-runtime` の持ち物）。
- 止まり方と記憶（`multi-ghost-closing` の持ち物）。

## Upstream / Downstream
- **Upstream**: ✅ `multi-ghost-runtime`、✅ `multi-ghost-closing`。
- **Downstream**: `ghost-call`。2 体目を起こす入口が増えるので、同じ判定を使う。

## Existing Spec Touchpoints
- **Extends**: なし（完了した `multi-ghost-closing` の残り）。
- **Adjacent**: `ghost-call`。`ghost_switch_notice.rs`・`ghost_seats.rs` を分け合う。

## Constraints
- 1 フレーム遅らせる解は取らない。状態の持ち方で 0 フレームで解く。
- ベースウェアに判断やモードを足さない。イベントを投げ、台本を再生する仕組みのまま直す。

- **優先度の区分**: B（バグ・`multi-ghost-closing` の完了の棚卸で、直し方が 2 通りあり裁定が要るので起票）。版は次の棚卸で決める。

## 2026-12-06 棚卸㊿の再測定（main a03fe3d2）
- 前提の変化: 起票の後の初めての測り。「行き先はほかの席に居るか」の判定は 3 か所で、どれも動いている席しか見ない＝`crates/areka-session/src/ghost_switch_entry.rs` 337 行の `other_seat_of`（受け付け 201 行と、`random`・`lastinstalled` の候補の絞り 153 行）・`seat_closing.rs` 391 行の `default_elsewhere`（`ghost_switch_boot.rs` 131 行の既定へ戻すときと `seat_closing.rs` 192 行）・`ghost_seat_extra.rs` 44 行の `boot_extra_seat` の `DuplicateGhost`（`ghost_seats.rs` 54 行の `GhostSeats::seat_of_folder`）。切り替えの途中の行き先は席ごとの予約 `SwitchInFlight`（`ghost_switch.rs` 123 行）に在る。`boot_into`（`ghost_switch_boot.rs` 288 行）は確かめ直さない。
- 触るファイル: `crates/areka-session/src/{ghost_switch_entry 342, seat_closing 488, ghost_seat_extra 144}.rs` と共有の判定の置き場（`ghost_seats.rs` 307 か `ghost_switch.rs` 246）・(ii) を選べば `ghost_switch_boot.rs` 399・決定論テストの新しいファイル。`ghost_switch_notice.rs` は判定を持たない（`has_other_seat` だけ）＝触らない見込み。
- 規模: 4〜6 タスク（共有の判定 1・3 か所への当てはめ 1〜2・(ii) の確かめ直しと断り 0〜2・競合を再現する決定論テスト 1〜2）。
- 先に要るもの: 働きの上では無い（✅ `multi-ghost-runtime`・✅ `multi-ghost-closing`）。ファイルの重なり: `ghost-call`（`ghost_seats.rs`・`ghost_seat_extra.rs`・`seat_closing.rs`）・`windows-rs-migration`（`seat_closing.rs` ほか）。`windows-rs-boundary-prep`・`mcp-ssp-catch-up`・`idle-memory-growth` とは 0。
- `ghost-call` との関係: `ghost-call` は 2 体目を起こす入口を足し、同じ判定を候補の絞り・メニューの印・`DuplicateGhost` で使う。この直しが先に無いと、`ghost-call` は競合を新しい入口へ写すか、共有の規則を自分で決めることになる。`ghost-call`（10〜14）へ件として入れると 14〜20＝上限に収まる。別の spec のまま `ghost-call` の前に置くと、同じウェーブに置けないので v0.2.0 の着地が 1 ウェーブ延びる。
- 優先度の区分: B（二重起動の細い競合・`multi-ghost-closing` の実装の注）。
- 要件定義のモデル: Opus（UI スレッドの 1 つの World の中で予約 `SwitchInFlight` を読むだけで、スレッドや新しい順の保証は作らない・(i)／(ii) は振る舞いの裁定）。
- 分割の案: 無し。`ghost-call` へ件として入れる案は棚卸の裁定。
- 見つけた穴・古くなった記述: Current State に 3 つ目の判定（`boot_extra_seat` の `DuplicateGhost`）が無い。Existing Spec Touchpoints の「`ghost_switch_notice.rs`・`ghost_seats.rs` を分け合う」の前半は判定の上では当たらない（分け合うのは `ghost_seats.rs`・`ghost_seat_extra.rs`・`seat_closing.rs`）。

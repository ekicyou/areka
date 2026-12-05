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

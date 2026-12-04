# Brief: seriko-stage-face-first-cue

> 2026-12-03 起票（`seriko-trigger-lottery-gaps` の完了の棚卸・`/kiro-discovery` の Path C）。直し方を決めるのに開発者の裁定が要るので、その spec の中では直さなかった。

- 優先度の区分: B（バグの疑い。今の振る舞いが望まれたものかどうかは未確定）。

## Problem

- **ゴーストの作者**: バルーンの面 1 が窓の知らせで既に見えているときに、台本で初めて `\b[1]`（同じ番号）を書くと、そのバルーンの `runonce` がもう一度鳴り、`periodic` の周の起点もその時刻へ替わる。絵の上では同じ面のままなのに、アニメーションだけ頭からやり直したように見える。
- 同じ番号を 2 回目以降に指し直したときは構え直さない（`seriko-trigger-lottery-gaps` の要件 7.2 で固定）ので、「初めての `\b[n]` だけ鳴り直す」という食い違いが残っている。

## Current State

- `ScopeStates::apply_balloon`（`crates/areka-seriko/src/state.rs`）は、スコープに `\b` の記録が無ければ、最初の `\b[n]` を常に「変わった」（Changed）として返す。窓の知らせ（`StageNote`）で覚えた面の番号（`note_stage` が記録する）とは比べない。
- そのため、窓の知らせで面 1 を見せているスコープへ最初の `\b[1]` が来ると、`on_surface_changed`（停止の記録を出して再生を捨てる）→ 作り直し、の経路を通り、`runonce` が鳴り直す。
- この振る舞いは `seriko-trigger-lottery-gaps` の前からある。同 spec は要件 4.3（`\b[番号]` を受けた後の窓の知らせは構え直さない）と 7.2（`\b[番号]` の指し直しは構え直さない）だけを扱い、この場面は範囲外だった（テスト `actor_stage_close_tests.rs` の「同じ番号は構え直さない」は `\b[2]` → `\b[2]` で固定している）。
- 窓の知らせの面の変化は `StageFace { First, Same, Changed { left }, Explicit }`（`note_stage` の答え）で表す。`Explicit` は `\b` を受けたスコープ。

## Desired Outcome

- 窓の知らせで見えている面と同じ番号を指す最初の `\b[n]` の扱いが、決めた方針どおりになり、決定論のテストで固定されている。
- 方針の候補（裁定が要る）:
  1. 「指し直し」と同じに扱う＝面が変わっていないので構え直さない（`runonce` は鳴らない・`periodic` の起点は今のまま）。
  2. 今のまま「新しく見せた」と扱う＝台本が明示したので頭からやり直す（今の振る舞いを §8 に記録して固定する）。
- 決めた方針を `doc/COMPAT_ARCHITECTURE.md` §8 に記録する（SSP の振る舞いは測ってから比べる）。

## Approach

- 要件の段で SSP の MCP で同じ場面（窓の知らせに当たる状態で同じ番号の最初の `\b[n]`）を測り、ukadoc の記述と合わせて方針の候補を出し、開発者の裁定を受ける。
- 1 を選んだ場合: `apply_balloon` が `note_stage` の記録した面と比べ、同じなら Changed を返さない（停止の記録も出さない）。2 を選んだ場合: コードは変えず、テストと §8 の記録だけを足す。

## Scope
- **In**: `state.rs` の `apply_balloon` と `note_stage` の関係、`actor.rs` の `\b` の経路、決定論のテスト、§8 の記録。
- **Out**: 窓の知らせそのものの形（`StageNote`・`StageFace`）・一番上と部品の 3 語の後始末（`seriko-trigger-lottery-gaps` で決めた）・シェルの `\s` の扱い。

## Boundary Candidates
- バルーンの面の「今の番号」をどこから引くか（`\b` の記録と窓の知らせの記録の合わせ方）。

## Out of Boundary
- 窓の知らせの面の変化を面の切り替えとして扱う決め（`seriko-trigger-lottery-gaps` の D8）を変えること。

## Upstream / Downstream
- **Upstream**: `seriko-trigger-lottery-gaps`（`StageFace`・`on_surface_changed` の停止の記録）。
- **Downstream**: なし。

## Existing Spec Touchpoints
- **Extends**: なし（新しい spec）。
- **Adjacent**: `seriko-interval-combinations`・`seriko-script-triggers`（同じ seriko の crate。触るファイルが重なるなら同じウェーブに置かない）。

## Constraints
- 「イベントを投げ、台本が返ったら再生する」仕組みを壊さず、既定の動作を変える案は推奨にしない（変えるなら裁定で）。
- 規模は S（2〜4 タスク）の見込み。

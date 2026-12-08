# Brief: log-history-byte-cap

## Problem
MCP の `get_log` が読む記録の履歴（`crates/areka-session/src/log_history.rs` の `History`）は、種類ごとの件数と本文の字数でしか上限を持たない。`label`・`name` には長さの上限が無く、バイトの合計の上限も無い。常駐する areka で、長い本文や長い名前の記録が続くと、履歴だけで private のヒープの底の約 3 割（約 79 MB）まで膨らみうる。

## Current State
- 種類は 5 つ。種類ごとに `PER_KIND_CAP = 1000` 件まで持ち、満ちたら古い順に 1 件ずつ捨てる（`History::push`）。
- 本文は `draft` が `BODY_CAP_CHARS = 4096` 字で切る（印 15 字を足す）。`label`・`name` は切らずにそのまま写す。
- 本文の上限だけで数えても、コードが許す最大は 5 種類 × 1,000 件 × (16,399 ＋ 112) バイト ＝ 約 78.7 MB。これは `idle-memory-growth` の走りの private の底（246.4 MB）の約 32 % で、底の 10 % を超える。`label`・`name` を入れると、厳密にはバイトの上限そのものが無い。
- 待機の増えの元ではない。待機では Script の列だけが約 0.48 KB/トークで伸び、約 6.2 時間で 1,000 件に届いて止まる（観測の平均で満ちても約 0.6 MB）。
- 根拠は `.kiro/specs/completed/idle-memory-growth/results/record.md` の「溜まりの分けと枝の決め（タスク 4.4）」の A-2 の行と、10 % の決まりの当て方。

## Desired Outcome
- 記録の履歴が、件数と字数に加えて、バイトの合計でも上限を持つ。どんな記録が続いても、履歴の大きさがその上限を超えない。
- 上限に届いたときの捨て方（古い順）と、`get_log` の `since_id` の続きの読み方が、今と同じ意味を保つ。
- 決定論テストで、長い本文・長い `label`・長い `name` の記録を積み続けても上限を超えないことを固定する。

## Approach
`History` にバイトの合計を数える欄を足し、`push` で上限を超える間は古い順に捨てる。`label`・`name` にも長さの上限を設けるかどうか（切る印の付け方を含む）は、要件の段で決める。上限の値（種類ごとか全体か・何 MB か）も要件の段で決める。

## Scope
- **In**: `log_history.rs` のバイトの上限、`label`・`name` の扱い、兄弟のテスト、`get_log` の答えの意味が変わらないことの確かめ。
- **Out**: 記録の種類や、記録を積む側（tracing の層）の変更。`UNKEPT_TARGETS` の件（`audit-app-leftovers` が持つ）。

## Boundary Candidates
- 履歴の集まり（`History`）の上限と捨て方
- 記録 1 件を作る `draft` の切り方

## Out of Boundary
- `get_log` のツールの入出力の形（`crates/areka/src/mcp/get_log.rs`）
- 待機のメモリの増えの調べ（`idle-memory-growth`）

## Upstream / Downstream
- **Upstream**: `areka-P0-mcp-log-history`（完了済み・今の履歴の形）
- **Downstream**: `mcp-user-response`（同じ型の履歴を手本にする。バイトの上限も手本として引き継ぐ）

## Existing Spec Touchpoints
- **Extends**: なし（新しい spec）
- **Adjacent**: `audit-app-leftovers`（同じファイルの `UNKEPT_TARGETS`・`snapshot` の順のテストを持つ。同じウェーブに置くなら直列）、`clippy-199-lints`（`log_history.rs` に lint の直しがある）

## Constraints
- 区分 B（バグ）・v0.2.0（リリースの前に必ず終える・最優先＝2026-12-07 開発者）・`windows-rs-migration` より前に着地させる・規模 S。
- 捨てた件で `get_log` が黙って欠けないよう、今の通し番号の決まりを保つ。

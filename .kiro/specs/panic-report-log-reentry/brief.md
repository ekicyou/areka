# Brief: panic-report-log-reentry

> `windows-rs-boundary-prep` の完了の棚卸で起票（`/kiro-discovery`）。起票の例外＝「直し方が複数あり、開発者の裁定が要る」。

## Problem

本体が落ちたとき、開発者と利用者が落ちた理由を知る手がかりは panic の知らせ（error の記録と `%TEMP%` のファイル）である。ところが、記録の層そのものの中で panic が起きると、知らせの `error!` が同じ層へ入り直す。層が錠を持ったまま panic していれば、そこで固まるか、二重の panic でプロセスが知らせを出し切らずに落ちるおそれがある。

## Current State

- 本体の panic の受け手は `crates/areka/src/panic_report.rs` の `install()` が据える。受け手は知らせのファイルを `create_new` で先に書き、その後に `tracing::error!(event = "panic", …)` を出し、最後に前の受け手を呼ぶ（`record_panic`）。
- ファイルを先に書くので、固まってもファイルの知らせは残る。この危険は `windows-rs-boundary-prep` の設計（design.md「panic の知らせ」・Error Handling）で「残る危険」として受け入れて着地した。
- 記録の層は areka-session の `log_history`（MCP の `get_log` の控え）ほか、グローバルの既定の購読者に積まれた層である。tracing-core は、グローバルの既定の購読者だけのとき（スコープの購読者が無いとき）は再入の守りを通らない速い道で配る。そのため、層の中の panic から出た `error!` は同じ層の `on_event` へもう一度入る。
- 層の中で `std::sync::Mutex` を持ったまま panic すると、同じスレッドからの 2 度目の `lock()` は固まるか panic する（標準ライブラリは振る舞いを定めていない）。

## Desired Outcome

- 記録の層の中で panic が起きても、panic の受け手は固まらず、知らせのファイルを残し、前の受け手（既定の panic の出力と巻き戻し）まで進む。
- 層の外で起きたふつうの panic では、今と同じく `event="panic"` の `error!` が記録と `get_log` の控えに残る。
- 層の中の panic を決定論のテストで再現し、固まらないことを固定する。

## Approach

直し方は複数ある。要件の議題で開発者が選ぶ。

1. 記録の層がスレッドローカルの「層の中」の印を立て、受け手はその印が立っていれば `error!` を省く（ファイルだけ残す）。
2. 受け手は `error!` を出さず、記録の用事を別のスレッドへ渡して待たない。
3. 層の中の錠を `try_lock` にし、取れなければその記録を捨てる（`windows-rs-boundary-prep` の COM の受け手と同じ形）。

推奨は 1。触る所が受け手と層の入口に限られ、ふつうの panic の記録は今のまま残る。

## Scope
- **In**: 本体の panic の受け手（`crates/areka/src/panic_report.rs`）と、グローバルの既定の購読者に積まれた記録の層（areka-session の `log_history` ほか、本体が据える層）の入口。決定論のテスト。
- **Out**: 知らせのファイルの名前・中身の形（`windows-rs-boundary-prep` で決めたもの）。巻き戻し・終了コード（`panic = 'unwind'` のまま）。

## Boundary Candidates
- panic の受け手の判断（`error!` を出すか省くか）
- 記録の層の入口の印（または錠の取り方）

## Out of Boundary
- 記録の層の働き（控えの件数・宛先の表 `UNKEPT_TARGETS`・`get_log`）を変えること
- wintf の例や pilot の panic の扱い

## Upstream / Downstream
- **Upstream**: ✅ `windows-rs-boundary-prep`（panic の知らせを置いた）
- **Downstream**: 無し

## Existing Spec Touchpoints
- **Extends**: 無し（`windows-rs-boundary-prep` は着地済み）
- **Adjacent**: `audit-app-leftovers`（`log_history` のテストに触る。ただし「本番の振る舞いは変えない」spec なので、本番の振る舞いを変えるこの件は畳まない）・`windows-rs-migration`（本体の `main.rs` と `Cargo.lock` に触る。触る所は重ならない）

## Constraints
- 依存のクレートを足さない。
- 記録の失敗を黙って捨てない（ファイルの知らせは必ず残す）。
- 優先度の区分: B（バグ・致命でないので次の版）。

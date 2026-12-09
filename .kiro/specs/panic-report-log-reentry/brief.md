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

## 2026-12-07 棚卸51の再測定（main 92e740f6）

- **前提の変化**: 起票と同じ main で、起票の後の変化は無い。起票の測りを確かめ直した: 受け手 `crates/areka/src/panic_report.rs`（128 行）は std だけで `windows` を使わない（human-panic は外れた）。層は `crates/areka-session/src/log_history.rs`（583 行）の `init` が据える 3 つ（標準出力の `fmt` の層・履歴の層 `HistoryLayer`・写しの層 `CaptureLayer`）で、グローバルの既定の購読者だけ＝再入の守りを通らない、は合っている。
- **今の層の錠**: どの錠も中で tracing のマクロも本文の組み立ても走らせず、錠の中の仕事は `History::push`・写しの窓の `Vec::push` と窓の確かめだけ。錠を持ったまま panic する道は今は確保の失敗くらい（それは panic でなく abort）。今のコードで起きうる主な害は「層の中・錠の外の panic → 受け手の `error!` が同じ層へ入り直して同じ所でもう一度 panic → 受け手の中の panic でプロセスが止まり、前の受け手（既定の出力）まで進まない」の方（ファイルは先に書くので残る）。要件では固まらないことと、この二重の panic の両方を受け入れの条件にする。決定論のテストはテストだけの panic する層を積んで再現する（本物の層に panic の道を作らない）。
- **触るファイル**: `crates/areka/src/panic_report.rs`・`crates/areka/src/panic_report_tests.rs`（132 行）。案 1・案 3 なら `crates/areka-session/src/log_history.rs` と兄弟のテストも。
- **規模**: S（4〜6）。
- **先に要るもの**: 無し（✅ `windows-rs-boundary-prep`）。ファイルの重なり: 案 1・案 3 は `log_history.rs` を `windows-rs-migration`（`GetLocalTime` の 3 か所）・`log-history-byte-cap`・`audit-app-leftovers`・`clippy-199-lints` と分け合う。
- **優先度の区分**: B（バグ・落ちたときの知らせを出し切れない）。
- **要件定義のモデル**: Opus（新しい境界も並行の保証の設計も無い・受け手と層の入口の小さな直し）。
- **分割の案**: なし。畳む候補: 案 1・案 3 を選ぶなら、版に縛らないバグ `log-history-byte-cap`（S・同じ `log_history.rs`）を本 spec へ畳める（合わせて 8〜11）。案 2 なら畳まない。
- **見つけた穴・古くなった記述**: なし。
- **v0.2.0 の間の割り込み**: 案 2 なら可（`panic_report.rs` とテストだけ・`windows` を使わない）。推奨の案 1 と案 3 は不可（`log_history.rs` が `windows-rs-migration` の触るファイル）。案が要件の議題で決まるまでは席を空けておく。

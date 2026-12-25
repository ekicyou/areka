# Design Document: audit-app-leftovers

## Overview

本 spec は、本体の見直し 3 本が残した取り残しを直す。読むのは、テストの失敗やログを読む開発者と、本体のテストを書くセッションである。

直すのは、文字列 67 行、テストの確かめ 7 か所、写し 4 種、取り込み 2 行、説明 2 か所で、足すテストは 6 本である。新しいファイルと新しい依存は無い。利用者から見える動きは変わらない。

- 対象のソースは `main` `e501787`（2026-12-23）で、`996f126f3`（2026-12-25）と突き合わせて行番号を直した。行番号は動くので、最初のタスクで数え直す。
- この環境は Linux で、対象のクレートは組み立てられない。走らせて確かめていない事柄は「確かめていない前提」の表に、外れたときの直し方と一緒に書く。

### Goals

- 件 1 の 13 ファイルで、失敗の文と記録の文に作業文書の番号が 0 行になる。
- フォールバックの起動の記録、`snapshot` の並び、実行系を降ろすのに失敗したときの記録を、テストが見張る。
- 降ろす所の測りと記録、可視性の行の取り出し、`event` の絞り込みが、それぞれ共有の関数 1 つにそろう。

### Non-Goals

- 要件の Out of scope に挙げた場所（件 1 の表に無い番号、wintf と emo-present の `code_only`、`areka-session` のテストの `event` の絞り込み）。
- 対象の 13 ファイルのコメントに残る「本仕様」などの語。要件 1 が扱うのは文字列だけである。

## Boundary Commitments

### This Spec Owns

- 件 1 の 13 ファイルの、文字列の中の番号。
- ゴーストと実行系を降ろすときの測りと記録の部品 `shut_down_timed`・`DownTarget`。
- 文に語を含む記録を全部返す共有の関数 `log_capture_kit::events_containing` と、可視性の行の目印 `LINE_TAG`。
- 足すテスト 6 本（「Testing Strategy」の T1〜T6）。

### Out of Boundary

- `take_down` と `rebuild_runtime_in_place` の、測りと記録のほかの手順。関数の名と引数も変えない。
- `rebuild_runtime_in_place` の終わりに在る 3 つ目の `ghost_switch_down_failed`（`ghost_session_runtime.rs` 209〜216 行目）。所要時間を測らず `ms` の欄も持たないので、部品に寄せると記録が変わる。
- ログの履歴の規則（`log_history.rs` の `RULES`）。

### Allowed Dependencies

- `log-capture-kit` は、今までどおり `[dev-dependencies]` からだけ引く。`Cargo.toml` はどれも変えない。
- `areka-session` の `ghost_switch` から `ghost_session` への取り込みは、今も在る向きである。逆向きは足さない。

### Revalidation Triggers

- `take_down` か `rebuild_runtime_in_place` を触る spec は、部品の呼び出しの前後に自分の手順を足す。`property-catalog-lists` は `take_down` の終わりに `settle` を足すので、部品の呼び出しの後に置けばよい。
- `DownTarget` の文か件数を変えるときは、T3・T4 と、`ghost_switch_down_ms` を名で引く 7 本のテストを見直す。
- `ghost_session_runtime.rs` のモジュールの道を変えるときは、`RULES` と T4 の出所の判定を見直す。

## Architecture

今の作りを変えず、同じ中身を既に在るファイルの 1 か所へ寄せる。決めたことは 3 つある。

| 決めたこと | 選んだ形 | 選ばなかった形と理由 |
|---|---|---|
| 降ろす所の部品の置き場 | `ghost_session_runtime.rs` に関数を 1 つ足し、`ghost_switch_boot.rs` から呼ぶ | 新しいファイルに置くと、2 か所とも記録の出所が変わり、要件 4.2（変わってよいのは片方だけ）に反する。`areka_session` の直下に置くと、情報の段の記録が履歴に残らない。マクロは、このクレートの本番のコードに前例が無い |
| 可視性の行の取り出し | `log-capture-kit` に「文に語を含む記録を全部返す」関数を足し、3 つの写しを消す | `areka-runtime` の `test-support` の口に `CapturedEvent` を出すと、`log-capture-kit` が `[dependencies]` に要り、見張りのテストが赤になる |
| 手元の関数の扱い | 共有の関数と中身が同じものは消し、呼び手を替える。欄の取り出しなど自分の働きを持つものは残し、中の絞り込みだけ替える | 手元の関数を薄い包みで残すと、名の違う写しが残る |

**出所の変わり方**: `take_down` の側だけが `areka_session::ghost_switch::boot` から `areka_session::ghost_session::ghost_session_runtime` に変わる。`RULES` はどちらの下も「状態」に振り分けるので、履歴の種別は変わらない。ログの絞りの既定は `info` で出所を見ない。古い出所の名を引く所は、`crates/`・`tools/`・`doc/` を検索して 0 件だった。変わって見えるのは、標準出力とログのファイルに出る出所の字だけである。

**使うもの**: Rust 2024、`tracing`、`bevy_ecs`。版は今のまま。

## File Structure Plan

新しいファイルは無い。行数の増えるファイルは、どれも 1,000 行の上限に届かない。

### Modified Files

**本番のコード**

- `crates/areka-session/src/ghost_session_runtime.rs`（222 行 → 約 265） — `DownTarget` と `shut_down_timed` を足し、`rebuild_runtime_in_place` の 128〜148 行目を呼び出しに替える。`use std::time::Instant` は部品が使うので残る。
- `crates/areka-session/src/ghost_session.rs`（765） — 38 行目の近くに `pub(crate) use ghost_session_runtime::{DownTarget, shut_down_timed};` を足す。
- `crates/areka-session/src/ghost_switch_boot.rs`（469） — `take_down` の 318〜337 行目を呼び出しに替え、上の 2 つを取り込む。
- `crates/areka-session/src/ghost_switch.rs`（260） — 15 行目の `use std::time::Instant` を消す（使うのは `take_down` だけだった）。48 行目を `use areka_runtime::change_cue::ChangeRequestRaw;` に替え、`areka_placement::seat` と `areka_runtime::frame` の取り込みの間に置く（書式の検査の並び順）。
- `crates/areka-session/src/runtime_boot.rs` — 22 行目を消し、28 行目を `use areka_runtime::change_cue::{ChangeCueSink, ChangeRequestRaw};` に替える。
- `crates/areka-runtime/src/frame/drain_resnap.rs`（976）・`drain_resnap_defer.rs` — 記録の文だけ。

**テストの道具**

- `crates/log-capture-kit/src/expect.rs`・`src/expect_tests.rs` — `events_containing` とその自己テスト。
- `crates/log-capture-kit/src/lib.rs` — `pub use expect::{ExpectField, events_containing, expect_one};` と、説明「そのほかの窓口」の 1 行。
- `crates/areka-runtime/src/balloon_visibility_phase_test_support.rs`（69） — `visibility_lines` を消し、`LINE_TAG` を置く。
- `crates/areka-session/src/ghost_switch_test_support.rs`（909 → 約 921） — `script_without_unload` を `ghost_switch_between_tests.rs` から移す。このファイルは `test-support` でも組まれるので、`#[cfg(test)] pub(crate) fn` にする（付けないと使っていない関数の警告が出る）。

**テスト**

- `crates/areka-session/src/ghost_session_runtime_tests.rs`（240 → 約 340） — T3・T4。
- `crates/areka-session/src/boot_log_ghost_tests.rs`（81 → 約 160） — T1・T2。
- `crates/areka-session/src/log_history_convention_tests.rs`（382 → 約 405） — T5。
- `crates/areka-session/src/ghost_switch_between_tests.rs` — `script_without_unload` の取り込み。移した関数だけが使っていた 6 行目の `ScriptedShioriBackend`・`ScriptedShioriBackendBuilder` の取り込みは消す。
- `crates/areka-runtime/src/balloon_visibility_phase_tests.rs`・`balloon_visibility_phase_log_tests.rs` — 可視性の行の取り出し。
- `crates/areka/src/runtime_tests/` の `frame_visibility_integration_tests.rs`・`frame_shell_box_integration_tests.rs`・`balloon_visibility_phase_notice_tests.rs` — 可視性の行の取り出し。1 つ目は使っていない `BalloonWiring` も消す。3 つ目は、`notice_lines` だけが使っていた 25 行目の `CapturedEvent` の取り込みも消す。
- 件 1 の残りの 9 ファイル（C1 の表）、件 3 の 5 ファイル（C3）、件 4 の `event` の 28 ファイル（C6 の表）、件 6 の 2 ファイル（C8）。

**文書**

- `.kiro/steering/structure.md` — 513 行目あたりの `expect.rs` の中身の説明に `events_containing` を足す（実装の最後のタスクで行う）。

`with_default_guard_test.rs` は 987 行である。直すのは文字列の中だけなので、行は増やさない。

## Requirements Traceability

| 要件 | 実現するもの |
|---|---|
| 1.1, 1.2, 1.3, 1.4, 1.5 | C1 |
| 2.1 | C2・T1 |
| 2.2 | C2・T2 |
| 2.3, 2.4, 2.5 | C2・T5 |
| 3.1, 3.2, 3.3 | C3 |
| 4.1, 4.2 | C4・T3・T4 |
| 4.3 | C5（`BalloonWiring`） |
| 4.4 | C5（`events_containing`・`LINE_TAG`）・T6 |
| 4.5, 4.6, 4.8 | C6 |
| 4.7 | 変えない。`zorder_branch_coverage_test_support.rs` は今も共有の `code_only` を呼ぶ |
| 5.1, 5.2 | C7 |
| 6.1, 6.2 | C8 |
| 7.1, 7.2, 7.3 | C4・「Testing Strategy」の確かめ |

## Components and Interfaces

### C1 文字列から番号を消す（要件 1）

コメントは直さない。次の決まりを、67 行のうち 58 行に当てる。`…` は番号である。

| 形 | 直し方 | 当たる行 |
|---|---|---|
| 括弧の中が番号だけ「（要件 …）」「（Requirement …）」「（Req…）」「（`<spec の名>` …）」 | 括弧ごと消す | 下の 2 行と次の表に無い、残りの全部 |
| 番号が括弧の終わりに在る「（理由・…）」 | 直前の「・」から番号の終わりまでを消す | `placement_prepare_tests.rs` 287（「・2.11 違反」ごと）、`frame_shell_box_align_tests.rs` 425・444、`drain_resnap_defer.rs` 40、`drain_resnap.rs` 763・778・798 |
| 番号が括弧の初めに在る「（…・理由）」 | 番号から「・」までを消す | `drain_resnap.rs` 467・597 |

括弧の中が「・」で区切れない 3 行は、結果を決めておく。

| 行 | 直した後 |
|---|---|
| `sample_path_guard_test.rs` 637 | `検体名を引数で渡す形に当たっている（正規の使い方）` |
| `sample_path_guard_test.rs` 817 | `（載ると窓口 crate が配布物の依存へ入る）:\n{}` |
| `frame_visibility_integration_tests.rs` 157 | `…バルーンは不可視のまま（全 scope 適用）` |

記録の文 7 行の直した後は次のとおり。テストが引く字面（「chain_finalize: 実表示寸で連鎖を再解決」「chain_finalize: 初期配置を確定」「記憶から戻した組の判断」と、`frame_diag_route_tests.rs` が引く「resnap:」）は、どれも残る。

| 行 | 直した後 |
|---|---|
| `drain_resnap_defer.rs` 40 | `chain_finalize: 初期配置の確定が続けて見送られている（隣接が崩れたままの可能性）` |
| `drain_resnap.rs` 467 | `resnap: 非正寸のため skip（二重防波堤）` |
| 587 | `resnap: 物理寸の i32 変換に失敗 → skip` |
| 597 | `resnap: 物理寸が 0 → skip（try_from(0)=Ok を明示的に弾く）` |
| 763 | `chain_finalize: 記憶から戻した組の判断を下した（覚えた印で今の幅に隣り合わせる）` |
| 778 | `chain_finalize: 実表示寸で連鎖を再解決（初期配置の確定）` |
| 798 | `chain_finalize: 初期配置を確定（以後のサーフェス切替では駆動しない）` |

言い直す 9 行は次のとおり。番号の指す先は、`completed/areka-P0-test-cage-determinism` の要件 1.1・1.6・3.4・10.1・10.4・12.2・12.7 と、`completed/areka-P0-shell-balloon` の要件 5.5 で読んだ。

| 行 | 直した後（文字列の全体か、変わる行） |
|---|---|
| `frame_shell_box_align_tests.rs` 502 | `そのスコープの普通のバルーンの今の面の番号（切り替えていないので 0）で 1 度だけ載る` |
| `file_length_guard_test.rs` 65 | `この見張りを置く前から超過している本番の隣の兄弟テストファイル。見張りは新しい超過だけを止め、既存のファイルの分割は受け持たない` |
| `temp_path_guard_test.rs` 203 | `互いの一時ファイルを奪い合って落ちる。\`（番号だけを消すと「（裁定の背景）」が残り、何の裁定か分からない。理由は前の文が述べている） |
| `temp_path_guard_test.rs` 512〜513 | `コメント中の語を拾っている。コメント中の語で判定が反転する事故が実際に起きたので、\`<br>`走査は必ずコメント除去を通すこと` |
| `temp_path_guard_test.rs` 571 | `⒜ 見張りが自分自身を違反として拾い ⒝ 一時パスを組み立てるファイルを grep で数えた実測の母数が黙って動く\` |
| `with_default_guard_test.rs` 141 | `共有機構へ寄せると較正が空振りになり、硬化が要ることの裏づけが無くなる`（140 行目は「（要件 3.4-b）」だけ消す） |
| `with_default_guard_test.rs` 198 | `既定 API では原理的に捕まらない。そのために既定と区別して設けた別の API の利用` |
| `with_default_guard_test.rs` 374 | `共有機構の定義箇所が動いている。ログ捕捉の硬化機構の定義はワークスペースで 1 箇所に保つ決まりである` |
| `workspace_scan_test.rs` 259 | `1 ファイル 1,000 行は structure.md の Unit Tests の節が名指しした値` |

**数え方**: 次の正規表現で 13 ファイルを引き、`//` で始まる行を除く。直す前は 67 行（この環境で確かめた）、直した後は 0 行になる。

```text
要件 ?[0-9]|Req(uirement)? ?[0-9]|areka-P0-|本仕様|[^0-9][0-9]\.[0-9]+ (違反|の)|audit-[a-z-]+ #|actor-thread-log-capture
```

**直す前の確かめ**: 直す文の頭 12 字ほどを `crates/`・`tools/`・`doc/` で引き、自分の行のほかに当たれば、その字面を残す（1.5）。

### C2 記録の中身と並びのテスト（要件 2）

本番のコードは変えない。組み立てと判定は「Testing Strategy」の T1・T2・T5 に書く。

### C3 起動中の印（要件 3）

7 か所の `let _ = seed_session_mark(…);` を `seed_session_mark(…).expect("起動中の印を書けない");` に替える。失敗すると、この文と `PersistFailure` の中身がテストの出力に出る。

場所: `session_end_deadline_tests.rs` 83、`session_mark_tests.rs` 130、`main_session_mark_fallback_tests.rs` 219、`main_session_mark_tests.rs` 584、`ghost_session_switch_memory_tests.rs` 125・270・307。

終わりに `rg 'let _ = .*seed_session_mark' crates` が 0 行であることを確かめる（3.3）。

### C4 降ろす所の部品（要件 4.1・4.2）

`ghost_session_runtime.rs` に置く。モジュールの説明にも 1 行足す。

```rust
/// 降ろす相手。記録の文と、失敗のときも所要を残すかが違う。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DownTarget {
    /// ゴースト全体（失敗したら失敗の記録だけを残す）。
    Ghost,
    /// 実行系だけ（失敗しても、続けて所要の記録を残す）。
    Runtime,
}

/// 降ろす処理を走らせ、所要を測って記録する。失敗の理由は降ろす処理が記録済みで、戻す先も無いので返さない。
pub(crate) fn shut_down_timed<E>(
    world: &World,
    seat: GhostSeatId,
    target: DownTarget,
    shutdown: impl FnOnce() -> Result<(), E>,
) {
    let started = Instant::now();
    let result = shutdown();
    let ms = started.elapsed().as_millis() as u64;
    let (failed, done) = match target {
        DownTarget::Ghost => (
            "ゴーストを降ろすのに失敗した——戻す先が無いので切替を続ける",
            "ゴーストを降ろした",
        ),
        DownTarget::Runtime => (
            "実行系を降ろすのに失敗した——戻す先が無いので組み直しを続ける",
            "実行系を降ろした",
        ),
    };
    if result.is_err() {
        tracing::error!(
            event = "ghost_switch_down_failed",
            seat = %seat,
            ghost = seat_ghost_name(world, seat),
            ms,
            "{failed}"
        );
        if target == DownTarget::Ghost {
            return;
        }
    }
    tracing::info!(
        event = "ghost_switch_down_ms",
        seat = %seat,
        ghost = seat_ghost_name(world, seat),
        ms,
        "{done}"
    );
}
```

呼び手は次の形になる。`take_down` の `drain_notices_on_remove` は、今と同じく測りの前に呼ぶ。

```rust
// take_down の終わり
session.drain_notices_on_remove(seat);
shut_down_timed(world, seat, DownTarget::Ghost, || session.shutdown(CloseReason::System));

// rebuild_runtime_in_place
if let Some(old) = old {
    shut_down_timed(world, seat, DownTarget::Runtime, || old.shutdown(CloseReason::System));
}
```

`rebuild_runtime_in_place` では、この呼び出しのすぐ後に `drop_stopped_flow_moves`（止めた実行系が残した位置の指令を捨てる手順）が続く。部品に入れず、今の位置に残す。

残す記録は、直す前と次の表のとおり同じである。

| 相手 | 降ろせた | 失敗した |
|---|---|---|
| `Ghost` | `info` `ghost_switch_down_ms` 1 件 | `error` `ghost_switch_down_failed` 1 件 |
| `Runtime` | `info` `ghost_switch_down_ms` 1 件 | `error` `ghost_switch_down_failed` 1 件、続けて `info` `ghost_switch_down_ms` 1 件 |

T3 は部品を作る前に書き、今のコードで緑になることを見てから部品へ替える。

### C5 可視性の試験台（要件 4.3・4.4）

`log-capture-kit` の `expect.rs` に足し、`expect_one` の絞り込みもこれを呼ぶ形にする。

```rust
/// メッセージに `needle` を含むイベントを、届いた順に全部返す（0 件なら空）。
pub fn events_containing<'a>(events: &'a [CapturedEvent], needle: &str) -> Vec<&'a CapturedEvent>
```

目印の字は `balloon_visibility_phase_test_support.rs` に 1 つ置く。型を受け渡さない文字列なので、`test-support` の口に出せる。

```rust
/// 可視性の相と待ち時間の設定が、自分の記録の文の頭に付ける目印。
pub const LINE_TAG: &str = "[balloon-visibility]";
```

3 つの写し（`areka-runtime` の `visibility_lines`、本体の `visibility_lines`・`notice_lines`）を消し、呼び手はすべて `events_containing(events, LINE_TAG)` にする。本体からの道は `areka_runtime::balloon_visibility::phase::test_support::LINE_TAG` である。これで、取り出す関数は `events_containing` の 1 つだけになる。包みの関数は残さない。`explicit_lines` と `show_transitions` は、取り出した後に別の条件で絞る関数なので残す。`expect_one(&events, "[balloon-visibility]")` のような、行の数を求めるほかの所は触らない。

`gpu_frame_world` からは、61 行目と 29 行目の取り込みを消す。49〜50 行目の説明は、残る `BalloonHover` の理由に書き直す。

```rust
/// 滞在の記録（`BalloonHover`）も置く。無いと「抑止なし」へ倒れる誤りのログが観測窓へ混ざる。
```

### C6 `event` の絞り込み（要件 4.5・4.6・4.8）

使うのは `crate::session_tests` の `events_named(events, 名)` と `count(events, 名, 段)` である。`E` は `events_named(…)` を表す。パスは `crates/areka/src/` の下である。

| 形 | 替え方 | 所（39） |
|---|---|---|
| 中身が同じ手元の関数 | 関数を消し、呼び手を `events_named` に替える | `install/startup_call_tests.rs` 49、`menu/reactor_show_poll_tests.rs` 109、`menu/readme_load_tests.rs` 69、`menu/readme_window_tests.rs` 19、`menu/shortcut_tests.rs` 98、`menu/update_frame_tests.rs` 113、`runtime_tests/frame/status_report_tests.rs` 31 |
| 段を見ない手元の件数の関数 | 関数を消し、呼び手を `E.len()` に替える | `menu/reset_pos_frame_tests.rs` 23、`runtime_tests/frame_scale_notice_integration_tests.rs` 140 |
| 絞って集める・絞ってから欄を取る | `E`、または `E.into_iter()` の後に今の `filter`・`map` を続ける。段の条件は後ろの `filter` に残す | `main_session_mark_fallback_tests.rs` 120・188・193、`mcp/ghost_swap_tests.rs` 52、`menu/call_ghost_frame_tests.rs` 208・287、`menu/info_frame_tests.rs` 70・76、`menu/reactor_show_tests.rs` 270、`menu/reset_balloon_pos_frame_tests.rs` 118、`menu/reset_pos_frame_tests.rs` 30、`menu/settings_frame_tests.rs` 68、`runtime_tests/frame/switch_finish_face_tests.rs` 97、`runtime_tests/frame/switch_tests.rs` 516、`runtime_tests/frame_balloon_timeout_notice_e2e_tests.rs` 194、`session_tests/shell_balloon_switch_session_tests.rs` 29、`session_tests/shell_balloon_switch_tests.rs` 502 |
| 絞って数える | `E.len()` | `menu/ghost_frame_tests.rs` 311、`menu/install_frame_tests.rs` 100、`menu/shell_frame_tests.rs` 193 |
| 段も見て数える | `count(…, 段)` | `mcp/named_scope_gpu_tests.rs` 238、`menu/runtime_guide_tests.rs` 75 |
| 在るか（`any`） | `!E.is_empty()`。無いことを見る所は `E.is_empty()`。ほかの欄も見る所は `E.iter().any(残りの条件)` | `mcp/resolve_seats_tests.rs` 104・116、`menu/info_frame_tests.rs` 172・180・193、`menu/reactor_show_tests.rs` 298 |
| 最初の 1 件（`find`） | `E.first()` | `runtime_tests/frame/switch_finish_tests.rs` 585 |
| 全部が満たすか（`all`） | `E.iter().all(…)` | `runtime_tests/frame_scale_notice_integration_tests.rs` 294 |

- 残す 3 か所: `roots/edit_tests.rs` 416・430（記録の型が違う）、`install/desk_overwrite_tests.rs` 159（順番を求める）。
- `frame_balloon_timeout_notice_e2e_tests.rs` 194 は、今は引用符つきの値と比べる。`event` は文字列で渡されるので、`events_named` でも同じ行に当たる。
- 判定の値と文は変えない（4.8）。使わなくなった `CapturedEvent` などの取り込みは消す。

### C7 要求の型の取り込み（要件 5）

「File Structure Plan」の `ghost_switch.rs` と `runtime_boot.rs` の 2 行で済む。子のモジュール（`ghost_switch_entry.rs`・`ghost_switch_tests.rs`）は `use super::*` で取るので、`pub(crate)` を外しても見える。

### C8 テストの説明（要件 6）

- `boot_resolve_tests.rs` 3〜4 行目: 「バルーン 7 分岐（argv／記憶／同梱／唯一／既定／無作為／0）」を「バルーンの 8 分岐のうち descript を除く 7 分岐（argv／記憶／同梱／唯一／既定／無作為／0。descript の分岐は `boot_resolve_balloon_tests.rs`）」にする。
- 同じファイルの 236 行目: 見出しを「バルーンの descript を除く 7 分岐」にする。
- `boot_config_option_tests.rs` 68 行目: ``/// オプションなしの答え: 引数なしは印が在れば既定、位置の引数は `Argv` で印を読まない。`` にする。

## Testing Strategy

### 足すテスト

| # | ファイルとテストの名 | 要件 | 赤にする手（1 本ずつ当てて、戻す） |
|---|---|---|---|
| T1 | `boot_log_ghost_tests.rs` `wired_off_fallback_is_recorded_without_a_seat` | 2.1 | `ghost_session.rs` 530 行目の `info!` を `warn!` にする。別に、`ghost` を `"x"` にする |
| T2 | 同 `failed_fallback_records_the_reason_from_the_input` | 2.2 | `error = %err` を消す。別に、`error!` を `warn!` にする |
| T3 | `ghost_session_runtime_tests.rs` `failed_down_of_the_old_runtime_leaves_both_records` | 4.2 | 部品の `return` の条件を外し、`Runtime` でも失敗で戻るようにする |
| T4 | 同 `down_records_differ_only_by_target_and_result` | 4.1, 4.2 | 2 つの相手の文を入れ替える。別に、部品を `areka_session` の直下のモジュールへ移す |
| T5 | `log_history_convention_tests.rs` `a_snapshot_returns_records_oldest_first` | 2.3, 2.4, 2.5 | `snapshot` の `shared.iter()` を `shared.iter().rev()` にする |
| T6 | `log-capture-kit/src/expect_tests.rs` `含むものだけを届いた順に全部返す` | 4.4 | `events_containing` に `.take(1)` を足す |

**T1**（結線は成り立たず、フォールバックの起動が成功する）
- 組み立て: `SwitchRig::new(vec![("A", FakeShiori::BalloonMissing)])` を作り、`capture(|| rig.boot("A"))` で記録を取る。その後 `rig.shutdown()` で降ろす。
- 取り出し: `event` 欄が `fallback_boot_` で始まる記録を全部取る。T2 と共有の手元の関数 `fallback_records` にする。
- 判定: ちょうど 1 件。`event` は `fallback_boot_wired_off`、段は `INFO`、`field("seat")` は `None`、`field_str("ghost")` は `Some("")`。

**T2**（起点は在り、シェルのフォルダが無い）
- 組み立て: `SwitchRig::new(vec![("C", FakeShiori::ConnectFail)])` を作る。`rig.root.ghost_dir("C")` の下の `ghost/master/descript.txt` に `charset,UTF-8`・`name,C` の 2 行を書く。`shell` は作らない。`capture(|| rig.boot("C"))` で記録を取る。
- 判定: `fallback_records` がちょうど 1 件。`event` は `fallback_boot_failed`、段は `ERROR`、`seat` と `ghost` は T1 と同じ。
- 理由の欄: `field("error")` が、`GhostBootError::Mount(MountError::ShellDirMissing { expected: rig.root.ghost_dir("C").join("shell").join("master") }).to_string()` と等しい。

**T3**（本物の失敗の道。部品を作る前に書く）
- 組み立て: `SwitchRig` に A だけを置き、台本は 1 回目が `script_without_unload()`、2 回目からが `standard_script(r"\0A\e").get("username", Ok(None))` を返す閉包にする（回数は `Cell<usize>` で数える）。`plant_boot_record`・`boot`・`wait_steady` の順は `running_a` と同じ。
- 走らせる: `capture(|| rebuild_runtime_in_place(&mut rig.world, GhostSeatId::FIRST, "A"))`。
- 判定: `event` が `ghost_switch_down_failed` か `ghost_switch_down_ms` の記録を届いた順に取り、（`event`・段・文）の列が C4 の表の `Runtime`・失敗の 2 件と一致する。答えは `RuntimeRebuild::Rebuilt`。最後に `rig.shutdown()` が真。

**T4**（部品の表）
- 組み立て: `World::new()` だけ。2 つの相手 × `Ok(())`・`Err(())` の 4 通りで `capture(|| shut_down_timed(&world, GhostSeatId::FIRST, target, || result))` を呼ぶ。
- 判定: 捕まえた全部の記録の（`event`・段・文）の列が C4 の表と一致する。どの記録も、欄の名が `["event", "ghost", "message", "ms", "seat"]`、出所が `areka_session::ghost_session::ghost_session_runtime` である。この出所が「状態」に入ることは、`log_history_tests.rs` の `module_paths_of_session_types_classify_to_expected_kinds` が `RuntimeRebuild` の行で固定している。

**T5**
- 組み立て: `Kind::Network` の下書きを、本文を変えて 3 件、続けて `record` で積み、返った番号を控える。
- 判定: 控えた番号が昇順である。`snapshot(Kind::Network)` を控えた番号だけに絞った（番号・本文）の列が、積んだ順と一致する。番号はプロセスで 1 つずつなので、並んで走るほかのテストの記録は混ざらない。

**T6**
- 手で組んだ記録 `alpha 1`・`beta`・`alpha 2` から、`alpha` で 2 件が届いた順に返り、`gamma` で空になる。

### 変えたテストの確かめ

- 件 3 は、`seed_session_mark` の頭に、いつも `Err` を返す 1 行を一時的に入れ、7 か所を通るテストがどれも「起動中の印を書けない」の文で赤になることを見て戻す。
- 件 4 の 39 か所と可視性の行は、判定を変えないので、触ったクレートのテストが緑のままであることで確かめる。件数が 0 であることを見る所は、名の綴りが前と同じことを差分で見る。
- `BalloonWiring` を外した後は、`gpu_frame_world` を使う 4 ファイル（`frame_visibility_integration_tests.rs`・`frame_shell_box_integration_tests.rs`・`frame_balloon_timeout_notice_e2e_tests.rs`・`frame_scale_notice_integration_tests.rs`）を GPU の在る机で走らせる。

### 走らせるもの（Windows）

1. タスクごと: 触ったクレートの `cargo test -p <クレート>`。対象は `areka-session`・`areka-runtime`・`areka-placement`・`log-capture-kit`・`areka`。
2. まとめ: `cargo check --workspace --all-targets` と `cargo check -p areka-runtime --features test-support`。警告が増えていないことを見る。
3. 全体テスト: `/kiro-complete` の 1 回（7.2）。

消すテストは 0 本で、テストの本数は 6 本増える（7.3）。

## 実装の順

1. 数え直し: C1 の正規表現の行数、件 3 の 7 か所、件 4 の 42 か所、下の表の前提を `main` で確かめ、違えば C1・C3・C6 の表を直す。設計の後に着地した spec が `take_down`・`rebuild_runtime_in_place` を変えていれば、C4 の呼び出しの位置を合わせる。
2. T3 を今のコードで緑にし、C4 の部品へ替え、T4 を足す。
3. ほかの件は互いに独立している。ただし、`frame_visibility_integration_tests.rs` と `frame_shell_box_integration_tests.rs` は C1 と C5、`frame_scale_notice_integration_tests.rs` と `frame_balloon_timeout_notice_e2e_tests.rs` は C5 の確かめと C6、`main_session_mark_fallback_tests.rs` は C3 と C6 が触るので、並べて進めない。

`areka-test-wait-wording` は本体の同じテストを触るので、同じ時に実装しない。

## 確かめていない前提

どれもソースを読んだだけで、走らせていない。外れても、作りの骨組みは変わらない。

| 前提 | 外れたら直す所 |
|---|---|
| `tracing` は `None` の欄を記録しない | T1・T2 の `seat` の判定。要件 2.1・2.2 の「席の欄が無い」と食い違うので、判定だけを合わせずに止めて報告する |
| シェルの無い根では、結線ありの腕が先に失敗し、フォールバックも `ShellDirMissing` で失敗する | T2 の組み立てを、`ghost_session_strict_tests.rs` の `boot_ghost` を直に呼ぶ形に替える。理由の道が違えば、`rig.cfg("C").ghost_root` から組む |
| `script_without_unload` で起こした実行系は、`GhostRuntime::shutdown` が `Err` を返す | T3 の失敗を、`ghost_switch_between_tests.rs` 207 行目のテストが失敗する道をたどって作り直す |
| 記録の文を `"{failed}"` で渡しても、捕まえた文は同じ字になる | 文を `match` の腕ごとのマクロの呼び出しに直に書く |
| `ghost_switch.rs` の `use` を私有にしても、使っていない取り込みの警告が出ない | `ghost_switch_entry.rs` と `ghost_switch_tests.rs` に直に取り込み、`ghost_switch.rs` の行を消す |
| `BalloonWiring` を外しても、4 ファイルのテストの記録は増えない | 増えた記録を出す系を突き止める。判定に関わるなら、外せない理由を書いて止めて報告する |

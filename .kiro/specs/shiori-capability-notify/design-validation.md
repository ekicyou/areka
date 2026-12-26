# 設計レビュー: shiori-capability-notify

- 調べた日: 2026-12-23
- 対象: `design.md`（未承認）。`requirements.md`・`research.md` と今のコードに照らした
- 方法: コードを読んだ。`ukadoc-survey` だけは、作業木の外の写しで Linux 上で動かした（下の問題 1）。Windows の組み立て・テスト・SSP の測りは 1 つもしていない

## 1. まとめ

送る時点、相の足し方、表の置き場は今のコードと合い、要件 1〜6 のすべてに受け持つ部品がある。設計どおりに作れない所は見つからなかった。直すのは、文書の更新手順の漏れ 2 つと、突き合わせのテストの穴 1 つで、どれも `design.md` の数行で済む。

**判定: GO**（問題 1〜3 をタスクの生成の前に `design.md` へ反映する）

## 2. 主な問題

### 🔴 問題 1: 台帳を直した後の確かめ方では、赤になるテストを見つけられない

- **問題**: 設計は、台帳を直した後に `cargo run -p ukadoc-survey -- check` で食い違いを調べて直すとしている。しかし `check` は `briefing.md` の件数を見ない。報告 2 本（`report/shiori.md`・`report/summary.md`）は、手で直さず、別のコマンドで作り直す。
- **確かめたこと**: 写しで `capability` を `implemented` に変え、`events.rs` に正典の URL の行を足した。
  1. `check` は食い違いを 2 件出した。
  2. `report` と `report-summary` を実行すると、`check` は終了コード 0 になった。
  3. それでも `cargo test -p ukadoc-survey --test consistency` は 3 件失敗した（102 件は成功）。`briefing.md` の `[[barrier]]` の件数が、台帳を数えた値（実装済み 76・未対応 210）と違うためである。
  4. 台帳と報告を元に戻すと、`events.rs` に URL の行が在っても 105 件すべて成功した。URL の行を台帳より先に足しても赤にならないので、タスクの順は変えなくてよい。
- **影響**: `check` の成功で文書のタスクを終えると、完了のときの全体テストで初めて赤になる。
- **直し方**: 「変えるファイル（文書）」に次を書く。
  - `doc/ukadoc-coverage/briefing.md` の `list_shiori_event` の件数を、987 行の `implemented = 75` から 76 へ、990 行の `absent = 211` から 210 へ直す。982 行の説明も合わせる。ほかの spec が先に着地したときは数え直す。
  - `report`・`report-summary`・`check` の順に実行し、最後に `cargo test -p ukadoc-survey --test consistency` を通す。
- **要件**: 6.1
- **設計の場所**: 「変えるファイル（文書・実装のときだけ）」「Documents」
- **根拠**: `doc/ukadoc-coverage/briefing.md:982-990`、`crates/ukadoc-survey/tests/consistency/briefing_checks.rs`、`doc/ukadoc-coverage/README.md:44-46`

### 🔴 問題 2: `compat-architecture.md` の文字コードの行が、実装の後に誤りになる

- **問題**: 設計は、既定の `Charset` を名乗る要求が 1 本増えることを `shiori_wiring.rs` の注記でだけ直す。同じ事実を書いた `doc/compat-architecture.md` 288 行が、直す対象に入っていない。
- **影響**: この行は「既定の Shift_JIS を名乗る要求が 2 本出る」「2 本とも（中略）参照値を持たず」と書いている。`capability` は `username` より前に、6 つの Reference を付けて送るので、本数も「参照値を持たず」も誤りになる。次に文字コードを触る人が、誤った前提で判断する。
- **直し方**: 直す文書に 288 行を足す。並びを `OnInitialize` → `capability` → `username` の 3 本にし、「`capability` は Reference を持つが、中身は ASCII だけなので、違うのは `Charset` の値だけである」と書く。「同梱のゴーストで実測した」という文は前の 2 本の測りなので、`capability` を測ったようには書かない。`shiori_wiring.rs` の「3 本」は版の確かめ（`GET Version`）を含む数で、COMPAT の「2 本」は含まない。この数え方の違いも書き添える。
- **要件**: 6 の目的（文書が実装と同じことを書く）、5.5
- **設計の場所**: 「変えるファイル（文書・実装のときだけ）」
- **根拠**: `doc/compat-architecture.md:288`、`crates/areka-ghost/src/shiori_wiring.rs:259-267`

### 🔴 問題 3: 追加の見出しのテストが、今ある `EventId` の種類に足した見出しを見つけない

- **問題**: 設計のテストは、`complete_call` が作る見出しの名前を表と比べ、ほかの `EventId` は `match` で「運ばない」に分けるだけである。`EventId::extra_headers` は `HostComplete` のほかを `_ => &[]` で受けている。
- **影響**: 種類も欄も増やさず、例えば `Sstp` の腕を `extra_headers` に足して見出しを返しても、コンパイルは止まらず、テストも緑のままになる。要件 4.1 は、このときもテストの失敗を求めている。`mcp-shiori-query` は要求に `X-MCP-PassThru-*` を足す予定なので、この変更は起こりうる。
- **直し方**: `EventId` の全種類の値を 1 つずつ作り、それぞれの `extra_headers()` の名前を表の要求の行と比べる。欄を省かない `match` は、値の並びに足し忘れた種類をコンパイルで知らせるために残す。`HostComplete` の値は設計どおり `complete_call` から作る。本番のコードは変えない。
- **要件**: 4.1
- **設計の場所**: 「突き合わせのテスト」の 2 行目
- **根拠**: `crates/areka-kanade/src/msg.rs:499-504`、`crates/areka-kanade/src/schedule/host_complete.rs:74-88`

## 3. 良い点

1. **失敗が消えない作りを選んでいる。** `execute_batch` は最後の往復の結果だけを残す（`actor.rs:517`・`563`）。設計はこれを踏まえて相を 1 つ足し、`matches!` で書かれた `awaits_reply`（`schedule/mod.rs:762`）の足し忘れを `failure_test.rs` で見張る。
2. **1 つの表から送る中身とテストの両方を作る。** 本番の読み書きを変えずに、書き忘れと外し忘れの両方向を確かめられる。見つけられない書き方も設計に書いてある。

## 4. コードと照らした結果

| 設計の主張 | 結果 |
|---|---|
| 表を `real.rs` から再び公開し、`events_baseware.rs` が使う | できる。`ABSENT_REFERENCE` が同じ形で公開され（`real.rs:42`）、`events.rs:92` が使っている |
| `host_complete_tests.rs` から表が見える | 見える。`areka-shiori-client` は kanade の通常の依存で、kanade のテストには直に使う例がある（`actor_other_ghost_tests.rs:16`）。これを禁じるテストは見つからなかった |
| 相を足すと `match` が止まる所 | 本番は `phase_label`・`is_live_phase`・`dispatch_phase` の 3 つで、設計の一覧と合う。止まらずに直しが要るのは `awaits_reply` と、`boot.rs` の `on_reply`（末尾に `_` の腕がある）で、どちらも設計の直す所に入っている。`current_talk_id` も `_` で受けるが、新しい相は台詞を持たないので直さなくてよい |
| ソースの検査で読む名前が集まる | 集まる。`shiori3.rs` と `shiori4.rs` の本文で試すと、名前は `charset`・`ErrorLevel`・`ErrorDescription`・`SecurityLevel` の 4 つ、`eq_ignore_ascii_case(` は 5 か所で、「名前の数＋1」と合う |
| SHIORI4 の要求も同じ見出しを書く | `shiori4_tests.rs` の `build_request_is_method_byte_and_the_v3_header_lines` が、3.0 の行と同じであることを固定している |
| 偽の SHIORI の直しは 2 つ | 合う。`ShioriBackend` のほかの偽物は、知らない NOTIFY を受け取るか、直す偽物へ渡す。`CountingShioriBackend` は表に無い名前で止まるが、数え始める前は直す偽物へ渡す |
| 起動の並びを固定するテスト | 漏れは見つからなかった。`Input::Boot`・`OnInitialize`・`basewareversion` で探して照らした。`schedule_log_firing_tests.rs` も `BootInit` を使うが、応答を順に渡さないので直さなくてよい |
| 許可の表を固定するテスト | 逐語の写しは `events_tests.rs` だけ。`steady_test.rs` は表を引くだけなので変わらない |
| 台本の `\![notify,capability,…]` で里々を測れる | 名前の検査は通る（`sstp.rs:43`）。送るのは定常の間だけ |

## 5. 小さな直し

1. 「突き合わせのテスト」: ソースの検査で集まる名前は小文字の `charset` で、表の綴りは `Charset` である。「大文字と小文字を区別せずに比べる」と書く。
2. 「変えるファイル（本番）」の `real.rs`: 公開すると書いてあるのは `announced_references` だけである。`host_complete_tests.rs` が使う `KNOWN_HEADERS` は、テストから `areka_shiori_client::capability` を直に使うと書く。
3. 「名前と並びを直に書くテスト」: `actor_tests.rs` の `boot_prefetch_issues_username_between_initialize_and_firstboot_and_calls_sink` と `prefetch_test.rs` の `prefetch_204_delivers_no_content_to_sink_and_boot_proceeds` は、並びに 1 行足すほかに、取り出す件数 `3 + default_positions.len()` を `4 + …` にする。
4. 「起動の応答を順に渡すテスト」: `translate_tests.rs` の `reply_whose_batch_sends_the_next_get_notes_that_get` は、応答を 1 つ足すだけでは足りない。`capability` を出した時点で控えが `None` であることも確かめる（`research.md` 15.2 に書いてあるが、設計に無い）。
5. 注記の直し漏れ: `crates/areka/src/runtime_tests/spine_test_support.rs:14` の「6 呼び出し」「5 呼び出し」と、`crates/areka-ghost/tests/ghost/spine_e2e_test_s3_helper_liveness_detected.rs:74` の「6 本目」は、実装の後に数が合わなくなる。テストの結果は変わらない。
6. 「変えるファイル（文書）」: `briefing-shiori.md` の群 4 は、846 行の見出しと 866 行付近の「25 件」を 24 件にし、名前の並びから `capability` を外す。228 行からの説明と台帳の 193 行からの説明も合わせる。この件数を見るテストは無いので、手で確かめる。

## 6. 残る不確かさ

- SSP が並べる中身と、里々の実機の動きは測っていない。設計は測りを最初のタスクに置き、外れたときに直す所を書いているので、設計を止める理由にはならない。
- この spec の本番のコードはまだ無い。直すテストの範囲は、コードを読んで確かめた。

## 7. 次の手順

1. 設計の話し合いで問題 1〜3 と小さな直しを決め、`design.md` に反映する。
2. `/kiro-spec-tasks shiori-capability-notify` でタスクを作る。

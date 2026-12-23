# Requirements Document

## Project Description (Input)

- **困っている人**: 開発者と、本体のテストを読み書きするセッション。
- **今の状況**: 本体の見直し 3 本（`audit-areka-app`・`audit-areka-install-update`・`audit-emo2-boot-switch`）が着地した後も、引き受ける spec の無い小さな取り残しがある。テストの失敗の文と記録の文に spec の名や要件の番号が残り、完了した spec の文書を探さないと意味が分からない。印を書いた結果を捨てるテスト、中身を確かめるテストの無い記録、同じ働きの写しもある。
- **変えること**: 取り残し 5 件を直し、確かめていない 3 件を確かめる。本番の振る舞いは変えない。

元の資料は `brief.md`（最後の「2026-12-23 棚卸60の再測定」が前の記述に優先する）。

## Introduction

本 spec は、テストと記録の文の手入れである。件ごとの場所は `main` `e501787`（2026-12-23）で数え直した。行番号は実装までに動くので、最初のタスクでもう一度数える。

用語:

- **失敗の文**: テストの判定が外れたときに出す文。見張りのテストの例外表に書く「理由」の文も含む。
- **記録の文**: 本番のコードがログに残す文。
- **作業文書の番号**: `.kiro` の spec の名（`areka-P0-…`・`actor-thread-log-capture` など）と、要件の番号（「要件 N.N」「Req N.N」、番号だけの「N.N 違反」など）。「本仕様」のように spec を指す語も含む。
- **起動中の印**: 前回きれいに終わったかを次の起動が知るための記憶。テストは `seed_session_mark` で植える。

### 数え直した結果（`main` `e501787`）

**件 1 の対象**（13 ファイル・67 行）

| ファイル | 行数 | 行 |
|---|---|---|
| `crates/areka-placement/src/placement_prepare_tests.rs` | 4 | 87・287（「2.11 違反」）・332・438 |
| `crates/areka/src/runtime_tests/frame_shell_box_align_tests.rs` | 23 | 219〜502 |
| `crates/areka/src/runtime_tests/frame_shell_box_integration_tests.rs` | 3 | 250・256・272 |
| `crates/areka/src/runtime_tests/frame_visibility_integration_tests.rs` | 3 | 157・379・444（「Requirement N.N」） |
| `crates/areka-runtime/src/frame/drain_resnap_defer.rs`（記録の文） | 1 | 40 |
| `crates/areka-runtime/src/frame/drain_resnap.rs`（記録の文） | 6 | 464・584・594（「Req3.4」）・760・775・795 |
| `crates/log-capture-kit/src/probe_tests.rs` | 1 | 73 |
| `crates/log-capture-kit/tests/capture_calibration_test.rs` | 1 | 181 |
| `crates/log-capture-kit/tests/file_length_guard_test.rs` | 3 | 65・111・117 |
| `crates/log-capture-kit/tests/sample_path_guard_test.rs` | 3 | 637（「1.3 の正規の使い方」）・708・817 |
| `crates/log-capture-kit/tests/temp_path_guard_test.rs` | 7 | 142・203・219・225・260・512・571 |
| `crates/log-capture-kit/tests/with_default_guard_test.rs` | 11 | 140・141（「本仕様」）・147・151（「audit-sylphya-actor #2」）・198・347・352・374・423・443・497 |
| `crates/log-capture-kit/tests/workspace_scan_test.rs` | 1 | 259 |

- `brief.md` が挙げた `resolver_resolve*_tests.rs` と `captions_tests.rs` には残っていない（0 行）。
- 棚卸60 の数に無かったのは、「要件」の語が付かない 4 行（287・637・141・151）と「Req3.4」の 3 行である。
- `brief.md` の場所に無い 4 行も含める。`frame_visibility_integration_tests.rs` は件 4 で開き、`drain_resnap_defer.rs` は対象の記録のすぐ隣に在るからである。
- 67 行のうち 9 行は、番号を消すと文が成り立たない（`frame_shell_box_align_tests.rs` 502、`file_length_guard_test.rs` 65、`temp_path_guard_test.rs` 203・512・571、`with_default_guard_test.rs` 141・198・374、`workspace_scan_test.rs` 259）。
- 記録の文を字面で読むテストは、「実表示寸で連鎖を再解決」（`frame_chain_finalize_tests.rs`・`frame_reset_hold_tests.rs`・`frame_chain_finalize_restart_tests.rs`）、「初期配置を確定」（`frame_chain_finalize_tests.rs`）、「記憶から戻した組の判断」（`frame_shared_test_support.rs` の `PAIR_LINE`）の 3 つの字面を引く。`tools/` で `chain_finalize:` か `resnap:` を引く所は 0 件だった。

**件 2〜件 5 の対象**

| 件 | 今の状態 |
|---|---|
| 2 | `fallback_boot_wired_off`・`fallback_boot_failed`（`crates/areka-session/src/ghost_session.rs` 529・550 行目）は、`ghost_session_strict_tests.rs` が名で引くだけ。`log_history::snapshot` の並び順を確かめるテストは無い |
| 3 | `let _ = seed_session_mark(…)` が 7 か所: `session_end_deadline_tests.rs` 83・`session_mark_tests.rs` 130・`main_session_mark_fallback_tests.rs` 219・`main_session_mark_tests.rs` 584・`ghost_session_switch_memory_tests.rs` 125・270・307。ほかの呼び手は `.expect(…)` で確かめている |
| 4 降ろす所 | `ghost_switch_boot.rs` の `take_down`（318〜338 行目）と `ghost_session_runtime.rs`（129〜148 行目）。**失敗したときの記録が違う**: 前者は `ghost_switch_down_failed` だけ、後者は続けて `ghost_switch_down_ms` も残す。文も「ゴーストを降ろした」「実行系を降ろした」と違う。`ghost_session_runtime.rs` 205 行目の 3 つ目の `ghost_switch_down_failed` は所要時間を測らないので、写しに数えない |
| 4 `code_only` | `zorder_branch_coverage_test_support.rs` 16 行目は、共有の `code_only` を呼んで前後に改行を足すだけの関数で、コメントを落とす処理の写しではない |
| 4 可視性 | `frame_visibility_integration_tests.rs` 61 行目の `BalloonWiring::new` と 100 行目の `visibility_lines`。同じ中身の関数がほかに 2 つ在る: `areka-runtime` の `balloon_visibility_phase_test_support.rs` の `visibility_lines`（そのクレートのテストだけが使える）と、本体の `runtime_tests/balloon_visibility_phase_notice_tests.rs` 89 行目の `notice_lines` |
| 4 `event` の絞り込み | 1 つの名と等しいかを手書きで見る所が 42 か所・30 ファイル（`main_session_mark_fallback_tests.rs` 3・`install/` 2・`mcp/` 4・`roots/` 2・`menu/` 22・`runtime_tests/` 7・`session_tests/shell_balloon_switch*` 2・`update/` 0）。このうち `roots/edit_tests.rs` の 2 か所は記録の型が違い、`install/desk_overwrite_tests.rs` の 1 か所は記録の順番を求めるので、共有の `events_named` では書けない |
| 5 | `runtime_boot.rs` 22 行目は `ChangeRequestRaw` を `ghost_switch.rs` 48 行目の `pub(crate) use` 越しに取り、34 行目は `SkinRequestRaw` を `areka-runtime` から直に取る |

**確かめていない 3 件を見た結果**

| 場所 | 結果 |
|---|---|
| `crates/areka-session/src/boot_resolve_tests.rs` 3・143 行目の「6 分岐」 | 「列挙から決める 6 分岐」と範囲を限り、6 つを書き並べているので正しい。同じ 3 行目と 236 行目の「バルーン 7 分岐」は、本番の 8 分岐と合わない（descript の分岐は `boot_resolve_balloon_tests.rs` が確かめる） |
| `crates/areka/src/session_tests/boot_config_option_tests.rs` 68 行目 | 説明は「印が無ければ記憶」とも書くが、テストは印が在る場合しか見ていない |
| `crates/areka/src/session_tests/ghost_session_restart_tests.rs` から消えた「なぜ」のコメント | `audit-areka-app` が、何も確かめていない余分な登記を消したときに一緒に消えた。説明する相手のコードが無いので、戻す必要は無い（この環境の git の履歴は浅く、消えた文そのものは読めていない） |

## Boundary Context

- **In scope**: 上の表の場所。件 1〜件 5 と、確かめていない 3 件のうち直しが要る 2 件。
- **Out of scope**:
  - 上の表に無い場所の作業文書の番号。コメントを除いた `crates/` の `.rs` に、粗く数えて約 700 行ある（件 1 の対象を含む）。`crates/log-capture-kit/Cargo.toml` の `description` と、`sample_path_guard_test.rs` 394 行目の「予定タスク」（番号でなく表の値を出す）も含む。
  - wintf と emo-present の `code_only` の写し。
  - `areka-session` のテストの `event` の絞り込み（`brief.md` が挙げていない）。
  - 本番の振る舞いの変更、テストの置き場とファイル名の変更。
  - `UNKEPT_TARGETS` への追加（足す記録がまだ無い）。
- **Adjacent expectations**:
  - `areka-test-wait-wording` は本体の同じテストを触るので、同じ時に実装しない。
  - 先に着地を待つ spec は無い。

## Requirements

### Requirement 1: 失敗の文と記録の文から作業文書の番号を無くす

**Objective:** As a テストの失敗やログを読む開発者, I want 文だけで意味が分かること, so that 完了した spec の文書を探さずに済む

#### Acceptance Criteria

1. The 件 1 の対象の 13 ファイル shall 失敗の文と記録の文に作業文書の番号を 1 つも含まない。
2. Where 番号を消しても文が成り立つ, the 直した文 shall 番号とその区切り（括弧・中黒・「の」「＝」など、番号が無いと余る字）だけを消し、残りの字を変えない。
3. Where 番号を消すと文が成り立たない, the 直した文 shall 番号が指していた内容を言葉で書き、元の文が伝えていた理由を保つ。
4. The `drain_resnap.rs` の記録の文 shall テストが字面で引く「chain_finalize: 実表示寸で連鎖を再解決」「chain_finalize: 初期配置を確定」「記憶から戻した組の判断」を含み続ける。
5. If 直す文を字面で読むテストか `tools/` の道具が見つかった, then the 直した文 shall 読まれる字面を保つ。

### Requirement 2: 確かめるテストの無い 2 つの事柄をテストで固定する

**Objective:** As a 記録に頼って不具合を調べる開発者, I want 記録の中身と並びをテストが見張ること, so that 崩れたときにすぐ分かる

#### Acceptance Criteria

1. When 結線が成立せずフォールバックの起動が成功した, the テスト shall `fallback_boot_wired_off` が情報の段で 1 件残り、席の欄が無く、ゴーストの欄が空であることを確かめる（起動の入口は席を据える前に走るので、この 2 つの値は入力に依らない）。
2. When フォールバックの起動が、起動の起点が無いこと以外の理由で失敗した, the テスト shall `fallback_boot_failed` がエラーの段で 1 件残り、席の欄が無く、ゴーストの欄が空で、失敗の理由の欄が入力から決まる値と一致することを確かめる。
3. When 同じ種別の記録を 2 件以上積んでから `log_history::snapshot` を呼んだ, the テスト shall 積んだ記録が古い順に返ることを確かめる。
4. While ほかのテストが同じ置き場へ並行して記録を積んでいる, the 並び順のテスト shall 自分が積んだ記録だけで判定する。
5. If `snapshot` が新しい順に返すように変わった, then the 並び順のテスト shall 失敗する。

### Requirement 3: 起動中の印を植えた結果を確かめる

**Objective:** As a テストを書くセッション, I want 前提の用意に失敗したらテストが赤になること, so that 印が無いまま緑になるテストを信じずに済む

#### Acceptance Criteria

1. The 件 3 の 7 か所 shall `seed_session_mark` の結果を確かめる。
2. If 印を書けなかった, then the その 7 か所を通るテスト shall 印を書けなかったことが分かる文を出して失敗する。
3. The `crates/` のテスト shall `seed_session_mark` の結果を捨てる所を 1 つも持たない。

### Requirement 4: 同じ働きの写しを 1 つにする

**Objective:** As a 本体を直す開発者, I want 同じ働きが 1 か所に在ること, so that 片方だけを直す誤りが起きない

#### Acceptance Criteria

1. The ゴーストと実行系を降ろす 2 か所 shall 所要時間の測りと記録に同じ 1 つの部品を使う。
2. When ゴーストか実行系を降ろした, the areka shall 直す前と同じ記録（名・段・欄・文・件数）を残す。失敗したときに 2 か所で違う記録の件数も、今のまま保つ。記録の出所（モジュールの名）は 2 か所の片方で変わってよいが、ログの履歴に「状態」の種別で残ることは保つ。
3. The `frame_visibility_integration_tests.rs` の試験台 shall どの判定も読まない `BalloonWiring` を置かず、それを置く理由を書いた説明も持たない。
4. The 本体のテストと `areka-runtime` のテスト shall 可視性の記録の行を取り出す関数を 1 つだけ持ち、両方がそれを使う。
5. The 件 4 の表の 42 か所のうち共有の関数で書ける 39 か所 shall `events_named` か、件数だけを見る所では共有の `count` を使う。
6. Where 共有の関数で書けない（記録の型が違う・記録の順番を求める）, the その所 shall 今の書き方のまま残る。
7. The `zorder_branch_coverage_test_support.rs` shall コメントを落とす処理を自分で持たず、共有の `code_only` を使い続ける。
8. The 写しをまとめたテスト shall 直す前と同じ事柄を判定する。

### Requirement 5: 要求の型の取り込み方をそろえる

**Objective:** As a `areka-session` を読む開発者, I want 要求の型の出どころが取り込みの行で分かること, so that 関係の無い切替の部品をたどらずに済む

#### Acceptance Criteria

1. The `runtime_boot.rs` shall `ChangeRequestRaw` と `SkinRequestRaw` を、どちらも定義元の `areka-runtime` から直に取り込む。
2. The `ghost_switch.rs` shall `ChangeRequestRaw` をクレートのほかの部品へ取り次がない。

### Requirement 6: テストの説明を中身に合わせる

**Objective:** As a テストを読む開発者, I want 説明がテストの確かめる事柄と一致すること, so that 確かめていない事柄を確かめ済みと思い込まない

#### Acceptance Criteria

1. The `boot_resolve_tests.rs` のバルーンの分岐の説明 shall 7 つが descript の分岐を除いた数であることを示す。
2. The `boot_config_option_tests.rs` の「オプションなしの答え」の説明 shall そのテストが確かめる場合（印が在る起動と、位置の引数の起動）だけを書く。

### Requirement 7: 本番の振る舞いを変えない

**Objective:** As a areka の利用者, I want この手入れで動きが変わらないこと, so that 何も気にせず使い続けられる

#### Acceptance Criteria

1. The areka shall 要件 1 の対象にした `drain_resnap.rs` と `drain_resnap_defer.rs` の記録の文を除き、直す前と同じ動作をし、同じ記録を残す。
2. When 全体テストを走らせた, the テスト一式 shall すべて成功する。
3. The 本 spec の変更 shall 既存のテストを消さず、判定をゆるめない。

## 決めたこと（2026-12-23 の要件ディスカッション）

1. 番号は消すだけを基本にし、消すと成り立たない 9 行だけ言い直す。
2. 件 1 の範囲を 4 行広げ、67 行・13 ファイルにする。
3. 降ろす所の記録の違いはそろえない。件数・文・履歴に残ることを保ち、出所のモジュールの名だけは片方が変わってよい。
4. `event` の絞り込みは、`brief.md` が挙げた場所の 42 か所のうち、共有の関数で書ける 39 か所だけを替える。
5. フォールバックの起動の記録は、入力に依らない欄（席の欄が無い・ゴーストの欄が空）も固定する。
6. 説明の文を 2 か所直す（要件 6）。消えた「なぜ」のコメントは戻さない。`code_only` は既に共有の関数を呼ぶだけなので直さない（要件 4.7 は今の状態を保つ）。

降ろす所の部品の形と置き場、可視性の関数の置き場、`rebuild_runtime_in_place` の失敗の記録を固定するテストを足すかは、設計で決める。

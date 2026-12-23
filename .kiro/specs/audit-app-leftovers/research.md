# ギャップ分析: audit-app-leftovers

- 調べた時点: 2026-12-23・`main` `e501787` のソース（以後、`crates/` と `tools/` に変更は無い）
- 対象: `requirements.md`（未承認の下書き）
- 調べ方: Linux で字面を検索し、ソースを開いて読んだ。クレートは Windows 専用なので、組み立てもテストの実行もしていない（8 章）

## 1. 要点

- 要件はどれも今のコードの上で実現できる。新しい依存も新しい仕組みも要らない。規模は S〜M、危険は低〜中である。
- 要件の数えは、ほぼ合っている。違いは 4 つある（2 章）。大きいのは、可視性の記録の行を取り出す関数の写しが 2 つでなく 3 つ在ることと、それを `areka-runtime` の支えへ置く素直な形が、依存の見張りのテストに当たることである。
- 降ろす所の部品は、置き場でログの出所（`target`）が変わる。`areka_session` の直下に新しいモジュールを作って中で記録すると、`ghost_switch_down_ms` がログの履歴に残らなくなる（4.1）。
- フォールバックの起動の記録は、席の欄が記録されず、ゴーストの欄が常に空文字になる。要件 2.1・2.2 の「入力から決まる値と一致」が意味を持つのは、失敗の理由の欄だけである（3 章）。
- 設計が `main` に在る別の spec のうち 5 本が、降ろす所と同じファイルに手を入れる。食い違う設計は無いが、`take_down` の終わりに 1 行足すものが 1 本在る（6 章）。

## 2. 要件の記述と実物の違い

| # | 要件の記述 | 実物 | 影響 |
|---|---|---|---|
| ① | 件 1 は 11 ファイル・62 行。`with_default_guard_test.rs` は 10 行 | 同じファイルの 151 行目の理由の文に「（audit-sylphya-actor #2）」が残る。`audit-sylphya-actor` は完了した spec の名で、用語の「作業文書の番号」に当たる | `with_default_guard_test.rs` は 11 行、合計は 63 行になる。直さないと要件 1.1 が満たされない |
| ② | 同じ中身の `visibility_lines` は 2 つ（`frame_visibility_integration_tests.rs` 100・`balloon_visibility_phase_test_support.rs` 56） | 3 つ目が `crates/areka/src/runtime_tests/balloon_visibility_phase_notice_tests.rs` 89〜94 行目に `notice_lines` の名で在る。中身は同じ | 要件 4.4 の「1 つだけ持つ」には、これも寄せる必要がある |
| ③ | 要件 4.4 は、本体と `areka-runtime` のテストが 1 つの関数を使うことを求める | `areka-runtime` の関数は引数と戻り値に `log_capture_kit::CapturedEvent` を使う。`log-capture-kit` は `[dev-dependencies]` にしか無く、機能 `test-support` だけで組むときには見えない。`[dependencies]` へ足すと、見張りのテスト `the_shared_crate_never_appears_in_a_production_dependency_table`（`with_default_guard_test.rs` 477 行目あたり）が赤になる | `#[cfg(test)]` を外すだけでは実現できない。4.2 の案から選ぶ |
| ④ | 要件 1.2 は、消してよい区切りを「括弧・中黒」とする | `sample_path_guard_test.rs` 637 は「（1.3 の正規の使い方）」で助詞の「の」が、817 は「…入る＝areka-P0-real-run-mcp-kit 要件 10.3」で「＝」が残る | 字面どおりに守ると、この 2 行は直した後に「の」「＝」が余る。区切りの例を広げるか、「言い直す行」に入れる |

ほかに、要件に書かれていないが判断に関わる事柄が 3 つある。

- `sample_path_guard_test.rs` 394 行目の失敗の文は「（予定タスク: {task}）」を出す。`task` は例外の表の `ArrivesIn` から来る値で、番号を直に書いた文ではない。件 1 に含めるかは決めの対象になる。
- `frame_visibility_integration_tests.rs` の 157・379・444 行目の失敗の文に「Requirement 1.1／1.2」「Requirement 2.2」「Requirement 2.3」が残る。件 4 で開くファイルだが、件 1 の表には無い。要件の範囲の外（「上の表に無い場所」）に当たる。
- `ghost_session_runtime.rs` 205〜212 行目に、3 つ目の `ghost_switch_down_failed` が在る。起こした実行系の置き場が消えたときの降ろしで、時間を測らず `ms` の欄も持たない。要件 4.1 の「2 か所」に含まれないので、部品へ寄せると記録が変わる。

要件のそのほかの記述は、ソースと合っている。

- 件 1 の残りの 62 行の場所と行数、番号を消すと文が成り立たない 8 行。
- `resolver_resolve_tests.rs`・`resolver_resolve_free_tests.rs`・`captions_tests.rs` に「要件」「Req」「areka-P0」が 0 行であること。
- `drain_resnap.rs` の文を字面で引くテスト。3 つの字面を引く所のほかに、引く所は `crates/`・`tools/`・`doc/` に無い。件 1 の見張りのテストの文も、自分のファイルの外から引かれていない。
- 件 3 の 7 か所、件 5 の 2 行、`event` の絞り込みの 42 か所・30 ファイル。

## 3. 要件と今の資産の対応

印: **無** ＝今は無いので作る、**縛り** ＝今の作りが形を決める、**有** ＝在るものをそのまま使える。

| 要件 | 今の資産 | 印 | 内容 |
|---|---|---|---|
| 1.1〜1.3 | 11 ファイルの文 | 有 | 文字列の中だけを直す。①と④の扱いを決める |
| 1.4・1.5 | `frame_reset_hold_tests.rs` 32・`frame_chain_finalize_tests.rs` 393〜394・`frame_chain_finalize_restart_tests.rs` 29・`frame_shared_test_support.rs` 337 | 縛り | どれも文の頭の側を引く。番号は後ろの括弧の中なので、括弧の中だけを直せば当たらない |
| 2.1 | `FakeShiori::BalloonMissing`（`ghost_switch_test_support.rs` 81〜85） | 無 | 結線が成り立たず、フォールバックの起動が成功する形はこの偽物で作れる。記録の中身を見るテストだけが無い |
| 2.2 | `boot_ghost`・`is_benign_boot_error`（`boot_config.rs` 774） | 無 | 起動の起点が在り、シェルのフォルダが無い根を置けば `MountError::ShellDirMissing` で失敗する。今の偽物 `WiringFail` は起点が無い形で、`fallback_boot_origin_missing` になる |
| 2.3〜2.5 | `log_history_convention_tests.rs` 26 | 無 | 今のテストは 1 件だけ積んで `snapshot` を見る。並びは見ない |
| 3.1〜3.3 | `seed_session_mark`（`boot_resolve.rs` 505） | 有 | `Result<(), PersistFailure>` を返す。ほかの呼び手は `.expect("印を書く")` の形 |
| 4.1・4.2 | `ghost_switch_boot.rs` 318〜337・`ghost_session_runtime.rs` 129〜147 | 縛り | 4.1 |
| 4.3 | `gpu_frame_world`（`frame_visibility_integration_tests.rs` 53） | 有 | 使う `BalloonWiring` の行と 49〜50 行目の説明を消す |
| 4.4 | 可視性の行の取り出し 3 つ | 縛り | 4.2 |
| 4.5・4.6 | `session_tests::events_named`（`areka/src/session_tests/mod.rs` 207） | 有 | 5 章の表 |
| 4.7 | `zorder_branch_coverage_test_support.rs` 16 | 有 | 直す所は無い |
| 5.1・5.2 | `runtime_boot.rs` 22・`ghost_switch.rs` 48 | 有 | 3.4 |
| 6.1・6.2 | `boot_resolve_tests.rs` 3・236・`boot_config_option_tests.rs` 68 | 有 | 3.5 |

### 3.1 フォールバックの起動の記録（要件 2.1・2.2）

`boot_ghost` は起動の入口で、席を据える前に走る。渡す `BootTarget::STARTUP` は `seat: None` である（`ghost_session.rs` 497・644〜647）。その結果、記録の欄は次のとおりになる。

| 欄 | 書き方 | 実際の値 |
|---|---|---|
| `seat` | `target.seat.map(GhostSeatId::get)` | `None`。`tracing` は `None` の欄を記録しないので、捕まえた記録に欄が無い（`field("seat")` が `None`） |
| `ghost` | `target.seat.map_or("", …)` | いつも空文字 |
| `error`（失敗だけ） | `%err` | `ghost mount resolution failed: ShellDirMissing { expected: "…" }`。フォルダの道が入力から決まる |

`wired_off` には、入力で変わる欄が 1 つも無い。要件 2.1 が固定できるのは「1 件・情報の段・席の欄が無い・ゴーストの欄が空」までである。すぐ下の結線ありの記録（`ghost_session.rs` 684〜692）は、起こした実行系の名をゴーストの欄に載せる。フォールバックの側も名を載せるべきかは振る舞いの変更になるので、本 spec の範囲の外である。

テストの置き場の候補は 2 つある。

- `crates/areka-session/src/boot_log_ghost_tests.rs`（81 行）。「起動の記録の行が名乗るゴースト」のテストで、`SwitchRig` を使っている。記録を出すファイルと同じクレートに置ける。
- `crates/areka/src/session_tests/ghost_session_strict_tests.rs`（282 行）。`boot_ghost` を窓なしで呼ぶ組み立てが在り、2.2 はシェルの無い根を渡せば書ける。

`ghost_session_strict_tests.rs` の `fallback_attempts` は「3 つのどれかが出たか」を数える別の事柄なので、残す。

### 3.2 `snapshot` の並び（要件 2.3〜2.5）

- 入れ物 `History::rows` の並びは、既存のテストが固定している（`log_history_tests.rs` の番号の列、`log_history_convention_tests.rs` 96〜97 の昇順）。固定されていないのは、置き場から写して返す `snapshot` だけである。
- 置き場はプロセスに 1 つで、ほかのテストも積む。同じファイルの 26 行目のテストが「読んだ番号より大きく、本文が自分のもの」で絞る形を持っており、2 件以上に広げれば 2.4 を満たせる。
- 種別ごとの上限は 1,000 件と 2 MiB である。`areka-session` のテストで置き場へ積むものは少なく、間に押し出される心配は小さい。
- `snapshot` の説明は「古い順」と書いてあるので、テストが固定するのは今の約束である。

### 3.3 起動中の印（要件 3）

- `seed_session_mark` は、書けたときのほか、読み取りだけの走りで控えたとき（`PersistOutcome::Withheld`）も `Ok(())` を返す（`boot_resolve.rs` 513）。控える範囲は、本番の読み取りだけの走りか、テストが `WithholdGuard::under` で登録した根の下だけである。7 か所はどちらでもないので、`.expect(…)` で要件 3.2 を満たせる。
- 書けなかったときの今の現れ方は 2 通りに分かれる。`main_session_mark_fallback_tests.rs` 219・`main_session_mark_tests.rs` 584 と `ghost_session_switch_memory_tests.rs` 125 は、後の判定が植えた印の値を読むので今も赤になるが、文から原因が分からない。`ghost_session_switch_memory_tests.rs` 270・307 は、判定が見るのは切り替えで書き直された後の印なので、植えられなくても緑になりうる。`session_mark_tests.rs` 130 と `session_end_deadline_tests.rs` 83 は、印が残る場合は赤、印が消える場合は緑になりうる。

### 3.4 要求の型の取り込み（要件 5）

- `ghost_switch.rs` 48 行目の `pub(crate) use` を `use` に替えれば、取り次ぎは消える。子のモジュール（`ghost_switch_entry.rs`・`ghost_switch_tests.rs`）は `use super::*` で取るので、そのまま見える。
- クレートの中で `ghost_switch` 越しに取るのは `runtime_boot.rs` 22 行目だけである。`switch_seat.rs`・`ghost_seats_pair_switch_test_support.rs`・`ghost_swap/handover_tests.rs` は、もう `areka-runtime` から直に取っている。

### 3.5 確かめていない 3 件（要件 6）

- **`boot_resolve_tests.rs`**: 本番の `boot_resolve.rs` 3 行目は「バルーン（8 分岐＝argv・記憶・descript・同梱・唯一・既定・無作為・0）」と書く。テストの 7 は descript を除いた数で、descript の段は `boot_resolve_balloon_tests.rs` が確かめる。「6 分岐」は範囲を書いてあり、合っている。要件の記述どおりである。
- **`boot_config_option_tests.rs` 68**: 説明の「印が無ければ記憶」を、テストは見ていない。直し方は 2 つある。説明を削る（要件 6.2 の形）か、印を植える前に 1 回起動して記憶の経路を確かめるかである。用意の `fixture` は記憶を `g1` にしてあるので、後者も数行で済む。ただし同じ事柄は `boot_config_input_tests.rs` 245 行目のテストが確かめている。
- **消えたコメント**: `audit-areka-app` の `tasks.md` 114 行目が、`ghost_session_restart_tests.rs` の「481-491 と use を消し」と記録している。同じ spec の `research.md` 108 行目は、その登記を「落ちる力を足さない」と説明する。要件の結論と合う。git の履歴は浅く、消えた文は読めない。

## 4. 実装の案

### 4.1 降ろす所の部品（要件 4.1・4.2）

2 か所の今の姿。

| 項目 | `take_down`（`ghost_switch_boot.rs`） | `rebuild_runtime_in_place`（`ghost_session_runtime.rs`） |
|---|---|---|
| 降ろす相手 | `GhostSession::shutdown` → `windows_core::Result<()>` | `GhostRuntime::shutdown` → `Result<(), GhostShutdownError>` |
| 成功の記録 | `info` `ghost_switch_down_ms`・`seat`・`ghost`・`ms`・「ゴーストを降ろした」 | 同じ欄・「実行系を降ろした」 |
| 失敗の記録 | `error` `ghost_switch_down_failed`・同じ欄・「ゴーストを降ろすのに失敗した——戻す先が無いので切替を続ける」だけ | `error` `ghost_switch_down_failed`・同じ欄・「実行系を降ろすのに失敗した——戻す先が無いので組み直しを続ける」の**後に** `info` `ghost_switch_down_ms` も出す |
| 出所（`target`） | `areka_session::ghost_switch::boot` | `areka_session::ghost_session::ghost_session_runtime` |
| 失敗を見張るテスト | `ghost_switch_between_tests.rs` 207（失敗 1 件・降ろした 0 件） | 無い |

`ghost_switch_down_ms` を名で引くテストは `session_end_tests.rs`・`switch_copy_tests.rs`・`ghost_switch_notice_tests.rs`・`ghost_quit_switch_tests.rs`・`ghost_switch_between_tests.rs`・`ghost_switch_fallback_tests.rs`・`install/desk_overwrite_tests.rs` の 7 本である。件数・段・並びだけを見る。文と `ms` の値を見るテストは無く、`tools/` で引く所も無い。

**出所の縛り**: ログの履歴は、情報の段の記録を出所で振り分ける（`log_history.rs` の `RULES`）。`areka_session` で残るのは `ghost_session`・`ghost_switch`・`boot_config`・`boot_resolve`・`readme` の下だけで、直下に新しく作ったモジュールの情報の記録は残らない。`tracing` の出所は、マクロを書いた場所で決まる。要件 4.2 の「同じ記録」は「名・段・欄・文・件数」を挙げるが、出所を挙げていない。

| 案 | 置き場と形 | 良い点 | 悪い点 |
|---|---|---|---|
| A | `ghost_session` の下に新しいファイルを置き、測りと記録の両方を持つ。降ろす処理は閉包で渡し、戻り値の型は `Result<(), E>` で受ける。文と「失敗のときも `down_ms` を出すか」は引数にする | 要件 4.1 の「測りと記録に同じ 1 つの部品」に字面どおり合う。履歴への振り分けも「状態」のまま変わらない | `take_down` の側の出所が `ghost_switch::boot` から変わる。標準出力とログのファイルに出る出所の字が変わる。引数が多い（世界・席・文 2 つ・旗・閉包） |
| B | 既存の `ghost_session_runtime.rs`（218 行）に関数を足し、`ghost_switch_boot.rs` が呼ぶ | ファイルが増えない。`ghost_switch.rs` は今も `ghost_session` から取り込んでいる | 出所の変化は A と同じ。「実行系に結びつく窓側の結線」を置くファイルに、ゴースト全体を降ろす働きが入る |
| C | 記録をマクロ（`macro_rules!`）にし、測りも含めて 2 か所で広げる | 出所も文も今と 1 字も変わらない | このクレートの本番のコードにはマクロの前例が無い。関数より読みにくい |
| D | 測りだけを関数にし（`ms` と結果を返す）、記録は 2 か所に残す。置き場はどこでもよい | 出所・文・件数がそのまま残る。引数が少ない | 記録の写しが残り、要件 4.1 の「記録に同じ 1 つの部品」を満たさない |

調べた限りでは、A が要件の字面に最も近い。出所を変えないことまで求めるなら C になる。どちらの案でも、`rebuild_runtime_in_place` の失敗の記録（2 件）を固定するテストが先に要る。今は見張りが無く、まとめるときに件数が変わっても気づけない。失敗は `ghost_switch_between_tests.rs` の `script_without_unload` と同じ台本で作れる。

守る順序: `take_down` は `drain_notices_on_remove` を測りの前に呼ぶ。`seat_ghost_name(world, seat)` は、降ろした後に世界から引く。

### 4.2 可視性の行の取り出し（要件 4.4）

`events_named` が `areka`・`areka-session`・`areka-input`・`areka-runtime`・`wintf`・`areka-kanade`・`areka-reactor` に別々に在るのも、2 章の③と同じ理由（`CapturedEvent` を機能 `test-support` の口に出せない）だと考えられる。

| 案 | 形 | 良い点 | 悪い点 |
|---|---|---|---|
| A | `log-capture-kit` に「文に `needle` を含む記録を全部返す」関数を足し、両方が呼ぶ。隣の `expect_one` は同じ見方で「ちょうど 1 件」を求める | 両クレートとも、もう dev-dependency で引いている。依存は変わらない。`[balloon-visibility]` に限らず使える | 共有のクレートの公開の口が増える。`[balloon-visibility]` の字は呼び手の側に残る。クレートの `description` が判定の補助を名で挙げている |
| B | `areka-runtime` の `phase::test_support` に、記録の型を引数にした関数（記録の列と、文を取り出す閉包を受ける）を `test-support` で開く | 字と取り出しが 1 か所にそろう。共有のクレートに触らない | 呼び出しが読みにくい |
| C | `areka-runtime` の `test-support` に「この文は可視性の行か」を答える関数（`&str` → `bool`）だけを開き、絞り込みの 1 行は両方に残す | 小さい。文字列だけを受けるので依存に触らない（隣の `source_text_test_support` と同じ形） | 絞り込みの関数はクレートごとに 1 つずつ残り、要件 4.4 の字面を満たさない |
| D | 本体の側の 2 つ（`visibility_lines`・`notice_lines`）だけを 1 つにし、クレートをまたぐ共有はしない | 最も小さい | 要件 4.4 を書き直すことになる |

`log-capture-kit` を `areka-runtime` の任意の依存として足す形は、見張りのテストの例外の表に載せる必要があり、`Cargo.toml` の注記（「[dependencies] へは決して置かない」）にも反する。

### 4.3 使っていない `BalloonWiring`（要件 4.3）

- `areka-runtime` の毎フレームの相は `BalloonWiring` を読まない（説明の中に名が出るだけ）。読むのは `areka-input` の押下・移動・離脱の処理と、箱の選択の確定である。
- `gpu_frame_world` を使うのは、同じファイルのテストのほか `frame_shell_box_integration_tests.rs`・`frame_balloon_timeout_notice_e2e_tests.rs`・`frame_scale_notice_integration_tests.rs` の 3 つである。字面では、どれもポインターの入力の処理を走らせていない。
- 49〜50 行目の説明は「不在だと縮退の誤りログが混ざる」と書く。今その役目は 62 行目の `BalloonHover` が持つので、62 行目は残す。消す取り込みは 29 行目の `use` だけで、`mpsc` はほかの組み立ても使う。

### 4.4 件 1 の直し方

- 番号だけを消す行は、「（要件 N.N）」を丸ごと消す形と、「・要件 N.N」「Req3.4・」の片側を消す形に分かれる。
- 言い直す 8 行のうち、`with_default_guard_test.rs` 198・374 と `workspace_scan_test.rs` 259 は、番号の後に内容が書いてある。主語を替えるだけで済む。指していた先を読む必要があるのは次の 3 つで、完了した spec の文書に在る。
  - `temp_path_guard_test.rs` 571 の「要件 12.2 の実測」
  - `file_length_guard_test.rs` 65 の「要件 10.4」
  - `frame_shell_box_align_tests.rs` 502 の「要件 5.5 の番号」。同じ文の括弧の中に意味が書いてある
- `drain_resnap.rs` の 464・584・594 は、番号の前後に理由が残るので消すだけで済む。

## 5. 手書きの `event` の絞り込み（要件 4.5・4.6）

共有の関数は `crates/areka/src/session_tests/mod.rs` の `events_named`（207）、`count`（段つきの件数・229 あたり）、`position_of`（149）である。どれも `CapturedEvent` の列を受ける。`crate::session_tests` は本体のテストのどこからも見え、`install/`・`mcp/`・`roots/` などがもう使っている。`runtime_tests/` と `menu/` で使うファイルはまだ無い。

42 か所のうち **39 か所は書ける。3 か所は書けない**。

| ファイル（`crates/areka/src/` の下） | 行 | 書けるか | 理由・書き方 |
|---|---|---|---|
| `main_session_mark_fallback_tests.rs` | 120 | ○ | 段の条件は後ろの `filter` に残す |
| 同 | 188・193 | ○ | そのまま |
| `install/desk_overwrite_tests.rs` | 159 | × | 順番（`position`）を求め、`id` の条件も付く。`position_of` は `event` しか見ない |
| `install/startup_call_tests.rs` | 49 | ○ | 手元の関数 `named` が同じ中身。関数ごと置き換える |
| `mcp/ghost_swap_tests.rs` | 52 | ○ | 欄を取り出す `map` が続く |
| `mcp/named_scope_gpu_tests.rs` | 238 | ○ | 段つきの件数。`count` が合う |
| `mcp/resolve_seats_tests.rs` | 104・116 | ○ | `any` を空かどうかに替える |
| `roots/edit_tests.rs` | 416・430 | × | 記録の型がそのファイルの `Record`（スレッドの名を持つ） |
| `menu/call_ghost_frame_tests.rs` | 208・287 | ○ | そのまま |
| `menu/ghost_frame_tests.rs` | 311 | ○ | 件数 |
| `menu/info_frame_tests.rs` | 70・76 | ○ | そのまま |
| 同 | 172 | ○ | `tag` の条件は後ろの `any` に残す |
| 同 | 180・193 | ○ | `any` を空かどうかに替える |
| `menu/install_frame_tests.rs` | 100 | ○ | 件数 |
| `menu/reactor_show_poll_tests.rs` | 109 | ○ | 手元の関数 `events_of` が同じ中身 |
| `menu/reactor_show_tests.rs` | 270・298 | ○ | 298 は `any` の否定 |
| `menu/readme_load_tests.rs` | 69 | ○ | 手元の関数 `named` が同じ中身 |
| `menu/readme_window_tests.rs` | 19 | ○ | 同上 |
| `menu/reset_balloon_pos_frame_tests.rs` | 118 | ○ | `map` が続く |
| `menu/reset_pos_frame_tests.rs` | 23・30 | ○ | 23 は手元の `count`（段を見ない件数） |
| `menu/runtime_guide_tests.rs` | 75 | ○ | 段つきの件数。`count` が合う |
| `menu/settings_frame_tests.rs` | 68 | ○ | そのまま |
| `menu/shell_frame_tests.rs` | 193 | ○ | 件数 |
| `menu/shortcut_tests.rs` | 98 | ○ | 手元の関数 `named` が同じ中身 |
| `menu/update_frame_tests.rs` | 113 | ○ | 同上 |
| `runtime_tests/frame/status_report_tests.rs` | 31 | ○ | 同上 |
| `runtime_tests/frame/switch_finish_face_tests.rs` | 97 | ○ | `map` が続く |
| `runtime_tests/frame/switch_finish_tests.rs` | 585 | ○ | 最初の 1 件（`find`）を `first` に替える |
| `runtime_tests/frame/switch_tests.rs` | 516 | ○ | `map` が続く |
| `runtime_tests/frame_balloon_timeout_notice_e2e_tests.rs` | 194 | ○ | 今は引用符つきの値（`field`）と比べる。`event` は文字列で渡されるので `field_str` でも同じ行に当たる |
| `runtime_tests/frame_scale_notice_integration_tests.rs` | 140 | ○ | 手元の `count_event` が同じ中身。件数に替える |
| 同 | 294 | ○ | `all` が続く。列が空でも真になる点は今と同じ（直前の 285 行目あたりが件数 1 を確かめる） |
| `session_tests/shell_balloon_switch_session_tests.rs` | 29 | ○ | `map` が続く |
| `session_tests/shell_balloon_switch_tests.rs` | 502 | ○ | 段の条件は後ろの `filter` に残す |

同じ場所に、1 つの名と等しいかを見ない絞り込みも在る。どれも `events_named` では書けず、42 か所にも入っていない。

- 名の頭で絞る: `install/startup_call_tests.rs` 115・`install/startup_tests.rs` 199・`menu/readme_load_tests.rs` 224・`runtime_tests/frame/switch_finish_tests.rs` 307・`runtime_tests/frame/switch_reload_tests.rs` 44・`runtime_tests/frame/switch_tests.rs` 295・448
- 名の集まりで絞る: `roots/edit_tests.rs` 407・`menu/shortcut_tests.rs` 108
- 名の一部を含むかで絞る: `runtime_tests/frame_shell_box_align_tests.rs` 490

`brief.md` が挙げていない場所にも、同じ手書きが残る。本体では `reactor/seat_icons_tests.rs`・`seat_extra_boot_tests.rs`・`seat_cues_tests.rs`・`settings/settings_tests.rs`・`panic_report_tests.rs`・`taskbar_button/thumbnail_tests.rs`・`file_drop_wiring_tests.rs`、`areka-session` では字面で 60 行ほどである（共有の関数の中身を含む）。

## 6. ほかの spec の設計との重なり

`main` に在る `design.md`（`completed/` を除く 31 本）を、触るファイルの名で調べた。同じファイルを触る約束は、文書だけのウェーブには掛からない。実装の順を決めるときの材料である。

| spec | 重なるファイル | 中身 | 食い違い |
|---|---|---|---|
| `property-catalog-lists` | `ghost_switch_boot.rs`・`ghost_session_runtime.rs`・`ghost_session.rs`・`runtime_boot.rs`・`desk_overwrite_tests.rs` | `take_down` の**終わりで** `settle` を呼ぶ。`rebuild_runtime_in_place` に `begin_boot` と `settle` を足す | 無い。部品にまとめるのは測りと記録だけにし、`take_down` という関数は残す必要がある |
| `backlog-canon-store` | `ghost_session_runtime.rs`・`ghost_session.rs`・`runtime_boot.rs` | `rebuild_runtime_in_place` に置き場を渡す（218 → 222 行） | 無い |
| `master-folder-resolve` | `ghost_switch_boot.rs`・`ghost_session_runtime.rs`・`ghost_session.rs`・`runtime_boot.rs`・`session_tests/mod.rs`・`readme_window_tests.rs` | ゴーストの場所の型を替える。`GhostHome` の取り込みが増える | 無い。行の近い所が動く |
| `ghost-uuid` | `ghost_session.rs`・`ghost_session_runtime.rs` | 欄を足し、読み直しで登録し直す | 無い |
| `msix-app-identity` | `ghost_switch.rs`・`ghost_switch_boot.rs` | 切替の前の写しと断りを足す | 無い |
| `system-property-values`・`zorder-property` | `ghost_session.rs`・`runtime_boot.rs` | フォールバックの起動の `boot_with_gate` を替えるか、引数を足す | 無い。要件 2 のテストは `boot_ghost` を呼ぶので、呼ぶ形は変わらない |
| `balloon-markers` | `balloon_visibility_phase.rs`（973 → 983 行前後）・`runtime_boot.rs` | 可視性の記録の契機を分ける | 無い。4.2 の案 B・C の関数は、支えのファイル（69 行）に置き、このファイルに足さない |
| `tasktray-ghost-icon`・`balloon-inline-image` | `runtime_boot.rs` | 受け口を足す・包みを替える | 無い |
| `ondestroy-on-exit` | `session_end_deadline_tests.rs`（361 → 372 行） | 終わりの形を足す | 無い |
| `key-press-event` | `menu/shortcut_tests.rs` | 期待を直し、テストを足す | 無い |
| `seriko-missing-surface-default` | `frame_shell_box_integration_tests.rs`・`runtime_tests/frame/switch_tests.rs` | 欄とテストを足す | 無い |
| `balloon-font-file` | `runtime_tests/frame/switch_tests.rs` | 組み立ての欄を足す | 無い |
| `balloon-directional-offset-keys`・`currentghost-property-others` | `drain_resnap.rs`（973 行） | 「足さない」「触らない」と書く | 無い。本 spec は文を短くするだけで行は増えない |

`check-script-arg-checks` の設計（439 行目）は、「記録を書くファイルを動かさないので、ログの履歴の規則に当たり続ける」と書いて出所を守っている。4.1 の縛りと同じ考え方の前例である。

`areka-test-wait-wording` は `brief.md` だけで、設計はまだ無い。触るテストが重なるので、同じ時に実装しない約束はそのままである。

## 7. 規模・危険・設計で決めること

- **規模**: S〜M（6〜10 タスク）。新しいファイルは降ろす所の部品とテストで 0〜2。件 1 の 63 行と件 4 の 39 か所は、数は多いが同じ直しの繰り返しである。
- **危険**: 件 1・3・5・6 は低。件 4 の降ろす所は中（失敗の経路を見張るテストが片方に無く、置き場で履歴の扱いが変わるため）。件 2 は低〜中（テストの組み立てを新しく作るため）。

設計・要件ディスカッションで決めること:

1. **`with_default_guard_test.rs` 151 行目を件 1 に足すか**。足すなら合計は 63 行。用語の定義には当たる。
2. **消してよい区切りの範囲**。「の」「＝」を含めるか、637 と 817 を言い直す行に移すか。
3. **「（予定タスク: …）」（`sample_path_guard_test.rs` 394）と「Requirement N.N」（`frame_visibility_integration_tests.rs` 157・379・444）の扱い**。範囲の外のままにするか、件 4 で開くついでに直すか。
4. **降ろす所の部品の形と置き場**（4.1 の A〜D）。合わせて、「同じ記録」に出所を含めるか。
5. **`rebuild_runtime_in_place` の失敗の記録を固定するテストを足すか**。
6. **可視性の行の取り出しを、どこで 1 つにするか**（4.2 の A〜D）。`notice_lines` も含めるか。D なら要件 4.4 を書き直す。
7. **フォールバックの起動の記録で、何を固定するか**。席の欄が無いことと、ゴーストの欄が空であることも固定するか、段・件数・失敗の理由だけにするか。
8. **`event` の絞り込みの直し方**。手元の関数（`named` など）を消して取り込むか、段つきの件数に `count` も使うか。要件 4.5 が名を挙げるのは `events_named` だけである。
9. **「オプションなしの答え」の説明**。説明を削るか、印の無い起動の判定を足すか。
10. **3 つ目の `ghost_switch_down_failed`（`ghost_session_runtime.rs` 205）を部品の外に残すこと**を、設計に書くか。

## 8. Linux で確かめられないこと

- 組み立て・テストの実行・書式の検査。直した後の `cargo test`、可視性の絞り込みを替えた後の `cargo check -p areka-runtime --features test-support` を含む。
- 使わなくなった取り込みの警告。`BalloonWiring` を消した後や、`pub(crate) use` を `use` に替えた後に出るかどうか。
- `BalloonWiring` を外した後に、GPU を使う 4 つのファイルのテストが緑のままか。読む所が無いことは字面で見たが、走らせていない。
- シェルの無い根で `boot_ghost` が `ShellDirMissing` に着くこと。ソースの道筋からの読みで、結線ありの腕も同じ根で先に失敗すると読んだ。
- `tracing` が `None` の欄を記録しないこと。クレートの知識からの読みで、テストを書くときに捕まえた記録で確かめる。

どれも、実装の最初のタスク（数え直し）か、各タスクの確かめで分かる。骨組みが変わる値は無い。

## 9. 設計で決めたこと（2026-12-23）

調べ方: 既に在る作りへの手入れなので、つなぎ目だけを調べた。外の資料は要らなかった。使ったスキルは `kiro-spec-design` と `japanese-writing`（設計と報告の文章）である。7 章の 10 項目のうち、1〜3・5・7・9 の範囲は要件の「決めたこと」で決まった（5 はテストを足すと設計で決めた）。

- **降ろす所の部品は 4.1 の案 B にした**。案 A の新しいファイルでは、`take_down` と `rebuild_runtime_in_place` の両方の出所が変わる。要件 4.2 が許すのは片方だけなので、`rebuild_runtime_in_place` と同じ `ghost_session_runtime.rs` に関数を足す。`log_history_tests.rs` は、このモジュールの出所が「状態」に入ることを既に固定している。文と件数の違いは、旗と文字列の引数にせず、相手を表す列挙 `DownTarget` 1 つにまとめた。
- **可視性の行の取り出しは 4.2 の案 A にした**。`expect_one` の絞り込みと同じ中身なので、共有の `events_containing` を作って `expect_one` もそれを使う。目印の字は `areka-runtime` の `test-support` に定数で置く。文字列だけなら依存の見張りに当たらない。
- **`script_without_unload` は写さずに移す**。新しいテストも同じ台本を使うので、`ghost_switch_test_support.rs` に置く。写しを減らす spec で写しを増やさないためである。
- **3 つ目の `ghost_switch_down_failed` は部品の外に残す**。`ms` の欄を持たない記録なので、寄せると中身が変わる。
- **`event` の絞り込みは、手元の同じ関数を消して呼び手を替える**。段を見て数える 2 か所だけ `count` を使う。段を見ない件数は `events_named(…).len()` にする。

設計のときに新しく分かったこと:

- 「resnap:」の字面を `frame_diag_route_tests.rs` 217・312 が引く。要件の 3 つの字面には無いが、番号は文の終わりの側に在るので、直しても残る。
- 件 1 の 67 行は、1 つの正規表現とコメントの行の除外で、ちょうど数えられる（設計の C1）。直した後の確かめにも使える。
- `ghost_switch.rs` 15 行目の `Instant` は `take_down` だけが使う。部品へ替えると余るので、一緒に消す。

まとめ直し（一般化・借りる・削る）: 一般化は `events_containing` の 1 つ。新しく借りる部品は無い。削ったのは、新しいファイル、マクロ、可視性の行だけの包みの関数である。

設計ディスカッションで決めたこと（2026-12-23）:

- `temp_path_guard_test.rs` 203 行目は、括弧ごと消して言い直す行に入れる（8 行 → 9 行）。番号だけを消すと、意味の取れない「（裁定の背景）」が残る。
- 可視性の記録を拾う関数は、汎用の `events_containing` 1 つと定数 `LINE_TAG` にし、専用の包みは残さない。
- 降ろす部品は `ghost_session_runtime.rs` に置く。
- 件 3 の赤の確かめは 7 か所とも見る。`structure.md` の更新は、この spec の最後のタスクで行う。

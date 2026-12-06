# 設計の検証: windows-rs-boundary-prep

- 対象: `design.md`（738 行）・`requirements.md`（承認済み）・`research.md`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の C35 の行）
- 検証日: 2026-12-06
- 判定: **GO**（下の 2 件は設計の討議で直してからタスクへ進む）

## 設計の検証のまとめ

境界では生の値を渡し、束縛の型へ戻すのは決めた 1 か所だけ、という形が要件 1〜8 のすべてに一貫して当てはめられており、要件の対応表にも抜けが無い。設計が書いている事実（公開の口の形・行数・`unsafe impl` の数・外れるパッケージの数・スケジュールの固定）をコードで確かめたところ、どれも合っていた。直すべき所は「試験の道具の選び方」と「SAFETY の根拠の書き方」の 2 つで、どちらも設計の文を直せば足り、形を変える必要は無い。

## 重大な指摘

🔴 **重大な指摘 1**: panic の知らせの記録の試験が、本体の試験の実行ファイルでは何も捕まえられない道具を使っている
**懸念**: Testing Strategy は `record_panic` の error の記録を `log_history::capture_begin`／`capture_finish` で確かめるとしている。しかしこの写しは `log_history::init()` が据える全体の受け口の層（`CaptureLayer`）を通ったものしか拾わない。`init()` はプロセスで 1 度だけ呼べる（2 度目は panic する）関数で、`crates/areka` の試験の実行ファイルの中では誰も呼んでいない。このままでは写しが空のまま返る。試験の中で `init()` を呼ぶと、同じ実行ファイルのほかの試験と全体の受け口を取り合う。
**影響**: 7.3・7.10 の「決定論の試験で確かめられる」が、赤のまま止まるか、何も確かめない試験になる。
**提案**: 本体の試験ですでに使っている `log_capture_kit::capture`（`crates/areka` の開発専用の依存にもうある・`roots/edit_tests.rs` ほかと同じ書き方）で `record_panic` を包んで確かめる。Allowed Dependencies の「試験で使ってよいもの」と Testing Strategy の 3 つ目の項目を `log-capture-kit` に書き換える。
**対応する要件**: 7.3, 7.7, 7.10, 8.8
**根拠の場所**: design.md「Allowed Dependencies」、「Testing Strategy > Unit Tests」の 3 つ目の項目

🔴 **重大な指摘 2**: SAFETY の根拠の型が「13 本のスケジュールが UI スレッドに固定されている」だけに寄っていて、スケジュールの中から別のスレッドへ仕事を出す道が抜けている
**懸念**: Existing Architecture Analysis は「背景のスレッドへ渡るのは `WintfTaskPool::spawn` の閉包が捕まえる `WicCore` と局所の値だけ」と書き、SAFETY の型は根拠として `single_threaded_schedules` を挙げる。しかし実際のコードには次の 2 つの例外がある。(a) `ecs/common/tree_system.rs` の `propagate_parent_transforms` は、単一スレッドのスケジュールの中から `par_iter_mut` と `ComputeTaskPool::scope` で bevy の作業スレッドへ仕事を出す（今触るのは `Arrangement`／`GlobalArrangement` だけで、COM は持たない）。(b) `BitmapSourceResource` は `WintfTaskPool` の作業スレッドで作られ、mpsc で UI スレッドへ移る（今の SAFETY 条件の文にもそう書いてある）。
**影響**: 4.3・4.5 で 60 個の SAFETY を同じ型で書き直すとき、「作る・使う・捨てる＝UI スレッド」を機械的に当てると事実と違う SAFETY ができる（型の検査では捕まらない）。また Revalidation Triggers に「COM を持つ Component を触るシステムが `par_iter`／`ComputeTaskPool` を使い始める」が無いので、② の後に前提が崩れても気付く手がかりが無い。
**提案**: SendSyncLedger の「SAFETY の形」で、スレッドの根拠を 2 つに分けて書くと決める。①スケジュールが UI スレッドに固定されていること、②その型を触るシステムが `par_iter`・`ComputeTaskPool`・`WintfTaskPool` へ仕事を出さないこと（例外は名指しで書く: `tree_system` の配置の伝播、`BitmapSourceResource`・`WicCore` の作業スレッド）。Existing Architecture Analysis の一文を直し、Revalidation Triggers に上の条件を 1 行足す。
**対応する要件**: 4.3, 4.5, 4.7
**根拠の場所**: design.md「Existing Architecture Analysis」の 4 つ目の項目、「SendSyncLedger > SAFETY の形」、「Revalidation Triggers」

## 設計の良い所

- **事実に足をつけた設計**: 公開の口の形（ipc の 8 か所・executor の 10 か所・`MessageLoop::run` の `&MSG` を読む使い手が 0）、wintf の `unsafe impl` が 22 ファイルに 55 個（ワークスペース全体では、除いてよい `areka-session` の試験用の 1 個を足して 56 個）、`Cargo.lock` から外れるのが 22 パッケージ（`sysinfo` が引くのは `windows` 0.62.2 だけ）、`main.rs:92`、行数（945・943・931 ほか）を、どれもコードと突き合わせて確かめられた。wintf の中の `WindowMessage` を executor と同じ欄の名前と型で置くので、試験 12 ファイル前後は `use` の 1 行を替えるだけで済み、試験の網を保ったまま窓の手続きの全部の道に手を入れられる。
- **panic の知らせを書く順と、残る危険の書き方**: 要の行を先に書いて flush してから積み上げを書き、記録の層は最後に呼ぶ。依存を足さず、二重の panic を避ける決まり（`unwrap` を使わない・`String` へ組み立てる）も書いてある。記録の層の中での再入の危険を「残る危険」として正直に書いている。なお `log_history` は自分の排他の中で tracing のマクロも本文の組み立ても走らせない決まりで、毒の錠も `into_inner` で開けるので、この危険が実際に起きる見込みは低い。

## 最終の判定

- **判定**: GO
- **理由**: 既存の層と依存の向き（executor → wintf → 本体、ipc は最下層）に沿っており、要件 1〜8 の受け入れ条件がすべて部品と試験に結び付いている。2 件の指摘は文の直しで済み、実装の道筋を変えない。
- **次の手順**:
  1. 設計の討議（`kiro-design-discussion`）で、上の 2 件と design.md の OPEN QUESTIONS 1〜7 を議題にする。
  2. 直した後に `/kiro-spec-tasks windows-rs-boundary-prep` でタスクを作る。

## 参考（重大ではない気付き）

- `roadmap.md` の C35 の約束 ⑶ は「本体の `main.rs` は 92 行の 1 行だけ」と書いているが、承認済みの要件 8.5 と設計は 2 行（`mod panic_report;` を含む）。C35 でほかに `main.rs` を触る spec は無いので衝突はしない。着地のときに roadmap の文を要件に合わせる。
- OPEN QUESTION 5（`examples/` と `crates/pilot/` を数えない）は、要件の討議で決まった除外（試験のファイル・試験の mod・`areka-shiori-testdll`）を広げる話なので、討議で決めてから数えのスクリプトに入れる。
- `draw_line_store_tests.rs`（943 行・増やせない）の `RefCell` → `Mutex` の置き換えは、`lock()` の後に `.expect(…)` を付けると rustfmt が行を折ることがある。置き換えの後に行数を確かめる。
- `zorder_pair.rs`（931 行）は SAFETY の書き直しで 1,000 行に近づく。設計に書かれた「余裕 69 行」を書き直しのタスクの完了の条件に入れる。

## 確かめた事実（コードとの突き合わせ）

| 設計の主張 | 確かめた結果 |
|---|---|
| ipc `lib.rs` 640 行・`frames.rs` 193 行・公開の口が `HWND`／`LPARAM`／`SEND_MESSAGE_TIMEOUT_FLAGS` を出す | 合う（`encode_hwnd_le`・`hwnd_from_u32`・`read_copydata`・`send_flags`・`send_copydata`・`send_copydata_response`・`send_request`・`send_copydata_detached`）。`send_flags` を ipc の外で使う所は 0 |
| executor の `WindowMessage` の欄・`get_instance_handle`・`new_ex(WINDOW_EX_STYLE)`・閉包が `Option<LRESULT>` を返す・`MessageLoop::run(&MSG)` | 合う。`MessageLoop::run` の使い手はどれも 2 つ目の引数を `_` で受ける |
| 13 本のスケジュールがすべて `SingleThreadedExecutor` | 合う（`ecs/world/mod.rs` の `single_threaded_schedules` と `set_executor`）。ほかの crate が足すスケジュールは試験の足場だけ |
| wintf の本番で `HWND(…)` を組むのは `zorder_chain_apply_os.rs:38` だけ（ほかは試験の mod の中） | 合う |
| wintf の `unsafe impl Send`／`Sync` が 22 ファイルに 55 個 | 合う。ワークスペース全体（pilot を除く）は 56 個で、残る 1 個は `areka-session` の試験用 |
| COM の受け手 3 つ（`#[implement]` が本線で 3）と、その中の `Rc`／`RefCell`／`Cell` | 合う |
| `human-panic` を外すと 22 パッケージが抜ける | 合う（`Cargo.lock` から計算） |
| `areka-kanade` の `idle_pump_test.rs` は手を入れずに組める | 合う（`hwnd_from_u32` の戻りをそのまま渡すだけで、型の名前を書かない） |
| 触らない crate（`areka-session`・`areka-kanade`・`areka-mcp`）の本番は ipc・executor の口を使わない | 合う（`areka-session` が使うのは `wintf::executor::spawn_local` だけで、形は変わらない） |

# Implementation Plan

- [x] 1. 記録の出口に「層の中」の印と包みを置く
- [x] 1.1 スレッドごとの「層の中」の印と、購読者全体を包む転送の包みを作る
  - スレッドごとの印と、その読み口（このスレッドが記録の層の中にいるか）を置く。印を立てる目印は、落ちるときに立てる前の値へ戻す（入れ子で外側の印を早く下ろさない・巻き戻しでも戻る）
  - 包みは購読者の 16 個のメソッドを全部内側へ転送し、設計の表の 10 個（通すかの判定 2 つ・出来事・区間の作成・欄の記録・つながり・入る・出る・番号の付け替え・閉じる）の間だけ印を立てる。呼び出し口の登録・水準の見込み・据えるときの知らせ・今の区間・型の問い合わせは印を立てずに転送し、非推奨の区間の破棄は閉じるへ回す
  - 型の問い合わせは自分の型なら自分を、ほかは内側を返し、`// SAFETY:` の注で約束を書く
  - 完了の姿: `areka-session` がビルドでき、印の読み口が公開され、包みが `tracing-core` 0.1.36 の購読者の全メソッドを実装している（既定の実装に任せたメソッドが無い）
  - _Dispatch: standard — 設計が表で形を示すが 16 個の転送と unsafe の転送を書き起こす_
  - _Requirements: 1.4, 1.5, 3.4, 3.5, 4.3_

- [x] 1.2 本番と試験で同じ積みを包んで据える組み立てにする
  - 今の 3 段の積み（標準出力の層・履歴の層・写しの層とそのフィルタ）を、土台を受け取る 1 か所の組み立てへ移し、その組み立ての中で包みを被せる
  - 本番のログの出口はその組み立てを土台そのままで呼んで据える（据え方は今と同じ全体の既定の受け手。一時の宛先は使わない）
  - 試験だけの口（`test-support` の下）を足し、試験だけの層 1 つを土台の直上に積んでから同じ組み立てを通して据える
  - 完了の姿: 本番の積みの型と順は今と同じで外側に包みが 1 つ増えただけになり、`log_history` の今の試験 4 ファイルと見張り（`with_default_guard_test.rs`）が緑
  - _Depends: 1.1_
  - _Dispatch: standard — 戻り値の型の縛り（impl の積み）が試してみないと分からない_
  - _Requirements: 3.2, 5.1, 6.4_

- [x] 1.3 印と包みの単体の試験を兄弟のファイルに置く
  - 印は既定で偽・目印を持つ間は真・落とした後は偽
  - 入れ子で内の目印を落としても外の目印の間は真のまま
  - 巻き戻しの中で印を立てて panic した後、外では偽（panic の受け手は差し替えない）
  - 片方のスレッドが目印を持つ間、もう片方のスレッドでは偽（順は通い路で決める）
  - 包みの型の問い合わせで内側の土台と包み自身の両方が取れ、水準の見込みが内側のまま転送される。配りの値は作らない
  - 完了の姿: 新しい兄弟の試験ファイルが `log_history.rs` から接続され、5 つの確かめが緑
  - _Depends: 1.1_
  - _Dispatch: mechanical — 期待値を設計の Testing Strategy が示す_
  - _Requirements: 3.4, 3.5, 4.3_

- [x] 2. panic の受け手を印で分け、層の中の panic を子のプロセスで固定する
- [x] 2.1 panic の受け手の本体の先頭で印を見て、層の中なら知らせのファイルだけ書いて戻る
  - 印が立っていれば知らせのファイルを書き、結果を捨てて戻る（記録は一切出さず、ほかの逃げ道も足さない）
  - 印が偽なら今のまま（ファイルの成否で error の記録を 2 通り）。受け手を据える口と前の受け手を呼ぶ順は変えない
  - 完了の姿: `panic_report_tests.rs` の今の 8 本が変更なしで緑
  - _Depends: 1.1_
  - _Dispatch: mechanical — 設計が分かれ道の形をそのまま示す_
  - _Requirements: 1.1, 1.2, 1.3, 1.6, 2.1, 2.2, 2.3, 2.4, 3.1, 3.3, 4.1, 4.2_

- [x] 2.2 層の中の panic を再現する子のプロセスの試験を兄弟のファイルに置き、直しの前の赤を 1 度示す
  - 試験だけの panic する層を置く。引き金は試験だけの出所の error の出来事。錠を持ったまま panic する形（静的な錠を毒に強い取り方で取る）と、錠の外で panic して以後の出来事でも panic し続ける形の 2 つ
  - 子の場面（無視つき・環境変数が無ければすぐ戻る）: 受け手を据えてから試験の口で積みを据え（本番と同じ順）、モードごとの手順を踏んで目印の行を出す。層の中の 2 形では巻き戻しの後に印が偽であることと、`get_log` の error の控えに受け手の記録が無いことを確かめる。ふつうの形では控えに panic の記録が在ることを確かめる
  - 親の試験 4 本（錠を持ったまま・錠の外・一時フォルダが無い・ふつうの panic）: 自分の試験の実行ファイルを 1 件だけ子として起こし、モード・`target` の下の一時の根を指す `TMP`／`TEMP`・`RUST_LOG` 外し・`RUST_BACKTRACE=0` を渡し、出力はファイルへ向ける。120 秒を過ぎたら子を止めて赤。成功の終わり・1 件通った・目印の行・標準エラーの `panicked at` と引き金の文・知らせのファイルの数と頭を確かめる（一時フォルダが無い場面ではファイル 0 個、ふつうの場面では標準出力の記録の行）
  - 受け手の分かれ道だけを一時的に外して親の試験を走らせ、錠を持ったまま形が時間の区切りで赤・錠の外の形が成功で終わらず赤になる出力を実装の記録に残す（外した形はコミットしない）。子 1 回の所要時間も 1 度測って記録に残す
  - 完了の姿: 親の試験 4 本が緑、直しの前の赤の出力と子 1 回の所要時間が実装の記録に在る
  - _Depends: 1.2, 2.1_
  - _Dispatch: standard, effort high — 子のプロセスと時間の区切りと libtest の写しの扱いを組む_
  - _Requirements: 1.1, 1.2, 1.3, 2.1, 2.3, 2.4, 3.1, 3.2, 3.5, 4.1, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9_

- [x] 3. 範囲と回帰を確かめる
  - `areka-session` と `areka` の試験、`log-capture-kit` の見張り（一時の根・既定の受け手の据え方・ファイルの長さ）が緑
  - 差分が `panic_report.rs`・`log_history.rs` とそれぞれの兄弟の試験ファイルと、`tracing-core` を直の依存に上げる `Cargo.toml` 2 つ・`Cargo.lock` だけで、`main.rs` に触れていない
  - 完了の姿: 上の試験の走りがすべて緑で、`git diff --stat main...HEAD -- crates Cargo.toml Cargo.lock` に出るのがちょうど 7 つ（`panic_report.rs`・`panic_report_reentry_tests.rs`・`log_history.rs`・`log_history_inside_tests.rs`・`Cargo.toml`・`crates/areka-session/Cargo.toml`・`Cargo.lock`）で、`Cargo.lock` の変更は `areka-session` の依存の `tracing-core` の 1 行だけ
  - _Depends: 1.2, 1.3, 2.1, 2.2_
  - _Dispatch: mechanical — 既存の試験を回して差分の範囲を見るだけ_
  - _Requirements: 3.1, 3.2, 3.3, 5.7, 5.8, 6.1, 6.2, 6.3, 6.4_

## Implementation Notes
- 1.1: `Marked` は 1.2 まで使われないので dead_code を避けて一時的に `pub struct Marked<S>(pub S)` にした。1.2 で `layers_on` から使ったら設計どおり非公開へ絞る。
- `cargo clippy -p areka-session --all-targets -- -D warnings` は依存のクレート（crash-report-kit・wintf-winmsg-executor・areka-shiori-host-ipc の bindings）でもとから落ちる。確かめは areka-session の診断だけを見る。
- `cargo test -p areka`（統合の試験を含む）は areka を立てる実機の試験（emo2_mcp_real_run ほか）まで走り、i686 の helper と机が要る。机なしで確かめるときは `cargo test -p areka --lib` か名前で絞る。
- `areka` は bin だけのクレート（lib が無い）。単体の試験は `cargo test -p areka --bin areka <名前>` で絞る。
- 2.2 直しの前の赤（受け手の `inside_layers()` の分かれ道だけを一時的に外して `cargo test -p areka --bin areka reentry_tests`・コミットしていない）: `test result: FAILED. 1 passed; 3 failed; 1 ignored; finished in 120.58s`。錠を持ったまま形は「子（lock-held）が 120 秒で終わらず止めた（受け手が固まった）」（子の標準出力は `running 1 test` と `has been running for over 60 seconds` だけ・標準エラーは空＝前の受け手の前で固まった）。錠の外の形は「子（outside-lock）が成功で終わらなかった: exit code: 0xc0000409」・標準エラーに `thread panicked while processing panic. aborting.`。一時フォルダが無い形も同じ abort で赤。ふつうの形は緑。
- 2.2 子 1 回の所要時間: lock-held の子を環境変数つきで直に走らせて実時間 1.52 秒（libtest の `finished in 1.09s`）。
- 2.2 控え（`get_log`）の本文は、受け手の `error!` の明示の `message =` の欄が書式の文を上書きするので「panic の文 event="panic" …」になる。控えの確かめは `event="panic"`（`record_panic` の 2 か所からしか出ない）と panic の文で行い、記録の行の文は標準出力で確かめる。
- 最終検証の全体テストで areka の `balloon_with_arrows_shows_the_arrows_where_the_screen_does`（GPU）が「描画面がまだ合成されていない」で 1 回赤、単独の回し直しで緑。この spec の範囲外の合成待ちの揺れ。完了時の棚卸で `areka-test-parallel-flakes` の件 6 へ申し送った（同じファイル・同じ形の揺れ）。
- 完了時にその場で解決: 完了の全体テストで wintf の `ecs::dola::direct_tests::an_unsubscribed_final_tick_does_not_mark_the_anim_wake_but_reads_the_end_value` が 1 回赤（`element-animation-easing` が足した試験）。同じファイルの 5 本が錠を取らずに起床の旗 ANIM を立て、錠を取って「旗が立たない」を見る試験と競っていた。全部の試験が同じ錠を取るようにした（本 spec の外の wintf の試験だけの直し）。

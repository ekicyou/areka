# Implementation Plan

- 口の型を替えると呼び手を直すまで crate がビルドできないので、crate ごとに「本番のコード」→「テスト」の順に進める。1 つの PR で一度に替える。

- [x] 1. 刻みを起こす仕組みを dola の時刻へ替える（wintf）
- [x] 1.1 締め切りを dola の時刻で預かり、判定の「今」を dola の時計で読む
  - 預かる締め切りを dola の時刻の 100ns の値で 1 つだけ持つ形にし、基準点を消す。番兵と取り違えない頭打ち・最も早い 1 つだけ残す・到来で倒す・錠を取らない、の振る舞いは今のまま保つ
  - 締め切りを dola の時刻で預ける口と、判定の「今」を dola の時刻で受け取る読み取りの口と判定の口へ替え、今からの長さで預ける口を足す。長さを締め切りに直す所は仕組みの中の 1 か所に閉じ、そこだけが `dola::now()` を読む
  - 本番の判定（毎フレームの刻み）が「今」を `dola::now()` で 1 度読んで渡す。刻みの診断・所要時間・表示の周期の待ちの `Instant` は変えない
  - wintf の中の dola と関係ない本番の呼び手（ツールチップの期限の適用・次のフレームで起こす所）を長さの口へ付け替える。ツールチップの中の時計と型と待ちの長さは変えない
  - ツールチップのモジュールの文書の例と `tooltip_demo` の例は 1.2 で直すまで赤のまま
  - 終わった姿: `cargo check -p wintf --lib` が通り、wintf の公開の口（預ける 2 つの口・読み取りの口・判定の口）に `std::time::Instant` が残らない
  - _Dispatch: standard — 口の形は設計が与えるが、原子操作の持ち方の付け替えと長さの直しを組む_
  - _Requirements: 1.1, 1.2, 1.5, 1.6, 2.1, 2.2, 2.3, 2.4, 3.1, 4.1, 4.2, 5.3_

- [x] 1.2 wintf のテストと例を新しい口へ直す
  - 締め切りのテスト（最も早い 1 つ・押し戻さない・早すぎる読み取りで残る・締め切りだけで空でない・締め切りなしは到来しない・過去の締め切りは次で到来）を dola の時刻へ書き換え、期待は変えない
  - 100ns の境（1 刻み前は未到来・その時刻で到来）と、長さを締め切りに直す所（250ms を足す・長さ 0 はそのまま・最大の長さは端で止まり番兵と取り違えない）のテストを足す
  - 判定の口とドラッグの 3 つのテストの「今」を `dola::now()` へ書き換え、期待は変えない
  - `examples/tooltip_demo.rs` のすぐ起こす 3 か所と 1 秒の待ちを長さの口へ、ツールチップのモジュールの文書の例のコードを同じ形へ直す
  - 終わった姿: `cargo test -p wintf`（文書のテストを含む）が緑で、`tooltip_demo` の例がビルドできる
  - _Depends: 1.1_
  - _Dispatch: mechanical — 期待値と形を設計が与える型の書き換えとテストの追加_
  - _Requirements: 1.5, 2.1, 2.4, 4.1, 4.2, 4.3, 5.4_

- [x] 2. dola の締め切りを写し替えずに預ける（areka-runtime）
- [x] 2.1 (P) 吹き出しの表示の相と文字の現れる時刻の相が、預ける時刻を返して預ける
  - 吹き出しの表示の相の待ちの判断が、残りの長さでなく預ける時刻（締め切りとフレームの時刻＋上限の早い方）を返す。いつ預け・すぐ起こし・預けないかの判断は変えない
  - 列の頭の知らせの時刻を、フレームの時刻＋（頭の待ちと上限の短い方）として返す判断を置く。頭の待ちの判断そのものは変えない
  - 文字の現れる時刻の相の判断が、預ける時刻（合図の時刻とフレームの時刻＋上限の早い方・合図が過ぎていれば預けない）を返す
  - 待ちの上限は dola の長さで 1 時間のまま保つ。預ける所はどちらも返った時刻をそのまま預ける 1 行にし、`Instant::now()` を読まない
  - 終わった姿: `cargo check -p areka-runtime --lib` が通り、2 つの相のファイルに `std::time::Instant` と `Instant::now() +` が残らない
  - _Boundary: BalloonVisibilityWake, TextRevealWake_
  - _Depends: 1.1_
  - _Dispatch: standard — 純判断の戻りを長さから時刻へ替え、預ける所の配線を直す_
  - _Requirements: 1.3, 1.4, 3.3_

- [x] 2.2 areka-runtime のテストを時刻の形へ直し、遅れが無いことを示す
  - 共有の旗の錠を `frame::test_support` へ移し、crate の中で共有の旗を読むテストが同じ 1 つの錠を取る
  - 2 つの相の判断のテストの期待を、長さから「フレームの時刻＋同じ長さ」の時刻へ書き換える（上限で切る場合も含め意味は変えない）
  - 上限で切らないとき、返る時刻が締め切り・列の頭の時刻・合図の時刻そのものであることの単体テストを足す（共有の旗を使わない決定論のテスト）
  - 文字の層を偽のフレームの時刻で進めたあと、および吹き出しの表示の相に表示ライフサイクルの信号を送って回したあと、合図の時刻で読み取ると到来になる配線の確かめを置く（共有の旗の上では「含まれる」側だけを主張する）
  - 終わった姿: `cargo test -p areka-runtime` が緑で、遅れが無いことの単体テストと 2 つの配線の確かめが通る
  - _Boundary: BalloonVisibilityWake, TextRevealWake, TestRewrites_
  - _Dispatch: standard — 配線の確かめは既にある試しの支えに合わせて組む_
  - _Requirements: 1.3, 1.4, 4.3, 4.4_

- [x] 3. dola と関係ない呼び手を長さの口へ付け替える（wintf の外）
- [x] 3.1 (P) 文字入力の見張りの溜めの期限を長さで預ける
  - 見張りの期限を「期限までのミリ秒」の長さでそのまま預け、新しく読んだ `Instant` と足し合わせる形を消す。見張りの中のミリ秒の時計と期限の値は変えない
  - 見張りのテストの期限の到来の確かめを、dola の「今」に同じ長さを足した時刻での読み取りへ書き換える
  - 終わった姿: `cargo test -p areka-input` が緑で、本番の見張りのファイルに `Instant` の輸入が残らない
  - _Boundary: CharWatchArm_
  - areka-input は本番とテストの両方で areka-runtime を引き、`frame_test_support.rs` も test-support の機能で一緒にビルドされるので、areka-runtime 側（2.1・2.2）が済んでから走る
  - _Depends: 2.2_
  - _Dispatch: mechanical — 呼び方の 1 行と、テストの型の書き換え_
  - _Requirements: 2.2, 2.3, 3.3, 4.3_

- [x] 3.2 (P) 文字の層のテストの旗の掃き方を dola の「今」へ直す
  - 共有の旗を掃く読み取りの「今」を `dola::now()` へ書き換え、期待は変えない
  - 終わった姿: `cargo test -p areka-emo-text` が緑
  - _Boundary: TestRewrites（areka-emo-text の文字の層のテストだけ）_
  - _Depends: 1.1_
  - _Dispatch: mechanical — 型の書き換えだけ_
  - _Requirements: 4.3_

- [x] 4. (P) 時計の入口の決まりを `tech.md` に書く
  - 「dola クレート依存」の節に、dola の時刻の「今」は `dola::now()` からだけ読むこと（割り込み時刻の系統を呼ぶのは dola の時計の実装だけ・機械の検査は置かない）を書く
  - 刻みを起こす仕組みが締め切りを dola の時刻で預かり、dola の締め切りは時刻で、dola と関係ない呼び手は長さで預け、判定の「今」は `dola::now()` であることを書く
  - dola と関係ない時刻（入力・所要時間のログ・刻みの診断・待ち・SHIORI の予算・IPC・暦）は今の時計のままでよいことを書く
  - 終わった姿: `tech.md` の該当の節に上の 3 点が載っている
  - _Boundary: TechRule_
  - _Dispatch: mechanical — 文面を設計が与える文書の追記_
  - _Requirements: 3.1, 3.2, 5.1, 5.2_

- [x] 5. ワークスペース全体で確かめる
  - `cargo test --workspace`（文書のテスト・`tick_wake::arm_deadline(` の綴りを探す見張り・1,000 行の番人を含む）と wintf の examples のビルドが緑
  - `crates/` の本番のコードで割り込み時刻の系統を綴るのが dola の時計の実装 1 か所だけであること、刻みを起こす仕組みの呼び手に `arm_deadline(Instant` と `Instant::now() +` が残らないことを grep し、結果を記録する
  - 終わった姿: 全体のテストが緑で、grep の結果（件数とファイル）が実装の記録に残っている
  - _Depends: 1.2, 2.2, 3.1, 3.2, 4_
  - _Dispatch: mechanical — 決まった確かめの実行と記録_
  - _Requirements: 3.2, 3.3, 5.4, 5.5_

## Implementation Notes

- 範囲外の赤: `areka-runtime` の `film_playback_e2e_tests::{shell,balloon}_films_play_from_the_real_reader_to_the_composer` が film_playback_e2e_tests.rs:125 で落ちる（alpha.webp の画素が 254 でなく 255）。この spec は webp も film も触っておらず、土台の d6673bea7 で image-webp を git 取り込みから crates.io 0.2.5 へ替えたのが元と見られる。完了の棚卸で扱う
- 全体の確かめ（grep）: `crates/` の本番のコードで割り込み時刻の系統（`Query(Unbiased)?InterruptTime(Precise)?`）を綴るのは `crates/dola/src/time/clock.rs` の 1 ファイルだけ（4 行目の use と 11 行目の呼び出しの 2 件）。`arm_deadline(Instant` は 0 件。`Instant::now() +` は 19 件あるが、刻みを起こす仕組みへ `Instant` を渡すものは 0 件（`tooltip_demo.rs:443` は自分の比べ用で預けるのは `arm_after(wait)`・`tooltip/mod.rs:91` は文書の例・`tick_bridge.rs:388` は `#[cfg(test)]`・残る 16 件は刻みと関係ない待ち）
- 全体の確かめ（テスト）: `cargo build -p wintf --examples` は緑。素の `cargo test --workspace --no-fail-fast` は 15605 通過で、赤は上の webp の 2 件と、i686 と今の機械の arch の `areka-shiori-host.exe` が建っていないための 29 件だけ（綴りの見張り・1,000 行の番人は緑）。i686 を建てて赤の所だけ走らせ直すと 24 件が緑になり、残る 5 件（`areka-ghost` の `shiori4_helper_e2e_test`）は x86_64 の helper が無いため。どちらの成果物も `tools/test-all.ps1` が先に建てるので、最後の確かめ（`/kiro-validate-impl` の全体テスト）で見る
- 最後の確かめ（`tools/test-all.ps1`）: 24 段のうち赤は「x64 workspace tests」の 1 段だけで、落ちたのは上の webp の film の 2 本だけ。この 2 本はこの spec の外の申し送りとして扱うと開発者が決めた（原因は土台の d6673bea7 が image-webp を固定版から crates.io 0.2.5 へ替えたこと）。完了の棚卸で起票する。ほかに申し送るのは 2 点: `background-result-tick-wake/brief.md:83` に、外した範囲（`switch_assets.rs`・`install/worker.rs` の `Instant::now`）の記述が残っていること、wintf の公開の口の型が替わったのでリリースノートに載せること
- 完了の棚卸: その場で解決 0 件・申し送り 2 件（webp の film の赤 2 本 → `balloon-webp-names` の brief・古くなった重なりの記述と変わった口 → `background-result-tick-wake` の brief）・起票 0 件。wintf の公開の口の型の変化は PR の本文に載せ、v0.2.0 のリリースノートが拾う

# Implementation Plan

> 直す行・替え方・直した後の文・テストの組み立てと判定は `design.md` の C1〜C8 と T1〜T6 に在る。ここには順番と、終わったと分かる形だけを書く。
> 並べて進める印 `(P)` は付けない。足すテストは、本番のコードを一時的に壊して赤を見る。同じ作業フォルダーで別のタスクが同時に組み立てると、巻き込まれて赤になる。
> 「触ったクレートのテスト」は `cargo test -p <クレート>` を指す。全体テストは `/kiro-complete` の 1 回だけで、ここでは走らせない。
> 対象のクレートは Windows でだけ組み立てられる。実装は Windows の机で行い、5.2 には GPU が要る。

- [x] 1. 着手前の数え直しと前提の確かめ
  - 今の `main` で、番号の残る行（C1 の正規表現で 67）、印の結果を捨てる所（7）、`event` の手書きの絞り込み（42 のうち 39 を替える）を数える。違えば設計の C1・C3・C6 の表を先に直す
  - 降ろす所の 2 か所を、設計の後に着地した spec が変えていないかを見る。変えていれば C4 の呼び出しの位置を合わせる
  - 「確かめていない前提」の表のうち、ソースを読むだけで分かるものを確かめ、テストを走らせて分かるもの（`None` の欄・`ShellDirMissing`・降ろすのに失敗する台本・記録の文・取り込みの警告・`BalloonWiring`）は、どのタスクで分かるかを控える
  - 直す文の頭 12 字ほどを `crates/`・`tools/`・`doc/` で引き、字面で読む所が増えていないことを見る
  - 完了の形: 数えた値と、前と違った点（無ければ「違い無し」）が、このファイルの Implementation Notes に書かれている
  - _Dispatch: standard — 数えの違いを読み取り、設計の表へ反映する判断が要る_
  - _Requirements: 1.5, 7.3_

- [x] 2. ゴーストと実行系を降ろす測りと記録を 1 つの部品にする
- [x] 2.1 実行系を降ろすのに失敗したときの記録を、今のコードのままテストで固定する
  - 失敗させる台本の関数を、テストの支えのファイルへ移して 2 つのテストで使う（写しを作らない）。余った取り込みを消す
  - T3 を足し、本番のコードを変えずに緑になることを見る
  - 降ろすのに失敗しない・記録が 2 件でないときは、「確かめていない前提」の直し方に従って台本を作り直す
  - 完了の形: T3 が今の本番のコードで緑になり、失敗の記録 1 件と所要の記録 1 件を、この順で確かめている
  - _Boundary: C4_
  - _Dispatch: standard — 失敗の道が本当に通るかを確かめながら組み立てる_
  - _Requirements: 4.2_
- [x] 2.2 部品を作り、2 か所の呼び手を替える
  - C4 の部品を足し、ゴーストの切り替えと実行系の組み直しから呼ぶ。`ms` の欄を持たない 3 つ目の失敗の記録は触らない
  - T4 を足す。T3 と T4 を、「赤にする手」のとおり 1 つずつ壊して赤を見てから戻す
  - 完了の形: 2 か所とも部品を呼び、T3・T4 と `areka-session` のテストが緑で、降ろす所の測りの写しが残っていない
  - _Boundary: C4_
  - _Dispatch: standard — 2 つの呼び手で戻り値の型が違う部品をつなぐ_
  - _Requirements: 4.1, 4.2, 7.1_

- [x] 3. `areka-session` の記録のテストと取り込みを直す
- [x] 3.1 フォールバックの起動の記録の中身をテストで固定する
  - T1（成功）と T2（シェルのフォルダが無いための失敗）を足す。記録の取り出しは 2 本で共有する
  - 席の欄が記録に在ったときは、判定だけを合わせずに止めて報告する（要件と食い違うため）
  - 「赤にする手」を 1 つずつ当てて赤を見てから戻す
  - 完了の形: T1・T2 が緑で、段・件数・席の欄が無いこと・ゴーストの欄が空であること・失敗の理由を確かめている
  - _Boundary: C2_
  - _Dispatch: standard — 失敗の道に着くことを確かめながら起動の組み立てを作る_
  - _Requirements: 2.1, 2.2_
- [x] 3.2 記録の控えが古い順に返ることをテストで固定する
  - T5 を足す。自分が積んだ番号だけで判定する
  - 並びを逆にして赤を見てから戻す
  - 完了の形: T5 が緑で、逆順にすると赤になることを見ている
  - _Boundary: C2_
  - _Dispatch: mechanical — 組み立てと判定を設計が決めている_
  - _Requirements: 2.3, 2.4, 2.5_
- [x] 3.3 要求の型の取り込み元をそろえる
  - C7 と「File Structure Plan」のとおりに、2 ファイルの取り込みの行を替え、取り次ぎを無くす
  - 使っていない取り込みの警告が出たら、「確かめていない前提」の直し方に従う
  - 完了の形: 起動の側が 2 つの型を定義元から直に取り、`cargo check -p areka-session --all-targets` に新しい警告が無い
  - _Boundary: C7_
  - _Dispatch: mechanical — 取り込みの行を設計のとおりに替えるだけ_
  - _Requirements: 5.1, 5.2_

- [x] 4. 起動中の印を植えた結果を 7 か所で確かめる
  - C3 の 7 か所を、書けなければ赤になる形に替える（`areka-session` と `areka` のテスト）
  - 印を植える関数の頭に、いつも失敗を返す 1 行を一時的に入れ、7 か所を通るテストがどれも「起動中の印を書けない」の文で赤になることを見て戻す
  - 完了の形: 結果を捨てる所を引いて 0 行で、2 つのクレートのテストが緑
  - _Boundary: C3_
  - _Dispatch: mechanical — 7 か所とも同じ 1 行の替え方_
  - _Requirements: 3.1, 3.2, 3.3_

- [x] 5. 可視性の記録の行を拾う関数を 1 つにする
- [x] 5.1 文に語を含む記録を全部返す関数を、ログ捕捉のクレートに足す
  - C5 の関数を公開し、「ちょうど 1 件」を求める既存の関数の絞り込みもこれを使う
  - T6 を足し、件数を切って赤を見てから戻す
  - 完了の形: T6 と `log-capture-kit` のテストが緑で、`Cargo.toml` は 1 つも変わっていない
  - _Boundary: C5_
  - _Dispatch: mechanical — シグネチャと判定を設計が決めている_
  - _Requirements: 4.4_
- [x] 5.2 3 つの写しを消して呼び手を替え、使っていない配線を試験台から外す
  - 目印の定数を 1 つ置き、`areka-runtime` と `areka` の呼び手をすべて 5.1 の関数へ替える。余った取り込みを消す
  - 試験台から `BalloonWiring` とその説明を外し、説明を残る資源の理由に書き直す
  - 試験台を使う 4 ファイルを、GPU の在る机で走らせる。記録が増えたら「確かめていない前提」の直し方に従う
  - 完了の形: 試験台を使う 4 ファイルが GPU の在る机で緑、写しの関数を引いて 0 行、`areka-runtime`・`areka` のテストが緑、`cargo check -p areka-runtime --features test-support` に新しい警告が無い
  - _Boundary: C5_
  - _Depends: 5.1_
  - _Dispatch: standard — 2 つのクレートにまたがる統合で、試験台の変化を確かめる_
  - _Requirements: 4.3, 4.4, 4.8_

- [x] 6. 記録を `event` で絞る手書きを共有の関数へ寄せる
- [x] 6.1 メニューのテストの 22 か所を替える
  - C6 の表のうち `menu/` の行を替える。中身が同じ手元の関数は消し、余った取り込みを消す
  - 判定の値・文・段の条件を変えない。0 件を見る所は、名の綴りが前と同じことを差分で見る
  - 完了の形: `menu/` に手書きの絞り込みが残らず（名の頭や集まりで絞る所は除く）、`areka` のテストが緑
  - _Boundary: C6_
  - _Dispatch: mechanical — 8 つの形と場所を設計が表で決めている_
  - _Requirements: 4.5, 4.8_
- [x] 6.2 残りの 17 か所を替える
  - C6 の表のうち `menu/` でない行を替える。書けない 3 か所は今のまま残す
  - 完了の形: 替えた所が 6.1 と合わせて 39、残した所が 3 で、`areka` のテストが緑
  - _Boundary: C6_
  - _Dispatch: mechanical — 8 つの形と場所を設計が表で決めている_
  - _Requirements: 4.5, 4.6, 4.8_

- [x] 7. 失敗の文と記録の文から仕様の名と番号を消す
- [x] 7.1 本番の記録の文と、本体・置き場のテストの 40 行を直す
  - `areka-runtime` の記録の文 7 行、`areka-placement` のテスト 4 行、`areka` のテスト 29 行を、C1 の決まりと表のとおりに直す
  - テストが引く字面（C1 に挙げた 4 つ）を残す。コメントは直さない
  - 前のタスクで行番号が動いているので、直す行は番号でなく C1 の正規表現で探す
  - 完了の形: この 6 ファイルを C1 の正規表現で引いて 0 行、3 つのクレートのテストが緑
  - _Boundary: C1_
  - _Dispatch: mechanical — 直した後の文を設計が決めている_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 7.1_
- [x] 7.2 ログ捕捉のクレートの見張りのテストの 27 行を直す
  - C1 の決まりと表のとおりに直す。行を増やさない（987 行のファイルが在る）
  - 完了の形: この 7 ファイルを C1 の正規表現で引いて 0 行、`log-capture-kit` のテスト（見張りを含む）が緑
  - _Boundary: C1_
  - _Dispatch: mechanical — 直した後の文を設計が決めている_
  - _Requirements: 1.1, 1.2, 1.3_

- [x] 8. テストの説明を中身に合わせる
  - C8 の 3 か所の説明を、設計の文に替える。テストの判定は変えない
  - 完了の形: 分岐の説明の 2 か所（ファイルの頭と見出し）が「descript を除く 7 分岐」になり、起動オプションの説明が印の無い場合に触れていない
  - _Boundary: C8_
  - _Dispatch: mechanical — 替える文を設計が決めている_
  - _Requirements: 6.1, 6.2_

- [x] 9. まとめの確かめと開発文書の更新
  - 13 ファイルを C1 の正規表現で引いて 0 行、印の結果を捨てる所 0 行、可視性の写し 0 行、`event` の残し 3 か所を、もう 1 度まとめて数える
  - `zorder_branch_coverage_test_support.rs` が共有の関数を呼ぶままであることを見る
  - 開発文書のログ捕捉のクレートの節に、足した関数を書く
  - `cargo check --workspace --all-targets` に新しい警告が無いことと、書式の検査が通ることを見る。差分に消えたテストが無く、足したテストが 6 本であることを数える
  - 完了の形: 数えた値が Implementation Notes に書かれ、開発文書に関数の名が在り、触った 5 つのクレートのテストが緑。要件 7.2 の全体テストは `/kiro-complete` で走らせて満たす
  - _Dispatch: mechanical — 数えと文書の 1 行だけ_
  - _Requirements: 1.1, 3.3, 4.7, 7.1, 7.2, 7.3_

## Implementation Notes

### タスク 1（数え直し・HEAD `42c8ddb45`）

- 結果は**違い無し**。設計の C1・C3・C4・C6 は直していない。
- 番号の残る行（C1 の正規表現・13 ファイル）: 67 行。内訳は `areka-runtime` 7、`areka-placement` 4、`areka` 29、`log-capture-kit` 27。
- 印の結果を捨てる所: 7 か所。場所と行番号は C3 のとおり。
- `event` の手書きの絞り込み: 42 か所・30 ファイル。替えるのは 39（`menu/` 22・ほか 17）、残すのは 3。
- C6 の表の外にも、テストに 10 か所在る（`file_drop_wiring_tests.rs`・`panic_report_tests.rs`・`reactor/seat_icons_tests.rs`・`seat_cues_tests.rs`・`seat_extra_boot_tests.rs`・`settings/settings_tests.rs`・`taskbar_button/thumbnail_tests.rs`）。要件の件 4 の表に無い場所なので触らない。まとめの数えは C6 の表の場所だけで行う。
- 降ろす所の 2 か所: 設計の後に着地した spec は `areka-session` を変えていない。C4 の呼び出しの位置も変えない。
- 直す文を字面で読む所: 増えていない。C1 に挙げた 4 つの字面だけである。
- 「確かめていない前提」のうち、走らせて決めるもの: `None` の欄と `ShellDirMissing` はタスク 3.1、降ろすのに失敗する台本は 2.1、記録の文 `"{failed}"` は 2.2、取り込みの警告は 3.3、`BalloonWiring` は 5.2。ソースで見た限り、どれも前提のとおりである。

### タスク 2.1

- `script_without_unload` で起こした実行系は、実行系だけを降ろす道でも `Err` を返す（前提のとおり）。台本の作り直しは要らなかった。
- 赤は、本番の所要の記録を `if result.is_ok()` で包んで見た。設計の T3 の「赤にする手」は、部品ができる 2.2 で当てる。

### タスク 2.2

- 記録の文を `"{failed}"`・`"{done}"` で渡しても、捕まえた文は同じ字になる（前提のとおり）。
- T4 の 2 つ目の「赤にする手」は、モジュールを移す代わりに `target:` で出所を変えて見た。

### タスク 3.1

- 前提の 2 つ（`tracing` は `None` の欄を記録しない・シェルの無い根ではフォールバックも `ShellDirMissing` で失敗する）は、どちらも前提のとおりだった。
- 席の欄が無いことは `field("seat")` で見る。`field_str` は文字列でない値を `None` で返すので、数の席が載っても見逃す。

### タスク 3.3

- `ghost_switch.rs` の `use` を私有にしても、使っていない取り込みの警告は出ない（前提のとおり）。

### タスク 4

- 印を植える関数の頭に、いつも失敗を返す 1 行を入れると、7 か所を通るテストがどれも「起動中の印を書けない」の文で赤になった（合わせて 14 件）。1 行は消した。
- **範囲外の不安定なテスト（完了の棚卸で扱う）**: `crates/areka/src/runtime_tests/alloc_talk_tests.rs` の `a_long_talk_leaves_nothing_beyond_a_short_one` が、並べて走らせると赤になることがある。
  - 走り: `cargo test -p areka` の全部で 2 回のうち 1 回赤、`alloc_talk_tests::` の 5 本だけを並べて 1 回赤、1 本だけ（`--test-threads=1`）で 1 回緑。
  - 差の値: 長い → 短いと短い → 短いの残りが、1 回目は 0 と +164、2 回目は +164 と -164。増え続けるのではなく、164 バイトの確保と解放が、数える区間の境をまたいでいるように見える（推定）。
  - この枝の差分は原因でない: 数える区間で走るのはトークだけで、この枝が変えた本番のコード（降ろす所の部品と取り込みの行）は区間の中で走らない。`main` で同じ走りをして比べてはいない。
  - `emo-text-color-glyph-reuse`（#780）が、同じ足場の区間の始めと終わりに `drop_unused_pictures` を足している。調べるならここから。
  - 1 行を入れて壊した走りだけ、`alloc_talk_ways_tests.rs` の 2 本（164 バイトと 768 バイト）と `jpeg_headers_are_read_in_one_pass`（10 秒の上限。`areka-test-parallel-flakes` の件 12 に起票済み）も赤だった。768 バイトの方の理由は分かっていない。

### タスク 5

- `BalloonWiring` を試験台から外しても、記録は増えない（前提のとおり）。試験台を使う 29 本の記録を外す前後で取り、どちらも 1486 件だった。段・出所・文を比べ、違いは所要時間の値だけだった。
- 試験台を使う 4 ファイルの 29 本は、GPU の在る机で全部走り、緑だった。
- 窓を出すテストを `gui_` に分ける直し（棚卸のブランチの `4f7368e04`）を、この枝に先に取り込んだ。同じ直しは #782 で `main` に入っている。
- **全体テストの段 `gui tests` は、通しではまだ 1 度も走っていない**（2026-12-25）。`/kiro-complete` で赤になったら、この spec の範囲の外でも原因を直してこの枝の PR に含め、並走しているセッションへ原因とコミットを伝える。

### タスク 6.1

- `menu/` の 22 か所を替えた。残る `event` の欄の読みは、名の頭で絞る所・2 つの名の集まりで絞る所・1 件目の名を見る判定の 3 つで、どれも C6 の表の外である。
- `alloc_talk_*` の不安定さがまた出た（`cargo test -p areka` の全部で 1 回）。赤は `alloc_talk_shiori_tests.rs` の `a_second_silent_second_change_round_trip_leaves_no_live_bytes` と、`alloc_talk_tests.rs` の `one_allocation_carried_out_of_the_second_talk_turns_the_residue_cage_red`。1 本だけで走らせるとどちらも緑だった。全体テスト（`tools/test-all.ps1`）は、この 3 つの組を別のプロセスに分けて回す。
- 同じ走りで `hostile_texts_of_full_size_are_converted_in_linear_time`（3 秒の上限）も赤だった。`areka-test-parallel-flakes` の件 12 に起票済みである。

### タスク 6.2

- `menu/` でない 17 か所を替えた。6.1 と合わせて 39、残したのは 3 か所（`roots/edit_tests.rs` の 2 か所と `install/desk_overwrite_tests.rs` の 1 か所）である。
- `alloc_talk_*` の不安定さがまた出た（`cargo test -p areka` の全部で 1 回）。赤は `alloc_talk_ways_tests.rs` の `one_allocation_carried_out_of_the_balloon_timeout_turns_the_residue_cage_red` と `a_long_decorated_talk_leaves_nothing_beyond_a_short_one`。2 本だけで走らせると緑だった。

### タスク 7.1

- 番号を消すと文が短くなり、`frame_shell_box_align_tests.rs` の `assert_eq!` 3 か所を rustfmt が 1 行にまとめた。中身は同じである。
- 対象の 13 ファイルの外の記録の文に、要件の番号が残っている: `crates/areka-runtime/src/frame/drain_resnap_first_show.rs` 244、`crates/areka-placement/src/chain_realign.rs` 438・534。要件の Out of scope なので直していない。

### タスク 9（まとめの確かめ・HEAD `f0ee5eb4d`）

- 番号の残る行（C1 の正規表現・13 ファイル）: 67 行から 0 行。
- 印の結果を捨てる所: 0。可視性の行を拾う写し: 0。C6 の表のうち手書きのまま残した所: 3。
- `zorder_branch_coverage_test_support.rs` は共有の `code_only` を呼ぶままで、この枝で変わっていない。
- 消した `#[test]` は 0、足した `#[test]` は 6（T1〜T6）。先に取り込んだ GUI テストの直しは、31 本の名前を `gui_` に変えて `#[ignore]` を付けただけで、本数は変わらない。
- テスト（すべて失敗 0）: `areka-session` 1205、`areka-runtime` 1830、`areka-placement` 1623、`log-capture-kit` 163、`areka` 2318。
- `cargo check --workspace --all-targets` と書式の検査は通り、警告は `bindings.rs` の分だけである。
- full suite: left to /kiro-complete（要件 7.2）。

### 完了時の棚卸

- 完了時にその場で解決（2 件）:
  - 記録の文に残る要件の番号 3 か所（`drain_resnap_first_show.rs`・`chain_realign.rs`）を消した。
  - C6 の表の外の手書きの絞り込み 10 か所のうち 9 か所を `events_named` に替えた。`file_drop_wiring_tests.rs` の 1 か所は並びの位置を引くので残した。
- 申し送り（2 件）: `alloc_talk_*` の揺れを `areka-test-parallel-flakes` へ、`shut_down_timed` を `property-catalog-lists` へ。
- 起票: 0 件。

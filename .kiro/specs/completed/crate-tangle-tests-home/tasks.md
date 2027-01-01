# Implementation Plan

> どのタスクも、終わった時点で次の 4 つが成り立つ。各タスクの説明では繰り返さない。
>
> - 根のワークスペースの `cargo check --workspace --all-targets` が、1.2 で控えた数より警告を増やさずに通る。
> - 触ったクレートのテストが `cargo test -p <クレート>` で通る。テストの関数の名前・本体・期待する値・印は変えない。変えてよいのは要件 3.1 が挙げる所だけである。
> - 本番のコードは変わっていない。変えてよいのは、テストの宣言の行と、テストの条件か `test-support` の付いた所だけである。
> - 移したファイルは `git mv` で移してあり、同じコミットの直しは `use`・宣言・道の行に限ってある。移したファイルを名指す見張りの例外表と、テストが読む台帳の道も、同じタスクで直してある。依存の行を変えたタスクは、`Cargo.lock` も同じコミットに入れる。
>
> 行き先の正本は `research.md` 14 章の対応表、支えの行き先の正本は `design.md`「移す支えの行き先」である。移した先で赤になったときは `design.md`「Error Handling」の表で扱い、置き場が決まらないテストは移さずに報告する。行き先か前提が表と変わったら、そのタスクの中で表を直す。
>
> タスクは上から順に行う。`(P)` は、隣の `(P)` と触るファイルが重ならないことを表す。

- [x] 1. 着手の前の数え直しと控え
- [x] 1.1 4 つの木のテストと支えを数え直し、対応表を今の形に直す
  - 今の作業ブランチの 4 つの木のファイル・`#[test]` の本数・支えを数え、14 章の表と比べて、増えたもの・減ったものを要件 1 の決まりで直す
  - 支えを通して使う物も数えて、理由の欄を書く。決まらないテストは移さずに、理由と案を開発者へ報告する
  - 完了の形: 14 章の表に 4 つの木の全部のファイルが在り、行の本数の合計が数えた総数と一致する
  - _Dispatch: standard — 増えたテストの置き場を決まりで判断する_
  - _Requirements: 1.1, 1.2, 1.3, 1.5, 1.7, 1.8_

- [x] 1.2 前の一覧と前の値を控え、突き合わせのスクリプトを作る
  - `cargo test --workspace -- --list` と `--list --ignored` の出力を実行ファイルごとに分けて `target\` の下へ控える。使った引数・ターゲット・環境を `research.md` に書く
  - `crate-survey measure` の JSON、警告の数、背骨のクレートの `test-support` の行と `[dev-dependencies]` の行も控える
  - 14 章の表で前の名前を読み替え、後の一覧と多重集合で比べる使い捨ての Python のスクリプトを `target\` の下に作る。コミットしない
  - 完了の形: 同じ一覧どうしを空の表で比べると差が 0 件になり、1 行消した一覧と比べると不足が 1 件と出る
  - _Dispatch: standard — 分けたファイルの読み替えを含む突き合わせを組む_
  - _Requirements: 3.3, 3.4, 7.1_

- [x] 1.3 木を名指す物・`src/` を読むテスト・ほかの spec との重なりを一覧にする
  - 4 つの木の場所かモジュールの名前を名指す見張り・道具・台帳・文書・コメントと、クレートの `src/` を読むテストを、ワークスペース全体から検索して `research.md` に一覧を作る
  - 見張りを「道を書いた例外表」「本番だけを調べる」「テストのソースも調べる」に分け、直すタスクの番号を付ける。設計が挙げた 2 本のほかに、テストのソースも調べて範囲から外れる見張りが在れば、範囲を足さずに開発者へ報告する
  - 走っているほかの spec と触るファイルの重なりを数え、在れば開発者へ報告する。重なりを理由に止まらない
  - 完了の形: `research.md` に、分類とタスクの番号が付いた一覧と、重なりの表が在る
  - _Dispatch: standard — 見張りが何を調べるかを読んで分ける_
  - _Requirements: 6.1, 6.7, 8.4_

- [x] 2. どのクレートからも引く支えを下へ移す
- [x] 2.1 記録を読む関数を `log-capture-kit` へ移す
  - 設計の「read」が挙げる関数を、名前・引数・戻りを変えずに移し、クレートの根から公開する。`capture_logs` も移す
  - 使う側の `use` をすべて新しい道へ直す。前の道の再公開は残さない。関数の中に埋まっている `refusals` と `level_count` は、呼ぶ側に同じ名前の薄い関数を残し、テストの本体を変えない
  - `readonly_body_tests.rs` と `readme_body_tests.rs` の見張りの範囲に `log-capture-kit` を足す。判定と期待する値は変えない
  - 完了の形: 4 つの木に、記録を読むだけの関数の定義が無く、本体と `log-capture-kit` のテストが通る
  - _Dispatch: standard — 埋まっている関数の切り出しと、多くの使う側の直しがある_
  - _Requirements: 4.4, 4.5, 4.6, 3.1, 6.2_

- [x] 2.2 emo2 の検体の取得を `sample-ghost-kit` へ移す
  - 設計の「emo2」の 4 つの関数を、中身を変えずに移し、使う側の `use` を直す。`switch_rig`・`switch_rig_of` は本体に残す
  - 2 本の見張りの範囲に `sample-ghost-kit` を足す
  - 完了の形: 4 つの関数の定義が `sample-ghost-kit` だけに在り、本体と `sample-ghost-kit` のテストが通る
  - _Dispatch: mechanical — 設計が口を示した関数の引っ越しと `use` の直し_
  - _Requirements: 4.1, 4.3, 4.5, 4.6, 6.2_

- [x] 2.3 ほかのクレートのソースを読むマクロ `crate_source!` を areka-runtime へ移す
  - マクロと、それを試す 2 本のテストを一緒に移す。`crate_path` の再公開は持たせず、使う側は元の持ち主から引く
  - 本体の `[dev-dependencies]` に `areka-runtime` の `test-support` を直接足す
  - `engage` の見張りの範囲に areka-runtime を足す
  - 完了の形: マクロの定義が areka-runtime だけに在り、areka-runtime・areka-session・本体のテストが通る
  - _Dispatch: mechanical — 設計が行き先と使う側を示している_
  - _Requirements: 4.1, 4.3, 4.6, 5.2, 6.2_

- [x] 2.4 本体の落ちの報告の据え付けを `crash_report_tests.rs` へ移す
  - areka-session の同じ名前のファイルと同じ形にし、確かめのテスト 1 本も一緒に移す
  - 完了の形: `runtime_tests/mod.rs` に据え付けが無く、確かめのテストが新しい場所で通る
  - _Dispatch: mechanical — areka-session の同じ形のファイルに倣う_
  - _Requirements: 2.3, 3.6, 3.7_

- [x] 3. areka-runtime の `placement_tests/` を、試す物を表す場所へ移す
  - 測りの記録・置き直し・組の持ち越しの 3 ファイル（14 本）を、試すファイルの隣へ移して本物の親から宣言する
  - 遷移の判定器と実機のログの確認（177 本）を、1 つのまとまりとして `transition_judge_tests/` へ移す
  - 判定器を引く `frame_transition_*` の道、手順のテストが文字列で持つ道と使い手に見せる走らせ方、行数の見張りの例外表の道を直す
  - 目安に近い `transition_judge_tests.rs`（999 行）と `transition_judge.rs`（982 行）の行数を数える。1,000 行を超えたら、例外表へ足さずにテーマで兄弟のファイルへ分ける
  - 完了の形: areka-runtime に `placement_tests/` が無く、`cargo test -p areka-runtime` の本数が前と同じである
  - _Dispatch: mechanical — 対応表どおりの改名と道の直し_
  - _Requirements: 2.2, 2.5, 2.7, 6.2, 6.3_

- [x] 4. 本体の `placement_tests/` を areka-runtime と本体へ分ける
  - 重ね順の枝の見張りと支え（4 本）・測りの回数（5 本）・測りの雛形（3 本）を areka-runtime の本物の親の隣へ移し、本物の親から宣言する
  - 本体の `examples/` の字面を読む 1 本を、本体の隣のファイルへ分ける
  - 自分のクレートになったファイルは相対の `include_str!` で、ほかのクレートのファイルは `crate_source!` で読む
  - 完了の形: 本体に `placement_tests/` が無く、12 本が areka-runtime で、1 本が本体で通る
  - _Dispatch: standard — ファイルを分け、読む道をクレートごとに書き分ける_
  - _Requirements: 1.2, 1.5, 1.6, 2.4, 2.5, 2.7_

- [x] 5. areka-runtime と areka-placement のテストを移す
- [x] 5.1 相を回す土台の支えを areka-runtime の `test-support` へ移す
  - 設計の表で行き先が areka-runtime の 5 組（GPU の World の土台・倍率の知らせの土台・切替の部品・台帳の読み・台本の再生）を移す。検体の道は引数で受け取り、記録の捕捉は呼ぶ側が包む
  - 元のテストのファイルには、同じ名前で「捕まえて支えを呼ぶ」だけの関数を残し、テストの本体を変えない
  - `balloon_visibility` の `phase` を外へ開く条件を、テストか `test-support` にそろえる
  - 本番の `frame/switch.rs` は 988 行ある。足す宣言に説明のコメントを付けず、1,000 行を超えないことを数える
  - 完了の形: `cargo check -p areka-runtime --features areka-runtime/test-support` が通り、支えの定義が 1 か所だけに在って、本体のテストが通る
  - _Dispatch: standard — 埋まっている組み立てを、受け取る形に切り出す_
  - _Requirements: 4.1, 4.3, 4.5, 4.9, 5.8_

- [x] 5.2 席の並びの確保を数える 2 本を areka-placement へ移す
  - 先に、数える確保器を areka-placement の `lib.rs` にテストの条件で据え、`alloc-count-kit` をテストの依存に足し、依存する側の名簿に加える。確保器を据えた形で前からあるテストが通ることを確かめてから、2 本を移す
  - 2 本の見張りの範囲に areka-placement を足す
  - 足した前提の宣言を対応表に書く
  - 完了の形: `listing_*` の 2 本が、期待する確保の数を変えずに areka-placement で通る
  - _Dispatch: standard — 確保器の前提をまだ組んで確かめていない_
  - _Requirements: 1.2, 1.5, 3.6, 3.7, 6.2_

- [x] 5.3 `runtime_tests/` のうち areka-runtime だけで組める 20 本を移す
  - 置き場の違うテストが混ざる 6 ファイル（適合の支え・台帳・切替の 2 ファイル・倍率の知らせ・可視・台本の影響）は、対応表のとおりテストの単位で分ける。行が多く残る側の履歴を保つ
  - `remembered` の 3 本は、同じ名前のファイルが在るので対応表の別の名前にし、x64 だけで組む印を保つ
  - 本物の親から宣言し、足りない `use` だけを足す。`frame/switch.rs` に足す宣言は 5.1 と同じ扱いにし、行数を数える
  - 完了の形: 20 本が areka-runtime で通り、本体の `runtime_tests/` に同じ名前のテストが残っていない
  - _Dispatch: standard — テストの単位で分け、支えの届く範囲を合わせる_
  - _Requirements: 1.2, 1.5, 2.5, 2.6, 2.7, 3.6_

- [x] 6. 背骨の足場と、その上のテストを areka-session へ移す
- [x] 6.1 足場 `SpineHarness` を areka-session の `test-support` へ移す
  - 検体の取得・フォルダの道・記録の捕捉をトレイト `SpineKit` で受け取る形にする。World・登録する系・席・欄の落ちる順は変えない
  - 足場の小さな関数の支えも移し、足場を受け取るものにだけ型の引数を付ける
  - areka-session の `test-support` に、足場が直接使う 4 つ（`areka-emo-compose`・`areka-emo-text`・`areka-placement/test-support`・`dola/test-support`）を足す。`sample-ghost-kit` と `log-capture-kit` は `[dependencies]` に置かない
  - 本体に `Emo2` の実装と別名 `SpineHarness` を書く。まだ移っていない子は、6.3 で消すまでの間だけ、本体の `runtime_tests/` で別名を通して受ける
  - 完了の形: `cargo check -p areka-session --features areka-session/test-support` が通り、足場の上の本体のテストが、`use` のほかを変えずに通る
  - _Dispatch: standard — 設計がトレイトの形を示しているが、公開と依存の配線がある_
  - _Requirements: 3.1, 4.1, 4.8, 4.9, 4.10, 5.1, 5.8_

- [x] 6.2 areka-session に確保器を据え、先に 8 本を通す
  - 数える確保器を areka-session の `lib.rs` にテストの条件で据え、テストの依存 `alloc-count-kit` と `dola` の `test-support` を足し、依存する側の名簿に加える。足した宣言を対応表に書く
  - `spine_tests/` を作り、`Emo2`・別名・子の宣言を置く。何もしないときの確保のテスト 5 本と、起動の確かめ 3 本を移す
  - 確保のテストが失敗の文から除く呼び出し元の綴りを、areka-session の名前に替える。確保の見張りの例外表の道も直し、件数を保つ
  - 完了の形: 8 本が期待する値を変えずに areka-session で通る
  - _Dispatch: standard — 確保の前提を新しい実行ファイルで成り立たせる_
  - _Requirements: 1.3, 2.8, 3.1, 3.6, 3.7, 6.3_

- [x] 6.3 足場の上の残りのテストを `spine_tests/` へ移す
  - 台本・並び・時限の窓・適合・表示などの 56 本と、その支えを移す。適合の台本の支えの名前は変えない
  - 四つのスコープの 1 本だけは、本体の `menu` の結線を使うので、`menu_four_scope_tests.rs` へ分ける
  - 走査の見張りと台帳が名指す道を直す
  - 完了の形: 足場の上の 64 本が areka-session で、1 本が本体で通り、本体に足場の子を受ける仮の宣言が残っていない（確保を数える 3 組を除く）
  - _Dispatch: mechanical — 6.2 で通した形に、残りのファイルを足す_
  - _Requirements: 1.3, 1.5, 2.5, 2.8, 3.1, 6.2_

- [x] 7. 席を使うテストを areka-session へ移す
- [x] 7.1 `session_tests/mod.rs` に残る支えを、使う場所へ移す
  - 定義のファイルを書く `write_descript` を areka-session の `test-support` へ、ファイルの木を作る 6 つと記憶を読み書きする 4 つを本体のテストの条件の下へ移す。受け口へ流す `play_into` は、本体の席の合図の支えに足す
  - `put_memory` と `reservation` は、areka-session の元の場所から直接引く。使う側の `use` をすべて直し、再公開は残さない
  - 完了の形: `session_tests/mod.rs` に在るのが、子の宣言と、起動の設定を読む 2 つの支えだけである
  - _Dispatch: mechanical — 設計の表どおりの引っ越しと、多くの `use` の直し_
  - _Requirements: 4.1, 4.2, 4.3, 4.6_

- [x] 7.2 `seated_frame_tests/` を作り、状態の知らせの 20 本を移す
  - バルーンの可視の知らせ 5 本・状態の報告 11 本・窓の状態 4 本を移す。まだ組んで確かめていない形なので、1 ファイルを先に組んでから残りを移す
  - areka-session の `[dev-dependencies]` に `areka-emo-atlas` を足す。状態の報告の段のテストと、7.3 の切替の仕上げのテストが使う
  - `mod.rs` は子の宣言だけを持つ。子は自分の `use` を書き、areka-runtime の親を写したファイルは作らない
  - 完了の形: 20 本が areka-session で通り、`seated_frame_tests/mod.rs` に `use` の行が無い
  - _Dispatch: standard — 代わりの親が配っていた名前を、子ごとに書き下ろす_
  - _Requirements: 1.3, 1.7, 2.6, 2.8, 3.6, 3.8, 5.2_

- [x] 7.3 切替の相の 47 本を `seated_frame_tests/` へ移す
  - 切替の本体・仕上げ・読み直し・席の組・カーソル・最前面のテストを移す。子のテストを自分で宣言している組は、その組のまま移す
  - カーソルの 1 本のために、areka-input のテスト用の定数 2 つを外へ開く。本体の生成物 `bindings.rs` は変えない
  - 目安に近い `switch_finish_tests.rs` の行数を数え、1,000 行を超えたらテーマで分ける
  - 完了の形: 47 本が areka-session で通る
  - _Dispatch: standard — 入れ子の組と `use` の書き下ろしがある_
  - _Requirements: 1.3, 1.7, 2.8, 3.2, 3.8, 6.3_

- [x] 7.4 フレームを通す 28 本を `seated_frame_tests/` へ移す
  - 付け替え・時間切れの知らせ・動きの順・倍率の知らせ・可視・シェルの箱のテストを移す。`Cage` を持つ組は 1 つのまとまりで移し、公開を広げない
  - 動きの順の 1 本は、x64 だけで組む印を保つ
  - 完了の形: `seated_frame_tests/` の 95 本が areka-session で通る
  - _Dispatch: standard — 親と子で支えの置き場が違う組を移す_
  - _Requirements: 1.3, 1.7, 2.8, 3.6, 3.8_

- [x] 7.5 位置の記憶を起動へ通す 13 本を、`boot_seam` の隣へ移す
  - 最小のゴーストを作る支え `MinimalGhost` も移し、areka-session のテストの条件の下に置く
  - 完了の形: 13 本が areka-session で通り、`MinimalGhost` が外へ公開されていない
  - _Dispatch: mechanical — 対応表どおりの引っ越しと、隣のファイルからの宣言_
  - _Requirements: 1.2, 2.5, 2.7, 4.2_

- [x] 7.6 strict の再生の支えと、残りの 10 本を持ち主の隣へ移す
  - strict の再生と記録の読みを areka-session の `test-support` へ移す。記録の捕捉は呼ぶ側が包み、記録の型は水準・出所・欄の列から作る
  - 終了の予定 2 本・読み直しの状態 2 本・台帳の並び 2 本・strict の判定 3 本・重ね順の結線 1 本を、試すファイルの隣へ移す
  - 同じファイルから分かれる本体の 2 本（台本の検査の再生・`main.rs` の字面）は、本体の部品の隣へ移す
  - 相対の道で読む `doc/` とソースの道を直す
  - 完了の形: 10 本が areka-session で、2 本が本体で通る
  - _Dispatch: standard — 支えの切り出しと、ファイルの分けがある_
  - _Requirements: 1.2, 1.5, 1.6, 2.5, 4.1, 4.3_

- [x] 8. 本体に残るテストを `runtime_tests/` から出す
- [x] 8.1 確保を数える 3 組を `talk_alloc_tests/` へ移す
  - 3 組の 25 本と支えを移す。中のモジュールの名前は変えない。確保の見張りの例外表の道を直し、件数を保つ
  - 完了の形: 3 組の 25 本が、`tools/test-all.ps1` と同じ名前の絞り込みで本体の実行ファイルから選ばれて通る
  - _Dispatch: mechanical — フォルダの引っ越しと道の直し_
  - _Requirements: 1.6, 2.3, 3.6, 6.3, 6.4_

- [x] 8.2 本体の系を使う残りの 21 本を移し、`runtime_tests/` を消す
  - 検体の束 2 本・台帳の一致 5 本・台本の影響 10 本を、試す本体の部品の隣へ移す
  - 最前面の一生 3 本と値の書き込みの口 1 本を、新しい `body_switch_tests/` へ移す
  - 代わりの親の 9 ファイルと `runtime_tests/` を消す
  - 完了の形: 本体に `runtime_tests/` が無く、21 本が本体で通る
  - _Dispatch: standard — 代わりの親を消した後の `use` を書き下ろす_
  - _Requirements: 1.6, 1.7, 2.1, 2.3, 2.7, 4.2_

- [x] 9. `session_tests/` を持ち主と本体の新しい場所へ分ける
- [x] 9.1 読み直しの要求の 11 本を areka-session へ移す
  - 読み直しの土台を areka-session の `test-support` へ移す。根のフォルダと預かり物は呼ぶ側が渡す。記録の捕捉か一時フォルダが要る関数は、テストのファイルに同じ名前で薄く残す
  - 本体の机を使う 2 本は `body_switch_tests/` へ分ける
  - 完了の形: 11 本が areka-session で、2 本が本体で通る
  - _Dispatch: standard — 土台を、検体と一時フォルダを受け取る形に切り出す_
  - _Requirements: 1.2, 1.5, 3.1, 4.1, 4.3, 4.9_

- [x] 9.2 切替の要求の 7 本と再起動の 8 本を areka-session へ移す
  - 切替の要求の土台を、9.1 と同じ受け取り方で areka-session の `test-support` へ移す。同じ名前のファイルが在るので、テストは対応表の別の名前にする
  - 本体の机を使う 1 本と、本体の系を登録して 2 度起動する 1 本は、`body_switch_tests/` へ分ける。後の 1 本が使う `boot_round` と `shutdown_bounded` も一緒に移す
  - まだ `session_tests/` に在るファイルと支えを使い合う所は、支えを `pub(crate)` に広げて `use` を直す。写しは作らない
  - 完了の形: 15 本が areka-session で、2 本が本体で通る
  - _Dispatch: standard — 土台の切り出しと、ファイルの分けがある_
  - _Requirements: 1.2, 1.5, 2.6, 3.1, 4.1, 4.3_

- [x] 9.3 本体の部品を試す 49 本を、その部品の隣へ移す
  - 起動の設定 38 本と、その支え 2 つを `cli` の隣へ移す
  - モジュールの読み込みの決まり 1 本・系の登録の順 3 本・終了の流れ 3 本・共有シェルの記憶 4 本を、対応表のとおり部品の隣へ移す
  - 共有シェルの記憶の支え `remember_shell` は、切替のテストも使う。`pub(crate)` に広げて `use` を直し、写しは作らない
  - 完了の形: 49 本が本体で通り、起動の設定の支えがテストの条件の下だけに在る
  - _Dispatch: mechanical — 対応表どおりの引っ越しと宣言の直し_
  - _Requirements: 1.6, 2.3, 2.5, 4.2_

- [x] 9.4 切替・起動を本体の系で通す 40 本を `body_switch_tests/` へ移す
  - バルーンの属性・スコープの矩形と倍率・シェルのツールチップ・strict・切替・切替の記憶と失敗・読み直し・シェルとバルーンの切替のテストを移す。切替のファイルの中の支えは、そのファイルに残す
  - 残した支えのうち、9.5 で `body_rule_tests/` へ移る読み取り専用の走りのテストも使うものは、`pub(crate)` に広げて `use` を直す
  - 完了の形: `body_switch_tests/` の 48 本が本体で通る
  - _Dispatch: mechanical — フォルダの引っ越しと `use` の直し_
  - _Requirements: 1.6, 1.7, 2.3_

- [x] 9.5 本体のソースを調べる 11 本を `body_rule_tests/` へ移し、`session_tests/` を消す
  - 台詞の印・記録の決まり・読み取り専用・終了の期限・書き込みの失敗・説明書のテストを移す
  - 見張り 2 本の範囲が、設計の表の「足すクレート」を全部含むことと、1.3 の一覧の見張りが移したファイルを 1 本も欠かさず調べることを確かめる
  - 完了の形: `crate-survey` の `test_trees` が 0 件で、11 本が本体で通る
  - _Dispatch: standard — 見張りの範囲を一覧と 1 つずつ照らす_
  - _Requirements: 1.6, 2.1, 2.3, 2.4, 6.2_

- [x] 10. 使われない支えと依存を外し、本番に入らないことを確かめる
  - 移した支えのうち、どのテストも使わないものを消す。ほかのクレートが使わなくなった `test-support` の物を、テストの条件の下へ戻す（倍率の支え `display_scaling_test_support` を含む）
  - 本体の `[dev-dependencies]` に、本体のソースが使う下のクレートの `test-support` を直接付ける。ソースが名指さなくなった依存の行と、連鎖の説明のコメントを消す
  - `Cargo.lock` と `THIRD-PARTY-NOTICES.md` を今の道具で作り直す。外のクレートと版は変えない
  - `test-support` の行ごとに、使うコードを 1 つ以上 `research.md` に書く。前後の行を並べ、増えたものに理由を添える
  - 完了の形: areka-interface・areka-placement・areka-runtime・areka-input・areka-session が、自分の `test-support` だけを付けた形で 1 つずつ組め、`cargo build --release -p areka` が通り、`cargo tree -p areka -e normal` に検体・記録の捕捉・確保の計数・落ちの報告のクレートが出ない
  - _Dispatch: standard — 使われているかを 1 つずつ確かめて外す_
  - _Requirements: 2.9, 4.7, 4.9, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.8, 5.9, 5.10_

- [x] 11. 門・道具・文書を直し、前後を突き合わせる
- [x] 11.1 (P) 木と向きの上限の行を足す
  - 許す値の表に、設計の「limits」のとおり `test_tree_lines` の上限 0 と、背骨の上向きの依存 0（本番とテスト）の行を足す
  - 一度だけ `src/` に `session_tests/` を作り、門が赤になることを確かめて戻す
  - 完了の形: `crate-survey gate` が 0 件で通り、試しに作った木では赤になったことを `research.md` に書いてある
  - _Boundary: limits_
  - _Dispatch: mechanical — 設計の表どおりの行を足す_
  - _Requirements: 2.1, 5.7, 7.3, 7.4_

- [x] 11.2 (P) 台帳・文書・steering・コメントを着地した形に直す
  - 1.3 の一覧のうち残っている台帳・文書・コメントの道を、対応表で書き換える。過去の記録と未完了の spec の文書は変えない。別の物を指す `ukadoc-survey` の例と、ほかのクレートの自分の木の名前も変えない
  - `structure.md` の本体の節から 3 つの木の項を消して残る 3 つのフォルダを書き、背骨の各クレートの節の `test-support` とテストの依存の説明を直す
  - `structure.md` の兄弟のファイルの決まりの隣に、設計の「置き場の決まり」の 4 点を 1 か所だけ書く
  - 完了の形: 4 つの木の道とモジュールの名前を検索して残るのが、過去の記録・未完了の spec・今は無い例として書いた所だけであり、台帳の検査のテストが通る
  - _Boundary: 文書の直し_
  - _Dispatch: mechanical — 設計が文の中身と対象を示している_
  - _Requirements: 6.6, 6.7, 6.8, 7.5, 7.6_

- [x] 11.3 確保の 3 組が 1 本も走らないときに、全体テストの道具を赤にする
  - `tools/test-all.ps1` の確保の 3 組の段だけで、終了コードが 0 でも走った本数が 0 なら赤にし、組の名前を ASCII の 1 行で出す。ほかの段の判定は変えない
  - 当たらない名前を一度だけ渡して赤になること、正しい 3 つの名前で緑になることを確かめる。道具に新しい引数は足さず、同じ段を呼ぶ使い捨てのスクリプトを `target\` の下に置いて走らせる
  - 11.1 と 11.2 が同じソースの下を変える間はテストを組み直すことがあるので、並べて走らせない
  - 完了の形: 3 組の段が正しい名前で緑、当たらない名前で赤になる
  - _Dispatch: mechanical — 設計が判定の式と文を示している_
  - _Requirements: 6.4, 6.5_

- [x] 11.4 `main` を取り込み、前後の一覧と数を突き合わせて報告を書く
  - 最新の `main` を取り込む。4 つの木に新しいテストが在れば同じ決まりで移し、対応表に足す。数が変わったら、取り込んだ `main` で前の一覧と前の値を取り直す
  - 後の一覧を 1.2 と同じ条件で取り、スクリプトで突き合わせる。後のクレートが対応表と同じことも確かめる
  - 木ごとの行き先と本数・クレートごとのテストの数・`test-support` と `[dev-dependencies]` の行・`test_tree_lines` の前後を `research.md` に書く
  - 完了の形: 余り・不足・総数の差・`#[ignore]` の差がどれも 0 件で、`crate-survey gate` が 0 件で通り、areka-interface・areka-placement・areka-runtime・areka-input・areka-session・本体・触った道具のクレートのテストが通る
  - _Depends: 11.1, 11.2, 11.3_
  - _Dispatch: standard — 取り込みで増えたテストの置き場と、差の原因を判断する_
  - _Requirements: 1.4, 2.4, 3.2, 3.3, 3.4, 3.5, 3.9, 7.1, 7.2, 7.4, 8.1, 8.2, 8.3, 8.5_

## Implementation Notes

- 1.1: `ghost_session_restart_tests.rs` の areka-session へ行く 8 本のうち 6 本は `emo2_balloon` を使う（2.2 で先に移る）。`emo2_root`・`emo2_balloon_root` は areka-runtime へ移る `measure_bake_count_tests.rs` も使う。
- full suite: left to /kiro-complete（全タスク共通）。
- 1.2: 前の控えは `target\tangle-tests\before\`、突き合わせは同じフォルダの `match.py`。分けるファイルの行き先の名前を表で変えたら、`match.py` の `SPLIT` も変える。11.4 で `list.sh after` を回す前に `after\` を消す（途中で失敗すると古い一覧が残る）。警告の前の数は 350。
- 1.3: 木の外の 102 ファイルが `crate::session_tests::…` を引く。`use` でなく本体の中で呼ぶ所は `research.md` 16.3 の表。移すときのコメントの直しは 16.5（11.2 は木の道に加えてファイル名だけの検索もする）。本体の根へ移した支えは `ukadoc-survey` の候補の入力に入るので、移した後に `cargo test -p ukadoc-survey` も回す。
- 1.3（開発者への報告）: `log-capture-kit` と `sample-ghost-kit` へ移る関数は、自分のクレートを飛ばす見張り（`with_default_guard_test.rs`・`sample_path_guard_test.rs`）の範囲から出る。見張る綴りは 1 つも含まないので、範囲は足さない。
- 2.1: `level_count` は呼ぶ側の書き方が変わらないので、薄い関数を残さず直接引く。1 つのファイルだけが使う、名前の違う読み手（`warnings`・`count_of` など）と、4 つの木の外の同じ名前の私有の関数は、設計の一覧に無いので残す。
- 2.1: 本体のテストを回す前に `cargo build -p areka-shiori-host --target x86_64-pc-windows-msvc` で中継を建てる（無いと `the_shiori_setproperty_request_…` が赤になる。この作業場では建て済み）。
- 2.1: `structure.md` の Log Capture Kit の Modules の行（532 行目の近く）に `read.rs` が無い。11.2 で足す。
- 2.2: 道は `sample_ghost_kit::emo2::…`（クレートの根では公開しない）。`crates/areka-placement/src/sample_test_support.rs:3` のコメントが本体の `sample_test_support.rs` を同じ役の窓口として名指すので、11.2 で `sample_ghost_kit::emo2` に直す。
- 2.2: `target\nar-samples\fetched\` の検体が無いと `sample-ghost-kit` の 3 本が赤になる。この作業場にはほかの作業場から写し、検算の値が合うことを確かめた。
- 2.3: `crates/areka/Cargo.toml` の「配置の支えは連鎖で開く」のコメントは、10 で `areka-placement` を直接付けるときに消す。
- 4: 11.2 で直すコメント: `areka-placement/src/measure_template_tests.rs:17-20`（後の場所は `areka-runtime/src/assets_measure_template_tests.rs` と `areka/src/main_examples_shell_parse_tests.rs` の 2 つ）・`measure_test_support.rs:1`・`test_support.rs:329`・`structure.md:306`。
- 5.1: `cargo test -p areka-runtime` の `(lib test)` に「使われない」の警告が 3 つ出る（`FRAME_AT`・`shell_built`・`balloon_built`）。使うテストが 5.3 で移れば消える。5.3 の終わりに 0 を確かめる。機能がまとめて付くワークスペースの 350 では見えないので、以後のタスクも、触ったクレートの `(lib test)` の警告を別に見る。
- 5.1: 移すときに要る薄い関数: `frame_scale_notice_integration_tests.rs` のトレイト `Emo2Cage`（分けた両側に要る）・`frame_visibility_integration_tests.rs` の `boot_wiring`・`script_impact_tests.rs` の `play`。`frame/switch.rs` は 992 行。
- 5.1: `consumer_ledger_test_support.rs` のモジュールの説明に、足した `tag`・`row_covers`・`cues_of` が無い（11.2）。
- 5.3: 両側に残す薄い関数は「捕まえて支えを呼ぶ」だけにする。記録の絞り込みや判定が入っていたら、写しになる前に `log-capture-kit` の読み手（`warn_or_worse` など）へ替える。
- 5.3: 11.2 の台帳は、`frame_scale_notice_integration_tests.rs` を名指す 5 か所（`property.toml`・`shiori.toml`）に areka-runtime の側のファイルも足す（場面 ⑴⑵⑶⑹ が移った）。
- 5.3: 本体に残した `frame_visibility_integration_tests.rs` の使わない `use` は、子が `use super::*` で受け取る。7.x で一緒に移す。
- 6.1: 確保を数える `alloc_talk_shiori_tests` の赤は、移す前のコードでも出る。同じ条件で並べて比べると、赤の出た走りは移す前（5.3 のコミット）が 24 回中 4 回、移した後が 24 回中 8 回だった。差の値（±164・±768・−1,092 など）と赤になるテストは両方で重なる。頻度の差は、この回数では有るとも無いとも言えない。原因は `alloc-talk-cage-flakes` の持ち場。8 本の組を 6 本ずつ並べて走らせると、約 5 分に 1〜3 回再現する（申し送り）。
- 6.1: 8.1 まで、`runtime_tests/spine_children.rs` が確保を数える 3 組の仮の親を務める。その `use` の並びが、`spine_tests/mod.rs` の出発点になる。
- 6.2: `spine_tests/mod.rs` は子を `#[path]` なしで、ファイルの名前のまま宣言する（`boot_smoke_tests` は `spine_boot_smoke_tests` になった）。6.3 で移すファイルは、`super::conformance_support` のような短い名前の参照を確かめる。
- 6.2: areka-session のテストの所要が 305 秒から 437 秒へ延びた。ほかのビルドと重なっていたので、数える確保器のせいかは分からない。次の走りで見る。
- 6.3 の前に `main`（PR #937〜#939）を取り込んだ。4 つの木と、その支えに変更は無い。areka-shiori-client のテストは増減と改名が在るので、11.4 の前後の突き合わせでは、この crate の差を `main` の分として扱う。
- 6.3: areka-session のテストの所要は、足場の 64 本だけで 83 秒、残りの 1,204 本で 471 秒（ほかの走りと並べて測った）。延びは、移した本数の分とほかの走りの負荷で説明がつく。
- 6.3: 足場を移した後の確保を数える 2 組（ways・shiori）を 1 回ずつ走らせ、赤 3 本の値は −768・+164・−1,092 だった。移す前から出ている値である。
- 7.1: 支えの引き先は、`areka_session::descript_file_test_support`（`write_descript`）・`areka_session::session_end::test_support`（`put_memory`・`reservation`）・`crate::file_tree_test_support`・`crate::memory_test_support`・`crate::seat_cues::test_support`（`play_into`）。`write_descript` は、この時点では本体だけが使う。10 で、areka-session の側の使い手が在るかを確かめる。
- 7.2: `seated_frame_tests/` の形。`mod.rs` は `#[path]` なしの子の宣言だけを持ち、子は `areka_runtime::<道>::*` と、足りない名前の `use` を自分で書く。元の `super::test_support` は `areka_runtime::<部品>::test_support`、`super::super::test_support` は `areka_runtime::frame::test_support` になる。関数の本文の中にも出るので、本文も探す。
- 7.2: 11.2 の後も、未完了の spec の `surface-restore-event/design.md:290` は、移す前の `runtime_tests/frame/status_report_tests.rs` を名指したままである（ほかの spec の文書は変えない）。完了のときに申し送る。
- 7.3: 見張り `bindings_visibility` は `pub use …bindings…` を禁じる。ほかの crate のテストが要る束縛の値は、`test-support` の部品の `pub const` で開く。
- 7.3: 本体の `bindings.rs` の使われない定数の警告は、テストのビルドでだけ止める（`main.rs` の `mod bindings;` の `cfg_attr`）。
- 8.1: 未完了の spec の文書が、移す前の `crates/areka/src/runtime_tests/alloc_talk_*` を名指している（`alloc-talk-cage-flakes/brief.md:14`・`areka-test-parallel-flakes/brief.md:107-108`・`backlog-canon-store`〔design.md:444・research.md:115〕・`sakura-time-directives/design.md:151`・`dressup-change-events/design.md:788`）。新しい置き場は `crates/areka/src/talk_alloc_tests/`。7.2 の件と合わせて、完了のときに申し送る。
- 8.2: 消えた `runtime_tests/` を名指す未完了の spec の文書は、`grep -rn "runtime_tests/" .kiro/specs --include=*.md` で引ける（`consumer_ledger_agreement_tests.rs`・`script_impact_tests.rs`・`property_set_ports_tests.rs` など）。完了のときに、対応表（research.md の 14）を添えてまとめて申し送る。 `session_tests/` と、移したファイルの元の名前でも引く（`balloon-delete`・`install-package-type`・`shell-companion-balloon`・`update-check-options` など）。
- 8.2: `property_set_ports_tests` の宣言は `pub(crate)` のままである。使い手の `ghost_session_shell_tooltips_routes_tests.rs` が 9.x で `body_switch_tests/` へ移ったら、ただの `mod` に戻し、`use` を `super::` にする。
- 11.2 への追加: areka-runtime の `consumer_ledger.rs:40` と `consumer_ledger_agreement_tests.rs:4` は `body_register_consumer_ledger_tests.rs` を、areka-session の `seated_frame_tests/switch_stay_on_top_tests.rs:6` は本体の `body_switch_tests/frame_stay_on_top_lifecycle_tests.rs` を指すように直す。
- 9.1: 土台の形は `Rig::new(root: &Path, held: Box<dyn Any>)`。預かり物は構造体の最後の欄に置き、最後に落とす。テストの側の `rig` は一時フォルダを作って渡すだけ、`refuse` は捕まえて `log_capture_kit::refusals` へイベントの名前を渡すだけにする。
- 9.2: `ghost_session_switch_tests` と `ghost_session_restart_twice_tests` の宣言は、フォルダをまたぐ間だけ `pub(crate)` である。9.4・9.5 で使い手が同じフォルダに揃ったら、ただの `mod` と `super::` に戻す。 9.5 の後も `ghost_session_switch_tests` は `pub(crate)` のままにする。`body_rule_tests/readonly_run_tests.rs` が別のフォルダから使うからである。
- 9.5: 完了の報告に載せる見張りの範囲の差は、1.3 の 2 つ（`with_default`・`sample_path`）のほかに 3 つ在る。本番のファイルだけを読む見張り（終了の期限・`winhttp`・刻みの起こし）は、log-capture-kit の `read.rs` と sample-ghost-kit の `emo2.rs` を読まなくなった。どちらのファイルにも、見張る語は無い（research.md の 16.7）。
- 10: 本体のソースは areka-interface の `test-support` の物を 1 つも使わないので、その行は付けなかった（要件 5.2・5.4）。設計の表とタスクの文も直した。11.2 の `structure.md` は、着地した形（research.md の 17）から書く。
- 10: 11.2 で直すコメントが 3 つ増えた。areka-runtime の `frame/drain_resnap.rs` の終わり近くの `runtime_tests/`、`frame_shared_test_support.rs` と `frame_persist_test_support.rs` の頭の「本体が使う」である。
- 11.4: 7.6 で入れ子の `mod doc_tables` を外したので、`records_match_check_script_diagnostics` のモジュールの道が対応表と違った。関数の名前・本文・印は同じなので、要件 3.1 の内として対応表に理由を書いた。
- 11.4: PR の前に `main` が進んでいたら、取り込んでから、変わったクレートの前の一覧を取り直して突き合わせる（要件 3.5・8.5）。
- full suite: left to /kiro-complete。`tools/test-all.ps1` は、確保の 3 組の段だけを切り出して確かめた（research.md の 19）。
- 最終の検証: PR の本文に 1 行書く。`frame_scale_notice_integration_tests.rs`・`strict_judges_tests.rs`・`zorder_wiring_tests.rs` は支えを切り出したので、git の既定の閾値では移動に見えない（`-M30` で見える）。
- 最終の検証: `areka-shiori-client` のテストは、i686 の `areka-shiori-host` と `areka-shiori-testdll` を先に組まないと 6 本が赤になる。組んだ後は全部緑だった。
- 最終の検証（範囲の外）: `.claude/agents/perf-review.md:47` は `-p areka` で `transition_atomicity_tests` を走らせるが、そのテストは前から areka-runtime に在るので 0 本しか当たらない。完了の棚卸で扱う。
- 最終の検証: `areka-runtime/src/frame/switch.rs` は 996 行、`transition_judge_tests.rs` は 999 行である。次に行を足す spec は、1,000 行の見張りに当たる。

- 完了時に `main`（PR #932・#940・#941）を取り込んだ。4 つの木に足されたテストは無い。新しいテストの 6 つのファイルが `crate::session_tests` から支えを引いていたので、`log-capture-kit` と `file_tree_test_support` へ直した。ソースのテストの名前と `#[ignore]` は、取り込んだ `main` と 1 本ずつ一致した（余りも不足も 0）。全体のコンパイルの警告は 350、門は超過 0 件。
- 完了時にその場で解決（1 件）: `.claude/agents/perf-review.md` の `transition_atomicity_tests` の走らせ方を、在りかの areka-runtime に直した。
- 完了時に申し送り（3 件と、まとめて 1 件）: `alloc-talk-cage-flakes`・`crate-tangle-src-folders`・`areka-test-parallel-flakes` の brief。前の場所を名指すほかの未完了の spec には、roadmap に 1 行を足し、対応表（research.md の 14）を示した。
- 完了時に起票: 0 件。

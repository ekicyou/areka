# Implementation Plan

> 組み立てとテストは Windows で行う。この計画を書いたセッションでは、どちらも動かしていない。
> `/kiro-validate-design` は 2026-12-31 に `main` `69fb9a8e7` で済ませた（GO）。
> `anchor-style-canon` と `crate-tangle-tests-home` の着地を待ち、`main` を取り込んで、設計の「着手の順」のとおり行番号・件数・テストの置き場を見直してから始める。

- [x] 1. 着手時の測り直し
  - 大きさの読みと計算を持つファイルの行数を測る。`rustfmt` の後に 1,000 行を超える見込みなら（目安は 994 行以上）、設計の案 B（表と読みを新しい兄弟ファイルへ移す形）に切り替える。`lib.rs` の一覧の重なりは待つ理由にしない。
  - 「効かない」の印を見ている本番のコードが、設計のとおり 2 か所のままかを検索で確かめる。
  - 先に着地した spec で変わった、書き直すテストの件数（T9・T10）と `strict_judges_tests.rs` の置き場を確かめる。
  - 完了: 測った行数・採った案（A か B）・印を見ている所の数・T9 と T10 の今の件数・`strict_judges_tests.rs` の置き場が `research.md` に書いてある。
  - _Dispatch: mechanical — 調べる物と分かれ目を設計が決めている_
  - _Requirements: 1.1, 2.1, 2.2_

- [x] 2. 9 語で大きさを変え、「効かない」の知らせをなくす（crate をまたぐ統合のタスク）
  - 語ごとの基準と倍率の表を 1 つ置き、絶対の 7 語は既定の大きさ、`larger`・`smaller` は今の大きさに、倍率の分子を掛けてから分母で割る。表の注記に、ukadoc に記述が無いことと CSS に合わせたことを書く（spec の名前と要件の番号は書かない）。
  - 「効かない」の印を消し、警告を残す腕と、`ignored` に分ける腕を除く。関係する注記も設計の一覧のとおりに直す。
  - 設計の T1〜T8 のテストを書き直し・追加する。今の動きを期待している T9・T10・T13 も直し、`strict` の再生で 9 語の記録が出ないことを確かめる T14 を足す。
  - `check_script` の説明の表の 12 行目で、`\f[height,large]` を「出ない台本」へ移す。自動テストがこの表を読んで再生するので、**コードと同じコミットで直す**。印を消すと複数の crate のテストが同時に変わるので、このタスクは分けない。
  - タスク 1 で案 B を採ったときは、設計の「着手時に測り直すこと」のとおり、表と読みを兄弟ファイルへ移し、`lib.rs` の一覧と件数の期待値も同じコミットで直す。
  - 完了: 9 語が換算の表どおりの大きさになり、`check_script` と `strict` の再生に 9 語の `ignored` が出ない。`\f[sub,1]`・`\f[align,center]` の `ignored` は残る。`cargo test -p areka-emo-text`・`-p areka-runtime`・`-p areka`・`-p log-capture-kit`（行数の見張り）と、`strict_judges_tests.rs` の移った先のクレートのテストが通る。
  - _Boundary: 換算の表, 大きさの計算, 印を見る所, areka-tools.md の表_
  - _Dispatch: mechanical — 型・表・直す場所・期待値を設計がすべて示している_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 2.1, 2.2, 2.3, 2.4, 3.1, 3.4, 3.5, 3.6, 3.7, 4.1, 4.2, 4.3, 4.4, 5.5, 6.1, 6.2, 6.3, 6.4, 6.5_

- [x] 3. (P) 台詞の中での働きをテストで固定する
  - T11: 語で大きさを変えた後にバルーンが切り替わると、次に書く文字の大きさが新しい既定の大きさから計算し直される。
  - T12: 9 語を順に当てても警告が 0 件で、`\f[height,default]` と `\f[default]` のどちらでも既定の大きさに戻る。同じ捕捉の中で `larger` の結果が有限の値にならない台本を当てると、警告がちょうど 1 件になり、大きさは変わらない。
  - 本番のコードは変えない。落ちたらタスク 2 の誤りとして直す。
  - 完了: 2 つのテストが足され、`cargo test -p areka-emo-text` が通る。
  - _Boundary: 印を見る所（`state_decoration_reset_tests.rs` だけ）_
  - _Depends: 2_
  - _Dispatch: mechanical — 台本と期待値を設計が示している_
  - _Requirements: 3.2, 3.3, 3.4, 4.1, 6.3, 6.4_

- [x] 4. (P) areka の決まりを文書に載せる
  - 互換の文書の §8 の行を、設計の「文書の文面」の 4 列のとおりに書き直す。以前の決まりを改めたことと、ukadoc が定めたら ukadoc に合わせることも書く。
  - 網羅台帳の `\f[height,数値]` の行の注記に 9 語の動きを足し、「語彙のみで大きさを変えず」の文を除く。持ち主と状態は変えない。
  - 完了: 2 つの文書が実際の動きと一致し、差分に持ち主と状態の変更が無い。`cargo test -p ukadoc-survey` が通る。
  - _Boundary: 文書（`compat-architecture.md`・`sakura-script.toml`）_
  - _Depends: 2_
  - _Dispatch: mechanical — 文面を設計が示している_
  - _Requirements: 5.1, 5.2, 5.3, 5.4_

## Implementation Notes

- タスク 1: 案 A で進める。行番号・件数・テストの置き場は `research.md` の最後の節が正しく、`design.md` の値は古い。
- タスク 1: 表 `diagnostic-rows` を再生するテストは `crates/areka-session/src/log_history_strict_judges_tests.rs` に在る。T14 もここに置き、`cargo test -p areka-session` で確かめる。
- タスク 2: `areka` クレートのテスト `the_shiori_setproperty_request_sets_the_tooltips_like_the_script_tag` は、x86_64 の `areka-shiori-host.exe` が無いと落ちる。`cargo build -p areka-shiori-host --target x86_64-pc-windows-msvc` の後に通る。
- タスク 2: `areka` クレートの `talk_alloc_tests` のうち 3 本（`a_second_talk_through_shiori_…`・`a_second_balloon_timeout_through_shiori_…`・`a_second_choice_talk_through_shiori_leaves_no_live_bytes`）が、本番のコードを変える前の走りで 1 度落ち、変えた後の走りでは通った。原因は調べていない。本 spec の変更とは関わりが無い（範囲外）。
- full suite: left to /kiro-complete
- タスク 3: 警告は同じ種類・キー・値の組ごとに 1 台詞 1 度しか残らない。「警告が出ない」と「出る」を同じ捕捉で確かめるときは、状態を新しく作り直す。
- タスク 3: GPU の画素を比べる `baked_and_placed_emoji_match_the_direct_draw`（`areka-emo-text`）が 1 度だけ 2 画素の違いで落ち、その後の 3 回の走りでは通った。原因は調べていない。本 spec の変更とは関わりが無い（範囲外）。
- タスク 4: `.kiro/steering/roadmap.md` の font-size-keywords の説明は、9 語で大きさが変わらない前提のまま。`/kiro-complete` のロードマップ更新で直す。
- 最終検証: `cargo test -p areka` の走りで `talk_alloc_tests` の 3 本が落ちた。組だけの回し直しは 25 本とも通った。`alloc-talk-cage-flakes` に載っている揺れと同じ種類で、3 つの組の台本は `\f[height,…]` を使わない。`/kiro-complete` で同 spec の表へ次の 3 行を足す。
  - `a_second_emo2_talk_through_shiori_leaves_no_live_bytes`: −144（確保と解放の回数は同じ）
  - `a_second_balloon_timeout_through_shiori_leaves_no_live_bytes`: −164（確保 10,168 回、解放 10,173 回）
  - `one_allocation_carried_out_of_the_decorated_talk_turns_the_residue_cage_red`: +164（40 のはずが 204。確保 1,834 回、解放 1,828 回）
- 最終検証: 本物の `areka.exe` を `emo2` で 1 回立て、9 語で書いた字の絵が、同じ倍率の百分率で書いた絵と 1 バイトも違わないことを `dump_balloon` で確かめた。9 語の警告は出ず、`check_script` の診断も 0 件だった。

- 完了時の棚卸（2027-01-01）: その場で解決 0 件・申し送り 3 件（`alloc-talk-cage-flakes` へ揺れ 3 行、`areka-test-parallel-flakes` の件 14 へ 1 行、`check-script-arg-checks` へ語の扱いの変化）・起票 0 件。

# 実装計画

- [x] 1. kanade の状態の問い合わせの返事に `scriptbusy` を載せる
- [x] 1.1 状態の問い合わせの返事の型と `scriptbusy` の判定を kanade に置く
  - 返事の型（SHIORI と同じ状態の集合＋台本が忙しいかの真偽）と語 `scriptbusy` の綴りを新しいモジュールに置き、殻の今の答える処理をそこへ移す
  - 判定は「再生の枠が立ち選択肢の待ちでない、または列に台本があるか翻訳の待ちがある」の純粋な関数とする
  - 本文は今の状態の語の後ろに `scriptbusy` を付ける（値が無ければ `scriptbusy` だけ・どちらも無ければ空）
  - 問い合わせの返信端の型を新しい返事の型へ替え、kanade の中の既存のテスト（状態の問い合わせ・翻訳・終了の境界）を返事の型に合わせる
  - 本体の `get_status` が返事を型を明示した閉包で受けている 1 か所を新しい返事の型の本文に替え、本体のクレートの本番のコードもビルドできるようにする（本体のテストの追随は 1.2）
  - 単体テストで判定の真理表 5 通りと本文の 4 通りを固定し、同じ状態から作る SHIORI の `Status` の値に `scriptbusy` が無く、語と並びが前と同じことを固定する
  - SHIORI の語の写像（`status.rs`）と運行表（`schedule/`）は差分が 0 行のまま、kanade のテストが緑になり、本体のクレートのライブラリがビルドできる
  - _Dispatch: standard — 返事の型の差し替えと判定の新しい分岐_
  - _Requirements: 2.1, 2.3, 2.4, 2.5, 2.6, 2.7, 2.9, 4.1, 4.3, 7.1, 7.3_

- [x] 1.2 本体の `get_status` と MCP のテストを新しい返事の型に合わせる
  - 返事の型を組む本体のテスト（`get_status`・宛先の解決・台本の検査・MCP 全体・`get_property` ほか）を新しい型に合わせる
  - 偽の kanade の返事の本文がそのまま答えになることと、2 つの席で他の席だけが忙しいとき宛先の答えに `scriptbusy` が無いことをテストで固定する
  - 台本の再生中に `currentghost.status` を `get_property` で読んだ答えに `scriptbusy` が無い（今の `NG:Cannot find such property name.` のまま）ことをテストで固定する
  - 本体のクレートがビルドでき、触ったテストが緑になる
  - _Depends: 1.1_
  - _Dispatch: mechanical — 型の差し替えの追随と、期待値を設計が与えるテスト_
  - _Requirements: 2.6, 2.8, 4.2, 7.1, 7.3_

- [x] 1.3 (P) kanade の殻を通して `scriptbusy` の時点を固定する
  - 台本を送る要求の返事の直後、イベントの台本を再生する返事の直後に問い合わせると `scriptbusy` が有る
  - 割り込まない送りで列に積んだ台本が始まる前は `talking` が無く `scriptbusy` が有る
  - `\x` のクリック待ちでは有り、選択肢の選びの待ちでは無く、`TalkDone` の後は無い
  - 翻訳の待ちが知らせの切れ目で見えるかを確かめ、見えれば忙しいに数えられることを固定する（見えなければ重なるだけであることを記録に書く）
  - 新しい殻のテストのファイルが kanade のテストの一覧に登録され、緑になる
  - _Boundary: kanade 殻テスト_
  - _Depends: 1.1_
  - _Dispatch: standard — 殻の時点を組む新しい結合テスト_
  - _Requirements: 2.2, 2.3, 2.4, 2.5, 2.9, 7.1_

- [x] 2. areka-mcp の定義と `hide` の受け取り
- [x] 2.1 (P) 10 本の定義の出典とテストの基準を SSP 2.9.42 の保存へ向ける
  - `get_status` と `dump_balloon` の定義を保存した 2.9.42 の `tools/list` の同じツールの逐語へ差し替える
  - 他の 8 本は定義の中身を変えず、出典の記述だけを 2.9.42 の保存へ向ける。並びの正本のコメントも 2.9.42 へ
  - テストの基準の保存を 2.9.42 のファイルへ替える（2.9.05 の保存は消さない・完了した spec の文書は直さない）
  - 定義の一致のテストが 2.9.42 の保存に対して緑になり、1 字変えると落ちる
  - _Boundary: areka-mcp 定義と保存_
  - _Dispatch: mechanical — 保存の JSON の逐語の貼り付けと参照の差し替え_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 7.5_

- [x] 2.2 `dump_balloon` の `hide` の詰め替えと値の検査を足す
  - hide の項目の列挙（`balloonmarker`・`balloonnum`・大小文字を問わず照らす）と、引数の型に除く項目の列（昇順・重複なし・空なら `hide` 無しと同じ）を足す
  - ツールの名前で振り分ける値の検査を足し、hide の項目でない値を理由の文 `argument hide items must be one of balloonmarker, balloonnum` で断る
  - MCP の要求の検査の段で、引数の検査の後に値の検査を呼び、誤りを同じ `-32602` にする
  - 引数の型を構造体のリテラルで組む所（areka-mcp と本体のテスト・支え）に空の列を足し、全クレートがビルドできる
  - テストで、空・重複・大小文字違い・並びの正規化と、知らない値・配列でない値・文字列でない要素の `-32602`、`BalloonNum` が通ることを固定する
  - _Depends: 2.1_
  - _Dispatch: standard — 新しい検査の段の分岐と詰め替え_
  - _Requirements: 5.5, 5.6, 5.8, 5.9, 5.10, 7.4_

- [x] 3. 読み直しの間の `get_status`
- [x] 3.1 (P) 読み直しの窓口から台本の要求の受け渡しだけを切り出す
  - 席を起きた順に回して溜まった台本の読み直しの要求を窓口へ渡す部分を、公開の関数に切り出す
  - 今の受け渡しの系はその関数を呼んでから切れ目の見張りを回し、振る舞いは今のまま
  - 印の置き方・下ろし方は変えず、areka-session の読み直しのテストが緑のまま
  - _Boundary: areka-session reload_
  - _Dispatch: mechanical — 既存の処理の前半をそのまま関数に切り出す_
  - _Requirements: 3.7_

- [x] 3.2 本体の `get_status` に読み直しの覆いと宛先の解決を足す
  - 覆いつきの問い合わせを足し、既存の問い合わせは覆い無しでそれに委ねる（他のツールの答えは変えない）
  - 覆いは台本の読み直しの要求を窓口へ渡してから宛先の席の印を読み、在れば `scriptbusy` だけで答える
  - 覆いは問い合わせの前・返事を待つ毎フレーム・返事が届いた時・返信端が落ちた時・送れなかった時・送り口が無い時に確かめる
  - `get_status` だけ、実行系が無くても印のある席を宛先の一覧に入れ、名前は印のゴースト名で引く（省いたときの宛先は最も後に起きた席のまま）
  - 宛先の席に印がある間の `get_status` が `scriptbusy` を返し、`NG:` にならない
  - _Depends: 1.2, 3.1_
  - _Dispatch: standard — 覆いの確かめの時点と宛先の一覧の新しい配線_
  - _Requirements: 2.8, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 3.10_

- [x] 3.3 読み直しの間の答えを決定論テストで固定する
  - 印があれば kanade に問わずに `scriptbusy`、送り口が閉じていても・返事が来ないまま覗き続けても `scriptbusy` で待ちの上限に掛からない
  - 実行系の無い席の印を名前と省略の両方で解け、他の席の印は宛先の答えに出ない
  - 印を下ろした後・窓口で成功と失敗の終わりまで進めた後・断られた要求の後は `scriptbusy` が無い
  - 受信端に台本の読み直しの要求を入れ、偽の kanade が空の返事を返したとき答えが `scriptbusy` になる（台本の隙間）
  - 覆いが切れ目の見張りを進めない（切れ目を待つ印が覆いの後も同じ段にある）こと、印が下りた後の `raise_event` が席の今の kanade に届くことを固定する
  - 席に読み直しの印がある間に `get_property` で `currentghost.status` を読んだ答えに `scriptbusy` が無い（覆いは `get_status` だけに掛かる）ことを固定する。SHIORI の `Status` ヘッダは覆いが kanade の状態の道に触れないので、読み直しの間に足すテストは無い
  - 新しい本体のテストのファイルが登録され、緑になる
  - _Dispatch: standard — 窓口と偽の kanade を組む新しい結合テスト_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 3.10, 4.2, 7.2, 7.3_

- [x] 4. (P) 本体の `dump_balloon` の答えの本文を `hide` で分ける
  - 描き直しの文 `balloon of scope <N> redrawn from its current state without the hidden items (before scaling and transparency)` を足す
  - 窓・スコープ・宛先の判定は今のまま先に行い、成功のとき `hide` が空でなければ描き直しの文、空なら今の文にする（絵は今の重ね合わせのまま・画面に触らない）
  - テストで、`hide` 無しと空の配列は `as last drawn` の文、`balloonmarker`・重複・大小文字違いは描き直しの文、無いスコープに `hide` を付けても同じ `NG:` になることを固定する
  - _Boundary: 本体 dump_balloon_
  - _Depends: 2.2_
  - _Dispatch: mechanical — 文言を設計が与える本文の分岐と期待値の決まったテスト_
  - _Requirements: 5.1, 5.2, 5.3, 5.4, 5.7, 7.4_

- [x] 5. 文書を SSP 2.9.42 と今の振る舞いに合わせる
- [x] 5.1 (P) 実測の控えに SSP 2.9.42 の節を足す
  - `tools/list` の 2.9.05 との違い 2 つ、`scriptbusy` の実測（旗の並び・`\x`・選択肢の待ち・`raise_event` の直後・列の合間・読み直しの直後の `talking,scriptbusy`）、読み直しの対象ごとの測りを書く
  - `hide` の実測（成功の文・空・重複・大小文字・`-32602`）、変わっていないと確かめた文言と輸送、SSP の側で直った欠陥（`get_log` の逆斜線・`get_expression_table` の文字化け）を書く
  - 保存を指す記述を 2.9.42 へ向け、research.md §9 の数値と食い違いが無い
  - _Boundary: doc survey_
  - _Dispatch: mechanical — 文言を research.md と設計が与える文書の追記_
  - _Requirements: 6.1, 6.5_

- [x] 5.2 (P) 利用者向けの説明と差の一覧を直す
  - 利用者向けの説明に、`scriptbusy` の意味（読み直しの間を含む）・読み直しの後の待ち方・`dump_balloon` の `hide` の節を足し、`ghost_name` を省いたときの宛先の 3 か所の記述を最も後に起きた席に直す
  - `get_status` の差の一覧に、`scriptbusy` の出る条件・読み直しの間の答え・対象ごとの SSP の答え・選択肢の待ちの `talking`・`currentghost.status` が無いことの行を足し、切替の途中の行に読み直しの間を書き分ける
  - 絵の差の一覧に、知らない値の `message` の文・配列でない値と文字列でない要素・隠したバルーンへの `hide`（未実測）の行を足し、「矢印を描かない」の古い行を今の振る舞いに直す
  - 輸送の差の一覧と文書の索引の、保存を指す記述を 2.9.42 へ向ける
  - _Boundary: doc 利用者向け・差の一覧_
  - _Dispatch: mechanical — 行の中身を設計が与える文書の書き換え_
  - _Requirements: 4.2, 6.2, 6.3, 6.4, 6.5_

- [x] 6. 全体を確かめる
  - kanade・areka-session・areka-mcp・本体のテストを回して緑を確かめる
  - 語 `scriptbusy` の綴りが返事の型のモジュールにしか無く、SHIORI の語の写像・運行表の起動と切替・中継の口に差分が無いことを確かめる
  - 同じウェーブの約束（触らないファイル）を差分で確かめ、テストの名前とコメントに spec の文書・要件の番号が無いことを確かめる
  - 確かめた結果（回したテストの数と緑）を記録に残す
  - _Depends: 1.3, 3.3, 4, 5.1, 5.2_
  - _Dispatch: mechanical — テストと差分の確かめだけ_
  - _Requirements: 1.5, 4.1, 4.3, 7.1, 7.2, 7.3, 7.4, 7.5_

## Implementation Notes

- 1.3: 翻訳の待ちは知らせの切れ目で見えない（`drive_translating` が同じ知らせの中で `TranslateDone` まで往復し、`StatusQuery` は知らせの間でだけ答える）。`reply_of` の翻訳の待ちの数えは他の条件と重なるだけで、殻のテストでは固定しない。
- 3.2: `active_or_reloading` は設計の `(world)` でなく `(world, actives)` を取る（手で組んだ actives を渡す既存の dispatch のテストのため）。本番では actives＝active(world) なので結果は設計どおり。送り口が無い時・送れなかった時の覆いは問い合わせの前の 1 回で兼ねる（その間に World は変わらない）。
- 範囲外: areka-session の `script_balloon_switch_round_trips_and_binds_the_next_talk_to_the_new_slot` が全体の回しで 1 回赤・単独では緑（この spec は areka-session の当該部分に触れていない）。完了の棚卸で扱う。
- 6: 全体の確かめ（12-06）: areka-kanade 791＋84・areka-session 714（ignore 3）・areka-mcp 144＋1・areka --bins 1367 すべて緑、fmt 緑、clippy は差分に警告なし。`scriptbusy` の定義は status_query.rs だけ。status.rs・schedule/・areka-mcp の bridge.rs・server.rs・areka-mcp-bridge は main からの差分 0 行。追加のコードに spec・要件・タスクの参照 0 件。
- 最終検証（12-06）: tools/test-all.ps1 全段緑（commit a33ee982f）。申し送り: `.kiro/specs/currentghost-property-others/brief.md` の「`StatusQuery` が `ExecutionStatus::render` を返す」は古い（今は `StatusQueryReply`。`currentghost.status` は `ExecutionStatus` から作る）→ 完了の棚卸で brief へ足す。7.3 の読み直しの間の SHIORI の `Status` ヘッダはテストでなく型（`scriptbusy` は `ExecutionStatus` に入らない）で守る（タスク 3.3 の決め）。
- 完了の棚卸（12-06）: その場で解決 1 件（areka-tools.md の読み直しの対象の書き分け・ffe4ae1d8）。申し送り 2 件（`currentghost-property-others` の brief に返事の型の変化、`areka-test-parallel-flakes` の brief に件 4 として areka-session の揺れ）。起票 0 件。

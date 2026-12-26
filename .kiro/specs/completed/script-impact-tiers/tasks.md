# Implementation Plan

> **始める前に**: この計画は文書だけのウェーブで作り、Windows の組み立てとテストは動かしていない。実装は Windows の PC で行う。先に `/kiro-validate-design script-impact-tiers` で、設計と今のコードのずれを確かめて直す。
>
> **同じ時期に進めないもの**: 設計の「設計済みの spec との着地の順」の表に在る spec。同じファイルを触る。
>
> **どのタスクにも共通の決まり**: 触ったクレートのテストが緑になってから終える。全体テストは `/kiro-complete` で 1 回だけ走らせる。コードの注釈とテストの名前に、spec の名前・要件の番号・タスクの番号を書かない。`Cargo.toml` は変えない。

- [x] 1. 前提の測定と、実装の始めの確かめ
- [x] 1.1 Windows でしか分からない値を、その場限りの変更で測る
  - W1: 2 つの受け口から `Clone` を外して `BootCueSink` を直に実装し、`areka` のテストが組み立てられるかを見る。外れたら、受け口を複製しているテストを `clone_box` に替える
  - W2: `None` の欄を持つ記録を 1 件出し、標準出力とログのファイルの行に欄が出ないかを見る。外れたら、開く系の記録を、控えの在る形と無い形の 2 つの呼び出しに分ける
  - W3: 更新の受け口に仮の記録を 1 行足し、`SwitchRig` のゴーストへ MCP の `sakurascript` で `\![updateother,--shell=在りもしない名前]` を送って、その記録がテストで捕まり、通信へ進まないかを見る。外れたら、配送係の `begin_talk` までの今のテストと、受け口のテストの 2 つに分けて確かめる。本物の記録では 6.1 で確かめる
  - W4: W1 の受け口に、文字列 2 つを持つ仮の控えを `begin_talk` で作らせ、`alloc_talk_*` の 3 組を回す。外れたら、控えを `Arc` で持って複製の量を減らす。本物の控えでは 5.3 で確かめる
  - W5（`rustfmt` の後の段の表の行数）は表ができないと測れないので、3.1 の終わりに測る。1,000 行を超えたら、段ごとに行のファイルを分ける
  - 仮の答えと違ったら、`design.md` とこの計画を上の「外れたら」のとおりに直す。骨組みが変わるなら、先へ進まずに開発者へ報告する
  - W1〜W4 の答えがこのファイルの末尾の「Implementation Notes」に在り、その場限りの変更は 1 行も残っていない
  - _Dispatch: standard — 測る足場を組み、仮の答えと照らす_
  - _Requirements: 3.3, 4.1, 4.5, 8.5_

- [x] 1.2 先に着地した spec と、網羅台帳の持ち分を確かめる
  - 設計の「設計済みの spec との着地の順」の表の 19 本について、`main` に入ったかを 1 本ずつ調べる。入ったものは「先に在るとき」の欄のとおりに、該当するタスクへ足す行・腕・道具を書き加える
  - 設計が書いた数（検出点 21・`get_log` の振り分け 14 行・`check_script` の診断の一覧の行数・受け手の表の鍵）を今の `main` で数え直し、違えば今の数にこの spec の分を足した値へ直す
  - この spec はタグを実装しないので、網羅台帳の `owner` と `roadmap-draft.md` の `owner_count` に登記する行は無い（2026-12-23 に、台帳でこの spec を `owner` にする行が 0 件なのを確かめた）。始めるときにも 0 件かを見て、在れば `owner_count` を実際の行数に合わせる
  - 19 本の着地の有無・数え直した数・台帳の行の数が「Implementation Notes」に在り、`tasks.md` と `design.md` がそれに合っている
  - _Dispatch: standard — 着地した変更を読み、足す先のタスクを決める_
  - _Requirements: 2.1, 2.4_

- [x] 2. 内部の運び名を台本から書けなくする
- [x] 2.1 台本を読む段で、書けない名前の `\!` を落とす
  - 名前の頭が `\` か `areka.` かだけで決める公開の関数を作り、当たった `\!` を `Raw` にして新しい読みの印を付ける。当たらない `\!` は今と同じ命令にする
  - 新しい印を、今の「誰も拾わない `\!`」の検出点へ写す。検出点は増やさない。印と検出点を並べた今のテストの表（`strict_tests`）に、新しい印の行を足す
  - 運び名の説明 2 つと `areka.prop.set` の受け口の説明 2 か所を、台本からは届かないという今の動きに直す。受け口そのものは残す
  - テスト: 運び名 6 つと、`areka.` だけの名前・引用符で囲んだ `\f` が落ちること。`\f[bold,1]`・`\C`・`\p[2]`・`\v`・`\j[http://a/]`・`\![*]`・`\![text,reveal,fade,150]`・`\+`・`\_+` の命令が今と同じこと
  - 上のテストと、`areka-parsers`・`areka-sakura`・`areka-ghost` の今のテストが通る。起動の回数のテストは書き換えない
  - _Boundary: reserved name, PropSetCueSink の説明_
  - _Dispatch: mechanical — 関数・印・写し先の形を設計が与える_
  - _Requirements: 6.1, 6.4, 6.5, 6.6, 7.6, 8.4_

- [x] 2.2 運び名を書いた台本が、再生・strict・`check_script` で同じに知らされることを確かめる
  - 新しいテストのファイルを `runtime_tests` に作って宣言を足し、受け手の表の鍵のうち書けない名前の全部を回す。名前の数は書かない
  - 名前ごとに、`check_script` の `unknown_command` が 1 件、strict の記録が 1 件、ふつうの再生の警告が 1 件（strict の再生では strict の記録と合わせて 2 件）で、警告から名前が分かり、前後の字が再生されることを見る
  - パラレルの流れの中に書いた運び名も、`check_script` と strict で `unknown_command` が 1 件になることを見る
  - `\![areka.prop.set,areka.boot.count,0]` を再生しても、起動の回数が変わらないことを見る
  - `check_script_judge` の 4 行目のテストに運び名の台本を足す。`areka-tools.md` の ⑶ の 4 行目の「出る台本の例」と、⑺ の検出点の表の `CommandUnhandled` の行を、設計の「直す文書」のとおりに直す。行は増やさない
  - 足したテストと、`areka-tools.md` を読む今のテストが通る
  - _Boundary: runtime_tests の script_impact_tests, check_script_judge_tests, areka-tools.md の ⑶ と ⑺_
  - _Dispatch: standard — 3 つの経路を 1 つのテストで回す統合のタスク_
  - _Requirements: 6.1, 6.2, 6.3, 6.6, 8.4, 8.5_

- [x] 3. 段の表と、段の決まりの文書
- [x] 3.1 段の型・段の表・段を引く関数を作る
  - 要件の付録の「高」「中」「低」を、1 行 1 タグで写す。境目のタグの答えと、第 2 引数で段が分かれる `createnar`・`createupdatedata`・`dropdefault` の行の書き方は、設計のとおりにする
  - 引く関数は 2 つにする。`\!` の名前と引数で引く関数は、名前の頭が `\` なら残りの綴りで裸のタグの行を引く。読んだ命令で引く関数は、設計の「命令と表の鍵」の対応で引き、命令の種類が増えたらコンパイルが止まる形にする
  - 大文字と小文字は区別する。表に無い・閉じていない・書けない名前には「段なし」と答える
  - テスト: 行の数が高 41・中 16・低 201 であること、同じ綴りに 2 行が当たらないこと、設計の「段の表」の 6 番の綴り
  - 上のテストが通る。W5 として `rustfmt` の後の行数を測り、「Implementation Notes」に書く。1,000 行を超えたら 1.1 のとおりに分ける
  - _Boundary: impact_table_
  - _Depends: 2.1_
  - _Dispatch: standard — 258 行の写しと、命令から鍵への読み替えを組む_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 2.1, 2.2, 2.3, 2.6, 2.7_

- [x] 3.2 全行の見本の台本を読ませ、段が行のとおりになることを確かめる
  - 行から見本の台本を作り、本物の読み手に通してから段を引く。`\0`・`\h`・`\_w[…]`・`\_m[…]` のように別の綴りが同じ命令になる行も、元の行の段と比べる
  - 正典の引数の形（`\_w[5]`・`\j[http://a/]`・`\m[umsg,1,2]`・`\_u[0]`・`%property[a]` など）と、出力先の有無・`url` と `file` の両方の形を並べる
  - 窓も OS の呼び出しも使わない
  - 258 行の全部で段が一致する。段を 1 行だけ書き換えると赤になり、戻すと緑になる
  - _Boundary: impact_table_
  - _Dispatch: mechanical — 見本の形と期待を設計が与える_
  - _Requirements: 1.5, 2.1, 8.1, 8.5_

- [x] 3.3 段の決まりの文書を作り、文書の表とコードの表がずれたら赤になるようにする
  - `doc/impact-tiers.md` に、段の決まり・段の表・境目のタグの理由・段ごとの扱い・MCP の道具の表を書く。段の表は、3.1 のコードからではなく、要件の付録から写す（同じ写し間違いが両方に入るのを防ぐ）
  - 段の表と道具の表は設計の印で挟み、綴りは設計の「綴り」の表の形で書く。`set_property` は「残る名前」と「残らない名前」の 2 行、`sakurascript`・`raise_event` は「台本による」とする。`mcp-shiori-query` が先に着地していれば、`query_shiori` の行も「台本による」で足す
  - `doc/README.md` の直下の表に、この文書の行を足す
  - テスト: 段と綴りの組が文書とコードで両方向に一致し、違う行の綴りを示すこと。文書の側の重なりも赤になること
  - 足したテストと `log-capture-kit` の `doc_tree_guard_test` が通る。文書の段を 1 行だけ変えると、その行を示して赤になる
  - _Boundary: doc/impact-tiers.md, impact_table のテスト, doc/README.md_
  - _Dispatch: mechanical — 文書の形と写す元を設計と要件が与える_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 2.5, 7.1, 9.1_

- [x] 3.4 段の表の 258 行を、要件の付録と 1 行ずつ比べる
  - コードの行を上から順に読み、付録の族（高 8・中 5・低 16）ごとに、綴り・引数の条件・段を付録と照らす。付録の側からも読み、コードに無いタグが無いことを見る
  - 「境目のタグ」の 13 行と、「出力先を書いた形／書かない形」の 4 行は、段と条件を別にもう一度見る
  - 抜けを見つける 3.5 のテストも、文書と比べる 3.3 のテストも、段の写し間違いの全部は見つけられない。3.1・3.3 を書いた人とは別の目（新しいサブエージェントかレビュー）で行う
  - 見つけた違いは、付録に合わせてコードと文書の両方を直す。付録の側が誤りと思うときは、直さずに開発者へ報告する
  - 29 の族ごとに、付録のタグの数・コードの行の数・見つけた違いが「Implementation Notes」に在り、合計が 258 行で、直していない違いが 0 件になっている
  - _Boundary: impact_table, doc/impact-tiers.md_
  - _Dispatch: standard — テストが見つけられない写し間違いを読んで見つける_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 2.1_

- [x] 3.5 ukadoc の一覧の全項目が段の表に在ることを、テストで見張る
  - 一覧からさくらスクリプトの項目の題だけを切り出し、題を読んだ先頭の命令の段を引く。段なしなら題を示して赤にする。切り出し方と `(,` の置き換えは、設計の「段の表」の 8 番のとおりにする
  - タグでない見出しは名前を挙げて除く。読めた項目が 300 に満たなければ赤にする。項目の数そのものと、一覧の id は使わない
  - `ukadoc-catalog-refresh` とこの spec のどちらが先に着地しても、テストの読み方を直さずに動く形にする。増えたタグの段は、後から着地した側が要件 1 の決まりで決め、段の表と `doc/impact-tiers.md` の両方に行を足す。テストの赤の文にも、この 2 か所に足すことを書く
  - 同 spec が先に着地していれば、新しい一覧で増えたタグの段をこのタスクで決めて足し、3.1 の行の数の期待も合わせる
  - 今の一覧でテストが通る。段の表から一覧に在る行を 1 つ消すと、その題を示して赤になる
  - _Boundary: impact_table_catalog_tests, impact_table_
  - _Dispatch: mechanical — 読み方・除くもの・下限を設計が与える_
  - _Requirements: 2.1_

- [x] 3.6 受け手の付け忘れと、前提の崩れを、名前を出して知らせる
  - 受け手の表の鍵から書けない名前を除いた全部について、名前と第 1 引数の合う行が段の表に在ることを見る。第 2 引数の条件は見ない。足りない名前と第 1 引数を示す
  - 鍵の表に「台本から名前で書けて、ファイルに残る」行が無いことを見る。在ればその名前を示す
  - 受け手の表の行のうち段が中か高のもの（合う行が複数なら、いちばん高い段）の担当が、記録を残す 3 つの受け口のどれかであることを見る
  - 3 つのテストが通る。段の表から `\![move]` の行を消すと、1 つ目が `move` を示して赤になる
  - _Boundary: impact_table のテスト_
  - _Dispatch: mechanical — 比べ方と期待を設計が与える_
  - _Requirements: 2.4, 2.8, 4.1_

- [x] 3.7 (P) MCP の道具の一覧と、文書の道具の表がずれたら赤になるようにする
  - 道具の一覧の名前の集まりと、文書の道具の表の名前の集まりを両方向で比べ、違う名前を示す。段の欄が「高・中・低・台本による」のどれかであることも見る
  - テストが通り、文書から道具の行を 1 つ消すと、その名前を示して赤になる
  - _Boundary: tools_impact_doc_tests_
  - _Depends: 3.3_
  - _Dispatch: mechanical — 比べる 2 つの集まりを設計が与える_
  - _Requirements: 1.6, 9.1, 9.7_

- [x] 4. 影響の記録の共通の部分
- [x] 4.1 出どころの控えと、影響の記録を出す関数を作る
  - 台本の出どころと送り手から、設計の「出どころの呼び名」の表の順で呼び名を決める。送り手の種類が増えたらコンパイルが止まる形にする。`begin_talk` を受けていない控えは `unknown` にする
  - 段が中か高のときだけ、段と出どころの組を作る関数と、記録を 1 件残す関数を作る。道具が残る値を書けた後に呼ぶ関数も作る。欄の名前・順・渡し方は、設計の Event Contract の表のとおりにする
  - 選択肢の `script:` の台本には、元の台本の出どころと送り手がもう写されているので、ここでは足さない。それを見る `areka-kanade` の今のテスト（`steady_choice_script_tests`）が通ることを確かめる
  - テスト: 呼び名の表の全部の組、`MCP_SEND`＋道具と `HOST_POST`＋ゴーストが違う名前になること、下げたセキュリティレベルが載ること、中と高で 1 件・低と段なしで 0 件、`impact`・`by`・`security_level`・`ghost` が `tag` より前に在ること、逆斜線が 1 つのまま残ること
  - 上のテストが通る
  - _Boundary: script_impact_
  - _Depends: 3.1_
  - _Dispatch: standard — 呼び名の決め方と記録の欄を新しく組む_
  - _Requirements: 2.2, 4.1, 4.2, 4.3, 4.4_

- [x] 4.2 影響の記録を `get_log` の `status` で読めるようにする
  - 振り分けの表の最後に、宛先 `areka::impact`・`status`・完全一致の行を足す
  - `log-convention.md` の規則の表に同じ行を足し、「14 行」を 15 行に、1 章の `status` の説明に影響の記録を足す。文書と実装を比べる今のテストが在るので、同じ変更で入れる
  - 振り分けの表の並びを固定するテストの期待と名前を、15 行に直す
  - テスト: 4.1 の関数が出した本物の記録を本物の振り分けに通すと、`status` になる
  - 上のテストと、文書と振り分けの表を比べる今のテストが通る
  - _Boundary: log_history, log-convention.md_
  - _Dispatch: mechanical — 足す行と期待を設計が与える_
  - _Requirements: 4.4, 7.4_

- [x] 5. 実行と道具と `check_script` への組み込み
- [x] 5.1 開く系の今の記録に、段と出どころを足す
  - 受け口は `begin_talk` で控えを作り、開く要求に段と出どころを載せる。受け口を複製したときは控えを引き継がない
  - 「開いた」記録・行き先を決められない失敗・開くスレッドが無くて捨てた記録の 3 つに、`event` のすぐ後ろで `impact`・`by`・`security_level` を足す。OS が断った失敗には足さない。今の欄の名前・値・順は変えない
  - 説明書と、説明書の窓のリンクは段と出どころを渡さない
  - 今のテストの `ReadmeRequest`・`OpenContext`・`submit_for_talk` を使う所に「段なし」を足す。期待する値は変えない
  - `areka-session` の今のテストが通り、`\![open,file,…]` を受けた記録に段と出どころが 1 件だけ載る
  - _Boundary: 開く系_
  - _Depends: 4.1_
  - _Dispatch: mechanical — 欄・渡す道・足す所を設計が与える_
  - _Requirements: 3.2, 3.3, 4.1, 4.5, 4.7, 4.9_

- [x] 5.2 開く系の 6 つのタグを 2 つの出どころで実行し、記録が 1 件ずつなことを確かめる
  - 受け口から偽の OS までを通し、見本の表のうち開く系の 6 つを「ゴースト自身」と「MCP の `sakurascript`」で回す。どれも OS の呼び出しが 1 回届き、段と出どころの付いた「開いた」記録がちょうど 1 件残ることを見る
  - 行き先を決められない失敗と、開くスレッドの無い失敗では「開いた」記録が 0 件で、失敗の記録に段と出どころが載ることを見る。OS が断ったときは「開いた」記録だけに載り、失敗の記録は今のままなことを見る
  - 引数の誤りでは今の警告だけが残り、説明書の記録は今の欄だけなことを見る
  - 実際のアプリを起動せずに、上のテストがすべて通る
  - _Boundary: opener_impact_tests_
  - _Dispatch: mechanical — 台本・出どころ・期待を設計が与える_
  - _Requirements: 3.2, 4.1, 4.2, 4.5, 4.6, 4.7, 4.9, 8.2, 8.5_

- [x] 5.3 (P) インストールと更新の受け口が、要求を送れた後に記録を残すようにする
  - 2 つの受け口から `Clone` を外して `BootCueSink` を直に実装し、`begin_talk` で控えを作る。複製するときは控えを既定に戻す
  - 要求を送れて、読み取りだけの走りでないときに記録する。更新の受け口にも、読み取りだけの旗を渡せる作り方を足す。`new(tx)` の形・今の警告・送る要求の中身と順は変えない
  - テスト: 見本の表の 4 つと `\![execute,install,url,…]` を 2 つの出どころで回し、要求が届いて記録がちょうど 1 件残ること。引数の誤り・読み取りだけの走り（インストールの 2 つの形と更新）・受信端の無い送りでは影響の記録が 0 件で、今の記録がそのまま残ること。受信端だけを使い、窓口は回さない
  - 上のテストと、`areka` のインストール・更新・起動の結線の今のテストが通る。W4 の確かめとして、`alloc_talk_*` の足場（`alloc_talk_test_support.rs` の `extra_sinks`）に本物の 2 つの受け口を `TalkProbe` より前に足して残し、3 組が緑で、結果が「Implementation Notes」に在る
  - _Boundary: InstallCueSink, UpdateCueSink, runtime_tests の script_impact_tests, alloc_talk_test_support_
  - _Depends: 2.2, 4.1_
  - _Dispatch: standard — 台本ごとの控えの持ち方と、断る道の分かれを組む_
  - _Requirements: 3.2, 3.3, 4.1, 4.2, 4.6, 4.7, 4.10, 8.2, 8.5_

- [x] 5.4 (P) MCP の `set_property` が残る値を書けたら、記録を 1 件残すようにする
  - 残る名前かどうかは鍵の表の住み場所で決め、名前の一覧を別に持たない。書けたときだけ、書きの列のスレッドで、結果を UI へ返すより前に記録する
  - 呼ぶ所は、ふつうの書く仕事とエイリアスの書く仕事の 2 つにする。ふつうの書く仕事を積む 4 か所（表示倍率・話すときに手前に出る・残す日数・ふつうの名前）の全部が値を渡す。エイリアスの成功の今の記録は消し、それを見る今のテストの期待を影響の記録に替える。答えの本文と、断りの記録は変えない
  - `areka-tools.md` の `set_property` の節に、残る値を書けたら `status` に 1 件残ることを足す
  - テスト: 残る 7 つの名前で 1 件、メモリーの名前で 0 件、断り・検査の断り・読み取りだけ・失敗で 0 件。書きの列を塞いだまま、待つ側を落とす・ゴーストを替える・受け口を閉じる、の 3 通りでも、書けた 1 件が残ること
  - 上のテストと、`set_property` と `reload` の今のテストが通る。利用者のファイルには書かない
  - _Boundary: set_property_impact, set_property の書く仕事, areka-tools.md の set_property の節_
  - _Depends: 4.1_
  - _Dispatch: standard — 書きの列のスレッドの上で記録し、答えの届かない道を組む_
  - _Requirements: 1.6, 8.5, 9.2, 9.3, 9.4, 9.6, 9.8_

- [x] 5.5 (P) `check_script` の答えを組み立てる側が、段の行を受け取れるようにする
  - 段の行の型を足し、診断の行の後に 1 件 1 行の JSON で続ける。1 行目の数は診断の数だけにする。欄は `impact`・`start`・`end`・`text` の 4 つで、`kind` と `message` は持たない
  - 道具の説明の英文と日本語の要約に、設計の「直す文書」の表の 1 文を足す。`INSTRUCTIONS` は変えない
  - `areka` の側の呼び手は、この段では空の列を渡す。引数の増えた今のテストを直す
  - テスト: 段の行の欄、1 行目の数、段の行が 0 件のときの本文が今と 1 字も変わらないこと
  - `areka-mcp` のテストが通り、`areka` が組み立てられる
  - _Boundary: areka-mcp の check_script, areka の check_script の呼び出し 1 行_
  - _Dispatch: mechanical — 行の形と文を設計が与える_
  - _Requirements: 5.2, 5.3, 5.4, 7.3, 9.6_

- [x] 5.6 `check_script` が、台本の中と高のタグの行を返すようにする
  - 読みの列を先頭から全部見て段を引き、中と高だけを、診断と同じ数え方の位置と綴りで台本の順に並べて、5.5 の口へ渡す。診断を作る関数は変えない
  - `areka-tools.md` の ⑵ の「影響の大きさの欄は無い」を、段の行の形・見分け方・例・返さない範囲（選択肢の `script:` の中と、`\![raise,…]` で呼んだ先）に替え、パラレルの流れで読み捨てるタグにも段の行を返すことを書く。結果の表の「診断 0 件」も設計のとおりに直す
  - テスト: 日本語の後ろの位置、順、`\e` と `\-` の後ろ、未実装のタグで診断と段の行の両方が出ること、引数の無い `\![open,file]` で段の行が出ること（引数の診断は `check-script-arg-checks` が足す）、パラレルの流れの中の `\![open,file,…]` で `ignored` と段の行の両方が出ること、選択肢の `script:` の中が 0 件なこと、低と段なしだけの台本の本文が今と同じこと
  - `\![execute,ping,localhost]` を渡すと、設計の API Contract の例と同じ 3 行が返る。`areka` の `check_script` のテストが通る
  - _Boundary: check_script_impact, areka-tools.md の ⑵_
  - _Depends: 3.1, 5.4, 5.5_
  - _Dispatch: mechanical — 関数の形・例・期待を設計が与える_
  - _Requirements: 2.2, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 5.7, 5.8, 5.9, 7.2_

- [x] 6. 通しの確かめと、残りの文書
- [x] 6.1 低のタグで記録が増えないことと、MCP からの通しの 1 本を確かめる
  - 見本の表のうち段が低の行を 3 つの受け口の全部へ配り、影響の記録が 0 件なことを見る
  - `SwitchRig` のゴーストへ MCP の `sakurascript` で `\![updateother,--shell=在りもしない名前]` を送り、`by="mcp:sakurascript"` の記録が 1 件だけ残ることを見る。道具そのものの記録は残らず、答えの本文は今と同じである。名前が引けないので、通信へは進まない。起動の挨拶が終わるまで台本は断られるので、`OK` が返るまで送り直す
  - 未実装の中・高のタグ（例 `\![execute,ping,localhost]`）を 3 つの受け口へ配っても、影響の記録が 0 件なことを見る
  - 正典の制限で止まるタグの今のテスト（`script_restriction_tests`・`user_break_cue_origin_tests`）を書き換えずに回し、今と同じ警告で止まることを見る。制限の表に、記録を残す 3 つの受け口の行が無いことも確かめる
  - 上のテストがすべて通り、W3 の結果が「Implementation Notes」に在る
  - _Boundary: runtime_tests の script_impact_tests_
  - _Depends: 5.2, 5.3_
  - _Dispatch: standard — 台本の送りから受け口までを通す統合のタスク_
  - _Requirements: 3.1, 3.2, 3.4, 4.1, 4.2, 4.8, 5.9, 8.3, 8.5, 9.4, 9.5, 9.6_

- [x] 6.2 記録の読み方と互換の決めを文書に書き、後から着地する spec へ申し送る
  - `doc/impact-tiers.md` に、影響の記録の読み方（欄・出どころの呼び名・`get_log` での例）を足す。`\![move,…,--event=…]` の終わりの知らせ・`\![raiseother]` の失敗の知らせ・選択肢のイベントへの応答が `ghost` になることも書く
  - `doc/COMPAT_ARCHITECTURE.md` の §8 に、設計の「直す文書」の表の 3 行を足す
  - 1.2 の表のうち、まだ着地していない spec の `brief.md` に、設計の「後から着地するとき」の欄の中身を 1 本ずつ書く。欄が「同左」のものは「先に在るとき」の欄を使い、することの無い spec には書かない。`ukadoc-catalog-refresh` には、増えたタグの段を決めて 2 つの表に行を足すこと、`sakura-time-critical` には、運び名の説明を「読む段が落とす」に揃えること、`file-watch-directives` には、受け口で影響の記録を呼び、担当の一覧に自分を足すことを必ず入れる（もう書いて在る行は、中身が合うことだけを確かめる）
  - 文書の例の行が、5.2・5.3・5.4 のテストで出た記録の欄と順に一致する。設計の「文書」の節に挙げた文書の全部が直っている。申し送りの要る spec の全部に行が在る
  - _Boundary: doc/impact-tiers.md, COMPAT_ARCHITECTURE.md, 後から着地する spec の brief_
  - _Depends: 5.2, 5.3, 5.4, 5.6_
  - _Dispatch: mechanical — 書く中身を設計が与える_
  - _Requirements: 4.2, 7.1, 7.5_

- [x] 6.3 触ったクレートのテストを Windows で通す
  - `areka-parsers`・`areka-sakura`・`areka-ghost`・`areka-runtime`・`areka-session`・`areka-mcp`・`areka` のテストを回す。`areka` の `alloc_talk_*` の 3 組は別のプロセスで回す。リポジトリを見張る `log-capture-kit` のテストも回す
  - `cargo check --workspace --all-targets` と、触ったクレートの clippy に警告が無く、`cargo fmt --all -- --check` が通ることを見る
  - 期待を変えたテストが、設計の「期待を変えるテスト」の表に在るものだけなことを差分で確かめる。1.2 で数を直したものは「Implementation Notes」と照らす
  - 差分に、`Cargo.toml` の変更と、コードの注釈の中の spec の名前・要件の番号・タスクの番号が 0 件なことを確かめる
  - 上の全部が緑で、回したコマンドと結果が「Implementation Notes」に在る。全体テストはここでは回さない
  - _Dispatch: mechanical — 回すコマンドと見る差分が決まっている_
  - _Requirements: 3.1, 3.2, 3.3, 8.1, 8.2, 8.3, 8.4, 8.5_

## Implementation Notes

- W1（当たり）: `InstallCueSink`・`UpdateCueSink` から `Clone` を外して `BootCueSink` を直に実装しても、`cargo check -p areka --all-targets` が通る。受け口を複製しているテストは無く、`clone_box` への置き換えは要らない。型の説明の「[`Clone`] が要る」は 5.3 で直す。
- W2（当たり）: 値が `None` の欄は、標準出力にもログのファイルにも名前ごと出ない。`Some` の欄は `event` のすぐ後ろに、書いた順で出る。記録の呼び出しは 1 つのままでよい。
- W3（当たり）: `SwitchRig` のゴーストへ MCP の `sakurascript` で送った台本の記録は、`log_capture_kit::capture` で 1 件捕まる（`by="mcp:sakurascript"`）。窓口は `update_target_skipped`（`name_not_found`）→ `update_refused`（`NoTargets`）で止まり、背景のスレッドも起きない。起動の挨拶の再生が終わるまで `sakurascript` は `NG:the ghost cannot accept a script now` を返すので、`wait_steady()` の後も `OK` が返るまで送り直す。起動も含めて全部を 1 つの `capture` の中で行う。時間で待たずに終えるには、台本の後ろに `\![raise,OnProbe]\e` を足し、`rig.calls("A")` に `OnProbe` が見えた 2 回目の回りで止める。
- W4（当たり）: 文字列 2 つの控えを `begin_talk` で作っても、`alloc_talk_*` の 3 組は緑（5・8・12 本）で、残る量は 0。`Arc` は要らない。ただし今の足場はインストールと更新の受け口を登録しないので、`extra_sinks` に 2 つを足して測った（わざと漏らすと赤になることも確かめた）。5.3 ではこの登録を残す。回し方は、`crates/areka` で単体テストの exe を `alloc_talk_tests::`・`alloc_talk_shiori_tests::`・`alloc_talk_ways_tests::` ごとに 1 プロセス（1 組 5〜8 分・並べてよい）。
- 1.2 の着地の有無（`main` の `481d62e29`）: 着地の表は 18 行で、名前は 19 本（`click-wait-tag` は 1.2 で足した。`timer-raise-directives` と `tasktray-balloon` が 1 行）。着地した spec は 0 本。19 本とも `spec.json` は `tasks-generated` で、`completed/` に無く、コードにも `query_shiori`・`InlineImage`・`PlacedImage`・`SyncSpeech`・`WaitFromBase`・`FileWatchCueSink`・`combine-upright` などの印が無い。よって、着地を理由に足す行・腕・道具は無い。
  - まだ着地していない 19 本: `check-script-arg-checks`・`range-choice-tag`・`font-size-keywords`・`sakura-time-critical`・`balloon-inline-image`・`zorder-property`・`master-folder-resolve`・`ukadoc-catalog-refresh`・`timer-raise-directives`・`tasktray-balloon`・`mcp-shiori-query`・`shell-tooltip`・`tasktray-ghost-icon`・`file-watch-directives`・`talk-flow-tags`・`text-combine-upright`・`seriko-script-triggers`・`balloon-image-layer`・`click-wait-tag`。
- 1.2 の数え直し（どれも設計の数と同じ）: 検出点 21、`RULES` 14 行（文書の表も 14 行）、受け手の表 60 行（書けない名前は `\f`・`\C`・`\p`・`\v`・`\j`・`areka.prop.set` の 6 つ。段が中か高の行は開く系 6・インストール 1・更新 3）、付録 258 行（高 41・中 16・低 201、族は 8・5・16）、一覧の項目 342、MCP の道具 13（要件の付録の道具の表と同じ名前）、`set_property` で書けて残る名前 7、鍵の表の「`File` で `Writable`」0 行。設計に数の無い `check_script` の診断の一覧（`areka-tools.md` の ⑶）は 22 行で、この spec は行を足さない。
- 1.2 の漏れの確かめ: 今の `Instruction` 20 種類・`ReadNote` 3 種類・`TalkSender` 3 種類は、設計の対応の表に全部在る。受け手の表の鍵にも一覧の項目にも、付録に無いタグは無い。
- 1.2 の網羅台帳: `owner` がこの spec の行は 0 件で、`roadmap-draft.md` にこの spec の `owner_count` は無い。登記は要らない。
- `click-wait-tag` は命令 `ClickWait` と受け手の行 `(play, next)` を足す。`\![play,next,…]` は付録に無く、段は決まっていない。この spec の後に着地すると、`impact_of` の `match` でコンパイルが止まり、受け手の付け忘れのテストが赤になる。
- 新しいワークツリーで `areka-ghost` の `--test ghost`（`shiori4_*`）を回すには、i686 の `areka-shiori-host`・`areka-shiori-testdll-v4` と、この PC 向けの `areka-shiori-host` を先に建てる（このワークツリーでは建ててある）。
- `script_impact_tests.rs` の `play` は WARN と ERROR だけを返す。影響の記録（info）を見る 5.3・6.1 では、`log_capture_kit` の捕捉から影響の記録を拾う道を足す。
- W5（当たり）: `rustfmt` の後の `impact_table.rs` は 476 行。分けない。
- 古い綴り `\q*[ID][タイトル]` は、設計の引き方（最初の `[` の手前まで）では鍵が `q*` になり段なし。低と段なしは記録でも `check_script` でも同じ扱いなので、動きの違いは無い。
- 範囲外の申し送り: `areka-runtime` の `overflow_order_tests::never_passed_passed_zero_and_back_to_zero_look_and_behave_the_same`（`frame_overflow_order_tests.rs:856`）が、クレート全体の走りで 1 回だけ赤になった。単独の走りと、次の全体の走りでは緑。原因は未調査で、この spec の変更とは別の所。
- 6.2 で足すこと: `doc/impact-tiers.md` の `SecurityLevel` の行に、止まったタグには影響の記録が残らないことを書く。
- 3.4 の読み比べ（表を書いた人とは別のサブエージェント）: 付録・`impact_table.rs`・`doc/impact-tiers.md` を 29 の族ごとに、付録→コードとコード→付録の両方向で読んだ。見たのは、綴り・名前と第 1 引数の組・第 2 引数の条件・段・文書の「族」の列。「境目のタグ」の 13 行と、出力先の在る形と無い形の 4 行は、段と条件を別にもう一度見た。直していない違いは 0 件で、コードも文書も直していない。

  | 段 | 族 | 付録のタグの数 | コードの行の数 | 見つけた違い |
  |---|---|---|---|---|
  | 高 | 外のアプリやファイルを開く | 7 | 7 | 0 |
  | 高 | HTTP など | 15 | 15 | 0 |
  | 高 | WebSocket | 4 | 4 | 0 |
  | 高 | 外へ取りに行くイベント | 5 | 5 | 0 |
  | 高 | 接続と時計 | 2 | 2 | 0 |
  | 高 | OS の状態 | 4 | 4 | 0 |
  | 高 | 外のファイル | 3 | 3 | 0 |
  | 高 | 他のアプリの窓 | 1 | 1 | 0 |
  | 中 | 入れる・消す | 3 | 3 | 0 |
  | 中 | 更新する | 3 | 3 | 0 |
  | 中 | 管理するフォルダへ書く | 6 | 6 | 0 |
  | 中 | 共有の予定表 | 2 | 2 | 0 |
  | 中 | 本体の設定と状態 | 2 | 2 | 0 |
  | 低 | 話し手と絵 | 15 | 15 | 0 |
  | 低 | 窓の位置と見え方 | 17 | 17 | 0 |
  | 低 | バルーン | 18 | 18 | 0 |
  | 低 | 文字 | 12 | 12 | 0 |
  | 低 | 時間と進み方 | 15 | 15 | 0 |
  | 低 | 選択肢 | 5 | 5 | 0 |
  | 低 | 終了と切替 | 8 | 8 | 0 |
  | 低 | 読み直し | 12 | 12 | 0 |
  | 低 | イベント | 16 | 16 | 0 |
  | 低 | 音 | 12 | 12 | 0 |
  | 低 | 入力欄と選ぶ窓 | 18 | 18 | 0 |
  | 低 | areka 自身の窓 | 25 | 25 | 0 |
  | 低 | タスクトレイ | 2 | 2 | 0 |
  | 低 | モードと入力 | 15 | 15 | 0 |
  | 低 | 値を読む・覚えない値を書く | 5 | 5 | 0 |
  | 低 | 始めたことをやめる | 6 | 6 | 0 |
  | 計 | 29 族（高 41・中 16・低 201） | 258 | 258 | 0 |

- `overflow_order_tests::never_passed_…`（上の申し送りのテスト）は、4.1 の間にもクレート全体の 3 回の走りのうち 1 回で赤になった。
- `record_command` は `\![…]` の綴りで書くので、頭が `\` の運び手（`\j`）には使わない。開く系は `stamp` を使う。
- `areka-kanade` の `steady_choice_script_tests.rs` を回す絞り込みは `--lib choice_script::tests`（10 本）。ファイルの名前では 0 本に当たって緑になる。
- 5.3 の W4 の確かめ（当たり）: 本物の控え（`ImpactCaller`）を持つ 2 つの受け口を `alloc_talk_test_support.rs` の `extra_sinks` に `TalkProbe` より前に足して残した。3 組とも緑（`alloc_talk_tests` 5 本・`alloc_talk_shiori_tests` 8 本・`alloc_talk_ways_tests` 12 本）で、`Arc` は要らない。
- 範囲外の申し送り: 5.3 の 1 回目の走り（ほかのビルドと並べていた）で、`alloc_talk_shiori_tests::a_long_emo2_talk_through_shiori_leaves_nothing_beyond_a_short_one` が 1 回だけ赤になった（長い → 短い +24 B、短い → 短い −56 B。どちらも確保と解放の回数は同じ）。単独の 18 回（受け口の在る形と無い形で 9 回ずつ）と、その後の組の走りは緑。原因は未特定。控えはトークの写しと一緒に落ち、漏れなら確保の回数が解放より多くなるので、足した受け口が原因とは考えにくい。`alloc_talk_*` がまれに赤になることは、`audit-app-leftovers` と `reactor-compact-text` の記録にも在る。
- 5.4: 切り替えが完了した後まで待たされた `set_property` の書き込みは、前のゴーストの sylphya が閉じているので `Failed` になる。書けていないので記録も残らない（要件 9.3 のとおり）。書き込みが失われること自体は列と終了の作りによるもので、この spec の外。`areka-tools.md` ⑻ の「残る値の名前 7 つ」は手書きなので、書ける名前を足す spec はここも直す。
- 5.6: 引数の無い `\![open,file]` は今の `check_script` では診断 0 件で、段の行だけが返る（引数の診断は、未着地の `check-script-arg-checks` が足す）。5.6 の本文の期待を直した。6.2 で同 spec の brief へ申し送る: 着地したら `open_file_without_an_argument_is_listed` の期待に `unreadable_argument` の 1 行を足し、テストの上のコメントを消す。`impact_lines` は変えなくてよい。
- 6.1: 制限の表に、記録を残す 3 つの受け口の行が無いことは、`RESTRICTIONS` が `pub(crate)` なので `areka-runtime` の `impact_table_tests.rs` に 1 本足して固定した。`script_restriction` と `user_break_cue` のテストは `areka-runtime --lib`、開く系の記録のテストは `areka-session --lib opener` に在る（`areka --bins` で絞ると 0 件に当たる）。未実装のタグのうち `\!` でないもの（`\6`・`\7`・`\m[…]`）は `Raw` になって合図を作らないので、受け口には届かない。
- 6.3（`025614771` の時点）: 触ったクレートのテストは Windows ですべて緑（失敗 0）。
  - `cargo test -p <crate> -j 4`: `areka-parsers` 788、`areka-sakura` 325、`areka-ghost` 488、`areka-runtime` 1898（ignored 3）、`areka-session` 1219（ignored 5）、`areka-mcp` 157、`log-capture-kit` 163（ignored 2）。
  - `cargo test -p areka --bins -j 4 -- --skip alloc_talk_`: 2194（ignored 1）。`cargo test -p areka --test '*' -j 4 --no-fail-fast`: 139（ignored 11）。`areka` の単体テストの exe を組ごとに別のプロセスで: `alloc_talk_tests::` 5、`alloc_talk_shiori_tests::` 8、`alloc_talk_ways_tests::` 12。まれに赤になる 2 本は、この走りでは緑。
  - `cargo check --workspace --all-targets -j 4`・触った 7 クレートの `cargo clippy --all-targets`・`cargo fmt --all -- --check`: 終了コード 0。clippy の警告は 0 件ではない。残っているのはどれもこの spec より前から在る行で、変えたファイルの中では `log_history.rs:315` と `crates/areka/src/mcp/check_script_tests.rs:160` の 2 件。この spec の書いた行の警告は 0 件。
  - 差分: `Cargo.toml`・`Cargo.lock` の変更は 0 件。注釈とテストの名前の中の spec の名前・要件の番号・タスクの番号は 0 件。期待を変えたテストは設計の表の中だけ（`render` の引数を足した `areka` の 2 ファイルが表から漏れていたので、表に足した）。
  - full suite: left to /kiro-complete
- 最終検証（`/kiro-validate-impl`）: GO。Critical 0・Important 0。要件は 62 項のうち 61 が全部、5.6 が一部。実機の起動は `smoke_boot_loop_exit` の `gui_argv_direction_…` と `emo2_mcp_real_run` の 2 本が緑（排他テストの机で 1 回ずつ）。
- `/kiro-complete` の棚卸で決めること:
  - 要件 5.6 は「引数の誤りで効かないタグ」にも診断と段の行の両方を求めるが、今の `check_script` に診断の無い誤り（引数の無い `\![open,file]` など）では段の行だけが返る。診断は `check-script-arg-checks` が足す。要件の文に「それまでは段の行だけを返す」を足すかは開発者の判断。
  - `alloc_talk_shiori_tests` の 1 回きりの赤は、`main` に在る `alloc-talk-cage-flakes` の brief の表へ渡す（`extra_sinks` にインストールと更新の受け口が増えたことも書く）。`overflow_order_tests` の赤（2 回）は `areka-test-parallel-flakes` の brief へ渡す。
  - 切り替えの完了まで待たされた `set_property` の書き込みが失われる件（5.4 の控え）は、起票するか見送るかを決める。
  - `sstp-receive`・`direct-sstp` の brief に「送り手は `TalkSender` の新しい種類にし、`ImpactCaller::of_talk` に呼び名を足す」を渡す。
  - `areka-mcp` を変えたので、マージの後に `tools/mcp-bridge-install.ps1` を回すか、回さない理由を残す。
  - 全体テストの前に `main` を取り込む（`tools/test-all.ps1` に段が 1 つ増えている）。
- 完了時の棚卸: その場で解決 2 件・申し送り 4 件・起票 0 件。
  - 完了時にその場で解決 1: 設定の窓と MCP の `set_property` が積んだ書きが、ゴーストの切り替えとアプリの終了で失われる。`GhostRuntime::shutdown` が、積まれた書きの札（`OutsideWriteTicket`）が落ちるのを 3 秒まで待ってから sylphya を閉じる形に直した。3 秒を超えた分は書かれず、`outside_writes_abandoned` の警告が残る。
  - 完了時にその場で解決 2: `overflow_order_tests::never_passed_…` のまれな赤。原因は、実時間 1 秒ごとに出る所要の記録 `[frame_cost]` が、比べる区間に入ることがあるため。この記録を比べる対象から外した。
  - 申し送り: `alloc-talk-cage-flakes`（赤の 1 行と、増えた受け口）・`sstp-receive`・`direct-sstp`（送り手の種類）・`script-consent-window`（段と出どころの引き方）。
  - 変えていない決め: 答えの前にゴーストが替わると、書けていても `NG:Specified ghost is not active` と答える（`mcp-set-property` の決め）。
  - 要件 5.6 の文は変えていない。引数の誤りの診断は `check-script-arg-checks` が足し、そこで全部を満たす。

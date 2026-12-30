# Implementation Plan

> **始める前に**: 前提の spec `network-update-canon-order` の実装が `main` に入っていること。入っていなければ始めない。続けて `/kiro-validate-design update-check-options` で、設計と実物のずれを確かめて直す。設計は `51b6da6` のコードと、前提の spec の設計書だけを読んで書いたもので、組み立てもテストもしていない。
>
> **同じ時期に進めないもの**: `check-script-arg-checks`・`balloon-markers`・`balloon-delete`・`crate-tangle-interface`・`ghost-material-metadata`・`master-folder-resolve`（同じファイルを触る）。
>
> **守ること**: 台本の受け口がオプションを受け取るのは 5.1 である。それより前のタスクでは、オプションの付いた要求は今のとおり断られるままにする。

- [ ] 1. 前提の確かめ
- [ ] 1.1 パッケージの入れ先の断り（#798）が、前提の実装の後も働くことを確かめる
  - 設計の「前提と違ったとき」の表の 1 行目の 4 つの欄・判定と、`worker_alias_tests.rs` の 2 テストが在るかを見る。落ちていれば、`51b6da6` の形へ戻してからほかの作業を始める
  - 自動更新で、写した後に断る印をもう一度見ているかも確かめる。見ていなければ 3.2 で足す（前提の設計に無い穴である）
  - 入れ先の断りの 2 テストが通り、確かめた結果がこのファイルの末尾の「Implementation Notes」に書かれている
  - _Boundary: WorkerPorts, TargetRun_
  - _Dispatch: standard — 前提の実装を読み、落ちていれば元へ戻す_
  - _Requirements: 7.11_

- [ ] 1.2 前提の実装を、設計の表の残りの行と突き合わせる
  - 観測者と門の順、`Stopped` の片付けで残った物の記録、`needs_copy` の答え、締めの後の待ちの切り出し、紐づくバルーンの比べ方、差分 0 件で止めたときの戻り値を確かめる
  - 違う所は、表の「違ったときに変える所」のとおりに design.md を直す。止める口・台詞の待ち・2 段の総括のどれかが設計と違えば、先へ進まずに開発者へ報告する
  - エンジンが `Stopped` の片付けの残りを記録しないときだけ、記録する 1 行をエンジンに足す
  - コードを直す所は、観測者と門の順を 2.5、`needs_copy` の答えと紐づくバルーンの比べ方を 3.1、締めの後の待ちの切り出しを 4.1 で直す
  - 表の全部の行の答えと、直すタスクの番号が「Implementation Notes」に書かれている
  - _Boundary: TargetRun, OrderProcedure, WorkerPorts, areka-update_
  - _Dispatch: standard — 実物を読んで設計と照らし、ずれを直す_
  - _Requirements: 3.8, 6.3_

- [ ] 2. 名前・Reference・進め方の値を用意する
- [ ] 2.1 (P) kanade の許可表に 5 語を足す
  - `OnUpdateCheck*` の 4 語と `other_homeurl_override` を、正典の URL の行と一緒に足し、「載せない」という説明と語数を直す
  - 並びを固定しているテストを、新しい並びへ書き換える（消さない）
  - `areka-kanade` のテストが通り、5 語が許可表に在ることをテストが示す
  - _Boundary: 許可表_
  - _Depends: 1.2_
  - _Dispatch: mechanical — 足す語と直すテストを設計が与える_
  - _Requirements: 2.2, 2.5, 2.11, 5.1, 7.7_

- [ ] 2.2 (P) `descript.txt` の作者名を読む関数を足す
  - `craftmanw`、無ければ `craftman`、どちらも無ければ「無い」を返す。シェルとバルーンの両方で使う
  - 4 通り（両方・片方ずつ・どちらも無い）のテストが通る
  - _Boundary: DescriptAuthor_
  - _Depends: 1.2_
  - _Dispatch: mechanical — 今の読み手に倣って鍵を 2 つ読む_
  - _Requirements: 5.5_

- [ ] 2.3 (P) 進め方の値を、受付から背景スレッドの口まで通す
  - 普通・確かめるだけ・試すだけの値と、要求と進め方を包む型を作る。既定値と自動の変換は付けない。優先順は `checkonly` ＞ `testonly` ＞ ほかとし、`recovery` だけなら普通の更新にする
  - 受付・預かり・断り・依頼・背景スレッドの口が、この値を運ぶ。受け口・メニュー・自動更新は、いつも普通の更新を渡す
  - 先に `check-script-arg-checks` が着地していれば、進め方の値だけを `areka-runtime` の `update_args.rs` に置いて `areka` が再輸出する。包む型は `areka` に置く
  - 優先順のテストと、答え待ちの間に預かった要求が進め方を保つテストを足す
  - `areka` の更新の今のテストが、型に合わせた書き換えだけで通る（普通の更新の動きは変わらない）
  - _Boundary: UpdateMode, UpdateDesk, ReadonlyRefusal_
  - _Depends: 1.2_
  - _Dispatch: mechanical — 型の形と通す所を設計が与える_
  - _Requirements: 1.5, 1.6, 1.9_

- [ ] 2.4 確かめるだけのイベントの名前と Reference を作る
  - 4 語の名前、進め方で断りと総括の名前を選ぶ関数、確かめた結果の Reference、更新先を問い合わせる 5 欄の Reference を足す。成功の締めの Reference は、試すだけの更新と共有できる形に取り出す
  - 件数は 1 を引かず、`useorigin1` を受け取らない形にする
  - 23 語が互いに違い許可表に在ること、差分 0 件・2 件の Reference、5 欄の並び、進め方ごとの名前を判定するテストが通る。「送らない」を固定していたテストは、新しい語数へ書き換える
  - _Boundary: Refs_
  - _Depends: 2.1, 2.3_
  - _Dispatch: mechanical — 名前と欄の値を設計が与える_
  - _Requirements: 2.2, 2.3, 2.4, 2.6, 2.12, 5.4, 7.7_

- [ ] 2.5 普通の更新でなければ、本物の口が置き換えの直前で必ず止める
  - 手続きの観測者の答えに関わらず、`CommitBegin` で止め、門の書く段へ入らず、`error!(update_commit_blocked)` を残す
  - 観測者がいつも「続ける」と答える形で直に呼ぶテストを足す。確かめるだけ・試すだけでは、フォルダの中身が前と同じで記録が 1 件残り、普通の更新では置き換わる
  - 上のテストが、新しいファイル `worker_dry_run_tests.rs` で通る（`worker_tests.rs` には書き足さない）
  - _Boundary: WorkerPorts_
  - _Depends: 2.3_
  - _Dispatch: standard — 門と観測者の順を守って 2 つ目の守りを入れる_
  - _Requirements: 2.13, 3.7, 7.2, 7.3_

- [ ] 3. 対象を写さずに見定め、更新先の差し替えを全部の入口へつなぐ
- [ ] 3.1 対象を写さずに見定める口を取り出す
  - 断る印（エイリアス・入れ先）と、書ける置き場にもう在る写しへのフォルダの替え方を、何も書かずに答える。写す口は、この口を先に呼んでから写す
  - 紐づくバルーンと今のバルーンは、写さない進め方でも、両方を写し先に直してから比べる
  - `needs_copy` が、ゴーストと更新先の無い対象に偽を答えることをテストで確かめ、違えば直す
  - 写しが在る・無い・入れ先の中・エイリアスに重なる、のそれぞれのテストが通り、どの場合も置き場に何も作らない。`worker_alias_tests.rs` は書き換えなしで通る
  - _Boundary: WorkerPorts, OrderProcedure_
  - _Depends: 2.5_
  - _Dispatch: standard — 1 つの関数から判定を切り出し、写す側と共有する_
  - _Requirements: 2.9, 2.13, 2.14, 3.9_

- [ ] 3.2 自動更新で、写しに失敗した対象を入れ先のまま更新しない
  - 自動更新の確かめにも、写さずに見定める口を使う
  - 写した後に断る印をもう一度見て、立っていれば 2 回目の走行を回さず、`readonly` の失敗で締める
  - 写しに失敗する自動更新のテストで、2 回目の走行が 0 回で、入れ先の中身が前と同じである。差分が分かるまで写さない前提のテストも通る
  - _Boundary: TargetRun, OrderProcedure_
  - _Depends: 3.1_
  - _Dispatch: standard — 自動更新の途中に判定を 1 つ足し、前提の順を保つ_
  - _Requirements: 5.12, 7.11_

- [ ] 3.3 SHIORI へ更新先を問い合わせる本物の口を作る
  - 5 欄の Reference を付けて `other_homeurl_override` を 1 回問い合わせ、値・値なし・空・失敗・送れなかったの 5 通りを、設計の表のとおりに写す
  - 答えを待つ前に `info!(update_homeurl_query)` を 1 行残す（答えない SHIORI では、対象 1 つにつき最長 60 秒待つため）。失敗は `warn!` を 1 件残す
  - 門が閉じているか、自動更新が取りやめになっていれば、問い合わせない
  - 偽の kanade のテストで、5 欄の値、作者名の順、答えの 5 通り、待つ前の記録 1 件が確かめられる
  - _Boundary: WorkerPorts_
  - _Depends: 2.2, 2.4, 3.1_
  - _Dispatch: standard — 既存の問い合わせの道に答えの写しを組む_
  - _Requirements: 5.4, 5.5, 5.7, 5.9, 6.3, 7.6_

- [ ] 3.4 更新先の差し替えを、普通の更新と自動更新へつなぐ
  - 断る判定と飛ばす判定の後、最初の定義の取得の前に、シェルとバルーンだけを対象 1 つにつき 1 回問い合わせる。差し替えたら、元と新しい更新先を記録に 1 件残す
  - 自動更新の 2 回の走行は、同じ答えを使う。使えない URL は、手で行う更新では `paramerror` の失敗にし、自動更新では `warn!` だけを残す
  - 差し替えた値は、その対象の間だけ持つ。`descript.txt` とメニューの判定は変えない
  - 問い合わせが届くことで赤くなる既存のテスト（`shared_shell_tests.rs`・`worker_panic_tests.rs`・`worker_tests.rs`・`shared_shell_memory_tests.rs` の偽の kanade）に、`other_homeurl_override` へ「値なし」と答える応えを足す。`worker_tests.rs` は 980 行なので、共有の補助を使って 1,000 行以内に収める
  - 偽の口のテスト（`homeurl_override_tests.rs`）で、入口ごとの回数・時機・差し替えの結果と、ゴースト・更新先の無い対象・断る対象での 0 回が確かめられ、`areka` の更新のテストが全部通る
  - _Boundary: TargetRun, OrderProcedure_
  - _Depends: 3.2, 3.3_
  - _Dispatch: standard — 全部の入口に 1 つの関数を通し、順を守る_
  - _Requirements: 5.1, 5.2, 5.3, 5.6, 5.7, 5.8, 5.9, 5.10, 5.11, 5.12, 5.13, 5.14, 6.2, 7.6, 7.7_

- [ ] 4. 試すだけ・確かめるだけの道を作る
- [ ] 4.1 試すだけの更新を、普通の更新の道に足す
  - 締めの前までは普通の更新と同じに進み、置き換えの直前で止め、`changed` と試したファイルの一覧で締める。読み直しは頼まない
  - 締めを送った後の待ちと、その答えの写しを関数 1 つにし、4.2 が使えるようにする（前提の実装で分かれていれば、そのまま使う）
  - 対象を始める記録に進め方の欄を足し、最後まで試せたら `info!(update_test_finished)` を残す。エンジンが置き換えて戻った場合（届かない見込み）は `error!(update_dry_run_committed)` を残し、読み直しは頼まない
  - 写しの無い同梱の物は、問い合わせも取得もせずに `readonly` の失敗にする。途中でゴーストが居なくなるか終了が始まれば、締めを送らない
  - 偽の口のテスト（`procedure_testonly_tests.rs`）で、イベントの並び、総括の件数、読み直し 0 回、差分なし・MD5 の失敗・終了・居なくなった場合・エンジンが置き換えて戻った場合が確かめられる
  - 問い合わせが、シェル・バルーンで対象 1 つにつき 1 回、ゴーストで 0 回で、差し替えた更新先がエンジンへ渡ることを `homeurl_override_tests.rs` に足す
  - 本物のエンジンのテストで、全ファイルを取得し、フォルダの中身が前と同じで、作業場所が残らず、`delete.txt` に載ったファイルも残っている
  - _Boundary: TargetRun_
  - _Depends: 3.4_
  - _Dispatch: standard — 止めた後の締めを組み、終了との見分けを作る_
  - _Requirements: 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 3.9, 5.2, 6.3, 7.3, 7.6_

- [ ] 4.2 確かめるだけの対象 1 つの一周を作る
  - 更新先を決め、定義を取得して比べ、差分が決まった所で止め、`OnUpdateCheckComplete` か `OnUpdateCheckFailure` を 1 回送って台詞の終わりを待つ。定義の取得より後の進捗では、いつも「止める」と答える
  - 置き換え・写し・読み直しを頼む口を呼ばない。対象がシェル・バルーンでもイベント名を変えない。エンジンが置き換えて戻った場合（届かない見込み）は `error!(update_dry_run_committed)` を残す
  - 偽の口のテスト（`check_run_tests.rs`）で、差分あり・なし・失敗の 3 種・断る対象・飛ばす対象の、名前と Reference と待ちが確かめられる
  - 問い合わせが、シェル・バルーンで対象 1 つにつき 1 回、ゴーストで 0 回で、差し替えた更新先がエンジンへ渡ることを `homeurl_override_tests.rs` に足す
  - 本物のエンジンのテストで、差分のファイルの取得が 0 件で、フォルダの中身が前と同じである
  - _Boundary: CheckRun_
  - _Depends: 3.4_
  - _Dispatch: standard — 新しい一周を、設計の結果の表のとおりに組む_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 2.10, 2.13, 2.14, 5.2, 6.3, 7.1, 7.2, 7.6_

- [ ] 4.3 確かめるだけの更新を要求の一周へつなぎ、総括と断りの名前を替える
  - 対象の順・飛ばし方・紐づくバルーンは普通の更新と共有し、対象ごとの一周だけを進め方で分ける
  - 総括は `OnUpdateCheckResultEx`、台本が返らなければ `OnUpdateCheckResult` を続ける。ほかの更新が走っている断りと、読み取りだけの起動の断りも、確かめるだけの名前にする
  - 3 種の対象が混ざる要求・`\![updateother]` の形・総括に台本が返る／返らない・`executing`・読み取りだけの起動・自動更新の確かめを取りやめて始まる場合のテストが通る
  - _Boundary: OrderProcedure, UpdateDesk, ReadonlyRefusal_
  - _Depends: 4.1, 4.2_
  - _Dispatch: standard — 手続きと窓口をまたいで名前の選択をつなぐ_
  - _Requirements: 2.9, 2.11, 2.12, 2.15, 2.16, 2.17, 7.1_

- [ ] 5. 台本の受け口でオプションを受け取る
- [ ] 5.1 3 つのタグのオプションを読み、進め方へ畳む
  - `\![updatebymyself]` と `\![update,…]` は裸の語、`\![updateother,…]` は `--option=` を読む。知らない語とタグに合わない書き方は、要求ごと断って `warn!` を 1 件残す
  - 受けた要求は、進め方と読んだオプションを記録に 1 件残す。影響の記録と段は変えない
  - 「断る」を固定していたテストは、受けるテストと、知らない語・合わない書き方を断るテストへ書き換える
  - タグごとの書き方・並べた場合・くり返し・位置の違い・断る場合のテストが通り、断ったときは窓口まで通しても依頼が 0 件である
  - 先に `check-script-arg-checks` が着地していれば、設計の「どちらが先に着地しても合わせる」の表の右の列のとおりに、同じタスクで診断（`strict_args.rs`）・道具の説明（`areka-tools.md`）・そのテストも直し、`areka-runtime` のテストも通す。受け取るオプションには「未対応」と答えない
  - _Boundary: UpdateCue, ScriptCheck_
  - _Depends: 4.3_
  - _Dispatch: standard — タグごとに違う読み方と断り方を作る_
  - _Requirements: 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 1.8, 1.9, 6.1, 6.3, 6.6, 6.8, 7.5, 7.7_

- [ ] 5.2 (P) `recovery` の意味を、エンジンのテストで固定する
  - 手元の更新定義が配布先と同じで、ファイル 1 つだけが壊れているとき、そのファイルを取り直す。定義に載っていない手元のファイルは残る。エンジンのコードは変えない
  - 足したテストと `areka-update` の今のテストが通る
  - _Boundary: areka-update_
  - _Depends: 1.2_
  - _Dispatch: mechanical — 今のテストの足場に、値の決まった 1 件を足す_
  - _Requirements: 4.1, 4.2, 4.3, 7.4_

- [ ] 6. 文書を実装に合わせる
- [ ] 6.1 (P) 対応表と網羅台帳を直す
  - `doc/compat-architecture.md` §8 の更新オプションの行を書き換え、`other_homeurl_override` の行を足し、要件の議題 2〜16 の決めを書く。`testonly` の成功の締めが、普通の `OnUpdateComplete`（`changed`）であることも書く
  - 台帳の `OnUpdateCheck*` の 4 行・`other_homeurl_override`・更新のタグ 3 行を直し、`owner` を登記する。`briefing-shiori.md` の「いまも送らない」の 3 か所の後に、日付つきの追記を足す（元の文は残す）
  - 報告書を生成器で作り直し、`cargo test -p ukadoc-survey` が通る
  - _Boundary: Docs（doc/）_
  - _Depends: 5.1_
  - _Dispatch: mechanical — 直す行と中身を設計が与える_
  - _Requirements: 6.4, 6.5, 6.9_

- [ ] 6.2 (P) マニュアルに使い方を書き、制限の 2 行を消す
  - `book/src/authors.md` の 2 つの節を、オプションの使い方・届くイベント・更新先の差し替え・SSP と違う所の説明へ書き換え、同じ章の古くなった文も直す。`book/src/trouble.md` の該当の 2 行を消す
  - 版の印を `book/AUTHORING.md` に従って付ける
  - マニュアルの検査が通り、「使えない」「差し替えられない」と書いた所が残っていない
  - _Boundary: Docs（book/）_
  - _Depends: 5.1_
  - _Dispatch: standard — 作者が読む説明を新しく書く_
  - _Requirements: 6.7_

- [ ] 6.3 (P) 台本の検査を持つ spec へ申し送る
  - `check-script-arg-checks` がまだ着地していなければ、設計の「どちらが先に着地しても合わせる」の表の右の列を、相手の `brief.md` へ書く
  - 先に着地していれば、診断・説明・テストは 5.1 で直してある。残った「更新オプションは未対応」の文が、`crates/` と `doc/ssp-mcp/` に無いことを `grep` で確かめる
  - 申し送りが相手の `brief.md` に在るか、`grep` の結果が 0 件である
  - _Boundary: ScriptCheck の文書_
  - _Depends: 5.1_
  - _Dispatch: mechanical — 書く中身を設計の表が与える_
  - _Requirements: 6.6_

- [ ] 7. 通しの確かめ
- [ ] 7.1 触ったクレートのテストを通し、変えない約束を見る
  - `areka`・`areka-update`・`areka-kanade`・`areka-ghost`・`ukadoc-survey` と、5.1 で触ったクレートのテストと clippy が通る
  - 書き換えたテストが、設計の「書き換えるテスト」の表と合い、置き換え無しに消えたテストが無い。ネットへ出る常時のテストが無い
  - 環境変数・外部のクレート・完了した spec の文書の変更が 0 件で、1,000 行を超えるファイルが無い
  - _Depends: 5.2, 6.1, 6.2, 6.3_
  - _Dispatch: mechanical — 決まったコマンドを回し、差分を表と照らす_
  - _Requirements: 6.3, 6.9, 7.7, 7.8_

- [ ] 7.2 実機で確かめて記録する（開発者が行う）
  - 差分を置いたローカルの配布先と、4 つの確かめに使うゴーストの台本を用意する
  - 開発者が、⑴ 確かめるだけで更新されず件数を言う ⑵ 続けて更新できる ⑶ 試すだけの後もファイルが元のまま ⑷ 差し替えた配布先からシェルかバルーンが更新される、を見る
  - 結果が、この spec のフォルダの `real-machine.md` に在る。見ていない項目は「見ていない」と書かれている
  - _Dispatch: standard — 配布先と台本を用意し、結果をまとめる_
  - _Requirements: 7.9, 7.10_

## Implementation Notes

（実装の時に書く）

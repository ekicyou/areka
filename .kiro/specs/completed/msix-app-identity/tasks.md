# Implementation Plan

> **始める条件**: 次の 2 つがそろうまで、どのタスクにも入らない。
> 1. タグ `v0.4.1` が公開され、その `main` をこのブランチへ取り込んでいること。
> 2. `/kiro-validate-design msix-app-identity` をその時点のコードで走らせ直し、設計とのずれを `design.md` に反映していること。この設計は、実装より前に文書だけで作ったため。
>
> 2026-12-26 に 2 つともそろった（`main` の `481d62e29`）。
>
> **進め方**
> - 組み立てと試験は Windows で行う。どのタスクも、終わりにワークスペースが組み立てられ、触ったクレートの試験が通る状態にする。
> - 型を変えるタスクは、呼び手と試験の直しまでを同じタスクに含める。`design.md` の一覧に無い呼び手が見つかったら、それも同じタスクで直す。
> - 後のタスクで初めて使う関数に未使用の警告が出たら、`allow` で消さず、使うタスクで消えることを確かめる。
> - zip 版の今の試験は、期待する値を変えない。変えないと通らないときは、止まって報告する。
> - 「【開発者の PC】」のタスクは、証明書の信頼・画面の操作・Claude Desktop の設定を開発者が行う。エージェントは手順の用意と結果の記録を受け持ち、測っていない値を書かない。

- [x] 1. 実機の測り（ほかの実装より先）
- [x] 1.1 package identity を OS に聞く口を作る
  - 指示書を 1 枚足して束縛を作り、`areka-user-data` に `windows-core` を足す。束縛は手で書かない
  - パッケージの名前・ファミリー名・パッケージのフォルダを読む。identity なし・あり・読めないの 3 つに分け、読めないときは呼び出しの名前と番号を持たせる
  - `unsafe` には、頼っている前提を `// SAFETY:` で書く
  - パッケージでない試験のプロセスで「identity なし」が返る。`cargo run -p tool-bindings -- --check` が食い違い 0 で、`areka-user-data` の試験が通る
  - _Boundary: PackageDetect_
  - _Dispatch: standard — OS の答えの分け方と長さの受け渡しを組む_
  - _Requirements: 1.1, 1.3, 7.2_

- [x] 1.2 自分のパッケージかを判定し、測りの道具で事実を並べて出す
  - 「同じか、その下か」の比べを新しいファイルに置き、今の写しの検査が使う綴りの比べもそこへ移す。写しの検査の動きは変えない
  - 判定は値から決める。自分のパッケージだけを MSIX 版の起動とし、別のアプリの物・読めない物・identity なしは zip 版の起動とする。`AppxManifest.xml` が隣に在るかも持たせる
  - 判定の記録を 1 件残す。読めないときだけ warn。入れ先に居るのに自分の identity が無いときは、別の warn を 1 件出す。文は ASCII
  - 測りの道具は、設計の「最初のタスク」の 1 に挙げた事実を標準エラーへ 1 行ずつ出す。`--write` を付けたときだけ試しのファイルを置く
  - 設計の Unit Tests の判定・比べ・記録の 3 項目が通り、ふつうの端末から道具を起こすと「zip・identity なし」が出る
  - _Boundary: PackageDetect_
  - _Dispatch: standard — パスを揃える手順と、短い名前・ジャンクションの試験を組む_
  - _Requirements: 1.2, 1.3, 1.4, 2.9, 7.3_

- [x] 1.3 【開発者の PC】実機で先に測り、進むか止まるかを決める
  - 設計の「最初のタスク」の 2〜3 の手順で、道具を 2 つの exe の名前で置いて包み、`tools/msix-local.ps1` の `sign` と `install` で入れ、ふつうの端末の別名と Claude Desktop の両方から起こす。`Add-AppxPackage -Register` は使わない。使ったマニフェストの文も残す
  - 包みと署名はエージェントが行う。証明書を信頼に足す `certutil`（管理者の窓）・端末から起こすこと・Claude Desktop の操作は開発者が行う。渡すコマンドは絶対パスで書く
  - 測るのは設計の表の「先」の行: M1〜M9・M13・M15。中継の identity（M7）・専用のフォルダの場所（M4）・別名のパス（M9）を必ず含める。Claude Desktop は Store 版で必ず測り、そうでない版は手元に在れば測る。M8 は入れ先（`WindowsApps` の下）の exe を別名を通さずに起こして見る。M9 は別名を切った後も見る
  - **止まる条件**: M1・M2・M5・M6 のどれかが仮の答えと違うか、M4 で専用のフォルダを WinRT でしか取れないと分かったら、2 以降へ進まず開発者に報告する。ほかの行が違ったときは、表の「外れたら直す所」に従って `design.md`（要るなら `requirements.md`）を直し、開発者が認めてから、その行に関わるタスクへ進む
  - 測れなかった行は「測れなかった」と理由を書く。止まる条件に挙げた行が測れなければ、進まない
  - `verification/measure.md` に、測った日・Windows の版・「先」の全部の行の結果・進むか止まるかの決めが書いてある。試しのパッケージは外してある（証明書は 6.2 まで残す）
  - _Boundary: 実機の測り_
  - _Dispatch: mechanical — 手順と記録の形を設計が与え、操作は開発者が行う_
  - _Requirements: 7.5, 7.6_

- [x] 2. 置き場の決め方（1.3 で「進む」と決めた後）
- [x] 2.1 判定の結果を、置き場の決め方の入力まで届ける
  - 置き場の入力に判定の結果を足し、調べる口・準備の口 2 つ・`areka-session` の形を覚える所・中継の設定の読みまで値で渡す。判断の中身はまだ変えない
  - `areka-session` に、プロセスで 1 回だけ判定して覚える口と、MSIX 版かを答える口を置く。中継は起動で 1 回だけ判定する
  - 入力を直に組んでいる試験を全部、「ふつうの zip」の値で埋める
  - MSIX 版の値のときは、winget の控えと書けるかを調べない
  - `areka-user-data`・`areka-session`・`areka`・`areka-mcp-bridge` の今の試験が、期待する値を変えずに通る
  - _Boundary: PackageDetect, UserRootDecision, SessionPackage, BridgeConfig（値を渡す所だけの結合）_
  - _Depends: 1.3_
  - _Dispatch: mechanical — 欄と引数を 1 つずつ足し、呼び手を合わせる_
  - _Requirements: 1.1, 1.5, 7.1_

- [x] 2.2 MSIX 版では専用のフォルダを使い、使えないときは「使えない」と答える
  - 順は、絶対パスの `AREKA_USER_ROOT` → 専用のフォルダ → 使えない。空か相対の値は error を 1 件残して無いものとする。隣へも `%LOCALAPPDATA%\areka` へも倒れない
  - 専用のフォルダは、親が在るときだけ 1 段作る。親も無ければ「使えない」。`AREKA_USER_ROOT` のフォルダは今と同じく作り、作れなければ「使えない」
  - 形の答えに「使えない」を足し、直に組んでいる所と、判断を全部の腕で分けている試験を同じタスクで直す
  - 読み取りだけの起動は何も作らず、「使えない」も返さない
  - 中継の側の決める口（作らない方）も、「使えない」を「決められない」と答える。ここは全部の腕で分けていないので、組み立てでは漏れが分からない。記憶の置き場を答える関数は、「使えない」形に場所を返さない
  - MSIX 版で `LOCALAPPDATA` が無い・相対のとき、中継が控えなしになり、入れ先に何もできない試験が通る
  - 置き場の記録に、専用のフォルダを選んだ理由を載せる。使えないときの error の文は、隣で続ける場合と分ける
  - 設計の Unit Tests の `decide`（MSIX・zip）と、Integration Tests の `establish_from`（MSIX）が通る。偽の `%LOCALAPPDATA%\areka` の木は前後で変わらない。形を直に組んでいる `areka-session` と `areka` の試験も通る
  - _Boundary: UserRootDecision, BridgeConfig（中継の控えの場所の結合）_
  - _Dispatch: standard — 判断の腕と、作る・止めるの場合分けを足す_
  - _Requirements: 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8, 7.1, 7.3_

- [x] 2.3 入れ先の中を指す環境変数を断り、中継の控えの場所を合わせる
  - MSIX 版で `AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` が入れ先か、その下を指すときは、何かを作る前に「使えない」と答え、環境変数の名前を持たせる。読み取りだけの起動は見ない
  - 中継の側の決める口は、入れ先に居て identity が無いときを環境変数より先に見る。次に入れ先の中を指す環境変数を見る。どちらも控えなしになる
  - identity が無いときの記録を中継に 1 件足す。頭は `[bridge]`、文は ASCII。値を足した列挙を分けている中継のコードも同じタスクで直す
  - 設計の Integration Tests の「環境変数が入れ先の中」と `locate_app_profile` の 2 項目が、中継の設定の試験も含めて通る
  - 中継の exe が変わるので、開発者の机で中継を置き直した結果も報告する（`tools/mcp-bridge-install.ps1`。環境変数が無ければ何もしない）
  - _Boundary: UserRootDecision, BridgeConfig（中継の控えの場所の結合）_
  - _Dispatch: standard — 見る順と、止める・控えなしの 2 通りの答えを組む_
  - _Requirements: 1.5, 2.3, 2.4, 2.5, 2.7, 2.9, 3.1, 7.3_

- [x] 3. 起動の止め方と、入れ先の守り
- [x] 3.1 置き場が使えないときに、告知して起動を止める
  - 「使えない」を今の「記憶を書けない」の失敗に直す。場所の分かる物は告知の「置き場」に出し、環境変数のときは理由にその名前を書く
  - `main` の並びを、記録の初期化 → 判定 → 起動オプション → 読み取りだけの旗 → 置き場の確かめ → ログのファイルを開く、にする。ほかの並びは変えない
  - 設計の Integration Tests の「使えない 4 種」の告知の文と、`main.rs` の本文で並びと 1 回だけの呼び出しを見る試験が通る
  - ふつうの zip の形で areka を起こし、今までどおり立って、判定の記録がログのファイルに 1 件入る
  - _Boundary: BootGate_
  - _Dispatch: mechanical — 失敗への直し方と起動の並びを設計が与える_
  - _Requirements: 1.1, 1.2, 2.5, 7.1_

- [x] 3.2 入れ先を使う答えを断る守りを作る
  - 守るかどうかを World の資源で持ち、`main` が起動で 1 回据える。zip 版と読み取りだけの起動は「守らない」
  - 今の写しの口は変えず、その答えが入れ先の中なら断る 1 段を被せる。断ったフォルダと写し先の両方を持たせる。並びに利用者ごとの置き場の印が無いとき（`AREKA_ROOT`）は断らない
  - 断るときは error を 1 件残す
  - 設計の Integration Tests の「守りの 1 段」が通る。写しを失敗させた木で、守るときは断り、守らないときは今と同じ元のフォルダが返る
  - _Boundary: SessionPackage, InstallGuard_
  - _Dispatch: standard — 断る条件を 1 か所にまとめ、失敗の木を作る試験を組む_
  - _Requirements: 3.1, 3.2, 7.3_

- [x] 3.3 起動のゴーストに守りを当てる
  - 起動の前の写しの口を「断った」を返せる形に変え、呼び手と、この口を渡している `areka-session` と `areka` の試験を全部同じタスクで直す
  - 1 体目が断られたら、記憶を書けないときの告知の場面を返して起動を止める。「置き場」には写し先を載せる
  - 復元の 2 体目以降が断られたら、記録を残して飛ばし、1 体目は起こす
  - 位置の引数と `--ghost` の絶対パスで入れ先のゴーストを指したときも止める。理由に「入れ先のゴーストは直に起こせません」と書く
  - 読み取りだけの起動は、今と同じく写さずに続ける
  - 上の 4 つの場面の試験と、相対パス・`\\?\` 付き・ジャンクション経由で指した試験が通り、入れ先の木が前後で変わらない
  - _Boundary: InstallGuard（起動の解決との結合）_
  - _Dispatch: standard — 口の型を変え、断りを告知と飛ばしに分ける_
  - _Requirements: 3.1, 3.2, 3.4, 7.1, 7.3_

- [x] 3.4 切替と既定への戻しに守りを当てる
  - 守るときの切替は、今のゴーストへ何も送る前に写す。写せなければ断りの答えを返し、予約を立てない。守らないときの順は変えない
  - 切替の答えに 1 つ足し、全部の腕で分けている上書きの入れ方も同じタスクで直す
  - 既定への戻しで断られたら、今の「起こせなかった」致命の道へ進む。読み取りだけなら写さない。使わなくなった写しの口は消す
  - 切替の写しのファイルの冒頭の説明に、守るときは受け付ける前に同期で写すことを足す
  - 切替の断りの試験は新しいファイル `ghost_switch_guard_tests.rs` に置く（`ghost_switch_tests.rs` は 928 行）
  - 設計の Integration Tests の `accept_switch` と `switch_to_default` の試験が通る。写せないとき、今のゴーストの kanade に何も届いていない
  - _Boundary: InstallGuard（切替との結合）_
  - _Depends: 3.3_
  - _Dispatch: standard — 写しと切替の順を守るときだけ変える_
  - _Requirements: 3.1, 3.2, 3.4, 7.1, 7.3_

- [x] 3.5 呼び出しと引数の 2 体目に守りを当てる
  - 2 体目以降を起こす直前に、起こすフォルダが入れ先の中なら断り、今の「起こせなかった」の答えを返す。写しと呼び出しのファイルは変えない
  - 読み取りだけの起動と zip 版は、今と同じに起こす
  - 断ったとき、呼んだゴーストが続き、入れ先の木が前後で変わらない試験が通る
  - _Boundary: InstallGuard（呼び出しとの結合）_
  - _Depends: 3.2_
  - _Dispatch: mechanical — 起こす直前に断りを 1 つ足し、今の失敗の答えを返す_
  - _Requirements: 3.1, 3.4, 7.1, 7.3_

- [x] 4. 残りの使う側（どれも触るファイルが重ならない）
- [x] 4.1 (P) MSIX 版では `initial_install.nar` を見ない
  - 起動の持ち物を作る所で、MSIX 版なら見るフォルダを渡さない。ファイルが在れば info を 1 件残す。`--install` は今のまま働く
  - 読み取りだけの起動でも見ない
  - MSIX 版で入れも消しもせず、zip 版で今と同じに入れて消す試験が通る
  - 3.3 と同じファイルを触るので、3.3 の後に行う
  - _Boundary: StartupInstallGate_
  - _Depends: 2.1, 3.3_
  - _Dispatch: mechanical — 見ない決まりが既に在り、渡す値を選ぶだけ_
  - _Requirements: 3.3, 7.1, 7.3_

- [x] 4.2 (P) 入れる先が入れ先の中になるときに断る
  - 行き先に答える部品に守りの値を持たせ、ゴースト・バルーン・シェルの 3 つの答えの出口で見る。断るときは在りえない根を返し、今の「書けない」失敗の道へ進ませる
  - 写しの失敗と、先頭の根が消えた場合の両方で、入れ先の木が前後で変わらない試験が通る。守らないときの今の試験も通る
  - 上書きの入れ方のファイルは 3.4 が直すので、ここでは触らない
  - _Boundary: InstallGuard（入れる行き先）_
  - _Depends: 3.2_
  - _Dispatch: mechanical — 出口の見方と返す値を設計が与える_
  - _Requirements: 3.1, 7.1, 7.3_

- [x] 4.3 (P) 更新の対象が入れ先の中になるときに断る
  - 更新の対象に印を 1 つ足し、直に組んでいる所と試験を全部同じタスクで直す
  - 断りの試験は `worker_alias_tests.rs` に足す。`worker_tests.rs` は 974 行なので、印を埋めるだけにする
  - 断りはエイリアスと同じ道で `readonly` の失敗にし、記録の理由を入れ先の物にする。エイリアスのときの記録は変えない
  - 通信も書き込みもしないこと、2 つの理由が記録で区別できること、入れ先の木が変わらないことの試験が通る
  - _Boundary: InstallGuard（更新の対象）_
  - _Depends: 3.2_
  - _Dispatch: mechanical — エイリアスを断る今の道に印を 1 つ足す_
  - _Requirements: 3.1, 7.1, 7.3_

- [x] 4.4 (P) MSIX 版では Windows App Runtime の確認を省く
  - 確認のしかたと答えに「省く」を 1 つずつ足し、省いた記録を info で 1 件残して先へ進む。`areka-reactor` には identity を知らせない
  - 本体の読み解きは、「無いふり」の指定 → MSIX 版なら省く → 今の確認、の順にする
  - 起動に失敗したときは今の簡易表示の道へ進み、案内が出ない
  - 設計の Unit Tests の `env::resolve` と Integration Tests の `drive` が通る
  - _Boundary: RuntimeSkip_
  - _Depends: 2.1_
  - _Dispatch: mechanical — 値を 1 つずつ足し、優先の順を設計が与える_
  - _Requirements: 4.1, 4.2, 4.3, 4.4, 7.1, 7.3_

- [x] 4.5 (P) help のページに中継の別名を載せる
  - 初めに、今の「隣」と「分からない」の HTML の全文を控えとして試験に置く
  - 受け口が受け取る中継の値を、隣か別名かを分ける型にし、受け渡しの関数・`main`・試験を同じタスクで直す。`None` を渡す今の呼び手はそのままにする
  - MSIX 版では別名の絶対パスを組んで渡す。入れ先のパスは渡さない
  - ページを開くたびに別名の属性だけを見る。無ければ warn を残し、設定例の下に有効にする方法を足す
  - 別名の有る・無しでページが変わり、無しから有りにすると次の表示で案内が消える試験と、隣・分からないの HTML が控えと一致する試験が通る。`areka-mcp`・`areka-mcp-bridge`・`areka`・`real-run-kit` が組み立てられる
  - `main.rs` を触るので、3.1 と 3.2 の後に行う。4 の中で `main.rs` を触るのはこのタスクだけ
  - _Boundary: BridgeCommand, SessionPackage（別名のパス）_
  - _Depends: 2.1, 3.1, 3.2_
  - _Dispatch: standard — 受け口の型と、開くたびの確かめを 2 つのクレートに通す_
  - _Requirements: 5.1, 5.2, 5.3, 7.1, 7.3_

- [x] 4.6 バルーンの層への書き込みが入れ先に届かないことを試験で固定する
  - MSIX 版は、写していない同梱のバルーンを入れ先のまま使う。バルーンの層の記憶の置き場は、そのフォルダの中になる。
  - 本番のコードでこの層へ書くのは AI の `set_property` だけで、名前での書きは、ファイルに残る鍵を鍵の表が全部断る。残りの鍵はメモリーに住む。だから入れ先に触れず、守りは足さない。
  - 完了の形: 置き場が書けなくても、名前での書きがファイルに触れず、areka が終わらないことを試験で確かめる。鍵の表に、名前で書けてファイルに残る行が足されると赤になる。
  - _Requirements: 3.1_
  - _Boundary: `areka/src/mcp/set_property_tests.rs`_
  - _Dispatch: standard — 書く道を最後まで辿って、届かないことを試験にする_

- [x] 5. (P) 説明書と steering を直す
  - 書く所は、設計の UserGuide の表のとおり `dist/README.txt` と `book/src/` の 5 つの章に分ける。`dist/README.txt` に足すのは「記憶の置き場」と「原因を調べるとき」だけ
  - `doc/msix-packaging.md` 4 章の警告・置き場の表・「外す」を、`LocalState` を使い `%LOCALAPPDATA%\areka` に触らない動きに合わせる
  - 設計の UserGuide の表の行を全部足す: MSIX 版の置き場・ログ・控え、zip 版と引き継がないこと、アンインストールで消えることと残し方、置き場の変え方と入れ先の中は指せないこと、`initial_install.nar`、更新しても Claude Desktop の設定を書き直さなくてよいこと
  - 1.3 の結果で文が変わる所（中継の控え・`--install` の相対パス）は、測った結果に合わせる。「リセット」はまだ書かない
  - `structure.md` の「User Data Crate」の依存と口、「Session Crate」の判定と守りを、できたコードに合わせる
  - 説明の各行が要件 8.1〜8.5 のどれに当たるかを示せて、zip 版と winget 版の今の説明の意味が変わっていない
  - _Boundary: UserGuide, steering_
  - _Depends: 1.3, 2.3, 3.2, 4.5_
  - _Dispatch: mechanical — 書く内容を設計の表が与える_
  - _Requirements: 8.1, 8.2, 8.3, 8.4, 8.5, 8.6_

- [x] 6. 通しの確かめ
- [x] 6.1 スタートメニューの項目の条件を合わせ、zip 版が変わらないことを実機の試験で見る
  - 「スタートメニューに登録」の項目が着地しているかを見る。着地していれば、MSIX 版で項目を出さない条件と、MSIX 版・zip 版の 2 通りの試験を足す。していなければコードは足さず、`design.md` の申し送りが今のコードの口の名前と合っていることを確かめる
  - zip の形で、今の実機の試験のうち `smoke_boot_loop_exit`・`startup_install_real_run`・`reactor_real_run` を、期待する値を変えずに走らせる。排他テストの机を取ってから行う
  - 前の 2 本は `cargo test -p areka --test <名前> -- --ignored gui_ --test-threads=1`、`reactor_real_run` は環境変数 `AREKA_REACTOR_REAL_RUN=1` を置いて `cargo test -p areka --test reactor_real_run -- present_ absent_cycle --test-threads=1 --nocapture` で走らせる。どちらの指定も、忘れると中身が走らないまま緑になる
  - 3 本とも通り、走った本数（0 でないこと）と結果と、スタートメニューの項目をどちらの場合として扱ったかを、`verification/real-machine.md` の頭に書いてある
  - _Boundary: SessionPackage, 右クリックメニューの枠（在るときだけ）_
  - _Depends: 3.4, 3.5, 4.1, 4.2, 4.3, 4.4, 4.5_
  - _Dispatch: mechanical — 条件 1 つと、今ある試験の走らせ直し_
  - _Requirements: 6.1, 6.2, 7.1, 7.2_

- [x] 6.2 【開発者の PC】実装した MSIX 版を実機で確かめる
  - `tools/package.ps1 -Arch x64 -Msix` で包み、`tools/msix-local.ps1` の `sign` と `install` で入れる。手順は `doc/msix-packaging.md` 2〜4 章。包みと署名はエージェントが行う
  - M17 は、版を 1 つ上げた物を一時に作り、上から入れて測る。同じ版の入れ直しは、先に外すので記憶が消える。上げた版はコミットしない
  - 終わったら `remove` で外し、`clean-cert` と、それが印字する `certutil`（管理者の窓・開発者）で証明書を片付ける
  - 要件 7.4 の 9 項目と、設計の表の「後」の行（M10・M11・M12・M14・M16・M17・M18）を測る。`%LOCALAPPDATA%\areka` の有る・無しは、フォルダを一時に改名して作り、終わったら戻す
  - 別名の `areka` に起動オプションを付けて起こし、`--help`・`--install`・`--option readonly` が zip 版と同じに働くことを見る
  - スタートメニューに areka が 1 つだけ出ることと、中継の項目が出ないことを見る
  - **止まる条件**: M17（版を上げた後の記憶と別名）が違うか、M11 で補助の exe を写して起こす形が要ると分かったら、6.3 へ進まず開発者に報告する。測れなかった項目は「測れなかった」と理由を書き、開発者に報告する
  - 6.1 が作った `verification/real-machine.md` に、日付・Windows の版・入れ方・9 項目と M の行の結果が 1 つずつ書いてある
  - _Boundary: 実機の測り_
  - _Depends: 5, 6.1_
  - _Dispatch: mechanical — 項目と記録の形を要件と設計が与え、操作は開発者が行う_
  - _Requirements: 2.2, 2.6, 4.2, 5.4, 6.1, 7.4_

- [x] 6.3 実機の結果を、文と設計に反映する
  - 「リセット」でも消えると分かっていれば、説明書に足す。別名の画面の名前が違えば、help の文と試験を直す
  - 写しに 1 秒を超えていたら、背景に出す直しを開発者に報告する。ここでは作らない
  - 仮の答えと違った行は、`design.md` の表と、関わる節を直す。コードの直しが要る行は、直した設計を開発者が認めてから、この下にタスクを足して行う
  - `verification/real-machine.md` の全部の行について、直した所か「直しなし」が書いてあり、文を変えたクレートの試験が通る
  - _Boundary: UserGuide, BridgeCommand（文だけ）, 設計の文書_
  - _Dispatch: mechanical — 測った結果に文を合わせる_
  - _Requirements: 5.3, 7.6, 8.2_

## Implementation Notes
- 1.1: 指示書を足すと、`crates/log-capture-kit/tests/workspace_scan/mod.rs` の `GENERATED_BINDINGS_COUNT` も 1 つ増やす（34 にした）。
- 1.1: `Found` の道は偽の関数で試験した。本物のパッケージの中の答えは 1.3 で測る。
- 1.2: 本物の `%TEMP%` を使うコードを足すと、`crates/log-capture-kit/tests/temp_path_guard_test.rs` の表と件数 2 つも直す（`package_facts` の 1 件で 4 にした）。
- 1.2: ジャンクションを作る試験の補助は `crates/areka-user-data/src/test_support.rs` に在る。
- 1.3: 「進む」と決めた。測りの結果は `verification/measure.md`。M12 の画面の名前（アプリ実行エイリアス）も分かった。6.2 で入れ直した後は、中継の別名がオンかを先に見る（1.3 で切ったまま外した）。
- 2.2: `areka-session` の `app_profile_dir_for` は、使えない置き場の `None` を `.\profile\areka` に直す。3.1 の `check_user_root` は、`default_app_profile_dir()` を使うどの処理よりも前に置く。
- 2.2: `cargo test -p areka` は、机が混んでいると 20 分かかる。欄を足すだけの変更なら、触ったファイルの試験に絞る。
- 2.3: 中継の置き直し（`tools/mcp-bridge-install.ps1`）は終了コード 0。新しい exe は、次に中継が起こされたときから使われる。
- 3.1: `readonly::engage` の呼び手は、本文を数える別の試験が 1 か所と固定している。試験に同じ綴りを書くときは `concat!` で割る。`main.rs` の `//!` の起動の順に、判定と置き場の確かめの 1 行を 3.2 で足す。
- 3.1: 実機の記録は、標準出力の写し（文字が化ける）でなく、`profile\logs\` のファイルで数える。
- 3.2: `copy_or_refuse` は読み取りだけでも写す。3.3・3.4 の呼び手は、先に読み取りだけかを見て分ける。World ができる前（起動の解決）は `install_side()`、後は `side_of` を読む。
- 3.2: `user_data_copy_failed` の文から「using the original folder」を外した（断ったときに事実と合わないため）。写しの動きは変えていない。
- 3.3: `resolve_boot` が本番の `install_side()` を渡す 1 行には決定論の試験が無い。6.2 で、入れ先のゴーストを直に指した起動が告知して止まることも 1 回見る。
- 3.3: `writable_copy` の呼び手は `ghost_switch_boot.rs` の 1 か所だけになった。3.4 で消す。
- 3.4: 交代モードで寝ているゴーストへ替える道（`handover::to_sleeping`）は `accept_switch` を通らず、3.5 の `boot_extra_seat_with` が受け持つ。断りは、名簿へ足す所と窓の準備より前に置き、`CallPurpose::GhostSwap` の断りも試験に入れる。
- 3.4: 切替を断ったことは、ほかの断りと同じく記録だけに残り、画面には出ない（設計どおり）。
- 4.1: `StartupInstall::new` が本番の `is_msix()` を渡す 1 行には決定論の試験が無い。6.2 の実機のログで、`initial_install.nar` を入れ先に置いた包みを使うときは `initial_install_ignored` を、置かないときは無いことを見る。
- 4.2: 空の根を渡すだけでは、シェルと追加ファイルの断りが `invalid type` になる（`areka-nar` が先に宛先のゴーストを探すため）。`CatalogDestinations::install` が断った根を覚え、`fileio` の失敗に替えて返す。
- 4.3: 断りのイベント名はエイリアスと同じ `update_target_refused_alias` で、`reason` の `alias` と `install_folder` で見分ける。`worker_tests.rs` は 980 行なので、次に試験を足すときは別のファイルにする。
- 4.4: 確認を省くと、確認と一緒に行う依存の追加（`AddPackageDependency`）も無くなる。MSIX 版の WinUI はマニフェストの依存だけで結ばれるので、6.2 の M10 で、WinUI が出ることと、ログの `reactor_runtime_check` が `outcome="skipped"` であることの両方を見る（画面だけでは見分けられない）。
- 4.5: help の HTML の全文の控え（`help_snapshot_tests.rs`）には「areka 独自のツール」の一覧も入る。ツールを足す spec は控えも直す。
- 4.5: `areka-mcp` の dev 依存に `temp-path-kit` を足した。5 で、`structure.md` の `temp-path-kit` の使い手の列に `areka-mcp` を足す。
- 5: README と `usage-folders.md` は、`LocalState` の開き方を「`%LOCALAPPDATA%\Packages` の中の、名前に `areka` を含むフォルダ」と案内する。手元用の名前（`areka.LocalDev`）からの見込みなので、`msix-store-release` でストアの正式な名前を確かめ、違えば 2 つとも直す。
- 5: アンインストールで消えることと、更新の後も Claude Desktop の設定を書き直さなくてよいことは、文にしたがまだ測っていない。6.2 で確かめ、違えば 6.3 で直す。
- 4.6: 範囲外の食い違い。`book/src/claude-desktop.md` の「AI は `set_property` で値を書くこともできます。…記憶に残ります」と、`usage-folders.md` の「シェルとバルーンの記憶のフォルダは…AI が…書いたときに作られます」は、今のコードと合わない。`shell`・`balloon` の層への名前での書きは、ファイルに残らない。この spec の前からの文。
- 6.2: 仮の答えと違った行は無い。結果は `verification/real-machine.md`。`StartupInstall::new` が `is_msix()` を渡す 1 行は、実機で確かめていない（入れ先に `initial_install.nar` を置いた包みを作っていない）。渡していることは `main_package_order_tests.rs` が本文で固定する。
- 6.2: 「リセット」の直後の約 1 秒は、`Get-AppxPackage` がパッケージを返さない。実機の台本は、戻るのを待ってから次へ進む。
- 全体の検証: help のページの中継のコマンドへ `is_msix()` を渡す `main.rs` の行も、本文の試験で固定した。MSIX 版で help のページを開いて見ることはしていない。`msix-single-application` が別名と設定例を変えるので、その実機の確かめで一緒に見る。
- 全体の検証: MSIX 版の実機で見ていない物は、ゴーストの切替・呼び出し・更新、告知の窓、Claude Desktop から動いている areka へつなぐこと、パッケージ版でない Claude Desktop、`pasta-in-windows` の写しの時間。切替・呼び出し・更新の守りは決定論の試験で確かめてある。
- 完了の棚卸で申し送る: `msix-store-release` へ「名前に `areka` を含むフォルダ」の案内をストアの正式な名前で確かめること。`msix-single-application` へ `BridgeCommand`・別名の案内の文・説明書が変わること。`double-boot-guard` へパスを揃える手順が `within.rs` の非公開の `resolved` に在ること。
- 完了時にその場で解決: 4.6 の食い違い（`claude-desktop.md` と `usage-folders.md` の 2 文）を、コードに合わせて直した。`shell` と `balloon` は同じ鍵の表を通るので、扱いは同じ。
- 完了時にその場で解決: `GENERATED_BINDINGS_COUNT` を 35 に直した。`flele-spatial-effects` もこの spec も 33 から 34 に直していたので、取り込みではぶつからず、試験だけが赤になった。
- 完了の棚卸: その場で解決 3 件・申し送り 3 件（`msix-store-release`・`msix-single-application`・`double-boot-guard`）・起票 0 件。`start-menu-entry` への申し送りは済んでいた。
- 完了時にその場で解決: help の全文の控え（`help_snapshot_tests.rs`）を、`script-impact-tiers` が変えた `check_script` の説明文に合わせた。全体テストの 1 回目で 2 本が赤になって分かった。

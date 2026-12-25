# Requirements Document

## Project Description (Input)
**誰が困っているか**: areka を Microsoft Store から MSIX 版で入れて使う利用者と、MSIX 版だけで使える機能（通知の受け取りなど）を作る開発者。

**今の状況**: areka は zip で動く前提で書かれていて、MSIX に包まれて動いているか（package identity があるか）を調べる手段が無い。包まれて動くと、次の所でつまずく。
- 入れ先のフォルダが読み取り専用なので、`initial_install.nar` を入れた後に消せず、起動のたびに入れ直す。
- 記憶の置き場が `%LOCALAPPDATA%\areka` になる。包まれたアプリが AppData に作る物は専用の場所へ回されることがあり、zip 版や winget 版を使ったことがある人とない人で、置き場が変わるおそれがある。
- 入れ先のフォルダの名前に版が入るので、Claude Desktop の設定に書いた中継のパスが、更新のたびに使えなくなる。

**何を変えるか**: package identity の有無を 1 か所で判定し、有るときだけ、記憶の置き場・入れ先への書き込み・Windows App Runtime の確認・中継のパス・メニューの項目を、MSIX の決まりに合わせる。無いとき（zip 版・winget 版）の動きは変えない。同じ exe で両方を動かす。

## Introduction
この spec は、MSIX 版とストア公開の 4 本のうち、アプリ側の土台を作る。基にした資料は `brief.md` で、そこの「決めたこと」はここで決め直さない。資料で決まらなかった点は要件の議論で決め、末尾の「議論で決めたこと」に残した。

この文書で使う語:

- **package identity**: Windows が、パッケージとして入れたアプリのプロセスに与える身元。
- **MSIX 版の起動**: `areka.exe` か中継が、自分の入っているパッケージの package identity を持って動いている状態。
- **zip 版の起動**: MSIX 版の起動でない状態のすべて。zip を展開した形と winget の Portable 版を含む。
- **入れ先**: `areka.exe` の本当の場所があるフォルダ。
- **利用者ごとの置き場**: 入れ先の外に置く、書けるフォルダ。areka の記憶・入れたゴーストとバルーン・同梱のゴーストの写しが入る。今は `%LOCALAPPDATA%\areka`。
- **パッケージ専用のフォルダ**: Windows がパッケージごと・利用者ごとに用意する、アプリのデータのフォルダ（`ApplicationData` の LocalFolder）。
- **記憶の置き場**: areka 全体の記憶を置くフォルダ（`profile\areka\`）。ログのフォルダ `logs` もこの下にある。
- **中継**: Claude Desktop と areka をつなぐ `areka-mcp-bridge.exe`。
- **別名**: パッケージが宣言する、版が変わっても同じ場所と名前で呼べる起動用の名前（App Execution Alias）。`areka.exe` と `areka-mcp-bridge.exe` の 2 つを前提にする。

## Boundary Context
- **In scope**:
  - package identity の判定と記録。
  - MSIX 版の起動での、利用者ごとの置き場と記憶の置き場の決め方。
  - MSIX 版の起動で入れ先へ書かないこと。
  - MSIX 版の起動での Windows App Runtime の確認の省略。
  - help のページに載せる中継のパス。
  - 「スタートメニューに登録」を出さない条件。
  - `dist/README.txt` のうち、置き場・ログ・`initial_install.nar`・中継の行。
  - 判定の結果を差し替えられる決定論テストと、実機の確かめ。
- **Out of scope**:
  - マニフェスト（別名の宣言を含む）・包み・署名・手元で入れるスクリプト（`msix-package-build`）。
  - 通知の受け取り（`msix-notification-listener`）。
  - CI・ストアの申請・`README.md`・インストール方法の説明（`msix-store-release`）。
  - zip 版から MSIX 版への記憶の引っ越し。
  - パッケージの起動の引数（プロトコル・ファイルの関連付け）。
  - Claude Desktop の設定ファイルへの書き込み（今と同じく、利用者が help のページの設定例を写す）。
- **Adjacent expectations**:
  - `msix-package-build` は、別名 `areka.exe` と `areka-mcp-bridge.exe` と、Windows App Runtime への依存をマニフェストで宣言する。パッケージの中身は zip と同じ exe と同じ並びにする。
  - `msix-notification-listener` は、この spec の判定を使って拾い方を選ぶ。
  - `start-menu-entry` はまだ着地していない。先に着地していれば、この spec が条件を足す。後なら `start-menu-entry` が要件 6 を満たす。
  - `double-boot-guard` は記憶の置き場ごとに二重起動を見張る。MSIX 版と zip 版は置き場が違うので、同時に起動できる。
  - `log-file-retention` のログは、この spec が決めた記憶の置き場に従う。
  - 読み取りだけの起動（`--option readonly`）は、MSIX 版でも今の決まりのまま、置き場を作らず、ゴーストを写さず、何も入れず、書けるかの確かめで止まらない。要件 2.5・3.2・3.4 は、読み取りだけの起動には当てない。環境変数が入れ先の中を指すときも止まらず、入れ先には何も書かない。

## 実装を始める条件
- 実装はタグ `v0.4.1` の後に始める。要件と設計は先に進めてよい。
- 要件 7 の実機の確かめは Windows の PC で行う。自己署名の証明書を入れるなど、管理者権限の要る操作は開発者が行う。`msix-package-build` のスクリプトが無い間は、包まずに登録する形（`Add-AppxPackage -Register`）でもよい。

## Requirements

### Requirement 1: package identity の判定
**Objective:** As a 開発者, I want package identity の有無を 1 か所で判定してログで確かめたい, so that MSIX 版と zip 版の違いを同じ基準で切り替えられる

#### Acceptance Criteria
1. When areka が起動する, the areka shall MSIX 版の起動か zip 版の起動かを判定し、その結果を起動から終了まで変えない。
2. When areka が判定を終える, the areka shall 結果と、package identity があればパッケージの名前を、ログに 1 件だけ残す。
3. If areka が package identity の有無を OS から読めない, then the areka shall 理由を warn で 1 件残し、zip 版の起動として続ける。
4. If areka のプロセスが別のアプリのパッケージの package identity を持っている, then the areka shall zip 版の起動として扱う。
5. When 中継が起動する, the 中継 shall areka と同じ基準で判定する。

### Requirement 2: MSIX 版の置き場
**Objective:** As a MSIX 版の利用者, I want areka の記憶と入れたゴーストがいつも同じ専用の場所に入ってほしい, so that zip 版を使ったことがあるかどうかで動きが変わらない

#### Acceptance Criteria
1. While MSIX 版の起動で、環境変数 `AREKA_USER_ROOT` に使える値（絶対パス）が無い, the areka shall パッケージ専用のフォルダの下を利用者ごとの置き場にし、`AREKA_PROFILE_DIR` にも使える値が無ければ、記憶の置き場をその中に置く。
2. While 2.1 の条件に当たる, the areka shall `%LOCALAPPDATA%\areka` が有っても無くても、同じ場所を利用者ごとの置き場にする。
3. While 2.1 の条件に当たる, the areka shall `%LOCALAPPDATA%\areka` にある zip 版の記憶とゴーストを、読まず、写さず、書き換えない。中継も、入れ先にある物が動いているときは、package identity の有無によらず同じ場所に控えを書かない。
4. Where 環境変数 `AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` が使える値で設定されている, the areka shall MSIX 版の起動でも、zip 版と同じ優先順でその値を使う。空か相対パスの値は、設定が無いものとして扱う。MSIX 版の起動で入れ先か、その下を指す値は使わず、2.5 のとおり起動を止める。
5. If MSIX 版の起動で、パッケージ専用のフォルダの場所を取れないか、決めた利用者ごとの置き場（`AREKA_USER_ROOT` で決めた物を含む）を作れないか、`AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` が入れ先か、その下を指している, then the areka shall 理由を error で残し、`%LOCALAPPDATA%\areka` へも入れ先へも切り替えず、記憶を書けないときの今の告知を出して終了コード 1 で終わる。環境変数が入れ先か、その下を指すときは、フォルダもファイルも作る前に止め、告知の理由にその環境変数の名前を書く。
6. When パッケージが新しい版へ更新された後に areka が起動する, the areka shall 更新の前の記憶とゴーストを続きから使う。
7. While MSIX 版の起動である, the 中継 shall areka と同じ記憶の置き場の下に控えを置く。中継の環境変数 `AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` が入れ先か、その下を指すときは、控えを読み書きせず、組み込みの一覧で答えて動き、理由をログに残す。
8. When 置き場が決まる, the areka shall 置き場の場所と、MSIX 版であるためにそこを選んだことを、ログに残す。
9. If MSIX 版の入れ先にある中継が package identity を持たずに起動した, then the 中継 shall 控えを読み書きせず、組み込みの一覧で答えて動き、控えを使わない理由をログに残す。

### Requirement 3: 読み取り専用の入れ先
**Objective:** As a MSIX 版の利用者, I want 入れ先が読み取り専用でも、zip 版と同じようにゴーストを使いたい, so that 起動のたびの失敗に遭わない

#### Acceptance Criteria
1. While MSIX 版の起動である, the areka shall 入れ先のファイルとフォルダを、作らず、書き換えず、消さない。利用者が環境変数 `AREKA_ROOT` で入れ先を直に指した場合は対象外とする。
2. When MSIX 版の起動で同梱のゴーストを初めて使う, the areka shall そのゴーストを利用者ごとの置き場へ写し、写しで動かす。
3. While MSIX 版の起動である, the areka shall 入れ先の `initial_install.nar` を入れず、消さない。
4. If MSIX 版の起動で同梱のゴーストを利用者ごとの置き場へ写せない, then the areka shall 入れ先のゴーストを起こさず、起動のときは記憶を書けないときの今の告知を出して終了コード 1 で終わり、ゴーストの切替のときは切替の失敗として扱って今のゴーストを続ける。

### Requirement 4: Windows App Runtime の確認
**Objective:** As a MSIX 版の利用者, I want Windows App Runtime を自分で入れずに WinUI のメニューと設定の窓を使いたい, so that 入れた直後からふつうに使える

#### Acceptance Criteria
1. While MSIX 版の起動である, the areka shall 自前の Windows App Runtime の有無の確認をせずに WinUI の部品を起動し、確認を省いたことをログに残す。
2. While MSIX 版の起動で、4.4 の指定が有効でない, the areka shall Windows App Runtime を入れるように勧める案内を出さない。
3. If MSIX 版の起動で WinUI の部品を起動できない, then the areka shall 理由をログに残し、zip 版で起動に失敗したときと同じ簡易表示のメニューを使う。
4. While 試験用の「Windows App Runtime が無いふり」の指定が有効である, the areka shall MSIX 版の起動でも、無いときの動きをする。

### Requirement 5: 更新で切れない中継とコマンド
**Objective:** As a Claude Desktop から areka を使う MSIX 版の利用者, I want 一度書いた設定が areka の更新の後も使えてほしい, so that 更新のたびに設定を書き直さなくてよい

#### Acceptance Criteria
1. While MSIX 版の起動である, when 利用者が help のページを開く, the areka shall Claude Desktop の設定例の `command` に、中継の別名の絶対パスを載せる。
2. The areka shall MSIX 版の起動で利用者に見せる中継のパスに、版の番号の入る入れ先のパスを使わない。
3. If MSIX 版の起動で help のページを開いたときに中継の別名が見つからない, then the areka shall warn をログに残し、設定例には別名のパスを載せ、Windows の設定で中継の別名を有効にするように help のページに書く。
4. When 利用者がターミナルで別名の `areka` に起動オプションを付けて起動する, the areka shall MSIX 版の起動として立ち、zip 版と同じ起動オプションを受ける。

### Requirement 6: スタートメニューの項目
**Objective:** As a MSIX 版の利用者, I want スタートメニューに areka が 1 つだけ出てほしい, so that 同じ物が 2 つ並んで迷わない

#### Acceptance Criteria
1. Where 右クリックメニューに「スタートメニューに登録」の項目がある, while MSIX 版の起動である, the areka shall その項目を出さない。
2. Where 右クリックメニューに「スタートメニューに登録」の項目がある, while zip 版の起動である, the areka shall その項目を `start-menu-entry` の決まりのとおりに出す。

### Requirement 7: zip 版の動きの維持と確かめ
**Objective:** As a zip 版と winget 版の利用者, I want MSIX 版の追加で今の動きが変わらないでほしい, so that 今の記憶と設定をそのまま使える

#### Acceptance Criteria
1. While zip 版の起動である, the areka shall 置き場・`initial_install.nar`・Windows App Runtime の確認・help のページの中継のパス・メニューを、この spec の前と同じに動かす。
2. The areka shall 同じ exe で MSIX 版の起動と zip 版の起動の両方を動かす。
3. The 決定論テスト shall 本物のパッケージを使わずに判定の結果を差し替え、要件 1〜6 の MSIX 版と zip 版の違いを確かめる。
4. When 実機で MSIX 版を確かめる, the 開発者 shall 次の項目の結果を `.kiro/specs/msix-app-identity/` に記録する。
   - 別名から起こした areka と中継が、package identity を持つこと。
   - `%LOCALAPPDATA%\areka` が有る PC と無い PC で、同じ置き場になること。
   - WinUI のメニューが出て、Windows App Runtime の案内が 1 つも出ないこと。
   - Claude Desktop が、別名のパスで中継を起こせること。
   - SHIORI の補助プロセスが起き、ゴーストが話すこと。
   - ログに出た置き場が、エクスプローラーでも同じ場所に見えること。
   - 版を上げた後も、記憶と Claude Desktop の設定がそのまま使えること。
   - アンインストールで、パッケージ専用のフォルダが消えること。Windows の「設定」のアプリの「リセット」でも消えるか。
   - panic の知らせのファイルが、エクスプローラーで開いた一時フォルダ（`%TEMP%`）に見えること。
5. When 実装を始める, the 開発者 shall 中継の package identity・専用のフォルダの場所・別名のパスを、ほかの実装より先に実機で測る。
6. If 実機の結果が要件の前提と違う, then the 開発者 shall 設計を直してから、その結果に関わる実装を進める。

### Requirement 8: 利用者向けの説明
**Objective:** As a MSIX 版の利用者, I want 記憶とゴーストの場所と、消える条件を知りたい, so that アンインストールで大事な物を失わない

#### Acceptance Criteria
1. The `dist/README.txt` shall MSIX 版の記憶・ゴーストの写し・中継の控え・ログの場所を、zip 版・winget 版と分けて書く。
2. The `dist/README.txt` shall MSIX 版をアンインストールすると記憶と入れたゴースト・バルーンが消えることと、残したい物を先に写す方法を書く。要件 7.4 の確かめで「リセット」でも消えると分かったら、それも書く。
3. The `dist/README.txt` shall MSIX 版と zip 版が記憶を共有せず、引き継がないことを書く。
4. The `dist/README.txt` shall `initial_install.nar` が zip 版と winget 版だけで働くことを書く。
5. The `dist/README.txt` shall MSIX 版では更新しても Claude Desktop の設定を書き直さなくてよいことを書く。
6. Where 着地するときに説明が `dist/README.txt` からマニュアルへ移っている, the 説明 shall マニュアルの同じ内容の章に書かれる。

## 議論で決めたこと
2026-12-23 に開発者が、9 件とも推奨案で承認した。

| 番号 | 決めたこと | 採らなかった案 | 要件 |
|---|---|---|---|
| 1 | MSIX 版では `initial_install.nar` を見ない。利用者は入れ先に置けず、パッケージの中身にも入れない | 1 つの内容につき 1 回だけ入れて印を持つ（brief の書き方） | 3.3・8.4 |
| 2 | 置き場を使えないときは、告知して終了コード 1 で終わる。`AREKA_USER_ROOT` の場所を作れないときも同じ | `%LOCALAPPDATA%\areka` で続ける | 2.5 |
| 3 | MSIX 版でも `AREKA_USER_ROOT`・`AREKA_PROFILE_DIR` を効かせる | 無視する | 2.4 |
| 4 | package identity が別のアプリの物なら、zip 版として扱う | 区別しない | 1.4 |
| 5 | 中継の別名が無いときは、別名のパスと有効にする方法を help のページに載せる | 入れ先の本当のパスを載せる | 5.3 |
| 6 | 入れ先にある中継が package identity を持たないときは、控えなしで動かす | フォルダの名前から専用の置き場を割り出す | 2.3・2.9 |
| 7 | 同梱のゴーストを写せないときは、入れ先のゴーストを起こさない | 今のまま入れ先のゴーストで続ける | 3.4 |
| 8 | 設計は仮の答えで進め、実機の測りを実装の最初のタスクに置く | 設計の前に測る | 7.5 |
| 9 | winget 版と MSIX 版を両方入れた PC で `areka` がどちらを起こすかは、`PATH` の順に任せる。違いの説明は `msix-store-release` が書く | この spec の説明に書く | 無し |

次の 3 件は、2026-12-23 の設計の議論で、開発者が推奨案で承認した。

| 番号 | 決めたこと | 採らなかった案 | 要件 |
|---|---|---|---|
| 10 | MSIX 版では、入れ先の中を指す `AREKA_USER_ROOT`・`AREKA_PROFILE_DIR` を使わない（3 の例外） | 絶対パスなので使う | 2.4 |
| 11 | そのときは、何も作る前に、告知して終了コード 1 で終わる。読み取りだけの起動は止めない | 設定が無いものとして専用のフォルダで続ける | 2.5 |
| 12 | 中継は、そのとき控えなしで動く | 専用のフォルダに控えを置く | 2.7 |

## 確かめていない Windows の動き
この文書は Linux で書いた。次は brief と以前の調べに基づく前提で、実機では確かめていない。実機の結果で変わりうる。

- 包まれたアプリが AppData に作る物が専用の場所へ回される条件。
- 別名から起こしたプロセスが package identity を持ち、別名が更新の後も同じ場所に残ること。利用者は Windows の設定で別名を切れる。
- Store 版の Claude Desktop が別名のパスで中継を起こせること。
- パッケージ専用のフォルダがアンインストールで消えること。
- 自分のパッケージ専用のフォルダへ書いた物が、さらに別の場所へ回されないこと。

ソースで確かめた事実が 1 つある。上流の `windows-reactor` 0.101.0 は、package identity があると `AddPackageDependency` を呼ばずに起動する（`src/native/app/mod.rs` の `bootstrap_runtime`）。brief はいつも呼ぶと書いているが、無害かを確かめる調べは「WinUI のメニューが出るか」の確かめ（要件 7.4）で足りる。

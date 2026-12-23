# Requirements Document

## Project Description (Input)
**誰が困っているか**: areka を Microsoft Store から MSIX 版で入れて使う利用者と、MSIX 版だけで使える機能（通知の受け取りなど）を作る開発者。

**今の状況**: areka は zip で動く前提で書かれていて、MSIX に包まれて動いているか（package identity があるか）を調べる手段が無い。包まれて動くと、次の所でつまずく。
- 入れ先のフォルダが読み取り専用なので、`initial_install.nar` を入れた後に消せず、起動のたびに入れ直す。
- 記憶の置き場が `%LOCALAPPDATA%\areka` になる。包まれたアプリが AppData に作る物は専用の場所へ回されることがあり、zip 版や winget 版を使ったことがある人とない人で、置き場が変わるおそれがある。
- 入れ先のフォルダの名前に版が入るので、Claude Desktop の設定に書いた中継のパスが、更新のたびに使えなくなる。

**何を変えるか**: package identity の有無を 1 か所で判定し、有るときだけ、記憶の置き場・入れ先への書き込み・Windows App Runtime の確認・中継のパス・メニューの項目を、MSIX の決まりに合わせる。無いとき（zip 版・winget 版）の動きは変えない。同じ exe で両方を動かす。

## Introduction
この spec は、MSIX 版とストア公開の 4 本のうち、アプリ側の土台を作る。基にした資料は `brief.md` で、そこの「決めたこと」はここで決め直さない。資料で決まらなかった点は、仮の答えで要件を書き、末尾の「未決事項」に番号を付けて並べた。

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
  - 読み取りだけの起動（`--option readonly`）は、MSIX 版でも今の決まりのまま、置き場を作らず、ゴーストを写さず、何も入れず、書けるかの確かめで止まらない。要件 2.5・3.2〜3.6 は、読み取りだけの起動には当てない。

## 実装を始める条件
- 実装はタグ `v0.4.0` の後に始める。要件と設計は先に進めてよい。
- 要件 7 の実機の確かめは Windows の PC で行う。自己署名の証明書を入れるなど、管理者権限の要る操作は開発者が行う。`msix-package-build` のスクリプトが無い間は、包まずに登録する形（`Add-AppxPackage -Register`）でもよい。

## Requirements

### Requirement 1: package identity の判定
**Objective:** As a 開発者, I want package identity の有無を 1 か所で判定してログで確かめたい, so that MSIX 版と zip 版の違いを同じ基準で切り替えられる

#### Acceptance Criteria
1. When areka が起動する, the areka shall MSIX 版の起動か zip 版の起動かを判定し、その結果を起動から終了まで変えない。
2. When areka が判定を終える, the areka shall 結果と、package identity があればパッケージの名前を、ログに 1 件だけ残す。
3. If areka が package identity の有無を OS から読めない, then the areka shall 理由を warn で 1 件残し、zip 版の起動として続ける。
4. If areka のプロセスが別のアプリのパッケージの package identity を持っている, then the areka shall zip 版の起動として扱う。（未決事項 1）
5. When 中継が起動する, the 中継 shall areka と同じ基準で判定する。

### Requirement 2: MSIX 版の置き場
**Objective:** As a MSIX 版の利用者, I want areka の記憶と入れたゴーストがいつも同じ専用の場所に入ってほしい, so that zip 版を使ったことがあるかどうかで動きが変わらない

#### Acceptance Criteria
1. While MSIX 版の起動で、環境変数 `AREKA_USER_ROOT` に使える値（絶対パス）が無い, the areka shall パッケージ専用のフォルダの下を利用者ごとの置き場にし、`AREKA_PROFILE_DIR` にも使える値が無ければ、記憶の置き場をその中に置く。
2. While 2.1 の条件に当たる, the areka shall `%LOCALAPPDATA%\areka` が有っても無くても、同じ場所を利用者ごとの置き場にする。
3. While 2.1 の条件に当たる, the areka shall `%LOCALAPPDATA%\areka` にある zip 版の記憶とゴーストを、読まず、写さず、書き換えない。
4. Where 環境変数 `AREKA_USER_ROOT` か `AREKA_PROFILE_DIR` が使える値で設定されている, the areka shall MSIX 版の起動でも、zip 版と同じ優先順でその値を使う。（未決事項 2）
5. If 2.1 の条件に当たり、パッケージ専用のフォルダの場所を取れないか、そこに利用者ごとの置き場を作れない, then the areka shall 理由を error で残し、`%LOCALAPPDATA%\areka` へ切り替えず、記憶を書けないときの今の告知を出して終了コード 1 で終わる。（未決事項 3）
6. When パッケージが新しい版へ更新された後に areka が起動する, the areka shall 更新の前の記憶とゴーストを続きから使う。
7. While MSIX 版の起動である, the 中継 shall areka と同じ記憶の置き場の下に控えを置く。
8. When 置き場が決まる, the areka shall 置き場の場所と、MSIX 版であるためにそこを選んだことを、ログに残す。

### Requirement 3: 読み取り専用の入れ先
**Objective:** As a MSIX 版の利用者, I want 入れ先が読み取り専用でも、zip 版と同じようにゴーストを使いたい, so that 起動のたびの失敗や入れ直しに遭わない

#### Acceptance Criteria
1. While MSIX 版の起動である, the areka shall 入れ先のファイルとフォルダを、作らず、書き換えず、消さない。
2. When MSIX 版の起動で同梱のゴーストを初めて使う, the areka shall そのゴーストを利用者ごとの置き場へ写し、写しで動かす。
3. When MSIX 版の起動で入れ先に `initial_install.nar` があり、同じ内容の物をまだ入れていない, the areka shall それを入れ、入れたことを利用者ごとの置き場に覚え、元のファイルを残す。（未決事項 4）
4. While 入れ先の `initial_install.nar` と同じ内容の物を入れたことを覚えている, the areka shall 起動しても更新しても、それを入れ直さない。
5. If MSIX 版の起動で `initial_install.nar` を入れるのに失敗した, then the areka shall 入れたことを覚えず、次の起動でもう一度入れる。
6. If MSIX 版の起動で入れたことを覚えられない, then the areka shall error をログに残して起動を続ける。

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
3. If MSIX 版の起動で help のページを開いたときに中継の別名が見つからない, then the areka shall warn をログに残し、設定例には別名のパスを載せ、Windows の設定で中継の別名を有効にするように help のページに書く。（未決事項 5）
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
5. If 実機の結果が要件の前提と違う, then the 開発者 shall 設計を直してから、その結果に関わる実装を進める。

### Requirement 8: 利用者向けの説明
**Objective:** As a MSIX 版の利用者, I want 記憶とゴーストの場所と、消える条件を知りたい, so that アンインストールで大事な物を失わない

#### Acceptance Criteria
1. The `dist/README.txt` shall MSIX 版の記憶・ゴーストの写し・中継の控え・ログの場所を、zip 版・winget 版と分けて書く。
2. The `dist/README.txt` shall MSIX 版をアンインストールすると記憶と入れたゴースト・バルーンが消えることと、残したい物を先に写す方法を書く。要件 7.4 の確かめで「リセット」でも消えると分かったら、それも書く。
3. The `dist/README.txt` shall MSIX 版と zip 版が記憶を共有せず、引き継がないことを書く。
4. The `dist/README.txt` shall MSIX 版では `initial_install.nar` を入れた後も元のファイルを消さないことを書く。
5. The `dist/README.txt` shall MSIX 版では更新しても Claude Desktop の設定を書き直さなくてよいことを書く。
6. Where 着地するときに説明が `dist/README.txt` からマニュアルへ移っている, the 説明 shall マニュアルの同じ内容の章に書かれる。

## 未決事項
どれも仮の答えで要件を書いた。要件の議論で決める。

| 番号 | 決めること | 仮の答え | ほかの案 |
|---|---|---|---|
| 1 | package identity が別のアプリの物だったとき（別のパッケージのアプリが zip 版を起こした場合など） | zip 版として扱う。区別しないと、zip 版が別のアプリの専用のフォルダに記憶を書く | 区別せず、有れば MSIX 版として扱う |
| 2 | MSIX 版でも `AREKA_USER_ROOT`・`AREKA_PROFILE_DIR` を効かせるか | 効かせる。利用者が自分で指した場所なので、zip 版との共有も本人の選択と見る | MSIX 版では無視する |
| 3 | パッケージ専用のフォルダを使えないとき | `%LOCALAPPDATA%\areka` へ切り替えず、告知して終わる。切り替えると、置き場が人によって変わる | `%LOCALAPPDATA%\areka` で続ける |
| 4 | MSIX 版での `initial_install.nar` の扱い | brief のとおり、1 つの内容につき 1 回だけ入れて印を持つ | MSIX 版では見ない。入れ先は読み取り専用で利用者は置けず、パッケージの中身にも入れない予定なので、働く場面が無い。こちらなら要件 3.3〜3.6 が 1 行になる |
| 5 | 中継の別名が無い・切られているときの help のページ | 別名のパスを載せ、有効にする方法を書く | 入れ先の本当のパスを載せる（更新で切れる） |
| 6 | winget 版と MSIX 版を両方入れた PC で、`areka` と打ったときにどちらが立つか | areka は順を変えない（`PATH` の順で決まる）。要件には書かず、両者の違いを説明する `msix-store-release` に任せる | この spec の説明に書く |

## 確かめていない Windows の動き
この文書は Linux で書いた。次は brief と以前の調べに基づく前提で、実機では確かめていない。実機の結果で変わりうる。

- 包まれたアプリが AppData に作る物が専用の場所へ回される条件。
- 別名から起こしたプロセスが package identity を持ち、別名が更新の後も同じ場所に残ること。利用者は Windows の設定で別名を切れる。
- Store 版の Claude Desktop が別名のパスで中継を起こせること。
- パッケージ専用のフォルダがアンインストールで消えること。
- 自分のパッケージ専用のフォルダへ書いた物が、さらに別の場所へ回されないこと。

ソースで確かめた事実が 1 つある。上流の `windows-reactor` 0.101.0 は、package identity があると `AddPackageDependency` を呼ばずに起動する（`src/native/app/mod.rs` の `bootstrap_runtime`）。brief はいつも呼ぶと書いているが、無害かを確かめる調べは「WinUI のメニューが出るか」の確かめ（要件 7.4）で足りる。

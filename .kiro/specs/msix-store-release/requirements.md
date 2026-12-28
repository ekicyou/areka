# Requirements Document

## Project Description (Input)
**誰が困っているか**: areka を Microsoft Store から入れたい利用者と、zip 版・winget 版・MSIX 版を 1 回のリリースで出したい開発者。

**今の状況**: MSIX 版は手元で作れるが、ストアへ出す手順も、申請に要る文（掲載情報・プライバシーポリシー・認定の注意書き）も無い。タグを push すると CI が zip 版を GitHub Releases へ出すが、winget の更新は `/release` のスキルが手元で行う。PR で Rust のビルドを確かめるワークフローは無い。

**何を変えるか**: タグの push で、zip 版の公開・MSIX 版の作成とストアへの提出・winget の更新の PR を CI が行う。ストアへの提出は、初回の公開が済むまで止めておく。PR では、zip と MSIX のビルドが通るかだけを確かめる。申請の文と利用者向けの文書をそろえ、開発者の手で行う作業をチェックリストで示す。

## Introduction
この spec は、areka の MSIX 版を Microsoft Store で配るための、リリースの流れと文書を作る。基にした資料は `brief.md`。初回は `/release 0.4.2` で、zip 版と MSIX 版をそろえて出す。

要件の中の **【仮定 Qn】** は、`brief.md` だけでは決まらず、仮に置いた内容を表す。番号は末尾の「未決の議題」と対応する。印の無い要件は `brief.md` と `roadmap.md` の決定に基づく。

この文書で使う語:

- **リリース CI**: タグ `v{版}` の push で動く、GitHub Actions の一連の処理。手で起動した試しの走りも含む。
- **試しの走り**: タグを使わず、手で起動したリリース CI の走り。外へは何も出さない。
- **PR の確かめ**: PR で動き、配布物を作れるかだけを見る処理。
- **zip 版**: GitHub Releases に出す zip。winget の `Areka.Areka.Portable` も同じ zip を入れる。
- **ストア版**: Microsoft Store から入れる MSIX 版。
- **提出用のファイル**: ストアへ提出する `areka-{版}.msixupload`。
- **手元用の物**: 名前が `areka-localdev-` で始まる MSIX。ストアへは提出できない。
- **Identity の値**: ストアが areka を見分ける 3 つの値（パッケージの名前・発行者・発行者の表示名）。発行者の表示名は、このリポジトリの URL にも入っている公開の文字列なので、伏せる対象にしない。
- **提出の変数**: ストアへの提出を行うかどうかを決める、GitHub のリポジトリの変数。
- **初回の提出**: 開発者が Partner Center（ストアの開発者向けの管理画面）で、最初の版を手で提出すること。

## Boundary Context
- **In scope**:
  - リリース CI での提出用のファイルの作成・ストアへの提出・winget の更新の PR。
  - PR の確かめ。
  - `/release` のスキルの手順の直し。
  - ストアの申請の文と画像（掲載情報・プライバシーポリシー・認定の注意書き）。
  - 利用者向けの文書（`README.md`・`dist/README.txt`・`book/src/install.md`）と、開発者向けの文書（`doc/`・`roadmap.md` の配布と公開の決め）。
  - 開発者の手で行う作業のチェックリスト。
- **Out of scope**:
  - MSIX のマニフェストと、パッケージを作るスクリプトの働き。
  - 通知を拾う働き、package identity の判定、記憶の置き場などのアプリの動き。
  - コード署名、winget-pkgs への MSIX 版の登録、ストアの有料の機能。
  - Partner Center・Entra ID・GitHub の設定画面での操作そのもの（開発者が行う）。
  - `/release 0.4.2` の実行。
  - 製品 ID を使うインストールのコマンドの追記（製品 ID が決まった後に行う）。
  - 更新のたびに、ストアの掲載情報を CI から書き換えること。
- **Adjacent expectations**:
  - `package.ps1` は、Identity の値を引数で受け取り、zip と提出用のファイルを 1 回の実行で作る（`doc/msix-packaging.md`）。
  - `msix-notification-listener` が、通知の同意の求め方・ゴーストへ渡す項目・止め方を決める。この spec は、その着地の後に申請の文と違いの表を見直し、後から着地する。
  - crates.io への公開は、今のとおり `crates-io.yml` が行う。この spec は公開の中身を変えない。
  - `Cargo.lock` は変えない。

## Requirements

### Requirement 1: タグの push で、zip 版と提出用のファイルを作る
**Objective:** As a 開発者, I want タグを 1 つ push するだけで zip 版と提出用のファイルがそろうこと, so that 2 つの版の中身が食い違わない

#### Acceptance Criteria
1. When タグ `v{版}` が push される, the リリース CI shall 同じコミットから、x64 と arm64 の zip と、x64 と arm64 を含む提出用のファイルを作る。
2. The リリース CI shall GitHub Releases に、今と同じ 5 つの添付（zip 2 つ・`.sha256` 2 つ・詳しいリリースノート）と今と同じ本文を出す。
3. The リリース CI shall 提出用のファイルの版を、areka の版の後ろに `.0` を足した値にする（例: `0.4.2` は `0.4.2.0`）。
4. If zip か提出用のファイルの作成に失敗する, then the リリース CI shall GitHub Releases にもストアにも winget にも何も出さずに、失敗で終わる。
5. If タグの走りで Identity の値が 1 つでも設定されていない, then the リリース CI shall 何も公開しないうちに失敗で終わり、足りない値の名前（値そのものではない）を記録に出す。【仮定 Q1】
6. If タグの走りで作られた物が手元用の物である, then the リリース CI shall 何も公開しないうちに、失敗で終わる。
7. When 提出用のファイルができる, the リリース CI shall 開発者がそのファイルをダウンロードできるように、その走りの成果物として残す。GitHub Releases には添付しない。【仮定 Q2】
8. When 試しの走りが起動される, the リリース CI shall zip と MSIX を作って確かめ、GitHub Releases・ストア・winget のどれにも何も出さない。
9. While Identity の値が 1 つも設定されていない, when 試しの走りが起動される, the リリース CI shall 手元用の物を作り、提出用のファイルを作っていないことを走りの結果に出す。
10. If 試しの走りで Identity の値が一部だけ設定されている, then the リリース CI shall 足りない値の名前を記録に出して、失敗で終わる。

### Requirement 2: ストアへの提出
**Objective:** As a 開発者, I want 2 回目からのストアへの提出を CI に任せ、要るときは止められること, so that 初回の公開の前に誤って提出せず、その後は手作業を減らせる

#### Acceptance Criteria
1. While 提出の変数が「提出する」になっている, when タグの走りで GitHub Releases への公開が終わる, the リリース CI shall その走りで作った提出用のファイルをストアへ提出する。
2. While 提出の変数が未設定か「提出する」以外の値である, the リリース CI shall ストアへ提出せず、提出を止めていることを走りの結果に出し、ほかの処理を成功で終える。
3. When ストアが提出を受け付ける, the リリース CI shall 認定の結果を待たずに提出の処理を終える。
4. If 提出の変数が「提出する」なのに、提出に要る値（資格情報と製品 ID）が足りない, then the リリース CI shall 提出の処理を失敗で終え、足りない項目の名前を記録に出す。
5. If ストアへの提出に失敗する, then the リリース CI shall 公開済みの GitHub Releases を消さず、失敗した処理と理由が分かる記録を残す。
6. If ストアへの提出に失敗する, then the リリース CI shall winget の更新の PR と crates.io への公開を止めない。
7. When 開発者が失敗した提出のやり直しを頼む, the リリース CI shall GitHub Releases を作り直さずに、同じ版の提出だけをやり直せる。
8. If その版がすでにストアへ提出されているか公開されている, then the リリース CI shall もう一度提出せず、今の状態を走りの結果に出す。

### Requirement 3: winget の更新の PR
**Objective:** As a 開発者, I want winget の更新の PR を CI が出すこと, so that リリースのたびに手元でマニフェストを組まずに済む

#### Acceptance Criteria
1. When タグの走りで GitHub Releases への公開が終わる, the リリース CI shall `microsoft/winget-pkgs` へ、`Areka.Areka.Portable` のその版の PR を 1 本出す。
2. The リリース CI shall PR のマニフェストの版・公開日・zip の URL・SHA256 を、公開された GitHub Releases の内容と一致させる。
3. If その版の PR が、開いた物も閉じた物も含めてすでに在る, then the リリース CI shall 新しい PR を作らず、在る PR の URL を走りの結果に出す。
4. If マニフェストが winget の検査に通らない, then the リリース CI shall PR を出さずに、この処理を失敗で終える。
5. If マニフェストに書いた Windows App Runtime の最低の版が、areka が必要とする版と違う, then the リリース CI shall PR を出さずに、2 つの版を記録に出して、この処理を失敗で終える。
6. The リリース CI shall PR に含めるファイルを、その版のマニフェスト 4 つだけにする。
7. When PR ができる, the リリース CI shall その URL を走りの結果に出し、winget の側の検査と承認を待たずに終える。
8. If winget の処理に失敗する, then the リリース CI shall 公開済みの GitHub Releases を消さず、ストアへの提出と crates.io への公開を止めない。
9. When 開発者が失敗した winget の処理のやり直しを頼む, the リリース CI shall GitHub Releases を作り直さずに、同じ版の winget の処理だけをやり直せる。
10. If winget のフォークへ書き込むトークンが設定されていない, then the リリース CI shall この処理を失敗で終え、足りない項目の名前を記録に出す。

### Requirement 4: PR の確かめ
**Objective:** As a 開発者, I want PR の段階で配布物を作れないことに気付くこと, so that タグを打った後にビルドの失敗で止まらない

#### Acceptance Criteria
1. When `main` への PR が開かれるか、新しいコミットが足される, the PR の確かめ shall x64 と arm64 の zip と MSIX を作れるかを確かめ、結果を PR に出す。【仮定 Q3】
2. If PR の変更が、配布物の中身にも作り方にも関わらない文書だけである, then the PR の確かめ shall ビルドを行わない。【仮定 Q3】
3. The PR の確かめ shall GitHub Releases・ストア・winget・crates.io のどれにも何も出さない。
4. The PR の確かめ shall 秘密の値と Identity の値を使わず、手元用の物を作る。
5. When 同じ PR に新しいコミットが足される, the PR の確かめ shall 前のコミットの終わっていない確かめを取りやめる。
6. If ビルドに失敗する, then the PR の確かめ shall 失敗した処理の名前が分かる記録を残す。
7. The PR の確かめ shall マージの必須の条件にしない。【仮定 Q3】

### Requirement 5: 秘密の値と Identity の値
**Objective:** As a 開発者, I want 秘密の値がリポジトリにも記録にも出ないこと, so that 公開のリポジトリで安全にリリースを続けられる

#### Acceptance Criteria
1. The リリース CI shall ストアの資格情報と winget のフォークへ書き込むトークンを、GitHub の Secrets からだけ読む。
2. The リリース CI shall 秘密の値と、Identity の値のうちパッケージの名前と発行者を、記録・走りの結果・PR の本文に出さない。
3. The リリース CI shall それぞれの秘密の値を、その値が要る処理だけに渡す。
4. The この spec で書くファイル shall 秘密の値・パッケージの名前・発行者・製品 ID を含まず、置き場所の名前と取り方だけを書く。

### Requirement 6: `/release` の手順
**Objective:** As a 開発者, I want `/release` が新しい CI の流れに合っていること, so that 手元と CI の両方から winget の PR が出ることも、提出の失敗を見落とすこともない

#### Acceptance Criteria
1. The `/release` の手順 shall 手元で winget の PR を作る操作を含まず、CI が出した winget の PR を確かめる。
2. When タグの走りが終わる, the `/release` の手順 shall GitHub Releases・ストアへの提出（提出した・止めている・失敗）・winget の PR・crates.io の結果を、それぞれ確かめる。
3. If ストアへの提出か winget の処理だけが失敗している, then the `/release` の手順 shall 事実とやり直し方を開発者に示し、開発者が決めるまでやり直さない。
4. When リリースが途中で切れた後に `/release` が打ち直される, the `/release` の手順 shall 実際の状態を読み、済んだ公開・提出・PR を繰り返さない。
5. The `/release` の手順 shall 最後の報告に、ストアへの提出の状態・winget の PR の URL・前の版の winget の PR に付いた直しを求める印を載せる。
6. While 提出の変数が「提出する」になっていない, the `/release` の手順 shall 最後の報告に、提出用のファイルの場所と、初回の提出のチェックリストの場所を載せる。
7. The `/release` のスキルの文書 shall 手順の変更に合わせて、概要・失敗のときの表・再開の表・許可の設定の文・見直すきっかけを、互いに食い違わない内容にする。
8. When `/release` が始まる, the `/release` の手順 shall 版を上げる前に、直近の PR の確かめが成功していることを確かめ、失敗しているか終わっていなければ、その事実を示して止まる。【仮定 Q3】

### Requirement 7: 掲載情報
**Objective:** As a ストアで areka を見つけた人, I want areka が何で、どの PC で動くかを読めること, so that 入れるかどうかを決められる

#### Acceptance Criteria
1. The 掲載情報 shall アプリ名を `areka` とし、日本語と英語の説明文を持つ。
2. The 掲載情報 shall デスクトップにキャラクターを表示するアプリであること・対応する Windows（11 以降の 64 ビット版）・α 版であること・使える主な機能を書く。
3. The 掲載情報 shall 今の版に無い機能を、在るように書かない。
4. The 掲載情報 shall areka 本体のライセンス（MIT）の文と、同梱のゴースト・バルーンはそれぞれの作者の条件に従うことを、申請の欄に入れる文として持つ。
5. The 掲載情報 shall ストアの画像の決まりに合う画面の写し（PNG・1366×768 以上）を、日本語と英語の掲載のために 1 枚以上持つ。【仮定 Q4】
6. The 掲載情報 shall 申請の画面のどの欄に入れるかが分かるように、欄ごとに分けて書かれる。
7. The 掲載情報 shall 申請の画面で選ぶ項目（分類・価格・公開する市場・年齢の区分の質問）について、答えの案を持つ。【仮定 Q5】
8. The 掲載情報 shall 日本語と英語の説明文の両方に、画面の文と同梱のゴーストの台詞が日本語だけであることを書く。
9. The 画面の写し shall 同梱のゴースト「窓際のぱすたさん」を写し、「えも？？」のシェルと、開発者の個人の情報を写さない。【仮定 Q4】

### Requirement 8: プライバシーポリシー
**Objective:** As a 利用者, I want areka が通知やほかの情報をどう扱うかを、入れる前にも使っている間にも読めること, so that 納得して使える

#### Acceptance Criteria
1. The プライバシーポリシー shall 日本語と英語の両方を、サインインせずに開ける公開の URL で読める。【仮定 Q6】
2. The プライバシーポリシー shall Windows の通知について、読む目的・読む項目・動いているゴーストへ渡すこと・areka が通知の内容を保存も外部への送信もしないこと・許可の取り消し方を書く。
3. The プライバシーポリシー shall 受け取った内容をゴーストのプログラムがどう扱うかはゴーストの作者によることと、ゴーストが通知の内容を台詞にすると、その台詞が記録のファイルに残ることと、利用者が AI のアプリとつないでいるときは、記録の中身がそのアプリへ渡りうることを書く。【仮定 Q7】
4. The プライバシーポリシー shall 利用者の PC に残る情報（記憶と記録のファイル）について、置き場・残る日数・消し方を書く。
5. The プライバシーポリシー shall 情報が areka の外へ出る場面として、ネットワーク更新・ゴーストの台本が指す URL からのインストール・AI のアプリとの接続・ゴーストのプログラムが自分で行う通信を挙げ、それぞれ相手に伝わる情報と、利用者が選べることを書く。
6. The プライバシーポリシー shall 問い合わせ先と、最後に直した日を書く。
7. The プライバシーポリシー shall zip 版・winget 版・ストア版のすべてに当てはまる内容で書かれ、版で違う点はその違いを書く。
8. The この spec の検証の記録 shall プライバシーポリシーに書いた areka の動きの 1 つずつに、根拠のコードか文書を示す表を持つ。
9. The `dist/README.txt` shall プライバシーポリシーの URL を書く。
10. When 利用者がバージョン情報の窓を開く, the areka shall プライバシーポリシーの URL を表示する。【仮定 Q8】
11. The プライバシーポリシー shall 利用者の PC に残る情報がどう守られるか（置き場と、誰が読めるか）を書く。

### Requirement 9: 認定の注意書き
**Objective:** As a ストアの認定の担当者, I want 特別な権限の理由と動きの確かめ方を読めること, so that areka が何をするアプリかを短い時間で確かめられる

#### Acceptance Criteria
1. The 申請の文 shall `runFullTrust` が要る理由を、認定の注意書きとは別の欄（Restricted capabilities）に入れる文として持ち、areka が実際に行う動き（32 ビットの補助プログラムの起動・デスクトップでの透過の窓の表示など）で理由を説明する。
2. The 認定の注意書き shall `userNotificationListener` を使う理由と、通知の内容の扱いを、プライバシーポリシーと食い違わない内容で書く。
3. The 認定の注意書き shall 起動・ゴーストとの会話・右クリックメニュー・通知への反応・終了を順に確かめる手順を書く。
4. The 認定の注意書き shall 手順に、アカウント・有料のサービス・追加のファイルが要らないことを書く。
5. The 認定の注意書き shall 日本語を読めない人が手順を行えるように英語で書かれ、開発者が中身を確かめるための日本語の文を添える。
6. The 認定の注意書き shall 手元の検査（WACK）の任意の項目「ブロック済みの実行可能ファイル」が不合格になることと、その理由を書く。【仮定 Q9】
7. The 認定の注意書き shall 後から入れるゴーストは利用者が自分で選んで足す拡張であり、中にプログラム（DLL）を含むことがあると書く。

### Requirement 10: 利用者向けの入れ方の文書
**Objective:** As a これから areka を入れる利用者, I want zip・winget・ストアの違いを比べられること, so that 自分に合う入れ方を選べる

#### Acceptance Criteria
1. The `README.md` と `book/src/install.md` shall ストア版の入れ方として、コマンド `winget install -e --name areka -s msstore` を案内する。
2. The `README.md` と `book/src/install.md` shall winget 版の入れ方として、コマンド `winget install -e --id Areka.Areka.Portable` を案内する。
3. The `book/src/install.md` shall 「どちらで入れるか」の表にストア版の列を足し、上げ直し方（自動で更新されるか）・ゴーストと記憶の場所・アンインストールで記憶が消えるか・通知の拾い方・Claude Desktop とつなぐ中継の起動のしかたの違いを書く。
4. The `README.md` shall 違いのうち、更新のしかた・記憶の場所・アンインストールで記憶が消えるか・通知の拾い方を短い表で示し、詳しい説明は `book/src/install.md` へつなぐ。
5. The `book/src/install.md` shall ストア版の入れ方・起動のしかた・上げ直し方・外し方を、ほかの入れ方と同じ程度に書く。
6. The `README.md` と `book/src/install.md` shall ストア版が、ストアでの公開の後に使えることを書く。【仮定 Q10】
7. The `dist/README.txt` shall 起動の説明に、ストアから入れたときの起動のしかたを書く。
8. The 入れ方の文書 shall 入れ方が 2 通りであることを前提にした今の文を、3 通りに合わせて直す。

### Requirement 11: 開発者向けの文書とチェックリスト
**Objective:** As a 開発者, I want リリースの流れと、自分の手で行う作業を 1 か所で読めること, so that 初回の提出で手順を探したり抜かしたりしない

#### Acceptance Criteria
1. The リリースの流れの文書 shall タグの push から zip 版・ストア版・winget・crates.io までの順と、どこかが失敗したときの影響の範囲とやり直し方を書く。
2. The リリースの流れの文書 shall 初回だけ行う手作業と、毎回 CI が行うことを分けて書く。
3. The リリースの流れの文書 shall パッケージの作り方を書き直さず、`doc/msix-packaging.md` を参照する。
4. The チェックリスト shall 開発者の手で行う残りの作業を、行う順に、開く画面・入れる項目・終わったことの確かめ方と一緒に示す。対象は、Identity の値と製品 ID の確認・Entra ID のアプリの登録と Partner Center での役割の割り当て・GitHub の Secrets と変数の設定・winget のフォークへ書き込むトークンの作成・初回の提出・公開の後に提出の変数を開けること。
5. The チェックリスト shall 済んでいる作業（開発者登録・契約の承諾・アプリ名の予約・発行元名の設定）を、行う作業として載せない。
6. The チェックリスト shall 初回の提出を、残してある下書き「申請 1」から続ける手順として書き、申請の文のどれをどの欄に入れるかを示す。
7. The チェックリスト shall 名前の予約の期限と、アプリを 1 本公開する期限を、提出の日取りを決めるための目安として載せる。
8. The チェックリスト shall 認定で断られたときの直し方として、版の先頭の 0（`doc/msix-packaging.md` 7 章）と、同梱のシェルに入っている `.pdn` のファイルの 2 つを示す。
9. The チェックリスト shall 初回の提出の前に行う確かめとして、ストア用の値で作った物の WACK と、まだ通していない手元の導入の確かめを、試しの走りで作った物を使う手順で示す。arm64 の実機で確かめていないことも書く。【仮定 Q11】
10. The チェックリスト shall トークンと資格情報について、期限・書き込める範囲・期限が切れたときに更新する手順を書く。winget のフォークには、開発者のアカウントのトークンを使う。【仮定 Q12】
11. When `doc/` の直下に文書が足される, the `doc/README.md` shall その文書の行を表に持つ。
12. The `roadmap.md` の配布と公開の決め shall winget の更新を CI が行うこと・ストアへの提出が変数で止められること・PR ではビルドだけを確かめることを書く。
13. The この spec の作業 shall 開発者の手で行う作業の手前で止まり、ストアへの提出も、Secrets と変数の設定も行わない。

### Requirement 12: 着地の前の見直しと確かめ
**Objective:** As a 開発者, I want 文書が着地の時点の areka と合い、CI の新しい処理が本番の前に試されていること, so that `/release 0.4.2` を手直しなしで打てる

#### Acceptance Criteria
1. When `msix-notification-listener` が `main` に着地する, the この spec の作業 shall `main` を取り込み、掲載情報・プライバシーポリシー・認定の注意書き・違いの表を、着地した通知の動きに合わせて見直す。
2. While `msix-notification-listener` が着地していない, the この spec の作業 shall 着地（`main` への統合）を行わない。
3. When この spec の PR が開かれる, the PR の確かめ shall その PR で動き、成功する。
4. The この spec の検証の記録 shall 外へ何も出さずに確かめた範囲と、最初のタグまで確かめられない範囲（ストアへの提出・winget の PR の作成など）を分けて書く。

## 未決の議題

要件討議で決める。それぞれ、上の要件に入れた仮定を書く。

| 番号 | 議題 | 仮定 | 関わる要件 |
|---|---|---|---|
| Q1 | Identity の値が GitHub に設定されていないとき、タグの走りを止めるか、zip 版だけを出すか | 止める。zip 版と MSIX 版をそろえて出すため。値の設定が済むまで `/release` は打てない。試しの走りは、値が無くても手元用の物で動く | 1.5 |
| Q2 | 初回の提出に使う提出用のファイルを、開発者がどこから取るか。公開のリポジトリなので、走りの成果物は GitHub にサインインした人が誰でも取れ、中の Identity の値も読める | 走りの成果物に残す。Identity の値は、ストアでの公開の後は入れた人が誰でも読める値になる。避けるなら、開発者が同じタグから手元で作る | 1.7 |
| Q3 | PR の確かめを、どの PR で・どの CPU で行い、マージの条件にするか。確かめには 10〜18 分かかり、今の PR は開いてから 1 分以内にマージされる | 文書だけの PR では行わない。CPU は x64 と arm64 の両方。マージの必須の条件にはせず、`/release` の最初に結果を見る | 4.1・4.2・4.7・6.8 |
| Q4 | 画面の写しを、この spec で撮るか、開発者が撮るか。どのゴーストを写すか | この spec で撮り、日本語と英語の掲載で同じ画像を使う。写すのは「窓際のぱすたさん」。開発者が中身を確かめる | 7.5・7.9 |
| Q5 | 分類・価格・公開する市場・年齢の区分の答えも、この spec で案を作るか | 案を作る。価格は無料。ほかは設計の段で案を示し、開発者が申請の画面で決める | 7.7 |
| Q6 | プライバシーポリシーの置き場 | マニュアル（`https://ekicyou.github.io/areka/`）の独立した 1 ページに、日本語と英語を並べる。案内役の口調は使わない | 8.1 |
| Q7 | 通知を読んだゴーストの台詞は、全文が記録のファイルに残る。「保存しない」とだけ書くと、実際の動きと食い違う | 台詞として残ること・AI のアプリへ渡りうること・ゴーストの作者しだいの部分が在ることを、そのまま書く。記録の動きは変えない | 8.3 |
| Q8 | アプリの中などの見える所のリンクを、`dist/README.txt` だけにするか、バージョン情報の窓にも出すか。ストア版の `dist/README.txt` は、`areka --help` を打たないと開かない | 両方に出す。窓に出すには `crates/areka/src/menu/version_info.rs` を直す。Rust に触らないなら `dist/README.txt` だけにする | 8.10 |
| Q9 | 認定の注意書きで、WACK の任意の項目の不合格に触れるか | 触れる。理由を 1〜2 文で書く | 9.6 |
| Q10 | ストアでの公開より先に `main` に載る入れ方の文を、どう書くか | この spec で書き、「ストアで公開された後に使える」と添える。公開の後に添え書きを外す | 10.6 |
| Q11 | まだ通していない確かめ（ストア用の値で作った物の WACK など）を、この spec の完了の条件にするか | 完了の条件にせず、初回の提出の前に開発者が行う作業としてチェックリストに載せる | 11.9 |
| Q12 | winget の PR を出すトークンは、開発者の全部の公開リポジトリに書き込める種類（classic・`public_repo`）しか使えない。この広さを受け入れるか | 受け入れる。Secrets に置き、winget の処理だけに渡し、期限を付ける。避けるなら、書き込める先をフォークに絞った別のアカウントを作る | 11.10 |

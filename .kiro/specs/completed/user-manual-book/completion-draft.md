# 完了の承認と PR の下書き

## A. 完了の承認を頼む文

`user-manual-book` の完了の承認をお願いします。承認すると `/kiro-complete` が PR を作り、`main` へマージします。`/kiro-complete` はこの spec だけの指示を自分では探さず、PR を作るとすぐにマージします。そこで、PR の本文に B を使うことと、下の 4 つの手を守ることも合わせて指示してください。返事の例は次の文です。

> user-manual-book の完了を承認します。PR の題と本文は completion-draft.md の B を使ってください。4 つの手も守ってください。手 1 は `main` を取り込む前、手 2 と手 3 は PR を作ってからマージするまでの間、手 4 はマージの後です。

### 確かめたこと

- `node --test book/tools/build.test.mjs`: 45 件中 45 件が成功
- ブラウザ: 12 頁と目次・検索 6 語・本の中のリンク 469 件・4 枚の絵と表記を手元の配信で確かめた。横スクロールとコンソールのエラーは無い
- 新しい絵 2 枚: `tools/package.ps1` で組んだ zip の areka を開発機で動かして撮った
- `node book/tools/build.mjs`（組み立て・検索の索引・検査）: 成功
- `tools/encoding-check.ps1`: 成功
- 最後の検証（`/kiro-validate-impl`）: GO。`cargo check --workspace --all-targets` と、`doc/` の並びを見張るテスト 9 件も成功
- `areka-session` の alert と `areka` の cli のテスト: 124 件成功、失敗 0 件
- `tools/package.ps1`: コミット `514ec5ed5` で全部の段が成功し、zip に入った `README.txt` はリポジトリの物と一致
- 引っ越しの表: 75 行のうち、マニュアルの頁へ移す 72 行を頁と読み比べた（`migration-check.md`）。残る 3 行は zip の説明書だけに残す説明

### 確かめていないこと

- `.github/workflows/manual.yml` は GitHub で 1 度も走っていません。最初の実行はこの PR の `check`、公開は `main` へのマージの後です。
- 公開先の URL は開いていません。
- 全体テストは回していません。`/kiro-complete` の中で 1 回回します。
- Claude Desktop とつなぐ手順は、本物の Claude Desktop と動いている areka では試していません。
- 実際の画面と照らしたのは、右クリックメニューの 1 段目の 13 項目と、初めて呼んだぱすたさんの出方だけです。ほかの画面の名前は、コードか公開の文書から取りました。
- zip を同じフォルダへ重ねて展開する上げ直しと、0.0.2 の写しを戻す手順は、実機で通していません。
- 画面の外に出て見えなくなったキャラクターが、起動し直すと戻ることは、コードと既存のテストで確かめただけで、実機では見ていません。
- Claude Desktop の設定ファイルが別の場所（`LocalCache\Roaming\Claude\`）に在る場合の説明は、利用者の報告だけが元です。

### 章に載せていない winget の動き

確かめられていないので章に載せていない winget の動きは、次のとおりです。

- 利用者ごとに入れた areka を、管理者の端末から外す
- 利用者ごとと全員向けの、両方が入っているときの動き
- 全員向けの上げ直し（管理者の端末・`--scope machine` が要るか）
- 全員向けを、普通の端末から上げる・外す
- 全員向けを、管理者の端末で外す（winget から入れた物。手元のマニフェストで入れた物は、ID と `--purge` を指定して外した記録があります）
- 初めて使うときの利用条件の質問の中身と、`0x8a15007d` に付く文言（質問は、答え終えたこの PC では再現できません）

普通の端末での `winget uninstall Areka.Areka.Portable` と、その後に全員向けへ入れ替える手順は、章に載せています。2026-12-13 に開発機の 0.3.0 で 1 回通っています（コマンドの履歴と、入れ先のフォルダの時刻・登録から確かめました。winget が出した文と終了コードは残っていません）。

普通の端末での `winget upgrade Areka.Areka.Portable` は章に載せています。実機で通ったのは `winget upgrade --all`（0.0.2 から 0.3.0）で、この 1 つだけを指定する形は、winget の説明を元にしています。要件 2.11 は「実機で確かめていない winget の動きは載せない」なので、字のとおりに読むとこの 1 つは外れます。上げ直しの手順を載せる要件 2.4 のために残しました。完了の承認には、この例外を認めることも含みます。

残りの winget の確かめは、0.4.0 が winget に載った後に `winget-check.md` の手順で行い、結果を「入れ方」の章に書き足します。

### 4 つの手

コマンドの `123` は PR の番号に置き換えます。

#### 手 1: `main` を取り込む前に、`main` で増えた説明を見る

```powershell
git fetch origin main
```

```powershell
git diff a85c32afe origin/main -- dist/README.txt
```

design.md の「反映済み」のコミットを進めた後は、`a85c32afe` をそのコミットに置き換えます。

何も出なければ次へ進みます。差が出たら、design.md の「引っ越しの表」に足し、行き先の章か zip に残す文へ書いて、「反映済み」のコミットを進めてから取り込みます。取り込みで `dist/README.txt` が衝突したら、短くした側を採ります。取り込みのたびに、先にこの差分を見ます。

#### 手 2: PR を作った後、検査の `check` が出るまで待つ

```powershell
gh pr checks 123
```

作った直後は `no checks reported` と出て終了コード 1 で終わることがあります。`check` が出るまで繰り返します。

#### 手 3: 検査が緑になってからマージする

PR の検査が緑になる前にマージしません。`main` は、検査が失敗していてもマージできてしまいます。

```powershell
gh pr checks 123 --watch
```

```powershell
$LASTEXITCODE
```

`0` が出たときだけ、次のコマンドを打ちます。作業フォルダで使っているブランチは手元から消せないという警告が出ても、マージは成功しています。

```powershell
gh pr merge 123 --squash --delete-branch
```

`/kiro-complete` がマージするときは、このコマンドに、用意した `--subject` と `--body-file` を付けます。付けないと、全部のコミットの文がそのまま `main` の記録に入ります。

#### 手 4: マージの後、公開された頁と検索を見る

```powershell
gh run list --workflow manual.yml --commit (gh pr view 123 --json mergeCommit --jq .mergeCommit.oid)
```

実行が 1 件出るまで繰り返します。出たら、終わるまで待ちます。

```powershell
gh run watch (gh run list --workflow manual.yml --commit (gh pr view 123 --json mergeCommit --jq .mergeCommit.oid) --json databaseId --jq ".[0].databaseId") --exit-status
```

```powershell
$LASTEXITCODE
```

`0` なら、検査の `check` も公開の `deploy` も成功しています。

`0` でなく、実行が取り消し（cancelled）になっていたら、後から `main` に入った変更の実行に置き換わっています。新しい実行がこの変更も公開するので、次のコマンドで `main` の一番新しい実行を待ち、もう一度 `$LASTEXITCODE` が `0` になることを見ます。取り消しでなく失敗（failure）なら、頁は公開されていません。記録を読んで直します。

```powershell
gh run watch (gh run list --workflow manual.yml --branch main --limit 1 --json databaseId --jq ".[0].databaseId") --exit-status
```

続けて頁を開きます。

```powershell
Start-Process https://ekicyou.github.io/areka/
```

頁が開くことを見て、検索欄に「ゴースト」と `--sstp-listen` を入れ、結果が出ることを確かめます。

## B. PR の題と本文

### 題

docs(user-manual-book): 利用者向けマニュアルを作り、zip の説明書を短くする

### 本文

利用者向けの詳しい説明を mdBook のマニュアル（`book/`）に移します。`main` に入ると `https://ekicyou.github.io/areka/` に公開される仕組みも足します。Rust のコードは変えていません。

#### 変えたこと

- マニュアル: 7 章・12 頁と、執筆の決まり（`book/AUTHORING.md`）
- 道具: 日本語の検索の語の切り方（`book/theme/search.js`）と、組み立て・索引・検査の `book/tools/build.mjs` とその試験
- ワークフロー `manual.yml`: PR では検査だけ、`main` では検査の後に公開
- `dist/README.txt`: オフラインで要る説明だけに短縮
- `README.md`: 今の areka に合わせ、詳しい説明はマニュアルへ案内。winget の案内文（日本語・英語）にマニュアルの URL を追加
- 決まりと手順: 利用者向けの説明はマニュアルに書くことを `structure.md` に追加し、`roadmap.md`・`product.md`・`kiro-next`・`release` の手順を合わせて直した
- `doc/pasta-profile.md` を `doc/archive/` へ移し、`doc/` の案内を直した
- この spec の文書

#### 確かめたこと

- `node --test book/tools/build.test.mjs`: 45 件中 45 件が成功
- ブラウザ: 12 頁と目次・検索 6 語・本の中のリンク 469 件・4 枚の絵と表記を手元の配信で確かめた。横スクロールとコンソールのエラーは無い
- 新しい絵 2 枚: `tools/package.ps1` で組んだ zip の areka を開発機で動かして撮った
- `node book/tools/build.mjs`（組み立て・検索の索引・検査）: 成功
- `tools/encoding-check.ps1`: 成功
- 最後の検証（`/kiro-validate-impl`）: GO。`cargo check --workspace --all-targets` と、`doc/` の並びを見張るテスト 9 件も成功
- `areka-session` の alert と `areka` の cli のテスト: 124 件成功、失敗 0 件
- `tools/package.ps1`: コミット `514ec5ed5` で全部の段が成功し、zip に入った `README.txt` はリポジトリの物と一致
- 引っ越しの表: 75 行のうち、マニュアルの頁へ移す 72 行を頁と読み比べた（`migration-check.md`）。残る 3 行は zip の説明書だけに残す説明
- 全体テスト: `/kiro-complete` の中で 1 回回し、成功したときだけこの PR を作る

#### 確かめていないこと

- `.github/workflows/manual.yml` は GitHub で 1 度も走っていません。最初の実行はこの PR の `check`、公開は `main` へのマージの後です。
- 公開先の URL は開いていません。
- Claude Desktop とつなぐ手順は、本物の Claude Desktop と動いている areka では試していません。
- 実際の画面と照らしたのは、右クリックメニューの 1 段目の 13 項目と、初めて呼んだぱすたさんの出方だけです。ほかの画面の名前は、コードか公開の文書から取りました。
- zip を同じフォルダへ重ねて展開する上げ直しと、0.0.2 の写しを戻す手順は、実機で通していません。
- 画面の外に出て見えなくなったキャラクターが、起動し直すと戻ることは、コードと既存のテストで確かめただけで、実機では見ていません。
- Claude Desktop の設定ファイルが別の場所（`LocalCache\Roaming\Claude\`）に在る場合の説明は、利用者の報告だけが元です。

#### 章に載せていない winget の動き

確かめられていないので章に載せていない winget の動きは、次のとおりです。

- 利用者ごとに入れた areka を、管理者の端末から外す
- 利用者ごとと全員向けの、両方が入っているときの動き
- 全員向けの上げ直し（管理者の端末・`--scope machine` が要るか）
- 全員向けを、普通の端末から上げる・外す
- 全員向けを、管理者の端末で外す（winget から入れた物。手元のマニフェストで入れた物は、ID と `--purge` を指定して外した記録があります）
- 初めて使うときの利用条件の質問の中身と、`0x8a15007d` に付く文言（質問は、答え終えたこの PC では再現できません）

普通の端末での `winget uninstall Areka.Areka.Portable` と、その後に全員向けへ入れ替える手順は、章に載せています。2026-12-13 に開発機の 0.3.0 で 1 回通っています（コマンドの履歴と、入れ先のフォルダの時刻・登録から確かめました。winget が出した文と終了コードは残っていません）。

普通の端末での `winget upgrade Areka.Areka.Portable` は章に載せています。実機で通ったのは `winget upgrade --all`（0.0.2 から 0.3.0）で、この 1 つだけを指定する形は、winget の説明を元にしています。

#### マージの前と後の 4 つの手

コマンドの `123` は PR の番号に置き換えます。

##### 手 1: `main` を取り込む前に、`main` で増えた説明を見る

```powershell
git fetch origin main
```

```powershell
git diff a85c32afe origin/main -- dist/README.txt
```

design.md の「反映済み」のコミットを進めた後は、`a85c32afe` をそのコミットに置き換えます。

何も出なければ次へ進みます。差が出たら、design.md の「引っ越しの表」に足し、行き先の章か zip に残す文へ書いて、「反映済み」のコミットを進めてから取り込みます。取り込みで `dist/README.txt` が衝突したら、短くした側を採ります。取り込みのたびに、先にこの差分を見ます。

##### 手 2: PR を作った後、検査の `check` が出るまで待つ

```powershell
gh pr checks 123
```

作った直後は `no checks reported` と出て終了コード 1 で終わることがあります。`check` が出るまで繰り返します。

##### 手 3: 検査が緑になってからマージする

PR の検査が緑になる前にマージしません。`main` は、検査が失敗していてもマージできてしまいます。

```powershell
gh pr checks 123 --watch
```

```powershell
$LASTEXITCODE
```

`0` が出たときだけ、次のコマンドを打ちます。作業フォルダで使っているブランチは手元から消せないという警告が出ても、マージは成功しています。

```powershell
gh pr merge 123 --squash --delete-branch
```

`/kiro-complete` がマージするときは、このコマンドに、用意した `--subject` と `--body-file` を付けます。付けないと、全部のコミットの文がそのまま `main` の記録に入ります。

##### 手 4: マージの後、公開された頁と検索を見る

```powershell
gh run list --workflow manual.yml --commit (gh pr view 123 --json mergeCommit --jq .mergeCommit.oid)
```

実行が 1 件出るまで繰り返します。出たら、終わるまで待ちます。

```powershell
gh run watch (gh run list --workflow manual.yml --commit (gh pr view 123 --json mergeCommit --jq .mergeCommit.oid) --json databaseId --jq ".[0].databaseId") --exit-status
```

```powershell
$LASTEXITCODE
```

`0` なら、検査の `check` も公開の `deploy` も成功しています。

`0` でなく、実行が取り消し（cancelled）になっていたら、後から `main` に入った変更の実行に置き換わっています。新しい実行がこの変更も公開するので、次のコマンドで `main` の一番新しい実行を待ち、もう一度 `$LASTEXITCODE` が `0` になることを見ます。取り消しでなく失敗（failure）なら、頁は公開されていません。記録を読んで直します。

```powershell
gh run watch (gh run list --workflow manual.yml --branch main --limit 1 --json databaseId --jq ".[0].databaseId") --exit-status
```

続けて頁を開きます。

```powershell
Start-Process https://ekicyou.github.io/areka/
```

頁が開くことを見て、検索欄に「ゴースト」と `--sstp-listen` を入れ、結果が出ることを確かめます。

🤖 Generated with [Claude Code](https://claude.com/claude-code)

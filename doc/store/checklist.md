# 開発者の手で行う作業のチェックリスト

areka を Microsoft Store へ初めて出し、その後の提出と winget の PR を CI に任せるまでに、開発者が自分の手で行う作業です。上から順に行います。毎回のリリースの流れと、失敗したときのやり直し方は、[リリースの流れ](../release-flow.md) に在ります。

## 使い方

- コマンドは PowerShell 7 で打ちます。リポジトリが `C:\home\maz\git\areka` に在る形で書いています。`{版}` は `0.4.2` のような版、`{id}` は走り（ワークフローの 1 回の実行）の番号に替えます。
- 秘密の値・パッケージの名前・発行者・製品 ID は、ファイル・Issue・PR・チャットに書きません。
- Secrets の値は、GitHub の画面の欄か、`gh secret set` が尋ねる欄に貼ります。コマンドの引数に書くと、端末の履歴に残ります。
- 画面とボタンの名前は、2026-12-28 に読んだ公式の説明の英語の名前です。日本語の画面では訳が出ます。**実際の画面は、名前や並びが違うことがあります。** 違ったら、各節のリンク先の説明で確かめます。

## 全体の順と時期

| 順 | 作業 | 時期 |
|---|---|---|
| 0 | [2 つの期限を見る](#0-2-つの期限) | 日取りを決めるとき |
| 1 | [Identity の値を確かめる](#1-identity-の値を確かめる) | `/release` の前 |
| 2 | [winget のトークンとフォークを確かめる](#2-winget-のトークンとフォークを確かめる) | `/release` の前。「Sync fork」は直前 |
| 2 の後 | [Claude の設定の文を替える](#2-の後-claude-の設定の文を替える) | `/release` の前 |
| 3 | [試しの走りと手元の確かめ](#3-試しの走りと手元の確かめ) | 試しの走りと「ファイルの中の値を比べる」は `/release` の前。残りは初回の提出の前 |
| 4 | [`/release` を打つ](#4-release-を打つ) | 1 と 2 の後 |
| 5 | [「申請 1」から初回の提出をする](#5-申請-1から初回の提出をする) | タグの push から 90 日以内 |
| 6 | [認定で断られたときに直す](#6-認定で断られたとき) | 断られたときだけ |
| 7 | [資格情報を入れ、自動の提出を始める](#7-資格情報を入れ自動の提出を始める) | ストアでの公開の後 |
| 8 | [入れ方の文書の印を外す](#8-入れ方の文書の印を外す) | ストアでの公開の後 |

1 が正しくないと、タグの走りが失敗するか、ストアが受け付けないファイルができます。2 が正しくないと、winget の PR だけが失敗します。

## 0. 2 つの期限

| 期限 | 日付 |
|---|---|
| アプリを 1 本、ストアで**公開**する | 2027-03-23 まで（開発者アカウントの条件） |
| 予約した名前「areka」で**提出**する | 2027-03-24 頃まで（過ぎると予約が無効になる） |

認定（提出したアプリを Microsoft が審査すること）には、最長で 3 営業日かかります（[公式の説明](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-certification-process)）。断られると、直して次の版を出し、もう一度認定を待ちます。1 度断られても 2027-03-23 までに公開できる日に提出します。

## 1. Identity の値を確かめる

Secrets の `MSIX_IDENTITY_NAME`・`MSIX_IDENTITY_PUBLISHER` と、変数の `MSIX_PUBLISHER_DISPLAY_NAME` は登録してあります。2026-12-28 に、試しの走りでできたファイルの中の値が、Partner Center の画面と 3 つとも同じことを確かめました。登録した値を変えていなければ、この節は済んでいます。変えたら、行い直します。GitHub は Secrets の値を見せないので、できたファイルの中の値で確かめます。

開く画面: [Partner Center](https://partner.microsoft.com/dashboard) で「アプリとゲーム」→「areka」を開き、製品の概要のページに在る「製品 ID」（Product identity）の欄を広げます（[公式の説明](https://learn.microsoft.com/en-us/windows/apps/publish/view-app-identity-details)）。

- [ ] 次の 3 つと「Store ID」が画面に出ることを確かめる

  | 画面の項目 | GitHub の名前 | 種類 |
  |---|---|---|
  | `Package/Identity/Name` | `MSIX_IDENTITY_NAME` | Secret |
  | `Package/Identity/Publisher` | `MSIX_IDENTITY_PUBLISHER` | Secret |
  | `Package/Properties/PublisherDisplayName` | `MSIX_PUBLISHER_DISPLAY_NAME` | 変数 |

  「Store ID」は製品 ID です。7 で使います。

- [ ] 3 の「[ファイルの中の値を比べる](#ファイルの中の値を比べる)」で、3 つの値が画面と同じことを確かめる。大文字と小文字、空白、記号も比べる

**終わったことの確かめ方**: 3 つとも画面と同じです。違う値が在れば、GitHub の値を直して、試しの走りから行い直します。

値を直すときは、[リポジトリの Actions の設定](https://github.com/ekicyou/areka/settings/secrets/actions)（「Settings」→「Secrets and variables」→「Actions」）を開きます。Secret は「Secrets」、変数は「Variables」のタブに在ります。コマンドでも直せます。前の値は上書きされ、戻せません。打つと値を尋ねるので、貼って Enter を押します。

```powershell
gh secret set MSIX_IDENTITY_NAME --repo ekicyou/areka
```

```powershell
gh secret set MSIX_IDENTITY_PUBLISHER --repo ekicyou/areka
```

```powershell
gh variable set MSIX_PUBLISHER_DISPLAY_NAME --repo ekicyou/areka
```

## 2. winget のトークンとフォークを確かめる

Secret の `WINGET_PKGS_TOKEN` は登録してあります（2026-12-28 に名前だけを確かめました）。トークンが使えるかと期限は、まだ確かめていません。

- [ ] GitHub の右上の自分の画像 →「Settings」→「Developer settings」→「Personal access tokens」→「Tokens (classic)」で、このトークンの権限が `public_repo` だけで、期限が次の `/release` の日より後かを確かめる。どちらかが違えば、「[winget のトークンを作り直す](#winget-のトークンを作り直す)」を行う
- [ ] トークンが受け付けられるかを、公開済みの版 0.4.1 で確かめる。`store-winget.yml` が `main` に入った後に行う。0.4.1 の PR はもう在るので、新しい PR は出ない。`STORE_SUBMIT` は設定していないので、ストアへも提出されない

  ```powershell
  gh workflow run store-winget.yml -f version=0.4.1 --repo ekicyou/areka
  ```

  [store-winget の走り](https://github.com/ekicyou/areka/actions/workflows/store-winget.yml)を開き、走りの結果に `winget: exists` で始まる行が出れば、受け付けられています。フォークへ書き込めるかは、この確かめでは分かりません。最初の `/release` で分かります。

- [ ] **`/release` の直前に**、[フォーク `ekicyou/winget-pkgs`](https://github.com/ekicyou/winget-pkgs) を開く。枝が `master` であることを見て、ファイルの一覧の上の「Sync fork」→「Update branch」を押す（[公式の説明](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/working-with-forks/syncing-a-fork)）

**終わったことの確かめ方**: 権限と期限が合い、`winget: exists` が出て、フォークの `master` が上流より遅れていません。

## 2 の後. Claude の設定の文を替える

`/release` の手順は、手元から winget の PR を作りません。手元の Claude の許可の文を、この手順に合わせます。

- [ ] `C:\Users\maz-o\.claude\settings.json` を開き、`autoMode.allow` の `Release:` で始まる文を、[`/release` の手順](../../.claude/skills/release/procedure.md)の「開発者の設定」に在る文に替える。ほかの文は変えない

**終わったことの確かめ方**: 次のコマンドで `True` が出ます。JSON の書き方が正しいときの答えです。文の中身は、2 つを並べて見比べます。

```powershell
Test-Json -Path C:\Users\maz-o\.claude\settings.json
```

## 3. 試しの走りと手元の確かめ

### 試しの走りを回す

`release.yml` を手で起動します。約 20 分かかります。Release もタグも winget の PR も増えず、ストアへも提出されません。版は、`main` の `Cargo.toml` に在る版になります。

```powershell
gh workflow run release.yml --repo ekicyou/areka --ref main
```

走りの番号は次で調べます。`event` が `workflow_dispatch` の、いちばん新しい走りです。

```powershell
gh run list --workflow release.yml --limit 5 --json databaseId,event,headSha,status,conclusion --repo ekicyou/areka
```

- [ ] 走りが成功し、走りの画面の「Artifacts」に `msixupload` が在ることを確かめる。無くて、走りの結果に `dry run: a local dev build was made` と出たら、手元用の値で作られている。1 の値を直す

### 提出用のファイルを取り出す

提出用のファイル `areka-{版}.msixupload` を取り寄せます。同じ版を前に取り寄せていると失敗するので、先にフォルダ `C:\home\maz\git\areka\target\store-check-{版}` を消します。

```powershell
gh run download {id} --name msixupload --dir C:\home\maz\git\areka\target\store-check-{版} --repo ekicyou/areka
```

中の x64 の `.msix` を取り出します。`.msixupload` と `.msixbundle` は zip と同じ形なので、名前を `.zip` に変えた写しを展開します。

```powershell
Copy-Item C:\home\maz\git\areka\target\store-check-{版}\areka-{版}.msixupload C:\home\maz\git\areka\target\store-check-{版}\upload.zip
Expand-Archive C:\home\maz\git\areka\target\store-check-{版}\upload.zip C:\home\maz\git\areka\target\store-check-{版}\upload
Copy-Item C:\home\maz\git\areka\target\store-check-{版}\upload\areka-{版}.msixbundle C:\home\maz\git\areka\target\store-check-{版}\bundle.zip
Expand-Archive C:\home\maz\git\areka\target\store-check-{版}\bundle.zip C:\home\maz\git\areka\target\store-check-{版}\bundle
```

- [ ] `C:\home\maz\git\areka\target\store-check-{版}\bundle` に `areka-{版}-x64.msix` と `areka-{版}-arm64.msix` が在ることを確かめる

### ファイルの中の値を比べる

次のコマンドは、名前・発行者・発行者の表示名を、この順に 1 行ずつ画面に出します。出た値を、ほかへ貼りません。

```powershell
([xml](C:\Windows\System32\tar.exe -xOf C:\home\maz\git\areka\target\store-check-{版}\bundle\areka-{版}-x64.msix AppxManifest.xml)).Package | ForEach-Object { $_.Identity.Name; $_.Identity.Publisher; $_.Properties.PublisherDisplayName }
```

- [ ] 3 つの値が、1 で開いた画面と同じことを確かめる

### WACK に掛ける

WACK は、ストアの検査の一部を手元で回す道具です。入れ方と結果の読み方は、[MSIX 版の作り方と確かめ方](../msix-packaging.md)の 1 章と 6 章に在ります。

**回している間（約 1 分半）は、areka の窓がひとりでに開いて閉じることがあります。マウスとキーボードに触りません。** 管理者として開いた PowerShell 7 で打ちます。ストア用の物は、署名せずに掛けます。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 wack -Path C:\home\maz\git\areka\target\store-check-{版}\bundle\areka-{版}-x64.msix
```

束も同じように掛けます。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\msix-local.ps1 wack -Path C:\home\maz\git\areka\target\store-check-{版}\upload\areka-{版}.msixbundle
```

- [ ] 全体の結果が `PASS` で、`PASS` でない項目が、任意の「ブロック済みの実行可能ファイル」だけであることを確かめる。ほかにも在れば、その項目と理由を [certification-notes.md](certification-notes.md) の「WACK」の段落に足す。2,000 字に収まるように、ほかの所を短くする

### 手元に入れて確かめる

試しの走りで作った物は、この PC に入れられません。署名が無く、`msix-local.ps1` もストア用の物を断るからです。試しの走りと同じコミットから、手元用の物を作って確かめます。

- [ ] 次で出るコミットが、試しの走りの `headSha` と同じことを確かめる。違うときは、試しの走りを回し直して番号を取り直すか、そのコミットの作業ツリーで行う

  ```powershell
  git -C C:\home\maz\git\areka rev-parse HEAD
  ```

- [ ] 新しい端末で、手元用の物を作る（[2 章](../msix-packaging.md#2-作り方とできる物)）。**`C:\home\maz\git\areka\target\package\` に在る、同じ版の zip は上書きされる**

  ```powershell
  pwsh -NoProfile -File C:\home\maz\git\areka\tools\package.ps1 -Arch all -Msix
  ```

- [ ] 依存のフレームワークを取り寄せる（[5 章](../msix-packaging.md#5-依存のフレームワークの取り寄せ)）
- [ ] 署名して、取り寄せたフォルダを渡して入れ、起動して話すことを確かめる（[4 章](../msix-packaging.md#4-署名して入れ外すまで)）。**手元用の areka が入っていると、入れ直しでその記憶が消えることが在る**
- [ ] 取り寄せたフォルダを渡して、Windows Sandbox（使い捨ての Windows）で起動を確かめる。3 つの項目が `PASS` になる（[6 章](../msix-packaging.md#6-sandbox-と-wack-の回し方と読み方)）
- [ ] 手元用の areka を外し、証明書を片付ける（4 章の「外す」と「証明書の片付け」）

**arm64 の実機では、入れることも起動することも確かめていません。** 上の確かめは、どれも x64 の PC で行います。arm64 版で分かっているのは、作れることだけです。arm64 の PC を用意できたら、手元用の束で同じ確かめを行います。用意できなければ、確かめていないまま出すかを開発者が決めます。

## 4. `/release` を打つ

- [ ] 1 と 2 が終わり、「Sync fork」を押したことを確かめる
- [ ] プライバシーポリシーのページが公開されていることを確かめる。[manual の走り](https://github.com/ekicyou/areka/actions/workflows/manual.yml)のうち、`main` のいちばん新しい走りが成功した後に、GitHub にサインインしていないブラウザーの窓（InPrivate など）で <https://ekicyou.github.io/areka/privacy.html> を開く。日本語の節と英語の節の両方が読めればよい。バージョン情報の窓・`dist/README.txt`・申請の文が、このページを案内している
- [ ] 変数 `STORE_SUBMIT` を設定していないことを確かめる。次の一覧に `STORE_SUBMIT` が無ければよい

  ```powershell
  gh variable list --repo ekicyou/areka
  ```

- [ ] Claude Code で `/release {版}` を打つ

**終わったことの確かめ方**: GitHub Release と winget の PR が出ています。ストアへの提出は、止めていると報告されます。失敗したときは、[やり直し方](../release-flow.md#4-失敗したときの影響とやり直し方)に従います。

## 5. 「申請 1」から初回の提出をする

### 提出の前に決めること・確かめること

- [ ] 掲載の画像 [emo2-desktop.png](images/emo2-desktop.png) を、提出する版の「えも？？」の見た目と比べ、使ってよいかを決める
- [ ] 「申請 1」の説明・追加のライセンス条項（日本語と英語）と、「追加のテスト情報」の文を、今の [listing.md](listing.md) と [certification-notes.md](certification-notes.md) の文に入れ替える。0.4.2 のときに入れた文は「窓際のぱすたさん」が入った版の物である
- [ ] 年齢の区分の質問に、提出する版に合わせて答え直し、12+ になることを確かめる
- [ ] [listing.md](listing.md) の機能の説明と、年齢の区分の表の「事実」の列が、提出する版の areka と同梱のゴーストに合うことを確かめる
- [ ] 提出する版で、認定の担当者へ渡す手順の 1〜5 が、書いたとおりに進むことを確かめる
- [ ] **提出する物を WACK に掛け直す。** 3 の「提出用のファイルを取り出す」と「WACK に掛ける」を、タグの走りの番号で行う。番号は次のコマンドで調べる。`headBranch` が `v{版}` の走りである

  ```powershell
  gh run list --workflow release.yml --limit 10 --json databaseId,event,headBranch,conclusion --repo ekicyou/areka
  ```

### 提出するファイル

タグの走りの `C:\home\maz\git\areka\target\store-check-{版}\areka-{版}.msixupload` を使います。中の `.msix` や束ではなく、`.msixupload` を上げます。成果物は、タグの push から 90 日で消えます。消えた後は、次の版で出します。

### 欄に入れる物

開く画面: Partner Center で areka の製品を開き、残してある下書き「申請 1」（Submission 1）を開きます。新しい申請は作りません。「申請 1」の中のページごとに、次の物を入れます（[公式の欄の一覧](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/create-app-submission)）。

| ページ | 欄 | 入れる物 |
|---|---|---|
| Pricing and availability | Markets | listing.md の「[市場](listing.md#市場markets)」 |
| 同じ | Base price・Free trial | listing.md の「[価格](listing.md#価格pricing)」 |
| 同じ | Audience・Discoverability・Schedule | 初めの設定のまま |
| Properties | Category・Secondary category | listing.md の「[分類](listing.md#分類category)」 |
| 同じ | 個人の情報の質問・Privacy policy URL | listing.md の「[プライバシーポリシーの URL](listing.md#プライバシーポリシーの-urlprivacy-policy-url)」 |
| 同じ | Website | listing.md の「[Web サイト](listing.md#web-サイトwebsite)」 |
| 同じ | Support contact info・Product declarations など | 下の「[文書に答えの無い欄](#文書に答えの無い欄)」 |
| Age ratings | 全部の質問 | listing.md の「[年齢の区分のページ](listing.md#年齢の区分のページage-ratings)」。表の「事実」の列に合う答えを選ぶ |
| Packages | パッケージ | 上の `areka-{版}.msixupload` |
| 同じ | Device family availability | 初めの設定のまま。Desktop だけに出ることを確かめる |
| Store listings（日本語と英語） | Product name | 「[名前](listing.md#名前product-name)」 |
| 同じ | Description | 「[説明](listing.md#説明description)」 |
| 同じ | Short description | 「[短い説明](listing.md#短い説明short-description)」 |
| 同じ | What's new in this version | 空 |
| 同じ | Product features（App features） | 「[主な機能](listing.md#主な機能product-features)」 |
| 同じ | Screenshots | 「[画面の写し](listing.md#画面の写しscreenshots)」 |
| 同じ | Keywords | 「[検索の語](listing.md#検索の語keywords)」 |
| 同じ | Additional license terms | 「[追加のライセンス条項](listing.md#追加のライセンス条項additional-license-terms)」 |
| Submission options | Restricted capabilities | certification-notes.md の「[Restricted capabilities の欄](certification-notes.md#restricted-capabilities-の欄)」の英語 |
| 追加のテスト情報（Additional Testing Info。左の一覧の「補足情報」の中） | Notes for certification（認定の注意書き） | certification-notes.md の「[Notes for certification の欄](certification-notes.md)」の英語 |
| 同じ | Publishing hold options | 初めの設定（認定に通ったらすぐに公開する）のまま。日を選んで公開したいときは変える |

「Restricted capabilities」は、パッケージを上げた後に出ます。英語の掲載情報のページは、「Store listings」の「Manage additional languages」で足します。

#### 文書に答えの無い欄

答えは案です。最後は、画面の説明を読んで開発者が決めます（[Support info の説明](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/support-info)、[Product declarations の説明](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/product-declarations)）。

| 欄 | 答えの案 | 理由 |
|---|---|---|
| Support contact info（サポートの連絡先） | `https://github.com/ekicyou/areka/issues` | プライバシーポリシーの問い合わせ先と同じにする |
| 電話番号と住所 | 個人のアカウントなら空 | 個人の開発者は任意 |
| 宣言: ストアの仕組みを使わない購入が在る | 付けない | 購入の機能が無い |
| 宣言: アクセシビリティの指針に合うことを試した | 付けない | 指針が求める試しをしていない |
| 宣言: 別のドライブに入れられる | 初めの設定のまま（付いている） | 止める理由が無い |
| 宣言: OneDrive への自動の控えにデータを含めてよい | 外す | 初めは付いている。プライバシーポリシーに、記憶と記録が OneDrive へ写ることを書いていない。付けたままにするなら、先にポリシーに書く |
| 宣言: ペンの入力に対応している | 付けない | 対応をうたう機能が無い |
| 宣言: 生成 AI の働きを含む | 開発者が決める | areka は AI のモデルを含まず、AI のサービスも呼ばない。利用者がつないだ Claude Desktop などの AI のアプリが、文を作ってゴーストに話させることはできる。公式の説明は、ほかの会社の AI で新しい内容を作るアプリにも宣言を求めていて、areka の形が当たるかは書いていない |

このほかに、文書に無い欄が必須と出たら、推測で埋めずに、画面の説明と areka の動きを確かめて決めます。

### 提出する

- [ ] Packages のページで、版が `v{版}.0` と出て、エラーが無いことを確かめる。`runFullTrust` に承認が要るという警告は、出てよい
- [ ] 説明・追加のライセンス条項・Restricted capabilities・Notes for certification が、文の終わりまで入っていることを確かめる。Restricted capabilities は、字数の上限が公式の説明に無い
- [ ] 全部のページを保存し、アプリの概要の画面で、足りない欄が無いことを確かめる
- [ ] 「Submit for certification」（または「Submit to the Store」）を押す。公開が始まると、取り消せない

**終わったことの確かめ方**: 提出の後は、状態が認定中（In certification）になります。認定と公開が済むと「In the Store」になり、メールでも知らされます。

## 6. 認定で断られたとき

開く画面: Partner Center の areka の申請に在る、認定の報告（certification report）。落ちた検査か、合わなかったポリシーの番号が書いてあります。

- [ ] 理由を控え、次の表から直し方を選ぶ

| 理由 | 直し方 |
|---|---|
| 版の先頭が 0 | [MSIX 版の作り方と確かめ方の 7 章](../msix-packaging.md#7-ストアが版を断ったとき)のとおりに直す |
| 同梱のシェルとバルーンの `.pdn` のファイル（絵の元の書類） | 下の「`.pdn` を外す」 |
| 掲載情報・年齢の区分・注意書きなど、欄だけの直し | 文書を直してから、欄を直して提出し直す。パッケージは同じ物でよい |
| そのほか | 報告の文と、[提出の誤りの直し方](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/resolve-submission-errors)を読んで決める |

先頭の 0 は、公式の説明（[Version numbering](https://learn.microsoft.com/en-us/windows/apps/publish/publish-your-app/msix/app-package-requirements#version-numbering-for-windows-10-and-11-packages)）では使えないことになっています。下書きのパッケージの画面では、版 0.4.1 の物が受け付けられました。認定を通るかは、まだ分かりません。

パッケージを直したときは、`main` に入れて次の版を `/release` で出し、できた `.msixupload` で 5 の提出をもう一度行います。

### `.pdn` を外す

`tools/msix-common.ps1` の `$MSIX_EXCLUDE` は、zip に在って MSIX に入れないファイルの一覧です。x64 と arm64 の両方に、`.pdn` の場所を足します。版 0.4.1 では、次の 3 つでした。

- `ghost/emo2/shell/master/CityPop/頬差分.pdn`
- `ghost/emo2/balloon/emo2-kakukaku/online.pdn`
- `balloon/emo2-kakukaku/online.pdn`

一覧に、パッケージに無いファイルを書くと、MSIX を作る所で失敗します。出す版の zip に在る場所は、次で調べます。

```powershell
pwsh -NoProfile -Command "[IO.Compression.ZipFile]::OpenRead('C:\home\maz\git\areka\target\package\areka-{版}-x64.zip').Entries.FullName -like '*.pdn'"
```

- [ ] 次のコマンドで `FAIL` の行が出ず、終了コードが 0 になることを確かめる

  ```powershell
  pwsh -NoProfile -File C:\home\maz\git\areka\tools\package.ps1 -SelfTest
  ```

- [ ] 3 の「手元に入れて確かめる」のコマンドで MSIX を作れることを確かめる

## 7. 資格情報を入れ、自動の提出を始める

**ストアで公開された後に行います。** CI の道具 `msstore` は、公開済みのアプリの更新だけを出せます（[公式の説明](https://learn.microsoft.com/en-us/windows/apps/publish/msstore-dev-cli/overview)）。

**個人のアカウントで行えるかは、確かめていません。** 公式の説明には、個人のアカウントは複数の利用者に対応しないと書いた所が在ります（[Manage users](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/manage-users-in-partner-center)）。Entra ID のアプリも足せないかは、書いてありません。下の画面が出ないか、足せないときは、`STORE_SUBMIT` を設定せずに止めます。その間は、版ごとに Partner Center で新しい申請を作り、タグの走りの `.msixupload` を入れて提出します。

### テナントをつなぐ

テナントは、Entra ID（Microsoft の、組織のアカウントを管理するサービス）で組織 1 つ分に当たる区画です。

開く画面: Partner Center の右上の歯車 →「Account settings」→「Tenants」。

- [ ] テナントが在れば「Associate Microsoft Entra ID with your Partner Center account」を押し、そのテナントのアカウントでサインインして「Confirm」を押す（[公式の説明](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/associate-existing-azure-ad-tenant-with-partner-center-account)）
- [ ] 無ければ「Create Microsoft Entra ID」を押し、画面の案内に従って作る。費用はかからない（[公式の説明](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/create-new-azure-ad-tenant)）

**終わったことの確かめ方**: 「Tenants」の画面に、つないだテナントが出ます。

### アプリを登録し、役割を割り当てる

開く画面: 「Account settings」→「User management」→「Microsoft Entra applications」のタブ（[公式の説明](https://learn.microsoft.com/en-us/windows/apps/publish/partner-center/manage-azure-ad-applications-in-partner-center)）。Partner Center で「Manager」の役割を持ち、テナントの全体管理者（global administrator）でもあるアカウントでサインインします。

- [ ] 「Add Microsoft Entra application」→「Create Microsoft Entra application」を押す
- [ ] 表示名に `areka-store-submit` など、用途の分かる名前を入れる
- [ ] Reply URL に `https://ekicyou.github.io/areka/` を入れて「Next」を押す。CI はこの URL を使わない
- [ ] 「Roles applicable to developer programs」で「Manager」を選び、「Create」を押す
- [ ] できたアプリの名前を押し、「Tenant ID」と「Client ID」を見る
- [ ] 「Add new key」を押し、「Key」の値を控える。**この画面を離れると、値は二度と見られない。** 期限も控える

**終わったことの確かめ方**: タブの一覧に、足したアプリが「Manager」の役割で出ます。

### Secrets に入れる

| GitHub の名前 | 値の在る所 |
|---|---|
| `PARTNER_CENTER_TENANT_ID` | 上のアプリの画面の「Tenant ID」 |
| `PARTNER_CENTER_SELLER_ID` | 「Account settings」→「Organization profile」の「Legal info」の「Developer」のタブか、「Identifiers」に在る「Seller ID」 |
| `PARTNER_CENTER_CLIENT_ID` | 上のアプリの画面の「Client ID」 |
| `PARTNER_CENTER_CLIENT_SECRET` | 控えた「Key」の値 |
| `STORE_PRODUCT_ID` | 1 で開いた画面の「Store ID」 |

- [ ] [リポジトリの Actions の設定](https://github.com/ekicyou/areka/settings/secrets/actions)の「Secrets」のタブで「New repository secret」を押し、「Name」に名前、「Secret」に値を入れて「Add secret」を押す。これを 5 回行う（[公式の説明](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/use-secrets)）
- [ ] 次で、5 つの名前が出ることを確かめる。値は出ない

  ```powershell
  gh secret list --repo ekicyou/areka
  ```

- [ ] 控えた「Key」の値を消す

### `STORE_SUBMIT` を `on` にする

- [ ] Partner Center で、公開した申請の「Pricing and availability」のページを開き、「Pricing」に「Review price per market」のボタンが在るかを見る。在ると、CI が使う API は価格を正しく読めない（[公式の説明](https://learn.microsoft.com/en-us/windows/uwp/monetize/create-and-manage-submissions-using-windows-store-services)）。その場合は `on` にせず、CI で提出できるかを先に調べる
- [ ] 上の 5 つを入れ終えてから、同じ設定の画面の「Variables」のタブで「New repository variable」を押し、「Name」に `STORE_SUBMIT`、「Value」に小文字の `on` を入れて「Add variable」を押す（[公式の説明](https://docs.github.com/en/actions/how-tos/write-workflows/choose-what-workflows-do/use-variables)）
- [ ] 資格情報が使えるかを、ストアで公開済みの版で確かめる。**`{版}` には、ストアに出ているいちばん新しい版を入れる。それより新しい版を入れると、本当に提出される。** タグの push から 90 日以内に行う

  ```powershell
  gh workflow run store-winget.yml -f version={版} --repo ekicyou/areka
  ```

**終わったことの確かめ方**: 走りの結果に `store: already published {版}` と `winget: exists` の行が出ます。失敗したときは、[ストアへの提出が失敗したとき](../release-flow.md#ストアへの提出storeが失敗したとき)に従います。CI からの提出そのものは、次の版で初めて動きます。次の `/release` の後に、`store: submitted` の行と、Partner Center の申請を見ます。

提出を止めたいときは、`STORE_SUBMIT` を消すか、値を `off` に変えます。

## 8. 入れ方の文書の印を外す

- [ ] ストアから入れられることを確かめる。次のコマンドは探すだけで、何も入れない

  ```powershell
  winget search -e --name areka -s msstore
  ```

- [ ] 次で、印の在る所を調べる

  ```powershell
  git -C C:\home\maz\git\areka grep -n "【ストアでの公開の後】" -- README.md book
  ```

- [ ] 印と、「areka が Microsoft Store で公開された後に使えます」のような説明の文を、一緒に消す。`README.md`・`book/src/install.md`・`book/AUTHORING.md` に在る。`book/AUTHORING.md` では、印を付ける決まりの行も消す
- [ ] PR で `main` に入れる

**終わったことの確かめ方**: 上の `grep` に何も出ず、[マニュアルの入れ方のページ](https://ekicyou.github.io/areka/install.html)から印が消えています。

## トークンと資格情報

| 名前 | 期限 | 書き込める範囲 | 切れたとき |
|---|---|---|---|
| `WINGET_PKGS_TOKEN` | 作るときに決める。90 日以内にする | 開発者の**すべての公開リポジトリ**。winget のフォークだけには絞れない | winget の PR だけが失敗する |
| `PARTNER_CENTER_CLIENT_SECRET` | Partner Center の、アプリの鍵（Key）の一覧に出る | areka の開発者アカウントの全部。「Manager」の役割は、税と支払いの設定のほかを全部変えられる | ストアへの提出だけが失敗する |
| `PARTNER_CENTER_TENANT_ID`・`PARTNER_CENTER_SELLER_ID`・`PARTNER_CENTER_CLIENT_ID`・`STORE_PRODUCT_ID` | 無い | これだけでは書き込めない | — |
| `MSIX_IDENTITY_NAME`・`MSIX_IDENTITY_PUBLISHER`・`MSIX_PUBLISHER_DISPLAY_NAME` | 無い | 書き込みに使わない | — |

- トークンか「Key」が漏れたおそれが在るときは、期限を待たずに、GitHub か Partner Center で古い物を先に消し、作り直します。
- `/release` の前に、2 つの期限を見ます。期限の日を予定表に入れておきます。

### winget のトークンを作り直す

winget のトークンは、開発者のアカウントの classic のトークンにします。書き込める範囲を絞れる形式（Fine-grained）では、`microsoft/winget-pkgs` へ PR を出せません。

期限を 90 日以内にするのは、Microsoft の別のリポジトリで、それより長い classic のトークンが断られた例が在るからです。`winget-pkgs` に同じ決まりが在るかは、確かめていません。

1. 2 で開いた「Tokens (classic)」の画面で、「Generate new token」→「Generate new token (classic)」を押します（[公式の説明](https://docs.github.com/en/authentication/keeping-your-account-and-data-secure/managing-your-personal-access-tokens)）。
2. 「Note」に用途、「Expiration」に 90 日以内の期限を入れます。権限は `public_repo` だけに印を付けます。上の段の `repo` に付けると、非公開のリポジトリにも書き込めるようになります。
3. 「Generate token」を押し、出た値を写します。
4. 次を打ち、尋ねられた所に値を貼ります。前の値は上書きされます。

   ```powershell
   gh secret set WINGET_PKGS_TOKEN --repo ekicyou/areka
   ```

5. 2 のコマンドで `winget: exists` が出ることを確かめます。`STORE_SUBMIT` を `on` にした後は、`version=` に、ストアに出ているいちばん新しい版を入れます。
6. 「Tokens (classic)」の画面で、古いトークンの「Delete」を押します。

### ストアの資格情報を作り直す

1. 7 の「アプリを登録し、役割を割り当てる」で開いた画面で、アプリの名前を押し、「Add new key」を押して「Key」の値を写します。
2. 次を打ち、尋ねられた所に値を貼ります。前の値は上書きされます。

   ```powershell
   gh secret set PARTNER_CENTER_CLIENT_SECRET --repo ekicyou/areka
   ```

3. 7 の「`STORE_SUBMIT` を `on` にする」に在るコマンドで、`store: already published {版}` が出ることを確かめます。
4. アプリの画面で、古い鍵の「Remove」を押します。

期限切れで失敗した走りは、値を入れ替えた後に、[やり直し方の A](../release-flow.md#やり直しの-3-つのやり方) でやり直します。

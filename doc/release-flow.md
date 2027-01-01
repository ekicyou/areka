# リリースの流れ

版のタグを push してから、zip 版・ストア版・winget・crates.io に新しい版が出るまでの流れと、途中で失敗したときのやり直し方を書きます。

- タグを打つまでの手順と、走りを見守る手順は、`/release` のスキル（[procedure.md](../.claude/skills/release/procedure.md)）に在ります。
- MSIX の作り方と手元での確かめ方は、[MSIX 版の作り方と確かめ方](msix-packaging.md) に在ります。
- crates.io への公開の詳しい説明は、[crates.io への公開の手順](crates-io-publish.md) に在ります。

コマンドの中の `{版}` は `0.4.2` のような版、`{id}` は走り（ワークフローの 1 回の実行）の番号、`{枝}` は枝の名前に替えてください。

## 1. 流れの図と順

```mermaid
graph TD
    Tag["タグ v{版} の push"] --> Rel["release.yml<br>zip と MSIX を作る"]
    Tag --> Crates["crates-io.yml<br>release.yml の成功を待つ"]
    Rel --> Art["走りの成果物 msixupload"]
    Art --> GhRel["GitHub Release（zip 版）"]
    GhRel -->|走りが成功| Resolve["store-winget.yml の resolve<br>版と走りを決める"]
    GhRel -->|走りが成功| CratesIo["crates.io"]
    Crates --> CratesIo
    Resolve --> Store["store<br>ストアへ提出する"]
    Resolve --> Winget["winget<br>winget-pkgs へ PR を出す"]
    Store --> Partner["認定の後、ストア版が出る"]
    Winget --> Pkgs["PR のマージの後、winget に出る"]
```

1. タグの push で、`release.yml` と `crates-io.yml` が同時に動き出します。`crates-io.yml` は、`release.yml` が成功するまで待ちます。
2. `release.yml` が zip と MSIX を作り、ストアへ提出するファイル `areka-{版}.msixupload` を成果物 `msixupload` として残してから、GitHub Release を公開します。ここで zip 版が出ます。
3. `release.yml` の走りが成功すると、`store-winget.yml` が起き、ストアへの提出と winget の PR が並んで進みます。同じころ、`crates-io.yml` がライブラリを crates.io へ出します。

ストアへの提出・winget の PR・crates.io への公開は、互いを待ちません。1 つが失敗しても、ほかの 2 つと、公開済みの GitHub Release には影響しません。

CI が受け持つのは、ストアへの提出と winget の PR を出すところまでです。ストアの認定と、winget の側の検査とマージは待ちません。

## 2. 毎回 CI が行うこと

| ワークフロー | 仕事 | すること |
|---|---|---|
| `release.yml` | `release` | 版と見どころを確かめ、zip と MSIX を作り、提出用のファイルを 90 日残して、GitHub Release を公開する |
| `store-winget.yml` | `resolve` | 版の形・タグが指すコミット・`release.yml` の成功した走りの 3 つが合うことを確かめる |
| `store-winget.yml` | `store` | 変数 `STORE_SUBMIT` が `on` のときだけ、ストアの今の申請を読み、要るときだけ提出する（`tools/store-submit.ps1`） |
| `store-winget.yml` | `winget` | 公開された Release からマニフェストを組んで検査し、`microsoft/winget-pkgs` へ PR を 1 本出す（`tools/winget-pr.ps1`） |
| `crates-io.yml` | `publish` | `release.yml` の成功を待ち、`wintf`・`dola`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` を crates.io へ出す |

`STORE_SUBMIT` が `on` でないとき、`store` は提出せずに成功で終わり、走りの結果に `store: submission is off (the variable STORE_SUBMIT is not 'on')` と出ます。

提出と PR の結果は、走りの結果に次の 1 行で出ます。

| 行 | 意味 |
|---|---|
| `store: submitted {版}` | 提出した |
| `store: already in progress {版} ({状態})` | その版の提出が済んでいて、認定か公開の途中 |
| `store: already published {版}` | その版がストアに出ている |
| `winget: created {URL}` | PR を出した |
| `winget: exists {URL}` | その版の PR がもう在るので、出さなかった |
| `FAIL store-submit: {理由}`・`FAIL winget-pr: {理由}` | 失敗した |

`winget: exists` は、閉じた PR と、ほかの人が同じ名前の枝から出した PR でも出ます。URL を開いて、出した人が `ekicyou` かを確かめます。

### タグの前に行う確かめ

- `/release` は、版上げの前とタグを打つ前に、公開する 5 クレートがどれも crates.io に版を持つことを確かめます。欠けていれば止まります。`nicxlive-sys` と `nicxlive` の最初の版（0.0.1）の出し方は、[crates.io への公開の手順](crates-io-publish.md) の 8 節に在ります。
- `main` への PR では、`pr-check.yml` が動きます。仕事 `package` が x64 と arm64 の zip と MSIX を作れることを、仕事 `winget` がマニフェストの検査に通ることを確かめます。何も公開しません。失敗しても、PR のマージは止まりません。`.kiro/`・`.claude/`・`doc/`・`book/`・`README.md` だけを変えた PR では動きません。
- `release.yml` は、タグを打たずに手で起動できます（試しの走り）。zip と MSIX を作るところまで進み、Release は公開しません。終わると `store-winget.yml` の走りも一覧に載りますが、仕事は全部飛ばされます。

  ```powershell
  gh workflow run release.yml --repo ekicyou/areka --ref {枝}
  ```

## 3. 初回だけ手で行うこと

次の作業は、開発者が 1 度だけ行います。順番・開く画面・終わったことの確かめ方は、[チェックリスト](store/checklist.md) に在ります。

- `release.yml` に渡す Identity の値を、GitHub の Secrets と変数に入れる
- winget のフォークへ書き込むトークンを作り、Secrets に入れる
- ストアへの初回の提出を、Partner Center（ストアの開発者向けの管理画面）で行う
- 初回の公開の後に、提出に使う資格情報を Secrets に入れ、変数 `STORE_SUBMIT` を `on` にする

トークンと資格情報には期限が在ります。切れたら、チェックリストの手順で作り直します。

crates.io の側の初回の設定は、[crates.io への公開の手順](crates-io-publish.md) の 2 節に在ります。

## 4. 失敗したときの影響とやり直し方

どの失敗も、CI は自動ではやり直しません。二重の提出と二重の PR を防ぐためです。

### やり直しの 3 つのやり方

| やり方 | 使う場面 | 動く中身 |
|---|---|---|
| A. 失敗した仕事だけをやり直す | 通信の失敗のとき、Secrets を直したとき。最初の走りから 30 日以内 | 最初の走りと同じコミットのワークフローとスクリプト |
| B. `store-winget.yml` を手で起動する | `main` でスクリプトか雛形を直したとき、30 日を過ぎたとき、`STORE_SUBMIT` を `on` に変えた後に同じ版を提出するとき | 今の `main` のワークフローとスクリプト |
| C. 次の版で出す | タグのコミットに在る物を直すとき | 新しいタグのコミット |

A は、Actions の画面で走りを開き、「Re-run jobs」の「Re-run failed jobs」を押します。コマンドは、ワークフローで違います。`store-winget.yml` では `--failed` を付け、済んだ仕事を動かしません。

```powershell
gh run rerun {id} --failed --repo ekicyou/areka
```

`release.yml` は仕事が 1 つなので、走りを丸ごとやり直します。

```powershell
gh run rerun {id} --repo ekicyou/areka
```

`store-winget.yml` の走りの番号は、次で調べます。題（`displayTitle`）が `store-winget v{版}` の走りのうち、`conclusion` が `skipped` でない、いちばん新しい物です。

```powershell
gh run list --workflow store-winget.yml --limit 20 --json databaseId,displayTitle,status,conclusion,createdAt --repo ekicyou/areka
```

B のコマンドです。版に `v` を付けません。

```powershell
gh workflow run store-winget.yml -f version={版} --repo ekicyou/areka
```

B では `store` と `winget` の両方が動きます。済んでいる方は、`already` か `exists` の行を出して成功で終わるので、二重には出ません。`main` のほかの枝を選んで起動すると、仕事は全部飛ばされます。

### zip 版（`release.yml`）が失敗したとき

**影響: どこにも公開されません。** `store-winget.yml` の仕事は飛ばされ、`crates-io.yml` も何も出さずに失敗します。公開の途中で失敗したときは、段「後始末」が、その走りの作った Release を消します。

| 見え方 | やり直し方 |
|---|---|
| 段「zip を作る」に `missing MSIX identity settings: {名前}` | 出た名前の Secrets か変数を設定して、A |
| 段「提出用のファイルの確かめ」に `missing areka-{版}.msixupload` と `areka-localdev-` で始まる名前 | Identity に手元用の値が入っている。Secrets と変数をストア用の値に直して、A |
| 通信の失敗・時間切れ・取り消し | A |
| 段「既存の Release の検査」に `release for tag 'v{版}' already exists` | その版の Release が在る。公開済みなら、やり直さない。段「後始末」が `a release for tag 'v{版}' may remain` と出して消し残した物なら、GitHub の Releases の画面で消して、A |
| 版の食い違い・見どころの不備・ビルドの失敗など、タグのコミットの直しが要る物 | `main` で直して C。どこにも出ていなければ、`procedure.md` の「タグの付け直し」も選べる |

`release.yml` をやり直して成功すると、`store-winget.yml` は自動で起きます。`crates-io.yml` は先に失敗して終わっているので、その走りもやり直します。

成功した `release.yml` の走りは、やり直さないでください。Release がもう在るので失敗し、走りの結果が「失敗」に変わります。その後は、成功した走りを探す `resolve` が止まるので、その版では B が使えなくなります。

### 版と走りを決める所（`resolve`）が失敗したとき

**影響: ストアと winget だけです。** 提出も PR も行われません。zip 版と crates.io には影響しません。

| 見え方 | やり直し方 |
|---|---|
| `tag … is not v followed by three numbers` | 手で起動したときの版の書き方の誤り。`v` を付けずに B |
| `cannot read the commit of tag …` | そのタグが在るかを確かめる。無ければ版を直して B。在れば通信の失敗なので A |
| `cannot read the release.yml run for tag …` | A |
| `no successful release.yml run was started by pushing tag …` | そのタグの `release.yml` の走りが成功していて、タグが今も同じコミットを指しているかを確かめる。失敗していれば、`release.yml` を先に成功させる |

### ストアへの提出（`store`）が失敗したとき

**影響: ストア版だけです。** ストアで公開済みの版は、そのまま残ります。

`store` が動いている間は、Partner Center で areka の申請を作ったり、直したり、消したりしないでください。提出の道具 `msstore` は、進行中の申請を確かめずに消して作り直します。`store-submit.ps1` は提出の前に進行中の申請が無いことを確かめますが、その確かめより後に作った申請は消えます。`store` が提出している申請を消すと、その提出は失敗します。

| 見え方 | やり直し方 |
|---|---|
| `missing values: {名前}` | 出た名前の Secrets を設定して、A |
| `the app has no published submission` | 初回の提出がまだ済んでいない。[チェックリスト](store/checklist.md) の手順で、開発者が提出する |
| `a pending submission (status {状態}) is not a submitted {版}` | 進行中の申請が在る。CI は触っていない。下の「進行中の申請が在るとき」に従う |
| `the published package version … is newer than …` | もっと新しい版がストアに出ている。その版は提出できないので、何もしない |
| `cannot read the published package version`・`msstore did not return the JSON of the …` | 製品 ID が正しいかを確かめ、違えば直して A。正しければ、ストアの返す形が変わったおそれがある。`main` で `tools/store-submit.ps1` を直して B |
| `msstore … exited with code …` | 後ろに出る文を読む。資格情報の誤りか期限切れなら、作り直して A。通信の失敗なら、そのまま A。提出の途中で切れて書きかけの申請が残っていれば、やり直しは `a pending submission` で止まる |
| `cannot download msstore` | A |
| `SHA256 of MSStoreCLI-win-x64.zip differs` | 取り寄せた `msstore` の中身が、決めた物と違う。資格情報はまだ渡していない。違う理由が分かるまで、やり直さない |
| `cannot download the artifact msixupload` | タグの push から 30 日以内なら A、30 日を過ぎて 90 日以内なら B。90 日を過ぎると成果物が消えていて、その版は提出できないので C |

`store` は、版が違っても 1 つずつ動きます。待っている `store` が在るときに次の `store` が待ちに入ると、先に待っていた方は取り消されます。取り消された版がいちばん新しい版なら、B でやり直します。古い版なら、やり直しません。

#### 進行中の申請が在るとき

`FAIL` の行に出た状態と、Partner Center で見た申請の中身から、次のどれかを行います。

- **前の版が、認定か公開の途中**（`CommitStarted`・`PreProcessing`・`Certification`・`PendingPublication`・`Publishing`・`Published`・`Release`）: 申請を消しません。前の版の公開が済んでから、A か B でやり直します。
- **書きかけの申請**（`PendingCommit`）: アプリの概要の画面で、申請のカードの「Delete submission」を押して消し、A か B でやり直します。開発者が書いた文が入っていれば、先に写しを取ります。
- **失敗した申請**（`CommitFailed`・`PreProcessingFailed`・`CertificationFailed`・`PublishFailed`・`ReleaseFailed`・`Canceled`）: 理由を読んで控えてから、書きかけの申請と同じ操作で消します。Partner Center で直して提出し直すことはしません。`store` が作った申請を Partner Center で書き換えると、誤りの状態になって先へ進めなくなることがあるからです（[公式の説明](https://learn.microsoft.com/windows/uwp/monetize/manage-app-submissions)）。申請を残すと、次の版の提出もここで止まります。消した後は、理由に合わせて次のどれかを行います。
  - **掲載情報など、申請の欄だけの直し**: 開発者が Partner Center で新しい申請を作り、欄を直し、パッケージをその版の `areka-{版}.msixupload` に入れ替えて提出します。ファイルは、`release.yml` のタグの走りの画面の「Artifacts」から `msixupload` を取り寄せます。タグの push から 90 日を過ぎるとファイルは消えています。そのときは、パッケージを入れ替えずに欄だけを直して提出し、公開が済んでから C。A と B では直りません。CI が作る申請は、最後に公開された申請の写しで、直す前の欄のままだからです。
  - **パッケージの直し**: `main` で直して C。
  - **直す物が無い**（ストアの側の一時的な失敗など）: A か B。提出の走りが成功で終わった後に認定で失敗したときは、失敗した仕事が無いので B。

手で提出した申請も、`store` は同じように読みます。その版の申請が認定か公開の途中なら `already in progress`、公開の後なら `already published` で、何もせずに成功で終わります。次の版の `store` は、手で提出した申請の公開が済むまで「前の版が、認定か公開の途中」と同じ所で止まり、済んだ後は提出します。

画面の操作は、公式の説明 [App submission controls for MSIX app](https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/app-submission-control) に在ります。

### winget の PR（`winget`）が失敗したとき

**影響: winget だけです。** 利用者が winget で入れられるのは、前の版のままです。

| 見え方 | やり直し方 |
|---|---|
| `missing values: WINGET_PKGS_TOKEN` | Secrets を設定して、A |
| `gh … exited with code …` に `401` | トークンの期限切れか取り消し。作り直して Secrets を入れ替え、A |
| `Windows App Runtime version mismatch` | `main` で `dist/winget/Areka.Areka.Portable.installer.yaml` の `MinimumVersion` を、`areka requires` の後ろに出た版に直して B |
| `winget validate exited with code …`・`marks left in the manifest` | `main` で `dist/winget/` の雛形を直して B |
| `no PR was made; delete the branch …` | フォーク `ekicyou/winget-pkgs` の画面で「Sync fork」を押して `master` を上流に合わせ、枝 `Areka.Areka.Portable-{版}` を消して、A |
| 通信の失敗 | A。枝やコミットを作った後に切れたときも、続きから進む |

マニフェストが検査に通るかは、手元でも確かめられます。外へは何も書き込みません。Windows App Runtime の版は、タグのコミットでなく、手元の `HEAD` の areka が要る版と比べます。

```powershell
pwsh -NoProfile -File C:\home\maz\git\areka\tools\winget-pr.ps1 -DryRun -Version {版}
```

その版の PR が閉じられているときと、ほかの人の PR が在るときは、やり直しても `winget: exists` で終わり、新しい PR は出ません。閉じた PR は、GitHub の画面で開き直せるかを見ます。

### crates.io への公開（`crates-io.yml`）が失敗したとき

**影響: crates.io だけです。** 一部のライブラリだけが先に出ていることがあります。やり直し方は、[crates.io への公開の手順](crates-io-publish.md) の 5 節に在ります。

## 5. Secrets と変数の名前

どれも、GitHub のリポジトリの「Settings」→「Secrets and variables」→「Actions」に置きます。値は、この文書にもほかのファイルにも書きません。入れる値と更新のしかたは、[チェックリスト](store/checklist.md) に在ります。

| 名前 | 種類 | 中身 | 読む段 | 無いとき |
|---|---|---|---|---|
| `MSIX_IDENTITY_NAME` | Secret | パッケージの名前（`Package/Identity/Name`） | `release.yml` の「zip を作る」 | タグの走りが失敗し、何も公開されない |
| `MSIX_IDENTITY_PUBLISHER` | Secret | 発行者（`Package/Identity/Publisher`） | 同じ | 同じ |
| `MSIX_PUBLISHER_DISPLAY_NAME` | 変数 | 発行者の表示名（`Package/Properties/PublisherDisplayName`） | 同じ | 同じ |
| `WINGET_PKGS_TOKEN` | Secret | winget のフォークへ書き込むトークン | `store-winget.yml` の「winget の PR を出す」 | winget の PR だけが失敗する |
| `PARTNER_CENTER_TENANT_ID` | Secret | Entra ID のテナントの ID | `store-winget.yml` の「ストアへ提出する」 | `STORE_SUBMIT` が `on` なら、ストアへの提出だけが失敗する |
| `PARTNER_CENTER_SELLER_ID` | Secret | 販売者の番号 | 同じ | 同じ |
| `PARTNER_CENTER_CLIENT_ID` | Secret | Entra ID のアプリの ID | 同じ | 同じ |
| `PARTNER_CENTER_CLIENT_SECRET` | Secret | そのアプリの秘密の値 | 同じ | 同じ |
| `STORE_PRODUCT_ID` | Secret | ストアの製品 ID | 同じ | 同じ |
| `STORE_SUBMIT` | 変数 | `on` のときだけ提出する。`ON` など、ほかの値では提出しない | `store-winget.yml` の「提出の変数を読む」 | 提出せずに成功で終わる |

試しの走りは、`MSIX_` の 3 つが全部無くても進み、手元用の MSIX を作ります。1 つか 2 つだけが在ると失敗します。

`crates-io.yml` は、Secrets も変数も使いません。

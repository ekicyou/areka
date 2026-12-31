# crates.io への公開の手順

リリースのたびに、汎用のライブラリ `wintf`・`dola`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` の 5 つを、リリースと同じ版で crates.io へ出す。ふだんは GitHub Actions の公開の段（`.github/workflows/crates-io.yml`）が自動で出すので、開発者がすることは、クレートごとに一度だけの Trusted Publishing の設定と、止まったときのやり直しだけである。

crates.io に一度出した版は、消すことも差し替えることもできない（できるのは取り下げ＝yank だけ）。公開の段も本書の手順も、上げる前に確かめて止まる形にしてある。

## 1. 何を出すか

- 出すのは `wintf`（Windows の窓・描画・縦書きの土台）、`dola`（宣言的なアニメーションの記述と再生）、`wintf-winmsg-executor`（`wintf` の土台＝メッセージループ・窓の生成・UI スレッドの async）、`nicxlive-sys`（nijilive の puppet の実行系 nicxlive の束縛と、同梱の C++ のビルド）、`nicxlive`（`nicxlive-sys` の安全な API）の 5 つだけ。どれも areka の外でも使える汎用のライブラリである。`nicxlive-sys` と `nicxlive` の最初の版だけは、名前を確保するための 0.0.1 とし、公開の段ではなく開発者が手元から出す（8 節）。その次のリリースから、ほかの 3 つと同じ版で公開の段が出す。
- `wintf-winmsg-executor` は areka の木の `crates/wintf-winmsg-executor/` に在る。元は別のリポジトリ（`ekicyou/wintf-winmsg-executor`）で出していたクレートを、areka の木へ写した物である。
- crates.io の `wintf-winmsg-executor` の版は、元のリポジトリから出した 0.0.5 が最後で、areka の木へ写した後の最初のリリースで、0.0.5 からリリースの版へ飛ぶ（間の版は出さない）。
- `wintf` は `dola` と `wintf-winmsg-executor` に依存するので、出す順は `dola` と `wintf-winmsg-executor` の後に `wintf`。順番は cargo が決めるので、手で並べない。`nicxlive` も `nicxlive-sys` に依存し、同じく cargo が順を決める。
- ほかのクレート（`areka` 本体と部品）は出さない。各クレートの `Cargo.toml` に `publish = false # 理由` の行がある。crates.io の `areka` は名前の確保（0.0.1）だけで、利用者は配布の zip で入れる。
- 何を出すかの決め方と、新しいクレートを足すときの決めごとは `.kiro/steering/tech.md` の「crates.io への公開」の節に在る。

## 2. Trusted Publishing の設定

Trusted Publishing は、GitHub Actions から、長く使える鍵を置かずに crates.io へ出す仕組みである。公開の段はこれだけで認証する。

`wintf`・`dola` の設定は、初回のリリースのタグ `v0.0.2` より前に済んでいる。

**`wintf-winmsg-executor` の設定は、areka の木へ写す変更が `main` に入った後の最初のリリースのタグより前に済ませる必要がある。** 2026-11-14 に済んだ。crates.io に既に版（0.0.5）が在ったので、最初の版を手元から出す手順は要らなかった。済んでいないと、公開の段は途中で止まりうる（5 節）。出すクレートのどれにも設定が無いと、段「鍵」で止まる（何も上がらない）。

**`nicxlive-sys`・`nicxlive` の設定は、最初の版 0.0.1 を出した後（8 節）、次のリリースのタグより前に済ませる。** crates.io に 1 つも版が無いクレートには設定できない。

crates.io に持ち主のアカウントでログインし、設定の済んでいないクレート（最初の版 0.0.1 を出した直後の `nicxlive-sys` と `nicxlive`、新しく足したクレート）で次を行う。

1. クレートの頁の **Settings** を開き、**Trusted Publishing** の欄で追加を選ぶ。
2. 発行元に **GitHub** を選び、次のとおり入れる。

   | 欄 | 入れる値 |
   |---|---|
   | Repository owner | `ekicyou` |
   | Repository name | `areka` |
   | Workflow filename | `crates-io.yml` |
   | Environment name (optional) | 空のまま |

3. **Require trusted publishing for all new versions** にチェックを入れる。
4. 保存し、一覧に 1 行増えたことを確かめる。

チェックを入れると、そのクレートの新しい版は Trusted Publishing からしか出せなくなる（API の鍵での `cargo publish` は断られる）。GitHub の外から出す予定は無いので、出すクレートの全部で入れる（`wintf`・`dola`・`wintf-winmsg-executor` は 2026-11-14 に設定済み）。

environment を空にするのは、公開の段が GitHub の environment（人の承認を挟む仕組み）を使わないためである。workflow のファイル名を変えたら、この設定も直す。

## 3. いつもの流れ

1. 版を上げる PR を squash マージし、`v{版}` のタグを打って push する。
2. タグの push で、Release を作る workflow（`release.yml`）と公開の段（`crates-io.yml`）が同時に動き出す。`release.yml` は公開の段を呼ばない。公開の段がタグの push を自分で受ける。
3. `release.yml` が、組み立て・zip・GitHub Release の公開を行う。その間、公開の段は段「release を待つ」で、同じタグの `release.yml` の回が緑で終わるのを待つ（30 秒ごとに見て、最長 120 分）。
4. 公開の段が、次の段を上から順に行う。どれかが失敗したら、そこから先は「記録」以外を飛ばす。

| 段 | すること |
|---|---|
| 版の形 | タグが `v` と数字 3 つの形か（手で起動したときは、入力 `version` が数字 3 つの形か）確かめる |
| release を待つ | タグの push のときだけ。同じタグの `release.yml` の回が緑で終わるのを待つ。赤で終わった・120 分で緑にならない・`release.yml` が無いときは、何も上げずに止まる |
| 取り出し | タグ `v{版}` のコミットを取り出す |
| Release の確認 | その版の GitHub Release が在って、下書きでないことを確かめる（Release より先に crates.io へ出さない） |
| 道具 | Rust を最新の安定版にする |
| 公開前の確認 | `tools/crates-io.ps1 -Verify -Version {版}`（組み立てまで確かめる。ワークスペースの版が入力と違えば止まる）。`nicxlive-sys` は同梱の C++ をビルドするので、段の機械（`windows-latest`）に C++ のコンパイラ（Visual Studio の C++ の道具）が要る。制限は 60 分、ジョブ全体は 210 分 |
| 残りの判定 | `tools/crates-io.ps1 -Pending -Version {版}` で、その版がまだ crates.io に無いクレートを求める |
| 鍵 | 残りが在るときだけ、Trusted Publishing で短命の鍵を受け取る |
| 公開 | 残りが在るときだけ、残りのクレートを `cargo publish` で出す |
| 記録 | 必ず走る。5 クレートのそれぞれが crates.io に在るか無いかを実行の要約に書き、残りが 0 でなければ失敗にする |

開発者は見守るだけでよい。終わったら次の節で確かめる。

`release.yml` が main に無い間（Release を作る workflow ができる前）は、タグの push で `release` の回が始まらないので、段「release を待つ」が 120 分待ってから `not started yet`（まだ始まっていない）と示して止まる（何も上げていない。`release.yml` が GitHub に一度も登録されていなければ `release.yml ... is not in the repository`（`release.yml` が無い）ですぐ止まる）。そのときは Release を手で公開してから、5 節の「Run workflow」で版を渡して起動する。

## 4. 出たことを確かめる

その版のコミット（タグ `v{版}` のコミット、または次の版上げまでの `main`）で、残りの判定を手元で走らせる。

```powershell
$left = pwsh -NoProfile -File tools/crates-io.ps1 -Pending -Version 0.0.2
"exit code $LASTEXITCODE, left: $left"
```

- 画面に `present dola 0.0.2`・`present wintf 0.0.2`・`present wintf-winmsg-executor 0.0.2`・`present nicxlive-sys 0.0.2`・`present nicxlive 0.0.2` が出て、終了コードが 0、残りが空なら、5 クレートともその版で出ている。
- `OK check 'version'` や `present`・`absent` の行は人が読むための行で、標準エラーに出る。標準出力（`$left`）には、まだ出ていないクレートの名前だけが 1 行ずつ出る。
- ワークスペースの版が `-Version` と違うときは、索引を読む前に二つの版を示して失敗する。違うコミットに居るので、その版のコミットへ移ってから走らせる。
- 公開の段の実行の要約（段「記録」が書く）でも、5 クレートの `present`・`absent` を見られる。

上げた直後は、crates.io の索引への反映が少し遅れることがある。`absent` と出たら、時間を置いてもう一度走らせる。

## 5. 止まったときのやり直し

公開の段は、同じ版で何度起動し直してもよい。既に出たクレートは段「残りの判定」が飛ばすので、残りだけを出して終わる。残りが 0 なら、何も上げずに緑で終わる。

起動し直しは、GitHub の Actions の画面のボタンだけでできる。コマンドの行は要らない。

- **その回を走らせ直す（Re-run）**: Actions の画面で止まった `crates-io` の回を開き、「Re-run jobs」→「Re-run all jobs」を押す。同じタグ・同じ workflow のファイルで、最初の段から走る。
- **版を渡して起動する（Run workflow）**: Actions の画面の左の一覧で `crates-io` を選び、「Run workflow」を押す。「Use workflow from」は `main` のまま、「出す版」に `v` を付けない版（例 `0.0.2`）を入れて、緑の「Run workflow」を押す。この回は `main` の workflow のファイルで動き、段「release を待つ」は飛ばす（代わりに段「Release の確認」が、その版の Release が公開されていることを確かめる）。

コマンドの行から起動したいときは `gh workflow run crates-io.yml -f version=0.0.2` でも「Run workflow」と同じになる（使わなくてよい）。

どこで止まったかは、GitHub の Actions の画面で、その回の段ごとの結果と実行の要約を見る。止まり方ごとに、次のとおり切り分ける。

- **release が赤で止まった**（段「release を待つ」が `release for v0.0.2 finished with failure` などと示す）: 何も上がっていない。先に release を緑にする。緑になったら、止まった `crates-io` の回を「Re-run」する（段「release を待つ」がすぐ緑を読んで先へ進む）。「Run workflow」で同じ版を渡してもよい。release をその版でやり直さずに次の版で出すなら、この回は止まったままでよい。
- **120 分待っても release が緑にならない**: release の回が終わるのを待ち、緑で終わったら、止まった `crates-io` の回を「Re-run」する。
- **`release` の回が始まらない・`release.yml` が無い**: 3 節の末尾に従う。
- **workflow のファイルの誤り**（段の書き方・権限・入力の扱いなど）: タグの push で動いた回と、その回の「Re-run」は、**タグのコミットに在る** workflow のファイルで動く。`main` で直しても「Re-run」には効かない。`main` で直してから、「Run workflow」（`main` から）で同じ版を渡す。
- **`tools/crates-io.ps1` の誤り**: スクリプトは、取り出したタグのコミットの物が使われる。`main` で直しても、その版の起動し直しには効かない。その版は 6 節の予備の手順で出す。直したスクリプトは次の版から効く。ただし予備の手順でも、タグのコミットの同じスクリプト（`-Verify`・`-Pending`）を手元で走らせる。誤りが手元でも再現するなら、その版は予備の手順でも出せない。その場合は `main` で直して次の版で出す。
- **「公開」が緑で「記録」だけが赤**: 上げた直後で、crates.io の索引への反映を待っている。時間を置いて 4 節の確かめ方を手元で走らせるか、その回を「Re-run」する（何も上げずに緑で終わる）。
- **`nicxlive-sys` か `nicxlive` に 1 つも版が無いまま回った**（段「残りの判定」が `nicxlive-sys has no version on crates.io yet` などと示す）: 何も上がっていない（ほかの 3 クレートも上がらない）。8 節で最初の版 0.0.1 を出し、2 節の設定を済ませてから、その回を「Re-run」するか「Run workflow」で同じ版を渡す。
- **あるクレートの Trusted Publishing が無いまま回った**: 段「鍵」は通る（ほかのクレートの設定で鍵が出る）が、その鍵は設定の無いクレートには効かない。段「公開」で、先の順のクレートを上げた後に、設定の無いクレートが断られて止まりうる（一部だけ上がった状態。先の順のクレートが既に出たやり直しの回なら、何も上がらない）。2 節の設定をそのクレートに足してから、その回を「Re-run」するか、「Run workflow」で同じ版を渡す（既に出たクレートは段「残りの判定」が飛ばす）。
- **Release が無い・下書き**: Release を公開してから、その回を「Re-run」する（または「Run workflow」で同じ版）。
- **公開前の確認が赤**: 赤の理由で分ける。
  - 通信などの一時的な失敗（crates.io の索引を読めないなど）: 時間を置いて、その回を「Re-run」する。
  - タグのコミットのコードや設定の誤り（クレートが包めない・組み立てに失敗する・版が合わないなど）: そのコミットのままでは出せない。`main` で直し、次の版で出す。
  - スクリプトそのものの誤り: 直上の「`tools/crates-io.ps1` の誤り」に従う。

版を上げる手順に在る「赤なら同じ版で再実行しない」という決めごとは、Release を作る `release.yml` の話である。公開の段には当てはまらない。公開の段は同じ版で何度起動し直してもよい。

## 6. 予備の手順

公開の段が使えないとき（Trusted Publishing の不具合、スクリプトの誤りで同じ版をやり直せないときなど）に、手元の cargo から出す。公開する一覧に新しいクレートを足し、そのクレートが crates.io に 1 つも版を持たないとき（段「残りの判定」がその旨を示して止まる）も、この手順で最初の版を出し、続けて 2 節の設定をそのクレートにも行う。ただし `nicxlive-sys` と `nicxlive` の最初の版は、タグのコミットではなく `main` の先頭から 0.0.1 として出すので、8 節に従う。

### 必達

次のすべてを満たしてから鍵を作る。

0. 出すクレートの頁の **Settings** の **Trusted Publishing** の欄で、**Require trusted publishing for all new versions** のチェックを外してある（2 節で入れているので、外さないと鍵での公開は断られる）。出し終えたら、手順 6 の後に入れ直す。

1. 作業木がきれいで、タグ `v{版}` のコミットに居る（`git switch --detach v0.0.2` で移り、`git status --porcelain` が何も出さない）。cargo は汚れた作業木からの公開を断る。
2. 全体テストが緑。

   ```powershell
   pwsh -NoProfile -File tools/test-all.ps1
   ```

3. 組み立てまでの公開前の確認が緑。

   ```powershell
   pwsh -NoProfile -File tools/crates-io.ps1 -Verify -Version 0.0.2
   ```

### 手順

1. まだ出ていないクレートを求める（4 節と同じ）。

   ```powershell
   $left = pwsh -NoProfile -File tools/crates-io.ps1 -Pending -Version 0.0.2
   "exit code $LASTEXITCODE, left: $left"
   ```

   - 終了コードが 0 で残りが空なら、出す物は無い。ここで終わる。
   - 終了コードが 0 で残りが在るなら、残りの名前が出す物である。
   - 終了コードが 0 でなければ、画面の `FAIL` の行を読む。
     - 新しく足したクレートが `has no version on crates.io yet`（crates.io に 1 つも版が無い）と示されたなら、そのクレートも出す物に加え、手順 4 の `-p` に足す。判定はそこで止まるので、公開する一覧のうち `present` と出なかったクレートはすべて出す物にする。
     - それ以外の失敗（索引を読めない・版が違うなど）なら、ここで止まり、原因を直してから 1 からやり直す。
2. crates.io の **Account Settings** の **API Tokens** で、新しい鍵を作る。
   - 期限を切る（その日のうちに切れる短さ）。
   - 対象のクレートを、出すクレート（公開する一覧。新しく足すクレートがあればその名前も含める）に絞る。
   - できることは、既に在るクレートの新しい版を出すこと（publish-update）だけにする。新しいクレートの最初の版を出すときだけ、新しいクレートを出すこと（publish-new）も付ける。
3. 鍵を手元の cargo に渡す。

   ```powershell
   cargo login
   ```

   鍵は、cargo に聞かれてから貼る。`cargo login` の後ろに鍵を書かない（コマンドの履歴に残る）。
4. 1 で決めた出す物だけを出す。順番は cargo が決める。

   ```powershell
   cargo publish --locked -p dola -p wintf -p wintf-winmsg-executor -p nicxlive-sys -p nicxlive
   ```

   出す物の数だけ `-p` を並べる（1 つだけならその 1 つだけ。新しいクレートがあればその `-p` も足す）。cargo が `crate {名前}@{版} already exists` で断ったときは、何も上がっていない。その `-p` を外して出し直す。
5. 鍵を手元から消す。

   ```powershell
   cargo logout
   ```

6. crates.io の **API Tokens** で、作った鍵を取り消す（Revoke）。
7. 4 節の確かめ方で、5 クレートとも `present` になったことを確かめる。

鍵は、開発者の手元の cargo の設定にだけ置く。リポジトリにも、GitHub の秘密の置き場（Secrets）にも置かない。

## 7. してはいけない操作

リポジトリの接続先の URL や認証の情報は、画面にもログにも印字しない。接続先の URL には認証の情報が含まれていることがある。次の操作は、この手順のどこでも行わない。

- `git remote -v`
- `git config --get remote.origin.url`
- `.git/config` の中身の表示
- cargo の認証のファイル（`credentials.toml`）の中身の表示
- `cargo login` の後ろに鍵を書くこと、鍵を環境変数に入れて表示すること
- crates.io の鍵を、リポジトリのファイルや GitHub の秘密の置き場（Secrets）に置くこと

## 8. `nicxlive-sys` と `nicxlive` の最初の版 0.0.1 を出す

crates.io に 1 つも版が無いクレートは Trusted Publishing を設定できないので、最初の版は開発者が手元から出す。2 クレートが `main` に入った後、次のリリースの前に行う。

最初の版は 0.0.1 とする。名前を確保するための版だが、中身は空ではなく、`main` の先頭に在る物をそのまま出す。次のリリースからは、公開の段がワークスペースの版で出す。

出さないまま次のリリースを打つと、公開の段は段「残りの判定」で止まり、その回はほかの 3 クレートも上がらない。`/release` はタグを打つ前にこれを確かめて止まる。

2 クレートの版は、ふだんはワークスペースの版と同じである。手順 2 で手元のファイルだけを 0.0.1 に書き換え、出した後の手順 6 で元に戻す。書き換えはコミットしない。途中でやめるときも手順 6・7・10 を行う。コマンドはどれも、リポジトリの根の PowerShell 7（`pwsh`）で走らせる。

1. `main` の先頭に移る。2 つの `git status` がどちらも何も出さないことを確かめる。2 つ目は、git が無視するファイルを探す。2 クレートのフォルダに在ると、crates.io へ出す包みに入りうる。

   ```powershell
   git fetch --quiet origin main
   git switch --detach origin/main
   git status --porcelain
   git status --porcelain --ignored crates/nicxlive-sys crates/nicxlive
   ```

2. 2 クレートの版と、根の `Cargo.toml` の `nicxlive-sys` の行を 0.0.1 に書き換え、`Cargo.lock` を揃える。

   ```powershell
   foreach ($f in 'crates/nicxlive-sys/Cargo.toml', 'crates/nicxlive/Cargo.toml') { (Get-Content -Raw $f) -replace '(?m)^version\.workspace = true', 'version = "0.0.1"' | Set-Content -NoNewline $f }
   (Get-Content -Raw Cargo.toml) -replace '(?m)^(nicxlive-sys = \{ version = )"[^"]*"', '$1"=0.0.1"' | Set-Content -NoNewline Cargo.toml
   cargo update --workspace --offline
   git diff -U0
   ```

   差分が次の 5 行だけであることを確かめる。`cargo set-version` は版を下げられないので使わない。

   - `crates/nicxlive-sys/Cargo.toml` と `crates/nicxlive/Cargo.toml` の `version = "0.0.1"`
   - 根の `Cargo.toml` の `nicxlive-sys` の `version = "=0.0.1"`
   - `Cargo.lock` の `nicxlive-sys` と `nicxlive` の `version = "0.0.1"`

3. 手元に C++ のコンパイラ（Visual Studio の C++ の道具）が在る状態で、何も上げずに組み立てまで確かめる。2 クレートの C++ と Rust を建てるので、約 12 分かかる。手順 5 でも同じ組み立てがもう一度行われる。

   ```powershell
   cargo publish --dry-run --locked --allow-dirty -p nicxlive-sys@0.0.1 -p nicxlive@0.0.1
   ```

   `@0.0.1` は省かない。手順 2 の書き換えを忘れていると、付けてあれば cargo が何も上げずに止まるが、省くとワークスペースの版が上がり、二度と消せない。

   終わりに `Uploading nicxlive-sys v0.0.1` と `Uploading nicxlive v0.0.1` が出て、それぞれの後に `aborting upload due to dry run` が出れば緑である。`--allow-dirty` は、手順 2 の書き換えをコミットしていないために要る。`tools/crates-io.ps1 -Verify -Version` は、5 クレートの版が同じことを求めるので、ここでは使わない。
4. 鍵を用意する。
   - cargo が既に crates.io にログインしているなら、その鍵を使ってよく、新しい鍵は要らない。crates.io の **API Tokens** の頁で、その鍵が次の 3 つを満たすことを確かめる。
     - 期限が切れていない。
     - 新しいクレートを出すこと（publish-new）が付いている。
     - 対象のクレートを絞っているなら、`nicxlive-sys` と `nicxlive` の両方が入っている。
   - ログインしていないか、満たさないものが在るなら、6 節の手順 2 と 3 のとおりに、鍵を作って `cargo login` する。鍵の対象は `nicxlive-sys` と `nicxlive` に絞り、publish-new と、新しい版を出すこと（publish-update）を付ける。
5. 2 クレートを出す。順番は cargo が決める。

   ```powershell
   cargo publish --locked --allow-dirty -p nicxlive-sys@0.0.1 -p nicxlive@0.0.1
   ```

   `nicxlive-sys` だけが上がって止まったときは、原因を直してから、手順 2 の書き換えを残したまま `nicxlive` だけを出し直す。`nicxlive-sys` の 0.0.1 が見つからないと断られたら、索引への反映を少し待ってから、同じコマンドをもう一度走らせる。

   ```powershell
   cargo publish --locked --allow-dirty -p nicxlive@0.0.1
   ```

6. 書き換えた 4 つのファイルを元に戻す。`git status --porcelain` が何も出さないことを確かめる。

   ```powershell
   git restore -- Cargo.toml Cargo.lock crates/nicxlive-sys/Cargo.toml crates/nicxlive/Cargo.toml
   git status --porcelain
   ```

7. 鍵を片付ける。手順 4 で鍵を作ったなら、6 節の手順 5 と 6 のとおりに、`cargo logout` して鍵を取り消す。前から在った鍵を使ったなら、消すか期限まで残すかは持ち主が決める。
8. 2 節の Trusted Publishing の設定を、`nicxlive-sys` と `nicxlive` の両方に行う。
9. 2 クレートが crates.io に版を持つことを確かめる。

   ```powershell
   pwsh -NoProfile -File tools/crates-io.ps1 -Pending
   "exit code $LASTEXITCODE"
   ```

   終了コードが 0 ならよい。この時点では、ワークスペースの版がまだ出ていないので、`absent nicxlive-sys {ワークスペースの版}` と `absent nicxlive {ワークスペースの版}` と出るのが正しい。
10. 手順 1 の前に居たブランチへ戻る。

    ```powershell
    git switch -
    ```

    手順 1 の前からブランチに居なかった（detached HEAD だった）ときは `a branch is expected` と断られるので、`git switch --detach -` で戻る。元のブランチを既に消したときは `invalid reference` と断られる。その場合は、次に作業するブランチへ `git switch` で移る。

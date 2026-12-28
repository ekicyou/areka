# Brief: msix-store-release

> 起票: 2026-12-16。MSIX 版とストア公開の 4 本の 4 本目（CI・ストア申請・文書）。区分 A・版 v0.4.2。初回の zip 版と MSIX 版を `/release 0.4.2` で揃えて出す。

## Problem
MSIX 版をストアへ出す道と、ストアに載せるための材料が無い。リリースの流れも、zip 版の GitHub Releases と winget の更新が CI と手元のスキルに分かれていて、MSIX 版を足す場所が決まっていない。

## Current State
- `.github/workflows/release.yml`: `v*` のタグの push（と試しの `workflow_dispatch`）で、版の確かめ → `tools/package.ps1 -Arch all` → 検査 → `gh release create`（下書き）。`crates-io.yml` は同じ SHA の Release を待ってから crates.io へ出す。
- winget（`Areka.Areka.Portable`）の更新は CI でなく、`/release` のスキルが手元で行う（`.claude/skills/release/procedure.md` の 6.4・雛形は `dist/winget/`・fork `ekicyou/winget-pkgs` へ GraphQL でコミットして `microsoft/winget-pkgs` へ PR）。
- PR では CI が何も走らない（配布と公開の決め「きっかけはタグ」）。
- ストアの掲載情報・プライバシーポリシー・認定の注意書きは無い。README のインストール方法は winget の Portable 版だけ。
- ストアの決まり（Microsoft Learn・2026-12-16 調べ）:
  - CLI（`msstore publish`）で出せるのは公開済みのアプリの更新だけ。初回は Partner Center で手作業。
  - CLI には Entra ID のアプリ（Partner Center で Manager の役割）の Tenant ID・Client ID・Client Secret と Seller ID が要る。GitHub Action は `microsoft/microsoft-store-apppublisher`。
  - ストアが署名するので CI に証明書は要らない。
  - `runFullTrust` は制限付きの capability で、提出のときに理由を書く。`userNotificationListener` は一般の capability。
  - ストアの版は 1 つ目が 0 だと断られる、とページに書かれている（UWP の節。デスクトップの MSIX に当たるかは初回の提出で確かめる）。
  - 個人の開発者登録は無料。
  - `winget install -s msstore` は表示名の完全一致でも引けるが、製品 ID で引くのが確実。

## Desired Outcome
- タグの push で、次が CI で走る:
  - zip 版を GitHub Releases に出す（今のまま）。
  - `.msixupload` を作り（`msix-package-build` のスクリプト）、`msstore publish` でストアへ出す。リポジトリの変数で止めておけ、初回の公開が済むまでは止めておく。
  - winget（Portable 版）の更新の PR を出す（`/release` のスキルの 6.4 から移す）。
- PR では、zip と MSIX のビルドが通るかだけを確かめる（公開も提出もしない）。
- `/release` のスキルの手順を新しい流れに合わせて直す（6.4 をやめ、CI の結果を見る段にする）。
- ストア申請の材料が `dist/` か `doc/` にある:
  - 掲載情報（日本語・英語・アプリ名 `areka`）。
  - プライバシーポリシー（通知の内容を外部へ送らず保存しないこと・その他に集めるもの・公開の URL で読めること）。
  - 認定の注意書き（`runFullTrust` が要る理由・`userNotificationListener` を使う理由・審査の人が動きを確かめる手順）。
- 文書:
  - パッケージ化の手順（`msix-package-build` の文書を参照）。
  - リリースの流れの全体（タグ → zip・MSIX・winget → 初回だけの手作業）。
  - README のインストール方法: `winget install -e --name areka -s msstore` と `winget install -e --id Areka.Areka.Portable`、両者の違い（自動の更新・保存先・アンインストールで記憶が消えるか・通知のイベントの拾い方）。製品 ID が決まったら `--id <製品 ID> -s msstore` を足す。
- 開発者の手で行う作業がチェックリストで示され、その手前で止まる。

## Approach
`release.yml` に MSIX の段とストアへの提出の段（変数で止める）と winget の段を足し、PR 用のワークフローを別に足す。winget の段は今のスキルの手順（雛形の埋め込み・`winget validate`・fork へのコミット・PR）を CI に写す。ストアの提出は `msstore` の CLI か公式の Action を使い、資格情報は GitHub Secrets から読む。

決めたこと:
- **winget の更新は CI へ移す**。fork へ書き込める PAT を Secrets に入れる。
- **ストアへの提出は変数で止めておける**。初回の公開が済んでから開ける。
- **PR ではビルドの確かめだけ**（「きっかけはタグ」の決めは公開と提出について残る）。
- **初回のリリースは `/release 0.4.2`**（zip 版と MSIX 版を揃えて出す）。ストアの版は本命 `0.4.2.0`、断られたら `1.4.2.0`（`msix-package-build` の版の変換）。

採らなかった案:
- **0.4.0 の MSIX を後から作る**: タグ `v0.4.0` の中身にこの 4 本のアプリ側の直しが入らず、版と中身が食い違う。
- **0.3.9 で出す**: 公開済みの zip 0.4.0 より版が下がって紛らわしく、得るものが無い。
- **winget-pkgs に MSIX 版を登録する**: ストア版は winget の msstore のソースから入れてもらう。

## Scope
- **In**: `release.yml` の MSIX・ストア・winget の段・PR のビルドの確かめのワークフロー・`/release` のスキル（`SKILL.md`・`procedure.md`）の直し・掲載情報（ja・en）・プライバシーポリシー（置き場と公開の URL）・認定の注意書き・`doc/` のリリースの流れとパッケージ化の手順の参照・`README.md` と `dist/README.txt` のインストール方法・`.kiro/steering/roadmap.md` の配布と公開の決めの更新・開発者の手の作業のチェックリスト。
- **Out**: 包みを作るスクリプト（`msix-package-build`）・アプリ側（`msix-app-identity`・`msix-notification-listener`）・コード署名（`release-code-signing`）・winget-pkgs への MSIX の登録・ストアの有料の機能。

## Boundary Candidates
- タグのワークフロー（MSIX・ストア・winget の段）。
- PR のワークフロー。
- `/release` のスキルの手順。
- ストア申請の文（掲載情報・プライバシーポリシー・認定の注意書き）。
- 利用者向けの文書（README・`dist/README.txt`・`doc/`）。

## Out of Boundary
- MSIX のマニフェストと包み。
- アプリのコード。

## Upstream / Downstream
- **Upstream**: `msix-package-build`（CI が呼ぶスクリプト）・`msix-app-identity`・`msix-notification-listener`（申請の文と README が書く動き）。✅ `release-ci-workflow`・✅ `winget-manifest-submission`・✅ `release-cycle`。
- **Downstream**: `/release 0.4.2`。製品 ID が決まった後の README の追記。

## Existing Spec Touchpoints
- **Extends**: 完了 `release-ci-workflow`（`release.yml`）・完了 `winget-manifest-submission`（winget の更新の置き場を CI へ）・`/release` のスキル。
- **Adjacent**: `release-code-signing`・`user-manual-book`（説明書のインストールの章と食い違わないように）。

## Constraints
- 開発者の手で行う作業（この spec はその手前で止まり、チェックリストで示す）:
  - Partner Center: 開発者登録・アプリ名「areka」の予約・Identity の値（Name・Publisher・PublisherDisplayName）と製品 ID の取得・初回の提出（`.msixupload` を上げ、版 `0.4.2.0` が通るかを見る・`runFullTrust` の理由と認定の注意書きを書く・掲載情報とプライバシーポリシーの URL を入れる）。
  - Entra ID: アプリの登録と Partner Center での Manager の役割・Tenant ID・Client ID・Client Secret・Seller ID。
  - GitHub Secrets と変数: 上の 4 つ・winget の fork へ書き込める PAT・ストアへの提出を開ける変数。
- 開発者アカウントは 2027-03-23 までにアプリを 1 本公開する必要がある（Microsoft の認定チームの通知）。初回の提出の手順は、この日付に間に合う日取りで開発者に示せる形にする。
- 秘密の値はリポジトリにもログにも出さない。
- PR のワークフローは Rust のビルドに時間が掛かる＝並びと手間の見積もりを設計の段で示す。

## 2026-12-25 `msix-package-build` からの申し送り

- MSIX の Application は `areka.exe` の 1 つ。初回の提出の手順は、この形で書く。
- WACK で `PASS` でない項目は「ブロック済みの実行可能ファイル」（任意）だけで、全体は `PASS`。認定の注意書きで触れるかを要件の段で決める。
- 記録: `completed/msix-single-application` の `verification/real-machine.md` 5。
- 先頭が 0 の版は、Partner Center の下書きに受け付けられた（結果は、下の「ストアの下書きの試しと、開発者登録の今の状態」）。`tools/msix-common.ps1` の `ConvertTo-MsixVersion` は直さない。認定で断られたときだけ、`doc/msix-packaging.md` 7 章のとおりに直す。
- CI からの呼び方と拾う名前は、`msix-package-build` の `design.md`「CI への約束」。名前が `areka-localdev-` で始まる物は提出しない。
- Identity の値は引数で渡す。空の引数は終了コード 3 で止まる。環境変数だけで渡すと、3 つとも空のときに手元用の物ができて、終了コード 0 になる。
- `makepri` の出力に Identity の Name が出る。CI の記録に出したくなければマスクする。
- まだ通していないので、次に本物を作るときに通す: `doc/msix-packaging.md` 5 章のとおりに取り寄せたフォルダを渡す `install` と `sandbox`、`MaxVersionTested` が `10.0.26300.0` の物の導入と起動、ストア用の値で作った物と束の WACK。arm64 の物は、入れたことも起こしたことも無い（`research.md` 11.7）。
- `頬差分.pdn` と `online.pdn`（同梱のシェルに入っている絵の元の書類）が入ったままで、下書きに受け付けられた。認定で断られたら `tools/msix-common.ps1` の `$MSIX_EXCLUDE` に足し、入れないファイルが増えることを開発者に知らせる。

## ストアの下書きの試しと、開発者登録の今の状態

- **下書きの試しは済み**（2026-12-27）。main `10763f60f` からストア用の Identity で作った `areka-0.4.1.msixupload`（35.7 MB・x64 と arm64）を、下書きのパッケージの画面に上げた。提出はしていない。
  - 先頭が 0 の版: 受け付けられた。`v0.4.1.0` と表示され、エラーは無い。初回の版は `0.4.2.0` のまま進める。
  - `.pdn`: 指摘は無い。
  - 警告は 1 件だけ: `runFullTrust` は制限付きの capability なので、使うには承認が要る。`userNotificationListener` への警告は無い。
  - 画面の capability の一覧には、こちらのマニフェストに無い `Microsoft.storeFilter.core.notSupported_8wekyb3d8bbwe` も出る。意味は確かめていない。
  - 包みを消せるか: 「Remove」の後に「Save」を押すと消える。開き直して、消えたことを確かめた。
  - まだ分からないこと: 認定を通るか。使った版の番号に影響が残るか（同じ版を上げ直していない。初回の版とは番号が違う）。
- **下書きは残してある**。パッケージは空で、ほかの欄は未記入。初回の提出はこの下書き（「申請 1」）から続ける。
- **要件に入れること**: 申請の文に `runFullTrust` が要る理由を書く。
- **済んでいること**: 開発者登録・アプリ開発者契約の承諾・アプリ名「areka」の予約・発行元名を `ekicyou` にすること。開発者の手の作業のチェックリストからは外す。
- **Identity の値と製品 ID**: Partner Center の「製品管理」の「製品 ID」で見る。Identity の値はこのリポジトリに書かない。
- **日付**: 名前の予約は、2027-03-24 ごろまでに提出しないと無効になる。
- **契約から来る条件**: プライバシーポリシーへのリンクは、ストアの掲載情報のほかに、アプリの中などの見える所にも要る。areka のライセンスも添える。添えなければ、Microsoft の標準の条件が当たる。

## 申し送り（`msix-app-identity` より・2026-12-26 着地）

- `dist/README.txt` と `book/src/usage-folders.md` は、MSIX 版の記憶の場所を「`%LOCALAPPDATA%\Packages` の中の、名前に `areka` を含むフォルダ」と案内している。手元用の名前（`areka.LocalDev`）から見込んで書いた。ストアの正式な名前に `areka` が入るかを確かめ、違えば 2 つとも直す。 → 確かめた。正式な名前に `areka` が入っているので、2 つとも直さなくてよい。
- 実機で分かったこと: 版を上げても、記憶と別名と Claude Desktop の設定は使える。アンインストールと Windows の「リセット」では、記憶も入れたゴーストも消える。README の違いの表に使える。
- パッケージ版でない Claude Desktop から別名で中継を起こせるかは、測っていない。
- 出どころ: `completed/msix-app-identity/verification/real-machine.md`。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: `msix-single-application` が着地し、Application は `areka.exe` の 1 つになった。MSIX 版の中継は `areka.exe --mcp-bridge` で、`areka-mcp-bridge.exe` は MSIX に入らない（zip 版と winget 版には残る）。README の違いの表に、この違いも書ける。
- 前提の変化: 下書きの試しが済み、版は `0.4.2.0` のまま進める。「ストアの版は 1 つ目が 0 だと断られる」の確かめと、`.pdn` の心配は、認定で断られたときだけの話になった。
- **新しい議題**: 契約により、プライバシーポリシーへのリンクが、アプリの中などの見える所にも要る。`dist/README.txt`（`--help` で開く説明書）に書けば Rust は触らない。バージョン情報の窓に出すなら `crates/areka/src/menu/version_info.rs` を触る。
- 今も成り立つこと: `release.yml` は `package.ps1 -Arch all` を呼んでいる。`-Msix` と Identity の 3 つの引数を足せば、zip と `.msixupload` が 1 回でできる。winget の手順 6.4 の、`MinimumVersion` と `REQUIRED_RUNTIME` を突き合わせる判定も、CI へ一緒に移す。
- 古くなった記述: 「PR では CI が何も走らない」は違う（`manual.yml` がマニュアルを検査する。Rust のビルドを確かめるワークフローは無い）。「In」の「`dist/README.txt` のインストール方法」は `book/src/install.md` に読み替える。
- 触るファイル: `.github/workflows/release.yml`（383）と PR 用の新しいワークフロー・`.claude/skills/release/SKILL.md`（47）と `procedure.md`（523）・`dist/winget/`・ストア申請の文（新規）・`README.md`（145）・`dist/README.txt`（244）・`book/src/install.md`（343。「どちらで入れるか」の表にストア版の列を足す）・`doc/msix-packaging.md`（403）と `doc/` のリリースの流れ（新しい文書なら `doc/README.md` の表も）・`roadmap.md` の配布と公開の決め。ポリシーをマニュアルの頁にするなら `book/src/SUMMARY.md` も。`Cargo.lock` は触らない。
- `composite-shell` と重なるのは、`doc/README.md` に行を足すときの 1 か所だけ。
- `msix-notification-listener` とは分け合うファイルが無い見込みで、並べて走れる。申請の文・プライバシーポリシー・README の違いの表は向こうの動きを書くので、向こうの着地の後に `main` を取り込んで見直し、この spec は後に着地する。
- `reactor-window-reopen-growth` とも重なり 0。
- 規模: 16〜24 タスク。優先度の区分: A。要件定義のモデル: Opus。クラウド: 文書だけなら可。分割はしない。

## C53 の進め方（2026-12-28 開発者の指示）

- 要件・設計・タスク分解は、`composite-shell` の着地を待たずに進める。
- **実装は、`composite-shell` が `main` に着地してから始める**。`origin/main` に `.kiro/specs/completed/composite-shell/` が在れば着地している。無ければ、タスク分解の承認の後で止まって待つ。
- 着地の後、`main` を取り込んでから `/kiro-impl` に入る。着地した中身が設計と違えば、`design.md` と `tasks.md` を先に直す。
- `msix-notification-listener` の後に着地する。着地の前に `main` を取り込み、申請の文・プライバシーポリシー・README の違いの表を見直す。

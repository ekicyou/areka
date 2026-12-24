# Brief: msix-package-build

> 起票: 2026-12-16。MSIX 版とストア公開の 4 本の 3 本目（包みと手元の確かめ）。区分 A・版 v0.4.1。始めるのはタグ `v0.4.0` の後。`msix-app-identity` と並べて走れる。

## Problem
areka を MSIX に包む道が無い。ストアへ出す `.msixupload` も、手元で入れて確かめる自己署名の `.msix` も作れない。

## Current State
- 配布は `tools/package.ps1` が作る zip だけ（x64・ARM64。`RUSTFLAGS='-C target-feature=+crt-static'`・VC++ のランタイムの DLL を入れない検査つき・中身は許可の並びで決める）。
- zip の中身: `areka.exe`・`areka-mcp-bridge.exe`・`areka-shiori-host.{x86,x64,arm64}.exe`・`ghost/emo2`・`balloon/` の 3 つ・`README.txt`・`LICENSE-MIT`・`THIRD-PARTY-NOTICES.md`・`BUILD-INFO.txt`。Windows App SDK の DLL も winmd も入れない（利用者が Windows App Runtime を入れる）。
- Windows App Runtime の版の正本は `crates/areka-reactor/src/api.rs` の `REQUIRED_RUNTIME`（今 2.6.4）と `runtime_check.rs` の `FRAMEWORK_FAMILY`。Bootstrapper は使っていない。
- AppxManifest はどこにも無い。署名の道も無い（`release-code-signing` は据え置き）。

## Desired Outcome
- `tools/` のスクリプト 1 つで、x64 と ARM64 の `.msix`・その束（`.msixbundle`）・ストア提出用の `.msixupload` ができる。中身は zip と同じ exe（ビルドを分けない）。
- マニフェスト:
  - `DisplayName` は `areka`（すべて小文字）。
  - full trust（`rescap:runFullTrust`）と `uap3:userNotificationListener`。
  - `PackageDependency` に Windows App Runtime（`MinVersion` は `REQUIRED_RUNTIME` から作る）と `Microsoft.VCLibs.140.00.UWPDesktop`。
  - App Execution Alias に `areka.exe` と `areka-mcp-bridge.exe`。
  - アイコンは今のアプリのアイコンから作る。
- Identity の値（Name・Publisher・PublisherDisplayName）はビルドのときに差し替える。手元の確かめは自己署名用の値、ストア向けは Partner Center の値（引数か環境変数。値そのものはリポジトリに書かない）。
- パッケージの版は areka の semver から 1 つの関数で作る。本命は `.0` を足すだけ（`0.4.1` → `0.4.1.0`）。初回の手作業の提出で断られたら、その関数だけを「major に 1 を足す」（`0.4.1` → `1.4.1.0`）に替える。どちらでも `Cargo.toml`・タグ・zip・winget・アプリの表示は semver のまま。
- Windows App SDK の版は `REQUIRED_RUNTIME` の 1 か所から、マニフェスト・CI（`msix-store-release`）・テストが読む。
- 手元の確かめをスクリプトにする: 自己署名の証明書を作る・署名する・入れる（依存のフレームワークの `.msix` を `-DependencyPath` で渡す形も）・外す。Windows Sandbox での起動の確かめ（`.wsb` と中で回すスクリプト）・WACK（`appcert.exe`）の実行と結果の読み。

## Approach
`tools/package.ps1` の組み立て（ビルド・許可の並び・検査）をそのまま使い、MSIX の配置を作る段と `makeappx`（Windows SDK）で包む段を足す。`.msixupload` は Microsoft Learn の手作業の方法（束を zip にして名前を変える）で作る。

決めたこと:
- **Windows App Runtime は Framework 依存**（ストアが自動で入れる）。self-contained は採らない＝上流の `windows-reactor` が起動時に `AddPackageDependency` でフレームワークを探す・セキュリティの更新が届かない・包みが大きくなる。
- **Main・Singleton・DDLM のパッケージは入れない**＝WinUI だけなら要らない（push 通知などのときだけ）。
- **VCLibs は宣言する**＝Windows App SDK の文書が、包まれたアプリには必須と書く。ストアが入れるので費用は無い。
- **`+crt-static` は今のまま採る**＝zip 版と MSIX 版を同じ exe にでき、zip 版の利用者に VC++ の再頒布パッケージが要らない。
- **ストアの提出に署名は要らない**（ストアが署名する）。自己署名は手元の確かめだけ。

採らなかった案:
- **self-contained の Windows App SDK**: 上の理由。
- **`+crt-static` をやめる**: MSIX 版では得るものが無く、zip 版で VC++ の再頒布パッケージが要るようになる。
- **Visual Studio のパッケージのプロジェクト（`.wapproj`）**: Rust のビルドと二重になり、CI に VS の段が増える。Windows SDK の CLI で足りる。
- **WACK を CI に入れる**: Microsoft Learn で「非推奨・保守終了」の扱いで、管理者の対話のセッションが要る。手元の確かめに留め、本番の検査はストアの認定に任せる。

## Scope
- **In**: マニフェストの雛形（`dist/msix/` など）と差し替え・配置を作る段・`makeappx` の pack と bundle・`.msixupload`・版の変換の関数とテスト・アイコンの絵の書き出し・自己署名・入れる・外す・Sandbox・WACK のスクリプト・`REQUIRED_RUNTIME` を読む口・手順の文書（`doc/` のパッケージ化の手順）・MSIX の中身の検査（許可の並びと同じ考え方）。
- **Out**: アプリ側の identity の扱い（`msix-app-identity`）・通知（`msix-notification-listener`）・CI のワークフローとストアへの提出（`msix-store-release`）・コード署名の証明書（`release-code-signing`）・winget-pkgs への MSIX の登録（しない）。

## Boundary Candidates
- マニフェストの雛形と差し替え（Identity・版・依存の版）。
- 配置と包み（pack・bundle・upload）。
- 版の変換の関数。
- 手元の確かめのスクリプト（署名・入れる・外す・Sandbox・WACK）。

## Out of Boundary
- GitHub Actions のワークフロー。
- ストアの掲載情報と申請の文。

## Upstream / Downstream
- **Upstream**: v0.4.0 のタグ。✅ `release-package-versioned`（`tools/package.ps1`）・✅ `app-icon`・✅ `reactor-foundation`（`REQUIRED_RUNTIME`）。`msix-app-identity` とは並べて走れる（実機で通しの確かめをするのは両方が揃ってから）。
- **Downstream**: `msix-store-release`（CI がこのスクリプトを呼ぶ）・`msix-notification-listener`（実機の確かめ）。

## Existing Spec Touchpoints
- **Extends**: 完了 `release-package-versioned`（`tools/package.ps1` に段を足す）。
- **Adjacent**: `release-code-signing`（MSIX には別の署名の道ができるが、zip の署名は向こうのまま）。

## Constraints
- 開発者の手で行う作業（この spec はその手前で止まり、チェックリストで示す）:
  - 自己署名の証明書を LocalMachine\TrustedPeople へ入れる（管理者権限）。
  - WACK を回す（管理者の対話のセッション）。
  - Windows Sandbox を有効にする（管理者権限・まだなら）。
  - Partner Center で予約した Identity の値を渡す（`msix-store-release` の初回の提出の前まででよい）。
- 実機の根・一時フォルダ・作った `.msix` はワークツリーの `target\` の下だけ。
- ストアの決まり: 版の 4 つ目は 0。束の中の各 `.msix` のマニフェストは `ProcessorArchitecture` 以外を揃える。制限付きの capability は `runFullTrust` だけにする。

## 2026-12-25 棚卸62の再測定（main 126e0f177）

- 前提の変化: 始める条件のタグ `v0.4.0` は公開済み。設計の後に `tools/package.ps1`・`package.selftest.ps1`・`tool-common.ps1`・`app-icon.ps1` は変わっていない。`REQUIRED_RUNTIME` は 2.6.4.0 のまま、読む行の形も変わらない。設計とのずれは無い。
- 上の Current State の古い所: zip には `ghost/pasta-in-windows` も入る。検査は判定済みの zip と突き合わせる形なので、設計は直さなくてよい。
- 触るファイル: `tools/` の `package.ps1`・`package.selftest.ps1`・`tool-common.ps1`・`app-icon.ps1` と新しい 5 本、`dist/msix/`（新規 2）、`doc/msix-packaging.md`（新規）、`doc/README.md` の表の 1 行。Rust・`Cargo.toml`・ワークフローは触らない。
- 並べられる相手: `msix-app-identity`・`raise-on-talk`・`crate-tangle-survey`・`-owners`・`-interface`・`-tests-home`。`crate-tangle-survey` とは `doc/README.md` の同じ表に 1 行ずつ足すだけ（後の方が両方の行を残す）。`crate-tangle-src-folders` とは並べない（`package.ps1` のコメントが名指す `areka-session/src/` の道を書き直す）。`doc-compat-architecture-rename` とも並べない（`doc/README.md`）。
- 規模: 27 タスク（そのまま）。先に要るもの: なし。優先度の区分: A。

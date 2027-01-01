# areka — 伺か互換のデスクトップマスコット・ベースウェア

> Rust 製・Windows 用。デスクトップにキャラクター（ゴースト）を住まわせるアプリです。

[![Rust](https://img.shields.io/badge/Rust-2024_Edition-orange?logo=rust)](https://www.rust-lang.org/)
[![License](https://img.shields.io/badge/License-MIT-blue)](LICENSE-MIT)
[![Windows](https://img.shields.io/badge/Platform-Windows_11_(x64%2Farm64)-0078D6?logo=windows)](https://www.microsoft.com/windows)

<p align="center"><img src="doc/images/emo2-boot.png" alt="同梱のゴースト えも？？ が起動の挨拶をしているところ" width="560"></p>

<p align="center"><sub>同梱のゴースト「えも？？」。シェル: \0 側「コンフィズリー」（ゆゆぴか）・\1 側「City-Pop'n」（大槻）／バルーン: emo2-kakukaku（素材: フキダシデザイン）。絵の利用条件はそれぞれの作者に従います（<a href="dist/README.txt">dist/README.txt</a> の「同梱物とライセンス」）。</sub></p>

---

## これは何か

**areka** は「伺か」のベースウェアです。[ukadoc](https://ssp.shillest.net/ukadoc/manual/) を正典として、SSP の代わりに既存のゴースト・シェル・バルーンを動かすことを目指しています。

- 描画は Windows.UI.Composition（WUC）＋ Direct2D ＋ DirectWrite で、透過窓と、透明な所のクリックを下のアプリへ通す動きを GPU 合成のまま実現しています。
- 32 ビットの SHIORI（`shiori.dll` など）は、32 ビットの補助 exe（`areka-shiori-host.x86.exe`）の中で動かします。補助 exe は `areka.exe` の隣に x86・x64・arm64 の 3 つが接尾辞つきで並びます。本体は 64 ビット（x64・arm64）です。
- 同梱のゴーストは **えも？？**（`emo2`・SHIORI は pasta の 32 ビット版）と **窓際のぱすたさん**（`pasta-in-windows`）です。Microsoft Store の版に入るのは えも？？ だけです。最初に出るのは えも？？ です。

---

## いまできること（α 版）

- ゴーストの起動・会話・撫で・右クリックメニュー・終了
- `.nar` のインストール（メニューから、またはキャラクターへのドラッグ＆ドロップ）
- ゴースト・シェル・バルーンの切り替えと、どのゴーストでも使えるシェル（フリーシェル）の利用（[ゴースト・シェル・バルーン](https://ekicyou.github.io/areka/usage-ghosts.html)）
- ネットワーク更新
- 複数のゴーストを並べて動かすことと、1 体ずつ交代で画面に出す交代モード（[複数のゴースト](https://ekicyou.github.io/areka/usage-multiple.html)）
- ゴーストごとの表示倍率（25〜400％）の変更と、ゴースト・シェル・バルーンの説明書を読む窓（[右クリックメニューと窓](https://ekicyou.github.io/areka/usage-menu.html)）
- Claude Desktop とつなぎ、AI からゴーストに話させること（[Claude Desktop とつなぐ](https://ekicyou.github.io/areka/claude-desktop.html)）
- 前回使ったゴースト・シェル・バルーンを覚えて、次の起動で戻す
- 前回きれいに終わらなかったときは、同梱の えも？？ で立ち上がる

詳しい使い方は、[マニュアル](https://ekicyou.github.io/areka/)にあります。

動作を確かめているゴーストは次のとおりです（どれも `vendors/sample_ghost/` に配布形のまま置いています）。

| ゴースト | SHIORI | 備考 |
| --- | --- | --- |
| えも？？（`emo2`） | pasta（32 ビット） | 同梱。areka の適合の物差し |
| `R_POST_and_KOMAINU` | 里々 | 標準テンプレート |
| 紺野ややめ（`konnoyayame`） | YAYA | 標準テンプレート。シェルが CC BY-NC-ND のため開発用の検体としてだけ使い、配布物には入れません |
| 悪役令嬢クローディア（`claudia`） | YAYA | 同梱バルーンを 2 つ持つ検体 |
| えみり（`emily4`） | YAYA | SSP に同梱のゴーストから作った検体。CC BY-NC 4.0 のため開発用の検体としてだけ使い、配布物には入れません |
| ．さくら（`dot_sakura`） | 華和梨（SHIORI/2.x） | 開発者のゴースト。起動の挨拶・時間のトーク・終了のトークを話し、さくらとうにゅうの面も出て、終了のトークの後にきれいに終わります。開発用の検体としてだけ使い、配布物には入れません |

既定のバルーンは、areka のために作った CC0 の「areka バルーン」（`areka-balloon`）です。以前の既定だった CC0 の [StayseeBalloon](https://github.com/ponapalt/StayseeBalloon) も、選べるバルーンとして配布物に入っています。

表現力は「えも？？ が普通に動く」水準までで、ゴーストによっては表情や演出の一部が欠けます。SSTP などはまだありません。今の areka でできないことは、マニュアルの「[困ったとき](https://ekicyou.github.io/areka/trouble.html)」にあります。

---

## 入手と起動

対応する OS は Windows 11 以降（64 ビット版）です。入れ方は次の 3 通りです。

- **zip**: [GitHub Releases](https://github.com/ekicyou/areka/releases) から、パソコンの CPU に合う zip（x64 か arm64）を入手し、展開して `areka.exe` を開きます。手元で組むこともできます（下の「ビルド」）。
- **winget**: `winget install -e --id Areka.Areka.Portable` で入れ、新しく開いたターミナルで `areka` と打ちます。**【0.4.5 から】** 起動した後に、右クリックメニューの「スタートメニューに登録」を選ぶと、次からスタートメニューの「areka」でも起動できます。新しい版が winget に載るのは、winget の側の承認の後です。
- **Microsoft Store** **【ストアでの公開の後】**: `winget install -e --name areka -s msstore` で入れるか、Microsoft Store のアプリで「areka」を検索して入れ、スタートメニューから「areka」を開きます。areka が Microsoft Store で公開された後に使えます。

| | zip | winget | Microsoft Store **【ストアでの公開の後】** |
| --- | --- | --- | --- |
| 上げ直し方 | 新しい zip を同じフォルダに展開する | コマンドを打つ | Microsoft Store が自動で上げ直す |
| 後から入れたゴーストと記憶の場所 | `areka.exe` と同じフォルダの中 | `%LOCALAPPDATA%\areka\` | `%LOCALAPPDATA%\Packages\<areka のパッケージの名前>\LocalState\` |
| areka を外したときの、後から入れたゴーストと記憶 | `areka.exe` のあるフォルダを消すと、一緒に消える | 残る | 一緒に消える |
| **【0.4.2 から】** [Windows の通知](https://ekicyou.github.io/areka/privacy.html#windows-の通知)の拾い方 | 5 秒ごとに読む | 5 秒ごとに読む | 届いたときに、Windows から知らせを受ける |

**【0.4.2 から】** 通知は、右クリックメニューの「通知を受け取る」を選ぶまで読まれません。違いの詳しい説明はマニュアルの「[入れ方](https://ekicyou.github.io/areka/install.html)」にあります。

初めての起動では、同梱の えも？？ が立ちます。Windows App Runtime が入っていないパソコンでも動きますが、通知領域のアイコンや設定の窓など、一部の機能は使えません。

詳しい手順と Windows App Runtime の入れ方は「[入れ方](https://ekicyou.github.io/areka/install.html)」、起動・終了・通知領域のアイコンは「[使い方](https://ekicyou.github.io/areka/usage.html)」、メニューと設定の窓は「[右クリックメニューと窓](https://ekicyou.github.io/areka/usage-menu.html)」、ゴーストや記憶の置き場は「[置き場と記憶](https://ekicyou.github.io/areka/usage-folders.html)」にあります。

crates.io へ出すのは、汎用のライブラリ `wintf`・`dola`・`wintf-winmsg-executor`・`nicxlive-sys`・`nicxlive` の 5 つだけです（`nicxlive-sys` と `nicxlive` は、この 2 つが `main` に入った後に最初の版 0.0.1 を出し、次のリリースから areka と同じ版で出します）。crates.io の `areka` は名前を確保するための 0.0.1 だけで、本体と部品は出していません。`cargo install areka` は areka の入れ方ではありません（32 ビットの補助 exe が付きません）。

---

## ビルド

### 前提

- Windows 11 以降
- Rust（stable・2024 Edition）と Visual Studio Build Tools（Windows SDK）
- Visual Studio の C++ のビルドの道具（MSVC・C++20）。`nicxlive-sys` が同梱の C++ をビルドします
- PowerShell 7.3 以上（`pwsh`）
- rustup のターゲット `i686-pc-windows-msvc`（32 ビットの補助 exe とテスト用 DLL）。`tools/` のスクリプトが自分で追加します
- 配布物を作るとき（`tools/package.ps1`。x64 だけを作るときも要る）: Visual Studio の部品 `Microsoft.VisualStudio.Component.VC.Tools.ARM64`。ターゲット `aarch64-pc-windows-msvc` は、スクリプトが自分で追加します

ターゲットをまたぐビルドは PowerShell から実行してください（Git Bash では別の `link.exe` が先に見つかってリンクに失敗します）。

### コマンド

```powershell
# ビルド
cargo build -p areka

# 全体テスト（i686 の成果物の準備込み）
pwsh -NoProfile -File tools/test-all.ps1

# 配布物の zip（target/package/areka-<版>-<arch>.zip と .sha256）
pwsh -NoProfile -File tools/package.ps1            # x64
pwsh -NoProfile -File tools/package.ps1 -Arch all  # x64 と arm64
pwsh -NoProfile -File tools/package.ps1 -Check     # 組んだ zip を展開して起動まで確かめる
```

素の `cargo test --workspace` は使わないでください。32 ビットの SHIORI を扱うテストは i686 の成果物を要するので、それが無いと「先にビルドせよ」で止まります。`tools/test-all.ps1` は準備から判定までを 1 本で行います。

---

## 構成

伺かの仕組みを、7 つのエンジンに分けて作っています。

| エンジン | 役割 | 主なクレート |
| --- | --- | --- |
| ⓪ ghost | ゴーストの起動と各エンジンの結線・ゴーストの目録 | `areka-ghost` |
| ① shiori | SHIORI との通信（32 ビットの DLL は補助 exe 越し） | `areka-shiori-*` |
| ② parsers | さくらスクリプトと `descript.txt`・`surfaces.txt` などの読み取り | `areka-parsers` |
| ③ kanade | 起動・会話・終了の進行（いつ・何を SHIORI に尋ねるか） | `areka-kanade` |
| ④ sakura | SHIORI が返したさくらスクリプトを時刻つきの台本へ変換して再生 | `areka-sakura` |
| ⑤ seriko | SERIKO のアニメーション | `areka-seriko` |
| ⑥ emo | 画像の合成と表示・文字とバルーンの描画 | `areka-emo-*` |

その下に共通の土台として、Windows の UI フレームワーク **`wintf`**（ECS（bevy_ecs）＋ WUC ＋ Direct2D ＋ DirectWrite・縦書き対応）と、時刻つきの台本を再生する **`dola`** があります。アプリ本体は `areka`（bin）で、`.nar` のインストールは `areka-nar`、ネットワーク更新は `areka-update`、MCP サーバ（`127.0.0.1`。SSP と同じツール 10 本が動き、areka 独自のツール `check_script`・`set_property`・`wait_user_response`・`query_shiori` もある）は `areka-mcp` が受け持ちます。

詳しくは次を参照してください。

- [.kiro/steering/structure.md](.kiro/steering/structure.md) — クレートとモジュールの構成
- [doc/compat-architecture.md](doc/compat-architecture.md) — 互換ベースウェアとしての設計判断（正本）
- [doc/ukadoc-coverage/](doc/ukadoc-coverage/) — ukadoc の項目ごとの対応状況

---

## 開発の進め方

仕様駆動（Kiro 方式）で、1 つの機能を「要件 → 設計 → タスク → 実装」の順に進めています。

- [.kiro/steering/](.kiro/steering/) — プロジェクト全体の決めごと（`product.md`・`tech.md`・`structure.md`）
- [.kiro/steering/roadmap.md](.kiro/steering/roadmap.md) — ロードマップと次に着手する仕様（正本）
- [.kiro/specs/](.kiro/specs/) — 個々の仕様（完了したものは `completed/`）
- [doc/constitution.md](doc/constitution.md) — 設計理念と責務の分け方

---

## ライセンス

areka 本体は MIT ライセンスです（[LICENSE-MIT](LICENSE-MIT)）。本体が使っているライブラリの著作権表示は [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md) にあります。

配布物に同梱するゴースト・バルーンには MIT は及ばず、それぞれの作者の条件に従います（[dist/README.txt](dist/README.txt) の「同梱物とライセンス」）。`vendors/sample_ghost/` の検体の出どころと条件は [vendors/sample_ghost/README.md](vendors/sample_ghost/README.md) にあります。

---

<sub>areka — 「あなたのデスクトップに、もうひとりの住人を」</sub>

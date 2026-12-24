# Design Document: user-manual-book

## Overview

**Purpose**: areka の入れ方と使い方を、`https://ekicyou.github.io/areka/` のマニュアルで章からも検索からも読めるようにする。配布の zip の `README.txt` は、ネットにつながらなくても要る説明とライセンスだけにする。

**Users**: これから areka を入れる人、入れた人、AI のアプリをつなぐ人、ゴースト・シェル・バルーンの作者。

**Impact**: `book/` とワークフロー 1 本を足し、`dist/README.txt` の詳しい説明をそこへ移す。areka の Rust のコードは変えない。

### Goals
- 7 つの章を公開し、日本語と英数字のどちらでも検索できる。
- 今の `dist/README.txt` の説明を、引っ越しの表のとおりに全部移す。
- リンク切れ・絵の欠け・検索の不具合があれば公開しない。
- 検査の道具は、スクリプト 1 本・語の切り方 1 本・試験 1 本に収める。

### Non-Goals
- requirements.md の Out of scope に挙げた物の全部。
- テーマの着せ替え、独自の CSS、npm の依存、全体テスト（`tools/test-all.ps1`）への組み込み。
- `/release` の手順の追加（版の印を見直す段を含む。「版の印」を参照）。

## Boundary Commitments

### This Spec Owns
- `book/` の全部（設定・原稿・絵・検査の道具・執筆の決まり）。
- `.github/workflows/manual.yml`。
- `dist/README.txt` の構成と、残す文。
- `README.md` の「これは何か」「いまできること」「入手と起動」「構成」の古い記述の直し。
- `dist/winget/` の 2 ロケールの `InstallationNotes`。
- 利用者向けの説明をどこへ書くかの決まり（`.kiro/steering/structure.md` の 1 項）。

### Out of Boundary
- `crates/` の全部。`alert.rs` の知らせの文は、案内先の節に変え方を書き足すと正しくなるので変えない。
- `tools/package.ps1` と、その判定。中身を見ずにバイトの一致だけを確かめているので、そのまま通る。
- 設定の窓の並べ方（`reactor-compact-settings`）。
- `doc/freeshell.md`・`doc/parallel-script.md`・`doc/keyframe-grammar.md` の中身。
- 非公開のリポジトリ `C:\home\maz\git\ghost_dev` への書き込みと、その文の転載。公開済みの絵 1 枚の複写だけを行う。

### Allowed Dependencies
- mdBook 0.5.4（公式の配布物）と Node 標準ライブラリだけ。npm の依存は足さない。
- mdBook の出力に入っている elasticlunr（索引の作り直しと確かめに使う）。
- `actions/checkout`・`actions/upload-pages-artifact`・`actions/deploy-pages`。
- `book/tools/build.mjs` は `book/theme/search.js` を読む。逆向きには読まない。

### Revalidation Triggers
- mdBook の版を上げるとき（検索の索引の形と、スクリプトを読む順が変わりうる）。
- マニュアルの頁の名前か見出しを変えるとき（zip の説明書・`README.md`・winget の案内文のリンク）。
- `dist/README.txt` の「■ 記憶の置き場」の見出しか、「時点」の行を変えるとき（`alert.rs` と `/release`）。
- 起動オプションの表（`crates/areka/src/cli/parse.rs` の `TABLE`）が変わるとき。

## Architecture

### 選んだ形

```mermaid
graph LR
    Src[book src] --> MdBook[mdBook 0.5.4]
    MdBook --> Out[target book]
    Tok[theme search.js] --> Build[tools build.mjs]
    Tok --> Browser[reader browser]
    Out --> Build
    Docs[README and winget notes] --> Build
    Build --> Pages[GitHub Pages]
    Pages --> Browser
```

- **組み立てた HTML を検査する**。pasta の `link-check.mjs`（581 行）は Markdown を読み、mdBook の見出しの番地の作り方を真似ている。areka では mdBook の出力を直に読む。見出しの `id`・リンク・絵・代替テキストが同じ所に在るので、真似る規則が要らず、試作は検索の確かめも含めて 113 行で済んだ。
- **語の切り方を 1 つのファイルにする**。pasta は索引用の `tokenize.mjs` と頁用の `head.hbs` に同じ関数を 2 つ持つ。areka では `book/theme/search.js` を、頁では `additional-js` として、道具では `require` で読む。写しが無いので、ずれない。
- **手元と CI の入口を同じにする**。どちらも `node book/tools/build.mjs` の 1 回で、組み立て・索引・検査が済む。

### 試作で確かめたこと

今の `dist/README.txt` を 22 頁に分け、この形で組んで実際のブラウザで引いた（2026-12-24・mdBook 0.5.4）。

| 確かめたこと | 結果 |
| --- | --- |
| ブラウザで `LOCALAPPDATA`・`SSP`・`winget`・`記憶`・`areka.exe` を検索 | 5・7・6・6・12 件。語を含む頁の数と同じ |
| `https://…/?search=LOCALAPPDATA` を直に開く | 5 件（読み込みの順に問題なし） |
| 本文の語 2,494 個の総当たり | 漏れ 0・0.2 秒ほど |
| 切り方を pasta の物に替える | 172 件の漏れを検出 |
| `limit-results` を 5 に減らす | 155 件の漏れを検出 |
| 無い頁・無い見出し・無い絵・空の代替テキスト・`README.md` の無い URL・リポジトリに無いファイル | どれも頁か文書の名前つきで検出 |
| `manual.yml` の `run:` を `tools/encoding-check.ps1` にかける | PASS |

### Technology Stack

| Layer | Choice / Version | Role | Notes |
|-------|------------------|------|-------|
| 頁の生成 | mdBook 0.5.4 | Markdown から静的な頁を作る | CI は公式の配布物を取り寄せる。開発機には入っている |
| 検査 | Node 標準ライブラリ | 索引の作り直しと検査 | `ubuntu-latest` に入っている Node を使う。`fs.globSync` は使わない（Node 22 より古いと無い） |
| 公開 | GitHub Actions・GitHub Pages | 検査と公開 | 公開元は「GitHub Actions」。環境 `github-pages` は `main` だけに公開を許している |

## File Structure Plan

### 新しいファイル

```
book/
├── book.toml               # mdBook の設定
├── AUTHORING.md            # 執筆の決まり（頁には出さない）
├── theme/
│   └── search.js           # 語の切り方。頁と道具の両方が読む
├── tools/
│   ├── build.mjs           # 組み立て・索引の作り直し・検査
│   └── build.test.mjs      # 語の切り方と、違反を見つけることの試験
└── src/
    ├── SUMMARY.md          # 目次
    ├── index.md            # はじめに
    ├── install.md          # 入れ方
    ├── usage.md            # 使い方
    ├── usage-menu.md       #   右クリックメニューと窓
    ├── usage-ghosts.md     #   ゴースト・シェル・バルーン
    ├── usage-multiple.md   #   複数のゴーストと交代モード
    ├── usage-folders.md    #   置き場と記憶
    ├── trouble.md          # 困ったとき
    ├── claude-desktop.md   # Claude Desktop とつなぐ
    ├── options.md          # 起動オプション
    ├── options-dump.md     #   絵の書き出し
    ├── authors.md          # ゴーストとバルーンの作者の方へ
    └── img/                # 絵 4 枚
.github/workflows/manual.yml
```

### pasta から写す物

ファイルをそのまま写す物は無い。次の考え方だけを使い、areka 用に書く（pasta と areka は同じ作者で、どちらも MIT）。

| pasta の物 | areka での扱い |
| --- | --- |
| `book.toml` | 項目を参考に新しく書く |
| `tools/bigram-index/tokenize.mjs`・`theme/head.hbs` | 2 文字ずつ切る考え方だけを使い、`theme/search.js` にまとめる |
| `tools/bigram-index/build-index.mjs` | 索引を作り直す手順を `build.mjs` に短く書く |
| `tools/link-check.mjs`・`tools/verify-search.mjs` | 使わない。`build.mjs` が HTML を直に見る |
| `AUTHORING.md` | 1〜3 節と 5 節の組み立てを手本にする |

### 直すファイル

| ファイル | 直す所 |
| --- | --- |
| `dist/README.txt` | 下の「短くした zip の説明書」のとおりに書き直す |
| `README.md` | 下の「入口の文書」 |
| `dist/winget/Areka.Areka.Portable.locale.{ja-JP,en-US}.yaml` | `InstallationNotes` の最後にマニュアルの URL を足す |
| `.kiro/steering/structure.md` | 「文書の置き場」に `book/` の例外と、利用者向けの説明の決まりを足す |
| `.kiro/steering/roadmap.md` | 「説明を書く場所」（110 行）を `structure.md` への案内 1 行にする。「許す重なり」に `book/src/` の別々の節を足す |
| `doc/README.md` | 「決まり」に `book/` の例外を足す。一覧から `pasta-profile.md` の行を消し、前の名前の表の行き先を `doc/archive/pasta-profile.md` に替える |
| `.kiro/steering/product.md` | 「詳細」の一覧から `doc/pasta-profile.md` を消す |
| `doc/pasta-profile.md` | `doc/archive/pasta-profile.md` へ移し、先頭に古い文書だという注記を足す。`roadmap.md` と `doc/ideas/novel-platform.md` に在る過去の作業の記録は直さない。移した後に `cargo test -p log-capture-kit --test doc_tree_guard_test` を通す |
| `doc/COMPAT_ARCHITECTURE.md` | SSP と同時に起動しない注意の場所を示す 1 か所を、`dist/README.txt` から `book/src/usage-folders.md` へ替える。「動く絵の上限」の説明の場所を示す 1 か所は `book/src/trouble.md` へ替える |
| `.claude/skills/kiro-next/SKILL.md` | 古い記述を探す対象と、許す重なりに `book/src/` を足す（103・120 行） |
| `.claude/skills/release/procedure.md` | 2.2 の「CRLF」を実物に合わせて「LF」に直す。手順は変えない |

`.gitignore` は直さない。出力先が、すでに除外されている `target/` の下になるため。

## Components and Interfaces

| Component | 置き場所 | 役目 | Req Coverage | Contracts |
| --- | --- | --- | --- | --- |
| 設定 | `book/book.toml` | 組み立ての設定 | 1.1, 1.5, 8.3 | State |
| 語の切り方 | `book/theme/search.js` | 索引と検索語を同じ規則で切る | 1.3, 1.4 | Service |
| 組み立てと検査 | `book/tools/build.mjs` | 組み立て・索引・検査 | 1.3, 1.4, 1.6, 1.7, 8.3, 8.4, 8.5 | Batch |
| 公開 | `.github/workflows/manual.yml` | 検査と公開 | 8.1, 8.2, 8.6, 8.7 | Batch |
| 執筆の決まり | `book/AUTHORING.md` | 声・型・仕上げ | 5.2〜5.4, 6.1〜6.9, 7.1〜7.8 | − |
| 原稿 | `book/src/` | 7 つの章 | 1.2, 2, 3, 4, 5.1, 5.3, 6, 10.2 | − |
| zip の説明書 | `dist/README.txt` | オフラインで要る説明 | 9.1〜9.9, 10.3〜10.5 | − |
| 入口と決まり | 「直すファイル」の表 | 入口の文書とこれからの決まり | 11.1〜11.8 | − |

### 設定（`book/book.toml`）

```toml
[book]
title = "areka マニュアル"
description = "デスクトップマスコット areka の入れ方と使い方"
language = "ja"

[build]
build-dir = "../target/book"
create-missing = false

[output.html]
site-url = "/areka/"
git-repository-url = "https://github.com/ekicyou/areka"
additional-js = ["theme/search.js"]

[output.html.print]
enable = false

[output.html.search]
limit-results = 200
use-boolean-and = true
```

- `create-missing = false`: 目次に在って原稿が無いと、空の頁を作らずに失敗する。
- `use-boolean-and = true`: 2 文字ずつに切った全部の組を含む節だけを出す。
- `limit-results = 200`: 既定の 30 では「ゴースト」のような語で節が漏れる。足りなくなると検査が失敗するので、そのとき増やす。

### 語の切り方（`book/theme/search.js`）

```typescript
function tokenize(text: string | null | undefined): string[]
```

- 前処理: NFKC と小文字化で、全角の英数字を半角にそろえる。
- 日本語（ひらがな・カタカナ・漢字・「々」・「ー」）の続きは、隣り合う 2 文字ずつに切る。1 文字だけの続きは、そのまま 1 語にする。
- 半角の英字と数字の続きは 1 語にする。
- ほかの字は区切りとして捨てる。`--sstp-listen` は `sstp` と `listen`、`areka.exe` は `areka` と `exe`、`%LOCALAPPDATA%` は `localappdata` になる。`.` と `_` でも切るので、`Portable` や `ROOT` だけでも引ける。
- Node では `module.exports` に渡し、頁では `window.elasticlunr.tokenizer` を置き換える。mdBook は `additional-js` を elasticlunr より後に読み、検索のたびに `tokenizer` を参照するので、これで足りる。

### 組み立てと検査（`book/tools/build.mjs`）

**起動**: `node book/tools/build.mjs`（引数なし・どのフォルダからでも動く）

1. `mdbook build book` を実行する。失敗したら、そこで終わる。
2. `target/book/` の各頁の `<main>` の中を見る（`404.html` と `toc.html` は除く）。
   - `<a href>`: 本の中の行き先の頁と見出しの `id` が在ること。`https://github.com/ekicyou/areka/blob/main/…` は、リポジトリにファイルが在ること。ほかの外部の URL は見ない。
   - `<img>`: 絵のファイルが在り、代替テキストが空でないこと。
   - 内部用の起動オプションの名前 `extra-ghost` が無いこと。`dist/README.txt` には同じ見張りのテストが在り、説明が移った先でも見張りを続けるため。
3. `dist/README.txt`・`README.md`・`dist/winget/*.locale.*.yaml` に書いたマニュアルの URL を 2 と同じに照らす。
4. 検索の索引を `search.js` の切り方で作り直し、出力へ書く。
5. 検索を総当たりで確かめる。節ごとに、題と本文から 2 文字以上の日本語の続きと英数字の語を取り出し、その語の検索結果に自分の節が入ることを見る。語を取り出す正規表現は `search.js` と別に持つ（同じ物を使うと、切り方の誤りに気付けない）。頁が `search.js` を elasticlunr より後に読んでいることも見る。
6. 違反を `頁か文書の名前: 理由: 行き先` の形で全部出し、1 件でもあれば終了コード 1、無ければ 0 で終わる。

mdBook は 1 枚の絵を拡大用と合わせて 2 回書くので、同じ違反は 1 件にまとめる。

**試験（`book/tools/build.test.mjs`・`node --test`）**
- `tokenize`: 「（%LOCALAPPDATA%）」「「SSP」」「--sstp-listen」「areka.exe」「交代モード」「ＳＳＰ」と、1 文字の日本語・空の値。
- 頁の検査: 一時フォルダに小さな HTML を 2 枚置き、正しいリンクは通り、無い頁・無い見出し・無い絵・空の代替テキストがそれぞれ 1 件になる。
- 文書の検査: 句読点の直前の URL を正しく切り、無い頁の URL を文書の名前つきで返す。

### 公開（`.github/workflows/manual.yml`）

| 項目 | 決めた中身 |
| --- | --- |
| きっかけ | `main` への push と、`main` 向けの PR（下のパスが変わったときだけ）。手での起動 |
| パス | `book/**`・`.github/workflows/manual.yml`・`dist/README.txt`・`README.md`・`dist/winget/*.locale.*.yaml`・`doc/freeshell.md`・`doc/parallel-script.md` |
| 全体の権限 | `contents: read` |
| `check`（`ubuntu-latest`） | 取り出し → mdBook 0.5.4 を取り寄せる → `node --test book/tools/build.test.mjs` → `node book/tools/build.mjs` → `main` のときだけ `target/book` を渡す |
| `deploy` | `needs: check`・`if: github.ref == 'refs/heads/main'`・`pages: write` と `id-token: write`・環境 `github-pages` |
| 同時の実行 | `main` は組 `pages` で 1 つずつ。動いている公開は取り消さない。PR は番号ごとの別の組 |

- `run:` には ASCII の 1 行の命令と、mdBook を取り寄せる 3 行だけを書く。`for … do` のような、PowerShell として読めない書き方はしない。日本語は `name:` とコメントにだけ書く。
- 使う action は `release.yml` と同じく、コミットの SHA で指し、版をコメントに書く。
- `deploy` は `check` が通らないと動かないので、失敗したときは前の頁が残る。
- `/release` の版上げの PR は `dist/README.txt` を変えるので、検査と公開が 1 回走る。リリースの仕組みは待たない。

## 目次と各節

目次（`SUMMARY.md`）の一番上の段が 7 つの章。「使い方」と「起動オプション」だけ、下の頁を持つ。1 頁に収めると使い方が 1 万字を超え、読みたい所を見つけにくいため。

| 章・頁 | 節 | 言うこと |
| --- | --- | --- |
| **はじめに** `index.md` | areka でできること | ゴースト・シェル・バルーンとは何か、できることの要点、α 版であること。ぱすたさんの名乗りと顔の絵 |
| | 動くパソコン | Windows 11 以降の 64 ビット版（x64・arm64）。Windows App Runtime は無くても動くが、入れると増える機能がある（詳しくは入れ方） |
| | 最初に出るゴーストと、わたしへの切り替え方 | 最初は「えも？？」が出る。右クリック →「ゴースト」→「窓際のぱすたさん」 |
| | 自分の版の調べ方 | 「情報」→「バージョン情報」。項目が無ければ 0.3.0 以前。上げ直すか、手元の説明書 `README.txt` を開く（winget で入れた 0.1.0〜0.3.0 は `areka --help` でも開ける） |
| | 版の印の読み方 | 「0.4.5 から」の見本と、印が無い説明は 0.4.0 から使えること |
| **入れ方** `install.md` | どちらで入れるか | zip と winget の違い（置く場所・起動のしかた・上げ直し）を表で |
| | zip で入れる | 展開する・開く・上げ直す・外す。署名が無いことによる警告もここ |
| | winget で入れる | 入れる・新しいターミナルで `areka`・上げ直す・外す。winget に載るまで日数がかかること |
| | 管理者の端末で使うとき | `0x8a15007d` の原因と対処。`--scope machine` で全員向けに入れる方法と、ゴーストと記憶は利用者ごとに残ること |
| | 「Review PATH for …」と出たら | 入っている間は消さない。外した後の残りは消してよい |
| | Windows App Runtime | 有ると変わる所の一覧と入手先 |
| | 0.0.2 から上げ直す方へ | 消える物と、先に写すフォルダ。外した後に残るフォルダ |
| | 外した後に残る物 | 利用者ごとの置き場と、その消し方 |
| | `cargo install` では入らない理由 | 必要なファイルが付いてこない |
| **使い方** `usage.md` | 起動する | 開き方、2 回目からの復元、きれいに終わらなかった次の起動 |
| | 終了する | メニュー・Alt＋F4・複数のとき・反応しないとき |
| | タスクバーのボタン | 1 つだけ出る。「ウィンドウを閉じる」は「すべて終了」と同じ |
| | 通知領域のアイコン | 右クリック・左クリック・見失ったときの使い方 |
| 右クリックメニューと窓 `usage-menu.md` | メニューの項目 | 13 項目と下の段を表で。詳しい説明が別に在る項目はリンク |
| | 位置を戻す | 2 つの初期化とキー操作 |
| | 設定の窓 | 2 つのページで決められることと、効く時期。部品の並びは書かない |
| | 大きさを変える | 表示倍率・バルーンの連携・400% の上限 |
| | 説明書の窓 | 探す順・Markdown・画像・リンク・拡大率・途中切り・Windows App Runtime が無いとき |
| | バージョン情報の窓 | 2 つのタブと「報告の情報を写す」 |
| ゴースト・シェル・バルーン `usage-ghosts.md` | `.nar` を入れる | メニュー・落とす・利用条件の画面 |
| | 切り替える | ゴースト・シェル・バルーンのそれぞれ。失敗したときの戻り方 |
| | フリーシェルを使う | 入れ方・着替え方・入る場所・更新・見た目が変わる範囲・記憶 |
| | 更新する | 手順・成功と更新無し・選べないとき |
| 複数のゴースト `usage-multiple.md` | もう 1 体呼ぶ | 呼び方・印・次の起動の並び |
| | 交代モード | 入り切り・15 秒・切り替えと「呼ぶ」・終了・次の起動 |
| 置き場と記憶 `usage-folders.md` | 置き場とは | 直下の 3 つのフォルダ・探す順・新しく入る先 |
| | 置き場を足す・先頭にする・外す | 手順と、選べないとき |
| | SSP のゴーストを使う | 3 つの手順・同時に起動しない注意・ネットワークのドライブ |
| | 利用者ごとの置き場 | 使うとき・同梱の物の写し・`AREKA_USER_ROOT` |
| | 環境変数で置き場を渡す | `AREKA_ROOT` |
| | 記憶の場所 | 2 つの形の場所を表で。消すとどうなるか |
| | 記憶のファイル | 名前・前の版からの取り込み・古い版へ戻すとき |
| **困ったとき** `trouble.md` | 起動しない・入れられない | 署名・管理者として起動・`.nar` が入らない・フリーシェルが入らない |
| | 出ない・消えない | 通知領域のアイコン・フリーシェルが一覧に出ない・キャラクターが見つからない |
| | 更新で困ったとき | 元に戻せなかったとき・新しい中身が出ないとき |
| | 今の areka でできないこと | 表情や演出の欠け・SSTP・SAORI。台本と更新に関わる制限は 1 行ずつ挙げ、詳しくは作者の章へリンク |
| | 記録のファイル | 場所・日数・変え方・入る個人の情報・渡す前の確かめ |
| | 動く絵が動かないとき（動く絵の上限） | 3 つの上限と 2 通りの変え方 |
| **Claude Desktop とつなぐ** `claude-desktop.md` | 初めてつなぐ | 4 つの手順 |
| | つながらないとき | 起動の順・番号・フォルダを動かしたとき・英語のエラー |
| | MCP のポート | 番号の決まり・変え方・中継への渡し方 |
| | つなぐ先と控え | この PC の中だけにつながること・控えの置き場と消し方 |
| | 大きさを AI から変える | 2 つの名前と値 |
| **起動オプション** `options.md` | 書き方 | `--名前 値`・`=`・短い形・位置の引数 |
| | 効く起動オプション | 11 個を表で。その後に 1 つずつ説明 |
| | 起動の前に入れる | `--install`・`callghost`・`deletesource`・`initial_install.nar` |
| | 何も書かずに起動する | `readonly` |
| | 待ち受け先を決める | `--sstp-listen` |
| | 受け取るだけで効かない・まだ扱わない | 全部の名前 |
| 絵の書き出し `options-dump.md` | 書き出す・7 つの起動オプション・ファイルの名前・CSV・終了コード・例 | `--offline-dump` の全部 |
| **ゴーストとバルーンの作者の方へ** `authors.md` | 開発中のフォルダを写さずに使う | エイリアス |
| | ゴーストの中のバルーン | 置ける場所・重なり・同梱のバルーンの行き先 |
| | バルーンの絵 | WebP・透明の扱い・`.pna`・相方の枠 |
| | 説明書のファイル | 使える画像とリンク・文字コードの決め方 |
| | 通知領域のアイコンの絵 | `icon` の探し方と使える形式 |
| | 台本と更新で SSP と違う所 | 更新のオプション・更新先の差し替え・取り寄せ・まとめの知らせ |
| | フリーシェルとパラレル | `doc/freeshell.md`・`doc/parallel-script.md` へのリンク |

- 見出しに版の印や記号を入れない。見出しの文字が番地になり、後で変えるとリンクが切れるため。
- 外の文書からは頁までを指し、見出しは指さない。日本語の番地は、文字だけの説明書では長く読みにくいため。
- 「まだ扱わない」に載せる名前: `--fmo-name`・`--ukagaka-link`・`--ssf`・`--offline-tool`・`--target-dir`・`--output`・`--guifont`・`--windowmode`・`--password`・`--dump-surface-option`・`--dump-animation`・`--option kiosk`。「受け取るだけ」は `bootunlock`・`standalone`・`layered`・`region`・`dpiaware`。短い形の `-f`・`-m`・`-s`（順に `--fmo-name`・`--ukagaka-link`・`--ssf`）も載せる。原稿を書くときに `parse.rs` の `TABLE` と照らす。

## 引っ越しの表

元は `a85c32afe` の `dist/README.txt`（666 行）。全部の見出しと、その中の項目のまとまりを載せる。「zip」は短くした説明書に残すことを表す。

| 節 | 項目 | 行き先 |
| --- | --- | --- |
| 冒頭 | areka とは | `index.md`・zip |
| | 「時点」の行 | zip だけ。マニュアルは `main` の動きを書くので要らない |
| 起動 | `areka.exe` を開く・winget では `areka` | `install.md`・`usage.md`・zip |
| | 隣のフォルダから選ぶ | `usage-folders.md` 置き場とは |
| | 最初のゴースト | `index.md`・zip |
| | ぱすたさんへの切り替え | `index.md`・zip |
| | 前回のゴースト・シェル・バルーン | `usage.md` 起動する |
| | 複数の並びの復元 | `usage.md` 起動する・`usage-multiple.md` |
| | 引数で決めた起動では復元も記憶もしない | `options.md` |
| | きれいに終わらなかった次の起動 | `usage.md` 起動する |
| 起動オプション | 前書き・書き方の 7 項目 | `options.md` 書き方 |
| | 効く 11 個 | `options.md`・zip（名前と 1 行） |
| | 位置の引数 | `options.md` 書き方・zip（1 行） |
| | 受けて何もしない・無視する | `options.md`（省いてある名前も足す） |
| | `--install` と `initial_install.nar`・例 | `options.md` 起動の前に入れる |
| | `--sstp-listen` | `options.md` 待ち受け先を決める |
| | `readonly`・例 | `options.md` 何も書かずに起動する |
| | `--offline-dump` の説明・ファイルの名前・CSV・終了コード・例 | `options-dump.md` |
| | `--offline-dump` と使う 7 個 | `options-dump.md`・zip（名前と 1 行） |
| 終了 | メニュー・Alt＋F4 | `usage.md`・zip |
| | 複数のとき・交代モード | `usage.md`・`usage-multiple.md` |
| | 反応しないとき | `usage.md`・zip（最初の手当て） |
| 右クリックメニュー | 出し方・見た目・ご案内・アイコン | `usage-menu.md`・`install.md` Windows App Runtime |
| | 13 項目の並び | `usage-menu.md` メニューの項目 |
| | 「ゴースト」「シェル」「バルーン」 | `usage-ghosts.md` 切り替える |
| | 「他のゴーストを呼ぶ」「交代モード」と下の 6 項目 | `usage-multiple.md` |
| | 交代モードで名前を省いた MCP の相手 | `claude-desktop.md` |
| | 「位置を戻す」 | `usage-menu.md` 位置を戻す |
| | 「ネットワーク更新」「インストール…」 | `usage-ghosts.md` |
| | 「置き場」と下の 5 項目 | `usage-folders.md` |
| | 「設定…」と下の 4 項目 | `usage-menu.md` 設定の窓（部品の並びは落とす。`reactor-compact-settings` で変わるため） |
| | 「説明書」と下の 7 項目 | `usage-menu.md` 説明書の窓・`authors.md` 説明書のファイル |
| | 「バージョン情報」と、Windows App Runtime が無いとき | `usage-menu.md`・`index.md` |
| | 「終了」「すべて終了」 | `usage.md` 終了する |
| | ゴーストが名前を決められる項目 | `usage-menu.md` メニューの項目 |
| 通知領域のアイコン | 増減・重ねた文字・右と左のクリック・出し直し | `usage.md` |
| | 絵の探し方・使える形式・`icon` が無いとき | `authors.md` |
| .nar の入れ方 | 全部 | `usage-ghosts.md`・zip（1 行） |
| 置き場 | 定義・既定・足し方・一覧・探す順・入る先 | `usage-folders.md` |
| | 利用者ごとの置き場の 7 項目 | `usage-folders.md`（中のフォルダに `shell` を足す） |
| | `AREKA_USER_ROOT` | `usage-folders.md`・zip（記憶の置き場） |
| | `AREKA_ROOT` の 3 項目 | `usage-folders.md` |
| | SSP のゴーストの 3 手順と 2 つの注意 | `usage-folders.md` |
| エイリアス | 書式・書き方・探す順・インストールと更新・記憶・`alias.txt` との違い | `authors.md` |
| ゴーストの中のバルーン | 7 項目 | `authors.md` |
| WebP のバルーン | 置き方・SSP との違い | `authors.md` |
| | 前の版から変わる 3 つ | `authors.md`。「前の版から」は落とし、今の動きとして書く |
| 更新のしかた | 6 項目 | `usage-ghosts.md` 更新する（フリーシェルを足す） |
| Claude Desktop からつなぐ | 前書きと 4 つの手順 | `claude-desktop.md` 初めてつなぐ |
| | 補足の 4 項目 | `claude-desktop.md` つながらないとき・つなぐ先と控え |
| MCP のポート | 番号の決まり・変え方・中継 | `claude-desktop.md` MCP のポート |
| 大きさの変え方 | 設定の窓・400%・その場で効く | `usage-menu.md` 大きさを変える |
| | MCP の 2 つの名前と値・断られる値 | `claude-desktop.md` 大きさを AI から変える |
| | `balloon.syncscale` | `authors.md` バルーンの絵 |
| 記憶の置き場 | 2 つの形の場所 | `usage-folders.md` 記憶の場所・zip |
| | 初めて使うときの写し・同梱の写しを上書きしない | `usage-folders.md` 利用者ごとの置き場 |
| | winget で外した後に残る物・0.0.2 の 2 項目 | `install.md` |
| | 記憶のファイルの 5 項目 | `usage-folders.md` 記憶のファイル |
| | 消したときの動き | `usage-folders.md` 記憶の場所・zip（1 行） |
| | 中継の控えの段落 | `claude-desktop.md` つなぐ先と控え（場所・できる時期・Microsoft Store 版・消してよい写しに分ける） |
| 記録のファイル | 役目・場所 | `trouble.md`・zip（最初の手当て） |
| | 名前・日数・書かない起動・変え方・入る情報・送らないこと | `trouble.md` |
| 入手のしかた | zip・winget・`cargo install` | `install.md` |
| 動く絵の上限 | 3 つの上限・2 通りの変え方・3 項目 | `trouble.md` |
| | 前の版から変わる 2 つ | `authors.md` バルーンの絵。今の動きとして書く |
| 既知の制限 | 署名・PATH | `install.md`・`trouble.md` |
| | Windows 11 の 64 ビット版だけ | `index.md`・zip |
| | 通知領域の 3 項目 | `trouble.md` |
| | 表現力・SSTP・SAORI | `trouble.md` 今の areka でできないこと |
| | 管理者として起動・`.nar-work` | `trouble.md` |
| | `.update-work`・位置の引数で始めたときの更新・表示していない物の更新 | `trouble.md` 更新で困ったとき |
| | 更新のオプション・更新先の差し替え・`.nar` だけの取り寄せ・一時フォルダ・まとめの知らせ | `trouble.md`（1 行ずつ）・`authors.md`（詳しく） |
| 同梱しているバルーン | 前書きと 2 つの紹介 | zip（変えない） |
| | 透明の扱い・`.pna`・相方の枠 | `authors.md` バルーンの絵 |
| 同梱物とライセンス | 全部 | zip（1 字も変えない） |

「上の／下の「…」を参照」は、行き先の章へのリンクに替える。落とすのは「時点」の行・設定の窓の部品の並び・「前の版から」という言い方の 3 つだけ。

**`main` で増えた説明の追いかけ方**
- この表に反映し終えた `main` のコミットを、この節に「反映済み: `<SHA>`」と書いておく。今は **反映済み: `a85c32afe`**。
- `main` を取り込むたび（`/kiro-complete` の中の取り込みも含む）に、先に `git diff <反映済み> origin/main -- dist/README.txt` を見る。差が在れば、表に足し、行き先の章か zip に残す文へ書いてから、SHA を進める。
- `dist/README.txt` を短くした後の取り込みで衝突したら、短くした側を採る。ただし、上の差分の説明を行き先へ書き終えてからにする。衝突しなくても、差分は毎回見る。

## 短くした zip の説明書

BOM つき UTF-8・LF・`■` の見出しを保つ。文は今までどおりの平易なですます調で、ぱすたさんの口調にはしない。

| 見出し | 中身 |
| --- | --- |
| areka（α 版）をお使いになる方へ | areka とは・「この説明書は YYYY-MM-DD 時点の内容です。…」の行（形を変えない）・対応する OS・詳しい説明はマニュアル `https://ekicyou.github.io/areka/` に在ること |
| ■ 起動 | `areka.exe` を開く・winget では新しいターミナルで `areka`・最初は えも？？・ぱすたさんへの切り替え・`.nar` の入れ方の 1 行 |
| ■ 終了 | メニューの「終了」「すべて終了」・Alt＋F4 |
| ■ 困ったとき | 反応しないときの終わらせ方・起動時の警告・キャラクターが見つからないとき・記録のファイルの場所・マニュアルの「困ったとき」の URL |
| ■ 起動オプション | 11 個と、`--offline-dump` と使う 7 個の名前と 1 行ずつの説明・位置の引数の 1 行・マニュアルの章の URL |
| ■ 記憶の置き場 | 2 つの形の場所（areka・ゴースト・シェル・バルーン）・**変え方**・消すとどうなるか |
| ■ 同梱しているバルーンについて | 今の前書きと 2 つの紹介をそのまま |
| ■ 同梱物とライセンス | 今の文をそのまま |

「■ 記憶の置き場」の変え方には、次を書く。

- zip を展開して使っているときは、areka のフォルダごと書ける場所へ動かす。フォルダの中の記憶も一緒に移る。`%LOCALAPPDATA%\areka\` に在る記憶は移らない。
- 環境変数 `AREKA_USER_ROOT` に書けるフォルダを設定して起動すると、そこを使う。コマンドプロンプトの例を付ける。
- ゴーストの記憶はゴーストのフォルダの中に在るので、ゴーストを置いた場所を書けるようにする。

これで、記憶を書けないときの知らせが案内する節に、変え方が実際に在るようになる。

**短くした後の確かめ**
- 「■ 同梱物とライセンス」から終わりまでが、短くする前とバイトで同じ。
- 「時点」の行が 1 つだけ在り、先頭が BOM。マニュアルの URL が在る。
- `parse.rs` の効く名前の全部が在り、`extra-ghost` が無い。
- `cargo test -p areka-session alert` と `cargo test -p areka cli`、`pwsh -NoProfile -File tools/package.ps1` が通る。

## 執筆の決まりと章の仕上げ

### `book/AUTHORING.md` の節

1. **この文書の役目**: マニュアルを書く人が読む。頁には出ない。
2. **声**: 一人称「わたし」・読者「貴方」・名前「ぱすた」。言ってよいこと・言わないこと・名乗り・人物を書いてよい範囲。「ぱすた開発」との相談で決まった結論を書く。非公開の文書の文は写さない。
3. **文体の使い分け**: 章の入り・つなぎ・補足は声を出す。手順・警告・表・コマンドは声を出さず、1 つの項目に 1 つの動作。
4. **基準の見本**: 「入れ方」の冒頭と手順 1 つ。相談の後の文に差し替える。
5. **章の型**: この章で分かること → 節ごとの手順と説明 → 次に読む章。
6. **台詞の書き方**: 短い一言を本文に混ぜるだけで、吹き出しの部品や掛け合いは使わない。
7. **版の印**: 付け方と置く場所（下の「版の印」）。
8. **絵**: 写してよい物・代替テキスト・作者の表記。
9. **今の動きだけを書く**: 経緯・開発の内輪の語・spec の名前・内部用の起動オプションを書かない。
10. **チェックリスト**: 事実の突き合わせ・`yomiyasu`・下読み・`node book/tools/build.mjs`。

### 版の印

- 形は太字の **【0.4.5 から】**。CSS は足さない。
- 置く場所は、節の全体なら見出しのすぐ下の段落の頭、一部だけなら段落・箇条書き・表のセルの頭。見出しには入れない。
- 書く版は、その説明が `main` に入る時点で次に出す予定の版。
- 0.4.0 までの機能には付けない。版が公開された後も消さない。
- 予定と違う版で出ることになったら、版の列を動かした spec か棚卸で印を直す。`/release` の手順には足さない。

### 章の仕上げ

1. **事実の突き合わせ**: コマンド・画面の名前・パスを、コードか実機と照らす。
2. **推敲**: `yomiyasu` を文書の種類「マニュアル」でかけ、差分を読み比べる。意味・条件・手順の数と順・警告の強さが変わる直しと、口調を均す直しは採らない。
3. **下読み**: 事情を知らないサブエージェントに、その頁だけを渡す。分からない語と手が止まった手順を挙げさせて直す。

### 絵

| ファイル | 中身 | 置く頁 | 表記 |
| --- | --- | --- | --- |
| `img/pasta-face.png` | ぱすたさんの顔（公開済みの `icon.png` の写し・256×256） | `index.md` | 原画・差分: TH様（今日のタンブラー） |
| `img/emo2-boot.png` | えも？？ の起動の挨拶（`doc/images/emo2-boot.png` の写し） | `index.md` | シェル: ゆゆぴか様・大槻様／バルーンの素材: フキダシデザイン |
| `img/pasta-boot.png` | ぱすたさんが縦書きのバルーンで話す所（新しく撮る） | `index.md` | 原画・差分: TH様（今日のタンブラー） |
| `img/menu.png` | 右クリックメニュー（新しく撮る） | `usage-menu.md` | メニューだけを切り取り、キャラクターは写さない |

- 新しい 2 枚は、`tools/package.ps1` で組んだ zip を `target/` の下に展開した areka で撮る。同梱のゴーストとバルーンだけが写る。
- 表記は絵のすぐ下に書く。設定の窓は写さない。

## 入口の文書とこれからの決まり

**`README.md`**
- 「これは何か」: 構想として `doc/pasta-profile.md` を案内する 1 項を消す。
- 「いまできること」: 日付を消す。複数のゴースト・交代モード・フリーシェル・表示倍率・説明書の窓・Claude Desktop とつなぐことを足す。制限の案内は `trouble.html` へ替える。動作を確かめたゴーストの表は残す。
- 「入手と起動」: zip と winget の入れ方・対応する OS・`cargo install` では入らないことを要点だけにする。通知領域とメニューの細かい説明は消し、マニュアルへのリンクで案内する。
- 「構成」: MCP のツールの「7 本が動き…これから」を、10 本が動き、独自のツール `check_script`・`set_property`・`wait_user_response` も在るという文に直す。
- ライセンスの節の `dist/README.txt` へのリンクは残す。

**winget の案内文**: 起動のしかた・後から入れた物の置き場・0.0.2 の注意は今の文のまま、最後に「詳しい説明は https://ekicyou.github.io/areka/ にあります。」（英語は「The full manual (in Japanese) is available at https://ekicyou.github.io/areka/ .」）を足す。値は引用符の無い 1 行の YAML なので、「: 」（コロンと空白）を書かない。書くとマニフェストが読めなくなり、`/release` が Release を公開した後の winget の段で初めて止まる。利用者に届くのは、次に winget へ出す版から。

**`structure.md` に足す決まり**（基準はここ 1 か所）
- 利用者向けの説明は `book/src/` のマニュアルの章に書く。文書の置き場は `doc/` だけという決まりの例外。
- 利用者に見える動きを変える spec は、着地までに章を直す。`dist/README.txt` に残る起動・終了・最初の手当て・起動オプションの 1 行・記憶の置き場・同梱物に関わるときは、その行も直す。
- まだ公開していない機能には版の印を付ける。付け方は `book/AUTHORING.md`。出す版の予定を動かした spec か棚卸は、印も直す。
- 未着手の spec の文書に「`dist/README.txt` に書く」とあれば、「マニュアルの章に書く」と読み替える。

## Error Handling

| 起きること | 扱い |
| --- | --- |
| リンク・絵・検索の違反 | 全部を出して終了コード 1。`deploy` は動かず、前の頁が残る |
| mdBook の取り寄せに失敗 | 検査が失敗する。Actions の画面から回し直す |
| mdBook の出力の形が変わった | 索引のファイルが見つからない例外で止まる |
| 検査は通り、公開だけ失敗 | 落ちた段だけを回し直す |
| 公開した頁に誤り | 原稿を直す PR を `main` に入れる。リリースは待たない |

## Testing Strategy

- **試験**: `node --test book/tools/build.test.mjs`（上の「試験」。1.3, 1.4, 1.6, 8.3, 8.4）。
- **組み立てと検査**: `node book/tools/build.mjs` を章を足すたびに実行する。検索は本文の語の総当たり（1.3, 1.4, 8.5）。
- **ブラウザ**: 組んだ出力を手元で配信し、目次・検索（日本語・`--sstp-listen`・`%LOCALAPPDATA%`）・絵を 1 回見る（1.1〜1.5）。
- **ワークフロー**: `pwsh -NoProfile -File tools/encoding-check.ps1`。PR で `check` が緑になり、`deploy` が飛ばされることを見る（8.2, 8.7）。
- **引っ越し**: 表の行ごとに、行き先の頁に説明が在ることを、書いた人と別のサブエージェントが古い全文と読み比べる（10.1, 10.2, 10.6）。
- **zip の説明書**: 上の「短くした後の確かめ」（9.1〜9.9）。
- **winget の案内文**: 雛形に仮の値を入れた写しを `target/` の下に作り、`winget validate` が終了コード 0 で終わること（11.3）。
- **全体テスト**: `/kiro-complete` の 1 回だけ。

## Migration Strategy

```mermaid
graph TD
    Tool[1 tools and workflow] --> Auth[2 AUTHORING and sample]
    Auth --> Talk[3 consult pasta session]
    Talk --> First[4 install usage trouble]
    First --> Rest[5 other chapters]
    First --> Winget[winget commands to developer]
    Rest --> Entry[6 README winget notes and rules]
    Winget --> Short[7 merge main and shorten zip README]
    Entry --> Short
    Short --> Read[8 pasta session proofreading]
    Read --> Done[9 developer approval and PR]
```

1. **器**: `book.toml`・`search.js`・`build.mjs`・試験・`manual.yml`。原稿は目次と短い頁だけ。
2. **執筆の決まりと見本**: `AUTHORING.md` と、「入れ方」の冒頭と手順 1 つ。
3. **相談**: 見本と声の節を「ぱすた開発」のセッションへ送り、口調を決める。Requirement 6 と違う結論なら、requirements.md と `AUTHORING.md` を直してから進む。
4. **先に書く章**: 入れ方・使い方・困ったとき。章ごとに 3 段の仕上げまで済ませる。
5. **残りの章**: はじめに・Claude Desktop・起動オプション・作者の方へ。頁が別なので並べて書ける。
6. **入口と決まり**: `README.md`・winget の案内文・steering・スキル・`doc/`。
7. **引っ越しの締め**: `main` を取り込み、「`main` で増えた説明の追いかけ方」のとおりに表へ足し、全部の行き先が書けたことを確かめてから `dist/README.txt` を短くする。
8. **下読み**: 全部の原稿の声・人物・台詞を「ぱすた開発」に見てもらい、直す。
9. **承認と公開**: 開発者の承認の後に `/kiro-complete`。

### winget の確かめ（実装の後半に 1 回で頼む）

確かめ済みなのは、管理者の端末での `0x8a15007d`・`--scope machine` で入ること・PATH の知らせ。次は確かめていないので、開発者に頼む。渡すときは、打つコマンド・見る所・終わった後の戻し方を手順の中に全部書く。

| 確かめること | 端末 | 主なコマンド |
| --- | --- | --- |
| 1. 使える版と今の状態 | ふつう | `winget show Areka.Areka.Portable --versions`・`winget list Areka.Areka.Portable` |
| 2. 利用者ごとの物を外す | 管理者 | `winget uninstall Areka.Areka.Portable` |
| 3. 利用者ごとから全員向けへの入れ替え | ふつう → 管理者 | 外してから `winget install Areka.Areka.Portable --version <winget に在る 2 番目に新しい版> --scope machine` |
| 4. 全員向けのままの上げ直し | 管理者 | `winget upgrade Areka.Areka.Portable`（付けない形で止まるなら `--scope machine`） |
| 5. 全員向けの物をふつうの端末から上げる・外す | ふつう | `winget upgrade` と `winget uninstall` |

`winget upgrade --all` は、ほかのアプリも上げてしまうので頼まない。返事が無い動きは頁に載せずに進める。古い版が残っていないと上げ直しは試せないので、4 と 5 の前に毎回、版を指定して古い版を入れておく。最後に、頼む前と同じ入れ方と版へ戻す。

### マージの前と後

`/kiro-complete` は PR を作るとそのまま squash マージし、spec ごとの指示を探す段を持たない。そこで、次の 4 つをコマンドのまま、完了の承認を開発者に頼む文と、PR の本文の下書きに書いておく。下書きを用意するのは、最後のタスクの仕事にする。この spec だけの段で、共通の手順は変えない。

1. `main` を取り込む前に、「`main` で増えた説明の追いかけ方」の差分を見る。
2. PR を作った後、`gh pr checks <番号>` に `check` が出るまで待つ。作った直後は、検査がまだ登録されていないことがあり、`no checks reported` を出して終了コード 1 で終わる。
3. `gh pr checks <番号> --watch` を実行し、終了コード 0 のときだけ squash マージする。`main` は、検査が失敗していてもマージできてしまうため。
4. マージの後、`manual.yml` の `deploy` が成功し、`https://ekicyou.github.io/areka/` が開いて検索できることを見る。

## Requirements Traceability

| Requirement | 実現する所 |
|-------------|------------|
| 1.1, 1.2 | `SUMMARY.md`・`index.md`・「目次と各節」 |
| 1.3, 1.4 | `search.js`・`build.mjs` の 4 と 5 |
| 1.5 | GitHub Pages の静的な頁 |
| 1.6 | `build.mjs` の 2・「絵」 |
| 1.7 | `AUTHORING.md` 9・`build.mjs` の 2 |
| 2.1, 2.2, 2.3 | `index.md` |
| 2.4, 2.5, 2.6, 2.7, 2.8, 2.9, 2.10 | `install.md` |
| 2.11 | 「winget の確かめ」 |
| 3.1 | `usage.md` と下の 4 頁 |
| 3.2 | `usage-multiple.md` |
| 3.3 | `usage-ghosts.md` |
| 3.4, 3.8 | `usage-menu.md` |
| 3.5, 3.6, 3.7 | `trouble.md` |
| 4.1 | `claude-desktop.md` |
| 4.2, 4.3 | `options.md`・`options-dump.md` |
| 4.4, 4.5, 4.6 | `authors.md` |
| 5.1 | 章の仕上げ 1・`manual.yml` の `main` からの公開 |
| 5.2, 5.4 | 「版の印」 |
| 5.3 | `index.md` 自分の版の調べ方 |
| 6.1, 6.2, 6.3, 6.4, 6.5, 6.6, 6.7 | `AUTHORING.md` 2・3・6 |
| 6.8, 6.9 | 「絵」 |
| 7.1, 7.2 | 「`book/AUTHORING.md` の節」・Migration 2 |
| 7.3, 7.7, 7.8 | Migration 3・8・9 |
| 7.4, 7.5, 7.6 | 「章の仕上げ」 |
| 8.1, 8.2, 8.6, 8.7 | `manual.yml` |
| 8.3, 8.4, 8.5 | `build.mjs` の 2・3・5 |
| 9.1, 9.2, 9.4, 9.5, 9.6, 9.7 | 「短くした zip の説明書」 |
| 9.3 | `help.rs` は変えない（ファイルの名前を保つ） |
| 9.8 | `tools/package.ps1` は変えず、通ることを確かめる |
| 9.9 | 「時点」の行の形を保つ・`procedure.md` 2.2 |
| 10.1, 10.2, 10.5, 10.6 | 「引っ越しの表」・Testing Strategy の引っ越し |
| 10.3, 10.4 | Migration 7・9（1 つの PR） |
| 11.1, 11.2 | `README.md` |
| 11.3 | winget の案内文 |
| 11.4, 11.5, 11.6 | `structure.md` に足す決まり |
| 11.7 | `kiro-next` の `SKILL.md` |
| 11.8 | `doc/archive/pasta-profile.md` |

## Risks

- **RISK: 相談や下読みの返事が遅れる**。3 は後の章の全部が待つので、器と並べて早く送る。待つ間に、章ごとの事実の突き合わせ・絵を撮ること・6 の入口と決まりを進める。
- **RISK: mdBook の版を上げると検索が壊れる**。版を固定し、上げたときは検査が見つける。読み込みの順が原因の壊れ方は、頁のスクリプトの順の検査が見つける。

# Requirements Document

## Project Description (Input)
**困っている人**: MSIX 版の areka をストアに出す開発者と、MSIX 版の areka を Claude Desktop とつなぐ利用者。

**今の状態**: MSIX 版のマニフェストは、アプリケーション（`<Application>`）を 2 つ登録している。areka 本体と、Claude Desktop が起こす中継 `areka-mcp-bridge.exe` である。Windows App Certification Kit（WACK）は「アプリケーション数」を `FAIL` にし、Microsoft の文書にも、複数のアプリを含むパッケージはストアの認定を通らないと書かれている。公開した後に中継の起こし方を変えると、Claude Desktop に登録済みの設定が切れる。

**変えること**: `areka.exe` に決まった引数を付けて起こすと、中継としてだけ動くようにする。MSIX 版のアプリケーションと別名を `areka.exe` の 1 つずつにし、ストアへの初回の提出より前に終える。

詳しくは `brief.md` にある。末尾の「棚卸66の再測定」が、それより前の記述より新しい。

## Introduction
この spec は、`areka.exe` を Claude Desktop 向けの中継としても起こせるようにし、MSIX 版のアプリケーションを 1 つにする。`brief.md` の「決めたこと」は、ここで決め直さない。「提案（未決）」と、ソースを読んで分かった未決の点は、末尾の「議論で決めたこと」のとおりに決めた。

この文書で使う語:

- **中継**: Claude Desktop と、動いている areka の間で、MCP の要求と応答を受け渡す働き。
- **中継の引数**: `areka.exe` を中継として起こすための起動オプション。名前は `--mcp-bridge` で、短い形は無い。
- **中継としての起動**: `areka.exe` に中継の引数を付けた起動。
- **ふつうの起動**: 中継の引数を付けない `areka.exe` の起動。
- **今の中継**: この spec の前の `areka-mcp-bridge.exe`。
- **控え**: 中継が areka から受け取った答え（areka の情報とツールの一覧）を保存したファイル。
- **別名**: パッケージが宣言する、版が変わっても同じ場所と名前で呼べる起動用の名前（App Execution Alias）。
- **登録のページ**: areka が `http://127.0.0.1:<番号>/api/mcp/help` で出す、設定例のページ。
- **zip 版**: MSIX 版でない areka のすべて。winget の Portable 版を含む。

## Boundary Context
- **In scope**:
  - `areka.exe` の中継の引数と、中継としての起動の動き。
  - `areka-mcp-bridge.exe` の動きを変えずに残すこと。
  - MSIX 版のマニフェストのアプリケーションと別名を 1 つにすることと、その検査。
  - 登録のページの設定例と案内。
  - マニュアル（`book/src/`）・`dist/README.txt`・`doc/msix-packaging.md` と、開発者向けの文書（要件 6.9）のうち、中継の起こし方に関わる所。
  - 実機の確かめ（Claude Desktop からの起動・大きさとメモリと起動の長さの比べ・WACK）。
- **Out of scope**:
  - 小さい入口のアプリから areka の本体を起こす形（「議論で決めたこと」の 7）。
  - 中継の答えと控えの中身を変えること、MCP のツールを足すこと。
  - SHIORI の補助の exe（areka が子として起こすので、アプリケーションに数えない）。
  - package identity の判定と、MSIX 版の記憶の置き場の決まり。
  - Partner Center の操作、`.msixupload` を下書きへ上げる試し、ストアへの提出、申請の文、CI。
  - Claude Desktop の設定ファイルへの書き込み（今と同じく、利用者が設定例を写す）。
- **Adjacent expectations**:
  - `msix-app-identity`（着地済み）の、記憶の置き場の決まりと MSIX 版かの判定をそのまま使う。同 spec の要件 5.1〜5.3（設定例に載せる中継の別名）は、この spec の要件 5 に替わる。
  - `msix-package-build`（着地済み）の要件 2.2・2.3 のうち、中継の項目と別名の決めは、この spec の要件 4 に替わる。
  - `msix-store-release` は、この spec の着地の後の形で、認定の手順の文と初回の提出を用意する。
  - `double-boot-guard` は、中継としての起動を、動いている areka に数えない。
  - `msix-notification-listener` は同じ起動の入口を触るので、この spec の着地の後に始める。

## Requirements

### Requirement 1: 中継としての起動
**Objective:** As a Claude Desktop から areka を使う利用者, I want `areka.exe` を中継としても起こせること, so that 中継専用のアプリを別に登録しなくてもつなげる

#### Acceptance Criteria
1. When 中継の引数を付けて `areka.exe` が起動される, the areka shall そのプロセスで中継だけを動かす。
2. While 中継としての起動である, the areka shall ゴースト・窓・トレイのアイコン・告知の画面を 1 つも出さない。
3. While 中継としての起動である, the areka shall 起動中の印を書かず、消さず、MCP の番号で待ち受けない。
4. While 中継としての起動である, the areka shall 控えのほかに、記憶の置き場のファイル（記録のファイルを含む）を作らず、書き換えず、消さない。異常終了のときも、今の中継と同じく、知らせのファイルを一時フォルダに書かない。
5. While 中継としての起動である, the areka shall 同梱のゴーストを写さず、`initial_install.nar` を入れず、Windows App Runtime の有無を確かめない。
6. When 中継の引数がほかの起動オプションやフォルダの指定と一緒に渡される, the areka shall 中継としてだけ動き、ほかの指定を効かせず、効かせなかったことを標準エラーに ASCII の warn で残す。
7. The areka shall 中継の引数の名前を、ほかの起動オプションと同じく、大文字と小文字を区別せずに読む。
8. If 中継の引数に `=` で値が付いている, then the areka shall 値を使わずに中継として動き、そのことを標準エラーに ASCII の warn で残す。
9. When 中継の引数を付けずに `areka.exe` が起動される, the areka shall この spec の前と同じ起動の動きをし、同じ起動オプションを受ける。

### Requirement 2: 中継と areka を同時に動かす
**Objective:** As a Claude Desktop から areka を使う利用者, I want 中継と areka をどちらから起こしても両方使えること, so that 起こす順を気にせずに済む

#### Acceptance Criteria
1. While areka がふつうの起動で動いている, when 中継としての起動がされる, the areka shall 中継を動かし、動いている areka を止めず、その記憶を変えない。
2. While areka が動いていない, when 中継としての起動がされる, the areka shall 今の中継と同じ答え（控えか、組み込みの一覧）を返す。
3. While 中継としての起動が続いている, when 利用者が areka をふつうに起動する, the areka shall 中継が居ないときと同じゴーストで起動し、「前回きれいに終わらなかった」とは扱わない。
4. When 中継が動いている間に areka が起動されるか、起動し直される, the 中継 shall 今の中継と同じく、起動し直さずに新しい areka へつなぐ。
5. While 中継としての起動が 2 つ以上同時に動いている, the areka shall それぞれの応答を混ぜず、控えを読める形に保つ。

### Requirement 3: 今の中継と同じ動き
**Objective:** As a すでに Claude Desktop とつないでいる利用者, I want 中継の起こし方が増えても動きが同じであること, so that 今の使い方をそのまま続けられる

#### Acceptance Criteria
1. While 中継としての起動である, the areka shall 標準入力から届いた行に、今の中継と同じ応答を標準出力へ返す。
2. While 中継としての起動である, the areka shall 標準出力へ応答の行だけを書き、記録をすべて標準エラーへ書く。
3. While 中継としての起動である, the areka shall 記録の絞りの既定と、環境変数（`RUST_LOG`・`AREKA_MCP_PORT`・`AREKA_PROFILE_DIR`・`AREKA_USER_ROOT`）の効き方を、今の中継と同じにする。
4. While 中継としての起動である, the areka shall 同じフォルダにある今の中継と同じ場所の控えを読み書きし、控えを使わない条件も同じにする。
5. When 標準入力が閉じる, the areka shall 今の中継と同じ上限（6 秒）のうちに、終了コード 0 で終わる。
6. If 標準入出力をつながずに中継としての起動がされる, then the areka shall 画面に何も出さずに終わる。
7. The zip 版の配布物 shall `areka-mcp-bridge.exe` を今と同じ名前と場所で含む。
8. When 利用者の登録済みの設定から `areka-mcp-bridge.exe` が起動される, the 中継 shall この spec の前と同じ応答・控え・終わり方をする。
9. The 自動テスト shall 要件 1〜3 のうち、areka の窓を出さずに確かめられる項目を、`areka.exe` を中継の引数付きで実際に起こして確かめる。リリース版の窓の作りでだけ現れる動き（3.6 と、標準入出力がつながること）は、自動テストでなく要件 7 の実機の確かめで見る。

### Requirement 4: MSIX 版のアプリケーションと別名
**Objective:** As a areka をストアに出す開発者, I want パッケージのアプリケーションが 1 つであること, so that アプリケーションの数を理由に提出を断られない

#### Acceptance Criteria
1. The MSIX パッケージ shall アプリケーションを `areka.exe` の 1 つだけ登録する。
2. The MSIX パッケージ shall 別名を `areka.exe` の 1 つだけ登録し、`areka-mcp-bridge.exe` の別名を登録しない。
3. When 利用者が別名の `areka.exe` に中継の引数を付けて起動する, the areka shall MSIX 版の package identity を持って、中継として動く。
4. The MSIX パッケージ shall `areka-mcp-bridge.exe` のファイルを含まない。ほかのファイルは、この spec の前と同じ並びで含む。
5. If マニフェストのアプリケーションか別名が 1 つでないか、`areka.exe` を指していない（一覧に出さず別名も持たない 2 つ目のアプリケーションがある形を含む）, then the 配布物の検査 shall 不合格にし、期待した値と見つけた値を印字する。
6. The 検査の自動テスト shall アプリケーションが 2 つの形、一覧に出さず別名も持たないアプリケーションが 2 つ目にある形、別名が 2 つの形、別名が違う exe を指す形を、それぞれ不合格と判定することを確かめる。
7. The MSIX パッケージ shall 表示名・アイコン・権限・依存・入れられる OS の下限・言語を、この spec の前と同じにする。

### Requirement 5: 登録のページの設定例
**Objective:** As a Claude Desktop から areka を使う利用者, I want 登録のページの設定例を写すだけでつながること, so that 起動の引数を自分で調べずに済む

#### Acceptance Criteria
1. While MSIX 版の areka が動いている, when 利用者が登録のページを開く, the areka shall Claude Desktop の設定例の `command` に別名 `areka.exe` の絶対パスを、`args` に中継の引数を載せる。
2. While MSIX 版の areka が動いている, if 登録のページを開いたときに別名 `areka.exe` が見つからない, then the areka shall warn をログに残し、5.1 と同じ設定例に、Windows の「アプリ実行エイリアス」で `areka.exe` を有効にする案内を添える。
3. While zip 版の areka が動いている, when 利用者が登録のページを開く, the areka shall 今と同じ `areka-mcp-bridge.exe` の絶対パスを載せ、`args` を載せない。
4. When areka が既定の候補の外の番号で待ち受けている, the areka shall 設定例の `env` に今と同じ形で番号を載せる。
5. The areka shall 登録のページの設定例を、そのまま写して正しい JSON になる形で出す。
6. The 登録のページ shall 中継の説明に、設定例の `command` と同じ exe の名前を書く。

### Requirement 6: 利用者向けの説明
**Objective:** As a Claude Desktop から areka を使う利用者, I want 自分の入れ方に合った設定と、2 つ並ぶ `areka.exe` の見分け方を知りたい, so that つなぎ間違えず、必要な方だけを止められる

#### Acceptance Criteria
1. The マニュアルの Claude Desktop の章 shall MSIX 版の設定例（別名のパスと中継の引数）、別名が切れているときの直し方、つながらないときに確かめる exe の名前を、zip 版と分けて書く。
2. The マニュアルの起動オプションの章 shall 中継の引数の名前と働きを書き、Claude Desktop が使う物なので利用者が打つ必要は無いことを書く。
3. The マニュアルの「反応しなくなったとき」の手順 shall タスク マネージャーに `areka.exe` の行が 2 つ以上あるときに、中継と、ゴーストを出している areka を見分ける方法を書く。
4. If 利用者が見分けられずに中継の行を止めた, then the マニュアル shall Claude Desktop を起動し直せばつなぎ直せることを、同じ手順の中で示す。
5. Where 中継としての起動が zip 版の `areka.exe` で使われている, the マニュアル shall 上げ直すときと外すときに、Claude Desktop を先に終わらせるよう案内する。
6. The マニュアル shall この spec で増えた機能の説明に、使える最初の版の印を付ける。
7. The `dist/README.txt` shall 起動オプションの一覧に中継の引数を 1 行で載せる。
8. The `doc/msix-packaging.md` shall 別名の説明、中継を確かめるコマンド、WACK の結果の表を、アプリケーションが 1 つの形に合わせる。
9. The 開発者向けの文書 shall 新しい起こし方と食い違わない。対象は、`doc/settings-map.md` の起動オプションの表、`.kiro/steering/structure.md` の中継と MCP サーバーと `cli/` の節、`.kiro/steering/tech.md` の tokio の項、`doc/ssp-mcp/bridge-diff-areka.md` が挙げる試験と定数の置き場、`.kiro/specs/msix-store-release/brief.md` の残る WACK の指摘とする。

### Requirement 7: 実機の確かめ
**Objective:** As a areka を配る開発者, I want 新しい起こし方が実機で動くことと、増える負担の大きさを知りたい, so that 公開の後に起こし方を変えずに済む

#### Acceptance Criteria
1. When 実装を始める, the 開発者 shall 別名の `areka.exe` へ標準入力から `initialize` を 1 行渡し、標準出力に応答の行だけが返ることを、マニフェストと説明を直すより先に確かめる。
2. When 7.1 の確かめができた, the 開発者 shall `areka.exe` の中継と `areka-mcp-bridge.exe` を同じ PC で比べ、起動から最初の応答までの時間、応答の後に待っている間のメモリ、`areka.exe` のファイルの大きさの増え方を記録する。
3. If 7.1 か 7.2 の結果が要件の前提と違う, then the 開発者 shall 設計を直してから、その結果に関わる実装を進める。`areka.exe` の中継が `areka-mcp-bridge.exe` より、待っている間のメモリ（専用メモリと、共有分を含む使用中のメモリのどちらか）で 30 MB 以上多いか、最初の応答で 1 秒以上遅いときも、前提と違うものとして扱い、実装を進める前に判断を仰ぐ。
4. When MSIX 版を実機で確かめる, the 開発者 shall 次の結果を `.kiro/specs/msix-single-application/` に記録する。
   - Claude Desktop が、登録のページから写した設定で中継を起こし、動いている areka のツールを使えること。
   - 中継が動いている間に areka を起動し、終わらせられること。
   - 中継の控えが、areka の記憶の置き場の下にできること。
   - 登録のページに、別名のパスと中継の引数が載ること。別名を切ると案内が出ること。
   - スタートメニューの areka の項目が 1 つだけであること。
   - 標準入出力をつながずに、リリース版の `areka.exe` を中継の引数付きで起こすと、画面に何も出さずに終わること。
5. When 直したパッケージを WACK に掛ける, the WACK の報告書 shall 「アプリケーション数」を `PASS` とする。
6. When WACK を掛け終える, the 開発者 shall `PASS` でない項目を、2026-12-25 の結果と比べて記録する。
7. The 開発の道具 shall 中継として動く `areka.exe` を、ゴーストを動かす areka と取り違えない。取り違える `tools/perf/check-quiet.ps1` は判定を変えず、使う前に Claude Desktop を終わらせるよう、その道具の説明に書く。

### Requirement 8: 着地の知らせ
**Objective:** As a ストアの下書きを試す担当, I want この spec の着地と結果を知らせてほしい, so that アプリケーションが 1 つの形で下書きの試しを始められる

#### Acceptance Criteria
1. When この spec が `main` に着地する, the 完了の手順 shall Claude Code のセッション「areka MSIX化・ストア公開・リリース自動化」へ、着地したコミット、areka の版、WACK の「アプリケーション数」の結果の 3 つを伝言で送る。
2. If 伝言が届かない, then the 完了の手順 shall 同じ 3 つを開発者に知らせる。
3. The 完了の手順 shall 下書きの試しの結果を、この spec の着地の条件に入れない。

## 議論で決めたこと

| 番号 | 議題 | 決めたこと | 理由と、ほかの答えで変わること | 要件 |
|---|---|---|---|---|
| 1 | 中継の引数の名前 | `--mcp-bridge`。短い形は作らない | SSP の起動オプションの一覧（SSP ヘルプ）と、areka の起動オプションの表に、同じ名前は無い（2026-12-27 に確かめた）。公開の後に変えると、登録済みの設定が切れる | 1.1 |
| 2 | ほかの起動オプションと一緒に渡されたとき | 書いた順によらず、`--help` と `--offline-dump` よりも中継を優先する | Claude Desktop が起こすので、窓やブラウザーを開くと利用者に理由が分からない。エラーで終わる形にすると、設定の書き間違いに気付きやすい代わりに、つながらなくなる | 1.6 |
| 3 | zip 版の `areka-mcp-bridge.exe` と設定例 | exe を残し、設定例も今のまま | 登録済みの設定が切れない。小さい exe で済み、ゴーストを動かす exe を Claude Desktop が掴まない。設定例を新しい形へそろえると、説明は 1 通りになるが、上の利点が無くなる | 3.7・5.3 |
| 4 | MSIX の中の `areka-mcp-bridge.exe` | ファイルも登録も外す | MSIX 版では使う場面が無く、起こし方を 1 つに絞れる。MSIX に入れない物の表（`tools/msix-common.ps1`）に名前を足し、その試しを直す。WACK の「DPIAwarenessValidation」の `WARNING` が消えるかは、報告書からは分からない | 4.4 |
| 5 | メモリと起動の長さの線 | 待っている間のメモリが 30 MB 以上多いか、最初の応答が 1 秒以上遅ければ、実装を進める前に開発者に示す | 線は実測から出した値でなく、相談する目安である。今の中継の値も記録に無い | 7.2・7.3 |
| 6 | 静かさの確かめの道具（`tools/perf/check-quiet.ps1`） | 判定は変えず、説明に書く | `areka` という名前のプロセスが在るだけで「静かでない」とするが、開発機の中継はふだん `areka-mcp-bridge.exe` なので、当たる場面が少ない | 7.7 |
| 7 | MSIX の入口にする exe | 本体の `areka.exe` を入口にし、中継も兼ねさせる。「areka」という名前の小さい入口のアプリが、目的に合わせて中継として動くか本体を起こす形は、この spec では作らない | 小さい入口の形は、本体が大きくなったときか、7.2 の測りが 7.3 の線を超えたときに考える。中継が軽いままで、本体とプロセスの名前で見分けられる代わりに、ふつうの起動も入口を通る。起動オプション・標準出力・終了コードの受け渡しと、入口が起こした本体が MSIX 版と判定されるかの確かめも要る。別名 `areka.exe`・中継の引数・アプリケーションの `Id` を変えなければ、後で切り替えても登録済みの設定は切れない見込み（未確認） | 1.1・4.1・7.3 |

## まだ測っていないこと
- `areka.exe` を中継として起こしたときと `areka-mcp-bridge.exe` の、メモリと起動の長さの比べ。`brief.md` は要件の段で示すよう求めているが、以前の spec の記録に値は見つからず、`areka.exe` の中継はまだ無い。要件 7.2 で測る。
- 別名の `areka.exe` から起こしたときに標準入出力がつながること。同じ窓の作りの `areka-mcp-bridge.exe` の別名では、2026-12-25 につながった（`completed/msix-package-build/research.md` 11.2 の W4）。要件 7.1 で確かめる。
- Claude Desktop が、引数の付いた設定で別名を起こせること。引数の無い `areka-mcp-bridge.exe` の別名は起こせた（`completed/msix-app-identity/verification/real-machine.md`）。要件 7.4 で確かめる。
- Claude Desktop が起こした MSIX 版の中継から、動いている areka へつながること。要件 7.4 で確かめる。

次は、中継の動きを変えないために設計で確かめる。

- 控えの場所は、中継の隣に `areka.exe` が在るかで決まる。`areka.exe` で起きたときは自分自身が見つかるので、ソースの上では今の中継と同じ場所になる。
- areka は、起動オプションを読む前に、異常終了の知らせと記録の用意をする。中継への分かれ道は、それより前に要る。

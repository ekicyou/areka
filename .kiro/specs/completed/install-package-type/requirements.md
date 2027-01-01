# Requirements Document

## Project Description (Input)
SSP 専用の「複数インストール用パッケージ」（`install.txt` に `type,package` と書き、その下にゴースト 2 体やゴーストとバルーンなどを、それぞれの `install.txt` つきで束ねた書庫）を areka に投げ込むと、書庫ごと断られる。利用者は束ねた物を 1 つも入れられず、作者は束ねて配る形を areka の利用者向けに使えない。

この spec は、パッケージの書庫を受け入れ、束ねた中身を 1 つずつ、単体の書庫と同じ手順で入れる。結果は 1 回のインストールとしてゴーストへ知らせる。`install.txt` の `bootghost` を読み、起動の途中でパッケージを入れたときに、起こすゴーストの名前として使う。詳細は `brief.md`。

## Introduction
優先度の区分は C、版の段は「いつか」。今は断って記録も残るので、壊れてはいない。正典にある入れ方の 1 つが使えないだけである。

正典に書かれていない動きは、Windows の PC で SSP 2.9.53 を測ってから決めた。測った結果と、SSP と違うまま残す所は `verification/ssp-measure.md` にある。

この文書で使う語:
- **パッケージ**: 最上位の `install.txt` に `type,package` と書かれた書庫。
- **中身のフォルダ**: パッケージの最上位の直下にあり、直下に `install.txt` を持つフォルダ。
- **中身**: 中身のフォルダ 1 つ分。そのフォルダを最上位とする単体の書庫と同じに読む。
- **単体の書庫**: パッケージでない今の書庫（種別は `ghost`・`shell`・`freeshell`・`supplement`・`balloon`）。
- **一部だけ入った**: 中身が 1 つ以上入り、入らなかった中身も 1 つ以上ある終わり方。
- **起動の途中のインストール**: `--install` と `initial_install.nar` による、ゴーストを選ぶ前のインストール（完了 `install-before-boot`）。

## 調べて分かったこと
2026-12-23 に ukadoc と SSP ヘルプ、`23fc674` のコードを読んだ。SSP の動きは 2026-12-31 に 2.9.53 で測った。

| 事柄 | 分かったこと | 根拠 |
|---|---|---|
| パッケージの形 | 最上位にパッケージ用の `install.txt`、その下のフォルダごとに中身用の `install.txt` を置く。中身は「単独でもアーカイブにできるような通常のインストール構造」 | ukadoc「インストール」「配布用ファイルの作成」 |
| パッケージの `install.txt` | `name` と `type` は必須。`directory` は要らない | ukadoc「install.txt」 |
| 相手の決まった中身 | 「指定先がバラバラのものを一緒にしてしまわないように注意」 | ukadoc「配布用ファイルの作成」 |
| `bootghost` | 「type,packageのみ有効。initial_install.narまたはnar関連付けからSSPを起動した際に、起動すべきゴーストのディレクトリ名を指定する。」（SSP 2.7.52） | ukadoc「install.txt」 |
| 結果の知らせ | `OnInstallCompleteEx` は、複数の識別子・名前・場所をバイト値 1 で区切って載せる。`OnInstallComplete` は「1回のインストールで同時に入った物のうち先頭の2件」 | ukadoc「SHIORI Event」 |
| 識別子 `package` | 識別子の一覧の「SSP専用」に `package` がある。どのイベントで使うかは書かれていない。SSP は、完了のイベントの先頭の 1 件に、識別子 `package`・パッケージの `name`・書庫のフルパスを載せる | ukadoc「インストールの識別子」・`verification/ssp-measure.md` |
| SSP の断りの知らせ | 中身が 1 つでも入れば、入らなかった中身を知らせない。1 つも入らなければ、`accept` の違いがあるときは `OnInstallRefuse`、無いときは `OnInstallFailure` を 1 件だけ送る。`OnInstallFailure` の理由は、中身が 0 のときも、測った 4 種類の失敗でも `unsupported` | `verification/ssp-measure.md` の 6.2（`refused-head`）と 6.4（`all-refused`・`empty-package`・`fail-` で始まる 10 の場面） |
| 書かれていない事 | 中身を入れる順・1 つが入らないときの残り・イベントの回数・入れ子のパッケージ・`install.txt` の無いフォルダ・`bootghost` のゴーストが無いとき | ukadoc と SSP ヘルプに見当たらない |
| 今の areka の断り方 | `type,package` は「対応していない種別」として断り、ゴーストへ `OnInstallFailure`（`unsupported`）を送る | `crates/areka-nar/src/manifest.rs` の `parse_kind`・`crates/areka/src/install/judge.rs` の `failure_word` |
| 上書きの確かめ | areka は、すでに入っている物への上書きを利用者に聞かない。聞く画面は利用条件（`terms.txt`）だけ | `crates/areka/src/install/procedure.rs`・`book/src/options.md` |
| 書庫が 2 本以上の依頼 | 1 本が入らなくても次の書庫へ進む。全部が入ったときだけ `OnInstallCompleteAll` を送る | `procedure.rs` の `run_order`・`doc/compat-architecture.md` |
| 起動の途中のインストール | 受け取るゴーストが居ないので、イベントは送らず、`accept` を持つ書庫は入れない | 完了 `install-before-boot`・`book/src/options.md` |
| `callghost` | 最後に入ったゴーストを、起動した後に 2 体目として 1 回呼ぶ。1 体目の選び方は変えない | `crates/areka/src/install/startup_call.rs`・`book/src/options.md` |

## Boundary Context
- **In scope**:
  - `type,package` の受け入れと、中身ごとの `install.txt` の読み。
  - 中身を 1 つずつ入れる手順と、入らない中身があるときの続け方。
  - ゴーストへの結果の知らせ、利用者への警告の画面、記録。
  - `bootghost` の読みと、起動の途中のインストールでの使い方。
  - `initial_install.nar` と `deletesource` で、一部だけ入ったパッケージを消すかどうか。
  - 決定論のテスト、実機の確かめ、説明書 `book/src/{usage-ghosts,trouble,options}.md`・対応表 `doc/compat-architecture.md`・網羅台帳の行（書き換えは実装のとき）。
- **Out of scope**:
  - 単体の書庫の入れ方の決まり（`accept` の照合・置き場・上書き・`refresh`・利用条件・同梱のバルーン）を変えること。
  - `plugin`・`headline`・`language`・`calendar skin`・`calendar plugin` の受け入れ。中身に書かれていても断る。
  - パッケージを作る機能と `developer_options.txt`（`createnar` の予約）。
  - `nar` の関連付けと、起動中の areka へインストールを任せる仕組み。
  - 起動した後に入れたパッケージで、ゴーストを自動で切り替えること。
- **Adjacent expectations**:
  - 完了 `install-before-boot`・`startup-install-option`: 起動の途中に入れる道、結果の記録、書庫を消す道を使う。「`initial_install.nar` は起動のゴーストの選び方を変えない」という決めは、`bootghost` のあるパッケージに限って、この spec が置き換える。
  - 完了 `freeshell-install`: 中身がフリーシェルのとき、最上位の `shell/` へ入れる決まりをそのまま使う。
  - `play-package`・`ghost-material-metadata`: 書庫の種別を読む所が同じ。新しい種別が増えたら、その種別の中身もパッケージで受けられる形を保つ。
  - `install-live-target-hazards`: 使っている最中のフォルダへの上書きの守りは、そちらが持つ。

## Requirements

### Requirement 1: パッケージの書庫を受け入れる
**Objective:** As a 利用者, I want 束ねた書庫を今と同じ入口から渡したい, so that 書庫を自分でほどかずに中身を入れられる

#### Acceptance Criteria
1. When 最上位の `install.txt` に `type,package` と書かれた書庫が、窓への投げ込み・メニュー・台本・`--install`・`initial_install.nar` のどれかで渡された, the areka shall その書庫をパッケージとして扱い始める。Microsoft Store 版は、今と同じく `initial_install.nar` を見ない。
2. The areka shall パッケージの `install.txt` に `directory` が無くても断らない。
3. If パッケージの `install.txt` に `name` が無いか空である, the areka shall 何も書かずに書庫ごと断り、理由 `invalid type` の失敗として扱う。
4. The areka shall 最上位の直下のフォルダのうち、直下に `install.txt` を持つものだけを中身として扱う。
5. If 中身が 1 つも無い, the areka shall 何も書かずに書庫ごと断り、理由 `unsupported` の失敗として扱い、直下に `install.txt` を持たないフォルダの名前を記録に残す。
6. If 書庫が壊れている、または安全でないパスや重なる名前を含むなど、単体の書庫なら書庫ごと断る不備がある, the areka shall どの中身も書かずに、単体の書庫と同じ理由で書庫ごと断る。大きさ・パスの長さ・名前の重なりの検査は、束ねた書庫全体に当てる。
7. When パッケージの `install.txt` に、`charset`・`type`・`name`・`bootghost` 以外のキーが書かれている, the areka shall そのキーを使わず、読み飛ばしたことを記録に残して続ける。
8. When 最上位に、`install.txt` と利用条件のほかのファイルが置かれている, the areka shall そのファイルをどこにも書かずに続ける。

### Requirement 2: 中身を 1 つずつ、単体の書庫と同じ手順で入れる
**Objective:** As a 作者, I want 単体で配れる中身をそのまま束ねたい, so that パッケージ用に中身を作り直さずに済む

#### Acceptance Criteria
1. When 中身を扱う, the areka shall 中身のフォルダを最上位とする単体の書庫を渡されたときと同じ `install.txt` の読み・`accept` の照合・置き場・上書き・同梱のバルーンの扱いで入れる。
2. The areka shall 中身を、フォルダ名の順（大文字と小文字を区別しない）に 1 つずつ入れる。
3. When 中身のフォルダの直下に利用条件がある, the areka shall その中身を入れる前に利用条件の画面を出し、拒まれたらその中身だけを入れない。
4. When パッケージの最上位に利用条件がある, the areka shall 最初の中身を扱う前に 1 回だけ利用条件の画面を出し、拒まれたら中身を 1 つも入れない。
5. When 中身が起動中のゴーストのフォルダへ入る, the areka shall 単体の書庫と同じくゴーストを降ろしてから入れて起こし直し、その後で残りの中身を続ける。
6. The areka shall `accept` を持つ中身を、同じパッケージで入ったゴーストではなく、起動中のゴーストの名前と照合する。
7. When 中身がフリーシェルである, the areka shall その中身を最上位の `shell/` へ入れる。
8. The areka shall 入った中身ごとに「最後に入れた物」と置換語 `%lastghostname`・`%lastobjectname` を書き換え、最後に入った中身の値を残す。
9. When 中身がバルーンである, the areka shall 単体の書庫と同じく、起動中のゴーストの「最後に使ったバルーン」もそのバルーンに替える。
10. When 2 つ以上の中身が同じ置き場を指す, the areka shall 書庫が 2 本以上の依頼と同じく、後の中身で上書きし、どちらも入った物に数える。

### Requirement 3: 入らない中身があっても残りを続ける
**Objective:** As a 利用者, I want 1 つの不備で全部を失いたくない, so that 入れられる物は 1 回の操作で入る

#### Acceptance Criteria
1. If 中身の 1 つが断られた・失敗した・利用条件を拒まれた, the areka shall その中身だけを入れずに、残りの中身を続ける。
2. If 中身の 1 つが入らなかった, the areka shall 先に入った中身を元へ戻さない。
3. If 中身の途中で書き込みに失敗した, the areka shall 単体の書庫と同じく、その中身の入れ先だけを入れる前の状態へ戻す。
4. If 最上位の直下に、直下に `install.txt` を持たないフォルダがある, the areka shall そのフォルダを入れずに残りの中身を続け、飛ばしたことを記録に残し（4.10 の画面が出るときはそこにも並べ）、入らなかった中身には数えない。
5. If 中身の `install.txt` に `type,package` と書かれている, the areka shall その中身を理由 `unsupported` で断り、入れ子の中を探さない。
6. If 中身の種別が areka の扱わない種別である, the areka shall その中身を理由 `unsupported` で断り、残りの中身を続ける。
7. If 中身を入れている途中で、終了が始まったか、イベントを受け取るゴーストが居なくなった（単体の書庫の手続きが途中でやめるのと同じ条件）, the areka shall まだ始めていない中身を扱わず、入った中身を残し、扱わなかった中身を記録に残し、以後のイベントを送らない。
8. If 3.7 で途中でやめ、areka が動き続け、入った中身がある, the areka shall 4.10 の警告の画面に、扱わなかった中身も並べる。

### Requirement 4: 結果をゴーストと利用者へ伝える
**Objective:** As a ゴーストの作者, I want 束ねた物が 1 回のインストールとして届いてほしい, so that 今あるインストールのイベントの台本で受けられる

#### Acceptance Criteria
1. When パッケージを扱い始める, the areka shall `OnInstallBegin` を 1 回だけ送り、中身ごとには送らない。
2. When 中身が 1 つ以上入った, the areka shall 全部の中身を扱い終えた後に `OnInstallCompleteEx` を 1 回だけ送る。先頭の 1 件に識別子 `package`・パッケージの `name`・書庫のフルパスを載せ、続けて入った物の識別子・名前・場所を、入れた順（中身の本体の次に、その同梱のバルーン）に載せる。
3. The areka shall Reference に載せる識別子を、パッケージの分は `package`、入った物の分はその種別（`ghost`・`shell`・`balloon`・`supplement`）とする。
4. When `OnInstallCompleteEx` に返事が無い, the areka shall `OnInstallComplete` を 1 回送り、Reference0 に `package`、Reference1 にパッケージの `name`、Reference2 に最初に入った中身の名前を載せる。
5. If 中身が断られたか失敗した, the areka shall その時点ではイベントを送らない。中身が 1 つでも入ったら、断りと失敗のイベントは最後まで送らない。
6. If パッケージが中身を扱う前に終わった, the areka shall `OnInstallBegin` の後に、要件 1 の理由で断ったときは `OnInstallFailure` を、最上位の利用条件を拒まれたときは `OnGhostTermsDecline` を、どちらか 1 回だけ送る。
7. When 1 回の依頼に、パッケージを含む書庫が 2 本以上あり、全部の書庫の全部の中身が入った, the areka shall 最後に `OnInstallCompleteAll` を 1 回送り、書庫ごとに `OnInstallCompleteEx` と同じ並び（パッケージは先頭に `package` の 1 件）で、扱った順に全部載せる。
8. If 1 回の依頼の中に、一部だけ入ったか 1 つも入らなかったパッケージがある, the areka shall `OnInstallCompleteAll` を送らない。
9. The areka shall パッケージの書庫 1 本だけの依頼では `OnInstallCompleteAll` を送らない。
10. When 一部だけ入ったか、入った物があって飛ばしたフォルダか飛ばした同梱がある, the areka shall 全部の中身を扱い終えた後に警告の画面を 1 回だけ出し、入った物と、入らなかった物とその理由を並べる。
11. If 中身が 1 つも入らなかった, the areka shall 警告の画面を出さず、4.6・4.15・4.16・4.17 のイベントで伝える。イベントに載らない理由も、中身ごとに記録に残す。起動の途中のインストールでは、単体の書庫と同じく記録だけに残す。
12. While 起動の途中のインストールである, the areka shall ゴーストへイベントを送らず、警告の画面と利用条件の画面は出す。
13. The areka shall パッケージごとに、入った中身・入らなかった中身とその理由・終わり方（全部入った／一部だけ入った／入らなかった）を記録に残す。
14. When 最上位か中身の利用条件が受諾された, the areka shall 受諾のたびに `OnGhostTermsAccept` を、単体の書庫と同じく送る。
15. If 中身が 1 つも入らず、`accept` の違いで断られた中身が 1 つ以上ある, the areka shall 全部の中身を扱い終えた後に `OnInstallRefuse` を 1 回だけ送り、Reference0 に最後に断られた中身の `accept`、Reference1 に `package`、Reference2 にパッケージの `name` を載せる。ほかに失敗した中身があっても `OnInstallFailure` は送らない。
16. If 中身が 1 つも入らず、`accept` の違いで断られた中身が無く、失敗した中身が 1 つ以上ある, the areka shall 全部の中身を扱い終えた後に `OnInstallFailure` を 1 回だけ送り、最後に失敗した中身の理由を載せる。その理由が `invalid type` のときは、代わりに `unsupported` を載せる。ほかの理由（`fileio` など）はそのまま載せる。記録には、どの中身も元の理由を残す。
17. When 中身の利用条件が拒まれた, the areka shall その時点で `OnGhostTermsDecline` を 1 回送る。1 つも入らず、入らなかった訳が全部この拒否だったときは、4.15 と 4.16 のイベントを送らない。

中身を扱い終えた後に送るイベントは、次のとおりに決まる。利用条件の受諾と拒否は、どの場合も答えた時点で送る。途中でやめたとき（3.7）は、以後のイベントを送らない。

| 入った中身 | 入らなかった中身 | 扱い終えた後に送るイベント | 警告の画面 |
|---|---|---|---|
| 全部 | 無し | `OnInstallCompleteEx`（返事が無ければ `OnInstallComplete` も） | 飛ばした物が無ければ出さない |
| 1 つ以上 | 断り・失敗・拒否のどれでも | 同じ完了のイベントだけ。入らなかった中身は載らない | 出す。入らなかった中身と理由を全部並べる |
| 無し | `accept` の違いが 1 つ以上（失敗と拒否が混ざってもよい） | `OnInstallRefuse` を 1 回 | 出さない |
| 無し | `accept` の違いは無く、失敗が 1 つ以上（拒否が混ざってもよい） | `OnInstallFailure` を 1 回。理由は最後に失敗した中身の物で、`invalid type` だけは `unsupported` に替える | 出さない |
| 無し | 全部が利用条件の拒否 | 無し | 出さない |

### Requirement 5: `bootghost` で起こすゴーストを決める
**Objective:** As a ゴーストを束ねて areka と一緒に配る人, I want 最初に起こすゴーストを指定したい, so that 利用者の最初の起動で、意図したゴーストが出る

#### Acceptance Criteria
1. When 起動の途中のインストールで、`bootghost` のあるパッケージの中身が 1 つ以上入り、起動するゴーストの指定（位置の引数・`--ghost`・`--random`）が無い, the areka shall `bootghost` のフォルダ名のゴーストを、前回のゴーストの記憶より先に、起動のゴーストに選ぶ。
2. The areka shall 5.1 を `initial_install.nar` と `--install` の両方に当て、`--option callghost` の有無で変えない。Microsoft Store 版は、今と同じく `initial_install.nar` を見ないので、`--install` にだけ当てる。
3. If 起動するゴーストの指定がある, the areka shall 指定したゴーストが見つからないときも含めて今の指定の決まりに従い、`bootghost` を使わなかったことを記録に残す。
4. The areka shall `bootghost` のゴーストを、入れた後の置き場からフォルダ名だけで探す（大文字と小文字を区別しない）。`descript.txt` の `name` とは突き合わせず、置き場の外のパスは受け付けない。
5. If `bootghost` のゴーストが見つからないか、値がフォルダ名として使えない, the areka shall いつもの選び方で起動を続け、使えなかった値と理由を記録に残す。
6. When 1 回の起動で `bootghost` のあるパッケージが 2 本以上入った, the areka shall 最後に扱ったパッケージの `bootghost` を使う（`initial_install.nar` が先、`--install` が後）。
7. When `bootghost` で起動のゴーストを選んだ, the areka shall 前回のゴーストの並びを復元せず、選んだゴーストを次の起動のために今と同じく記憶する。
8. When `--option callghost` も渡された, the areka shall `bootghost` のゴーストで起動した後に、`--install` で最後に入ったゴーストを今の決まりで 2 体目として呼び、同じゴーストなら呼ばない。
9. When 起動した後にパッケージを入れた, the areka shall `bootghost` を使わず、ゴーストの切り替えも呼び出しもしない。
10. When パッケージでない `install.txt` に `bootghost` が書かれている, the areka shall 今と同じく読み飛ばして記録に残す。

### Requirement 6: 書庫を消す決まりを一部だけ入ったときにも当てる
**Objective:** As a 利用者, I want 起動のたびに同じ物を入れ直されたくない, so that 入れた後に変わったデータが上書きされない

#### Acceptance Criteria
1. When `initial_install.nar` がパッケージで、中身が 1 つ以上入った, the areka shall 一部だけ入ったときも `initial_install.nar` を消す。Microsoft Store 版は、今と同じく `initial_install.nar` を見ないので、入れも消しもしない。
2. If `initial_install.nar` の中身が 1 つも入らなかった, the areka shall `initial_install.nar` を残す。
3. While `--option deletesource` が渡されている, when `--install` のパッケージの全部の中身が入った, the areka shall その書庫を消す。
4. While `--option deletesource` が渡されている, if `--install` のパッケージが一部だけ入ったか 1 つも入らなかった, the areka shall その書庫を残す。
5. When 6.1 で一部だけ入った `initial_install.nar` を消した, the areka shall 入らなかった中身と、書庫を消したことを、警告の画面と記録で伝える。
6. While 読み取りだけで動いている, the areka shall パッケージを単体の書庫と同じく断り、何も入れず、書庫を消さず、`bootghost` を使わない。

### Requirement 7: 単体の書庫の動きを変えない
**Objective:** As a 今の利用者, I want 今の書庫が今までどおり入ってほしい, so that この機能で困ることが増えない

#### Acceptance Criteria
1. The areka shall 単体の書庫について、入る物・断る理由・イベントの順と Reference・画面・書庫を消す決まりを、この spec の前と同じに保つ。
2. The areka shall `plugin` など、扱わない種別の単体の書庫を、今と同じ理由で断る。
3. When 単体の書庫のサブフォルダに `install.txt` が入っている, the areka shall そのフォルダを中身として扱わず、今と同じに入れる。

### Requirement 8: 確かめと文書
**Objective:** As a 開発者, I want 仮の答えを SSP と比べ、決めた動きをテストと文書に残したい, so that 後から見ても、正典に合わせた所と areka が決めた所を見分けられる

#### Acceptance Criteria
1. When 実装を始める, the 開発者 shall 最初に Windows の PC の SSP で、正典に書かれていない動きのうち SSP で見えるもの（入れる順・残りの扱い・イベントの回数と Reference・識別子 `package`・入れ子・`install.txt` の無いフォルダ・利用条件と `OnGhostTermsAccept` の回数・同じパッケージのゴーストを指す `accept`・同じ置き場を指す 2 つの中身・`bootghost` の効く入口と引く名前・`initial_install.nar` の消去）を測り、結果を記録する。
2. If 測った結果が仮の答えと違う, the 開発者 shall 要件を直すか、違うまま残す理由を対応表に書くかを決めてから、その所を実装する。SSP が「先に入った中身まで戻す」動きだったときは、要件 3.2 を変えず、違いを対応表に書く。
3. The areka shall 「ゴースト 2 体」「ゴーストとバルーン」「`install.txt` の無いフォルダを含む」「中身の 1 つが断られる」「入れ子」「中身が 0」のパッケージについて、入る物・イベント・終わり方を判定する決定論のテストを持つ。
4. The areka shall `bootghost` を使う／使わない（指定あり・見つからない・起動した後・読み取りだけ・2 本以上）と、一部だけ入ったときに書庫を消す／残すことを判定する決定論のテストを持つ。
5. When 実装が終わった, the 開発者 shall Windows の実機で、ゴースト 2 体のパッケージの投げ込みと、空の置き場への `bootghost` つきの `initial_install.nar` での起動を確かめる。
6. The areka shall 説明書に、パッケージを入れられること・一部だけ入ったときの動き・`bootghost` の効く場面を載せる。
7. The areka shall 対応表に、正典が書いていない所で決めた動きと理由を載せ、網羅台帳の `bootghost`・`type`・`directory` の行を実装後の動きに合わせる。

## 要件の討議で決めたこと
2026-12-23 に、開発者が 1〜12 を承認した。2026-12-31 に、SSP の測定の結果を見て、2・3・5・8・9 と、足した 13・14 を下の案に決めた。

| 番号 | 議題 | 決めた案 | 採らなかった案 | 当たる要件 |
|---|---|---|---|---|
| 1 | 中身の 1 つが入らないとき | 残りを続け、入った物は戻さない。書庫が 2 本以上の依頼と同じ動きになる | 1 つでも入らなければ全部やめる | 3.1・3.2 |
| 2 | 結果をイベントに載せる形 | SSP に合わせる。始まりと完了は 1 回ずつ。断りと失敗は、1 つも入らないときに 1 件だけ送る | 断りと失敗を中身ごとに送る。または中身ごとに始まりから完了まで送る | 4.1〜4.5・4.15〜4.17 |
| 3 | 識別子 `package` | SSP に合わせる。完了のイベントの先頭に、`package`・パッケージの `name`・書庫のフルパスを載せる | 入った物の種別だけを載せる | 4.2〜4.4 |
| 4 | 入れる順 | フォルダ名の順。書庫を作る道具に左右されず、作者が名前で決められる | 書庫の目次に出てくる順 | 2.2 |
| 5 | 利用条件 | パッケージの最上位で 1 回、中身ごとに 1 回。入る物の条件を全部読めるようにし、SSP（書庫 1 本に 1 回だけ）と違うまま残す | 最上位だけ・中身だけ | 2.3・2.4 |
| 6 | 入れ子と、`install.txt` の無いフォルダ | 入れ子は断る。`install.txt` の無いフォルダは飛ばして警告する | 入れ子もほどく。`install.txt` の無いフォルダを失敗に数える | 3.4・3.5 |
| 7 | `bootghost` の効く入口 | `initial_install.nar` と `--install`。areka に関連付けは無く、`--install` をそれに当たる入口と読む | `initial_install.nar` だけ。または `--install` では `callghost` があるときだけ | 5.2・5.7 |
| 8 | 一部だけ入った `initial_install.nar` | 消す。残すと、起動のたびに入れ直され、`refresh,1` の中身ではセーブデータが起動のたびに消えうる。SSP（名前を変えて残す）と違うまま残す | 残す（全部入ったときだけ消す） | 6.1 |
| 9 | 一部だけ入ったときの警告の画面 | 出す。入らなかった中身はイベントに載らないので、画面が無いと利用者が気付けない。SSP（画面もイベントも無い）と違うまま残す | 出さず、記録だけにする | 4.10 |
| 10 | 束ねたゴースト宛ての `accept` | 起動中のゴーストとだけ照合する。新しいゴーストにシェルを足して配るなら、ゴーストの `shell/` に入れれば済む | 同じパッケージで入ったゴーストとも照合する | 2.6 |
| 11 | 中身のバルーンと、今のゴーストのバルーン | 単体の書庫と同じく替える | パッケージにゴーストがあるときは替えない | 2.9 |
| 12 | 2 つの中身が同じ置き場を指すとき | 後の中身で上書きする | 2 つ目を断る | 2.10 |
| 13 | 中身が 0 のときの理由 | SSP に合わせて `unsupported` | `invalid type` | 1.5 |
| 14 | 書庫が 1 本のときの `OnInstallCompleteAll` | 送らない。単体の書庫と同じ決まりのまま残す。単体と一緒に変えるかは、この spec の外で決める | SSP と同じく 1 本でも送る | 4.7〜4.9 |

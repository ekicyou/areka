# Requirements Document

## Project Description (Input)

- **困っている人**: メールやチャットの知らせにゴーストを反応させたいゴーストの作者と、そのゴーストを使う利用者。
- **今の状況**: areka に、ほかのアプリが出した Windows の通知を読む働きは無い。Windows は、利用者が許したアプリに通知を読ませる。届いた時点で知らせてもらう口は、MSIX 版のように package identity を持つアプリでしか使えないという報告がある。
- **変えたいこと**: 新しく届いた通知を、MSIX 版では Windows からの知らせで、zip 版では一定の間隔の読み取りで拾い、同じ SHIORI イベントでゴーストへ渡す。通知の中身は保存せず、外へ送らず、記録にも書かない。同意の求め方と、拒まれたとき・取り消されたときの動きを決める。
- 詳細は同じフォルダの `brief.md`（末尾の「2026-12-28 棚卸67の再測定」と「C53 の進め方」が最新）。

## Introduction

この spec は、ほかのアプリが出した Windows の通知を areka が拾い、ゴーストへ知らせる働きを作る。何を話すかはゴーストが決める。

例: 利用者がメールのアプリから「山田」「明日の会議の件」という通知を受けると、起きているゴーストの SHIORI に `OnOSNotification` が届く。Reference0 はアプリの名前、Reference1 は `山田`、Reference2 は `明日の会議の件` になる。ゴーストが「山田さんからメールみたい」と返せば、その台詞が再生される。

`brief.md` で決まっていなかった点の答えと理由は、末尾の「要件の討議で決めたこと」にまとめた。

この文書で使う語:

- **通知**: Windows の画面の隅に出て、通知センターに残る知らせ。キャラクターのバルーンとは別の物。
- **通知の中身**: 送り元のアプリの名前・題・本文の 3 つ。
- **許可**: areka が通知を読んでよいかの、Windows が持つ利用者の答え。「まだ答えていない」「許した」「拒んだ」の 3 つの状態がある。
- **同意の問い合わせ**: 許可を求めるために Windows が出す窓。
- **知らせの受け取り**: 通知が届いた時点で Windows から知らせてもらう拾い方。
- **読み取り**: 今ある通知の一覧を一定の間隔で読み、新しい物を見つける拾い方。
- **記録**: ログ（標準出力・ログのファイル）、panic の知らせのファイル、MCP の `get_log` の答え。

## 調べて分かったこと（2026-12-28）

### 同じ働きのイベントは正典に無い

ukadoc を MCP の道具で引いた。

| 引いた語 | 結果 |
| --- | --- |
| `Notification`・`Toast`・`OnOSNotification` | 0 件 |
| `トースト`・`通知センター` | どちらも同じ 3 件。`\![set,trayballoon,…]`・`OnTrayBalloonClick`・`OnTrayBalloonTimeout` |
| `通知`（SHIORI イベントの分類） | 123 件のうち、返った 50 件を読んだ。ほとんどは「SHIORI へ通知する」の意味で、ほかのアプリの Windows の通知を扱う物は無い |
| `OnNotify` | 25 件のうち、返った 10 件を読んだ。`OnNotifyOSInfo` など、ベースウェアの情報を渡す物と、送信の失敗を知らせる物 |
| `OnOS` | 1 件。`OnOSUpdateInfo`（Windows の更新の履歴） |
| `OS状態イベント`（SHIORI イベントの分類） | 32 件をすべて見た。電池・画面・ネットワークなどで、通知は無い |
| `アプリケーション`・`受信`（SHIORI イベントの分類） | 8 件と 6 件。外部のアプリが自分で SSTP を送るときのイベントと、通信の結果のイベント |

`通知` と `OnNotify` は全件を返せないので、網羅台帳 `doc/ukadoc-coverage/` に載っているイベントの名前の一覧も見た。同じ働きの名前は無かった。

近い物との違い:

- `OnTrayBalloonClick`・`OnTrayBalloonTimeout` は、ゴースト自身が出した通知への利用者の反応を知らせる。
- 外部アプリ汎用イベント（`OnApplicationOperationFinish` など）は、そのアプリが自分から送る。

したがって areka 独自のイベントを足す。名前は `OnOSNotification` とする。正典の `OnOSUpdateInfo`・`OnNotifyOSInfo` と同じ「OS」の綴りで、使われていない名前である。

### Reference の書き方の手本

- `OnExecuteWebSocketReceive` の Reference3 は「改行コードはバイト値1に変換」と書かれている。
- `OnUkadocScriptExample` は、受けたゴーストが「危険なSakuraScriptタグを自分でエスケープする必要がある」と書かれている。
- `OnExecuteICalComplete`（外から取り込んだ予定表）は、題・説明・場所などを「さくらスクリプトとして解釈されないようエスケープされている（\→\\、%→\%、改行とタブ→半角空白）」と書かれている。
- `OnScheduleTodayNotify`（本体のカレンダーに利用者が登録した予定）は、エスケープを行わないと書かれている。

### Windows の決まり（Microsoft Learn「Notification listener」）

- 利用者が拒むと、以後の求めは窓を出さずに「拒んだ」を返す。許すには Windows の設定を使う。答えずに窓を閉じたときは、次の求めでまた窓が出る。
- 利用者は許可をいつでも取り消せる。取り消された後の読み取りはエラーにならず、空の一覧が返る。
- 同じ頁は、初めて動かすときの流れの中で許可を求めるよう勧めている。
- 通知の文は複数の要素に分かれている。最初の要素を題、残りを本文として扱う例が載っている。

### 実機の試し（`research.md` の 12 章）

- **zip 版の形（package identity 無し）**: 同意の問い合わせを一度も出さないうちから許可は「許した」で、求めても問い合わせは出ない。一覧と中身は読めて、新しい通知も見つかる。知らせの受け取りは `0x80070490` で始められない。
- したがって zip 版では、Windows の許可だけでは利用者が自分で決めたことにならない。zip 版だけ、受け取るかの選択を areka が持つ（要件 1.12〜1.16）。
- **MSIX 版の形（`runFullTrust`・能力の宣言あり）**: 知らせの受け取りは始められ、試しの通知 1 件で知らせが届いた。こちらも、求める前から許可は「許した」で、同意の問い合わせは出なかった。

### 今の areka の動き

- 決まった名前のイベントを SHIORI へ送って台本を再生する道は在る。再生中のトークは、新しい返事の台本に置き換わる。起動・終了・切り替えの途中のゴーストには送らず、後からも送らない。
- 記録には通知の中身が入りうる所が主に 2 つある（main `c80e80fef`。ほかの経路は `research.md` の 2.2）。
  1. 最も細かい段（`trace`）の記録は、SHIORI へ送る Reference を全部書く（`crates/areka-kanade/src/actor.rs` の `shiori_request`）。返事の台本は `OnTranslate` でもう一度 SHIORI へ送られ、その Reference3 に元のイベントの Reference が全部入るので、この行にも中身が出る。
  2. ふだんの段（`info`）の記録は、再生した台詞の全文を書く（`crates/areka-kanade/src/schedule/script_log.rs`）。ゴーストが本文を読み上げると、本文がログのファイルと `get_log` に残る。

## Boundary Context

- **In scope**: 許可の確かめと同意の求め・知らせの受け取り・読み取り・2 つの拾い方の選択と切り替え・新しい通知の見分け・`OnOSNotification` の名前と Reference・通知の中身を保存せず外へ送らず記録に書かないこと・終わるときの後始末・決定論のテスト・実機の確かめ・作者と利用者向けの説明。
- **Out of scope**: 通知を消す・既読にする・areka から通知を出す・areka が動いていない間に通知を拾うこと・受けるかどうかを選ぶ設定画面の項目・送り元のアプリごとの絞り込み（areka 自身の分は要件 4 で扱う）。
- **Adjacent expectations**:
  - MSIX 版かどうかの判定は、着地済みの `msix-app-identity` の物を使う。別のアプリの identity を持つ起動は zip 版と同じに扱う。
  - 通知を読む能力の宣言は、着地済みの `msix-package-build` のマニフェストに在る。`dist/msix/` は変えない。
  - 掲載情報・プライバシーポリシー・認定の注意書き・`dist/README.txt`・`book/src/install.md` は `msix-store-release` が書く。この spec は触らず、決まった動きを要件 9 で渡す。
  - 台本から通知を出す働きは `tasktray-balloon` が持つ。MSIX 版で自分の通知を除くことは要件 4 で決める。zip 版の見分けは通知の出し方で決まるので、`tasktray-balloon` へ申し送る。
  - 設定画面の項目はこの spec では作らない。zip 版の「受け取るか」の値は、`doc/settings-map.md` に「通信とプライバシー」の P の行として書く（要件 8.7）。

## Requirements

### Requirement 1: 許可と同意
**Objective:** As a areka の利用者, I want 通知を読ませるかを自分で決め、後から変えられること, so that 知らないうちに通知を読まれない

#### Acceptance Criteria
1. While 許可が「許した」でないか、zip 版で「受け取る」が選ばれていない, the areka shall 通知を読まず、`OnOSNotification` を送らない。
2. The areka shall 起動しただけでは同意の問い合わせを出さない。
3. The areka shall 右クリックメニューに、通知を読む許可のための項目を 1 つ置く。
4. While MSIX 版として動いている, when 許可が「まだ答えていない」のときに利用者がその項目を選んだとき, the areka shall 同意の問い合わせを出す。
5. While MSIX 版として動いている, when 許可が「許した」か「拒んだ」のときに利用者がその項目を選んだとき, the areka shall 許可を変えられる Windows の設定の画面を開く。
6. If 同意の問い合わせを出せなかった, then the areka shall 理由を警告として記録し、許可を変えられる Windows の設定の画面を開く。
7. If Windows の設定の画面を開けなかった, then the areka shall 理由を警告として記録する。
8. When 利用者が同意の問い合わせで許したとき, the areka shall 再起動を待たずに通知を拾い始める。
9. When 利用者が拒んだか、答えずに問い合わせを閉じたとき, the areka shall 結果を記録し、利用者がもう一度メニューの項目を選ぶまで同意を求めない。
10. While 同意の問い合わせが出ている, the areka shall ゴーストの表示・会話・終了の操作を止めない。
11. While 同意の問い合わせが出ている, when 利用者がメニューの項目をもう一度選んだとき, the areka shall 2 つ目の問い合わせを出さない。
12. While zip 版として動いている, when 利用者がその項目を選んだとき, the areka shall 「受け取る」と「受け取らない」を切り替え、その場で通知を拾い始めるかやめる。
13. While zip 版として動いている, the areka shall 今「受け取る」になっているかをメニューの項目で示す。
14. The areka shall zip 版の選択を保存して次の起動でも使い、選んだことが無いときは「受け取らない」とする。
15. If zip 版の選択を保存できなかった, then the areka shall 理由を警告として記録し、その起動の間は選択のとおりに動く。
16. While zip 版として動いていて許可が「許した」でない, when 利用者が「受け取る」を選んだとき, the areka shall 許可を変えられる Windows の設定の画面を開く。

### Requirement 2: 許可が途中で変わったとき
**Objective:** As a areka の利用者, I want Windows の設定で変えた許可が動いている areka に効くこと, so that やめたいときにすぐやめられる

#### Acceptance Criteria
1. When 通知の一覧を読むとき, the areka shall 先に許可を確かめる。
2. When Windows の設定で許可が取り消されたとき, the areka shall 60 秒以内に取り消しに気付き、通知を拾うのをやめたことを記録する。
3. When 取り消された許可か拒んだ許可が Windows の設定で「許した」に変わったとき, the areka shall 60 秒以内に気付き、再起動なしで拾い始めて、そのことを記録する。
4. The areka shall 許可の状態を、起動したときと変わったときにだけ記録し、変わらない間はくり返し記録しない。
5. If 許可の状態を確かめられなかった, then the areka shall 「許した」でないものとして扱い、理由を警告として記録する。

### Requirement 3: 通知の拾い方
**Objective:** As a areka の利用者, I want MSIX 版でも zip 版でも通知が拾われること, so that どちらの入れ方でも同じようにゴーストが反応する

#### Acceptance Criteria
1. While MSIX 版として動いていて許可が「許した」, the areka shall 知らせの受け取りで通知を拾う。
2. While zip 版として動いていて、許可が「許した」で「受け取る」が選ばれている, the areka shall 読み取りで通知を拾う。
3. If 知らせの受け取りを始められなかった, then the areka shall 理由を警告として記録し、その起動の間は読み取りで通知を拾う。
4. The areka shall どちらの拾い方で動いているかを、拾い始めたときと切り替えたときに記録する。
5. While 読み取りで拾っている, the areka shall 5 秒の間隔で一覧を読む。
6. The areka shall 拾い方によって、イベントの名前・Reference・送る相手を変えない。
7. If 一覧を読めなかった, then the areka shall 理由を警告として記録し、次の機会に読み直す。同じ理由の失敗が続く間は、記録を 1 回だけにする。
8. When 一覧を読めない状態から読めるようになったとき, the areka shall 戻ったことを記録する。
9. If 1 つの通知の中身を読めなかった, then the areka shall その通知だけを飛ばしたことを記録し、残りの通知を送る。
10. While 通知が届かずに待っている, the areka shall この機能を使わないときと比べて、待機の CPU の使用率の差を実機の測りのばらつきの内に収める。
11. The areka shall 許可の確かめ・一覧の読み取り・中身の読み取りで、ゴーストの表示と操作を止めない。

### Requirement 4: 新しく届いた通知だけを知らせる
**Objective:** As a ゴーストの作者, I want 1 つの通知につきイベントが 1 回だけ届くこと, so that 同じ知らせで何度も話さない

#### Acceptance Criteria
1. When 許可された後に新しい通知が届いたとき, the areka shall その通知について `OnOSNotification` を各ゴーストへ 1 回だけ送る。
2. When 通知を拾い始めたとき, the areka shall その時点で通知センターに残っていた通知を新しい通知として扱わない。
3. When 取り消された許可が戻るか、zip 版で「受け取る」が選び直されて拾い直すとき, the areka shall 拾っていなかった間に届いた通知を新しい通知として扱わない。
4. When 知らせの受け取りから読み取りへ切り替えたとき, the areka shall すでに知らせた通知をもう一度知らせない。
5. When 通知が消されたとき, the areka shall イベントを送らない。
6. When 1 回の読み取りで新しい通知が 2 つ以上見つかったとき, the areka shall 届いた順に、1 つの通知につき 1 つのイベントを送る。
7. While MSIX 版として動いている, when 新しい通知が areka 自身の出した物だったとき, the areka shall イベントを送らない。
8. The areka shall 読み取りの間に届いて消えた通知を拾えないことを、説明の文書に書く。

### Requirement 5: ゴーストへ送るイベント
**Objective:** As a ゴーストの作者, I want 決まった名前と並びで通知の中身が届くこと, so that 送り元や題によって台詞を変えられる

#### Acceptance Criteria
1. The areka shall イベントの名前を `OnOSNotification` とする。
2. The areka shall Reference0 に送り元のアプリの表示名、Reference1 に題、Reference2 に本文を入れる。
3. The areka shall 通知の文の最初の要素を題とし、残りの要素を本文とする。
4. When 本文の要素が 2 つ以上あるとき, the areka shall 要素をバイト値 1 で区切って Reference2 に入れる。
5. When 送り元の名前・題・本文の要素の中に改行かタブがあるとき, the areka shall それを半角空白に置き換える。
6. If 送り元の名前・題・本文のどれかが無い, then the areka shall その Reference を空文字にし、ほかの Reference の位置を変えない。
7. The areka shall `OnOSNotification` を返事を受ける形（GET）で送り、返った台本をほかのイベントの返事と同じ決まりで再生する。
8. When 新しい通知が届いたとき, the areka shall 起きているゴーストのすべてに送る。
9. While ゴーストが起動・終了・切り替えの途中か、交代モードで隠れていて台本が順番待ちである, the areka shall そのゴーストへ送らず、後からも送らず、送らなかったことを通知の中身なしで記録する。
10. The areka shall 送り元の名前・題・本文の `\` を `\\` に、`%` を `\%` に置き換えて送る。

### Requirement 6: 通知の中身を残さない
**Objective:** As a areka の利用者, I want 通知の中身が areka のファイルや外部のサービスに残らないこと, so that 記録を人に渡しても私信が漏れない

#### Acceptance Criteria
1. The areka shall 通知の中身をファイルや記憶の置き場に保存しない。
2. The areka shall 通知の中身をネットワークへ送らない。
3. The areka shall この機能の記録に、どの段でも通知の中身を書かない。書いてよい物は、通知の番号・件数・拾い方・許可の状態・エラーの番号とする。
4. When `OnOSNotification` を SHIORI へ送るとき, the areka shall 最も細かい段の記録にも Reference の値を書かない。その返事を `OnTranslate` で SHIORI へ送るときも同じとする。
5. When `OnOSNotification` の返事の台本を再生するとき, the areka shall 台本の全文の代わりに、イベントの名前と、全文を省いたことだけを記録する。
6. If 通知を扱っている間に異常終了した, then the areka shall panic の知らせに通知の中身を書かない。
7. The areka shall 通知を拾う部分では、通知の中身をイベントを送り終えた後まで持ち続けない。くり返しを防ぐために持つ物は、通知を見分ける番号だけとする。
8. The areka shall 次の 2 つを防げないことを、作者と利用者向けの説明に書く。⑴ ゴーストの SHIORI が受け取った中身を自分で保存・送信すること。⑵ ゴーストが中身を別のイベントの台詞・選択肢の文字・ほかのゴーストへ回る台詞に使い、記録に残ること。

### Requirement 7: 動く起動と、終わるとき
**Objective:** As a areka の利用者, I want 通知を拾う働きがほかの使い方と終了を邪魔しないこと, so that 今までどおり使える

#### Acceptance Criteria
1. The areka shall ゴーストを出さない起動（MCP の中継・`--help`・`--offline-dump`）では、許可を確かめず、通知を拾わない。
2. Where `--option readonly` で起動した, the areka shall 普通の起動と同じに通知を拾い、この機能のために何も保存しない。zip 版の選択の変更は、その起動の間だけ効く。
3. When areka が終わるとき, the areka shall 知らせの受け取りと読み取りをやめ、それより後にイベントを送らない。
4. While 同意の問い合わせか一覧の読み取りの答えを待っている, when 利用者が areka を終わらせたとき, the areka shall その答えを待たずに終わる。
5. If 通知を拾う働きを始められなかった, then the areka shall 理由を警告として記録し、ほかの働きを普段どおりに動かす。

### Requirement 8: 作者と利用者向けの説明
**Objective:** As a ゴーストの作者と areka の利用者, I want 通知を読む働きの使い方と扱いを文書で読めること, so that 許可を出すかを判断でき、正しく台詞を書ける

#### Acceptance Criteria
1. The areka shall `doc/compat-architecture.md` に、`OnOSNotification` が areka 独自のイベントであること・Reference の並び・送る相手・送らない場合を書く。
2. The areka shall マニュアルの作者向けの章に、同じ内容と、台詞の例と、`\` と `%` が打ち消してあること・元の文字と比べるときの戻し方・タグの引数に入れるときの `]` と `,` と `"` の扱いを書く。
3. The areka shall マニュアルの利用者向けの章に、許可の出し方と取り消し方・拾わない場合・通知の中身を保存も送信もしないことを書く。
4. The areka shall マニュアルの記録を人に渡す前の説明に、通知の中身の扱いを書く。
5. The areka shall マニュアルに足す説明に、`book/AUTHORING.md` の決まりどおりの版の印を付ける。
6. The areka shall `dist/README.txt`・`book/src/install.md`・`dist/msix/` を変えない。
7. The areka shall zip 版の「受け取るか」の値を、`doc/settings-map.md` の 4 節・5 節・7.2 節に書く。

### Requirement 9: ストアの申請への申し送り
**Objective:** As a ストアの申請の文を書く `msix-store-release` の担当, I want 決まった動きを受け取ること, so that プライバシーポリシーと審査の手順が実物と合う

#### Acceptance Criteria
1. When この spec の設計が承認されたとき, the 担当者 shall 同意の求め方・イベントの名前と Reference・通知の中身の扱い（保存・送信・記録・ゴーストが受け取った後）を `msix-store-release` へ渡す。
2. When 実機の確かめが終わったとき, the 担当者 shall 審査の人が同じ動きを確かめられる手順を `msix-store-release` へ渡す。

### Requirement 10: 確かめ
**Objective:** As a areka の開発者, I want 通知が来なくても動きを確かめられ、Windows の実際の動きも分かっていること, so that 公式の記載が無い所を推測で出荷しない

#### Acceptance Criteria
1. The areka shall 許可の 3 つの状態と変化・拾い方の選択と切り替え・新しい通知の見分け・Reference の組み立て・記録に中身が無いことを、Windows の通知を使わない決定論のテストで確かめられるようにする。
2. The 担当者 shall 設計の前に、MSIX 版で知らせの受け取りが働くかと、zip 版で同意の問い合わせと一覧の読み取りが働くかを実機で確かめ、結果を記録する。
3. If MSIX 版で知らせの受け取りが始められるのに通知が届いても知らせが来ない, then the 担当者 shall MSIX 版も読み取りで拾う形に要件と設計を直す。
4. If zip 版で許可を得られないか一覧を読めないと分かった, then the 担当者 shall この機能を MSIX 版だけの物に要件を直し、zip 版で使えないことを説明に書く。
5. If zip 版で同意の問い合わせが出ないまま許可が「許した」になると分かった, then the 担当者 shall zip 版では利用者がメニューで「受け取る」を選ぶまで通知を読まず、その選択を保存する形に要件を直す。
6. The 担当者 shall MSIX 版と zip 版の両方の実機で、許す・拒む・取り消す・許し直すの 4 つと、ほかのアプリの通知が 1 回だけ届くことを確かめる。
7. The 担当者 shall 実機の確かめの証拠に、本物の私信を残さない。
8. The 担当者 shall zip 版の実機で、「受け取る」を選ぶ前に通知を読まないことと、選択が次の起動に残ることを確かめる。

## 要件の討議で決めたこと

| 番号 | 議題 | 決定 | 理由 | 対応する要件 |
| --- | --- | --- | --- | --- |
| 1 | 同意をいつ求めるか | 右クリックメニューの項目を利用者が選んだときだけ。答えた後は同じ項目から Windows の設定を開く | このイベントに返事をしないゴーストしか使わない人に、理由の分からない窓を出さない。拒んだ後に許し直す入口にもなる | 1.2〜1.5 |
| 2 | 間隔 | 読み取りは 5 秒、許可の変化は 60 秒以内。3.10 を満たさなければ間隔を延ばす | 通知が画面に出ている間に反応できる長さを見込んだ | 2.2・2.3・3.5 |
| 3 | 続けて来たとき・話している間 | 1 つずつ全部送り、今のイベントと同じ決まりで再生する | 黙るか、まとめて話すかをゴーストが決められる | 4.6・5.7 |
| 4 | areka 自身の通知 | 除く。この spec は MSIX 版だけを作り、zip 版は `tasktray-balloon` へ申し送る。ほかのアプリは除かない | 通知を出す返事がまた通知を呼ぶのを止める。zip 版の見分けは通知の出し方で決まる | 4.7 |
| 5 | イベントの名前と Reference | `OnOSNotification`。送り元・題・本文の 3 つ | 本文が無いと、題が人の名前だけの通知で用件が分からない。ほかの値は後ろに足せる | 5.1・5.2 |
| 6 | 送る相手 | 起きている全員 | 正典の `OnRecycleBinStatusUpdate` と同じ | 5.8 |
| 7 | 中身に含まれるさくらスクリプト | `\` と `%` を打ち消し、改行とタブを半角空白にして送る | 通知の文は第三者が書く。外から来た文を渡す正典の `OnExecuteICalComplete` と同じ形 | 5.5・5.10・8.2 |
| 8 | 記録に書かない範囲 | `OnOSNotification` と、その返事の `OnTranslate` の Reference、返事の台詞の全文を省く。ほかの経路は説明に書く | `actor.rs` の変更は記録の 1 行だけにし、`shell-tooltip` の担当へ知らせる | 6.4・6.5・6.8 |
| 9 | 実機の試し | 設計の前に行う。zip 版で読めなければ MSIX 版だけの機能にする。問い合わせなしで許可済みになるなら、メニューで選ぶまで読まない | 結果で要件と設計が変わる。zip 版は「問い合わせなしで許可済み」だったので、要件 1.12〜1.16 を置いた | 1.12〜1.16・10.2〜10.5 |

# Requirements Document

## Project Description (Input)
辞書に小さなエラーがあると、SHIORI が台詞を返しているのに、areka はその台詞を再生しない。応答に `ErrorLevel` が付いていると、状態が 200 で `Value` が在っても、areka が応答をまるごとエラーとして扱うためである。ゴーストの利用者には、ゴーストがその回だけ黙ったように見え、作者は台詞が消えた理由に気付きにくい。状態が 200 で `Value` が在れば、`ErrorLevel` が付いていても台詞を再生し、エラーが起きたことは今と同じく記録に 1 行残す。400・500 の応答と、`ErrorLevel` だけで `Value` の無い応答の扱いは変えない。

## Introduction

`ErrorLevel` は、SHIORI の中で起きたエラーの重さをベースウェアへ知らせる応答の見出しである。例えば YAYA の辞書は、台詞を `Value` に書いた後、新しいエラーが在れば同じ応答に `ErrorLevel` と `ErrorDescription` を足す。areka は今この台詞を捨てる。

```
SHIORI/3.0 200 OK
Charset: UTF-8
Value: \0\s[0]こんにちは。\e
ErrorLevel: warning
ErrorDescription: （辞書のエラーの説明）
```

| 応答 | 今 | 本 spec の後 |
|---|---|---|
| 200・`Value` あり・`ErrorLevel` なし | 再生する | 変えない |
| 200・`Value` あり・`ErrorLevel` あり | 返事なしと同じ。WARN が 1 行 | **再生する**。WARN が 1 行 |
| 200・`Value` なし・`ErrorLevel` あり | 返事なしと同じ。WARN が 1 行 | 変えない |
| 204・`ErrorLevel` あり | 返事なしと同じ。WARN が 1 行 | 変えない |
| 204 のほかの 200 番台・`Value` あり・`ErrorLevel` あり | 返事なしと同じ。WARN が 1 行 | 200 と同じに**再生する**。WARN が 1 行 |
| 200 番台でない番号（311・403・501 など。400・500 は次の行）・`ErrorLevel` あり | 返事なしと同じ。WARN が 1 行 | 変えない |
| 400・500（見出しは問わない） | 返事なしと同じ。WARN が 1 行 | 変えない |

### 正典と SHIORI の動き

- ukadoc SHIORI/3.0 の response（`ErrorLevel`。<https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#ErrorLevel_20_5bSSP_62e1_5f35_5d:1>）は、値を次の 5 つとする。複数のエラーは「バイト値1で区切る」。
  - `info`:「情報。エラーではない。」
  - `notice`:「通知。エラーとは言い難いものの修正すべき記述など。」
  - `warning`:「警告。記述ミスなどがあり、処理は停止していないが対処したほうがいいもの。」
  - `error`:「通常のエラー。記述ミスなどで何か処理が停止して再開できない。」
  - `critical`:「致命的エラー。errorより酷く、すぐに何かしら対処をしたほうが良いもの。」
- 同じ項は「このヘッダがある場合は、ユーザーになにかしらのエラーが起きたことが通知される。通知されるレベルはユーザーが設定変更可能。通常はerror以上。」と続ける。台詞を捨てるとは書いていない。
- 同じ response の項は、状態の番号を「200番台が成功、ほかはなにかしらの失敗（エラー）を示す。」とし、200 を「成功、返り値(Value)あり。」と定める。
- YAYA（検体 `claudia`・`konnoyayame`・`emily4` のシステム辞書）は、実行中に出たエラーを `info`・`warning`・`critical` のどれかで返す。
- 里々のソース（`ukatech/satoriya-shiori` の `master`）は、値をいつも `critical` で返し、`Value` は消さない。

**SSP 2.9.53 は、200 で `Value` と `ErrorLevel` の両方が在る応答の台詞を再生する（2026-12-31 に測った。`research.md` の 17 章）。** areka の今の動きはコードを読んだ結論で、実機では確かめていない。

### 決めと、実装で確かめること

要件の話し合い（2026-12-23）で、決め 1〜9 を、設計の話し合い（同じ日）で決め 10・11 を決めた。決め 9 は開発者が決めた。ほかは、開発者が預けた扱いの決まりに従い、親セッションが推奨案を承認した。

| 番号 | 決め | 理由 | 使う要件 | 実装で確かめること |
|---|---|---|---|---|
| 決め 1 | SSP も台詞を再生すると見て要件を書いた。SSP 2.9.53 で測り、そのとおりだった | 正典の 200 の定めと、`Value` と一緒に返す YAYA・里々の作りに合う | 1.1 | Windows の SSP で測る（実装の最初のタスク）。`warning` か `critical` の台詞を SSP が再生しなければ、実装へ進まず開発者に報告する |
| 決め 2 | レベルを問わず再生する。`error`・`critical`・正典に無い値も含む | 里々はいつも `critical` を返すので、レベルで分けると里々の台詞が消えたままになる | 1.2 | 決め 1 の測定で、正典の 5 つのレベルを比べる |
| 決め 3 | 記録はレベルを問わず WARN にする。`info` も含む | 今の段と同じ。1 つの応答に複数のレベルが並びうるので、段を分けると規則が増える | 3.1・3.2 | なし |
| 決め 4 | `ErrorLevel` の付いた応答の値を使うのは、状態が 204 を除く 200 番台のときだけにする。311・403・501 などは今のまま返事なしにする | 正典の成功と失敗の分け方に合う。範囲を広げると、失敗と名乗る応答の台詞を新しく再生し始める | 1.3・4.3 | 決め 1 の測定で 403・501 も見る。SSP が違えば、判定の式とテストの表だけを直す |
| 決め 5 | `Value` の見出しが在って中身が空（0 文字）のときは、`Value` が在るとして扱う | `ErrorLevel` の無い応答と同じ規則になる。今と違い、空の台本が再生中の台詞を置き換えたり、`OnTranslate` の空の訳が採られたりする。YAYA の検体の GET は空の返事に `Value` を書いた 200 を返さず、里々の文書も「中身のない応答は 204 になる」と書く | 1.4 | 決め 1 の測定で空の `Value` も見る。SSP が違えば、判定の式とテストの表だけを直す |
| 決め 6 | 他のゴーストから届いた片道のイベント（NOTIFY）の成否も、GET と同じ条件で決める | 今は 200 で `Value` と `ErrorLevel` が在ると、送り手に `OnNotifyOtherFailure`（Reference0 が `200`）が届く。GET だけ直すと、同じ応答が GET では「届いた」、NOTIFY では「断られた」に分かれる。`other-ghost-talk` の決め「`ErrorLevel` の扱いは GET と同じ」も守れる | 4.5・4.6 | なし |
| 決め 7 | 同じ古い文を持つ文書を全部直す | 台帳の 4 行・台帳の頭の注記（群 12）・`briefing-shiori.md` に同じ文が在り、一部だけ直すと食い違う | 6.2・6.3 | なし |
| 決め 8 | SSP の測定では、`username` と `OnTranslate` の応答も見る | 値を使う相手ごとに SSP の扱いが違いうる | 1.7・2.1 | 決め 1 と同じ |
| 決め 9 | SHIORI の辞書のエラーは、画面には出さず記録だけに残す（開発者 2026-12-23「SHIORI の辞書のエラーは、画面には出さず記録だけに残す」）。先送りではなく、作らない | areka は失敗をゴーストの台詞で伝える方針で、areka 自身が出すエラーの知らせは `tasktray-balloon` でも範囲の外である。見て直せるのは主に辞書の作者で、記録で確かめられる | 3.1・6.4 | なし |
| 決め 10 | ふつうの片道のイベント（NOTIFY。会話中の `OnSecondChange` など、他のゴーストから届いた物でない物）の応答に付いた `ErrorLevel` も記録に残す。結果は今と同じ成功で、台詞・状態の番号・`Charset` は使わない | 今は応答を読まずに捨てるので、画面にも記録にも残らず、決め 9 の「記録だけに残す」と合わない。`areka-P0-host32-request` の要件 4.8（片道の応答は読まずに捨てる）を、この点だけ改める | 3.6・4.6 | 里々か YAYA で、NOTIFY の応答に付いたエラーが記録に出ること |
| 決め 11 | 同じ中身の記録は、2 度目から DEBUG に下げる。初めの 1 行は必ず WARN で残す | `OnSecondChange` は毎秒届く。毎秒 WARN を書くと、`get_log` の履歴（1 種別 1,000 件）は約 17 分で一杯になり、ほかのエラーを押し出す。ログのファイルには大きさの上限が無い | 3.7・3.8 | なし |

## Boundary Context

- **In scope**:
  - 応答を求めるイベントと問い合わせ（GET）で、`Value` と `ErrorLevel` の両方が在る 200 番台（204 を除く）の応答の値を使うこと。
  - 他のゴーストから届いた片道のイベント（NOTIFY）の成否を、同じ条件で決めること。
  - 応答に `ErrorLevel` が付いていたことの記録（ふつうの NOTIFY の応答を含む）と、決定論テスト（今の形を固定している 2 件を逆にし、応答を読まないことを縛る 1 件を直し、設計の 6 組を足す）。
  - `doc/compat-architecture.md` の「SHIORI のエラー応答」と `OnTranslate` の行、網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の該当の 4 行と頭の注記、NOTIFY の応答を読まないと書いた 2 行の文、その写しの `doc/ukadoc-coverage/briefing-shiori.md`。
- **Out of scope**:
  - エラーを利用者へ画面で知らせること（正典の「ユーザーに…通知される」に当たる表示と、その設定）。作らないと決めた（決め 9）。
  - 400・500 の扱い。
  - `capability` の通知（`shiori-capability-notify`）。
  - 応答の見出しの読み取りそのもの。複数のエラーをバイト値 1 で分けて扱うことを含む。
- **Adjacent expectations**:
  - `areka-P0-shiori-fault-notice`（完了）の裁定「エラー応答をアプリの致命の失敗にしない」は守る。改めるのは「`ErrorLevel` 付きは返事なしと同じ」の部分だけである。
  - `shiori-capability-notify` は `response.errorlevel` を「読める」と知らせる。どちらが先に着地してもよい。
  - `mcp-shiori-query` は、エラー応答かどうかを areka の判定に合わせる。本 spec が着地すると、200 で `Value` と `ErrorLevel` が在る応答は、同 spec のツールでも成功になる。同 spec の「エラー応答」の定義と設計の表は、説明が古くなる。
  - `ghost-communicate` の設計の「`ErrorLevel` の付いた応答では値ごと `Err` になるので、宛先も届かない」は、値を使う応答では当たらなくなる。
  - `ondestroy-on-exit` は、`OnDestroy` の応答を他のゴーストからの NOTIFY と同じ読み手で読む。値を使う応答でも記録は 1 行残る（同じ中身の 2 度目からは DEBUG）ので、同 spec の受け入れ条件は変わらない。「NOTIFY への返事の状態を読まない」という説明の文だけが、決め 10 で古くなる。
  - このウェーブは文書だけを変える。`doc/` と台帳の更新は実装のときに行う。

## Requirements

### Requirement 1: `ErrorLevel` が付いていても台詞を再生する
**Objective:** As a ゴーストの利用者, I want 辞書に小さなエラーが在ってもゴーストが返した台詞を見たい, so that ゴーストが理由も分からず黙ることがない

#### Acceptance Criteria
1. When SHIORI が GET のイベントに、状態が 200 で `Value` と `ErrorLevel` の両方が在る応答を返す, the areka shall `Value` の台詞を、`ErrorLevel` の無い同じ応答と同じに再生する（決め 1）。
2. The areka shall 要件 1.1 を、`ErrorLevel` の値が正典の 5 つのどれでも、バイト値 1 で区切った複数の値でも、空でも、正典に無い値でも同じにする（決め 2）。
3. When `Value` と `ErrorLevel` の両方が在る応答の状態が、200 と 204 のほかの 200 番台である, the areka shall 200 の応答と同じに扱う（決め 4）。
4. When `ErrorLevel` の付いた 200 の応答に、中身が空の `Value` が在る, the areka shall その応答を、`ErrorLevel` の無い空の `Value` の応答と同じに扱う（決め 5）。
5. When `Value` と `ErrorLevel` の両方が在る 200 の応答に `SecurityLevel` も在る, the areka shall `ErrorLevel` の無い応答と同じ規則で、台詞の権限を `SecurityLevel` に従って決める。
6. When 返事の有無で次の動きが決まるイベント（`OnFirstBoot`・`OnClose` など）に、`Value` と `ErrorLevel` の両方が在る 200 の応答が返る, the areka shall 台詞が返ったときの動きに進む。例えば `OnFirstBoot` の後に `OnBoot` を送らず、`OnClose` では別れの台詞を再生し終えてから終わる。
7. When `OnTranslate` に `Value` と `ErrorLevel` の両方が在る 200 の応答が返る, the areka shall 元の台詞へ戻さず、返った台詞を採る。
8. When 外から頼まれたイベント（MCP の `raise_event`・他のゴーストからの GET のイベント）に `Value` と `ErrorLevel` の両方が在る 200 の応答が返る, the areka shall 頼んだ側へ、`ErrorLevel` の無い応答と同じ結果を返す。
9. Where 相手が SHIORI4 である, the areka shall SHIORI/3.0 の相手と同じに扱う。

### Requirement 2: 問い合わせの値も使う
**Objective:** As a ゴーストの作者, I want `username` などの問い合わせに返した値も使われてほしい, so that 辞書の別の所のエラーで名前やメニューの文字が既定に戻らない

#### Acceptance Criteria
1. When SHIORI がリソースの問い合わせ（`username`・メニューの文字など）に、状態が 200 で `Value` と `ErrorLevel` の両方が在る応答を返す, the areka shall その値を `ErrorLevel` の無い応答と同じに使う。
2. If リソースの問い合わせの応答に `ErrorLevel` が在って `Value` が無い, the areka shall 今と同じく、値が返らなかったときの既定の値を使う。

### Requirement 3: エラーが起きたことを記録に残す
**Objective:** As a ゴーストの作者, I want 台詞が再生されてもエラーが起きたことを知りたい, so that 辞書の誤りを見つけて直せる

#### Acceptance Criteria
1. When `ErrorLevel` の付いた応答の値を areka が使う, the areka shall WARN の記録を応答 1 つにつき 1 行だけ残す（決め 3。同じ中身が続くときは要件 3.7）。`OnTranslate`・リソースの問い合わせと、要件 4.5 で成功とした NOTIFY の応答も同じにする。
2. The areka shall 要件 3.1 の記録を、`ErrorLevel` の値と、応答に並ぶエラーの数によらず、同じ段の 1 行にする（決め 3）。
3. The areka shall 要件 3.1 の記録に、イベントまたは問い合わせの ID・応答の状態・`ErrorLevel` の値と、在れば `ErrorDescription` の値を載せる。
4. The areka shall 要件 3.1 の記録を、応答を返事なしとして扱ったときの記録と見分けられる形にし、「返事なしと同じ扱い」とは書かない。
5. When `ErrorLevel` の無い応答の値を areka が使う, the areka shall 要件 3.1 の記録を残さない。
6. When ふつうの片道のイベント（NOTIFY）の応答に `ErrorLevel` が付いている, the areka shall 状態の番号と `Value` の有無によらず、要件 3.1 と同じ形の記録を 1 行残す（決め 10）。
7. When 同じ SHIORI を読み込んでいる間に、ID・`ErrorLevel`・`ErrorDescription` が全部同じ応答がもう 1 度届く, the areka shall 要件 3.1・3.6 の記録を DEBUG に下げる（決め 11）。SHIORI を読み直した後は、また WARN から始める。
8. The areka shall 要件 3.7 のために覚える中身の数に上限を置き、上限に達した後の新しい中身は、下げずに WARN で残す（決め 11）。

### Requirement 4: ほかのエラー応答の扱いを変えない
**Objective:** As a areka の開発者, I want 直す範囲を台詞の消える場合だけに絞りたい, so that エラー応答でアプリを止めない今の決まりが崩れない

#### Acceptance Criteria
1. If 応答の状態が 400 または 500 である, the areka shall `Value` と `ErrorLevel` の有無によらず、今と同じく返事なしとして扱い、今と同じ記録を 1 行残す。
2. If GET の応答に `ErrorLevel` が在って `Value` が無い, the areka shall 今と同じく返事なしとして扱い、今と同じ記録を 1 行残す。
3. If 状態が 204 か、200 番台でない GET の応答に `ErrorLevel` が在る, the areka shall `Value` の有無によらず、今と同じく返事なしとして扱い、今と同じ記録を 1 行残す（決め 4）。
4. If `ErrorLevel` の付いた応答が続く, the areka shall 回数やレベルを理由にゴーストまたはアプリを終わらせない。
5. When 他のゴーストから届いた片道のイベント（NOTIFY）に、GET なら値を使う応答（`Value` と `ErrorLevel` の両方が在る、204 を除く 200 番台）が返る, the areka shall 送り手へ「届いた」と返し、台詞は今と同じく捨てる（決め 6）。
6. When 要件 4.5 に当たらない応答が片道のイベントに返る, the areka shall 今と同じに扱う。他のゴーストから届いたイベントでは、`ErrorLevel` の付いた応答と 400・500 番台の応答を、今と同じく「断られた」と返す。ふつうの片道のイベントは、応答の中身によらず成功とし、台詞・状態の番号・`Charset` を使わない（決め 6・決め 10）。
7. While 相手が SHIORI/2.x である, the areka shall 今と同じく `ErrorLevel` を読まずに応答を扱う。

### Requirement 5: 決定論テストで固定する
**Objective:** As a areka の開発者, I want 新しい扱いと変えない扱いの両方をテストで守りたい, so that 後の変更で台詞がまた消えたときに気付ける

#### Acceptance Criteria
1. If `Value` と `ErrorLevel` の両方が在る 200 の応答の値を areka が捨てる, the 決定論テスト shall 失敗する。`info`・`warning`・`critical` のそれぞれで確かめる。
2. If 要件 4.1〜4.3 の応答のどれかを areka が返事なしとして扱わない、または要件 4.5・4.6 の応答の成否を取り違える, the 決定論テスト shall 失敗する。
3. If 要件 3.1・3.6 の記録が出ない、2 行以上出る、または要件 3.7・3.8 の段を取り違える, the 決定論テスト shall 失敗する。
4. The 決定論テスト shall 実物の SHIORI と窓を使わずに実行できる。

### Requirement 6: 決めの文書を合わせる
**Objective:** As a areka の開発者, I want 文書が実装と同じことを書いていてほしい, so that 次にエラー応答を触る人が今の決まりを読める

#### Acceptance Criteria
1. When 実装が済む, the `doc/compat-architecture.md` shall 「SHIORI のエラー応答」の行を、`Value` の在る 200 番台（204 を除く）の応答は `ErrorLevel` が付いていても値を使い、記録を 1 行残すという決めに改め、根拠と、SSP で測った結果を添える。エラー応答を致命の失敗にしない決めは残す。`OnTranslate` のエラー応答の行も、同じ条件で訳を採ることに合わせる。片道のイベントの応答の行は、`ErrorLevel` だけを読んで記録に残すことに合わせる。
2. When 実装が済む, the 網羅台帳 shall `ErrorLevel`・`ErrorDescription`・`Value`・ステータスコードの 4 行の説明を、値を使う条件と記録の段（初めての中身は WARN、2 度目からは DEBUG）が実装と合うように改める（決め 7）。応答の `Charset` と `SecurityLevel` の 2 行は、NOTIFY の応答を読まないと書いた文を、決め 10 に合わせる。
3. When 実装が済む, the 網羅台帳の頭の注記（群 12）と `doc/ukadoc-coverage/briefing-shiori.md` の写し shall 要件 6.2 と同じ内容になる（決め 7）。
4. When 実装が済む, the `doc/compat-architecture.md` の「SHIORI のエラー応答」の行と網羅台帳の `ErrorLevel` の行 shall 正典との違いとして、辞書のエラーを画面に出さず記録だけに残すことを、開発者の決め（2026-12-23）と理由を添えて書く（決め 9）。
5. When 実装が済む, the 網羅台帳 shall `ErrorLevel` の行の状態を `degraded`（動くが正典どおりではない）にし、件数を書いた文書と機械が作る報告をそれに合わせる（決め 9）。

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
| 400・500（見出しは問わない） | 返事なしと同じ。WARN が 1 行 | 変えない |

### 正典と SHIORI の動き

- ukadoc SHIORI/3.0 の response（`ErrorLevel`。<https://ssp.shillest.net/ukadoc/manual/spec_shiori3.html#ErrorLevel_20_5bSSP_62e1_5f35_5d:1>）は、値を次の 5 つとする。複数のエラーは「バイト値1で区切る」。
  - `info`:「情報。エラーではない。」
  - `notice`:「通知。エラーとは言い難いものの修正すべき記述など。」
  - `warning`:「警告。記述ミスなどがあり、処理は停止していないが対処したほうがいいもの。」
  - `error`:「通常のエラー。記述ミスなどで何か処理が停止して再開できない。」
  - `critical`:「致命的エラー。errorより酷く、すぐに何かしら対処をしたほうが良いもの。」
- 同じ項は「このヘッダがある場合は、ユーザーになにかしらのエラーが起きたことが通知される。通知されるレベルはユーザーが設定変更可能。通常はerror以上。」と続ける。台詞を捨てるとは書いていない。
- 同じ response の項は、状態 200 を「成功、返り値(Value)あり。」と定める。
- YAYA（検体 `claudia`・`konnoyayame`・`emily4` のシステム辞書）は、実行中に出たエラーを `info`・`warning`・`critical` のどれかで返す。
- 里々のソース（`ukatech/satoriya-shiori` の `master`）は、値をいつも `critical` で返し、`Value` は消さない。

**SSP が 200 で `Value` と `ErrorLevel` の両方が在る応答の台詞を再生するかは、まだ測っていない。** areka の今の動きもコードを読んだ結論で、実機では確かめていない。

### 仮の決めと、実装で確かめること

brief が「要件の段で決めること」とした 3 つと、要件を書く途中で見つかった 4 つに、仮の決めを置いた。**どれも開発者の承認の前である。**

| 番号 | 仮の決め | 理由 | 使う要件 | 実装で確かめること |
|---|---|---|---|---|
| 仮 1 | SSP も台詞を再生すると見て要件を書く | 正典の 200 の定めと、`Value` と一緒に返す YAYA・里々の作りに合う | 1.1 | Windows の SSP で測る（実装の最初のタスク）。SSP が再生しないと分かったら、実装へ進まず開発者に報告する |
| 仮 2 | レベルを問わず再生する。`error`・`critical`・知らない値も含む | 里々はいつも `critical` を返すので、レベルで分けると里々の台詞が消えたままになる | 1.2 | 仮 1 の測定で、`info`・`warning`・`critical` を比べる |
| 仮 3 | 記録はレベルを問わず WARN にする。`info` も含む | 今の段と同じ。1 つの応答に複数のレベルが並びうるので、段を分けると規則が増える | 3.1・3.2 | なし |
| 仮 4 | 200 に限らず、`ErrorLevel` が無ければ areka が値を使う状態（311・312 など）でも、値を使う | brief の Approach の条件（「400・500」か「`ErrorLevel` が在って `Value` が無い」）のとおり。状態ごとに `ErrorLevel` の意味を変えないで済む | 1.3 | なし |
| 仮 5 | `Value` の見出しが在って中身が空（0 文字）のときは、`Value` が在るとして扱う | `ErrorLevel` の無い応答と同じ規則になる。今と違い、空の台本が再生中の台詞を置き換えたり、`OnTranslate` の空の訳が採られたりする。YAYA の検体の GET は空の返事に `Value` を書いた 200 を返さず、里々の文書も「中身のない応答は 204 になる」と書く | 1.4 | なし |
| 仮 6 | 他のゴーストから届いたイベントを片道（NOTIFY）で渡したときの判定は変えない。200 でも `ErrorLevel` が付けば、送り手へ「断られた」と返す | NOTIFY は台詞を捨てるので、本 spec の不具合は起きない。GET と別の判定で、brief の Scope にも無い | 4.5 | なし |
| 仮 7 | 網羅台帳は、brief が挙げた 2 行のほかに `Value` とステータスコードの行も直す | 4 行に「`ErrorLevel` を伴うときは SHIORI のエラーとして返る」という同じ文が在り、2 行だけ直すと食い違う | 6.2 | なし |

## Boundary Context

- **In scope**:
  - 応答を求めるイベントと問い合わせ（GET）で、`Value` と `ErrorLevel` の両方が在る応答の値を使うこと。
  - そのときの記録と、決定論テスト（今の形を固定している 1 件を逆にし、2〜3 件を足す）。
  - `doc/COMPAT_ARCHITECTURE.md` の「SHIORI のエラー応答」の行と、網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の該当の行。
- **Out of scope**:
  - エラーを利用者へ画面で知らせること（正典の「ユーザーに…通知される」に当たる表示と、その設定）。
  - 400・500 の扱い。
  - `capability` の通知（`shiori-capability-notify`）。
  - 応答の見出しの読み取りそのもの。複数のエラーをバイト値 1 で分けて扱うことを含む。
- **Adjacent expectations**:
  - `areka-P0-shiori-fault-notice`（完了）の裁定「エラー応答をアプリの致命の失敗にしない」は守る。改めるのは「`ErrorLevel` 付きは返事なしと同じ」の部分だけである。
  - `shiori-capability-notify` は `response.errorlevel` を「読める」と知らせる。どちらが先に着地してもよい。
  - `mcp-shiori-query` は、エラー応答かどうかを areka の判定に合わせる。本 spec が着地すると、200 で `Value` と `ErrorLevel` が在る応答は、同 spec のツールでも成功になる。
  - このウェーブは文書だけを変える。`doc/` と台帳の更新は実装のときに行う。

## Requirements

### Requirement 1: `ErrorLevel` が付いていても台詞を再生する
**Objective:** As a ゴーストの利用者, I want 辞書に小さなエラーが在ってもゴーストが返した台詞を見たい, so that ゴーストが理由も分からず黙ることがない

#### Acceptance Criteria
1. When SHIORI が GET のイベントに、状態が 200 で `Value` と `ErrorLevel` の両方が在る応答を返す, the areka shall `Value` の台詞を、`ErrorLevel` の無い同じ応答と同じに再生する（仮 1）。
2. The areka shall 要件 1.1 を、`ErrorLevel` の値が正典の 5 つのどれでも、バイト値 1 で区切った複数の値でも、空でも、正典に無い値でも同じにする（仮 2）。
3. When `Value` と `ErrorLevel` の両方が在る応答の状態が 200・204・400・500 のどれでもない, the areka shall その値を、`ErrorLevel` の無い同じ状態の応答と同じに扱う（仮 4）。
4. When `ErrorLevel` の付いた 200 の応答に、中身が空の `Value` が在る, the areka shall その応答を、`ErrorLevel` の無い空の `Value` の応答と同じに扱う（仮 5）。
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
1. When `ErrorLevel` の付いた応答の値を areka が使う, the areka shall WARN の記録を応答 1 つにつき 1 行だけ残す（仮 3）。`OnTranslate` とリソースの問い合わせの応答も同じにする。
2. The areka shall 要件 3.1 の記録を、`ErrorLevel` の値と、応答に並ぶエラーの数によらず、WARN の 1 行にする（仮 3）。
3. The areka shall 要件 3.1 の記録に、イベントまたは問い合わせの ID・応答の状態・`ErrorLevel` の値と、在れば `ErrorDescription` の値を載せる。
4. The areka shall 要件 3.1 の記録を、応答を返事なしとして扱ったときの記録と見分けられる形にし、「返事なしと同じ扱い」とは書かない。
5. When `ErrorLevel` の無い応答の値を areka が使う, the areka shall 要件 3.1 の記録を残さない。

### Requirement 4: ほかのエラー応答の扱いを変えない
**Objective:** As a areka の開発者, I want 直す範囲を台詞の消える場合だけに絞りたい, so that エラー応答でアプリを止めない今の決まりが崩れない

#### Acceptance Criteria
1. If 応答の状態が 400 または 500 である, the areka shall `Value` と `ErrorLevel` の有無によらず、今と同じく返事なしとして扱い、今と同じ記録を 1 行残す。
2. If GET の応答に `ErrorLevel` が在って `Value` が無い, the areka shall 今と同じく返事なしとして扱い、今と同じ記録を 1 行残す。
3. If 状態が 204 の GET の応答に `ErrorLevel` が在る, the areka shall `Value` の有無によらず、今と同じく返事なしとして扱い、今と同じ記録を 1 行残す。
4. If `ErrorLevel` の付いた応答が続く, the areka shall 回数やレベルを理由にゴーストまたはアプリを終わらせない。
5. When 片道のイベント（NOTIFY）に `ErrorLevel` の付いた応答が返る, the areka shall 今と同じに扱う。他のゴーストから届いた片道のイベントで、送り手へ返す結果も変えない（仮 6）。
6. While 相手が SHIORI/2.x である, the areka shall 今と同じく `ErrorLevel` を読まずに応答を扱う。

### Requirement 5: 決定論テストで固定する
**Objective:** As a areka の開発者, I want 新しい扱いと変えない扱いの両方をテストで守りたい, so that 後の変更で台詞がまた消えたときに気付ける

#### Acceptance Criteria
1. If `Value` と `ErrorLevel` の両方が在る 200 の応答の値を areka が捨てる, the 決定論テスト shall 失敗する。`info`・`warning`・`critical` のそれぞれで確かめる。
2. If 要件 4.1〜4.3 の応答のどれかを、areka が返事なしとして扱わない, the 決定論テスト shall 失敗する。
3. If 要件 3.1 の記録が出ない、または 2 行以上出る, the 決定論テスト shall 失敗する。
4. The 決定論テスト shall 実物の SHIORI と窓を使わずに実行できる。

### Requirement 6: 決めの文書を合わせる
**Objective:** As a areka の開発者, I want 文書が実装と同じことを書いていてほしい, so that 次にエラー応答を触る人が今の決まりを読める

#### Acceptance Criteria
1. When 実装が済む, the `doc/COMPAT_ARCHITECTURE.md` shall 「SHIORI のエラー応答」の行を、`Value` の在る応答は `ErrorLevel` が付いていても値を使い、記録を 1 行残すという決めに改め、根拠と、SSP で測った結果を添える。エラー応答を致命の失敗にしない決めは残す。
2. When 実装が済む, the 網羅台帳 shall `ErrorLevel`・`ErrorDescription`・`Value`・ステータスコードの 4 行の説明を、値を使う条件と記録の段（WARN）が実装と合うように改める（仮 7）。
3. When 実装が済む, the 網羅台帳 shall `ErrorLevel` の行に、エラーを利用者へ画面で知らせる表示はまだ無いことを書く。

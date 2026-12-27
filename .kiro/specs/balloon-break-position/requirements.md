# Requirements Document

## Project Description (Input)
**誰が困っているか**: 利用者に話を止められた後で、続きを話す・言い直す台詞を書きたいゴーストの作者。

**今の状況**: 利用者がバルーンを左ダブルクリックして話を止めると、areka は `OnBalloonBreak` を SHIORI へ送る。ukadoc は Reference2 を「中断位置」（スクリプト先頭からの文字数）と定めるが、areka は空で送る（完了 `areka-P0-balloon-lifecycle-events` の縮退）。そのため、作者は話がどこで止まったかを知れない。

例: `\s[2]あいうえお` の「あ」まで出たところで止めると、正典では Reference2 が `6` になる。areka では空になる。

**何を変えるか**: `OnBalloonBreak` の Reference2 に、正典の数え方の中断位置を入れる。`OnBalloonBreak` を送る場面と、ほかの Reference は変えない。

## Introduction

本 spec は、`OnBalloonBreak` の Reference2 の縮退をなくす。話が止まったときに、台本のどこまで再生が進んでいたかを、台本の先頭からの文字数で SHIORI へ渡す。

### 正典の文と、そこから決めたこと

[`OnBalloonBreak`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnBalloonBreak) の Reference2（原文のまま）:

> 中断位置。スクリプト先頭からの文字数で表現。文字数はさくらスクリプトのタグも含めたもの。
> 例）\s[2]あいうえお の「あ」までで中断された場合、6

`\s[2]` の 5 文字と「あ」の 1 文字で 6 になる。ここから次の 2 つが決まる。

- 位置は、最後に出た字を含む文字数である。ひと続きの台詞の途中でも、字ごとに変わる。
- バイト数では数えない（UTF-8 のバイト数なら 8 になる）。

ukadoc に書いていないことは areka の決めで補い、【areka の決め】と印を付ける。印の付いた決めは、要件の議論で開発者が承認した（末尾の「議論で決めたこと」）。

### SSP での動き

2026-12-27 に SSP 2.9.52 で測った（`research.md` の「SSP の測定」）。areka は次のように扱う。

- **合わせる所**: SSP は UTF-16 の単位で数える（要件 1.3）。
- **同じだった所**: 待ちのタグは終わりまで含める（要件 2.2）。追記の台本は、その台本だけで数える（要件 1.6）。
- **合わせない所**: SSP の値は、出た字の終わりでなく、続く本文の終わりか次のタグの頭まで先に進んでいる。`\s[2]` の後に 43 字が続く台本を途中の 2 か所で止めると、どちらも本文の終わり（48）になった。続いた `\w9` は、後ろの分まで含めた。ukadoc の例（「あ」までで 6）と食い違うので、ukadoc に合わせる（要件 1.2）。
- **範囲の外の違い**: SSP の Reference0 は、`%username` などを置き換えた後の文字列である。areka の Reference0 は綴りを残すので、要件 3.1 の数え方を使う。
- **測っていない所**: 選択肢の待ちの間（要件 2.3。SSP では止められなかった）、組み合わせの字（要件 1.4）、再生が進む前（要件 2.4）、パラレルの区間（要件 2.6）、空に置き換わる語（要件 3.4）。

### この文書で使う語

- **中断位置**: Reference2 に入れる数。数え方は要件 1〜3 で決める。
- **止めた台本**: 利用者が止めた話の台本。`OnBalloonBreak` の Reference0 に入る文字列と同じで、環境変数の置き換えと `OnTranslate` を済ませている。
- **達した**: 字は、その字が出始める時刻になったこと。タグは、そのタグが働く時刻になったこと。どちらも、中断の前に再生が最後に進んだ時点（再生は 50 ミリ秒ごとに進む）で判断する。画面は字をもっと細かい間隔で出すので、中断位置より 1 字ほど多く見えていることがある。描いた絵が画面に出るまでに時間がかかるので、1 字ほど少なく見えていることもある。この差は許す。【areka の決め】

### 中断位置の例

| 止めた台本 | 止めたとき | 中断位置 | 要件 |
|---|---|---|---|
| `\s[2]あいうえお` | 「あ」まで出た | 6 | 1.2 |
| `𠮷野` | 「𠮷」まで出た | 2 | 1.3 |
| `あ\w9い` | `\w9` で待っている | 4 | 2.2 |
| `\q[はい,OnYes]\e` | 選択肢を待っている | 12 | 2.3 |
| `\q[はい,OnYes]\1\e` | 選択肢を待っている | 14 | 2.1・2.3 |
| `\q[はい,OnYes]\![parallel,1]\s[1]\![parallel,0]\e` | 選択肢を待っている | 45 | 2.6 |
| `%usernameさん` | 利用者の名前の 1 字目が出た | 9 | 3.1 |
| `\_u[0x3042]い` | `\_u` の字（あ）まで出た | 11 | 3.2 |
| `\s[2]あいうえお` | 再生が 1 度も進んでいない | 0 | 2.4 |

## Boundary Context

- **In scope**:
  - 中断位置の数え方と、`OnBalloonBreak` の Reference2 に入れること。
  - 中断位置の記録（ログ）と、位置が分からないときの扱い。
  - 縮退の記録を外すこと（網羅の台帳・`doc/compat-architecture.md` §8）。
- **Out of scope**:
  - `OnBalloonBreak` を送る場面と、Reference0・Reference1。
  - `OnBalloonClose`・`OnBalloonTimeout`。
  - 中断の操作と受理の決まり（完了 `areka-P0-balloon-break`）。
  - 中断位置をほかのイベントや MCP の返事で使うこと。
  - 止めた位置から話を再開する機能。続きを話すかどうかはゴーストの辞書が決める。
- **Adjacent expectations**:
  - `areka-P0-balloon-lifecycle-events`（完了）: `OnBalloonBreak` を送る場面と Reference0 の決まりをそのまま使う。
  - `balloon-append-tags`（完了）: 追記の台本（`\C`）の後の Reference0 は、最後に始まった台本である。中断位置も同じ台本の中で数える。
  - `mcp-strict-errors`（完了）: 誤りの位置を Unicode の文字（スカラー値）の数で示す。中断位置は UTF-16 の単位で数えるので、`𠮷` のように UTF-16 で 2 つになる文字が台本にあると、2 つの数はずれる。誤りの位置の数え方は変えない。
  - `parallel-visual-script`（完了）: 中断位置は主の台本だけで数え、パラレルの流れの進み具合を含めない。台本の中のパラレルの区間は、始まったかどうかだけを見る（要件 2.6）。
  - 台本のタグを足す spec（`range-choice-tag`・`sakura-time-directives` など）: 足したタグにも要件 1〜3 の数え方を当てはめる。

## Requirements

### Requirement 1: 中断位置を渡す
**Objective:** As a ゴーストの作者, I want 話が止まった位置を `OnBalloonBreak` で受け取れること, so that 止められた箇所に合わせて、続きや言い直しの台詞を書ける

#### Acceptance Criteria
1. When 利用者の中断で `OnBalloonBreak` を送るとき, the areka shall Reference2 に中断位置を 10 進の整数で入れる。
2. When 台詞の途中で話が止まったとき, the areka shall 止めた台本の先頭から、最後に達した字の終わりまでの文字数を中断位置とする。タグの綴り（`\`・名前・角括弧・引数）も数える。
3. The areka shall 文字数を UTF-16 の単位（コードユニット）の数で数える。`あ` は 1、`𠮷` は 2 になる。【areka の決め】
4. When 2 つ以上の Unicode の文字を組み合わせた 1 字（結合文字や絵文字の組み合わせ）に達したとき, the areka shall その字を作る Unicode の文字を全部、1.3 の単位で数える。【areka の決め】
5. The areka shall 中断位置を、同じ `OnBalloonBreak` の Reference0 の文字列の中で数える。
6. When 追記の台本（`\C` で始まる台本）の再生を利用者が止めたとき, the areka shall 追記の台本の先頭から数え、前の台本の文字数を足さない。【areka の決め】

### Requirement 2: タグと待ちの数え方
**Objective:** As a ゴーストの作者, I want 待ちや選択肢の間に止められたときも位置の決まりがはっきりしていること, so that 位置から残りの台本を切り出しても、済んだタグをくり返さない

#### Acceptance Criteria
1. When 再生がタグに達した後で話が止まったとき, the areka shall そのタグの終わりまでを中断位置に含める。文字を出さないタグ（表情・改行・`\0`・`\1` などの話者の切り替え）も同じに扱う。【areka の決め】
2. While 待ちのタグ（`\w`・`\_w` など）か、終わりを待つ命令の途中にある間, when 利用者が話を止めたとき, the areka shall そのタグの終わりまでを中断位置に含める。【areka の決め】
3. While 選択肢の待ちの間, when 利用者が話を止めたとき, the areka shall 最後に達した字かタグの終わりを中断位置とし、台本の終わりの `\e`・`\-` を含めない。【areka の決め】
4. If 再生が 1 度も進まないうちに話が止まったとき, then the areka shall 中断位置を `0` とする。
5. When 再生で何も起きないタグ（知らないタグ・読めない文字の番号・`\*`・開いていない `\_a` の閉じ・先頭でない `\C`）が台本にあるとき, the areka shall それより後ろの字かタグに達したときに初めて、そのタグの綴りを中断位置に含める。【areka の決め】
6. When 台本の中のパラレルの区間（`\![parallel,1]` から `\![parallel,0]` まで）が始まった後で話が止まったとき, the areka shall 区間がどこまで進んだかによらず、閉じる印の終わりまでを中断位置に含める。閉じる印が無ければ、`\e` の前か台本の終わりまでを含める。当てるタグが無くて始まらない区間は、何も起きないタグ（2.5）と同じに扱う。【areka の決め】

### Requirement 3: 台本の綴りと出る字が違うところの数え方
**Objective:** As a ゴーストの作者, I want 利用者の名前などに置き換わる語を使っても、Reference0 と Reference2 が食い違わないこと, so that 名前の長さによらず同じ辞書で位置を扱える

#### Acceptance Criteria
1. When 止めた台本に残っている `%username` などの語が置き換わった字のうち、1 字目に達したとき, the areka shall その語の綴りの全部を中断位置に含め、置き換わった字の数は数えない。areka が知らず、綴りのまま画面に出る `%名前` も同じに扱う。【areka の決め】
2. When 文字の番号のタグ（`\_u[…]`・`\_m[…]`）の字に達したとき, the areka shall そのタグの綴りの全部を中断位置に含める。
3. When `\\`・`\%` のように 2 文字の綴りで 1 字を出すところに達したとき, the areka shall 綴りの 2 文字を数える。
4. When `%username` などの語が空の文字列に置き換わったとき, the areka shall その語を、文字を出さないタグ（要件 2.1）と同じに数える。【areka の決め】

### Requirement 4: 記録と、位置が分からないとき
**Objective:** As a 開発者, I want 渡した位置と渡せなかったことが記録に残ること, so that ゴーストの作者から「位置がおかしい」と言われたときに調べられる

#### Acceptance Criteria
1. When `OnBalloonBreak` を送ったとき, the areka shall 送ったことの記録に中断位置を含める。
2. If 中断位置が分からないとき, then the areka shall Reference2 を空にして `OnBalloonBreak` を送り、位置が分からなかったことを警告として記録に残す。

### Requirement 5: 変えない動き
**Objective:** As a 利用者, I want 話の見え方と止め方が今までと同じであること, so that 位置を渡す変更で、今動いているゴーストの動きが変わらない

#### Acceptance Criteria
1. The areka shall 台本の再生（字・タグの順番と時刻）を、本 spec の前と同じにする。
2. The areka shall `OnBalloonBreak` を送る場面・Reference0・Reference1 と、`OnBalloonClose`・`OnBalloonTimeout` を変えない。
3. When 同じ台本を同じ時点で止めたとき, the areka shall 誤りを厳しく調べる台本（MCP の strict）でも普通の台本でも、同じ中断位置を渡す。
4. The areka shall strict の台本の誤りの記録（内容・順番・位置）を変えない。

### Requirement 6: テストと文書
**Objective:** As a 開発者, I want 中断位置の決まりがテストと文書で確かめられること, so that 後からタグを足しても位置がずれたことに気付ける

#### Acceptance Criteria
1. The テスト shall 正典の例（`\s[2]あいうえお` の「あ」で `6`）と「中断位置の例」の表の全部の行を、実際の時間・画面・SHIORI に左右されない決定論テストで確かめる。
2. The テスト shall 利用者の中断から `OnBalloonBreak` の Reference2 までの通しと、要件 4.2 の位置が分からないときの扱いを確かめる。
3. When 実装が終わったとき, the 網羅の台帳 shall `OnBalloonBreak` の状態を `implemented` とし、Reference2 の縮退の説明を残さない。台帳から数えた文書（`briefing.md`・`briefing-shiori.md`）と、機械が作る報告も台帳に合わせる。
4. When 実装が終わったとき, the `doc/compat-architecture.md` §8 shall `OnBalloonBreak` の行から縮退を外し、【areka の決め】の印の付いた決め・画面との 1 字ほどの差・SSP で測った結果（同じ所・違う所・測っていない所）を載せる。

## 議論で決めたこと

2026-12-23、開発者が全部を推奨案どおり承認した。どれも ukadoc に書いていない。SSP で測って違うと分かったら、数え方を直す。2026-12-27 に測り、番号 1 を直した。ほかの違いを合わせない理由は「SSP での動き」に書いた。

| 番号 | 問い | 決め | 要件 |
|---|---|---|---|
| 1 | 文字の単位 | UTF-16 の単位（`𠮷` は 2）。SSP の実測に合わせる。台本の検査と strict の記録は Unicode の文字で数えるので、単位が違う | 1.3・1.4 |
| 2 | 働いたタグと、待っている途中のタグを含めるか | 含める。何も起きないタグは、後ろの字かタグに達したときに数える。`\e`・`\-` は含めない | 2.1・2.2・2.3・2.5 |
| 3 | `%username` などの途中で止めたとき | 1 字目が出たら語の全部を含める。知らない `%名前` も同じ | 3.1・3.4 |
| 4 | 追記の台本（`\C`）で止めたとき | 追記の台本だけで数える | 1.6 |
| 5 | 画面との 1 字ほどの差 | 許して、`doc/compat-architecture.md` §8 に書く | 用語「達した」・1.2・6.4 |
| 6 | 位置が分からないとき | Reference2 を空にして送り、警告を残す | 4.2 |
| 7 | 始まったパラレルの区間を、すぐに含めるか（2026-12-27 に開発者が承認） | 含める。閉じる印の終わりまでを 1 つのまとまりとして数える | 2.6 |

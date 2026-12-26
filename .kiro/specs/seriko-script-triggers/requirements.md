# Requirements Document

## Project Description (Input)

- **だれが困っているか**: ゴーストの作者と、シェルの作者。台本に書いた `\i[ID番号]` と、シェルに書いた `yen-e` が動かない。
- **今の状況**（2026-12-23 に `main` の `e501787` で確かめた）:
  - 台本の `\i[ID番号]` は知らないタグとして捨てられ、警告が 1 行残る。同梱の検体 `emily4` は、`\s[20]\i[61]` のように看板を持つ面を出してから文字の入った看板を重ねる台本を多く持つが、看板の文字が出ない。
  - `yen-e`（台本の `\e` で再生する）のアニメーションは、控えめな記録を残して採られない。
  - `never`（自動では動かない）のアニメーションは、ほかのアニメーションの `start` などから呼べる（`seriko-pattern-calls` が作った）。台本から呼ぶ口は無い。
  - `animation*.name` で付けた名前の行は、記録なしで捨てられる。
- **何を変えるか**: `\i[ID番号]` で、今のスコープの今の面にあるアニメーションを 1 回再生する。番号の代わりに名前でも指せる。`yen-e` のアニメーションを、台本の `\e` が来た時に 1 回再生する。

出どころは `brief.md`（後の節が前の節を上書きする）。

## Introduction

正典（ukadoc）が書くことは次のとおり。引用は 2026-12-23 に引いた文である。

| 項目 | 正典の文 | 出どころ |
|---|---|---|
| `\i[ID番号]` | 「現スコープ側にID番号のサーフェスアニメーションを表示する。surfaces.txtのanimation*.nameで定義された文字列をIDの代わりに使用できる。」 | https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#i-ID |
| `yen-e` | 「SakuraScriptで\eが来た時に実行。」 | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#yen-e |
| `never` | 「自動では実行されない。他のアニメーションからのstartメソッドやalternativestartメソッドなどによる呼びだしか、さくらスクリプトの\i[*]などによる命令以外では再生しないアニメーションに対して指定する。」 | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#never |
| `animation*.name` | 「アニメーションの名前。animationIDと同様に、\i[]タグ・\![anim]タグ・start,stop・exclusivemodeなどのID欄に使用できる。」 | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#animation-star-.name |
| `\e` | 「イベント、メッセージを終了する。この後に書かれたスクリプトは実行・表示されない。」 | https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#e |
| `exclusive` | 「exclusiveオプションのアニメーションの終了まで、他のいかなるアニメーションも新たに開始されない。」 | https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#animation-star-.option |

正典が書いていない細部は、この文書で決めた。決めと理由は末尾の「決め」に番号（A1〜A14）を付けて並べる（2026-12-23 に開発者が承認）。

この文書で使う語:
- **今の面**: そのスコープが今表示しているシェルのサーフェス。着せ替えや element定義で中に置いた部品の面は含まない。
- **部品**: 今の面の中に置かれた別のサーフェス。
- **呼び出し**: `start` など、pattern定義から別のアニメーションを始める語の働き（`seriko-pattern-calls`）。
- **`\e` の時刻**: `\e` より前の文字と待ちがすべて済み、台本が `\e` に着いた時刻。
- **警告**: 既定の記録の水準で見える記録。

## Boundary Context

- **In scope**: `\i[ID番号]`（番号と名前）、interval の `yen-e`、`yen-e` を含む `+` の組み合わせ、`\i` で `never` を呼ぶこと、`animation*.name` の読み取り（`keyframe-definition` より先に実装する場合だけ）、台本を調べる道具（MCP の `check_script`）の答え（今のシェルに無いアニメーションの警告を含む）、決定論のテスト、検体での実機の確かめ、網羅台帳の 4 行と互換の対応表。
- **Out of scope**:
  - `\i[ID,wait]`・`\__w[animation,ID]`・`\![anim,…]`（`anim-script-control` が、この spec の後に作る）。
  - pattern定義の呼び出しと `exclusive` の相手の欄で、名前を使うこと。
  - interval の `starttalk`・`endtalk`。
  - 旧仕様の `\z`（正典は「[旧仕様]選択肢を含むスクリプトにおける\e」と書く）を `\e` として読むこと。
  - プロパティ `currentghost.scope(ID).animation.num` でアニメーションを始めること。
  - バルーンの面のアニメーション。
  - 台本の進み方と、絵の合成のしかた。
- **Adjacent expectations**:
  - `keyframe-definition` の設計が先に `main` に入っている（2026-12-23）。`animation*.name` の読み方と置き場はその設計に従う。同じ名前が重なった行も数字だけの名前も、そのまま届く。どれを選ぶかはこの spec が決める。
  - `anim-script-control` は、この spec の番号と名前の選び方（要件 2）を使う。
  - 呼び出しの働き（`seriko-pattern-calls`）と `exclusive` の決まり（`seriko-animation-options`）は、要件 7.6 の 1 点のほかは変えない。台本から始める道に同じ決まりを当てる。
  - `\e` の無い台本に `\e` を補うかどうかは、SHIORI と送り手の側が決める。

## Requirements

### Requirement 1: `\i[ID番号]` で 1 回再生する
**Objective:** As a ゴーストの作者, I want 台本の途中で立ち絵のアニメーションを始められること, so that 台詞に合わせて仕草や看板を出せる

#### Acceptance Criteria
1. When 台本が `\i[ID番号]` に着いたとき, the areka shall 今のスコープの今の面にあるその番号のアニメーションを、着いた時刻に最初の pattern から 1 回始める。
2. When `\s[面]` のすぐ後に `\i[ID番号]` が書かれているとき, the areka shall 切り替えた後の面でその番号のアニメーションを探す。
3. When `\i[ID番号]` のすぐ後に `\s[面]` が書かれているとき, the areka shall 切り替える前の面で始め、面の切り替えには今までの決まりを当てる。`shared-index` の引き継ぎは、シェルのほかの面の interval によらず効かせる。
4. When interval が `never` のアニメーションが `\i` で指されたとき, the areka shall それを再生する。
5. When interval が `never` 以外の、再生できるアニメーションが `\i` で指されたとき, the areka shall それも 1 回始め、そのアニメーションが自動で始まる決まりは変えない。（決め A1）
6. When 再生中のアニメーションが `\i` でもう一度指されたとき, the areka shall 最初の pattern からやり直す。（決め A2）
7. When 1 つの台本に `\i` が続けて書かれているとき, the areka shall 書いた順に全部を始め、`exclusive` の決まりが止める物のほかは、先に始めた再生を止めない。
8. The areka shall 着せ替え・`always`・当たり判定に乗っている間だけ動くアニメーションが `\i` で指されたとき、呼び出しの `start` で指されたときと同じに扱う。着せ替えが無効なアニメーションも同じで、3.1 の警告の対象にしない。（決め A1）
9. The areka shall `\i` で台本を待たせず、後ろの文字と命令の時刻を変えない。
10. When `\i` のほかに表示を変える命令も文字も無い台本が再生されたとき, the areka shall 今の `\s` だけの台本と同じに扱い、前の台詞を消す。（決め A13）
11. While interval が `never` のアニメーションがどこからも呼ばれていないとき, the areka shall それを再生しない。

### Requirement 2: 番号と名前の選び方
**Objective:** As a ゴーストの作者, I want 番号の代わりに名前でアニメーションを指せること, so that シェルの番号を覚えずに台本を書ける

#### Acceptance Criteria
1. When `\i[名前]` の名前が今の面のアニメーションに付いているとき, the areka shall そのアニメーションを番号で指したときと同じに扱う。
2. The areka shall 名前を、大文字と小文字を区別した完全一致で見分ける。
3. The areka shall ID の欄が半角の数字だけのとき、番号として読み、名前としては探さない。（決め A3）
4. If 今の面の 2 つ以上のアニメーションに同じ名前が付いているとき, then the areka shall 再生できるもののうち番号の最も小さいものだけを始め、名前が重なっていることと選んだ番号を警告する。（決め A4）
5. If element の固有名とアニメーションの名前が同じとき, then the areka shall `\i` ではアニメーションを選ぶ。
6. The areka shall 部品の面にだけあるアニメーションを `\i` の相手にしない。（決め A5）

### Requirement 3: `\i` で始められないとき
**Objective:** As a ゴーストの作者, I want 指し間違いが記録に残ること, so that アニメーションが出ない理由を調べられる

#### Acceptance Criteria
1. If 指した番号か名前の、再生できるアニメーションが今の面に無いとき, then the areka shall 何も始めず、スコープ・面の番号・書かれた ID を添えて警告し、台本を続ける。
2. If 今のスコープが面を表示していないとき, then the areka shall 何も始めず、スコープと書かれた ID を添えて警告し、台本を続ける。
3. If `\i` に ID が書かれていないとき（`\i` だけ・`\i[]`）, then the areka shall 何も始めずに警告し、台本を続ける。
4. If ID の欄の数字が番号として扱える大きさを越えるとき, then the areka shall 3.1 と同じに扱う。
5. While `anim-script-control` が着地していない間, when `\i[ID,wait]` など 2 つ以上の欄を持つ `\i` が書かれているとき, the areka shall 今までどおりタグの全体を使わずに警告する。（決め A6）

### Requirement 4: `animation*.name` の読み取り
**Objective:** As a シェルの作者, I want アニメーションに付けた名前が読まれること, so that ゴーストの作者に番号でなく名前を伝えられる

#### Acceptance Criteria
1. When サーフェスのブレスに `animation*.name,名前` の行が在るとき, the areka shall その番号のアニメーションに名前を付ける。
2. When 同じブレスの同じ番号に名前の行が 2 つ以上在るとき, the areka shall 空でない最後の行を使う。
3. If 名前が空か、同じブレスのその番号に pattern が 1 つも無いとき, then the areka shall その行を使わず、新しいアニメーションを作らない。
4. When 同じ面の同じ番号のアニメーションが後のブレスや追記で定義されたとき, the areka shall 後の定義の名前も pattern と一緒に捨てる。
5. The areka shall 名前の行を足しただけのシェルで、絵・自動の再生・読み込みの記録を変えない。
6. Where `keyframe-definition` の実装が先に `main` に入っている場合, the areka shall その読み取りの結果を使い、同じ行を読む所を 2 つ作らない。

### Requirement 5: `\e` で `yen-e` を再生する
**Objective:** As a シェルの作者, I want 台詞の終わりに決まった仕草をさせられること, so that 台本に命令を書かなくても話し終わりが絵で分かる

#### Acceptance Criteria
1. When 台本が `\e` に着いたとき, the areka shall そのゴーストが表示している全部のスコープの今の面で、interval が `yen-e` のアニメーションを `\e` の時刻に 1 回ずつ始める。（決め A7）
2. When 台本に `\e` が 2 つ以上書かれているとき, the areka shall 最初の `\e` だけで `yen-e` を起こす。
3. When 選択肢を持つ台本が `\e` に着いたとき, the areka shall 選択を待つ前に `yen-e` を起こし、選択が済んだときや時間切れのときに同じ台本の `\e` で重ねて起こさない。（決め A8）
4. When 書かれた `\e` に着くまでに表示するものが何も無い台本（`\e` だけ・`\0\e` など）が再生されたとき, the areka shall `yen-e` を起こし、出ているバルーンの文字と、バルーンを閉じるまでの残り時間を変えない。始まりの時刻は、直前に処理したフレームの時刻でよい。（決め A9）
5. If 台本が `\e` を書かずに末尾で終わったか、`\-` で終わったとき, then the areka shall `yen-e` を起こさない。（決め A10）
6. If 台本が `\e` に着く前に、利用者の操作・別の台本・ゴーストの終了で中断されたとき, then the areka shall `yen-e` を起こさない。（決め A10）
7. While `yen-e` のアニメーションが再生中のとき, when 次の `\e` が来たとき, the areka shall その再生を続け、始め直さず、後からも始めない。（決め A2）
8. When 部品の面に `yen-e` のアニメーションがあるとき, the areka shall `talk`・`runonce` と同じ決まりで、部品の中でもそれを始める。
9. The areka shall `\e` が来た後に表示した面で、過ぎた `\e` の分を始めない。
10. The areka shall `yen-e` を起こすことで、台本の長さと、終わりを SHIORI や送り手に知らせる時機を変えない。5.4 の台本でも、終わりの知らせを次のフレームまで待たせない。
11. The areka shall `yen-e` を小文字の完全一致で見分け、大文字を含む綴りには今の記録を残す。

### Requirement 6: `yen-e` を含む組み合わせ
**Objective:** As a シェルの作者, I want 着せ替えを着ている間だけ話し終わりに動かせること, so that 着ている服や持ち物に合わせた仕草を付けられる

#### Acceptance Criteria
1. When interval が `bind+yen-e` のアニメーションがあり、その着せ替えが有効な間に `\e` が来たとき, the areka shall それを 1 回始める。（決め A11）
2. While その着せ替えが無効なとき, the areka shall `bind+yen-e` を `\e` で始めず、有効になった後にも過ぎた `\e` の分を始めない。
3. When `runonce+yen-e` か `bind+runonce+yen-e` が書かれているとき, the areka shall 最初の 1 回を今の `runonce` の組み合わせと同じ決まりで始め、その後は `\e` ごとに 1 回始める。（決め A11）
4. The areka shall `yen-e` を含む組み合わせの語の順・絵の外形・着せ替えの付け外しを、`talk,数値` を含む組み合わせと同じ決まりで扱う。
5. If `yen-e` がほかの繰り返し始める語（`random`・`sometimes`・`rarely`・`periodic`・`talk`）か `always`・`hover` とつながれているとき, then the areka shall 動かさず、今の「動かさない組み合わせ」の警告を残す。
6. If `never` がほかの語とつながれているとき, then the areka shall 今までどおり動かさず、警告を残す。（決め A11）

### Requirement 7: `exclusive` との関係
**Objective:** As a シェルの作者, I want 台本から始めたアニメーションにも `exclusive` が効くこと, so that ほかの始まり方と同じ決まりで絵の重なりを防げる

#### Acceptance Criteria
1. While 排他のアニメーションが再生中で、`\i` か `\e` で始める相手がその排他の対象のとき, the areka shall 相手を始めず、理由を記録し、排他が終わった後にも始めない。
2. When 排他のアニメーションが `\i` か `\e` で始まったとき, the areka shall 今の決まりどおり、対象の再生をその時刻に止め、終わって残っている絵も消す。
3. When 同じ時刻に続けて書かれた `\i` が排他のアニメーションとその対象を指すとき, the areka shall 書いた順に当て、先の排他のアニメーションを残して後の対象を始めない。
4. When 1 つの `\e` で排他のアニメーションとその対象が同時に始まる時機を迎えたとき, the areka shall 排他のアニメーションを先に決める。
5. When 再生中の排他のアニメーション自身が `\i` で指されたとき, the areka shall 最初の pattern からやり直す。
6. The areka shall 排他のアニメーションを、再生の長さが 0（待ち 0 のコマ 1 つだけなど）でも、始めた時刻ちょうどには再生中と数える。台本からに限らず、どの始まり方にも同じに当てる。（決め A14）
7. When 長さ 0 の排他のアニメーションが `always` の相手を止めたとき, the areka shall その `always` を同じ時刻に頭から始め直し、絵を一度も消さない。

### Requirement 8: 記録と台本を調べる道具
**Objective:** As a ゴーストの作者, I want 正しく書いたタグが間違いとして報告されないこと, so that 道具の答えを信じて台本を直せる

#### Acceptance Criteria
1. When `\i[ID]` を持つ台本を `check_script` で調べるか、厳しい検査を付けて再生したとき, the areka shall それを知らないタグとしても、受け手の無い命令としても報告しない。
2. The areka shall `\e` で `yen-e` を起こすための内部の知らせを、`check_script` の答えにも厳しい検査の記録にも出さない。
3. When `\i` か `\e` でアニメーションを始めたとき, the areka shall スコープ・アニメーションの番号・始めた時刻・きっかけの種類を、調べるときの水準の記録に残す。
4. The areka shall `yen-e` を採ったことを、`talk`・`runonce`・`periodic` と同じ形で、シェルを読み込むときにアニメーション 1 本につき 1 件記録する。
5. The areka shall `\i` も `yen-e` も使わないゴーストとシェルで、7.6・7.7 が変えるものと、次の例外のほかは、絵・再生の時刻・記録を変えない。例外: `never` か `random` などだけのシェルで今は切れている、`shared-index` の引き継ぎを効くようにする。
6. When `check_script` で調べる台本の `\i[ID]` が、台本の中で面が決まっているスコープに向いていて、その面に指した番号か名前の再生できるアニメーションが無いとき, the areka shall `missing_animation` として、タグの位置と文面を添えて知らせる。（決め A12）
7. If 台本の中でそのスコープの面が決まらないか、途中でシェルかゴーストが替わるとき, then the areka shall その `\i` に `missing_animation` を出さない。
8. When 厳しい検査を付けた再生で、`\i[ID]` が 3.1 で始められなかったとき, the areka shall `check_script` と同じ種類と文面で検査の記録に残す。

### Requirement 9: 確かめと文書
**Objective:** As a 開発者, I want 決めた働きがテストと文書で追えること, so that 後の spec が同じ決まりの上に作れる

#### Acceptance Criteria
1. The areka shall 要件 1〜8 の働きを、実際の時計に頼らず時刻を渡すテストで判定できるようにする。
2. The areka shall 1 フレームの途中の時刻に来た `\i` と `\e` でも、来た時刻をそのまま再生の始まりにする。
3. When 実装を終えるとき, the 開発者 shall Windows の実機で、検体 `emily4` の `\s[20]\i[61]` で看板が出ることと、`yen-e`・`never`・名前を持つ面を足した検体で要件 1・2・5 の働きを確かめる。
4. When 実装を終えるとき, the 開発者 shall 網羅台帳の `yen-e`・`never`・`animation*.name`・`\i[ID番号]` の 4 行を、着地したときの動きに合わせて直す。`never` の行はもう「実装済み」なので、台本から呼ぶ口が無いと書いた備考だけを直す。（決め A12）
5. When 実装を終えるとき, the 開発者 shall 正典が書いていない所の決め（下の「決め」）を `doc/compat-architecture.md` の §8 に書き、`yen-e` を含む組み合わせを動かさないと書いた今の記述を直す。
6. When 実装を終えるとき, the 開発者 shall `doc/ssp-mcp/areka-tools.md` の、`\i` を知らないタグの例に挙げた行を別のタグの例に替え、`missing_animation` を「名前だけ予約した種類」から、今出す種類へ移す。

## 決め

正典も `brief.md` も決めていない所の決め。2026-12-23 の要件の話し合いで、開発者が A1〜A14 を承認した（A12 の `missing_animation` は、後の spec に回す案を開発者が退け、この spec で出すと決めた）。A2（`\i` の側）・A7・A9・A10 は SSP で測っていない。測ることをタスクの先頭に置き、外れたときに直す所を設計に書く。

| 番号 | 決め | 理由 | 採らなかった案 |
|---|---|---|---|
| A1 | `\i` は interval の種類を問わず、`start` で呼べる相手をすべて指せる。知らない語や `starttalk` のように再生の表に載らない物は指せない | 正典の `\i` は相手の interval を限らない。`start` も限っていない | `never` だけに限る。または、再生の表に載らない interval も `\i` でだけ動かす |
| A2 | 再生中の相手は、`\i` なら頭からやり直し、`\e` なら続ける | SSP は再生中の相手を `start` で呼ぶと頭からやり直す（`seriko-pattern-calls` の測り M1。`\i` では測っていない）。`talk`・`runonce`・`periodic` は、再生中に来た回を見送る | どちらも頭からやり直す。またはどちらも続ける |
| A3 | 半角の数字だけの ID は常に番号。数字だけの名前は `\i` では使えない | 面によって番号になったり名前になったりしない | 番号が無いときだけ名前を探す |
| A4 | 名前が重なったら、再生できるもののうち番号の最も小さいもの 1 つ | 名前は 1 つの ID の代わりに書く物。`doc/keyframe-grammar.md` の 5 章も、同じ名前は番号の小さい順に見る | 同じ名前の物を全部始める |
| A5 | 相手は今の面のアニメーションだけで、部品の中は探さない | 正典の例は「サーフェス0番に設定された、アニメーション1番」と書く | 部品の中も探す |
| A6 | `\i[ID,wait]` は、`anim-script-control` が作るまで全体を使わない | 待たずに始めると、作者が書いた「終わってから話す」順と違う見え方になる | 待たずに再生だけ行い、待ちを使えないことを警告する |
| A7 | `\e` は、表示中の全部のスコープの `yen-e` を起こす | `starttalk`・`endtalk` の項は「該当するスコープ」と書くが、`yen-e` の項はスコープに触れない | `\e` のときのスコープだけ。または、その台本で話したスコープだけ |
| A8 | 選択肢の台本では、選択を待つ前に起こす | `\e` は選択を待つ前に着く | 選択が済んだ後に起こす |
| A9 | `\e` だけの台本でも起こし、バルーンは今までどおり消さない。始まりは直前のフレームの時刻とし、終わりは待たせない | 正典の「\eが来た時」に当たる。トークは最初のフレームまで時刻を知らないので、時刻を正確にすると終わりの知らせが遅れる。今の areka は、`\e` だけの台本で前の台詞を消さない | 中身の無い台本では起こさない |
| A10 | 書かれた `\e` に着いたときだけ起こす。`\e` の無い台本・`\-`・中断では起こさない | 正典の「\eが来た時」を字面どおりに読む。ただし「さくらスクリプトの寿命」の項は「スクリプト終了(\eの実行時)」と書き、終わりを `\e` と同じに見る読み方もできる | `\e` の無い台本の末尾でも起こす |
| A11 | `yen-e` は `bind` と `runonce` につなげる。`never` はつなげない | 正典は組み合わせられる語を限っておらず、例に `yen-e` は無い。`talk` と同じ決まりに載せられる。`never` をつないでも足す働きが無い | `yen-e` の組み合わせも今までどおり動かさず、警告する |
| A12 | `missing_animation` の警告は、この spec で `check_script` と厳しい検査に出す。`animation*.name` の状態を網羅台帳で「実装済み」にするのも、この spec の着地のとき | `doc/ssp-mcp/areka-tools.md` は「areka が `\i` に対応した後」に出すと予約している。`keyframe-definition` は名前を読むだけで、使う命令を作らない | 警告を `anim-script-control` へ回す。台帳は `\![anim,…]` と `start` でも使えるようになるまで待つ |
| A13 | `\i` だけの台本は、前の台詞を消す | `\s` だけの台本・着せ替えだけの台本と同じ | 前の台詞を残す |
| A14 | 長さ 0 の排他のアニメーションも、始めた時刻ちょうどには再生中と数える | SSP の測り（`completed/seriko-animation-options/research.md` の §8.5 の M2・M3）に合う。検体 `emily4` の看板の出し替えがこれに頼る | 台本からの開始だけに当てる。または今のまま変えない |

# Requirements Document

## Project Description (Input)

**誰の何が困っているか**: デスクトップの利用者と運用者は、台本が areka の外（OS・ファイル・ネットワーク・他のアプリ）へ影響するタグを実行しても、それが誰の台本だったかを後から確かめにくい。MCP のエージェントは `sakurascript` と `raise_event` で正典のタグを何でも実行させられ、その中にはファイルの実行（`\![open,file]`）のように影響が areka の外へ出るものがある。エージェントの側も、送る前に台本の影響の範囲を知る手段が無い。

**今の状態**: 台本の出どころは再生の終わりまで運ばれている（`script-security-level`）。開く系のタグは開くたびに記録が残る（`open-external-tags`）が、記録に出どころが載らない。タグの影響の範囲を表す分類は無い。areka の内部の運び名（`areka.prop.set`・`\f` など）を、台本が `\!` の名前として直に書ける。

**何を変えるか**: 影響の範囲を高・中・低の 3 段に分け、さくらスクリプトの全タグの段を 1 つの表に持つ。低は制約も記録もしない。中と高は止めずに実行し、段と出どころを付けて記録する。`check_script` は、台本の中の中と高のタグを知らせる。内部の運び名は台本から書けなくする。同意を尋ねる窓は別の spec に分ける。

## Introduction

開発者の考え方は次のとおり（2026-10-05）。

- エージェントは初めから強い権限を持っているので、ベースウェアが少し制約しても守りにはならない。
- 区分けするなら、ベースウェアの外に影響するものには特に留意する。ベースウェアの中への影響は「中」、その場のゴーストの振る舞いだけなら「低」で、気にしない。ゴーストの切替も「低」とする。

この spec は、この考え方を表・記録・`check_script` の答えにする。タグを止める機能は持たない。

例:

| MCP から送る台本 | 再生 | 残る記録 | `check_script` の答え |
|---|---|---|---|
| `\0\s[0]こんにちは\e` | 今と同じ | 増えない | 今と同じ |
| `\![change,ghost,えも]` | 切り替わる（低） | 増えない | 今と同じ |
| `\![execute,install,url,https://example.com/a.nar]` | 入れる（中） | 「中・MCP・この綴り」が分かる | 診断の後に「中」が 1 件 |
| `\![open,file,notepad.exe]` | 開く（高） | 今の記録に「高・MCP」が加わる | 診断の後に「高」が 1 件 |
| `\![areka.prop.set,areka.boot.count,0]` | 何も起きない（今は起動の回数が書き換わる） | 警告 1 件 | `unknown_command` 1 件（今は 0 件） |

### 用語

- **影響の段**: タグの影響が届く範囲。高・中・低の 3 つ（要件 1）。
- **段の表**: タグと段の組を並べた 1 つの表。中身は「付録: タグと段の表」。
- **出どころ**: 台本がどこから来たか。`script-security-level` が運ぶ値と、台本の送り手（ゴースト自身・別のゴースト・MCP のツール）を合わせたもの。
- **影響の記録**: 中・高のタグを実行したときに残す記録（要件 4）。
- **内部の運び名**: areka が、`\!` ではないタグや内部の指示を `\!` と同じ形で運ぶために使う名前。2026-12-23 の時点では `\f`・`\C`・`\p`・`\v`・`\j`・`areka.prop.set` の 6 つで、設計済みの spec が `\t`・`\_b` などを足す。
- **正典**: ukadoc の「さくらスクリプトリスト」（https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html 。2026-12-23 に全項目をたどった）。

### 決定と仮定

すべて開発者が確定した。Q1〜Q10 は 2026-12-23 の要件の話し合いの答え（`/kiro-wave` の親のセッションで返事の案を見て承認し、このセッションへ届けた。このセッションで親の記録を確かめた）。

| # | 議題 | 答え | 理由 | 関わる要件 |
|---|---|---|---|---|
| D1 | 低の扱い | **確定**: 制約なし。ゴースト切替は低 | 開発者（2026-10-05） | 1・3 |
| D2 | 同意の窓だけ windows-reactor 待ち | **確定**: 表・判定・記録は待たない | 開発者（2026-11-01） | 範囲 |
| Q1 | 同意の窓の置き場所 | **確定**: 別の spec `script-consent-window` に分ける。brief は本 spec の文書の PR に入れる | 窓は未実装の `reactor-compact-settings` を待つ。同じ spec に置くと、待たない部分まで完了できない | 範囲 |
| Q2 | 中・高の扱い | **確定**: どちらも、どの出どころでも止めない。段と出どころを記録する | 止めても守りにならない（開発者）。いま動いているゴーストと MCP の使い方を壊さない | 3・4 |
| Q3 | ゴースト自身の台本の中・高も記録するか | **確定**: する | 開く系は「開くたびに必ず記録」と決まっている。出どころで変えると、記録が無いときに「実行していない」と言い切れない | 4 |
| Q4 | 記録の種別と水準 | **確定**: `info` で、`get_log` の `status` か、今その機能の記録が入る種別 | 正しく動いた結果なので、`error` の種別に混ぜない。種別を増やすと SSP と同じ形の `get_log` が変わる | 4 |
| Q5 | `check_script` に段をどう載せるか | **確定**: 診断とは別の行にする。件数にも診断の種類にも入れない | 診断は「効かない箇所」で、段は誤りではない。診断にすると strict の記録と同じ集まりにする約束（`mcp-strict-errors`）が崩れる | 5 |
| Q6 | 内部の運び名 | **確定**: どの出どころの台本からも書けなくする。台本を読む段で落とし、知らない命令と同じに知らせる | 正典に無い書き方で、使う作者は居ないと見る。読む段で一度に落とせば、これから足す運び名も塞げる | 6 |
| Q7 | `\![raise]` などが起こしたイベントの応答の台本の出どころ | **確定**: 今運ばれている値をそのまま記録する。元の台本まではさかのぼらない | `sakura-raise-directive` が決めた値を変えない。元の台本は `get_log` の `script` に残る | 4 |
| Q9 | 記録の中の秘密を伏せるか | **確定**: 今の「開いた」記録の欄は変えず、新しい記録にも綴りと対象をそのまま載せる。未実装の `http-post` などは、実装する spec が決める | 再生した台本の全文が、もともと `get_log` の `script` に残る。ここだけ伏せても隠せない | 4 |
| Q10 | MCP の `reload`・`set_property` など、台本を通らない道具 | **確定**: 範囲に含める。道具ごとに段を決め、中と高は記録する | brief の範囲に `reload` が在る。台本と道具のどちらでも同じ影響は同じに残す | 9 |
| Q8 | 段の境目で迷うタグ | **確定**: 付録の「境目のタグ」。`\![set,property]` は全部を低とする | 付録に 1 件ずつ書く | 2 |

## Boundary Context

- **In scope**:
  - 影響の段の定義と、正典の全タグ・areka 独自の `\!` の段の表。
  - 段の表と実装・文書がずれたら検査で落とすこと。
  - 中・高のタグを実行したときの、段と出どころの記録。
  - `check_script` の答えに中・高のタグを載せること。
  - MCP の道具の段と、中・高に当たる道具の実行の記録。
  - 内部の運び名を台本から書けなくすること。
  - `doc/` の表・`areka-tools.md`・互換の記録（`doc/COMPAT_ARCHITECTURE.md` §8）の更新。
- **Out of scope**:
  - **同意を尋ねる窓**。別の spec `script-consent-window` に分ける（Q1）。引き継ぐ決まりは下の「同意の窓へ引き継ぐこと」。
  - 段によってタグを止めること・遅らせること・利用者に尋ねること。
  - 正典の `SecurityLevel` による制限と、その判定の表（`script-security-level`）。
  - 出どころの運び方と決め方を変えること。
  - 未実装のタグの実装。段の表には載せるが、実行されないので記録も出ない。
  - 利用者が自分の手で行う操作の段（メニュー・説明書の窓のリンクのクリック・設定の窓）。誰がしたかは利用者自身が知っている。
  - 設定画面の項目。利用者が覚えさせる値は 0 個（`doc/settings-map.md`）。
  - エージェントの側の権限の設定。
- **Adjacent expectations**:
  - `script-security-level`（完了）: 出どころが再生の終わりまで運ばれ、`raise_event` の応答の台本には MCP の出どころが付き、選択肢の `script:` は元の台本の出どころと送り手を引き継ぐ。本 spec はこれを読むだけにする。
  - `open-external-tags`（完了）: 外を開くタグは 1 か所の処理を通り、開くたびに `info` の記録が 1 件残る。本 spec はこの約束（1 回に 1 件・失敗は `error`）を保ち、欄を足す。
  - `mcp-strict-errors`（完了）: `check_script` の診断と strict の記録は同じ集まり。本 spec は診断の種類・文面・件数を変えない。例外は、内部の運び名が `unknown_command` になること（両方で同じに変わる）。
  - `check-script-arg-checks`（設計済み）: `check_script` の判断の関数を、1 つのタグから検出点の列を受け取る形に変え、受け手の表の鍵を「診るもの・診ないもの・内部用の名前・引数を取らないタグ」に分ける検査を足す。本 spec は、その形の上に載せる。内部用の名前の一覧は、同 spec の 6 つと一致させる。
  - `range-choice-tag`・`font-size-keywords`（設計済み）: 同じ判断の関数・テスト・`areka-tools.md` の表を変える。先に入った表の行の数に合わせる。
  - `sakura-time-critical`（`\t`）・`balloon-inline-image`（`\_b`）（設計済み）: 内部の運び名を足す。どちらも `\` で始まるので、要件 6 の決まりがそのまま掛かる。タグとしての段は付録のとおり低。
  - `tasktray-ghost-icon`（設計済み）: 影響の大きさで断る仕組みを本 spec に任せている。`\![set,tasktrayicon]` は低なので、何も足さなくてよい。
  - `master-folder-resolve`（設計済み）: 開く処理の、フォルダの決め方だけを変える。本 spec と同じファイルだが、違う所を直す。
  - `zorder-property`（設計済み）: 名前で書ける値を増やす。足す名前は次の起動まで覚えないので、`\![set,property]` は低のまま（付録）。
  - ここに挙げた spec とは同じファイルを触るので、実装は同じウェーブに置かない。後から着地する spec は、新しく受け手を付けたタグが段の表に在ることを確かめる（要件 2.4）。

### 同意の窓へ引き継ぐこと

`script-consent-window` が要件に入れる。本 spec では作らない。

- 同意を尋ねる候補は、出どころが MCP（将来は SSTP も）の「高」。尋ねるかどうかは、その spec の要件で開発者が決める。
- 開く系では、OS へ渡す 1 か所の処理の手前に差し込む。
- バルーンにはしない（中身を台本が書けるため）。メッセージボックスを使わない裁定との兼ね合いも、その spec で決める。
- 開発者の 2026-12-22 の指示（コンパクトなレイアウト）: 寸法は `reactor-compact-settings` の共通の部品を使う。何をしようとしているかの文とボタンだけにし、スクロールせずに全部読める。押せる所の高さは 24（拡大率 100% の画素）以上。Windows の「テキストのサイズ」を大きくしても文字が切れない。
- **先に要るもの**: 本 spec（段の表）と `reactor-compact-settings`。

## Requirements

### Requirement 1: 影響の段の決まり

**Objective:** As a 後続の spec の実装者, I want 段の決め方が 1 つに定まっていること, so that 新しいタグの段を迷わずに決められる

#### Acceptance Criteria

1. The areka shall 影響の段を次の 3 つに限る。
   - **高**: ベースウェアの外（OS・他のアプリ・ネットワークの相手・ベースウェアが管理しないフォルダ）に影響する。
   - **中**: ベースウェアの中で、演技を超えて残る影響を与える（入れる・消す・更新する・ベースウェアが管理するフォルダへ書く・次の起動まで残る設定や予定を変える）。
   - **低**: アクターの演技の範疇（その場の振る舞い・ゴースト同士のやり取り・切替・読み直し・終了・areka 自身の窓を開くこと・値を読むこと）。
2. The areka shall タグの段を、正典の書くとおりに動いたときの影響の範囲で決め、areka での実装の有無・出どころ・引数の値の善し悪しでは変えない。
3. When 1 つのタグが 2 つ以上の段に当てはまる, the areka shall 高い方の段をとる。
4. If ネットワークを使う目的が、areka の中の素材を入れるか更新することだけである, then the areka shall そのタグを中とする。
5. Where 引数の綴りだけで影響の範囲が分かれるタグである, the areka shall 引数の形ごとに段を決める。
6. The areka shall MCP の道具の段も同じ 3 つの決まりで決める（要件 9）。

### Requirement 2: 段の表とその検査

**Objective:** As a areka の開発者, I want 全タグの段が 1 つの表にあり、ずれたら検査で分かること, so that タグが増えても段の付け忘れが残らない

#### Acceptance Criteria

1. The areka shall 付録の表のとおりに、正典の全タグと、areka 独自の `\![text,reveal,…]`・`\![parallel…]` に段を 1 つずつ割り当てる。
2. The areka shall 台本のタグの段を、`check_script` でも影響の記録でも同じ 1 つの表で判定する。
3. When 段の表に載っていないタグの段を尋ねられる, the areka shall 「段なし」と答え、どの段にも読み替えない。
4. If areka が受け手を持つ `\!` のうち、内部の運び名を除いたどれかが段の表に無い, then the areka のテスト shall 失敗し、足りない名前と第 1 引数を示す。
5. If `doc/` の段の表と、areka が判定に使う段の表に、行の過不足か段の違いがある, then the areka のテスト shall 失敗し、違う行を示す。
6. If 段の表の同じ綴りに 2 つの段が当たる, then the areka のテスト shall 失敗する。
7. The areka shall `\!` の名前と第 1 引数を、再生のときに受け手が選ぶのと同じ読み方で段の表と突き合わせる。
8. If 台本から名前で書けて、値が次の起動まで残る名前が鍵の表に 1 つでも在る, then the areka のテスト shall 失敗し、その名前を示す（`\![set,property]` を低とした前提が崩れたことを知らせる）。

### Requirement 3: 段ごとの扱い

**Objective:** As a ゴーストの作者とエージェントの利用者, I want 段を付けてもタグの動きが変わらないこと, so that 今のゴーストと手順がそのまま使える

#### Acceptance Criteria

1. When 低のタグに達する, the areka shall 出どころによらず、この spec の前と同じに実行し、記録を増やさない。
2. When 中か高のタグに達する, the areka shall 出どころによらず、段を理由に断らず・待たせず・尋ねずに、この spec の前と同じに実行する。
3. While 台本を再生している, the areka shall 段の判定と記録のために、文字の表示・待ち時間・タグの順を変えない。
4. When 正典の `SecurityLevel` による制限で止まるタグに達する, the areka shall 今と同じ警告を残して止め、影響の記録を残さない。

### Requirement 4: 影響の記録

**Objective:** As a デスクトップの利用者と運用者, I want 演技を超えるタグの実行が、誰の台本によるものかと一緒に残ること, so that ゴーストが何をしたかを後から `get_log` で確かめられる

#### Acceptance Criteria

1. When 台本の中のタグか高のタグが受け付けられ、それを行う機能へ渡る（開く系では OS へ渡す）, the areka shall 1 回につき 1 件、次の 4 つを読み取れる影響の記録を残す。
   - 影響の段。
   - 出どころ（要件 4.2）。
   - 実行したゴーストの名前。
   - タグの名前と、何を対象にしたかが分かる引数。
2. The areka shall 影響の記録の出どころで、「ゴースト自身」「MCP の `sakurascript`」「MCP の `raise_event`」「別のゴースト」「台本が起こしたイベントへの応答」を区別できるようにし、実効のセキュリティレベルも載せる。SHIORI が自分から送った台本は「ゴースト自身」、`\![get,property]` の返しへの応答は「台本が起こしたイベントへの応答」に含める。
3. When 利用者が選択肢の `script:` を選び、その台本が中か高のタグを実行する, the areka shall 選択肢を出した元の台本の出どころで記録する。
4. The areka shall 影響の記録を `info` の水準で出し、`get_log` の `error` 以外の種別で読めるようにする。
5. While 開く系のタグに今の「開いた」記録が残る, the areka shall その記録に段と出どころを足し、同じ 1 回の実行に 2 件目の「開いた」記録を残さない。
6. If 中か高のタグの引数が受け付けられず、何も行われない, then the areka shall 今と同じ警告だけを残し、影響の記録を残さない。
7. If 中か高のタグを渡した後で、その処理が失敗する, then the areka shall 今と同じ失敗の記録を残し、影響の記録を取り消さない。
   - 開く系で、OS へ渡す前に行き先を決められずに失敗したときは、「開いた」記録も影響の記録も残さず、今の失敗の記録に段と出どころを足す。
8. Where 中か高のタグがまだ areka に実装されていない, the areka shall そのタグの今の扱いを変えない。
9. The areka shall 今の「開いた」記録の欄（行き先とタグの綴り）を削らず、伏せない。
10. While areka が読み取りだけで走っている, when 中か高のタグの実行を断る, the areka shall 今と同じ断りの記録だけを残し、影響の記録を残さない。

### Requirement 5: `check_script` の答えに段を載せる

**Objective:** As a AI エージェントと台本を書く作者, I want 台本を再生する前に、演技を超えるタグがどれかを知ること, so that 利用者に断ってから送るか、書き直すかを選べる

#### Acceptance Criteria

1. When `check_script` に渡された台本が中か高のタグを含む, the areka shall 診断の行の後に、そのタグ 1 つにつき 1 行で、段・位置・綴りを返す。
2. The areka shall 段の行を、診断の行と機械的に見分けられる形にし、台本の順に並べる。
3. The areka shall 1 行目の `OK:<n> diagnostics` の `<n>` を診断の数のままにし、段の行を数えない。
4. When 台本が低のタグと段なしの綴りだけを含む, the areka shall 段の行を返さず、この spec の前と同じ本文を返す。
5. The areka shall 段の行の位置と綴りを、診断と同じ数え方（文字の数・終わりは含まない）で示す。
6. When 台本の中か高のタグが、areka にまだ実装されていないか、引数の誤りで効かない, the areka shall 診断と段の行の両方を返す。
7. The areka shall `\e`・`\-` の後ろに書かれたタグの段も返す（診断と同じ範囲を見る）。
8. The areka shall 選択肢の `script:` の中の台本と、`\![raise,…]` で呼んだ先の台本の段を返さず、返さないことをツールの文書に書く。
9. The areka shall `sakurascript`・`raise_event` の答えの本文と、strict の記録を、段によって変えない。

### Requirement 6: 内部の運び名を台本から書けなくする

**Objective:** As a areka の利用者とゴーストの作者, I want areka の内部の名前が台本から直に使えないこと, so that 起動の回数などの内部の値が、台本の書き方しだいで書き換わらない

#### Acceptance Criteria

1. When 台本に、内部の運び名を名前とする `\![…]`（例 `\![areka.prop.set,areka.boot.count,0]`・`\![\f,bold,1]`・`\![\j,http://example.com/]`）がある, the areka shall 出どころによらず、その命令を実行しない。
2. When 6.1 の命令を含む台本を再生する, the areka shall その命令だけを飛ばして残りを再生し、名前の分かる警告を 1 件残す。
3. When 6.1 の命令を含む台本を `check_script` に渡すか、strict で再生する, the areka shall その箇所を `unknown_command` として、今の文面で知らせる。
4. The areka shall 正典の綴りで書かれた `\f[…]`・`\C`・`\p[…]`・`\v`・`\j[…]` と、`\![*]`・`\![text,reveal,…]` を、この spec の前と同じに読んで実行する。
5. The areka shall 名前が `\` か `areka.` で始まる `\!` をすべて 6.1 の対象にする（後から内部の運び名を足しても、決まりを書き足さなくてよいようにする）。
6. The areka shall areka 自身が内部で行う起動の回数の記録を、この spec の前と同じに保つ。

### Requirement 7: 文書

**Objective:** As a 運用者とエージェントの利用者, I want 段の決まりと読み方が文書にあること, so that 記録と `check_script` の答えを正しく読める

#### Acceptance Criteria

1. The areka の文書 shall 段の決まり（要件 1）・段の表・段ごとの扱いを `doc/` の 1 つの文書に持つ。
2. The `doc/ssp-mcp/areka-tools.md` shall 段の行の形・例・返さない範囲（要件 5.8）を書き、「影響の大きさの欄は無い」という今の記述を直す。
3. The `check_script` のツールの説明 shall 段の行が返ることを書く。
4. Where 影響の記録が今の `get_log` の振り分けの表に無い所から出る, the `doc/ssp-mcp/log-convention.md` shall 振り分けの行を持ち、実装と一致する。
5. The `doc/COMPAT_ARCHITECTURE.md` の §8 shall 影響の段が正典に無い areka の裁量であること・タグを止めないこと・内部の運び名を台本から受けないことを持つ。
6. The areka shall 実装の説明にある「内部の運び名は台本から `\![…]` では書けない」という記述が、要件 6 の後の動きと一致する状態にする。

### Requirement 8: 確かめ方

**Objective:** As a areka の開発者, I want 画面を見なくても結果を確かめられること, so that 後の変更で崩れたらテストで分かる

#### Acceptance Criteria

1. The areka のテスト shall 段の表の全行の判定を、窓も OS の呼び出しも使わずに確かめる。
2. The areka のテスト shall 実装済みの中・高のタグのそれぞれについて、「ゴースト自身」と「MCP の `sakurascript`」の 2 つの出どころで、タグが実行の処理へ届き、影響の記録がちょうど 1 件残ることを確かめる。
3. The areka のテスト shall 低のタグだけの台本で、影響の記録が 0 件であることを確かめる。
4. The areka のテスト shall そのときに在る内部の運び名のそれぞれについて、`\![…]` で書いたときに実行されないことと、正典の綴りが今と同じに働くことを確かめる。
5. The areka のテスト shall 実際のアプリの起動・ネットワークへの送信・利用者のファイルの変更を 1 件も起こさない。

### Requirement 9: MCP の道具の段

**Objective:** As a デスクトップの利用者と運用者, I want エージェントが台本を使わずに道具で行ったことも同じ決まりで残ること, so that 道具と台本のどちらを使われても、演技を超えた変更を `get_log` で追える

#### Acceptance Criteria

1. The areka shall MCP の道具の全部に、付録「MCP の道具と段の表」のとおりに段を 1 つ決める。
2. When MCP の `set_property` が、値が次の起動まで残る名前へ書けた, the areka shall 段（中）・出どころ（MCP の `set_property`）・宛先のゴースト・名前と値を読み取れる影響の記録を 1 件残す。
3. If MCP の `set_property` が断られた・失敗した・読み取りだけの走りで書かなかった, then the areka shall 今と同じ記録だけを残し、影響の記録を残さない。
4. When MCP の `reload` か、低に当たるほかの道具が実行される, the areka shall この spec の前と同じに実行し、記録を増やさない。
5. When MCP の `sakurascript` か `raise_event` が台本を再生させる, the areka shall 道具そのものには影響の記録を残さず、台本の中のタグごとに要件 3 と 4 を当てる。
6. The areka shall 段を理由に MCP の道具を断らず・待たせず、答えの本文を変えない。ただし `check_script` の段の行（要件 5）を除く。
7. If areka が持つ MCP の道具のどれかが、`doc/` の道具の段の表に無いか、表にだけ在る, then the areka のテスト shall 失敗し、違う名前を示す。
8. The areka のテスト shall 次の起動まで残る名前と残らない名前のそれぞれへの `set_property` で、影響の記録が 1 件と 0 件になることを確かめる。

## 付録: タグと段の表

2026-12-23 の正典の全項目（引数の形の違いは 1 つにまとめた）。**太字**は、いま areka に受け手があるもの。ほかは未実装か、文字として読むだけのもの。`…` は後ろの引数を問わないことを示す。

### 高（ベースウェアの外）

| 族 | タグ |
|---|---|
| 外のアプリやファイルを開く | **`\j[…]`**・**`\![open,file]`**・**`\![open,browser]`**・**`\![open,mailer]`**・**`\![open,editor]`**・**`\![open,explorer]`**・`\![open,help]`（ブラウザで開く） |
| HTTP など | `\![execute,…]` の `http-get`・`http-post`・`http-head`・`http-put`・`http-delete`・`http-patch`・`http-options`・`rss-get`・`rss-post`・`ical-get`・`ical-post`・`whois-get`・`rdap-get`・`ping`・`nslookup` |
| WebSocket | `\![execute,websocket]`・`\![send,websocket]`・`\![send,websocket-binary]`・`\![close,websocket]` |
| 外へ取りに行くイベント | `\![execute,headline]`・`\![execute,calendarplugin]`・`\![biff]`・`\7`・`\![executesntp]` |
| 接続と時計 | `\![execute,network,…]`（VPN などの接続と切断）・`\6`（OS の時刻を直す） |
| OS の状態 | `\![execute,emptyrecyclebin]`・`\![set,wallpaper]`・`\![restore,wallpaper]`・`\![create,shortcut]` |
| 外のファイル | `\![execute,filewatch]`・`\![execute,createnar,出力先]`・`\![execute,createupdatedata,出力先]`（出力先を書いた形） |
| 他のアプリの窓 | `\m[umsg,wparam,lparam]` |

### 中（ベースウェアの中で、演技を超える）

| 族 | タグ |
|---|---|
| 入れる・消す | **`\![execute,install]`**（`path`・`url`）・`\![execute,dropdefault,url]`・`\![vanishbymyself]` |
| 更新する | **`\![updatebymyself]`**・**`\![update]`**（`platform` を含む）・**`\![updateother]`** |
| 管理するフォルダへ書く | `\![execute,extractarchive]`・`\![execute,compressarchive]`・`\![execute,dumpsurface]`・`\![execute,dumpballoon]`・`\![execute,createnar]`・`\![execute,createupdatedata]`（出力先を書かない形） |
| 共有の予定表 | `\![execute,schedule-add]`・`\![execute,schedule-delete]` |
| 本体の設定と状態 | `\![set,shioridebugmode]`・`\![timemachine,…]` |

### 低（演技の範疇・制約なし）

| 族 | タグ |
|---|---|
| 話し手と絵 | **`\0`**・**`\1`**・**`\h`**・**`\u`**・**`\p`**・**`\s`**・`\i`・`\![anim,…]`・**`\![bind]`**・**`\![bind-noevent]`**・`\![effect]`・`\![effect2]`・`\![filter]`・`\![lock,repaint]`・`\![unlock,repaint]` |
| 窓の位置と見え方 | `\4`・`\5`・**`\![move]`**・**`\![moveasync]`**・`\![set,position]`・`\![reset,position]`・**`\![set,alignmentondesktop]`**・**`\![set,alignmenttodesktop]`**・**`\![set,scaling]`**・**`\![set,alpha]`**・**`\![set,zorder]`**・**`\![reset,zorder]`**・**`\![set,sticky-window]`**・**`\![reset,sticky-window]`**・**`\![execute,resetwindowpos]`**・**`\![set,windowstate]`**・**`\v`** |
| バルーン | **`\b`**・`\_b`・**`\![set,balloonoffset]`**・**`\![set,balloonalign]`**・`\![set,balloonmarker]`・`\![set,balloonnum]`・**`\![set,balloontimeout]`**・`\![set,balloonwait]`・`\![set,autoscroll]`・`\![set,serikotalk]`・**`\![execute,resetballoonpos]`**・**`\![lock,balloonmove]`**・**`\![unlock,balloonmove]`**・`\![lock,balloonrepaint]`・`\![unlock,balloonrepaint]`・`\__v`・`\_!`・`\_?` |
| 文字 | 地の文・**`\n`**・`\_n`・**`\c`**・**`\C`**・**`\_l`**・**`\f`**（全部のキー）・**`\_u`**・**`\_m`**・`\&`・**`\![*]`**・**`\![text,reveal]`**（areka 独自） |
| 時間と進み方 | **`\w`**・**`\_w`**・`\__w`・`\x`・`\t`・`\_q`・`\_s`・`\![quicksection]`・`\![wait,syncobject]`・`\![set,syncobject]`・`\![reset,syncobject]`・**`\![parallel]`**（areka 独自。引数の形を問わない）・**`\e`**・`\a`・`\z` |
| 選択肢 | **`\q`**・`\__q`・**`\*`**・**`\![set,choicetimeout]`**・**`\_a`** |
| 終了と切替 | **`\-`**・**`\+`**・**`\_+`**・**`\![change,ghost]`**・**`\![change,shell]`**・**`\![change,balloon]`**・`\![change,calendarskin]`・**`\![call,ghost]`** |
| 読み直し | **`\![reload,…]`**（`ghost`・`shiori`・`shell`・`balloon`・`descript`。受け手の無い `makoto`・`aigraph` も同じ）・**`\![reloadsurface]`**・`\![load,shiori]`・`\![load,makoto]`・`\![unload,shiori]`・`\![unload,makoto]` |
| イベント | **`\![raise]`**・**`\![notify]`**・`\![embed]`・`\![embedrestart]`・**`\![raiseother]`**・**`\![notifyother]`**・`\![raiseplugin]`・`\![notifyplugin]`・`\![timerraise]`・`\![timernotify]`・`\![timerraiseother]`・`\![timernotifyother]`・`\![timerraiseplugin]`・`\![timernotifyplugin]`・**`\![set,otherghosttalk]`**・`\![set,othersurfacechange]` |
| 音 | `\8`・`\_v`・`\_V`・`\![sound,…]`（`play`・`load`・`cdplay`・`loop`・`wait`・`pause`・`resume`・`stop`・`option`） |
| 入力欄と選ぶ窓 | `\__t`・`\__c`・`\![open,…]`／`\![close,…]` の `teachbox`・`communicatebox`・`inputbox`・`textareabox`・`dialog`、`\![open,…]` の `passwordinput`・`dateinput`・`sliderinput`・`timeinput`・`ipinput`・`addressbar` |
| areka 自身の窓 | **`\![open,readme]`**・**`\![open,configurationdialog]`**・`\![open,…]` の `terms`・`calendar`・`messenger`・`ghostexplorer`・`shellexplorer`・`balloonexplorer`・`headlinesensorexplorer`・`pluginexplorer`・`calendarskinexplorer`・`calendarpluginexplorer`・`dressupexplorer`・`rateofusegraph`・`rateofusegraphballoon`・`rateofusegraphtotal`・`surfacetest`・`aigraph`・`developer`・`shiorirequest`・`errorlog`・`pictureviewer`・`archiveviewer`・`backlogviewer`、`\![execute,dropdefault,file]` |
| タスクトレイ | `\![set,tasktrayicon]`・`\![set,trayballoon]` |
| モードと入力 | **`\![enter,nouserbreakmode]`**・**`\![leave,nouserbreakmode]`**・`\![enter,…]`／`\![leave,…]` の `onlinemode`・`passivemode`・`inductionmode`・`selectmode`・`collisionmode`、`\![gamepad,…]`（`keyassign`・`keyunassign`・`keyclear`） |
| 値を読む・覚えない値を書く | `%` で始まる変数の全部（`%*`・`%property[…]` を含む）・**`\![get,property]`**・**`\![set,property]`**・`\![execute,schedule-get]`・`\![save,wallpaper]` |
| 始めたことをやめる | `\![cancel,…]`（`http`・`websocket`・`ical`・`whois-get`・`rdap-get`・`filewatch`） |

### 境目のタグ（Q8 の中身）

段の決まりだけでは迷うものと、答え。1 と 2 は brief が要件で決めるとしたもの、3 は brief の候補を変えたもの。

| # | タグ | 段 | 理由 |
|---|---|---|---|
| 1 | `\-`（終了） | 低 | 終わりの挨拶に必ず付く演技の終わりで、もう一度起動すれば戻る。終了の節目は今も `status` に残る |
| 2 | `\![reload,…]`・`\![load,…]`・`\![unload,…]` | 低 | 同じ素材を読み直すだけで、ファイルも設定も変わらない |
| 3 | `extractarchive`・`compressarchive`・`dumpsurface`・`dumpballoon` | 中（brief の候補は高） | 正典が、書く先を「SSP管理下のフォルダ」の中に制限している。areka が実装するときにこの制限を守らないなら、高に直す |
| 4 | `createnar`・`createupdatedata` | 出力先を書けば高・書かなければ中 | 正典の 2.8.98 から出力先に絶対パスを書け、同じ名前のファイルを確認せずに上書きする |
| 5 | `\![execute,install,url]`・更新の 3 つ | 中 | ネットワークを使うが、目的は areka の中の素材を替えること（要件 1.4）。brief の候補どおり |
| 6 | `\![set,property]` | 低 | 台本から書ける名前のうち、値が次の起動まで残るものは 0 個（2026-12-23 に鍵の表で確かめた）。増えたら要件 2.8 のテストが落ちるので、その spec が段を決め直す |
| 7 | `\![execute,filewatch]` | 高 | 読むだけだが、ベースウェアの外のファイルを見続ける。brief の候補どおり |
| 8 | `\![set,tasktrayicon]`・`\![set,trayballoon]` | 低 | 出る場所は OS の通知領域だが、areka 自身のアイコンと通知で、ゴーストが喋る場所の 1 つと見る |
| 9 | `\![raiseplugin]` などプラグインへのイベント | 低 | ゴースト同士のやり取りと同じ。プラグインが行うことは、プラグインを入れた利用者の選択と見る |
| 10 | `\![execute,dropdefault,url]` | 中 | 行うことが `\![execute,install,url]` と同じ |
| 11 | `\![close,websocket]` は高・`\![cancel,…]` は低 | 左のとおり | `close` は相手へ切断の知らせを送る。`cancel` は自分の処理をやめるだけ |
| 12 | `\_b` の URL の形 | 低 | 正典は画像の URL を許すが、`balloon-inline-image` は URL を扱わないと決めている。扱う spec ができたら、その形だけ高にする |
| 13 | `\![set,shioridebugmode]`・`\![timemachine,…]` | 中 | 1 体のゴーストでなく、本体の状態を変える |

### MCP の道具と段の表

| 段 | 道具 | 理由 |
|---|---|---|
| 中 | `set_property`（値が次の起動まで残る名前。2026-12-26 の時点では表示倍率の 2 つ・`areka.window.raiseontalk`・`areka.log.keepdays`・エイリアスの 3 つの 7 つ） | 次の起動まで残る設定を変える |
| 低 | `set_property`（残らない名前） | メモリーの値だけを書く |
| 低 | `reload` | `\![reload,…]` と同じ。同じ素材を読み直すだけ |
| 台本による | `sakurascript`・`raise_event` | 段は台本の中のタグで決まる |
| 低 | `get_active_ghost_list`・`get_status`・`get_property`・`get_expression_table`・`get_log`・`dump_surface`・`dump_balloon`・`check_script`・`wait_user_response` | 読むだけ。`dump_surface`・`dump_balloon` は絵を答えで返し、ファイルを書かない |

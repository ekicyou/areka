# Requirements Document

## Project Description (Input)
エージェント（Claude Code などの MCP の利用者）は、areka の MCP の `sakurascript` でゴーストに選択肢（`\q`）を出させることはできるが、利用者が何を選んだか、ゴーストをクリック・ダブルクリック・ドラッグ・なでたかを知る道が無い。選択の結果は SHIORI の `OnChoiceSelectEx`／`OnChoiceSelect` へ行くだけで、エージェントには戻らない。さくらスクリプトでは届かない穴で、SSP の MCP にも無い。

利用者の応答（選択肢・アンカーの答えと、ゴーストへのマウスの操作）を種別と通し番号付きで短い履歴に積み、areka 独自の MCP ツール 1 本（仮名 `wait_user_response`）で `since_id` から続きを読めるようにする。指定した時間まで新しい応答を待つこともできる。今ある `sakurascript` と組むと、「ゴーストに問わせて、利用者の答えでエージェントが続きを決める」流れが成り立ち、デスクトップマスコットが「エージェントの体」になる。

## Introduction
この仕様は、利用者がゴーストに対して行った応答を、エージェントが MCP のツールで受け取れるようにする。受け取る対象は、選択肢とアンカーの答え、ゴーストへのマウスの操作（クリック・ダブルクリック・ホイール・ドラッグ・移動）である。エージェントが出した選択肢の答えでゴーストを煩わせない道は、正典の `\q[タイトル,script:…]`（選ばれても SHIORI へイベントを送らない形）を使い、履歴にその印を残す。

ツールの待ちは、エージェントの側の待ちである。ゴーストの再生を止めず、クリック待ちを作らず、SHIORI へ送るイベントの中身と順を変えない。

正典の出典:
- https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html （`\q[タイトル,ID]`・`\q[タイトル,ID,r2,r3...]`・`\q[タイトル,script:実行内容]`・`\_a`）
- https://ssp.shillest.net/ukadoc/manual/list_shiori_event.html （`OnChoiceSelect`・`OnChoiceSelectEx`・`OnAnchorSelect`・`OnAnchorSelectEx`・`OnMouseClick`・`OnMouseClickEx`・`OnMouseDoubleClick`・`OnMouseWheel`・`OnMouseMove`・`OnMouseDragStart`・`OnMouseDragEnd`）
- SSP の PLUGIN Event「OnChoiceSelect(Ex)/OnAnchorSelect(Ex)/\q等に指定された任意名イベント」は、スクリプトを送った側へ選択の結果を横流しする先例である（この仕様は押し出しでなく、履歴を読む形で同じ働きを持つ）。

## Boundary Context
- **In scope**:
  - 利用者の応答の履歴（選択肢・アンカーの答え、マウスの操作）を、種別・通し番号・ゴースト名付きで、メモリの中に上限付きで積むこと。
  - 履歴を読むツール 1 本（`since_id` の続き読み・種別とゴーストでの絞り込み・待つ指定）。
  - エージェント由来の選択（`script:` の形の選択肢）を、履歴の上で見分けられる印。
  - ツールの説明（ツールの一覧の説明文・サーバーの案内文・`doc/ssp-mcp/areka-tools.md` の節）。
- **Out of scope**:
  - サーバーからの押し出し（MCP の購読・Claude Code の channels）。
  - 選択肢を出すツール（`sakurascript` で足りる）。
  - 入力欄（`\![open,inputbox,…]`・`OnUserInput`・`OnUserInputCancel`）とコミュニケートボックスの答え（今の areka にはまだ無い。仮定 A1）。
  - 「なでる」の判定（areka は移動を送るだけで、なでたかどうかの判定は SHIORI の仕事のまま。エージェントは移動の記録から読む）。
  - マウスの出入り（`OnMouseEnter`・`OnMouseLeave` など）と止まっている間のホバー（仮定 A6）。
  - 選択肢のタイムアウト（`OnChoiceTimeout`）とバルーンの閉じ・割り込み（`OnBalloonClose`・`OnBalloonBreak`・`OnBalloonTimeout`）（仮定 A7）。
  - 同意の窓（`script-impact-tiers` の持ち場）。
  - ゴーストの台本の書き方・エージェント向けのスキルや文書（下流の持ち場）。
  - MCP の記録の履歴（`get_log`）の中身と上限（`log-history-byte-cap` の持ち場）。この仕様の履歴は別のもので、`get_log` の答えは変わらない。
- **Adjacent expectations**:
  - 選択肢・アンカー・マウスの操作が SHIORI へ送られる仕組み（既に着地済み）は、この仕様の前後で同じイベントを同じ順で送り続ける。この仕様はそれを横で記録するだけである。
  - `\q[タイトル,script:…]` の選択肢が SHIORI へイベントを送らない振る舞いは、既に着地済みの正典の振る舞いをそのまま使う。
  - 入力欄の答えは、入力欄を作る spec（`inputbox-user-input`）が着地したときに、その spec がこの履歴へ種別を足す（仮定 A1）。
  - 範囲の選択肢 `\__q[ID,...]` は今の areka では選択肢にならない（知らないタグとして読み捨てる）。作る spec（`range-choice-tag`）が着地して選択肢として送られるようになったとき、この履歴の「選択肢」に乗るかはその spec が確かめる。
  - MCP のツール 1 回の返事は、ブリッジの待ちの上限（10 秒）の内に返らなければならない。この仕様はその上限を変えない。

## Requirements

### Requirement 1: 選択肢とアンカーの答えの記録
**Objective:** As a エージェント, I want 利用者がゴーストの選択肢・アンカーで何を選んだかを知りたい, so that ゴーストに問わせた答えで次の作業を決められる

#### Acceptance Criteria
1. When 利用者がバルーンに出た選択肢（`\q`）を選んだ, the areka shall 履歴に「選択肢」の種別の記録を 1 件積み、選択肢のテキスト（ラベル）・ID・3 番目以降の引数（拡張情報）・どちらのキャラクターのバルーンか・どのゴーストか、を記録に含める
2. When 利用者がバルーンに出たアンカー（`\_a`）を選んだ, the areka shall 履歴に「アンカー」の種別の記録を 1 件積み、アンカーのテキスト・ID・3 番目以降の引数・どちらのキャラクターのバルーンか・どのゴーストか、を記録に含める
3. When 利用者が ID を `script:` で始める選択肢を選んだ, the areka shall その記録に「ゴーストへ送られない選択（エージェント由来の形）」の印を付ける
4. When 利用者が ID を `script:` で始めない選択肢を選んだ, the areka shall その記録に「ゴーストへ送られる選択」の印を付ける
5. The areka shall エージェントが出した選択肢かゴーストが出した選択肢かにかかわらず、利用者が選んだ選択肢とアンカーをすべて記録する（仮定 A2: 出どころの見分けは `script:` の印だけで行う）
6. If 利用者の選択が、選択肢を待っていない間に届いた押下として捨てられた, then the areka shall その押下を答えとして記録しない（仮定 A3）

### Requirement 2: ゴーストを煩わせないエージェント由来の選択
**Objective:** As a エージェント, I want 自分が出した選択肢の答えでゴーストの SHIORI を煩わせずに答えだけ受け取りたい, so that ゴーストの会話を乱さずに利用者へ問える

#### Acceptance Criteria
1. When 利用者が `\q[タイトル,script:]`（`script:` の後が空）の選択肢を選んだ, the areka shall SHIORI へ選択肢のイベントを送らず、新しいトークも始めず、履歴にだけ記録を積む
2. When 利用者が `\q[タイトル,script:スクリプト]` の選択肢を選んだ, the areka shall SHIORI へ選択肢のイベントを送らずにそのスクリプトを再生し、履歴に記録を積む
3. Where 選択肢が `\q[タイトル,script:,r2,r3...]` のように 3 番目以降の引数を持つ, the areka shall それらの引数を履歴の記録に含め、エージェントが答えを見分ける手がかりに使えるようにする
4. The areka shall `script:` の選択肢の扱い（SHIORI へ送らない・スクリプトを再生する）を、この仕様の前と同じに保つ
5. The areka shall アンカーには `script:` の形を新しく設けない（アンカーの答えは今までどおり SHIORI へ送られ、履歴にも積まれる）

### Requirement 3: ゴーストへのマウスの操作の記録
**Objective:** As a エージェント, I want 利用者がゴーストをクリック・ダブルクリック・ドラッグ・なでた（移動させた）ことを知りたい, so that 端末から離れた利用者の合図をゴーストの体で受け取れる

#### Acceptance Criteria
1. When areka がゴーストに `OnMouseClick` または `OnMouseClickEx` を送った, the areka shall 履歴に「クリック」の種別の記録を 1 件積み、押したボタン・キャラクター・座標・当たり判定の名前（あれば）・ゴースト名を含める
2. When areka がゴーストに `OnMouseDoubleClick` を送った, the areka shall 履歴に「ダブルクリック」の種別の記録を 1 件積み、ボタン・キャラクター・座標・当たり判定の名前・ゴースト名を含める
3. When areka がゴーストに `OnMouseWheel` を送った, the areka shall 履歴に「ホイール」の種別の記録を 1 件積み、回した量・キャラクター・座標・当たり判定の名前・ゴースト名を含める
4. When areka がゴーストに `OnMouseDragStart` または `OnMouseDragEnd` を送った, the areka shall 履歴に「ドラッグ」の種別の記録を 1 件積み、始まりか終わりか・キャラクター・座標・ゴースト名を含める
5. When areka がゴーストに `OnMouseMove` を送った, the areka shall 履歴に「移動」の種別の記録を 1 件積み、キャラクター・座標・当たり判定の名前・ゴースト名を含める（なでたかどうかの判定はしない）
6. If マウスの操作が SHIORI へ送られなかった（他の窓の上で離した・ドラッグだった・間引かれた移動など）, then the areka shall その操作を履歴に記録しない
7. The areka shall 履歴に積むマウスの操作の座標・ボタン・当たり判定の名前を、SHIORI へ送った同じイベントの値と一致させる

### Requirement 4: 履歴を読むツール
**Objective:** As a エージェント, I want 利用者の応答を MCP のツール 1 本で、前に読んだ続きから受け取りたい, so that 取りこぼしも重複も無く応答を処理できる

#### Acceptance Criteria
1. The areka shall 利用者の応答を返す areka 独自の MCP ツールを 1 本（仮名 `wait_user_response`）、ツールの一覧に載せる
2. The areka shall 履歴の記録に、1 から始まり 1 ずつ増え、areka の起動中に使い回さない通し番号を付ける
3. When エージェントが `since_id` を指定してツールを呼んだ, the areka shall その番号より大きい番号の記録だけを、古い順に返す
4. When エージェントが `since_id` を指定せずにツールを呼んだ, the areka shall 履歴に残っているすべての記録を古い順に返す
5. Where エージェントが種別（選択肢・アンカー・クリック・ダブルクリック・ホイール・ドラッグ・移動）を 1 つ以上指定した, the areka shall 指定した種別の記録だけを返す
6. Where エージェントがゴースト名を指定した, the areka shall そのゴーストの記録だけを返す（仮定 A4: 指定しなければすべてのゴーストの記録を返す）
7. Where エージェントが最大件数を指定した, the areka shall 条件に合う記録のうち新しい側から最大件数までを、古い順に並べて返す
8. The areka shall 各記録に、通し番号・記録した時刻・種別・ゴースト名・その種別の中身（Requirement 1・3 の項目）を含めて返す（仮定 A5: 時刻は協定世界時）
9. The areka shall 答えに、返した記録の有無にかかわらず、その時点の履歴の最新の通し番号を含め、エージェントが次の `since_id` に使えるようにする
10. When 条件に合う記録が 1 件も無い, the areka shall エラーにせず、記録が無いことと最新の通し番号を返す
11. The areka shall 1 件の記録を 1 行（中身が複数行にわたるときは続きの行を字下げ）の、人とエージェントの両方が読める文字列で返す

### Requirement 5: 新しい応答を待つ
**Objective:** As a エージェント, I want 新しい応答が届くまで指定した時間だけ待ちたい, so that 短い間隔で呼び直さずに利用者の答えを受け取れる

#### Acceptance Criteria
1. When エージェントが待つ時間を指定してツールを呼び、条件に合う記録が既にある, the areka shall 待たずにすぐ返す
2. When エージェントが待つ時間を指定してツールを呼び、条件に合う記録がまだ無い, the areka shall 条件に合う記録が積まれるか、待つ時間が過ぎるまで返事を保留する
3. When 待っている間に条件に合う記録が積まれた, the areka shall その記録を含めて返す
4. When 待つ時間が過ぎても条件に合う記録が積まれない, the areka shall エラーにせず、記録が無いことと最新の通し番号を返す
5. If エージェントが指定した待つ時間が、ツールの待つ時間の上限より長い, then the areka shall 上限まで待って返す（仮定 A8: 上限は 10 秒の返事の待ちの内に収まる値とし、具体の値は設計で決める）
6. If エージェントが待つ時間を指定しない、または 0 を指定した, then the areka shall 待たずにすぐ返す
7. While エージェントがツールで待っている, the areka shall ゴーストのトークの再生・表情の変化・他のイベントの送りを止めずに続ける
8. The areka shall 待ちのために毎フレームの仕事をしない（待ちが 1 つも無い間は何もせず、待っている間も、新しい記録が積まれたときと待つ時間が過ぎたときのほかに起きない）
9. If 待っている間に areka が終わり始めた, then the areka shall 待ちを打ち切り、他のツールと同じ「終了中」のエラーを返す

### Requirement 6: ゴーストの振る舞いを変えない
**Objective:** As a ゴーストの作者と利用者, I want このツールが入ってもゴーストの振る舞いが変わらないこと, so that 既存のゴーストが今までどおり動く

#### Acceptance Criteria
1. The areka shall 応答の記録の有無やツールの呼び出しの有無にかかわらず、SHIORI へ送るイベントの名前・Reference・順を、この仕様の前と同じに保つ
2. The areka shall このツールのためにクリック待ちを作らない（クリック待ちは台本の明示の `\x` だけのまま）
3. The areka shall このツールのために選択肢の表示時間・タイムアウト・バルーンの閉じ方を変えない
4. The areka shall 履歴へ記録を積むことで、SHIORI へイベントを送る時点を遅らせない（記録はエージェントがツールを呼んだことがあるかどうかにかかわらず積む）

### Requirement 7: 履歴の大きさの上限と取りこぼしの知らせ
**Objective:** As a 常駐する areka の利用者, I want 応答の履歴がメモリを際限なく使わないこと, so that 長く動かしても待機のメモリが伸び続けない

#### Acceptance Criteria
1. The areka shall 履歴を種別ごとに最大 256 件までに保ち、超えたら同じ種別の古い順に捨てる（仮定 A9）
2. The areka shall 履歴のバイト数を種別ごとに 256 KiB 以下に保ち、超える間は同じ種別の古い順に捨てる（積んだばかりの記録は必ず残す）（仮定 A9）
3. The areka shall 記録の文字列の各項目（ラベル・ID・拡張情報の各引数・ゴースト名・当たり判定の名前）を 1 項目 1,024 文字までに切り、切ったときは切った印を付ける（仮定 A9）
4. If エージェントが指定した `since_id` より後の記録のうち、読んだ種別（種別を指定しなければすべての種別）の中で捨てられたものがある, then the areka shall 答えに「取りこぼしがある」ことを含める（指定していない種別の捨てた記録では「取りこぼし」と言わない）
5. The areka shall 履歴をメモリの中だけに持ち、ファイルやログへ書き出さず、areka を終えたら捨てる
6. The areka shall 移動の記録が多く積まれても、選択肢・アンカー・クリックの記録を件数やバイト数の上限で押し出さない（上限はどちらも種別ごと）

### Requirement 8: 呼び出しの誤りと、ゴーストが無いとき
**Objective:** As a エージェント, I want 呼び方の誤りが他のツールと同じ形で知らされること, so that 誤りを直して呼び直せる

#### Acceptance Criteria
1. If エージェントが知らない種別の名前を指定した, then the areka shall 他の areka 独自のツールと同じ形の引数の誤りとして断り、受け付ける種別の名前を示す
2. If エージェントが負の `since_id`・負の最大件数・負の待つ時間を指定した, then the areka shall 他の areka 独自のツールと同じ形の引数の誤りとして断る
3. If エージェントが今動いていないゴーストの名前を指定した, then the areka shall エラーにせず、そのゴーストの記録（終えたゴーストの残っている記録を含む）を返す（仮定 A4）
4. While ゴーストが 1 体も動いていない, the areka shall ツールの呼び出しを受け付け、残っている記録を返す

### Requirement 9: ツールの説明と文書
**Objective:** As a エージェントと areka の開発者, I want ツールの使い方がツールの一覧・案内文・文書から分かること, so that 選択肢を出して答えを待つ流れを迷わず組める

#### Acceptance Criteria
1. The areka shall ツールの一覧の説明に、読める種別・`since_id` の続き読み・待つ時間とその上限・`\q[タイトル,script:]` でゴーストへ送らずに答えだけ受け取れることを書く
2. The areka shall MCP サーバーの案内文に、このツールが SSP に無い areka 独自のツールであることを書く
3. The areka shall `doc/ssp-mcp/areka-tools.md` に、このツールの節（引数・答えの形・待ちの上限・履歴の上限・取りこぼしの知らせ・エージェント由来の選択の出し方の例）を足す
4. The areka shall ツールの名前を、SSP の MCP の 10 本のツールの名前と重ねない

## 仮定（要件ディスカッションで確かめる）
- **A1 入力欄は範囲の外**: 入力欄（`inputbox-user-input`）とコミュニケートボックスは未着手で、WinUI3 の部品待ちで止まっている。この仕様は入力欄の答えを積まず、入力欄を作る spec が着地したときにその spec が「入力欄」の種別を足す。
- **A2 出どころの見分けは `script:` の印だけ**: 選択肢を出したのがエージェント（MCP の `sakurascript`）かゴーストかは、今は SHIORI 側から送られた台本と区別できない（出どころが同じ扱い）。履歴は全部の選択を積み、`script:` の形かどうかの印で見分ける。areka 独自の ID の名前空間（例: `mcp:` で始まる ID）は新しく作らない。
- **A3 捨てられた押下は記録しない**: 選択肢を待っていない間に届いた押下は、ゴーストの側で捨てられ、SHIORI へもイベントが行かない。履歴は「ゴーストが選択として受けたもの」と揃える。どの段で揃えるかは設計で決める。
- **A4 ゴースト名は絞り込みだけ**: ゴースト名は絞り込みにだけ使い、指定が無ければ全ゴースト、動いていないゴースト名でもエラーにしない。（`get_log` は動いていないゴースト名を「Cannot find active ghost」で断る＝この仮定は `get_log` と揃っていない。どちらに揃えるかは要件の議論で決める）
- **A5 時刻は協定世界時**: 並走の約束で `windows` クレートを新しく使えず、依存も足せないため、標準ライブラリで取れる協定世界時の時刻（秒まで）を付ける。
- **A6 出入りとホバーは範囲の外**: `OnMouseEnter`・`OnMouseLeave` などは積まない。止まっている間のホバーは `mouse-hover-event` の持ち場。
- **A7 タイムアウトとバルーンの閉じは範囲の外**: 「利用者が答えなかった」の知らせは、エージェントが待ちの期限で知る。
- **A8 待ちの上限は設計で決める**: 10 秒の返事の待ちの内に収める（余裕を見た値）。
- **A9 上限の値**: 種別ごと 256 件・種別ごと 256 KiB・1 項目 1,024 文字。移動は 1 秒に最大 10 件なので 256 件は約 25 秒分。種別 7 つの合計でも 1.75 MiB で、待機の private の底（約 246 MB）の 1 % に満たない。バイトの上限を種別ごとに持つのは、移動の記録が選択肢の記録を押し出さないため（7.6）。

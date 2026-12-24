# Requirements Document

## Project Description (Input)

- **困っている人**:
  - `OnKeyPress` に返事を用意したゴーストの作者と、そのゴーストを使う利用者。キーを押しても areka は SHIORI へ何も知らせず、返事は 1 度も呼ばれない。
  - pasta のノベル（演劇）の作者。pasta の取り決め（版 1）は、設定の画面への入口と「進める」の操作にキーボードを使うと決めている。
- **今の状況**（2026-12-20・main `7cbe977fa`）:
  - `OnKeyPress` を送る所は無い。網羅台帳の行は `absent`・持ち主なし。
  - ゴーストの窓が受けたキーを使うのは、位置初期化の 2 つの近道（Ctrl＋Shift＋F12／F10）だけである。
  - 決まった名前のイベントを Reference の並びつきで SHIORI へ送り、返った台本を再生する道は、すでに在る。
- **変えたいこと**:
  - ゴーストの窓がアクティブなときにキーを押すと、正典の Reference の並びで `OnKeyPress` が GET で届き、返った台本がふつうの返事と同じに再生される。
  - 文字を打つ所にキーを取られている間は送らない。
  - areka が自分で使うキーと、SHIORI へ送るキーの境が決まっている。Alt+Enter は areka が使わずに送る。
- 詳細は同じフォルダの `brief.md`（末尾の「2026-12-20 棚卸59の再測定」が最新）。

## Introduction

`OnKeyPress` は「本体がアクティブな状態でキーが入力された際に発生。」と正典（ukadoc）が決めるイベントである。areka はこれを送り、キーに何をさせるかは SHIORI の返事に任せる。areka はキーの意味を決めない。

例を 2 つ挙げる。

- 検体「紺野ややめ」で `f1` を押すと、辞書の `OnKeyPress` の `when 'f1'` の台詞が再生される。今は何も起きない。
- pasta の演劇で Alt+Enter を押すと、Reference0＝`return`・Reference1＝`13`・Reference4＝`alt` が届き、窓の形を替えるかは pasta が決める。

### 正典と、ほかの資料から分かっていること

2026-12-23 に ukadoc を引き直した。`brief.md` の起票（2026-11-20）の後に、Reference0 の説明へ「キー名一覧」が足されている。`brief.md` は「キートップに字が無いキーの綴りは ukadoc で読めない」とし、OS の鍵盤の配置から字を引く案を書いているが、綴りは今の正典で読めるので、本書は正典の一覧に従う。

| 項目 | 分かっていること | 出どころ |
| --- | --- | --- |
| Reference0 | 「入力されたキー。(キートップに書かれた文字。キー名一覧の名前で、名前の無いキーは仮想キーコードの数値)」。名前は小文字で届く | [OnKeyPress](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnKeyPress)・[キー名一覧](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#caption_keyname) |
| Reference1 | 「入力されたキー。(Win32仮想キーコード)」 | 同上 |
| Reference2 | 「※SSPのみ　キーの押しっぱなしカウント。」。数え始めの値と増え方は書かれていない | 同上 |
| Reference3 | 「※SSPのみ　キーイベントが来たキャラクターウインドウID。」。バルーンの窓で受けたときは書かれていない | 同上 |
| Reference4 | 「※SSPのみ　修飾キーがカンマ区切りで列挙される。例："ctrl,alt"」。Shift の綴り・3 つの順・何も押していないときの値は書かれていない | 同上 |
| 修飾キーだけの押下 | 「OnKeyPress は左右の区別なしの shift control alt で届く」 | キー名一覧 |
| 繰り返し | 「OnKeyPress は押した瞬間にしか通知せず、離したことが分からず、押しっぱなしのオートリピートが混ざる」 | [キーアサインについて](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#notes_gamepad_keyassign) |
| 日本語入力がオンのとき | 文字キーは仮想キーコード 229 としてしか届かず、「OnKeyPress も同じ」 | 同上 |
| 送り方 | GET で送る。Alt+Enter も自分で切り替えずに送る | [pasta の取り決め](https://ekicyou.github.io/pasta/reference/baseware-contract.html#イベントの表) |

正典が黙る点の仮の値は、次の使われ方をもとに置いた。SSP で測った値は、下の「仮の答え」の表にある。

- **検体の辞書**: 「紺野ややめ」「クローディア」「えみり」が積む「あやりりす」（`aya_lilith.dic`）は、Reference2 が 2 以上なら押しっぱなし、それ以外なら 1 回の押下と分け、Reference4 に `shift` が含まれるかを調べる。
- **ninix-kagari**（SSP とは別のベースウェア・`lib/ninix/surface.rb`）: Reference2 は最初の押下が 1 で、繰り返しのたびに 1 増え、離すと 0 に戻る。Reference4 は `shift`・`ctrl`・`alt` の順に並べる。

### 用語

- **ゴーストの窓**: キャラクターの窓と、そのバルーンの窓。
- **押下**: キーを押したことを OS がゴーストの窓へ知らせた 1 回。押しっぱなしの間に OS が繰り返す知らせ（**繰り返し**）も含む。
- **最初の押下**: 繰り返しでない押下。
- **修飾キー**: Shift・Ctrl・Alt。
- **areka が使うキー**: areka 自身の働きに割り当てたキーの組み合わせ。今は位置初期化の近道の 2 つ。

### 仮の答え（SSP で測って確かめる）

2026-12-24 に SSP 2.9.52.3000 で測った。手順と回数は `measurements.md` にある。測った値が正典と違うときは正典に従い、正典が黙る点で SSP と違える所は、「扱い」の列に決めと理由を書く。

| 番号 | 測ること | 仮の答え | 測った値 | 扱い |
| --- | --- | --- | --- | --- |
| M1 | Reference0 の綴り。Enter・矢印・F1・テンキー・記号・修飾キー・名前の無いキーが、キー名一覧のとおりか。半角/全角・Caps Lock・かなが一覧の番号で届くか、Print Screen の押下が届くかも見る | 一覧のとおり | 名前を持つ 114 個のうち 111 個は一覧のとおり。Ctrl だけ・Alt だけ・アプリケーションキーは届かない。日本語入力がオフでも、半角/全角・英数・かな・無変換は 229 で届く | 111 個は一致。areka は正典に従い、Ctrl だけ・Alt だけ・アプリケーションキーも送る（1.3・2.2・2.3）。229 で届くキーは 229 のまま送る（5.4）。Print Screen は未確認 |
| M2 | Reference2 の数え始めと増え方・別のキーを押したときと離したときの戻り方・押したまま別の窓から移ってきたときの値 | 最初の押下が 1、繰り返しごとに 1 増える。離すか別のキーを押すと 1 から数え直す | 仮の答えのとおり。押したまま別の窓から移ってきたキーの繰り返しも送り、窓ごとに 1 つの数を続けて数える | 数え方は一致。areka は、利用者がゴーストに向けて押していないキーを送らないよう、最初の押下を送っていないキーの繰り返しを送らない（1.6・1.8） |
| M3 | Reference3 の値。本体・相方・バルーンの窓で受けたとき | 受けた窓のスコープの番号（本体 0・相方 1）。バルーンの窓は、そのバルーンのスコープの番号 | 仮の答えのとおり | 一致 |
| M4 | Reference4 の綴り・順・何も押していないときの値・修飾キーそのものを押したとき | `shift`・`ctrl`・`alt` をこの順に並べる。無ければ空。修飾キーそのものを押したときは、そのキーも含む | 仮の答えのとおり（そのキーも含むことは Shift で確かめた。Ctrl と Alt は、それだけでは届かない） | 一致 |
| M5 | 繰り返しを全部送るか・間引くか・返事を待つ間の繰り返しをどうするか・修飾キーだけを押し続けたときも繰り返すか | 送る。前の `OnKeyPress` の返事を待っている間の繰り返しだけ送らない | 間引かずに送る。Shift だけの押しっぱなしも繰り返す。返事を待つ間の繰り返しは 1 通にまとまり、返事の直後に 1 回送る。Reference2 は 1 だけ増える | 間引かないことは一致。areka は返事を待つ間の繰り返しを送らず、数にも入れない（3.4・3.5）。SSP と違い、返事の直後には送らず、次に OS から届いた繰り返しで送る。待つ間にキーを離せば、もう送らない |
| M6 | ベースウェアの近道（Ctrl＋Shift＋F12 など）のキーでも届くか | 届かない | F12 は届かないが、F10 は届く。修飾キーを離した後の繰り返しは、どちらも届く | areka は、近道とゴーストの返事が同時に働かないよう、どちらのキーも繰り返しも送らない（4.1・4.2） |
| M7 | 日本語入力がオンのときの文字キーで届くか | 届く。Reference0・Reference1 とも `229` | 仮の答えのとおり | 一致 |
| M8 | Alt+F4・Alt+Space で届くか。Alt+Enter で警告音が鳴るか（areka の窓でも見る） | Alt+F4 は届かない。Alt+Space は届く | どちらも届く。SSP は Alt+F4 で終わらない。areka は Alt+F4 で終わる。Alt+Enter の警告音は、SSP でも areka でも鳴らない。areka で Alt+Space を押してもメニューは開かない | Alt+Space と警告音は一致。areka では Alt+F4 でゴーストが閉じ、`OnClose` の返事と重なるので、Alt+F4 を送らない（4.4） |
| M9 | タスクバーのボタンを押した直後のキーが、どのゴーストに届くか | areka では届かない（範囲外。測って記録するだけにする） | 測れなかった（クリックした後もゴーストの窓が前面にならなかった） | 未確認 |

## Boundary Context

- **In scope**:
  - ゴーストの窓が受けた押下を `OnKeyPress` として GET で送ること（Reference0〜4）と、返った台本の再生。
  - 送らない場面と、areka が使うキーの境。
  - SSP での測り（M1〜M9）と、仮の答えの直し。
  - 決定論のテスト・網羅台帳の `OnKeyPress` の行・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - 舞台の窓（`shell-multi-compose`）でのキーの入口。舞台ができたときに同じ道へつなぐ。
  - キーの割り当て `\![gamepad,keyassign,…]` と、それで届く `OnGamepad…` のイベント（SSP 2.9.45 で入った）。`OnKeyPress` のほかに、キーボードのキーを知らせるイベントはこれだけである。
  - キーを離したことの知らせ。正典にこのイベントは無い。
  - 日本語入力の途中の字を読み取ること。
  - キーを押している間だけ速く進める働き・キーでの選択肢の操作・SSP の近道（Ctrl＋W など）を areka に足すこと・コントローラー。
  - タスクバーのボタンを押した直後のキー。ボタンの窓はゴーストの窓でないので、ゴーストの窓をクリックするまで届かない見込みである（未確認）。M9 では測れなかったので、SSP の動きも分からない。
  - 右クリックのメニューの差し替え。今のメニューのままにする。
- **Adjacent expectations**:
  - `inputbox-user-input`（文字を打つ所）: 入力欄は、自分が打たれている間のキーをゴーストの窓へ渡さない。本書は入力欄とメニューのキーの扱いを変えない。
  - `fullscreen-consent`: 全画面から窓へ戻るために areka が使うキーは、向こうが決める。決まったキーは「areka が使うキー」に加わり、送る決まりの例外になる。
  - `ukadoc-catalog-refresh`: 台帳が引く ukadoc の写しは、キー名一覧が足される前のものである。写しの更新は向こうが持つ。
  - マウスのイベントの送り方・段の列・時機は変えない。

## Requirements

### Requirement 1: キーの押下を `OnKeyPress` で知らせる

**Objective:** As a ゴーストの作者, I want ゴーストの窓でキーが押されたら `OnKeyPress` が届くこと, so that キーで話しかけたりメニューを開いたりする辞書が areka でも動く

#### Acceptance Criteria

1. When ゴーストの窓がアクティブなときに最初の押下を受けた, the areka shall その窓を持つゴーストの SHIORI へ `OnKeyPress` を GET で 1 回送る
2. When 最初の押下を送ったキーの繰り返しを受けた, the areka shall 繰り返しのたびに `OnKeyPress` を送る。ただし 1.8 と 3.4 の場合を除く
3. When 修飾キーだけが押された, the areka shall その押下も `OnKeyPress` として送る
4. When Alt+Enter が押された, the areka shall 窓の形を変えずに `OnKeyPress` を送る
5. While ゴーストが複数居る, the areka shall 押下を受けた窓を持つゴーストにだけ送る
6. If 繰り返しを受けたキーの最初の押下を `OnKeyPress` として送っていない, then the areka shall その繰り返しを送らない（例: メニューを閉じた Esc・areka の近道の F12・起動中から押していたキー・別の窓から押したまま移ってきたキー・日本語入力がオフのときの英数）。英数は、最初の知らせから繰り返しの印が付いた 229 で届くためである。直前に 229 で届くキーを送っていれば、その繰り返しとして送る
7. The areka shall ゴーストの窓に届いた押下だけを使い、ほかのアプリや areka のほかの窓に届いたキーを読み取らない
8. If 押しっぱなしの途中で、キーの入力先が別の窓へ移る・メニューが開く・送った繰り返しが終了や切り替えの待ちで断られる、のどれかが起きた, then the areka shall 最初の押下を送っていても、そのキーが次に押し直されるまで繰り返しを送らない

### Requirement 2: Reference の並び

**Objective:** As a ゴーストの作者, I want 正典と同じ Reference が届くこと, so that SSP 向けに書いた辞書を直さずに使える

#### Acceptance Criteria

1. The areka shall Reference0 に、正典のキー名一覧にある名前を小文字のまま入れる（例: A は `a`、Enter は `return`、F1 は `f1`、テンキーの 0 は `0`）
2. If 押されたキーの名前がキー名一覧に無い, then the areka shall Reference0 に仮想キーコードを 10 進の数で入れる（例: 変換は `28`）
3. The areka shall Shift・Ctrl・Alt のキーを左右で区別せず、Reference0 に `shift`・`control`・`alt`、Reference1 に `16`・`17`・`18` を入れる
4. The areka shall Reference1 に仮想キーコードを 10 進の数で入れる
5. The areka shall Reference2 に押しっぱなしの回数を入れ、最初の押下を 1 とし、同じキーの繰り返しを送るたびに 1 増やす
6. When キーが離された後か別のキーで、次の最初の押下を受けた, the areka shall Reference2 を 1 から数え直す
7. The areka shall Reference3 に、押下を受けた窓のスコープの番号を入れる。バルーンの窓なら、そのバルーンのスコープの番号とする
8. The areka shall Reference4 に、押下の時点で押されている修飾キーを `shift`・`ctrl`・`alt` の順にカンマ区切りで入れる（例: Ctrl と Alt なら `ctrl,alt`）
9. While 修飾キーが 1 つも押されていない, the areka shall Reference4 を空の文字列にする

### Requirement 3: 返事の扱い

**Objective:** As a ゴーストの作者, I want キーへの返事がほかのイベントの返事と同じに再生されること, so that キーのためだけの書き方を覚えなくて済む

#### Acceptance Criteria

1. When SHIORI が `OnKeyPress` に台本を返した, the areka shall マウスのイベントの返事と同じ決まりで再生する（台詞の最中なら今の台詞を置き換える。`\![parallel]` で始まる台本は、置き換えずに今の台詞と並べて再生する）
2. If SHIORI が台本を返さなかった, then the areka shall 今の台詞・表情・窓の位置を変えない
3. While 台詞の再生中・クリック待ち・選択肢の表示中である, the areka shall 押下を受けたら `OnKeyPress` を送る
4. While 前に送った `OnKeyPress` の返事を待っている, the areka shall 繰り返しを送らず、後から送り直しもしない
5. When 3.4 で送らなかった繰り返しの後に、繰り返しをまた送る, the areka shall 送らなかった分を数えず、前に送った値に 1 を足した値を Reference2 に入れる
6. While 前に送った `OnKeyPress` の返事を待っている, when 最初の押下を受けた, the areka shall その押下を捨てずに、受けた順に送る

### Requirement 4: 送らないキーと、areka が使うキー

**Objective:** As a 利用者, I want areka の近道と OS の操作がこれまでどおり効くこと, so that ゴーストの作りによらず同じ操作ができる

#### Acceptance Criteria

1. When areka が使うキー（今は Ctrl＋Shift＋F12 と Ctrl＋Shift＋F10）の最初の押下を受けた, the areka shall 今と同じ働きをし、`OnKeyPress` を送らない
2. When areka が使うキーの繰り返しを受けた, the areka shall 近道を働かせず、`OnKeyPress` も送らない。F12 か F10 を押したまま修飾キーを先に離した後の繰り返しも同じとする
3. The areka shall areka が使うキーを 4.1 と 4.7 のキーに限り、それ以外の押下をキーの種類で選り分けない。ただし 4.4 の OS の操作を除く
4. When Alt+F4 が押された（Shift を一緒に押したときも含む。Ctrl を一緒に押したときは閉じないので含まない）, the areka shall `OnKeyPress` を送らず、今と同じく OS の操作に任せる
5. When ドラッグ中に Esc が押された, the areka shall 今と同じくドラッグを取り消し、`OnKeyPress` も送る
6. The areka shall `OnKeyPress` を送るキーについても、OS の既定の動きを今と変えない
7. Where 全画面から窓へ戻るキーを areka が持つ, the areka shall そのキーを areka が使うキーとして扱い、`OnKeyPress` を送らない

### Requirement 5: 送らない場面と記録

**Objective:** As a 利用者, I want 文字を打っている間やメニューを操作している間のキーがゴーストに届かないこと, so that 操作の途中でゴーストが勝手に反応しない

#### Acceptance Criteria

1. While 入力欄などの文字を打つ所がキーの入力先である, the areka shall `OnKeyPress` を送らない
2. While 右クリックのメニューが開いている, the areka shall `OnKeyPress` を送らない
3. While ゴーストの起動・終了・切り替えの途中（起動は、起動の挨拶が始まるまでとする。終了と切り替えは、その前に今の台詞の終わりを待っている間を含む）である, the areka shall `OnKeyPress` を送らず、後から送り直しもしない
4. When 仮想キーコード 229 の押下を受けた（日本語入力がオンのときの文字キーと、オフのときの半角/全角・かななど）, the areka shall Reference0 と Reference1 を `229` として送り、打たれた字を読み取らない
5. If 5.3 の途中・窓の入口で内部が処理中・送り口が無いなどの理由で押下を送れなかった, then the areka shall 送れなかったことと理由を記録に残し、メッセージボックスを出さない。窓の入口で内部が処理中のために落ちた繰り返しだけは、記録があふれるので残さない
6. If `OnKeyPress` を 1 回送れなかった, then the areka shall 次の最初の押下から、ふだんどおり送る
7. The areka shall 送れた押下のキーを、詳しい記録（debug）にだけ残し、ふだんの記録には残さない

### Requirement 6: SSP での測りと仮の答えの直し

**Objective:** As a areka の開発者, I want 仮の答えを SSP で確かめてから実装を決めること, so that 推測のままの値を正典の振る舞いとして公開しない

#### Acceptance Criteria

1. When 実装を始める, the 実装の担当者 shall 送る値と送る場面を作る前に M1〜M9 を SSP で測り、SSP の版・手順・結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す
3. If 測った値が正典の記述と違う, then the 実装の担当者 shall 値を決める前に開発者へ報告する
4. If 測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない

### Requirement 7: テストと台帳

**Objective:** As a areka の開発者, I want 送り方がテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria

1. The areka のテスト shall 実際のキーボードを使わずに、要件 1〜5 の送る場面・送らない場面・Reference0〜4 の値を確かめる
2. The areka のテスト shall キー名一覧の名前の全部と、名前の無いキーの例（変換・無変換・Windows キー）を確かめる。左右を区別する 6 つの名前は、Reference0 に入らないことを確かめる
3. The areka のテスト shall マウスのイベントと位置初期化の近道の働きが、変更の前と同じであることを確かめる
4. When 実装が終わった, the 網羅台帳 shall `OnKeyPress` の行に実装済みの状態と根拠を持つ
5. When 実装が終わった, the `doc/COMPAT_ARCHITECTURE.md` §8 shall 正典が黙る点（M2〜M8）の決めと根拠を持ち、SSP と違う所があれば違いも持つ

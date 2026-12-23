# Requirements Document

## Project Description (Input)

- **困っている人**: 着せ替えに反応する台詞や、着せ替えの記録を辞書に書いたゴーストの作者。`OnDressupChanged`・`OnNotifyDressupInfo` に返事を用意しても、areka では一度も呼ばれず、記録も出ない。
- **今の状況**: areka はこの 2 つをどこからも送らない。正典では `\![bind,…]` が 2 つを知らせ、`\![bind-noevent,…]` は知らせないが、areka では違いが外から見えない。
- **変えたいこと**: `\![bind,…]` で着せ替えが変わった後に、2 つを正典の順と Reference で送る。起動のときは `OnNotifyDressupInfo` を [NOTIFY] で 1 度送る。`\![bind-noevent,…]` と、ゴーストの読み直しで着せ替えを戻すときは送らない。着せ替えのメニューができたら使える受け口も用意する。
- 詳細は同じフォルダの `brief.md`（末尾の「2026-12-08 棚卸52の再測定」と、その後の申し送りが本文に勝つ）。

## Introduction

この spec は、着せ替えが変わったことと、今の着せ替えの一覧を、ゴーストの SHIORI へ知らせる。`OnNotifyDressupInfo` は、SHIORI が今の着せ替えを知る唯一の正典の道である（着せ替えの状態を読むプロパティは無い）。

例: 排他のカテゴリ「ボール」で「妹」を着ているときに、台本 `\![bind,ボール,男の子,1]似合う？\e` を流すと、台本が終わった後に次の順で届く。

1. `OnDressupChanged`［NOTIFY］ `0`・`妹`・`0`・`ボール`・`script`
2. `OnDressupChanged`［GET］ `0`・`男の子`・`1`・`ボール`・`script`
3. `OnNotifyDressupInfo`［GET］ 全部の着せ替えの一覧

### 正典の文（2026-12-23 に引き直した）

| 項目 | 文 |
|---|---|
| [`OnDressupChanged`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnDressupChanged) | 「着せ替えが切替えられた際に発生する。複数回通知される場合があり、その場合は一番最後のOnDressupChangedが[GET]、それ以外が[NOTIFY]となる。」「着せ替えフラグ変更差分が大量になった場合(今のところ100要素)この通知はスキップされる。大量変更の受け取りはOnNotifyDressupInfoを利用すること。」 |
| 同じ項目の Reference | 0「着せ替え対象のキャラクターID。」・1「パーツの名称。」・2「有効になった時に1、無効になった時に0。」・3「パーツのカテゴリ名。」・4「スクリプトから実行された時はscript、メニューから実行された時はuser [2.5.90～]」 |
| [`OnNotifyDressupInfo`](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnNotifyDressupInfo) | 「起動時のみ[NOTIFY]で、メニューから切替などユーザーによる操作なら[GET]で送られる。このイベントの前に発生するOnDressupChangedも参照すること。」 |
| 同じ項目の Reference* | 「バイト値1区切りにされた以下の情報：[キャラクターID、カテゴリー名、パーツ名、オプション、有効1/無効0、サムネイルパス]」「オプションはカンマ区切りでいくつも追加されている場合もある。」「着せ替え定義の数だけ繰り返される。」「ゴースト側で前回の通知からの有効/無効の差分を処理すると、何が変わったかを把握できる。」 |
| [`\![bind,…]`](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-bind) | 「スクリプト実行後、SHIORIイベントOnDressupChangedが通知され、その後にSHIORIイベントOnNotifyDressupInfoが通知される。」 |
| `\![bind-noevent,…]` | 「\![bind]と同様に着せ替えパーツを操作するが、イベントを発生させない。」 |

### SSP の記録で分かっていること

この 2 つのイベントの Reference・回数・時機を写した記録は、リポジトリに無い。

| 記録 | 分かること |
|---|---|
| `completed/areka-P0-mcp-reload/research.md` 10.2（SSP 2.9.18・ぱすた・`ssp_shiori_log.txt`） | `\![reload,shell]` の後に `OnNotifySelfInfo` → `OnNotifyShellInfo` → `OnNotifyDressupInfo` を [NOTIFY] で送る。表は「着せ替えの `OnDressupChanged` など」を除いたと書いてあり、ふだんの動きの中で `OnDressupChanged` を送ることは分かる。中身は写していない |
| `completed/areka-P0-pasta-in-windows-verification/ssp-measurement.md` 段 6（SSP 2.9.23） | メニューで着せ替えを選んだ前後の `pasta.log` の抜き書きに、`OnDressupChanged` の要求は無かった。次の行のとおり `pasta.log` が要求を全部残していたかが分からないので、届かないとは言い切れない |
| `completed/script-small-tags/research.md` 2.11 | `pasta.log` は起動の後の要求を残さず、`OnDressupChanged` は読めなかった。排他のカテゴリで別のパーツを着ると前のパーツが脱げること、カテゴリ単位の `1` は定義の最後のパーツだけが残ることは、姿で測れている |
| `completed/ghost-call/research.md` 9.1 の後の「起動の順」（呼ばれたゴースト） | 起動の台詞を求めるイベントまでの並びに `OnNotifyDressupInfo` は無い。書き落としか、送っていないかは分からない |

ぱすたは、台本のたびに口や目などの全部のパーツへ `\![bind,…,0]` を送り、着せるパーツだけに `1` を送る。姿が変わらない命令の扱い（要件 2.2・2.3）が、届く回数を大きく左右する。

### 今の areka（main `e5017874f`）

- 着せ替えの命令は、パーツ 1 つずつ当ててから姿を 1 回だけ出す。適用形・トグル形・カテゴリ単位の形が動く。`bind` と `bind-noevent` の違いは記録の名前の欄だけにある。
- 記録に残るのは命令に書かれたパーツだけで、排他で脱げたパーツは残らない。
- ゴーストの読み直しは、着せ替えを `\![bind,…]` と同じ合図で戻す（`crates/areka-runtime/src/shell_carry.rs` 416 行目）。このままイベントを送るようにすると、読み直しのたびに届いてしまう。
- シェルを切り替えると、着せ替えは新しいシェルの既定に戻る（`doc/COMPAT_ARCHITECTURE.md` §8）。
- サムネイルの名前とカテゴリのオプション（`mustselect`・`multiple`）は、シェルの `descript.txt` から読めている。`bindgroup*.addid`（連れ立って着せる着せ替え）は読んでいない。
- 着せ替えの保存と、着せ替えのメニューは無い。

### 用語

- **着せ替えの項目**: シェルが名前を付けて定義した着せ替えの 1 つ（スコープ・カテゴリ名・パーツ名の組）。
- **着せ替えの一覧**: 今のシェルの着せ替えの項目を全部並べたもの。
- **変わった項目**: 知らせる必要のある項目。数え方は要件 2 で決める。
- **知らせの組**: 変わった項目ごとの `OnDressupChanged` と、その後の `OnNotifyDressupInfo` 1 回のまとまり。
- **台本が流れている**: トークの再生中。クリック待ち・選択肢の表示中を含む。

### 仮の答え（SSP で測って確かめる）

次の値は、この文書を書いた環境（Linux）では測れず、**どれも確かめていない**。各要件では【仮 M1】のように印を付ける。

| 番号 | 測ること | 仮の答え | 根拠 |
|---|---|---|---|
| M1 | 姿が変わらない `\![bind,…]`（着ているパーツに `1`、`mustselect` のパーツに `0`）で、2 つのイベントが届くか | どちらも届かない | 正典の「切替えられた際に」 |
| M2 | 排他で脱げたパーツも届くか。届く順 | 届く。脱いだ項目、着た項目の順 | 正典の「変更差分」。順は areka の案 |
| M3 | 1 本の台本に `\![bind,…]` が複数あるとき、まとめて届くか。途中で脱いでまた着た項目を数えるか。`\![bind-noevent,…]` が混ざるとどうなるか | 台本の後にまとめて届く。前後で姿が同じ項目は届かない。`bind-noevent` の分は届かない | 正典の「スクリプト実行後」と「差分」 |
| M4 | 届く時機。台本が別の台本に置き換えられたとき・利用者に中断されたとき・選択肢を出して待つとき | どの台本も流れていなくなった時点 | 正典の「スクリプト実行後」。途中で終わった場合は areka の案 |
| M5 | 台本の `\![bind,…]` の後の `OnNotifyDressupInfo` は [GET] か [NOTIFY] か。2 つのイベントが両方とも台本を返したとき、どちらが流れるか | [GET]。後から返った台本が前の台本を置き換える | 正典の「起動時のみ[NOTIFY]」。置き換えは areka のふだんの決まり |
| M6 | 変わった項目がちょうど 100 個のときに `OnDressupChanged` が届くか | 届かない（100 個以上で送らない） | 正典の「大量になった場合(今のところ100要素)」の読み |
| M7 | 一覧の綴り。キャラクター ID・並び・オプションの語と無いときの値・サムネイルの道の形・名前の無い定義・着せ替えの無いシェル | 要件 4 のとおり | 正典。書かれていない所は areka の案 |
| M8 | 起動・ゴーストの切り替え・シェルの切り替え・3 種類の読み直しで `OnNotifyDressupInfo` が届く位置と、[GET] か [NOTIFY] か | 要件 5 のとおり | `\![reload,shell]` の [NOTIFY] は測定済み。ほかは areka の案 |
| M9 | メニューから選んだときに 2 つが届くか。台本が流れている間でもすぐ届くか（`popup-menu-shell-look` が測る） | 届く。すぐ届く | 正典の Reference4 の `user` |
| M10 | `OnDressupChanged` の返事に、着せ替えを毎回反対にする `\![bind,…]` を書くと、届き続けるか | 届き続ける | areka の案（特別に止めない） |

### 決めたこと（2026-12-23・要件の話し合いで開発者が一括で承認した）

brief と正典だけでは決まらない所を、次のとおりに決めた。

| 番号 | 問い | 決め | 要件 |
|---|---|---|---|
| Q1 | 1 本の台本の途中で脱いでまた着た項目を数えるか、前後だけを比べるか | 前後だけを比べる。ぱすたのように毎回全部を脱がせて着せ直すゴーストで、変わっていない知らせが何十回も届くのを防げる | 2.3 |
| Q2 | 姿が変わらなかった `\![bind,…]` の後に `OnNotifyDressupInfo` だけを送るか | 送らない | 2.2・5.2 |
| Q3 | 台本が別の台本に置き換えられたとき、すぐ送るか、次の台本も終わるまで待つか | 待つ。すぐ送ると、返事の台本が、始まったばかりの台本を消す。待つ時間に上限は設けない。シェルの切り替えを待つ間も送らず、実際に替わったら捨て、中止になったら送る | 3.2・3.6・3.7 |
| Q4 | 2 つのイベントが両方とも台本を返したとき、どちらを流すか | ふだんの決まりのまま、後の `OnNotifyDressupInfo` の台本が置き換える | 8.2 |
| Q5 | 起動の `OnNotifyDressupInfo` を、起動の台詞の前に送るか後に送るか | 前。`OnBoot` の台本から、着ている物に合わせた台詞を書ける | 5.3 |
| Q6 | シェルの切り替えとシェルの読み直しの後にも `OnNotifyDressupInfo` を送るか。brief は起動のときしか書いていない | [NOTIFY] で送る。着せ替えの定義が入れ替わるので、送らないと SHIORI が古い一覧を持ち続ける。シェルの読み直しは SSP の記録と合う | 5.5 |
| Q7 | 返事の `\![bind,…]` が次の知らせを呼ぶ繰り返しを、areka が止めるか | 止めない。同じ姿に戻す返事なら、要件 2.2 により 1 回で止まる。繰り返しのための専用の記録は足さない | 8.5 |
| Q8 | 外から来た台本（SSTP・MCP）の `\![bind,…]` でも送るか。Reference4 と `SecurityLevel` の値 | 送る。Reference4 は `script`、`SecurityLevel` は `local`。届く中身はシェルに書かれた名前だけで、外から好きな文字を入れられない | 1.4 |
| Q9 | 変わった項目の並べ方 | 脱いだ項目を先、着た項目を後にし、それぞれを一覧の順に並べる。着た項目があれば、必ずそれが [GET] になる | 2.4 |
| Q10 | メニューからの着せ替えを、台本の終わりを待たずに送る決まりをここで作るか | 作らない。使う所がまだ無い。`popup-menu-shell-look` が、M9 の測りと合わせて決める | 7 |
| Q11 | 骨組みに効く M3・M4 を測る前に設計へ進むか | 進む。まとめて待つ部分を 1 か所に集め、外れたら直す所を設計に書き、測ることを最初のタスクに置く | 9.1 |

## Boundary Context

- **In scope**:
  - 2 つのイベントの組み立てと送出、変わった項目の数え方、まとめ方と時機。
  - 起動・ゴーストの切り替え・シェルの切り替え・読み直しでの `OnNotifyDressupInfo`。
  - メニューからの着せ替えの受け口（Reference4 が `user`）。
  - SSP での測り（M9 を除く M1〜M10）と、仮の答えの直し。
  - 決定論のテスト・網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の 2 行・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- **Out of scope**:
  - 着せ替えのメニューそのもの（`popup-menu-shell-look`）。
  - `\![bind,…]` の読み方・名前の解決・`mustselect` などの当て方と、その記録の量。
  - `bindgroup*.addid` の対応（受け持つ spec がまだ無いので、次の棚卸〔`/kiro-next`〕へ渡す）と、着せ替えの保存。
  - `OnNotifySelfInfo`・`OnNotifyShellInfo` など、areka がまだ送っていないほかの情報の通知。
  - 着せ替えの状態を読むプロパティ。
- **Adjacent expectations**:
  - `composite-shell`: 合成シェルで一覧に載せる範囲と、同じ名前のまとめ方は、向こうの要件 9 が決める。本書はそれに従う。向こうの設計が先に `main` へ入っているので、一覧の並びも向こうの決め（シェルに書かれた順）に合わせる。向こうの一覧の型にはサムネイルが無く、`mustselect` と `multiple` を両方書いたカテゴリも表せないので、後から実装する側が欄を足す。
  - `popup-menu-shell-look`: メニューで着せ替えを選んだときに、要件 7 の受け口を使う。台本が流れている間でもすぐ送るか、台本の変化と重なったときにどうするかは、M9 を SSP で測って向こうが決める。このウェーブでは向こうの brief を書き換えられないので、次の棚卸（`/kiro-next`）で書き足す。
  - `actor-enter`: 登場と退場による着せ替えの入れ替えでは、2 つのイベントを送らない（向こうの決まり 8）。
  - `shiori-capability-notify`: 起動の `capability` の位置は変えない。
  - `addid` に対応する spec（受け持ちは次の棚卸〔`/kiro-next`〕で決める）: 連れ立って着せたり脱がせたりした項目も、要件 2 の「変わった項目」に数える。
- **Constraints**:
  - このウェーブは文書だけを変える。網羅台帳の `owner` の登記は実装を始めるときに、2 行の中身の直しは実装の中で行う。
  - `crates/areka-kanade/src/schedule/events.rs` は 1,000 行ちょうどで上限に達している。新しいイベントは新しいファイルに置く。

## Requirements

### Requirement 1: 着せ替えが変わったことを知らせる
**Objective:** As a ゴーストの作者, I want 着せ替えが変わったら `OnDressupChanged` が届くこと, so that 着替えに合わせた台詞を返せる

#### Acceptance Criteria
1. When 台本の `\![bind,…]` で着せ替えが変わり、要件 3 の送る時が来た, the areka shall 変わった項目 1 つにつき `OnDressupChanged` を 1 回送る。
2. The areka shall 1 つの知らせの組で、最後の `OnDressupChanged` を [GET]、それより前を [NOTIFY] で送る。変わった項目が 1 つなら [GET] で送る。
3. The areka shall Reference0 にスコープの番号、Reference1 にパーツ名、Reference2 に着たら `1`・脱いだら `0`、Reference3 にカテゴリ名を入れる。
4. When 着せ替えが台本から変えられた, the areka shall Reference4 に `script` を入れる。SHIORI の返事の台本と、外から来た台本（SSTP・MCP）を区別せず、どちらも `SecurityLevel` を `local` で送る。
5. If 1 つの知らせの組の変わった項目が 100 個以上である, the areka shall `OnDressupChanged` を 1 回も送らず、`OnNotifyDressupInfo` だけを送る。【仮 M6】
6. The areka shall `\![bind,…]` の適用形・トグル形・カテゴリ単位の形のどれでも、同じ決まりで送る。

### Requirement 2: 変わった項目の数え方
**Objective:** As a ゴーストの作者, I want 姿が本当に変わった着せ替えだけが届くこと, so that 毎回着せ直す辞書でも、変わっていない知らせに反応しないで済む

#### Acceptance Criteria
1. When 排他のカテゴリで別のパーツを着て、前のパーツが脱げた, the areka shall 着た項目と脱げた項目の両方を、変わった項目に数える。【仮 M2】
2. If `\![bind,…]` を当てても着せ替えの状態が変わらない（着ているパーツを着る・着ていないパーツを脱ぐ・`mustselect` で脱げない・名前が見つからない・書き方が壊れている）, the areka shall それを変わった項目に数えない。【仮 M1】
3. When 知らせの組を作る, the areka shall 前に送った時点（まだ送っていなければ、最初に変わる前）の状態と今の状態を項目ごとに比べ、違う項目だけを変わった項目とする。途中で脱いでまた着た項目は数えない。【仮 M3】
4. The areka shall 脱いだ項目を先、着た項目を後に並べ、それぞれの中では着せ替えの一覧の順（要件 4.3）に並べる。【仮 M2】
5. While スコープのサーフェスが隠れているか、まだ一度も出ていない, when そのスコープの着せ替えの状態が変わった, the areka shall 出ているときと同じに数える。
6. When `\![bind,…]` と `\![bind-noevent,…]` が同じ項目を変えた, the areka shall `\![bind-noevent,…]` を当てた後の状態を、その項目のもう知らせた状態として扱う。【仮 M3】
7. The areka shall 変わった項目を、送る時点の着せ替えの一覧（要件 4）に載る項目に限る。

### Requirement 3: まとめ方と送る時機
**Objective:** As a ゴーストの作者, I want 台本が終わってからまとめて届くこと, so that 流れている台詞が、着せ替えへの返事で途切れない

#### Acceptance Criteria
1. While 台本が流れている, when `\![bind,…]` で着せ替えが変わった, the areka shall 知らせの組を送らずに待つ。【仮 M4】
2. When どの台本も流れていなくなった, the areka shall 待っていた変わった項目を、1 つの知らせの組にまとめて送る。最後まで流れた・別の台本に置き換えられた・利用者に中断された、のどの終わり方でも同じとし、続けて流れる台本があればその終わりまで待つ。【仮 M3・M4】
3. When 台本の最後に書かれた `\![bind,…]` で着せ替えが変わった, the areka shall その変化も、その台本の後の知らせの組に含める。
4. The areka shall 1 つの知らせの組で、`OnDressupChanged` を全部送り、最後の [GET] の返事を受けてから `OnNotifyDressupInfo` を送る。
5. The areka shall 複数のスコープの変化を、1 つの知らせの組にまとめる。
6. If 送る前に、ゴーストの終了・切り替え・読み直しが始まったか、シェルが実際に替わった（読み直しを含む）, the areka shall 待っていた変わった項目を送らずに捨て、捨てたことと数を記録に残す。
7. While シェルの切り替えか読み直しが台詞の切れ目を待っている, the areka shall 知らせの組を送らずに待つ。切り替えか読み直しが、シェルを替えずに中止か失敗で終わったら、待っていた変わった項目を要件 3.2 のとおりに送る。

### Requirement 4: 着せ替えの一覧の中身
**Objective:** As a SHIORI の作者, I want 今のシェルの着せ替えの全部を知ること, so that 今の姿と、選べるパーツに合わせて返事を変えられる

#### Acceptance Criteria
1. The areka shall `OnNotifyDressupInfo` の Reference0 から順に、着せ替えの項目 1 つを 1 つの Reference に入れ、番号を空けずに全部の項目を載せる。
2. The areka shall 1 つの Reference に、スコープの番号・カテゴリ名・パーツ名・オプション・着ているか（`1` か `0`）・サムネイルの道を、この順にバイト値 1 で区切って入れる。値の無い欄も空のまま残し、区切りを省かない。【仮 M7】
3. The areka shall 項目を、スコープの番号の小さい順、同じスコープではシェルの `descript.txt` に書かれた順に並べる。【仮 M7】
4. The areka shall オプションに、そのカテゴリに書かれた `mustselect`・`multiple` を入れ、両方あれば `mustselect,multiple` とし、どちらも無ければ空にする。【仮 M7】
5. The areka shall サムネイルの道に、その着せ替えを定義したシェルのフォルダの中のそのファイルのフルパスを入れ、シェルがサムネイルを書いていなければ空にする。ファイルが在るかは確かめない。【仮 M7】
6. The areka shall カテゴリ名とパーツ名の付いていない定義を載せない。同じスコープに同じカテゴリ名とパーツ名の定義が複数あれば、`\![bind,…]` が操作する 1 つだけを載せる。【仮 M7】
7. If 今のシェルに着せ替えの項目が 1 つも無い, the areka shall 要件 5 の時に、Reference の無い `OnNotifyDressupInfo` を送る。【仮 M7】
8. The areka shall 着ているかの値に、送る時点の状態を入れる。`\![bind-noevent,…]` による変化も含める。
9. Where 今のシェルが合成シェルである, the areka shall `composite-shell` の要件 9 が決めた範囲とまとめ方で項目を載せる。

### Requirement 5: 着せ替えの一覧を送る時
**Objective:** As a SHIORI の作者, I want 起動のときと、変わったたびに一覧が届くこと, so that いつも今の着せ替えを知っていられる

#### Acceptance Criteria
1. When 知らせの組の `OnDressupChanged` を送り終えるか、要件 1.5 で省いた, the areka shall `OnNotifyDressupInfo` を [GET] で 1 回送る。【仮 M5】
2. If 変わった項目が 1 つも無い, the areka shall `OnDressupChanged` も `OnNotifyDressupInfo` も送らない。【仮 M1】
3. When ゴーストが起動する（切り替え・呼び出し・ネットワーク更新の後の起動を含む）, the areka shall `OnNotifyDressupInfo` を [NOTIFY] で 1 回、`OnInitialize` より後、起動の台詞を求めるどのイベントよりも前に送る。【仮 M8】
4. When ゴーストか SHIORI の読み直しで SHIORI が読み込み直された, the areka shall `OnNotifyDressupInfo` を [NOTIFY] で 1 回送る。着ているかの値は、持ち越した着せ替えを戻した後の状態とする。【仮 M8】
5. When シェルの切り替えかシェルの読み直しが成功した, the areka shall 新しい一覧を `OnNotifyDressupInfo` の [NOTIFY] で 1 回送る。切り替えでは `OnShellChanged` より前に送る。【仮 M8】
6. When 要件 5.3〜5.5 で送る, the areka shall `OnDressupChanged` を送らない。
7. If シェルの切り替えかシェルの読み直しが失敗した, the areka shall `OnNotifyDressupInfo` を送らない。
8. When 起動の `OnNotifyDressupInfo` を足した, the areka shall 起動のほかのイベントの互いの順と中身を変えない。
9. If 起動のときにシェルの定義を読めていない, the areka shall `OnNotifyDressupInfo` を送らず、理由を記録に残す（着せ替えが 1 つも無いシェルの要件 4.7 とは分ける）。

### Requirement 6: 知らせない着せ替え
**Objective:** As a ゴーストの作者, I want 静かに着替えさせる書き方が本当に静かであること, so that 自分の辞書が起こした着替えに、辞書が反応しないで済む

#### Acceptance Criteria
1. When `\![bind-noevent,…]` で着せ替えが変わった, the areka shall `OnDressupChanged` も `OnNotifyDressupInfo` も送らない。
2. When ゴーストの読み直しで、前の着せ替えを戻した, the areka shall 戻したことを理由に `OnDressupChanged` を送らない。
3. When シェルの切り替えかシェルの読み直しで、着せ替えが新しいシェルの既定に戻った, the areka shall `OnDressupChanged` を送らない。
4. When 当たり判定に乗ると着せ替わる設定（`bindgroup*.hover`）で見た目が変わった, the areka shall どちらのイベントも送らず、一覧の着ているかの値にも含めない。
5. The areka shall `\![bind-noevent,…]` と、読み直しで戻す着せ替えの、見た目の結果を今と変えない。

### Requirement 7: メニューからの着せ替えの受け口
**Objective:** As a 着せ替えのメニューを作る開発者, I want メニューからの着せ替えも同じ道で知らせられること, so that メニューができたときに、送り方を作り直さないで済む

#### Acceptance Criteria
1. The areka shall 着せ替えの変化が、台本によるものか利用者の操作によるものかを区別できる受け口を持つ。
2. When 利用者の操作で着せ替えが変わった, the areka shall Reference4 を `user` とし、ほかは要件 1・2・4 と同じ中身で知らせの組を送る。送る時機は、メニューができるまでは要件 3 と同じとする。
3. The areka shall この spec では右クリックメニューの項目を増やさない。

### Requirement 8: 返事・失敗・記録
**Objective:** As a ゴーストの作者, I want 返事がほかのイベントと同じに扱われ、届かなかったときは理由が残ること, so that 新しい決まりを覚えずに使え、動かない原因を調べられる

#### Acceptance Criteria
1. When [GET] で送った `OnDressupChanged` か `OnNotifyDressupInfo` に台本が返った, the areka shall ほかのイベントの返事と同じ決まりで再生する。
2. When 1 つの知らせの組で、2 つのイベントが両方とも台本を返した, the areka shall 後から返った `OnNotifyDressupInfo` の台本で、前の台本を置き換える。【仮 M5】
3. If SHIORI が台本を返さなかった, the areka shall 台詞・表情・着せ替えを変えない。
4. If [NOTIFY] で送ったものに台本が返った, the areka shall その台本を再生しない。
5. When 返事の台本の `\![bind,…]` で着せ替えがまた変わった, the areka shall ふだんの台本と同じに、その台本の後で次の知らせの組を送る。【仮 M10】
6. If 知らせの組の途中の `OnDressupChanged` に SHIORI がエラーの応答を返した, the areka shall 記録に残し、残りの `OnDressupChanged` と `OnNotifyDressupInfo` を送る。期限切れと通信の失敗は、ほかのイベントと同じ決まりで扱う。
7. If 終了の途中・送り口が無いなどの理由で 2 つのイベントを送れなかった, the areka shall イベントの名前と理由を記録に残し、メッセージボックスを出さない。
8. When 要件 1.5 で `OnDressupChanged` を省いた, the areka shall 変わった項目の数と、省いたことを記録に残す。
9. When 2 つのイベントを送る, the areka shall ほかのイベントと同じ送出の記録を残す。
10. While 相手が SHIORI/2.x である, the areka shall 2 つのイベントを、ほかの [GET]・[NOTIFY] のイベントと同じ 2.x の書き方の決まりで送る。

### Requirement 9: SSP での測りと仮の答えの直し
**Objective:** As a areka の開発者, I want 仮の答えを SSP で確かめてから実装を決めること, so that 推測の値を正典の振る舞いとして公開しない

#### Acceptance Criteria
1. When 実装を始める, the 実装の担当者 shall 送る値と時機を作る前に、M9 を除く M1〜M10 を SSP で測り、SSP の版・手順・結果を spec のフォルダに記録する。要求の中身は、SSP がゴーストのフォルダに書く `ssp_shiori_log.txt` で読む。
2. If 測った値が仮の答えと違う, the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す。
3. If 測った値が正典の文、または「決めたこと」の表と違う, the 実装の担当者 shall 値を決める前に開発者へ報告する。
4. If 測れない項目が残った, the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない。

### Requirement 10: テストと台帳
**Objective:** As a areka の開発者, I want 送り方がテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria
1. The areka のテスト shall 画面・実物の SHIORI・実際の時刻に頼らずに、要件 1〜8 の送る場面・送らない場面・順・[GET] と [NOTIFY]・Reference の値を確かめる。
2. The areka のテスト shall 変わった項目が 1 個・2 個・99 個・100 個の場合と、スコープ 0・1・2 を含める。
3. The areka のテスト shall ぱすたのように、1 本の台本で全部のパーツを脱がせてから同じパーツを着せ直したときに、どちらのイベントも送らないことを確かめる。
4. The areka のテスト shall ゴーストの読み直しで着せ替えを戻しても `OnDressupChanged` を送らず、戻した後の姿が変更の前と同じであることを確かめる。
5. When 実装が終わった, the 網羅台帳 shall `OnDressupChanged` と `OnNotifyDressupInfo` の行に、実装の状態と根拠を持つ。`\![bind,…]`・`\![bind-noevent,…]` の行の、どちらからもイベントを送らないという記述も、実物に合わせる。
6. When 実装が終わった, the `doc/COMPAT_ARCHITECTURE.md` §8 shall 正典が黙る点（M9 を除く M1〜M10）の決めと根拠を持ち、SSP と違う所があれば違いも持つ。

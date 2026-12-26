# Requirements Document

## Project Description (Input)

- **困っている人**: 着せ替えに反応する台詞や、着せ替えの記録を辞書に書いたゴーストの作者。`OnDressupChanged`・`OnNotifyDressupInfo` に返事を用意しても、areka では一度も呼ばれず、記録も出ない。
- **今の状況**: areka はこの 2 つをどこからも送らない。正典では `\![bind,…]` が 2 つを知らせ、`\![bind-noevent,…]` は知らせないが、areka では違いが外から見えない。
- **変えたいこと**: `\![bind,…]` で着せ替えが変わった後に、2 つを正典の順と Reference で送る。起動のときは `OnNotifyDressupInfo` を [NOTIFY] で 1 度送る。`\![bind-noevent,…]` と、ゴーストの読み直しで着せ替えを戻すときは送らない。着せ替えのメニューができたら使える受け口も用意する。
- 詳細は同じフォルダの `brief.md`（末尾の「2026-12-08 棚卸52の再測定」と、その後の申し送りが本文に勝つ）。

## Introduction

この spec は、着せ替えが変わったことと、今の着せ替えの一覧を、ゴーストの SHIORI へ知らせる。あわせて、連れ立って着せる着せ替え（`bindgroup*.addid`）に対応する。連れ立って着た項目も、変わった項目と一覧に入るからである。`OnNotifyDressupInfo` は、SHIORI が今の着せ替えを知る唯一の正典の道である（着せ替えの状態を読むプロパティは無い）。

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
| `sakura.bindgroup*.addid,ID`・`kero.bindgroup*.addid,ID`・`char*.bindgroup*.addid,ID`（シェルの `descript.txt`） | 「着せ替えの同時実行設定。アニメーションID*番の着せ替えが有効になった（表示された）時に、addidとして指定した着せ替えも同時に有効にする。カンマ区切りで複数指定可。同時実行中の着せ替えは、元となった着せ替えが無効になった時点で無効になる。複数の着せ替えのaddidとして同一の着せ替えが同時実行指定されている場合、元となったすべての着せ替えが無効になるまで同時実行指定の着せ替えも無効にならない。」既定値は「動作なし」、対応は SSP |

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
- シェルを切り替えると、着せ替えは新しいシェルの既定に戻る（`doc/compat-architecture.md` §8）。
- サムネイルの名前とカテゴリのオプション（`mustselect`・`multiple`）は、シェルの `descript.txt` から読めている。`bindgroup*.addid` は、どの綴りも読んでいない。リポジトリにある検体のシェルに、`addid` を書いた物は無い。
- 着せ替えの保存と、着せ替えのメニューは無い。

### 用語

- **着せ替えの項目**: シェルが名前を付けて定義した着せ替えの 1 つ（スコープ・カテゴリ名・パーツ名の組）。
- **着せ替えの一覧**: 今のシェルの着せ替えの項目を全部並べたもの。
- **変わった項目**: 知らせる必要のある項目。数え方は要件 2 で決める。
- **知らせの組**: 変わった項目ごとの `OnDressupChanged` と、その後の `OnNotifyDressupInfo` 1 回のまとまり。
- **台本が流れている**: トークの再生中。クリック待ち・選択肢の表示中を含む。並走の流れは含まない。
- **並走の流れ**: `parallel-visual-script` が足す、ふだんの台本と同時に流れる再生。
- **連れ**: `bindgroup*.addid` で指された着せ替え。指した側を**元**と呼ぶ。
- **じかに着ている**: `\![bind,…]`・`\![bind-noevent,…]`・`default,1`・利用者の操作で着た状態。連れとして着ているだけの状態と区別する。
- **着ている**: じかに着ているか、着ている元の連れになっている状態。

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
| M11 | じかに着ている項目が、着ている元の連れでもあるとき、元を脱ぐとどうなるか | 着たまま残る | areka の案。作者が着せた物を、別の物の都合で脱がせない |
| M12 | 連れの連れも着るか。互いに指し合うとどうなるか | 連れの連れも着る。指し合っても、じかに着ている物が無くなれば全部脱げる | 正典の「有効になった（表示された）時に」。指し合いは areka の案 |
| M13 | 連れが排他のカテゴリに在るとき、そのカテゴリの別のパーツを脱がせるか。元を着ている間に、連れへ `0` を送ると脱げるか | 脱がせない。脱げない | 正典の「元となったすべての着せ替えが無効になるまで（略）無効にならない」。排他は areka の案 |
| M14 | 連れとしてだけ着ている項目を、トグル形で反対にするとどうなるか | 着ていると見て「脱ぐ」を当てる。元が着ている間は姿が変わらない | areka の案。一覧に出る値と、反対にする基準を揃える |
| M15 | 連れの着脱も `OnDressupChanged` で届くか。一覧で `1` になるか。元が `\![bind-noevent,…]` のときはどうか | 届く。`1` になる。元が静かなら連れも届かない。静かな元と台本の元が同じ連れを持つときは「連れの細部の決め」の A5 の例のとおり | 正典の「同時に有効にする」 |
| M16 | 元が `default,1` のとき、起動の時から連れも着ているか | 着ている | 正典の「有効になった（表示された）時に」 |
| M17 | `OnTranslate` の Reference3 に、このイベントの Reference がどの形で入るか | そのまま入れる。項目の区切りも欄の区切りもバイト値 1 になる | areka の案。測る手間が小さければ測る |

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

設計の話し合いで、開発者が次を承認した。

| 番号 | 問い | 決め | 要件 |
|---|---|---|---|
| Q12 | 要件 4.8 の「送る時点」はいつか。最後の `OnDressupChanged` の返事の台本が、一覧を送る前に着せ替えたらどうするか | 知らせの組を作った時点。その変化は今の組の一覧に入れず、必ず次の組で送る | 3.8・4.8 |
| Q13 | 終了かゴーストの切り替えを利用者が取りやめたとき、待っていた変化を捨てるか | 捨てない。捨てるのは SHIORI を実際に降ろす時だけにする。待つ間に送れなかったシェルの一覧も、続けると決まった時に送る。今の areka で取りやめて戻れるのは、ゴーストの切り替えだけである。終了は、始まると取りやめられず、必ず SHIORI を降ろす。要件 3.7 と 5.10 は条件の文のままにし、終了を取りやめる道が後でできても同じ決まりを使う | 3.6・3.7・5.10 |
| Q14 | 最大 100 往復を続けて送る間、ほかの知らせを割り込ませるか | 割り込ませない。1 件の所要は最初のタスクで測る | 9.5 |
| Q15 | `OnTranslate` の Reference3 で、項目の区切りと欄の区切りが同じ文字になる | そのまま渡す | M17 |
| Q16 | 並走の流れの中の `\![bind,…]` を、どの spec が知らせるか | この spec。`parallel-visual-script` が先に `main` へ入る前提で書く。順が逆になったら、受け持ちを開発者に報告して決める | 3.9・3.10 |
| Q17 | `bindgroup*.addid` をこの spec に入れるか | 入れる | 11 |

### 連れの細部の決め（A1〜A6・2026-12-23 に承認）

正典の文だけでは決まらない所を、次のとおりに決めた。A6 のほかは、実装の最初に SSP で測り、違えば要件 9.2・9.3 のとおりに直す。

| 番号 | 問い | 決め | 採らなかった案 | 要件 |
|---|---|---|---|---|
| A1 | じかに着ている項目は、元を脱いだ後も残るか（M11） | 残る | 元と一緒に脱げる | 11.4 |
| A2 | 連れの連れも着るか（M12） | 着る | 1 段だけ | 11.5 |
| A3 | 連れに排他と `mustselect` の決まりを当てるか（M13） | 当てない。同じ排他のカテゴリで 2 つ見えることがある | 連れが、じかに着ている別のパーツを脱がせる | 11.6 |
| A4 | トグル形とカテゴリ単位の形は、連れを着ている物と見るか（M14） | 見る | じかに着ているかだけを見る | 11.7 |
| A5 | 連れの着脱を知らせるか（M15） | 知らせる。元が静かなら知らせない。静かな元と台本の元が同じ連れを持つときは、連れを先に着せた方で決まる（表の下の例） | 命令に書かれた項目だけを知らせる | 11.8 |
| A6 | `bindgroup*.hover` で見えている元の連れも見せるか | 見せる。知らせず、一覧にも含めない。SSP はこの `hover` を読まないので、測る相手が無い | 見せない | 11.10 |

A5 の例: 1 本の台本で、`\![bind,…]` で X を着せ、`\![bind-noevent,…]` で Y を着せ、`\![bind,…]` で X を脱がせる。X と Y がどちらも C を連れていれば、C だけが「着た」と届く。C を着せたのは台本の X で、その後の Y は C の状態を変えていないからである。C が残っているのは静かな Y のためだが、この知らせは受け入れる。Y を先に着せれば、C は届かない。受け入れる理由は 3 つある。同じ連れを静かな元と台本の元が分け合い、1 本の台本の中で元が入れ替わったときだけに起きる。C を着ていることは事実で、一覧の値とも合う。避けるには、連れごとに「どの元のせいで着ているか」を覚える必要があり、着せ替えの組を 1 つだけ覚える作りが崩れる。

## Boundary Context

- **In scope**:
  - 2 つのイベントの組み立てと送出、変わった項目の数え方、まとめ方と時機。
  - 起動・ゴーストの切り替え・シェルの切り替え・読み直しでの `OnNotifyDressupInfo`。
  - メニューからの着せ替えの受け口（Reference4 が `user`）。
  - `bindgroup*.addid`（`sakura.`・`kero.`・`char*.` の 3 つの綴り）の読みと、連れの着脱。
  - 並走の流れの中の `\![bind,…]` を知らせること。
  - SSP での測り（M9 を除く M1〜M17）と、仮の答えの直し。
  - 決定論のテスト・網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の 2 行と `assets.toml` の `addid` の 3 行・`doc/compat-architecture.md` §8 の行。
- **Out of scope**:
  - 着せ替えのメニューそのもの（`popup-menu-shell-look`）。
  - `\![bind,…]` の読み方・名前の解決・`mustselect` などの当て方と、その記録の量。
  - 着せ替えの保存（ゴーストを起こし直しても、最後の着せ替えのままにすること）。SSP は、最後の着せ替えを `shell\profile` の中に保存する（SSP ヘルプの起動オプション `--dump-bind` の説明による）。areka では、2026-12-23 に切り出した `dressup-state-save` が受け持つ。
  - 並走の再生そのもの（`parallel-visual-script`）。
  - `OnNotifySelfInfo`・`OnNotifyShellInfo` など、areka がまだ送っていないほかの情報の通知。
  - 着せ替えの状態を読むプロパティ。
- **Adjacent expectations**:
  - `composite-shell`: 合成シェルで一覧に載せる範囲と、同じ名前のまとめ方は、向こうの要件 9 が決める。借りた着せ替えの連れは、貸し手の中の番号で引く。本書はそれに従う。向こうの設計が先に `main` へ入っているので、一覧の並びも向こうの決め（シェルに書かれた順）に合わせる。向こうの一覧の型にはサムネイルが無く、`mustselect` と `multiple` を両方書いたカテゴリも表せないので、後から実装する側が欄を足す。
  - `popup-menu-shell-look`: メニューで着せ替えを選んだときに、要件 7 の受け口を使う。台本が流れている間でもすぐ送るか、台本の変化と重なったときにどうするかは、M9 を SSP で測って向こうが決める。このウェーブでは向こうの brief を書き換えられないので、次の棚卸（`/kiro-next`）で書き足す。
  - `actor-enter`: 登場と退場による着せ替えの入れ替えでは、2 つのイベントを送らない（向こうの決まり 8）。向こうが取っておくのは、じかに着ている組だけでよい。連れは要件 11 の決まりで付いてくる。
  - `parallel-visual-script`: 並走の流れが終わったか止められたことを、この spec の要件 3.9 が使う。実装を始めるときに、`main` へ入った形を確かめる。
  - `shiori-capability-notify`: 起動の `capability` の位置は変えない。
- **Constraints**:
  - このウェーブは文書だけを変える。網羅台帳の `owner` の登記は実装を始めるときに、台帳の行の中身の直しは実装の中で行う。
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
6. If 送る前に、終了・切り替え・読み直しで SHIORI を実際に降ろし始めたか、シェルが実際に替わった（読み直しを含む）, the areka shall 待っていた変わった項目を送らずに捨て、捨てたことと数を記録に残す。
7. While 終了・ゴーストの切り替えか読み直し・シェルの切り替えか読み直しが始まっていて、まだ実際に替えても降ろしてもいない, the areka shall 知らせの組を送らずに待つ。取りやめ・中止・失敗で今のゴーストとシェルが続くことになったら、待っていた変わった項目を捨てずに、要件 3.2 のとおりに送る。
8. When 知らせの組を作ってから、その組の `OnNotifyDressupInfo` を送るまでに着せ替えが変わった, the areka shall その変化を今の組に入れず、必ず次の知らせの組で送る。
9. When 並走の流れの中の `\![bind,…]` で着せ替えが変わり、その流れが終わったか止められた, the areka shall その変化を、どの台本も流れていなくなった時に知らせの組で送る。台本が流れていなければ、すぐに送る。
10. While 並走の流れだけが続いている, the areka shall 並走の流れの終わりを待たずに、終わった台本の知らせの組を送る。その時までに並走の流れが変えた分は、同じ組に入れる。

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
8. The areka shall 着ているかの値に、送る時点（知らせの組を作った時点。一覧だけを送るときは、一覧を作った時点）の状態を入れる。`\![bind-noevent,…]` による変化も含める。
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
10. If シェルが替わった時に、終了かゴーストの切り替えが始まっていて要件 5.5 の一覧を送れない, the areka shall 送ることを覚えておき、取りやめて今のゴーストが続くことになった時に、その時点の一覧を 1 回送る。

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
1. When 実装を始める, the 実装の担当者 shall 送る値と時機を作る前に、M9 を除く M1〜M17 を SSP で測り、SSP の版・手順・結果を spec のフォルダに記録する。要求の中身は、SSP がゴーストのフォルダに書く `ssp_shiori_log.txt` で読む。
2. If 測った値が仮の答えと違う, the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す。
3. If 測った値が正典の文、または「決めたこと」の表と違う, the 実装の担当者 shall 値を決める前に開発者へ報告する。
4. If 測れない項目が残った, the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない。
5. When SSP を測る時, the 実装の担当者 shall areka が `OnDressupChanged` を 1 件送って返事を受けるまでの所要も測り、100 件近くを続けて送る時間の見積もりを記録する。

### Requirement 10: テストと台帳
**Objective:** As a areka の開発者, I want 送り方がテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria
1. The areka のテスト shall 画面・実物の SHIORI・実際の時刻に頼らずに、要件 1〜8 と要件 11 の送る場面・送らない場面・順・[GET] と [NOTIFY]・Reference の値を確かめる。
2. The areka のテスト shall 変わった項目が 1 個・2 個・99 個・100 個の場合と、スコープ 0・1・2 を含める。
3. The areka のテスト shall ぱすたのように、1 本の台本で全部のパーツを脱がせてから同じパーツを着せ直したときに、どちらのイベントも送らないことを確かめる。
4. The areka のテスト shall ゴーストの読み直しで着せ替えを戻しても `OnDressupChanged` を送らず、戻した後の姿が変更の前と同じであることを確かめる。
5. When 実装が終わった, the 網羅台帳 shall `OnDressupChanged` と `OnNotifyDressupInfo` の行に、実装の状態と根拠を持つ。`\![bind,…]`・`\![bind-noevent,…]` の行の、どちらからもイベントを送らないという記述も、実物に合わせる。`addid` の 3 行（`sakura.`・`kero.`・`char*.`）も同じに扱う。
6. When 実装が終わった, the `doc/compat-architecture.md` §8 shall 正典が黙る点（M9 を除く M1〜M17）の決めと根拠を持ち、SSP と違う所があれば違いも持つ。
7. The areka のテスト shall 最後の `OnDressupChanged` の返事の台本が、一覧を送る前に別の着せ替えを脱がせる場面で、今の組の一覧は脱がせる前の値のままで、脱がせた分が次の知らせの組に必ず入ることを確かめる。

### Requirement 11: 連れ立って着せる着せ替え（`bindgroup*.addid`）
**Objective:** As a シェルの作者, I want 1 つの着せ替えに、ほかの着せ替えを連れさせること, so that 上着を着せたら袖も一緒に付く、といった組み合わせを、台本に書かずに済む

例: `sakura.bindgroup10.addid,20` と `sakura.bindgroup11.addid,20` を書いたシェルでは、10 か 11 を着ている間、20 も着ている。両方を脱ぐと 20 も脱げる。

#### Acceptance Criteria
1. The areka shall シェルの `descript.txt` の `sakura.bindgroup*.addid`・`kero.bindgroup*.addid`・`char*.bindgroup*.addid` を読み、カンマで区切られた着せ替え ID を、同じスコープの連れとして扱う。
2. If `addid` の値に、空の欄・番号でない語・自分自身の番号が在る, the areka shall その欄だけを読み飛ばして記録に残し、ほかの欄を生かす。同じ番号が重なっていれば 1 つにする。
3. While 元を着ている, the areka shall その連れも着ている状態にする。複数の元が同じ連れを指していれば、元が全部脱げた時に連れを脱がせる。
4. When 元が全部脱げた, the areka shall じかに着ている連れを着たまま残す。【仮 M11】
5. The areka shall 連れの連れも着ている状態にする。連れが互いに指し合っていても止まらず、じかに着ている元が無くなれば全部を脱がせる。【仮 M12】
6. The areka shall 連れに、排他と `mustselect` の決まりを当てない。連れは同じカテゴリの別のパーツを脱がせず、別のパーツを着ても連れは脱げない。元を着ている間に連れを脱がせる命令が来ても、連れは着たままにする。【仮 M13】
7. When トグル形かカテゴリ単位の形が、着脱の反対を当てる, the areka shall 連れとしてだけ着ている項目も「着ている」と見る。【仮 M14】
8. The areka shall 要件 2 の変わった項目と要件 4 の着ているかの値に、連れの着脱を含める。元を変えたのが `\![bind-noevent,…]` なら連れの変化も知らせず、利用者の操作なら Reference4 を `user` とする。【仮 M15】
9. When 起動・シェルの切り替え・読み直しで着せ替えが既定に戻った, the areka shall `default,1` の元の連れも着ている状態にする。【仮 M16】
10. While `bindgroup*.hover` で元の見た目が足されている, the areka shall 連れの見た目も足す。ただし要件 6.4 のとおり、知らせず、一覧の値にも含めない。
11. If 連れに名前が付いていない, the areka shall 見た目には着せ、`OnDressupChanged` と一覧には載せない。
12. If 連れの番号に当たる着せ替えの animation が、どの面にも無い, the areka shall シェルを読んだときに 1 回だけ記録に残し、ほかの着せ替えの動きを変えない。
13. When ゴーストの読み直しで着せ替えを持ち越す, the areka shall じかに着ている項目だけを持ち越し、連れは読み直した後のシェルの定義から決め直す。
14. When 命令 1 つで連れの着脱が変わった, the areka shall 変わった連れの番号を記録に残す。
15. The areka shall `addid` の無いシェルの着せ替えの見た目と記録を、今と変えない。

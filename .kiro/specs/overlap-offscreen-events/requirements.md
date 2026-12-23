# Requirements Document

## Project Description (Input)

- **困っている人**: ゴーストの作者。キャラクターが画面の外にはみ出したとき（見切れ）や、キャラクター同士が重なったときに、反応する台詞を書けない。
- **今の状況**:
  - 正典のイベント `OnOverlap`・`OnOffscreen`・`OnOtherOverlap`・`OnOtherOffscreen` を areka は送らない。
  - 時間をかけた `\![move]`・`\![moveasync]` と `\![moveasync,cancel]` は動くが、壁や相方にぶつかったことを知る手段が無いので、ぶつかった所で止める台本が書けない。
- **変えたいこと**:
  - 見切れと重なりが変わるたびに、4 つのイベントが正典の Reference で届く。
  - 移動の間は約 100 ミリ秒ごと、ふだんは約 2 秒ごとに判定する。
  - 判定の矩形に、作者が書いた `seriko.overlap.ratio` が効く。
  - `--option=force-overlap-events` を書いた台本が、知らないオプションの警告なしに動く。
- 詳細は同じフォルダの `brief.md`。`brief.md` の「Current State」は main `1bdfd4a89` で測ったもので、変わった点は下の「今のコードを測り直した結果」に書いた。

## Introduction

この spec は、キャラクターの見切れと重なりを判定し、変わったときに SHIORI へ知らせる働きを作る。知らせに何をするかは、SHIORI の返事に任せる。

例を 2 つ挙げる。

- 利用者が相方を本体の上へドラッグすると、約 2 秒以内に `OnOverlap` が Reference0＝`0-1` で届く。離すと、Reference0 が空、Reference1＝`0-1` で届く。
- 台本が `\1\![moveasync,--X=-500,--time=3000,--event=walk]` で相方を歩かせ、相方が左の壁にかかると、`OnOffscreen` が Reference0＝`1`・Reference2＝`1`・Reference3＝`walk` で届く。返事の `\1\![moveasync,cancel]` で、相方はその場に止まる。

この spec は文書だけのウェーブで進めている。文書を書いた環境は Linux で、コードも SSP も動かしていない。Windows か SSP でしか測れない値は「仮の答え」の表に置き、要件では【仮 M1】のように印を付けた。`brief.md` で決まらなかった点は、要件の議論で決めて「要件の議論で決めたこと」に置いた。要件では【決 1】のように印を付けた。

### 正典に書いてあること

2026-12-23 に ukadoc と SSP のヘルプを引き直した。`brief.md` に無い点には「追加」と書いた。

| 項目 | 内容 | 出どころ |
| --- | --- | --- |
| `OnOverlap` | Reference0＝重なっている組（`ID-ID`・バイト値 1 区切り）。Reference1＝「1回前のイベント発生時のReference0」 | [OnOverlap](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnOverlap) |
| `OnOffscreen` | 作業領域の外に「ひっかかった、あるいは出た時に発生」。Reference0＝見切れている ID の並び。Reference1 は同上 | [OnOffscreen](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnOffscreen) |
| Reference2 | `\![move]`・`\![moveasync]` で動いているキャラクターのうち、Reference0 か Reference1 に出てくる物の ID。追加: `\![set,sticky-window]` で連動する相方も、動いているキャラクターに数える | 同上 |
| Reference3 | Reference2 の各キャラクターを動かしている移動の `--event=` の ID。追加: Reference2 と同じ並びで、ID の無い移動は空要素 | 同上 |
| `OnOtherOverlap`・`OnOtherOffscreen` | 起動中の全ゴーストの分を `Sakura名/ID` で書く。自分の分も入る。追加: Reference2 には他のゴーストの移動も入り、Reference3 ではその要素が空になる | [OnOtherOverlap](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnOtherOverlap)・[OnOtherOffscreen](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnOtherOffscreen) |
| 周期 | 移動の間は約 100 ミリ秒、ほかは約 2 秒 | 同上 |
| 同期の `\![move]` の間 | 追加: 止まって待っている最中でもイベントは発生し、「応答のスクリプトは通常のイベントと同じに再生される（再生中のスクリプトは中断される）」 | [`\![move]`、`\![moveasync]` について](https://ukatech.shillest.net/ukadoc-spec/list_sakura_script.html#bang-moveasync.note) |
| `--option=force-overlap-events` | 利用者の設定で止められていても、その移動の間だけ、動かしているゴーストに限って発生させる。追加: 新しい書式（`--キー=値`）でだけ書ける | 同上 |
| `seriko.overlap.ratio` | 実描画矩形の中心を保ち、幅と高さに同じ率（%）を掛ける。10〜200 の整数。追加: 既定は 80。範囲外や整数でない値は無視し、警告を記録する | [seriko.overlap.ratio](https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#seriko.overlap.ratio) |
| 同・書く場所 | 追加: ゴーストの descript にも書ける。優先度は「ゴースト側全体指定＜ゴースト側スコープ個別指定＜これ＜シェル側スコープ個別指定」。シェル側の全体指定は、それより前に書かれたスコープの指定（ゴースト側も含む）を消す | 同上 |
| 小さい絵 | 実描画矩形が「50ピクセル未満のときはアニメーションを含めた外形」 | 同上 |
| 利用者の設定 | SSP の本体設定「画面見切れ判定をしない」「キャラの重なり判定をしない」 | [設定：ゴースト(1)](https://ukatech.shillest.net/ukadoc-ssp/config/ghost/) |
| `OnSecondChange` | Reference1＝見切れ時に 1、Reference2＝重なり時に 1、ほかは 0 | [OnSecondChange](https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnSecondChange) |

SSP とは別のベースウェア ninix-kagari（`lib/ninix/surface.rb` の `check_mikire_kasanari`）は、`OnSecondChange` のために見切れと重なりを判定する。表示中のキャラクターだけを見て、見切れは窓が居るモニタ 1 枚の作業領域と比べる。判定の式は正典の縮小率と違うので、値は借りない。

### 今のコードを測り直した結果

2026-12-23・main `e501787`。

| 項目 | `brief.md` | 今 |
| --- | --- | --- |
| 4 つのイベント | 送らない・台帳は `absent`・持ち主なし | 同じ（`doc/ukadoc-coverage/ledger/shiori.toml:4635`・`4784`・`4806`・`4854`） |
| 時間をかけた移動・`cancel`・`OnMoveComplete` | `window-timed-directives` が作る予定 | **着地済み**。組の相方も途中から一緒に動く（`crates/areka-runtime/src/frame/timed_move.rs:244-279`） |
| `--option=force-overlap-events` | 知らないオプションとして記録 | 同じ（`crates/areka-runtime/src/move_cue_args.rs:190-199`）。テストがこの動きを固定している（`move_cue_args_tests.rs:374-395`）ので、テストも直す |
| 絵の透明でない外形 | 「今の配置の測りが持つ物」を使う | **そのままでは持っていない**。配置の測りが返すのは絵全体の大きさだけ（`crates/areka-placement/src/measure.rs:67-73`）。透明な所を除いた矩形は、画像 1 枚ごとの切り詰めにしか無い（`crates/areka-emo-atlas/src/trim.rs`）。画像ごとの矩形と今描いている絵の並びは読めるので、重ね合わせた絵の矩形はそこから新しく求める |
| 利用者の設定 | 値の置き場が無ければ「止めない」を既定にする | **持たないと決まった**。起票の後にできた `doc/settings-map.md:565`（N55・2026-12-22）が、2 つの設定を「持たない」とし、理由を「見切れと重なりをどう扱うかは、ゴーストの側で選ぶ」と書く |
| `OnSecondChange` の Reference1・2 | 記述なし（末尾の申し送りだけ） | どちらも固定値 `0`（`crates/areka-kanade/src/schedule/events.rs:98-103`） |
| `minute-hour-events` | 先に着地していたら一緒に入れるか決める | 要件・設計・タスク分解が main に入った（実装はまだ）。3 つの時刻のイベントを 1 か所で組み立て、Reference1・2 の値はこの spec が入れる、と書いてある |
| 応答の台本の再生 | 記述なし | `OnSecondChange` などを除き、GET の応答は再生中の台本を置き換える（同 `events.rs:329-342`）。新しいイベントは今の決まりのまま正典と合う |
| 送れない時期 | 記述なし | 起動と終了の途中、終了と切り替えの待ちの間は、イベントを捨てる決まりがある（`crates/areka-kanade/src/schedule/change.rs:108-118`） |
| 複数のゴースト | `multi-ghost-runtime` が完了 | 他のゴーストへの知らせの受け手を絞る決まりと、交代モードで隠れていて台本が順番待ちのゴーストへイベントを送らない決まりがある（`crates/areka-session/src/other_ghost_notice.rs:15-34`・`ghost_swap/mod.rs:78-88`） |
| `window-snap-other-windows` の見切れ | 別物かを確かめる | **別物**。完了した同 spec の見切れは、窓の全体が全モニタを囲む矩形に `--margin=` を足した中に収まるかを見て、座る相手を選び直すための物（`crates/areka-placement/src/follow/osuwari_geometry.rs:353-363`）。縮小率も作業領域も使わない |
| ゴーストとシェルの descript の重ね方 | 記述なし | 同じ優先度の `seriko.alignmenttodesktop` に実装がある（`crates/areka-placement/src/config.rs:219-223`）。ただし、行の前後を見ない。正典の「それより前に書かれたスコープ個別指定は消える」には、行の前後が要る。今の読み手は同じキーの前の行も捨てるので、後の行が無効なとき（3.6）に前の有効な行も失う |

`areka-kanade` の `schedule/events.rs` は 1,000 行ちょうどで、行を足せない。新しいイベントは新しいファイルに置く（`roadmap.md` の「分け合う所」の決まり）。

### 用語

- **判定の矩形**: キャラクターの絵の、透明でない所を囲む矩形に、縮小率を掛けた物。画面の上の物理ピクセルで表す。
- **縮小率**: `seriko.overlap.ratio` の値。
- **見切れ**: 判定の矩形の一部か全部が、作業領域の外にある状態。
- **重なり**: 2 つのキャラクターの判定の矩形が、面積を持って交わっている状態。
- **判定**: 全部のキャラクターの見切れと重なりを 1 回調べること。
- **移動**: 時間をかけた `\![move]`・`\![moveasync]`。瞬時の移動は含まない【仮 M4】。
- **動いているキャラクター**: 移動で動いているキャラクターと、組になって一緒に動いている相方。
- **自分のイベント**: `OnOverlap` と `OnOffscreen`。
- **全体のイベント**: `OnOtherOverlap` と `OnOtherOffscreen`。

### 仮の答え（SSP で測って確かめる）

**どれも確かめていない**。

| 番号 | 測ること | 仮の答え | 根拠 |
| --- | --- | --- | --- |
| M1 | 判定に使う矩形。絵の透明でない外形か、窓の矩形か。`\![set,scaling]` で大きさを変えたときと、アニメーションのコマが外形を広げているときも見る | 絵の透明でない外形に、表示の倍率と縮小率を掛けた矩形。50 ピクセル以上なら、再生中のアニメーションのコマは入れない | 正典の `seriko.overlap.ratio` |
| M2 | 「50ピクセル未満」が幅か高さの片方か両方か。倍率を掛ける前か後か | 倍率を掛ける前の幅か高さの、どちらかが 50 未満 | areka の案 |
| M3 | 2 枚のモニタにまたがった窓が見切れになるか。モニタの間に作業領域でない帯があるときも見る | 全モニタの作業領域を合わせた範囲に収まれば、見切れにしない | 正典の「作業領域外」の読み。ninix-kagari はモニタ 1 枚と比べる |
| M4 | 瞬時の `\![move]` で変わったときの Reference2 | 空 | 正典の「動いているキャラクター」の読み |
| M5 | 移動が終わった直後の判定。終わった所で状態が変わったときの Reference2・3 | 終わったときに 1 回判定し、動いていたキャラクターとして載せる | areka の案。ふだんの周期まで待つと、どの移動で変わったか分からなくなる |
| M6 | ID と組の並び順。4 つのイベントが同時に変わったときの送る順 | ID の小さい順。組は小さい ID を先に書く。送る順は `OnOverlap`・`OnOffscreen`・`OnOtherOverlap`・`OnOtherOffscreen` | 正典の例と、一覧の並び |
| M7 | 起動の直後から重なっているときに発生するか。いつ届くか | 発生する。起動の挨拶が終わった後の判定で届く | areka の案。挨拶を途中で切らないため |
| M8 | 辺が接しただけの状態が、重なりや見切れになるか | ならない | areka の案 |
| M9 | ゴーストが 1 体だけのとき、全体のイベントも届くか | 届く | 正典の「自分自身の情報も一緒に通知される」 |
| M10 | 見えないキャラクター（`\s[-1]`・`\![set,alpha,0]`・倍率 0）を判定に入れるか | 入れない | ninix-kagari は表示中の物だけを見る |
| M11 | `OnSecondChange` の Reference1・2 が、全部のキャラクターを見た値か、本体だけの値か。ほかのゴーストとの重なりを数えるか | そのゴーストのどれか 1 人でも当たれば `1`。ほかのゴーストとの重なりは数えない | areka の案。ninix-kagari は、見切れを本体だけ、重なりを本体と相方だけで見る |
| M12 | 同期の `\![move]` の途中で応答の台本に置き換わったとき、`cancel` を書かなければ移動が続くか | 続く | areka の今の動き |
| M13 | 2 つのイベントが続けて届き、両方が台本を返したとき、どちらが再生されるか。移動の終わりに `OnMoveComplete` と見切れ・重なりが重なったときの順も見る | 後に届いた方の台本が残る。見切れ・重なりが先、`OnMoveComplete` が後 | 前半は areka の今の決まり。後半は areka の案【決 7】 |
| M14 | `#kasanari`・`#mikire`・`#mikirezu` の書き方（`animation*.interval` の語か、`animation*.name` の名前か、`surface.alias` の名前か）、始まり・終わり・繰り返し、`#mikirezu` の意味 | **仮の答えを置かない** | 正典は名前と「自動再生」という語だけを書き、定義が無い。どれを取るかで骨組みが変わる |

## Boundary Context

- **In scope**:
  - 見切れと重なりの判定、判定の周期、4 つのイベントの Reference0〜3。
  - `seriko.overlap.ratio` の読み取り（全体とスコープごと・ゴースト側とシェル側）。
  - `--option=force-overlap-events` を正典のオプションとして読むこと。
  - `OnSecondChange` の Reference1・2 に判定の結果を入れること【決 2】。
  - 決定論のテスト・網羅台帳・`doc/COMPAT_ARCHITECTURE.md` §8 の行。
  - SERIKO の `#kasanari`・`#mikire`・`#mikirezu`。持ち主はこの spec である。書き方と動きが正典に無いので、SSP で測ってから要件・設計・タスクを足す【仮 M14・決 9】。
- **Out of scope**:
  - 「画面見切れ判定をしない」「キャラの重なり判定をしない」の設定と、その画面の項目【決 1】。
  - 窓の位置の決まり、移動の式、`\![moveasync,cancel]`、`OnMoveComplete`。どれも今のまま使う。
  - マウスの当たり判定。`seriko.overlap.ratio` は効かない。
  - バルーンの窓と、ほかのアプリの窓との重なり。
  - areka のほかに起動しているベースウェア（SSP など）のゴースト【決 3】。
  - お座りの見切れ（`--margin=`・`--noclip`）。
  - `Status` ヘッダへの追加。正典の `Status` に、見切れと重なりの語は無い。
- **Adjacent expectations**:
  - `minute-hour-events`（実装はまだ）: `OnMinuteChange`・`OnHourTimeSignal` を作る。先に着地した方の決まりに、後の方が合わせる。後から着地した方が、この 2 つのイベントの Reference1・2 に判定の結果をつなぐ。
  - `surface-overflow-draw`（未着手）: 絵を見せるための余白は、判定の矩形に入れない。
  - `ukadoc-catalog-refresh`（未着手）: `seriko.overlap.ratio` の行を、台帳が引く ukadoc の写しに足す。
  - `reactor-settings-window`: `doc/settings-map.md` の N55 が変わらない限り、足す項目は無い。
  - ほかの「新しいイベントを足す spec」と、送ってよいイベントの表を分け合う。先に設計が `main` に入った方の決めに従う。

## Requirements

### Requirement 1: 自分のゴーストの見切れと重なりを知らせる

**Objective:** As a ゴーストの作者, I want 見切れと重なりが変わったら正典どおりのイベントが届くこと, so that ぶつかったときや画面の外へ出たときの台詞を書ける

#### Acceptance Criteria

1. When 判定で、ゴーストのキャラクター同士の重なっている組が前に知らせた組と違った, the areka shall そのゴーストの SHIORI へ `OnOverlap` を GET で 1 回送る
2. When 判定で、ゴーストの見切れているキャラクターが前に知らせたものと違った, the areka shall そのゴーストの SHIORI へ `OnOffscreen` を GET で 1 回送る
3. The areka shall `OnOverlap` の Reference0 に、重なっている組を `ID-ID` の形で、バイト値 1 で区切って入れる。組の中も組の並びも、ID の小さい順とする【仮 M6】
4. The areka shall `OnOffscreen` の Reference0 に、見切れているキャラクターの ID を、小さい順にバイト値 1 で区切って入れる【仮 M6】
5. When 重なりか見切れが 1 つも無くなった, the areka shall Reference0 を空の文字列にして送る
6. The areka shall Reference1 に、同じゴーストへ前に送った同じ名前のイベントの Reference0 を入れる。起動か SHIORI の読み直し（9.5）の後にまだ送っていなければ、空の文字列とする
7. If 判定の結果が前に知らせた内容と同じである, then the areka shall イベントを送らない
8. When SHIORI が 4 つのイベントのどれかに台本を返した, the areka shall ふだんのイベントの返事と同じに再生する（台詞の最中なら今の台詞を置き換える）
9. If SHIORI が台本を返さなかった, then the areka shall 今の台詞・表情・窓の位置を変えない
10. When 1 回の判定で 2 つ以上のイベントを送る, the areka shall `OnOverlap`・`OnOffscreen`・`OnOtherOverlap`・`OnOtherOffscreen` の順に送る【仮 M6】
11. When 移動の終わりの判定（4.3）で送るイベントと、同じ移動の `OnMoveComplete` が重なった, the areka shall 見切れと重なりのイベントを先に、`OnMoveComplete` を後に送る【仮 M13・決 7】

### Requirement 2: 見切れと重なりの判定

**Objective:** As a ゴーストの作者, I want 見た目どおりに見切れと重なりが判定されること, so that 透明な余白が触れただけで台詞が出ない

#### Acceptance Criteria

1. The areka shall 判定の矩形を、今表示しているサーフェスの絵（着せ替えを含み、再生中のアニメーションのコマは含まない）の透明でない所を囲む矩形に、画面で掛かっている倍率を掛け、中心を保ったまま幅と高さに縮小率を掛けて求める【仮 M1】
2. While 透明でない所を囲む矩形の幅か高さが 50 ピクセル未満である, the areka shall 代わりに、アニメーションの絵も含めた外形を使う【仮 M2】
3. When 2 つのキャラクターの判定の矩形が面積を持って交わった, the areka shall その 2 人を重なっていると判定する。辺が接しただけでは重なりとしない【仮 M8】
4. When 判定の矩形の一部か全部が、全モニタの作業領域を合わせた範囲の外にある, the areka shall そのキャラクターを見切れていると判定する【仮 M3】
5. The areka shall 一部がはみ出した状態と全部が出た状態を、同じ 1 つの見切れとして扱う。前者から後者へ変わっただけでは知らせない【決 4】
6. The areka shall 絵が見えていないキャラクター（`\s[-1]`・不透明度 0・倍率 0・まだ表示していない）を、判定から外す【仮 M10】
7. When サーフェス・着せ替え・倍率・モニタの構成・作業領域が変わった, the areka shall 次の判定から、変わった後の絵と作業領域で判定する（例: 縦向きにした画面を横向きへ戻すと、見切れが消える）
8. The areka shall 1 回の判定を、全部のキャラクターの同じ時刻の位置で行う
9. The areka shall 判定のために、窓の位置・絵・前後の順・マウスの当たり判定を変えない

### Requirement 3: 縮小率 `seriko.overlap.ratio`

**Objective:** As a シェルの作者, I want 判定の広さをシェルに合わせて決めること, so that 影や飾りの多い絵でも、狙った近さで反応させられる

#### Acceptance Criteria

1. If どの descript にも縮小率の指定が無い, then the areka shall 縮小率を 80 とする
2. The areka shall `seriko.overlap.ratio` を全体の指定、`sakura.`・`kero.`・`char*.` を前に付けたものをスコープごとの指定として読む（`char2.` は `\p[2]` に効く）
3. The areka shall ゴーストの descript とシェルの descript の両方から読み、ゴースト側の全体＜ゴースト側のスコープごと＜シェル側の全体＜シェル側のスコープごと、の順に強い方を使う
4. When シェルの descript に全体の指定が書かれている, the areka shall ゴースト側の全部の指定と、シェルの descript の中でそれより前の行に書かれたスコープごとの指定を、使わない
5. The areka shall 10 以上 200 以下の整数だけを有効とし、100 を超える値では判定の矩形を絵より広げる
6. If 値が範囲の外か、整数でない（例: `80.5`・`80%`）, then the areka shall その行を書かれていないものとして扱い、キーと書かれた値を載せた警告の記録を 1 行残す
7. When シェルを切り替えるか、ゴーストかシェルを読み直した, the areka shall 縮小率を読み直し、次の判定から使う

### Requirement 4: 判定の周期

**Objective:** As a 利用者, I want 判定が正典の間隔で行われること, so that 移動の途中では素早く反応し、ふだんは PC に負担をかけない

#### Acceptance Criteria

1. While どのゴーストの移動も動いていない, the areka shall 約 2 秒ごとに判定する
2. While どれか 1 つの移動が動いている, the areka shall 約 100 ミリ秒ごとに、全部のゴーストのキャラクターを判定する【決 5】
3. When 移動が、着く・`\![moveasync,cancel]`・ドラッグ・次の移動への置き換えのどれかで終わった, the areka shall 1 回判定する。シェルの切り替えで捨てた移動は含めない【仮 M5】
4. The areka shall 描画の 1 フレームごとの判定をしない
5. While 利用者がキャラクターをドラッグしている, the areka shall 4.1 の周期のまま判定する

### Requirement 5: 移動の途中の知らせと、応答での停止

**Objective:** As a ゴーストの作者, I want どの移動でぶつかったかが分かり、その場で止められること, so that 壁や相方に当たるまで歩く演出を書ける

#### Acceptance Criteria

1. While 移動が動いている, when 自分のイベントを送る, the areka shall Reference2 に、動いているキャラクターのうち Reference0 か Reference1 に出てくるものの ID を、小さい順にバイト値 1 で区切って入れる
2. The areka shall `\![set,sticky-window]` の組で一緒に動いている相方も、動いているキャラクターに数える。`--option=ignore-sticky-window` で動いていない相方は数えない
3. The areka shall Reference3 に、Reference2 の各キャラクターを動かしている移動の `--event=`（`--async=`）の ID を、Reference2 と同じ順と数で入れる。ID の無い移動の要素は空にし、相方の要素には、相方自身の移動も動いていればその ID を、動いていなければ組で動かしている移動の ID を入れる
4. If 変わった原因に動いているキャラクターが関わらない（ドラッグ・瞬時の移動・サーフェスの切り替えなど）, then the areka shall Reference2 と Reference3 を空の文字列にする【仮 M4】
5. When 移動の終わりの判定（4.3）で状態が変わった, the areka shall 終わった移動のキャラクターを、動いているキャラクターとして Reference2・3 に載せる。次の移動へ置き換わって終わったときは、新しい移動の ID を載せる【仮 M5】
6. When 応答の台本が `\![moveasync,cancel]` を再生した, the areka shall 現スコープのキャラクターを、今の決まりどおりその時刻の位置で止める（同期の `\![move]` の移動も含む）
7. While 台本が同期の `\![move]` の終わりを待っている, when 状態が変わった, the areka shall ふだんと同じにイベントを送り、応答の台本があれば、待っている台本を中断して再生する
8. If 5.7 の応答の台本が移動を止めない, then the areka shall その移動を行き先まで続ける【仮 M12】

### Requirement 6: 全部のゴーストの見切れと重なりを知らせる

**Objective:** As a ゴーストの作者, I want ほかのゴーストも含めた見切れと重なりを知ること, so that 隣のゴーストとぶつかったときの掛け合いを書ける

#### Acceptance Criteria

1. When 判定で、起動中の全ゴーストのキャラクターの重なっている組が、あるゴーストへ前に知らせた組と違った, the areka shall そのゴーストへ `OnOtherOverlap` を GET で 1 回送る
2. When 判定で、起動中の全ゴーストの見切れているキャラクターが、あるゴーストへ前に知らせたものと違った, the areka shall そのゴーストへ `OnOtherOffscreen` を GET で 1 回送る
3. The areka shall 要素を `Sakura名/ID` の形で書く（組は `Sakura名/ID-Sakura名/ID`）。ゴーストは起動した順、同じゴーストの中は ID の小さい順に並べる【仮 M6】
4. The areka shall 受け取るゴースト自身の分も、Reference0 に入れる
5. The areka shall Reference1 に、受け取るゴーストへ前に送った同じ名前のイベントの Reference0 を入れる
6. The areka shall Reference2 に、どのゴーストの移動でも、動いているキャラクターのうち Reference0 か Reference1 に出てくるものを、`Sakura名/ID` の形で入れる
7. The areka shall Reference3 に、受け取るゴースト自身が動かしているキャラクターの移動の ID を、Reference2 と同じ順と数で入れる。ほかのゴーストのキャラクターと、ID の無い移動の要素は空にする
8. While ゴーストが 1 体だけ起動している, the areka shall 全体のイベントも送る【仮 M9】
9. When ゴーストが起動・終了・切り替えで増減した, the areka shall 次の判定から増減した後のキャラクターで判定し、残るゴーストに違いを知らせる
10. The areka shall 同じ areka の中で起動しているゴーストだけを数える【決 3】
11. While ゴーストが交代モードで隠れている, the areka shall そのゴーストのキャラクターを判定に入れず、そのゴーストへ 4 つのイベントを送らない【決 6】

### Requirement 7: `--option=force-overlap-events` と利用者の設定

**Objective:** As a ゴーストの作者, I want SSP 向けに `force-overlap-events` を書いた台本が areka でも同じに働くこと, so that ベースウェアごとに台本を書き分けなくて済む

#### Acceptance Criteria

1. The areka shall 見切れと重なりの知らせを利用者が止める設定を持たず、いつも知らせる【決 1】
2. When 名前付きの形の `\![move]`・`\![moveasync]` に `--option=force-overlap-events` が書かれている, the areka shall 正典のオプションとして読み、知らないオプションの警告を残さない
3. While `--option=force-overlap-events` を付けた移動が動いている, the areka shall 動かしているゴーストに、見切れと重なりを要件 1・5・6 のとおり知らせる
4. The areka shall `--option=force-overlap-events` と `--option=ignore-sticky-window` を、1 つの移動に両方書かれたときも、どちらも働かせる
5. The areka shall 旧い位置の形に、このオプションの欄を足さない
6. The areka shall ほかの知らないオプションについて、今と同じ警告の記録を残す

### Requirement 8: 時間のイベントの見切れと重なり【決 2】

**Objective:** As a ゴーストの作者, I want `OnSecondChange` の見切れと重なりの値が実際の状態と合うこと, so that 見切れている間は話さない辞書が areka でも同じに動く

#### Acceptance Criteria

1. When `OnSecondChange` を送る, the areka shall Reference1 に、最後の判定でそのゴーストのキャラクターが 1 人でも見切れていれば `1`、ほかは `0` を入れる【仮 M11】
2. When `OnSecondChange` を送る, the areka shall Reference2 に、最後の判定でそのゴーストのキャラクター同士が 1 組でも重なっていれば `1`、ほかは `0` を入れる【仮 M11】
3. If まだ 1 度も判定していないか、ゴーストが交代モードで隠れている, then the areka shall Reference1 と Reference2 を `0` にする
4. Where `OnMinuteChange` と `OnHourTimeSignal` を送る働きがある, the areka shall その Reference1 と Reference2 にも、`OnSecondChange` と同じ決まりの値を入れる
5. The areka shall `OnSecondChange` を送る間隔・GET と NOTIFY の分け方・ほかの Reference を変えない

### Requirement 9: 送らない場面と記録

**Objective:** As a 利用者, I want 起動や終了の途中に知らせが割り込まないこと, so that 挨拶や別れの台詞が途中で切れない

#### Acceptance Criteria

1. While ゴーストが起動・終了・切り替えの途中か、終了か切り替えの待ちの間である, the areka shall そのゴーストへ 4 つのイベントを送らない
2. While 起動の挨拶を再生している, the areka shall そのゴーストのキャラクターの移動が動いている間と、その終わりの判定（4.3）を除き、4 つのイベントを送らない【仮 M7】
3. If 9.1 か 9.2 でイベントを送らなかった, then the areka shall 前に知らせた内容を変えず、送れるようになった後の判定で、まだ違っていれば知らせる
4. When ゴーストが起動した, the areka shall 前に知らせた内容を空として始める。起動の時から重なっていれば、最初に送れる判定で知らせる【仮 M7】
5. When SHIORI だけを読み直した, the areka shall 前に知らせた内容を空に戻し、読み直した SHIORI に今の状態を知らせる
6. If 判定に要る絵か窓か作業領域を読めなかった, then the areka shall その回はそのキャラクターの前の判定の結果を保ち（1 度も読めていなければ、見切れも重なりも無いとする）、読めない状態に変わったときだけ警告の記録を 1 行残す
7. If イベントの送信か SHIORI の応答が失敗した, then the areka shall ふだんのイベントの失敗と同じに扱い、記録を残す
8. The areka shall 状態が変わらなかった判定を、ふだんの記録に残さない
9. The areka shall この spec のどの失敗も、メッセージボックスで知らせない

### Requirement 10: SSP での測りと仮の答えの直し

**Objective:** As a areka の開発者, I want 仮の答えを SSP で確かめてから実装を決めること, so that 推測の値を正典の動きとして公開しない

#### Acceptance Criteria

1. When 実装を始める, the 実装の担当者 shall 判定とイベントを作る前に M1〜M14 を SSP で測り、SSP の版・手順・結果を spec のフォルダに記録する
2. If 測った値が仮の答えと違う, then the 実装の担当者 shall 本書の該当する要件と仮の答えの表を、測った値に直す
3. If 測った値が正典の記述と違う, then the 実装の担当者 shall 値を決める前に開発者へ報告する
4. If 測れない項目が残った, then the 実装の担当者 shall その項目を「未確認」と書き、確かめた値として扱わない
5. When M14 を測り終えた, the 実装の担当者 shall ほかの実装へ進む前に、`#kasanari`・`#mikire`・`#mikirezu` の要件・設計・タスクを本 spec に足し、開発者の承認を得る
6. If M14 を測っても書き方が分からない, then the 実装の担当者 shall 推測で作らず、止めて開発者へ報告する

### Requirement 11: テストと台帳

**Objective:** As a areka の開発者, I want 判定と知らせがテストと台帳に残ること, so that 後の変更で壊れたら気づける

#### Acceptance Criteria

1. The areka のテスト shall 時刻・窓の位置・作業領域を差し込み、要件 1〜9 の判定・周期・Reference0〜3・送らない場面を、画面を使わずに確かめる
2. The areka のテスト shall 縮小率の 4 つの層の組み合わせ・行の前後・範囲の端（9・10・200・201）・整数でない値を確かめる
3. The areka のテスト shall 移動の途中に `OnOffscreen` を送り、応答の `\![moveasync,cancel]` で止まるまでを、同期と非同期の両方で通しで確かめる
4. When 実装が終わった, the 網羅台帳 shall 4 つのイベントの行に、実装済みの状態・持ち主・根拠を持つ。`seriko.overlap.ratio` の行は、台帳に在れば同じに直す
5. When 実装が終わった, the `doc/COMPAT_ARCHITECTURE.md` §8 shall 正典が黙る点の決めと、利用者の設定を持たないことを持つ。「`force-overlap-events` と移動中の判定は `overlap-offscreen-events` が持つ」と書いた今の行は、実際の動きに直す
6. When 実装が終わった, the 受け手の表と `check_script` shall `--option=force-overlap-events` を、読むオプションとして扱う（今の `check_script` がオプションの単位で見ないときは、判定を足さない）

## 要件の議論で決めたこと

2026-12-23 に、1〜8 は推奨案で確定した。9 は、その後に開発者が決めた。

| 番号 | 問い | 決めたこと | 理由 |
| --- | --- | --- | --- |
| 1 | 利用者が判定を止める設定を持つか。`brief.md` は「読んで止めること」を範囲に入れるが、後からできた `doc/settings-map.md` の N55 は「持たない」とする | 持たない。いつも知らせる。`force-overlap-events` は受けるが、止める設定が無いので、付けても付けなくても同じに届く | N55 の方が新しい。`brief.md` も、値の置き場が無ければ「止めない」とする。使われない仕組みを作らずに済む |
| 2 | `OnSecondChange`・`OnMinuteChange`・`OnHourTimeSignal` の Reference1・2 に実際の値を入れるか | 入れる。`OnSecondChange` はこの spec で必ず入れる。残りの 2 つは、`minute-hour-events` とこの spec のうち、後から着地した方がつなぐ | 値の出どころは同じ判定で、`minute-hour-events` の `brief.md` もこの spec の担当とする。里々の標準のランダムトークは、見切れている間は話さない。値が `0` のままだと、この動きが SSP と違う |
| 3 | 全体のイベントに、areka の外のベースウェアのゴーストを入れるか | 入れない。同じ areka の中のゴーストだけを数える | 外のゴーストの絵の外形と縮小率を知る手段が無い |
| 4 | 「ひっかかった」と「出た」を分けるか | 分けない。1 つの見切れとする | 正典の Reference に、2 つを分ける欄が無い |
| 5 | 移動の間の約 100 ミリ秒の判定を、動いているゴーストだけにするか、全部にするか | 全部のゴーストを判定する | 全体のイベントは、動いていないゴーストにも届く。正典は対象を書いていない |
| 6 | 交代モードで隠れているゴーストを判定に入れるか | 入れない。イベントも送らない。現れたら次の判定から入れる | 見えない窓との重なりを知らせると、利用者には理由の分からない台詞になる。今の areka は、台本が順番待ちの隠れたゴーストへイベントを送らない。ここでは、隠れたゴースト全部に広げる |
| 7 | 続けて届いたイベントの両方が台本を返したら、どちらを残すか | 後に届いた方が残る今の決まりのままにし、送る順で決める。`OnOverlap`・`OnOffscreen` → 全体のイベント → `OnMoveComplete` の順 | 着いた後の続きを書く `OnMoveComplete` の台本が、ぶつかった反応で消えない。正典は順を書いていない |
| 8 | 仮の答えのうち、利用者から見て分かる M3・M7・M11 を、この値で進めてよいか | 進める | どれも SSP で測って直す（要件 10）。外れても直すのは値と条件だけで、骨組みは変わらない |
| 9 | SERIKO の `#kasanari`・`#mikire`・`#mikirezu` を、どの spec が持つか | この spec が持つ。書き方を SSP で測ってから、要件・設計・タスクを足す（要件 10.5・10.6） | 判定の結果を使う働きなので、同じ spec で持つ。2026-12-23 に、設計の議論の後で開発者が決めた。正典に定義が無いので、推測では書かない |

設計の議論（2026-12-23）で、9.2 の例外を「そのゴーストのキャラクターの移動」に限った。どのゴーストの移動でも例外にすると、隣のゴーストが歩くだけで挨拶が途中で切れ、要件 9 の目的に反する。挨拶の間に送らなかった知らせは、9.3 のとおり挨拶の後に届く。

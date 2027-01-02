# Brief: overlap-offscreen-events

> 2026-12-19 `/kiro-discovery` で起票。`window-timed-directives` の要件の議論で、SSP 2.9.45 で正典に入った `--option=force-overlap-events` と移動中の見切れ・重なりの判定を範囲の外にした。どちらも見切れ・重なりのイベントの上に乗る物で、areka にはそのイベントがまだ無いので、イベントの本体ごと 1 本で起票した。

## Problem

- **ゴーストの作者**: キャラクターの窓が画面の外にはみ出したとき（見切れ）や、キャラクター同士の窓が重なったときに、反応するトークを書けない。正典のイベント `OnOverlap`・`OnOffscreen`・`OnOtherOverlap`・`OnOtherOffscreen` を areka は送らない。
- **移動の台本**: 正典では、`\![move]`・`\![moveasync]` が動いている間は約 100 ミリ秒ごとに見切れ・重なりを判定する。作者は応答の台本の `\![moveasync,cancel]` で、壁や相方にぶつかった所で移動を止められる。areka ではこの書き方が働かない。

## Current State

起票のときの実測（main `1bdfd4a89`）:

- 網羅台帳 `doc/ukadoc-coverage/ledger/shiori.toml` の 4 行（`OnOverlap`・`OnOffscreen` は優先度 A2、`OnOtherOverlap`・`OnOtherOffscreen` は D4）は、どれも `absent` で持ち主が無い。
- `seriko.overlap.ratio`（descript）と SERIKO の `#kasanari`・`#mikire`・`#mikirezu` は、台帳の写しが古く、行そのものが無い（`ukadoc-catalog-refresh` が写しを取り直す）。
- 時間をかけた移動・`\![moveasync,cancel]`・`--event=` と `OnMoveComplete` は `window-timed-directives` が作る（要件 1・2・14）。同 spec は `--option=force-overlap-events` を「知らないオプション」として記録する。
- **正典（ukadoc を 2026-12-19 に引いた）**:
  - `OnOverlap`: 「キャラクター（サーフェス）のウインドウが重なった時に発生」「重なり状態が変わった際に逐次通知される」。Reference0 は重なっている組（`ID-ID` をバイト値 1 で区切る）、Reference1 は前回の Reference0、Reference2 は動いているキャラクターのうち 0 か 1 に出てくる物の ID（ドラッグ・`\![set,position]`・サーフェスの切り替えなど、動いているキャラクターが関わらない変化では空）、Reference3 はその移動の `--event=` の ID（`https://ukatech.shillest.net/ukadoc-spec/list_shiori_event.html#OnOverlap`）。
  - `OnOffscreen`: 「モニタ（作業領域）外にひっかかった、あるいは出た時に発生」。Reference の形は `OnOverlap` と同じで、ID の並び（同 `#OnOffscreen`）。
  - `OnOtherOverlap`・`OnOtherOffscreen`: 上の 2 つの「グローバル版」。ほかのゴーストも含め、`Sakura名/ID` の形（同 `#OnOtherOverlap`・`#OnOtherOffscreen`）。
  - 判定の周期: 「`\![move]`・`\![moveasync]`が動いている間は、約100ミリ秒周期で判定される（動いていないときは約2秒周期）」。
  - 利用者の設定 `ghost.nomikire`・`ghost.nokasanari` で止められているときは発生しない。`--option=force-overlap-events` を付けると、その移動が動いている間だけ、動かしているゴーストに限って発生する（`#kasanari`・`#mikire` の自動再生とプロパティは設定どおり）（`#bang-moveasync.note`）。
  - `seriko.overlap.ratio`: 見切れ・重なりの判定に使う矩形の縮小率。サーフェスの実描画矩形（透明な所を除いた外形）の中心を保ち、幅と高さに同じ率を掛ける。10〜200 の整数。スコープごとに `sakura.`・`kero.`・`char*.` を前に付けられる。マウスの当たり判定には効かない（`descript_shell.html#seriko.overlap.ratio`）。

## Desired Outcome

- キャラクターの窓の見切れと、窓同士の重なりが変わるたびに、正典どおりの Reference で 4 つのイベントが届く。
- 移動の間は約 100 ミリ秒ごと、ふだんは約 2 秒ごとに判定する。移動の間の知らせには、動いているキャラクターとその `--event=` の ID が載る。
- 応答の台本の `\![moveasync,cancel]` で、ぶつかった所で移動を止められる。
- `--option=force-overlap-events` を付けた移動の間だけ、設定で止めていても、動かしているゴーストに知らせが届く。
- 判定の矩形に `seriko.overlap.ratio` が効く。

## Approach

- **1 本にまとめる**（2026-12-19 開発者の承認）。移動中の判定と `force-overlap-events` は、イベントの本体が無いと作れない。本体と分けると、同じ判定の所を 2 本の spec が触る。
- 判定の矩形は、サーフェスの絵の透明でない外形（今の配置の測りが持つ物）に縮小率を掛けた物。見切れは作業領域との比べ、重なりはキャラクターの窓同士の比べ。
- 判定は毎フレームでなく、正典の周期（ふだん約 2 秒・移動中約 100 ミリ秒）で行い、状態が変わったときだけ送る。

## Scope

- **In**: `OnOverlap`・`OnOffscreen`・`OnOtherOverlap`・`OnOtherOffscreen`（Reference0〜3）・判定の周期（ふだんと移動中）・`--option=force-overlap-events`・`seriko.overlap.ratio`（全体とスコープごと）・利用者の設定 `ghost.nomikire`・`ghost.nokasanari` を読んで止めること（値の置き場が無ければ「止めない」を既定にする）・網羅台帳の持ち主と `doc/compat-architecture.md` §8 の行・決定論の試験。
- **Out**: SERIKO の `#kasanari`・`#mikire`・`#mikirezu`（SERIKO の側＝`areka-seriko` を触る後の spec。この spec の判定の結果を使う）。設定の窓に `ghost.nomikire`・`ghost.nokasanari` の項目を出すこと（`reactor-settings-window` の後の段）。時間をかけた移動・`\![moveasync,cancel]`・`OnMoveComplete` そのもの（`window-timed-directives`）。

## Boundary Candidates

- 判定（矩形・見切れ・重なり・前回の状態との差）。
- 周期と移動中の切り替え（`window-timed-directives` の時間をかけた移動の状態を読む）。
- イベントの組み立てと送り先（自分のゴーストと、ほかのゴーストへの `Other` の 2 つ）。
- descript の `seriko.overlap.ratio` の読み取り。

## Out of Boundary

- 窓の位置の決まり（`areka-P0-move-canon`・`window-snap`）と、時間をかけた移動の式（`window-timed-directives`）は変えない。
- マウスの当たり判定は変えない（`seriko.overlap.ratio` は効かない）。

## Upstream / Downstream

- **Upstream**: `window-timed-directives`（時間をかけた移動・`\![moveasync,cancel]`・`--event=` の ID）。完了済みの `multi-ghost-runtime`（ほかのゴーストの席）。
- **Downstream**: SERIKO の `#kasanari`・`#mikire`・`#mikirezu`（起票はまだ）・設定の窓の項目・`window-snap-other-windows`（ほかのアプリの窓との見切れ `--margin=`・`--noclip` と言葉が近い。別物かを要件の段で確かめる）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `window-timed-directives`（`--option=` の読み手・移動の状態）・`window-snap-other-windows`・`ukadoc-catalog-refresh`（台帳の写しの行）・`reactor-settings-window`。

## Constraints

- 区分 C（ukadoc の拾い残し）・版に縛らない・`window-timed-directives` の後。
- 規模の見立て: M〜L（16〜24 タスク）。要件定義は Opus。
- 意味は ukadoc から輸入する。ukadoc で読めない点（重なりの判定に絵の外形を使うか窓の矩形を使うか・2 秒の周期の始まり・複数のモニタの境目）は、議題にする前に SSP の MCP で測る。SSP は同じウェーブのほかのセッションも使うので、測る前に共有のメモで知らせる。
- 失敗を黙って捨てない（読めない `seriko.overlap.ratio` は記録に出す）。
- 毎フレームの判定はしない（周期と、変わったときだけ送る）。

## 要件の段で決めること（議題の候補）

1. 重なりの判定に使う矩形（絵の透明でない外形 × 縮小率か、窓の矩形か）と、50 ピクセル未満のときに「アニメーションを含めた外形」を使う正典の決まりの読み方。
2. 見切れの「ひっかかった」と「出た」の違いを 1 つの状態として扱うか。
3. `OnOtherOverlap`・`OnOtherOffscreen` を、同じ areka の中のほかのゴーストの分だけにするか（SSP の外の別のベースウェアは数えない）。
4. 交代モードで隠れているゴーストの窓を判定に入れるか。
5. `ghost.nomikire`・`ghost.nokasanari` の値の置き場（設定の窓が出来るまでの既定）。

## 2026-12-22 の申し送り

- `OnMinuteChange`・`OnHourTimeSignal` を送る `minute-hour-events` が起票された。どちらも Reference1（見切れ）・Reference2（重なり）を持つ。先に着地していたら、`OnSecondChange` と一緒に実際の値を入れるかを要件の段で決める。

## 申し送り（`talk-flow-tags` より・2026-12-24）

- `talk-flow-tags` が先に着地していたら、`settle_until` が終わらせた移動も、ほかと同じ `EndedMoves` の道に載せる。`\4`・`\5` は一瞬で終わるので、`in_motion` に数えない。
- 出どころ: `talk-flow-tags/design.md`「ほかの spec との合わせ方」。

## 申し送り（`element-keyframe-motion` より・2027-01-02）

- 見切れと重なりは、キーフレームで動く前の絵の場所で判定すると決めてある（`doc/compat-architecture.md` §8「キーフレームの動き」）。イベントがまだ無いので、動くシェルでの判定は確かめていない。この spec で、動く絵の在るシェルのテストを足す。

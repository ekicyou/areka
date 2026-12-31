# Brief: tasktray-minimize

> **windows-reactor 待ち**（2026-10-15 `/kiro-discovery`「版の段」）: 着手しない。開発者「タスクトレイと設定画面は、windows-reactor のアプリ化仕様が下りてくるのを待とうと思っています。WinUI3 で設定系・タスクトレイ系を任せられれば、テーマ対応などが何も考えずにできるので。現状のままヘタに設定を進めようとすると問題が出ると思っている」。下の内容は起票のときのもの＝windows-reactor の形が決まってから要件の段で読み直す。アイコンの絵と exe への埋め込み（`app-icon`）は待たずに v0.0.3 で進める。

> 2026-10-10 `/kiro-discovery`（開発者「タスクトレイの土台仕様を起票したうえで、上流の ukadoc 項目を後続仕様にせよ」）で起票した。土台は `tasktray-icon`。正典は ukadoc MCP で確かめた。着手時に引き直す。
>
> **起票の経緯**: 開発者が名指しした ukadoc の項目のうち、`icon.minimize,ファイル名` と `alwaystrayiconvisiblebutton.caption` は、アイコン化（最小化）が無いと使いどころが無い。アイコン化そのもの（タグ・2 つのイベント・メニューの項目）も網羅台帳で持ち主なしだったので、まとめて 1 本にした。範囲が広いと見たら、要件の段で切る。

## Problem

areka にはアイコン化（最小化）が無い。キャラクターを一時的に画面から片付けたい利用者は、終了するしかない。台本の `\![set,windowstate,minimize]` は黙って消え、`OnWindowStateMinimize`・`OnWindowStateRestore` は 1 度も呼ばれない。最小化のときのアイコン（`icon.minimize`）と、メニューの「アイコン化」「常にトレイアイコンを表示」の文言（`hidebutton.caption`・`alwaystrayiconvisiblebutton.caption`）も使われない。

## Current State

- 正典（要旨）:
  - `\![set,windowstate,minimize]`: 最小化する（ukadoc「さくらスクリプト」）。
  - `OnWindowStateMinimize`: 最小化が指示されたときに起きる。Reference0（SSP だけ）＝理由。`system`（OS からの強いられた最小化）・`script`（台本から）・`sakuraapi`・`user`（メニューの操作）。
  - `OnWindowStateRestore`: 最小化が解かれたときに起きる。Reference0 は同じ。
  - descript の `icon.minimize,ファイル名`: そのゴーストの最小化したときのアイコン。無ければ `icon` と同じ。SSP 2.9.40 から動く画像も指せ、動き方は `icon.minimize.interval`（`icon.interval` と同じ語）で決める＝動かす仕組みは `tasktray-icon-animation` が持つ。
  - 最小化の間の既定の文言は「SSP[Minimize]/[起動中のゴースト名]」（ukadoc の `\![set,tasktrayicon]` の `--reset` の説明）。
  - リソース `hidebutton.caption`＝「アイコン化」の名称。`alwaystrayiconvisiblebutton.caption`＝「常にトレイアイコンを表示」の名称（ukadoc「SHIORI Resource」）。
  - SSP のヘルプ「右クリックメニュー」の「アイコン化」: ゴーストを最小化する。戻すには、タスクトレイのアイコンをダブルクリックする。
  - ukadoc「SHIORI/3.0」の `Status [SSP拡張]`: 最小化の間は `minimizing` が付く。
  - 周りの項目: `\![raiseother]`・`\![notifyother]` は、相手が最小化の間は `minimized` で失敗する。全画面のアプリによる最小化は `OnFullScreenAppMinimize`・`OnFullScreenAppRestore` が上書きする。簡易ユーザー切り替えでも `OnWindowStateMinimize` が起きる。
- 網羅台帳（`doc/ukadoc-coverage/ledger/`）: `\![set,windowstate,minimize]`・`OnWindowStateMinimize`・`OnWindowStateRestore`・`icon.minimize,ファイル名` は `absent`・持ち主なし。`hidebutton.caption`・`alwaystrayiconvisiblebutton.caption` は語彙の登記だけ・持ち主なし。`assets.toml` の `icon.minimize` の行は「最小化の経路も通知領域の画面も無い」と書いている。
- areka のコード:
  - 最小化の状態は無い。窓を隠す・戻す呼び出しも無い（OS の `ShowWindow` を呼ぶのは、窓を作るときの表示だけ）。`\![set,windowstate,…]` の受け口は無い（`crates/areka/src/emo2_boot/consumer_ledger.rs` が「担当なし」の例に挙げている）。
  - キャラクターの窓はタスクバーにボタンを出さない窓（`WS_EX_TOOLWINDOW`・`crates/areka/src/placement/spawn.rs`）。OS の「最小化」の操作の対象にならない。
  - 「アイコン化」の枠は無い（枠は `crates/areka/src/menu/mod.rs` の `Frame`、並びは `menu/layout.rs` の `SECTIONS`）。
  - 通知領域のアイコンとダブルクリックの受け口は、土台（`tasktray-icon`）が持つ。アイコンのファイルの読み込みも `tasktray-icon` が持つ。
- BTS の台帳（`areka-P0-ssp-bts-salvage` の `bts-ledger.md`）: 最小化の間の動きに触れる要望がある（`ValueNotify` の束＝最小化の間でも台本を動かしたい。BTS 0000286・0000332）。

## Desired Outcome

- メニューの「アイコン化」か、台本の `\![set,windowstate,minimize]` で、キャラクターとバルーンが画面から消える。通知領域のアイコンは残る。
- 通知領域のアイコンのダブルクリックで、元の位置と重なり順に戻る。
- 消える前に `OnWindowStateMinimize`、戻ったときに `OnWindowStateRestore` が SHIORI に届く。
- アイコン化の間、通知領域のアイコンは `icon.minimize` の絵になる（無ければ `icon`、それも無ければ標準アイコン）。
- メニューの「アイコン化」の文言は、ゴーストが `hidebutton.caption` で決められる。
- 網羅台帳の該当の行が実物と合う。

## Approach

「アイコン化している」という状態をアプリに 1 つ持ち、入るときにゴーストの窓を隠し、出るときに戻す。入り口は 3 つ（メニューの項目・台本のタグ・通知領域のダブルクリックで戻す）で、どれも同じ 1 つの切り替えを通す。OS の最小化（アイコンの形に畳む）は使わない＝キャラクターの窓はタスクバーに居ないので、隠すだけにする。

## 議題（要件の段で決める）

1. **アイコン化の間、ゴーストは喋るのか・時計は進むのか**。SSP は「設定で喋らせることが可能」で、既定は黙る。areka は「マスコットは利用者の状況お構いなしに喋るもの」が方針だが、アイコン化は利用者が片付けた状態である。話の再生・`OnSecondChange` などの定期のイベント・SERIKO のアニメーション・描画をどこまで止めるか。
2. **アイコン化の最中に話していた台本**をどうするか（中断する・最後まで流してから隠す）。
3. **「常にトレイアイコンを表示」の項目を作るか**。areka の土台は、アイコンを常に出す。項目を作らないなら、`alwaystrayiconvisiblebutton.caption` は「対応しない」と理由を書く。
4. **Reference0 の理由**のうち、areka で起こり得るのはどれか（`user`・`script`。`system` と `sakuraapi` は経路が無い見込み）。
5. **アイコン化のまま終了したとき、次の起動**でどうするか（戻して起動する・アイコン化のまま起動する）。
6. **ゴーストの切替・インストールの投げ込み・外からの台本（SSTP・MCP）**が、アイコン化の間に来たときの動き。
7. **`Status` の `minimizing`** をこの spec で足すか。
8. **範囲の切り方**。上の議題で膨らむなら、「状態と 3 つの入り口」と「アイコン・文言・Status」に分ける。

## Scope

- **In**: アイコン化の状態と切り替え／メニューの「アイコン化」の枠と `hidebutton.caption`／`\![set,windowstate,minimize]` の受け口／通知領域のダブルクリックで戻す／`OnWindowStateMinimize`・`OnWindowStateRestore` の送出／`icon.minimize,ファイル名`／議題 3 の結論（`alwaystrayiconvisiblebutton.caption`）／網羅台帳の該当の行／決定論テストと実機の確かめ。
- **Out**: 土台と `.ico` の読み込み（前提の 2 本）／`\![set,windowstate,stayontop]`・`\![set,windowstate,!stayontop]`／`OnFullScreenAppMinimize`・`OnFullScreenAppRestore`（全画面のアプリを見て自動で最小化する働き）／簡易ユーザー切り替えの `OnSessionDisconnect`・`OnSessionReconnect`／`\![raiseother]`・`\![notifyother]` の `minimized` での失敗（多重ゴーストが前提）／キーボードのショートカット／`ValueNotify`。

## Boundary Candidates

- アイコン化の状態と、窓を隠す・戻す働き（areka の配置の層と wintf の窓の表示）。
- 3 つの入り口（メニューの枠・`\!` の受け口・通知領域のダブルクリック）。
- kanade のイベント（`schedule/events.rs` の表と組み立て）と、アイコン化の間の話と定期のイベントの扱い。
- アイコンの切り替え（`icon.minimize`）。

## Out of Boundary

- 通知領域の部品（土台）。
- キャラクターとバルーンの位置・重なり順の決め方（戻すときに今の決め方をそのまま使う）。

## Upstream / Downstream

- **Upstream**: `tasktray-icon`（戻す入り口）・`tasktray-ghost-icon`（`.ico` の読み込みと絵の差し替え）。
- **Downstream**: roadmap の予約「多重ゴースト」（最小化の相手への `\![raiseother]` の失敗）。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `menu/` を触る `popup-menu-residue`。kanade の列で `schedule/events.rs` に触る spec と直列。重なり順を触る spec（`\![set,zorder,…]` の周り）。`mcp-get-status` が返す状態（`Status` に `minimizing` を足すなら揃える）。

## Constraints

- 窓を隠して戻すとき、位置・重なり順・拡大率への追従を崩さない。戻した直後の 1 フレームに古い絵や空の窓を見せない（1 フレーム遅らせる解は取らない）。
- アイコン化の間に溜まった時間の扱いは「時刻は正確に扱う」に従う（止めた分を飛ばすのか、過ぎた分だけ進めるのかを要件で決めて書く）。
- 黙って壊れる経路を残さない。
- 実機の確かめは、画面のロックを外した机で行う。


> **2026-12-22 申し送り**: メニューの並び・見出し・アイコンは `popup-menu-redesign`（v0.4.0）が決める。この spec はその着地の後に始め、触る所を新しい並びで測り直す。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- メニューに足す項目は、`popup-menu-redesign` が決めた行の高さと余白をそのまま使う。この項目だけの余白や高さを作らない。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）
- **前提の変化**: 冒頭の「windows-reactor 待ち・着手しない」は終わった。通知領域は `areka-reactor` が持ち、アイコンはゴーストの席ごとに 1 つ在る。左クリックの知らせ `IconActivated` は今、そのゴーストを手前に出す。
- **受け手**: 完了 `stay-on-top-directives` が `\![set,windowstate,…]` の受け手を作った（`crates/areka-runtime/src/window_state_cue.rs`）。`minimize` は同じ受け手の第 2 引数に足し、受け手を 2 つ作らない。`minimize` は今、読めない値として記録される。戻すときは、常に手前の状態も戻す。
- **足す議題**: アイコン化の単位（ゴーストごとか、全部まとめてか。推し＝ゴーストごと。正典の「ゴーストを最小化する」と席ごとのアイコンに合う）。戻す操作（推し＝1 回のクリックでも戻す）。議題 1 の推しは「隠すだけで、話も時計も止めない」（止めて再開する時刻の決まりを作らずに済む）。
- **触るファイル**: 上の受け手・`crates/areka/src/menu/`（枠を 1 つ）・`crates/areka/src/reactor/{seat_icons.rs, icon_actions.rs}`・窓を隠す口（wintf。本番の `ShowWindow` は窓を作るときの表示だけ）・kanade の `schedule/events.rs`（1,000 行ちょうど＝組み立ては新しいファイルへ）・網羅台帳。
- **先に要るもの**: `popup-menu-redesign`（枠の並び・見出し・アイコン）・`tasktray-ghost-icon`（台本で差し替えた絵と、`icon.minimize` のどちらを出すかの決まり）。
- **ファイルの重なり**: `tasktray-ghost-icon`・`tasktray-balloon`・`tasktray-icon-animation`・`menu/` に枠を足す spec。
- **規模**: 10〜15。**優先度の区分**: A。
- **要件定義のモデル**: Opus。議題 1 で「話と時計を止めて、後で再開する」を選んだときだけ、設計を Fable にする（止める・再開する時刻の約束に先例が無い）。
- **古くなった記述**: Current State の「枠は 7 つ」「`\![set,windowstate,…]` の受け口は無い」、Scope の Out の `stayontop`（担当は着地済み）。

## 申し送り（popup-menu-redesign より・2026-12-23 着地）

- 並び・まとめの見出し・区切り線は `crates/areka/src/menu/layout.rs` の `SECTIONS` だけが決める。`Frame::ORDER` は無くなり、枠の一覧は `Frame::ALL` になった。枠を足すときは `Frame::ALL` と、`layout.rs` のちょうど 1 か所に書く。
- 固定の項目のアイコンは `menu/icons.rs` が持つ。枠を足すとアイコンの行も要る。
- 詳細は `completed/popup-menu-redesign/design.md` の「Revalidation Triggers」。

## 申し送り（`surface-restore-event` より・2026-12-24）

- 利用者の最小化は、`surface-restore-event` のパッシブモードの間だけ断る。台本の `\![set,windowstate,minimize]` は止めない。
- 後に着地した側がつなぐ。つなぐときは `UserOperation` に「最小化」を足し、利用者の最小化の入口で `refuse` を呼ぶ。
- 出どころ: `surface-restore-event/design.md`「ほかの spec との順」の表「相手の設計へ書き足す文」。

## 申し送り（`link-context-copy` より・2027-01-01）

- `crates/areka/src/menu/win32.rs` に、メニューを閉じた後に前面を元の窓へ戻す `show_and_return_foreground` が在る。使うのはリンクのコピーのメニューだけで、アイコンから開くメニューは今までどおり戻さない。設計の「`iconify_by_user` の後に `release_foreground` を呼ぶ」の前提は変わらない。
- `win32::show` は、何も選ばれずに閉じたとき、閉じた左押下をキューから取り除く。アイコンから開くメニューにも効く。
- `menu/trigger.rs` の `MenuOrigin` に `Link` が増え、`MenuPlan::action` が返す枠は `Option<Frame>` になった。

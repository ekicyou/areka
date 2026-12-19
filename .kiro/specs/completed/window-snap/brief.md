# Brief: window-snap

> **夢の段・覚書**（2026-10-15 `/kiro-discovery`）。開発者の指示は「夢仕様だけど起票お願い」。形は決めていない。下の「推す形」と「議題」は、着手のときの要件の段で覆してよい。
>
> 出どころ（2026-10-15 開発者・要約）: マスコットがデスクトップの床やほかのアプリの窓に吸着（スナップ）する「スナップ API」を足したい。挙動はシェルの定義（YAML などの宣言的な定義）だけで書けるようにする。マスコットが環境のどこに吸着しているか（環境との関係）を本体の側で抽象化し、シェルへ「コンテキスト」として渡す。シェルは座標を計算せず、コンテキストを見てアニメーションと挙動を切り替える。
>
> - 基本のコンテキスト: 床（作業領域の下端）に立つ／座る・窓の上に立つ／座る・窓の下にぶら下がる・縦の壁（窓の端・画面の端）にへばりつく／登る・壁や窓の陰から顔だけ出す。
> - 将来の考慮: 利用者がドラッグで掴んでいる間・吸着先の窓が動く間のしがみつき（慣性・踏ん張り）・吸着先の窓が閉じた／最小化したときの解除と自由落下・複数のマスコットの衝突と積み重なり（塔）。
> - ECS の像: 吸着先の窓（HWND）を見張って特定する仕組み／シェルの定義の制約（Anchor・Offset）から位置を毎フレーム決める仕組み／吸着の状態に応じて重力などの物理を入り切り・値を変える仕組み。

## Problem

- 今の areka のマスコットは、作業領域の端（既定は下端＝タスクバーの上）にしか居場所が無い。ほかのアプリの窓の上に乗る・ぶら下がる・陰から覗く、といった「デスクトップに住んでいる」感じを作る手段が無い。
- 正典（ukadoc）の吸着は `alignmenttodesktop`（`top`・`bottom`・`left`・`right`・`free`）だけで、相手はデスクトップの端に限られる。ほかの窓は相手にならない。
- シェルの作者が「どこに居るか」で絵や動きを替えたくても、今は台本（SHIORI）が座標を問い合わせて自分で計算するしかない。シェルの定義だけで書く道が無い。

## Current State（main `574bf0a6`・起票時の実測）

### ukadoc（正典）に在るもの

- **デスクトップの端への吸着**: descript の `seriko.alignmenttodesktop`（ゴースト側・シェル側・`sakura.`／`kero.`／`char*.` のスコープ別・優先は「ゴースト全体＜ゴーストのスコープ別＜シェル全体＜シェルのスコープ別」・既定 `bottom`）と台本の `\![set,alignmenttodesktop,方向]`（`top`・`bottom`・`left`・`right`・`free`・`default`）。上下に吸着すると上下へのドラッグができなくなり、左右も同様。
- **窓どうしをくっつける**: `\![set,sticky-window,スコープID,…]`・`\![reset,sticky-window]`・descript の `seriko.sticky-window`・プロパティ `currentghost.seriko.sticky-window`（2.8.78）。ドラッグ中と `move` の実行中に、組にした窓が一緒に動く。
- **基準つきの移動**: `\![move]`／`\![moveasync]` の `--base`（`screen` ほか）・`--base-offset`・`--move-offset`（`left.bottom` のような 9 点）・`--time`。
- **ドラッグのイベント**: `OnMouseDragStart`／`OnMouseDragEnd`。
- **無いもの**: ほかのアプリの窓を相手にする吸着・状態（どこに居るか）をシェルへ渡す仕組み・重力や慣性。

### areka の今

- **吸着の芯は在る**。`crates/areka/src/placement/resolver.rs` の `enum Anchor { Top, Bottom, Left, Right, Free }` が `seriko.alignmenttodesktop` の 4 段の優先（`placement/config.rs`）から決まり、部品 `Anchored(Anchor)`（`placement/follow/anchor.rs`）として窓に付く。`project_anchor` が窓を吸着の辺へ映し直し、ドラッグ（`follow/drag_follow.rs`）・大きさの変化・吸着の変更（`follow/window_move.rs` の `anchor_changed_system`）のたびに当て直す。**相手はどれも作業領域の辺**。
- **作業領域はモニタごと・毎フレーム**。`wintf/src/ecs/window/monitor.rs` の `Monitor.work_area`（`rcWork`）を、`follow/work_area.rs` の `MonitorSnapshot` が毎フレーム作り直し、窓の居るモニタの作業領域を引く。DPI の切替は `placement/dpi_sync.rs`・`placement/chain_realign.rs`。
- **ドラッグは在る**。wintf の `ecs/drag/`（5px のしきい値・追跡・終わりの検出）と areka の `follow/drag_follow.rs`。`OnMouseDragStart`／`OnMouseDragEnd` は送っている（`areka-kanade/src/schedule/events.rs`）。
- **ほかのアプリの窓を見張るコードは無い**。`EnumWindows`・`SetWinEventHook` はどこにも無い。wintf の `api.rs` に上下の窓を引く `get_window_above/below`・`get_foreground_window`（読むだけ）が在るだけ。
- **物理は無い**。重力・速さ・慣性の部品は無い（ポインタの速さの型 `CursorVelocity` は見直しで消した。要るときはドラッグの知らせの位置から求める）。
- **時間をかける移動も動いていない**。`\![move]` は時間を読むが最終位置へ即時に置く（持ち主は `sakura-time-directives` だが範囲から外した D 群）。`\![moveasync]`・`\![set,alignmenttodesktop]`・`\![set,sticky-window]`・`\4`・`\5` は網羅台帳で absent。
- **3 人目からの窓は無い**（`emo2_boot/mod.rs` の `derive_scopes()` が 0 と 1 だけ・持ち主は `extra-character-windows`）。ほかのゴーストを同時に出す仕組み（多重ゴースト）は roadmap の「予約」。
- **シェルの定義は ukadoc のテキスト形式だけ**（`areka-parsers/src/shell/` が surfaces.txt、`kv/` が descript）。YAML のシェルの定義は無い（`dola-yaml-backend` は dola の任意機能の YAML の依存を外す話で、シェルの定義とは無関係）。
- **起票時に見つけた台帳の古い行**（2026-10-23 に改めた）: 起票のときは、網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` が descript の `seriko.alignmenttodesktop` の行（8 行）を `status = "absent"`・持ち主なしと書いていた。完了 `window-link-directives` が 8 行を今の実装に合わせて `status = "degraded"`・持ち主なしに改めた（`bottom` と `free` は正典どおり・`top`／`left`／`right` は起動の位置だけが下として解かれる）＝もう古くない。残る崩れは下の件 1。

## Desired Outcome

- シェルの作者が、シェルの定義に「吸着の先ごとの絵や動き」を書くだけで、マスコットが床・窓の上・窓の下・壁・窓の陰に居るときの姿を出し分けられる（座標の計算を書かない）。
- 本体が「今どこに、何に、どう吸着しているか」を 1 つの語彙（コンテキスト）で持ち、シェルと台本の両方が同じ語彙で読める。
- 吸着の先の窓が動けば付いて行き、閉じる・最小化する・別の仮想デスクトップへ消えるときは、決まった落ち方（自由落下で床へ）に移る。
- 書かなければ今までどおり（`alignmenttodesktop` の正典どおり）。SSP で同じシェルを読んでも壊れない。

## Approach

**推す形**（覚書・要件の段で覆してよい）: 今ある `Anchor`（`alignmenttodesktop`）を「吸着の相手」と「吸着の仕方」の 2 つに分けて一般化し、相手に「ほかの窓」を足す。小さい順に段を踏み、着手のとき最初の 1〜2 段だけを本 spec の範囲に切る（後ろの段は先に起票しない）。

1. **コンテキストの語彙と渡し方（相手はデスクトップだけ）**: 今の `Anchor` の上に「床に居る（下端）・天井（上端）・左右の壁」をコンテキストとして名付け、シェルと台本へ渡す。渡し方は議題 2。ここだけで「画面の端を登る」「天井にぶら下がる」が書ける。
2. **ほかの窓を見張る**: OS の受け口（`SetWinEventHook` の `WINEVENT_OUTOFCONTEXT` で、窓の移動・大きさ・最小化・破棄・前後の入れ替え・隠れ〔cloak〕を受ける）で吸着の先の窓を追う。窓の見た目の枠は `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)` で取る（Windows 10/11 の窓は `GetWindowRect` の外側に見えないリサイズの縁がある＝そのまま乗ると数ピクセル浮く）。吸着の先を決めるのはドラッグを離したとき（下に在る窓の上の辺へ乗る）を推す。
3. **窓に吸着する**: 窓の上に立つ・下にぶら下がる・左右の辺にへばりつく。吸着の先が動けば同じフレームで付いて行く（1 フレーム遅らせない）。閉じる・最小化・隠れたら解除して床へ。
4. **落ちる・投げる**（物理）: 自由落下・投げたときの慣性・着地。値は「始まりからの経過時間」の純粋な関数で決める（時刻を注入して決定論で検査できる形）。時間をかける移動の土台（`\![move]` の時間・`\![moveasync]`）と式（`element-animation-easing` の語彙）を分け合う。
5. **窓の陰から覗く**: 自分の窓を吸着の先の窓の 1 つ後ろへ置き（重なりの順）、体の一部だけが見える位置へ寄せる。今の重なりの順の仕組み（`zorder_chain*`）と、ほかのアプリの窓との前後の決まりが議題。
6. **積み重なり**: 複数のマスコット（同じゴーストのスコープどうし・ほかのゴースト）の上に乗る。正典の `sticky-window` と同じ「組で動く」に乗せられるか。3 人目からの窓（`extra-character-windows`）と多重ゴースト（予約）が先。

**採らない方向（起票時）**:

- 物理エンジンのクレートを入れる（剛体の衝突の計算までは要らない・落下と着地は数式で足りる・決定論の検査と「時刻は正確に扱う」原則に合わせる）。
- ほかのアプリの窓を動かす・閉じる（マスコットが相手の窓を押す・投げる遊びは範囲外＝利用者の窓に手を出さない）。
- 吸着の先の窓をポーリングで見張る（OS の通知で受ける・待機中の負荷を増やさない）。
- 窓の中身（ほかのアプリの描いた絵）を読む・写す。

## Scope

- **In**（夢・着手のときに切る）: コンテキストの語彙と状態の持ち方／シェルと台本への渡し方／ほかの窓の見張り／窓への吸着と解除／落下と着地／覗き／網羅台帳と対応表（`doc/COMPAT_ARCHITECTURE.md`）への areka 独自の書き方の登記。
- **Out**: `\![set,alignmenttodesktop]`・`\![set,sticky-window]` の正典どおりの実装そのもの（本 spec が土台として引き取るかは議題 1）／3 人目からの窓（`extra-character-windows`）／多重ゴースト（予約）／最小化（`tasktray-minimize`）／ほかのアプリの窓を動かすこと／設定画面。

## Boundary Candidates

- コンテキストの語彙と状態（純粋なデータ・どの部品が持つか）。
- シェルの定義の読み手（吸着の先ごとの絵と動きの書き方・`areka-parsers` の `shell/` か `kv/`）。
- コンテキストをシェル（SERIKO・サーフェスの切替）と台本（イベント・プロパティ）へ渡す口。
- ほかの窓の見張り（wintf の OS の受け口・見張る窓を絞る）。
- 吸着の位置の決め方（今の `project_anchor` の一般化・`placement/follow/`）。
- 落下と着地（時刻 → 位置の純粋な関数）。
- 重なりの順（覗き・積み重なり・`zorder_chain*`）。

## Out of Boundary

- ukadoc の語の意味を変えること（書かなければ `alignmenttodesktop` の正典どおり）。
- SSP の動きの実測を写すこと（意味は ukadoc から取る・areka 独自の所は対応表に記録する）。
- ほかのアプリの窓の位置・中身への書き込み。

## Upstream / Downstream

- **Upstream**: `placement/`（`Anchor`・`Anchored`・`project_anchor`・`MonitorSnapshot`・DPI の同期）／wintf の `ecs/drag/`・`ecs/window/monitor.rs`・`zorder_chain*`／`OnMouseDragStart`／`OnMouseDragEnd`（kanade）／時間をかける移動の土台（`sakura-time-directives` から戻した D 群）／`element-animation-easing`（落ち方・着地の形）。
- **Downstream**: 多重ゴースト（予約）の積み重なり・ゴーストどうしの掛け合い／`extra-character-windows` の 3 人目からの吸着。

## Existing Spec Touchpoints

- **Extends**: なし（新しい spec）。
- **Adjacent**:
  - `extra-character-windows` — スコープ 2 からの窓・`placement/` と `input_events/` を分け合う。
  - `dpi-realign-remembered-chain` — DPI の切替の後に並べ直す所（`chain_realign.rs`）を分け合う。
  - `zorder-property`・`zorder-chain-residue` — 重なりの順と `sticky-window` のプロパティ。
  - `tasktray-minimize` — `\![set,windowstate,minimize]` と最小化のイベント（自分の窓の最小化・吸着の解除と関わる）。
  - `surfaces-basepos` — `\![move]` の座標の式（`move_cue.rs`）を分け合う。
  - `element-animation-easing` — 時間をかける指令の土台の持ち主の議題が同じ（議題 1 は両 spec で一緒に決める）。
  - `collisionex-regions` — ドラッグのイベントの当たり判定の識別子。

## Constraints

- **時刻は正確に扱う**（設計の大原則）: 落下・付いて行く動きは経過時間の純粋な関数。1 フレーム遅らせる作りは採らない（吸着の先が動いたフレームに付いて行く）。
- **決定論のテスト**: 時刻とほかの窓の位置を注入して検査できる形（偽の境界で x64 のまま）。
- **OS の受け口を最大限使う**（開発者の方針）: 窓の見張りは WinEvent、見た目の枠は DWM、隠れは `DWMWA_CLOAKED`。
- **負荷**: `EVENT_OBJECT_LOCATIONCHANGE` は文字のカーソルやポインタでも大量に届く＝窓（`OBJID_WINDOW`）と見張る窓だけに絞る。待機中の CPU（`tick-gate-adoption` の見込み）と相談する。
- **権限の境界**: 管理者で動くアプリの窓の通知を受けられるか、乗れるか（UIPI）は着手のときに確かめる（`elevated-drop-filter` と同じ種類の線）。
- **正典を壊さない**: 書かなければ今までどおり。SSP が読める書き方（知らないキーを SSP がどう扱うかは ukadoc で確かめる・実測の写しはしない）。
- **名付けの流儀**: 定義ファイルは ukadoc の用語で名付ける（「surface*ブレス」「element定義」の型）。

## 議題（着手のときに開発者へ・答えで作業が変わるもの）

1. **土台の持ち主**: 正典の `\![set,alignmenttodesktop]`・`\![set,sticky-window]`・時間をかける `\![move]`／`\![moveasync]` はどれも未実装。本 spec が正典どおりの実装ごと引き取るか、先に別の spec（網羅台帳が「窓の配置と重なり」としてまとめる候補に挙げている）を立てて本 spec はその上に乗るか。
2. **コンテキストの渡し方**: ⑴ シェルの定義に「コンテキストごとのサーフェス／アニメーション」を書く（台本は要らない・シェルの作者だけで済む）⑵ SHIORI へイベントで知らせて台本が切り替える ⑶ プロパティ（`currentghost.scope(ID).…`）で読めるようにする。⑴ を主に、⑶ を添えるのを推す（⑵ は新しいイベントを作ることになる）。
3. **シェルの定義の形**: 開発者の言う「YAML 等による宣言的定義」を、新しい YAML のファイルにするか、ukadoc の descript／surfaces.txt に areka 独自のキー（ブレス）を足すか。YAML にするなら読み手の依存を選ぶ（`serde_yaml` は勧告 `RUSTSEC-2024-0449` で `dola-yaml-backend` が外そうとしている）。
4. **吸着の先の選び方**: ドラッグを離した所の下の窓だけか、マスコットが自分で歩いて乗り移るか（自分で動くなら「どの窓へ行くか」を誰が決めるか＝本体か台本か）。
5. **どの窓を相手にするか**: 最大化した窓・全画面のアプリ・ツールの窓・タスクバー・ほかの areka のマスコットの扱い。
6. **覗きの重なり**: 自分の窓をほかのアプリの窓の後ろへ置くと、そのアプリが前へ出たとき・利用者が別の窓を触ったときにどうなるか（隠れたままにするか、床へ戻すか）。
7. **複数のモニタ**: 窓がモニタをまたぐとき・吸着の先が別のモニタへ移ったとき。

## 追記（2026-10-23 `areka-P0-window-link-directives` の完了の棚卸）

- **件 1: descript の `seriko.alignmenttodesktop` の `top`／`left`／`right` が、起動の位置と作業領域の変化で正典どおりに効かない**（区分 C＝ukadoc の拾い残し）。
  - 正典（ukadoc・2026-10-23 に MCP で引き直した）: descript の `seriko.alignmenttodesktop` は「全体のサーフェスのデフォルト※表示位置情報」（既定 `bottom`）。値は台本の `\![set,alignmenttodesktop,方向]` と同じく `top`（上部に吸着）・`bottom`（下部に吸着）・`left`（左部に吸着）・`right`（右部に吸着）・`free`（吸着なし）。
  - areka の今: 吸着の向きとしては効く（ドラッグの縛り・窓の大きさの変化・`\![move]` で辺へ沿わせる）。ただし起動で窓を最初に置く位置は `top`／`left`／`right` でも下として解き、警告の記録を残す（`crates/areka/src/placement/resolver.rs` の `resolve_placement`・`placement/config.rs` の `Alignment::Seam`）。作業領域が変わったとき（タスクバーの移動など）に辺へ沿わせ直すのも下端に吸着した窓だけ（`crates/areka/src/emo2_boot/frame/work_area_sync.rs` の `resnap_for_work_area_change`）。網羅台帳 `assets.toml` の 8 行は `degraded`・持ち主なし。
  - 直す形: 起動の位置を 4 つの辺それぞれで解き、作業領域が変わったときも 4 つの辺で沿わせ直す。網羅台帳の 8 行を `implemented` にし、持ち主を書く。
  - 起票の理由: 触る場所（吸着の向き `Anchor` と、作業領域に沿わせる所）が本 spec の「推す形」の 1 段目の土台と同じで、議題 1（土台の持ち主）の答えに含まれる。夢の段のまま待たせたくないときは、着手のときに本 spec の最初の段として切り出す（要件の段で決める）。
  - 接する spec: `window-work-area-clamp`（起動の並べ直しと記憶から戻す所を作業領域へ寄せる・`resolver.rs` の近く）。
  - **2026-11-14 追記（`audit-placement-core` の要件の討議・議題 1）**: 件 1 のうち「起動で窓を最初に置く位置を 4 つの辺それぞれで解く」は、`audit-placement-core` が指摘 1 として直す（今は `crates/areka-placement/src/resolver.rs` の `resolve_placement`。並べ直し〔`reset_pos.rs`〕でも同じく下端に置かれ、記憶から戻す所や `project_anchor` が上端へ直すので経路ごとに位置が割れる・正典どおりの値にも呼ぶたびに警告が出る、を audit で見つけた）。この件に残るのは「作業領域が変わったときに 4 つの辺で沿わせ直す」（本体の `runtime` の側）と、網羅台帳の 8 行を `implemented` にして持ち主を書くこと。`audit-placement-core` の着地のときに、この行の数え方を見直す。
  - **2026-11-14 追記（`audit-placement-core` の実装・指摘 1）**: 最初の位置（`resolve_placement`）は `audit-placement-core` で 4 つの辺で解く形に直した（`top` は上端・`left`／`right` はその辺に下から上へ連ねる・正典の値では警告を出さない）。作業領域が変わったときに辺へ沿わせ直す所はこの件に残る（網羅台帳の 8 行は `degraded` のまま）。
- 本文 Current State の「`\![set,alignmenttodesktop]`・`\![set,sticky-window]`・… は網羅台帳で absent」は古い。完了 `window-link-directives`（2026-10-23）がこの 2 つを実装した（網羅台帳 `sakura-script.toml` は `implemented`）。本文 議題 1 の「どれも未実装」も、残るのは時間をかける `\![move]`／`\![moveasync]` だけ。

## 正典のお座り

- **版**: v0.4.0・区分 A。
- **正典**（ukadoc MCP で引いた）: SSP 2.9.33 で `\![set,alignmenttodesktop,osuwari,オプション,…]` が入った。ukadoc の説明は「ゴーストのウインドウを、他のウインドウの隅や縁に『座らせる』『貼り付ける』『ぶら下げる』」（`list_sakura_script` の「`\![set,alignmenttodesktop,osuwari]`について」・ukiya 氏の SAORI「Osuwari.dll」と同じ処理の内蔵）。本文 Problem の「正典の吸着は…相手はデスクトップの端に限られる」と Current State の「無いもの: ほかのアプリの窓を相手にする吸着」は古い。
  - 台本: `\![set,alignmenttodesktop,osuwari,…]`。オプション＝`--target=`（`active` 前面の窓・`fix` 画面に固定・`@文字列` 題名・`#数値` 窓の番号）・`--origin=`／`--target-origin=`（2.9.34・`左右.上下` の点や `tl` などの 2 文字・`base`・`osuwari`）・`--x=`／`--y=`・`--interval=`（既定 100 ミリ秒）・`--xmove`／`--ymove`（動かせる範囲の中の比率で覚える）・`--noclip`・`--area=`・`--side=`・`--margin=`（座れないとき・見切れのときの基準の矩形）・`--zorder=`（`front`／`back`＝対象のすぐ奥から覗く）。
  - descript: ゴースト・シェルの `seriko.alignmenttodesktop`（`sakura.`・`kero.`・`char*.` つきも）の値に `osuwari,--…` を書ける（起動とシェルの切替で追尾を始める・`default` で descript の設定へ戻す・読めないオプションはエラーログに警告して無視）。
  - surfaces.txt: surface*ブレスの `point.osuwaripos.x`／`.y`（2.9.34・既定は `point.basepos.x`／`.y` と同じ）。
  - 座れない窓（最小化・非表示・別の仮想デスクトップ・所有された窓・SSP 自身・`--target=active` のときのシェルの窓）・見た目の枠で測る（見えない枠を含まない）・座っている間の位置は立ち位置として保存しない・sticky-window の子には効かない・`\0` と `\1` は別に指定できる、なども正典に書かれている。
  - 互換モジュール: SSP は SAORI の `osuwari` も内蔵した（`spec_saori_ex` の「互換モジュール」・2.9.33）。
- **推す形の改め**: 「推す形」の 1〜3 段と 5 段（覗き）は、正典のお座りでほぼ書ける。最初の段は**正典どおりのお座り**（台本・descript・`point.osuwaripos`）にし、正典に無い所（吸着の状態をコンテキストとしてシェルへ渡す・落下と慣性・積み重なり）は後ろの段に残す。議題 1（土台の持ち主）・議題 4〜7 は正典の答えで多くが決まる＝要件の段で読み直す。
- **見張り方の議題**: 正典の `--interval=` は「位置を調べる間隔」。採らない方向の「ポーリングで見張らない」と食い違う。OS の通知（WinEvent）で受けつつ、正典の間隔の意味（いつまでに追い付くか）を満たす形にするかを要件の段で決める。
- **ほかの spec との関わり**: `point.osuwaripos` の既定は `point.basepos` に従う＝`surfaces-basepos`（いつか・宣言の読み）との順を要件の段で確かめる。網羅台帳と ukadoc の写しに、2.9.33・2.9.34 の項目がまだ無い見込み（リポジトリの中で `osuwari` を名指すのは完了 spec の研究の記録 1 つだけ）＝`ukadoc-catalog-refresh` で写しを取り直してから台帳の行を足す。
- **規模**: 正典のお座りだけで M〜L の見込み（オプション 13・descript の 4 段の優先・見張り・見切れ・ドラッグの比率・前後の順）。20 を超えるなら要件の段で切る（夢の段の後ろの段は先に起票しない）。

## 2026-12-18 棚卸57の再測定（main 94a0b0fa3）
- 前提の変化: `shell-balloon-scale-setting`（PR#642）がゴーストごとの表示倍率（25〜400%）を足した。窓の大きさは DPI のほかに表示倍率でも変わる。どちらの変わりも共通の段（`crates/areka-runtime/src/frame/rescale.rs`）から `resize_window_to`（`follow/window_move.rs`）を通り、`project_anchor`（`follow/anchor.rs`）で辺へ映し直す＝お座りの位置の計算をここへ足せば、DPI と表示倍率の両方で座り直せる。モニタの矩形と作業領域（wintf の `monitor.rs`）と `frame/work_area_sync.rs` は変わっていない。`resident-ghost-rotation`（PR#623）は交代モードで窓を隠すが、配置は隠れている間も同じ道で書き、出すときは位置を動かさない＝隠れた窓のために足す物は無い見込み（要件で確かめる）。
- 触るファイル（タスクの段で確定・行数は 12-18）: `crates/areka-placement/src/{config.rs(713),resolver.rs(687),script_alignment.rs(190),reseed.rs(566),reset_pos.rs(186),seat_windows.rs(260),scope_add.rs(293),persist.rs(733),persist_save.rs(480),lib.rs(658),follow.rs(283),chain_finalize.rs(692),follow/{anchor.rs(162),drag_follow.rs(531),window_move.rs(920・行は増やさない),sticky_follow.rs(448),move_shift.rs(310),work_area.rs(310),work_area_clamp.rs(526)}}`＋新しいファイル `osuwari_args.rs`・`basepos.rs`・`follow/osuwari_geometry.rs`・`follow/osuwari_seat.rs` とそのテスト・`crates/areka-runtime/src/{move_cue_place.rs(247),move_cue_geometry.rs(198),frame/{work_area_sync.rs(273),move_base_wait.rs(178)}}`＋テスト（`frame_work_area_resnap_tests.rs`・`frame_balloon_offset_follow_tests.rs`・`frame/move_base_wait_tests.rs`・`frame_display_scaling_overlap_test_support.rs`・`frame_text_scale_tests.rs` と新しいテスト）・`doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/{assets.toml,sakura-script.toml}`。触らない: `areka-runtime` の `move_cue.rs`・`frame.rs`・`frame/{dpi.rs,drain_resnap.rs,rescale.rs}`、`areka-placement` の `chain_realign.rs`・`chain_rule.rs`。
- 規模: 14〜18 のまま。分割は下の「棚卸56の分割」のとおり（後半は `window-snap-other-windows`）。
- 先に要るもの: 無し（先頭）。最初の段は時間をかけて動かさないので `window-timed-directives` を待たない。
- 同じウェーブに置かない相手: `window-timed-directives`（`frame.rs`・`drain_resnap.rs`・`move_cue.rs`・`frame/dpi.rs`）・`window-snap-other-windows`（この後）・`balloon-dpi-switch-redraw`（`frame/dpi.rs`）・`keyframe-script-control`（`frame.rs`・`move_cue.rs`）・`surfaces-basepos`・`zorder-chain-residue`・`check-script-arg-checks`（`move_cue.rs`）・`balloon-canon-residue`・`balloon-directional-offset-keys`（`resolver.rs`・`config.rs`）。`taskbar-thumbnail`・`scope-currentmonitor-property`・`other-ghost-talk`・`shell-hover-animation` とは 0。
- 優先度の区分: A（10-15 開発者が起票を頼んだ）。要件定義のモデル: Opus（動きの決まりは正典が細かく書いていて、向きを 1 か所に持つ形が先例）。残した「状態をシェルへ渡す」を起こすときは Fable（シェルの作者への新しい約束で先例が無い）。
- 見つけた穴: ⑴ 正典の写しに `osuwari` の行が無い＝新しい台帳の行は `ukadoc-catalog-refresh` の後（実装は待たない）。⑵ `--origin=base` の `point.basepos` は `surfaces-basepos`（据え置き）が持つ＝それまでは足元の中央で動かす。⑶ 件 1 で残るのは、作業領域が変わったときの沿わせ直しが下端だけ（`crates/areka-runtime/src/frame/work_area_sync.rs` の `resnap_for_work_area_change`・224 行目で `Anchor::Bottom` だけを通す）と、台帳の 8 行。
- 古くなった記述: 本文の `crates/areka/src/placement/` は今 `crates/areka-placement/src/`、`emo2_boot/frame/work_area_sync.rs` は今 `crates/areka-runtime/src/frame/work_area_sync.rs`。コードの説明: `crates/areka-placement/src/follow/anchor.rs` 140 行目と `follow/window_move.rs` 388 行目は、台本の吸着の向きの道を「seriko」「parsers／seriko」の領分と書くが、今は `areka-runtime` の `move_cue.rs` → `frame/drain_resnap.rs` → `script_alignment.rs` が持つ。

## 2026-12-12 棚卸56の分割

正典のお座りの全部で 30〜38 タスクになるため、2 本に切った（上の再測定の「分割の案」のとおり）。

- **この spec（`window-snap`・14〜18 タスク・v0.4.0・先）が持つ**: `osuwari` のオプションの読み（全部の名前を読み、`window-snap-other-windows` の分は働かせずに運ぶ）・`--origin=`／`--target-origin=`／`--x=`／`--y=` の位置の計算・画面の矩形に座る道（`--target=fix` と相手なし・`--area=`・`--side=`）・`--xmove`／`--ymove` の比率・descript の値と `default`・座っている間の位置を保存しないこと・件 1。座る相手が無いときは画面の矩形に座るのが正典なので、後半が無くてもこれだけで正しく動く（`--target=active` は着地まで「相手なし」として扱い、記録に 1 行残す）。
- **`window-snap-other-windows`（16〜20 タスク・v0.4.0・この spec の後）へ移した**: ほかのアプリの窓の見張り・座れない窓の見分け・見た目の枠・見切れ（`--margin=`・`--noclip`）・`--interval=`・`--zorder=`・`point.osuwaripos.x`／`.y`。
- **どちらにも入れない**（roadmap の覚え書き・区分 D）: 吸着の状態をコンテキストとしてシェルへ渡すこと・落下としがみつき・積み重なり。本文の「推す形」の 1・4・6 段と、議題 2・3 はここに残る。

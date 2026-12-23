# Brief: shell-tooltip

> 2026-10-05 `/kiro-discovery` で起票（「バルーンのリンクと OS の連携」の議題 6・開発者裁定＝案 A＝起票して `wintf-tooltip` の後に作る）。「バルーンのリンクと OS の連携」の 7 本の 1 本（roadmap の同名の節が分け方の正本）。

## Problem

- **利用者**: キャラクターの当たり判定に説明を添えたいシェル作者・ゴースト作者と、触れる場所を知りたい利用者。
- 正典（ukadoc）には 3 つの道がある。
  - surfaces.txt の **tooltipブレス**（`sakura.tooltips`・`kero.tooltips`・`char*.tooltips`）。中の行は「当たり判定名,表示内容」＝当たり判定の上に来たときに出す文字。例: `Head,頭をなでる`。
  - SHIORI リソース `tooltip`＝シェルにおけるツールチップ内容の取得（Reference0・1＝マウスの座標・Reference3＝本体 0／相方 1／それ以降・Reference4＝当たり判定の識別子）。「シェル側設定がある場合はそちらが優先される」。
  - プロパティ `currentghost.seriko.tooltip.scope(ID).textlist(当たり判定名).text` ほか（[SET有効]・空文字の SET で定義を消す）。
- areka ではどれも未実装で、tooltipブレスは**黙って吸収**される（記録なし）。

## Current State

- tooltipブレス: `crates/areka-parsers/src/shell/` の `dispatch_block` が名前で振り分ける塊に入っておらず、塊ごと吸収される。網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の「当たり判定名,表示内容」の行は「無い」・引受先なし。
- SHIORI の `tooltip`: `crates/areka-sylphya/src/vocab/shiori_resource.rs` の語の表だけ。台帳 `shiori.toml` で「語の表だけ」・引受先なし。
- プロパティ: `crates/areka-sylphya/src/vocab/dotted.rs` に `seriko.tooltip.text`・`seriko.tooltip.name`（`RuntimeCommand`）の語がある。台帳 `property.toml` の `currentghost.seriko.tooltip.*` の 5 行の状態は要件の段で確かめる。
- 当たり判定はキャラクター窓の当たりの仕組み（`collision`・`surface-element-nesting` の `HitRegions`）。`collisionex` の形は `collisionex-regions` が作る。

## Desired Outcome

- キャラクターの当たり判定にマウスが止まったら、次の順で決めた文字をツールチップに出す。
  1. プロパティで差し替えた文字。
  2. tooltipブレスの文字。
  3. ゴーストへ `tooltip` を尋ねて返った文字。
  4. どれも無ければ出さない。
- 1 と 2 の優先の順は要件の段で ukadoc を引き直して確定する。
- tooltipブレスを読めない行は記録を出す（黙って吸収しない）。

## Approach

- `wintf-tooltip` の口を使う。静的な登録（tooltipブレス・プロパティ）と動的な表示（SHIORI の `tooltip` の答え待ち）の両方。
- tooltipブレスの読み込みは `areka-parsers` の shell の塊の振り分けに 1 つ足す。

## Scope

- **In**: tooltipブレスの読み込み・SHIORI の `tooltip`・プロパティの SET と GET・キャラクター窓の配線・決定論テスト・台帳の行。
- **Out**:
  - バルーンのツールチップ（`balloon-link-hover`）。
  - マウスカーソルの差し替え（`mousehover*` などのカーソルの項目）。

## Boundary Candidates

- tooltipブレスの読み込み（parsers・純粋）。
- 文字の決め方と配線（キャラクター窓・SHIORI・プロパティ）。

## Out of Boundary

- 当たり判定の形（`collisionex-regions`）。

## Upstream / Downstream

- **Upstream**: `wintf-tooltip`。`collisionex-regions` が先に入れば `collisionex` の形にも出せる。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし。
- **Adjacent**: `collisionex-regions`（`shell/decode.rs` を触る）・`currentghost-property-tree`（プロパティの動く値の口）。

## Constraints

- シェルの element の列（`shell/{model,decode}.rs`）とプロパティの動く値の列に掛かる見込み。着手の前に照合する。
- 段: その他（バルーンのリンクとは別の窓・急ぐ理由が無い）。規模の見込み M（8〜12）。


## 2026-10-10 棚卸㉓の申し送り

- **実機の確かめに 1 項目足す: 主画面より上に置いた画面でツールチップを出す**。完了 `wintf-tooltip` は、ツールチップの位置を OS へ渡すときに 2 つの座標を 16 ビットずつに詰める（`crates/wintf/src/ecs/tooltip/os.rs` の `make_lparam`・負の座標は 2 の補数のまま）。OS が符号付きで読むかは実機でしか決まらない。同 spec の `tasks.md` の Implementation Notes は、3.1 で「負の座標の画面で出す確かめを入れる」と書き、6.1 で「y が負の画面が無いので負の y の詰め方は未確認」と残した。
- areka からこの口を最初に使う spec（本 spec か `balloon-link-hover`）の実機の確かめで、主画面の上に画面を置き、そこでツールチップの位置が合うかを見る。ずれたら wintf の側の不具合として起票する（本 spec の中では直さない）。

## 2026-11-01 棚卸㉝の後の開発者の決め

2026-11-01 開発者の承認（棚卸㉝の後・ツールチップは「境界領域です。リアクター描画にした方が良い可能性がある。WinUIで描画できる要素ですからね」）＝版に縛らない列から windows-reactor 待ちの段へ移した。中身の大半はツールチップを出すことで、読み取り（surfaces.txt の tooltipブレス・SHIORI の `tooltip`）は小さいので、描き方が決まってから一緒に作る。

## 申し送り（mouse-hover-event より）

- 変わった事実: `crates/areka-input/src/hover_region.rs` の `HoverState` に欄 `rest: RestClock`（滞在ごとの止まりの時計）が増えた。`plan_hover` は当たり判定の名前が同じ間は前の時計を写し、名前が替わると既定へ戻す。見張り（`char_watch.rs` の `watch_rest`）が毎刻みに時計を進め、止まったと見なす時間（`SPI_GETMOUSEHOVERTIME`・読めなければ 400 ms）が経つと `OnMouseHover` を 1 回送り、カーソルの形に `CursorTrigger::Hover` を押す。
- 見直しが要る論点: ツールチップを出す時機を、この止まりの時計（または同じ止まったと見なす時間）と揃えるか。`HoverState` を読むときに増えた欄で形が合うか。
- 参照先: `.kiro/specs/completed/mouse-hover-event/design.md` の RestClock・WatchRest の節。

## 2026-12-22 申し送り: コンパクトなレイアウト（要件に入れる）

開発者の指示で、WinUI3 で作る画面はマウスで触ることを前提にした詰まったレイアウトにする（手本は Windows 11 のタスクマネージャー）。次を要件に入れる。

- ツールチップは、文字の周りの余白を WinUI の標準より広げない。長い文は折り返し、空の行や飾りの余白を足さない。
- 余白を変える必要が出たら、数は `reactor-compact-settings` の寸法の表に置く。ツールチップは操作する部品ではないので、`reactor-compact-settings` の着地は待たなくてよい。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）
- **前提の変化**: ツールチップは windows-reactor で描く（棚卸54の決め）。土台の `reactor-foundation` と `reactor-popup-menu` は着地した。部品の種類（`Flyout`・`ToolTip`・`Popup`）は `reactor-popup-menu` では確かめていない（同 spec の要件が、この spec と `balloon-link-hover` で確かめると決めた）。
- **種類の決め方**: 先に着手する側が部品を作り、もう一方は使う。口は「文字と場所を渡して出す・消す」だけにし、種類は `areka-reactor` の中に閉じる。候補は `ShowMode=Transient` の `Flyout`（`completed/reactor-foundation/brief.md` の試しで、前面の窓を変えずに 20 回とも出た）。最初のタスクで、マウスを乗せたまま出し入れしても出入りの知らせが乱れないかを実機で見て、だめなら `ToolTip` に替える。
- **Windows App Runtime が無い機械**: 完了 `wintf-tooltip`（まだ使う所が無い）で出すか、出さずに記録だけ残すかを要件で決める。
- **触るファイル**: `crates/areka-parsers/src/shell/`（tooltip の塊の読み手を新しいファイルに）・`crates/areka-input/src/hover_region.rs`（読むだけ）・`crates/areka-kanade/src/schedule/resources.rs`（`tooltip` を 1 名）・`crates/areka-emo-present/src/shell_target.rs`（992 行・上限 1,000 の近く＝足す前に中身を兄弟のファイルへ出す）・`crates/areka-reactor/`（`api.rs`・`bridge.rs`・新しい部品のファイル）・網羅台帳。
- **プロパティ**: `currentghost.seriko.tooltip.*` の 5 行は、台帳の担当が `currentghost-property-others`（読み手ができるまで値なしで登記する側）。値を返す所と SET をどちらが作るかを要件で決める。
- **先に要るもの**: 働きの上では無し。
- **規模**: 8〜12。**優先度の区分**: A。**要件定義のモデル**: Opus。
- **人の手**: 主画面より上に置いた画面で位置が合うかを実機で見る。
- **古くなった記述**: Approach の「`wintf-tooltip` の口を使う」と Upstream の `wintf-tooltip`。

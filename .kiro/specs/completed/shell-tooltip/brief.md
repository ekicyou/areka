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

## 申し送り（menu-thumbnail-preview より・2026-12-27）

- `areka-reactor` のメニューに、指している行を知らせる仕組みが入った。`reactor_thread/pointed.rs` が増え、`bridge.rs` の `Event` に種類が 1 つ、`api.rs` に `PointedRow` と `PendingOutcome::pointed` が増えた。設計の表の行数は測り直す。
- 前面を取らず、クリックを素通しにする絵の窓が、本体の `crates/areka/src/menu/thumbnail.rs` に在る。窓を見せる前に素通しの指定を当てる。参照先は `completed/menu-thumbnail-preview/design.md`。

## 2026-12-28 棚卸67の再測定（main 13ced3d8c）

- 前提の変化: `menu-thumbnail-preview` が着地した。`areka-reactor` の橋の知らせが 1 種類増え、`reactor_thread/pointed.rs`・`routed_handler.rs` が増えた。前面を取らずクリックを通す窓の実例が `crates/areka/src/menu/thumbnail/window.rs` に在る。
- 前提の変化: `mcp-shiori-query` が着地した。kanade の `msg.rs` に `SstpQuery` が、`actor.rs` にその腕が増えた。設計の部品の置き場は変わらない。
- `composite-shell` から取り込む物: `shell_target.rs` は 949 行になり、読み込みの入口は `load_shell_target_from` に変わる。ツールチップの表は、借りる側のシェル自身の `ShellText` から作り、`cursor_braces` と同じ道で `ShellTarget` に載せる。貸す側のツールチップは引き継がない（向こうの要件 5.7）。この設計と食い違う所は無い。
- `composite-shell` で行数が増えるもの: `shell/decode.rs` 954（上限の近く）・`areka-runtime` の `assets.rs` 823・`frame/switch.rs` 941・`frame/attach.rs` 599・`session/ghost_session.rs` 790。`base_image_surface` は `shell_weave_copy.rs` からも呼ばれるので、分けるときは両方の呼び出しを直す。
- 今の行数: kanade の `actor.rs` 964・`msg.rs` 759、`areka-reactor` の `api.rs` 533・`reactor_thread/mod.rs` 623・`menu.rs` 749。`AREKA_PRODUCERS` は 65（この spec で 66）。
- 触るファイル: `design.md` のとおり。kanade は `actor.rs`・`msg.rs`・`actor_resources.rs`・`schedule/resources.rs`。`schedule/` の `events.rs`・`events_allowed.rs`・`mod.rs`・`steady.rs`、`consumer_ledger.rs`、`main.rs`、`Cargo.lock` には触らない。
- 設計どうしの食い違い（未着手の `keyframe-definition` と）: この設計は `Token::Brace` に原文 `raw` を足す。向こうは `Token` の形を変えず、`lex_with_lines` が行の番号と原文を返す。後の側が先の持ち方に合わせ、同じ読み取りを 2 つ作らない。
- 型は持ち主のクレートから直接引く（再公開を足すと `crates/crate-survey/limits.toml` の上限で赤になる）。M8 では、話し始めたゴーストが手前へ出る動きも入れて測る。
- 同じウェーブに置かない相手: `click-wait-tag`・`dressup-change-events`・`timer-raise-directives`・`minute-hour-events`・`shiori-error-level-keep-value`（kanade の `actor.rs`・`msg.rs`）・`reactor-window-reopen-growth`（`areka-reactor`）・`keyframe-definition`・`tasktray-ghost-icon`・`tasktray-balloon`・`master-folder-resolve`・`backlog-canon-store`。
- 人の手: 拡大率の違う 2 枚の画面で測る（M1〜M4）。主画面より上に置いた画面でも位置を見る。3 種類の部品がどれも不合格なら、止めて開発者に報告する。
- 規模: 22 タスク。先に要るもの: 無し。優先度の区分: A。要件定義のモデル: 済み（実装から始める）。分割の案: 無し。

## C53 の進め方（2026-12-28 開発者の指示）

- 要件・設計・タスク分解は、`composite-shell` の着地を待たずに進める。
- **実装は、`composite-shell` が `main` に着地してから始める**。`origin/main` に `.kiro/specs/completed/composite-shell/` が在れば着地している。無ければ、タスク分解の承認の後で止まって待つ。
- 着地の後、`main` を取り込んでから `/kiro-impl` に入る。着地した中身が設計と違えば、`design.md` と `tasks.md` を先に直す。
- 着地までは、設計を `main` でなく、手元のブランチ `claude/kiro-impl-composite-shell-93df38` の中身に合わせる（`git show <ブランチ>:<パス>` で読む。書き込みとビルドはしない）。先に読む物は、同ブランチの `.kiro/specs/completed/composite-shell/design.md`・`tasks.md` の Implementation Notes・`doc/composite-shell.md`。
- 最初に打つのは `/kiro-validate-design`。上のブランチとのずれを `design.md`・`tasks.md` に反映し、着地の後に、着地した中身との差だけをもう一度見る。タスク 1 の測りは実装に数える。
- `reactor-window-reopen-growth` は `reactor_thread/app.rs` と `window/` を持つ。この spec は触らない。

# Brief: currentghost-property-others

> 2026-10-04 棚卸㉑で `currentghost-property-tree` から切り出し（開発者「負荷が高すぎる仕様は分割を検討せよ」）。元の spec は「動く値を出す口」と `currentghost.balloon.scope(ID).*` の 19 項目を持ち、本 spec は `currentghost.*` の残りを持つ。

## Problem

ゴーストの台本はプロパティ `currentghost.*` で自分の状態（面の番号・窓の位置と大きさ・モニタ・シェルの一覧・当たり判定の名前…）を照会する。areka の sylphya には `currentghost.*` の値が無く、照会しても値なし（NOT_FOUND）になる。

## Current State

- 網羅台帳 `doc/ukadoc-coverage/ledger/property.toml` の `currentghost.*` の行（64）は今 `currentghost-property-tree` が持ち主。そのうち `balloon.scope(ID).*`・`balloon.汎用`・`balloon.count` 以外が本 spec の範囲（着地時に持ち主を本 spec へ直す）。
- 値の源: 面と窓は表示の側（`crates/areka/src/emo2_boot/`・`placement/`）、シェルの一覧は `crates/areka-ghost/src/catalog.rs` の `list_shells`・`list_all_shells`、運行の状態は kanade の `ExecutionStatus::render`（kanade のスレッドの `State` から毎回導かれる）。
- 動く値を出す口は sylphya に無い（`SylphyaPublisher` は静的・SHIORI 照会・永続だけ）。`currentghost-property-tree` が作る（その spec を口の持ち主に決めた）。
- `currentghost.seriko.zorder` は `zorder-property` の持ち主（本 spec の範囲から除く・棚卸⑬の裁定）。

## Desired Outcome

`currentghost.scope(ID).*`＋`.scope.count`・`currentghost.mousecursor.*`・`currentghost.seriko.*`（`zorder` を除く 13）・`currentghost.shelllist.*`・`currentghost.status`・`currentghost.汎用` が実際の状態から導かれ、切替のたびに出し直され、照会で読める。未導出の値は値なしのまま（捏造しない）。

## Approach

`currentghost-property-tree` の動く値の口に乗り、枝ごとに値を集める所を足す（scope の幾何・seriko・mousecursor・shelllist・status）。SET 有効の項目は値の保持と読みまで（書き込みの効果は各機能の spec）。

## Scope

- **In**: 上の枝の値の導出と出し直し（起動・切替・更新の読み直し）・scope ID の列挙・決定論のテスト（scope 2 体）・網羅台帳の該当行。
- **Out**: 動く値の口と `balloon.scope` の 19 項目（`currentghost-property-tree`）・`seriko.zorder`（`zorder-property`）・`currentghost.sound.*`（`property-catalog-lists`）・照会の経路（`property-query-channels`）・SET の書き込みの効果。

## Boundary Candidates

- scope の幾何（面・窓・モニタ）／seriko と mousecursor（当たり判定の名前の選び手）／shelllist と status。

## Out of Boundary

- 書字方向やバルーンの寸法の解決（bvc・`currentghost-property-tree`）・窓配置の規則（placement 系）。

## Upstream / Downstream

- **Upstream**: `currentghost-property-tree`（動く値の口・scope の列挙の決まり）・`property-query-channels`（照会の end-to-end）・完了 `scope-zorder-pinning`。
- **Downstream**: 自分の状態を照会する実ゴーストの適合。

## Existing Spec Touchpoints

- **Extends**: `currentghost-property-tree`（分割元）。
- **Adjacent**: `zorder-property`・`system-property-values`・`property-catalog-lists`（同じ sylphya の口）・`mcp-get-property`（読む側）。

## Constraints

- 正典はライブの ukadoc（MCP のスナップショットのプロパティ節は 2.8.80 で古い）。値の捏造禁止・決定論のテスト必達。
- sylphya の語彙（`vocab/dotted.rs`）と `emo2_boot/mod.rs` を触る spec と同時に走らせない。

## 2026-10-04 棚卸㉑で切り出し

- 元の spec: `currentghost-property-tree`（⒝）。
- 規模: M〜L（14〜18 タスク）。
- 前提: `currentghost-property-tree`（未）。
- 触るファイル: `crates/areka-sylphya/src/vocab/dotted.rs`・`crates/areka-ghost/src/{sylphya_wiring.rs, catalog.rs（読むだけ）}`・`crates/areka/src/emo2_boot/{mod.rs, ghost_switch.rs, shell_balloon_switch.rs}`・`currentghost-property-tree` が作る値を集める所・`doc/ukadoc-coverage/ledger/property.toml`。
- 共有しうる相手: `currentghost-property-tree`・`system-property-values`・`property-catalog-lists`・`zorder-property`・`mcp-get-property`。
- 議題: `currentghost.status` を kanade のスレッドから UI の側へどう写すか（kanade に知らせを足すなら kanade の進行の列に入る）。

## どっとさくらで見えた事実（2026-10-23 `areka-P0-dot-sakura-specimen` の実機の 1 回）

- MCP の `get_property` で、ゴースト・シェル・バルーンの名前（`currentghost.*`）がどれも `NG:Cannot find such property name.` だった。答えたのは `baseware.name`=`areka` だけ。ゴーストの名前は `get_active_ghost_list`（`．さくら`）で取れた。
- 名前の項目は本 spec の `currentghost.汎用` に入る（`currentghost-property-tree` の 19 項目ではない）。開発者（2026-10-23）が持ち主を本 spec と決めた。版の段は今のまま（roadmap は触らない）。
- 根拠: `.kiro/specs/completed/areka-P0-dot-sakura-specimen/verification.md` の 4 節と 8 節の件 6。

## 2026-10-23 `pasta-in-windows-verification` からの申し送り（タスク 5.3・開発者 「0.1.0までに解決しない場合、独立して起票せよ」「原則として、すべての申し送りが0.1.0に解決するのであれば承認する。申し送り漏れはダメですよ。」）

- `currentghost.scope(ID).rect` を v0.1.0 の新しい spec `mcp-scope-rect-property` へ、`currentghost.scope(ID).scaling`・`currentghost.scope(ID).currentmonitor.dpi` を v0.1.0 の新しい spec `shell-scale-linkage` へ移した（`verification.md` 5 節の 20・ぱすたの `dic/tategaki.pasta:53`）。動く値の口の持ち主は `mcp-scope-rect-property` になった。

> **2026-11-19 `/kiro-discovery`**: `currentghost.scope(ID).currentmonitor` の残り 4 葉（`rect`・`work`・`primary`・`bpp`）を新しい spec `scope-currentmonitor-property` へ移した（台本「席替え」が使う・v0.4.0）。

## 申し送り（mcp-ssp-catch-up より）

- kanade の状態の問い合わせ `KanadeMsg::StatusQuery` の返事は、`ExecutionStatus::render` の文字列から `areka_kanade::StatusQueryReply`（SHIORI と同じ状態の語 `status` と、台本が忙しいかの `script_busy`）に替わった。MCP の `get_status` だけが `render()` で `scriptbusy` を末尾に付けて答える。
- `currentghost.status` は `StatusQueryReply` でなく `ExecutionStatus`（SHIORI の `Status` と同じ値）から作る、と mcp-ssp-catch-up の設計で決めた（`.kiro/specs/completed/mcp-ssp-catch-up/design.md` の Revalidation Triggers）。`scriptbusy` は SSP の MCP の語で、プロパティの値には入れない。上の「`get_status.rs` が `ExecutionStatus::render` の値を返している」は古い。

## 申し送り（currentghost-property-tree より・2026-12-10）

- `currentghost.balloon.scope(ID).*` の 13 項目と `currentghost.balloon.` の名前の値 6 つの読み手は、`areka-session` の `ghost_session_balloon_props.rs` が `currentghost.balloon.scope(*).<項目>` などの形で登録した。本 spec が `currentghost.balloon.mousecursor.*` など `currentghost.balloon.*` の下に読み手を足すときは、形が重ならないことを確かめる（`currentghost-property-tree` の design.md の Revalidation Triggers の最後の行）。
- 面ごとの値の表は `areka-runtime` の `BalloonPropsTable` で、読み手は `RuntimeWiring::property_tables()` から複製を受ける。scope の幾何など、本 spec が UI の事実を読む値を足すときの持ち方の例になる（読みは UI も seriko も待たない）。
- 網羅台帳 `property.toml` で本 spec が持ち主の行は 38 行に直した（`currentghost-property-tree` の着地時）。

> **2026-12-14 申し送り**: `currentghost.scope(ID).surface.num` は、同じ立ち位置で人を入れ替える SHIORI が今のサーフェスを写すのに使う。返した値をそのまま `\s[…]` に渡せば同じ絵になることを条件にする（`composite-shell` の借りたサーフェスでも）。

## window-timed-directives からの申し送り（2026-12-20）

- `currentghost.scope(ID).scaling` などの倍率の値は、時間つきの `\![set,scaling]` の途中では、フレームごとに書くスコープの倍率の表（`crates/areka-runtime/src/scope_scale.rs`）から読む。表の値はタグの倍率を含む。横と縦で別の値や負の値（裏返し）になりうる。

## 2026-12-23 棚卸60の再測定（main 4a5ba9dd）

- **前提の変化**: `currentghost-property-tree`・`property-query-channels`・`property-name-case-fold` が着地した。働きの上の待ちは無い。
- **動く値の口は在る**: `SylphyaReader::register_pull`。読み手はほかのスレッドの返事を待ってはいけない約束なので、`currentghost.status` を `KanadeMsg::StatusQuery` で聞きに行く形は使えない。変わるたびに写した表から答える形が残る。
- **カーソルの源ができた**: `shell-mouse-cursor` が cursor ブレスの読み手（`crates/areka-parsers/src/shell/cursor.rs` と `crates/areka-runtime/src/shell_cursor_table.rs`）を足した＝`currentghost.seriko.cursor.*` の 5 行は値を出せる。源が無いのは `currentghost.seriko.tooltip.*` の 5 行だけ（読み手は `shell-tooltip`）で、値なしのまま登記する。
- **持ち主の外**: `currentghost.scope(ID).rect`・`scaling`・`currentmonitor.*` は着地済み。登録する形が重ならないようにする。
- **触るファイル**: `crates/areka-session/src/ghost_session*.rs`（読み手と登録。手本は `ghost_session_scope_rect.rs`・`ghost_session_balloon_props.rs`）・面とカーソルの事実を写す所（`crates/areka-runtime/src/`）・シェルの一覧（`crates/areka-ghost/src/catalog_shells.rs` の `shells_for`＝最上位の `shell/` のシェルも並ぶ）・`crates/areka/src/mcp/get_property_tests.rs`（852・`currentghost.name` が値なしになる期待を値へ直す）・台帳 `property.toml`（38 行）・`doc/compat-architecture.md` §8。`crates/areka/src/emo2_boot/` は無くなった。
- **規模**: M（12〜16）。**先に要るもの**: 無し。
- **優先度の区分**: C。**要件定義のモデル**: Opus。
- **議題**: `currentghost.shelllist` に最上位の `shell/` のシェルを入れるか（推し＝メニューの「シェル」と同じ並び）。

## 申し送り（`surface-restore-event` より・2026-12-24）

- `surface-restore-event` は、今の面の番号を `ShownSurfaces::surface` から読む。描けない面の答えを `surface.num` とそろえるためである。
- `surface-restore-event` が先に着地していたら、この spec の実装で、`areka-runtime` の `frame/stage_facts.rs` の読み元を `current_surface_id` から `ShownSurfaces::surface` へ替える。設計の「並行する spec との調整」には「使える」としか書いていない。
- 出どころ: `surface-restore-event/design.md`「ほかの spec との順」の表「相手の設計へ書き足す文」。

## 申し送り（`zorder-front-back` より・2026-12-24）

- `zorder-front-back` の後は、ゴーストの `descript.txt` の `seriko.sticky-window` で作った組も、同じ帳簿（`StickyGroupLedger`）に入る。読む所のコードは変えなくてよい。
- 要件 4.11 は「シェルの descript」と書いている。後に着地した側が、調査台帳の注記にゴーストの側も含める。`seed_sticky_descript` をテストで呼ぶなら、引数を新しい形に合わせる。
- 出どころ: `zorder-front-back/design.md`「次の棚卸へ渡すこと」。

## 申し送り（`shell-descript-default-surface` より・2026-12-24）

- 既定の面は、シェルの `descript.txt` の値、ゴーストの値、組み込みの値の順で決まるようになる。プロパティ `seriko.defaultsurface` も、この順で決まった値を返す。
- シェルを切り替えた後もその時の値を返すようにする作業は、後に着地した側が行う（この spec の要件 3.8）。
- 出どころ: `shell-descript-default-surface/requirements.md`「Boundary Context」。

## 申し送り（`shell-tooltip` より・2026-12-29・着地）

- ツールチップの 5 行は値も SET も着地し、台帳の持ち主は `shell-tooltip` になった。この spec の台帳の行は 5 行減る。
- 名前での SET を受ける口ができた（`crates/areka-sylphya/src/set_handler.rs` の `SetHandler`・登録は `SylphyaReader::register_set`）。設計は、SET 有効の名前への書き込みを警告で断る形のままである。論点: この口を使って受けるか、今の設計のままにするか。
- 台帳の `currentghost.seriko.cursor.…name` の 2 行の説明は、`shell-tooltip` の完了のときに実物に合わせた。
- 出どころ: `completed/shell-tooltip/design.md` の「SetHandler（areka-sylphya）」。

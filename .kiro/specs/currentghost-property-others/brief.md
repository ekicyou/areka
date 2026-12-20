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

## 2026-10-05 棚卸㉒の再測定（main `f26aa1c1`・C3 の着地の後）

- 規模: M〜L（14〜18）のまま。切る: なし（一度切り出した spec）。
- 前提の状態: `currentghost-property-tree`（動く値の口）はまだ＝着手できない。読む道は `mcp-get-property`（✅ 10-04）でできた。
- 崩れた前提／古くなった位置:
  - **出すと赤になるテストがある**: `crates/areka/src/mcp/get_property_tests.rs` の `reads_values_through_the_ghost_own_asker_on_a_real_runtime` は `currentghost.name` が `NG:Cannot find such property name.` になることを期待する。`currentghost.name`（`currentghost.汎用`）は本 spec の範囲＝出したらこの期待を値へ書き換える（触るファイルに足す）。
  - `currentghost.status` の写し方の議題に相手が増えた: `mcp-kanade-tools`（優先）の `get_status` も kanade の `ExecutionStatus` を読む。先に着地した方の読み口を使う。
  - `mouse-drag-events` で `OnMouseDragStart`／`OnMouseDragEnd` が入ったが、`currentghost.*` の値の源は変わらない。`catalog.rs` の `list_shells`・`list_all_shells` は同じ名前で在る（377 行）。
  - 行数: `emo2_boot/mod.rs` 883・`ghost_switch.rs` 891・`shell_balloon_switch.rs` 442。
- 触るファイル: `crates/areka-sylphya/src/vocab/dotted.rs`・`crates/areka-ghost/src/{sylphya_wiring.rs, catalog.rs（読むだけ）}`・`crates/areka/src/emo2_boot/{mod.rs, ghost_switch.rs, shell_balloon_switch.rs}`・`currentghost-property-tree` が作る値を集める所・`crates/areka/src/mcp/get_property_tests.rs`（`currentghost.name` の期待）・`doc/ukadoc-coverage/ledger/property.toml`。
- 議題（答えで作業が変わるものだけ）: `currentghost.status` の写し方（前回どおり）。
- 見つけた穴: 上の `get_property_tests.rs` の期待（着地のときに直す・今は直さない）。

## 2026-10-10 棚卸㉓の再測定（main `ee3af616`・C4 の着地の後）

- **前提の変化**:
  - `currentghost-property-tree`（動く値の口）は未着手のまま＝着手できない。sylphya は C4 で変更 0。
  - **`currentghost.status` の読み口ができた**: `mcp-get-status`（✅ 10-06）が kanade へ状態を聞く `KanadeMsg::StatusQuery` を足し、`crates/areka/src/mcp/get_status.rs` が `ExecutionStatus::render` の値を返している。議題「kanade から UI の側へどう写すか」は、この問い合わせを使うか、変わるたびに写すかの二択に縮んだ（返事が後から来る形なので、読む時にその場で待つ使い方は口の形しだい）。`farewell-talk-status`（バグ・未着手）が同じ値を直す＝そちらが先なら直った値がそのまま出る。
  - **値の源が無い項目が 10 行ある**: `currentghost.seriko.tooltip.*`（5 行）は surfaces.txt の tooltip ブレス、`currentghost.seriko.cursor.*`（5 行）は cursor ブレスが源だが、どちらも読み手がまだ無い（`crates/areka-parsers/src/shell/` に該当 0。tooltip ブレスは `shell-tooltip`〔その他・未着手〕が読む）。本 spec では値なしのまま登記し、読み手ができた時に出す、と要件で書き分ける。
  - `crates/areka-ghost/src/catalog.rs` は `ghost-standard-balloon` で 414 行になった（`list_shells`・`list_all_shells` は同じ名前で在る）。
- **触るファイル**: 前回のまま＝`crates/areka-sylphya/src/vocab/dotted.rs`（407）・`crates/areka-ghost/src/{sylphya_wiring.rs, catalog.rs（読むだけ）}`・`crates/areka/src/emo2_boot/{mod.rs, ghost_switch.rs, shell_balloon_switch.rs}`（**912**・**902**・442＝足すのは呼び出しの数行）・`currentghost-property-tree` が作る値を集める所・`crates/areka/src/mcp/get_property_tests.rs`（`currentghost.name` が値なしになる期待を値へ書き換える）・台帳 `property.toml`（`currentghost-property-tree` が持ち主だった行のうち本 spec の分 38 行（`balloon` 以外の 34 行と `balloon.mousecursor.*` の 4 行）を本 spec へ直す（`currentmonitor` の 4 行は `scope-currentmonitor-property` の分））・`doc/COMPAT_ARCHITECTURE.md` §8。
- **規模**: M（12〜16。源の無い 10 行を登記だけにするので 14〜18 から少し下げた）。**分割の案**: なし（一度切り出した spec）。
- **先に要るもの**: `currentghost-property-tree`（その前に `property-name-case-fold`）。
- **ファイルの重なり**: `system-property-values`・`property-catalog-lists`・`zorder-property`（`dotted.rs`・`emo2_boot/mod.rs`）と、`emo2_boot` の結線の列の全員。`system-property-values` とは働きの依存が無く、ファイルを分け合うだけ。
- **優先度の区分**: C（ukadoc の `currentghost.*` の拾い残し）。**要件定義のモデル**: Opus（口の形と scope の数え方は前の spec が決める）。
- **見つけた穴・古くなった記述**: 上の「値の源が無い 10 行」。`get_property_tests.rs` の `currentghost.name` の期待は今もそのまま（着地のときに直す・今は直さない）。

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

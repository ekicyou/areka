# 設計: shell-tooltip

## Overview

**Purpose**: キャラクターの当たり判定の上でカーソルを止めると、シェルの定義かゴーストの答えで決まる説明が、WinUI3 のツールチップで出る。台本からは `currentghost.seriko.tooltip.*` で説明を読み、替え、消せる。

**Users**: シェルとゴーストの作者が説明を用意し、利用者が読む。後の `balloon-link-hover` は、本書が決めるツールチップの部品と口（`TooltipPort`）を使う。

**Impact**: `OnMouseHover` を送る今の時計（`crates/areka-input/src/char_watch.rs`）に、出す機会と消す見張りを足す。値の置き場（`areka-sylphya`）には、名前での書きを受ける受け手の口を足す。WinUI3 の土台（`areka-reactor`）には、前面を取らない 2 つ目の部品を足す。

この設計は Linux で書いた。コードは読んで確かめたが、ビルド・テスト・実機の走りはしていない。WinUI3 の部品の種類と Windows の動きは仮の答えで、「実機の測り」の節に、合否の線と外れたときに直す所を書く。

### Goals

- `surfaces.txt` の tooltipブレスを読み、読めない行を警告に残す（要件 1）。
- 定義リスト → SHIORI `tooltip` の順で文字を決め、`OnMouseHover` と同じ機会に 1 回だけ出す（要件 2・3・5）。
- プロパティ 5 行の値と SET を、今ある読み書きのどの道からも同じに働かせる（要件 4）。
- 文字と場所を渡すだけで出し消しできる部品を作り、`balloon-link-hover` と分け合う（要件 6・8）。
- 土台が使えないときは、問い合わせも表示もせず記録だけを残す（要件 7）。

### Non-Goals

- バルーンのツールチップ・`balloon_tooltip`・`OnChoiceHover`・`OnAnchorHover`（`balloon-link-hover`）。
- カーソルの形と `currentghost.seriko.cursor.*`、当たり判定の形、`OnMouseHover` の送り方。
- メニューが開いた後に、キャラクターの窓が手前へ上げ直されて重なることの直し（`reactor-popup-menu-followup`）。
- 数字の名前の読み方（頭の 0・`u32` を越える桁）の直し。

## Boundary Commitments

### This Spec Owns

- tooltipブレスの転記（`areka-parsers`）と、定義リストの表 `ShellTooltipTable`（`areka-runtime`）。リストの中身を変えるのは、シェルの読み込みとプロパティの SET の 2 つだけ。
- プロパティ `currentghost.seriko.tooltip.*` の 5 行の読み手と、`text` の 2 つの形の書きの受け手（`areka-session`）。
- 名前での書きを受け手へ渡す口 `SetHandler` と、断った答え `WriteOutcome::Rejected`（`areka-sylphya`）。
- Reference つきのリソース 1 件の問い合わせ `KanadeMsg::ReferencedResourceQuery` と、許可の表の `tooltip`（`areka-kanade`）。
- ツールチップの番（出す機会・答え待ち・表示・消すきっかけ）の状態機械（`areka-input`）。
- ツールチップの口 `TooltipPort`（`areka-input` が型を持ち、本体が中身を据える）。
- `areka-reactor` の部品 `PartDescription::Tooltip` と、部品の種類・余白・場所の決め方。
- 席が終わりに入ったかを答える口 `SessionHooks::seat_leaving`。
- 帯の働き（wintf `window_band.rs`）に足す「上限の窓」の口 `BandCeiling` と、そこへ据えるツールチップの窓。

### Out of Boundary

- 止まりの時計（`RestClock`・`plan_rest`）と出入りの決まり（`plan_hover`）。本書は読むだけで変えない。
- `OnMouseHover` の組み立てと送りの門（`MouseWiring::send_mouse`）。
- メニューの部品の作法（前面を取る・戻す）。`menu.rs` で変えるのは、窓を数えるときにツールチップの窓を除くこと・メニューが開いているかを答える読み口・窓を探す関数と手前へ当てる関数の可視性だけ。
- `currentghost.seriko.cursor.*` の SET。`SetHandler` は使えるが、登録は本書ではしない。
- バルーンで文字を決める順と待ち時間。

### Allowed Dependencies

依存の向き（左が下。右の crate だけが左を引く）:

`areka-parsers`・`areka-sylphya`・`areka-kanade` → `areka-emo-present` → `areka-runtime` → `areka-input` → `areka-session` → `areka`。`areka-reactor` は `areka` だけが引く。

- crate どうしの本番の依存で足すのは `areka-input` → `areka-actor` の 1 本だけ。答えの受け口 `ReplyReceiver` を番の欄に持つため。今は `[dev-dependencies]` に在るので、`[dependencies]` へ移す。外部のクレートは足さない。
- `areka-input` は `areka-reactor` を引かない（`crates/areka-reactor/src/lib_tests.rs` の `areka_reactor_outside_areka_is_red`）。
- `areka-reactor` は当たり判定・スコープ・SHIORI・バルーンを知らない。
- WinUI の束縛は `crates/tool-bindings/src/areka-reactor.txt` に名前を足し、`cargo run -p tool-bindings areka-reactor` で作り直す。束縛の型は crate の外へ出さない。
- `crates/areka-kanade/src/schedule/events.rs` には何も足さない。

### Revalidation Triggers

- `TooltipPort`・`TooltipRequest`・`TooltipProgress` の形が変わったとき → `balloon-link-hover`。
- `TooltipDescription` の形、または土台の窓の使い方が変わったとき → `balloon-link-hover`・`reactor-popup-menu-followup`。
- `RestClock.spent` の意味、または滞在の区切り方が変わったとき → 番の状態機械の「同じ滞在」の判定。
- `SetHandler` の呼ばれ方が変わったとき → 後でプロパティの SET を作る spec（`currentghost-property-others` など）。
- `ReferencedResourceQuery` の答えの形が変わったとき → `balloon-link-hover`（`balloon_tooltip` に使う見込み）。
- `Token::Brace` の形、またはシェルのファイルの集め方が変わったとき → `shell-surfaces-split-files`。
- 測り M1 の結果が仮の答えと違ったとき → 本書の「実機の測り」の止める決まり。

## Architecture

### Existing Architecture Analysis

- **止まり**: `watch_rest` が窓ごとの時計を進め、期限の刻みに `send_rest` が今のサーフェスで当たり判定を解き直して `OnMouseHover` を送り、`rest.spent` を立てる。当たり判定の名前が替わるか窓を出ると、`plan_hover` が時計を初期値へ戻す（`spent` が偽に戻る）。
- **カーソルの資源の道**: `parse_all` → `ShellTarget` → `build_shell_assets` → `BootAssets`／`SwapFinish::Shell` → 席。定義リストも同じ道を通る。
- **プロパティの読み**: `RuntimeWiring::property_tables()` の複製を `rewire_runtime_consumers` が読み口へ登録する。SHIORI だけの読み直しでは `RuntimeWiring` が残るので、同じ表が登録し直される。
- **名前での書き**: 台本・SHIORI・MCP のどれも `Kvs::set` → `SylphyaMsg::Write` → 番人（`guardian.rs`）を通る。渡る鍵は書かれた綴りのまま。`text` の 2 つの形は鍵の表が「運行の値」として断る。
- **切り替えの始まり**: シェルは席の表の `SkinSwitchInFlight`（`areka-runtime`）、ゴーストは `SessionHooks::ghost_switch_in_flight` で、`areka-input` から毎刻み読める。終了の始まりを読む口は無い。
- **土台の窓**: 1 つだけで、部品を出すたびに点へ動かす。マウスを通す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Load
        Parser[TooltipBrace transcription]
        Table[ShellTooltipTable]
    end
    subgraph Property
        Guardian[sylphya guardian]
        PropWire[tooltip property wiring]
    end
    subgraph UiThread
        Watch[char watch]
        Turn[TooltipTurn]
        Port[TooltipPort]
        Desk[TooltipDesk]
    end
    Kanade[kanade resource answer]
    Part[TooltipPart on reactor thread]
    Parser --> Table
    PropWire --> Table
    Guardian --> PropWire
    Watch --> Turn
    Turn --> Table
    Turn --> Kanade
    Turn --> Port
    Port --> Desk
    Desk --> Part
    Band[wintf window band] --> Ceiling[BandCeiling hook]
    Ceiling --> Part
```

**Architecture Integration**:

- 型は「純粋な判断＋薄い配線」。今の見張りと同じ形にする。
- 番はプロセスに 1 つ（カーソルは 1 か所にしか居ず、ツールチップも同時に 1 つ）。
- 答え待ちの受け口を番そのものに持たせる。番を捨てると受け口も落ち、遅れた答えは届く先が無くなる。滞在の通し番号は作らない。
- 新しい層は `TooltipPort` だけ。`areka-input` が `areka-reactor` を引けないので要る。試験の偽の口にもなる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| UI | `windows-reactor` =0.101.0 と自前の WinUI3 の束縛 | ツールチップを描く | 版は変えない。種類は測り M1〜M4 で決める |
| 入力 | `areka-input`・`bevy_ecs`（今の版） | 番の状態機械 | `NonSend` の資源を 1 つ足す |
| 値の置き場 | `areka-sylphya` | 書きの受け手 | 揮発。保存しない |
| SHIORI | `areka-kanade` | Reference つきの GET | 運行の状態機械を通らない今の道 |

## File Structure Plan

行数は 2026-12-28 の `composite-shell` のブランチの実測（本書の実装は、その着地の後に始める）。上限は 1,000 行。

### 部品とファイルの対応

| 部品 | 主なファイル |
| --- | --- |
| TooltipBrace | `areka-parsers/src/shell/tooltip.rs`・`lexer.rs` |
| ShellTooltipTable | `areka-runtime/src/shell_tooltip_table.rs` |
| ShellLoadPath | `areka-emo-present/src/{shell_target,shell_weave_read}.rs`・`areka-runtime/src/{assets,lib,skin_switch}.rs`・`areka-runtime/src/frame/{switch,wiring}.rs` |
| SetHandler | `areka-sylphya/src/{set_handler,guardian,reader,key,kvs}.rs` |
| ShellTooltipProps | `areka-session/src/ghost_session_shell_tooltips.rs` |
| ReferencedQuery | `areka-kanade/src/{actor_resources,msg}.rs`・`areka-kanade/src/schedule/resources.rs` |
| SeatLeaving | `areka-runtime/src/session_hooks.rs`・`areka-session/src/{hooks,seat_closing,shell_balloon_switch}.rs` |
| TooltipPort・TooltipTurn | `areka-input/src/tooltip_port.rs`・`areka-input/src/tooltip_turn.rs` |
| TooltipDesk | `areka/src/reactor/tooltip.rs` |
| TooltipPart・TooltipPlace | `areka-reactor/src/reactor_thread/tooltip.rs`・`tooltip_place.rs` |

### New Files

| ファイル | 持つもの |
| --- | --- |
| `crates/areka-parsers/src/shell/tooltip.rs` | `TooltipBrace` と、閉じたブレス 1 つの転記 `tooltip_brace` |
| `crates/areka-parsers/src/shell/tooltip_tests.rs` | 転記と、ほかの読み取りが変わらないことのテスト |
| `crates/areka-runtime/src/shell_tooltip_table.rs` | `ShellTooltipTable`・`TooltipEntry`・`TooltipSetError`・`build_shell_tooltips`（読み取りと警告） |
| `crates/areka-runtime/src/shell_tooltip_table_tests.rs` | 上のテスト |
| `crates/areka-sylphya/src/set_handler.rs` | `SetHandler`・`SetRequest`・登録の表 |
| `crates/areka-sylphya/src/set_handler_tests.rs` | 番人を通した受け渡しのテスト |
| `crates/areka-session/src/ghost_session_shell_tooltips.rs` | プロパティの読み手 5 つと、書きの受け手 2 つの登録 |
| `crates/areka-session/src/ghost_session_shell_tooltips_tests.rs` | 5 行の読み・SET・切り替え後の戻りのテスト |
| `crates/areka/src/session_tests/ghost_session_shell_tooltips_{boot,routes}_tests.rs` | 起動からの読み込みと、書きの 3 つの道のテスト |
| `crates/wintf/src/ecs/window/window_band_ceiling_tests.rs` | ツールチップのすぐ下へ入れる書き方のテスト |
| `crates/areka-kanade/src/actor_resources_referenced_tests.rs` | Reference 6 つ・送らない場面・順のテスト |
| `crates/areka-input/src/tooltip_port.rs` | `TooltipPort` と渡す型 |
| `crates/areka-input/src/tooltip_turn.rs` | 番の状態機械・文字の決め手・`\n` の読み方・避ける矩形 |
| `crates/areka-input/src/{tooltip_turn_tests,tooltip_turn_state_tests,char_watch_tooltip_tests}.rs` | 番のテスト（偽の口・偽の時計）と、止まりの見張りにつないだテスト |
| `crates/areka/src/reactor/tooltip.rs` | `TooltipDesk`＝口の中身。土台の取っ手とつなぐ |
| `crates/areka/src/reactor/tooltip_tests.rs` | 状態の写し・置き換え・1 回だけの記録のテスト |
| `crates/areka-reactor/src/reactor_thread/tooltip.rs` | `TooltipPart`（WinUI3 の種類を知る唯一の所） |
| `crates/areka-reactor/src/reactor_thread/tooltip_place.rs` | 場所の純関数 |
| `crates/areka-reactor/src/reactor_thread/tooltip_place_tests.rs` | 上のテスト（負の座標を含む） |
| `crates/areka/tests/reactor_real_run/{tooltip,tooltip_hover,tooltip_answers,tooltip_order,screens,desktop,probe}.rs` とその `_tests.rs` | 実機の測りと確かめ（M1〜M11 のうち機械で測れるもの）と、合否を決める純関数 |

### Modified Files

| ファイル | 行数 | 変えること |
| --- | --- | --- |
| `crates/areka-parsers/src/shell/lexer.rs` | 210 | `Token::Brace` に `raw` を足す・`is_brace_name` に `.tooltips` を足す |
| `crates/areka-parsers/src/shell/{parse,decode,mod}.rs` | 92・954・144 | `ShellText.tooltip_braces`・腕の `..`・`TooltipBrace` の公開 |
| `crates/areka-parsers/src/shell/{lexer_tests,legacy_tests}.rs` | 266・248 | `Token::Brace` の組み立て |
| `crates/areka-emo-present/src/shell_target.rs` | 949 | `tooltip_braces` の欄・`Debug`・読み口・受け渡しを足す（約 10 行。分けは要らない） |
| `crates/areka-emo-present/src/shell_weave_read.rs` | — | 借りる相手の `ShellText` を開く所に `tooltip_braces: _` を足す（引き継がない） |
| `crates/areka-runtime/src/shell_cursor_table.rs` | 354 | `heading_scope` に語尾の引数を足し、`pub(crate)` にする（動きは同じ） |
| `crates/areka-runtime/src/assets.rs` | 823 | `ShellAssets`・`BootAssets` に `tooltips` |
| `crates/areka-runtime/src/lib.rs` | 812 | モジュールの宣言・`BootAssets` の組み直し 2 行 |
| `crates/areka-runtime/src/skin_switch.rs` | 171 | `SwapFinish::Shell` に `tooltips` |
| `crates/areka-runtime/src/frame/switch.rs` | 941 | 受け渡しと `finish_shell` の入れ替え（約 6 行。分けは要らない） |
| `crates/areka-runtime/src/frame/attach.rs` | 599 | `BootAssets` を開く所の 1 行 |
| `crates/areka-runtime/src/frame/wiring.rs` | 463 | `shell_tooltips` の欄と読み口・`PropertyTables` の欄 |
| `crates/areka-runtime/src/session_hooks.rs` | 85 | `seat_leaving` と `NO_BODY` の答え |
| `crates/areka-sylphya/src/{lib,key,kvs,reader,guardian}.rs` | 42・429・331・215・523 | 公開・`selector_text`・`Rejected`・`register_set`・受け手への分岐 |
| `crates/areka-ghost/src/{prop_write_queue,host_request_sink}.rs` | 122・192 | `Rejected` の腕（`debug!` と、断った答え） |
| `crates/areka/src/mcp/set_property.rs` | 432 | `Rejected` の腕 |
| `crates/areka/src/mcp/set_property_tests.rs`・`crates/areka-ghost/src/{prop_write_queue,host_request_sink}_tests.rs` | — | `Rejected` の行を足す |
| `crates/areka-session/src/{ghost_session,ghost_session_runtime,hooks,seat_closing}.rs` | 790・257・148・637 | モジュールの宣言・登録・`seat_leaving` の中身 |
| `crates/areka-session/src/shell_balloon_switch.rs` | 484 | `accept_skin_with` で刻みを 1 回起こす 1 行 |
| `crates/areka/src/tick_gate_config_producers_tests.rs` | — | `AREKA_PRODUCERS` に `shell_balloon_switch.rs` の 1 行と `reactor/tooltip.rs` の 1 行（要素の数は 65 → 67。`msix-notification-listener` も足すなら、後に着地する方が合わせる） |
| `crates/wintf/src/ecs/window/{window_band,window_beside}.rs` とテスト | 330・— | `BandCeiling` と、Enter・Raise の挿入位置・並べ直しの見送り |
| `crates/areka-kanade/src/msg.rs` | 759 | `KanadeMsg::ReferencedResourceQuery` と中身の型 |
| `crates/areka-kanade/src/actor.rs` | 964 | 腕を 4 行足す（968 行） |
| `crates/areka-kanade/src/actor_resources.rs` | 134 | `answer_referenced` |
| `crates/areka-kanade/src/schedule/resources.rs` | 339 | 許可の表に `tooltip`・Reference つきの組み立て・一覧のテスト |
| `crates/areka-input/src/lib.rs` | 676 | `pub mod tooltip_port` |
| `crates/areka-input/src/{cursor_answer,bindings}.rs` | — | 避ける範囲を決めるための、カーソルの大きさの読み取り |
| `crates/areka-input/src/char_watch.rs` | 663 | 番の進め 2 か所・`send_rest` からの機会 1 か所・子モジュールの宣言 |
| `crates/areka-input/Cargo.toml` | — | `areka-actor` を `[dependencies]` へ移す |
| `crates/areka-reactor/src/{api,lib}.rs` | 533・33 | `TooltipDescription`（矩形は今ある `ScreenRect` を使う） |
| `crates/areka-reactor/src/reactor_thread/{mod,menu}.rs` | 623・749 | `Stage.tooltip` と仕事の振り分け・窓の数え方 |
| `crates/areka-reactor/src/{foundation_tests.rs,reactor_thread/reactor_thread_tests.rs}` | 730・569 | 2 種類になる `PartDescription` の照合 |
| `crates/tool-bindings/src/areka-reactor.txt`・`crates/areka-reactor/src/bindings.rs` | — | 選んだ種類の束縛（生成物） |
| `crates/areka/src/reactor/{mod,env,trial}.rs` とその `_tests.rs` | 26・140・559 | 口の据え付け・筋書き `tooltip:x,y` |
| `crates/areka/src/menu/tray_open_tests.rs`・`crates/areka/src/reactor/trial_tests.rs` | — | `PartDescription` の照合が 1 種類で済まなくなる所 |
| `BootAssets`・`ShellAssets`・`SwapFinish::Shell` を組むテストの支え | — | 欄を 1 つ足す: `areka-runtime` の `frame_test_support.rs`・`skin_facts_copy_tests.rs`・`assets_alias_tests.rs`・`frame/scope_delta_tests.rs`、`areka-input` の `balloon_test_support.rs`、`areka` の `runtime_tests/spine.rs`・`runtime_tests/frame/switch*_tests.rs` |
| `doc/ssp-mcp/areka-tools.md` | — | `set_property` の答えの表に断りの行を足す（テストがこの表と突き合わせる） |
| `doc/compat-architecture.md` §8・網羅台帳 7 行（`property.toml` 5・`assets.toml` 1・`shiori.toml` 1）・`roadmap-draft.md` の `owner_count` | — | 実装のときだけ変える |

「—」は行数が上限から遠いか、生成物・文書のもの。

## System Flows

### 出す機会から表示まで

```mermaid
sequenceDiagram
    participant Watch as char watch
    participant Turn as TooltipTurn
    participant Kanade as kanade
    participant Desk as TooltipDesk
    participant Part as TooltipPart
    Watch->>Kanade: OnMouseHover
    Watch->>Turn: opportunity
    Turn->>Turn: switching and foundation check
    alt definition exists
        Turn->>Desk: show
    else no definition
        Turn->>Kanade: tooltip query with references
        Kanade-->>Turn: answer
        Turn->>Desk: show when still in the same stay
    end
    Desk->>Part: open job
    Part-->>Desk: opened or failed
    Turn->>Desk: progress
    Watch->>Turn: end cause on a later tick
    Turn->>Desk: hide
```

- `OnMouseHover` と `tooltip` は同じ送り口（`MouseWiring` の `sender`）からこの順に送る。受け手は 1 本の線なので、届く順も同じ。
- `OnMouseHover` を送れなかったとき（kanade が止まっている）は、機会にしない。

### 番の状態

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Idle: opportunity refused
    Idle --> Asking: no definition
    Idle --> Opening: definition
    Asking --> Opening: text answered
    Asking --> Idle: no text or failed or end cause
    Opening --> Shown: opened
    Opening --> Idle: failed or end cause
    Shown --> Idle: end cause or closed
```

毎刻みの順（`watch_seat` の中）: 出入りを決める → **番を進める** → 止まりの時計を進める（期限なら機会）。番を進める順は、状態で分ける。

- **Asking**: 消すきっかけを先に見る。離れたのと答えが届いたのが同じ刻みなら、答えを捨てる（要件 3.5）。
- **Opening**: `progress` を先に読み、`Shown` か `Failed` を記録してから、消すきっかけを見る。土台の結果を汲む系は見張りの後に走るので、開いた知らせは次の刻みで読むことになる。きっかけを先に見ると、出たものを `ended_before_shown` と記録したり、失敗の警告を落としたりする。
- **Shown**: 消すきっかけを先に見て、残っていれば `progress` を読む。

`Shown` と記録される刻みは、実際に出た刻みより遅れうる。消す時機には影響しない。

| 今の状態 | 出来事 | 次 | すること |
| --- | --- | --- | --- |
| Idle | 機会・切り替えか終了の途中 | Idle | 理由 `leaving` を記録 |
| Idle | 機会・土台が使えない／起動中 | Idle | 理由を記録。問い合わせない |
| Idle | 機会・定義に文字が在る | Opening | `show` |
| Idle | 機会・定義に無い | Asking | `tooltip` を送る |
| Asking | 答え＝空でない文字 | Opening | 今のカーソルの点で `show` |
| Asking | 答え＝空・204 | Idle | 理由 `no_answer`。警告しない |
| Asking | 答え＝送らなかった | Idle | 理由 `not_sent` |
| Asking | 失敗（通信・時間切れ） | Idle | `warn!`（スコープ・当たり判定名・理由） |
| Asking | 返事の線が切れた（kanade が終わった） | Idle | 理由 `not_sent`。ふつうの終了でも起きるので警告しない |
| Opening | `Shown` | Shown | 出したと記録 |
| Opening | `Failed` | Idle | `warn!`（理由） |
| Shown | `Failed` | Idle | `warn!`（理由）。機会の記録は、出したときに済んでいる |
| Opening・Shown | `Closed` | Idle | 自分で消えた・別の求めに替わったと記録（`cause` は `Dismissed`）。Opening なら、先に機会の理由 `ended_before_shown` を記録 |
| Asking | 消すきっかけ | Idle | 受け口ごと番を捨てる |
| Opening・Shown | 消すきっかけ | Idle | `hide` |

消すきっかけと読む所（上から順に見て、最初の 1 つを理由にする）:

| きっかけ | 読む所 | 要件 |
| --- | --- | --- |
| 席が無くなった | `seats_in_map::<MouseWiring>` に番の席が無い | 5.5 |
| 切り替え・終了の始まり | `leaving(world, seat)`（SeatLeaving の節の 3 つの印のどれか） | 5.5・3.8 |
| 窓が隠れた・閉じた | `WindowHidden`・見張りの表から窓が消えた | 5.5 |
| ボタンを押した | `Over.pressed`、または `MouseWiring.buttons_held` | 5.5・6.11 |
| メニューが開いた・席の知らせを閉じた | `MouseWiring::is_closed` | 5.5 |
| 当たり判定か窓を出た | 見張りの表に窓が無い、または `rest.spent` が偽 | 5.5・3.5 |

- **同じ滞在の決め方**: 機会の刻みに `rest.spent` が真になる。当たり判定の名前が替わるか窓を出ると、`plan_hover` が偽へ戻すか表から消す。見張りは毎刻み走るので、`spent` が真のままなら同じ滞在。1 回の刻みの間に出て戻ったときは、`OnMouseLeave` も送られないので同じ滞在のまま。
- **サーフェスが替わったとき**: `plan_hover` はカーソルが動くまで当たり判定を解き直さないので、番も続く。窓の位置と大きさは見ない。
- **出す前にサーフェスが替わったとき**: `send_rest` は当たり判定を解き直して文字を決めるが、`HoverState.region` は替えない。当たり判定の名前が替わっていれば、カーソルが次に動いた刻みに「前の名前を出て、今の名前に入った」になり、ツールチップは消える。新しい滞在なので、また止まれば出る（要件 5.2・5.7）。
- **時間**: 番は期限を持たない。
- **切り替えの途中の機会**: `leaving` が真の間に来た機会でも出さない。出すと次の刻みで消えるため。その滞在の 1 回は使ったものとする（下の「設計の話し合いで決めた点」の 2）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 3 つの見出しを読む | TooltipBrace・ShellTooltipTable | `build_shell_tooltips`・`heading_scope` | 読み込み |
| 1.2 | 最初の `,` で分け、空白を残す | TooltipBrace | `Token::Brace.raw`・`TooltipBrace.lines` | 読み込み |
| 1.3 | 読めない行の警告 | ShellTooltipTable | `RowReason` | 読み込み |
| 1.4 | 読めない見出しの警告 | ShellTooltipTable | `TooltipIssue::HeadingUnreadable` | 読み込み |
| 1.5 | 重なった行 | ShellTooltipTable | `TooltipIssue::RowReplaced` | 読み込み |
| 1.6 | 大小を区別しない・綴り | ShellTooltipTable・ShellTooltipProps | `by_name`・`SetRequest.raw_key` | SET |
| 1.7 | 使われない名前も入れる | ShellTooltipTable | 突き合わせをしない | 読み込み |
| 1.8 | ほかの読み取りを変えない | TooltipBrace | `ShellText.tooltip_braces` だけが増える | 読み込み |
| 2.1 | 定義が在れば問い合わせない | TooltipTurn | `by_name` | 出す機会 |
| 2.2 | 無ければ問い合わせる | TooltipTurn・ReferencedQuery | `ReferencedResourceQuery` | 出す機会 |
| 2.3 | 消した定義は無いのと同じ | ShellTooltipTable・TooltipTurn | `set_by_name` が行を消す | 出す機会 |
| 2.4 | 文字が無ければ出さない | TooltipTurn | 状態の表 | 番の状態 |
| 2.5 | スコープごとに分ける | ShellTooltipTable | 鍵がスコープ | 出す機会 |
| 3.1 | Reference 6 つで 1 回 | TooltipTurn・ReferencedQuery | `tooltip_references` | 出す機会 |
| 3.2 | `OnMouseHover` が先 | TooltipTurn | 同じ `sender` | 出す機会 |
| 3.3 | 待つ間も止めない | TooltipTurn | `ReplyReceiver::try_recv` | スレッド |
| 3.4 | 同じ滞在なら出す | TooltipTurn | 状態の表 | 番の状態 |
| 3.5 | 終わった滞在の答えを捨てる | TooltipTurn | 受け口ごと捨てる | 番の状態 |
| 3.6 | 空・204 は警告なし | TooltipTurn | 状態の表 | 番の状態 |
| 3.7 | 失敗を記録 | TooltipTurn・ReferencedQuery | `ResourceOutcome::Failed` | 番の状態 |
| 3.8 | 答えられない間は送らない | ReferencedQuery・TooltipTurn | 答え `None`・`leaving` | 出す機会 |
| 3.9 | 台本として再生しない | ReferencedQuery | 運行の状態機械を通らない | 出す機会 |
| 4.1 | 件数 | ShellTooltipProps | `count` | 読み |
| 4.2 | 番号で読む | ShellTooltipProps | `by_index` | 読み |
| 4.3 | 名前で読む | ShellTooltipProps | `by_name` | 読み |
| 4.4 | 名前で SET | SetHandler・ShellTooltipProps | `set_by_name` | SET |
| 4.5 | 空の SET で消す | ShellTooltipTable | `set_by_name`・`set_by_index` | SET |
| 4.6 | 番号で SET | ShellTooltipTable | `set_by_index` | SET |
| 4.7 | 読めなければ値なし | ShellTooltipProps | `PullSource::read` が `None` | 読み |
| 4.8 | 断って警告 | SetHandler | `WriteOutcome::Rejected`・`property_set_rejected` | SET |
| 4.9 | 読み直しまで保つ | ShellTooltipTable・ShellLoadPath | `replace_from`・`RuntimeWiring` の寿命 | 入れ替え |
| 4.10 | 次の機会から使う | TooltipTurn | 機会のときだけ表を引く | 出す機会 |
| 4.11 | どの道からも同じ | SetHandler | 番人の 1 か所で分岐 | SET |
| 4.12 | `count`・`name` は断る | SetHandler | 受け手を登録しない | SET |
| 4.13 | ゴーストごとに分ける | ShellLoadPath | 席ごとの `RuntimeWiring` | SET |
| 5.1 | 止まりの 1 倍で出す | TooltipTurn | `send_rest` から呼ぶ | 出す機会 |
| 5.2 | 1 滞在 1 回 | TooltipTurn | `RestClock.spent` | 番の状態 |
| 5.3 | 当たり判定の外・透けた所 | TooltipTurn | `send_rest` の早い戻り | 出す機会 |
| 5.4 | 押している間・送れない場面 | TooltipTurn | `plan_rest`（今のまま） | 出す機会 |
| 5.5 | 消すきっかけ | TooltipTurn・SeatLeaving | `EndCause` | 番の状態 |
| 5.6 | 時間・移動・窓の変化で消さない | TooltipTurn・TooltipPart | 期限を持たない・M4 | 番の状態 |
| 5.7 | サーフェスの替わり | TooltipTurn | `send_rest` の解き直し | 出す機会 |
| 5.8 | トーク中も同じ | TooltipTurn・ReferencedQuery | トークの有無を見ない | 出す機会 |
| 6.1 | `\n` と改行の文字 | TooltipTurn | `display_text` | 表示 |
| 6.2 | ほかは字のまま | TooltipTurn | `display_text` | 表示 |
| 6.3 | 出どころによらず同じ | TooltipTurn・ShellTooltipTable | 表は直す前の文字を持つ | 表示 |
| 6.4 | 余白 | TooltipPart | 余白 9,6,9,8・M5 | 表示 |
| 6.5 | 幅 320 で折り返す | TooltipPart | M5 | 表示 |
| 6.6 | 作業域に収める | TooltipPart・TooltipPlace | `max_height`・M5 | 表示 |
| 6.7 | カーソルと重ねない・拡大率 | TooltipTurn・TooltipPlace | `TooltipRequest.avoid`・M7・M10 | 表示 |
| 6.8 | 負の座標 | TooltipPlace | `i32` のまま計算・M6 | 表示 |
| 6.9 | 前面を変えない・手前 | TooltipPart・BandCeiling | M2・M8 | 表示 |
| 6.10 | 余分な出入りを送らない | TooltipPart | マウスを通す窓・M1 | 表示 |
| 6.11 | 1 回目の押下 | TooltipPart・TooltipTurn | M3 | 表示 |
| 7.1 | 使えなければ出さない | TooltipDesk・TooltipTurn | `TooltipReady::Unavailable` | 番の状態 |
| 7.2 | 理由を 1 回だけ | TooltipDesk | `said` | 番の状態 |
| 7.3 | 問い合わせない・ほかは働く | TooltipTurn・ShellTooltipProps | 問い合わせの前に `ready` | 出す機会 |
| 7.4 | 起動中の機会は使い切る | TooltipTurn・TooltipDesk | `TooltipReady::Starting` | 出す機会 |
| 7.5 | 出す失敗を記録して続ける | TooltipTurn | `TooltipProgress::Failed` | 番の状態 |
| 7.6 | 利用者に知らせない | TooltipTurn・TooltipDesk | 記録だけ | — |
| 8.1 | 出して結果を返す | TooltipPort・TooltipPart | `show`・`progress` | 表示 |
| 8.2 | 自分のものだけ消す | TooltipPort・TooltipPart | `hide` と `TooltipId` | 表示 |
| 8.3 | 同時に 1 つ | TooltipDesk・TooltipPart | 前のものを消してから出す | 表示 |
| 8.4 | 意味を知らない | TooltipPart | `TooltipDescription` は文字と矩形だけ | 表示 |
| 8.5 | 時機を決めない | TooltipPart | 土台の停止のときだけ自分で消す | 表示 |
| 8.6 | 種類を見せない | TooltipPart | 公開の型に種類の名を出さない | 表示 |
| 9.1 | 機会の記録 | TooltipTurn | `shell_tooltip_opportunity` | ログ |
| 9.2 | 警告は読み込み 1 回につき 1 回 | ShellTooltipTable・ShellLoadPath | `build_shell_tooltips` を呼ぶのは 1 か所 | 読み込み |
| 9.3 | 決定論のテスト | Testing Strategy | 偽の口・偽の時計 | — |
| 9.4 | 実機の確かめ | 実機の測り | M1〜M11 | — |
| 9.5 | 上の画面のずれを直す | TooltipPlace | M6 | — |
| 9.6 | 網羅台帳 7 行 | 実装の順 | 実装のとき | — |
| 9.7 | §8 の行 | 実装の順 | 実装のとき | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|--------------|--------|--------------|------------------|-----------|
| TooltipBrace | areka-parsers | ブレスを原文のまま写す | 1.1・1.2・1.8 | lexer (P0) | Service |
| ShellTooltipTable | areka-runtime | 定義リスト | 1・2.5・4 | TooltipBrace (P0) | Service, State |
| ShellLoadPath | areka-emo-present・areka-runtime | 表を席へ運び、入れ替える | 4.9・4.13・9.2 | ShellTooltipTable (P0) | State |
| SetHandler | areka-sylphya | 名前での書きを受け手へ渡す | 4.4〜4.8・4.11・4.12 | 番人 (P0) | Service |
| ShellTooltipProps | areka-session | 5 行の読み手と受け手 | 4 | SetHandler・ShellTooltipTable (P0) | Service |
| ReferencedQuery | areka-kanade | Reference つきの 1 件の GET | 3 | shiori の線 (P0) | Event |
| SeatLeaving | areka-runtime・areka-session | 切り替え・終了の始まりを答える | 5.5・3.8 | SessionHooks (P0) | Service |
| TooltipPort | areka-input | 描く所への口 | 7・8 | — | Service |
| TooltipTurn | areka-input | 番の状態機械 | 2・3・5・6.1〜6.3・6.7・9.1 | 上の全部 (P0) | State |
| TooltipDesk | areka | 口の中身 | 7・8 | Foundation (P0) | Service, State |
| TooltipPart・TooltipPlace | areka-reactor | WinUI3 で描く | 6・8 | 土台の窓 (P0) | Service |

### 読み込み

#### TooltipBrace（areka-parsers）

```rust
/// tooltipブレス 1 つの転記。
#[derive(Clone, Debug, PartialEq)]
pub struct TooltipBrace {
    /// 見出しの原文（例 `sakura.tooltips`）。
    pub heading: String,
    /// 本体の行の原文（両端の空白だけを除く・登場順）。
    pub lines: Vec<String>,
}

pub(crate) fn tooltip_brace(header: &[String], raw: &[String]) -> Option<TooltipBrace>;
```

- 今の字句分けは `,` の前後の空白を捨て、`[` と `]` の間の `,` では分けない。そのため `Token::Brace` に `raw: Vec<String>` を足す。中身を入れるのは、見出しの先頭の欄が `.tooltips` で終わるブレスだけで、ほかは空にする（ほかのブレスでは確保が増えない）。
- 字句分けの中では、開いているブレスの本体の 1 行を「行の番号・原文の借用・欄」の組で持つ。`}` の抜けで本体を途中で切る今の処理（`split_off`）が、原文も同じ位置で切るため。ブレスの外の行も同じ組で持ち、見出しを選ぶ `pick_heading` の引数もこの形にそろえる。
- `is_brace_name` に `.tooltips` を足す。今は、後ろに `{` の無い行（例 `surface5`）の次に tooltipブレスが来ると、その行が tooltipブレスの見出しに選ばれ、tooltipブレスの有無で面の定義が変わる。足すとこれが無くなる（要件 1.8）。tooltipブレスの `}` が抜けていても、サーフェスの読み取りは変わらない。崩れの記録には、その見出しと行の番号が出る。
- **限り**: サーフェスのブレスの `}` が抜けていて、後ろに tooltipブレスが来るときは、次のブレスの始まりを区切りにする今の字句分けの働きで、サーフェスが 1 つ多く読めることがある。どのブレスが続いても同じなので、直さない。
- `//` で始まる行は注として捨てられるので、当たり判定名が `//` で始まる行は読めず、記録も出ない。`{` だけ・`}` だけの行はブレスの区切りになる（`{,文` や `},文` はふつうの行として読む）。本体の途中に在ると、`}` は後ろの行を、`{` は見出しに選ばれた手前の行と後ろの行を失わせ、崩れの記録が出る。本体の最初の `{` は、記録なしに読み飛ばす。どれも今の字句分けの限りとして残す。

#### ShellTooltipTable（areka-runtime）

```rust
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipEntry {
    /// 書かれた綴り。
    pub name: String,
    /// 改行に直す前の文字。
    pub text: String,
}

/// SET を断った理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TooltipSetError { EmptyName, IndexOutOfRange }

/// 定義リストの取っ手。複製は同じ表を指す（Send + Sync）。
#[derive(Clone, Default)]
pub struct ShellTooltipTable { /* Arc<RwLock<BTreeMap<u32, Vec<TooltipEntry>>>> */ }

impl ShellTooltipTable {
    pub fn count(&self, scope: u32) -> usize;
    pub fn by_index(&self, scope: u32, index: u32) -> Option<TooltipEntry>;
    pub fn by_name(&self, scope: u32, name: &str) -> Option<TooltipEntry>;
    pub fn set_by_name(&self, scope: u32, name: &str, text: &str) -> Result<(), TooltipSetError>;
    pub fn set_by_index(&self, scope: u32, index: u32, text: &str) -> Result<(), TooltipSetError>;
    /// 中身を `other` の中身に入れ替える（取っ手はそのまま）。
    pub fn replace_from(&self, other: &ShellTooltipTable);
}

/// 転記から表を作り、読めない所を警告に残す（失敗しない）。
pub(crate) fn build_shell_tooltips(braces: &[TooltipBrace]) -> ShellTooltipTable;
```

- 名前の突き合わせはどれも `eq_ignore_ascii_case`。`name` の引数に渡した綴りは、行を足すときだけ `TooltipEntry.name` になる。替えるときは今の綴りと位置を保つ。
- `text` が空の SET は行を消し、後ろを詰める。`set_by_name` で行が無ければ `Ok(())` で何もしない。`set_by_index` は、空の文字でも範囲の外なら `IndexOutOfRange`。
- 錠は 1 回の読み書きの間だけ持ち、持ったまま外を呼ばない。poison でも中身で続ける（`BalloonPropsTable` と同じ）。
- 読み取り: 行の最初の `,` で 2 つに分ける。前は両端の空白を除いて名前、後ろは手を付けずに文字とする。スコープは `heading_scope(heading, ".tooltips")` で読む（`char0` はスコープ 0、`char1` は 1 と同じリストに入る）。

| 記録（どれも `warn!`・`target` は既定） | 欄 |
| --- | --- |
| `shell_tooltip_heading_unreadable` | `heading` |
| `shell_tooltip_row_unreadable` | `heading`・`line`・`reason`（`NoComma`・`EmptyName`・`EmptyText`） |
| `shell_tooltip_row_replaced` | 使わなかった先の行の `heading`・`line` |

#### ShellLoadPath

- `ShellTarget::tooltip_braces()` → `build_shell_assets` が `build_shell_tooltips` を 1 回呼び `ShellAssets.tooltips` へ → 起動は `BootAssets.tooltips`、切り替えは `SwapFinish::Shell { tooltips, .. }`。採寸の静かな読みはこの関数を通らないので、警告は読み込み 1 回につき 1 回になる。
- **起動**: `RuntimeWiring::new` が `BootAssets.tooltips` の取っ手をそのまま持つ。装着の相を待たないので、装着より早い SET を上書きしない。
- **シェルの切り替えと読み直し**: `finish_shell` が `replace_from` で中身を入れ替える。取っ手は替えないので、登録した読み手は同じ表を見続ける。受理から差し替えの間の SET は、読み直しで戻る。
- **SHIORI だけの読み直し**: `RuntimeWiring` が残るので、SET の結果も残る。
- **ゴーストの起動・切り替え・読み直し**: `RuntimeWiring` が新しくなるので、表も新しい。
- 読み口は `RuntimeWiring::shell_tooltips(&self) -> &ShellTooltipTable`、登録用は `PropertyTables.shell_tooltips`。
- 合成シェルでは、借りる側のシェル自身の tooltipブレスだけを読む。貸す側のブレスは `shell_weave_read.rs` で捨て、読めない行の警告も出さない。

### プロパティ

#### SetHandler（areka-sylphya）

```rust
/// 名前での書き 1 件。
pub struct SetRequest<'a> {
    /// 読んだ名前（半角の英字は小文字）。
    pub path: &'a PropPath,
    /// 書かれた綴りのままの名前。
    pub raw_key: &'a str,
    pub value: &'a str,
}

/// 値を住み場所に置かず、自分で受ける受け手。
///
/// 番人のスレッドで呼ばれる。約束: ほかのスレッドの返事を待たない・sylphya を呼び戻さない。
/// 断るときは何も変えず、理由（英語の短い句）を返す。
pub trait SetHandler: Send + Sync {
    fn set(&self, request: SetRequest<'_>) -> Result<(), &'static str>;
}

impl SylphyaReader {
    /// 名前の形に書きの受け手を登録する（同じ形は置き換え・複製どうしと番人で分け合う）。
    pub fn register_set(&self, shape: PullShape, handler: Arc<dyn SetHandler>);
}

/// 点付きの名前の `at` 番目の区切りの、括弧の中の書かれた綴り。
pub fn selector_text(raw_key: &str, at: usize) -> Option<&str>;

pub enum WriteOutcome { Written, Refused, Rejected(&'static str), Failed(WriteFailed), Withheld }
```

`selector_text` は、`parse_dotted` と同じ区切りの関数を使う（括弧の中の `.` の扱いを 1 か所にするため）。

番人の決まり:

1. 分岐するのは `SylphyaMsg::Write` のうち、書き手が `Writer::ByName`・書く鍵がちょうど 1 つ・消す鍵が無いものだけ。`Kvs::set` はいつもこの形になる。
2. 鍵を読み、形に受け手が在れば、鍵の表より先に受け手へ渡す。受け手が無ければ今までどおり。鍵の表・`classify_set`・`SET_EFFECTIVE` は変えない。
3. 層が `PersistScope::Ghost` でなければ受け手を呼ばず、`Rejected("this property can be written only to the ghost layer")` を返す。台本と SHIORI は今もゴーストの層で書き、MCP の既定もゴーストの層。
4. 断ったときは番人が `warn!`（`event = "property_set_rejected"`・`asker`・`key`・`reason`）を 1 件だけ残す。`key` は書かれた綴り。値は載せない。
5. 名前として読めない鍵（`u32` を越える番号など）は、今の `Refusal::Unreadable` の警告で断られる。要件 4.8 の「プロパティ名を警告として記録する」はこれで満たす。
6. ファイルに書かないので、読み取りだけの走りでも受ける。

受け手の答えを読む所:

| 所 | `Rejected` の扱い |
| --- | --- |
| 台本（`prop_write_queue.rs`） | `debug!`（警告は番人が出し済み） |
| SHIORI（`host_request_sink.rs`） | `Refused` と同じ断りの答え |
| MCP（`set_property.rs`） | `NG:<理由>; nothing was written`。文書の答えの表には、理由ごとに 1 行ずつ書く（テストが表の行を字のまま突き合わせるため） |

- 台本の「SET の後の GET」の順は、今の書きの列の待ち合わせが守る。受け手は番人の中で終わるので、待ち合わせが済めば読める。
- `SylphyaMsg::Set`（返事の無い書き）は、本番の呼び手を見つけられなかった（テストだけが使う）。分岐を足さない。
- 今ある速い住み場所（`FastHome`）も名前で書ける口だが、使わない。書きの失敗が `error!` の「書けなかった」になり、綴りも渡らず、「錠なしで読む」という約束にも合わない。

#### ShellTooltipProps（areka-session）

```rust
/// 5 つの形を読み口へ登録する（`rewire_runtime_consumers` から・同期）。
/// `None`（毎フレームの配線が無い起動）は空の表で登録する。
pub(crate) fn wire(reader: &SylphyaReader, table: Option<ShellTooltipTable>);
```

| 形 | 読み | SET |
| --- | --- | --- |
| `currentghost.seriko.tooltip.scope(*).textlist.count` | 件数。無いスコープは `0` | 登録しない（今の断り） |
| `….textlist.index(*).name` | ID2 番目の綴り | 登録しない |
| `….textlist.index(*).text` | ID2 番目の文字 | `set_by_index` |
| `….textlist(*).name` | 名前の定義の綴り | 登録しない |
| `….textlist(*).text` | 名前の定義の文字 | `set_by_name` |

- スコープは区切り `scope` の選択子が `ByIndex(n)` のときだけ受ける。ほかは、読みは値なし、SET は `Rejected("the scope must be a non-negative integer")`。
- **引く名前**: `textlist` の選択子が `ByName(s)` なら `s`、`ByIndex(n)` なら `n` の 10 進の文字。`textlist(007)` は `7` を引く。
- **足すときの綴り**: `selector_text` の綴りが引く名前と大小だけ違うなら、その綴り。そうでなければ引く名前。これで `textlist(Head)` は `Head`、`textlist(007)` は `7` で足される。
- `TooltipSetError` の写し: `EmptyName` → `"the region name is empty"`、`IndexOutOfRange` → `"no tooltip definition at this index"`。
- 登録は `boot_runtime` が戻った後（今の読み手と同じ所）。それより前の SET は「運行の値」として断られ、警告が残る。起動は SHIORI の読み込みを待つので実際には起きにくいが、確かめていない（「設計の話し合いで決めた点」の 3）。

### SHIORI

#### ReferencedQuery（areka-kanade）

```rust
/// Reference つきのリソース 1 件の照会。
pub struct ReferencedResourceQuery {
    pub id: ResourceId,
    /// Reference0 から順（空の文字も位置を保つ）。
    pub references: Vec<String>,
    /// `None` は、答えられる状態でないので SHIORI へ送らなかった。
    pub reply: areka_actor::ReplySender<Option<ResourceOutcome>>,
}

// KanadeMsg に足す腕
ReferencedResourceQuery(ReferencedResourceQuery)

// actor_resources.rs
pub(crate) fn answer_referenced(state: &State, shiori: &Sender<ShioriMsg>, query: ReferencedResourceQuery);
```

- 送るのは、`Phase::Steady` で、`pending_close` と `pending_change` のどちらも無いときだけ。今の `queryable` は `Steady` だけを見るが、終了と切り替えの保留中は `OnMouseHover` も送られない（`schedule/steady.rs` の `on_mouse`）。`tooltip` だけが届くのを防ぐ。今の `ResourceQuery` の門は変えない。
- 許可の表に `tooltip` を足す。今の一覧は 28 名なので 29 名になる。一覧のテストは、名前に数を入れない形へ改める。
- 応答の写しは今の `outcome_of`。400・500 は `NoContent` になり、kanade の今の警告が残る。通信の失敗と時間切れは `Failed(理由)`。
- 運行の状態機械を通らないので、答えは台本にならない。往復の間は kanade のスレッドだけが塞がる。描画・マウス・再生は別のスレッドで進む。答えが遅い間に次のイベントが遅れるのは、どの GET でも同じ。

呼び手が組む Reference は `[x, y, "0", scope, region, "0"]`。`x`・`y`・`region` は `OnMouseHover` に載せたものと同じ値。

### 入力の層

#### SeatLeaving

```rust
// SessionHooks に足す口
/// 席が終わりに入ったか（1 体の終了・全体の終了・アプリの終わり）。
pub seat_leaving: fn(&World, GhostSeatId) -> bool,
```

- 中身は `seat_closing` の `is_closing(world, seat) || app_ending(world)`。`NO_BODY` は偽。
- 番が見る `leaving(world, seat)`（`tooltip_turn.rs`）は、`SkinSwitchInFlight` が在って `kind == SkinKind::Shell`、`ghost_switch_in_flight`、`seat_leaving` のどれか。バルーンの切り替えは含めない。
- 台本の `\-` による終わりには始まりの印が無い。窓が閉じた刻みに「窓が閉じた」で消える。
- シェルの切り替えの受理は、次の刻みを起こすとは限らない。`accept_skin_with` が切り替えの印を席の表へ置いた直後に `TickWaker::new().wake()` を 1 回呼ぶ（シェルの読み直しは `request_skin_switch_with` を通らず、ここへ直に来るため）。`TickWaker` を使うファイルの一覧を固定する番人（`tick_gate_config_producers_tests.rs`）にも 1 行足す。ゴーストの切り替えと終了は、kanade の返事と台詞で次の刻みが来る。

#### TooltipPort

```rust
/// 画面の矩形（物理ピクセル・右と下は含まない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooltipRect { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TooltipRequest {
    /// 出す文字。改行の文字だけが改行になる。
    pub text: String,
    /// カーソルの点（画面を決め、左右の基準にする）。
    pub at: (i32, i32),
    /// 覆ってはならない範囲。
    pub avoid: TooltipRect,
}

/// 出したツールチップ 1 つの番号（使い回さない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TooltipId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooltipReady { Ready, Starting, Unavailable(String) }

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TooltipProgress { Opening, Shown, Closed, Failed(String) }

/// 本体が据えるツールチップの口。
#[derive(Resource, Clone, Copy)]
pub struct TooltipPort {
    /// 出す機会が来たときだけ呼ぶ（使えない理由の記録を兼ねる）。
    pub ready: fn(&mut World) -> TooltipReady,
    /// 前のものが在れば消して、新しいものを出す。
    pub show: fn(&mut World, TooltipRequest) -> TooltipId,
    /// その番号のものが出ていれば消す。替わっていれば何もしない。
    pub hide: fn(&mut World, TooltipId),
    pub progress: fn(&mut World, TooltipId) -> TooltipProgress,
}
```

- 呼ぶのは主スレッドだけ。どれも待たない。
- 口が据わっていない World は `Unavailable("tooltip_port_missing")` と同じに扱う。
- `balloon-link-hover` は、同じ crate の中から同じ 4 つを呼ぶ。避ける範囲に「語の矩形とカーソルを合わせた矩形」を渡せる。

#### TooltipTurn

```rust
/// 今の番（プロセスに 1 つ・NonSend）。
#[derive(Default)]
struct TooltipTurns(Option<TooltipTurn>);

struct TooltipTurn {
    /// 始めたときの口。資源が先に無くなっても消せるように、複製を持つ。
    port: TooltipPort,
    seat: GhostSeatId,
    window: Entity,
    scope: u32,
    region: String,
    source: TextSource,
    step: TurnStep,
}

/// `None` は、文字が決まらないまま終わったとき。
enum TextSource { None, Definition, Shiori }

enum TurnStep {
    Asking(ReplyReceiver<Option<ResourceOutcome>>),
    Opening(TooltipId),
    Shown(TooltipId),
}

/// 1 刻みぶんの、番の窓の見え方。
struct TurnSighting { seat_gone: bool, leaving: bool, hidden: bool, pressed: bool, closed: bool, same_stay: bool }

/// 消すきっかけを決める（純粋）。
fn end_cause(seen: TurnSighting) -> Option<EndCause>;
/// `\n` の 2 字と CR・CRLF を改行の文字にする（ほかは触らない・純粋）。
pub(crate) fn display_text(raw: &str) -> String;
/// カーソルの点を中心に、上下左右へ `extent` ずつ取った矩形（純粋）。
pub(crate) fn cursor_box(at: (i32, i32), extent: i32) -> TooltipRect;

/// 止まりを送れた所から 1 回呼ぶ。
fn opportunity(world: &mut World, seat: GhostSeatId, over: &Over, hit: (i64, i64), region: String);
/// 席の出入りを決めた後、止まりの時計の前に呼ぶ。番がその席のものでなければ何もしない。
fn advance(world: &mut World, seat: GhostSeatId, overs: &[Over]);
/// 席の輪の後に呼ぶ。番の席がもう無ければ終える。
fn drop_orphan(world: &mut World);
```

- `tooltip_turn.rs` は `char_watch.rs` の子モジュールにする（私有の `Over` を読むため。`cursor_answer.rs` と同じ置き方）。
- `opportunity` のときに前の番が残っていれば、先に終える（別の席の番など）。
- 定義リストは番の窓の席の `RuntimeWiring::shell_tooltips()` から引く。`RuntimeWiring` が無ければ定義なしとして進む。
- 出す点は、出す刻みの `overs` の窓の点（窓の左上＋窓の中の点）。答えを待つ間に動いていれば、動いた後の点になる。
- `extent` は、画面に出るカーソルの絵の大きさ。カーソルの絵のどこが指す点でも、絵が矩形に入る。
  - もとの大きさは `wintf::ecs::cursor::cursor_size_for_dpi(窓の DPI)`。この値には、Windows の設定の「カーソルの大きさ」が表れない。
  - 出している形が OS の標準の形なら、設定の大きさ（レジストリの `HKCU\Control Panel\Cursors` の `CursorBaseSize`・96 DPI のピクセル・標準は 32）を窓の DPI に合わせ、大きい方を使う。出すたびに読むので、areka の起動中に設定を変えても効く。使うのは 33〜256 だけで、値が無い・読めない・範囲の外なら、もとの大きさのまま。読めなかったときは、プロセスで 1 回だけ `warn!` を残す。
  - 出している形が `.cur` の絵（ゴーストのファイルと同梱の手・つかむ手）なら、設定で大きくならないので、もとの大きさのまま。形は `cursor_answer::shows_cur_picture` が答える。
  - 0 が返ったら（大きさが読めない）、96 DPI で 32 ピクセルの標準の大きさを窓の DPI に合わせて使い、`debug!` を残す。
- `buttons_held` は今 `spent` の後は読まれない。番が在る刻みだけ `advance` が読む。
- 文字は機会のときに決まる。答えを待つ間にサーフェスが替わっても、同じ滞在なら返った文字を出す。

| 記録 | 段 | 欄 |
| --- | --- | --- |
| `shell_tooltip_opportunity`（機会 1 回につき 1 件・結果が決まったとき） | `debug!` | `seat`・`scope`・`region`・`source`（`definition`・`shiori`・`none`）・`shown`・`reason` |
| `shell_tooltip_hidden` | `debug!` | `seat`・`scope`・`region`・`cause` |
| `shell_tooltip_query_failed` | `warn!` | `seat`・`scope`・`region`・`reason` |
| `shell_tooltip_cursor_size_unreadable` | `debug!` | `dpi` |
| `shell_tooltip_cursor_setting_unreadable`（プロセスで 1 回だけ） | `warn!` | `status` |
| `shell_tooltip_show_failed` | `warn!` | `seat`・`scope`・`region`・`reason` |

`reason` の語: `starting`・`unavailable`・`leaving`（以上は問い合わせていない）・`not_sent`（kanade が送らなかった）・`no_answer`（送って文字が無かった）・`query_failed`・`show_failed`・`ended_before_shown`。出したときは空。

`cause` の語: 消すきっかけの表の順に `SeatGone`・`Leaving`・`Hidden`・`Pressed`・`InputClosed`・`LeftRegion`。ほかに、次の機会が来た `Replaced` と、自分で消えたか別の求めに替わった `Dismissed`。

### 本体と土台

#### TooltipDesk（areka）

```rust
/// `part` は、結果が届いた後と、仕事を送らなかったときに空。
struct Live { id: TooltipId, part: Option<PendingOutcome>, progress: TooltipProgress }

/// 口の中身（NonSend）。
struct TooltipDesk {
    next: u64,
    /// 届いた結果は `progress` に控える（受け口からは 1 回しか取れない）。
    live: Option<Live>,
    /// 消したが、結果がまだ届かない受け口。
    closing: Vec<PendingOutcome>,
    /// 記録を出した「使えない」理由。
    said: Vec<FoundationState>,
}

/// 口と持ち物を World へ据える（`reactor::install` から 1 回）。
pub(super) fn install(world: &mut World);
```

| 土台の状態 | `ready` の答え |
| --- | --- |
| `Usable` | `Ready` |
| `Starting` | `Starting` |
| `Unavailable(理由)`・`Stopped` | `Unavailable`。`said` に無ければ `warn!`（`event = "tooltip_unavailable"`・`reason`）を 1 件残して足す |

- `show`: 土台が `Usable` でなければ仕事を送らず、番号だけを返して `progress` を `Failed` にする。土台は起動中の仕事を溜めて後で出すので、呼び手が `ready` を見忘れても、さかのぼって出ないようにするため（要件 7.4）。
- `progress`: 何度読んでも同じ答えを返す。`live` と番号が違えば `Closed`。結果が届いていれば、`Failed`・`Unavailable`・`Stopped` は `Failed(理由)`、`Dismissed` は `Closed`。届いておらず `opened()` が真なら `Shown`、偽なら `Opening`。
- 受け口を結果が来るまで `closing` に残す。先に落とすと、土台が 1 回ごとに `info!`（`reactor_outcome_discarded`）を残すため。片付けは、次の項の系が毎刻み行う。
- 知らせを汲む系（`ReactorPumped`）は見張りの後に走るので、その刻みの番は知らせを読めない。汲んだ後に走る系を 1 つ足し、`live` の進み具合が変わった刻みだけ `TickWaker` で次の刻みを起こす。変わらない刻みは起こさない。
- 仕事は 1 本の線で送った順に届く。ボタンを押した刻みは「ツールチップを消す → メニューを開く」の順になる。

#### TooltipPart（areka-reactor）

```rust
// api.rs（`ScreenRect` は今ある公開の型を使う）
/// 前面もマウスも取らない、文字だけの小さな窓の記述。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TooltipDescription { pub text: String, pub avoid: ScreenRect }

pub enum PartDescription { Menu(MenuDescription), Tooltip(TooltipDescription) }

// reactor_thread/tooltip.rs
pub(super) struct TooltipPart { /* !Send の印 */ }
impl TooltipPart {
    pub(super) fn new(report: Report) -> Self;
    pub(super) fn open(&self, host: &XamlHost, ticket: Ticket, at: ScreenPoint, tip: &TooltipDescription);
    pub(super) fn close(&self, ticket: Ticket);
    /// メニューを開く前に、出ているものを片付ける。
    pub(super) fn retire(&self);
}
/// 出ているツールチップの窓（メニューの窓に数えない）。
pub(super) fn open_hwnds() -> Vec<HWND>;

// reactor_thread/tooltip_place.rs
pub(super) struct Placement { pub left: i32, pub edge_y: i32, pub side: Side, pub max_height: i32 }
pub(super) enum Side { Below, Above }
/// 避ける範囲の下、入らなければ上、どちらも入らなければ広い側。左右は作業域へ寄せる。
pub(super) fn place(at: ScreenPoint, avoid: ScreenRect, size: (i32, i32), work: ScreenRect) -> Option<Placement>;
```

**出す手順**:

1. メニューが開いていれば断る（`Failed`）。土台の窓を動かすと、開いているメニューの基準がずれるため。前のツールチップが在れば消し、`Dismissed` で確定する。
2. `at` の画面の作業域（`MonitorFromPoint`・`GetMonitorInfoW`）と DPI（`GetDpiForMonitor`）を読む。どちらも今の束縛に在る。
3. 中身（`TextBlock`・折り返しあり）を組み、幅の上限 320・余白 左 9・上 6・右 9・下 8（DIP）で大きさを測り、物理ピクセルへ直す。
4. `place` で側・左端・高さの上限を決める。`max_height` は選んだ側の空きで、文字がこれより高ければ、下をはみ出させずに切る。空きが無ければ `None` で `Failed`。
5. 土台の窓を `(left, edge_y)` へ動かし、下に出すなら基準の下、上に出すなら上へ開く。土台の窓はマウスを通すので、カーソルの近くへ動かしてもキャラクターの窓は「出た」にならない。
6. 開いた知らせで、このスレッドの見える窓のうち、開く前には見えていなかったもの（土台・文章・設定の窓を除く）をツールチップの窓として控え、マウスを通す印を付け、`HWND_TOPMOST` を前面を取らずに当てる。どれかができなければ消して `Failed` にする。
   窓が 1 つも見つからないときも `Failed` にする。
7. 前面を取る・戻す処理（`take_foreground`・`restore_foreground`）は呼ばない。

**上げ直しで隠れない形（`BandCeiling`）**: 帯の働き（`window_band.rs` の `write_band`）は、窓を帯へ入れるときと上げるときに `HWND_TOPMOST` を挿入位置に使うので、出ているツールチップの上へ出てしまう。挿入位置を「ツールチップの窓のすぐ下」に替える。後から上げ直す形では、必ず 1 度は隠れるので採らない。

```rust
// wintf window_band.rs
/// 帯へ入れる窓・上げる窓が、その下に留まる窓を答える口。無ければ帯の最上へ出す。
#[derive(Resource, Clone, Copy)]
pub struct BandCeiling(pub fn() -> Option<WindowHandle>);

// areka-reactor（公開）
/// 出ているツールチップの窓。どのスレッドからも読める。
pub fn tooltip_window() -> Option<*mut c_void>;
```

- 控えはプロセスに 1 つの値（`AtomicIsize` など）で、reactor のスレッドが書き、主スレッドが書き込みの直前に読む。知らせを待たないので、開いた刻みの上げ直しにも効く。
- 書く順は「控えに載せる → `HWND_TOPMOST` を当てる」。主スレッドが先に書き終えれば、その後の `HWND_TOPMOST` がツールチップを上へ戻す。載った後に読めば、窓は下に入る。
- 主スレッドが読んでから書くまでの間に、控えへ載せて `HWND_TOPMOST` を当て終わると、窓がツールチップの上へ出る。だから、`HWND_TOPMOST` で書いた後は控えを読み直し、ツールチップが在れば、その下へ入れ直す。
- 上限に使うのは、自分のプロセスの、帯に入っている窓だけ。まだ帯に入っていない窓のすぐ下へ入れると、書いた窓が帯から出てしまう。消せずに控えに残った番号は、窓が消えた後に別のアプリの窓が使い回すことがある。書く窓のどれかが上限の窓と同じときも使わない。
- 1 回の指令の途中で挿入位置が替わったら、全部の窓をもう 1 度書き、奥から手前の並びを保つ。
- **限り**: 上の 2 つ目の順で入れ直すまでの間と、WinUI が窓を見せてから控えへ載せるまでの間に上げ直しが来ると、ごく短い間だけ隠れる。無くすには 2 つのスレッドの間の錠が要り、主スレッドが待つことになるので採らない。
- `window_beside.rs`: ほかのアプリの最前面の窓の隣（手前か奥）に座る窓は、書くとツールチップの手前へ出る間、並べ直しを見送り、ツールチップが消えてから行う。見送るのは、帯の最上へ出す Enter と、ツールチップより手前に居る窓の直後へ置く書き込みで、書く前と、書いた後の確かめの両方で見る。ツールチップの直後か、それより奥の窓の直後へ置く書き込みは見送らない。
- 奥に座る窓は、ツールチップの直後へ置いても、間にほかのアプリの窓が無ければ「相手の奥」になる。それでも見送るのは、書く間にツールチップが消えると挿入位置を断られ、直らないまま警告が残るため。防ぐには、断られたときの直し方がもう 1 つ要る。
- 控えは、消して窓が画面から無くなったとき・閉じた知らせ・部品を落とすときに空にする。消えた窓の番号が残っていて `SetWindowPos` が断られたら、控えを読み直し、無ければ `HWND_TOPMOST` で書き直す。
- 使うのは Enter と Raise の 1 回目の書き込みだけ。Leave と、帯の外へ戻す書き込みは変えない。上限の窓が無いときの書き込みは今と同じ。
- 口は `reactor::install`（`attach`）が `TooltipPort` と一緒に据える。`areka-reactor` も wintf も、互いを引かない。

**土台の窓とメニューの分け合い**: 土台の窓は今の 1 つを使う。収める範囲（作業域か画面全体）は、メニューもツールチップも開くたびに当てるので混ざらない。`Job::Open` がメニューなら先に `tooltip.retire()` を呼ぶ。`menu.rs` の `thread_popups` は `tooltip::open_hwnds()` も除く。除くのはこの 1 か所だけにする。最前面の言い直しと、指している行の知らせ（`open_stages`）が、どちらもこの関数を使うため。控えは閉じた知らせで消すので、同じ窓がメニューに使い回されてもメニューとして数えられる。`Job::Close` は両方の部品へ渡し、番号の合う方だけが動く。

**種類の仮の答え**: `Flyout`（`ShowMode = Transient`・枠の様式を差し替え・開閉の動きなし・送りの部品は止める）。前面を取らずに 20 回出た記録が `completed/reactor-foundation/brief.md` に在るのは、この種類だけだから。次の候補は `Popup`（外を押しても消えない設定）、その次は `ToolTip`。種類を知るのは `tooltip.rs` だけで、替えても公開の型は変わらない。束縛には、選んだ種類・`TextBlock`・大きさの測り・枠の様式の名前と、窓の印を読み書きする `GetWindowLongPtrW`・`GWL_EXSTYLE` を足す。3 種類の名前が winmd に在ることは確かめたが、束縛は作っていない。測りの後で、選ばなかった種類の名前を指示書から外す。

**カーソルの下に来たときの備え（W1）**: 2 段にする。

- 出すとき: `place` は避ける範囲と重ならない場所だけを返す。だから出た瞬間にカーソルの下に来ない。
- 出した後: カーソルが当たり判定の中を動いてツールチップの上へ来ることがある。窓に `WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE` を足し、マウスを下のキャラクターの窓へ通す。`WS_EX_TRANSPARENT` だけでは DirectComposition の窓は通らず、`WS_EX_LAYERED` を足すと通ることは、キャラクターの窓で確かめてある（`crates/wintf/src/win_style.rs` の `apply_layered_companion`）。WinUI3 の窓でも同じになるかは確かめていない。
- `WM_NCHITTEST` に `HTTRANSPARENT` を返す手は使わない。別のスレッドの窓へは通らないため。

### スレッドの持ち分

| スレッド | 持つもの | してはならないこと |
| --- | --- | --- |
| 主スレッド | 番・`TooltipDesk`・表の読み | 答えや表示を待つ |
| 番人（`sylphya`） | 受け手の呼び出し・表の書き | ほかのスレッドの返事を待つ |
| kanade | `tooltip` の往復 | — |
| reactor | WinUI3 の部品と窓 | 番や SHIORI を知る |
| 台本の書きの列・MCP の仕事 | `Kvs::set` の返事を待つ | 表へ直に書く |

## Error Handling

| 起きること | 扱い | 記録 |
| --- | --- | --- |
| tooltipブレスの行・見出しが読めない | その行・そのブレスだけを飛ばす | `warn!` |
| SET の番号・名前・スコープ・層が合わない | 何も変えない | `warn!` 1 件（番人） |
| 土台が使えない | 問い合わせず、出さない | 理由ごとに `warn!` 1 件 |
| 土台が起動中 | 出さず、その滞在の 1 回を使う | `debug!` |
| 問い合わせの通信の失敗・時間切れ | 出さない | `warn!` |
| SHIORI のエラー応答 | 空の答えと同じ | 今の `shiori_error_response` だけ |
| 部品が開かない・マウスを通せない | 消して続ける | `warn!`（番）と土台の `error!` |
| 部品が自分で消えた | 番を終える。同じ滞在では出し直さない | `debug!` |

ダイアログ・台詞・告知は出さない。

## 実機の測り

**M1〜M5 を実装の最初のタスクにする**。M1〜M4 の合否が出るまで、ほかの実装へ進まない。測るのに要るのは、`TooltipPart`・`TooltipPlace`・束縛と、筋書き `AREKA_REACTOR_TRIAL=tooltip:x,y` だけで、ほかの部品を待たない。筋書きの出し方は 2 つ: 短い文・3 行の文・切れ目の無い長い文・作業域の高さを越える文を順に 70 秒ずつ置く形と、短い文を 20 回出し入れする形（`tooltip-cycle:x,y`・M2・M9 用）。実機の走りは自分の時間の上限を持ち、`areka_kanade` の詳しい記録を開く。M1〜M4 に測れない項目が在れば、合格とみなさず、止めて開発者に頼む。

| # | 調べること（研究の番号） | 仮の答え | 合格の線 | 外れたら直す所 |
| --- | --- | --- | --- | --- |
| M1 | カーソルが出たツールチップの上に来ても、出入りが乱れない（W1） | マウスを通す窓なので乱れない | 下の「M1 の測り方」 | `tooltip.rs`。下の止める決まり |
| M2 | 前面とキーの入力先（W2） | 変わらない | 20 回出し入れして `GetForegroundWindow` の値が 1 度も変わらず、ほかのアプリへの文字の入力が途切れない | `tooltip.rs`（次の種類） |
| M3 | 1 回目の押下（W3） | キャラクターに届く | 左・右・中のそれぞれで、出ている間の 1 回目の押下から、クリックの知らせ・ドラッグ・メニューが働く。各 10 回とも | `tooltip.rs`（次の種類） |
| M4 | 自分で消えない（W4） | 消えない | 60 秒置く・Ctrl を押す・当たり判定の中で動かす、のどれでも `Closed` が来ない | `tooltip.rs`（次の種類） |
| M5 | 余白・折り返し・切り方（W5） | 余白 9,6,9,8・幅の上限 320 | 100% の画面で、文字の外の余白がこの値以下。幅 320 以下。長い文が折り返す。作業域を越える文は作業域の中で切れる。測った大きさと出た窓の大きさの差が各辺 2 DIP 以内 | `tooltip.rs` の様式。差が大きければ、開いた後の実寸で置き直す |
| M6 | 主画面の上・左の画面（W6） | 合う | y が負・x が負の画面で、窓が作業域の中に在り、避ける範囲と重ならない | `tooltip_place.rs` か、土台の窓の動かし方 |
| M7 | 拡大率の違う 2 枚（W7） | 合う | 100% と 150% 以上で、M5・M6 の線を満たす | `tooltip.rs` の DPI の読み方 |
| M8 | 出した時点と、上げ直した後の重なり（W8） | キャラクターより手前 | 「常に手前に表示」のオンとオフの両方で、開いた知らせの時点でキャラクターより上。`\v` で上げ直した後と、「話すときに手前に出る」が入のゴーストが `OnMouseHover` に台詞で答えた後も、読んだすべての時点でキャラクターより上 | `tooltip.rs` の `HWND_TOPMOST` の当て方・`BandCeiling` |
| M9 | 頼んでから見えるまで（W9） | 16 ミリ秒以下（先進坑の最長） | 20 回の最長が 100 ミリ秒以下 | `tooltip.rs`。初回だけ遅いなら記録して残す |
| M10 | カーソルの絵との重なり | 設定の大きさを読むので重ならない | 標準・システムの設定で大きくしたカーソル・ゴーストの `.cur` の 3 つで重ならない | `tooltip_turn.rs` の `extent` の決め方（設定の大きさを読む） |
| M11 | メニューとの順 | 混ざらない | 出ている間に右クリックして、ツールチップが残らずメニューだけが手前に出る。20 回とも | `menu.rs` の窓の数え方・`retire` |

余白と幅の数は WinUI の公開ソースの値で、使っている Windows App Runtime の版と同じかは確かめていない。M5 で、同じ版の標準の `ToolTip` を並べて出し、違えばその値に合わせる。

**M1 の測り方**: キャラクターの当たり判定に重なる点へ筋書きで出す。カーソルを、当たり判定の中のまま、ツールチップの外から中へ入れて 1 秒止め、外へ出す。これを 1 つの種類につき 20 往復、拡大率の違う 2 枚でそれぞれ行う。

- 合格: kanade の記録 `mouse_event_sent` に、この間の `OnMouseEnter`・`OnMouseLeave`・`OnMouseEnterAll`・`OnMouseLeaveAll` が 0 件で、`OnMouseMove` がツールチップの上でも届き続け、カーソルの形も替わらない。
- 不合格: 1 件でも出入りが届く、または `OnMouseMove` が途切れる。

**候補の順と止める決まり**: `Flyout` → `Popup` → `ToolTip` の順に M1〜M4 を測り、4 つとも合格した最初の種類を採る。3 つとも M1 に合格しなければ、**実装を止めて、測った値を付けて開発者に報告する**。「ツールチップの窓の上は当たり判定の中とみなす」という直しは、滞在の決まりと `OnMouseLeave` の送り方を変えるので、開発者の決めなしに入れない。M2〜M4 に合格する種類が無いときも、同じに止めて報告する。

M6〜M11 は配線の後に測る。要件 9.4 の確かめは、M1〜M4・M6・M7 と、`AREKA_REACTOR_RUNTIME=absent` の起動（何も出ず、`tooltip_unavailable` が 1 件）で示す。

## Testing Strategy

どれも実時間を待たない。`MouseWiring::with_clock` の時計、偽の `TooltipPort`、偽の SHIORI を使う。

### 読み取りと表（areka-parsers・areka-runtime）

- 3 つの見出しがスコープ 0・1・n に入り、`xsakura.tooltips`・`char.tooltips` は警告 1 件で捨てる（1.1・1.4）。
- `Head,痛い , です` の文字が `痛い , です`、`Head[a,b],文` の名前が `Head[a`、`Head, 文` の文字が ` 文`（1.2）。
- `,` なし・名前が空・文字が空の行が、原文と理由つきの警告になり、同じブレスのほかの行は残る（1.3）。
- `Head` と `HEAD` の 2 行が 1 件になり、番号と綴りは先、文字は後。警告は先の行に 1 件（1.5・1.6）。
- 同じ文から tooltipブレスを抜いたものと、`Shell`・箱・cursorブレスが等しい。見出しと `{` の間に注の行がある形、`surface5` の直後に来る形、tooltipブレスの `}` だけが抜けた形を含む（1.8）。
- 崩れの列（行の番号を持つ）まで等しいことは、tooltipブレスを最後に置いた整った文だけで比べる。
- 合成シェルで、貸す側の tooltipブレスが借りる側の定義に混ざらず、その警告も出ない（4.9・9.2）。
- シェルを 1 回読み込むと同じ警告が 1 回だけ出て、採寸の静かな読みでは出ない（9.2）。

### プロパティ（areka-sylphya・areka-session）

- 5 行の読み。無いスコープの `count` は `0`、`scope(-1)`・`scope(x)`・範囲の外は値なし。数字だけの名前 `12` を名前として引く（4.1〜4.3・4.7）。
- 名前の SET で替わる・末尾に足される・綴り `Head` が残る。空で消えて番号が詰まる。無い名前へ空を SET しても警告が無い（4.4〜4.6・1.6）。
- 範囲の外・空の名前・整数でないスコープが、何も変えず警告 1 件（4.8）。`count`・`name` への SET は今の断りのまま（4.12）。
- 台本・SHIORI の問い合わせ・MCP の 3 つの道で、同じ SET が同じ結果になる。同じ台本の「SET の後の GET」が新しい文字を返す（4.11）。
- シェルの切り替えの後始末で中身が戻り、SHIORI だけの読み直しでは残る。2 席で混ざらない（4.9・4.13）。

### 問い合わせ（areka-kanade）

- Reference が `[x, y, "0", scope, region, "0"]` の 6 つで、`OnMouseHover` の後に届く（3.1・3.2）。
- `Steady` の外・終了の保留中・切り替えの保留中は SHIORI へ 1 通も送らず `None`（3.8）。
- 200・空の 200・204・500・通信の失敗の写し。答えで台本が起きない（3.6・3.7・3.9）。

### 番（areka-input）

- 期限の 1 ミリ秒前は機会なし、ちょうどで 1 回。止まったままでも 2 回目は無い（5.1・5.2）。
- 定義が在れば問い合わせ 0 件。SET で消した後は問い合わせる（2.1〜2.3）。
- 離れた後・押した後・入り直した後に届いた答えで `show` が呼ばれない。離れたのと答えが同じ刻みでも呼ばれない（3.4・3.5）。
- 消すきっかけのそれぞれで `hide` が 1 回（席が無くなる・3 つの始まりの印・隠れる・窓が消える・押す・メニューの門・出る）。移動・サーフェスの替わり・窓の位置と大きさの変化・長い時間では呼ばれない（5.5〜5.7）。
- 出たのと離れたのが同じ刻みなら、`shown` の記録の後に `hide` が 1 回。失敗と離れたのが同じ刻みなら、失敗の `warn!` が残る（7.5・9.1）。
- 出す前にサーフェスが替わって名前が変わったら、今の名前で文字を決め、カーソルが動いたら消え、また止まれば出る（5.7）。
- `Starting`・`Unavailable`・口なしで、問い合わせも `show` も 0 件。起動が済んだ後にさかのぼらない（7.1・7.3・7.4）。
- 答えを返さない偽の SHIORI の間も、刻みと次の `OnMouseMove` の送りが進む（3.3）。
- `display_text`: `\n`・CRLF・CR が改行、`\w9`・`%username`・`\\` は字のまま（6.1・6.2）。
- 機会ごとに記録が 1 件で、`not_sent` と `no_answer` が分かれる（9.1）。

### 本体と土台（areka・areka-reactor）

- 状態ごとの `ready` の答えと、同じ理由の記録が 1 回だけであること（7.2）。
- 起動中の `show` は仕事を送らず `Failed` になる。閉じた後に `progress` を 2 回読んでも `Closed`（7.4・8.1）。
- 2 つ目の `show` で前のものへ閉じる仕事が出て、前の番号の `hide` が新しいものに効かない（8.2・8.3）。
- `place`: 下に入る・上へ回る・どちらも入らない・右の端・負の座標・拡大率 150% の作業域。どの答えも避ける範囲と重ならない（6.6〜6.8）。
- ツールチップの窓は、最前面の言い直しにも、指している行の知らせの窓の矩形にも入らない。
- 公開の型に `Flyout`・`Popup`・`ToolTip` の名が出ない（`lib_tests.rs` の字面の検査に足す・8.6）。
- `Cargo.toml` の依存の番人と、束縛の食い違いの確かめ（`tool-bindings --check`）が緑。

## 実装の順と前提

1. `TooltipPart` の試作と M1〜M5。止める決まりに当たれば、ここで終える。
2. `heading_scope` の引数（動きを変えない先行の直し）。
3. 読み取り・表・受け渡し。
4. `SetHandler` とプロパティ。
5. `ReferencedQuery`（3・4 と並べて進められる）。
6. `TooltipPort`・番・`TooltipDesk`。
7. M6〜M11 と要件 9.4 の確かめ。
8. 網羅台帳の 7 行と持ち主、`doc/compat-architecture.md` §8、`doc/ssp-mcp/areka-tools.md`。§8 には要件の決め 1・3〜12（決め 2 は areka の中の分担なので除く）と、読めない行の限り、測って SSP と違うと分かった点を書く。

実装を始める前に `/kiro-validate-design shell-tooltip` で、行数と型のずれを確かめる。コードのコメントとテストの名前に `.kiro` の文書・要件の番号を書かない。

## 設計の話し合いで決めた点

2026-12-23 に開発者が、次の 6 つを推奨案のとおり一括で承認した。

0. **M1 を測る前にタスク分解へ進む**。M1 は骨組みに響きうるが、測りを実装の最初のタスクに置き、合否が出るまでほかの実装を始めない。3 種類とも不合格なら、実装を止めて開発者に報告する。

1. **部品の種類**は `Flyout` から測る。替わるのは `tooltip.rs` だけ。
2. **切り替え・終了の途中に来た機会**では、定義リストの文字も出さない。出すと次の刻みで消えるため。
3. **書きの受け手の登録**は `boot_runtime` が戻った後にする。もし起動直後の台本か SHIORI の `load` の中の SET が断られるのを見たら、`crates/areka-ghost/src/runtime.rs` の `spawn_ghost_sylphya` の直後へ登録を移す。
4. **カーソルの絵の大きさ**は、窓の DPI の標準の大きさで見積もる（M10）。M10 で、設定で大きくしたカーソルと重なると分かったので、OS の標準の形には設定の大きさを使うことにした（「TooltipTurn」の `extent`）。
5. **ゴーストの層のほかへの SET**（MCP で `layer` を名指ししたとき）は断る。表示倍率の名前と同じ扱い。

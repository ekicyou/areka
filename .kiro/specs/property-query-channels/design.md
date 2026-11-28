# 設計: property-query-channels

> 調べた時点: 2026-11-28・本ブランチ（main `b05e652f` ＋ 要件の確定まで）。コードは「何の定義か」（関数名・型名＋ファイルパス）で指し、行番号では指さない。
> 同じウェーブの `mcp-set-property` は、ワークツリーの枝 `claude/kiro-start-mcp-set-property-e28c77` の design.md（コミット `9cd67cea`）までを読んで突き合わせた。

## Overview

**Purpose**: ゴーストの台本からプロパティシステムを読み書きする正典の道のうち、残っている 2 本を areka に通す。`\![set,property,プロパティ名,値]` は名前で書く口（`mcp-set-property` と同じ `Kvs::set`・同じ問い手・ゴーストの層）で書き、`%property[プロパティ名]` は台本を組む時点で `\![get,property]` と同じ読みの値に置き換える。あわせて、名前で書く道の判定のずれ（運行の値を末尾形でしか見ない・読み返せない名前を書いてしまう）を sylphya の鍵の表の判定で直す。

**Users**: SSP 向けに書かれたゴーストの作者（ぱすたの `act:set_property`・里々の `%property[…]`）と、そのゴーストを areka で動かす利用者。開発者は記録と網羅台帳から、書かれなかった書き込みと残りの穴の持ち主を引ける。

**Impact**: 台本の再生の道に、名前で書く仕事を届いた順に 1 本のスレッドで行う「書きの列」が加わる。`%` の値の写しを作る源（`SystemVarSource`）が台本を受け取る形になり、写しに `%property[…]` の値が入る。sylphya の鍵の表の判定（`rule_of`）が、運行の値を正典のフルキーでも見分け、点つきの名前として読めない名前を書く前に断る。直した判定は MCP の `set_property` にもそのまま効く。

### Goals
- `\![set,property]` を、再生がその位置に達したときに、`mcp-set-property` と同じ口・同じ問い手・ゴーストの層で書く。結果 4 つ（書けた・断った・書けなかった・控えた）と引数の欠けを、要件どおりの水準で 1 件ずつ記録する。
- 書き込みの返事の待ち（ファイルの錠に当たれば最大約 1 秒）を、台本の続きの再生・窓・入力のどれにも乗せない。同じ台本の中の順と、次の台本からの読み返しを保証する。
- `%property[名前]` を台本を組む時点で 1 回だけ決め、`\![get,property]` と同じ値（層を重ねた読み・半角英字の大小を区別しない）を本文の文字として出す。
- 鍵の表の判定を正典のフルキーで突き合わせ（`currentghost.shelllist(master).menu`・`currentghost.sound(要素名).pause` を運行の値として断る）、読めない名前を書く前に断る。
- 受け取り手の表・網羅台帳・互換の文書を本 spec の後の状態に合わせる。

### Non-Goals
- 値の中身（`currentghost.*`・`system.*`・カタログ・`seriko.zorder`）。値の側の spec が持つ。
- 運行の値（SET 有効の 25 項目）を書いたときに窓や音が変わること（届け先は値の側の spec が足す。本 spec の後も断られて記録が残るだけ）。
- 鍵の表の行の追加・変更（どの名前をどの住み場所に住ませるか・書いてよい名前の範囲）。
- `\![get,property]`（済み）・`\![embed,…]`・`.ext.*` の `property.get`／`property.set`・非スクリプトの同期読み・MCP の `set_property`・SSTP の受け口。

## Boundary Commitments

### This Spec Owns
- `\![set,property,プロパティ名,値]` の受け口（引数の検査・書きの列への積み込み）。
- 書きの列（`\![set,property]` の書き込みを届いた順に 1 本のスレッドで `Kvs::set` へ渡し、結果を記録する部品）と、次の台本の値を読む前の待ち合わせ（`settle`）。起こし方・止め方・失敗の扱い。
- `%property[…]` の字句（`scan_sysvar` の拡張）・名前の取り出し（台本から `%property[…]` の名前を拾う関数）・値の写しへの充填・値が無いときの空の文字列。
- `SystemVarSource` が台本を受け取る形への変更と、それに伴う結線（dispatcher・翻訳の展開・試験の注入口）。
- sylphya の鍵の表の判定の 2 点の是正: 運行の値の判定に正典のフルキーの形を足すこと（`vocab/dotted.rs` のフルキーの形の表と `keytable.rs` の `rule_of` の当て方）、点つきの名前として読めない名前を断ること（`rule_of` の答えと断りの理由の新しい区分）。
- 受け取り手の表の `("set", Some("property"))` の行と担当の種類 `PropertySet`。
- 網羅台帳の本 spec の 2 行・持ち主の付け替え 3 行・サウンドの 18 行の注記・2.10 で分かれ方が変わる 4 行の「書き込み」の文。`doc/COMPAT_ARCHITECTURE.md` §8 の 1 行。

### Out of Boundary
- 鍵の表 `KEY_TABLE` の行（足さない・変えない・消さない）。`SET_EFFECTIVE`・`GENERIC_PROP_NAMES`・`DOTTED_ROOTS`・`SOUND_PROP_NAMES` の中身。
- 番人（`guardian.rs`）・名前で書く口（`kvs.rs`）・読み口（`reader.rs`）の振る舞い。本 spec は `Kvs::set`・`resolve_dotted` を呼ぶだけ。
- `mcp-set-property` の MCP の道具・本体の書きの列・答えの文（`crates/areka-mcp/`・`crates/areka/src/mcp/`・`doc/ssp-mcp/areka-tools.md`）。
- kanade（`msg.rs`・`schedule/`・`actor.rs`・`translate.rs`）と host32。kanade の `ScriptExpander` の型は変えない。
- `\![get,property]` の受け口 `PropGetCueSink` の返すイベント・Reference・`SenderType`（読む前に書きの列の `settle` を待つことだけを足す＝3.4）と、起動の記録の受け口 `PropSetCueSink`（`areka.prop.set`）の振る舞い。
- 制限の表（`script_restriction`）の行。外から来た台本も同じに扱う（2.12）。

### Allowed Dependencies
- `areka-ghost` → `areka-sylphya`（`Kvs`・`WriteOutcome`・`WriteFailed`・`PersistScope`・`SylphyaReader`・`AskerContext`・`AskerId`・`DottedResolution`・`parse_dotted`）・`areka-sakura`（`CueSink`・`TalkCue`・`SystemVarSnapshot`）・`areka-parsers`（`%property[…]` の名前の取り出し）・`areka-actor`（`spawn_actor`・`reply_channel`）。どれも今の依存の中にあり、新しい依存（クレート）は足さない。
- `areka-sakura` → `areka-parsers`（`%property[…]` の名前の読み分け）。今の依存。
- `areka-sylphya` の中: `keytable.rs` → `vocab/dotted.rs`（フルキーの形の表）・`pull.rs`（`PullShape`）・`key.rs`（`parse_dotted`）。今の向き。
- 依存の向き（左から右へだけ使う）: `areka-parsers` → `areka-sakura` → `areka-sylphya`（独立）→ `areka-ghost` → `areka-runtime` → `areka`。sylphya は sakura・ghost を知らない。

### Revalidation Triggers
- sylphya の `Refusal` に変種を足す（本 spec が `Refusal::Unreadable` を足す）→ `mcp-set-property` の理由の写しの `match`（`refusal_of` の答えの文）が網羅でなくなり、コンパイルで止まる。後に着地する側が腕を足す。
- `rule_of` の答えが変わる名前（フルキーの運行の値・読めない名前）→ `mcp-set-property` の試験は「改めの前後どちらでも分かれ方が変わらない名前」（`surface.num`・`areka.boot.count`）だけを本番の道で使う約束。本 spec は末尾形の判定を残すので、この 2 つの分かれ方は変わらない。
- 名前で書ける鍵に、ファイルか速い住み場所が割り当てられる（鍵の表の改め）→ 番人の読みはファイルの書きの列を待たない。本 spec の 3.3 の保証は「書きの列の待ち合わせ（`settle`）が `Kvs::set` の返事まで待つ」ことで成り立つので保たれるが、待ち合わせが最大約 1 秒伸びる。次の台本の始まりが遅れる長さを測り直す。
- `SystemVarSource` の形（台本を受け取る）を変える → dispatcher・翻訳の展開・注入口の試験が追随する。`shiori4-api`（C31）が台本の入口を触るときは、組む時点で値を決める流れを保つ。
- 受け取り手の表の担当の種類を足す → `consumer_ledger_agreement_tests.rs`・`script_restriction_tests.rs` の網羅の `match`。

## Architecture

### Existing Architecture Analysis

- **受け口の形**: 台本の再生は、トークごとのスレッド（`sakura-talk-N`・`areka_sakura::drive::spawn_talk`）の上で、全部の受け口へ同じ合図を配る（`Dispatcher::on_start` が受け口を `clone_box` してトークへ渡す）。受け口は名前と第 1 引数で自分宛を選ぶ（`PropGetCueSink`＝`get`・`property`）。担当外は `debug!`、自分宛の非正準は `warn!`。
- **書く口**: `SylphyaReader::kvs(問い手).set(層, 名前, 値)` は番人へ送って返事を待ち、`WriteOutcome` の 4 つを返す。断る判断は番人の中の `plan_write` が `rule_of(KEY_TABLE, 名前).by_name` で行い、断ったときは `warn_refused` が `warn!` を 1 件残す。番人が止まっていれば `Failed(Stopped)`（`ask` が `warn!` を 1 件）。
- **`%` の値**: 字句 `scan`（`crates/areka-parsers/src/sakura/lexer.rs`）を `lex_spanned` と `substitute_system_vars` が分け合う。`%名前` は `Token::SysVar` → `Instruction::SystemVar` → 再生では `compile` が `resolve_system_var`（`crates/areka-sakura/src/sysvar.rs`）で写しから引いて `CueCommand::Text` にする。翻訳の前には kanade が `ScriptExpander`（`make_script_expander` → `expand_system_vars`）で展開する。写しは dispatcher がトークを起こすたびに `SystemVarSource` を 1 回呼んで作る（本番は `talk_snapshot`＝平らな名前の写し）。タグの角括弧の中は `scan_tag` が吸うので `%` として読まれない。
- **鍵の表の判定**: `rule_of` は「SET 有効群の末尾形に完全一致 → 名前の形 → 根 → 葉 → 自由な鍵」の順に当てる。正典のフルキー（`currentghost.mousecursor`）は末尾形に一致せず根の行で「書けない正準の語彙」になる。読めない名前は自由な鍵（書ける）になり、書いても読み返せない。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Parsers
        Lexer[lexer scan sysvar]
        Names[property var names]
    end
    subgraph Sakura
        Compile[compile]
        Resolve[resolve system var]
    end
    subgraph Ghost
        Dispatcher[dispatcher on start]
        Sources[sylphya wiring sources]
        Expander[translate expander]
        SetSink[script prop set sink]
        Queue[prop write queue]
    end
    subgraph Sylphya
        Kvs[Kvs set]
        Reader[resolve dotted]
        RuleOf[rule of]
        FullKeys[set effective full keys]
    end
    Kanade[kanade translate] --> Expander
    Expander --> Sources
    Dispatcher --> Sources
    Sources --> Queue
    Sources --> Names
    Sources --> Reader
    Dispatcher --> Compile
    Compile --> Resolve
    Lexer --> Names
    SetSink --> Queue
    Queue --> Kvs
    Kvs --> RuleOf
    RuleOf --> FullKeys
```

**Architecture Integration**:
- 選んだ形: 受け口は今の自己選別の形（`PropGetCueSink` の写し）。書き込みは受け口から「書きの列」へ渡し、列の 1 本のスレッドが `Kvs::set` を呼んで待つ。値の写しは源が台本を受け取って `%property[…]` の名前だけを引いて入れる（sakura は写しを読むだけのまま）。
- 境界: 受け口は引数の検査と積み込みだけ。書いてよいかは sylphya の鍵の表だけが決める（受け口は名前の条件分けを持たない）。記録は「断った」を sylphya の 1 件に任せ、ほかの結果は列が残す。
- 保つ形: 名前と第 1 引数で自分宛を選ぶ受け口・トークごとの `clone_box`・写しは組む時点で 1 回・`substitute_system_vars` と `lex_spanned` が `scan` を分け合う（規則の写しを持たない）・番人は届いた順に片づける。
- 新しい部品とその理由: 書きの列（再生のスレッドで返事を待たないため・順を保つため・次の台本の読みの前に待ち合わせるため）。`%property[…]` の名前の取り出し（源が台本に出た名前だけを引くため）。フルキーの形の表（2.10）。
- steering との整合: 記録の無い失敗の道を作らない（全部の分かれ道に記録）・panic は致命だけ・決定論の試験・1 フレーム遅らせる解を取らない（列の待ち合わせは次の台本の始まりの前の同期で、フレームを遅らせない）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 字句 | `areka-parsers`（自前） | `%property[…]` を 1 つの `Token::SysVar` に読む・名前を取り出す | 新しい依存なし |
| 台本の組み立て | `areka-sakura`（自前） | `property[…]` の名前が写しに無いときの空の文字列 | 写しを読むだけ（I/O なし）を保つ |
| 値の置き場 | `areka-sylphya`（自前） | `Kvs::set`・`resolve_dotted`・鍵の表の判定の是正 | `KEY_TABLE` の行は変えない |
| スレッド | `areka-actor` の `spawn_actor`・`reply_channel` | 書きの列のアクターと待ち合わせの返事 | 既存の規約どおり |

## File Structure Plan

### Directory Structure
```
crates/areka-ghost/src/
├── prop_set_script_sink.rs          # 新: \![set,property] の受け口（選別・引数の検査・積み込み）
├── prop_set_script_sink_tests.rs    # 新: 受け口の単体試験（偽の列）
├── prop_write_queue.rs              # 新: 書きの列のアクター・書く口の型・settle・写しの源への待ち合わせの被せ
├── prop_write_queue_tests.rs        # 新: 列の順・結果ごとの記録・待ち合わせ・列が止まったとき
└── runtime_property_set_tests.rs    # 新: 本物の sylphya と実行系で、書いて次の台本で読み返す
crates/areka-ghost/src/sylphya_wiring_property_tests.rs  # 新: 源の %property の充填（本物の sylphya）
crates/areka-parsers/src/sakura/lexer_property_var_tests.rs  # 新: %property[…] の字句と名前の取り出し
crates/areka-sakura/src/sysvar_property_tests.rs   # 新: 写しに無い property の名前が空になる・展開の照合
crates/areka-sylphya/src/keytable_full_key_tests.rs  # 新: フルキーの運行の値・読めない名前の断り（両方の口）
```

### Modified Files
- `crates/areka-parsers/src/sakura/lexer.rs` — `scan_sysvar` が `property` の直後の `[` から最初の `]` までを名前に取る（中が空・`]` が無ければ今のまま）。`property_var_names(script)`（`scan` を分け合って `%property[…]` の `SysVar` の名前を出た順・重複なしで返す）と `property_var_name(sysvar_name)`（`property[名前]` から名前を取り出す）を足す。
- `crates/areka-parsers/src/sakura/mod.rs` — 上の 2 つを `pub use`。
- `crates/areka-sakura/src/sysvar.rs` — `resolve_system_var` に「`property[…]` の名前が写しに無い → 空の `Text` と `debug!`」の腕を足す。
- `crates/areka-ghost/src/runtime.rs` — `SystemVarSource` を `Box<dyn Fn(&str) -> SystemVarSnapshot + Send>` にする。書きの列を起こし、2 つの源に待ち合わせを被せ、`ScriptPropSetCueSink` を `PropGetCueSink` の隣に登録する。`shutdown` で dispatcher・kanade の後、sylphya を畳む前に列を join する。`GhostHandles` に `prop_writes` を足す（持つのは列の `ActorHandle` だけ。列の送信端を持たせると送信端が落ち切らず `shutdown` の join が返らない）。
- `crates/areka-ghost/src/dispatcher.rs` — `on_start` が源を `&start.script` で呼ぶ。
- `crates/areka-ghost/src/sylphya_wiring.rs` — `from_sylphya_provider`・`translate_snapshot_source` が台本を受け取り、`%property[…]` の値を写しへ入れる（共通の関数 `fill_property_vars`）。
- `crates/areka-ghost/src/translate_wiring.rs` — 展開の関数が台本を源へ渡す。`split_source` の形を追随。
- `crates/areka-ghost/src/lib.rs` — `pub mod prop_set_script_sink;`・`pub mod prop_write_queue;` と兄弟の試験の宣言。
- `crates/areka-ghost/src/{test_support,translate_wiring_tests,dispatcher_slot_tests,runtime_tests}.rs`・`crates/areka-ghost/tests/ghost/*.rs`（`common.rs` と `GhostHandles` を分解する 5 ファイル）・`crates/areka-ghost/tests/real_pasta_online.rs`・`crates/areka/src/install/names_tests.rs` — 源の閉包の引数（台本）と `GhostHandles` の新しい欄への追随だけ。
- `crates/areka-sylphya/src/vocab/dotted.rs` — フルキーの形の表 `SET_EFFECTIVE_FULL_KEYS`（`pub(crate)`）を足す。`SET_EFFECTIVE`・`SOUND_PROP_NAMES` の説明文の「是正していない 2 点」と TODO を、是正した点と残した点の記述に改める。
- `crates/areka-sylphya/src/keytable.rs` — `rule_of` の 1 段目にフルキーの形の当て方を足す。読めない名前は表の外の決まった行 `UNREADABLE_ROW`（住み場所なし・`Refused(Refusal::Unreadable)`）を返す。`Refusal::Unreadable`・`KeyMatch::Unreadable` を足す。`classify_set` は `Unreadable` を `NotSettable` へ写す。
- `crates/areka-sylphya/src/key.rs` — `parse_dotted` が括弧の外の `.` だけで区切る（括弧の中の `.`・`/`・`:` は選択子の中身。正典の `currentghost.sound(要素名)` の要素名はファイル名/パス/URL そのもの＝1.8）。括弧の中を半角英字だけ小文字へ畳む今の決まりは変えない。兄弟の試験に `currentghost.sound(bgm.wav).pause`・`currentghost.sound(https://example.com/a.mp3).playing`・括弧の閉じ忘れ・括弧の後の字を足す。
- `crates/areka-ghost/src/prop_get_sink.rs` — `PropGetCueSink` が書きの列の送信端を持ち、読む前に `settle` を呼ぶ（3.4）。`settle` が `Err` なら `error!(event = "property_get_settle_failed")` を残して読みに進む。返すイベント・Reference・`SenderType` は変えない。
- `crates/areka-sylphya/src/actor.rs` — `warn_refused` に `Unreadable` の腕（文は新しく 1 つ）。`Set` の腕の写しに `Unreadable` を足す。`canonical_for_write` の説明文（名前で書く道では読めない名前は来ない）。
- `crates/areka-sylphya/src/{keytable_tests,actor_tests}.rs` — 「読めない名前は自由な鍵（書ける）」の期待を「断る」へ改める。
- `crates/areka-runtime/src/consumer_ledger.rs` — 担当の種類 `PropertySet` と行 `("set", Some("property"), PropertySet)`。
- `crates/areka-runtime/src/consumer_ledger_test_support.rs` — 見本に `("set", Some("property"), ["property", "名前", "値"])`。
- `crates/areka-runtime/src/consumer_ledger_tests.rs` — `consumer_of("set", Some("property"))` の期待。
- `crates/areka-runtime/src/script_restriction_tests.rs` — `probe_for` の網羅の `match` に `PropertySet`（実装済みの行が無い担当の腕）。
- `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` — `runtime_sink_of` の `PropertySet => None`（runtime の外の担当）。
- `doc/ukadoc-coverage/ledger/sakura-script.toml` — `\![set,property,…]`・`%property[…]` を `implemented` に、壊れ方とログを書き直す。`\![embed,…]` の持ち主を `sakura-embed-directive` へ。
- `doc/ukadoc-coverage/ledger/shiori.toml` — `list_shiori_event:property.get:1`・`property.set:1` の持ち主を `property-ipc-transport` へ（note の「経路そのものの判断は property-query-channels が持つ」も直す）。
- `doc/ukadoc-coverage/ledger/property.toml` — サウンドの 18 行の「語彙表だけを触る spec」を `areka-P0-sylphya-set-ledger` へ。分かれ方が変わる 4 行（`currentghost.seriko.sticky-window`・`pause`・`playing`・`position`）の「書き込み」の文を「型シームの予約のみ・実書込なし」の形へ。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に本 spec の決めの 1 行。

触らない: `crates/areka-sakura/src/compile.rs`・`crates/areka-parsers/src/sakura/decode.rs`（既存の `SystemVar` に載るので変えない）・`crates/areka/src/mcp/check_script_judge.rs`・kanade・`doc/ssp-mcp/areka-tools.md`（7.4）・`crates/areka-placement/`（下の「Implementation Notes」）。

## System Flows

### 書いて、次の台本で読み返す

```mermaid
sequenceDiagram
    participant TalkA as talk A thread
    participant Sink as set sink
    participant Queue as write queue
    participant Guard as sylphya guardian
    participant Disp as dispatcher
    participant TalkB as talk B thread
    TalkA->>Sink: emit set property X v
    Sink->>Queue: enqueue X v
    Sink-->>TalkA: return at once
    Queue->>Guard: Kvs set Ghost X v
    Disp->>Disp: close talk A and join
    Disp->>Queue: settle
    Guard-->>Queue: WriteOutcome
    Queue-->>Disp: settled
    Disp->>Guard: resolve dotted for property names in B
    Disp->>TalkB: spawn with snapshot
    TalkB->>TalkB: compile uses snapshot values
```

- 受け口は積んだらすぐ返る。待つのは列のスレッドだけ（3.1）。
- 列は 1 本のスレッドで届いた順に書く（3.2）。
- 次の台本の写しを作る前に、源が `settle` で「それまでに積んだ書きが全部返事まで済んだ」ことを待つ（3.3）。翻訳の前の展開（kanade のスレッド）も同じ源の形で同じく待つ。待つのはトークの始まりの前の 1 回で、フレームを遅らせない。
- 台本 A が `\![set,property]` に達する前に打ち切られたら、受け口は呼ばれず積まれない（1.2）。達した後の打ち切りでは、積んだ書きは書かれる。

### `\![set,property]` の分かれ道

```mermaid
flowchart TD
    Cue[cue] --> Sel{name set and first arg property}
    Sel -- no --> SkipDebug[debug skip]
    Sel -- yes --> Name{name present and not blank}
    Name -- no --> WarnNoName[warn no name]
    Name -- yes --> Value{value arg present}
    Value -- no --> WarnNoValue[warn no value]
    Value -- yes --> Extra{extra args}
    Extra -- yes --> DebugExtra[debug extra then enqueue]
    Extra -- no --> Enqueue[enqueue]
    DebugExtra --> Write[queue calls Kvs set]
    Enqueue --> Write
    Write --> Outcome{outcome}
    Outcome -- Written --> D1[debug written]
    Outcome -- Refused --> D2[sylphya warn once]
    Outcome -- Withheld --> I1[info withheld]
    Outcome -- Failed --> E1[error failed]
```

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 書いてよい名前ならゴーストの値として書く | ScriptPropSetCueSink・PropWriteQueue | `enqueue`・`Kvs::set(Ghost, …)` | 書いて読み返す |
| 1.2 | 打ち切られた台本の未到達の書きは書かない | ScriptPropSetCueSink | `CueSink::emit` は到達時だけ | 書いて読み返す |
| 1.3 | 書けた値を後の台本の `\![get,property]`・`%property` で返す | PropWriteQueue・PropertyVarFill | `settle`・`resolve_dotted` | 書いて読み返す |
| 1.4 | 名前の半角英字の大小を区別しない・値は保つ | sylphya（`canonical_for_write`）・PropertyVarFill | `parse_dotted` | — |
| 1.5 | ゴーストの層へ同じ口・同じ問い手 | PropWriteQueue（書く口の組み立て） | `reader.kvs(ghost_asker).set(PersistScope::Ghost, …)` | — |
| 1.6 | 書けたら `debug!`（値は載せない） | PropWriteQueue | `property_set_written` | 分かれ道 |
| 1.7 | 空の値を書く | ScriptPropSetCueSink | 第 3 引数 `""` | 分かれ道 |
| 1.8 | 括弧の中の `.` を区切りにしない | sylphya `parse_dotted`（`key.rs`） | `parse_dotted` | — |
| 2.1 | 書けない名前は書かずに `warn!` 1 件（sylphya と重ねない） | sylphya `warn_refused`・PropWriteQueue（`debug!` だけ） | `WriteOutcome::Refused` | 分かれ道 |
| 2.2 | 運行の値は届け先が無い区分の `warn!` 1 件 | sylphya `warn_refused`（`RuntimeCommand`） | 同上 | 分かれ道 |
| 2.3 | 控えたら `info!` | PropWriteQueue | `property_set_withheld` | 分かれ道 |
| 2.4 | 失敗は名前と理由の `error!` | PropWriteQueue | `property_set_failed`・`property_set_queue_gone` | 分かれ道 |
| 2.5 | 名前なし・空・空白だけは `warn!` | ScriptPropSetCueSink | `property_set_no_name` | 分かれ道 |
| 2.6 | 値の引数なしは `warn!` | ScriptPropSetCueSink | `property_set_no_value` | 分かれ道 |
| 2.7 | 余分な引数は捨てて書き `debug!` | ScriptPropSetCueSink | `property_set_extra_args` | 分かれ道 |
| 2.8 | 書かなくても再生を続ける・ダイアログも台詞も出さない | ScriptPropSetCueSink・PropWriteQueue | `emit` は常に返る | 分かれ道 |
| 2.9 | MCP の `set_property` と同じ結果と区分 | PropWriteQueue・sylphya | 同じ `Kvs::set`・同じ問い手・同じ層・`rule_of` の区分 | — |
| 2.10 | フルキーで運行の値・書けない名前を判定 | KeyTableJudgement・SetEffectiveFullKeys | `rule_of` の 1 段目 | — |
| 2.11 | 読めない名前は書く前に断り `warn!` 1 件 | KeyTableJudgement | `UNREADABLE_ROW`・`Refusal::Unreadable` | — |
| 2.12 | 外から来た台本も同じ（制限の表に行を足さない） | ScriptPropSetCueSink | 出どころを見ない | — |
| 3.1 | 返事を待つあいだ再生・描画・入力を止めない | PropWriteQueue | 受け口は積むだけ | 書いて読み返す |
| 3.2 | 書かれた順に書く | PropWriteQueue | 1 本のスレッドの FIFO | 書いて読み返す |
| 3.3 | 返事待ちの書きの後の値を次の台本へ | PropWriteQueue・SourceSettle | `settle`（源の前） | 書いて読み返す |
| 3.4 | 同じ台本の set の後の get は書いた後の値 | PropWriteQueue・`PropGetCueSink` | `settle`（get の読みの前） | 書いて読み返す |
| 4.1 | `%property[` から最初の `]` までを 1 つの差し込みに | PropertyVarLexing | `scan_sysvar` | — |
| 4.2 | `\![get,property]` と同じ値 | PropertyVarFill | `parse_dotted` → `resolve_dotted` | — |
| 4.3 | 値が無ければ空・`debug!` | PropertyVarFill・PropertyVarResolve | 空の値・`property_var_unreadable`・sylphya の `dotted resolution not found` | — |
| 4.4 | `%property[]` は綴りのまま | PropertyVarLexing | 中が空なら今の字句 | — |
| 4.5 | 閉じが無ければ綴りのまま | PropertyVarLexing | `]` が無ければ今の字句 | — |
| 4.6 | 組む時点で決め、表示の途中で差し替えない | PropertyVarFill・PropertyVarResolve | 写しは源の 1 回の呼び出しで凍る | 書いて読み返す |
| 4.7 | 値を本文の文字として出し読み直さない | PropertyVarResolve（今の `Text`）・`substitute_system_vars`（今の逃がし） | — | — |
| 4.8 | 今の `%` と同じ所で展開 | 源（再生・翻訳の両方） | `SystemVarSource(&script)` | — |
| 4.9 | タグの角括弧の中は読まない | PropertyVarLexing（今の `scan_tag` が先に吸う） | — | — |
| 5.1 | `%property` の後に `[` が無ければ今のまま | PropertyVarLexing | — | — |
| 5.2 | 今の `%` の字句と値を変えない | PropertyVarLexing・PropertyVarResolve | `property` 以外の名前は今の腕 | — |
| 5.3 | `\![set,…]` の他の第 1 引数を変えない | ScriptPropSetCueSink（第 1 引数で選ぶ）・ConsumerLedgerRow | — | — |
| 5.4 | `\![get,property]` を変えない | `PropGetCueSink` に触らない | — | — |
| 5.5 | 本 spec の道を使わない台本の結果を変えない | 全部（写しの充填は `%property[` が無ければ空・列は積まれなければ何もしない） | — | — |
| 6.1 | 受け取り手の表に `\![set,property]` を登記 | ConsumerLedgerRow | `("set", Some("property"), PropertySet)` | — |
| 6.2 | 「誰も拾わない `\!`」として扱わない | ConsumerLedgerRow（`strict_judges` が `consumer_of` を引く） | — | — |
| 6.3 | 本 spec の受け口だけが拾うことを試験で確かめる | 試験（合意の試験・受け口の試験） | — | — |
| 7.1 | 台帳の 2 行を実装済みに | LedgerDocs | `sakura-script.toml` | — |
| 7.2 | 持ち主の付け替え 3 行・サウンド 18 行の注記 | LedgerDocs | `shiori.toml`・`sakura-script.toml`・`property.toml` | — |
| 7.3 | §8 に決めを 1 行 | LedgerDocs | `doc/COMPAT_ARCHITECTURE.md` | — |
| 7.4 | `doc/ssp-mcp/areka-tools.md` に触らない | （触らない） | — | — |
| 8.1 | 4 つの結果と引数の欠け・2.10/2.11 を両方の口で | 試験（受け口・列・鍵の表） | — | — |
| 8.2 | 書いて読み返す | 試験（`runtime_property_set_tests.rs`） | — | 書いて読み返す |
| 8.3 | `%property[…]` の字句と空の値 | 試験（字句・写し） | — | — |
| 8.4 | 既存の試験が緑のまま | 既存の試験 | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| ScriptPropSetCueSink | areka-ghost・受け口 | `\![set,property]` を選び、引数を検査して書きの列へ積む | 1.1, 1.2, 1.7, 2.5–2.8, 2.12, 5.3 | PropWriteQueue (P0) | Service |
| PropWriteQueue | areka-ghost・書きの列 | 書きを届いた順に `Kvs::set` へ渡し結果を記録・待ち合わせ | 1.1, 1.3, 1.5, 1.6, 2.1–2.4, 2.9, 3.1–3.3 | sylphya `Kvs` (P0)・areka-actor (P0) | Service, State |
| SourceSettle | areka-ghost・結線 | 写しの源の前に待ち合わせを被せる | 3.3, 1.3 | PropWriteQueue (P0) | Service |
| PropertyVarFill | areka-ghost・`sylphya_wiring.rs` | 台本の `%property[…]` の名前を引いて写しへ入れる | 1.3, 4.2, 4.3, 4.6, 4.8 | sylphya `SylphyaReader` (P0)・areka-parsers (P0) | Service |
| PropertyVarLexing | areka-parsers・字句 | `%property[名前]` を 1 つの `SysVar` に読む・名前を取り出す | 4.1, 4.4, 4.5, 4.9, 5.1, 5.2 | — | Service |
| PropertyVarResolve | areka-sakura・`sysvar.rs` | 写しに無い `property[…]` を空の文字列にする | 4.3, 4.6, 4.7 | areka-parsers (P1) | Service |
| SetEffectiveFullKeys | areka-sylphya・`vocab/dotted.rs` | 運行の値の正典のフルキーの形 | 2.2, 2.10 | — | State |
| KeyTableJudgement | areka-sylphya・`keytable.rs`・`actor.rs` | `rule_of` のフルキーの当て方と読めない名前の断り | 2.1, 2.2, 2.9–2.11 | SetEffectiveFullKeys (P0) | Service |
| ConsumerLedgerRow | areka-runtime・受け取り手の表 | `("set", Some("property"))` の登記 | 6.1–6.3 | — | State |
| LedgerDocs | 文書 | 網羅台帳と互換の文書の追随 | 7.1–7.4 | — | — |

### areka-ghost

#### ScriptPropSetCueSink

| Field | Detail |
|-------|--------|
| Intent | `\![set,property,名前,値]` を選び、引数を検査して書きの列へ積む |
| Requirements | 1.1, 1.2, 1.7, 2.5, 2.6, 2.7, 2.8, 2.12, 5.3 |

**Responsibilities & Constraints**
- `cue.command.as_command_carrier()` が `("set", tokens)` で `tokens[0] == "property"` のものだけを扱う。担当外は `debug!`、名前 `set` の非正準（キャリアでない `Custom`）は `warn!`（`PropGetCueSink` と同じ段の分け方）。
- 第 1 引数の照合は `PropGetCueSink` と同じ完全一致（`property`）。
- 名前の条件分け（書いてよいか）は持たない。名前は手直しせずに渡す（大小の寄せは sylphya）。
- 出どころ（`ScriptOrigin`）を見ない（2.12）。`emit` は常に返る（2.8）。
- clone できる中身（列の送信端）だけを持つ（dispatcher がトークごとに複製する）。

**Dependencies**
- Inbound: dispatcher（`clone_box`・`emit`）— 合図の配送（P0）
- Outbound: PropWriteQueue — `enqueue`（P0）

**Contracts**: Service [x]

##### Service Interface
```rust
/// `\![set,property,…]` の運搬名と選別子。
pub const PROP_SET_SCRIPT_CUE_NAME: &str = "set";
pub const PROP_SET_SCRIPT_SELECTOR: &str = "property";

#[derive(Clone)]
pub struct ScriptPropSetCueSink { queue: PropWriteQueue }

impl ScriptPropSetCueSink {
    pub fn new(queue: PropWriteQueue) -> Self;
}

impl CueSink for ScriptPropSetCueSink {
    fn emit(&mut self, cue: TalkCue); // 下の表の分かれ方
}
```

| tokens（`property` の後） | 振る舞い | 記録 |
|---|---|---|
| 無い・名前が空か空白だけ | 積まない | `warn!(event = "property_set_no_name", tokens)` |
| 名前だけ（値の引数が無い） | 積まない | `warn!(event = "property_set_no_value", name)` |
| 名前と値（値は空でもよい） | `enqueue(名前, 値)` | 列が記録する |
| 名前と値と余分な引数 | `enqueue(名前, 値)`（3 つ目までを使う） | `debug!(event = "property_set_extra_args", name, extra = 個数)`（値は載せない） |

- Preconditions: dola の汎用キャリアの正準形（`\![set,property,…]` は字句が `"…"` の引用と `""` の逃がしを持つので、カンマを含む値は引用で 1 引数になる）。
- Postconditions: 積んだか積まなかったかのどちらかで、積まなかったときは記録が 1 件ある。
- Invariants: `\![set,zorder]` などの他の第 1 引数・`\![get,…]`・`areka.prop.set` は積まない（5.3）。

**Implementation Notes**
- 列が止まっていて積めないときは列の側の `enqueue` の `Err` を受けて `error!(event = "property_set_queue_gone", name)`（2.4）。
- 雛形は `crates/areka-ghost/src/prop_get_sink.rs`。値そのものは記録に載せない（1.6 の決めを受け口の側でも守る）。

#### PropWriteQueue

| Field | Detail |
|-------|--------|
| Intent | `\![set,property]` の書きを届いた順に 1 本のスレッドで `Kvs::set` へ渡し、結果を記録する。次の台本の読みの前に待ち合わせる |
| Requirements | 1.1, 1.3, 1.5, 1.6, 2.1, 2.2, 2.3, 2.4, 2.9, 3.1, 3.2, 3.3 |

**Responsibilities & Constraints**
- ゴーストの実行系（`GhostRuntime`）ごとに 1 本のアクター（`spawn_actor("prop-write-queue", …)`）。電文は届いた順に片づける。
- 書く口は起動のときに 1 つ渡される `PropWritePort`。本番は `reader.kvs(ghost_asker).set(PersistScope::Ghost, 名前, 値)`（`mcp-set-property` と同じ口・同じ問い手・同じ既定の層）。試験は結果を選べる偽の口を渡す（本番の鍵の表では「控えた」と「ファイルの失敗」が名前で書く道から起きないため・8.1）。
- 結果の記録（値は載せない）:

| `WriteOutcome` | 記録（列の側） | sylphya の側 |
|---|---|---|
| `Written` | `debug!(event = "property_set_written", name)` | `debug!`（store-write） |
| `Refused` | `debug!(event = "property_set_refused", name)` だけ | `warn_refused` の `warn!` 1 件（理由ごとに文が違う） |
| `Withheld` | `info!(event = "property_set_withheld", name)` | — |
| `Failed(reason)` | `error!(event = "property_set_failed", name, reason = ?reason)` | 理由によって `error!`（住み場所なし・ファイル）か `warn!`（番人が止まっている）が 1 件 |

- `Refused` は列の側で `warn!` を出さない（2.1・2.2 の「1 件だけ」・`mcp-set-property` の要件 3.7 と同じ）。
- `settle` は待ち合わせの電文を積み、それより前に積んだ書きが全部返事まで済んだら返る。

**Dependencies**
- Inbound: ScriptPropSetCueSink — `enqueue`（P0）／SourceSettle — `settle`（P0）
- Outbound: sylphya `Kvs::set`（P0）
- External: `areka-actor`（`spawn_actor`・`reply_channel`・`ActorHandle`）（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// 名前で書く口（本番は Kvs::set をゴーストの層で呼ぶ・試験は偽の口）。
pub type PropWritePort = Box<dyn Fn(&str, &str) -> WriteOutcome + Send>;

/// 書きの列の送信端（clone できる）。
#[derive(Clone)]
pub struct PropWriteQueue { tx: Sender<PropWriteMsg> }

/// 列のアクターが止まっている。
#[derive(Debug, PartialEq, Eq)]
pub struct PropWriteQueueGone;

impl PropWriteQueue {
    /// 書きを 1 件積む（待たない）。
    pub fn enqueue(&self, name: &str, value: &str) -> Result<(), PropWriteQueueGone>;
    /// それまでに積んだ書きが全部済むまで待つ。
    pub fn settle(&self) -> Result<(), PropWriteQueueGone>;
}

/// 列を起こす（送信端と join ハンドル）。
pub fn spawn_prop_write_queue(port: PropWritePort) -> (PropWriteQueue, ActorHandle);

/// 本番の書く口（ゴーストの層・ゴースト自身の問い手）。
pub fn ghost_layer_port(reader: SylphyaReader, asker: AskerId) -> PropWritePort;
```
- Preconditions: `ghost_layer_port` の問い手は `ghost_asker`（`PropGetCueSink`・MCP の `get_property` と同じ）。
- Postconditions: `enqueue` が `Ok` なら、その書きは後の `settle` が返るより前に書く口へ渡り、結果が記録されている。
- Invariants: 書く口を呼ぶのは列のスレッドだけ。再生のスレッド・UI スレッドは書く口を呼ばない（3.1）。

##### State Management
- 状態: 受信の輪だけ（列の中身は mpsc の中）。電文は `Write { name, value }` と `Settle(ReplySender<()>)` の 2 つ。
- 止め方: 送信端（受け口の複製・源の待ち合わせ）が全部落ちると受信が切れ、残りの電文を片づけてから抜ける。`GhostRuntime::shutdown` は kanade・dispatcher の join（送信端が全部落ちる）の後、sylphya の `barrier`・`close` の前に列を join する（積んだ書きが番人の止まる前に済む）。
- 並び: 1 本のスレッドの FIFO（3.2）。

**Implementation Notes**
- 列が止まっていたら `enqueue`・`settle` は `Err(PropWriteQueueGone)`。受け口は `error!`、源の待ち合わせは `error!(event = "property_write_settle_failed")` を残して読みに進む（記録の無い失敗を作らない）。
- 書く口の中で panic しても列のアクターが落ちるだけで、join で観測される（`shutdown` の失敗集合に `prop-write-queue` の段として入る）。

#### SourceSettle

| Field | Detail |
|-------|--------|
| Intent | 写しの源（再生用と翻訳用の 2 つ）の前に `settle` を被せる |
| Requirements | 1.3, 3.3 |

**Contracts**: Service [x]

```rust
/// 源を呼ぶ前に列の待ち合わせを行う源を返す。
pub(crate) fn settled_source(queue: PropWriteQueue, source: SystemVarSource) -> SystemVarSource;
```
- `runtime.rs` が `FromSylphya`・`Custom` のどちらの結線でも、分けた 2 つの源に被せる（結線に依らず 3.3 が成り立つ）。
- 待ち合わせはトークの起こし（dispatcher のスレッド）と翻訳の前の展開（kanade のスレッド）で 1 回ずつ。UI スレッドでは呼ばれない。

#### PropertyVarFill

| Field | Detail |
|-------|--------|
| Intent | 台本に出た `%property[…]` の名前の値を、源が写しへ入れる |
| Requirements | 1.3, 4.2, 4.3, 4.6, 4.8 |

**Responsibilities & Constraints**
- `from_sylphya_provider`・`translate_snapshot_source` が受け取った台本から `property_var_names(script)` で名前（`property[名前]` の綴り）を拾い、名前ごとに 1 回引いて `snapshot.insert(綴り, 値)`。
- 引き方は `\![get,property]` と同じ値になる道: `parse_dotted(名前)` が `Ok(path)` なら `reader.resolve_dotted(&ctx, &path)`（`Value(v)` → `v`・`NotFound` → 空。NotFound の `debug!` は sylphya が残す）。`Err` なら空にして `debug!(event = "property_var_unreadable", name)`（4.3 は `debug!`。`resolve_dotted_str` は `warn!` を出すので使わない）。
- 台本に `%property[` が無ければ何も引かない（5.5）。
- 写しは源の 1 回の呼び出しで作って返す（その後に書かれても変わらない＝4.6）。

**Contracts**: Service [x]
```rust
/// 台本の %property[…] の値を写しへ入れる（同じ名前は 1 回だけ引く）。
fn fill_property_vars(reader: &SylphyaReader, ctx: &AskerContext, script: &str, snapshot: &mut SystemVarSnapshot);
```

**Implementation Notes**
- 源の形が変わる: `pub type SystemVarSource = Box<dyn Fn(&str) -> SystemVarSnapshot + Send>;`（引数は組む台本）。dispatcher は `(self.system_vars)(&start.script)`、展開は `expand_system_vars(script, &source(script))`。
- 固定の記録「talk snapshot from sylphya reader」「translate snapshot from sylphya reader」（実機の確かめが数える）は文も水準も変えない。

### areka-parsers / areka-sakura

#### PropertyVarLexing

| Field | Detail |
|-------|--------|
| Intent | `%property[名前]` を 1 つの `Token::SysVar("property[名前]")` に読み、名前を取り出す口を出す |
| Requirements | 4.1, 4.4, 4.5, 4.9, 5.1, 5.2 |

**Responsibilities & Constraints**
- `scan_sysvar` で英数字の名前が `property` ちょうどで、直後が `[`、その後に `]` があり、`[` と最初の `]` の間が 1 文字以上なら、`]` までを名前に取る（`SysVar("property[名前]")`）。名前の中身は手直ししない（`\`・`%`・空白もそのまま）。
- 中が空（`%property[]`）・`]` が無い・`property` 以外の名前は今の字句のまま（4.4・4.5・5.1・5.2）。
- `scan` を `lex_spanned` と `substitute_system_vars` が分け合うので、再生と翻訳の前の展開で同じ所が差し込みになる（4.8）。タグの角括弧の中は `scan_tag` が先に吸うので差し込みにならない（4.9）。
- `%property` の綴りの大小: 今の `%` の名前と同じく大小を区別する（`%Property[…]` は今の扱い）。SSP の実測（2026-11-28）でも `%Property[baseware.name]`・`%PROPERTY[baseware.name]` は展開されず綴りのまま出た。

**Contracts**: Service [x]
```rust
/// 台本の %property[…] の SysVar の名前（`property[名前]` の綴り）を出た順・重複なしで返す。
pub fn property_var_names(script: &str) -> Vec<String>;
/// `property[名前]` の綴りから名前を取り出す（それ以外は None）。
pub fn property_var_name(sysvar_name: &str) -> Option<&str>;
```
- 案 L1（既存の `SysVar`／`SystemVar` に綴りごと載せる）を採る。`decode.rs`・`compile.rs`・`check_script_judge.rs` の網羅の `match` は変わらない。綴りの決まりは `property_var_name` の 1 か所に置き、sakura と ghost はそれを呼ぶ。

#### PropertyVarResolve

| Field | Detail |
|-------|--------|
| Intent | 写しに無い `property[…]` の名前を空の文字列にする |
| Requirements | 4.3, 4.6, 4.7 |

- `resolve_system_var(name, vars)`: 写しに値があれば今のとおり `Text(値)`。無く、`property_var_name(name)` が `Some` なら `Text("")` と `debug!(var = name, "property var absent from snapshot; expanding to empty")`。ほかは今の腕。
- 値は `CueCommand::Text` になり、タグとして読み直されない（4.7・今の作り）。翻訳の前の展開では `substitute_system_vars` が値の `\`・`%` を逃がす（今の作り）。展開の照合（`expand_system_vars` の `join_texts`）は空の値を落とすので崩れない。

### areka-sylphya

#### SetEffectiveFullKeys

| Field | Detail |
|-------|--------|
| Intent | 運行の値（SET 有効群）の正典のフルキーの形を、`SET_EFFECTIVE` の項目と組で持つ |
| Requirements | 2.2, 2.10 |

**Contracts**: State [x]
```rust
/// 運行の値の正典のフルキーの形と、対応する SET_EFFECTIVE の項目。
/// 形は PullShape の文字（選択子は `(*)`）。区切りの名前 `char*` は `char` と 1 桁以上の数字に当たる。
pub(crate) const SET_EFFECTIVE_FULL_KEYS: &[(&str, &str)];
```

中身（調査台帳 `property.toml` の「正典 SET有効」の行から、先送りの 1 行を除いて導く。並びは縛らない）:

| SET_EFFECTIVE の項目 | フルキーの形 |
|---|---|
| `surface.num`・`animation.num`・`seriko.defaultsurface` | `currentghost.scope(*).surface.num` ほか同形 3 |
| `mousecursor`・`.text`・`.wait`・`.hand`・`.grip`・`.arrow` | `currentghost.mousecursor` ほか 6 |
| `balloon.mousecursor`・`.text`・`.wait`・`.arrow` | `currentghost.balloon.mousecursor` ほか 4 |
| `seriko.cursor.path` | `currentghost.seriko.cursor.scope(*).mouse{up,down,hover,wheel}list.index(*).path`・`…mouse{…}list(*).path`（正典の `????` は 4 つの語＝計 8） |
| `seriko.tooltip.text` | `currentghost.seriko.tooltip.scope(*).textlist.index(*).text`・`…textlist(*).text` |
| `seriko.sticky-window` | `currentghost.seriko.sticky-window` |
| `menu` | `currentghost.shelllist.current.menu`・`currentghost.shelllist.index(*).menu`・`currentghost.shelllist(*).menu` |
| `sakura.bind.menu`・`kero.bind.menu`・`char*.bind.menu` | `currentghost.sakura.bind.menu`・`currentghost.kero.bind.menu`・`currentghost.char*.bind.menu` |
| `pause`・`playing`・`position` | `currentghost.sound.index(*).pause`・`currentghost.sound(*).pause` ほか同形（計 6） |

- 先取りの 2 項（`seriko.cursor.name`・`seriko.tooltip.name`）は正典に SET の定めが無いので、フルキーの形を持たない（そのフルキーは根の行で「書けない正準の語彙」のまま）。（設計の討議の決め 5）。
- 先送りの 1 行（窓の重なり順のプロパティ）は載せない（その追跡 spec の持ち物。`crates/areka-placement/src/zorder_property_deferral_tests.rs` の全ソースの走査が見張る＝sylphya のソースにその語を書かない）。
- 可視性を `pub(crate)` にするのは、使うのが `keytable.rs` だけだから。`crates/areka-placement` の「`vocab/` の公開 const の名簿」の試験は `pub const` だけを数えるので変わらない。
- 括弧の中や区切りの名前の綴りは、実装の最初のタスクで ukadoc の `list_propertysystem` の見出しを逐語で引いてから表を固める（関門）。2026-11-28 は ukadoc の窓口が応答せず、英訳の写し（`https://ukagakadreamteam.github.io/ukadoc/manual/list_propertysystem.html`・古い版）で `currentghost.mousecursor`〔.text/.wait/.hand/.grip/.arrow〕・`currentghost.balloon.mousecursor`〔.text/.wait/.arrow〕・`currentghost.scope(ID).surface.num`・`currentghost.scope(ID).seriko.defaultsurface`・`currentghost.seriko.cursor.scope(ID).mouse????list.index(ID2).path` と `…mouse????list(名前).path`・`currentghost.seriko.tooltip.scope(ID).textlist.index(ID2).text` と `…textlist(名前).text` の形だけ確かめた。サウンド・`sticky-window`・`bind.menu`・`animation.num`・`shelllist(…).menu` はその版に載っていない。同じ日の後で ukadoc の窓口が戻り、原文で次を確かめた: `currentghost.sound(要素名).サウンドプロパティ名`・`currentghost.sound.index(ID).サウンドプロパティ名`（書けるのは `position`・`playing`・`pause`。要素名は「`\![sound,play,～]` などで指定したファイル名/パス/URLそのもの」＝括弧の中に `.`・`/`・`:` が入る）・`currentghost.seriko.sticky-window`・`currentghost.mousecursor`・`currentghost.seriko.cursor.scope(ID).mouse????list(当たり判定名).path`（`????` は `up`・`down`・`hover`・`wheel`）・`…mouse????list.index(ID2).path`・`currentghost.seriko.tooltip.scope(ID).textlist(当たり判定名).text`・`…textlist.index(ID2).text`・汎用の `menu`（`currentghost.shelllist` だけで有効）・`sakura.bind.menu`・`kero.bind.menu`・`char*.bind.menu`（`currentghost` だけで有効）。`surface.num`・`seriko.defaultsurface`・`animation.num`・`balloon.mousecursor` の族と、`bind.menu` がどの頭に付くかは、実装の最初のタスクで原文を逐語で引いて固める。

#### KeyTableJudgement

| Field | Detail |
|-------|--------|
| Intent | `rule_of` に正典のフルキーの当て方を足し、読めない名前を断る |
| Requirements | 2.1, 2.2, 2.9, 2.10, 2.11 |

**Responsibilities & Constraints**
- `rule_of(table, key)` の当て方（順）:
  1. `parse_dotted(key)` が `Err` → 表の外の決まった行 `UNREADABLE_ROW`（`matches: KeyMatch::Unreadable`・`home: None`・`by_name: Refused(Refusal::Unreadable)`・`default: None`）を返す（2.11）。
  2. SET 有効群: 末尾形に大小を区別せず完全一致（今の当て方）**または** `PullShape::of(&path)` が `SET_EFFECTIVE_FULL_KEYS` のどれかの形に当たる → `KeyMatch::SetEffective` の行（2.10）。
  3. 以下は今のまま（名前の形 → 根 → 葉 → 自由な鍵）。
- `KEY_TABLE` の行は変えない。`validate` は変えない（決まった行は表の外）。
- `Refusal::Unreadable` を足す。`classify_set` は `Unreadable` を `SetClass::NotSettable` へ写す（3 分岐は変えない）。`SylphyaMsg::Set` の腕は `Effect::NotSettable` へ写す。
- `warn_refused` に `Unreadable` の腕: `warn!(target: "areka_sylphya::actor", asker, key, "SET on a name that cannot be read as a dotted name: warn and drop (no write)")`。断りの記録は全体でこの 1 件（2.11）。
- 読みの道は `rule_of` の前に `parse_dotted` で断る（`reader.rs`・`KvsDirect::read`）ので、読みの振る舞いは変わらない。決まった書き手（`Writer::Fixed`）が読めない名前を書くと住み場所なし（`no_home` の `error!`）になる（本番の決まった書き手は正準の名前しか書かない）。

**Contracts**: Service [x]
```rust
pub enum Refusal {
    FixedWriterOnly,
    RuntimeCommand,
    NotSettable,
    /// 点つきの名前として読めない。
    Unreadable,
}
pub enum KeyMatch {
    SetEffective,
    Shape(&'static str),
    Root,
    Leaf,
    Free,
    /// 点つきの名前として読めない（表の外の決まった行だけが持つ）。
    Unreadable,
}
pub fn rule_of(table: &'static [KeyRow], key: &str) -> &'static KeyRow; // 当て方は上の順
```
- Postconditions: 同じ名前なら `\![set,property]`・MCP の `set_property`・`SylphyaPublisher::set` のどれから来ても同じ行（同じ区分）になる（2.9）。
- 2.10 の「葉の名前だけでなく」に従い、末尾形の完全一致と葉の行は残す（`surface.num`・`menu` は今のとおり運行の値、`myplugin.name` は今のとおり書けない正準の語彙）。（設計の討議の決め 4）。

**Implementation Notes**
- 説明文の改め: `SOUND_PROP_NAMES` の「正典に根拠のない areka 固有の作り 2 点（記録のみ・是正していない）」と TODO を、「2 は是正した（フルキーの形の表を足した）・1 と末尾形の当て方は残した（理由）」の記述へ。`SET_EFFECTIVE` の「是正の予定は…TODO を参照」の文も同じく。`KeyMatch::SetEffective`・`KeyMatch::Free` の説明（「解けない名前」は Free でなくなる）・`rule_of` の説明（「解けない名前は自由な鍵」）を改める。
- `canonical_for_write` の名前で書く道の「読めない名前は綴りのまま」の分かれは、名前で書く道からは来なくなる（決まった書き手の道のために残す）。説明文を合わせる。

### areka-runtime

#### ConsumerLedgerRow

| Field | Detail |
|-------|--------|
| Intent | 受け取り手の表に `("set", Some("property"), PropertySet)` を登記する |
| Requirements | 6.1, 6.2, 6.3 |

- 担当の種類 `CommandConsumer::PropertySet` を足す（`areka_ghost` の `ScriptPropSetCueSink` が名前 `set` と第 1 引数 `property` で自己選別する・runtime の外の担当）。`PropertyWrite`（`areka.prop.set` の `PropSetCueSink`）と担当が違うので使い回さない。（設計の討議の決め 9）。
- 行は `set` の他の選別子の行の並びに置く。`set` は全部選別子つきなので排他の決まり（同一名で選別子の有無を共存させない）に反しない。
- 「誰も拾わない `\!`」の判定（`strict_judges`）は `consumer_of` を引くので、表に足せば 6.2 が成り立つ。

### 文書

#### LedgerDocs

| Field | Detail |
|-------|--------|
| Intent | 網羅台帳と互換の文書を本 spec の後の状態に合わせる |
| Requirements | 7.1, 7.2, 7.3, 7.4 |

- `sakura-script.toml`: `\![set,property,プロパティ名,値]` と `%property[プロパティ名]` を `implemented`。壊れ方とログ: 書けない名前は sylphya の `warn!` 1 件・控えたは `info!`・失敗は `error!`・引数の欠けは `warn!`・`%property` の値なしは空の文字列と `debug!`。`\![embed,…]` の持ち主を `sakura-embed-directive`。
- `shiori.toml`: `list_shiori_event:property.get:1`・`property.set:1` の持ち主を `property-ipc-transport`、note の「経路そのものの判断は property-query-channels が持つ」を `property-ipc-transport` へ。
- `property.toml`: サウンドの 18 行の「語彙表だけを触る spec: property-query-channels」を「…: areka-P0-sylphya-set-ledger」。2.10 で分かれ方が「受理＋警告＋非反映」から運行の値へ変わる 4 行（`currentghost.seriko.sticky-window`・`pause`・`playing`・`position`）の「書き込み」の文を、ほかの SET 有効の行と同じ「型シームの予約のみ・実書込なし」の形へ。（設計の討議の決め 8）。
- `doc/COMPAT_ARCHITECTURE.md` §8 に 1 行: 値が無い・読めない名前の `%property` は空の文字列（`debug!`）／`%property[]`・閉じなしは綴りのまま／値は台本を組む時点で決める（同じ台本の前の `\![set,property]` は映らない）／差し込んだ値はタグとして読み直さない（SSP は未測）／`\![set,property]` の名前なし・空・値なしは書かずに `warn!`・余分な引数は捨てる／書けない名前は書かずに sylphya の `warn!` 1 件・運行の値はフルキーでも末尾形でも断る・読めない名前は書く前に断る。根拠は「SSP の実測」の表と正典の沈黙。
- `doc/ssp-mcp/areka-tools.md` には触らない（7.4）。

## Data Models

### Domain Model
- 書き 1 件 = （名前, 値）。問い手と層は列の書く口に固定（ゴースト自身の問い手・ゴーストの層）。
- 写しの `%property` の項 = 鍵 `property[名前]`（台本の綴りそのまま）→ 値（文字列・無ければ空）。写しは源の 1 回の呼び出しで凍る。

## Error Handling

### Error Strategy
- 台本の再生は、どの失敗でも止めない（2.8）。利用者へのダイアログも台詞も出さない。
- 記録の無い失敗の道を作らない。分かれ道ごとの記録は「分かれ道」の図と PropWriteQueue の表のとおり。panic は使わない（列のアクターの panic は join で観測される）。

### Error Categories and Responses
- 台本の誤り（名前なし・空・値なし）: 書かずに `warn!`。余分な引数は `debug!` で書く。
- 判定で断る（書けない名前・運行の値・読めない名前）: 書かずに sylphya の `warn!` 1 件。列は `debug!` だけ。
- 控えた（読み取りだけの走り）: `info!`。
- 書けなかった（ファイル・番人が止まっている・住み場所なし）・列が止まっている: `error!`。
- `%property` の値なし・読めない名前: 空の文字列と `debug!`。
- 待ち合わせの失敗（列が止まっている）: `error!` を残して読みに進む。

### Monitoring
- 記録の `event` の欄: `property_set_no_name`・`property_set_no_value`・`property_set_extra_args`・`property_set_written`・`property_set_refused`・`property_set_withheld`・`property_set_failed`・`property_set_queue_gone`・`property_write_settle_failed`・`property_var_unreadable`。値そのものはどの記録にも載せない。

## Testing Strategy

試験はどれも兄弟のファイルに置き、名前に spec 名や要件の番号を書かない。期待値は試験の中に文字として書く（表や実装から導かない）。

- **字句**（`lexer_property_var_tests.rs`）: `%property[baseware.name]` が 1 つの `SysVar("property[baseware.name]")`・前後の本文が残る・丸括弧を含む名前 `%property[currentghost.scope(0).scaling]`（名前は `currentghost.scope(0).scaling` 全体）・名前の中に `[` がある `%property[a[b]`（最初の `]` で閉じ、名前は `a[b`）・`%property[]` と閉じなしは今の字句・`%property` の後に `[` が無い・`%Property[x]`・タグの角括弧の中（`\q[A%property[x]B,OnX]`）は今の字句・`substitute_system_vars` が同じ所を置き換える・`property_var_names` の順と重複なし（8.3・4.1・4.4・4.5・4.9・5.1）。
- **写しの解決**（`sysvar_property_tests.rs`）: 写しに無い `property[x]` は空の `Text`、写しにあればその値、`%username` などの今の腕は変わらない、`expand_system_vars` が `%property[…]` を空の値で置き換えても照合で戻らない（4.3・4.7・5.2）。
- **鍵の表**（`keytable_full_key_tests.rs`）: `currentghost.shelllist(master).menu`・`CurrentGhost.Sound(BGM).Pause`・`currentghost.scope(0).surface.num`・`currentghost.char2.bind.menu`・`currentghost.seriko.cursor.scope(0).mousedownlist(Head).path` が `Refused(RuntimeCommand)`、`surface.num`・`menu` は今のとおり `RuntimeCommand`、`currentghost.seriko.cursor.scope(0).mousedownlist(Head).name` は `NotSettable`、`a..b`・`foo(bar`・空は `Refused(Unreadable)`（窓の重なり順の名前が書けない正準の語彙のままであることは、`crates/areka-placement/src/zorder_property_deferral_tests.rs` の今の試験が見張る＝sylphya の試験にはその語を書かない）。同じ名前を `Kvs::set`（本物の番人・ゴーストの層）と `SylphyaPublisher::set` へ流し、どれも書かれず sylphya の `warn!` が名前ごとに 1 件（2.10・2.11・8.1 の名前で書く道の口）。`SET_EFFECTIVE` の項目のうち先取りの 2 項を除く全部が `SET_EFFECTIVE_FULL_KEYS` に 1 つ以上の形を持つ。既存の `keytable_tests.rs`・`actor_tests.rs` の「読めない名前は書ける」の期待を断るへ改める。
- **受け口**（`prop_set_script_sink_tests.rs`・偽の列）: 名前と値で 1 件積む・空の値を積む・余分な引数は 3 つ目までで積み `debug!`・名前なし／空／空白だけ／値なしは積まず `warn!` 1 件・`\![set,zorder,…]`・`\![get,property,…]`・`areka.prop.set` は積まない・列が止まっていれば `error!`（1.1・1.7・2.5〜2.7・5.3・8.1）。
- **列**（`prop_write_queue_tests.rs`・偽の書く口）: 4 つの結果それぞれの記録の水準と件数（`Refused` は列の側の `warn!` 0 件）・3 件を積むと書く口が積んだ順に呼ばれる・遅い書く口でも `enqueue` はすぐ返る（待たない）・`settle` は前に積んだ書きが済むまで返らない・送信端が全部落ちると残りを片づけて抜ける（1.6・2.1〜2.4・3.1〜3.3・8.1）。
- **源の充填**（`sylphya_wiring_property_tests.rs`・本物の sylphya）: 自由な名前を `Kvs::set` で書いた後、`%property[My.Flag]` の台本で源を呼ぶと写しに値、無い名前・読めない名前は空、`\![get,property]` の受け口（`PropGetCueSink`）が同じ名前で返す値と一致、翻訳用と再生用の源が同じ値（4.2・4.3・4.8）。
- **書いて読み返す**（`runtime_property_set_tests.rs`・本物の実行系と sylphya・`TickerMode::Disabled`）: 台本 A の `\![set,property,my.flag,v]` の後、台本 B の `%property[MY.FLAG]` と `\![get,property,OnX,my.flag]` が `v`。同じ台本の中の `%property[my.flag]` は書く前の値。台本 A を `\![set,property]` に達する前に打ち切ると書かれない。同じ名前を 2 回書くと後の値。同じ台本の `\![set,property,my.flag,v]\![get,property,OnX,my.flag]` は、書く口を遅くした列でも `OnX` の `Reference0` が `v`（3.4）。`currentghost.sound(bgm.wav).pause` は書きでは運行の値で断られ、読みでも同じ名前として引かれる（1.8）。書く口を遅くした列でも B の値は A の書きの後（1.2・1.3・3.2・3.3・4.6・8.2）。本番では `%property` の値はほとんど kanade の翻訳の前の展開で決まるので、読み返しは再生の源の道と翻訳の展開の道の両方を通す形で組む。
- **受け取り手の表**: 見本の表に 1 行（`samples_cover_exactly_the_ledger_rows`）・`consumer_of("set", Some("property")) == Some(PropertySet)`・本体の合意の試験で runtime の 11 の受け口のどれにも届かない・受け口の試験で `PropGetCueSink`・`PropSetCueSink` が拾わない（6.1〜6.3）。
- **既存の試験**: `%` の差し込み・`\![set,…]` の他の第 1 引数・`\![get,property]`・emo2 の実走の試験が緑のまま（5.1〜5.5・8.4）。

## Performance & Scalability
- 書きの列はゴーストごとに 1 本のスレッド。積まれなければ受信で眠る。
- 待ち合わせ（`settle`）はトークの起こしごとと翻訳ごとに 1 回の往復。今の表では名前で書ける鍵はメモリーにしか住まないので、列が空なら往復だけ、積んでいてもメモリーの書きの返事まで。
- `property_var_names` は台本を 1 回走査する（`scan` を分け合う）。台本に `%property[` が無ければ sylphya へは聞かない。大きな台本でも走査は 1 回で、値の引きは名前の数だけ。

## 設計の討議の決め（2026-11-28・全議題を推奨案で確定）

1. **書き込みの待ち方**: 書きの列＋次の台本の前の待ち合わせ（`settle`）。トークのスレッドで待つ案は、名前で書ける鍵がファイルに住むと再生が止まる（3.1）。sylphya に「送るだけ」の口を足す案は、番人の読みがファイルの書きの列を待たないので 3.3 を守れない。
2. **`%property` の値の源**: 源が台本を受け取り、出た名前だけを引いて写しに入れる（R2）。sakura は写しを読むだけ（I/O なし）のまま。
3. **同じ台本の中の set の後の get**（検証の指摘 1）: `PropGetCueSink` が読む前に書きの列の `settle` を待つ（要件 3.4）。読みとイベントの送りはトークのスレッドのままで、同じトークの他のイベントとの順は変わらない。待つのは前に積んだ書きの返事だけ（get はもともと番人の返事を同期で待つ）。
4. **末尾形の当て方と葉の行**: 残す（2.10 の「葉の名前だけでなく」・鍵の表の行を変えない）。`menu`・`surface.num` の単独は運行の値、`myplugin.name` は書けない正準の語彙のまま。
5. **先取りの 2 項（`seriko.cursor.name`・`seriko.tooltip.name`）**: フルキーの形を持たせない（正典に SET の定めが無い）。フルキーは書けない正準の語彙で断る。
6. **読めない名前の断りの理由**（検証の指摘 2）: 新しい区分 `Refusal::Unreadable`。`rule_of(KEY_TABLE, 名前).by_name` が `Refused(Refusal::Unreadable)` を返すので、MCP の側が引き直しても理由が取れる（`mcp-set-property` の頼みどおり）。MCP の答えでは、もとからある「理由が引けない」の答え（`NG:this property cannot be written by name`）に当てる＝`doc/ssp-mcp/areka-tools.md` の答えの表は変わらない。後に着地する側が写しの `match` に腕を 1 つ足す。
7. **括弧の中の `.`**（検証の指摘 3）: `parse_dotted` が括弧の外の `.` だけで区切る（要件 1.8・`key.rs`）。正典の要素名はファイル名/パス/URL そのもの。読み（`\![get,property]`・`%property[…]`）と書き（判定）が同じ名前で同じ区分になる。
8. **`property.toml` の SET 有効の 4 行**（`sticky-window`・`pause`・`playing`・`position`）: 本 spec で直す。
9. **受け取り手の表の担当の種類**: 新しい種類 `PropertySet`。
10. **「MCP の口でも同じ結果」の試験の置き場**: 本 spec は両方の口が通る `Kvs::set` と `rule_of` の区分で確かめる。`mcp-set-property` と本 spec のうち後に着地する側が、本体の `runtime_tests/` に両方の口を通す試験（フルキーの運行の値・読めない名前・括弧の中に `.` のある名前）を足す。
- **`%property` の綴りの大小**: 大小を区別する（SSP の実測）。

- **リスク**: フルキーの形の綴りのうち、`surface.num`・`seriko.defaultsurface`・`animation.num`・`balloon.mousecursor` の族と `bind.menu` の頭は、実装の最初のタスクで ukadoc の原文を逐語で引いて固める（SetEffectiveFullKeys の注）。
- **リスク**: 源の形の変更は試験の注入口（閉包）の 20 ほどのファイルに及ぶ。直しは引数を受けるだけで、振る舞いは変えない。

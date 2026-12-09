# 設計: sakura-raise-directive

## Overview

**Purpose**: 台本の正典のタグ `\![raise,イベント名,r0,r1,…]` と、返事を使わない兄弟の `\![notify,イベント名,r0,r1,…]` を、areka で正典どおりに動かす。台本がタグに着いた時に、その台本を再生しているゴーストの SHIORI へ、書かれた名前のままイベントを送り、第 3 引数以降を Reference0 から順に載せる。

**Users**: ゴーストの作者（1 つの台詞の後に次のイベントの台詞をつなぐ書き方・SSP 向けの pasta のノベルの `\x\![raise,OnPlayNext]`）と、SHIORI の作者（`SenderType: internal,raise` と `SecurityLevel` で出どころを見分ける）。

**Impact**: 今はタグが読み飛ばされて、その先の台本が始まらない。本 spec は、areka の芯の輪「イベントを投げ、さくらスクリプトが返ったら再生する」を台本の側から回す道を 1 本足す。輪の決まり（返事の台本は今の台本を置き換える）と、許可したイベントの表は変えない。

### Goals

- `\![raise]`・`\![notify]` に着いたら、1 回だけ SHIORI へ送る（GET／NOTIFY）。名前は書かれたまま、Reference は台本の引数の数のまま。
- 返った台本はふつうの返事と同じに再生する（置き換え）。204 と 200 で値が空の返事は「返事なし」として何もしない。
- 置き換えられた台本の `\![raise]` は、着いた時点が置き換えの前でも後でも送らない（kanade が処理する時点でトークの番号を照らす）。
- `SenderType: internal,raise` と、台本の安全度から決めた `SecurityLevel` を付け、返った台本の安全度を上げない。
- 送らなかったどの道にも記録を残し、トークを止めない。`check_script`・網羅台帳・`doc/COMPAT_ARCHITECTURE.md` §8 を実装に合わせる。
- 初回起動の挨拶が `\![raise]` の返事で置き換えられても、次の起動を初回にしない。起動の記録（`areka.boot.count`）は、挨拶が終わった時点（最後まで流れた・置き換えられた・利用者が打ち切った）で kanade が 1 回だけ書かせる。挨拶の末尾に添える cue（epilogue）の仕組みは除き、記録を書く道を 1 本にする。

### Non-Goals

- `\![raiseother]`・`\![notifyother]`・`\![raiseplugin]`・`\![notifyplugin]`・`\![timerraise]`・`\![timernotify]`・`\![embed]`。
- ノベルの「続きを示すキューコマンド」（`\![play,next,…]`）・目印（`\![play,mark,…]`）・バックログ。本 spec の伝言（`KanadeMsg::ScriptRaise`）は、後でそれらが「書かれた名前のまま送る」に乗れる形にするだけで、`play` の命令は足さない。
- 許可したイベントの表（`ALLOWED_EVENT_IDS`）・返事の台本の置き換えの決まり・MCP の `raise_event` の振る舞い・`\![get,property]` の道。
- SSP の「次の明示の待ちまで残りを流してから切り替える」の再現（§8 に違いとして残す）。

## Boundary Commitments

### This Spec Owns

- 台本の `\![raise,…]`・`\![notify,…]` を拾う受け口（`ScriptRaiseCueSink`）と、その実行系への登録。
- kanade への伝言 `KanadeMsg::ScriptRaise`（名前・Reference・GET/NOTIFY・トークの番号・安全度）と、運行表の入力 `Input::ScriptRaise`。
- 送るか送らないかの判断（相・保留・トークの番号の照合・名前の検査）と、`EventId::ScriptRaise` の唯一の構築点。
- `\![raise]` の返事のうち 200 で値が空のものを「返事なし」とみなす腕（`\![raise]` の返事の名札でだけ効く）。
- 出どころの札: `ScriptOrigin::RAISE`（`internal,raise`・SSTP でない）と、`RequestOrigin::of_event` の `EventId::ScriptRaise` の腕。
- 消費者台帳の担当 `CommandConsumer::ScriptRaise` と行 `("raise", None, …)`・`("notify", None, …)`、見本、本体の合わせの檻。
- 網羅台帳の `\![raise,…]`・`\![notify,…]` の 2 行と、`doc/COMPAT_ARCHITECTURE.md` §8 の行。
- 起動の記録を書く時点と道: kanade の起動の台詞の見張り（`schedule/talk_record.rs`）が `BootTalkEnded` と同じ所で出す `Action::RecordBoot`、それを実行する殻の腕、ゴーストの側の書き手（`runtime.rs` の `apply_boot_record_gate` が据える `KanadeConfig::boot_record`）。
- 挨拶の末尾に添える cue の仕組みの撤去（`EpilogueCommand`・`StartTalk::epilogue`・`KanadeConfig::first_boot_epilogue`・空の台本で記録だけを流すトーク・`append_epilogue`）。

### Out of Boundary

- 返事の台本の再生・置き換え・翻訳（`OnTranslate`）の仕組み。本 spec はそれらを今のまま使う（定常の返事の腕 `steady.rs` は触らない）。
- 台本の出どころで断るタグの表（`script_restriction.rs`）。返った台本は出どころを抱えて再生されるので、今の表がそのまま効く。
- SHIORI の版ごとの札の書き方（`areka-shiori-client` の `shiori2.rs`・`shiori3`・`shiori4.rs`）。
- dispatcher の置き換え（古いトークの糸を閉じて合流する）と、`\x`・`\_w` の待ち。
- `\![get,property]` の受け口と `KanadeMsg::PropertyEvent` の道（作りを変えない）。
- kanade の `schedule/events.rs`（986 行）・`schedule/steady.rs`・`schedule/anchor.rs`・`schedule/steady_choice_script.rs`（同じウェーブの `mcp-user-response` が触りうる）。
- `areka.prop.set` の受け口（`PropSetCueSink`）と消費者台帳の `PropertyWrite` の行。台本から書ける areka の命令として今のまま残す（起動の記録の道からは外れる）。
- 起動の台詞の見張りの条件（終了・切替の相へ入ったら見張りを外して `BootTalkEnded` を送らない）と、`areka-session` の `BootTalkEnded` の受け手（`seat_arrival.rs`）。どちらも変えない。

### Allowed Dependencies

- 受け口（`areka-ghost`）→ `areka_kanade`（`KanadeMsg`・`msg::ScriptRaise`・`ShioriMethod`・`sstp::validate_notify`）・`areka_sakura::contract`（`CueSink`・`TalkCue`・`ScriptOrigin`・`TalkId`）・`areka_talk`（`SecurityLevel`・`TalkMeta`）・`crate::sink::BootCueSink`。
- kanade（運行表）→ 既存の `change::drop_reason`・`current_talk_id`・`has_script`・`ExecutionStatus::derive`・`sstp::validate_notify`。
- `areka-runtime` の台帳 → 依存の追加なし（行と担当の名前を足すだけ）。
- 起動の記録の書き手（`areka-ghost` の `runtime.rs`）→ `areka_sylphya`（`SylphyaPublisher::persist_put`・`PersistKey::BootCount`・`PersistScope::Ghost`）・`areka_kanade::msg::BootRecordSink`。どれも今の依存の内。kanade は sylphya を知らないまま（書き手はクロージャで受ける）。
- 依存の向き: `areka-talk`（語彙）→ `areka-kanade`（伝言・判断・札）→ `areka-ghost`（受け口・登録）。上流へ向かう参照は作らない。
- 使わないもの: `windows`・`windows-core`・`windows-numerics` クレート（新しいファイルでも）。`Cargo.toml`・`Cargo.lock` は触らない。`areka-runtime` に新しいファイルを足さない。

### Revalidation Triggers

- `KanadeMsg::ScriptRaise`／`msg::ScriptRaise` の形の変更（後の `\![play,next/mark]` の spec が乗る口）。
- `BootCueSink::begin_talk` の呼ばれ方（複製の直後・最初の cue より前に 1 回）や、`StartTalk::origin` の意味の変更。
- kanade の「受け箱の伝言は、前の伝言の往復（翻訳を含む）を全部済ませてから読む」作り（`drive_translating`）の変更。起動の挨拶の中の `\![raise]` を送れる根拠がここにある。
- `value_replaces_active_talk` の決まりと、返事の名札の照らし方の変更。
- 消費者台帳の「1 つの名前に担当は高々 1」の決まりの変更。
- 起動の台詞の見張り（`observe_boot_talk`）の条件の変更（定常・終了と切替の保留なし・今のトークが挨拶でない、で 1 回。終了と切替の相では見張りを外す）。起動の記録を書く時点がこれに乗る。
- `KanadeConfig::boot_record` を据える条件（`apply_boot_record_gate` が初回のときだけ据える）の変更。

## Architecture

### Existing Architecture Analysis

- `\![get,property]` の道（`PropGetCueSink` → `KanadeMsg::PropertyEvent` → `change::on_property_event` → `EventId::Property` の GET → 定常の返事の腕で置き換え）が手本である。同じ「台本のスレッドの受け口から kanade へ頼み、待たずに再生を続ける」形に乗る。
- 台本の出どころとトークの番号は、dispatcher が複製ごとに `BootCueSink::begin_talk(talk_id, origin, meta)` で受け口へ渡す。`talk_id` は kanade が `take_talk_id` で振った番号そのもので、kanade は `current_talk_id(&phase)` で今のトークの番号を引ける。**新しい識別子は作らず、この `TalkId` を伝言に載せる。**
- kanade の往復は受け箱の 1 本の糸で行い、`drive_translating` は返事（翻訳を含む）を受け箱の次の伝言より先に戻す。つまり運行表の判断は、ある伝言の処理の間に別の伝言が割り込まない。
- 返事の振り分けは `&'static str` の名札（`actor.rs` の写し）で行う。定常の腕は名札が `OnSecondChange`・倍率の 2 語でなければ置き換える（`value_replaces_active_talk`）。
- 起動の記録は今、`apply_boot_record_gate` が初回のときだけ `first_boot_epilogue` に `areka.prop.set` の cue を据え、kanade が挨拶の `StartTalk` の末尾に添え（起動の根も `OnBoot` も 204 なら、空の台本で記録だけを流すトークを起こす）、sakura が末尾の cue まで流したときだけ `PropSetCueSink` が書く。挨拶が最後まで流れないと書かれない。一方 kanade は、起動の台詞の見張り（`talk_record.rs` の `observe_boot_talk`）で「挨拶が今のトークでなくなった」を起動ごとに 1 回だけ判断し、`BootTalkEnded` を出している（最後まで流れた・置き換えられた・打ち切られた・挨拶が無い、のどれでも。終了・切替の相へ入ったら出さない）。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph TalkThread
        Cue[talk cue]
        Sink[ScriptRaiseCueSink]
    end
    subgraph Kanade
        Actor[actor shell]
        Judge[schedule script_raise]
        Route[schedule route]
        Steady[steady reply arm]
    end
    Dispatcher[dispatcher]
    Shiori[SHIORI]
    Cue --> Sink
    Dispatcher -->|begin_talk talk_id origin| Sink
    Sink -->|KanadeMsg ScriptRaise| Actor
    Actor -->|Input ScriptRaise| Judge
    Judge -->|ShioriRequest GET or NOTIFY| Actor
    Actor --> Shiori
    Shiori -->|reply| Actor
    Actor -->|ShioriReply label ScriptRaise| Route
    Route -->|empty value| Route
    Route -->|script or 204 or failure| Steady
    Steady -->|StartTalk| Dispatcher
```

**Architecture Integration**:
- 選んだ形: プロパティの道と並べて新しく足す（gap 分析の案 B）。ただし伝言は「台本が名前を書いたイベントを起こす」一般の形にし、後の `\![play,next/mark]` が同じ口に乗れるようにする。`PropertyEvent` は一般化しない（理由は「Key Decisions」の 1）。
- 境界: 受け口は「選ぶ・検査する・番号と安全度を添えて頼む」だけ。送るかの判断（相・保留・置き換え）は kanade だけが持つ。受け口は相を知らない。
- 守る前例: 汎用キャリアの名前による自己選別（1 名前に担当 1）・`validate_notify` による名前の検査・`drop_reason` による相の判断・出どころの網羅の `match`。
- steering への合わせ: ログの無い失敗の道を作らない（`warn!`）・メッセージボックスを出さない・状態は SHIORI が持ち areka にモードを足さない・遅らせる解を取らず状態の形（トークの番号を伝言に載せる）で解く。

### Key Decisions

1. **kanade の道の形＝案 B（並べる）**。`PropertyEvent` を一般化する案 C は採らない。`\![get,property]` の返しは、Reference をプロパティの値から作る・置き換えの照合をしない・空の値も再生する・札は `internal,property` の `local` 固定、と、本 spec が足す軸（トークの番号の照合・空の値の扱い・台本の安全度・GET/NOTIFY）の全部で違う。1 本にまとめると、判断・返事・札のどこでも種類の分岐が要り、まとめた利点が残らない。後の `\![play,next/mark]` は「書かれた名前を `\![raise]` と同じ道で送る」（pasta の取り決め）ので、乗る口は本 spec の `ScriptRaise` である。
2. **トークの番号で「置き換えられた」を決める（要件 1.8・1.9・2.4）**。kanade は `current_talk_id(&state.phase)` を引き、伝言の `talk_id` と違うトークが今のトークなら送らない。今のトークが無い（終わった・打ち切られて次が無い）か同じなら送る。番号は kanade が振ったものなので、照らすのに新しい状態は要らない（番号を振るのは `schedule/mod.rs` の `take_talk_id` だけで、dispatcher は `start.talk_id` をそのまま `begin_talk` へ渡す）。照合で「別の番号」になるのは利用者の入力などで置き換えられたときだけである: 受け口は台本の糸から、そのトークの完了の知らせより先に同じ受け箱へ伝言を送り、dispatcher は古い糸を閉じて合流してから次のトークを起こすので、「台本が自然に終わった後、kanade が伝言を読む前に無関係のトークが始まる」順は起きない。この順は運行表の試験で固める。
3. **安全度は台本の出どころの `is_external_treated()` で決め、`SecurityLevel` だけを載せる**。外からと扱う台本（レベルが `external`、または Owned でない SSTP）なら `External`、ほかは `Local`。`level` をそのまま使うと、Owned でない SSTP の受け口が入った時に `local` で送る道が残る。`SenderType`（`internal,raise`）と SSTP でないことは `\![raise]` で決まっているので、`EventId` に `RequestOrigin` 丸ごとは持たせない。
4. **200 で値が空の返事は、`\![raise]` の返事の名札でだけ「返事なし」にする**（要件 2.2）。運行表の振り分け（`schedule/mod.rs` の `route`）に、名札が `SCRIPT_RAISE_ORIGIN` で値が空の返事を受ける腕を 1 本足し、何もせずに返す。定常の返事の腕（`steady.rs`）は触らず、ふつうのイベントの空の値の扱いは変わらない。
5. **起動の挨拶の中の `\![raise]` は、作りの保証に頼って送る**（要件 5.4）。挨拶のトークは `BootVersion{talk: Some}` で始まり、`basewareversion` の NOTIFY の返事で定常へ移る。この往復は同じ伝言の処理の中で済むので、挨拶の台本から届く `ScriptRaise` は必ず定常で判断される。`BootVersion` で送る腕は足さない（送ると、その返事が `basewareversion` の返事として起動の腕に取られる）。保証はゴーストの通しの試験で固める。返事が初回起動の挨拶を置き換えても起動の記録が書かれることは 9 で受ける。
6. **受け口は `begin_talk` を受ける前は送らない**。登録した原本は配られないので本番では起きないが、番号の無い伝言を作らないよう `warn!` を残して捨てる。既定の出どころを決める必要が無くなる。
7. **札の定数は `areka-talk` の `ScriptOrigin::RAISE`**。`SenderWord::Raise` と前例 `ScriptOrigin::PROPERTY` が同じファイルに在り、`origin.rs` の決まり「下流は語の組を定数で足す」に合う。
8. **記録の段**: 送ったときは kanade が `debug!`（名前・Reference の数・GET/NOTIFY・`SenderType`・`SecurityLevel`・トークの番号）。置き換えで送らなかったときは `info!`（利用者の操作の結果で、失敗ではない）。ほかの送らなかった道は `warn!`。
9. **起動の記録は、挨拶が終わった時点に kanade が書かせる。挨拶の末尾の cue（epilogue）の仕組みは除く**（要件 5.7）。本 spec で台本の途中の `\![raise]` の返事が挨拶を置き換えるようになると、末尾の cue が流れず、記録が書かれないまま起動のたびに `OnFirstBoot` が繰り返される（クリック・打ち切りでも同じ穴が前から在る）。
   - 時点: `observe_boot_talk` が `BootTalkEnded` を返すのと同じ所で、その前に `Action::RecordBoot` を 1 つ返す。最後まで流れた（`TalkDone` で今のトークが無くなった）・置き換えられた（今のトークが別の番号）・利用者が打ち切った・挨拶が無い（起動の根も `OnBoot` も 204・読み直しの起動）のどれでも、起動ごとに 1 回。終了・切替の相へ入って見張りが外れたら書かない（今と同じ。挨拶の途中で閉じた・切り替えたゴーストは次も初回として起きる）。
   - 書くか: 見張りを立てる時（`begin_boot`）に `config.boot_record.is_some()` を控える。`apply_boot_record_gate` は初回（記録が無い）ときだけ書き手を据える（今の `first_boot_epilogue` と同じ条件）。既定は `None`＝書かない。
   - 書き手: `KanadeConfig::boot_record: Option<BootRecordSink>`（`Box<dyn Fn() + Send>`）。殻が `Action::RecordBoot` で同期に呼ぶ。中身は `publisher.persist_put(PersistScope::Ghost, vec![(PersistKey::BootCount, "1")])` で待たない（今の `PropSetCueSink` と同じ書き方。読み取り専用の置き場・書けないときの扱いも同じ sylphya の中）。
   - 置き場の理由: 挨拶の終わりを決めている所は kanade の見張りの 1 か所だけで、そこで書けば記録の道が 1 本になる。`areka-session` の `BootTalkEnded` の受け手で書く案は採らない: 通知の受け手（UI の毎フレーム）が無い起動（`areka-ghost` の `boot`・その試験）では書かれず、記録の読み（`apply_boot_record_gate`）と書きが別の層に割れ、初回かどうかを通知に載せ直すことになる。`areka-ghost` で通知を中継して書く案も採らない: 糸を 1 本足し、公開の `GhostHandles`（試験が分解する）を変える。選んだ形は、kanade に疎結合の書き手を渡す前例（`ResourceSink`・設定の欄の `choice_wake`）に乗る。spawn の 3 関数の引数は変えず、`choice_wake` と同じく設定の欄にする。
   - 撤去の理由: `first_boot_epilogue` はこの記録のためだけにあり、ほかに据える所が無い。残すと、空のまま運ばれる `StartTalk::epilogue`・恒等にしか働かない `append_epilogue`・届かない空の台本のトークの腕と、それらを固める試験が残り、同じ記録を書く道が 2 本に見える。触るファイルは広い（File Structure Plan の撤去の一覧）が、どれも欄・腕・試験を消すだけで、`windows` クレートを使うファイルは無い。`PropSetCueSink` は台本から書ける `areka.prop.set` の受け口として残す。
   - 振る舞いの差: 初回で起動の根も `OnBoot` も 204 のとき、今は空の台本のトークを起こすので `basewareversion` の `Status` が `talking` になる。撤去の後はトークを起こさず `BootVersion{talk: None}` になり、`Status` の行が無い（ふつうの 204 の起動と同じ）。記録は定常に入った時点で書く。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 台本の受け口 | `areka-ghost`（既存）・`dola` の汎用キャリア `as_command_carrier` | `\![raise]`・`\![notify]` を名前で選ぶ | 新しい依存なし |
| 運行の係 | `areka-kanade`（既存）・`std::sync::mpsc` | 伝言・判断・送出・返事の振り分け | 新しい依存なし |
| 語彙 | `areka-talk`（`std` のみ） | `ScriptOrigin::RAISE` | 新しい依存なし |
| 台帳 | `areka-runtime`（既存ファイルだけ） | `check_script`・strict の担当の表 | 新しいファイルなし |
| 記録 | `tracing`・試験は `log-capture-kit` | 送った・送らなかったの記録と、その試験 | 既存 |
| 起動の記録 | `areka-kanade`（見張り・殻）・`areka-ghost`（書き手）・`areka-sylphya`（既存の `persist_put`） | 挨拶が終わった時点で `areka.boot.count` を書く | 新しい依存なし |

## File Structure Plan

### Directory Structure

```
crates/
├── areka-ghost/src/
│   ├── script_raise_sink.rs         # 新: \![raise]・\![notify] の受け口（選別・検査・番号と安全度を添えて kanade へ）
│   └── script_raise_sink_tests.rs   # 新: 受け口の決定論の試験（兄弟）
├── areka-ghost/tests/ghost/
│   └── script_raise_e2e_test.rs     # 新: 本番の結線（mock の SHIORI）で台本→受け口→kanade→SHIORI→再生を通す
└── areka-kanade/src/schedule/
    ├── script_raise.rs              # 新: 送るかの判断・EventId::ScriptRaise の唯一の構築点・返事の名札・空の返事の腕
    └── script_raise_tests.rs        # 新: 運行表の決定論の試験（兄弟）
```

### Modified Files

- `crates/areka-ghost/src/lib.rs` — `pub mod script_raise_sink;` の 1 行。
- `crates/areka-ghost/src/runtime.rs` — `PropGetCueSink` の隣（`kanade_tx` が在る唯一の所・`spawn_dispatcher` の直前）で `ScriptRaiseCueSink::new(kanade_tx.clone())` を `options.sinks` へ積む。
- `crates/areka-ghost/tests/ghost.rs` — `#[path = "ghost/script_raise_e2e_test.rs"] mod script_raise_e2e_test;` の 2 行。
- `crates/areka-kanade/src/msg.rs` — `pub struct ScriptRaise`、`KanadeMsg::ScriptRaise(ScriptRaise)`、`EventId::ScriptRaise(String, SecurityLevel)` と `as_str` の腕。
- `crates/areka-kanade/src/lib.rs` — `pub use msg::{…}` に `ScriptRaise` を足す。
- `crates/areka-kanade/src/actor.rs` — 網羅の `match` 3 か所: 伝言→入力の写し、返事の名札（`EventId::ScriptRaise(..) => SCRIPT_RAISE_ORIGIN`）、送出の檻（`Sstp`・`Property` と同じ `validate_notify` の腕に `ScriptRaise` を加える）。
- `crates/areka-kanade/src/request_origin.rs` — `of_event` に `EventId::ScriptRaise(_, level)` の腕（送り手 `areka`・`ScriptOrigin::RAISE.lowered_by(level)`）。
- `crates/areka-kanade/src/request_origin_tests.rs` — `ScriptRaise` の札と応答の基本の出どころの試験。
- `crates/areka-kanade/src/schedule/types.rs` — `Input::ScriptRaise(ScriptRaise)`。
- `crates/areka-kanade/src/schedule/mod.rs` — `mod script_raise;`（と試験の `#[path]`）、`route` の 2 腕（`Input::ScriptRaise` と、名札 `SCRIPT_RAISE_ORIGIN` の空の値の返事）。
- `crates/areka-kanade/src/schedule/change.rs` — `drop_reason` を `pub(super)` にする（判断を写さずに使い回す）。
- `crates/areka-talk/src/origin.rs` — `ScriptOrigin::RAISE` の定数。
- `crates/areka-talk/src/origin_tests.rs` — `RAISE` の語の組（`internal,raise`）の試験。
- `crates/areka-runtime/src/consumer_ledger.rs` — `CommandConsumer::ScriptRaise` と行 `("raise", None, ScriptRaise)`・`("notify", None, ScriptRaise)`。
- `crates/areka-runtime/src/consumer_ledger_test_support.rs` — 見本の行 2 つ。
- `crates/areka-runtime/src/script_restriction_tests.rs` — `probe_for` の `CommandConsumer` の網羅の `match`（既定の腕なし）に `| CommandConsumer::ScriptRaise` を 1 行足す（無いとコンパイルが止まる）。
- `crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` — `runtime_sink_of` の `None` の腕に `ScriptRaise` を加える。
- `crates/areka/src/mcp/check_script_judge_tests.rs` — 「`\![raise]` は担当が無い」を固定した既存の試験を、担当の無い別の正典の命令（例 `\![raiseother,…]`）へ差し替え、`\![raise]`・`\![notify]` が知っている命令として黙ることを確かめる試験を足す。
- `doc/ukadoc-coverage/ledger/sakura-script.toml` — `\![raise,…]` の行と `\![notify,…]` の行（状態・持ち主・互いへの `same-feature` の `links`・`note` の「壊れ方」「ログ」）。
- `doc/COMPAT_ARCHITECTURE.md` — §8 の表に行を足す（下の「互換の文書」）。

起動の記録（書く時点と書き手）:

- `crates/areka-kanade/src/msg.rs` — `pub type BootRecordSink = Box<dyn Fn() + Send>;`、`KanadeConfig::first_boot_epilogue` を `boot_record: Option<BootRecordSink>`（既定 `None`）に置き換える。`use crate::talk::EpilogueCommand` を除く。
- `crates/areka-kanade/src/schedule/types.rs` — `Action::RecordBoot`（変種を 1 つ足すだけ）。
- `crates/areka-kanade/src/schedule/talk_record.rs` — `BootWatch` に `record: bool`、`begin_boot` に引数 `record`、`observe_boot_talk` は `Vec<Action>`（`record` なら `RecordBoot` を `Notice(BootTalkEnded)` の前に）を返す。`mod.rs` の `actions.extend(…)` の行はそのまま通る。
- `crates/areka-kanade/src/schedule/talk_record_tests.rs` — 下の「Testing Strategy」。
- `crates/areka-kanade/src/schedule/boot.rs` — `to_baseware_version` から epilogue の添付と空の台本のトークの腕を除き、`begin_boot` に `config.boot_record.is_some()` を渡す。読み直しの腕の注記を直す。
- `crates/areka-kanade/src/actor.rs` — `execute_batch` に引数 `boot_record: Option<&BootRecordSink>`（`choice_wake` の隣・呼び手は `config.boot_record.as_ref()`、試験の入口 `execute_actions` は `None`）と `Action::RecordBoot` の腕。同じウェーブの `mcp-user-response` とは足すだけの約束なので、既存の行の変更はこの引数の 3 か所に限る。
- `crates/areka-kanade/src/actor_stop_notify_tests.rs` — `RecordBoot` で書き手を 1 回呼ぶ・書き手が無ければ `warn!` で続ける試験。
- `crates/areka-ghost/src/runtime.rs` — `apply_boot_record_gate` に `&SylphyaPublisher` を渡し、初回のときだけ `config.boot_record` に書き手を据える。`use areka_talk::EpilogueCommand` を除く。
- `crates/areka-ghost/src/runtime_tests.rs` — 初回は書き手が在り、呼ぶと `BootCount="1"` が Ghost の範囲に書かれる・記録が在れば書き手が無い。
- `crates/areka-ghost/tests/ghost/script_raise_e2e_test.rs`（新・上に挙げたもの）— 初回起動の挨拶が `\![raise]` の返事で置き換えられた後・利用者が打ち切った後の次の起動が `OnBoot` になる通しの試験。

挨拶の末尾の cue の仕組みの撤去（欄・腕・試験を消すだけ・`StartTalk` の構築の行から `epilogue:` の行を消す）:

- `crates/areka-talk/src/lib.rs`・`tests.rs` — `EpilogueCommand` と `StartTalk::epilogue`。
- `crates/areka-sakura/src/compile.rs`・`drive.rs`・`compile_sheet_tests.rs`・`drive_choice_tests.rs` — `append_epilogue` とその呼び出し・試験。
- `crates/areka-kanade/src/msg_tests.rs`・`schedule/boot_reload_tests.rs`・`schedule/boot_reply_branch_tests.rs`・`schedule/talk_meta_tests.rs`・`schedule/translate_path_tests.rs`・`schedule/translate_tests.rs`・`schedule/translate.rs`（注記だけ）・`tests/kanade/common/common_smoke.rs` — epilogue を据える・確かめる所を、書き手と `RecordBoot` の確かめに直すか消す。
- `crates/areka-ghost/src/prop_sink.rs`（試験の module の epilogue の通し）・`dispatcher_slot_tests.rs`・`tests/ghost/emo2_greeting_e2e_test.rs`・`tests/ghost/spine_e2e_test.rs`（注記）・`tests/ghost/spine_e2e_test_s1_boot_success.rs` — 末尾の `areka.prop.set` の cue を期待の列から除き、記録が書かれたことは置き場で確かめる。
- `crates/areka-seriko/tests/common/mod.rs`・`crates/areka/src/runtime_tests/spine_conformance_support_stage_tests.rs`（注記）— `StartTalk` の構築の行。

どのファイルも `windows` クレートを使わない（`consumer_ledger.rs`・`consumer_ledger_test_support.rs`・`check_script_judge_tests.rs` の `windows` の字は `windowstate` の文字列だけ。撤去の一覧の `emo2_greeting_e2e_test.rs`・`spine_e2e_test_s1_boot_success.rs`・`compile_sheet_tests.rs` の当たりはスライスの `.windows(2)` だけ）。`Cargo.toml`・`Cargo.lock` は触らない。kanade の `lib.rs` は起動の記録のためには触らない（`msg` は公開の module なので `areka_kanade::msg::BootRecordSink` で届く）。`areka-session` は触らない。ウェーブの約束の外に出るのは撤去の一覧の `areka-talk`・`areka-sakura`・`areka-seriko` の試験の共通部品・本体の試験で、どれも同じウェーブのほかの spec の持ち場に挙がっていない。`areka-seriko` は `idle-alloc-churn` が `looper`・`state` を触りうるが、本 spec が触るのは `tests/common/mod.rs` の `StartTalk` の構築の 1 行だけである。

## System Flows

### 着く・送る・返事で置き換える

```mermaid
sequenceDiagram
    participant Talk as talk thread
    participant Sink as ScriptRaiseCueSink
    participant K as kanade
    participant S as SHIORI
    participant D as dispatcher
    D->>Sink: begin_talk talk_id origin
    Talk->>Sink: cue raise OnX a b
    Sink->>K: ScriptRaise id refs Get talk_id level
    Note over Talk: 待たずに後ろを再生し続ける
    K->>K: drop_reason and talk_id check
    K->>S: GET OnX SenderType internal raise
    S-->>K: 200 script
    K->>S: OnTranslate
    S-->>K: translated
    K->>D: StartTalk new talk
    D->>Talk: close and join
    Note over Talk: 後ろの文字とまだ着いていない raise は流れない
```

- 返事が 204・200 で値が空・NOTIFY なら、kanade は何もしない。古いトークはそのまま続き、次の `\![raise]` も同じ道で送られる（SSP の測りの例 2 と同じ）。
- 古いトークが、返事の処理の間にもう 1 つの `\![raise]` に着いて伝言を積んでいた場合、kanade がそれを読む時の今のトークは新しいトークなので、番号が違い送らない（`info!`）。返事が届いた時点で置き換える決め（要件 2.3）と、置き換えられた台本の `\![raise]` を送らない決め（要件 1.9・2.4）は、この 1 つの照合で両方満たす。

### 送るかの判断

```mermaid
flowchart TD
    In[Input ScriptRaise] --> P{drop_reason}
    P -->|not steady or close or change pending| W1[warn script_raise_not_steady]
    P -->|none| T{current talk}
    T -->|other talk| I1[info script_raise_replaced]
    T -->|same talk or none| V{validate_notify}
    V -->|error| W2[warn script_raise_invalid]
    V -->|ok| Send[debug script_raise_sent and ShioriRequest]
```

- `drop_reason` が先: 終了・切替の保留中は、同じトークでも送らない（要件 5.3）。
- 名前の検査は受け口でも済ませるが、送出の前の最後の檻としてもう一度行う（`PropertyEvent` と同じ二重の檻）。

### 起動の記録

```mermaid
flowchart TD
    Boot[to_baseware_version] --> Watch[begin_boot record is boot_record is_some]
    Watch --> Step[every step observe_boot_talk]
    Step --> C{phase}
    C -->|close or change phase| Drop[drop watch no record]
    C -->|steady no pending and current talk is not greeting| End[RecordBoot if record then Notice BootTalkEnded]
    C -->|other| Step
    End --> Shell[shell calls boot_record]
    Shell --> Put[persist_put Ghost BootCount 1]
```

- 挨拶が `\![raise]` の返事で置き換えられたときは、返事の台本の `StartTalk` で今のトークが新しい番号になった同じ `step` の中で `RecordBoot` が出る。古い挨拶の後ろの文字が流れなくても記録は書かれる。
- 書き手は 1 起動に高々 1 回呼ばれる（見張りは `take` で外れる）。値は `"1"` の上書きなので、ゴーストの側が何度書いても結果は同じ。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 着いたら GET を 1 回・Reference0 から | ScriptRaiseCueSink・script_raise 判断 | `KanadeMsg::ScriptRaise`・`ShioriCall::Get` | 着く・送る |
| 1.2 | 綴りのまま・許可表と `On` で断らない | script_raise 判断・送出の檻 | `EventId::ScriptRaise`・`validate_notify` | 送るかの判断 |
| 1.3 | 特別な名前を持たない | ScriptRaiseCueSink・script_raise 判断 | 名前の比較をしない | — |
| 1.4 | 引数の逃がし | 字句（既存 `scan_bracket_args`）・ScriptRaiseCueSink | `as_command_carrier` | e2e |
| 1.5 | 空の引数も数える | ScriptRaiseCueSink | `tokens[1..]` をそのまま | e2e |
| 1.6 | 着く前の部分の後に送る | ScriptRaiseCueSink（cue の時刻に呼ばれる） | `CueSink::emit` | 着く・送る |
| 1.7 | 着いた順 | ScriptRaiseCueSink・kanade の受け箱（1 本の FIFO） | `Sender<KanadeMsg>` | 着く・送る |
| 1.8 | 終わった・打ち切られた後でも送る | script_raise 判断 | `current_talk_id` が無いか同じ | 送るかの判断 |
| 1.9 | 置き換えられていたら送らず記録 | script_raise 判断 | `ScriptRaise::talk_id` の照合・`info!` | 送るかの判断 |
| 2.1 | 返事はふつうと同じに再生 | 定常の返事の腕（既存）・返事の名札 | `SCRIPT_RAISE_ORIGIN`・`value_replaces_active_talk` | 着く・送る |
| 2.2 | 204・空の値は何もしない | 空の返事の腕・定常の腕（204） | `route` の名札の腕・`has_script` | 着く・送る |
| 2.3 | 届くまで続け、届いたらすぐ置き換え | ScriptRaiseCueSink（待たない）・dispatcher（既存）・script_raise 判断 | `begin_talk`・`current_talk_id` | 着く・送る |
| 2.4 | 置き換えられた台本の `\![raise]` を送らない | dispatcher（既存の close/join）・script_raise 判断 | 番号の照合 | 着く・送る |
| 2.5 | 正典に無い意味を足さない | 全体（待ちの印・モードを持たない） | — | — |
| 2.6 | 失敗はふつうと同じ | 横断の失敗の腕（既存） | `on_shiori_reply` へそのまま流す | — |
| 3.1 | `SenderType: internal,raise` | ScriptOrigin::RAISE・RequestOrigin | `of_event` | — |
| 3.2 | `SecurityLevel` は台本の安全度 | ScriptRaiseCueSink | `is_external_treated()`→`SecurityLevel` | — |
| 3.3 | v4 の post の `SEND` の中は `local` | ScriptRaiseCueSink（`HOST_POST` は Owned・`local`） | `begin_talk` の origin | — |
| 3.4 | 版ごとの書き方を変えない | shiori-client（既存・触らない） | `RequestOrigin::wire` | — |
| 3.5 | 返事の安全度を上げない | RequestOrigin・翻訳の出どころ（既存） | `base_of(id).lowered_by(応答)` | — |
| 4.1 | 外からの台本でも送り `external` を付ける | ScriptRaiseCueSink・script_raise 判断 | `SecurityLevel::External` | — |
| 4.2 | 外からの台本の返事は外からの扱い | RequestOrigin・`script_restriction`（既存） | `ScriptOrigin::RAISE.lowered_by(External)` | — |
| 5.1 | 名前が無い・空・空白だけ | ScriptRaiseCueSink | `warn!` `script_raise_empty_event` | — |
| 5.2 | 改行・NUL | ScriptRaiseCueSink・script_raise 判断 | `validate_notify` の `NotifyArgError` | 送るかの判断 |
| 5.3 | 切替・終了・起動前は送らない | script_raise 判断・ScriptRaiseCueSink（kanade が止まっている） | `drop_reason`・`send` の失敗 | 送るかの判断 |
| 5.4 | 起動の挨拶の中は送る | kanade の往復の作り（既存）・script_raise 判断 | `drive_translating` | — |
| 5.5 | メッセージボックスを出さない | 全体（記録だけ） | — | — |
| 5.6 | 送らなかったどの道も記録 | ScriptRaiseCueSink・script_raise 判断 | 下の「記録」の表 | — |
| 5.7 | 初回起動の挨拶がどう終わっても次の起動を初回にしない | 起動の記録（見張り・殻・書き手） | `Action::RecordBoot`・`KanadeConfig::boot_record`・`persist_put` | 起動の記録 |
| 6.1 | `\![notify]` は NOTIFY を 1 回 | ScriptRaiseCueSink・script_raise 判断 | `ShioriMethod::Notify`・`ShioriCall::Notify` | — |
| 6.2 | 返した値を使わず止めない | 横断の腕（定常の `Notified` は何もしない・既存） | `ShioriOutcome::Notified` | — |
| 6.3 | 名前・引数・判断・記録・`SecurityLevel` は raise と同じ | ScriptRaiseCueSink・script_raise 判断 | 同じ伝言・同じ判断 | 送るかの判断 |
| 6.4 | `SenderType: internal,raise` | RequestOrigin | `EventId::ScriptRaise` は method に依らない | — |
| 7.1 | `check_script` で `\![raise]` を知っている | 消費者台帳 | `("raise", None, ScriptRaise)` | — |
| 7.2 | `\![notify]` も知っている | 消費者台帳 | `("notify", None, ScriptRaise)` | — |
| 7.3 | 網羅台帳の 2 行 | 網羅台帳 | `sakura-script.toml` | — |
| 7.4 | §8 の行 | 互換の文書 | `doc/COMPAT_ARCHITECTURE.md` | — |
| 8.1 | 送ったときの記録 | script_raise 判断 | `debug!` `script_raise_sent` | 送るかの判断 |
| 8.2 | 使わない台本の振る舞いを保つ | 全体（名札の腕は `SCRIPT_RAISE_ORIGIN` だけ・既存の腕は触らない） | — | — |
| 8.3 | 許可表と固定名を保つ | `events.rs` を触らない・送出の檻の `Static` の腕は不変 | — | — |
| 8.4 | 決定論の試験 | 各試験ファイル | 下の「Testing Strategy」（初回起動の挨拶が置き換えられた・打ち切られた後の次の起動を含む） | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| ScriptRaiseCueSink | 台本の受け口（areka-ghost） | `\![raise]`・`\![notify]` を選び、検査し、番号と安全度を添えて kanade へ頼む | 1.1–1.7, 2.3, 3.2, 3.3, 4.1, 5.1–5.3, 5.5, 5.6, 6.1, 6.3 | `BootCueSink`（P0）・`KanadeMsg`（P0）・`validate_notify`（P1） | Service, Event |
| ScriptRaise 伝言 | kanade の伝言（msg.rs） | 台本が名前を書いたイベントの頼み | 1.1, 1.9, 3.2, 6.1 | `TalkId`・`ShioriMethod`・`SecurityLevel`（P0） | Event |
| script_raise 判断 | 運行表（schedule） | 送るかを決め、`EventId::ScriptRaise` を組む。空の返事を受ける | 1.2, 1.8, 1.9, 2.2, 2.4, 5.2, 5.3, 5.4, 6.3, 8.1 | `drop_reason`・`current_talk_id`（P0） | Service, State |
| 出どころの札 | `areka-talk`・`request_origin.rs` | `internal,raise` と安全度を札にし、返事の出どころの基にする | 3.1, 3.4, 3.5, 4.2, 6.4 | `ScriptOrigin`（P0） | Service |
| 殻の写し | `actor.rs` | 伝言→入力・返事の名札・送出の檻 | 1.2, 2.1, 2.6 | `refuse_unless_allowed`（P0） | Service |
| 消費者台帳 | `areka-runtime` | `check_script`・strict に担当を示す | 7.1, 7.2 | `ConsumerLedger::canonical`（P0） | State |
| 網羅台帳と互換の文書 | `doc/` | 実装の状態と areka の決めを残す | 7.3, 7.4 | — | — |
| 起動の記録 | 見張り（`talk_record.rs`）・殻（`actor.rs`）・書き手（`runtime.rs`） | 挨拶が終わった時点で起動の記録を 1 回書かせる | 5.7 | `observe_boot_talk`（P0）・`SylphyaPublisher`（P0） | Service, State |

### 台本の受け口

#### ScriptRaiseCueSink

| Field | Detail |
|-------|--------|
| Intent | 台本のスレッドで `\![raise]`・`\![notify]` の cue を拾い、kanade へ 1 回頼む（待たない） |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 2.3, 3.2, 3.3, 4.1, 5.1, 5.2, 5.3, 5.5, 5.6, 6.1, 6.3 |

**Responsibilities & Constraints**
- 汎用キャリア（`as_command_carrier`）の名前が `raise` なら GET、`notify` なら NOTIFY。ほかの名前は `debug!` で担当外として捨てる。名前が自分宛の非正準のキャリアは `warn!`（`PropGetCueSink` と同じ段の分け方）。
- 引数列の先頭がイベント名、残り全部が Reference（空の引数も 1 つ・`"…"` の解き方は字句の層の今の決まり）。名前を比べて特別扱いすることはしない。
- `begin_talk` で受けたトークの番号と出どころを控え、伝言に番号と安全度（`is_external_treated()` なら `External`、ほかは `Local`）を載せる。
- 相を見ない。送るかの判断は kanade に任せる。
- `#[derive(Clone)]` を持たず、`BootCueSink` を自分で実装する（一括の実装と重ならないため）。

**Dependencies**
- Inbound: dispatcher — `clone_box`・`begin_talk`・`emit`（P0）
- Outbound: kanade の受け箱 — `KanadeMsg::ScriptRaise`（P0）
- External: なし

**Contracts**: Service [x] / API [ ] / Event [x] / Batch [ ] / State [ ]

##### Service Interface

```rust
pub const SCRIPT_RAISE_CUE_NAME: &str = "raise";
pub const SCRIPT_NOTIFY_CUE_NAME: &str = "notify";

pub struct ScriptRaiseCueSink {
    kanade: Sender<KanadeMsg>,
    talk: Option<(TalkId, ScriptOrigin)>,
}

impl ScriptRaiseCueSink {
    pub fn new(kanade: Sender<KanadeMsg>) -> Self;
}

impl CueSink for ScriptRaiseCueSink {
    fn emit(&mut self, cue: TalkCue);
}

impl BootCueSink for ScriptRaiseCueSink {
    fn clone_box(&self) -> Box<dyn BootCueSink>; // talk は None の新しい複製
    fn begin_talk(&mut self, talk_id: TalkId, origin: ScriptOrigin, _meta: &TalkMeta);
}
```
- Preconditions: dispatcher が複製ごとに `begin_talk` を最初の cue より前に 1 回呼ぶ。
- Postconditions: 着いた `\![raise]`・`\![notify]` 1 つにつき、伝言 1 つか記録 1 件以上のどちらか。
- Invariants: 受け口は送出を待たない（`Sender::send` だけ）。伝言の `talk_id` は `begin_talk` で受けた番号。

**Implementation Notes**
- Integration: 登録は `runtime.rs` の `PropGetCueSink` の隣。`crates/areka-session/src/runtime_boot.rs` と `areka-runtime/src/lib.rs` は `kanade_tx` を持たず、ウェーブの約束にも反するので使わない。
- Validation: 受け口の試験は `log-capture-kit` で記録の有無を確かめる。
- Risks: 外からの台本が大量の `\![raise]` を書くと、その数だけ GET が出る（SSP と同じ。本 spec は数を絞らない）。

### kanade の伝言と判断

#### ScriptRaise 伝言（msg.rs・types.rs）

**Contracts**: Event [x]

```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptRaise {
    pub id: String,
    pub references: Vec<String>,
    pub method: crate::change::ShioriMethod,
    pub talk_id: crate::talk::TalkId,
    pub level: areka_talk::SecurityLevel,
}

pub enum KanadeMsg {
    // 既存の変種…
    ScriptRaise(ScriptRaise),
}

pub enum EventId {
    // 既存の変種…
    ScriptRaise(String, areka_talk::SecurityLevel),
}

pub(crate) enum Input {
    // 既存の変種…
    ScriptRaise(ScriptRaise),
}
```
- Trigger: 受け口が着いた cue 1 つにつき 1 回。
- Delivery: 返信端なし（送りっぱなし）。kanade の受け箱 1 本の FIFO で、同じトークの伝言は着いた順に処理される。
- Idempotency: 再送しない。kanade は 1 伝言につき要求を高々 1 つ作る。
- `EventId::ScriptRaise` の wire 形は名前そのもの（`as_str`）。`EventId::ScriptRaise` を作るのは `schedule::script_raise` の構築関数だけ。

#### script_raise 判断（schedule/script_raise.rs）

| Field | Detail |
|-------|--------|
| Intent | `Input::ScriptRaise` を送るか決め、送るなら GET／NOTIFY を組む。`\![raise]` の空の返事を受ける |
| Requirements | 1.2, 1.8, 1.9, 2.2, 2.4, 5.2, 5.3, 5.4, 6.3, 8.1 |

**Responsibilities & Constraints**
- 判断の順は「`drop_reason`（相・終了の保留・切替の保留）→ トークの番号 → `validate_notify`」。どれかで止まれば記録して行動なしを返す。
- 送るときは `ShioriCall::Get`／`Notify { id: EventId::ScriptRaise(id, level), references, status: ExecutionStatus::derive(&state.snapshot()) }` を 1 つ返す。Reference は詰めも補いもしない。
- 空の返事の腕は、状態を変えずに `debug!` を残して行動なしを返す（今のトークはそのまま続く）。
- 許可表（`ALLOWED_EVENT_IDS`）を引かない。`events.rs` に何も足さない。

**Dependencies**
- Inbound: `schedule::route` — `Input::ScriptRaise`・空の返事（P0）
- Outbound: `change::drop_reason`（`pub(super)` にする）・`super::current_talk_id`（子の module から見える）・`ExecutionStatus::derive`（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
pub(crate) const SCRIPT_RAISE_ORIGIN: &str = "ScriptRaise";

pub(super) fn on_script_raise(state: State, raise: ScriptRaise) -> (State, Vec<Action>);

pub(super) fn on_empty_reply(state: State) -> (State, Vec<Action>);
```
- Preconditions: `route` の `Input::ShioriReply` の腕のうち、`completes.awaiting`・`sstp_notify` の控えの腕より後、汎用の `on_shiori_reply` より前に、名札が `SCRIPT_RAISE_ORIGIN` で `ShioriOutcome::Value` の値が `has_script` で偽のものだけを `on_empty_reply` へ回す。
- Postconditions: `on_script_raise` の返す行動は `[]` か `[Action::ShioriRequest(_)]`。状態は変えない。
- Invariants: 送るのは `Phase::Steady` で、終了・切替の保留が無く、今のトークが無いか伝言の番号と同じときだけ。

##### State Management
- 新しい状態は持たない。今のトークの番号（相が抱える `ActiveTalk.talk_id`）を読むだけ。
- 並行: 運行表は純粋な関数で、kanade の 1 本の糸の中で呼ばれる。

**Implementation Notes**
- Integration: `route` に 2 腕、`types.rs` に 1 変種、`actor.rs` の 3 つの網羅の `match`。返事の名札が `OnSecondChange`・倍率の 2 語ではないので、台本の返事は定常の腕で置き換わる（`value_replaces_active_talk` を変えない）。
- Validation: 運行表の試験は `step` を直に駆動する（`change_property_tests.rs` と同じ組み立て）。
- Risks: 返事の名札の照らし方が変わると空の返事の腕が外れる。名札を定数 1 つにし、試験で固める。

#### 出どころの札（origin.rs・request_origin.rs）

**Contracts**: Service [x]

```rust
impl ScriptOrigin {
    pub const RAISE: ScriptOrigin = ScriptOrigin {
        sender_type: SenderType { head: SenderHead::Internal, rest: &[SenderWord::Raise] },
        sstp: SstpKind::NotSstp,
        level: SecurityLevel::Local,
    };
}

// RequestOrigin::of_event の腕
EventId::ScriptRaise(_, level) => RequestOrigin {
    sender: SenderName::Areka,
    origin: ScriptOrigin::RAISE.lowered_by(*level),
},
```
- `SenderType` は GET・NOTIFY のどちらでも `internal,raise`（SSP の測りと同じ）。
- 返事のトークの出どころは今の決まり `base_of(id).lowered_by(応答のレベル)` のまま＝`internal,raise` で、レベルは伝言のレベルより上がらない。返事の `OnTranslate` も `for_translated` で同じ札になる（SSP も `internal,raise` で送る）。
- `Sender` は今の決まりのまま `areka`（SSP は `SSP`）。

#### 殻の写し（actor.rs）

- `KanadeMsg::ScriptRaise(raise) => Input::ScriptRaise(raise)`。
- 返事の名札: `EventId::ScriptRaise(..) => crate::schedule::script_raise::SCRIPT_RAISE_ORIGIN`。
- 送出の檻: `EventId::Sstp(name, _) | EventId::Property(name) | EventId::ScriptRaise(name, _) => validate_notify(name, references).is_ok()`。許可表と恒久禁止（`OnTalk`・`OnHour`）は効かせない（作者が 1 回ずつ書くもの＝選択起源と同じ理屈）。

#### 消費者台帳（consumer_ledger.rs）

- `CommandConsumer::ScriptRaise`: 「`\![raise,…]`・`\![notify,…]` の担当（runtime の外の担当で、名前だけで選別する）」。doc comment に ukadoc の URL を裸の行で 2 つ。ukadoc-survey が字面で読むので、ほかの行と同じ `ssp.shillest.net` の形で書く:
  - `ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5braise_2c_30a4_30d9_30f3_30c8_540d_2cr0_2cr1_2cr2..._5d:1`
  - `ukadoc: https://ssp.shillest.net/ukadoc/manual/list_sakura_script.html#_5c_21_5bnotify_2c_30a4_30d9_30f3_30c8_540d_2cr0_2cr1_2cr2..._5d:1`
- 行: `("raise", None, ScriptRaise)`・`("notify", None, ScriptRaise)`。運搬名 `RAISE_TAG_CARRIER`（`\v`）とは字が違うので一意性の檻に掛からない。
- 見本の行: `("raise", None, vec!["OnX", "a"])`・`("notify", None, vec!["OnX"])`。

### 起動の記録

#### 見張り・殻・書き手（talk_record.rs・actor.rs・runtime.rs）

| Field | Detail |
|-------|--------|
| Intent | 初回起動の挨拶が終わった時点（終わり方を問わない）で、起動の記録を 1 回だけ書かせる |
| Requirements | 5.7 |

**Responsibilities & Constraints**
- 書く時点を決めるのは kanade の見張りだけ。殻は指示を実行するだけで、通知（`BootTalkEnded`）の中身を見て書くことはしない。
- kanade は書く中身（key と値・sylphya）を知らない。書き手は `areka-ghost` が据えるクロージャ。
- 書き手が据えられていない起動（記録が在る・試験の既定の設定）では `RecordBoot` を出さない。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
// msg.rs
pub type BootRecordSink = Box<dyn Fn() + Send>;

pub struct KanadeConfig {
    // 既存の欄…（first_boot_epilogue は除く）
    pub boot_record: Option<BootRecordSink>,
}

// schedule/types.rs
pub(crate) enum Action {
    // 既存の変種…
    RecordBoot,
}

// schedule/talk_record.rs
pub(super) fn begin_boot(state: &mut State, talk: Option<(TalkId, String)>, record: bool);
pub(super) fn observe_boot_talk(state: &mut State) -> Vec<Action>;

// actor.rs の execute_batch の腕
Action::RecordBoot => match boot_record {
    Some(record) => record(),
    None => tracing::warn!(target: "kanade", event = "boot_record_no_sink", "…"),
},

// runtime.rs（初回のときだけ）
config.boot_record = Some(Box::new(move || {
    publisher.persist_put(
        PersistScope::Ghost,
        vec![(PersistKey::BootCount, "1".to_string())],
    );
    tracing::info!(target: "ghost-boot", event = "boot_record_written", "…");
}));
```
- Preconditions: `begin_boot` は `to_baseware_version` の 1 か所だけから、起動ごとに 1 回呼ばれる。
- Postconditions: `observe_boot_talk` の返す列は `[]`・`[Notice(BootTalkEnded)]`・`[RecordBoot, Notice(BootTalkEnded)]` のどれか。`RecordBoot` は起動ごとに高々 1 つ。
- Invariants: 終了・切替の相へ入った起動では `RecordBoot` を出さない（見張りを外す今の決まりのまま）。

##### State Management
- 新しい状態は `BootWatch::record`（見張りを立てた時に控えた「書く起動か」）だけ。見張りが外れれば一緒に消える。

**Implementation Notes**
- Integration: `mod.rs` の `actions.extend(talk_record::observe_boot_talk(&mut state))` は戻りの型が `Vec` になってもそのまま通る。`boot.rs` の `to_baseware_version` は挨拶が `Some` なら `StartTalk::new` と同じ形（`epilogue` の欄が無くなる）、`None` なら `BootVersion{talk: None}` だけ。
- Validation: 見張りは運行表の `step` で、殻は `execute_batch` で、書き手は `apply_boot_record_gate` の単体で、全体は通しの試験（2 回起こす）で確かめる。
- Risks: 書き手は kanade の糸で呼ばれる。`persist_put` は待たないので運行を止めない。書き手の中で待つ形（`barrier` など）へ変えると kanade が止まるので、変えるなら Revalidation Triggers に当たる。

## Data Models

### Domain Model

- **ScriptRaise**（値）: 名前・Reference の列・GET/NOTIFY・トークの番号・安全度。受け口が作り、kanade が 1 回だけ読む。
- **EventId::ScriptRaise**（値）: 名前と安全度。送出の檻・札・返事の名札の 3 か所が網羅の `match` で見る。
- 不変条件: 伝言の `talk_id` は kanade が振った番号。`level` は台本の出どころから下げる向きにだけ決まる（`Local` か `External`）。

### Data Contracts & Integration

SHIORI/3.0 の要求（例・台本の出どころが自分の返事のとき）:

```
GET SHIORI/3.0
Charset: UTF-8
Sender: areka
SenderType: internal,raise
SecurityLevel: local
SecurityOrigin: null
Status: talking
ID: OnArekaRaiseProbe
Reference0: a
Reference1: 
Reference2: b,c
```

- `\![notify]` は 1 行目が `NOTIFY SHIORI/3.0` になるだけ。
- 2.x の SHIORI へは今の決まりどおり `SenderType` を書かない。v4 は 3.0 と同じ見出し。

## Error Handling

### Error Strategy

送らないと決めたら、トークを止めずに記録だけ残す。メッセージボックスもダイアログも出さない。SHIORI の失敗はふつうのイベントと同じ道に流す（エラー応答は 204 と同じ・輸送路の失敗は今の決まりでゴーストが降りる）。

### 記録（送らなかった道と送った道）

| 場所 | event | 段 | 条件 | 載せる欄 |
|---|---|---|---|---|
| 受け口 | `script_raise_non_canonical` | warn | 名前が自分宛（`raise`／`notify`）の非正準のキャリア | command |
| 受け口 | `script_raise_empty_event` | warn | イベント名が無い・空・空白だけ | tag（`raise`／`notify`）・tokens・talk_id・sender_type・security_level |
| 受け口 | `script_raise_control_char` | warn | 名前か Reference に CR・LF・NUL | tag・name・reference_count・error（`NotifyArgError`） |
| 受け口 | `script_raise_no_talk` | warn | `begin_talk` の前に着いた | tag・name |
| 受け口 | `script_raise_kanade_gone` | warn | kanade が止まっていて送れない | tag・name |
| kanade | `script_raise_not_steady` | warn | 定常でない・終了の保留・切替の保留 | id・method・reason・phase |
| kanade | `script_raise_replaced` | info | 今のトークが別のトーク | id・method・talk_id・current_talk_id |
| kanade | `script_raise_invalid` | warn | `validate_notify` を破る（受け口を通らない伝言への檻） | id・method・error・reference_count |
| kanade | `script_raise_sent` | debug | 送った | id・method・reference_count・sender_type・security_level・talk_id |
| kanade | `script_raise_empty_reply` | debug | `\![raise]` の返事が 200 で値が空 | — |
| kanade | `boot_record_no_sink` | warn | `RecordBoot` を実行する時に書き手が無い（見張りは書き手が在るときだけ出すので、作りの約束が破れたとき） | — |
| ゴースト（`ghost-boot`） | `boot_record_written` | info | 初回起動の挨拶が終わり、起動の記録を書く頼みを出した | key（`areka.boot.count`）・value |

- 担当外の cue の `debug!` は記録の数に数えない（`\![raise]` でも `\![notify]` でもない）。
- ログの `target` は受け口が既定（module path）、kanade は `"kanade"`（今の流儀）。

## Testing Strategy

### Unit Tests（決定論・兄弟のファイル）

- `script_raise_sink_tests.rs`:
  - `raise` と `notify` を選び、ほかの名前（`get`・`raiseother`・`notifyother`）は送らない。伝言の `method` が GET／NOTIFY。
  - `tokens = ["OnX", "a", "", "b,c"]` が `id = "OnX"`・`references = ["a", "", "b,c"]` になる。`On` で始まらない名前・許可表に無い名前もそのまま送る。
  - 2 つ続けて emit すると伝言が同じ順で並ぶ。
  - `begin_talk` の出どころ: `GHOST`・`HOST_POST`・`MCP_SEND`・`MCP_NOTIFY` は `Local`、`GHOST.lowered_by(External)` と Owned でない SSTP は `External`。伝言の `talk_id` は `begin_talk` の番号。
  - 名前が無い・空・空白だけ、名前と Reference の CR・LF・NUL、`begin_talk` の前、kanade の受け手が落ちている、のどれも伝言なしで `warn!` が 1 件（`log-capture-kit`）。
- `script_raise_tests.rs`（運行表の `step` を駆動）:
  - `Steady{None}` と `Steady{Some(同じ番号)}` で GET を 1 つ返す。`EventId::ScriptRaise` の名前・安全度・Reference が伝言のまま。NOTIFY の伝言は `ShioriCall::Notify`。
  - `Steady{Some(別の番号)}` は行動なしで `script_raise_replaced`（info）。
  - 伝言の後にそのトークの完了（`TalkDone`）が並ぶ順で、伝言は送られる（完了より先に読まれる）。
  - 起動の各相・終了の相・切替の相・`pending_close`・`pending_change` は行動なしで `script_raise_not_steady`（warn）。
  - 名前・Reference が検査を破る伝言は行動なしで `script_raise_invalid`。
  - 名札 `SCRIPT_RAISE_ORIGIN` の返事: 200 で空の値 → 行動なしで今のトークが残る。204 → 行動なし。空でない値で再生中 → 翻訳を経て新しい番号で置き換える。空白だけの値は台本として扱う。
  - 名札がほかの返事（例 `PropertyEvent`・`OnMouseClick`）の 200 で空の値は今の扱いのまま（空の台本で置き換える）＝変えていないことの檻。
  - `External` の伝言への台本の返事で始まるトークの出どころが `External` のまま（応答が `local` でも上がらない）。
- `request_origin_tests.rs`: `EventId::ScriptRaise(_, Local)` の wire が `areka`・`internal,raise`・`local`、`External` なら `external`。`base_of` は `ScriptOrigin::RAISE` を伝言のレベルで下げた値。
- `origin_tests.rs`: `ScriptOrigin::RAISE.sender_type.render() == "internal,raise"`・SSTP でない・`is_external_treated()` は偽。
- 台帳: 本体の合わせの檻（`runtime_sink_of` の網羅）・見本・`check_script_judge_tests.rs` の `\![raise]`／`\![notify]` が黙る試験と、担当の無い命令の試験の差し替え。
- `talk_record_tests.rs`（起動の記録・運行表の `step` を駆動・書き手は数を数えるクロージャ）:
  - 書き手が在る起動で、挨拶が最後まで流れた（`TalkDone`）・台本の返事で置き換えられた（今のトークが別の番号）・利用者の打ち切りで終わった、のどれでも `[RecordBoot, Notice(BootTalkEnded)]` がちょうど 1 回出る。その後の入力では出ない。
  - 起動の根も `OnBoot` も 204（挨拶が無い）・読み直しの起動でも、定常に入った `step` で 1 回出る。`basewareversion` の `Status` の行は無い。
  - 書き手が無い起動（既定の設定）は今と同じ `[Notice(BootTalkEnded)]` だけ。
  - 挨拶の途中で終了・切替の相へ入ったら、どちらも出ない（切替が中止されて定常へ戻っても出ない）。
- `actor_stop_notify_tests.rs`: `execute_batch` に `RecordBoot` を渡すと書き手が 1 回呼ばれ、通知の送出端へは何も流れない。書き手が無ければ `boot_record_no_sink`（warn）を残して残りの指示を続ける。
- `runtime_tests.rs`: `apply_boot_record_gate` は記録が無ければ書き手を据え、呼ぶと Ghost の範囲に `BootCount="1"` が書かれる（`load_scope` で読む）。記録が在れば書き手は `None`。
- 撤去に伴う試験: epilogue の添付・空の台本のトーク・`append_epilogue` を固めた試験は消す。挨拶の列の末尾に `areka.prop.set` の cue を期待していた通しの試験（`emo2_greeting_e2e_test.rs`・`spine_e2e_test_s1_boot_success.rs`）は、その cue を期待の列から除き、記録が書かれたことを置き場で確かめる形に直す。

### Integration Tests（本番の結線・mock の SHIORI）

- `script_raise_e2e_test.rs`（`spine_e2e_test` の `ScriptedShioriBackend`・`RecordingSink` を使う）:
  - 起動の挨拶（`OnBoot` の返事）の台本 `\0A\![raise,OnX,a,,"b,c"]B\e` で、SHIORI に `OnX` の GET が Reference0＝`a`・Reference1＝空・Reference2＝`b,c` で届く（起動の挨拶の中でも送る・引数の逃がし・空の引数）。
  - `OnX` が台本を返すと、その台本が再生される（置き換え）。`OnX` が 204 なら `B` まで再生される。
  - `\![notify,OnY]` で `OnY` が NOTIFY で届き、台本は止まらない。
  - 置き換えた後に古い台本の後ろの `\![raise,OnZ]` が SHIORI へ届かない（`OnX` が台本を返し、`OnX` の後ろに待ちなしで `\![raise,OnZ]` を置く）。
  - 起動の記録の無い一時のゴースト（`spine_e2e_test_s7_second_boot_record_present.rs` と同じ `TempPath` の作り）で、`OnFirstBoot` が `\0A\![raise,OnX]\0B\e` を返し、`OnX` が台本を返して挨拶を置き換える。降ろしてから同じゴーストを起こし直すと、SHIORI に `OnFirstBoot` が届かず `OnBoot` が届く。
  - 同じ作りで、`OnFirstBoot` の長い挨拶の途中に利用者の打ち切り（`KanadeMsg::UserBreak`）を送る。起こし直すと `OnBoot` が届く。

### 確かめ方の注記

- 試験の名前と中の文に spec の名前・要件の番号を書かない（CLAUDE.md の Comments）。
- 実機の確かめ（SSP と並べる走り）は本 spec の受け入れに要らない。SSP の測りは `research.md` 9 節にある。

## Security Considerations

- 外からと扱う台本の `\![raise]` は断らずに送り、`SecurityLevel: external` を付ける。SHIORI が判断する（ukadoc に断る記述が無い）。
- 安全度は下げる向きにだけ動く: 伝言のレベルは台本の出どころから決め、返事のトークは `lowered_by` で決まる。`\![raise]` を通して `local` に戻る道は無い。返ったトークにも `script_restriction.rs` の表がそのまま効く。
- 名前と Reference は受け口と送出の前の 2 か所で CR・LF・NUL を断る（頭書きの行を切らない）。

## 互換の文書（§8 に足す行）

| 項目 | 裁量 |
|---|---|
| `\![raise]` の後ろの台本と、返事の台本へ切り替える時点 | 返事が届くまで後ろを続けて再生し、台本の返事が届いた時点で置き換える。後ろのまだ出ていない文字とまだ着いていない `\![raise]` は流さない。SSP は次の明示の待ち（`\_w`・`\x`）までの残りを一気に流し、その中の `\![raise]` も送ってから切り替える |
| `\![raise]` の返事が 200 で値が空 | 返事なし（204）と同じに扱い、台本を止めない。ふつうのイベントの空の値の扱いは変えない |
| 着いた後・送る前に台本が変わったとき | 別の台本に置き換えられていたら送らずに記録する。台本が終わっていた・打ち切られていた（次の台本が無い）なら送る |
| 起動の挨拶・切り替えと終了の途中・起動の前 | 起動の挨拶の中は送る。切り替え・終了の途中と起動の前は送らずに記録する |
| 外から来たと扱う台本の `\![raise]` | 断らずに送り `SecurityLevel: external` を付ける。返った台本の安全度を上げない。MCP の `sakurascript`・`raise_event` の返事の台本は `local`（SSP と同じ） |
| 空の引数 | 1 つの Reference（空の文字列）として数える（SSP と同じ） |
| `\![notify]` の札 | `SenderType: internal,raise`（SSP と同じ） |
| 初回起動の記録を書く時点（ukadoc は `OnFirstBoot` を「初回起動時」と書くだけで、何をもって初回が済んだとするかに沈黙） | 初回起動の挨拶が終わった時点で書く。最後まで流れた・`\![raise]` の返事などの別の台本に置き換えられた・利用者が打ち切った・挨拶が無い（204）のどれでも書く。挨拶の途中でゴーストを閉じた・切り替えたときは書かず、次の起動も `OnFirstBoot` になる。定義点＝`crates/areka-kanade/src/schedule/talk_record.rs` の `observe_boot_talk`・`crates/areka-ghost/src/runtime.rs` の `apply_boot_record_gate`。SSP では測っていない |

出典 spec の欄は `sakura-raise-directive`、根拠の欄は ukadoc の該当の項と `research.md` 9 節の測り（起動の記録の行は `research.md` 10.6 節の決め）。

## Open Questions / Risks

- 返事の名札で空の返事を受ける腕は、名札の照らし方（`&'static str`）に乗る。名札の仕組みが変われば作り直しになる（Revalidation Triggers に挙げた）。
- 初回起動の挨拶の途中でゴーストを閉じた・切り替えたときは、今と同じく起動の記録を書かない（見張りが外れる）。次の起動も `OnFirstBoot` になる。この扱いは変えずに §8 に残す。閉じた・切り替えた時も書くことにするなら、見張りを外す所（`observe_boot_talk` の終わりの系列・切替の相の腕）で `RecordBoot` を出す 1 か所の変更になる。
- 起動の記録の撤去の一覧は `areka-sakura`・`areka-talk`・`areka-seriko` の試験の共通部品に及ぶ。同じウェーブのほかの spec の持ち場には挙がっていないが、`idle-alloc-churn` が `areka-seriko` を触る場合は `tests/common/mod.rs` の 1 行だけが重なりうる（その spec が先に着地していれば、`StartTalk` の構築の行から `epilogue:` を消すだけ）。

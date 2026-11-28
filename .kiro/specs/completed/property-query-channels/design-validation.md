# 設計の検証: property-query-channels

> 調べた時点: 2026-11-28・本ブランチ（`ec9f70dbd` の design.md）。突き合わせたコードは関数名・型名＋ファイルパスで指す。
> 突き合わせた相手: `mcp-set-property` の design.md（`9cd67cea`）・`roadmap.md` の C29 の行（触るファイルと約束 ⑴〜⑺）。

## Design Review Summary

全体の形（受け口は積むだけ・1 本のスレッドの書きの列・次の台本の写しの前の `settle`・`%property[…]` を既存の `SysVar` に綴りごと載せる・判定は sylphya の `rule_of` だけ）は、今のコードの作りに沿っており、要件 1〜8 の全項に部品が当たっている。コードで確かめた主張（受け口は `sakura-talk-N` のスレッドで呼ばれる・`Dispatcher::on_start` は前のトークを join してから源を呼ぶ・翻訳の前の展開は kanade のスレッドで同期に呼ばれる・`Refusal` を `match` するのは今は sylphya の中だけ・`rule_of` の呼び手は sylphya の中の 6 か所）はどれも正しい。直すべき点は 3 つで、どれも設計の討議で決められる大きさ。

## コードで確かめたこと

| 設計の主張 | 確かめた所 | 結果 |
|---|---|---|
| 受け口はトークごとのスレッドで呼ばれる | `areka_sakura::drive::spawn_talk`（`spawn_actor("sakura-talk-N")` に sinks を move） | 正しい |
| 次の台本の源は前のトークを閉じた後に呼ばれる | `Dispatcher::on_start`（`close_active_if_any` の join → `(self.system_vars)()`）。自然に終わったトークは `on_done` で join しないが、受け口の `emit` は `TalkDone` の送信より前なので、`enqueue` → `Done` → dispatcher → `settle` の順は保たれる | 正しい |
| 翻訳の前の展開は kanade のスレッドで同期 | `areka_kanade::actor_translate::run_translate` の `(seams.expand)(&script)`・`ScriptExpander` の説明「返るまで運行は進まない」 | 正しい（UI スレッドでは呼ばれない） |
| 源の呼び手 | `dispatcher.rs`・`translate_wiring.rs`（`make_script_expander`・`split_source`）・`sylphya_wiring.rs` の 2 つの源・試験の閉包・`crates/areka/src/install/names_tests.rs` の `from_sylphya_provider(..)()` | 設計の「直すファイル」の一覧と一致 |
| `Refusal` の網羅の `match` | main では `crates/areka-sylphya/src/{actor,keytable}.rs` だけ。`mcp-set-property` の設計が本体に `refusal_of` と理由 3 つの文の `match` を足す | 設計の Revalidation Triggers どおり（ただし下の問題 2） |
| `rule_of` の当て方 | `keytable.rs` の `rule_of`（SET 有効群の末尾形 → 形 → 根 → 葉 → 自由な鍵）・`kvs.rs` の読み（`parse_dotted` で先に断る）・`reader.rs` の `lookup`・`actor.rs` の `plan_write` | 設計の説明どおり |
| 止め方（送信端が全部落ちると抜ける） | `GhostRuntime::shutdown` の relay も上流の切断で自然に終わる同じ作り | 今の規約に合う |
| 翻訳の展開の照合 | `areka_sakura::sysvar::expand_system_vars`（照合が崩れれば元の台詞を返し、再生時の展開に任せる） | 再生用の源にも `%property` を入れる設計で抜けは無い |

## Critical Issues

### 🔴 Critical Issue 1: 同じ台本の中の `\![set,property]` → `\![get,property]` が、時の運で古い値も新しい値も返す

- **Concern**: `PropGetCueSink::emit` はトークのスレッドで `resolve_dotted_str` を同期に読む。書きは別の列のスレッドが後から書く。同じ台本で `\![set,property,X,v]` の後に `\![get,property,OnX,X]` を置くと、列がもう書いたかどうかで答えが変わる（`research.md` の「返しうる」）。設計は「要件に無い」として Non-Goals に置いた。
- **Impact**: 記録の無い、再現しない振る舞いになる。ぱすたの `act:set_property` で書いてすぐ読む台本は自然に書かれうる。SSP は再生の中で同期に書くので、後ろの `\![get,property]` は書いた値を返す側に寄る。決定論の試験で固定できない（揺れる試験になるか、試験が無いかのどちらか）。3.3 の「見えないことがある形は許さない」の考えとも食い違う。
- **Suggestion**: 名前の読みと書きを同じ列の FIFO で行うのが本来の形。`\![get,property]` の読みを列に積み、列のスレッドで読んで、今と同じイベント（`OnX`・Reference・`SenderType: property`）を返す。読みの答えはもともとイベントなので再生は止まらない（3.1 を保つ）。イベントを送るスレッドが変わるので、同じトークが出す他のイベントとの順を保てるかを討議で確かめる。代わりの案は「書く前の値を返すことがある」を互換の文書（§8）に書いて受け入れること。ただしその案でも揺れは消えない。
- **Traceability**: 1.3・3.2・3.3・5.4・8.2。
- **Evidence**: design.md「Non-Goals」最後の項・「Boundary Commitments」の Out of Boundary（`PropGetCueSink` に触らない）・research.md 222 行。

### 🔴 Critical Issue 2: `Refusal::Unreadable` を足すと、着地の順によって `doc/ssp-mcp/areka-tools.md` を触らざるをえない

- **Concern**: `mcp-set-property` の設計は、本体の `refusal_of` の答えの文の `match` で `Refusal` の 3 変種を網羅し、その表を `areka-tools.md` の印 `set-property-answers` の表と突き合わせる試験を持つ。本設計は「後に着地する側が腕を足す・答えの文はその spec が決める」としている。けれども `mcp-set-property` が先に着地していたら、後から着地する本 spec が本体の `mcp/set_property.rs` に腕を足すことになり、答えの文を新しく決めると `areka-tools.md` の表も直すことになる。それは 7.4（触らない）と C29 の約束 ⑸（`areka-tools.md` は別々の節だけ）に反する。
- **Impact**: 先に着地した側の試験が、後から着地した側のコンパイルの止まりで赤になる。そのとき誰がどの文を決めるかが決まっていないので、マージの段で詰まる。
- **Suggestion**: 今、決めておく。`Refusal::Unreadable` は `mcp-set-property` の表に既にある「理由が引けない」の行（`NG:this property cannot be written by name`）に写す、と両方の設計に書く（文書の表の行は増えない＝7.4 を守れる）。腕を足すのは後に着地する側、という分け方はそのまま残す。あわせて Open Questions 9（8.1 の MCP の口の試験の置き場）も、着地の順ごとに置き場を 1 つに決めて `mcp-set-property` のセッションと合わせる。
- **Traceability**: 2.9・2.11・7.4・8.1。
- **Evidence**: design.md「Revalidation Triggers」1 項目・「KeyTableJudgement」・Open Questions 5 と 9。`mcp-set-property` の design.md「AnswerMapping」（理由 3 つと理由なしの行）。

### 🔴 Critical Issue 3: 読めるかどうかを `parse_dotted` で先に見るため、括弧の中に `.` がある正典のフルキーが「運行の値」でなく「読めない名前」として断られる

- **Concern**: `parse_dotted` は `input.split('.')` で、括弧の中の `.` でも区切る。`currentghost.sound(要素名).pause` の要素名は、網羅台帳では `\![sound,play,ファイル名]` と同じ働きの行なので、ファイル名（`bgm.wav` など）になる。設計の `rule_of` は 1 段目で `parse_dotted` が `Err` なら `UNREADABLE_ROW` を返すので、`currentghost.sound(bgm.wav).pause` は 2.2 の区分（届け先がまだ無い運行の値）でなく `Unreadable` の区分で断られる。2.10 が例に挙げた名前の、ふつうの綴りが違う区分になる。あわせて、フルキーの形の表（`SET_EFFECTIVE_FULL_KEYS`）の綴り（`????` の 4 語・`char*`・`sound` の族の頭）は ukadoc で引き直していない（設計自身がリスクに挙げている）。
- **Impact**: 2.10 の判定が、正典の名前の中でいちばん使われそうな形で外れる。記録の文も区分も違うので、作者は「名前の綴りが壊れている」と読み違える。`mcp-set-property` も同じ判定を使うので、間違った区分が 2 つの口に出る。
- **Suggestion**: 次のどちらにするかを討議で決める。⒜ 括弧の中の `.` を選択子の一部として読む（`parse_dotted` の区切りを括弧の外だけにする）。読みの道（`\![get,property]`・`%property`）にも同じく効く本来の直し。sylphya の `key.rs` は本 spec がもう触っている sylphya の中にある。⒝ 今の読み方を残すなら、括弧の中に `.` がある名前を `Unreadable` より前に SET 有効群のフルキーの形と照らす当て方にして、区分を 2.2 にそろえる。どちらの案でも、ファイル名の選択子（`currentghost.sound(bgm.wav).pause`）を試験の名前に足す。フルキーの形の表は、タスクの最初の段で ukadoc の `list_propertysystem` の見出しを逐語で引き、それを関門にしてから固める。
- **Traceability**: 2.2・2.10・2.11・8.1。
- **Evidence**: design.md「KeyTableJudgement」の当て方の 1 段目・「SetEffectiveFullKeys」の最後の項（綴りは実装の段で引き直す）・「Open Questions / Risks」のリスク 1。コード: `crates/areka-sylphya/src/key.rs` の `parse_dotted`・`doc/ukadoc-coverage/ledger/property.toml` の `currentghost.sound(要素名)` の行。

## 補足（直さなくても進める点）

- 実際の台本では、`%property[…]` の値が決まるのはほとんど kanade の翻訳の前の展開（`OnTranslate` の取り込み）の時点で、dispatcher の源は照合が崩れたときと翻訳の応答に残った分の受け皿になる。「書いて、次の台本で読み返す」の図は dispatcher の道しか描いていないので、試験（`runtime_property_set_tests.rs`）は翻訳の道を通る形で組むこと。順の保証は `TalkDone` を通した happens-before で成り立っている（上の表）。
- `GhostHandles` に足す `prop_writes` は `ActorHandle` だけにし、`GhostRuntime` が列の送信端を持たないこと（持つと送信端が落ちず、`shutdown` の join が返らない）を設計に 1 行書くとよい。

## Design Strengths

1. **書く口と判定の持ち主が 1 か所**: 受け口は名前の条件分けを持たず、`Kvs::set`・同じ問い手・ゴーストの層・`rule_of` を `mcp-set-property` と共有する。直した判定が MCP にもそのまま効き、2.9 が作りの上で成り立つ。
2. **字句と値の流れを既存の作りに載せた**: `%property[名前]` を既存の `SysVar`／`SystemVar` に綴りごと載せ（案 L1）、`scan` を `lex_spanned` と `substitute_system_vars` が分け合う作りを保つ。`decode.rs`・`compile.rs`・`check_script_judge.rs` の網羅の `match` は変わらない。写しを組む時点で 1 回だけ決め、sakura は I/O を持たない、という今の約束も保たれる（R2）。

## Final Assessment

- **Decision**: **GO**（条件つき: 上の 3 点を設計の討議で決め、design.md へ戻すこと）
- **Rationale**: 全体の作りは既存の境界・スレッドの規約・記録の規約に合い、どの要件にも部品が当たっている。3 点は局所的な決め（列で読む順・答えの文の写し先・括弧の中の `.` の読み方）で、どれも作りの骨格を変えない。ただし決めないままタスクに進むと、揺れる振る舞い・着地の順での詰まり・正典の名前の区分の誤りが残る。
- **Next Steps**: `/kiro-design-discussion property-query-channels` で上の 3 点と Open Questions 1〜9 を決める。問題 2 は `mcp-set-property` のセッションと答えの文の写し先を合わせる。決めを design.md に戻した後に `/kiro-spec-tasks property-query-channels`。

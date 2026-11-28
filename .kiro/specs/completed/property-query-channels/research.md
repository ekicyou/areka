# ギャップ分析: property-query-channels

> 調べた時点: 2026-11-28・本ブランチ（main `b05e652f` ＋ spec の初期化のコミット）。コードは「何の定義か」（関数名・型名＋ファイルパス）で指す。
> ukadoc の検索の窓口（MCP）は 2026-11-28 のこの分析の間も応答しなかった。正典の字面の引用はしていない（網羅台帳 `doc/ukadoc-coverage/ledger/*.toml` の記録だけを使った）。
> 同じウェーブの `mcp-set-property` は、ワークツリー `claude/kiro-start-mcp-set-property-e28c77` に requirements.md と research.md がある（main にはまだコードが無い）。その要件の記述は本分析の比較に使った。

## 1. 分析のまとめ

- **書く道の土台は揃っている**: `\![set,property]` の受け口は `PropGetCueSink`（`crates/areka-ghost/src/prop_get_sink.rs`）の形をそのまま写せる。受け口は UI のスレッドでなく、トークごとのスレッド（`sakura-talk-N`・`areka_sakura::drive::spawn_talk`）の上で呼ばれる。書く口は `Kvs::set(層, 名前, 値)`（`crates/areka-sylphya/src/kvs.rs`）で、`mcp-set-property` も同じ口を使う。
- **読みの道（`%property[…]`）は新しい作りが要る**: 字句（`scan_sysvar`）が `[` で止まることに加え、`%` の値の源（`SystemVarSnapshot`）が「平らな名前の写し」だけで、点つきの名前を引く口が無い。値を台本を組む時点で決めるには、写しの作り方か写しの中身のどちらかを広げる必要がある。ここが本 spec のいちばん大きな設計の分かれ目。
- **鍵の表の今の判定のままだと、要件 2.2（運行の値）はほぼ起きない**: `SET_EFFECTIVE` は末尾形（`mousecursor`・`menu` など）で持たれ、正典のフルキー（`currentghost.mousecursor`）とは一致しない。フルキーは根の行に当たって「書けない正準の語彙」で断られる。`dotted.rs` の TODO が指すのはまさにこの点で、本 spec の「sylphya は直さない」の約束とぶつかる。
- **「控えた」は本番の鍵の表では起きない**: 控えるのはファイルへの書きだけで、ファイルに住む鍵は全部「決まった書き手だけ」で断られる。決定論の試験で 4 つの結果を確かめる（要件 8.1）には、受け口の側に書く口を差し替えられる継ぎ目が要る（sylphya の試験用の表 `SylphyaInit::with_table` は `#[cfg(test)] pub(crate)` で外から使えない）。
- **規模**: M（8〜11 タスク）。リスク: 中（`%property` の値の源の広げ方と、sylphya の TODO の扱いが要件の段の決め）。

## 2. 今あるものの地図

### 2.1 受け口（`\![set,property]`）

| 項目 | 今あるもの | 本 spec に要ること |
|---|---|---|
| 雛形 | `PropGetCueSink`（`prop_get_sink.rs`）: `as_command_carrier()` で名前 `get`・第 1 引数 `property` を選び、担当外は debug、自分宛の壊れ物は warn。`SylphyaReader`・`AskerContext`・送信端だけを持つ（clone できる） | 同じ形で名前 `set`・第 1 引数 `property` を選ぶ受け口を新しいファイルに置く |
| 別物の先例 | `PropSetCueSink`（`prop_sink.rs`）は内部の運搬名 `areka.prop.set` だけを拾い、`SylphyaPublisher::persist_put` へ落とす（起動の記録用）。`\![set,property]` とは名前が違うので衝突しない | 触らない |
| 登録 | `crates/areka-ghost/src/runtime.rs` の `spawn_dispatcher` の直前（`PropSetCueSink`・`PropGetCueSink` を `options.sinks` に push している所）。問い手は `ghost_asker`（MCP の `get_property` と同じ） | 同じ所に 1 行足す |
| 走るスレッド | `Dispatcher::on_start`（`crates/areka-ghost/src/dispatcher.rs`）が受け口をトークごとに `clone_box` し、`spawn_talk` がトークのスレッドへ渡す。`emit` は再生の刻みの中でそのスレッドから呼ばれる | 書く口が返事を待つと、**画面ではなくそのトークの続きの再生**が待つ（要件 3.1） |
| 引数の分け方 | 字句（`scan_tag`）は `"…"` の引用と `""` の逃がしを持つ＝値にカンマを入れたい台本は引用で書ける | 【仮定 C】（余分な引数）は、引用の決まりがあるので残りを連ねる必要は薄い |

### 2.2 書く口の候補 2 つ

| | `SylphyaPublisher::set`（`actor.rs`） | `SylphyaReader::kvs(問い手).set(層, 名前, 値)`（`kvs.rs`） |
|---|---|---|
| 返事 | 無い（投げるだけ） | `WriteOutcome` の 4 つ（書けた・断った・書けなかった・控えた）を返すまで待つ |
| 層 | 無い（ゴーストの層のメモリーに固定・`Effect::SetDottedPerAsker` → `volatile(PersistScope::Ghost, …)`） | 呼ぶ側が選ぶ |
| 判定 | どちらも同じ `rule_of(KEY_TABLE, key).by_name` で断り、どちらも sylphya の側で `warn_refused` の warn を 1 件残す | 同左 |
| 断る理由 | 返らない | 返らない（`WriteOutcome::Refused` は理由を持たない）。理由は公開の `keytable::rule_of(KEY_TABLE, 名前).by_name` を呼べば分かる（sylphya を直さずに引ける） |
| `mcp-set-property` | 使わない（その research に「本 spec が使う口ではない」とある） | 使う（要件 3.1〜3.7。理由は `rule_of` の答えから 3 つに分ける案） |

- ゴーストの層の自由な名前なら、2 つの口は同じ置き場（ゴーストの層のメモリー）に書く。違いは返事と層と結果の区分だけ。
- 要件 2.9（`mcp-set-property` と同じ結果・同じ断る理由）は、`Kvs::set` でないと満たせない。

### 2.3 待ちの長さ（要件 3）

- `Kvs::set` は番人へ送って `rx.recv()`（期限なし）で待つ（`SylphyaReader::ask`）。番人が止まっていれば即座に `Failed(Stopped)` が返る。
- 名前で書ける鍵は今の表ではメモリーに住む自由な鍵だけ（ファイル・速い住み場所の鍵は全部「決まった書き手だけ」で断る）。番人はメモリーの書きにはファイルの書きの列を待たずに答える（`Guardian::write` → `volatile`）。よって今の表では「最大 1 秒の錠の待ち」は名前で書く道から起きない。ただし番人が前の電文（ファイルの書きの 1 回の試み）を処理している間は、その分だけ待つ。
- 待ち方の選択肢と、要件 3.3（次の台本 B が A の書きの後の値を見る）の関係:
  - トークのスレッドの上で待つ → 次の台本の写しは前のトークが終わった後（`close_active_if_any` の join の後）に読むので、番人の列の順で必ず後になる。翻訳の段の展開（kanade のスレッド）も、送った後に読むなら同じ。
  - 別のスレッドへ渡して待たない → 再生は止まらないが、渡した書きが番人へ届く前に B の写しが読まれうる。順を保つには番人への送り自体はトークのスレッドで済ませる（返事だけ別で受ける）形が要る。`Kvs::set` は送りと待ちが 1 つの関数なので、sylphya を直さずにこの形は取れない。

### 2.4 `%property[…]` の読み

| 段 | 今あるもの | 要ること |
|---|---|---|
| 字句 | `scan_sysvar`（`crates/areka-parsers/src/sakura/lexer.rs`）は英数字と `_` だけを名前に取る。`%property[x]` は `SysVar("property")` と本文 `[x]` に分かれる。`scan` を `lex` と `substitute_system_vars`（翻訳の段の展開）が分け合う | `property` の直後の `[` から最初の `]` までを 1 つの差し込みとして読む。閉じが無ければ今のまま |
| 命令 | `decode.rs` が `Token::SysVar` を `Instruction::SystemVar(名前)` にする（`MARKER_COMMAND` だけ別） | 既存の `SystemVar` に名前ごと載せる（例 `property[名前]`）か、新しい命令を足すか。新しい命令なら `compile.rs`・`sysvar.rs`（`expand_system_vars`）・`crates/areka/src/mcp/check_script_judge.rs` の網羅の `match` も直す |
| 値の源 | `SystemVarSnapshot`（`crates/areka-sakura/src/sysvar.rs`・`BTreeMap<String,String>`・`Clone/Debug/Default/PartialEq`）。源 `SystemVarSource = Box<dyn Fn() -> SystemVarSnapshot + Send>`（台本を受け取らない）。本番の源 `from_sylphya_provider`（`sylphya_wiring.rs`）は `talk_snapshot`＝平らな名前の写し | 点つきの名前の値を、台本を組む時点で引けるようにする（下の案 R1〜R3） |
| 組む時点 | 再生: `TalkDriver` が `Start` で `compile(&parse(&script), &self.system_vars)`（トークのスレッド）。翻訳: kanade の `run_translate` が `(seams.expand)(&script)` → `expand_system_vars`（kanade のスレッド・翻訳のときだけ） | 両方で同じ値を出す（要件 4.8） |
| 値の逃がし | `substitute_system_vars` は埋める値の `\` → `\\`、`%` → `\%` にする。再生の `compile` は値を `CueCommand::Text` にする | 【仮定 G】（値をタグとして読み直さない）は今の作りのままで成り立つ |
| 値なし | `resolve_system_var` は写しに無い名前を `PassThrough("%名前")`（綴りのまま）にする | `%property[…]` は空の文字列にする腕が要る（要件 4.3） |
| 読みの関数 | `SylphyaReader::resolve_dotted_str`（層を重ねる・名前は `parse_dotted` で小文字に寄せる・解けない名前は warn して `NotFound`） | `\![get,property]` と同じ関数を使えば要件 4.2 が成り立つ。ただし解けない名前で warn が出る（要件 4.3 は debug） |

### 2.5 受け取り手の表

- `CANONICAL_ROWS`（`crates/areka-runtime/src/consumer_ledger.rs`）に `("get", Some("property"), PropertyRead)` がある。`set` は全部選別子つき（`zorder`・`choicetimeout`・`balloontimeout`・`alignmenttodesktop`…`windowstate`）なので、`("set", Some("property"), …)` は排他の決まりに反しない。
- 担当の種類: 新しい種類（例 `PropertySet`）を足すか、`PropertyWrite`（今は `areka.prop.set` の担当）を使い回すか。新しい種類を足すなら、網羅の `match` が 2 か所ある（`crates/areka/src/runtime_tests/consumer_ledger_agreement_tests.rs` の `runtime_sink_of`・`crates/areka-runtime/src/script_restriction_tests.rs`）。
- 見本の表 `consumer_ledger_test_support.rs` の `samples` に 1 行（`samples_cover_exactly_the_ledger_rows` が組の一致を見る）。
- 「誰も拾わない `\!`」の判定は `strict_judges.rs` が `consumer_of` を引く＝表に足せば要件 6.2 は成り立つ。
- 要件 6.3（本 spec の受け口だけが拾う）: 本体の合意の試験は runtime の 11 の受け口を組んで「届いた受け口」を数える形。`areka_ghost` の受け口（外の担当）は `None` に分けられ、拾うことは別の試験で確かめる形になっている（`PropGetCueSink` の先例どおり `prop_get_sink_tests.rs` 側）。

### 2.6 網羅台帳と互換の文書

| 行 | 今 | 要件 |
|---|---|---|
| `sakura-script.toml` `\![set,property,プロパティ名,値]` | `absent`・owner `property-query-channels`。links に `currentghost.shelllist(…).汎用プロパティ名` への `queries` | 実装済みへ・壊れ方とログを書き直す（7.1） |
| `sakura-script.toml` `%property[プロパティ名]` | `vocabulary-only`・owner `property-query-channels` | 同上 |
| `sakura-script.toml` `\![embed,…]` | owner `property-query-channels` | `sakura-embed-directive` へ（7.2） |
| `shiori.toml` `list_shiori_event:property.get:1`・`property.set:1` | `absent`・owner `property-query-channels` | `property-ipc-transport` へ（7.2） |
| `shiori.toml` `list_plugin_event:property.get/set:1` | owner 空 | 要件に無い（触らないでよいかは討議で確かめる程度） |
| `property.toml` サウンドの 18 行（`duration`〜`meta.*`） | note に「語彙表だけを触る spec: property-query-channels」。この仕事は `areka-P0-sylphya-set-ledger`（完了）が済ませた | **要件に無いずれ**。直すかどうか（下の決め 9） |
| `doc/COMPAT_ARCHITECTURE.md` §8 | 【所有の相互参照】行がある。本 spec の行は無い | 1 行足す（7.3） |

## 3. 要件ごとの穴

| 要件 | 区分 | 中身 |
|---|---|---|
| 1.1・1.4・1.5 | 不足 | 受け口が無い。書く口・層・大小の寄せ（`canonical_for_write` が `parse_dotted` で小文字にする）は sylphya にある |
| 1.3 | 制約 | `parse_dotted` で解けない名前（空の区切り・括弧の不揃いなど）は、書きは綴りのまま自由な鍵として書かれ（`canonical_for_write` の warn）、読みは解けずに `NotFound`。**書けたのに読み返せない**名前が出る |
| 1.6・2.1 | 制約 | 断ったときは sylphya が既に warn を 1 件残す（`warn_refused`）。受け口でも warn を出すと 2 件になる。`mcp-set-property` の要件 3.7 は「重ねて記録しない」 |
| 2.2 | 制約（重い） | 運行の値の判定は末尾形の完全一致。正典のフルキーはこの腕に当たらず、根の行で「書けない正準の語彙」になる。今の表のまま 2.2 を確かめられるのは末尾形の名前（`menu`・`surface.num` など）だけ |
| 2.3 | 制約 | 本番の表では名前で書く道から「控えた」は起きない。試験は差し替えの継ぎ目で確かめる |
| 2.4 | 既存 | `Failed(Stopped)`（番人が止まっている）・`Failed(Volatile)`。ファイルの失敗は今の表では起きない |
| 2.5〜2.7 | 不足 | 引数の検査は受け口の仕事（`PropGetCueSink` の空のイベント名の扱いが手本） |
| 2.9 | 調整 | 結果と理由の区分の写しを `mcp-set-property` と同じにする。共通の関数を置くなら置き場（`areka-ghost` に置けば本体の `crates/areka/src/mcp/` からも呼べる）を向こうと決める |
| 3.1 | 制約 | 待ちはトークのスレッドに乗る（画面は止まらない） |
| 3.3 | 設計 | 2.3 の節のとおり、待つ形なら順は保たれる。待たない形にすると順の保証が要る |
| 4.1・4.5 | 不足 | 字句の拡張 |
| 4.2・4.3 | 不足 | 値の源に点つきの名前の口が無い。値なしを空にする腕が無い |
| 4.6・4.7 | 既存 | 組む時点で決める・値の逃がしは今の作りのまま |
| 4.8 | 不足 | 翻訳の段の展開（`expand_system_vars`）も同じ値の源から引く必要 |
| 5.1〜5.5 | 制約 | `%property` 単独・他の `%`・`set` の他の選別子・`\![get,property]` を壊さない。emo2 と 7 体の検体は本 spec の綴りを使わない（要件の記録） |
| 6 | 不足 | 表に 1 行・見本に 1 行・担当の種類 |
| 7 | 不足 | 台帳 5 行の書き換え・§8 の 1 行 |
| 8 | 不足 | 受け口の試験・字句の試験・書いて読み返す試験（`runtime_layer_root_tests.rs` が本物の sylphya を立てて `kvs` を読む先例） |

## 4. 実装の案

### 4.1 書き（`\![set,property]`）

- **案 W1: トークのスレッドで `Kvs::set` を呼んで待つ**（`PropGetCueSink` の写し）
  - ✅ 小さい。結果 4 つと区分が `mcp-set-property` と同じになる。要件 3.3 の順が自然に保たれる。
  - ❌ 番人の返事の分だけそのトークの再生が待つ（今の表ではメモリーの書きだけ＝ごく短い）。将来ファイルに住む鍵を名前で書けるようにすると、最大 1 秒ほど再生が止まりうる。
- **案 W2: 書く専用のスレッドへ渡して待たない**
  - ✅ 再生は止まらない。
  - ❌ 要件 3.3 の順を保つには、書きが番人へ届いたことを次の台本の写しの前に確かめる仕組み（壁を立てる・送りだけ先に済ませる）が要る。`Kvs::set` は送りと待ちが一体で、sylphya を直さずに「送りだけ先に」はできない。スレッドと終わり方の作りが増える。
- **案 W3: `SylphyaPublisher::set`（投げるだけ）**
  - ✅ 待たない・順は番人の列で保たれる。
  - ❌ 結果が返らない＝要件 2.3・2.4・2.9・8.1 を満たせない。層も選べない。

### 4.2 読み（`%property[…]` の値の源）

- **案 R1: 写しに「点つきの名前を引く関数」を持たせる**（`SystemVarSnapshot` に読みの関数を足し、本番の源がその関数に `resolve_dotted_str` を包んで渡す）
  - ✅ 源の型（`SystemVarSource`）を変えないので、それを使う 21 ファイルに波及しない。再生と翻訳の段の両方が同じ写しを使うので要件 4.8 を 1 か所で満たす。
  - ❌ sakura の「写しを参照するだけ・I/O なし」の約束が、関数の向こうで番人に聞く形に緩む（試験では偽の関数を渡せる）。`PartialEq`・`Debug` の自動の実装が使えなくなるので手で書く。台本を組む間に番人へ名前ごとに問い合わせる。
- **案 R2: 源が台本を受け取り、台本の中の `%property[…]` の名前を先に拾って写しへ入れる**（`SystemVarSource` を `Fn(&str) -> SystemVarSnapshot` にする）
  - ✅ sakura は今のとおり写しを読むだけ（純粋のまま）。台本に出た名前だけを引く。
  - ❌ 源の型を使う 21 ファイル（試験の注入を含む）と翻訳の段の結線（`translate_wiring.rs`・`make_script_expander`）に波及する。字句の規則の写しを源の側に持たないよう、名前を拾う関数を `areka-parsers` に置く必要がある。
- **案 R3: 再生の時点で受け口が展開する**
  - ❌ 要件 4.6（組む時点で決める）と合図の受け口の先読み（`CueSink::preview`）に反する。挙げるだけ。

### 4.3 字句と命令

- **案 L1: 既存の `Token::SysVar`／`Instruction::SystemVar` に `property[名前]` の綴りごと載せる**
  - ✅ 網羅の `match` を増やさない。`substitute_system_vars` と `expand_system_vars` の照合（展開の前後で命令の列が同じか）がそのまま働く。
  - ❌ 名前の文字に意味を持たせる（`property[` で始まる名前を特別に扱う）ので、`resolve_system_var` に腕が要る。
- **案 L2: 新しい字句・命令（例 `PropertyVar(名前)`）を足す**
  - ✅ 型で区別できる。
  - ❌ `decode.rs`・`model.rs`・`compile.rs`・`sysvar.rs`・`check_script_judge.rs` と各試験に波及。`lexer.rs`（470 行）と `decode.rs`（490 行）は行数に余裕がある。

### 4.4 組み合わせの例

- **W1 ＋ R1 ＋ L1**: ファイル数がいちばん少ない。触るのは `lexer.rs`・`sysvar.rs`（`SystemVarSnapshot` と `resolve_system_var`）・`sylphya_wiring.rs`（2 つの源）・新しい受け口のファイル・`lib.rs`・`runtime.rs`・`consumer_ledger.rs` と見本と合意の試験・台帳・§8。
- **W1 ＋ R2 ＋ L1/L2**: sakura の純粋さを保つ代わりに、源の型の変更が広い。

## 5. 規模とリスク

- **規模: M（8〜11 タスク）** — 受け口と登記は先例どおり（S 相当）。`%property` の値の源の広げ方が新しい形で、字句・命令・2 つの源・2 つの段の試験が要る。
- **リスク: 中** — 使う技術は既知。読みの源の広げ方（R1 か R2）と、sylphya の TODO の扱い（直すならウェーブの約束が動く）が決まれば低くなる。ukadoc の字面の引き直しが未了。

## 6. 設計の段へ持ち越す調べもの（Research Needed）

1. **正典の字面**: ukadoc に届かなかった。`\![set,property]` の値なし・`%property[…]` の展開の時点（brief の 2026-08-27 の表は「表示時の置き換え・バルーン表示専用」と書いている）を引き直す。読めない点は SSP の MCP で測る（展開の時点＝同じ台本の前の `\![set,property]` が後ろの `%property[…]` に映るか・値の中のタグを読み直すか・`%property[]`・値なし）。
2. **`%property[…]` がタグの角括弧の中に書かれたとき**（例 `\![get,property,OnX,%property[a]]`）: 今の字句はタグの引数を最初の `]` で閉じるので壊れる。SSP が角括弧の中で展開するか。
3. **読みの関数の記録の水準**: `resolve_dotted_str` は解けない名前で warn を出す。要件 4.3 は debug。今の関数を使うと warn が残る（sylphya は直さない）。
4. **番人の返事の長さ**: 番人がファイルの書きの 1 回の試みを処理している間の待ちの実測（今の表ではメモリーの書きだけ）。
5. **`mcp-set-property` との共通の写し**: 結果 4 つと理由 3 つから記録・答えへ写す関数を共通に置くか、各自に持つか。

## 7. 要件討議へ渡す決めの候補

1. **正典の字面の引き直し**（要件の OPEN QUESTION 1 と同じ）: 引き直してから【仮定】を確かめる。展開の時点（組む時点か表示の時点か）は、brief の古い表と要件 4.6 が食い違っている。
2. **書く口と待ち方**: W1（トークのスレッドで待つ）・W2（別スレッドへ渡す）・W3（投げるだけ）。要件 2.9 と 3.3 を満たすのは W1 が素直。W2 は 3.3 の順の保証と sylphya の口の形がぶつかる。
3. **書く層**（【仮定 A】）: ゴーストの層。`mcp-set-property` の既定もゴースト（その OPEN QUESTION 4）なので、そろえるかを一緒に決める。
4. **sylphya の TODO（`dotted.rs` の `SOUND_PROP_NAMES` の説明文）**: 今の表のままだと、要件 2.2 の「運行の値」の区分は正典のフルキーでは起きず、`currentghost.mousecursor` も `currentghost.sound(要素名).pause` も「書けない正準の語彙」で断られる。直さない（要件 2.2 を末尾形の名前だけで確かめ、互換の文書に記録する）・直す（ウェーブの約束 ⑸ を `mcp-set-property` と調整して改める）・別の spec に起こす、のどれか。
5. **断ったときの記録の重なり**: sylphya が既に warn を 1 件残す。受け口でも warn を出すか（2 件になる）、受け口は区分だけを debug で添えるか。`mcp-set-property` の要件 3.7（重ねない）とそろえるか。
6. **`%property[…]` の値の源**: R1（写しに読みの関数）か R2（源が台本を受け取る）か。R1 は波及が小さく sakura の純粋さが緩む、R2 は純粋さを保ち波及が広い。
7. **字句と命令の形**: L1（既存の `SystemVar` に綴りごと）か L2（新しい命令）か。
8. **書けたのに読み返せない名前**: `parse_dotted` で解けない名前（例 `a..b`）は、書きは綴りのまま通り、読みは `NotFound` になる。書く前に解けない名前を断る（要件 2.5 を広げる）か、今の振る舞いを記録して受け入れるか。
9. **網羅台帳の要件に無いずれ**: `property.toml` のサウンドの 18 行に「語彙表だけを触る spec: property-query-channels」が残る（その仕事は完了済みの `areka-P0-sylphya-set-ledger` が済ませた）。本 spec で直す範囲に入れるか。
10. **【仮定 C】余分な引数**: さくらスクリプトの引数は `"…"` で引用できる（`scan_tag` が `""` の逃がしも持つ）ので、カンマを含む値は引用で書ける。残りを連ねる案は要らないと見てよいか。
11. **決定論の試験の継ぎ目**: 本番の表では「控えた」と「ファイルの失敗」が名前で書く道から起きない。受け口に書く口（`Fn(層, 名前, 値) -> WriteOutcome` に当たるもの）を差し替える継ぎ目を持たせ、4 つの結果を偽の口で確かめる形でよいか。本物の sylphya では「書けた」「断った」「書けなかった（番人が止まっている）」を確かめる。
12. **担当の種類**: 受け取り手の表の担当を新しい種類にするか、`PropertyWrite`（今は `areka.prop.set`）を使い回すか。
13. **他の送り手からの台本**（要件の OPEN QUESTION 10）: 制限の表に property の行は無く、`\![get,property]` も制限していない。そのままでよいか。

## 8. 要件討議での振り分け（2026-11-28）

- **SSP の実測で決まった**: 7 の 1（字面の引き直し・展開の時点＝再生の前にまとめて展開＝要件 4.6 のまま）・7 の 10（余分な引数は捨てる・カンマは引用）。6 の 1・6 の 2 も済み（タグの角括弧の中の `%property[…]` は SSP も展開しない＝要件 4.9）。要件の末尾の「SSP の実測」の表を参照。
- **自明な修正として要件に入れた**: 7 の 5（断ったときの `warn!` は 1 件だけ・sylphya の記録と重ねない＝要件 2.1・2.2）。
- **設計の段で決める**: 7 の 2（書く口と待ち方。要件 2.9 と 3.3 から W1 が素直）・7 の 6（値の源 R1／R2）・7 の 7（字句と命令 L1／L2）・7 の 11（試験の継ぎ目）・7 の 12（担当の種類）・6 の 3（`resolve_dotted_str` の warn と要件 4.3 の debug の食い違い）・6 の 4（番人の返事の長さ）・6 の 5（`mcp-set-property` と共通の写しの置き場）。
- **開発者の確認に回した**: 7 の 3（書く層）・7 の 4（sylphya の TODO）・7 の 8（読み返せない名前）・7 の 9（property.toml のサウンドの 18 行）・7 の 13（他の送り手）と、要件の仮定 D・G。
- **開発者の確認の結果（全部推奨案）**: 書く層＝ゴーストの層。sylphya の TODO＝本 spec で鍵の表の判定を正典のフルキーで突き合わせるよう直す（要件 2.10・ウェーブの約束 ⑸ を本 spec に限って改める）。読み返せない名前＝鍵の表が書く前に断る（要件 2.11）。仮定 D＝保証する。仮定 G＝本文の文字として出す。サウンドの 18 行の注記＝本 spec で直す。外から来た台本＝制限しない。設計の段では、2.10・2.11 の直しを sylphya の判定（`keytable.rs`・`vocab/dotted.rs`・`canonical_for_write` の辺り）のどこに置くかも決める。

## 9. 設計の段の調べと決め（2026-11-28）

> 発見の型: 既存の仕組みの拡張（light）。外の新しい依存は無いので外部の調べはしていない。ukadoc の検索の窓口（MCP）は 2026-11-28 の設計の間も応答しなかった。
> 使った決まり: `kiro-spec-design` の `design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`。開発者の方針（記憶）: あるべき姿で検討しタスクの数を推奨の根拠にしない・1 フレーム遅らせる解を取らない・記録の無い失敗の道を作らない・決定論の試験・コメントの決まり（spec 名や要件の番号をコードに書かない）。

### 9.1 新しく分かったこと

- **3.1 と案 W1 はぶつかる**: 受け口の `emit` は再生の刻みの中でトークのスレッドから呼ばれる。案 W1（トークのスレッドで `Kvs::set` を待つ）は返事の分だけ「台本の続きの再生」を止める。今の表では名前で書ける鍵はメモリーにしか住まないので待ちは短いが、住み場所は鍵の表が決め本 spec は決めない（1.5）。ファイルに住む鍵が名前で書けるようになると最大約 1 秒止まる。→ 書きの列（別スレッド）へ積む形にした。
- **番人の読みはファイルの書きの列を待たない**（`guardian.rs` の冒頭の説明）: 「送るだけ・返事は後で」の口を sylphya に足す案（W5）では、ファイルに住む鍵で 3.3 が崩れる。→ 次の台本の写しを作る前に、書きの列が `Kvs::set` の返事まで済んだことを待ち合わせる（`settle`）形にした。今の表ではメモリーの書きの返事を待つだけ。
- **写しの源は dispatcher のスレッドと kanade のスレッドで呼ばれる**（`Dispatcher::on_start`・`make_script_expander`）。どちらも UI スレッドではない。`StartTalk::script` と展開の台本がその場にあるので、源に台本を渡せる（案 R2）。
- **`rule_of` は読みの道では正準の名前でしか呼ばれない**（`reader.rs` の `lookup`・`KvsDirect::read` は `parse_dotted` で先に断る）。読めない名前の扱いを `rule_of` に置いても読みは変わらない。`mcp-set-property` は断りの理由を `rule_of(KEY_TABLE, 名前).by_name` で引き直す設計（その design.md の `refusal_of`）なので、`rule_of` に置けば MCP の答えも同じ区分になる。
- **正典のフルキーの形**（調査台帳 `property.toml` の「正典 SET有効」の 26 行と `doc/ukadoc-coverage/briefing-property.md`）: `mousecursor` 群は `currentghost.` 直下・基本 3 項は `currentghost.scope(ID).`・`menu` は `currentghost.shelllist` の族の頭 3 本（`current`・`index(ID)`・名前）・`sakura`／`kero`／`char*` の `bind.menu` は `currentghost.` 直下・サウンドの 3 葉は `currentghost.sound` の族の頭 2 本（`index(ID)`・要素名）・`mouse????list` の `????` は `up`・`down`・`hover`・`wheel` の 4 語（正典の書き方そのもの）。先取りの 2 項（`seriko.cursor.name`・`seriko.tooltip.name`）は正典に SET の定めが無い。
- **`crates/areka-placement/src/zorder_property_deferral_tests.rs` の見張り**: `vocab/` の行頭が `pub const ` の識別子を名簿と突き合わせ、全ソースから先送りの名前の語を探す。フルキーの形の表は `keytable.rs` だけが使うので `pub(crate)` にし、その語を書かない。
- **`mcp-set-property` の試験の約束**: 本番の道の「断った」は `surface.num`（運行の命令）と `areka.boot.count`（決まった書き手だけ）を使う（改めの前後どちらでも分かれ方が変わらない名前）。末尾形の当て方を残せばこの約束は保たれる。
- **源の形の変更の及ぶ所**: `SystemVarSource` を使う・注入するファイルは `areka-ghost` の中と本体の `install/names_tests.rs`。kanade は説明文で名前を挙げるだけで型は使わない（`ScriptExpander` は `Fn(&str) -> String` のまま）。
- **`GhostHandles` を全部の欄で分解する試験が 6 か所**ある。列の join ハンドルを足すと追随が要る。

### 9.2 案の比べ

| 論点 | 案 | 採否 | 理由 |
|---|---|---|---|
| 書き込みの待ち方 | W1 トークのスレッドで待つ | 不採用 | 3.1（返事を待つあいだ続きの再生を止めない）に反する。住み場所の偶然に頼る |
| | W4 書きの列＋次の台本の前の待ち合わせ | **採用（仮定）** | 3.1・3.2・3.3 をどの住み場所でも満たす。sylphya の口は変えない。`mcp-set-property` も本体に同じ形の書きの列を持つ |
| | W5 sylphya に送るだけの口 | 不採用 | ファイルに住む鍵で 3.3 が崩れる。sylphya の口の改めは 2.10・2.11 の外 |
| | W3 `SylphyaPublisher::set` | 不採用 | 結果が返らない（2.3・2.4・2.9・8.1） |
| `%property` の値の源 | R1 写しに読みの関数 | 不採用 | sakura の「写しを参照するだけ・I/O なし」が崩れる |
| | R2 源が台本を受け取る | **採用（仮定）** | 写しは凍った値のまま・出た名前だけ引く・再生と翻訳の両方が同じ源の形 |
| 字句と命令 | L1 既存の `SysVar` に `property[名前]` の綴りで載せる | **採用** | `substitute_system_vars` と展開の照合がそのまま働く。綴りの決まりは `property_var_name` の 1 か所 |
| | L2 新しい命令 | 不採用 | 同じ情報を型で分けるだけで、展開の照合と網羅の `match` を全部写し直す |
| 2.11 の置き場 | `rule_of` が表の外の決まった行を返す | **採用** | 名前で書く 3 つの口（`\![set,property]`・MCP・`SylphyaPublisher::set`）と MCP の理由の引き直しが同じ答えになる。`KEY_TABLE` の行は変えない |
| | `plan_write`・`Set` の腕の前で断る | 不採用 | MCP の `refusal_of`（`rule_of` を引く）と区分が食い違う |
| 2.10 の置き場 | `vocab/dotted.rs` にフルキーの形の表・`rule_of` の 1 段目に当て方 | **採用** | 語彙は vocab、当て方は鍵の表（今の分け方）。`SET_EFFECTIVE` の型は変えない（`crates/areka-placement` の試験が `(名前, 意味)` の組で読む） |
| 末尾形と葉の行 | 残す | **採用（仮定）** | 2.10 の「葉の名前だけでなく」・行を変えない決め・兄弟 spec の試験の名前 |
| 担当の種類 | 新しい `PropertySet` | **採用（仮定）** | `PropertyWrite` は `areka.prop.set` の別の受け口の担当 |

### 9.3 まとめの 3 つの見方（design-synthesis）

- **一般化**: `\![set,property]`・MCP の `set_property`・`SylphyaPublisher::set` は「名前で書く」の 3 つの口で、判断は `rule_of` の 1 か所。2.10・2.11 をそこに置けば 3 つの口が同じ答えになる（2.9）。`%property` の再生と翻訳の前の展開は「写しの源」の 1 つの形で両方を賄う（4.8）。
- **作るか借りるか**: 書きの列は `areka-actor` の `spawn_actor`・`reply_channel` の上に組む（今の規約）。外のクレートは足さない。
- **削ったもの**: 新しい命令（L2）・写しに読みの関数（R1）・同じ台本の中の read-your-writes（要件に無い）・`KEY_TABLE` の行の追加。

### 9.4 残した記録

- 同じ台本の中で `\![set,property]` の後に置いた `\![get,property]` は、書きの列がまだ書いていなければ書く前の値を返しうる。要件（1.3・3.3 は「その後に始まる台本」）の外なので手当てしない。SSP の振る舞いは測っていない。
- 調査台帳 `property.toml` の各行の「ログ: … `actor.rs:302-307` …」の行番号は今も既にずれている（本 spec の前から）。本 spec は「書き込み」の文が変わる 4 行だけを直す。

## 10. ukadoc の引き直し（2026-11-28・窓口が戻った後）

- `\![set,property,プロパティ名,値]`・`%property[プロパティ名]` の日本語の原文は、英訳の写しで引いた字面と同じ（値なし・展開の時点は書いていない）。要件は変わらない。
- `currentghost.sound(要素名).サウンドプロパティ名` の要素名は「`\![sound,play,～]` などで指定したファイル名/パス/URLそのもの」。括弧の中に `.` が入るのは正典どおりで、`parse_dotted` が括弧の中の `.` でも切るのは正典に反する（設計の議題 7 の根拠）。
- サウンドの書き込みについての注（`sound.pause.note`）は、SSP では書き込みが非同期で、直後の読みに映らないことがあると書く。本 spec では運行の値は断るので、要件と設計は変わらない。
- フルキーの綴りは design.md の「SetEffectiveFullKeys」の注に、確かめた範囲と残りを書いた。

## 11. フルキーの形の関門（実装の最初のタスク・ukadoc の MCP で逐語で引いた）

引いた先はすべて `https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html`（ukadoc の MCP の `url`。旧来の `https://ssp.shillest.net/ukadoc/manual/list_propertysystem.html` と同じ文書）の見出しのアンカー。

- `#currentghost.scope-ID-.surface.num`: 見出し「currentghost.scope(ID).surface.num」・本文「現在のゴーストのスコープIDのサーフェスID。設定も可能で\s[]タグと同じ挙動になる。」
- `#currentghost.scope-ID-.animation.num`: 見出し「currentghost.scope(ID).animation.num」・本文の設定の段「設定時：指定したアニメーションIDを追加で実行する。」
- `#currentghost.scope-ID-.seriko.defaultsurface`: 見出し「currentghost.scope(ID).seriko.defaultsurface」・本文「現在のゴーストのデフォルトサーフェス。設定も可能。」
- `#currentghost.mousecursor`: 本文「以降currentghost.mousecursor / currentghost.balloon.mousecursor で始まるプロパティに共通：」「[SET有効]」
- `#currentghost.balloon.mousecursor`・`#currentghost.balloon.mousecursor.text`・`#currentghost.balloon.mousecursor.wait`・`#currentghost.balloon.mousecursor.arrow`: 見出しはこの 4 つの綴りそのまま（`currentghost.balloon.` の直下。`scope(ID)` は付かない）。
- `#sakura.bind.menu`・`#kero.bind.menu`・`#char-star-.bind.menu`（汎用プロパティ名の節）: 本文の頭はどれも「（currentghostのみ有効）」。
- `#menu`（同じ節）: 本文の頭は「（currentghost.shelllistのみ有効）」。
- `#currentghost`: 見出し「currentghost.汎用プロパティ名」（汎用プロパティ名は `currentghost.` の直下に付く）。

読み:

- 基本 3 項（`surface.num`・`animation.num`・`seriko.defaultsurface`）はどれも `currentghost.scope(ID).` の下。
- `balloon.mousecursor` の族の 4 つは `currentghost.balloon.` の直下（`scope(ID)` の下ではない）。
- `bind.menu` の 3 つは `currentghost.` の直下に付く。`menu` が「currentghost.shelllistのみ有効」と頭を `shelllist` まで書き分けているのに対し、`bind.menu` は「currentghostのみ有効」なので、`shelllist` の下でも `scope(ID)` の下でもない。
- 以上で design.md の「SetEffectiveFullKeys」の表の綴りはそのまま固まる。表は `crates/areka-sylphya/src/vocab/dotted.rs` の `SET_EFFECTIVE_FULL_KEYS`（`seriko.cursor.path` の 8・`menu` の 3・サウンドの 6 を含め計 36 の形）。

## 申し送り（mcp-set-property）

- 2026-11-28: `mcp-set-property` は main に未着地。MCP の断りの理由の写しに `Refusal::Unreadable` の腕を足して「理由が引けない」の答えに当てることと、本体の `runtime_tests/` に MCP の `set_property` と `\![set,property]` の両方の口を通す試験を足すことは、後に着地する `mcp-set-property` の仕事として同日にそのセッションへ知らせた
- 2026-11-29: `mcp-set-property` が先に main へ着地した（PR#523）。後に着地する本 spec の持ち分として、MCP の断りの理由の写しに `Refusal::Unreadable` の腕（理由が引けない答え）を足し、本体の `runtime_tests/property_set_ports_tests.rs` に両方の口を通す試験を足した

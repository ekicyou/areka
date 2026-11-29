# ギャップ分析: ghost-alias-file

> 2026-11-28・main `b05e652f` の上のワークツリーで測った。行の数と行の番号はこの時点のもの。
> 対象は requirements.md（7 要件）と brief.md の「棚卸㊺の再測定」の節。決めは書かず、案と根拠だけを並べる。

## 分析の要約

- **読みの土台は揃っている**: 字句の段（`shell/lexer.rs` 167 行目の `ends_with(".surface.alias")`）は `sakura.surface.alias`・`char2.surface.alias` も通している。落とすのは意味の段の振り分け（`shell/decode.rs` 141〜148 行目）だけ。シェルを読む所は `load_shell_target_with`（`shell_target.rs` 326 行目）1 か所に集まっていて、起動・シェルの切替・採寸・`offline_dump` が全部ここを通る。`alias.txt` の読みはここに足せば全部の道に届く。
- **足りないのは「誰の面の指定か」を運ぶ口**: 別名の表は 1 つ（`world.rs` の `AliasMap`）で、解く口（`SurfaceResolver::resolve(key)`・`SkinLookup::resolve_surface(key)`・文字の層の閉包 `Fn(&str)`）はどれもキャラクターを受け取らない。再生（`actor.rs` 791 行目）・seriko の文字の行き先（`looper_trigger.rs` 202 行目）・strict と `check_script`（`surface_missing(facts, scope, key)`）は呼ぶ所でスコープを持っているので、口を広げれば届く。**文字の層（emo-text）だけは閉包の型 `SurfaceKeyResolver` が `actor.rs` 204 行目にあり、`balloon-text-visual-tree` の席と重なる**。
- **型の足し方で波及が大きく変わる**: `Shell` に欄を足すと構造体の字面が約 15 ファイル（emo-text の `tests/support/mod.rs`・seriko の `table.rs` を含む）、`Surface` に足すと約 20 ファイルが壊れる。`SurfaceAlias` に欄を足すなら 7 ファイル、`DefRef` に種類を足すなら字面は壊れない。`name,定義名` は `Surface` に欄を足さず、別名の表へ「名前」として載せる形なら同じウェーブの席に触れない。
- **数字の別名を先に引くと emo2 の相方が変わる**: 検体 emo2（`vendors/sample_ghost/emo2.nar`）の `kero.surface.alias` は `0,[2100]`・`10,[2110,2210]` を持ち、面 0・10 は実在する。別名を先に引く決めなら、`\1\s[10]` は今の面 10 から面 2110 に変わる。`\s[10]` を含むテストのファイルが 31 ある（emo2 を本物の解決器で通すものの数は未確認）。
- **SSP で測る検体**: 「別名と番号の順」と「キャラクターごとの表」は、SSP に入っている **emo**（`C:\wintools\ssp\ghost\emo`）で測れる。数字の別名が実在の面と重なり、`通常` が本体と相方で別の面を指す。「`alias.txt` を読む」と「無い面への数字の別名」は **どっとさくら**で測れる。「両方のファイルにあるときの勝ち負け」「`char<N>`」「`name,`」「接頭の無い `surface.alias`」「`alias.txt` の非 ASCII」は、入っているどのシェルにも無い。作った検体が要る。

規模は **M**、危うさは **Medium**（下の「規模と危うさ」）。

---

## 1. 今の状態

### 1.1 読み（areka-parsers）

| 所 | 今 | 本 spec との関係 |
|---|---|---|
| `shell/lexer.rs` 163〜170 行目 `is_brace_name` | `*.surface.alias` を全部ブレスの名として通す | 触らない（brief どおり） |
| `shell/decode.rs` 126〜173 行目 `dispatch_block` | `kero.surface.alias` だけを `decode_alias_block` へ渡す。`surface.alias`（145 行目）は捨てる。`sakura.surface.alias`・`char2.surface.alias` は `strip_prefix("surface")` に当たらず、未知のブレスとして何も積まない（記録も無い） | 振り分けを足す所 |
| `shell/decode.rs` 659〜700 行目 `decode_alias_block`・`parse_alias_ids` | 鍵は不透明な文字列、値は順序つきの `Vec<u32>`、同じ鍵は潰さず全部積む | そのまま使える |
| `shell/decode.rs` 180〜207 行目 `decode_elements` ほか | surface ブレスの本体から読むのは element・collision・animation だけ。`name` の行はどこにも拾われない | `name` を拾う所 |
| `shell/model.rs` 19〜32 行目 `Shell` | `aliases: Vec<SurfaceAlias>` 1 つ。`#[non_exhaustive]` が無く、欄は全部 `pub` | 欄を足すと字面が全部壊れる |
| `shell/model.rs` 48〜56 行目 `DefRef` | `Surface`・`Append`・`Alias` の 3 種。`#[non_exhaustive]` | 種類を足しても字面は壊れない |
| `shell/model.rs` 316〜339 行目 `SurfaceAlias`・`AliasKey` | `key`・`ids` の 2 欄。キャラクターの欄は無い | 欄を足すと 7 ファイルの字面が壊れる |
| `shell/parse.rs` 39 行目 `parse_all` | 1 つの文字列から `ShellText` を作る。崩れ（`issues`）は返すだけで記録は読む側 | `alias.txt` にも使える |
| `charset/decode.rs` 25 行目 `decode` | ファイル中の `charset,<名前>` に従い、無ければ呼び手の既定（シェルは Ansi＝Shift_JIS）。BOM は encoding_rs が吸う。失敗しない | `alias.txt` にも同じ決まりで使える |

キャラクターの接頭（`sakura`→0・`kero`→1・`char<N>`→N）を見分ける関数は、`crates/areka-runtime/src/shell_cursor_table.rs` 189 行目の `heading_scope`（cursorブレス用）と、`crates/areka-parsers/src/package/resolve_bind.rs` の定数（bindgroup 用）にある。読み手の層（parsers）で使える共通の関数は無い。

### 1.2 シェルを読む所（areka-emo-present）

- `shell_target.rs`（941 行・上限の 1,000 行に近い）の `load_shell_target_with`（326 行目）が唯一の入口。`list_file_names` でフォルダの一覧を取り（332 行目）、`surfaces.txt` を `decode(&bytes, DefaultEncoding::Ansi)` で読み（353〜368 行目）、`parse_all` に渡す（376 行目）。無いときは空として続け（`NotFound`）、在るのに読めないときは error! と `ShellLoadError::Read` で失敗にする。
- 呼ぶ所: 起動（`crates/areka-runtime/src/assets.rs` 366 行目 `load_shell_target_with_limits`）・シェルの切替（`switch_assets.rs` → `build_shell_assets`）・`offline_dump/mod.rs` 191 行目・examples・テストの支え。`alias.txt` の読みをこの関数から呼べば、Requirement 1.8（シェルの切替）まで一度に届く。
- `alias.txt` を開く所は `crates/` のどこにも無い（`alias.txt`・`ALIAS_TXT` の grep が 0 件）。

### 1.3 別名の表（areka-emo-compose）

- `world.rs` 38〜44 行目 `AliasMap(pub BTreeMap<String, Vec<u32>>)`。注記は「`kero.surface.alias` の alias キー → 順序付き id リスト」。
- `fold.rs` 70 行目で `DefRef::Alias` を `fold_alias`（415 行目）へ渡し、`insert` で後勝ち（Requirement 2.7 の今の決め）。
- 公開の口は `alias_snapshot()`（326 行目・所有の写し）と `resolve_alias(key)`（331 行目・未解決は warn!）。`alias_snapshot()` の呼び手は emo-present の `presenter/snapshot.rs` 100 行目（target ごとの写し）・runtime の `assets.rs` 376 行目・`skin_facts_copy.rs` 27・42 行目と、テスト多数。

### 1.4 解く口（areka-seriko）

- `resolve.rs` 40〜86 行目 `SurfaceResolver { aliases }`。`resolve(key)` は先に `i64` として読み、数字なら別名を見ずに返す（`-1` は `Hide`）。数字でないときだけ表を引き、複数なら先頭（Requirement 5.2 の今の決め）。
- `skin_facts.rs` 14〜21 行目 `SkinLookup::resolve_surface(&self, key)` はスコープを取らない。`SkinFacts` は「scope 0 のシェルの別名の表」から解決器を 1 つ作る（26 行目の注記）。`surface_missing(facts, scope, key)`（84 行目）はスコープを持つのに解決にはそれを渡していない。

### 1.5 面の指定を解く道（Requirement 5.1 の 3 つ）

| 道 | 呼ぶ所 | 呼ぶ所でキャラクターが分かるか |
|---|---|---|
| 再生 | `crates/areka-seriko/src/actor.rs` 791 行目 `resolver.resolve(key)` | 分かる（`cue.actor`＝`ActorKey("0")` など） |
| seriko の文字の行き先 | `crates/areka-seriko/src/looper_trigger.rs` 202 行目 `observe_talk_cue` | 分かる（`cue.actor`） |
| 文字の層（emo-text）の `\s` の判定 | `crates/areka-runtime/src/shell_box_assets.rs` 65 行目の閉包 `move \|key\| resolve_for_text(...)` → emo-text の `lookahead.rs` 35 行目 `resolve(key)` | **emo-text は `cue.actor` を持つが、閉包の型 `SurfaceKeyResolver = Box<dyn Fn(&str) -> SurfaceKeyOutcome>`（emo-text `actor.rs` 204 行目）が渡さない** |
| strict の記録 | `actor.rs` 295 行目 `surface_missing(facts, scope, key)` | 分かる |
| MCP の `check_script` | `crates/areka/src/mcp/check_script_judge.rs` 72 行目 `surface_missing(f, scope, …)`（`\0`・`\1`・`\p[n]` でスコープを追う） | 分かる |

`SurfaceResolver` の作り方は本番で 2 か所（`assets.rs` 413 行目・`shell_box_assets.rs` 57 行目）と `SkinFacts::new`（`skin_facts.rs` 42 行目）。どれも同じ `alias_snapshot()` を材料にしている（再生・文字の層・検査が同じ答えになる今の仕組み）。

### 1.6 `SurfaceResolver::new` を呼ぶテストの支え（同じウェーブの約束）

brief の 6 か所（`areka-runtime` の `frame_test_support.rs` 84・`same_script_test_support.rs` 397・`session_hooks_test_support.rs` 32・`lib.rs` 559、`areka-input` の `balloon_test_support.rs` 108、seriko の `actor_test_support.rs` 46・88）は、`tiny_resolver`（`"通常"→2100` の 1 件）を除いて全部空の表。空の表と名前だけの表なら、数字の別名の順を変えても答えは変わらない。`new(aliases)` の形を保てば約束は守れる。

ほかに `SurfaceResolver::new` に数字の鍵の表を渡すテストは `resolve.rs` 238〜257 行目（emo2 の写しで `resolve("0") == Show(0)` を確かめる）だけ。別名を先に引く決めでは、この 1 行は期待が変わる（emo2 の相方の `0,[2100]`）。

### 1.7 網羅台帳と §8

- `doc/ukadoc-coverage/ledger/assets.toml` 6002 行目 `entry."ukadoc:descript_shell_surfaces:_2a_2c_5b_2a_5d:1"`（`*,[*]`・status absent・owner 空）。6011 行目の注記に ⑴ 先頭固定 ⑵ 本体側の綴りが無い ⑶ `alias.txt` を読む道が無い。
- 同 7301 行目 `entry."ukadoc:descript_shell_surfaces:name_2c_5b9a_7fa9_540d:1"`（`name,定義名`・2.8.24・absent・owner 空）。
- 同 8257〜8260 行目（シェルのページ全体の行）にも「`alias.txt` を読む経路が無い」の文がある。Requirement 6 の対象（別名の行・`name` の行）には入っていないが、本 spec の着地で事実が変わる。
- `doc/COMPAT_ARCHITECTURE.md` §8（124 行目〜）に別名の行は無い。新しい節を足すことになる。

---

## 2. 検体の調べ（読むだけ・SSP の MCP は使っていない）

### 2.1 SSP に入っているシェル（`C:\wintools\ssp\ghost\*\shell\*`）

| ゴースト／シェル | 置き場 | 綴り | 中身 | 数字の別名の鍵が実在の面と重なるか | 文字コード |
|---|---|---|---|---|---|
| dot_sakura／master・sakura100・sakura50 | `alias.txt` だけ（`surfaces.txt` に別名のブレスは無い） | `sakura.`・`kero.` | 本体 `9→7`・`21→6`・`23→6`・`26→20`・`44→0`、相方 `13→11`・`110→10`・`111→11`・`112→12`。3 つのシェルの `alias.txt` は同じバイト列（135 バイト） | **重ならない**（3 つのシェルとも 9・21・23・26・44・13・110〜112 の面は定義も画像も無い） | ASCII だけ・CRLF・`charset` 行なし・BOM なし |
| 2024_12_iyago／master | `alias.txt` だけ（`surfaces.txt` に別名のブレスは無い） | `sakura.` | `510,[500,501,502,503,504]`（番号が 5 つ） | 重ならない（510 は無い。500〜504 は在る） | ASCII だけ・CRLF・`charset` 行なし。`surfaces.txt` のほかに `surfaces2.txt`・`surfaces3.txt`（`surface.append` を持つ）がある＝範囲の外の `surfaces**.txt` の検体 |
| emo／master | `surfaces.txt`（UTF-8・7426 行目と 8614 行目） | `sakura.`・`kero.` | 本体 約 1,000 行（数字の鍵 0〜9・20・21 と日本語の名前。`0,[152]`・`1,[367]`・`2,[482,322]` …・`通常,[152]`）。相方 50 行（数字の鍵 0〜10・100〜109・200〜210。`0,[2100]`・`10,[2110,2210]`・`通常,[2100]`。`100,[2100]` が 2 度ある） | **重なる**（面 0〜300 が全部定義されている。本体の面 0 は別名 0 の先 152 と違う面） | `charset,UTF-8` |
| emily4／master | `surfaces.txt` | `sakura.`・`kero.` | 本体 `35,[55]`、相方 `300,[600]`・`400,[600]` | 重ならない（35・300・400 は無い） | `charset,Shift_JIS` |
| Karen／master | `surfaces.txt` | `sakura.` | `99,[0,6]`（番号が 2 つ） | 重ならない（99 は無い） | `charset` 行なし（Shift_JIS） |
| ponyaduma／master | `surfaces.txt` | `sakura.` | 空のブレス | − | `charset,UTF-8` |

- **両方のファイルを持つシェル**: 無い（`alias.txt` を持つのは dot_sakura と iyago で、どちらも `surfaces.txt` に別名のブレスが無い）。
- **`char<N>.surface.alias`・接頭の無い `surface.alias`**: どのシェルにも無い。
- **surface ブレスの `name,`**: どのシェルの `surfaces*.txt` にも無い（emo の `name,` は descript.txt の名前の行で、別物）。
- **番号を複数書いた別名**: iyago（`510`→5 つ）・Karen（`99`→2 つ）・emo（多数）。範囲の外（先頭固定のまま）だが、SSP で測る台本はこれらの鍵を避ける（SSP は毎回どれかを選ぶので答えが揺れる）。

### 2.2 リポジトリの検体（`vendors/sample_ghost/*.nar`）

| 検体 | 別名 | 本 spec の変更で起きること |
|---|---|---|
| dot_sakura.nar | `alias.txt` だけ（上と同じ） | 本体 `\s[9]` が面 7 になる（今は無い面 9） |
| emily4.nar | `surfaces.txt` に `sakura.`（`35,[55]`）・`kero.`（`300,400→600`） | 本体の別名 `35→55` が新たに効く（数字の別名を先に引く決めのとき。面 35 は無いので順の決めに依らず 55 になるのは「番号の面が無いときだけ別名」の決めでも同じ）。相方の `300`・`400` は今は数字として先に読まれ、別名の 600 にならない |
| **emo2.nar** | `surfaces.txt` に `kero.surface.alias` だけ（数字の鍵 0〜10・100〜109・200〜210 と日本語の名前） | ⑴ 今は相方の表を本体も引くが、キャラごとの表では本体の名前の指定は解けなくなる。emo2 の本体（むらさき）は `\s[1000]`＋着せ替えで面を出し（`ghost/master/scripts/murasaki1000.lua`）、名前を使わないので台本の上は変わらない見込み。相方（エモ）は `\s[通常]` などの名前を使う（`dic/actors.pasta` 45〜57 行目）。⑵ **別名を先に引く決めなら、相方の `\1\s[0]` は面 2100、`\1\s[10]` は面 2110 に変わる**（面 0・10・2100・2110 はどれも定義がある）。`\s[10]` を含むテストのファイルは 31（例: `crates/areka/src/runtime_tests/spine_conformance_script.rs` 381 行目 `STROKE_KERO_TALK`・`crates/areka-session/src/shell_balloon_switch_session_lap_tests.rs` 358 行目・`crates/areka/tests/stay_on_top_real_run.rs` 542 行目）。emo2 を本物の解決器に通して相方の面 10 を確かめるものがどれだけあるかは未確認（Research Needed） |
| claudia・konnoyayame・R_POST_and_KOMAINU | 別名なし | 変わらない |

emo2 の作者の注記（`dic/actors.pasta` 43 行目「alias解決により SSP がランダム選択」）と、実在の面 0・10 に数字の別名を重ねている形は、作者が SSP で別名が先に効くと見込んでいることを示唆する（裏付けではない。SSP の測りで確かめる）。

### 2.3 SSP の測りに向く検体（開いた問いごと）

| 問い（議題） | 向く検体 | 台本の例（測る値） |
|---|---|---|
| 数字の別名と番号の順（議題 1） | **emo**（数字の鍵が実在の面と重なる唯一の検体） | 本体 `\0\s[0]`（別名が先なら 152、番号が先なら 0）・`\0\s[1]`（367 か 1）・相方 `\1\s[0]`（2100 か 0）。番号を複数書いた鍵（`2`・`6`・`10` など）は避ける |
| 「番号の面が無いときだけ別名」という第 3 の規則との見分け | emo（上）と dot_sakura の組（dot_sakura だけでは見分けられない。数字の鍵がどれも無い面だから） | dot_sakura 本体 `\0\s[9]`（7） |
| `alias.txt` を読むか（Requirement 1.1） | **dot_sakura**（master） | `\0\s[9]`→7・`\1\s[13]`→11 |
| キャラクターごとの表（Requirement 2.2〜2.4） | **emo**（`通常` が本体 152・相方 2100）と dot_sakura（`9` は本体だけ・`13` は相方だけ） | emo `\0\s[通常]`・`\1\s[通常]`、dot_sakura `\1\s[9]`（相方は 9 の別名を持たない＝本体の 9→7 を借りるか）・`\0\s[13]` |
| 同じブレスの中の同じ鍵（Requirement 2.7） | emo の相方 `100,[2100]` が 2 度（値が同じなので勝ち負けは見えない）。見える検体は無い | − |
| `alias.txt` と `surfaces.txt` の両方（議題 2） | **無い**。dot_sakura のシェルを写して `surfaces.txt` に `sakura.surface.alias{9,[8]}` などを足した検体が要る | − |
| `char<N>.surface.alias`（議題 3） | **無い**。3 人目を持つゴーストを作る必要がある | − |
| `name,定義名`（議題 6） | **無い**。作った検体が要る | − |
| 接頭の無い `surface.alias`（議題 8） | **無い** | − |
| `alias.txt` の文字コード（議題 7） | 無い（4 つとも ASCII だけ）。日本語の鍵を Shift_JIS／UTF-8／BOM つきで書いた `alias.txt` を作る必要がある | − |
| 鍵が `-1` の別名（Requirement 3.3） | 無い | − |

作った検体で SSP を測るには、SSP のゴーストのフォルダへ置く（SSP に読ませる）ことになる。memory の規則「実機の根・検体・一時フォルダはワークツリーの `target\` の下だけ」は areka の実機の確かめの規則で、SSP の側へ置く検体の扱いは決まっていない（議題 11）。

---

## 3. 要件と資産の対応

| 要件 | 使える資産 | 足りないもの | 種別 |
|---|---|---|---|
| 1.1 `alias.txt` を読む | `load_shell_target_with` の入口・`charset::decode`・`parse_all`／`decode_alias_block` | `alias.txt` を開く所（`shell_target.rs` の兄弟の新しいファイル）と、別名だけを `Shell` へ混ぜる所 | Missing |
| 1.2 無いときは記録しない | `std::fs::read` の `NotFound` の扱い（`surfaces.txt` と同じ形） | − | − |
| 1.3 文字コード | `decode(&bytes, DefaultEncoding::Ansi)` | − | Unknown（SSP の決まり・議題 7） |
| 1.4 別名のブレスでない記述を使わない | `parse_all` の結果から `aliases` だけを取れば足りる | 取り分ける所 | Missing |
| 1.5 読めないときは warn! で続ける | `surfaces.txt` は読めないと **失敗**（error!）にしている＝同じ形は使えない | warn! で続ける分かれ | Missing・Constraint（`surfaces.txt` の扱いと違う） |
| 1.6 両方にあるときの勝ち負け | `fold_alias` の後勝ち（`alias.txt` の別名を先に畳めば `surfaces.txt` が勝ち、名前ごとに混ざる＝仮定どおり） | 畳む順の決め | Unknown（SSP・議題 2） |
| 1.7 `ghost/master/alias.txt` を開かない | シェルのフォルダだけを見る入口 | − | − |
| 1.8 シェルの切替 | 切替も `load_shell_target_with` を通る | − | − |
| 2.1 本体・相方の綴り | `decode_alias_block` | `dispatch_block` の振り分けと、別名に持ち主（キャラクター）を付ける欄 | Missing |
| 2.2〜2.4・2.6 キャラクターごとに引く | − | キャラクターごとの表（emo-compose）と、キャラクターを受け取る解く口（seriko）・呼ぶ所の配線（再生・seriko の文字・文字の層・strict・`check_script`） | Missing |
| 2.5 `char<N>` | `heading_scope` の形（runtime）を写せる | parsers の層の接頭の見分け | Unknown（SSP・議題 3） |
| 2.7 同じ名前は後勝ち | `fold_alias` の `insert` | − | − |
| 2.8 接頭の無い `surface.alias` を読まない | `dispatch_block` 145 行目 | − | Unknown（議題 8） |
| 3.1・3.2 数字の別名の順 | `SurfaceResolver::resolve` の数字の枝 | 表を先に引く分かれ（決め次第） | Unknown（SSP・議題 1）・Constraint（emo2 の相方の振る舞いが変わる） |
| 3.3 `-1` | `resolve` の先頭の判定 | − | Unknown（鍵が `-1` の別名を SSP がどう扱うか） |
| 3.4〜3.6 どっとさくら | 1・2・3 が揃えば満たす | − | − |
| 4.1〜4.6 `name,定義名` | `decode_elements` などと同じ本体の走査・`AppendTarget` の先頭 | `name` 行の読み、表への載せ方（`Surface` に欄を足さない形） | Missing・Unknown（議題 6） |
| 5.1 3 つの道でそろえる | 本番の解決器は全部 `alias_snapshot()` から作る（同じ材料） | 文字の層の閉包にキャラクターを渡す口（emo-text） | Missing・Constraint（`balloon-text-visual-tree` の席） |
| 5.2〜5.4 今の扱いを保つ | `resolve` の先頭固定・`for_text`・`surface_missing` | − | − |
| 5.5 決定論 | `BTreeMap`・登場順の `definitions` | `alias.txt` と `surfaces.txt` の畳む順を固定すること | − |
| 6.1〜6.4 台帳と §8 | 台帳の 2 行の位置（6002・7301 行目） | 書き換え（8257 行目の文も事実が変わる） | Missing |
| 7.1・7.2 決定論のテスト | `decode_tests_alias_tests.rs`・`fold_tests.rs`・`resolve.rs` の tests・`shell_target_load_tests.rs`・`skin_facts_tests.rs` | 新しいテスト | Missing |
| 7.3・7.4 実機 | areka の MCP `dump_surface`・`get_log`、検体の窓口 `sample-ghost-kit`（`target\` の下へ写す） | どっとさくらを起こす実機のテスト（既存の dot_sakura の実機の道の有無は未確認） | Research Needed |

---

## 4. 実装の案

### 4.1 型をどこへ足すか（全部の案に共通の下ごしらえ）

| 足す所 | 壊れる字面 | 同じウェーブの席との重なり |
|---|---|---|
| `Shell` に欄 | 約 15 ファイル（emo-compose の `plan_test_support.rs`・`hit_mask_tests.rs`・`world.rs`、emo-present の `presenter_test_support.rs`・`snapshot_tests.rs`、**emo-text の `tests/support/mod.rs`**、seriko の **`table.rs`**・`looper_tests.rs`・`tests/loop_integration.rs`、parsers のテスト多数） | `balloon-text-visual-tree`（emo-text の `tests/support/mod.rs`）・`draw-methods-blend`（seriko の `table.rs` 969 行） |
| `Surface` に欄（`name` 用） | 約 20 ファイル（上に加え emo-atlas・placement・runtime の `balloon_background_tests.rs` など） | 同上 |
| `SurfaceAlias` に欄（持ち主） | 7 ファイル（parsers の `decode.rs`・`decode_charset_tests.rs`・`decode_tests_alias_tests.rs`・`parse_tests.rs`・`validation_tests.rs`、emo-compose の `fold_tests.rs`、emo-present の `presenter/snapshot_tests.rs`） | 無し |
| `DefRef` に種類（例: 持ち主つきの別名） | 0（`#[non_exhaustive]`・`fold.rs` は未知の種類の腕を持つ） | 無し。ただし今の `DefRef::Alias` が「相方の別名」の意味に縮む |

`Shell` と `Surface` には足さない形が、同じウェーブの約束（emo-text・seriko の `table.rs` に触らない）と両立する。

### 案 A: 今の部品を広げる

- **読み**: `dispatch_block` に `sakura.surface.alias`（と、決め次第 `char<N>.surface.alias`）を足し、`decode_alias_block` に持ち主を渡す。`SurfaceAlias` に持ち主の欄（キャラクターの番号か「名前」）を足す。surface ブレスの `name,定義名` は `SurfaceAlias`（持ち主＝名前・値＝見出しの先頭の番号）として `aliases` と `definitions` に積む。
- **`alias.txt`**: `shell_target.rs` の兄弟の新しいファイル（例: `shell_target_alias_file.rs`）に「開く・`decode`・`parse_all`・別名だけ取り出す・崩れと読めない理由を warn!」を置き、`load_shell_target_with` からは呼び出し 1 行と `mod` 宣言だけを足す。取り出した別名を `surfaces.txt` の `definitions` の**前**へ差し込めば、`fold_alias` の後勝ちで「`surfaces.txt` が勝ち、名前ごとに混ざる」になる（`Shell` の index を付け直す処理が要る）。
- **表**: `world.rs` に持ち主ごとの表の資源を足す（`AliasMap` は残すか、相方の表の写しとして意味を保つ）。`alias_snapshot()` の意味は議題 9。
- **解く口**: `SurfaceResolver` の非公開の欄にキャラクターごとの表と名前の表を足し、`new(aliases)` は「全部のキャラクターで同じ表」として残す。キャラクターごとの作り方（例: `SurfaceResolver::per_character(…)`）と `resolve_in(scope, key)` を足す。再生（`actor.rs` 791 行目）と seriko の文字（`looper_trigger.rs` 202 行目）を `cue.actor` で呼ぶ。`SkinLookup` に既定の実装つきのメソッド（例: `resolve_surface_in(scope, key)` の既定＝`resolve_surface(key)`）を足せば、`check_script_judge_tests.rs` と `skin_facts_copy_tests.rs` の `impl` を直さずに済む。
- **文字の層**: emo-text の `SurfaceKeyResolver` を `Fn(&ActorKey, &str)` にし、`lookahead.rs` 35 行目で `cue.actor` を渡す。emo-text の `actor.rs`（型の 1 行）・`lookahead.rs`（4 つの関数の型）・`actor_box.rs`・テストの支え 3 つ（`actor_test_support.rs`・`tests/box_attach_test.rs`・`tests/shell_balloon_fixture_test.rs`）に触る。

利点: 新しいファイルは `alias.txt` の読み手だけ。今の「同じ材料から 3 つの道の解決器を作る」形をそのまま保つ。
欠点: emo-text の `actor.rs` が `balloon-text-visual-tree` の席と重なる。`SurfaceResolver` に「共通の表」と「キャラクターごとの表」の 2 つの作り方が並ぶ。

### 案 B: 別名の表を新しい型にする

- emo-compose（か seriko）に「持ち主ごとの別名・名前・引く順」を持つ新しい型（例: `SurfaceNames`）を作り、fold がそれを組み、`EmoWorld` から所有の写しを出す。`SurfaceResolver` はその型を包む作り方を足す（`new(aliases)` は今のまま）。
- `alias.txt` は parsers に「別名のブレスだけを読む入口」（例: `shell::parse_alias_file`）を足し、emo-present の兄弟のファイルから呼ぶ。`parse_all` の結果から取り分ける案 A より、`alias.txt` の surface ブレスを最初から読まないことが型で分かる（Requirement 1.4）。
- 呼ぶ所の配線は案 A と同じ（文字の層の閉包の型の変更も同じく要る）。

利点: 数字と別名の引く順・名前の優先（議題 1・6）を 1 つの型に閉じ込められ、決定論のテストがその型だけで書ける。`ShellBoxAssets`・`SkinFacts` に渡す材料も 1 つの型になる。
欠点: 新しい型の分だけ口が増える。`ShellBoxAssets` の欄の型を替えると、全部の欄を書いた字面（`crates/areka/src/runtime_tests/spine_text_scale_tests.rs` 221 行目など 4 つ）が壊れる（`..Default::default()` を使う `receivers_follow_place_tests.rs` は壊れない）。

### 案 C: 組み合わせ（段に分ける）

- 1 段目: 読み（本体の綴り・`alias.txt`・`name`）とキャラクターごとの表、seriko の 2 つの道（再生・seriko の文字）・strict・`check_script` をキャラクターごとにする。文字の層は「本体の表」か「全部の表を混ぜた写し」で今の口のまま渡す。
- 2 段目: `balloon-text-visual-tree` の着地の後に emo-text の閉包の型を広げ、Requirement 5.1 を満たす。

利点: 同じウェーブの席に触れない。
欠点: 1 段目の間は文字の層と再生で答えが食い違いうる（Requirement 5.1 を本 spec の中で満たせない）。2 段目の持ち主（本 spec の中の後のタスクか、別の spec か）を決める必要がある。memory の「正典機能の先送りは追跡 spec＋roadmap 明記」に当たる。

### 4.2 `alias.txt` を混ぜる方法（案に共通の小さな選び）

| 方法 | 内容 | 注意 |
|---|---|---|
| ⑴ 文字列をつなぐ | `alias.txt` を decode した文字列を `surfaces.txt` の文字列の前につなぎ、1 回の `parse_all` に通す | `alias.txt` の surface ブレスも読んでしまう（Requirement 1.4 に反する）。崩れの行の番号が `surfaces.txt` の番号とずれる。文字コードの宣言が片方のファイルに引きずられる。勧められない |
| ⑵ 別々に読んで別名だけ混ぜる | `alias.txt` を `parse_all` に通して `shell.aliases` だけを取り、`surfaces.txt` の `Shell` の `aliases` と `definitions` の前へ差し込む | `definitions` の index の付け直しが要る。崩れは `alias.txt` のパスで記録できる |
| ⑶ 別名だけの入口 | parsers に別名のブレスだけを振り分ける入口を足す（案 B） | `dispatch_block` の別名の枝を共有する形にすれば、書き方が同じことを 1 か所で守れる |

---

## 5. 規模と危うさ

- **規模: M（3〜7 日）**。brief の 6〜10 タスクに、⑴ 文字の層の閉包の型の変更（emo-text の 6 ファイル前後）⑵ 別名を先に引く決めなら emo2 の相方の `\1\s[0]`・`\1\s[10]` を使うテストの期待の見直し ⑶ 台帳の 8257 行目の文 が加わる。⑵ の量は未確認（31 ファイルのうち本物の解決器を通すもの）。
- **危うさ: Medium**。型と道は今の形を広げるだけで、新しい技術は無い。危ういのは ⑴ SSP の振る舞いが未確定の点が 5 つあり、そのうち 4 つ（両方のファイル・`char<N>`・`name`・接頭なし）は入っている検体で測れない ⑵ emo-text の席の重なり ⑶ 既定の検体 emo2 の相方の振る舞いが変わりうる、の 3 つ。

---

## 6. 設計の段への申し送り

### 6.1 推す方向（決めではない）

- `Shell`・`Surface` には欄を足さず、持ち主は `SurfaceAlias` の欄か `DefRef` の種類で運ぶ。`name,定義名` は別名の表へ「名前」として載せる（正典の「surface.aliasブレスと同様に扱われ」に沿い、`Surface` の字面 20 ファイルに触れない）。
- `alias.txt` の読み手は `shell_target.rs` の兄弟の新しいファイルに置き、混ぜ方は 4.2 の ⑵ か ⑶。
- `SurfaceResolver::new(aliases)` は「全部のキャラクターで同じ表」の意味で残し、キャラクターごとの作り方と解く口を足す（テストの支え 6 か所に触らない）。
- 文字の層の閉包は、`balloon-text-visual-tree` のセッションと型の 1 行の重なりを相談してから案 A のように広げるか、案 C の 2 段にするか（議題 4）。

### 6.2 Research Needed

1. SSP の測り（emo・dot_sakura）: 数字の別名と番号の順・キャラクターごとの表・`alias.txt`。台本の例は 2.3 の表。
2. 作った検体での SSP の測り: 両方のファイル・`char<N>`・`name`・接頭の無い `surface.alias`・`alias.txt` の文字コード・鍵が `-1` の別名。置き場の扱い（議題 11）。
3. emo2 を本物の解決器（`build_shell_assets` の `resolver`）に通して相方の面 0・10 を確かめるテストの洗い出し（`\s[10]` を含む 31 ファイルから）。
4. どっとさくらを areka の実機で起こす既存の道（`areka-P0-dot-sakura-specimen` の実機のテスト）が今も動くか、`\s[9]` を流せるか。
5. ukadoc の 3 つの字面の引き直し（requirements.md の生成時は ukadoc の MCP が応答しなかった）。→ 2026-11-28 に引き直し済み。字面は変わらず、URL は `ukatech.shillest.net/ukadoc-spec/` へ移っていた。新しく `alias.txt` の節（「CROW・SSP共に互換性が保たれているため、別途alias.txtを用意する事も可能」）と `*,[*]` の例（「\s[1]で1,11,21からランダムで選ばれる」＝数字の別名が番号に効く）を要件の Introduction に足した。議題の結論は変わらない。
6. 既定の面（descript の `sakura.seriko.defaultsurface` など）に SSP が別名を当てるか。今の areka は番号をそのまま使う（`assets.rs` の `initial_surface_id`）。要件には無いが、数字の別名を先に引く決めと食い違う所なので、測るなら同じ回に。

---

## 7. 設計の決めの候補（要件の討議へ）

1. **数字の別名と番号の順**（議題 1）: 「別名が先」「番号が先」「番号の面が無いときだけ別名」の 3 つ。emo で測れる。別名が先なら emo2 の相方の `\1\s[0]`→2100・`\1\s[10]`→2110 に変わり、その期待を持つテストを直すことを受け入れるか。
2. **`alias.txt` と `surfaces.txt` の両方にあるとき**（議題 2）: 入っている検体には無い。作った検体で SSP を測るか、仮定（`surfaces.txt` が勝ち・名前ごとに混ぜる）のまま §8 に areka の決めとして書くか。
3. **`char<N>.surface.alias`**（議題 3）: 検体が無い。3 人目の窓はまだ無い（`extra-character-windows`）。表だけ持つか、今は読まないか。
4. **文字の層の閉包にキャラクターを渡す変更の置き場**（Requirement 5.1）: emo-text の `actor.rs`（型の 1 行）・`lookahead.rs`・`actor_box.rs`・テストの支え 3 つに触る＝`balloon-text-visual-tree` の席と重なる。相談して本 spec で入れる／`balloon-text-visual-tree` の後へ回す（案 C）／その間の文字の層の材料をどうするか。
5. **持ち主の運び方**: `SurfaceAlias` に欄を足す（7 ファイル）か、`DefRef` に種類を足す（0 ファイル・`DefRef::Alias` の意味が縮む）か。
6. **`name,定義名` の扱い**（議題 6）: 別名の表へ「名前」として載せるか。キャラクターの別名との優先・同じ定義名の重複・数字の定義名・見出しが複数の番号のときの選び方。検体が無い。
7. **`alias.txt` の文字コード**（議題 7）: 検体は 4 つとも ASCII だけ。`surfaces.txt` と同じ `decode`（`charset` 行に従い、無ければ Shift_JIS）で足りるか。
8. **接頭の無い `surface.alias`**（議題 8）: 検体が無い。今のまま読まないか。
9. **`SurfaceResolver::new(aliases)`・`resolve(key)`・`alias_snapshot()` の意味**: 「全部のキャラクターで同じ表」のまま残すか。スコープ無しの `resolve(key)` を本番の道から外すか（`assets_tests.rs` 117〜131 行目は `boot.resolver.resolve("通常")` をスコープ無しで確かめている）。
10. **`SkinLookup` の口**: 既定の実装つきのメソッドを足す（`impl` 2 つに触らない）か、`resolve_surface` に引数を足す（`check_script_judge_tests.rs`・`skin_facts_copy_tests.rs` に及ぶ）か。
11. **SSP の測りの置き場**: 作った検体を SSP のゴーストのフォルダへ置いて測ってよいか（SSP 側の検体の置き場の決まりが無い）。
12. **`alias.txt` が読めないときの水準**: `surfaces.txt` は読めないと error! で失敗にするのに対し、Requirement 1.5 は warn! で続ける。この違いを §8 に書くか。
13. **台帳のシェルのページの行（8257 行目）**: Requirement 6 の 2 行には入っていないが、「`alias.txt` を読む経路が無い」の文が事実でなくなる。本 spec で直すか（6.4「本 spec の行だけ」との関係）。

---

## 8. SSP の測り（2026-11-28・SSP/2.9.38・要件の討議の議題 1 の承認の後）

開発者の SSP の MCP で、動いていたゴースト（窓際のぱすたさんDEBUG）から `\![call,ghost,えも？]`・`\![call,ghost,．さくら]` で 2 体を呼び出し、台本を `strict` で流してから `currentghost.scope(N).surface.num` を読んだ。測り終えて 2 体を閉じた（呼んだ側から送った `\![close,ghost,…]` は効かず、2 体それぞれへ `\-` を送って閉じた）。reload・設定の変更・ゴーストの切り替えはしていない。

| ゴースト（シェル） | 台本 | 出た面 | 読み |
|---|---|---|---|
| えも？（master） | `\0\s[0]` | 152 | 本体の別名 `0,[152]` が先。面 0 は surfaces.txt に定義があり `surface0.png` もある＝**番号の面があっても数字の別名が先** |
| えも？ | `\1\s[0]` | 2100 | 相方の別名 `0,[2100]` が先 |
| えも？ | `\0\s[10]` | 10 | 鍵 10 は相方の別名にだけある（`10,[2110,2210]`）＝**本体は相方の別名を借りない** |
| えも？ | `\1\s[1]` | 2201 | 相方の別名 `1,[2201]`（本体の `1,[367]` ではない）＝**キャラクターごとの表** |
| ．さくら（master） | `\0\s[9]` | 7 | **`alias.txt` を読む**（`surfaces.txt` に別名のブレスは無い） |
| ．さくら | `\1\s[13]` | 11 | `alias.txt` の相方の別名 |
| ．さくら | `\1\s[9]` | -1 | strict の記録「surface not found (9) at position 2」＝本体の `9→7` を借りない |
| ．さくら | `\0\s[-1]` | -1 | 非表示 |

結論:
- 数字の別名と番号の順は「別名が先」（番号の面の有無に関わらない）。7 の議題 1 はこれで決まった。
- 表はキャラクターごと。`alias.txt` は読む。
- 測れなかった点（両方のファイル・`name` の細目・鍵が `-1` の別名）は検体が無く、作った検体を SSP のフォルダに置かない決め（議題 2）なので、areka の決めとして §8 に記す。
- 既定の検体 emo2 の相方は、`\1\s[0]` が面 0 から 2100、`\1\s[10]` が面 10 から 2110（番号を複数書いた別名の先頭）に変わる。SSP と同じ振る舞いになる。

## 9. 要件の討議の結論（2026-11-28・推奨どおり一括承認）

1. 数字の別名と番号の順: SSP で測り、別名が先（8 節）。emo2 の相方の面の変化を受け入れ、その期待を持つテストを直す。
2. `alias.txt` と `surfaces.txt` の両方: 名前ごとに混ぜ、同じ名前は `surfaces.txt` が勝つ。正典が `alias.txt` を旧仕様とするため。作った検体を SSP に置いては測らない。§8 に areka の決めとして書く。
3. `name,定義名`: キャラクターの別名が勝つ・同じ定義名は後に読んだ面が勝つ・数字の定義名は議題 1 と同じ順・見出しが複数の番号なら最初の番号。§8 に書く。
4. 番号を複数書いた別名は先頭のまま（台帳の注記を残す）。
5. `surfaces**.txt` は範囲外。持ち主が無いので `shell-surfaces-split-files` として起票した。

7 の 3・7・8・13 は要件の自明な直しで確定した（`char*.surface.alias` は正典の解説節に「char*はSSPのみ」とある・文字コードは surfaces.txt と同じ・接頭の無い `surface.alias` は読まない・シェルのページの行の注記を直す）。7 の 11 は議題 2 で「置かない」に決まった。7 の 4・5・9・10・12 は設計の段（6.1）で決める。6.2 の 1 は 8 節で済み、2 は議題 2 で不要になった。

---

## 次の段

要件の討議（`/kiro-requirements-discussion ghost-alias-file`）で 7 の議題を決め、SSP の測り（2.3）の結果で仮定の要件を確かめてから、`/kiro-design ghost-alias-file` へ進む。

---

## 10. 設計の段の調べと決め（2026-11-28・`/kiro-spec-design -y`）

### 10.1 調べの種類と使った指針

- 種類: 軽い調べ（今の仕組みを広げる・新しい外部クレートなし・Web の調べなし）。
- 使ったもの: スキル `kiro-spec-design` の `rules/`（design-principles・design-discovery-light・design-synthesis・design-review-gate）、テンプレート `.kiro/settings/templates/specs/{design,research}.md`、steering の `roadmap.md`（C29 の行と約束 ⑴〜⑺）・`logging.md`。コードの調べは本文の grep と、期待が動くテストの洗い出しを読むだけの下請け（Explore）1 つ。

### 10.2 新しく測った事実

- emo2 の `kero.surface.alias` は数字の鍵 0〜10・100〜109・200〜210 と日本語の名前を持つ。面は 0・10・1000〜1801・2100〜2110・2200〜2210 がある（100〜109・200〜210 の面は無い）。`descript.txt` に `defaultsurface` の行は無い（相方は番号 10 で起動）。相方の `\1\s[1]`〜`\1\s[9]` も、今の「無い面」から別名の面（2201 など）に変わる。
- emo2 の台本は本体（むらさき）が名前の `\s[…]` を使わない（`murasaki1000.lua` の `\s[1000]`）。数字の `\s[…]` も辞書に無い。
- 文字の層の閉包の型を変えると、emo-text で触るのは `src/actor.rs` 204（型）・`src/lookahead.rs` 30・35・118・180・231・閉包を書くテスト 6 ファイル（`actor_test_support.rs` 384・`actor_box_tests.rs` 65・`actor_lookahead_shapes_tests.rs` 390・`lookahead_tests.rs` 59・107・137・586・673・728・`tests/box_attach_test.rs` 94・`tests/shell_balloon_fixture_test.rs` 80）。`set_box_layout` を呼ぶほかのテストは `fake_resolver()` を使うので触らない。
- emo-compose の `plan_test_support.rs`（`fresh_world`・`FoldSnapshot`）と `log_firing_tests.rs`（`resolve_alias("nope")`）が `AliasMap` と `resolve_alias` を使う。前者は `extent-element-offset` が触らないと約束したファイル、後者は `draw-methods-blend` の触るファイル。
- `ShellIssue::message()` の文は「surfaces.txt の…」で固定。`alias.txt` の崩れを記録するにはファイルの名前を渡す口が要る。
- キャラクターの接頭の見分け（`sakura.`＝0・`kero.`＝1・`char{N}.`＝N は 2 以上）は parsers の `package/resolve_bind.rs` の `split_scope` に既にある。
- どっとさくらは `sample-ghost-kit` に登記済み（`dot_sakura`・バルーン `bottle`・華和梨 32 ビット）。実機の道は `real-run-kit` の `Launch::Sample`。MCP の `dump_surface` の答えに「scope N, surface M」が載る。

### 10.3 期待が動くテスト（6.2 の 3 の答え）

| ファイル:行 | テスト | 今 → 後 |
|---|---|---|
| `crates/areka-seriko/tests/regression.rs` 127〜151 | `emo2_alias_single_and_multi_classification` | 本体の `通常` の `Show{0,2100}` が消える |
| `crates/areka-seriko/tests/regression.rs` 171〜207 | `cue_sequence_emits_expected` | 本体の `静観` が消え、相方 `10` が 10 → 2110 |
| `crates/areka-seriko/src/resolve.rs` 227〜257 | `resolves_with_real_emo2_snapshot` | 相方 `0` が 0 → 2100・本体の名前は解けない |
| `crates/areka-runtime/src/assets_tests.rs` 117〜131 | `build_boot_assets_from_emo2_fixture` | 話し手 `1` で同じ値 |
| `crates/areka/src/runtime_tests/spine_conformance_script.rs` 762〜767 | 撫での段（`spine_conformance_lap_tests.rs` 503） | `\1\s[10]` の面 10 → 2110 |

前提が外れるもの: `regression.rs` 31 `idempotent_repeat_surface_no_reemit`・`world.rs` 441 `alias_snapshot_matches_resolve_alias`。動かないもの: emo2 を起こす切替のテスト（窓の大きさ・順・数だけ・相方の 2110 は 10 と同じ 336x400）、実機のテスト（順と位置だけ）、手書きの表のテスト（数字の鍵が無い）。

### 10.4 設計の決め（6.1・7 の 4・5・9・10・12）

#### 決め: 文字の層の閉包に話し手を渡す（7 の 4）
- **Context**: 5.1（3 つの道で同じ答え）。文字の層の閉包 `Fn(&str)` は話し手を知らない。
- **Alternatives**: ⑴ 閉包を `Fn(&ActorKey, &str)` にする ⑵ 案 C（本 spec では本体の表で渡し、`balloon-text-visual-tree` の後に広げる） ⑶ キャラクターごとに閉包を渡す
- **Selected**: ⑴。触るのは型の 1 行・`lookahead.rs` の 5 行・テストの閉包の引数だけ。
- **Rationale**: ⑵ は本 spec の中で 5.1 を満たせず、文字の層と再生で答えが食い違う期間を作る。⑶ は `set_box_layout` の口と状態の持ち方を変え、触る所が増える。開発者の方針「並走の約束を理由に回避の形へ逃げない・膨らむなら他のセッションと調整」に沿う。
- **Follow-up**: `balloon-text-visual-tree` との着地の順は進行役が調整する（design.md の Open Questions 1）。

#### 決め: 持ち主は `SurfaceAlias` の欄で運ぶ（7 の 5）
- **Alternatives**: ⑴ `SurfaceAlias { owner }`（字面が壊れるのは 7 ファイル・どれも本 spec の持ち場） ⑵ `DefRef` に種類を足す（字面は壊れない）
- **Selected**: ⑴。
- **Rationale**: 持ち主は別名の 1 件の性質で、定義の順の流れ（`DefRef`）の性質ではない。⑵ だと `Shell.aliases` を直に読む読み手が持ち主を見られず、今回直す「全部のキャラクターで 1 つの表」の崩れを型で防げない。

#### 決め: 解く口（7 の 9・10）
- `SurfaceResolver::new(aliases)` は形を保ち、「全キャラクター共通の名前の表」として受ける（`From<BTreeMap>` の `SurfaceKeys`）。今の支え（空の表と名前だけの表）の答えは変わらない。本番は `from_keys(SurfaceKeys)`。`new` を `impl Into<SurfaceKeys>` にする案は、`SurfaceResolver::new(BTreeMap::new())` の 25 か所余りで型の推論が効かなくなるおそれがあるので取らない。
- スコープを受け取らない `resolve(key)` は残さず、`resolve(actor: &ActorKey, key)` にする。話し手は合図の世界では `ActorKey` で、数字への読み（`parse::<u32>`）を解決器の 1 か所に置く。strict と `check_script` の `u32` は `compile.rs` と同じ `scope.to_string()` で渡す。
- `SkinLookup::resolve_surface(scope, key)` の引数を変える。既定の実装つきの口を足す案は、スコープを渡し忘れた実装が黙って共通の答えを返す道を残すので取らない（実装は本番 1・テスト 1）。
- `alias_snapshot()` は名前を保ち、戻りを `SurfaceKeys` にする。中身をそのまま渡す呼び手（`ShellBoxAssets` の字面 4 か所）は直さずに済む。

#### 決め: 表の型（`AliasMap(pub SurfaceKeys)`）
- **Alternatives**: ⑴ `AliasMap` の中身を `SurfaceKeys` にする ⑵ `AliasMap` を相方の表の写しとして残し、全部の表を別の資源に持つ ⑶ `AliasMap` を面の名前の表にし、キャラクターの別名を別の資源に持つ
- **Selected**: ⑴。
- **Rationale**: ⑵ は同じ別名を 2 つの資源が持つ（隠れた共有）。⑶ は「別名の表」という名前が名前の表を指し、`plan_test_support.rs` の決定論の写しがキャラクターの別名を見なくなる。どちらも同じウェーブのファイル（`plan_test_support.rs`・`log_firing_tests.rs`）を避けるための回避の形で、方針により取らない。触るのは 2 つのファイルの 1 行ずつ。

#### 決め: `alias.txt` が開けないとき（7 の 12）
- `warn!` で続け、`surfaces.txt` の `error!`＋失敗との違いを §8 に書く（requirements 6.3 が既に挙げている）。

#### その他の小さな決め
- 解く規則は `SurfaceResolver::resolve` の 1 か所（`-1` → キャラクターの別名 → 面の名前 → 番号 → 解けない）。`SurfaceKeys` は getter だけを持ち、規則を持たない。
- `alias.txt` の混ぜ方は 4.2 の ⑶（別名のブレスだけの入口 `parse_alias_file`）と ⑵ の差し込み（`Shell::prepend_aliases`）。崩れの文は `ShellIssue::message_in("alias.txt")`。
- `char0.`・`char1.` の別名のブレスは読まない（bindgroup の `split_scope` と同じ規則・要件 2.5 は N≥2）。
- `name` 行は plain の surface ブレスだけ。見出しの最初の番号は最初の `Single`／`Range` の始点（除外は数えない）。
- 番号の並びが空の別名・名前は「無いもの」として次の段へ（Open Questions 3）。
- 既定の面（descript の `defaultsurface`）に別名は当てない（範囲外・Open Questions 5）。

### 10.5 合成の段（design-synthesis）

- **一般化**: 「本体の綴り」「3 人目の綴り」「`alias.txt`」「`name`」はどれも「持ち主つきの名前 → 番号の並び」の 1 つの形で、読みは `SurfaceAlias { owner }`、表は `SurfaceKeys`、規則は `resolve` 1 つにまとまる。`alias.txt` を「別のファイルを読んで `Shell` の先頭へ混ぜる」形にしたので、`shell-surfaces-split-files` が同じ形を使える（口は広げるが、作りは今の要件の分だけ）。
- **作るか借りるか**: 文字コード（`charset::decode`）・字句（`shell::lexer`）・接頭の見分け（`split_scope`）・実機（`real-run-kit`・`sample-ghost-kit`）は既存を使う。新しく作るのは `parse_alias_file`・`prepend_aliases`・`SurfaceKeys`・`merge_shell_alias_file` だけ。
- **簡素化**: `SurfaceKeys` に規則を持たせない（規則の置き場を 1 つに）。`resolve_alias` は消さずに引数を足すだけ（消すと同じウェーブのテストを丸ごと消すことになる）。`SkinFacts::new` は形を保ち `from_keys` を足す（`actor_test_support.rs` ほかの支えを触らない）。

### 10.6 危うさ

- 同じウェーブの重なり（emo-text の `actor.rs` ほか・emo-compose の `log_firing_tests.rs`・`plan_test_support.rs`）— 着地の順を進行役が相手のセッションと決める。
- emo2 の相方の面が変わる — 期待が動く 5 つのテストを直し、前提が外れる 2 つを相方へ移す。窓の大きさは変わらない（2110 は 336x400）。
- どっとさくらの実機は 32 ビットの仲介に頼る — `real-run-kit` の `ensure_i686` が用意する。動かないときは静的な証跡（`assets_alias_tests.rs` の本物の検体）を先に置く。

## 11. 設計の討議の結論（2026-11-28・推奨どおり一括承認）

SSP/2.9.38 で 2 つを測った（ぱすたさんDEBUG から `\![call,ghost,…]` で呼び、測り終えて `\-` で閉じた・reload なし）:

| 台本・状態 | 結果 | 読み |
|---|---|---|
| えも？ を呼んだ直後の相方の面 | 2210 | 起動の台本（OnBoot）が `\s[10] \s[笑顔]…` で始まるので、既定の面は見える間が無い＝**既定の面への別名は測れない** |
| どっとさくら ` \s[09]` | -1（strict「surface not found (09) at position 2」） | 別名 `9→7` に当たらない＝**鍵は字面で引く** |

1. 読み直しの出し直し（検証の指摘 1）: dola の合図に `CueCommand::ShowSurface { id }` を足し、`shell_carry::emit_shows` はそれで送る。seriko・文字の層・strict は番号をそのまま使う。文字の層の閉包は `Fn(&ActorKey, SurfaceRef<'_>)` で鍵と番号の両方を受ける。要件 5.6 を足した。
2. 既定の面への別名: 測れなかったので、今のまま番号で出す（要件 5.7・§8）。
3. 番号の並びが空の別名: 無いものとして次へ進む（§8）。
4. 頭に 0 を付けた数字: 鍵は字面で引き、`09` は鍵 `9` に当てない（要件 3.8・§8）。

# ギャップ分析: mcp-set-property

- 分析日: 2026-11-28（作業木の基点 `899a7ce2`＝main `b05e652f` の上）
- 入力: `requirements.md`（未承認の草案）・`brief.md`（末尾の「2026-11-28 棚卸㊺の再測定」を今の事実とする）・steering（`structure.md` の MCP・橋渡しの段と `logging.md`。`product.md`・`tech.md` は本 spec に関わる決まりが無いので読んでいない）
- やり方: 要件ごとに今のコードの在りかを Grep／Read で確かめ、要件の作り手が挙げた 7 点は字面を写さず、コードで裏を取った。外部の依存は足さない前提なので、外の調べものはしていない。

## 1. 要約

- **土台はほぼ揃っている**: 書く口 `SylphyaReader::kvs(問い手).set(層, 鍵, 値)` と結果 `WriteOutcome` の 4 つ、別のスレッドで仕事をして `ReplyTo` で答える型（`dump_surface.rs` の `work_elsewhere`）、`get_property` の宛先の解決と問い手の作り方（`ghost_asker_id`）、独自のツールの表 `OWN_TABLE` と help・橋渡しの組み込みの一覧が同じ表から組まれる形、が全部ある。本番で `Kvs` を使う所はまだ無く、本 spec が最初の使い手になる。
- **要件と今のコードが食い違う所が 5 つある**: ⑴ 引数の検査は JSON Schema の `enum` を見ないので、`layer` の誤りは今のままでは `-32602` にならない（要件 2.2）。⑵ `WriteOutcome::Refused` は理由を持たない。理由を 3 つに分けるには、公開されている `keytable::rule_of(KEY_TABLE, 名前).by_name` を MCP の側で引き直すしかない（要件 3.4・3.2 との兼ね合い）。⑶ アプリの層の揮発の値は問い手で分かれず、プロセスに 1 つの memdb に住む。このため `app` へ書いた自由な鍵は、ゴーストを切り替えた後の別のゴーストからも読める（要件 4.2）。⑷ ゴースト・シェル・バルーンの層の揮発の値は番人（ゴーストの実行系ごとに 1 本）の中の記憶に住むので、`reload` やゴーストの切り替えで消える＝要件 4.5 の「areka が動いている間だけ」より短い。⑸ 試験の鍵の表に差し替える口 `SylphyaInit::with_table` は `#[cfg(test)] pub(crate)` で、sylphya の外の試験からは使えない。今の表では「控えた」と「覚える鍵の起動し直し」を、本番の道を通す試験で起こせない（要件 8.3・4.4 と OPEN QUESTION 1 の仮定）。
- **候補の形は 3 つ**: A（今の部品に足すだけ・書きは呼び出しごとに 1 本のスレッド）、B（書き専用の長生きのスレッドを 1 本足す）、C（A の配線に、結果から答えへ写す純粋な関数を分け、`later` で答えを受ける）。どれも sylphya を直さず、依存も足さない。
- **規模は S・危うさは低〜中**: 型のある前例（`check_script`・`get_property`）に乗る。危うさは、引数の検査（共有の `check.rs`）に手が入るかどうかと、要件の 4.2・4.5・8.3 を今の sylphya の事実に合わせて書き直すかどうかに集まる。

## 2. 今の在りか（要件ごとの対応表）

印: **在る**＝そのまま使える／**足す**＝型はあるが本 spec が足す／**欠け**＝今のコードでは満たせない／**未知**＝設計で確かめる／**制約**＝動かせない事実

| 要件 | 今の在りか | 印 | 補足 |
|---|---|---|---|
| 1.1〜1.3 一覧の 12 本目 | `crates/areka-mcp/src/tools/mod.rs` の `OWN_TABLE`（`[(&str, Parse, &str); 1]`）・`rows()`・`all_specs()`。名前の重複 0 の検査は `tools_own_tests.rs` | 足す | 表の長さ 1 → 2。SSP の 10 本の `TABLE` には触らない。SSP 2.9.05 の一覧（`doc/ssp-mcp/tools-list-ssp-2.9.05.json`）に `set_property` は無い（名前 10 個）|
| 1.4〜1.5 定義 | `check_script.rs` の `DEFINITION`・`Args`・`parse`・`SUMMARY_JA` の型 | 足す | `get_property.rs` の `property_name`・`ghost_name` の説明文にそろえられる |
| 1.6 接続の指示文 | `crates/areka-mcp/src/handler.rs` 39 行の `INSTRUCTIONS`（3 文・doc コメントにも「3 文」） | 足す | 橋渡しの `builtin_info` と `service_tests.rs` は定数を読むだけ＝文を変えても橋渡しのコードは直さない |
| 1.7 help の節 | `crates/areka-mcp/src/help.rs` が `OWN_TABLE` を回して出す | 在る | 表に 1 行足せば出る。`help_tests.rs` は `check_script` を名指しで見る |
| 2.1 必須・型の誤り | `crates/areka-mcp/src/check.rs` の `check_arguments` → `handler.rs` が `-32602` | 在る | |
| 2.2 `layer` の列挙の誤り | `check_arguments` は `type` と `items.type` しか見ない。`enum` は見ない | **欠け** | `parse` の型 `fn(&Map) -> ToolCall` は失敗できない。`-32602` にするなら `check.rs` に `enum` の検査を足す（SSP の 10 本の定義に `enum` は 0 件＝10 本の答えは変わらない） |
| 2.3 既定の層 | — | 足す | `SylphyaPublisher::set`（今の返事の無い口）の書き先は `Effect::SetDottedPerAsker` → ゴーストの層の揮発（`guardian.rs` 226 行）。既定を `ghost` にすると、同じ所へ書く |
| 2.4 空の名前 | `Kvs::set` に空の名前を渡すと、`parse_dotted` が解けず、自由な鍵として生の綴り `""` のまま書かれる（`actor.rs` の `canonical_for_write` が warn） | 足す | MCP の側で空の名前を断るのは、名前についての判断を MCP が 1 つ持つことになる（要件 3.2 との兼ね合い） |
| 2.5 空の値 | `set` は `Some("")` として書く。消す操作 `unset` は別の口 | 在る | |
| 2.6〜2.7 宛先の解決 | `crates/areka/src/mcp/mod.rs` の `resolved!` と `resolve.rs`（`Omitted::UseActive`） | 在る | 起動中は置き場 `GhostSlot` の 1 体だけ |
| 2.8 実行系が無い | `get_property.rs` の `UNAVAILABLE` と warn（`event = "mcp_get_property_unavailable"`） | 在る | 同じ形を写す |
| 3.1 問い手として書く | `get_property.rs`: `ghost_asker_id(&runtime.mount().shiori.dir)`・`runtime.sylphya_reader()` | 在る | `reader.kvs(asker)` で `Kvs` を得る。`Kvs` は `Clone`・`Send`（中身は `Sender` と `Arc<RwLock<…>>`・`PullSource`／`FastHome` は `Send + Sync`）＝別のスレッドへ渡せる |
| 3.2 判断は鍵の表だけ | `Kvs::set` → `plan_write`（`actor.rs` 382 行）が `rule_of(table, key).by_name` を見る | 在る | |
| 3.3 書けた | `WriteOutcome::Written` | 在る | |
| 3.4 断ったと理由 | `WriteOutcome::Refused`（理由なし）。理由は番人の中の `Effect::Refused { refusal }` までで、口の結果へ渡らない。`keytable::{rule_of, KEY_TABLE, ByName, Refusal}` は `pub mod keytable` で公開。`classify_set` は 3 分岐だが「決まった書き手だけ」と「書けない正準の語彙」を同じ `NotSettable` に畳む | **欠け** | 3 つの理由を出すなら `rule_of` を MCP の側で引き直す。`classify_set` では 2 つにしか分けられない |
| 3.5 書けなかった | `WriteOutcome::Failed(WriteFailed::{Persist, Volatile, Stopped})`。sylphya は Persist／Volatile の失敗に error を、番人の停止に warn を既に 1 件ずつ残す（`store/write.rs`・`kvs.rs` の `no_home`・`reader.rs` の `ask`） | 足す | MCP の側でも error を残すと、同じ失敗の記録が 2 件になる |
| 3.6 控えた | `WriteOutcome::Withheld` は覚える値（ファイル）の書きが控える範囲の中のときだけ（`store/write.rs` 200 行・sylphya の記録は debug の `persist_withheld` だけ） | 制約 | 揮発の鍵は読み取りだけの走りでも普通に書けて「書けた」になる。今の表で名前で書けるのは揮発の鍵だけ＝本番の道からは「控えた」は起きない |
| 3.7 断りの記録 | sylphya の `warn_refused`（`actor.rs` 426 行）が問い手（`ghost/master` の絶対パス）と名前を載せた warn を既に 1 件残す | 未知 | 「ちょうど 1 件」が MCP の側の 1 件か全体の 1 件かで作りが変わる。sylphya の 1 件にはゴーストの名前（descript の `name`）は載らず、フォルダのパスが載る |
| 3.8 1 回だけ答える | `ReplyTo` は送るか落とすかで 1 度だけ（`bridge.rs`） | 在る | |
| 3.9 答えの文の正本 | `check_script` は `doc/ssp-mcp/areka-tools.md` の表を試験が読む前例（`strict_judges_tests.rs` の印 `<!-- …:begin -->`） | 足す | |
| 4.1 読み返し | `get_property` は `resolve_dotted_str` → `lookup(layer=None)`。揮発の鍵は番人へ `Get` を送り、`store/read.rs` の `OVERLAY`（バルーン → シェル → ゴースト → アプリ）で読む。書きの正準形（`canonical_for_write`）と読みの正準形（`to_canonical_string`）は同じ関数の形 | 在る | 書けたと答えた時点で番人は書き終えている（返事は書いた後）＝その後の `get_property` は新しい値を読む |
| 4.2 別のゴーストに効かない | ゴースト・シェル・バルーンの揮発は `main.vol (layer, asker, key)` で問い手ごと。アプリの層の揮発は `appvol.kv (key)` で問い手を持たず、置き場の口（`FsBackend`・プロセスに 1 つ）が生かしておく memdb に住む | **欠け** | `app` へ書いた自由な鍵は、ゴーストを切り替えた後のゴーストからも読める（その層だけ問い手で分かれない） |
| 4.3 上の層が勝つ | `OVERLAY` の順・`read_memory` の `ORDER BY o` | 在る | |
| 4.4 覚える鍵は次の起動でも | 鍵の表で `Home::File` の行はどれも `ByName::Refused(FixedWriterOnly)`（`keytable.rs` の `const fn file`）。`Writable` は自由な鍵の行 `FREE_ROW`（`Home::Memory`）だけ | 制約 | 今の表では該当する鍵が 0。試験の表に差し替える `SylphyaInit::with_table` は `#[cfg(test)] pub(crate)`＝sylphya の外から使えない |
| 4.5 揮発は areka が動いている間だけ | ゴースト・シェル・バルーンの揮発は番人の接続の `:memory:` の主の DB に住む（`schema::open_connection`）。番人はゴーストの実行系ごと。`get_property_tests.rs` の `reload` の試験は「reload の後は新しい読み口」 | **欠け** | `ghost` の層へ書いた値は reload・ゴーストの切り替えで消える。`app` の層だけがプロセスの終わりまで残る＝層によって寿命が違う |
| 5.1〜5.2 待たない | `Kvs::set` は番人の返事を待つ（`reader.rs` の `ask` は `rx.recv()` で期限なし）。番人は揮発の書きで錠に当たると最大 1 秒取り直し（`retry_volatile`・`OP_WAIT`）、ファイルの書きは列に積んで最大 1 秒（`advance_queue`） | 制約 | UI スレッドの上では呼べない。`get_property` の読みは今も UI スレッドで番人を待っている（前例として許されている形ではあるが、書きは要件 5 で別のスレッドと決めている） |
| 5.3 10 秒 | `REPLY_WAIT`（`tools/mod.rs`）と `bridge::call` | 在る | |
| 5.4 終了の途中 | `mcp::close` が `McpLater` を落とす → 預けた `ReplyTo` が落ちて "shutting down" | 未知 | 別のスレッドが `ReplyTo` を握っている形（`check_script` の符号化と同じ）だと、`close` で落ちず、番人が止まった後の `Failed(Stopped)` の答え（`NG:failed to write…`）になりうる。`later` で受けるなら "shutting down" になる |
| 6.1〜6.3 橋渡し | `service.rs` の `builtin_tools()` は `all_specs()` から毎回組む。areka から `tools/list` が届くたび `cache.save_tools` で `tools.json` を置き換える（`service.rs` 244 行）。`cache.rs` は中身を見ない | 在る | コードは直さない（steering `structure.md` の橋渡しの規律 ⑵ と同じ）。ただし開発者の机の `areka-mcp-bridge.exe` は `tools/mcp-bridge-install.ps1` で入れ替えるまで古い組み込みの一覧のまま。橋渡しの試験は本数を数えていない（`all_specs()` から期待を組む） |
| 7.1〜7.2 文書 | `doc/ssp-mcp/areka-tools.md`: 3 行目「今は `check_script` の 1 本」・11 行目「今は 11 本」・13 行目「11 本に無い名前も」・153 行目「11 本目」・158 行目「11 本目が増えた」・⑹ の表の「本数（11 → 12）」 | 足す | 要件 7.2 が挙げる 3 か所のほかに、⑴ の 13 行目と ⑸ の 153・158 行目にも本数がある。⑹ の「触らない」の列に `check.rs` は無いが、`enum` を足すなら触る |
| 7.3〜7.4 下流の brief | `.kiro/specs/completed/shell-balloon-scale-setting/brief.md`: 4 行目（開発者の答えの引用「`sylphya.toml` を手で書く形だけ」）・16 行目（`<root>/sylphya.toml`）・24 行目（「`sylphya.toml` の値を手で書いて起動すれば効く」） | 足す | 4 行目は出どころの引用。改めるかどうかは決め（下の 5 節） |
| 8.1〜8.5 決定論の試験 | 前例: `tools_own_tests.rs`・`tools_own_socket_tests.rs`（本数 11 を数える）・`get_property_tests.rs`（本物の実行系を 1 回起こして `handle` を直に呼ぶ）・`mcp_tests.rs` | 足す／**欠け** | 本番の表で起こせる結果: 書けた（自由な鍵）・断った 3 種（`surface.num`＝運行の命令・`areka.boot.count`＝決まった書き手だけ・根か葉の正準の語彙）・書けなかった（番人を止めてから書く＝`Stopped`）。起こせない結果: 控えた・覚える鍵の起動し直し |
| 8.6 実機 | `get_property` の実機の前例・`areka.boot.count` は表の `file()` 行 | 在る | 実機の確かめは揮発の書きと断りまで |

### steering と規律の上の注意

- `structure.md` の MCP Server Crate の段に「本番のツールは `tools::all_entrances` の 11 本」とある。完了の段で 12 本へ改める対象。
- `structure.md` の `mcp/` の段: 「重い仕事を抱えるツールは、UI スレッドでは写しまでにして別のスレッドから `ReplyTo` で直接答える」「別スレッドに問うツールは `later` に預けて毎フレーム覗く」の 2 つの型が書かれている。本 spec はどちらにも乗れる（下の 3 節）。
- `areka-mcp` はワークスペースの中で `areka-actor` にしか依存しない葉。`Args.layer` に `areka_sylphya::PersistScope` は使えない＝`areka-mcp` の側は文字列か自前の列挙で持ち、`PersistScope` への写しは本体（`crates/areka/src/mcp/`）でする。
- ウェーブの約束: `crates/areka-sylphya/` は直さない。`property-query-channels` とは `doc/ssp-mcp/areka-tools.md` だけを分け合いうる（向こうが触るのは ⑶ の後ろの「誰も拾わない `\!`」の段落の数・112 行目付近）。

## 3. 作り方の候補

### 候補 A: 今の部品に足すだけ（呼び出しごとに 1 本のスレッド）

- `areka-mcp`: `tools/set_property.rs`（`DEFINITION`・`Args { property_name, value, layer: Option<String>, ghost_name }`・`parse`・`SUMMARY_JA`）、`ToolCall::SetProperty`、`OWN_TABLE` の 2 行目、`INSTRUCTIONS` の 1 文、本数の試験。`layer` の列挙の誤りは `check.rs` に `enum`（文字列の列挙だけ）の検査を足して `-32602` にする。
- 本体: `crates/areka/src/mcp/set_property.rs` の `handle` が、UI スレッドで実行系・問い手・層を決めて `Kvs` を取り出し、`dump_surface.rs` の `work_elsewhere` で別のスレッドを起こして `kvs.set(…)` を呼び、結果を答えの文へ写して `ReplyTo` で直接答える。
- 良い所: 新しい形が無い（`check_script` の符号化と同じ道）。UI スレッドで待たない。
- 弱い所: 続けて 2 回書くと、スレッドの順で後先が入れ替わりうる（同じ鍵への 2 回の書きで、後に答えた方が勝つとは限らない）。終了の途中は "shutting down" でなく `Failed(Stopped)` の答えになりうる（要件 5.4）。呼び出しごとにスレッドを起こす。

### 候補 B: 書き専用の長生きのスレッドを 1 本

- 本体に、`Kvs` と `ReplyTo` を受けて順に書く 1 本のスレッド（受け口は `install` と一緒に World に置き、`close` で落とす）を足す。
- 良い所: 届いた順に書く＝同じ鍵への書きの後先が崩れない。スレッドを 1 本しか起こさない。
- 弱い所: 新しい部品（起こす・止める・`close` との順）が増える。`mcp/` の今の 2 つの型のどちらでもない形になる。`property-query-channels` の `\![set,property]` と同じスレッドを分け合うかどうかの決めが要る。

### 候補 C: 候補 A の配線＋純粋な写しの関数＋`later` で受ける

- 結果から答えへの写し（`WriteOutcome` と理由 → 文・`isError`・記録の種類）を純粋な関数に分け、試験はその関数に `WriteOutcome::Withheld` や `Failed(Persist(…))` を直に組んで渡す。本番の道を通す試験は、本番の表で起こせる結果だけ。
- 書きは別のスレッドで行い、答えは `mpsc` で返して `later` の覗く関数で受ける（`ask_kanade` と同じ受け方）。`close` で預けた組が落ちるので、終了の途中は "shutting down" になる。
- 良い所: 要件 5.4 を今の型のまま満たす。sylphya を直さずに「控えた」の答えを試験で固定できる（要件 8.3 の「控えた」）。
- 弱い所: 「控えた」の答えは本番の道を通さずに確かめることになる（写しの関数の試験だけ）。後先の問題は A と同じ（1 本のスレッドにするなら B と組み合わせる）。

### 比べ

| 観点 | A | B | C |
|---|---|---|---|
| 新しい部品 | 無し | 書きのスレッド 1 本 | 写しの関数 1 つ |
| UI スレッドで待たない | ○ | ○ | ○ |
| 同じ鍵への続けての書きの順 | 崩れうる | 保つ | 崩れうる（B と組めば保つ） |
| 終了の途中の答え（5.4） | `Failed(Stopped)` になりうる | `close` との順しだい | "shutting down" |
| 「控えた」を決定論で固定（8.3） | 本番の道では不可 | 本番の道では不可 | 写しの関数で可 |
| 触る共有ファイル | `check.rs`（`enum` を見るなら） | 同左＋`mcp/mod.rs` の据え付け | 同左 |

## 4. 規模と危うさ

- **規模: S（1〜3 日）**。型のある前例 2 本（`check_script`・`get_property`）に乗り、新しい依存は無い。足すのは `areka-mcp` の 1 ファイル・本体の 1 ファイル・表の 1 行・指示文の 1 文・試験と文書。`check.rs` に `enum` を足すなら＋数十行。
- **危うさ: 低〜中**。コードの道は低い。中にしているのは、⑴ `check.rs` は 11 本すべての検査の通り道で、ここを直すと 10 本の試験（`tools_tests.rs` ほか）も回し直す必要があること、⑵ 要件 4.2・4.5・8.3 が今の sylphya の事実と合っておらず、要件を書き直すか範囲を狭めるかの決めが先に要ること、の 2 つ。

## 5. 要件の討議へ渡す決めの項目

> 要件の討議（2026-11-28）で、下の 1〜10 はどれも推奨案で決まった: 1(a)・2(a)・3(a)・4 は層ごとの寿命に改める（答えには書いた層だけ）・5(a)(b)（写しの関数で確かめ、覚える鍵は持ち主の spec へ）・6(a)・7 は届いた順に書くことを要件にし作りは設計へ・8 は既定 `ghost` を `property-query-channels` へ申し送る・9 は sylphya に任せる・10 は替わっていたら `NG:Specified ghost is not active`。11 は引用の行を残し、12 は 7.2 に足した。

1. **`layer` の誤りの答え方（要件 2.2）**: 今の検査は `enum` を見ない。(a) `check.rs` に文字列の `enum` の検査を足して `-32602` にする（共有の検査に手が入る・SSP の 10 本に `enum` は無いので答えは変わらない・`doc/ssp-mcp/areka-tools.md` ⑴ の「必須が無い・型が違う」と ⑹ の「触らない」の列も直す）。(b) 定義に `enum` を書かず、本体の側で `isError` 真の `NG:` で断る（要件 2.2 の「答えの形は 1 と同じ」を改める）。
2. **断りの理由の出し方（要件 3.4・3.2・OPEN QUESTION 5）**: `WriteOutcome::Refused` は理由を持たない。(a) 断ったと分かった後に、公開の `keytable::rule_of(KEY_TABLE, 名前).by_name` を MCP の側で引き直して 3 つに分ける（判断は sylphya の表のまま・表を 2 回引く）。(b) `classify_set` で 2 つに分ける（「決まった書き手だけ」と「書けない正準の語彙」が同じ文になる）。(c) 理由を添えず 1 つの文にする。
3. **アプリの層の書きが他のゴーストに見える（要件 4.2）**: アプリの層の揮発は問い手で分かれない。(a) 要件 4.2 を「ゴースト・シェル・バルーンの層に書いた値は」と狭め、`app` はすべてのゴーストに効くと文書に書く。(b) `layer` に `app` を受けない。(c) 今のまま（要件と事実が食い違ったまま）は不可。
4. **揮発の値の寿命（要件 4.5）**: ゴースト・シェル・バルーンの層の揮発は reload とゴーストの切り替えで消え、アプリの層だけが areka の終わりまで残る。要件 4.5 の文を層ごとの寿命に改めるか。答えの文（要件 3.3・OPEN QUESTION 3）に寿命を添えるかもここで決まる。
5. **試験で起こせない結果（要件 8.3・4.4・OPEN QUESTION 1）**: 試験の鍵の表への差し替えは sylphya の外から使えず、今の表では「控えた」と「覚える鍵の起動し直し」を本番の道で起こせない。(a) 結果から答えへの写しを純粋な関数に分けて、その関数を 4 つ（＋理由 3 つ）すべてで確かめ、本番の道の試験は起こせる結果だけにする（候補 C）。(b) 要件 4.4 の試験は、覚える鍵を足す spec（`shell-balloon-scale-setting` など）へ申し送る。(c) sylphya に試験の表の公開の口を足す（今のウェーブの約束で不可・別の spec が要る）。
6. **断り・失敗の記録の数（要件 3.5・3.7）**: sylphya は断りの warn（問い手＝フォルダのパスと名前）と、書けなかったときの error／warn を既に 1 件ずつ残す。MCP の側でも残すと同じ出来事が 2 件になる。(a) MCP の側は残さず、sylphya の 1 件だけにする（ゴーストの名前は載らない）。(b) MCP の側で `event` 付きの 1 件を足し、全体で 2 件と書き直す（`get_log` で見えるのは info 以上のどちらも）。(c) MCP の側の 1 件を debug に落とす。
7. **書きのスレッドの形と順（要件 5・候補 A／B／C）**: 呼び出しごとのスレッドだと同じ鍵への続けての書きの後先が崩れうる。順を保つ（1 本のスレッドに並べる）ことを要件にするか。終了の途中の答え（要件 5.4）を `later` で受けて "shutting down" にそろえるか。
8. **既定の層（要件 2.3・OPEN QUESTION 4）と `property-query-channels` とのそろえ**: 今の返事の無い口 `SylphyaPublisher::set` の書き先はゴーストの層の揮発。`ghost` を既定にすると同じ所へ書く。`property-query-channels` はまだ brief だけで、`\![set,property]` が `Kvs::set` と `SylphyaPublisher::set` のどちらを使い、どの層へ書くかは向こうの要件の段で決まる（brief 108 行）。本 spec の要件に「既定は `ghost`・`\![set,property]` も同じ層へ書くことを向こうに申し送る」と書くか。
9. **空の名前（要件 2.4・OPEN QUESTION 6）**: sylphya は空の名前を断らず、生の綴り `""` の自由な鍵として書く。MCP の側で断るのは、名前についての判断を MCP が 1 つ持つこと（要件 3.2）になる。断るか、sylphya に任せて書くか。
10. **ゴーストが替わる途中の書き**: 宛先を解いてから別のスレッドで書くまでの間にゴーストが替わると、古い番人へ書く（`Failed(Stopped)` か、消える記憶への「書けた」）。`dump_surface` は覗くたびに「替わっていたら `NG:Specified ghost is not active`」を確かめている。書きでも同じ確かめを要件にするか。
11. **下流の brief の 4 行目（要件 7.3）**: `shell-balloon-scale-setting/brief.md` 4 行目は開発者の答えの引用（出どころの行）で、16 行目・24 行目が今の手順と置き場。引用の行も改めるか、16・24 行目だけにするか。
12. **文書の本数の箇所（要件 7.2）**: 要件が挙げる 3 か所（3 行目・11 行目・⑹）のほかに、13 行目（⑴）と 153・158 行目（⑸）にも「11 本」がある。要件 7.2 の列挙に足すか。

## 6. 設計の段へ持ち越す調べもの

- `reload` とゴーストの切り替えで、番人（とゴーストの層の揮発）が作り直されることの実機の確かめ（`get_property_tests.rs` の reload の試験は読み口が新しくなることまでを見ている）。
- 書きのスレッドを `work_elsewhere`（`pub(in crate::mcp)`）にそのまま乗せられるか（今の引数は `fail(tool, scope, …)` の形で、`scope` を持たないツールには合わせ方が要る）。
- `check.rs` に `enum` を足したときの理由の文（`argument layer must be one of app, ghost, shell, balloon` など）と、`failed to deserialize parameters:` で始めない決まり（rmcp が `isError` に変える）との両立。
- 答えの文の正本を `doc/ssp-mcp/areka-tools.md` に置き、試験がその表を読む形（`strict_judges_tests.rs` の印の型）を `set_property` の節でも使うか。
- 実機の確かめで使う「名前で書けない鍵」の例（`areka.boot.count`）が、実 emo2 の起動の後に `get_property` で値を返すこと（断りの前後で値が変わらないことを見るため）。

- 要件の討議から設計へ回した決め: 書きのスレッドの形（3 節の候補 A／B／C・続けての書きの順を保つ作り）、宛先を解いてから書くまでのゴーストの替わりの見つけ方、終了の途中の答えを `later` で受けるか。

## 7. 設計の段の調べと決め（2026-11-28）

- 調べの種類: 軽い調べ（今の仕組みへの足し）。新しい依存は無いので外の調べものはしていない。読んだもの: `crates/areka-mcp/src/{check.rs, handler.rs, tools/mod.rs, tools/check_script.rs, tools/get_property.rs, tools/bridge.rs, tools/outcome.rs}`・`crates/areka/src/mcp/{mod.rs, get_property.rs, check_script.rs, dump_surface.rs, resolve.rs, get_property_tests.rs, dump_surface_tests.rs}`・`crates/areka-sylphya/src/{kvs.rs, reader.rs, keytable.rs, actor.rs の plan_write と warn_refused, store/backend.rs}`・`doc/ssp-mcp/areka-tools.md`・`strict_judges_tests.rs` の印の読み方。使ったスキルは無い（設計の規則 `.claude/skills/kiro-spec-design/rules/` だけ）。
- 同じウェーブの `property-query-channels` からの申し送り（11-28）: 向こうは sylphya の鍵の表の当て方を改める（運行の命令・正準の語彙を名前の全体で当てる＝`currentghost.shelllist(master).menu` などが「書けない正準の語彙」から「運行の命令」へ移る・`parse_dotted` で読めない名前を書く前に断る）。本 spec の設計への効き目: 本番の道の断りの試験は前後で変わらない名前（`surface.num`・`areka.boot.count`）だけを使い、期待の理由は試験の中で `rule_of` から導く。空の名前・読めない名前は sylphya に任せたまま「書けた」を固定しない。

### 決め: 書きのスレッドの形（6 節の持ち越し）
- 事実: `Kvs::set` は番人への送りと返事の待ちを 1 つの呼び出しの中で行う（`reader.rs` の `ask`）。送りだけを先にする公開の口は無い（sylphya は直さない）。番人は 1 本のスレッドで届いた順に処理し、`Close` で止まる（送り手が残っていても止まる）。
- 候補 A（呼び出しごとのスレッド・`work_elsewhere`）は、2 本のスレッドが番人へ送る順が届いた順と限らないので要件 5.5 を満たせない。
- 採った形: 候補 B（1 本の長生きのスレッド＝書きの列）に候補 C（結果を `mpsc` で返して `later` で受ける・写しを関数に分ける）を組む。書きの列が FIFO で 1 件ずつ終えてから次へ進むので、届いた順に番人へ届く。`later` で受けるので `close` で "shutting down" になる（要件 5.4）。
- 書きの列の仕事の型を `Box<dyn FnOnce() + Send>` にした: 試験が列を塞ぐ仕事を先に積めると、順（5.5）・待たないこと（5.1）・替わり（5.6）・終了（5.4）を決定論で確かめられる。閉じた型にすると試験のための別の口が要る。
- 起こすのは最初の積み込みのとき。`close` で外し、join はしない（UI スレッドで最大約 1 秒待つため）。1 件ごとに `catch_unwind`。

### 決め: ゴーストの替わりの見つけ方（6 節の持ち越し）
- `dump_surface` と同じく、覗く関数が毎フレーム `resolve::active` と積んだ時の `ActiveGhost` を比べ、違えば結果を待たずに `NG:Specified ghost is not active`。結果を受けた時だけ比べる形より早く答え、替わりの後に届いた「書けた」も答えに出ない。
- 再読み込み（同じゴースト）は `ActiveGhost` が等しいので見つからない（Risks・OPEN QUESTION）。

### 決め: `enum` の検査の文（6 節の持ち越し）
- `argument <名前> must be one of <要素, …>`（文字列は引用符なし）。今の型の文（`argument <名前> must be <型>`）と同じ頭で、`failed to deserialize parameters:` の決まりと両立する。値の比べは JSON の値の等しさ（JSON Schema の `enum` の意味どおり・文字列に限らない）。

### 決め: 答えの文の正本と試験（6 節の持ち越し）
- `doc/ssp-mcp/areka-tools.md` に `set_property` の節（⑻）を足し、答えの表を `<!-- set-property-answers:begin -->`〜`:end -->` で挟む。本体の試験が `include_str!` で読み、写しの関数の答えと突き合わせる（`strict_judges_tests.rs` と同じ読み方）。

### 決め: 断りの理由の文と、理由が引けないとき
- 理由の文: 運行の命令＝`reserved as a runtime command`・決まった書き手だけ＝`only areka itself writes it`・書けない正準の語彙＝`a canonical name that cannot be set`。`Refusal` の網羅の `match` で写す。
- 今の表では「断った」のとき `rule_of` は必ず断りの行を返す。`property-query-channels` が読めない名前を `plan_write` の手前で断るようにすると、`rule_of` が書ける行を返すのに「断った」になる名前がありうる。そのときは理由なしの `NG:this property cannot be written by name` で答える（仮定・設計の討議で確かめる）。

### 決め: そのほか
- `UNAVAILABLE` は `get_property.rs` の定数を `pub(super)` にして共有する（同じ文を 2 か所に書かない）。`get_property.rs` はウェーブの誰の持ち場でもない。
- 層は `areka-mcp` の側の列挙 `Layer`（省略は `Ghost`）で持ち、`PersistScope` への写しは本体でする（`areka-mcp` は sylphya に依存しない）。
- 試験の app の層: 置き場の口はプロセスに 1 つで、app の層の memdb は置き場の根で名が分かれる。本物の実行系の試験は `wire_app_memory` で試験ごとの根を渡す。

### 合成の 3 つの見方
- 一般化: 書きの列は「UI スレッドの外で、届いた順に 1 件ずつ仕事をする」形に開いた（仕事の型を閉じない）。今の使い手は `set_property` だけで、`\![set,property]`（`property-query-channels`）が返事を要する形になれば同じ列に乗れるが、本 spec はそのための口を足さない。
- 作るか採るか: スレッドと FIFO は標準ライブラリの `std::thread` と `mpsc` で足りる。依存は足さない。
- 簡素化: 写しは 1 つの関数（理由は引数で受ける）。書きの列の停止は送り手を落とすだけ。橋渡しは直さない（`all_specs()` と控えの置き換えが今のまま要件 6 を満たす）。

### 危うさ
- 10 秒で時間切れと答えた後も、積んだ書きは行われる（文書に書く）。
- 切り替えの途中の `app` の書きは、`NG:Specified ghost is not active` と答えても書かれていることがある（app の層はどのゴーストからも見える値）。

> 設計の討議（2026-11-28）で 3 件とも推奨案で決まった: ⑴ 読めない名前の断りは鍵の表の答え（`rule_of` が理由を返す）として出すよう `property-query-channels` へ申し送り、理由が引けない食い違いは理由なしの文と `error!` 1 件 ⑵ 同じゴーストの再読み込み・時間切れの後の書き・切り替えの途中の `app` の書きは受け入れて文書に書く ⑶ 説明・指示文・理由の文・help の 1 行は design.md の文案のまま。

## 8. 次の段

設計の確かめ（`/kiro-validate-design mcp-set-property`）と設計の討議（`/kiro-design-discussion mcp-set-property`）を経て、`/kiro-spec-tasks mcp-set-property` へ進む。

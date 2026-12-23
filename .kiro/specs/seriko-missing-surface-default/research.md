# ギャップ分析: seriko-missing-surface-default

- 調べた日: 2026-12-23（`main` 23fc674 の上のソース。要件は未承認の下書き）
- 調べ方: ソースと既存のテストを読んだ。Linux のセッションなので、ビルドもテストも回していない。テストが「変わる」「変わらない」は、読んだ上での見込みである。
- 略記: `seriko/`＝`crates/areka-seriko/src/`、`runtime/`＝`crates/areka-runtime/src/`、`text/`＝`crates/areka-emo-text/src/`、`compose/`＝`crates/areka-emo-compose/src/`、`present/`＝`crates/areka-emo-present/src/`、`sakura/`＝`crates/areka-sakura/src/`

## 1. 要点

- **材料はほぼそろっている。** 面の番号の集合と既定の面の並びは、起動でもシェルの切り替えでも seriko と文字の層の近くまで届いている。足りないのは「`\s` を受けたときに、その 2 つを使って番号を選ぶ所」と、起動のときに seriko へスコープ 0・1 の並びを渡す道である。
- **置き換えは seriko と文字の層の 2 か所に要る。** 2 つは別々のスレッドで同じ合図を受け、それぞれ自分で番号を解いている。同じ純関数を両方が使えば、2 つの間の知らせは要らない。表示の層だけで置き換える案は、動く絵と字の行き先が合わなくなるので使えない。
- **推奨は案 B**（既定の面の材料を `SurfaceResolver` に持たせ、解決の 1 か所で代わりの面まで決める）。解決器はシェルの切り替えで新しい物に入れ替わるので、要件 1.7 を満たしやすい。
- **要件に直したい点が 4 つある**（9 章）。一番大きいのは要件 1.4 の「台本がその面の番号を `\s` に書いたときと同じ」で、別名のあるシェルでは、既存の戻り先と違う面を指す。
- 規模は S（1〜3 日）、危険度は中。

## 2. 今の作り

### 2.1 `\s` が通る道

| 段 | 場所 | 無い面のときの今の動き |
|---|---|---|
| 解決 | `seriko/resolve.rs` の `SurfaceResolver::resolve` | `Show(番号)` を返す。面が在るかは見ない |
| strict の判定 | `seriko/actor_sink.rs:176-184`・`202-213`、`seriko/skin_facts.rs:99-113` | 送る側のスレッドで `SurfaceAbsent` を知らせる。合図はそのまま流す |
| 口の動き（`talk` の引き金）の字の行き先 | `seriko/actor.rs:475` → `seriko/looper_trigger.rs:280-287` | `for_text` が `Unresolved` にするので変えない |
| seriko の字の控え | `seriko/actor.rs:652-655` | 同じ `for_text` で変えない |
| 今の面・動く絵・発行 | `seriko/actor.rs:657`・`663-697`（`show_shell`）、`seriko/state.rs:260-282`（`apply`） | **無い番号を今の面として覚え、動く絵を止め、`Show` を出す** |
| 合成と表示 | `compose/plan.rs:582-591`、`present/presenter/show.rs:162-172` | 表示を変えず、誤りの記録を残す |
| 文字の層 | `text/lookahead.rs:36-53` → `runtime/shell_box_assets.rs:134-145` | `Unresolved` なので行き先を変えない |

文字の層は、合図を当てるとき（`text/actor.rs:502`）と、先渡しの空回し（`text/actor.rs:537-539`）の両方で同じ閉包を呼ぶ。閉包の答えを変えれば、両方に同時に効く。

### 2.2 使える部品

| 部品 | 場所 | この spec での使い道 |
|---|---|---|
| `shell_fallback::decide`（今の面が在れば `Keep`、無ければ候補の最初、どれも無ければ `Hide`） | `seriko/shell_fallback.rs:51-60` | 選び方がそのまま使える。`Hide` の答えは、バルーンの面の選び直しと同じく「変えない」と読み替える |
| `DefaultSurfaces::candidates`・`fallback_candidates` | `crates/areka-placement/src/descript_window_keys.rs:51-86` | 既定の面の並びの定義。要件の用語「既定の面の並び」と同じ |
| `ShellBoxAssets`（別名・`surface_ids`・`fallback_candidates` を 1 つに持つ） | `runtime/shell_box_assets.rs:21-34` | 起動でも切り替えでも作られる。両方の層へ配る元になる |
| `show_shell` | `seriko/actor.rs:663-697` | 名指しの既定の面（`seriko/actor_scope.rs:57-64`）が、代わりの番号を渡して呼んでいる。同じ使い方ができる |
| `\b` の無い面の扱い | `seriko/actor.rs:593-599`（`refuse_missing_balloon`） | 「どれも無い」ときに `catch_up` より前で戻る前例 |

## 3. 調べた問い

### 3.1 面の番号の集合は、いつも seriko に在るか

| 場面 | 集合の来る道 | 状態 |
|---|---|---|
| 起動・ゴーストの読み直しと切り替え | `runtime/lib.rs:607`（`text_routing: boxes.text_routing()`） | 在る。ゴーストごとに seriko を起こし直す |
| シェルの切り替え・シェルの読み直し | `runtime/frame/switch.rs:136-140`（`fallback` と `text_routing` の両方） | 在る。ただし 2 段で効く（下記） |
| スコープを後から足す | 送らない | どのスコープも同じシェルから組むので、同じ集合でよい（`runtime/assets.rs:400-421` も先頭の 1 つから採る） |
| 別名 | 集合とは別に解決器が持つ | 別名を解いた後の番号を集合と比べれば足りる |

**切り替えの 2 段（制約）**: 差し替えの依頼（`Replace`）を受けると、解決器はすぐ新しくなる（`seriko/actor.rs:281`）。一方、`loop_runtime.text_routing()` が持つ集合は、文字の層が箱の表を受けた知らせ（`TextRoutingApplied`・`runtime/frame/switch.rs:698-703`）まで古いままである（`seriko/actor.rs:243-254`・`292`）。その間に届いた `\s` を `text_routing()` の集合で判定すると、新しいシェルの別名と古いシェルの集合を混ぜて使うことになり、要件 1.7 に反する。

- 面を出すかどうかの判定には、`Replace` の時点で新しくなる集合を使う。
- 名指しの既定の面（`seriko/actor_scope.rs:45`）は、今この混ざった組を使っている。同じ材料へ寄せれば一緒に直る。

**空の集合**: `ShellSurfaceFallback` と `TextRoute::fallback_outcome` は、空の集合を「材料なし」と読んで何も替えない（`seriko/state.rs:375-378`、`compose/text_route.rs:115`）。`for_text` は、空なら全部を「解けない」にする（`seriko/resolve.rs:27-33`）。seriko のテストの大半は空の集合で `\s` を送り、面が出ることを確かめている（例 `seriko/actor_strict_tests.rs:279`）。空を「どの面も無い」と読むと、これらが一斉に壊れる。「材料なし＝今と同じに出す」とするのがよい。

### 3.2 集合に在ることと、絵が描けることは同じか

同じではない。集合は面の表の鍵（`compose/world.rs:407-418` の `SurfaceIndex`）で、次のように違いが出る。

| 場合 | 集合に在るか | 出したときの表示 |
|---|---|---|
| `surfaces.txt` に無く、画像のファイルだけが在る面 | 在る（`compose/world.rs:139-141`・`compose/base_image.rs`） | 出る |
| `surface.append` だけで、元の面も画像も無い | 無い（`compose/fold.rs:338-404`）。画像が在れば在る | — |
| 定義は在るが外形の幅か高さが 0 | **在る** | **隠れる**（`present/presenter/show.rs:131-160`） |
| 外形が上限を越える | **在る** | **隠れる**（同） |
| 絵が読めない（起動のとき） | 在る | 読めた分だけ出る。切り替えでは差し替え自体をやめる（`runtime/switch_assets.rs:275-281`） |

要件は「シェルに在る」を番号の有無で決めている。既存の戻り先・strict の判定・文字の層も同じ集合を使うので、この spec も集合で決めるのがよい。既定の面が空の定義（例: 絵の無い `surface10`）だと、代わりの面を出した結果、キャラクターが消える。ukadoc は「相方側のないゴーストであってもsurface10として透明な画像などを用意する」（「サーフェスIDの割り振り」）と書いており、作者がそう作ったのなら消えるのが正しい。

### 3.3 既定の面の並びは、どう seriko へ届くか

| 材料 | 起動 | シェルの切り替え | スコープ 0・1 | スコープ 2 以降 |
|---|---|---|---|---|
| `NamingDefaults`（`seriko/actor_scope.rs:20-25`） | 届く（`runtime/lib.rs:364-373`・`608`） | 替わらない | **書かれていないスコープ 0 は `others`＝`[10]` になり、誤る** | 正しい |
| `ShellSurfaceFallback`（`seriko/shell_fallback.rs:13-18`） | **届かない** | 届く。ただし受けたときに 1 度使い、字の切り替えまで預かるだけ（`seriko/actor.rs:287-292`） | 正しい | 組み立てたスコープだけ。名指しで後から足したスコープは載らない |
| `ShellBoxAssets::fallback_candidates`（`runtime/assets.rs:429-435`） | 在るが、文字の層にしか渡らない | 両方へ渡る | 正しい | 同上 |

- `NamingDefaults` をそのままスコープ 0 に使うと、本体側に相方の面 10 が出る。`others` は 2 以降だけを考えて作られている（`runtime/lib.rs:363`・`371`）。
- `fallback_candidates` に無いスコープは、並びが空になる。スコープ 2 以降は「descript に書かれた並び、無ければ `[10]`」で補う必要がある。文字の層の閉包も同じ補いが要る。
- 値が古くなる心配は無い。既定の面はゴーストの descript からだけ読み、切り替えでも同じファイルを読み直す（`runtime/switch_assets.rs:264-265`）。
- 将来は変わる。シェルの descript を読む spec（裁定 5）と、プロパティ `currentghost.scope(ID).seriko.defaultsurface`（ukadoc は「設定も可能」と書く）ができると、途中で値が替わる。並びを `Replace` で入れ替わる物に載せておけば、前者はそのまま載る。

### 3.4 seriko と文字の層の順

seriko は専用のスレッド、文字の層は UI スレッドで、同じ合図を別々に受ける。代わりの面は「合図の鍵・スコープ・シェルの材料」だけで決まり、今の面や届いた順に依らない。同じ純関数を使えば、順がずれても答えは同じになる。どちらかが答えを相手へ知らせる作りは、字の合図との順を保てないので避ける。

例外は切り替えの `Replace` から `TextRoutingApplied` までの間で、seriko は新しいシェル、文字の層は古いシェルで解く。

| 書かれた番号 | seriko | 文字の層 | 後始末の後 |
|---|---|---|---|
| 新しいシェルにだけ在る | その面 | 古いシェルの代わりの面 | 次の `\s` まで食い違いうる。今も食い違う（今は前の番号のまま） |
| 古いシェルにだけ在る | 新しいシェルの代わりの面 | その面 | `fall_back_surfaces`（`text/state_route.rs:83-107`）が同じ並びで替えるので合う |
| どちらにも無い | 新しいシェルの代わりの面 | 古いシェルの代わりの面 | descript の面が片方のシェルにだけ在るときは、食い違いうる |

この間は表示の置き換えの返事を待つ数フレームで、箱を持つシェルだけに影響する。前からある差なので、この spec で直すかは設計で決める（8 章の 6）。

### 3.5 strict と `check_script`

- 種類は `DetectionPoint::kind`、文面は `DetectionPoint::message` で決まる（`sakura/strict.rs:117`・`135`）。解けない `SurfaceUnresolved` と無い面 `SurfaceAbsent` は、点はもう分かれていて、文面だけが同じ定数を使う。**要件 4.6 は、定数を 1 つ足して 135 行目の腕を分ければ済む。**
- `check_script` は同じ `message()` を引く（`crates/areka/src/mcp/check_script_judge.rs:72-77`）ので、判定のコードは変えなくてよい。
- 判定は、代わりの面の材料を要らない。並びのどれも無いときも同じ文面になるので、文面には「在れば」の条件を入れる。`:` は使えない（`sakura/strict.rs:16`）。例: `no such surface in the current shell; playback shows the default surface if the shell has it`。
- **組み立てる前のスコープは診ない**（`seriko/skin_facts.rs:99`・`crates/areka/src/mcp/check_script_judge_tests.rs:505-510`）。`\p[2]\s[9999]` でスコープ 2 を初めて出す台本は、代わりの面が出るが strict の記録は残らない。seriko の警告は残る。

### 3.6 記録

- 今、最初の 1 回は誤りの記録が **2 件**残る（`compose/plan.rs:583-589` と `present/presenter/show.rs:164-169`）。合成の側は、同じ面の 2 回目から `debug` に下がる。
- seriko が代わりの番号だけを出せば、無い番号は合成へ届かず、要件 4.4 は自然に満たされる。
- 要件 4.1〜4.3 は、`seriko/actor_shell_arm.rs` に `log_shell_fallback`・`log_balloon_missing` と同じ形で足せる。事象の名前は、切り替えの `shell_switch_surface_fell_back` と分ける。
- 記録は seriko だけが出す。文字の層と `observe_cue` も同じ選びを通るので、選ぶ関数の中で記録すると 2〜3 件になる。

## 4. 要件と資産の対応

| 要件 | 使える資産 | 足りない物 | 札 |
|---|---|---|---|
| 1.1・1.3 | `decide`・`candidates` | `\s` の腕からの呼び出し | Missing |
| 1.2 | `ActorKey` ごとの並び | スコープ 0・1 と 2 以降を 1 つにした材料 | Missing |
| 1.4 | `show_shell`・`for_text`・文字の層の閉包 | 3 か所が同じ選びを使うこと。別名の扱い（9 章） | Missing・Constraint |
| 1.5 | `apply` が代わりの番号を覚える。読み直しは表示の層の番号を採る（`runtime/shell_carry.rs:258`） | なし | — |
| 1.6 | `apply` は隠れた・未知のスコープでも `Show` を出す。`\p[n]` の直後の `\s` は名指しの面を飛ばす（`seriko/actor_scope.rs:36-39`） | なし（1.1 で足りる） | — |
| 1.7 | `Replace` で解決器が替わる | 集合も同じ時点で替えること | Constraint |
| 2.1〜2.3 | `\b` の早い戻り | `\s` の腕の早い戻り（`catch_up` より前） | Missing |
| 3.1・3.2・3.4 | 今の腕 | なし | — |
| 3.3 | 別名を解いた後に集合を見る | なし（1.1 で足りる） | — |
| 4.1〜4.4 | `actor_shell_arm.rs` の記録の形 | 警告 2 種 | Missing |
| 4.5・4.6 | `DetectionPoint` | 文面の定数 1 つ | Missing |
| 5.1 | `ActorRig`・`capture_logs_flow` | 新しいテスト | Missing |
| 5.2〜5.4 | §8・網羅台帳・`areka-tools.md` | 文と行 | Missing |
| 全体 | — | 箱や `\s` を使う結合テストへの影響 | Unknown（Windows で回して確かめる） |

## 5. 実装の案

### 案 A: seriko の腕と文字の層の閉包に、それぞれ足す

`actor.rs` の `\s` の腕で `decide` を呼ぶ。材料は `LoopRuntime` の設定に足し、`Replace` で入れ替える。文字の層は `resolve_for_text` に並びの引数を足す。

- ✅ 新しい型が要らず、差分が小さい
- ❌ seriko の中に選ぶ所が 3 つ（`observe_talk_cue`・字の控え・`show_shell`）、文字の層に 1 つでき、食い違う余地が残る
- ❌ `SerikoLoopConfig` に欄を足すと、欄を全部書いているテストと本番の 40 か所あまりを直す。`looper.rs` は 933 行で余裕が少ない

### 案 B: 材料を `SurfaceResolver` に持たせる（推奨）

`SurfaceResolver` に「面の番号の集合と、スコープごとの既定の面の並び（載っていないスコープの並びを含む）」を任意で持たせ、代わりの面まで決める口を足す。答えは「そのまま・代わり（無い番号と代わりの番号）・どれも無い（試した番号）・隠す・解けない」を分ける。`ShellBoxAssets` に解決器を作る口を 1 つ置き、起動・切り替え・文字の層の 3 つがそれを使う。

- ✅ 選ぶ所が 1 つになる
- ✅ 解決器は `Replace` で入れ替わり、`handle_message`・`observe_cue`・文字の層の閉包へもう渡っているので、引数も設定の欄も増えない
- ✅ 材料を持たない `SurfaceResolver::new` は今と同じ答えを返すので、既存のテストがほぼそのまま残る
- ✅ strict の判定（`skin_facts.rs`）は今の `resolve` を使い続けられる
- ❌ 純粋な引き当ての型が、面の有無まで知る（モジュールの説明を直す）
- ❌ `Replace` から字の切り替えまでの間、字の行き先は新しい集合で選び、箱の表は古い物を引く。字の側だけ `text_routing()` の集合で絞るかを決める必要がある

### 案 C: 新しい部品に分ける

解決器・集合・並びを束ねた型を新しいファイルに置き、`handle_message` と `spawn_seriko` の引数を替える。

- ✅ 責務の分かれ方は一番はっきりする
- ❌ `SurfaceResolver` を渡している所は、テストを含めて 40 ファイルを越える。S の大きさに合わない

### 退けた案: 表示の層で置き換える

表示の層（`present/presenter/show.rs`）は集合を持つが、並びを持たない。ここで替えると、seriko は無い番号を今の面と覚えたままで、代わりの面の動く絵が動かず（要件 1.4）、同じ番号を続けて書いたときの記録も残らない（要件 4.3）。文字の層にも伝わらない。

## 6. テスト

### 6.1 今の動きを固定していて、変わる見込みのテスト

| 場所 | 固定している事 | 変わり方 |
|---|---|---|
| `runtime/assets_alias_tests.rs:74-84`・`109` | 無い面は文字の層で `Unresolved`。`dot_sakura` の相方の 9 | 代わりの面 10 を期待する（検体のシェルに 10 は在る） |
| `runtime/shell_box_assets_tests.rs:92-99`・`108-112` | 9999 と、9999 を先頭に持つ別名は `Unresolved` | シェルに在るのは 1000 だけなので、答えは要件 2 により変わらない。呼び方だけが変わる。代わりが在る場合を足す |
| `sakura/strict_tests.rs:80-85`・`134-138`・`222` | 無い面の文面 | 新しい定数と文 |
| `sakura/drive_strict_tests.rs:259`・`302` | 無い面の文面の定数 | 新しい定数 |
| `crates/areka/src/mcp/check_script_judge_tests.rs:167`・`427` | 同上 | 新しい定数。168・175（`\s[-2]`・名前）は今のまま |
| `crates/areka/src/mcp/check_script_tests.rs:294` | 同上 | 新しい定数 |
| `crates/areka/src/runtime_tests/strict_judges_tests.rs:240`・`242-251`・`297` | 文書の表の行数 11 と 17、行の番号と「場合」の対応 | 種類の表が 12 行になる。診る行の 6 行目は「無い数」と「範囲外の数」が 1 行なので、文面が分かれると割る必要がある（18 行になり、後ろの番号も替わる） |

### 6.2 条件つきで変わらないテスト

- `seriko/actor_strict_tests.rs:233-281`: 99999 の `Show` が出ることを確かめる。集合が空なので、「空＝材料なし」にすれば変わらない。
- `seriko/looper_talk_route_tests.rs:318-344`: 集合に無い 7 で字の控えが変わらない。並びが空なので要件 2 の場合に当たる。説明の文は直す。
- `seriko/resolve_text_tests.rs:19-24`: `for_text` の意味を変えなければ残る。
- `seriko/shell_fallback_tests.rs`・`seriko/actor_replace_tests.rs:311-377`・`text/state_route_tests.rs:433-492`: 切り替えの戻り先なので変わらない。
- `seriko/actor_scope_tests.rs`: 名指しの材料を寄せるなら、組み立て（14-26 行目）を直す。

### 6.3 足すテスト

- seriko の新しいファイル（例 `actor_missing_surface_tests.rs`）: スコープ 0・1・2、descript の面が在る・無い、どれも無い、隠れている・未知、動く絵が続く、同じ無い番号の 2 回目の記録、`Replace` の直後の `\s`。
- runtime: `assets_alias_tests.rs` の「3 つの道が同じ答えを出す」表に、代わりの面を足す。

### 6.4 Windows なしで回せるか

- `cfg(windows)` で切り分けているのは `dola` だけで、Linux 向けの検査の段も `dola` だけにある（`tech.md:127`）。
- `areka-seriko` と `areka-sakura` のソースは Windows の API を呼ばない。しかし依存の `areka-actor` が `wintf-winmsg-executor`（`user32.dll`）を、`areka-emo-compose` が `areka-emo-atlas`（WIC・`ole32.dll`）を、どちらも条件なしで引く。
- したがって、この spec のテストは Windows の PC で回す前提にする。Linux で組めるかは確かめていない。決定論（画面も実際の時刻も使わない）の条件は、seriko の `ActorRig` で満たせる。

## 7. ファイルの大きさと、隣の spec

1,000 行の目安に近いファイル: `runtime/frame/switch.rs` 937・`crates/areka/src/runtime_tests/frame/switch_tests.rs` 934・`seriko/looper.rs` 933・`seriko/state.rs` 919。これらには足さない。`seriko/actor.rs` は 791、`runtime/lib.rs` は 787、`runtime/assets.rs` は 702。`resolve.rs` は 433、`actor_shell_arm.rs` は 156、`shell_box_assets.rs` は 149 で余裕がある。

| spec | 状態 | 重なる所 |
|---|---|---|
| `ghost-alias-file` | 完了 | `resolve.rs` の引く順。この spec は変えない |
| `seriko-pattern-calls` | 完了 | `looper.rs`・`table_calls.rs`。触らない |
| `seriko-script-triggers` | 未着手 | `actor.rs` の合図の受け口（`\i`・`\![anim]` の腕）。別の腕なので、後の方が合わせる |
| `currentghost-property-others` | 未着手 | `surface.num` は「返した値を `\s[…]` に渡せば同じ絵になる」ことが条件（同 brief 84 行目）。無い番号を覚えないので満たしやすくなるが、相方の 10 のように別名のある番号では成り立たない。`seriko.defaultsurface` の書き込みは、並びを途中で替える口を要る |
| `shell-surfaces-split-files` | 未着手 | シェルを読む所だけ。集合が増えるだけで、作りは重ならない |
| `composite-shell` | 未着手 | `resolve.rs`・`world.rs`。ほかのシェルから借りると、集合がスコープごとに違う可能性がある。材料をスコープ単位で引ける形にしておくと直す量が減る |

ロードマップの「分け合う所」（`roadmap.md:133-139`）に、この spec の名前も触る部品も無い。

## 8. 設計で決める事

1. **選ぶ所**: 案 A・B・C のどれにするか。推奨は B。
2. **代わりの面に別名を通すか**: 推奨は通さない（9 章の 1）。
3. **空の集合の読み方**: 推奨は「材料なし＝今と同じに出す」。
4. **並びの渡し方**: スコープ 0・1・2 以降を 1 つの材料にまとめるか。`NamingDefaults` を同じ材料へ寄せてなくすか。推奨は寄せる。寄せない場合も、`others` をスコープ 0 に使わない。
5. **面の判定に使う集合**: 推奨は `Replace` で替わる物。名指しの既定の面も同じ物へ寄せる。
6. **切り替えの途中の字の行き先**: 前からある食い違い（3.4）を残すか直すか。推奨は残し、字の側は今と同じく `TextRoutingApplied` で替える。
7. **合図 `ShowSurface{番号}`**: 今これを送るのは読み直しの出し直しだけで、在る面しか送らない（`runtime/shell_carry.rs:387-394`）。`\s` と同じ道に乗せるか。推奨は乗せる。`surface.num` の書き込みが使う見込みがある。
8. **警告の形**: 事象の名前と欄（スコープ・無かった番号・代わりの番号・試した番号）。書かれた鍵（別名）も載せるか。
9. **文面**: 3.5 の例の文でよいか。`areka-tools.md` の 80・95・118・242 行目と、310〜323 行目の理由の表（合成の失敗の行と seriko の新しい警告の行）も直す。
10. **6 行目の割り方**: 番号を振り直すか、範囲外の数を 7 行目（名前）へ移して 17 行を保つか。推奨は 7 行目へ移す。どちらでも、`strict_judges_tests.rs` の `case_of` に 6・7 行目の「場合」を足す。

**Research Needed**

- Windows で `cargo test -p areka-seriko -p areka-sakura -p areka-runtime -p areka-emo-text -p areka` を回し、6.1 の表の外に変わるテストが無いかを確かめる。
- 検体の台本に、無い面の `\s` に頼っている物が無いか（今は無視されている `\s` が、既定の面への切り替えに変わる）。
- 割り込みのある台本で、`Replace` から `TextRoutingApplied` までに `\s` が届く場面をテストで作れるか。

## 9. 要件の中で見つけた食い違い

1. **要件 1.4 と既存の戻り先**: 要件 1.4 は代わりの面を「台本がその面の番号を `\s` に書いたときと同じ」に扱うと書き、裁定 4 も「台本が代わりの面の番号を書いたのと同じ」と書く。`emo2` の相方では、台本の `\s[10]` は別名で 2110 になる（`runtime/assets_alias_tests.rs:140-144`）。一方、読み直しの戻り先は別名を通さず 10 を出す（同 `145-175`）。名指しとシェルの切り替えも通さない（`seriko/actor_scope.rs:57-64`、`seriko/state.rs:394-398`）。要件の用語「既定の面の並び」は「戻り先と同じ並び」なので、字面どおりだと 2 つの要件が違う面を指す。「別名は通さない」と書き足すのがよい。
2. **記録の件数**: 「今の areka」の「誤りの記録が 1 件残る」は、最初の 1 回は 2 件である（3.6）。受け入れ基準には影響しない。
3. **要件 4.5 の範囲**: 「無い面を指す」ときに必ず知らせるように読めるが、組み立てる前のスコープは診ない（3.5）。要件 1.6 は「まだ一度も出ていない」スコープにも代わりの面を出すので、面は出るが strict の記録が無い場面が残る。「今と同じ条件で」と書き足すのがよい。
4. **要件 1.7 の時点**: 「シェルを切り替えた後」がどの時点かが決まっていない。面は `Replace`、字は `TextRoutingApplied` で替わる（3.1・3.4）。

食い違いではないが知っておく点: 今の ukadoc では `*.seriko.defaultsurface` の 3 項目がシェルの descript のページにあり、網羅台帳の行は `descript_ghost:` の鍵のままである（`doc/ukadoc-coverage/ledger/assets.toml:2724`・`3075`・`3464`）。要件 5.3 で直す行は、この 3 行と `ledger/sakura-script.toml:5524` で特定できる。

## 10. 規模と危険度

- **規模: S（1〜3 日）**。選ぶ関数 1 つ、材料を渡す道、警告 2 種、文面 1 つと、テストと文書で済む。文面の変更がテストと文書の表へ広がる分だけ手間が増える。
- **危険度: 中**。使う部品は既存の物だが、seriko・文字の層・strict の 3 つの答えをそろえる必要があり、切り替えの途中は 2 つのスレッドで材料の替わる時点が違う。今まで無視されていた `\s` が面を替えるようになるので、既存のゴーストの見た目が変わりうる。

## 11. 設計への引き継ぎ

案 B を軸に、8 章の 2〜5 を先に決める。この 4 つが決まれば、文字の層と seriko の答えをそろえる形が決まる。残りは記録と文面と表の直しで、互いに独立に進められる。

## 12. 設計の段の調べと決定（2026-12-23）

調べの種類は、既存の作りへの組み込みだけを見る軽い調べ（light）。使ったスキルは `japanese-writing`（文書の書き方）。ソースを読んだだけで、ビルドとテストは回していない。

### 12.1 ソースを読み直して分かった事

- 案 B の前提は 3 点とも正しかった。解決器は 3 か所へもう渡っていること、`Replace` で入れ替わること、材料なしの解決器が今と同じ答えを返せること。
- **材料の新しい型は要らない。** `ShellSurfaceFallback` に、載っていないスコープの並び（`others`）を足せば足りる。
- **`ShellBoxAssets::fallback_candidates` は組み立てたスコープだけを載せる。** 名指しの材料を寄せるには、descript に書かれたスコープとスコープ 0・1 も載せる必要がある。
- **切り替えの途中の食い違いは、1 つの場合で形が変わる**（3.4 節の補足）。新しいシェルにだけ在る番号を書いたとき、今は seriko の字の列も文字の層も行き先を変えないのでそろっている。この設計の後は、文字の層だけが古いシェルの代わりの面を採る。次の `\s` で直る。
- **6.1 節の表に無かった変更が在る。** `ShellBoxAssets` を欄ごとに組むテスト 3 本と、`ShellSurfaceFallback` を欄ごとに組む 5 か所に、欄を 1 つ足す。
- `areka-emo-text/src/actor.rs` の `SurfaceKeyResolver` の doc コメントが、無い番号は `Unresolved` を返すと書いている。この設計で事実と違う文になるので直す。

### 12.2 まとめと削り

- **まとめ**: `\s`・`ShowSurface`・名指しの 3 つが、同じ材料を使う。選ぶ関数は `\s` と `ShowSurface` で 1 つにし、名指しは「無かった番号」を持たないので並びと集合だけを借りる。
- **作るか使うか**: 選び方は今の `decide` を使う。新しい選び方は書かない。
- **削り**: `NamingDefaults` をなくす。`handle_message` の引数、字の側だけの解決器、書かれた鍵の欄は足さない。

### 12.3 決定

8 章の 10 件の答えと理由は `design.md` の「設計の決定」に在る。ここには、捨てた案との差だけを書く。

| 決定 | 捨てた案 | 捨てた理由 |
|---|---|---|
| `NamingDefaults` をなくす | 残して `\s` だけ新しい材料を使う | 消す行は 30 ファイルあまりに散るが、どれも 1 行で、消し忘れはコンパイルで分かる。残すと同じ値を 2 つの型で持つ |
| `resolve_for_text` の集合の引数をなくす | 残す | 解決器の集合と違う物を渡せてしまう |
| 新しい定数 `MSG_SURFACE_ABSENT` を足し、`MSG_MISSING_SURFACE` を解けない側に残す | 逆に付け替える | 解けない側の文は変わらないので、定数の名前と文の組を保つ |
| 切り替えの途中の字を直さない | 字の側の解決器を `TextRoutingApplied` で替える | `handle_message` の引数が増え、テストの呼び出しへ広がる。起きるのは台詞の切れ目の後の数フレームだけ |

### 12.4 危険と手当て

- 選ぶ関数の中で記録すると警告が 2〜3 件になる。記録は seriko の面の腕だけに置く。
- 「どれも無い」の戻りを `catch_up` の後に置くと、動く絵の指令を捨てる。テスト（無い番号を受けない統括器との比べ）で確かめる。
- 今まで無視されていた `\s` が絵を変える。検体の台本は Windows で確かめる（`design.md` の「Windows で確かめる事」の 2）。

## 13. 設計の話し合いの結論（2026-12-23）

開発者が 5 件とも推奨どおりに承認した。

1. `NamingDefaults` は残し、名指しの腕を変えない（12 章の「なくす」を取り消す）。要件の範囲の外で、直す量が大きい。
2. 切り替えの途中の字の行き先のずれは直さない。
3. 面の集合が空なら「材料なし」と読み、今と同じに動く。
4. 警告に、台本に書かれた綴りを載せない。
5. 無い番号の文面は `no such surface in the current shell; playback shows the default surface if the shell has it` とする。

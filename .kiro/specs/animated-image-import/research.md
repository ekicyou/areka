# ギャップ分析: animated-image-import

- 対象: `.kiro/specs/animated-image-import/requirements.md`（要件 1〜8・討議 1〜9）
- 測った main: `1e955df31`（棚卸㊻ `5abebc96` の上・spec の初期化のみ）
- 手段: コードの読み（Grep／Read）。外部の依存は増えない見込みなので外部の調べはしていない。SSP の実測はしていない（下の「調べが要ること」に挙げる）。

## 1. 要約

- **読み手の形は変えなくてよい**。`Pattern.target` が欄 2 の原文を持っている（`import,foo.png,100,10,20` なら `target = "foo.png"`・待ち 100・X 10・Y 20 が今でも正しく入る）。`Pattern` を直書きする 22 ファイルは触らずに済む。直すのは「`import` の行の `surface_id` が 0 に化け、サーフェス 0 を指す辺として読まれている」所で、ここは `PatternWord` に 1 語足すだけで閉じられる見込み。
- **今は黙って間違っている所がある**。`import` は 8 語のどれでもない（`PatternWord::Draw`）ので、`surface_id = 0` がサーフェス 0 を指す辺として 5 か所で読まれる（外形・循環の記録・ぶら下がりの記録・bind 専用の絵の判定・見える部品）。`always` か `bind` の animation に `import` があると、サーフェス 0 の大きさが外形に入る。
- **動く絵の再生は element定義の側にしか無い**。`film.rs` の `decompose` は element定義の画像だけを子にする。`import` が使う時計・コマ・経過 0 の絵は、「子を指すコマ」にするか（A 案）、「コマの列へ広げる」か（B 案）を設計で選ぶ。B 案は interval・`always`・繰り返し回数を使わないこと・終わった後の絵・同じ画像の別々の動きを、今の animation の仕組みだけで満たせる。
- **経過 0 のバグ（要件 6）は 2 か所で決まっている**。合成の `FilmSheet::rest`（`film.rs` の `sheet_of`）と、seriko の `always_visible(…, 0)`（`parts.rs` の `write_always`）。片方だけ直すと、0 より後で 100ms 未満の間も赤が残る。
- 規模 M（10〜13 タスク）・危険度 中。触るファイルは brief の 2026-11-29 の節とほぼ同じ。`table.rs`（969 行）と `plan.rs`（882 行）は 1,000 行の上限に近い。

## 2. 今の状態（確かめた事実）

### 2.1 読み手（`crates/areka-parsers/src/shell/`）

- `model.rs` 166〜183 行: `Pattern { index, method, surface_id: i64, target: String, wait, x, y }`。`target` の doc は「欄 2 の原文…8 語の相手の欄として下流が読む」。
- `decode.rs` 449〜458 行: `pattern_target(fields)` が欄 2 の原文と、待ちを読む欄の位置（`tail`）を返す。欄 2 が `(` で始まり `)` を含まないときだけ継ぎ直すので、`import` のファイル名は `(` で始まらない限りそのまま `target` に入り、`tail = 3`。`surface_id` は `field_i64(fields, 2)` で、数でなければ 0（`decode.rs` 367〜372 行）。
- ファイル名の比べ方: element定義の `ElementPath` も原文をそのまま持つ（`model.rs` 107 行・`decode.rs` 197 行）。atlas の鍵は `(SetId, rel_path)` の原文の一致（`atlas_bind.rs` 51〜52 行の `atlas.resolve(set, rel_path)`）。`import` の `target` を同じ文字列で渡せば、element定義と同じ規則になる（討議 5）。
- 描画メソッドの語の比べ方の正本は `pattern_word.rs`（`canonical_method_name`・`same_canonical`・`pattern_word`）。8 語以外は `PatternWord::Draw`。

### 2.2 `surface_id = 0` が辺として漏れる所（今の黙った誤り）

`pattern_word(...) != PatternWord::Draw` で「欄 2 がサーフェスでない語」を外す門は次の 5 か所。どれも `import` を通してしまう。

| 場所 | 今の振る舞い |
|---|---|
| `areka-emo-compose/src/plan_extent.rs` 202 行 | `always`・`bind` の animation の `import` の行が、サーフェス 0 を (X,Y) に置いたものとして外形に入る |
| `areka-emo-compose/src/nesting.rs` 456 行 `pattern_edge` | サーフェス 0 への辺として循環の検査（`plan_issues.rs`）に入る。サーフェス 0 から戻る辺があると「循環」と記録される（ただし `UndrawnPattern` と同じ pattern なら 1 行に寄せられる） |
| `areka-emo-compose/src/world.rs` 205 行 `dangling_pattern_targets` | サーフェス 0 が無いシェルでは「無い先を指す」と数える |
| `areka-emo-atlas/src/manifest.rs` 97 行 `bind_only_paths` | サーフェス 0 が「bind でない animation から参照された」と数え、bind 専用の絵の判定を変える |
| `areka-seriko/src/table_calls.rs` 55 行 `loop_frame` | `surface_id: 0`・`method: Unknown("import")` のコマを作る（描けない語なので描かれないが、表の上ではサーフェス 0 を指すコマ） |

`plan_issues.rs` 74〜77 行の `undrawn` は `!is_implemented_name && edge.is_some()` で真になり、`shell_target.rs` 689〜699 行が「描けない描画メソッドの pattern を描かない」を `warn!` で出す（要件 1.6 で消す記録）。

### 2.3 焼く一覧（`crates/areka-emo-atlas/src/manifest.rs`）

- `ManifestDeriver::derive`（40〜68 行）は全部の面の `element.path` だけを鍵にする。`import` の `target` は載らない＝焼かれない。
- 焼く側（`bake_with_limits`）は鍵ごとに画像を読み、動く絵ならコマを全部焼き、3 つの上限を効かせる（`animated-image-decode`）。`import` の画像を鍵に足せば、上限と「1 回だけ読む」（要件 2.3〜2.5）は今の仕組みのまま効く見込み。ただし上限を超えたときの記録が「どの element定義か」を前提にした文言なら、`import` の行（サーフェス・animation・pattern）を足す必要がある（下の調べ 6）。
- バルーンも同じ `SurfaceSet` を通る（2.7）。

### 2.4 動く絵の再生の今の道（c の答え）

- 分解: `crates/areka-emo-compose/src/film.rs` の `decompose`（`EmoWorld::bind_atlas` の束縛の直後・`world.rs` 263〜266 行）。`ElementKind::Image` に束縛された絵で `atlas.animation(id)` が `Some` のものだけを `FilmSheet` にし、その element を `ElementKind::Film(FilmId)` に替える。`FilmId` は親の絵の `ElementId` の値＝**画像 1 つにつき鍵 1 つ**。
- 表: `crates/areka-seriko/src/table.rs` 393〜436 行が、子 1 つにつき `LoopAnimation { id: 0, trigger: Always { period, laps: sheet.laps }, frames }` を作る。コマは `LoopFrame { surface_id: -1, picture: Some(絵), wait: 前のコマの待ち }`。
- 時計: `PartClocks`（`parts.rs`）の鍵 `PartKey::Film(FilmId)`。子が見えるかは `NestTable::visible_parts` の `films`。
- 欄と合成: `PatternState::set_film`（`pattern.rs`）→ `Cell::Picture` → `plan_always.rs` の `film_op` が `BlitOp` 1 つにする（`plan.rs` 275〜281 行・element定義の X,Y と描画メソッド）。合成は GPU（D2D）の描く計画にそのまま乗る。
- 外形: `plan_extent.rs` 172〜181 行が、子は `FilmSheet::original` を element定義の X,Y に足して数える（`extent-element-offset` の着地後）。pattern定義の行は「指したサーフェスへ入る」だけで、絵を直接数える道は無い。
- **`import` が今の道をそのまま使える所と使えない所**:
  - 使える: 焼いた動く絵のコマ（atlas の `Animation`）・`BlitOp` で絵を置くこと・`overlay` の合成・画面／`dump_surface`／書き出しが同じ計画を読むこと（要件 4.4）。
  - 使えない: 子の鍵が画像 1 つにつき 1 つ（同じ画像の element定義と `import` が同じ時計になる＝要件 3.9 に反する）・子の時計はファイルの回数を持つ（要件 3.4 に反する）・子は「置くだけで動く」`always` で、interval で始まらない（要件 3.6 に反する）・冒頭の待ちの置き場所が無い。

### 2.5 ふつうの animation の終わりと始まる前（b の答え）

- 一番上の再生は `looper.rs` の `put_top_play`（235〜298 行）、部品は `parts.rs` の同じ形。判定は `timeline.rs` の `frame_at`。
  - **始まる前・最初の待ちの途中**（`FrameStatus::Pending`）: 欄を外す（`new_pattern.remove`）＝その animation の絵は描かれず、ベースが見える。
  - **最後のコマに着いた**（`-1` で終わらない・`FinishedResidual`）: 最後のコマを欄に**残す**（「末尾残留」・再生だけ捨てて抽選に戻る）。次のきっかけで始め直すと、最初の待ちの間は欄が外れる（`Pending`）。
  - **`-1` のコマに着いた**（`Stopped`）: 欄を外してベースへ戻る。
- `always` は `always_at`（`timeline.rs` 193〜221 行）: 1 周目の最初の待ちの前は何も出さず、2 周目からは前の周の最後のコマを残す。欄が空（`Cell::Rest`）のときは合成が定義から経過 0 の pattern を描く（`plan_always.rs` の `always_rest_target`・`nesting.rs` の `rest_pattern`）。
- 要件 3.7・4.3 との関係: 「始まる前と冒頭の待ちの間は描かない」は今の `Pending` と同じ。「終わった後」を今の規則に揃えると、**取り込んだ絵の最後のコマが残り続ける**（`-1` を書けば消える）。SSP がそうするかは測っていない（調べ 1）。

### 2.6 経過 0 のコマ（d の答え）

- 子のコマの待ちは「前のコマの出しておく時間」: `[0, d0, d1, …]`（`film.rs` 156 行・`table.rs` 395〜397 行）。「赤 0ms・緑 100ms・青 100ms」なら `[0, 0, 100]`。
- 合成の側: `film.rs` の `sheet_of` が `rest: rest_index(waits)`（`nesting.rs` 63〜65 行「頭から続く待ち 0 のうち最後」）＝ 1（緑）。`plan_always.rs` の `film_op` は欄が空なら `frames[rest]` を描く。書き出し（欄が空）も同じ道。
- seriko の側: `parts.rs` 232〜243 行の `write_always` が `always_visible(…, 0)` を「経過 0 の答え」とし、今の答えがそれと同じなら欄に載せない。`current_frame_index` は「待ち 0 のコマは同じ時刻を共有し後ろが勝つ」ので、経過 0 の答えも 1（緑）。
- **2 か所は揃って直す必要がある**。合成の `rest` だけを 0（赤）にすると、seriko は経過 0 より後で 100ms 未満の間も「緑＝経過 0 の答えと同じ」と見て欄に載せず、合成が赤を描き続ける。手書きの `always`（`always_rest_target`）は `rest_pattern` が同じ「後ろが勝つ」規則なので、子だけを直すなら子の側の経過 0 の求め方を分ける形になる（要件 6.3・討議 8）。
- 経過 0 より後（0 < t < 100ms）に SSP が赤を出し続けるか緑へ進むかは測っていない（調べ 2）。

### 2.7 バルーンの面（e の答え）

- バルーンは `areka-emo-present/src/balloon.rs` の `synthetic_surfaces_txt`（601〜610 行）が `surface{ID}` に `element0,overlay,{ファイル名},0,0` だけを書いた文を作り、同じ `areka_parsers::shell::parse` → `bake` → `EmoWorld::build` → `bind_atlas` を通る。seriko の表も同じ型（`looper_balloon_tests.rs`）。
- **pattern定義の読み手・合成・seriko はシェルと同じ道**なので、`import` を足せばバルーンにも同じに効く。ただしバルーンの作者が pattern定義を書く道は今は無い（合成した文に animation の行が無い）。要件 4.6 の「通らない所は新しく道を作らない」（討議 7）と食い違いは無い。

### 2.8 その他の土台

- 描けるかの門: `method.rs` の `ComposeMethod::from_name` は `import` を `Unknown` にする（270〜278 行）。`is_implemented_name` も偽。
- 網羅台帳: `doc/ukadoc-coverage/ledger/assets.toml` 7098 行の `import` の行は `status = "absent"`・`owner = ""`。
- `doc/COMPAT_ARCHITECTURE.md` §8 は 124 行から。`import` の行は無い。
- 行数: `table.rs` 969（中のテストを兄弟へ出す約束）・`plan.rs` 882・`nesting.rs` 530・`method.rs` 547・`manifest.rs` 478・`pattern_word.rs` 75・`table_calls.rs` 232・`plan_always.rs` 94。

## 3. 要件と今の資産の対応

| 要件 | 今の資産 | ギャップ |
|---|---|---|
| 1.1 欄 2 を文字列のまま | `Pattern.target` | 無し（読み手は保っている）。**Constraint**: `surface_id = 0` を辺として読む 5 か所を止める |
| 1.2 待ち・X・Y | `pattern_target` の `tail` | 無し |
| 1.3 ほかの語は不変 | `PatternWord` の門 | 無し（語を足しても 8 語の読みは変わらない） |
| 1.4 欄 2 が空 | — | **Missing**: 記録と飛ばし |
| 1.5 語の比べ方 | `canonical_method_name` | 無し（`pattern_word` に足せば同じ規則） |
| 1.6 「描けない」記録を出さない | `plan_issues.rs` の `undrawn` | **Missing**: `import` を描ける語として門に通す |
| 2.1 `import` だけの画像を焼く | `ManifestDeriver::derive` | **Missing**: pattern定義の `target` を鍵に足す |
| 2.2 ファイル名の解き方 | `atlas.resolve(set, rel_path)` | 無し（同じ原文の一致を使う）。束縛の表（`(面, animation, pattern) → ElementId`）が **Missing** |
| 2.3〜2.5 上限・1 回だけ | bake の上限・鍵の重複排除 | 記録の文言が element定義前提か **Unknown**（調べ 6） |
| 3.1 全コマと待ち | atlas の `Animation` | 無し（読める） |
| 3.2〜3.3 冒頭の待ち・丸めない・遅れの追いつき | `frame_at`・`always_at`（経過からの純関数） | 冒頭の待ちの置き場所が **Missing**（A 案は pattern の側・B 案は先頭のコマの待ち） |
| 3.4〜3.6 interval だけで決める・回数を使わない | animation の引き金（`LoopTrigger`） | A 案では子の時計を interval に従わせる仕組みが **Missing**。B 案では今の引き金そのまま |
| 3.7 終わった後 | `FinishedResidual`（最後のコマを残す） | SSP の振る舞いが **Unknown**（調べ 1） |
| 3.8 並べて動かす | animation ごとの欄 | 無し |
| 3.9〜3.10 同じ画像を別々に | `FilmId`＝画像 1 つに 1 つ | A 案では鍵の拡張が **Missing**。B 案では animation ごとの再生なので要らない |
| 4.1 X,Y・`overlay` | `BlitOp`・`Transform::translate` | コマが絵を指す道（一番上と部品の両方の欄）が **Missing** |
| 4.2 重なりの順 | `push_bind_layer` の animation-sort | 無し（animation の欄として合流すれば同じ規則） |
| 4.3 始まる前は描かない | `Pending` → 欄を外す | 無し（ただし `always` の経過 0 は定義から描くので、`import` の行の経過 0 の絵を合成が描けるかは **Missing**） |
| 4.4 画面・`dump_surface`・書き出し・クリックの透過 | 同じ描く計画を読む | 無し（計画に入れば揃う） |
| 4.5 外形 | `plan_extent.rs` | **Missing**: `import` の行を絵の原寸＋X,Y で数える腕（討議 2） |
| 4.6 バルーン | 同じ読み手・合成 | 無し（2.7） |
| 5.1 無い・読めない | bake の誤り・束縛が `None` | **Missing**: 行ごとの `warn!`（面・animation・ファイル名・理由） |
| 5.2 静止画 | `atlas.animation(id) == None` | **Missing**: 1 コマとして描く道と記録 |
| 5.3〜5.4 混在・複数 | — | **Missing**（討議 1。B 案なら「番号の順に進む」が自然に出る） |
| 5.5 読み込みのとき 1 回 | seriko の表を作るときの記録・`shape_issues` | 無し（同じ所で出せる） |
| 6.1〜6.4 経過 0 の 1 枚目 | `FilmSheet::rest`・`write_always` | **Missing**: 2 か所を揃えて直す（2.6）。経過 0 より後の SSP の振る舞いが **Unknown**（調べ 2） |
| 7.1〜7.3 §8・台帳 | §8 の表・`assets.toml` 7098 行 | 書き足し |
| 8.1〜8.4 決定論のテスト | 注入の時刻・画素の檻（`plan_*_tests`・`film_tests`） | 足すだけ |

## 4. 実装の道の案

### A 案: 「子を指すコマ」（brief の申し送りの形）

`import` の行を「動く絵の子を指すコマ」にし、子の時計・欄・経過 0・外形を `animated-image-playback` の仕組みで回す。

- 足す所: `PatternWord` に `Import`・`PatternFrame`／`LoopFrame` に「子を指す」先・`PartKey::Film` の鍵に「どの (面, animation, pattern) が取り込んだか」を足す・`FilmSheet` を `import` 用に回数なしで作る・`NestTable::visible_parts` にコマから子への辺・`push_direct` のコマの腕・外形の腕・冒頭の待ちを pattern の側で持つ・子の時計を interval のきっかけで始めて 1 回で終える仕組み（`always` でない子）。
- ✅ element定義の動く絵と同じ「子」という 1 つの形にそろう。部品の入れ子の中でも同じ。
- ❌ 子の時計は今「置くだけで動く `always`」しか無く、interval（抽選・`runonce`・`bind`・台本から）で始まり 1 回で終わる子の時計は新しい。親の animation の再生と子の時計の 2 つの時計を揃える必要がある（冒頭の待ち・終わった後の絵・`-1`）。
- ❌ 鍵の拡張は `PartKey` の利用者（`parts.rs`・`nesting.rs`・`pattern.rs`）に広がる。部品の組み直し `rebuild` が 2 段（`parts_trigger_tests.rs`）なので、どちらの段で子の時計を作るかも決める。

### B 案: 「コマの列へ広げる」

seriko の表を作るときに、`import` の行 1 つを、焼いた動く絵のコマの数だけの `LoopFrame { picture: Some(絵), wait: … , x, y, method: Overlay }` に広げる（先頭のコマの待ち＝冒頭の待ち、2 枚目からはファイルのコマの待ち）。animation そのものの引き金・再生・欄で回す。

- 足す所: `PatternWord` に `Import`・`table.rs`（または兄弟のファイル）で `import` の行を広げる腕（`loop_frame` は 1 行 1 コマなので、広げる口を別にする）・一番上と部品の欄で「絵を指すコマ」を運べるようにする（`PatternFrame` か欄の型に絵の番号の先を足す。部品の側は `write` が既に `picture` を見ている）・`push_direct` で絵の `BlitOp` を置く腕・`always` の経過 0 を定義から描く所（`always_rest_target`）が `import` の行を絵として描ける腕・外形の腕・束縛の表（`(面, animation, pattern) → ElementId` と絵のコマの列）。
- ✅ interval・`always` の繰り返し・ファイルの回数を使わないこと・始まる前と終わった後の絵・`-1`・遅れの追いつき・抽選の対象から外す所が、**今の animation の仕組みのまま**効く（要件 3.2〜3.10 の多くが新しい仕組み無しで満たせる）。
- ✅ 同じ画像を element定義と `import` で使っても、片方は子の時計・片方は animation の再生なので最初から別々（鍵を広げなくてよい）。
- ✅ 混在と複数の `import`（討議 1）の仮定「番号の順に進み、取り込んだ絵を最後まで再生してから次へ」が、広げたコマの順として自然に出る。
- ❌ 最後のコマの「出しておく時間」の置き場所が無い（コマ i の待ちは次のコマが持つ）。`always` の周期・次の pattern定義の始まり・`FinishedResidual` までの時間に最後のコマの待ちを入れるかは決めが要る（調べ 3）。
- ❌ 合成が定義から描く経過 0（`always` の `Cell::Rest`）は seriko の表を見ないので、合成の側にも同じ広げ方（束縛の表）が要る。広げ方を 2 か所で持たないよう、束縛のときに 1 度だけ作った列を両方が引く形にする必要がある。
- ❌ コマの数が多い動く絵では `LoopFrame` が増える（上限 `animated-image-decode` のコマの枚数に縛られるので青天井ではない）。

### C 案: 混ぜる

- 時間の進みは B 案（animation の再生）、絵の選び方は A 案の `FilmSheet` を `import` 用にも作って引く（コマの絵の番号と待ちの列を 1 つの定義から引く）。経過 0 のバグの直し（要件 6）は `FilmSheet` の経過 0 の求め方として A・B どちらでも同じ所。
- ✅ 広げた列の正本を 1 つ（`FilmSheet` 相当）に置け、合成と seriko が同じ列を引ける。
- ❌ `FilmSheet` の意味（「置くだけで動く子」）が広がるので、型を分けるか名前を変えるかを決める。

### 経過 0 の直し（要件 6）の案（A・B・C 共通）

- 6-1: 子の経過 0 を「最初のコマ」に固定する値を、`FilmSheet` と seriko の表の子の `LoopAnimation` の両方に持たせ、`write_always` の「経過 0 の答え」を子ではその値で比べる。手書きの `always` は `rest_pattern` のまま（要件 6.3）。
- 6-2: 子のコマの待ちの並べ方を変える（例: 1 枚目の待ちが 0 のとき、経過 0 の答えを 1 枚目にする特別な見方を `always_at` に足す）。手書きの `always` と同じ関数を通るので、子だけに効かせる条件が要る。
- どちらも、経過 0 より後（0 < t < 2 枚目の始まり）に何を出すか（調べ 2）で形が変わる。

## 5. 規模と危険度

- **規模: M**（10〜13 タスク）。読み手は語 1 つ・焼く一覧は鍵の追加・合成は絵を指すコマの腕と外形の腕・seriko は広げる腕か子の時計・経過 0 の直し・記録・§8・台帳・テスト。brief の見立て 10〜14 と合う。
- **危険度: 中**。前例（`animated-image-playback` の子の仕組み）があり外部の依存は増えないが、時計の持ち方（A 案）か欄の型の拡張（B 案）がシェル全体の合成の鍵（`PatternState` は合成の覚えの鍵 `ComposeKey` の一部）に触れる。`import` を使わないシェルの画素が変わらないこと（要件 8.4）は今のテストが守る。

## 6. 設計の段への申し送り

### 6.1 決めること（議題の候補）

1. **時間の進みの形**: A 案（子を指すコマ）・B 案（コマの列へ広げる）・C 案（広げる列の正本を子の定義に置く）のどれか。
2. **`surface_id = 0` の漏れの止め方**: `PatternWord` に `Import` を足して 5 か所の門を 1 か所の正本で閉じるか、門ごとに `import` を外すか。前者なら `Pattern` の形は変わらず、`table_calls.rs` などの網羅の `match` に腕を 1 つ足すだけ（コンパイラが漏れを知らせる）。
3. **最後のコマの出しておく時間**: 取り込んだ絵の最後のコマの待ちを、次の pattern定義・`always` の周期・終わりまでの時間に入れるか（ukadoc は黙っている）。
4. **終わった後の絵**（討議 3）: 今の規則（最後のコマを残す・`-1` で消える）に揃えるか、取り込んだ絵は終わったら消すか。SSP の実測で決める。
5. **経過 0 の直し方**（要件 6）: 6-1（子だけの経過 0 の値を両側に持つ）か 6-2（`always_at` に子だけの見方を足す）か。経過 0 より後の絵を SSP に合わせる。
6. **欄の型の広げ方**: 一番上の欄（`PatternFrame`）にも「絵を指すコマ」を足すか、絵を指すコマは部品の欄（`Cell::Picture`）の形に寄せるか。`ComposeKey` の等価判定は同じ規則で保つ。
7. **束縛の表の置き場所**: `(面, animation, pattern) → 絵のコマの列` を束縛のとき（`bind_atlas`）に 1 度だけ作り、合成（経過 0・外形）と seriko の表が同じ列を引くか。
8. **静止画・壊れたコマ・待ちの合計が 0 の動く絵の扱い**: 静止画は 1 コマ（要件 5.2）。`film.rs` の `check` の `BrokenFrames`・`ZeroTotalDelay` に当たる絵を `import` でどう扱うか（1 枚目の静止画として描くか、描かずに記録か）。
9. **外形**（討議 2）: 取り込んだ絵の原寸＋X,Y を、`always` と `bind` の animation だけ数えるか（今の pattern定義と同じ母集合）、どの interval でも数えるか。
10. **記録の場所と文言**: 欄 2 が空（要件 1.4）・無い・読めない（5.1）・静止画（5.2）・上限（2.4）を、`shape_issues` の 1 行に寄せるか、seriko の表を作るときに出すか。どちらも読み込みのとき 1 回（5.5）。

### 6.2 調べが要ること（Research Needed）

1. SSP で `import` の animation が終わった後（`-1` が無い）に最後のコマが残るか消えるか（SSP の MCP で `dump_surface`）。
2. SSP で 1 枚目の待ちが 0 の動く絵（element定義と `import`）の、経過 0 より後・2 枚目の始まりより前の絵。
3. SSP で `import` の最後のコマの待ちの後に次の pattern定義が来るか（混在のとき）、`always` の周期に最後のコマの待ちが入るか。
4. SSP で `import` の絵がサーフェスの大きさ（窓の大きさ）に入るか。
5. SSP で混在・複数の `import` を含む animation の進み方（討議 1 の仮定の確かめ）。
6. bake の上限を超えたとき・読めなかったときの今の記録の文言が element定義を前提にしているか（`areka-emo-atlas` の `BakeError` と呼び手の `warn!`）。`import` の行の情報（サーフェス・animation・pattern）を添える口があるか。
7. 部品の組み直し `rebuild` の 2 段のどちらで `import` の時計（A 案）や広げた列（B 案）を作るか（`parts_trigger_tests.rs`）。

### 6.3 触る見込みのファイル

- 読み手: `crates/areka-parsers/src/shell/pattern_word.rs`（語 1 つ）。`model.rs`・`decode.rs` は doc の直しだけの見込み（`target` の doc に `import` を書く）。
- 焼く一覧: `crates/areka-emo-atlas/src/manifest.rs`（`derive` に pattern定義の鍵・`bind_only_paths` は語の追加で自然に外れる）。
- 合成: `crates/areka-emo-compose/src/{method.rs, plan.rs, plan_extent.rs, plan_always.rs, plan_issues.rs, nesting.rs, pattern.rs, film.rs, world.rs, atlas_bind.rs}`（案により一部）。
- seriko: `crates/areka-seriko/src/{table.rs, table_calls.rs, parts.rs, looper_calls.rs, timeline.rs}`（案により一部・`table.rs` は中のテストを先に兄弟へ出す）。
- 読み込みの入口の記録: `crates/areka-emo-present/src/shell_target.rs`（`import` の行の記録を足す場合）。
- 文書: `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/assets.toml` 7098 行。
- 表示の側（`draw_nodes.rs`）は触らない見込み（絵は `BlitOp` 1 つで計画に入る・GPU の描く道のまま）。

## 7. 次の段

- 要件の討議で 6.1 の 1・2・4・5 と討議 1〜9 を確かめる。SSP の振る舞いで決まる項（調べ 1〜5）は、議題に出す前に SSP の MCP で測る。
- 要件が決まったら `/kiro-design animated-image-import` で設計へ進む。

## 8. SSP の測り（2026-11-29・SSP 2.9.23 の --offline-dump）

### 8.0 測り方

- 回し方は `areka-P0-offline-surface-dump` の research.md 10.0 節と同じ: `C:\wintools\ssp\ssp.exe --option bootunlock,standalone,readonly --offline-dump "<検体>" --dump-output-dir "<出力>" --dump-error-log "<出力>\log.csv" --dump-surface-list …`。起動中の SSP には何も送っていない。どの回も 1〜2 秒で自分で終わった。
- 検体と出力はワークツリーの `target\import-survey\` の下（検体 `g_imp`・`g_d0`・`g_dl`）。絵は 1 色塗りの RGBA の PNG と、手書きの APNG（8×8・3 コマ）。結果は出た PNG の画素の値で読んだ。
- 書き出しの時点 T は「その面の runonce のうち、待ちの合計がいちばん長いもの」（同 10.1 節の決まり）。各面に `animation9.interval,runonce`＋`animation9.pattern0,overlay,105,<T>,0,0`（1×1 の白）を置いて T を決めた。取り込んだ絵は土台 16×8 の灰の右半分（8,0）に置いた。
- 色: 赤・緑・青＝APNG の 1・2・3 枚目。黄＝面 104（8×8）。`anim.png` は「赤 100・緑 100・青 100ms」、`anim0.png` は「赤 0・緑 100・青 100ms」。

### 8.1 結果

| 調べ | 検体の面（pattern定義） | T | 出た絵 | 読み |
|---|---|---|---|---|
| 1 終わった後 | runonce: `import,anim.png,100,8,0` だけ | — | 青 | runonce の長さに取り込んだ絵のコマの待ちが全部入る（T＝100＋300）。終わった後は最後のコマが残る |
| 1 終わった後 | 同じ＋T を決める runonce | 2000 | 青 | 最後のコマが残り続ける（今の areka の「最後のコマを残す」と同じ） |
| 3 always の周期 | always: `import,anim.png,100,8,0` | 50 | 灰 | 1 周目の冒頭の待ちの間は何も出ない |
| 〃 | 〃 | 150・250・350 | 赤・緑・青 | 冒頭の待ちの後、コマの待ちで進む |
| 〃 | 〃 | 450 | 青 | 周期＝冒頭の待ち＋全部のコマの待ち（最後のコマの待ちも入る）＝400。2 周目の冒頭の待ちの間は前の周の最後のコマが残る |
| 〃 | 〃 | 550 | 赤 | 2 周目の 1 枚目 |
| 5 混在 | always: `import,anim.png,100,8,0`・`overlay,104,100,8,0` | 250 | 緑 | 取り込んだ絵の再生中 |
| 〃 | 〃 | 450 | 青 | 取り込んだ絵が終わり（400）、次の pattern定義の待ちの間は最後のコマが残る |
| 〃 | 〃 | 550 | 黄 | 次の pattern定義は「取り込んだ絵の全部の長さ」の後に、自分の待ちを数えて出る＝番号の順に 1 本の列として進む |
| 5 複数の `import` | always: `import,anim.png,100,0,0`・`import,anim.png,100,8,0` | 250 | 左が緑・右が灰 | 2 つ目の `import` は 1 つ目が終わるまで始まらない（並列でない） |
| 4 外形 | always: `import,anim.png,100,12,0`（土台の外へ 4 はみ出す） | 150 | 16×8・右端の 4 列は切れる | 取り込んだ絵は書き出しの大きさに入らない（element と pattern定義の外形はシェル全体の和に入る＝同 10.6 節。`import` だけは入らない） |
| 静止画 | always: `import,still.png,100,8,0`（1 枚の PNG） | 150 | 灰 | 描かない。記録 `"Error","[SERIKO] shell\master\surfaces.txt:Line=154:Surface=16/Animation=0 pattern import: still.png is not valid"` |
| 無いファイル | always: `import,nofile.png,100,8,0` | 150 | 灰 | 描かない。記録は上と同じ形（`nofile.png is not valid`） |
| 2 待ち 0（element定義） | `element1,overlay,anim0.png,8,0` | 90・110・190・210・290・310 | 赤・緑・緑・青・青・赤 | 待ち 0 のコマは 100ms 出る（赤 0〜100・緑 100〜200・青 200〜300・周期 300） |
| 2 待ち 0（`import`） | always: `import,anim0.png,100,8,0` | 150・190・210・290・310・390・410 | 赤・赤・緑・緑・青・青・青 | 同じく待ち 0 は 100ms（冒頭の待ち 100 の後、赤 100〜200） |
| 待ち 0 の境 | element定義: 1 枚目の待ち 1・5・10・11・20・50ms の APNG | 待ち＋5 | どれも緑 | 待ち 1ms から書いたとおり。100ms に置き換わるのは 0 だけ |
| 途中のコマの待ち 0 | element定義: 「赤 100・緑 0・青 100ms」 | 150・250 | 緑・青 | 途中のコマでも待ち 0 は 100ms |

- 静止画と無いファイルの面では、続けて `"Warning","[SERIKO] …:Line=155:Animation9->0"`（その面の次の animation の行ごと）が出た。読みは確かめていない（animation の番号の付け替えか）。
- 動く WebP の待ち 0 は測っていない（手元に作る道具が無い）。APNG と同じ扱いと見込む。

### 8.2 要件と議題への含み

- 討議 1（混在・複数）: 仮定どおり、番号の順の 1 本の列。取り込んだ絵の長さ＝冒頭の待ち＋全部のコマの待ち（最後のコマの待ちを含む）。
- 討議 3（前と後）: 1 周目の冒頭の待ちの間は何も出ない。終わった後・2 周目の冒頭の待ち・次の pattern定義の待ちの間は最後のコマが残る＝今の areka の規則と同じ。
- 6.1 の 3（最後のコマの出しておく時間）: 入る（always の周期・runonce の長さ・次の pattern定義の始まりのどれにも）。
- 討議 2（外形）: SSP は数えない（切れる）。
- 要件 5.2（静止画）: SSP は描かずに Error を記録する。要件の下書き（1 コマとして描く）と違う。
- 要件 6（経過 0）: SSP の振る舞いは「1 枚目を経過 0 で出す」より広く、**待ち 0 のコマはどれも 100ms 出す**。（ただし討議で採らないと決めた・8.3 節）。

### 8.3 要件の討議での決め（2026-11-29）

- 待ち 0: 待ち 0 のコマは飛ばす（描かない）。正典 PNG 第 3 版 11.3.6.2 節（fcTL）は待ちを「the time to display the current frame」とし、待ち 0 では「the decoder should render the next frame as quickly as possible, though viewers may impose a reasonable lower bound.」とする。出しておく時間 0 のコマを見せる義務は無く、下限は許しであって義務でない。動く WebP は正典（RIFF container の ANMF「Frame Duration」）が「the interpretation of the Frame Duration of 0 (and often <= 10) is defined by the implementation」とするので APNG と同じに扱う。コマ飛ばしは絶対時刻に応じた絵を出す dola の流儀と同じ。SSP の「待ち 0 だけを 100ms」は SSP の選び方で採らず、§8 に違いを記す。今の areka（経過 0 で 2 枚目）は正典どおりで、2026-10-23 の件は不具合でないと決めた。2.6 節の 6-1・6-2 の直しは要らない（決まりをテストで固定するだけ）。
- そのほかの議題は 8.2 節の測りどおり（外形だけは areka のほかの pattern定義と同じ範囲で数え、SSP との違いを §8 に書く）。

## 9. 設計の段の調べと決め（2026-11-29）

- 調べの種類: 既存の仕組みの拡張（軽い調べ）。外部の依存は増えない（Web の調べはしていない）。使ったスキルの手引き: `kiro-spec-design` の `rules/design-principles.md`・`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`。
- 読んだコード: `pattern_word.rs`・`model.rs`・`decode.rs`（読み手）、`manifest.rs`・`table.rs`・`animated.rs`・`lib.rs`・`decode.rs`・`decode/sniff.rs`（焼く側）、`world.rs`・`atlas_bind.rs`・`film.rs`・`nesting.rs`・`pattern.rs`・`plan.rs`・`plan_always.rs`・`plan_extent.rs`・`plan_issues.rs`・`bind_steps.rs`（合成）、`table.rs`・`table_calls.rs`・`timeline.rs`・`looper.rs`・`looper_calls.rs`・`parts.rs`（seriko）、`shell_target.rs`・`presenter/timing.rs`（emo-present）。

### 9.1 確かめた事実（2 章に足すもの）

- `LoopFrame` はすでに `picture: Option<u32>` を持つ（動く絵の子のコマ・`surface_id: -1`）。ただし `timeline::stop_frame` は `act == Draw && surface_id < 0` で止めるので、絵を指すコマを `always` 以外の再生（`frame_at`）に通すと止まる。動く絵の子は `always_at` だけを通るので今は表に出ない。
- 欄（`PatternState`）の一番上と部品の欄は `PatternFrame`（サーフェスの番号）しか運べない。`Cell::Picture` は動く絵の子の欄だけで位置を持たない。`pattern_frame` の呼び手は 3 か所（`looper_calls.rs` の `put_visible`・`put_top_always`、`parts.rs` の `write`）。
- `check_calls`（8 語の検査）は、表のコマの添字を pattern定義の位置で引いて書き換える（純 `bind` の呼び出しの語を `Inert` にする）。コマの列を広げるのはこの検査の後でないと添字がずれる。`check_calls` の `_ if is_bind(a)` の腕は、`Import` の腕が無いと純 `bind` の中の `import` に「呼び出しと move は何もしない」の記録を出してしまう。
- 読み込みの入口の `shape_issues` は束縛の前の面の表（`probe`）で数えるので、束縛でしか分からない `import` の事実（焼けたか・動く絵か）は載せられない。束縛の後の事実を記録するのは seriko の表（動く絵の子の `FilmSkip` の前例）。
- 焼く側は動く GIF を見分けない（`sniff` は APNG・WebP だけ・GIF は WIC が 1 枚目を読む）。上限越え・読めないコマの動く絵は 1 枚へ縮めて焼き、記録はパスつきの `warn!` 1 行（element定義を名指ししない）。今の索引表からは「1 枚の絵」と「1 枚へ縮めた動く絵」を分けられない。
- `rest_pattern` を直に呼ぶのは `NestTable::from_world` の `always_rest` と `plan_always.rs` の `always_rest_target` の 2 か所。`import` を含む `always` では、書いたままの pattern定義から求めた経過 0 は誤る（例: `import`（待ち 0・コマの待ち 100…）の後に待ち 0 の `overlay` があると、今の規則は `overlay` を経過 0 にするが、展開した列では取り込んだ絵の 1 枚目）。
- emo-present の `presenter/timing.rs` は `Cell` を網羅で `match` する（perf の鍵）。
- C30 の同じウェーブの 2 本（`shiori4-api`・`compose-f16-precision`）は、上の触るファイルのどれにも触らない（ウェーブの表の約束 ⑴〜⑸）。

### 9.2 案の比べ（6.1 の 1・6・7 の答え）

| 案 | 形 | 良い所 | 悪い所 | 結論 |
|---|---|---|---|---|
| A 子を指すコマ | `import` の行を動く絵の子にし、子の時計で回す | element定義の動く絵と 1 つの形 | interval で始まり 1 回で終わる子の時計・親の再生との 2 つの時計の揃え・`PartKey` の鍵の拡張が要る | 採らない |
| B コマの列へ広げる（seriko だけ） | 再生表で `import` の行を絵のコマの列へ広げる | interval・`always`・回数を使わない・終わった後・同じ画像の別々の動きが今の仕組みのまま | 合成の経過 0・外形・オフラインの書き出しが seriko の表を見られない | 単独では足りない |
| C 束縛で解き、再生表で広げる | 合成の `ImportTable` が絵のコマの列の正本、seriko がそれを広げる | B の良い所に加え、合成（経過 0・外形）と seriko が同じ列を引く | 経過 0 の答えの規則が合成と seriko に 1 つずつ（`rest_index` と同じ前例・突き合わせのテスト） | **採る** |

### 9.3 決め

- **語**: `PatternWord::Import` を足すだけで、5 か所の辺の漏れと「描けない描画メソッド」の記録が 1 か所の正本で閉じる（6.1 の 2）。`Pattern` の形は変えない。
- **最後のコマを出しておく時間**（6.1 の 3・SSP の測り 8.1）: 最後のコマと同じ絵の印のコマを 1 枚足して animation の長さに入れる。`LoopTrigger`・`frame_at`・`always_at` は変えない。
- **欄**（6.1 の 6）: `Slot::Import(ImportFrame)` と `Cell::Imported` を足す。`PatternFrame` の形は変えない（サーフェスを指すコマと位置つきの絵のコマは別の欄の中身）。
- **束縛の表**（6.1 の 7）: `ImportTable` を `bind_atlas` の中で、子への分解の後・外形の前に 1 度だけ作る。経過 0 の答え（`ImportRest`）もそこで求めて持つ（合成のたびに並べ直さない）。
- **1 枚の絵と動く GIF**（6.1 の 8・要件 5.2・5.3・2.4）: 索引表に `StillOrigin`（`AnimatedGif`・`Reduced`）を足し、デコードの口に `probe_animated_gif` を足す。壊れたコマ・待ちの合計 0 は `film::check` を使い、element定義と同じく 1 枚目を 1 コマで描く。
- **外形**（6.1 の 9）: 今の pattern定義の母集合（`always`・`bind`）で、取り込んだ絵の原寸を X,Y に数える。
- **記録の場所**（6.1 の 10）: seriko の表を作るときに 1 件 1 行。
- **経過 0 の直し**（6.1 の 5）: 直さない（8.3 の決め）。待ち 0 のコマを飛ばすことを element定義と取り込んだ絵の両方のテストで固定する。
- **部品の組み直しの段**（6.2 の 7）: C 案は新しい時計を作らないので問いにならない。

### 9.4 合成の見方（design-synthesis）

- 一般化: 「絵を直接指すコマ」は動く絵の子と `import` の 2 つの使い手を持つ。`LoopFrame::picture` を両方が使い、`stop_frame` を「絵を指すコマは止めない」に直す。
- 作るか使うか: 動く絵の検査は `film::check`、焼く道・上限・重複排除は今の `bake`、時間の進みは今の animation の再生を使う。新しく作るのは束縛の表と展開の 2 つだけ。
- 削ったもの: 子の時計の拡張（A 案）・`PartKey` の鍵の拡張・`ComposeMethod` への `import` の追加・`Pattern` の形の変更・読み込みの入口の記録の変更。

### 9.5 危険と手当て

- `check_calls` の添字のずれ → 展開は検査の後に固定し、テストで純 `bind` の中の `import` を確かめる。
- 経過 0 の答えの規則が 2 つ → 合成の `ImportRest` と seriko の `always_visible(…, 0)` を同じ検体で突き合わせるテスト。
- `plan.rs`（882 行）・`looper.rs`（875 行）・`parts.rs`（847 行）が上限の近く → 足す腕は `plan_always.rs`・`table_import.rs` へ寄せ、呼び手は 1〜数行にする。`table.rs` は中のテストを先に兄弟へ出す。
- `import` を使わないシェルの画素 → 今の画素のテスト一式と、`import` の無い表で `ImportTable` が空であることのテスト。

### 9.6 時間の持ち主の比べ（設計の討議・2026-11-29）

動く絵は「部品の入れ子」の上に組んである（数の名の element＝入れ子の面、動く絵＝自動で定義される子 `PartKey::Film`・見えた時刻に生まれる部品の時計）。`import` にもこの子の道（A' 案: `import` の行が子を指し、鍵を（面, animation, pattern の書いた位置）へ広げ、`laps: None`、冒頭の待ちを子の列の先頭に置く）を使うかを、展開の道（C 案）と比べた。作業の量は比べの材料にしていない。

| 場面 | A' 子の時計 | C 展開した列（animation の時計） | 結論 |
|---|---|---|---|
| 番号の順に進む再生（`always`・抽選・`runonce`・`periodic`・`talk`・呼ばれた着せ替え） | 子の時刻は「親が始まった時刻＋前の行の待ちの和」で決まる。子の時計を足すと、親の始まり・抽選の始め直し・`-1`・`stop`・遅れた刻みの追いつき・終わった後に残すコマのどれでも、親に揃え続ける 2 つ目の正本になる | 時刻の正本は animation の時計 1 つ。`import` の行は親が見せるコマそのもの | **C**（子の時刻は親の経過から引き算で決まり、独立した状態ではない） |
| 止まった重ね（純 `bind` の着せ替え・有効でコマが無い間） | 親は時計を持たない。動くものに自分の時計を持たせる＝element定義の動く絵の子と同じ形 | 親に時計が無いので列を回す者がいない。着せ替えに時計を持たせて番号の順に進めると、全部の段を同時に重ねる着せ替えの意味が変わる | **A'**（取り込んだ絵の子） |

- `PartKey::Film` をそのまま使わない理由（どれも要件が求める違い）: 鍵が絵 1 つに 1 つ（3.10・3.11 は行ごと）・ファイルの回数を守る（3.4）・冒頭の待ちが無い（3.2）・終わりなしの時計は見えない間も残る（3.6 は見えた時刻から数え直す）。仕組み（`PartClocks`・`always` の門・`rebuild`・見える子の列・絵を指す欄・`BlitOp`）は同じものを使い、違いは鍵 `PartKey::Import(ImportKey)` と「その鍵の時計は見えなくなったら捨てる」だけに置く。
- 確かめたコード: `bind_steps.rs`（純 `bind` だけが手順を持ち全部の段を同時に積む・`BindSteps` は `EmoWorld::build` で `bind_atlas` より前に作る）、`plan.rs` の `push_bind_layer`・`push_direct`（有効でコマの無い着せ替えだけ手順を積む・コマが在れば置き換える）、`nesting.rs` の `visible_parts` の ②（`binds.contains(id) && frame_of(id).is_none()`）と `visible_films`、`parts.rs` の `rebuild`・`always_start`・`drop_transient_where`（回数つきと 3 語だけ捨てる・終わりなしは残す）・`drop_unseen_transient`・`moving_visible`、`parts_refresh.rs`（出来事の時刻で `rebuild` を通す）、`table.rs`（純 `bind` は `LoopTrigger::CallOnly`・動く絵の子の表は `PartKey::Film` の `always`）、`table_calls.rs` の `check_calls`（`_ if is_bind(a)` が呼び出しの語を働きのコマにする）。

### 9.7 設計の討議の決め（2026-11-29）

- 根拠は正典（ukadoc の `import` の項・PNG 第 3 版 11.3.6.2 節の fcTL・WebP の RIFF container の ANMF）と、動く絵を入れた動機から導くあるべき姿だけ。8 節の SSP の測りは §8 に違いを記す材料（8.5）。9.3 の「最後のコマを出しておく時間」の根拠は SSP の測りでなく、APNG の待ちが「そのコマを出しておく時間」であること。
- 着せ替えの中の `import`（要件 3.6）: 9.6 の A'。`BindStep::Import`・`NestTable::visible_imports`・`PartKey::Import`・子の欄・seriko の子の表（`row_frames` を展開と共有・周期 0 の行は作らない）。経過 0 の答えは「冒頭の待ちが 0 より大きければ何も描かない・0 なら待ちが 0 でない最初のコマ」。9.3 の「着せ替えの静的な手順には入れない」は改めた。
- 1 枚だけの絵（要件 5.2）: 1 コマで描き記録しない。`StillOrigin`・`NotAnimated`・atlas の `animated.rs` の変更は要らなくなり、動く GIF の事実（`is_animated_gif`）だけを残す（9.3 の「1 枚の絵と動く GIF」を改めた）。
- 混在と複数の `import`: 番号の順の 1 本の列のまま（SERIKO の pattern定義は行ごとの「出す前に待つ時間」を数えて進む列・`import` の欄 3 も同じ待ち・「並列で動作」はほかのアニメーション定義と並ぶことと読む）。
- `check_calls` の `Import` の腕は `_ if is_bind(a)` より前のまま。純 `bind` の中の `import` は呼ばれた再生で展開した列として描く。
- 要件の隙間: 着せ替え（止まった重ね）の中に `import` が 2 つ以上、または `import` とほかの行が在るときの進み方は、要件 5.4・5.5 と 3.6 を同時に満たせない。設計は「止まった重ねの中では各行が同時の段・`import` の行はそれぞれ見えた時刻から回る」で書き、要件への 1 文の追記を残る問いにした（design.md「決めたことと残る問い」）。

### 8.4 着せ替え（`bind`）の中の `import`（設計の討議の前の測り・2026-11-29）

- 検体 `g_bind`（`sakura.bindgroup0.default,1`）。面 0〜5 は `animation0.interval,bind`＋`animation0.pattern0,import,anim.png,100,8,0`、T＝0・50・150・250・350・1000。面 6 は対照で `bind`＋`overlay,104,0,8,0`。面 7 は `bind` に `overlay,104` と `import` を並べ、T＝250。
- 結果: 面 0〜5 は、どの T でも右半分が灰（取り込んだ絵は描かれない）。面 6 は黄（着せ替えそのものは効いている）。面 7 は黄だけ（`import` の行は重ならない）。記録は何も出ない。
- 読み: SSP は着せ替えの中の `import` を、着せ替えの絵としても動く絵としても描かない。正典は、着せ替えの中の `import` について何も書いていない。

### 8.5 測りの扱いの決め（設計の討議・2026-11-29）

- この節の SSP の測りは、areka の振る舞いを決める根拠にしない。根拠は正典（ukadoc の `import` の項と、APNG・WebP の形式の仕様）と、動く絵を入れた動機から導くあるべき姿だけとする。測りは、SSP との違いを `doc/COMPAT_ARCHITECTURE.md` §8 に記す材料として使う。
- これにより、8.2 節の含みのうち次の 2 つを改めた: 着せ替えの中の `import` は、着ている間、見えた時刻から終わりなく回す（SSP は描かない）。1 枚だけの絵は 1 コマで描き、記録しない（SSP は描かずに Error）。

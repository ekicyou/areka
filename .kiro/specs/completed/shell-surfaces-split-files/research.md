# ギャップ分析: shell-surfaces-split-files

- 測った時点: 2026-12-23・`main` の `23fc674` と同じコード（クラウドの Linux。コードを読んだだけで、組み立て・テスト・SSP の測りはしていない）
- 入力: `requirements.md`（未承認）・`brief.md`・`spec.json`・steering（`product.md`・`tech.md`・`structure.md`・`roadmap.md` の本 spec と文書だけのウェーブの節）
- この文書は選べる形と費用を並べる。決めは要件の話し合いと設計で行う

## 1. 要約

- 土台はそろっている。フォルダの一覧（`list_file_names`）、文字コードの判定（`charset::decode`）、ファイル名を渡せる記録の文言（`ShellIssue::message_in`）、登場順の畳み込み（`fold_shell_with`）は、そのまま使える。足りないのは「複数のファイルを 1 つの `Shell` にする読み手」「ファイルごとの `animation-sort`」「崩れにファイル名を結び付ける型」の 3 つ。
- まとめ方は 3 案ある。文面をつなぐ案は、要件 3.3・3.5・4.4・4.5 を満たせない。ファイルごとに字句へ分け、1 つの読み手に順に流す案が、番号のずらしも範囲の上限の持ち越しも要らず、いちばん小さい。
- 構造に触るのは要件 3.3・3.4（`animation-sort`）だけ。今はシェルに 1 つの値で、使う所は合成の 3 か所。面ごとの値にしても、`Surface` の型に欄を足さなければ本番のコードは 100 行ほどで済む見込み。
- 要件どうしの食い違いが 3 つ、決めの抜けが 7 つある（8 節）。このうち「名前が `surfaces.txt` のフォルダ」の扱いは、今ある 3 つのテストとぶつかる。
- 規模は M（3〜7 日・6〜9 タスク）、危うさは Medium。危うさの大半は SSP で未測定の 5 点にある。

## 2. 今のコード

### 2.1 読み込みの道

`crates/areka-emo-present/src/shell_target.rs` の `load_shell_target_with`（347 行）は、次の順に進む。

| 段 | 行 | 中身 | 本 spec との関わり |
|---|---|---|---|
| 一覧 | 353・858〜907 | フォルダ直下のファイルの名前を集める。フォルダとシンボリックリンクは `file_type().is_file()` で外れる（888 行）。並びは `read_dir` のまま | 名前はここに全部在る。走査を足さずに選べる |
| `surfaces.txt` を開く | 374〜389 | 一覧を見ずに直に開く。無ければ空の文面（377 行）、ほかの失敗は `error!` と `ShellLoadError::Read` | 複数のファイルに広げる所 |
| 読む | 390〜397 | `parse_all` | 読み手を変える所 |
| `alias.txt` | 398 | 別名を先頭へ差し込む | 分けたファイルを全部混ぜた後に呼べば要件 2.6 を満たす |
| 数字だけの欄 | 399〜400 | `resolve_digit_images` が `shell` と `issues` を書き換える | 要件 2.7 は、混ぜた後に呼べば満たす。`issues` の型が変わると直しが要る（4.3 節） |
| 面が無いか | 401〜411 | `shell.surfaces` が空で画像も無ければ `Empty` | 混ぜた後の `shell` を見るので、要件 1.7・4.6 はそのまま満たす |
| 組む | 437〜451 | `build_core` | 変えない |
| 記録 | 453〜532 | 崩れは `issue.message()`（454〜460 行）＝名前は `surfaces.txt` に決め打ち | ファイル名を渡す `message_in` に替える |

本番の呼び手は 3 つで、どれもこの道を通る: `crates/areka-runtime/src/assets.rs:396`（起動と切り替え）・`crates/areka-placement/src/measure.rs:502`（採寸・記録なし）・`crates/areka/src/offline_dump/mod.rs:191`（オフラインの書き出し）。`surfaces.txt` が在るかを前もって調べる本番の呼び手は見つからなかった。要件 2.8 は入口を直すだけで満たす。

### 2.2 順に左右される状態（読み手）

`crates/areka-parsers/src/shell/` の `parse_all`（`parse.rs:39`）が持つ状態を、1 つずつ追った。

| 状態 | 持つ所 | 順との関わり | 分けたファイルで要る扱い |
|---|---|---|---|
| 開いているブレス・見出し待ちの行 | `lexer.rs:62〜66` の `open`・`pending` | 閉じるまで次の行へ続く | ファイルごとに切る（要件 4.5） |
| 行の番号 | `lexer.rs:68〜69` | 文面の頭から数える | ファイルごとに 1 から（要件 4.4） |
| 範囲の幅の合計 | `decode.rs:49`・`725〜733` | 書いた順に足し、上限 8193（`model.rs:563`）を越えた記述子から捨てる | **ファイルをまたいで続ける**（要件 4.7）。箱の側は別の `Reading` で同じ数え方をする（`parse.rs:44`）ので、両方を続ける |
| 新旧の書式と版の宣言 | `legacy.rs:79〜84` の `FormatSeen`。`finish` は輪の後に 1 度（`parse.rs:71`・`legacy.rs:108`） | 最初に見た行・後の宣言が勝つ | ファイルごとに作り直す（要件 3.5） |
| `animation-sort`・`collision-sort` | `decode.rs:742〜758` が `Shell` の 1 つの欄へ上書き | 後の行が勝つ | ファイルごとに分ける（要件 3.3・5 節） |
| 定義の列 | `Shell.definitions`（`model.rs:31`）。中身は `surfaces`・`appends`・`aliases` の位置 | 登場順そのもの | ファイルの順に続ける |
| 箱・描けない行・カーソル | `parse.rs:45〜48` の 4 つの列 | 登場順 | ファイルの順に続ける |
| option の行の控え | `decode.rs:53`・`113〜135` | ブレスごとに空になる | 何もしない |

`charset` は `charset::decode`（`crates/areka-parsers/src/charset/decode.rs:25`）がバイト列ごとに頭を見て決める。ファイルごとに呼べば要件 3.1・3.2 を満たす。

### 2.3 順に左右される状態（畳み込み）

どれも `Shell.definitions` か箱の列の順だけで決まる。ファイルの順に並べれば、今の決めがそのまま効く。

| 要件 | 今の動き | 定義点 |
|---|---|---|
| 2.3 | element と collision は両方残す。animation は先の番号が勝つ | `crates/areka-emo-compose/src/fold.rs:267` の `add_lines` |
| 2.4 | 追記は、その時点で在る面と画像だけで在る面にだけ効く。無ければ `warn!` で飛ばし、後から足し直さない | `fold.rs:346〜392` |
| 2.4（箱の行） | 箱も同じ決め | `crates/areka-emo-compose/src/boxes.rs:215〜259` |
| 2.5 | 別名は後勝ち | `fold.rs:447` |
| 2.2（箱のブレス） | 同じ名前は後の物で丸ごと置き換え | `boxes.rs:350〜386` |
| 2.2（お座り位置） | 軸ごとに後の値が勝つ | `fold.rs:419〜429` |

写す行の数の上限（`MAX_COPIED_LINES`・`fold.rs:123`）は畳み込み 1 回に 1 つなので、既にシェル全体で 1 つである。

### 2.4 `animation-sort` を持つ所と使う所

- **持つ所**: `Shell.animation_sort`（`model.rs:27`）→ `ShellSettings.animation_sort`（`crates/areka-emo-compose/src/world.rs:57`・157 行で写す）→ `EmoWorld::animation_sort`（`world.rs:446`・引数なし）。
- **使う所は 3 つだけ**（全クレートを `animation_sort` で引いた）:
  - `plan.rs:345`: 合成の走査の頭で 1 度読み、`Walk.sort` として全部の段（`plan.rs:285`）へ同じ値を渡す。入れ子の部品の面も、表示中の面と同じ値を使う。
  - `plan_base.rs:112`: 土台の面を決める `root_base`。
  - `plan_issues.rs:50`: 知らない値を `ShapeIssue::UnknownAnimationSort { value }` にする。記録は `shell_target.rs:709〜712` の `warn!`（値だけで、ファイル名は無い）。
- 並べ替えの本体は `plan_order.rs:87〜101`。段の `level.sort` を見るので、段ごとに違う値を渡しても中は変わらない。
- seriko・当たり判定・配置には使う所が無い。
- `collision-sort` は `EmoWorld::collision_sort`（`world.rs:456`）まで運ぶが、読むのは同じファイルのテストだけ。

### 2.5 行数の上限と構造のテスト

- `crates/log-capture-kit/tests/file_length_guard_test.rs:90` が、`crates/**/*.rs` の 1,000 行越えを赤にする（例外の表は 1 件だけ・63〜69 行）。
- 今の行数: `shell_target.rs` 992・`decode.rs` 885・`model.rs` 860・`plan.rs` 707・`fold.rs` 659・`world.rs` 581・`parse.rs` 88。
- `shell_target.rs` に足せるのは 8 行まで。374〜397 行を兄弟のファイルへ移せば、呼び出しとモジュールの宣言を足しても減る。前例の `shell_target_alias_file.rs` は、テストの接続宣言も自分の末尾に置く（49〜51 行）ので、`shell_target.rs` の行を食わない。

### 2.6 検体

`vendors/sample_ghost/*.nar` の中身の一覧を調べた。`surfaces` で始まる名前は `surfaces.txt` だけで、リポジトリの固定物にも分けたファイルは無い。今あるテストの検体で、本 spec により読むファイルが増えるものは無い。

`2024_12_iyago` は `alias.txt` も持つ（`.kiro/specs/completed/ghost-alias-file/research.md` 2.1 節: `sakura.surface.alias` の `510,[500,…,504]`）。要件 2.6 の「両方が在る」形ではない（別名は `alias.txt` にだけ在る）ので、重なりの検体にはならない。

## 3. 要件と資産の対応

印: ✅ 今の形で満たす／**Missing** 作る／**Constraint** 今の形が縛る／**Unknown** SSP の測り待ち

| 要件 | 使える物 | 足りない物 |
|---|---|---|
| 1.1〜1.3 名前の判定 | `list_file_names` の一覧・`face_digits_of`（`image_name.rs:18`）の大小を分けない比べ方 | **Missing**: 名前を選ぶ純関数。**Constraint**: `surfaces.txt` という名前のフォルダ（8 節 1） |
| 1.4〜1.6 順 | − | **Missing**: 並べる純関数。**Unknown**: 仮の答え 1 |
| 1.7・4.6 | `shell_target.rs:401〜411` | ✅（記録の文言だけ合わなくなる。8 節 9） |
| 2.1〜2.6 | 2.3 節の表・`prepend_aliases`（`alias_file.rs:50`） | **Missing**: 読み手をファイルの順に続ける。**Unknown**: 仮の答え 2・4 |
| 2.7 | `resolve_digit_images` | ✅（`issues` の型の直しだけ） |
| 2.8 | 入口が 1 つ | ✅ |
| 2.9 | 分けたファイルが無ければ同じ道 | **Constraint**: 3.6 と食い違う（8 節 3） |
| 3.1・3.2 | `charset::decode` | ✅ |
| 3.3・3.4 | `plan_order.rs` は段ごとの値を受けられる | **Missing**: 面ごとの値（5 節）。**Unknown**: 仮の答え 3 |
| 3.5 | `FormatSeen` | **Missing**: ファイルごとに作り直す |
| 3.6 | `ShapeIssue::UnknownAnimationSort` | **Missing**: ファイル名 |
| 4.1・4.2・4.8 | `LoadRecords`・`alias.txt` の記録の形（`shell_target_alias_file.rs:22〜31`） | **Missing**: 記録 2 種。**Unknown**: 仮の答え 5 |
| 4.3 | `shell_target.rs:378〜388` | ✅ 直に開く形を残せば満たす |
| 4.4 | `message_in`（`model.rs:700`） | **Missing**: 崩れとファイル名の組 |
| 4.5 | − | **Missing**: ファイルごとの字句分け |
| 4.7 | `Reading.range_width` | **Missing**: ファイルをまたいで続ける |
| 5.1・5.2 | `TempPath`・`log_capture_kit::capture`・`alias.txt` のテスト（`shell_target_alias_file_tests.rs`） | **Constraint**: 「開けない」はフォルダでは作れない（8 節 8） |
| 5.3 | 完了 spec が使った `ssp.exe --offline-dump` の回し方（7 節） | **Unknown**: 測るのは PC |
| 6.1〜6.4 | 台帳の行は `assets.toml` の 6057・6942・6959・7887・8215 行、方針の文書は §8 | 実装の後に直す |

## 4. ファイルをまとめる形

### 4.1 三つの案

| | 案 A: 文面をつなぐ | 案 B: 別々に読み、型を足し合わせる | 案 C: 1 つの読み手に順に流す |
|---|---|---|---|
| 形 | 復号した文面をつないで `parse_all` へ | ファイルごとに `parse_all`、後で `Shell` を足す関数 | `parse_all` の中の状態を構造体に出し、`ファイル 1 つを読む` を繰り返す |
| 2.2〜2.5 | ✅ | ✅。`DefRef` の 4 種と `PointHost` の位置を全部ずらす必要がある | ✅。位置は `len()` から決まる（`decode.rs:255`・`650`・`791`）ので、ずらしが要らない |
| 3.3 `animation-sort` | ❌ 後の行が全部に効く | ✅ | ✅ |
| 3.5 版の判定 | ❌ 新旧のファイルが 1 つずつ在ると混在になる | ✅ | ✅ `FormatSeen` をファイルごとに作り直す |
| 4.4 名前と行 | ❌ 行が通し番号になる（表を持てば戻せる） | ✅ | ✅ |
| 4.5 閉じていないブレス | ❌ 次のファイルの行を飲み込み、次の `{` で前のブレスを**中身ごと残して**閉じる（`lexer.rs:76〜93`）。1 ファイルなら中身は捨てる（`lexer.rs:126〜131`） | ✅ | ✅ |
| 4.7 上限 | ✅ | ❌ のまま。`parse_all` に残りの幅を渡す口（画像と箱で 2 つ）が要る | ✅ `Reading` を続けて使う |
| 新しいコード | 小（ただし満たせない） | 80〜120 行（ずらし・上限の受け渡し） | 50〜80 行（`parse.rs` の中の組み替え） |
| 今のテスト | − | 影響なし | `parse_all(input)` を「1 ファイルだけ流す」入口として残せば影響なし |

案 A は要件を満たさない。残るのは B と C で、差は「位置のずらし」と「上限の受け渡し」が要るかどうかにある。B の利点は `parse_all` に触れないこと。将来 `Shell` に位置を持つ欄が増えるたび、ずらし漏れの穴が増える。

### 4.2 案 C の形（例）

```text
ShellReader { shell, reading, box_reading, boxes, undrawn, image_elements, cursor_braces }
  read_file(text)  … lex → 今の輪 → formats を締めて作り直す → そのファイルの崩れを取り出す
  finish()         … ShellText 相当を返す
parse_all(input) = 1 ファイルだけ流す
```

- `Reading` に「ファイルの切れ目」の処理が要る: `finish` で `formats` を締めた後に既定へ戻し、`range_width` は残す。`decode.rs` は 115 行の余裕がある。
- 置き場所は `parse.rs`（88 行）で足りる。

### 4.3 崩れとファイル名の結び付け

`resolve_digit_images` が `issues` を登場順に突き合わせ、書き換えと削除をする（`shell_target_digit_image.rs` の `retain_mut`）。このため、ファイルを読んだその場で崩れを記録する形は取れない。

| 案 | 形 | 費用 |
|---|---|---|
| ア | 崩れを `Vec<(ファイルの番号, ShellIssue)>` にする | `resolve_digit_images` の引数の型と 1 か所の分解。順はそのまま |
| イ | ファイルごとの `Vec<ShellIssue>` の列 | 突き合わせの表 `clips` を外に置いたまま、列を順に回す |
| ウ | `ShellIssue` の全部の種類に欄を足す | 14 種と `ShellIssue` を直に書くテストを全部直す。割に合わない |

アとイは同じくらい小さい。`ShellText.issues` の型を変えずに済むのは、複数ファイルの入口の戻り値だけにファイル名を持たせる形である。

### 4.4 読む所の置き場所

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| A: 既存に足す | `shell_target.rs` の 374〜397 行をその場で広げる | 新しいファイルが無い | 1,000 行を越える。取れない |
| B: 兄弟のファイルを新設 | `shell_target_surfaces_files.rs`（名前を選ぶ・並べる・開く・読む・読みの記録）。名前と並びは `&[String]` を受ける純関数にする | 上限に余裕ができる。一覧の並びを変えるテスト（要件 5.1）が fs なしで書ける | 呼び出しの引数と戻り値の型が 1 つ増える |
| C: 混ぜた形 | B に加え、`list_file_names`（850〜907 行）も兄弟へ移す | `shell_target.rs` が 80 行ほど減り、後の spec（`shell-tooltip`・`element-keyframe-image` ほか）も助かる | 本 spec の範囲より広い。移すだけの差分が増える |

`emo-present` は `windows` クレートを使うので、この層のテストは Windows でしか動かない。`areka-parsers` に寄せる物（ファイルをまたぐ読み・上限・版・`animation-sort` の印）と、`emo-present` に置く物（名前・並び・開く・記録）を分けておくと、実装のときに確かめやすい。

## 5. `animation-sort` をどこまで分けるか

### 5.1 持ち方の案

| | 案 S1: シェルに 1 つ | 案 S2: 定義の列に印を置く | 案 S3: `Shell` に「ファイルの設定の列」を足す | 案 S4: `Surface`・`SurfaceAppend` に欄を足す |
|---|---|---|---|---|
| 形 | 今のまま。勝つファイルを決める | `DefRef` に「ここから後の定義はこの順」の種類を足し、値が前と違うファイルの頭にだけ置く。最初のファイルの値は今の `Shell.animation_sort` に入れる。descript はファイルのどこにも書けるので、ファイルを読み終えてから頭の位置へ差し込む | `Shell.files` と、定義の範囲 | 面の定義 1 つずつが値を持つ |
| 要件 3.3・3.4 | ❌（直しが要る） | ✅ | ✅ | ✅ |
| 型の波及 | なし | `DefRef` は `#[non_exhaustive]`（`model.rs:47`）。受ける `fold.rs:101〜108` と `shell_target_digit_image.rs` は「ほか」の枝を持つので壊れない。ただし `DefRef` は `Copy` なので、原文を持つ `SortOrder::Other` は載せられない（昇順か降順かだけの値にする） | `Shell` を直に書くテストが 15 か所前後壊れる（`animation_sort: None` を書く所を数えた） | `Surface {` を含むファイルは 31（関数の戻り値の型も数えた上限）。`surfaces-basepos` の brief も「30 を超えるファイル」を避ける理由に挙げる |
| 1 ファイルのとき | 同じ | 印を置かないので `Shell` は今と 1 バイトも違わない | 既定値を入れる必要がある | 全部のテストの期待が動く |
| `alias.txt` の差し込み | − | 位置に頼らないので影響なし（`alias_file.rs:60` が列の頭へ差し込む） | 範囲をずらす必要がある | 影響なし |

### 5.2 使う側（S2〜S4 で共通）

1. 畳み込みで、面を**新しく作るとき**だけ今の値を控える。作る所は 2 か所（`fold.rs:238〜241` の波括弧・`fold.rs:366〜380` の画像だけの面への追記）。要件 3.4 は、2 つ目の所で控えるだけで満たす。
2. 控える先は、お座り位置と同じ形の「面の番号 → 値」の表（`world.rs:48` の `OsuwariPoints` が前例）。既定と違う面だけを載せれば、普通のシェルでは空のまま。`SurfaceMaster` に欄を足す形も取れる（直に書く所は `fold.rs` の 3 か所と `base_image.rs:75`）。
3. `EmoWorld::animation_sort` に面の番号を渡す版を足し、`plan.rs:285` の段と `plan_base.rs:112` で引く。合成のたびに段の数だけ表を引く。`crates/areka-emo-present/src/presenter/show_alloc_tests.rs` などの確保の数のテストがあるので、借りた値を返す今の形（`world.rs:444〜445`）を守る。

見込み: 本番のコードは S2 で 80〜100 行（parsers 30・compose 60）、触るファイルは 7 つ。S1 なら 10 行以下・1 ファイル。

### 5.3 SSP の答えが違ったときの直しやすさ

| SSP の実際 | S1 で作ってあった場合 | S2 で作ってあった場合 |
|---|---|---|
| 面を最初に定義したファイル（仮の答え 3） | 作り直し（parsers と compose の両方） | そのまま |
| その面に最後に触れたファイル | 作り直し | `add_lines` の前で値を上書きする 1〜2 行 |
| シェル全体で最後に読んだファイル | そのまま | 印を置くのをやめ、`Shell` の 1 つの欄へ書く。面ごとの表は消す |
| シェル全体で `surfaces.txt` か最初のファイル | 勝ち負けの 1 行 | 同上 |
| animation 1 つずつが、書いたファイルの設定に従う | 作り直し | 足りない。animation に値を持たせ、違うファイルの animation どうしの前後の決めも要る |

- 使う側（5.2 の 3）を面ごとに引く形にしておけば、どの面にどの値を当てるかは畳み込みの 2〜3 行に閉じる。
- 逆に、面ごとの値が要らないと分かった場合、S2 の 80〜100 行は無駄になる。文書だけのウェーブなので、**測ってから S1 か S2 を選べる**。要件 5.3 は測りを実装の前に置くので、設計には両方の形と分かれ目を書いておける。
- ウェーブの約束は「骨組みが変わる値なら、そこで止めて報告する」（`docs-only.md` の 2）と定める。最後の行の答え（animation 1 つずつ）だけが骨組みを変える。ほかの 4 つは設計の中の分かれで済む。

### 5.4 入れ子の面

今は表示中の面と部品の面が同じ値を使う（`plan.rs:262`・345）。面ごとの値にすると、`surfaces2.txt` の部品の面を `surfaces.txt` の面が置くとき、部品の中の並びが部品自身の値になるか、表示中の面の値になるかを決める必要がある。要件 3.3 の字面（「その設定を、そのファイルが最初に定義した面にだけ使う」）は前者と読めるが、明記は無い。どちらも `plan.rs:285` の 1 行の差で選べる。

## 6. 記録

- **崩れ**: `message_in(file)` が在る。`message()`（`model.rs:695`）は `surfaces.txt` の決め打ちで、テスト（`parse_tests.rs:203`）も使うので残せる。
- **知らない `animation-sort`**: 置き場所は 2 つ考えられる。⑴ `ShapeIssue` にファイル名を足す（面の表まで名前を運ぶ）。⑵ 読み手の `ShellIssue` に種類を足し、`plan_issues.rs:50` の分を消す（ファイル名は崩れと同じ道で付く）。⑵ は `config-parse-diagnostics` の残りの件「`collision-sort` の知らない値を誰も知らせない」（同 brief の 2026-10-23 の追記）と同じ所を触る。先に設計が `main` に入った方の決めに従う。S2 を選ぶなら、印が原文を持てないので ⑵ と組みになる。
- **ファイル名を持たない今の記録**: 二重定義（`fold.rs:282`・`303`・`328`）・無い面への追記（`fold.rs:384`）・箱（`shell_target.rs:746〜848`）・描けない行（499〜506 行）・カーソル・文字コードの警告（`charset/decode.rs:34`・`47`）。1 つのファイルに限れない（2 つのファイルの間の重なり）ものもある。SSP の記録は両方の位置を書く。要件 4.4 がここまで求めるのかは決めが要る（8 節 4）。
- 文字コードの警告は、採寸の読みでも出る（`charset::decode` は `LoadRecords` を知らない）。要件 4.8 は 4.1・4.2・4.4 だけを挙げるので食い違わないが、分けたファイルの数だけ増える。
- `alias.txt` の兄弟（`shell_target_alias_file.rs:36〜43`）に、重さを見て `error!`／`warn!` を出し分ける同じ輪が在る。3 か所目を作らずに共用できる。

## 7. SSP の測り（実装の前・PC）

- **回し方は前例がある**: `ssp.exe --option bootunlock,standalone,readonly --offline-dump "<検体>" --dump-output-dir … --dump-error-log … --dump-surface-list …`。検体はワークツリーの `target\` に置け、起動中の SSP に触れない。完了 `areka-P0-offline-surface-dump` の `research.md`（10.0 節）と、完了 `digit-element-surface-first` の測りが同じ形を使った。`ghost-alias-file` は「作った検体を SSP に置いては測らない」と決めたが、これは SSP のゴーストのフォルダへ置く話なので、この回し方とは食い違わない。
- **5 点を分ける検体の案**:

| # | 作る物 | 見る物 |
|---|---|---|
| 1 | `surfaces.txt`・`surfaces2.txt`・`surfaces10.txt`・`surfaces-a.txt`・`surfaces_a.txt`・`surfacesB.txt` が、同じ面の同じ animation 番号（`always`）を違う色の絵で書く | 先勝ちで残った色。1 本ずつ除いて繰り返すと全部の順が出る。二重定義の記録の「先に定義された位置」でも読める |
| 2 | 同じ面の element・collision・animation を 2 つのファイルに書く | 画素と二重定義の記録 |
| 3 | `surfaces.txt` は `descend`、`surfaces2.txt` は `ascend`。⑴ `surfaces.txt` だけの面 ⑵ `surfaces2.txt` だけの面 ⑶ `surfaces2.txt` が重なる `always` の animation を追記した面 ⑷ 逆向きに宣言した組 ⑸ `surfaces2.txt` の部品を `surfaces.txt` の面が置く | 重なりの上の色 |
| 4 | `surfaces.txt` の追記が、`surfaces2.txt` で初めて定義される面を指す | 画素と記録 |
| 5 | `surfaces2.txt` を共有なしで開いたまま回す | 終わり方と記録 |

- オフラインの書き出しは PNG なので、当たり判定の結果は見えない。当たり判定は記録の有無だけを見るか、`2024_12_iyago` を起こして確かめる。
- 大文字と小文字だけが違う名前は、普通の NTFS のフォルダには一緒に置けない。測る必要は無い。

## 8. 要件の見直しの候補

コードと突き合わせて見つけた食い違いと抜け。要件の話し合いの前に、1・2・3・7・9・10 を `requirements.md` に反映した。8 は設計で決める。4・5・6 と「控えのファイル」は議題にした。

1. **1.3 と 4.3 がぶつかる（名前が `surfaces.txt` のフォルダ）**: 1.3 は「名前が当てはまるフォルダを、分けたファイルとして読まない」、4.3 は「`surfaces.txt` が在るのに開けない」なら失敗とする。今は、`surfaces.txt` という名前のフォルダを「在るのに読めない」と見て `Read` を返し、3 つのテストが固定する（`shell_target_image_only_tests.rs:294`・`shell_target_load_tests.rs:305`・`shell_target_quiet_tests.rs:216`）。一覧から選ぶだけの形にすると、フォルダは一覧に載らず（`shell_target.rs:888`）、失敗しなくなる。直し方の候補: `surfaces.txt` だけは一覧に無くても直に開く。シンボリックリンクの `surfaces.txt`（今は読める）も、この形なら今のまま読める。
2. **2.2 と 4.5 が食い違う**: 2.2 は「1 つのファイルへ続けて書いたときと同じ結果」とし、除くのは Requirement 3 だけ。4.5 は閉じていないブレスをファイルの中に留める。続けて書いた場合は中身が残り（`lexer.rs:76〜93`）、4.5 では捨てる。2.2 の除く先に 4.4・4.5 を足せば済む。
3. **2.9 と 3.6 が食い違う**: 分けたファイルが無いシェルの記録は「今と同じ」とするが、`surfaces.txt` だけのシェルが知らない `animation-sort` を書いた場合、3.6 は今は無いファイル名を足すよう求める。2.9 に例外を書くか、3.6 を分けたファイルが在るときに限るか。
4. **4.4 の範囲が決まらない**: 「今の `surfaces.txt` で記録しているもの」に、二重定義・無い面への追記・箱・描けない行・カーソル・文字コードの警告が入るかが読み取れない（6 節）。今の文言に `surfaces.txt` の名前が入る崩れ（`ShellIssue` の 14 種）と 3.6 に限れば小さい。二重定義まで入れると、定義の 1 つずつに出どころを持たせる作りになり、規模が L に近付く。
5. **3.3 が入れ子の面に触れない**: 部品の面の並びが部品自身の値か、表示中の面の値か（5.4 節）。
6. **3.3 の結果、効かない設定が黙って残る**: 追記だけのファイル（`surfaces2.txt` のよくある形）に書いた `animation-sort` は、仮の答え 3 では何にも効かない。「足すファイルで設定を変えられる」と読んだ作者には見えない。記録を 1 行出すかの決めが要る。
7. **`collision-sort` の受け入れ基準が無い**: 範囲と 6.2 は `collision-sort` の「ファイルごとの扱い」を挙げるが、Requirement 3 に基準が無い。値を使う所が無い（2.4 節）ので振る舞いでは試せない。`Shell.collision_sort` に入れる値（最初のファイル・最後のファイル・ファイルごと）を決めるか、「値を使わないので扱いを定めない」と書く。
8. **5.1 の「開けない」の作り方**: `alias.txt` のテストは同じ名前のフォルダで「開けない」を作った（`shell_target_alias_file_tests.rs`）。分けたファイルは 1.3 でフォルダが外れるので使えない。Windows の `share_mode(0)` で掴む形（前例 `crates/areka-user-data/src/copy_tests.rs:57`）か、開く関数を渡す形になる。
9. **記録の文言が事実と合わなくなる**: 「surfaces.txt が面を定義しないので、面の画像だけで面を組んだ」（`shell_target.rs:522`）、「surfaces.txt が面を定義せず」（406 行）と、欄 `surfaces_txt` の `missing`／`empty`（375〜377 行）は、分けたファイルが在ると正しくない。要件に決めが無い。
10. **1.4 の順の細部**: ⑴ 大文字と小文字だけが違う 2 つの名前は、そろえると等しくなり、順が一覧の並びに戻る（1.6 に反する。Linux と、大文字と小文字を分ける設定の NTFS で起きる）。元の綴りで比べ直す一言が要る。⑵「英字」が ASCII だけか、`ä` や全角の英字も含むかが書いていない。

食い違いではないが、知っておくと選びやすい事:

- **控えのファイルも読む**: `surfaces - コピー.txt` は空白が `.` より前なので、1.4・1.5 の順では `surfaces.txt` より**先に**読まれ、animation は控えの側が勝つ。element は両方残って二重に描く。正典の字面どおり（SSP も同じ見込み）だが、今は無害な控えが見た目を変える。4.1 の記録が手がかりになる。
- **版の警告が増える**: 分けたファイルに descript が無く、`animation*` の行があると、宣言なし（0）と新しい書式の食い違いとして、ファイルごとに `VersionMismatch` の `warn!` が 1 件出る（`legacy.rs:125〜130`）。3.5 の字面どおり。
- **当たり判定の前後が SSP と逆になる**: areka は後に書いた当たり判定を手前に置く（`doc/compat-architecture.md:319` の【SSP と違う】）。分けたファイルの当たり判定は後に読むので、重なる所では areka は分けたファイルの名前、SSP は `surfaces.txt` の名前を返す見込み。5.4 の `頭` が `surfaces.txt` の当たり判定と重なる場合、証跡は重ならない点で取る。
- requirements.md が挙げる事実（読む所が 1 か所・各ファイルの行数・台帳の行・検体に分けたファイルが無いこと・正典の引用のうち `charset`・descript・`animation-sort`）は、コードと MCP で引き直して合っていた。

## 9. ほかの spec との重なり

どれも未着手（`spec.json` が無く brief だけ）。文書だけのウェーブでは重なりを止めないが、実装では同時に進められない。

| spec | 重なる所 | 要る申し合わせ |
|---|---|---|
| `config-parse-diagnostics` | `decode.rs`・`model.rs`・`parse.rs`・`shell_target.rs` | 「読めない行・読まなかったキー」もファイルごとの崩れの道に乗る。崩れとファイル名の組（4.3 節）と、sort の知らない値の置き場所（6 節）を、先に `main` に入った方が決める |
| `composite-shell` | 読み込みの入口・`model.rs` | 相手のフォルダの読みに、本 spec の「フォルダ 1 つを読んで `Shell` にする」関数をそのまま呼べる形が望ましい。相手の番号は振り直すので、面ごとの `animation-sort`（S2 の印）の引き継ぎも要る |
| `keyframe-definition` | `lexer.rs`・`decode.rs`・`model.rs`・`fold.rs` | 同名の後勝ちの順は Requirement 1 の順。読み手の構造体（4.2 節）に列が 1 つ増える |
| `seriko-script-triggers`・`shell-tooltip`・`surfaces-basepos`・`element-keyframe-image`・`puppet-shell` | `shell/` の読み手か `shell_target.rs` | 新しい転記の列は、`parse_all` の中の輪（案 C なら読み手の構造体）に足す。`shell_target.rs` の行数は本 spec が先なら余裕ができる |

`roadmap.md` の「分け合う所」に、本 spec と `config-parse-diagnostics` が分け合う崩れの型は載っていない（本 spec からは直せないので、次の棚卸へ渡す）。

## 10. 規模と危うさ

| 部分 | 規模 | 危うさ | 理由 |
|---|---|---|---|
| 名前・順・開く・記録（4.4 節 B） | S | Low | 一覧と `alias.txt` の前例がある。名前と順は純関数 |
| ファイルをまたぐ読み手（案 C） | S | Low | 88 行の `parse.rs` の組み替え。1 ファイルの入口は変わらない |
| 崩れとファイル名（4.3 節） | S | Low | 型の直しが 2 ファイルに閉じる |
| 面ごとの `animation-sort`（案 S2） | S〜M | Medium | 触るファイルが 7 つ。合成の毎回の道に入る。仮の答え 3 が未測定 |
| SSP の測りと実機 | S | Medium | PC が要る。前例の回し方で済む見込み |
| 全体 | **M**（3〜7 日） | **Medium** | 新しい技術は無い。未測定の 5 点のうち 3 番だけが構造に響く |

## 11. 設計へ渡す事

**有力な組み合わせ**（決めではない）: 読み手は案 C、読む所は 4.4 節の B、崩れは組にする（ア）、`animation-sort` は S2。測りで「シェル全体に 1 つ」と分かれば S1 に下げる。

**設計で決める事**:

1. まとめ方（案 B か C）と、複数ファイルの入口の戻り値の型。
2. `animation-sort` の持ち方（S1〜S4）と、測りの結果ごとの分かれ。入れ子の面の値。
3. 崩れとファイル名の組の形と、`resolve_digit_images` の引数。
4. 知らない `animation-sort` の記録の置き場所（`ShapeIssue` か `ShellIssue`）。
5. `surfaces.txt` を一覧から選ぶか、直に開くか（8 節 1）。
6. `collision-sort` に入れる値（8 節 7）。
7. `shell_target.rs` から移す範囲（374〜397 行だけか、`list_file_names` もか）。
8. 「開けない」テストの作り方（8 節 8）。
9. 画像だけで組んだときの文言と欄 `surfaces_txt`（8 節 9）。

**調べが残る事（Research Needed）**:

- 仮の答え 1〜5 の SSP の測り（7 節・PC）。
- `2024_12_iyago` の `surfaces3.txt` の中身と、3 つのファイルの `charset`・descript の有無（PC）。
- 表を引く回数が増えることによる合成の時間と確保の数（実装のとき、今ある確保の数のテストで見る）。

## 12. 設計の段の記録（2026-12-23）

- 種類: 今ある仕組みの拡張（軽い調べ）。外の調べは無し。正典は要件の段で引いた字面を使い、引き直していない。
- 使ったスキル: `kiro-spec-design`（設計の手順と関門）・`japanese-writing`（文章）・`kiro-wave` の `docs-only.md`（書いてよい範囲と、測れない値の扱い）。

### 12.1 コードを開いて確かめた事

- **Linux では、どのクレートのテストも組めない**。`cargo check -p areka-parsers` は通るが、`cargo test -p areka-parsers --lib` は開発用の依存 `sample-ghost-kit` → `areka-nar`（`share_mode`）で止まる。`areka-emo-compose`・`areka-emo-present` は `cargo check` も `areka-emo-atlas` で止まる。4.4 節の「Linux でも動く見込み」は外れたので消した。`areka-parsers` に寄せる理由は、Linux で動くことではなく、文面だけでテストが書けることに変わる。
- `SurfaceMaster {` を直に書く所は、`fold.rs` の 3 か所と `base_image.rs` の 1 か所だけで、テストには無い。合成の段 `Level` は `master` を既に借りている。
- `Level` の `sort` を読むのは `plan_order.rs` の 1 か所。`root_base`（`plan_base.rs`）も `master` を持つ `Level` を組む。
- `list_file_names` は `file_type().is_file()` で選ぶので、シンボリックリンクのファイルも一覧に載らない。
- `surfaces_txt` の欄を読むテストは `shell_target_image_only_tests.rs` と `shell_target_load_tests.rs` に在る。分けたファイルが無いときの記録を変えなければ通る。

### 12.2 まとめて考えた事（synthesis）

- **一般化**: `charset`・`version`・`animation-sort`・崩れの名前・閉じていないブレスは、どれも「ファイルの切れ目で何を締め、何を続けるか」の同じ問題になる。切れ目を `parse_files` の 1 か所に置き、下流へは `DefRef::NextFile` と `FileIssue` の番号だけを渡す。3.6 と 3.7 の名前も同じ番号から引く。
- **作るか使うか**: 名前の一覧・文字コードの判定・畳み込み・`message_in`・`LoadRecords`・`shape_issues` は今の物を使う。自然な順の比べ方（Windows の `StrCmpLogicalW`）は、仮の答え 1 が外れたときだけ考える。
- **減らした物**:
  - 読み手の構造体 `ShellReader`（4.2 節）は公開しない。関数 1 つで足りる。
  - `animation-sort` の表（5.2 節の 2）は作らず、`SurfaceMaster` の欄にする。合成のたびの表の引きが無くなり、部品の面は何もしなくても自分の値を読む。
  - 切れ目は「値が違うときだけ」ではなく、2 つ目以降の全部の頭に置く。3.7 がファイルの番号と「書いたかどうか」を要るため。
  - 「開けない」のテストに、開く関数の差し替え口を作らない。`areka-emo-present` のテストは Windows でしか動かないので、`share_mode(0)` をそのまま使える。
  - `list_file_names` は移さない（4.4 節の案 C を採らない）。374〜397 行を移すだけで行数は足りる。

### 12.3 11 節の「設計で決める事」への答え

| # | 答え |
|---|---|
| 1 | 案 C。戻り値は `ShellText<FileIssue>`（既定の型引数で今の `ShellText` を壊さない） |
| 2 | S2 と `SurfaceMaster` の欄。測りの結果ごとの分かれと小さい形は `design.md` の「測りと、外れたら直す所」。部品の面は自分の値 |
| 3 | `FileIssue { file, issue }`。`resolve_digit_images` は `&mut Vec<FileIssue>` を受ける |
| 4 | `ShellIssue`。`NextFile` が原文を持てない（`DefRef` は `Copy`）ことと、ファイル名が崩れと同じ道で付くことが理由 |
| 5 | 一覧から選び、`surfaces.txt` は一覧に無くても直に開く |
| 6 | 最後に書いた行の値（続けて書いたときと同じ） |
| 7 | 374〜397 行と `SURFACES_TXT` だけ |
| 8 | Windows の `share_mode(0)` |
| 9 | 分けたファイルが在るときだけ、文言を替えて欄 `files` を出す |

### 12.4 残る危うさ

- 仮の答え 3。面ごとの `animation-sort` を最後のタスクに置き、測りより先に作らない。
- 触るファイルは、テストを除いて 15（parsers 4・compose 8・present 3〔新しい 1 つを含む〕）。9 節の spec と実装の時期が重なると、`model.rs`・`parse.rs`・`shell_target.rs` でぶつかる。

## 13. 設計の検証の後に直した事（2026-12-23）

- 切れ目は `NextFile` を数える形をやめ、`DefRef::File { file, animation_order }` が番号を持つ形にした。測り 4 が「効く」だったときに追記を並べ直しても、番号がずれないため。12 節の `NextFile` はこの形に読み替える。
- 測りの検体に、`surfacesa.txt`・`surfaces.txt` に宣言の無い組・6 つの升の絵・片方だけの番号の行を足した。元の検体では見分けられない結果があったため（`design-validation.md`）。
- `Surfaces.txt` という綴りは、今と同じ `surfaces.txt` の名前で開いて記録する。

## 14. 実装の前の突き合わせ（2026-12-31・`main` の `69fb9a8e7`）

コードを読んだだけで、テストと SSP の測りはしていない。

- **添字はずれない**: `LentText` と `KeyframeText` は `Shell` の並びの添字を持つ。1 つの `Shell` と 1 つの `Reading` に続けて読むので、文面が増えても合う。`aim_boxes` の箱と見出しの突き合わせも、同じ順に並ぶので合う。
- **行の番号は取り違える**: キーフレームの行の身元は（シェル, 行の番号）で、比べる所は `SurfaceState.takers`・`Merged`・`KeyframeReading::finish` の 3 つ。ファイルの番号を足す。
- **借りた面の順**: 前の案（写した定義の前後に `DefRef::File` を差し込む）は採らない。今は、合成シェルが `surface` の見出しで面を丸ごと置き換えても、番号が借りた面なので相手の順で並ぶ。差し込む案では、置き換えた面を作るのが自前のファイルになり、分けたファイルの無いシェルの絵まで変わる。借り口の表に面ごとの順を足す形なら、相手のファイルが 1 つのときに表が空で、今と同じになる。
- **3.7 を自前の面に限る理由**: 合成シェルの順と相手の順が違うと、`surfaces.txt` だけのシェルにも新しい警告が出て、2.9 と食い違う。
- **上書きの見出しのファイル名**: `DefRef::File` でなく `LentTargets.file` から引く。測りの結果が「シェルに 1 つ」で切れ目を作らないときも、同じ形で使える。

## 15. SSP の測り（1・2・4・5）

2026-12-31 に `C:\wintools\ssp\ssp.exe`（ファイルの版 2.9.53.3000）で測った。`animation-sort`（3）は 16 節。

### 15.1 まとめ

| # | 仮の答え | SSP 2.9.53 | 判定 |
|---|---|---|---|
| 1 順 | 拡張子を含む名前の英字を大文字にそろえ、文字コードの順。`surfaces.txt` を特別扱いしない | `surfaces.txt` がいつも最初。残りは、数字の並びを数として比べる。`_` は英字より前 | **外れ** |
| 2 重なり | 1 つのファイルに順に書いたときと同じ | 2 つに分けても 1 つに続けて書いても、絵も記録の種類も同じ | 当たり |
| 2 のうち、同じ animation番号（要件 2.3） | 前のファイルの定義を使う | 後の `surface` ブレスに `interval` の行が在れば、**後の定義に丸ごと置き換わる**。`interval` の行が無いか、追記なら、前の定義のまま | **`interval` を書いた `surface` ブレスで外れ** |
| 4 後のファイルの面への追記 | 効かない | 効かない。記録も無い | 当たり |
| 5 開けない | 警告を残し、読めたファイルで続ける | 読み込みは失敗しない。ただし `surfaces.txt` のほかの 1 つが開けないと、**そのファイルと、順がそれより後の全部のファイルを読まない**。どれも記録に出ない | **外れ**（areka の扱いは変えない決め） |

### 15.2 回し方

- 始める前に、PowerShell の `Get-Process ssp` で SSP が動いていないことを確かめた。
- 引数は `--option bootunlock,standalone,readonly --offline-dump "<検体>" --dump-output-dir "<出力>" --dump-error-log "<出力>\log.csv" --dump-surface-list <番号>`。1 本ずつ順に回した。どれも 3 秒以内に自分で終わり、窓は出なかった。
- 検体・台本・出力は `target\split-files-survey\` に在る。台本は `survey.py`（検体作り・読み取り）・`dump.ps1`（SSP を回す）・`survey_more.py`（15.4〜15.7 の足した検体）で、結果は `result.txt` と `result_more.txt`。
- どの検体も 1 度の台本で 2 回ずつ回し、PNG のバイトと、時刻の欄を除いた記録の行が等しかった。台本そのものも 2 度回し、同じ結果になった。
- 絵は 1 色塗りの RGBA の PNG、シェルの descript に `seriko.use_self_alpha,1`。画素は y=4 で読んだ。土台は 48×8 の灰 `(128,128,128,255)`。以下の色は、赤 `(255,0,0,255)`・緑 `(0,255,0,255)`・青 `(0,0,255,255)`・黄 `(255,255,0,255)`・水色 `(0,255,255,255)`・赤紫 `(255,0,255,255)`・白 `(255,255,255,255)`・黒 `(0,0,0,255)`。
- `always` は時刻 0 では何も出ない（完了 `areka-P0-offline-surface-dump` の research.md 10.1）。待ち 100ms の `runonce`（黒を x40 に出す）を足し、書き出しの時点を 100ms へ進めた。黒が出ていれば時点が進んでいる。
- 記録には、使っていない絵の `Notice`（「どこからも使われていません。」）も出る。下の表では省く。

### 15.3 対照

| 対照 | 結果 | 確かめたこと |
|---|---|---|
| `p1_alone0`〜`6`: `surfaces.txt` だけのシェルで、7 色の `always` を 1 色ずつ | x2 が順に赤・緑・青・黄・水色・赤紫・白、x44 が黒。二重定義の記録なし | 100ms の時点で `always` が見える。色の読み違いが無い |
| `p2_first_only`: 前の定義だけ | 面 0・面 1 とも x2・x6 赤・x10 灰・x18 青・x26 灰。二重定義の記録なし | 前の行が、後の行の無いときには出る |
| `p2_swapped`: 15.4 の `p2_split` の 2 つのファイルの中身だけを入れ替える | 面 0 は x2・x6 赤・x10 灰・x18 青・x26 灰、面 1 は x2・x6 赤・x10 灰・x18 青・x26 黄・x44 黒。二重定義の記録の位置も入れ替わる（`surfaces2.txt` の行に「先に定義された位置」として `surfaces.txt` の行が付く） | 勝つのは中身でなく、後に読む `surfaces2.txt`。面 0 の x26 が灰なのは、`surfaces2.txt` に移った土台が後から重なるため（15.4 の element の重なり） |
| `q1_control`: 1 つのファイルに、7 枚の element をばらばらの順で書く | 升から読んだ順が、書いた順と一致 | 同じ番号の element は、後に書いた物が上に出る＝上に出た絵が後に読んだファイル |
| `q2_always_alternates`: 1 つのアニメーションに赤 10ms・緑 10ms の 2 コマ。時点は 105〜175ms を 10ms ごと | 緑・赤が交互に出る | 2 つの定義の `pattern` がつながった場合は、時点を変えると赤が見えるはず |

### 15.4 重なり（2）

前に読むのは `surfaces.txt`、後に読むのは `surfaces2.txt`（順は 15.5）。

| 検体 | 書いたもの | 画素 | 記録（本文） |
|---|---|---|---|
| `p2_split` 面 0 element | 前: 土台・`element1` 赤 x0・`element2` 青 x16。後: `element1` 緑 x4・`element3` 黄 x24 | x2 赤・x6 緑・x10 緑・x18 青・x26 黄 | Warning `[SERIKO] shell\master\surfaces2.txt:Line=9:Surface=0/Element=1 二重定義されています。 (shell\master\surfaces.txt:Line=10)` |
| `p2_split` 面 1 animation（`always`） | 前: `animation0` 赤 x0・`animation1` 青 x16。後: `animation0` 緑 x4・`animation2` 黄 x24 | x2 **灰**・x6 緑・x10 緑・x18 青・x26 黄・x44 黒 | Error `[SERIKO] shell\master\surfaces2.txt:Line=14:Surface=1/Animation=0 二重定義されています。 (shell\master\surfaces.txt:Line=16)` |
| `p2_split` 面 2 collision | 前: `collision0`・`1`。後: `collision0`（位置違い）・`2` | 絵には出ない | Warning `[SERIKO] shell\master\surfaces2.txt:Line=23:Surface=2/Collision=0 二重定義されています。 (shell\master\surfaces.txt:Line=26)`。片方だけの `1`・`2` には記録なし |
| `p2_joined` | 上の 2 つを `surfaces.txt` に続けて書く | 3 面とも `p2_split` と同じ | 同じ 3 行（どちらの位置も `surfaces.txt`） |
| `q2_always_split`・`q2_always_joined` | 前: `animation0` 赤 x0。後: `animation0` 緑 x8。待ちはどちらも 10ms。時点は 105〜175ms を 10ms ごとの 8 面 | 8 面とも x2 灰・x10 緑（分けても続けても） | 各面に Error の二重定義 |

`always` の結果は、2.9.29 の測りの読み（`doc/compat-architecture.md` 301 行目の「先勝ち」）と違う。そこで、残った `pattern` が全部いっしょに見える `bind`（既定で着る）で、`interval` の行の有無と、ブレスの種類を分けた。前の定義はどれも `surfaces.txt`、後の定義は `surfaces2.txt` に在る。緑は後の定義の行。

| 後に書いたもの | 後が `surface` ブレス | 後が `surface.append` ブレス |
|---|---|---|
| `interval` ＋ `pattern0` 緑（前は `interval` ＋ `pattern0` 赤） | 面 11: x2 灰・x10 緑＝**後に置き換わる**・Error | 面 21: x2 赤・x10 灰＝前のまま・Error |
| `interval` ＋ `pattern1` 緑（前は同上） | 面 12: x2 灰・x10 緑＝**後に置き換わる**・Error | 面 22: x2 赤・x10 灰＝前のまま・Error |
| `pattern2` 緑だけ（前は `interval` ＋ `pattern0` 赤 ＋ `pattern1` 青） | 面 13: x2 赤・x10 灰・x18 青＝前のまま・記録なし | 面 23: 同じ |
| `pattern0` 緑だけ（前は `interval` ＋ `pattern0` 赤） | 面 14: x2 赤・x10 灰＝前のまま・記録なし | 面 24: 同じ |

- Error の行の例: `[SERIKO] shell\master\surfaces2.txt:Line=9:Surface=11/Animation=1 二重定義されています。 (shell\master\surfaces.txt:Line=10)`
- 全部を `surfaces.txt` に続けて書いた `q2_bind_joined` も、8 面の画素と、記録の種類・面・番号が同じ。前の定義だけの `q2_bind_first` は、8 面とも緑が出ない。
- **読み**: ファイルを分けたことによる違いは無い（仮の答え 2 の本体は当たり）。違うのは、1 つのファイルの中にも在る決めの方である。2.9.29 の測り（完了 `audit-emo-compose` の research.md 12 節）は、`interval` の行を書き直した形を**追記でしか測っていない**（形 3）。`surface` ブレスで測った形 6 は `pattern` だけで、上の表の面 13 と合う。2 つの測りの値は食い違わず、「`surface` ブレスも先勝ち」という読みが広すぎた。2.9.29 の実物では回していないので、版による違いではないとまでは言えない。

**測りの途中で見つけた事（element の重なり）**: SSP は element を番号の順でなく、書いた順（読んだ順）に重ねる。areka は番号の昇順に並べ替える（`crates/areka-emo-compose/src/fold.rs` の `sort_by_key(|e| e.layer)`）。`q2_element` の結果は次のとおり。

| 面 | 書いた順 | 画素 | 番号の順なら |
|---|---|---|---|
| 2 | `element1` 緑 x4・`element3` 黄 x24・`element0` 土台（1 つのブレス） | x6・x10・x26 とも灰（土台が上） | 緑・緑・黄 |
| 3 | 土台・`element3` 黄 x0・`element1` 赤 x4（1 つのブレス） | x2 黄・x6 赤・x10 赤 | x6 は黄 |
| 0 | `surfaces.txt` に `element1` 緑 x4・`element3` 黄 x24、`surfaces2.txt` に土台・`element1` 赤 x0 | x2・x6 赤・x10・x26 灰 | x10 緑・x26 黄 |
| 1・4 | 面 0 と同じ行を 1 つのファイルに書く（後が `surface`／`surface.append`） | 面 0 と同じ | 同上 |

これも 1 つのファイルの中と同じ動きなので、仮の答え 2 は変わらない。後のファイルが小さい番号の element を足すシェルでは、areka と SSP の絵が違う。

### 15.5 順（1）

同じファイルの組で後の `surface` ブレスが勝つと分かったので、色は「残った色＝最後に読んだファイル」と読んだ。ファイルは、名前の順でない順（`surfacesa.txt`・`surfacesB.txt`・`surfaces_a.txt`・`surfaces.txt`・`surfaces-a.txt`・`surfaces2.txt`・`surfaces10.txt`）に作った。

| 検体 | 見たもの | 結果 |
|---|---|---|
| `p1_order` 面 0 | 7 つのファイルが同じ `animation0`（`always`）を違う色で書く | 白 `(255,255,255,255)`＝`surfacesB.txt` が最後 |
| `p1_order` 面 20〜40 | 21 組それぞれを、その 2 つのファイルだけが書く | 21 組の勝ち負けが下の 1 つの並びに収まる |
| `p1_drop0`〜`6` | 残った色のファイルを除いて繰り返す | 白 → 赤紫（`surfacesa.txt`）→ 水色（`surfaces_a.txt`）→ 青（`surfaces10.txt`）→ 緑（`surfaces2.txt`）→ 黄（`surfaces-a.txt`）→ 赤（`surfaces.txt`） |
| `q1_seven` | 同じ `element1` を 7 つのファイルが書く。1 組に 1 列の升を割り当てる（時刻に頼らない） | 同じ並び |
| `q1_seven` の記録 | 二重定義の行の「先に定義された位置」 | 下の 6 行がつながって、同じ並び |

**7 つの順（先に読む方から）**: `surfaces.txt` → `surfaces-a.txt` → `surfaces2.txt` → `surfaces10.txt` → `surfaces_a.txt` → `surfacesa.txt` → `surfacesB.txt`

```text
Error [SERIKO] shell\master\surfaces-a.txt:Line=10:Surface=0/Animation=0 二重定義されています。 (shell\master\surfaces.txt:Line=10)
Error [SERIKO] shell\master\surfaces2.txt:Line=10:Surface=0/Animation=0 二重定義されています。 (shell\master\surfaces-a.txt:Line=10)
Error [SERIKO] shell\master\surfaces10.txt:Line=10:Surface=0/Animation=0 二重定義されています。 (shell\master\surfaces2.txt:Line=10)
Error [SERIKO] shell\master\surfaces_a.txt:Line=10:Surface=0/Animation=0 二重定義されています。 (shell\master\surfaces10.txt:Line=10)
Error [SERIKO] shell\master\surfacesa.txt:Line=10:Surface=0/Animation=0 二重定義されています。 (shell\master\surfaces_a.txt:Line=10)
Error [SERIKO] shell\master\surfacesB.txt:Line=10:Surface=0/Animation=0 二重定義されています。 (shell\master\surfacesa.txt:Line=10)
```

比べ方の決まりを絞るため、22 個の名前を 1 つのシェルに置いた（`q1_more`）。231 組の升も、記録のつながりも、次の 1 つの並びになった。

```text
surfaces.txt < surfaces .5.txt < surfaces!.txt < surfaces-a.txt < surfaces2-a.txt < surfaces2.5.txt < surfaces02.txt < surfaces2.txt
 < surfaces2a.txt < surfaces10.txt < surfaces^.txt < surfaces_a.txt < surfacesa.txt < surfacesa2.txt < surfacesA5.txt < surfacesa10.txt
 < surfacesB.txt < SURFACESc.TXT < surfacesz.txt < surfaces~.txt < surfaces一.txt < surfaces亜.txt
```

この並びに合う決まり:

1. `surfaces.txt` はいつも最初。空白・`!`・`-` は `.` より文字コードが小さいのに、`surfaces.txt` の後に来る。
2. 残りは、拡張子を含む名前で比べる。`surfaces2-a.txt` が `surfaces2.txt` より前なのは、`-` が `.` より小さいため。拡張子を除いて比べるなら逆になる。
3. 数字の並びは、名前のどこに在っても数として比べる（`2` < `10`、`a2` < `A5` < `a10`）。数が等しければ先へ進み、最後まで等しいときは `02` が `2` より前（`surfaces2.5.txt` < `surfaces02.txt` < `surfaces2.txt`）。
4. 英字の大小を区別しない。小文字にそろえた文字コードの順で、`^`・`_` は英字より前、`~` は後。大文字にそろえるなら `_` は `B` より後になる。
5. ASCII の外は、測った 2 字（一 U+4E00・亜 U+4E9C）が Unicode の番号の順。Shift_JIS の順なら逆になる。

Windows の `StrCmpLogicalW`（エクスプローラーの並び）・`lstrcmpiW`・大文字にそろえた文字コードの順のどれとも、7 つの順が合わない（同じ PC で並べて確かめた）。NTFS の一覧の順とも、作った順とも違うので、SSP が自分で並べ替えている。

測っていない事: `Surfaces.txt` のように大小だけが違う綴りが「いつも最初」に入るか・とても長い数字・`surfaces` の直後の数字に `0` が 2 つ以上付いた名前どうし・ASCII の外の英字の大小。

### 15.6 後のファイルの面への追記（4）

| 面 | 書いたもの | 画素（`p4_split`） | 読み |
|---|---|---|---|
| 200 | `surfaces.txt` の `surface.append200`（`element1` 赤 x0・`always` 緑 x8・`runonce` 黒 x40）、`surfaces2.txt` の `surface200`（土台だけ）。画像 `surface200.png` は置かない | x2・x10・x36・x44 とも灰 | **効かない** |
| 201（対照） | `surfaces.txt` の `surface201`、`surfaces2.txt` の `surface.append201`（同じ 3 行） | x2 赤・x10 緑・x36 灰・x44 黒 | 前のファイルの面には効く |
| 202（対照） | `surfaces.txt` の中で `surface.append202` の後に `surface202` | x2・x10・x36・x44 とも灰 | 1 つのファイルの中でも効かない |

全部を `surfaces.txt` に続けて書いた `p4_joined` も、3 面とも同じ画素になった。効かなかった追記についての記録は、どちらにも無い。

### 15.7 開けないファイル（5）

`[IO.File]::Open(path, 'Open', 'Read', 'None')` で 1 つのファイルを掴んで回し、終わったら放した。掴んでいる間に、同じファイルをもう 1 度開こうとして失敗することも、毎回確かめた。

検体 `q5` は 5 つのファイルが面 0 に違う場所の element を 1 つずつ書く: `surfaces.txt` 土台と赤 x0・`surfaces-a.txt` 緑 x8・`surfaces2.txt` 青 x16・`surfaces10.txt` 黄 x24・`surfacesB.txt` 水色 x32。`surface0.png` は白。

| 掴んだファイル | x2 | x10 | x18 | x26 | x34 | x44 | 終了コード | 記録 |
|---|---|---|---|---|---|---|---|---|
| なし（対照） | 赤 | 緑 | 青 | 黄 | 水色 | 灰 | 0 | なし |
| `surfaces.txt` | 白 | 緑 | 青 | 黄 | 水色 | 白 | 1 | Warning `[SERIKO] shell\master\surfaces-a.txt:Line=7:Surface=0/Element=0 この記述は互換性に問題があります。` |
| `surfaces-a.txt` | 赤 | 灰 | 灰 | 灰 | 灰 | 灰 | 0 | なし |
| `surfaces2.txt` | 赤 | 緑 | 灰 | 灰 | 灰 | 灰 | 0 | なし |
| `surfacesB.txt` | 赤 | 緑 | 青 | 黄 | 灰 | 灰 | 0 | なし |

- **読み**: `surfaces.txt` のほかのファイルが開けないと、SSP はそこで読むのをやめ、前に読めた分だけでシェルを組む。`surfaces.txt` が開けないときだけは、残りを全部読む。どちらも、開けなかったことを記録しない。1 行目の Warning は、`surfaces.txt` の土台が無くなり、面 0 の定義に `element0` が無いために出たと読んだ（この行だけを切り分けてはいない）。
- 別の検体 `p5_hold`（`surfaces2.txt` を掴む）でも、後の `surfaces3.txt` の青が消え（x18 灰）、`surfaces2.txt` にだけ在る面 300 は `[DUMP] surface300 存在していません。` になった。`surfaces2.txt` を置かない `p5_absent` では x18 が青なので、「無い」と「開けない」で動きが違う。
- 測ったのは、ほかのプロセスが掴んでいる場合だけ。読む権限が無い場合は測っていない。

### 15.8 設計の表との対応

| # | 当てはまる行 | 直す所 |
|---|---|---|
| 1 | 「数字を数として比べる・別の文字の順」と「`surfaces.txt` がいつも最初」の**両方** | `select_surfaces_files` の鍵。要件 1.4・1.5（どちらの例も逆になる） |
| 2 | 分け方については「仮の答えのとおり」。同じ animation番号については「後のファイルの animation が勝つ」に近いが、`interval` の行を書いた `surface` ブレスだけで、1 つのファイルの中でも同じ。このため、その行に書いた「違うファイルのときだけ分ける」直し方は合わない | 1 つのファイルの中の決め（`fold.rs` の `add_lines`・`doc/compat-architecture.md` 301 行目）を変えるかどうかの決めが要る。要件 2.3 の最後の一文も同じ |
| 4 | 「効かない」 | なし |
| 5 | 「読めた分で続ける」に近いが、後のファイルも読まない点が表に無い | コードはなし。areka は残りを読み続けるので、§8 に SSP と違う点として書く |

## 16. SSP の測り（3: `animation-sort` の効く範囲）

2026-12-31 に、15 節と同じ SSP 2.9.53.3000・同じ引数・同じ始める前の確かめで測った。

### 16.1 まとめ

`animation-sort` は**シェルに 1 つ**で、**読む順で最後に `animation-sort` を書いたファイルの値**が、全部の面に効く。書いていないファイルは値を変えない。仮の答え 3（面を最初に定義したファイルの設定に従う）は**外れ**。測る前の設計の結果の表（今は結果の分だけに縮めた）では、「シェルに 1 つ」の行と、「小さい形」の表の「最後に書いたファイル」の行に当たる。このため、5 節の面ごとの持ち方と、14 節の借りた面の順の表・`DefRef::File` は作らない。

### 16.2 回し方

- 台本は `target\split-files-survey\survey_sort.py`、結果は `result_sort.txt`。19 個の検体を 2 回ずつ回し、PNG のバイトと、時刻の欄を除いた記録の行が全部等しかった。どれも自分で終わり、窓は出なかった。
- 絵は 56×8。左の 48 画素を 8 画素ずつの 6 つの升に分け、4 枚の絵（1 赤・2 緑・3 青・4 黄）は、自分が入る組（1-2・1-3・1-4・2-3・2-4・3-4）の升だけを塗る。升ごとに上の 1 枚が読めるので、4 枚の並びの全部が決まる。以下、`1<2<3<4` は 4 が一番上で `descend`、`4<3<2<1` は 1 が一番上で `ascend`。
- `animation1`〜`4` を `overlay` で重ねる。同じ組み立てを `always`（面 10〜18）と、既定で着る `bind`（面 20〜28。着せ替えのカテゴリは番号ごとに別にする。同じカテゴリでは 1 つしか着ない）の 2 通りで書いた。
- どの面にも、書き出しの時点を 100ms へ進める `runonce`（`animation90`）を足した。その絵は升の外の x48 に黒で出るので、升を隠さない。全部の面で x48 が黒だった。
- 各ファイルの頭に `charset,UTF-8` と、`version,1` の descript ブレスを書き、`animation-sort` はそのブレスの中に書いた。

| 面 | 中身 |
|---|---|
| A | `surfaces.txt` だけが 1〜4 を書く |
| B | `surfaces2.txt` だけが 1〜4 を書く。土台は水色 |
| C | `surfaces.txt` が 1・3、`surfaces2.txt` の `surface.append` が 2・4 |
| D | `surfaces.txt` の面が、pattern定義（`overlay`）で面 B を部品として置く |
| E | 画像（`surface14.png`・`surface24.png`）だけで在る面へ、`surfaces2.txt` の `surface.append` が 1〜4 |
| F（足した分） | `surfaces.txt` が 1・3、`surfaces2.txt` の同じ番号の `surface` ブレスが 2・4 |
| G（足した分） | `surfaces.txt` が 1〜4、`surfaces2.txt` の追記は当たり判定だけ |
| H（足した分） | `surfaces.txt` の面が、`base` で面 B に置き換わる |
| I（足した分） | `surfaces2.txt` の面が、面 B を部品として置く。時点は 600ms |

### 16.3 対照

| 対照 | A・B・C・E・F・G（`always` と `bind`）、D・H・I（`bind`） | 確かめたこと |
|---|---|---|
| 全部を `surfaces.txt` に書き、`descend`／`ascend`／宣言なし | 全部 `1<2<3<4`／`4<3<2<1`／`1<2<3<4` | 升の読み方と、既定が `descend` であること。1 つのファイルの中の追記・画像だけの面・部品の面でも、宣言の値が効く |
| 全部を `surfaces2.txt` に書き（`surfaces.txt` は無い）、`descend`／`ascend`／宣言なし | 同じ | `surfaces2.txt` の descript ブレスも読まれる |
| `surfaces.txt` の中で `ascend` の次の行に `descend` | 全部 `1<2<3<4` | 1 つのファイルの中では最後の行が勝つ |

**部品の面のアニメーション**: 部品 B の中の `bind` は見え、B の並びが読めた。部品 B の中の `always` は見えない（D・H は 100ms、I は 600ms の時点で、6 つの升とも B の土台の水色 `(0,255,255,255)`）。このため D・H・I の答えは `bind` だけから読んだ。

### 16.4 結果

`always` の A・B・C・E・F・G と、`bind` の A〜I（15 面）は、どの検体でも 15 面とも同じ並びになった。面による違いは 1 つも無い。

| `surfaces.txt` | `surfaces2.txt` | A | B | C | D（`bind`） | E |
|---|---|---|---|---|---|---|
| `descend` | `ascend` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` |
| `ascend` | `descend` | `1<2<3<4` | `1<2<3<4` | `1<2<3<4` | `1<2<3<4` | `1<2<3<4` |
| `ascend` | なし | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` |
| なし | `ascend` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` | `4<3<2<1` |

3 つのファイルと、知らない値・空の値も足した。3 つ目の `surfaces10.txt` は宣言だけを書き、面を書かない。

| `surfaces.txt` | `surfaces2.txt` | `surfaces10.txt` | 15 面の並び |
|---|---|---|---|
| `descend` | `ascend` | なし | `4<3<2<1` |
| `ascend` | `descend` | なし | `1<2<3<4` |
| `ascend` | `descend` | `ascend` | `4<3<2<1` |
| `descend` | `ascend` | `descend` | `1<2<3<4` |
| `ascend` | `sideways`（知らない値） | − | `1<2<3<4` |
| `ascend` | `animation-sort,`（空） | − | `1<2<3<4` |
| `sideways` | − | − | `1<2<3<4` |
| `ascend` の次の行に `sideways` | − | − | `1<2<3<4` |

`animation-sort` についての記録は、知らない値も、使われなかった値も、どの検体にも無い。

### 16.5 読み

- アニメーション 1 つずつが書いたファイルに従う結果ではない（C も F も、2 つのファイルのアニメーションが 1 つの順に並ぶ）。
- 勝つのは最後に**書いた**ファイル。`ascend`／なし の組で `ascend` のまま残るので、最後に読んだファイルの値に戻るのではない。`surfaces10.txt` のように面を書かないファイルの宣言も効く。
- 知らない値と空の値は、`descend` を書いたのと同じ働きをする（前のファイルの `ascend` を打ち消す）。
- 正典の「それぞれのファイルで異なる設定が可能」は、`animation-sort` では SSP の動きと合わない。
- 今の areka の読み手（`decode_sort_key`）は、書いた行が `Shell.animation_sort` を上書きし、空の値は `None`（既定）に戻す。1 つの `Shell` へ続けて読めば、そのまま SSP と同じ結果になる。

測っていない事: 部品の面の中の `always` を SSP がいつ動かすか（上の時点では見えなかった）。トップレベルに書いた `animation-sort`（ブレスの中だけを測った）。

## 17. 実機の確かめ: `2024_12_iyago` の頭（2027-01-01・`5c78cd65f`）

`surfaces2.txt` だけに書かれた当たり判定 `頭` を、実機の areka が返した。走りは 1 回で、検体は `target\iyago-run\root\ghost\2024_12_iyago` へ写した（リポジトリには入れていない）。実行ファイルは `b80c72b77` のビルド。`5c78cd65f` との違いは文書だけ。

### 17.1 3 つのファイル（シェル `master`）

| ファイル | 文字コード | descript ブレス | 中身の要点 |
|---|---|---|---|
| `surfaces.txt` | `charset,Shift_JIS`（CP932 で読める） | 在る（`version,1`） | 面の定義。`sakura.cursor` が `頭` の名前を挙げるが、当たり判定は 1 つも無い |
| `surfaces2.txt` | 同じ | 在る（`version,1`） | `surface.append0-9,11-25` に `collisionex2,頭,polygon,28,17,5,51,7,81,147,48,129,10,72,2`。ほかは面ごとの追記 |
| `surfaces3.txt` | 同じ | 在る（`version,1`） | 会話で動く口のアニメーション（10〜13）を、面 0–9・11–25・500–504 へ追記する。当たり判定は無い |

### 17.2 読んだ順の記録

`INFO` の行に 3 つのファイルが並んだ。

```
shell: 分けた surfaces のファイルを含めて、この順に読んだ … files=["surfaces.txt", "surfaces2.txt", "surfaces3.txt"]
```

### 17.3 `頭` の証跡

台本で面 4 を保ち、その間にカーソルを動かした。面 4 は `surfaces.txt` では `surface0.png` を 1 枚重ねるだけで、当たり判定を持たない。`頭` が返れば、`surfaces2.txt` の追記から来たと分かる。

| 面 4 の座標 | 多角形の | 操作 | MCP `wait_user_response` の答え |
|---|---|---|---|
| (70,40) | 中 | 移動 | `region="頭"` |
| (60,35) | 中 | 移動 | `region="頭"` |
| (70,40) | 中 | 移動と左クリック | どちらも `region="頭"` |
| (200,240) | 外 | 移動 | `region=none` |
| (210,245) | 外 | 移動 | `region=none` |

- 表示のログでは、面 4 は 21:34:20.231 から 21:34:40.286（UTC）まで続いた。上の答えは 21:34:29〜21:34:35 で、すべてその間に在る。
- `頭` の上では、カーソルが `surfaces.txt` の `sakura.cursor` が決める手の形（`Hand`）になった。別のファイルの当たり判定の名前とカーソルの指定が、1 つのシェルの中でつながっている。
- areka は閉じる要求で終わった（終了コード 0）。

### 17.4 確かめていない事

- 触ったのは面 4 だけ。ほかの面の `頭` は実機で触っていない。
- `surfaces3.txt` の口のアニメーションが会話に合わせて動くかは、目で見ていない。
- MCP のプロパティ `currentghost.scope(0).surface.num` は「Cannot find such property name」を返した。面の番号は表示のログで確かめた。

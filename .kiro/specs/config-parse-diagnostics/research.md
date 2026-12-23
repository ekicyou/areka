# ギャップ分析: config-parse-diagnostics

> 2026-12-23・`main` e501787 のコードと、同日に引いた ukadoc（MCP）をもとに書いた。既存コードを広げる案・新しい部品を作る案・両方を組み合わせる案を比べる。どれを選ぶかは決めていない。
> 行数と行番号は測った時点のもの。クラウドの Linux で書いたので、組み立てとテストは**していない**。「壊れる見込み」はコードを読んで判断した。

## 1. 要点

- **読みの土台はある。** `parse_kv_with_line` は行の番号を持ち、`parse_all` は崩れを値で返し、`LoadRecords` は記録の有無を分ける。足りないのは、捨てた行と上書きした行を返す口、キーの表、ブレスの中の行番号、「1 回の読み込みに 1 回だけ」記録する所である。
- **warn を出すだけなら「areka が読むキー」の一覧は要らない。** 「ukadoc のキー」と「areka 独自のキー」のどちらにも無いキーを warn にすれば足りる。一覧が要るのは、未対応のキーの debug（要件 2.2・3.3）と、大小違いの判定（2.6）である。
- **要件 7.3 は、書いてあるとおりに満たすと重い。** 読み手は 6 クレートに散り、キーを `format!` で組み立てる所もある。確実に落とすには、読み手の引き方をまとめて変える必要がある。
- **カタログの作り直しだけでは表にならない。** `offsetxc` などは今の ukadoc でも説明文の中にだけあり、項目になっていない。`surfaces.txt` のブレスの見出しも項目になっていない。
- **記録が二重に出る道が 3 つある。** スコープごとのバルーンの面、スコープの後からの追加、シェルの切り替えでのゴーストとバルーンの読み直しである。後ろの 2 つは、今の要件に扱いが書かれていない。

## 2. 今のコード

### 2.1 `key,value` のファイルの読み手

| ファイル | 読み手（`crates/` の下） | 読むキー | 大小の区別 |
|---|---|---|---|
| ゴースト | `areka-parsers` `package/resolve_shell.rs`（`names_from`・`resolve_with_shell`・`default_shell_name`） | `name`・`sakura.name`・`sakura.name2`・`kero.name`・`shiori`・`shiori.encoding`・`shiori.forceencoding`・`readme`・`seriko.defaultsurfacedirectoryname` | しない |
| ゴースト | `areka-ghost` `catalog.rs` | `name`・`craftman`・`craftmanw`・`id`・`readme`・`readme.charset`・`default.balloon.path`・`balloon`・`icon`・`icon.interval`・`sakura.name`・`install.accept`・`homeurl` | しない |
| ゴースト | `areka-placement` `source.rs`・`config.rs`・`default_pos.rs`・`descript_window_keys.rs`・`scope_set.rs`・`display_scaling.rs` | `name`・`char<n>.name`・`*.default{x,y,left,top}`・`[*.]seriko.alignment{to,on}desktop`・`*.seriko.defaultsurface`・`*.balloon.{alignment,offsetx,offsety}`・`[*.]balloon.{dontmove,syncscale}` | する |
| ゴースト | `areka-runtime` `shell_cursor_table.rs:262`・`areka-emo-present` `compose_mode.rs` | `mousecursor`・`cursor`・`mousecursor.{hand,grip,arrow,text,wait}`・`areka.compose` | する |
| シェル | `areka-parsers` `package/resolve_bind.rs` | `*.bindgroup<N>.{default,name,hover}`・`*.bindoption<N>.group` | する |
| シェル | `areka-placement`（ゴーストと同じファイル） | 上の配置のキーと、`seriko.dpi`・`seriko.zorder`・`seriko.sticky-window` | する |
| シェル | `areka-emo-present` `self_alpha.rs`・`asset_space.rs` | `seriko.use_self_alpha`・`areka.colorspace` | する |
| シェル | `areka-ghost` `catalog.rs`（`read_shell`）・`config.rs:99`・`shell_id.rs` | `name`・`craftman`・`craftmanw`・`id`・`readme`・`readme.charset`・`menu`・`homeurl` | しない |
| バルーン | `areka-parsers` `balloon/parse.rs`・`marker.rs` | `windowposition.*`・`origin.*`・`wordwrappoint.*`・`validrect.*`・`font.*`・`disable.font.*`・`cursor.*`（`brush`・`pen`・`font` の色ほか）・`vertical`・`writing_mode`・`budoux_newline`・`text_reveal`・`text_scroll_out`・`arrow*`・`marker.filename` | する |
| バルーン（`descript.txt` だけ） | `areka-placement` `source.rs:208`・`areka-emo-present` `balloon.rs:658` | `dpi`・`use_self_alpha`・`areka.colorspace` | する |
| バルーン（`descript.txt` だけ） | `areka-ghost` `catalog.rs` | `name`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl`・`type`・`id`・`readme`・`readme.charset` | しない |
| 3 種 | `areka` `menu/readme_load.rs`（`catalog.rs` の口と `parse_kv_lowercased` を使う） | `readme.charset` など | しない |
| 全部 | `areka-parsers` `charset/prescan.rs` | `charset`（ファイル全体から探す） | しない |

- **引き方は 4 通り**ある。(a) `get("…")`、(b) `format!("{prefix}{suffix}")` で組み立てる、(c) 表を全部回して形で見分ける（`char_key_scope`・`split_scope`・`ends_with`）、(d) `parse_kv(text).remove(KEY)`。
- **番号の受け方は読み手で違う。** `char_key_scope` と `split_scope` は 2 以上で先頭の 0 を認めない。配置の読み手は、`char0.`・`char1.` を `sakura.`・`kero.` の別名として読む（`scope_prefixes`）。着せ替えの読み手は読まない。
- **面の設定ファイルは `descript.txt` より狭い。** 面のファイルは `balloon/parse.rs` だけが読む。`dpi`・`use_self_alpha`・`areka.colorspace`・`name` などを面のファイルに書いても効かない。ukadoc も `name`・`type`・`homeurl` などを「設定不可（無意味）」と書く。
- `resolve_bind.rs` は、番号の形が悪いキーを行の番号つきで既に warn にしている。同じキーをこの spec でも warn にすると 2 件になる。

ukadoc に無い areka 側の綴り（書いてあっても warn にしてはいけないもの）は、次のとおりである。

- 独自: `areka.compose`（ゴースト）、`areka.colorspace`（シェル・バルーン）、`writing_mode`・`budoux_newline`・`text_reveal`・`text_scroll_out`（バルーン）、`*.bindgroup<N>.hover`（シェル）
- 別の綴り: `[*.]seriko.alignmentondesktop`。`char0.`・`char1.` で始まる配置のキーは、`*` を数字と読めば ukadoc の `char*` の形に当たる。

### 2.2 `key,value` の読み

- `parse_kv_with_line` は `pub(crate)` で、飛ばした行と上書きされた行を返さない。`parse_kv`・`parse_kv_lowercased` はその射影である。
- `install.txt` の読み手（`areka-nar/src/manifest.rs:237`）も `parse_kv` を 1 行ずつ呼ぶ。`parse_kv` の中で記録すると、対象外の `install.txt` にも効いてしまう。

### 2.3 `surfaces.txt` の読み

- `lex` は `Open.body` に `(行番号, 欄)` を持つが、`close`（`lexer.rs:147`）で番号を捨てる。読みは `decode`・`boxes`・`undrawn`・`cursor` の 4 つに分かれ、1 行をどれかが読めば「読んだ行」になる。
- `ShellIssue` は 14 種で、重さは error と warn の 2 段だけである。`shell_target.rs` の記録の輪は、error でないものを全部 warn にする。**debug の行を `ShellIssue` に入れるなら、この輪も直す。**
- `ShellIssue` のほかに、`CursorIssue`（`areka-runtime`）・`BoxIssue`・`UndrawnPattern`・描けない element の列も行を名指す。要件 3.6 の「重ねない」は、これらにも当たる。**キーの形だけで読んだかどうかを決め、値の誤りは今の記録に任せる**ことにすれば重ならない。
- `decode_sort_key` は `none` も `SortOrder::Other("none")` にする。要件 3.5 は記録の側で `none` を除けば満たせる。値の型は変えなくてよい（要件 6.1）。

### 2.4 読み込みの道と、読む回数

| きっかけ | ゴースト `descript.txt` | シェル `descript.txt`・`surfaces.txt` | バルーン `descript.txt` | バルーンの面 |
|---|---|---|---|---|
| 起動・切り替え・呼び出し | `load_descript_source_for_shell` が 1 回（ほかに `resolve_with_shell`・目録・カーソル・合成で数回） | 採寸（Quiet）と資産（Emit）で各 1 回 | `load_balloon_declarations` が Quiet と Emit で各 1 回（ほかに DPI・名前） | 採寸の後（Quiet）と `load_scope_balloon_definitions`（スコープごと・Emit） |
| シェルの切り替え・読み直し（`build_shell`） | `load_descript_source_for_shell` が 1 回 | 資産（Emit）で 1 回 | DPI の読みが 1 回 | `load_scope_windowpositions` が**スコープごとに Emit** |
| バルーンの切り替え・読み直し（`build_balloon`） | − | − | 宣言（Emit）1 回と DPI | スコープごと（Emit） |
| `\![reload,descript]` のゴースト | `reload_names`（`resolve_with_shell`）の後に、シェルの段が続く（`reload.rs` の `skin_steps`） | シェルの段で 1 回 | − | シェルの行と同じ |
| スコープの後からの追加（`scope_build.rs:160`） | − | 読まない | **宣言をもう 1 度 Emit** | **そのスコープの分を Emit** |
| `--offline-dump` | 名前・`resolve_with_shell`・合成の色空間 | `load_shell_target`（Emit）で 1 回 | 読まない | 読まない |
| 目録・メニュー・更新・インストール | 何度でも | 同左 | 同左 | − |

読み取れること:

- スコープ 2 以上は `balloonk*`・`balloons*` に落ちるので、**違うスコープが同じ面のファイルを読む**。スコープごとの記録では要件 5.4 を破る。
- `LoadRecords` は `pub(crate)` で、`areka-emo-present` の中でしか使えない。Emit でも 1 回とは限らないので、これだけでは「1 回」を保証できない。
- 目録・メニュー・更新は `areka-ghost` の `read_descript` を通る。ここで記録しなければ、要件 5.5 は満たせる。
- `reload` では同じファイルの同じ中身でも記録を出す（要件 5.2）。そのため、プロセスに 1 つの「出した組の表」で重なりを消す形は使えない。

## 3. 要件ごとの不足

記号: ある＝今の部品で足りる／無い＝作る／制約＝今の形が縛る／要調査＝設計までに調べる。

| 要件 | 使える部品 | 不足 |
|---|---|---|
| 1.1・1.2・1.6 | `parse_kv_with_line` | 無い: 飛ばした行・上書きの組を返す口 |
| 1.3 | `parse_kv_lowercased` | 無い: キーごとの「大小を区別しない」の印。`name` は両方の種類の読み手が読む |
| 1.4 | − | 無い: `//` の判定。値の表からは外さない（6.1） |
| 1.5 | 2 層を別々に読む | ある: ファイルごとに数えれば足りる |
| 2.1・2.3・2.4・2.8 | − | 無い: キーの表 |
| 2.2 | − | 無い: 読むキーの一覧（debug のためだけに要る） |
| 2.5 | `char_key_scope`・`split_scope`・`decimal_u32` | 制約: 番号の決まりが読み手で違い、`char_key_scope` は `areka-placement` にある |
| 2.6 | − | 無い: 1.3 と同じ印 |
| 2.7 | `catalog.toml` | 制約: 足りない（4.2 節） |
| 3.1〜3.3 | `lex`・4 つの読み手 | 無い: 行の番号・見出しの表・ブレスごとのキーの表 |
| 3.4 | `lex` がコメントを捨てる | ある |
| 3.5 | `SortOrder::Other` | 無い: 崩れの種類 1 つ |
| 3.6 | 今の記録 | 制約: 記録の出どころが 5 か所に分かれる |
| 3.7 | `message_in(file)` | 制約: `shell-surfaces-split-files` の `FileIssue` |
| 4.1〜4.6 | − | 無い: まとめて文にする部品（純粋な関数で書ける） |
| 5.1〜5.4 | 2.4 節の道 | 無い: 1 回だけ出す所。スコープの追加と、シェルの切り替えでの扱いが**要件に無い** |
| 5.5 | `areka-ghost` の読み | ある |
| 5.6 | `classify` は warn を全部 `error` の種別に入れる | ある: 出所を足さなくてよい |
| 6.1・6.2 | 今の読み | ある |
| 6.3 | − | 制約: 同じファイルを何度も開くので「使った結果そのもの」は 1 つに決まらない。「同じ読みの関数を通す」と読む必要がある |
| 6.4・6.5 | `report.rs` | 4.7 節 |
| 7.1・7.2・7.5 | `log-capture-kit`・`sample-ghost-kit` | ある |
| 7.3 | − | 4.1 節 |
| 7.4 | 検体 | 制約: 検体の 48 個には、areka が読まない `balloonc5s.txt` が 2 個入る。表の検査なら含められるが、読み込みを通す検査では通らない |

## 4. 論点ごとの案

### 4.1 キーの表の形と、要件 7.3 の現実味

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **T1** 2 つの表だけ | 「ukadoc のキー」と「areka 独自のキーと別の綴り」。どちらにも無ければ warn。読むかどうかは持たない | 最小。ukadoc にあるキーを読み手が足しても、表は直さなくてよい。嘘の warn は、独自のキーを足し忘れたときだけ出る | 未対応の debug（2.2・3.3）が出せない。2.6 と 1.3 には、大小を区別しないキーの小さい表が別に要る |
| **T2** 読むキーの一覧も手で持つ | T1 に「読む」の印を足す | 要件 2 と 3 を全部満たす | 読み手とずれる。ずれを落とすテストが要る |
| **T3** 読み手が申告する | 各クレートが、読むキーの形を定数の表で公開し、上の層で合わせる。読み手も同じ定数で引く | 足す所と読む所が近い | 6 クレートを触る。`areka-ghost`・`areka-placement` に進行中の spec が多い |
| **T4** 型で縛る | 表の型 `Descript` を作り、`get` は登録済みのキーの型しか受けない | 足し忘れが組み立ての失敗になる。7.3 を確実に満たす | `&BTreeMap<String, String>` を受ける公開の関数とテストを全部直す。この spec の規模（7〜11 タスク）を超える見込み |

**要件 7.3 を満たすテストの作り方**

| 作り方 | 落とせるもの | 限界 |
|---|---|---|
| ソースを走査して `get("…")` と表を比べる | (a) と (d) の引き方 | (b) と (c) は拾えない。見張りの形は `log-capture-kit/tests` に前例がある |
| 引かれたキーを覚える入れ物で、全部の読み手を回す | 実際に引かれたキー | 読み手の引数の型が変わる。`or_else` の後ろは、前のキーを書かない入力も要る。新しい読み手をテストに足し忘れると気付けない |
| `// ukadoc:` の行を集めて表と比べる（`ukadoc-survey` の `evidence` に部品がある） | ukadoc にあるキーの足し忘れ | 独自のキーには URL が無い。URL を書かない読み手もある |
| キーを 1 つずつ書いた内容で 0 件（要件 7.2） | 表から消えたキー | 足し忘れは落とせない |

T1 では、足し忘れて困るのは独自のキーだけになる。それでも「足した人が忘れたら落ちる」テストは、T4 のほかでは不完全である。要件 7.3 を「見張りが拾える引き方の範囲で」に弱めるか、「独自のキーを足す spec は、その spec のテストで 0 件を確かめる」に替えることが選べる。

**置き場**: 読み手の全部が依存する `areka-parsers` が自然である。全部の読み手を回すテストは `areka-runtime` か `areka` に置く（`readme_load.rs` は `areka` にある）。

### 4.2 ukadoc のキーの元

`catalog.toml` の `descript_*` の項目は、ゴースト 74・シェル 102・バルーン 162・`surfaces.txt` 137 件である（`package_version` 0.2.7・2026-08-24 の写し）。このまま使えない理由は次のとおり。

1. **項目が足りない**: `metainfo`・`githubrepo`・`uuid_base`、`icon.interval`・`icon.minimize.interval`、シェルの `char*.balloon.{alignment,offsetx,offsety}`、`surfaces.txt` の `nodrag*`・`nocontextmenu*`（`collisionoption` ブレス）。このうち `icon.interval` と `char2.balloon.offsetx` は **areka が今読んでいるキー**で、後者は `emily4` のシェルに実例がある。写しだけで T1 を作ると、これらに嘘の warn が出る。
2. **ファイルの割り当てが変わった**: `shiori.logo.*` と `mousecursor*` は、写しではゴーストにだけある。今の ukadoc ではシェルの項目で、「ゴースト側にも書ける」と注がある。写しのままだと、シェルの `shiori.logo.x` に嘘の warn が出る（`emily4`・`R_POST_and_KOMAINU` に実例）。
3. **項目になっていないキー**: `offsetxl`・`xr`・`xc`・`xb` と `offsety*` は、`sakura.balloon.offsetx` の説明文の中にだけある。**`ukadoc-catalog-refresh` で写しを新しくしても入らない。**
4. **見出しが無い**: `surface*`・`surface.append*`・`*.surface.alias`・`*.cursor`・`*.tooltips`・`*.collisionoption`・`descript` は、キーの項目として取れない。
5. **キーでない項目が混ざる**: `surfaces.txt` の 137 件の多くは、描画メソッドや間隔の語である。どのブレスのキーかも写しには無い。
6. **題の形がそろわない**: `cursor,ファイル名 / mousecursor,ファイル名`・`disable.font.(フォント定義),(指定)`・`don't need bind`・`animation*.collision*,…animation*.collisionex*,…`。

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **U1** 手で写した Rust の表 | 今の ukadoc を引いて `areka-parsers` に置く | 上の 6 点を全部書ける。依存が増えない | 古くなる |
| **U2** U1 に、写しとの突き合わせのテストを足す | `catalog.toml` の題から取れるキーが表に全部あることを確かめる。写しに無いキーには理由を付ける | 写しが新しくなったとき、足りないキーで落ちる | 題の読み分けの例外が要る。割り当てが変わった項目は例外にする |
| **U3** 写しから表を作る | `ukadoc-survey` に書き出しを足す | 手の写しが減る | 3・4・5 は手で足すままなので、2 つの元ができる |

U2 のテストの置き場は 2 つある。`ukadoc-survey` は `toml` を持つが、`areka-parsers` への開発用の依存が増える。`areka-parsers` のテストで 1 行ずつ読む形なら依存は増えない（写しは 1 項目 1 行）。どちらも製品の依存は変えない。本番のコードから `ukadoc-survey` を参照しないという今の決まりは守れる。

### 4.3 どこで記録を出すか

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **E1** 今の読みの所に足す | ゴースト＝`load_descript_source_for_shell`、シェル＝`load_shell_target_with`、バルーン＝`load_balloon_declarations_with`、面＝`load_scope_balloon_definitions` | 呼び手を変えない。`LoadRecords` が使える | 面はスコープの数だけ出る。スコープの追加でも出る |
| **E2** 値で返し、束ねる所で出す | 読みは調べた結果を返し、`areka-runtime` の `build_balloon_scopes` などがファイルごとに 1 回出す | 1 回を構造で守れる | 戻り値が増える。`--offline-dump` は別に呼ぶ |
| **E3** 読み込みの頭で 1 回調べる | 対象のファイルの並びを受けて開き直し、調べて記録する関数を 1 つ作る | 重ならない。テストが簡単 | 読みがもう 1 回増える。要件 6.3 の「確かめのためだけの別の読み取りを持たない」に触れる |

組み合わせの例は、ゴースト・シェル・バルーンの `descript.txt` を E1、面だけを E2 にする形である。面は、使ったファイルの名前と調べた結果を `ScopeBalloonDefinitions` から取り出せるようにし、`build_balloon_scopes` がスコープの輪の後に名前で重なりを除いて出す。

どの案でも決めること:

- **スコープの追加**: `build_balloon_assets` は切り替えと共用なので、追加のときだけ止めるには引数が要る。
- **シェルの切り替え**: `load_descript_source_for_shell` に置くと、シェルだけの切り替えでもゴーストの記録が出る。要件 5.2 は「読み込んだシェルかバルーン」と書く。`balloon-directional-offset-keys` の設計は、同じ関数に警告を置き、切り替えのたびに出ることを受け入れている。`load_scope_windowpositions` は Emit なので、バルーンの記録を `load_scope_balloon_model_with` に置いてはいけない。
- **ゴーストの読み直し**: `reload_names` では出さず、後に続くシェルの段に任せれば 1 回になる。シェルの段に進めないときは記録が出ない。

### 4.4 `surfaces.txt` の行の番号

| 案 | 中身 | 影響 |
|---|---|---|
| **L1** `Token::Brace` の本体に番号を入れる | `body: Vec<(usize, Vec<String>)>` | `Token::Brace` を直に書くテストは 2 ファイル（`lexer_tests.rs`・`legacy_tests.rs`）。4 つの読み手の引数の型が変わり、`keyframe-definition` の設計（`Token` の形を変えない）と食い違う |
| **L2** 並びをもう 1 つ返す | `lex_with_lines` が `Token` と同じ順の行の番号と原文を返す | **`keyframe-definition` の設計が、同じ関数を既に決めている**。今の字句のテストは変わらない |
| **L3** 字句の段で調べる | `close` の前に知らないキーを数える | 番号を外へ出さずに済むが、字句の段がキーの意味を知ることになる |

L2 の費用は、1 行につき番号と文字列の参照（64 ビットで 24 バイト）で、読み込みの間だけ持つ。`emily4` の大きさでも問題にならない見込みである（**測っていない**）。原文も残るので、要件 3.1 の「原文」にそのまま使える。

### 4.5 `surfaces.txt` の結果の運び方

| 案 | 中身 | 良い点 | 悪い点 |
|---|---|---|---|
| **S1** `ShellIssue` に種類を足す | まとめた 1 件（読まなかった行）と `UnknownCollisionSort` を、ファイルを締める所で積む | `shell-surfaces-split-files` の「継ぎ目」の表どおり。ファイル名は `FileIssue` が運ぶ | debug の分は重さの段が無い。`issues` が空であることを確かめるテストに効く |
| **S2** `ShellText` に欄を足す | `unread` の欄に行を並べ、まとめと文は `areka-emo-present` が作る | `issues` のテストに効かない。debug も運べる | ファイルの番号を自分で付ける |
| **S3** 分ける | `collision-sort` は S1、読まなかった行は S2 | 両方の良い点を取れる | 道が 2 つになる |

### 4.6 ほかの spec と、どちらの順で入っても困らないか

| spec | 先に入ったとき | この spec が先のとき |
|---|---|---|
| `shell-surfaces-split-files` | `parse_files` のファイルの輪の中で調べ、`FileIssue` の番号に乗せる。知らない `collision-sort` は、同 spec の 3.6 と同じ所で積む。`Shell.collision_sort` は最後のファイルの値だけなので、ファイルごとの値は `Reading` の側で控える | `parse_all` の中で調べ、ファイル名は `surfaces.txt` に決まる。同 spec が `ShapeIssue::UnknownAnimationSort` を `ShellIssue` へ移すときに、`collision-sort` の隣へ並べる |
| `keyframe-definition` | `lex_with_lines` を使う。`keyframe.*` のブレスを読むものに足す | `lex_with_lines` をこの spec が作る。形を同 spec の設計に合わせれば、後で作り直さずに済む。着地までは `keyframe.*` が誰も定めていない見出しになる |
| `balloon-directional-offset-keys` | `is_brace_name` と `ShellIssue::UnusedOffsetSpelling` が入る。名指しが重ならないよう、この綴りを読むキーに数える | `offsetx` などは未対応（debug）に入る。同 spec が印を替える |
| `composite-shell` | 記録の写しが `shell_target_issue_log.rs` へ移る。相手のシェルの崩れは debug に下がる | 同じ名前のファイルを先に作ると、後の spec の移し替えが小さくなる |
| `seriko-script-triggers`（brief だけ） | `animation*.name` が読むキーになる | 未対応として debug に出る |
| `ghost-uuid`・`balloon-markers`・`choice-marker-styling`・`makoto-dll-host`・`currentghost-property-others` | T2 なら「読む」の印を足す。T1 なら ukadoc にあるキーは何もしない | 同左 |
| `master-folder-resolve` | パスは `GhostHome` から取る | 記録に出すパスを引数で受ければ、差し替えだけで済む |

`shell-surfaces-split-files`・`keyframe-definition`・`composite-shell` は、どれも `shell_target.rs` と `shell/parse.rs` を触る。同じウェーブには置けない。

### 4.7 `--offline-dump` の終了コード

- 0 から 1 に変わりうるのは、**書き出しの道が通る所で出した warn だけ**である。`load_shell_target` に置けば、シェルの `descript.txt` と `surfaces.txt` の分が数に入る。`load_descript_source_for_shell` に置いた分は入らない。バルーンは読まない。
- 要件 5 の「記録を出す時機」に `--offline-dump` が無い。出すファイル（シェルだけか、ゴーストの `descript.txt` もか）を決める必要がある。
- 検体では、`dot_sakura` の 3 つのシェルのうち `master` と `sakura100` が `mode` で、`sakura50` が `patturn` で、warn を新しく持つ。`emily4`・`R_POST_and_KOMAINU` のシェルは、`shiori.logo.*` の扱いで変わる。`R_POST_and_KOMAINU` の `shiori.logo.filename` は誰も定めていないキーである。これらのシェルの今の終了コードは**測っていない**。
- 同じ 1 でも原因は CSV の「内容」で分かる。

## 5. 今あるテストへの影響

`WARN`・件数・空の記録を確かめるテストを探して読んだ。実行はしていない。

| テスト | 確かめていること | 影響の見込み |
|---|---|---|
| `areka-emo-present/src/shell_target_load_tests.rs` `every_record_is_emitted_once_per_load` | 宛先 `shell_target` の info 1・debug 2・warn 3 がちょうどの数 | 固定物に知らないキーがあるか、0 件でもまとめの debug を出すと赤。**0 件のときは何も出さない** |
| 同 `emo2_shell_records_two_shadowed_images_and_no_warnings` | `emo2` のシェルで warn 0 | 数えた限り 0 のまま（要件 7.4 と同じ） |
| `shell_target_animated_fixture_tests.rs` `the_shell_loads_with_every_film_and_no_warnings` | 出所を問わず warn 0 | 固定物 `areka-emo-compose/tests/fixtures/animated-playback/shell/` の全部のキーが表に要る |
| `shell_target_element_base_tests.rs` `drawable_only_shell_warns_nothing`、`shell_target_{boxes,digit_image,image_only,shape_issues}_tests.rs` | warn の数 | 固定物に独自のブレスや短いキーがあれば赤 |
| `balloon_definitions_tests.rs`（4 か所） | `balloon_definitions:` で始まる warn の `key` と `value` を全部比べる | **同じ頭の文言で欄の違う warn を足すと `expect` で落ちる**。文言の頭を分ける |
| `balloon_model_tests.rs` | 面のファイルが無いとき warn 0 | そこで記録しなければ変わらない |
| `areka-placement/src/source_tests.rs` `load_balloon_author_dpi_declared_file_is_silent` ほか | 記録が空 | `read_kv_lenient` の中で記録すると赤になりうる |
| `measure_tests.rs`（成功の道は無言） | 採寸で記録が空 | Quiet を守れば変わらない |
| `areka-parsers/src/shell/` の `issues` の比較（およそ 30 か所） | `ShellIssue` の列の等しさ・空 | S1 だと、本体に知らないキーを書いた入力が赤になりうる。対象は `decode_tests_lenient_input`・`decode_collisionex`・`decode_legacy_format`・`element_options`・`osuwari_point`・`validation`・`decode_tests_append`・`decode_tests_alias`。S2 なら変わらない |
| `decode_tests_transcription_gap_tests.rs` `top_level_sort_keys_are_transcribed_and_unknown_is_other` | 知らない値を `Other` で運ぶ | 値を変えなければ変わらない |
| `areka-emo-compose/src/plan_issues_tests.rs` | 形の誤りの列 | `collision-sort` を `shape_issues` に足す案だけが触る |
| `areka/src/offline_dump/offline_dump_tests.rs` | 終了コードと warn の並び | 固定物 `VARIETY_DESCRIPT` は着せ替えのキーだけで、どれも ukadoc にある。ほかの固定物は**要調査** |
| `areka-runtime/src/{assets,switch_assets,shell_cursor_assets}_tests.rs`・`areka/src/session_tests/` | 検体を読む道の記録 | `shell_cursor_assets_tests.rs` は宛先（target）で絞るので、違う宛先から出せば変わらない。残りは文言か宛先で絞る所が多いが、全部は読んでいない（**要調査**） |

テストの組み立ては Windows でだけできる。`shell-surfaces-split-files` の設計は、Linux では `cargo check -p areka-parsers` だけが通ると書く（この分析では確かめ直していない）。

## 6. 行数の上限（1,000 行・`file_length_guard_test.rs`）

| ファイル | 今 | 扱い |
|---|---|---|
| `areka-emo-present/src/shell_target.rs` | 992 | 足せない。`keyframe-definition` と `composite-shell` の設計は、記録の関数を `shell_target_issue_log.rs` へ移すと決めている。同じ形なら約 180 行空く |
| `areka-parsers/src/shell/decode.rs` | 885 | 調べる処理は兄弟へ置く |
| `areka-parsers/src/shell/model.rs` | 860 | 種類 1〜2 つなら入る。`shell-surfaces-split-files` と `balloon-directional-offset-keys` も足す |
| `areka-emo-present/src/balloon.rs` | 850 | 呼び出しだけにする |
| `areka-session/src/reload.rs` | 847 | 触らない見込み |
| `areka-runtime/src/assets.rs` | 702 | 余裕がある |
| `areka-ghost/src/catalog.rs` | 639 | 触らない見込み |
| `areka-placement/src/source.rs` | 288 | 余裕がある |
| `areka-emo-present/src/balloon_definitions.rs` | 195 | 余裕がある |

新しいファイルの候補は、`areka-parsers/src/kv/` の行つきの読み、`areka-parsers/src/` の下のキーの表（ファイルの種類ごとに分ける）、`areka-parsers/src/shell/` の読まなかった行、まとめて文にする部品と、それぞれのテストである。表はバルーンだけで 160 行を超えるので、種類ごとに分けると上限から遠い。

## 7. 全体の進め方の案

### 案 A: 今の部品を広げる
`parse_kv_with_line`・`ShellIssue`・今の読みの所（E1）に足す。表は T1 と U1。
- ✅ 触るファイルが少ない
- ❌ 面の記録がスコープの数だけ出る。`shell_target.rs` に入らない。未対応の debug が出ない

### 案 B: 調べる部品を新しく作る
キーの表・調べる関数・まとめる関数を新しいモジュールに置き、読み込みの頭で 1 回呼ぶ（E3）。表は T2 か T4。
- ✅ 今の読みに触れない。単体で確かめられる
- ❌ ファイルを開き直す。要件 6.3 の読み替えが要る。T4 は規模が大きい

### 案 C: 組み合わせる
調べる・まとめる・表は新しい純粋な部品にし（`areka-parsers`）、読みは今の関数を広げ、出す所だけを今の読み込みの道に足す（E1 と、面だけ E2）。`surfaces.txt` は L2 と S3、表は T1 か T2 と U2。
- ✅ 値で返す今の流儀（`ShellIssue`・`KeyIssue`・`SurfaceTable::unreadable`）に合う。調べる部品は Windows の部品なしで書ける
- ❌ 継ぎ目が多い。出す所が 3 クレートに分かれる

**規模**: M（3〜7 日）。T1 と案 C なら brief の 7〜11 タスクに収まる見込みで、T3 か T4 なら L（1〜2 週間）になる。
**危うさ**: 中。読みは変えないので見え方が壊れる危うさは低い。嘘の warn（表の漏れ）と、二重の記録が主な失敗になる。

**設計で優先して検討する形**: 案 C。T1 を下敷きにし、未対応の debug を残すと決めたら「読む」の印を足す（T2）。

## 8. 設計へ持ち越す調べもの

1. 今の ukadoc の 4 つのページの全項目と、説明文の中だけにあるキー（`offsetx*` のほかに無いか）を洗う。
2. `descript.txt` の `//` の扱いを SSP で測る（開発者の PC）。
3. 5 節の固定物の `descript.txt` と `surfaces.txt` を、作った表に通して 0 件かを見る。
4. `--offline-dump` の、検体ごとの今の終了コード（PC）。
5. `balloonc*s.txt`（入力欄の面）を areka が読むようになる時期（`balloon-communicatebox`）と、対象のファイルに含めるか。
6. 開発者の PC にある大きなゴーストで、誰も定めていないキーの数を数える。上限の 10 個は検体 10 個だけから決めている。

## 9. 設計で決めること（要件の話し合いから渡す分）

1. キーの表の形（4.1 節）。要件の議題 1・5 の結論（「未対応 n 個」を数える・7.3 を弱めない）により、T1 だけでは足りない。T2 とするなら、4 通りの引き方のどれで足しても落ちるテストが要る。T3・T4 とその変形も比べる。
2. ukadoc のキーの表の作り方と、古くなったことに気付くテスト（4.2 節）。
3. 記録を出す所と、バルーンの面の重なりの除き方（4.3 節）。
4. `surfaces.txt` の行の番号（4.4 節）と、結果の運び方（4.5 節）。`collision-sort` は `ShellIssue` の種類にすると `shell-surfaces-split-files` の設計が書いている。
5. 992 行の `shell_target.rs` の空け方（6 節）。
6. 記録の宛先と文言の頭。今の件数を確かめるテストを壊さない形にする（5 節）。

## 10. 設計のための調べと決め（2026-12-23・設計の段）

### 10.1 調べ方
- 種類: 今ある仕組みを広げる機能なので、軽い調べ（light discovery）を選んだ。読み手が 6 クレートに散るため、読み手とテストは全部拾った。
- 使ったスキルと決まり: `japanese-writing`（文書の文）、`kiro-spec-design` の `rules/`（境界・まとめ方・見直しの門）。
- ukadoc は MCP で引いた。項目の全部を並べるために、MCP の `rawUrl` が指す公開の元（`ukatech/ukadoc-spec`・`69ad2b2`・2026-12-22）を作業用の場所に写して数えた。
- `origin/main` 42f78cf6 までの、この枝に無い設計（`balloon-canon-residue`・`ghost-material-metadata`・`shell-tooltip`・`tasktray-balloon`・`network-update-canon-order`・`nicxlive-rs`）も見た。前の 3 つは読むキーを足す。

### 10.2 分かったこと
- **型の見本は組める。** `Key<S, C>`・`ReadIn<F>`・登録のマクロの小さい見本を `rustc` 1.97.0（edition 2024）で組んだ。組める例 1 つが通り、組めない例 5 つ（文字列で引く E0308・別の種類 E0277・大小 E0308・`iter` E0599・自分で作る E0451）が見込みどおりに落ちた。
- **`cargo check -p areka-parsers` は Linux で通る。** 5 節で「確かめ直していない」とした点は解けた。ほかのクレートは試していない。
- **キーの表の数**: 展開した形で、ゴースト 36（シェルと合わせて 204）・シェル 183・バルーン 183・`surfaces.txt` の surface ブレス 61。`catalog.toml` に在って表に無いキーは 0 だった（`disable.font.(フォント定義)` は展開して持つ）。
- **説明文の中だけのキーは `offsetx*` のほかにも在った。** `disable.bind`・`disable.onmousemove`・`disable.seriko.talk`、`menu.*.color.{r,g,b}`、`surfaces.txt` の `offset.x`・`offset.y` である。8 節 1 の答えになる。
- **検体を表に通した答え**: `key,value` のファイル 48 個で、読む 694・未対応 742・知らない 25（11 ファイル）。`surfaces.txt` 8 個で、知らない行は `sakura50` の `patturn` 12 行だけだった。`emily4` の未対応 126 行は 4 つの形にまとまる。ファイルになっている固定物では知らないキーが 0 だった（8 節 3 の答え。Rust のテストの文面の中は M3）。
- **`charset` は最初の行が勝つ。** 値の表は後勝ちだが、文字コードを決める `prescan_charset` は最初の宣言を採る。上書きの記録で「使った行」を逆に書かないように、特別に扱う。
- **1 つの見出しが 2 つの読み手に当たる。** `surface5.cursor` は画像の側とカーソルの側の両方が読む。種類を 1 つに決める形にすると今の値が変わるので、種類を 3 つの印で持つ。
- **`declared_scopes` はキーの在ることだけを見る。** `char2.` で始まれば残りが何でもスコープが増える。表を回す口をなくすために、番号だけを返す口が要る。

### 10.3 まとめ方（synthesis）
- **一般化**: 要件 2.2・3.3・4.3 と未対応の見分けは、どれも「数字の並びを `*` にした形」を使う。形を求める関数を 1 つにした。`key,value` と `surfaces.txt` の記録も、同じ `FileFindings` と `records` で文にする。
- **作るか借りるか**: 新しいクレートは要らない。行番号つきの読み（`parse_kv_with_line`）、行番号つきの字句（`keyframe-definition` の `lex_with_lines`）、ソースの走査（`workspace_scan`）を使い、型の登録だけを作る。
- **減らしたもの**: 覚える入れ物、クレートごとの申告の表、種類を値で持つ引数、プロセスに 1 つの重なり除きの表。番号だけが付くキーの登録の形は、使う spec（`ghost-material-metadata`）が来るまで作らない。

### 10.4 9 節の答え
| 9 節 | 答え |
|---|---|
| 1 キーの表 | T4。通らない読みは見張り G1〜G6 で落とす（G7 は逆向きの検査） |
| 2 ukadoc の表 | U1 と U2 |
| 3 記録を出す所 | ゴーストとシェルは E1、バルーンは `descript.txt` も含めて E2 |
| 4 行の番号と運び方 | L2 と S3 |
| 5 `shell_target.rs` | 記録の関数 3 つを `shell_target_issue_log.rs` へ移す |
| 6 宛先と頭 | 宛先は `areka_emo_present::config_findings` と `areka_placement::source`、頭は `config:` |

### 10.5 危うさ
- 型の移し替えが広い（本番 24・テスト 61 ファイル）。`areka-placement` を触る設計済みの spec と重なりやすいので、単独で着地させるのが安全である。
- ukadoc だけが変わって写しが古い間は、突き合わせのテストが気付けない。その間に作者が新しいキーを書くと warn が出る。
- `surfaces.txt` の行のキーを列挙型に替えるときに、今の寛容な読み（番号の無い `collision`、`.` の無い `animation`）を変えるおそれがある。今の `shell/` のテストを期待を変えずに通して防ぐ。

## 11. 設計の議題の結論（2026-12-23）

開発者の指示（親セッションの記録）に基づき、5 件とも推奨案で確定した。議題 1 には条件が付いた。

1. **番号の崩れたキー**: 重ねて数えないのは、今の専用の warn がキーと行を名指すものだけにする（要件 2.9・2.10）。コードを確かめると、`resolve_bind.rs` の 2 種は当たり、`scope_over_cap`（`scope_set.rs`）は番号しか言わないので当たらない。後者は新しい warn で数える。
2. **`balloon.名前` ブレス**: 登録で分け、`anchor.*` などは未対応に数える（要件 3.8）。箱の種類 `BoxBrace` を足した。
3. **`char0.name`・`char1.name`**: 未対応に数える。番号を名指すキーと、先頭が 0 の番号は warn のまま（要件 2.7・2.10）。
4. **面のファイルの「設定不可（無意味）」のキー**: warn にする（要件 2.7）。
5. **規模**: 18 タスクのまま進め、守りを弱めない。

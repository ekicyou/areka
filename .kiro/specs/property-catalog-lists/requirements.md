# Requirements Document

> 実物の確認は **2026-12-23・本ブランチ**（main `4a5ba9dd` の上の `23fc674`）のもの。コードは「何の定義か」（関数名・型名＋ファイルパス）で指し、行番号では指さない。
> 正典は同じ日に ukadoc の MCP で引いた（`https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html`・SSP 2.9.35 の追加を含む版）。SSP の実測は既にある記録から引いた。この要件のために新しく測ったものは無い。
> brief が決めていない所には **【仮の前提 Qn】** の印を付けて下書きした。末尾の「未決の問い」の番号と対応し、要件ディスカッションで決める。

## Project Description (Input)

- **誰が困っているか**: SSP 向けに書かれたゴーストの作者と、そのゴーストを areka で動かす利用者。台本や辞書は `ghostlist(名前).path` や `activeghostlist.index(0).name` で、入っているゴースト・起きているゴースト・入っているバルーンを調べ、隣のゴーストへの話しかけや案内の台詞を作る。
- **今どうなっているか**: areka は `ghostlist`・`activeghostlist`・`balloonlist` を根の名前として知っているだけで、どの項目を読んでも値なしになる。入っているゴーストとバルーンの一覧、起きているゴーストの並び、読まれた時に値を答える口はどれも在り、つながっていない。`headlinelist`・`pluginlist`・`history`・`rateofuselist`・`currentghost.sound`・`.ext` は値の元になる機能が無く、何を待っているかがコードの側の表から引けない。
- **何を変えるか**: 3 つの一覧の値を実際の状態から答える。値の元が無い枝は、名前を全部登記し、値なしで答え、何を待っているかを記録する。`system.*` は `system-property-values` へ移したので扱わない。詳細は `brief.md`（後ろの節が前の節より優先）。

## Introduction

### 正典の名前（ukadoc・2026-12-23）

| 名前 | 正典の文 |
|---|---|
| `ghostlist(ゴースト名/本体側名/パス).汎用プロパティ名` | 「そのゴーストのゴースト名（name）、本体側名（sakuraname）、パスのいずれかから情報を取得。」「[SSP 2.9.35] ゴーストのUUIDでも指定できる(…)。ID・パス・名前のどれにも一致しなかったときに照合する。同じUUIDのゴーストが複数あれば、並びの先頭のものになる。」 |
| `ghostlist(ゴースト名/本体側名/パス).icon` | 「そのゴーストのアイコンのパス。」 |
| `ghostlist.index(ID).汎用プロパティ名` | 「リスト内のIDの位置のゴーストから情報を取得。」 |
| `ghostlist.current.汎用プロパティ名` | 「リスト内の現在の位置のゴーストから情報を取得。」 |
| `ghostlist.count` | 「インストールされているゴーストの数。」 |
| `activeghostlist(ゴースト名/本体側名/パス).汎用プロパティ名` | 「起動中ゴーストのゴースト名（name）、本体側名（sakuraname）、パスのいずれかから情報を取得。」（UUID の文は `ghostlist` と同じ趣旨） |
| `activeghostlist.index(ID).汎用プロパティ名` | 「起動中ゴーストのリスト内のID位置のゴーストから情報を取得。」 |
| `activeghostlist.current.汎用プロパティ名` | 「起動中ゴーストの現在のゴーストから情報を取得。」 |
| `balloonlist(バルーン名/パス).汎用プロパティ名` | 「バルーンの名前もしくはパスから情報を取得。」（UUID の文は `ghostlist` と同じ趣旨） |
| `balloonlist.index(ID).汎用プロパティ名` | 「リスト内のIDの位置のバルーンから情報を取得。」 |
| `balloonlist.count` | 「インストールされているバルーンの数。」 |

- `activeghostlist.count` と `balloonlist.current` は正典に無い。
- 汎用プロパティ名は 21。areka の表（`GENERIC_PROP_NAMES`）の 17 に、2.9.35 の `uuid`・`uuid_base`・`metainfo`・`githubrepo` が増えた。増えた 4 つは `ghost-uuid` の持ち物。
- `menu` は「currentghost.shelllistのみ有効」、`sakura.bind.menu`・`kero.bind.menu`・`char*.bind.menu` は「currentghostのみ有効」。`shiori.変数名` の対応は CROW だけ。
- `username` は「同時起動している場合、かつ相手がusernameの取得に対応している場合のみ取得できる。」
- 正典は、一覧の並びの順・番号の始まり・複数が一致したときの選び方（UUID を除く）・値が無いときの答え・パスの形を書いていない。

### SSP の実測（既にある記録）

| 読んだ名前 | SSP の答え | 出どころ |
|---|---|---|
| `ghostlist.index(0).name` | `Emily/Phase4.5`（番号は 0 から） | `doc/ssp-mcp/survey.md` 7.1 節 |
| `ghostlist(えも2DEBUG).path`／`ghostlist(えも2debug).path` | 同じパス（英字の大小を区別しない） | 同上 |
| `ghostlist(0).name`／`ghostlist(0).path` | 値なし（番号ではなく名前と読む） | 同 7.1・7.3 節の 5 |
| `ghostlist(99).name`・`ghostlist(nonexistent).path`・`ghostlist` | 値なし | 同 7.1 節 |
| `currentghost.icon`（descript に無い） | 値なし | 同上 |
| `ghostlist(えも？？).path` | 末尾が `\` のフォルダの絶対パス | 完了 `idle-cpu-load` の設計 |
| `activeghostlist.count`・`activeghostlist.index(i).name`／`.path` | 値を答える（i は 0 から count−1・範囲の外は値なし） | 同上 |
| `currentghost.balloon.homeurl`（descript に無い） | 空の文字列（値なしではない） | 完了 `currentghost-property-tree` の `research.md` 11 節 |

### 実物で確かめた点

1. **一覧は在る。** `crates/areka-ghost/src/catalog_roots.rs` の `list_ghosts`・`list_balloons` が、根の並び（`BasewareRoots`）とエイリアスを合わせ、同じフォルダ名で隠れた項目を除き、フォルダ名のバイト順に並べる。`list_balloons` はゴーストのフォルダの中のバルーンを含まない（含むのは `balloons_for`）。
2. **起きているゴーストの並びは在る。** `GhostSeatIndex::in_boot_order`（`crates/areka-placement/src/seat.rs`）が起きた順に返す。MCP の `get_active_ghost_list` は、そのうち実行系を持つ席だけを数える（`crates/areka/src/mcp/resolve.rs` の `active`）。
3. **値を答える口は在る。** `SylphyaReader::register_pull`（`crates/areka-sylphya/src/pull.rs`）に登録した読み手は、読まれた時に答える。窓を持つスレッドやほかのスレッドの返事を待たない約束がある。
4. **数字だけの括弧は番号に読まれる。** `parse_dotted`（`crates/areka-sylphya/src/key.rs`）は `ghostlist(0)` を番号の 0 と読む。`ghostlist(007)` は 7 と同じになり、大きすぎる数（例 `ghostlist(99999999999999)`）は読めない名前になる＝数字だけの名前のゴーストを元の綴りで照合できない。
5. **括弧の中の半角英字は小文字になって届く**（同じ関数）。
6. **目録の素性（`Identity`）に無い値がある。** `sakura.name`・`homeurl`・`icon` は descript を読む別の関数があり、`craftmanurl` はバルーンの分だけ、`kero.name` は起動するゴーストの分だけ読む所がある。
7. **更新の結果と時刻はどこにも覚えていない**（`update_result`・`update_time` は値の元が無い）。
8. **網羅台帳**（`doc/ukadoc-coverage/ledger/property.toml`）で持ち主が本 spec の行は 120。`system.*` の 25 を除く 95 の内訳は、`ghostlist` 5・`activeghostlist` 5（うち `.ext` 2）・`balloonlist` 3・`headlinelist` 3・`pluginlist` 5（うち `.ext` 2）・`history` 12・`rateofuselist` 24・`currentghost.sound` 3・サウンドの葉 18・汎用プロパティ名 17。状態は全部 `vocabulary-only`。

## Boundary Context

- **In scope**:
  - `ghostlist`・`activeghostlist`・`balloonlist` の値（名前・番号・`current`・`count` での引き方、汎用プロパティ名、`ghostlist` の `.icon`）。
  - 括弧の中の数字だけの文字を、この 3 つの一覧で名前と読むこと。
  - 値の元が無い枝（`headlinelist`・`pluginlist`・`history`・`rateofuselist`・`currentghost.sound`・`.ext`）の名前の登記・値なしの答え・待っている機能の記録。
  - 網羅台帳の本 spec の行と `doc/COMPAT_ARCHITECTURE.md` 8 節。
- **Out of scope**:
  - `system.*`（`system-property-values`）・`currentghost.*` の値（`currentghost-property-others` ほか）・`currentghost.sound` の値と書き込みの効果（`sound-canon-tags`）。
  - UUID の計算と照合の決まり・`uuid`・`uuid_base`・`metainfo`・`githubrepo` の値（`ghost-uuid`）。
  - `.ext` のイベントの送り方と同期の往復（`property-ipc-transport`）。
  - ヘッドライン・プラグイン・使った履歴・使用率の統計の機能そのもの。
  - プロパティを読み書きする道（完了 `property-query-channels` ほか）。
  - 一覧の項目の下の `scope(ID)` など、正典に無い枝（SSP は `activeghostlist.index(i).scope(0).surface.num` に答える）。
- **Adjacent expectations**:
  - `ghost-uuid`: 本 spec と後に着地した方が、3 つの一覧の括弧の中へ UUID の照合をつなぐ。括弧の中の大小を保つ直しは `ghost-uuid` が持つ。同じ `key.rs` を触るので同時に実装しない。
  - `ghost-material-metadata`: 目録の素性（`Identity`）を広げる。後に着地した方が、先に決まった素性の形に合わせる。
  - `currentghost-property-others`: `currentghost.汎用プロパティ名` の値を持つ。同じゴーストの同じ項目は、`ghostlist.current` と同じ値になることを期待する。
  - `sound-canon-tags`: 登記済みのサウンドの名前に値を出す。

## Requirements

### Requirement 1: 一覧の数と、番号・今のもので引く

**Objective:** ゴーストの作者として、入っているゴースト・起きているゴースト・入っているバルーンを数え、番号や「今のもの」で引けることを求める。一覧を順にたどる台本を areka でも動かすため。

#### Acceptance Criteria

1. When `ghostlist.count` が読まれたとき, the areka shall 入っているゴーストの数を 10 進の整数で返す。ゴーストのメニューに並ぶゴーストと同じ一覧を数え、同じフォルダ名で隠れた項目は数えない。
2. When `balloonlist.count` が読まれたとき, the areka shall 根の並びとエイリアスに入っているバルーンの数を 10 進の整数で返す。【仮の前提 Q3】ゴーストのフォルダの中のバルーンは数えず、`balloonlist` のどの引き方にも出さない。
3. When `activeghostlist.count` が読まれたとき, the areka shall 起きているゴーストの数を 10 進の整数で返す（正典に無く、SSP が答える名前）。【仮の前提 Q8】
4. When `ghostlist.index(ID)`・`balloonlist.index(ID)`・`activeghostlist.index(ID)` の項目が読まれたとき, the areka shall 0 から数えて ID 番目のゴーストまたはバルーンの値を返す。
5. The areka shall `ghostlist` と `balloonlist` をフォルダ名のバイト順に並べる（今の目録の並び）。【仮の前提 Q4】
6. The areka shall `activeghostlist` を起きた順に並べ、顔ぶれと順を MCP の `get_active_ghost_list` と同じにする。
7. When `ghostlist.current` の項目が読まれたとき, the areka shall 読んだゴースト（台本を実行した、または宛先に指された）の、`ghostlist` の中の項目の値を返す。
8. When `activeghostlist.current` の項目が読まれたとき, the areka shall 読んだゴースト自身の値を返す。
9. If ID が一覧の数以上であるか、数でない, then the areka shall 値なしで答える。
10. If 読んだゴーストが `ghostlist` に無い（ほかの項目に隠れた・フォルダが消えた）, then the areka shall `ghostlist.current` の項目を値なしで答える。
11. If `ghostlist` のように一覧だけが、または `ghostlist(名前)`・`ghostlist.index(0)` のように項目名の無い名前が読まれた, then the areka shall 値なしで答える（`activeghostlist`・`balloonlist` も同じ）。
12. If 正典に無い `balloonlist.current` の項目が読まれた, then the areka shall 値なしで答える。

### Requirement 2: 名前・本体側名・パスで引く

**Objective:** ゴーストの作者として、ゴーストやバルーンを名前やパスで指して引けることを求める。SSP 向けに書いた `ghostlist(名前)` の台本をそのまま使えるようにするため。

#### Acceptance Criteria

1. When `ghostlist(文字)` または `activeghostlist(文字)` の項目が読まれたとき, the areka shall 文字がゴースト名（descript の `name`）・本体側名（`sakura.name`）・ゴーストのフォルダの絶対パスのどれかに一致するゴーストの値を返す。
2. When `balloonlist(文字)` の項目が読まれたとき, the areka shall 文字がバルーン名（descript の `name`）かバルーンのフォルダの絶対パスに一致するバルーンの値を返す。
3. The areka shall 名前の照合で半角英字の大小だけを同じとみなす（全角英字の大小・かなの違いは別の名前）。前後の空白は削らない。丸括弧の釣り合わない名前（例 `foo:(`）は今の名前の解釈で区切れないので、名前では引けないままとする。
4. The areka shall パスの照合で、英字の大小・`\` と `/`・末尾の区切りの有無の違いを同じとみなす。
5. When 複数の項目が一致したとき, the areka shall パスが一致するもの、ゴースト名またはバルーン名が一致するもの、本体側名が一致するものの順に選び、同じ種類の中では一覧の並びの先頭を選ぶ。【仮の前提 Q2】
6. When 3 つの一覧の括弧の中が数字だけのとき（例 `ghostlist(0)`・`ghostlist(007)`・`balloonlist(2026)`）, the areka shall それを番号でなく、書かれた綴りのままの名前として照合する。番号で引けるのは `index(ID)` だけとする。【仮の前提 Q1】
7. The areka shall 6 の数字だけの名前を、桁の数にかかわらず照合し、前のゼロを落とさない（`ghostlist(007)` は名前が `7` のゴーストに一致しない）。
8. The areka shall `scope(0)` など、3 つの一覧の外の括弧の中の数字の読み方を変えない。
9. If 文字がどれにも一致しないか空である, then the areka shall 値なしで答える。
10. If 文字が相方の名前（`kero.name`）・フォルダ名だけ・descript の `id` にだけ一致する, then the areka shall 値なしで答える。【仮の前提 Q2】
11. Where `ghost-uuid` の UUID の照合が在る, the areka shall 1・2 のどれにも一致しない UUID の形の文字を UUID で照合し、同じ UUID が複数あれば並びの先頭の値を返す。

### Requirement 3: 項目の値

**Objective:** ゴーストの作者として、引いたゴーストやバルーンの名前・作者・場所などを読めることを求める。作り物の値で台詞や処理を誤らせないため、無い値は無いと分かることも求める。

#### Acceptance Criteria

1. When 3 つの一覧の項目 `name`・`craftmanw`・`craftmanurl`・`homeurl` が読まれたとき, the areka shall 引いたゴーストまたはバルーンの descript.txt の同じ名前の値を返す。
2. When `ghostlist`・`activeghostlist` の項目 `sakuraname`・`keroname` が読まれたとき, the areka shall そのゴーストの descript.txt の `sakura.name`・`kero.name` の値を返す。
3. The areka shall 正典の汎用プロパティ名に無い `craftman` も、1 と同じ決まりで答える（着地済みの `currentghost.balloon.craftman` と揃える）。
4. If 1〜3 の値が descript.txt に書かれていない, then the areka shall 空の文字列を返す（値なしにしない）。【仮の前提 Q5】
5. When 項目 `path` が読まれたとき, the areka shall フォルダの絶対パスに末尾の `\` を付けて返す。
6. When 項目 `index` が読まれたとき, the areka shall 引くのに使った一覧の中の位置を 0 から数えて返す（`ghostlist(名前).index` の答えで `ghostlist.index(ID)` を読めば同じゴーストになる）。
7. When 項目 `thumbnail` が読まれ、目録が見る場所にサムネイルの画像が在るとき, the areka shall その画像の絶対パスを返す。【仮の前提 Q6】
8. When `ghostlist` の項目 `icon` が、名前・`index(ID)`・`current` のどの引き方で読まれ、descript.txt にアイコンが書かれているとき, the areka shall そのファイルの絶対パスを返す。【仮の前提 Q6】
9. If サムネイルの画像が無い、またはアイコンが descript.txt に書かれていないかそのファイルが無い, then the areka shall 値なしで答える。
10. When `ghostlist`・`activeghostlist` の項目 `username` が、起きているゴーストについて読まれ、areka がそのゴーストの SHIORI から呼ばれ方を既に受け取っているとき, the areka shall その値を返す。読まれたことをきっかけに SHIORI へ聞かない。【仮の前提 Q7】
11. If ゴーストが起きていないか、呼ばれ方を受け取っていない, then the areka shall `username` を値なしで答える。
12. If 当てはまらないか値の元が無い項目（`menu`・`sakura.bind.menu`・`kero.bind.menu`・`char*.bind.menu`・`shiori.変数名`・`update_result`・`update_time`、`balloonlist` の `sakuraname`・`keroname`・`username`）が読まれた, then the areka shall 値なしで答える。
13. While 使用中のバルーンの descript.txt が読み込んだ後に変わっていないあいだ, the areka shall `balloonlist` の項目の値を、そのバルーンを使っているゴーストの `currentghost.balloon` の同じ名前の値と一致させる。

### Requirement 4: どの道でも同じ答え

**Objective:** ゴーストの作者と自動試験の道具として、どの道で読んでも同じ答えになることを求める。道ごとに台本を書き分けないため。

#### Acceptance Criteria

1. The areka shall 本 spec の名前を、プロパティを読む既存のすべての道（MCP の `get_property`・`\![get,property,…]`・`%property[…]`・SHIORI からの読み取り）で、同じゴーストが同じ時点に読んだとき同じ値で答える。
2. The areka shall 値なしの答えを、その道の今の「値なし」と同じ形で返す（MCP は `NG:Cannot find such property name.`・`\![get,property]` と `%property[…]` は空の文字列・SHIORI からの読み取りは着地済みの「値なし」の応答）。
3. When 複数のゴーストが起きているとき, the areka shall `current` 以外の項目を、どのゴーストが読んでも同じ値で答える。
4. If 本 spec の名前へ書き込みが行われた, then the areka shall 今の「書けない正典の名前」の扱い（断って記録に警告を残し、値を変えない）を保つ。
5. The areka shall 本 spec の名前の外（`baseware.*`・`currentghost.*`・areka 独自の名前）の今の答えを変えない。

### Requirement 5: 値の新しさと、読みが待たないこと

**Objective:** 利用者として、ゴーストを足したり起こしたりした後の台詞が今の状態に合い、読みのせいで台詞や窓が止まらないことを求める。

#### Acceptance Criteria

1. When ゴーストの起動・終了・切り替え・読み直しが終わったとき, the areka shall その後に始まる台本の `activeghostlist` の読みへ、新しい顔ぶれと順を返す。
2. When areka がゴーストまたはバルーンを入れた・更新した・書ける置き場へ写した、または根の並びかエイリアスの変更が効いたとき, the areka shall その後に始まる台本の `ghostlist`・`balloonlist` の読みへ、変わった後の一覧を返す。
3. While areka の外でフォルダが足された・消されたことが一覧にまだ映っていないあいだ, the areka shall 前の一覧の値で答えてよい。遅くとも次にゴーストが起動するか切り替わるときには映す。【仮の前提 Q9】
4. When 起動の最初の台本が本 spec の名前を読んだとき, the areka shall 値を返し、`activeghostlist` にそのゴースト自身を含める。
5. The areka shall 本 spec の名前の読みを、描画の処理・ほかのゴースト・SHIORI の返事を待たずに答える。
6. The areka shall 1 回の読みを 1 つの時点の一覧から答える（作り直しの途中の一覧を見せない）。
7. If 一覧の中のある項目の descript.txt が読めない, then the areka shall 今の目録と同じくその項目を一覧から除いて記録に警告を残し、ほかの項目の答えを変えない。

### Requirement 6: 値の元が無い枝の登記

**Objective:** 開発者として、まだ値の出ない正典の名前と、それが何を待っているかを引けることを求める。理由の分からない「値なし」を残さないため。

#### Acceptance Criteria

1. The areka shall 次の正典の名前を全部登記し、名前ごとに待っている機能を引けるようにする——`headlinelist` の 3（名前・`index(ID)`・`count`）、`pluginlist` の 5（3 と `.ext` の 2）、`history` の 12（`balloon`・`ghost`・`headline`・`plugin` × 名前・`index(ID)`・`count`）、`rateofuselist` の 24（名前・`index(順位)` × 12 の葉）、`currentghost.sound` の 3（要素名・`index(ID)`・`count`）、`activeghostlist` の `.ext` の 2。
2. The areka shall `rateofuselist` の葉を `name`・`sakuraname`・`keroname`・`boottime`・`bootminute`・`percent` と、`boottime`・`bootminute`・`percent` のそれぞれに `weekly`・`monthly` を付けた 6 つの、計 12 とする。
3. When 登記した名前が読まれたとき, the areka shall 値なしで答え、`0`・空の文字列などの作り物の値を返さない（`count` も同じ）。
4. The areka shall サウンドプロパティ名の 18 葉について、着地済みの登記（`areka-P0-sylphya-set-ledger`）をそのまま使い、2 つ目の表を作らない。
5. The areka shall `.ext` の発火の条件を登記する——`activeghostlist(…).ext.名前` の読みは相手のゴーストへ SHIORI イベント `property.get`（Reference0＝名前）、設定は `property.set`（Reference0＝名前・Reference1＝値）、`pluginlist(…).ext.名前` は同じ名前のプラグインイベント。
6. When `.ext` の名前が読み書きされたとき, the areka shall イベントを送らず、読みは値なし、書き込みは Requirement 4.4 の扱いとする。
7. The areka shall 登記した名前に値の元ができたとき、その機能の側が値を足せば読めるようになり、名前の登記をやり直さずに済むようにする。

### Requirement 7: 網羅台帳と互換の文書

**Objective:** 開発者として、どの名前に値が出て、どこが正典や SSP から離れ、残りを誰が持つかを文書から読めることを求める。

#### Acceptance Criteria

1. When 本 spec の実装が着地したとき, the areka ワークスペース shall 網羅台帳の `ghostlist` 5・`activeghostlist` 3・`balloonlist` 3 の 11 行を、実装とテストの在り処・正典の URL の証拠つきで更新する。
2. The areka ワークスペース shall 汎用プロパティ名の行のうち本 spec が値を出す 10 行（`name`・`sakuraname`・`keroname`・`craftmanw`・`craftmanurl`・`path`・`thumbnail`・`homeurl`・`index`・`username`）に、どの根で値が出てどの根で出ないかを書く。
3. The areka ワークスペース shall 値の元が無いまま残る行に待っている機能を書き、引き受ける spec が在る行はその spec へ持ち主を付け替える（サウンドの 21 行は `sound-canon-tags`、`.ext` の 4 行は `property-ipc-transport`、`menu`・`*.bind.menu` の 4 行は `currentghost-property-others`、`system.*` の 25 行は `system-property-values`）。【仮の前提 Q10】
4. The areka ワークスペース shall 正典が黙っている点の決めと SSP との違いを `doc/COMPAT_ARCHITECTURE.md` 8 節に登記する（丸括弧の釣り合わない名前・並びの順・一致の順と範囲・数字だけの括弧・descript に無い値・`path` の形・`thumbnail` と `icon`・`username`・`activeghostlist.count`・ゴーストの中のバルーン・一覧の新しさ）。
5. The areka ワークスペース shall 台帳に行の無い正典の追加（`uuid` など 2.9.35 の 4 つ）の行を足さない（正典の写しの更新は `ukadoc-catalog-refresh`、値は `ghost-uuid`）。
6. The areka ワークスペース shall 台帳の持ち主の変更と、それに合わせた `doc/ukadoc-coverage/roadmap-draft.md` の行と件数（`owner_count`）の変更を、文書だけのウェーブでは行わず、実装を始めるときに行う。

### Requirement 8: 決定論の確かめ

**Objective:** 開発者として、一覧の値と値なしの場面を、実機を待たずに確かめられることを求める。

#### Acceptance Criteria

1. The areka ワークスペース shall 中身を決めたゴーストとバルーンのフォルダで、3 つの一覧の引き方（名前・本体側名・パス・`index(ID)`・`current`・`count`）と項目ごとに、値を返す場面と値なしの場面を決定論のテストで確かめる。
2. The areka ワークスペース shall 同じ名前のゴーストが 2 つ在るときと、あるゴーストの名前が別のゴーストの本体側名と同じときに、2.5 の順で選ばれることを確かめる。
3. The areka ワークスペース shall 名前が数字だけのゴースト（`0`・`007`・32 ビットに収まらない桁数）を括弧の名前で引けることと、`scope(0)` の読みが変わらないことを確かめる。
4. The areka ワークスペース shall ゴースト 2 体が起きているときに、`activeghostlist` の順・`current` の違い・1 体が終わった後の顔ぶれを確かめ、`get_active_ghost_list` と比べる。
5. The areka ワークスペース shall ゴーストを入れた後と切り替えた後に、一覧が新しくなることを確かめる。
6. The areka ワークスペース shall 登記した名前が 6.1 の数と過不足なく一致し、どれも値なしで答え、待っている機能を持つことを確かめる。
7. The areka ワークスペース shall MCP の `get_property` と `\![get,property,…]` が同じ値を返すことを確かめる。
8. The areka ワークスペース shall 起動の最初の台本が `activeghostlist` を読んだとき、自分自身を含む値が返ること（5.4）を確かめる。

## 未決の問い（要件ディスカッションの議題）

下書きは「仮の前提」のとおりに書いた。SSP で測れるものは、議題の前に測ると決めやすい。

| # | 問い | 仮の前提 | 理由と、ほかの案 | 関わる要件 |
|---|---|---|---|---|
| Q1 | `ghostlist(0)` は番号か名前か | 名前。3 つの一覧で揃える | SSP の実測（`ghostlist(0)` は値なし・番号は `index(0)`）。測ったのは `ghostlist` だけで、`activeghostlist`・`balloonlist` は推し量り。ほかの案: 今の番号読みのまま | 2.6・2.7 |
| Q2 | 複数が一致したときの順と、照合する範囲 | パス → 名前 → 本体側名。フォルダ名だけ・相方の名前・descript の `id` は照合しない | 正典の「ID・パス・名前のどれにも一致しなかったとき」の並びに寄せた。正典は見出しに「ID」を挙げず、何の ID かも書かない。areka の `\![change,ghost]` はフォルダ名も受けるので、そろえる案もある | 2.5・2.10 |
| Q3 | ゴーストのフォルダの中のバルーンを `balloonlist` に入れるか | 入れない | brief が値の元に `list_balloons` を挙げ、どのゴーストが読んでも同じ答えになる。ただし、中のバルーンを使うゴーストは自分のバルーンを `balloonlist` で引けず、メニューの顔ぶれとも違う。ほかの案: 読んだゴーストの候補の一覧（`balloons_for`）にする。その場合は 4.3 も変える | 1.2・4.3 |
| Q4 | `ghostlist`・`balloonlist` の並び | フォルダ名のバイト順 | 今の目録の並び。SSP の並びは記録が無い | 1.5 |
| Q5 | descript に無い名前の値 | 空の文字列 | 着地済みの `currentghost.balloon` と SSP の実測（`homeurl`）に揃えた。`sakuraname`・`keroname`・ゴーストの `name` は未測。正典は `homeurl` に SHIORI などから取った値も入ることをほのめかすが、descript の値だけを返す | 3.1〜3.4 |
| Q6 | `thumbnail`・`icon` の値の形と範囲 | 画像の絶対パス・ファイルが無ければ値なし・`icon` は `ghostlist` の 3 つの引き方だけ | 正典は「対象のサムネイル。」「アイコンのパス。」だけで、`icon` は名前で引く形しか載せない。サムネイルの場所は正典の中で分かれる（「ゴースト」のページは `ghost/master`、「全体の構成」と「ネットワーク更新」のページは最上位）。areka の目録は最上位の `thumbnail.png` だけを見る。正典は jpg と pnr も許す | 3.7〜3.9 |
| Q7 | `username` を答えるか | 起動のときに受け取った値だけを答える | 相手の SHIORI へ聞くと読みが待つ（読み手の約束に反する）。起動の後で呼ばれ方が変わると古い値になる。ほかの案: 値なしの登記に留める | 3.10・3.11 |
| Q8 | 正典に無い `activeghostlist.count` を答えるか | 答える | SSP が答え、一覧をたどる台本に要る | 1.3 |
| Q9 | areka の外でのフォルダの変化をいつ映すか | 遅くとも次の起動・切り替え | 読むたびに数えるか写しを持つかは設計で決める。読むたびに数えればすぐ映るが、ゴーストが多いと読みが遅くなる | 5.3 |
| Q10 | 値の無い行の持ち主 | 引き受ける spec へ付け替え、無い行（`headlinelist`・`pluginlist`・`history`・`rateofuselist`・`shiori.変数名`・`update_*`）は待っている機能だけを書く | brief はサウンドの登記と口を本 spec に残すと書く。値の側へ渡すと、本 spec の完了の後も持ち主が生きた spec になる。`rateofuselist` は `areka-usage-stats` が代わりの候補に挙げている | 7.3 |

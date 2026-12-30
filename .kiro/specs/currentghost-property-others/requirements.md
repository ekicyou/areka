# Requirements Document

> コードの実物は **2026-12-23・本ブランチ**（`23fc674`）で確かめた。コードは型名・関数名とファイルパスで指す。
> 正典は ukadoc のプロパティの節（ukadoc の MCP・2026-12-23。写しは SSP 2.9.35 の項目まで入っている）。正典が黙っている点は、完了 spec と `doc/ssp-mcp/survey.md` に残る SSP の測りを使った。
> 測りも正典も無い点は、要件ディスカッションで決めた（末尾の表）。
> **2026-12-30 の改め**: `shell-tooltip`・`composite-shell` の着地と `ghost-uuid` の設計に合わせて、要件 5・8・9・14・15 と対象の表を直した（末尾の「2026-12-30 に決めたこと」）。

## Project Description (Input)

- **誰が困っているか**: ゴーストの台本の作者と、MCP の `get_property` でゴーストの状態を確かめる開発者。
- **今どうなっているか**: `currentghost.*` のうち、窓の矩形・倍率・モニター・バルーンの値は読める。残りの 39 項目（名前・今のサーフェス・基準の位置・シェルの一覧・カーソルの定義・運行の状態ほか）を読むと「値なし」になる。どっとさくらの実機の走行では、`currentghost.name` などが `NG:Cannot find such property name.` だった。
- **何を変えるか**: 39 項目を、動いているゴーストの今の状態から求めて読めるようにする。ツールチップの 5 項目は `shell-tooltip` が先に値を出したので、その答えを変えない。詳細は `brief.md`（最後の節「2026-12-23 棚卸60の再測定」が古い記述に優先する）。

## Introduction

SSP 向けの台本は、`currentghost.*` で自分の状態を読み、台詞や動きを変える。本 spec は、網羅台帳 `doc/ukadoc-coverage/ledger/property.toml` で持ち主が `currentghost-property-others` の 33 行と、値を読めるようにする持ち主が居ない `currentghost.seriko.sticky-window` の 1 行（今の台帳の持ち主は完了した `areka-P0-sylphya-set-ledger`）の、合わせて 34 行を受け持つ。ツールチップの 5 行は `shell-tooltip` が着地させ、台帳の持ち主もそちらである。本 spec は値を足さず、答えが変わらないことだけを確かめるので、下の表に残す。

### 対象の 39 行

「SET」は正典が書き込みを認めているかを表す。

| # | 名前（`currentghost.` を省く） | 正典の意味 | SET | 本 spec の答え | 要件 |
|---|---|---|---|---|---|
| 1 | `汎用プロパティ名` | 今のゴーストの情報 | `*.bind.menu` だけ有効 | 値あり（一部の名前は値なし） | 10 |
| 2 | `balloon.mousecursor` | バルーンの操作できる部分のカーソルファイル名 | 有効 | 値あり | 6 |
| 3 | `balloon.mousecursor.arrow` | バルーンの操作できない部分 | 有効 | 値あり | 6 |
| 4 | `balloon.mousecursor.text` | バルーンの入力ボックス | 有効 | 値あり | 6 |
| 5 | `balloon.mousecursor.wait` | 処理中で応答できないとき | 有効 | 値あり | 6 |
| 6 | `mousecursor` | ゴーストの操作できる部分（指先） | 有効 | 値あり | 6 |
| 7 | `mousecursor.arrow` | 操作できない部分（矢印） | 有効 | 値あり | 6 |
| 8 | `mousecursor.grip` | 掴んだ状態 | 有効 | 値あり | 6 |
| 9 | `mousecursor.hand` | 掴める部分 | 有効 | 値あり | 6 |
| 10 | `mousecursor.text` | 入力ボックス | 有効 | 値あり | 6 |
| 11 | `mousecursor.wait` | 処理中で応答できないとき | 有効 | 値あり | 6 |
| 12 | `scope.count` | 今有効な最大キャラ数 | — | 値あり | 2 |
| 13 | `scope(ID).animation.num` | 実行中のアニメーション ID（カンマ区切り） | 有効 | 値あり | 3 |
| 14 | `scope(ID).name` | スコープの名前（0 は `sakura.name`・1 は `kero.name`・2 以降は `char*.name`） | — | 値あり | 3 |
| 15 | `scope(ID).seriko.defaultsurface` | 既定のサーフェス | 有効 | 値あり | 3 |
| 16 | `scope(ID).surface.num` | 今のサーフェス ID | 有効（`\s[]` と同じ） | 値あり | 3 |
| 17 | `scope(ID).surface.x` | サーフェスの X 座標（CROW だけ） | — | 値あり | 4 |
| 18 | `scope(ID).surface.y` | サーフェスの Y 座標（CROW だけ） | — | 値あり | 4 |
| 19 | `scope(ID).surface(ID).rect` | 指定したサーフェスを出したときの窓の矩形（左,上,右,下） | — | 値あり | 4 |
| 20 | `scope(ID).x` | 基準点の画面の X 座標（基準点は通常サーフェスの中央下・主の画面の左上が原点） | — | 値あり | 4 |
| 21 | `scope(ID).y` | 基準点の画面の Y 座標（同上） | — | 値あり | 4 |
| 22 | `seriko.cursor.scope(ID).mouse????list.count` | カーソル定義の数 | — | 値あり | 7 |
| 23 | `seriko.cursor.scope(ID).mouse????list.index(ID2).name` | その位置の当たり判定名 | — | 値あり | 7 |
| 24 | `seriko.cursor.scope(ID).mouse????list.index(ID2).path` | その位置のカーソルファイル名（相対パス） | 有効 | 値あり | 7 |
| 25 | `seriko.cursor.scope(ID).mouse????list(当たり判定名).name` | 指定した当たり判定名そのもの | — | 値あり | 7 |
| 26 | `seriko.cursor.scope(ID).mouse????list(当たり判定名).path` | その当たり判定のカーソルファイル名（相対パス） | 有効 | 値あり | 7 |
| 27 | `seriko.surfacelist.all` | シェルで有効なサーフェス ID の全部（カンマ区切り） | — | 値あり | 5 |
| 28 | `seriko.surfacelist.defined` | そのうち `surfaces.txt` に定義のあるもの（カンマ区切り） | — | 値あり | 5 |
| 29 | `seriko.tooltip.scope(ID).textlist.count` | ツールチップ定義の数 | — | 着地済みの値（`shell-tooltip`・変えない） | 8 |
| 30 | `seriko.tooltip.scope(ID).textlist.index(ID2).name` | その位置の当たり判定名 | — | 着地済みの値（`shell-tooltip`・変えない） | 8 |
| 31 | `seriko.tooltip.scope(ID).textlist.index(ID2).text` | その位置の文字列 | 有効 | 着地済みの値（`shell-tooltip`・変えない） | 8 |
| 32 | `seriko.tooltip.scope(ID).textlist(当たり判定名).name` | 指定した当たり判定名そのもの | — | 着地済みの値（`shell-tooltip`・変えない） | 8 |
| 33 | `seriko.tooltip.scope(ID).textlist(当たり判定名).text` | その当たり判定の文字列 | 有効 | 着地済みの値（`shell-tooltip`・変えない） | 8 |
| 34 | `shelllist.count` | インストールされているシェルの数 | — | 値あり | 9 |
| 35 | `shelllist.current.汎用プロパティ名` | 今のシェルの情報 | `menu` だけ有効 | 値あり | 9 |
| 36 | `shelllist.index(ID).汎用プロパティ名` | 一覧の ID 番目のシェルの情報 | `menu` だけ有効 | 値あり | 9 |
| 37 | `shelllist(シェル名/パス).汎用プロパティ名` | 名前かパスで指したシェルの情報 | `menu` だけ有効 | 値あり | 9 |
| 38 | `status` | 今の状態（SHIORI の `Status` ヘッダ） | — | 値あり | 11 |
| 39 | `seriko.sticky-window` | くっついている窓の組（組の中はカンマ区切り・組どうしはセミコロン区切り） | 有効 | 値あり | 4 |

### 今のコードと SSP の測りで分かっていること

1. **値を出す口は在る。** 聞かれた時に登録された読み手を呼ぶ `SylphyaReader::register_pull`（`crates/areka-sylphya/src/reader.rs`）。読み手はほかのスレッドの返事を待たない約束になっている（`crates/areka-sylphya/src/pull.rs`）。`KanadeMsg::StatusQuery` へ問い合わせて待つ形は、この約束に反する。
2. **SET 有効の名前は今どれも書き込みを断る。** 鍵の表が「運行の値」と判じて `warn!` を残す（完了 `property-query-channels`）。
3. **カーソルの定義は、ファイル名を残していない。** 読み終えた後の表（`ShellCursorAssets`）はファイル名を番号に置き換え、並びも書かれた順ではない。ゴーストの `mousecursor.text`・`.wait` は、書かれていたことだけを残す。バルーンの `mousecursor` 系を読む所は無い。
4. **ツールチップの 5 項目は `shell-tooltip` が着地させた。** 値と、文字への書き込みの両方が動いている（`crates/areka-session/src/ghost_session_shell_tooltips.rs`）。定義の無いスコープの数は `0` になる。
5. **着せ替えメニューの設定**（シェルの descript の `sakura.menu` ほか）を読む所も無い。`popup-menu-shell-look` の brief は、プロパティ `sakura.bind.menu` を自分の範囲の外に置いている。
6. **SSP の測り**:

| 名前 | SSP の答え | 出どころ |
|---|---|---|
| `currentghost.name` | descript の綴りのまま | `doc/ssp-mcp/survey.md` 7.1 |
| `currentghost.path` | ゴーストのフォルダの絶対パス・末尾に `\` | 同上 |
| `currentghost.status`（何もしていないとき） | 空の文字列（値なしではない） | 同上 |
| `currentghost.scope(5).surface.num`（無いスコープ） | `-1` | 同上 |
| `currentghost.scope(0).surface.num`（`\s[-1]` の後） | `-1` | `completed/areka-P0-mcp-dump-images/research.md` |
| `currentghost.scope(0).surface.num`（無いサーフェスを指す `\s[9998]` の後） | `-1` | `completed/descript-window-keys/research.md` |
| `currentghost.icon`（descript に無い名前） | 値なし | `doc/ssp-mcp/survey.md` 7.1 |
| `currentghost.seriko.surfacelist.all` | `0,10,1000,…,2210` | `doc/ssp-mcp/survey.md` 7.1 |
| `currentghost.scope.count`（`\p[8]` で名指した後） | `9`（名指した最大の番号＋1） | `completed/extra-character-windows/research.md` |
| `currentghost.scope(0).x`・`.y`（矩形 726,610,1490,1704） | `1108`・`1704`（幅の半分・下端・物理の画素） | `completed/areka-P0-move-canon/research.md` 8.1 |
| `currentghost.scope(0／1).seriko.defaultsurface` | `1000`／`10` | `completed/descript-window-keys/research.md` |
| `ghostlist(0).name` | 値なし（括弧の中の数字は番号でなく名前） | `doc/ssp-mcp/survey.md` 7.3 |

## Boundary Context

- **In scope**:
  - 上の表のうち、本 spec の 34 行の値を求めて読めるようにすること。着地済みのツールチップの 5 行は、答えを変えないこと。
  - `currentghost.` と `currentghost.shelllist` の後に付く汎用プロパティ名のうち、どれに値を出すかの決め。
  - 網羅台帳の 34 行（`sticky-window` の持ち主の書き直しを含む）と `doc/compat-architecture.md` 8 節の更新（どちらも実装のときに行う）。
- **Out of scope**:
  - 着地済みの `currentghost.scope(ID).rect`・`.scaling`・`.currentmonitor.*` と、`currentghost.balloon.` の `scope(ID).*`・`count`・名前の値。
  - `currentghost.seriko.zorder`（`zorder-property`）・`currentghost.sound.*`（`property-catalog-lists`）。
  - 書き込みの効果（`\![set,property,…]` で面・カーソル・メニューが変わること）。着地済みのツールチップの文字への書き込みは、今のまま効く。
  - `currentghost.` の直下の汎用プロパティ名 `uuid`・`uuid_base`・`metainfo`・`githubrepo` と、その値の計算（`ghost-uuid`）。`shelllist` の下の 4 つは要件 9 の 9 で扱う。
  - `ghostlist` などほかの一覧の根（`property-catalog-lists`）・`system.*`（`system-property-values`）。
  - プロパティを読む道そのもの・カーソルの表示・シェルの切り替え・窓の配置の規則。
  - シェルの descript に書いたカーソルの鍵をカーソルの表示に使うこと（今の areka はゴーストの descript だけを使う）。
- **Adjacent expectations**:
  - `composite-shell` は、借りたサーフェスでも `surface.num` の値を `\s[…]` に渡せば同じ絵になる番号を振る。
  - `surfaces-basepos` が `point.basepos` を読むようになったら、`scope(ID).x`・`.y` もその基準点に従う。
  - `shell-tooltip` は、ツールチップの 5 項目の値と書き込みを持つ（着地済み）。
  - `ghost-uuid` は、シェルごとの `uuid`・`uuid_base`・`metainfo`・`githubrepo` の値を計算する。
  - `window-timed-directives` のとおり、倍率は時間つきの `\![set,scaling]` の途中でフレームごとに変わり、横と縦で違う値や負の値になりうる。

## Requirements

### Requirement 1: 読む道と値の形

**Objective:** 台本の作者として、正典の名前で今の状態を読みたい。SSP 向けに書いた台本を areka でもそのまま使うため。

#### Acceptance Criteria

1. When 台本または外の道具が対象の 39 項目のどれかを読んだとき, the areka shall そのゴーストの今の状態から求めた値を返す（値なしと決めた項目と場面を除く）。
2. The areka shall MCP の `get_property`・台本の `\![get,property,…]`・SHIORI の `GetProperty` で、同じ時点に同じ名前を読んだとき同じ値を返す。
3. While 2 体以上のゴーストが動いているとき, the areka shall 読んだ側（または宛先に選ばれた）ゴーストの値を返し、ほかのゴーストの値を混ぜない。
4. The areka shall 数の値を、前ゼロも空白も無い 10 進の整数の文字で返す（負の数は `-` を付ける）。
5. The areka shall 名前の半角の英字の大小を区別せず、値は書かれた綴りのまま返す。
6. The areka shall 値なしを、プロパティの既存の値なしと同じ形で答える（MCP は `NG:Cannot find such property name.`）。空の文字列は値なしと区別し、成功の答えとして返す。
7. The areka shall 対象の 39 項目の外の名前（着地済みの `rect`・`scaling`・`currentmonitor.*`・`balloon.*` の値ほか）の答えを変えない。

### Requirement 2: スコープの数え方と `scope.count`

**Objective:** 台本の作者として、どのスコープが在り、無いスコープにどう答えるかを知りたい。作り物の値で台本の判断を誤らないようにするため。

#### Acceptance Criteria

1. The areka shall `scope(ID)` の ID を、キャラクターの窓を持つスコープ（本体 0・相方 1・3 人目以降は 2 以上・台本の名指しで後から足したものを含む）の番号として読む。
2. When ID に前ゼロが付いているとき（例 `scope(00)`）, the areka shall 前ゼロを外した番号と同じ値を返す。
3. If ID が数でないか空のとき, the areka shall 値なしで答える。
4. If ID のスコープが無いか負の数のとき, the areka shall `surface.num` には `-1` を返し、`name`・`seriko.defaultsurface`・`animation.num`・`x`・`y`・`surface.x`・`surface.y`・`surface(ID).rect` には値なしで答える。
5. When `currentghost.scope.count` が読まれたとき, the areka shall 窓を持つスコープの最大の番号に 1 を足した数を返す（スコープが 0・1・5 なら `6`）。
6. When スコープが足されたか外されたとき, the areka shall その後の読みに新しい顔ぶれを反映する。

### Requirement 3: スコープの名前・サーフェス・アニメーション

**Objective:** 台本の作者として、それぞれのキャラクターの名前と、今出ている絵と動きを読みたい。今の姿に合わせて次の台詞や表情を選ぶため。

#### Acceptance Criteria

1. When `scope(ID).name` が読まれたとき, the areka shall 今のゴーストの descript の `sakura.name`（ID 0）・`kero.name`（ID 1）・`char<ID>.name`（ID 2 以上）の値を返す。
2. If スコープは在るが descript に名前が書かれていないとき, the areka shall 空の文字列を返し、窓の題の既定の文字（`areka`）を返さない。
3. When `scope(ID).surface.num` が読まれたとき, the areka shall そのスコープに今出ているサーフェスの ID を返す。別名で選んだサーフェスでは、別名でなく実際に出たサーフェスの ID を返す。
4. The areka shall `surface.num` で返した値を同じスコープの `\s[…]` に渡したとき、同じ絵が出る値を返す。ただし、返す番号そのものが別名の鍵でもあるシェル（例: `10` を `500` へ、`500` を `700` へ向けたシェルの `500`）は例外とし、実際に出ているサーフェスの ID を返す。
5. While スコープのサーフェスが隠れているとき（`\s[-1]` の後）と、そのスコープがまだ一度もサーフェスを出していないとき, the areka shall `surface.num` に `-1` を返す。
6. When 同じ台本の中で `\s[…]` の直後に `\![get,property,…]` が `surface.num` を読んだとき, the areka shall 表示のフレームを待たずに新しいサーフェスの ID を返す。
7. If `\s[…]` が今のシェルに無いサーフェスを指したとき, the areka shall `surface.num` に、その後に画面へ出ているサーフェスの ID を返す（今の areka は表示を変えないので前の値になる）。無いサーフェスの扱いは `seriko-missing-surface-default` が決め、本項目はその結果に従う。
8. When `scope(ID).seriko.defaultsurface` が読まれたとき, the areka shall そのスコープに areka が使っている既定のサーフェスの ID を返す（descript に書かれた値。無ければ組み込みの既定＝本体は 0、ほかは 10）。
9. When `scope(ID).animation.num` が読まれたとき, the areka shall 読んだ瞬間にそのスコープに今出ているサーフェスに直に書かれたアニメーションのうち、再生中のものの ID を、小さい順にカンマ区切り（空白なし）で返す。
10. The areka shall 着ているだけで動いていない着せ替え・部品として重ねた別のサーフェスのアニメーション・バルーンのアニメーションを `animation.num` に入れない。
11. If 再生中のアニメーションが 1 つも無いとき, the areka shall `animation.num` に空の文字列を返す。

### Requirement 4: キャラクターの位置

**Objective:** 台本の作者として、キャラクターが画面のどこに立っているかと、表情を変えたら窓がどこへ来るかを読みたい。画面の端や相方との間を考えて動かすため。

#### Acceptance Criteria

1. When `scope(ID).x`・`.y` が読まれたとき, the areka shall そのスコープの基準点の座標を返す。基準点は、`\![move]` が使う基準位置（今は窓の幅の半分・下端）と同じ点にする。
2. The areka shall 本要件の座標を、`currentghost.scope(ID).rect` と同じ系（物理の画素・主の画面の左上が原点の仮想画面の座標）で返す。主の画面の左や上に居るときは負の数になる。
3. The areka shall 同じ時点に読んだ `rect` と `x`・`y` を食い違わせない（矩形 726,610,1490,1704 なら `x` は `1108`・`y` は `1704`）。
4. When `scope(ID).surface.x`・`.surface.y` が読まれたとき, the areka shall 同じ時点の `rect` の左・上と同じ数を返す。
5. When `scope(ID).surface(ID2).rect` が読まれたとき, the areka shall そのスコープで `\s[ID2]` を今出したときの窓の矩形を、今の位置と倍率から求めて `左,上,右,下` で返す。ID2 が別名の鍵でもあるときは、`\s[ID2]` が実際に出すサーフェスの大きさで求める。起動の並べ直しが済む前と、後から足したスコープの初めての表示では、値は返すが実際の窓との一致は約束しない。
6. When `surface(ID2).rect` を読んだ直後に、ほかの動きを挟まず `\s[ID2]` を出し、窓がお座りの位置合わせを使っておらず、画面の外からの引き戻しも作業領域の中への寄せ（自由な揃え方で既定の位置に居る窓が大きくなったときに起きる）も起きず、起動の並べ直しと、後から足したスコープの初めての表示が済んでいるとき, the areka shall 読んだ値と同じ矩形にキャラクターの窓を置く。
7. The areka shall `surface(ID2).rect` の読みで、表示・窓の位置・`surface.num` を変えない。
8. If ID2 のサーフェスが今のシェルに無いか、ID2 が数でないとき, the areka shall `surface(ID2).rect` に値なしで答える。
9. While サーフェスが隠れているとき, the areka shall 位置の 5 項目を、隠れる前と同じ窓の位置から答える（`rect` の今の答え方と同じ）。
10. If 窓がまだ作られていないか、OS から窓の位置を読めなかったとき, the areka shall 位置の 5 項目に値なしで答える。
11. When `seriko.sticky-window` が読まれたとき, the areka shall 今くっついている窓の組（台本の `\![set,sticky-window,…]` とシェルの descript のどちらで作られた組も）を、組の中はスコープ ID の小さい順にカンマ区切り、組どうしは作られた順にセミコロン区切りで返す（例 `0,1;2,3`）。
12. If くっついている窓の組が 1 つも無いとき, the areka shall `seriko.sticky-window` に値なしで答える（正典のとおり）。
13. If ID2 のサーフェスを出すと画面の外からの引き戻しか作業領域の中への寄せが起きるとき, the areka shall `surface(ID2).rect` に、引き戻しと寄せをする前の矩形を返す（台本が画面からはみ出すかを調べられるようにする）。
14. While スコープの窓がお座りの位置合わせを使っているとき, the areka shall `surface(ID2).rect` に値なしで答える（位置が相手の窓の動きで決まり、先に求められないため）。

### Requirement 5: サーフェスの一覧

**Objective:** 台本の作者として、今のシェルに在るサーフェスの番号を読みたい。シェルに無い表情を選ばないようにするため。

#### Acceptance Criteria

1. When `seriko.surfacelist.all` が読まれたとき, the areka shall 今のシェルで `\s[番号]` が出せるサーフェスの ID を全部、重複なく小さい順にカンマ区切り（空白なし）で返す。画像ファイルだけで在るサーフェスと、合成シェルがほかのシェルから借りて番号を割り当てたサーフェスも入れる。
2. When `seriko.surfacelist.defined` が読まれたとき, the areka shall `all` のうち `surfaces.txt` に定義のあるものだけを、同じ並びと形で返す。`surface.append` だけで定義が足されたサーフェスと、借りた相手の `surfaces.txt` に定義のあるサーフェスも入れる。
3. The areka shall サーフェスの別名（`surface.alias` の鍵）を、どちらの一覧にも入れない。
4. If 当てはまるサーフェスが 1 つも無いとき, the areka shall 空の文字列を返す。

### Requirement 6: カーソルの定義

**Objective:** 台本の作者として、ゴーストとバルーンに定義されたカーソルのファイル名を読みたい。書き換える前の定義を知るため。

#### Acceptance Criteria

1. When `currentghost.mousecursor`・`.arrow`・`.hand`・`.grip`・`.text`・`.wait` のどれかが読まれたとき, the areka shall 今のゴーストの descript に書かれた対応する値を、書かれた綴りのまま（相対のファイル名または `system:名前`）返す。
2. When `currentghost.mousecursor` が読まれ、descript に新しい綴り `mousecursor` が無く古い綴り `cursor` が在るとき, the areka shall `cursor` の値を返す。両方在れば `mousecursor` の値を返す。
3. When `currentghost.balloon.mousecursor`・`.arrow`・`.text`・`.wait` のどれかが読まれたとき, the areka shall 今のバルーンの descript に書かれた対応する値を、1 と 2 と同じ決まりで返す。
4. If 対応する値が書かれていないとき, the areka shall 空の文字列を返し、既定のカーソルの名前を代わりに返さない。
5. If 書かれた値を areka がカーソルとして使えないとき（形が読めない・ファイルが無い）, the areka shall それでも書かれた綴りのまま返す。
6. The areka shall `.text`・`.wait` とバルーンの 4 項目に値を返すことを理由に、カーソルの表示を変えない。

### Requirement 7: 当たり判定ごとのカーソルの定義

**Objective:** 台本の作者として、シェルの当たり判定ごとに定義されたカーソルを読みたい。どの部位に専用のカーソルが在るかを確かめるため。

#### Acceptance Criteria

1. The areka shall `seriko.cursor.scope(ID).` の後の `mouseuplist`・`mousedownlist`・`mousehoverlist`・`mousewheellist` を、`surfaces.txt` のカーソル定義の `mouseup*`・`mousedown*`・`mousehover*`・`mousewheel*` の行にそれぞれ対応させる。
2. When `….count` が読まれたとき, the areka shall そのスコープのその場面の、行として読めた定義の数を返す。カーソルのファイルが在るかどうかは数に影響しない。定義が無ければ `0` を返す。
3. The areka shall 一覧の位置 `index(ID2)` を 0 から数え、定義が `surfaces.txt` に書かれた順に並べる。同じ当たり判定名の行が複数あるときは、areka が使う後の行だけを、その行の位置に並べる。
4. When `….index(ID2).name`・`….index(ID2).path` が読まれたとき, the areka shall その位置の定義の当たり判定名と、書かれた綴りのままのカーソルの値（相対のファイル名または `system:名前`）を返す。
5. When `…list(当たり判定名).name`・`…list(当たり判定名).path` が読まれたとき, the areka shall 半角の英字の大小を区別せずに定義を探し、`name` には `surfaces.txt` に書かれた綴りの当たり判定名を、`path` には 4 と同じ値を返す。大小だけが違う行が複数当たるときは、先に並ぶ行を選ぶ。
6. When 括弧の中が数字だけのとき（例 `mouseuplist(0)`）, the areka shall 番号でなく当たり判定名として読む（SSP の `ghostlist(0)` の読み方と同じ）。前ゼロの有無は区別しない。
7. If 位置が範囲の外か、名前に当たる定義が無いとき, the areka shall 値なしで答える。
8. If スコープ ID が今のゴーストに無いとき, the areka shall 5 項目に値なしで答える。
9. If 正典に無い一覧の名前（`mouserightdownlist` ほか）が読まれたとき, the areka shall 値なしで答える。

### Requirement 8: ツールチップの 5 項目

**Objective:** 台本の作者として、すでに読めるツールチップの値が、本 spec の後も変わらないことを求める。動いている台本を壊さないため。

#### Acceptance Criteria

1. When `seriko.tooltip.scope(ID).` の 5 項目（表の 29〜33）のどれかが読まれたとき, the areka shall `shell-tooltip` が着地させた答えをそのまま返す。
2. The areka shall 5 項目に別の読み手を登録せず、定義の無いスコープの `textlist.count` に `0` を返す今の答えも、文字への書き込みの今の効き方も変えない。
3. The areka ワークスペース shall 網羅台帳の 5 行の持ち主を `shell-tooltip` のままにし、行の状態と説明を変えない。

### Requirement 9: シェルの一覧

**Objective:** 台本の作者として、入っているシェルとその名前・作者・場所を読みたい。着替えを勧める台詞をシェルに合わせて作るため。

#### Acceptance Criteria

1. The areka shall `currentghost.shelllist` の並びを、今のゴーストで選べるシェル（結び付けられたエイリアスとゴーストの中のシェルをフォルダ名の順に、その後ろに最上位の `shell/` のシェル）とし、右クリックメニューの「シェル」と同じ順にする。
2. The areka shall メニューに出さないシェル（descript の `menu,hidden`）も一覧に入れる。
3. The areka shall 同じフォルダ名で隠れて選べないシェルと、`descript.txt` の無いフォルダを一覧に入れない。
4. When `shelllist.count` が読まれたとき, the areka shall 一覧のシェルの数を返す。
5. When `shelllist.index(ID).名前` が読まれたとき, the areka shall 0 から数えて ID 番目のシェルの値を返す。範囲の外なら値なしで答える。
6. When `shelllist(シェル名/パス).名前` が読まれたとき, the areka shall フォルダの絶対パス・フォルダ名・descript の `name` の順に、半角の英字の大小を区別せずに一覧を探し、最初に当たったシェルの値を返す（正典の例 `shelllist(master)`・`shelllist(ULTIMATE FORM)` のどちらも引ける）。パスは末尾の `\` の有無を問わない。当たらなければ値なしで答える。
7. When 括弧の中が数字だけのとき, the areka shall 番号でなくシェル名として探す。前ゼロの有無は区別しない（`shelllist(007)` は `7` という名前のシェルにも当たる）。
8. When `shelllist.current.名前` が読まれたとき, the areka shall 今着ているシェルの値を返す。メニューに出さないシェルを着ているときも同じにする。
9. The areka shall シェルに付く汎用プロパティ名のうち、`name`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl`・`path`・`index`・`menu` に値を返す。`craftman` は正典の汎用プロパティ名に無いが、着地済みの `currentghost.balloon.craftman` に揃えて足す。Where `ghost-uuid` が先に着地している, the areka shall `uuid`・`uuid_base`・`metainfo`・`githubrepo` にも、`ghost-uuid` が計算した値を返す。書かれていないときと UUID を持たないときは、`ghost-uuid` の決めと同じ値なしにする。
10. The areka shall `path` をシェルのフォルダの絶対パスの末尾に `\` を付けた形で、`index` を一覧の位置（0 から）で、`menu` をメニューに出さないシェルなら `hidden`・それ以外なら空の文字列で返す。
11. If `name`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl` がシェルの descript に書かれていないとき, the areka shall 空の文字列を返す（`currentghost.balloon.` の着地済みの決めと同じ）。
12. If 9 に無い名前が読まれたとき, the areka shall 値なしで答える。`ghost-uuid` が着地していない間は、`uuid` など 4 つの名前もこれに当たる。
13. When シェルのインストール・シェルのエイリアスの変更・ゴーストを探す場所の変更・ゴーストの切り替え・読み直しのどれかが終わったとき, the areka shall 動いているどのゴーストの読みにも、その後は新しい一覧を返す。利用者がフォルダを直に足し引きした分は、次の読み直しまで反映されなくてよい。

### Requirement 10: ゴースト自身の情報（`currentghost.汎用プロパティ名`）

**Objective:** 台本の作者と外の道具として、今のゴーストの名前・作者・場所を読みたい。どのゴーストを相手にしているかを確かめるため。

#### Acceptance Criteria

1. When `currentghost.` の後に `name`・`sakuraname`・`keroname`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl` のどれかが付いた名前が読まれたとき, the areka shall 今のゴーストの descript の対応する値（`sakuraname` は `sakura.name`、`keroname` は `kero.name`）を返す。
2. If 1 の値が descript に書かれていないとき, the areka shall 空の文字列を返す。
3. When `currentghost.path` が読まれたとき, the areka shall ゴーストのフォルダの絶対パスの末尾に `\` を付けて返す。
4. The areka shall 同じ時点に読んだ `currentghost.sakuraname` と `currentghost.scope(0).name`、`currentghost.keroname` と `currentghost.scope(1).name`（相方が居るとき）に同じ値を返す。
5. When `currentghost.username` が読まれ、ゴーストが SHIORI リソース `username` に値を答えているとき, the areka shall その値を返す。答えていなければ、`%username` の既定の文字を返さずに値なしで答える。
6. When `currentghost.sakura.bind.menu`・`.kero.bind.menu`・`.char<番号>.bind.menu` が読まれたとき, the areka shall 今のシェルの descript の `sakura.menu`・`kero.menu`・`char<番号>.menu` が `hidden` なら `hidden`、`auto` なら `auto`、それ以外と書かれていないときは `none` を返す。
7. If `bind.menu` の指すスコープが今のゴーストに無いとき, the areka shall 値なしで答える。
8. If `thumbnail`・`update_result`・`update_time`・`index`・`shiori.変数名`・`menu` が `currentghost.` の直下で読まれたとき, the areka shall 値なしで答える。

### Requirement 11: 運行の状態（`currentghost.status`）

**Objective:** 台本の作者と自動試験の道具として、ゴーストが今話しているか・選択を待っているかを読みたい。SHIORI が受け取る `Status` と同じ判断をするため。

#### Acceptance Criteria

1. When `currentghost.status` が読まれたとき, the areka shall その時点で SHIORI へ要求を送るなら付ける `Status` ヘッダの値と同じ語・同じ並びの文字列を返す。
2. While どの状態にも当たらないとき（`Status` ヘッダを付けないとき）, the areka shall 空の文字列を返す（SSP の答えと同じ）。
3. The areka shall MCP の `get_status` だけが使う語 `scriptbusy` を `currentghost.status` に入れない。台本の再生中と読み直しの間も同じにする。
4. When トークの始まりと終わり・選択待ち・中断の禁止・通信・見えているバルーンのどれかが変わったとき, the areka shall その後の読みに新しい状態を返す。トークの台本が最初に読んだときから `talking` を含める。
5. While SHIORI が応答に時間をかけているとき, the areka shall 応答を待たずに、最後に決まった状態を返す。

### Requirement 12: 値の新しさと読みの速さ

**Objective:** 台本の作者として、ゴーストやシェルを替えた後に古い値が残らず、読みで台本が止まらないことを求める。

#### Acceptance Criteria

1. When シェルの切り替えが終わったとき, the areka shall `shelllist.current.*`・`surfacelist.*`・`seriko.cursor.*`・`*.bind.menu`・`surface(ID).rect` を新しいシェルの値で返す。
2. When バルーンの切り替えが終わったとき, the areka shall `balloon.mousecursor` の 4 項目を新しいバルーンの値で返す。
3. When ゴーストの切り替えか読み直しが終わったとき, the areka shall 対象の項目を全部新しい値で返し、前のゴーストの値を残さない。
4. When 起動の最初の台本（`OnBoot` の応答ほか）が対象の項目を読んだとき, the areka shall 起動のときから在るスコープについて、位置の項目を除いて値を返し、窓の準備を待って値なしにしない。位置の項目は、窓が作られるまで値なしで答える（要件 4 の 10）。
5. The areka shall 対象の項目の読みを、描画・SHIORI・運行のどのスレッドの返事も待たずに答える。
6. While 時間つきの `\![move]` か `\![set,scaling]` の途中のとき, the areka shall 位置の項目を、読んだ時点の位置と大きさから答える。
7. The areka shall `%property[…]` の値を台本を組む時点で決める今の決まりを変えない（同じ台本の前の方の `\s[…]` は `%property[…]` に映らない）。

### Requirement 13: 書き込みの扱い

**Objective:** 台本の作者として、書き込んでも効かない項目が、効いたように見えないことを求める。読んだ値を実際の状態として信じるため。

#### Acceptance Criteria

1. If 正典が SET を認める項目（着地済みのツールチップの文字を除く）へ書き込みが来たとき, the areka shall 今と同じく書き込みを断って警告の記録を 1 件残し、状態も読める値も変えない。
2. When 断った書き込みの後に同じ項目が読まれたとき, the areka shall 書こうとした値でなく実際の状態の値を返す。
3. If 正典が SET を定めていない項目へ書き込みが来たとき, the areka shall 今の「書けない名前」の扱いを変えない。

### Requirement 14: 台帳と互換の文書

**Objective:** 開発者として、どの項目が読めて、どこが正典や SSP と違い、残りを誰が持つかを文書から読みたい。

#### Acceptance Criteria

1. When 本 spec の実装が終わったとき, the areka ワークスペース shall 網羅台帳の本 spec の 34 行を実際の状態に書き直し、証拠を付ける。
2. When 本 spec の実装が終わったとき, the areka ワークスペース shall `doc/compat-architecture.md` 8 節に、正典が黙っている点への決めを書く。少なくとも、無いスコープの答え・`scope.count` の数え方・`surface.x`／`.y` の意味・`animation.num` に入れるもの・カーソル一覧の並び・シェルの一覧の範囲と引き方・書かれていない値の空の文字列・値なしと決めた汎用プロパティ名・SET を断ること・`surface(ID).rect` の引き戻し・寄せ・お座りの扱い・`surface.num` の別名の例外・無いサーフェスを指した後の `surface.num`（SSP は `-1`）・前ゼロを区別しないこと・descript に無い `icon` への SSP の答えが値なしだったこと・合成シェルの借りたサーフェスを 2 つの一覧に入れることを含める。
3. While 本 spec が文書だけのウェーブに在る間, the areka ワークスペース shall 台帳・`doc/`・ソースを書き換えず、台帳の登記を実装の始まりに行う。
4. The areka ワークスペース shall 「値を出すのは `baseware` と `currentghost` の一部だけ」という語彙の表の説明を、実装の後の状態に合わせる。

### Requirement 15: 決定論の確かめ

**Objective:** 開発者として、39 項目の答えを実機を使わずに確かめたい。

#### Acceptance Criteria

1. The areka ワークスペース shall 39 項目のそれぞれについて、値を返す場面と値なし（または空の文字列・`-1`）の場面を決定論のテストで確かめる。ツールチップの 5 項目は、着地済みの答えを期待にする。
2. The areka ワークスペース shall スコープ 2 つのゴーストと、番号の飛んだスコープ（0・1・5）を持つゴーストで、スコープごとの値と `scope.count` を確かめる。
3. The areka ワークスペース shall 同じ台本の `\s[…]` の直後の `surface.num` と、`surface.num` の値を `\s[…]` に渡すと同じサーフェスになることを確かめる。
4. The areka ワークスペース shall `surface(ID).rect` の答えと、その後にそのサーフェスを出したときの窓の矩形が、要件 4 の 6 の場面で一致することと、引き戻し・寄せ・お座りの場面の答え（要件 4 の 13・14）を確かめる。
5. The areka ワークスペース shall シェル・バルーン・ゴーストの切り替えと読み直しの後に、前の値が残らないことを確かめる。
6. The areka ワークスペース shall MCP の `get_property` と台本の読む道が同じ値を返すことを確かめる。
7. The areka ワークスペース shall `currentghost.name` と `currentghost.status` が値なしになると書いた今のテスト 3 本（`crates/areka/src/mcp/get_property_tests.rs` の 2 本・`crates/areka/src/mcp/get_status_reload_tests.rs` の 1 本）を、値を返す期待へ書き直す。`status` の 2 本は `scriptbusy` が入らないことを引き続き確かめる。
8. The areka ワークスペース shall 着地済みの `currentghost.*` の項目のテストを、期待を変えずに通す。

## 要件ディスカッションで決めたこと（2026-12-23・開発者の裁定）

| # | 議題 | 決め |
|---|---|---|
| 1 | `scope(ID).surface(ID2).rect` | 別の spec に分けず、本 spec で行う（開発者「スペックは分けるべきではない」）。読んだ値と実際の窓の一致を約束する場面は要件 4 の 6、引き戻しとお座りの答えは要件 4 の 13・14 |
| 2 | `seriko.sticky-window` | 本 spec に加える（読みだけ） |
| 3 | SET 有効の項目への書き込み | 断るまま。読みは実際の状態だけを返す。`brief.md` の「値の保持」は採らない |
| 4 | `surface.x`・`.y` | 窓の左・上 |
| 5 | 「無い」ときの答え | 無いスコープ・シェル・サーフェスは値なし（`surface.num` だけ `-1`）。descript に書かれていない値は、着地済みの `currentghost.balloon.` に揃えて空の文字列 |
| 6 | 番号が別名の鍵でもあるサーフェス | 実際に出ている ID を返し、「渡せば同じ絵」の例外にする |
| 7 | `animation.num` | 今のサーフェスに直に書かれた、再生中のものだけ。`\i[…]` の直後の読みに映ることは約束しない |
| 8 | カーソルの定義 | ファイルの有無を見ず、書かれた綴りを返す。一覧は書かれた順・0 から |
| 9 | シェルの一覧 | 最上位の `shell/` のシェルと隠しシェルも入れる。フォルダを直に足し引きした分は、次の読み直しで映る |
| 10 | ゴースト自身の情報 | `username` と `*.bind.menu` は返す。`thumbnail`・`update_*`・`index`・`shiori.変数名`・`menu` は値なし（`property-catalog-lists` に任せる）。`homeurl` は descript の値だけを返す |
| 11 | ツールチップ・`surface.append` だけのサーフェス | ツールチップの 5 項目は `shell-tooltip` に任せる（着地したので、値なしの決めは 2026-12-30 に改めた）。`surface.append` だけのサーフェスは `defined` に入れる |

`shelllist` と `ghostlist` の引き方は、`property-catalog-lists` の設計で揃える。

## 2026-12-30 に決めたこと（親セッションからの確定の知らせ）

| # | 議題 | 決め |
|---|---|---|
| 1 | 要件 8（ツールチップの 5 項目） | 着地した `shell-tooltip` の値を変えない。値なし・`0` を返さない、という前の決めは取り下げる |
| 2 | `shelllist` の `uuid` など 4 つの名前 | `ghost-uuid` が先に着地していれば出す。着地していなければ値なし |
| 3 | 合成シェルの借りたサーフェス | `surfacelist.all` に入れ、定義が在れば `defined` にも入れる |

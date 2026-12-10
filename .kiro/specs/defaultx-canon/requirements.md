# Requirements Document

## Project Description (Input)

ゴーストの作者（とそのゴーストを areka で動かす利用者）は、descript.txt（ゴースト・シェル）や SHIORI リソースに書いた既定位置のキー `sakura.defaultx`・`kero.defaultx`・`char*.defaultx`（と `defaultleft`・`defaulty`・`defaulttop`）が、ukadoc に書かれたとおりの位置に窓を出すことを期待している。今の状況: areka は `defaultx` を「鎖の前の窓（本体は作業領域の右端）から左へ空ける量」と読んでいる（完了した `areka-P0-window-placement` 要件 2.10・`areka-P0-scope-chain-gap` 要件 2.8）。ukadoc（SSP 2.9.13 の版）は、`defaultx` をプライマリモニタの左上を原点とする画面の X 座標（サーフェスの基準点を置く位置）、負の値を作業領域の右端からの距離、`-0` を右端そのもの、`--100` を負の座標そのものと書く。値の読み（`-0` と `--100`）も、SHIORI リソースの同じ語も、Free の原点（作業領域の左上）も ukadoc と違う。さらに `audit-placement-core` が置いた鎖の決まり（`crates/areka-placement/src/chain_rule.rs` の ⑵ の「隙間」）と裁定 485・494・513・514 は、今の読みの上に立っている。変えたいこと: 4 つのキーの読みが ukadoc に合い、鎖の決まりとそれを使う道（既定の並び・起動の確定・印の保存・拡大率の後の詰め直し・追随の作業領域への寄せ）と裁定が新しい読みで決め直され、今までのゴースト（emo2 ほか）の見え方の変化が分かっていて開発者が承認し、読みの変化が壊れたら落ちる決定論のテストがあり、全体テストが緑であること。

## Introduction

この文書は、既定位置のキー（`defaultx`・`defaultleft`・`defaulty`・`defaulttop`。接頭辞は `sakura.`・`kero.`・`char*.`）の読みを ukadoc に合わせ、その読みの上に立つ鎖の決まりと裁定を決め直すための要件を定める。区分は B（ukadoc と食い違うバグ）、版は v0.3.0、ウェーブは C39（2026-12-09 棚卸54）。

行の番号は brief の「2026-12-09 棚卸54の再測定」（`main` `57d06c26`）のもので、設計の段で `main` で測り直す。

この spec は 1 本で進める（ギャップ分析の見立ては 18〜24 タスクで、30 タスクの上限の内。SHIORI リソースの段も含める）。

### 根拠（ukadoc と SSP の更新履歴）

要件の段の最初の確かめ（brief の Approach）の結果。SSP の振る舞いは参考で、正しいとは限らない（brief の Constraints）。

| 印 | 出典 | 原文（短い引用） | 読み |
|---|---|---|---|
| K1 | SHIORI リソース `sakura.defaultx` https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#sakura.defaultx | 「サーフェスの基準点(通常はサーフェスの中央下)をこの位置に置く」「プライマリモニタの左上を原点とするスクリーン座標」「-0は右端そのもの。[2.9.13]」「--100のように-を2つ重ねる」「X座標はその設定で決まるため無効」 | 画面の座標・基準点・負は作業領域の右端から・`-0`・`--`・左端／右端に沿う設定では無効・記憶が無いときに使う・指定が無ければ「プライマリモニタの作業領域の右下」 |
| K2 | SHIORI リソース `sakura.defaultleft` https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#sakura.defaultleft | 「キャラクターウィンドウの左端をこの位置に置く」「作業領域の右端から、キャラクターの右端までの距離」 | 窓の左端・負は右の余白・`-0` は右端にぴったり |
| K3 | SHIORI リソース `sakura.defaulty`・`sakura.defaulttop` https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#sakura.defaulty | 「負の値は、プライマリモニタの作業領域の下端からの距離」「上端/下端に沿って表示する設定のときは…無効(自由移動モードなどのときに有効)」 | Y の軸も同じ形。`defaulttop` は窓の上端・負は下の余白 |
| K4 | `kero.defaultx`・`char*.defaultx`・`kero.defaulty` https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#kero.defaultx ・ https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#char-star-.defaultx ・ https://ukatech.shillest.net/ukadoc-spec/list_shiori_resource.html#kero.defaulty | 「どれも指定しなければ、本体側の左隣に置かれる」「1つ前のキャラクターの左隣に置かれる」「本体側と同じ高さに置かれる」「char0・char1は、sakura・keroの指定が無いときに使われる」 | 指定の無いスコープは前のキャラクターの左隣・同じ高さ |
| K5 | descript `sakura.defaultx` https://ukatech.shillest.net/ukadoc-spec/descript_shell.html#sakura.defaultx （ゴースト側 https://ukatech.shillest.net/ukadoc-spec/descript_ghost.html#sakura.defaultx ） | 「優先順位はSHIORIリソース＞シェル側のdescript.txt(これ)＞ゴースト側のdescript.txt」 | 書式と意味は SHIORI リソースと同じ。同じ descript では `defaultx` ＞ `defaultleft` |
| K6 | プロパティ `currentghost.scope(ID).x` https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html#currentghost.scope-ID-.x | 「サーフェスの基準点のスクリーンにおけるX座標」 | 基準点の座標系はプロパティと同じ（プロパティ自体は兄弟 spec の持ち物） |
| K7 | `point.basepos.x` https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#point.basepos.x | 「既定値: サーフェスの中心(幅÷2)」 | 基準点の既定。宣言された `point.basepos` は `surfaces-basepos` の持ち物 |
| H1 | ukadoc の書き直し（旧リポジトリ `ukatech/ukadoc` の commit `352ba3b36b`・2026-10-12「既定位置 defaultx / defaulty / defaultleft / defaulttop の説明を書き直し…[2.9.13]」） | 書き直しの前の descript の項は「本体側の画像ベースX座標」（既定値「画像中央X座標」）。commit の文は「descript.txt の defaultx / defaulty は 2.9.13 から有効」 | 2.9.13 より前の ukadoc は、descript の `defaultx` を画面の座標として書いていなかった。今の `ukatech/ukadoc-spec` の履歴は 2026-10-24 の Markdown への移し替えから始まり、その後の変更は書式の一本化と推敲だけ |
| H2 | SSP の更新履歴（2.9.13・2026-10-12 https://changelog.de10.moe/entry/2026/10/12/150846 ） | 「ゴースト/シェルのdescript.txtに書いた sakura.defaultx / defaulty(kero・char*も)を読むようにした」・「既定位置 defaultx / defaulty / defaultleft / defaulttop に負の値を指定すると、プライマリモニタの作業領域の右端/下端からの位置になるようにした」 | SSP 2.9.13 より前は、descript の `defaultx` を読んでいなかった |
| H3 | SSP の更新履歴（2008-04-20 の記事・同じサイトの検索で `defaultx`） | 「defaultleft/defaulttopと異なり、画像の「ベース座標」(標準はX中央/Y下端)を基準とする指定です」 | SHIORI リソースの `defaultx` が基準点を置く画面の座標であることは 2008 年から変わらない |

**この確かめから分かったこと**:

- `areka-P0-scope-chain-gap` の SSP の測り（2026-08-11・`ssp-oracle-notes.md`）は SSP 2.9.13（2026-10-12）より前の版だった。その版は descript の `defaultx` を読まない（H2）。emo2 の `sakura.defaultx,0`・`kero.defaultx,0` で本体が右端に付いたのは、SSP が値を読まずに既定（作業領域の右下）へ置いたからと読める。「`defaultx=0` の右端基準の読みは SSP と一致」は、値を読まない版との一致だった。
- 今の ukadoc の読みでは、emo2 のシェルの `sakura.defaultx,0` は「基準点を画面の X 座標 0 に置く」になる。本体も相方も画面の左端（作業領域へ収めた位置）に出て、2 つが重なる。emo2 の側でこの 2 行を外してもらう（決め A）。

## Boundary Context

- **In scope**:
  - 4 つのキーの値の読み（`-0`・`--N`・負の値・読めない値）と優先の順（SHIORI リソース＞シェルの descript＞ゴーストの descript・同じ層では `defaultx` ＞ `defaultleft`・`defaulty` ＞ `defaulttop`・`sakura`／`kero` ＞ `char0`／`char1`）。
  - 既定位置の解き（基準点か窓の端か・原点・辺に沿う設定のときの無効・指定の無いスコープの左隣と同じ高さ）。Free の原点の読み直しを含む。
  - SHIORI リソースの同じ語を既定位置に使うこと。
  - 鎖の決まりの ⑵（隙間）と、それを使う道（既定の並び・起動の確定・隣り合いの印の保存・拡大率の後の詰め直し・追随の作業領域への寄せの `JoinLeftOffset`・記憶の戻し）の決め直し。
  - 裁定 485・494（⑵⑶）・513・514 と、完了した spec の要件（`areka-P0-window-placement` 2.10・`areka-P0-scope-chain-gap` 2.8）の開け直し（要件の討議で開発者の承認を得てから）。
  - 今までのゴースト（emo2・窓際のぱすたさん）の見え方の確かめと、emo2 の実走。
  - `chain_rule.rs` の説明と `doc/COMPAT_ARCHITECTURE.md` の判断の表（§8 の鎖の決まりの行と、それに立つ行）の書き直し。
  - そのための決定論のテストの追加と直し。
  - SSP の測り（参考・測る前に開発者に断る）。
- **Out of scope**:
  - 鎖の決まりのうち既定位置のキーに関わらない所（辺のスコープの扱い・鎖の前の窓の選び方・起動の見方・520 の ⑷・`audit-placement-core` 18.10「残す限り」1〜8 のうちキーに関わらないもの）。
  - 記憶の印の語の追加・記憶の保存の形の変更（`sylphya-sqlite-kvs` の持ち物に触らないのが第一）。
  - バルーンの位置・`windowposition.limit`（`balloon-directional-offset-keys`・`balloon-canon-residue` の持ち物）。
  - 宣言された `point.basepos` の読み（`surfaces-basepos` の持ち物）。この spec の基準点は正典の既定（幅÷2・下端）だけ。
  - SSP の設定「デスクトップ下端オフセット」に当たる設定の新設（K3 の下端は作業領域の下端のまま）。
  - プロパティ `currentghost.scope(ID).x` などの値（`currentghost-property-tree` の持ち物）。
  - スクリプトの `\![set,alignmenttodesktop]`・`\![move]` の振る舞い。
  - 窓の吸着（`window-snap`）・シェルとバルーンの拡大率の設定（`shell-balloon-scale-setting`）。
- **Adjacent expectations**:
  - **Upstream**: `audit-placement-core`・`audit-placement-follow-residue`（どちらも着地済み）。鎖の前の窓の選び方（`ChainRule::prev`）と辺のスコープの扱いは、そのまま呼ぶ。
  - **同じウェーブ C39 の兄弟**（`text-reveal-fade`・`currentghost-property-tree`・`hdr-active-color-mode`・`idle-talk-growth`・`reactor-foundation`）とは、触るファイルの重なりを 0 に保つ（要件 13）。この spec が触ってよいのは roadmap のウェーブ編成の ③ の列（`crates/areka-placement/src/` の `config.rs`・`resolver.rs`・`chain_rule.rs`・`chain_finalize.rs`・`persist_save.rs`・`chain_realign.rs`・`persist.rs`・`follow/work_area_clamp.rs`・`crates/areka-runtime/src/frame/drain_resnap.rs` と兄弟の試験）と、SHIORI リソースを起動の配置へ運ぶのに要る所、`doc/COMPAT_ARCHITECTURE.md` の自分の行だけ。
  - **同じ列の後の spec**: `balloon-directional-offset-keys`・`balloon-canon-residue`（`config.rs`・`resolver.rs`）・`window-snap`（`chain_realign.rs`・`resolver.rs`）・`shell-balloon-scale-setting`（`chain_realign.rs`・`persist.rs`・この spec の着地の後）・`clippy-199-lints`（`persist.rs`・`chain_rule_tests.rs`）・`audit-app-leftovers`（`drain_resnap.rs`）は、この spec と同じウェーブに並べない。
  - SHIORI リソースは、今あるリソースを聞く道（メニューの見出しが使う道）に乗せる。今のその道は起動の途中には答えない（brief の再測定 ⑵ とコードの下見）。

## 討議で決めたこと

brief で決まらなかった所は、要件の討議（2026-12-09）で下のとおり決めた（全議題を推奨案で承認）。要件の本文の「決め X」はここを指す。

- **決め A**: 値 `0` に特別な意味は付けない（ukadoc の字面どおり画面の X 座標 0）。emo2 は、シェルの descript の `sakura.defaultx,0`・`kero.defaultx,0` の 2 行を emo2 の側で外してもらう（値を読まない時代の書き方で、外せば本体は右端・相方はその左隣＝今と同じ位置。SSP 2.9.13 以降でも同じ）。0 の読みは ukadoc で読めるので、SSP は測らない。
- **決め B**: 置いた窓は、今までどおり作業領域へ収める。収める先は、基準点（`defaultleft`・`defaulttop` なら窓の端）を含むモニタの作業領域、どのモニタにも入らなければいちばん近いモニタの作業領域（追随の作業領域への寄せ `work_area_for_window` と同じ決まり）。
- **決め C**: X の既定位置が効いているスコープ（`defaultx` か `defaultleft` があり、左端／右端に沿う設定でない）は、今の Free の x あり（18.10 の T4）と同じ扱いにする＝位置で置き、鎖の隙間の組にならず、次の指定の無いスコープの基準になる。鎖の隙間はいつも 0 になり、`JoinLeftOffset` と「`defaultx` の隙間も隣り合い」は無くなる。これに伴い、完了した `areka-P0-window-placement` 要件 2.10・`areka-P0-scope-chain-gap` 要件 2.8 と裁定 485・494 ⑵⑶・513・514 を開け直す（承認済み）。
- **決め D**: 記憶の印 `left`／`right`／`none` の語と保存の形は変えない。印は新しい読み（隙間 0 だけが隣り合い）で読み替え、今までの `left` は隙間 0 で付け直す（`defaultx` が 0 の emo2 は動かない）。
- **決め E**: SHIORI リソースの値は、起動の先読み（今 `username` だけを聞く段）で既定位置の語も聞き、最初に窓を見せる前の既定位置に効かせる（見せた後に動かし直さない）。設計で見せる前に間に合わないと分かったときは、跳ばせず、次に既定位置を使う場面（表示位置の初期化・会話の途中で初めて出るスコープ）から効かせる。表示位置の初期化は起動の後の任意の照会で引く。答えが無い・空・読めないときは descript の値へ落とす。
- **決め F**: 左端／右端に沿う設定のスコープでは、`defaulty`・`defaulttop` を使う（ukadoc が無効と書くのは上端／下端に沿う設定のときだけ）。
- **決め G**: 層をまたぐときは層が先（シェルの `defaultleft` はゴーストの `defaultx` に勝つ）。ukadoc の「`defaultx` が優先」は同じ descript の中の決まり（K5）で、層の順（SHIORI リソース＞シェル＞ゴースト）とは別に書かれている。今の areka の決め（`cascade2` が層ごとに全表記を見る）のままで、コードの直しは要らない。
- **決め H**: 読めない値は `warn!` して、書いていないものとして次の候補へ進む（同じ層のもう一方の表記、その次に下の層）。シェルの書き間違い 1 つでゴーストの descript の値まで消えないようにする。今のコード（その軸は指定なし）から変える。

## Requirements

### Requirement 1: 既定位置の値の書式を ukadoc のとおりに読む

**Objective:** As a ゴーストの作者, I want ukadoc の書式（`-0`・`--N`・負の値）で書いた値がそのとおりに読まれること, so that 画面の右端や左のモニタを指す書き方が areka でも効く

#### Acceptance Criteria

1. When 既定位置のキーの値が符号の無い整数（例 `120`）のとき, the 窓配置機構 shall その値を、プライマリモニタの左上を原点とする画面の座標（物理ピクセル）として読む。
2. When X の軸の値が `-` を 1 つ付けた整数（例 `-36`・`-0`）のとき, the 窓配置機構 shall その値を、プライマリモニタの作業領域の右端からの距離として読み、`-0` を右端そのものとして `0`（左端の座標）と区別する。
3. When Y の軸の値が `-` を 1 つ付けた整数のとき, the 窓配置機構 shall その値を、プライマリモニタの作業領域の下端からの距離として読み、`-0` を下端そのものとして `0` と区別する。
4. When 値が `-` を 2 つ重ねた整数（例 `--100`）のとき, the 窓配置機構 shall その値を負の画面の座標そのもの（例 −100）として読む。
5. If 値が上の書式のどれにも当たらない（例 `abc`・`---1`・空）, then the 窓配置機構 shall キーと値を添えて `warn!` を 1 回記録し、そのキーが書かれていないものとして次の候補（同じ層のもう一方の表記、その次に下の層）へ進む（決め H）。
6. The 窓配置機構 shall 既定位置の値を DPI で換算しない（画面の座標は物理ピクセルのまま使う）。

### Requirement 2: 既定位置の値の出どころと優先の順

**Objective:** As a ゴーストの作者, I want SHIORI リソース・シェルの descript・ゴーストの descript のどこに書いた値が勝つかが ukadoc のとおりであること, so that シェルごとや会話の状態ごとに既定位置を変えられる

#### Acceptance Criteria

1. The 窓配置機構 shall 同じスコープの同じ軸の既定位置を、SHIORI リソース＞シェルの descript.txt＞ゴーストの descript.txt の順で、最初に値の在る層から取る。
2. When 同じ層に同じ軸の 2 つの表記（`defaultx` と `defaultleft`、または `defaulty` と `defaulttop`）があるとき, the 窓配置機構 shall `defaultx`（`defaulty`）を採り、もう一方を使わない。
3. When 上の層に `defaultleft`（`defaulttop`）だけがあり、下の層に `defaultx`（`defaulty`）があるとき, the 窓配置機構 shall 上の層の `defaultleft`（`defaulttop`）を採る（決め G）。
4. When スコープ 0・1 に `sakura.`／`kero.` の値が無く `char0.`／`char1.` の値があるとき, the 窓配置機構 shall `char0.`／`char1.` の値を使い、両方あれば `sakura.`／`kero.` を採る。
5. Where スコープの番号が 2 以上, the 窓配置機構 shall `char{番号}.` の値だけを使う。

### Requirement 3: X の既定位置の解き

**Objective:** As a ゴーストの作者, I want `defaultx` が基準点を・`defaultleft` が窓の左端を、指定した画面の座標に置くこと, so that ukadoc のとおりに書けば SSP 2.9.13 と同じ意味で窓が出る

#### Acceptance Criteria

1. When スコープの X の既定位置が `defaultx` で与えられたとき, the 窓配置機構 shall そのスコープの窓の基準点（サーフェスの幅÷2）の X を、その座標に置く。
2. When スコープの X の既定位置が `defaultleft` で与えられたとき, the 窓配置機構 shall そのスコープの窓の左端を、その座標に置く。
3. When `defaultx` が作業領域の右端からの距離（要件 1.2）のとき, the 窓配置機構 shall 基準点の X を「プライマリモニタの作業領域の右端 − 距離」に置く。
4. When `defaultleft` が作業領域の右端からの距離のとき, the 窓配置機構 shall 窓の右端を「プライマリモニタの作業領域の右端 − 距離」に置く（`-0` で右端にぴったり付く）。
5. While スコープが左端または右端に沿う設定（`seriko.alignmenttodesktop` が `left`／`right`）のとき, the 窓配置機構 shall そのスコープの `defaultx`・`defaultleft` を使わず、X を辺の設定で決める。
6. When スコープ 0 に X の既定位置が無いとき, the 窓配置機構 shall 本体の窓をプライマリモニタの作業領域の右端に付けて置く（今と同じ）。
7. When スコープ 1 以上に X の既定位置が無いとき, the 窓配置機構 shall その窓を、鎖の前の窓の左隣に隙間 0 で置く。
8. When 上下に沿う設定（`bottom`・`top`）と自由移動（`free`）のどれであっても X の既定位置が効くとき, the 窓配置機構 shall 原点を作業領域の左上でなくプライマリモニタの左上として X を解く（今の Free の原点を読み直す）。

### Requirement 4: Y の既定位置の解き

**Objective:** As a ゴーストの作者, I want `defaulty`・`defaulttop` が自由移動などのときに ukadoc のとおりに効くこと, so that 上下に沿わない配置でも高さを指定できる

#### Acceptance Criteria

1. While スコープが下端または上端に沿う設定（`bottom`・`top`）のとき, the 窓配置機構 shall そのスコープの `defaulty`・`defaulttop` を使わず、Y を辺の設定で決める。
2. When Y の既定位置が効くスコープに `defaulty` があるとき, the 窓配置機構 shall 窓の基準点（サーフェスの下端）の Y をその座標に置く（負の値は作業領域の下端からの距離・`-0` は下端）。
3. When Y の既定位置が効くスコープに `defaulttop` があるとき, the 窓配置機構 shall 窓の上端をその座標に置く（負の値は窓の下端と作業領域の下端の間の余白・`-0` で下端にぴったり付く）。
4. When Y の既定位置が効くスコープ 0 に Y の既定位置が無いとき, the 窓配置機構 shall 本体の窓を作業領域の下端に付けて置く（今と同じ）。
5. When Y の既定位置が効くスコープ 1 以上に Y の既定位置が無いとき, the 窓配置機構 shall その窓を、1 つ前のキャラクターと同じ高さに置く。
6. Where スコープが左端または右端に沿う設定のとき, the 窓配置機構 shall そのスコープの `defaulty`・`defaulttop` を使う（決め F）。

### Requirement 5: 置いた窓を画面に収める

**Objective:** As a 利用者, I want 既定位置の値が画面の外を指しても窓が見える所に出ること, so that 書き間違いやモニタの構成の違いで窓を見失わない

#### Acceptance Criteria

1. When 既定位置で置いた窓が作業領域からはみ出すとき, the 窓配置機構 shall その窓を作業領域の中へ収める（決め B）。
2. When 基準点（`defaultleft`・`defaulttop` では窓の端）がプライマリモニタ以外のモニタの上にあるとき, the 窓配置機構 shall そのモニタの作業領域へ収める。
3. If 基準点がどのモニタの上にも無いとき, then the 窓配置機構 shall いちばん近いモニタの作業領域へ収める（決め B）。
4. The 窓配置機構 shall 収めた後の位置を、次の指定の無いスコープの左隣の基準にする。

### Requirement 6: 鎖の決まりの隙間を新しい読みで決め直す

**Objective:** As a 開発者, I want 鎖の決まりの ⑵（隙間）が新しい読みと矛盾しない形に決め直されること, so that 既定の並び・起動の確定・印の保存・詰め直し・追随の寄せが同じ決まりで動く

#### Acceptance Criteria

1. The 窓配置機構 shall 鎖の組（鎖の前の窓, n）の隙間を、どのスコープでも 0 とする（決め C）。
2. When スコープ n に X の既定位置が効くとき, the 窓配置機構 shall n を位置で置き、n を鎖の前の窓との隙間の組として扱わない（今の Free の x ありと同じ）。
3. When 起動の確定で記憶の無いスコープの位置を決めるとき, the 窓配置機構 shall 既定の並び（要件 3・4・5）と同じ位置を出す。
4. When 起動の確定・隣り合いの印の保存・拡大率の後の詰め直しで組が隣り合うかを判じるとき, the 窓配置機構 shall 向かい合う隙間が 0（±2 ピクセル）のときだけ隣り合いとする。
5. When 追随が窓を作業領域へ寄せるとき, the 窓配置機構 shall 鎖の組を隙間 0 で解く（`defaultx` の隙間で付ける組は無くなる）。
6. The 窓配置機構 shall 裁定 485（起動の確定で `defaultx` の隙間を残す）・494 ⑵（`defaultx` の隙間も隣り合い）・494 ⑶（覚えた `left` を `defaultx` の隙間で付ける）・513（大きく負の `defaultx` でも左の組）・514（±1・±2 を 0 に丸めない）を、上の 1〜5 に置き換える（決め C・要件の討議で承認済み）。
7. The 窓配置機構 shall 鎖の決まりのうち既定位置のキーに関わらない所（辺のスコープの扱い・鎖の前の窓の選び方・520 の ⑷・18.10「残す限り」）を変えない。
8. When 起動の確定で、記憶に位置の無い既定のままの鎖の頭（既定から動かされていない・台本の印が無い・X の既定位置が無い）を見るとき, the 窓配置機構 shall 鎖の頭を出ている幅で既定の並びと同じ式（主の作業領域の右端 `R − w`）から解き直し、次のスコープをその左に隙間 0 で付ける。動かされた頭・記憶から戻した頭はこの解き直しをせず、X の既定位置で置いた頭は 6.2 のとおり既定位置を出ている大きさで解き直す。これは `areka-P0-scope-chain-gap` 7.2 の「再解決が動かすのは後続スコープの位置である（先頭スコープは動かさない）」を、この場合について置き換える（開発者の裁定）。

### Requirement 7: 記憶の位置と隣り合いの印

**Objective:** As a 利用者, I want 覚えた窓の位置と隣り合いが新しい読みに変わっても失われないこと, so that 起動のたびに窓が勝手に動かない

#### Acceptance Criteria

1. While スコープに表示位置の記憶があるとき, the 窓配置機構 shall 既定位置のキーを使わず、記憶の位置を使う。
2. The 窓配置機構 shall 隣り合いの印の語（`left`・`right`・`none`）と保存の形を変えない（決め D）。
3. When 新しい読みで印を保存するとき, the 窓配置機構 shall 鎖の前の窓と隙間 0（±2 ピクセル）で隣り合う組にだけ `left`／`right` を付け、それ以外に `none` を付ける。
4. When 今までに保存した `left` の印を読むとき, the 窓配置機構 shall その組を隙間 0 で付け直す。
5. If 今までの記憶に読めない印や値があるとき, then the 窓配置機構 shall `warn!` を記録して、その窓を記憶の位置のまま置く。

### Requirement 8: SHIORI リソースの既定位置

**Objective:** As a ゴーストの作者, I want SHIORI リソースで返した既定位置が descript より優先して使われること, so that ukadoc の優先の順のとおりに会話の側から既定位置を変えられる

#### Acceptance Criteria

1. When 既定位置を解くとき, the 窓配置機構 shall SHIORI リソース `sakura.defaultx`・`sakura.defaulty`・`sakura.defaultleft`・`sakura.defaulttop` と、`kero.` と `char*.` の同じ語を、要件 2.1 の最上位の層として使う。
2. When 起動で最初に窓を見せるとき, the 窓配置機構 shall SHIORI リソースの値をその時の既定位置に効かせ、見せた後に既定位置だけを理由に窓を動かし直さない（決め E）。
3. If 設計で最初に見せる前に SHIORI リソースの値が間に合わないと分かったとき, then the 窓配置機構 shall 窓を跳ばせず、次に既定位置を使う場面（要件 9.1）から SHIORI リソースの値を効かせる。
4. If SHIORI が答えない・値が空・値が読めないとき, then the 窓配置機構 shall descript の値（無ければ指定なし）へ落とし、読めない値には要件 1.5 のとおり `warn!` を記録する。
5. When 表示位置を初期化するとき（`\![execute,resetwindowpos]` など）, the 窓配置機構 shall その時点の SHIORI リソースの値で既定位置を解き直す。

### Requirement 9: 既定位置を使う場面をそろえる

**Objective:** As a ゴーストの作者, I want 既定位置がどの場面でも同じ読みで使われること, so that 初回の起動と位置の初期化で窓の出る所が食い違わない

#### Acceptance Criteria

1. The 窓配置機構 shall 記憶の無い初回の起動・表示位置の初期化・会話の途中で初めて出るスコープの窓のどれでも、同じ読み（要件 1〜5）で既定位置を解く。
2. When シェルを切り替えたとき, the 窓配置機構 shall 窓の位置を解き直さず（今と同じ・18.10 の 7）、新しいシェルの既定位置の値を次に既定位置を使う場面のために持つ。

### Requirement 10: 今までのゴーストの見え方の確かめと承認

**Objective:** As a 開発者, I want 読みを変えたときに今までのゴーストがどこへ出るかを前もって知り、変わるなら承認してから変えること, so that 同梱のゴーストの見え方が知らないうちに変わらない

#### Acceptance Criteria

1. The defaultx-canon の作業 shall 同梱のゴースト（emo2・窓際のぱすたさん）の、今の読みと新しい読みでの本体と相方の窓の位置を、記憶の無い初回の起動について表にする。
2. If 新しい読みで同梱のゴーストの窓の位置が変わるとき, then the defaultx-canon の作業 shall 要件の討議で開発者の承認を得るまで、その変化を `main` へ入れない。
3. When 実装を終えたとき, the defaultx-canon の作業 shall emo2 を実機で起動して本体と相方の位置を確かめ（排他テストの机を短く取る）、承認した位置と同じことを記録に残す。
4. The defaultx-canon の作業 shall 「emo2開発」セッションに、emo2 のシェルの descript から `sakura.defaultx,0`・`kero.defaultx,0` の 2 行を外すよう頼み、実機の確かめ（10.3）は外した後の emo2 で行う（決め A）。

### Requirement 11: 確かめの記録と SSP の測り

**Objective:** As a 開発者, I want 読みの根拠（ukadoc と SSP の履歴・SSP の測り）が出典つきで残ること, so that 後で読みが疑われたときに確かめ直せる

#### Acceptance Criteria

1. The defaultx-canon の作業 shall 上の「根拠」の表（K1〜K7・H1〜H3）を、URL と原文の短い引用つきで spec の文書に残す。
2. Where SSP を測る（S2＝`kero.defaultx,36`・emo2 の `defaultx,0` を SSP 2.9.13 以降の版で）とき, the defaultx-canon の作業 shall 測る前に開発者に断り、reload を打つたびに許可を取り、測りの結果を参考として記録して ukadoc の読みより上に置かない。

### Requirement 12: 文書の書き直し

**Objective:** As a 開発者, I want 決め直した読みと鎖の決まりが仕様の正本に書かれていること, so that 次の配置の spec が古い読みの上に立たない

#### Acceptance Criteria

1. When 鎖の決まりを決め直したとき, the defaultx-canon の作業 shall `chain_rule.rs` の説明の ⑵ と ⑶ と道の表を新しい決まりに書き直す。
2. When 読みを変えたとき, the defaultx-canon の作業 shall `doc/COMPAT_ARCHITECTURE.md` §8 の鎖の決まりの行（174 行）と、それに立つ行（434・435 行）を新しい読みに書き直し、ukadoc との違いが残るならその行に書く。
3. The defaultx-canon の作業 shall 置き換えた完了した spec の要件（`areka-P0-window-placement` 2.10・`areka-P0-scope-chain-gap` 2.8）と裁定（485・494 ⑵⑶・513・514）を、この spec の文書で名指しする。
4. When 読みを変えたとき, the defaultx-canon の作業 shall ukadoc の網羅台帳（`doc/ukadoc-coverage/` の既定位置の 4 語の行と SHIORI リソースの同じ語の行）を、この spec で直した状態に書き換え、台帳の整合のテストを緑に保つ。

### Requirement 13: 決定論のテストと品質の門

**Objective:** As a 開発者, I want 読みの変化の 1 つずつに壊れたら落ちるテストがあること, so that 後の直しで読みが黙って戻らない

#### Acceptance Criteria

1. The defaultx-canon の作業 shall 要件 1〜9 の振る舞いの 1 つずつに、それが壊れたら落ちる決定論のテストを置く（値の書式・優先の順・基準点と窓の端・負の値と `-0`・`--`・辺に沿う設定での無効・原点・収める先・鎖の隙間 0・印・SHIORI リソースの層）。
2. The defaultx-canon の作業 shall 18.10 の表の T4・T9〜T13・T15・T41 の形の行を新しい読みで引き直し、今の読みを固めているテスト（`research.md` 1.8 の一覧。T の番号はテストの名前に付いていないので、振る舞いで対応させる）を、新しい読みに直すか、意味が無くなったものを外す。
3. When 実装を終えたとき, the defaultx-canon の作業 shall 全体テスト（`pwsh -NoProfile -File tools/test-all.ps1`）を緑にする。
4. The defaultx-canon の作業 shall 1 ファイル 1,000 行の番人を越えない（`crates/areka-runtime/src/frame/drain_resnap.rs` は 890 行＝足すなら兄弟のファイルへ）。
5. The defaultx-canon の作業 shall 同じウェーブ C39 の兄弟（`text-reveal-fade`・`currentghost-property-tree`・`hdr-active-color-mode`・`idle-talk-growth`・`reactor-foundation`）の触るファイルに触らず、`Cargo.toml`・`Cargo.lock` を触らず、`doc/COMPAT_ARCHITECTURE.md` では自分の行だけを書き換える。
6. The defaultx-canon の作業 shall 実機の根と一時フォルダをワークツリーの `target` の下に置く。

## 討議の結果

要件の討議（2026-12-09）で、議題 7 件（emo2 の `defaultx,0`・収める先・鎖の決まり ⑵ の開け直し・今までの記憶の印・SHIORI リソースの時点・左右の辺の `defaulty`・読めない値の落ち先）を全部推奨案で承認した。中身は「討議で決めたこと」の決め A〜F・H。開発者に残る未決は無い。設計の段へ渡すことは `research.md` の 7 節。

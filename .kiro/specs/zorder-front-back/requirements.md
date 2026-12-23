# Requirements Document

> コードの事実は 2026-12-23 に作業ブランチ（`02bfd15`）で読んで確かめた。この版は Linux 上で書いたので、Windows でのビルド・テスト・実機の動きと、SSP の動きは確かめていない。
> 正典は同じ日に ukadoc の MCP で全文を引いた。正典も brief も決めていない点は、2026-12-23 の要件ディスカッションで決めた。末尾の「決めたこと」に理由と一緒に並べた。SSP で測る前の決めには「仮の決め」と書いた。
> 本 spec は `zorder-property` の後に実装する。`zorder-property` の要件・設計・タスクは `main` に在るが、まだ実装されていない。以下の「今の areka」は、同 spec を実装する前のコードを指す。

## Project Description (Input)

- **誰が困っているか**: キャラクターが多いゴーストの作者と、重なり順をゴーストの側の descript.txt に書いた作者。
- **今どうなっているか**: SSP 2.9.35 で増えた `front`・`back` の書き方を、areka はタグ・descript・プロパティのどれでも受けず、指定の全体を断る。シェルに `seriko.zorder` が無いときにゴーストの descript.txt の値を使う、という正典の定めにも従っていない。
- **何を変えるか**: 3 つの入口で `front`・`back` を正典のとおりに書けるようにし、プロパティは同じ書式で返す。シェルに `seriko.zorder`・`seriko.sticky-window` が無ければ、ゴーストの側の値を使う（後者は要件ディスカッションで足した）。詳細は `brief.md`。

## Introduction

### 用語

「組」「台本の組」「descript の組」「数字の形」「明示の形」「前後の形」「今の設定」は、`zorder-property` の要件の用語と同じ意味で使う。本 spec で足す用語は次のとおり。

- **前後の指定**: 前後の形で決めた設定。最前面側のスコープの並びと、最背面側のスコープの並びの 2 つからなる。ゴーストに 1 つだけで、組とは同時に効かない。
- **最前面側・最背面側**: 前後の指定の 2 つの並び。どちらも手前から順に書く。
- **それ以外**: 前後の指定が効いている間の、どちらの並びにも入っていないスコープ。
- **台本の分・descript の分**: 前後の指定のうち、台本（タグとプロパティ）で指定したスコープと、descript で指定したスコープ。

### 正典（ukadoc）の原文

要件が頼る文だけを抜き出した。空の引用行の所は、原文を省いている。

タグ `\![set,zorder,…]`（id `ukadoc:list/sakura-script/surface/bang-set-zorder-ID-ID`）:

> 特定のキャラクターだけを最前面・最背面に置きたい場合は、スコープIDの前にfrontまたはbackを付ける。
>
> 複数のスコープIDを書いた場合は、書いた順に手前から並ぶ。frontとbackは続けて書ける。
> 例：\\![set,zorder,front,1,0,back,3,2]と指定すると、手前から\\1、\\0、(それ以外のキャラクター)、\\p[3]、\\p[2]の順になる。
>
> frontまたはbackを指定すると、それ以外のキャラクターは、スコープIDが小さいものほど手前になる順に並ぶ。
> frontとbackは、それぞれ複数回に分けて実行してもよい。実行した順に、それぞれの末尾へ追加される。すでに指定したスコープIDをもう一度指定し直すと、その位置へ移る。前面と背面の両方に指定することはできず、後から指定したほうになる。
> バルーンはスコープIDだけを並べる記法と同じく、いちばん手前のキャラクターより手前に並ぶ。
> front・backは、スコープIDだけを並べる記法やs,b記法と併用できない。後から実行したほうの記法に切り替わり、前の指定は捨てられる。
>
> ゴースト終了まで有効。

タグ `\![reset,zorder]`（id `ukadoc:list/sakura-script/surface/bang-reset-zorder`）:

> 上記指定を解除し、descriptであらかじめ指定された分にリセットする。

descript の `seriko.zorder`（id `ukadoc:descript/shell/descript-txt/seriko.zorder`）:

> \\![set,zorder,スコープID,スコープID,...]のdescript版。タグを実行しなくてもあらかじめ設定できる。
>
> front・backの記法も使える(SSP 2.9.35以降)。descript.txtは1行しか書けないので、frontとbackは同じ行に続けて書く。
> 例：seriko.zorder,back,0,front,2,1 → \\0を最背面、\\p[2]・\\p[1]の順に最前面側へ並べる。
>
> ゴースト側のdescript.txtにも書ける。シェル側に書かれていればシェル側が優先され、書かれていなければゴースト側の値が使われる。

プロパティ `currentghost.seriko.zorder`（id `ukadoc:list/propertysystem/property-system/currentghost.seriko.zorder`）:

> front・backを指定するモードでは front,0,1;back,3 のように、前面側・背面側をセミコロンで区切って返る。どちらか一方だけの場合は、その分だけが返る。
>
> 要素が2つ未満のグループは無視される(front・backは1つでもよい)。また明示指定モードと従来モードは排他のため、s0,b0;2,3 のように両モードを混在させることはできない。front・back も他のモードと混在できず、混在させた場合は後に書いたほうの指定になる。

descript の `seriko.sticky-window`（id `ukadoc:descript/shell/descript-txt/seriko.sticky-window`）:

> ゴースト側のdescript.txtにも書ける。シェル側に書かれていればシェル側が優先され、書かれていなければゴースト側の値が使われる。

ゴーストの descript の項目の一覧（ukadoc の Ghost設定）には `seriko.zorder` の項が無い。ゴーストの側にも書けるという定めは、上のシェルの項の文だけにある。`seriko.sticky-window` も同じである。

### 今の areka で確かめた点

1. **前後の形は断る。** `crates/areka-placement/src/zorder_group_ledger.rs` の `parse_zorder_tokens` が、`front`・`back` を読めない語として指定の全体を断る。タグと descript は同じ関数を通る。
2. **指定の無いスコープはいつも最後に並ぶ。** `crates/areka-placement/src/zorder_chain_compose.rs` の `compose_chain` は、全部の組の後ろに、指定の無いスコープを ID の小さい順に並べる。その後ろに置く手段が無い。
3. **数字の形はスコープごとに並べる。** `1,0` は手前から `b1,s1,b0,s0` になる（同じ `parse_zorder_tokens`）。正典の「いちばん手前のキャラクターより手前に並ぶ」を、全部のバルーンがどのキャラクターよりも手前、と読むなら、今の並べ方は正典と違う（決めたこと 1・8）。
4. **descript はシェルだけを読む。** `crates/areka-placement/src/config.rs` の `build_placement_config_layered` が `shell_kv` だけから `seriko.zorder` と `seriko.sticky-window` を取り、同じファイルのテスト `seam_fields_absent_and_shell_only` がそれを固定している。起動とシェルの切り替え（`crates/areka-runtime/src/frame/switch.rs`）は、どちらもこの値を使う。
5. **手元の検体は影響を受けない。** `vendors/sample_ghost/` の `.nar` 10 個の文書と辞書に、`zorder` の字は 1 つも無い。

### 前の spec の決めで、本 spec が変える所

完了した spec の文書は書き換えない。本 spec が新しい決まりを持つ。表に無い決めは変えない。

| spec | 今の決め | 本 spec の後 |
|---|---|---|
| `zorder-property` 要件 3.5・決めたこと 1 | `front`・`back` を含む値は全体を断る | 正典のとおりに受ける（要件 6） |
| `zorder-property` 要件 3.1 | 要素が 2 つ未満の組を無視する | 前後の形は、スコープ ID が 1 つでも採る（要件 6.2） |
| `zorder-property` 要件 3.4 | 同じ窓を指す要素が 2 つあれば全体を断る | 前後の形の中の同じスコープは、後の位置へ移す（要件 6.3） |
| `zorder-property` 要件 4.2 | 書いた後のタグは、書かれた組を残して足す | 組と前後の形が替わるときは、前の指定を捨てる（要件 2.4・2.5） |
| `zorder-property` 要件 4.5、`stay-on-top-directives` 要件 5.1・5.2 | シェルの切り替えで、スコープが重なる descript の組は作らずに覚えておく | 組と前後の形が食い違うときも同じに扱う。両方が前後の形なら合わせる（要件 4.5・4.6） |
| `zorder-property` 決めたこと 8 | ゴーストの descript.txt は `zorder-front-back` で扱う | 本 spec が読む（要件 7） |
| `areka-P0-scope-zorder-pinning` 要件 1.2・15.1、`areka-P0-zorder-scope-inversion` 要件 4.2、`zorder-property` 要件 1.6 | 数字の形はスコープごとに `bN,sN` と並べる | 変えない。SSP と違うと分かり、開発者が直すと決めたときだけ変える（要件 9.3） |
| `areka-P0-scope-zorder-pinning` 要件 3.2・5.5 | 使用済みのスコープ（descript の組の分を含む）を含むタグは断る | 組どうしでは変えない。前後の形が関わるときは断らず、移すか切り替える（要件 2） |
| `areka-P0-scope-zorder-pinning` 要件 15.1 | 指定の無いスコープは全部の組より後ろに並ぶ | 組では変えない。前後の指定では最前面側と最背面側の間に並ぶ（要件 1.3） |
| `areka-P0-ghost-window-zorder` 要件 1・`areka-P0-scope-zorder-pinning` 要件 6.3（バルーンは自分のキャラクターのすぐ手前） | 指定が無いときと数字の形で保つ | 前後の指定が効いている間だけ、要件 1.5 の並びを優先する |

## Boundary Context

- **In scope**:
  - タグ・descript・プロパティでの `front`・`back` の読みと、採れない書き方の扱い。
  - 前後の指定の持ち方（末尾への追加・位置の移動・ほかの形との切り替え）と、窓の並べ方。
  - 前後の指定の、`\![reset,zorder]` とシェルの切り替えでの扱い。
  - プロパティ `currentghost.seriko.zorder` の読み書きへの前後の形の追加。
  - ゴーストの descript.txt の `seriko.zorder` と `seriko.sticky-window`。
  - 互換の記録・調査台帳・テスト。
- **Out of scope**:
  - 数字の形と明示の形の、読み方・断り方・補い方・並べ方。例外は、SSP の数字の形が areka と違うと測って分かり、開発者が直すと決めた場合の、数字の形の並べ方だけである（要件 9.3・決めたこと 8）。
  - 窓を並べて保つ仕組みそのもの。
  - ゴーストの descript.txt の、上の 2 つ以外のキー。
- **Adjacent expectations**:
  - `zorder-property` が、書かれた形を覚える台帳、設定の共有、プロパティの読む道・書く道、値を断ったときの答えと記録を先に入れる。本 spec はそれを使い、答えの種類を増やさない。
  - `check-script-arg-checks` は、MCP の `check_script` で `\![set,zorder,…]` の引数を、タグと同じ読み方で診る予定である。後に着地した側が要件 3.7 を満たす。
  - `config-parse-diagnostics` は、descript の読むキーの表に `seriko.zorder` をシェルの分だけ登録する予定である。後に着地した側が、ゴーストの分を足す（要件 7.7）。
  - `currentghost-property-others` は、プロパティ `currentghost.seriko.sticky-window` の読みを持つ。本 spec の後は、ゴーストの descript の値で作った組も、シェルの descript の組と同じ帳簿に入る。同 spec はその帳簿を読めばよく、出所を見分けない（要件 7.10）。

## Requirements

### Requirement 1: 前後の形で並べる

**Objective:** As a キャラクターが多いゴーストの作者, I want 一部のキャラクターだけを最前面か最背面に指定したい, so that 全員を並べて書かずに済む

#### Acceptance Criteria

1. When タグ `\![set,zorder,…]` に `front` とスコープ ID が 1 つ以上書かれたとき, the areka shall そのスコープのキャラクターの窓を、書かれた順に手前から、ほかの全部のキャラクターの窓より手前に並べる。
2. When タグ `\![set,zorder,…]` に `back` とスコープ ID が 1 つ以上書かれたとき, the areka shall そのスコープのキャラクターの窓を、書かれた順に手前から、ほかの全部のキャラクターの窓より奥に並べる（例 `back,3,2` は \2 がいちばん奥）。
3. While 前後の指定が効いているとき, the areka shall それ以外のスコープを、最前面側と最背面側の間に、スコープ ID の小さいものほど手前に並べる。
4. When `front` と `back` が 1 つのタグに続けて書かれたとき, the areka shall 書かれた順がどちらでも両方を採る（例: スコープ 0〜4 が在るとき、`front,1,0,back,3,2` のキャラクターは手前から \1・\0・\4・\3・\2）。
5. While 前後の指定が効いているとき, the areka shall 全部のバルーンの窓をどのキャラクターの窓よりも手前に置き、バルーンどうしは自分のキャラクターと同じ順に並べる（仮の決め・決めたこと 1。例: スコープ 0〜2 で `front,1` なら、手前から `b1,b0,b2,s1,s0,s2`）。
6. The areka shall `front`・`back` の大小文字を区別せず、前後の空白を落として読む。
7. The areka shall 指定できるスコープ ID の数に上限を置かず、タグを実行したスコープによって結果を変えない。
8. When 前後の指定に在るスコープの窓がまだ無いとき, the areka shall 指定を残し、その窓が出た時に指定の位置へ並べる。
9. When それ以外のスコープの窓が、前後の指定が効いている間に出たとき, the areka shall その窓を 3 と 5 の位置へ並べる。

### Requirement 2: 足す・移す・切り替える

**Objective:** As a ゴーストの作者, I want 指定を何回かに分けて書き、後から直したい, so that 会話の流れに合わせて 1 人ずつ前後を変えられる

#### Acceptance Criteria

1. While 前後の指定が効いているとき, when 新しいスコープを含む前後の形のタグが実行されたとき, the areka shall `front` の分を最前面側の末尾へ、`back` の分を最背面側の末尾へ、書かれた順に足す（例 `front,1` の後に `front,0` なら \1・\0 の順）。
2. When 指定済みのスコープが同じ側にもう一度指定されたとき, the areka shall そのスコープを今の位置から外し、その側の末尾へ移す（例 `front,0,1` の後に `front,0` なら \1・\0 の順）。
3. When 指定済みのスコープが反対の側に指定されたとき, the areka shall 前の側から外し、後の側だけに入れる。
4. While 組が効いているとき, when 前後の形のタグが実行されたとき, the areka shall 組を descript の組も含めて全部外し、前後の指定だけを効かせる。
5. While 前後の指定が効いているとき, when 数字の形または明示の形のタグが実行されたとき, the areka shall 前後の指定を descript の分も含めて全部外し、タグの組だけを効かせる。
6. When 4 または 5 で外した指定に在ったスコープが後のタグで指定されたとき, the areka shall そのスコープを空いているものとして扱う。
7. The areka shall 4 と 5 で外した指定を、形が元へ戻っても復活させない。descript の指定が戻るのは、`\![reset,zorder]` とシェルの切り替え（要件 4 の 3・5〜7）の場合だけである。
8. When 4 または 5 で前の指定を外したとき, the areka shall 何を外したかが分かる記録を残す。
9. The areka shall 1 つの前後の形のタグを左から順に当てる。同じ語がもう一度出ればその側の末尾へ足し、同じスコープがもう一度出れば後の位置へ移す（仮の決め・決めたこと 5。例 `front,0,back,0` は \0 を最背面側だけに入れる）。
10. The areka shall 台本で決めた前後の指定をゴーストが終わるまで効かせ、次の起動へ持ち越さない。

### Requirement 3: 採れない書き方

**Objective:** As a ゴーストの作者, I want 書き間違えた指定で今の並びが壊れず、理由が記録に残ってほしい, so that 何を直せばよいか分かる

#### Acceptance Criteria

1. If `front` または `back` の直後にスコープ ID が 1 つも無いとき（例 `front`・`front,back,3`）, then the areka shall タグの全体を断る。
2. If `front`・`back` の後に、`s0`・`balloon1` のような窓 1 枚の要素が書かれたとき, then the areka shall タグの全体を断る。
3. If 1 つのタグで、最初の `front`・`back` より前にスコープ ID や窓の要素が書かれたとき（例 `1,0,front,2`）, then the areka shall 形の混在としてタグの全体を断る（仮の決め・決めたこと 4）。
4. If 前後の形のタグに読めない要素があるとき, then the areka shall タグの全体を断る。
5. When タグの全体が断られたとき, the areka shall 今の設定と窓の重なりを変えず、形の切り替えも行わない。
6. When タグの全体が断られたとき, the areka shall 受け取った字と理由を、今のタグの指定を断ったときと同じ水準で記録に残し、台本の残りの再生を続け、利用者への知らせを出さない。
7. Where MCP の `check_script` が重なり順のタグの引数を診るとき, the areka shall 本 spec が受ける前後の形を誤りとして報告せず、1〜4 で断る書き方を誤りとして報告する。

### Requirement 4: descript の前後の形・解除・シェルの切り替え

**Objective:** As a シェルの作者, I want descript に前後の形を書き、台本の指定を解除したらその並びへ戻ってほしい, so that シェルに合った並びをいつでも元にできる

#### Acceptance Criteria

1. When descript の `seriko.zorder` に前後の形が書かれたゴーストが起動したとき, the areka shall タグの実行を待たずに、要件 1〜3 と同じ決まりで読んで効かせる（例 `back,0,front,2,1`）。
2. While descript の前後の指定が効いているとき, when 前後の形のタグが実行されたとき, the areka shall descript の分を先に実行されたタグと同じに扱い、要件 2 の 1〜3 のとおりに足すか移す（仮の決め・決めたこと 2。例: descript が `front,0`、タグが `front,1` なら \0・\1 の順）。
3. When `\![reset,zorder]` が実行されたとき, the areka shall 台本の分と台本の組を全部外し、今の descript の指定を、台本で移される前の書かれたとおりの並びで効かせる。
4. When `\![reset,zorder]` が実行され、descript に採れる指定が無いとき, the areka shall 全部の指定を外し、指定が無いときの重なりへ戻す。
5. When シェルが切り替えられ（シェルの読み直しを含む）、台本の分と新しい descript の指定がどちらも前後の形であるとき, the areka shall 新しい descript の指定の上に、台本の分を指定された順に当て直した並びにする（仮の決め・決めたこと 2。例: 台本が `front,1`、新しい descript が `front,2` なら \2・\1 の順）。
6. When シェルが切り替えられ、台本で決めた設定と新しい descript の指定で、組と前後の形が食い違うとき, the areka shall 台本で決めた設定を残し、新しい descript の指定は効かせずに覚えておき、`\![reset,zorder]` で効かせる（仮の決め・決めたこと 2）。
7. When シェルが切り替えられ、台本で決めた設定が無いとき, the areka shall 前の descript の指定を外し、新しい descript の指定だけを効かせる。
8. When 6 で descript の指定を効かせなかったとき, the areka shall スコープの重なりで descript の組を作らなかったときと同じ水準で、理由を記録に残す。
9. When SHIORI だけが読み直されたとき, the areka shall 台本の分を保つ。ゴーストの切り替えと読み直しでは捨てる。
10. If descript の前後の形が要件 3 で断る書き方のとき, then the areka shall 起動とシェルの切り替えを続け、descript の指定を無いものとし、受け取った値と理由を記録に残す。

### Requirement 5: プロパティで読む

**Objective:** As a ゴーストの作者, I want 前後の指定も正典の書式で読みたい, so that 今の並びを確かめ、覚えておいて後で戻せる

#### Acceptance Criteria

1. While 前後の指定が効いているとき, when `currentghost.seriko.zorder` が読まれたとき, the areka shall `front,` に最前面側のスコープ ID、`;back,` に最背面側のスコープ ID を続けた文字列で返す（例 `front,0,1;back,3`）。
2. While 片方の側だけに指定があるとき, the areka shall その側の分だけを返す（例 `front,0`・`back,3`）。
3. The areka shall 書かれた順が `back` からでも、`front` の分を先に返し、語は小文字で返す（例 descript の `back,0,front,2,1` は `front,2,1;back,0`）。
4. The areka shall どちらの側のスコープ ID も手前から順に返し、descript の分と台本の分を区別せずに 1 つの並びで返す。
5. The areka shall それ以外のスコープを返す値に載せず、窓がまだ無いスコープも、指定に在れば省かない。
6. The areka shall シェルの切り替えで効かせなかった descript の指定を、返す値に載せない。
7. The areka shall 組が効いているときと、設定が 1 つも無いときの答えを、`zorder-property` の決めから変えない。

### Requirement 6: プロパティへ書く

**Objective:** As a ゴーストの作者, I want 前後の形の値を 1 つ書くだけで設定を丸ごと入れ替えたい, so that 前に何が設定されていても決まった並びにできる

#### Acceptance Criteria

1. When 前後の形の値（例 `front,0,1;back,3`）が書かれたとき, the areka shall 組と前後の指定を descript の分も含めて全部外し、書かれた前後の指定だけを効かせる。
2. The areka shall 前後の形ではスコープ ID が 1 つの値も採る。If スコープ ID の無い `front`・`back` を含む組が値に在るとき, then the areka shall その組だけを無視し、残りを採る（例 `front,0,back` は、`front` に ID が在っても組の全体を無視する）。
3. The areka shall 値の中の前後の形の組を、要件 2.9 と同じく先頭から順に当てる（例 `front,0;front,1` は `front,0,1`、`front,0;back,0` は `back,0` と同じ）。`front,0,back,3` のようにカンマで続けて書かれた値も、タグと同じに読んで採る（仮の決め・決めたこと 6）。
4. When 前後の形の組とほかの形の組が 1 つの値に在るとき, the areka shall 値を先頭から順に当て、形が替わる所でそれまでの分を捨てる（仮の決め・決めたこと 6。例 `0,1;front,2` は `front,2`、`front,2;0,1` は `0,1` を採る）。
5. The areka shall 無視する組を形の切り替えに数えず、捨てた分のスコープ ID を使用済みに数えない（例 `0,1;front` は `0,1` を採る）。
6. If 数字の形の組と明示の形の組が 1 つの値に在るとき, then the areka shall 間に前後の形が在っても値の全体を断る。前後の形のスコープ ID は、数字の形に数えない。
7. If 値の組のどれかが要件 3 の 2〜4 の書き方のとき, then the areka shall 値の全体を断る。
8. If 空文字列でない値から採れる指定が 1 つも残らないとき（例 `front`）, then the areka shall 値の全体を断る。
9. When 読んだ値がそのまま書き戻されたとき, the areka shall 窓の前後の順を読んだ時と同じにし、もう一度読まれたら同じ文字列を返す。
10. When 値の一部が 2 で無視されたとき、4 で捨てられたとき、または値の全体が断られたとき, the areka shall 記録と、SHIORI・MCP への答えを、`zorder-property` の組だけの無視・値の全体の断りと同じにする。4 で捨てたことは、組だけの無視と同じに記録し、「書けた」と答える。
11. The areka shall 書かれた前後の指定を台本の分として扱い、その後のタグ・`\![reset,zorder]`・シェルの切り替えを、要件 2 と要件 4 のとおりに当てる。1 つの台本では、プロパティの書き込みとタグを書かれた順に当てる。
12. The areka shall `front`・`back` を含まない値と空文字列の扱いを、`zorder-property` の決めから変えない。

### Requirement 7: ゴーストの descript.txt の値を使う

**Objective:** As a ゴーストの作者, I want どのシェルでも効く重なり順をゴーストの descript.txt に 1 回だけ書きたい, so that シェルごとに同じ行を書かずに済む

#### Acceptance Criteria

1. When シェルの descript.txt に `seriko.zorder` が無く、ゴーストの descript.txt に在るゴーストが起動したとき, the areka shall ゴーストの側の値を descript の指定として効かせる。
2. When シェルの descript.txt に `seriko.zorder` が在るとき, the areka shall シェルの側の値だけを使い、ゴーストの側の値と合わせない。
3. If シェルの側の値が空か、採れない書き方のとき, then the areka shall ゴーストの側の値を使わず、descript の指定を無いものとし、理由を記録に残す（仮の決め・決めたこと 7）。
4. When シェルが切り替えられたとき, the areka shall 新しいシェルの側の値の有無で 1〜3 を判定し直す（例: 値の在るシェルから無いシェルへ替えたら、ゴーストの側の値を効かせる）。ゴーストの側の値は、その時の descript.txt から読む。If シェルの切り替えでゴーストの descript.txt を読めないとき, then the areka shall 切り替えを失敗として扱い、前のシェルと前の設定を残し、失敗の理由を記録に残す（今の動き・決めたこと 10）。
5. The areka shall ゴーストの側の値にも、シェルの側と同じ 3 つの形・同じ読み方・同じ断り方を使い、`\![reset,zorder]` で戻る先とプロパティで読める値にも、シェルの側と同じに含める。
6. When descript の値を断ったとき, the areka shall ゴーストとシェルのどちらの値だったかが分かる記録を残す。
7. Where areka が descript の知らないキーや未対応のキーを報告するとき, the areka shall ゴーストの descript.txt の `seriko.zorder` を、読むキーとして扱う。
8. The areka shall ゴーストの descript.txt の `seriko.sticky-window` を、1〜4 と同じ決まりで使う（決めたこと 9）。その値で作った窓の組は、シェルの側の値で作った組と同じに連れ動かし、`\![reset,sticky-window]` で戻る先にも含める。
9. When `seriko.sticky-window` の値を断ったとき, the areka shall ゴーストとシェルのどちらの値だったかが分かる記録を残す。
10. The areka shall ゴーストの側の値で作った窓の組を、シェルの側の値で作った組と同じ所に持ち、窓の組を読む機能が出所を見分けずに読めるようにする。
11. The areka shall 7 の扱いを、ゴーストの descript.txt の `seriko.sticky-window` にも当てる。
12. The areka shall `seriko.zorder` と `seriko.sticky-window` のほかの descript のキーの読み方を変えない。

### Requirement 8: ほかの動きを変えない

**Objective:** As a 既存のゴーストの利用者, I want 前後の形を使わないゴーストの見え方が変わらないでほしい, so that 更新しても普段どおりに使える

#### Acceptance Criteria

1. While 前後の形がどこにも書かれていないとき, the areka shall タグと descript とプロパティの結果を、`zorder-property` の着地の後と同じに保つ。例外は、要件 7 でゴーストの側の値が効くゴーストと、要件 9.3 で数字の形を直した場合だけである。
2. When 前後の指定が外れたとき, the areka shall 各スコープのバルーンの窓を、次に効く指定の並びへ、指定が無ければ自分のキャラクターの窓のすぐ手前へ戻す。指定が無くなった後のスコープどうしの前後は、組を解除したときと同じに扱う。
3. While 前後の指定が効いているとき, when 利用者がゴーストの窓を押すか動かすか、ほかのアプリの窓を選んだとき, the areka shall ゴーストの窓どうしの並びを崩さない。
4. While 常に手前の状態（`\![set,windowstate,stayontop]`）がオンのとき, the areka shall 前後の指定の並びを保つ。
5. The areka shall 前後の指定の効き目をそのゴーストの窓だけに限り、ほかのゴーストの窓との前後を変えない。
6. The areka shall 前後の指定で、窓の位置・大きさ・見える見えないを変えない。

### Requirement 9: 先に測ること・記録・テスト

**Objective:** As a 互換ベースウェアの保守者, I want 仮の決めを SSP で確かめ、記録とテストを実際の動きに合わせたい, so that 後の作業者が古い前提で判断しない

#### Acceptance Criteria

1. When 本機能の実装が始まるとき, the 測り shall 最初に、SSP 2.9.35 以降で「先に測ること」の 4 つを測り、版・台本・結果を `research.md` に書く（この版では未実施）。
2. If 測った結果が仮の決めと違うとき, then the 実装 shall 開発者の決めを得て、関わる要件を直してから進む。
3. If SSP の数字の形のバルーンの並びが areka と違うと分かり、開発者が直すと決めたとき, then the areka shall 数字の形の並べ方を SSP に合わせる。開発者が決めるまでは数字の形を変えない。違いと決めの結果は、互換の記録に載せる。
4. When 本機能の実装が着地するとき, the 互換の記録（`doc/COMPAT_ARCHITECTURE.md` 8 節）shall 前後の形を受けること、正典が黙っている点の決めと理由、ゴーストの側の `seriko.zorder`・`seriko.sticky-window` を使うこと、それで並び方と動き方が変わるゴーストの条件（ゴーストの側にだけ書き、シェルの側に無い）、完了した spec の決めのうち本 spec が覆した所を載せる。前後の形とゴーストの側の値を受けないと読める今の行は改める。
5. When 本機能の実装が着地するとき, the 調査台帳 shall `currentghost.seriko.zorder`（`property.toml`）を実装済みに替え、`\![set,zorder,…]`（`sakura-script.toml`）と descript の `seriko.zorder`・`seriko.sticky-window`（`assets.toml`）の注記を、前後の形とゴーストの側の値を含む内容へ直し、台帳から作る報告も作り直す。
6. When 本機能の実装が着地するとき, the テスト shall `front`・`back` を断ること（`zorder-property` が足す検査）と、ゴーストの側の `seriko.zorder`・`seriko.sticky-window` を使わないことを固定する検査をやめ、本 spec の結果を固定する検査に替える。
7. The テスト shall 追加・移動・切り替え・解除・シェルの切り替え・書き戻し・ゴーストの側の値のそれぞれを、実際の画面を使わずに確かめる。
8. The 実機での確かめ shall Windows で、キャラクターが 3 人以上のゴーストを使い、前後の形のタグの後に窓が要件 1 の順に並ぶこと、`\![reset,zorder]` で descript の並びへ戻ること、ゴーストの側だけに書いた `seriko.zorder` と `seriko.sticky-window` が起動の直後から効くことを見る（この版では未実施）。

## 先に測ること

SSP 2.9.35 以降で、キャラクターが 3 人以上のゴーストを使って測る。どれも正典の文だけでは決まらない。窓の重なりだけでなく、窓の持ち主の関係も読む。SSP は持ち主を張り替えても重なりがすぐには変わらないことがある（`areka-P0-zorder-scope-inversion` の `research.md` 9.2）。

| # | 測ること | 仮の答え | 外れたら直す要件 |
|---|---|---|---|
| 1 | `front,1` と `1,0` のそれぞれで、バルーンがどこに並ぶか | `front,1` では全部のバルーンがどのキャラクターよりも手前。`1,0` は分からない | 1.5（`1,0` は 9.3 の直しを始めるかを開発者に聞く） |
| 2 | descript が `front,0` のとき、`front,1` を実行した後・続けて `\![reset,zorder]` を実行した後・もう一度 `front,1` を実行してから `front,2` を書いたシェルへ替えた後・別に `front,1` を実行してから `0,2` を書いたシェルへ替えた後と、続けて `\![reset,zorder]` を実行した後に、プロパティが返す値 | 順に `front,0,1`・`front,0`・`front,2,1`・`front,1`・`0,2` | 4.2・4.3・4.5・4.6 |
| 3 | ゴーストの側に `front,0` を書き、シェルの側の値を無し・空・読めない値にしたとき、プロパティが返す値 | 順に `front,0`・値なし・値なし | 7.1・7.3 |
| 4 | `1,0,front,2` のタグ、`front,0,0` のタグ、`0,1;front,2;3,4` の書き込みの後に、プロパティが返す値 | 順に「変わらない」・`front,0`・`3,4` | 3.3・2.9・6.4 |

## 決めたこと

2026-12-23 の要件ディスカッションで、9 件を推奨案のとおり確定した（承認は、開発者の指示に基づいて親セッションが行った）。1・2・7 と、4〜6 の一部は「先に測ること」で確かめる。

1. **前後の形では、全部のバルーンをどのキャラクターよりも手前に置く**（要件 1.5）。バルーンどうしはキャラクターと同じ順にする。理由: 正典の「いちばん手前のキャラクターより手前に並ぶ」を字のとおりに読んだ。areka に前後の形は無かったので、守るべき今の並びも無い。バルーンどうしの順には正典が黙っている。手元の SSP の記録（`areka-P0-scope-zorder-pinning` の `research.md` 10.2）はスコープごとの並びだが、どの指定が効いていたかが書かれておらず、決め手にならない。
2. **descript の前後の指定は、先に実行されたタグとみなして合わせる**（要件 2.4・2.5・4.2〜4.6）。`\![reset,zorder]` は descript に書かれたとおりへ戻す。シェルの切り替えでは、新しい descript の上に台本の分を当て直す。組と前後の形が食い違うなら台本を残し、descript は `\![reset,zorder]` まで待たせる。理由: 正典は descript を「タグを実行しなくてもあらかじめ設定できる」もの、解除を「descriptであらかじめ指定された分にリセットする」と書く。シェルの切り替えには黙っているので、組での今の決めにそろえた。
3. **ゴーストの descript を読むことで、既存のゴーストの並びが変わってよい**（要件 7）。理由: 正典が明記している。変わるのは、ゴーストの側にだけ書いたゴーストだけで、作者が書いた並びになる。手元の検体 10 個に該当は無い。配布中のゴーストの数は調べていない。
4. **1 つのタグの中で形が混ざったら、全体を断る**（要件 3.3）。理由: 正典の「後から実行したほう」はタグどうしの話である。数字の形と明示の形の混在も全体を断る。
5. **1 つのタグの中で同じスコープが 2 回出たら、左から当てて後の位置を採る**（要件 2.9）。理由: 分けて実行したときの正典の決まりと同じ結果になり、決まりが 1 つで済む。
6. **プロパティの値で形が混ざったら、先頭から当て、形が替わる所でそれまでを捨てる**（要件 6.3〜6.6）。無視した組は切り替えに数えない。数字の形と明示の形の混在は全体を断る。理由: 正典の「混在させた場合は後に書いたほうの指定になる」に合わせ、タグを順に実行した結果とそろえた。
7. **シェルの側の値が空か読めないときも、ゴーストの側の値を使わない**（要件 7.3）。理由: 正典の条件は「書かれていれば」で、値の正しさには触れていない。
8. **SSP の数字の形も areka と違うと分かったら、本 spec が数字の形も直す**（要件 9.3）。始めるのは、測った結果が違い、開発者が直すと決めたときだけである。理由: 引き受ける spec がほかに無い。一方で、今 `1,0` と書いて動いているゴーストの見え方が変わり、完了した spec の決めを覆すので、開発者の決めを先に得る。完了した spec の文書は直さず、覆した所を本 spec の文書と互換の記録に書く。
9. **ゴーストの descript.txt の `seriko.sticky-window` も読む**（要件 7.8〜7.11）。理由: 正典の文が `seriko.zorder` と同じで、直す関数もテストも同じである。引き受ける spec がほかに無い。ゴーストの側にだけ書いたゴーストは、窓を動かすと相手の窓も一緒に動くようになる。
10. **シェルの切り替えでゴーストの descript.txt を読めないときは、切り替えを失敗にする今の動きを保つ**（要件 7.4）。設計ディスカッションで決めた。はじめは「ゴーストの側の指定を無いものとする」と書いていたが、今のコードは切り替えそのものを取りやめ、記録 `skin_switch_failed` を残す。読めないファイルのまま切り替えるより安全である。

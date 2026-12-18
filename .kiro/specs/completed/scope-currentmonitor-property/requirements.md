# Requirements Document

> 本文の実物の確認は **2026-12-18・本ブランチ**（main `0bc5cd0c5`）のもの。コードは「何の定義か」（関数名・型名＋ファイルパス）で指し、行番号では指さない。
> 正典は ukadoc（`https://ukatech.shillest.net/ukadoc-spec/list_propertysystem.html`・2026-12-18 に引き直した）。SSP の値は `brief.md` の「ぱすた開発」セッションの測り（SSP 2.9.34）。
> 要件ディスカッション（2026-12-18）で 5 つの議題をすべて推奨案で決めた（末尾の「決めたこと」）。

## Project Description (Input)
- **誰が困っているか**: ゴーストの作者。窓が居るモニターの範囲（`currentghost.scope(ID).currentmonitor.rect`・`.work`・`.primary`・`.bpp`）を読むと、areka は値を返さない。辞書は空の文字列を受け取って進むので、作者にも遊ぶ人にも何も見えない。台本「席替え」（ghost_dev のノベル）は、自分の窓の矩形とモニターの範囲を比べて席を左右のどちらの端に置くかを決め、端へ寄せるときにタスクバーを避ける。SSP 2.9.34 では読める。
- **今どうなっているか**: `currentmonitor` の 5 つの名前のうち、値を返すのは `dpi` だけ（完了 `shell-scale-linkage`）。残りの 4 つは名前だけ在る（網羅台帳 `doc/ukadoc-coverage/ledger/property.toml` で `vocabulary-only`・持ち主は本 spec）。隣の `currentghost.scope(ID).rect` は値を返す（完了 `mcp-scope-rect-property`・`currentghost-property-tree`）。
- **何を変えるか**: 4 つの名前が、聞かれた時点でその窓が居るモニターの値を、正典の形で返すようにする。座標は `currentghost.scope(ID).rect` と同じ単位と原点にし、2 つを比べられるようにする。詳細は `brief.md`。

## Introduction

### 誰が困っているか

- **ゴーストの作者**: 窓が居るモニターの位置と大きさ、タスクバーを除いた範囲を読めないので、窓を画面の端へ寄せる台本を SSP と areka で同じに書けない。値が無いことにも気づけない。
- **台本「席替え」**: 自分の窓の矩形（`currentghost.scope(0).rect`）とモニターの矩形を比べて左寄りか右寄りかを決め、「廊下側」の席を元の席と反対側の端に置く。端へ寄せるときに作業領域（`.work`）でタスクバーを避ける。

### 正典（ukadoc・2026-12-18 に引き直した）

`currentmonitor` の名前は ukadoc に 5 つ在り、`brief.md` の列挙と一致した。本 spec は `dpi` を除く 4 つを持つ。

| 名前 | ukadoc の説明 | 入った版 |
|---|---|---|
| `currentghost.scope(ID).currentmonitor.rect` | 「現在のゴーストのスコープIDのウインドウが表示されているモニターの矩形座標(左,上,右,下)。」 | SSP 2.8.16 |
| `currentghost.scope(ID).currentmonitor.work` | 「現在のゴーストのスコープIDのウインドウが表示されているモニターの作業領域(左,上,右,下)。タスクバー等のシステム予約領域を除いたウインドウを配置できる領域。」 | SSP 2.8.16 |
| `currentghost.scope(ID).currentmonitor.primary` | 「現在のゴーストのスコープIDのウインドウが表示されているモニターがプライマリモニターかどうか。プライマリの場合は1、それ以外は0。」 | SSP 2.8.16 |
| `currentghost.scope(ID).currentmonitor.bpp` | 「現在のゴーストのスコープIDのウインドウが表示されているモニターの色深度(bits per pixel)。」 | SSP 2.8.16 |
| `currentghost.scope(ID).currentmonitor.dpi`（本 spec の外） | 「現在のゴーストのスコープIDのウインドウが表示されているモニターのDPI。」 | SSP 2.8.16 |

ukadoc は次の点を書いていない（本 spec が決めて `doc/COMPAT_ARCHITECTURE.md` 8 節に残す）:

- 窓が 2 つのモニターにまたがるとき、どのモニターを「表示されているモニター」とするか。
- 窓がどのモニターにも重ならないとき（画面の外）に何を返すか。
- 窓の無いスコープ・負の番号のときに何を返すか。
- 座標が物理の画素か論理の画素か。
- `bpp` が何の値か（モニターの今の表示の形の 1 画素のビット数か、それ以外か）。
- 書き込み（SET）の定め（無い）。

### SSP の答え（`brief.md`・SSP 2.9.34）

| 名前 | SSP の答え |
|---|---|
| `currentghost.scope(0).currentmonitor.rect` | `-2560,195,0,1795` |
| `currentghost.scope(0).rect` | `-2563,819,-1732,1845` |

主の画面より左に在るモニターの座標が負の数で出る。窓の矩形（左 `-2563`・下 `1845`）はモニターの矩形（左 `-2560`・下 `1795`）から少しはみ出しており、それでも窓の大半が載るモニターが答えになっている。モニターの大きさ（2560×1600）は物理の画素。`work`・`primary`・`bpp`・窓の無いスコープの答えは測っていない。

### 実物で確かめた点（2026-12-18）

1. **隣の読み手。** `currentghost.scope(ID).rect` は `crates/areka-session/src/ghost_session_scope_rect.rs` の `ScopeRectSource` が答える。読まれた時にスコープ → 窓の印の表（`ScopeWindowTable`）で窓を引き、OS に 1 回だけ聞き、物理の画素・仮想画面の座標・右と下は外の最初の画素（`ScreenRect`）で答える。窓を持たないスコープ（無い番号・負の番号・窓が壊れた）はキャラクターの矩形を `0,0,0,0`、ほかを値なしで答え、書式の読めない名前は値なしで答える（`scope_selector`）。
2. **DPI の読み手。** `currentmonitor.dpi` は `crates/areka-session/src/ghost_session_scope_scale.rs` の `ScopeScaleSource` が、毎フレームの最後に書かれる表から答える（窓の絵に倍率がかかった時点の DPI）。窓を持たないスコープは値なし。areka 独自の `currentghost.balloon.scope(ID).currentmonitor.dpi` も在る（`doc/COMPAT_ARCHITECTURE.md` 8 節）。
3. **モニターの情報。** wintf の `Monitor`（`crates/wintf/src/ecs/window/monitor.rs`）は矩形・作業領域・DPI・主の画面かどうかを持ち、色深度は持たない。
4. **網羅台帳。** `property.toml` の 4 行は `status = "vocabulary-only"`・`owner = "scope-currentmonitor-property"`。今の書き込みは「受理＋警告＋値は変わらない」。
5. **覚え書き。** `OnDisplayChange`・`OnDisplayChangeEx` を起票しないことは、roadmap の覚え書きに既に在る。

## Boundary Context

- **In scope**:
  - `currentghost.scope(ID).currentmonitor.rect`・`.work`・`.primary`・`.bpp` の 4 つの名前の値を、今あるプロパティの読む道（MCP の `get_property`・台本の `\![get,property,…]`・SHIORI からの読み）で返すこと。
  - スコープの選び方の 4 つの場合（窓を持つ番号・窓を持たない番号・負の番号・読めない書式）の答え。
  - 窓がどのモニターに居るかの決め方（またがる・画面の外）と、窓が移った後・画面の構成が変わった後の値。
  - 決定論のテスト・実機の短い確かめ・網羅台帳の 4 行・`doc/COMPAT_ARCHITECTURE.md` 8 節の 1 行。
- **Out of scope**:
  - `currentmonitor.dpi`（完了 `shell-scale-linkage` の物・答え方を変えない）。
  - `OnDisplayChange`・`OnDisplayChangeEx`（画面の構成が変わった知らせ）。起票しない。
  - `currentghost.*` のほかの名前（`currentghost-property-others`）・`system.*` のモニターの一覧（`system-property-values`）。
  - 書き込み（正典に SET の定めが無い）。
  - バルーンの窓のモニターの名前（`currentghost.balloon.scope(ID).currentmonitor.rect` などの areka 独自の名前）。足さない（ukadoc に無く、台本「席替え」も使わない。使う者が現れたら足す）。
  - プロパティの仕組み（読む道・名前の解き方・名前の大小の規則）と、窓の置き方の決まりの変更。
  - 台本「席替え」の本文（ghost_dev のリポジトリの物）。
- **Adjacent expectations**:
  - 本 spec は、隣の `currentghost.scope(ID).rect` の答え方（座標の単位・原点・数の形・窓の無いスコープの扱い）に合わせ、その答え方を変えない。
  - 窓を動かす側（ドラッグ・`\![move]`・`window-timed-directives`・`window-snap`）が動かした結果を、本 spec は読むだけで、窓を動かさない。
  - 同じウェーブ C43 の約束（`.kiro/steering/roadmap.md` の C43 の行）に従い、`areka-session` の `lib.rs` に触らず、色深度を wintf の `ecs/window/` に足さない。

## Requirements

### Requirement 1: モニターの矩形を読める
**Objective:** As a ゴーストの作者, I want 窓が居るモニターの位置と大きさを読めること, so that 窓の矩形と比べて、窓が画面の左右のどちら寄りかを決められる

#### Acceptance Criteria
1. While ゴーストがスコープ ID のキャラクターの窓を持っている, when `currentghost.scope(ID).currentmonitor.rect` が読まれた, the areka shall 読まれた時点でその窓が居るモニターの矩形を「左,上,右,下」の 4 つの整数で答える。
2. The areka shall 4 つの数を、同じ時点の `currentghost.scope(ID).rect` と同じ座標の系（主の画面の左上を原点とする仮想画面の座標・物理の画素）で表す（主の画面より左や上に在るモニターでは負の数になる）。
3. The areka shall 右の数を「左＋幅」、下の数を「上＋高さ」とする（`currentghost.scope(ID).rect` と同じく、右端・下端の画素を含まない数）。
4. The areka shall 4 つの数を `,` でつなぎ、空白・符号の `+`・前ゼロを入れない（SSP の `-2560,195,0,1795` と同じ形）。
5. The areka shall スコープ 0（本体）・スコープ 1（相方）・スコープ 2 以降（3 人目以降）のどの窓にも、同じ名前の形で答える。

### Requirement 2: 作業領域を読める
**Objective:** As a ゴーストの作者, I want 窓が居るモニターのうち、タスクバーなどを除いた範囲を読めること, so that 窓を画面の端へ寄せるときにタスクバーに重ねずに置ける

#### Acceptance Criteria
1. While ゴーストがスコープ ID のキャラクターの窓を持っている, when `currentghost.scope(ID).currentmonitor.work` が読まれた, the areka shall 読まれた時点でその窓が居るモニターの作業領域（タスクバーなど OS が予約した範囲を除いた、窓を置ける範囲）を、要件 1.2〜1.4 と同じ座標の系・数の形で答える。
2. The areka shall 作業領域を、同じモニターの矩形（要件 1）の内側の範囲として答える（タスクバーの無いモニターでは矩形と同じ数になる）。
3. The areka shall 1 回の読み取りで答える作業領域の 4 つの数を、同じ 1 つのモニターの同じ時点の値から組む（ある時点の左上と別の時点の右下を混ぜない）。

### Requirement 3: 主の画面かどうかを読める
**Objective:** As a ゴーストの作者, I want 窓が居るモニターが主の画面かどうかを読めること, so that 主の画面とそれ以外で振る舞いを分けられる

#### Acceptance Criteria
1. While ゴーストがスコープ ID のキャラクターの窓を持っている, when `currentghost.scope(ID).currentmonitor.primary` が読まれた, the areka shall その窓が居るモニターが OS の主の画面なら `1`、それ以外なら `0` と答える。
2. The areka shall `1`・`0` のほかの文字（`true`・`false`・空白）を答えに含めない。

### Requirement 4: 色の深さを読める
**Objective:** As a ゴーストの作者, I want 窓が居るモニターの色の深さを読めること, so that SSP 向けに書いた台本が areka でも同じ値で動く

#### Acceptance Criteria
1. While ゴーストがスコープ ID のキャラクターの窓を持っている, when `currentghost.scope(ID).currentmonitor.bpp` が読まれた, the areka shall その窓が居るモニターの今の表示の 1 画素のビット数を、10 進の正の整数（例: `32`）で答える。値は OS がそのモニターの今の表示の形として持つ 1 画素のビット数とし、1 色あたりのビット数（HDR・10 ビットの表示の `10` など）を答えない。
2. If そのモニターの色の深さを OS から読めない, the areka shall 作った値や前の値を答えず値なしで答え、読めなかったことを記録に残す。

### Requirement 5: 窓が居るモニターの決め方と、変わった後の値
**Objective:** As a ゴーストの作者, I want 「窓が居るモニター」が窓の今の位置から決まり、窓が動いた後や画面の構成が変わった後に新しい値になること, so that 窓の矩形と比べたときに食い違わない

#### Acceptance Criteria
1. While 窓が 2 つ以上のモニターにまたがっている, the areka shall 窓の矩形との重なりが最も大きいモニターを「窓が居るモニター」とする（SSP の測りで、モニターから少しはみ出した窓にそのモニターが答えられたのと同じ・Windows の決め方と同じ）。
2. While 窓がどのモニターにも重なっていない（画面の外）, the areka shall 窓に最も近いモニターを「窓が居るモニター」とする。
3. The areka shall 1 回の読み取りの答えを、同じ時点の 1 つのモニターの値だけから組み、窓が動いていない間に読んだ 4 つの名前は同じ 1 つのモニターを指す（`rect` と `work` と `primary` と `bpp` が別々のモニターを指さない）。
4. When 窓が別のモニターへ移った（ドラッグ・`\![move]`・窓の置き直し）, the areka shall その後に受けた読み取りで、移った先のモニターの値を答える。
5. When 画面の構成が変わった（解像度・並び・主の画面の替わり・タスクバーの位置や大きさ・色の深さ）, the areka shall その後に受けた読み取りで、変わった後の値を答える。
6. The areka shall 値を、読まれた時点の画面の構成と窓の位置から求め、起動の時点や前の読み取りの時点の値を答えない。

### Requirement 6: 窓の無いスコープと読めない名前
**Objective:** As a ゴーストの作者, I want 窓の無いスコープや書式の誤った名前に対する答えが、隣の名前と同じ考え方であること, so that 作った値をモニターの本当の値と取り違えない

#### Acceptance Criteria
1. If 聞かれたスコープ ID のキャラクターの窓をゴーストが持たない（そのゴーストに無い番号・負の番号）, the areka shall 4 つの名前に値なしで答える（`currentmonitor.dpi` と同じ。`currentghost.scope(ID).rect` のキャラクターの `0,0,0,0` には合わせない。左上に大きさ 0 のモニターが在ると読めて、端へ寄せる計算を黙って誤らせるため）。
2. While ゴーストの起動の途中で窓がまだ作られていない, the areka shall 4 つの名前に、要件 6.1 と同じ答えを返す。
3. If 窓が壊された後に読まれた, the areka shall 壊れる前の値を答えず、要件 6.1 と同じ答えを返す。
4. If 名前の書式が読めない（例: `currentghost.scope().currentmonitor.rect`・`currentghost.scope(x).currentmonitor.rect`）, the areka shall 今の読み手と同じく値なしで答える。
5. When 前ゼロの付いた番号（`currentghost.scope(00).currentmonitor.rect`）を聞かれた, the areka shall 前ゼロの無い番号と同じ答えを返す（`currentghost.scope(ID).rect` と同じ）。
6. The areka shall 値なしを、今の「無い名前」と同じ答え（MCP では `NG:Cannot find such property name.`、ゴーストの道では今の「プロパティが無い」の答え）で返し、新しい答えの文を作らない。

### Requirement 7: 読む道・読みの性質
**Objective:** As a ゴーストの作者と MCP の道具を使う開発者, I want どの読む道でも同じ値が返り、読み取りが窓の動きを重くしないこと, so that 台本と自動試験で同じ値を頼れて、画面の更新が止まらない

#### Acceptance Criteria
1. The areka shall 4 つの名前を、今あるプロパティの読む道（MCP の `get_property`・台本の `\![get,property,…]`・SHIORI からの読み）のどれでも読めるようにし、同じ時点に同じ名前を読んだら同じ値を答える。
2. The areka shall 4 つの名前の値を、MCP の `ghost_name` で選んだゴースト・プロパティの道で聞いたゴーストの窓について答える。
3. When ゴーストを替えた・読み直した（`reload`）・areka を起動し直した, the areka shall 前のゴーストや前の起動の窓の値を答えず、今の窓の値を答える。
4. The areka shall 4 つの名前の値を保存のファイルに書かない。
5. The areka shall 読み取りに、窓を持つスレッドやほかのスレッドの処理の終わりを待たずに答える（`currentghost.scope(ID).rect` と同じ約束）。
6. The areka shall 窓が動くたび（ドラッグの毎フレームなど）や毎フレームに、4 つの名前の値を作り直したり出し直したりせず、読まれた時だけ値を求める。
7. The areka shall 通常の読み取りのたびに、警告以上の段の記録を残さない。
8. When 4 つの名前のどれかに書き込みが試みられた, the areka shall 値を変えず、`currentghost.scope(ID).rect` への書き込みと同じ答え（正典に SET の定めが無い名前の今の答え）を返す。
9. The areka shall 名前の英字の大小を、今の名前の規則（完了 `property-name-case-fold`）どおりに扱う。

### Requirement 8: 決定論のテストと実機の確かめ
**Objective:** As a 開発者, I want 上の約束を実の画面なしで毎回同じ結果で確かめ、本物の読み取りを実機で 1 回確かめられること, so that 回帰をいつでも見つけられ、偽の値だけで済ませない

#### Acceptance Criteria
1. The areka shall 要件 1〜6 の各場面（主の画面より左や上のモニター・タスクバーの在るモニターと無いモニター・主の画面とそれ以外・色の深さ・別のモニターへ移った後・画面の構成が変わった後・スコープ 0・1・2・窓の無い番号・負の番号・前ゼロ・読めない書式・起動の途中・窓が壊れた後・色の深さを読めない）を、実の窓・実の画面を使わず、偽のモニターの構成を差し込んだ決定論のテストで確かめる。窓がまたがる・画面の外の場面は、窓の今の矩形がモニターの読みへ渡り、返ったモニターの値をそのまま答えること（配線）を決定論のテストで確かめ、どのモニターを選ぶか（重なりが最も大きい・最も近い）は Windows の決め方に任せて要件 8.4 の実機テストで確かめる。
2. The areka shall MCP の `get_property` とゴーストのプロパティの道で同じ値・同じ値なしが返ることを、決定論のテストで確かめる。
3. The areka shall 同じ偽の構成で `currentghost.scope(ID).rect` と `currentghost.scope(ID).currentmonitor.rect` を読み、2 つが同じ座標の系で比べられることを、決定論のテストで確かめる。
4. The areka shall 本物の読み取り（OS からモニターの値を読む物）が、実の窓 1 枚について、その窓が居るモニターの矩形・作業領域・主の画面かどうか・色の深さを返すこと、モニターが 2 枚以上ある机ではまたがる矩形に重なりの大きいほうのモニターを答えること、画面から遠く離れた矩形にも値を答えることを、`#[ignore]` の実機テストで確かめる。
5. When 実機の確かめを行う, the 開発の手順 shall 排他テストの机を持ってから areka を起こし、MCP の `get_property` で 4 つの名前を読み、OS の画面の設定（モニターの位置と大きさ・タスクバーの位置・主の画面）と一致することを確かめ、終わったらすぐ机を返す。

### Requirement 9: 網羅台帳と文書
**Objective:** As a 開発者, I want 台帳と互換の文書が実装と合っていること, so that 後の spec と作者が今の答え方を引ける

#### Acceptance Criteria
1. When 本 spec の実装が終わった, the 開発の手順 shall 網羅台帳 `doc/ukadoc-coverage/ledger/property.toml` の 4 行を実装済みの状態へ改め、壊れ方・値の源・読み手とテストへの道を、`currentmonitor.dpi` の行と同じ形で書く。あわせて `currentmonitor.dpi` の行の書き込みの記述を、今の答え（areka だけが書く名前の答え）に直す。
2. When 本 spec の実装が終わった, the 開発の手順 shall `doc/COMPAT_ARCHITECTURE.md` 8 節（沈黙ルール対応表）の末尾に、ukadoc が書いていない点（窓がまたがる・画面の外のときのモニターの決め方・座標の単位と原点・窓の無いスコープの答え・`bpp` の値の意味）の決めを 1 行で足す。
3. The 開発の手順 shall 台本「席替え」の本文を areka のリポジトリへ写さない。

## 決めたこと（要件ディスカッション・2026-12-18・すべて推奨案で承認）

| # | 点 | 決め | 関わる要件 |
|---|---|---|---|
| 1 | 窓の無いスコープ（無い番号・負の番号・起動の途中・窓が壊れた後）の答え | 値なし（`currentmonitor.dpi` と同じ。`scope(ID).rect` の `0,0,0,0` には合わせない） | 6.1〜6.3 |
| 2 | バルーンの窓のモニターの名前（areka 独自）を足すか | 足さない（使う者が現れたら足す） | Boundary Context |
| 3 | `bpp` の値の意味 | OS がそのモニターの今の表示の形として持つ 1 画素のビット数（1 色あたりのビット数ではない）。HDR の画面で返る値は設計の段で確かめる | 4.1 |
| 4 | 窓がまたがる・画面の外のときのモニター | 重なりが最も大きいモニター・重ならなければ最も近いモニター（Windows の決め方・SSP の測りと同じ） | 5.1・5.2 |
| 5 | 実機の確かめ | 入れる（`#[ignore]` の実機テスト 1 本と、排他テストの机での MCP の短い確かめ 1 回） | 8.4・8.5 |

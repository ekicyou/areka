# Requirements Document

## Project Description (Input)
劇（play）は、設計の上でゴーストと同じ入れ物で、自分の master を `play/<名>/master/` に置く。いまの areka は master を `<入れ物>/ghost/master` に決め打ちして探すので、劇を読めない。areka を作る人にとっては、master の場所を書いた箇所が本番のコードに散らばっていて、置き場の決まりを 1 か所で変えられない。

この spec は、master フォルダを `<入れ物>/master` → `<入れ物>/ghost/master` の順に探す決まりを 1 つ作り、ゴーストにも劇にも同じに当てる。master の中身全部（SHIORI の DLL・`descript.txt`・辞書・`profile/`）と記憶の置き場は、この決まりで決まった master に従う。`<入れ物>/master` を持たない今までのゴーストは、今と同じに動く。詳細は `brief.md`（特に末尾の「2026-12-23 棚卸60の再測定」）と `doc/ideas/play-layer-folders-2026-11-28.md` の 2.4・2.7。

## Introduction
この spec は、master フォルダの探し方だけを変える。劇を入れる・並べる・始める機能は `play-package` が作り、ここで決めた探し方を使う。優先度の区分は A。

`<入れ物>/master` は ukadoc にも SSP にも無い、areka の拡張である。ukadoc の「全体の構成」は、ゴーストの中に `ghost/master` と `shell/master` を置く形だけを示す。

brief で決まっていなかった点は、2026-12-23 の要件の討議で開発者が決めた。末尾の「討議で決めたこと」にまとめた。

この文書で使う語:
- **入れ物**: ゴースト 1 体分のフォルダ（`<根>/ghost/<名>/`）、または劇 1 本分のフォルダ（`play/<名>/`）。
- **新しい置き場**: `<入れ物>/master/`。
- **今までの置き場**: `<入れ物>/ghost/master/`。
- **新しい置き場が使える**: 新しい置き場に `descript.txt` があり、その `type` が `ghost` で、入れ物の名前が下の「使えない名前」でないこと。
- **使えない名前**: 新しい置き場だけを持つゴーストのフォルダ名に使えない `ghost` と `shell`（大文字と小文字は区別しない）。
- **master**: 2 つの置き場のうち、その入れ物で使うと決まったほうのフォルダ。
- **根**: areka がゴースト・バルーン・シェルを探すフォルダ。並びで何本でも登録できる。
- **最上位のシェル**: `<根>/shell/<名>/` のシェル。どのゴーストにも属さない（完了 `freeshell-install`）。

## 調べて分かったこと

2026-12-23 に、手元のコードと文書を読んで確かめた。

| 事柄 | 分かったこと | 根拠 |
|---|---|---|
| master の場所を組む箇所 | 本番のコードで 13 か所・11 ファイル。brief の再測定と一致する | `ghost` と `master` をつなぐ箇所を検索した |
| master から入れ物を求める箇所 | 本番のコードに 2 か所あり、どちらも「master の 2 つ上」を入れ物とみなす。新しい置き場では 1 つ上が入れ物なので、2 つ上を見ると `<根>/ghost` を指す。brief には無い | `crates/areka-ghost/src/config.rs:53`・`crates/areka-ghost/src/shiori_wiring.rs:353` |
| ゴーストかどうかの見分け | 今までの置き場に `descript.txt` があるかで決まる。目録・起動の引数・2 体目の呼び出し・最上位のシェルの置き場の判定が、同じ見分けを使う | `crates/areka-ghost/src/catalog.rs:183`・`:465`、`catalog_shells.rs:24` |
| `master/descript.txt` を持つ、入れ物でないフォルダ | 今までのゴーストの中の `ghost/` と `shell/` は、どちらも直下に `master/descript.txt` を持つ。新しい置き場の有無だけで見分けると、この 2 つがゴーストに見える。brief には無い | ukadoc「全体の構成」、手元の検体 6 体 |
| インストールと更新 | 書き先は入れ物のフォルダで、master の場所を組まない。更新は `homeurl` と名前を読むときだけ master を見る | `crates/areka-nar/src/install.rs`、`crates/areka/src/update/desk.rs:536`・`:780` |
| 上書きのときの古いファイル | `refresh` の無い上書きは、前からあるファイルを残す。更新も、`delete.txt` に書かれたものしか消さない。作者が置き場を移すと、利用者の手元に両方の置き場が残りうる | `crates/areka-nar/src/install.rs` の `stage_placement`、ukadoc「delete.txt」 |
| 検体の最上位 | リポジトリのゴーストの書庫 6 本（`emo2`・`R_POST_and_KOMAINU`・`konnoyayame`・`claudia`・`emily4`・`dot_sakura`）の最上位に `master` は無い。取り寄せる検体 `pasta-in-windows` は開いていない | `vendors/sample_ghost/*.nar` の中の一覧を読んだ |
| 世の中のゴースト全体 | 最上位に `master` を偶然持つゴーストが無いとは**確かめていない**。6 本では全体を代表できない | — |
| 利用者が読む文言 | 起動できないときの告知と `--ghost` の記録のほか、`dist/README.txt` の 41・115・146 行がゴーストのフォルダの条件を、218・314・414 行などがアイコンの探す順と記憶の場所を `ghost\master` で説明する。`doc/freeshell.md` の 131 行も記憶の場所を書く。文書の行は brief に無い | `crates/areka-session/src/alert.rs:95`、`boot_config.rs:447` |

## Boundary Context
- **In scope**:
  - master を 2 つの置き場から選ぶ決まりと、その適用（目録・起動・切り替え・読み直し・2 体目の呼び出し・インストール・更新・面の書き出し・説明書・アイコン・記憶）。
  - 新しい置き場だけを持つ入れ物を、ゴーストとして見分けること。
  - 両方の置き場があるときの選び方と記録。
  - 利用者向けの文言・作者向けの文書・対応表（`doc/COMPAT_ARCHITECTURE.md` の 8 章）・決定論のテスト。
- **Out of scope**:
  - 劇の置き場 `play/`・`type,play` の書庫・劇の目録と起動（`play-package`）。
  - 入れ物の中の `ghost/` を配下のゴーストとして読むこと（`play-package`）。
  - 素材の探す順と識別子（`ghost-material-metadata`）、ゴーストの UUID（`ghost-uuid`）。
  - 新しい置き場を使うゴーストを SSP で動かすこと。
  - シェルの `master`（`shell/master`）の扱い。
  - 開発用の道具（`tools/` の下）と、リポジトリの外の `pasta_check` を新しい置き場に対応させること。
- **Adjacent expectations**:
  - `play-package` は劇のフォルダを入れ物として渡し、この決まりで決まった master を使う。
  - `freeshell-install`（完了）の、最上位のシェルの記憶をゴーストの master の下に置く決まりは変えない。master が新しい置き場なら、その記憶も新しい置き場の下になる。
  - `multi-ghost-runtime`（完了）で何体も動いているとき、master はゴーストごとに決まる。
  - `ghost-material-metadata`・`ghost-uuid` は同じファイルを触るので、同時に実装しない。

## Requirements

### Requirement 1: master の選び方
**Objective:** As a 劇とゴーストの作者, I want master を入れ物の直下に置けること, so that 劇の `ghost/` を配下のゴーストのために空けられる

#### Acceptance Criteria
1. When 入れ物の新しい置き場が使える（`descript.txt` があり、`type` が `ghost`）, the areka shall 新しい置き場を master とする。
2. When 新しい置き場に `descript.txt` が無いか、`descript.txt` の `type` が無い・`ghost` でないとき、今までの置き場に `descript.txt` がある, the areka shall 今までの置き場を master とする。使えない名前の入れ物は 2.6 に従う。
3. If 新しい置き場が使えず、今までの置き場にも `descript.txt` が無い, the areka shall 今までの置き場に `descript.txt` が無いときと同じに扱う（目録に出さない・起動できない）。
4. If 使えない名前でない入れ物で、新しい置き場の `descript.txt` があるのに読めない, the areka shall 今までの置き場へ移らず、今までの置き場の `descript.txt` が読めないときと同じ失敗として扱う。
5. The areka shall ゴーストのフォルダにも劇のフォルダにも、同じ選び方を当てる。
6. The areka shall 1 つの master を丸ごと使い、2 つの置き場のファイルを混ぜない。master に無いファイルを、もう一方の置き場から補わない。

### Requirement 2: ゴーストの見分け
**Objective:** As a ゴーストの作者, I want 新しい置き場だけを持つゴーストも今までのゴーストと同じ入口で使えること, so that 置き場の違いで使えない機能が出ない

#### Acceptance Criteria
1. When 根の `ghost/` の直下に、新しい置き場だけを持つゴーストのフォルダ（使えない名前のものを除く。2.2・2.3 も同じ）がある, the areka shall そのゴーストを今までのゴーストと同じに目録へ載せ、名前などの素性を master の `descript.txt` から読む。
2. When 新しい置き場だけを持つゴーストのフォルダが、起動の引数・`--ghost`・`--offline-dump`・エイリアス・2 体目の呼び出しのどれかで渡された, the areka shall 今までのゴーストのフォルダと同じに受け取る。
3. When 新しい置き場だけを持つゴーストのフォルダそのものが根として登録された, the areka shall その中の `shell/` をゴーストのシェルとして扱い、最上位のシェルの置き場にしない。
4. If 渡されたフォルダが、ゴーストの入れ物の中の `ghost/` か `shell/` そのものである, the areka shall その入れ物の master がどちらの置き場でも、直下に `master/descript.txt` があってもゴーストのフォルダとみなさず、今と同じに断る。
5. When 目録を読む場所に、シェルかバルーンを `master` という名前で持つだけのフォルダ（例: シェルの作業フォルダ `emo2-shell/master/`）がある, the areka shall そのフォルダをゴーストとして載せない。
6. While 入れ物のフォルダ名が `ghost` か `shell` である, the areka shall 新しい置き場を見ず、今までの置き場だけでゴーストかどうかを決める。

### Requirement 3: master に従う範囲
**Objective:** As a 新しい置き場を使う作者, I want master の中身が全部同じ場所から読まれること, so that SHIORI・辞書・設定が食い違わない

#### Acceptance Criteria
1. When ゴーストが起動する, the areka shall SHIORI の DLL を master から読み込み、SHIORI へ渡すフォルダを master にする。
2. The areka shall 今までの置き場を基準にしていたファイルの探し方（台本の相対パス・アイコン・マウスカーソルなど）と、説明書の設定（`readme`・`readme.charset`）の読みを、master を基準にして行う。探す順は変えない。説明書のファイルは、今と同じく入れ物の直下で探す。
3. When 探す順に「ゴーストのフォルダ」が含まれる, the areka shall master がどちらの置き場でも、入れ物のフォルダをゴーストのフォルダとして使う。
4. The areka shall 記録と画面に出すゴーストの名前とフォルダを、master がどちらの置き場でも、入れ物のフォルダをもとに決める。
5. When ゴーストの `descript.txt` を読み直す, the areka shall 起動のときに決めた master の `descript.txt` を読む。
6. When ゴーストのネットワーク更新の対象を調べる, the areka shall `homeurl` と名前を、起動のときに決めた master の `descript.txt` から読む。書き先は今と同じく入れ物のフォルダとする。
7. When ゴースト・シェル・追加ファイルの書庫をインストールする, the areka shall 書庫の中の場所のまま入れ、master に合わせて置き場を移さない。`accept` の照合に使う名前は、動いている宛先のゴーストが、起動のときに決めた master の `descript.txt` から読む。
8. While ゴーストが動いている, the areka shall 起動のときに決めた master を使い続ける。動いている間に置き場のファイルが増減したときは、そのゴーストを次に起動したときに選び直す。`\![reload,ghost]` と更新の後の読み直しは、ゴーストを起動し直すので、選び直しに含む。

### Requirement 4: 記憶の置き場
**Objective:** As a areka の利用者, I want ゴーストの記憶が読む場所と書く場所で食い違わないこと, so that 覚えさせたことが次の起動で戻る

#### Acceptance Criteria
1. The areka shall ゴーストの記憶を `<master>/profile/areka/` に置く。
2. When ゴーストが最上位のシェルを使う, the areka shall そのシェルの記憶を、同じ `<master>/profile/areka/` の下に、今と同じフォルダ名の決め方で置く。
3. The areka shall 起動の前に記憶を読む場所・書けるかを確かめる場所・起動の後に読み書きする場所を、同じ master の下にそろえる。
4. When master が前回の起動と違う置き場に変わった, the areka shall 前の置き場の記憶を移さず、消さず、新しい master の記憶だけを使う。

### Requirement 5: 両方の置き場があるとき
**Objective:** As a ゴーストの作者, I want どちらの置き場が使われたかを記録で知ること, so that 直したファイルが効かない原因を調べられる

#### Acceptance Criteria
1. While 新しい置き場が使え、今までの置き場にも `descript.txt` がある, when そのゴーストの起動を試みる, the areka shall 新しい置き場を使い、使った置き場と使わなかった置き場のパスを警告として 1 件記録する。
2. While 新しい置き場のフォルダがあるのに使えない, when そのゴースト（使えない名前のものを除く）の起動を今までの置き場で試みる, the areka shall 新しい置き場を使わなかったことと、その理由（`descript.txt` が無い・`type` が無い・`type` が `ghost` でない）を 1 件記録する。警告にはしない。
3. The areka shall 要件 5.1・5.2 の記録を、起動が成功しても失敗しても残し、失敗の後の自動の再試行を含めて起動 1 回につき 1 件までとする。目録を読むたびには残さない。
4. The areka shall 要件 5.1・5.2 のときに、利用者へのダイアログを出さない。

### Requirement 6: 今までのゴーストを変えない
**Objective:** As a areka の利用者, I want 今あるゴーストがそのまま動くこと, so that areka を新しくしても何も直さずに済む

#### Acceptance Criteria
1. While 入れ物の直下に `master` フォルダが無い, the areka shall 目録・起動・切り替え・読み直し・更新・記憶の場所を、この spec の前と同じにする。
2. The areka shall 今までの置き場にある記憶を、この spec の前と同じ場所で読み書きし、移し替えを求めない。
3. The areka shall 最上位に `master` フォルダを偶然持つゴーストを、その `master` に `type` が `ghost` の `descript.txt` が無いかぎり、今までの置き場で動かす。

残る危険: 最上位の `master` に `type,ghost` の `descript.txt` を偶然持つゴーストは、今と違う置き場で動く。公開されているゴーストにあるかは確かめていない。調査は実装の条件にせず、起きたときは要件 5.1 の警告で見つける。

### Requirement 7: 利用者向けの文言
**Objective:** As a areka の利用者, I want 起動できないときの案内が、受け取れるフォルダの形と合っていること, so that 正しいフォルダを置ける

#### Acceptance Criteria
1. When ゴーストが無くて起動できないことを知らせる, the areka shall 置くフォルダの条件として、今までの置き場と新しい置き場の両方を示し、今までの置き場を先に書く。
2. When `--ghost` のフォルダがゴーストでないことを記録する, the areka shall 2 つの置き場のどちらにも、使える `descript.txt` が無いことが分かる文にする。
3. When 特定の `descript.txt` を読めないことを記録する, the areka shall 実際に読もうとしたファイルのパスを示す。
4. When `shiori` の値が master の外を指すことを記録する, the areka shall 使った master のパスを示し、今までの置き場と決めつけた文にしない。

### Requirement 8: 文書
**Objective:** As a ゴーストと劇の作者, I want 新しい置き場の決まりと SSP との違いを文書で読めること, so that 配る相手に合わせて置き場を選べる

#### Acceptance Criteria
1. The 作者向けの文書 shall `doc/` の独立した 1 枚とし、次を書く: 2 つの置き場を探す順、master とみなす条件（`type,ghost` が要ること）、master に置くもの、両方あるときに使われるほう、記憶の場所。
2. The 作者向けの文書 shall 新しい置き場を使うゴーストは SSP では動かないことと、SSP でも動かすゴーストは今までの置き場を使うことを書く。新しい置き場だけを持つゴーストのフォルダ名に `ghost`・`shell` を使えないことも書く。
3. The 作者向けの文書 shall 公開した後に置き場を移すと、利用者の手元に古い置き場が残りうること、`delete.txt` で消せること、ゴーストの記憶と SHIORI が保存したデータが引き継がれないことを書く。
4. The 作者向けの文書 shall 追加ファイルの書庫は、宛先のゴーストの置き場に合わせて作ることを書く。
5. The 対応表 shall 新しい置き場が areka の拡張であることと、選び方・記録の決まりを載せる。
6. The 利用者向けの説明（実装の時点の `main` で説明の元になる文書。`dist/README.txt` か、引っ越しの後のマニュアル）と `doc/freeshell.md` shall ゴーストのフォルダの条件・アイコンを探す場所・記憶の場所を書いた今の行を、新しい置き場でも正しい説明に改める。節は足さない。
7. The 作者向けの文書 shall 置き場を移すと、辞書や台本に書いた master の外への相対パス（`..\..\shell\…` など）が 1 段ずれることと、pasta の VS Code 拡張と `pasta_check` の説明が今までの置き場だけを挙げていることを書く。

### Requirement 9: 確かめ
**Objective:** As a areka の開発者, I want 選び方と今までどおりの動きを決定論のテストで確かめること, so that 劇を載せる前に、今あるゴーストを壊していないと示せる

#### Acceptance Criteria
1. The 確かめ shall 新しい置き場の 4 つの状態（フォルダが無い・フォルダだけある・`descript.txt` の `type` が無いか `ghost` でない・使える）と、今までの置き場の 3 つの状態（フォルダが無い・フォルダだけある・`descript.txt` がある）の 12 通りで、決まる master と記録の種類を固定する。
2. The 確かめ shall 新しい置き場だけを持つゴーストについて、目録・起動の解決・切り替え・`descript.txt` の読み直し・更新の対象・説明書・アイコンが、master と入れ物のフォルダを正しく使うことを固定する。
3. The 確かめ shall 新しい置き場だけを持つゴーストについて、起動の前に読む記憶・書けるかの確かめ・起動の後の記憶・最上位のシェルの記憶が、すべて同じ master の下にあることを固定する。
4. The 確かめ shall 要件 2.3〜2.6 の見分けを固定する。
5. The 確かめ shall 今までの置き場だけを持つゴーストの今あるテストが、期待する値を変えずに通ることを示す。
6. The 確かめ shall 本番のコードに、master の選び方を通らずに置き場を決める箇所と、master から決まった段数を上がって入れ物を求める箇所が残っていないことを示す。
7. The 確かめ shall 新しい置き場の `descript.txt` があるのに読めないとき、今までの置き場へ移らないこと（要件 1.4）を固定する。

## 討議で決めたこと

2026-12-23 に、開発者が 8 件とも推奨案で承認した。

| 議題 | 決めたこと | 理由 | 要件 |
|---|---|---|---|
| 1 | 新しい置き場は、`descript.txt` があり `type` が `ghost` のときだけ使う。あるのに読めないときは、今までの置き場へ移らず失敗にする。劇に別の種別を認めるかは `play-package` が決める | ukadoc は `type` を「省略不可」とする。`descript.txt` の有無だけで見ると、シェルの作業フォルダ（`dist/README.txt` の例 `D:\repos\emo2-shell\master`）がゴーストとして目録に並ぶ | 1.1〜1.4・2.5 |
| 2 | 入れ物の中の `ghost/`・`shell/` を渡されたら断る | `--ghost` でフォルダを 1 段間違えたときに、いつもの選び方で起動する今の動きを残す | 2.4 |
| 3 | 動いている間は master を替えない | 途中で替えると、位置の記憶などを書く場所と読む場所が食い違う | 3.8 |
| 4 | 置き場が移っても、記憶を移さず、消さない | areka の記憶だけ移しても、SHIORI が保存したデータは残る | 4.4・8.3 |
| 5 | 両方使える状態なら警告、使わなかっただけなら警告でない記録。起動の失敗でも残し、再試行を含めて 1 件 | 失敗の原因を調べるときに要る | 5.1〜5.4 |
| 6 | 告知と記録に両方の置き場を書き、今までの置き場を先にする | 片方だけでは、受け取れるフォルダを案内しない | 7.1・7.2 |
| 7 | 作者向けは `doc/` に 1 枚足す。利用者向けは今ある行だけを直す | `doc/freeshell.md` はフリーシェルの書式で、ゴーストの作者が見つけにくい | 8.1・8.6 |
| 8 | 公開されているゴーストの調査を、実装の条件にしない | 議題 1 の条件で当たる形が限られ、当たっても警告で分かる | 6.3 |

設計の討議（2026-12-23）で、使えない名前（`ghost`・`shell`）を要件 2.1〜2.3・2.6・5.2・8.2 に足した。フォルダの形だけでは、入れ物の中の `ghost/`・`shell/` と区別できないため。

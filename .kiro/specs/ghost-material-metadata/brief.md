# Brief: ghost-material-metadata

## Problem

- **演劇の作者**（pasta で書くノベル）: 演劇は、任意のゴーストの任意のシェルを役者に借りる（2026-10-28 議題 4 の開発者の追記）。けれど areka には、ゴースト・シェル・バルーンを「どれか」と指す安定した宛名が無い。借りてよいか、シェルが背景か役者かトークの場所か、作者は誰でどこで配っているかも、読める所が無い。
- **素材の作者**: 自分のシェルを、ゴーストに入れずに単体で公開したい人がいるかもしれない（開発者「シェルだけ公開したい人がいるかもしれないので」）。
- **利用者**: 演劇が借りたシェルの作者や配布の場所を知る手立てが無い。
- **開発者**（2026-10-28 `/kiro-discovery`・M1「素材 ID とメタデータ契約」）。原文と決めたこと（議題 5・6・7・11）は `doc/ideas/novel-platform.md`。

## Current State

起票のときの実測（main `d6054e4d`）:

- **正典の descript.txt**（ukadoc）に、ゴースト・シェル・バルーンのどれにも次のキーが既にある。
  - `id,ID名`: 半角英数（SSP は全文字を許す）。「今のところ起動時のコンソールのような表示に出てくる以外の用途はない」。
  - `craftman`・`craftmanw`: 作者の名前。`craftmanurl,URL`: 作者の URL。`homeurl`: ネットワーク更新の更新先。
  - 手本: プラグインの `id` は GUID で「一度決定したら変更してはならない」。
- **areka の目録**: `crates/areka-ghost/src/catalog.rs` の `list_ghosts`・`list_balloons`・`list_shells`。素性の型 `Identity`（112〜138 行）は 7 項目＝`folder`・`name`・`craftman`・`craftmanw`・`id`・`readme`・`has_thumbnail`。コメント「7 項目以外は足さない（要件 2.9）」＝完了 `baseware-root-layout` の要件 2.9（目録の素性に `sakura.name` を足さない）。**`craftmanurl` は持たない**。`homeurl` は別の関数（同 328 行付近）がネットワーク更新のために読む。
- **install.txt**: `crates/areka-nar/src/manifest.rs` の `InstallManifest` は `kind`・`name`・`directory`・`accept`・`existing`・`companions`・`warnings`・`charset_declared` だけ。ID・作者・ライセンスの欄は無い。利用条件の本文（`terms.txt`／`terms.md`）は `crates/areka/src/install/terms.rs` が画面に出すだけ。
- **バルーンを探す順の前例**: 完了 `ghost-inner-balloon` は「ゴーストの中の `balloon\<名>\` → 置き場の `balloon\<名>\`」の順に探す。`dev-folder-alias` は「エイリアス → 根の並びの上から」。
- **シェルの単体の置き場は無い**: SSP では、シェルは必ずどこかのゴーストの中に入る（`type,shell` は入れ先のゴーストを持つ）。
- **差し替え・借用・席・役割の考えは 0**（brief を cameo・swappable・slot・role で引いて 0 件。コードの `GhostSlot` は「動いているゴーストを入れる箱」で別物）。

## Desired Outcome

- ゴースト・シェル・バルーン・演劇を、素材 ID（`種別:id`）で指せる。同梱の素材は親の ID を前に付ける（`shell:foo/default`）。単体のフリー素材は前に何も付けない。
- 演劇の中で短く書いた ID が、決まった探す順で 1 つに決まる。当たらなければ既定へ戻し、「未導入」と記録して、取得先があれば示す。
- 作者・配布の場所・支援先・ライセンス・シェルの役割（character・background・stage）・「借りないで」の印・「演劇である」の印・演劇の席の要件を、descript.txt から読める。
- 目録の素性がこれらを持ち、メニューや About から作者の配布の場所・支援先へ案内できる。
- SSP との互換は壊れない（SSP は知らないキーを読み飛ばす）。
- 既存の素材（ID も新しいキーも無い）は今のまま動き、ID はフォルダ名で補われる。

## Approach

- **キー**（議題 6）: 正典のキー（`id`・`craftman`・`craftmanw`・`craftmanurl`）をそのまま使う。足りない分だけを areka の独自キーとして descript.txt に足す。頭に areka の印を付けて正典の名前と衝突させない（名前は要件の段で決める・たとえば `areka.` で始める）。席の要件は、正典の `surface*` ブレスと同じ書き方で演劇の descript に並べ、名付けも同じ型にする。別のファイルは作らない。「提供する能力」は使う側が現れるまで外す。開発者「まああとの議論で変わるかもしれないけど」。
- **ID の規則**（議題 7）: この spec が先に決め、外のリポジトリの U1（利用統計の仕様と登記簿・`doc/ideas/usage-stats.md`）は後でそれを写して、世界で 1 つであることの保証と偽装への手当て（登記簿）を足す。id の元は descript の `id`、空ならインストール先のフォルダ名（install.txt の `directory`）。手元で同じ ID が 2 つあれば、決まった順で最初の 1 つに決め、かぶりを記録する。作者向けの文書に「一度決めたら変えない」と書く。
- **探す順**（議題 7）: 要件の段で決める。開発者の叩き台（演劇 {play} から {shell} を探すとき）:
  1. `/play/{play}/shell/{shell}/`
  2. `/free-shell/{shell}/`
  3. `/ghost/{shell}/shell/master/`
  親まで書いた ID（`shell:{ghost}/{shell}`）は探さずにそれだけを指す（ゴーストの既定でないシェルを借りる道）。
- **借りてよいか**（議題 5）: オプトアウト。どのシェルも借りられ、作者が「借りないで」の印を書いたものだけ借りない。借りたシェルの作者表記（`craftman`・`craftmanurl`）を演劇の中で見られるようにする。利用者による差し替えも同じ規則。演劇の作者が「この席は替えさせない」と錠をかける側は要件の段で詰める。利用者が普段のゴーストでバルーンやシェルを替えるのは今のまま制限しない。

## Scope

- **In**: 素材 ID の形と導き方・探す順・かぶりと未導入の扱い・descript の独自キー（ライセンス・支援先・role・「借りないで」・「演劇である」・席の要件）・目録の素性の拡張（`craftmanurl` と足したキー・完了 `baseware-root-layout` の要件 2.9 の改め）・作者の配布の場所・支援先への案内・単体のフリーシェルの置き場（`/free-shell/`）とそのインストール・作者向けの書き方の文書・決定論のテスト。
- **Out**: 席に役者を立てて描くこと（`shell-multi-compose`）・演劇のパッケージの形と起動（pasta の依頼書の後・roadmap の受け口の節）・世界で 1 つであることの保証と登記簿（外の U1）・利用統計へ渡すこと（`areka-usage-stats`）・`pasta_check validate` の検査（pasta の持ち物・下の申し送り）。

## Boundary Candidates

- descript の独自キーの読み手（`areka-parsers` の descript・`areka-ghost` の目録）。
- 素材 ID の導き方と探す順（目録の上の解決の関数）。
- 単体のフリーシェルのインストール（`areka-nar`・`crates/areka/src/install/`）。
- 案内の入口（メニュー・About）。

## Out of Boundary

- シェルの中身の解析（surfaces.txt・SERIKO）。
- ネットワーク更新の決まり（`homeurl` の扱いは今のまま）。

## Upstream / Downstream

- **Upstream**: 働きの上の前提は無い。`audit-ghost-catalog`（v0.1.0 の後の隙間・目録の見直し）が目録を先に触るなら、その着地の後に。
- **Downstream**: `shell-multi-compose`（役者のシェルの宛名・role）・`areka-usage-stats`（素材 ID で集める）・演劇のパッケージ（受け口の節）・外の U1（ID の規則を写す）・pasta の P2（検査）。

## Existing Spec Touchpoints

- **Extends**: 完了 `baseware-root-layout` の要件 2.9（目録の素性を 7 項目に限る決まり）を改める。
- **Adjacent**: `install-package-type`（いつか・`type,package`＝単体のフリーシェルの置き場と近い）・`property-catalog-lists`（ghostlist などの一覧を目録から出す）・完了 `ghost-inner-balloon`（探す順の前例）・`dev-folder-alias`（探す順の先頭のエイリアス）。

## Constraints

- 区分 A（開発者が起票）・版は新しい段「ノベルゲーム基盤」（2026-10-28 議題 1・3）。
- 規模の見立て: M〜L。Opus。
- **pasta への相談（議題 11）**: この spec がウェーブに載ったら、要件の段の最初に、areka のセッションから pasta（SHIORI のエンジン・`C:\home\maz\git\pasta`）のセッションへ相談し、P2（`pasta_check validate` で新しいキーをどこまで検査するか）を決める。開発者「spec が次のウェーブに載ったタイミングで、areka セッションから pasta セッションを呼び出す形で相談して決めることにしましょう」。
  - 別のリポジトリにセッションを立てられるのは、開発者がその場所を言葉で指したときだけ。pasta のセッションが動いていれば直接手紙で相談する。動いていなければ、`/kiro-start` のときに開発者が「pasta のセッションと相談して」と添えるか、先に pasta のセッションを開いてもらう。
  - 相談の中身: 足すキーの一覧と書式・`pasta_check validate` に足す範囲・`pasta_check release` は手を入れずにキーが .nar に載ること。
- SSP との互換を壊さない（正典のキーの意味を変えない）。
- 失敗の経路は記録を残す（ID のかぶり・未導入・読めないキーは `warn!` を 1 行）。

> **2026-11-20 開発者との議論の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md`）: 遊ぶ人による役者の差し替え・差し替える素材への要求（原案の「スロット要件」）・「この席は替えさせない」の指定は、**brief のまま残す**（開発者「要らないわけがない。playの本質を議論した時に出てきた話題。」）。2026-11-19 の暫定の設計が、これらを「作らない」としたのは誤り。原案の記録に在る「錠」は、開発者の言葉ではない（原案の言葉は「swappable(差し替え許可)」）。役と舞台の定義は、立ち位置（スポットごとの座標）の決めを待つ。

> **2026-11-20 作り直しの後の決め**（全文は `doc/ideas/novel-decisions-2026-11-20.md` の末尾・骨組みは `doc/ideas/novel-redesign-2026-11-20/00-architecture.md`）: 立ち位置は、pasta が命令で渡す、と決まった（pasta の側で開発者が決めた）。役の宣言と、舞台の定義の席のキーは、この spec から外れる。素材 ID・探す順・借りないでの印・遊ぶ人による差し替え・差し替える素材への要求・「この席は替えさせない」の指定は、変わらない。借りたシェルの「どの側か」の渡し方は、pasta の取り決めの要件定義で決まる。

> **play 層と根のフォルダ階層の決め**（正本は `doc/ideas/play-layer-folders-2026-11-28.md`・要件の段で覆してよい）: 上の探す順の叩き台・`/free-shell/`・素材 ID の元は、次のとおりに改める。
> - 根の最上位は `play/`・`ghost/`・`balloon/`・`shell/`（フリーシェル）の 4 つ。フリーシェルの書庫は新しい種別 `type,freeshell` で、`shell/<directory>/` に入る（`/free-shell/` はやめる）。正典の `type,shell` は今までどおりゴーストの中へ入る。SSP には断られてよい。
> - 探す順は、ゴーストにも劇にも共通: 自分の入れ物の中の `<種別>/` → 最上位の `<種別>/`（根の登録順・最初に見つかったもの）。同じ根の中で同じ識別子が 2 つあれば、名前の順で先のものを採り、かぶりを記録に残す。他のゴーストのシェルは、まずゴーストを解いてから、その中の `shell/` を引く（叩き台の ③ は入れない）。
> - 識別子（素材 ID の id）は 3 段で決め、どの段で取ったかを記録する: `descript.txt` の `id` → そのフォルダの `install.txt` の `directory` → フォルダ名。識別子 → 置き場の表は、起動のたびに根を読んで作り直し、インストールのときに足す。
> - 記憶の置き場: 自分の入れ物の中の素材はその素材のフォルダの `profile/areka/`。入れ物の外から借りた素材の状態は、借りた側の `<master>/profile/areka/` に識別子を鍵にしてしまい、貸した側のフォルダには書かない。
> - 独自キーの「演劇である」は、`type,play` の種別に置き換わるので外す。Out の「演劇のパッケージの形と起動」は `play-package` の持ち物になった。master フォルダの解き方は `master-folder-resolve` の持ち物。

> **pasta の取り決め（取り決めの版 1）からの依頼 05「舞台」**（依頼書: https://github.com/ekicyou/pasta/blob/main/doc/areka-requests/05-stage.md ・食い違えば pasta の `book/src/reference/baseware-contract.md` が正・0.7.0 に要る・フェーズ 3 の前半）:
> - set のゴーストの探し方: `\![play,cast,set,スコープ,アクター名,ゴースト,シェル,側]` のゴースト識別子が空なら、劇の `shell/` → 最上位の `shell/` の順にシェルを探す。在れば、そのゴーストを `id` → `directory` → フォルダ名の順で探し、その `shell/` からシェルを引く。
> - アクター名を席の名前として読む: set のアクター名を、遊ぶ人が役者を差し替える席の名前とし、set に書いたゴーストとシェルを作者の候補とする。遊ぶ人がその席を差し替えていれば、差し替えたシェルを出す。役者の差し替えは利用者の設定として areka が持つ。
> - 差し替えた時の大きさの補正: 差し替えている間だけ、作者の候補のシェルと差し替えたシェルの大きさの比を、SHIORI の送った `\![play,scale,…]` に掛ける。比の取り方は areka が決める（この spec の要件の段）。差し替えたシェルではアクター仮想座標はそのシェルの絵の中の数になり、切り抜きの数はそのまま当てる。

## 2026-12-08 申し送り: pasta の用語の読み替え

この brief は、ノベルの働きを pasta の用語表（pasta の `.kiro/steering/novel-terms.md`）の言葉で書く。日付の付いた設計メモ（`doc/ideas/` の下）と `.kiro/steering/roadmap-history.md` は古い言葉のままなので、次の読み替えで読む。

- 早送り → **進める**（読み手が押して、今の 1 本の先へ進めること。`\![play,fastforward]` は「進める命令」。areka がバルーンのクリックで先へ進めるのも同じ働き。キーを押している間の送りは「キーを押している間だけ速く進める働き」と書く）
- 高速再生 → **既読スキップ**（`\![play,fastmode,1]`・`0` は「既読スキップモードの入切」。「スキップ」は単独で使わず、必ず「既読」を付ける）
- 並走・待たない印 → **パラレル**（パラレルの流れ・パラレルの区間。綴り `\![parallel]`・`\![parallel,1]`・`\![parallel,0]` は変わらない。spec のセッションを同時に走らせる意味の「並走」は別の語で、そのまま使う）
- オートの時間 → **クリック待ち時間**（「オート」は単独の名前にせず、クリック待ちモードの値〈オート・クリック〉としてだけ使う）
- セーブ・ロード → **保存・読込**（DLL や辞書を読むことは「読み込み」と書いて分ける）
- 物語（演じている中身） → **演劇**（`type,play` の入れ物の「劇」とは別）
- 名前の種類は 3 つ: モード（「〜モード」で値を渡し、続く）・命令（その場で 1 回）・ト書き（その 1 本に効く）。要件ではこの区別で名付ける。
- pasta の取り決めの章（`book/src/reference/baseware-contract.md`）の見出しが 2 つ変わる: 「続き・早送り・高速再生」→「続き・進める・既読スキップ」、「並走」→「パラレル」。見出しへ飛ぶリンクを足すときは新しいアンカー（`#続き進める既読スキップ`・`#パラレル`）を使う。

## 2026-12-14 申し送り: フリーシェルのインストールは `freeshell-install` が持つ

上の本文のうち、次の所はこの節が勝つ。

- **外すもの**: 最上位の `shell/` の根・`type,freeshell` ほかフリーシェルの書庫の受け入れ・最上位のシェルの更新と記憶。`crates/areka-nar` と `crates/areka/src/install/` は触らない見込み。
- **先に要るもの**: `freeshell-install`（最上位の `shell/` と、シェルの識別子を引く関数）。この spec は、その関数をゴースト・バルーン・劇へ広げる。
- 「分割の案」は済んだので要らない。
- **隣**: `composite-shell`（ほかのシェルのサーフェスを借りる合成シェル）。合成シェルは、ほかのゴーストの中のシェルも借りる。「借りないで」の印は合成シェルの借用にも効かせる。`composite-shell` が先に着地していれば、その読み込みに印の判定を足す。借りたシェルの作者の表記をどう見せるかは、この spec の要件の段で決める。
- **差し替えと表情**: 遊ぶ人が役者のシェルを差し替えると、サーフェス番号の割り当ても変わり、番号で書いた表情は崩れる。`composite-shell` のまとめ書き（`さくら/*` の借り先を 1 行で決める形）の借り先を入れ替えて差し替えるか、その表情の名前を持っていることを差し替える素材への要求にするかを、要件の段で決める。

## 申し送り（popup-menu-redesign より・2026-12-23 着地）

- 並び・まとめの見出し・区切り線は `crates/areka/src/menu/layout.rs` の `SECTIONS` だけが決める。`Frame::ORDER` は無くなり、枠の一覧は `Frame::ALL` になった。枠を足すときは `Frame::ALL` と、`layout.rs` のちょうど 1 か所に書く。
- 固定の項目のアイコンは `menu/icons.rs` が持つ。枠を足すとアイコンの行も要る。
- 詳細は `completed/popup-menu-redesign/design.md` の「Revalidation Triggers」。
- 同じフォルダの仮の設計（`provisional-design.md`・`provisional-design-validation.md`）は、無くなった `Frame::ORDER` を前提に書かれている。設計の段で測り直す。

## 申し送り（`crate-tangle-owners` より・2026-12-24）

- 配置（`areka-placement`）は `areka-ghost` に依存しない。`shell_facts.rs` と `actor_swap_ratio.rs` は、`areka-placement` でなく `areka-runtime` に置く。記憶の根の関数 `profile_areka_root` は `areka-user-data` から引く。
- 設計とタスクの文は、この形に直してある。
- 出どころ: `completed/crate-tangle-owners/requirements.md`「決めたこと」の決め 1、同 `design.md` の `ghost-material-metadata` の節。

## 申し送り（`shell-descript-default-surface` より・2026-12-24）

- 表示の側の既定の面をシェルの値から読む直しは、`shell-descript-default-surface` が引き取った。「次の棚卸へ渡すこと」の 3 は、これで持ち主が決まった。
- 優先の順の決まりを 2 か所に書かない。後に着地した側が 1 つにまとめる。設計の「この順は、差し替えの検査と比にだけ使う」は、向こうが先に着地していれば古くなるので、実装を始めるときの /kiro-validate-design で直す。
- 出どころ: `shell-descript-default-surface/requirements.md`「Boundary Context」。

## 決め: 素材の登記簿は作らない（開発者）

- 世界で 1 つの値と偽装への手当ては、正典の UUID と metainfo-standard の検証の決まりに任せる。外の U1 に登記簿は置かない。
- 上の本文と `requirements.md` の「登記簿」への言及は、この決めで読み替える。

## 申し送り（menu-thumbnail-preview より・2026-12-27）

- `Identity::has_thumbnail` は、`menu-thumbnail-preview` の着地で無くなる。設計が写している `Identity` の形から、この欄を除く。サムネイルの有無は `catalog.rs` の `thumbnail_files` で調べる。

## 2026-12-31 棚卸69の再測定（main 137efa233）

- 前提の変化: `crates/areka-emo-present/src/shell_target.rs` は 990 行になった（設計は 968）。`read_shell_front` の切り出しを、このファイルに行を足すほかの直しより先に行う。
- 並び: `master-folder-resolve` が先に着地すると、master フォルダは `GhostHome` で引くだけで済む。この spec が先だと、向こうが新しいファイルも直すことになるので、向こうを先にする。
- 同時に実装しない相手: `ghost-uuid`・`property-catalog-lists`・`master-folder-resolve`（`catalog.rs`）・`double-boot-guard`（`main.rs`・`install/worker.rs`）・`menu/` に項目を足す spec。
- 規模: 47 タスク。タスク 1.1 の SSP の測りが外れたら、実装を止めて報告する。優先度の区分: A。
- 読み替え: 依頼 05 の `\![play,cast,set,…]`・`\![play,cast,clear…]` は `\![actor,enter,…]`・`\![actor,leave…]` に替わった。引数は `shell-multi-compose` が持つ。

## 申し送り（`shell-surfaces-split-files` より・2027-01-01・着地）

- `load_shell_target_with` の前半は、`surfaces.txt` の 1 枚でなく、`read_surfaces_files`（`crates/areka-emo-present/src/shell_target_surfaces_files.rs`）で分けたファイルも順に読む。設計の `read_shell_front` は、`surfaces.txt` を `parse_all` に通す段をこの呼び出しに替えて移す。
- 出どころ: `completed/shell-surfaces-split-files/design.md`。

## 申し送り（`double-boot-guard` より・2027-01-02・着地）

- **変わった事実**: `main.rs` は、二重起動の見張りの入口 `boot_handoff::enter` を `log_file::start` より前に通る。引き渡して終わる 2 つ目は `resolve_boot` まで進まない。
- **変わった事実**: `install/worker.rs` は、引き渡された依頼（`InstallOrigin::Handoff`）の結果を札で返す。
- **見直しが要る論点**: 起動の調べのスレッドと `MaterialNotes` は、見張りを取った後に作る。2 つ目の起動で目録を読まないため。
- **参照先**: `completed/double-boot-guard/design.md`の「Revalidation Triggers」。

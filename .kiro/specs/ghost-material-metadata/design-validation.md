# 設計の検証レポート: ghost-material-metadata

- 対象: `design.md`（2026-12-23・1,280 行）・`requirements.md`・`research.md`・`spec.json`
- 照らした物: steering（`product.md`・`tech.md`・`structure.md`）と、今の作業ブランチのソース（下の「コードと照らした結果」に挙げたファイル）
- 進め方: `/kiro-validate-design` の手順（分析 → 重大な問題 → 良い点 → 判定）を、質問なしで実行した

**確かめていないこと**: このレポートは Linux のクラウドのセッションで書いた。Windows のビルド・テスト・実機の動き・SSP の動き・処理時間は確かめていない。下の指摘は、ソースを読んで分かったことだけを根拠にしている。読んだだけで実行していない箇所には「未確認」と書く。

## 要約

設計は、クレートの向き・1,000 行の上限・今ある関数の署名とほぼ合っていて、要件の 111 項目（1.1〜13.8）はすべて部品に割り当てられている。討議の決め（接頭辞なし・「席」を使わない・差し替えは作者の宣言があるときだけ・spec を分けない・UUID は最後の段・利用条件はファイル）に反する箇所は無い。ただし、記録を出す関数の署名が呼び出し元と合わない点、選択の記憶の書式、借りた素材の状態のフォルダ名の 3 つは、タスクを作る前に設計を直す必要がある。どれも設計の討議の中で直せる大きさなので、判定は **条件つきの GO** とする。

## コードと照らした結果

| 設計が前提にした物 | 今のコード | 結果 |
|---|---|---|
| `shell_id.rs` の `resolve`・`memory_folder`・`shell_memory_root`・`shell_id_clashes` | 143 行。`resolve(descript_id, shell_dir)` は私有、`memory_folder` も私有。`ShellId` は `Clone, Debug, PartialEq, Eq` | 合う。型の別名にしても今の呼び手は通る見込み（未確認: ビルド） |
| `catalog.rs` の `Identity`（`Default` つき）・`identity()`・`install_text`・`subdirs`・`folder_name` | 636 行。`identity(folder, top, descript)` は、ゴーストでは入れ物の最上位、シェルではシェルのフォルダを `top` に受ける | 合う。`install.txt` を読む場所は要件 1.2 と一致する |
| `catalog_roots.rs` の `BasewareRoots::present`・`fold_key`・`same_folder_name`・`merge` | 605 行。どれも在る | 合う |
| `catalog_shells.rs` の `holds_shared_shells` | 213 行。在る | 合う |
| `areka-parsers` の `parse_kv_with_line`（`pub(crate)`）・`parse_kv_lowercased` | 在る。`parse_kv_with_line` は書かれたままのキーで後の行が勝つ | 合う。`actor01.name` と `actor1.name` は別のキーとして残るので、同じ番号の重なりを見つけられる |
| `areka-sylphya` の `PersistKey`（`Copy`）・`file("…")`・`Refusal::FixedWriterOnly`・`load_scope`・`save_scope`・`persist_put` | 在る。`persist/mod.rs` 395 行・`keytable.rs` 272 行 | 合う。ただし `areka-session/src/alert.rs` に `PersistKey` を全部並べた `match` があり、直すファイルの一覧に無い（軽い指摘 1） |
| `areka-session` の `readme.rs`（`opener::submit`・`Destination.tag`）・`roots/report.rs`（`ReportOccasion`・`log_shell_id_clashes`） | 364 行・251 行。在る | 開く入口は合う。記録の入口は呼び出し元と合わない（重大な問題 1） |
| `areka` の `menu/info_frame.rs`・`captions.rs`・`MenuItem`（5 欄）・`MenuContext`（`seat`・`scope`） | 115 行・361 行。在る | 合う |
| `areka-placement` の `measure_char_native(scope, (&EmoWorld, &AtlasTable), &DefaultSurfaces)`・`DefaultSurfaces`（欄は私有）・`read_default_surfaces` | 在る | 合う。作り手を 1 つ足す設計のとおりで足りる |
| `areka-emo-present` の `shell_target.rs`（992 行）・`select_surface_images`・`alias_file`・`digit_image`・`list_file_names` | 在る。ただし読み込みの前半は関数に分かれておらず、`load_shell_target_with` の中に直に書かれている | 3 行を足して 995 行で、上限の内に収まる。前半を写す形になる点は軽い指摘 5 |
| `EmoWorld::build_with_images_quiet`・`surface_ids`・`alias_snapshot`、`SurfaceKeys::character_alias`・`surface_name` | 在る | 合う |
| 「絵の外形は着せ替えの入り切りで変わらない」（`plan_extent.rs`） | `plan_extent.rs` の説明に「有効 bind 集合に依存せず静的に算出する」とある | 合う |
| クレートの向き | `Cargo.toml` で確かめた。`areka-ghost` → `areka-parsers`・`areka-sylphya`、`areka-placement` → `areka-ghost`・`areka-emo-present`、`areka-session` → `areka-placement`、`areka-emo-present` は `areka-ghost` を知らない | 設計が引いた呼び出しは、どれも今の向きで呼べる。`areka-emo-present` の依存の説明だけが不正確（軽い指摘 11） |

1,000 行を越えるファイルは無い見込みである。いちばん近いのは `shell_target.rs`（992 → 995 行）で、設計は越えたときの替えの形も書いている。

## 重大な問題（3 件）

### 🔴 重大な問題 1: 記録を出す関数が、今の呼び出し元とメニューの道に合わない

**懸念**: 2 つある。

1. `log_material_survey(world: &World, roots, occasion)` は World を受けるが、差し替える 4 つの呼び出し元のうち少なくとも 3 つは World を持たない。`boot_config.rs` の `resolve_boot_with` は World を作る前の関数で、引数に World が無い。`install/worker.rs` の `carry_record` は「背景のスレッドで呼ぶ」関数である。`roots/edit.rs` の `log_change` は別に起こしたスレッドで走る。`update/worker.rs` も、World には窓口への頼み（`DeskAsk`）でしか触れない。`MaterialNotes::clear` を World の資源に対して呼ぶ形のままでは、World を持たない呼び出し元から呼べない。
2. `locate` は、当たりで `info!`、未導入で `warn!` を中から出す決まりになっている。ところが `author_sheet` は、メニューを開くたびに `depend*` の全部を `locate` で引く。`list_candidates` と `material_id_of` も、シェル 1 つにつき `locate` を 1〜2 回呼ぶ。使い捨ての `MaterialNotes` が抑えるのはかぶりの記録だけなので、未導入の `warn!` と当たりの `info!` は、メニューを開くたび・一覧を作るたびに出る。設計の「メニューを開く道と、選べるシェルの一覧を作る道は、警告を出さない」と食い違う。

**影響**: 1 はコンパイルが通らず、タスク 12 の中で設計を決め直すことになる。2 は、未導入の素材を `depend*` に書いたゴーストで、右クリックのたびに同じ警告がログに積もる。要件 4.4 の「メニューを開くたびに同じ警告を出さない」の趣旨にも反する。

**直し方**:
- `log_material_survey` の引数を `(roots, notes: &MaterialNotes, occasion)` にする。`Arc<MaterialNotes>` は起動の入口で作り、インストール・更新・置き場の変更の仕事（ジョブ）を起こすときに写しを渡す。World の資源には同じ `Arc` を入れる。
- 探す関数を「記録を出さずに値を返す芯」と「記録を出す包み」に分ける。または `LookupContext` に、記録を出すかどうかの切り替えを持たせる（`areka-emo-present` の `LoadRecords::{Emit, Quiet}` と同じ形）。`author_sheet`・`list_candidates`・`material_id_of` は出さない側を使う。
- 起動のときの調べ（全ゴーストの中のシェルまで `descript.txt` を読む）は、`resolve_boot_with` の中で同期に行うと起動を遅らせる。`roots/edit.rs` と同じく別のスレッドで行う形を、最初から設計に書く。

**要件**: 3.10・4.3・4.4・5.5・8.10・10.4
**設計の該当箇所**: 「material_report」「material_store / material_lookup」の記録の段、「author_sheet / author_frame」、「actor_swap_candidates」、「Error Handling」の末尾

### 🔴 重大な問題 2: 選択の記憶（`areka.actor.swap`）の書式が、読まれ方と書かれ方に合わない

**懸念**: 3 つある。

1. 区切りが改行（`\n`）である。設計は、この鍵を SHIORI が `\![get,property,…]` で読めてよいと仮定している（Open Questions 2）。SHIORI/3.0 のリクエストは `Reference` の値をそのまま 1 行に書く（`areka-shiori-client/src/shiori3.rs` の `push_references`）。値に改行があると、2 行目からがヘッダーの行として SHIORI に届く。アクターの名前は演劇の作者が書く文字列である。手前で改行を落とす処理が在るかは未確認。先例の `areka.baseware.roots` は `|` で区切っている（`roots/resolve.rs` の `MEMORY_SEPARATOR`）。
2. 動いているゴーストの書きは `persist_put`（送りっぱなしで、書けたかを待たない）で、読みは sylphya の読み手から行う。鍵 1 つに全部のアクターを入れるので、`choose` と `reset` は毎回「全部を読む → 1 行を替える → 全部を書く」になる。前の書きが届く前に次の `choose` が読むと、前の選択が消える。読み手がどの時点の値を返すかは未確認。
3. 「読めなかった行は、次に書くときに落ちる」。書式に版の印が無いので、後の版が行の形を足すと、古い版で 1 度選んだだけで新しい形の行が消える。

**影響**: 記憶の書式は、公開した後に変えると利用者の選択が引き継がれない。差し替えを選ぶ画面の spec も、この書式を前提に作る（Revalidation Triggers）。着地の前に決め切る必要がある。

**直し方**:
- 区切りを改行でない字にする（先例に合わせるなら `|`。名前と素材 ID の中の `|` は `%7C` にする）。または、この鍵を名前で読むことも断る行を鍵の表に足す。どちらにするかを Open Questions 2 と一緒に決める。
- 動いている間は、読み戻した `SwapChoices` を World の資源（動いているゴーストごと）に持ち、それを元に書く。sqlite は書き写す先として扱う。`casting` も、登場のたびに記憶を読み直さずに済む。
- 読めなかった行は、捨てずに元の文字のまま持って書き戻す。

**要件**: 10.2・10.3・10.9・12.1・12.7・12.8
**設計の該当箇所**: 「設計で決めたこと」の 2 番、「actor_swap」の選択の書式、「actor_swap port」の State Management、「Physical Data Model」、「Open Questions」の 2

### 🔴 重大な問題 3: 借りた素材の状態のフォルダが、書かれた ID の綴りで決まる

**懸念**: `material_state_root` は、フォルダ名を引数の `id`（台本や宣言に書かれた素材 ID）の `parents` と `id` から作る。同じシェルでも、綴りが違えば別のフォルダになる。綴りが分かれる場面は、設計の中に 4 つある。識別子で書く場合と、フォルダ名で当てる場合（要件 3.6）。親をフォルダ名で書く場合。UUID の形で書く場合（要件 3.12）。素材の作者が後から `id` を足した場合。逆に、解けた識別子だけで名前を作ると、`dot_sakura.nar` のように 3 つのシェルが同じ `id` を持つゴーストで、3 つの状態が 1 つのフォルダに混ざる。

**影響**: 要件 12.3 は「素材ごとに分ける」と決めている。綴りごとに分かれると、台本の書き方を変えただけで着せ替えなどの状態が引き継がれない。フォルダ名は、公開した後に変えると利用者の状態が前の名前のフォルダに残る（`memory_folder` の説明と同じ）。呼び手（`composite-shell`・`shell-multi-compose`・`actor-enter`）が使い始める前の今が、直せる最後の時機である。

**直し方**:
- フォルダ名を作る前に、解けた素材を `material_id_of`（引き直せる形の素材 ID。識別子で当たるなら識別子、当たらないときだけフォルダ名）で 1 つの綴りにそろえる。`material_id_of` が `None` のときの扱い（書かれた綴りを使う、など）も決める。
- フォルダ名から作った段は、識別子から作った段と頭の字を変える（たとえば `dir-…`）。識別子 `x` のシェルと、フォルダ名 `x` のシェルが同じ名前にならない。
- 段は最大 3 つで、1 段が UTF-16 で 64 単位まである。`<ゴースト>/ghost/master/profile/areka/borrowed/shell/` の後ろに 200 字近く足すことがあるので、パスの長さ（260 字）に対する扱いを 1 行書く。areka が長いパスを有効にしているかは未確認。

**要件**: 12.2・12.3・2.6・3.6・3.12
**設計の該当箇所**: 「設計で決めたこと」の 3 番、「material_state」、「Data Models」の「借りた素材の状態のフォルダ」

## 軽い指摘

1. **`alert.rs` の直しが一覧に無い**。`crates/areka-session/src/alert.rs` の `remembered_text` は `PersistKey` を全部並べた `match` を持つ。`PersistKey::ActorSwap` を足すと、ここに 1 行足さないとビルドが通らない。「Modified Files」に足す。
2. **既定のシェルが今の決まりと違う**。設計は要件 10.8 の既定のシェルを `shell/master`（フォルダ名）と仮定している（Open Questions 4）。今のコードは `seriko.defaultsurfacedirectoryname`、無ければ `master` で決める（`areka-parsers/src/package/resolve_shell.rs` の `default_shell_name`。ukadoc にも在るキー）。`shell/master` を持たないゴーストで「出すシェルが無い」になる。今の決まりを使う。
3. **読めない `descript.txt` を見分ける読み手が無い**。`catalog::descript_of` は「無い」と「読めない」をどちらも `no_descript` で返す。`material_store` の 3 つの区分（読めた・在るのに読めない・素材でない）には、`catalog.rs` に区別を返す `pub(crate)` の読み手が要る。「Modified Files」の `catalog.rs` の行に足す。
4. **`identity()` が記録を出さない、とは言えない**。`Identity.ident` を `identity()` で組むと、`id` の無い素材では `install_text` を呼ぶ。`install_text` は読めないときに `warn!` を出す。目録はメニューを開くたびに読まれるので、読めない `install.txt` が 1 つあると毎回同じ警告が出る。
5. **面の番号と別名の読みは、前半を関数に切り出す形にする**。`load_shell_target_with` の前半は関数になっていないので、`read_surface_inventory` は 40 行ほどを写すことになる。前半を新しいファイルの 1 つの関数にして両方から呼べば、同じ結果になることを作りで保てて、`shell_target.rs` も 992 行から減る。設計の案では、食い違いを見つけるのが Windows だけのテストになる。なお `list_file_names` は、記録を出さない指定でも失敗の `error!` を出す。「記録は出さない」と書くなら、その扱いも決める。
6. **高さを測る関数は、復号器を引数で受ける**。`measure_side_height`・`ratio_for`・`casting` は中で COM と WIC を使うので、要件 11.2 を決定論のテストで確かめられない。設計のテストは `size_ratio`（計算だけ）しか挙げていない。今の採寸と同じく `&impl ElementDecoder` を受ければ、`areka-emo-atlas` の `MemoryDecoder`（`pub`）でテストできる。`casting` が比まで返す形だと、口のテストも COM を要る。出すシェルを決める口と、比を測る口を分ける。
7. **側が在るかの判定と、測る面の決め方をそろえる**。`side_exists` は「既定のサーフェスの番号が在る」で決めるが、`measure_char_native` は `initial_surface`（書かれた既定が無ければ組み込みの既定へ下がる）で測る。どちらの決め方を使うかを 1 つにする。
8. **`/` を含む識別子の書き間違いに気づけない**。`emily4` のゴーストの `id` は `Emily/Phase4.5` である。台本に `shell:Emily/Phase4.5/master` と書くと、親 2 つ（劇 `Emily`・ゴースト `Phase4.5`）と読まれ、未導入の警告だけが出る。警告に「`/` は `%2F` と書く」の案内を足すか、作者向けの文書の例に載せる。`%2F` などをそのまま含む識別子を手で書いたときに別の字へ戻ることも、同じ所に書く。
9. **劇の中のゴーストのシェルが `Owner` のどれかを決めていない**。`<劇>/ghost/<ゴースト>/shell/…` を劇が使うとき、`Own` か `Other` かで「借りないで」の結果が変わる（要件 6.5）。同じ入れ物に入れて配る物なので、`Own` と書いておく。
10. **目録の「隠れ」と、探す順が別の答えを出しうる**。目録は、エイリアスと同じフォルダ名の素材を隠す（`merge`）。探す順は `merge` を使わないので、メニューに出ない素材に素材 ID で当たることがある。それでよいかを 1 行書く。
11. **依存の説明が不正確**。`areka-emo-present` は `areka-parsers`・`areka-emo-compose` のほかに `areka-emo-atlas`・`areka-actor` も知る。設計の結論（`areka-ghost` を呼べない）は変わらない。
12. **SSP の測定に、合格の条件と、外れたときの案が無い**。測定は最初のタスクに置かれ、外れたら止めて報告する決まりも在る。足りないのは 2 つである。何を見て「同じに動く」とするか（起動する・エラーの窓が出ない・開発者向けのログに出ない・切り替えられる、など）と SSP の版。外れたときに開発者へ出す案（たとえば、同じ読み手で読める別のファイル）。案を先に 1 つ書いておくと、止まった後の討議が短くなる。
13. **「タスク 4 でキーの名前が `main` に入る」は成り立たない**。このリポジトリは 1 spec を 1 本の PR で入れる。キーの名前が `main` に入るのは `/kiro-complete` のときである。pasta へ知らせる時機を、そこに書き直す。「第 1 段は着地した日から使える」も、第 2 段と同じ日に着地する。
14. **キーの警告は、作者が書き直しても再起動まで出ない**。4 つの場面でだけ出す決まり（要件 4.4）のとおりだが、エイリアスで開発中の作者は、ゴーストを読み直しただけでは警告を見られない。作者向けの文書に書く。

## 問われた点への答え

- **要件の対応**: 111 項目すべてが「Requirements Traceability」の表に在る（機械的に照らした）。要件 8.1・8.2 の「劇の窓」は、劇の窓を作る spec へ送ると設計が明記している。
- **討議の決めとの食い違い**: 無い。`descript.txt` のキーに接頭辞は無い。`areka.actor.swap` は記憶の鍵で、今の記憶の鍵の名前の付け方と同じである。「席」は使っていない。署名の `seat: GhostSeatId` は今のコードの型の名前で、設計に断り書きが在る。
- **呼び手の無い部品を Windows なしで確かめられるか**: `areka-parsers` と `areka-ghost` の部品は、フォルダを読むだけなので COM なしで確かめられる（未確認: Linux でのビルド）。確かめられないのは、高さの測り（軽い指摘 6）と、面の番号の読みが本物の読み込みと同じ結果になること（軽い指摘 5）の 2 つである。
- **タスクの数（29・幅 26〜32・上限 30）**: 数は妥当だが、大きさがそろっていない。小さすぎるのは 25（状態のフォルダ・関数 1 つ）・26（鍵を 1 つ足す）・13（測定だけ）。大きすぎるのは 12（4 つの呼び出し元の差し替えに、重大な問題 1 の直しが乗る）・8・28。まとめるなら、25 を 11 へ、26 を 28 へ、13 を 12 へ、20 と 21 を 1 つにする。これで 25 になり、12 と 28 を 2 つに分けても 27 で、上限の内に収まる。
- **探す順のフォルダ名での当て方**: 要件 3.6 のとおりに作ると、先の置き場のフォルダ名が、後の置き場の識別子より先に当たる。設計はこれを受けて `material_id_of` が `None` を返す場合を用意している。弱い所は、どの綴りでも指せない素材が一覧から黙って消えることで、`debug!` の 1 行を足すと調べやすい。
- **大きさの比の既定のサーフェス**: ukadoc は、シェルの側の `*.seriko.defaultsurface` をゴーストの側より優先すると書いている（確かめた）。設計の順は正典に合う。表示の側はゴーストの側だけを読むままなので、比を測る面と、ゴーストとして起こしたときに出る面が違うシェルが在りうる。要件の「次の棚卸へ渡すこと」の 3 番に渡してある。

## 良い点

1. **借りる入口が 1 つで、絵を知らない層に置かれている**。探す順と「借りないで」の判定を `borrow` の 1 つの関数にまとめたので、印を通さない呼び方ができない。シェルの中身は `ShellFacts` の口で受け取るので、`areka-ghost` は絵も COM も知らないままで、出すシェルの決め方の 8 つの枝を偽の実装で確かめられる。`Cargo.toml` と照らして、クレートの向きを変えずに全部の呼び出しが引けることも確かめた。
2. **確かめていない値を表にして、外れたときに直す所まで書いている**。SSP の測定を最初のタスクに置き、骨組みが変わるのはその 1 件だけだと示している。`shell_id.rs` を型の別名で残す形も、最上位のシェルの記憶のフォルダ名を変えない（要件 1.6）ための小さい直しになっている。

## 判定

**GO（条件つき）**

**理由**: クレートの向き・ファイルの分け方・今ある関数との合い方に、作り直しが要るずれは無く、要件はすべて部品に割り当てられている。重大な問題の 3 件は、署名と書式とフォルダ名の決め直しで、骨組みを変えずに `design.md` の中で直せる。

**次にすること**:
1. 設計の討議（`/kiro-design-discussion ghost-material-metadata`）で、重大な問題の 3 件を議題にして `design.md` を直す。問題 2 と 3 は、公開した後に変えられない書式とフォルダ名なので、タスクを作る前に決め切る。
2. 軽い指摘の 1・2・3・6・13 は、同じ討議で `design.md` に反映する。ほかは、タスクの注意書きに回してよい。
3. 直した後に `/kiro-spec-tasks ghost-material-metadata` へ進む。タスクは、上のまとめ方で 27 前後にする。
4. PC で確かめること（このレポートでは未確認）: ビルドとテスト、SSP が知らないキーを読み飛ばすこと、目録と起動のときの調べに掛かる時間、4 段のメニューの見え方、`Reference` の値の改行が手前で落とされるかどうか、sylphya の読み手が書きの直後にどの値を返すか。

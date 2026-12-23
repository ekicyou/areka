# 設計レビュー: balloon-element-order

> 2026-12-23 `kiro-validate-design`（非対話）。対象は `design.md`・`requirements.md`・`research.md`・`brief.md` と steering（`product.md`・`tech.md`・`structure.md`・`logging.md`、`roadmap.md` と `roadmap-history.md` は本 spec の名前で検索）。
> 設計が述べる「今のコードの姿」は、文書を信じずに枝 `claude/charming-keller-9b495a` のソースを読んで確かめた。この環境は Linux で、Windows のビルドとテストは 1 本も走らせていない。
> 要件ディスカッションで決めた 8 件（`requirements.md` の文末・`research.md` 10 章）は、決め直しの対象にしていない。設計がその決めと食い違う所だけを指摘した。

## レビューの要約

設計は、決めた形（絵を箱の位置で層に分け、あいだに箱の面を挟む）を、計画を 1 本のまま保ち、前後の判断を `areka-emo-compose` の純粋な関数へ集める形で組んでいる。今のコードについての記述は、確かめた範囲でソースと合っていた。クレートの依存の向きも、設計が足す受け渡しの全部を通す。実装へ進めてよいが、要件 8.1 と食い違うコマが 1 種類あること、「届きうる」の測り方、重ねた絵のテストを書く口の 3 点を、設計ディスカッションで決めて `design.md` に書き足す必要がある。

## 確かめたこと（設計の主張とソースの突き合わせ）

| 設計の主張 | ソースで確かめた所 | 結果 |
|---|---|---|
| 依存の向きは compose → present → text → runtime → input。present は text を知らない | 各クレートの `Cargo.toml`。`areka-emo-present` の依存に `areka-emo-text` は無い。`areka-input` は `RuntimeWiring::presenter()` で表示層を読める（`frame/wiring.rs:292`） | 一致。`BoxSeat`（present）・`set_text_boxes`（runtime が呼ぶ）・`picture_over_box_hits`（input が呼ぶ）はどれも通る |
| 項の位置は出どころから求まる。根のすぐ下は `Element { number, nth }` か `Animation { id }` | `origin.rs`・`plan_static.rs`（行ごとに出どころを積む）・`plan_stage.rs` の `push_bind_layer`・`bind_steps.rs`（差し込まれた animation の親は差し込んだ側）・`plan_mix.rs` の `push`（項ごとに出どころを書く） | 一致。子のサーフェス・動く画像・取り込んだ絵の項も、親をたどれば根の行か animation に着く |
| 根の段の並びは「背面の塊 → element定義 → 前面の塊」 | `plan_stage.rs` の `open` | 一致。項の位置は添字について単調になる |
| 前面の層のまとめは、中に `SOURCE_OVER` でない項があるときだけ開き、位置 (0,0)・不透明度 1・`SOURCE_OVER`・出どころは根 | `plan.rs` の `Step::Front`（`fit: None`・`opacity: 1.0`）・`plan_mix.rs`（`NestWord::Front` は 2 つ目のまとめだけを開く） | 一致 |
| `base` が替えた絵の出どころは `base` を書いた animation | `plan_base.rs` の `replace_root`（積み荷の `origin` は animation の出どころ） | 一致。`base_origin` の 1 欄が要る理由は正しい（写す条件は下の「小さな気付き」1） |
| 後から当てる値を当てた計画は出どころを持たず、製品に呼び手が無い | `look_apply.rs:158-159`・`set_target_looks` の呼び出しは定義とテストだけ | 一致 |
| 奥を書き換えるかは定義から決まる | `SurfaceMaster` の element定義と animation（pattern定義の語・`background`・`insert` の相手）は `fold_boxes` に渡る面の表にある。取り込んだ絵は必ず `overlay`（`plan_always.rs` の `import_op`）。`start` 系で始まる animation は自分の番号の位置に描かれる。台本から animation の位置や語を変える口（`\![anim,offset]` など）は、検索した範囲に実装が無い | 定義だけで求まる |
| `DrawNodes` は層ごとに 1 つ持てば変えずに使える | `draw_nodes.rs` の `sync`（短くなった計画の後ろの節は隠して残す。形の違う所から後ろは消して作り直す） | 一致（前面の層のまとめを付け替える面だけ別。指摘 1） |
| `apply_show` は drain の相、箱の同期はその下流で提示の上流 | `areka-runtime/src/frame.rs`（272 行目 drain・338 行目 `run_text_scale_phase`・340 行目 `run_text_phase`） | 一致 |
| 新しい実体を作ったフレームで描画面まで作られる | wintf の係の並び（`world/mod.rs`）は PostLayout → PreRenderSurface（見た目と描画面を作る）→ RenderSurface → Composition | 係の並びは同じ tick で通る。画面の更新が 1 回にまとまるかは未確認（設計の M1 のとおり） |
| 箱の面は `insert_child` で作り直さずに動かせる | `surface_window_child.rs` の `attach_window_child` | 一致 |
| wintf の描画の並びと分類 | `placement.rs` の `child_class`・`wuc_children_order`、`visual_sync.rs` の `class_of` | 一致。`hit_test_ex` は `&World` を受け取るので、分類に読む 5 つの部品は引ける |
| areka は当たった兄弟を使わない | ポインタのハンドラは窓の実体にだけ付く（`areka-input/src/lib.rs:433`・`areka/src/menu/mod.rs:427`） | 一致 |
| 最初の版の縮めを確かめるテストは 2 本 | `ElementBelowImage` と警告の文面を全クレートで検索。`boxes_tests.rs:729`・`boxes_nesting_tests.rs:167` だけ | 一致 |
| 行数（`plan.rs` 707・`shell_target.rs` 992・`actor_present.rs` 962 ほか） | `wc -l` | 一致 |

要件 1.1〜10.6 の 63 件は、Traceability の表と Components の表を 1 件ずつ突き合わせた。受け持つ部品とテストの無い番号は無かった。受け持ちが実際には成り立たない所は、要件 8.1（指摘 1）、要件 8.3・1.9（指摘 2）、要件 1.2・3.5・4.1・4.2・4.4 のテスト（指摘 3）、要件 5.3 のカーソルの形（小さな気付き 4）である。

## 重要な指摘（3 件）

### 🔴 指摘 1: 文字の出ている箱の集合が変わるコマで、絵の層を 2 枚とも描き直す。要件 8.1 の決めと食い違う

- **懸念**: 設計は「文字が 1 字以上現れている間だけ分ける」。箱に 1 字目が現れるコマと、最後の字が消えるコマ（台詞の頭・`\c`・時間で消える）で、層を組み直す。このコマは絵の部品が変わらず箱の表示だけが変わるコマで、要件 8.1 が名指しする「文字が 1 字現れる」に当たる。層 0 は後ろの節を隠し、層 1 は節を見せるので、根のまとめが全面を覆う今の作りでは、どちらも全面の描き直しになる。要件ディスカッションの決め 1 は「要件 8.1 は、絵の描画面の描き直しも行わない、と読む」である。Traceability の 8.1 の行とテスト（「同じ集合の `set_text_boxes` は何もしない」）は、集合が変わるコマを扱っていない。
- **影響**: 文字送りの待ちがある普通の台本では、`\c` のたびに「空になるコマ」と「次の 1 字のコマ」の 2 回、窓の大きさの描画面 2 枚を描き直す。前面の層のまとめを付け替える面では、分け目の添字で項の形が変わる（絵の項と、まとめの閉じ）ので、`DrawNodes::sync` が分け目から後ろの節を消して作り直す。animation の再生中に台詞が進むと、要件 8.4 の「新規確保 0 件」にも当たる。複数の描画面が同じ画面の更新で替わるか（M1）が外れたときのちらつきも、サーフェスの切り替えだけでなく台詞のたびに出る。
- **提案**: 設計ディスカッションで次のどちらかを開発者が選び、`design.md` と要件に書く。⑴ 今の形のまま、要件 8.1 に「文字の出ている箱の集合が変わるコマを除く」と但し書きを足す。テストは「集合が同じコマは絵の層の描き直し 0 回、集合が変わるコマは層ごとに 1 回まで」で固定する。⑵ 1 度分けたら、表示しているサーフェスが替わるまで分けたままにする。組み直しは面ごとに 1 回で済むが、拡大率が 1 でないとき、文字の無い間の絵が半透明の縁で 1 枚の絵と僅かに変わるので、要件 1.7 の但し書きが要る（M3 の結果で決める）。どちらを選んでも、M2 の測りに「台詞の頭と `\c` を挟んだ再生」を足す。
- **対応する要件**: 8.1・8.4・1.7・1.10・3.4
- **設計の該当箇所**: 「いつ分けるか」・System Flows「1 フレームの順」・Requirements Traceability の 8.1 の行・Performance & Scalability・「設計ディスカッションへ渡すこと」の 1

### 🔴 指摘 2: 「届きうる」を絵の描く大きさで測ると、透明な余白を持つ絵で、ふつうのシェルも分かれる

- **懸念**: BoxReach は、element定義の行の届く範囲を「X,Y と描く大きさ」で求める。伺かのシェルでは、着せ替えやまばたきの絵を、サーフェスと同じ大きさの透明な PNG にして (0,0) に置く書き方がよく使われる（リポジトリの中の検体では数えていない）。この書き方の部品が箱より手前に 1 つあれば、不透明な画素が箱から離れていても `covered` が真になる。
- **影響**: 箱を持つシェルの多くで、文字が出るたびに描画面が 1 枚増え、指摘 1 の組み直しも起きる。設計が「いつ分けるか」で約束している「手前の部品が箱に届かないサーフェスは、文字が出ても 1 枚のまま」（要件 8.3・1.9）が、定義の上では成り立っても、実際のシェルではほとんど成り立たない。
- **提案**: 届く範囲を、不透明な画素を囲む矩形で測ると `design.md` に書く。材料は今の `AtlasTable` にある（`Placement::trim_offset` と `uv_rect` の大きさ。置き場の無い絵は空）。行の大きさの直し（`fit`）があれば、その倍率で写す。子のサーフェスと animation は、たどった先の絵の矩形の和にする。`box_reach_tests.rs` に「サーフェスと同じ大きさで、中身が箱から離れた絵は届かない」を足す。あわせて、描けない語でサーフェスを置く element定義の行は `SOURCE_OVER` で描かれる（`plan_mix.rs` の `NestWord::of`）ので、届く範囲に数えると書く（設計の表は「部品を描かない」としている）。
- **対応する要件**: 8.3・1.9・8.4
- **設計の該当箇所**: 「いつ分けるか」の `covered` の段落・Components の BoxReach・「前後の決め方」の描画メソッドの表・「設計ディスカッションへ渡すこと」の 2

### 🔴 指摘 3: 重ねた絵のテスト（Testing Strategy の 3 段目）を書く口が、設計に無い

- **懸念**: `tests/box_order_test.rs` は「層ごとの計画を画面の外の描き手で描いた絵」と「箱の文字の面の読み戻し」を重ねる。層の計画を描ける口は `OffscreenRenderer::render_plan` だけで、`pub(crate)` である（`offscreen.rs:66`）。公開の `render` は面の番号から計画を作るので、層の計画を渡せない。`EmoPresenter::read_back` は 1 本の計画の絵を返す。文字の面を読めるのは `areka-emo-text` より上のクレートのテストだけなので、このテストは `areka-emo-present` の中には置けない。一方で設計の Out of Boundary は `offscreen.rs` と `presenter/snapshot.rs` に触らないと約束している。
- **影響**: 要件 1.2・3.5・4.1 を確かめるテストはこの 1 本だけで、要件 4.2・4.4 の画素の確かめもこのテストが持つ（`plan_layers_tests.rs` は項の並びだけを見る）。口が決まっていないと、テストのタスクが実装の途中で止まるか、Out of Boundary の約束を破る形で `render_plan` を公開することになる。要件 10.3・10.4 は必達である。
- **提案**: 次のどちらかを `design.md` に書く。⑴ BoxLayerApi に「使っている層ごとの絵を、原寸で奥から順に返す」公開の読み口を 1 つ足し（中で `render_plan` を呼ぶ。`offscreen.rs` と `snapshot.rs` は変えない）、File Structure Plan と Service Interface に載せる。⑵ テストを 2 つに分ける。層の絵どうしの重ね（要件 4.4 と、手前の絵が不透明・半透明・透明の点）は `areka-emo-present` の中で確かめ、箱の面が層のあいだにあることは `areka-emo-text` で窓の子の並びと文字の面の読み戻しで確かめる。
- **対応する要件**: 10.3・10.4・1.2・3.5・4.1・4.2・4.4
- **設計の該当箇所**: Testing Strategy の「重なった後の画素について」の 3 と Integration Tests の `tests/box_order_test.rs` の 2 行・Boundary Commitments の Out of Boundary

### 小さな気付き（判定は変わらない。`design.md` の直しで済む）

1. **`base_origin` を写す条件**。PlanLayers の Implementation Notes は「根の段で `NestWord::Base` の面へ入るとき」と書く。根の段で `NestWord::Base` で入る積み荷には、`elementN,base,サーフェス番号` の行もある（`plan_static.rs` が行の語から `NestWord::of` を作る）。字のとおりに作ると、箱より大きい番号で `base` で置いた子のサーフェスが「替わった絵」として箱の奥に回る。条件を「`replace_root` が置き換えた 1 つ（置いた側の出どころが animation）」と書き、`plan_layers_tests.rs` にこの行の例を足す。
2. **`BoxStack` が 2 つの状態を同じ型で持つ**。`BoxLayout::stack` は `covered` が偽のままの表を返し、`EmoWorld::box_stack` は埋めた表を返す。前者を `layer_bounds` に渡すと、何も知らせずに「分けない」になる。`covered` を別の表へ出すか、束縛の前と後で型を分ける。
3. **`pos_of` が `None` を返す「この面に無い animation」**。計画では、定義に無い番号の animation は前面の塊に積まれる（`push_bind_layer` の `anim.is_some_and(...)` が偽）。「`None` は奥」と食い違うので、前面の塊の中の `None` の項は直前の項と同じ層に入れる、と 1 行書く。
4. **要件 5.3 のカーソルの形**。設計は「強調・カーソルの形・通知は、どれも `read_point` の `hit` から決まる」と書くが、カーソルの形は `cursor_answer.rs` が `resolve_hit_owned` で絵の当たり判定から決めていて、箱を見ない。結果は要件 5.1・5.2 と合う（手前の絵が当たれば絵の形、箱が受ける位置は今のまま）が、記述を直し、Testing Strategy にカーソルの形の 1 本を足す。
5. **フレームの時刻の受け渡し**。`run_text_scale_phase(wiring, world)` は時刻を受け取らない（`run_text_phase` は `frame_now_override` を受け取る）。引数を足すなら呼び出しは約 20 か所（うちテストが 19 か所）変わる。時刻が無い世界での `text_boxes` の扱いも書く。
6. **入力の呼び出しの形**。`box_under_point` の呼び出しは `read_point` と `wheel_box` の 2 か所で、どちらも `World` と表示層を受け取っていない。引数を足す所を Modified Files に書く。
7. **表示中の計画がメモに無いとき**。`set_text_boxes` は「計画はメモから引くだけ」だが、表示中の項がメモから消えている状態がある（`read_back` の `EntryEvicted`）。そのときは層を変えずに `Err` を返す、などの扱いを書く。
8. **1,000 行の上限**。テストを足す先に上限に近いファイルがある（`boxes_tests.rs` 845・`presenter/snapshot_tests.rs` 834・`actor_box_sync_tests.rs` 799・`shell_box_handler_tests.rs` 794）。新しいテストは兄弟の新しいファイルに置くと File Structure Plan に書く。`design.md` も 968 行なので、ディスカッションで足す分は `research.md` へ寄せる（`research.md` 11.5 の方針のとおり）。
9. **wintf の走査が読む分類**。分類は部品の有無（`VisualGraphics`・`WorldVisual`・`OwnSurface` ほか）で決まり、その一部は wintf の係（`sync_surface_owner_parts`）が入れ外しする。係を回さないテストでは、製品と違う分類になりうる。`draw_order_tests.rs` は分類を引数で渡す形（`wuc_children_order` と同じ）にし、areka の入力のテスト（M5）は係を 1 回まわした世界で確かめる、と書く。

## 設計の良い点

1. **計画を 1 本のまま保ち、画面へ写す段だけを分けている**。箱の位置を計画の印の項にせず、今ある出どころの表から求めるので、`PlanItem` を読む所（`draw_nodes.rs`・`gpu_atlas.rs`・`look_apply.rs`・`plan_cap.rs`）と、絵の読み出し（`dump_surface`・`--offline-dump`）に手が入らない。要件 9 は「変えない」で満たせ、合成のメモの鍵も変わらない。
2. **前後の判断を純粋な関数に集め、読み違いを「分けない」に倒す網を持つ**。並び順・同じ番号・奥を書き換える部品・`base` の 4 つを `front_from` の 1 つの値にまとめ、Windows に依らないテストで固定できる。`split_plan` は手前の層へ移す項が `SOURCE_OVER` だけであることを確かめ、違えば 1 枚で描くので、定義の読み違いが絵どうしの画素の違いとして表に出ない。Windows でしか測れない点（M1〜M5）を、仮の答えと「外れたら直す所」つきで最初のタスクに置いている点も、文書だけのウェーブの進め方に合っている。

## 最終判定

**GO（条件つき）**

- **理由**: 既存の層の境と依存の向きに沿っていて、要件ディスカッションの決めと食い違う所は指摘 1 の 1 か所だけである。今のコードについての記述はソースと合い、63 件の要件に受け持ちの部品とテストがある。指摘 3 件は設計の骨組みを変えずに、決めと書き足しで直せる。
- **タスク分解の前に行うこと**:
  1. 設計ディスカッションで指摘 1 を開発者が決める（要件 8.1 に但し書きを足すか、分けたままにするか）。設計が渡す 9 件のうち 1・2・3 と一緒に扱う。
  2. 指摘 2（届く範囲を不透明な画素の矩形で測る）と指摘 3（重ねた絵のテストの口）を `design.md` に書き足す。
  3. 小さな気付き 1〜9 を `design.md` に直す。1（`base_origin` の条件）は、直さないと描画の誤りになる。
- **実装の最初のタスク**: 設計のとおり、層を 2 枚に固定で分ける試しで M1〜M3 を測る。M1 が外れたら、残りのタスクへ進む前に設計を見直す。指摘 1 で ⑴ を選んだ場合は、M1 の測りに「文字が現れるコマと消えるコマ」を入れる。
- **次の手順**: 上の 1〜3 の後に `/kiro-spec-tasks balloon-element-order`。

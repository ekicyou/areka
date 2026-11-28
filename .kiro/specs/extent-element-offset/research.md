# ギャップ分析: extent-element-offset

- 実施: 2026-11-28（`/kiro-validate-gap`・main `b05e652f` の上の worktree `claude/kiro-start-extent-element-offset-ccb081`）
- 入力: `requirements.md`（案 A を仮に取った下書き）・`brief.md`・`spec.json`・コード（steering の product / tech / structure はこの分析では読み直していない）
- 方針: 情報と選択肢を出す。案 A／案 B の裁定は要件の討議で開発者が行う。

## 1. 分析の要約

- **食い違いは 1 行に閉じている**: 面ごとの外形 `compute_extent_limited`（`crates/areka-emo-compose/src/plan_extent.rs` 166〜168 行目）は、画像の element定義と動く絵の子の寄与を `Outline::merge(&mut max, Some((w, h)), 0, 0)` で数え、element定義の X,Y を渡していない。同じ関数の子のサーフェスの枝（142〜150 行目）と pattern定義の枝（206〜211 行目）、シェル全体の外形 `plan_bounds.rs` 126・146 行目、命令の側 `plan.rs` の `push_static_element_ops`（267〜271 行目）は、どれも `element.transform.offset()` を足している。案 A の直しは、その 1 行に `ex, ey` を渡すこと（入れ子の累積は `outline_walk::walk` が既に持つ）で、子のサーフェスの中の画像と動く絵の子にも同時に効く。
- **外形を使う側は受け取るだけ**: `DrawPlan.extent` を読むのは表示（`areka-emo-present/src/presenter/show.rs` 217 行目・`offscreen.rs` 67 行目）、配置の採寸（`areka-placement/src/measure.rs` 460 行目）、オフラインの書き出し（`crates/areka/src/offline_dump/render.rs` が `OffscreenRenderer` 経由）。どれも外形を自分で計算し直さないので、要件 4 の「窓の側は変えない」は構造上そのまま成り立つ。
- **検体で窓の大きさが変わる面は 0（静的な見積もり）**: `vendors/sample_ghost/` の 7 本のゴーストのシェル（10 個の `surfaces.txt`）を読み、X,Y が 0 でない画像の element定義 34 行（えみり 33・クローディア 1）を調べた。どれも同じブレスの原点に置いた土台の絵の内に収まり、emo2 には X,Y が 0 でない画像の element定義が 1 行も無い。期待値が動く既存のテストは、見つけた範囲では `plan_extent_film_tests.rs` の 1 本だけ（今の誤った値を固定している）。
- **案 B は記録の置き場が論点**: 切った記録を「合成のたびに繰り返さない」形にするには、束縛のときの外形の表を作る走査で 1 度だけ出す道か、合成器の作業場（`PlanScratch`・`plan.rs`）に控えを持つ道のどちらかになる。後者は `plan.rs` に触れる。
- **調べ直しが要るもの**: ukadoc の MCP が応答せず（3 回）、ukadoc の原文の逐語の引用を取れていない。brief の「着せ替えの最初の pattern を、外形は番号の最小・命令は番号 0 で取る」という食い違いは、今のコードには見つからなかった（4.6 節）。

## 2. 今のコードの調べ

### 2.1 外形の算出（`plan_extent.rs`・237 行）

| 枝 | 行 | X,Y の扱い | 備考 |
|---|---|---|---|
| element定義の子（`ElementKind::Surface`） | 142〜150 | `element.transform.offset()` を `Step::Enter` に渡す（足す） | `quiet: true` |
| 画像の element定義・動く絵の子（`ElementKind::Film`） | 156〜168 | **足さない**（`merge(.., 0, 0)`） | 原寸は `atlas.entry(id).original`／`FilmSheet::original`。`placement: None`（全透明）の絵も数える。未束縛（原寸が分からない）は数えない |
| bind・`always` の pattern定義 | 176〜212 | `pattern.x, pattern.y` を足す | 純 `bind`・`always` は全部の pattern、`bind+random` は番号の最も小さい 1 つ |
| 根の後始末 | 217〜224 | 右下を `max(0)` で切り、`u32` へ飽和で写す | 原点 (0,0) 固定 |

- 走査は `outline_walk::walk`（177 行）を `plan_bounds.rs` と共有する。段の答えは「その面の原点からの相対の右下」で、段が終わると親の原点へずらして重ねる（`Outline::merge`）。案 A は、画像の寄与を段の中で `(ex, ey)` ずらすだけで、累積・循環・予算・覚え（`ExtentMemo`）の仕組みに手を入れない。
- 右下 `(i64, i64)` は負にもなれる（例: X=-50・幅 30 の絵だけの面なら右端 -20）。根で `max(0)` に切るので、案 A では「原点より左上へ出た分を含めない」（要件 2.5）がこの既存の後始末だけで成り立つ。

### 2.2 命令の側（`plan.rs`・882 行）

- `push_static_element_ops`（261〜341 行）は段の位置＋ element定義の X,Y に置く（画像・動く絵の子・子のサーフェスの 3 つとも）。描く命令の位置は今のままで正しい（brief・要件の範囲外どおり）。
- `BlitOp.transform` と `NormalizedElement.transform` は `Transform`（`normalized.rs`・2x2 の線形部＋平行移動）。今は `Transform::translate` しか作らず、`is_translation()` は常に真。外形と命令の両方が `offset()` だけを読む。

### 2.3 シェル全体の外形（`plan_bounds.rs`）

- 画像の element定義を `[0, 0, w, h]` を `(ex, ey)` ずらして数え（146 行目）、さらに面ごとの外形の右下も重ねる（65〜67 行目）。案 A の後も「面ごとの外形 ⊆ シェルの外形の右下」は保たれる（シェルの外形は既に X,Y を数えているため）。要件の範囲外どおり、ここは変わらない。

### 2.4 外形を受け取る側

| 受け手 | 場所 | 読み方 | 案 A の影響 |
|---|---|---|---|
| 表示の窓の大きさ | `areka-emo-present/src/presenter/show.rs` 217〜219 | `plan.extent` × k（`scaled_extent`） | 外形が広がった面だけ窓が広がる |
| 描画面の大きさ（D2D の描き先） | `areka-emo-present/src/offscreen.rs` 67〜72 | `plan.extent` で `place(0,0,w,h)`・`render_tree_offscreen` | 外形の外は描き先の大きさで切られる（今の症状の出どころ） |
| 配置の採寸 | `areka-placement/src/measure.rs` 460 | `plan.extent` | 広がった面だけ採寸が広がる |
| オフラインの書き出し | `crates/areka/src/offline_dump/render.rs` 65〜114 | `OffscreenRenderer::render` の絵をシェルの外形の下地へ写す | 下地（シェルの外形）は変わらない。面の絵の中身だけが増える |
| 入れ子の `asis` の黒の範囲 | `plan_mix.rs`・`doc/COMPAT_ARCHITECTURE.md` §8 の「入れ子の `asis` の黒」の行（仮定 E: 黒にする範囲は `plan_extent` の答え） | 子の外形 | 子の中にはみ出す画像があると、黒の矩形も広がる |
| マウスの当たり（窓の α） | `areka-emo-present/src/presenter/hit.rs`（窓 client の入れ物の α を読む） | 描かれた画素 | 当たり判定の領域（collision定義）は変わらない。ただし、新しく描かれた画素はマウスに当たる（透過しない）ようになる |

### 2.5 いまの症状がリポジトリの中に既にある例

- `crates/areka/tests/offline_dump_exe_test/dump_success_test.rs` の検体: 面 1 は `element0,overlay,base.png,0,0`（16×8）と `element1,overlay,red.png,16,0`。面 1 の外形は今は 16×8 で、赤は描き先の外に置かれて全部切られている。シェルの外形（下地）は 24×8 なので、書き出した PNG は 24×8 で右の 8 列が空になる。テストは PNG の大きさ（24×8）だけを見ているので、今も緑。案 A の後は赤が出る（期待値の大きさは同じ）。
- `crates/areka-emo-present/src/screen_offscreen_gpu_tests.rs` の `build_assets`（40〜43・89 行目）: 面 `SEAM_ID` の 2 枚目の絵 `r.png` を X=7 に置くため、外形の穴を避けて全透明の原寸の絵 `c.png`（16×12）を最初に敷いている。案 A の後は外形が `max(7, 7+9)=16`×12 で同じになり、敷き物を外せる（要件 6.6）。
- `plan_extent_film_tests.rs` の `film_element_extent_equals_same_sized_still`（55〜67 行目）: 土台 10×10 に、30×20 の動く絵（と同じ寸法の静止画）を (5,7) に置き、外形を **30×20** と固定している。案 A では 35×27 になる。「動く絵と静止画で同じ外形」という本来の主張は保てるが、期待値は書き換えになる（要件 5.3 の記録の対象）。

### 2.6 既存のテストのうち期待値が動きうるもの（grep で探した範囲）

| ファイル | X,Y が 0 でない画像の element | 外形の期待値 | 案 A で動くか |
|---|---|---|---|
| `plan_extent_tests.rs`（450） | なし（全部 0,0） | 固定あり | 動かない |
| `plan_nesting_extent_tests.rs`（146）＋ `tests/fixtures/surface-nesting/surfaces.txt` | 画像は全部 0,0（X,Y は子のサーフェスの element定義だけ） | 固定あり | 動かない |
| `plan_extent_film_tests.rs`（144） | `film.apng`／`still.png` を (5,7) | 30×20 | **動く（35×27）** |
| `golden_tests_frame_extent_tests.rs`（221） | emo2 の実データ（画像の X,Y は全部 0） | 不等式（コマ ⊆ ベースの外形） | 動かない（外形が広がっても不等式は崩れない） |
| `areka-emo-present/src/shell_target_emo2_tests.rs` | emo2 | `(434, 687)`・`(336, 400)` | 動かない（見積もり） |
| `areka-placement/src/measure_*_tests.rs` | emo2 と手書きの寸法 | 固定あり | 動かない（見積もり） |
| `areka-emo-present/src/offscreen_tests.rs` | `b.png` 9×7 を (5,3)、土台 16×12 | 画素の比較 | 動かない（14×10 ⊆ 16×12） |
| `areka-emo-present/src/shell_target_element_base_tests.rs` | `face.png` 4×4 を (3,5)、土台 10×14 など | `BODY` | 動かない（収まる）。(2,2) の組は 2 つの文面の比べ合いなので両方が同じに動く |
| `tests/fixtures/animated-playback/shell/surfaces.txt` | `rgb.apng` 8×8 を (8,0)・(4,4)、`alpha.webp` 8×8 を (0,8)、土台 16×16 | 経由するテストあり | 動かない（全部 16×16 の内） |
| `areka-emo-text/tests/fixtures/shell-balloon/surfaces.txt` | X,Y が 0 でないのは `balloon` の箱だけ | — | 動かない（箱は画像に束縛されないので外形に数えない） |
| `crates/areka/src/offline_dump/*`・`tests/offline_dump_exe_test/*` | `base.png` を (20000,0)、`corner.png` を (-2,-2)、`red.png` を (16,0)、`nofile.png` を (8,0) | 下地の大きさ・画素 | 大きさは動かない（下地はシェルの外形）。(20000,0) の面は案 A で面の外形も上限を越えるが、書き出しは合成の前に下地の上限越えで全部の面を失敗にしている（`offline_dump/mod.rs` 234 行目）ので、記録と終了コードは同じ。`render_tests.rs` は画面の合成と同じ道で作った期待の絵と比べるので、一緒に動く |

- 注意: 上の表は grep（`elem(..)` のヘルパの引数と、文面に書いた `element*,overlay,*.png,X,Y`）で拾った範囲。合成した絵の大きさを間接に見るテストを漏らしている可能性はある。実装の段で全体テストを 1 回回して確かめる。

## 3. 検体での見積もり（要件 5 の材料）

**やり方（見積もり・実測ではない）**: `vendors/sample_ghost/*.nar` を python の `zipfile` で読み（展開はしない）、`shell/*/surfaces*.txt` の `element*` の行と、PNG の IHDR の寸法を読んだ。ブレスごとに「段の原点＋原寸」の最大（今の規則）と「X,Y＋原寸」の最大（案 A）を比べた。pattern定義の寄与と `surface.append*` の合わせ方は数えていない。ただし pattern の寄与は今の外形と案 A の両方に同じだけ足され、ブレスを合わせると今の外形は広がるだけなので、「ブレスごとの比べで変わらない」なら面としても変わらない。

| 検体 | シェル | element の行 | X,Y が 0 でない画像の element | 外形が変わる面 |
|---|---|---|---|---|
| `emo2.nar` | master | 62 | 0 | 0 |
| `emily4.nar`（えみり） | master | 67 | 33（例: 面 3 の `element0003.png` 84×63 を (85,80)） | 0（どれも同じブレスの `surface0000.png` などの土台の内） |
| `claudia.nar` | master | 19 | 1（面 11 の `anthony_eyes11.png` 71×42 を (130,270)） | 0 |
| `konnoyayame.nar` | master | 0 | 0 | 0 |
| `R_POST_and_KOMAINU.nar` | master | 0 | 0 | 0 |
| `dot_sakura.nar` | master・sakura100・sakura50 | 0 | 0 | 0 |
| バルーンの書庫 4 本 | — | （シェルが無い） | — | 対象外 |

- 負の X,Y の画像の element定義は、どの検体にも無かった（負の側で窓が縮む面も 0）。
- 測っていないもの: URL の行の検体 `pasta-in-windows`（取り寄せの段が要る）。areka の実機で窓の大きさを測ったわけではない。要件 5.1 の「記録」は、実装の段で本物の束縛の道（`build_extents`）を全部の検体に回して取り直すのが確か（今のテストの道具 `sample-ghost-kit` で検体を引ける）。

## 4. 要件ごとの対応と穴

| 要件 | 今ある資産 | 穴の種類 | 内容 |
|---|---|---|---|
| 1.1・1.3 外形の規則を §8 に書く | §8 の沈黙ルール対応表（`doc/COMPAT_ARCHITECTURE.md` 124 行〜） | Missing | 面ごとの外形の行が無い。546 行目（`always` の外形）は古い名前 `flatten_extent` を使っている |
| 1.2 ukadoc の読み | brief の「議題の材料」（要約） | **Unknown（Research Needed）** | ukadoc の MCP が応答せず逐語の引用を取れていない。旧 URL `https://ssp.shillest.net/ukadoc/manual/descript_shell_surfaces.html` は `https://ukatech.shillest.net/ukadoc-spec/descript/shell-surfaces/` へ 301 で移り、移った先は 404 だった |
| 1.4 上流の要件の上書きの記録 | `areka-P0-emo-compose` 要件 6.5（110 行目「全定義層…の『配置オフセット＋原寸』の和集合…element0 が原点に原寸で置かれる通常形では base surface 原寸と一致」）・`areka-P0-surface-element-nesting` 要件 7.1（163 行目） | Constraint | 案 A は 6.5 の字面に合わせることになり、上書きにはならない。7.1 は「はみ出す画像を持つ入れ子の無いシェル」について外形が変わるので、上書きになる。案 B は 6.5 の「配置オフセット」を「段の原点」と読み替える形になり、6.5 の読みを書き残す必要がある |
| 2.1〜2.3 X,Y を数える（案 A） | `plan_extent.rs` 168 行目・`outline_walk` の累積 | Missing（1 行） | 画像と動く絵の子は同じ 1 行なので、2.1・2.3 は同時に満たせる。2.2（入れ子）は累積が既にあるので同じ 1 行で満たせる |
| 2.4 命令の右下 ⊆ 外形 | `plan_test_support.rs` に命令の (element, transform) を取る手立て（396〜424 行目） | Missing（テスト） | 命令の置く矩形（`offset`＋`atlas.entry(id).original`）と外形を突き合わせるテストが無い。`plan_test_support.rs` には触らない約束（C29）なので、新しいテストのファイルの中で組む |
| 2.5 負の X,Y | 根の `max(0)` | Constraint | 案 A では、負の X,Y の絵だけの面は外形が**縮む**（例: (-10,-10) の 30×30 だけなら 30×30 → 20×20）。全部が原点の左上に出る面は 0×0 になり `EmptyComposition`（`error!`＋`Err`）になる。今は外形 30×30 のまま、絵の右下 20×20 だけが見える。下の議題 4 |
| 2.6 全透明 | 168 行目の上で `placement` を見ずに `original` を数えている | なし | 今のまま |
| 2.7 原寸が分からない | `binding` が `None` なら `continue` | なし | 今のまま |
| 2.8 bind の組に依らない | 外形は束縛のときの表（`build_extents`） | なし | 今のまま |
| 2.9 子と pattern の数え方 | 143・206 行目 | なし | 触らない |
| 要件 2 の差し替え（案 B） | 合成の失敗の控え `PlanScratch.failed_reported`（`plan.rs` 121 行目）の型 | Missing | 「切った」の判定と記録が無い。4.2 節 |
| 3.1・3.2 上限 | `MAX_EXTENT`・`MAX_AREA`（`plan_extent.rs` 17・21 行目）・`build_plan` の `ExtentTooLarge` | なし | 外形が大きくなっても同じ分類に落ちる |
| 4.1〜4.3 窓の側 | 2.4 節の受け手 | Constraint | 受け手は変えなくてよい。4.3 の「当たり判定の領域」は collision定義のことなら変わらない。ただし新しく描かれた画素はマウスに当たる |
| 4.4 はみ出しの無い面は同じ | 1 行の直しの性質 | なし | X,Y＋原寸が段の原点＋原寸の最大を越えない面では、`max` の答えが変わらない |
| 5.1〜5.4 検体と期待値の記録 | 3 節の見積もり・2.6 節の表 | Missing（記録の置き場） | 検体の記録をどこに置くか（`research.md` の追記か、spec の `verification/` か）が決まっていない |
| 6.1〜6.5 決定論テスト | 兄弟のテストのファイル 3 本（`#[path]` で `plan_extent.rs` の子） | Missing | X,Y が 0 でない画像・入れ子の中の画像・動く絵の子・負の X,Y・全透明の組を固定するテストが無い（今の外形のテストは画像の X,Y が全部 0） |
| 6.6 敷き物を外す | `screen_offscreen_gpu_tests.rs` 41〜43・74・89 行目 | Missing | `c.png` の行と説明の文を外す。実 GPU のテスト（WARP にしない） |

### 4.5 ukadoc の読み（調べ直しが要る）

- **2026-11-28 に ukadoc の MCP で引き直した（議題は変わらない）**: element定義・ベースサーフェス・`base`・シェルの作成の element合成編のどれにも、合成した絵の大きさ（外形）を定める文は無い。
  - element定義（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#element-star>）: 「複数の画像を合成し、その合成結果をベースサーフェスとして一枚の画像のように扱う仕組み。」「element定義されたサーフェスをアニメーションパーツとして用いた場合も、一枚の画像のように振る舞う(SSP 2.3.53～。それ以前は未定義)。」
  - ベースサーフェス（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#caption_basesurface>）: 「element1以降の定義がある場合は、それらの上に積み重なる形で順次合成され、最終的な合成結果がベースサーフェスとして扱われる。」
  - `base`（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#base>）: 「ベースサーフェスを新規レイヤで完全に置き換える。」「着せ替えおよびelementでは、baseメソッドは最初（element0、pattern0）にしか用いることができない。」＝置き換えの決まりで、大きさを element0 で切る文ではない。
  - シェルの作成・element合成編（<https://ukatech.shillest.net/ukadoc-spec/dev_shell.html>）: 「最後の二つの数字は合成位置の指定です（x座標,y座標）。」「ベース画像に対してどれだけずらして合成するかを指定します。」
  - 同じ element定義の項に `--scaling`（SSP 2.8.73～）と `--clipping`（SSP 2.8.15～）があり、置く範囲は平行移動だけではない。外形の規則を「描く命令が置く範囲」で書く要件 1.3 の形と合う。
  - 大きさの決まりは ukadoc で読めないので、下の SSP の見え方の証拠で決める。

- **SSP の見え方の証拠（要件の討議の前に確かめた）**: リポジトリの外の開発ゴースト「窓際のぱすたさん」（`ghost_dev` の `6c8ead9`・2026-10-19）の `surfaces.txt` に、作者が SSP の実機で見た結果として「透明な null.png（320×420）を右下に置いて同じ大きさにする（無いと 516×656 になり、窓とずれた）」と書いている。その版の surface1000 は element0 が `canvas.png`（516×656）を (0,0)、element1 が影 `part_pasta_shadow.png`（516×656）を (38,28) に置き、X,Y を足すと 554×684 になる。surface1001 は null.png を (234,264) に置いて 554×684 に揃えている。null.png が無ければ 516×656 で「窓とずれた」＝SSP は surface1000 を 554×684（element定義の X,Y を足した和集合）で出していた。今の版は `canvas.png` を 554×684 に広げたので、今のファイルでははみ出しが無い（2026-11-28 に SSP の `dump_surface` で surface1000 が 554×684 と確かめた）。SSP の版は控えていない。負の X,Y と、アニメーションのコマが SSP の窓を広げるかは測っていない。

- ukadoc の MCP（`search_docs`）は 3 回とも「サーバーが応答しない」で、原文を取れなかった。brief の 2026-11-28 の再測定に書かれた要約（「element定義の項は外形（窓の大きさ）を定めていない」「element0 があると surface*.png の内容は捨てられ element0 で置き換わる」「合成結果を一枚の画像として扱う」「`base` は『ベースサーフェスを新規レイヤで完全に置き換える』」）は、本書では逐語で確かめていない。
- 既に §8 に逐語の引用のある近くの行: 「この描画メソッドが指定されたpattern定義では、XY座標は無視される」（`#base`・§8 390 行目）、「element合成の結果が一枚の画像」（`#asis`・§8 392 行目）。
- 設計の段（または要件の討議の前）で ukadoc の MCP を引き直し、element定義の節・`base` の節・`asis` の節の文を URL つきで逐語で控える。ukadoc に外形の定めが無いと確かめられたら、要件 1.2 の後半（「SSP で測った見え方を、測った版とともに書く」）に当たる。SSP の見え方（はみ出す element定義の絵が SSP の窓で切られるか）を MCP（`mcp__ssp__dump_surface` など）で測るかは、開発者の判断（測るたびに許可を取る決まり）。

### 4.6 着せ替えの最初の pattern の食い違い（brief の見つけた穴）

- 今のコード（main `b05e652f`）を grep した範囲では、合成の側（`crates/areka-emo-compose/src` のテストでないファイル）に「番号が 0 の pattern を取る」所は無かった（`index == 0` に当たる行が無い）。
  - 外形: `bind+random` だけ番号の最も小さい 1 つ（`plan_extent.rs` 192 行目）。純 `bind`・`always` は全部。
  - 命令: 純 `bind` は読み込みのときに作った手順（`bind_steps.rs` 59〜60 行目・番号の昇順の全部）。`bind+random` はコマがあるときだけそのコマ、無ければ描かない（`plan.rs` 669〜679 行目）。
  - 見える部品（`NestTable` の `bind_targets`）: `bind_steps` の手順から作る（`nesting.rs` 166 行目）。
  - pattern定義の `base` の置き換え: 着せ替えの最初の pattern を番号の最小で取る（`fold.rs` 516〜518 行目）。
- つまり brief（2026-10-05 の `animated-image-playback` からの申し送り）が書いた「命令と見える部品は番号 0」は、その後の spec（着せ替えの手順 `bind_steps`）で形が変わったとみられる。今残る違いは「`bind+random` の番号の最小でないコマは外形に数えない（今のコマが命令で描かれても外形は広がらない）」で、これは `random` ほかの再生のコマを外形に数えない今の決めと同じ形。
- 調べ直し: 要件の Boundary Context の「着せ替えの最初の pattern の取り方の食い違い（外形は番号が最小、命令は番号が 0）」と OPEN QUESTION 3 は、事実の前提が今のコードと合っていない可能性が高い。

## 5. やり方の選択肢

### 案 A: 画像の element定義の X,Y を外形に足す（今ある部品を延ばす）

- 触るもの:
  - `crates/areka-emo-compose/src/plan_extent.rs`: 168 行目を `Outline::merge(&mut max, Some((w, h)), ex, ey)` に（`let (ex, ey) = element.transform.offset();` を枝の前へ出す）。説明の文（26〜30・110〜117・152〜167 行目）を直す。
  - 新しいテストのファイル（例: `plan_extent_offset_tests.rs`・`#[path]` で `plan_extent.rs` の子）: X,Y が 0 でない画像・入れ子の中の画像・動く絵の子・負の X,Y・全透明・「命令の右下 ⊆ 外形」。
  - `plan_extent_film_tests.rs` の `film_element_extent_equals_same_sized_still` の期待値（30×20 → 35×27）とその記録。
  - `crates/areka-emo-present/src/screen_offscreen_gpu_tests.rs` の敷き物を外す。
  - `doc/COMPAT_ARCHITECTURE.md` §8 に本 spec の行を 1 行足す。上流の完了 spec（`areka-P0-surface-element-nesting` の要件 7.1）の上書きの記録。
- `plan.rs` には触らない見込み（`Extent` の説明は既に「配置オフセット＋原寸」と書いてある）。
- 良い点: 命令と外形が同じ式（段の位置＋ element定義の X,Y）になる。上流の要件 6.5 の字面と design の「全命令の (offset+original) の和集合」に合う。シェルの外形 `plan_bounds.rs` と同じ数え方になる。直しが最小で、下流の `animated-image-import`・`element-clipping-option` が同じ規則の上に乗れる。
- 気になる点: はみ出す画像を持つシェルでは窓が広がる（検体では 0 面）。負の X,Y だけの面で窓が縮む・`EmptyComposition` になる形が生まれる（検体では 0 面）。新しく描かれた画素はマウスに当たる。入れ子の `asis` の黒が広がりうる。
- 行列の変換が後で入るとき: 今は `offset()` だけを読むので、外形・シェルの外形・当たりの取り込み（`hit_import.rs` 197 行目）が同じ所でまとめて変換の外接矩形へ移ることになる。規則の文を「描く命令が絵を置く範囲を外形が数える」で書いておけば（要件 1.3）、そのときコードの式だけが変わる。

### 案 B: 段の原点で切る規則を明文化し、切ったら記録する

- 触るもの: 記録の判定（ある画像の element定義の「段の位置＋ X,Y＋原寸」が外形の右下を越えるか）と、その記録の控え。
  - B-1（束縛のときに 1 度）: `build_extents` の走査の中で、根の面ごとに「X,Y を足した右下」と「足さない右下」を並べて求め、違えば 1 行出す。束縛は 1 度なので「合成のたびに繰り返さない」が自然に成り立ち、`plan.rs` に触らない。ただし、どの element定義かを言うには、段ごとに越えた element を控える仕組みを `Outline` の答えの型に足すことになる。
  - B-2（合成のときに 1 度）: `build_plan` で命令の矩形と外形を比べ、`PlanScratch` の控え（`failed_reported` と同じ形）で面×element に 1 度だけ出す。`plan.rs` に触れる（brief の「`plan.rs` は触らない見込み」から外れる）。
  - 記録のテストは外形の兄弟の新しいテストのファイルに置き、`log_firing_tests.rs`・`plan_test_support.rs` に触らない（C29 の約束）。
- 良い点: 窓の大きさが変わらない（要件 2 の差し替えの 3 番目）。brief が挙げた ukadoc の `base` の読み（土台の大きさが外形）とは整合しうる。
- 気になる点: element定義の X,Y で土台の外に置いた絵（作者が描くと決めた絵）が出ないことを規則にする。シェルの外形（`plan_bounds.rs`）は X,Y を数え続けるので、配置が使うシェルの外形と面ごとの外形が違う規則のまま残る。子のサーフェスの element定義と pattern定義の X,Y は外形を広げるのに、画像の element定義の X,Y だけ広げないという非対称が規則として残る（「ベースで切る」なら子と pattern も切るのが筋だが、それは今の外形を縮める変更になる）。
- 行列の変換が後で入るとき: 「切る範囲」も「越えたかの判定」も変換の外接矩形で書き直すことになる。

### 案 C: 案 A ＋ 原点より左上で切った分の記録（組み合わせ）

- 案 A に加え、負の X,Y で原点より左上へ出て切られる絵（要件 2.5 で今までどおり含めない部分）を、束縛のときに 1 度だけ `debug!`（または `warn!`）で記録する。brief の Problem の「切られたことに気付けない」は負の側にも残るので、それを閉じる。
- 触るもの: 案 A に加え、`plan_extent.rs` の根の後始末（217〜224 行目）の近くで、左上の最小を控える（今の答えの型は右下だけを持つので、`Outline` の答えに左上を足すか、`plan_bounds.rs` の `[i64; 4]` と同じ形にそろえる）。記録の場所は B-1 と同じ考え方。
- 良い点: 右下は描く、左上は切って記録する、で「黙って切る」が無くなる。
- 気になる点: 答えの型を広げる分、案 A より大きい。負の X,Y の検体が 0 なので、実害の確かめは作り物の入力だけになる。

## 6. 規模とリスク

- 規模: **S（1〜3 日）**。案 A の本体は 1 行で、残りはテスト（新しいファイル 1 本・期待値の書き換え 1 本・敷き物の除去 1 本）と文書（§8 の 1 行・上流への注記）と検体の記録。案 B・C は記録の仕組みの分だけ増えるが S の内。brief の見立て（3〜6 タスク）と合う。
- リスク: **低**。直しは既存の走査の型に沿い、受け手は外形を受け取るだけ。検体の見積もりでは窓の大きさが変わる面は 0。残るのは、grep で拾えなかった間接のテストの期待値（全体テストで確かめる）と、ukadoc の読みがまだ逐語で確かめられていないこと。

## 7. 設計の段への申し送り

### 7.1 要件の討議で決めること（議題の材料）

> **2026-11-28 の裁定（推奨どおり一括で承認）**: ⑴ 案 A を取る（案 B・案 C は取らない）。⑵ 負の X,Y は原点 (0,0) を保ち、外形が縮むのを許す。すべてが左上へ出て空になる面は今の空の合成の扱い（記録を出して失敗）。左上で切ることは §8 に規則として書き、記録は足さない。⑶ `always`・純 `bind` 以外のアニメーションのコマは今までどおり外形に数えず、§8 に規則として書く。下の項は裁定の前の材料として残す。

1. **案 A／案 B（／案 C）のどれを取るか**（OPEN QUESTION 1）。材料: 命令・シェルの外形・子と pattern の X,Y がどれも足しており、画像の element定義だけが足していない非対称（2.1・2.3 節）。上流の要件 6.5 の字面は案 A と合う。検体で窓が変わる面は 0（見積もり）。
2. **負の X,Y の扱いを案 A のままにするか**: 案 A では、負の X,Y の絵だけで建つ面の外形が縮み、全部が原点の左上に出る面は `EmptyComposition` で合成に失敗する（今は外形が原寸のままで、描く画素の無い窓が出る）。要件 2.5 の「今までどおり外形に含めない」を「縮むのを許す」と書き足すか、「原寸より小さくしない」を足すか。
3. **原点より左上で切る分の記録（案 C）を足すか**: brief の Problem「記録は何も出ない」は負の側には残る。
4. **要件 4.3 の「当たり判定の領域」の読み**: collision定義（作者の名前つきの領域）は変わらないが、外形が広がった面では新しく描かれた画素がマウスに当たる（窓の α の当たり）。これを「変わってよい」と書くか。
5. **入れ子の `asis` の黒の範囲**（§8 の仮定 E）が子の外形に従って広がることを、本 spec の規則の結果として §8 に書き添えるか。
6. **着せ替えの最初の pattern の食い違い（OPEN QUESTION 3）の前提の確かめ**: 今のコードに「番号 0 で取る」所が見つからない（4.6 節）。議題を「食い違いは既に無い。`bind+random` の番号の最小でないコマを外形に数えないのは `random` と同じ決め」として閉じるか、要件の Boundary Context の文を直すか。
7. **検体の記録の置き場と取り方**（要件 5.1）: 3 節の静的な見積もりで足りるか、束縛の道（`build_extents`）を全部の検体に回した実測を、テストか spec の `verification/` に残すか。`pasta-in-windows`（取り寄せの検体）を含めるか。

### 7.2 調べ直し（Research Needed）

- ukadoc の element定義・`base`・`asis` の節の逐語の引用と URL（MCP が戻ったら引き直す・旧 URL は 301 で移り、移った先は 404）。ukadoc が外形に沈黙していると確かめられたら、SSP の見え方を測るかを開発者に聞く（測るたびに許可）。
- 期待値が間接に動くテストの洗い出し（全体テスト 1 回で確かめる）。
- 案 B／C を取るとき、記録を束縛のとき（B-1）に出すか合成のとき（B-2）に出すか、と記録の水準（`debug!`／`warn!`・読み込みの `shape_issues` と同じ 1 シェル 1 度の流儀に合わせるか）。

### 7.3 守ること

- 描画と当たりは GPU（D2D）が前提のまま。外形の算出は束縛のときの CPU の表で、絵の画素を CPU で扱う案ではない。
- 行列の変換が後で入ることを前提に、規則の文を「描く命令が絵を置く範囲を外形が数える」で書く（平行移動に寄りかかる特別な仕組みを足さない）。
- C29 の約束: 記録のテストは外形の兄弟の新しいファイルへ。`log_firing_tests.rs`・`plan_test_support.rs` に触らない。§8 は本 spec の行だけを足す（546 行目の古い名前 `flatten_extent` の直しは本 spec の行の外なので、直すなら議題にする）。

## 8. 設計の段（2026-11-28・`/kiro-spec-design -y`）

### 8.1 発見の種類と読んだもの

- 発見の種類: **light**（既存の仕組みの延長。新しい依存・外部の API・新しい型は無い）。調べの下請けは出さず、主の文脈で `plan_extent.rs`・`plan.rs` の `push_static_element_ops`・`plan_test_support.rs` の支え・`plan_extent_film_tests.rs`・`screen_offscreen_gpu_tests.rs` の `build_assets`・`doc/COMPAT_ARCHITECTURE.md` §8 の表の形と 546 行目・C29 の約束（`roadmap.md`）・`sample-ghost-kit` と emo-present の公開の口（`load_shell_target`・`ShellTarget`）・emo-compose の `Composer::plan` を読んだ。
- 使ったスキルの手引き: `kiro-spec-design`（`design-discovery-light.md`・`design-synthesis.md`・`design-review-gate.md`・`design-principles.md`）。ukadoc の原文は 4.5 節の引き直しをそのまま使い、新しく引いていない。

### 8.2 合成（synthesis）の結果

- **一般化**: 要件 2.1〜2.3 は「描く命令が絵を置く範囲を外形が数える」の 1 つの規則の 3 つの場合。画像と動く絵の子は同じ 1 行で数えており、入れ子の累積は `outline_walk::walk` が既に持つので、1 行の直しで 3 つが同時に満たされる。規則の文は平行移動に寄りかからない形で §8 に書き、コードは今の `offset()` を読む（行列の変換が入るときは命令・シェルの外形・当たりの取り込みと同じ所でまとめて外接矩形へ移る）。
- **作るか使うか**: 新しく作るものは無い。走査・覚え・予算・失敗の分類（`EmptyComposition`・`ExtentTooLarge`）・テストの支えは全部今あるものを使う。検体の測り直しも、本番の読み込み（`load_shell_target`）と算出（`Composer::plan`）をそのまま回す。
- **削ったもの**: 原点より左上で切る分の記録（裁定で不要）・新しい記録のテスト・`plan.rs` の説明の直し（既に「配置オフセット＋原寸」と書いてある）・完了 spec の文書への注記（§8 の行で足りる・OPEN QUESTION 4）・検体の測り直しの常設のテスト（OPEN QUESTION 1）。

### 8.3 設計の決め

- 直しは `compute_extent_limited` の画像と動く絵の子の 1 行に `element.transform.offset()` を渡すこと。X,Y は輪の頭で 1 度取り、子のサーフェスの枝と共有する。
- 新しいテストのファイルは `plan_extent_offset_tests.rs`（`plan_extent.rs` から `#[path]` で宣言）。`plan_test_support.rs` は使うだけ・`FoldSnapshot` は使わない・`log_firing_tests.rs` に触らない。
- 「命令の範囲 ⊆ 外形」の助けは `transform.is_translation()` を確かめてから `offset()`＋原寸を範囲とする。行列の変換が入ったときに黙って誤らず赤になる。
- 敷き物の除去は `c.png` の element と絵の表の行と説明の句だけ。`l.png`・`r.png` の layer は変えない。直す前に外すと外形は 9×12 で赤、直した後は 16×12 で敷いていたときと同じ。
- 期待値の書き換えは `plan_extent_film_tests.rs` の `film_element_extent_equals_same_sized_still` の 1 か所（30×20 → 35×27）。ほかは全体テストで確かめ、動いたら下の 8.5 節に足してから書き換える。
- §8 の行は「入れ子の `asis` の黒」の行の後に 1 行。上書きの記録は出典の欄に書く（`areka-P0-surface-element-nesting` の要件 7.1 を上書き・`areka-P0-emo-compose` の要件 6.5 は字面どおり）。

### 8.4 検体の実測（実装の段で書く）

- やり方: 一時の統合テスト `crates/areka-emo-present/tests/extent_sample_probe.rs`（コミットしない）を、直しの 1 行の前と後に `cargo test -p areka-emo-present --test extent_sample_probe -- --nocapture` で回し、`target\extent-element-offset\probe\{before,after}\` の TSV を比べる。対象は `vendors/sample_ghost/` に `.nar` のある全部のゴーストの全部のシェル。
- 結果: 直した後（2026-11-28・commit `ca8670bc4`）に同じ道具を `PROBE_PHASE=after` で回し、8 つの表を直す前の表と 1 行ずつ `diff` で比べた。どの表も差は 0 行だった。

| 表 | 変わる面 | 前後の外形 |
|---|---|---|
| `emo2-master.tsv` | 変わる面は 0（59 面） | 前後で同じ |
| `R_POST_and_KOMAINU-master.tsv` | 変わる面は 0（10 面） | 前後で同じ |
| `konnoyayame-master.tsv` | 変わる面は 0（18 面） | 前後で同じ |
| `claudia-master.tsv` | 変わる面は 0（25 面） | 前後で同じ |
| `emily4-master.tsv` | 変わる面は 0（125 面） | 前後で同じ |
| `dot_sakura-master.tsv` | 変わる面は 0（41 面） | 前後で同じ |
| `dot_sakura-sakura100.tsv` | 変わる面は 0（39 面） | 前後で同じ |
| `dot_sakura-sakura50.tsv` | 変わる面は 0（22 面） | 前後で同じ・失敗の 2 面（面 12・面 22 の `EmptyComposition`）も変わらず |

- 後の表は `target\extent-element-offset\probe\after\` に置いた（コミットしない）。測り終えたので一時の統合テストは消した。

#### 直す前（2026-11-28・commit `f43d41ea2`）

- 回した日: 2026-11-28。測った commit: `f43d41ea2`（直しの 1 行を入れる前）。
- 直す前の表はワークツリーの `target\extent-element-offset\probe\before\<ゴースト>-<シェル>.tsv` に置いた（コミットしない・`target\` の下に残る）。
- 対象: `sample_ghost_kit::SAMPLES` のうち種別がゴーストで書庫が `vendors/sample_ghost/` にある行（emo2・R_POST_and_KOMAINU・konnoyayame・claudia・emily4・dot_sakura）。バルーンだけの書庫（emo2-kakukaku-offsetdpi・emo2-kakukaku-wplimit・StayseeBalloon・areka-balloon）と、取り寄せの段が要る pasta-in-windows は除いた。
- どの検体も読み込みで落ちなかった（テストは 1 本緑・19 秒）。

| 表 | 面の数 | 外形が取れた面 | 失敗の面 |
|---|---|---|---|
| `emo2-master.tsv` | 59 | 59 | 0 |
| `R_POST_and_KOMAINU-master.tsv` | 10 | 10 | 0 |
| `konnoyayame-master.tsv` | 18 | 18 | 0 |
| `claudia-master.tsv` | 25 | 25 | 0 |
| `emily4-master.tsv` | 125 | 125 | 0 |
| `dot_sakura-master.tsv` | 41 | 41 | 0 |
| `dot_sakura-sakura100.tsv` | 39 | 39 | 0 |
| `dot_sakura-sakura50.tsv` | 22 | 20 | 2（面 12・面 22 が `EmptyComposition`） |

- 敷き物の確かめ（2026-11-28・直す前）: 表示側の実 GPU テスト（`screen_offscreen_gpu_tests`）から透明の敷き物（`c.png` の element と atlas の行）だけを外すと、`container_equals_scaled_native_answer_without_seams_at_k125_on_real_gpu` が赤になった（「書き出しは原寸」の比べで外形が 9×12・期待 16×12）。k＝1 の 1 本と、コマ替えの 1 本は緑のまま。敷き物を戻すと 3 本とも緑。

#### 道具の手順（4.1 で作り直すとき）

1. 下の中身を `crates/areka-emo-present/tests/extent_sample_probe.rs` に置く（コミットしない・`git add` しない）。依存は emo-present の今の依存と dev-dependency（`areka-emo-atlas`・`areka-emo-compose`・`windows`・`sample-ghost-kit`）だけで、`Cargo.toml` は触らない。
2. 直す前: `cargo test -p areka-emo-present --test extent_sample_probe -- --nocapture`（`PROBE_PHASE` を付けなければ `before` に書く）。
3. 直した後: PowerShell で `$env:PROBE_PHASE='after'; cargo test -p areka-emo-present --test extent_sample_probe -- --nocapture` で `after` に書く。
4. `before` と `after` の同じ名前の表を行ごとに比べ、変わった面の番号・前の外形・後の外形をこの節に書く。
5. 比べ終えたら道具のファイルを消す。

書き出しの形: 1 行 1 面、面の番号の昇順。外形が取れた面は `面の番号<TAB>幅<TAB>高さ`、`Composer::plan` が失敗した面は `面の番号<TAB>失敗の種類`（`SurfaceNotFound`・`EmptyComposition`・`ExtentTooLarge`・`Render`・それ以外は `Other`）。bind の組もコマも空（`BindSet::default()`・`PatternState::default()`）。

#### 道具の中身

```rust
//! 検体の全部の面の外形を測って TSV に書き出す一時の道具（コミットしない）。
//!
//! 書き出す先は `PROBE_PHASE`（既定 `before`）で選ぶ。

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use areka_emo_atlas::WicDecoderArm;
use areka_emo_compose::{BindSet, ComposeError, Composer, PatternState};
use areka_emo_present::load_shell_target;
use sample_ghost_kit::{SAMPLES, SampleKind, SampleRoot, SampleSource};
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx};

fn target_dir() -> PathBuf {
    std::env::current_exe()
        .expect("実行ファイルのパス")
        .ancestors()
        .find(|a| a.file_name().is_some_and(|n| n == "target"))
        .expect("target の下で動く")
        .to_path_buf()
}

fn failure_kind(e: &ComposeError) -> &'static str {
    match e {
        ComposeError::SurfaceNotFound(_) => "SurfaceNotFound",
        ComposeError::EmptyComposition(_) => "EmptyComposition",
        ComposeError::ExtentTooLarge { .. } => "ExtentTooLarge",
        ComposeError::Render { .. } => "Render",
        _ => "Other",
    }
}

fn probe_shell(shell_dir: &Path, decoder: &WicDecoderArm) -> String {
    let mut target = load_shell_target(shell_dir, decoder).expect("シェルが読める");
    let world = target.take_world();
    let mut ids: Vec<u32> = world.surface_ids().collect();
    ids.sort_unstable();
    let mut composer = Composer::new();
    let mut out = String::new();
    for id in ids {
        match composer.plan(
            &world,
            target.atlas(),
            id,
            &BindSet::default(),
            &PatternState::default(),
        ) {
            Ok(plan) => writeln!(out, "{id}\t{}\t{}", plan.extent.w, plan.extent.h),
            Err(e) => writeln!(out, "{id}\t{}", failure_kind(&e)),
        }
        .expect("文字列へ書ける");
    }
    out
}

#[test]
fn probe_every_sample_surface_extent() {
    // SAFETY: このテストのスレッドで COM を MTA で初期化するだけで、ほかの前提は無い。
    // 既に初期化済みの戻り値は無視してよい（WIC の復号器が作れれば足りる）。
    let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
    let decoder = WicDecoderArm::new().expect("WIC の復号器");
    let phase = std::env::var("PROBE_PHASE").unwrap_or_else(|_| "before".into());
    let out_dir = target_dir()
        .join("extent-element-offset")
        .join("probe")
        .join(phase);
    std::fs::create_dir_all(&out_dir).expect("置き場を作れる");

    let mut written = 0;
    for sample in SAMPLES {
        if sample.kind != SampleKind::Ghost || sample.source != SampleSource::Vendored {
            continue;
        }
        let root = SampleRoot::acquire(sample.name).expect("検体が取れる");
        let shells = root.folder().join("shell");
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(&shells)
            .expect("shell/ が読める")
            .map(|e| e.expect("一覧の 1 件").path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            let shell = dir.file_name().unwrap().to_string_lossy().into_owned();
            let table = probe_shell(&dir, &decoder);
            let file = out_dir.join(format!("{}-{shell}.tsv", sample.name));
            std::fs::write(&file, &table).expect("表を書ける");
            println!(
                "{}-{shell}: {} 面 -> {}",
                sample.name,
                table.lines().count(),
                file.display()
            );
            written += 1;
        }
    }
    assert!(written > 0, "表が 1 つも書けていない");
}
```

### 8.5 期待値の書き換え（実装の段で書く）

| テスト | 前 | 後 | 数えるようになった element定義 |
|---|---|---|---|
| `crates/areka-emo-compose/src/plan_extent_film_tests.rs` の `film_element_extent_equals_same_sized_still` | 30×20 | 35×27 | `element1` の動く絵 `film.apng`（比べる相手は同じ寸法の `still.png`）30×20 の X,Y＝(5,7) |
| `crates/areka-emo-present/src/shell_target_base_image_tests.rs` の `case_b_empty_layer_zero_merges_the_image_underneath`（面 0・土台の画像 `surface0.png` 4×12） | 6×12 | 8×12 | `element1` の `parts.png` 6×6 の X,Y＝(2,3)。幅は 2+6＝8 で `element1` から、高さは画像の 12 のまま（3+6＝9 より大きい）。「幅は `element1` から・高さは画像から」の主張は保てる |
| `crates/areka-emo-present/src/shell_target_base_image_tests.rs` の `append_reaches_a_surface_that_exists_only_as_an_image`（面 5・土台の画像 `surface5.png` 4×4） | 6×6 | 9×9 | `surface.append5` で足した `element1` の `parts.png` 6×6 の X,Y＝(3,3)。画像だけの 4×4 から伸びることで追記が届いたことを示す主張は保てる |

- 期待値は動かないが描く中身が変わるもの: `crates/areka/tests/offline_dump_exe_test/dump_success_test.rs` の検体の面 1（`element1,overlay,red.png,16,0`）。今は面の外形が土台の幅までで赤が切られ、直した後は赤が描かれる。テストは PNG の大きさ（24×8）だけを見るので緑のまま。書き換えない（本 spec の境界の外）。
- 全体テストで動いたほかの期待値は、この表に行を足してから書き換える。

### 8.6 設計の討議へ渡す OPEN QUESTION

> **2026-11-28 の裁定（推奨どおり一括で承認）**: 4 件とも仮定どおり。⑶ の SSP の版は、10-19 の結果は版を控えておらず、11-28 に SSP 2.9.38（20261123-9）の `dump_surface` で surface1000 が 554×684 と確かめた、と書く。中身は design.md の「設計の討議の裁定」。

1. 検体の測り直しの道具を残すか（仮定: 一時の統合テストでコミットしない・手順と結果を 8.4 節に書く）。
2. §8 の 546 行目の古い名前 `flatten_extent`（仮定: 546 行目だけ `compute_extent_limited` に直す・emo-present のテストのコメント 3 か所は差分の外なので直さない）。
3. §8 の行に書く SSP の版（仮定: `ghost_dev` の `6c8ead9`・2026-10-19 の作者の実機の結果・SSP の版は控えていない、と書く）。
4. 上流の完了 spec の要件の上書きの記録の置き場（仮定: §8 の行の出典の欄だけ・完了 spec の文書は直さない）。

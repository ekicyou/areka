# 設計の検証: extent-element-offset

- 対象: `.kiro/specs/extent-element-offset/design.md`（commit `a4c19b7e2` の時点）
- 照らした文書: `requirements.md`・`research.md`・`spec.json`（language=ja）
- 照らしたコード: `crates/areka-emo-compose/src/plan_extent.rs`・`outline_walk.rs`・`plan_bounds.rs`・`plan.rs`（`push_static_element_ops`・`BlitOp`・`build_plan` の分類）・`plan_always.rs`（`film_op`）・`film.rs`・`plan_mix.rs`（入れ子のまとめと黒の塗り）・`plan_extent_film_tests.rs`・`plan_extent_tests.rs`・`plan_nesting_extent_tests.rs`・`fold_method_tests.rs`・`plan_ops_tests.rs`・`crates/areka-emo-present/src/screen_offscreen_gpu_tests.rs`
- 判定: **GO**

## 設計の検証の要約

直しの 1 行（画像と動く絵の子の寄与を `Outline::merge(.., ex, ey)` にする）は、`plan_bounds.rs` の同じ枝（126・146 行目）とまったく同じ形になり、命令の側（`push_static_element_ops` の 267〜271 行目）の「段の原点＋element定義の X,Y」とも一致する。`walk` に渡す閉包は根の面にも入れ子の子にも bind の先の面にも同じに呼ばれるので、1 行で入れ子の子の中の画像と動く絵の子まで届く。テストの組の期待値はすべて計算で合っており、実装へ進める。

## コードと照らして確かめたこと

- **1 行が届く範囲**: `compute_extent_limited` の閉包は `walk` が入るすべての面（根・element定義の子・pattern定義の先）で呼ばれ、段の答えは `Outline::merge(&mut up.acc, done.acc, done.x, done.y)` で親へずれて重なる。画像（`binding` の原寸）と動く絵の子（`FilmSheet::original`）は同じ `let Some((w, h))` の後の 1 行を通るので、両方に同時に届く。覚え（`ExtentMemo`）は段の原点からの相対の右下なので形は変わらない。
- **動く絵の子の原寸**: `film.rs` 166 行目が「全部のコマの原寸＝親の原寸」を確かめているので、新しいテストの助けが `atlas.entry(op.element).original`（今のコマの原寸）を使っても、外形の側の `sheet.original` と同じ値になる。
- **入れ子のまとめ**: `plan_mix.rs` 157 行目は入れ子の `asis` の黒の塗りと `replace` の範囲を `world.extent(child)`＝同じ表から取るので、子の外形が広がればこの 2 つも一緒に広がる（§8 の行の書き添えのとおり）。
- **失敗の分類**: `build_plan` は幅か高さが 0 で `EmptyComposition`（764〜766 行目）、`w > MAX_EXTENT`・`h > MAX_EXTENT`・面積 `> MAX_AREA` で `ExtentTooLarge`（771〜786 行目）。設計の書いたとおり。
- **テストの組の期待値（全部を計算し直した）**:

| 組 | 計算 | 設計の値 |
|---|---|---|
| (5,7) の 30×20 と 10×10 | max(10, 35)×max(10, 27) | 35×27 ✓ |
| 40×5 を (0,3)／5×50 を (2,0) | 40×max(10, 8)／max(10, 7)×50 | 40×10／10×50 ✓ |
| 4×4 を (3,5)・土台 10×14 | (7, 9) は土台の内 | 10×14 ✓ |
| 入れ子: 子の 8×8 を (6,4)・子を (20,10) | 子 max(10,14)×max(10,12)＝14×12・親 20+14＝34, 10+12＝22 | 14×12・34×22 ✓ |
| bind の先: 子 20×20 を (30,0)・子を (5,7)・親の土台 40×30 | 子 50×20・親 max(40,55)×max(30,27) | 55×30 ✓ |
| 30×30 を (-10,-10) だけ | (20,20) を根で max(0) | 20×20 ✓ |
| 30×30 を (-5,-5)・土台 10×10 | max(10,25) | 25×25 ✓ |
| 30×20 を (-50,0) だけ | (-20, 20) → 幅 0 | `EmptyComposition` ✓ |
| 全透明 300×300 を (10,20)・土台 20×20 | (310, 320) | 310×320 ✓ |
| 10×10 を (`MAX_EXTENT`, 0) | 幅 16,394 > 16,384 | `ExtentTooLarge` ✓ |
| 動く絵 30×20 を子の (6,4)・子を (20,10) | 子 36×24・親 56×34 | 36×24・56×34 ✓ |
| 敷き物を外した `SEAM_ID` | 直す前 max(7, 9)＝9×12・直した後 max(7, 7+9)＝16×12 | 9×12（赤）→ 16×12 ✓ |
| `film_element_extent_equals_same_sized_still` | body 10×10 と 30×20 を (5,7) | 35×27 ✓ |

- **ほかの既存の期待値**: `plan_extent_tests.rs`・`plan_nesting_extent_tests.rs`・`plan_extent_film_tests.rs` のほかの 3 本・`fold_method_tests.rs` の外形の検査は、X,Y が 0 でない element定義がどれも子のサーフェスの element定義か pattern定義で、画像の element定義は全部 (0,0)。X,Y が 0 でない画像を持つテスト（`base_image_tests.rs`・`film_tests.rs`・`plan_ops_tests.rs` ほか）は外形を検査していない。設計の「書き換えは 1 か所」の見立ては grep の範囲で正しい。

## Critical Issues

### 🔴 Critical Issue 1: 不変条件の文がアニメーションのコマまで含む広さで書かれている

- **Concern**: 「State Management」の不変条件は「同じ面・同じ bind の組・同じコマで作った描く命令の列の、どの命令の置く範囲も…外形の内」と書くが、要件 1.5 は `random`・`sometimes` ほかのコマと `bind+random` の番号が最小でないコマを外形に数えず、外へ出る部分は描かないと決めている。そのコマの命令は外形の外に置かれうるので、文のままでは不変条件が偽になる。
- **Impact**: タスク生成と実装で「命令の範囲 ⊆ 外形」の助けを任意の `PatternState` に当てると赤になる。後の spec（行列の変換・`import`）がこの文を正本として読むと、規則の範囲を取り違える。
- **Suggestion**: 不変条件を「element定義と、`always`・純 `bind` の pattern定義が置く命令について」に絞り（要件 1.3 の文と同じ範囲）、助けを回す組は「既定の `PatternState`・bind の組を有効にした組」に限ると明記する。`always` の今のコマは全部の pattern を外形に数えているので、`always` のコマを進めた組を 1 つ足して範囲内を確かめてもよい。
- **Traceability**: 1.3・1.5・2.4・6.4
- **Evidence**: design.md「Components and Interfaces」→「外形の算出」→「State Management」の不変条件・「規則の決定論テスト」の最後の箇条

### 🔴 Critical Issue 2: 入れ子のまとめの範囲（黒の塗り・`replace` の範囲）が新しいテストで固定されていない

- **Concern**: 「命令の範囲 ⊆ 外形」の確かめは `ops_and_extent` の平らな命令（`BlitOp`）だけを見る。だが表示が使う計画の項（`PlanItem`）では、入れ子の `asis` の黒の塗りと `replace` の範囲が `world.extent(child)`（`plan_mix.rs` 157 行目）＝本 spec が直す表から作られ、子の外形が広がると一緒に広がる。§8 の行はこれを書き添えるが、判定のテストの欄にこの道のテストが無い。
- **Impact**: 子のサーフェスの中で X,Y のずれた画像を持つ `asis` の入れ子は、直した後に黒の範囲が変わる（利用者に見える変化）。既存の入れ子のテストは画像が全部 (0,0) なのでこの変化を捕まえず、後の spec が子の外形を壊しても黒の範囲のずれに気付けない。
- **Suggestion**: `plan_extent_offset_tests.rs` に 1 組足す。親に子のサーフェスを `asis` で置き、子は土台 10×10 と 8×8 を (6,4) とし、計画を引く口（`plan_test_support.rs` の既存の口）で `PlanItem::Fill` の範囲が子の外形 14×12 になることを確かめる。新しい支えは要らない。
- **Traceability**: 2.2・2.4・6.2（§8 の行の書き添え）
- **Evidence**: design.md「§8 の行」の裁量の最後の箇条・「Testing Strategy」→「単体テスト」

### 🔴 Critical Issue 3: オフラインの書き出しの検体で描かれる画素が変わることが記録の対象に入っていない

- **Concern**: `research.md` 2.5 は、`crates/areka/tests/offline_dump_exe_test/dump_success_test.rs` の検体（面 1 の `red.png` を (16,0)）が今は全部切られ、直した後は赤が描かれると見つけている。テストは PNG の大きさだけを見るので緑のままだが、書き出しの中身は変わる。設計の「期待値の書き換え」（`research.md` 8.5）と「検体の実測」はこの検体を挙げていない。
- **Impact**: 要件 5.1・5.3 の趣旨（外形が変わる面を前もって知り、黙って変えない）から見ると、リポジトリの中で既に症状を持つ唯一の実例が記録から漏れる。テストが大きさしか見ないので、直しが届いたことの証にもならない。
- **Suggestion**: `research.md` 8.5 の表か 8.4 の節に「`dump_success_test.rs` の検体の面 1: 外形 16×8 → 24×8・赤が描かれる（テストの期待値は大きさ 24×8 のままで動かない）」の行を足す。テストのファイルは本 spec の境界の外なので直さない。
- **Traceability**: 5.1・5.3・4.1
- **Evidence**: design.md「Modified Files」・「測定」→「検体の測り直し」の入力の範囲（`vendors/sample_ghost/` だけ）・`research.md` 2.5

## Design Strengths

1. **今ある形に寄せた最小の直し**: 直した後の `compute_extent_limited` の画像の枝は、`plan_bounds.rs` の同じ枝と同じ式になり、命令の側とも同じ「段の原点＋X,Y＋原寸」になる。走査・循環・予算・覚え・失敗の分類を全部そのまま使い、新しい型も依存も足さない。1 行が入れ子・bind の先・動く絵の子・入れ子のまとめの範囲まで同じ表を通して届くことを、コードで確かめた。
2. **平行移動に寄りかからない固定のしかた**: 規則の文を「描く命令が絵を置く範囲を外形が数える」で書き、テストの助けは `is_translation()` を確かめてから `offset()` を使う。行列の変換が入ったときに黙って誤らず赤になり、直す所が Revalidation Triggers に挙がっている。今の絵の形に最適化した特別な枝を足していない。

## Final Assessment

- **Decision**: **GO**
- **Rationale**: 直しの 1 行は要件 2.1〜2.3 を同時に満たし、テストの組の期待値はすべて計算で合い、境界（`plan.rs`・受け取る側・`plan_test_support.rs`・`log_firing_tests.rs` に触らない）も守れている。上の 3 件は、不変条件の文の範囲・テストの組を 1 つ足すこと・記録の行を 1 つ足すことで、設計の構造を変えずに直せる。
- **Next Steps**:
  1. 設計の討議（`/kiro-design-discussion extent-element-offset`）で上の 3 件と design.md の OPEN QUESTION 1〜4 を決める。
  2. 決めたことを design.md に入れてから `/kiro-spec-tasks extent-element-offset` でタスクを作る。

## 確かめていないこと

- テストもビルドも回していない（読むだけの検証）。期待値は手で計算した。
- `screen_offscreen_gpu_tests.rs` の敷き物 `c.png` を外すと絵の表の詰め方が変わるが、比べる相手（`native_golden_with`）も同じ表から作るので答えは揃う、と読んだ。実 GPU で回すまでは確定しない。
- 外形を間接に見るテスト（emo-present・placement・offline_dump）の漏れは、`research.md` 2.6 の grep の範囲を超えて探していない。実装の最後の全体テストで確かめる設計のとおり。

# Brief: balloon-switch-missing-face

> 2026-12-10 `currentghost-property-tree` の完了の棚卸で `/kiro-discovery` から起票した。その場で直さなかった訳は、直し方が複数あり裁定が要るため。コードは「何の定義か」で指す。着手時に引き直す。

## Problem

バルーンを切り替えている途中で、台本が `\b[ID]` を出すことがある。頼まれた面が新しいバルーンにも無いと、そのスコープのバルーンの絵が出ないまま残る。プロパティ（`currentghost.balloon.scope(ID).*`）と面の定義は在る面を指しているのに、絵だけが無い。

## Current State

- seriko は頼まれた番号を覚えていて、バルーンの差し替えの後に出し直す。出し直しの合図は `DisplayCommand::Rebased`（`areka-seriko` の `actor_shell_arm.rs`）で、それを `areka-runtime` の `adapter.rs` が `PresentCommand::ReplaceTarget { show }` へ写す。番号は頼まれたままである。
- 表示の層の `apply_replace`（`areka-emo-present` の `presenter/replace.rs`）は、`show` の面を `apply_show` で出す。新しいバルーンにその面が無ければ `error!` を残して失敗する。登録は済むので、target は絵の無いまま残る。
- プロパティの表（`areka-runtime` の `balloon_props.rs` の `BalloonPropsTable::install`）は、頼まれた面 → 前の面 → 0 の順で、在る面を選ぶ。切り替えの後始末（`frame/switch.rs` の `finish_balloon`）は、表が選んだ面で定義を選ぶ。
- そのため、頼まれた面が新しいバルーンにも無いときは、表と定義は在る面を指し、絵は出ない。drain は `ReplaceTarget` を `after_drain` へ渡さないので、後から揃う道も無い。
- 頼まれた面が新しいバルーンに在るときは、絵・定義・プロパティが同じ面になる（✅ `currentghost-property-tree` が試験で固定した）。

## Desired Outcome

- 頼まれた面が新しいバルーンにも無いときも、絵が出る。絵・定義・プロパティは同じ面を指す。
- seriko が覚えている面と表示の面がずれたままにならない（後から来る `\b` や面の読みが食い違わない）。
- この振る舞いを決定論のテストで固定する（頭の無い切り替えの足場＝`rig_on` と `run_switch_phase` で回せる）。

## Approach

直し方の候補（どれにするかは要件の議題）:

1. **seriko の側で在る面に寄せる**: 出し直しの前に、新しいバルーンの面の集まり（`SkinFacts`）で、在る面へ寄せる（頼まれた面 → 前の面 → 0）。seriko の状態と表示が同じ番号になる。ただし `actor.rs` は 1000 行の上限に近い。
2. **表示の層で落ちる**: `apply_replace` の `apply_show` が失敗したら、0 の面（または前の面）で出し直す。seriko の状態とは番号がずれる。
3. **表が選んだ面を後から当てる**: `finish_balloon` が表の選んだ面を表示へも当てる。`ReplaceTarget` の `show` と順が競う。

推奨の見込みは 1（面の番号の持ち主が seriko で、選び方が表と同じ規則になる）。どの面へ寄せるかについて、ukadoc と SSP の振る舞いを要件の段で引く。

## Scope

- **In**: 切り替えの後に頼まれた面が無いときの、絵の面の選び方。表・定義と揃えること。決定論のテスト。
- **Out**: 切り替えでないとき（ふだんの `\b[ID]`）に、無い面を頼んだときの振る舞い。これは今も表示を変えないので、変えない。プロパティの表の選び方の規則（`currentghost-property-tree` が決めた）。

## Boundary Candidates

- seriko の出し直し（`Rebased` の面の決め方）。
- 表示の層の置き換え（`apply_replace`）。

## Out of Boundary

- プロパティの表（`BalloonPropsTable`）の選び方と、読み手。
- 表示の面の切り替えの道（seriko → 表示の指令 → UI の drain → `select_balloon_face`）の作り直し。

## Upstream / Downstream

- **Upstream**: ✅ `currentghost-property-tree`（表と `finish_balloon` の面の揃え）。✅ `areka-P0-shell-balloon-switch`（バルーンの差し替えの道）。
- **Downstream**: なし。

## Existing Spec Touchpoints

- **Extends**: なし
- **Adjacent**: `seriko-missing-surface-default`（シェルの `\s[n]` が無い面を指したときの既定。バルーンの話ではないが、選び方の考えを揃える）。

## Constraints

- `areka-seriko` の `actor.rs` は 1000 行の上限に近い。足すなら兄弟のファイルへ。
- 1 フレーム遅らせる解は取らない。

- **優先度の区分**: B（バグ）

## 2026-12-11 棚卸55の再測定（main cf24ffd7）

- 前提の変化: 起票の後の着地は無い（`currentghost-property-tree` は起票の前に着地）。確かめた事実: バルーンの出し直しは `crates/areka-seriko/src/actor_shell_arm.rs` の `rebased` が頼まれた番号（無ければ 0）をそのまま載せる。切り替えの道は `crates/areka-runtime/src/frame/switch.rs` の `send_replace(replace, facts)` で新しいバルーンの面の集まり（`skin_facts_copy::swapped`）を seriko へ渡している＝案 1 は seriko の中（`skin_facts.rs` の `balloon_missing` の読み）で閉じる見込み。
- 触るファイル: 案 1＝`crates/areka-seriko/src/actor_shell_arm.rs`（133 行）・`skin_facts.rs`（122）・`actor.rs`（948＝上限に近い・呼び出しの 1 行だけ）。案 2＝`crates/areka-emo-present/src/presenter/replace.rs`（132）。案 3＝`crates/areka-runtime/src/frame/switch.rs`（902＝上限に近い）。試験は頭の無い切り替えの足場（`crates/areka/src/runtime_tests/frame/switch_finish_tests.rs` の `rig_on`・`run_switch_phase`）の兄弟に新しいファイル。依存のクレートも emo-text の新しいファイルも無い。
- 規模: S（4〜6 タスク）。分割の案: なし。畳む候補: なし（同じ版の段の行に同じ関数を直すバグが無い。`seriko-missing-surface-default` は「いつか」）。
- 先に要るもの: 無し。重なり: v0.3.0 の `balloon-scroll-fade`・`panic-report-log-reentry`・`taskbar-button` とは 0。案 1 は seriko の `actor_shell_arm.rs`・`actor.rs` を `dressup-change-events`・`shell-hover-animation`・`seriko-script-triggers`・`clippy-199-lints` と、案 3 は `frame/switch.rs` を `resident-ghost-rotation` と分け合う（同じウェーブに置かない）。
- 版: 致命的でない（切り替えの途中に無い面を頼んだスコープの絵だけが出ない・次の `\b` で在る面を頼めば出る見込み・落ちない）＝バグの決まりで次の版の **v0.4.0**。
- 優先度の区分: B（バグ）。
- 要件定義のモデル: Opus（3 案の裁定はあるが骨組みを決める分かれ道でない・新しい境界も並行の保証も無い）。
- 見つけた穴: 無し。

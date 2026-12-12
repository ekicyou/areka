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

## 2026-12-12 棚卸56の再測定（main 8db2be08）

- **前提の変化**: 棚卸55の後に着地した 6 本は、seriko・表示の層・`areka-runtime` を触っていない。行数も同じ。
- **見つけた穴（案 1 に前例が在る）**: シェルの切り替えには同じ仕組みがもう在る。`crates/areka-seriko/src/shell_fallback.rs` の `decide`（今の面 → 候補の順 → 出さない）と `state.rs` の `fall_back_shell_surfaces` が、出し直しの合図の前に seriko の今の面を書き換え、`actor_shell_arm.rs` の `log_shell_fallback` が記録する。バルーンも同じ形で、`actor.rs` の `SerikoReplace::Balloon` の腕の `states.rebase_balloon()` の後に足せる。
- **面の集まりの渡し方は 2 通り**: 棚卸55の「seriko の中で閉じる見込み」は渡し方しだい。⑴ `SerikoSink::send_replace`（`actor.rs:278`）が受け取る `SkinFacts` を seriko のスレッドへも渡す＝seriko の中で閉じる。⑵ シェルの `fallback` のように `SerikoReplace::Balloon` へ欄を足す＝値を組む `crates/areka-runtime/src/frame/switch.rs` の `split`（159 行目）も触る。`resident-ghost-rotation` と並べるなら ⑴。
- **前の面**: 表の選び方（頼まれた面 → 前の面 → 0 → いちばん若い面）の「前の面」は、seriko では `state.rs` の `balloon_windows` が覚えている面（表示の層が知らせた、今出ている面）で引ける見込み。0 の面も無いバルーンで表が選ぶ「いちばん若い面」まで揃える。
- **触るファイル（案 1）**: `crates/areka-seriko/src/{actor.rs（948）, state.rs（865）, actor_shell_arm.rs（133）}`。決めしだいで `shell_fallback.rs`（61）・`skin_facts.rs`（122）・`lib.rs`、⑵ なら `crates/areka-runtime/src/frame/switch.rs`（902）。
- **触るファイル（ほかの案）**: 案 2＝`crates/areka-emo-present/src/presenter/replace.rs`（132）。案 3＝`crates/areka-runtime/src/frame/switch.rs`。
- **試験**: seriko の `state_rebase_tests.rs`・`actor_replace_tests.rs` の兄弟と、頭の無い切り替えの足場（`crates/areka/src/runtime_tests/frame/switch_finish_tests.rs`・895 行＝新しい兄弟のファイルへ）。依存のクレートも emo-text の新しいファイルも無い。
- **規模**: S（4〜6 タスク）。**分割の案**: なし。**まとめ**: なし（`seriko-missing-surface-default` は「いつか」の列でバグでもない）。
- **先に要るもの**: 無し。**版**: v0.4.0（落ちない・次の `\b` で在る面を頼めば出る見込み）。
- **重なり**: 案 1 は seriko の `actor.rs`・`state.rs` を `seriko-animation-options`・`shell-hover-animation`・`parallel-visual-script`・`dressup-change-events`・`seriko-script-triggers`・`clippy-199-lints` と分け合う（同じウェーブに置かない）。`seriko-interval-combinations` とは重ならない。`resident-ghost-rotation` とは `frame/switch.rs` を触る形（⑵・案 3）のときだけ重なる（`crates/areka-runtime/src/switch_assets.rs`・`crates/areka-session/src/shell_balloon_switch.rs` はどの案でも触らない）。
- **優先度の区分**: B（バグ）。**要件定義のモデル**: Opus（シェルの切り替えの前例に乗る・新しい境界も並行の保証も無い）。

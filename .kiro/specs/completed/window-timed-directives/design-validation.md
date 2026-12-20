# 設計の検証: window-timed-directives

- 対象: `design.md`（2026-12-19 の生成）・`requirements.md`・`research.md`
- 確かめたコード: dola の直接の変化の口（`facade_direct.rs`・`types.rs`）・`CuePlayer`（`cue/runtime.rs`）・`compile.rs` の汎用の `\!` の腕と区切りの置き方・`TalkCommand`・`BootCueSink`・`PositionCue`・`move_hold.rs`・`scope_add.rs`・`rescale.rs`・wintf の `replay_transform`・`LayoutScale`・自動の上げ（`promotion*.rs`・`draw/builder.rs`）・`draw_nodes.rs`

## 検証のまとめ

設計は、時間の読み手を 1 つにし、dola の直接の変化を合図の発火時刻から数え、値を書く相と同じ相で刻むので、1 フレーム遅れない形になっている。今の配置の口を「行き先を求める」と「書いて確定する」に分ける形も、瞬時の `\![move]` の働きと記録を変えずに済む。ただし、wintf の描き方の変更が自動の上げの道を見落としていることと、同期の `\![move]` の区切りを解く責めに漏れがあることの 2 点は、実装の前に設計を直す必要がある。

## 重大な指摘（3 件）

### 指摘 1: 横縦別・負の倍率が、wintf の自動の上げの道で効かない

- **問題**: 設計は wintf の変更を「外接枠（`arrangement.rs`）と `replay_transform`（`render.rs`）の 2 か所だけ」とする。しかし、シェルの絵は `draw_nodes.rs` が `VisualDrawContent`・`VisualGroup`・`VisualTransform` の節で組み、これらは `WorldVisual` を通して `AutoPromotion` を持つ。1 秒に 8 回以上変わる節（まばたきや口の動き）は自動で描画面に上がり、上がった部分は物理の画素で組んだ木（`device_px`）として描かれる。この道は `replay_transform` を通らず（恒等を返す）、`RoundContext.scale = scale_x()` の 1 つの倍率を `Matrix3x2::scale(scale, scale)` として横にも縦にも掛ける（`systems.rs`・`promotion_shape.rs`・`draw/builder.rs`）。
- **影響**: 動きのあるシェルでは、`\![set,scaling,200,100]` の縦が横の倍率で描かれ、`-100` の裏返しは上がった部分だけ裏返らない（負の値で描画面の大きさや原点も崩れうる）。3.2・3.7・3.8 が、ふだんのシェルで満たせない。描く絵と当たり判定（ID の描き先の逆算）もずれる。
- **提案**: 次のどちらかを設計に書き、wintf の変更の範囲（Boundary の Allowed Dependencies と Revalidation Triggers）を直す。(a) 上げの道へ横と縦の倍率と符号を通す（`RoundContext`・`ShapeInput`・`TreeFrame::Segment`・部分の列の原点と大きさ）。(b) 倍率が横縦で違うか負のときは、上げの判断で「上げない」理由（`Ineligible` の新しい腕）にし、上がっている節は戻す。どちらも WARP の試験（上がった節を持つ木の横縦別と裏返し）を足す。
- **辿り**: 要件 3.2・3.3・3.7・3.8
- **根拠**: design.md「File Structure Plan」の wintf の 2 行・「Boundary Commitments」の「wintf の変更は、負の `LayoutScale` の外接枠と描き方の 2 か所だけ」・「WintfMirror」・「設計の段で決めた事項」7

### 指摘 2: 同期の `\![move]` の区切り（`WaitForRelease`）を解く責めに漏れがあり、台本が止まったままになる

- **問題**: 区切りを解くのは、相 15b・`move_hold`・kanade・シェルの切り替えなど、いくつもの道に分かれている。設計の不変条件は「着いた・止めた・置き換えた・ドラッグ・窓が無い・シェルの切り替え」を挙げる。しかし、合図が `TimedWindows` に届く前に `move_hold` の中で捨てられる道が抜けている。シェルの切り替えの確定（`cancel_pending`）とスコープを外すとき（`remove_scope`）は `forget_scope_cues` で預かった `\![move]` を捨て、`\![execute,resetwindowpos]` も預かった移動を捨てる（`move_hold_superseded`）。作成待ちの窓への `--event=` つきの `\![move]` を預かっている間に、メニューからシェルを切り替えると、区切りを解く人がいなくなる。UI への送りの失敗（`move_tx` の切れ）も同じ。
- **影響**: トークが区切りで止まり続ける。記録も残らないので、「ログの無い失敗の道を作らない」決まりに反する。止まっている間はほかのイベントの台本も再生されない。
- **提案**: 解く責めを 1 か所の形にする。例えば、`\![move]` の合図が「解きの札」を運び、札を消費しないまま捨てたとき（`move_hold` の捨て・`TimedWindows` の捨て・送りの失敗）に、必ず解きの指示と `warn!` が出る形（札の `Drop` で送る、または捨てる口を 1 つの関数に集めて札を返させる）。不変条件の列に `move_hold` の 3 つの捨て方を足し、試験の「終わり方の全部」にも入れる。
- **辿り**: 要件 14.5・14.4・12.3
- **根拠**: design.md「Data Models」の不変条件 3 つ目・「TimedWindows と相 15b」・「MoveComplete」・「Open Questions / Risks」の 3 つ目のリスク

### 指摘 3: 倍率の途中で毎フレーム窓と描画面の大きさを変える形が、作れるかを最後まで測らない

- **問題**: 決め 3 は、時間つきの倍率の間、毎フレーム `rescale_windows` で窓と描画面の大きさをそろえる。毎フレーム、描画面の作り直し・描き直し・窓の大きさの書き込み・連鎖の並べ直しの武装（`arm_chain_realign`）が起きうる。重さは Testing Strategy の最後の「性能」で実機を回して測るだけで、越えたら「設計の議論に戻す」としている。もう 1 つの案（途中は絵だけで拡げる）は、絵が切れるので推さないと先に外している。
- **影響**: 実装を終えた後に目安（16.6 ms）を越えると分かると、倍率の部分（TimedLook・表示層・ScaleNotice の毎フレームの表）を作り直すことになる。3.6・11.2・8.2 がこの形に乗っている。
- **提案**: 設計の議論で、測りを実装の最初に置く（今の表示倍率の道で倍率を毎フレーム変える小さな仕掛けで、`perf(apply_show)` と 1 フレームの所要を 10 分ほどで測る）。越えたときの形も設計に書いておく。例えば、変化の始まりに、始まりと終わり（行き過ぎる速さの形なら、その範囲）を覆う大きさで窓と描画面を 1 回だけ作り、途中は `LayoutScale` だけを変え、終わりに 1 回大きさをそろえる形。この形なら絵は切れない。
- **辿り**: 要件 3.6・11.2・5.7・8.2
- **根拠**: design.md「設計の段で決めた事項」3・「Performance & Scalability」・「Open Questions / Risks」3・「Testing Strategy」の「性能」

## 設計のよい点

1. **時間の扱いが 1 か所で、1 フレーム遅れない**: 時間・待ち方・速さの形・ID の読み手を `areka-sakura` の `timed_directive_of` 1 つにし、compile と受け口の両方が呼ぶので、台本が待つ長さと窓が動く長さが食い違わない。値は dola の直接の変化（`start_direct`・`stop_variable`・`conclude_tagged`）で合図の `fire_time` から数え、相 15b の中で `FrameTime` で刻んで同じ相で書く。補間の式を手で書かず、時刻を差し込む決定論の試験で全部の分かれ道を固められる。コードの口（`DirectRequest.from: None` が見積もりの値から始め直す・`tag: u64` での終わりへの飛ばし・`range` での丸め）も設計どおりにある。
2. **今の流れと境界を崩さない**: `apply_move_directive` を `resolve_move_destination` と `land_move` に分け、瞬時の働きと `move_applied` の記録を変えない。区切りは `--event=` を書いた台本の位置にだけ置き、kanade は今の `ResolveChoice` と同じ道で `ReleaseWait` を返す。「イベントを送り、返った台本を再生する」の流れにベースウェアのモードを足していない。

## 最終判断

- **判断: GO（指摘 1 と 2 の設計の直しを、設計の議論で決めることが条件）**
- **理由**: 層の向き・時間の持ち方・要件の辿りは整っていて、実装の道筋ははっきりしている。指摘 1 と 2 はどちらも設計の範囲の書き足し（wintf の上げの道の扱いと、区切りを解く札の形）で直せ、作りの土台は変わらない。指摘 3 は測りの順と代わりの形を決めれば足りる。
- **次の手順**:
  1. 設計の議論（`/kiro-design-discussion window-timed-directives`）で 3 件を議題にし、design.md を直す。
  2. 直した後、`/kiro-spec-tasks window-timed-directives` でタスクを作る。指摘 3 の測りは最初のタスクに置く。

# Brief: dwrite-metrics-cache-cap

## Problem
字の幅の控え（`crates/areka-emo-text/src/draw_metrics.rs` の `DWriteMetrics::cache`）は、文字の場所（スコープ × 普通のバルーン／箱）ごとに 1 つずつあり、場所をまたいだ上限が無い。場所 1 つの表は話した字の種類だけ伸び、場所の数にもコードの上限が無い。ゴーストが多くの字を話し、多くのスコープや箱を使うと、控えの合計が private のヒープの底の 10 % を超えうる。

## Current State
- `build_actor_render` が場所ごとに `DWriteMetrics::new_shared` を呼び（`actor_decoration.rs`）、`new_shared` が表を新しく作る。`ActorRender` が `metrics` を持ち、`TextLayerRuntime::surfaces: HashMap<PlaceKey, ActorRender>` に場所ごとに並ぶ（`actor.rs`）。共有するのはフォント候補の台帳だけで、それも場所ごとに作る。
- 台詞の切れ目の `sync_talk` は、既定の鍵の 1 スカラーの成功した字を残し、ほかを捨てる。表ごと消えるのは `ActorRender` を捨てるとき（再追従・スコープを忘れるとき）だけ。
- 1 件は約 65 バイト（表の伸びの直後は最大約 120 バイト）。割り当て済みの字（Unicode 15.1・私用の領域を除く 149,813 字）を全部測ると、場所 1 つで約 9.3〜17.1 MB、場所 2 つで約 18.6〜34.3 MB（`idle-memory-growth` の走りの private の底 246.4 MB の 7.5〜13.9 %）。場所 3 つなら下の端でも 10 % を超える。
- 待機の増えの元ではない。emo2 の走りで使われた場所は 2 つで、トークの繰り返しでは増えない。待機では 2 つの合計で約 0.89 KB/トーク伸び、話す字の種類が尽きれば止まる。
- 根拠は `.kiro/specs/completed/idle-memory-growth/results/record.md` の「溜まりの分けと枝の決め（タスク 4.4）」の A-3 の行と、10 % の決まりの当て方。

## Desired Outcome
- 字の幅の控えが、場所をまたいだバイトの合計（または件数）で上限を持つ。場所が増えても、話す字が多くても、控えの合計が上限を超えない。
- 上限に届いたときに捨てた字は、次に要るとき測り直すだけで、描画の結果（字の送り幅とインク）が変わらない。
- 決定論テストで、多くの場所・多くの字で測り続けても上限を超えないことと、捨てた字を測り直しても同じ値になることを固定する。

## Approach
候補は 2 つあり、要件・設計の段で選ぶ。
1. 表を場所をまたいで 1 つに共有し（フォント候補の台帳と一緒に）、その 1 つに上限を持たせる。場所の数に比例して伸びる形そのものが消える。
2. 場所ごとの表は今のまま、全体の合計を数える欄を共有して、上限を超える間はどこかの表から捨てる。
既定の鍵の 1 スカラーの字を `sync_talk` がわざと残す理由（測り直しの重さ）を保つ形を選ぶ。

## Scope
- **In**: `DWriteMetrics` の表の持ち方と上限、`actor_decoration.rs` の作り方、兄弟のテスト。
- **Out**: 字の測り方そのもの（DirectWrite の呼び方）、縦書きや括弧の扱い、フォント名の引き直し。

## Boundary Candidates
- 控えの表の持ち主（場所ごとか共有か）
- 上限に届いたときの捨て方

## Out of Boundary
- 文字の場所の数え方（スコープや箱の決まり）
- 待機のメモリの増えの調べ（`idle-memory-growth`）

## Upstream / Downstream
- **Upstream**: `emo-text-dwrite-fidelity`（完了済み・今の測り方）
- **Downstream**: なし

## Existing Spec Touchpoints
- **Extends**: なし（新しい spec）
- **Adjacent**: `areka-emo-text` の文字層を触る spec（同じウェーブに置くなら直列）

## Constraints
- 区分 B（バグ）・v0.2.0（リリースの前に必ず終える・最優先＝2026-12-07 開発者）・`windows-rs-migration` より前に着地させる・規模 S〜M。
- 描画の結果を変えない。測り直しが待機の CPU を上げないことを確かめる（`idle-cpu-load` の判定の道具で）。

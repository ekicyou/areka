# Design Document

## Overview

**目的**: 台本が置いたバルーンを利用者がずらした後、拡大率の違うモニタへ移っても、キャラクターから見た位置が同じ見た目のまま残るようにする。

**使う人**: 拡大率の違うモニタを 2 枚以上使う利用者。

**変わること**: 今は、キャラクターの窓で位置の差の全体に比を掛け、バルーンの窓で標準の差をもう一度足す。これを「窓の大きさを変える前にずらしを求め、変え終えた後に標準の位置から組み直す」形に替える。あわせて、拡大率の処理が後のフレームに回っている間に届いた台本の命令などを、処理が終わったフレームで当てる。

この文書は `main` のコードを読んで書いた。直した後の動きは、テストと 2 枚のモニタの実機で確かめた（`research.md`）。「模型」と書いた数は、式を Python に写して計算したもので、コードの写し間違いがあれば外れる。

以下、`placement/`＝`crates/areka-placement/src/`、`runtime/`＝`crates/areka-runtime/src/`、`present/`＝`crates/areka-emo-present/src/` と略す。

### Goals
- 例の a〜h と右の表の「直した後」の値にする。窓の順とフレームの分かれ方で 1 px も変わらない。
- 待ちの間に届いた操作の結果を、待ちの後に届いたときと同じにする（2.6）。
- 追従の値（`BalloonFollow`）は 1 つの組のままにする。

### Non-Goals
- バルーンの枠が見えない件（`balloon-dpi-switch-redraw`）、切り替えの跳ね（`dpi-transition-two-tick-bounce`）。
- 表示倍率の設定を変えたときの位置の決まり、位置の記憶の形。
- 台本が置いていないバルーンの、キャラクターだけが移った間の位置。

## Boundary Commitments

### This Spec Owns
- 拡大率の相で、台本のバルーンのずらしを求める所と組み直す所。
- 窓の「反映ずみの拡大率」と「後から届く大きさ」の控えと、それを読む口。
- 処理の待ちの間に届いた、バルーンを置き直す操作の列。
- 比を掛けるときの元のずらし（丸める前）の控え。
- 利用者がドラッグ中のバルーンを、随伴と画面の内への補正から外す決まり（`balloon_dragged`）。

### Out of Boundary
- 標準の位置の式（`placement/resolver.rs` の P5）と、比の掛け方・丸め（`placement/follow/offset_space.rs`）。
- 整合待ちの札（`DpiSyncHold`）を付け外しする条件と上限。
- 台本が置いていないバルーンの追従（`runtime/frame/balloon_offset_follow.rs`・`placement/follow/keyword_base.rs` の計算）。
- 方向ごとの値の選び方（`balloon-directional-offset-keys`）と、面の番号の選び方（`balloon-canon-residue`）。

### Allowed Dependencies
- 依存の向きは emo-present → placement → runtime のまま。placement は表示層を呼ばず、runtime が大きさを渡す。
- 新しい外部の crate は足さない。

### Revalidation Triggers
- `resolve_scopes`・`install_balloon` の引数か、`BalloonFollow` の値の意味が変わるとき。
- 拡大率の相の中の順（関門 → ずらしを求める → 反映 → 組み直し → 上限の解き直し → 列を当てる）が変わるとき。
- バルーンを置き直す操作の入口が増えるとき（「待ちの間に標準を解く所」の表へ足す）。
- `NativeExtent` か、窓の大きさの決め方が変わるとき。

## Architecture

### 今の作りと原因

標準の位置 `S` は、2 つの窓の大きさとキャラクターの窓の `DPI` から `resolve_scopes`（`placement/reseed.rs:378`）が解く。追従の値を `O`、利用者のずらしを `U = O − S`、キャラクターの比を `k` とする。今の外れは、どれも**窓の大きさと `DPI` が違う時点の値のまま混ざる**ことから起きる。

| 外れ | 混ざり方 |
|---|---|
| 例の b（−585） | `k` を掛けた `O` に、`k` を掛ける前の標準からの差を足す |
| 例の c・e（待ちのとき）・右の 400 | 新しい `DPI` と古い幅で解き、「新しい `DPI` で測った」と基準（`OffsetBase`）に書く。続くキャラクターの処理は `k` を掛けない |
| 待ちの間の初期化など（2.6） | 上と同じ。台本の無いバルーンも通る |

### 主な決め

1. **ずらしは変える前の材料で求め、変えた後の材料で組み直す。** 拡大率の相の前後で、台本のバルーンだけ `O' = S(後) + round(k × U)` とする。動かしていなければ `O' = S(後)`。ループの中の比の計算と窓の書き込みは変えない。
2. **標準を解く拡大率は、窓の `DPI` ではなく「反映ずみの拡大率」にする。** `running_scope`（`reseed.rs:592`）の 1 か所で読み替えるので、標準を解くすべての所と、基準に書く `DPI` が、窓の大きさと同じ時点の値になる。
3. **待ちの間の操作は列に預け、待ちが終わったフレームで当てる。** 1 つずつ直す代わりに入口で預けるので、結果は待ちの後に届いたときと同じになる。決め 2 だけでは足りない（下の「なぜ預けるか」）。
4. **見えていない窓の大きさは、届く前に計算して解く。** 元の大きさ（`NativeExtent`）× 新しい倍率は相の中で分かる。窓には書かず、標準を解くときだけ使う。
5. **元のずらしを控え、比はいつもそれに掛ける。** 丸めた値に次の比を掛けると、往復で 1 px を超えることがある（400% → 100% → 400% で 2 → 1（0.5 の四捨五入）→ 4）。

### 例の値での流れ（左・ずらし 10・100% → 150%）

| 場面 | 前の材料と `U` | 後の材料と `O'` |
|---|---|---|
| b・c（同じフレーム） | S(400, 300, 100%)＝−300、U＝10 | S(600, 450, 150%)＝−450、＋15 で **−435** |
| d の 1 フレーム目（h と同じ） | 同上 | S(600, 300, 150%)＝−300、＋15 で **−285** |
| d の 2 フレーム目 | S(600, 300, 150%)＝−300、U＝15 | S(600, 450, 150%)＝−450、＋15 で **−435** |
| e の 1 フレーム目（f と同じ） | S(400, 300, 100%)＝−300、U＝10 | S(400, 450, **100%**)＝−450、＋10 で **−440** |
| e の 2 フレーム目 | S(400, 450, 100%)＝−450、U＝10 | S(600, 450, 150%)＝−450、＋15 で **−435** |

e の 1 フレーム目は、キャラクターの `DPI` が後から変わる場合も、`DPI` は変わっていて札で待つ場合も、反映ずみの拡大率が 100% なので同じ値になる。

### なぜ預けるか

反映ずみの拡大率で解くだけなら、台本のバルーンは決め 1 の組み直しで正しくなる。しかし次は直らない。

- **台本の無いバルーン**: キャラクターが先に進み、バルーンが札で待つ間に初期化すると −300（幅 300）に据わる。その後に幅が 450 になっても直す所が無く、キャラクターに 150 px 重なる。待ちの後なら −450 である。
- **待ちの間に初めて台本の値を持つ、動かしたバルーン**: 比だけで動いてきた位置に、台本のバルーン用の差がもう一度足される。
- **動かしたバルーンの面が替わり、標準だけが替わるとき**: 追従の値は動かない決まりなので、差し引きの相手が途中で替わる。

模型で列を外すと、2.6 の 51,200 件のうち 9,670 件が外れた。列を使うと 0 件だった。

預けると、操作が画面に出るのは待ちが終わるフレームになる。待ちの上限は 30 フレーム（`DPI_SYNC_HOLD_MAX_FRAMES`）で、60 Hz なら 0.5 秒である。

### 全体の形

```mermaid
sequenceDiagram
    participant Gate as DPI gate
    participant Shift as ScriptShiftRebuild
    participant Basis as LayoutBasis
    participant Loop as rescale_windows
    participant Queue as WaitingBalloonOps
    Gate->>Shift: windows that proceed
    Shift->>Basis: solve standards with old sizes and old DPI
    Shift->>Basis: mark proceeding windows as settled
    Loop->>Loop: ratio and window sizes
    Loop->>Basis: note sizes that will land later
    Shift->>Basis: solve standards with new sizes and new DPI
    Shift->>Shift: rebuild offset and place balloon
    Queue->>Queue: apply stored operations when no window waits
```

1 フレームの後ろの相（取り出し・報告寸の突合・再スナップ・移動）の順は変えない。

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 言語・ECS | Rust 2024・`bevy_ecs` | 窓の Component に控えを持つ | 新しい依存は無い |
| 記録 | `tracing` | 情報・警告 | `logging.md` に従う |

## 待ちの間に標準を解く所

`resolve_scopes` を通るか、基準に `DPI` を書く所をすべて数えた。

| 入口 | 場所 | 待ちの間の扱い |
|---|---|---|
| `\![set,balloonoffset]`・`\![set,balloonalign]` | `placement/script_balloon.rs:343`・`:429`（呼び手 `runtime/frame/drain_resnap.rs:402-411`） | 預ける。バルーンをドラッグ中なら今と同じく値だけ替える |
| バルーン位置の初期化（台本・メニュー・近道） | `placement/reset_balloon_pos.rs:68`（`drain_resnap.rs:394`・`crates/areka/src/menu/reset_balloon_pos_frame.rs:40`・`shortcut.rs:93`） | スコープごとに預ける。待っていないスコープはその場で戻す |
| バルーンの面・バルーンの切り替え | `placement/face_windowposition.rs:80`（`runtime/frame/balloon_face.rs:66`。切り替えは `switch.rs:855` から同じ口） | 預ける |
| シェルの切り替え | `placement/reseed.rs:77`・`:82` | バルーンを据える所だけ預ける。揃え方の入れ替えは今のまま |
| 台本の値の着地 | `script_balloon.rs:542` | 預けない。反映ずみの拡大率で解き、続く組み直しが新しい大きさへ合わせる |
| バルーンの大きさの着地 | `script_balloon.rs:650-651`（`runtime/frame/scale_text.rs:311`） | 待つ窓の報告は取り出されない（`scale_text.rs:267`）。片方だけ待つときは反映ずみの拡大率で解く |
| ドラッグ中・離したときの基準 | `placement/follow/balloon_drag.rs:115`・記憶の分は `:286` | 反映ずみの拡大率で書く。今は新しい `DPI` を書くので、次の比が掛からない |
| キーワードの位置の出し直し | `placement/follow/keyword_base.rs:143` | 待つのがキャラクターなら大きさが変わらないので起きない。バルーンだけが待つときは今と同じに出し直す。台本のバルーンは、続く組み直しが標準で据える |
| 表示倍率の変化 | `placement/reseed_scaling.rs:92`・`runtime/frame/display_scaling.rs:106` | 今も待ちが終わるまで始まらない |
| シェルの切り替えの後の連動の読み直し | `runtime/frame/display_scaling.rs:239` | 待ちの間も `rescale_windows` を呼ぶが、書くのはバルーンの大きさだけである。札のある窓は飛ばし、札が外れるフレームに拡大率の相が描く（`relink_held`）。続くシェルの操作（預けた分）が据え直すので、最後の位置は合う |
| 上限による解き直し | `runtime/frame/dpi.rs:436` | 今も札のある窓を外す |
| スコープの追加 | `placement/scope_add.rs:163-184` | 足す窓だけを主モニタの拡大率で解く。待っている窓の値は読み書きしない |
| 面の値の差（隣の spec） | `settle_surface_offset`（未実装） | 向こうの設計がキャラクターの札で見送る。拡大率の相の後に当たる |

## File Structure Plan

文書の中の行数と行番号は、着手前の `main` のものである。

### 新しいファイル

```
crates/areka-placement/src/
├── layout_basis.rs                  # 反映ずみの拡大率・後から届く大きさの控えと読み口・待ちの判定
├── layout_basis_tests.rs
├── waiting_balloon_ops.rs           # 待ちの間の操作の列（預ける・当てる・値だけ当てる）
├── waiting_balloon_ops_tests.rs
├── waiting_balloon_ops_drag_tests.rs      # 待ちの間のドラッグ
├── waiting_balloon_ops_sequence_tests.rs  # 預けた後に材料や面の大きさが替わる場面
├── follow_keyword_base_late_tests.rs  # 後から届く大きさと、言葉で決めた位置の出し直し
├── script_balloon_rescale.rs        # ずらしを求める・組み直す・元のずらしの控え
├── script_balloon_rescale_tests.rs
├── balloon_settled.rs               # 置いた側の控え（隣の spec が先に入っていれば作らない）
└── balloon_settled_tests.rs
crates/areka-parsers/src/balloon/
└── face_pair.rs                    # 側の型 BalloonDirection だけ（隣の spec が先に入っていれば作らない）
crates/areka-emo-present/src/
└── presenter_drawn_extent_tests.rs  # 大きさの照会
crates/areka-runtime/src/frame/
├── drawn_extent_tests.rs            # 照会の受け渡し
├── dpi_balloon_rescale_test_support.rs  # 足場
├── dpi_balloon_rescale_tests.rs     # 左右の例の表・center・順とフレーム・往復・書き込みの回数
├── dpi_balloon_hidden_tests.rs      # 大きさが後から届く・初めて表示する前
├── dpi_balloon_first_show_tests.rs  # 初めて表示する前
├── dpi_balloon_drag_tests.rs        # ドラッグ中と離したとき
├── dpi_balloon_wait_tests.rs        # 待ちの間の操作
├── dpi_balloon_wait_sequence_tests.rs  # 預けた後に材料や面の大きさが替わる場面
├── dpi_balloon_wait_matrix_tests.rs    # 隠れた窓・拡大率がもう一度変わる・初めて表示する前との組み合わせ
├── dpi_balloon_two_scope_tests.rs      # 左右が自動のスコープが 2 つある場面
├── dpi_balloon_zoom_tests.rs           # 表示倍率と合計の上限
└── dpi_balloon_writes_tests.rs         # 書き込みの回数・材料が無い席・記憶への書き込み
```

### 変えるファイル

| ファイル（今の行数） | 変えること |
|---|---|
| `placement/reseed.rs`（653） | `running_scope` が拡大率と大きさを `layout_basis` から読む。`resolve_scopes` に `SideRule`。`StandardScope` に置いた側。`install_balloon` に側と経路の引数。シェルの切り替えのバルーンの部分を 1 つの関数に出す |
| `placement/script_balloon.rs`（707） | 入口で預ける。`reanchor_after_balloon_resize` の仮の標準の直し方 |
| `placement/reset_balloon_pos.rs`（116）・`face_windowposition.rs`（112） | 入口で預ける。1 スコープ分を関数に出す |
| `placement/follow/balloon_drag.rs`（545） | 反映ずみの拡大率で基準を書く。預けた操作の値だけを当て、元のずらしの控えを外す |
| `placement/follow/keyword_base.rs`（182） | バルーンの大きさの読み先と、解いたときと同じ大きさの着地では出し直さない決まり |
| `placement/seat_windows.rs`（261）・`lib.rs`（662）・`scope_add.rs`（294） | 起動と足した窓に側の控えを据える（隣の spec が先なら不要）。`lib.rs` はモジュールの宣言も |
| `placement/reseed_scaling.rs`（118） | `install_balloon` の引数 |
| `runtime/frame/dpi.rs`（607） | 通った窓を処理する部分を関数に出し、下の順で呼ぶ。`ScaleReportSource` に大きさの照会を足す |
| `runtime/frame/rescale.rs`（140） | 引数 `reanchor_script` と、それで呼ぶ据え直しを無くす。窓ごとの終わりに後から届く大きさを控える |
| `runtime/frame/scale_text.rs`（373） | 前の大きさに控えの値を使う。控えを外す |
| `runtime/frame/display_scaling.rs`（470）・`timed_look.rs`（159） | `rescale_windows` の引数を減らす。`VisibleOrHidden` に照会の受け渡し |
| `present/presenter/read.rs`（332） | 今の `DPI` で描くときの窓の大きさの照会 |
| `present/presenter/refresh.rs` | `resize_hidden` の大きさの計算を、照会と共有する関数に出す。動きは変えない |
| `placement/follow/drag_follow.rs`・`follow/window_move_balloon_limit.rs`・`balloon_lock.rs` | ドラッグ中のバルーンを随伴と画面の内への補正から外す。判定は `balloon_dragged` |
| `placement/config.rs`・`resolver.rs` | `ScopeConfig.balloon_kept_side`。左右を決める部分を `placed_direction` に出す（式は同じ） |
| `placement/spawn.rs`・`follow.rs` | `BalloonKeywordBase.late`。`rederive_keyword_on_unwritten_landing` の公開 |
| `placement/diag.rs`・`present/presenter.rs` | コメント・モジュールの宣言 |
| `crates/areka-session/src/ghost_session.rs` | `SeatWindowsSeed.balloon_settled` を渡す |
| `crates/areka-parsers/src/balloon/mod.rs` | `face_pair` を公開する（隣の spec が先なら不要） |

`switch.rs`（937）は、材料の入れ替えを `swap_balloon_author_dpi` の呼び出しに替えるだけで、行は増やさない。`drain_resnap.rs`（976）・`script_balloon_apply_tests.rs`（925）・`frame_test_support.rs`（964）には足さない。テストの本体は兄弟のファイルに置く。コードのコメントとテスト名に `.kiro` の文書や番号を書かない。

## Requirements Traceability

| Requirement | Summary | Components | 決まり |
|---|---|---|---|
| 1.1, 1.2, 1.3 | 両方の窓が変わったとき | ScriptShiftRebuild, LayoutBasis | 決め 1・2 |
| 1.4 | 端数 | ScriptShiftRebuild | `rescale_follow_offset` を使う |
| 1.5 | 左右の側を保つ | SettledSide | 側を保つ条件 |
| 1.6 | 往復 | ScriptShiftRebuild | 元のずらしの控え |
| 2.1, 2.5 | 片方だけ | ScriptShiftRebuild | 反映ずみの拡大率が `k` を決める |
| 2.2, 2.3 | 大きさが後から届く | LateExtentNote, LayoutBasis | 後から届く大きさ |
| 2.4 | 初めて表示する前 | ScriptShiftRebuild, LateExtentNote | 仮の標準 |
| 2.6 | 待ちの間の操作 | WaitingBalloonOps | 決め 3 |
| 3.1, 3.2 | 動かしていない台本のバルーン | ScriptShiftRebuild | `O' = S(後)` |
| 3.3 | 台本の無いバルーン | ScriptShiftRebuild | 対象にしない |
| 3.4 | 面・バルーンの切り替えの大きさ | LateExtentNote | `reanchor_after_balloon_resize` を今の場面で残す |
| 3.5 | 表示倍率 | ScriptShiftRebuild | 表示倍率の相は変えない |
| 3.6 | ドラッグ中 | ScriptShiftRebuild, LayoutBasis | ドラッグ中は組み直さない |
| 3.7 | 記憶 | WaitingBalloonOps | 組み直しは記憶を書かない |
| 4.1 | 書き込みの回数 | DpiPhase | 同じフレームの指令の合流 |
| 4.2 | 材料が足りない | ScriptShiftRebuild | Error Handling |
| 5.1, 5.2, 5.3 | テスト | DpiPhase | Testing Strategy |
| 5.4 | 実機 | 開発の作業 | Testing Strategy |

## Components and Interfaces

| Component | Layer | Intent | Req | ファイル |
|---|---|---|---|---|
| LayoutBasis | placement | 標準を解く拡大率と大きさを、窓の状態と同じ時点にそろえる | 1.1–1.3, 2.1–2.6, 3.6 | `layout_basis.rs`・`reseed.rs` |
| ScriptShiftRebuild | placement | ずらしを求め、組み直す | 1.1–1.6, 2.1–2.5, 3.1–3.6, 4.2 | `script_balloon_rescale.rs`・`script_balloon.rs` |
| WaitingBalloonOps | placement | 待ちの間の操作を預け、終わりに当てる | 2.6, 3.7 | `waiting_balloon_ops.rs`・各入口 |
| SettledSide | placement | 置いた側を控え、動かしたバルーンで保つ | 1.5 | `balloon_settled.rs`・`reseed.rs` |
| LateExtentNote | emo-present・runtime | 後から届く大きさを出し、着地で片付ける | 2.2–2.4, 3.4 | `read.rs`・`rescale.rs`・`scale_text.rs` |
| DpiPhase | runtime | 上の部品を決めた順で呼ぶ | 4.1, 5.1 | `frame/dpi.rs` |

### placement

#### LayoutBasis

```rust
/// 窓の大きさと追従の値に反映し終えた拡大率（ゴーストの窓ごと）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct SettledDpi(DPI);

/// 拡大率の相で決まったが、まだ窓に届いていない大きさ（ゴーストの窓ごと）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct LateExtent {
    size: SizeI,
}

pub(crate) fn layout_dpi(world: &World, window: Entity) -> Option<DPI>;
pub fn layout_size(world: &World, window: Entity) -> Option<SizeI>;
/// 札のある窓を大きさの突合が見送るときに、窓の今の面を控える。
pub fn note_held_face(world: &mut World, window: Entity);
pub fn note_settled_dpi(world: &mut World, window: Entity);
pub fn note_late_extent(world: &mut World, window: Entity, drawn: Option<SizeI>);
/// スコープのどちらかの窓に札があるか、`DPI` が反映ずみの拡大率と違う。
pub fn scope_waits(world: &World, windows: &GhostWindows, scope: usize) -> bool;
```

- `scope_waits` は札を先に見る。札があれば待っている。札が無く `SettledDpi` も無い窓は、窓の `DPI` を反映ずみとみなし、待っていないとする。拡大率の相を 1 度も通っていない窓（起動の直後・相を回さない単体テスト）は今と同じ動きになる。
- `SettledDpi` を書くのは拡大率の相だけで、関門を通った窓に、ずらしを求めた後・窓の処理の前に書く。前に書くと、前の材料で解けなくなる。
- `DPI` は、メッセージの処理がフレームの間に書く（`crates/wintf/src/ecs/window_proc/window_pos.rs:394`）。メニューなどは相の外で走るので、札がまだ付いていない間も `scope_waits` が真になるように、札と拡大率の違いの両方を見る。
- `running_scope` は、解く拡大率を `layout_dpi`、解く大きさを `layout_size` にする。作業領域を選ぶ矩形（`char_rect`）は今の窓のまま。`SizeSource::Balloon` で渡した大きさは `layout_size` より優先する。預けた操作のあるスコープでは、キャラクターの大きさを、最初の操作が届いたときの面の大きさに直して読む（`char_size_before_waiting_ops`）。待ちの終わりの組み直しが、後から替わった面の幅で標準を解かないためである。直した大きさは、そのスコープ自身を解くときだけ使う。ほかのスコープを解くときは今の大きさを使う（左右が自動のスコープの側を、もう出ていない面の幅で決めないため）。
- `LandedFace` は、`layout_size` が映している面（絵の元の大きさと、その絵の作者の `DPI` の組）で、`note_late_extent` が書く。作者の `DPI` は、バルーンの窓だけ席の材料から引く。`HeldFace` は、札のある窓を大きさの突合が見送るたびに `note_held_face` が書く、窓の今の面である（待たなければ、その突合で大きさが着いていた面）。`note_late_extent` が外す。`solve_with_sizes` の間だけ、`layout_size` は与えた窓（バルーンとキャラクター）の大きさを返す（預けた操作を、届いたときの 2 つの窓の面の大きさで解くため）。
- `note_late_extent` は、`drawn` が窓の今の大きさと違えば `LateExtent` を付け、同じか `None` なら外す。

#### ScriptShiftRebuild

```rust
/// 相の前に求めた、席の台本のバルーンの標準とずらし。
pub struct ScriptShifts { /* スコープごと: 前の標準・ずらし・反映ずみの拡大率・2 つの大きさ・対象か・キーワードの材料の有無 */ }

pub fn capture_script_shifts(
    world: &World, seat: GhostSeatId, proceed: &BTreeSet<usize>) -> ScriptShifts;
pub fn rebuild_script_balloons(
    world: &mut World, seat: GhostSeatId, shifts: ScriptShifts, route: PlacementRoute);

/// 比を掛ける元のずらしと、それを掛けて据えたずらし（キャラクターの窓の控え）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
struct UserShiftOrigin {
    origin: OffsetBase,   // 元のずらしと、それを決めた拡大率・表示倍率
    placed: OffsetBase,   // 直前の組み直しで足したずらしと、そのときの拡大率・表示倍率
}
```

**対象**: 台本の値があり、関門を通った窓を持つスコープ。バルーンをドラッグ中なら外す。動かせない指定で効かないドラッグ（`balloon_drag_held` が真）は外さない。

**組み直し**（対象ごと）:

1. 前後で反映ずみの拡大率と 2 つの大きさが同じなら、何もしない。動かしておらず、ほかのスコープの幅で標準が替わったときだけ、新しい標準で据える。
2. 利用者が動かしていれば、元のずらしを選ぶ。求めた `U` と拡大率・表示倍率が `placed` と同じなら `origin` を使い、違えば `U` を新しい元にする。
3. 元のずらしに `rescale_follow_offset` で比を掛け、`S(後)` に足す。追従の値と基準を、その値・反映ずみの拡大率・今の表示倍率で入れる。
4. 動かしていなければ `S(後)` で据える。`BalloonKeywordBase` は、相の前に在ったときだけ付け直す（`reseed_for_scaling` と同じ決まり）。
5. 着地の前の印（`ScriptBalloonUnsettled`）があれば、仮の標準を `S(後)` にする。
6. 標準の大きさの控えも書く（`write_standard_sizes`）。次の表示倍率の変化が、今の大きさから解くためである。

守ること:

- `UserShiftOrigin` は 2 つ目の追従の値でも、標準の側の材料でもなく、丸める前のずらしの写しである。「追従の値は 1 つの組」「標準の側の材料は `BalloonSettled`」という隣の spec の決めには反しない。ほかの書き手が位置を変えると `U` が `placed` と合わなくなり、使われなくなる。ドラッグだけは、同じ値に離しても決め直すので（要件の用語）、基準を書く所で外す。面の値の差は `O` と `S` の両方に同じだけ入るので、`U` は変わらない。
- 対象でない台本のスコープは、普段は触らない。`none` で動かしていないバルーンの側だけは、ほかのスコープの幅で替わりうる（P2）。相の前後で標準が違えば、新しい標準で据える（バルーンをドラッグ中なら外す）。これで、スコープごとにフレームが分かれても 3.1 を満たす。
- 台本の無いスコープは求めも組み直しもしない。ループの中の `rescale_balloon_follow_offset` がそのまま決める。
- 組み直しの書き込みの経路は、呼び手の `DpiReproject` にする。今の据え直しは `Restore` で、画面の外へ出るのを防ぐ見張りが掛からない。ループの中でキャラクターに随伴したときの見張りと、同じ条件になる。見張りと押し戻しは表示の位置だけを変え、追従の値は変えない。

**`resolve_after_dpi` との関係**: 組み直したスコープは基準が今の拡大率になるので、`cap_moved` が偽になり、二度解かれない。動かしていないバルーンは組み直しが既に標準で据えている。台本の無いバルーンの判定は今と同じである。

**`reanchor_after_balloon_resize`**: 呼ぶのは報告寸の突合だけになる。式は変えない。仮の標準だけは、`S(after)` で置き換えず `S(after) − S(before)` を足す。置き換えると、同じフレームで先に着いたキャラクターの幅の差が、着地のときに失われる。

#### WaitingBalloonOps

```rust
#[derive(Component, Debug, Default)]
pub struct WaitingBalloonOps {
    /// 操作・届いたときの席の材料・待たなければそのとき 2 つの窓の大きさが映していた面（元の大きさと作者の DPI）。
    ops: Vec<Waiting>,
    /// 預けた面の値のうち、席の材料にまだ入っていない最後のもの。
    kept_face: Option<(WindowPosition, WindowPositionRaw)>,
}

enum WaitingBalloonOp {
    Script { command: Command, landed: bool },
    Reset { trigger: BalloonResetTrigger, side_auto: bool },
    Face { wp: (WindowPosition, WindowPositionRaw), side_auto: bool },
    /// `restored` はそのスコープのずらしの鍵だけ。
    Shell { restored: Vec<(PersistKey, String)>, side_auto: bool },
}

/// 席の材料が入れ替わる前の写し（今の位置を据えた材料。待つスコープのキャラクターの窓）。
#[derive(Component, Debug, Clone)]
pub(crate) struct BasisBeforeSwap(DefaultPlacementBasis);

/// 席の材料の作者の DPI を入れ替え、面の windowposition を空ける。待つスコープには先に写しを控える。
pub fn swap_balloon_author_dpi(world: &mut World, seat: GhostSeatId, author_dpi: u16) -> Option<u16>;

/// 待ちの終わったスコープの列を、届いた順に当てて空にする。
pub fn apply_waiting_ops(world: &mut World, seat: GhostSeatId);
/// 列の操作から、位置に関わらない分（台本の値・面の材料・画面の内に保つ指定）だけを当てて空にする。
pub(crate) fn apply_waiting_values(world: &mut World, seat: GhostSeatId, scope: usize);
```

- 預けるのは各入口の先頭で、`scope_waits` が真のときと、列に操作が残っているスコープのときだけ。後者は、待ちやドラッグによらず後の操作も列に続ける（追い越しを防ぐ）。列が空でバルーンをドラッグ中なら、台本の命令は預けずに値だけを入れる。左右が自動で決まるスコープ（`none`）は、ほかのスコープの幅で側が変わるので、席のどれかのスコープが待っていれば預け、全部の待ちが終わったら当てる。面の `windowposition` は「前と同じ値なら何もしない」の判定より前に預ける。待ちの間に A → B → A と替わったとき、最後の A が落ちないようにするためである。
- 当てるときは、入口から出した 1 スコープ分の同じ関数を呼ぶ。呼ぶ前に、席の材料とバルーンの面の大きさを、その操作が届いたときのものにする。面の大きさは、今の大きさを、面どうしの見た目の大きさの比（元の大きさ ÷ 作者の `DPI`）で直して求める。札で待つバルーンの窓に、見送った面（`HeldFace`）があれば、預けるときにそれを控える。同じフレームの中で絵より後に届いた操作は、前の面のまま控える。操作の間で面の大きさが違えば、大きさが着いたときと同じ据え直しを挟む。キャラクターの面も操作ごとに控え、同じ比で直した大きさで解く。操作の間と列の終わりでキャラクターの面が替わる所では、待ちの後に大きさが着いたときと同じく、言葉で決めた位置だけを出し直す（台本のバルーンは据え直さない）。終わったら席の材料を今のものへ戻し、`kept_face` を入れる。
- **待ちの間に、大きさの違う面へ替わるとき**: 台本が無く、動かしていないバルーン（初期化を預けたものを含む）は、届いた大きさの標準に置く（2.3）。待ちの後に同じことをすると、大きさが着いても据え直されず、前の大きさの標準に残る（この spec の前からの動き・3.3）。このため、この組では 2.6 の比べと位置が違う。左・150%・幅 300 → 340 の面で、待ちの間は −480、待ちの後は −420（60 px 重なる）になる。`center`・`bottom` でも同じ種類の差が出る。この例外は、台本の値が無い間の初期化・面・シェルの、バルーンの大きさだけに当てる。キャラクターの大きさは、どの操作でも、届いたときの面の大きさで解く。descript が右に置くバルーンを待ちの間に初期化し、同じ待ちの中でキャラクターが幅 500 の面へ替わると、150% で (600, 0) になる。キャラクターの今の幅で解くと (750, 0) になり、待ちの後に同じことをした席と 150 px 違う。台本のバルーンへの操作と、台本の値を初めて持たせる命令は、届いたときの面の大きさで当てる（左・150%・幅 300 → 340 で、右揃えの命令は 615、`balloonoffset,8,-6` は −483）。
- **面の大きさの着地は預けない**: 列が持つのは、操作と、操作が届いたときの 2 つの窓の面だけである。面の大きさが着いた順は持たない。列を当て終えたら、窓ごとに最後の面だけを、キャラクター・バルーンの順で着いたものとして当てる。このため、同じ待ちの中の別々のフレームで面が替わると、待ちの後に同じことをした席と位置が違うことがある（2.6 の例外）。例（台本が左に置いた、動かしていないバルーン・150%）: 右揃えの命令 → 幅 340 のバルーンの面 → 幅 500 のキャラクターの面が 1 フレームずつ届くと、待ちの間は (750, 0)、待ちの後は (600, 0) になる。`center` の命令 → 幅 500 → 幅 300 のキャラクターの面では、待ちの間は (0, −300)、待ちの後は (150, −300) になる。どちらも、待ちの間の値が、最後に出ている大きさの標準である。左右が自動のスコープが 2 つあるときも同じで、スコープ 1 に操作を預けた後にスコープ 0 のキャラクターの幅が替わると、スコープ 1 のバルーンは待ちの間は 750、待ちの後は −450 になる。札の待ちは実機で 1 フレームなので、着地を列に入れる仕組みは足さない。
- **操作が無く、キャラクターの幅だけが替わるとき**: 拡大率の組み直しは、その時点の大きさの標準に利用者のずらしを足す（1.1）。待ちの後に面だけが替わってもバルーンは据え直されない（3.4）ので、位置は違う（台本の `center`・動かした席で 165 と 90。ずらし 15 はどちらも保たれる）。2.6 が挙げる操作ではないので、そろえない。
- **まだ着いていないキャラクターの面**: 本番のフレームは、拡大率の相 → 指令の取り出し → 大きさの突合の順に進む。絵の大きさは同じフレームの突合で着き、札で見送った窓は札が外れる相が先に大きさを書く。このため、列を当てるときに絵と大きさは食い違わず、そのための扱いは置かない。
- **初期化の記憶**: 記憶のずらしの鍵は、預けるときにその場で消し、置き直しだけを預ける。材料と窓が在るかは預ける前に確かめ、無ければ今と同じ警告を出す。列にある同じスコープの `Shell` の `restored` からも、ずらしの鍵を外す。初期化の後に届いた `Shell` は、記憶を重ねずに当てる。後から消すと、その間に離した位置の記憶が消えるか、初期化したずらしが戻る。
- **作者の `DPI` の入れ替え**: バルーンの切り替えは、席の材料をその場で替える（`runtime/frame/switch.rs:819-832`）。この部分を `swap_balloon_author_dpi` に移し、返した前の値で今と同じ記録を出す。写しが既に在れば上書きしない。`capture_script_shifts` と `rebuild_script_balloons` は、写しの在るスコープを写しの材料で解く。写しは、列を当てるときと `apply_waiting_values` の先頭で外し、当てるときは最初の据え直しの材料にする。各操作は、届いたときの材料で解く（切り替えの前に預けた操作は、前のバルーン・前のシェルの材料）。写しが無いと、古いバルーンに付けたずらしを新しい作者の `DPI` の標準から求めることになり、数十 px ずれうる。
- **ドラッグとの順**: 待ちの間に利用者がバルーンを動かすと、それより前の操作の位置は意味を失う。基準を書く前に `apply_waiting_values` を呼び、値だけを残す。離したときは、台本の分（`script_share`・`balloon_drag.rs:286`）を求める前に呼ぶ。掴んだまま動かさない間は知らせが来ないので、`apply_waiting_ops` も、ドラッグ中（`balloon_dragged`）のスコープでは待ちが残っていても列を当て直さず、`apply_waiting_values` を呼ぶ。動かせない指定で効かないドラッグは、列を当て直す。
- **表示倍率の変化のための材料**（`StandardSizes`）は、預けるときに今の入口と同じ条件で書き、当てるときは書かない。シェルとバルーンの切り替えは、後始末の終わりに採寸の値で書き直す（`runtime/frame/display_scaling.rs:289`）ので、後から書くとそれを消してしまう。
- 戻り値は、預けたら真（「値を持った」「戻せた」）にする。
- 列はキャラクターの窓と一緒に消える。待ちは 30 フレームで終わるので、長さの上限は置かない。

#### SettledSide

`balloon-directional-offset-keys` の決め（「動かしたバルーンの標準は控えの側を保って解く」）に、そのまま従う。

- **控え**: `BalloonSettled { direction, by_auto }`。`by_auto` は `none` で決まった側かを表す。書く口は `record_settled` だけにする。
- **側の答え方**: P5 の左右の判定を `placed_direction(sc, char_center_x, area_center_x)` に切り出し、P5 も `resolve_scopes` も同じ関数を呼ぶ。答えは `StandardScope` に載せ、`install_balloon` が控える。`ScopePlacement` に欄は足さない。
- **保つ条件**: `none` で決まり（`by_auto`）、利用者が動かした印がある窓だけ、控えの側で解く。位置の初期化は `SideRule::Decide` で決め直す。控えの無い窓は今の式で決める。
- **起動と足したスコープ**: 記憶を重ねる前の配置と設定から側を求め、`SeatWindowsSeed` の表と `add_scope_windows` で窓に付ける。
- **f の例**: 左に置いた −290 を右の標準で解くと、バルーンの幅が標準に入らず −290 のまま動かない。側を保つので −440 になる。

### emo-present・runtime

#### LateExtentNote

```rust
// EmoPresenter と ScaleReportSource に足す。trait の既定は None
fn drawn_extent(&self, world: &World, target: TargetId) -> Option<(u32, u32)>;
```

- 窓の `NativeExtent` に、今の `DPI`・表示倍率・タグの倍率を掛けた大きさを返す。式は `resize_hidden`（`present/presenter/refresh.rs:148`）と同じ `scales` と `TagScale::extent` で、後で届く大きさと 1 px も違わない。`&self` で、描く状態は変えない。
- `reconcile_reported_sizes` は、札のある窓を見送るときに `note_held_face` を呼ぶ。
- `rescale_windows` は窓を 1 つ処理するたびに `note_late_extent` を呼ぶ。表示倍率の相とタグの倍率では、見えない窓の大きさもその場で書かれるので、控えは外れる。
- 見えている窓でも控えは要る。待ちの間に面が替わると、表示は新しい倍率で済んでいて、相の再表示は「変わりなし」を返す。大きさは同じフレームの突合で届く。
- `reconcile_reported_sizes` は、控えのある窓では**前の大きさに控えの値を使う**。届いた大きさが控えと同じなら差は 0 で、据え直さない。違う面が届いたら、その差だけを足す（2.3・3.4）。報告が無くても、窓の大きさが `drawn_extent` と同じなら着いたものとして、控えとの差を足してから控えを外す（隠れている間に替わった面の大きさが窓の今の大きさと同じだと、表示は報告を出さないため）。
- キャラクターの大きさが届いても、台本のバルーンは据え直さない。相の中で新しい幅を使って解き終えているためである。
- キーワードの位置は、キャラクターの最初の大きさの変わりで出し直される（`rederive_keyword_balloon_offset`・`keyword_base.rs:62`）。`BalloonKeywordBase` に `late: bool` を足し、`install_balloon` が材料を付けるとき、2 つの窓のどちらかに控えがあれば真にする。
  - **バルーンの大きさの読み先**: 台本の値があるスコープか、`late` が真のときは `layout_size` で読む。それ以外は今と同じく `WindowPos` で読む（3.3）。例: `center`・100% → 150%・バルーンが隠れたまま、キャラクターが幅 750 の面へ替わると、(150, −300) になる。`WindowPos` の古い 300×200 で解くと (225, −200) になり、バルーンの大きさが届いても差が 0 なので直らない。台本の無いスコープに預けた操作があれば、読んだ大きさを最初の操作の面の大きさに直す。
  - **出し直さないとき**: `late` が真で、届いたキャラクターの大きさが控えと同じで、追従の基準の拡大率が反映ずみの拡大率と同じなら、出し直さず材料も残す（初期化の後にもう一度移ると、控えだけが新しい拡大率に替わるため、拡大率も比べる）。隠れている間に替わったキャラクターの面の大きさが窓の今の大きさと同じだと窓は書かれないので、そのときは突合から出し直す。
  - 台本も操作も無いスコープでは `late` が立たず、今と同じに動く。

#### DpiPhase

`dpi_phase_handled` の関門の呼び出し（`dpi_sync::apply_dpi_phase_gate(world, window, now)`。今のテストがこの字を探す）は残し、その後を、窓の並びを引数で受ける関数に分ける。テストはこの関数に並びを渡して、処理の順を決める。

```rust
pub(super) fn settle_proceeding_windows<S: ScaleReportSource>(
    source: &mut S, seat: GhostSeatId, world: &mut World, proceed: &[RescaleWindow]);
```

順は `capture_script_shifts` → `note_settled_dpi`（通った窓） → `rescale_windows` → `rebuild_script_balloons` → `resolve_after_dpi` → `apply_waiting_ops`。通った窓が無ければ `apply_waiting_ops` だけを呼ぶ（待っていた窓が外されて、窓が通らないまま待ちが終わることがあるため）。

キャラクターの随伴・バルーンの大きさ・組み直し・列の置き直しは、同じ窓への指令として積まれ、`coalesce_geometry`（`crates/wintf/src/ecs/window/command.rs:626`）が 1 本に畳む（4.1）。

## 場面ごとの答え

| 場面 | 扱い |
|---|---|
| バルーンだけ・両方が隠れている | `LateExtent` で解き、相のフレームで最後の値にする。着地では動かない |
| 初めて表示する前 | 上と同じ。仮の標準を `S(後)` にするので、着地で違う面が出ても、その差だけが足される |
| 大きさを出せない（`NativeExtent` が無い） | 窓の今の大きさで解く。バルーンは着地で差が足されて合う。動かしていて着地の前なら、キャラクターの差も着地で足される |
| 待ちの間に `DPI` がもう一度変わる | 反映ずみの拡大率は動かないので、最後の拡大率への 1 回の変化になる |
| ドラッグ中に拡大率が変わる | 組み直さない。離した位置と、そのときの反映ずみの拡大率で決める |
| ドラッグ中にキャラクターが動く・面の大きさが変わる | 随伴（据え直しの `Restore` を除く）も画面の内への補正もしない。離したときの補正が内へ戻す。動かせない指定で効かないドラッグには当てない |
| 待ちの間に離す | 離した px は古い拡大率の値なので、その拡大率で控え、待ちの後に比を掛ける |
| シェルだけの表示倍率を変えた後（連携なし） | 標準から離れた分は次の `U` に入る |

## Data Models

位置の記憶の形も、書く値の決め方も変えない。追従の値は `標準の位置 ＋ 利用者のずらし` を 1 つの px の組で持つ。新しい控えは窓の Component だけで、どれも保存しない。

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| 前か後の標準を解けない | そのスコープは組み直さない。比だけを掛けた値で続ける | 今の `script_balloon_reanchor_skipped`（警告・理由つき） |
| 組み直した | — | 今の `script_balloon_reanchored`（情報）。前後の大きさに、前後の拡大率を足す |
| 操作を預けた・当てた | — | 情報 `balloon_op_deferred`・`balloon_op_applied`（席・ゴースト・スコープ・操作） |
| 当てるときに材料や窓が無い | 今の入口と同じ | 今の入口の警告 |
| 見えない窓の大きさを出せない | 窓の今の大きさで解く | `debug!`（窓・target） |
| ドラッグ中に、預けた操作の値だけを当てた | 位置は動かさない | 情報 `balloon_op_value_kept` |
| 値だけを当てるとき・離したときに標準を解けない | 側の控えなどを直さない | 警告 `balloon_op_side_unnoted`・`balloon_release_unnoted` |
| 窓の席が分からない | 待たずに据える | 警告 `reseed_undeferred` |
| ずらしの換算が `i32` を超えた | 飽和した値を使う | 警告 `script_balloon_shift_saturated` |
| ドラッグ中の随伴を見送った・届いた大きさで解き終えている・窓か `DPI` が無く控えない | そのまま続ける | `debug!` の `balloon_follow_skipped`・`balloon_keyword_already_solved`・`settled_dpi_unnoted`・`late_extent_unnoted` |

## 隣の spec との関係

| | この spec の実装が先 | 向こうの実装が先 |
|---|---|---|
| `balloon-directional-offset-keys` | `BalloonSettled` を `direction` と `by_auto` だけで作り、`SideRule` と、側を保つ解き方を入れる（1.5 はこれで満たす）。`BalloonDirection` は `areka-parsers` の `balloon/face_pair.rs` に型だけを置き、placement から再公開する（`balloon-canon-residue` が決めた置き場）。向こうは `chosen` の欄と `ScopePlacement` の欄を足し、`Layer` を `Full`・`DescriptOnly` に替える | `balloon_settled.rs`・`SeatWindowsSeed`・`scope_add.rs` の変更は要らない。`resolve_scopes` に引数を足さず、`running_scope` の読み替えだけで済む |
| 同・シェルの切り替え | 向こうの順 3〜5（標準を解く・据える・記憶の書き直し）は、出した関数の中に入れる。待つスコープでは順 2（表示中の面の値の入れ替え）だけをその場で行う | 向こうの順 3〜5 を関数に出し、列から呼ぶ |
| 同・`settle_surface_offset` | `O` と `S` に同じ差が入り、`U` は変わらない。向こうは、キャラクターの札のほかに「列が残っているスコープ」も見送る（`balloon-directional-offset-keys` の実装で足す）。バルーンだけが待つ間にシェルの切り替えを預けると、古い控えから差を取るためである | 左と同じ条件を、この spec の実装で足す |
| `balloon-canon-residue` | 向こうは `install_balloon` の側の引数に `BalloonSideRule` を足し、`placed_direction` を `balloon_side.rs` へ移す。側を書く所は「預けた後に当てる関数の中」になり、位置と面の番号が同じフレームで替わる | `placed_direction` をそのまま使う。`apply_script_balloon` が側を書く所より前で預ける |
| 同・`window_extent_of` | 元の大きさを引数で受ける照会なので、`drawn_extent` とは別に足す。計算の本体は 1 つの関数にする | `drawn_extent` をその隣に足す |
| 同・`settle_balloon_extent` | 台本の値の無いスコープだけを直す。元の大きさの差だけを見るので、`LateExtent` とは重ならない | 同左 |

`surface-overflow-draw` は `WindowPos` と `NativeExtent` の意味を変えない決めなので、合わせる所は無い。`dpi-transition-two-tick-bounce` は設計が無い。同じ相を触るときは、上の「順」を守る。

## Testing Strategy

### 単体テスト（placement）
- `layout_basis`: `SettledDpi` が無い窓は待たない。札だけ・拡大率の違いだけのどちらでも `scope_waits` が真になる。標準が反映ずみの拡大率と控えの大きさで解かれる（2.2・2.6）。
- `script_balloon_rescale`: `U` を求めて組み直す値を、左・右・`center`・`bottom` × ずらし（正・負・0）で見る（1.1・1.4・5.2）。400% → 100% → 400% と、3 つの拡大率を回る往復を 5 回重ねて元の値に戻る（1.6）。同じ値に離したドラッグで元のずらしが替わる。
- `balloon_settled`: `none` で左に置いて動かし、標準が右になる条件で解いても左が保たれ、−440 になる。初期化では決め直す（1.5）。
- `waiting_balloon_ops`: 4 種の操作が届いた順に当たる。面が A → B → A と替わっても A で終わる。ドラッグが入ると値だけが残る（2.6・3.6）。

### 相のテスト（runtime。偽の窓と偽の報告源）

| 場面 | 見ること | 要件 |
|---|---|---|
| 左の表 a〜h × 動かした・動かしていない × 窓の順 2 通り | 表の値。e は「`DPI` が後」と「札で待つ」の両方 | 1.1–1.3, 2.1, 2.5, 3.1, 3.2, 5.1 |
| 右の表 × 窓の順 2 通り | 615 と 600 | 1.2, 3.1, 3.2, 5.1 |
| `center` でずらし (10, 7) | b・c・d・e のどれでも (90, −289) | 5.2 |
| 動かしていない・往復 | キーワードの材料の有無が、窓の順で変わらない | 3.1 |
| バルーンだけ・キャラクターだけ・両方が隠れている | 相のフレームと着地の後の値が、見えていたときと同じ | 2.2 |
| 隠れている間に違う大きさの面へ替わる・待ちの間に面が替わる | 届いた大きさの標準で解く | 2.3 |
| バルーンが隠れたまま拡大率が変わり、キャラクターの面が替わってから、バルーンが出る（`center`・`bottom` × 台本あり・台本なしで初期化） | (150, −300) など、届いた大きさでの標準 | 2.2, 2.6, 3.1 |
| 待ちの間に初期化し、ドラッグして離す・初期化の後にシェルを切り替える | 離した位置の記憶が残る。初期化したずらしが戻らない | 2.6, 3.7 |
| 着地の前に拡大率が変わる（左・右、バルーンの大きさが先・同時・後） | 表示した大きさでの 1.1 の値 | 2.4 |
| 待ちの間（キャラクターだけ・バルーンだけ・両方）と隠れている間に、台本の 2 つ・初期化・面の切り替え・シェルの切り替え × 台本の有無 × 動かした・動かしていない | 待ちの後に同じ操作をした席と同じ位置 | 2.6 |
| 待ちの間に作者の `DPI` が違うバルーンへ切り替える（動かしていて、`windowposition.x` がキーワード。バルーンだけの拡大率が変わる） | 待ちの後に切り替えた席と同じ位置 | 2.6 |
| 待ちの間に離す（左で −290。台本あり・なし） | 待ちの後に −435 | 3.3, 3.6 |
| 札が付く前（`DPI` だけが変わった後）のメニューからの初期化 | 同上 | 2.6 |
| 台本の無いバルーン（操作なし・全部の順） | 直す前のコードで取った値と同じ | 3.3 |
| 面の切り替え・表示倍率の変化 | 今の期待値のまま | 3.4, 3.5 |
| ドラッグ中に相が走る・動かせない指定のドラッグ | 前者は置き直さない。後者は組み直す | 3.6 |
| 記憶への書き込み | 拡大率の変化では 0 回 | 3.7 |
| 書き込みの回数 | どの場面も、フレームごとにキャラクター 1・バルーン 1 まで | 4.1 |
| 材料を外した席 | 警告 1 行で、比だけの値 | 4.2 |

- 値が変わる場面は、直す前のコードで赤になることを確かめる。要件が「今と同じ」とする値（3.2〜3.5・3.7。3.3 と 3.4 の例外を除く）は、直す前のコードで緑になる固定のテストにする。
- 今のテストの期待値は変えない（5.3）。`frame_dpi_balloon_script_tests.rs` はバルーンだけが変わる場面で、値も `script_balloon_reanchored` の記録も残る。
- `ScaleReportSource` を実装するテスト用の型は、照会の既定が `None` なので変えなくてよい。隠れた窓のテストは `FakeZoomPresenter` に照会を足して使う。

### 模型の結果

下の数は、この設計の式を写した Python の模型で、本番のコードではない。左・右・`center`・`bottom` × 台本の有無 × 動かした・動かしていない × 順とフレームの分かれ方を、100%〜400% の 9 つの拡大率と無作為の大きさで回した。例の表の「今」と「直した後」は、a〜h と右の表のすべてで一致した。設計の検査と話し合いの後に足した決まり（`late`・写し・初期化の記憶）は、模型に入れていない。

| 見たこと | 件数 | 外れ |
|---|---|---|
| 両方が変わった値（隠れた窓を含む） | 10,240 | 0 |
| バルーンだけ・キャラクターだけ・違う面の着地・初めて表示する前 | 4,800 | 0 |
| 往復（無作為の経路） | 4,960 | 0 |
| 待ちの間の操作（1 つ・2 つ続けて・待ちの間に `DPI` がもう一度変わる） | 76,800 | 0 |
| 隠れている間の操作（待ちとの重なりを含む） | 249,600 | 0 |
| 台本の無いバルーンが今と同じ | 20,480 | 0 |
| 待ちの間のドラッグ | 640 | 0 |

元のずらしの控えを外すと、往復 4,000 件のうち 298 件が 1 px を超え、最大 5 px ずれた。表示倍率・作者の `DPI` の違い・`none` の側・押し戻し・複数のスコープ・シェルの切り替えは、模型に入れていない。

### 実機で見ること（5.4）
拡大率の違う 2 枚のモニタで、例の配置を左右の両方の向きへ移し、バルーンの位置を記録する。移した直後に台本の命令を出す場面も見る。

手元の 2 枚は 200% と 150% である（2026-12-24 に確認）。例と同じ寸法（100% でキャラクターの幅 400・バルーンの幅 300・ずらし 10）なら、両方の窓が変わり終えた後の x は次の値になる。

| 向き | 150% | 200% |
|---|---|---|
| 左・ずらしあり | −435 | −580 |
| 左・動かしていない | −450 | −600 |
| 右・ずらしあり | 615 | 820 |
| 右・動かしていない | 600 | 800 |

寸法が違うときは、標準の位置を実際の幅で計算し直す。往復の端数は 1 px まで許す（1.6）。

## 実機で分かること（最初のタスク）

| 点 | 仮の答え | 外れたら直す所 |
|---|---|---|
| 2 つの窓を処理する順 | バルーンが先（窓を先に作るため） | 無し。結果は順によらない。要件の表のうち、利用者に見えていた列が変わるだけである |
| 窓ごとにフレームが分かれるか、分かれるなら札か `DPI` の遅れか | どちらも起きうる | 無し。両方をテストで見る |
| 待ちの長さ | 数フレーム | 0.5 秒近く待つことが多ければ、預けた操作の遅れが見える。`WaitingBalloonOps` の入口で、預けると同時に反映ずみの拡大率で仮に置く |
| 見えない窓の大きさを、相の中で出せるか | 出せる（`NativeExtent` は採寸で付く） | `drawn_extent` が見る大きさ |

最初のタスクは、今のコードで拡大率の相の記録（窓・順・フレーム・札）を取ることである。拡大率の違う 2 枚のモニタが手元に無ければ、理由を書いて仮の答えのまま進め、最後の実機の確かめ（5.4）で一緒に見る。

## 申し送り（次の棚卸へ渡すこと）

| 相手の spec | 直す場所 | 直すこと |
|---|---|---|
| `balloon-directional-offset-keys` | `design.md` の「先に着いた方の決め（`balloon-offset-rescale-fix`）」と、`settle_surface_offset` の見送りの条件（SurfaceOffsetSettle） | キャラクターの札のほかに、`WaitingBalloonOps`（処理の待ちの間に預けた操作の列）が残っているスコープも見送る。バルーンだけが待つ間にシェルの切り替えを預けると、古い控えから差を取るためである。`BasisBeforeSwap` だけが残るスコープも同じである |
| `balloon-canon-residue` | `settle_balloon_extent` | 台本の値が無い左のバルーンは、初めて表示された面の大きさが違っても、前の大きさの標準に残る。これを直す |

どちらも、相手の `brief.md` の「申し送り（`balloon-offset-rescale-fix` より・2026-12-24）」に詳しく書いた。`balloon-directional-offset-keys` については、先にこの spec を実装したときは、相手の実装がこの条件を足す。相手が先なら、この spec の 4.5 のタスクが足す。

## 残る危うさ

1. **`none` で動かしたバルーンは、拡大率の変化のほかでも側が保たれる。** 側が逆になる条件がそろった狭い場面で、台本の命令と面の大きさの変化の結果が今と変わる。`balloon-directional-offset-keys` が開発者と決めた例外と同じである。
2. **着地の前で、バルーンとキャラクターの大きさが同じフレームに着くと、拡大率が変わらなくても今と位置が変わる。** 今は、記憶から戻したずらしのあるバルーンで、キャラクターの幅の差が落ちる。仮の標準の直し方を替えると、この差も入る。
3. **キーワードの位置の材料が残るかが、今と変わる場面がある。** 今は、キャラクターを先に処理すると材料が付き直り、バルーンを先に処理すると使い切られる。この設計では、拡大率が変わる前に在ったときだけ残る。拡大率が変わったときの位置は変わらないが、その後の最初の表情の切り替えで中央へそろい直すかが変わる。

## 決まったこと（2026-12-23 設計の話し合い・全議題を推奨案で承認）

1. 待ちの間に作者の `DPI` が違うバルーンへ切り替えた場面も直す（`BasisBeforeSwap`）。
2. 要件の「今と同じ」に例外を 2 つ足した（3.3・3.4・3.6）。設計の値を採る。
3. 待ちの間の操作は、待ちが終わるフレームで見えてよい。待ちの長さは最初のタスクで測る。
4. 待ちの間のシェルの切り替えも含める（要件 2.6 に名前を足した）。
5. `none` で利用者が動かしたバルーンは、標準を解くすべての場面で置いた側を保つ。
6. キーワードの位置の材料は、拡大率が変わる前に在ったときだけ残す（残る危うさ 3）。
7. 組み直しの書き込みにも、画面の外へ出るのを防ぐ見張りを掛ける。

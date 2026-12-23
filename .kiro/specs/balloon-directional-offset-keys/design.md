# Design Document

## Overview

**目的**: シェルの作者が descript.txt と surfaces.txt に書いた、方向ごと・サーフェスごとのバルーンのずらしを読み、ukadoc の探す順で軸ごとに 1 つの値を選んで、バルーンをその位置に出す。

**使う人**: シェルの作者は方向と面ごとに位置を決められる。ゴーストの作者は `\![set,balloonalign]` と `@` の相対の指定で、方向と面に合う基準を使える。利用者は、自分で動かした分を失わずにその位置を見る。

**変わること**: 今は、方向が決まる前にずらしが 1 組につぶれ、右に出すときだけ後から符号を直す（`crates/areka-placement/src/config.rs:262`・`resolver.rs:491-508`）。これを「4 方向の値を持ったまま運び、置く側が決まった所で 1 つ取る」形に替える。サーフェスが替わったときは、標準の位置を解き直さず、選んだ値の差だけを足す。

この文書は `main` のコードを読んで書いた。Windows のビルド・テスト・SSP の測りはしていない。ukadoc が黙っている点は、要件の【仮】の答えで組んだ。測りは実装の最初に行う（「SSP の測りと、外れたときに直す所」）。

以下、`parsers/`＝`crates/areka-parsers/src/shell/`、`compose/`＝`crates/areka-emo-compose/src/`、`present/`＝`crates/areka-emo-present/src/`、`placement/`＝`crates/areka-placement/src/`、`runtime/`＝`crates/areka-runtime/src/` と略す。

### Goals
- 選び方を 1 つの純粋な関数にし、値と出どころを一緒に返す。
- バルーンを置くすべての場面が、同じ関数の値を使う。
- サーフェスの切り替えで、左右の側・中央寄せ・利用者のずらしを変えず、バルーンの書き込みを 1 フレームに 1 回だけ足す。
- 新しい綴りを書かないシェルの位置を変えない（例外は要件 4.6 のかっこ書きと、「残る危うさ」の 1）。

### Non-Goals
- 方向の決め方・押し戻しの関門・見る画面の選び方・倍率の値・位置の記憶の形式を変えること。
- 拡大率が変わったときに標準の差が二重に足される不具合を直すこと（`balloon-offset-rescale-fix`）。
- `point.basepos` の読み、シェルの中に描くバルーン、ukadoc に無い綴り。

## Boundary Commitments

### This Spec Owns
- ずらしの綴り（descript.txt の 10 × 接頭辞、surfaces.txt の 3 接頭辞 × 10 と `offset.x`・`offset.y`）の読みと、読めない行の警告。
- 選び方の関数と、選んだ値を画面の向きの物理 px に直す関数。
- 窓ごとの 2 つの控え: 表示中の面の値（`SurfaceBalloonOffset`）と、置いた側・選んだ値（`BalloonSettled`）。
- サーフェスが替わったときに、追従の値と関連する控えを同じ差で直す手続き。
- 記憶へ書くときに引く分（台本の分と面の分）の式。

### Out of Boundary
- `none` の左右を決める式（`resolver.rs:488-494`）。この spec は、その結果を残すことと、決め直さない場面を決めることだけを持つ。
- 押し戻しの関門（`balloon_limit.rs`・`window_move_balloon_limit.rs`）。`is_script_placed`（`script_balloon.rs:177`）の意味も変えない。
- お座り位置・`\![move]`・時間つきの移動の計算。

### Allowed Dependencies
- 依存の向きは parsers → emo-compose → emo-present → placement → runtime のまま。左の crate は右を参照しない。
- 選び方と px への換算は、`bevy_ecs` と `wintf` を参照しない純粋な関数にする。
- 新しい外部の crate は足さない。

### Revalidation Triggers
- `ScopeConfig`・`ScopePlacement` の欄、`BalloonFollow` の値の意味、`DefRef` の種類が変わるとき。
- `resolve_scopes` で側を保つ条件が変わるとき、`SideRule::Decide` の呼び手が増えるとき。
- フレームの相の順（取り出し → 切り替えの後始末 → 面の値 → 可視性 → 再スナップ → 移動 → 連鎖の解き直し）が変わるとき。
- `balloon-offset-rescale-fix` が追従の値を「標準」と「利用者のずらし」に分けるとき（「先に着いた方の決め」を参照）。

## Architecture

### 今の作りと、残す決まり
- 面の値を運ぶ道は `point.osuwaripos` の先例に合わせる（`parsers/osuwari_point.rs` → `parsers/decode.rs:662` → `compose/fold.rs:419` → `present/presenter/read.rs:245` → `runtime/frame/osuwari_follow.rs:66`）。見出しの複数の番号と範囲・`surface.append` の条件・後勝ち・アニメーションのコマを見ないことは、この道に乗せると満ちる。
- 標準の位置を解く所は `placement/reseed.rs:378` の `resolve_scopes` に集まっている。起動（`lib.rs:485`）とスコープの追加（`scope_add.rs:168`）は別に解くが、`scale_then_merge` を通る点は同じである。
- バルーンの追従の書き込みは、どの場面でも `follow_balloon`（`placement/follow/drag_follow.rs:376`）を通る。例外は 2 つある。ドラッグを離したときの押し戻しは別に書く。まだ作られていない窓は `write_unborn_position`（`placement/follow/osuwari_seat.rs:546`）が作る前の位置を直に置く。

### 全体の形

```mermaid
graph TB
    SurfacesTxt[surfaces txt] --> SurfaceReader[SurfaceOffsetReader]
    SurfaceReader --> SurfaceTable[SurfaceOffsetTable]
    SurfaceTable --> ShownQuery[ShownOffsetQuery]
    ShownQuery --> Phase[SurfaceOffsetPhase]
    DescriptTxt[descript txt] --> DescriptReader[DescriptOffsetReader]
    DescriptReader --> Chooser[OffsetChooser]
    Phase --> Settle[SurfaceOffsetSettle]
    Settle --> Chooser
    Chooser --> Resolver[P5 and SettledSide]
    Settle --> Follow[BalloonFollow and stored values]
    Resolver --> Follow
    Follow --> Writer[follow_balloon]
```

### 主な決め

1. **4 方向の値を持って運ぶ。** `ScopeConfig` の `balloon_offset` と `balloon_offset_descript_x` をやめ、「読んだ候補」「4 方向の置く値」「`windowposition` の調整量」に分ける。P5 は側を決めた後で 1 つ取って足すだけになり、2 倍を引く式は無くなる。
2. **サーフェスの切り替えは差だけを足す。** 新旧の選んだ値を同じ関数で px に直し、その差を足す。方向は控えてある方向を使うので、窓の大きさも左右の側も計算に入らない。大きさが同じなら標準の位置の差はこの差に等しく、解き直すのと同じ結果になる。解き直しは全スコープの幅を使い、側と中央寄せをやり直してしまうので使わない。
3. **面の値は「見えている値」と「当てた値」の 2 つを控え、毎フレーム比べる。** 違えば当てる。ドラッグ中などで見送っても違いが残るので、終わった後のフレームで自然に当たる。別の契機は要らない。
4. **バルーンの書き込みは「まだ書いていない」印で 1 回にする。** 値を直した窓に印を付け、`follow_balloon` が書いたら外す。窓を動かす相がすべて済んだ後も印が残っている窓だけ、最後に書く。
5. **警告は読み込みの所で出す。** 解き直しのたびに走る `build_placement_config` からは、ずらしの警告を外す。

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全体 | 変更なし |
| ECS | `bevy_ecs` 0.20 | 窓の部品（控え） | Component を 3 つ足す |
| 記録 | `tracing` | 情報・警告 | 変更なし |

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/shell/
  balloon_offset.rs            # 綴りの型（持ち主・軸・接尾辞）と、surfaceブレスの読み手
  balloon_offset_tests.rs
crates/areka-emo-compose/src/
  fold_balloon_offset.rs       # 面の番号ごとの表への畳み込み・併記の記録・EmoWorld の照会
  fold_balloon_offset_tests.rs
crates/areka-placement/src/
  descript_balloon_offset.rs   # descript の候補の読み（記録なし）と、読み込みのときの警告
  descript_balloon_offset_tests.rs
  balloon_offset_choose.rs     # 選び方・px への換算（純粋）
  balloon_offset_choose_tests.rs
  balloon_settled.rs           # 置いた側と選んだ値の控え・9.1 の記録
  balloon_settled_tests.rs
  surface_offset.rs            # 面の値の控え・差の当て方・離したときの引き取り
  surface_offset_tests.rs
  offset_share.rs              # 記憶から除く分・シェルの切り替えで持ち越す分
  offset_share_tests.rs
crates/areka-runtime/src/frame/
  surface_offset_follow.rs     # 毎フレームの写しと、残った印の書き込み
  surface_offset_follow_tests.rs
crates/areka-runtime/src/
  frame_surface_offset_tests.rs  # 相をまたぐ場面のテスト
```

### 変えるファイル

| ファイル（今の行数） | 変えること |
|---|---|
| `parsers/model.rs`（860） | `DefRef::BalloonOffset` と `ShellIssue::UnusedOffsetSpelling` を足す（合わせて 20 行ほど） |
| `parsers/decode.rs`（885） | お座り位置の隣で読み手を呼ぶ 2 行 |
| `parsers/lexer.rs`（210） | `is_brace_name` から、ずらしの 10 の綴りを外す |
| `parsers/mod.rs`・`compose/lib.rs`・`placement/lib.rs` | モジュールの宣言。`placement/lib.rs`（662）は起動の `scale_then_merge` の呼び出しも直す |
| `compose/fold.rs`（659） | `DefRef::BalloonOffset` の腕（新しいファイルへ渡すだけ） |
| `present/presenter/read.rs`（332） | `shown_balloon_offsets` |
| `placement/config.rs`（727） | `ScopeConfig` の欄の入れ替え。ずらしの `parse_i32` をやめる |
| `placement/balloon_offset_scale.rs`（115） | `scale_then_merge` が面の値と台本の値を受け、4 方向の値を作る |
| `placement/windowposition.rs` | 調整量を `balloon_adjust` へ足す |
| `placement/resolver.rs`（712） | P5 の取り方・保つ側の受け取り・`ScopePlacement.balloon_settled` |
| `placement/reseed.rs`（653） | `resolve_scopes` の引数・`install_balloon` での控えの書き込み・シェルの切り替えの順 |
| `placement/script_balloon.rs`（707） | `overlay_offset` は `place_offset` に置き換えて無くし、`script_share` は `offset_share.rs` へ移す（減る）。利用者が動かした窓では側を保って解く |
| `placement/reseed_scaling.rs`・`reset_balloon_pos.rs`・`face_windowposition.rs`・`scope_add.rs`・`persist.rs`・`spawn.rs`（846） | 新しい引数と、控えの引き渡し |
| `placement/source.rs`（288） | 読み込みのときに、ずらしの警告を 1 度呼ぶ |
| `placement/follow/drag_follow.rs`（544） | `follow_balloon` が書けたら印を外す。大きさの変わりの随伴では、ドラッグ中のバルーンを書かずに印を付ける |
| `placement/follow/balloon_drag.rs`（545） | 離したときに面の値を引き取り、`offset_share` で分を求める |
| `runtime/frame.rs`（608） | 相を 2 か所で呼ぶ |
| `runtime/frame/move_hold.rs`（562） | `ShownRatioSource` に照会を 1 つ足す |
| `runtime/frame/switch.rs`（937） | 新しいシェルの面の値を渡す・後始末の前かを答える（10 行以内） |
| `crates/areka/examples/emo-present/balloon.rs` | `balloon_offset` の読みを、左の選んだ値に替える |

- `drain_resnap.rs`（973）・`window_move.rs`（933）・`present/shell_target.rs`（992）には足さない。崩れの記録は `shell_target.rs:454` の今のループにそのまま乗る。
- `ScopePlacement` を直に組む所は 45 ファイルほどあり、ほとんどがテストである。`balloon_settled: Default::default()` を足す機械的な直しになる。`balloon_offset` を読むテスト（20 ファイルほど）は、値を変えずに新しい欄へ移す。
- テストは本体と同じフォルダの兄弟のファイルに置く。コードのコメントに `.kiro` の文書や要件の番号を書かない。

## System Flows

### 1 フレームの中の順

```mermaid
sequenceDiagram
    participant Drain as Drain phase
    participant Switch as Switch phase
    participant Phase as SurfaceOffsetPhase
    participant Resnap as Resnap and move phases
    participant Writer as follow_balloon
    Drain->>Drain: surface changes
    Switch->>Switch: finish shell switch
    Phase->>Phase: copy shown values and apply difference
    Phase->>Phase: mark window as unwritten
    Resnap->>Writer: character window resized or moved
    Writer->>Writer: write balloon and clear mark
    Phase->>Writer: write only windows still marked
```

- 面の値を当てる相は、シェルの差し替えの後始末（`frame.rs:276`）の直後・お座り位置の写し（`frame.rs:279`）の直前に置く。お座りの窓が座り直すときの随伴も、新しい値で書ける。可視性の相より前なので、初めて出るバルーンは見える前に位置が決まる。
- 残った印を書く相は、連鎖の解き直し（`realign_chain_once`）の直後に置く。大きさが変わるサーフェスでは再スナップが、時間つきの移動の最中はその相が、先に新しい値で書いて印を外す。何も書かなかった窓だけがここで書かれる。
- 「1 フレームに 1 回」は、同じ窓への指令を畳んだ後（`crates/wintf/src/ecs/window/command.rs:626` の `coalesce_geometry`）の数で数える。拡大率の待ちが外れたフレームでは、畳む前の指令は 2 つになりうる。
- 窓がまだ作られていない（`WindowHandle` が無い）フレームでは、作る前の `WindowPos` に位置を直に置き、印を残す。スコープを足したフレームで最初の面が出るとこの形になる。窓ができた次のフレームに `follow_balloon` が押し戻しの関門を通して書き、印を外す。
- この書き込みは `BalloonFollowTrigger::Placement(PlacementRoute::Resnap)` で呼ぶ。再スナップの随伴と同じ見張りと関門が効く。

### 見送る場面

| 場面 | 扱い | いつ当たるか |
|---|---|---|
| バルーンの窓に `WindowDragging` がある | 見送る | 離した後のフレーム。離した位置を引き取ったときは差が無いので動かない |
| 動かせない指定で、ドラッグが効かないまま終わった | 引き取らない | `WindowDragging` が外れた同じフレームの相で当たる |
| キャラクターの窓に `DpiSyncHold` がある | 見送る。追従の値がどの DPI の px かが決まらないため | 札が外れたフレーム。拡大率の相が先に直すので、同じフレームで当たる |
| シェルの差し替えを頼んでから後始末が済むまで（`Committed`） | 見送る。古い descript と新しい面の値を混ぜないため | 後始末がまとめて入れ替える。失敗して印が消えたら次のフレームで当たる |
| ドラッグ中に、面の大きさが変わる | `follow_balloon` は、大きさの変わりの随伴（`Resnap`・`ReportedSizeReconcile`）でドラッグ中のバルーンを書かず、印を付ける。今はここで動いてしまう | 離した位置を引き取ったら印を外す。引き取らなければ、残った印を書く相が離した後に書く |
| 時間つきの移動の最中 | 見送らない | 値はすぐ直し、書き込みは移動の相が行う |
| キャラクターが隠れている（照会が `None`） | 写さない | 前の値のまま |

## Requirements Traceability

| Requirement | Summary | Components | Flows／決まり |
|---|---|---|---|
| 1.1, 1.2, 1.3, 1.4 | descript の綴り・接頭辞・別名・読めない値 | DescriptOffsetReader, OffsetChooser | 候補の順の表 |
| 2.1, 2.2, 2.3 | surfaces.txt の綴りと持ち主 | SurfaceOffsetReader, OffsetChooser | 候補の順の表 |
| 2.4, 2.5, 2.6 | 見出し・`surface.append`・後勝ち | SurfaceOffsetTable | お座り位置と同じ道 |
| 2.7 | `offset.x` との併記 | SurfaceOffsetReader, SurfaceOffsetTable | 別の持ち主として運ぶ |
| 2.8, 2.9 | 使わない綴り・読めない値 | SurfaceOffsetReader | 崩れとして記録 |
| 2.10 | 閉じ括弧の抜けたブレス | SurfaceOffsetReader | `is_brace_name` |
| 3.1, 3.2, 3.3, 3.4, 3.5 | 選び方 | OffsetChooser | 候補の順の表 |
| 3.6 | 座標と倍率 | OffsetChooser, P5 | `place_offset` |
| 4.1 | すべての場面で同じ値 | OffsetChooser, SettledSide, ReseedPaths | 場面と側の表 |
| 4.2, 4.3 | 方向の判定・面の切り替え | SettledSide | 場面と側の表 |
| 4.4 | 初めての表示 | SurfaceOffsetPhase | 1 フレームの順 |
| 4.5 | シェルの切り替え | ReseedPaths | シェルの切り替えの順 |
| 4.6 | 今と同じ位置 | OffsetChooser, SettledSide | 場面と側の表・残る危うさ 1 |
| 4.7 | 押し戻しの画面 | SurfaceOffsetSettle | `is_script_placed` を変えない |
| 5.1, 5.5, 5.6 | どの面の値か・コマ・隠れている間 | ShownOffsetQuery, SurfaceOffsetPhase | 見送る場面の表 |
| 5.2, 5.3, 5.4 | 同じフレームで動かす・動かさない・戻す | SurfaceOffsetPhase, SurfaceOffsetSettle | 1 フレームの順 |
| 5.7, 5.8 | 側とほかのスコープ | SettledSide, SurfaceOffsetSettle | 差の式 |
| 6.1, 6.2, 6.3 | 利用者のずらし・ドラッグ | SurfaceOffsetSettle | 見送る場面の表 |
| 6.4 | 記憶 | OffsetShare | 記憶の式 |
| 6.5, 6.6 | 動かさない場面・初期化 | ReseedPaths, OffsetShare | シェルの切り替えの順 |
| 7.1, 7.2, 7.3, 7.4, 7.5 | 台本の値 | OffsetChooser, ReseedPaths | `place_offset` |
| 8.1, 8.2, 8.3 | 縦の基準 | P5（`keyword_balloon_pos` を変えない） | — |
| 8.4, 8.5, 8.6 | 測りの後の扱い | 開発の作業 | SSP の測りの表 |
| 9.1, 9.2 | 選んだ値の記録 | SettledSide | 記録の表 |
| 9.3, 9.4, 9.5 | 警告 | SurfaceOffsetReader, SurfaceOffsetTable, DescriptOffsetReader, SurfaceOffsetSettle | 記録の表 |
| 10.1, 10.2, 10.3 | テスト | 全部 | Testing Strategy |
| 10.4, 10.5 | 台帳と §8 | 開発の作業 | 文書の直し |
| 11.1, 11.2, 11.3, 11.4, 11.5 | SSP の測り | 開発の作業 | SSP の測りの表 |

## Components and Interfaces

| Component | Layer | Intent | Req | 主なファイル |
|---|---|---|---|---|
| SurfaceOffsetReader | parsers | surfaceブレスの行を値にする | 2.1, 2.2, 2.8, 2.9, 9.3 | `parsers/balloon_offset.rs` |
| SurfaceOffsetTable | emo-compose | 面の番号ごとの表 | 2.4–2.7, 9.4 | `compose/fold_balloon_offset.rs` |
| ShownOffsetQuery | emo-present | 表示中の面の値を答える | 5.1, 5.5, 5.6 | `present/presenter/read.rs` |
| DescriptOffsetReader | placement | descript の候補と警告 | 1.1–1.4, 9.3, 9.4 | `placement/descript_balloon_offset.rs` |
| OffsetChooser | placement（純粋） | 選び方と px への換算 | 1.3, 1.4, 2.3, 3.1–3.6, 7.2, 7.4 | `placement/balloon_offset_choose.rs` |
| SettledSide | placement | 側と選んだ値の控え・記録 | 4.2, 5.7, 9.1, 9.2 | `placement/balloon_settled.rs`・`resolver.rs` |
| SurfaceOffsetSettle | placement | 差を当てる・引き取る | 5.2–5.4, 5.8, 6.1–6.3, 9.5 | `placement/surface_offset.rs` |
| ReseedPaths | placement | 解き直す場面 | 4.1, 4.3, 4.5, 6.5, 6.6, 7.1, 7.3 | `placement/reseed.rs`・`script_balloon.rs` ほか |
| OffsetShare | placement | 記憶から除く分 | 6.4, 6.5 | `placement/offset_share.rs` |
| SurfaceOffsetPhase | runtime | 毎フレームの写しと最後の書き込み | 4.4, 5.2, 5.6 | `runtime/frame/surface_offset_follow.rs` |

### parsers・emo-compose・emo-present

#### SurfaceOffsetReader

値の型は parsers が持つ。compose・present・placement はどれも parsers を参照しているので、逆向きの依存は生じない。

```rust
pub enum BalloonOffsetAxis { X, Y }
pub enum BalloonOffsetSuffix { Plain, Left, Right, Center, Bottom }
/// 面の値の持ち主。`AnyShort` は `offset.x`・`offset.y`。
pub enum BalloonOffsetOwner { Sakura, Kero, Any, AnyShort }

pub struct SurfaceOffsetKey {
    pub owner: BalloonOffsetOwner,
    pub axis: BalloonOffsetAxis,
    pub suffix: BalloonOffsetSuffix,   // AnyShort では Plain だけ
}

/// 1 つの面の値の全部（書かれていない綴りは None）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SurfaceBalloonOffsets { /* 持ち主 × 軸 × 接尾辞 */ }
impl SurfaceBalloonOffsets {
    pub const EMPTY: Self;
    pub fn get(&self, key: SurfaceOffsetKey) -> Option<i32>;
    pub fn set(&mut self, key: SurfaceOffsetKey, value: i32);
}

/// 接頭辞を除いた `balloon.offsetx` などの 10 の綴りを読む（descript.txt も使う）。
pub fn parse_offset_name(name: &str) -> Option<(BalloonOffsetAxis, BalloonOffsetSuffix)>;
```

- `DefRef::BalloonOffset { host: PointHost, key: SurfaceOffsetKey, value: i32 }` を、綴りごとに 1 つ積む。`DefRef` は `Copy` のままで、`Shell` に欄を足さない。
- 1 つのブレスの中では同じ綴りの後の行が勝つので、積むのは多くて 32 個である。読めない行は `reading.unreadable` に積んで飛ばすので、先に読めた行の値は残る。
- `offset.x`・`offset.y` に `l`・`r`・`c`・`b` が付いた行は、`ShellIssue::UnusedOffsetSpelling { heading, text }`（警告）にする。
- 字句の段の落とし穴を直す。閉じ括弧の抜けたブレスの中で `balloon.offsetx,10` が見出しに選ばれ、そこから次の `{` までの行が失われる（`parsers/lexer.rs:156-170`）。`is_brace_name` で `parse_offset_name` が読める名を見出しの候補から外す。見出しが他に無ければ最後の行を選ぶ今の決まりは残るので、`balloon.offsetx` という名の箱も `{` の直前にあれば読める。

#### SurfaceOffsetTable

- 見出しの展開は `expand_targets_with` を使う。その時点で在る番号にだけ書き、同じ綴りは後の値で上書きする。
- `offset.x` は別の持ち主として運ぶので、ブレスをまたいでも `balloon.offsetx` が勝つ。
- 全部を畳んだ後で、同じ面・同じ軸に両方がある分を探し、`offset.x` を書いたブレスごとに 1 行の警告を出す。警告には、見出し（`AppendTarget` の並びから組んだ表記）・使わなかった値・使った値を載せる。記録は `Records::Emit` のときだけなので、読み込み 1 回につき 1 度になる。
- 照会は `EmoWorld::balloon_offsets(&self, id: u32) -> Option<&SurfaceBalloonOffsets>`。

#### ShownOffsetQuery

`EmoPresenter::shown_balloon_offsets(&self, target) -> Option<&SurfaceBalloonOffsets>` は、`current_surface_id` の面の値を返す。面を出していなければ `None`、出しているが値が無ければ `Some(&SurfaceBalloonOffsets::EMPTY)` を返す。この 2 つを分けるので、「隠れている間は前の値」と「値の無い面では descript に戻す」を区別できる。全部が透明な面は `current_surface_id` が `None` になる（`present/presenter/show.rs:157`）ので、隠れているときと同じに扱う。

### placement（純粋な部分）

#### DescriptOffsetReader

```rust
/// 1 つのファイルの、1 スコープの候補（正典の接頭辞と別名を別に持つ）。
pub struct DescriptOffsets { /* 接頭辞 2 × 軸 × 接尾辞 → Option<i32> */ }

/// 記録を出さない。読めない値は None にする。
pub fn read_descript_offsets(kv: &BTreeMap<String, String>, scope: usize) -> DescriptOffsets;

/// 読めない値を、ファイルの種類・綴り・受け取った字つきで警告する。
pub fn warn_unreadable_offsets(file: DescriptFile, kv: &BTreeMap<String, String>);
```

`warn_unreadable_offsets` を呼ぶのは `load_descript_source_for_shell`（`placement/source.rs:139`）だけにする。この関数は起動の準備で 1 度、シェルの切り替えと読み直しの資産づくりで 1 度ずつ呼ばれる（`runtime/switch_assets.rs:255`）ので、ゴーストの descript.txt の行も含めて「読み込み 1 回につき 1 度」になる。`DescriptSource` の形は変えない。

#### OffsetChooser

```rust
pub enum BalloonDirection { Left, Right, Above, Below }

/// 選んだ 1 軸の値と出どころ。候補が無ければ value = 0・source = None。
pub struct ChosenAxis { pub value: i32, pub source: OffsetSource }
pub struct ChosenOffset { pub x: ChosenAxis, pub y: ChosenAxis }

/// 1 スコープの候補（面・シェル・ゴースト）。
pub struct OffsetCandidates<'a> {
    pub scope: usize,
    pub surface: &'a SurfaceBalloonOffsets,
    pub shell: &'a DescriptOffsets,
    pub ghost: &'a DescriptOffsets,
}

pub fn choose_offset(direction: BalloonDirection, from: &OffsetCandidates<'_>) -> ChosenOffset;

/// 台本の値を重ね、シェルの倍率を掛け、画面の向き（x は右・y は下が正）の物理 px にする。
pub fn place_offset(
    direction: BalloonDirection,
    chosen: &ChosenOffset,
    script: Option<&ScriptOffset>,
    shell_scale: ScaleRatio,
) -> PointPx;
```

接尾辞を探す順（外側）:

| 方向 | 順 |
|---|---|
| 左 | `l` → なし |
| 右 | `r` → なし |
| 頭上 | `c` → なし |
| 足元 | `b` → `c` → なし |

1 つの接尾辞の中で候補を探す順（内側）:

| # | 候補 | 使うスコープ |
|---|---|---|
| 1 | 面の値 `sakura.`／`kero.` | 0 ／ 1 だけ |
| 2 | 面の値 `balloon.` | 全部 |
| 3 | 面の値 `offset.x`・`offset.y`（接尾辞なしのときだけ） | 全部 |
| 4 | シェルの descript.txt（正典の接頭辞 → 別名） | そのスコープ |
| 5 | ゴーストの descript.txt（正典の接頭辞 → 別名） | そのスコープ |

- 順は 2 つの定数の表に書き、`choose_offset` はそれを順にたどるだけにする。SSP の測りで順が変わったら、直すのは表である。
- `place_offset` の計算: 軸ごとに、絶対なら台本の値、相対なら選んだ値＋台本の値、台本が無ければ選んだ値を取る。それに今の `scale_author_offset` を掛け、右に出すときだけ x の符号を反転する。今の「合計から 2 倍を引く」式と同じ値になる（i32 の端の値を除く）。i32 を越えた値は今と同じく端の値にし、同じ値の警告を方向の数だけ重ねない。

#### ScopeConfig と P5

```rust
pub struct ScopeConfig {
    // alignment・default_x・default_y・balloon_alignment・balloon_limit・balloon_x_mode は今のまま
    pub balloon_descript: DescriptOffsetPair,      // シェルとゴーストの候補
    pub balloon_offsets: DirectionOffsets,         // 4 方向の (ChosenOffset, PointPx)。既定は全部 0
    pub balloon_adjust: PointPx,                   // windowposition の調整量（物理 px）
    pub balloon_kept_side: Option<PlacedSide>,     // none の側を保つときだけ Some
}
```

`scale_then_merge` は、スコープごとに `OffsetLayers { surface, script }`（どちらも無しが既定）を受け、4 方向の値を作ってから調整量を足す。P5 は次の順で決める。

1. `balloon_x_mode` がキーワードなら、頭上か足元。
2. そうでなければ `balloon_alignment`。`Auto` のときは `balloon_kept_side` があればそれを使い、無ければ今の式で決める。
3. その方向の値と `balloon_adjust` を足す。`keyword_balloon_pos` に渡す調整量も同じ和である。
4. 決まった方向・`Auto` で決めたか・選んだ値を `ScopePlacement.balloon_settled` に入れる。

### placement（窓の控え）

#### SettledSide

```rust
/// キャラクターの窓の控え: 今のバルーンの位置が、どの方向のどの値で出来ているか。
#[derive(Component, Clone, Copy, Default, PartialEq, Eq)]
pub struct BalloonSettled {
    pub direction: BalloonDirection,
    pub by_auto: bool,        // none で決まった側か
    pub chosen: ChosenOffset, // 作者の値（倍率を掛ける前）
}
```

- 既定は、方向が左・`by_auto` が偽・値が 0・出どころが候補なし（`BalloonDirection` と `OffsetSource` に既定を実装する）。
- 書くのは `record_settled`（`balloon_settled.rs`）だけにする。前の控えと方向か値が違うときに、9.1 の情報の記録を 1 行出す。出どころだけが違うときは出さない。
- 作者の値で持つので、拡大率と表示倍率が変わっても直さなくてよい。
- 窓と同じ寿命で消える。スコープを消して足し直すと、新しい窓の控えになる。

**側を決め直してよい場面**（`none` のとき）。`resolve_scopes` は、`by_auto` が真で利用者が動かした印（`BalloonUserMoved`）のある窓だけ、控えの側を保つ。位置の初期化だけが、新しい引数 `SideRule::Decide` でこれを切る。

| 場面 | 利用者が動かしていない | 利用者が動かした |
|---|---|---|
| 起動・スコープの追加 | 決める | 記憶を戻す。側は決めて控える |
| サーフェスの切り替え | **保つ**（解き直さない） | **保つ**（解き直さない） |
| バルーンの面・バルーンの切り替え | 決め直す（今と同じ） | 保つ。位置は動かさず、控えと記憶だけ合わせる |
| シェルの切り替え・読み直し | 決め直す（今と同じ） | 保つ。位置は動かさず、控えと記憶だけ合わせる |
| 位置の初期化 | 決め直す（今と同じ） | 決め直す（標準へ戻すため） |
| 表示倍率の変化 | 決め直す（今と同じ） | 解き直さない（今と同じ） |
| 台本の命令・着地・バルーンの大きさの変化 | 決め直す（今と同じ） | 保つ。`none` でない側から台本の `none` へ替えたときは、`by_auto` が偽なので決める |
| ドラッグを離して記憶へ書く | — | 保つ（台本の分・面の分とも同じ側で解く） |

利用者が動かしたバルーンは、位置が「控えの側の標準＋利用者のずらし」で出来ている。差で動かす場面で側を決め直すと、今の位置の元になった標準とは別の標準から差を取ることになる。

#### SurfaceOffsetSettle

```rust
/// キャラクターの窓の控え: 表示中の面の値と、位置に入っている面の値。部品が無い窓は両方 EMPTY と同じ。
#[derive(Component, Default)]
pub struct SurfaceBalloonOffset {
    shown: SurfaceBalloonOffsets,
    applied: SurfaceBalloonOffsets,
    warned: Option<SurfaceBalloonOffsets>, // 当てられないと警告し終えた値
}

/// 値を直したが、バルーンの窓をまだ書いていない印。
#[derive(Component)]
pub struct BalloonOffsetUnwritten;

pub fn note_shown_offsets(world: &mut World, char_window: Entity, shown: &SurfaceBalloonOffsets);
pub fn settle_surface_offset(world: &mut World, seat: GhostSeatId, scope: usize);
/// 離した位置を今の選んだ値の上に乗ったものとして扱う（追従の値は触らない）。
pub(crate) fn adopt_surface_offset(world: &mut World, seat: GhostSeatId, scope: usize);
pub fn write_unwritten_balloons(world: &mut World, seat: GhostSeatId);
```

`shown` と `applied` が同じなら何もしない。違えば、次の順で行う。

| 順 | すること | 触る控え |
|---|---|---|
| 0 | 見送る場面なら戻る | なし（違いが残る） |
| 1 | 材料（標準の位置の材料・`BalloonSettled`・DPI・`BalloonFollow`・台本の値）を全部読む | なし |
| 2 | 控えの方向で新しい値を選び、`差 = place_offset(新) − place_offset(控えの chosen)` を求める | なし |
| 3 | 追従の値に差を足し、今の DPI と表示倍率を基準にする | `BalloonFollow`（今の値と基準の組） |
| 4 | キーワードの素材が残っていれば、調整量に差を足す | `BalloonKeywordBase.adjust` |
| 5 | 着地の前の印があれば、仮の標準に差を足す | `ScriptBalloonUnsettled.provisional` |
| 6 | 選んだ値を入れ替え、変わっていれば記録する | `BalloonSettled` |
| 7 | 当てた値を、見えている値にする | `SurfaceBalloonOffset.applied` |
| 8 | 差が 0 でなければ印を付ける | `BalloonOffsetUnwritten` |

- 失敗しうるのは 1 だけなので、控えの一部だけが直ることは無い。材料が無ければ理由つきの警告を出し、その値を `warned` に覚えて戻る（同じ値で毎フレーム警告しないため）。`applied` は進めない。進めると、`resolve_scopes` と記憶の分が、位置に入っていない分まで入っているものとして計算してしまう。違いが残るので、材料がそろったフレームで当たる。
- 4 を行わないと、大きさの変わる最初のサーフェスで `rederive_keyword_balloon_offset`（`follow/keyword_base.rs:62`）が面の値を消す。5 を行わないと、着地のときに面の値が 2 度足される。
- 利用者が動かした印は変えない。利用者のずらしは追従の値の中に残る。
- `applied` は `resolve_scopes` が読む面の値でもある。見送っている間に台本の命令や初期化が来ても、古い値で解いてから後で差が足されるので、結果は同じになる。
- `adopt_surface_offset` は追従の値を触らず、`applied` を `shown` にし、利用者が動かした印を付けてから `Full` でそのスコープを解き、返った `balloon_settled`（方向・`by_auto`・選んだ値）を控える。控えの古い方向は使わない。ドラッグ中に `\![set,balloonalign]` が来ると、`apply_script_balloon` は値だけを替えて解き直さずに戻る（`placement/script_balloon.rs:397-412`）ためである。キーワードの素材と仮の標準があれば、控えの `chosen` との差を 4・5 と同じに足す。書いていない印は外す。解けなければ今の控えを残して警告する。`on_balloon_drag_end`（`follow/balloon_drag.rs:202`）が、動かせない指定の判定を抜けた後、記憶の分を求める前に呼ぶ。
- 記憶へは書かない。起動とスコープの追加では部品を付けずに窓を作り、最初の面が出たフレームで差が足される。記憶から戻したバルーンも同じ道で、面の値の分が足される。

#### ReseedPaths

`resolve_scopes` の `Layer` を次の 2 つにする。面の値は `SurfaceBalloonOffset.applied` を読む。

| 層 | 台本の値 | 面の値 | 使う所 |
|---|---|---|---|
| `Full` | 入れる | 入れる | 標準の位置（今の `Script` の呼び手すべて） |
| `DescriptOnly` | 入れない | 入れない | 記憶から除く分 |

`install_balloon`・`spawn_scope_windows` と、面の `windowposition` で動かさなかった窓の腕が、`record_settled` を呼ぶ。

**シェルの切り替えの順**（`apply_shell_descript`・`placement/reseed.rs:68`）。引数に、新しいシェルで表示中の面の値（隠れているスコープは `EMPTY`）を足す。渡すのは `finish_shell`（`runtime/frame/switch.rs:680`）で、presenter はこの時点で新しいシェルの面を持っている。

1. 今の材料（席の `DefaultPlacementBasis` はまだ古い）と `BalloonSettled` で、位置に入っている面の分を求める: `面の分(旧) = place_offset(控えの chosen) − place_offset(面の値なしで選んだ値)`。
2. `SurfaceBalloonOffset` の `shown` と `applied` を、新しいシェルの値で入れ替える。前のシェルの値はここで無くなる。
3. `Full` で標準を解く。利用者が動かした印の無いスコープは、今と同じ道でこの位置に据える。面の分(新) も 1 と同じ式で、新しい方向と値から求める。
4. 利用者が動かした印のあるスコープは、次のどちらかにする。
   - 面の分が旧・新とも 0: 今と同じ道（記憶＋（`Full` − `DescriptOnly`））。記憶は書き直さない。
   - どちらかが 0 でない: 追従の値（`BalloonFollow`）をそのまま使い、位置を動かさない。渡された記憶は使わない（資産づくりのときに読んだ値なので、その後のドラッグより古いことがある）。据え直し（`reinstall_balloon`）は通さず、`apply_face_windowposition` の動かした窓の腕と同じにする: 追従の値と基準の組・動かした印には触らず、`BalloonLimit` を新しい値に替え、`BalloonKeywordBase` を外す。`ScriptBalloonUnsettled` があれば、仮の標準を 3 の `Full` の結果に替える（替えないと、着地のときに新旧の標準の差が足されて動く）。
5. 控えを新しい方向と値にし、4 の後の方のスコープは下の「記憶の書き直し」を行う。

これで、利用者が動かしたバルーンは、選んだ値が変わってもその場から動かない。以後のサーフェスの切り替えは、新しいシェルの値の差で動く。

**記憶の書き直し**。控えを替えて位置を動かさない場面（シェルの切り替え・読み直しと、利用者が動かした窓でのバルーンの面の切り替え・バルーンの切り替え）で、面の分が旧か新のどちらかで 0 でないとき、記憶も合わせる。

`新しい記憶 ＝ 今の追従の値 − 新しい控えで求めた除く分（OffsetShare）`

- ドラッグを離したときと同じ式・同じ書き込みの口（`persist_entries`）で、`BalloonOffsetZoom` も今の値にする。placement は記憶を読む口を持たない（`placement/persist_save.rs:37` は投函だけ）ので、記憶を読まずに済むこの形にする。方向が変わって台本の分の符号が変わったときも、一緒に合う。
- シェルの切り替えでは、除く分を**新しいシェルの材料**で求める。席の `DefaultPlacementBasis` はこの時点でまだ古いので、席の材料を読む `offset_share` をそのまま呼ぶと、新しい面の値と古い descript が混ざる。式の本体は材料を引数で受け、`offset_share(world, seat, scope)` は席の材料を渡すだけの薄い包みにする。
- 面の分がどちらも 0 なら書かない（新しい綴りの無いシェルの記憶は変わらない）。解けないときと拡大率の待ちの間は書かず、`balloon_persist_skipped` の警告を出す。
- 書かないと、面の値 50 のシェル A で離し、値の無い B へ替え、B を読み直したときに 50 ずれる。
- 式は `offset_share.rs` に置き、`reseed.rs` と `face_windowposition.rs` の両方が呼ぶ。

#### OffsetShare

```rust
pub(crate) enum OffsetShare { None, Share(PointPx), Unresolved(&'static str) }
/// 記憶から除く分 = Full の標準 − DescriptOnly の標準（同じ窓の大きさ・同じ側）。
pub(crate) fn offset_share(world: &World, seat: GhostSeatId, scope: usize) -> OffsetShare;
```

- 今の `script_share` の式を広げて移したもの。「台本の値があるか、`applied` が `EMPTY` でないか」のどちらかで解き、どちらも無ければ 0 とする。押し戻しの画面を選ぶ `is_script_placed` は台本の値だけを見るままなので、要件 4.7 を満たす。
- 書く値は `離した相対の位置 − 分`。次の起動では、戻した値に「そのとき表示した面の値の分」が差として足される。
- `DescriptOnly` で側を保つのは、控えが `by_auto` のときだけである。台本の向きで置いているときは、今と同じく descript の決まりで側を決める（次の起動がそうなるため）。
- 解けなければ、今と同じ `balloon_persist_skipped` の警告を出して書かない。

### runtime

#### SurfaceOffsetPhase

```rust
// ShownRatioSource に足す。既定は None
fn balloon_offsets(&self, scope: u32) -> Option<&SurfaceBalloonOffsets>;

pub(super) fn push_surface_offsets<S: ShownRatioSource + ?Sized>(
    source: &S, seat: GhostSeatId, world: &mut World);   // 差し替えの後始末の直後・お座り位置の写しの直前
pub(super) fn write_leftover_balloons(seat: GhostSeatId, world: &mut World); // 連鎖の解き直しの直後
```

- `push_surface_offsets` は、窓のあるスコープごとに `note_shown_offsets` と `settle_surface_offset` を呼ぶ。シェルの差し替えの後始末を待っている席では何もしない（`switch.rs` に、段を答える関数を 1 つ足す）。
- 値が同じフレームでは参照を比べるだけで、確保も記録もしない。

## Data Models

位置の記憶（`PersistKey::BalloonOffset`・`BalloonOffsetZoom`）の形式は変えない。値の意味は「descript だけの標準＋利用者のずらし」で、今と同じである。

バルーンの追従の値（`BalloonFollow`）は、次の和を 1 つの px の組で持つままにする。

`方向ごとの 0 の位置 ＋ 置く値（選んだ値と台本の値） ＋ windowposition の調整量 ＋ 利用者のずらし`

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| descript の値が整数でない | 次の候補を使う | 警告 1 行（ファイル・綴り・字）。読み込みごとに 1 度 |
| 面の値が整数でない | その行を飛ばす | `ShellIssue::UnreadableNumber`（ファイル・見出し・行の字） |
| `offset.xl` など | 使わない | `ShellIssue::UnusedOffsetSpelling`（同上） |
| `balloon.offsetx` と `offset.x` の併記 | 前者を使う | 警告 1 行（見出し・2 つの値） |
| 選んだ値か方向が変わった | — | 情報 1 行 `balloon_offset_chosen`（席・ゴースト・スコープ・方向・x と出どころ・y と出どころ） |
| 面の値を当てる材料が無い | 位置はそのまま。材料がそろったフレームで合わせる | 警告 1 行 `surface_offset_skipped`（理由） |
| 残った印の窓の entity が無い | 印を外す | 警告 1 行 `surface_offset_unwritten`（理由） |
| 記憶の分を解けない | 書かない | 今の `balloon_persist_skipped` |

出どころは「ファイル＋綴り」の字にする（例: `surfaces.txt sakura.balloon.offsetx`、`ghost descript.txt char0.balloon.offsetyc`、候補が無ければ `none`）。

## Testing Strategy

### 単体テスト
- `choose_offset`: 方向 4 × 接尾辞・ファイル・接頭辞の組み合わせの表と、要件 3 の例の 7 行（10.1）。片方の軸だけに書いたとき、x と y が別々に決まること（3.1）。
- `place_offset`: 4 方向 × 台本なし・絶対・相対 × 倍率 1・1.5。接尾辞なしの値だけのとき、直す前の P5 の値と一致すること（3.6・4.6・7.2・7.4）。
- `SurfaceOffsetReader`: 40 の綴り・`offset.xl`・読めない行・後勝ち。閉じ括弧の抜けたブレスに `balloon.offsetx` があっても、続く知らない見出しまでの行が残ること（2.1・2.2・2.6・2.8・2.9）。
- `SurfaceOffsetTable`: 範囲・`surface.append`・ブレスをまたぐ併記で前者が勝ち、警告が 1 行であること（2.4・2.5・2.7）。
- `warn_unreadable_offsets`: 読み込み 1 回で 1 行。解き直しを 3 回しても増えないこと（9.4）。

### 場面のテスト（placement・runtime。偽の窓を使う）

| 場面 | 見ること | 要件 |
|---|---|---|
| 新しい綴りの無いシェル | 起動・追従・倍率・切り替え・初期化の位置が今の期待値のまま | 4.6, 10.3 |
| 初めての表示 | 可視にする相より前に値が直り、同じフレームで書かれる | 4.4 |
| 大きさの違う面・同じ面 | 1 フレームのバルーンの書き込みが 1 回・差が選んだ値の差に等しい | 5.2 |
| 値あり → 値なし → 値あり | descript の位置へ戻り、元の位置へ帰る | 5.4 |
| 選んだ値が同じ面 | 書き込みも記録も無い | 5.3, 9.2 |
| コマの差し替え・隠す | 値が変わらない | 5.5, 5.6 |
| `none` で幅の違う面へ替える | 側が入れ替わらない。ほかのスコープも動かない | 5.7, 5.8 |
| キーワードの素材が残ったまま面が替わる | 出し直しの後も面の値が残る | 5.2 |
| 着地の前に台本の値を当て、面が替わる | 面の値が 1 度だけ入る | 7.3 |
| ドラッグ中の面の切り替え（大きさが同じ面・違う面） | 動かない。離すと、その位置が保たれる | 6.2, 6.3 |
| ドラッグ中に台本の向きを替えて離し、その後に面が替わる | 新しい方向の値で差が足される | 6.3, 7.1 |
| 窓の無いスコープを足し、同じフレームで面の値のある面を出す | 作る前の位置に入り、窓ができた次のフレームで関門を通る | 4.1, 4.4 |
| 材料が無いフレームの後に材料がそろう | 警告は 1 行で、そろったフレームで当たる | 9.5 |
| 動かせない指定で終わったドラッグ | 終わった後のフレームで当たる | 6.1, 6.2 |
| 利用者が動かした後の面・台本 | 利用者のずらしが残る | 6.1 |
| 記憶の往復 | 値のある面で離し、別の値の面で起動しても、利用者のずらしが同じ | 6.4 |
| シェルの切り替え | 動かしていない → 新しい値。動かした → その場。前の面の値が残らない | 4.5, 6.5 |
| シェル A で離す → B → B の読み直し | 位置が変わらない。次の起動でも利用者のずらしが同じ | 6.4, 6.5 |
| 面の値あり → バルーンの面でキーワードに替わる → シェルの切り替え | 動かした窓は位置が変わらない | 6.5 |
| 位置の初期化・向きの変化・絶対と相対 | 今の選んだ値の位置になる | 6.6, 7.1–7.4 |
| 拡大率の待ち・表示倍率の変化・時間つきの移動 | 待ちの後に 1 度だけ当たる。移動の最中も書き込みは 1 回 | 4.1, 5.2 |
| 押し戻し | 面の値だけのスコープは本体の画面を見る | 4.7 |

動きが変わる要件のテストは、直す前に赤になることを確かめる。4.6・4.7・5.3・5.5・5.8・7.4 は、今の動きを固定するテストにする（10.2）。

### 実機で見ること
サーフェスの絵とバルーンが画面の同じコマで動くか（5.2）と、初めての表示で跳ねないか（4.4）は、決定論のテストでは「同じフレームで書いた」ことまでしか見られない。値を書いた検体のシェルで開発者が見る。

## SSP の測りと、外れたときに直す所

測りは実装の最初に行う（11.1）。測るたびに開発者の許しを取り、検体とテスト用のフォルダは `target\` の下に置く（11.2）。結果は `research.md` に書く（11.3）。外れた項目は開発者と決め直す（11.4）。測れなければ、理由を書いて仮の答えのまま進める（11.5）。

| 点 | 仮の答え | 外れたら直す所 | 骨組み |
|---|---|---|---|
| 1 接尾辞とファイルの順 | 接尾辞が先 | `choose_offset` の 2 つの表の入れ子 | 変わらない |
| 2 接頭辞つきの優先 | つきが先 | 候補の順の表 | 変わらない |
| 3 `offset.xl`・併記 | 使わない・`balloon.` が先 | 読み手と候補の順の表。後に書いた方が勝つなら `AnyShort` をやめて `Any` に入れる | 変わらない |
| 4 スコープ 2 以降 | 使う | 候補の表の「使うスコープ」 | 変わらない |
| 5 どのスコープの面か | 持ち主の面 | `push_surface_offsets` の照会先（1 つの面の切り替えが複数の窓に効く形になる） | 変わらない |
| 6 コマ・隠れている間 | 命じた面・直前の値 | `ShownOffsetQuery` が返す面。コマに追うなら、書き込みの回数を見直す | 変わらない |
| 7 利用者のずらし | 足し続ける | `settle_surface_offset` の動かした窓の腕と `offset_share` | 変わらない |
| 8 絶対の指定 | 面の値も無視 | `place_offset` の絶対の腕 | 変わらない |
| 9 頭上・足元の 0 の位置 | 窓の上下の端 | `keyword_balloon_pos` の基準 | **変わりうる** |
| 10 読めない値 | 次の候補 | 読み手が返す値（0 とするなら `Some(0)`） | 変わらない |
| 11 左右の 0 の位置 | 窓の左右の端 | P5 の左右の基準 | **変わりうる** |

**9 と 11 が外れると骨組みが変わりうる。** 差だけを足す形は「0 の位置が窓の端で決まり、面の中身によらない」ことに頼っている。SSP の基準が面の見える範囲などなら、面ごとの矩形も placement へ運び、差に「基準のずれ」を足し、記憶から除く分にも入れることになる。この 2 点を最初に測り、外れたら実装を始めずに開発者と決め直す（8.5）。9 は、上下に余地のある位置での基準と、縦だけが押し戻されるかの 2 つに分けて見る。押し戻しだけが違うなら、関門は変えずに §8 の記述を直す（8.4・8.6）。

## 先に着いた方の決め（`balloon-offset-rescale-fix`）

2026-12-23 に `origin/main` を見た時点で、同 spec は `brief.md` だけで設計は無い。この設計が先に `main` へ入れば、次が決まりになる。

- 追従の値は 1 つの組のままにする。標準の側の材料は `BalloonSettled` に置く。
- 利用者が動かしたバルーンの標準の差は、控えの側を保って解く。
- `reanchor_after_balloon_resize`（`script_balloon.rs`）の計算の形はこの spec では変えない。不具合（−435 のはずが −585）は残り、直すのは同 spec である。
- 同 spec が値を 2 つに分けるときは、`settle_surface_offset` の順 3 を「標準の側だけに足す」に替える。先に向こうの設計が入ったら、こちらがその分け方に合わせる。
- `settle_surface_offset` は、キャラクターの札のほかに、同 spec の `WaitingBalloonOps`（拡大率の処理の待ちの間に預けた操作の列）が残っているスコープも見送る。

## 文書の直し（実装のとき）

- 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の 10 行（在れば `char*.` の行も）を実装済みにする（10.4）。
- `doc/COMPAT_ARCHITECTURE.md` §8 に、【仮】の項目の確定した中身を足す（10.5）。「台本の向きが `center`・`top`・`bottom` のときの縦の基準」と `windowposition.x` のキーワードの行を、測った結果に合わせる（8.4）。

このウェーブでは、台帳も §8 も変えない。

## 残る危うさ

1. **今と位置が変わる狭い場面がある。** `balloon.alignment` が `none`・台本の値がある・利用者がバルーンを動かした・その後に標準の位置の左右の側が変わる条件になった（別のモニタへ移した、サーフェスの幅が変わったなど）、の全部がそろうとき。今はずらしの命令・左右の向きの命令・大きさの変化・シェルの切り替え・記憶への書き込みで、今置いてある側と逆の側の符号で差を取る。この設計は置いた側で取る。要件 4.2 の「実際に置いた側」に従うと、4.6 の「前と同じ位置」と、この場面だけ食い違う。
2. **次の起動で `none` の側が逆になると、記憶の往復がずれる。** 記憶から除く分は離したときの側で求めるが、起動では主のモニタの作業領域で側を決め直す。側が違うと、面の値の x の 2 倍だけずれる。直すには記憶に側を足すことになり、記憶の形式を変えない決め（要件 6.4）に反するので、直さない。
3. **拡大率の待ちの間に最初の面が出ると、当たるのは待ちの後になる。** キャラクターの窓の大きさも同じだけ遅れるので、今の動きと同じ形だが、4.4 を満たせない場面として残る。シェルの差し替えを頼んでから済むまでの間に古いシェルの面が替わったときも、5.2 の「同じフレーム」より遅れる。
4. **拡大率の待ちの間にシェルかバルーンの面を切り替えると、記憶が古いまま残る。** 待ちの間は記憶を書き直さないので、次にドラッグするか書き直すまで、読み直しや次の起動で面の値の分だけ違う所に出ることがある。警告は残る。
5. **丸め。** 拡大率か表示倍率が変わった後は、差を足した位置と解き直した位置が 1px 違うことがある。同じ倍率の中で面を行き来する分には、差が打ち消し合ってずれはたまらない。
6. **ドラッグ中の動きが今と変わる。** 今は、バルーンのドラッグ中に面の大きさが変わると、キャラクターの窓がずれた分だけバルーンも動く。要件 6.2 に従い、綴りを書かないシェルでも動かさない。

## 決まったこと（2026-12-23 設計の討議・全議題を推奨案で承認）

1. SSP の測り（点 9・11）の前に、タスク分解まで進める。測りは実装の最初に行い、外れたら実装を始めずに決め直す。`balloon-script-offset-align` の `research.md` 8 節で、`right`・`left` のバルーンが本体の窓の端からちょうど 150（指定の 100 × 1.5）にあったことは、仮の答えと合う。余白の大きいサーフェスでは確かめていない。
2. 位置を動かさずに控えを替える場面では、記憶を書き直す。
3. `none` で利用者が動かしたバルーンは、実際に置いた側で計算する（残る危うさ 1。要件 4.6 に例外を足した）。
4. ドラッグ中は、大きさの違うサーフェスに替わってもバルーンを動かさない。新しい綴りの無いシェルにも効く（要件 6.2 に明記した）。
5. 拡大率の待ちの間に最初のサーフェスが出たら、待ちの後に当てる（要件 4.4・5.2 に例外を足した）。
6. 閉じ括弧の抜けたブレスで、ずらしの行を見出しと取り違える不具合をこの spec で直す（要件 2.10）。
7. 次の起動で `none` の側が逆になるときのずれは直さない（残る危うさ 2）。

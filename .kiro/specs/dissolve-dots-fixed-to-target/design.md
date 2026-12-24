# Design Document: dissolve-dots-fixed-to-target

## Overview

**Purpose**: `blend-dither`（`d2d-dissolve`）の点の並びを、絵の置き方に依らず、サーフェスの外形の左上から数えた原寸の画素の座標だけで決める。

**Users**: この語を使うシェルの作者と、絵を時間で動かす後続の仕様（`element-keyframe-motion`）の開発者。

**Impact**: wintf が `DISSOLVE` の絵を描く 1 か所を、新しい描き方に替える。計画・節・描き直しの範囲・公開の口は変えない。等倍で置いた半透明の絵の点の並びは今と変わる。

行の番号は `main` の `e501787` の物である。`draw/` は `crates/wintf/src/ecs/graphics/visual/draw/`、`present/` は `crates/areka-emo-present/src/` を指す。この設計は Linux でコードを読んで書いた。描き方は、2026-12-24 に WARP と実機の GPU で測って案 B'' に決めた（`verification/probe.md`）。測っていない物には【未測定】と付ける。

### Goals

- 等倍・拡大縮小・反転・`--alpha`・入れ子のどの絵も、同じ 1 つの描き方で点を打つ。
- 点を数え始める所を、描く列の再生が既に持っている根の変換から求める。
- 切り抜き・層・範囲だけの描き直しで、点の並びが変わらない。

### Non-Goals

- 点を選ぶ式（D2D の `DISSOLVE`）を変えること、SSP の点の並びに合わせること。
- `BlendAtop(DISSOLVE)`。シェルに書ける語が無い。点は今までどおり写しの範囲の左上から数える。
- 縮めた大きさで直に描く絵（タスクバーの縮小など）の点の並び。

## Boundary Commitments

### This Spec Owns

- `MixMode::Blend(DISSOLVE)` の描き方と、点の原点 O の求め方（`draw/emit_dissolve.rs`）。
- 点の並びを確かめる画素のテストと、外していた 4 か所の比べ。
- `doc/COMPAT_ARCHITECTURE.md` の 2 か所と `draw/README.md` の点の原点の説明。

### Out of Boundary

- ほかの重ね方とブレンド。`DrawMethod::Blend` のほかの値は今の `BlendImage` のまま描く。
- 描く列の組み立て（`builder.rs`）・比べ（`diff.rs`）・描き直しの範囲（`damage.rs`）・`emit_read.rs`・`composite.rs`。
- `areka-emo-present` の本番のコード。
- 描画面の余白（`surface-overflow-draw`）と、テストの揺れ（`wintf-gpu-test-load-flakes`）。

### Allowed Dependencies

- `emit_dissolve.rs` が使うのは、`emit.rs` の `GroupWork`・`target_bitmap`・`report_once`、`emit.rs` も使う `prepare_dc`・`intermediate_format`、D2D の束縛だけである。`emit.rs` が `emit_dissolve.rs` を呼ぶ。`emit_read.rs` と同じ形である。
- 依存するクレートも、束縛の指示書に足す名前も無い。

### Revalidation Triggers

- `play` の `root` の平行移動が、描き先の中での「世界の (0, 0)＝外形の左上」を表さなくなる。例: 描画面の根の変換に別のずらしを足す、`DISSOLVE` を含む部分木も自動で描画面に上げる。
- まとめの 1 枚の左上（`local_aabb`）が整数でなくなる。
- 点の並びを当てにする仕様（`element-keyframe-motion`）が、動く入れ子の拡大・回転の中の点も固定したいとき（1.7 は約束していない）。

## Architecture

### Existing Architecture Analysis

- `DISSOLVE` を描く所は `draw_image`（`draw/emit.rs:439-445`）の `BlendImage` だけである。呼ぶのは、絵 1 件（`play`・`:320`）と、1 枚に描いたまとめを閉じる所（`draw_group`・`:538`）の 2 か所である。
- 変換が平行移動だけなら点は絵に付き、拡大縮小が在れば描き先に固定される（測定済み・`completed/element-transform-draw/tasks.md:316`）。
- 拡大した絵の点も、描いている 1 枚の左上から数えられると読める。1 枚の左上は、見えている絵の出入りで動く（調査 §3.2）。等倍の絵だけを直しても 1.5 は満たせない。
- 描いている途中の DC は層と切り抜きを積んでいるので、描き先を替えられない。`group_image` は同じ装置の別の DC で描き、`wrapped_image` はその DC で命令の列を記録している（`:554-620`）。同じやり方を使う。

### 点の原点 O

O は、世界の (0, 0)（描画面の持ち主の左上＝外形の左上）が、今の描き先のどの画素に在るかを表す整数の組である。`play` が受けている `root` の平行移動 (`m31`, `m32`) から求める。

`O = floor(平行移動 + 1/256)`

四捨五入は使わない。0.5 ちょうどの値は負の側で逆向きに丸まるので、1 枚の左上が整数だけ動いたときに O が同じだけ動かないことがある。0.5 は 2 倍の入れ子でよく出る。1/256 は、行列の誤差で整数をわずかに下回った値を元の整数へ戻す幅で、`sheet_aabb` の値と同じにする。平行移動が有限でないか、絶対値が 65,536 以上なら O を (0, 0) とする。

コードを読んで、どの道でも O が外形の左上になることを確かめた。

| 道 | `root` の平行移動 | O |
|---|---|---|
| 100%・近道のまとめ（層。入れ子も同じ） | 0。中身も同じ `root` で描く（`emit.rs:515`） | (0, 0)＝外形の左上 |
| 1 枚を通すまとめ（100% 以外、`-source-atop` と同居） | 節の逆行列 × (−1 枚の左上)（`:566-567`）。左上は整数（`sheet_aabb`） | 1 枚の中での外形の左上 |
| 等倍の入れ子で 1 枚を通す物・整数の位置 | 同上。入れ子の位置も引かれる | 1 枚の中での外形の左上（1.6） |
| 拡大・反転・回転した入れ子 | 同上 | 外形の左上を入れ子の局所へ写した点。入れ子が動かなければ、1 枚の左上が動いても同じ場所を指す（1.7） |
| 描き先を読む層の中身 | `root` − 写す範囲の左上（`emit_read.rs:371`）。範囲は整数 | 写した絵の中での外形の左上 |
| 1 px に満たないずれ・`--scaling` | `root` は変わらない。ずれは絵の行列（`world_mat`）だけに入る | 変わらない（1.2・1.3） |
| 余白つきの描画面・100%（後の仕様） | 余白の（左, 上）。整数 | 外形の左上 |
| 反転して表示する描画面（倍率が負の軸） | 根の変換に幅か高さが足される（`systems/render.rs:44-51`）。`DISSOLVE` の絵は 1 枚を通すまとめの中に在り、1 枚は原寸で描いてから反転する | 1 枚の中での外形の左上。点の並びは絵ごと反転して見える |
| 自動で上げた描画面（`Segment`） | 恒等だが、世界の (0, 0) は描画面の左上に替わる | **外形の左上にならない**。ただし `SOURCE_OVER` でない件を含む部分木も、まとめの中の節も上げない決まりなので（`draw/README.md` の「見送りと戻し」）、`DISSOLVE` の絵は通らない |

DC はどれも 96 DPI で、1 DIP が 1 画素である（`composite.rs` の `SetDpi`・控えの絵の `dpiX`）。DIP と画素の読み替えは要らない。

まとめを閉じる所の O も、まとめの中の `root` ではなく、親の `root` から求める。まとめの 1 枚は親の描き先に載る 1 枚の絵だからである。このため `draw_group` は `draw_image` に親の `root` を渡す。

### 描き方（案 B''）

D2D の `DISSOLVE` は、描き先で見えている範囲が変わると点の並びが別の物になる。このため、`DISSOLVE` を描き先へ直に描かない。いつも同じ大きさの作業用の絵の全面で点を打ち、その答えを描き先へ置く。

1. 描き先を、O から数えて 256 画素ごとの格子に分ける。格子 (i, j) の左上は `O + (i, j) × 256` で、番号は負にもなる。
2. 絵の外接矩形を外向きに丸めて `2 × max(1, 拡大率)` 画素広げ（`diff.rs` の件の外接矩形と同じ余白。補間の指定の無いまとめを 4 倍より大きく拡大すると、縁のにじみが 2 画素を超えるため）、描き先の絵の範囲と交わらせる。それに掛かる格子のそれぞれで、次の 2 つを行う。
   1. 作業用の DC で、`picture`（256×256・透明から始まる）へ絵を描く。変換は `今の DC の変換 × 平行移動(−格子の左上)`、描き方は `DrawImage`・`SOURCE_OVER`・その件の補間である。
   2. 同じ DC で、`dots`（256×256・透明から始まる）へ `picture` を `BlendImage(DISSOLVE)`・恒等・最近傍で描く。
3. 全部の格子の `dots` を描き終えてから、元の DC の変換を `平行移動(格子の左上)` だけにして、`dots` を 1 枚ずつ `DrawImage`・`SOURCE_OVER`・最近傍で置く。途中で失敗しても、描き先には何も載っていない。
4. 元の DC の変換を戻す。

点は 256 画素ごとに繰り返す。格子の線は O だけで決まるので、絵が動いても点は変わらない。補間は `picture` へ描くときに 1 度だけ掛かり、置くときは整数の平行移動なので、色も縁も二重ににじまない。

**作業用の絵の持ち方**:

- 作業用の DC と `picture` は、描画面ごと（`GroupWork`）に 1 つだけ持つ。`picture` は `dots` を描き終えたら（`EndDraw`）次の格子に使い回す。
- `dots` は、節・用途・格子の番号ごとに 1 枚持つ。元の DC の `EndDraw` までは、置いた `dots` がまだ読まれていないことがある。1 枚を別の格子や別の絵に使い回すと、その中身を書き換えうるためである。鍵が同じなら、同じ回の再生の中で描き直しても中身は同じになる。このために、範囲だけの描き直しでも `dots` は格子の全面を描き、描く範囲で切らない。
- 用途は、節の絵とまとめを閉じる絵を分ける。同じ節がどちらも描くことがあるためである。
- 再生 1 回で使わなかった `dots` は、その再生の終わりに放す。1 枚も残らなければ DC と `picture` も放す。装置が替わったときと、描くのに失敗したときは全部を捨てる。
- 1 枚は 256 KB（`f16` は 512 KB）である。300×400 の絵なら `dots` は 4〜9 枚になる。

### 試しの答え

P1〜P7 の数は `verification/probe.md` に在る。

| 描き方 | 答え |
|---|---|
| 案 B（命令の列を O に置いて `BlendImage`） | 外れた。小数の位置・回転・層・切り抜きで点が変わる |
| 案 B'（格子ごとの絵を描き先へ直に `BlendImage`） | 外れた。同じ場面に加えて、絵の位置でも点が変わる |
| 案 B''（上の描き方） | WARP と実機の GPU、`u8` と `f16` のどれでも、外れた場面が 0 |
| 案 B'' の格子を 1,024 にする | WARP の `f16` で、整数の位置の色が 7.85／255 ずれる。2.2 に合わない |

測っていない事は、`dots` を使い回す形、まとめの中から呼ぶ形、費用である。前の 2 つは T6・T13・T14 で確かめる。

### 主な決め

| # | 決め | 理由 | 退けた形 |
|---|---|---|---|
| 1 | 等倍も拡大縮小も案 B'' に通す | 今の拡大の道は点の原点を選べず、1.5 を満たせない。描き先へ直に `DISSOLVE` を描くと、小数の位置・回転・切り抜きで点が変わる | 等倍だけ直す形、変換をわずかに崩して行列の道に乗せる形（案 A・縁の α が減ると不透明な画素が抜ける） |
| 2 | O は `root` から求め、まとめの 1 枚の範囲は変えない | `builder.rs` と `diff.rs` を触らずに、上の表の全部が 1 つの式で決まる | 1 枚に局所の (0, 0) を必ず含める形（余白が付くと左上がまた動く） |
| 3 | 新しいファイルに置く | `emit.rs` は 631 行ある。`emit_read.rs` と同じ分け方になる | `emit.rs` に書き足す形 |
| 4 | 作業用の絵を作れなければ、今の描き方で描き、`error!` をプロセスで 1 度残す | 点の並びがずれるだけで、絵は見える。周りの作りと同じ | その件を描かない形 |
| 5 | 余白つきの点のテストは、後に着地した側が足す | どちらが先でも、先の側のテストは相手の型を要らない | — |

### Technology Stack

今の構成（Rust 2024・Direct2D・WARP のテスト）のままで、足す物は無い。

## File Structure Plan

### 新しいファイル

| ファイル | 責務 |
|---|---|
| `draw/emit_dissolve.rs` | 点の原点、`DISSOLVE` の描き方、作業用の絵の控え（`DotWork`）。250 行ほど |
| `draw/emit_dissolve_tests.rs` | 原点の計算（画面なし）と、点の並び（WARP）。wintf の口で書ける物 |
| `draw/emit_dissolve_sheet_tests.rs` | 倍率・まとめ・入れ子の中の点の並び（WARP。T4〜T7） |
| `present/dissolve_dots_warp_tests.rs` | シェルの語・コマ・後から当てる値での点の並び（WARP） |
| `.kiro/specs/dissolve-dots-fixed-to-target/verification/probe.md` | P1〜P7 の記録と、採った形、実機の GPU を確かめたか |

P1〜P7 の試しのコードは、記録を終えて消した。

### 変えるファイル

| ファイル（今の行数） | 変える事 |
|---|---|
| `draw/emit.rs`（631） | `draw_image` に親の `root` を渡す引数を足し、`Blend(DISSOLVE)` だけを `draw_dissolve` へ回す。呼び手 2 か所の引数。`GroupWork` に `DotWork` を持たせ、`begin`・`sweep` で一緒に始めて放す。`emit` の説明に点の原点を足す |
| `draw/mod.rs`（41） | モジュールの宣言 |
| `draw/README.md`（146） | 「まとめの節」の後に、点の原点の数行 |
| `crates/wintf/src/ecs/graphics/composite_read_damage_tests.rs` | まとめの左上が動く場面と、小数の位置・回転の絵の場面のバイト一致を足す |
| `present/offscreen.rs`（153） | 新しいテストの宣言だけ |
| `present/element_fit_warp_tests.rs`（500） | `:345` を `words()` へ。`words_without_dots` と説明を消す。割合のテストに等倍の組を足す |
| `present/element_alpha_warp_tests.rs`（292） | `:69`・`:172-173` を `words()` へ。`use` の行 |
| `present/look_warp_tests.rs`（590） | `:365-367` を `words()` へ。`use` の行 |
| `doc/COMPAT_ARCHITECTURE.md` | `:527` の行と、`:848` の項 |

どのファイルも 1,000 行の目安に収まる。`diff.rs` の注記「模様が描き先の画素の座標で決まる」は、直した後に正しい説明になるので変えない。

## Components and Interfaces

| Component | File | Intent | Req |
|---|---|---|---|
| DotOrigin | `draw/emit_dissolve.rs` | `root` から O を求める | 1.5, 1.6, 1.7 |
| DissolveDraw | `draw/emit_dissolve.rs` | O から数えた点で絵を描く | 1.1〜1.4, 2.1〜2.4 |
| DotWork | `draw/emit_dissolve.rs`（持つのは `GroupWork`） | 作業用の DC と絵を使い回す | 2.3, 2.6 |

```rust
/// 世界の (0, 0) が描き先のどの画素に在るか（`DISSOLVE` の点を数え始める所）。
pub(super) fn dot_origin(root: Matrix3x2) -> (f32, f32);

/// 絵 `image` を今の DC の変換で `DISSOLVE` で重ねる。点は `origin` の画素から数える。
/// `exact` は描き先での絵の外接矩形。戻るとき DC の変換は呼ぶ前と同じ。
///
/// # Safety
/// 呼び手が `dc` の `BeginDraw` の中で呼ぶ。`dc6` は `dc` と同じ DC。
pub(super) unsafe fn draw_dissolve(
    dc: &ID2D1DeviceContext,
    dc6: &ID2D1DeviceContext6,
    image: &ID2D1Image,
    interpolation: D2D1_INTERPOLATION_MODE,
    origin: (f32, f32),
    exact: Aabb,
    key: (Entity, DotUse),
    work: &mut GroupWork,
);

/// `dots` の用途。
pub(super) enum DotUse {
    /// 節の絵。
    Item,
    /// まとめを閉じる絵。
    Sheet,
}

/// 点を打つ作業用の DC と絵の控え。
pub(super) struct DotWork { /* 装置・DC・picture・(節, 用途, 格子の番号) ごとの dots */ }
```

- **DotWork**: 初めて `DISSOLVE` を描くときに作る。DC は描き先と同じ合成の色空間で `prepare_dc` を通し、96 DPI にする。絵の形式は `GroupWork` の控えと同じ（`intermediate_format`）。`DISSOLVE` の無いサーフェスでは作らない。格子を描く間にほかの絵を描かないので、入れ子でも DC と `picture` は 1 つで足りる。`GroupWork` の控えの数（`created`・`len`）には数えず、テスト用に別の数を持つ。
- **費用**: 掛かる格子 1 つにつき、作業用の DC の `BeginDraw`／`EndDraw` が 2 回増える【未測定】。
- **`--alpha` の絵・入れ子の面**: `group_image` が返す絵（作業用の絵か、それを包んだ列）を、そのまま `picture` へ描く。中の `DISSOLVE` の絵は中の `root` で、閉じる `DISSOLVE` は親の `root` で数えるので、両方が同時に在っても混ざらない。
- **描き直し**: 1 枚の左上が変われば、まとめの項の鍵（`local_aabb`）と中の件の鍵が変わる。描画面の根の変換が変われば全部を描き直す。O だけが変わって描き直されない場面は無い。描き先を読む層の写す範囲が変わったときは、O も同じだけ動くので画面の点は変わらない。
- **近道の対象外**: 点が描き先に残るので、前の画素を写して動かすと点も動いてしまう。`unscrollable` の印は今のまま要る（2.5）。

## Requirements Traceability

| Requirement | Summary | Components | Tests |
|---|---|---|---|
| 1.1 | 等倍の絵が動いても点が残る | DissolveDraw | T2, T8, T14 |
| 1.2 | X・Y、コマ、位置のずれ（小数） | DissolveDraw | T3, T8 |
| 1.3 | 画像ファイルと `--scaling` で同じ | DissolveDraw | T9 |
| 1.4 | `--alpha`・入れ子の面 | DissolveDraw（`draw_group` から） | T8, T9 |
| 1.5 | 外形の左上から原寸で数える | DotOrigin・DissolveDraw | T1, T4, T5, T15 |
| 1.6 | 等倍の入れ子の中 | DotOrigin | T6 |
| 1.7 | 拡大などをした入れ子の中 | DotOrigin | T1, T7 |
| 2.1 | 割合・不透明・透明 | DissolveDraw | T10, T11 |
| 2.2 | 色がにじまない | DissolveDraw | T2 |
| 2.3 | 決定論 | DissolveDraw・DotWork | T11, T13 |
| 2.4 | 範囲だけの描き直しとの一致 | DissolveDraw・DotOrigin | T12 |
| 2.5 | 近道の対象外 | 変更なし（`diff.rs`） | T11 |
| 2.6 | `DISSOLVE` が無ければ同じ | `emit.rs` の分岐・DotWork | T11, T13 |
| 3.1, 3.2 | 画素のテスト・前は赤 | — | T2〜T10 |
| 3.3, 3.4 | 外した比べを戻す | — | T9 |
| 3.5 | 今のテストを残す | — | T11 |
| 3.6, 3.7 | 測って記録・実機 | `verification/probe.md` | P1〜P7 |
| 4.1, 4.2, 4.3 | 文書 | `doc/COMPAT_ARCHITECTURE.md` | — |

## Error Handling

| 起きる事 | 動き |
|---|---|
| 作業用の DC か絵を作れない、描き先の大きさを取れない、作業用の DC の `EndDraw` が失敗する | DC の変換を戻し、その件を今の `BlendImage` で描く。`error!` に実体・`HRESULT` を残す（プロセスで 1 度・`report_once`）。`DotWork` は捨て、次の回に作り直す |
| `BlendImage` を持たない Windows | 今のまま `SOURCE_OVER` に落ちる。新しい描き方へは来ない |
| O を決められない（有限でない・絶対値 65,536 以上） | O を (0, 0) とする。点は描いている 1 枚の左上から数えられる |

## Testing Strategy

「重なる所」は、動かす前と後の両方で絵が覆う所を指す。補間が混ざる場面では、縁から補間の届く幅を除く。色の違いで点を見分けるので、下には何も置かないか一様な絵を置く。

| # | ファイル | テストの名前 | 比べる物 |
|---|---|---|---|
| T1 | `emit_dissolve_tests.rs` | `the_dot_origin_moves_with_the_corner_of_the_sheet` | 画面なし。恒等は (0, 0)。平行移動 t（0.5・−0.5・整数・整数に 1e-4 足りない値を含む）と整数 n で `O(t − n) = O(t) − n`。有限でない値と 65,536 は (0, 0) |
| T2 | 同 | `dots_stay_when_a_plain_picture_moves` | **本仕様の前は赤**（3.2）。色が画素ごとに違う α 128 の絵を (1, 0)・(3, 2)・外形の左上の外へ動かし、重なる所の「載ったか」が同じ。載った画素の色は、合成の前の色と 1 チャネル 1 以内で同じ（2.2。8 ビットの乗算済みの値を戻すときの丸めの分） |
| T3 | 同 | `dots_stay_when_a_picture_moves_by_a_fraction` | 一様な絵を 0.25・0.5・0.75 ずらし、縁を除いた重なる所がバイトで同じ |
| T4 | `emit_dissolve_sheet_tests.rs` | `dots_do_not_depend_on_the_root_scale` | まとめごと描く。根の拡大 1.25・1.5・2 の答えと、100% の答えを同じ倍率・線形で広げた絵が、縁を除いて ±1 で同じ。検体は、1 枚の左上が (0, 0) でない配置と、2 倍の絵を含む |
| T5 | 同 | `dots_stay_when_another_picture_changes_the_corner_of_the_sheet` | 左端と上端に掛かる別の絵を、出す・消す・動かす。離れた `DISSOLVE` の絵の画素が、根の拡大 1 で `BlendAtop` の絵が同居する場合はバイトで、1.25 の場合は ±1 で同じ。絵は等倍と 2 倍の両方（等倍だけだと本仕様の前でも緑になりうる） |
| T6 | 同 | `dots_inside_a_plain_nested_group_stay_when_it_moves` | 等倍の入れ子を整数で動かす。近道の層、`MULTIPLY` で重ねるまとめ（1 枚を通す道）、`BlendAtop` の絵を中に持つまとめの 3 つ。最初の 1 つは、入れ子なしで同じ場所に置いた絵ともバイトで同じ |
| T7 | 同 | `dots_inside_a_scaled_nested_group_stay_while_it_rests` | 2 倍・反転・回転した入れ子は動かさず、中の `DISSOLVE` の絵と、左上の端の別の絵を動かす。重なる所が同じ（2 倍・反転はバイトで、回転は ±1）。入れ子の位置は、O の元の値が −0.5 になる (1, 1) を含む |
| T8 | `dissolve_dots_warp_tests.rs` | `a_dithered_picture_keeps_its_dots_when_it_moves` | element の X・Y、コマの位置、`Look.translate`（整数と 0.5）で動かす。それぞれ、画像だけ・`--alpha,102`・入れ子の面の 3 種。重なる所が同じ |
| T9 | `element_fit_warp_tests.rs`・`element_alpha_warp_tests.rs`・`look_warp_tests.rs` | 今の名前のまま | 4 か所を `words()` に戻す。許しは 1 のまま広げない。丸めの差だけで点が違う組が出たら、その組の `d2d-dissolve` だけを外し、不透明度の一様な絵を使うテストを T8 のファイルに足す（3.4） |
| T10 | `element_fit_warp_tests.rs` | `dissolve_keeps_the_share_of_dots` | 等倍と等倍 ＋ `--alpha,102` を足す。24×20 の絵を足して、数える画素を今の組と同じ数にする。差 0.08 まで |
| T11 | 今のテスト | `draw_methods_dissolve_is_deterministic_and_keeps_opaque_and_clear_on_warp`・`dissolve_items_match_full_bytes`・`integer_move_of_a_dissolve_subtree_is_redrawn_without_copy`・`diff_tests.rs`・`emit_blend_tests.rs`・`emit_group_work_tests.rs` | 変えずに緑 |
| T12 | `composite_read_damage_tests.rs` | `dissolve_in_a_group_whose_corner_moves_matches_full_bytes` | まとめの中の左端の絵を動かす・隠す回に、範囲だけの描き直しと全部の描き直しがバイトで同じ。`check_frames` で拡大 1・1.25 と `u8`・`f16`。小数の位置と回転の `DISSOLVE` の絵の一部に、動く別の絵が掛かる場面も同じに比べる（描き直しの計画が絵の全体まで広げるので、前の描き方でも緑）。絵を途中で切る矩形を手で渡す `redrawing_a_part_of_a_dissolve_picture_matches_full_bytes` は、前の描き方で赤になる |
| T13 | `emit_dissolve_tests.rs` | `a_tree_without_dissolve_makes_no_dot_work` | `DISSOLVE` の無い列では `DotWork` を作らない。在る列では 2 回目に新しい絵を作らず、画素が同じ。`DISSOLVE` の絵が無くなれば放す |
| T14 | 同 | `dots_continue_across_the_tiles` | O から 256 画素の線と 0 の線をまたぐ絵で、不透明な画素が抜けず、二重に載らず、動かしても重なる所の点が同じ。1 回の再生に `DISSOLVE` の絵が 2 枚在っても、それぞれを単独で描いた答えと同じ |
| T15 | 同 | `dots_do_not_change_under_a_clip_or_a_layer` | 小数の位置と回転の絵を含め、矩形の切り抜き・図形の切り抜き・不透明度の層の中で描いた画素が、掛けない答えと点の並びで同じ。矩形の切り抜きはバイトで比べる |

- T5 の 1.25 と T7 の回転に ±1 を許すのは、1 枚の左上が動くと最後の線形の描画の行列と元の座標が変わり、点が同じでも丸めが違いうるためである【未測定】。±1 を超えたら、許しを広げる前に差を `probe.md` に記録し、点が動いたのかを見分ける。
- 画面の外の描き手（`present/offscreen.rs`）は原寸のまとめを通さない。このため、倍率と 1 枚の左上のテスト（T4〜T7・T12）は wintf の側に置く。
- 作業用の絵を作れない場面は WARP で起こせないので、テストを書かず、コードを読んで確かめる。
- `surface-overflow-draw` と本仕様のうち、後に着地した側が、余白つきのテストを 1 本足す。「`DISSOLVE` の絵を含む面を、余白 0 と、4 辺の違う余白で描き、外形の内側がバイトで同じ」という形で、倍率は 100% と 125% とする。端数の倍率で縁の 1 画素を除くのは、向こうの設計の T2 と同じである。本仕様が後なら `present/presenter/overflow_warp_tests.rs`、先なら向こうの T2 の検体に `blend-dither` の絵を足す。
- 実機の GPU で T2・T5・T7 を 1 回走らせ、結果を `probe.md` に書く（P1〜P7 は測り終えた）。走らせられなければ「確かめていない」と書く（3.7）。完了の条件にはしない。実機で赤なら、開発者に報告する。

## 文書の文面

- **`blend-dither` の行（4.1・4.3）**: 括弧の断りを外し、次の事を書く。「散らし方の座標は、サーフェスの外形の左上から原寸の画素で数える。絵の位置・大きさ・向き、表示の倍率、ほかの絵の出入りで変わらない。等倍で整数の位置に在る入れ子の面の中も同じに数える。拡大・反転・回転した入れ子の中は、その入れ子が動かない間だけ変わらない。`element-transform-draw` の要件 5.2 の例外 (a) は要らなくなった」。出典の列に `dissolve-dots-fixed-to-target` を足す。
- **§8 の「今の見え方で知っておくこと」（4.2）**: `d2d-dissolve` の項を消す。

## 討議で決めたこと（2026-12-23・開発者が推奨どおり一括で承認）

1. 描き方は、2026-12-24 の測定で案 B と案 B' が両方とも外れたため、案 B'' に替えた。開発者が 2026-12-24 に承認した。
2. 点の並びが 256 画素ごとに繰り返すことを認める（同じ承認。1,024 画素の格子は 2.2 に合わない）。座標だけで決まる約束は守られる。
3. 作業用の絵を作れないときは、今の描き方で描き、`error!` を 1 度残す。
4. 実機の GPU では実装のときに 1 回試す。できなければ「確かめていない」と記録する。

## 確かめていないこと

- T9 で丸めの差が出ないこと。検体の値は整数になるように作られているので出にくいと読めるが、測っていない。
- Intel Arc のほかの GPU での点。
- 点の絵が毎フレーム動くときの、作業用の絵を描く費用。`element-keyframe-motion` が負荷を測るときに見る。

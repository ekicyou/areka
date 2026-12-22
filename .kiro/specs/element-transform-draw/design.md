# Design Document: element-transform-draw

## Overview

**Purpose**: element定義の `--scaling`・`--alpha` を ukadoc のとおりに描き、描いている絵を名指しして変形・透過度・切り抜きを後から当てる口を作る。

**Users**: `--scaling`・`--alpha` はシェルの作者と利用者が使う。後から当てる口は、値を時間で変える後続の仕様（`element-keyframe-motion`・`element-keyframe-image`）の開発者が使う。

**Impact**: 今の合成の計画（`DrawPlan`）は「どの絵を・どこに・どの重ね方で」だけを運ぶ。これに「描く大きさと反転」「不透明度」「変形」「どこから来た絵か」を足す。計画を描画の節へ写す道（`DrawNodes`）は 1 本のままにし、画面と画面の外の書き出しが同じ答えになる形を保つ。

### Goals

- `--scaling` の 2 つの形・反転・`--alpha` が、動く絵・描画メソッド・入れ子の面・外形・クリック・書き出しのどこでも同じ数で効く。
- element 1 枚・アニメーションのまとまり・サーフェス全体へ値を渡すと、合成の計画を作り直さずに、同じフレームで正しい止まった絵が出る。
- どちらも使わないとき、計画の項・描画の節・層・描き直しの範囲・記録が、この仕様の前と同じである。

### Non-Goals

- 値を時間で変えること、値の重ね方、`em`・`%` の換算、足元を中心にする既定。
- 外形からはみ出した分を見せること。
- `--source`・色と明るさ・3 次元の回転・描画メソッド `scaling`・バルーンの窓。

## Boundary Commitments

### This Spec Owns

- `--scaling`・`--alpha` の読み方と、元画像の大きさから描く大きさと反転を求める計算。
- 静的な大きさの答え（`Fit`）。計画・面ごとの外形・シェルの外形・画素の上限・当たりの持ち込みは、全部この 1 つの答えを読む。
- 計画の項が持つ出どころの表と、対象を指す値（`PicturePath`）。
- 対象へ当てる値の型（`Look`）・掛ける順・中心・親子の掛け算・潰れた絵の扱い。
- 当てた値の置き場（表示の対象ごと）と、値だけが変わったときの描き直しの口。
- wintf のまとめ（`VisualGroup`）を閉じるときの、不透明度と、行列で描くときの補間。

### Out of Boundary

- いつ・どの値を当てるかの判断。本仕様は「今の値の全部」を受け取って描くだけで、時計も台帳も持たない。
- フレームの相を足すこと（`crates/areka-runtime/src/frame.rs` は変えない）と、フレームを起こすこと。
- 窓ごとの倍率・反転・不透明度（`TagScale`・`set_target_opacity`）。
- 外形・窓の大きさ・クリックの線（α が 128 以上）・当たりの名前の範囲を、後から当てた値で変えること。
- 記録の新しい種類（`shell/model.rs` の列挙）。

### Allowed Dependencies

- 向きは今のまま: `areka-parsers` → `areka-emo-atlas` → `areka-emo-compose` → `areka-emo-present`（＋ `wintf`）。逆向きの参照は誤りとする。
- `areka-emo-compose` は wintf・D2D を知らない。行列は自前の `Affine`（数 6 つ）で持ち、`windows_numerics` の型にするのは `areka-emo-present` の `draw_nodes.rs` だけ。
- `wintf` は areka の語（element・サーフェス）を知らない。
- 依存するクレートの足し外しはしない。`wintf` の D2D の束縛は足さない（`crates/wintf/src/bindings.rs` は同じウェーブの別の仕様が触る）。`areka-emo-present` の自分の束縛には、定数を 3 つ足す（`CLSID_D2D1Border`・`D2D1_BORDER_MODE_HARD`・`D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC`）。
- 触らないファイル: `crates/areka-parsers/src/shell/{decode,model,mod}.rs`・`crates/areka-emo-atlas/src/lib.rs`・`crates/areka-runtime/src/frame.rs`・`frame/work_area_sync.rs`・`crates/wintf/src/ecs/window/mod.rs`・`crates/wintf/src/bindings.rs`・`crates/tool-bindings/src/wintf.txt`・`Cargo.toml`・`Cargo.lock`。

### Revalidation Triggers

- `PicturePath` の段の並びか `Look` の欄・単位が変わる → `element-keyframe-motion`・`element-keyframe-image`・`keyframe-script-control`。
- `set_target_looks` の「毎回、全部の値を渡す」約束か、呼ぶ位置（フレームの相の中・表示の指令の後）が変わる → 同上。
- 外形を超えた分の扱い、外形の原点が変わる → `surface-overflow-draw`。
- `VisualGroup` の閉じる順が変わる → wintf のまとめを使う全部（`mount.rs` の原寸のまとめを含む）。
- `PlanItem` の形が変わる → `DrawNodes`・`GpuAtlas::prepare`。

## Architecture

### Existing Architecture Analysis

- 面を読み込むとき: `fold.rs` が element定義を `NormalizedElement` にし、`bind_atlas` が絵の番号・動く絵・`import`・外形の表を順に決める。元画像の大きさはこの束縛の後で初めて分かる。
- 表示のとき: `plan.rs` が命令の列（`BlitOp`）と入れ子の印（`Mark`）を作り、`plan_mix.rs` が計画の項（`PlanItem`）へ写し、`cache.rs` が計画を覚え、`draw_nodes.rs` が節へ写す。画面の外の書き出しは別の使い捨ての木へ、同じ `DrawNodes` で写す。
- 計画の節は全部、原寸のまとめ 1 つ（`mount.rs` の `group`）の下に在る。中は原寸で描かれ、表示の倍率 k は最後に線形で掛かる。中の節が 1 つ変わると、まとめの中は全部描き直される。
- wintf の 1 つの節の中の順は、外から「不透明度の層 → まとめ → 切り抜き」。不透明度 0 の節は、部分木ごと描かれない（`world_visual.rs` の `fill_world_visuals`）。

### Architecture Pattern & Boundary Map

採る形は「計画を 1 種類に保ち、値を当てた計画を純粋な関数で作る」。静的な値は計画の項に初めから入る。後から当てる値が在るときだけ、`apply_looks` が「計画＋値 → 同じ型の計画」を作り、今の `DrawNodes::sync` と `render_plan_at` に渡す。

```mermaid
graph TB
    Options[ElementOptions]
    Fits[ElementFits]
    Outline[Extent and bounds walk]
    Hits[Hit regions]
    Plan[DrawPlan]
    Cache[ComposeCache]
    Looks[Looks per target]
    Apply[apply looks]
    Nodes[DrawNodes]
    Leaves[GpuAtlas]
    Group[wintf VisualGroup]
    Screen[Screen]
    Dump[Offscreen picture]

    Options --> Fits
    Fits --> Outline
    Outline --> Fits
    Fits --> Hits
    Fits --> Plan
    Plan --> Cache
    Cache --> Apply
    Looks --> Apply
    Cache --> Nodes
    Apply --> Nodes
    Leaves --> Nodes
    Nodes --> Group
    Group --> Screen
    Group --> Dump
```

**主な決め**

1. **不透明度は、重ねる前の 1 枚に掛ける**。不透明度が 1 未満の項は、重ね方に関わらず節をまとめにし、まとめが閉じる前の 1 枚に不透明度を掛けてから重ねる。wintf の `VisualGroup` に `opacity` の欄を足す。この欄は 0 でも節を消さない。今ある節の不透明度（`Visual.opacity`）は使わない。0 のとき節の範囲が親に伝わらず、外側の `reduce` のまとめまで消えるからである。普通の重ねで整数の位置に在る絵は、今の近道（層 1 枚）を通る。下の「不透明度 0」を見よ。
2. **拡大縮小・反転・回転は、描くたびに D2D が行列で行う**。絵は原寸のまま持ち、`Fit`（静的な大きさと反転）から作った行列と後から当てる値の行列を掛け合わせて、節の `VisualTransform` に入れる。静的な値と後から当てる値は同じ道を通り、絵 1 枚なら画素の補間は 1 度だけになる。拡大縮小した絵は、どこにも作り置かない。
3. **身元は、項とは別の列に置く**。計画は、出どころの表と、項ごとの出どころの番号を持つ。項そのものには入れない。`DrawNodes` は前の項と今の項が等しいかで節を書くか決めるので、見え方に関わらない身元を混ぜないためである。節にも身元を持たせない。節は今までどおり並びの位置で使い回すので、値が別の絵へ移る道が無い（11.3）。
4. **値は表示の対象ごとの欄に置く**。合成メモの鍵には入れない（11.7）。合成メモが捨てられた直後の 1 回だけは、値だけの変化でも計画を組み直す。

**退けた形**: 拡大縮小した絵を GPU に作り置く形は、wintf の行列と同じ仕事を別の道でもう 1 度作ることになり、動く絵ではメモリが際限なく増える。節 2 段だけで不透明度を掛ける形は、不透明度 0 の `reduce` が効かない。節へ直に値を書く形は、`sync` と値の書き込みの 2 つの書き手が同じ節を触り、書き出しが同じ計算を別に持つ。詳しい比べは `research.md`。

### 行列で描くときの補間と縁（5.7〜5.9）

今の節は、`VisualTransform` を付ければそのまま行列で描かれる。足りないのは、縁と縮小の平均だけである。今の葉はアトラスの頁から直に `DrawBitmap` するので、2 倍にすると縁の α が 191 に薄れ、`HIGH_QUALITY_CUBIC` で縮めると頁の隣の絵の色がにじむ。そこで、行列を持つ項は次のように描く。

| 描く物 | 描き方 |
|---|---|
| 絵 1 枚 | 原寸の頁から「Crop（縁を固く）→ 色の直し → Border（縁の画素を外へ延ばす）→ 元画像の大きさで切る `DrawImage`」を記録した葉を、節の行列で再生する |
| まとめの 1 枚（入れ子の面・まとまり・全体・不透明度が 1 未満の絵） | 中を原寸で描いた 1 枚を、`DrawBitmap` を 1 件だけ持つ命令の列に包み、節の行列と重ね方で描く |

補間は、静的な `Fit` がどちらかの軸を縮めるときだけ `D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC`、ほかは `D2D1_INTERPOLATION_MODE_LINEAR` とする。後から当てる値では選び直さないので、動いている途中で描き方が替わらない。

2026-12-22 に、使い捨ての画素の試しで測った（縮小・2 倍・反転・まとめは WARP と実 GPU の両方で差は 1 以内。1.5 倍・301×203・回転は WARP だけ。コードは消した。数は `research.md` の「行列で描く形の測り」）。

- 縮小: 8 画素に 1 本の黒い縦線を 64→8 にすると 222〜225（平均の値は 223・SSP も 223）。64→33 でもどの線も残る。隣の絵の色は出ない。
- 縁: 2 倍・1.5 倍・1/8・33/64 と、301×203 を 6 通りの大きさにした絵で、縁の α は全部 255、外へのにじみは 0。
- 反転: 原寸の反転は、画素の並べ替えと一致した。
- 回転: 30 度回した絵の縁は滑らかで、内側に欠けは無く、隣の絵の色も出ない。
- まとめ: 不透明度 1・0.5・0 と `SOURCE_OVER`・`DESTINATION_IN`・`BOUNDED_SOURCE_COPY` の組が、縮小でも拡大でも正しい。

ほかの物との関わりは次のとおり。

| 相手 | 決め |
|---|---|
| 行列を持たない項 | 今の葉をそのまま使う。命令も節も変わらない |
| 表示の倍率 k | 中を原寸で描いてから、今と同じ線形の k 倍が掛かる |
| F16 の合成・色の直し（`LeafTone`） | 直しは葉の中で、縁を延ばす前に掛ける。平均は線形の値で行い、絵もまとめも同じ濃さになる。直しを葉の外に掛けると、2 倍で縁が 191 に薄れる |
| `--clipping` の絵 | Crop で矩形の外を落としてから縁を延ばすので、矩形の外の画素は混ざらない |
| 動く絵 | コマごとの葉（命令の列）を今と同じく覚えるだけで、絵は増えない |
| 透明な縁を切り詰めた絵 | 切り詰めた辺では、頁の透明な余白 1 画素を Crop に含める。延ばされるのは透明な画素になり、広げた縁が元画像と同じにぼける |
| 描き直しの範囲 | 縮める `HIGH_QUALITY_CUBIC` は描く範囲で答えが 1 変わりうる。項の補間を節にも書き、`diff.rs` に今ある決まり（`downscaling_hqc`）で範囲を全面にする。まとめの範囲も同じ決まりで求める |

両軸の一方を縮めて他方を広げる絵（`50%,200%` など）は、広げる軸も `HIGH_QUALITY_CUBIC` になる。2 倍の境目の画素で、線形との差は 6〜30 である。

### 不透明度 0・倍率 0・空の切り抜き（3.3・9.7・9.8・9.11・9.13）

これらは全部「**全部の画素が透明な 1 枚**」として扱う。違いは、その 1 枚が占める範囲である。

- **不透明度 0**: 範囲は変わらない。変形と切り抜きを残し、項の不透明度を 0 にする。
- **倍率 0・空の切り抜き・潰れた絵**: 範囲は空である。範囲を持つ項（`replace`・`asis`）は、黒の塗りも含めて計画に出さない。範囲を持たない項は、変形と切り抜きを外して不透明度を 0 にする。

この分け方で、動きながら薄くなる絵も、縮んで消える絵も、0 に着いたコマで透明になる場所が跳ばない。重ね方ごとの答えは次のとおり。

| 項 | 節の形 | 見え方 | クリック |
|---|---|---|---|
| 重ね方が普通の絵・まとめ | `VisualGroup { mix, opacity: 0 }`。`build` が中身の命令を飛ばすが、範囲は親の外接矩形に入ったまま | 何も描かない。外側に `reduce` のまとめが在れば、そのまとめは働く | 下の絵の α がそのまま残り、下に何も無ければ後ろの窓へ通る |
| `reduce`・`interpolate`・ブレンドなど | `VisualGroup { mix, opacity: 0 }`。飛ばされない | 透明な 1 枚を `mix` で重ねる。`reduce` は下の絵を消す | 消えた所は α が 0 になり、後ろの窓へ通る |
| `replace`・不透明度 0 | 同上＋今ある範囲の切り抜き（変形した先の場所） | 絵が今在る範囲が透明になる | 同上 |
| `replace`・範囲が空 | 項を出さない | 何も変わらない | 下の絵の α のまま |

- 静的な値でも後から当てた値でも、同じ項・同じ節を通る。クリックはどちらも描いた面の α を読むだけで、別の判定を足さない。
- `--alpha,1` から `--alpha,0` へ、入れ子の中の絵でも途切れずにつながる。
- **今の扱いを変えない所**: 全部が透明な画像ファイルの `reduce` は、今は計画に入らず、下の絵を消さない。14.1 のとおりそのままにする。

### 掛ける順と中心（9.1〜9.6・10.4）

点 p を対象の範囲の左上からの座標、C を中心、行ベクトルで

`p' = (p − C) · S · K · R + C + T`

とする。S は倍率、K はせん断（`x' = x + y·tan(横)`・`y' = y + x·tan(縦)`）、R は回転（画面の上で時計回りが正）、T は位置のずれ。計算は f64 で行い、最後に f32 へ直す。親の値は、子の値を掛けた答えに続けて掛ける。

静的な大きさと反転 F は、element の中で先に掛かる。後から当てる値の中心と範囲は、F を掛けた後の大きさで数える。描くときは F と後から当てる値の行列を 1 つに掛け合わせる。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 描画 | Direct2D（今ある束縛） | `DrawBitmap`・`PushLayer`・`DrawImage`／`BlendImage`・Crop と Border の効果 | `areka-emo-present` の束縛に定数を 3 つ |
| 節の木 | `wintf`（同じワークスペース） | `VisualGroup` に 2 欄を足す・当たりの絵にマスクの拡大を足す | `window/` には触らない |
| 計画 | `areka-emo-compose`（純粋層） | 静的な大きさ・身元・値を当てる関数 | 新しい依存なし |

## File Structure Plan

### 新しいファイル

```
crates/areka-emo-compose/src/
├── plan_static.rs      # 層 (i)（静的 element）の積み荷。plan.rs から移す
├── plan_order.rs       # 層 (ii) の順と、今のコマ・always の寄与。plan.rs から移す
├── fit.rs              # Fit（描く大きさと反転）と、行ごとの表 ElementFits
├── origin.rs           # 出どころの表 Origin と、対象を指す PicturePath
├── look.rs             # 当てる値 Look・行列 Affine・掛ける順・潰れの判定
├── look_apply.rs       # 計画＋値 → 計画（apply_looks）と、対象の範囲の大きさ
└── hit_map.rs          # 当たりの形を、ずらし・広げ・裏返す計算
crates/areka-emo-present/src/presenter/
└── looks.rs            # set_target_looks・shown_plan・picture_size
```

`plan_static.rs`・`plan_order.rs` は、今の `plan_stage.rs` と同じく `plan.rs` から `#[path]` でつなぐ。決定論のテストは、本番のファイルの隣に `<名前>_tests.rs` で置く。

### 変えるファイル

- `crates/areka-parsers/src/shell/element_options.rs` — `--scaling`・`--alpha` を読む。大きさの計算もここに置く。
- `crates/areka-emo-atlas/src/table.rs` — 切り抜いた絵 → 元の絵の逆引き `unclipped` を足す。
- `crates/areka-emo-compose/src/`
  - `normalized.rs` — `Transform` の使っていない 2x2 部を、後から当てる変形の欄に替える。`NormalizedElement` に `alpha` と `options` を足す。
  - `fold.rs`・`base_image.rs` — 上の 2 欄を埋める。
  - `world.rs` — `ElementFits` を持つ。束縛の最後に、要るときだけ当たりの持ち込みを組み直す。
  - `plan.rs` — 2 つのファイルへ分ける。`BlitOp`・`Step::Enter` に大きさ・不透明度・出どころを足し、段に入るとき出どころを積む。
  - `plan_stage.rs`・`plan_base.rs`・`bind_steps.rs`・`plan_always.rs` — 積み荷に出どころと、行の大きさ・不透明度を渡す。
  - `plan_mix.rs` — 項へ写すとき、大きさ・不透明度・出どころを付ける。大きさか不透明度を持つ入れ子は必ずまとめにする。
  - `plan_cap.rs` — 広げ・縮めた後の大きさで数える。
  - `outline_walk.rs`・`plan_extent.rs`・`plan_bounds.rs` — 4 辺で数え、子の答えに `Fit` を掛ける。
  - `hit_import.rs` — 子から持ち込む形に `Fit` を掛ける。
  - `draw_plan.rs`・`lib.rs` — 項の欄・出どころの表・公開の行。
- `crates/areka-emo-present/src/`
  - `gpu_atlas.rs` — 行列で描く葉（縁を延ばす形）を記録する。
  - `bindings.rs` — 定数 3 つ（`crates/tool-bindings/src/areka-emo-present.txt` に足して作り直す）。
  - `draw_nodes.rs` — 項の新しい欄を節へ写す。
  - `mount.rs` — `VisualGroup` の作り方の置き換えだけ。
  - `hit_shapes.rs`・`presenter/hit_picture.rs` — 広げた `region` のマスクを渡す。
  - `presenter/{target,hub,show,snapshot}.rs`・`presenter.rs` — 値の置き場・表示の道・書き出し・公開の行。
  - `offscreen.rs` — テストのファイルの登録だけ。`presenter/read.rs`・`presenter/timing.rs` — 説明の行だけ。
  - `presenter/budget.rs` — `empty_plan` に新しい列を足し、確保の数え方に出どころの 2 列の容量も入れる。
- `crates/wintf/src/ecs/graphics/`
  - `visual/group.rs` — `opacity`・`sampling` の欄と `new`。
  - `visual/draw/{command,builder,emit}.rs` — まとめの 1 枚に効かせる。
  - `visual/draw/diff.rs` — まとめの範囲と同じかの比べに 2 欄を入れる。
  - `id_target.rs` — 広げたマスクの形。
  - `visual/world_visual.rs` — `VisualGroup` の不透明度の NaN も記録する。`visual/draw/mod.rs`（テストの登録）・`visual/draw/README.md`（説明）。
- `crates/areka/src/mcp/dump_surface.rs` — コメントだけ。
- 文書: `doc/ukadoc-coverage/ledger/assets.toml`（`element*` の行）・`doc/COMPAT_ARCHITECTURE.md` §8・`doc/keyframe-grammar.md`（食い違いが在ったときだけ）。

`PlanItem`・`VisualGroup` を直に組んでいる今のテストは、同じ変更の中で新しい欄に合わせる。

## System Flows

### 値だけが変わったフレーム

```mermaid
sequenceDiagram
    participant Motion as Caller in frame phase
    participant P as EmoPresenter
    participant A as apply looks
    participant G as GpuAtlas
    participant N as DrawNodes
    Motion->>P: set target looks with the whole set
    alt same as before
        P-->>Motion: Ok and nothing written
    else changed
        P->>A: cached plan and looks
        A-->>P: plan and issues
        P->>G: prepare leaves
        P->>N: sync
        P-->>Motion: Ok
    end
```

- 合成メモは読むだけで、計画を組み直さず、最近使った順も動かさない。`ShownPictureChanged` も出さないので、タスクバーの縮小の絵は作り直されない（13.5）。合成メモが捨てられた直後の 1 回だけは、計画を組み直し、縮小の絵も作り直す（11.7・13.5 の例外）。
- 節を書いた同じ巡の `PostLayout` 以降が描く。`frame_system` は `Update` の最後に回るので、その相の中で呼べば 1 フレームも遅れない（11.1）。
- 表示の指令が先に当たったフレームでは、`apply_show` が新しい計画に今の値を当てて節へ写し、続けて新しい値が来ればもう 1 度写す。画面に出るのは最後の 1 つだけ（11.2）。
- 葉の用意は節に触る前に済ませる。失敗したら今の表示を保ち、今ある装置の失敗の記録と `Err` を返す。

### 値を当てる手順

```mermaid
flowchart TB
    Start[Plan and looks]
    Clean[Drop identity and non finite values]
    Find[Find each target in the origin table]
    Walk[Walk items of one layer]
    Own{Run is one item of that element}
    Put[Put the value on the item]
    Solid{Opacity below 1 or crop or all plain}
    Wrap[Wrap the run as one sheet]
    Split[Wrap plain neighbours and transform others one by one]
    Inner[Go inside with the next target]

    Start --> Clean --> Find --> Walk --> Own
    Own -->|yes| Put --> Inner
    Own -->|no| Solid
    Solid -->|yes| Wrap --> Inner
    Solid -->|no| Split --> Inner
```

- 同じ層で続けて並ぶ項のうち、一番外側の対象が同じものを 1 つの続きとして扱う。間に別の絵が挟まれば続きは分かれるので、上下の順は変わらない（10.6・10.9）。
- 外側の対象から順に包み、その中で内側の対象を同じ手順で扱う。子の値が先に効き、親の値が後に効く（10.4）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2, 1.3, 1.4, 1.5, 1.7, 1.8, 1.9, 1.10 | 横・縦の大きさと反転 | ElementOptions | `scaled_size` | — |
| 1.6 | 左上と占める範囲 | Fit, DrawNodes | `Fit` | — |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 2.8 | 基準辺の大きさ | ElementOptions | `scaled_size` | — |
| 3.1, 3.2, 3.3 | 不透明度と描画メソッド | PlanBuilder, DrawNodes, GroupSheet | `PlanItem.opacity`・`VisualGroup.opacity` | 不透明度 0 の表 |
| 3.4 | 範囲の外 | ElementOptions | `alpha` | — |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9 | 読みと記録 | ElementOptions | `read_options` | — |
| 5.1 | 切り抜いてから拡大 | ElementFits, MatrixLeaf | `Fit.from` | — |
| 5.2, 5.3 | その大きさの画像と同じ | MatrixLeaf, PlanBuilder | `PlanItem.range` | — |
| 5.4 | 動く絵 | PlanBuilder, MatrixLeaf | `film_op` | — |
| 5.5 | 同じ画像の別の指定 | DrawNodes | 項ごとの行列 | — |
| 5.6 | コマ・着せ替え・入れ子・`base` | PlanBuilder | `push_static_element_ops` | — |
| 5.7, 5.8, 5.9 | 補間・反転・縁 | MatrixLeaf, GroupSheet, DrawNodes | `Fit::shrinks`・`VisualGroup.sampling` | 行列で描くときの補間と縁 |
| 6.1, 6.2, 6.3 | 外形 | OutlineWalk, ElementFits | `Fit::map_rect` | — |
| 6.4 | 画素の上限 | PlanBuilder | `cap_pixels` | — |
| 6.5, 6.6 | 静的な値のクリック | DrawNodes | 今ある `surface_alpha_hits` | 不透明度 0 の表 |
| 6.7 | 当たりの名前は動かない | HitImport | 画像の行は持ち込みに関わらない | — |
| 7.1, 7.2, 7.4 | 入れ子の面 | ElementFits, PlanBuilder, GroupSheet | `GroupBegin.fit`・`opacity` | — |
| 7.3 | 持ち込む当たり | HitImport, MaskForm | `HitRegions`・`IdForm::FittedMask` | — |
| 7.5 | 入れ子の `--clipping` | ElementOptions | 今のまま | — |
| 8.1, 8.2, 8.3, 8.4, 8.5 | 名指し | OriginTable | `PicturePath`・`DrawPlan::pictures` | — |
| 8.6 | 描いていない対象 | LookApply | `DrawPlan::find` が `None` | 値を当てる手順 |
| 9.1, 9.2, 9.3, 9.5, 9.6 | 掛ける順と中心 | Look, LookApply | `Look::matrix` | — |
| 9.4 | 範囲の大きさ | LookApply, LookStore | `picture_size` | — |
| 9.7, 9.8, 9.11 | 0・透過度・空の切り抜き | LookApply, DrawNodes, GroupSheet | `PlanItem.opacity` | 不透明度 0 の表 |
| 9.9, 9.10 | 切り抜き | LookApply, AtlasTable | `GroupBegin.crop`・`unclipped` | — |
| 9.12, 9.13 | 有限でない値・潰れ | Look, LookStore | `LookIssue` | — |
| 10.1, 10.2, 10.3, 10.4, 10.5, 10.6, 10.7, 10.9 | まとまり・全体・親子 | LookApply, OriginTable | `apply_looks` | 値を当てる手順 |
| 10.8 | 外形は変えない | LookApply | `DrawPlan.extent` を写すだけ | — |
| 11.1, 11.2 | 同じフレーム | LookStore | `set_target_looks`・`apply_show` | 値だけが変わったフレーム |
| 11.3, 11.4, 11.5 | 対象に付いたまま | LookStore, LookApply | `Looks` | — |
| 11.6 | 替わったら捨てる | LookStore | `attach_target` | — |
| 11.7 | 計画を作り直さない | LookStore | 合成メモの鍵は今のまま | 値だけが変わったフレーム |
| 12.1, 12.2 | 後から当てた絵のクリック | DrawNodes | 今ある `surface_alpha_hits` | 不透明度 0 の表 |
| 12.3 | 名前の範囲 | LookStore | `paint_hit` を呼ばない | — |
| 13.1 | 書き出しに静的な値 | DrawNodes, MatrixLeaf | `render_plan_at` | — |
| 13.2, 13.3, 13.4, 13.5 | 書き出しと後から当てた値 | SnapshotPort | `last_shown`・`compose_*` | — |
| 14.1, 14.2 | 使わないとき同じ | 全部 | 値が無ければ今の道 | — |
| 14.3, 14.4 | 何も変えない値・同じ値 | LookApply, LookStore | `Look::is_identity`・等しい組は早く戻る | 値だけが変わったフレーム |
| 14.5 | バルーン | LookStore | 値を当てる呼び手が居ない | — |
| 15.1, 15.2, 15.3, 15.4, 15.5, 15.6 | テスト | Testing Strategy | — | — |
| 16.1, 16.2, 16.3, 16.4 | 文書 | 台帳・§8・文法 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| ElementOptions | areka-parsers | 2 つのオプションを読み、描く大きさを答える | 1.1〜1.5, 1.7〜1.10, 2, 3.4, 4, 7.5 | なし | Service |
| AtlasTable | areka-emo-atlas | 切り抜いた絵から元の絵を引く | 9.10 | — | Service |
| ElementFits | areka-emo-compose | 行ごとの大きさの答えを 1 か所に持つ | 1.6, 5.1, 6.1, 7.1 | ElementOptions (P0) | State |
| OutlineWalk | areka-emo-compose | 4 辺で外形を数える | 6.1〜6.3, 7.1 | ElementFits (P0) | — |
| HitImport・MaskForm | emo-compose・emo-present・wintf | 持ち込む当たりを拡大する | 6.7, 7.3 | ElementFits (P0) | State |
| OriginTable | areka-emo-compose | 項の出どころと対象の指し方 | 8 | — | Service |
| PlanBuilder | areka-emo-compose | 静的な値を項に入れる | 3, 5, 6.4, 7 | ElementFits (P0) | — |
| Look・LookApply | areka-emo-compose | 計画に値を当てる | 9, 10, 8.6, 14.3 | OriginTable (P0) | Service |
| MatrixLeaf | areka-emo-present | 行列で描いても縁が保たれる葉を記録する | 5, 9 | 頁と D2D の効果 (P0) | Service |
| GroupSheet | wintf | まとめの 1 枚を不透明度・補間つきで行列に載せる | 3.3, 5.7, 5.9, 7, 9.8 | D2D (P0) | Service |
| DrawNodes | areka-emo-present | 項を節へ写す | 3, 9, 12, 13.1, 14.2 | GroupSheet (P0) | — |
| LookStore・SnapshotPort | areka-emo-present | 値を持ち、描き直し、書き出しに映す | 11, 13, 9.4, 9.12 | LookApply (P0) | Service, State |

### areka-parsers

#### ElementOptions

```rust
impl ElementOptions {
    /// 使う `--alpha`（読めた最後のもの）。無ければ `None`。
    pub fn alpha(&self) -> Option<u8>;
    /// 使う `--scaling` で、大きさ `original` の絵を描く大きさと、（左右, 上下）に裏返すか。
    /// 読める `--scaling` が無いか、辺が 0 の絵なら `None`。
    pub fn scaled_size(&self, original: (u32, u32)) -> Option<((u32, u32), (bool, bool))>;
}
```

- 新しい公開の型を足さない。`shell/mod.rs` の公開の行に触らずに済む。計算もここに置くので、読み方と大きさの決まりが 1 ファイルで閉じる。
- **欄の取り方**: 名前の後ろから、次の `--` で始まる欄の手前まで、`--scaling` は 2 つ、`--alpha` は 1 つを値として取る。
- **数**: 符号（`+`・`-`）と続く数字だけを読み、後ろは捨てる。`i64` に収まらない数は端の値にする。頭に数字が無ければ読めない。`--scaling` は、欄が `%` で終われば百分率（`33.9%` は 33%）。
- **2 つの形の見分け**: 2 つ目の欄が `long`・`short`・`max`・`min`・`longmax`・`longmin`・`shortmax`・`shortmin` のどれか（ASCII の大小文字は区別しない）なら基準辺の形。ほかは横・縦の形。
- **読めない**: 欄の不足・頭に整数が無い・横と縦が両方 0・基準辺の形でサイズが 0 か `%` つき・`--alpha` が 0〜255 の外。
- **記録**: 使わなかった欄を、今ある「描画に映さない欄」の 1 件に入れる。読めなかったオプションと、後ろの読めたオプションに負けた前のオプションは、名前と値の欄を元の並びの順で載せる。欄ごとに「使った」印を持ち、最後に印の無い欄を集める形にする。`--clipping` の読み方と 4 種類の記録は変えない。

大きさの計算（どれも整数・切り捨て・最後に両軸を 1〜4096 に収める）:

| 形 | 横・縦 |
|---|---|
| 両方が 0 でない | 各軸が、数ならその絶対値、百分率なら `元 × 値 ÷ 100` |
| 片方が 0 | 0 でない軸を上のとおり求めて 1〜4096 に収め、もう片方は `元の他方 × 求めた辺 ÷ 元のこの辺` |
| 基準辺 | 絶対値を 1〜4096 に収めた数を基準の辺とし、もう片方を縦横比から求める。`max` は基準の辺がそれを越えるときだけ、`min` は満たないときだけ効き、効かないときは元の大きさ |

反転は、横・縦の形では負を書いた軸、基準辺の形では負なら両軸。

### areka-emo-atlas

#### AtlasTable

```rust
/// 切り抜いた絵 `view` の元の絵と、`view` の左上が元の絵のどこか。切り抜いた絵でなければ `None`。
pub fn unclipped(&self, view: ElementId) -> Option<(ElementId, (u32, u32))>;
```

`with_clips` が、動く絵のコマ（元の n 番のコマ ↔ 切り抜いた n 番のコマ）と `asis` 用の絵も含めて逆引きの表を作る。左上は `max(左, 0)`・`max(上, 0)`。

### areka-emo-compose

#### Fit・ElementFits

```rust
/// 元の大きさの絵を、描く大きさへ広げ・縮めて裏返す決まり。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fit {
    pub from: (u32, u32),
    pub to: (u32, u32),
    pub flip: (bool, bool),
}
impl Fit {
    /// 元の座標の矩形（左, 上, 右, 下）を、描く座標へ外向きに丸めて写す。
    pub(crate) fn map_rect(&self, rect: [i64; 4]) -> [i64; 4];
    /// 元の座標を描く座標へ写す行列。描くときはこれを節に入れる。
    pub fn matrix(&self) -> Affine;
    /// どちらかの軸が縮むか。
    pub fn shrinks(&self) -> bool;
}
```

**State**: `ElementFits` は、読める `--scaling` を持つ行（面の番号, element の並びの添字）だけを持つリソース。大きさも向きも変わらない行は載せない。`--scaling` の無いシェルでは空である。

- 画像と動く絵の行は、束縛（`bind_atlas`）で元の大きさが決まった直後に求める。
- 入れ子の面の行は、外形の表を作る走査の中で、子の段が終わった所で求める。`from` は子の右下（原点より右・下）。先に求めた答えが在ればそれを使うので、どの根から入っても 1 つに決まる。循環の無い面では、子の外形の表の値と必ず等しい。
- 計画・シェルの外形・画素の上限・当たりの持ち込みは、この表だけを読む。入れ子の範囲（`replace`・`asis` の黒）にも、`Fit` が在ればその `from` を使う。
- 子の外形の幅か高さが 0 なら、その行の `--scaling` は効かせない。

#### OutlineWalk（`outline_walk.rs`・`plan_extent.rs`・`plan_bounds.rs`）

- 2 つの走査の答えを、どちらも `[左, 上, 右, 下]` に揃える。右下だけの型と、型を差し替えるための trait は消す。面ごとの外形は最後に右下だけを読むので、`Fit` の無いシェルでは今と同じ答えになる。
- 子へ入る積み荷に「どの行から入ったか」を持たせる。子の段の答え（覚えから引いた答えも）を親に重ねる前に `Fit::map_rect` を掛け、それから位置をずらす。左右に裏返すと、子の原点より左に出ていた絵が右へ出る。これを 4 辺で数える（7.1）。
- 画像の行は `Fit.to` を大きさとして数える。`alpha` は見ない（6.2）。上限越えの判定と記録は今のまま（6.3）。

#### HitImport・MaskForm

- 読み込みの初めの組み立て（束縛の前）は今のまま行う。`region` の画像の一覧はここから作るので、順を変えない。
- 入れ子の行に `Fit` が 1 つでも在るシェルだけ、外形の表の後（`bind_atlas` の最後）で列を組み直す。記録は初めの 1 回で出ているので、2 回目は黙らせる。
- 形の写し方（`hit_map.rs`）: 子の列を親へ渡すとき、`Fit` を掛けてから element定義の X・Y をずらす。矩形・楕円・多角形の頂点は、縦横の割合と裏返しを掛けて近い整数へ丸める。円は、広げ・縮めたときは楕円にする。
- `region` は、書かれた位置のまま列に残し、縦横の割合・裏返し・ずれを軸ごとに持つ写し `RegionMap` を添える。`HitRegions` は、列と「列の何番目に、どの写しが付くか」の表を持つ。写しは段を重ねるたびに掛け合わせる。`CollisionRegion`（`model.rs`）は変えない。
- `hit_shapes.rs` は、写しの付いた `region` を新しい形 `IdForm::FittedMask { mask, left, top, right, bottom }` にする（左 > 右なら左右に裏返す）。今の `IdForm::Mask` の道は変えない。
- wintf の塗り方: マスクを ID の色で原寸の作業用の絵（BGRA）へ塗り、それを `DrawBitmap`・最近傍で置き先へ広げる。`FillOpacityMask` に置き先の大きさを渡すと線形に補間され、中間の α が出る（WARP と実 GPU で測った）ので使わない。

#### OriginTable（`origin.rs`）

```rust
/// 計画の中の出どころの番号。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct OriginId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Origin { pub parent: Option<OriginId>, pub kind: OriginKind }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OriginKind {
    /// 置かれたサーフェス。`at` は根の原点からの位置（まとめの大きさの直しを掛ける前）。
    Surface { id: u32, nth: u32, at: (i64, i64), size: (u32, u32) },
    /// element定義の行。`nth` は同じ番号の行の中の何行目か（0 始まり）。
    Element { number: u32, nth: u32 },
    Animation { id: u32 },
}

/// 対象。根のサーフェスからの道筋で指す。
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PicturePath { pub root: u32, pub steps: Vec<PathStep> }

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum PathStep {
    Element { number: u32, nth: u32 },
    Animation(u32),
    /// 直前の段が置いたサーフェス。
    Surface { id: u32, nth: u32 },
}

impl DrawPlan {
    /// この計画が描いている対象の全部。どの口も、項を 1 つも持たない出どころは「描いていない」とみなす。
    pub fn pictures(&self) -> impl Iterator<Item = PicturePath> + '_;
    pub fn path_of(&self, origin: OriginId) -> PicturePath;
    pub fn find(&self, path: &PicturePath) -> Option<OriginId>;
}
```

| 指したい物 | 道筋 |
|---|---|
| 根のサーフェスの全体 | `root: 0, steps: []` |
| element2 の 1 行目 | `[Element{2,0}]` |
| element2 が置いた面 5 の全体 | `[Element{2,0}, Surface{5,0}]` |
| その面の中の element0 | `[Element{2,0}, Surface{5,0}, Element{0,0}]` |
| アニメーション 10 のまとまり | `[Animation(10)]` |
| アニメーション 10 が置いた面 101 の全体 | `[Animation(10), Surface{101,0}]` |

- 同じ番号の 2 行は `nth` で分かれ（8.4）、2 か所に置いた同じ部品は道筋で分かれる（8.5）。着せ替えが置いた面は、1 度だけ置くときも、手順の中の位置（番号の順に並べ、使えない行を除いた列の 0 始まりの番号・`insert` と `import` の手順も数える）を `Surface` の `nth` にする。2 番目の手順が 1 度だけ置いた面 101 は `Surface{101,1}` になる。今のコマと `always` の置く面は 0。
- 差し込み（`insert`）では、差し込まれたアニメーション B の親を、差し込んだ A にする。A のまとまりをたどれば B の絵も入る（10.2）。道筋には A を書かない。B を指す値は、差し込まれていてもいなくても同じ B に付く。
- `base` で土台を置き換えた面は、元の `base` のコマを持つアニメーションの下に置く（`plan_base.rs` の `replace_root` が積み荷の出どころを写す）。
- ファイル名の慣習で置いた土台の絵は、element0 の 1 行目と答える。`element0` が在る面ではこの絵を使わないので、ぶつからない。
- `import` の絵は element定義の行を持たないので、アニメーションまでを答える。
- 項の出どころ: 絵は自分の行（`import` の絵はアニメーション）。置いた側の重ね方を運ぶまとめと、`fit`・`opacity` を運ぶまとめは、置いた側（element かアニメーション）。中身を隔てるだけのまとめ（前面の層・`asis` の中身・`base`）と黒の塗りは、置かれたサーフェス。
- 表は `PlanScratch` の列に積み、計画へ写す。容量は使い回す。

#### PlanBuilder（`plan_static.rs`・`plan_mix.rs` ほか）

計画の項は次の形になる（`IRect`・`Mix`・`Transform` は今ある型）。

```rust
pub enum PlanItem {
    Image {
        element: ElementId,
        fit: Option<Fit>,
        transform: Transform,
        opacity: f32,
        mix: Mix,
        range: Option<IRect>,
    },
    Fill { rect: IRect },
    GroupBegin {
        fit: Option<Fit>,
        transform: Transform,
        opacity: f32,
        mix: Mix,
        range: Option<IRect>,
        /// 中の座標の切り抜き。合成の計画の段ではいつも `None`。
        crop: Option<Crop>,
    },
    GroupEnd,
}

pub struct DrawPlan {
    // 面・土台の面・外形・項の列は今のまま。
    /// 出どころの表。
    pub origins: Vec<Origin>,
    /// 項ごとの出どころ（`items` と同じ長さ・`GroupEnd` は対の `GroupBegin` と同じ）。
    pub item_origins: Vec<OriginId>,
}
```

- `Transform` は整数の位置と、後から当てた変形 `turn: Option<Affine>` を持つ。項の座標 p は `p·turn ＋ 位置` に置かれる。合成の計画の段では、`turn` はいつも `None`。小数を持つので、`BlitOp`・`PlanItem`・`DrawPlan` の `Eq` は `PartialEq` に下げる（集合や表の鍵には使っていない）。
- `fit` を持つ項の大きさは `Fit.to`。`replace` の範囲もその大きさにする（5.3）。`GroupBegin` の `fit` は、中を元の座標のまま 1 枚に描き、その 1 枚を行列で描く。
- 絵の行は、重ね方に関わらず 1 項のまま `opacity` を持つ。節をまとめにするかは `DrawNodes` が決める。
- **入れ子の面**: `--scaling` か `--alpha` を持つ入れ子は、平らに並べずに必ず 1 つのまとめにする（7.1・7.2）。`asis` では、黒の塗りもそのまとめの中に入れ、今の中身のまとめはその内側に残す。何段重なっても、外側のまとめが内側のまとめを包むので、大きさと不透明度は掛け合わさる（7.4）。
- **画素の上限**: `cap_pixels` に入れ子の印も渡し、`Fit` を持つ入れ子の中の命令は、広げ・縮めた後の矩形で数える。`Fit` が 1 つも無ければ今の計算を通る。
- `film_op` は、行の `Fit`・不透明度・出どころを受けて、今のコマに付ける。`import` の絵と合成メモの鍵は変えない。

#### Look・LookApply（`look.rs`・`look_apply.rs`）

```rust
/// 対象へ後から当てる値。既定は「何も変えない値」。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    /// 位置のずれ（ピクセル）。
    pub translate: (f32, f32),
    pub scale: (f32, f32),
    /// せん断（度・横と縦）。
    pub skew: (f32, f32),
    /// 回転（度・時計回り）。
    pub rotate: f32,
    pub opacity: f32,
    /// 変形の中心（対象の範囲の左上からのピクセル）。`None` なら範囲の真ん中。
    pub center: Option<(f32, f32)>,
    pub crop: Option<Crop>,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crop { pub left: f32, pub top: f32, pub right: f32, pub bottom: f32 }

pub type Looks = BTreeMap<PicturePath, Look>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum LookField { Translate, Scale, Skew, Rotate, Opacity, Center, Crop }
#[derive(Clone, Debug, PartialEq)]
pub enum LookIssue {
    /// 有限でない数を持つ値を、当てていないものとした。
    NotFinite { path: PicturePath, field: LookField },
    /// 絵が線につぶれて描けない。
    Collapsed { path: PicturePath },
}

/// `plan` に `looks` を当てた計画を `out` へ書く（容量は使い回す）。記録は出さず、`issues` に足す。
/// `scratch` は範囲と行き先を引く表の入れ物（毎フレーム確保しないため、呼ぶ側が使い回す）。
pub fn apply_looks(
    plan: &DrawPlan, atlas: &AtlasTable, looks: &Looks,
    out: &mut DrawPlan, scratch: &mut LookScratch, issues: &mut Vec<LookIssue>,
);
impl DrawPlan {
    /// 対象の範囲の大きさ。今描いていなければ `None`。
    pub fn size_of(&self, atlas: &AtlasTable, path: &PicturePath) -> Option<(u32, u32)>;
}
```

- **前提**: `plan` は合成の計画（`turn`・`crop` を持たない）。**後の条件**: `out` の面・土台の面・外形は `plan` と同じ。`out` の出どころの 2 列は空にする（対象を調べるのは、いつも合成の計画のほう）。描いていない対象の値は何も変えない。「何も変えない値」の対象は、値が無いときと同じ項を出す（14.3）。
- **範囲**: element は静的な値を掛けた後の矩形、サーフェスはその外形、まとまりは今描いている絵の矩形を全部囲む矩形。まとまりの範囲は計画の位置で数え、中の絵に当てた値の動きは入れない。中の絵が動くたびに中心がずれないためである。
- **element の項 1 つに当てる**: 変形は `transform.turn` へ、不透明度は `opacity` へ掛ける。入れ子のまとめも同じ。範囲の切り抜き（`replace`）は絵と一緒に変形する。
- **1 枚に包む**: 中の項を範囲の左上からの位置に直し、`GroupBegin { mix: SOURCE_OVER, opacity, crop }` と `GroupEnd` で挟む。サーフェス全体はいつもこれ。平らに並んだ入れ子の element もこれ（平らに並ぶのは中が全部普通の重ねのときだけなので、包んでも見え方は変わらない）。
- **まとまり**: 透過度が 1 未満か切り抜きが在れば、続きごとに包む（10.7・10.9）。包んだ中で最初に来る `reduce` などの語は、書かれた語のまま透明の上に重ねる。変形だけのときは、続けて並ぶ普通の重ねの項を 1 枚に包み、ほかの重ね方の項は 1 つずつ同じ行列で変形する。効く範囲が変わらず、普通の重ねの部品どうしの境に継ぎ目も出ない。変形だけのまとまりが親子に重なり、続きの全部がその親子を共にするときは、行列を掛け合わせて 1 枚に包む。続きの途中で対象が分かれる所だけは、親の包みの中に子の包みを置く。
- **切り抜き**: element の絵に当てるときは、`GroupBegin { fit, crop, mix, opacity }` の中に原寸の絵を 1 枚置く。切り抜きは元画像の座標で効き、`fit` と変形はその 1 枚に掛かる（9.9）。`--clipping` の絵なら `unclipped` で元の絵に替え、位置を左上の分だけ戻す（9.10）。矩形は画像の範囲でも切る。`replace` では、切り抜いた範囲だけを置き換える。2 枚以上の絵を持つまとまりの中の 1 枚の切り口は、親の拡大で補間される（9.9 の例外）。`--clipping` の範囲が全部透明な絵は計画に載らないので、切り抜きを当てても描かない（9.10 の例外）。
- **透明な 1 枚にする条件**: 透過度が 0 なら、変形と切り抜きを残して不透明度だけを 0 にする。切り抜きの幅か高さが 0 以下か、倍率で縮めた辺がどちらか 1/512 画素未満（0 を含む）なら、範囲が空の透明な 1 枚にする。記録は出さない。
- **潰れ**: 上に当たらず、変形した範囲の平行四辺形の厚み（面積 ÷ 長い方の辺）が 1/512 画素未満か、行列に有限でない数が出たとき。範囲が空の透明な 1 枚にし、`Collapsed` を返す。1/512 画素は、覆いの割合を 8 ビットの α に直すと 0 になる境である。

### wintf

#### GroupSheet（`visual/group.rs`・`visual/draw/`）

```rust
pub struct VisualGroup {
    pub mix: MixMode,
    /// 1 枚に描いた後、`mix` で重ねる前に掛ける不透明度（0〜1）。0 でも透明な 1 枚として重ねる。
    pub opacity: f32,
    /// `Some` なら、1 枚を縁の薄れない 1 つの絵として、この補間で節の行列に載せる。`None` は今までの描き方。
    pub sampling: Option<D2D1_INTERPOLATION_MODE>,
}
impl VisualGroup { pub const fn new(mix: MixMode) -> Self; }
```

- `build` は 2 欄を `GroupLayer` へ写す。不透明度 0 で `mix` が `SOURCE_OVER` のまとめだけを部分木ごと飛ばす。ほかの `mix` は飛ばさない。`clamped_opacity` と同じく、NaN は 1、範囲の外は 0〜1 に収める。
- `draw_group`: 今の近道（整数の位置・`SOURCE_OVER`・描き先を読む件が無い）は、層の不透明度に `opacity` を渡すだけで通る。ほかで `opacity` が 1 未満か `sampling` が在れば、作業用の 1 枚を `DrawBitmap(不透明度, 補間)` 1 件の命令の列に包み、今と同じ `draw_image` へ節の行列と `mix` を渡す。重ね方ごとの枝も、2 枚目の作業用の絵も要らない。2 欄が既定なら今の道と同じ命令になる。
- **`sampling` の在るまとめの 1 枚の範囲**: 逆に写した矩形を外向きに丸める前に、整数から 1/256 画素の内に在る辺は、その整数とみなす。誤差で透明な 1 列が足されると、縁の画素が薄れるからである。ほかのまとめの丸め方は変えない。まとめのすぐ下の 1 つの節が全部を矩形で切り抜くなら、1 枚の範囲をその矩形でも切り、切り抜きは命令でなく 1 枚を載せるときの矩形（`GroupLayer::crop`）で掛けるので、広げても縁がぼけず外へ出ない。
- **回した・せん断したまとめの大きさ**: 今は、見えている範囲を逆に写した外接矩形を 1 枚の大きさにする。せん断が大きいとこれが 16,384 画素を越え、コマごとに `error!` が出る。世界の行列が軸に沿わないまとめだけ、部分木の中身の局所の外接矩形でも切る。この矩形は、`build` がそのまとめを積むときに、`visited` の続き（自分より深い節の並び）を先読みし、各節の中身の矩形を「節の世界の行列 × まとめの世界の行列の逆」で写して重ねて求める。軸に沿うまとめ（今ある使い方の全部）は先読みせず、大きさも変わらない。

### areka-emo-present

#### MatrixLeaf（`gpu_atlas.rs`）

- 葉を引く口は「絵の番号・描き方・直し方」を受ける。描き方は `Plain`（今の葉）・`Matrix`（線形）・`MatrixAverage`（縮める平均）の 3 つ。`Fit` の数や行列は受けないので、同じ絵の葉は、大きさや角度がいくつ在っても多くて 3 つである。
- `Matrix` の 2 つは「行列で描くときの補間と縁」の表のとおりに記録する。切り詰めた辺は、`Placement` の位置と大きさを元画像の大きさと比べて決める。`--clipping` の絵でも、切り詰めた辺の外はいつも頁の透明な余白である。
- 覚えるのは命令の列だけで、絵は足さない。`prepare` が節を触る前に全部を済ませ、失敗は今の `device_err` の形で返す。

#### DrawNodes（`draw_nodes.rs`）

| 項 | 節 |
|---|---|
| 絵・不透明度が 1 | 今の節。`turn` か `fit` が在れば、葉を `Matrix`・`MatrixAverage` にし、節の補間も同じにする |
| 絵・不透明度が 1 未満 | 重ね方に関わらず、同じ節に `VisualGroup { mix, opacity, sampling }` を付け、中身は `Plain` の葉・`SOURCE_OVER` にする。行列は 1 枚に掛かる |
| まとめ | 今の節に `opacity` を付ける。`turn` か `fit` が在れば `sampling` も付ける |
| `turn` か `fit` を持つ項 | 一番外の節（範囲の切り抜きが在ればその節）に、`fit` の行列と `turn` を掛け合わせた `VisualTransform` を 1 つ付ける。項の左上と範囲の左上のずれも行列に入れる |
| `crop` を持つまとめ | 普通は、まとめの節の下に切り抜きの節を 1 つ置き、中の項をその下に置く。`replace` では切り抜きをまとめの外に置く |

- 上の部品は要る項にだけ付け、付くかどうかを節の「形」（`shape`）に入れる。値も静的な指定も無い計画では、節の数・部品・層が今とまったく同じになる（14.2）。
- 描く項を中に持たないまとめのうち、`SOURCE_OVER` でない重ね方のものには、wintf が読み飛ばさないよう、何も塗らずまとめの範囲だけを持つ中身を付ける。`SOURCE_OVER` のまとめには付けない。
- `sync`・隠した節の使い回し・装置と直し方の差し替えは今のまま。

#### LookStore・SnapshotPort（`presenter/looks.rs`・`show.rs`・`snapshot.rs`）

```rust
impl EmoPresenter {
    /// 表示の対象 `target` に当てる値の全部を `looks` に替え、見えている絵へ同じ呼び出しの中で映す。
    /// 前と同じなら何も書かない。合成の計画は作り直さない。
    pub fn set_target_looks(
        &mut self, world: &mut World, target: TargetId, looks: &Looks,
    ) -> PresentOutcome;
    /// 今表示に使っている合成の計画（値を当てる前）。対象を調べるのに使う。
    pub fn shown_plan(&self, target: TargetId) -> Option<&DrawPlan>;
    /// 対象の範囲の大きさ。今描いていなければ `None`。
    pub fn picture_size(&self, target: TargetId, path: &PicturePath) -> Option<(u32, u32)>;
}
```

- **渡し方**: いつも今の値の全部を渡す。組から消えた対象は、値を外したことになる。足す・消すの口を分けないので、呼び手と表示の側で数えがずれない。
- **呼ぶ位置**: フレームの相の中で、そのフレームの表示の指令を当てた後。次のフレームを起こすのは呼び手の仕事。
- **State**: `PresentTarget` に、今の値・値を当てた計画の入れ物・記録済みの（対象, 値の名前）を持つ。`attach_target` で空から始まり、差し替え（`apply_replace`）の引き継ぎには書かない。シェルとゴーストが替われば消える（11.6）。面・着せ替え・コマの切り替えと `Hide` では消えない（11.4）。
- **表示の道**: `apply_show` は、値が在るときだけ計画に値を当て、その計画で葉を用意して節へ写す。値が無ければ今の道のまま。
- **値だけの道**: 表示中の計画を合成メモから読み（順は動かさない）、葉を用意し、節へ写す。表示していないときは値を置くだけ。メモが捨てられた後なら、最後の表示の入力で `apply_show` を通す。外形・窓・`applied`・当たりの絵・`last_show` は触らない。
- **前と同じかの比べ**: 比べる相手は、画面に映せた値だけとする。葉の用意などに失敗して `Err` を返したときは「映せた値」を更新しないので、同じ値がもう 1 度来れば描き直す。
- **装置が無いとき**: 合成メモに当たれば葉の用意を飛ばす今の近道（`show.rs` の `prepare_gpu`）は、値が無いときだけ使う。値を当てた計画は、メモの計画に無い葉（切り抜く前の元の絵）を要ることがあるためである。
- **記録**: `LookIssue` を `warn!` にする。欄は窓の対象・道筋・値の名前。同じ対象の同じ名前は 1 度だけ。未装着は今の口と同じく `error!` と `Err`。
- **書き出し**:

| 口 | 後から当てた値 |
|---|---|
| `last_shown` | 値が在る間は「番号は在るが絵が無い」を返す。`dump_surface` は今の作りのまま `compose_last_shown` へ進む |
| `compose_last_shown` | 映す（13.2。隠している間に置いた値は、次に表示するまで映さない） |
| `compose_alone` | 映さない（13.3） |
| `compose_last_shown_within`（タスクバーの縮小の絵） | 映さない。描き直す合図も出さない（13.5） |
| `read_back` | 映さない（計画の絵を確かめる口） |

どの口も絵の大きさは外形から決めるので、値で変わらない（13.4）。

## Error Handling

| 事 | 扱い | 記録 |
|---|---|---|
| オプションが読めない・重なった | そのオプションだけ無いものとして描く | 今ある「描画に映さない欄」の `warn!` を 1 行 |
| 外形・画素の上限越え | 今のまま | 今のまま |
| 有限でない値 | その値だけ当てない | `warn!`（対象・値の名前ごとに 1 度） |
| 線につぶれた絵 | 透明な 1 枚 | `warn!`（対象ごとに 1 度） |
| 描いていない対象への値 | 何もしない | なし |
| 葉を作れない | 今の表示を保ち `Err` | 今ある装置の失敗の `error!`（続きは `debug!`） |
| まとめの作業用の絵を作れない | そのまとめだけ描かない（今のまま） | 今ある `error!` |

`panic` する道は足さない。`unsafe` の塊には、今の決まりどおり `// SAFETY:` を書く。

## Testing Strategy

テストの名前とコメントには、仕様の名前と要件の番号を書かない。記録のテストは、出る側の対照を必ず 1 つ持つ今の捕捉の道具（`log-capture-kit`）で書く（15.6）。

### 決定論のテスト（画面・GPU なし）

- `element_options_tests.rs`: SSP の測りの表の行を、書き方 → 大きさと反転の組で並べる（1.1〜1.10・2.1〜2.8・3.4・4.9）。並べ替え・重なり・欄の不足・大小文字と、使わなかった欄の原文の順（4.1〜4.8）。
- `fit_tests.rs`・`plan_extent_*`・`plan_bounds_tests.rs`: 広げた絵・裏返した入れ子・原点より左に出た子・2 段の入れ子で、面ごとの外形・シェルの外形・`Fit` の `from` が揃う（6.1〜6.3・7.1・7.4）。`--alpha,0` の大きさ（6.2）。画素の上限を、広げる前なら越えない数で確かめる（6.4）。
- `hit_import_tests.rs`・`hit_map` のテスト: 5 つの形と `region` の写し、2 段の掛け合わせ（7.3）。画像の行の `--scaling` で列が変わらない（6.7）。
- `origin_tests.rs`: 同じ番号の 2 行・2 か所の同じ部品・着せ替えの 2 度置き・差し込み・`base`・土台の絵の道筋と、`path_of` と `find` の行き来（8.1〜8.6）。
- `look_tests.rs`: 順を入れ替えると答えが変わる値の組（倍率 2×1・せん断 30 度・回転 90 度・ずれ）で、4 隅の行き先を手で求めた数と比べる（9.1〜9.3・15.3）。0 の倍率・空の切り抜き・90 度のせん断・有限でない値（9.7・9.11〜9.13）。
- `look_apply_tests.rs`: 項の列を比べる。何も変えない値で同じ列（14.3）、間に別の絵を挟んだまとまりが 2 つに分かれる（10.9）、変形だけのまとまりで `reduce` が包まれない（10.7）、親子の包みの順（10.4・10.5）、`insert` と `base` の絵が入る（10.2）。
- 今ある計画・節・記録・容量のテストが、新しい欄を既定のまま通る（14.1・14.2）。`--scaling` の無いシェルで `ElementFits` が空になり、`VisualTransform`・`VisualGroup` が増えないことを足す。

### 画素の読み戻し（WARP）

- wintf: まとめの `opacity`（1・0.5・0）と `SOURCE_OVER`・`DESTINATION_IN`・`BlendAtop` の組。`SOURCE_OVER` で不透明度 0 の子だけを持つ `DESTINATION_IN` のまとめが、下の絵を消す。`sampling` の縮小で 8 画素に 1 本の線が平均の値になる・広げた縁が不透明・U8 と F16。大きなせん断でも 1 枚が中身の大きさを越えない。広げたマスクの ID が中間の値にならない。
- `areka-emo-present` の新しい `element_fit_warp_tests.rs`: 縮小・拡大・反転・縁（1.5・5.7〜5.9）、`--clipping` との組（5.1）、全部の描画メソッドで「その大きさの画像ファイルを置いた絵」と 1 チャネル 1 以内で同じ（U8。比べる画像は、普通の重ねで描いた答えを読み戻して作る）（5.2・5.3。`blend-dither` の半透明の絵の点の並びと、縮小した画素のアトラスの位置による差は 5.2 の例外）、動く絵のコマ（5.4）、`--alpha` と描画メソッドの組と 0（3.1・3.3）、入れ子（7.1・7.2）。
- 同 `look_warp_tests.rs`: 1 枚・まとまり・全体・親子の変形と透過度と切り抜き。ずらしながら薄くする `replace` と、倍率 0 へ縮める `replace` で、透明になる場所が跳ばない（9.1・9.2・9.5・9.7〜9.11・10.1・10.4・10.7・10.9）。

### 表示の道のテスト

- 面の切り替え → 値の変化 → 戻る、を続けて起こす。別の絵に値が付かない・再び描いた最初の写しから効く・外すと同じ項に戻る・差し替えで消える（11.1〜11.6）。
- 値だけを変えても計画の組み直しが 0 回（今ある合成メモと時間の計りの観測口で数える）。同じ値をもう 1 度渡すと `Changed` の節が 0（11.7・14.4）。装置の無い間に値を渡すと `Err` になり、装置が戻って同じ値を渡すと映る。
- クリックと名前を点ごとに: `--alpha,127` と `128` の境（U8 と F16）、動いた絵の上・退いた跡・透過度 0・`reduce` で消した所（6.5・6.6・12.1〜12.3）。
- 書き出し 5 つの口と、縮小の絵の合図が出ないこと（13.1〜13.5）。

### 実機の確かめ

`--scaling`・`--alpha`・入れ子・`reduce` を 1 つずつ持つ検体のシェルを表示し、`dump_surface` の絵と見比べる。長い走りは要らない。

## Performance & Scalability

- 使わないとき: 計画に出どころの表を積む分だけが増える。節・層・作業用の絵・描き直しは増えない。
- 静的な `--scaling` の画像: 今の葉と同じ 1 件の描画。描くたびに GPU が効果 2 つと補間を行う。テクスチャは増えない。
- 入れ子の拡大・後から当てた値: 変わるたびに、原寸のまとめの中を今と同じく全部描き直す。その中で、包んだ数だけ作業用の絵が増える。作業用の絵は、見えている範囲と中身の大きさの小さい方に収まる。
- 値だけが変わるフレームは、計画の項の数に比例する写しだけで済む。
- 値がちょうど「何も変えない値」になったフレームと、そこから離れたフレームでは、節の形が変わるので、その対象から後ろの節を作り直す。絵は正しく、作り直しは 1 フレームで済むので受け入れる。

## Documentation

- `doc/COMPAT_ARCHITECTURE.md` §8: 今の `--alpha`・`--source`・`--scaling` の 1 行を `--source` だけの行にし、新しい節を足す。SSP の測りに合わせた所（端数・下限と上限・片方の 0 と負・重なり・外形・当たりの名前・縮めるときの平均）と、areka の裁量（`--alpha,abc`・`33.9%`・読めない後ろの `--scaling`・クリックの線・入れ子の面・`asis` では絵の全部に不透明度が掛かること・全部が透明な画像の `reduce` は今のまま）を、理由と出典の仕様名を添えて分けて書く。
- 台帳 `assets.toml` の `element*` の行: 日付つきの注記を足し、古くなった前の注記を名指しする。
- `doc/keyframe-grammar.md`: 3 章・5 章と本書の決めを照らす。違いは 1 つで、3 章の「外形からはみ出した分も見せる」を、本仕様ではまだ満たさない（10.8）。文法は直さず、`surface-overflow-draw` が着くまでの途中の扱いとして §8 に書く。

## 討議で決めたこと

2026-12-22 の設計の討議で、次のとおり決めた。

1. **縮めるときの補間**。`--scaling` がどちらかの軸を縮める絵だけを `HIGH_QUALITY_CUBIC` で描き、ほかは線形で描く。後から当てる値では選び直さない。
2. **wintf に足す物**。`VisualGroup` に `opacity` と `sampling` の 2 欄、`IdForm` に拡大したマスクの形を 1 つ足す。拡大縮小の行列は今の wintf のまま使う。roadmap の C45 の表に書いた「触るファイル」より広いが、同じウェーブのほかの仕様のファイルとは重ならない。
3. **切り抜いた所が全部透明な element**。計画に入らないので「描いていない絵」（8.6）として扱う。後から別の場所の切り抜きを当てて見せることは、`element-keyframe-image` が受け持つ。
4. **後続の仕様へ渡す口の形**。値は毎回全部を渡す。角度は度、倍率と透過度は 1 が等倍。対象は根からの道筋で指す。
5. **細かい見え方**。
   - F16 の合成では、絵もまとめも線形の値で平均する。白地の黒い線は U8 や SSP より薄く出る（240 と 223）。
   - 全部が透明な画像ファイルの `reduce` は、今のまま下の絵を消さない（14.1）。`--alpha,0` の `reduce` は消す（3.3）。
   - まとまりの範囲は計画の位置だけで数え、中の絵に後から当てた動きは入れない。
   - 薄くしたまとまりの最初の絵が `reduce` などでも、書かれた語のまま透明の上に重ねる。
   - タスクバーの縮小の絵には、別の理由で作り直すときも後から当てた値を映さない。
   - 持ち込む当たりは、段ごとに近い整数へ丸める（1 段につき半画素まで）。`region` だけは丸めずに掛け合わせる。

## Risks

- 実 GPU で測ったのは、この PC の 1 種類で、縮小・2 倍・反転・まとめだけ。回転と F16 は WARP だけで測った。テストは WARP の答えで固める。
- `PlanItem`・`VisualGroup` の欄が増えるので、それを直に組む今のテストを広く直す。直しは欄の既定を足すだけで、期待する答えは変えない。

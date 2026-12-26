# Design Document: balloon-element-order

> 2026-12-23 に生成した。対象の枝は `claude/charming-keller-9b495a`。この環境は Linux で、Windows のビルドとテストは走らない。本書の内容はコードを読んで決めたもので、実機の画素・所要時間・メモリは 1 つも測っていない。測っていない点は本文で「未確認」と書き、文末の「実機で確かめること」に集めた。設計ディスカッション（2026-12-23）で決めた 9 件は文末にある。

## Overview

**Purpose**: シェル内バルーンの箱を、書いた element番号の位置で絵と重ねる。シェルの作者は、絵の一部（回るボールやカーテン）を文字の手前に出す演出を、画像の element定義と同じ知識で書ける。

**Users**: シェルの作者（重ね順）、利用者（見えている手前のものが操作を受ける）、wintf を使う開発者（兄弟の部品の前後が描画と当たり判定でそろう）。

**Impact**: 今は、シェルの窓の子が `[文字の差し込み口, 箱の面…, 絵の描画面 1 枚]` で、箱の面は必ず絵より手前にある。本書は、箱より手前の絵の部品が箱に届きうるサーフェスを表示しているあいだ、絵の描画面を箱の位置で 2 枚以上の「絵の層」に分け、箱の面をそのあいだに挟む。分けるかどうかはサーフェスの定義だけで決まり、文字の出入りでは変わらない。絵を描く計画（`DrawPlan`）は 1 本のまま変えない。分けるのは画面へ写す段だけである。あわせて wintf の当たり判定の走査を、実際に描かれる前後の順へ直す。

### Goals

- 箱の表示を、element番号の順で絵の部品のあいだに重ねる（要件 1〜4）。前後は読み込みのときに定義から決め、コマごとには変えない。
- 箱の表示より手前に描かれている絵が当たる位置を、シェルの絵への操作にする（要件 5）。
- 文字だけが変わるコマで、絵の合成も絵の描画面の描き直しも起こさない（文字の出入りは絵の層に触れない）。箱の無いサーフェスと、手前の絵が箱に届かないサーフェスでは、描画面の数も確保の回数も今と同じにする（要件 8.1〜8.3）。
- 最初の版の縮め（常に手前・番号が小さい箱への警告）を外す（要件 7）。
- wintf の当たり判定を、描画の前後に合わせる（要件 6）。

### Non-Goals

- 箱の定義の読み取り・文字の行き先・`\c`・選択肢の出し方（`areka-P0-shell-balloon` のまま）。
- 子として置かれたサーフェスの中の箱を使えるようにすること。
- 箱を animation のコマより手前に置くための新しい書き方。
- `dump_surface` と `--offline-dump` の絵に箱の文字を入れること（要件 9.3）。
- 後から当てる値（`EmoPresenter::set_target_looks`）を当てた絵を層に分けること。値が 1 つでもある間は分けない。
- 窓どうしの重なり順、普通のバルーンの窓の中の見え方、16 ms を超える適用の原因の直し。

## Boundary Commitments

### This Spec Owns

- **箱の重ね方の表**（`BoxStack`）: サーフェスごとに、箱の重ね順・箱ごとの「ここから手前の絵の部品が箱より手前」の位置・手前の絵が箱の四角に届きうるか。定義から読み込みのときに 1 度作る。
- **計画を絵の層へ分ける純粋な関数**（`plan_layers`）と、`DrawPlan` に足す 1 欄（`base_origin`）。
- **絵の層**: シェルの窓の子として持つ絵の描画面の列と、その並び・可視・配置・当たり（`VisualMount` を広げる）。層ごとの節の写しと分け目（`LayerStack`）。
- **表示層の 2 つの口**: 箱ごとの「すぐ奥の絵の層」を答える `box_seats`、「箱より手前の絵がこの点で当たるか」を答える `picture_over_box_hits`。
- **箱の面を窓の子のどこへ挿すかの式**と、同じ element番号の箱どうしの前後（描画・`shown_boxes` の並び）。
- **箱の上のポインタ操作の前段の判定**（`box_receiving_point`）。
- **箱の報告の種類** 2 つ（同じ element番号・手前の奥を書き換える部品）と、`ElementBelowImage` の撤去、記録の受け口。
- **wintf の当たり判定の走査の順**（`hit_test_ex`）と、その決まりの説明文。
- 挟んだ並びの試験用シェル、決定論的なテスト、`doc/compat-architecture.md` §8 の `balloon` の行、実機の測りの記録（`measurements.md`）。

### Out of Boundary

- 絵を描く計画の中身と順（`plan_stage.rs`・`plan_static.rs`・`plan_mix.rs` の項の並び）。読むだけで変えない。計画の画素は本 spec の前と同じ。
- 画面の外の描き手（`offscreen.rs`）・`presenter/snapshot.rs`・`crates/areka/src/mcp/dump_surface.rs`。触らない。
- 文字の描き方（`viewbox_draw*.rs`）・文字の面の大きさ・当たりのマスク・`TextLayerState`（文字の行き先と保持）。
- `areka-parsers`（「書いた順」の欄を足さない）。
- wintf の描画の順（`wuc_children_order`・`visual_hierarchy_sync_system`・節の画家の順）。変えない。
- `DepthFirstReversePostOrder` の走査の順（公開の型。順は変えず、説明文だけ直す）。
- `roadmap.md`・カバレッジの台帳の登記（実装を始めるときに行う）。

### Allowed Dependencies

- 依存の向きは今のまま: `areka-emo-compose` → `areka-emo-present` → `areka-emo-text` → `areka-runtime` → `areka-input`。各クレートは自分より左のクレートだけを使う。wintf を使うのは `areka-emo-present` から右で、`areka-emo-compose` は wintf を使わない。
- `areka-emo-present` は `areka-emo-text` の型を受け取らない。層の分け方はサーフェスの定義だけで決まるので、文字の層から表示層へ渡すものは無い。表示層から文字の層へは `BoxSeat` の列を渡す。
- `areka-emo-compose` の新しい部品は純粋（fs・時計・GPU に触れない）。`BoxStack` の「届きうるか」だけが焼いた絵の大きさ（`AtlasTable`）を読む。
- wintf の新しい走査は、描画の並びを決めている分類の関数（`placement.rs` の `child_class`）を読む。別の分類を作らない。
- 新しい外部クレートは足さない。

### Revalidation Triggers

- `DrawPlan` の出どころの表（`origins`・`item_origins`）の意味か、根の段の並び（背面の塊 → element定義 → 前面の塊）が変わるとき。`plan_layers` は両方に頼る。
- 根の段の「前面の層のまとめ」（`NestWord::Front`）が、位置 (0,0)・不透明度 1・大きさの直し無し・`SOURCE_OVER` 以外で開くようになるとき。
- 描画メソッドの語の表（`method.rs`）に語が足されるとき。奥を書き換える語かどうかの振り分け（`BoxStack`）を見直す。
- wintf の `wuc_children_order` か `child_class` が変わるとき。当たり判定の走査が同じ順を保っているかを確かめる。
- シェルの窓の子の並び（`[差し込み口, 箱…, 絵の層…]`）に別の部品を足すとき。
- 子のサーフェスの中の箱を使えるようにする spec。`BoxStack` の位置の型（`PartPos`）を段ごとに持つ形へ広げる。

## Architecture

### Existing Architecture Analysis

- 絵も文字も wintf の描画の木（節の列を D2D で再生する）で描く。絵は `emo-surface`（`OwnSurface`）1 枚で、子は原寸のまとめの節 1 つ、計画の項はその下の節である（`mount.rs`）。箱の文字は箱ごとに別の `OwnSurface` で、シェルの窓の直接の子である（`surface_window_child.rs`）。
- 手動の持ち主（`OwnSurface`）どうしは、窓の `Children` の先頭ほど手前に描かれる（`placement.rs` の `wuc_children_order`）。今の並びは `[差し込み口, 箱の面…（element番号の大きい順）, 絵の描画面]` である。
- 計画の根の段は「`background` の付いた animation → element定義（番号の昇順・同じ番号は書いた順）→ `background` の付かない animation と着せ替え」の順に並ぶ（`plan_stage.rs`）。項ごとの出どころ（`item_origins`）をたどると、根のすぐ下の出どころは `Element { number, nth }` か `Animation { id }` になる。箱の位置はこの表から求まる。
- 重ね方（`overlayfast`・`reduce` など）は、同じまとめの中で先に描いた画素にだけ効く（`group.rs`）。別の描画面へ移した部品は、`SOURCE_OVER` のときだけ画素が合う。要件 4.3 の決めは、この縛りを定義の側で受ける形である。
- areka の入力は、当たった部品ではなく点の座標で、箱への操作かシェルへの操作かを決める（`shell_box.rs`）。要件 5 は wintf の順に依らない。
- 文字だけが変わるコマでは `apply_show` が呼ばれない。絵の描画面と文字の描画面が別なので、絵は描き直されない。層を増やしてもこの作りは変わらない。

設計で分かったことは 3 つある。分け目が根の「前面の層のまとめ」の中に来ること、`base` が替えた絵を出どころだけでは見分けられないこと、後から当てる値を当てた計画は出どころを持たないことである。扱いは PlanLayers と「いつ分けるか」に書いた。根拠は `research.md` 11.1 節にある。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Compose[areka-emo-compose]
        Boxes[boxes fold_boxes]
        Stack[BoxStack]
        Reach[box_reach]
        Layers[plan_layers]
        Plan[DrawPlan]
    end
    subgraph Present[areka-emo-present]
        ShellTarget[shell_target]
        BoxLog[shell_target_box_log]
        Show[presenter show]
        BoxApi[presenter box_layers]
        LayerStack[LayerStack]
        Mount[VisualMount]
        Hit[presenter hit]
    end
    subgraph Text[areka-emo-text]
        Seating[actor_box_seat]
        ActorBox[actor_box]
    end
    subgraph Runtime[areka-runtime]
        ScalePhase[frame scale_text]
    end
    subgraph Input[areka-input]
        Gate[shell_box box_receiving_point]
    end
    subgraph Wintf[wintf]
        Walk[hit_test draw_order]
        Order[placement child_class]
        Ecs[wintf ecs]
    end
    Boxes --> Stack
    Reach --> Stack
    Layers --> Plan
    Layers --> Stack
    ShellTarget --> Boxes
    ShellTarget --> Reach
    ShellTarget --> BoxLog
    Show --> BoxApi
    BoxApi --> Layers
    BoxApi --> LayerStack
    LayerStack --> Mount
    Hit --> Mount
    Mount --> Ecs
    ScalePhase --> Seating
    ScalePhase --> BoxApi
    ActorBox --> Seating
    Gate --> BoxApi
    Gate --> ActorBox
    Walk --> Order
```

矢印は「使う側 → 使われる側」である。

**Architecture Integration**:

- 選んだ形: 「決めるのは純粋な層、写すのは表示層」。前後の決まり（どの部品が箱より手前か・どこで分けるか・箱がどの層のすぐ手前か）は全部 `areka-emo-compose` の純粋な関数に置く。`areka-emo-present` は答えのとおりに描画面を並べるだけで、前後の判断を持たない。
- 既存の形を保つ所: 計画は 1 本（メモの鍵も同じ）。節への写しは `DrawNodes` をそのまま層ごとに使う。窓の子の「先頭ほど手前」に頼る組み立ても同じ。一番奥の層は今の `emo-surface` の実体をそのまま使うので、分けていない面の窓の子の並びは今と 1 つも変わらない。
- 新しい部品の理由: `BoxStack`（前後を定義から決める場所が今は無い）、`plan_layers`（計画を区切る場所が無い）、`LayerStack`（層ごとの写しを持つ場所が無い）、`draw_order`（描画の順で当てる走査が無い）。
- steering との整合: 依存の向きを変えない。1 ファイル 1,000 行以下（`plan.rs` 707 行・`shell_target.rs` 992 行・`actor_present.rs` 962 行には足さず、兄弟のファイルへ置く）。テストは兄弟のファイル。コードに spec の名前と要件の番号を書かない。

### 前後の決め方（本書の決まり）

1 つのサーフェスの根の段の絵の部品を、定義から決まる位置 `PartPos` で並べる。奥から手前へ、element定義の行（番号の昇順・同じ番号は書いた順）、`background` の付かない animation と着せ替え（`animation-sort` の描く順）である。`background` の付いた animation は位置を持たず、常にどの箱よりも奥にある。

箱ごとに「ここから手前」の位置 `front_from` を次の順で決める。

1. **並び順**: 箱の element番号を N とすると、番号が N より大きい最初の element定義の行。無ければ最初の前面の animation。それも無ければ「無し」。同じ番号の画像は箱より奥になる（要件 2.1）。
2. **奥を書き換える部品**: 1 の位置から手前にある部品のうち、奥を書き換える描画メソッドを使うものがあれば、そのうち一番手前の部品の次の位置へ `front_from` を進める（要件 4.3）。animation と着せ替えは、pattern定義のどれか 1 つ（`insert` で差し込む相手のものを含む）が使えば全体を数える（要件 4.6）。
3. **`base` が絵を替えている間**: 替わった絵の項は、どの箱よりも奥として扱う。element定義の行は描かれないので、結果として箱は替わった絵の手前、前面の animation の奥になる（要件 3.7）。2 で進めた位置が前面の animation の中にあれば、そこが保たれる。

描画メソッドの振り分けは次の 1 か所で決める。

| 振り分け | 描画メソッド |
|---|---|
| `overlay` と同じ重ね方 | `overlay`・`add`・`bind`・element定義の `base`・`d2d-source-over` |
| 奥を書き換える | `overlayfast`・`interpolate`・`replace`・`asis`・`reduce`・`blend-*`・`d2d-source-over` 以外の `d2d-*` |
| 描けない語（`auto`・未知の語・光る 2 語） | 画像の行と pattern定義は描かない（振り分けにも届く範囲にも数えない）。サーフェスを置く element定義の行は、今も中身を `SOURCE_OVER` で描く（`plan_mix.rs` の `NestWord::of`）ので、`overlay` と同じ重ね方に入れ、届く範囲に数える |
| 振り分けに数えない | pattern定義の `base`（絵を替える。上の 3 の扱い）と、絵を描かない語（`start`・`stop`・`insert`・`move` ほか。`insert` は差し込む相手を数える） |

`d2d-source-over` は `overlay` と同じ式で描くので、`overlay` の側に入れる。`asis` は奥を書き換える側に入れる（どちらも要件の用語のとおり）。

箱の重ね順は「element番号の昇順・同じ番号は書いた順」で、後ろほど手前である（要件 2.2）。今の `BoxLayout::placements` の並びがこの順なので、欄は足さない。

### いつ分けるか（`research.md` 9.1 の 4・13・14 の答え）

絵の描画面を分けるかどうかは、表示しているサーフェスの定義だけで決まる。次の 2 つが成り立つあいだ、分けたままにする。

- 表示しているサーフェスの `BoxStack` に、`front_from` を持ち、手前の部品が箱の四角に**届きうる**（`covered`）箱が 1 つ以上ある。
- 後から当てる値が 1 つも無い。

箱に文字が出ているかどうかは見ない。文字が現れても消えても、層の分け方は変わらない。文字の出入りで分けたり戻したりすると、台詞の頭と `\c` のたびに絵の層を 2 枚とも描き直すことになり、要件 8.1 に反するためである（`research.md` 12 章）。

「届きうる」（`covered`）は読み込みのときに決める。`front_from` から手前の部品ごとに、届く範囲（絵は透明でない画素を囲む矩形、子のサーフェスと animation と着せ替えは、たどった先の絵の矩形の和。測り方は Components の BoxReach）を求め、箱の四角と交われば届きうるとする。範囲を求めきれない部品は面の全体に届くとみなす。コマごとの重なりは見ない。ボールが箱の上を通るたびに描画面を作ったり消したりしないためである。

分け目は、届きうる箱の `front_from` の、重複を除いた昇順の列である。層の数は分け目の数＋1 になる。ふつうは 2 枚である。箱と絵が交互に並べば箱の数＋1 枚まで増える（要件 1.3 があるので上限は置かない。メモリは未確認）。

分け目を作らない箱（届きうる部品の無い箱）は、自分の `front_from` 以上で一番近い分け目のすぐ奥へ寄せる。無ければ全部の層の手前に置く。届きうる部品が無いので、手前へ寄せても画素は変わらない。箱どうしの前後は寄せた後も保たれる（`front_from` は箱の重ね順について単調である）。

この決め方で、次が成り立つ。

- 箱の無いサーフェスと、手前の部品が箱に届かないサーフェス（まばたきが箱から離れている、ふつうのシェル）は、絵の描画面が 1 枚で、今と同じ計画を今と同じ節で描く。画素は本 spec の前と同じである（要件 1.7・1.8・1.9・8.2・8.3）。
- 分けているサーフェスの絵どうしの画素は、文字の有無に依らず同じで、本 spec の前の絵との差は拡大率 1 で 1 階調以内である（要件 1.7・4.4）。拡大率が 1 でないときの半透明の縁の差は未確認で、実機で目で確かめる（M3）。分けたままなので、差があっても面を表示しているあいだ同じ絵として出る。台詞のたびに絵が変わって見えることは無い。
- 文字だけが変わるコマは、絵の層に触れない（要件 8.1）。
- 層の組み立ては、サーフェスが替わるか、後から当てる値が出入りするまで変わらない。animation のコマが替わっても、文字が出入りしても、描画面の数は変わらない（要件 8.4）。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 合成の計画 | `areka-emo-compose`（純粋な Rust） | 前後の決めと、計画の区切り | 新しい依存なし |
| 表示 | `areka-emo-present` ＋ wintf の描画の木 | 絵の層の描画面と節の写し | `OwnSurface`・`DrawNodes` を今のまま使う |
| 画面の合成 | Windows.UI.Composition（wintf 経由） | 層と箱の面を画面で重ねる | 別の描画面どうしは `SOURCE_OVER`。重ねた後の画素はテストで直に読めない |
| 文字 | `areka-emo-text` | 箱の面を挿す位置 | 描き方は変えない |
| 当たり判定 | wintf `hit_test_ex`・`surface_alpha_hits` | 描画の順の走査、層ごとの α の読み | α の読みは今ある口 |

## File Structure Plan

実装のときに触るファイルである（本ウェーブは文書だけで、ソースには触らない）。行数は 2026-12-23 の枝の値。

### Directory Structure

```
crates/areka-emo-compose/src/
├── box_stack.rs              # 新規: BoxStack（BoxStackDraft・BoxSlot・PartPos）。箱の重ね順と front_from を定義から決める。報告 2 種を作る
├── box_stack_tests.rs        # 新規（新しい報告 2 種のテストもここ。boxes_tests.rs には足さない）
├── box_reach.rs              # 新規: BoxReach。部品の届く範囲と covered（束縛の後に 1 度）
├── box_reach_tests.rs        # 新規
├── plan_layers.rs            # 新規: PlanLayers。layer_bounds・seat_of・split_plan（計画を層へ分ける純粋な関数）
└── plan_layers_tests.rs      # 新規

crates/areka-emo-present/src/
├── layer_stack.rs            # 新規: LayerStack（層ごとの DrawNodes・層ごとの計画の入れ物・今の分け目）
├── layer_stack_tests.rs      # 新規
├── shell_target_box_log.rs   # 新規: BoxIssueLog。log_box_issue を shell_target.rs から移し、腕を 2 つ足す
├── shell_target_box_log_tests.rs  # 新規
└── presenter/
    ├── box_layers.rs         # 新規: BoxLayerApi。box_seats・picture_over_box_hits・層の組み直し
    ├── box_layers_tests.rs   # 新規: 層の数と項・数えられる量
    ├── box_layers_hit_tests.rs       # 新規: 手前の絵の当たり
    ├── box_layers_picture_tests.rs   # 新規: 層ごとの絵を重ねた画素（クレートの中の render_plan を呼ぶ）
    └── box_layers_snapshot_tests.rs  # 新規: 読み出しの絵（snapshot_tests.rs には足さない）

crates/areka-emo-text/src/
├── actor_box_seat.rs         # 新規: BoxSeating。箱の面を挿す位置の式と、重ね順の並べ方（純粋な部分）
└── actor_box_seat_tests.rs   # 新規: 手で作った置き場で、挿す位置と重ね順を確かめる（actor_box_sync_tests.rs には足さない）

crates/areka-emo-text/tests/        # 表示層を動かすテストは、このクレートでは今もここに置く（support/mod.rs）
├── box_seat_layers_test.rs   # 新規: 箱の面が層のあいだにあること・文字の面の読み戻し
└── box_seat_frame_test.rs    # 新規: 文字だけのコマで絵の層が描き直されないこと

crates/areka-emo-text/tests/fixtures/shell-balloon-order/
├── descript.txt              # 新規
├── surfaces.txt              # 新規: 挟んだ並びの検体（下の「検体」の節）
└── *.png                     # 新規: 数十ピクセルの絵（不透明・半透明・透明の領域を持つ）

crates/areka-input/src/
└── shell_box_handler_cover_tests.rs  # 新規: 手前の絵に隠れた箱の操作（shell_box_handler_tests.rs には足さない）

crates/wintf/src/ecs/layout/hit_test/
├── draw_order.rs             # 新規: DrawOrderHitWalk。描画の順（手前から）の走査
└── draw_order_tests.rs       # 新規

.kiro/specs/balloon-element-order/
└── measurements.md           # 新規（実装の最初のタスク）: 実機の測りの記録
```

新しいテストは、上の新しい兄弟のファイルに置く。上限（1,000 行）に近い今のテストのファイル（`boxes_tests.rs` 845 行・`presenter/snapshot_tests.rs` 834 行・`actor_box_sync_tests.rs` 799 行・`shell_box_handler_tests.rs` 794 行）には、テストを足さない。

### Modified Files

- `crates/areka-emo-compose/src/boxes.rs`（464 行）— `BoxIssue::ElementBelowImage` と `place` の中の判定を外す。`ElementNumberShared`・`FrontRewriter` を足す。`BoxLayout` がサーフェスごとの `BoxStackDraft`（定義から決まる部分）を持つ。`placements` の並びを「奥から手前」と説明に書く。
- `crates/areka-emo-compose/src/draw_plan.rs`（226 行）— `DrawPlan` に `base_origin: Option<OriginId>` を足す。
- `crates/areka-emo-compose/src/plan.rs`（707 行）・`plan_base.rs`（128 行）— `replace_root` が element定義の層と置き換えた 1 つの面の出どころを `base_origin` へ写す（数行）。
- `crates/areka-emo-compose/src/look_apply.rs`（868 行）— 書き出す計画の `base_origin` を `None` にする（1 行）。
- `crates/areka-emo-compose/src/world.rs`（581 行）— `bind_box_stacks`（束縛の後に `covered` を埋めた表を載せる）と `box_stack(surface_id)`。
- `crates/areka-emo-compose/src/lib.rs` — 公開する型の追加。
- `crates/areka-emo-compose/src/{boxes_tests.rs, boxes_nesting_tests.rs}` — `ElementBelowImage` を確かめるテスト 2 本の報告の期待値を「無し」に、同じ番号に画像と箱を置くテスト 1 本の報告の期待値を `ElementNumberShared` 1 件に変える（足さない）。`DrawPlan` を直に組むテスト（約 20 か所。どのファイルも 800 行未満）に欄を 1 行ずつ足す。
- `crates/areka-emo-present/src/mount.rs`（373 行）— 層 1 以降の実体を作って窓の子へ挿す `use_layers` を足す。可視・当たり・配置・片付けを全部の層へ配る。一番奥の層の実体を答える口はそのまま。
- `crates/areka-emo-present/src/presenter/show.rs`（545 行）— 節の写しを `LayerStack` 経由にする（分けていなければ今と同じ 1 回の `sync`）。
- `crates/areka-emo-present/src/presenter/hit.rs`（180 行）— `alpha_hits` を、見えている層のどれかが当たるかに変える。
- `crates/areka-emo-present/src/presenter/{target.rs, looks.rs, replace.rs, visibility.rs}` — 層の束の欄、値の出入りで層を組み直す所、差し替えと非表示のときの層の扱い。
- `crates/areka-emo-present/src/shell_target.rs`（992 行）— `log_box_issue` を外へ出し、`take_world`・`build_world` の束縛の後に `bind_box_stacks` を呼ぶ（行数は減る）。
- `crates/areka-emo-present/src/lib.rs` — `BoxSeat` の公開。
- `crates/areka-emo-text/src/actor_box.rs`（582 行）— `box_child_index` を「すぐ奥の層」基準へ直す。`shown_boxes` を箱の重ね順で並べる。`sync_boxes` が箱の置き場を受け取り、挿す位置が変わった箱の面を動かす。
- `crates/areka-emo-text/src/surface_window_child.rs`（195 行）— 箱の面（と印の面）を、作り直さずに窓の子の並びの中で動かす口。
- `crates/areka-emo-text/src/{actor.rs, marker_surface.rs}` — 箱の置き場の覚えの欄 1 つ（`actor.rs`）、印の面を箱の面と一緒に動かす所。
- `crates/areka-runtime/src/frame/scale_text.rs`（373 行）— TextScalePhase。箱の同期（`sync_boxes`）に、スコープから `box_seats` を引く口を渡す（数行）。
- `crates/areka-input/src/shell_box.rs`（149 行）— BoxPointGate。`box_receiving_point` を足す。
- `crates/areka-input/src/shell_box_handler.rs`（402 行）— `read_point` に `World` と窓の実体を足し（呼び手の `locate` は両方を持っている）、`box_under_point` の呼び出しを替える。`shell_box_handler_tests.rs` の `read_point` の呼び出し 1 か所も合わせる。
- `crates/areka-input/src/char_watch.rs`（663 行）— `wheel_box` に `World` と窓の実体を足し（呼び手のホイールの走査は両方を持っている）、`box_under_point` の呼び出しを替える。
- `crates/wintf/src/ecs/layout/hit_test/mod.rs`（583 行）— `hit_test_ex` の走査を `draw_order` に替え、前後の決まりを説明に書く。
- `crates/wintf/src/ecs/common/tree_iter.rs` — 説明文だけ（「最前面」と言えるのは節どうしに限ると書く）。
- `crates/wintf/src/ecs/graphics/visual/placement.rs` — `child_class` を `&World` から引く小さな関数（クレートの中だけ）。
- `doc/compat-architecture.md` §8 の描画メソッド `balloon` の行（要件 10.1・7.4）。
- `doc/release-notes/` の次の版 — wintf の当たる部品が変わる点（要件 6.5。完了のときに書く）。

## System Flows

### 1 フレームの順

```mermaid
sequenceDiagram
    participant Drain as drain phase
    participant Presenter as EmoPresenter
    participant Scale as text scale phase
    participant Text as TextLayerRuntime
    participant Wintf as wintf render
    Drain->>Presenter: apply_show 面かコマの替わり
    Presenter->>Presenter: 計画を引く 層へ分ける 節を写す
    Presenter->>Presenter: 面が替われば box_seats を作り直す
    Scale->>Presenter: box_seats を読む
    Scale->>Text: sync_boxes 置き場つき
    Text->>Text: 箱の面の挿す位置を合わせる
    Scale->>Text: present_frame 文字を描く
    Wintf->>Wintf: 変わった描画面だけ描いて画面へ出す
```

- 層を組み直すのは、`apply_show`（面とコマの替わり）と、後から当てる値の出入り（`set_target_looks`）だけである。文字の相からは組み直さない。
- 面を切り替えたフレームでは、drain の相で層が新しい面の分け方になり、同じフレームの後の相で箱の同期が新しい置き場へ箱の面を合わせる。どれも wintf が描く前に終わるので、途中の状態は画面に出ない（要件 1.10・3.4。複数の描画面が同じ画面の更新で替わることは未確認）。
- 文字だけが変わるフレームでは `apply_show` が呼ばれない。箱の同期は `box_seats` を読むだけで、置き場が同じなら何も書かない（要件 8.1）。

### 層を組み直すときの分岐

```mermaid
flowchart TD
    Start[層の組み直し] --> HasStack{表示中の面に BoxStack がある}
    HasStack -- いいえ --> One[1 枚で描く 今と同じ]
    HasStack -- はい --> Looks{後から当てる値がある}
    Looks -- はい --> One
    Looks -- いいえ --> Bounds[layer_bounds で分け目を求める]
    Bounds --> Empty{分け目が 0 個}
    Empty -- はい --> One
    Empty -- いいえ --> Split[split_plan で層ごとの計画を作る]
    Split --> Ok{区切れた}
    Ok -- いいえ --> Err[error を 1 度だけ残す] --> One
    Ok -- はい --> Ensure[足りない層の実体を作る]
    Ensure --> Sync[層ごとに DrawNodes を写す]
    Sync --> Seats[box_seats を作り直す]
    One --> HideExtra[余った層を隠す] --> Seats
```

「1 枚で描く」は今の道そのもので、一番奥の層（今の `emo-surface`）が計画の全部を描く。作った層は、表示の対象が差し替わるまで消さずに隠しておく（分ける面と分けない面を行き来するたびの確保を避ける。メモリとの釣り合いは未確認）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 番号の順に重ねる | BoxStack, PlanLayers, VisualMount, BoxSeating | `front_from`・`split_plan`・`box_seats` | 1 フレームの順 |
| 1.2 | 手前の画素の不透明度で隠す | VisualMount, BoxSeating | 層と箱の面は別の描画面（`SOURCE_OVER`）。箱の面は層のあいだ | — |
| 1.3 | 箱と画像が交互でも順に | PlanLayers, VisualMount | `layer_bounds`（分け目は幾つでも） | 層の組み直し |
| 1.4 | `surface.append*` も同じ | BoxStack | 畳み込んだ後の定義から作る | — |
| 1.5 | 子のサーフェスと動く画像は 1 つの部品 | BoxStack, PlanLayers | 根のすぐ下の出どころで部品を決める | — |
| 1.6 | 文字・強調・印は同じ位置 | BoxSeating | 印の面は箱の面のすぐ手前に置いて一緒に動かす | — |
| 1.7 | 文字が無ければ箱の無いときと同じ見え方 | BoxLayerApi, PlanLayers | 分けない面は今の道（同じ画素）。分ける面は文字の有無で層を変えない（4.4 の範囲） | 層の組み直し |
| 1.8 | 箱の無い面は前と同じ | BoxLayerApi, DrawOrderHitWalk | `BoxStack` が無ければ今の道 | 層の組み直し |
| 1.9 | 手前の部品が無ければ前と同じ | BoxStack, BoxSeating | `front_from` が無い・`covered` が偽なら 1 枚 | 層の組み直し |
| 1.10 | 切り替えの最初のコマから | BoxLayerApi, TextScalePhase | `apply_show` が新しい面の分け方で層を組み、同じフレームの箱の同期が `box_seats` で箱を置く | 1 フレームの順 |
| 1.11 | 拡大率とドラッグ | VisualMount | 全部の層に同じ `Arrangement` を書く | — |
| 1.12 | 行き先・保持・消える時機を変えない | BoxSeating | 文字の状態を読むだけ | — |
| 2.1 | 箱と画像が同じ番号なら箱が手前 | BoxStack | `front_from` は番号が N より大きい最初の行 | — |
| 2.2 | 同じ番号の箱は後に書いた箱が手前 | BoxStack, BoxSeating, BoxPointGate | `order`（`placements` の並び） | — |
| 2.3 | 番号の重なりの警告 | BoxStack, BoxIssueLog | `BoxIssue::ElementNumberShared` | — |
| 2.4 | 既定の行き先 | （変えない） | `placements` の先頭 | — |
| 2.5 | 同じ名前の扱い | （変えない） | `ElementDuplicateName` | — |
| 3.1 | 前面のコマと着せ替えは箱より手前 | BoxStack, PlanLayers | `PartPos::FrontAnimation` は element定義の行より手前 | — |
| 3.2 | 背面のコマは箱より奥 | BoxStack, PlanLayers | 背面の animation は位置を持たない | — |
| 3.3 | コマどうしの順を保つ | PlanLayers | 計画の項の順を変えない | — |
| 3.4 | コマ替えと同じ更新 | BoxLayerApi, LayerStack | 1 回の `apply_show` で全部の層を写す | 1 フレームの順 |
| 3.5 | 文字が動いている間も保つ | LayerStack, BoxSeating | 文字は箱の面だけで変わる | — |
| 3.6 | コマが外れたら次の更新で見える | LayerStack | 層の節が替わるだけ | — |
| 3.7 | `base` が替えている間 | PlanLayers, DrawPlan | `base_origin` の下の項は箱より奥 | — |
| 4.1 | 箱の表示は `overlay` と同じ重ね方 | VisualMount | 箱の面は別の描画面（`SOURCE_OVER`） | — |
| 4.2 | 手前が `overlay` の類なら画像と同じ見え方 | PlanLayers, VisualMount | 手前の層は `SOURCE_OVER` の項だけ | — |
| 4.3 | 奥を書き換える部品とその奥は箱より奥 | BoxStack | `front_from` を一番手前の奥を書き換える部品の次へ | — |
| 4.4 | 絵どうしの合成は前と同じ | PlanLayers, BoxLayerApi | 分けない面は同じ計画。分ける面は項の順を保ち、層 1 以降は `SOURCE_OVER` だけ（拡大率 1 で 1 階調以内） | 層の組み直し |
| 4.5 | 描けないメソッドは描かず箱も変えない | BoxStack | 描かない部品は振り分けに数えない | — |
| 4.6 | 前後は定義から決める | BoxStack | 読み込みのときに 1 度 | — |
| 4.7 | 4.3 に当たるときの警告 | BoxStack, BoxIssueLog | `BoxIssue::FrontRewriter` | — |
| 5.1 | 手前の絵が当たれば絵への操作 | BoxLayerApi, BoxPointGate | `picture_over_box_hits`・`box_receiving_point` | — |
| 5.2 | 当たらなければ箱への操作 | BoxPointGate | 同上（偽なら今の道） | — |
| 5.3 | 強調・カーソル・通知も同じ判定 | BoxPointGate, BoxLayerApi | 強調と通知は `hit` を作る 1 か所。カーソルの形は絵の当たり（`alpha_hits`）から決まり、箱を見ない | — |
| 5.4 | 操作の時点のコマで判定 | BoxLayerApi | 層の入れ物の α をその場で読む | — |
| 5.5 | 届くか通るかの決まりを変えない | VisualMount, 文書・検体・測り | 層ごとに `HitTest::surface_alpha()`。半透明どうしが重なる点の但し書きは文書に書く | — |
| 5.6 | 箱どうしの前後を描画と操作でそろえる | BoxSeating | `shown_boxes` と挿す位置が同じ `order` を使う | — |
| 5.7 | 話していない間は絵への操作 | （変えない） | `judge_box_press` | — |
| 6.1 | 描画で手前のものを当たり判定でも手前に | DrawOrderHitWalk | `hit_test_ex` | — |
| 6.2 | 描画は変えず当たり判定を合わせる | DrawOrderHitWalk | `child_class` を読む走査 | — |
| 6.3 | areka の操作の結果は同じ | DrawOrderHitWalk, BoxPointGate | areka は当たった部品を使わない | — |
| 6.4 | 決まりを公開の説明に 1 か所 | DrawOrderHitWalk | `hit_test_ex` の説明 | — |
| 6.5 | 変更の記録 | 文書・検体・測り | `doc/release-notes/` | — |
| 7.1 | 常に手前をやめる | BoxSeating, VisualMount | 挿す位置を「すぐ奥の層」基準に | — |
| 7.2 | 番号が小さい箱への警告を残さない | BoxStack, BoxIssueLog | `ElementBelowImage` を外す | — |
| 7.3 | 他の警告は同じ | BoxIssueLog | 腕を移すだけで文面を変えない | — |
| 7.4 | 見え方が変わることを文書に | 文書・検体・測り | `doc/compat-architecture.md` §8 | — |
| 8.1 | 文字だけのコマで絵を描き直さない | BoxLayerApi, BoxSeating | 層の分け方は文字に依らない。文字の相は `box_seats` を読むだけ | 1 フレームの順 |
| 8.2 | 箱の無い面で回数を増やさない | BoxLayerApi | `BoxStack` が無ければ今の道 | 層の組み直し |
| 8.3 | 届かない面で回数を増やさない | BoxStack, BoxReach | `covered` の箱が無ければ 1 枚 | 層の組み直し |
| 8.4 | 再生中に新規確保を起こさない | LayerStack, PlanLayers | 層の数は面ごとに決まり、コマと文字では変わらない。層と入れ物を使い回す | — |
| 8.5 | 実機で前後を測って記録 | 文書・検体・測り | `measurements.md` | — |
| 8.6 | 満たせなければ裁定 | 文書・検体・測り | `measurements.md` に場面と数字 | — |
| 8.7 | 数えられる量で確かめる | テスト | 層の数・節の作り直し・確保・`wintf::damage` の行 | — |
| 9.1 | `dump_surface` の今の見た目 | （変えない） | 計画は 1 本のまま | — |
| 9.2 | 番号指定と `--offline-dump` | （変えない） | 同上 | — |
| 9.3 | 箱の文字を含めない | （変えない） | 文字は計画に入れない | — |
| 10.1 | 文書 | 文書・検体・測り | `doc/compat-architecture.md` §8 | — |
| 10.2 | 試験用シェル | 文書・検体・測り | `shell-balloon-order` | — |
| 10.3 | 決定論的なテスト | テスト | Testing Strategy | — |
| 10.4 | 基準ごとに 1 本 | テスト | Testing Strategy の表 | — |
| 10.5 | 既存の箱のテスト | テスト | 報告の期待値を変える 3 本を列挙 | — |
| 10.6 | 箱の無いシェルのテスト | テスト | 期待値を変えない | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|---|---|---|---|---|---|
| BoxStack | emo-compose | 箱の重ね順と `front_from` を定義から決める | 1.1, 1.4, 1.5, 1.9, 2.1, 2.2, 2.3, 3.1, 3.2, 4.3, 4.5, 4.6, 4.7, 7.2 | `EmoWorld` の面の定義 (P0) | Service, State |
| BoxReach | emo-compose | 手前の部品が箱の四角に届きうるかを決める | 1.9, 8.3 | `AtlasTable`・外形の表 (P0) | Service |
| PlanLayers | emo-compose | 計画を分け目で層ごとの計画へ分ける | 1.1, 1.3, 1.5, 3.1, 3.2, 3.3, 3.7, 4.2, 4.4, 8.4 | `DrawPlan` の出どころ (P0)・BoxStack (P0) | Service |
| VisualMount（広げる） | emo-present | 絵の層の描画面の実体・並び・可視・当たり・配置 | 1.2, 1.11, 4.1, 5.5, 7.1 | wintf の ECS (P0) | State |
| LayerStack | emo-present | 層ごとの節の写しと計画の入れ物 | 3.4, 3.5, 3.6, 8.4 | `DrawNodes` (P0)・VisualMount (P0) | State |
| BoxLayerApi | emo-present | 面とコマの替わりで層を組み直し、箱の置き場と手前の絵の当たりを答える | 1.7, 1.8, 1.10, 3.4, 4.4, 5.1, 5.3, 5.4, 8.1, 8.2 | PlanLayers (P0)・LayerStack (P0)・VisualMount (P0) | Service, State |
| BoxIssueLog | emo-present | 箱の報告を 1 件 1 行で記録する | 2.3, 4.7, 7.2, 7.3 | `BoxIssue` (P0) | Service |
| BoxSeating | emo-text | 箱の面を挿す位置と、箱の重ね順の並び | 1.1, 1.2, 1.6, 1.9, 1.12, 2.2, 5.6, 7.1, 8.1 | `BoxSeat` (P0)・`TextLayerState` (P0) | Service, State |
| TextScalePhase | runtime | 表示層の箱の置き場を、同じフレームの箱の同期へ渡す | 1.10 | BoxLayerApi (P0)・BoxSeating (P0) | Service |
| BoxPointGate | input | 箱の上の点が箱への操作かを決める前段 | 2.2, 5.1, 5.2, 5.3, 6.3 | BoxLayerApi (P0)・`shown_boxes` (P0) | Service |
| DrawOrderHitWalk | wintf | 描画の前後の順で当たりを調べる | 1.8, 6.1, 6.2, 6.3, 6.4 | `child_class` (P0) | Service |
| 文書・検体・測り | doc・テストの資産 | 決まりの文書、挟んだ並びの検体、実機の数字の記録 | 5.5, 6.5, 7.4, 8.5, 8.6, 10.1, 10.2 | — | — |

### areka-emo-compose

#### BoxStack

| Field | Detail |
|---|---|
| Intent | サーフェスごとに、箱の重ね順と、箱ごとの「ここから手前」の位置を定義から決める |
| Requirements | 1.1, 1.4, 1.5, 1.9, 2.1, 2.2, 2.3, 3.1, 3.2, 4.3, 4.5, 4.6, 4.7, 7.2 |

**Responsibilities & Constraints**

- `fold_boxes` の中で、畳み込んだ後の面の定義（`surface.append*` を足した後の element定義と animation）から作る。fs・時計・乱数に触れない。同じ入力から同じ表ができる。
- 持つもの: 箱の列（奥から手前）、箱ごとの `front_from`、前面の animation の番号 → 描く順の表。
- 描画メソッドの振り分け（前の「前後の決め方」の表）はこのファイルの関数 1 つに置く。`plan_mix.rs` の `mix_of` と食い違わないことをテストで確かめる（`mix_of` が `SOURCE_OVER` 以外を返す語は必ず「奥を書き換える」）。
- animation が奥を書き換えるかは、その animation の全部の pattern定義（`import` 行が広げたコマを含む）と、`insert` で差し込む相手（たどる深さは面の animation の数で止める）で決める。
- 同じ番号の報告は、サーフェスと element番号の組ごとに 1 件。その番号に、箱が 2 つ以上あるか、箱と画像（サーフェスを置く行を含む）が両方あるときに作る。同じ名前の重複で読み捨てた行は数えない。
- 手前の奥を書き換える部品の報告は、サーフェスと箱の組ごとに 1 件。
- 型を 2 つに分ける。`fold_boxes` が作るのは `BoxStackDraft`（定義から決まる部分。`covered` を持たない）。`covered` 入りの `BoxStack` を作れるのは、束縛の後の `EmoWorld::bind_box_stacks`（BoxReach）だけである。`layer_bounds`・`seat_of`・`split_plan` は `BoxStack` だけを受け取るので、`covered` を埋めていない表は渡せない。
- 面の定義に無い番号の animation（コマだけが在るもの。計画では前面の塊に積まれる）は、表に載らない。語も位置も読み込みのときには分からないので、`front_from` にも届く範囲にも数えない。計画に現れたときの扱いは PlanLayers に書く。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
/// 根の段の絵の部品の、定義から決まる位置。奥から手前の順に大きい。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PartPos {
    /// element定義の行（番号と、同じ番号の中の何行目か）。
    Element { number: u32, nth: u32 },
    /// `background` の付かない animation と着せ替え（描く順の何番目か）。
    FrontAnimation { rank: u32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct BoxSlot {
    pub name: BoxName,
    pub element: u32,
    /// この位置から手前の部品が、箱の表示より手前。`None` は手前に描く部品が無い。
    pub front_from: Option<PartPos>,
    /// `front_from` から手前の部品のどれかが、箱の四角に届きうるか。
    pub covered: bool,
}

/// 束縛の後の表。作れるのは `EmoWorld::bind_box_stacks` だけ（欄は非公開）。
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStack { /* `BoxStackDraft` と、箱ごとの `covered` */ }

impl BoxStack {
    /// 箱の列（奥から手前）。添字が箱の重ね順。
    pub fn slots(&self) -> &[BoxSlot];
    /// 箱の重ね順（奥が 0）。
    pub fn order_of(&self, name: &BoxName) -> Option<usize>;
    /// 根のすぐ下の出どころの位置。背面の animation と、面の定義に無い animation は `None`。
    pub fn pos_of(&self, kind: OriginKind) -> Option<PartPos>;
}

/// 定義から決まる表（箱の重ね順・`front_from`・前面の animation の描く順）。`covered` を持たない。
#[derive(Clone, Debug, PartialEq)]
pub struct BoxStackDraft { /* 欄は非公開 */ }

impl BoxLayout {
    /// 箱の無い番号は `None`。読むのは `bind_box_stacks` とテストだけ。
    pub fn stack_draft(&self, surface_id: u32) -> Option<&BoxStackDraft>;
}

/// 足す報告。
pub enum BoxIssue {
    // …今の種類（`ElementBelowImage` は外す）…
    /// 同じ element番号を、箱どうしか、箱と絵の行が持つ（両方を採る）。
    ElementNumberShared { surface: u32, element: u32, names: Vec<String>, with_picture: bool },
    /// 箱より手前に、奥を書き換える描画メソッドの部品がある（その部品までを箱より奥に描く）。
    FrontRewriter { surface: u32, name: String, part: RewriterPart, method: String },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RewriterPart { Element(u32), Animation(u32) }
```

- Preconditions: `fold_boxes` に渡す面の表が、箱を置く面の定義を持つ。
- Postconditions: `slots()` は element番号の昇順で、同じ番号は書いた順。`front_from` は添字について単調（奥の箱の値は手前の箱の値以下。`None` を最大として比べる）。
- Invariants: 表は読み込みの後に変わらない（要件 4.6）。

**Implementation Notes**

- Integration: `fold_boxes` が置き場所の列を作った後に、面ごとに `box_stack.rs` の関数を呼び、表と報告 2 種（番号の重なり・`FrontRewriter`）を受け取る。`place` の中の `ElementBelowImage` の判定は外す。
- Validation: 文面で書いた定義から表と報告を確かめる純粋なテスト（Windows に依らない）。
- Risks: `insert` の入れ子と、着せ替えの手順（`bind_steps.rs`）が置く面の扱いを読み違えると、奥を書き換える部品を見落とす。見落とすと、分けたときに絵どうしの画素が変わる。テストで `insert` 越しの例を固定し、`split_plan` の側でも「手前の層へ移す項は `SOURCE_OVER` だけ」を確かめて、違えば分けない（下の PlanLayers）。

#### BoxReach

| Field | Detail |
|---|---|
| Intent | 箱より手前の部品が箱の四角に届きうるか（`covered`）を、束縛の後に 1 度決める |
| Requirements | 1.9, 8.3 |

**Responsibilities & Constraints**

- 絵 1 枚の届く範囲は、**透明でない画素を囲む矩形**で測る。描く大きさ（絵の全体）では測らない。サーフェスと同じ大きさの透明な絵に小さな中身を描く書き方で、中身が箱から離れていれば届かないと答えるためである。材料は今の `AtlasTable` にある（`Placement` の `trim_offset` と `uv_rect` の大きさ。焼くときに α が 0 でない画素を囲んだ矩形）。置き場の無い絵（全部が透明）の範囲は空。行に大きさの直しがあれば `Fit::map_rect` で写し、行の X,Y を足す。
- `overlay` と同じ重ね方で描かない絵（子のサーフェスの中の `asis` 用の絵や `reduce` の絵など）は、描く大きさの全体を範囲とする。入れ子の `asis` が塗る下地は、置いた面の外形を範囲とする。
- サーフェスを置く行は、置いた位置と子の面の届く範囲（子の大きさの直しがあれば同じく写す）。描けない語で置いた行も、中身が描かれるので数える。animation と着せ替えは、全部の pattern定義について「置く位置＋指す面の届く範囲」の和（`insert` の相手を含む）。動く画像と取り込んだ絵は、全部のコマの矩形の和。
- 面の届く範囲は、その面の element定義の行と animation の届く範囲の和で、外形（`build_extents`）と違い、**全部の animation の全部の pattern定義**を数える。外形は `sometimes` などの抽選の animation を数えないので、そのまま使うと届く範囲を小さく見積もる。
- たどる広がりは外形と同じ予算で止める。予算が尽きた・循環した・位置を定義から決められない部品は、面の全体に届くとみなす（届かないと誤るより、届くと誤るほうが害が小さい。誤っても描画面が 1 枚増えるだけ）。
- 箱の四角は X,Y と `size`。届く範囲と 1 画素でも交われば `covered` を真にする。

**Contracts**: Service [x]

##### Service Interface

```rust
impl EmoWorld {
    /// 束縛の後に 1 度呼ぶ。`layout` の `BoxStackDraft` に `covered` を足した `BoxStack` を作り、面の表に載せる。
    pub fn bind_box_stacks(&mut self, layout: &BoxLayout, atlas: &AtlasTable);
    /// 表示層が読む表（`covered` 入り）。箱の無い面と、束縛の前は `None`。
    pub fn box_stack(&self, surface_id: u32) -> Option<&BoxStack>;
}
```

- Preconditions: `bind_atlas` が済んでいる。
- Postconditions: 同じ入力から同じ表ができる。バルーンの面の表（箱を持たない）では何も載らない。

**Implementation Notes**

- Integration: `ShellTarget::take_world`・`build_world` が `bind_atlas` の直後に呼ぶ（スコープごとの面の表のどれにも同じ表が載る）。
- Validation: 「箱から離れたまばたき」「サーフェスと同じ大きさで、中身が箱から離れた絵」「箱を横切る animation」「`sometimes` の animation」「`insert` 越し」「子のサーフェス（描けない語で置いた行を含む）」の 6 例を純粋なテストで固定する。
- Risks: 届く範囲の見積もりは新しい計算で、今のコードに同じものが無い。この関数の答えが、面を分けるかどうかと要件 8.3 の合否を決める。

#### PlanLayers

| Field | Detail |
|---|---|
| Intent | 箱の重ね方の表から分け目を求め、計画を層ごとの計画へ分け、箱のすぐ奥の層を答える |
| Requirements | 1.1, 1.3, 1.5, 3.1, 3.2, 3.3, 3.7, 4.2, 4.4, 8.4 |

**Responsibilities & Constraints**

- 純粋。入れ物（分け目の列・層ごとの計画）は呼び手のものを空にして使い回し、定常では確保しない。
- 項の部品は、項の出どころを親へたどって決める。`base_origin` の下の項は「替わった絵」で、どの分け目よりも奥。根のすぐ下の出どころが `Element`・`Animation` なら `BoxStack::pos_of` の位置。根そのものが出どころの項（前面の層のまとめの開きと閉じ）は、部品に数えない。
- `pos_of` が `None` を返す項は、直前の項と同じ層に入れる（先頭なら層 0）。背面の animation の項は計画の先頭に並ぶので層 0 に入る。面の定義に無い animation の項は前面の塊の中に現れ、直前の項の層に入る。この項は読み込みのときの振り分け（要件 4.3・4.6）に数えられていないので、手前の層に入って `SOURCE_OVER` でなければ、下の `Err` で 1 枚の描き方へ倒れる。届く範囲にも数えられていないので、この項だけでは層は分かれない（箱はその絵の手前に出る。本 spec の前と同じ見え方）。
- 分け目ごとに「その位置以上の部品に属する最初の項」の添字を求める。計画の項は位置の順に並んでいるので、添字は分け目について単調になる。
- 層 0 は先頭から最初の添字まで。層 j は j 番目の添字から次の添字まで。項の順は変えない（要件 3.3）。
- 前面の層のまとめの中に添字が来たとき: 層 0 の終わりにまとめの閉じを足し、最後の層から元の閉じを除く。まとめが位置 (0,0)・不透明度 1・大きさの直し無し・切り抜き無し・`SOURCE_OVER` で、出どころが根のときだけ行う。
- 次のどれかなら区切らずに `Err` を返す（呼び手は 1 枚で描く）: 計画が出どころを持たない／添字が根以外のまとめの中に来る／前面の層のまとめが上の条件を満たさない／層 1 以降へ移す一番外の項に `SOURCE_OVER` でないものがある。

**Contracts**: Service [x]

##### Service Interface

```rust
/// 箱の重ね方の表から分け目（昇順・重複なし）を求める。`covered` で `front_from` を持つ箱の全部が分け目を作る。
pub fn layer_bounds(stack: &BoxStack, out: &mut Vec<PartPos>);

/// 箱のすぐ奥の層の番号（一番奥の層が 0）。`front_from` より小さい分け目の数。`front_from` が無ければ分け目の数。
pub fn seat_of(stack: &BoxStack, bounds: &[PartPos], name: &BoxName) -> Option<usize>;

/// 計画を分け目で区切り、層ごとの計画を書く。`layers.len() == bounds.len() + 1`。
/// 各層の計画は面・土台の面・外形が `plan` と同じで、出どころの 2 列は空。
pub fn split_plan(
    plan: &DrawPlan,
    stack: &BoxStack,
    bounds: &[PartPos],
    layers: &mut [DrawPlan],
) -> Result<(), SplitError>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SplitError {
    /// 計画が出どころを持たない（後から当てる値を当てた計画）。
    NoOrigins,
    /// 分け目が、外へ出せないまとめの中に来る。
    InsideGroup { item: usize },
    /// 手前の層へ移す項に `SOURCE_OVER` でないものがある。
    NotOverInFront { item: usize },
}

pub struct DrawPlan {
    // …今の欄…
    /// `replace_root` が根の段の element定義の層と置き換えた 1 つの面の出どころ（置いた側の出どころは animation）。
    /// 置き換えていなければ `None`。
    pub base_origin: Option<OriginId>,
}
```

- Preconditions: `bounds` は `layer_bounds` の答え（空でない）。`plan.surface_id` の `BoxStack` を渡す。
- Postconditions: 層の計画の項を層 0 から順につなぐと、`plan.items` と同じ項が同じ順に並ぶ（前面の層のまとめの閉じの位置だけが違う）。
- Invariants: `plan` は書き換えない（メモの中身と読み出しの絵は変わらない。要件 9.1・9.2）。

**Implementation Notes**

- Integration: `base_origin` に写すのは、`replace_root`（`plan_base.rs`）が element定義の層と置き換えた 1 つの積み荷の面へ入るときに作る出どころだけである。`replace_root` がその積み荷に印を付け、`plan.rs` の走査が印を見て写す。「`NestWord::Base` で入ること」を条件にしない（語に頼ると、`base` の語でサーフェスを置く element定義の行を「替わった絵」と取り違える形を作れる。今は `fold.rs` の `normalize_element` がこの行の語を `overlay` に直すので、行が `NestWord::Base` で入ることは無い）。メモの鍵は変えない。
- Validation: 計画の項と出どころを直に組む純粋なテスト。分け目の無い計画・前面の層のまとめがある計画・`base` が替えた計画・箱が 2 つで分け目が 2 つの計画・面の定義に無い animation の項がある計画を固定する。合成器で組んだ計画でも、箱より大きい番号の `elementN,base,サーフェス番号` の行が `base_origin` を持たず、箱より手前の層に入ることを確かめる。
- Risks: 「まとめの外へ出しても同じ」は `SOURCE_OVER` の結合則に頼る。8 ビットの丸めで 1 階調の差が出うる（未確認）。画面の外の描き手で、分ける前の計画の絵と、層の計画を順に重ねた絵を比べるテストを置く。

### areka-emo-present

#### VisualMount（絵の層の実体）

| Field | Detail |
|---|---|
| Intent | シェルの窓の子として絵の層の描画面を持ち、並び・可視・当たり・配置・片付けを受け持つ |
| Requirements | 1.2, 1.11, 4.1, 5.5, 7.1 |

**Responsibilities & Constraints**

- 一番奥の層（層 0）は、今の `emo-surface` と原寸のまとめの節をそのまま使う。層 1 以降は同じ部品の組（`Visual`・`Arrangement`・`OwnSurface`・合成の色空間・`HitTest::surface_alpha()`・原寸のまとめの節）を持つ実体で、名前は `emo-surface-front:{番号}`（`wintf::damage` の行で層を見分ける）。
- 窓の子の並び（先頭ほど手前）は `[差し込み口, 箱…, 層 K, 箱…, 層 K-1, …, 箱…, 層 0]`。層 1 以降を作るときは、層 0 のすぐ手前へ `層 K, …, 層 1` の順に挿す。箱の面を層のあいだへ動かすのは文字の層（BoxSeating）で、同じフレームの後の相で行う。
- 可視・当たり・配置（原寸・拡大率・タグの倍率）は、使っている全部の層へ同じ値を書く（同じ値なら書かない。今の守りと同じ）。使っていない層は見えず、当たらない（`Visual.is_visible = false`・`HitTest::none()`）。
- 作った層は、装着の片付け（`despawn`）まで消さない。
- 普通のバルーンの窓では層 1 以降を作らない（呼び手が求めない）。

**Contracts**: State [x]

```rust
impl VisualMount {
    /// 層を `count` 枚（1 以上）使う。足りない層の実体を作り、余った層を隠す。層ごとの原寸のまとめの節を返す。
    pub(crate) fn use_layers(&mut self, world: &mut World, count: usize) -> &[Entity];
    /// 使っている層の描画面の実体（奥から手前。先頭が今の `surface_entity`）。
    pub(crate) fn layer_surfaces(&self) -> &[Entity];
}
```

- Risks: 描画面が 1 枚増えるたびに、窓の物理の大きさの入れ物と WUC の描画面が 1 組増える（量は未確認）。隠した層はメモリを持ち続ける。

#### LayerStack

| Field | Detail |
|---|---|
| Intent | 層ごとの節の写し（`DrawNodes`）と、層ごとの計画の入れ物、今の分け目を持つ |
| Requirements | 3.4, 3.5, 3.6, 8.4 |

**Responsibilities & Constraints**

- 表示の対象ごとに 1 つ（今の `PresentTarget::nodes` を置き換える）。層ごとに `DrawNodes` を 1 つ持ち、層の計画を写す。等しい項は節に触らないので、項が変わらなかった層は描き直されない。
- 分けていなければ、層 0 に今と同じ計画（`looks.drawn(plan)`）を渡す。節も版も今と同じになる。
- 層の計画の入れ物と分け目の列は使い回す（定常では確保しない）。分け目は面ごとに決まるので、表示するサーフェスが替わったときにだけ求め直す。
- 節の写しが失敗したら（GPU の呼び出しの失敗）、組み直す前の分け目と層の数を保って `Err` を返す。

**Contracts**: State [x]

- State model: `層ごとの DrawNodes`・`層ごとの計画の入れ物`・`今の分け目の列`・`使っている層の数`。
- Concurrency strategy: UI スレッドだけが触る（今の `VisualMount` と同じ）。

**Implementation Notes**

- Integration: `presenter/show.rs` の `nodes.sync(...)` の 1 行を、層の束の写しに替える。層の実体は `VisualMount::use_layers` から受け取る。
- Validation: 層の数・層ごとに写した項・窓の子の並び・層ごとの `Arrangement` を ECS の値で確かめる。

#### BoxLayerApi

| Field | Detail |
|---|---|
| Intent | 面とコマの替わりで層を組み直し、箱のすぐ奥の層と「手前の絵が当たるか」を答える |
| Requirements | 1.7, 1.8, 1.10, 3.4, 4.4, 5.1, 5.3, 5.4, 8.1, 8.2 |

**Responsibilities & Constraints**

- 層の組み直し（前の「層を組み直すときの分岐」）は 1 つの内側の関数で、`apply_show`（面とコマの替わり）と、後から当てる値の出入り（`set_target_looks`）の 2 か所が呼ぶ。文字の層からは呼ばれない。口も持たない。
- `apply_show` の中では、引いた計画をそのまま区切る。`set_target_looks` の中では、今の道と同じく表示中の計画をメモから引き、メモに無ければ今と同じく `apply_show` へ回る。合成はし直さない。
- `box_seats` は、表示しているサーフェスの箱ごとに「すぐ奥の層の実体」と重ね順を答える。答えは表示しているサーフェス（と、分けているかどうか）だけで決まり、箱に文字があるかどうかには依らない。層の組み立てが変わったときにだけ作り直す。分けていなければ、どの箱も層 0 を答える（今の並びと同じになる）。
- `picture_over_box_hits` は、その箱のすぐ奥の層より手前にある、使っている層のどれかが、client の物理ピクセル (x, y) で当たるかを答える。読むのは `wintf::ecs::surface_alpha_hits`（α が 128 以上。シェルの絵の当たりと同じ口）。分けていなければ偽。
- シェルの絵が当たるか（`alpha_hits`。当たりの名前の解決の前段）は、使っている層のどれかが当たるかで答える。wintf のクリックの透過も層ごとに同じ読みをするので、2 つの答えは今までどおり一致する。層ごとに読むので、どの層も α が 128 に満たず、重ねると 128 以上になる点は、分けている面でだけ「届く」から「通る」に変わる（要件 5.5 の但し書き。文書に書く）。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
/// 箱 1 つの置き場（表示しているサーフェスの箱ごと）。
#[derive(Clone, Debug, PartialEq)]
pub struct BoxSeat {
    pub name: BoxName,
    /// 箱のすぐ奥の絵の層の実体（シェルの窓の直接の子）。
    pub behind: Entity,
    /// 箱の重ね順（奥が 0）。
    pub order: u32,
}

impl EmoPresenter {
    /// 表示しているサーフェスの箱の置き場。箱の無い面・未表示は空。
    pub fn box_seats(&self, target: TargetId) -> &[BoxSeat];

    /// 箱の表示より手前に描いている絵が、client の物理ピクセル (x, y) で当たるか。
    pub fn picture_over_box_hits(
        &self,
        world: &World,
        target: TargetId,
        name: &BoxName,
        x: i64,
        y: i64,
    ) -> bool;
}
```

- Preconditions: UI スレッド。
- Postconditions: `apply_show` か `set_target_looks` が `Ok` を返した後、`box_seats` はその時点の層の組み立てを答える。
- Invariants: 層の組み立ては「表示しているサーフェスの `BoxStack`・後から当てる値の有無」だけで決まる。コマと文字では変わらない。

**Implementation Notes**

- Integration: 新しいファイル `presenter/box_layers.rs` に置く。`show.rs` と `looks.rs` は、節を写す 1 か所を層の組み直しの呼び出しに替える。
- Validation: `split_plan` が `Err` を返したら、表示の対象とサーフェスの組ごとに 1 度だけ `error!` を残し、1 枚で描く（箱は全部の絵の手前。本 spec の前と同じ見え方）。
- Risks: 届きうる箱を持つ面では、話していない間も描画面が 2 枚以上ある。メモリと 1 コマの所要は未確認で、M2 で測る。

#### BoxIssueLog

| Field | Detail |
|---|---|
| Intent | 箱の報告 1 件を `warn!` 1 行にする |
| Requirements | 2.3, 4.7, 7.2, 7.3 |

- `shell_target.rs` の `log_box_issue` を `shell_target_box_log.rs` へ移す。今の腕の文面と欄は変えない（要件 7.3）。`ElementBelowImage` の腕を外す（要件 7.2）。
- 足す腕 1: `ElementNumberShared` — 欄は `surface`・`element`・`names`（その番号を持つ箱の名前の全部）・`with_picture`。
- 足す腕 2: `FrontRewriter` — 欄は `surface`・`name`・`element` か `animation`（一番手前の奥を書き換える部品）・`method`。
- 記録は `load_shell_target` が読み込みのたびに 1 度出す（今の箱の報告と同じ場所）。スコープごとの面の表の組み直しでは出さない。

### areka-emo-text

#### BoxSeating

| Field | Detail |
|---|---|
| Intent | 箱の面を窓の子のどこへ挿すかを「すぐ奥の層」から決め、箱を重ね順で並べる |
| Requirements | 1.1, 1.2, 1.6, 1.9, 1.12, 2.2, 5.6, 7.1, 8.1 |

**Responsibilities & Constraints**

- 箱の面を挿す位置: 「すぐ奥の層の実体の位置」から、同じ層をすぐ奥に持つ箱のうち自分より奥（`order` が小さい）の箱の面の数（文字の面と印の面）を引いた位置。分けていなければ、今の式（差し込み口の直後から element番号の大きい順）と同じ並びになる。
- 印の面は、今までどおり箱の文字の面のすぐ手前に置く（要件 1.6）。箱の面を動かすときは印の面も一緒に動かす。
- 毎フレームの箱の同期で、登録済みの箱の面の今の位置と、あるべき位置を比べる。違えば、面を作り直さずに窓の子の並びの中で動かす（`insert_child` は既に子である実体を並べ替える）。文字の進み具合と面の中身は保つ。置き場が変わるのは、面の切り替えと、後から当てる値の出入り（と、区切れずに 1 枚で描く縮退）のときだけで、文字の出入りでは変わらない。同じ置き場なら何も書かない。
- 文字の無い箱は今までどおり面を持たない。その箱の置き場は使われないだけで、層の分け方には関わらない。
- `shown_boxes` の並びを、手前から「`order` の大きい順」にする（今は element番号だけで並べ、同じ番号の前後が決まらない）。挿す位置と同じ `order` を使うので、描画と操作の前後がそろう（要件 5.6）。
- 文字の行き先・保持・消える時機には触らない（要件 1.12）。文字の層から表示層を呼ぶ所は足さない（要件 8.1）。

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
impl TextLayerRuntime {
    /// 毎フレームの箱の同期。今の入力に、スコープごとの箱の置き場を引く口 `seats` を足す。
    pub fn sync_boxes<'a>(
        &mut self,
        world: &mut World,
        shell_views: &[(ActorKey, Option<(TextSlotView, u32)>)],
        seats: impl Fn(&ActorKey) -> &'a [BoxSeat],
    );
}
```

- Preconditions: `seats` は、同じフレームの `apply_show`（drain の相）の後の `box_seats` の答え。
- Postconditions: 同期の後、登録済みの箱の面は、置き場のとおりの位置にある。置き場に名前の無い箱（表に無い）は、全部の層の手前に置く。
- Invariants: 箱の登録の鍵（装着先・置き場所・絵の大きさ）は変えない。置き場が変わっても登録し直さない。

**Implementation Notes**

- Integration: 位置の式と重ね順の並べ方は新しいファイル `actor_box_seat.rs` に置き、`actor_box.rs` の `box_child_index` はそれを呼ぶ。`actor_present.rs`（962 行）には足さない。
- Validation: 今ある窓の子の並びのテスト（`actor_box_sync_tests.rs`・`actor_box_present_tests.rs`・`marker_surface_tests.rs`）は、分けていない並びを確かめているので期待値を変えない。
- Risks: 文字の層を借りられないフレーム（今もある縮退）では、箱の同期が走らない。それが面を切り替えたフレームに重なると、箱の面が前の置き場に残り、次のフレームの同期まで前後が合わないことがある（層を新しく作ったフレームなら、箱は全部の層の手前に残る）。

### areka-runtime

#### TextScalePhase

`run_text_scale_phase`（`frame/scale_text.rs`）が `sync_boxes` を呼ぶ所で、スコープから `presenter.box_seats(shell_target(scope))` を引く口を渡す（要件 1.10）。足すのはこれだけである。文字の層から表示層へ渡すものは無く、フレームの時刻も要らない。フレームをまたいで使い回す入れ物の型は変えない。

### areka-input

#### BoxPointGate

| Field | Detail |
|---|---|
| Intent | 点の下の箱を選び、その箱より手前の絵が当たるなら「箱の外」と答える |
| Requirements | 2.2, 5.1, 5.2, 5.3, 6.3 |

```rust
/// 点の下にある箱（`shown_boxes` の要素）を 1 つ選ぶ。`boxes` は手前から。
/// 選んだ箱の表示より手前の絵がその点で当たる（`picture_in_front`）なら `None`。
pub(crate) fn box_receiving_point<'a>(
    boxes: &'a [ShownBox],
    x: f32,
    y: f32,
    picture_in_front: impl FnOnce(&BoxName) -> bool,
) -> Option<&'a ShownBox>;
```

- 今の `box_under_point` の呼び出しは 2 か所（移動と押下が通る `shell_box_handler.rs` の `read_point`、ホイールの `char_watch.rs` の `wheel_box`）で、両方をこの関数に替える。どちらの関数も今は `World` と表示層を受け取っていないので、引数に `World` と窓の実体を足す（呼び手の `locate` とホイールの走査は両方を持っている）。表示層は、絵の当たりの解決（`resolve_hit_owned`）と同じく `window_runtime_wiring(world, window)` の `presenter()` から読み、`picture_in_front` に `EmoPresenter::picture_over_box_hits` を渡す。
- 強調と通知は、`read_point` の `hit` から決まる（`judge_box_move`・`judge_box_press`）。`hit` を作る 1 か所に判定を置くので、2 つが同じ判定になる。`None` のときは今の「箱の外」の道（シェルの絵への操作）へ進む。
- カーソルの形は `read_point` を通らない。`cursor_answer.rs` の `answer_char_cursor` が、絵の当たり（`resolve_hit_owned` の答えの領域の名前）だけから決め、箱を見ない。層を分けても、絵の当たりは使っている層のどれかが当たるかで答え（BoxLayerApi の `alpha_hits`）、領域の名前は 1 本の計画から塗った ID の絵で引くので、形は本 spec の前と同じになる。結果は要件 5.1・5.2 と合う（要件 5.3）。手前の絵が当たる点では絵の領域の形になり、箱が受ける点では今までどおりの形（箱の下の絵の領域の形か、既定の形）になる。このファイルは変えず、テストを 1 本足して固定する。
- 一番手前の箱だけを見る。その箱より手前の絵が当たれば、奥の箱があってもシェルの絵への操作にする（手前の絵は奥の箱も隠している）。
- 表示層を借りられないときは、`picture_in_front` を偽として今の道へ進む（箱への操作になる）。

### wintf

#### DrawOrderHitWalk

| Field | Detail |
|---|---|
| Intent | 当たり判定の走査を、実際に描かれる前後（手前から）の順にする |
| Requirements | 1.8, 6.1, 6.2, 6.3, 6.4 |

**Responsibilities & Constraints**

- 描画の決まり（変えない）: 描画面の持ち主 H の下では、⑴ 手動の持ち主（H の部分木を、節と用意中の自動の持ち主を通り抜けて前順にたどり、出会った順に先のものほど手前）、⑵ 自動で上げた持ち主（同じ前順で後のものほど手前。手動の持ち主より奥）、⑶ H の描画面に描く節（後の子ほど手前。⑴⑵ より奥）の順に手前から並ぶ。
- 走査は同じ順で実体を返す。H について、⑴ を前順に 1 つずつ（それぞれを持ち主として同じ規則で下る）、⑵ を前順の逆に 1 つずつ、⑶ を今と同じ「逆順・後順」で返し、最後に H 自身を返す。
- 分類は `placement.rs` の `child_class`（描画の並びを決めている関数）を読む。走査の芯は、子の並びと分類を引く関数を引数で受け取る（`wuc_children_order` と同じ形）。`hit_test_ex` は `World` から引く関数を渡す。`Visual` を持たない実体と窓の外の実体（分類が「その他」）の下は、今の順（逆順・後順）のまま下る。根に渡された実体が描画面の持ち主でないときも、今の順のまま下り、持ち主に着いた所から上の規則に切り替える。
- 見えない `Visual` の部分木を飛ばす扱いは今のまま。
- 走査の積み場はスレッドごとに使い回し、定常では確保しない（今の `hit_test_ex` と同じ。クリックの透過の判定から毎フレーム呼ばれる）。
- 公開の関数（`hit_test`・`hit_test_ex`・`hit_test_in_window`・`hit_test_in_window_ex`）の形は変えない。変わるのは、重なった手動の持ち主どうし（と、手動の持ち主と節の兄弟）で返る実体である。前後の決まりは `hit_test_ex` の説明に 1 か所書き、ほかの説明はそこを指す（要件 6.4）。

**Contracts**: Service [x]

新しい走査（`DrawOrderWalk`）はクレートの中だけで使い、公開しない。口は今の `DepthFirstReversePostOrder` と同じ形（積み場を受け取って作る・`next_where`・積み場を返す）にする。

**Implementation Notes**

- Integration: `hit_test_ex` の中の `DepthFirstReversePostOrder` を `DrawOrderWalk` に替える。`DepthFirstReversePostOrder` は公開の型として残し、順も変えない。
- Validation: `research.md` 5.1 の表の 4 行（手動どうし・節どうし・自動どうし・手動と節）を 1 本ずつ確かめる。`draw_order_tests.rs` は分類を引数で渡す（`placement_tests.rs` が `wuc_children_order` を確かめる形と同じ）。分類に読む部品（`VisualGraphics` ほか）の一部は wintf の係（`sync_surface_owner_parts`）が入れ外しするので、係を回さないテストの世界では製品と違う分類になりうるためである。描画の側の並び（`wuc_children_order`）と走査の順が合うことを、同じ木と同じ分類で確かめるテストを 1 本置く。
- Risks: areka のシェルの窓とバルーンの窓では、重なった所で「当たった実体」が絵の面から箱の面・差し込み口へ変わる。areka の製品のコードは当たった実体を使わないが、wintf がポインタの状態を付ける実体は変わる。入った・出たの通知の出方が変わらないことは未確認で、areka-input の今のテストを期待値を変えずに通して確かめる（要件 6.3）。このとき、wintf の係を 1 回まわした世界（部品が製品と同じに入った状態）で確かめる。係を回さない世界では分類が全部「その他」になり、今の順のまま通ってしまう。

### 文書・検体・測り

- **`doc/compat-architecture.md` §8 の `balloon` の行**（要件 10.1・7.4）: 「常に画像より手前」と警告の記述を外し、次を書く。element番号の順の重ね方／前面の animation のコマと着せ替えは箱より手前・`background` 付きは奥／奥を書き換える描画メソッドの部品があるときの前後と警告／pattern定義の `base` が絵を替えている間の前後／同じ element番号のときの前後と警告／重なる位置のポインタ操作／本 spec の前に箱が手前だった重なり（番号の大きい画像・前面のコマ・着せ替え）で見え方が変わること／層に分けている面で、半透明どうしが重なる点が「届く」から「通る」に変わること（要件 5.5）。
- **変更の記録**（要件 6.5）: 完了のときに `doc/release-notes/` の次の版へ、wintf の当たる部品が変わる点（重なった、描画面を自分で持つ兄弟の部品で、当たる部品が奥のものから手前のものへ変わる）を書く。
- **検体**（要件 10.2）: Testing Strategy の「検体」の節。
- **測りの記録**（要件 8.5・8.6）: `measurements.md`。

### 実装の順と、並行できる境

1. 最初のタスクは、絵の層を 2 枚に固定で分ける小さな試し（検体 1 つ）を作り、「実機で確かめること」の M1〜M3 を測る。M1 か M2 が外れたら、残りのタスクへ進む前に止めて報告する。
2. `areka-emo-compose` の 3 つ（BoxStack・BoxReach・PlanLayers）と、wintf の DrawOrderHitWalk は、互いに触るファイルが重ならないので並行できる。
3. `areka-emo-present`（VisualMount・LayerStack・BoxLayerApi・BoxIssueLog）は 2 の `areka-emo-compose` の後。
4. `areka-emo-text`（BoxSeating）と `areka-runtime`（TextScalePhase）は 3 の後。`areka-input`（BoxPointGate）は 3 の後で、4 の前半と並行できる。
5. 文書と測り（M4・M5・性能）は最後。

## Data Models

型は Components and Interfaces の各ブロックに書いた。決まりは 3 つである。箱の重ね順（element番号の昇順・同じ番号は書いた順）を、描画（挿す位置）・操作（`shown_boxes`）・既定の行き先（先頭）が同じ列から読む。`front_from` は箱の重ね順について単調である。層 1 以降に入る項は `SOURCE_OVER` だけである。

### Data Contracts & Integration

ログの行（`warn!`・読み込みのたびに 1 度）:

| 報告 | 欄 | 条件 |
|---|---|---|
| `ElementNumberShared` | `surface`・`element`・`names`・`with_picture` | サーフェスと element番号の組ごとに 1 件（要件 2.3） |
| `FrontRewriter` | `surface`・`name`・`element` か `animation`・`method` | サーフェスと箱の組ごとに 1 件（要件 4.7） |

`ElementBelowImage` の行（「箱の element番号が画像の element番号より小さい」）は出さない（要件 7.2）。

## Error Handling

### Error Strategy

- 定義の誤り（同じ番号・手前の奥を書き換える部品）は、読み捨てずに採り、決めた前後で描き、読み込みのときに `warn!` を残す。
- 計画を区切れない（`SplitError`）のは、作りの約束が破れたときだけである。表示の対象とサーフェスの組ごとに 1 度 `error!` を残し、1 枚で描く。箱は全部の絵の手前に出る（本 spec の前と同じ見え方）。
- 層の節の写しの失敗（GPU の呼び出し）は、今の `apply_show` と同じく `Err` を返し、層の数と分け目を組み直す前のまま保つ。
- 入力の側で表示層か文字の層を借りられないときは、今の道（箱の四角だけの判定）へ進む。

### Monitoring

層を組み直したとき、`debug!` を 1 行残す（表示の対象・サーフェス・層の数・分け目）。コマごとには出さない。描き直しの量は、今ある `wintf::damage` の行が層の名前（`emo-surface`・`emo-surface-front:{番号}`）つきで出す。

## Testing Strategy

決定論的なテストだけを置く。実時間は合否に使わない（要件 8.7）。テストは Windows で走る（この環境では 1 本も走らせていない）。

重なった後の画素について: 別々の描画面どうしは Windows.UI.Composition が画面で重ねるので、重なった後の画素を直には読めない。テストだけのための公開の口は足さず、次の 3 段で確かめる。

1. **前後の決め**を、純粋な関数の答え（`BoxStack`・`layer_bounds`・`split_plan`・`seat_of`）で確かめる。
2. **層の絵**を、`areka-emo-present` の中のテスト (a) で確かめる。層ごとの計画をクレートの中の `OffscreenRenderer::render_plan` で描き、奥から順に CPU で `SOURCE_OVER` に重ねた絵を、分ける前の計画を同じ口で描いた絵と比べる（要件 4.4。拡大率 1・1 階調以内）。手前の層の絵の、決めた点 P（不透明な点・半透明な点・透明な点）の画素も読む。`offscreen.rs` と `presenter/snapshot.rs` は変えない。
3. **箱の面の位置と文字**を、`areka-emo-text` のテスト (b) で確かめる。窓の子の並びが「手前の層・箱の面・奥の層」であることと、文字の面の読み戻し（`TextSurface::read_back`）で同じ点 P に字の画素があることを見る。使うのは公開の口だけである（`ShowSurface` の指令・`box_seats`・`sync_boxes`・提示）。表示層を動かすので、このクレートの今の決まりどおり `tests/` に置く（`src/` のテストは表示層を作れず、手で作った置き場で位置の式だけを確かめる）。

(a) と (b) を合わせると、点 P の画面の画素が決まる。別々の描画面は窓の子の並びの順に `SOURCE_OVER` で重なる（wintf の今の `visual_sync_tests.rs` が、子の並びが WUC の並びになることを確かめている）ので、点 P の画素は「奥の層・文字・手前の層」をこの順に重ねたものになる。ここから次が言える。

- 要件 1.2: 手前の層が不透明な点では文字が隠れ、半透明な点では透け、透明な点では文字が見える（(a) の手前の層の画素と、(b) の文字の画素と並び）。
- 要件 4.1: 文字の面は奥の層のすぐ手前の別の描画面なので、奥の絵へ `SOURCE_OVER` で重なる（(b) の並び）。
- 要件 4.2: (a) で、箱の位置に同じ番号の `overlay` の画像を置いた面の 1 枚の絵と、「層 0・その画像・層 1」を順に重ねた絵を比べる（1 階調以内）。箱の面は画像と同じ位置にある（(b) の並び）。
- 要件 3.5: `tests/box_seat_frame_test.rs` で、文字が現れる・送られる・フェードする各コマに、窓の子の並びと絵の層の節の版が変わらず、文字の面の読み戻しだけが変わることを見る。

### Unit Tests（純粋・`areka-emo-compose`）

| 対象 | 確かめること | 要件 |
|---|---|---|
| `box_stack_tests.rs` | 番号が小さい画像は奥・大きい画像は手前、箱と画像が交互、`surface.append*` で足した行 | 1.1, 1.3, 1.4 |
| 同上 | 同じ番号の箱と画像は箱が手前、同じ番号の箱は後に書いた箱が手前、既定の行き先と同じ名前の扱いは今のまま | 2.1, 2.2, 2.4, 2.5 |
| 同上 | 番号の重なりの報告が組ごとに 1 件で、箱の名前の全部を持つ。`ElementBelowImage` が出ない | 2.3, 7.2 |
| 同上 | 前面の animation は手前・背面は奥、子のサーフェスと動く画像は行の位置 | 3.1, 3.2, 1.5 |
| 同上 | 奥を書き換える行・animation（`insert` 越しを含む）で `front_from` が進む。描けない語の画像の行と pattern定義は数えない。描けない語でサーフェスを置く行は `overlay` と同じ側に数える。報告が箱ごとに 1 件。振り分けが `mix_of` と食い違わない | 4.3, 4.5, 4.6, 4.7 |
| `box_reach_tests.rs` | 離れたまばたきは届かない、サーフェスと同じ大きさで中身が箱から離れた絵は届かない、横切る animation は届く、`sometimes` の animation も数える、描けない語で置いた子のサーフェスも数える、求めきれない部品は全体 | 1.9, 8.3 |
| `plan_layers_tests.rs` | 届きうる箱の全部が分け目を作り、届かない箱は作らない。項の順を保って区切る、分け目 2 つで 3 層、前面の層のまとめの閉じの付け替え、`base` が替えた計画では替わった絵が奥で前面のコマが手前、`SOURCE_OVER` でない項が手前へ行くなら `Err` | 3.3, 3.7, 4.2, 4.4 |
| 同上 | 箱より大きい番号の `elementN,base,サーフェス番号` の行は `base_origin` を持たず、箱より手前の層に入る。面の定義に無い animation の項は直前の項の層に入る | 1.1, 3.7 |
| 同上 | 同じ入力を繰り返しても入れ物の容量が増えない | 8.4 |

### Integration Tests（`areka-emo-present`・`areka-emo-text`・WARP）

| 対象 | 確かめること | 要件 |
|---|---|---|
| `presenter/box_layers_tests.rs` | 箱の無い面と、届きうる箱の無い面では層が 1 枚で、節と版が本 spec の前の道と同じ。合成の回数と確保の回数が増えない | 1.7, 1.8, 1.9, 8.2, 8.3 |
| 同上 | 届きうる箱のある面を表示すると、文字の有無に依らず層が分かれ、層ごとの項が `split_plan` の答えと同じ。コマが替わると、項の変わった層の節だけが変わる | 1.1, 1.7, 3.4, 3.6 |
| 同上 | animation の再生中、2 巡目から確保が 0 件で、層の数が変わらない。合成の回数は本 spec の前と同じ | 8.4, 8.7 |
| 同上 | 面を切り替えた `apply_show` の直後に、層と `box_seats` が新しい面の分け方になっている。後から当てる値を入れると 1 枚に戻り、外すと分かれる | 1.10 |
| `presenter/box_layers_hit_tests.rs` | `picture_over_box_hits` が、手前の層の不透明な点で真・透明な点で偽・奥の層だけが不透明な点で偽。コマが替わると答えも替わる。絵の当たりは、どれかの層の α が 128 以上の点で真、どの層も 128 未満の点で偽（重ねると 128 以上になる点を含む。但し書きの固定） | 5.1, 5.2, 5.4, 5.5 |
| `presenter/box_layers_tests.rs` | 拡大率とタグの倍率を変えると、全部の層に同じ配置が書かれる | 1.11 |
| `presenter/box_layers_snapshot_tests.rs` | 層を分けている面でも、読み出しの絵が本 spec の前と同じバイト列。文字を含まない | 9.1, 9.2, 9.3 |
| `shell_target_box_log_tests.rs` | 検体の読み込みで、新しい 2 種の行が出て、今の警告の行は同じ文面で出る | 2.3, 4.7, 7.3 |
| `actor_box_seat_tests.rs`（手で作った置き場） | 窓の子の並びが `[差し込み口, 箱…, 層…]` の決めた順。印の面が箱の面のすぐ手前。置き場が変わると面を作り直さずに動く。文字の状態は変わらない | 1.6, 1.12, 5.6, 7.1 |
| `presenter/box_layers_picture_tests.rs`（上の (a)） | 層の計画を順に重ねた絵が、分ける前の計画の絵と 1 階調以内。箱の位置に `overlay` の画像を置いた面の絵と、層のあいだにその画像を重ねた絵が 1 階調以内。手前の層の点 P の画素が不透明・半透明・透明 | 1.2, 4.2, 4.4 |
| `tests/box_seat_layers_test.rs`（上の (b)） | 検体の面で、窓の子の並びが「手前の層・箱の面・奥の層」で、文字の面の点 P に字の画素がある。背面のコマと番号の小さい画像は奥の層にある | 1.2, 3.2, 4.1, 4.2 |
| `tests/box_seat_frame_test.rs` | 文字だけのコマ（1 字現れる・送り・フェード・強調・台詞の頭・`\c`・時間で消える）で、窓の子の並びと絵の層の節の版が変わらず、文字の面の読み戻しだけが変わり、`wintf::damage` の行に絵の層の描き直しが無い | 3.5, 8.1, 8.7 |

### 入力と wintf

| 対象 | 確かめること | 要件 |
|---|---|---|
| `areka-input` の `shell_box_tests.rs` | 手前の絵が当たる点は `None`、当たらない点は箱。奥の箱だけが重なる点・同じ番号の箱の前後 | 5.1, 5.2, 2.2 |
| `areka-input` の `shell_box_handler_cover_tests.rs` | 隠れた選択肢は強調されず、押しても選ばれず、絵への通知になる。話していない間の扱いは今のまま。箱の字の上は今までどおり areka に届く | 5.3, 5.5, 5.7 |
| `areka-input` の `cursor_answer_tests.rs`（393 行） | 層を分けている面で、箱の四角の中の、手前の絵の当たり領域の上の点はその領域の形になり、手前の絵が当たらない点は本 spec の前と同じ形になる | 5.3 |
| `wintf` の `draw_order_tests.rs`（分類を引数で渡す） | 手動の持ち主どうしは先頭が先、節どうしは末尾が先、自動で上げた持ち主、手動と節の兄弟。同じ分類で引いた `wuc_children_order` の並びと合う | 6.1, 6.2 |
| `wintf` の今ある当たり判定のテスト・`areka-input` の今あるテスト（wintf の係を 1 回まわした世界） | 期待値を変えずに通る | 6.3, 10.6 |

### 既存のテスト（要件 10.5・10.6）

- 期待値を変えるのは、報告の期待値の 3 本だけ: `ElementBelowImage` を期待する 2 本（`boxes_tests.rs` の 729 行目付近と `boxes_nesting_tests.rs` の 167 行目付近）は「無し」へ、同じ番号に画像 3 行と箱 3 つを置く `boxes_tests.rs` の 1 本（539 行目付近）は `ElementNumberShared` 1 件へ変える（要件 2.3 が足す警告）。箱の置き場所と並びの期待値は変えない。
- 窓の子の並びのテスト（`actor_box_sync_tests.rs` 517 行目付近・`actor_box_present_tests.rs` 343 行目付近・`marker_surface_tests.rs` 137 行目付近）は、検体 `shell-balloon` に箱より手前の絵が無いので、期待値を変えない。
- `DrawPlan` を直に組むテストには欄 `base_origin: None` を足す（期待値は変えない）。

### 検体（要件 10.2）

`crates/areka-emo-text/tests/fixtures/shell-balloon-order/` に置く。1 つのサーフェスが次を全部持つ: 箱より小さい番号の画像、箱、箱より大きい番号で箱に重なる画像（不透明・半透明・透明の領域を持つ）、箱を横切る `always` の animation、`background` の付いた animation、箱から離れた animation。別のサーフェスに、箱より手前の `overlayfast` の行と、その手前の `overlay` の行、同じ番号の箱と画像、同じ番号の箱 2 つ、`base` で絵を替える animation を置く。

### 性能（要件 8.5・8.6）

実機で、検体（箱を挟み animation のコマが箱に重なる）と箱の無い検体の再生を、本 spec の前後で `areka-P0-recompose-budget` の手順で測り、`measurements.md` に数字を残す。合格の線を満たせなければ、場面と数字を同じファイルに書き、開発者の裁定を受ける。

## Performance & Scalability

- 文字だけのコマ（1 字現れる・送り・フェード・強調・台詞の頭・`\c`・時間で消える）: `apply_show` は呼ばれず、表示層は絵の層に触れない。箱の同期は `box_seats` を読み、置き場が同じなので何も書かない（確保 0・絵の層への書き込み 0）。
- 箱の無い面・届かない面: 層の組み直しは `BoxStack` の有無と分け目が空であることを見て終わる。描画面は 1 枚のまま。
- 分けている面のコマ替え: 合成の回数は今と同じ（計画は 1 本）。`split_plan` は項の数に比例する走査 1 回で、確保しない。描き直されるのは項の変わった層だけなので、1 コマの GPU の仕事は今以下になる見込み（未確認）。
- 面の切り替え: 分ける面と分けない面を行き来すると、節を写し直す（今の面の切り替えも節を写し直す）。層の実体は初回だけ作る。
- メモリ: 層 1 枚につき、窓の物理の大きさの入れ物と WUC の描画面が 1 組増える（量は未確認）。届きうる箱を持つ面を表示しているあいだは、話していなくても 2 枚以上を使う。作った層は隠して持ち続ける。

## 実機で確かめること（実装の最初のタスク）

どれも Windows でしか測れない。下の見込みで設計し、外れたときに直す所を書く。M1 か M2 が外れたら、残りのタスクへ進む前に止めて報告する。

| # | 測ること | 見込み | 外れたら直す所 | 設計の形が変わるか |
|---|---|---|---|---|
| M1 | 絵の層 2 枚と箱の面が、同じ画面の更新で替わるか（要件 3.4・1.10） | 替わる（今も絵の面と箱の面は別で、`areka-P0-shell-balloon-frame-align` が 0 フレームでそろえている） | wintf が描画面をまとめて出す時機 | **変わる**（そろわなければ、絵の描画面を分ける形を見直す） |
| M2 | 層を 1 枚足したときの GPU メモリと、分けている面の 1 コマの所要（要件 8.4・8.5）。話していない間、animation の再生中、台詞の頭と `\c` を挟んだ再生の 3 つで測る | 合格の線に収まる | 作った層を持ち続ける決め・層の数の上限 | **変わりうる**（上限を置くなら要件 1.3 の改めが要る） |
| M3 | 拡大率が 1 でないとき、分けた絵と本 spec の前の絵の差が、層の境の半透明の縁で見て分かるか（要件 1.7・4.4）。分けたままにするので、差があっても面を表示しているあいだ同じ絵として出て、台詞のたびに変わって見えることは無い | 見て分からない | 分ける条件（拡大率が 1 でないときの扱い） | 変わらない |
| M4 | 今の箱を使うシェル（「窓際のぱすたさん」ほか）で、前面のコマが文字の手前になって困る重なりがあるか | 無い | 要件 3.1 の決め（開発者の裁定） | 変わらない |
| M5 | wintf の走査の順を変えた後、areka の今の入力のテストが、wintf の係を 1 回まわした世界で、期待値を変えずに通るか（要件 6.3） | 通る | 走査の適用の範囲 | 変わらない |

## 設計ディスカッションで決めたこと（2026-12-23）

開発者が設計の議案 9 件を推奨案のとおり承認した。理由は `research.md` 12 章にある。

1. **いつ分けるか**: サーフェスの定義だけで決める。届きうる箱（`front_from` と `covered`）を 1 つでも持つサーフェスを表示しているあいだ、絵を層に分けたままにする。文字の出入りでは分け方を変えない（要件 8.1 を但し書きなしで保つ）。文字の層から表示層へ、文字のある箱を伝える口は作らない。
2. **要件 8.3 の「重ならない」**: 読み込みのときに定義から求めた届く範囲で読む。届く範囲は透明でない画素を囲む矩形で測り、コマごとには見ない。
3. **絵どうしの画素**: 分けていない面は本 spec の前と同じ画素。分けている面は拡大率 1 で 1 階調以内（要件 1.7・4.4）。拡大率が 1 でないときの縁の差は M3 で目で確かめる。
4. **`d2d-source-over`**: `overlay` と同じ重ね方の側に入れる（要件の用語も同じ）。
5. **層の数とメモリ**: 上限を置かない（要件 1.3）。作った層は対象の差し替えまで隠して持つ。M2 で測る。
6. **後から当てる値がある間**: 分けない（箱は全部の絵の手前。本 spec の前と同じ見え方）。
7. **半透明どうしが重なる点**: 層ごとに当たりを読むので、分けている面で「届く」から「通る」に変わる点がある。受け入れて `doc/compat-architecture.md` に書く（要件 5.5 の但し書き）。
8. **重ねた絵のテスト**: 公開の口は足さず、通しのテストも置かない。`areka-emo-present` の中のテスト（層の絵を重ねる）と `areka-emo-text` の中のテスト（箱の面の位置と文字）の 2 本に分ける（Testing Strategy）。
9. **最初のタスク**: 層を 2 枚に固定で分ける小さな試しで M1〜M3 を測る。M1 か M2 が外れたら、残りのタスクへ進む前に止めて報告する。

1 の決めで、設計の検証（`design-validation.md`）の気付き 5（フレームの時刻の受け渡し）と気付き 7（表示中の計画がメモに無いときの扱い）は、対象の口が無くなったので要らなくなった。

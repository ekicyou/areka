# 設計書: window-snap

## Overview

**Purpose**: 正典（ukadoc `ukadoc:list/sakura-script/surface/bang-set-alignmenttodesktop.note`）のお座り `\![set,alignmenttodesktop,osuwari,…]` と descript の `seriko.alignmenttodesktop,osuwari,…` のうち、基準の矩形（モニタの全体か作業領域と、その外側の仮の矩形）に座る分を areka で動かす。あわせて、作業領域が変わったときに `top`・`left`・`right` に吸着した窓も辺へ沿わせ直す（brief の件 1）。

**Users**: シェルの作者とゴーストの作者が、座標を計算せずに「画面のこの点に、窓のこの点を合わせる」と書く。利用者は、座ったマスコットを作者が許した向きにだけドラッグで動かす。

**Impact**: 吸着の向き `Anchor` に 6 つ目の値 `Osuwari` を足し、お座りの状態を窓の部品 `OsuwariSeat` に持つ。位置を書く道（大きさの変化・ドラッグ・`\![move]`・作業領域の変化・シェルの切り替え・並べ直し・起動）は、どれも 1 つの振り分け口 `place_anchored` を通り、お座りの窓だけをお座りの計算へ回す。お座りの読みと計算は World に触れない純粋な関数に置き、正典の数値の例をテストで固定する。

### Goals

- 正典の 13 個のオプションをすべて読み、基準の矩形に座る分を正典の式どおりに働かせる（要件 1〜7）。
- サーフェスの切り替え・DPI・表示倍率・作業領域の変化・別のモニタへのドラッグで、同じフレームの中で座り直す（要件 8）。一定の間隔で調べ直す処理は作らない。
- 座っている間の位置を記憶に書かない（要件 9）。
- 吸着の向きに値を足したとき、扱いを決めていない場所をコンパイラが見つける形にする（`Anchor` を読む判定は網羅の `match` にそろえる）。
- 作業領域の変化で 4 つの辺へ沿わせ直す（要件 11）。

### Non-Goals

- ほかのアプリの窓に座ること・座れない窓の見分け・見た目の枠・見切れの判定（`--margin=`・`--noclip`）・`--interval=` の見張り・`--zorder=` の前後の順・surfaces.txt の `point.osuwaripos` の読み（`window-snap-other-windows`）。
- surfaces.txt の `point.basepos` の読み（`surfaces-basepos`）。
- 内蔵 SAORI の `osuwari`・SSP のウインドウモード・時間をかける `\![move]`／`\![moveasync]`。
- 吸着の状態をシェルへ渡すこと・落下としがみつき・積み重なり。
- 網羅台帳への `osuwari` の新しい行（`ukadoc-catalog-refresh` の後）。

## Boundary Commitments

### This Spec Owns

- お座りのオプションと原点の書き方の読み（台本と descript の共通の読み・読めない値の記録の材料）。
- お座りの位置の純粋な計算: 基準のモニタの選び方・基準の矩形と仮の矩形・2 つの点を重ねる式・ドラッグで動かせる範囲・比率の記憶と適用。
- お座りの状態（窓の部品 `OsuwariSeat`）と、その書き手（始める・止める・座り直す・比率を消す）。
- 吸着の向き `Anchor::Osuwari` と、`Anchor` を読むすべての判定でのお座りの扱い。
- 位置を書く道の振り分け口 `place_anchored`（吸着の辺の射影とお座りの計算を分ける唯一の入口）。
- お座りの窓を記憶へ書かない門（ドラッグの終わり・組の相手の束・起動の終わりの書き込み・並べ直し）。
- 作業領域の変化で 4 つの辺とお座りの窓を沿わせ直す対象の選び方（`resnap_for_work_area_change`）。
- 基準位置の既定（足元の中央）の置き場所 `BaseposResolver`／`CanonDefaultBasepos`（`areka-runtime` から `areka-placement` へ移す）。
- 対応表 `doc/COMPAT_ARCHITECTURE.md` §8 と網羅台帳の、この spec が決めた行。

### Out of Boundary

- 相手の窓の矩形と「座れるか」を求めること（`window-snap-other-windows` が、この spec の計算へ「座る相手の矩形」として渡す）。
- `point.basepos`・`point.osuwaripos` の値の読み（それぞれ `surfaces-basepos`・`window-snap-other-windows`。この spec は計算の入力の口だけを持つ）。
- `--interval=`・`--noclip`・`--margin=`・`--zorder=` を働かせること（読んで持つだけ）。
- 窓の前後の順・最前面の扱い（変えない）。
- バルーンの位置の決まり（キャラクターの窓が動いた後は、今までどおり `follow_balloon` が付いて動かす）。
- 台本の指令の受け口（`move_cue.rs` の `(set, alignmenttodesktop|alignmentondesktop)`）と `consumer_ledger.rs`・`areka-runtime` の `lib.rs`（触らない）。

### Allowed Dependencies

- `areka-placement` の中の依存の向き: `osuwari_args`（何も引かない）← `config` ← `resolver` ← `follow`（`osuwari_geometry` ← `osuwari_seat`）← `script_alignment`・`reseed`・`reset_pos`・`seat_windows`・`scope_add`・`persist_save`・`chain_finalize`。
- `osuwari_geometry` は `resolver` の型（`PointPx`・`RectPx`・`SizePx`）・`osuwari_args` の型・`follow/work_area.rs` の `MonitorFrame` だけを引く（World・`tracing`・wintf の窓を綴らない）。
- `osuwari_seat` が引いてよい物: `Anchored`・`AnchorSource`・`enqueue_window_set_pos`・`follow_balloon`・`follow_sticky_move`・`StickyGroupLedger`（読むだけ）・`seat_display_scaling`・`DefaultPlacementBasis`（読むだけ）・`scope_scaling`・`scale_signed`・wintf の `DPI`・`WindowPos`。
- `areka-runtime` は `areka-placement` の公開の口（`place_anchored`・`resit_osuwari`・`BaseposResolver`・窓の部品 `ShownShellScale`・台本の原因で窓への書き込みが通った後に比率と前回の位置を確定する口）だけを使う。確定の口の中身は `osuwari_seat.rs` に置き、`OsuwariSeat` を書くのはそのファイルだけのままにする。逆向きの依存は作らない。
- 外部のクレートは足さない。

### Revalidation Triggers

- `place_anchored` の引数・戻り値・`PlaceCause` の値が変わる（`window-snap-other-windows` が相手の矩形を渡す口）。
- `osuwari_geometry` の入力 `SeatInput` の形（座る相手の矩形・合わせる点）が変わる（`window-snap-other-windows`・`surfaces-basepos`）。
- `BaseposResolver` の置き場所と形が変わる（`surfaces-basepos`）。
- `MonitorDpiEntry` に足した `handle`・`is_primary` の意味が変わる（`scope-currentmonitor-property` は wintf の `Monitor` を読むので影響しない）。
- 対応表 §8 の「組の相手が連れ動くきっかけ」行の例外（親が座る・座り直す）が変わる。

## Architecture

### Existing Architecture Analysis

- キャラクターの窓の位置は、大きさの変化（表情・DPI・表示倍率）・吸着の指令・シェルの切り替え・作業領域の変化のどれも `resize_window_to`（`follow/window_move.rs`）を通り、その中の射影 `project_anchor`（`follow/anchor.rs`）で辺へ映す。ドラッグは `policy_mapped_position`（`follow/drag_follow.rs`）、`\![move]` は `apply_move_directive`（`areka-runtime/src/move_cue_place.rs`）、面の `move` のずれは `follow/move_shift.rs` が同じ射影を呼ぶ。
- `Anchor` は 5 値の `Copy` の列挙で、窓に `Anchored(Anchor)` と `AnchorSource { descript, by_script }` が付く。読む判定の一部は `matches!`・`!=`・`is_free()` で書かれていて、値を足しても漏れをコンパイラが見つけない。
- 位置を書く前のべき等の書き飛ばし（`resize_window_to` の手順 4）が「何も変わっていなければ書かない」を持つ。
- 作業領域は `MonitorSnapshot`（作業領域だけ）、モニタの全体の矩形と DPI は `MonitorDpiTable` にあり、どちらも同じ `Monitor` の列から同じ順に作られる。モニタの同一性は wintf では HMONITOR（`Monitor.handle`）で、`MonitorDpiTable` には載っていない。
- descript の値は席の状態 `DefaultPlacementBasis`（`reset_pos.rs`）が持ち、シェルの作者基準 DPI も `DescriptSource::shell_author_dpi()` で引ける。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Inputs
        Script[move_cue SetAlignment]
        Descript[descript seriko alignmenttodesktop]
        Drag[on_char_drag]
        MoveDirective[apply_move_directive]
        PatternShift[move_shift]
        Resize[resize_window_to]
        WorkArea[resnap_for_work_area_change]
        Reseed[reseed replace_anchor]
        Reset[reset_window_positions]
        Seed[seed_seat_windows_state]
    end
    subgraph Pure
        Args[osuwari_args]
        Geometry[osuwari_geometry]
        Basepos[basepos]
    end
    subgraph WorldSide
        Seat[osuwari_seat]
        Dispatch[place_anchored]
    end
    Project[project_anchor]
    Script --> Args
    Descript --> Args
    Script --> Seat
    Reseed --> Seat
    Seed --> Seat
    Reset --> Seat
    Drag --> Dispatch
    MoveDirective --> Dispatch
    PatternShift --> Dispatch
    Resize --> Dispatch
    WorkArea --> Resize
    Dispatch --> Project
    Dispatch --> Seat
    Seat --> Geometry
    Seat --> Basepos
```

**Architecture Integration**:
- 選んだ形: 吸着の向きにお座りの印を足し（研究の選択肢 A）、お座りのデータは別の部品に持つ。位置を書く道は振り分け口を 1 つ通す。
- 選んだ理由: `Anchor` を読む場所を網羅の `match` にそろえれば、お座りの扱いを決めていない場所がコンパイルで止まる（開発者の方針）。「お座りはそれ自体がアラインの指定」という正典の書き方とも合う。
- 守る今の形: 物理 px・`saturating_*`・World に触れない純粋な関数と、記録を出す World の側の薄い関数・テストは兄弟の `*_tests.rs`・1 ファイル 1,000 行以下・`resize_window_to` の一本道とべき等の書き飛ばし。
- 新しい部品の理由: `osuwari_args`（台本と descript が同じ読みを通るため `areka-placement` に置く）・`osuwari_geometry`（正典の数値の例を画面なしで固定するため）・`osuwari_seat`（状態の書き手を 1 つにするため）・`basepos`（基準位置の既定を `areka-placement` と `areka-runtime` で 1 つにするため）。
- steering との整合: 1 フレーム遅らせない（座り直しは変化を受けた同じ呼び出しの中で書く）・見張りの間隔を持たない・ログの無い縮退の道を作らない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 実行系 | Rust 2024・bevy_ecs 0.20 | 部品 `OsuwariSeat`・`&mut World` の書き手 | 新しい依存なし |
| 窓と画面 | wintf（`WindowPos`・`DPI`・`Monitor`） | 窓の位置と大きさ・モニタの HMONITOR と主モニタの印 | `MonitorDpiEntry` に 2 つの欄を足すだけ |
| 倍率 | 表示層の `EmoPresenter::applied_ratio`（実際に絵に掛かった k）・着地の前だけ `scope_scaling` | `--x=`／`--y=` を物理 px へ写す拡大率 k | `\![move]` と同じ真実源。`areka-runtime` が窓の部品 `ShownShellScale` へ押し込む |
| 記録 | tracing | 読めないオプション・相手を探していないこと・モニタの置き換え・組の子 | `.kiro/steering/logging.md` の形 |

## File Structure Plan

### Directory Structure

```
crates/areka-placement/src/
├── osuwari_args.rs                 # 新: お座りのオプションと原点の書き方の読み（純粋・記録なし）
├── osuwari_args_tests.rs           # 新: 13 個のオプション・原点・既定値・読めない値の記録の材料
├── basepos.rs                      # 新: BaseposResolver と CanonDefaultBasepos（areka-runtime から移す）
├── script_alignment_osuwari_tests.rs  # 新: 台本でお座りを始める・止める・default・組の子
├── follow/
│   ├── osuwari_geometry.rs         # 新: 基準のモニタ・基準の矩形・位置の式・範囲・比率（純粋）
│   └── osuwari_seat.rs             # 新: OsuwariSeat・place_anchored・始める・止める・座り直す（World の側）
├── follow_osuwari_geometry_tests.rs   # 新: 正典の数値の例（要件 5.5・13.2）と境界
├── follow_osuwari_seat_tests.rs       # 新: 振り分け・座り直し・組の子・記録
├── follow_osuwari_drag_tests.rs       # 新: ドラッグの範囲・比率・カーソルのモニタ・記憶に書かない
└── persist_osuwari_tests.rs           # 新: 起動の座り方・記憶の門・並べ直し
crates/areka-runtime/src/
├── frame_work_area_resnap_osuwari_tests.rs  # 新: 4 つの辺とお座りの窓の沿わせ直し
└── move_cue_place_osuwari_tests.rs          # 新: \![move] の動かせない向き・比率
```

テストの置き方は `follow/` の今の決まり（`follow.rs` が `#[path = "follow_<名前>_tests.rs"]` で宣言する）に合わせる。`areka-runtime` の 2 本は、`frame.rs` と `lib.rs` を触らないため、`frame/work_area_sync.rs` と `move_cue_place.rs` の中で `#[cfg(test)] #[path = "…"] mod …;` として宣言する。

### Modified Files

`areka-placement`:
- `src/lib.rs` — `pub mod osuwari_args;`・`pub mod basepos;` の宣言だけ。
- `src/follow.rs` — `mod osuwari_geometry;`・`mod osuwari_seat;` と公開の再輸出（`OsuwariSeat`・`place_anchored`・`PlaceCause`・`resit_osuwari`・`begin_descript_osuwari`）、テストの宣言。
- `src/resolver.rs` — `Anchor::Osuwari` を足す。`from_alignment`・`is_free`・`joins_chain`・`x_effective`・`y_effective` を網羅の `match` に書き直す。`resolve_placement_in` の `Osuwari` の腕は主モニタの作業領域の左上を仮の位置にする（座る位置は起動の座り方が決める）。
- `src/config.rs` — `Alignment::Osuwari(String)` を足す（値の最初の項目が `osuwari` のとき。書かれたままの値を持つ）。
- `src/script_alignment.rs` — `AlignmentWord::Osuwari { spec, notes }` を足し、`parse_alignment_word` が `osuwari` の後ろの引数を `osuwari_args` で読む。`apply_script_alignment` はお座りの始め・止め・`default` を `osuwari_seat` の書き手へ渡す。
- `src/reseed.rs` — `replace_anchor`: 台本のお座りはシェルの切り替えで止める。新しい descript が `osuwari` ならそのオプションで始める。
- `src/reset_pos.rs` — お座りの窓は並べ直しの位置へ書かず、比率を消して座り直す。記憶へ書かない。
- `src/seat_windows.rs` — `seed_seat_windows_state` の最後で `begin_descript_osuwari(world, seat)` を呼ぶ。
- `src/scope_add.rs` — 後から足した窓にも `begin_descript_osuwari` を当てる。
- `src/persist.rs` — `char_pos_to_origin_x`・`char_pos_from_origin_x`・`project_restore_parts` の `Osuwari` の腕（記憶の位置を寄せずに仮の位置として運ぶ）。
- `src/persist_save.rs` — 記憶の門を `persist_entries`（キャラクターの窓の位置を記憶へ送る唯一の口）に 1 か所だけ置く。渡された束から、`Anchored` が `Osuwari` の窓のスコープの位置の鍵を落とす（落とした鍵は記録に残す）。ドラッグの終わり・組の相手の束・起動の終わりの書き込み・後から足した窓（`scope_add.rs`）・並べ直しは、どれもこの口を通るので個別の門を持たない。
- `src/chain_finalize.rs` — `boot_default_decision` に `Anchor::Osuwari => Keep(KeepReason::Osuwari)`、`KeepReason::Osuwari` を足す。
- `src/follow/anchor.rs` — `project_anchor` の網羅の腕 `Anchor::Osuwari => raw`（お座りは `place_anchored` が先に分ける）。
- `src/follow/window_move.rs` — `resize_window_to` の「射影＋遷移の守り」（手順 3 の 2 文）と「バルーンの随伴」（手順 6）を、`osuwari_seat` の 2 つの関数の呼び出しに置き換える。行は増やさない（920 行のまま以下）。
- `src/follow/drag_follow.rs` — `policy_mapped_position` を `place_anchored`（`PlaceCause::Drag`）へ。`on_char_drag_end` はお座りの窓の位置を記憶へ書かない。
- `src/follow/sticky_follow.rs` — `partner_target` と `wintf_moves_window` を網羅の `match` に。子のドラッグで付いて動くお座りの親は、`place_anchored(.., PlaceCause::Drag)` と同じ範囲の寄せと比率の覚え直しを通す。
- `src/follow/move_shift.rs` — 面の `move` のずれの射影を `place_anchored`（`PlaceCause::Pattern`）へ。
- `src/follow/work_area.rs` — `MonitorDpiEntry` に `handle: isize`・`is_primary: bool` を足し、`same_monitors` の比べる成分に入れる。`MonitorFrame` と `monitor_frames(&MonitorSnapshot, &MonitorDpiTable)` を足す。
- `src/follow/work_area_clamp.rs` — `clamp_grown_free_default` の `anchor != Anchor::Free` を網羅の `match` に。
- `src/dpi_sync_tests.rs`・`src/follow_work_area_tests.rs` — `MonitorDpiEntry` の欄を足す。

`areka-runtime`:
- `src/frame/work_area_sync.rs` — `resnap_for_work_area_change` の対象の選び方を網羅の `match` にする（4 つの辺は前後の射影を比べる・`Free` は飛ばす・`Osuwari` はいつも対象）。
- `src/frame_work_area_resnap_tests.rs` — `a_top_anchored_char_window_is_left_alone_while_a_bottom_anchored_one_moves` を、上端の窓も新しい上端へ沿うことを固定するテストへ書き直す。
- `src/move_cue_place.rs` — 移動先の射影を `place_anchored`（`PlaceCause::Script`）へ。
- `src/move_cue_geometry.rs` — `BaseposResolver`・`CanonDefaultBasepos` を `areka_placement::basepos` からの再輸出に替える（呼び手は変えない）。
- `src/frame/move_base_wait.rs` — 大きさの着地で、表示層の `applied_ratio` をキャラクターの窓の `ShownShellScale` へ押し込む（値が変わったときだけ書く）。`drain_resnap.rs` の行は増やさない。
- `src/frame/drain_resnap.rs` — `Landed::reusing`（`ShownShellScale` を押し込む）を `seat_windows` の早期の戻りより前へ 1 行上げる。行は増やさない（910 行のまま）。
- `src/frame/switch.rs` — シェルの切り替えで、組の台帳の差し替え `replace_sticky_descript` を `apply_shell_descript` より前に置く（お座りの親子の判定が新しい組を読むため）。
- `src/move_cue.rs` — 説明のコメントだけを改める（受け口の処理は変えない）。
- `src/frame_display_scaling_overlap_test_support.rs`・`src/frame_text_scale_tests.rs` — `MonitorDpiEntry` の欄を足す。
- `src/frame_balloon_offset_follow_tests.rs` — 吸着の向きの一覧 `ANCHORS` と網羅の `match` に `Osuwari` を足し、バルーンの追従の表にお座りの行を足す。

文書:
- `doc/COMPAT_ARCHITECTURE.md` §8 — 要件 12.1 の行を足し、144 行目と 146 行目を改める。
- `doc/ukadoc-coverage/ledger/assets.toml` — `seriko.alignmenttodesktop` の 8 行（要件 11.3）。
- `doc/ukadoc-coverage/ledger/sakura-script.toml` — `\![set,alignmenttodesktop,方向]`・`\![set,alignmentondesktop,方向]` の説明（要件 12.2）。

触らない: `areka-runtime` の `lib.rs`・`consumer_ledger.rs`・`frame.rs`・`frame/dpi.rs`・`frame/rescale.rs`、`areka-session` の `ghost_session.rs`・`boot_seam.rs`、`crates/areka/src/menu/`。

## System Flows

### 座る位置の決まり方（1 回の計算）

```mermaid
flowchart TB
    Start[place_anchored Osuwari] --> Child{sticky 組の子}
    Child -- yes --> KeepPos[動かさない 1 回だけ記録]
    Child -- no --> Monitor[基準のモニタを選ぶ]
    Monitor --> Frame[area で作業領域か全体 side で仮の矩形]
    Frame --> Default[2 つの点を重ねる式 プラス ずれ]
    Default --> Cause{原因}
    Cause -- Resit --> Ratio[比率のある向きは比率の位置]
    Cause -- Drag or Script --> Moved[動かせる向きは範囲へ収める 動かせない向きは座る位置]
    Moved --> Remember[動いていれば動かせる向きの比率を覚える]
    Cause -- Pattern --> MovedNoRemember[範囲へ収める 比率は覚えない]
    Ratio --> Write[位置を返す]
    Remember --> Write
    MovedNoRemember --> Write
```

- 基準のモニタは `OsuwariSeat.monitor` に控える。ドラッグ中だけカーソルの点でモニタを選び直し、控えを書き換える（要件 6.3・6.10・8.4）。控えたモニタが無くなっていれば主モニタに替え、記録を 1 行残す（要件 6.11）。
- 遷移の守り（`apply_visibility_guard`）と `clamp_grown_free_default` はお座りの窓に当てない（要件 6.8）。

### 座り直しの契機

```mermaid
sequenceDiagram
    participant Src as 変化の元
    participant RW as resize_window_to
    participant PA as place_anchored
    participant OS as osuwari_seat
    participant Partner as follow_sticky_move
    Src->>RW: 新しい大きさ と 経路
    RW->>PA: anchor raw size Resit
    PA->>OS: お座りなら座る位置を求める
    OS-->>PA: 位置
    PA-->>RW: 位置 と 守りの要否
    RW->>RW: べき等の書き飛ばし と 書き込み
    RW->>OS: follow_after_resize
    OS->>OS: follow_balloon
    OS->>Partner: お座りの親なら組の子を同じ量だけ
```

変化の元: 表情の切り替え（`drain_resnap.rs` → `resize_window_to`）・DPI と表示倍率（`rescale.rs` → `dpi.rs` → `resize_window_to`）・作業領域とモニタの構成（`work_area_sync.rs` → `reproject_char_window_at_current_size` → `resize_window_to`）・吸着の指令とシェルの切り替え（`script_alignment.rs`・`reseed.rs` → `resize_window_to`）・並べ直し（`reset_pos.rs` → `resit_osuwari`）。どれも変化を受けた同じ呼び出しの中で書く。

### お座りの状態の移り変わり

```mermaid
stateDiagram-v2
    [*] --> NotSitting
    NotSitting --> SittingScript: 台本 osuwari
    NotSitting --> SittingDescript: 起動 または シェル切替で descript osuwari
    SittingScript --> SittingScript: 台本 osuwari 指定し直し 比率を消す
    SittingDescript --> SittingScript: 台本 osuwari
    SittingScript --> NotSitting: 台本 top bottom left right free
    SittingDescript --> NotSitting: 台本 top bottom left right free
    SittingScript --> SittingDescript: 台本 default かつ descript osuwari
    SittingScript --> NotSitting: 台本 default かつ descript が辺か free
    SittingScript --> SittingDescript: シェル切替で新しい descript osuwari
    SittingScript --> NotSitting: シェル切替で新しい descript が辺か free
    SittingDescript --> SittingDescript: シェル切替 新しいオプションで始め直す
    SittingScript --> [*]: ゴースト終了
    SittingDescript --> [*]: ゴースト終了
```

`SittingScript` と `SittingDescript` の違いは `AnchorSource.by_script` だけで、状態の部品は同じ `OsuwariSeat` を使う。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.2 | 台本で始める・別名 | OsuwariArgs, ScriptAlignment, OsuwariSeat | `parse_alignment_word`・`begin_osuwari` | 状態 |
| 1.3 | オプションなしは既定 | OsuwariArgs, OsuwariGeometry | `OsuwariSpec::default` | 1 回の計算 |
| 1.4 | ほかの向きで止める | ScriptAlignment, OsuwariSeat | `end_osuwari` | 状態 |
| 1.5 | default で descript へ | ScriptAlignment, OsuwariSeat | `descript_osuwari_spec`・`begin_osuwari` | 状態 |
| 1.6 | 指定し直しは引き継がない | ScriptAlignment, OsuwariSeat | `begin_osuwari`（新しい部品で置き換える） | 状態 |
| 1.7 | シェルの切り替えで台本のお座りを止める | Reseed, OsuwariSeat | `replace_anchor` | 状態 |
| 1.8 | 止める契機まで保つ | OsuwariSeat | 部品の寿命＝窓の寿命 | 状態 |
| 1.9 | `\0`・`\1` を別に | OsuwariSeat | 窓ごとの部品 | — |
| 2.1, 2.2 | descript の値と 4 段の優先 | Config, OsuwariArgs | `Alignment::Osuwari`・`parse_descript_osuwari` | — |
| 2.3 | 起動とシェルの切り替えで座る | SeatWindows, Reseed, OsuwariSeat | `begin_descript_osuwari`・`replace_anchor` | 状態 |
| 2.4 | 読めないオプションの警告 | OsuwariArgs, OsuwariSeat | `OsuwariNote`・`log_osuwari_notes` | — |
| 2.5 | `osuwari` を警告なしで受ける | Config, Resolver | `Alignment::Osuwari` | — |
| 3.1 | 13 個の読み | OsuwariArgs | `parse_osuwari_tokens` | — |
| 3.2 | 省略は正典の既定 | OsuwariArgs | `OsuwariSpec::default` | — |
| 3.3 | 偽の値は指定なし | OsuwariArgs | `parse_flag` | — |
| 3.4 | 間隔の下限 10 | OsuwariArgs | `interval_ms` | — |
| 3.5 | `--margin=` の 4 値 | OsuwariArgs | `Margin` | — |
| 3.6 | 知らない名前・読めない値の警告 | OsuwariArgs, OsuwariSeat | `OsuwariNote` | — |
| 3.7 | 4 つは読んで持つだけ | OsuwariArgs, OsuwariGeometry | `OsuwariSpec` の欄（計算は読まない） | — |
| 3.8 | 大小文字・後勝ち | OsuwariArgs | `parse_osuwari_tokens` | — |
| 4.1, 4.2, 4.3, 4.4 | `--origin=` の書き方 | OsuwariArgs | `parse_origin` | — |
| 4.5, 4.6 | `--target-origin=` と省略時 | OsuwariArgs, OsuwariGeometry | `parse_target_origin`・`resolved_target_origin` | — |
| 4.7 | 読めない書き方の警告 | OsuwariArgs | `OsuwariNote` | — |
| 5.1 | 位置の式 | OsuwariGeometry | `default_position` | 1 回の計算 |
| 5.2 | 窓の全体で測る | OsuwariGeometry | `WindowPoints`・`size` | — |
| 5.3, 5.4 | 足元の中央 | Basepos, OsuwariSeat | `CanonDefaultBasepos`・`window_points` | — |
| 5.5 | 正典の数値の例 | OsuwariGeometry | `seat_position` | テスト |
| 6.1, 6.2 | `--area=` | OsuwariGeometry, WorkArea | `MonitorFrame`・`base_rect` | 1 回の計算 |
| 6.3 | ドラッグ中はカーソルのモニタ | OsuwariSeat, DragFollow | `PlaceCause::Drag { cursor }` | 1 回の計算 |
| 6.4, 6.5 | `--side=` と仮の矩形 | OsuwariGeometry | `side_rect` | 1 回の計算 |
| 6.6, 6.7 | `--target=` と相手なしの記録 | OsuwariSeat | `begin_osuwari`（`osuwari_no_target_search`） | — |
| 6.8 | はみ出しの判定と遷移の守りを当てない | OsuwariSeat, WindowMove | `ResizePlan.guard` | 座り直し |
| 6.9 | 前後の順を変えない | OsuwariSeat | 前後の順の書き手を呼ばない | — |
| 6.10 | 基準のモニタを控える | OsuwariSeat, OsuwariGeometry | `OsuwariSeat.monitor`・`MonitorChoice` | 1 回の計算 |
| 6.11 | モニタが無くなれば主モニタ | OsuwariGeometry, OsuwariSeat | `MonitorKey`・`MonitorPick` | 1 回の計算 |
| 7.1, 7.2, 7.3 | 動かせる範囲と動かせない向き | OsuwariGeometry, DragFollow | `moved_axis` | 1 回の計算 |
| 7.4, 7.5, 7.6 | 比率を覚えて使う | OsuwariGeometry, OsuwariSeat | `AxisRatio`・`ratio_axis` | 1 回の計算 |
| 7.7 | 指定し直しで比率を消す | OsuwariSeat | `begin_osuwari` | 状態 |
| 7.8 | 範囲が 0 以下 | OsuwariGeometry | `moved_axis`・`ratio_axis` | — |
| 7.9 | 動かせない向きへの `\![move]` | MoveCuePlace, OsuwariSeat | `PlaceCause::Script` | 1 回の計算 |
| 7.10 | シェル位置初期化 | ResetPos, OsuwariSeat | `resit_osuwari(clear_ratio = true)` | — |
| 8.1, 8.2 | 大きさの変化で座り直す | WindowMove, OsuwariSeat | `plan_resize_position` | 座り直し |
| 8.3 | 基準の矩形の変化 | WorkAreaSync, OsuwariSeat | `resnap_for_work_area_change` | 座り直し |
| 8.4 | 別のモニタで離す | DragFollow, OsuwariSeat | `PlaceCause::Drag` | 1 回の計算 |
| 8.5 | 変わらなければ動かさない | WindowMove | 手順 4 のべき等の書き飛ばし | 座り直し |
| 8.6 | 間隔で調べ直さない | OsuwariSeat | 変化を受けたときだけ呼ばれる | 座り直し |
| 8.7 | バルーンが付いて動く | OsuwariSeat, WindowMove | `follow_after_resize` | 座り直し |
| 9.1 | 記憶に書かない | PersistSave | `persist_entries` の 1 か所の門 | — |
| 9.2 | 前の記憶を残す | PersistSave, ResetPos | 書かない・消さない | — |
| 9.3 | 次の起動で descript がお座り | Persist, SeatWindows, OsuwariSeat | `project_restore_parts`・`begin_descript_osuwari` | — |
| 9.4 | 台本のお座りは引き継がない | OsuwariSeat | 部品を保存しない | — |
| 9.5 | 起動の基準のモニタ | Persist, OsuwariSeat | 仮の位置のモニタ・主モニタ | — |
| 10.1 | 組の子には当てない | ScriptAlignment, OsuwariSeat | `is_sticky_child` | 1 回の計算 |
| 10.2 | 親が座ると子も動く | OsuwariSeat, StickyFollow | `follow_after_resize` → `follow_sticky_move` | 座り直し |
| 10.3 | 隠れた窓も同じ道 | OsuwariSeat | 同じ `resize_window_to` | — |
| 11.1, 11.2 | 4 つの辺で沿わせ直す | WorkAreaSync | `resnap_for_work_area_change` | 座り直し |
| 11.3 | 網羅台帳の 8 行 | Docs | `assets.toml` | — |
| 12.1 | 対応表 §8 | Docs | `doc/COMPAT_ARCHITECTURE.md` | — |
| 12.2 | `sakura-script.toml` の説明 | Docs | 2 行 | — |
| 12.3 | 新しい行を足さない | Docs | — | — |
| 13.1 | 画面なしで同じ結果 | OsuwariGeometry | `seat_position` | テスト |
| 13.2 | 正典の数値の例をテストで固定 | OsuwariGeometry | `follow_osuwari_geometry_tests.rs` | テスト |
| 13.3 | ずれに拡大率・厚さと余裕は掛けない | OsuwariSeat, OsuwariGeometry | `shell_ratio`・`SIDE_THICKNESS_PX` | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| OsuwariArgs（`osuwari_args.rs`） | placement・純粋 | オプションと原点の読み | 1.3, 2.1, 2.4, 3.1〜3.8, 4.1〜4.7 | なし | Service |
| OsuwariGeometry（`follow/osuwari_geometry.rs`） | placement・純粋 | 基準の矩形・式・範囲・比率 | 1.3, 5.1, 5.2, 5.5, 6.1〜6.5, 6.10, 6.11, 7.1〜7.8, 13.1〜13.3 | OsuwariArgs (P0), WorkArea (P0) | Service |
| Basepos（`basepos.rs`） | placement・純粋 | 足元の中央の既定 | 5.3, 5.4 | wintf `SizeI` (P2) | Service |
| OsuwariSeat（`follow/osuwari_seat.rs`） | placement・World | 状態・振り分け・始め止め・座り直し・記録 | 1.1〜1.9, 2.3, 2.4, 6.3, 6.6〜6.11, 7.4, 7.7, 7.9, 7.10, 8.1〜8.7, 9.3〜9.5, 10.1〜10.3, 13.3 | OsuwariGeometry (P0), Anchored (P0), StickyGroupLedger (P1), DefaultPlacementBasis (P1) | Service, State |
| Anchor 拡張（`resolver.rs`・`config.rs`） | placement | `Osuwari` の値と網羅の判定 | 2.1, 2.2, 2.5, 9.3 | — | State |
| ScriptAlignment（`script_alignment.rs`） | placement | 台本の語の読みと当て方 | 1.1〜1.6, 10.1 | OsuwariArgs (P0), OsuwariSeat (P0) | Service |
| Reseed（`reseed.rs`） | placement | シェルの切り替え | 1.7, 2.3 | OsuwariSeat (P0) | — |
| 記憶の門（`persist_save.rs` の `persist_entries`）と起動の仮の位置（`persist.rs`・`reset_pos.rs`） | placement | お座りの窓を記憶へ書かない・起動の仮の位置 | 7.10, 9.1〜9.5 | OsuwariSeat (P1) | — |
| WindowMove（`window_move.rs`） | placement | 大きさの変化の一本道（行を増やさない置き換え） | 6.8, 8.1, 8.2, 8.5, 8.7 | OsuwariSeat (P0) | — |
| WorkAreaSync（`frame/work_area_sync.rs`） | runtime | 作業領域・モニタの変化の対象の選び方 | 8.3, 11.1, 11.2 | `place_anchored` 経由の `resize_window_to` (P0) | — |
| MoveCuePlace（`move_cue_place.rs`） | runtime | `\![move]` の移動先の振り分け | 7.4, 7.9 | `place_anchored` (P0) | — |
| Docs | 文書 | 対応表と網羅台帳 | 11.3, 12.1〜12.3 | — | — |

### placement・純粋

#### OsuwariArgs

| Field | Detail |
|-------|--------|
| Intent | 台本の引数と descript の値から `OsuwariSpec` と読めなかった項目の一覧を作る |
| Requirements | 1.3, 2.1, 2.4, 3.1, 3.2, 3.3, 3.4, 3.5, 3.6, 3.7, 3.8, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7 |

**Responsibilities & Constraints**
- 記録を出さない。読めなかった項目は `OsuwariNote` として値で返し、スコープを知る受け口が `warn!` を出す（`move_cue_args.rs` の `MoveNote` と同じ形）。
- 台本の引数は、さくらスクリプトの読み手がすでに区切った 1 つずつの値を受ける（引用符の中のカンマはそこで保たれる。ここで再びカンマで区切らない）。descript の値は最初のカンマ区切りの項目（`osuwari`）の後ろを、カンマで区切って同じ読みへ渡す。
- 省略した項目は前回の値でなく正典の既定（要件 3.2）。同じ名前が 2 回あれば後の値（要件 3.8）。名前の大小文字は区別しない。

**Contracts**: Service [x]

##### Service Interface
```rust
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsuwariSpec {
    pub target: OsuwariTarget,
    pub origin: Origin,
    pub target_origin: Option<TargetOrigin>, // None は --origin= と同じ側（要件 4.6）
    pub x: i32,                              // 作者基準の px（要件 13.3）
    pub y: i32,
    pub interval_ms: u32,                    // 10 未満は 10（要件 3.4）
    pub xmove: bool,
    pub ymove: bool,
    pub noclip: bool,
    pub area: OsuwariArea,
    pub side: OsuwariSide,
    pub margin: Margin,                      // 左・上・右・下（物理 px）
    pub zorder: OsuwariZOrder,
}
impl Default for OsuwariSpec { /* active・osuwari・None・0・0・100・false×3・WorkArea・Center・0×4・Front */ }

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OsuwariTarget { Active, Fix, Title(String), Handle(i64) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginX { Left, Right, Center, Base, Osuwari }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OriginY { Top, Bottom, Center, Base, Osuwari }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Origin { pub x: OriginX, pub y: OriginY }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetX { Left, Right, Center }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetY { Top, Bottom, Center }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TargetOrigin { pub x: TargetX, pub y: TargetY }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariArea { WorkArea, Desktop }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariSide { Center, Top, Left, Right, Bottom }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Margin { pub left: i32, pub top: i32, pub right: i32, pub bottom: i32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariZOrder { Front, Back }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OsuwariNote { pub option: String, pub value: String, pub reason: OsuwariNoteReason }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OsuwariNoteReason { UnknownOption, UnreadableValue }

pub fn parse_osuwari_tokens<S: AsRef<str>>(tokens: &[S]) -> (OsuwariSpec, Vec<OsuwariNote>);
pub fn parse_descript_osuwari(raw: &str) -> (OsuwariSpec, Vec<OsuwariNote>);
/// `--target-origin=` を省略したときの点（要件 4.6）。網羅の match で書く。
pub fn resolved_target_origin(spec: &OsuwariSpec) -> TargetOrigin;
```
- 原点の読み（要件 4.1〜4.4）: `左右.上下`・`tl`/`tr`/`bl`/`br`・1 語の `base`/`osuwari` は両軸・ほかの 1 語は X 軸だけで Y は `top`（X 軸の語でなければ読めない書き方）。`--target-origin=` は `left`・`right`・`top`・`bottom`・`center` だけ（要件 4.5）。読めない書き方は既定の点のままにし、`OsuwariNote` を 1 件返す（要件 4.7）。
- 値を持たない 3 つ（`--xmove`・`--ymove`・`--noclip`）は、`--名前` と、`--名前=true|false|1|0`（大小文字を問わない）を受ける。偽の値は指定なし（要件 3.3）。ほかの値は読めない値。
- `--margin=` は空白か `_` で区切った 4 つの整数（要件 3.5）。4 つそろわなければ読めない値。
- Preconditions: なし（どんな文字列も受ける）。Postconditions: `OsuwariSpec` は常に正典の値の範囲（`interval_ms >= 10`）。Invariants: 記録を出さない・panic しない。

#### OsuwariGeometry

| Field | Detail |
|-------|--------|
| Intent | 基準のモニタと座る相手の矩形と合わせる点から、窓の左上を求める（World に触れない） |
| Requirements | 1.3, 5.1, 5.2, 5.5, 6.1, 6.2, 6.4, 6.5, 6.10, 6.11, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.8, 13.1, 13.2, 13.3 |

**Responsibilities & Constraints**
- 入力はモニタの枠の列・基準のモニタの選び方・窓の大きさ・合わせる 2 つの点・オプション・物理 px のずれ・覚えた比率・計算の原因だけ（要件 13.1）。`saturating_*` で panic しない。
- 仮の矩形の厚さ 100 は物理 px の定数 `SIDE_THICKNESS_PX`（要件 13.3）。
- 半分の位置は整数の割り算で切り捨てる（`move_cue_geometry.rs` と同じ）。
- 座る相手の矩形を引数で受ける関数（`default_position`・`moved_axis`・`ratio_axis`）を公開し、`window-snap-other-windows` が相手の窓の矩形を渡せる形にする。

**Dependencies**
- Inbound: OsuwariSeat — 計算の呼び手 (P0)
- Outbound: OsuwariArgs の型 (P0)・`follow/work_area.rs` の `MonitorFrame` (P0)

**Contracts**: Service [x]

##### Service Interface
```rust
pub const SIDE_THICKNESS_PX: i32 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorId(pub isize); // HMONITOR

/// 基準のモニタの控え。HMONITOR は表示の構成の変化で作り直されることがあるので、矩形と組で持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MonitorKey { pub id: MonitorId, pub bounds: RectPx }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorChoice { Kept { key: MonitorKey, center: PointPx }, At(PointPx) }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MonitorPick { SameHandle, SameBounds, ContainsCenter, PointInside, Primary }

/// 動かせる範囲の中の比率（offset ÷ range・0 ≤ offset ≤ range・range > 0）。小数を使わず整数の組で持つ。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AxisRatio { pub offset: i32, pub range: i32 }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AxisRatios { pub x: Option<AxisRatio>, pub y: Option<AxisRatio> }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPoints { pub base: PointPx, pub osuwari: PointPx } // 窓の左上からのずれ

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatCause {
    Resit,
    Moved { raw: PointPx, remember: bool }, // Drag・Script は remember=true、Pattern は false
}

pub struct SeatInput<'a> {
    pub frames: &'a [MonitorFrame],
    pub monitor: MonitorChoice,
    pub size: SizePx,
    pub points: WindowPoints,
    pub spec: &'a OsuwariSpec,
    pub offset_px: PointPx,          // scale_signed(spec.x, k)・scale_signed(spec.y, k)
    pub ratio: AxisRatios,
    pub last_placed: Option<PointPx>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatOutcome {
    pub position: PointPx,
    pub monitor: MonitorKey,
    pub pick: MonitorPick,
    pub target: RectPx,              // 座った相手の矩形（記録用）
    pub ratio: AxisRatios,           // 計算の後の比率（覚え直した分を含む）
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatRefusal { NoMonitor, NonPositiveSize }

pub fn pick_monitor(frames: &[MonitorFrame], choice: MonitorChoice) -> Option<(MonitorFrame, MonitorPick)>;
pub fn base_rect(frame: &MonitorFrame, area: OsuwariArea) -> RectPx;
pub fn side_rect(base: RectPx, side: OsuwariSide) -> RectPx;
pub fn default_position(target: RectPx, size: SizePx, points: WindowPoints, spec: &OsuwariSpec, offset_px: PointPx) -> PointPx;
/// 動かした窓の 1 軸: 範囲 > 0 なら [lo, hi − 長さ] へ収める。範囲 ≤ 0 なら覚えた比率があれば lo、無ければ既定の位置。
pub fn moved_axis(raw: i32, lo: i32, hi: i32, len: i32, default: i32, remembered: Option<AxisRatio>) -> i32;
/// 覚えた比率の 1 軸: 範囲 > 0 なら lo + round(offset × 新しい範囲 ÷ range)、範囲 ≤ 0 なら lo。
pub fn ratio_axis(lo: i32, hi: i32, len: i32, ratio: AxisRatio) -> i32;
pub fn ratio_of(pos: i32, lo: i32, hi: i32, len: i32) -> Option<AxisRatio>; // 範囲 ≤ 0 は None（要件 7.8）
pub fn seat_position(input: &SeatInput<'_>, cause: SeatCause) -> Result<SeatOutcome, SeatRefusal>;
```
- 基準のモニタ（要件 6.10・6.11）: `Kept { key, center }` は、同じ HMONITOR の枠（`SameHandle`）→ 無ければ `key.bounds` と同じ矩形の枠（`SameBounds`・HMONITOR が作り直された場合）→ 無ければ窓の今の中心 `center` が入る枠（`ContainsCenter`）→ どれにも入らなければ主モニタ（`Primary`）の順で選ぶ。`At(点)` は点を含むモニタ（`PointInside`・半開区間・`monitor_containing` と同じ規則）、無ければ主モニタ（`Primary`）。主モニタの印が無い列は最初の枠。列が空なら `NoMonitor`。`SameHandle`・`SameBounds`・`PointInside` 以外で選んだときは、呼び手が `osuwari_monitor_replaced` に段の名前を載せて残す。
- 基準の矩形（要件 6.1・6.2・6.4・6.5）: `WorkArea` は作業領域、`Desktop` はモニタの全体。`side_rect` は `Center` で基準そのもの、`Bottom` で `{left, bottom, right, bottom + 100}`、`Top` で `{left, top − 100, right, top}`、`Left` で `{left − 100, top, left, bottom}`、`Right` で `{right, top, right + 100, bottom}`。
- 位置の式（要件 5.1）: 軸ごとに `相手の点 − 窓の点 + ずれ`。窓の点は `Left`/`Top`＝0・`Right`＝幅・`Bottom`＝高さ・`Center`＝半分・`Base`＝`points.base`・`Osuwari`＝`points.osuwari`。相手の点は `resolved_target_origin` の側。
- 比率（要件 7.4〜7.6・7.8）: `Resit` は比率のある向きを `ratio_axis`、無い向きを `default_position` にする。`Moved` は動かせる向き（`xmove`・`ymove`）を `moved_axis`、動かせない向きを座る位置にする（要件 7.3・7.9）。`remember` が真で、結果が `last_placed` と違えば、動かせる向きすべての比率を `ratio_of` で覚え直す。
- Postconditions: 同じ入力から同じ出力（要件 13.1）。`--interval=`・`--noclip`・`--margin=`・`--zorder=` を読まない（要件 3.7）。

#### Basepos

| Field | Detail |
|-------|--------|
| Intent | 窓の大きさから足元の中央（x＝幅 ÷ 2・y＝高さ）を返す既定と、その差し替えの型 |
| Requirements | 5.3, 5.4 |

**Responsibilities & Constraints**
- `areka-runtime/src/move_cue_geometry.rs` の `BaseposResolver`・`CanonDefaultBasepos` をそのまま移し、`move_cue_geometry.rs` は再輸出だけにする（`\![move]` の呼び手と `surfaces-basepos` の差し替えの前提を変えない）。
- お座りの点（`WindowPoints.osuwari`）は、`window-snap-other-windows` の着地まで `base` と同じ点にする（要件 5.4）。

**Contracts**: Service [x]
```rust
pub trait BaseposResolver { fn basepos(&self, window_size: SizeI) -> PointPx; }
pub struct CanonDefaultBasepos;
```

### placement・World の側

#### OsuwariSeat

| Field | Detail |
|-------|--------|
| Intent | お座りの状態を持ち、位置を書く道の振り分けと、始め・止め・座り直しと記録を受け持つ |
| Requirements | 1.1〜1.9, 2.3, 2.4, 6.3, 6.6, 6.7, 6.8, 6.9, 6.10, 6.11, 7.4, 7.7, 7.9, 7.10, 8.1〜8.7, 9.3, 9.4, 9.5, 10.1, 10.2, 10.3, 13.3 |

**Responsibilities & Constraints**
- 部品 `OsuwariSeat` の書き手はこのファイルだけ。不変条件: 窓の `Anchored.0 == Anchor::Osuwari` のとき、かつそのときだけ `OsuwariSeat` が付く。崩れていたら `warn!` を残して何もしない（log-first）。
- お座りを始める・止める・座り直すときに `Anchored`・`AnchorSource`・`OsuwariSeat` を同じ呼び出しで書き、`sync_drag_writer` で書き手（areka が書く）をそろえる。
- 計算に渡す拡大率 k は、窓の部品 `ShownShellScale(ScaleRatio)` から読む（要件 13.3）。`ShownShellScale` は、表示層が実際に絵に掛けた k（`applied_ratio`）を、`areka-runtime` が大きさの着地（`frame/move_base_wait.rs` の `Landed` の組み立て）のときに押し込む。`\![move]` と同じ真実源で、「k はこの 1 か所からだけ取り、モニタの DPI から計算し直さない」（`drain_resnap.rs` の決まり）に従う。押し込みで k が変わったお座りの窓は、同じ着地の `Landed::reusing` の中で `resit_osuwari(.., Resnap)` により座り直す。部品がまだ無い窓（起動の座り方で、まだ一度も着地していない窓）だけは、窓の DPI・席の表示倍率・シェルの作者基準 DPI から `scope_scaling(..).shell` で導いた k を仮に使う。
- 合わせる点は `CanonDefaultBasepos` の基準位置と、それと同じお座りの点（要件 5.3・5.4）。
- 前後の順の書き手（`zorder_*`）を呼ばない（要件 6.9）。
- 記録（`event` の語）: `osuwari_started`（info・出どころ script／descript・オプションの要約）・`osuwari_option_ignored`（warn・オプション名と書かれた値・要件 2.4・3.6・4.7）・`osuwari_no_target_search`（info・`--target=` が `active`・`@`・`#` のとき、始めるたびに 1 行・要件 6.7）・`osuwari_stopped`（info）・`osuwari_monitor_replaced`（warn・控えたモニタが HMONITOR でも矩形でも見つからず、窓の中心のモニタか主モニタに替えた・選んだ段を載せる・要件 6.11）・`osuwari_sticky_child`（info・組の子に当てなかった・要件 10.1）・`osuwari_refused`（warn・モニタが 0 台か大きさが不明で座らなかった）。

**Dependencies**
- Inbound: `resize_window_to`・`policy_mapped_position`・`apply_move_directive`・`move_shift`・`apply_script_alignment`・`replace_anchor`・`reset_window_positions`・`seed_seat_windows_state`・`scope_add` (P0)
- Outbound: OsuwariGeometry (P0)・`enqueue_window_set_pos`・`follow_balloon`・`follow_sticky_move` (P0)・`StickyGroupLedger`（読むだけ・P1）・`DefaultPlacementBasis`（読むだけ・P1）・`MonitorSnapshot`／`MonitorDpiTable`（P0）

**Contracts**: Service [x] / State [x]

##### Service Interface
```rust
/// 表示層が実際に絵に掛けた k。areka-runtime が大きさの着地で押し込む（お座りのずれの換算に使う）。
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownShellScale(pub ScaleRatio);

#[derive(Component, Debug, Clone, PartialEq, Eq)]
pub struct OsuwariSeat {
    pub spec: OsuwariSpec,
    pub monitor: Option<MonitorKey>,  // 未決（起動の直後）は None
    pub ratio: AxisRatios,
    pub last_placed: Option<PointPx>,
    pub child_noted: bool,            // 組の子の記録を 1 回にする
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaceCause { Resit, Drag { cursor: PointPx }, Script, Pattern }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed { pub position: PointPx, pub guard: GuardPolicy }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardPolicy { Apply, Skip } // お座りは Skip（要件 6.8）

/// 位置を書く道の振り分け口。辺と free は project_anchor、お座りはお座りの計算。網羅の match で書く。
pub fn place_anchored(world: &mut World, window: Entity, anchor: Anchor, raw: PointPx, size: SizePx, cause: PlaceCause) -> Placed;

/// resize_window_to の手順 3 の置き換え（射影＋遷移の守り）。
pub(crate) fn plan_resize_position(world: &mut World, window: Entity, anchor: Anchor, route: PlacementRoute, old_rect: Option<RectPx>, raw: PointPx, size: SizePx) -> PointPx;
/// resize_window_to の手順 6 の置き換え（バルーン＋お座りの親なら組の子）。
pub(crate) fn follow_after_resize(world: &mut World, window: Entity, from: PointPx, to: PointPx, route: PlacementRoute);

pub fn begin_osuwari(world: &mut World, seat: GhostSeatId, scope: u32, window: Entity, spec: OsuwariSpec, by_script: bool, notes: &[OsuwariNote]) -> bool;
pub fn end_osuwari(world: &mut World, window: Entity, to: Anchor, by_script: bool);
/// descript が osuwari の窓すべてで始める（起動の座り方を含む）。
pub fn begin_descript_osuwari(world: &mut World, seat: GhostSeatId);
/// 今の大きさのまま座り直す。clear_ratio が真なら比率を消す（並べ直し）。
pub fn resit_osuwari(world: &mut World, window: Entity, clear_ratio: bool, route: PlacementRoute) -> bool;
/// descript の osuwari のオプション（記録は出さない・default と並べ直しが使う）。
pub fn descript_osuwari_spec(world: &World, seat: GhostSeatId, scope: u32) -> Option<OsuwariSpec>;
pub fn is_sticky_child(world: &World, seat: GhostSeatId, scope: u32) -> bool;
```
- `place_anchored`（網羅の `match anchor`）:
  - `Top`・`Bottom`・`Left`・`Right`・`Free`: `project_anchor` の結果と `GuardPolicy::Apply`（今の振る舞い）。
  - `Osuwari`: 組の子なら `raw` をそのまま返し、`child_noted` が偽なら記録を 1 行残して真にする（要件 10.1）。そうでなければ `SeatCause` を `cause` から作り（`Resit`→`Resit`、`Drag`→`Moved { remember: true }` で基準のモニタは `At(cursor)`、`Script`→`Moved { remember: true }`、`Pattern`→`Moved { remember: false }`）、`seat_position` を呼び、`OsuwariSeat` の `monitor`・`ratio`・`last_placed` を書き換える。モニタを替えたら記録を残す。計算を断られたら `raw` を返して `osuwari_refused` を残す。
- `plan_resize_position`: `place_anchored(.., PlaceCause::Resit)` の後、`GuardPolicy::Apply` のときだけ `apply_visibility_guard` と `clamp_grown_free_default` を当てる。`resize_window_to` の 2 文をこの 1 文に置き換える。
- `follow_after_resize`: `follow_balloon(.., BalloonFollowTrigger::Placement(route))` を呼び、窓がお座りで組の親なら `follow_sticky_move(seat, scope, to − from)` を呼ぶ（要件 10.2。対応表 §8 の 146 行目の例外）。
- `begin_osuwari`: 組の子なら当てずに `osuwari_sticky_child` を残して偽（要件 10.1）。それ以外は読めなかった項目を 1 件ずつ記録し、`OsuwariSeat` を新しく作って置き換える（前の比率を引き継がない・要件 1.6・7.7）。基準のモニタは窓の今の矩形の中心が入るモニタ（要件 6.10）。`--target=` が `fix` 以外なら `osuwari_no_target_search` を残す（要件 6.7）。最後に `resize_window_to(今の大きさ, MoveCue)` で座らせる。窓の大きさが読めないか、ドラッグ中なら、向きだけ変えて座らせるのは後に回す（今の `apply_script_alignment` と同じ流儀）。
- `begin_descript_osuwari`（要件 2.3・9.3・9.5）: 席の `DefaultPlacementBasis` から各スコープの `Alignment::Osuwari` を `parse_descript_osuwari` で読み、読めなかった項目を記録し、`Anchored` が `Osuwari` の窓に `OsuwariSeat` を付ける。窓がまだ作られていない（`WindowHandle` が無い）ときは、座る位置を `WindowPos` に直に書き、バルーンの `WindowPos` を `座る位置 + BalloonFollow.offset` にする（作る前の初期値。`ghost_session.rs` の閉包が `spawn_ghost_windows` の直後に同じ閉包の中で呼ぶので、表示の前に位置が決まる）。窓が作られていれば `resize_window_to` で書く。基準のモニタは、窓の今の位置（記憶の立ち位置か、resolver の仮の位置＝主モニタ）の中心が入るモニタ。
- `end_osuwari`: `OsuwariSeat` を外し、`Anchored`・`AnchorSource` を書き換える。

##### State Management
- State model: `OsuwariSeat`（窓ごと）。比率は `AxisRatio`（整数の組）で、四捨五入のずれが積み重ならないよう、範囲の変化のたびに最初に覚えた組から求める。
- Persistence & consistency: 保存しない（要件 9.1・9.4）。窓と一緒に消える（要件 1.8）。
- Concurrency strategy: UI スレッドの `&mut World` だけで書く。

**Implementation Notes**
- Integration: `window_move.rs` は 920 行なので、置き換えは行を増やさない形で行う（2 文を 1 文に、`follow_balloon` の 7 行を 1 文に）。
- Validation: `follow_osuwari_seat_tests.rs` で、振り分け・不変条件の崩れ・組の子・記録の語を固定する。
- Risks: 起動の座り方で `WindowPos` を直に書く道が新しい。表示の前に書けることは検証で確かめた（`design-validation.md`）。

#### Anchor 拡張（`resolver.rs`・`config.rs`・網羅の判定）

| Field | Detail |
|-------|--------|
| Intent | `Anchor::Osuwari` を足し、`Anchor` を読むすべての判定にお座りの扱いを書く |
| Requirements | 2.1, 2.2, 2.5, 9.3 |

**Responsibilities & Constraints**
- `Alignment::Osuwari(String)`: `seriko.alignmenttodesktop` の値の最初のカンマ区切りの項目が（前後の空白を除き大小文字を問わず）`osuwari` のとき。4 段の優先は今の `cascade` のまま（要件 2.2）。resolver は `Osuwari` に未知の値の警告を出さない（要件 2.5）。
- `Anchor::from_word` は 5 語のまま（`osuwari` は `parse_alignment_word` が先に分ける）。
- 網羅の `match` に書き直す判定と、お座りの答え:

| 判定 | 場所 | `Osuwari` の答え |
|---|---|---|
| `is_free` | `resolver.rs` | 偽（areka が書く・ドラッグで Windows に動かさせない） |
| `joins_chain` | `resolver.rs` | 偽（横の連なりに入らない） |
| `x_effective`・`y_effective` | `resolver.rs` | 偽・偽（既定位置は効かない） |
| `resolve_placement_in` の X・Y | `resolver.rs` | 主モニタの作業領域の左上（仮の位置。座る位置は起動の座り方が決める） |
| `boot_default_decision` | `chain_finalize.rs` | `Keep(KeepReason::Osuwari)` |
| `project_anchor` | `follow/anchor.rs` | `raw`（呼び手は `place_anchored` を通す） |
| `partner_target` | `follow/sticky_follow.rs` | お座りの動かせる向き（`--xmove`・`--ymove`）の量だけ。動かせない向きは捨てる（正典の sticky-window「位置に制限がある場合はその制限が優先」） |
| `clamp_grown_free_default` | `follow/work_area_clamp.rs` | 寄せない |
| `char_pos_to_origin_x`・`char_pos_from_origin_x` | `persist.rs` | 左上のまま（束は作られても `persist_entries` の門で落ちる） |
| `project_restore_parts` | `persist.rs` | 記憶の位置を寄せずに返す（仮の位置・寄せた数に入れない） |
| `resnap_for_work_area_change` | `frame/work_area_sync.rs` | いつも対象 |
| ドラッグの終わりの記憶 | `follow/drag_follow.rs` | 書かない |

### placement・既存の部品の変更（要約）

- **ScriptAlignment**（1.1〜1.6, 10.1）: `AlignmentWord::Osuwari { spec, notes }`。`apply_script_alignment` の網羅の `match word`: `Osuwari` は `begin_osuwari(by_script = true)`、`Anchor(a)` と `Unknown` は今の窓がお座りなら `end_osuwari` の後に今までどおり、`Default` は descript が `Osuwari` なら `descript_osuwari_spec` で `begin_osuwari(by_script = false)`、そうでなければ `end_osuwari`。行が増えるので、お座りのテストは `script_alignment_osuwari_tests.rs` に置く。
- **Reseed**（1.7, 2.3）: `replace_anchor` は、今の窓が台本のお座り（`Anchored == Osuwari` かつ `by_script`）なら止めて新しい descript に従う。台本の `top`・`bottom`・`left`・`right`・`free` は今までどおり残す。新しい descript が `Osuwari` なら `parse_descript_osuwari` の結果で `begin_osuwari(by_script = false)`（読めない項目はこのとき記録する）。
- **記憶の門**（9.1〜9.5, 7.10）: 門は `persist_entries` の 1 か所だけに置き、書き込みの時点の `Anchored`（ドラッグの始めの向き `drag_anchor` でなく今の向き）が `Osuwari` の窓の位置の鍵を落とす。呼び手（`on_char_drag_end`・`finish_char_drag`・`persist_unremembered_char_positions`・`scope_add.rs`・`reset_window_positions`）は今までどおり束を渡すだけで、個別の門を持たない。書く道が増えても、お座りの窓の位置は記憶に入らない。`reset_window_positions` はお座りの窓を並べ直しの位置へ書かず、`resit_osuwari(.., clear_ratio = true, ..)`（要件 7.10）にする。門は鍵を落とすだけで、前の記憶を消さない（要件 9.2）。
- **起動**（9.3, 9.5）: 記憶の合流（`project_restore_parts`）はお座りのスコープで記憶の位置を寄せずに残し、`begin_descript_osuwari` がその位置のモニタを基準のモニタにして座らせる。記憶が無ければ resolver の仮の位置（主モニタ）から選ぶ。台本のお座りは部品ごと保存しないので次の起動へ残らない（要件 9.4）。
- **MonitorDpiEntry**（6.10, 6.11）: `handle`・`is_primary` を足し、`MonitorDpiTable::from_monitors` が `Monitor` から写す。`same_monitors` の比べる成分にも入れる（同じ値でモニタが入れ替わった構成の変化も見落とさない）。

### runtime

- **WorkAreaSync**（8.3, 11.1, 11.2）: `resnap_for_work_area_change` の対象の選び方を `match anchor` にする。`Top`・`Bottom`・`Left`・`Right` は差し替え前後の作業領域で `project_anchor` を 1 度ずつ通し、結果が変わる窓を対象にする（射影は 4 つの辺をすでに扱う）。`Free` は飛ばす。`Osuwari` は、モニタの全体の矩形だけが変わる場合（`--area=desktop` の解像度の変更）と、控えたモニタが無くなる場合（要件 6.11）を差分から見分けず、いつも対象にする。書き込みは `resize_window_to` のべき等の書き飛ばしが止める（要件 8.5）。整合待ちの札 `DpiSyncHold` の見送りは今までどおり当てる。関数の説明の「下端吸着だけ」を改める。
- **MoveCuePlace**（7.4, 7.9）: 移動先の `project_anchor` を `place_anchored(.., PlaceCause::Script)` に置き換える。お座りの窓は、動かせない向きを同じ呼び出しで座る位置へ戻し、動かせる向きは範囲へ収めて比率を覚える。比率と `last_placed` の書き換えは `move_window_to` の書き込みが通った後に行い、書き込みが断られたら前の値のまま残す（書かなかった位置の比率を残さない）。組の相手は今までどおり実際に動いた量で連れ動く。

### Docs

- `doc/COMPAT_ARCHITECTURE.md` §8 に、要件 12.1 の 9 つの決めを 1 行ずつ足す（`--target=` の 3 形を相手なしにする・足元の中央・オプション名の大小文字と重複・ずれと厚さの単位・基準のモニタを控える・組の親・遷移の守りを当てない・変化を受けて座り直す・読めないオプション）。144 行目から `osuwari` を外し、146 行目に「お座りの親が座る・座り直すときは子も連れ動く」の例外を足す。あわせて、この設計で決めた次の行も足す: ずれの拡大率 k は `\![move]` と同じく表示層が実際に掛けた k・基準のモニタの見分けの順（HMONITOR → 矩形 → 窓の中心 → 主モニタ）・面の `move` のずれはお座りの窓では比率を覚えない・子のドラッグでお座りの親は動かせる向きにだけ付いて動き比率を覚える・`\![execute,resetwindowpos]` も比率を消す・値を持たないオプションの真偽の綴り・descript で組の子にお座りが書かれたとき。
- `assets.toml` の 8 行を `implemented`・持ち主 `window-snap` にし、作業領域が変わったときの説明を 4 つの辺へ沿わせ直す形に改める。
- `sakura-script.toml` の 2 行の説明に「`osuwari` のうち基準の矩形に座る分を受ける」を足す。新しい行は足さない。

## Data Models

### Domain Model

- 集約: キャラクターの窓（Entity）。吸着の向き `Anchored`・出どころ `AnchorSource`・お座りの状態 `OsuwariSeat` を同じ窓に持つ。
- 値オブジェクト: `OsuwariSpec`（読み終えたオプション・変わらない）・`AxisRatios`（覚えた比率）・`MonitorId`（HMONITOR）・`MonitorFrame`（モニタ 1 台の枠）。
- 不変条件:
  - `Anchored.0 == Osuwari` ⇔ `OsuwariSeat` がある。
  - `AnchorSource.by_script == false` なら `Anchored.0 == AnchorSource.descript`（今の不変条件をそのまま保つ）。
  - `AxisRatio` は `range > 0` かつ `0 <= offset <= range`。
- descript のオプションは席の `DefaultPlacementBasis` が持つ値から読み直す（2 つ目の置き場を作らない）。

### Logical Data Model

```rust
pub struct MonitorDpiEntry {
    pub bounds: RectPx,
    pub dpi: u32,
    pub handle: isize,      // 新
    pub is_primary: bool,   // 新
}
pub struct MonitorFrame {
    pub id: MonitorId,
    pub bounds: RectPx,
    pub work_area: RectPx,
    pub dpi: u32,
    pub is_primary: bool,
}
pub fn monitor_frames(snapshot: &MonitorSnapshot, table: &MonitorDpiTable) -> Vec<MonitorFrame>; // 同じ順の 2 つを組にする
```

## Error Handling

### Error Strategy

- 読めないオプション・原点の書き方: その項目だけを捨てて既定の値で続け、`osuwari_option_ignored` を項目ごとに 1 行残す（要件 2.4・3.6・4.7）。descript の値の記録は、descript を当てるとき（起動・後から足した窓・シェルの切り替え）だけ出し、`default` と並べ直しで読み直すときは出さない。
- モニタが 0 台・窓の大きさが不明: 座らず、窓を今の位置に留めて `osuwari_refused` を残す。
- 控えたモニタが HMONITOR でも矩形でも見つからない・点がどのモニタにも無い: 窓の中心が入るモニタか主モニタに替え、`osuwari_monitor_replaced` に選んだ段（`ContainsCenter`・`Primary`）を載せて残す。
- 不変条件の崩れ（`Anchored` が `Osuwari` なのに `OsuwariSeat` が無い）: `warn!` を残して `raw` を返す。
- 組の子: 当てずに記録する（台本は指定のたびに 1 行、descript は窓ごとに 1 回）。

### Monitoring

記録は `.kiro/steering/logging.md` の形で、`event`・`seat`・`ghost`・`scope` を必ず載せる。`osuwari_started` には出どころとオプションの要約、`osuwari_monitor_replaced` には前のモニタと替えたモニタを載せる。

## Testing Strategy

### Unit Tests（純粋）

- `osuwari_args_tests.rs`: 13 個の名前の読み・既定の値（要件 3.2）・偽の値（3.3）・間隔の下限（3.4）・`--margin=` の区切り（3.5）・知らない名前と読めない値の項目（3.6）・大小文字と後勝ち（3.8）・原点の書き方の全形（4.1〜4.5）・省略時の相手の点（4.6）・読めない書き方（4.7）・descript の値の区切り（2.1）・引用符で保たれた `@文字列` のカンマ。
- `follow_osuwari_geometry_tests.rs`: 正典の数値の例 5 行（要件 5.5・13.2: (860,790)・(860,740)・(0,740)・(1720,740)・(860,270)）・正典のドラッグの例（比率 0.5・相手の幅が変わったときの左端 500・別の相手で 1100）・範囲が 0 以下（7.8）・仮の矩形 4 辺（6.5）・`--area=` の 2 形（6.1・6.2）・モニタの選び方の 3 形（6.10・6.11）・動かせない向き（7.3）。
- `basepos` は今の `move_cue_geometry_tests.rs` の基準位置のテストがそのまま通ることで確かめる。

### Integration Tests（World・画面なし）

- `follow_osuwari_seat_tests.rs`: 台本で始めると座る（1.1）・指定し直しで比率が消える（1.6・7.7）・大きさの変化で同じフレームに座り直す（8.1・8.2）・変わらなければ書かない（8.5）・遷移の守りが当たらない（6.8）・バルーンが付いて動く（8.7）・親が座り直すと子が動き、子が縛る向きは動かない（10.2）・組の子には当てない（10.1）・`--target=active` で相手を探していない記録（6.7）・控えたモニタが無くなると主モニタ（6.11）。
- `script_alignment_osuwari_tests.rs`: ほかの向きで止める（1.4）・`default` で descript のお座りへ（1.5）・`\0` と `\1` を別に（1.9）。
- `follow_osuwari_drag_tests.rs`: 動かせる範囲で止まる（7.1・7.2）・動かせない向きは座る位置（7.3）・比率を覚え、サーフェスの切り替えでも同じ比率（7.4・7.5・7.6）・ドラッグ中はカーソルのモニタ・離したモニタを控える（6.3・8.4）・ドラッグの終わりに記憶へ書かない（9.1）。
- `persist_osuwari_tests.rs`: 起動で descript がお座りなら記憶の位置でなくお座りの位置・基準のモニタは記憶の位置のモニタ（9.3・9.5）・起動の終わりの書き込みが飛ばす（9.1）・前の記憶が残る（9.2）・シェルの切り替えで台本のお座りが止まる（1.7）・並べ直しで比率が消えて座り直す（7.10）。
- `move_cue_place_osuwari_tests.rs`: 動かせない向きへの `\![move]` が同じフレームで座る位置へ戻る（7.9）・動かせる向きの比率を覚える（7.4）。
- `frame_work_area_resnap_osuwari_tests.rs` と書き直した `frame_work_area_resnap_tests.rs`: 上端・左端・右端の窓が新しい作業領域の辺へ沿う（11.1）・`free` は動かない（11.2）・お座りの窓がタスクバーの移動で座り直す（8.3）。

### 回帰の確かめ

- `frame_sticky_no_follow_tests.rs`（吸着の当て直し・大きさの変化・作業領域の変化で相手を動かさない）は、お座りでない窓で今のまま緑であること。
- `Anchor` を網羅の `match` にした判定のテスト（`resolver_resolve_tests.rs`・`chain_rule_tests.rs`・`follow_sticky_follow_drag_tests.rs` ほか）が今のまま緑であること。
- `log-capture-kit` の 1 ファイル 1,000 行の番人が緑であること（`window_move.rs` が 920 行を超えない）。

## Performance & Scalability

- 定常のフレームで新しい処理は走らない。お座りの計算は、大きさ・作業領域・吸着・ドラッグ・`\![move]` の変化を受けた呼び出しの中だけで走る（要件 8.6）。
- 作業領域の変化のたびにお座りの窓をすべて求め直すが、モニタの構成が変わるフレームはまれで、書き込みはべき等の書き飛ばしで止まる。

## Decisions / Risks

設計の討議（2026-12-18）で、次のとおり決めた。

1. **`--x=`／`--y=` に掛ける拡大率 k**: 表示層が実際に絵に掛けた k（`applied_ratio`）を `areka-runtime` が窓の部品 `ShownShellScale` へ押し込み、お座りはそれを読む（`\![move]` と同じ真実源）。一度も着地していない窓だけ、`scope_scaling(..).shell` で導いた k を仮に使う。
2. **基準のモニタの見分け**: 控えは HMONITOR と矩形の組（`MonitorKey`）。同じ HMONITOR → 同じ矩形 → 窓の中心が入るモニタ → 主モニタの順で選び、後ろの 2 段で選んだときは記録に段を載せる。
3. **記憶の門**: `persist_entries` の 1 か所に置き、`Osuwari` の窓の位置の鍵を落とす。呼び手ごとの門は持たない。
4. **起動の座り方**: `seed_seat_windows_state` の最後で、まだ作られていない窓の `WindowPos`（キャラクターとバルーン）を座る位置へ書き換える。
5. **組の子をドラッグしたときのお座りの親**: 動かせる向き（`--xmove`・`--ymove`）にだけ範囲の中で付いて動き、動いた分の比率を覚える。動かせない向きは座る位置に留まる（正典の sticky-window「位置に制限がある場合はその制限が優先され、自由に動かせるものだけが追従」）。
6. **面の `move` のずれ（SERIKO のパターン）**: 動かせない向きは座る位置へ戻し、動かせる向きは範囲へ収める。比率は覚えない。
7. **比率を覚え直す条件**: ドラッグか `\![move]` で書いた位置が前回座った位置と 1 軸でも違えば、動かせる向きすべての比率を覚え直す。
8. **`\![execute,resetwindowpos]`**: メニューの「シェル位置初期化」と同じく比率を消して座り直す。
9. **値を持たないオプションの真偽の綴り**: `true`・`false`・`1`・`0`（大小文字を問わない）を受け、ほかは読めない値として記録する。
10. **descript で組の子にお座りが書かれたとき**: `OsuwariSeat` は付けるが、子である間は座らず、窓ごとに 1 回だけ記録する。
11. **組の子に descript でお座りが書かれ、座らない子の連れ動き**（完了の棚卸で決めた）: 要件 10.2 の「ドラッグのときと同じ決まり」をそのまま当てる。子の `OsuwariSeat` の `--xmove`・`--ymove` が動かせる向きで、ほかの向きは動かさない（ドラッグの連れ動きと同じ `partner_target` を通す）。
12. **お座りの窓が鎖の前にある、お座りでない窓の隣接の印**（完了の棚卸で決めた）: 印は今までどおり、鎖の前の窓の今の矩形との位置関係で付ける。お座りの窓だけを特別に扱う道は足さない。
13. **台本の書き込みが断られたときの控えのモニタ**（完了の棚卸で決めた）: 台本の原因では、モニタの選び方は控えのモニタ（`Kept`）である。控えが書き換わるのは控えたモニタが無くなったときだけで、その差し替えは書き込みの成否によらず正しい。比率と前回の位置だけを書き込みの後に確定する。

リスク:
- `Anchor` の網羅の `match` への書き直しは、今の振る舞いを変えない書き直しを含む。今の判定のテストがそのまま緑であることで確かめる。
- `MonitorDpiEntry` の欄の追加でテストの組み立て 5 ファイルが変わる。
- `ShownShellScale` の押し込みが着地より前の座り直しに間に合わない窓（起動の座り方）は導いた k を使うので、倍率の適用に失敗した表情でだけ、初めての着地で 1 度座り直す。
- `window_move.rs` は置き換えの後も 920 行以下であることを番人のテストで確かめる。

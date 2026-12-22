# 設計書: window-snap-other-windows

## Overview

**Purpose**: 正典（ukadoc `ukadoc:list/sakura-script/surface/bang-set-alignmenttodesktop.note`）のお座りのうち、ほかのアプリの窓に座る分を areka で動かす。相手の窓の選び方・見た目の枠での位置決め・見切れ・相手の変化への追従・前後の順・サーフェスのお座り位置を、`window-snap` が作った計算と一本道の上に足す。

**Users**: ゴーストの作者とシェルの作者が、SSP と同じ台本と surfaces.txt で、マスコットを窓の縁に腰かけさせ、窓の陰から覗かせる。利用者の PC には、座っていない間の負荷を足さない。

**Impact**: 今の `begin_osuwari` は相手を探さずに基準の矩形へ座る。この spec は、OS の知らせを受ける部品と、窓の事実から相手を選ぶ純粋な判定を足し、相手の矩形を `seat_position` の入力へ渡す。前後の順は、帯の書き方（`window_band.rs`）の隣に「相手の窓を基準に置く」系を足す。

### Goals

- 正典の記述例 4 つ（前面の窓の上端に腰かける・右上に座る・奥から覗く・足元を乗せて立つ）を、書いてあるとおりに動かす。
- 相手の変化の知らせを受けたフレームで位置と前後の順を決める。一定の間隔の見張りは作らない。
- 相手を探すお座りが 1 つも無い間は、OS の知らせを 1 つも登録しない。
- 相手の選び方・位置・見切れ・前後の順の判断を、窓の事実を入力に取る純粋な関数に置く。
- 実機でしか分からないことは最初のタスクの調べで確かめ、結果ごとの作りを先に決めておく（「実機の調べと分かれ道」）。

### Non-Goals

- オプションの読み・基準の矩形に座る道・ドラッグの比率の決まり・descript の値・立ち位置の記憶・窓の組の決まりの変更。
- `point.basepos.x`／`.y` の読み（`surfaces-basepos`）。内蔵 SAORI の `osuwari`。吸着の状態をシェルへ渡すこと・落下・積み重なり。
- ほかのアプリの窓を動かす・閉じる・前後の順を変えること、窓の中身を読むこと。
- 網羅台帳への新しい行（`ukadoc-catalog-refresh` の後）。

## Boundary Commitments

### This Spec Owns

- ほかの窓の知らせの登録・解除・絞り込みと、窓の事実（見た目の枠・見え方・所有・種別・題名）の読み（wintf）。
- 座れる窓の見分けと相手の選び方の純粋な判定（areka-placement）。
- お座りの状態 `OsuwariSeat` のうち、相手・直前に座れた窓・見切れの状態・どちらに座っているか。
- `seat_position` の中の、相手の矩形での計算・見切れの判定・1 回の求め直し。
- ゴーストの窓を、相手の窓の直上・直下に置く判断と書き込み（wintf の新しい系）。
- `point.osuwaripos.x`／`.y` を surfaces.txt から窓まで運ぶ道。
- 対応表 `doc/COMPAT_ARCHITECTURE.md` §8 のお座りの行と、網羅台帳の既存の 2 行の説明。

### Out of Boundary

- 位置を書く道。`place_anchored` → `resize_window_to` の 1 本のまま使い、2 本目を作らない。
- 帯（`WindowBandQueue`）・組（`KeepDirectlyAbove`）・鎖（`ZOrderChainPlan`）の決まり。どれも変えず、この spec の系はその後で順を整える。
- 「常に手前に表示」の状態の持ち主（`StayOnTopState`）。印 `StayOnTop` を読むだけにする。
- `areka-emo-compose` の `normalized.rs`・`lib.rs`・`plan*.rs`・`hit_import.rs`・`draw_plan.rs`、`areka-emo-present` の `draw_nodes.rs`、`areka-parsers` の `shell/element_options.rs`（`element-transform-draw` の持ち分）と `sakura/`（`balloon-append-tags` の持ち分）。

### Allowed Dependencies

- crate の向きは今のまま: `wintf`／`areka-parsers` → `areka-emo-compose` → `areka-emo-present` → `areka-placement` → `areka-runtime`。新しい依存のクレートは足さない。
- wintf の新しいファイルは areka の語（席・スコープ・お座り）を知らない。受け取るのは窓の番号と entity だけ。束縛の型（`HWND` ほか）を公開の口に出さない（`WindowId(isize)` で渡す）。
- `follow/osuwari_target.rs` は純粋（`World`・`tracing`・OS を綴らない）。引いてよいのは `osuwari_args` の型・`resolver` の型・`GhostSeatId`・wintf の値の型（`WindowFacts`・`WindowView`・`WindowId`）だけ。
- `follow/osuwari_geometry.rs` は今の決まり（World・`tracing`・wintf の窓を綴らない）のまま。
- `areka-runtime` は `areka-placement` と wintf の公開の口だけを使う。

### Revalidation Triggers

- `SeatInput`・`SeatOutcome`・`OsuwariSeat` の形が変わる（`surfaces-basepos`）。
- `DefRef` の値が増える（surfaces.txt の登場順を読む spec。`keyframe-definition` ほか）。
- `FrameFinalize` の並び（組の確立 → 帯 → 相手の隣 → 組の維持 → 鎖 → 相手の隣の確かめ直し）が変わる（`zorder-property`・`zorder-chain-residue`）。
- `window_band.rs` の `apply_op`・`back_to_front`・`os_*` の意味が変わる（`zorder-property`）。
- 対応表 §8 のお座りの行が変わる。

## Architecture

### Existing Architecture Analysis

- 位置を書く道は `place_anchored`（`crates/areka-placement/src/follow/osuwari_seat.rs:95`）に集まり、お座りの計算は World に触れない `seat_position`（`osuwari_geometry.rs:265`）にある。入力 `SeatInput` に相手の矩形の欄を足せば、大きさの変化・ドラッグ・`\![move]`・作業領域の変化のどの道も新しい相手を読む。
- 刻みの門は、旗も期限も無ければ刻みを飛ばす（`crates/wintf/src/ecs/world/tick_gate.rs` の `should_run`）。知らせを受けた側は `TickWaker::wake` で次の画面更新を起こす。
- 窓への書き込みは刻みの後の `flush_window_pos_commands` で流れる（`crates/wintf/src/runtime/tick_bridge.rs` の `tick_one_frame_with`）。帯の系だけは `FrameFinalize` の中で直に書く（`window_band.rs` の `os_write`）。窓を出す指令も flush で流れるので、`FrameFinalize` で書いた順は窓が見える前に当たる。
- 時間をかけて動いている窓は `TimedWindows::defer_resnap` で着いた後の座り直しへ回る。DPI の整合待ちの窓は、待ちが解けたフレームの拡大率の相が札を持つ窓をすべて対象に取って置き直す（`frame/dpi.rs:310` の `Or<(Changed<DPI>, With<DpiSyncHold>)>`）。
- 大きさの着地（相 11・14）は、窓の大きさが同じなら座り直さない。お座りの点だけの変化には新しいきっかけが要る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Wintf
        Hook[other_window_watch]
        Facts[other_window]
        Beside[window_beside]
        Band[window_band]
    end
    subgraph PlacementPure
        Pick[osuwari_target]
        Geometry[osuwari_geometry]
    end
    subgraph PlacementWorld
        Watch[osuwari_watch]
        Seat[osuwari_seat]
    end
    subgraph Runtime
        Follow[osuwari_follow]
        Frame[frame_system]
    end
    subgraph SurfacePoint
        Parse[shell osuwari_point]
        Fold[emo compose fold]
        Read[presenter read]
    end
    Hook --> Frame
    Frame --> Watch
    Watch --> Facts
    Watch --> Hook
    Watch --> Pick
    Watch --> Seat
    Seat --> Geometry
    Frame --> Follow
    Follow --> Seat
    Follow --> Beside
    Beside --> Band
    Parse --> Fold
    Fold --> Read
    Read --> Follow
```

**Architecture Integration**:

- 選んだ形: 知らせは「変わった」ことだけを運び、事実は刻みの中で読み直す。知らせの中身を積んで窓の表を保つ形は、取りこぼしと順の入れ替わりで表が古くなるので採らない。
- 位置の道は今の 1 本を使い、相手の矩形は部品 `OsuwariSeat` に置く。どの道から座り直しても同じ相手を読む。
- 前後の順は、毎回「今の重なり」を測って純粋な判断へ渡し、違うときだけ書く。判断は前回の値に頼らない。
- 新しい部品の理由: `other_window`（OS の読みを 1 か所にし、テストで差し替える）・`other_window_watch`（登録の持ち主）・`osuwari_target`（実の窓なしで選び方を固定する）・`osuwari_watch`（`osuwari_seat.rs` は 739 行あり、足すと 1,000 行に近づく）・`window_beside`（ほかの窓を挿入位置にする指令は帯に無い）・`osuwari_follow`（`frame.rs` に相の中身を書かない）。
- steering との整合: 1 フレーム遅らせない・見張りの間隔を持たない・`unsafe` は OS に触るファイルだけ・失敗の道には記録を残す。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 窓の知らせ | Win32 `SetWinEventHook`（`WINEVENT_OUTOFCONTEXT`） | 前面の交代・相手の変化を UI スレッドで受ける | 束縛に足す。新しい依存なし |
| 窓の事実 | DWM（`DWMWA_EXTENDED_FRAME_BOUNDS`・`DWMWA_CLOAKED`）・User32 | 見た目の枠と見え方 | 束縛に足す |
| 実行系 | Rust 2024・bevy_ecs 0.20 | NonSend の資源と窓の部品 | 変更なし |
| 記録 | tracing | 相手の変化・座り方・失敗 | `.kiro/steering/logging.md` の形 |

## 実機の調べと分かれ道

OS の振る舞いのうち、公開の文書とコードからは決められないものを、最初のタスクで調べる。調べの道具は使い捨ての実行例 `crates/pilot/examples/pilot-other-window-watch/` に置く。道具は自分の 2 つ目のプロセスを相手の窓として起こし、動かす・大きさを変える・最小化と復帰・隠す・閉じるを順に行い、届いた知らせと読めた値を 1 行ずつ ASCII で出す。ほかのアプリの窓には触らない。1 回は 10 分以内に終わる。

| # | 確かめること | 結果 A とその作り | 結果 B とその作り | 採る方 |
|---|---|---|---|---|
| 1 | 管理者として動く窓で、前面の交代・位置・破棄の知らせが届き、見た目の枠が読めるか | 届く: 何も足さない（ほかの窓と同じ） | 届かない: `WindowFacts` に `out_of_reach: bool` を足し、`Unsittable::OutOfReach` で `--target=` の形によらず座れない窓にする。値は「相手のプロセスの整合性レベルが自分より高いか、読めない」とし、`OpenProcess`・`OpenProcessToken`・`GetTokenInformation` を束縛に足す | **A** |
| 2 | 裏のプロセスが、前面の窓のすぐ手前の窓を挿入位置にして自分の窓を置けるか | 置ける: `front` は `After(手前の窓)` | 置けない: 相手が最前面でない `front` は、いつも `Band(BandOp::Raise)`（最前面へ上げてから戻す。`\v` が使っている今の書き方） | **A** |
| 3 | 管理者の窓を挿入位置にできるか（`back`） | できる: 何も足さない | できない: 位置は付いて行き、順は変えず（前の相手から残った最前面を戻すときだけ `Band(Leave)` を書く）、`window_beside_failed` を残す。座れない窓にはしない（要件 2.7 は知らせが届くかだけで扱いを決める） | **B** |
| 4 | 知らせごとに、相手のスレッドに絞った登録で届くか（別のプロセスが動かした・隠した場合、仮想デスクトップの切り替えの隠れを含む） | 届く知らせ: 登録の表の `scope` を `TargetThread` にする | 届かない知らせ: その行の `scope` を `Everywhere` にし、知らせの関数の中で窓の番号で絞る | **A（全部の知らせ）** |
| 5 | シェルの窓（デスクトップ・Alt+Tab・タスクビュー・スタート・検索・IME）のクラス名が、ふつうのアプリの窓と重ならないか | 重ならない: クラス名の表 `SHELL_CLASSES` だけで見分ける | 重なる: `WindowFacts` に実行ファイルの名を足し（`QueryFullProcessImageNameW`）、クラス名と実行ファイルの名の組で見分ける | **B** |
| 6 | 最大化・最小化・復帰で、最後の枠になった後に知らせが来るか | 来る: 何も足さない | 来ない: 読んだ枠が前回と違ったフレームは `TickWaker::wake` で次の刻みも読み、2 回続けて同じになったら止める（変化の間だけで、止まっている間は走らない） | **A** |
| 7 | 前面の交代の知らせを受けた次の刻みで、前面の窓がもう最上に居るか。応答の遅い相手（`WM_ACTIVATE` で 200 ミリ秒眠る窓）と、クリック・タスクバー・Alt+Tab での切り替えで試す | 居る: 何も足さない | 居ないことがある: 相手を探すお座りがある間だけ `EVENT_OBJECT_REORDER` を登録し、届いたら前後の順の確かめだけを頼む（下の「重なりの変化の知らせ」） | **B** |

実装するのは「採る方」の作りだけで、もう片方は作らない。根拠の行と限りは `research.md` の 11 章にある。採る作りの中身は、次の節に書く。

| # | 採る作りを書いた節 |
|---|---|
| 1 | OtherWindow・OsuwariTarget（管理者の窓を見分ける欄と理由を持たない） |
| 2・3 | WindowBeside（`decide_beside` の表と、挿入位置が断られたとき） |
| 4 | OtherWindowWatch（Event Contract の登録の幅） |
| 5 | OtherWindow（`WindowFacts.exe`）・OsuwariTarget（`SHELL_CLASSES`） |
| 6 | OsuwariWatch（次の刻みの読み直しを持たない） |
| 7 | 下の「重なりの変化の知らせ」・OtherWindowWatch・OsuwariWatch・OsuwariFollow・WindowBeside |

**重なりの変化の知らせ**（項 7）: 前面の交代の知らせの時点では、前面の窓がまだ最上に居ないことがあり、その間に刻みが来ると、`front` の確かめは「自分の窓が手前に居る」と読んで何もしない。最上へ出た時に届く `EVENT_OBJECT_REORDER` で、もう 1 回確かめる。

- 相手を探すお座りがある間（`WatchPlan.foreground`）だけ、全体の幅で登録する。
- 印は「事実の読み直し」と分けて持つ。この知らせだけが届いた刻みでは相手を読み直さず、`publish_beside` が前後の順の確かめだけを頼む。
- 自分の書き込みでもこの知らせは届くが、次の確かめは `Keep` になるので 1 回で止まる。書いても望みの順にならなかった項目（`window_beside_unsettled`・挿入位置を断られた `back` を含む）は、この知らせでは確かめ直さず、ほかのきっかけを待つ。書き込みと知らせが続くのを防ぐためである。
- 前面の窓が最上に来るまで `TickWaker::wake` で刻みを起こし続ける仕組みは作らない。前面の交代でも重なりだけの変化でも、この知らせが毎回届くため。

次の項目は、どちらの結果でも作りが変わらない。調べでは記録だけ取る。

- **メニューやモーダルの待ちの間の刻み**: 知らせの印は次の刻みまで残る。刻みが止まる待ちでは、終わった後の最初の刻みで直る。

管理者として動く相手を起こすところだけは、開発者が UAC の画面で許可する。ほかの操作は道具が行う。シェルの窓（項 5）は、道具が前面の窓のクラス名を出し続ける間に、スタート・検索・Alt+Tab などを 1 回ずつ開いて集める。

調べの結果は `research.md` の 11 章に表で置く。対応表の「管理者として動くアプリの窓」の行は、そこから書く。

## File Structure Plan

### Directory Structure

```
crates/wintf/src/ecs/window/
├── other_window.rs                 # 新: 窓の番号・事実の型・読みの口 OtherWindowPort と本番の読み
├── other_window_tests.rs           # 新: テストが自分で作った窓の読み
├── other_window_watch.rs           # 新: 知らせの登録と解除・知らせの関数・印
├── other_window_watch_tests.rs     # 新: 登録の表の差分・絞り込みの判定
├── window_beside.rs                # 新: 相手の窓の直上・直下に置く判断と系
├── window_beside_tests.rs          # 新: 判断の全分岐と、偽の OS での書き込みの順
├── window_band_test_support.rs     # 新: 重なりと帯の窓口の偽物（偽の画面と、書かれた窓の記録）
└── window_beside_real_tests.rs     # 新: テストが自分で作った窓どうしで、直上・直下・帯の出入り
crates/areka-placement/src/
├── follow/osuwari_target.rs        # 新: 座れる窓の見分けと相手の選び方（純粋）
├── follow/osuwari_watch.rs         # 新: 相手の読み直しと見張りの持ち主（World の側）
├── follow_osuwari_target_tests.rs  # 新
├── follow_osuwari_watch_tests.rs   # 新: 偽の OtherWindowPort で始め・引き継ぎ・登録の増減・記録
├── follow_osuwari_acquire_tests.rs # 新: 始めた呼び出しの中の相手の読み・始め直しと止めの引き継ぎ（上の子モジュール）
├── test_support/other_windows.rs   # 新: OtherWindowPort の偽物と偽の OS
├── follow_osuwari_on_target_tests.rs # 新: 相手を持つお座りの状態（ドラッグ・台本の移動・モニタ・DPI）
└── follow_osuwari_clip_tests.rs    # 新: 正典の数値・見切れ・行き来の止め・比率の覚え直し
crates/areka-runtime/src/frame/
├── osuwari_follow.rs               # 新: 座り直し・お座りの点の押し込み・前後の順の公開の 3 つの相
├── osuwari_follow_tests.rs         # 新
└── osuwari_follow_beside_tests.rs  # 新: 望む前後の順を、本番の frame_system と確定段の系で偽の画面へ当てる
crates/areka-parsers/src/shell/
├── osuwari_point.rs                # 新: point.osuwaripos の行の読み
└── osuwari_point_tests.rs          # 新
crates/areka-emo-compose/src/
└── fold_osuwari_point_tests.rs     # 新: 番号への配り・追記・後勝ち
crates/areka-emo-present/src/presenter/
└── osuwari_point_tests.rs          # 新: 表示を命じた面・裏返し
crates/pilot/examples/pilot-other-window-watch/
├── README.md                       # 新
├── main.rs                         # 新: 実機の調べの道具（使い捨て）
├── items.rs                        # 新: 項 1〜4 と 6（管理者の相手・挿入位置・登録の幅・最後の枠）
├── switching.rs                    # 新: 項 5 と 7（前面の交代で出るシェルの窓と、直後の重なり）
├── target.rs                       # 新: 相手の窓になる 2 つ目のプロセス
├── watch.rs                        # 新: 知らせの登録と、届いた時の事実の控え
├── win.rs                          # 新: OS の呼び出しの包み
├── verdict.rs                      # 新: 結果 A・B を決める純粋な関数と、引数の読み
└── verdict_tests.rs                # 新
```

テストの宣言は、それぞれの本番ファイルの末尾に `#[cfg(test)] #[path = "…"] mod …;` で書く（`follow/` の 3 本は今の決まりどおり `follow.rs` に書く）。

### Modified Files

wintf と束縛:
- `crates/tool-bindings/src/wintf.txt`・`crates/wintf/src/bindings.rs`（生成物）— 「OS の口」の名前を足す。
- `crates/tool-bindings/src/pilot.dev.txt`・`crates/pilot/tests/support/bindings.rs`（生成物）— 調べの道具が使う名前を足す。
- `crates/wintf/src/ecs/window/mod.rs` — 3 つの `mod` と再輸出。
- `crates/wintf/Cargo.toml` — `test-support` の説明に、窓の重なりの偽の画面（`band_double`）を足す。
- `crates/wintf/src/ecs/window/window_handle.rs` — `// SAFETY:` の `WindowHandle` の使い手の一覧に、増えた系と関数を足す。
- `crates/wintf/src/ecs/window/{window_band_tests.rs, window_band_real_tests.rs, window_band_pipeline_real_tests.rs, zorder_chain_order_lifecycle_tests.rs}` — 偽の画面の移し先と、確定段の並びの説明に合わせる。
- `crates/pilot/Cargo.toml` — 調べの道具の `[[example]]`。
- `crates/wintf/src/ecs/window/window_band.rs`（308 行）— `apply_op`・`os_top`・`os_next`・`os_in_band`・`os_write` を `pub(super)` にし、テストの偽の OS を `window_band_test_support.rs` へ移し、`WindowBandQueue::is_empty` を足す。最前面の定数を書く所は今のまま増えない。

areka-placement:
- `src/follow.rs` — `mod` と再輸出、テストの宣言。
- `src/resolver.rs` — `virtual_desktop_union` の説明を、使い手（見切れの判定）に合わせる。
- `src/test_support.rs` — `other_windows` の `mod`。
- `src/zorder_chain_compose.rs`・`src/zorder_chain_inversion_order_tests.rs`・`src/zorder_chain_tail_order_tests.rs` — 確定段の本数が増えたことに、説明を合わせる。
- `src/follow/osuwari_geometry.rs`（317 行）— 相手の矩形・見切れ・求め直し・行き来の止め・お座りの点の拡大。
- `src/follow/osuwari_seat.rs`（739 行）— `OsuwariSeat` の欄、`begin_osuwari` の引き継ぎと相手の読み、`place_osuwari` の入力と結果、`SeatCommit` の欄。`osuwari_no_target_search` の記録を消す。
- `src/follow_osuwari_begin_tests.rs`・`src/follow_osuwari_geometry_tests.rs`・`src/follow_osuwari_seat_tests.rs` — 消した記録と、増えた欄に合わせる。
- `src/reseed.rs` — `restart_descript_osuwari` は、台本か descript かによらず、走っているお座りを先に止める（シェルの切り替えは「止まる」に入る・要件 1.4・6.2）。
- `src/spawn.rs` — `wire_zorder_pair` で `WindowBesidePlan` を据え、`FrameFinalize` の並びに 2 つの系を足す。説明文の「末尾」の記述も直す。
- `src/spawn_zorder_chain_wiring_tests.rs`・`src/spawn_zorder_pair_wiring_tests.rs` — 確定段の並びの字面と本数（4 → 6）に合わせる。

areka-runtime:
- `src/frame.rs`（590 行）— 相の呼び出し 4 行と、頭の相の一覧。`laps.lap()` の数は変えない（`phase_cost` の表と perf の道具が数で読む）。新しい呼び出しは、隣の相と同じ区間に入れる。
- `src/frame/move_hold.rs` — `ShownRatioSource` に既定の実装つきの `osuwari_point` を足し、`EmoPresenter` の実装で読む。
- `src/frame/move_base_wait.rs` — `Landed` も `osuwari_point` を中の読み口へ渡す。
- `src/lib.rs` — 鎖の適用系の位置の説明を「末尾の段」に直す（末尾の系ではなくなる）。
- `src/frame/timed_look.rs`・`src/frame/timed_window.rs`: タグの倍率が変わった窓のお座りの点を、窓をそろえる前に新しい向きへ直す（`mirror_osuwari_point` を呼ぶだけ）。
- `src/frame/timed_move.rs`: 沿わせ直しを着いた後へ回したまま取り消した移動は、終わる位置でお座りを求め直す（止めた位置が始まりに求めた位置と同じでも）。それ以外は変えない。
- `src/move_cue_place.rs` は変えない（`SeatCommit` を持ち運ぶだけで、中を見ない）。
- `src/frame_schedule_tests.rs` — 確定段の本数（4 → 6）に合わせる。

areka（実行ファイル）:
- `crates/areka/src/main.rs`（716 行）— 起動の文脈を据える `install_boot_context` の呼び出しの隣で、`OtherWindows::win32()` を据える 1 行を足す。
- `crates/areka/src/tick_gate_config_producers_tests.rs` — 起こし手の一覧に `follow/osuwari_watch.rs` を足す（63 → 64）。

surfaces.txt の側:
- `crates/areka-parsers/src/shell/{model.rs, decode.rs, mod.rs}` — `DefRef::OsuwariPoint` と型、2 つのブレスの読みからの呼び出し、`mod` と再輸出。
- `crates/areka-emo-compose/src/{fold.rs, world.rs}` — 番号ごとの点の表と読み口。
- `crates/areka-emo-present/src/presenter/read.rs`・`presenter.rs`（再輸出）— 表示している面の点の照会。

文書:
- `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/{sakura-script.toml, assets.toml}`（要件 9）。

**並走の 5 本との重なり**: `areka-emo-compose` は `fold.rs`・`world.rs` だけ、`areka-emo-present` は `presenter/` の中だけ、`areka-parsers` は `shell/` の 4 ファイルだけを触る。roadmap の C45 の表にあるほかの 5 本のソースの一覧とは重ならない。`Surface`・`SurfaceAppend`・`Shell` に欄を足さないので、`plan_test_support.rs` や emo-text の試験の補助も直さなくてよい。重なるのは、許された対応表 §8 と網羅台帳の別々の行だけである。

## System Flows

### 相手の変化から書き込みまで

```mermaid
sequenceDiagram
    participant OS as 窓の知らせ
    participant CB as 知らせの関数
    participant Tick as 刻み
    participant W as osuwari_watch
    participant F as osuwari_follow
    participant B as window_beside
    OS->>CB: UI スレッドのメッセージの待ちの中で呼ぶ
    CB->>CB: 絞り込んで印を立てる
    CB->>Tick: TickWaker wake
    Tick->>W: 相の前に 1 回 refresh_osuwari_targets
    W->>W: 印を取り出す 事実を読む 相手を選ぶ
    W->>W: 見張りをそろえ 変えたら読み直す
    W-->>F: 相手が変わった窓
    F->>F: 席ごとに座り直す 動いている窓は着いた後へ
    F->>B: 席の望む前後の順を出す
    B->>B: FrameFinalize で測って直す
    Tick->>Tick: 刻みの後に位置の指令を流す
```

- 印は事実を読む**前**に倒す。読んでいる間に届いた知らせは次の刻みを起こす。
- 見張る窓が変わったときは、登録した**後**に事実を読み直してもう 1 回選ぶ。読みと登録の間の変化を拾うためで、1 フレームに 2 回までとする。2 回目でも見張る窓が変わったら `OsuwariWatch` の `stale` を立て、刻みを起こして次へ回す。
- 座っていない間は、`OsuwariSeat` を持つ窓が無いことを見て戻るだけで、OS に触らない。

### 相手の選び方（`--target=active`）

```mermaid
flowchart TB
    Start[前面の窓] --> Fg{座れるか}
    Fg -- 座れる --> Take[前面を相手にし 直前の窓として覚える]
    Fg -- 座れない --> Last{直前の窓は座れるか}
    Last -- 座れる --> Keep[直前の窓のまま]
    Last -- 座れない --> None[相手なし 直前の窓は まだ在るときだけ覚えておく]
```

### お座りの 1 回の計算

```mermaid
flowchart TB
    In[入力] --> Has{相手の矩形があるか}
    Has -- ない --> Base[基準の矩形 今までの道]
    Has -- ある --> Held{行き来を止めているか}
    Held -- はい --> BaseT[相手が居るモニタの基準の矩形]
    Held -- いいえ --> OnT[相手の矩形で求める]
    OnT --> Clip{見切れか noclip は調べない}
    Clip -- 収まる --> Done[相手に座る]
    Clip -- 見切れ --> Again{同じ DPI で見切れた後に相手へ戻ったか}
    Again -- はい --> Hold[止める印を付ける]
    Hold --> BaseT
    Again -- いいえ --> BaseT
```

見切れと DPI の行き来は、キャラクターの窓の DPI を見分けに使う。見切れたときの DPI を覚え、DPI の違う大きさで収まったら 1 回は相手へ戻す。戻した後、覚えた DPI でもう一度見切れたら、行き来が起きたと分かるので止める。拡大率の違うモニタの窓へ移っただけで、移った先の大きさなら収まるときは、相手に座れる（要件 4.6）。余分な移動は 1 往復で終わる（要件 4.7。拡大率が 3 種類あるときは、始まりの位置によって 2 往復）。見切れたまま DPI が変わっても、最初に見切れた DPI を覚えておく。上書きすると、拡大率の違う 3 つのモニタで「見切れ・見切れ・収まる」を繰り返すときに止まらない。限り: 拡大率がすべて違う 4 つのモニタで「見切れ・収まる・見切れ・収まる」を繰り返す並びは止まらない。止める印は、相手の窓か相手の矩形が変わったときに消す。

| 今の状態 | 今回の計算 | 次の状態 | 座る所 |
|---|---|---|---|
| `Held` | 調べない | `Held` | 基準 |
| `Returned { clipped_dpi }` | 見切れ・窓の DPI が `clipped_dpi` と同じ | `Held` | 基準 |
| `Clipped { dpi }` | 見切れ | そのまま（最初に見切れた DPI を残す） | 基準 |
| ほか | 見切れ | `Clipped { dpi: 窓の DPI }` | 基準 |
| `Clipped { dpi }` | 収まる・窓の DPI が `dpi` と違う | `Returned { clipped_dpi: dpi }` | 相手 |
| `Returned { clipped_dpi }` | 収まる・窓の DPI が `clipped_dpi` と違う | そのまま | 相手 |
| ほか | 収まる | `Clear` | 相手 |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 前面の窓を相手にする | OsuwariTarget, OsuwariWatch | `pick_target` | 選び方 |
| 1.2 | 前面が座れない間は直前の窓 | OsuwariTarget | `pick_target`（`last`） | 選び方 |
| 1.3 | どちらも無ければ相手なし | OsuwariTarget | `TargetPick.target = None` | 選び方 |
| 1.4 | 指定し直しで引き継ぎ・止めたら忘れる | OsuwariSeat, Reseed | `begin_osuwari`・`end_osuwari` | — |
| 1.5 | `@文字列` は手前の 1 枚 | OsuwariTarget, OtherWindow | `pick_target`・`look` | — |
| 1.6 | `#数値` | OsuwariTarget | `pick_target` | — |
| 1.7 | 当たる窓が無ければ基準の矩形 | OsuwariTarget, OsuwariGeometry | `SeatInput.target = None` | 計算 |
| 1.8 | `@文字列` の選び直し | OtherWindowWatch, OsuwariWatch | `WatchPlan.any_window` | 変化 |
| 1.9 | `fix` は探さない | OsuwariWatch | 探す窓の数に入れない | — |
| 1.10 | スコープごとに別 | OsuwariSeat | 窓ごとの部品 | — |
| 1.11 | 変化の記録 | OsuwariWatch | `osuwari_target_changed` | — |
| 2.1 | 最小化・非表示・別の仮想デスクトップ・所有 | OsuwariTarget, OtherWindow | `unsittable` | — |
| 2.2 | `active` は自分の窓を除く | OsuwariTarget | `unsittable` | — |
| 2.3 | `active` はシェルの窓を除く | OsuwariTarget, OtherWindow | `SHELL_CLASSES`・`WindowFacts.exe` | — |
| 2.4 | 名指しは除外しない | OsuwariTarget | `unsittable`（`named`） | — |
| 2.5 | 自分に戻る相手（スコープごと） | OsuwariTarget | `SeatLinks` | — |
| 2.6 | 枠が読めない窓 | OsuwariTarget, OtherWindow | `WindowFacts.frame = None` | — |
| 2.7 | 管理者の窓はほかの窓と同じ扱い | OtherWindow, OsuwariTarget | `unsittable`（権限を見ない） | 分かれ道の 1 |
| 3.1 | 見た目の枠で同じ式 | OsuwariGeometry, OtherWindow | `SeatInput.target` | 計算 |
| 3.2 | 正典の数値（相手に座る行） | OsuwariGeometry | `seat_position` | テスト |
| 3.3 | 相手の中のドラッグ | OsuwariGeometry | `moved_axis`（相手の矩形） | 計算 |
| 3.4 | 比率を保って新しい相手へ | OsuwariGeometry | `ratio_axis` | 計算 |
| 3.5 | 見切れの基準のモニタは相手のモニタ | OsuwariGeometry | `MonitorChoice::OfTarget` | 計算 |
| 3.6 | 相手が無くなったときのモニタ | OsuwariSeat | `monitor = None` に戻す | 計算 |
| 4.1 | 見切れで 1 回だけ求め直す・比率の覚え直し | OsuwariGeometry | `seat_position` | 計算 |
| 4.2 | 求め直した後は調べない | OsuwariGeometry | `seat_position` | 計算 |
| 4.3 | `--margin=` | OsuwariGeometry | `is_clipped` | 計算 |
| 4.4 | `--noclip` | OsuwariGeometry | `seat_position` | 計算 |
| 4.5 | `fix` と相手なしは調べない | OsuwariGeometry | `seat_position` | 計算 |
| 4.6 | 見切れでなくなれば座り直す | OsuwariGeometry, OsuwariSeat | 大きさの変化の一本道 | 計算 |
| 4.7 | DPI の違いの行き来を止める | OsuwariGeometry, OsuwariSeat | `ClipState` | 計算 |
| 4.8 | 正典の数値（見切れの行） | OsuwariGeometry | `seat_position` | テスト |
| 5.1 | 動いたフレームで座り直す | OtherWindowWatch, OsuwariWatch, OsuwariFollow | `refresh_osuwari_targets` | 変化 |
| 5.2 | 前面の交代 | 同上 | 同上 | 変化 |
| 5.3 | 閉じる・最小化・隠す・別の仮想デスクトップ | 同上 | 同上 | 変化 |
| 5.4 | 座れる窓が現れた | OsuwariTarget, OtherWindowWatch | `TargetPick.watch` | 変化 |
| 5.5 | `--interval=` で遅らせない | OsuwariWatch | 読まない | — |
| 5.6 | 変わらなければ動かさない | OsuwariWatch | 変わった窓だけ返す | 変化 |
| 5.7 | バルーンと組の子 | OsuwariSeat（今の道） | `follow_after_resize` | — |
| 5.8 | ドラッグ中の相手の変化 | OsuwariSeat（今の道） | `place_anchored`（`Drag`）・`resit_now` | — |
| 5.9 | 動いている窓は着いた後 | OsuwariFollow | `defer_resnap` | 変化 |
| 6.1 | 探すお座りが無ければ見張らない | OsuwariWatch, OtherWindowWatch | 空の `WatchPlan` | — |
| 6.2 | 最後の 1 つで見張りをやめる | OsuwariWatch, OtherWindowWatch | 探す窓の一覧の比べ・`Drop` | — |
| 6.3 | 間隔で調べない | OsuwariWatch | 印が無ければ戻る | — |
| 6.4 | 関わらない動きで求め直さない | OtherWindowWatch | `is_relevant` | — |
| 6.5 | 登録の失敗 | OsuwariWatch | `osuwari_watch_failed` | — |
| 6.6 | 交代モードで隠れている間 | OsuwariFollow, WindowBeside | 隠れた窓を飛ばさない・出たことの検出 | — |
| 7.1 | `front` は直上へ | WindowBeside | `decide_beside` | — |
| 7.2 | 手前に居れば動かさない | WindowBeside | `decide_beside` | — |
| 7.3 | `back` は直下 | WindowBeside | `decide_beside` | — |
| 7.4 | `back` の戻し | WindowBeside | `decide_beside` | — |
| 7.5 | 最前面の相手 | WindowBeside | `decide_beside` | — |
| 7.6 | 最前面からの戻し | WindowBeside, OsuwariFollow | `target = None` の項目 | — |
| 7.7 | 常に手前の `back` は当てない | WindowBeside | `decide_beside` | — |
| 7.8 | 小さいスコープの相手・同じゴーストの窓は除く | OsuwariFollow | `desired_beside` | — |
| 7.9 | 窓の一式を並びのまま移す | WindowBeside | `back_to_front` | — |
| 7.10 | 相手なし・見切れでは変えない | OsuwariFollow | `desired_beside` | — |
| 7.11 | 入力先とほかの窓を変えない | WindowBeside | `SWP_NOACTIVATE`・自分の窓だけ書く | — |
| 7.12 | 直すきっかけ | OtherWindowWatch, OsuwariFollow, WindowBeside | `request_check`・`request_order_check` | — |
| 7.13 | 輪になって座り合うゴーストの前後の順 | OsuwariFollow | `desired_beside` | — |
| 8.1 | surfaces.txt の点 | OsuwariPoint の道 | `DefRef::OsuwariPoint`・`EmoWorld::osuwari_point` | — |
| 8.2 | 書かれていない軸は base | OsuwariSeat | `window_points` | — |
| 8.3 | 拡大率 | OsuwariGeometry | `scale_point` | — |
| 8.4 | 裏返し | OsuwariGeometry, PresenterRead | `scale_point`（`mirrored`） | — |
| 8.5 | 点だけの変化で座り直す | OsuwariFollow | `push_osuwari_points` | — |
| 8.6 | 相手と基準の両方で使う | OsuwariGeometry | `WindowPoints` | 計算 |
| 8.7 | 読めない値の警告 | OsuwariPoint の道 | `ShellIssue::UnreadableNumber` | — |
| 8.8 | 書いていないシェルは変わらない | OsuwariFollow | 点が無ければ部品を付けない | — |
| 8.9 | 後に書いた値が勝つ | OsuwariPoint の道 | `fold` | — |
| 8.10 | コマの差し替えでは変えない | PresenterRead | `current_surface_id` を使う | — |
| 9.1, 9.2, 9.3 | 対応表 | Docs | `doc/COMPAT_ARCHITECTURE.md` | — |
| 9.4 | 網羅台帳の 2 行 | Docs | `sakura-script.toml` | — |
| 10.1 | 選び方を実の窓なしで | OsuwariTarget | `WindowView` の注入 | テスト |
| 10.2 | 数値の例 | OsuwariGeometry | `seat_position` | テスト |
| 10.3 | 前後の判断を実の窓なしで | WindowBeside | `decide_beside` | テスト |
| 10.4 | 外の窓に左右されない | OtherWindow | `OtherWindows` が無い World は相手なし | テスト |
| 10.5 | 実機の結果を記録から読む | OsuwariWatch, OsuwariSeat, WindowBeside | 記録の表 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| OtherWindow（`other_window.rs`） | wintf | 窓の事実の読みと差し替えの口 | 1.5, 2.1, 2.3, 2.6, 2.7, 3.1, 10.4 | DWM・User32 (P0) | Service |
| OtherWindowWatch（`other_window_watch.rs`） | wintf | 登録・解除・絞り込み・印 | 1.8, 5.1〜5.4, 6.1〜6.5, 7.12 | `TickWaker` (P0) | Event, State |
| WindowBeside（`window_beside.rs`） | wintf | 相手の窓の直上・直下に置く | 6.6, 7.1〜7.7, 7.9, 7.11, 7.12, 10.3 | `window_band` (P0) | Service, State |
| OsuwariTarget（`follow/osuwari_target.rs`） | placement・純粋 | 座れる窓の見分けと選び方 | 1.1〜1.3, 1.5〜1.7, 2.1〜2.7, 5.4, 10.1 | OtherWindow の値の型 (P0) | Service |
| OsuwariWatch（`follow/osuwari_watch.rs`） | placement・World | 相手の読み直し・見張りの持ち主・記録 | 1.8, 1.9, 1.11, 5.1〜5.6, 6.1〜6.5, 10.5 | OtherWindow (P0), OsuwariTarget (P0) | Service, State |
| OsuwariGeometry（`follow/osuwari_geometry.rs`） | placement・純粋 | 相手の矩形・見切れ・点の拡大 | 3.1〜3.5, 4.1〜4.8, 8.3, 8.4, 8.6, 10.2 | — | Service |
| OsuwariSeat（`follow/osuwari_seat.rs`） | placement・World | 状態の欄・始め・位置の計算への渡し | 1.4, 1.10, 3.6, 4.6, 4.7, 5.7, 5.8, 8.2, 10.5 | OsuwariWatch (P0) | State |
| OsuwariFollow（`frame/osuwari_follow.rs`） | runtime | 3 つの相 | 5.1, 5.9, 6.6, 7.6, 7.8, 7.10, 7.12, 8.5, 8.8 | OsuwariWatch (P0), WindowBeside (P0) | Service |
| OsuwariPoint の道（parsers・emo-compose） | surfaces.txt | 読み・配り | 8.1, 8.7, 8.9 | — | State |
| PresenterRead（`presenter/read.rs`） | emo-present | 表示している面の点の照会 | 8.4, 8.10 | `EmoWorld` (P0) | Service |
| Reseed・Spawn | placement | 止めてから始め直す・結線 | 1.4, 6.2 | — | — |
| Docs | 文書 | 対応表と網羅台帳 | 9.1〜9.4 | — | — |

### wintf

#### OtherWindow

| Field | Detail |
|-------|--------|
| Intent | ほかの窓の事実を値にして渡し、テストで差し替えられる口を持つ |
| Requirements | 1.5, 2.1, 2.3, 2.6, 2.7, 3.1, 10.4 |

**Responsibilities & Constraints**
- 読むだけで、ほかの窓へは何も書かない。窓の中身は読まない。
- 題名は `@文字列` のお座りがあるときだけ読む。`WindowFacts` は題名を持つので、`Debug` を手で書いて題名を出さない（要件 1.11）。
- 読みは安い順に行い、落ちると決まった窓の DWM の値は読まない（その窓の `frame` は `None`）。

**Contracts**: Service [x]

```rust
/// 窓の番号（HWND の値）。束縛の型を crate の外へ出さないための包み。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WindowId(pub isize);

#[derive(Clone, PartialEq, Eq)]
pub struct WindowFacts {
    pub id: WindowId,
    pub process: u32,
    pub owned: bool,
    pub visible: bool,
    pub minimized: bool,
    pub cloaked: bool,
    /// 見た目の枠（物理 px）。読めなければ `None`。
    pub frame: Option<RectI>,
    pub class: String,
    /// 実行ファイルの名（フォルダを除く）。`needs_exe` が真を返したクラスの窓だけ読む。読めなければ `None`。
    pub exe: Option<String>,
    /// 題名を頼まれたときだけ入る。
    pub title: Option<String>,
}

/// 読んだ窓の列（手前から奥）と前面の窓。
pub struct WindowView {
    pub own_process: u32,
    pub foreground: Option<WindowId>,
    pub windows: Vec<WindowFacts>,
}

pub struct LookRequest<'a> {
    /// 前面の窓のほかに読む窓。
    pub ids: &'a [WindowId],
    /// 真なら、見えるトップレベルの窓を全部、題名つきで読む。
    pub titles: bool,
    /// 実行ファイルの名も読むクラス名か。
    pub needs_exe: fn(&str) -> bool,
}

pub trait OtherWindowPort {
    fn look(&self, request: LookRequest<'_>) -> WindowView;
    /// 見張りを `plan` にそろえる。新しい登録をしたら真。空の `plan` は全部を解く。
    fn watch(&mut self, plan: &WatchPlan) -> Result<bool, WatchError>;
    /// 前に呼んだ後に届いた知らせ（読むと両方の印が倒れる）。
    fn take_notice(&self) -> Notices;
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Notices {
    /// 事実を読み直す知らせ（重なりの変化のほかの全部）。
    pub facts: bool,
    /// 重なりの変化の知らせ。
    pub order: bool,
}

/// UI スレッドの World に NonSend で据える口。本番は `OtherWindows::win32()`。
pub struct OtherWindows(Box<dyn OtherWindowPort>);
```

- `titles` の列挙は、帯と同じく最上の窓から `GetWindow(GW_HWNDNEXT)` で辿る（`window_band.rs` の `os_top`・`os_next`・上限 4096）。重なりの順が要るので `EnumWindows` は使わない。順の保証が文書に無い。
- 題名は `InternalGetWindowText` で読む。`GetWindowTextW` は、自分のプロセスの窓には `WM_GETTEXT` を送る（Learn）。設定などの窓は別のスレッドが持つので、相手を待つと UI スレッドが止まるおそれがある。`InternalGetWindowText` は窓の構造から直に読む。Learn はこの関数を一般の用途に勧めていないので、将来の Windows で無くなるおそれは残る。`GetWindowTextW` でほかのプロセスの窓だけを読む形は、`@設定` のように自分のプロセスの窓を名指せなくなるので採らない。
- `cloaked` は `DWMWA_CLOAKED` が 0 でないこと。別の仮想デスクトップの窓もこれで分かる（調べの 4 で値は 2）。
- **実行ファイルの名**（調べの 5）: クラス名を読んだ後、`needs_exe` が真を返した窓だけ、窓のプロセスを `OpenProcess`（`PROCESS_QUERY_LIMITED_INFORMATION`）で開き、`QueryFullProcessImageNameW` で読む。ふつうのアプリの窓ではプロセスを開かない。最小化・非表示・隠れ（cloaked）の窓でも読む。前面になった時点のスタートとタスクビューの窓は、まだ隠れているか非表示のためである。どちらかの呼び出しが断られたら（権限の高いプロセス・保護されたプロセス・終わったプロセス）`None` にし、`warn!` の `other_window_exe_unreadable`（窓の番号・クラス名・コード）を残す。判定は OsuwariTarget が決める。クラス名の一覧は areka の側が持ち、wintf は関数で受け取る。
- **管理者の窓**（調べの 1）: ふつうの窓と同じに読む。整合性レベルは読まず、権限の欄も持たない。
- World に `OtherWindows` が無ければ、見張りも読みも行わず相手なしとし、探すお座りがあるときは `warn!` の `osuwari_watch_unavailable` を World につき 1 行残す。本番の口は `crates/areka/src/main.rs` だけが据える。`wire_zorder_pair` には置かない。本番の結線を呼ぶテスト（`areka-session` の `ghost_switch_test_support.rs` など）まで実の OS の口を持ち、後からお座りを足したテストが外の窓に左右されるため（要件 10.4）。

#### OtherWindowWatch

| Field | Detail |
|-------|--------|
| Intent | 要る知らせだけを登録し、届いたら印を立てて刻みを起こす |
| Requirements | 1.8, 5.1, 5.2, 5.3, 5.4, 6.1, 6.2, 6.4, 6.5, 7.12 |

**Contracts**: Event [x] / State [x]

```rust
/// 見張りたいもの。既定（空）は何も登録しない。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WatchPlan {
    /// 相手を探すお座りがある（前面の交代と、重なりの変化を受ける）。
    pub foreground: bool,
    /// 窓が現れた・隠れた・題名が変わったを受ける（`@文字列`・`#数値` があるとき）。
    pub any_window: bool,
    /// 動き・大きさ・破棄・最小化・見え方を見張る窓（昇順・重複なし）。
    pub windows: Vec<WindowId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WatchError { pub event_min: u32, pub code: u32 }
```

##### Event Contract

| まとまり | 知らせ | 登録の幅 | いつ |
|---|---|---|---|
| 前面 | `EVENT_SYSTEM_FOREGROUND` | 全体（`Everywhere`） | `foreground` |
| 重なり | `EVENT_OBJECT_REORDER` | 全体（`Everywhere`） | `foreground` |
| 窓の一覧 | `EVENT_OBJECT_SHOW`〜`HIDE`・`NAMECHANGE`・`CLOAKED`〜`UNCLOAKED` | 全体（`Everywhere`） | `any_window` |
| 見張る窓 | `EVENT_SYSTEM_MINIMIZESTART`〜`MINIMIZEEND`・`EVENT_OBJECT_DESTROY`〜`HIDE`・`LOCATIONCHANGE`・`CLOAKED`〜`UNCLOAKED` | 相手のスレッド（`TargetThread`） | `windows` のスレッドごと |

- 登録の旗は `WINEVENT_OUTOFCONTEXT` だけ。`WINEVENT_SKIPOWNPROCESS` は付けない。利用者がゴーストの窓をクリックして前面にしたときの知らせと、`@`・`#` で名指した自分のプロセスの窓の知らせが要るため（要件 7.12）。
- 絞り込み `is_relevant(event, hwnd, id_object, id_child, is_top_level, desktop, plan: &WatchPlan) -> bool` は純粋な関数にする。最初に重なりの変化を分け、`hwnd` がデスクトップの窓 `desktop`（`GetDesktopWindow`・クラス名 `#32769`）で `id_object` が `OBJID_CLIENT` のものだけ通す。トップレベルの窓の重なりの変化は、この形で届く（調べの 7）。最小化と復帰では相手の窓を `hwnd` にした重なりの変化も届くが、同じ操作でデスクトップの窓の分も届くので捨てる。`id_child` は調べで記録していないので見ない。残りの知らせは、窓そのもの（`OBJID_WINDOW`・`CHILDID_SELF`）でなければ捨てる。文字のカーソルとポインタはここで落ちる（要件 6.4）。前面の知らせはいつも通す。破棄・位置・最小化は `plan.windows` に在る窓だけ通す。現れた・隠れた・題名・見え方は、`plan.windows` に在る窓をいつも通し、`any_window` ならトップレベルの窓も通す。`#数値` は子の窓も名指せるので、見張っている窓をトップレベルかどうかで落とさない（要件 5.3・5.4）。
- 通った知らせは、重なりの変化なら `order`、ほかなら `facts` の印を立て、どちらも `TickWaker::wake` で刻みを起こす。
- 届く順の保証: 同じ登録の中は順どおり（Learn）。印は「変わった」ことだけを表すので、順にも回数にも頼らない。
- `watch` は、今の登録との差だけを足し引きする。前面が替わるたびに全部を登録し直さない。途中で 1 つでも登録に失敗したら、その呼び出しで足した分を解き、`WatchError` を返す。
- 窓のスレッドの番号が 0（読んだ後に窓が消えた）なら、その窓は登録せずに飛ばし、`facts` の印を立てて次の刻みで読み直す。失敗には数えない。次の読みでその窓は `Missing` になり、見張る窓から外れるので、繰り返さない。0 は `SetWinEventHook` では全部のスレッドを意味するので、渡さない。

##### State Management
- 登録は `struct Hook(HWINEVENTHOOK)` が 1 つずつ持ち、`Drop` で `UnhookWinEvent` を呼ぶ。`Hook` の列は `OtherWindows` の中にあり、解く道は 3 つとも `Drop` を通る: 計画から外れた・空の計画を受けた・World が落ちる。失敗したら `warn!` を残す。
- 印と見張りの計画は、UI スレッドの `thread_local!` に置く（知らせの関数には利用者の値を渡す欄が無い）。印は `Cell<bool>` が 2 つ（`facts`・`order`）、計画は `RefCell<WatchPlan>`（絞り込みが `any_window` でも分かれるため、窓の番号だけでは足りない）。

**Implementation Notes**
- Integration: 知らせの関数は World・記録・ロックに触れない。`TickWaker::wake` は原子変数の旗だけを書く。
- Validation: `is_relevant` と、計画の差分を `(範囲, スレッド)` の集合で求める関数をテストで固定する。実の登録は実機で確かめる。
- Risks: 管理者の窓の `CLOAKED`・`UNCLOAKED` が、相手のスレッドに絞った登録で届くかは試していない。ふつうの窓では届く（調べの 4）。

#### WindowBeside

| Field | Detail |
|-------|--------|
| Intent | 窓の一式を、並びを保ったまま相手の窓の直上か直下へ置く |
| Requirements | 6.6, 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.9, 7.11, 7.12, 10.3 |

**Contracts**: Service [x] / State [x]

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BesideSide { Front, Back }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Beside {
    /// 一緒に移す窓（1 体のゴーストのキャラクターとバルーンの全部）。
    pub windows: Vec<Entity>,
    /// `None` は相手なし（帯の戻しだけを行い、済んだら項目を消す）。
    pub target: Option<(WindowId, BesideSide)>,
}

/// 望む前後の順の受け口。鍵は鎖と同じ `ZOrderChainKey`（1 体に 1 つ）。
#[derive(Resource, Default)]
pub struct WindowBesidePlan { /* 鍵 → (Beside・確かめの頼み・前の巡に隠れていたか・書いても望みの順にならなかったか) */ }

impl WindowBesidePlan {
    /// 内容が前と違うときだけ置き換えて確かめを頼む。無い鍵への `target: None` は何もしない。
    pub fn publish(&mut self, key: ZOrderChainKey, beside: Beside);
    /// 内容は同じまま、確かめだけを頼む。
    pub fn request_check(&mut self, key: ZOrderChainKey);
    /// 重なりの変化だけがきっかけの確かめを頼む。前の書き込みで望みの順にならなかった項目には何もしない。
    pub fn request_order_check(&mut self, key: ZOrderChainKey);
}

/// 測った重なりの 1 枚（手前から奥）。
pub(crate) struct Stacked { hwnd: HWND, kind: StackKind, topmost: bool }
pub(crate) enum StackKind { Own, Target, /* 見えるほかのアプリの窓 */ OtherApp, /* 見えない窓・自分のプロセスのほかの窓 */ Ignored }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BesideMove { Keep, Band(BandOp), After(HWND) }

/// 純関数: 重なりと「常に手前」の印から、直すか・どこへ置くかを決める。
pub(crate) fn decide_beside(stack: &[Stacked], side: Option<BesideSide>, stay_on_top: bool) -> BesideMove;
```

`decide_beside` の決まり（上から見て最初に当たったもの。相手の窓が測った並びに居なければ、相手「無し」の行を当てる）:

| 相手 | 条件 | 答え |
|---|---|---|
| 無し | 「常に手前」でなく、自分の窓に最前面のものがある | `Band(Leave)` |
| 無し | ほか | `Keep` |
| 最前面でない | 「常に手前」 | `Keep`（`back` も当てない） |
| 最前面でない・`front` | 自分の窓に最前面のものがある（前の相手の残り） | `Band(Leave)`（最前面でない窓の最上へ移るので、相手の手前になる） |
| 最前面でない・`front` | 自分の窓が全部、相手より手前 | `Keep` |
| 最前面でない・`front` | 相手の 1 つ手前の、自分の窓でない窓 P が最前面でない | `After(P)` |
| 最前面でない・`front` | P が最前面か、P が無い | `Band(Raise)` |
| 最前面・`front` | 自分の窓が全部、相手より手前 | `Keep` |
| 最前面・`front` | P がある／無い | `After(P)`／`Band(Enter)` |
| 最前面・`back` | 自分の窓に最前面でないものがある | `After(相手)`（直下に居ても、最前面の並びへ入れる。要件 7.5） |
| `back` | 自分の窓が全部、相手より奥で、相手といちばん奥の自分の窓の間に `OtherApp` が無い | `Keep` |
| `back` | ほか | `After(相手)` |

- `back` の間を数えるとき、自分のプロセスのほかの窓（同じ相手の奥に座る別のゴーストなど）は無視する。数えると、2 体が直下を奪い合って、きっかけのたびに入れ替わる。要件 7.4 の「ほかのアプリの見える窓」とも合う。
- 書き込みは、今の並びを `back_to_front` で測り、奥の窓から順に同じ挿入位置へ置く。帯と同じ手順で、終わりの並びは元の並びになる。`After` は `os_write` で、`Band` は `window_band.rs` の `apply_op` で書く。どちらも `SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER` で、書くのは自分の窓だけ（要件 7.11）。
- 最前面でない窓の直後へ置いた最前面の窓は、最前面でなくなる（Learn の `SetWindowPos`）。最前面の窓の直後へ置いた窓は、最前面になる（`crates/wintf/src/api.rs:126-129` の実測）。要件 7.5 はこの 2 つの性質に乗る。
- **挿入位置が断られたとき**: `After` が 1 枚でも失敗したら（挿入位置の窓が消えた・断られた）、`window_beside_failed` を残し、残りの窓を同じ挿入位置へは書かない。
  - `front` は、その場で一式の全部を帯の書き方に替える。相手が最前面でなければ `Band(Raise)`、最前面なら `Band(Enter)`。
  - `back` は順を変えず、次のきっかけを待つ。位置は付いて行く。ただし、相手が最前面でなく、「常に手前」でもないのに、自分の窓に最前面のものが残っているとき（前の相手が最前面だった）は、`Band(Leave)` だけを書く。要件 7.6 の戻しは、直下へ置けるかどうかによらない。
  - 管理者のプロセスが持つ窓は挿入位置にできず、`SetWindowPos` がエラー 5（アクセス拒否）を返す（調べの 3）。相手が管理者の窓の `back` は、いつもこの道に入る。`front` でも、P が管理者のプロセスの窓なら断られる。調べでは、前面の管理者の窓のすぐ手前に見えない IME の窓が在り、それを P にすると断られた。上の `front` の替え方は、窓の番号でなく `HWND_TOPMOST`・`HWND_NOTOPMOST` を挿入位置にするので、この場合も含む。別の作りは足さない。
- 書いた後に測り直してもう 1 回 `decide_beside` を呼び、`Keep` でなければ `window_beside_unsettled` を 1 行残し、項目に「望みの順にならなかった」の印を付ける。書き直しはしない（繰り返しの輪を作らない）。例外は 1 つだけで、書いたのが `Band(Leave)` だったときは、測り直しの答えをもう 1 回だけ書いてから判じる。自分の窓に最前面のものとそうでないものが混じり、後者が相手の奥に居る形では、`Band(Leave)` だけでは奥の窓が残るため（要件 7.1）。`After` が断られた巡には、`window_beside_unsettled` を重ねて残さない。印は測り直した結果で決める。`back` は望みの順にならないので付き、`front` は帯の書き方で望みの順になれば付かない。印は、`request_order_check` のほかのきっかけで確かめて `Keep` になったとき、書いて望みの順になったとき、項目の内容が変わったときに消す。
- `window_beside_failed` と `window_beside_unsettled` は、印が倒れていた項目でだけ残す。管理者の窓の奥に座って相手が動き続ける間、フレームごとに同じ行が並ばない。

系は 2 つに分け、`FrameFinalize` の鎖に次の順で入れる: 組の確立 → 帯 → **`apply_window_beside`** → 組の維持 → 鎖 → **`recheck_window_beside`**。

- 1 つ目を組の維持より前に置くのは、組の直しが予約の列に積まれ、測った時の並びで挿入位置を決めるため（今の帯の並びの理由と同じ・`spawn.rs:698-701`）。
- 2 つ目は、その巡に鎖の計画が変わっていた項目だけを確かめ直す。「変わっていた項目」は、1 つ目の系が `ZOrderChainPlan.dirty` と項目ごとの印を見て `WindowBesidePlan` に控え、2 つ目の系が読んで消す。鎖の適用は読んだ巡に印を倒すので、2 つ目の系からは見えない。鎖の適用は組と順を書き換えることがあり、`\![set,zorder,…]` のきっかけ（要件 7.12）を同じフレームで満たすために要る。1 つ目で直っていれば `Keep` になり、何も書かない。
- 隠れていた窓を出したことは、この系が自分で見つける。項目ごとに前の巡の `WindowHidden` の有無を覚え、外れた巡に確かめる。窓を出す指令は刻みの後に流れるので、順は見える前に直る（要件 6.6）。隠れている間も確かめは同じに行う。
- 一式の窓に `WindowHandle` がそろうまで確かめを残す（起動の直後）。一式の窓が World から全部消えた項目は消す。

### placement・純粋

#### OsuwariTarget

| Field | Detail |
|-------|--------|
| Intent | 窓の事実・前面・直前の窓から、相手と見張る窓と理由を決める |
| Requirements | 1.1, 1.2, 1.3, 1.5, 1.6, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 5.4, 10.1 |

**Contracts**: Service [x]

```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeatTarget { pub id: WindowId, pub frame: RectPx }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unsittable { Missing, Minimized, Hidden, Cloaked, Owned, OwnProcess, Shell, LoopsBack, FrameUnreadable }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetReason { Foreground, LastSat, Title, Handle, NotFound(Unsittable), WatchFailed }

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TargetPick {
    pub target: Option<SeatTarget>,
    /// 次に渡す「直前に座れた窓」。
    pub last: Option<WindowId>,
    /// 変わると答えが変わりうる窓（見張る窓）。
    pub watch: Vec<WindowId>,
    pub reason: TargetReason,
}

/// キャラクターの窓 1 つ（席とスコープ）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SeatScope { pub seat: GhostSeatId, pub scope: u32 }

/// どの窓がどのキャラクターのものか（バルーンはそのキャラクター）と、そのキャラクターの位置が次に何で決まるか。
pub struct SeatLinks { /* WindowId → SeatScope・SeatScope → 相手の WindowId か組の親の SeatScope */ }

/// 座れない理由（座れるなら `None`）。`named` は `@`・`#` で名指したか。
pub fn unsittable(facts: &WindowFacts, named: bool, own_process: u32, me: SeatScope, links: &SeatLinks) -> Option<Unsittable>;
pub fn pick_target(target: &OsuwariTarget, last: Option<WindowId>, view: &WindowView, me: SeatScope, links: &SeatLinks) -> TargetPick;
```

- 題名は両方を `to_lowercase` にして、含むかを比べる。題名を持つ窓のうち手前から見て最初の座れる窓を取る。
- シェルの窓は、クラス名と実行ファイルの名の組の表 `SHELL_CLASSES: &[(&str, &str)]` で見分ける（調べの 5）。クラス名は字面どおり、実行ファイルの名は大文字と小文字を区別せずに比べる。値は次の 11 組で、「前面」は前面になったのを見た組、「在った」は窓の一覧に在っただけの組、「未確認」は調べで見ておらず、Windows の部品の名として知られている組である。

  | クラス名 | 実行ファイル | 何の窓か | 調べ |
  |---|---|---|---|
  | `Progman` | `explorer.exe` | デスクトップ | 前面 |
  | `WorkerW` | `explorer.exe` | デスクトップ | 在った |
  | `ForegroundStaging` | `explorer.exe` | タスクビューと Alt+Tab の途中 | 前面 |
  | `XamlExplorerHostIslandWindow` | `explorer.exe` | タスクビュー・Alt+Tab | 前面 |
  | `ApplicationFrameWindow` | `explorer.exe` | 入力パネル（Win+.） | 前面 |
  | `Windows.UI.Core.CoreWindow` | `SearchHost.exe` | スタート・検索 | 前面 |
  | `Windows.UI.Core.CoreWindow` | `explorer.exe` | シェルの部品 | 在った |
  | `Windows.UI.Core.CoreWindow` | `TextInputHost.exe` | 入力パネル・IME | 在った |
  | `Windows.UI.Core.CoreWindow` | `ShellHost.exe` | シェルの部品 | 在った |
  | `Windows.UI.Core.CoreWindow` | `StartMenuExperienceHost.exe` | スタート | 未確認 |
  | `Windows.UI.Core.CoreWindow` | `ShellExperienceHost.exe` | シェルの部品 | 未確認 |

- `LookRequest.needs_exe` には「`SHELL_CLASSES` のどれかの組のクラス名か」を渡す。クラス名が表に在るのに `exe` が `None` の窓は `Shell` とする。取り違えても直前の窓か基準の矩形に座るだけで、逆にシェルの窓へ座らせるとマスコットが見えない所へ行くため。`@`・`#` で名指したときは `Shell` を当てない（要件 2.4）。
- 次の窓は表に入れず、座れる窓のままにする: タスクバー（`Shell_TrayWnd`・`Shell_SecondaryTrayWnd`・要件 2.3）、ストアアプリの枠（`ApplicationFrameWindow` と `ApplicationFrameHost.exe`）、設定アプリなどアプリ自身の `Windows.UI.Core.CoreWindow`、エクスプローラーのフォルダの窓（`CabinetWClass`）。
- `unsittable` は、変わらない理由（`Missing`・`Owned`・`OwnProcess`・`Shell`・`LoopsBack`）を、変わりうる理由（`Minimized`・`Hidden`・`Cloaked`・`FrameUnreadable`）より先に返す。シェルの窓は前面になった時点で隠れていることがあり、`Cloaked` を先に返すと、下の「見張る窓」に入るため。
- 管理者の窓はほかの窓と同じに判定する（調べの 1・要件 2.7）。権限を見る理由は `Unsittable` に置かない。
- 自分に戻る相手は、キャラクターの窓（スコープ）を単位にたどる。位置がスコープごとに決まるからである。候補の窓の持ち主から始め、組の子なら組の親へ、座っているなら相手の窓の持ち主へ進む。`me` に着いたら `LoopsBack`、areka の窓でない相手か、座っていない窓に着いたら座れる。候補が自分の窓か自分のバルーンなら、始めから `me` なので `LoopsBack` になる。`\1` が同じゴーストの `\0` に座るのは、`\0` が `\1` に座っていなければ許す。たどるときは、選んでいる途中の窓自身の今の相手を使わない。`me` を通らない輪に入っても終わるよう、通ったスコープを覚える。
- 直前の窓がもう無い（`Missing`）ときは `last` を `None` にして返す。最小化・非表示・別の仮想デスクトップのときだけ覚えておく。窓の番号は使い回されるので、閉じた窓の番号を覚えていると、別の窓を直前の窓と取り違える。
- 見張る窓: 直前の窓と、`@`・`#` に当たる窓は、座れなくても入れる（最小化から戻ったことを知るため・要件 5.4）。前面の窓は、座れるか、理由が変わりうるもの（`Minimized`・`Hidden`・`Cloaked`・`FrameUnreadable`）のとき入れる。復帰の途中で前面になった窓が、後から座れるようになるため。自分の窓・シェルの窓・所有された窓・もう無い窓は入れない。`#数値` の窓が現れたことは、窓の一覧の知らせで分かる。
- `#数値` が `isize` に収まらなければ `NotFound(Missing)`。

#### OsuwariGeometry（足す分）

| Field | Detail |
|-------|--------|
| Intent | 相手の矩形での計算・見切れ・1 回の求め直し・点の拡大 |
| Requirements | 3.1, 3.2, 3.3, 3.4, 3.5, 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 8.3, 8.4, 8.6, 10.2 |

**Contracts**: Service [x]

```rust
pub enum MonitorChoice { Kept { .. }, At(PointPx), /// 窓の今の矩形。中心が入るモニタ、どこにも入らなければ重なる面積がいちばん大きいモニタ
    OfWindow(RectPx), /// 相手の矩形と重なる面積がいちばん大きいモニタ
    OfTarget(RectPx) }
pub enum MonitorPick { .., Overlaps, OfTarget }

/// 見切れの状態（相手の窓か矩形が変わったら `Clear` に戻す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipState { #[default] Clear, /// 見切れた。そのときのキャラクターの窓の DPI
    Clipped { dpi: u32 }, /// 見切れた後、違う DPI で収まって相手へ戻った
    Returned { clipped_dpi: u32 }, /// 行き来を止めている
    Held }

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SeatedOn { Target, Base }

pub struct SeatInput<'a> {
    // 今の欄のほかに
    pub target: Option<RectPx>,
    pub clip: ClipState,
    pub window_dpi: u32,
}
pub struct SeatOutcome {
    // 今の欄のほかに
    pub seated: SeatedOn,
    pub clip: ClipState,
}

/// 見切れか（全モニタを囲む矩形を `margin` だけ外へ広げて、窓の全体が収まるかを見る）。
pub fn is_clipped(frames: &[MonitorFrame], at: PointPx, size: SizePx, margin: Margin) -> bool;
/// 原寸の点を窓の大きさへ写す（四捨五入）。`mirrored` なら反対の端から測る。
pub fn scale_point(native: i32, native_len: u32, len: i32, mirrored: bool) -> i32;
```

- 今の計算の本体（既定の位置・比率・動かした位置・覚え直し）を、矩形を引数に取る内側の関数 1 つにまとめ、相手の矩形と基準の矩形の両方で呼ぶ。2 回目には、**1 回目の前の**比率と同じ原因を渡す。動かされた位置を覚えるときの比率は、実際に座る矩形の中の比率になる（要件 4.1）。
- 相手があるときのモニタは `OfTarget` で選ぶ。重なりが無ければ、矩形の中心からいちばん近いモニタにする。`MonitorPick::OfTarget` は置き換えの記録 `osuwari_monitor_replaced` の対象にしない。
- `target` が `None` のとき、`clip` は `Clear`・`seated` は `Base` を返し、位置・モニタ・比率は今と同じ値になる（要件 4.5・8.8）。

### placement・World の側

#### OsuwariSeat（足す分）

```rust
pub struct OsuwariSeat {
    // 今の欄のほかに
    /// 今の相手（書くのは osuwari_watch だけ）。
    pub target: Option<SeatTarget>,
    /// 直前に座れた窓（`--target=active`）。
    pub last_sat: Option<WindowId>,
    pub clip: ClipState,
    pub seated: SeatedOn,
}
```

- **始め**（要件 1.4）: `begin_osuwari` は、今の部品があれば `last_sat` を新しい部品へ写す。前の `target` も写すが、`osuwari_target_changed` の前後を比べるためだけで、同じ呼び出しの中で決め直す（`--target=fix` へ替えたときは、理由 `Fix` で相手が無くなったと残す）。`\![set,alignmenttodesktop,default]` で descript のお座りへ戻る時も指定し直しとして扱い、直前の窓を引き継ぐ。部品を据えた後、座らせる前に `acquire_osuwari_target(world, window)` を呼び、その場で相手を読む。知らせは待たない。`end_osuwari` は部品ごと外すので、直前の窓は忘れる。
- **位置の計算**: `place_osuwari` は部品の `target` を `SeatInput.target` に渡す。モニタは、相手があれば `OfTarget`、無ければ今の決まり。相手があった計算の後は `monitor` を `None` に戻す。相手が無くなった次の計算は、今ある「控えが無ければ窓の中心（ドラッグ中はカーソル）のモニタ」の道に入る。中心がどのモニタにも入らなければ、窓と重なる面積がいちばん大きいモニタにする（`MonitorChoice::OfWindow`・`MonitorPick::Overlaps`。置き換えの記録の対象にしない）。以後は控えが働く（要件 3.6）。
- **お座りの点**: 窓の部品 `ShownOsuwariPoint`（emo-present の型）があれば、書かれた軸を `scale_point` で今の窓の大きさへ写す。書かれていない軸と、部品の無い窓は、`CanonDefaultBasepos` の点のまま（上下に裏返しても下端・要件 8.2）。
- **台本の移動**: `clip` と `seated` も `SeatCommit` に載せ、比率と同じく書き込みが通った後に確定する。`SeatCommit` は計算したときの `target` も持ち、確定のときに部品の `target` と違っていれば `clip` と `seated` を書かない。時間をかけた移動の途中で相手が変わったとき、始めの状態で上書きすると、着いた後の座り直しが新しい相手を断るため（要件 5.9）。
- `osuwari_seat.rs` が書くのは `monitor`・`ratio`・`last_placed`・`clip`・`seated`、`osuwari_watch.rs` が書くのは `target`・`last_sat` と、相手が変わったときの `clip = Clear`。1 つの欄を書くファイルは 1 つにする（`clip` だけは、消すのが `osuwari_watch.rs`、進めるのが `osuwari_seat.rs`）。

#### OsuwariWatch

| Field | Detail |
|-------|--------|
| Intent | 知らせがあったフレームに相手を読み直し、見張りをそろえ、変わった窓を返す |
| Requirements | 1.8, 1.9, 1.11, 5.1, 5.2, 5.3, 5.4, 5.5, 5.6, 6.1, 6.2, 6.3, 6.5, 10.5 |

**Contracts**: Service [x] / State [x]

```rust
#[derive(Default)]
pub struct Retargeted {
    /// 相手か相手の矩形が変わった窓。
    pub windows: Vec<Entity>,
    /// 事実を読み直したフレームか（前後の順の確かめのきっかけ）。
    pub noticed: bool,
    /// 重なりの変化の知らせがあったフレームか（前後の順の確かめだけのきっかけ）。
    pub reordered: bool,
}

/// 見張りの状態（World に 1 つ）。
#[derive(Resource, Default)]
struct OsuwariWatch {
    searching: Vec<Entity>,
    plan: WatchPlan,
    /// 次の刻みで読み直す（探す窓の列が同じでも）。読み直しの始めに倒す。
    stale: bool,
    /// 口が無いことの記録を残した。
    unavailable_noted: bool,
    /// 始めの登録の失敗で相手を失った、ほかの窓。次の読み直しが `Retargeted.windows` に入れて返す。
    unseated: Vec<Entity>,
    failed: bool,
}

/// 席の相の前に 1 回呼ぶ。探すお座りが無ければ見張りを解いて戻る。
pub fn refresh_osuwari_targets(world: &mut World) -> Retargeted;
/// 始めたばかりの 1 つの窓の相手を、その場で決める（知らせの印は倒さない）。
pub(super) fn acquire_osuwari_target(world: &mut World, window: Entity);
```

`refresh_osuwari_targets` の手順:

1. `OsuwariSeat` を持つ窓のうち、`--target=fix` でなく、組の子でないものを集める（探す窓）。`take_notice` で 2 つの印を取り出して倒す。探す窓の列が前と同じで `facts` が立っていなければ、`order` を `reordered` に写して戻る。`look` は呼ばない。この比べで確保は起きない（要件 6.3・6.4）。
2. 探す窓が無ければ、空の計画で `watch` を呼んで全部を解き、戻る。別の吸着・シェルの切り替え・ゴーストの終了と切り替え・窓の破棄・組の子になったことは、どれも「探す窓の列が変わった」として同じ道を通る（要件 6.1・6.2）。
3. 印を倒した後に `look` で読み、探す窓を席の順・スコープの順に `pick_target` へ通す。`SeatLinks` は今の部品の相手から作り、1 つ選ぶごとに更新する。先に座っている窓が残り、後から座る窓が `LoopsBack` になる。同じフレームで互いを名指したときは、後の順の窓が断られる（要件 2.5）。窓の組の作り方が変わって戻る形になったときは、窓が追い合って動く知らせで次のフレームに選び直され、そこで止まる。
4. 全部の `watch` を合わせた計画で見張りをそろえる。新しい登録をしたら 3 をもう 1 回行う。
5. 相手の番号か矩形が変わった窓の部品を書き換え、`clip` を `Clear` に戻して `windows` に入れる。番号が変わった窓は `osuwari_target_changed` を 1 行残す。お座りの部品が在るのに探す窓の列に居ない窓（組の子になった窓）は、`target` を `None`・`clip` を `Clear` に戻す。古い相手が残ると、前後の順と自分に戻る相手の判定がその相手を読むため。この書き換えは、手順 2 で戻る前にも行う。

- `frame_system` では、結線のある席が 1 つも無いときの早い戻りより**前**で呼ぶ。最後のゴーストが終わったフレームでも見張りを解くため。アプリの終了では World の破棄で `Hook` が解ける。
- **失敗**（要件 6.5）: `watch` が `Err` を返したら、`error!` の `osuwari_watch_failed` を 1 行残し、`failed` を立て、全部の相手を無しにする。`failed` の間は登録をやり直さない。探す窓の列が変わったとき（お座りを始め直したとき）に 1 回だけやり直す。窓が消えただけのときは `Err` にならない（OtherWindowWatch の節）。
- `acquire_osuwari_target` は、始めた窓 1 つだけを `pick_target` へ通し、その窓の `watch` を今の計画に足す（ほかの窓の分は引かない）。そのうえで `failed` を倒し、`stale` を立てて刻みを起こす（`failed` が残っていると `stale` は読まれない）。次の `refresh_osuwari_targets` は全体の計画を作り直す。`searching` を空にする形は採らない。次の刻みの前に最後の探す窓が消えると、列が空のまま変わらず、見張りが残り続けるため。ほかの窓の変化の知らせは、印を倒さないのでそのまま次へ残る。登録に失敗したら、上の「失敗」と同じに扱い、始めた窓は相手なしで基準の矩形に座る。`stale` は立てず、`searching` を今の探す窓の列にそろえ、次の刻みがやり直しを重ねないようにする。ほかの窓も相手を失うので `unseated` へ入れ、その窓があるときだけ刻みを起こす。その場で座り直させないのは、時間をかけた移動と DPI の整合待ちの扱いが `refresh_osuwari_targets` の呼び手にあるため。
- 最大化・最小化・復帰では、最後の知らせの時点で枠と見え方が最後の値になっている（調べの 6）。枠が落ち着くまで次の刻みも読む仕組みは作らない。
- `--interval=` は読まない（要件 5.5）。

### runtime

#### OsuwariFollow

| Field | Detail |
|-------|--------|
| Intent | 相手の変化の座り直し・お座りの点の押し込み・前後の順の公開 |
| Requirements | 5.1, 5.9, 6.6, 7.6, 7.8, 7.10, 7.12, 8.5, 8.8 |

**Contracts**: Service [x]

```rust
/// 相 7 の隣。相手が変わった窓のうち席 `seat` のものを座り直させる。
pub(super) fn resit_retargeted(world: &mut World, seat: GhostSeatId, changed: &[Entity], in_flight: &mut dyn FnMut(Entity) -> bool);
/// 相 9（差し替え）の直後・相 10 の前。表示している面の点を窓の部品へ写す。
pub(super) fn push_osuwari_points<S: ShownRatioSource + ?Sized>(source: &S, seat: GhostSeatId, world: &mut World, in_flight: &mut dyn FnMut(Entity) -> bool);
/// 相 18（連鎖の解き直し）の直後。席の望む前後の順を出す。
pub(super) fn publish_beside(world: &mut World, seat: GhostSeatId, noticed: bool, reordered: bool);
```

- **座り直し**: 窓ごとに、動いていれば `in_flight`（`TimedWindows::defer_resnap`）で着いた後へ回す。DPI の整合待ちなら見送る。それ以外は `resit_osuwari(world, window, false, PlacementRoute::Resnap)` を呼ぶ。相手は部品に書いてあるので、見送った窓は、着いたフレームの `arrive`、移動を取り消した `finish_move`、待ちが解けたフレームの拡大率の相のどれかが新しい相手で置き直す。知らせを取りこぼす道は無い（要件 5.9）。ドラッグ中の窓は今の `resit_now` がドラッグの終わりへ回し、次のドラッグの知らせは新しい相手の矩形で収める（要件 5.8）。
- **お座りの点**: `ShownRatioSource::osuwari_point(scope)` が返す値を、前の部品と違うときだけ `ShownOsuwariPoint` に書く。面が点を書いていなくて部品も無ければ、何も付けない（要件 8.8）。面を隠した（`\s[-1]`）間は前の値を残す。
  - 値が変わったお座りの窓は、窓の大きさが表示の大きさと同じなら座り直す。違うなら、同じフレームの大きさの着地（相 11・14）が新しい点で 1 回だけ座り直させる。大きさと点が同時に変わっても、計算は 1 回で済む。
  - 動いている窓は印だけを付け、整合待ちの窓は部品だけを書く（上と同じ）。
  - 裏返し（`\![set,scaling]` の負の倍率）は、面の差し替えより後の相 15b で変わる。`frame/timed_look.rs` の `write_looks` が、タグの倍率が変わった窓の部品の `mirrored` だけを、窓をそろえる前に新しい倍率で書き直す（`mirror_osuwari_point`）。続く `rescale_windows` が新しい向きで 1 回だけ置くので、ここでは座り直させない。`push_osuwari_points` を使わないのは、表示層がまだ描いた時の倍率を返すため（要件 8.4）。
- **前後の順**（`desired_beside`）: 席のキャラクターの窓のうち、`target` があり `seated == Target` のものを集め、相手が同じ席の窓のものを除き、スコープ番号がいちばん小さい窓の相手と `--zorder=` を採る（要件 7.8・7.10）。除くのは、一式をまとめて動かすので、一式の中の窓を基準に置けないため。相手がほかのゴーストの窓なら、そのゴーストが採る相手へ、ゴーストを単位にたどる。自分に戻り、たどった中で自分の席の番号がいちばん大きければ、`target: None` を出す（要件 7.13）。1 体だけが譲るので、残りの順は両立する。`--zorder=` の組み合わせは見ない。A が B の窓 b の `front`、B が A の窓 a の `back` でも両立しない並びがあるため: a より奥に A のほかの窓があり、b より手前に B のほかの窓（バルーンなど）があると、B は一式を a の直下へ入れ、A は一式を b の直上、つまり B の窓の間へ入れる。すると B の手前の窓がまた a より手前に出る。どちらも自分の番では望みどおりになるので、重なりの知らせが届くたびに 2 体が書き合い続ける。一式は、席の全スコープのキャラクターとバルーンの窓。該当が無ければ `target: None` を出す。受け口に項目が無ければ何もしないので、座ったことの無いゴーストでは何も走らない。
- **きっかけ**（要件 7.12）: 内容が変わったときは `publish` が、次のどれかのときは `request_check` が確かめを頼む: `noticed`（前面の交代と相手の変化）・`WindowBandQueue` が空でない（`\v`・`\![set,windowstate,…]`）・`ZOrderChainPlan.dirty`（`\![set,zorder,…]`）。後ろの 2 つは、相 12・13 が同じフレームに積み、確定段が倒すので、この相からはまだ見える。どれも無く `reordered` だけのときは `request_order_check` で頼む。

### surfaces.txt から窓まで

| 段 | 場所 | 足すもの |
|---|---|---|
| 読み | `shell/osuwari_point.rs`・`decode.rs` | `read_osuwari_point(body, reading) -> Option<OsuwariPoint>`。キー `point.osuwaripos.x`・`.y` の値を `i32` で読む。ブレスの中で同じ軸が 2 回あれば後の値。読めない行は今ある `ShellIssue::UnreadableNumber`（見出しと行の原文）を 1 件積む（要件 8.7） |
| 登場順 | `model.rs` の `DefRef` | `OsuwariPoint { host: PointHost, point: OsuwariPoint }`。`PointHost` は `Surface(usize)` か `Append(usize)`。そのブレスの項目の直後に積む |
| 配り | `fold.rs` | 持ち主の見出しの番号を `expand_targets_with` で広げ、その時点で在る番号にだけ、軸ごとに上書きする（後に書いた値が勝つ・要件 8.9）。`surface.append` の存在の条件も、登場順に通すのでそのまま効く |
| 常駐 | `world.rs` | 資源 `OsuwariPoints(HashMap<u32, OsuwariPoint>)` と `EmoWorld::osuwari_point(id) -> Option<OsuwariPoint>`。`SurfaceMaster` は変えない |
| 照会 | `presenter/read.rs` | `EmoPresenter::shown_osuwari_point(target) -> Option<ShownOsuwariPoint>` |
| 窓 | `ShownOsuwariPoint`（窓の部品） | `OsuwariFollow` が書き、`place_osuwari` が読む |

```rust
// areka-parsers
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct OsuwariPoint { pub x: Option<i32>, pub y: Option<i32> }

// areka-emo-present
#[derive(Component, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShownOsuwariPoint {
    /// 面の原寸。
    pub native: (u32, u32),
    /// 原寸の点（書かれていない軸は `None`）。
    pub x: Option<i32>,
    pub y: Option<i32>,
    /// 横・縦に裏返しているか（タグの倍率が負）。
    pub mirrored: (bool, bool),
}
```

- **拡大率を渡さない**: 窓の大きさは「原寸 × DPI × 表示倍率 × タグの倍率」なので、点は `窓の大きさ ÷ 原寸` で写せる（要件 8.3）。倍率だけが変わったときは、点の部品を書き直さなくても、大きさの変化の一本道が新しい大きさで計算する。時間をかけた倍率の変化の途中も同じである。倍率の丸めを 2 か所に持たない。
- **どの面の点か**: `current_surface_id`（表示を命じられた面）で引く。`base` のコマで替わった面 `shown_base` は使わない（要件 8.10）。
- **Surface に欄を足さない理由**: `Surface`・`SurfaceAppend`・`Shell` は構造体を直に書いている所が 4 つのクレートの試験にあり、その中に `element-transform-draw` の持ち分の `plan_test_support.rs` が入る。`DefRef` は `#[non_exhaustive]` なので、値を足しても直す所が `fold.rs` だけで済む。

## Data Models

状態はすべて UI スレッドの World にあり、保存しない。

| 状態 | 置き場 | 書き手 | 消えるとき |
|---|---|---|---|
| 相手・直前の窓 | `OsuwariSeat`（窓） | `osuwari_watch.rs` | お座りを止めた・窓が消えた |
| 見切れの状態・どちらに座っているか | `OsuwariSeat`（窓） | `osuwari_seat.rs`（消すのは `osuwari_watch.rs`） | 同上 |
| 探す窓の列・見張りの計画・失敗の印 | `OsuwariWatch`（資源） | `osuwari_watch.rs` | World と一緒 |
| OS の登録 | `OtherWindows`（NonSend） | `other_window_watch.rs` | 計画から外れた・World の破棄 |
| 知らせの 2 つの印・見張る窓の番号 | `thread_local!` | 知らせの関数・`watch`・`take_notice` | プロセスの終了 |
| 望む前後の順 | `WindowBesidePlan`（資源） | `osuwari_follow.rs` が出し、系が消す | 相手なしの戻しが済んだ・窓が消えた |
| お座りの点 | `ShownOsuwariPoint`（窓） | `osuwari_follow.rs` | 窓と一緒 |

## OS の口と unsafe の不変条件

束縛に足す名前: `SetWinEventHook`・`UnhookWinEvent`・`HWINEVENTHOOK`・`WINEVENTPROC`・`WINEVENT_OUTOFCONTEXT`・使う `EVENT_*`・`OBJID_WINDOW`・`OBJID_CLIENT`・`CHILDID_SELF`・`DwmGetWindowAttribute`・`DWMWA_EXTENDED_FRAME_BOUNDS`・`DWMWA_CLOAKED`・`InternalGetWindowText`・`GetCurrentProcessId`・`OpenProcess`・`PROCESS_QUERY_LIMITED_INFORMATION`・`QueryFullProcessImageNameW`（`CloseHandle`・`GetDesktopWindow` は既にある）。`unsafe` を綴る新しいファイルは `other_window.rs` と `other_window_watch.rs` だけで、`window_beside.rs` は `window_band.rs` と `other_window.rs` の安全な関数を使う。

| `unsafe` の場所 | 頼る不変条件 |
|---|---|
| 窓の読み（`IsWindow`・`GetWindow`・`IsIconic`・`GetClassNameW` ほか） | 渡すのは窓の番号と、呼び出しの間だけ生きるスタックの入れ物と、その長さ。消えた番号には OS が失敗か 0 を返す。番号が別の窓に使い回されても、読むだけなので壊すものは無く、事実は読むたびに取り直す |
| `DwmGetWindowAttribute` | 渡す入れ物の型と大きさが属性と合う（枠は `RECT`、隠れは `u32`）。失敗の値なら入れ物を読まない |
| `InternalGetWindowText` | 渡す長さは入れ物の長さ以下。返った長さの範囲だけを読む |
| `OpenProcess`・`QueryFullProcessImageNameW`・`CloseHandle` | 開く権限は `PROCESS_QUERY_LIMITED_INFORMATION` だけ。取っ手が空なら使わない。開いた取っ手は同じ関数の中で、読みの成否によらず 1 回だけ閉じる。渡す長さは入れ物の長さで、成功したときに返った長さの範囲だけを読む。プロセスの番号が使い回されても、読むだけなので壊すものは無い |
| `SetWinEventHook` | 知らせの関数は `'static` の `extern "system" fn`。呼ぶのは UI スレッドで、`WinApp` がメッセージの待ちを回す。知らせは登録したスレッドに届く（Learn）。スレッドに絞る登録では、番号 0 を渡す前に断る |
| `UnhookWinEvent`（`Drop`） | 登録と同じスレッドで 1 回だけ呼ぶ。`Hook` は `!Send`（生のポインタを持つ）で、`OtherWindows` は NonSend なので、UI スレッドの外へ出ない。`Hook` は複製できない |
| 知らせの関数 | 引数のポインタを辿らない。触る状態は `thread_local!` の `Cell` と `try_borrow` だけで、panic しない。`GetDesktopWindow` は引数が無く、返る番号は比べるだけに使う。トップレベルの窓かは `GetAncestor(GA_PARENT)` で見分ける（値だけを渡し、もう無い窓なら 0 が返る） |

**入れ子の呼び出し**: 知らせの関数は、World を借りている最中にも呼ばれうる（刻みの中で別のスレッドの窓へメッセージを送って待つ間など）。World に触れないので、借用の衝突は起きない。見張る窓の列が書き換え中で借りられないときは、関わる知らせとみなして `facts` の印を立てる。余分な読み直しが 1 回増えるだけで、取りこぼさない。`watch` は列の書き換えと OS の呼び出しを分け、列を借りたまま OS を呼ばない。

## Error Handling

### Error Strategy

| 起きたこと | 扱い | 記録 |
|---|---|---|
| 知らせを登録できない | 相手なしとして基準の矩形に座る（6.5） | `error!` `osuwari_watch_failed`（知らせの番号・コード） |
| 見た目の枠が読めない | その窓を座れない窓にする（2.6） | 相手が変わったときの行の理由 |
| 実行ファイルの名が読めない | クラス名が `SHELL_CLASSES` に在る窓なので、`active` ではシェルの窓とする | `warn!` `other_window_exe_unreadable`（窓の番号・クラス名・コード） |
| 登録の解除に失敗 | 続ける。届いた知らせは絞り込みで落ちる | `warn!` |
| 窓を挿入位置に置けない（管理者のプロセスの窓・消えた窓） | `front` は帯の書き方に替える。`back` は順を変えず、重なりの変化のほかのきっかけまで待つ。ただし、最前面でない相手へ移って自分の窓が最前面に残っているときは `Band(Leave)` だけを書く（7.6） | `warn!` `window_beside_failed`（「望みの順にならなかった」の印が倒れていた項目だけ） |
| 書いた後の順が望みと違う | 書き直さない。重なりの変化のほかのきっかけで直す | `warn!` `window_beside_unsettled`（同じ印が倒れていた項目だけ。`After` が断られた巡には残さない） |
| `point.osuwaripos` の値が読めない | その行だけ無視（8.7） | `warn!`（見出しと行の原文） |

### Monitoring

実機の確かめと不具合の追跡は、次の行で行う（要件 10.5）。窓の題名はどの行にも書かない。

| event | 水準 | いつ | 欄 |
|---|---|---|---|
| `osuwari_target_changed` | info | 相手が決まった・替わった・無くなった（1 回 1 行） | `seat`・`ghost`・`scope`・`hwnd`（無ければ `-`）・`reason`・枠 |
| `osuwari_seated` | info | 相手・基準のどちらに座るか、見切れの状態が変わった（相手の番号だけの変化は `osuwari_target_changed` が残す。相手が動いて付いて行くだけでは残さない） | `scope`・`on`（target／base）・`clip`・相手の矩形・窓の左上と大きさ |
| `window_beside_applied` | debug | 前後の順を書いた | 鍵・側・相手の番号・書き方・書いた窓の数 |

`osuwari_no_target_search` は無くす（相手を探すようになるため）。

## Testing Strategy

### 純粋な関数のテスト（窓の事実を注入する）

- `pick_target`: 前面が座れる・座れないときの直前の窓・どちらも無い・前面が自分のゴースト（1.1〜1.3）。`@文字列` の大文字と小文字・重なりの順・座れない窓を飛ばす（1.5）。`#数値` の当たりと外れ（1.6・1.7）。
- `unsittable`: 理由の全部と、名指しで 2.2・2.3 の除外が外れること、タスクバーが `active` で座れること（2.1〜2.6）。`SHELL_CLASSES` の全部の組、同じクラス名で実行ファイルが違う窓（`SystemSettings.exe`・`ApplicationFrameHost.exe`）が座れること、実行ファイルの名が読めない窓、隠れているシェルの窓が `Shell` になること（2.3）。
- 自分に戻る相手（2.5）: 互いに座り合う 2 つ・3 つの窓、自分の窓、自分のバルーン、組の子を通って親に戻る形は断る。A の `\0` が B の `\1`・B の `\0` が A の `\1` に座る形と、`\1` が同じゴーストの `\0` に座る形は許す。先に座っていた窓が残ること。
- 見張る窓: 最小化中の直前の窓と当たる窓が入り、シェルと自分の窓ともう無い窓が入らないこと。直前の窓が閉じたら忘れること（5.4・6.4）。
- `seat_position`: 正典の相手に座る 5 行と見切れの 4 行（3.2・4.8）。比率 0.5 の 2 つの相手（3.4）。見切れでの比率の覚え直し（4.1）。`--margin=` の 4 辺の境目と `--noclip`（4.3・4.4）。相手なしで今の結果と同じ値（4.5）。
- `ClipState`: 状態の表の全部の行。大きさの違う 2 つの DPI を交互に渡して 1 往復で止まること、3 つの DPI を「見切れ・見切れ・収まる」の順に繰り返しても止まること、200% のモニタから 100% のモニタの窓へ移って収まるときは相手に座ること、DPI が同じで大きさだけ変われば相手へ戻ること、相手が変われば解けること（4.6・4.7）。
- `scale_point`: 等倍・200%・負の倍率・端の値（8.3・8.4）。
- `decide_beside`: 決まりの表の全部の行。間に見えない窓と自分の別の窓が居る `back`・最前面の相手・「常に手前」（7.1〜7.7）。
- `is_relevant`: カーソル・ポインタ・子の窓・見張っていない窓の知らせが落ちること（6.4）。重なりの変化は、デスクトップの窓の `OBJID_CLIENT` だけが通ること（7.12）。
- surfaces.txt の読みと配り: 両方のブレス・範囲の見出し・後勝ち・無い番号への追記・読めない値（8.1・8.7・8.9）。

### World を使うテスト（偽の `OtherWindowPort`）

- 始めた呼び出しの中で相手の位置に座ること。指定し直しで直前の窓を引き継ぎ、止める・シェルの切り替えで忘れること（1.3・1.4）。
- 登録の増減: `fix` と組の子では登録 0。2 つのお座りの片方を止めても残り、最後の 1 つで 0 に戻ること。止める道は、別の吸着・シェルの切り替え・窓の破棄・ゴーストの終了の 4 つ（6.1・6.2）。
- 知らせの無いフレームと、重なりの変化だけのフレームで `look` が 1 回も呼ばれないこと（6.3・6.4）。登録した後の読み直しで、間の変化を拾うこと。座っている窓を閉じてデスクトップが前面になったとき、見張る窓が空になり、`failed` が立たず、基準の矩形に座ること（5.3）。
- 登録の失敗で相手なし・`error!` 1 行・やり直しは始め直しのときだけ（6.5）。
- 時間をかけた移動の途中と DPI の整合待ちの途中に相手が動き、着いた・解けたフレームで新しい相手に座ること。始めが `Held` だった移動でも同じこと（5.9）。ドラッグ中に相手が変わること（5.8）。
- 点だけの変化で座り直すこと、大きさと点が同時に変わって位置の計算が 1 回であること、点を書いていないシェルで部品が付かず位置が今と同じこと（8.5・8.8）。
- 座っていた窓が組の子になると、相手が消え、前後の順が戻ること（6.1・7.6）。
- 前後の順の公開: 互いに座り合う 2 体で席の番号の大きい方だけが譲り、確かめを繰り返しても書き込みが続かないこと、同じゴーストの窓に座るスコープを飛ばして次のスコープを採ること（7.8・7.13）。小さいスコープ・見切れ・相手なしへの戻し・各きっかけ（7.6・7.8・7.10・7.12）。
- `OtherWindows` を据えない World で、今あるお座りのテストがそのまま通ること（10.4）。

### 帯の偽の OS と、テストが作る実の窓

- 偽の OS（`window_band_test_support.rs` の `band_double`。機能 `test-support` で `areka-runtime` のテストからも使う）: 書く順・挿入位置・旗・失敗のときの替え方・隠れた窓を出した巡の確かめ・鎖が変わった巡の 2 回目の確かめ・望みの順にならなかった項目を重なりの変化だけでは確かめ直さないこと・`back` の挿入位置が断られて自分の窓が最前面に残っていれば `Band(Leave)` だけを 1 回書くこと・断られ続けても `window_beside_failed` が 1 行であること・`front` が帯の書き方で望みの順になった後は重なりの変化で確かめ直すこと（6.6・7.6・7.9・7.11・7.12）。
- 実の窓（`window_beside_real_tests.rs`）: テストが作った窓を相手にして、直上・直下・最前面の相手・戻しを測る。外の窓の有無に左右されないよう、自分の窓どうしの前後だけを主張する。

### 実機でしか確かめられないもの

- 「実機の調べと分かれ道」の 1〜7（結果は `research.md` の 11 章）。
- 正典の記述例 4 つ: メモ帳を前面にし、動かす・大きさを変える・最大化・最小化・閉じるを行い、`osuwari_target_changed`・`osuwari_seated`・`window_beside_applied` から読む。管理者として動く窓の結果も同じ記録から読む（10.5）。
- `front` で前面の窓をクリックした後と、`back` でゴーストをクリックした後の順。交代モードで出した最初の画面。

## Performance & Scalability

- 座っていないとき: 1 フレームに、`OsuwariSeat` を持つ窓が無いことの確かめが 1 回。OS の登録 0・確保 0。
- 座っているが何も動かないとき: 探す窓の列の比べと、お座りの点の比べだけ。OS に触らない。
- 重なりの変化だけのとき: 重なりの測り 1 回。窓の事実は読まない。
- 相手が動いている間: 1 フレームに `look` が 1〜2 回（2〜3 枚）と、重なりの測り 1 回。同じフレームの多数の知らせは 1 回にまとまる。
- `@文字列` のとき: 窓の出入りと題名の変化のフレームだけ、見えるトップレベルの窓を全部読む。

## 正典との差と対応表（要件 9）

- 改める行（今の行番号）: 144（お座りの点にはタグの倍率を掛ける・`--x=`・`--y=` には掛けない・根拠の実測はお座り位置を測っていないこと）・582（相手を探す）・583（`--origin=osuwari` の点）・585 と 587（見切れの余裕・相手があるときのモニタ）・591（`--noclip`）・592（きっかけに相手の変化を足す・`--interval=` の意味）。
- 管理者の窓の行に書くこと: `active`・`@`・`#` のどれでもほかの窓と同じに座り、付いて行く。`front` は効く。`back` の順だけは OS が断るので変わらない。根拠は `research.md` の 11 章と、仕上げの実機の確かめ。
- 足す行: 要件 9.3 の一覧のとおり。加えて、`back` の間に居る自分のプロセスの窓を数えないことと、同じゴーストのほかのスコープの窓に座れること。
- `sakura-script.toml` の 2 行（`\![set,alignmenttodesktop,方向]`・`\![set,alignmentondesktop,方向]`）の説明を改め、行は足さない。

## 残る性質

- 相手が areka の窓（ほかのゴーストや、同じゴーストのほかのスコープ）のときも、OS の知らせで付いて行く。相手を動かした刻みの後に知らせが届くので、付いて行くのは次の画面更新になる。要件 5.1 の「知らせを受けたフレーム」は満たす。2 つのキャラクターを同じフレームで一緒に動かすのは、窓の組（`sticky-window`）の役目である。

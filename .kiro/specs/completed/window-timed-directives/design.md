# 設計: window-timed-directives

## Overview

この設計は、キャラクターの窓の位置・倍率・透明度を時間をかけて変える 4 つの正典のタグ（`\![move]`・`\![moveasync]`・`\![set,scaling]`・`\![set,alpha]`）を、時間なし・`--time`・`--wait` で働かせる。使う人はゴーストの作者で、台本「席替え」のように窓を席から席へすべらせ、ふっと消して現し、大きくして戻す演出を正典のタグだけで書ける。

今は、`\![move]` の時間は無視され（最終位置へすぐ置いて `TimedMoveImmediate` の警告を残す）、ほかの 3 つは受け手が無い。この設計は次の 5 か所を足す。

- 台本の時刻: 待つ形の長さだけ `compile.rs` が時刻を進める。時間と待ち方の読み手は `areka-sakura` に 1 つだけ置き、受け口もそれを呼ぶ。
- 値の時間変化: 席ごとに dola の `DolaRuntime` を 1 つ持ち、`start_direct`・`stop_variable`・`conclude_tagged`・`value` だけで途中の値を求める。新しい補間の式は書かない。
- 窓への書き込み: 新しい相「時間つきの窓の相」が、位置の指令の相の直後で、同じフレームの時刻の値を窓・倍率・透明度へ書く。
- 倍率の掛け算: 表示層の描く倍率（DPI × 遊ぶ人の倍率）に、横と縦と符号を持つタグの倍率 `TagScale` を掛ける。`ScaleRatio` は変えない。
- 移動の終わりの知らせ: `OnMoveComplete` を kanade が送り、同期の `\![move]` の続きは、新しい区切り（`WaitForRelease`）で知らせの処理が済むまで止める。

### Goals

- 4 つの指令を時間なし・`--time`・`--wait`・`--easing`（と正典の `--ease`）で正典どおりに働かせる。
- 途中の値を、変化の始まりの時刻（合図の発火時刻）からの経過だけで決め、描く時刻の値で描く（1 フレーム遅らせない）。
- 倍率と透明度をゴーストが終わるまで保ち、`currentghost.scope(ID).scaling` に出す。タグの変化では `OnShellScaling`・`OnBalloonScaling` を送らない。
- `--event=`・`--async=` と `OnMoveComplete` を正典どおりに送る。
- 時刻を差し込む決定論の試験で、途中の値・続きの時刻・重ねたときの値・終わりの値・中断の値・知らせの中身を固定する。

### Non-Goals

- 速さの形の語彙・式・読み手（`element-animation-easing` の dola の側）。
- 遊ぶ人の倍率の設定と入口の画面（`shell-balloon-scale-setting`・`reactor-settings-window`）。
- 窓の位置の決まり（基準・参照点・吸い付き・お座り）の変更。
- 演劇の舞台の中のアクター・キーフレーム・`\![transition]`・`\![sound,wait]`・`\![wait,syncobject]`。
- `--option=force-overlap-events` と移動中の見切れ・重なりの判定（`overlap-offscreen-events`）。
- 読み手が台本を先へ進める働きそのもの（`talk-fast-forward`）。この spec は、進めたときに呼ぶ口だけを持つ。

## Boundary Commitments

### This Spec Owns

- 4 つの指令（`\![move]` の時間・`\![moveasync]`・`\![moveasync,cancel]`・`\![set,scaling]` の 3 つの形・`\![set,alpha]`）の引数のうち、時間・待ち方・速さの形・知らせの ID を読む読み手（`areka-sakura` の `timed` module）。
- 待つ形の長さだけ台本の時刻を進めることと、`--event=` つきの同期の `\![move]` の後ろに置く区切り `WaitForRelease`。
- 席ごとの値の時間変化の状態 `TimedWindows`（dola の runtime・移動中の窓・スコープごとのタグの倍率と透明度）。ゴーストが動いている間、タグの倍率と透明度の値はここが持つ。
- 新しい相「時間つきの窓の相」と、その相が窓の位置・表示層のタグの倍率・不透明度へ書く順。
- 表示層のタグの倍率 `TagScale`（横・縦・符号）を、描く・当たり判定・窓の大きさ・`scaling` の文字の 4 か所で掛けること。
- タグの倍率の変化（時間なし・時間つき・`--wait` つき）で `OnShellScaling`／`OnBalloonScaling` を送らないこと。
- `OnMoveComplete`（と `On` で始まる ID の名前の知らせ）の中身と送り方。
- 受け手の表（`CANONICAL_ROWS`）の 3 行と、時間の読み手が読むオプションの表 `TIMED_OPTIONS`。
- 網羅台帳の 7 行（`\![move]`・`\![moveasync]`・`\![moveasync,cancel]`・`\![set,scaling]` の 3 つの形・`\![set,alpha]`・`OnMoveComplete`）と `doc/COMPAT_ARCHITECTURE.md` §8 の行。

### Out of Boundary

- 行き先の計算（`compute_move_target`）・吸い付きとお座りの射影（`place_anchored`）・組の相方の動き方の決まり（`partner_target`）。この spec は今の口を呼ぶだけで、決まりを変えない。
- CSS のイージングの読み手と式（`dola::CssEasing`）。
- 遊ぶ人の倍率の値と、その変わりを畳む表示倍率の相（`display_scaling.rs`）の決まり。
- `ScaleRatio` の型と、それを使う配置の計算（`areka-placement` の約 10 ファイル）。
- 作者の座標（お座りの点・面の `move` のずれ・バルーンのずれ）を物理の画素に直す倍率 `ShownShellScale`。タグの倍率は含めない（設計の議論の決め 4）。
- 読み手が台本を先へ進める入口・既読スキップ・パラレルの流れ。
- 見切れ・重なりのイベント。

### Allowed Dependencies

- `areka-sakura` → `dola`（`CssEasing`・`TimeSpan`・`BarrierKind`）。`areka-runtime` を引かない今の向きを保つ。
- `areka-runtime` → `areka-sakura`（`timed` の読み手）・`dola`（`DolaRuntime`）・`areka-emo-present`（`TagScale`・表示層の口）・`areka-placement`（行き先・お座り・組の相方・窓の書き込み）・`areka-kanade` の `KanadeMsg`（`SessionHooks.kanade` 経由）。
- `areka-emo-present` → `wintf`（`LayoutScale`・`Visual.opacity`・`HitTest`）。
- `areka-kanade` → `areka-talk`（`TalkCommand`・`ReleaseHandle`）。
- `wintf` の変更は、負の `LayoutScale` の外接枠と描き方、自動の昇格の道に横・縦・符号を通すことだけ（下の wintf の項）。
- 禁止: `areka-sakura` から `areka-runtime` への依存、補間の式の手書き、`ScaleRatio` への符号や 0 の追加、毎フレームの値の比べによる知らせ。

### Revalidation Triggers

- `PositionCue` の腕の形（時刻・トークの番号・`MotionSpec` を持つ）が変わる。`parallel-visual-script`・`talk-fast-forward` は受け口の形を読み直す。
- `BarrierKind` に `WaitForRelease` が足され、`CuePlayerState` に腕が増える。`CuePlayer` の状態で分かれる呼び手（`drive.rs`・試験の足場）は読み直す。
- `DispatcherMsg`・`SakuraMsg` に `ReleaseWait` が足される。区切りを解く取っ手と札は、`areka-talk` の `ReleaseLine` で dispatcher の受け箱へ直に入れる（kanade の線を通らず、ほかの命令との順は約束しない）。`BootCueSink` に `bind_release_line` が足され、dispatcher が起動の時に受け口へ送り口を渡す。
- `AppliedScale` に `tag` の欄が足され、`ScaleChange` の比べがタグの倍率も見る。`scale_notice`・`ScopeScaleCells` を読む spec（`currentghost-property-others`・`balloon-dpi-switch-redraw`）は読み直す。
- wintf の `GlobalArrangement` が負の倍率でも左 ≦ 右の外接枠を持つ。wintf の当たり判定・描画面の大きさを読む呼び手は読み直す。
- wintf の `hit_test_ex` が、`Visual.is_visible` が `false` の Visual の部分木を、どの呼び手に対しても引かない。見えない Visual の子の当たりを当てにする呼び手は読み直す。
- wintf の自動の昇格の道（`RoundContext`）が、1 つの倍率でなく横・縦・符号を運ぶ。昇格の道を読む spec（`element-transform-draw`）は読み直す。
- `follow_sticky_move` に記録の段の引数が足される。
- `currentghost.scope(ID).scaling` の文字が横と縦で別の値・符号つきになりうる。

## Architecture

### 今の作り（調べた事実の要約）

- 台本の読み（`compile.rs`）は、汎用の `\!` を長さ 0 の合図にし、時刻を進めない。字と `\w` だけが `offset` を進める。前例 `choice_timeout_of` が汎用の `\!` の引数を compile で読む。
- 合図は `CuePlayer::tick` が発火時刻 `fire_time = origin + at` つきで全部の受け口へ配る。止めて再開する道は選択肢待ちの区切りだけで、`reanchor`・`shift_origin` の本番の呼び手はまだ無い。
- `MoveCueSink` は `Clone` の一括の実装でトークの番号を知らず、`PositionCue` は発火時刻を運ばない。`PositionCue` は mpsc で UI へ渡り、相 15（`run_move_drain_phase`）が `move_hold` を通して当てる。
- 本番で dola の runtime を刻む所はまだ無い。`DolaRuntime` は `Send` でなく、`RuntimeWiring`（NonSend の席の表に住む）に直に持てる。`value()` は最後に刻んだ時刻の値を返す。
- 描く倍率は `ScaleRatio`（正の既約分数・横縦共通）。wintf の `LayoutScale` は横と縦を別々に持つが、負の値を入れると外接枠が裏返り、描画面が作られず、当たりも外れる。
- 表示層は描く倍率が変わるたびに `ScaleChange` を積み、相 22 が表を書いて `OnShellScaling` を送る。
- シェルの描画面の当たり判定は `SurfaceAlpha`（入れ物の画素の α）で `Visual.opacity` を見ない。窓の当たり判定は窓の子孫を全部たどる。窓の直接の子には、描画面と文字の層の slot のほかに文字の箱の描画面（`emo-text-box-surface:*`・字の矩形のマスクで当たる）がある。描画面と slot の `HitTest` を `none()` にしても、字の矩形はクリックを受ける。

### 構成図

```mermaid
graph TB
    subgraph TalkThread
        Compile[compile scan]
        TimedReader[timed reader]
        Player[CuePlayer]
        MoveSink[MoveCueSink]
    end
    subgraph UiThread
        MoveDrain[move drain phase]
        MoveHold[move hold]
        TimedPhase[timed window phase]
        TimedCore[TimedWindows]
        DolaRt[DolaRuntime per seat]
        Placement[placement calls]
        Presenter[presenter TagScale opacity]
        ScaleNotice[scale notice phase]
        WintfLayout[wintf layout render hit]
    end
    subgraph KanadeThread
        Kanade[kanade move finished]
        Shiori[SHIORI]
    end
    Compile --> TimedReader
    MoveSink --> TimedReader
    Compile --> Player
    Player --> MoveSink
    MoveSink --> MoveDrain
    MoveDrain --> MoveHold
    MoveDrain --> TimedPhase
    TimedPhase --> TimedCore
    TimedCore --> DolaRt
    TimedPhase --> Placement
    TimedPhase --> Presenter
    Presenter --> WintfLayout
    Presenter --> ScaleNotice
    TimedPhase --> Kanade
    Kanade --> Shiori
    Kanade --> Player
```

- 選んだ形: 受け口は今の `MoveCueSink` に腕を足し（選び方の 1 か所を保つ）、時間の扱いは新しい相と新しいファイルに閉じる（research.md の案 C）。`drain_resnap.rs`（910 行）には振り分けの数行だけを足す。
- 依存の向き: `dola` → `areka-sakura` → `areka-runtime`、`wintf` → `areka-emo-present` → `areka-runtime`、`areka-talk` → `areka-kanade`。左の層は右を引かない。
- 守る今の形: 「イベントを送り、返った台本を再生する」の流れ。ベースウェアに新しいモードを足さず、区切りは台本の中の位置（`--event=` を書いた所）にだけ置く。
- steering の決まり: 時刻は dola の型で持ち、「今」はフレームの時刻 `FrameTime` から読む。描くのも当たり判定も GPU の道のまま（CPU の道を足さない）。

### 技術の表

| 層 | 使う物 | この spec での役目 | 注 |
|---|---|---|---|
| 値の時間変化 | dola（ワークスペースの版）`DolaRuntime`・`DirectRequest`・`CssEasing` | 途中の値・重ねたときの続き・止める・終わりへ飛ばす | 新しい依存なし。`DolaRuntime` を本番で刻む最初の使い手 |
| 台本 | `areka-sakura` の `compile`・dola の `CuePlayer` | 時刻を進める・区切り `WaitForRelease` | dola に区切りの腕を足す（破壊的変更・`#[non_exhaustive]` は付けない） |
| 描く・当てる | wintf の `LayoutScale`・`Visual.opacity`・`HitTest` | 横縦別・裏返し・不透明度・クリック透過 | wintf の外接枠と描き方を負の倍率に対応させる |
| SHIORI | `areka-kanade` | `OnMoveComplete` の NOTIFY／GET と、済んだ後の再開の指示 | 許可の表に `OnMoveComplete` を足す |

## File Structure Plan

### 新しく作るファイル

```
crates/areka-sakura/src/
├── timed.rs                    # 時間・待ち方・速さの形・知らせの ID の読み手（compile と受け口の両方が呼ぶ）
└── timed_tests.rs
crates/areka-runtime/src/
├── look_cue_args.rs            # \![set,scaling]・\![set,alpha] の値の読み手（時間の部分は timed を呼ぶ）
├── look_cue_args_tests.rs
└── frame/
    ├── timed_window.rs         # TimedWindows（席ごとの状態）と相の入口 run_timed_window_phase
    ├── timed_core.rs           # World に触れない中心: dola の変数の名前・始める・止める・刻む・終わりの判定
    ├── timed_core_tests.rs     # 時刻を差し込む決定論の試験（途中・重ね・止め・終わり・中断）
    ├── timed_move.rs           # 移動の始まり（行き先を 1 回決める）・途中の書き込み・着いた時の確定
    ├── timed_look.rs           # タグの倍率と透明度を表示層へ書き、窓の大きさをそろえる
    ├── move_complete.rs        # OnMoveComplete の中身を作り kanade へ渡す
    └── timed_window_tests.rs   # 相の単位の試験（World の足場・注入した FrameTime）
crates/areka-emo-present/src/
├── tag_scale.rs                # TagScale（横・縦・符号）と、大きさ・逆算・上限・文字の計算
└── tag_scale_tests.rs
crates/areka-kanade/src/schedule/
├── move_complete.rs            # MoveFinished を受けて NOTIFY／GET を送り、済んだら取っ手で区切りを解く
└── move_complete_tests.rs
crates/areka/src/runtime_tests/
└── timed_window_integration_tests.rs  # 台本から窓までの通しの試験（注入した時刻）
```

### 変えるファイル

- `crates/dola/src/cue/command.rs` — `BarrierKind::WaitForRelease` を足す。
- `crates/dola/src/cue/runtime.rs` — `CuePlayerState::WaitingForRelease`・`CuePlayer::resolve_release(at)`（先に届いた解きを覚える・起点を動かす）。
- `crates/areka-sakura/src/compile.rs` — 汎用の `\!` の腕で `timed_directive_of` を呼び、待つ長さを合図の `duration` に入れて `offset` を進め、`--event=` つきの同期の `\![move]` の後ろに `WaitForRelease` を置く。
- `crates/areka-sakura/src/contract.rs`・`drive.rs` — `SakuraMsg::ReleaseWait { talk_id, at }` を受けて区切りを解く。
- `crates/areka-sakura/src/lib.rs` — `timed` の公開。
- `crates/areka-talk/src/lib.rs` — `ReleaseLine` と `ReleaseHandle`。`ReleaseHandle::release(at)` が `ReleaseLine` で `DispatcherMsg::ReleaseWait` を dispatcher の受け箱へ入れる。
- `crates/areka-ghost/src/dispatcher.rs` — `ReleaseWait` を話しているトークへ中継する。
- `crates/areka-runtime/src/move_cue.rs` — `PositionCue` の腕（`Move` に `MotionSpec`・`MoveMode`・`CueStamp`、新しい `MoveCancel`・`SetScaling`・`SetAlpha`）。`MoveCueSink` を手書きの `BootCueSink` にしてトークの番号を持たせ、`moveasync`・`set,scaling`・`set,alpha` の腕を選ぶ。
- `crates/areka-runtime/src/move_cue_args.rs` — `--time`・`--easing`・`--ease`・`--event`・`--async` を `timed` の読み手で読む。`TimedMoveImmediate` の腕を外す。`moveasync,cancel` を読む。
- `crates/areka-runtime/src/move_cue_place.rs` — `apply_move_directive` を `resolve_move_destination`（行き先を求める）と `land_move`（書いて確定して随伴させる）に分ける。瞬時の働きと `move_applied` の記録は変えない。
- `crates/areka-runtime/src/frame.rs` — 相 15 の後に `run_timed_window_phase` を足す。
- `crates/areka-runtime/src/frame/wiring.rs` — `RuntimeWiring` に `timed: RefCell<TimedWindows>` を足す。
- `crates/areka-runtime/src/frame/drain_resnap.rs` — 当てる準備のできた新しい腕を `TimedWindows` へ渡す（数行）。瞬時の `Move` の前に、書く軸の移動を止める。
- `crates/areka-runtime/src/frame/move_hold.rs` — 新しい腕の触るスコープ。区切りを解く責めを持つ合図は「トークの終わり」の代わりに「合図の終わりの時刻」で放す。
- `crates/areka-runtime/src/frame/scale_notice.rs` — 表の書き込みにタグの倍率を含める。知らせの比べと References は今の `ratio` のまま（タグの倍率を見ない）で、試験を足す。
- `crates/areka-runtime/src/frame/switch.rs` — シェルの切り替えの終わり（`finish_shell`）で `TimedWindows::on_shell_switched` を呼ぶ。
- `crates/areka-runtime/src/frame/work_area_sync.rs` — 移動中の窓を沿わせ直しから外し、着いた後に回す印を付ける。
- `crates/areka-runtime/src/balloon_visibility_phase.rs` — `UserBreak` を畳むとき、見えているトークの番号を `TimedWindows` へ渡す。
- `crates/areka-runtime/src/scope_scale.rs` — タグの倍率の表と、`scaling_text(ratio, tag)`。
- `crates/areka-runtime/src/consumer_ledger.rs`・`consumer_ledger_test_support.rs` — 3 行と `TIMED_OPTIONS`。
- `crates/areka-placement/src/follow/sticky_follow.rs` — `follow_sticky_move` に記録の段（途中・最後）を渡す引数。
- `crates/areka-placement/src/basepos.rs`・`follow/window_move.rs` — シェル原点を留める左上の計算（`top_left_keeping_origin`・`MirrorX`）と、位置の決め方を選べる `resize_window_by(…, ResizeRule)`。`resize_window_to` は `ResizeRule::Anchor` で呼ぶだけになる。
- `crates/areka-runtime/src/frame/rescale.rs`・`dpi.rs` — `RescaleWindow` に `rule` を持たせ、キャラ窓の大きさのそろえ直しへ渡す。`ResizeRule::KeepOrigin` の窓では連鎖の解き直しを武装しない。
- `crates/areka-emo-present/src/presenter/{hub,target,show,refresh,read,hit,scale_change}.rs`・`mount.rs` — `TagScale` と不透明度を目標に持ち、描く・大きさ・逆算・比べ・記録に掛ける。`mount` に不透明度と当たりの入切の口。
- `crates/areka-emo-present/src/scale.rs` — タグの倍率を含めた合計の上限の計算。
- `crates/areka-session/src/ghost_session_scope_scale.rs` — `scaling` の文字にタグの倍率を掛ける。
- `crates/areka-kanade/src/msg.rs`・`schedule/events.rs`・`actor.rs` — `KanadeMsg::MoveFinished`・許可の表の `OnMoveComplete`。
- `crates/areka-kanade/src/actor_move_complete.rs`・`actor_move_complete_tests.rs`（新しい） — `MoveFinished` を入力へ写し、往復の後に区切りを解く口。
- `crates/areka-kanade/src/request_origin.rs` — `EventId::MoveComplete` の出どころ。
- `crates/areka-ghost/src/sink.rs` — `BootCueSink::bind_release_line`（既定は何もしない）。
- `crates/areka-runtime/src/balloon_visibility_decision.rs` — 利用者の中断ごとに、そのとき出ていた台詞のトークの番号を返す。
- `crates/areka-placement/src/display_scaling.rs` — `balloon_linked(scope)`（バルーンがシェルの倍率に連動するか）。
- `crates/areka-placement/src/follow/osuwari_seat.rs` — `follow_sticky_move` に `StickyStep::Final` を渡す。
- `crates/wintf/src/ecs/layout/arrangement.rs` — 負の倍率でも外接枠を左 ≦ 右・上 ≦ 下にそろえる。
- `crates/wintf/src/ecs/graphics/systems/render.rs` — `replay_transform` で負の倍率の軸に平行移動を足し、描画面の中で裏返して描く。
- `crates/wintf/src/ecs/layout/metrics.rs` — 負の倍率と 0 の倍率の扱いを型の説明に書く。
- `crates/wintf/src/ecs/layout/hit_test/mod.rs`・`ecs/common/tree_iter.rs` — `DepthFirstReversePostOrder::next_where` で、見えない Visual の部分木を当たり判定から外す。
- `crates/wintf/src/ecs/graphics/composite.rs`・`visual/draw/diff.rs`（`diff_tests.rs`） — 描画面の変換を拡大の 2 つの値でなく行列（拡大と裏返しのずらし）で持ち、比べる。
- `crates/wintf/src/ecs/graphics/visual/systems.rs`・`visual/promotion_shape.rs`・`visual/draw/builder.rs` — 自動の昇格の道の `RoundContext.scale`（今は `scale_x()` 1 つ）を横・縦・符号の 2 つの値にし、`Matrix3x2::scale(sx, sy)` と裏返す軸の平行移動で描く。
- `doc/ukadoc-coverage/ledger/sakura-script.toml`・`shiori.toml`・`doc/COMPAT_ARCHITECTURE.md` §8。

## System Flows

### 待つ `\![move]` に `--event=` を書いたとき

```mermaid
sequenceDiagram
    participant C as compile
    participant P as CuePlayer
    participant S as MoveCueSink
    participant U as timed window phase
    participant K as kanade
    participant H as SHIORI
    C->>P: move cue duration d and offset plus d
    C->>P: WaitForRelease barrier at offset
    P->>S: move cue fire time t
    S->>U: PositionCue Move with stamp
    U->>U: start x y transitions from t to t plus d
    P->>P: reach barrier and wait
    U->>U: frame time reaches t plus d and write end position
    U->>K: MoveFinished complete release
    K->>H: NOTIFY OnMoveComplete
    H-->>K: done
    K->>P: ReleaseWait talk id and time
    P->>P: reanchor origin and play the rest
```

- `--event=` が無い同期の `\![move]` は区切りを置かない。台本の続きは `t + d` に、時刻を進めただけで再生される。
- 解きが区切りより先に届いたとき（瞬時の移動で UI が先に知らせを済ませたなど）は、`CuePlayer` が覚え、区切りに着いた時点で解く。解いた時刻が区切りの時刻より後のときだけ起点を動かす。

### 1 つの値の変化の状態

```mermaid
stateDiagram-v2
    [*] --> Idle
    Idle --> Running: timed command
    Running --> Running: same value timed command restarts from current value
    Running --> Idle: length elapsed
    Running --> Idle: instant command on same value
    Running --> Idle: cancel or drag stops at that time
    Running --> Idle: user break or fast forward concludes to end
    Running --> Idle: shell switch
```

- 位置の変化は軸ごと（x・y）に持つ。片方の軸だけを書いた指令は、書いた軸だけを始め直し、もう片方の軸は前の長さと形のまま続く。
- シェルの切り替えでは、位置は止め、倍率と透明度は終わりへ飛ばす。ゴーストの終わりでは状態ごと捨てる。

### 1 フレームの中の順

1. 相 5・6（DPI・表示倍率）: 遊ぶ人の倍率と DPI を表示層へ渡す。タグの倍率は目標に残っているので、新しい倍率に掛け直される。
2. 相 7: 作業領域が変わったら沿わせ直す。移動中の窓は外し、`resnap_after_arrival` の印を付ける。
3. 相 10: `UserBreak` を畳むとき、見えているトークの番号を `TimedWindows` に渡す。
4. 相 15: 位置の指令を `move_hold` に通して当てる。時間つきの腕と `cancel`・`set,scaling`・`set,alpha` は `TimedWindows` の受け付けの列へ入れる。瞬時の `\![move]` は、書く軸の変化を合図の時刻で止めてから今の道で当てる。
5. 新しい相 15b（時間つきの窓の相）: 受け付けの列を発火時刻の順に変化へ直す → 中断・先へ進めた分を終わりへ飛ばす → ドラッグの始まった窓の移動を止める → `DolaRuntime::tick(FrameTime)` → 値を読んで窓・表示層へ書く → 終わった変化を確定して知らせを作る。
6. 相 16〜18: 面の `move` のずれと連鎖が、書いた位置に続く。
7. 相 22: 表示層の `ScaleChange` を表へ書く（タグの倍率を含む）。知らせは今どおり `ratio` の文字が変わったときだけ送るので、タグの倍率だけの変化では送らない。

## 設計の段で決めた事項（research.md 9 章の 10 項と 16 章）

| 項 | 決め | 理由 |
|---|---|---|
| 1 dola の runtime の持ち方 | 席ごとに `DolaRuntime` を 1 つ、`RuntimeWiring` の `TimedWindows` に持ち、相 15b の中で `tick(FrameTime)` を呼ぶ。変数の名前はスコープごとに決まった 5 つ（`w{scope}.mx`・`w{scope}.my`・`w{scope}.sx`・`w{scope}.sy`・`w{scope}.alpha`）。走っている間は `TickWaker::new().wake()` で次のフレームを起こす | 刻む時刻と値を書く時刻を同じ相の中でそろえられ、ほかの席の相と刻みが混ざらない。印（トークの番号）で終わりへ飛ばすのも席の中で閉じる。名前は使ったスコープの数 × 5 で頭打ちになり、`held_values` は伸び続けない。席が降りると状態ごと落ちる |
| 2 待つ長さの読み手 | `areka-sakura` の `timed::timed_directive_of` 1 つ。compile と受け口（`move_cue_args`・`look_cue_args`）の両方が呼ぶ | 台本が待つ長さと窓が動く長さが食い違わない。`areka-sakura` は `areka-runtime` を引かない向きのまま |
| 3 倍率の途中の窓の大きさ | 毎フレーム、表示層の描く倍率と窓の大きさを途中の値にそろえる（遊ぶ人の倍率が変わったときと同じ道 `rescale_windows`）。窓の位置の決め方だけは違い、シェル原点を留める（項 11） | 窓より大きく描けないので、途中を絵だけで拡げると拡げる向きで絵が切れる。SSP も途中で窓の矩形が変わる（research.md 8 章）。お座りの途中の座り直し（11.2）もこの道で起きる。重さは性能の確かめで測る（Performance） |
| 4 変化の始まりの時刻 | 合図の `fire_time`。`move_hold` で預かった合図を放したときも `fire_time` から数え、放した時点で長さが過ぎていれば終わりの値に置く | 台本の時刻と窓の時刻がそろう。待つ形の台本はもう `fire_time + d` へ進んでいる |
| 5 `apply_move_directive` の分け方 | `resolve_move_destination`（基準を解く → `compute_move_target` → `place_anchored(…, Script)` まで。窓へ書かない）と `land_move`（書く → `commit_osuwari_move` → `ScriptPlaced` → `rebase_shift_axes` → `move_applied` → 組の相方）。`apply_move_directive` は 2 つを続けて呼ぶだけになり、瞬時の働きと記録の欄は変えない | 時間つきの移動は、行き先を始まりに 1 回だけ求め（1.4）、確定は着いた時に 1 回だけ行う（11.1） |
| 6 タグの倍率と知らせ | タグの倍率の変化では `OnShellScaling`・`OnBalloonScaling` を送らない。相 22 は `ScaleChange` を表へ書き（タグの倍率を含む）、知らせは今の `plan_scale_notices` のまま `percent_text(ratio)`（DPI × 遊ぶ人の倍率）の前後で決める。遊ぶ人が表示倍率を変えたときは、タグの倍率の変化の途中でも今どおり送り、References にタグの倍率を含めない | SSP 2.9.46 はタグの変化で送らない（research.md 14.2 の 5）。ukadoc は「シェル倍率が変更された際に発生」としか書かない。タグを書いたゴーストは変化を知っており、送ると SSP 向けのゴーストが思わぬ反応をする。比べがタグを見ないので、保留や止める仕組みが要らない |
| 7 負の倍率 | wintf の `LayoutScale` に負の値をそのまま入れ、wintf が外接枠を左 ≦ 右にそろえ、描画面の中で裏返して描く。ID の描き先は表示層が軸を裏返してから読む | 描画面の中身そのものが裏返るので、入れ物の画素の α の当たり（`SurfaceAlpha`）は何も変えずに裏返った絵に合う。WUC の変換で裏返す形は、読み戻しの α が裏返らず当たりがずれるので採らない |
| 8 DPI の違うモニタへまたぐ移動 | 行き先は始まりに決めた物理の座標のまま。相 5 が窓の大きさを今の位置でそろえ直した後、相 15b が途中の位置を書く（後の相が勝つ）。着いた時、移動の間に窓の大きさか画面の構成が変わっていたら、今の大きさで 1 回沿わせ直す（`reproject_char_window_at_current_size`） | 11.3 の「行き先まで動いてから沿わせ直す」と同じ扱いにそろう。`DpiSyncHold` の間は窓へ書かず（値の時計は進む）、外れたフレームにその時刻の値を書く |
| 9 起点の置き直し（`OriginMoved`） | 走っている変化の時刻は動かさない | 変化は配られた合図の発火時刻に結び付いた純粋な関数で、動かすと窓が戻る。まだ配られていない合図は新しい起点の時刻で配られるので、続きの変化は自然にずれる |
| 10 旧い位置の形に `--` の引数を混ぜたとき | 新しい記録は足さない。今の判定（`--` の引数が 1 つでもあれば名前付きの形）のまま、位置の欄はそれぞれ `MalformedArg` の警告で 1 行ずつ残る | 書かれた引数と捨てた理由は今の記録で分かる（12.1 を満たす） |
| 11 タグの倍率の窓の位置 | 窓の揃え方によらず、シェル原点を画面の同じ点に留める。キャラ窓の大きさをそろえる直前の左上と大きさから原点（左上＋基準位置）を読み、新しい大きさの基準位置を引いて左上を決める（`top_left_keeping_origin`）。毎フレーム整数のまま原点から求め直すので、途中の丸めが積もらない。揃え方の射影・可視性の守り・大きく育った浮いた窓の寄せ・連鎖の解き直しは当てない。基準位置は `CanonDefaultBasepos`（横は幅の半分・縦は下の辺）で、`point.basepos` を読む解き手が入ればその値を使う。横の倍率が負の間は基準位置の横を `幅 − x` に写す。縦は写さない。お座りの窓は 11.2 のとおり座り直す（座る点が位置を決める）。遊ぶ人の倍率・DPI・面の大きさの変わりは今の揃え方の決まりのまま（`ResizeRule::Anchor`） | SSP 2.9.46 は、瞬時の倍率では下に吸着した窓も浮いた窓も基準点（拡げた矩形の下の辺の中央）を画素まで保つ。時間つきでは 1 フレームごとの切り捨てで約 20 px ずれる（research.md 16 章）。areka はずれを写さず、毎フレーム原点から求める。上・左・右の吸着で辺を保つと、大きくするたびに足元が横や上下へ動く。横の裏返しで基準位置を写すと、裏返った絵の足元が原点の上に残る。縦を写すと下に吸着した窓が作業領域の下へ落ちる。基準位置を写すかどうかは SSP で測っていない |

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 名前付きの `--time` で動かす | TimedReader・MoveArgs・TimedMove・TimedCore | `timed_directive_of`・`PositionCue::Move` | 待つ `\![move]` |
| 1.2 | 旧い形の 3 つ目の欄 | TimedReader | `timed_directive_of`（位置の欄の表） | — |
| 1.3 | 時間 0・省略は瞬時 | MoveDrainDispatch | `apply_move_directive` | 1 フレームの順 4 |
| 1.4 | 行き先は始まりに 1 回 | TimedMove・MovePlaceSplit | `resolve_move_destination` | 1 フレームの順 5 |
| 1.5 | 着いた位置と記憶 | TimedMove | `arrive`・`finish_move` | 値の状態 |
| 1.6 | 組の相方も同じ時間・同じ量 | TimedMove・StickyFollow | `follow_sticky_move(…, StickyStep)` | — |
| 1.7 | `ignore-sticky-window` | TimedMove | `MoveDirective.ignore_sticky_window` | — |
| 2.1 | `\![moveasync]` は待たない | TimedReader・MoveSink | `MoveMode::Async` | — |
| 2.2 | 時間 0 は瞬時 | MoveDrainDispatch | `apply_move_directive` | — |
| 2.3 | `cancel` で止める・相方も | TimedCore・TimedMove | `PositionCue::MoveCancel`・`stop_variable` | 値の状態 |
| 2.4 | 止めた位置の記憶 | TimedMove | `cancel_move`・`finish_move` | — |
| 2.5 | 動いていなければ何もしない | TimedWindows | `TimedWindows::cancel_move`（`move_cancel_idle`） | — |
| 2.6 | ドラッグで止める | TimedWindows | `WindowDragging` の読み | 1 フレームの順 5 |
| 3.1 | 1 つの値の倍率 | LookArgs・TimedLook | `ScalingDirective` | — |
| 3.2 | 横縦別の倍率 | LookArgs・TagScale・Presenter | `TagScale`・`LayoutScale{x,y}` | — |
| 3.3 | 描く倍率 × タグの倍率 | TagScale・Presenter | `TagScale::layout_scale` | — |
| 3.4 | 遊ぶ人の倍率の掛け直し | Presenter | `PresentTarget.tag` | 1 フレームの順 1 |
| 3.5 | 当たり判定は同じ部分 | TagScale・PresenterHit | `TagScale::unscale_point` | — |
| 3.6 | どの揃え方でもシェル原点を留める | TimedLook・ResizeRule | `RescaleWindow.rule = ResizeRule::KeepOrigin` → `resize_window_by` | — |
| 3.7 | 負の倍率で裏返す | TagScale・WintfMirror | `LayoutScale` の負・`replay_transform` | — |
| 3.8 | 裏返しの当たり判定 | PresenterHit・WintfMirror | `TagScale::unscale_point` | — |
| 3.9 | 0 は見えずクリックも当てない | TagScale・Mount | `mount.set_hit_enabled`・表示の入切 | — |
| 3.10 | 合計の上限 400% | TagScale・PresenterScale | `cap_tag` | — |
| 3.11 | 途中も原点をずらさない・裏返しは基準位置を写す | TimedLook・ResizeRule | `top_left_keeping_origin`・`MirrorX` | 1 フレームの順 5 |
| 4.1 | 透明度 0〜100 | LookArgs・TimedLook・Mount | `mount.set_opacity` | — |
| 4.2 | 100 越えは 100 | LookArgs | `AlphaDirective`・`LookValue::Percent` | — |
| 4.3 | 負は変えない | LookArgs | `LookValue::Keep` | — |
| 4.4 | 0 はクリックを通す | Mount | `set_hit_enabled(false)` | — |
| 4.5 | 1 以上は今の当たり | Mount | `HitTest::surface_alpha()` のまま | — |
| 4.6 | バルーンに掛けない | TimedLook | 目標はシェルだけ | — |
| 5.1 | `--time` と位置の欄 | TimedReader | `timed_directive_of` | — |
| 5.2 | 省略・0・負はすぐ変える | TimedReader | `MotionSpec.duration = 0` | — |
| 5.3 | `--wait` は待つ | TimedReader・Compile | `TimedTiming::script_wait` | — |
| 5.4 | `--wait` 無しは待たない | TimedReader・Compile | `script_wait = 0` | — |
| 5.5 | 続きを長さだけ後ろへ | Compile | 合図の `duration`・`offset += d` | 待つ `\![move]` |
| 5.6 | 待たない形は時刻を変えない | Compile | `script_wait = 0` | — |
| 5.7 | 経過だけで決め描く時刻の値 | TimedCore | `start_direct(fire_time…)`・`tick(FrameTime)` | 1 フレームの順 5 |
| 5.8 | 終わりの値にぴったり | TimedCore | dola の自動の終わり・`finish_*` | — |
| 5.9 | 位置・倍率・透明度は独立 | TimedCore | 変数の名前の分け方 | — |
| 5.10 | スコープごとに独立 | TimedCore | 変数の名前の分け方 | — |
| 6.1 | 途中の値から向かい直す | TimedCore | `start_direct`（`from: None`） | 値の状態 |
| 6.2 | 時間なしの指令で終える | TimedCore・MoveDrainDispatch | `stop_variable` → 瞬時の書き込み | 値の状態 |
| 6.3 | 片方の軸だけの `\![move]` | TimedCore・TimedMove | 軸ごとの変数 | 値の状態 |
| 7.1 | 既定は等速 | TimedReader | `EasingChoice::Linear` | — |
| 7.2 | `--easing` の CSS の形 | TimedReader | `CssEasing::from_str` | — |
| 7.3 | 二重引用符の引数 | TimedReader（今の字句の読み） | — | — |
| 7.4 | element-animation-easing と同じ読み | TimedReader | `dola::CssEasing` | — |
| 7.5 | 読めない値は等速＋記録 | TimedReader・MoveSink | `TimedNote::UnreadableEasing` | — |
| 7.6 | 行き過ぎ・透明度の丸め | TimedCore | `DirectRequest.range`（透明度だけ 0..=100） | — |
| 7.7 | 旧い形に速さの欄を足さない | TimedReader | 位置の欄の表 | — |
| 7.8 | `--ease=` の 4 語・両方なら `--easing` | TimedReader | `TimedNote::EaseOverridden` | — |
| 7.9 | 独自のオプション | TimedReader・CompatDoc | — | — |
| 8.1 | `scaling` = 今の値 × タグ | ScopeScale・SessionScopeScale | `scaling_text(ratio, tag)` | — |
| 8.2 | 途中は途中の値 | ScaleNotice | 表を毎フレーム書く | 1 フレームの順 7 |
| 8.3 | タグの変化では送らない | ScaleNotice | `percent_text(ratio)` の比べ（タグを見ない） | 1 フレームの順 7 |
| 8.4 | 遊ぶ人の変更は今どおり送る | ScaleNotice | 今の `plan_scale_notices` | 1 フレームの順 7 |
| 8.5 | 前後が同じなら送らない | ScaleNotice | 文字の比べ | — |
| 8.6 | 交代モードで隠れている間は送らない | ScaleNotice | `events_withheld` | — |
| 8.7 | 連携の設定でバルーンにも掛け、知らせは送らない | TimedLook・ScaleNotice | `DisplayScaling::zooms`・`balloon_tag` | — |
| 9.1 | 倍率と透明度を保つ | TimedWindows・Presenter | `LookState`・`PresentTarget.tag` | — |
| 9.2 | 台本の終わりでも続ける | TimedCore | 終わりで印を飛ばさない | — |
| 9.3 | シェルの切り替え | TimedWindows・Switch | `on_shell_switched` | 値の状態 |
| 9.4 | ゴーストの終わりで捨てる | TimedWindows（`RuntimeWiring` と一緒に落ちる） | — | — |
| 9.5 | 隠れている間も時計を進める | TimedWindows | 相は隠れた席でも回る | — |
| 10.1 | 先へ進めたら終わりへ | TimedWindows | `conclude_talk(talk_id)` | 値の状態 |
| 10.2 | 中断も終わりへ | TimedWindows・BalloonVisibility | `note_user_break` | 1 フレームの順 3 |
| 10.3 | 飛ばしても同じ扱い | TimedMove・TimedLook | `finish_*` を同じ道で通す | — |
| 11.1 | お座りは着いた時に確定 | TimedMove | `commit_osuwari_move` を 1 回 | — |
| 11.2 | 倍率の途中も座り直す | TimedLook | `rescale_windows` → `resize_window_by`（お座りの窓は座り直す） | — |
| 11.3 | 画面の構成が変わっても行き先へ | TimedMove・WorkAreaSync | `resnap_after_arrival` | 1 フレームの順 2 |
| 12.1 | 読めない値は既定へ＋記録 | TimedReader・MoveArgs・LookArgs・MoveSink | `TimedNote`・`LookNote`・`MoveNote` | — |
| 12.2 | 知らないオプション | MoveArgs・LookArgs | `UnknownOption` | — |
| 12.3 | 窓が無いとき | TimedWindows | `warn!(timed_target_missing)` | — |
| 12.4 | メッセージボックスを出さない | 全部（記録だけ） | — | — |
| 12.5 | `TimedMoveImmediate` を外す | MoveArgs | `MoveNote` | — |
| 13.1 | 受け手のある指令として扱う | ConsumerLedger | `CANONICAL_ROWS` | — |
| 13.2 | 読むオプションの登記 | ConsumerLedger | `TIMED_OPTIONS` | — |
| 13.3 | 網羅台帳 | Ledger | `sakura-script.toml`・`shiori.toml` | — |
| 13.4 | §8 の行 | CompatDoc | `doc/COMPAT_ARCHITECTURE.md` | — |
| 13.5 | 決定論の試験 | Testing Strategy | 注入した `TimePoint`・`FrameTime` | — |
| 14.1 | ID つきの移動の終わりに 1 回 | TimedMove・MoveComplete | `KanadeMsg::MoveFinished` | 待つ `\![move]` |
| 14.2 | `On` で始まる ID | KanadeMoveComplete | `MoveCompleteNotice::event_name` | — |
| 14.3 | Reference0〜7 | MoveComplete | `MoveCompleteNotice` | — |
| 14.4 | `complete`／`canceled` | MoveComplete | `MoveResult` | — |
| 14.5 | 同期は NOTIFY・済んでから続き | Compile・CuePlayer・KanadeMoveComplete | `WaitForRelease`・`ReleaseHandle::release`・`DispatcherMsg::ReleaseWait` | 待つ `\![move]` |
| 14.6 | 非同期はふだんの GET | KanadeMoveComplete | `ShioriMethod::Get` | — |
| 14.7 | 捨てた移動は送らない | TimedWindows | `on_shell_switched`・席が降りる | — |

## Components and Interfaces

### 一覧

| Component | 層 | 役目 | Req | 主な依存 | Contracts |
|---|---|---|---|---|---|
| TimedReader | areka-sakura | 時間・待ち方・速さの形・ID を読む | 1.1, 1.2, 5.1〜5.6, 7.1〜7.9, 12.1 | dola `CssEasing`（P0） | Service |
| Compile | areka-sakura | 時刻を進める・区切りを置く | 5.3〜5.6, 14.5 | TimedReader（P0） | Service |
| ReleaseBarrier | dola・areka-sakura・areka-talk・areka-ghost | 区切りを解いて起点を動かす | 14.5 | CuePlayer（P0） | Service, State |
| MoveSink | areka-runtime | 4 つの指令を選び、時刻とトークの番号つきで UI へ渡す | 2.1, 12.1, 12.2 | TimedReader・MoveArgs・LookArgs（P0） | Event |
| MoveArgs | areka-runtime | `\![move]`・`\![moveasync]` の引数 | 1.1, 1.2, 2.1, 2.3, 12.1, 12.2, 12.5 | TimedReader（P0） | Service |
| LookArgs | areka-runtime | `\![set,scaling]`・`\![set,alpha]` の値 | 3.1, 3.2, 3.7, 4.1〜4.3, 12.1 | TimedReader（P0） | Service |
| MovePlaceSplit | areka-runtime | 行き先を求める口と書く口 | 1.3〜1.5 | areka-placement（P0） | Service |
| TimedWindows | areka-runtime | 席ごとの状態と相 15b | 1〜11 の多く・14.7 | TimedCore・TimedMove・TimedLook（P0） | State |
| TimedCore | areka-runtime | dola の変数で変化を始める・止める・刻む | 5.7〜5.10, 6.1〜6.3, 7.6, 9.2 | dola `DolaRuntime`（P0） | Service, State |
| TimedMove | areka-runtime | 移動の始まり・途中・終わり | 1.4〜1.7, 2.3, 2.4, 11.1, 11.3 | MovePlaceSplit・StickyFollow（P0） | Service |
| TimedLook | areka-runtime | 倍率と透明度を表示層と窓へ | 3.3〜3.6, 3.11, 4.1, 4.6, 8.7, 11.2 | Presenter・rescale・`resize_window_by`（P0） | Service |
| MoveComplete | areka-runtime | 知らせの中身を作り kanade へ | 14.1, 14.3, 14.4 | SessionHooks.kanade（P0） | Event |
| KanadeMoveComplete | areka-kanade | NOTIFY／GET を送り、済んだら再開を指示 | 14.2, 14.5, 14.6 | SHIORI・`ReleaseHandle`（P0） | Event |
| TagScale | areka-emo-present | 横・縦・符号の倍率の計算 | 3.2〜3.5, 3.7〜3.10, 8.1 | `ScaleRatio`（P1） | Service |
| Presenter | areka-emo-present | タグの倍率と不透明度を目標に持ち、4 か所で掛ける | 3.2〜3.10, 4.1, 4.4, 4.5 | wintf（P0） | Service, State |
| WintfMirror | wintf | 負の倍率の外接枠と描き方 | 3.7, 3.8 | — | Service |
| ScaleNotice | areka-runtime | 表を書き、タグの変化では知らせない | 8.2〜8.7 | Presenter（P1） | Event |
| ScopeScale | areka-runtime・areka-session | `scaling` の文字 | 8.1, 8.2 | TagScale（P1） | State |
| ConsumerLedger | areka-runtime | 受け手の表とオプションの表 | 13.1, 13.2 | — | State |
| LedgerDocs | doc | 網羅台帳と §8 | 13.3, 13.4 | — | — |

### areka-sakura

#### TimedReader（`crates/areka-sakura/src/timed.rs`）

| Field | Detail |
|---|---|
| Intent | 4 つの指令の時間・待ち方・速さの形・知らせの ID を読む、ただ 1 つの読み手 |
| Requirements | 1.1, 1.2, 5.1〜5.6, 7.1〜7.9, 12.1 |

**Responsibilities & Constraints**
- 名前と引数から、時間つきの指令かどうかと、その時間の部分だけを読む。座標・基準・倍率・透明度の値は読まない（受け口の読み手の仕事）。
- 位置の欄の時間: `\![move]`・`\![moveasync]` は 3 つ目、`\![set,scaling]` は 2 つの値の形の 3 つ目（1 つの値の形には無い）、`\![set,alpha]` は 2 つ目。名前付きの `--time=` があれば位置の欄より先に使う（両方あれば `--time` を使い、`TimedNote::DuplicateTime` を残す）。
- 時間は 0 以上の整数のミリ秒。負は `\![set,*]` では 0（正典の「負値は 0」）、`\![move]` 系では読めない値（`UnparsableDuration`）として 0。
- `--easing=` の値は `dola::CssEasing::from_str` で読む。読めなければ `Linear` と `TimedNote::UnreadableEasing { value, position }`。`--ease=` は `\![move]`・`\![moveasync]` でだけ読み、`linear`・`in`・`out`・`inout` を `linear`・`ease-in`・`ease-out`・`ease-in-out` に写す。両方あれば `--easing` を使い `TimedNote::EaseOverridden`。
- `--event=`・`--async=` は `\![move]`・`\![moveasync]` でだけ読む。空の値は書かなかったものとする。
- 読めない値を見つけても失敗にせず、置き換えた値と記録の種を返す。記録を書くのは受け口（1 行ずつ）で、compile は記録を書かない（同じ警告が 2 行出ないように）。

**Contracts**: Service [x]

```rust
pub enum TimedKind { Move, MoveAsync, MoveCancel, SetScaling, SetAlpha }

pub enum EasingChoice { Linear, Css(dola::CssEasing) }

pub struct TimedTiming {
    pub kind: TimedKind,
    pub duration: TimeSpan,
    pub wait_flag: bool,
    pub easing: EasingChoice,
    pub event: Option<String>,
    pub notes: Vec<TimedNote>,
}

impl TimedTiming {
    /// 台本を待たせる長さ。時間つきの \![move] と、--wait つきの時間つきの \![set,*] だけが 0 より長い。
    pub fn script_wait(&self) -> TimeSpan;
    /// 同期の \![move] に知らせの ID があり、知らせの処理まで台本を止める。
    pub fn holds_for_release(&self) -> bool;
}

pub enum TimedNote {
    UnparsableDuration { token: String },
    DuplicateTime { named: String, positional: String },
    UnreadableEasing { value: String, position: usize },
    UnknownEase { value: String },
    EaseOverridden { ease: String, easing: String },
}

pub fn timed_directive_of(name: &str, raw_args: &[String]) -> Option<TimedTiming>;
```

- Preconditions: `name` と `raw_args` は字句の読み手が返した形（`\![set,scaling,…]` は `name = "set"`・`raw_args[0] = "scaling"`）。
- Postconditions: 4 つの指令（と `moveasync,cancel`）でだけ `Some`。`MoveCancel` は `duration = 0`・`event = None`。
- Invariants: 同じ引数は compile と受け口で同じ `TimedTiming` になる（関数は純粋）。

#### Compile（`compile.rs` の汎用の `\!` の腕）

- `timed_directive_of` が `Some(t)` のとき、合図を `emit(scope, offset, t.script_wait(), carrier)` で作り、`offset += t.script_wait()`。ほかの汎用の `\!` は今のまま長さ 0。
- `t.holds_for_release()` のとき、同じ `offset` に `BarrierKind::WaitForRelease` の合図を足す（同じ時刻の FIFO で移動の合図の後に配られる）。
- 合図の `duration` は、`BalloonLifecycleSink` がバルーンの消える時刻を数える起点にも入る（待つ形の間バルーンは消えない）。
- 要件: 5.3〜5.6, 14.5。

#### ReleaseBarrier（dola・areka-sakura・areka-talk・areka-ghost）

| Field | Detail |
|---|---|
| Intent | 長さが先に決まらない待ち（知らせの処理）のための区切りと、解いたときの起点の置き直し |
| Requirements | 14.5 |

**Contracts**: Service [x] / State [x]

```rust
// dola::cue
pub enum BarrierKind { WaitForInput, WaitForChoice { timeout: Option<TimeDelta> }, WaitForRelease }
pub enum CuePlayerState { Playing, WaitingForInput, WaitingForChoice, WaitingForRelease, Completed }

impl CuePlayer {
    /// 区切りで待っていれば解き、`at` が区切りの発火時刻より後なら、区切りの台本の時刻が `at` に当たるよう起点を置き直す。
    /// まだ区切りに着いていなければ解きを 1 つ覚え、着いた時点で解く。
    pub fn resolve_release(&mut self, at: TimePoint) -> Option<OriginNotice>;
}

// areka-sakura::contract
pub enum SakuraMsg { /* 既存 */, ReleaseWait { talk_id: TalkId, at: TimePoint } }
// areka-ghost::dispatcher
pub enum DispatcherMsg { /* 既存 */, ReleaseWait { talk_id: TalkId, at: TimePoint } }
```

- 起点を動かすと、`CuePlayer` は全部の受け口へ `origin_set` を配り、`BalloonLifecycleSink` は `OriginMoved` を UI へ送る（今の道）。バルーンの消える時刻は同じだけ後ろへずれる。
- `talk_id` が今のトークと違う `ReleaseWait` は捨て、`debug!(event="release_wait_stale")` を残す。
- 送り道: 取っ手（`ReleaseHandle`）と札（`ReleaseToken`）は `ReleaseLine`（`areka-talk`・受け箱へ 1 件入れる関数）を持ち、dispatcher の受け箱へ `DispatcherMsg::ReleaseWait` を直に入れる。dispatcher は起動の時、最初の伝言を扱う前に `BootCueSink::bind_release_line` で受け口へ送り口を渡す。ほかの命令との順は約束しない。取っ手も札もそのトークの `Start` を dispatcher が扱った後にしか生まれず、今のトークでない番号の指示は捨てる（`release_wait_stale`）ので、順が入れ替わっても害は無い。dispatcher は `Close` でだけ止まるので、UI が札を持ち続けても終了と SHIORI の読み直しを妨げない。止まった後の送りは失敗を返すだけで、落とした所が `move_release_dropped` の `sent=false` で残す。
- 走っている時間つきの変化は起点の置き直しで動かさない（決め 9）。

### areka-runtime: 受け口と引数

#### MoveSink（`move_cue.rs`）

- `MoveCueSink` は `Clone` の一括の実装をやめ、`BootCueSink` を手で書く。`clone_box` は送り口を写して番号を空にし、`begin_talk` でトークの番号を持つ（`BalloonLifecycleSink` と同じ形）。
- 選び方に腕を足す: `("moveasync", Some("cancel"))` → `MoveCancel`、`("moveasync", _)` → `Move`（`MoveMode::Async`）、`("move", _)` → `Move`（`MoveMode::Sync`）、`("set", Some("scaling"))` → `SetScaling`、`("set", Some("alpha"))` → `SetAlpha`。
- 読み手の記録（`MoveNote`・`LookNote`・`TimedNote`）を 1 つにつき `warn!` 1 行で残す。`\![move]` は今の `event="move_arg_substituted"` の形のまま、新しい 2 つの指令は `event="look_arg_substituted"`（欄: `scope`・`command`・`?note`）。

**Contracts**: Event [x]

```rust
pub struct CueStamp { pub fire_time: TimePoint, pub talk: Option<TalkId> }
pub struct MotionSpec { pub duration: TimeSpan, pub easing: EasingChoice }
pub enum MoveMode { Sync { event: Option<String> }, Async { event: Option<String> } }

pub enum PositionCue {
    Move { directive: MoveDirective, motion: MotionSpec, mode: MoveMode, stamp: CueStamp, release: Option<ReleaseToken> },
    MoveCancel { scope: u32, stamp: CueStamp },
    SetScaling { directive: ScalingDirective, motion: MotionSpec, stamp: CueStamp },
    SetAlpha { directive: AlphaDirective, motion: MotionSpec, stamp: CueStamp },
    // ResetWindowPos ほか今の腕は変えない
}
```

- 配送: 今の mpsc（`move_tx`）。順序は台本の順。届いた後の当て方は相 15 の `move_hold` の決まりのまま。
- `MoveDirective` から `duration_ms` を外す（時間は `MotionSpec` が持つ）。
- 区切りを解く責め（`ReleaseToken`）: `--event=` つきの同期の `\![move]` の合図にだけ、受け口がトークの番号つきの `ReleaseToken` を付ける。区切りを解くのはこの札 1 枚だけで、`TimedWindows`・`MoveComplete` は札を `MoveFinished` に入れて使い切る（`release_wait` の旗の代わり）。使わずに札を捨てた・札が落ちたとき（`discard(reason)`・`Drop`）は、その時の時計（受け口が持つ `TalkClock`）の時刻で区切りを解く指示を送り、`warn!(event="move_release_dropped", talk, reason)` を 1 行残す。`reason` は捨てた所が決める（`forget_scope_cues` の `scope_forgotten`・並べ直しの置き換えの `superseded`・`move_tx` の送り損ねの `send_failed`・シェルの切り替えで止めた移動の `shell_switched`・ID の無い移動の終わり方（`arrived`・`canceled`・`replaced`・`dragged`・`target_missing`）・理由を添えずに落ちた `dropped`）。瞬時の移動は札を捨てず、知らせの種へ渡す。札が落ちうる道は、`move_hold` の `forget_scope_cues`（`cancel_pending`・`remove_scope` から。シェルの切り替えで走る）、`\![execute,resetwindowpos]` による置き換え（`move_hold_superseded`）、`move_tx` の送り損ね（送れなかった合図ごと落ちる）、席が降りるときの全部。どの道でも知らせ（`OnMoveComplete`）は送らない。

```rust
pub struct ReleaseToken { talk: TalkId, line: ReleaseLine, clock: TalkClock, used: bool }
impl ReleaseToken {
    /// 区切りを解く責めを kanade へ渡す。渡した札は落ちても何もしない。
    pub fn hand_over(self) -> ReleaseHandle;
    /// 使わずに捨てる。今の時刻で区切りを解き、理由を記録に残す。
    pub fn discard(self, reason: &'static str);
}
impl Drop for ReleaseToken { /* 使っていなければ今の時刻で解く指示を送り、reason="dropped" で warn! を 1 行 */ }
```

#### MoveArgs（`move_cue_args.rs`）

- 時間・速さの形・ID は `timed_directive_of` の結果を使い、`--time`・`--easing`・`--ease`・`--event`・`--async` を知っているキーにする。`--option=force-overlap-events` は今の `UnknownOption` で 1 行残す（12.2）。
- `MoveNote::TimedMoveImmediate` の腕を外す（12.5）。
- `parse_move_directive` の戻り `ParsedMove` に `motion: MotionSpec` と `event: Option<String>` を足す。`moveasync` は同じ関数で読む（2.1）。`moveasync,cancel` は引数を読まず `MoveCancel` にする。

#### LookArgs（`look_cue_args.rs`）

**Contracts**: Service [x]

```rust
pub enum LookValue { Keep, Percent(f64) }
pub struct ScalingDirective { pub scope: u32, pub x: LookValue, pub y: LookValue }
pub struct AlphaDirective { pub scope: u32, pub value: LookValue }
pub enum LookNote {
    UnparsableValue { field: &'static str, token: String },
    UnknownKey { key: String },
    UnknownOption { value: String },
    MissingValue,
}
pub struct ParsedLook<D> { pub directive: D, pub motion: MotionSpec, pub notes: Vec<LookNote>, pub timing_notes: Vec<TimedNote> }

pub fn parse_scaling_directive(scope: u32, args: &[String]) -> ParsedLook<ScalingDirective>;
pub fn parse_alpha_directive(scope: u32, args: &[String]) -> ParsedLook<AlphaDirective>;
```

- `\![set,scaling,倍率]` は横も縦もその値、`横,縦` と `横,縦,オプション` は別々（3.1・3.2）。値は小数を受け、負も受ける（3.7）。
- `\![set,alpha,数値]`: 100 を越える値は 100（4.2・記録なし）、負は `Keep`（4.3・記録なし）。
- 読めない値は `Keep`（その値を変えない）に置き換えて `UnparsableValue` を残す（12.1）。`\![move]` の読めない座標を `fix` に置く今の決まりと同じ考え方（設計の議論の決め 6）。
- `--wait` は `timed` が読む。知らないキーとオプションはここで記録する。

### areka-runtime: 行き先と書き込み

#### MovePlaceSplit（`move_cue_place.rs`）

**Contracts**: Service [x]

```rust
pub struct MoveDestination {
    pub window: Entity,
    pub scope: u32,
    pub from: PointPx,
    pub to: PointPx,
    pub size: SizePx,
    pub commit: Option<SeatCommit>,
    pub absolute_axes: (bool, bool),
    pub written_axes: (bool, bool),
    pub ignore_sticky_window: bool,
    pub log: MoveLogFields,
}
pub enum MoveSkip {
    NoGhostWindows, NoTargetWindow, NoTargetPosition, NoWorkArea, NoPrimaryMonitor,
    OtherGhostBase, WriteRefused,
}

pub fn resolve_move_destination(world: &mut World, seat: GhostSeatId, directive: &MoveDirective, k: ScaleRatio)
    -> Result<MoveDestination, MoveSkip>;
pub fn land_move(world: &mut World, seat: GhostSeatId, dest: &MoveDestination, sticky: StickyStep) -> bool;
pub fn apply_move_directive(world: &mut World, seat: GhostSeatId, directive: &MoveDirective, k: ScaleRatio) -> bool;
```

- `resolve_move_destination` は窓へ書かない。お座りの窓の `SeatCommit` は返すだけで確定しない（今の `place_anchored(…, Script)` の約束のまま）。
- `MoveSkip` のたびに今の `warn!(event="move_skipped", reason)` を残す。`MoveSkip` は今の理由の文字（`no_ghost_windows`・`no_target_window`・`no_target_position`・`no_work_area`・`no_primary_monitor`・`other_ghost_base`・`write_refused`）と 1 対 1 で、`MoveSkip::reason()` が文字を返す。
- `land_move` は、書く直前の窓の位置から `rebase_shift_axes` の後の位置までの差を組の相方へ渡す。時間なしの移動ではこれが `from` からの差と同じで、時間つきの「最後」の段では途中の書き込みが動かした残りだけになる。`ignore_sticky_window` のときは渡さない。
- `apply_move_directive` の記録の欄と順は今と同じ（`move_applied` の欄を変えない）。

#### TimedWindows と相 15b（`frame/timed_window.rs`）

| Field | Detail |
|---|---|
| Intent | 席ごとの時間つきの変化の状態と、それを 1 フレームに 1 回進める相 |
| Requirements | 2.5, 2.6, 9.1〜9.5, 10.1, 10.2, 12.3, 14.7 |

**Contracts**: State [x]

```rust
pub(crate) struct TimedWindows {
    core: TimedCore,
    inbox: Vec<TimedRequest>,
    moves: BTreeMap<u32, MoveFlight>,
    looks: BTreeMap<u32, LookState>,
    running_looks: BTreeSet<(u32, Channel)>,
    cap_watch: BTreeSet<u32>,
    /// 相 15 とスコープの取り外しで終わった移動の種（次の相 15b が返す）。
    ended: Vec<MoveEnded>,
    breaks: Vec<TalkId>,
    /// 相 15b が最後に進めたフレームの時刻。
    observed: TimePoint,
}

impl TimedWindows {
    pub(crate) fn accept(&mut self, request: TimedRequest);
    pub(crate) fn note_user_break(&mut self, talk: Option<TalkId>);
    /// talk-fast-forward が、読み手が先へ進めたときに呼ぶ。
    pub(crate) fn conclude_talk(&mut self, talk: TalkId);
    pub(crate) fn on_shell_switched(&mut self, world: &mut World, seat: GhostSeatId, at: TimePoint);
    pub(crate) fn remove_scope(&mut self, scope: u32, at: TimePoint);
    /// `FrameTime` が無ければ `observed` を返し、走っている変化があれば `timed_frame_time_missing` を残す。
    pub(crate) fn frame_now(&self, world: &World, seat: GhostSeatId, site: &'static str) -> TimePoint;
    /// 相 15 の瞬時の移動。
    pub(crate) fn instant_move(&mut self, world: &mut World, seat: GhostSeatId, directive: &MoveDirective,
        mode: MoveMode, stamp: CueStamp, release: Option<ReleaseToken>, k: ScaleRatio);
}

pub fn run_timed_window_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World);
```

- State model: `LookState { tag: (f64, f64), alpha: f64 }` はスコープごとのタグの倍率（%）と透明度（%）で、既定は `(100, 100)`・`100`。ゴーストが動いている間、この値が元になり、表示層の目標は写しを持つ。
- 相の順（1 フレームの順 5）: 受け付けの列を `fire_time` の順に変化へ直す → `breaks` の番号で `conclude_tagged` → `WindowDragging` の付いた窓の移動を `stop_variable(…, FrameTime)` で止める → `core.tick(FrameTime)` → 値を読んで書く → 終わった変化を確定する。変化が残っていれば `TickWaker::new().wake()`。
- 窓が無い指令（12.3）は何も変えず、`warn!(event="timed_target_missing", seat, scope, command)` を 1 行残す。知らせの ID つきの移動なら `canceled` の知らせ（Reference3〜6 は空）を作り、同期の移動なら区切りを解く指示も出す。行き先を決められない移動（`move_skipped`）も窓が無いときと同じに終える。`canceled`（Reference3〜6 は空）を作り、同期の移動の札は知らせの種へ移す。
- 中断（10.2）: 相 10 が `UserBreak` を畳むとき、そのとき見えていたトークの番号を `note_user_break` に渡す。相 15b はその番号の変化を `conclude_tagged` で終わりへ飛ばす。番号の無いトーク（`None`）は飛ばさない。
- シェルの切り替え（9.3・14.7）: 移動はその時刻の位置で止め（知らせは送らない・同期の移動の区切りは知らせなしで解く）、倍率と透明度の変化は終わりの値にして `looks` に保つ。次の相 15b が保っている値を新しい目標へ書き直す。
- ゴーストの終わり・切り替え（9.4）: `RuntimeWiring` と一緒に落ちる。次のゴーストは新しい `TimedWindows`（倍率 100%・不透明）から始まる。知らせは送らない。
- 交代モード（9.5）: 相は隠れた席でも回るので、時計は止まらない。隠れた窓への大きさの書き込みは今の `resize_hidden` の道を通る。
- スコープが消えたとき（`scope_add::remove_unkept`）: そのスコープの変化を捨てる。知らせの ID つきの移動は「窓が無い」と同じ `canceled` にする。

#### TimedCore（`frame/timed_core.rs`）

| Field | Detail |
|---|---|
| Intent | dola の変数で変化を始め・止め・刻み、終わりを判定する。World に触れない |
| Requirements | 5.7〜5.10, 6.1〜6.3, 7.6, 9.2 |

**Contracts**: Service [x] / State [x]

```rust
pub enum Channel { MoveX, MoveY, ScaleX, ScaleY, Alpha }
pub fn variable_name(scope: u32, channel: Channel) -> String;

pub struct Transition { pub scope: u32, pub channel: Channel, pub to: f64, pub motion: MotionSpec, pub start: TimePoint, pub talk: Option<TalkId> }

impl TimedCore {
    pub fn start(&mut self, t: Transition, current: f64) -> Result<(), TimedStartError>;
    pub fn stop(&mut self, scope: u32, channel: Channel, at: TimePoint) -> Option<f64>;
    pub fn conclude_talk(&mut self, talk: TalkId) -> usize;
    pub fn tick(&mut self, now: TimePoint);
    pub fn value(&self, scope: u32, channel: Channel) -> Option<f64>;
    pub fn finished(&self, scope: u32, channel: Channel, now: TimePoint) -> bool;
    pub fn running(&self) -> bool;
}

pub enum TimedStartError {
    Rejected { variable: String, reason: dola::runtime::DirectRejection },
    Failed { variable: String, error: dola::runtime::RuntimeError },
}
```

- `start`: その変数が走っていれば `from: None`（dola がその時刻の途中の値から始め直す・6.1）、走っていなければ `from: Some(current)`。`DirectRequest { start_time: start, end_time: start + duration, easing, range, tag }`。`range` は `Alpha` だけ `0.0..=100.0`（7.6）。`tag` はトークの番号（無いトークは 0 で、`conclude_talk` は 0 を飛ばさない）。
- 長さ 0 の変化は始めない。呼び手は瞬時の道へ回す（6.2 は呼び手が先に `stop` を呼ぶ）。
- `start` が `Err` のときは `error!(event="timed_start_rejected", variable, ?reason)` を残して `Err` を返し、呼び手はその値を終わりの値へすぐ置く（トークは止めない）。dola が断った（`DirectRejected`）ときは `Rejected`、それ以外の `RuntimeError` は同じ `event` に `error=?` を添えて `Failed` で返す。
- 台本の終わり（9.2）では何もしない。
- 変数の名前はスコープごとに 5 つで、`held_values` は使ったスコープの数 × 5 で頭打ちになる。

#### TimedMove（`frame/timed_move.rs`）

| Field | Detail |
|---|---|
| Intent | 時間つきの移動の始まり・途中・終わりを、今の配置の口で窓へ書く |
| Requirements | 1.4〜1.7, 2.3, 2.4, 6.3, 11.1, 11.3 |

```rust
pub(super) struct MoveFlight {
    dest: MoveDestination,
    commit_at: PointPx,
    /// 変化が走っている軸。
    axes: (bool, bool),
    last_written: PointPx,
    stamp: CueStamp,
    mode: MoveMode,
    release: Option<ReleaseToken>,
    resnap_after_arrival: bool,
}

pub(super) fn start_move(world: &mut World, seat: GhostSeatId, core: &mut TimedCore,
    moves: &mut BTreeMap<u32, MoveFlight>, directive: &MoveDirective, motion: &MotionSpec, mode: MoveMode,
    stamp: CueStamp, release: Option<ReleaseToken>, k: ScaleRatio, ended: &mut Vec<MoveEnded>);
pub(super) fn step_move(world: &mut World, seat: GhostSeatId, core: &TimedCore, flight: &mut MoveFlight);
pub(super) fn arrive(world: &mut World, seat: GhostSeatId, core: &TimedCore, flight: MoveFlight) -> MoveEnded;
pub(super) fn cancel_move(world: &mut World, seat: GhostSeatId, core: &mut TimedCore, flight: MoveFlight, at: TimePoint) -> MoveEnded;
pub(super) fn finish_move(world: &mut World, seat: GhostSeatId, flight: MoveFlight, to: PointPx,
    kind: MoveEndKind, at: TimePoint) -> MoveEnded;
pub(crate) enum MoveEndKind { Arrived, Canceled, Replaced, Dragged, Missing }
/// 終わった移動の知らせの種（`MoveCompleteNotice` の材料と、同期の移動の札）。
pub(crate) struct MoveEnded { scope, kind, mode, stamp, position, remaining, elapsed, release }
```

- 始まり（1.4）: `resolve_move_destination` を 1 回呼ぶ。`AxisSpec::Px` の軸だけ変数を始め直し、`fix` の軸は走っていればそのまま続ける（6.3）。吸い付いた軸は行き先が今の位置と同じなので動かない。`ScriptPlaced` を始まりに 1 回付ける（連鎖の規則が途中で窓を引き戻さない）。
- 同じ窓に前の移動があれば、その記録を新しい記録に置き換え、前の移動に知らせの ID があれば `canceled` を送る（14.4「次の移動に置き換えられた」）。前の同期の移動の区切りも解く。
- 途中: 値を四捨五入した整数の画素で `move_window_to` へ書き、前に書いた位置との差を `follow_sticky_move(…, StickyStep::Intermediate)` に渡す（1.6）。`ignore_sticky_window` なら相方を動かさない（1.7）。`DpiSyncHold` の付いた窓へは書かない（決め 8）。
- 終わり（1.5・2.4・11.1）: 行き先（止めたときはその時刻の値）へ書き、`commit_osuwari_move` を 1 回、`rebase_shift_axes`・`move_applied`（`timed=true` の欄を足す）・`follow_sticky_move(…, StickyStep::Final)`。位置の記憶は書かない（瞬時と同じ）。
- 着いた後の沿わせ直し（11.3・決め 8）: 移動の間に作業領域が変わった印か、窓の大きさが始まりと違えば、`reproject_char_window_at_current_size(…, WorkAreaResnap)` を 1 回呼ぶ。
- 瞬時の移動（1.3・2.2）: 相 15 が `TimedWindows::instant_move(…)`（`timed_move::land_instant`）で当てる。書く軸の変化を合図の `fire_time` で止めてから今の道で置き、前の移動の記録を置き換える（前の移動に ID があれば `canceled`）。瞬時の移動に ID があれば、`Complete`（経過 0・残り 0）の知らせの種を作る。窓が無いときと行き先を決められない（`move_skipped`）ときは `canceled`（Reference3〜6 は空）で、同期の移動の札は知らせの種へ移す。同期なら区切りを解く指示も出す。
- `\![moveasync,cancel]`（2.3）: その窓の両方の軸を合図の `fire_time` で `stop` し、その値で確定する（`cancel_move`）。動いていなければ何もしない（2.5）。
- ドラッグ（2.6）: 窓に `WindowDragging` が付いたら、両方の軸を `FrameTime` で止め、窓へは書かずに `Canceled` で確定する（位置は窓の今の位置）。

#### TimedLook（`frame/timed_look.rs`）

| Field | Detail |
|---|---|
| Intent | タグの倍率と透明度の値を表示層へ書き、窓の大きさを今の倍率の道でそろえる |
| Requirements | 3.3〜3.6, 3.9〜3.11, 4.1, 4.4〜4.6, 8.7, 11.2 |

- 時間なし: その値の変化を止め（6.2）、`LookState` を書き、表示層へ書く。時間つき: `ScaleX`・`ScaleY`・`Alpha` の変数を始め、相のたびに途中の値を表示層へ書く。
- 倍率: `presenter.set_target_tag_scale(shell_target(scope), tag)`。バルーン（8.7）: `DisplayScaling::zooms(scope)` がバルーンをシェルに連動させるときだけ、`balloon_tag(tag)` をバルーンの目標に書く（設計の議論の決め 3）。書いた後、目標の描く倍率が変わった窓を `rescale_windows(…, PlacementRoute::DisplayScaleChange, false)` に通す（3.6・11.2）。席に整合待ちの窓（`DpiSyncHold`）がある間は書かずに起床だけを立てる（今の表示倍率の相と同じ）。
- 窓の位置（3.6・3.11）: キャラ窓は `RescaleWindow.rule = ResizeRule::KeepOrigin(MirrorX { before, after })` で渡す。`before`・`after` は書く前と後のタグの倍率の横が負か。`resize_window_by` は、書く直前の左上と大きさから原点を読み、新しい大きさの基準位置を引いた左上へ、位置と大きさを 1 回で書く（`top_left_keeping_origin`）。大きさが丸めで変わらないフレームも、裏返しの変わりで左上が動くので同じ決まりで書く。揃え方の射影・可視性の守り・大きく育った浮いた窓の寄せは当てず、連鎖の解き直しも武装しない。お座りの窓は今の座り直し（11.2）。バルーン窓は `ResizeRule::Anchor` のまま追従で動く。遊ぶ人の倍率・DPI の相は `ResizeRule::Anchor` で今の決まりのまま。
- 同じフレームの時間つきの移動は、見え方を書いた後に左上を書くので移動の値が勝つ（5.5 の順）。次のフレームの原点は、移動の書いた左上から読む。
- 上限（3.10）: 表示層が上限で下げたとき、指令 1 つにつき `warn!(event="tag_scale_capped", scope, requested_x, requested_y, drawn_x, drawn_y)` を 1 行残す（同じ指令の途中のフレームでは繰り返さない）。
- 透明度: `presenter.set_target_opacity(shell_target(scope), alpha / 100)`。バルーンには書かない（4.6）。
- タグの倍率を書いても知らせは計画しない。相 22 の比べがタグの倍率を見ないので、ここで知らせを止める仕組みは持たない（8.3・8.7）。

#### MoveComplete（`frame/move_complete.rs`）

**Contracts**: Event [x]

```rust
pub enum MoveResult { Complete, Canceled }
pub struct MoveCompleteNotice {
    pub id: String,
    pub scope: u32,
    pub result: MoveResult,
    pub position: Option<(i32, i32)>,
    pub remaining: Option<(i32, i32)>,
    pub elapsed_ms: u64,
}
// areka-kanade::msg
pub struct MoveFinished { pub talk: Option<TalkId>, pub notice: MoveCompleteNotice, pub release: Option<ReleaseHandle> }
pub enum KanadeMsg { /* 既存 */, MoveFinished(MoveFinished) }
```

- 発火: ID つきの移動が終わったとき（着いた・止めた・置き換えられた・ドラッグ・窓が無い・行き先を決められない）。瞬時の移動と動かない移動も `Complete`（14.4）。行き先を決められない移動（`move_skipped`）は窓が無いときと同じに終え、`canceled`（Reference3〜6 は空）を送る。同期の移動の札は知らせの種へ移る。
- 中身（14.3）: `position` は窓の左上（`--base=global` と同じ物理の座標）、`remaining` は「始まりに決めた行き先 − 実際の位置」、`elapsed_ms` は「終わった時刻 − 合図の `fire_time`」をミリ秒に切り捨てた値。`Complete` では `remaining = (0, 0)`、窓が無いときは `position`・`remaining` を `None`。
- 送り先: `SessionHooks.kanade`。送れなければ `warn!(event="move_complete_send_failed")`。
- 同期の移動では札を `release` に入れる。ID の無い同期の移動は `MoveFinished` を送らない（区切りも札も無い）。`SessionHooks.kanade` が `MoveFinished` を受け取らなかったときは、送り手が `SendError` から伝言を取り戻し、その中の `ReleaseHandle` を取り出して `release(相 15b のフレームの時刻)` を呼ぶ（`move_complete_send_failed` も残す）。渡した後の `ReleaseHandle` は落としても区切りを解かないので、この呼び出しで「どの終わり方でも 1 回だけ解かれる」を保つ。
- シェルの切り替えとゴーストの終わりで捨てた移動（14.7）は知らせを送らず、`MoveFinished` も送らない。同期の移動の札は `ReleaseLine` で直に区切りを解く（シェルの切り替えでは `discard("shell_switched")`、ゴーストの終わりでは札の `Drop`）。

### areka-kanade

#### KanadeMoveComplete（`schedule/move_complete.rs`）

- `MoveFinished` を受けると、送る名前を決める: ID が `On` で始まればその ID（14.2・`validate_notify` と同じ検査）、ほかは `OnMoveComplete`（`ALLOWED_EVENT_IDS` に足す・`// ukadoc:` の URL つき）。
- References: `[ID, スコープ, complete|canceled, x, y, 残りの x, 残りの y, 経過ミリ秒]`。空の欄は空の文字列。
- 送り方: `release` があれば NOTIFY（応答の台本を再生しない・14.5）、ほかは GET でふだんのイベントと同じ扱い（話している最中の扱いも今の決まりのまま・14.6）。NOTIFY は区切りで待つトークが今のトークでなければ送らない（`move_complete_replaced`）。GET はどのトークから動かしたかを問わない。定常以外と終了・切替の保留中は送らない（`move_complete_not_steady`）。
- 席へのイベントを止めている間（`events_withheld`）は送らず、`info!(event="ghost_swap_event_withheld")` を残す（`OnShellScaling` と同じ・設計の議論の決め 9）。止めているかは `World` の `SessionHooks` でしか分からないので、UI の側（`frame/move_complete.rs`）が `MoveFinished` を作る前に確かめ、札を `hand_over` して `release(相 15b のフレームの時刻)` で解く。
- 送り終わった後（応答を受けた後、送れなかったとき、止めたときも）、`release` の取っ手で `ReleaseHandle::release(dola::now())` を呼ぶ。取っ手は `ReleaseLine` で `DispatcherMsg::ReleaseWait { talk_id, at }` を dispatcher の受け箱へ入れる（今のトークと違えば dispatcher と話し手の側が捨てる）。SHIORI の失敗は `warn!` を残し、区切りは解く（台本を止めたままにしない）。

### areka-emo-present

#### TagScale（`tag_scale.rs`）

| Field | Detail |
|---|---|
| Intent | 横・縦・符号を持つタグの倍率と、描く・逆算・大きさ・上限・文字の計算 |
| Requirements | 3.2〜3.5, 3.7〜3.10, 8.1 |

```rust
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TagScale { x: f64, y: f64 }

impl TagScale {
    pub const ONE: TagScale;
    pub fn from_percent(x: f64, y: f64) -> Option<TagScale>;
    pub fn is_identity(self) -> bool;
    pub fn has_zero_axis(self) -> bool;
    pub fn layout_scale(self, k: ScaleRatio) -> (f32, f32);
    pub fn extent(self, k: ScaleRatio, native: (u32, u32)) -> (u32, u32);
    pub fn unscale_point(self, k: ScaleRatio, physical: (u32, u32), p: (i64, i64)) -> (i64, i64);
    pub fn capped(self, display_factor: f64) -> (TagScale, bool);
    pub fn percent_texts(self, k: ScaleRatio) -> (String, String);
}
```

- `is_identity` のとき、`extent` は `k.scaled_extent`、`unscale_point` は `k.unscale_coord`、`percent_texts` は今の `percent_text` と同じ値を返す（100% のとき今と同じ・3.3・8.1）。
- `extent`: 軸ごとに `native × k × |t|` を四捨五入し、0 でない値は 1 以上にする。0 の軸は 1 画素（窓を 0 にしない。描く・当てるは `has_zero_axis` で止める・3.9）。
- `unscale_point`: 負の軸は先に `physical - 1 - p` で裏返してから縮める（3.8）。
- `capped`: `display_factor`（`DisplayZoom::applied(dpi)` の倍率 × `dpi / 96`）× `|t|` が 4.0 を越える軸を、符号を保ったまま 4.0 に下げる（3.10）。
- `percent_texts`: 軸ごとに `k` の百分率 × `t` を四捨五入し、符号をつける（`-100`）。

#### Presenter（`presenter/*`・`mount.rs`）

- `PresentTarget` に `tag: TagScale`（既定 `ONE`）と `opacity: f32`（既定 1.0）を足す。`AppliedScale` に `tag: TagScale` を足す。
- 描く（3.2・3.3・3.7）: `logical_arrangement(native, k, tag)` が `LayoutScale { x, y } = tag.layout_scale(k)`。
- 窓の大きさ: `show.rs`・`refresh.rs`・`read.rs` の `scaled_extent` を `tag.extent(k, native)` に替える。
- 比べ: `refresh_scale` と `frame_step` の「前と同じ倍率なら飛ばす」は `(k, tag)` で比べる。`ScaleChange` の積みも `(k, tag)` が起点と違うときだけ。
- 逆算（3.5・3.8）: `hit_region_client` は `tag.unscale_point(k, physical, (x, y))` で ID の描き先を読む。入れ物の画素の α は描画面の中身が裏返っているので、今の読み方のまま合う。
- 0 の倍率と透明度 0（3.9・4.4）: `mount.set_hit_enabled(visible && !tag.has_zero_axis() && opacity_percent >= 0.5)`。0 の軸は絵も描かない（描画面の表示を切る）。表示の入切（`set_visible`）とは別の旗で持ち、両方を掛けて `HitTest` と `Visual.is_visible` を決める。当たりを切る間は窓の `Visual.is_visible` も `false` にし、文字の箱を含む窓の子をすべて隠して当たりから外す。後から挿した子も同じ。
- 不透明度（4.1・4.5）: `mount.set_opacity(f32)` は絵の描画面と文字の層の slot の親（mount の根の entity）の `Visual.opacity` へ書く。子の `HitTest` の読み方は変わらないので、1 以上の透明度では当たり判定は今のまま。
- 口:

```rust
impl PresenterHub {
    pub fn set_target_tag_scale(&mut self, target: TargetId, tag: TagScale) -> bool;
    pub fn target_tag_scale(&self, target: TargetId) -> TagScale;
    pub fn set_target_opacity(&mut self, world: &mut World, target: TargetId, opacity: f32) -> bool;
}
```

- `set_target_tag_scale` は政策を差し替えるだけで描き直さない（`set_target_zoom` と同じ）。描き直しは呼び手が `rescale_windows` で行う。

### wintf

#### WintfMirror（`ecs/layout/arrangement.rs`・`ecs/graphics/systems/render.rs`）

- `GlobalArrangement` の掛け算: 倍率が負の軸の外接枠を、左 ≦ 右（上 ≦ 下）になるよう入れ替える。0 の軸は幅 0 のまま（描画面を作らない今の扱い）。
- `replay_transform`: 倍率が負の軸に `-scale × size` の平行移動を足し、描画面の中で裏返して描く。描画面の大きさは外接枠の正の幅から求める今の道のまま。
- 自動の昇格の道（毎秒 8 回以上変わる部品を自分の描画面へ切り出して `device_px` の木で描く道）: `RoundContext` の倍率を `scale_x()` 1 つから `(sx, sy)` の 2 つ（符号つき）にし、`systems.rs`・`promotion_shape.rs`・`draw/builder.rs` の `Matrix3x2::scale(scale, scale)` を `Matrix3x2::scale(sx, sy)` と裏返す軸の平行移動に替える。昇格の資格は変えない（横縦が違っても負でも昇格する）。まばたき・口の部品も体と同じに横縦別・裏返しで描かれる（3.2・3.7・3.8）。
- `LayoutScale` の文書に「負の値はその軸で裏返す・0 は描かない」を書く。正の値の振る舞いは変えない。
- 当たり判定の走査（`hit_test_ex`）は、`Visual.is_visible` が `false` の entity の部分木をたどらない（描かれない部分木は当たらない）。

### areka-runtime: 知らせと表

#### ScaleNotice（`frame/scale_notice.rs`）

- 積まれた `ScaleChange` は今どおり目標ごとに表へ書く。書く値はタグの倍率を含む `AppliedScale`（8.1・8.2）。
- 知らせの計画は今の `plan_scale_notices` のまま。前と後を `percent_text(ratio)`（DPI × 遊ぶ人の倍率）で比べ、違うときだけ送る。`AppliedScale.tag` は比べにも References にも入れない。タグの倍率だけが変わったフレームは前後の文字が同じなので、時間なし・時間つき・`--wait` つきのどれでも送らない（8.3・8.5）。バルーンの目標も同じで、連携の設定でタグの倍率が掛かっても `OnBalloonScaling` は送らない（8.7）。
- 遊ぶ人が表示倍率を変えたフレームは、タグの倍率の変化の途中でも今どおり 1 回送る。References は今と同じ形（横と縦に同じ `ratio` の値）で、`currentghost.scope(ID).scaling` と違ってタグの倍率を含まない（8.4）。`events_withheld` なら今どおり送らない（8.6）。
- 知らせを止める・まとめる仕組み（保留）は持たない。

#### ScopeScale（`scope_scale.rs`・`ghost_session_scope_scale.rs`）

- `ScopeScaleCells` に目標ごとのタグの倍率の表（`f64` 2 つを 1 つの `u128` か 2 つの `u64` の表に詰める）を足す。`set` は `AppliedScale.tag` も書く。
- `scaling_text(ratio, tag) -> String` = `"{横},{縦}"`（`percent_texts`）。`currentghost.scope(ID).scaling` はこれを返す（8.1）。途中は、最後のフレームが描いた値（画面に出ている値）を返す（8.2）。

### ConsumerLedger（`consumer_ledger.rs`）

- `CANONICAL_ROWS` に `("moveasync", None, MoveSink)`・`("set", Some("scaling"), MoveSink)`・`("set", Some("alpha"), MoveSink)` を足す（13.1）。`samples` に 3 行を足す。
- `TIMED_OPTIONS: &[(&str, Option<&str>, &[&str])]` に 4 つの指令が読むオプション（`time`・`wait`・`easing`、`\![move]` 系は加えて `ease`・`event`・`async`）を載せる（13.2）。`timed_directive_of` が表のキーをすべて知っていることと、表に無いキーを時間の部分として読まないことを試験で突き合わせる。`check_script` の判定は足さない。
- 同じウェーブの `reactor-settings-window` も `CANONICAL_ROWS` に `("open", Some("configurationdialog"), ReadmeSink)` を 1 行足す（ほかの行と `consumer_ledger_test_support.rs` は触らない）。後から着地する方が、先に入った行を取り込んで並べる。

## Data Models

### Domain Model

- **変化（Transition）**: スコープ・値の種類（`Channel`）・始まりの時刻（`fire_time`）・長さ・始まりの値・終わりの値・速さの形・トークの番号。値は dola の変数 1 つに当たる。
- **移動（MoveFlight）**: 1 つの窓の移動。軸ごとの変化（0〜2 つ）・始まりに決めた行き先・同期か非同期か・知らせの ID・始まりの時刻・始まりの大きさ・着いた後に沿わせ直す印。
- **見え方（LookState）**: スコープごとのタグの倍率（横・縦・%）と透明度（%）。ゴーストが動いている間の元の値。

不変条件:
- 1 つの変数には走っている変化が多くても 1 つ（dola の `start_direct` が前の物を切る）。
- 1 つの窓には `MoveFlight` が多くても 1 つ。
- 同期の移動の区切りは、どの終わり方でも 1 回だけ解かれる（着いた・止めた・置き換えた・ドラッグ・窓が無い・シェルの切り替え・`move_hold` が預かったまま捨てた・`resetwindowpos` に置き換えられた・`move_tx` で送れなかった）。解く責めは `ReleaseToken` 1 枚が持ち、使わずに落ちれば `Drop` が解く。`hand_over` の後は責めが `ReleaseHandle` へ移り、取っ手は落としても解かない。kanade が知らせを送り終えたとき、または `MoveFinished` を kanade へ送れず `SendError` から取り戻したとき（`kanade へ送れない`）に、`release` を明示して呼ぶ。ゴーストの終わりではトークごと落ちる。
- `LookState` の値と、表示層の目標の `tag`・`opacity` は、相 15b の終わりで同じになる。

## Error Handling

| 場面 | 扱い | 記録 |
|---|---|---|
| 読めない時間・速さの形・値・知らないキーやオプション | 既定へ置き換えてトークを続ける | `move_arg_substituted`／`look_arg_substituted`（`warn!`・1 つにつき 1 行） |
| 相手の窓が無い・行き先を決められない | 何も変えない。ID つきの移動は `canceled`（Reference3〜6 は空）。同期の移動の札は知らせの種へ移す | `timed_target_missing`／`move_skipped`（`warn!`） |
| dola が変化を断った | その値を終わりの値へすぐ置く | `timed_start_rejected`（`error!`）・`Err` を返す |
| タグの倍率が上限を越えた | 上限で描く | `tag_scale_capped`（`warn!`・指令ごとに 1 行） |
| kanade へ送れない | 送り手が `SendError` から `ReleaseHandle` を取り戻し、`release(相 15b のフレームの時刻)` で区切りを解く | `move_complete_send_failed`（`warn!`） |
| シェルの切り替え・スコープの取り外しでフレームの時刻（`FrameTime`）が無い | 相 15b が最後に進めたフレームの時刻（`TimedWindows.observed`）で移動を止める | 走っている変化があるときだけ `timed_frame_time_missing`（`error!`） |
| 区切りの札が使われずに落ちた（預かったまま捨てた・置き換えられた・送り損ねた） | 区切りを解く。知らせは送らない | `move_release_dropped`（`warn!`） |
| SHIORI の失敗 | 区切りは解く | kanade の今の失敗の記録＋`move_complete_failed`（`warn!`） |
| 古いトークへの `ReleaseWait` | 捨てる | `release_wait_stale`（`debug!`） |

- メッセージボックスは出さない（12.4）。
- panic する所は足さない。
- 移動の始まりと終わりに `info!(event="timed_move_started")`・`move_applied`（`timed=true`）、倍率と透明度の変化の始まりと終わりに `info!(event="timed_look_started")`・`info!(event="timed_look_finished")` を 1 行ずつ残す。途中のフレームでは記録しない（`sticky_follow` も途中は `debug!`）。

## Testing Strategy

どの試験も時刻を差し込む（`TimePoint` を手で組み、`FrameTime` を足場が書く）。差し込む時刻は、試験が読む値の時刻を追い越さない（読んだ時刻の値だけを比べる）。

### 単体（決定論）

1. `timed_tests.rs`: 4 つの指令と 3 つの形ごとに、位置の欄と `--time` の時間・両方あるとき・負・読めない値、`--wait` の有無で `script_wait`、`--easing` の 8 つの形と読めない値の `position`、`--ease` の 4 語と両方書いたとき、`--event`／`--async`、二重引用符で包んだ引数（7.1〜7.8・5.1〜5.4・1.2）。
2. `compile` の試験: 待つ形の後ろの字と `\w`・`\_w` の時刻が長さだけずれる、待たない形は変わらない、`--event` つきの同期の `\![move]` の後ろに `WaitForRelease` が 1 つ置かれる、`\![moveasync]` には置かれない（5.5・5.6・14.5）。
3. `ReleaseToken` の試験: 使い切った札は落ちても何も送らない、使わずに落ちた札は `ReleaseWait` を 1 回送り記録を 1 行残す。`move_hold` の試験に、`forget_scope_cues`・`resetwindowpos` の置き換え・送り損ねのそれぞれで区切りが解けることを足す（14.5・12.3）。
4. dola の `CuePlayer` の試験: `WaitForRelease` で止まる、解くと続きが解いた時刻から配られる（起点の置き直しと `origin_set`）、区切りより先に届いた解きを覚える、区切りの時刻より前の解きは起点を動かさない（14.5）。
5. `timed_core_tests.rs`: 等速と CSS の形の途中の値（始まり・中・終わり）、終わりでぴったり、途中で同じ値に次の指令（その時刻の値から）、時間なしで止める、片方の軸だけ、`stop` のその時刻の値、`conclude_talk` で終わりの値・ほかのトークの変化は残る、透明度の行き過ぎの丸めと位置の行き過ぎ、変数の名前の数が増えない（5.7〜5.10・6.1〜6.3・7.6・10.1）。
6. `tag_scale_tests.rs`: 100% で今の `scaled_extent`・`unscale_coord`・`percent_text` と同じ、横縦別の大きさ、負の軸の逆算（同じ部分が同じ ID）、0 の軸、上限で下げた値と旗、文字の符号（3.2〜3.10・8.1）。
7. `look_cue_args_tests.rs`・`move_cue_args` の試験: 値の読み・100 越え・負・読めない値・知らないオプション（`force-overlap-events` を含む）・`TimedMoveImmediate` が出ない（4.2・4.3・12.1・12.2・12.5）。
8. `move_complete_tests.rs`（kanade）: 名前の決め方、References の 8 つ、NOTIFY と GET、止めている間は送らない、送り終わってから `ReleaseWait`、失敗でも解く、古いトークには出さない（14.2〜14.6）。

### 相・統合（決定論・World の足場）

1. `timed_window_tests.rs`: 合図の `fire_time` から数えた途中の位置が同じフレームで窓に書かれる（遅れが 0）、`move_hold` で預かった後に放した合図が `fire_time` から数える、着いたときにお座りの確定が 1 回、組の相方が同じ量動き記憶を書かない、`cancel` でその時刻の位置、ドラッグで止まる、作業領域の変化の後の沿わせ直しが着いた後に 1 回（1.4〜1.7・2.3〜2.6・11.1・11.3）。
2. 倍率と透明度: 途中の窓の大きさと位置（下・上・左・右の吸着と浮いた窓のどれでもシェル原点を毎フレーム保つ・横縦の違う倍率・横の裏返しで写した基準位置・連鎖の解き直しを武装しない・遊ぶ人の倍率の変わりは今の決まり）、遊ぶ人の倍率の変わりで掛け直す、お座りの窓が途中も座り直す、0 と透明度 0 でクリックが通る、透明度 1 以上で当たりが今のまま、バルーンに透明度が掛からない、連携の設定でバルーンの倍率（3.4・3.6・3.9・3.11・4.4〜4.6・8.7・11.2）。
3. 知らせ: 時間なし・時間つき・`--wait` つきのタグの倍率で `OnShellScaling` が 0 回（始まり・途中・終わり）、連携の設定のバルーンで `OnBalloonScaling` が 0 回、時間つきのタグの倍率の途中に遊ぶ人が表示倍率を変えたら今どおり 1 回（References はタグの倍率を含まない `ratio` の値）、前後が同じなら 0 回、隠れている間は 0 回、途中の `scaling` の表は途中の値（8.2〜8.7）。
4. 寿命: シェルの切り替えで移動が止まり倍率が終わりの値で保たれ知らせが出ない、ゴーストの切り替えで 100%・不透明から、中断で終わりの値、交代モードで隠れている間も値が進む（9.1〜9.5・10.2・10.3・14.7）。
5. `timed_window_integration_tests.rs`（areka）: 台本 `\![move,…,--time=…,--event=…]` から、続きの字が知らせの処理の後に出るまでを、偽の SHIORI と注入した時刻で通す（14.1・14.5）。`\![moveasync]` の GET の応答の台本が再生される（14.6）。
6. 受け手の表: `samples_cover_exactly_the_ledger_rows` と `TIMED_OPTIONS` の突き合わせ、`check_script` が 4 つの指令を受け手のある指令として扱う（13.1・13.2）。

### 描く（GPU）

1. wintf: 負の `LayoutScale` の外接枠が左 ≦ 右、描画面ができる、裏返した絵の画素（WARP・許容差 ±1。合成の答えの画素なので steering の例外に当たる）。
2. wintf の自動の昇格の道: 昇格した部品が、横縦別の倍率と負の倍率で、昇格していない同じ部品と同じ画素に描かれる（WARP・許容差 ±1）。
3. 表示層: 裏返した窓の入れ物の画素の α の当たりと ID の読みが、裏返す前の同じ部分に当たる（WARP で ID は完全一致）。

### 性能

1. 実装の最初のタスクで、今の表示倍率の道（`rescale_windows`）で倍率を毎フレーム変え、`perf(apply_show)` の `t_total_us` と 1 フレームの所要を 10 分ほどで測る。目安を越えたら、下の代わりの形で作る。
2. 着地の前に、時間つきの倍率（100% → 200%・1 秒）を実機で回し、同じ値を記録する。

## Performance & Scalability

- 目安: 時間つきの倍率の変化の間、1 フレームの areka の UI スレッドの仕事が 16.6 ms（60 Hz）に収まる。移動と透明度は窓の位置と `Visual.opacity` を書くだけなので、今の瞬時の移動と同じ重さに収まる見込み。
- 倍率の途中は毎フレーム窓の大きさと描画面の大きさが変わり、描画面の作り直しが毎フレーム起きうる。実装の最初のタスクで測る（性能の試験 1）。
- 代わりの形（最初の測りで目安を越えたときだけ使う）: 変化の始まりに、変化の全体（速さの形の行き過ぎも含めた最大の倍率）が入る大きさへ窓と描画面を 1 回だけ広げ、途中は `LayoutScale` だけを変え、終わりに 1 回だけ終わりの大きさへ合わせる。シェル原点は途中も保つ。表の値と知らせの決まりは変えない。
- dola の `held_values` はスコープの数 × 5 で頭打ち。`TimedWindows` の表はスコープの数で頭打ち。
- 走っていない間は `TickWaker` を立てないので、待機の刻みは増えない。

## 設計の議論で決めたこと

2026-12-19 の設計の議論で、全部の議題を推奨案で決めた。

1. **自動の昇格の道**: 昇格の道にも横・縦・符号を通す（wintf の項）。横縦が違う間に昇格を止める形は、裏返したシェルでまばたきのたびに親の描画面を描き直すので採らない。部品ごとの行列を入れる `element-transform-draw` も同じ道を使う。
2. **倍率の途中の重さ**: 毎フレーム窓の大きさを変える形で作り、実装の最初のタスクで測る。目安を越えたら、Performance の代わりの形で作る。
3. **「バルーンも連動する」設定のときのバルーン**: 横と縦の絶対値の小さい方を縦横そろえて掛け、裏返さない。文字の層は縦横そろった倍率しか持たず、裏返った文字は読めない。
4. **作者の座標**: お座りの点・面の `move` のずれ・バルーンのずれにタグの倍率を掛けない。今の `ShownShellScale`（DPI × 遊ぶ人の倍率）のままで、バルーンは窓の外接枠の位置で追う。
5. **SSP でまだ測れていない点**（透明度 0 のクリック・バルーンへの掛かり方・作者の座標・`--wait` の待ち・`OnShellScaling` の回数・`\![moveasync,cancel]` が `\![move]` を止めるか）: 実装の最初のタスクで、重さの測りと一緒に測る。設計と違ったら議論に戻す。SSP を起こす前に、同じウェーブのほかのセッションへ共有のメモで知らせる。
6. **読めない倍率・透明度の値**: その値を変えず、記録を 1 行残す（`\![move]` の `fix` と同じ）。
7. **負の透明度に時間と `--wait` を書いたとき**: 値は変えないが、台本は書いた長さだけ待つ（時間の読み手は値を見ない）。
8. **`DpiSyncHold` の間の移動**: 窓へ書かずに時計だけ進め、外れたフレームにその時刻の値を書く。
9. **交代モードで隠れている間の `OnMoveComplete`**: `OnShellScaling` と同じく送らない。隠れている間は台本を再生しないので、区切りは起きない。
10. **倍率の変化の途中に遊ぶ人が表示倍率を変えたとき**: 遊ぶ人が変えたフレームで今どおり送る。References は「DPI の倍率 × 遊ぶ人の倍率」の値で、タグの倍率を含まない。タグの倍率の変化そのものでは送らない。
11. **透明度が 0 と 1 の間のクリック**: 描く値が 0.5% 未満なら当たりを切り、それ以上は今の当たり判定のまま。
## Risks

- wintf の外接枠の変更は、wintf の当たり判定と描画面の大きさを使う全部の呼び手に及ぶ。正の倍率の振る舞いが変わらないことを、wintf の今の試験と新しい試験で固める。
- `PositionCue` と `TalkCommand` の形の変更は、並走しうる `parallel-visual-script`・`talk-fast-forward` と同じファイルに触れる（同じウェーブに置かない）。
- 区切り `WaitForRelease` を解く責めが漏れると台本が止まる。区切りを解く道を「終わり方の全部」で試験し、ゴーストの終わりではトークごと落ちることを確かめる。

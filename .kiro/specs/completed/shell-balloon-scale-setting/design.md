# Design Document

> 語は requirements.md に合わせる（表示倍率・DPI の倍率・画面の拡大率・合計の上限・描く倍率・連動の強制）。コードの行番号は 2026-12-12 の作業場のもの。調べた記録と選ばなかった案は `research.md` の 14 章。

## Overview

**Purpose**: 利用者がゴーストごとに決めた表示倍率を、DPI の倍率に掛けてシェルとバルーンを描く。値は MCP の `set_property` で書き、書いたその場で効き、次の起動でも効く。

**Users**: areka の利用者（MCP 経由。後に `reactor-settings-window` の画面から）。ゴーストの作者は、今のイベントとプロパティで大きさの変わりを知る。

**Impact**: 描く倍率の計算に在る「1 に固定された倍率」（`crates/areka-emo-present/src/scale.rs` の `ScalePolicy.app_scale`）を表示倍率に置き換え、自前で k を計算していた配置の側も同じ関数から引くように変える。覚えていないゴーストの大きさ・位置・絵は変わらない。

### Goals
- 描く倍率を決める関数を 1 つにし、表示・採寸・後から足す窓・位置の解き直し・ずれの付け直しのすべてがそれを呼ぶ。
- 合計の上限を窓の DPI から毎回決め、画面を移ったときに入れ直す手順を要らなくする。
- 動いている間に変えた結果と、同じ値で起動した結果を同じにする。
- 絵・窓の大きさ・位置・当たり判定・文字を同じフレームでそろえる。

### Non-Goals
- 設定の画面・右クリックメニューの項目・台本の `scaling` の指定・補間の質・大きさの変わりのアニメーション。
- 画面の DPI が変わったときの今の動きの作り直し（例外は、合計の上限のためにシェルとバルーンの倍率の変わり方が違うときの標準の位置だけ）。
- 記憶したバルーンの位置を DPI の違いに合わせて直すこと。

## Boundary Commitments

### This Spec Owns
- 2 つの値 `areka.scaling.shell`・`areka.scaling.balloonsync` の名前・書式・範囲・既定・検査・読み・書き・書けたことを席へ知らせる道。
- 描く倍率を決める関数（合計の上限を含む）と、それを全部の計算の場所が呼ぶこと。
- 席が持つ 2 つの値と連動の強制（スコープごとの、掛ける表示倍率の決め）。
- 表示倍率が変わったときの相（大きさ・位置・ずれ・標準の位置のそろえ直し）。
- ずらしたバルーンの量に添える「測ったときの表示倍率」の記憶（`areka.balloon.offset.scope(ID).scaling`）。
- 連動の強制の読み方（4 つの綴り・シェル優先・スコープつき優先）。

### Out of Boundary
- 設定の画面と、そこから書く操作（`reactor-settings-window`）。
- タグの倍率と、それを入れた上限（`window-timed-directives`）。
- `OnShellScaling`・`OnBalloonScaling` を送る場面の決まり・Reference・数の形（完了 `shell-scale-linkage` の決まりをそのまま使う）。
- DPI の整合待ち（`DpiSyncHold`）の付け外しの決まり、鎖の並べ直しの決まり、台本が置いたバルーンの位置の決まり（呼ぶだけ）。
- 文字の層の `ScaleContract::author_dpi`、`crates/areka-emo-text/` の全部、`Cargo.toml`・`Cargo.lock`。

### Allowed Dependencies
- 依存の向きは今のまま: `areka-emo-compose`・`areka-sylphya` → `areka-emo-present` → `areka-placement` → `areka-runtime` → `areka-session` → `areka`。下の crate から上の crate を引かない。新しい依存の行は足さない。
- 描く倍率の関数と型は `areka-emo-present` に置く（`areka-placement` は既にこの crate を引いている）。
- 値の置き場への書きは `Kvs::put`、起動の前の読みは `persist::load_restored_state` だけを使う。値の置き場を毎フレーム覗かない。
- 丸めは `ScaleRatio::scaled_extent`・`scale_len` だけが行う。

### Revalidation Triggers
- 2 つの値の名前・書式・範囲・既定を変えるとき（`reactor-settings-window`）。
- `write_scaling` を MCP の書き込みスレッドのほかから呼ぶとき: 「置き場へ書く → 知らせる」の順が書き手の間で入れ替わると、覚えた値と描いた値がずれる。書き手を同じ列に並べるか、知らせの側で読み直す。
- `ScalePolicy` に 3 つ目の倍率を足すとき（`window-timed-directives`）: ずれの比（`rescale_follow_offset`）も同じ倍率を見る必要がある。
- `run_seat_phases` の相の順を変えるとき: 表示倍率の相は DPI の相の後・表示の指令を流す相の前でなければならない。
- `DefaultPlacementBasis` を差し替える場所を増やすとき: 連動の強制も同じ所で読み直す。

## Architecture

### Existing Architecture Analysis

- 描く倍率は `derive_scale(policy, 窓の DPI)`（`areka-emo-present/src/scale.rs`）が、絵を出すたびに決める。絵の倍率・当たり判定・文字・プロパティ・`\![move]` は、ここで決まって成立した倍率（`PresentTarget::applied`）を読み戻す。
- 配置の側は同じ式を自前で持つ: 起動の採寸（`areka-placement/src/lib.rs:374`・`:403`）・位置の解き直し（`reseed.rs:291-294`）・ずれの付け直し（`follow/offset_space.rs:195-233`）。後から足す窓の採寸は裏のスレッドで行う（`areka-runtime/src/scope_build.rs:181`）。
- 倍率の変わりを起こすのは DPI の相（`areka-runtime/src/frame/dpi.rs`）だけ。変わる前の矩形の控え → ずれの付け直し → 描き直し → 窓の大きさ → 詰め直しの予約、という順が決まっている。
- 見えていない窓は描き直さず、次に出すときに倍率を決め直す。`applied` は古いまま残り、`resnap_shell_targets` はその値から窓の大きさを毎フレーム確かめる。
- バルーンの標準の位置は起動で採寸した大きさから解かれ、その後に表示された面の大きさが違っても（emo2 は採寸 434 px・表示 382 px の幅）解き直さない。言葉で決めた位置だけは、キャラクターの最初の大きさの変わりで 1 回解き直す。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    MCP[areka mcp set_property_scaling]
    Writer[areka-runtime scaling_write]
    Store[sylphya Ghost scope]
    Wiring[RuntimeWiring scaling_rx]
    Phase[display_scaling phase]
    DpiPhase[dpi phase]
    Pass[rescale pass]
    Present[EmoPresenter ScalePolicy]
    Seat[seat DisplayScaling]
    Prep[placement prepare]
    Scale[derive_scale and DisplayZoom]
    Reseed[reseed standard positions]

    MCP --> Writer
    Writer --> Store
    Writer --> Wiring
    Wiring --> Phase
    Store --> Prep
    Prep --> Seat
    Phase --> Seat
    Phase --> Pass
    DpiPhase --> Pass
    Pass --> Present
    Phase --> Reseed
    Present --> Scale
    Prep --> Scale
    Reseed --> Scale
    Pass --> Scale
```

**Architecture Integration**:
- 選んだ形: `research.md` 8 章の案 C。値の置き場（席の部品・書きの口・相）は新しいファイルに置き、描き直しと窓の大きさの段取りは DPI の相と共有する。
- 変わりは知らせで届く。書けたときだけ 1 通送り、席の相は届いた通知だけを見る。
- 今の作りを保つ物: 絵の倍率を決めるのは表示のときの 1 か所・見えていない物は次に出すときに決め直す・ずれは基準から毎回計算する。
- 新しい部品の理由は各部品の節に書く。

### Technology Stack

新しいライブラリは無い。使う物は `ScaleRatio`（`areka-emo-compose`）・sylphya の記憶（SQLite の `Ghost` scope）・`std::sync::mpsc`・`TickWaker`（`wintf`）で、どれも今の依存に在る。

## File Structure Plan

### 新しいファイル

| ファイル | 責任 |
|---|---|
| `crates/areka-placement/src/display_scaling.rs` | 席の部品 `DisplayScaling`・スコープごとの `ScopeZooms`・2 つの値の書式の読み（`parse_zoom`・`parse_balloon_sync`）・起動の前の読み（`load_display_scaling`）・`StandardSizes` |
| `crates/areka-placement/src/reseed_scaling.rs` | 表示倍率の変わりで標準の位置を解き直す口（`reseed_for_scaling`）。言葉で決めた位置の材料の一時の取り外しと戻し |
| `crates/areka-runtime/src/scaling_write.rs` | `ScalingChange`・`ScalingSender`・`write_scaling`（置き場へ書いて、書けたときだけ席へ知らせる）。MCP と `reactor-settings-window` の共通の口 |
| `crates/areka-runtime/src/frame/rescale.rs` | DPI の相と表示倍率の相が共有する「倍率の変わった窓をそろえる」段（今の `dpi.rs` の第 2 巡を移した物） |
| `crates/areka-runtime/src/frame/display_scaling.rs` | 表示倍率の相・シェルの差し替えの後の連動の強制の付け替え・差し替えの後の `StandardSizes` の書き・DPI の相の後の解き直し・合計の上限で下げ始めた記録 |
| `crates/areka/src/mcp/set_property_scaling.rs` | 2 つの名前の検査と断りの文・答え |
| 上の各ファイルの兄弟の `*_tests.rs` | 判断の分かれ道ごとの決定論のテスト。組み合わせの筋書きは `crates/areka-runtime/src/frame/display_scaling_scenes_tests.rs` |

### 直すファイル

| ファイル | 直す中身 |
|---|---|
| `crates/areka-emo-present/src/scale.rs` | `DisplayZoom` を足す。`ScalePolicy` の `app_scale` を `zoom` に替える。`derive_scale` が合計の上限を決める |
| `crates/areka-emo-present/src/presenter/hub.rs` | `set_target_zoom`・`target_zoom` を足す（`attach_target` の引数は変えない） |
| `crates/areka-emo-present/src/presenter/target.rs` | `window_scale`（見えていない間に窓だけ先に合わせた倍率）の欄 |
| `crates/areka-emo-present/src/presenter/{refresh,read,show}.rs` | `resize_hidden`・`target_physical_size` が `window_scale` を先に見る・表示の成立で `window_scale` を消し、窓の `NativeExtent` を書く |
| `crates/areka-emo-present/src/presenter/replace.rs` | 差し替えで表示倍率と `window_scale` を引き継ぐ |
| `crates/areka-emo-present/src/lib.rs` | `DisplayZoom`・`NativeExtent` の公開 |
| `crates/areka-placement/src/lib.rs` | 採寸の前に 2 つの値と連動の強制を読む・`scope_scaling`（`measure_scaling` を置き換え）・`PreparedPlacement` に 1 欄 |
| `crates/areka-placement/src/measure.rs` | 採寸の倍率をスコープごとに受ける。元の大きさも返す |
| `crates/areka-placement/src/balloon_offset_scale.rs`・`scope_windowposition.rs` | 倍率をスコープごとに受ける |
| `crates/areka-placement/src/descript_window_keys.rs` | 連動の強制を 4 つの綴り・両方の descript から読む |
| `crates/areka-placement/src/balloon_syncscale.rs` | 消す（値は `DisplayScaling` が持つ。この部品の読み手は無い） |
| `crates/areka-placement/src/seat_windows.rs` | `SeatWindowsSeed` に 1 欄。席の `DisplayScaling` と、窓の `NativeExtent`・`StandardSizes` を据える |
| `crates/areka-placement/src/spawn.rs` | `BalloonFollow` を「基準」と「今のずれ」の 2 つから作る（`BalloonFollow::placed`・`reseed.rs` と同じ口） |
| `crates/areka-placement/src/reseed.rs` | `resolve_scopes` の k を共通の関数から引く・大きさの出どころを選べるようにする・`reinstall_balloon` も `BalloonFollow::placed` を使い、`StandardSizes` を書く（書かない内側の口 `install_balloon` を分ける）・`apply_shell_descript` の台本の分の足し方 |
| `crates/areka-placement/src/scope_add.rs` | 元の大きさを受け、席の今の値で掛ける・足した窓に `NativeExtent` と `StandardSizes` を据える |
| `crates/areka-placement/src/resolver.rs` | `OffsetBase`（この型はここに在る）に表示倍率の欄と `with_zoom`。標準の位置を解く所は `FULL` を刻む 1 行だけで、式は変えない |
| `crates/areka-placement/src/follow/offset_space.rs` | 比を描く倍率の比にする・`reestablish` が表示倍率を受ける |
| `crates/areka-placement/src/follow/{balloon_drag,keyword_base}.rs`・`script_balloon.rs` | ずれの基準を確立するとき、席の表示倍率を添える。ドラッグの終わりに `scaling` の鍵も書く。言葉で決めた位置の解き直しが `StandardSizes` を書く |
| `crates/areka-placement/src/persist.rs` | `balloon_offset_entries` に表示倍率・`merge_scope` が覚えた倍率から今のずれを出す |
| `crates/areka-placement/src/reset_balloon_pos.rs` | ずれと一緒に `scaling` の鍵も消す |
| `crates/areka-placement/src/diag.rs` | `PlacementRoute::DisplayScaleChange` |
| `crates/areka-placement/src/follow/window_move.rs` | `deferral_covers_route` の網羅に 1 腕（919 行なのでほかは足さない） |
| `crates/areka-runtime/src/frame.rs` | 相を 1 つ挟む・頭の説明の相の数（21 → 22）と並びを直す |
| `crates/areka-runtime/src/frame/phase_cost.rs` | 相の名前の列に、DPI の相のすぐ後で 1 つ足す（21 → 22） |
| `crates/areka-runtime/src/frame/dpi.rs` | 第 2 巡を `rescale.rs` へ移し、呼ぶ・終わりに `resolve_after_dpi` と `note_capped` を呼ぶ |
| `crates/areka-runtime/src/switch_assets.rs`・`skin_switch.rs` | 差し替える側の採寸の大きさを測り、`SwapFinish` に載せる |
| `crates/areka-placement/src/script_balloon.rs` の `ScriptBalloonUnsettled` | 仮の標準を比で直す口 |
| `crates/areka-runtime/src/frame/balloon_offset_follow.rs` | 今の DPI と今の表示倍率の 2 つで付け直す・経路の印を受け取る |
| `crates/areka-runtime/src/frame/attach.rs` | 装着の直後・最初の表示の前に表示倍率を渡す |
| `crates/areka-runtime/src/frame/switch.rs` | `finish_shell` から連動の強制の付け替えを呼ぶ・2 つの後始末の終わりに `StandardSizes` の書きを呼ぶ（902 行なので呼び出しだけ） |
| `crates/areka-runtime/src/frame/scope_add.rs`・`scope_build.rs` | 裏の採寸は元の大きさを返す。依頼の `measure_dpi` を消す |
| `crates/areka-runtime/src/frame/scale_notice.rs` | 倍率の記録を、下げ始めた記録にも渡す |
| `crates/areka-runtime/src/frame/wiring.rs`・`crates/areka-runtime/src/lib.rs` | 通知の受け口と送り口・モジュールの宣言 |
| `crates/areka-session/src/ghost_session.rs` | `SeatWindowsSeed` へ 1 欄を運ぶ・消した系の登録の行を外す（どちらも数行） |
| `crates/areka-session/src/alert.rs` | 覚えられなかった物の語に 3 つの鍵を足す |
| `crates/areka-sylphya/src/{keytable.rs,persist/mod.rs}` | 鍵の行 3 つ・型つきの鍵 3 つ |
| `crates/areka/src/mcp/{mod.rs,set_property.rs}` | モジュールの宣言・2 つの名前を新しいファイルへ渡す分かれ道 |
| `doc/ssp-mcp/areka-tools.md`・`doc/COMPAT_ARCHITECTURE.md`・`dist/README.txt`・`doc/ukadoc-coverage/ledger/{property,shiori,assets}.toml` | 要件 9.4 の文書 |
| `.kiro/specs/reactor-settings-window/brief.md` | 要件 9.6 の書き添え |

`crates/areka-placement/src/config.rs`・`crates/areka-session/src/boot_seam.rs`・`crates/areka-runtime/src/frame/drain_resnap.rs` は触らない。

### ウェーブ C42 のほかの spec との重なり
- `resident-ghost-rotation`: `crates/areka-session/src/ghost_session.rs`。あちらは `register_systems` の頭と窓を作った直後に行を足す。こちらは `register_systems` の中の 1 行を外し、`prepare_ghost_windows` の中で 1 欄を運ぶ。`keytable.rs`・`persist/mod.rs` は、あちらが鍵を足すなら別々の行に足し、後に着地する側が `keytable_tests.rs` の行数を数え直す。`dist/README.txt` は別の行。
- `balloon-switch-missing-face`: `crates/areka-runtime/src/lib.rs`（あちらは `prefill_boot_props` の隣・こちらはモジュールの宣言）と `frame/scope_add.rs`（あちらは `cancel_pending`・こちらは採寸の依頼）。触る所は別。後に着地する側が、取り込みの時に両方の直しが残っているのを確かめる。
- ほかの 3 本とはソースの重なりが無い見込み。

## System Flows

### 動いている間に値が変わる

```mermaid
sequenceDiagram
    participant C as MCP client
    participant U as UI thread set_property
    participant J as mcp-set-property thread
    participant S as sylphya store
    participant W as seat wiring
    participant P as display scaling phase

    C->>U: set_property areka.scaling.shell 200
    U->>U: check layer and text
    U->>J: job with Kvs and ScalingSender
    J->>S: put to Ghost scope
    S-->>J: WriteOutcome
    alt Written
        J->>W: ScalingChange
        J->>W: wake tick
        W->>P: drain notices
        P->>P: rescale windows in one frame
    else Withheld or Failed
        J->>J: no notice
    end
    J-->>U: outcome
    U-->>C: answer text
```

知らせは書き込みのスレッドが送る。UI スレッドが答えを覗く段には頼らないので、頼んだ側が去っても時間切れでも効く。

### 表示倍率の相の中の順

`run_seat_phases` で DPI の相の直後に走る。次の順で、1 フレームの中で全部を終える。

1. 装着が済んでいなければ何もしない。通知は受け口に残り、装着の後の最初のフレームで取り出す。
2. 席のどれかの窓に `DpiSyncHold` が在れば、取り出さずに次のフレームを起こして戻る。待ちは今の上限（30 フレーム）で必ず終わる。これは値の変わりを 1 フレームの中で全部の窓にそろえるためで、値の変わり始めを待つだけで、絵と窓がずれるフレームは作らない。
3. 通知を全部取り出して席の `DisplayScaling` に畳む。値が同じなら終わる。
4. スコープごとに新しい `ScopeZooms` を表示層へ渡す（見えていない物も）。窓の今の DPI で描く倍率の変わるスコープを控える。変わる窓が 1 つも無ければ終わる。
5. 標準の位置を解き直すスコープを決める: キャラクターかバルーンの描く倍率が変わり、バルーンを利用者が動かしておらず（`BalloonUserMoved` が無い）、ドラッグの最中でもないもの。台本が置いたバルーンも入る。そのキャラクターの窓から `BalloonKeywordBase` を外し、在ったことを控える。
6. 共通の段（`rescale_windows`）に、4 で控えた描く倍率の変わる窓だけを、キャラクターを全部、その後にバルーンの順で通す: 矩形の控え → ずれを比で付け直す → 描き直すか、見えていない窓なら大きさだけ出す → 窓の大きさ → 詰め直しの予約。台本のバルーンの付け直し（`reanchor_after_balloon_resize`）は呼ばない。利用者が動かしたバルーンに呼ぶと、比を掛けたずれに標準の差が二重に足され、戻しても元の位置にならない。経路の印は `DisplayScaleChange`。
7. 5 で決めたスコープの標準の位置を `StandardSizes` × 新しい描く倍率から解き直し、`BalloonKeywordBase` は在ったスコープにだけ新しい値で戻す。台本の面がまだ着地していないスコープ（`ScriptBalloonUnsettled`）は、控えてある仮の標準もキャラクターの窓と同じ比で直す。直さないと、着地の時に古い倍率との差が足される。
8. 合計の上限で下げ始めた窓を記録する。

後ろの相（鎖の並べ直し・文字の倍率・イベント）は今のまま同じフレームで走る。

### 画面を移ったときの解き直し

DPI の相は今までどおり比で付け直す。その終わりに `resolve_after_dpi` が、次の全部に当たるスコープだけ標準の位置を `reseed_for_scaling` で解き直す。

- そのスコープの窓をこのフレームの DPI の相が処理し、どちらの窓にも `DpiSyncHold` が無い。
- シェルとバルーンの表示倍率が違う（連携が切で、連動の強制も無い）。
- キャラクターの窓へ掛ける表示倍率が、今のずれの基準（`OffsetBase` の表示倍率と DPI）のときと、今の DPI とで違う（合計の上限で下げ方が変わった）。
- バルーンを利用者が動かしておらず、ドラッグの最中でもない。

表示倍率が 100% 以下・連携が入・上限に掛からないときは 3 つ目か 2 つ目に当たらないので、今の DPI の動きのまま。例: 400%・連携が切で DPI 96 → 192 なら、シェルは 4 倍のまま、バルーンは 1 倍 → 2 倍。比だけではずれが −300 のまま残って 300 px 重なるが、解き直して −600 になる。

### 重なりの扱い（要件 5.10）

| 重なる相手 | 決まり |
|---|---|
| DPI の変わり（整合待ち） | 上の 2。待ちが解けたフレームで DPI の相が先に走り、その直後に表示倍率の相が走る |
| キャラクターの窓のドラッグ | 共通の段が今の `realign_drag_grab` を通るので、掴んだ点が保たれる |
| バルーンのドラッグ | 大きさは変える。標準の位置は解き直さない（そのドラッグで利用者が動かした印が付く）。ドラッグの終わりに、今の表示倍率を添えて覚える |
| シェル・バルーンの差し替え | 差し替えの相は表示倍率の相の後。準備の途中に値が変わっても、差し替えの時に表示層が持つ今の表示倍率を引き継ぐ |
| キャラクターの窓を足す途中 | 裏の採寸は元の大きさだけを返し、窓を作るフレームに席の今の値を掛ける |
| ゴーストの切り替え・再読み込み | 古い席の受け口が閉じるので知らせは捨てられる（debug の記録）。新しい席は準備の時に記憶から読む |

### 起動
`prepare_ghost_windows_for_shell` が、採寸の前に記憶から 2 つの値を、descript から連動の強制を読む。採寸・作者のずれ・標準の位置・記憶からの戻しのすべてがその値を使う。窓を作るときに席へ据え、装着のときに最初の表示より前に表示層へ渡す。このため最初の絵から新しい倍率になる。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces / Flows |
|---|---|---|---|
| 1.1 | 表示倍率 × DPI の倍率で描く | DisplayZoom・ScalePolicy | `derive_scale` |
| 1.2 | 覚えていなければ今と同じ | DisplayZoom・DisplayScaling | 既定 `FULL`（上限にも掛からない） |
| 1.3 | 全部のキャラクターに同じ値 | DisplayScaling | `zooms` |
| 1.4 | 席ごとに独立 | DisplayScaling・ScalingSender | 席の部品・席ごとの受け口 |
| 1.5 | 掛けてから 1 回丸める | ScalePolicy・scope_scaling | `ScaleRatio::mul` → `scaled_extent` |
| 1.6 | 合計の上限で下げる | DisplayZoom | `applied` |
| 1.7 | シェルとバルーンに同じ下げた値 | DisplayZoom | 上限は作者の基準の DPI を見ない |
| 1.8 | 覚えた値を変えない | DisplayScaling | 覚えた％のまま持ち、使う時に下げる |
| 1.9 | 下げ始めた記録 | CapNotice | `display_zoom_capped` |
| 2.1 | 連携が入 | DisplayScaling | `zooms` |
| 2.2 | 連携が切 | DisplayScaling | `zooms`（`FULL`） |
| 2.3 | 切でも連動の強制のスコープは掛ける | DisplayScaling・BalloonSyncScale | `zooms` |
| 2.4 | 連携の既定は入 | load_display_scaling | 既定 `true` |
| 2.5 | 差し替えで連動の強制を決め直す | ShellRelink | `relink_after_shell_switch` |
| 2.6 | 連動の強制は覚えた値を変えない | DisplayScaling | `forced` を別の欄に持つ・書かない |
| 2.7 | 両方の descript の 4 つの綴り | BalloonSyncScale | `read_balloon_syncscale` |
| 2.8 | スコープの付かない指定に落ちる | BalloonSyncScale | `is_synced` |
| 2.9 | `true` だけが有効・シェル優先 | BalloonSyncScale | `is_synced` |
| 3.1 | 表示倍率を書く | McpScaling・ScalingWrite | `parse_zoom`・`write_scaling` |
| 3.2 | 連携を書く | McpScaling・ScalingWrite | `parse_balloon_sync`・`write_scaling` |
| 3.3 | 書式と範囲の断り | McpScaling | 断りの文 1・2 |
| 3.4 | ほかの層の断り | McpScaling | 断りの文 3 |
| 3.5 | 読みと既定 | 鍵の表 | `KeyRow.default` |
| 3.6 | 台本と SHIORI は書けない | 鍵の表 | `FixedWriterOnly` |
| 3.7 | 読み取りだけの走り | ScalingWrite | `Withheld` では知らせない |
| 3.8 | 書けなかったとき | ScalingWrite | `Failed` では知らせない |
| 4.1 | 最初の絵から効く | load_display_scaling・attach | 起動の流れ |
| 4.2 | 差し替えで引き継ぐ | presenter replace | `DetachedState` |
| 4.3 | 後から足す窓 | scope_add | 席の今の値を掛ける |
| 4.4 | 読めない表示倍率 | load_display_scaling | `display_scaling_unusable`・100% |
| 4.5 | 読めない連携 | load_display_scaling | `display_scaling_unusable`・入 |
| 4.6 | 使う値の記録 | load_display_scaling | `display_scaling_loaded` |
| 5.1 | 書けたらその場で効く | ScalingWrite・ScalingPhase | 動いている間の流れ |
| 5.2 | 同じフレームでそろう | ScalingPhase・RescalePass | 相の中の順 |
| 5.3 | トーク・アニメーションを止めない | RescalePass | `refresh_scale`（最後の表示の入力を出し直すだけ） |
| 5.4 | 見えていない物を出さない | RescalePass・presenter | `resize_hidden` |
| 5.5 | 起動した結果と同じ | StandardSizes・reseed_for_scaling・switch_assets | 相の 5〜7 |
| 5.6 | 戻せば元に戻る | OffsetBase・StandardSizes | 基準から毎回計算する |
| 5.7 | 描き直しの失敗 | presenter | `refresh_scale` の失敗の道・Error Handling |
| 5.8 | 変わらない窓は触らない | ScalingPhase | 相の 3・4 |
| 5.9 | 台本が置いたバルーン | ScalingPhase・reseed_for_scaling | 相の 5〜7 |
| 5.10 | 重なり | ScalingPhase | 重なりの扱いの表 |
| 6.1 | キャラクターの位置 | RescalePass | `reconcile_window_size` |
| 6.2 | 次の起動の位置（下端） | scope_scaling | 採寸に表示倍率が入る・位置の戻しは今のまま |
| 6.3 | 隣り合いを保つ | RescalePass | `arm_chain_realign`・隣り合いの印 |
| 6.4 | 作者のずれの倍率 | scale_then_merge | スコープごとの `MeasureScaling` |
| 6.5 | ずらしたバルーン | OffsetBase・persist | 描く倍率の比・`scaling` の鍵 |
| 6.6 | 位置の初期化 | reseed・reset_balloon_pos | `resolve_scopes` |
| 6.7 | 当たり判定 | presenter | `applied` を読み戻す今の作り |
| 6.8 | `\![move]` の量 | presenter | `applied_ratio` を読み戻す今の作り |
| 6.9 | DPI の違う画面への移り | DisplayZoom・OffsetBase・ScalingPhase | 窓の DPI から毎回決める・`resolve_after_dpi` |
| 6.10 | 次の起動の位置（下端以外） | persist | 覚えた左上をそのまま使う今の決まり |
| 6.11 | 記録の無いずれは 100% | persist | 鍵が無ければ `FULL` |
| 7.1 | `OnShellScaling` | scale_notice | `take_scale_changes` |
| 7.2 | `OnBalloonScaling` | scale_notice | 同上 |
| 7.3 | 変わらないシェルには送らない | scale_notice・ScalingPhase | 描き直さない |
| 7.4 | 見えていないバルーンは表示の時 | presenter | `resize_hidden` は `applied` を変えない |
| 7.5 | 初めて決まった時は送らない | presenter attach・replace | 起点を捨てる今の作り |
| 7.6 | `scaling` のプロパティ | scale_notice の表 | 今の数の形 |
| 7.7 | 差し替えで変わったバルーン | ShellRelink | `refresh_scale` → `take_scale_changes` |
| 8.1 | 倍率・上限・連携のテスト | Testing Strategy | 単体 1〜3 |
| 8.2 | 読み書きのテスト | Testing Strategy | 単体 4・5 |
| 8.3 | 各場面の大きさと位置のテスト | Testing Strategy | 筋書き 1〜5 |
| 8.4 | 変えた結果と起動した結果の一致 | Testing Strategy | 筋書き 1 |
| 8.5 | イベントのテスト | Testing Strategy | 筋書き 6 |
| 8.6 | 既存のテストの期待値を変えない | Testing Strategy | 回帰の決まり |
| 9.1 | 実機の置き場と机 | Testing Strategy | 実機の確かめ |
| 9.2 | 実機の変わりと再起動 | Testing Strategy | 実機の確かめ |
| 9.3 | 実機の連携の切 | Testing Strategy | 実機の確かめ |
| 9.4 | 文書と台帳 | 文書の更新 | 下の節 |
| 9.5 | 「ぱすた開発」への知らせ | 文書の更新 | 下の節 |
| 9.6 | `reactor-settings-window` の brief | 文書の更新 | 下の節 |

## Components and Interfaces

| Component | 層 | Intent | Req |
|---|---|---|---|
| DisplayZoom・ScalePolicy | areka-emo-present | 描く倍率を決めるただ 1 つの関数 | 1.1, 1.2, 1.5〜1.8, 6.9 |
| presenter の口 | areka-emo-present | 表示倍率を受けて持ち、差し替えで引き継ぐ | 4.1, 4.2, 5.3, 5.4, 7.4, 7.5 |
| DisplayScaling | areka-placement | 席の 2 つの値と連動の強制 | 1.3, 1.4, 2.1〜2.6, 4.4〜4.6 |
| BalloonSyncScale | areka-placement | 連動の強制の読み | 2.7〜2.9 |
| scope_scaling・measure | areka-placement | スコープごとの採寸の倍率 | 4.1, 4.3, 6.2, 6.4 |
| OffsetBase | areka-placement | ずれの基準と描く倍率の比 | 5.6, 6.5, 6.9, 6.11 |
| StandardSizes・reseed_for_scaling | areka-placement | 標準の位置を起動と同じ材料で解き直す | 5.5, 5.6, 6.6 |
| ScalingWrite | areka-runtime | 書いて知らせる共通の口 | 3.1, 3.2, 3.7, 3.8, 5.1 |
| RescalePass | areka-runtime | 倍率の変わった窓をそろえる共通の段 | 5.2, 5.9, 6.1, 6.3 |
| ScalingPhase・ShellRelink・CapNotice | areka-runtime | 変わりの相・差し替えの後の付け替え・記録 | 1.9, 2.5, 5.1〜5.10, 7.7 |
| McpScaling | areka | 検査・断り・答え | 3.1〜3.4 |

### areka-emo-present

#### DisplayZoom・ScalePolicy（`scale.rs`）

**Responsibilities & Constraints**
- `DisplayZoom` は利用者が覚えた％（25〜400）。下げた後の値は持たない。
- 掛ける表示倍率は、DPI が分かるたびに `applied` が決める。席や窓ごとに「下げた値」を覚える物は作らない。これで画面を移ったときの入れ直しが要らない。
- 窓の DPI が無い・0 のときは今と同じ縮退（DPI の倍率を 1 とみなし `error!`）で、表示倍率は下げずに掛ける。

```rust
/// 利用者がゴーストごとに決める表示倍率（％・25〜400）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct DisplayZoom(u16);

impl DisplayZoom {
    pub const FULL: Self;            // 100
    pub const MIN_PERCENT: u16;      // 25
    pub const MAX_PERCENT: u16;      // 400
    pub fn new(percent: u16) -> Option<Self>;
    pub fn percent(self) -> u16;
    /// 合計の上限で下げた後の、掛ける表示倍率。
    pub fn applied(self, window_dpi: u32) -> ScaleRatio;
    /// この DPI の画面で合計の上限に掛かるか。
    pub fn is_capped(self, window_dpi: u32) -> bool;
}

impl ScalePolicy {
    pub fn new(author_dpi: u16, zoom: DisplayZoom) -> Self;
    pub fn zoom(&self) -> DisplayZoom;
}
pub fn derive_scale(policy: ScalePolicy, window_dpi: Option<(u16, u16)>) -> ScaleRatio;
```

決まり（有理数のまま。`v` は覚えた％・`d` は窓の DPI）:

| 条件 | 掛ける表示倍率 | 描く倍率 |
|---|---|---|
| `v ≤ 100` | `v/100` | `v/100 × d/作者` |
| `v > 100` かつ `v × d ≤ 400 × 96` | `v/100` | `v/100 × d/作者` |
| `v > 100` かつ `v × d > 400 × 96` かつ `d ≤ 384` | `384/d` | `384/作者` |
| `v > 100` かつ `d > 384` | `1` | `d/作者` |

#### presenter の口（`hub.rs`・`refresh.rs`・`replace.rs`・`read.rs`・`show.rs`）

```rust
impl EmoPresenter {
    /// 表示倍率を渡す（描き直しはしない）。変わったら true。
    pub fn set_target_zoom(&mut self, target: TargetId, zoom: DisplayZoom) -> bool;
    pub fn target_zoom(&self, target: TargetId) -> Option<DisplayZoom>;
    /// 見えていない target の窓の大きさだけを今の倍率で出す。絵・`applied`・倍率の記録は変えない。
    pub fn resize_hidden(&mut self, world: &World, target: TargetId) -> Option<(u32, u32)>;
}

/// 窓が最後に表示した面（まだ無ければ採寸した面）の元の大きさ。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct NativeExtent { pub w: u32, pub h: u32 }
```

- `attach_target` は表示倍率 100% で装着し、呼び手が最初の表示の前に `set_target_zoom` を呼ぶ。引数を足さないのは、テストを含む 107 か所の呼び出しを変えないため。
- `resize_hidden` は窓の `NativeExtent` × 今の描く倍率を返し、`window_scale` に控える。`target_physical_size` と、`apply_show` が前の大きさと比べる所（`show.rs:259-263`）は、`window_scale` が在ればそれを使う。後の物が古い `applied` と比べると、隠れている間に窓だけ変えた後の表示で、窓の大きさの要求が出ないことがある（DPI 192 で 100% → 200% にしてから DPI 96 の画面で表示する場合）。`window_scale` を持つのは、`resnap_shell_targets` が古い `applied` から窓を元の大きさへ戻すのを防ぐため。表示の成立で消す。差し替えでは `DetachedState` に入れて引き継ぐ。
- `apply_show` の成立の所で `NativeExtent` を書く（同じ値なら書かない）。
- `apply_replace` は `DetachedState` に表示倍率と `window_scale` を入れて引き継ぐ。倍率の記録の起点は今のまま捨てるので、イベントは飛ばない（7.5）。

### areka-placement

#### DisplayScaling（`display_scaling.rs`）

```rust
/// 席の表示倍率の設定（席の entity の Component）。
#[derive(Component, Clone, Debug, PartialEq, Eq)]
pub struct DisplayScaling {
    pub shell: DisplayZoom,
    pub balloon_sync: bool,
    pub forced: BalloonSyncScale,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopeZooms { pub shell: DisplayZoom, pub balloon: DisplayZoom }

impl DisplayScaling {
    /// そのスコープのシェルとバルーンへ掛ける表示倍率。
    pub fn zooms(&self, scope: u32) -> ScopeZooms;
}
impl Default for DisplayScaling { /* 100%・入・強制なし */ }

pub fn parse_zoom(text: &str) -> Option<DisplayZoom>;
pub fn parse_balloon_sync(text: &str) -> Option<bool>;
/// 記憶と descript から読む（起動の前・採寸の前）。
pub(crate) fn load_display_scaling(ghost_root: &Path, src: &DescriptSource) -> DisplayScaling;
/// 席の表示倍率。席に部品が無ければ既定。
pub fn seat_display_scaling(world: &World, seat: GhostSeatId) -> DisplayScaling;
```

- `zooms` のバルーンは、`balloon_sync` か `forced.is_synced(scope)` ならシェルと同じ、どちらでもなければ `FULL`。
- `parse_zoom` は 2〜3 桁の半角の数字だけ（先頭の 0・符号・空白・`%` は不可）で 25〜400。`parse_balloon_sync` は `true`・`false` だけ。MCP の検査と記憶の読みが同じ関数を使う。
- `load_display_scaling` は `load_restored_state` の型つきの読みを使い、読めない値は警告を残して既定にする。使う値は info で記録する。
- 席の部品を書くのは、窓を作る時（`seed_seat_windows_state`）・表示倍率の相・`finish_shell` の 3 か所だけ。

#### BalloonSyncScale（`descript_window_keys.rs`）

```rust
pub struct BalloonSyncScale { /* unscoped: Option<bool>, scoped: BTreeMap<u32, bool> */ }
impl BalloonSyncScale { pub fn is_synced(&self, scope: u32) -> bool; }
pub fn read_balloon_syncscale(ghost_kv: &BTreeMap<String, String>, shell_kv: &BTreeMap<String, String>) -> BalloonSyncScale;
```

綴りごとにシェルの値をゴーストの値へ重ねた 1 つの表を作り、そこからスコープつきの値、無ければ無印の値を取る。スコープ 0 は `sakura.`・`char0.`、1 は `kero.`・`char1.` の順に、先に在るほうを使う（今の `scoped_entry` の順）。値の判定（前後の空白を除き、大文字小文字を問わない `true`）と読んだ記録は今の `read_syncscale` のまま。

#### スコープごとの採寸（`lib.rs`・`measure.rs`・`balloon_offset_scale.rs`）

`MeasureScaling { shell, balloon }` は「1 つのスコープの倍率の組」とし、作る関数を 1 つにする。

```rust
/// 1 スコープの描く倍率の組（起動の採寸・後から足す窓・位置の解き直しの共通の口）。
pub fn scope_scaling(window_dpi: u32, author: AuthorDpi, zooms: ScopeZooms) -> MeasureScaling;

pub struct MeasuredSizes { pub scopes: Vec<ScopeInput>, pub natives: BTreeMap<usize, StandardSizes> }
pub fn measure_scope_sizes(/* 今の引数 */, scaling: &dyn Fn(usize) -> MeasureScaling) -> Result<MeasuredSizes, PlacementError>;
pub(crate) fn scale_then_merge(cfg: &mut PlacementConfig, windowpositions: &ScopeWindowPositions, scope_ids: &[usize], scaling: &dyn Fn(usize) -> MeasureScaling);
```

- `scope_scaling` の中身は `derive_scale` を呼ぶだけ。主モニタの DPI が取れないときの縮退（96 とみなして `error!`）は今の `measure_scaling` の決めを保つ。
- `PreparedPlacement` と `SeatWindowsSeed` には 1 欄ずつ `scaling: DisplayScalingSeed { scaling, natives }` を足す。`seed_seat_windows_state` が席へ `DisplayScaling`、窓へ `NativeExtent` と `StandardSizes` を据える。`ScopePlacement` には欄を足さない。
- 後から足す窓: `AddedScope.sizes` を元の大きさに替え、`add_scope_windows` が席の `DisplayScaling` から `scope_scaling` を作って掛ける。足した窓は `seed_seat_windows_state` を通らないので、`NativeExtent` と `StandardSizes` もここで据える。裏のスレッドは倍率を知らない。主モニタが無いときの断り（`no_primary_monitor`）は、組み立てを頼む時（`ensure_scope`）と窓を作る時（`add_scope_windows`）の今の 2 か所に残す。

#### OffsetBase（`resolver.rs`・`follow/offset_space.rs`）

ずれの基準に、測ったときの表示倍率（覚えた％）を足す。

```rust
pub struct OffsetBase { pub offset: PointPx, pub dpi: Option<DPI>, pub zoom: DisplayZoom }
impl OffsetBase {
    pub fn unpinned(offset: PointPx) -> Self;          // zoom は FULL
    pub fn with_zoom(self, zoom: DisplayZoom) -> Self;
}
impl BalloonFollow {
    /// 基準と、今の描く倍率に直したずれの 2 つから作る（起動・据え直しの共通の口）。
    pub fn placed(balloon: Entity, base: OffsetBase, offset: PointPx) -> Self;
    pub fn reestablish(&mut self, offset: PointPx, dpi: DPI, zoom: DisplayZoom);
}
pub fn rescale_follow_offset(base: &OffsetBase, current_dpi: DPI, current_zoom: DisplayZoom) -> OffsetRescale;
```

- 比は描く倍率の比: `[applied(今の％, d1) × d1] ÷ [applied(基準の％, d0) × d0]`。作者の基準の DPI は約分で消える。表示倍率が同じで上限にも掛からなければ、今の DPI の比と一致する。
- `d0` は基準の DPI。基準の DPI が無い（記憶から戻した）ときは今の DPI を使う。DPI の違いは直さない今の決まりのまま、表示倍率の違いだけが掛かる。このとき返す `Anchored` は、刻む DPI と、その DPI で計算したずれの両方を持つ。ずれの値が変わったときは、呼び手（`balloon_offset_follow.rs`）が `Changed` を返す。窓の大きさが変わらない場合もバルーンを寄せるため。
- 比は今と同じに縦と横を別々に計算する。`applied` もその軸の DPI で求める。
- 使う表示倍率はキャラクターの窓の `ScopeZooms.shell`。
- 記憶から戻したずれは「基準＝覚えた量と覚えた％」と「今のずれ＝今の描く倍率に直した量」の 2 つに分かれる。窓を作る時だけでなく、シェルの差し替えの据え直し（`reinstall_balloon`）も `placed` に 2 つとも渡す。基準だけから作ると、100% で −200 にずらした物が 150% でのシェルの差し替えで −300 から −200 へ跳ぶ。
- シェルの差し替えで台本の分を足すとき（`apply_shell_descript`）: 台本の分は今の描く倍率の px なので、覚えた％の基準には足さない。今のずれに足し、その結果を今の DPI と今の表示倍率を添えた新しい基準にする。基準に DPI が付くと `mark_by_base` が「利用者が動かした」印を外すので、`reinstall_balloon` の後に `mark_user_moved` で付け直す（`script_balloon.rs` の `reseat` と同じ順）。
- 標準の位置の基準には、解いた後に `with_zoom` で席の表示倍率を刻む（起動・位置の解き直し・後から足す窓の 3 か所）。`resolver.rs` は型の欄と `FULL` を刻む行だけを足し、`config.rs` は変えない。
- モジュールの説明文（単位の契約）を「今の描く倍率での物理 px」に直す。

#### StandardSizes・reseed_for_scaling（`display_scaling.rs`・`reseed.rs`・`reseed_scaling.rs`）

```rust
/// 標準の位置を解いたときの元の大きさ（キャラクターの窓の Component）。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct StandardSizes { pub char: NativeExtent, pub balloon: NativeExtent }

pub(crate) enum SizeSource {
    Window,                       // 窓の今の大きさ
    Balloon(usize, SizeI),        // 1 つのスコープのバルーンだけ与える
    Standard,                     // StandardSizes × 今の描く倍率
}

/// 表示倍率の変わりの後に、`scopes` の標準の位置を解き直してバルーンを付け直す。
pub fn reseed_for_scaling(world: &mut World, seat: GhostSeatId, scopes: &BTreeSet<usize>, keyword_pending: &BTreeSet<usize>);
```

- 起動は採寸した大きさで標準の位置を解き、後で表示された面の大きさが違っても解き直さない。窓の今の大きさから解くと起動と違う位置になるので、解いたときの元の大きさを覚えて使う（5.5・5.6）。
- 書く所: 窓を作る時（採寸の値）・`reinstall_balloon`（窓の `NativeExtent`）・言葉で決めた位置の 1 回の解き直し（窓の `NativeExtent`）・後から足す窓を作る時（採寸の値）。`reseed_for_scaling` は、`reinstall_balloon` から `StandardSizes` の書きを除いた内側の口（`install_balloon`）で据えるので、書き換えない。
- シェルかバルーンを差し替えたときは、後始末の終わりに、差し替えた側の `StandardSizes` を新しい絵の採寸の大きさ（キャラクターは起動と同じ既定の面・バルーンは面 0）で書く。`reinstall_balloon` が書いた値（今出している面）より後に書く。差し替えでは標準の位置が解き直されないことがあり（バルーンの `windowposition` と作者の DPI が前と同じ場合）、解き直されても今出している面の大きさで解くので、書かないと次の値の変わりが起動した結果と合わない。差し替えた時点の位置は今のまま変えない。
- 採寸の大きさは、資産を組む裏のスレッド（`switch_assets.rs` の `build_swap`）が、起動と同じ面の選び方で測って `SwapFinish` に載せる。測れなかったスコープは窓の `NativeExtent` で代える。
- 「バルーン位置初期化」は今出している面の大きさで解くので、その大きさを材料に保つ（起動の採寸の面と大きさが違うと、起動した結果とは合わない。要件 5.5 の例外）。
- 言葉で決めた位置は「キャラクターの最初の大きさの変わり」を合図に 1 回解き直す。表示倍率の変わりがその合図を使い切らないよう、相が材料を先に外し、まだ使われていなかったスコープにだけ戻す。
- `reseed_for_scaling` は `resolve_standard_scopes` と同じ層（descript と台本の値）で解き、`scopes` に入らないスコープのバルーンには触らない。
- `resolve_scopes` の中の k は `scope_scaling` に替える。`reset_pos`・`reset_balloon_pos`・シェルとバルーンの差し替えは、今と同じ呼び方で表示倍率が入る。

### areka-runtime

#### ScalingWrite（`scaling_write.rs`）

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScalingChange { Shell(DisplayZoom), BalloonSync(bool) }

/// 席の表示倍率の相への送り口（Clone + Send）。
#[derive(Clone)]
pub struct ScalingSender { /* Sender<ScalingChange> */ }

/// ゴーストの層へ書き、書けたときだけ席へ知らせて次のフレームを起こす。
pub fn write_scaling(kvs: &Kvs, seat: &ScalingSender, change: ScalingChange) -> WriteOutcome;

impl RuntimeWiring { pub fn scaling_sender(&self) -> ScalingSender; }
/// 席の送り口。結線の無い席では受け口の閉じた送り口を返す。
pub fn seat_scaling_sender(world: &World, seat: GhostSeatId) -> ScalingSender;
```

- 呼ぶのは UI スレッドの外（置き場の書きを待つため）。
- `Written` のときだけ送る。`Withheld`・`Failed`・`Refused` では送らない。
- 受け口が閉じていれば `debug!` で記録して結果はそのまま返す（覚えた値は次の起動で効く）。席に `RuntimeWiring` が無いときも同じ道を通り、書きは断らない。
- 知らせは値そのものを運ぶ。席の側は置き場を読み直さない。

#### RescalePass（`frame/rescale.rs`）

```rust
pub(super) struct RescaleWindow { pub window: Entity, pub scope: usize, pub kind: GhostWindowKind }

/// 倍率の変わった窓の、ずれ・絵・大きさ・位置をそろえる。
/// `reanchor_script` は、台本が置いたバルーンを大きさの変わりで付け直すか（DPI の相は true・表示倍率の相は false）。
pub(super) fn rescale_windows<S: ScaleReportSource>(source: &mut S, seat: GhostSeatId, world: &mut World, windows: &[RescaleWindow], route: PlacementRoute, reanchor_script: bool);
```

- 中身は今の `dpi.rs` の第 2 巡（矩形の控えから `converge_balloon_after_skipped_write` まで）を、順も中身も変えずに移した物。`PlacementRoute` と `reanchor_script` だけを引数にする。DPI の相の振る舞いは変わらない。
- `PlacementRoute::DisplayScaleChange` は、`DpiReproject` と同じ扱い（システムによる付け直し・整合待ちの対象）にする。記録で原因を見分けるための値で、判断は分けない。
- 表示倍率の相は、下の `ZoomSource` を包んだ報告源（見えている target は `refresh_scale`、見えていない target は `resize_hidden`）を渡す。DPI の相は今までどおり表示層をそのまま渡す。

```rust
/// 表示倍率の相が表示層へ求める口（本番は `EmoPresenter`・テストは偽の表示層）。
pub trait ZoomSource: ScaleReportSource {
    fn set_zoom(&mut self, target: TargetId, zoom: DisplayZoom) -> bool;
    fn is_visible(&self, target: TargetId) -> bool;
    fn resize_hidden_report(&mut self, world: &World, target: TargetId) -> Option<(u32, u32)>;
}
```

#### ScalingPhase・ShellRelink・CapNotice（`frame/display_scaling.rs`）

```rust
/// 届いた知らせを席の値に畳み、倍率の変わる窓を同じフレームでそろえる。
pub(super) fn run_display_scaling_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId, world: &mut World);
/// シェルの差し替えの後、連動の強制を読み直し、差し替えていないバルーンの倍率を合わせる。
pub(super) fn relink_after_shell_switch<S: ZoomSource>(source: &mut S, seat: GhostSeatId, world: &mut World, forced: BalloonSyncScale);
/// DPI の相の終わりに、シェルとバルーンの掛ける表示倍率の変わり方が違ったスコープの標準の位置を解き直す。
pub(super) fn resolve_after_dpi(seat: GhostSeatId, world: &mut World, handled: &BTreeSet<usize>);
/// 合計の上限で下げ始めた窓を 1 回ずつ記録する。
pub(super) fn note_capped(capped: &mut BTreeSet<TargetId>, seat: GhostSeatId, world: &World, shown: &[(TargetId, DisplayZoom, u32)]);
```

- `relink_after_shell_switch` は `finish_shell` の中で、新しいシェルの窓の大きさを合わせた後・`apply_shell_descript` の前に呼ぶ。バルーンの大きさが決まってから標準の位置を解くため。台本のバルーンの付け直しは呼ばない（続く `apply_shell_descript` が解く）。倍率の変わったバルーンのイベントは表示層の記録から 1 回送られる（7.7）。
- `note_capped` は表示倍率の相の終わり・DPI の相の終わり（そのフレームで扱った窓）・倍率の記録を取り出す相（`scale_notice`）から呼ぶ。DPI の相からも呼ぶのは、400% で DPI 96 → 192 と移ると、下げ始めても描く倍率は 4 倍のままで、倍率の記録が出ないため。`capped` は `RuntimeWiring` が持つ target の集合で、下げ始めに入り、下げなくなったら出る。毎フレームは走らない。
- 決定論のテストから走らせるため、今の `FrameHarness` にこの相の口を足す（`frame_test_support.rs` は 958 行なので、足す物は新しいファイルに置く）。

### areka

#### McpScaling（`mcp/set_property_scaling.rs`）

```rust
pub(super) enum ScalingKey { Shell, BalloonSync }
/// 2 つの名前のどちらかなら返す（鍵の表と同じ正規化・層は見ない）。
pub(super) fn scaling_key(property_name: &str) -> Option<ScalingKey>;
/// 書いてよい値へ直すか、断りの答えを返す。
pub(super) fn check_scaling(key: ScalingKey, layer: Layer, value: &str) -> Result<ScalingChange, ToolOutcome>;
```

順は、層の検査 → 値の検査 → 今の書き込みの列へ `write_scaling` の仕事を積む → 今の `peek_with` で答える。エイリアスの表と同じ道で、書けた文・書けなかった文・控えた文は今の物を使う。断りは書き込みの前に返し、warn を 1 件残す。

**断りの文**（`doc/ssp-mcp/areka-tools.md` の答えの表に 3 行足し、テストが突き合わせる）:

| 場合 | 文 |
|---|---|
| 表示倍率の値の誤り | `NG:areka.scaling.shell must be an integer from 25 to 400 (digits only, without sign, spaces, leading zeros or %); nothing was written` |
| 連携の値の誤り | `NG:areka.scaling.balloonsync must be true or false (lower case); nothing was written` |
| ほかの層 | `NG:this property can be written only to the ghost layer; nothing was written` |

## Data Models

### 覚える値（sylphya の `Ghost` scope）

| 鍵 | 型つきの鍵 | 値 | 既定 | 書き手 |
|---|---|---|---|---|
| `areka.scaling.shell` | `PersistKey::DisplayZoom` | `25`〜`400` | `100` | `write_scaling` だけ |
| `areka.scaling.balloonsync` | `PersistKey::BalloonSync` | `true`・`false` | `true` | `write_scaling` だけ |
| `areka.balloon.offset.scope(ID).scaling` | `PersistKey::BalloonOffsetZoom { scope }` | `25`〜`400` | 無し（読む側が 100% とする） | バルーンのドラッグの終わり |

- 3 つとも鍵の表の「ファイルに住む・決まった書き手だけ」の行にする。上の 2 つの行は既定値の欄を持ち、`get_property` は覚えた文字をそのまま、無ければ既定を答える。
- `BalloonOffsetZoom` は、ずれの `x`・`y` と同じ束で書き、「バルーン位置初期化」で一緒に消す。読めない値は `persist_value_unusable` の警告を残して 100% とする。
- **覚えるのは合計の上限で下げる前の％**。下げた後の値を覚えると、100% の画面で 400% のまま測ったずれが、200% の画面の次の起動で「400 → 200」と見えて半分になる。実際の絵の大きさはどちらも 4 倍で同じなので、ずれは変わらないのが正しい。下げる前の％から今の DPI で両方を下げ直せば比は 1 になる。
- 記憶からの戻し（`merge_scope`）は、標準の位置の基準に刻まれた表示倍率と DPI を「今の値」として使う。引数は増えない。戻したずれの基準は「覚えた量・DPI なし・覚えた％」。

### 動いている間の状態

| 状態 | 置き場 | 書き手 |
|---|---|---|
| `DisplayScaling` | 席の entity | 窓を作る時・表示倍率の相・シェルの差し替え |
| `ScalePolicy.zoom` | 表示層の target | `set_target_zoom`（上の 3 つの後に必ず続けて呼ぶ）・差し替えの引き継ぎ |
| `NativeExtent` | 窓の entity | 窓を作る時・表示の成立 |
| `StandardSizes` | キャラクターの窓の entity | 標準の位置を解いた時 |
| `OffsetBase.zoom` | `BalloonFollow` | 標準の位置・ドラッグ・台本の置き直し・記憶からの戻し |

## Error Handling

止まる失敗は作らない。どの失敗も今の表示か既定の値で動き続け、記録を残す。

| 場面 | 段・event | 振る舞い |
|---|---|---|
| 覚えた値が読めない | warn `display_scaling_unusable`（`ghost`・`key`・`value`） | 100%・入 |
| 使う値 | info `display_scaling_loaded`（`ghost`・`shell`・`balloon_sync`） | — |
| 値が変わった | info `display_scaling_changed`（`seat`・`ghost`・前後の値） | 相が走る |
| 合計の上限で下げ始めた | info `display_zoom_capped`（`ghost`・`scope`・`window`（シェルかバルーンか）・覚えた値・下げた値・画面の拡大率） | 下げて描く |
| 書きの断り | warn `mcp_set_property_scaling_refused`（`ghost`・`property_name`・`layer`・`value`） | 何も書かない |
| 知らせ先の席が無い | debug `scaling_notice_dropped` | 次の起動で効く |
| 席の部品が無い | error `display_scaling_missing` | 100%・入で計算する |
| 描き直しの失敗 | 今の `refresh_scale` の `error!` | DPI の変わりで失敗したときと同じ（直前の絵と窓の大きさを保つ）。次に描く倍率の変わる値が書かれたら描き直す |
| ずれの基準が決まらない | 今の `OffsetRescale::Unresolved` の記録 | 今のずれを保つ |
| 台本の面が着地する前の仮の標準を直せない（キャラクターの窓に DPI が無い、または描く倍率の比を組めない） | warn `script_balloon_provisional_unscaled`（`entity`・`reason`） | 仮の標準を前の値のまま保つ |

**描く面の大きさの上限**: 作者の基準が 96 以上なら描く倍率は 4 倍まで（画面の拡大率だけで 400% を超える場合を除く）。16,384 px を超えるのは、元の一辺が 4,096 px を超える絵だけ。wintf は面を作れないとき `error!` を残して古い面を保つ。値を下げれば描く倍率が変わるので描き直す。落ちないことと戻ることは実機の確かめに 1 項入れる。

## Testing Strategy

テストは実の画面なしで走り、本番のファイルの兄弟の `*_tests.rs` に置く。1 ファイル 1,000 行以下。既存のテストは、型が変わったための直し（`DisplayZoom::FULL` の追加など）だけを行い、期待する大きさと位置を変えない（8.6）。

### 単体
1. `DisplayZoom::applied`・`derive_scale`（8.1）: 100%・25%・33%（割り切れない）・ちょうど 400%・超える値・100% 以下の値・DPI が 384 を超える場合・DPI なし。シェルとバルーンで作者の基準が違っても下げた値が同じこと。
2. `DisplayScaling::zooms`（8.1）: 入・切 × 強制の有無。
3. `read_balloon_syncscale`（8.1）: 4 つの綴り・両方に書いた場合・シェルの `false` がゴーストの `true` に勝つ・スコープつきが無印に勝つ・`true` でない値。
4. `parse_zoom`・`check_scaling`（8.2）: `25`・`400`・`24`・`401`・空・`0100`・`+100`・`100%`・全角・前後の空白・`True`、ほかの 3 つの層。答えの文と文書の表の一致。
5. `write_scaling` と鍵の表（8.2）: 4 つの `WriteOutcome` ごとの知らせの有無・既定の読み・読めない文字がそのまま読めること・台本からの書きの断り・頼んだ側が去った場合。
6. `rescale_follow_offset`: 表示倍率が同じなら今の DPI の比と同じ値・上限をまたぐ画面の移り・基準の DPI なし・行って戻ると元の値。
7. `merge_scope`（6.11）: 鍵なしは 100%・上限の前の％で比べること・読めない値。

### 筋書き（`FrameHarness`・偽の表示層）
1. **変えた結果と起動した結果の一致（8.4）**: 作者の基準の DPI がシェルとバルーンで違う場合・連携が切の場合・採寸と表示で面の大きさが違う場合・言葉で決めた位置・DPI 144・大きさの違うバルーンかシェルへ差し替えた後（`windowposition` が同じ場合を含む）。窓の大きさとバルーンの相対の位置が一致する。
2. 変えてから戻すと、大きさと位置が 1 px も変わらない（標準・ドラッグ・台本・台本が置いた後に利用者がずらした物の 4 種を、連携の入と切で）。台本の「左に接する」が、連携が切でも隙間なく保たれる。台本の面が着地する前の変わり。
3. 見えていないシェルとバルーン: 出さない・窓の大きさが後の相で戻らない・出したときに新しい倍率・隠れている間に変えてから DPI の違う画面で出す・隠れたシェルの差し替え。
4. 差し替え（ずらしたバルーンが在る 150% でのシェルの差し替えを、台本の値の有り無しで 1 つずつ）・後から足す窓・裏で測る途中の値の変わり・整合待ちの途中の値の変わり・2 つの席の独立。
5. 隣り合う 2 体の詰め・下端の中央の保ち・次の起動の位置・400% と連携の切で DPI 96 → 192 → 96 と移ったときの標準のバルーン（利用者がずらした物は比だけ）・上限に掛からない移りが今の DPI の動きと同じこと。
6. イベント（8.5）: シェルとバルーンの 1 回ずつ・連携だけの変わりでシェルに送らない・見えていないバルーンは表示の時・起動と差し替えた側では送らない・強制の有無が変わったバルーンに 1 回・同じ値で送らない。

### 実機の確かめ（9.1〜9.3）
排他テストの机を取り、根と検体を `target\` の下に置き、実の emo2 を DPI が 96 でない画面で起こす。100% → 150% → 100%、150% のままの再起動、連携の切、バルーンのドラッグの後の変わり、値の上限に近い大きい絵を、記録と画面の写しで見る。プロパティは `get_property`、当たり判定は「なでた」所の名前で確かめる。

## 文書の更新と知らせ（9.4〜9.6）
- `doc/ssp-mcp/areka-tools.md`: 答えの表に断りの 3 行・2 つの名前の節（書式・範囲・既定・その場で効くこと）・「次の起動でも残る名前は無い」の段落の直し。
- `doc/COMPAT_ARCHITECTURE.md` 8 節: `scaling` と 2 つのイベントの行・ずれの単位の契約の行。`balloon.syncscale` の読みと合計の上限。
- `dist/README.txt`: 大きさの変え方（MCP）。`resident-ghost-rotation` と別の行。
- 網羅台帳: `scaling` の 2 行・`OnShellScaling`・`OnBalloonScaling` の 2 行・`balloon.syncscale` の 4 行。
- 「ぱすた開発」セッションへの知らせと、`reactor-settings-window` の brief への書き添えは、実装の最後に行う。

## 決めた分かれ道

開発者が承認した決め。選ばなかった案は `research.md` の 15 章。

| # | 決め | 効く所 |
|---|---|---|
| 1 | 台本が置いたバルーンは、利用者が動かしていなければ台本の値を入れた層で標準の位置を解き直し、利用者が動かしていれば比だけを掛ける | 相の 5〜7・要件 5.9 |
| 2 | 「起動し直した位置」と「元に戻した位置」が食い違うときは、起動し直した位置を取る。シェルかバルーンを差し替えたら、新しい絵の採寸の大きさを標準の位置の材料にする。「バルーン位置初期化」の後だけは、初期化した位置の大きさを材料に保つ | StandardSizes・要件 5.5・5.6 |
| 3 | 画面を移ってシェルとバルーンの掛ける表示倍率の変わり方が違うとき、利用者が動かしていないバルーンの標準の位置を解き直す | DPI の相の後の解き直し・要件 6.9 |
| 4 | ずらした量に添えて覚える表示倍率は、合計の上限で下げる前の％ | Data Models |
| 5 | 見えていない窓の大きさは、値の変わりの時に先に変える（絵とイベントは次に表示する時） | `resize_hidden` |
| 6 | DPI の整合待ちの間に届いた値は、席の全部の窓の待ちが解けるまで始めない（最大 30 フレーム） | 相の 2 |
| 7 | `balloon.alignment` が `none` の左右の側は、値の変わりでも「バルーン位置初期化」と同じ決まりで、今居る画面から決める（側が替わることがある） | `resolve_scopes` |
| 8 | DPI の相で、台本が置いて利用者がずらしたバルーンに大きさの差が二重に足される今の不具合は、ここでは直さない（`balloon-dpi-switch-redraw` の件 2） | `rescale_windows` の引数 |

# Design Document: element-keyframe-motion

## Overview

**Purpose**: `surfaces.txt` で element・アニメーションのまとまり・サーフェス自身に当てたキーフレームを、文法（[doc/keyframe-grammar.md](../../../../doc/keyframe-grammar.md)）のとおりに動かす。

**Users**: 呼吸や揺れをシェルだけで付けたいシェルの作者と、そのシェルを使う利用者。後続の `element-keyframe-image`・`keyframe-script-control`・`puppet-keyframe-param` の開発者も、同じ台帳と重ね方を使う。

**Impact**: 値を時間で変える部品（dola）・値を当てて描く口（`set_target_looks`）・余白の口（`set_target_overflow`）は出来ているが、本番の呼び手が無い。この設計は、動きの台帳と計算を `areka-emo-compose` に、毎フレームの呼び手を `areka-runtime` に足す。動きを当てていないシェルでは、相の頭で抜けるので、見え方も負荷も変わらない。

この文書を書いた環境は Linux で、ビルドとテストを走らせたのは dola だけである。`areka-emo-compose` は、依存する `areka-emo-atlas` が Windows の部品を使うので Linux では組めない。

### Goals

- 要件 1〜18 を、骨組みを 1 本（台帳 → 見た目の値と余白 → 今ある 2 つの口）にして満たす。
- 表情が替わったフレームで、新しい絵と動きの値を同時に出す。
- 値の変わらない間はフレームを起こさず、描き直さない。
- 時刻・乱数の種・1em を外から渡す決定論のテストで、動きの決まりを固定する。

### Non-Goals

- `image` の差し替え、台本からの開始と停止、`transition`、バルーンの窓、パペット、字の動き。後の仕様のための口や型は先に作らない。
- 見切れと重なりの判定に動きを入れること。動きの始まりと終わりのイベント。
- SERIKO の再生の変更、`surfaces.txt` の読み方の変更、宣言された `point.basepos` を読むこと。

## Boundary Commitments

### This Spec Owns

- 動きの台帳: どの動きが、いつ始まり、どの相手に効いているか。見分け・引き継ぎ・頭からのやり直し・分け合う動き・捨てる時。
- 定義と再生のオプションから dola の頼みを組むことと、出た答えを単位の換算・重ね方を通して `Look` にすること。
- 相手ごとに受けられる `target` の表と、使えない動きの記録（`MotionIssue`）。
- シェルの側の動きに要る余白の見積もりと、余白を渡す時。
- 上の 3 つを毎フレーム回す相と、動きのためにフレームを起こすこと。
- dola の「次に変わる時刻」の答えに、値の変わらない区間の終わりを足すこと。
- `doc/keyframe-grammar.md` に足す文と、`doc/compat-architecture.md` §8 の「キーフレームの動き」の節。

### Out of Boundary

- `surfaces.txt` を読むことと、書き間違いの記録（`keyframe-definition`）。
- 値を時間で変える式（dola）、値を当てて描くこと（`element-transform-draw`）、窓を広げることと上限（`surface-overflow-draw`）。
- 窓の立つ位置・大きさ・位置の記憶・当たりの名前の範囲・SHIORI に答える座標。
- `overlap-offscreen-events` の判定。この設計は値を渡さず、判定の側も動きを読まない。

### Allowed Dependencies

依存の向きは今のままで、新しいクレートと新しい依存は足さない。

```
dola ─────────────┐
areka-parsers ─→ areka-emo-atlas ─→ areka-emo-compose ─→ areka-emo-present ─→ areka-runtime
                                                   wintf ─┘                 └─ wintf
```

- `areka-emo-compose` から `dola` への依存は在る（`keyframe-definition` が足した）。この設計は、そこへ `DolaRuntime` と頼みの型の利用を足すだけである。
- `motion/` の中の向きは `issue → playback → layer → place → span → margin → sight → ledger`。左の物だけを使える。
- `motion/` は時計を読まない。時刻・種・1em・見えているかは引数で受ける。
- `areka-emo-present` は dola に依存しないままにする。
- `areka-runtime` の `frame/scope_add.rs` は変えない。`frame/switch.rs` と `attach.rs` には台帳を捨てる所を置かず（理由は「主な決め」の 5）、`balloon_author_dpi` を書く 1 行だけを足す（「相」の 4）。
- 前提: `keyframe-definition` のコードは `main` に在り、使う型の名前と形はこの設計と同じである。`AppliedKeyframe` の中身は `def()` と `options()` で読む。
- `text-reveal-keyframe` と分け合う物: 値 1 つを重ねる関数 `stack`（`areka-emo-compose/src/keyframe/stack.rs`）。この spec が先に着くので、同 spec の設計の形のまま、この spec が作る。

### Revalidation Triggers

- `KeyframeDef`・`PlayOptions`・`TargetKeyframes`・`ElementKey` の形が変わる → `playback`・`place`。
- `PicturePath` の段の並び、`Look` の欄、`set_target_looks` の「毎回、全部の値を渡す」約束が変わる → `place`・`layer`・相。
- `run_seat_phases` の順（表示の指令 → 差し替え → この相 → 文字の拡大率）が変わる → 相。
- 台帳の見分けか捨てる時が変わる → `keyframe-script-control`・`element-keyframe-image`・`puppet-keyframe-param`。
- 余白の見積もりの口が変わる → `keyframe-script-control`（台本の動きの余白を足す）。
- `stack` の形が変わる → `layer`・`text-reveal-keyframe`。
- `surfaces-basepos` が着く → `place` の足元の求め方 1 か所。

## Architecture

### Existing Architecture Analysis

コードを読んで確かめた事実のうち、形を決める物だけを挙げる。

- **フレームの順**: `areka-runtime/src/frame.rs` の `run_seat_phases` は、表示の指令の取り出し → 差し替え → … → 時間つきの窓 → 連鎖の解き直し → 文字の拡大率 → 文字 の順に回る。`set_target_overflow` は、箱の同期（文字の拡大率の相の中）より前に呼ぶ約束である。
- **差し替え**: `apply_replace` は、余白を 0 に戻し、当てた値を空にしてから、その場で新しい絵を出す。同じフレームの後ろの相が余白と値を渡せば、画面に出る前に揃う。
- **値を当てる口**: `set_target_looks` は、映した値と同じなら何もせず、計画を作り直さない。合成メモが捨てられた直後の 1 回だけは、表示の指令と同じ道で出し直す（要件 13.5 の例外）。
- **道筋**: `PicturePath` は根のサーフェスの番号を頭に持つ。前のサーフェスの値が、新しいサーフェスの別の相手に当たることは無い（要件 11.4）。
- **箱**: シェルの中の文字の箱は、値を当てるまとめの外に在る。サーフェス自身に値を当てても動かない（要件 6.7）。
- **dola**: `start_keyframe` の本番の呼び手は無い。`next_change` を読む本番の所は wintf の `ecs/dola/mod.rs` の 1 か所だけである。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Shell[ShellKeyframes]
    Subject[MotionSubject]
    Drain[drain_fold]
    Phase[keyframe_motion phase]
    Ledger[ShellMotions ledger]
    Place[place]
    Playback[playback]
    Layer[layer]
    Margin[margin]
    Dola[dola runtime]
    Looks[set target looks]
    Overflow[set target overflow]
    Waker[TickWaker]

    Drain --> Phase
    Subject --> Phase
    Phase --> Ledger
    Shell --> Ledger
    Ledger --> Place
    Ledger --> Playback
    Ledger --> Layer
    Ledger --> Margin
    Playback --> Dola
    Phase --> Looks
    Phase --> Overflow
    Phase --> Waker
```

採る形は「計算と台帳を合成の層に、呼ぶ順と起こすことを実行系に」（`research.md` の案 C1）。

### 主な決め

| # | 決めどころ | 決め | 理由 | 退けた形 |
|---|---|---|---|---|
| 1 | 台帳と計算の置き場 | `areka-emo-compose/src/motion/`。新しいクレートは作らない | 余白の見積もりが、`EmoWorld` の外に出していない読み口（`element_fit`・`surface_and_binding`・`drawn_size`）を使う。別のクレートにすると、これらを全部公開しなければならない。dola への依存は `keyframe-definition` が足し終えている | `areka-emo-motion` を作る案。`areka-runtime` に全部置く案（余白の計算から同じ読み口が見えない） |
| 2 | 相の置き場 | `osuwari_follow::publish_beside` の後、`run_text_scale_phase` の直前 | 表示の指令・差し替え・倍率・1em がこのフレームの値に決まった後で、箱の同期より前 | 取り出しの直後（時間つきの窓が同じ絵を出し直すと、値を 2 度求める） |
| 3 | dola の使い方 | 動き 1 つに、同じ種の `DolaRuntime` を 1〜2 個。長さは（px, em, 割合）の成分のまま渡す | 見えている動きだけを刻める。基準が替わっても、相手ごとに違っても、再生し直さない | 1 つの実行系に全部入れる案（見えない動きが起こし続け、無作為の間が 2 つの変数で揃わない）。1em が替わるたびに作り直す案 |
| 4 | A→B→A | 取り出しの相で、畳む前の列から数える | 指令の型を変えず、直すのは 1 か所 | seriko が番号を載せる案（テストを含めて 100 ファイルほど直す） |
| 5 | 台帳を捨てる時 | `Arc<ShellKeyframes>` が前のフレームと同じ実体でなければ、そのスコープの台帳を作り直す | 読み込みのたびに新しい `Arc` ができる（`keyframe-definition` の決め）ので、定義の身元の `SetId` が別の読み込みと混ざらない。切り替えも読み直しも 1 つの比べで分かる。`switch.rs`（988 行）に台帳を捨てる所を置かずに済む。ゴーストの切り替えは `RuntimeWiring` ごと消える | 差し替えの完了で消す案（新しい絵が先に出るので、完了を待つと 1 フレーム古い動きが残りうる） |
| 6 | 余白の細かさ | サーフェスごとに「動いた絵を囲む矩形」を値の範囲から求め、外形からはみ出す幅の最大を採る | 要件 12.1・12.2。着せ替えの組み合わせは試さず、起こりうる絵を全部足す | 時刻を刻んで全部の姿を試す案（周期の違う動きの重なりを数え落とす） |
| 7 | dola の直し | 点の間の値が変わらない区間（同じ値の 2 点・`steps()`・`linear()` の平らな所）の終わりを `At` で答える | 要件 13.1・13.8・決定 18 | `step-end` だけに絞る案（`steps(4)` の段の間も値は変わらないので、要件 13.1 に反する） |
| 8 | `text-reveal-keyframe` の `KeyframeTrack`（経過だけから値を求める dola の口）を使うか | 使わない。重ねる関数 `stack` だけを分け合う | `KeyframeTrack` は、2 回以上回る動きの無作為の間を拒む（経過だけから決まらないため）。この spec では、揺れの間も分け合う動きの間も無作為で書ける（要件 1.2・9.4）。次に起きる時刻も答えない（要件 13.1・13.2）。式は dola の中で 1 つのままである。同 spec が 1 回の中の段階を求める関数を切り出し、2 つの口が同じ関数と `PointTrack` を呼ぶ | 無作為の間が在る動きだけ `DolaRuntime` にする案（再生の道が 2 つになり、起きる時刻を別に求める式も要る） |

**1 つの表示の指令に 2 回の写し**: サーフェスが替わったフレームでは、`apply_show` が前の値で 1 度節を組み、この相がもう 1 度値を写す。画面に出るのは後の 1 回だけである。動きの在るシェルだけの費用なので受け入れる。

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 値の時間変化 | `dola`（ワークスペースの版） | `DolaRuntime::with_seed`・`start_keyframe`・`tick`・`value`・`next_change` | `next_change` の答えだけを直す |
| 計算と台帳 | `areka-emo-compose` | `motion/` を足す | 新しい外部のクレートは無い。`Cargo.toml`・`Cargo.lock` は変わらない |
| 当てる | `areka-emo-present` | 読み口 `motion_subject` を足す | 描く道は変えない |
| 相と起床 | `areka-runtime`・`wintf` | 相を 1 つ足す。`WindowHandle::is_minimized` を公開する | `IsIconic` の束縛は在る |

## File Structure Plan

かっこの中は行数の見込みか、今の行数。1 ファイル 1,000 行の番人（`file_length_guard_test.rs`）に当たるファイルは無い。

### 新しいファイル

```
crates/areka-emo-compose/src/
├── picture_facts.rs            # (120) 描いている対象ごとの大きさ・元の画像の大きさ・静的な切り抜き。look_apply.rs の子モジュール
├── picture_facts_tests.rs      # (180)
├── keyframe/
│   ├── stack.rs                # (40)  値 1 つを重ねる関数
│   └── stack_tests.rs          # (80)
└── motion/
    ├── mod.rs                  # (60)  公開の口の再輸出と説明
    ├── test_support.rs         # (120) surfaces.txt の文字から面の表・キーフレーム・描く計画を組むテストの足場 Scene
    ├── issue.rs                # (110) MotionIssue と文言・受けられる target の表 accepts
    ├── issue_tests.rs          # (120)
    ├── playback.rs             # (260) 動き 1 つ。頼みを組む・刻む・値と次に変わる時刻
    ├── playback_tests.rs       # (420)
    ├── layer.rs                # (230) 重ね方・単位の換算・Look にする
    ├── layer_tests.rs          # (420)
    ├── place.rs                # (200) 道筋から参照を引く・見分け Place・変形の中心
    ├── place_tests.rs          # (300)
    ├── span.rs                 # (180) 値の範囲（最小と最大）の重ね方・矩形の写し・形の行き過ぎ
    ├── span_tests.rs           # (260)
    ├── margin.rs               # (280) サーフェスの表を 1 度ずつ歩き、シェルに要る余白を求める
    ├── margin_tests.rs         # (450)
    ├── sight.rs                # 最後に描いた姿から、どれだけ変わって見えるかの見積もり（飛ばす時刻を決める）
    ├── sight_tests.rs
    ├── ledger.rs               # (420) ShellMotions。始まり・引き継ぎ・捨てる・1 度だけの記録
    ├── ledger_tests.rs         # (600) 要件 1・5・7・10・15
    └── ledger_carry_tests.rs   # (500) 要件 8・9
crates/areka-emo-present/src/presenter/
├── motion_subject.rs           # (90)  相が読む、対象の今の姿
├── motion_subject_tests.rs     # (150)
└── motion_warp_tests.rs        # (500) 4 つの相手の動きの途中の画素（WARP）
crates/areka-runtime/src/
├── frame/drain_fold.rs         # (170) drain_resnap.rs から移す畳みと、出直しの控え
├── frame/drain_fold_tests.rs   # (180) 出直しの控え
├── frame/keyframe_motion.rs    # (260) 相
├── frame/keyframe_motion_tests.rs   # (450) 見えているか・起こす回数・1em
├── frame/keyframe_motion_frames_tests.rs # (550) 台本の並びをフレームごとに見る（要件 11・17.3）
├── frame/keyframe_motion_quiet_tests.rs  # (300) 動きの無いシェルの起床・描き直し・確保の回数
└── frame/keyframe_motion_*_tests.rs      # ほかに、題ごとの balloon・beside・count・hand・rest・skip・switch・wake
crates/areka-runtime/examples/overflow-probe/
└── motion.rs                   # (150) 最初のタスク。終わらない動きを毎フレーム当てる段
.kiro/specs/completed/element-keyframe-motion/verification/
├── README.md                   # 測った条件・結果・決めの確定。完了のとき completed/ へ移る
└── shells/                     # 測る検体の surfaces.txt（still・breath・parts・dither・wide）
```

### 変えるファイル

| ファイル（今の行数） | 変えること | 後の見込み |
|---|---|---|
| `dola/src/css_easing/mod.rs`（172） | `CssEasing::holds_until`（crate の中だけ） | 200 |
| `dola/src/runtime/timeline_manager/keyframe.rs`（231） | `PointTrack::holds_until`。今の 2 つの関数は残す | 270 |
| `dola/src/runtime/facade_keyframe.rs`（366） | `next_change` の腕 1 つ | 375 |
| `dola/src/runtime/facade_keyframe_wake_tests.rs`（300） | 固定している 1 行を直し、新しい確かめを足す（下の「dola」） | 420 |
| `areka-emo-compose/src/look_apply.rs`（868） | 子モジュールの宣言 1 つ（`#[path = "picture_facts.rs"]`）と `PictureFacts` の再輸出 | 873 |
| `areka-emo-compose/src/keyframe/mod.rs`（34） | `mod stack;` と `stack` の再輸出 | 36 |
| `areka-emo-compose/src/lib.rs`（285） | `pub mod motion;` と冒頭の説明、`PictureFacts` の再輸出 | 290 |
| `areka-emo-present/src/presenter.rs`（255）・`target.rs`（272）・`hub.rs`（392）・`show.rs`（544） | 宣言と公開。欄 `shown_serial` と、その始めの値、表示が成り立った所で進める 3 行。`presenter/replace.rs` の `DetachedState` で番号を引き継ぐ | 550 以下 |
| `areka-runtime/src/frame/drain_resnap.rs`（976） | `DrainFold`・`MAX_DRAIN_PER_FRAME`・`drain_present_commands` を `drain_fold.rs` へ移し、名前を引き直す | 907 |
| `areka-runtime/src/frame.rs`（623） | 宣言・相の呼び出し・頭の順の説明 | 642 |
| `areka-runtime/src/frame/wiring.rs`（475） | 欄 `keyframe_motion` と `balloon_author_dpi` | 482 |
| `areka-runtime/src/frame/switch.rs`（988）・`attach.rs` | `balloon_author_dpi` を書く 1 行ずつ | 990 以下 |
| `areka-runtime/src/frame/phase_cost.rs`（151）・`phase_cost_tests.rs`（164） | 相の名前 `keyframe_motion` を足し、23 を 24 にする | 同じ |
| `areka-runtime/src/frame/scale_text.rs`（404） | `arm_wake_at` を `pub(super)` にする | 同じ |
| `areka-runtime/src/lib.rs`（821） | テストの宣言。`entropy_seed` を `pub(crate)` にする | 831 |
| `wintf/src/ecs/window/window_handle.rs`（443）・`window_insets.rs`（425） | `WindowHandle::is_minimized` を公開し、`window_insets.rs` の私有の関数はそれを呼ぶ | 450 |
| `areka-runtime/examples/overflow-probe.rs`（134）・`overflow-probe/{script,drive,setup}.rs`（155・398・125） | 段 `loop:`・`fps:` と、引数 `--shell` | 440 以下 |
| `doc/keyframe-grammar.md`（354）・`doc/compat-architecture.md`（1,205） | 下の「文書」 | — |
| `.kiro/steering/structure.md`・`tech.md` | `motion/` の置き場と、dola を引く crate の説明 | — |

`text-reveal-keyframe` も `timeline_manager/keyframe.rs` と `facade_keyframe.rs` を直し、`keyframe/stack.rs` を使う。同 spec の実装は、この spec が着地してから始まる（`roadmap.md` の「C56 の実装の順」）ので、下の表の「この spec が先のとき」で進める。

| 分け合う所 | この spec が先のとき | この spec が後のとき |
|---|---|---|
| `keyframe/stack.rs` の `stack(target, composition, under, value, weight)` | 同 spec の設計の形と 3 つの式のまま、`stack_tests.rs` と一緒に作る（40 行と 80 行。`layer` のタスクの中）。後から来る同 spec は、作らずに呼ぶ | 在る物を呼ぶ。同じ関数を作らない |
| dola の `timeline_manager/keyframe.rs`・`facade_keyframe.rs` | この設計のとおり `holds_until` と `next_change` の腕を足す。同 spec が後から段階の式を切り出しても、`holds_until` は `PointTrack` の働きなので影響を受けない | 切り出された段階の関数を使い、足すのは `holds_until` と `next_change` の腕だけにする |
| `KeyframeTrack`・`KeyframeRejection::RandomIterationDelay` | 無くてよい | 使わない。`start_keyframe` は返さない理由なので、`MotionFault::Rejected` の扱いは変わらない |

ほかの仕様との重なり: `overlap-offscreen-events` が `frame.rs`・`target.rs`・`hub.rs` を、`seriko-script-triggers` が `wiring.rs` を触る。同じウェーブに置かない。`talk-fast-forward` も畳みの部分を `drain_resnap.rs` から出すが、この spec の `frame/drain_fold.rs` を使う約束である。`crate-tangle-tests-home` は `areka-runtime` の `lib.rs`・`frame.rs` のテストの宣言を直すので、後から着地する方が取り込んで合わせる。

## System Flows

### 1 フレームの順

```mermaid
sequenceDiagram
    participant D as drain phase
    participant P as EmoPresenter
    participant M as keyframe motion phase
    participant L as ShellMotions
    participant W as TickWaker
    D->>D: note targets that reappeared
    D->>P: apply show or replace
    Note over D,P: switch and window phases run here
    M->>P: motion subject
    P-->>M: world, plan, serial and visibility
    M->>L: margin
    L-->>M: margin only when it must be set
    M->>P: set target overflow
    M->>L: advance with frame time
    L-->>M: looks and next change
    M->>P: set target looks
    M->>W: wake or wake at
    Note over M: text scale phase follows
```

- 相は席ごとに 1 回、スコープの番号の順に回る。フレームの時刻は `resolve_frame_now` の 1 つだけを使う（要件 1.3）。
- シェルが替わったフレームも同じ順である。`apply_replace` が余白 0 で新しい絵を出した後、この相が新しい `Arc` を見て台帳を作り直し、余白と値を渡す。窓と絵へ書くのはその後の段なので、余白 0 の姿は画面に出ない（要件 12.2）。

### 値を求め直すかの判断

```mermaid
flowchart TB
    Start[scope]
    Has{shell has any motion}
    Gone{surface is hidden by script}
    Covered{window hidden or minimized}
    Changed{plan or em or visibility changed}
    Due{next change is due}
    Skip[do nothing]
    Clear[drop finite motions]
    Sleep[keep clocks and do not draw]
    Match[match targets and start or carry]
    Eval[tick visible motions and layer]
    Arm[arm next wake only]

    Start --> Has
    Has -->|no| Skip
    Has -->|yes| Gone
    Gone -->|yes| Clear
    Gone -->|no| Covered
    Covered -->|yes| Sleep
    Covered -->|no| Changed
    Changed -->|yes| Match --> Eval
    Changed -->|no| Due
    Due -->|yes| Eval
    Due -->|no| Arm
```

- 起こす時刻は、見えているスコープの動きの中で一番早い 1 つである。`TickWaker` の締め切りは 1 度で消えるので、相が走るたびに預け直す。
- `Clear` と `Sleep` では、値の口を呼ばず、フレームも起こさない。`dump_surface` は、口が覚えている最後の値で描く（要件 14.3）。
- `shown_plan` が無いのに見えている場面（合成メモを捨てた直後）では、前の対象の一覧のまま値を渡す。口は同じ絵を出し直すだけで番号は進まないので、台帳に「一覧をまだ作れていない」印を立て、計画が在る次のフレームで一覧を作り直す。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.2 | 始まりと値の決まり | ledger, playback | `advance`・`Playback::start` | 1 フレームの順 |
| 1.3 | 1 つの時刻 | 相 | `resolve_frame_now` | 1 フレームの順 |
| 1.4, 1.5 | 再生のオプション・動いていない間 | playback | `KeyframeRequest` | — |
| 1.6 | 別々に進む | playback | 動きごとの `DolaRuntime` | — |
| 1.7 | 間が空いたとき | playback | `tick(now)` 1 回 | — |
| 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7 | 重ね方 | layer | `Layers::put` | — |
| 2.8 | 掛ける順 | layer | 今ある `Look::matrix` | — |
| 3.1, 3.2, 3.3, 3.4, 3.5 | 単位 | layer, playback, 相 | `Basis`・`em_px` | — |
| 3.6, 3.7, 3.8 | 変形の中心 | place, PictureFacts | `center_of` | — |
| 4.1, 4.2, 4.6 | 透過度・行き過ぎ・裏返し | layer | `Layers::look` | — |
| 4.3, 4.4, 4.5 | 切り抜き | layer, PictureFacts | `SourceRect`・`Look::crop` | — |
| 5.1, 5.2, 5.3, 5.4 | まとまりの始まり | ledger | `advance`（前の一覧との比べ） | 値を求め直すかの判断 |
| 5.5, 7.4 | 親子の掛け合わせ | place, ledger | 道筋ごとの `Look`・今ある `apply_looks` | — |
| 5.6 | SERIKO を変えない | 境界 | 変えない | — |
| 6.1, 6.2, 6.4 | サーフェス自身 | place, issue, layer | `accepts`・`center_of` | — |
| 6.3 | 使えない値 | issue | `accepts`・`MotionIssue` | — |
| 6.5, 6.6 | 立つ位置とタグの働き | 境界 | 値は `Look` だけに入る | — |
| 6.7 | 箱は動かない | 相の置き場 | 今ある節の作り | 1 フレームの順 |
| 7.1, 7.2, 7.3, 7.5 | 部品 | place, issue | `targets_of`・`accepts` | — |
| 8.1, 8.2, 8.3, 8.4, 8.5 | 引き継ぎとやり直し | ledger | `EndlessKey`・道筋の比べ | 値を求め直すかの判断 |
| 8.6, 8.7, 8.8 | 見分けとオプション | place, ledger | `Place`・`EndlessKey` | — |
| 8.9 | A → B → A | drain_fold, ledger | `DrainFold::reappeared` | 1 フレームの順 |
| 9.1, 9.2, 9.3, 9.4, 9.5, 9.6, 9.7, 9.8 | 分け合う動き | ledger, playback, layer | `EndlessKey::Shared` | — |
| 10.1, 10.2, 10.3, 10.4 | 見えない間 | 相, ledger, MotionSubject | `Presence` | 値を求め直すかの判断 |
| 10.5, 10.6, 10.7 | 切り替えと読み直し | ledger | `Arc::ptr_eq` | 1 フレームの順 |
| 11.1, 11.2, 11.3, 11.4 | 同じフレーム・ちらつき | 相, ledger, layer | `set_target_looks`・`Look::is_identity` | 1 フレームの順 |
| 12.1, 12.6, 12.7 | 余白の大きさ | span, margin | `shell_margin` | — |
| 12.2, 12.3, 12.4 | 渡す時 | ledger, 相 | `ShellMotions::margin` | 1 フレームの順 |
| 12.5 | 上限 | 今ある `fit` | `set_target_overflow` | — |
| 13.1, 13.2 | 起こさない・次の始まり | dola, playback, 相 | `next_change`・`arm_wake_at` | 値を求め直すかの判断 |
| 13.3, 13.6, 13.7 | 描く時刻と測定 | 相, 測定 | W1〜W5 | — |
| 13.4 | 動いている方だけ | 相 | スコープごとの `advance` | — |
| 13.5 | 計画を作り直さない | 相 | `set_target_looks` | — |
| 13.8 | dola の直し | dola | `holds_until` | — |
| 14.1, 14.2, 14.3 | クリックと書き出し | 今ある道 | `surface_alpha_hits`・`compose_last_shown` | — |
| 14.4, 14.5 | イベント | 境界 | 送らない・判定へ渡さない | — |
| 15.1, 15.2, 15.3, 15.4, 15.5, 15.6, 15.7 | 記録 | issue, ledger, 相 | `MotionIssue` | — |
| 16.1, 16.2, 16.3, 16.4 | 動きの無いシェル | 相, ledger | `has_motion` | 値を求め直すかの判断 |
| 17.1, 17.2, 17.3, 17.4, 17.5, 17.6 | 自動の確かめ | Testing Strategy | — | — |
| 17.7, 17.8 | 実機の確かめ | Windows で測る値・実機 | `verification/` | — |
| 18.1, 18.2, 18.3, 18.4 | 文書 | 文書 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| dola | dola | 値の変わらない区間の終わりを答える | 13.1, 13.2, 13.8, 17.5 | なし | Service |
| PictureFacts | areka-emo-compose | 描いている対象の大きさと元の画像を答える | 3.2, 3.8, 4.3〜4.5 | `LookScratch`（P0） | Service |
| issue | areka-emo-compose | 受けられる値の表と、使えない動きの記録 | 6.3, 7.3, 15 | — | Service |
| playback | areka-emo-compose | 動き 1 つを dola で再生する | 1, 3.4, 3.5, 9.4 | dola（P0） | State |
| layer | areka-emo-compose | 重ねて `Look` にする | 2, 3, 4 | `Look`（P0） | Service |
| place | areka-emo-compose | 参照を引き、見分けと中心を求める | 3.6, 3.7, 6.4, 7, 8.6 | `ShellKeyframes`（P0） | Service |
| span・margin | areka-emo-compose | 要る余白を求める | 12 | `EmoWorld`（P0） | Service |
| ledger | areka-emo-compose | スコープごとの動きを持つ | 5, 8, 9, 10, 15, 16 | 上の全部（P0） | Service, State |
| MotionSubject | areka-emo-present | 相が読む、対象の今の姿 | 10, 11 | `PresentTarget`（P0） | Service |
| drain_fold | areka-runtime | 出直した対象を控える | 8.9, 10.2 | `PresentCommand`（P0） | State |
| 相 | areka-runtime | 材料を集め、値と余白を渡し、起こす | 1.3, 10, 11, 12, 13 | ledger・MotionSubject（P0） | Batch |

### dola

`next_change` は今、数の点の並びの途中なら必ず `EveryFrame` を返す。つながない値だけの並びの腕は残し、数の並びの腕を次の形にする。

```rust
impl CssEasing {
    /// `progress`（0 以上 1 未満）の答えが変わらずに続く終わり。変わり続ける形なら `None`。
    pub(crate) fn holds_until(&self, progress: f64) -> Option<f64>;
}
impl PointTrack {
    /// 割合 `p` の答えが変わらずに続く終わりの割合。変わり続けるなら `None`。
    pub(crate) fn holds_until(&self, p: f64) -> Option<f64>;
}
```

- 区間の両端が同じ値（`default` どうしを含む）なら、区間の終わりを答える。
- 両端が違うときは、区間の形に尋ねる。`steps()`（`step-start`・`step-end` を含む）は次の段、`linear()` は平らな所の終わりを答える。ほかの CSS の形と、CSS でない形は `None` で、今と同じ `EveryFrame` になる。
- **点の時刻ちょうどでは**、dola は形を通さずに点の値を答える。`step-start` のように 0 での答えが 0 でない形では、次の刻みで値が跳ぶので、`None` にして次のフレームを起こす。これを抜くと、`step-start` の動きが、始まったフレームの値のまま 1 区間止まる。
- 戻す止め方（`FadeTrack`）・文書の変化・直接の変化の答えは変えない。

**今のテストの扱い**: 設計の段で、この形を dola の写しに組み、今の単体テスト 502 本を Linux で走らせた。落ちたのは 1 本だけで、`facade_keyframe_wake_tests.rs` の `discrete_only_track_answers_the_next_point_and_numeric_steps_run_every_frame` の最後の `assert_eq!` である。このテストは、`steps(4)` の途中の答えが `EveryFrame` であることを固定している。実装では、この 1 行の期待を `NextChange::At(at_ms(250))` に、テストの名前の後半を `numeric_steps_answer_the_next_jump` に直す。

これは要件 17.5 に反しない。17.5 が直さずに通ることを求めるのは「値と動き」のテストで、この 1 行が見ているのは起きる時刻である。値を見る行は 1 つも変わらない。起きる時刻を変えることは、要件 13.8 と決定 18 が決めている。`start_keyframe` の本番の呼び手は無いので、今の使い手に返る値も時刻も変わらない。

### areka-emo-compose

#### PictureFacts（`picture_facts.rs`）

`apply_looks` が使う範囲の計算（`LookScratch::measure`）を 1 度だけ呼び、対象の全部について答える。値を当てる側と同じ計算を使うので、大きさが食い違わない。

```rust
/// 計画が描いている対象 1 つの、値を当てる前の事実。
#[derive(Clone, Debug, PartialEq)]
pub struct PictureFacts {
    pub path: PicturePath,
    /// `--clipping`・`--scaling` を掛けた後の大きさ。まとまりは今描いている絵を囲む矩形。
    pub size: (u32, u32),
    /// 切り抜きを数える座標の大きさと、値を当てていないときに見せる矩形（左・上・右・下）。
    pub source: (u32, u32),
    pub shown: [i64; 4],
}
impl DrawPlan {
    pub fn picture_facts(&self, atlas: &AtlasTable) -> Vec<PictureFacts>;
}
```

- 画像の element: `source` は切り抜く前の画像の大きさ、`shown` は静的な `--clipping` の矩形。`AtlasTable::unclipped` が答えるのは切り抜く前の絵と左上だけなので、右下は切り抜いた絵の大きさを足して求める。
- 入れ子のサーフェスを置いた element: `source` は `Fit::from`、`Fit` が無ければ置いたサーフェスの外形。`shown` は外形に、外形からはみ出して描いている絵を足した矩形で、左と上は負にもなる。値を当てる側は、はみ出した絵を切らずに描くので、外形だけにすると、当て具合 0 の `clipping` がはみ出した絵を切ってしまう（要件 4.5）。`replace` で置いた入れ子は外形の外を描かないので、外形だけにする。
- まとまりとサーフェス: `source` は `size` と同じ。`shown` は全体（サーフェスは、入れ子と同じくはみ出した絵を足す）。

#### issue（`issue.rs`）

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TargetKind { Element, Animation, PlacedSurface, ShownSurface }

pub(crate) enum Acceptance { Yes, Unsupported, NotYet }
pub(crate) fn accepts(kind: TargetKind, target: &KeyframeTarget) -> Acceptance;

#[derive(Clone, Debug, PartialEq)]
pub struct MotionIssue {
    pub surface: u32,
    pub slot: Slot,
    pub keyframe: DefId,
    pub fault: MotionFault,
    /// 借りたサーフェスの、相手のフォルダと相手での番号（`Lenders::origin` の答えから側を除いた物）。自前なら `None`。
    pub lent: Option<(String, u32)>,
}
/// 定義の身元。シェルを 1 度読み込む間だけ通じる。
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct DefId { pub shell: Option<SetId>, pub name: Arc<str> }
impl DefId {
    /// 借りた相手のシェルが書いた定義か（自前の 0 と、最初から使える `None` は偽）。
    pub fn is_lent(&self) -> bool;
}
#[derive(Clone, Debug, PartialEq)]
pub enum MotionFault {
    Unsupported(KeyframeTarget),
    NotYetUsable(KeyframeTarget),
    TooShortLap { lap: TimeSpan },
    Rejected(String),
}
/// サーフェスの中の、参照が書かれた相手。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Slot { Own, Element(ElementKey), Animation(u32) }
```

| 相手 | `translate`・`scaling`・`alpha` | `rotate`・`skew`・`clipping` | `image` |
|---|---|---|---|
| `Element`・`PlacedSurface` | 使う | 使う | `NotYetUsable` |
| `Animation` | 使う | 使う | `Unsupported` |
| `ShownSurface` | 使う | `Unsupported` | `Unsupported` |

- 台帳は（`surface`, `slot`, `keyframe`）を覚え、同じ組の 2 度目からは返さない。覚えは席に 1 つで、新しい `Arc` を見たときに空にする（要件 15.4）。
- 相は `event = "keyframe_motion_ignored"` で残す。`keyframe.is_lent()` なら `debug!`、ほかは `warn!`（要件の決定 21）。文言は `message()` が作り、相手・定義の名前・`target` か 1 回の時間を含める。`lent` が在れば、サーフェスは相手での番号で書き、相手のフォルダを添える。
- `time` の行の無い終わらない定義は、読み込みの記録（長さを 0 にした）とは別に、`TooShortLap` を 1 度残す。前の記録は「書き忘れ」、この記録は「動きを使わなかったこと」で、伝える中身が違うためである。

#### playback（`playback.rs`）

```rust
/// 動き 1 つ。
pub(crate) struct Playback { tracks: Vec<DolaRuntime>, target: KeyframeTarget, composition: Composition }

/// 今の値。`rows` の読み方は下の表。
pub(crate) struct Sampled { pub rows: [[f64; 4]; 2], pub weight: f64 }

impl Playback {
    pub fn start(applied: &AppliedKeyframe, seed: u64, now: TimePoint) -> Result<Self, MotionFault>;
    pub fn tick(&mut self, now: TimePoint);
    /// 値を当てていなければ `None`。
    pub fn sample(&self) -> Option<Sampled>;
    pub fn next_change(&self) -> NextChange;
}
```

| `target` | 実行系の数 | 値 |
|---|---|---|
| `translate-x`・`-y` | 1 | `Quad` [px, em, 割合, 0] |
| `translate` | 2（横・縦） | 同上を 2 つ |
| `scaling`・`skew` | 1 | `Pair`（1 軸の名前は `Scalar`） |
| `alpha`・`rotate` | 1 | `Scalar` |
| `clipping` | 2（px・割合） | `Quad` [左, 上, 右, 下] を 2 つ |

- 再生のオプションが在ればその値を、無ければ定義の値を頼みに入れる。`shared` の定義のオプションは `AppliedKeyframe` が捨て終えている。
- `default` の点は、どの実行系でも `PointValue::Default` にする。`fill-mode`・`delay`・間・回数・当て具合は dola の答えをそのまま使う。
- 2 つの実行系には同じ種を渡す。1 つの実行系に変数が 1 つなら、乱数は周回の順にだけ引かれるので、無作為の間が揃う。設計の段で、50 個の種・16 ms 刻みの 120 秒（37.5 万回）を比べ、当て具合と次に変わる時刻が全部一致した。まばらに刻んだ実行系とも一致した。
- 単位の混ざった点の間は、成分ごとの直線の混ぜ合わせになる。換算してから混ぜたのと同じ答えで、行き過ぎと当て具合を含む（要件 3.4・3.5）。
- 拒まれた理由は、`TooShortInfiniteLap` を `TooShortLap` に、ほかを `Rejected` にする。

#### layer（`layer.rs`）

```rust
/// 長さの単位を画素に直す基準。
pub(crate) struct Basis { pub em: f64, pub size: (f64, f64), pub source: (f64, f64), pub shown: [f64; 4] }

/// 重ねている途中の答え。軸ごとに持つ。
pub(crate) struct Layers { /* 位置・倍率・せん断・回転・透過度・切り抜き */ }

impl Layers {
    pub fn new(basis: &Basis) -> Self;
    pub fn put(&mut self, target: &KeyframeTarget, composition: Composition, value: &Sampled, basis: &Basis);
    pub fn look(self, center: (f64, f64)) -> Look;
}
```

値を v、当て具合を w、前までの答えを a とする。

| 重ね方 | 位置・せん断・回転 | 倍率・透過度 | 切り抜き |
|---|---|---|---|
| `add` | a + w·v | a × (1 + w·(v − 1)) | — |
| `replace` | a + w·(v − a) | 同左 | 同左。a の始めの値は `shown` |

- 上の表の計算は `keyframe::stack(target, composition, under, value, weight)` を軸ごとに呼んで行い、`layer` に式を書かない。`layer` が持つのは、単位の換算と、軸への振り分けと、`Look` にすることだけである。
- 値を当てていない動きは `put` を呼ばない（要件 2.4）。`translate` は横と縦の 2 つに分けてから重ねる（要件 2.7）。
- 透過度だけを、全部を重ねた後に 0〜1 へ収める。
- `clipping` を 1 度も当てていなければ `Look::crop` は `None` のままで、静的な `--clipping` がそのまま効く（要件 4.5）。
- 値が全部既定の `Look` は組に入れない（中心だけの組も入れない）。`set_target_looks` に渡る組が空になり、絵は値を当てる前の道で描かれる（要件 11.3・16.1・16.4）。

#### place（`place.rs`）

```rust
/// 見分け。スコープの中で同じ終わらない動きかを比べる。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Place(Vec<PlaceStep>);
#[derive(Clone, Debug, PartialEq, Eq)]
enum PlaceStep { Named(Arc<str>), Element(ElementKey), Animation(u32), Part }

pub(crate) struct Applied<'a> {
    pub surface: u32,
    pub slot: Slot,
    pub kind: TargetKind,
    pub place: Place,
    pub keyframes: &'a TargetKeyframes,
}
/// 道筋の指す相手に当てた参照。無ければ `None`。
pub(crate) fn applied_at<'a>(shell: &'a ShellKeyframes, path: &PicturePath) -> Option<Applied<'a>>;
/// 範囲の左上から数えた変形の中心。
pub(crate) fn center_of(kind: TargetKind, origin: Option<&[Length; 2]>, size: (u32, u32)) -> (f64, f64);
```

- 道筋を頭からたどり、`PathStep::Surface { id, .. }` で引くサーフェスを替える。部品として置かれたサーフェスも同じ番号で引くので、単独で出したときと同じ参照になる（要件 7.1）。
- `Place` は、道筋の段を次のように写した列である。element は、そのサーフェスで固有名が在れば固有名、無ければ `ElementKey`。アニメーションは、名前が在れば名前、無ければ番号。置かれたサーフェスは番号を持たない `Part`。根のサーフェス自身は空の列になる（要件 8.6）。
- 名前の段（`Named`）を足すときは、それより前の段を捨てる。固有名か名前の在る相手は、部品の中でも名前だけで見分ける（要件 8.6 の 1 つ目、文法 5 章の「別のサーフェスの同じ名前は同じ物を指す」）。名前の無い相手は、道筋の最後の名前から後ろの段で見分ける。例: 頭の部品 `surface200` の髪に `--name,髪` が在れば、`surface0` が頭を element2 に、`surface1` が element3 に置いても、髪の揺れは続く。
- `Part` に番号を入れないので、コマごとに違うサーフェスを置くまとまりの中でも、終わらない動きは続く。
- 中心の既定は、element とまとまりが真ん中、サーフェス自身（根と部品）が外形の幅の真ん中と下端。`surfaces-basepos` が先に着いていれば、宣言された点を先に見る。

#### span と margin（`span.rs`・`margin.rs`）

```rust
/// 原寸のピクセル。左・上・右・下。
pub type Margin = [u32; 4];
/// シェルの全部のサーフェスで足りる余白。
pub(crate) fn shell_margin(world: &EmoWorld, atlas: &AtlasTable, em: f64) -> Margin;
```

**1 つの相手の値の範囲**: 当てた動きを参照の順に見て、軸ごとに最小と最大を重ねる。1 つの動きの範囲は、点の値と形の行き過ぎの全部に「当てていないときの値」を足した範囲とする。`delay` の間や終わった後も含めるためである。`add` は範囲どうしの和か積、`replace` は前の範囲と合わせた範囲になる。どの動きがどの時刻に重なっても、この範囲の中に収まる。

**形の行き過ぎ**: dola の公開の `evaluate` を 257 点で読んで最大と最小を採り、同じ形は 1 度だけ数える。設計の段で、行き過ぎる形 6 つの差は 0.00001 より小さく、1 つに 0.25 ms かかった。`linear()` に 1/256 より狭い山を書いたときは数え落とし、その山で絵が切れうる。dola に範囲を答える口を足せば無くせるが、要件 13.8 の「直しをそれだけに絞る」に反するので足さない。

**矩形の写し**: 倍率・せん断・回転の範囲から行列の 4 つの数の範囲を作り、絵の角と中心の範囲の端の組を全部試して、外接の矩形を採る。せん断の範囲が 90 度を跨ぐときは無限になるので、余白の上限に任せる。

**同じ参照の使い回し**: 1 つのブレスを多くのサーフェスに当てると（`surface0-999` に `keyframe,呼吸`）、サーフェスは同じ `Arc<TargetKeyframes>` を分け合う。値の範囲は、この `Arc` の実体・相手の種類・換算に使う大きさ（最小と最大。まとまりは、`bind` では全体で 1 組、ほかの描き方ではコマの大きさごとに 1 組）を鍵に覚え、同じ組は 1 度だけ求める。覚えは `shell_margin` を 1 回呼ぶ間だけ持つ。

**歩き方**: 数える物は `plan_bounds.rs` と同じで、全部のサーフェスの element・element が置くサーフェス・全部のアニメーションの描く pattern である。サーフェスごとに次の 2 つの矩形を 1 度だけ求めて覚え、置く側へ `Fit` と位置を掛けて渡す。再帰を使わず、明示のスタックで後ろから回る。手間は、サーフェスごとの行の数の和と、上の使い回しで残った参照の数の和に比例する。

`SurfaceMaster::elements` の行は `ElementKey` の `nth` を持たない。並びは番号の順なので、同じ番号の続きを数えて求める（`plan_static.rs` と同じ数え方）。

| 矩形 | 中身 |
|---|---|
| `rest` | 値を当てないときの、全部の絵を囲む矩形 |
| `moved` | 動きが元の場所より外へ出した所。辺ごとに `Option` で持ち、元より外へ出ない辺は「無し」にする |

- 動きの当たった相手の `moved` は、次の 2 つの、辺ごとに外側の方である。⑴ 相手の `rest` を写した矩形のうち、写す前の `rest` より外へ出た辺。⑵ 中の `moved` を写した辺（`rest` より内側に在っても捨てない）。⑵ で写す矩形は、「無し」の辺を `rest` の辺で埋めた物とし、写した結果は中の `moved` に在った辺だけを採る。回転・せん断・負の倍率は辺を入れ替えるので、置いたサーフェスに当たっているときは、`rest` と中の `moved` を合わせた矩形を写し、4 辺とも採る。
  - 置いたサーフェスが縮むとき（倍率の最小が 1 未満で、回転・せん断・負の倍率は無い）は、中の絵が変形の中心へ寄る。中心が、`rest`（開いた辺を足した物）の辺と、その側で一番内側に在る絵の辺との間に在るとき（外の辺と同じ位置も含む）は、位置の動きを足した中心も、その辺の `moved` の候補に入れる。
    - 黒い下地（`asis`）の辺と、外形で切る置き方（`replace`）の外形の辺も、絵の辺として数える。切れた所の辺も、縮むと中心へ寄るからである。
    - 候補は中心そのものなので、本当に届く所より広めに見積もることがある。足りない側には外れない。
    - 足りなくならない例: 外形 0〜100 の左の外に中心（-10）が在り、もっと外（-60）に止まった絵が在る部品の中で、0〜10 の点が中心へ寄る。
  - 足りなくならない例: 外形 0〜100、止まった絵が -50〜-10、0〜40 の腕が左へ 30 振れ、サーフェス自身が縦に呼吸する。左の余白は 30（⑴だけだと 0 になり、腕が切れる）。
  - 付けすぎない例: -50〜-10 の絵に `translate-y` だけを当てる。左の余白は 0。
- `clipping` の動きは、静的な `--clipping` より広く見せうる。切り抜きが開いて見えうる矩形は、`rest`・`moved` とは別に「開いた辺」として持ち、置く側へ `Fit` と位置を掛けて渡す。開いた辺だけでは余白にならない（要件 12.7）。
  - 相手か、相手を置いたサーフェスに位置・倍率・せん断・回転の動きも当たっているときは、`rest` に開いた辺を足した矩形を写す。
  - 外へ出たかを比べる相手は、絵 1 枚なら元の `rest`、置いたサーフェスなら `rest` に開いた辺を足した矩形とする。
  - 足りなくならない例: 外形 0〜100 の中で、切り抜きが 10 から 100 へ開く絵を持つ部品が、右へ 30 動く。右の余白は 30。
- まとまりは、大きさと変形の中心が、そのとき描いているコマで決まる。
  - `bind` は全部の pattern を同時に描く。全部を合わせた矩形に動きを当てる。`%` は、描きうる一番小さい大きさと一番大きい大きさの両方で換算し、中心は、1 つだけ見えるときと全部が重なるときの範囲で採る。
  - ほかの描き方はコマを 1 つずつ出す。コマごとに、そのコマの大きさと中心で動きを当て、写した結果を合わせる。離れたコマを合わせた矩形には当てない（どのコマも外へ出ないのに余白が付くため。要件 12.6）。
    - 付けすぎない例: 幅 100 の中で、x=10 と x=80 に在る幅 10 の絵を 1 つずつ出し、200% まで広げる。余白は 0。
  - まとまりの中に入れ子になったアニメーションは、隠れていることがある。大きさと中心は「いつも描く物だけ」から「全部」までの範囲で採る。
  - `import` の絵もまとまりと一緒に動くので数える。`insert` したアニメーションは、自分の動きと、差し込んだ側の動きの両方で動く。
  - `base` は X・Y を使わず、そのサーフェスの element を隠す（読み込みが X・Y を 0 にし、`bind` の 2 つ目からの `base` は `overlay` に直している）。
- 根のサーフェスでは、受けられる `target` だけを数えてサーフェス自身の動きを掛け（開いた辺と縮むときの決まりは、置いたサーフェスと同じ）、外形から `moved` がはみ出す幅を切り上げる。
- 全部のサーフェスの辺ごとの最大が、シェルの余白になる。透過度と切り抜きは数えない（要件 12.7）。始められない動きも数えない。
- 元から外形の外に在る絵は、動きがさらに外へ出したときだけ数える（要件 12.6）。
- 自分へ戻る入れ子は、戻る枝を飛ばす。循環の在るシェルでは余白が足りないことがある（循環は読み込みが記録している）。

部品としてだけ使うサーフェスも、`\s` で単独で出せるので根として数える。そのため、小さい部品の中の動きでも余白が付くことがある。

#### ledger（`ledger.rs`）

```rust
/// 席 1 つの動きの全部。スコープごとの台帳と、1 度だけ残す記録の覚えを持つ。
pub struct ShellMotions { /* 種・記録の覚え・スコープごとの台帳 */ }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Presence {
    /// 絵が出ている。
    Seen,
    /// 面は出ているが、窓が隠れているか最小化されている。
    Covered,
    /// `\s[-1]` か、描く絵が無い。
    Gone,
}

pub struct MotionInput<'a> {
    pub scope: u32,
    pub world: &'a EmoWorld,
    pub atlas: &'a AtlasTable,
    pub plan: Option<&'a DrawPlan>,
    /// 表示中のサーフェスの番号。計画の無いフレームでも在る。面が出ていなければ `None`。
    pub surface: Option<u32>,
    pub shown_serial: u64,
    pub presence: Presence,
    /// このフレームの指令で出直したか。
    pub reappeared: bool,
    pub em: f64,
    pub now: TimePoint,
}

pub struct MotionOutput<'a> {
    /// 渡す値の全部。`None` は、渡し直さなくてよい。
    pub looks: Option<&'a Looks>,
    pub next: NextChange,
}

impl ShellMotions {
    pub fn new(seed: u64) -> Self;
    /// シェルのどこかで動きが当たっているか。確保しない。
    pub fn has_motion(&mut self, scope: u32, keyframes: &Arc<ShellKeyframes>) -> bool;
    /// 渡す余白。渡し直さなくてよければ `None`。
    pub fn margin(&mut self, scope: u32, world: &EmoWorld, atlas: &AtlasTable, em: f64) -> Option<Margin>;
    pub fn advance(&mut self, input: MotionInput<'_>, issues: &mut Vec<MotionIssue>) -> MotionOutput<'_>;
    /// 値を画面に映せなかった。次に呼ばれたとき、もう 1 度値を返す。
    pub fn looks_failed(&mut self, scope: u32);
    /// 見た目の変化が `widths` の内なら値を渡さない台帳にする。`Widths::EVERY_CHANGE` なら、値が変わるたびに渡す
    pub fn skipping(self, widths: Widths) -> Self;
    /// 絵の 1 画素が物理画素のいくつに当たるか。倍率が替わるか `redrawn` なら、次の答えで今の時刻の値を渡す
    pub fn on_screen(&mut self, scope: u32, scale: f64, redrawn: bool);
    /// 在るスコープだけを残す。
    pub fn retain_scopes(&mut self, keep: impl Fn(u32) -> bool);
}
```

スコープの台帳は次を持つ。

| 欄 | 中身 | 寿命 |
|---|---|---|
| `keyframes` | 今のシェルの `Arc<ShellKeyframes>` と、動きが 1 つでも在るか | 別の実体を見たら、台帳ごと作り直す |
| `endless` | 終わらない動きの列。鍵は `Shared(DefId)` か `Own { place, DefId, 再生のオプション }`。違うシェルの同じ名前の定義は別の鍵になる | 台帳と同じ |
| `targets` | 今描いている相手の列。`PictureFacts`・中心・参照の順に並べた動き | 計画が替わったら作り直す |
| 回数の決まった動き | `targets` の相手が、道筋ごとに直に持つ | 道筋が消えるまで |
| `next`・`em`・`margin` | 前に答えた物 | 台帳と同じ |

**相手の列を作り直すとき**（計画の番号が変わった・出直した・`Seen` に戻った）:

1. 計画の対象を頭から見て、`applied_at` で参照を引く。参照の無い対象は載せない。
2. 終わらない動きは、鍵が同じ物が `endless` に在ればそれを指し、無ければ今の時刻で始めて足す。鍵にオプションが入るので、オプションの違う動きは別の動きになる（要件 8.8）。
3. 回数の決まった動きは、前の列に同じ道筋が在ればそのまま移し、無ければ今の時刻で始める。道筋は根のサーフェスの番号で始まるので、別の番号に替われば必ず始め直しになる（要件 8.2）。出直したときは、前の列を空とみなす（要件 8.9・10.2）。
4. 始められない動きは、記録を 1 度残して飛ばす。

回数が「決まっている」かは、再生のオプションで上書きした後の回数で決める。

**見えない間**: `Gone` では `targets` を空にし、`endless` は残す。`Covered` では動きを変えず、出直しの印だけを次に `Seen` になるまで覚える。印は、`reappeared` が真のときと、表示中のサーフェスの番号（`MotionInput::surface`。計画が無いフレームでも分かる）が前のフレームと違うときに立てる（隠れている間に別のフレームで A → B → A と替わっても、戻ったときに回数の決まった動きを頭から始める。要件 8.2）。どちらでも刻まない。`Seen` に戻ったとき、1 度の `tick(now)` で今の時刻まで進む。100 ms の周回を 8 時間分進めても、1 つで 1 ms かからなかった（設計の段で、最適化した組み立てを Linux で測った）。計画の無いフレームでは、前の対象の一覧が表示中のサーフェスの物ならその場で始め直し、別のサーフェスの物なら計画が来るまで始め直しを待つ（二重に始めない）。

**値を求めるとき**: 今見えている相手の動きだけを刻み、参照の順に `Layers` へ重ねて `Look` にする。`next` は、その動きの `next_change` の中で一番早い物である。

**余白**: 台帳ができたときに 1 度見積もる。その後は、1em が変わったときだけ見積もり直し、どれかの辺が前より大きくなるときだけ、辺ごとに大きい方を渡す（要件 12.4）。小さくなるだけなら渡さない。余白が 4 辺とも 0 なら 1 度も渡さない。

**種**: 動きを始めるたびに、席の種に 1 ずつ足した数を使う。`with_seed` は、隣り合う数からも離れた乱数の列を作る。

### areka-emo-present

#### MotionSubject（`presenter/motion_subject.rs`）

```rust
pub struct MotionSubject<'a> {
    pub world: &'a EmoWorld,
    pub atlas: &'a AtlasTable,
    /// 今表示に使っている計画（`shown_plan` と同じ）。
    pub plan: Option<&'a DrawPlan>,
    /// 表示の指令で面が出ているか（窓が隠れているかは含まない）。
    pub shown: bool,
    /// 表示中のサーフェスの番号（`current_surface_id`）。計画が無くても在る。
    pub surface: Option<u32>,
    /// 面・着せ替え・コマのどれかが替わるたびに進む番号。
    pub shown_serial: u64,
    pub window: Entity,
    pub author_dpi: u16,
}
impl EmoPresenter {
    pub fn motion_subject(&self, target: TargetId) -> Option<MotionSubject<'_>>;
}
```

`shown_serial` は、`apply_show` が `last_show` を書き替える所で、前と違うときだけ 1 進める。装着の作り直し・差し替え・時間つきの窓の出し直しも全部この漏斗を通るので、相が契機を 1 つずつ拾わなくてよい。ただし差し替え（`presenter/replace.rs` の `apply_replace`）は対象を作り直すので、`DetachedState` に番号を載せて引き継ぐ（引き継がないと 0 に戻り、前と同じ番号になりうる）。`plan` の組が要る読み口は、この 1 つにまとめる。

### areka-runtime

#### drain_fold（`frame/drain_fold.rs`）

`drain_resnap.rs` から畳みの部品をそのまま移し、`DrainFold` に `reappeared: Vec<TargetId>` を足す。畳む前の列を後ろから 1 度見て、次のどれかに当たる対象を控える。

- その対象の最後の `ShowSurface` より前に、違う番号の `ShowSurface` が在る（A → B → A と、A → B → C の両方。後の場合は番号が替わるので、控えても結果は同じ）。
- 最後の `ShowSurface` より前に `Hide` が在る（`\s[-1]\s[0]`）。

`ShowSurface` と `Hide` のほかの指令が間に在っても数える。後ろから見る途中の「対象と最後の番号」は、使い回す入れ物に置く。この 2 つの入れ物も `PresentDrainBuffers` の容量の見張り（`capacities`・`idle` の 5 つの欄）に足して 7 つにし、トークの山の後に待機の大きさへ戻す。1 フレームに 1 つの番号しか届かなければ、控えは空のままで確保も無い。無い番号 B が間に届いた場合も、出直したと数える（seriko が無い番号の代わりを選ぶので、ふつうは届かない）。

#### 相（`frame/keyframe_motion.rs`）

```rust
pub(super) struct KeyframeMotionPhase { motions: ShellMotions, issues: Vec<MotionIssue>, scopes: Vec<u32>, device: Option<Tick> }

pub(super) fn run_keyframe_motion_phase(
    wiring: &mut RuntimeWiring,
    seat: GhostSeatId,
    world: &mut World,
    frame_now_override: Option<TimePoint>,
);
```

1. 装着の前なら戻る。席に無くなったスコープの台帳を `retain_scopes` で捨ててから、フレームの時刻が無ければ戻る。同じシェルのままスコープが外れて付け直されると、窓の余白は 0 に戻る。外れたフレームで台帳を捨てておかないと、余白を渡し直せない。
2. 残りのスコープを見て、`has_motion` が真の物だけを `scopes`（使い回す）に入れる。1 つも無ければ、出直しの控えを空にして戻る。確保も口の呼び出しも起床も無い（要件 16.2）。
3. スコープごとに `motion_subject` を引き、`Presence` を決める。`shown` が偽なら `Gone`。窓に `WindowHidden` が在るか、`WindowHandle::is_minimized` が真なら `Covered`。ほかは `Seen`。
4. 1em を求める。`balloon_definitions[scope]` の面 0 の `font.height`（無いか 0 なら 12）に、シェルとバルーンの作者の DPI の比を掛ける。シェルの DPI は `motion_subject` で読む。バルーンの DPI は、`RuntimeWiring` の `balloon_definitions` の隣に 1 つ置き（`balloon_author_dpi`）、定義を書く所（起動の装着と、切り替えの後始末の `finish_balloon`）で一緒に書く。後から足すスコープは、`ScopeSources` が持つ同じ値で組み立てるので、書かない。今の面の定義を読んだときの DPI なので、文字の大きさと必ず揃う。ほかの 2 つの置き場は使わない。バルーンの対象の DPI は、スコープごとに置き換えの指令が届いた時点で替わるので、指令が 2 フレームに分かれると、前の文字の大きさに新しい DPI を掛けてしまう。席の標準の位置の材料の DPI は、シェルの切り替えのたびにファイルから読み直されるので、読み込み済みのバルーンと食い違うことがある。バルーンの定義の無いスコープは 12 とし、比は掛けない。
5. `motion_subject` が無いスコープでは `margin` を呼ばない（渡せなかったことを台帳は知らない）。`margin` が値を返せば `set_target_overflow` へ渡す。見えていない間も行う。
6. `advance` が値を返せば `set_target_looks` へ渡す。`Err` なら `looks_failed` を呼ぶ。描けない間は起こさず、次に相が走ったときに渡し直す（失敗の記録は口が残している）。計画の無いまま渡し、口が描いて計画が戻ったフレームでは、次のフレームを 1 度だけ頼む（そのフレームで替わったサーフェスの動きを始めるため）。値が画面と同じで口が描かなければ計画は戻らないので、頼まない（頼むと毎フレーム起き続ける）。
7. 返った記録を、上の「issue」の強さで残す。
8. スコープごとに `next` を見て（`set_target_looks` が `Err` を返したスコープは頼まない）、`EveryFrame` なら `wake`、`At(t)` なら `arm_wake_at(t, now)`、`Never` なら何もしない。

隠す印 `WindowHidden` は、交代の進行役が `frame_system` より前に付け外しし（`ghost_swap/director.rs`）、窓を出すのは後の `UISetup` である。そのため、印が外れたフレームの相で渡した値は、窓が出るより先に絵に載る（要件 10.4）。最小化から戻るときは OS が先に窓を出すので、戻った知らせが起こすフレームから今の値になる。同じ印を外すほかの所も、この相より前に回ることをコードで確かめた。入れ替えの入り切りはメニューから `Input` の段で動き（`areka/src/menu/mod.rs`）、スコープを足すのは同じ相の並びの頭で、席を据えるときはまだ何も出していない。

## Error Handling

| 起きること | 扱い | 記録 |
|---|---|---|
| 受けられない `target`・まだ使えない `image`・短すぎる終わらない動き・dola が拒んだ動き | その動きだけを飛ばす。同じ相手のほかの動きと絵は続く | `MotionIssue` を 1 度 `warn!`（借りた相手の定義は `debug!`） |
| 値が有限でない・絵が線につぶれる | 今ある `apply_looks` の扱い | 今ある `warn!` |
| 余白が上限を越える | 上限まで減らし、動きは続ける | 今ある `warn!` |
| 値を映せない（装置の失敗） | 今の表示を保ち、次に相が走ったときに渡し直す | 今ある記録 |
| 対象が装着されていない | そのスコープを飛ばす | 無し（装着の前はふつうに起きる） |
| 合成メモが捨てられている | 前の対象の一覧で値を渡し、次のフレームで作り直す | 無し |

## Testing Strategy

`areka-emo-compose` のテストも Windows で走らせる。Linux で走るのは dola だけである。

**dola**（`facade_keyframe_wake_tests.rs`）
- 同じ値の 2 点・`step-end`・`step-start`・`steps(4)`・`linear()` の平らな所で、区間の終わりまで起きず、起きた時刻に新しい値になる。`step-start` は点の時刻ちょうどで次のフレームを起こす（13.1, 13.8, 17.5）。
- 8 種類の `steps` と長さ 5 つと点の割合 3 つの組で、答えた時刻の 2 刻み（200 ns）前まで値が変わっていない。
- 直した 1 行のほか、今のテストを直さずに通す（17.5）。ほかが落ちたら、テストを直さずに止めて報告する。
- 式が dola の中で 1 つであることを固定する。`KeyframeTrack` が着地していれば、同じ定義（`default` の点・無限の回数・4 種の `fill-mode`・行き過ぎる形を含む。無作為の間は除く）を `KeyframeTrack::sample` と `start_keyframe` で計算し、値と当て具合が一致する。この spec が先に着くときは比べる相手が無いので、`text-reveal-keyframe` の突き合わせのテスト（`keyframe_track_tests.rs`）がこの確かめを受け持つ。

**計算**（`areka-emo-compose`）
- `playback_tests`: `fill-mode` 4 つ × `delay`・間・終わった後の表、負の `delay`、オプションの上書き 6 つ、飛び飛びの刻みと毎フレームの刻みが同じ値になる、2 つの実行系の間が揃う（1.2, 1.4, 1.5, 1.7, 9.4）。
- `layer_tests`: 順を入れ替えると答えの変わる組（`add` と `replace`・`translate` と `translate-x`）、`default` との間の混ぜ方、行き過ぎと透過度の収め方、`em`・`%`・px の混ざった点、切り抜きの `default` と静的な `--clipping`（2.1〜2.8, 3.1〜3.5, 4.1〜4.6, 17.2）。
- `place_tests`・`picture_facts_tests`: 固有名・同じ番号の 2 行・部品の中・コマごとに違うサーフェスの見分け、足元、`--clipping`・`--scaling`・入れ子の大きさ（3.6〜3.8, 6.4, 7.1〜7.3, 8.6）。
- `ledger_tests`・`ledger_carry_tests`: 要件 5・8・9・10・15 の項目を 1 つずつ、`MotionInput` の列で確かめる。分け合う動きが 2 つの相手で同じ進み方をし、中心と `%` は別になる。別の `Arc` で全部が消え、席の別の台帳は変わらない。違うシェルの同じ名前の定義（分け合う動きも）は別の動きになり、記録も別に 1 件ずつ返る。
- `margin_tests`・`span_tests`: 上の「足りなくならない例」「付けすぎない例」を数で固定する。無作為の組には、動きの入れ子と、元から外形の外に在る止まった絵を入れる。値の範囲から求めた矩形が、時刻を細かく刻んで `Look::matrix` で写した矩形を全部含む（無作為に作った 200 組）。透過度だけ・外へ出ない動き・元から外に在る絵で 0。部品・まとまり・サーフェス自身・行き過ぎ・重なり（12.1, 12.3, 12.4, 12.6, 12.7）。

**描画**（`areka-emo-present`、WARP）
- `motion_warp_tests`: element・まとまり・サーフェス自身・部品の中の 4 つで、動きの途中の時刻の画素を読み戻す（位置・倍率・回転・透過度・切り抜き）。終わった後の画素が、動きの無いシェルと一致する。`compose_last_shown` が同じ絵を返す（11.3, 14.3, 17.4）。

**フレーム**（`areka-runtime`）
- `drain_fold_tests`: A → B → A・A → `Hide` → A・間にほかの指令・同じ番号の再指定・2 つの対象（8.5, 8.9, 10.2）。
- `keyframe_motion_frames_tests`: `\s` と動きを同じフレームに重ねる並び・`alpha` が 0% で始まる動きの最初のフレーム・シェルの切り替え・`\b` で 1em が変わらないことを、フレームごとの `Looks` と余白で見る（3.3, 10.4, 10.5, 11.1, 11.2, 11.4, 12.2, 17.3）。
- `keyframe_motion_tests`: `Covered`・`Gone` で口を呼ばない、止まっている間の起床 0 回・描き直し 0 回、`At` の預け直し、2 つのスコープの片方だけが描き直される、計画を組み直さない（10.1〜10.3, 13.1〜13.5, 17.6）。
- `keyframe_motion_quiet_tests`: 動きの無いシェル・定義だけのシェル・`--name` だけのシェルで、起床・描き直し・確保の回数と記録と画素が、相の無いときと同じ（16.1〜16.4, 17.6）。
- 今の `frame_overflow_parity_tests` の並びに、動きの在るシェルで `\![move]`・位置の記憶・箱の位置が変わらない確かめを足す（6.5〜6.7, 14.1, 14.2）。

**実機**（`verification/README.md` に結果を書く。行えない項目は「確かめていない」と書く）
- 要件 17.7 の ⑴〜⑹。下の W1〜W9 を含む。

## Windows で測る値

W1 は最初のタスクで測る。台帳を作る前に、`overflow-probe` に足す段で、正弦の値を毎フレーム `set_target_looks` へ渡し、同じ窓を動かさないときと並べる。残りは実装の後に、本物の areka と `verification/shells/` のシェルで測る。W1 も本物で測り直し、結果を確定させる。1 回の窓は 7 分、release、`tools/perf/check-quiet.ps1` が静かと答えた状態で行う。

| # | 測ること | 仮の答え | 合格の線 | 外れたら直す所 |
|---|---|---|---|---|
| W1 | サーフェス自身に呼吸が 1 つ在る待機の CPU と GPU | 画面の更新ごとに描いて収まる | areka 全体の CPU が 3.0% 未満。GPU は差を記録する | 無駄を減らして測り直す（下の節）。見た目が変わらない時刻は飛ばす（「描く時刻を選ぶ」）。一律の間引きはしない |
| W2 | W1 に、element とまとまりの動きを足した待機 | 同上 | 同上 | 同上 |
| W3 | `blend-dither` の絵が動き続ける待機 | 同上 | 同上 | 同上 |
| W4 | 余白を外形の長い辺の半分まで広げた W1 と、GPU のメモリ | 上限まで広げた実測（待ちで 350 MiB・動きで 580 MiB の増え）より小さい | CPU 3.0% 未満。メモリは値を記録する | 余白の見積もりを細かくする（まとまりの中心の範囲・根として数えるサーフェス）。作りは変えない |
| W5 | 動いている絵の上にカーソルを置いた W1 | 透過の判定が α を読む分だけ増える | CPU 3.0% 未満 | 判定の回数を、値が変わったフレームに 1 回までにする（`wintf` の `clickthrough/controller.rs`）。範囲が wintf に広がるので、直す前に開発者へ報告する |
| W6 | 最小化から戻した瞬間 | 前の絵が 1 フレーム見えうる。次の描き直しから今の値 | 前の絵が残り続けない | 戻った知らせで `TickWaker` を起こす所を足す |
| W7 | 起動の最初の表示と、シェルの切り替えで、余白のために絵がずれないか | 最初の表示はずれない。切り替えは 1 コマずれることがある | 最初の表示で 0 回 | 台帳を作る前に余白だけを渡す所を、装着の相の後へ移す |
| W8 | 斜めに回した絵と、切り抜きの縁 | 目に付かない（決定 15 の 3 つの範囲） | 目に付かない | `areka-emo-present` の葉の縁の扱い。画素が変わってよい範囲は決定 15 |
| W9 | サーフェス 1,000 個・参照 1,000 行のシェルと、1 つのブレスの参照をサーフェス 1,000 個で分け合うシェルの、余白の見積もり | 50 ms 未満 | 切り替えのフレームが 100 ms を越えない | 読み込みのスレッドで先に求めて `ShellTarget` に持たせる |

W1 は 30 回毎秒でも線を越えた（値と内訳は `verification/README.md`）。拡大縮小・回転は、描くたびに Direct2D の行列で行う。描き終えた窓の絵を合成器（窓の Visual の変形）で伸ばす形は、絵がぼけ、当たり判定の絵ともずれるので採らない。代わりに、次の「描き直しの無駄を減らす」を行う。

### 描き直しの無駄を減らす

呼吸 1 回の描き直しは、絵を 4 回描いている。⑴ 動くサーフェスの中身を作業用の絵へ、⑵ それを動きの行列で「原寸のまとめ」の絵へ、⑶ それを画面の倍率で入れ物へ、⑷ 入れ物を描画面へ。

| 直し | 中身 | 品質の条件 |
|---|---|---|
| 余分な層を積まない | 表示倍率 100% で、外のまとめの中身が `SOURCE_OVER` の内のまとめ 1 つだけのとき、外の層を積まず、層の範囲で切って内のまとめを描く。外のまとめは、層で描く条件（重ね方が `SOURCE_OVER`・`crop` が無い・物理への変換が整数の平行移動）を満たし、不透明度が 1 のときに限る | 8 ビットの合成では、画素が今と同じ。16 ビット浮動小数（F16）の合成では、下に画素が在る所で半精度の丸め 1 つ分（値が 1 以下なら 2^-11）まで違ってよい |

次の 2 つは、画素が今より悪くなるので採らない。

- **100% でない表示倍率で、2 つの行列を掛け合わせて 1 度に描く**: 次の 3 つを同時に守れる決まりが無い。⑴ 余白の有無で外形の中の画素が変わらない（`areka-emo-present` の今のテスト）。⑵ 細かく描いた正解の絵から、今より遠くならない。⑶ 動きの始まりと終わりで、縁の画素が跳ばない。
- **控えの絵より小さい 1 枚を、大きい絵の一部に描いて使い回す**: 試した描き方では、縁の画素が変わる（最大 62/255）。

描いた絵を次の回へ使い回して描画を省くことはしない。この直しは、動きの実装が終わってから行う。入れ物への描画を省くことと、フレームの処理を減らすことは、この仕様では行わず起票する。測り直しても線を越える分は受け入れる。

### 描く時刻を選ぶ

守るのは、描いた時刻と値の対応である。値は、いつ描いても、その時刻から求める。負荷で描けなかった時刻は飛ばし、後から追いつくための描画はしない。dola は時刻から値を求めるので、飛ばしてもその後の値は変わらない。

- 前に描いた値から見た目がほとんど変わらない時刻は、描かない。見た目の変化は、対象の四隅が画面の上で動く距離と、透過度の差で測る。幅は 1/4 画素と 1/255 である（毎回描いた絵と実機で見比べ、違いが見えなかったので確定した）。切り抜きの変化は、辺が動く距離で測る。
- 比べる相手は、最後に描いた値とする。小さな変化が積もれば必ず描くので、ずれは溜まらない。
- 描かない間は、フレームも起こさない。次に描く時刻は、今の変わり方から見積もる。点の時刻（値が跳ぶ時刻や、動きの始まりと終わり）は越えて休まない。止まる直前の最後の値は必ず描く。
- 表情・着せ替え・コマが替わったフレームでは、変化が小さくても描く。
- 次に描く時刻の見積もり: 動きごとに、同じ種と同じ始まりの下見用の再生を持つ。今の時刻から、画面の更新の間隔ごとに最大 32 回先の値を求め、見た目が幅より変わるか、動きが始まる・止まる・待つ手前で止める。最後に確かめた時刻の直後に起こす。下見用の再生は先へだけ進める。
- 更新の間隔は、続けて描いた 2 つのフレームから覚える。値を 2 回続けて渡した間は、先を見ずに更新ごとに描く。
- 限界: 先の値は、更新が来る見込みの時刻より間隔の 1/8 後ろで確かめる。更新 1〜2 回分より短い間に行って戻る鋭い山では、更新 1 回の間だけ、ずれが幅を越えることがある。描いた値は、いつもその時刻の値である。
- 比べるために、環境変数 `AREKA_KEYFRAME_DRAW_EVERY_CHANGE=1` で、値が変わるたびに描く動きへ戻せる。

ほかの行が外れても、直しは表に書いた所に収まる。

## Performance

- 動きの無いシェル: スコープごとに `Arc` の実体の比べと真偽の読みだけが増える。
- 動きの在るシェルで値が変わらない間: 相は番号・1em・時刻を比べて、預け直すだけで戻る。
- 値が変わる間: 見えている動きの数だけ `tick` し、対象の数だけ `Look` を作る。`tick` は入れ物を確保するので、動いている間の確保の回数を W1 と一緒に記録する。
- 値がゆっくり変わる間: 1 回の起床で、値を最大 33 回求める。値を求める回数は更新ごとに描くときとほぼ同じで、減るのはフレームの処理と描画である。動き 1 つにつき、再生を 2 つ持つ。
- 計画が替わったフレーム: `picture_facts` が列と道筋を確保する。コマ送りのたびに起きる。
- 余白の見積もり: シェルを読み込むごとに、スコープの数だけ走る。手間の数え方は「span と margin」の「歩き方」。

## 文書

### `doc/keyframe-grammar.md` に足す文

実装のときに、次のとおり直す。ほかの行は変えない。

**3 章、`em` の行を次に置き換える。**

> - `em` は文字の高さ。絵と窓に当てたときは、そのスコープのバルーンの面 0 の `font.height`（書かれていないか 0 なら 12）。シェルとバルーンの作者の DPI が違うときは、「シェルの DPI ÷ バルーンの DPI」を掛ける。`\b` や `\f[height,…]` で変えた大きさは使わない。

**3 章、`em` の行の後に足す。**

> - `%` のもとになる自分の幅・高さは、`--clipping` と `--scaling` を掛けた後の大きさ。アニメーションのまとまりでは、今描いている絵の全部を囲む矩形で、コマが替わって矩形が変われば、`%` と変形の中心もそこから数え直す。
> - `clipping` の数え方は相手で違う。element では、元の画像の中の位置（`%` は元の画像の幅・高さに対する割合）。アニメーションのまとまりでは、まとまりの絵の左上から数えた位置（`%` はまとまりの幅・高さに対する割合）。X=60 に置いた 40×40 の帽子 1 枚のまとまりなら、`0 0 20 40` は帽子の左半分を見せる。

**4 章、「違う `target` どうしは互いに影響しない。」を次に置き換える。**

> - 違う値（位置・倍率・せん断・回転・透過度・切り抜き）の `target` どうしは互いに影響しない。2 つの値を取る名前（`translate`・`scaling`・`skew`）は、横と縦の両方に当てたのと同じ。`translate` で `10 -20` ずらした後に `translate-x` の `replace` で `0` を当てると、横は 0、縦は -20 になる。

**5 章「サーフェス自身」の箇条書きの最後に足す。**

> - シェルの中に置いた文字の箱（窓を持たないバルーン）は、サーフェス自身の動きで動かず、薄くもならない。

**6 章の表、「表情が替わった」の行の次に足す。**

> | 終わらない動きの再生のオプションが、表情ごとに違う | 別の動きとして扱う。新しい方はそのオプションで頭から始まり、元の動きの時計も進む。元の表情に戻れば、進んだ所から続く |
> | 今と同じ番号の `\s` が来た | 何も始め直さない |
> | 待ちを挟まずに別の表情へ替えて戻した（`\s[1]\s[0]`）・`\s[-1]` で消してから出した | 絵がもう一度出たと数える。回数の決まった動きは頭から、終わらない動きは続きから |
> | 着せ替えやコマで絵が出た・消えた | 画面に見えている絵を前と比べて決める。出た絵の回数の決まった動きだけが頭から始まる。アニメーションが、絵を消さずに始め直されたときは、始め直さない（毎回動かすには、最後に絵を消すコマ `-1` を書く） |
> | 窓が隠れている・最小化されている | 時計だけが進む。戻ったときは今の時刻の姿から続き、始め直さない |

**6 章の最後の段落（「同じ物」の見分け）を次に置き換える。**

> 「同じ物」の見分け: element は、固有名が在れば固有名、無ければ element の番号と、同じ番号の行の中の何行目か。アニメーションのまとまりは、名前が在れば名前、無ければアニメーションの番号。部品の中に在る、固有名も名前も無い絵は、部品を置いた場所（置いた element の固有名か、番号と何行目か）も含めて見分ける。スコープに表示したサーフェス自身は、キーフレームの名前だけ。これに、キーフレームの名前と再生のオプションが同じなら「同じ動き」になる。同じ動きの絵が 2 つ以上見えているとき、終わらない動きは 1 つの時計で揃い、回数の決まった動きは絵ごとに、出た時から動く。表情ごとに element の番号が違う絵を続けて揺らすには、同じ `--name` を書く。`option,shared` の定義は、スコープとキーフレームの名前だけで見分ける。違うシェルの同じ名前の定義は、別の名前として扱う（5 章の「借りたサーフェス」）。

「台本で当てた動き」の行と、台本の章は `keyframe-script-control` が扱うので触らない。

### `doc/compat-architecture.md` §8

「はみ出した絵と余白」の節の後に「### キーフレームの動き（正典に無い書き方）」を足す。項目は次のとおりで、それぞれに出典の仕様名と要件の番号を付ける。

1. 動く相手と値、まだ使えない値（`image`・`offset-distance` の仲間・台本の `keyframe` と `transition`）。文法の文書へのリンク。
2. 動きの見分けと、頭からやり直す時・続く時。A → B → A、`\s[-1]`、最小化、着せ替え、コマ。窓が隠れている間に別のサーフェスへ替わって戻ったときは、回数の決まった動きが頭から始まること。コマごとに違うサーフェスを置くまとまりでは、その中の回数の決まった動きがコマのたびに頭から始まること。
3. 無い番号を挟んだときも、出直したと数えること。
4. 分け合う動きの始まりと寿命。
5. サーフェス自身: 足元が中心、`rotate`・`skew`・`clipping` は使えずに記録、立つ位置とバルーンは動かない、箱は動かず薄くもならない。
6. 余白: シェルの全部のサーフェスから 1 度だけ見積もり、切り替えまで保つ。1 つの表情だけが大きく動いても窓は広い。余白が在ると外形の外の止まった絵も見える。1em が大きくなったときだけ広げ直す。部品としてだけ使うサーフェスも数えるので、小さい部品の動きでも窓が広がりうること。数え落とす 2 つの場面（循環する入れ子・`linear()` のごく狭い山）。
7. クリックは今見えている絵の濃さで決め、当たりの名前の範囲は動かない。`dump_surface` は今の値、隠れている間は最後の値で描く。見切れと重なりの判定に動きを入れない。新しいイベントは無い。
8. 描く速さと、測った結果への道（`verification/README.md`）。最小化から戻った瞬間の絵。
9. 記録の種類（受けられない値・100 ミリ秒より短い終わらない動き・まだ使えない値）。合成シェルで借りた相手が書いた定義は debug になること。違うシェルの同じ名前の定義は別の動きになること。

直す所は 4 つ在る。「はみ出した絵と余白」の「本番に余白を渡す呼び手はまだ無い（…）」を「シェルの側の動きが要る分だけ渡す（次の節）」に、「後から当てる値」の「値を渡して動かす側は後続の仕様が作る」を「動かすのはキーフレームの動き」にする（要件 18.2）。「キーフレームの定義と参照」の節では、頭の「**絵はまだ動かない**（この節の最後の表）」を、シェルの側の動きが使えることと「キーフレームの動き」の節への案内に直し、最後の表の「絵を動かすこと（3 か所の参照の全部）」の行を消す。

## 決めたこと（設計の話し合い・2026-12-30）

要件の話し合いの 19 件に加えて、次の 8 件を推奨案で確定した。承認の判断は、開発者が `/kiro-wave` の親セッションに任せた。

| # | 問い | 決め | 理由 |
|---|---|---|---|
| 1 | GPU の負荷に合格の線を置くか | 置かず、動かないときとの差を記録する | 要件 13.6 の線は CPU だけ。GPU は機種の差が大きい |
| 2 | dola の起きる時刻のテスト 1 行を直してよいか | その 1 行だけを新しい答えに直す。ほかの今のテストが落ちたら、直さずに止めて報告する | 値と動きは変わらず、変わるのは起きる時刻だけ |
| 3 | `time` を書き忘れた終わらない定義で、短すぎる記録も残すか | 残す。要件 15.6 に、これに当たらないと書き足した | 「書き忘れ」と「使わなかった」は伝える中身が違う |
| 4 | 部品としてだけ使うサーフェスを、余白の根に数えるか | 数える | `\s` で単独で出せる。小さい部品の動きでも窓が少し広がりうる |
| 5 | コマごとに違うサーフェスを置くまとまりで、その中の回数の決まった動き | コマが替わるたびに頭から始める。終わらない動きは続く | 要件 8.4 |
| 6 | `linear()` の 1/256 より狭い山を数え落とすこと | 受け入れ、§8 に書く | 要件 13.8 の「直しをそれだけに絞る」 |
| 7 | 自分に戻る入れ子の在るシェルで、余白が足りないことがあること | 受け入れ、§8 に書く | 書き間違いで、読み込みのときに記録が残る |
| 8 | 計算と台帳の置き場 | `areka-emo-compose/src/motion/`。新しいクレートは作らない | 余白の見積もりが、クレートの外に出していない読み口を使う |

2026-12-31 に、着地した `keyframe-definition` との突き合わせで、開発者が次の 3 件を推奨案で確定した。

| # | 問い | 決め | 理由 |
|---|---|---|---|
| 9 | 違うシェルの同じ名前の定義を、同じ動きとみなすか | 別の動きとする。定義は、書いたシェルと名前の組（`DefId`）で見分ける | 文法 5 章の「借りたサーフェス」と、渡される値の身元に合わせる |
| 10 | 借りた相手の定義の、使えない動きの記録の強さ | `debug!`。自前の定義と、最初から使える定義は `warn!` | 合成シェルの作者が直せない。読み込みの記録と揃う |
| 11 | 同じ参照を多くのサーフェスで分け合うときの見積もり | 同じ参照・同じ大きさの範囲を 1 度だけ求める | 1 行の参照が 1,000 個のサーフェスに効きうる |

W1 の測り（30 回毎秒でも 3.0% を越えた）を受けて、開発者が次の 3 件を確定した。

| # | 問い | 決め | 理由 |
|---|---|---|---|
| 12 | 描き直しの負荷をどう減らすか | 変形は Direct2D の行列のままにし、描く段の重なりの無駄を、品質を落とさない範囲で減らす。100% でない表示倍率の重なりと、作業用の絵の作り直しは残し、起票する | 描き終えた絵の引き伸ばしは、絵がぼける |
| 13 | 出来ることをした後も線を越えたらどうするか | 受け入れて起票する。性能より、動きの実装を届けることを優先する | 動き続ける絵を描く処理は、もともと負荷がある |
| 14 | 描く回数を一律に減らすか | 減らさない。見た目が変わらない時刻だけを飛ばす | 守るのは時刻と値の対応で、描く回数ではない |

## 危険

- **クラウドで確かめられる範囲が狭い**: Linux で組んで走らせられるのは dola だけである。ほかの部品は、Windows でのテストを通すまで「通った」と書かない。
- **余白の見積もりの不足**: 足りないと、動いた絵の端が切れる。`span_tests` の「細かく刻んだ姿を全部含む」確かめを、歩き方より先に作る。

## タスクの進め方

タスクの切り方と数は `tasks.md` が持つ。数を理由に分けない。要件の範囲は削っていない。並べて進められるのは、dola・playback と layer・margin・drain_fold の 4 つで、互いのファイルに触らない。

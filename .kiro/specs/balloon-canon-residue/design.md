# Design Document: balloon-canon-residue

## Overview

バルーンの絵は、偶数の面（左向き）と奇数の面（右向き）の 2 枚で 1 組になっている。この設計は、バルーンを出す側に合う 1 枚を選ぶ決まりを 1 つの純粋な関数にし、seriko（絵を出すスレッド）・プロパティの表（台本のスレッドが読む）・装着（UI スレッド）の 3 か所から同じ関数を呼ばせる。

**使う人**: areka の利用者は、しっぽがキャラクターの方を向いたバルーンを見る。ゴーストとシェルの作者は、`balloon.defaultsurface` で最初の面を決められる。

**今との違い**: 今は台本が書いた番号の絵をそのまま出し、書かなければ面 0 を出す。変更後は、番号を組の指定として読む。配置の層が出す側をスコープごとに覚え、側が変わると面を選び直す。面の大きさが変わったときに台本の値の無いバルーンがずれる今の不具合も直す。

このドキュメントは 2026-12-23 に Linux のクラウドでコードを読んで書いた。ビルド・テスト・実機・SSP は動かしていない。「未検証」と書いた所は、実装のときに確かめる。

### Goals

- 全スコープのバルーンで、出す側に合う面を、最初の表示・`\b[ID]`・側の変化・バルーンとシェルの切り替えのどれでも選ぶ（1、2、3、4）。
- 既定の面を `balloon.defaultsurface` の 4 つの鍵から決める（5）。
- 選んだ面に、定義・位置・プロパティ・Status をそろえる（6）。
- 台本と違う番号の絵が出た理由を記録で追える（7）。

### Non-Goals

- `none` でドラッグの後に左右を入れ替える動き、`\b[名前]` の箱、`balloonc*` の相方側、`\f[disable]` の背景色、台詞の頭で既定の面へ戻す動き、`--fallback`。どれも要件の Out of scope。
- 新しい検体の書庫。

## Boundary Commitments

### This Spec Owns

- 側の 4 つの値 `BalloonDirection`（左・右・頭上・足元）と、組から面を選ぶ関数 `choose_face`・`pick_in_pair`。
- スコープごとの側の決まり `BalloonSideRule` と、それをキャラクターの窓に書く手順。
- 面の選びの材料 `BalloonFacePolicy` を、UI から seriko とプロパティの表へ配る道。同じ巡に面を出し、前の側で選ばれて遅れて届いた指令を捨てる決まりを含む。
- `balloon.defaultsurface` の読み手。
- 面の大きさが変わったとき、台本の値の無いバルーンの位置を直す処理。
- 選びの記録 `balloon_face_selected`・`balloon_default_face_missing`。

### Out of Boundary

- バルーンをどこに出すかの決まり（配置式 P5・`balloon.alignment`・`\![set,balloonalign]` の読み）。側の答えを取り出すだけで、位置の値は変えない。
- 台本の値のあるスコープの、大きさの変化の後の据え直し（`reanchor_after_balloon_resize`）。今のまま使う。
- 1 つの面をどのファイルから取るか（`resolve_balloon_faces`）。
- 可視性の制御（`balloon_visibility*`）と、`\b[-1]` の意味。
- 網羅台帳の `owner`・`owner_count` の登記（実装を始めるときに行う）。

### Allowed Dependencies

- 依存の向きは今と同じにする: `areka-parsers` → `areka-emo-compose` → `areka-emo-present` → `areka-placement` → `areka-runtime` → `areka-session`。`areka-seriko` は `areka-parsers` と `areka-emo-compose` を使い、`areka-placement` と `areka-emo-present` を使わない。左のクレートは右のクレートを使わない。
- 新しいクレートと外部の依存は足さない。
- 選びの関数は `areka-parsers` に置く。seriko・配置・表示・結線の全部がすでに使っている、いちばん下のクレートである。

### Revalidation Triggers

- `balloon-directional-offset-keys`（設計が先に `main` へ入った）: 側の型と `none` の扱いは、あちらの決めに従う。中身は「`balloon-directional-offset-keys` との突き合わせ」に書く。
- `balloon-markers`（設計済み）: 同じ `balloon_definitions.rs` の `FaceDefinition` に印の絵の束を足す。あちらの設計は「設定ファイルを持たない面は面 0 の定義になる」と今の動きを書いており、この設計はそれを descript.txt だけの定義に変える。印の絵もその面の定義で引く。
- `shell-companion-balloon`: シェルとバルーンを一度に替えるなら、`SerikoReplace::Balloon` の `policies` を新しいシェルの既定の面と側で組む。
- `seriko-missing-surface-default`（設計済み）: `areka-seriko` の `actor.rs`・`actor_shell_arm.rs`・`lib.rs`、`areka-runtime` の `frame/switch.rs`、`doc/compat-architecture.md`、網羅台帳の `assets.toml` を、この設計と同じく直す。触る腕は違うが、実装が後に入る方が行番号と、`switch.rs`（937 行）が 1,000 行を超えないかを確かめ直す。バルーンはこの設計の後 `shell_fallback::decide` を使わない。
- `SerikoReplace::Balloon`・`StartupDescriptValues`・`SeatWindowsSeed`・`ScopeWindowPositions` の形が変わる。

## Architecture

### Existing Architecture Analysis

- 面の番号を決める所は 2 つある。seriko の `BalloonAsk`（`state_balloon_face.rs`）と `BalloonPropsTable`（`balloon_props.rs`）で、別のスレッドが同じ決まりを別々に計算する。
- 左右は `resolve_placement_in`（`resolver.rs` 490 行）の局所変数で決まり、結果に残らない。
- `\b[ID]` は seriko を通る線で、`\![set,balloonalign]` は位置の指令の線で UI に届く。UI の 1 巡は、取り出し → 切り替え → 可視性 → 大きさの照合 → 位置の指令 → 文字の順に進む（`frame.rs`）。
- 面の `windowposition` は、面が替わるたびに `apply_face_windowposition` が配置の材料へ入れる。語（`center`・`top`・`bottom`）も一緒に入るので、面が側を変えうる。

### Architecture Pattern & Boundary Map

配置の層が側の決まりをスコープごとに 1 つ持ち、UI の 1 つの相がその変化を見て、2 つの選び手へ同じ材料を配る。側が変わった巡は、同じ相が選んだ面を表示層へも直接出す。

```mermaid
graph TB
    Descript[descript] --> Placement[placement side rule]
    BalloonDefs[balloon definitions] --> PolicyPhase[runtime face policy phase]
    Placement --> PolicyPhase
    Defaults[default faces] --> PolicyPhase
    PolicyPhase --> Seriko[seriko]
    PolicyPhase --> Props[props table]
    PolicyPhase --> Presenter
    Script[script b tag] --> Seriko
    Script --> Props
    Seriko --> Presenter[presenter]
    Props --> Attach[attach]
    Attach --> Presenter
    Presenter --> FaceWriter[select balloon face]
    FaceWriter --> Placement
    Choose[choose face function] --- Seriko
    Choose --- Props
```

`FaceWriter` から `Placement` へ戻る線は、数値の `windowposition` と「画面の内に保つ」指定だけを選んだ面から渡す。側の語は組の偶数の面から渡すので、選んだ面が側を変えず、堂々巡りは起きない（3.7）。

### Technology Stack

| Layer | Choice | Role | Notes |
|---|---|---|---|
| 言語・ECS | Rust 2024・`bevy_ecs`（ワークスペースの版） | 側の決まりを窓の Component に持つ | 新しい依存は無い |
| スレッド間 | `areka-actor` の inbox・`Arc<RwLock>` の表 | 今の 2 本の道をそのまま使う | 送る物を 1 種類足す |
| 記録 | `tracing` | 選びの記録 | `logging.md` に従う |

### 設計の決定

`research.md` 10 節の「決めること」に、番号をそろえて答える。

| # | 問い | 決め |
|---|---|---|
| 1 | 側の答え方 | `ScopePlacement` に欄を足さない（直に組む所が約 58 か所ある）。側を答える純粋な関数を `resolver.rs` から切り出し、P5 も同じ関数を呼ぶ。答えは `StandardScope` に載せ、`install_balloon` の引数にする。据え直さない 2 つの道は明示に書く（「側を書く所」の表） |
| 2 | 番号を選ぶ所 | 案 C。ふだんは seriko が選ぶ。側が変わったときは、材料を配る相が同じ関数で選んだ面を同じ巡に表示層へ出し、同じ材料を seriko へも送って選び直させる。前の側で選ばれた指令が後から届いたら捨てる |
| 3 | 関数と型の置き場所 | `areka-parsers` の `balloon/face_pair.rs` |
| 4 | 堂々巡り | 側の語は偶数の面から取る。偶数の面が無い組だけ、奇数の面から取る |
| 5 | 側をまだ知らないとき | 番号のまま選ぶ（在れば頼んだ番号、無ければ組のもう片方）。側を渡さない既存のテストの値は変わらない見込み。本番の渡し忘れは、装着のときの `warn!(event = "balloon_face_side_unknown")` と、本物の起動を通すテストで見つける |
| 6 | 頼んでいないスコープ・断られた番号 | 要件で決まった順にする（`choose_face`） |
| 7 | 大きさの違う面の位置 | 測りは面 0 のまま（M1）。大きさが変わった巡に、面の原寸の差で位置を直す |
| 8 | 設定ファイルの無い面 | 面ごとの定義を必ず作り、descript.txt だけを重ねる |
| 9 | `\![set,balloonalign]` の直後の `num` | 命令が UI で当たるまでは前の面の番号を答える（「`num` の答える時」） |
| 10 | `none` の側が解き直しで替わるか | 替わってよい。解き直しは位置も替えるので、位置と側は同じ巡に替わる。起動の側へ固定しない。ただし利用者が動かしたバルーンでは、置いた側を保つ（`balloon-directional-offset-keys` の決め） |
| 11 | ドラッグ中に側が変わったとき | 面は選び直し、窓は置き直さない。ドラッグの終わりは今と同じ扱いにする |
| 12 | 記録を出す所 | seriko だけが出す。プロパティの表と装着は出さない |
| 13 | 既定の面の読み手 | `sakura.` が読めなければ `char0.` を見る。起動とシェルの切り替えで 1 回ずつ読む。`SerikoReplace::Shell` には載せず、後始末の後の相が配る |
| 14 | 絵が替わるまでの巡 | 位置が替わった巡と同じ巡に絵も替える。食い違う巡は許さない |

### 側を書く所

`BalloonSideRule` を書くのは、標準の位置を解いて結果を使う所だけである。どの道も次のどれかを通る。

| 契機 | 通る関数 | 側の書き方 |
|---|---|---|
| 起動 | `seed_seat_windows_state` | 準備が解いた値を窓に付ける |
| 足したスコープ | `add_scope_windows` | 解いた値を窓に付ける |
| `\![set,balloonalign]`・`\![set,balloonoffset]` | `apply_script_balloon` | 解いた直後に書く。利用者が動かしたスコープと、置き直しを見送る戻り道より前に置く |
| 同上・バルーンをドラッグ中 | `apply_script_balloon` の早い戻り | 解いて側だけを書く（位置は書かない） |
| 台本の値の着地 | `resettle_script_balloons` → `reinstall_balloon` | 引数で書く |
| シェルの切り替え・読み直し | `apply_shell_descript` → `reinstall_balloon` | 引数で書く |
| バルーンの切り替え・同じスコープの `\b` | `apply_face_windowposition` | 置き直すなら引数で、利用者が動かしていれば明示に書く |
| バルーン位置初期化 | `reset_balloon_positions` → `reinstall_balloon` | 引数で書く |
| 表示倍率の変化 | `reseed_for_scaling` → `install_balloon` | 引数で書く。解き直さないスコープは位置も側も前のまま |
| 台本の値のあるバルーンの大きさ・DPI の変化 | `reanchor_after_balloon_resize` → `reinstall_balloon` | 引数で書く |
| 別の画面への移動（`none`） | 移動だけでは解き直さない | 次に上のどれかを通ったときに、位置と一緒に替わる |

`install_balloon` と `reinstall_balloon` は側を引数に取るので、書き忘れはコンパイルで止まる。差だけを知るための解き（`prev_standard`・`script_share`）は側を書かない。あるスコープのために解いた結果で、ほかのスコープの側を書かない（1.4）。

### `num` の答える時

`\![set,balloonalign]` は UI の巡で当たる。`none` の左右は窓の大きさと作業領域が無いと決まらないので、台本のスレッドでは先に答えられない。向きの語によって答える時が違うと作者が読み分けられないので、全部の語で同じにする。

- 命令の後、UI が当てるまでに読んだ `num` は、前の側の面の番号を答える。その時点で画面に出ている面と一致する。
- UI が当てた巡に、表・表示層の絵・seriko の順に更新する。`num` と Status の `balloon(…)` は、絵と同じ巡に新しい番号になる。
- `\b[ID]` の直後の `num` は、今と同じくその場で新しい面を答える。

### `balloon-directional-offset-keys` との突き合わせ

2026-12-23 に、あちらの設計が先に `main` へ入った。分け合うのは側の型と、側を覚える控えである。次のとおり合わせる。

| 分け合う物 | あちらの決め | この設計の扱い |
|---|---|---|
| 側の型 | `BalloonDirection { Left, Right, Above, Below }`・既定は左。置き場所は `areka-placement` の `balloon_offset_choose.rs` | 名前・値・既定をそのまま使う。定義は `areka-parsers` に置き、あちらの場所から再公開する。`areka-seriko` は `areka-placement` を使わないので、定義が上のクレートにあると選びの関数から見えない。型は 1 つだけにし、あちらの使い方は変わらない |
| 置いた側の控え | `BalloonSettled` の `direction`・`by_auto`（今の位置が、どの方向で出来ているか） | そのまま残す。`BalloonSideRule` は別に持つ。組が替わると語も替わるので、語を除いた左右の答えと台本の向きが要り、`direction` だけからは求められない |
| `none` で利用者が動かしたバルーン | 解き直しでも、置いた側を保つ（`ScopeConfig.balloon_kept_side`）。初期化のときだけ決め直す | `placed_direction` と `side_rule` は保つ側を先に見る。面の向きも変わらない |
| サーフェスの切り替え | 標準の位置を解き直さず、差だけを足す | 側を書く契機にしない |
| `ScopePlacement` | `balloon_settled` の欄を足す | この設計からは欄を足さない |

- 2 つの控えは、同じ解きの結果から同じ所で書く。ドラッグ中を除き、`BalloonSideRule` と今の組の語から求めた側は、`BalloonSettled.direction` と必ず一致する。ドラッグ中に台本が向きを替えると、`BalloonSideRule` はすぐ替わり、`BalloonSettled` は離したときに替わる。面はすぐ替え、位置は離すまで変えない決めなので、この違いは正しい。
- 実装がどちらから始まっても成り立つ。後から入る方が、先に入ったコードの型と控えに自分の分を足す。あちらがまだ入っていなければ、`balloon_kept_side` と `BalloonSettled` に触れる分は無しで作り、あちらの実装が足す。
- あちらがフレームの終わりに足す「残った印を書く相」がある場合、材料を配る相はその後に置く。位置の直しで書いた窓の印は、`follow_balloon` が外す。

## File Structure Plan

### 新しいファイル

```
crates/areka-parsers/src/balloon/
├── face_pair.rs                    # 側の型・選びの材料・組から面を選ぶ関数（純粋）
└── face_pair_tests.rs              # 表で固定するテスト
crates/areka-placement/src/
├── balloon_side.rs                 # 側の決まり（型・求める関数・窓へ書く関数・組ごとの語の表）
├── balloon_side_tests.rs           # 側の求め方・全部の契機で側が書かれること
├── balloon_default_face.rs         # balloon.defaultsurface の読み手
├── balloon_default_face_tests.rs   # 優先順・読めない値の警告の件数
├── balloon_extent.rs               # 面の原寸の変化で、台本の値の無いバルーンの位置を直す
└── balloon_extent_tests.rs         # 4 つの側・動かしたバルーン・往復でずれないこと
crates/areka-seriko/src/
├── state_face_policy.rs            # 材料の置き場・選び直し・記録の重ね出しを防ぐ控え
├── state_face_policy_tests.rs
├── actor_face_policy.rs            # 材料が届いたときの腕・記録・SerikoSink の送り口
└── actor_face_policy_tests.rs
crates/areka-runtime/src/frame/
├── balloon_face_policy.rs          # 側・語・既定の面から材料を組み、変わったときだけ配る相。同じ巡に面を出し、遅れた指令を捨てる
├── balloon_face_policy_tests.rs
└── balloon_face_side_display_tests.rs  # 実 GPU の足場で、絵・定義・プロパティの一致を見る
crates/areka/src/session_tests/
└── ghost_session_balloon_side_boot_tests.rs  # 本物の起動で側と材料が届くこと
```

### 直すファイル（本番のコード）

かっこの数は今の行数。1,000 行の番人（`crates/log-capture-kit/tests/file_length_guard_test.rs`）に近いファイルには、呼び出しの行だけを足す。

**`areka-parsers`・`areka-emo-present`**
- `areka-parsers/src/balloon/mod.rs`: `face_pair` を公開する。
- `areka-emo-present/src/balloon_definitions.rs`（195）: 設定ファイルの無い面にも descript.txt だけの定義を作る。`side_face` を足す。
- `areka-emo-present/src/presenter/read.rs`（332）: 原寸を窓の大きさに直す読み口 `window_extent_of` を足す。

**`areka-placement`**
- `balloon_offset_choose.rs`（あちらの実装が先に在る場合だけ）: 側の型の定義を `areka-parsers` へ移し、再公開に替える。
- `resolver.rs`（712）: P5 の左右の判定を `balloon_side::placed_direction` へ出す。「判定は初期配置の 1 度だけ」の注記を今の動きに直す。
- `scope_windowposition.rs`（234）: 値の型を `ScopeWindowPosition` にし、側の語は `side_face` から、数と `limit` は `face` から取る。
- `face_windowposition.rs`（112）: 引数の型を替え、側を書く。
- `reseed.rs`（653）: `StandardScope` に側を足し、`install_balloon`・`reinstall_balloon` の引数にする。
- `script_balloon.rs`（707）: 解いた直後とドラッグ中に側を書く。
- `reseed_scaling.rs`（118）・`reset_balloon_pos.rs`（116）: 側を渡す。前者は反映し終えた大きさも進める。
- `scope_add.rs`（294）: 足した窓に側と着地した原寸を付ける。
- `display_scaling.rs`（249）: 起動の窓に着地した原寸を付ける。
- `seat_windows.rs`（261）: `SeatWindowsSeed` に側の表を足す。
- `lib.rs`（662）: 準備の結果に側の表と既定の面を足す。

**`areka-seriko`**
- `state.rs`（919）: 欄 2 つと `mod` の宣言だけを足す。`apply_balloon` の `Show` の腕の中身を `state_balloon_face.rs` へ移し、行を減らす。
- `state_balloon_face.rs`（103）: 選びを `choose_face`・`pick_in_pair` に替える。
- `actor.rs`（791）: `SerikoMsg::FacePolicies` と `SerikoReplace::Balloon` の `policies` を足し、`\b` の腕で選んだ面を使う。
- `actor_shell_arm.rs`（156）: 「無い面」の文面を組の言い方に直す。
- `skin_facts.rs`（131）: `balloon_missing` を組で見る。
- `lib.rs`: 公開する名前を足す。

**`areka-runtime`・`areka-session`**
- `areka-runtime/src/balloon_props.rs`（203）: 材料の置き場 `set_policy` を足し、選びを同じ関数に替える。
- `areka-runtime/src/frame/attach.rs`（577）: 面 0 の直書きを、表が選んだ面に替える。
- `areka-runtime/src/frame/balloon_face.rs`（120）: 定義と面から `ScopeWindowPosition` を作る関数を足す。
- `areka-runtime/src/frame/scope_add.rs`（633）: 装着の前に材料を入れ、預かった表示の指令の面を読み替え、seriko へ材料を送る。
- `areka-runtime/src/frame/switch.rs`（937）: `commit` で材料を載せ、`finish_shell` で既定の面を読み直し、`finish_balloon` で表の材料を替える。`finish_shell` の `windowposition` の組み立ては `balloon_face.rs` の関数に置き換え、行の増えを打ち消す。
- `areka-runtime/src/frame/scale_text.rs`（373）・`dpi.rs`: 大きさの照合の後に `settle_balloon_extent` を呼ぶ。報告源の trait に既定の実装つきの読み口を足す。
- `areka-runtime/src/frame/display_scaling.rs`: バルーンの切り替えの後の標準の材料を、出している面の原寸で書く。
- `areka-runtime/src/frame/wiring.rs`（451）・`frame.rs`（608）: 相の置き場と呼び出しを足す。
- `areka-runtime/src/frame/drain_resnap.rs`（973・上限まで 27 行）: 取り出しの相 `run_drain_phase` で、バルーンの `ShowSurface` を当てる前に `is_stale_balloon_face` を呼ぶ 1 か所を足す。
- `areka-runtime/src/lib.rs`（787）: `prepare_runtime` の引数と、起動の先渡しを足す。
- `areka-session/src/ghost_session.rs`（763）: `StartupDescriptValues` と窓を作る閉包へ値を通す。

### 直すファイル（文書・実装のとき）

- `doc/compat-architecture.md` §8 の `balloon.defaultsurface` の行（171 行）。
- `doc/ukadoc-coverage/ledger/assets.toml` の 4 行（2556・2621・2971・3344 行から始まる項目）。

## System Flows

### 側が変わったとき

```mermaid
sequenceDiagram
    participant Talk
    participant UI
    participant Props
    participant Seriko
    Talk->>UI: set balloonalign
    Note over UI: frame N
    UI->>UI: solve and move window and store side
    UI->>Props: set policy and get face
    UI->>UI: show face and apply definition
    UI->>UI: resize window and settle position
    UI->>Seriko: face policies with frame time
    Note over UI: draw frame N
    Seriko->>Seriko: choose same face and record
    Seriko->>UI: ShowBalloon with same face
```

- 材料を配る相は、窓を動かす全部の相の後、文字の拡大率の相の前に置く。側が変わらない巡は、Component の比べだけで戻る。
- 相は描画と文字の相より前にあるので、その巡に描く絵は新しい側の面になる。台本の頭に `\![set,balloonalign]` を書き、同じ巡に文字が現れても、反対の向きの面は描かれない（1.5、3.2）。可視性の相が先に窓を見せる指令を出しても、描く前に絵が替わる見込みである。実際の画面で一瞬も見えないかは Windows で確かめる（未検証）。
- 後から届く seriko の指令は同じ面なので、表示は変わらない。前の側で選ばれた指令（反対の向きの面や、そのアニメーションのコマ）は「遅れて届いた指令を捨てる」の決まりで捨てる。

### 遅れて届いた指令を捨てる

取り出しの相は、バルーンの `ShowSurface` の番号 `f` を当てる前に、表の `face_for(scope, f)` を見る。答えが `f` と違う番号なら、前の側で選ばれた指令なので捨てて `debug!` を残す。

- 同じ材料で選んだ面 `f` は、もう 1 度選んでも `f` になる（`pick_in_pair` の性質・表のテストで固定する）。だから、2 か所の材料がそろっている間は 1 件も捨てない。
- 答えが `None`（行がまだ無い・組が無い）のときは捨てずに今までどおり当てる。
- バルーンの切り替えの `commit` から `finish_balloon` までは捨てない。seriko は新しい材料で選び、表は前のバルーンの材料のままなので、比べられない。
- 組が違う古い指令（既定の面だけが替わった直後の、前の既定の面のコマなど）は、番号だけでは見分けられないので捨てない。1〜数巡だけ前の面に戻りうるが、seriko が材料を受けて新しい面を送るので必ず直る。向きは側に合ったままなので、1.5 と 3.2 には触れない。
- 捨てた分の絵は出し直さなくてよい。UI がもう新しい面を出しており、seriko も材料を受けると新しい面を送るからである。

### 起動

1. 配置の準備が descript を 1 回読み、面 0 で測り、標準の位置と側の決まりを解く。既定の面もここで 1 回読む。
2. `prepare_runtime` が、側・定義の語・既定の面からスコープごとの材料を組む。実行系を起こす前に、プロパティの表へ材料と面の値を入れ、seriko へ「材料 → 面の集まり」の順に送る。この順なら、側を知らない選びが 1 度も起きない。
3. 装着の相が、表が選んだ面を見えないまま出し、その面の定義と `windowposition` を当てる。
4. 同じ巡の大きさの照合が、面 0 で測った窓を選んだ面の大きさに直し、位置を直す。
5. バルーンは文字が出た巡に初めて見える。4 と同じ巡に見えるときの描画の順は未検証（「Windows と SSP で測ること」）。

### バルーンの切り替え

側の決まり（左右と台本の向き）は、バルーンが替わっても変わらない。変わるのは組ごとの語だけなので、`commit` で新しい定義から材料を組み、`SerikoReplace::Balloon` の `policies` に載せる。seriko は合図 `Rebased` の前に新しい材料で選ぶので、反対の向きの面を挟まない（1.6、4.3）。`finish_balloon` は、新しい語とその時点の窓の側から材料を組み、面の値を入れる `install_scope_props` より前に表へ入れる。後にすると、表が前のバルーンの語で面を選び、違う面の定義が当たる。`commit` から `finish_balloon` までの巡に側が変わると、相が古い語で組んだ材料を seriko へ送ることがある。そこで `finish_balloon` は、語の表を作り直した後に全スコープを `dirty` にし、同じ巡の相に新しい語の材料を送り直させる。

### シェルの切り替え

`finish_shell` が配置を入れ直した後、既定の面を新しいシェルから読み直す。同じ巡の終わりの相が、変わったスコープの材料を配る。シェルの切り替えではバルーンの絵の資産が替わらないので、普通の側の変化と同じ道で足りる（3.3、5.7）。

### SHIORI だけの読み直し

`rebuild_runtime_in_place`（`ghost_session_runtime.rs` 78 行）を読んで確かめた。この道は実行系だけを降ろして起こし直す。窓・seriko のアクター・`RuntimeWiring`・受け口の束（`CueSinkSources`）は残り、新しい受け口は束の複製から作られる。側は窓に、頼んだ番号は seriko と表に、配った材料は `RuntimeWiring` にあるので、どれも残る。追加の処理は要らない。ゴーストの切り替えは結線ごと作り直すので、起動と同じ道を通る。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1 | 左は偶数 | FacePair, SerikoFacePolicy, BalloonPropsTable | `choose_face` | 起動 |
| 1.2 | 右は奇数 | 同上 | `BalloonDirection::prefers_odd` | 起動 |
| 1.3 | 頭上・足元は偶数 | 同上 | `BalloonDirection::prefers_odd` | 起動 |
| 1.4 | スコープごとに別 | BalloonSide, FacePolicyPhase | スコープを鍵にした材料 | 側が変わったとき |
| 1.5 | 最初から合う面 | FacePolicyPhase, AttachFace | `boot_policies`・`attach_scope`・`is_stale_balloon_face` | 起動 |
| 1.6 | 足したスコープ・切り替え | AttachFace, FacePolicyPhase | `face_for`・`policies` | バルーンの切り替え |
| 2.1 | 番号は組の指定 | FacePair, SerikoFacePolicy | `pick_in_pair` | — |
| 2.2 | 左の `\b[1]` は面 0 | 同上 | 同上 | — |
| 2.3 | 同じ組なら替えない | SerikoFacePolicy | `show_chosen_balloon` | — |
| 2.4 | `\b[-1]` は隠す | SerikoFacePolicy | `apply_balloon`（変更なし） | — |
| 2.5 | `\b[名前]` は今のまま | SerikoFacePolicy | `resolve_balloon_key`（変更なし） | — |
| 2.6 | `dump_balloon` は出した面 | 変更なし（表示層の今の面を読む） | `current_surface_id` | — |
| 3.1 | 側が変われば選び直す | BalloonSide, FacePolicyPhase, SerikoFacePolicy | `FacePolicies` | 側が変わったとき |
| 3.2 | 台詞の途中でも行う | 同上 | `FacePolicies`・`is_stale_balloon_face` | 側が変わったとき |
| 3.3 | シェルの切り替え | BalloonSide, FacePolicyPhase | `apply_shell_descript` | シェルの切り替え |
| 3.4 | ドラッグで替えない | BalloonSide | ドラッグは側を書かない | — |
| 3.5 | 記憶の位置で決めない | BalloonSide | 記憶を重ねる前の配置で求める | 起動 |
| 3.6 | 隠れたまま選び直す | SerikoFacePolicy | `reselect_faces` | 側が変わったとき |
| 3.7 | 偶数の面の語で決める | ScopeWindowPosition, BalloonDefinitions | `side_face` | — |
| 4.1 | 片方が無ければもう片方 | FacePair | `pick_in_pair` | — |
| 4.2 | 組が無ければ変えない | SerikoFacePolicy, BalloonPropsTable | `refuse_missing_balloon` | — |
| 4.3 | 切り替えの順 | FacePair | `choose_face` | バルーンの切り替え |
| 4.4 | そのスコープの面で判定 | SerikoFacePolicy, SkinFacts | `BalloonFaces` | — |
| 4.5 | 検査も組で見る | SkinFacts | `balloon_missing` | — |
| 5.1 | 5 段の優先順 | BalloonDefaultFaces | `for_scope` | 起動 |
| 5.2 | 鍵の別名と番号 | BalloonDefaultFaces | `read_balloon_default_faces` | 起動 |
| 5.3 | 頼む前は既定の組 | FacePair | `choose_face` | 起動 |
| 5.4 | 頼んだ面を優先 | FacePair | `choose_face` | — |
| 5.5 | 読めない値は警告 1 件 | BalloonDefaultFaces | `read_balloon_default_faces` | 起動 |
| 5.6 | 既定の組が無ければ 0 | FacePair, SerikoFacePolicy | `ChoiceStep::Zero` | — |
| 5.7 | シェルの切り替えで決め直す | FacePolicyPhase | `replace_defaults` | シェルの切り替え |
| 6.1 | 選んだ面の定義 | BalloonDefinitions, AttachFace | `for_face` | 起動 |
| 6.2 | 選んだ面の大きさと位置 | BalloonExtent, ScopeWindowPosition | `settle_balloon_extent` | 側が変わったとき |
| 6.3 | 動かした位置を保つ | BalloonExtent, BalloonSide | `BalloonUserMoved` | — |
| 6.4 | 実際の面の番号を答える | BalloonPropsTable | `scope_text` | `num` の答える時 |
| 7.1 | 違う番号の記録 | SelectionRecords | `balloon_face_selected` | — |
| 7.2 | 側の変化の記録 | SelectionRecords | 同上 | 側が変わったとき |
| 7.3 | 片方で代えた理由 | SelectionRecords | 欄 `reason` | — |
| 7.4 | 繰り返さない | SelectionRecords | `SelectionKey` | — |
| 8.1 | 実物の検体 | `balloon_face_side_display_tests.rs` | — | — |
| 8.2 | どっとさくらの台本 | 同上 | — | — |
| 8.3 | 偶数だけのバルーン | 同上 | — | — |
| 8.4 | 小さな検体 | `balloon_extent_tests.rs`・`balloon_default_face_tests.rs`・`balloon_side_tests.rs` | — | — |
| 8.5 | 実機の確かめ | 「Windows と SSP で測ること」 | — | — |
| 8.6 | COMPAT §8 | 「文書」 | — | — |
| 8.7 | SSP の測り | 「Windows と SSP で測ること」 | — | — |
| 8.8 | 網羅台帳 | 「文書」 | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| FacePair | `areka-parsers` | 側・材料・選びの関数 | 1.1–1.3, 2.1, 2.2, 4.1, 4.3, 5.3, 5.4, 5.6 | 無し | Service |
| BalloonDefinitions | `areka-emo-present` | 面ごとの定義と、側を決める面 | 3.7, 6.1 | FacePair（P0） | Service |
| BalloonSide | `areka-placement` | 側の決まりを求めて窓に持つ | 1.4, 3.1–3.5, 6.3 | FacePair（P0） | State |
| ScopeWindowPosition | `areka-placement` | 数は選んだ面、語は偶数の面 | 3.7, 6.2 | BalloonDefinitions（P0） | State |
| BalloonDefaultFaces | `areka-placement` | 既定の面を読む | 5.1, 5.2, 5.5 | `config.rs`（P0） | Service |
| BalloonExtent | `areka-placement` | 原寸の変化で位置を直す | 6.2, 6.3 | BalloonSide（P0） | Service |
| SerikoFacePolicy | `areka-seriko` | 絵の面を選ぶ | 1.1–1.3, 2.1–2.5, 3.1, 3.2, 3.6, 4.2, 4.4 | FacePair（P0） | Event, State |
| SelectionRecords | `areka-seriko` | 選びの記録 | 7.1–7.4, 5.6 | SerikoFacePolicy（P0） | State |
| SkinFacts | `areka-seriko` | 無い面の判定 | 4.4, 4.5 | 無し | Service |
| BalloonPropsTable | `areka-runtime` | プロパティの面を選ぶ | 4.2, 6.4 | FacePair（P0） | State |
| FacePolicyPhase | `areka-runtime` | 材料を組んで配り、同じ巡に面を出し、遅れた指令を捨てる | 1.4–1.6, 3.1–3.3, 5.7 | BalloonSide・SerikoFacePolicy・BalloonPropsTable（P0） | Batch |
| AttachFace | `areka-runtime` | 選んだ面で装着する | 1.5, 1.6, 6.1 | BalloonPropsTable（P0） | Service |

### 共有の部品（`areka-parsers`）

#### FacePair（`balloon/face_pair.rs`）

```rust
/// バルーンを出す側。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BalloonDirection { #[default] Left, Right, Above, Below }

impl BalloonDirection {
    /// この側に出すとき、組の奇数の面を使うか。
    pub const fn prefers_odd(self) -> bool; // Right だけ true
}

/// スコープ 1 つの、面を選ぶ材料。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BalloonFacePolicy {
    /// 組が語を持たないときの側（台本の向きが効いていればその側）。
    pub base: BalloonDirection,
    /// 組の偶数の番号 → 語が指す側（Above か Below）。台本の向きが効いている間は空。
    pub words: BTreeMap<u32, BalloonDirection>,
    pub default_face: u32,
}

impl BalloonFacePolicy {
    pub fn direction_of(&self, face: u32) -> BalloonDirection;
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FaceAsk { pub requested: Option<u32>, pub previous: Option<u32> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChoiceStep { Requested, Previous, Default, Zero }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PickReason { AsWritten, Side, OnlyMate }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceChoice {
    pub face: u32,
    /// 組を決めた番号。
    pub from: u32,
    pub step: ChoiceStep,
    pub reason: PickReason,
    /// 側を知らないまま選んだら None。
    pub direction: Option<BalloonDirection>,
}

/// `number` の組から 1 枚を選ぶ。2 枚とも無ければ None。
pub fn pick_in_pair(number: u32, policy: Option<&BalloonFacePolicy>, faces: &BTreeSet<u32>)
    -> Option<(u32, PickReason)>;

/// 候補の番号を順に試し、最初に見つかった組から選ぶ。
pub fn choose_face(ask: FaceAsk, policy: Option<&BalloonFacePolicy>, faces: &BTreeSet<u32>)
    -> Option<FaceChoice>;
```

- 組は `n & !1` と `n | 1`。`u32::MAX` でも溢れない。
- 候補の順は、`requested` が在れば「頼んだ面 → 前の面 → 既定の面 → 0」、無ければ「既定の面 → 0」。頼んでいないスコープでは `previous` を見ない（4.3、5.3）。
- `policy` が `None` なら、番号そのもの、無ければ組のもう片方を選ぶ。既定の面は 0 とみなす。
- どの組も無いときの扱いは呼び手が持つ。seriko は前の面を保ち、表はいちばん若い面を採る（どちらも今と同じ。面 0 は読み込みが保証するので、本番では起きない）。
- 1.3 の測りが外れたときに直すのは `prefers_odd` の 1 か所である（「Windows と SSP で測ること」）。

### 表示の層（`areka-emo-present`）

#### BalloonDefinitions（`balloon_definitions.rs`）

```rust
impl ScopeBalloonDefinitions {
    /// `face` の組の側を決める面の番号と定義（偶数の面。無ければ奇数の面）。
    pub fn side_face(&self, face: u32) -> (u32, &FaceDefinition);
    /// 束に在る面の番号（昇順）。
    pub fn face_ids(&self) -> impl Iterator<Item = u32> + '_;
}
```

- `load_scope_balloon_definitions` は、設定ファイルの無い面を読み飛ばすのをやめ、descript.txt だけのモデルを束に入れる（6.1）。設定ファイルが無いことは正常なので、面が増えた分の読み込みの記録は出さない（`LoadRecords::Quiet`）。設定ファイルを持つ面の記録の件数は変わらない。
- 矢印と行の中の印は、その面のモデルの `arrow.filename`・`marker.filename` で引く。設定ファイルの無い面は descript.txt の名前を使い、面 0 の設定ファイルに書いた名前は使わない。同じ名前の絵を 1 回だけ読む今の控えは、そのまま効く。
- `for_face` に束に無い番号を渡したときは、今と同じく面 0 の定義を返して `debug!` を残す。表示が失敗したときの受け皿として残す。
- `side_face` は、`face & !1` が束に在ればそれ、無ければ `face | 1`、どちらも無ければ面 0 を返す。

#### 原寸を窓の大きさに直す読み口（`presenter/read.rs`）

```rust
/// target の窓の DPI・表示倍率・タグの倍率と、渡した作者の DPI で、原寸 `native` を窓の大きさ（物理 px）に直す。
pub fn window_extent_of(&self, target: TargetId, native: NativeExtent, author_dpi: u16)
    -> Option<(u32, u32)>;
```

`target_physical_size` と同じ倍率の式（`derive_scale`）と `TagScale::extent` を使うので、窓の実際の大きさと 1 px も食い違わない。

### 配置の層（`areka-placement`）

#### BalloonSide（`balloon_side.rs`）

```rust
/// キャラクターの窓に付く、そのスコープの側の決まり。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BalloonSideRule {
    /// 左右の答え（Left か Right）。`none` はここで左右に決まっている。
    pub level: BalloonDirection,
    /// 台本の向きが効いているときの側。
    pub script: Option<BalloonDirection>,
}

impl BalloonSideRule {
    pub fn policy(&self, words: &BTreeMap<u32, BalloonDirection>, default_face: u32)
        -> BalloonFacePolicy;
}

/// 配置の設定とキャラクターの窓の中心から、バルーンを出す側を答える（P5 も使う）。
pub(crate) fn placed_direction(sc: &ScopeConfig, char_center_x: i32, area_center_x: i32)
    -> BalloonDirection;

pub(crate) fn side_rule(sc: &ScopeConfig, script: Option<&ScriptAlign>,
    placement: &ScopePlacement, work_area: RectPx) -> BalloonSideRule;

pub(crate) fn store_side_rule(world: &mut World, char_window: Entity, rule: BalloonSideRule);

/// 組の偶数の番号 → 語が指す側。
pub fn side_words(definitions: &ScopeBalloonDefinitions) -> BTreeMap<u32, BalloonDirection>;
```

- `resolver.rs` の P5 は `placed_direction` の 4 つの値で分ける。式も丸めも変えない。`none` で保つ側（`ScopeConfig.balloon_kept_side`）が入っていれば、今の式より先にそれを使う。
- `side_rule` は、記憶と「画面の内に保つ」補正を重ねる前の `ScopePlacement` から求める。P5 と同じ入力なので答えも同じになる。このことをテストで固定する（3.5）。
- 起動は `areas.primary`、解き直しは `resolve_scopes` が使った作業領域を渡す。
- 語が読めない（数でも 4 つの語でもない）ときの警告は、今の `resolve_windowposition_vocab` だけが出す。`side_words` は警告を出さず、語なしとして扱う。

#### ScopeWindowPosition（`scope_windowposition.rs`）

```rust
pub type FaceWindowPosition = (WindowPosition, WindowPositionRaw);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ScopeWindowPosition {
    /// 選んだ面の値。x・y の数と `limit` に使う。
    pub face: FaceWindowPosition,
    /// 組の側を決める面の値。x の語に使う。
    pub side_face: FaceWindowPosition,
}

impl From<FaceWindowPosition> for ScopeWindowPosition; // 両方に同じ値を入れる
```

- `merge_scope_windowpositions` は、`balloon_x_mode` を `side_face` の語から、`balloon_limit` と調整量を `face` から求める。
- 起動とシェルの切り替えの読み込みは面 0 を読む（今と同じ）。面 0 は偶数なので、両方に同じ値を入れてよい。装着か後始末が、選んだ面の値へ替える。
- 偶数の面が語、奇数の面が数で、台本が `right` を指定したとき、モードは台本が左右へ上書きし、調整量には奇数の面の数が効く。
- `apply_face_windowposition` の 4 つ目の引数の型をこれに替える。値が同じなら何もしない今の決まりは変えない。

#### BalloonDefaultFaces（`balloon_default_face.rs`）

```rust
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BalloonDefaultFaces {
    scoped: BTreeMap<u32, u32>,
    common: u32,
}

impl BalloonDefaultFaces {
    pub fn for_scope(&self, scope: u32) -> u32;
}

pub fn read_balloon_default_faces(
    ghost_kv: &BTreeMap<String, String>,
    shell_kv: &BTreeMap<String, String>,
) -> BalloonDefaultFaces;
```

- 1 人ごとの順は、シェルの `sakura.` → シェルの `char0.` → ゴーストの `sakura.` → ゴーストの `char0.` → シェルの共通 → ゴーストの共通 → 0。相方は `kero.` と `char1.`、3 人目からは `char<n>.` だけで、番号の読みは `scope_set::char_key_scope` を使う。
- 書かれた鍵を全部 1 回ずつ読む。読めない値は書かれていないものとして次へ進み、鍵ごとに `warn!(event = "descript_value_unreadable")` を 1 件残す。欄は `key`・`value`・`source`（`shell` か `ghost`）。同じ鍵が両方で読めなければ 2 件になる。書かれた場所が 2 つあるので、これを「1 件」と数える。
- 値は前後の空白を除き、`u32` として読む。
- `ScopeConfig` には入れない。`build_placement_config` は解き直しのたびに呼ばれ、警告が重なる。

#### BalloonExtent（`balloon_extent.rs`）

```rust
/// 面の原寸と、その絵の作者の DPI。窓の大きさはこの 2 つと窓の側の倍率で決まる。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AuthoredExtent { pub native: NativeExtent, pub author_dpi: u16 }

/// バルーンの窓に付く、位置に反映し終えた面の大きさ。
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct LandedBalloonExtent(pub AuthoredExtent);

/// 今の面の原寸か作者の DPI が、反映し終えた値と違えば、台本の値の無いバルーンの位置を直す。直したら true。
pub fn settle_balloon_extent(
    world: &mut World,
    seat: GhostSeatId,
    scope: u32,
    now: AuthoredExtent,
    window_px: &dyn Fn(AuthoredExtent) -> Option<(u32, u32)>,
) -> bool;

fn base_offset(direction: BalloonDirection, char_size: SizePx, balloon: SizePx) -> PointPx;
```

今の `reanchor_after_balloon_resize` は、台本の値が無いスコープでは何もしない。標準の位置を窓の今の大きさから解き直す方法は採らない。起動はキャラクターの既定の面で測った大きさで位置を決めており、今の面の大きさで解き直すと、バルーンの面を替えただけでキャラクターの幅の分まで動くからである。代わりに、バルーンの大きさの差の分だけを今のずれに足す。

- 足す量は `base_offset(側, 今のキャラクターの大きさ, 新しい大きさ) − base_offset(側, 同じ, 前の大きさ)`。新しい大きさから前の大きさを引いた差を Δ とすると、左なら横に −Δ幅、右なら 0、頭上なら横に −Δ幅の半分と縦に −Δ高さ、足元なら横に −Δ幅の半分になる。頭上と足元は `keyword_balloon_pos` を呼び、式を書き写さない。
- 前後の大きさは、窓の DPI・表示倍率・タグの倍率には今の値を使い、作者の DPI には前後それぞれの値を使って求める。作者の DPI が違うバルーンへ切り替えると倍率も替わるので、前の原寸に今の作者の DPI を使うと誤る。96 DPI の画面で、幅 300（作者 96）から幅 600（作者 192）へ替えると窓の幅は同じなので動かさない。幅 300（作者 96）から幅 300（作者 192）へ替えると窓が 150 px に縮むので、左では 150 px 右へ寄せる。画面の DPI や表示倍率だけが変わったときは、原寸も作者の DPI も同じなので何もしない。倍率の分は今の `rescale_follow_offset` が直しており、二重に足さない。キャラクターの大きさが同じなら、往復（面 0 → 2 → 0）すると差が打ち消し合い、元の位置に戻る。頭上と足元は半分の割り算を使うので、間にキャラクターの幅が変わると 1 px ずれうる。
- 側は、窓の `BalloonSideRule` と、材料に入っている今の組の語から求める。
- ずれは `BalloonFollow::reestablish` で書き、`StandardSizes` のバルーンの欄を今の原寸にする。後で表示倍率が変わったときの解き直しも、新しい大きさで解ける。`StandardSizes` の大きさで据える `reseed_for_scaling` は、据えた後に `LandedBalloonExtent` もその大きさへ進める。進めないと、整合待ちの間に面が替わったときに、同じ差を後でもう 1 度足す。まだ使われていない `BalloonKeywordBase` は残す。
- 次のときは位置を変えず、反映し終えた原寸だけを進める: 台本の値がある（今の `reanchor_after_balloon_resize` が直す）・利用者が動かした（6.3）・バルーンをドラッグ中。
- 窓に `LandedBalloonExtent` が無ければ（窓を手で組むテスト）、今の原寸を入れるだけで動かさない。
- 追従の基準の DPI が窓の DPI と違う間は、何も書かずに次の巡へ回す。
- 呼ぶ所は `reconcile_reported_sizes` のバルーンの腕の後で、倍率の整合待ちの札がある窓では呼ばない。変わらない巡は Component を 2 つ読んで比べるだけで、確保は無い。
- `ScaleReportSource` に、既定で `None` を返す `window_extent_of` を足す。`None` のときは、照合の前後の窓の大きさを使う。GPU の無い偽の報告源は原寸を書かないので、既存のテストでは何も起きない見込み（未検証）。
- バルーンの切り替えの後の `write_swapped_standard_sizes` は、バルーンの欄に面 0 の測りではなく、出している面の原寸（窓の `NativeExtent`）を書く。

### 表情の層（`areka-seriko`）

#### SerikoFacePolicy（`state_balloon_face.rs`・`state_face_policy.rs`・`actor_face_policy.rs`）

```rust
pub enum SerikoMsg {
    // 既存の腕は変えない
    /// スコープごとの面の選びの材料（変わったスコープだけ）。`at` は UI が見たフレームの時刻。
    FacePolicies { policies: BTreeMap<ActorKey, BalloonFacePolicy>, at: TimePoint },
}

pub enum SerikoReplace {
    // Shell は変えない
    Balloon {
        // 既存の欄は変えない
        /// 新しいバルーンの語で組んだ材料。空なら今の材料のまま選ぶ。
        policies: BTreeMap<ActorKey, BalloonFacePolicy>,
    },
}

impl SerikoSink {
    /// 受信端が消えていれば false を返す。
    pub fn send_face_policies(&self, policies: BTreeMap<ActorKey, BalloonFacePolicy>,
        at: TimePoint) -> bool;
}
```

状態の側の関数（クレートの中だけ）:

```rust
impl ScopeStates {
    /// 今選ぶ面。在る面を知らないスコープは、頼んだ番号か 0。
    fn chosen_balloon_face(&self, scope: &ActorKey) -> Option<FaceChoice>;
    /// 頼んだ番号 `asked` を覚え、選んだ面 `face` を出す。今の面と同じなら Unchanged。
    fn show_chosen_balloon(&mut self, scope: &ActorKey, asked: u32, face: u32) -> ApplyOutcome;
    /// 材料を入れ替え、出す面が変わったスコープを昇順で返す。
    fn install_face_policies(&mut self, policies: BTreeMap<ActorKey, BalloonFacePolicy>)
        -> Vec<FaceReselect>;
}
struct FaceReselect { scope: ActorKey, from: Option<u32>, to: u32, hidden: bool }
```

- **`\b[ID]`**: 組が 2 枚とも無ければ `refuse_missing_balloon` が断る。このとき新しく作る控えの `selected` は、今の 0 ではなく、その時点で `chosen_balloon_face` が答えた面にする（面が決まらなければ 0）。表の「前の面」と同じ値になり、後で側が変わっても 2 か所の答えが分かれない。在れば選んだ面で `show_chosen_balloon` を呼ぶ。`apply_balloon` の署名は変えず、`Show(id)` は「頼んだ番号も選んだ面も `id`」として同じ関数へ渡す。比べるのは選んだ面なので、同じ組の番号ではアニメーションをやり直さない（2.3）。
- **頼んでいないスコープ**: `BalloonAsk` は `\b` を受けたスコープだけに作る今の決まりを保つ。頼んでいないスコープの面は、その都度 `chosen_balloon_face` で求める。`selected_balloon_face`（合図 `Rebased` に載せる面）もこれを使う。
- **材料が届いたとき**: 在る面をまだ知らないスコープでは覚えるだけにする。知っているスコープでは、前に seriko が出した面、無ければ前の材料で選んだ面と、新しく選んだ面を比べる。違えば、`\b` の腕と同じ順（`catch_up` → 状態を替える → `on_surface_changed` → `refresh`）で `ShowBalloon` を 1 件出す。最初の材料が届いただけで、seriko がまだ何も出していないスコープでは指令を出さない。その面は装着が出す。
- 選び直しで出した面は `balloon` の写像に `Shown` として入れる。入れないと、古い窓の知らせの面でアニメーションが進み、前の面の絵を出し直してしまう。この写像に在ることは「seriko 自身の面が在る」を表すだけで、「頼んだ」印は `BalloonAsk` が持つ。バルーンの切り替えは、控えの無いスコープでもこの写像を選んだ面に替える。
- **隠れているとき**: 状態は `Hidden` のまま、`ShowBalloon` だけを出す（3.6）。バルーンの可視性は外から所有されていて、`ShowSurface` は絵を用意するだけで窓を見せない（`presenter/target.rs` の `VisibilityOwnership::External`）。次に現れるときは `show_target` が最後に用意した絵を出す。
- スコープを忘れるときは、材料と記録の控えも消す。

#### SelectionRecords（`actor_face_policy.rs`・控えは `state_face_policy.rs`）

控えはスコープごとに持つ。

```rust
/// 前に記録を判断したときの組。同じなら記録しない。
#[derive(Clone, Copy, PartialEq, Eq)]
struct SelectionKey { from: u32, direction: BalloonDirection, face: u32 }
```

`info!(event = "balloon_face_selected")` を、`SelectionKey` が前と違い、かつ次のどちらかに当たるときに 1 件残す。

1. 選んだ面が、組を決めた番号と違う（7.1）。
2. 側が前と違い、面も前と違う（7.2）。

| 欄 | 中身 |
|---|---|
| `scope` | スコープ |
| `asked` | 組を決めた番号 |
| `asked_by` | `script`・`previous`・`default`・`zero` |
| `side` | `left`・`right`・`top`・`bottom` |
| `face` | 選んだ面 |
| `previous_face` | 前の面。無ければ欄を空にする |
| `reason` | `side`（側に合わせた）・`only_mate`（片方しか無い）・`as_written` |

- 判断するのは、在る面の集まりが届いたとき・`\b[ID]` を受けたとき・材料が届いたとき・バルーンを切り替えたとき。起動の最初の選びは、集まりが届いたときに記録される。
- 両方に当たっても 1 件である。片方しか無くて代えたことは `reason` に残し、警告にしない（7.3）。
- 側を知らないまま選んだときは記録しない。
- 既定の面の組が 2 枚とも無くて 0 の組を選んだときは、`warn!(event = "balloon_default_face_missing", scope, face)` を 1 件残す（5.6）。同じ既定の面では繰り返さず、既定の面かバルーンが替わったら改めて数える。
- 今の `balloon_switch_face_fell_back` は、頼んだ組が新しいバルーンに 1 枚も無いときだけ出す。

#### SkinFacts（`skin_facts.rs`）

`balloon_missing` は、番号と組のもう片方が両方とも `Some(false)` のときだけ `BalloonAbsent` を返す。`check_script` と実行時の検出は、どちらもこの関数を使う（4.5）。

### 結線（`areka-runtime`）

#### BalloonPropsTable（`balloon_props.rs`）

```rust
impl BalloonPropsTable {
    /// UI スレッド: 材料を入れ替え、選んだ面を返す。行がまだ無ければ None。
    pub fn set_policy(&self, scope: u32, policy: BalloonFacePolicy) -> Option<u32>;
    /// 番号 `asked` に対して出す面。組が 2 枚とも無いか、行がまだ無ければ None。
    pub fn face_for(&self, scope: u32, asked: u32) -> Option<u32>;
}
```

- `note_requested`・`install` は署名を変えず、中の選びを `pick_in_pair`・`choose_face` に替える。`requested` は今と同じく別に持つ。
- `forget` は材料も消す。
- `FaceRequest::Selected` は「頼んだ番号の組から選んだ」という意味になる。

#### FacePolicyPhase（`frame/balloon_face_policy.rs`）

```rust
/// 配置の準備から起動の結線まで運ぶ値（`areka-placement` の `balloon_side.rs` に置く）。
#[derive(Clone, Debug, Default)]
pub struct BalloonFaceSeeds {
    pub sides: BTreeMap<usize, BalloonSideRule>,
    pub defaults: BalloonDefaultFaces,
}

#[derive(Default)]
pub(super) struct FacePolicyBook {
    defaults: BalloonDefaultFaces,
    /// スコープ → 組ごとの語（定義の束が替わったときに作り直す）。
    words: BTreeMap<u32, BTreeMap<u32, BalloonDirection>>,
    /// スコープ → 前に配った側の決まり。
    sent: BTreeMap<u32, BalloonSideRule>,
    /// 側が同じでも配り直すスコープ。
    dirty: BTreeSet<u32>,
}

/// 起動: 側・定義の束・既定の面から、スコープごとの材料を組む。
pub(crate) fn boot_policies(seeds: &BalloonFaceSeeds, balloons: &[BalloonScopeAssets])
    -> BTreeMap<u32, BalloonFacePolicy>;

pub(super) fn run_face_policy_phase(wiring: &mut RuntimeWiring, seat: GhostSeatId,
    world: &mut World);

/// 前の側で選ばれた、捨てるべき指令か（切り替えの途中は常に false）。
pub(super) fn is_stale_balloon_face(props: &BalloonPropsTable, scope: u32, face: u32,
    swap_in_flight: bool) -> bool;
```

- 相の契機は毎フレーム。スコープごとに窓の `BalloonSideRule` を読み、`sent` と同じで `dirty` でもなければ戻る。何も変わらない巡に確保は無い。
- 変わったスコープは、表の `set_policy` を先に呼ぶ。返った面が表示層の今の面と違えば、可視性を変えない `ShowSurface` をその場で当て、`select_balloon_face` → そのスコープの大きさの照合 → `settle_balloon_extent` を続けて通す。窓がまだ装着されていないスコープでは出さない（装着が出す）。その後、変わった分をまとめて seriko へ 1 通で送る。seriko の送り手がまだ無い巡は `dirty` のまま残し、次の巡に送る。
- `replace_defaults`（シェルの切り替え）と `replace_words`（バルーンの切り替え）は、それぞれ既定の面と語の表を替えて全スコープを `dirty` にする。
- `prepare_runtime` は引数 `balloon_faces: &BalloonFaceSeeds` を取る。`boot_policies` の結果を表と seriko の両方へ入れ、`FacePolicyBook` にも同じ値を控える。

#### AttachFace（`frame/attach.rs`・`frame/scope_add.rs`）

`attach_scope` の順を次に替える。

1. 定義の束を `balloon_definitions` に入れ、語の表を作る。
2. `install_scope_props` を呼び、表が選んだ面を受け取る。表が値を入れなければ 0 とする。
3. その面で `ShowSurface` を見えないまま当てる。
4. 同じ面で `select_balloon_face` を呼ぶ。

- 起動の前に台本が `\b[2]` を流していれば、表はそれも見て選ぶ。
- 窓に `BalloonSideRule` が無ければ `warn!(event = "balloon_face_side_unknown", scope)` を 1 件残し、番号のまま続ける。
- 足したスコープは、`add_scope_windows` が付けた側から材料を組み、`attach_scope` の前に表へ入れる。預かった表示の指令のうちバルーンの `ShowSurface` は、番号を表の `face_for` の答えに読み替えてから当てる。答えが `None` の指令は捨てて `debug!` を残す。読み替えないと、窓ができる前に seriko が側を知らずに選んだ面が 1 巡見えうる。
- seriko へは「アニメの表 → 面の集まり（`set_facts`） → 材料」の順に送る。材料が最後なので、seriko が覚えている面との違いを材料の腕が直す。

## Data Models

新しく覚える値と、その持ち主を示す。

| 値 | 持ち主 | 書き手 | 消えるとき |
|---|---|---|---|
| `BalloonSideRule` | キャラクターの窓の Component | 「側を書く所」の表 | 窓を片付けたとき |
| `LandedBalloonExtent` | バルーンの窓の Component | 窓を作る所・`settle_balloon_extent` | 同上 |
| `BalloonFacePolicy`（絵） | seriko の `ScopeStates` | `FacePolicies`・`SerikoReplace::Balloon` | スコープを忘れたとき・seriko の終わり |
| `BalloonFacePolicy`（プロパティ） | `BalloonPropsTable` | `set_policy` | `forget`・ゴーストの切り替え |
| 頼んだ番号 | seriko の `BalloonAsk` と表の `requested`（今と同じ 2 か所） | `\b[ID]` | 同上 |
| 既定の面 | `FacePolicyBook` | 起動・`finish_shell` | ゴーストの切り替え |

どれもファイルには書かない。位置の記憶（`sylphya.toml`）の形は変えない。

## Error Handling

| 起きること | 扱い |
|---|---|
| `balloon.defaultsurface` の値が読めない | 鍵ごとに `warn!` 1 件。次の段で決める |
| 既定の面の組が無い | `warn!` 1 件。0 の組から選ぶ |
| `\b[ID]` の組が無い | 今と同じ `warn!(balloon_face_missing)`。表示は変えず、番号を覚える |
| 側の決まりが窓に無い | 装着のときに `warn!` 1 件。番号のまま選ぶ |
| seriko の送り手が無い | `dirty` のまま次の巡に送る。続いても記録は重ねない |
| seriko の受信端が消えている | `debug!`。終了の途中の正常な出来事である（今の送り口と同じ） |
| 位置を直す材料が足りない（窓・追従の部品が無い） | `warn!(event = "balloon_extent_unsettled", scope, reason)` を出し、原寸は進めて繰り返さない |
| 前の側で選ばれた指令が届いた | 捨てて `debug!`。UI がもう新しい面を出している |
| 選んだ面の合成が失敗する | 今と同じく `error!` を残し、前の絵のまま |

## Testing Strategy

### 単体テスト（GPU を使わない）

- `face_pair_tests.rs`: 側 4 つ × 在る面の組（両方・偶数だけ・奇数だけ・無し）× 頼んだ番号（偶数・奇数・無し）の全部の答えを表で固定する（1.1、1.2、1.3、2.1、2.2、4.1）。候補の順（4.3、5.3、5.4、5.6）、側を知らないとき、`u32::MAX` も入れる。
- `balloon_default_face_tests.rs`: 5 段の優先順、`sakura.` が読めず `char0.` が読めるとき、`char02.` を読まないこと、読めない値の警告の件数（5.1、5.2、5.5）。
- `balloon_side_tests.rs`:
  - 設定 3 つ × 語 3 つ × 台本の向き 6 つで、`side_rule` の答えと P5 が置いた位置が同じ側を指すこと。`BalloonSettled` が在れば、その `direction` とも一致すること。`none` で利用者が動かしたバルーンは、解き直しの後も側が変わらないこと。
  - 「側を書く所」の表の行ごとに、側が新しい値になること。ドラッグ中と、利用者が動かしたスコープを含める（3.1、3.3、3.5）。
  - 組の 2 枚で語が違う 4 通りで、何度当てても側が 1 つに落ち着くこと（3.7、8.4）。
- `balloon_extent_tests.rs`: 4 つの側で端が決まりどおりの位置に付くこと、面 0 → 2 → 0 で元に戻ること、作者の DPI が違うバルーンへ替えた 2 例（300/96 → 600/192 は動かない・300/96 → 300/192 は 150 px 寄る）、整合待ちの間に面が替わっても 2 度足さないこと、DPI だけが変わったときに動かないこと、動かしたバルーンを保つこと、キャラクターの今の幅が起動の測りと違っても幅の分が混ざらないこと（6.2、6.3、8.4）。
- `state_face_policy_tests.rs`・`actor_face_policy_tests.rs`: 材料 1 通に指令 1 件、同じ組の `\b` で指令 0 件（2.3）、`\b[-1]` の後の材料で隠れたまま（3.6）、頼んでいないスコープの切り替え（4.3）、古い窓の知らせが遅れて届いても前の面へ戻らないこと、記録の件数と欄（7.1〜7.4）、`\b[-1]` と `\b[名前]` が今のままであること（2.4、2.5）。

### 結び付きのテスト

- `balloon_face_agreement_tests.rs` に、奇数の面を含む集まり、4 つの側、途中の材料の入れ替えを足す。既定の面が 2 のまま `\b[99]` が断られた後に側が変わる列と、バルーンの切り替えの途中で側が変わる列も入れる。seriko の出した面と `num` が、同じ順の入力でいつも同じになることを確かめる（6.4）。
- `balloon_face_policy_tests.rs`: 何も変わらない巡は 0 通、側が変わった巡は 1 通、送り手が無い巡の次に送ること（1.4、7.4）。側が変わったのと同じ巡に、表示層の面・定義・窓の大きさ・位置がそろうこと（3.1）。前の側で選ばれた指令を捨て、バルーンの切り替えの途中では捨てないこと。
- `ghost_session_balloon_side_boot_tests.rs`: 本物の起動を通し、全スコープの窓に側が在ること、`balloon_face_side_unknown` が 0 件であること、SHIORI だけの読み直しの後も側と頼んだ番号が残ることを確かめる。渡し忘れをここで見つける（1.5、1.6）。

### 実 GPU の足場のテスト

`balloon_face_side_display_tests.rs`（足場は `balloon_props_display_tests.rs` の `Live` と同じ）。

- `areka-balloon` と `dot_sakura` の `bottle` を左と右に出し、絵の番号・`balloon_models`・プロパティが同じ面になること（8.1、6.1）。左右で違う `origin.x` と `wordwrappoint.x` を見る。
- `dot_sakura` を左に出し、`\b[1]\0\s[0]` を再生して面 0 になること（8.2、2.2）。
- `emo2-kakukaku` は配置の設定で右に、`claudia_vertical` は台本の `\![set,balloonalign,right]` で右に出し、面 0 の絵が出ること（8.3、4.1）。
- 台詞の途中で側を変え、表示済みの文字が残ること（3.2）。
- 台本の頭で `\![set,balloonalign,right]` を実行し、文字が最初に現れた巡の絵が奇数の面であること。動く面の検体でも、側の変化の後に前の面のコマが出ないこと（1.5）。
- 動く面の検体（`crates/areka-emo-compose/tests/fixtures/animated-playback/balloon/`）を右に出し、面 1 のコマだけが出ること。
- 既定の面が 2 のとき、最初に見えた巡の窓の大きさと位置が面 2 か 3 の決まりどおりであること（1.5、6.2）。
- `dump_balloon` が選んだ面の絵を返すこと（2.6）。

### 直す既存のテスト

動かして確かめたものは無い。読んで数えた範囲である。

| 場所 | 直すこと |
|---|---|
| `crates/areka-seriko/src/skin_facts_tests.rs` 53 行 | 面 1 だけのスコープの `\b[0]` を「知らせない」に変える（4.5） |
| `crates/areka-emo-present/src/balloon_definitions_tests.rs` 97〜115 行 | 設定ファイルの無い面は面 0 と同じ、という期待を「descript.txt だけ」に変え、テストの名前も替える（6.1） |
| `SerikoReplace::Balloon` を組む所: `actor_balloon_face_tests.rs` 49・201 行、`actor_replace_tests.rs` 178・241・288・588 行、`actor_strict_tests.rs` 202 行、`balloon_face_agreement_tests.rs` 166 行 | `policies` に空の表を足す |
| `windowpositions` に値を入れる所: `areka-placement` の `face_windowposition_tests.rs` 35〜60 行・`reseed_tests.rs` 515 行・`script_balloon_overlay_tests.rs` 43 行と 134 行の前後・`balloon_offset_supply_tests.rs` 146 行・`script_balloon_lifetime_tests.rs` 342 行・`scope_add_tests.rs` 130 行（`AddedScope` の欄の型も替えるとき）・`reseed_scaling_tests.rs` 50 行・`scope_add_scaling_tests.rs` 71 行、`areka-runtime` の `display_scaling_reseed_tests.rs` 73 行・`switch_assets_tests.rs` 124 行、`areka` の `switch_finish_face_tests.rs` 178 行からのテスト | `.into()` を足すか、欄の名前を替える |
| `StartupDescriptValues` を組む所: `areka-session` の `app_exit_seat_tests.rs` 108 行・`ghost_switch_test_support.rs` 567 行、`areka` の `ghost_session_restart_tests.rs` 385・413 行・`write_failure_sites_tests.rs` 322 行・`ghost_session_strict_tests.rs` 41 行・`readonly_sites_tests.rs` 406 行・`main_session_mark_write_tests.rs` 108 行・`main_session_mark_tests.rs` 163 行 | `balloon_faces` に既定の値を足す |
| `crates/areka-runtime/src/frame/display_scaling_reseed_tests.rs` 399 行 `the_side_not_swapped_returns_to_its_material_from_before_the_swap` | バルーンの欄の期待を、採寸の値から出している面の原寸へ替える。コンパイルでは見つからない |
| `SeatWindowsSeed` を組む所: `frame_display_scaling_boot_test_support.rs` 346 行・`placement_prepare_scaling_tests.rs` 163 行・`persist_osuwari_tests.rs` 577 行 | 側の表を足す |
| `crates/areka-runtime/src/wire_tests.rs` の `prepare`（67 行）と `prepare_runtime_returns_none_on_missing_ghost_root`（96 行） | `prepare_runtime` の引数を足す |

値が変わらない見込みのもの（確かめる）: 側を渡さずに `\b[1]`・`\b[5]` を出すテスト（`actor_stage_tests.rs`・`actor_stage_close_tests.rs`・`actor_scope_tests.rs`・`film_playback_e2e_tests.rs`・`scope_add_tests.rs`）、`state_balloon_face_tests.rs`、`balloon_props_tests.rs`、`script_balloon_apply_tests.rs` 812 行（`reanchor_after_balloon_resize` は変えない）、`check_script_tests.rs`（診断が 1 件減っても下限の 8 を割らない）。

確保を数えるテスト（`drain_resnap_alloc_tests.rs`・`alloc_idle_tests.rs`・`alloc_talk*`）は、相が増えても値が変わらないことを確かめる。

### 回すコマンド

触ったクレートの `cargo test -p <クレート>`、`cargo check --workspace --all-targets`、`cargo fmt --all -- --check`、`cargo test -p log-capture-kit`。どれも Windows で回す。全体テストは `/kiro-complete` の 1 回だけにする。

## Windows と SSP で測ること

測るのは実装の最初のタスクにする。SSP を起こすときは、毎回開発者の許しを取る。

| # | 測ること | 仮の答え | 外れたら直す所 | 骨組みが変わるか |
|---|---|---|---|---|
| 1 | SSP が頭上・足元に出すときの面（1.3、8.7） | 偶数の面 | 奇数なら `prefers_odd` と 1.3。台本の番号のままなら `pick_in_pair` で番号の偶奇を使う。左右の設定で決まるなら、`BalloonFacePolicy` に左右の答えの欄を 1 つ足し、`FacePolicyPhase` がそれを入れる | 変わらない。3 つ目だけ、配る型の欄が増える |
| 2 | 右に出した後の `num` と Status の `balloon(…)`（6.4、8.7） | 実際に出ている面 | 台本の番号なら、表の `Num` の答えを `requested` に替え、`status_report.rs` が番号を表から読む。選びは変えない。6.4 も直す | 変わらない |
| 3 | 側が変わる巡に、前の絵が画面に一瞬でも見えないか（1.5、3.2） | 見えない | 可視性の相が先に見せた窓の、前の絵が見えるなら、位置の指令が待っている間はそのスコープの可視性の相を 1 巡見送る。直すのは `run_balloon_visibility_phase` の条件 1 か所 | 変わらない |
| 4 | 既定の面が 2 のとき、最初に見えた瞬間の大きさと位置（6.2） | 正しい大きさと位置で現れる | 前の大きさが一瞬見えるなら、測りを選んだ面で行う（M2）。`measure.rs` に面の番号を渡し、側を決めた後でバルーンを測る | 起動の準備の順が変わる。選びの関数は変わらない |
| 5 | どっとさくらのメニュー（8.5） | しっぽがさくらの方を向く | — | — |

1 と 2 は要件の受入基準に触れるので、外れたら要件を直してから進む。1〜5 のどれが外れても、「配置が側を持ち、同じ関数で 2 か所が選ぶ」という骨組みは残る。

## 文書

実装のときに書く。今回のウェーブでは触らない。

- `doc/compat-architecture.md` §8 の `balloon.defaultsurface` の行を「実装済み」に書き直し、面の選びの行を足す。中身は、台本の奇数の扱い、片方が無いとき、頭上・足元、既定の面が無いとき、組の 2 枚で語が違うとき、設定ファイルの無い面、2026-11-01 の SSP の測りと、上の表の 1・2 の結果（8.6）。
- 網羅台帳の `balloon.defaultsurface` の 4 行の状態を、実装した結果に合わせる（8.8）。

## 実装の順

1. SSP と実機の測り（上の表の 1・2。3〜5 は動くものができてから）。
2. `face_pair.rs` と `balloon_missing`（4.5）。ほかに依存しない。
3. `balloon_definitions.rs`（6.1）と `ScopeWindowPosition`（3.7）。
4. `balloon_side.rs` と、側を書く所の全部。
5. `balloon_default_face.rs`。2〜4 と並べて進められる。
6. seriko の材料・選び直し・記録。2 の後。
7. プロパティの表と、2 か所の一致のテスト。2 の後。6 と並べて進められる。
8. `balloon_extent.rs` と大きさの照合（6.2）。4 の後ならいつでもよい。`\b[2]` の今の崩れだけでも直り、単独で確かめられる。
9. 起動の先渡し・装着・材料を配る相・遅れて届いた指令を捨てる決まり。4〜8 の後（相が `settle_balloon_extent` を呼ぶ）。
10. 足したスコープ・バルーンの切り替え・シェルの切り替え。9 の後。
11. 実物の検体のテスト、実機の確かめ、文書。

9 より前は `FacePolicies` を送る所が無いので、面の選びは本番では変わらない。変わるのは、3 の設定ファイルの無い面の定義と、8 の位置の直しだけである。

## 話し合いで決めたこと（2026-12-23・開発者「推奨どおり承認」）

| # | 問い | 決め | 理由 |
|---|---|---|---|
| 1 | 側が変わったとき、絵をいつ替えるか | 位置と同じ巡に替える（案 C）。遅れて届いた指令は捨てる | 1〜2 巡遅れる案は、台本の頭で向きを決めたときに反対の向きの絵が見え、1.5 を満たさない |
| 2 | `\![set,balloonalign]` の直後の `num` | UI が当てるまで前の面の番号を答える | 画面に出ている面と一致する。`none` は先に答えられず、語によって振る舞いを変えない |
| 3 | `none` の左右が解き直しで替わること | 認め、絵も合わせて替える。利用者が動かしたバルーンだけは、`balloon-directional-offset-keys` の決めに従って側を保つ | 位置が替わるのは今の動きで、固定すると位置の決まりを変えることになる |
| 4 | ドラッグ中に側が変わったとき | 絵は替え、窓は動かさない | 離した後の絵が設定と合う |
| 5 | 読めない `balloon.defaultsurface` の警告の数 | 書かれたファイルごとに 1 件 | 直す場所が 2 つあると作者に伝わる |

# 設計: text-reveal-keyframe

## Overview

**Purpose**: バルーンとゴーストの作者が、名前を付けて定義したキーフレームを、字が現れる瞬間に当てられるようにする。

**Users**: バルーンの作者（`descript.txt` に定義と `text_reveal` を書く）と、ゴーストの作者（台本に `\![text,reveal,名前]` を書く）。

**Impact**: 今の字の動きは、固定の式の `hop` と `swing` だけである。本設計は、書かれた名前を字の場所ごとに定義へ引き合わせ、経過時間から姿と濃さを求める道を足す。描く側には倍率だけを足す。作者の動きを使わない表示は変わらない。

確かめた範囲: コードは Linux で読んだ。Windows の組み立て・テスト・画素・時間・SSP の動きは、どれも確かめていない。`keyframe-definition`（以下「上流」）は文書だけで、実装が無い。上流の型は、その `design.md` に書かれた形を使う。

### Goals

- `text_reveal`・`\![text,reveal,…]`・`balloon.*` ブレスの動きの欄に、定義の名前を書ける。
- `descript.txt` に、`surfaces.txt` と同じ文法で定義を書ける。
- 位置・傾き・大きさ・濃さを動かせる。作者の動きの付いた字は、現れてから 10 秒以内に定位置で落ち着く。
- 今の `fade`・`hop`・`swing` の値を先にテストで固定し、作り替えの前後で同じことを示す。

### Non-Goals

- 要件の「Out of scope」の全部。
- 定義を窓の動きから使うこと（`balloon-window-keyframe`）、シェルの絵を動かすこと（`element-keyframe-motion`）、ルビの現れ方（`text-ruby`）。
- 台本の検査で名前が在るかを調べること。

## Boundary Commitments

### This Spec Owns

- 現れ方の指定の読み方（名前と長さの上書き）と、場所ごとに定義を探す順。
- 字に当てられる値・期限・10 秒の上限と、それに合わない定義の記録。
- バルーンの `descript.txt` からキーフレームのブレスを集め、残りの行だけをキーの読み手へ渡すこと。
- バルーンの定義の表の読み込みと、バルーンとシェルの表を文字の層へ渡す道。
- 経過時間だけから値を求める dola の口 `KeyframeTrack`。
- 値 1 つを重ねる計算 `stack`（`areka-emo-compose`）。
- 途中の字の倍率（`GlyphPose::scale`）。

### Out of Boundary

- ブレスの行・値・合成の読み方と、その記録の文言（上流）。
- 上流の spec 文書。頼みは「上流への頼み」に書くだけで、ファイルは直さない。
- 途中の字の選び方・絵の焼き分け・余白・フレームの起こし方の決まり（`text-reveal-dance`。使うだけ）。
- element の単位の換算と台帳（`element-keyframe-motion`）。

### Allowed Dependencies

```
dola ─────────────┐
areka-parsers ─→ areka-emo-compose ─→ areka-emo-present ─→ areka-emo-text ─→ areka-runtime
areka-parsers ─→ areka-ghost・areka-placement
```

- 新しい依存は足さない。`areka-emo-compose` → `dola` は上流が足す。
- 上流のうち使う物は、`lex_with_lines`・ブレスの転記・`KeyframeTable`・`KeyframeDef`・`KeyframeIssue`・`ShellTarget::keyframes()` だけ。
- `areka-emo-text` の中の向きは `reveal_motion → reveal_fade → reveal_keyframe → reveal_lookup → state → actor*`。`place` は `reveal_lookup` より左に在る。前の 4 つは純粋層で、`windows` を使わない。

### Revalidation Triggers

- `KeyframeTrack` か `stack` の形を変えたとき → `element-keyframe-motion`。
- `RevealMode`・`PlaceReveal`・`Pose`・`RevealSchedule::opacity_of` の形を変えたとき → `text-ruby`。`opacity_of` はフェードだけを答え、定義の `alpha` を含まない。
- バルーンの表の置き場（`ScopeBalloonDefinitions::keyframes`）を変えたとき → `balloon-window-keyframe`。
- `descript.txt` を読む新しい口を足したとき → `split_keyframes` を通すかを決め直す（`config-parse-diagnostics`）。
- 上流が `KeyframeBrace`・`KeyframeTable`・`KeyframeOrigin`・`KeyframeIssue::message_in` を変えたとき → この spec。

## Architecture

### Existing Architecture Analysis

- `parse_reveal`（`crates/areka-emo-text/src/reveal_fade.rs:43`）は、`hop` と `swing` のほかの名前を断る。呼び手は、キー（同 `:112`）と台本（`state_reveal_fade.rs:165`）の 2 つである。
- 現れ方は場所ごとの既定と、字の区間ごとの指示の 2 段で決まる（`state_reveal_fade.rs:56-61`）。同じ指示が、普通のバルーンと箱の両方の字に付く。
- 姿の式は `pose`（`reveal_motion.rs:32`）1 つ。始まりと終わりの姿を 0 にする。
- 途中の字の絵は動きの無い姿で焼き、置くときに行列を掛ける（`viewbox_draw_pose.rs:256-268`・`:326-344`）。
- 点の並びの計算は dola の `PointTrack::sample` に在る。公開されておらず、使うには変数の名前と `&mut DolaRuntime` が要る（`crates/dola/src/runtime/facade_keyframe.rs:29`）。
- 普通のバルーンの定義の束を文字の層へ渡す書き手は、`select_balloon_face`（`crates/areka-runtime/src/frame/balloon_face.rs:34`）1 つである。装着（`attach.rs:550`）・スコープの追加（`attach_scope` を共に使う）・切り替え（`switch.rs:866`）が通る。
- シェルの材料は `ShellBoxAssets::hand_to`（`shell_box_assets.rs:52`）が渡す。装着（`attach.rs:267`）と切り替え（`switch.rs:709`）が通る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Descript[balloon descript txt] --> Split[split_keyframes]
    Split --> Keys[balloon key readers]
    Split --> Loader[load_balloon_keyframes]
    Loader --> Defs[ScopeBalloonDefinitions]
    Shell[ShellTarget keyframes] --> BoxAssets[ShellBoxAssets]
    Defs --> Writer[select_balloon_face]
    Writer --> Book[MotionBook]
    BoxAssets --> Book
    Key[text_reveal key] --> Mode[RevealMode]
    Tag[text reveal tag] --> Mode
    Mode --> Place[PlaceReveal]
    Book --> Place
    Place --> Author[AuthorMotion]
    Author --> Track[dola KeyframeTrack]
    Author --> Stack[compose stack]
    Place --> Fading[RevealSchedule fading]
    Fading --> LineFades[line_fades]
    LineFades --> Draw[posed glyph draw]
```

**主な決め**

1. **名前は解かずに持ち、場所ごとに引く。** 指示を読む時点では、どの場所に出るかが決まらない（4.7）。バルーンが替わると引き直しも要る（4.8）。
2. **式は dola に 1 つだけ置く。** 字ごとに `DolaRuntime` の変数を作らず、状態の無い `KeyframeTrack` を足す。段階を求める式と `PointTrack` は、今の再生と同じ物を使う。
3. **重ねる計算は `areka-emo-compose` に置く。** `KeyframeDef` と `Composition` を持つクレートで、`element-keyframe-motion` も使える。足すのは値 1 つを重ねる関数だけにする。単位の換算は相手ごとに違うので分け合わない。
4. **表は `ResolvedBalloonText` に入れない。** 入れると、表が替わっただけで描く資源を作り直す（`actor_attach.rs:371-427`）。背景色や印の絵と同じく、`TextLayerRuntime` が場所の外に持つ。
5. **今の `hop`・`swing` の式と型（`Motion`・`pose`）は残す。** 作者の動きは別の型にし、2 つを合わせる所を `PlaceReveal` 1 つにする。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|---|---|---|---|
| 言語 | Rust 2024 | 全部 | 新しい外部のクレートは無い |
| 時刻と形 | `dola`（ワークスペースの版） | 経過 → 値 | crates.io に出している。足す公開の名前は `KeyframeTrack` と、拒む理由 1 つだけ |
| 描画 | Direct2D（今の束縛） | 倍率の付いた置き方 | 補間は今ある線形と最近傍だけ |
| 記録 | `tracing` | 使えない定義・見つからない名前 | 重さは `warn` |

## File Structure Plan

行数は 2026-12-30 の値。どのファイルも 1,000 行を越えない。テストの本体は、同じフォルダの `<もとの名前>_tests.rs` に置く。

### 新しいファイル

| ファイル | 役目 |
|---|---|
| `crates/dola/src/runtime/keyframe_track.rs`・`keyframe_track_tests.rs` | `KeyframeTrack`。今の再生との突き合わせ |
| `crates/areka-emo-compose/src/keyframe/stack.rs`・`stack_tests.rs` | 値 1 つを重ねる計算 |
| `crates/areka-parsers/src/balloon/keyframe_split.rs`・`keyframe_split_tests.rs` | 本文を、キーフレームのブレスと残りの行に分ける |
| `crates/areka-emo-present/src/balloon_keyframes.rs`・`balloon_keyframes_tests.rs` | バルーンのフォルダから定義の表を読み、記録を出す。**置き場を知る唯一の所** |
| `crates/areka-emo-text/src/reveal_keyframe.rs`・`reveal_keyframe_tests.rs` | `AuthorMotion`。定義を字の動きに直す・使えない理由・単位・重ねて姿にする |
| `crates/areka-emo-text/src/reveal_lookup.rs`・`reveal_lookup_tests.rs` | `MotionBook` と `PlaceReveal`。探す順・引いた結果の覚え・1 回だけの記録 |
| `crates/areka-emo-text/src/actor_reveal_frozen_tests.rs` | 作り替えの前の値の固定（1.5） |
| `crates/areka-emo-text/src/actor_reveal_keyframe_tests.rs` | 文字の層を通した作者の動き（時刻のテスト） |
| `crates/areka-emo-text/tests/reveal_keyframe_pixels_test.rs` | 画素のテスト（今の `tests/reveal_motion_pixels/mod.rs` の支えを使う） |
| `crates/areka/src/runtime_tests/frame/switch_keyframe_tests.rs` | 装着・切り替えで表が届くこと |

### 変えるファイル

| ファイル（行数） | 変えること |
|---|---|
| `crates/dola/src/runtime/timeline_manager/keyframe.rs`（231） | `phase` から、1 回の中の経過を段階に直す式を切り出す |
| `crates/dola/src/runtime/facade_keyframe.rs`（366） | 点の検査と、点を `TrackValue` に直す所を自由な関数に切り出す。`keyframe_times` と間の決まりを分け合う |
| `crates/dola/src/runtime/keyframe_types.rs`（214）・`runtime/mod.rs`（24） | 拒む理由 `RandomIterationDelay`・再輸出 |
| `crates/areka-emo-compose/src/keyframe/mod.rs`（上流が作る） | `stack` の再輸出 |
| `crates/areka-parsers/src/balloon/mod.rs` | `split_keyframes`・`KeyframeSplit` の再輸出 |
| `crates/areka-emo-present/src/balloon.rs`（850） | `read_descript_layer`（`:433`）が、残りの行だけを返す |
| `crates/areka-emo-present/src/balloon_definitions.rs`（195）・`lib.rs` | `keyframes` の欄と `with_keyframes`・`mod`。`f64` を含むので `ScopeBalloonDefinitions` の `Eq` を外す |
| `crates/areka-ghost/src/catalog.rs`（702） | `read_descript_in`（`:543`）が残りの行だけを読む |
| `crates/areka-placement/src/source.rs`（288） | `read_kv`（`:176`）が残りの行だけを読む |
| `crates/areka/src/menu/readme_load.rs` | `warn_if_key_missing`（`:151`）が残りの行だけを読む |
| `crates/areka-runtime/src/assets.rs`（830） | `build_balloon_scopes` がループの前で表を 1 度読み、各スコープの束に `Arc` を入れる。`ShellBoxAssets` にシェルの表を入れる |
| `crates/areka-runtime/src/shell_box_assets.rs`（156） | 欄 `keyframes` と `hand_to` の 1 行。欄を全部書いているテストの組み立て 3 か所（`crates/areka/src/runtime_tests/` の `frame/switch_finish_box_tests.rs:42`・`spine_text_scale_tests.rs:228`・`frame_shell_box_integration_tests.rs:95`）も直す |
| `crates/areka-runtime/src/frame/balloon_face.rs`（120） | `select_balloon_face` が表を渡す |
| `crates/areka-emo-text/src/reveal_fade.rs`（約 140） | `RevealMotion`・新しい並びの読み。`RevealMode` は `Copy` をやめる |
| `crates/areka-emo-text/src/reveal_motion.rs`（約 60） | `Pose` に `px`・`scale`・`alpha` を足し、`pub` にする。式は変えない |
| `crates/areka-emo-text/src/state_reveal_fade.rs`（199）・`state.rs`（806） | 期限を `PlaceReveal` から求める。`Copy` をやめた分の直し |
| `crates/areka-emo-text/src/state_reroute.rs`・`lookahead.rs`（448）・`actor_margin.rs`（178）・`actor_fade.rs`（153） | `PlaceReveal` を渡す。`alpha`・単位・倍率を姿に直す |
| `crates/areka-emo-text/src/actor.rs`（952） | 欄 `motions: MotionBook` 1 つと、その初期化（4 行ほど） |
| `crates/areka-emo-text/src/actor_decoration.rs`（364）・`actor_forget.rs`・`actor_present.rs`（932） | 表を受ける口 2 つ・忘れる 1 行・`line_fades` の呼び出しの引数 |
| `crates/areka-emo-text/src/viewbox_fade.rs`・`viewbox_draw_pose.rs`（372） | `GlyphPose::scale` と置き方 |
| `crates/areka-emo-text/src/lib.rs`（763） | `mod` 2 つ・冒頭の純粋層の一覧・`PURE_SOURCES` と、その数の期待（`:685` の 135）。COM に触る新しいテストは `SOURCES_OUTSIDE_THE_PURE_SCAN` |
| `RevealMode` などを直に組むテスト（`grep` で 15 ファイル） | 型の形だけ。期待する値を変えない（読み方が変わる名前は「現れ方の指定を読む」に挙げる） |

`frame/attach.rs`（601）と `frame/switch.rs`（988）は変えない。どちらも上の 2 つの書き手を通るためである。

文書: `doc/keyframe-grammar.md`・`doc/compat-architecture.md` §8（`:564` の行と新しい 1 行）・`book/src/authors.md`・`crates/areka/src/mcp/check_script_judge_tests.rs`（627 行・見本）・`crates/dola/README.md`（キーフレームの節に 1 行と「Rejected requests」に 1 行）。

## System Flows

### 名前を引く

```mermaid
flowchart TB
    Start[motion spec at a place] --> Current{hop or swing}
    Current -->|yes| InBalloon{balloon place and authored entry}
    InBalloon -->|no| Builtin[current motion]
    InBalloon -->|yes| Usable
    Current -->|no| Box{box place}
    Box -->|yes| ShellLook[shell table]
    Box -->|no| BalloonLook[balloon table]
    BalloonLook -->|found| Usable
    BalloonLook -->|missing and from tag| ShellLook
    BalloonLook -->|missing and from key| Missing[no motion and record]
    ShellLook -->|found| Usable
    ShellLook -->|missing| Missing
    Usable{usable body} -->|yes| Build[expand and build AuthorMotion]
    Usable -->|no| Unusable[no motion and record]
```

- 「在る」は、`get(name)` が答え、`origin` が `Builtin` でないこと。文法の最初から在る `hop`・`swing` は、字からは見つからない物として扱う。
- 先に見つかった定義が使えなくても、次の表へ進まない（4.4）。`keyframe.hop` が使えない定義のときも、今の動きに戻さず、動きを付けない。

### 表が替わるとき

- 面の書き手は面が替わるたびに走る。同じ `Arc` を渡されたら `MotionBook` は何もしない。だから記録が増えるのは、表を読み直したときだけになる。
- バルーンの切り替えでは、書き手が走る相（drain・切り替え）が、文字の層の再追従より前に在る（`balloon_face.rs:1-7`）。古いキーを新しい表で引くことは、ふだん無い。文字の配置先が取れずに再追従が次のフレームへ延びたときだけ、見つからない記録が 1 件余分に出うる。
- 台本の頭・`\c`・トークの切り替えでは、覚えを捨てない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|---|---|---|---|---|
| 1.1, 1.4 | 作者の動きの無い表示は同じ | RevealModeParse, PlaceReveal, PosedDraw | `RevealMotion::Current`, `pose`, `posed` | 名前を引く |
| 1.2 | フレームと記録が同じ | FadingSchedule, MotionBook | `gate_time` | — |
| 1.3 | ブレスの無いバルーン | KeyframeSplit, BalloonKeyframes | `rest` は借用のまま | — |
| 1.5 | 値の固定 | FrozenTests | `actor_reveal_frozen_tests` | 実装の順 |
| 2.1, 2.2, 2.3 | キー・台本・箱で名前を使う | RevealModeParse, MotionBook | `RevealMotion::Named` | 名前を引く |
| 2.4, 2.5, 2.6 | 長さの上書き・長さ 0 | AuthorMotion | `AuthorMotion::build` | — |
| 2.7 | フェードとの組み合わせ | FadingSchedule | `PlayedReveal` | — |
| 2.8, 2.10, 2.11, 2.12 | 並びの読み方 | RevealModeParse | `parse_reveal` | — |
| 2.9 | 範囲・持続・優先 | FadingSchedule | `GlyphFades` | — |
| 2.13 | 台本の検査 | CheckScriptSample | `consumer_ledger` は変えない | — |
| 3.1, 3.2 | 同じ読み方 | KeyframeSplit, BalloonKeyframes | `KeyframeTable::read` | — |
| 3.3, 3.4 | キーの読みとの分け方 | KeyframeSplit | `KeyframeSplit::rest` | — |
| 3.5 | 読めない所の記録 | BalloonKeyframes | `KeyframeIssue` | — |
| 3.6 | 閉じていないブレス | KeyframeSplit, BalloonKeyframes | `KeyframeSplit::unclosed` | — |
| 3.7, 3.8 | 面ごとの設定ファイル | BalloonKeyframes, MotionBook | `read_face_override_layer` は変えない | — |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.7 | 探す順 | MotionBook | `PlaceReveal::of` | 名前を引く |
| 4.6 | 合成の中の名前 | AuthorMotion | 同じ表の `expand` | — |
| 4.8 | 切り替えの後 | MotionBook, AssetHandOver | `set_balloon_keyframes`, `set_shell_keyframes` | 表が替わるとき |
| 5.1, 5.2 | 受ける `target` | AuthorMotion | `MotionFault::Target` | — |
| 5.3, 5.4 | 単位 | AuthorMotion, LineFades | `Pose::{dx, dy, px}` | — |
| 5.5, 5.6 | 向き・中心・掛ける順 | LineFades, PosedDraw | `posed` | — |
| 5.7 | 配置を変えない | PosedDraw | `GlyphPose::scale` | — |
| 5.8, 5.9 | フェードと `alpha` | AuthorMotion, LineFades | `Pose::alpha` | — |
| 5.10, 5.11 | 元の値と重ね方 | Stack, AuthorMotion | `stack` | — |
| 5.12 | 動かす字の範囲 | LineFades | `line_fades` | — |
| 6.1, 6.2 | 経過から値 | KeyframeTrack, AuthorMotion | `KeyframeTrack::sample` | — |
| 6.3, 6.8, 6.11, 6.12 | 終わり方 | AuthorMotion, FadingSchedule | `AuthorMotion::end` | — |
| 6.4, 6.5 | 端を直さない | AuthorMotion | `AuthorMotion::pose` | — |
| 6.6, 6.7 | `delay` の間 | KeyframeTrack | `FillMode` | — |
| 6.9, 6.10, 6.13 | 使えない時間 | AuthorMotion | `MotionFault::{Infinite, RandomDelay, TooLong}` | — |
| 7.1, 7.2, 7.4 | 見つからない・使えない名前と記録 | MotionBook | `MotionFault`, `warned` | 名前を引く |
| 7.3 | 読めない並び | RevealModeParse | `RevealParseError` | — |
| 7.5 | 台詞を止めない | MotionBook | `Option` で答える | — |
| 8.1 | 余白と切り方 | Margin, PosedDraw | `needs_margin`, `reach` | — |
| 8.2 | 押せる範囲・数・時間 | LineFades | 変えない | — |
| 8.3, 8.4 | 進める・`\_q` | FadingSchedule | `opaque_until`, `instant_section` | — |
| 8.5 | `text_scroll_out` | RevealModeParse | `parse_fade` は変えない | — |
| 8.6, 8.7 | 押し出しと切り替わり | PosedDraw | `LineFade` の鍵 | — |
| 9.1, 9.2 | 落ち着いた画素 | PosedDraw | `LineKey`・`needs_exact` の節 | — |
| 9.3, 9.4 | フレームを起こす・戻る | FadingSchedule | `gate_time` | — |
| 9.5 | 1 フレームの予算 | BudgetMeasure | 測り方は `text-reveal-dance` と同じ | — |
| 10.1, 10.2, 10.3, 10.4, 10.5 | 文書 | Documents | — | — |
| 10.6 | 検査の見本 | CheckScriptSample | — | — |
| 10.7 | テスト | Testing Strategy | — | — |

## Components and Interfaces

| Component | Layer / ファイル | Intent | Req Coverage | Key Dependencies | Contracts |
|---|---|---|---|---|---|
| KeyframeTrack | dola `keyframe_track.rs` | 経過だけから値と終わりを答える | 6.1, 6.2, 6.6, 6.7 | `PointTrack`（P0） | Service |
| Stack | compose `keyframe/stack.rs` | 値 1 つを重ねる | 5.10, 5.11 | 上流の `Composition`（P0） | Service |
| KeyframeSplit | parsers `balloon/keyframe_split.rs` | ブレスと残りに分ける | 1.3, 3.1〜3.4, 3.6 | 上流の `lex_with_lines`（P0） | Service |
| BalloonKeyframes | present `balloon_keyframes.rs` | 表を読み、記録を出す | 3.1, 3.2, 3.5〜3.8 | `KeyframeTable::read`（P0） | Service |
| AssetHandOver | runtime `assets.rs`・`shell_box_assets.rs`・`balloon_face.rs` | 表を文字の層へ渡す | 4.8 | `ShellTarget::keyframes`（P0） | State |
| RevealModeParse | emo-text `reveal_fade.rs` | 現れ方の指定を読む | 1.4, 2.1〜2.12, 7.3, 8.5 | なし | Service |
| AuthorMotion | emo-text `reveal_keyframe.rs` | 定義を字の動きに直す | 2.4〜2.6, 4.6, 5.x, 6.x | KeyframeTrack・Stack（P0） | Service |
| MotionBook・PlaceReveal | emo-text `reveal_lookup.rs` | 場所ごとに名前を引く | 2.x, 4.x, 7.x | AuthorMotion（P0） | Service, State |
| FadingSchedule | emo-text `state_reveal_fade.rs`・`actor_fade.rs` の `gate_time` | 途中の字と期限を決める | 1.2, 2.7, 2.9, 6.x, 8.3, 8.4, 9.3, 9.4 | PlaceReveal（P0） | State |
| LineFades | emo-text `actor_fade.rs` | 姿を画素の値に直す | 5.x, 8.2 | FadingSchedule（P0） | Service |
| Margin | emo-text `actor_margin.rs`・`lookahead.rs` | 余白が要るかを決める | 8.1 | PlaceReveal（P0） | Service |
| PosedDraw | emo-text `viewbox_fade.rs`・`viewbox_draw_pose.rs` | 倍率つきで置く | 5.5〜5.7, 8.1, 8.6, 8.7, 9.1, 9.2 | Direct2D（P0） | Service |
| FrozenTests・BudgetMeasure・Documents・CheckScriptSample | テスト・測り・文書 | 確かめと説明 | 1.5, 2.13, 9.5, 10.x | — | — |

### dola

#### KeyframeTrack

```rust
/// 経過だけから値を求めるキーフレーム（変数も再生の状態も持たない）。
pub struct KeyframeTrack { /* 1 回の中身・最初の始まり・1 回の時間・間・回数 */ }

impl KeyframeTrack {
    /// `start_keyframe` と同じ頼みを受け、同じ理由で拒む。`variable`・`tag`・`start_time` は使わない。
    pub fn new(request: KeyframeRequest) -> Result<Self, KeyframeRejection>;
    /// 始まりの時刻からの、全部の回の終わり。回数が無限なら `None`。型に収まらなければ端に張り付く。
    pub fn end(&self) -> Option<TimeDelta>;
    /// 始まりの時刻から `elapsed` 後の答え。確保しない。
    pub fn sample(&self, elapsed: TimeDelta) -> KeyframeSample;
}
```

- **頼みの型は `KeyframeRequest` を使い回す。** 新しい頼みの型を公開しない。2 つの口が同じ欄を同じ意味で受ける。
- **拒む理由を 1 つ足す**: `KeyframeRejection::RandomIterationDelay`。回数が 2 以上か無限で、間の最小と最大が違うとき、`KeyframeTrack::new` だけが返す。無作為の間は経過だけから決まらないためである。ワークスペースに、この列挙を全部の腕で受ける所は無い（`grep`）。`#[non_exhaustive]` が付いていないので、crates.io の利用者の `match` は通らなくなりうる。受け入れ、`crates/dola/README.md` の「Rejected requests」に足す。
- **段階の求め方**: `t = elapsed − delay`。`t` が負なら遅れの間。1 回の時間が 0（`time` を書かない定義も同じ）なら、割らずに「終わり」と答える。1 回の時間（`lap`）と間の和で `t` を割り、何回目か（最後の回で止める）と、その回の中の経過を整数で求める。後ろの半分「回の中の経過 → 途中・間・終わり」は、今の `phase`（`timeline_manager/keyframe.rs:25-42`）から切り出した 1 つの関数を両方が呼ぶ。
- 1 回の時間が 0 の有限の回数では、今の再生と同じく間を無しにする（`facade_keyframe.rs` の `keyframe_storyboard` の決まりを分け合う）。
- **確かめ**: 設計の段で、同じ割り算の式を使い捨ての Rust に書き、公開の `DolaRuntime` と比べた。長さ 0 を含む 4 種・倍率 4 種・遅れ −100〜99ms・1〜4 回・間 0〜59ms・`fill-mode` 4 種の無作為な 4,000 本を 40 回ずつ刻み、160,000 個の答えが全部一致した。`default` の点と無限の回数は、この試しに入っていない。実装ではこの突き合わせを、それらを足してテストに残す。

### areka-emo-compose

#### Stack

```rust
/// 今の値 `under` に、キーフレーム 1 つの答え（値と当て具合）を重ねる。
pub fn stack(target: &KeyframeTarget, composition: Composition, under: f64, value: f64, weight: f64) -> f64;
```

| `composition` | `target` | 答え |
|---|---|---|
| `Replace` | 全部 | `under + (value − under) × weight` |
| `Add` | `Translate`・`Rotate`・`Skew` | `under + value × weight` |
| `Add` | `Scaling`・`Alpha` | `under × (1 + (value − 1) × weight)` |

`default` の点は dola が当て具合で返す（始まりだけ `default` なら `e(t)`）。この式だと、`add` の `default` は「何もしない数」、`replace` の `default` は「前に重ねた答え」になる（5.10）。`Clipping`・`Image` は上流が `Replace` に直すので、`Add` で来ない。呼ばれたら `Replace` と同じに答える。

このファイルは上流の着地の後に、上流が作るフォルダへ足す。上流の文書は直さない。

### areka-parsers

#### KeyframeSplit

```rust
/// 本文を、閉じたキーフレームのブレスと、残りの本文に分けた物。
pub struct KeyframeSplit<'a> {
    /// ブレスの行を空行に替えた本文（行の番号は変わらない）。ブレスが無ければ借用のまま。
    pub rest: Cow<'a, str>,
    pub braces: Vec<KeyframeBrace>,
    /// 閉じていないキーフレームのブレスの見出し。
    pub unclosed: Vec<KeyframeRow>,
}
pub fn split_keyframes(text: &str) -> KeyframeSplit<'_>;
```

- 本文に `{` が無ければ、字句に掛けずに返す。
- 上流の `lex_with_lines` と、`surfaces.txt` のブレスを `KeyframeBrace` に写す関数をそのまま使う。だから見出しの選び方・行・記録の番号が `surfaces.txt` と同じになる（3.1・3.2）。
- 見るのは、上流が `KeyframeText::braces` に入れるのと同じ見出し（`keyframe.` で始まるか `keyframe` だけ・大小は問わない）のブレスだけ。ほかの見出しのブレスには触らない。
- **空行に替える行**は、見出しの行と中の行だけ。見出しと `{` の間の行と、ブレスの外の行は残す（3.4）。`{`・`}` の行と `//` の行は、今もキーとして働かないので残してよい。
- **閉じていないブレス**（3.6）: `Token::Reopened`（`}` の前に次の `{` が来た）と `Token::Unclosed`（終わりまで `}` が無い）の両方。`Reopened` の直前に出る `Brace` は、ブレスに数えず、中の行を空行に替えない。見出しだけを `unclosed` に入れる。例:

```
keyframe.a
{
target,rotate
font.height,20        ← a は閉じていないので、今と同じくキーとして効く
keyframe.b
{
target,alpha
}
```

**どの読み手が通すか**: 6 つとも通す。ブレスの中の行をキーとして読まない決まり（3.3）に、除く読み手が無いためである。

| 読み手 | 通す所 |
|---|---|
| 面のモデル（`balloon.rs:534`）・透過と色空間（`:659`）・面ごとの定義（`balloon_definitions.rs:96`） | `read_descript_layer`（`balloon.rs:433`）の 1 か所 |
| 名前と作者（`catalog.rs:350`） | `read_descript_in`（`:543`）の 1 か所。一覧の名前・説明書・更新先の読みも通る |
| 作者の DPI（`source.rs:208`） | `read_kv`（`:176`）の 1 か所 |
| 説明書のキーの警告（`crates/areka/src/menu/readme_load.rs:151` の `warn_if_key_missing`） | `parse_kv_lowercased` に渡す前の 1 か所 |

後の 3 つはゴーストとシェルの `descript.txt` も読む。変わるのは、そこに閉じた `keyframe.*` のブレスが在るときだけで、今それを読む所は無い。

### areka-emo-present

#### BalloonKeyframes

```rust
/// バルーンの定義の表を読む。`label` は記録に出すバルーンの名前。失敗しない。
pub fn load_balloon_keyframes(balloon_dir: &Path, label: &str) -> Arc<KeyframeTable>;
```

1. `descript.txt` を `read_decoded`（`balloon.rs:426`。クレートの中へ公開する）で読む。`read_descript_layer` はブレスを除いた後の本文を返すので使わない。読めなければ空の表を返す（読めない記録は、今の `read_descript_layer` が出す）。
2. `split_keyframes` → `KeyframeTable::read`。
3. `unclosed` と `KeyframeIssue` を、1 件ずつ `warn!` で出す。欄は `balloon`（名前）、文はファイル名・行の番号・見出し・原文・理由。ブレスが無ければ `debug!` も出さない（1.3）。

**置き場を替えるとき**: SSP がブレスで壊れたら、1 の読むファイルを `keyframes.txt` に替える。この関数の中だけで済む。`split_keyframes` を通す 4 か所は、ブレスの無い `descript.txt` をそのまま返すので、残しても害は無い。面ごとの設定ファイルは今も読まない（3.7）。

`ScopeBalloonDefinitions` に `keyframes: Arc<KeyframeTable>` を足す。`single` と読み込みは既定の表を入れ、`with_keyframes(self, Arc<KeyframeTable>) -> Self` で替える。

### areka-runtime

#### AssetHandOver

| 表 | 作る所 | 運ぶ物 | 渡す所 | 通る道 |
|---|---|---|---|---|
| バルーン | `build_balloon_scopes`（`assets.rs:673`）のループの前で 1 度 | 各スコープの `ScopeBalloonDefinitions::keyframes`（同じ `Arc`） | `select_balloon_face` → `TextLayerRuntime::set_balloon_keyframes(&actor, Arc<KeyframeTable>)` | 装着・スコープの追加・切り替え・読み直し |
| シェル | `ShellTarget::keyframes()`（上流） | `ShellBoxAssets::keyframes: Arc<ShellKeyframes>` | `hand_to` → `TextLayerRuntime::set_shell_keyframes(Arc<ShellKeyframes>)` | 装着・切り替え・読み直し |

- **`Send`**: 資産は別のスレッドで組み、`spawn_build_worker` の `T: Send`（`switch_assets.rs:183`）を通る。2 つの表は `Arc`・文字列・数・`CssEasing` だけなので `Send` になる見込み。違えば組み立てが落ちるので、テストは足さない。`KeyframeTrack` は `Rc` を持ちうるので `Send` でない。画面のスレッドで、名前を引くときに作る。
- スコープを後から足すとバルーンをもう 1 度読むので、記録ももう 1 度出る。「読み込み 1 回につき 1 回」（7.4）に合う。

### areka-emo-text: 指定・定義・引き方

#### RevealModeParse（現れ方の指定を読む）

```rust
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RevealMode { pub fade: Option<TimeSpan>, pub motion: Option<RevealMotion> }

/// 書かれた動き（定義を引く前）。
#[derive(Clone, Debug, PartialEq)]
pub enum RevealMotion {
    /// `hop`・`swing`。`motion.length` は、書かれていなければ今の既定。`written` は長さが書かれていたか。
    Current { motion: Motion, written: bool },
    /// 定義の名前。`length` は書かれた長さ（0 も残す）。
    Named { name: Arc<str>, length: Option<TimeSpan> },
}
```

`Motion`・`MotionKind`・`pose` の式・既定の長さは変えない。`written` は、バルーンに `keyframe.hop` が在るときに、`hop`（定義の `time` を使う）と `hop,200`（上書き）を見分けるために要る。

`parse_reveal` の読み方:

1. 先頭が `none` なら、後ろに何か在れば `ExtraArgs`、無ければ「無し」。
2. 先頭が `fade` なら、次の欄を見る。前の空白を除いた頭が数字・`+`・`-`・`.` か、欄が空なら、フェードの長さとして `parse_length` で読む。そうでなければ長さは 150ms で、次の欄から動きが始まる。
3. 残りが空なら動き無し。1 つなら名前、2 つなら名前と長さ、3 つ以上は `ExtraArgs`。
4. 名前の欄が空・`fade`・`none`・ASCII の数字だけなら読めない値にする（フェードの前なら `UnknownName`、`fade,150,300` は今と同じ `ExtraArgs`）。`hop`・`swing` は `Current`、ほかは `Named`。
5. 長さは今の `parse_length`（数字だけ）。`Current` で 0 なら今と同じく動き無し。`Named` の 0 は残し、名前が見つからないことの記録（7.2）を失わない。

**今のテストで答えが変わる名前**（`reveal_fade_tests.rs` の `parse_table`・`unreadable_motions_are_errors`・`resolve_warns_*` と、`state_reveal_fade_tests.rs` の対になる所）: `Fade`・`FADE,150`・`None`・`Hop`・`SWING,300`・`bad` のように単独で書いた知らない名前と、`fade,abc`・`fade,Hop`・`fade,150,x` は、読めない値から名前になる。要件の「決めたこと」7 のとおりで、1.1 の条件（`none`・`fade`・`hop`・`swing` だけ）の外である。`fade,-1`・`fade,150ms`・`fade, 150`・`fade,`・`fade,1.5` は、読めない値のままになる。

読めない値の記録の文は、受け付ける形に「定義の名前[,ミリ秒]」を足す。

#### AuthorMotion（定義を字の動きに直す）

```rust
pub struct AuthorMotion { parts: Vec<MotionPart>, end: TimeSpan }
struct MotionPart { target: KeyframeTarget, composition: Composition, track: KeyframeTrack, end: TimeDelta }

/// 字に当てられない理由。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MotionFault {
    NotFound, Unusable(UnusableReason), Target, Infinite, RandomDelay, TooLong, Rejected(KeyframeRejection),
}

impl AuthorMotion {
    /// `defs` は重ねる順。使えない定義だけを外し、その名前と理由を返す。残りが動かなければ `None`。
    pub(crate) fn build(defs: &[Arc<KeyframeDef>], length: Option<TimeSpan>) -> (Option<AuthorMotion>, Vec<(Arc<str>, MotionFault)>);
    /// いちばん遅い定義の終わり（0 より大きく、10 秒以下）。
    pub(crate) fn end(&self) -> TimeSpan;
    pub(crate) fn pose(&self, elapsed: TimeSpan) -> Pose;
}
```

定義 1 つを確かめる順:

1. `target` が `translate`・`scaling` の仲間・`rotate`・`alpha` でなければ `Target`。
2. 回数が無限なら `Infinite`。
3. 間の範囲の最小と最大が違い、回数が 2 以上なら `RandomDelay`。1 回なら間を使わないので受ける。
4. 長さの上書きは `time` にだけ入れる。`KeyframeTrack::new` が `TimeOutOfRange` を返せば `TooLong`、ほかの拒みは `Rejected`（上流が確かめているので、ふだんは起きない）。
5. 上書きの長さが 0 なら、`delay` が在っても `build` は動きを返さない（2.6・合成でも同じ）。1〜4 の確かめと記録は先に済ませる。
6. `end` が 10 秒（`MAX_MOTION`）を越えれば `TooLong`。ちょうど 10 秒は受ける。`end` が 0 以下なら、記録せずに外す（6.12）。

**単位を track の中で分けて持つ**。1 つの定義に `0`（px）と `-0.1em` が混ざり、字の大きさは字ごとに違う。`em` の量と `px` の量を別の数として並べると、間をつなぐ計算も重ねる計算も、字の大きさを知らないまま正しい。

| `target` | dola の点の値 | 姿の欄 |
|---|---|---|
| `translate` | `Quad[em の横, em の縦, px の横, px の縦]` | `dx`・`dy`・`px` |
| `translate-x`・`-y` | `Pair[em, px]` | 片方の軸 |
| `scaling` ／ `-x`・`-y` | `Pair` ／ `Scalar` | `scale` |
| `rotate` | `Scalar` | `tilt` |
| `alpha` | `Scalar`・範囲 0〜1 | `alpha` |

`Em` と `Ratio`（`%`）は、どちらも字の大きさに対する割合なので、同じ `em` の欄に入れる（5.3）。

```rust
pub struct Pose {
    pub dx: f32, pub dy: f32,      // 今のまま。字の大きさに対する割合
    pub tilt: f32,                 // 今のまま。度
    pub px: (f32, f32),            // 足す。image px
    pub scale: (f32, f32),         // 足す。何もしない値は 1
    pub alpha: f32,                // 足す。何もしない値は 1
}
```

`Default` は手で書く（倍率と `alpha` が 1）。`hop`・`swing` の式は、足した欄に既定を入れるだけである。

**姿の求め方**: 欄を元の値（ずれと傾き 0・倍率と `alpha` 1）から始め、`parts` を順に見る。`elapsed` が `end` 以後の定義は飛ばす（6.3・6.11）。`Unapplied` も飛ばす。`Applied` は欄ごとに `stack` を掛ける。計算は `f64` で行い、最後に `alpha` を 0〜1 に収めて `f32` にする。始まりと終わりの値は直さない（6.4・6.5）。

**`fill-mode`**: 4 種ともそのまま dola へ渡し、定義の終わりの後は上の決まりで飛ばす（6.8）。結果は次のとおり。

| 書いた値 | `delay` の間 | 回と回の間 | 定義の終わりの後 |
|---|---|---|---|
| `none` | 当てない | 当てない | 当てない |
| `backwards` | 0% の値 | 当てない | 当てない |
| `both` | 0% の値 | 100% の値 | 当てない |
| `forwards` | 当てない | 100% の値 | 当てない |

#### MotionBook と PlaceReveal（名前を引く）

```rust
/// 定義の表と、引いた結果の覚え（`TextLayerRuntime` の欄 1 つ）。
#[derive(Default)]
pub struct MotionBook { /* シェルの表・スコープ → バルーンの表・RefCell の覚え */ }

impl MotionBook {
    pub(crate) fn set_shell(&mut self, table: Arc<ShellKeyframes>);
    /// 同じ `Arc` なら何もしない。
    pub(crate) fn set_balloon(&mut self, actor: &ActorKey, table: Arc<KeyframeTable>);
    pub(crate) fn forget(&mut self, actor: &ActorKey);
}

/// 1 つの場所の、既定の現れ方と引き方。
#[derive(Clone, Copy)]
pub struct PlaceReveal<'a> { book: &'a MotionBook, place: &'a PlaceKey, default: &'a RevealMode, quiet: bool }

/// 引き終えた現れ方。
#[derive(Clone, Default)]
pub struct PlayedReveal { pub fade: Option<TimeSpan>, pub motion: Option<PlayedMotion> }
#[derive(Clone)]
pub enum PlayedMotion { Current(Motion), Author(Rc<AuthorMotion>) }

impl PlaceReveal<'_> {
    /// `directive` が `None` なら場所の既定（キー）として、`Some` なら台本の指示として引く。
    pub(crate) fn of(&self, directive: Option<&RevealMode>) -> PlayedReveal;
    /// 先読み用。記録を出さない。
    pub(crate) fn quiet(self) -> Self;
}
```

- **覚えの鍵**は、場所・キーか台本か・`RevealMotion`。中身は、引いた結果（動かないなら `None`）と、まだ出していない理由。
- **速い道**: 動きの無い指定は、覚えにも表にも触らずに返る。`hop`・`swing` は、普通のバルーンの表に同じ名前の作者の定義が無ければ、そのまま今の動きを返す。どちらも確保しない。
- 名前つきは、初めて引いたときだけ確保する。2 回目からは覚えを読み、`Rc` の数を 1 つ増やすだけで、フレームごとに確保しない。
- **捨てる時**: シェルの表が替われば全部。バルーンの表が替わればそのスコープの普通のバルーンの分。`forget_actor` ではそのスコープの分。
- 台本が長さを毎回変えると覚えが増えるので、1 つの場所が 64 件を越えたら、その場所の覚えを空にして引き直す（`shortcut:` のコメントを付ける）。記録の覚えは別に持つので、記録は増えない。

**記録**（7.2・7.4）: `warn!` の欄は `actor`・`place`・`value`（書かれた名前と長さ）・`name`（問題の定義の名前。合成では中の定義）・`reason`。`NotFound` は「見つからない」、ほかは「使えない」と書き、理由ごとに文を分ける。（場所・名前・理由）の組を覚え、表が替わるまで 2 度は出さない。先読み（`lookahead.rs`）は `quiet` で引く。先に静かに引いた分の理由は覚えに残り、届いた字が初めて引いたときに出る。

**`None` の扱い**: 名前が使えなくても、並べたフェードは効く（7.1）。余白も付けない。

### areka-emo-text: 途中の字・余白・置き方

#### FadingSchedule

`RevealSchedule` の `fading`・`fade_window`・`has_fading`・`has_motion`・`opacity_of` は、`default: RevealMode` の代わりに `&PlaceReveal` を受ける。

- 途中かどうかは `elapsed < 動きの期限`。期限は、`Current` なら `Motion::length`、`Author` なら `AuthorMotion::end()`。`fade_window` も同じ期限の最大を使うので、長い定義の字が範囲から落ちない。期限は 10 秒以下なので、範囲は広がりすぎない。
- `FadingGlyph` の `motion` を `pose: Option<Pose>` に替える。姿を求める所が 1 つになり、`Copy` と `==` を保てる。姿が一時的に定位置と同じでも `Some` のままなので、期限までフレームを起こし続ける（9.3）。期限が来れば `gate_time` が `None` になり、落ち着いた姿を 1 回描いて待機に戻る（9.4）。
- `opaque_until` より前の字と `\_q` の字は、表を引かずに「無し」になる（8.3・8.4）。
- 門の鍵 `FrameWholeKey` に表を足さない。表が替わって途中の字の有無が変われば `gate_time` が変わり、途中の字が在る間は時刻が毎フレーム変わる。余白は、次に字が届いて提示されるフレームで付く。

#### LineFades（`actor_fade.rs`）

- 不透明度は `フェードの不透明度 × pose.alpha`（5.8）。
- ずれは `pose.dx × 字の大きさ + pose.px.0`（縦も同じ）。`GlyphPose::offset` は image px で、置くときに拡大率 `k` が掛かる。だから `px` はバルーンの文字の大きさと同じ画素になる（5.4）。
- 中心は今の式のまま（送りの幅の真ん中と、行の下端から字の大きさの半分）。書字方向で姿の軸は替えない（5.5）。
- **有限でない値**: 今の検査（`:93-101`）に、傾き・倍率・不透明度を足す。どれか 1 つでも有限でなければ、その字を動かさず、フェードだけの濃さで置く。

#### PosedDraw

`GlyphPose` に `scale: (f32, f32)` を足す。

- `posed`（`viewbox_draw_pose.rs:256`）: 倍率が 1 で傾きが 0 なら、今の整数の平行移動と最近傍のまま。ほかは「中心へ寄せる → 倍率 → 回転 → 戻す → ずらす」の行列と線形の補間にする（5.6）。
- 定位置かの判定（`:332`）と `range_independent`（`:364`）に、倍率が 1 かを足す。
- **倍率 0**: 横か縦のどちらかが 0 の字は、不透明度 0 の字と同じ所で飛ばし、描かない。逆行列の無い変換を Direct2D に渡さない。
- **負の倍率**: 反転として、そのまま行列に掛ける。描く範囲を求める `reach`（`:271`）は 4 隅を運ぶので、反転にも使える。
- 焼いた絵を伸び縮みさせるので、拡大はぼやけ、小さい縮小は細い線が欠けうる。現れる間だけの姿なので受け入れる。大きさごとに字形を焼き直す形は、フレームごとに焼くことになり、予算（9.5）に響く。

## 行の鍵 `LineKey` と `LineDraw::needs_exact`

`emo-text-color-glyph-reuse` の申し送り（brief の末尾、同 spec の `design.md` の「Revalidation Triggers」）への答え。

### `LineKey` に入れる物

| 物 | 入れるか | 理由 |
|---|---|---|
| 倍率 | **入れる**（`GlyphPose` の欄として） | 行の見た目を変える。`LineKey::fade`（`viewbox_diff.rs:60`）の `LineFade` は `PosedGlyph` を持ち、`==` は欄から作られている（`viewbox_fade.rs:9-24`）。`GlyphPose` に欄を足せば鍵にも入り、別の直しは要らない |
| `alpha` | 別には入れない | 掛けた後の値が `PosedGlyph::opacity` に入り、もう鍵の中に在る |
| `em`・`px` のずれと傾き | 別には入れない | `GlyphPose::offset`・`tilt` に直した後の値が、もう鍵の中に在る |
| 定義の名前・表・長さ・経過 | 入れない | 行の画素は、上の姿と濃さだけで決まる。表が替わって姿が変われば鍵も変わる。姿が同じなら描き直さなくてよい |

`same_pictures`（`:102`）は姿も倍率も見ない。焼いた絵は動きの無い姿なので、倍率だけが変わるフレームは焼き直さず、置き直すだけになる（9.5）。残した行が古い倍率で出ることは、`==` が倍率を見ることで防ぐ。どちらもテストで見る。

有限でない値は鍵に入らない（NaN は自分と等しくなく、毎フレーム記録し直しになる）。

### `needs_exact` に入れる物

**何も入れない。** `needs_exact`（`viewbox_draw_render.rs:609`）が挙げるのは、焼くときに縁の画素が的の絵の寸で変わる描きである。

- 呼ぶのは焼く前の 2 か所（`viewbox_draw_record.rs:302`・`viewbox_draw_fade.rs:376`）で、受ける `LineDraw` に姿は無い。倍率も `alpha` も、焼いた後の `place` で初めて使う。焼く絵の中身と寸は、この spec の前と 1 画素も変わらない。
- `alpha` は `DrawBitmap` の不透明度に掛かるだけで、図形を足さない。
- 倍率を掛けた字は線形に補間する。読むのは同じ絵の画素で、絵を借りたときの余りの所は、焼く前に絵の全部を消すので透明である（`viewbox_draw_fade.rs:465-469`）。傾いた字が今すでに同じ読み方をしている。
- 字より先に塗る物も、新しい図形も足さない。

動いている字の絵（`PictureUse::Moving`）は、今もいつも寸ちょうどで借りる（`viewbox_draw_pictures.rs:454` の `debug_assert!`）。これも変えない。

## 今の値の固定（要件 1.5）

**作り替えより前に、これだけを 1 つのコミットで入れる。** 今のコードで通った後に、`RevealMode`・`Pose`・dola の直しを始める。

- 場所: `actor_reveal_frozen_tests.rs`。今の `actor_reveal_motion_tests.rs` の子として置き、その支え `play_at` を使う。固定する表は型の作り替えに触れない（変わるのは支えの中だけ）。
- 入力: 定義の無いバルーンで `fade`・`fade,300`・`hop`・`hop,400`・`swing`・`swing,150`・`fade,80,hop`・`fade,400,swing,300`・`none`。横書きと縦書き。字の大きさ 20。
- 時刻: 現れる時刻、期限の 1/8 ごと、期限の 100ns 前、期限ちょうど。
- 比べる物: 字ごとの不透明度・ずれ・傾き・中心と、途中の字が在るかどうか（期限の 100ns 前は在り、期限ちょうどは無い）。
- **期待する値は、式ではなく、作り替えの前のコードを走らせて採った数を定数で書く。** 不透明度と `hop` のずれと中心は、ビットまで比べる。`swing` の傾きは差が 1e-5 度以内で比べる。正弦は C の実行環境の関数で、Windows の版で最後の桁が変わりうるためである。
- 作り替えの間、この表の数を直さない。直さないと通らないときは、作り替えの側が違っている。

画素とフレームは、今の `reveal_fade_*`・`reveal_motion_*`・`frame_text_fade_wake_tests.rs` が、期待する値を変えずに通ることで見る。

## 上流への頼み（`keyframe-definition`）

上流は着地した（12-31）。次の 2 つの頼みは採られていないが、どちらも無くてもこの spec は作れる。

| 頼み | 理由 | そのまま着地したとき、この spec がすること |
|---|---|---|
| `KeyframeIssue::message_in` の頭の `shell:` を、呼び手が渡せるようにする | バルーンの記録に `shell:` と出て、作者が別のファイルを探す | `load_balloon_keyframes` が、文の頭の `shell: ` を `balloon: ` に替えて出す |
| `KeyframeOrigin::Shell` を、作者の定義を指す名前（`Authored` など）にする | バルーンの表の定義も `Shell` になる | `origin` を `Builtin` かどうかだけで見る。名前が替わっても、この spec のコードは変わらない |

要る物（上流の設計に在る）: `KeyframeTable::{read, get, expand}`・`Default` の表・`KeyframeDef` の欄・`lex_with_lines`・ブレスの転記・`ShellTarget::keyframes()`。`lex_with_lines` か転記の形が違えば、直すのは `keyframe_split.rs` だけである。

## Windows と SSP でしか分からない値

どれも測っていない。仮の答えで作り、外れたら右の所だけを直す。

| 分からないこと | 仮の答え | 外れたら直す所 | いつ測る |
|---|---|---|---|
| SSP が、ブレスを書いた `descript.txt` をどう読むか | ブレスを捨て、前後のキーは普通に読む | `load_balloon_keyframes` が読むファイル（`keyframes.txt` へ） | **最初のタスク** |
| 固定する今の値 | 今のコードから採る | なし（採った値が期待） | 2 番目のタスク |
| 倍率つきの字の画素（色つきの字・区切りをまたぐ字を含む） | 傾きと同じ道で正しく出る | `posed` と `place` | 倍率を足すタスク |
| 倍率 0 と、とても大きいずれ・倍率 | 0 は描かない。大きい値は面の端で切れる | `place` の飛ばす条件・`reach` | 同上 |
| 拡大のぼやけが目に付くか | 線形で足りる | `posed` の補間の種類 | 開発者の実機のタスク（目で見る） |
| 1 フレームの時間 | 傾きと同じで、予算に収まる | `posed`・`place`。収まるまで完了としない | 通しで動いた後 |
| 正弦の最後の桁の揺れ | 1e-5 度に収まる | 固定のテストの許す差 | 2 番目のタスク |

SSP の測りで見ること: ブレスの前と後ろのキー・中の行と同じ名前のキー・`text_reveal` に名前を書いた行・面ごとの上書き・エラーの窓と記録。結果は `doc/compat-architecture.md` §8 に載せる（10.4）。

## Error Handling

- どの間違いも台詞を止めず、時刻も変えない（7.5）。読み手はパニックしない。
- 記録を出す所は 3 つだけ: バルーンの読み込み（`load_balloon_keyframes`）・名前を引いたとき（`MotionBook`）・並びが読めないとき（今の 2 か所）。シェルの定義の記録は上流が出し、この spec は出し直さない。
- 0 でない始まり・0 でない終わり・`forwards`・`both` は記録しない（6.4・6.5・6.8）。

| 起きたこと | 字の扱い | 記録 |
|---|---|---|
| 名前が無い・使えない定義 | フェードだけ | （場所・名前・理由）で 1 回 |
| 合成の中の 1 つが字に使えない | 残りを動かす | その定義の名前で 1 回 |
| 期限が 0 以下 | 動かさない | 無し |
| 有限でない姿 | 動かさない | 今の `debug!` |
| 閉じていないブレス | 中の行をキーとして読む | 読み込みごとに 1 件 |

## Testing Strategy

時刻のテストは、時刻を外から与え、画面も乱数も使わない。画素のテストは Windows と実 GPU が要る。

**単体**
- `keyframe_track_tests`: 今の `DolaRuntime` と同じ頼みで刻み、値・当て具合・終わりが等しい（遅れの正と負・長さ 0・倍率・間・`fill-mode`・`default` の点・組の値・無限）。範囲の間は 1 回なら受け、2 回以上は `RandomIterationDelay`。`sample` が確保しない。
- `stack_tests`: 重ね方の表の 3 行を、当て具合 0・0.5・1・1.2 で確かめる。始まりが `default` の `replace` が、前の答えから動き出す（5.10・5.11）。
- `keyframe_split_tests`: 同じ文字の `surfaces.txt` を読んだときと、ブレスの転記（見出し・行・行の番号）が同じになる。前後と見出しの間のキーが残る。閉じていない 2 つの形。ブレスの中の `font.height` が残りに無い。`{` の無い本文は借用のまま（1.3・3.1〜3.4・3.6）。
- `reveal_fade_tests`: 2 の 8・10〜12 と 7 の 3 の並びを表で確かめる。`fade,150,2段跳ね`・`fade,150ms`・`fade,2段跳ね`・`ぽよん,hop`・`none,ぽよん`。
- `reveal_keyframe_tests`: 受ける `target` と受けない `target`、`em` と `px` の混ざった点、`%` と `em` が等しいこと、`alpha` の行き過ぎ、10 秒ちょうどと 100ns 越え、`delay`・`rate` の在る定義の長さの上書き、合成の長さ違い、`fill-mode` 4 種、長さ 0（`delay,200ms` と `backwards` の在る定義と、それを含む合成でも動かない）と全体より長い負の `delay`（2 の 4〜6・5 の 1〜4・9〜11・6 の 2〜13）。
- `reveal_lookup_tests`: 探す順の全部の枝（キーと台本 × バルーンと箱 × 在る・無い・使えない・`hop`）、同じ指示が場所ごとに違う定義になること、表の入れ替えで引き直すこと、記録が組ごとに 1 件で、静かに引いた分が後で 1 件だけ出ること、覚えが当たれば確保しないこと（4 の 1〜8・7 の 1・2・4）。

**文字の層（`actor_reveal_keyframe_tests`）**
- 要件の「Introduction」の例のバルーンで、台本から `\![text,reveal,ぽよん]` までの姿・濃さ・期限が決めた数になる。フェードと `alpha` の積。縦書きで軸が替わらない。
- 期限の前は止まらず、期限で落ち着く。進める働き・`\_q`・押せる範囲・見えている字の数・追記・`\s` での移し替え（7.5・8 の 2〜4・9 の 3・4）。
- `text_scroll_out,ぽよん` が読めない値になる（8.5）。余白は、使える名前で付き、見つからない名前で付かない（8.1）。
- 倍率だけが違う 2 つの `LineFade` が等しくなく、`same_pictures` は真（`viewbox_fade_tests.rs` に足す）。

**実行系**
- `balloon_keyframes_tests`: 同じ文字の `surfaces.txt` の転記から作った表と等しい（3.1・3.2）。記録の欄・件数。面ごとのファイルのブレスが定義にならない（3.5・3.7・3.8）。
- `switch_keyframe_tests`: 装着・バルーンの切り替え・シェルの切り替え・面の切り替えで、文字の層の表が正しい物になる。面の切り替えでは記録が増えない（4.8・7.4）。
- 名前・DPI・説明書の読み手が、ブレスの中の `name`・`dpi`・`readme` を読まない（3.3。`catalog`・`source`・`readme_load` の今のテストのファイルに足す）。
- 6 つの読み手のそれぞれで、ブレスの無い `descript.txt`（ほかの見出しのブレスだけが在る物を含む）の読みと記録が、この spec の前と同じになる（1.3）。

**画素（`reveal_keyframe_pixels_test`）**
- 倍率 2・0.5・−1・0 と `alpha` の字の途中の画素、倍率 → 回転 → 位置の順、画像の範囲で切れること（5 の 6〜8・8.1）。
- 落ち着いた行が、動きなしとバイトで等しい。途中の字と重ならない所が変わらない（9 の 1・2）。
- 押し出された行と、次の台詞の行に、倍率つきの姿が残る・残らない（8 の 6・7）。
- `1e6em` のずれと 1,000 倍の倍率で、描画が失敗しない。

## 文書に書くこと

| 文書 | 書くこと | 要件 |
|---|---|---|
| `doc/keyframe-grammar.md` 2 章・5 章・7 章 | 字への当て方（キー・台本・長さの上書き・フェードとの並び）、字に当てられる値、`em` と `%` が字の大きさであること、`descript.txt` の定義と閉じていないブレス、探す順、字に使えない定義（`target`・`infinite`・範囲の間・10 秒） | 10.1 |
| 同じ | 字の `hop`・`swing` は文法の値と違うこと。`delay,100ms`・`rate,50%` の在る定義に長さ 200 を書くと、終わりが 100＋200÷0.5＝500ms になる例 | 10.2 |
| `doc/compat-architecture.md` §8 | `text_reveal` の行の綴りと、切り替えの後に落ち着いた字がもう一度動きうる限界 | 10.3 |
| 同じ（新しい行） | SSP の測りの結果 | 10.4 |
| `book/src/authors.md` | バルーンに「ぽよん」を定義して字に当てる例。`book/AUTHORING.md` の決まりと版の印に従う | 10.5 |

## Performance & Scalability

- 作者の動きが無いフレームで増える手間は、動きの在る字ごとの表の引き 1 回だけ。今の確保のテスト（`actor_present_alloc_tests.rs`）を通す。
- 作者の動きの字は、フレームごとに定義の数だけ `sample` と `stack` を計算する。絵は焼き直さない。
- 予算は、`text-reveal-dance` の要件 14 の 1〜3 と同じ条件・release・CPU 時間の最大で判定し、排他テストの机と単独の机の両方を持って測る。動きは、`translate-y`・`rotate`・`scaling`・`alpha` を合わせた 300ms の合成を使い、動きなし・`hop`・`swing` と同じ走りに並べる。結果は `research.md` に残す。前の測りは使い捨てのテストだったので、作り直す。

## 実装の順と、ほかの spec との重なり

実装は上流の着地の後に始める。タスクの数は `tasks.md` が持つ。

1. SSP の測り（1）
2. 今の値の固定（1）
3. dola の `KeyframeTrack` と突き合わせ（2）、`stack`（1）
4. ブレスの分け方と 6 つの読み手（2）、表の読み込みと記録（1）、受け渡し（2）
5. 指定の読みと型の直し（1）、`AuthorMotion`（2）、`MotionBook`（1）、途中の字・余白への結線（2）
6. 倍率の置き方（1）、画素のテスト（1）、通しのテスト（1）、予算の測り（1）
7. 文書と見本（2）

| spec（どれもタスク承認済み・未着手） | 重なる所 | 順 |
|---|---|---|
| `keyframe-definition` | 型と字句 | **先に着地が要る** |
| `text-combine-upright` | `reveal_fade.rs`（`TEXT_COMMAND` の移動）・`state_reveal_fade.rs`（`fade_window` が見える字の数を読む）・`viewbox_draw_pose.rs`・`lookahead.rs` | 働きの依存は無い。並べて進めず、後の方が合わせる |
| `balloon-font-file` | `actor.rs`・`actor_decoration.rs`・`assets.rs` | 同じ。`attach.rs`・`switch.rs` は、この spec が触らない |
| `choice-marker-styling` | `actor_decoration.rs`（`resolve_with_background` の引数） | 同じ。この spec は、その関数の 1 行しか使わない |
| `balloon-image-layer` | `state_reveal_fade.rs` の `finish_fades`・`lookahead.rs`・`actor.rs` | 同じ。座標の画像の現れ方が `RevealMode` を持つ設計なので、後の方が、画像に作者の動きを付けない（フェードだけを使う）ことを確かめる |
| `config-parse-diagnostics` | `read_descript_layer` の周り・`catalog.rs`・`source.rs` の `descript.txt` の読み | どちらの順でもよい。同 spec が先なら、本文を表にする口（同 spec の `descript/table.rs`）に `split_keyframes` を通す。後なら、同 spec が新しい読み手に同じ呼び出しを移す。通さないと、中の行が「知らないキー」の記録に出る |

`actor.rs` は 952 行で、上の spec も欄を足す。この spec が足すのは欄 1 つと初期化だけにし、関数は置かない。着手の時に行数を数え直す。

## 決めたこと（設計の話し合い・2026-12-30）

1. **`both` の、回と回の間の値**: 文法の表どおり 100% の値にする。シェルの絵と同じ読み方になり、`both` を読み替える処理も要らない。
2. **ブレスの行を除く読み手**: 6 つの全部とする。除かない読み手が在ると、ブレスの中の書き間違いでバルーンの名前などが変わりうる。ブレスの無いファイルの読みが 6 つとも変わらないことを、テストで固定する。
3. **拡大した字のぼやけ**: 線形の補間のまま作り、開発者が実機で見て確かめる。目に付くときは、`posed` の補間の種類（3 次など。束縛に定数を足す）だけを替える。大きさごとに焼き直す形は、描画時間の予算に響くので採らない。

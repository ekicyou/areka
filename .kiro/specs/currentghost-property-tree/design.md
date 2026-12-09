# Design Document: currentghost-property-tree

> 実物の確認は **2026-12-09・本ブランチ**（main `b0c2b6df6` の上の `44bc27081`）。コードは定義の名前とファイルで指す（行番号は使わない）。
> 背景の調べと比べた案は `research.md`（12 節が設計の段の追記）。本書だけで決めと契約が読めるように、結論はここに書き直してある。
> 設計の段で答えを出せなかった点は、設計ディスカッション（2026-12-10）で決めた。決めは末尾の「設計ディスカッションの決め」に集めた。

## Overview

**Purpose**: ゴーストの台本と MCP の `get_property` が、`currentghost.balloon.scope(ID).*` の 15 項目・`currentghost.balloon.count`・`currentghost.balloon.汎用プロパティ名` の計 17 項目を、今のゴーストとバルーンの状態から導いた値で読めるようにする。

**Users**: 台本の作者（字数の計算・縦書きの判定・面に合わせた組み方）と、MCP で状態を確かめる開発者・自動試験の道具。

**Impact**: 値の置き場（sylphya）と読む道は変えない。足すのは ⑴ バルーンの読み込みの時に面ごとに 1 回数える事実、⑵ `areka-runtime` が持つ 1 つの表（スコープ → 面ごとの値と、台本の順の今の面）、⑶ 台本のスレッドで `\b[ID]` の合図を見てその表の今の面を書く受け口、⑷ `areka-session` の読み手（`register_pull`）である。

### Goals

- 17 項目を、正典の名前と 2.8.83 の意味で、既存の読む道のすべてから同じ値で返す。
- 同じ台本の中で `\b[ID]` の直後に読んだ値を、表示のフレームを待たずに新しい面の値にする（待ちも、1 フレーム遅らせる回り道も作らない）。
- 値の無い場面は値なしのまま返す（推し量って作らない）。
- C39 の並走の約束を守る（emo-text の actor 系のファイルに触らない・`areka-session` に依存を足さない・`Cargo.toml`／`Cargo.lock` に触らない）。

### Non-Goals

- `rect`・`scaling`・`currentmonitor.dpi`（着地済み・答えを変えない）。
- `currentghost.balloon.mousecursor.*`・`currentghost.scope(ID).*` ほか `currentghost-property-others` の分、`currentmonitor` の残り、`seriko.zorder`。
- プロパティへの書き込みの効果。読む道そのもの（MCP・`\![get,property]`・SHIORI の `GetProperty`）。
- 面ごとに違う書字方向で表示の向きが会話中に変わること自体の良し悪し（事実の登記だけを行う）。
- 表示の側の面の切り替えの道（seriko → 表示の指令 → UI の drain → `select_balloon_face`）の作り直し。
- 無効表示の色の混色に使う背景色（`BalloonScopeAssets::background_color`＝面 0 の原点の画素）の決め方の変更。
- シェルの絵の中の箱（`balloon.名前` ブレス・`\b[名前]`）。

## Boundary Commitments

### This Spec Owns

- 17 項目の値の導出規則（書ける範囲・`.initial`・`lines`・`char_width`・`background.color`・`vertical`・`num`・`count`・`x`／`y`・`balloon.count`・汎用プロパティ名 6 つ）と、その文字への直し方。
- **台本の順の今の面**（スコープごと）: プロパティの読みが見る面の番号。持ち主は `areka-runtime` の `BalloonPropsTable`。
- 面ごとの値の表（スコープ → 面 ID → 値の束）と、今のバルーンの名前の値。持ち主は同じ `BalloonPropsTable`。
- バルーンの読み込みで面ごとに数える事実（面の原寸・透けていない画素で最も多い色・面の画像の数）。
- 17 項目の読み手の登録（`areka-session`）。
- 網羅台帳の 17 行と持ち主の付け替え、`doc/COMPAT_ARCHITECTURE.md` 8 節の該当行。

### Out of Boundary

- **表示の今の面**（`RuntimeWiring::balloon_faces`・書き手は `select_balloon_face` だけ）。本 spec は読まず、書き手も変えない。ただしバルーンの切り替えの後始末（`finish_balloon`）でだけ、書き手へ渡す面の番号を、古い `balloon_faces` の値から表が選んだ面へ替える（8.9・絵と定義とプロパティを同じ面に揃える）。
- seriko の面の状態（`ScopeStates`）と、`\b[ID]` の鍵の読み方そのもの（`resolve_balloon_key`。本 spec は公開して使うだけで、規則は変えない）。
- 書字方向の決め方（`WritingDirectionDecision`）・書ける範囲の解決（`TextRegion::resolve`）・フォントの解決（`ResolvedFont`）・行送りの式（`TextLayerConfig::line_pitch`）。本 spec は呼ぶだけ。
- 文字の層の actor（`actor.rs`・`actor_box.rs`・`actor_present.rs` ほか text-reveal-fade の持ち場）。
- sylphya の口（`register_pull`・`register_fast`・鍵の表）。本 spec は `register_pull` を使うだけで、`keytable.rs` に行を足さない。

### Allowed Dependencies

- `areka-runtime` → `areka-emo-text`（`ResolvedBalloonText::resolve`・`WritingDirectionDecision`・`TextLayerConfig`・`draw::DWriteMetrics`・`layout::GlyphMetrics`。どれも今ある公開の口）・`areka-emo-compose`（`Composer::plan`）・`areka-emo-atlas`（頁のバイト）・`areka-emo-present`（`ResolvedFace`・`ScopeBalloonDefinitions`）・`areka-seriko`（`resolve_balloon_key`）・`areka-ghost`（`catalog` の descript の読み）。すべて今ある依存の辺。
- `areka-session` → `areka-runtime`・`areka-sylphya`（今ある辺）。**`areka-emo-text` を通常の依存に足さない。**
- `Cargo.toml`・`Cargo.lock` はどれも変えない。新しいクレートも外のクレートも使わない。
- 読み手（`PullSource`）の中では、鍵を短く持つ読み取りと OS への 1 回の読み（`x`・`y`）だけを行う。UI スレッド・seriko・番人への問い合わせを足さない。

### Revalidation Triggers

- `select_balloon_face` の契機（装着・面の切り替え・バルーンの切り替え）が増える、または面の番号の決め方が変わる。
- `\b[ID]` の鍵の読み方（`resolve_balloon_key`）や、表示が面を受け入れる条件（表示の層に在る面だけ出す）が変わる。
- `TextRegion`・`WritingMode`・`TextLayerConfig::line_pitch`・あふれの判定（`LayoutEngine::visible_window_scaled`）の式、または表示のスクロールの起点（`LayoutEngine::block_origin`）が変わる。`lines` の檻（表示の側の数との突き合わせ）が赤になる。
- 受け口の並び（`runtime_sinks`）から `BalloonFaceCueSink` が外れる、または合図の配り方（1 つの合図を全部の受け口へ配り終えてから次の合図へ進む）が変わる。
- `BalloonScopeAssets`・`SwapFinish::Balloon` の形が変わる（面の事実の運び道）。
- `currentghost-property-others` が `currentghost.balloon.*` の形へ読み手を登録する（形の重なりの確かめ）。

## Architecture

### Existing Architecture Analysis

- **読む道**: MCP の `get_property` も `\![get,property]`（`PropGetCueSink`）も `SylphyaReader::resolve_dotted_str` を通る。`currentghost.*` は鍵の表で根の行（メモリーの住み場所・名前での書きは断る）に当たり、番人に値が無ければ登録された読み手（`PullSource`）へ届く。名前の大小は `parse_dotted` が畳み、`scope(00)` は数だけの選択子なので `ByIndex(0)` になる。SHIORI の `GetProperty`（`host_request_sink.rs`）と台本の中の `%property[…]` も同じ読み口を通るので、同じ時点なら同じ値になる。ただし `%property[…]` は台本を流す前にまとめて値へ置き換わる（`fill_property_vars`・`areka-ghost/src/sylphya_wiring.rs`）ので、同じ台本の中の `\b[ID]` より前の値を見る（読む道の側の今の作りで、本 spec は変えない・8 節に登記する）。
- **前例**: `rect` は `register_pull`＋窓の印の表（`ScopeWindowTable`）＋OS への 1 回の読み。`scaling` は `register_fast`＋毎フレームの相が書く `ScopeScaleCells`。
- **面の切り替えの今の道**: 台本のスレッドが合図 `BalloonSurface{key}` を全部の受け口へ配る → seriko の受け口が inbox へ積む → seriko のスレッドが状態を替えて表示の指令を出す → UI の drain → `after_drain` → `select_balloon_face`。`\![get,property]` は台本のスレッドで合図が流れた時に読む。**UI が書く「今の面の値」を読む形では、同じ台本の直後の読みは必ず古い面を見る。**
- **合図の配り方**: `CuePlayer::step` は届いた合図 1 つを、登録順に全部の受け口へ同期で配ってから次へ進む（台本のスレッド 1 本）。したがって `\b[2]` の合図を見た受け口の書きは、次の合図（`\![get,property]`）の読みより必ず前に終わっている。
- **面が在るかの判定**: 表示の層は在る面だけを出し、無い面の指令は表示を変えない（`current_surface_id` は前のまま）。seriko の状態は頼まれた番号を覚え、バルーンの差し替えの後に出し直す。スコープの装着の前に届いた指令は控えられ、装着の後に当たる。
- **値の元**: 書ける範囲・書き始めの点・フォント・書字方向は、面の定義（`ScopeBalloonDefinitions::for_face(face).model`）と面の原寸から、文字の層と同じ一点の解決口 `ResolvedBalloonText::resolve(model, image_size)` で純粋に解ける。面の原寸は表示の層が合成の計画の外形（`Composer::plan` の `extent`）から取る。

### Architecture Pattern & Boundary Map

**選んだ形**: 「**面ごとの値を先に全部作っておき、今の面は小さな番号 1 つとして、決まる最も早い所（台本のスレッド）で書く**」。UI が「今の面の値」を書く形（1 フレーム遅れる）をやめ、状態を 2 つに割る。

| 状態 | 中身 | 書き手とスレッド | 書く時 |
|---|---|---|---|
| 面ごとの値の表 | スコープ → 面 ID → `FaceProps`、面の画像の数 | UI スレッド（`install_scope_props`） | 装着・バルーンの切り替えの後始末・読み直し |
| 台本の順の今の面 | スコープ → 頼まれた面（`requested`）と採った面（`selected`） | 台本のスレッド（`BalloonFaceCueSink`）。表の入れ替えの時だけ UI スレッドが決まりに従って選び直す | `\b[ID]` の合図が流れた時 |
| 今のバルーンの名前の値 | `name`・`path`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl` | UI スレッド（同上） | 同上 |

3 つとも `BalloonPropsTable`（`Arc<RwLock<…>>`・1 つの鍵）の中に置く。読み手はどのスレッドからでも、鍵を短く持って読む。

```mermaid
graph TB
    subgraph LoadTime
        Build[build_balloon_scopes]
        Facts[BalloonFaceFacts]
        Names[balloon_descript_names]
    end
    subgraph UiThread
        Attach[attach_scope]
        Finish[finish_balloon]
        Remove[remove_scope]
        Install[install_scope_props]
    end
    subgraph TalkThread
        Player[CuePlayer]
        FaceSink[BalloonFaceCueSink]
        PropGet[PropGetCueSink]
    end
    subgraph SharedTable
        Table[BalloonPropsTable]
    end
    subgraph Session
        Reader[SylphyaReader]
        PropSrc[BalloonPropSource]
        RectSrc[ScopeRectSource]
    end
    Build --> Facts
    Build --> Names
    Facts --> Attach
    Facts --> Finish
    Attach --> Install
    Finish --> Install
    Install --> Table
    Remove --> Table
    Player --> FaceSink
    Player --> PropGet
    FaceSink --> Table
    PropGet --> Reader
    Reader --> PropSrc
    Reader --> RectSrc
    PropSrc --> Table
```

**Architecture Integration**:

- **二本立ての面の番号を明示する**: 「表示の今の面」（`balloon_faces`・UI）と「台本の順の今の面」（本 spec・台本のスレッド）は別の事実である。プロパティは台本の順で定義する（8.2）。どちらも同じ合図の列から同じ受け入れの条件（そのスコープの今のバルーンに在る面だけ）で進むので、合図が UI まで流れ切った時点で一致する。
- **依存の向き**: `areka-ghost`（descript の読み）・`areka-seriko`（鍵の読み）・`areka-emo-*`（純粋な解決と測り） → `areka-runtime`（事実・表・受け口・書き手） → `areka-session`（読み手の登録） → `areka`（MCP の試験）。逆向きの参照は作らない。
- **守る既存の形**: `select_balloon_face` が今の定義の唯一の書き手であること・`PullSource` の「待たない」約束・読み手を `rewire_runtime_consumers` で実行系ごとに登録し直すこと・表を `RuntimeWiring` が持ち SHIORI だけの読み直しで引き継ぐこと（`scope_scale_table` と同じ）。
- **新しい部品の理由**: 面の事実（読み込みでしか数えられない）・表（スレッドをまたぐ）・受け口（台本のスレッドでしか 0 フレームにならない）・読み手（口の約束）。どれも 1 つ欠けると要件が落ちる。

**採らなかった形**（詳しくは `research.md` 12 節）:

| 形 | 採らない理由 |
|---|---|
| UI の `select_balloon_face` が「今の面の値」を表へ書く（`scaling` と同じ形） | `\b[ID]` が UI に着くのは次のフレーム。同じ台本の直後の読みが古い面を見る（8.2 を満たせない） |
| 読みの前に seriko や UI の処理の終わりを待つ | 読みがほかのスレッドを待つ（8.6 と `PullSource` の約束に反する） |
| 読みを 1 フレーム遅らせる・`\b` の後に待ちを挟む | 回り道。状態の持ち方で 0 フレームに解ける |
| seriko の受け口（`SerikoSink`）が面の番号を持つ | 面の番号（seriko）と面ごとの値（`areka-runtime`）が 2 つの表に割れ、鍵も 2 つになる。`actor.rs` は 948 行で上限に近い |
| 速い住み場所（`register_fast`） | 下の「口の選び」のとおり |

### 口の選び（項目ごと）

| 項目 | 口 | 値の元 | 理由 |
|---|---|---|---|
| `x`・`y` | `register_pull` | 窓の印の表＋OS への 1 回の読み（`rect` と同じ読み取り） | OS の値は変わった時点が分からない。`rect` の 1・2 番目の数と同じ読みで揃える（3.3） |
| `balloon.count` | `register_pull` | 窓の印の表 | 表は窓の一式の変わり目で組み直る |
| 面に依る 13 項目 | `register_pull` | `BalloonPropsTable` | 変わる時点が分かる値（装着・切り替え・合図）を、その時に表へ押す。読みは表を引くだけ |
| 汎用プロパティ名 6 つ | `register_pull` | `BalloonPropsTable` の名前の値 | 同上 |

速い住み場所（`register_fast`）は使わない。理由: ⑴ `FastTable` は鍵 → 64 ビットの値 1 つで、面の番号と面ごとの値を「同じ時点の組」として読めない、⑵ 層の付け替えで `clear` が呼ばれ、毎フレーム書き直す書き手が居ない本 spec の値は消えたまま戻らない、⑶ 鍵の表（`keytable.rs`）に 19 行を足すことになる、⑷ 毎フレーム読まれる値ではない。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 値の置き場 | `areka-sylphya` の `SylphyaReader::register_pull`（今のまま） | 17 項目の読み手の登録先 | `keytable.rs` は変えない |
| 表 | `std::sync::{Arc, RwLock}`＋`BTreeMap` | `BalloonPropsTable` | 前例 `ScopeWindowTable` と同じ道具 |
| 純粋な解決 | `areka-emo-text` の公開の口（今のまま） | 書ける範囲・書字方向・フォント・行送り | emo-text の変更はコメント 1 か所だけ |
| フォントの測り | `areka_emo_text::draw::DWriteMetrics::new`（今ある公開の口） | `char_width` | UI スレッド専有。`DWriteMetrics::new` が要る IID のために `areka-runtime` の束縛へメソッド無しの `IDWriteFactory2::{}` を 1 行足す（`ID2D1Device::{}` と同じ形） |
| 画像の解析 | `areka-emo-atlas` の頁のバイト（CPU 側に在る） | `background.color` | 読み込みの時に 1 回 |

新しい依存は無い。

## File Structure Plan

### Directory Structure

```
crates/
├── areka-ghost/src/
│   └── catalog.rs                         # 変更: バルーンの descript の 5 つの名前を 1 回で読む関数
├── areka-seriko/src/
│   ├── resolve.rs                         # 変更: resolve_balloon_key と BalloonResolve を pub に
│   └── lib.rs                             # 変更: 上の 2 つの再輸出
├── areka-emo-text/src/
│   └── writing.rs                         # 変更: コメントだけ（TODO を外す・「消費者が居ない」の文を直す）
├── areka-sylphya/src/vocab/
│   └── dotted.rs                          # 変更: DOTTED_ROOTS の文書のコメントだけ
├── areka-runtime/src/
│   ├── balloon_face_facts.rs              # 新規: 読み込みで面ごとに数える事実（原寸・最も多い色・画像の数）
│   ├── balloon_props.rs                   # 新規: BalloonPropsTable（表・台本の順の今の面・名前の値・文字への直し）
│   ├── balloon_props_derive.rs            # 新規: 面の定義と事実から FaceProps を導く純粋関数（lines・char_width の式）
│   ├── balloon_face_cue.rs                # 新規: 台本のスレッドの受け口 BalloonFaceCueSink
│   ├── assets.rs                          # 変更: BalloonScopeAssets に props の欄・build_balloon_scopes で事実と名前を数える
│   ├── skin_switch.rs                     # 変更: SwapFinish::Balloon の scope の組に props を足す
│   ├── lib.rs                             # 変更: mod の宣言・CueSinkSources に表の欄・TextLayerConfig を 1 か所で作る
│   ├── frame.rs                           # 変更: mod の宣言
│   └── frame/
│       ├── balloon_props_install.rs       # 新規: UI スレッドの書き手 install_scope_props（測りと表の入れ替え）
│       ├── wiring.rs                      # 変更: RuntimeWiring に表と行送りの設定値の欄・取り出し口 property_tables
│       ├── attach.rs                      # 変更: 装着で install_scope_props を呼ぶ
│       ├── switch.rs                      # 変更: split が props を運ぶ・finish_balloon で install_scope_props を呼ぶ
│       └── scope_add.rs                   # 変更: remove_scope と fail_scope で表から忘れる
├── areka-session/src/
│   ├── ghost_session_balloon_props.rs     # 新規: 面に依る 13 項目と汎用プロパティ名 6 つの読み手・登録
│   ├── ghost_session_scope_rect.rs        # 変更: x・y の腕と balloon.count の読み手
│   ├── ghost_session_runtime.rs           # 変更: rewire_runtime_consumers が表の束を受けて登録する
│   ├── ghost_session.rs                   # 変更: mod の宣言・起動で表の束を渡す
│   └── runtime_boot.rs                    # 変更: runtime_sinks の末尾へ BalloonFaceCueSink を足す
└── areka/src/mcp/
    └── get_property_tests.rs              # 変更: mod balloon_props（MCP と台本の道の一致・同じ台本の中の新しさ）
doc/
├── COMPAT_ARCHITECTURE.md                 # 変更: 8 節の該当行
└── ukadoc-coverage/ledger/property.toml   # 変更: 17 行の状態と証拠・42 行の持ち主
.kiro/specs/currentghost-property-others/brief.md   # 変更: 行の数の書き方
```

- **1,000 行の目安**: 変える既存のファイルの今の行数は `frame/switch.rs` 873・`lib.rs`（areka-runtime）759・`assets.rs` 674・`frame/scope_add.rs` 618・`frame/attach.rs` 564・`catalog.rs` 538・`frame/wiring.rs` 399・`ghost_session_scope_rect.rs` 294。足すのはどれも呼び出しと欄で 10〜60 行の見込み。導出・表・受け口・書き手の本体は新しいファイルに置く。試験の支えの追随で上限に近いのは `crates/areka-runtime/src/frame_test_support.rs`（956）と `crates/areka/src/runtime_tests/frame/switch_tests.rs`（926）で、どちらも欄 1 つぶんの追随だけにする（試験を足すなら兄弟のファイル）。`frame/switch.rs` が 950 行を超えそうなら、足す分を `frame/balloon_props_install.rs` の側へ寄せる。
- **型の置き場**: `BalloonNames`・`FaceProps`・`BalloonQuantity`・`BalloonNameKey`・`FaceRequest` は `balloon_props.rs`、`FaceFact`・`BalloonFaceFacts`・`BalloonPropsSource` は `balloon_face_facts.rs`、`PropertyTables`（`{ scope_scale, balloon_props }`）は `frame/wiring.rs`、`RectPart`・`BalloonCountSource` は `ghost_session_scope_rect.rs`、`BalloonDescriptNames` は `catalog.rs`。

兄弟のテストファイル（新規）: `balloon_face_facts_tests.rs`・`balloon_props_tests.rs`・`balloon_props_derive_tests.rs`・`balloon_props_lines_tests.rs`（表示の側の数との突き合わせ）・`balloon_face_cue_tests.rs`・`frame/balloon_props_install_tests.rs`（以上 `areka-runtime`）、`ghost_session_balloon_props_tests.rs`（`areka-session`）。既存の兄弟のテストへの追記: `ghost_session_scope_rect_tests.rs`・`runtime_boot_tests.rs`（並びの確かめ）・`catalog` の兄弟のテスト・`resolve` のテストはそのまま。

### 触るファイルの全部と C39 の照らし合わせ

凡例: 「②の一覧」＝roadmap の C39 の行が本 spec に挙げたファイル。「重なり」＝ほかの 5 本（① text-reveal-fade ③ defaultx-canon ④ hdr-active-color-mode ⑤ idle-talk-growth ⑥ reactor-foundation）の一覧との重なり。

| # | ファイル | 新規／変更 | ②の一覧 | ほかの 5 本との重なり |
|---|---|---|---|---|
| 1 | `crates/areka-sylphya/src/vocab/dotted.rs` | 変更（コメント） | 中 | 無し |
| 2 | `crates/areka-session/src/ghost_session_runtime.rs` | 変更 | 中 | 無し |
| 3 | `crates/areka-session/src/ghost_session.rs` | 変更 | 中 | 無し |
| 4 | `crates/areka-session/src/ghost_session_scope_rect.rs`（＋兄弟のテスト） | 変更 | 中 | 無し |
| 5 | `crates/areka-session/src/ghost_session_balloon_props.rs`（＋兄弟のテスト） | 新規 | 中（「新しい読み手のファイル」） | 無し |
| 6 | `crates/areka/src/mcp/get_property_tests.rs` | 変更 | 中 | 無し |
| 7 | `crates/areka-session/src/runtime_boot.rs`・`runtime_boot_tests.rs` | 変更 | **外** | ①③④⑤は無し。⑥は `areka-session` に台詞を足すファイルを名指ししていない＝行の字面では重なりを否定しきれない（足すのは並びの末尾の 1 行だけ・決め 3） |
| 8 | `crates/areka-runtime/src/balloon_face_facts.rs`（＋テスト） | 新規 | **外** | 無し |
| 9 | `crates/areka-runtime/src/balloon_props.rs`（＋テスト 2 本） | 新規 | **外** | 無し |
| 10 | `crates/areka-runtime/src/balloon_props_derive.rs`（＋テスト） | 新規 | **外** | 無し |
| 11 | `crates/areka-runtime/src/balloon_face_cue.rs`（＋テスト） | 新規 | **外** | 無し |
| 12 | `crates/areka-runtime/src/frame/balloon_props_install.rs`（＋テスト） | 新規 | **外** | 無し |
| 13 | `crates/areka-runtime/src/assets.rs` | 変更 | **外** | 無し |
| 14 | `crates/areka-runtime/src/skin_switch.rs` | 変更 | **外** | 無し |
| 15 | `crates/areka-runtime/src/lib.rs` | 変更 | **外** | 無し（①の `lib.rs` は `areka-emo-text` のもの） |
| 16 | `crates/areka-runtime/src/frame.rs` | 変更（mod の宣言） | **外** | 無し |
| 17 | `crates/areka-runtime/src/frame/wiring.rs` | 変更 | **外** | 無し |
| 18 | `crates/areka-runtime/src/frame/attach.rs` | 変更 | **外** | 無し |
| 19 | `crates/areka-runtime/src/frame/switch.rs` | 変更 | **外** | 無し |
| 20 | `crates/areka-runtime/src/frame/scope_add.rs` | 変更 | **外** | 無し |
| 21 | `crates/areka-seriko/src/resolve.rs`・`lib.rs` | 変更（公開の範囲だけ） | **外** | 無し |
| 22 | `crates/areka-ghost/src/catalog.rs`（＋兄弟のテスト） | 変更 | **外** | 無し |
| 23 | `crates/areka-emo-text/src/writing.rs` | 変更（コメント） | **外** | 無し（①の一覧は `state.rs`・`actor*.rs`・`viewbox_*.rs`・`lib.rs` で `writing.rs` は無い。新しいソースファイルは足さない） |
| 24 | 試験の支えの追随（欄が増えた型を組む所）: `crates/areka-input/src/balloon_test_support.rs`・`crates/areka-runtime/src/frame_test_support.rs`・`crates/areka-runtime/src/skin_facts_copy_tests.rs`・`crates/areka-runtime/src/frame/scope_delta_tests.rs`・`crates/areka/src/runtime_tests/frame/{switch_tests,switch_finish_tests,switch_finish_face_tests}.rs` | 変更（欄 1 つを足すだけ） | **外** | 無し（⑤の一覧は `runtime_tests/` 直下の `alloc_talk_tests.rs`・`alloc_idle_tests.rs`・`spine.rs`＋新しい兄弟。`frame/` の 3 本は入らない） |
| 25 | `doc/COMPAT_ARCHITECTURE.md`（8 節の行）・`doc/ukadoc-coverage/ledger/property.toml`（本 spec の行と持ち主） | 変更 | 中（「8 節の追記と網羅台帳の別々の行」） | 行が別（約束どおり） |
| 26 | `.kiro/specs/currentghost-property-others/brief.md` | 変更 | **外** | 無し |

- **触らないと決めたファイル**: ②の一覧の `crates/areka-session/src/shell_balloon_switch.rs`・`lib.rs`（名前の値を `areka-runtime` の後始末で押すので要らない）。①の全部（`scale_text.rs`・`consumer_ledger.rs`・`areka-parsers` の `balloon/{model,parse}.rs` を含む。`consumer_ledger::test_support::carrier_cue` は呼ぶだけ）。③の `drain_resnap.rs`。⑤の `crates/areka/src/runtime_tests/spine.rs`（**`BootAssets` に欄を足すとこのファイルの組み立てが変わるので、`BootAssets` には欄を足さない**）。どの `Cargo.toml`・`Cargo.lock` も。
- ⑤は「直す所はヒープの記録の当たりで決まる」ので、後から本表のファイルを指す余地は残る（今は名指しが無い）。

## System Flows

### 同じ台本の中の `\b[ID]` と読み

```mermaid
sequenceDiagram
    participant Talk as TalkThread CuePlayer
    participant FaceSink as BalloonFaceCueSink
    participant Table as BalloonPropsTable
    participant Seriko as SerikoSink
    participant PropGet as PropGetCueSink
    participant Src as BalloonPropSource
    participant Ui as UiThread
    Talk->>Seriko: cue BalloonSurface key 2
    Talk->>FaceSink: cue BalloonSurface key 2
    FaceSink->>Table: note_requested scope 0 face 2
    Note over Table: selected becomes 2 when face 2 exists
    Talk->>PropGet: cue get property validwidth
    PropGet->>Src: read scope 0 validwidth
    Src->>Table: scope_text
    Table-->>PropGet: value of face 2
    Seriko-->>Ui: ShowBalloon later
    Ui-->>Ui: after_drain and select_balloon_face
```

**順の保証（8.2）**:

- **持ち主**: プロパティの読みが見る「今の面」は `BalloonPropsTable` の `selected`（スコープごと）。表示の今の面（`RuntimeWiring::balloon_faces`）は読まない。
- **書き手と時**: 台本のスレッドの `BalloonFaceCueSink::emit` が、`\b[ID]` の合図が流れたその場で書く。UI スレッドが書くのは表の入れ替え（装着・バルーンの切り替え）の時だけで、その時も「状態の移り」の決まりで選び直すだけ（表示の面を写さない＝後から来た古い表示の値で新しい台本の順の値を上書きしない）。
- **読み**: `PropGetCueSink::emit` は同じ台本のスレッドで、後の合図として呼ばれる。読み手は表を引くだけで、面ごとの値は装着の時に全部できている。
- 1 つ目の合図を全部の受け口へ配り終えてから 2 つ目の合図へ進むので、受け口の並びの中の位置は順の保証に関わらない（`BalloonFaceCueSink` は `runtime_sinks` の末尾に置く）。
- 読みは UI も seriko も待たない（8.6）。MCP など別のスレッドの読みも同じ表を見るので、同じ時点なら同じ値になる（1.2）。
- 表示は合図が UI まで流れた後に同じ面へ着く。その間、プロパティは表示より先に新しい面を答える（これが 8.2 の求める振る舞い）。

### 表の状態の移り

スコープごとに「頼まれた面 `requested`（無いこともある）」と、装着済みなら「面ごとの値 `faces` と採った面 `selected`」を持つ。**不変条件: `selected` は必ず `faces` の中に在る。**

| 契機 | スレッド | 移り |
|---|---|---|
| `\b[ID]` の合図（数の ID・`resolve_balloon_key` が `Show(id)`） | 台本 | `requested := id`。装着済みで `id` が `faces` に在れば `selected := id`。無ければ `selected` はそのまま |
| `\b[-1]`・名前の形・不正な数 | 台本 | 何も変えない（7.1 の「隠しても面の ID は変えない」） |
| 装着（起動・後から足したスコープ） | UI | `faces` を入れる。`selected :=`「`requested` → 0」のうち `faces` に在る最初のもの |
| バルーンの切り替え・読み直しの後始末 | UI | `faces` を新しいバルーンのものへ入れ替える。`selected :=`「`requested` → 前の `selected` → 0」のうち新しい `faces` に在る最初のもの。**`finish_balloon` はこの `selected` を `select_balloon_face` へ渡す**（表示の定義も同じ面になる） |
| スコープを外す・足すのに失敗 | UI | そのスコープの `requested` も `faces` も消す |
| ゴーストの切り替え・全部の読み直し | UI | `RuntimeWiring` ごと新しい表になる（前の表は読み手の登録の置き換えで読まれなくなる） |

- `requested` を装着の前から覚えるのは、表示の側が装着の前に届いた指令を控えて装着の後に当てるのに揃えるため（`\p[2]\b[1]` で足したスコープは、装着の後に面 1 で出る）。
- 入れ替えの時に `requested` をもう一度当てるのは、切り替えの途中に出た `\b[ID]`（古いバルーンに無く新しいバルーンに在る面）を、seriko が差し替えの後に出し直すのに揃えるため。
- **切り替えの後始末の面の揃え（8.9）**: seriko の出し直しは絵だけを頼まれた番号で出す（`Rebased` → `PresentCommand::ReplaceTarget { show }`）。今の `finish_balloon` は定義を古い `balloon_faces` の番号で選ぶので、「面 4 の無いバルーンで `\b[4]` → 面 4 の在るバルーンへ切り替え」で絵は面 4・定義は面 0 に割れる（drain は `ReplaceTarget` を `after_drain` へ渡さないので後から揃わない）。`finish_balloon` が表の選んだ面で定義を選べば、絵・定義・プロパティが同じ面になる。頼まれた面が新しいバルーンにも無いときに絵が出ない今の振る舞い（`apply_replace` の show の失敗）は本 spec の範囲の外（完了の時に起票する）。
- 面 0 は読み込みが必ず在ることを保証している（`resolve_balloon_faces` の面 0 必在）。`faces` が空の束は入れない（下の「Error Handling」）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 17 項目を今の状態から返す | 全部の読み手・`BalloonPropsTable` | `scope_text`・`name_text`・`ScopeRectSource::read` | — |
| 1.2 | どの道でも同じ値 | 読み手（`register_pull` の 1 本の口） | `SylphyaReader::resolve_dotted_str` | 同じ台本の中の流れ |
| 1.3 | 大小を区別しない | 既存の `parse_dotted` | `PullShape::parse` | — |
| 1.4 | 書き込みの扱いを変えない | 鍵の表（変えない） | — | — |
| 1.5 | 前ゼロも空白も無い 10 進 | `BalloonPropsTable` の文字への直し | `scope_text` | — |
| 1.6 | 外の名前の答えを変えない | 形を重ねない登録・`ScopeRectSource` の `Whole` の腕は今のまま | `wire` | — |
| 2.1, 2.2 | スコープの数え方・窓の無いスコープは値なし | `BalloonPropSource`・`ScopeRectSource` | `scope_selector` | — |
| 2.3, 2.4 | 負・数でない・空は値なし、前ゼロは外す | 既存の `scope_selector`・`parse_dotted` | — | — |
| 2.5 | 出ていなくても同じ値 | 表は可視を持たない | — | — |
| 2.6 | 元が決まっていなければ値なし | 表に行が無い・欄が `None` | `scope_text` | 表の状態の移り |
| 2.7 | 値なしの形は既存と同じ | `PullSource::read` が `None` | — | — |
| 3.1, 3.2, 3.3, 3.4 | `x`・`y` | `ScopeRectSource`（`RectPart`） | `read` | — |
| 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8 | 書ける範囲・`.initial`・`basepos` | `derive_face_props` | `FaceProps` | — |
| 4.9 | SSP の逆転を写さず登記 | `derive_face_props`・8 節 | — | — |
| 5.1, 5.2, 5.3, 5.4 | `lines`・`lines.initial` | `fit_count`・`derive_face_props` | — | — |
| 5.5 | `char_width` | `char_width_of`・`install_scope_props` の測り | `MeasureAdvance` | — |
| 6.1, 6.2, 6.3, 6.4 | `vertical` | `derive_face_props`（`WritingDirectionDecision::vertical_property_value` を呼ぶ） | — | — |
| 6.5 | 面の切り替えの後は新しい向き | 面ごとの値の表＋台本の順の今の面 | `note_requested` | 同じ台本の中の流れ |
| 6.6 | 8 節の「会話中の書字方向切替」の行 | 文書 | — | — |
| 7.1, 7.2 | `num` | `BalloonPropsTable`（`selected`） | `scope_text` | 表の状態の移り |
| 7.3 | `count` | `BalloonFaceFacts::image_count` | — | — |
| 7.4 | `background.color` | `collect_face_facts`（`dominant_opaque_color`） | — | — |
| 7.5 | `balloon.count` | `BalloonCountSource` | `read` | — |
| 7.6, 7.7, 7.8, 7.9 | 汎用プロパティ名 | `balloon_descript_names`・`BalloonNames`・`BalloonNameSource` | `name_text` | — |
| 8.1, 8.2 | 面の切り替えの後・直後の読み | `BalloonFaceCueSink`・表 | `note_requested` | 同じ台本の中の流れ |
| 8.3 | バルーンの切り替えの後 | `finish_balloon` → `install_scope_props` | `install` | 表の状態の移り |
| 8.4 | ゴーストの切り替えで混ぜない | `RuntimeWiring` ごと新しい表・読み手の登録の置き換え | `wire` | — |
| 8.5 | スコープの足し外し | `attach_scope`・`remove_scope`・`fail_scope` | `install`・`forget` | 表の状態の移り |
| 8.6 | 描画のスレッドを待たない | 読み手は表の読みだけ | `PullSource` | — |
| 8.7 | 拡大率だけ変わっても値を変えない | 値は画像の画素（`TextRegion`） | — | — |
| 8.8 | 起動の最初の台本から値が返る | `install_scope_props`（装着）・足りなければ `wire_runtime` の先入れ | `install` | — |
| 8.9 | 切り替えで絵・定義・プロパティを同じ面に | `finish_balloon` が表の選んだ面で `select_balloon_face` を呼ぶ | `install` の戻り | 表の状態の移り |
| 5.6 | `lines` の離れとインクの寄せの登記 | 文書（8 節） | — | — |
| 10.10, 10.11 | 起動の読み・切り替えの面の揃え・書き始めが端から離れた `lines` | Testing Strategy | — | — |
| 9.1, 9.2, 9.3 | 台帳の行と持ち主 | 文書（`property.toml`・others の brief） | — | — |
| 9.4, 9.7 | 8 節の書き直しと登記 | 文書 | — | — |
| 9.5 | 古い説明と TODO | `dotted.rs`・`writing.rs` のコメント | — | — |
| 9.6 | `GENERIC_PROP_NAMES` に足さない | 触らない | — | — |
| 10.1, 10.2, 10.3, 10.4, 10.5, 10.6, 10.7, 10.8, 10.9 | 決定論の確かめ | Testing Strategy | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| `balloon_descript_names` | areka-ghost／読み込み | バルーンの descript の 5 つの名前を 1 回で読む | 7.6, 7.8 | `read_descript`（P0） | Service |
| `BalloonFaceFacts`・`collect_face_facts` | areka-runtime／読み込み | 面ごとの原寸・最も多い色・画像の数 | 7.3, 7.4, 4.2 | `Composer::plan`（P0）・`AtlasTable`（P0） | Service |
| `derive_face_props`・`fit_count`・`char_width_of` | areka-runtime／純粋 | 面の定義と事実から値の束を導く | 4.1〜4.9, 5.1〜5.5, 6.1〜6.4 | `ResolvedBalloonText::resolve`（P0）・`WritingDirectionDecision`（P0）・`TextLayerConfig`（P0） | Service |
| `BalloonPropsTable` | areka-runtime／共有の状態 | 表・台本の順の今の面・名前の値・文字への直し | 1.5, 2.5, 2.6, 7.1, 7.2, 8.1〜8.5 | — | State |
| `install_scope_props` | areka-runtime／UI の相 | 測って導いて表へ入れる（唯一の UI の書き手） | 8.3, 8.5, 5.5 | `GraphicsCore::dwrite_factory`（P1）・`DWriteMetrics::new`（P1） | Service |
| `BalloonFaceCueSink` | areka-runtime／台本のスレッド | `\b[ID]` の合図で台本の順の今の面を書く | 8.1, 8.2, 6.5 | `resolve_balloon_key`（P0）・`classify_actor`（P0） | Event |
| `BalloonPropSource`・`BalloonNameSource` | areka-session／読み手 | 表を名前で読ませる | 1.1〜1.3, 2.1〜2.7, 7.6〜7.9 | `SylphyaReader::register_pull`（P0） | Service |
| `ScopeRectSource`（拡張）・`BalloonCountSource` | areka-session／読み手 | `x`・`y`・`balloon.count` | 3.1〜3.4, 7.5 | `ScopeWindowTable`（P0） | Service |

### 読み込み（areka-ghost・areka-runtime）

#### `balloon_descript_names`

| Field | Detail |
|-------|--------|
| Intent | バルーンのフォルダの `descript.txt` から `name`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl` を 1 回の読みで取る |
| Requirements | 7.6, 7.8 |

**Responsibilities & Constraints**

- `catalog.rs` の今ある読み（`read_descript`＝鍵を小文字に畳んだ表・読めないときは `warn!`＋無し）を 1 回呼ぶ。`Identity`（7 項目）には欄を足さない。
- 値は前後の空白を落とす。無い鍵・空の値は `None`（呼び手が空の文字にする＝7.8）。

```rust
/// バルーンの descript の名前の値（無い鍵は None）。
pub struct BalloonDescriptNames {
    pub name: Option<String>,
    pub craftman: Option<String>,
    pub craftmanw: Option<String>,
    pub craftmanurl: Option<String>,
    pub homeurl: Option<String>,
}

pub fn balloon_descript_names(balloon_dir: &Path) -> BalloonDescriptNames;
```

- Preconditions: 読み込みの時（起動・切り替えの背景の資産づくり）にだけ呼ぶ。読み手の中から呼ばない。
- Postconditions: 読めない descript は 5 つとも `None`（記録は `read_descript` の既存の `warn!`）。

#### `BalloonFaceFacts`・`collect_face_facts`

| Field | Detail |
|-------|--------|
| Intent | 面ごとに、読み込みでしか数えられない事実を 1 回数える |
| Requirements | 7.3, 7.4, 4.2 |

**Responsibilities & Constraints**

- 面の集まりは `EmoWorld::surface_ids()`（seriko の判定の事実 `SkinFacts` と表示の層が使うのと同じ集まり）。面ごとに:
  - **原寸**: `Composer::plan(world, atlas, id, 空の着せ替え, 空のパターン)` の `extent`。表示の層が文字の層へ渡す原寸（`TextSlotView::surface_size`）と同じ権威。計画が `Err`（表示の World に無い面ほか）の面は事実に入れない（表示もその面を出さない）。全透明の面は計画が作れるので事実に入り、色は無し。
  - **最も多い色**: その面の画像（`ResolvedFace::file_name` をアトラスで引いた配置）の頁のバイトを 1 回なめ、α が 255 の画素の色ごとの数を数えて最も多い色を採る。同数のときは `(R,G,B)` の小さい方。α が 255 の画素が 1 つも無い面（全体が半透明のバルーン）は、α が 0 より大きい画素を元の色へ戻して（頁のバイトは α を掛けた値なので α で割り戻して四捨五入）同じ決まりで数える。透明でない画素が 1 つも無い面だけ `None`。
- **画像の数** `image_count`＝事実に入った面の数（`faces` の数）。`resolve_balloon_faces` の戻りのうち計画が作れず表示が出さない面は数えない（7.3 の「選べる面の画像の数」）。
- **CPU で数える理由**: アトラスの頁のバイトは焼くために既に CPU 側に在り、読み込みの時に 1 回だけ数える（7.4 の決め）。描画でも当たり判定でもなく、フレームの仕事を増やさない。GPU で数えるには読み戻しが要り、切り替えの資産づくり（背景のスレッド）からは使えない。
- 置き場は `build_balloon_scopes`（起動・切り替えの背景の資産づくり・後から足すスコープの組み立てが通る 1 か所）。UI スレッドで画素をなめない。

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceFact {
    /// 面の原寸（幅, 高さ・画像の画素）。
    pub extent: (u32, u32),
    /// α が 255 の画素で最も多い色（無ければ透明でない画素で数える）。透明でない画素が無ければ None。
    pub dominant_color: Option<(u8, u8, u8)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BalloonFaceFacts {
    pub faces: BTreeMap<u32, FaceFact>,
    pub image_count: u32,
}

/// BalloonScopeAssets と SwapFinish::Balloon が運ぶ 1 スコープぶんの材料。
#[derive(Clone, Debug, Default)]
pub struct BalloonPropsSource {
    pub facts: BalloonFaceFacts,
    pub names: Arc<BalloonNames>,
}

pub(crate) fn collect_face_facts(
    world: &EmoWorld,
    atlas: &AtlasTable,
    faces: &[ResolvedFace],
) -> BalloonFaceFacts;
```

- `BalloonNames` は `balloon_descript_names` の戻りに `path`（`std::path::absolute(dir)` の文字＋末尾の `\`。既に区切りで終わっていれば足さない）を足し、`None` を空の文字にしたもの。バルーン 1 つにつき 1 回作り、スコープどうしで `Arc` を分け合う。
- `BalloonScopeAssets` に欄 `props: BalloonPropsSource` を足す。`BootAssets`・`BalloonAssets` には欄を足さない（`BootAssets` を組む `crates/areka/src/runtime_tests/spine.rs` は idle-talk-growth の持ち場）。

**Implementation Notes**

- Validation: `faces` の鍵の集まりが `EmoWorld::surface_ids()` の部分集合で、`ResolvedFace::surface_id` の集まりと一致することをテストで固定する（面の集まりの権威を 1 つに保つ）。
- Risks: 大きなバルーン（面が多い・画素が多い）で読み込みが延びる。数えは面ごとに画素 1 回で、切り替えは背景のスレッド。起動の所要は実装の段で emo2 と「窓際のぱすたさん」のバルーンで測る（Performance）。

### 純粋な導出（areka-runtime）

#### `derive_face_props`

| Field | Detail |
|-------|--------|
| Intent | 面 1 つの定義と事実から、プロパティの値の束を導く |
| Requirements | 4.1, 4.2, 4.3, 4.4, 4.5, 4.6, 4.7, 4.8, 4.9, 5.1, 5.2, 5.3, 5.4, 5.5, 6.1, 6.2, 6.3, 6.4 |

**Responsibilities & Constraints**

- 入力は面の定義（`ScopeBalloonDefinitions::for_face(face).model`＝`select_balloon_face` がその面で今の定義にするのと同じモデル）・`FaceFact`・`TextLayerConfig`・半角の字の測り。
- 文字の層と同じ一点の解決口 `ResolvedBalloonText::resolve(model, extent)` を呼び、`mode`・`region`・`font` を得る（別の式を持たない）。
- `vertical` は `WritingDirectionDecision::resolve(model).vertical_property_value()`（唯一の記述点・6.3）。`WritingMode::resolve` は同じ決定の `mode()` を返すだけなので、文字の層の向きと構造の上で一致する（6.5）。

**書ける範囲**（すべて画像の画素・`f32` のまま計算し、出す時に四捨五入）:

| 量 | 横書き（`HorizontalTb`） | 縦書き（`VerticalRl`） | 縦書き・列が右へ（`VerticalLr`） |
|---|---|---|---|
| 行の中の軸の遠い端 `far` | `min(wrap_threshold, right)`（`left` より手前にはしない） | `min(wrap_threshold, bottom)`（`top` より手前にはしない） | 同左 |
| `validwidth` | `far − left` | `right − left` | `right − left` |
| `validheight` | `bottom − top` | `far − top` | `far − top` |
| `validwidth.initial` | `far − start.x` | `start.x − left` | `right − start.x` |
| `validheight.initial` | `bottom − start.y` | `far − start.y` | `far − start.y` |
| `basepos.x`・`.y` | `start.x`・`start.y` | 同左 | 同左 |
| `lines` | `fit_count(validheight.initial)` | `fit_count(validwidth.initial)` | 同左 |
| `lines.initial` | `lines` と同じ | `lines` と同じ | 同左 |

- `left`・`top`・`right`・`bottom`・`start`・`wrap_threshold` は `TextRegion` の公開の取り出し口。`start` は `origin` の宣言が範囲の外なら書き始めの角へ落とした後の点（4.5）。
- 長さは 0 より小さくしない（`origin` が折り返しの位置より先に在る定義で `.initial` が負になるのを 0 で止める）。全体と `.initial` は同じ `far` を使うので `.initial` は全体を超えない（4.7）。
- SSP の `validheight.initial`（`validrect` の下端まで測る）は写さない（4.9）。

**`fit_count`**（行の数・縦書きでは列の数）:

```rust
/// 長さ `extent` に、丈 `font_height`・送り `pitch` の行が丸ごと入る数。
/// 表示のあふれの判定（最新の行の遠い端 ≤ 境）と同じ数え方。
pub(crate) fn fit_count(extent: f32, font_height: f32, pitch: f32) -> u32;
// extent < font_height → 0、そうでなければ floor((extent − font_height) / pitch) + 1
```

- `font_height`＝`ResolvedFont::height`（その面の標準の字の大きさ）、`pitch`＝`TextLayerConfig::line_pitch(font_height)`（式の正本へ委ねる）。
- 根拠: 表示は i 番目の行を「書き始め＋i×`pitch`」に置き、行の矩形の丈はその行の字の em の最大（標準の字なら `font_height`）。あふれは「最新の行の遠い端 > 境」で、ちょうどは超えていない。縦書きも列の送りの向きに読み替えるだけで同じ式（5.4）。
- **書き始めの点から数える理由（5.1〜5.3）**: areka の表示はスクロールの後も 1 行目を書き始めの点に合わせる（`LayoutEngine::block_origin` が `region.start()` を返す）。見える行の数はスクロールの前も後も「書き始めの点から数えた数」で、全体の長さで数えると表示より多く答える（例: 高さ 200・書き始め y＝50・字 20・行送り 22 で全体なら 9・表示は 6）。正典の「basepos に関係なく」から離れる点は 8 節に登記する（5.6）。表示のスクロールの起点が変わったら数え方を見直す（Revalidation Triggers）。
- 数に入れないもの: 横書きの最下行の字の下へ出る部分による寄せ（`slide_ink_inside`）。寄せは実際に書いた字のインクに依り、台本の前に決まらない（8 節に登記・5.6）。

**`char_width_of`**:

```rust
/// 半角 1 字の測りの口（UI スレッドの DirectWrite か、テストの決まった値）。
pub(crate) type MeasureAdvance<'a> = &'a dyn Fn(&ResolvedFont, &str) -> Option<f32>;

/// A〜Z の送り幅が全部同じなら字の高さの半分、違えば平均（四捨五入）。測りの口が None を返したら None。
pub(crate) fn char_width_of(font: &ResolvedFont, measure: MeasureAdvance<'_>) -> Option<u32>;
```

- 正典の「等幅なら字の高さの半分、プロポーショナルなら半角の `A`〜`Z` の幅の平均」をそのまま書く。等幅かどうかは `A`〜`Z` の 26 字の送り幅が全部同じかで決める（5.5。DirectWrite の `IsMonospacedFont` は emo-text に新しい公開の口が要るので使わない）。
- 測りは横書きの書式で行う（半角の字の幅はフォントの値で、バルーンの書字方向に依らない）。
- 本番の測り（`GlyphMetrics::advance`）は失敗を返さない（測れない字は字の高さの半分へ縮退した値を返す）。`None` になるのは測りの道具が作れないとき（`dwrite_factory` が無い足場）だけ。

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FaceProps {
    pub validwidth: i32,
    pub validwidth_initial: i32,
    pub validheight: i32,
    pub validheight_initial: i32,
    pub lines: u32,
    pub lines_initial: u32,
    pub basepos: (i32, i32),
    pub char_width: Option<u32>,
    pub background: Option<(u8, u8, u8)>,
    pub vertical: bool,
}

pub(crate) fn derive_face_props(
    model: &BalloonModel,
    fact: &FaceFact,
    config: &TextLayerConfig,
    measure: MeasureAdvance<'_>,
) -> FaceProps;
```

- Postconditions: 純粋（記録を出さない・同じ入力に同じ値）。`char_width`・`background` だけが `None` になり得る。
- Invariants: `validwidth_initial ≤ validwidth`・`validheight_initial ≤ validheight`・どの長さも 0 以上。

### 共有の状態（areka-runtime）

#### `BalloonPropsTable`

| Field | Detail |
|-------|--------|
| Intent | 面ごとの値・台本の順の今の面・名前の値を 1 つの鍵の下で持ち、文字で答える |
| Requirements | 1.5, 2.5, 2.6, 7.1, 7.2, 8.1, 8.2, 8.3, 8.4, 8.5 |

**Contracts**: State [x]

```rust
/// 複製は同じ表を指す取っ手（Send + Sync）。
#[derive(Clone, Default)]
pub struct BalloonPropsTable { /* Arc<RwLock<Inner>> */ }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BalloonQuantity {
    Num, Count,
    ValidWidth, ValidWidthInitial, ValidHeight, ValidHeightInitial,
    Lines, LinesInitial, BaseposX, BaseposY,
    CharWidth, BackgroundColor, Vertical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BalloonNameKey { Name, Path, Craftman, Craftmanw, Craftmanurl, Homeurl }

/// 合図 1 つの結果（記録とテストのため）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FaceRequest {
    /// 今の面になった。
    Selected,
    /// そのスコープの今のバルーンに無い面（今の面はそのまま）。
    AbsentFace,
    /// まだ装着されていないスコープ（装着の時に当てる）。
    Pending,
}

impl BalloonPropsTable {
    /// 台本のスレッド: 数の `\b[ID]` が流れた。
    pub fn note_requested(&self, scope: u32, face: u32) -> FaceRequest;
    /// UI スレッド: スコープの面ごとの値を入れる（入れ替える）。採った面を返す。空の束は入れず None。
    pub fn install(&self, scope: u32, faces: BTreeMap<u32, FaceProps>, image_count: u32) -> Option<u32>;
    /// UI スレッド: 今のバルーンの名前の値を入れる。
    pub fn set_names(&self, names: Arc<BalloonNames>);
    /// UI スレッド: スコープを忘れる（頼まれた面も消す）。
    pub fn forget(&self, scope: u32);
    /// 読み: スコープの量を文字で。行が無い・欄が無いは None。
    pub fn scope_text(&self, scope: u32, quantity: BalloonQuantity) -> Option<String>;
    /// 読み: 名前の値。まだ入っていなければ None。入っていれば空の文字も Some。
    pub fn name_text(&self, key: BalloonNameKey) -> Option<String>;
}
```

##### State Management

- **State model**: 「System Flows」の表の状態の移りのとおり。`install` の選び直しは 1 つの決まり（`requested` → 前の `selected` → 0 のうち新しい `faces` に在る最初のもの。装着では前の `selected` が無い。どれも無い束〔面 0 の計画が作れず外れた束〕は束の最初の面を採り、不変条件を保つ）。
- **文字への直し**: 整数は `to_string`（1.5）。`BackgroundColor` は `R,G,B`（空白なし）。`Vertical` は `1`／`0`。`Num` は `selected`、`Count` は `image_count`。
- **Concurrency**: `RwLock` 1 つ。書き手は鍵の外で導出と測りを済ませ、鍵を持つのは写しを入れ替える間だけ。読み手は値を文字にして写したら鍵を外す。毒（前の持ち主の panic）は中身で続ける（`ScopeWindowTable` と同じ）。鍵の中でほかの鍵・チャネル・OS を触らない。
- **持ち主**: `wire_runtime` が 1 つ作り、`RuntimeWiring`（UI の書き手用）と `CueSinkSources`（台本のスレッドの受け口用）へ複製を渡す。**`RuntimeWiring::new` の引数は変えない**（呼ぶ所が 7 か所あり、うち `crates/areka/src/runtime_tests/spine.rs` は idle-talk-growth の持ち場）。`RuntimeWiring::new` は空の表と既定の行送りの設定値で始め、`wire_runtime` が `new` の後に 1 つの設定口（`RuntimeWiring::set_balloon_props(table, config)`・`seriko.zorder` の土台の設定口と同じ形）で本物を渡す。`areka-session` は `RuntimeWiring::property_tables()` から複製を受けて読み手に持たせる。SHIORI だけの読み直しは `RuntimeWiring` と `CueSinkSources` を保つので、表も面もそのまま引き継ぐ。

### UI の相（areka-runtime）

#### `install_scope_props`

| Field | Detail |
|-------|--------|
| Intent | スコープの面の定義の束が入った直後に、面ごとの値を導いて表へ入れる（UI の唯一の書き手） |
| Requirements | 5.5, 8.3, 8.5 |

```rust
/// 表へ入れて、表が採った面を返す（入れなかったら None）。
pub(super) fn install_scope_props(
    wiring: &RuntimeWiring,
    world: &World,
    seat: GhostSeatId,
    scope: u32,
    source: &BalloonPropsSource,
    cause: FaceCause,          // 記録の cause の欄
    tools: &MeasureTools, // 1 回の装着・切り替えの全スコープで使い回す測りの控え
) -> Option<u32>;
```

- **呼ぶ所（2 か所）**:
  - `attach_scope`: `balloon_definitions.insert` と `select_balloon_face(…, 0, Attach)` の後。装着の前に控えた `\b[ID]` は表示の側が装着の後に当てるので、表示は後から表と同じ面に着く。
  - `finish_balloon`: scope ごとに `balloon_definitions.insert` → `install_scope_props` → **その戻りの面で** `select_balloon_face(…, BalloonSwitch)`（戻りが `None` のときだけ今の決まり＝古い `balloon_faces` の番号か 0）。`reload_skin_applied`／`set_current_balloon`／`OnBalloonChange` の前。読み直しも `finish_balloon` を通る。
- **起動の最初の台本（8.8）**: 起動のスコープの面の定義と面の事実は `wire_runtime` の時点で在る。実装の最初に、起動の最初の台本の合図が流れる時点で表に行が在るかを確かめる試験を書く。装着が先に終わっていればそのまま。間に合っていなければ、`wire_runtime` が起動のスコープぶんを先に表へ入れる（`char_width` は DirectWrite が要るので装着の時に足し、それまでは値なし）。どちらになったかを `research.md` に記録する。
- **中身**: `source.facts.faces` の面ごとに `wiring.balloon_definitions[scope].for_face(face).model` と `FaceFact` から `derive_face_props` を呼び、`table.install` と `table.set_names` を呼ぶ。
- **測り**: `world` の `GraphicsCore::dwrite_factory()` から `DWriteMetrics::new(factory, font, WritingMode::HorizontalTb, config)` を作り、`GlyphMetrics::advance` で `A`〜`Z` を測る。同じフォント（候補の列と高さ）の面とスコープは 1 回の測りを使い回す（控えは座の装着・切り替えの 1 回の走りで 1 つ作り、各スコープへ渡す。測りの道具を作るのはフォントの種類の数だけ）。
- **行送りの設定値**: `wire_runtime` が `TextLayerConfig` を 1 か所で作り、文字の層（`TextLayerRuntime::new`）と `RuntimeWiring`（上の設定口）の両方へ同じ値を渡す（同じ既定値を 2 か所で作らない。`TextLayerRuntime` から読み出す口は `actor.rs` に要るので足さない）。
- **忘れる所**: `RuntimeWiring::remove_scope` と `fail_scope` が `table.forget(scope)` を呼ぶ（`scope_scale.forget` の隣）。
- `select_balloon_face` は変えない（面の切り替えの契機では表を入れ直さない＝面ごとの値は装着と切り替えで全部できている）。

**Implementation Notes**

- Integration: `BalloonScopeAssets` を分ける所（`attach_scope` の取り出し）と `split`（`SwapFinish::Balloon` の scope の組）で `props` を運ぶ。`SwapFinish::Balloon::scopes` の組に 4 つ目として足す。
- Validation: 実 GPU の装着の足場（`gpu_attach_world`）で、装着の後に `scope_text` が全部の量に答えること・面を切り替えた後の `balloon_models[scope]` の書字方向と `Vertical` が一致することを確かめる。
- Risks: `dwrite_factory` が無い（GPU の無い足場）とき `char_width` は `None`。`warn!` を 1 回残し、ほかの量は入れる。

### 台本のスレッド（areka-runtime）

#### `BalloonFaceCueSink`

| Field | Detail |
|-------|--------|
| Intent | `\b[ID]` の合図を見て、台本の順の今の面を表へ書く |
| Requirements | 6.5, 8.1, 8.2 |

**Contracts**: Event [x]

- **Subscribed**: 全部の合図（broadcast）。`CueCommand::BalloonSurface { key }` だけを拾い、ほかは何もしない。
- **選別**: スコープは `classify_actor(&cue.actor)` が `Fits(scope)` のものだけ（上限越え・数でない話し手は読み飛ばす＝seriko と文字の受け口を包む `ScopeGate` と同じ答え）。面は `areka_seriko::resolve_balloon_key(key)` が `Show(id)` のものだけ（`Hide`・`NameForm`・`Invalid` は読み飛ばす。知らせと警告は seriko と文字の層が既に出すので、ここでは `debug!` だけ）。
- **動き**: `table.note_requested(scope, id)` を呼び、結果を `debug!`（`event = "balloon_face_requested"`・`scope`・`face`・結果）で残す。送り先の無い表（毎フレームの配線が無い起動）は無い——受け口は表の取っ手を必ず持つ。
- **Ordering**: `emit` は台本のスレッドで同期に終わる。次の合図はその後にしか配られない。
- **登録**: `CueSinkSources` に欄 `balloon_props: BalloonPropsTable` を足し、`runtime_sinks` の末尾で `BalloonFaceCueSink::new(balloon_props)` を載せる。受け口は `Clone` を導出する（`BootCueSink` は `Clone` な受け口への一括の実装が `areka-ghost/src/sink.rs` に在るので、手で実装すると重なる）。複製は取っ手を複製するだけで、台本ごとの状態を持たない。
- 消費者台帳（`consumer_ledger.rs`）は `\!` の名前つきの命令の表なので、`BalloonSurface` を拾う本受け口は行を足さない。

```rust
#[derive(Clone)]
pub struct BalloonFaceCueSink { /* table: BalloonPropsTable */ }
impl BalloonFaceCueSink { pub fn new(table: BalloonPropsTable) -> Self; }
impl CueSink for BalloonFaceCueSink { fn emit(&mut self, cue: TalkCue); }
// BootCueSink は Clone な受け口への一括の実装で付く。
```

### 読み手（areka-session）

#### `BalloonPropSource`・`BalloonNameSource`

| Field | Detail |
|-------|--------|
| Intent | 表を正典の名前で読ませる薄い読み手 |
| Requirements | 1.1, 1.2, 1.3, 1.6, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.7, 7.6, 7.7, 7.8, 7.9, 8.4, 8.6 |

```rust
pub(crate) struct BalloonPropSource { quantity: BalloonQuantity, table: BalloonPropsTable }
pub(crate) struct BalloonNameSource { key: BalloonNameKey, table: BalloonPropsTable }

/// 13＋6 の形を実行系の読み口へ登録する（rewire_runtime_consumers から・同期）。
/// None（毎フレームの配線が無い起動）は空の表で登録する＝どの名前も値なし。
pub(crate) fn wire(reader: &SylphyaReader, table: Option<BalloonPropsTable>);
```

- **登録する形**: `currentghost.balloon.scope(*).` の `num`・`count`・`validwidth`・`validwidth.initial`・`validheight`・`validheight.initial`・`lines`・`lines.initial`・`basepos.x`・`basepos.y`・`char_width`・`background.color`・`vertical`（13）と、`currentghost.balloon.` の `name`・`path`・`craftman`・`craftmanw`・`craftmanurl`・`homeurl`（6）。ほかの汎用プロパティ名は登録しないので値なしになる（7.9）。
- **読み**: `scope_selector(path)` が `Index(scope)` のときだけ `table.scope_text` を呼ぶ。負・書式の誤りは `None`（2.3）。
- 形ごとの登録の行に、台帳の項目に対応する `// ukadoc:` の URL を裸で書く（前例 `ghost_session_scope_scale.rs` の形・9.1 の証拠）。
- `rewire_runtime_consumers` の最後の引数を `Option<ScopeScaleCells>` から `Option<PropertyTables>`（`areka-runtime` の `{ scope_scale, balloon_props }`）へ替える（引数の数を増やさない）。呼び手は起動（`ghost_session.rs`）と `rebuild_runtime_in_place` の 2 か所。

#### `ScopeRectSource`（拡張）・`BalloonCountSource`

| Field | Detail |
|-------|--------|
| Intent | `x`・`y` を `rect` と同じ読み取りから、`balloon.count` を窓の印の表から答える |
| Requirements | 3.1, 3.2, 3.3, 3.4, 7.5, 2.2 |

- `ScopeRectSource` に答える部分 `RectPart { Whole, Left, Top }` を足す。`Whole` は今の `rect`（答えを 1 文字も変えない・1.6）。`Left`・`Top` は同じ表・同じ `read_rect` の 1 回の読みから 1 つ目・2 つ目の数だけを返す（3.3）。バルーンの窓が無い・OS から読めないは `None`（3.4・2.2）。
- 登録する形: `currentghost.balloon.scope(*).x`・`.y`（キャラクターの側の `x`・`y` は `currentghost-property-others` の分なので登録しない）。
- `BalloonCountSource` は表のうちバルーンの窓の印を持つスコープの数を 10 進で返す（7.5）。形は `currentghost.balloon.count`。スコープの番号が飛んでいても（0・1・5）数は 3 で、番号の最大ではない。
- 登録は今の `wire_reader`（席を据えたときと `rewire_runtime_consumers` から）に足す。表の組み直しは今の系 `sync_scope_window_table` のまま。

## Data Models

### Domain Model

```mermaid
graph LR
    Table[BalloonPropsTable] --> Scopes[scope entry]
    Table --> Requested[requested face per scope]
    Table --> NamesNode[BalloonNames]
    Scopes --> Selected[selected face]
    Scopes --> Faces[face id to FaceProps]
    Scopes --> ImageCount[image count]
```

- 集約の根は `BalloonPropsTable`。1 つの鍵の下で、スコープの行（`faces`・`selected`・`image_count`）・頼まれた面・名前の値を持つ。
- 不変条件: ⑴ `selected ∈ faces` ⑵ 行が在る＝そのスコープのバルーンの定義が装着済み ⑶ `FaceProps` の長さは 0 以上で `.initial ≤` 全体。
- 値の単位: 長さと点は画像の画素（拡大率をかけない・4.6）。`x`・`y` だけが物理の画素の仮想画面の座標（`rect` と同じ・3.2）。
- 保存しない（番人にも記憶にも書かない）。寿命は `RuntimeWiring` と同じ。

## Error Handling

### Error Strategy

読みの道に失敗の型は足さない。値が無い場面はすべて「値なし」（`PullSource::read` が `None`）へ集め、理由は書く側の時点で記録する（読みのたびに記録を出さない）。

| 場面 | 答え | 記録 |
|---|---|---|
| スコープがバルーンの窓を持たない・装着の前 | 値なし（2.2・2.6） | 無し（正常） |
| 選択子が負・数でない・空 | 値なし（2.3） | 無し（既存の読みと同じ） |
| `\b[ID]` の面がそのスコープのバルーンに無い | 今の面を変えない | `debug!`（受け口）。作者向けの知らせは seriko の既存の判定が出す |
| 面の計画が作れない（World に無い面ほか） | その面を事実に入れない | `debug!`（読み込み） |
| 面に α が 255 の画素が無い | 透明でない画素で数えた色を答える | `debug!`（読み込み） |
| 面に透明でない画素が 1 つも無い | `background.color` は値なし | `debug!`（読み込み） |
| `dwrite_factory` が無い・測りの道具が作れない・字が測れない | `char_width` は値なし、ほかの量は入れる | `warn!` を装着 1 回につき 1 件 |
| 面の事実が空（面 0 も計画できない） | 行を入れない＝そのスコープは値なし | `error!`（読み込みの契約の外） |
| 面の定義の束が無いスコープへの `install_scope_props` | 入れない | `error!`（`select_balloon_face` の同じ場面と揃える） |
| descript が読めない | 名前の値は空の文字（`path` は答える） | 既存の `warn!`（`read_descript`） |
| OS から窓の位置が読めない | `x`・`y` は値なし（3.4） | 既存の `debug!`（`scope_rect_window_gone`） |

### Monitoring

- `debug!`: `balloon_props_installed`（`seat`・`ghost`・`scope`・面の数・採った面・契機）・`balloon_props_forgotten`・`balloon_face_requested`。
- 記録の欄は `seat`・`ghost`・`scope` を既存の相と同じ名前で付ける。高頻度の記録は足さない（書くのは装着・切り替え・`\b[ID]` の時だけ）。

## Testing Strategy

テストは実装と同じディレクトリの兄弟のファイルに置く。決定論（時刻・乱数・実機に依らない）で、GPU が要るのは「実 GPU の装着の足場」と書いたものだけ。

### Unit Tests（純粋）

- `derive_face_props`（`balloon_props_derive_tests.rs`）: 数を決めたバルーン定義で横書き・`vertical_rl`・`vertical_lr` の 3 通り。`validrect` 0,0,436,450・`wordwrappoint.y` 404・`origin` 431,4・`font.height` 20 の縦書きで `validwidth` 436・`validheight` 404・`validwidth.initial` 431・`validheight.initial` 400・`lines` 19・`lines.initial` 19・`basepos` 431,4・`vertical` 1（4.1〜4.9・5.1〜5.3・6.1・6.2・10.3）。`origin` が範囲の外の定義で `basepos` が書き始めの角（4.5）。小数の四捨五入（4.8）。`.initial ≤` 全体（4.7）。
- 書き始めの点が端から離れた定義（高さ 200・書き始め y＝50・字 20・行送り 22）で `lines` と `lines.initial` がどちらも 6（全体で数えた 9 でない）であること（5.1〜5.3・10.11）。
- `fit_count` と表示の側の数（`balloon_props_lines_tests.rs`）: 同じ字の大きさと範囲で、`LayoutEngine::layout`＋`visible_window`（`FixedMetrics`）へ行を 1 つずつ足し、あふれが初めて起きる直前の行の数と `fit_count` が、横書き・縦書きの両方で、境ちょうど・1 画素足りない・1 画素余るの 3 点で一致する（5.4・10.6）。
- `char_width_of`: 全部同じ送り幅 → 高さの半分、ばらつく送り幅 → 平均の四捨五入、測れない字が 1 つ → `None`（5.5）。
- `collect_face_facts`（`balloon_face_facts_tests.rs`）: 数を決めた画像（不透明の 2 色と半透明・全透明を混ぜる）で最も多い色・同数のときの決まり・不透明が無い面は半透明の画素を元の色へ戻して数えること・透明でない画素が無い面の `None`・`image_count`（7.3・7.4・10.9）。emo2 のバルーンの検体で `faces` の鍵が `surface_ids` と一致すること。
- `BalloonPropsTable`（`balloon_props_tests.rs`）: 状態の移りの表の全部の行（装着の前の合図・無い面・`\b` 無しの `num` 0・入れ替えの選び直し・忘れる）、不変条件、文字への直し（10 進・`R,G,B`・`1`／`0`）、行が無いときの `None`（2.6・7.1・8.1・8.3・8.5・1.5）。
- `balloon_descript_names`: 5 つの鍵・無い鍵は `None`・鍵の大小・読めないファイル（7.6・7.8）。

### Integration Tests

- 読み手（`ghost_session_balloon_props_tests.rs`）: 本物の `SylphyaReader` に登録し、19 の形それぞれで値を返す場面と値なしの場面（10.1）。`scope(00)`・`scope(-1)`・`scope(x)`・`scope()`（2.3・2.4）。大小違いの名前（1.3）。登録していない汎用プロパティ名は値なし（7.9）。`path` の末尾の `\`・descript に無い名前の空の文字（7.7・7.8・10.9）。新しい表で登録し直すと前の表の値が出ない（8.4・10.5）。`rect`・`scaling`・`currentmonitor.dpi` の答えが前と同じ（1.6）。
- `x`・`y`・`balloon.count`（`ghost_session_scope_rect_tests.rs` へ追記）: 偽の OS の読み（`ScopeRectReadSeam`）で `x`・`y` が同じ時点の `rect` の 1・2 番目と一致、読めない窓は値なし、窓の一式の入れ直しで `balloon.count` が変わる（3.1〜3.4・7.5・8.5）。
- 受け口（`balloon_face_cue_tests.rs`）: 合図の列を配り、`\b[2]`・`\b[-1]`・名前の形・不正な数・上限越えのスコープ・数でない話し手の全部の腕（7.1・8.1）。`runtime_boot_tests.rs` の並びの確かめに受け口が載ることを足す。
- 書き手（`frame/balloon_props_install_tests.rs`・実 GPU の装着の足場）: スコープ 2 つ（本体と相方）で片方が縦書き・片方が横書きのバルーンを装着し、`Vertical` が `WritingDirectionDecision` の確定結果と一致（10.2）。面ごとに違う `vertical` を書いたバルーンで、`\b[2]` を受け口へ配った直後に `Vertical` が面 2 の値になり、フレームを回した後の `balloon_models[scope]` の書字方向（文字の層が再追従に使うモデル）とも一致（6.5・10.7）。バルーンの切り替えの後始末の後に前のバルーンの値が残らない・スコープを外すと値なし（8.3・8.5・10.5）。`char_width` が実測の整数で入る。
- **切り替えの面の揃え**（同じ足場）: 面 4 の無いバルーンで `\b[4]` を配り、面 4 の在るバルーンへ切り替えた後、`balloon_faces[scope]`・`balloon_models[scope]` の定義・表の `Num` がどれも面 4 であること。頼まれた面が新しいバルーンにも無いときは前の面、それも無ければ面 0 に揃うこと（8.9・10.10）。
- **起動の最初の台本**（`crates/areka/src/mcp/get_property_tests.rs` の足場か実行系の起動の足場）: 起動の最初の台本の合図が流れる時点で、起動のスコープの `validwidth`・`num`・`vertical` が値を返すこと（8.8・10.10）。
- **表示との一致の檻**（同じ足場）: 「表の状態の移り」の表の行ごと（装着・`\b[ID]`・無い面の `\b[ID]`・バルーンの切り替え・切り替えの途中の `\b[ID]`・後から足したスコープ）に、合図を配ってフレームを流し切った後、表が答える `Num`・`Vertical`・書ける範囲が、表示の側の今の定義（`balloon_models[scope]` と `balloon_faces[scope]`）から解いた値と一致することを確かめる（6.5・8.3・10.5・10.7）。
- 資産の運び（`assets` と `switch` の既存のテストへ追記）: `build_balloon_scopes` が `props` を埋めること・`split` が `SwapFinish::Balloon` へ運ぶこと。

### E2E（MCP と台本の道）

- `crates/areka/src/mcp/get_property_tests.rs` の `mod balloon_props`（前例 `mod scope_rect` と同じ足場）: ⑴ MCP の `get_property` と `PropGetCueSink` が 17 項目の代表（`validwidth`・`vertical`・`num`・`x`・`balloon.count`・`balloon.name`）で同じ値を返す（1.2・10.4）。⑵ **同じ台本の中の新しさ**: 受け口の列へ `\b[2]` の合図、続けて `\![get,property,…,currentghost.balloon.scope(0).num,…validwidth]` の合図を、フレームを 1 回も回さずに配り、kanade へ頼まれた返しのイベントの値が面 2 のものであること（8.2・10.8）。⑶ SHIORI だけの読み直し（`rebuild_runtime_in_place`）の後も新しい読み口で同じ値（8.4）。

### Performance

- 読み込みの数え（`collect_face_facts`）の所要を emo2 と「窓際のぱすたさん」のバルーンで 1 回測り、起動の記録に残る所要と比べる（走りは短く 1 回）。目安は 1 バルーンあたり数十ミリ秒以下。超えるなら数えを面の画像の復号の直後へ寄せる（同じ読み込みの中での置き場の調整で、設計は変わらない）。
- 装着と切り替えの後始末で UI スレッドが払う `DWriteMetrics::new`（呼ぶたびにフォントの一覧を作る）と `A`〜`Z` の測りの所要も同じ走りで測る。フォントが同じ面とスコープでは測りを使い回し、1 回の装着・切り替えで道具を作るのはフォントの種類の数だけにする。
- 読みは表の読み 1 回と文字 1 つの確保。毎フレームの仕事は 0（書くのは装着・切り替え・`\b[ID]` の時だけ）。

## 文書と台帳（Requirement 9）

- **網羅台帳** `doc/ukadoc-coverage/ledger/property.toml`: 本 spec の 17 行を `implemented` にし、`note` に「実装:」（読み手と書き手の定義の名前とファイル）と「テスト:」を書く。`転記元` の 8 節の行の位置を今の位置へ直す（9.1）。持ち主が本 spec のままの 34 行を `currentghost-property-others` へ、`currentmonitor` の 4 行を `scope-currentmonitor-property` へ、`currentghost.balloon.mousecursor.*` の 4 行を `currentghost-property-others` へ付け替える（9.2・9.3）。行の数は tomllib で数えて確かめる（手で数えない）。
- **`currentghost-property-others` の brief**: 「`balloon` 以外の 41 行」を今の数（同 spec の分は 34 行＋`balloon.mousecursor.*` の 4 行＝38 行。`currentmonitor` の 4 行は `scope-currentmonitor-property` の分）に直す（9.2・9.3）。
- **`doc/COMPAT_ARCHITECTURE.md` 8 節**: ⑴ `.vertical` の行と `validwidth`／`validheight`／`lines` の行を実装の状態へ（9.4）。⑵ 「会話中の書字方向切替」の行を「面の切り替えでその面の設定ファイルを重ねた定義から書字方向を解き直す」事実へ（6.6）。⑶ 登記する補い: 値の単位と丸め・書ける範囲に折り返しの位置を入れることと SSP の `.initial` の逆転を写さないこと（4.9）・値の無い場面・`background.color` の決め方（α が 255 の画素・無ければ透明でない画素・同数の決まり）・`balloon.count` の数え方〔SSP は値なし〕（7.5）・まだ出ていないバルーンの `num`（7.2）・`balloon.path` の形と descript に無い名前の空の文字・同じ台本の中での新しさ（台本の順の今の面。`\![get,property]` の読みに当たり、台本を流す前に置き換わる `%property[…]` には当たらない）・`lines` を書き始めの点から数えること（正典の「basepos に関係なく」から離れる）と字のインクの寄せを入れないこと（5.6）・`char_width` の等幅の決め方・縦書きの `validwidth.initial` の SSP との 1 の差・バルーンの切り替えで絵と定義とプロパティを同じ面に揃えること（9.4）。⑷ シェルの絵の中の箱は `balloon.scope(ID)` の scope でないこと（9.7）。
- **コメント**: `dotted.rs` の `DOTTED_ROOTS` の文書のコメントの「M1 実導出は `baseware` のみ」を今の状態へ。`writing.rs` の `vertical_property_value` の TODO を外し、型の説明の「消費者が居ない」の文を直す（9.5）。`GENERIC_PROP_NAMES` は触らない（9.6）。

## 設計ディスカッションの決め（2026-12-10・推奨案で一括承認）

検証（`design-validation.md`・条件つきの GO）の指摘と下書きの仮定を、次のとおり決めた。根拠は `research.md` 13 節。

1. **バルーンの切り替えの面**: `finish_balloon` が、表の選んだ面（頼まれた面 → 前の面 → 0 のうち新しいバルーンに在る最初）で表示の定義を選ぶ。絵・定義・プロパティが同じ面に揃う（8.9）。頼まれた面が新しいバルーンにも無いときに絵が出ない今の振る舞いは範囲の外で、完了の時に起票する。プロパティが見る面は「台本の順の今の面」で、表示の今の面と分ける。切り替えを頼んでから着くまでの読みは古いバルーンの値を答える。
2. **`lines`**: 書き始めの点から数え、`lines.initial` と同じ数にする。正典の「basepos に関係なく」から離れる点と、字のインクの寄せを数に入れない点を 8 節に登記する（5.1〜5.3・5.6）。
3. **触るファイル**: 「触るファイルの全部と C39 の照らし合わせ」の表の広さで進める（ほかの 5 本が名指ししたファイルとの重なりは 0）。一覧は共有のメモのフォルダに書き置く。roadmap の C39 の行は `/kiro-next` の持ち物なので本 spec では直さない。`runtime_boot.rs` は並びの末尾への 1 行だけにする。
4. **起動の最初の台本**: 値が返ることを要件にし（8.8）、実装の最初に順を確かめる試験を書く。間に合っていなければ `wire_runtime` で先に表へ入れる。
5. **`background.color`**: α が 255 の画素で数え、1 つも無い面だけ透明でない画素を元の色へ戻して数える。同数は `(R,G,B)` の小さい方（7.4）。
6. **`balloon.count`**: スコープの番号が飛んでいても、窓を持つスコープの数（7.5）。
7. **`char_width`**: `A`〜`Z` の送り幅が全部同じなら等幅（字の高さの半分）、違えば平均。測りは横書きの書式。`IsMonospacedFont` は使わない（5.5）。
8. **縦書きの `validwidth.initial`**: `basepos.x − 左端`（SSP の測りの例で 431）を答え、SSP の 432 との 1 の差を 8 節に登記する。`vertical_lr` は鏡像で `右端 − basepos.x`（4.4）。
9. **`resolve_balloon_key` の公開**: `\b` の鍵の読み方の権威を 1 つに保つため、`areka-seriko` の `resolve_balloon_key` と `BalloonResolve` を `pub` にして受け口から使う。
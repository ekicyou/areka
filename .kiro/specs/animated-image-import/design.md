# 設計: animated-image-import

## Overview

**Purpose**: シェルの `surfaces.txt` の pattern定義の描画メソッド `import`（`animation*.pattern*,import,ファイル名,ウエイトmsec,X,Y`）を、ukadoc の定義どおりに描けるようにする。取り込んだ動く絵（APNG・動く WebP）は、そのアニメーションの interval で始まり、冒頭の待ちの後にファイルのコマの待ちで進み、X,Y の位置に `overlay` で重なる。

**Users**: シェルの作者は、アニメーション専用の画像を element定義に並べずに、SERIKO の書き方だけで始まりと位置を決められる。利用者は、SSP 向けに書いたシェルの `import` の絵を areka でも見られる。

**Impact**: 読み手は `import` を語として見分ける（ファイル名は今も欄 2 の原文 `Pattern.target` に入っている）。焼く一覧は `import` の画像を鍵に足す。合成は束縛のときに `import` の行を「取り込んだ絵のコマの列」へ解き、seriko の再生表は `import` の行 1 つを、絵を直接指すコマの列へ広げる。時計・抽選・`always` の周期・終わった後の絵・遅れた更新の追いつきは、今の animation の仕組みのまま効く。

### Goals

- `import` の行を、ファイル名を保ったまま読み、サーフェス 0 と取り違えない（今 5 か所で漏れている辺を 1 か所の正本で閉じる）。
- `import` の画像を element定義の画像と同じ規則で焼き、3 つの上限を効かせる。
- 取り込んだ絵を、animation の 1 本のコマの列として、冒頭の待ち・コマの待ち・X,Y・`overlay` で描く。画面・`dump_surface`・オフラインの面の書き出し・クリックの透過が同じ合成の答えを読む。
- 待ち 0 のコマを飛ばすことを、element定義の動く絵と取り込んだ絵の両方で決定論のテストに固定する。
- `import` を使わないシェルの合成の答えを 1 画素も変えない。

### Non-Goals

- 置くだけで動く自動アニメーション（element定義の動く絵）の仕組みと見え方（完了 `animated-image-playback`）。
- interval の抽選の確率・間隔・組み合わせ（`seriko-trigger-intervals`・`seriko-interval-combinations`）。
- element定義のオプション（`element-clipping-option`）・ほかの描画メソッドの見え方。
- SERIKO 1.x の旧い書式の `import`（`seriko-legacy-pattern-format`）。
- 動く GIF を動かすこと。
- バルーンの作者が pattern定義を書く道。

## Boundary Commitments

### This Spec Owns

- 描画メソッドの語 `import` の見分け（`PatternWord::Import`）と、それを「欄 2 がサーフェスの番号でない語」として扱う全部の門。
- `import` の画像の焼く一覧への登録（`ManifestDeriver::derive`）。
- 焼いた絵が「動く絵だったが 1 枚で読んだもの」かどうかの事実（`StillOrigin`）と、動く GIF の見分け（デコードの口 `probe_animated_gif`）。
- 束縛のときに作る「取り込んだ絵の表」（`ImportTable`: `import` の行ごとの絵のコマの列・読めなかった行の理由・経過 0 の答え）。
- 再生表で `import` の行をコマの列へ広げる規則（冒頭の待ち・コマの待ち・最後のコマを出しておく時間）。
- 欄の新しい中身「取り込んだ絵のコマ」（`Slot::Import`・`Cell::Imported`・`ImportFrame`）と、それを描く合成の腕・外形の腕。
- `import` の記録（欄 2 が空・焼けていない・動く絵でない・1 枚目だけを描く）の文言と出す場所。
- 待ち 0 のコマを飛ばすことのテスト（element定義の動く絵・取り込んだ絵）。
- `doc/COMPAT_ARCHITECTURE.md` §8 の `import` の行と、網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `import` の行。

### Out of Boundary

- 動く絵の子（`FilmSheet`・`PartKey::Film`・`film_op`）の作り方と見え方。本 spec は子を作らず、子の時計を使わない。
- `LoopTrigger` の種類・抽選・`runonce`／`periodic`／`talk` の判定・部品の組み直し（`rebuild`）の段。
- 描画メソッド表（`method.rs` の `ComposeMethod`）。`import` は合成の語ではなく、取り込んだ絵は `ComposeMethod::Overlay` で描く。
- 表示の側（`draw_nodes.rs`・`gpu_atlas.rs`）と GPU の描く道。取り込んだ絵は今の `BlitOp` 1 つで計画に入る。
- 手書きの `always` の経過 0 の求め方（`rest_pattern`）の規則そのもの。`import` を含まない animation では今のまま使う。
- 読み込みの入口の記録（`shell_target.rs` の `shape_issues` の出し方）。`import` の記録は再生表を作るときに出す（動く絵の子の記録と同じ場所）。

### Allowed Dependencies

- `areka-parsers` → なし（語の表を持つだけ）。
- `areka-emo-atlas` → `areka-parsers`（今のまま）。
- `areka-emo-compose` → `areka-parsers`・`areka-emo-atlas`（今のまま）。`import.rs` は `film.rs` の `check` を使ってよい。
- `areka-seriko` → `areka-emo-compose`（`EmoWorld::import_table` を読む）。seriko は実行中に `EmoWorld` を見ない（表を作るときに写す）。
- `areka-emo-present` → `areka-emo-compose`（`Cell` の腕を 1 つ足すだけ）。
- `Cargo.toml` の依存は増やさない。

### Revalidation Triggers

- `Pattern`・`PatternWord` の形が変わる（下流: `element-clipping-option`・`seriko-legacy-pattern-format`）。
- `PatternState` の欄の種類が増える・`Cell` の腕が増える（合成の覚えの鍵 `ComposeKey`・emo-present の perf の鍵）。
- `ImportTable` の作り方（束縛の順: 束縛 → 子への分解 → 取り込んだ絵の表 → 外形）が変わる。
- `LoopFrame::picture` の意味（絵を指すコマは `surface_id` を読まない）が変わる。
- element定義ごとの変換の行列が入るとき（取り込んだ絵の置き方は今の `Transform::translate` の 1 本に乗るので、行列を足す spec が同じ所を通す）。

## Architecture

### Existing Architecture Analysis

- 読み手は欄 2 の原文を `Pattern.target` に持つ（`import,foo.png,100,10,20` なら `target = "foo.png"`・`wait = 100`・`x = 10`・`y = 20`）。`surface_id` は数でなければ 0。
- 「欄 2 がサーフェスの番号か」の門は `pattern_word(..) != PatternWord::Draw` の 5 か所（`plan_extent.rs`・`nesting.rs` の `pattern_edge`・`world.rs` の `dangling_pattern_targets`・`manifest.rs` の `bind_only_paths`・seriko の `table_calls.rs` の `loop_frame`）と `plan_issues.rs` の描かない語の判定。`import` は今 `Draw` に落ちる。
- 再生表の `LoopFrame` はすでに絵を直接指す口（`picture: Option<u32>`）を持つ（動く絵の子のコマ）。経過からコマを決める `current_frame_index`・`frame_at`・`always_at`・`always_visible` は純関数で、待ち 0 のコマは同じ時刻を共有して後ろが勝つ。
- 欄（`PatternState`）は一番上と部品の段で「サーフェスを指すコマ」しか運べない。絵を指す欄は動く絵の子の欄（`Cell::Picture`）だけで、位置を持たない。
- 束縛は `EmoWorld::bind_atlas` の 1 か所（束縛 → `film::decompose` → 外形の表）。
- `always` の経過 0 は合成が定義から描く（欄が空のとき・オフラインの書き出し）。seriko は経過 0 と同じ答えを欄に載せない。

### Architecture Pattern & Boundary Map

選んだ形は「束縛のときに `import` の行を絵のコマの列へ解き、再生表でコマの列へ広げる」（research.md の C 案）。時間は animation の再生がそのまま持ち、絵の列の正本は合成の `ImportTable` に 1 つだけ置く。

```mermaid
graph TB
    Reader[parsers pattern_word Import]
    Manifest[atlas manifest derive]
    Bake[atlas bake StillOrigin]
    Bind[compose bind_atlas]
    Import[compose import ImportTable]
    Table[seriko AnimationTable]
    Expand[seriko table_import expand]
    Play[seriko looper and parts]
    State[compose PatternState Import cell]
    Plan[compose plan push_direct]
    Rest[compose always rest]
    Extent[compose plan_extent]
    Present[present draw plan]

    Reader --> Manifest
    Manifest --> Bake
    Bake --> Bind
    Bind --> Import
    Import --> Extent
    Import --> Rest
    Import --> Table
    Table --> Expand
    Expand --> Play
    Play --> State
    State --> Plan
    Rest --> Plan
    Plan --> Present
```

**Architecture Integration**:

- Selected pattern: 束縛のときの解決（一度きり）＋再生表での展開。今の「束縛は一度・毎フレームは O(1) の引き」と「seriko は表を作るときに写す」の 2 つの約束に乗る。
- Domain/feature boundaries: 絵を読んで事実にするのは atlas、絵のコマの列を決めるのは compose の `ImportTable`、時間の並びにするのは seriko の `table_import`、描くのは compose の `push_direct`。どの層も他の層の規則を写さない（経過 0 の答えだけは compose と seriko が同じ規則を別々に持ち、テストで突き合わせる＝`rest_index` の前例と同じ）。
- Existing patterns preserved: 1 か所の語の表（`pattern_word`）・束縛の一度きり（`bind_atlas`）・動く絵の検査（`film::check`）・絵を指すコマ（`LoopFrame::picture`）・経過からの純関数・記録は表を作るときに 1 回（動く絵の子の `FilmSkip` と同じ場所）。
- New components rationale: `ImportTable` は合成（経過 0・外形）と seriko（再生表）が同じ列を引くための唯一の正本。`ImportFrame` は位置を持つ絵の欄（動く絵の子の欄は位置を element定義から取るので位置を持たない）。`StillOrigin` は「1 枚の絵」と「動く絵を 1 枚で読んだ絵」を compose が分けるための atlas の事実。
- Steering compliance: GPU（D2D）の描く計画に `BlitOp` で入る（CPU の描く道を足さない）。イベント → 台本 → 再生の輪に何も足さない（ベースウェアに判断を足さない）。1 フレーム遅らせない（経過 0 は合成が定義から同じフレームで描く）。記録の無い失敗の道を作らない。

**依存の向き**: `areka-parsers` → `areka-emo-atlas` → `areka-emo-compose` → `areka-seriko`／`areka-emo-present`。各層は左の層だけを使う。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 読み手 | `areka-parsers`（ワークスペース） | 語 `import` の見分け | 新しい依存なし |
| 画像の焼き | `areka-emo-atlas`・WIC・`image`（今の版） | `import` の画像の焼き・動く GIF の見出しの見分け | GIF の見分けはファイルの見出しのブロックをたどるだけ（画素を解かない） |
| 合成 | `areka-emo-compose`・`bevy_ecs` 0.19 | 取り込んだ絵の表（Resource）・合成の腕・外形の腕 | 描く計画は今の `BlitOp` |
| 再生 | `areka-seriko`・`dola::TimeSpan` | `import` の行の展開 | 時刻は丸めない |
| 表示 | `areka-emo-present` | perf の鍵に欄の腕を 1 つ足す | GPU の描く道は触らない |

## File Structure Plan

### Directory Structure

```
crates/
├── areka-parsers/src/shell/
│   ├── pattern_word.rs          # PatternWord::Import と "import" の語（正本の表）
│   └── model.rs                 # Pattern.target・surface_id の doc に import を書く
├── areka-emo-atlas/src/
│   ├── manifest.rs              # derive が import の欄 2 を鍵に足す
│   ├── table.rs                 # StillOrigin・still_origin()・with_still_origins()
│   ├── animated.rs              # 動く絵を 1 枚で読んだことを Loaded で知らせる
│   ├── lib.rs                   # bake_core が StillOrigin を表に載せる・再公開
│   ├── decode.rs                # ElementDecoder::probe_animated_gif（既定 false）・MemoryDecoder の登録
│   ├── decode/sniff.rs          # GIF の見出しからコマが 2 枚以上かを答える
│   ├── decode/wic_arm.rs        # probe_animated_gif の本番の腕
│   ├── decode/sniff_tests.rs    # GIF の見分けのテスト（足す）
│   └── bake_still_origin_tests.rs  # 新規: StillOrigin の決定論のテスト
├── areka-emo-compose/src/
│   ├── pattern_word.rs          # call_targets に Import の腕（呼ぶ相手の無い語）
│   ├── import.rs                # 新規: ImportTable・ImportSheet・ImportIssue・ImportRest・bind_imports
│   ├── import_tests.rs          # 新規: 束縛の分岐（空・焼けていない・1 枚・GIF・上限・壊れたコマ・経過 0）
│   ├── lib.rs                   # mod import と再公開
│   ├── world.rs                 # bind_atlas の順に bind_imports を足す・import_table()
│   ├── pattern.rs               # Slot::Import・Cell::Imported・ImportFrame・set_import・set_part_import
│   ├── nesting.rs               # always_rest（経過 0 の答えの 1 本）・always_rest の辺
│   ├── plan.rs                  # push_direct の Cell の腕・push_bind_layer の合流・Level::cell
│   ├── plan_always.rs           # import_op・always の経過 0 に取り込んだ絵を描く腕
│   ├── plan_extent.rs           # import の行を原寸＋X,Y で数える腕
│   ├── bind_steps.rs            # 有効でコマの無い着せ替えの判定を Level::cell で読む
│   ├── plan_import_tests.rs     # 新規: 画素・重なり・経過 0・外形・import を使わないシェルの不変
│   └── film_zero_delay_tests.rs # 新規: element定義の動く絵の待ち 0 のコマを飛ばす
├── areka-seriko/src/
│   ├── table.rs                 # 中のテストを table_tests.rs へ出す・8 語の検査の後に展開を呼ぶ
│   ├── table_tests.rs           # 新規: table.rs の中のテストをそのまま移したもの
│   ├── table_import.rs          # 新規: import の行をコマの列へ広げる・import の記録
│   ├── table_import_tests.rs    # 新規: 展開の分岐（混在・複数・最後のコマ・待ち 0・空）
│   ├── table_calls.rs           # loop_frame と check_calls に Import の腕
│   ├── timeline.rs              # is_stop_frame（止めるコマの判定の 1 本）・stop_frame が使う
│   ├── calls.rs                 # next_due が is_stop_frame を使う
│   ├── looper.rs                # pattern_frame を put_frame（絵を指すコマは取り込んだ絵の欄へ）に替える
│   ├── looper_calls.rs          # put_visible・put_top_always が put_frame を使う
│   ├── parts.rs                 # write・retain_cells が取り込んだ絵の欄を運ぶ
│   ├── lib_test_support.rs      # Cell の腕
│   └── looper_import_tests.rs   # 新規: 注入の時刻で interval ごとの進み・周期・終わった後・遅れ
└── areka-emo-present/src/presenter/
    └── timing.rs                # perf の鍵に Cell::Imported の腕
doc/
├── COMPAT_ARCHITECTURE.md       # §8 に import の行
└── ukadoc-coverage/ledger/assets.toml  # import の行を書き直す
```

### Modified Files

- `crates/areka-parsers/src/shell/pattern_word.rs` — `PatternWord::Import` を足し、`"import"` を見分ける（ukadoc の URL の行つき）。モジュールの doc の「8 語」を「8 語と `import`」に直す。
- `crates/areka-parsers/src/shell/model.rs` — `Pattern.target` の doc に「`import` では画像のファイル名」、`surface_id` の doc に「`import` では読まない」を書く（形は変えない）。
- `crates/areka-emo-atlas/src/manifest.rs` — `derive` が、`pattern_word == Import` で欄 2 が空でない pattern定義の `target` を、element定義の `path` と同じ `(SetId, 原文)` の鍵に足す。`bind_only_paths` は語の追加で自然に `import` を外す（変更なし）。
- `crates/areka-emo-atlas/src/table.rs` — `StillOrigin` と `AtlasTable::still_origin`・`AtlasTable::with_still_origins` を足す（`new`・`with_frames` の呼び手は触らない）。
- `crates/areka-emo-atlas/src/animated.rs` — `load` が「動く絵を 1 枚で読んだ」を `Loaded::Reduced` で返す（記録は今のまま）。
- `crates/areka-emo-atlas/src/lib.rs` — `bake_core` が `Reduced` と動く GIF を `StillOrigin` として表に載せる。`StillOrigin` を再公開する。
- `crates/areka-emo-atlas/src/decode.rs`・`decode/sniff.rs`・`decode/wic_arm.rs` — `probe_animated_gif` の口と腕。
- `crates/areka-emo-compose/src/world.rs` — `bind_atlas` の順を「束縛 → 子への分解 → `import::bind_imports` → 外形」にし、`import_table()` を足す。
- `crates/areka-emo-compose/src/pattern.rs`・`nesting.rs`・`plan.rs`・`plan_always.rs`・`plan_extent.rs`・`bind_steps.rs` — 下の Components の契約どおり。
- `crates/areka-seriko/src/table.rs` — 573 行目からの `mod tests` を `table_tests.rs` へそのまま移す（中身を変えない・先にこれだけのコミット）。その後で、`check_calls` の後に `table_import::expand` を呼ぶ 1 行と、子の行の後に `table_import::warn_issues` を呼ぶ 1 行を足す。
- `crates/areka-seriko/src/table_calls.rs`・`timeline.rs`・`calls.rs`・`looper.rs`・`looper_calls.rs`・`parts.rs`・`lib_test_support.rs` — 下の Components の契約どおり。
- `crates/areka-emo-present/src/presenter/timing.rs` — `Cell::Imported` を混ぜる腕。
- `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/assets.toml` — Requirement 7 の行。

> `method.rs`・`film.rs`・`plan_issues.rs`・`world.rs` の `dangling_pattern_targets`・`shell_target.rs` は変えない（語の追加だけで正しくなる・`film::check` は呼ぶだけ）。

## System Flows

### 読み込み（束縛まで）

```mermaid
sequenceDiagram
    participant Parse as parsers
    participant Derive as manifest derive
    participant Bake as bake core
    participant Bind as bind_atlas
    participant Imp as bind_imports
    participant Ext as build_extents
    participant Tab as seriko table

    Parse->>Derive: Pattern target import
    Derive->>Bake: keys element paths and import targets
    Bake->>Bind: AtlasTable with animations and StillOrigin
    Bind->>Bind: bind elements then film decompose
    Bind->>Imp: resolve import rows
    Imp->>Ext: ImportTable
    Ext->>Tab: world with ImportTable
    Tab->>Tab: check_calls then expand imports then warn issues
```

- 束縛の順は固定する（外形は `ImportTable` を引くので最後）。
- 記録は seriko の表を作るときに 1 件 1 行（動く絵の子の `FilmSkip` と同じ場所）。合成と束縛は記録を出さない。

### `import` の行 1 つの解き方（束縛のとき）

```mermaid
flowchart TB
    Start[import row] --> Empty{target empty}
    Empty -->|yes| SkipEmpty[skip EmptyName]
    Empty -->|no| Resolve{atlas resolve}
    Resolve -->|none| SkipNotBaked[skip NotBaked]
    Resolve -->|some| Anim{atlas animation}
    Anim -->|some and check ok| Sheet[sheet all frames]
    Anim -->|some and check fails| FirstBroken[one frame and notice]
    Anim -->|none| Origin{still origin}
    Origin -->|AnimatedGif| FirstGif[one frame and notice]
    Origin -->|Reduced| FirstReduced[one frame quiet]
    Origin -->|none| SkipStill[skip NotAnimated]
```

- 「1 コマ」は 1 枚目の絵・コマの待ち 0 の列（`frames = [親]`・`delays_ms = [0]`）。
- `Reduced` は焼く側が上限越え・読めないコマの `warn!` を出しているので、取り込む側は記録を足さない（element定義の動く絵と同じ記録・2.4）。

### 再生表での展開（seriko）

animation の pattern定義を番号の昇順に並べ（今のまま）、8 語の検査（`check_calls`）の後で、`import` の行の位置のコマを次のように置き換える。ほかの pattern定義のコマは触らない（待ちも今のまま）。

| `import` の行の解き方 | 置くコマ |
|---|---|
| 全部のコマ（`frames[0..n]`・`delays[0..n]`） | コマ 0 は待ち＝冒頭の待ち、コマ k（k ≥ 1）は待ち＝`delays[k−1]`。最後のコマの待ちが 0 より大きければ、最後のコマと同じ絵の「出しておく時間の印」のコマ（待ち＝`delays[n−1]`）を 1 枚足す |
| 1 コマ | 待ち＝冒頭の待ちの 1 枚 |
| 飛ばす（空・焼けていない・動く絵でない） | 働きのコマ（`FrameAct::Inert`・描く絵なし）・待ち＝冒頭の待ち（前の描くコマを残し、後の pattern定義の時刻をずらさない） |

- 絵を指すコマは `LoopFrame { surface_id: -1, picture: Some(絵の番号), method: Overlay, act: Draw, wait, x: pattern.x, y: pattern.y }`（動く絵の子のコマと同じ形）。
- 「出しておく時間の印」のコマは最後のコマと同じ絵なので見た目を変えず、animation の長さ（`total_wait`）・`always` の周期・次の pattern定義の始まり・`runonce` の終わりに最後のコマの待ちを入れる（SSP の測り・3.5・5.4）。
- 待ち 0 のコマは前のコマと同じ時刻を共有し、`current_frame_index` の「後ろが勝つ」でどの時刻にも当たらない（6.2）。

```mermaid
stateDiagram-v2
    [*] --> Pending
    Pending --> Frame0: initial wait elapsed
    Frame0 --> FrameK: frame delay elapsed
    FrameK --> FrameK: next frame delay elapsed
    FrameK --> Hold: last frame shown
    Hold --> NextPattern: last delay elapsed
    Hold --> Residual: end without minus one
    Hold --> LapHead: always period reached
    LapHead --> Frame0: initial wait elapsed
    NextPattern --> [*]
    Residual --> [*]
```

- `Pending`（1 周目の冒頭の待ち・まだ始まっていない）は欄を外す＝描かない（4.3）。`LapHead`（2 周目の冒頭の待ち）・`NextPattern` の待ち・`Residual` は最後のコマを残す（3.7）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 欄 2 をファイル名として保つ | PatternWordImport・ImportBinder | `pattern_word`・`Pattern.target` | 読み込み |
| 1.2 | 待ち・X・Y の読み方 | 読み手（変更なし）・TableImport | `pattern_target` の `tail` | 展開 |
| 1.3 | ほかの語の読みは不変 | PatternWordImport | `pattern_word` | — |
| 1.4 | 欄 2 が空なら飛ばして記録 | ImportBinder・TableImport | `ImportIssueKind::EmptyName`・`warn_issues` | 解き方 |
| 1.5 | 語の比べ方は同じ規則 | PatternWordImport | `canonical_method_name` | — |
| 1.6 | 「描けない描画メソッド」の記録を出さない | PatternWordImport | `shape_issues` の `undrawn`（語の追加で偽） | — |
| 2.1 | `import` だけの画像を焼く | ManifestImport | `ManifestDeriver::derive` | 読み込み |
| 2.2 | element定義と同じ解き方 | ManifestImport・ImportBinder | `(SetId, 原文)`・`AtlasTable::resolve` | 読み込み |
| 2.3 | 3 つの上限 | ManifestImport（焼く道は今のまま） | `bake_with_limits` | 読み込み |
| 2.4 | 上限越えは element定義と同じ扱いと記録 | StillOriginFacts・ImportBinder | `StillOrigin::Reduced`（1 コマ・記録は焼く側の 1 行） | 解き方 |
| 2.5 | 1 回だけ読む | ManifestImport | 鍵の `BTreeSet` の重複排除 | 読み込み |
| 3.1 | 全コマとコマの待ち | ImportBinder・TableImport | `ImportSheet` | 展開 |
| 3.2 | 冒頭の待ちの後に 1 枚目・以後コマの待ち | TableImport | 展開の表 | 展開・状態 |
| 3.3 | 丸めない・遅れは追いつく | TableImport・既存の `frame_at`／`always_at` | 経過からの純関数 | 状態 |
| 3.4 | interval だけで決め回数を使わない | TableImport | 引き金は animation の `LoopTrigger`・`laps: None` | 展開 |
| 3.5 | `always` の 1 周＝冒頭の待ち＋全部のコマの待ち | TableImport | 印のコマ・`total_wait` | 状態 |
| 3.6 | `always` 以外は 1 回再生して待つ | TableImport・既存の再生 | `frame_at`・`FinishedResidual` | 状態 |
| 3.7 | 終わった後・2 周目・次の pattern の待ちは最後のコマ | TableImport・既存の再生 | `FinishedResidual`・`always_at` の前の周 | 状態 |
| 3.8 | ほかの animation と並べて動かす | 既存の欄（animation ごと） | `PatternState` | — |
| 3.9 | element定義と `import` は別々の動き | TableImport | 子の時計（`PartKey::Film`）と animation の再生は別 | — |
| 3.10 | 複数の `import`（別の animation）は別々 | TableImport | animation ごとの再生 | — |
| 4.1 | X,Y・`overlay` | ImportCell・PlanImport | `ImportFrame`・`import_op` | — |
| 4.2 | 重なりの順は animation の番号の順 | PlanImport | `push_bind_layer` の合流 | — |
| 4.3 | 始まる前・1 周目の冒頭の待ちは描かない | TableImport・AlwaysRest | `Pending`・`ImportRest::Nothing` | 状態 |
| 4.4 | 画面・`dump_surface`・書き出し・クリックの透過が同じ | PlanImport・AlwaysRest | 同じ `DrawPlan` | — |
| 4.5 | 外形に数える（`always`・`bind`）・SSP との違い | ExtentImport・CompatDoc | `plan_extent` の腕 | — |
| 4.6 | バルーンの面も同じ | ImportBinder（面の種類で分けない） | `bind_atlas` | — |
| 5.1 | 無い・読めないは記録して飛ばす | ImportBinder・TableImport | `ImportIssueKind::NotBaked` | 解き方 |
| 5.2 | 1 枚だけの絵は描かずに記録 | StillOriginFacts・ImportBinder | `ImportIssueKind::NotAnimated` | 解き方 |
| 5.3 | 動く GIF は 1 枚目を 1 コマ・記録 | GifProbe・StillOriginFacts・ImportBinder | `StillOrigin::AnimatedGif`・`FirstFrameOnly(AnimatedGif)` | 解き方 |
| 5.4 | 混在は番号の順の 1 本の列 | TableImport | 印のコマ（最後のコマの待ちを次の pattern定義の前に置く） | 展開 |
| 5.5 | 複数の `import` は 1 つずつ | TableImport | 同上 | 展開 |
| 5.6 | 記録は読み込みのとき 1 件 1 行 | TableImport | `warn_issues`（表を作るとき） | 読み込み |
| 6.1 | 待ち 0 は 0 のまま | TableImport・既存の子の表 | 待ちを置き換えない | 展開 |
| 6.2 | 経過から求め、待ち 0 のコマは飛ばす | 既存の `current_frame_index`・AlwaysRest | 後ろが勝つ | 状態 |
| 6.3 | element定義と取り込んだ絵の両方 | ZeroDelayTests | 子の表・展開の表 | — |
| 6.4 | 手書きの `always` の経過 0 は不変 | AlwaysRest | `import` を含まない animation は `rest_pattern` のまま | — |
| 6.5 | 画面と書き出しで同じ | AlwaysRest・既存の `FilmSheet::rest` | 経過 0 の答え | — |
| 6.6 | SSP の 100ms を採らず §8 に記す | CompatDoc | — | — |
| 7.1 | 回数を使わない／守るを §8 に並べる | CompatDoc | — | — |
| 7.2 | 混在・外形・終わった後・1 枚・GIF・待ち 0 を §8 に | CompatDoc | — | — |
| 7.3 | 網羅台帳の `import` の行 | LedgerRow | `assets.toml` | — |
| 8.1 | 判断の分岐ごとにテスト | 各テストのファイル | — | — |
| 8.2 | 注入の時刻 | LooperImportTests | `LoopRuntime` の注入の時刻 | — |
| 8.3 | 画素の檻 | PlanImportTests | 今の `plan_*_tests` の檻 | — |
| 8.4 | `import` を使わないシェルは同じ画素 | 今のテスト一式・PlanImportTests | — | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| PatternWordImport | parsers | 語 `import` を見分ける | 1.1, 1.3, 1.5, 1.6 | — | Service |
| ManifestImport | atlas | `import` の画像を焼く鍵に足す | 2.1, 2.2, 2.3, 2.5 | PatternWordImport (P0) | Service |
| GifProbe | atlas | 動く GIF を見出しで見分ける | 5.3 | WIC 腕 (P1) | Service |
| StillOriginFacts | atlas | 動く絵を 1 枚で読んだ事実 | 2.4, 5.2, 5.3 | GifProbe (P0) | State |
| ImportBinder | compose | `import` の行を絵のコマの列へ解く | 1.1, 1.4, 2.2, 2.4, 3.1, 4.6, 5.1, 5.2, 5.3 | AtlasTable (P0)・`film::check` (P1) | Service, State |
| AlwaysRest | compose | `always` の経過 0 の答えの 1 本 | 4.3, 4.4, 6.2, 6.4, 6.5 | ImportBinder (P0) | Service |
| ImportCell | compose | 位置つきの絵の欄 | 4.1 | — | State |
| PlanImport | compose | 取り込んだ絵を `BlitOp` にする | 4.1, 4.2, 4.4 | ImportCell (P0)・AlwaysRest (P0) | Service |
| ExtentImport | compose | 取り込んだ絵を外形に数える | 4.5 | ImportBinder (P0) | Service |
| TableImport | seriko | `import` の行をコマの列へ広げ、記録を出す | 1.2, 1.4, 3.1〜3.10, 4.3, 5.1, 5.4, 5.5, 5.6, 6.1 | ImportBinder (P0)・`check_calls` (P0) | Batch |
| FrameWriter | seriko | 絵を指すコマを欄へ書く | 3.2, 3.7, 4.1 | ImportCell (P0) | Service |
| CompatDoc・LedgerRow | doc | 決めの記録 | 4.5, 6.6, 7.1, 7.2, 7.3 | — | — |

### parsers

#### PatternWordImport

| Field | Detail |
|-------|--------|
| Intent | 描画メソッドの語 `import` を `PatternWord::Import` として見分ける |
| Requirements | 1.1, 1.3, 1.5, 1.6 |

**Responsibilities & Constraints**

- `pattern_word` の表に `"import" => PatternWord::Import` を足す。綴りの比べ方は `canonical_method_name` のまま（1.5）。
- `PatternWord::Import` は「欄 2 がサーフェスの番号でない語」なので、今の 5 か所の門（`!= PatternWord::Draw`）と `shape_issues` の `undrawn` の判定は、コードを変えずに `import` を外す（1.1・1.6）。
- `Pattern` の形は変えない。`target` が欄 2 の原文、`wait`・`x`・`y` は今の読み方（1.2・1.3）。

```rust
pub enum PatternWord {
    Draw,
    Start, Stop, AlternativeStart, AlternativeStop, ParallelStart, ParallelStop, Insert, Move,
    /// `import`: 欄 2 は画像のファイル名（サーフェスの番号でも animation の番号でもない）。
    Import,
}
```

**Implementation Notes**

- Integration: `PatternWord` を網羅で `match` する 3 か所（seriko の `table_calls.rs` の `loop_frame`・`check_calls`、compose の `pattern_word.rs` の `call_targets`）はコンパイラが知らせる。`call_targets` の `Import` の腕は空の相手（呼ぶ相手の無い語）を返す。`bind_steps.rs` は `_ => None` で着せ替えの手順に入れない（取り込んだ絵は始まる前に描かない＝4.3）。
- Validation: 大文字・`-`・`_` 混じり（`Import`・`im-port`）も `Import`、`imports` は `Draw`。
- Risks: 無し（語の追加だけ）。

### atlas

#### ManifestImport

| Field | Detail |
|-------|--------|
| Intent | `import` の欄 2 を element定義のファイル名と同じ鍵で焼く一覧に足す |
| Requirements | 2.1, 2.2, 2.3, 2.5 |

**Responsibilities & Constraints**

- `ManifestDeriver::derive` が、全部の面の全部の animation の pattern定義で `pattern_word == Import` かつ `target` が空でないものの `target` を、`(SetId, target の原文)` で鍵の集合へ足す（element定義の `path` と同じ集合・同じ比べ方＝2.2・2.5）。
- 焼く道（デコード・3 つの上限・動く絵の全コマ・1 枚へ縮める道・記録）は鍵ごとに今のまま効く（2.3）。
- バルーンの面も同じ `SurfaceSet` を通る（4.6）。

##### Service Interface

```rust
impl ManifestDeriver {
    /// 全セットの全部の面の element パスと `import` の画像のファイル名を重複なく列挙する。
    pub(crate) fn derive(&self, sets: &[SurfaceSet<'_>]) -> Manifest;
}
```

- Postconditions: `import` の欄 2 が空の行は鍵を足さない。同じファイル名は 1 つの鍵。

#### GifProbe

| Field | Detail |
|-------|--------|
| Intent | ファイルが 2 枚以上のコマを持つ GIF かを見出しで答える |
| Requirements | 5.3 |

**Responsibilities & Constraints**

- `sniff::is_animated_gif(reader) -> bool`: 署名 `GIF87a`／`GIF89a`・論理画面の記述・大域の色の表を飛ばし、拡張のブロック（`0x21`）と画像の記述（`0x2C`・局所の色の表・LZW のデータの副ブロック）を数えながら進み、画像の記述が 2 つ目に着いたら真。終わり（`0x3B`）・長さがファイルを越える・知らない札のときはそこで止めて、それまでの数で答える。画素は解かない（今の `sniff` と同じ規律）。
- デコードの口: `ElementDecoder::probe_animated_gif(&self, path: &Path) -> bool`（既定 `false`）。WIC 腕が `sniff::is_animated_gif` を呼ぶ。`MemoryDecoder` は登録で答える（テストの腕）。

#### StillOriginFacts

| Field | Detail |
|-------|--------|
| Intent | 1 枚で焼いた絵が「元は動く絵だった」ことを索引表に残す |
| Requirements | 2.4, 5.2, 5.3 |

##### State Management

```rust
/// 1 枚で焼いた絵の出どころ（ふつうの 1 枚の絵は表に載らない）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StillOrigin {
    /// コマが 2 枚以上の GIF（areka は動く GIF を動かさない）。
    AnimatedGif,
    /// 動く APNG・WebP を、上限越えか読めないコマのために 1 枚目だけで読んだ。
    Reduced,
}

impl AtlasTable {
    /// 【構築時のみ】1 枚で焼いた絵の出どころ。ふつうの 1 枚の絵・動く絵の親は `None`。
    pub fn still_origin(&self, id: ElementId) -> Option<StillOrigin>;
    /// 出どころの表を足す（`bake` の入口・テストの入口）。
    pub fn with_still_origins(self, origins: Vec<(ElementId, StillOrigin)>) -> Self;
}
```

- `animated::load` は 1 枚へ縮めた道を `Loaded::Reduced(DecodedImage)` で返し、`bake_core` は `Still` と同じに焼いてから `(final_id, Reduced)` を積む。`still` の道では `decoder.probe_animated_gif(path)` が真なら `(final_id, AnimatedGif)` を積む。`asis` 用の絵には積まない（`import` は `overlay` で描く）。
- 記録は今のまま（上限越え・読めないコマの `warn!` は焼く側が 1 行）。

### compose

#### ImportBinder（`import.rs`）

| Field | Detail |
|-------|--------|
| Intent | 束縛のときに `import` の行を 1 度だけ絵のコマの列へ解き、読めなかった行の理由と `always` の経過 0 の答えを持つ |
| Requirements | 1.1, 1.4, 2.2, 2.4, 3.1, 4.6, 5.1, 5.2, 5.3 |

**Responsibilities & Constraints**

- `bind_imports(world: &mut World, atlas: &AtlasTable, set: SetId)` を `EmoWorld::bind_atlas` の `film::decompose` の後・外形の前に 1 度だけ呼ぶ。面の種類（シェル・バルーン）で分けない（4.6）。
- 面の番号の昇順・animation の書いた順・pattern定義の書いた順に `import` の行をなめ、上の「`import` の行 1 つの解き方」の図のとおりに解く。
- 動く絵の検査は `film::check` を呼ぶ（element定義の動く絵と同じ検査）。
- 同じ画像の絵のコマの列は親の絵の番号ごとに 1 つ（`sheets`）。行ごとの表（`rows`）は親の番号か理由を持つ。動きの状態は持たない（動きは seriko の animation の再生が持つ＝3.9・3.10）。
- `import` を 1 行でも含む `always` の animation について、経過 0 の答え（`ImportRest`）を同じ時に求めて持つ（AlwaysRest が引く）。
- 記録は出さない（面の表はスコープの数だけ組まれる）。事実を値で返し、記録は seriko の表が出す。

##### State Management

```rust
/// `import` の行の位置（面の番号, animation の番号, animation の中の書いた位置）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ImportKey { pub surface: u32, pub animation: u32, pub position: usize }

/// 取り込んだ絵のコマの列（親の絵 1 つに 1 つ）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportSheet {
    /// 記録に出す相対パス。
    pub path: String,
    /// コマの絵の番号（`ElementId` の値）。1 枚以上。`frames[0]` は親。
    pub frames: Vec<u32>,
    /// コマごとの「出しておく時間」（ミリ秒・0 は 0 のまま）。`frames` と同じ長さ。1 コマなら `[0]`。
    pub delays_ms: Vec<u32>,
    /// 全部のコマに共通の原寸（幅, 高さ）。
    pub original: (u32, u32),
}

/// 記録の要る行の理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportIssueKind {
    /// 欄 2 が空（描かない）。
    EmptyName,
    /// 焼けていない＝ファイルが無いか画像として読めない（描かない・読めなかった理由は焼く側の記録の同じパスの行）。
    NotBaked,
    /// 1 枚だけの絵（描かない）。
    NotAnimated,
    /// 動く絵として扱えないので 1 枚目を 1 コマで描く。
    FirstFrameOnly(FirstFrameReason),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstFrameReason {
    AnimatedGif,
    /// コマの並びが約束と違う（`FilmSkipReason::BrokenFrames` と同じ検査）。
    BrokenFrames,
    /// 待ちの合計が 0（`FilmSkipReason::ZeroTotalDelay` と同じ検査）。
    ZeroTotalDelay,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImportIssue { pub key: ImportKey, pub pattern: u32, pub path: String, pub kind: ImportIssueKind }

/// 行の解き方。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportUse {
    /// `sheets` の親の絵の番号。
    Sheet(u32),
    /// 描かない（理由は `issues`）。
    Skipped,
}

/// `import` を含む `always` の経過 0 の答え。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ImportRest {
    /// 何も描かない（1 周目の冒頭の待ち・描くコマがまだ無い）。
    Nothing,
    /// animation の中の書いた位置の pattern定義（今までの経過 0 の pattern と同じ扱い）。
    Pattern(usize),
    /// 取り込んだ絵のコマ。
    Picture(ImportFrame),
}

/// 面の表 1 つぶんの取り込んだ絵（`import` の行が無ければ空）。
#[derive(Debug, Default, Resource)]
pub struct ImportTable {
    pub(crate) rows: BTreeMap<ImportKey, ImportUse>,
    pub(crate) sheets: BTreeMap<u32, ImportSheet>,
    pub(crate) rests: BTreeMap<(u32, u32), ImportRest>,
    /// 面の番号 → animation の書いた順 → pattern の書いた順。
    pub(crate) issues: Vec<ImportIssue>,
}

impl ImportTable {
    pub fn row(&self, key: ImportKey) -> Option<ImportUse>;
    pub fn sheet(&self, parent: u32) -> Option<&ImportSheet>;
    pub fn rest(&self, surface: u32, animation: u32) -> Option<ImportRest>;
    pub fn issues(&self) -> &[ImportIssue];
    /// `import` の行を 1 つでも含む animation か。
    pub fn has_imports(&self, surface: u32, animation: u32) -> bool;
}

impl EmoWorld {
    /// 取り込んだ絵の表（`bind_atlas` の前・`import` の無いシェルでは空の表）。
    pub fn import_table(&self) -> &ImportTable;
}
```

- Invariants: `rows` の `Sheet(p)` の `p` は必ず `sheets` に在る。`sheets` の `frames` は全部 `AtlasTable` の内。`FirstFrameOnly` の行は 1 コマの列を指す。`EmptyName`・`NotBaked`・`NotAnimated` の行は `Skipped`。
- `ImportRest` の求め方（compose の規則・束縛のとき 1 度）: pattern定義を（番号, 書いた位置）の昇順に並べ、時刻 0 のあいだ「最後の候補」を更新しながら進む。ふつうの pattern定義は待ち（書いたまま）が 0 なら候補、0 より大きければ止める。`import` の行は冒頭の待ちが 0 より大きければ止める。0 なら 1 枚目が候補、以後 `delays[k−1]` が 0 のあいだ k 枚目が候補、0 より大きい待ちに着いたら止める。全部のコマを過ぎたら最後の待ちが 0 より大きければ止める。飛ばす行は候補を変えない。最後の候補が無ければ `Nothing`。

**Implementation Notes**

- Integration: 子への分解（`film::decompose`）は element定義の画像だけを替えるので、`import` が名指しする画像が element定義にも在っても `ImportBinder` の答えは変わらない（`atlas.animation` を直に引く）。
- Validation: `import_tests.rs` が図の 9 つの枝を 1 本ずつ固定する。
- Risks: `ImportRest` の規則は seriko の `always_visible(…, 0)` と別の実装になる（`rest_index` と同じ前例）。突き合わせのテストを seriko の `table_import_tests.rs` に置く。

#### AlwaysRest（`nesting.rs`）

| Field | Detail |
|-------|--------|
| Intent | `always` の経過 0 の答えを 1 本の関数で返す |
| Requirements | 4.3, 4.4, 6.2, 6.4, 6.5 |

##### Service Interface

```rust
/// `always` の animation の経過 0 に描くもの。
pub(crate) enum RestTarget<'a> {
    /// pattern定義（番号が負・描画メソッドが動くかは呼び手が見る）。
    Pattern(&'a Pattern),
    /// 取り込んだ絵のコマ。
    Picture(ImportFrame),
}

/// `import` を含む animation は `ImportTable` の答え、含まない animation は今の [`rest_pattern`]。
pub(crate) fn always_rest<'a>(world: &'a EmoWorld, surface: u32, anim: &'a Animation) -> Option<RestTarget<'a>>;
```

- 呼び手は 2 つ: `NestTable::from_world` の `always_rest` の辺（`Pattern` で番号が面のものだけ）と `plan_always.rs` の `always_rest_target`（合成）。今 `rest_pattern` を直に呼ぶのはこの 2 か所だけなので、2 か所を `always_rest` に替える。
- `import` を含まない animation では答えが今と同じ（6.4・8.4）。

#### ImportCell（`pattern.rs`）

| Field | Detail |
|-------|--------|
| Intent | 欄に「位置つきの取り込んだ絵のコマ」を載せる |
| Requirements | 4.1 |

##### State Management

```rust
/// 取り込んだ絵のコマ 1 枚（描き方は `overlay`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImportFrame {
    /// 絵の番号（`ElementId` の値）。
    pub picture: u32,
    /// コマの左上の X（段の位置からのずれ）。
    pub x: i64,
    /// コマの左上の Y。
    pub y: i64,
}

enum Slot { Frame(PatternFrame), Import(ImportFrame), Blank }

pub enum Cell<'a> {
    Rest,
    Frame(&'a PatternFrame),
    Picture(u32),
    /// 取り込んだ絵のコマ。
    Imported(ImportFrame),
    Blank,
}

impl PatternState {
    pub fn set_import(&mut self, animation_id: u32, frame: ImportFrame);
    pub fn set_part_import(&mut self, surface_id: u32, animation_id: u32, frame: ImportFrame);
    /// この段の欄にコマ（サーフェスを指すコマか取り込んだ絵のコマ）を持つ animation の番号（昇順）。
    pub fn drawn_ids(&self, part: Option<u32>) -> impl Iterator<Item = u32> + '_;
}
```

- `Slot::Import` は一番上の欄と部品の欄に載る。`iter()`・`part()`・`get()`・`part_get()` は今のまま「サーフェスを指すコマ」だけを返す（見える部品の辺はサーフェスを指すコマだけから作る）。`cells()` は `Cell::Imported` も返す。
- `BTreeMap` の昇順で `Eq` が安定する性質は変わらない（`ComposeKey` の決定論）。

#### PlanImport（`plan.rs`・`plan_always.rs`）

| Field | Detail |
|-------|--------|
| Intent | 取り込んだ絵のコマと経過 0 の取り込んだ絵を `BlitOp` 1 つにする |
| Requirements | 4.1, 4.2, 4.4 |

##### Service Interface

```rust
/// 取り込んだ絵のコマを段の位置＋ (x, y) に `overlay` で置く命令。全透明の絵は命令にしない。
pub(crate) fn import_op(atlas: &AtlasTable, frame: ImportFrame, offset: (i64, i64)) -> Option<BlitOp>;

impl Level<'_> {
    /// この段の animation `id` の欄の読み（一番上は今までの欄、部品の段は部品の欄）。
    pub(crate) fn cell(&self, id: u32) -> Cell<'_>;
}
```

- `push_direct`: 欄が `Cell::Frame` なら今のまま。`Cell::Imported(f)` なら `Step::Op(import_op(..))` を積む。欄が空の `always` は `always_rest` の答えが `Pattern` なら今のまま、`Picture(f)` なら `import_op`。
- `push_bind_layer` の合流は `pattern.drawn_ids(..)` で取る（取り込んだ絵のコマを持つ animation も合流し、同じ animation-sort の規則で並ぶ＝4.2）。`bind+random` の門は今のまま。
- `bind_steps.rs` の「有効でコマの無い着せ替え」は `!matches!(level.cell(id), Cell::Frame(_) | Cell::Imported(_))` で読む。
- `BlitOp { element: ElementId(picture), transform: Transform::translate(offset.0 + x, offset.1 + y), method: ComposeMethod::Overlay }`。描く計画は画面・`dump_surface`・オフラインの書き出し・クリックの透過が読む今の 1 本（4.4）。

#### ExtentImport（`plan_extent.rs`）

| Field | Detail |
|-------|--------|
| Intent | `always`・`bind` の animation の `import` の行を、取り込んだ絵の原寸＋X,Y で外形に数える |
| Requirements | 4.5 |

- 今の母集合（`always` と純 `bind` は全部の pattern定義・`bind+random` は番号の最も小さい 1 つ）の中で、`pattern_word == Import` の行は `ImportTable` の行の `Sheet(p)` の `original` を pattern定義の X,Y に置いて `Outline::merge` する（動く絵の子の element と同じ 1 行）。`Skipped` は数えない。
- SSP は取り込んだ絵を数えず切る。この違いは §8 に記す（4.5・7.2）。

### seriko

#### TableImport（`table_import.rs`）

| Field | Detail |
|-------|--------|
| Intent | 再生表で `import` の行をコマの列へ広げ、`import` の記録を 1 件 1 行で出す |
| Requirements | 1.2, 1.4, 3.1〜3.10, 4.3, 5.1, 5.4, 5.5, 5.6, 6.1 |

##### Batch / Job Contract

- Trigger: `AnimationTable::from_world_and_films` が面ごとの表を作り、`check_calls` を通した直後に 1 度。
- Input / validation: 表の各 animation のコマは pattern定義の番号の昇順に 1 対 1 で並んでいる（`loop_frame` の `Import` の腕は「冒頭の待ちを持つ働きのコマ」を置く）。`world.import_table().has_imports(surface, animation)` が真の animation だけを触る。
- Output: 上の「再生表での展開」の表のとおりに置き換えたコマの列。
- 周期の判定の置き場所: 今の `table.rs` は `check_calls` より前（340〜355 行）で、展開する前のコマの列の待ちの合計が 0 の `always` を `warn!` して落とす。これでは冒頭の待ちが 0 の `import`（`import,anim.png,0,0,0`）を含む `always` が展開まで届かない。待ちの合計 0 の判定と `LoopTrigger::Always` を作る所は、展開の後の 1 か所へ移し、置き換えた後の `total_wait`（印のコマを含む）で決める。周期が 0 なら今の縮退ガードと同じ `warn!` で採らない。`import` を含まない animation の答えは今と同じ（判定の材料が同じコマの列なので）。
- 記録: `warn_issues(world)` が `ImportTable::issues` を 1 件 1 行の `warn!` にする（`surface_id`・`animation_id`・`pattern`・`path`・`reason`）。文言の例: 欄 2 が空「seriko table: import のファイル名が無いので描かない」、焼けていない「seriko table: import の画像が無いか読めないので描かない」、1 枚だけ「seriko table: import の画像が動く絵でないので描かない」、1 枚目だけ「seriko table: import の画像を動く絵として扱えないので 1 枚目を 1 コマで描く」。表を作るのは読み込みにつき 1 度なので、刻みや合成のたびには出ない（5.6）。
- Idempotency: 同じ `EmoWorld` から作る表は毎回同じ。

```rust
/// 面ごとの表の `import` の行をコマの列へ広げる（`check_calls` の後に 1 度）。
pub(crate) fn expand(world: &EmoWorld, table: &mut BTreeMap<u32, Vec<LoopAnimation>>);
/// 取り込んだ絵の表の記録の要る行を 1 件 1 行の `warn!` にする。
pub(crate) fn warn_issues(world: &EmoWorld);
```

**Implementation Notes**

- Integration: 引き金・抽選・`runonce`／`periodic`／`talk`・`-1`・`FinishedResidual`・遅れの追いつき・抽選の対象から外す 2 か所は animation の今の仕組みのまま効く（3.3〜3.8）。`laps` は手書きの `always` と同じ `None`（3.4）。部品の組み直しの段は触らない（`import` は新しい時計を作らない）。
- Validation: `table_import_tests.rs` が混在・複数・1 コマ・飛ばす・印のコマ・待ち 0・周期を、`looper_import_tests.rs` が注入の時刻で interval ごとの進みを固定する。
- Risks: 8 語の検査（`check_calls`）はコマの添字を pattern定義の位置で引くので、展開は必ずその後に置く（順を変えると添字がずれる）。
- `check_calls` の腕の順: `PatternWord::Import` の腕は `_ if is_bind(a)` の腕より前に置く。後ろに置くと、純 `bind` の中の `import` が誤った `warn!` と一緒に働きのコマにされる。

#### FrameWriter（`looper.rs`・`looper_calls.rs`・`parts.rs`・`timeline.rs`）

| Field | Detail |
|-------|--------|
| Intent | 絵を指すコマ（`picture: Some`）を取り込んだ絵の欄へ書き、止めるコマと取り違えない |
| Requirements | 3.2, 3.7, 4.1 |

##### Service Interface

```rust
/// 表の描くコマ 1 枚を欄へ書く（一番上は `part` が `None`）。絵を指すコマは取り込んだ絵の欄、
/// サーフェスを指すコマは今までの欄。
pub(crate) fn put_frame(pattern: &mut PatternState, part: Option<u32>, animation_id: u32, f: &LoopFrame);
```

- `pattern_frame` の呼び手 3 か所（`looper_calls.rs` の `put_visible`・`put_top_always`、`parts.rs` の `write` の `PartKey::Surface` の腕）を `put_frame` に替える。`PartKey::Film` の腕は今のまま `set_film`。
- `retain_cells` は `Cell::Imported` を残すものに数える。
- 「止めるコマ」の判定は 1 つの関数 `is_stop_frame(f: &LoopFrame) -> bool`（`f.act == FrameAct::Draw && f.picture.is_none() && f.surface_id < 0`）にまとめ、`timeline::stop_frame` と `calls.rs` の `next_due`（今は `FrameAct::Draw if f.surface_id < 0 && !repeats => break`）の両方から呼ぶ。絵を指すコマの `surface_id: -1` は止めない。`next_due` が絵を指すコマで数えるのを打ち切ると、`always` 以外の animation で後ろの `start`・`stop`・`move` などが記録も無く捨てられる（5.4 に反する）。動く絵の子は `always_at` だけを通るので今の答えは変わらない。

### doc

#### CompatDoc・LedgerRow

- `doc/COMPAT_ARCHITECTURE.md` §8 に `import` の行を足す: ①`import` はファイルの繰り返し回数を使わず interval だけで回る／element定義の動く絵は回数を守る（並べて書く・7.1）②混在と複数の `import` は番号の順の 1 本の列・`import` 1 つの長さは冒頭の待ち＋全部のコマの待ち（最後のコマを含む）③外形に数える（SSP は数えず切る）④終わった後・2 周目の冒頭の待ち・次の pattern定義の待ちの間は最後のコマを残す ⑤1 枚だけの絵は描かずに記録（SSP と同じ）・動く GIF は 1 枚目を 1 コマで描いて記録（SSP は動かす）⑥待ち 0 のコマは描かずに飛ばす（SSP 2.9.23 は待ち 0 のコマだけを 100ms 出す・正典 PNG 第 3 版 11.3.6.2 節）（7.2・6.6）。
- 網羅台帳 `assets.toml` の `import` の行: `status` を着地後の実際の振る舞い（描く）に、`owner` を `animated-image-import` に、備考に記録と動く GIF の注記を書く（7.3）。

## Data Models

### Domain Model

```mermaid
graph LR
    Pattern[Pattern import row] --> Key[ImportKey]
    Key --> Use[ImportUse]
    Use --> Sheet[ImportSheet]
    Sheet --> Atlas[AtlasTable frames]
    Use --> Issue[ImportIssue]
    Key --> Frames[LoopFrame picture frames]
    Frames --> Cell[Cell Imported]
    Cell --> Op[BlitOp]
```

- 集約は「面の表 1 つ」（`EmoWorld`）。`ImportTable` は束縛の一度きりで作られ、以後は読むだけ。
- 同じ画像は 1 つの `ImportSheet`（2.5）。動きの状態は `ImportTable` に無く、animation の再生と欄にある（3.9・3.10）。
- 行の鍵は `(面の番号, animation の番号, 書いた位置)` の組で、文字列へ連結しない。

## Error Handling

### Error Strategy

- どの失敗もその pattern定義だけを描かず、同じサーフェスのほかの絵とアニメーションは今までどおり描く（1.4・5.1・5.2）。panic しない。
- 記録は表を作るときに 1 件 1 行の `warn!`。合成は記録を出さない（欄の絵の番号が表に無いなど起きないはずの道は `debug!`・前提の崩れは `error!`＝`film_op` と同じ規律）。

### Error Categories and Responses

| 場合 | 振る舞い | 記録 |
|---|---|---|
| 欄 2 が空 | 描かない（冒頭の待ちを持つ働きのコマ） | `warn!`（面・animation・pattern・「ファイル名が無い」） |
| ファイルが無い・読めない | 描かない | 焼く側の今の `error!`（パス・読めなかった理由）＋`warn!`（面・animation・pattern・パス） |
| 1 枚だけの絵 | 描かない | `warn!`（「動く絵でない」） |
| 動く GIF | 1 枚目を 1 コマで描く | `warn!`（「1 枚目だけ」・GIF） |
| 動く絵が上限を超えた・コマが読めない | 1 枚目を 1 コマで描く（element定義と同じ） | 焼く側の今の `warn!` の 1 行だけ |
| コマの並びが壊れている・待ちの合計が 0 | 1 枚目を 1 コマで描く（element定義の子と同じ検査） | `warn!`（理由つき） |
| 全透明のコマ | 命令にしない（今の全透明の絵と同じ） | 焼く側の今の記録 |

### Monitoring

- 記録の欄は `surface_id`・`animation_id`・`pattern`・`path`・`reason`（logging.md の構造化の欄）。

## Testing Strategy

### Unit Tests

- `pattern_word` が `import`・`Import`・`im_port` を `Import`、`imports` を `Draw` に分ける。ほかの 8 語の答えは変わらない（1.3・1.5）。
- `ManifestDeriver::derive` が `import` だけが名指しする画像を鍵に足し、element定義と同じファイル名を 1 つの鍵にし、欄 2 が空の行を足さない（2.1・2.2・2.5）。
- `sniff::is_animated_gif` が 2 コマの GIF を真、1 コマの GIF・PNG・切れた GIF を偽にする（5.3）。`bake` が上限越えの APNG に `Reduced`、2 コマの GIF に `AnimatedGif` を付け、1 枚の PNG に付けない（2.4・5.2・5.3）。
- `bind_imports` の 9 つの枝（空・焼けていない・動く絵・壊れたコマ・待ちの合計 0・GIF・`Reduced`・1 枚の絵・同じ画像を 2 行で使う）と `ImportRest` の求め方（冒頭の待ち 0／100・1 枚目の待ち 0・混在の先頭が `import`）（1.4・3.1・5.1〜5.3）。
- `table_import::expand` の展開（冒頭の待ち・印のコマ・1 コマ・飛ばす行・混在・複数の `import`・周期＝冒頭の待ち＋全部のコマの待ち）と、`ImportRest` と `always_visible(…, 0)` の突き合わせ（3.2・3.5・5.4・5.5）。`stop_frame` と `next_due` が絵を指すコマで止まらない（`always` 以外の animation で `import` の後ろの `start` が捨てられない）。冒頭の待ち 0 の `import` だけの `always` が落ちずに回る。純 `bind` の中の `import` が `bind` の腕の `warn!` を出さない。

### Integration Tests

- `looper_import_tests.rs`（注入の時刻）: `always` の `import,anim.png,100,8,0`（赤 100・緑 100・青 100ms）が 50→何も無し・150→赤・250→緑・350→青・450→青・550→赤（research.md 8.1 の SSP の測りと同じ点）。`runonce` は 2000 で青を残す。`random` は 1 回再生して次の抽選を待つ。`-1` で消える。刻みが 1 周分遅れても経過の時刻のコマになる（3.2〜3.7・8.2）。
- 混在 `import,anim.png,100,8,0`・`overlay,104,100,8,0` が 250→緑・450→青・550→黄、複数の `import` は 2 つ目が 1 つ目の後（5.4・5.5）。
- 同じ画像を element定義と `import` で使い、子の時計と animation の再生が別々のコマを出す（3.9）。別々の animation の 2 つの `import` が別々に進む（3.10）。
- 部品の面（element定義で置いたサーフェス）の中の `import` が部品の欄に載り、同じ画素で描かれる。

### Pixel Tests（`plan_import_tests.rs`・`film_zero_delay_tests.rs`）

- 取り込んだ絵のコマが X,Y に `overlay` で重なり、animation の番号の順に重なる（4.1・4.2・8.3）。
- 1 周目の冒頭の待ちの間（欄が空の `always`・オフラインの書き出しと同じ道）は描かない（4.3）。冒頭の待ち 0・1 枚目の待ち 0 の `import` の経過 0 は 2 枚目（6.2・6.3）。
- element定義の「赤 0・緑 100・青 100ms」の動く絵が経過 0・50 で緑、100・150 で青、200 で緑（赤はどの時刻にも出ない）、欄が空（書き出し）と seriko の欄の答えが同じ（6.1〜6.3・6.5）。手書きの `always` の経過 0 は今のテストのまま（6.4）。
- 外形: `always` の `import,anim.png,100,12,0` で 16×8 の土台が 20×8 になる。`runonce` の `import` は数えない（4.5）。
- `import` を使わないシェルの今の画素のテスト一式が通る（8.4）。

## Performance & Scalability

- 束縛のとき: `import` の行の数だけ `resolve` を 1 回。毎フレームの道に足すのは欄の読み 1 つと `BlitOp` 1 つ（`film_op` と同じ量）。
- 展開したコマの数は絵のコマの枚数の上限（既定 1,024）に縛られる。経過 0 の答えは束縛のときに求めて持つので、合成のたびに並べ直さない。
- GIF の見分けは GIF の署名のファイルだけで、見出しのブロックを seek でたどる（画素を解かない）。

## 前提として置いたこと（設計の討議で確かめる）

1. **飛ばす行の時間**: 描かない `import` の行（空・焼けていない・1 枚だけの絵）は、冒頭の待ちを持つ働きのコマとして残し、前の描くコマを残す。後の pattern定義の時刻は、ファイルが在るかどうかでずれない。
2. **無い・読めないファイルの記録が 2 行になる**: 焼く側の今の `error!`（パスと読めなかった理由・ファイル 1 つに 1 行）は残し、取り込む側が `import` の行ごとに `warn!`（面・animation・pattern・パス）を足す。理由の中身は焼く側の行が持つ。
3. **純 `bind` の着せ替えの中の `import`**: 着せ替えの静的な手順（`bind_steps`）には入れない（始まる前は描かない＝4.3）。呼ばれて再生したときだけ描く。外形には数える（4.5 の母集合）。
4. **動く絵として扱えない動く絵**: 上限越え・読めないコマ（`Reduced`）・コマの並びの壊れ・待ちの合計 0 は、element定義と同じく 1 枚目を 1 コマで描く。上限越え・読めないコマは焼く側の 1 行だけ、壊れ・合計 0 は取り込む側が `warn!` を 1 行出す。
5. **最後のコマを出しておく時間**: 最後のコマと同じ絵の印のコマを 1 枚足して animation の長さに入れる（`LoopTrigger` と時刻の純関数を変えない）。
6. **動く GIF の見分け**: 焼く側に GIF の見出しの見分け（`probe_animated_gif`）を足す。C30 のウェーブの表の触るファイルに無い atlas の `decode*`・`table.rs`・`animated.rs`・`lib.rs`、compose の `world.rs`・`lib.rs`・`bind_steps.rs`、seriko の `table_calls.rs`・`timeline.rs`・`looper.rs`・`looper_calls.rs`・`parts.rs`・`lib_test_support.rs`、emo-present の `presenter/timing.rs` を触る（同じウェーブの 2 本はどれも触らない）。
7. **記録の場所**: `import` の記録は動く絵の子の記録と同じく、seriko の表を作るときに出す（束縛は読み込みの入口の `shape_issues` より後なので、`shape_issues` には載せない）。

## Supporting References

- 正典: ukadoc `descript_shell_surfaces` の `import`（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#import>）。PNG 第 3 版 11.3.6.2 節（fcTL の待ち）。WebP の RIFF container の ANMF（Frame Duration）。
- SSP 2.9.23 の測りと討議の決め: research.md 8 節。設計の段の調べと比べた案: research.md 9 節。

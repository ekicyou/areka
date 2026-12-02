# 設計: animated-image-import

## Overview

**Purpose**: シェルの `surfaces.txt` の pattern定義の描画メソッド `import`（`animation*.pattern*,import,ファイル名,ウエイトmsec,X,Y`）を、ukadoc の定義どおりに描けるようにする。取り込んだ動く絵（APNG・動く WebP）は、そのアニメーションの interval で始まり、冒頭の待ちの後にファイルのコマの待ちで進み、X,Y の位置に `overlay` で重なる。

**Users**: シェルの作者は、アニメーション専用の画像を element定義に並べずに、SERIKO の書き方だけで始まりと位置を決められる。利用者は、SSP 向けに書いたシェルの `import` の絵を areka でも見られる。

**Impact**: 読み手は `import` を語として見分ける（ファイル名は今も欄 2 の原文 `Pattern.target` に入っている）。焼く一覧は `import` の画像を鍵に足す。合成は束縛のときに `import` の行を「取り込んだ絵のコマの列」へ解く。時間の持ち主は 2 つに分かれる。pattern定義を番号の順に進む再生（`always`・抽選・`runonce`・呼ばれた着せ替えほか）では、seriko の再生表が `import` の行 1 つを絵を直接指すコマの列へ広げ、animation の今の時計がそのまま回す。止まった重ね（純 `bind` の着せ替え）の中の `import` の行は、動く絵の子と同じ「見えた時刻に生まれる部品の時計」を持つ子（取り込んだ絵の子）になる。

### Goals

- `import` の行を、ファイル名を保ったまま読み、サーフェス 0 と取り違えない（今 5 か所で漏れている辺を 1 か所の正本で閉じる）。
- `import` の画像を element定義の画像と同じ規則で焼き、3 つの上限を効かせる。
- 取り込んだ絵を、animation の 1 本のコマの列として、冒頭の待ち・コマの待ち・X,Y・`overlay` で描く。画面・`dump_surface`・オフラインの面の書き出し・クリックの透過が同じ合成の答えを読む。
- 着せ替えの中の `import` を、着せ替えが見えている間、見えた時刻から終わりなく回し、見えなくなったら描かず、また見えたらその時刻から数え直す。今の着せ替え（`import` を含まないもの）の見え方は変えない。
- 1 枚だけの絵を、冒頭の待ちの後に 1 コマのアニメーションとして記録なしで描く。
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
- 焼いた絵が「コマが 2 枚以上の GIF を 1 枚で読んだもの」かどうかの事実（`AtlasTable::is_animated_gif`）と、動く GIF の見分け（デコードの口 `probe_animated_gif`）。
- 束縛のときに作る「取り込んだ絵の表」（`ImportTable`: `import` の行ごとの絵のコマの列・記録の要る行の理由・`always` の経過 0 の答え・着せ替えの中の行の子の定義と経過 0 の答え）。
- `import` の行をコマの列へ広げる規則（冒頭の待ち・コマの待ち・最後のコマを出しておく時間）の 1 本の関数。再生表の展開と、取り込んだ絵の子の列の両方がこれを使う。
- 欄の新しい中身「取り込んだ絵のコマ」（`Slot::Import`・`Cell::Imported`・`ImportFrame`）と、それを描く合成の腕・外形の腕。
- 取り込んだ絵の子: 部品の鍵 `PartKey::Import(ImportKey)`・着せ替えの手順の段 `BindStep::Import`・入れ子の表の `bind_imports` と `visible_imports`・子の欄（`PatternState::set_import_child`）・seriko の子の表と、見えなくなったら捨てる時計の扱い。
- `import` の記録（欄 2 が空・焼けていない・1 枚目だけを描く）の文言と出す場所。
- 待ち 0 のコマを飛ばすことのテスト（element定義の動く絵・取り込んだ絵）。
- `doc/COMPAT_ARCHITECTURE.md` §8 の `import` の行と、網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の `import` の行。

### Out of Boundary

- 動く絵の子（`FilmSheet`・`PartKey::Film`・`film_op`）の作り方と見え方。取り込んだ絵の子は同じ部品の時計の仕組みに並ぶ別の種類の子で、動く絵の子の鍵・回数・時計の残し方は変えない。
- `LoopTrigger` の種類・抽選・`runonce`／`periodic`／`talk` の判定・部品の組み直し（`rebuild`）の 2 段の順。`rebuild` には、動く絵の子の後に取り込んだ絵の子を評価する数行だけを足す。
- 着せ替えの手順（`BindSteps`）の `Draw`・`Insert` の段と、差し込みの取り合い（`claim_inserts`）。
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
- `PatternState` の欄の種類が増える・`Cell` の腕が増える・`PartKey` の種類が増える（合成の覚えの鍵 `ComposeKey`・emo-present の perf の鍵・seriko の部品の時計の鍵）。
- 部品の時計の残し方（見えなくなったら捨てる時計の種類）が変わる。
- `ImportTable` の作り方（束縛の順: 束縛 → 子への分解 → 取り込んだ絵の表 → 外形）が変わる。
- `LoopFrame::picture` の意味（絵を指すコマは `surface_id` を読まない）が変わる。
- element定義ごとの変換の行列が入るとき（取り込んだ絵の置き方は今の `Transform::translate` の 1 本に乗るので、行列を足す spec が同じ所を通す）。

## Architecture

### Existing Architecture Analysis

- 読み手は欄 2 の原文を `Pattern.target` に持つ（`import,foo.png,100,10,20` なら `target = "foo.png"`・`wait = 100`・`x = 10`・`y = 20`）。`surface_id` は数でなければ 0。
- 「欄 2 がサーフェスの番号か」の門は `pattern_word(..) != PatternWord::Draw` の 5 か所（`plan_extent.rs`・`nesting.rs` の `pattern_edge`・`world.rs` の `dangling_pattern_targets`・`manifest.rs` の `bind_only_paths`・seriko の `table_calls.rs` の `loop_frame`）と `plan_issues.rs` の描かない語の判定。`import` は今 `Draw` に落ちる。
- 再生表の `LoopFrame` はすでに絵を直接指す口（`picture: Option<u32>`）を持つ（動く絵の子のコマ）。経過からコマを決める `current_frame_index`・`frame_at`・`always_at`・`always_visible` は純関数で、待ち 0 のコマは同じ時刻を共有して後ろが勝つ。
- 欄（`PatternState`）は一番上と部品の段で「サーフェスを指すコマ」しか運べない。絵を指す欄は動く絵の子の欄（`Cell::Picture`）だけで、位置を持たない。
- 束縛は `EmoWorld::bind_atlas` の 1 か所（束縛 → `film::decompose` → 外形の表）。着せ替えの手順（`BindSteps`）はそれより前の `EmoWorld::build` で作る。
- `always` の経過 0 は合成が定義から描く（欄が空のとき・オフラインの書き出し）。seriko は経過 0 と同じ答えを欄に載せない。
- 純 `bind` の着せ替えは時計を持たない止まった重ね。有効でコマの無い間、合成が `BindSteps` の全部の段を同時に積む（`push_bind_layer` → `push_direct` → `push_bind_contribution`）。呼ばれて再生しているとき（欄にコマが在るとき）だけ、そのコマが手順を置き換える。seriko の表では純 `bind` は `LoopTrigger::CallOnly`。
- 動く絵の子は、element定義の止まった重ねの中で動くものに部品の時計を持たせる形。見える子は `NestTable::visible_films`（一番上と見える部品の `films`）、時計は `PartClocks` の `PartKey::Film` の `always` で、評価の時刻（刻み・出来事の `refresh`）に生まれる。回数つきの時計は見えなくなったら捨て、終わりなしの時計は見えない間も残す（`drop_transient_where`）。鍵は絵 1 つに 1 つ。

### Architecture Pattern & Boundary Map

選んだ形は「束縛のときに `import` の行を絵のコマの列へ解き、時間はその行を持つ重ねの時間の持ち主に任せる」。絵の列の正本は合成の `ImportTable` に 1 つだけ置き、コマの列へ広げる規則も 1 本の関数（`table_import::row_frames`）だけにする。

- **pattern定義を番号の順に進む再生の中の `import`**（`always`・抽選・`runonce`・`periodic`・`talk`・呼ばれて再生する着せ替え）: 時間の持ち主は animation の時計。再生表が `import` の行をコマの列へ広げ、animation の今の再生が回す（research.md 9.2 の C 案）。
- **止まった重ね（純 `bind` の着せ替え）の中の `import`**: 重ねそのものは時計を持たないので、取り込んだ絵の子に部品の時計を持たせる（research.md 9.6 の A' 案）。子の列は上と同じ関数で作り、時計は動く絵の子と同じ `PartClocks` の `always` が、着せ替えが見えた時刻に生む。

**この分け方を選んだ理由**（research.md 9.6 で比べた）:

- 時刻の正本は 1 つの重ねに 1 つ。番号の順に進む再生では、`import` の行がいつ見えるかは「animation が始まった時刻＋前の pattern定義の待ちの和」で決まる（SERIKO の pattern定義は番号の順に、行ごとの「出す前に待つ時間」を数えて進む列で、`import` の欄 3 も同じ待ち）。ここに子の時計を足すと、親の再生の始まり・抽選の始め直し・`-1`・呼び出しの `stop`・遅れた刻みの追いつき・終わった後に残すコマのどれでも、子の時計を親に揃え続ける 2 つ目の正本になる。子の時刻は親の経過から引き算で決まるので、独立した状態ではない。だからコマの列へ広げる。
- 止まった重ねの中の動くものは、親に時計が無いので自分の時計が要る。これは `animated-image-playback` が element定義の動く絵に与えた形（見えた時刻に生まれる部品の時計を持つ子）そのもので、着せ替えの中の `import` も同じ形にそろえる。着せ替えの animation に時計を持たせて番号の順に進めると、着せ替えの全部の段を同時に重ねる今の意味が変わる（`import` の無い段まで順に出ることになる）ので採らない。
- 動く絵の子の鍵 `PartKey::Film` をそのまま使わない理由は 4 つで、どれも要件が求める違い: 鍵が絵 1 つに 1 つ（3.10・3.11 は行ごとに別の動き）・ファイルの回数を守る（3.4 は使わない）・冒頭の待ちが無い（3.2）・終わりなしの時計は見えない間も残る（3.6 は見えた時刻から数え直す）。仕組み（部品の時計・`always` の門・`rebuild`・見える子の列・絵を指す欄・`BlitOp`）は全部同じものを使い、違いは鍵の種類 `PartKey::Import` と、その鍵の時計を見えなくなったら捨てることだけに置く。

```mermaid
graph TB
    Reader[parsers pattern_word Import]
    Manifest[atlas manifest derive]
    Bake[atlas bake animated gif fact]
    Steps[compose BindSteps Import step]
    Bind[compose bind_atlas]
    Import[compose import ImportTable]
    Table[seriko AnimationTable]
    Expand[seriko table_import expand]
    Child[seriko import child animations]
    Play[seriko looper and parts]
    Clocks[seriko PartClocks import child clock]
    State[compose PatternState cells]
    Plan[compose plan push_direct and bind contribution]
    Rest[compose rest answers]
    Extent[compose plan_extent]
    Present[present draw plan]

    Reader --> Manifest
    Reader --> Steps
    Manifest --> Bake
    Bake --> Bind
    Bind --> Import
    Import --> Extent
    Import --> Rest
    Import --> Table
    Table --> Expand
    Table --> Child
    Expand --> Play
    Child --> Clocks
    Steps --> Clocks
    Play --> State
    Clocks --> State
    State --> Plan
    Steps --> Plan
    Rest --> Plan
    Plan --> Present
```

**Architecture Integration**:

- Selected pattern: 束縛のときの解決（一度きり）＋再生表での展開。今の「束縛は一度・毎フレームは O(1) の引き」と「seriko は表を作るときに写す」の 2 つの約束に乗る。
- Domain/feature boundaries: 絵を読んで事実にするのは atlas、絵のコマの列を決めるのは compose の `ImportTable`、時間の並びにするのは seriko の `table_import`、描くのは compose の `push_direct`。どの層も他の層の規則を写さない（経過 0 の答えだけは compose と seriko が同じ規則を別々に持ち、テストで突き合わせる＝`rest_index` の前例と同じ）。
- Existing patterns preserved: 1 か所の語の表（`pattern_word`）・束縛の一度きり（`bind_atlas`）・動く絵の検査（`film::check`）・絵を指すコマ（`LoopFrame::picture`）・経過からの純関数・止まった重ねの中で動くものは見えた時刻に生まれる部品の時計（動く絵の子）・記録は表を作るときに 1 回（動く絵の子の `FilmSkip` と同じ場所）。
- New components rationale: `ImportTable` は合成（経過 0・外形）と seriko（再生表・子の表）が同じ列を引くための唯一の正本。`ImportFrame` は位置を持つ絵の欄（動く絵の子の欄と取り込んだ絵の子の欄は、位置を element定義か着せ替えの段から取るので位置を持たない）。`is_animated_gif` は動く GIF の記録（5.3）を出すための atlas の事実（1 枚だけの絵と、上限越えなどで 1 枚へ縮めた動く絵は取り込む側の扱いが同じなので、分ける事実は持たない）。`PartKey::Import` は行ごとの別々の動き（3.10・3.11）と見えた時刻からの数え直し（3.6）を、動く絵の子の鍵と時計の残し方を変えずに持つための鍵。
- Steering compliance: GPU（D2D）の描く計画に `BlitOp` で入る（CPU の描く道を足さない）。イベント → 台本 → 再生の輪に何も足さない（ベースウェアに判断を足さない）。1 フレーム遅らせない（経過 0 は合成が定義から同じフレームで描き、子の時計は着せ替えが変わった出来事の時刻に `refresh` で生まれる）。記録の無い失敗の道を作らない。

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
│   ├── table.rs                 # is_animated_gif()・with_animated_gifs()
│   ├── lib.rs                   # bake_core が動く GIF の絵の番号を表に載せる
│   ├── decode.rs                # ElementDecoder::probe_animated_gif（既定 false）・MemoryDecoder の登録
│   ├── decode/sniff.rs          # GIF の見出しからコマが 2 枚以上かを答える
│   ├── decode/wic_arm.rs        # probe_animated_gif の本番の腕
│   ├── decode/sniff_tests.rs    # GIF の見分けのテスト（足す）
│   └── bake_animated_gif_tests.rs  # 新規: 動く GIF の事実の決定論のテスト
├── areka-emo-compose/src/
│   ├── pattern_word.rs          # call_targets に Import の腕（呼ぶ相手の無い語）
│   ├── import.rs                # 新規: ImportKey・ImportTable・ImportSheet・ImportIssue・ImportRest・ImportChild・bind_imports
│   ├── import_tests.rs          # 新規: 束縛の分岐（空・焼けていない・1 枚・GIF・上限・壊れたコマ・経過 0・子の経過 0）
│   ├── lib.rs                   # mod import と再公開
│   ├── world.rs                 # bind_atlas の順に bind_imports を足す・import_table()
│   ├── pattern.rs               # Slot::Import・Cell::Imported・ImportFrame・set_import・set_part_import・取り込んだ絵の子の欄・holds
│   ├── nesting.rs               # PartKey::Import・always_rest・bind_imports の列・visible_imports・② の門を holds で読む
│   ├── plan.rs                  # push_direct の Cell の腕・push_bind_layer の合流・Level::cell
│   ├── plan_always.rs           # import_op・import_child_op・always の経過 0 に取り込んだ絵を描く腕
│   ├── plan_extent.rs           # import の行を原寸＋X,Y で数える腕
│   ├── bind_steps.rs            # BindStep::Import・push_bind_contribution の腕・コマの判定を Level::cell で読む
│   ├── plan_import_tests.rs     # 新規: 画素・重なり・経過 0・外形・着せ替えの中の import・import を使わないシェルの不変
│   └── film_zero_delay_tests.rs # 新規: element定義の動く絵の待ち 0 のコマを飛ばす
├── areka-seriko/src/
│   ├── table.rs                 # 中のテストを table_tests.rs へ出す・8 語の検査の後に展開を呼ぶ・取り込んだ絵の子の表・part_animations の腕
│   ├── table_tests.rs           # 新規: table.rs の中のテストをそのまま移したもの
│   ├── table_import.rs          # 新規: row_frames（行 1 つの列）・expand・child_animations・import の記録
│   ├── table_import_tests.rs    # 新規: 展開の分岐（混在・複数・最後のコマ・待ち 0・空・子の列）
│   ├── table_calls.rs           # loop_frame と check_calls に Import の腕
│   ├── timeline.rs              # is_stop_frame（止めるコマの判定の 1 本）・stop_frame が使う
│   ├── calls.rs                 # next_due が is_stop_frame を使う
│   ├── looper.rs                # pattern_frame を put_frame（絵を指すコマは取り込んだ絵の欄へ）に替える
│   ├── looper_calls.rs          # put_visible・put_top_always が put_frame を使う
│   ├── state.rs                 # drop_residual_frames が holds で読む（取り込んだ絵のコマも外す）
│   ├── parts.rs                 # write・retain_cells・rebuild・見えなくなった子の時計を捨てる・moving_visible・Label
│   ├── parts_refresh.rs         # rebuild と drop_unseen_transient に見える子の列を渡す
│   ├── lib_test_support.rs      # Cell の腕・子の欄の読み
│   ├── looper_import_tests.rs   # 新規: 注入の時刻で interval ごとの進み・周期・終わった後・遅れ
│   └── parts_bind_import_tests.rs  # 新規: 着せ替えの中の import の子の時計（見えた時刻・繰り返し・数え直し）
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
- `crates/areka-emo-atlas/src/table.rs` — `AtlasTable::is_animated_gif`・`AtlasTable::with_animated_gifs` を足す（`new`・`with_frames` の呼び手は触らない）。
- `crates/areka-emo-atlas/src/lib.rs` — `bake_core` が静止画の道で動く GIF と分かった絵の番号を表に載せる。
- `crates/areka-emo-atlas/src/decode.rs`・`decode/sniff.rs`・`decode/wic_arm.rs` — `probe_animated_gif` の口と腕。
- `crates/areka-emo-compose/src/world.rs` — `bind_atlas` の順を「束縛 → 子への分解 → `import::bind_imports` → 外形」にし、`import_table()` を足す。
- `crates/areka-emo-compose/src/pattern.rs`・`nesting.rs`・`plan.rs`・`plan_always.rs`・`plan_extent.rs`・`bind_steps.rs` — 下の Components の契約どおり。
- `crates/areka-seriko/src/table.rs` — 573 行目からの `mod tests` を `table_tests.rs` へそのまま移す（中身を変えない・先にこれだけのコミット）。その後で、`check_calls` の後に `table_import::expand` を呼ぶ 1 行、動く絵の子の後に `table_import::child_animations` で取り込んだ絵の子の表を作る 1 行、`table_import::warn_issues` を呼ぶ 1 行を足し、`part_animations` に `PartKey::Import` の腕、`has_animated_parts` に子の表が空でないことを足す。
- `crates/areka-seriko/src/table_calls.rs`・`timeline.rs`・`calls.rs`・`state.rs`・`looper.rs`・`looper_calls.rs`・`parts.rs`・`parts_refresh.rs`・`lib_test_support.rs` — 下の Components の契約どおり。
- `crates/areka-emo-present/src/presenter/timing.rs` — `Cell::Imported` を混ぜる腕。
- `doc/COMPAT_ARCHITECTURE.md` §8・`doc/ukadoc-coverage/ledger/assets.toml` — Requirement 7 の行。

> `method.rs`・`film.rs`・`plan_issues.rs`・`world.rs` の `dangling_pattern_targets`・`shell_target.rs`・atlas の `animated.rs` は変えない（語の追加だけで正しくなる・`film::check` は呼ぶだけ・上限越えなどで 1 枚へ縮めた動く絵は 1 枚の絵と同じに扱うので出どころを知らせる口は要らない）。
>
> 行数の上限（1,000 行）の近い `parts.rs`（847 行）には、`PartKey::Import` の腕と `rebuild` の数行だけを足す（子の列を作るのは `table_import.rs`・見える子の列は `nesting.rs`）。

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
    Bake->>Bind: AtlasTable with animations and animated gif ids
    Bind->>Bind: bind elements then film decompose
    Bind->>Imp: resolve import rows
    Imp->>Ext: ImportTable
    Ext->>Tab: world with ImportTable
    Tab->>Tab: check_calls then expand imports
    Tab->>Tab: film children then import children then warn issues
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
    Anim -->|none| Gif{animated gif}
    Gif -->|yes| FirstGif[one frame and notice]
    Gif -->|no| Still[one frame quiet]
```

- 「1 コマ」は 1 枚目の絵・コマの待ち 0 の列（`frames = [親]`・`delays_ms = [0]`）。冒頭の待ちの後にその絵を出し、以後はその絵のまま（3.8 の「最後のコマを残す」と同じ）。
- 1 枚だけの絵（`still`）は記録しない（5.2）。APNG の正典ではアニメーションの印（acTL）の無い PNG はコマ 1 枚の正しい絵で、ukadoc の「フレームと待機時間を取り込む」に当てはめると 1 コマになる。上限越え・読めないコマで 1 枚へ縮めて焼いた動く絵もここに来る。焼く側が上限越え・読めないコマの `warn!` を出しているので、取り込む側は記録を足さない（element定義の動く絵と同じ扱いと記録・2.4）。
- 動く GIF は 1 枚目を 1 コマで描き、ファイルが示す動きを areka が動かさないことを記録する（5.3）。

### 再生表での展開（seriko）

animation の pattern定義を番号の昇順に並べ（今のまま）、8 語の検査（`check_calls`）の後で、`import` の行の位置のコマを、行 1 つの列（`row_frames`）で置き換える。ほかの pattern定義のコマは触らない（待ちも今のまま）。`row_frames` は取り込んだ絵の子の列（次の節）も作る唯一の関数。

| `import` の行の解き方 | 置くコマ（`row_frames`） |
|---|---|
| 全部のコマ（`frames[0..n]`・`delays[0..n]`） | コマ 0 は待ち＝冒頭の待ち、コマ k（k ≥ 1）は待ち＝`delays[k−1]`。最後のコマの待ちが 0 より大きければ、最後のコマと同じ絵の「出しておく時間の印」のコマ（待ち＝`delays[n−1]`）を 1 枚足す |
| 1 コマ（1 枚だけの絵・動く GIF・動く絵として扱えない動く絵） | 待ち＝冒頭の待ちの 1 枚 |
| 飛ばす（空・焼けていない） | 働きのコマ（`FrameAct::Inert`・描く絵なし）・待ち＝冒頭の待ち（前の描くコマを残し、後の pattern定義の時刻をずらさない） |

- 絵を指すコマは `LoopFrame { surface_id: -1, picture: Some(絵の番号), method: Overlay, act: Draw, wait, x: pattern.x, y: pattern.y }`（動く絵の子のコマと同じ形）。
- 「出しておく時間の印」のコマは最後のコマと同じ絵なので見た目を変えず、animation の長さ（`total_wait`）・`always` の周期・次の pattern定義の始まり・`runonce` の終わりに最後のコマの待ちを入れる。根拠は APNG の正典（PNG 第 3 版 11.3.6.2 節）が fcTL の待ちを「そのコマを出しておく時間」とすること: 最後のコマもその待ちの間出してから次へ進む（3.5・5.4）。動く WebP の ANMF の Frame Duration も同じ「そのコマを出す時間」。
- 待ち 0 のコマは前のコマと同じ時刻を共有し、`current_frame_index` の「後ろが勝つ」でどの時刻にも当たらない（6.2）。
- 混在と複数の `import` が番号の順の 1 本の列になる（5.4・5.5）根拠: SERIKO の pattern定義は番号の順に、行ごとの「出す前に待つ時間」を数えて進む列で、`import` の欄 3 も同じ「出す前に待つ時間」（ukadoc の「冒頭待機時間」）。ukadoc の「既存のアニメーション定義と並列で動作」は、ほかのアニメーション定義（`animation*` の別の 1 本）と並んで動くこと（3.9）と読む。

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

- `Pending`（1 周目の冒頭の待ち・まだ始まっていない）は欄を外す＝描かない（4.3）。`LapHead`（2 周目の冒頭の待ち）・`NextPattern` の待ち・`Residual` は最後のコマを残す（3.8）。

### 着せ替えの中の `import`（取り込んだ絵の子）

純 `bind` の着せ替えは、有効でコマの無い間、全部の段を同時に重ねる止まった重ね（今のまま）。その中の `import` の行は、`BindSteps` の段 `BindStep::Import { key, x, y }` になり、行ごとに 1 つの子（`PartKey::Import(key)`）を持つ。

1. **見える**: 子は「その着せ替えの面が一番上か見える部品で、着せ替えが有効（`binds` に在る）で、その段の欄にその着せ替えのコマが無い」とき見える（`NestTable::visible_imports`）。これは合成がその着せ替えの手順を積む条件（`push_direct` が `true` を返し、`push_bind_contribution` が段をたどる）と同じで、差し込み（`insert`）で別の着せ替えの位置に積まれる場合も同じ（差し込まれる B は有効でコマが無いので、差し込まれても本来の位置でも子は見える）。
2. **生まれる**: seriko の `PartClocks` が、見える子を動く絵の子の後に評価する。子の animation は `LoopTrigger::Always { period, laps: None }`（`row_frames` の列・`period`＝冒頭の待ち＋全部のコマの待ち・最後のコマの待ちを含む）なので、時計が無ければ評価の時刻で生まれる。着せ替えが変わった（`\![bind,…]`・面の切り替え）なら、その出来事の時刻の `refresh` で生まれる＝見えた時刻から経過を数える（3.6）。
3. **回る**: `always_at` が今の時計の規則のまま答える。1 周目の冒頭の待ちの間は何も出さず（4.3）、2 周目からの冒頭の待ちの間は前の周の最後のコマを残す（3.5 と同じ周期）。答えは子の欄（`PatternState::set_import_child`）に絵の番号で載り、経過 0 と同じ答えなら載せない（`write_always` のまま）。
4. **見えなくなる**: 見える子の列に無い子の時計は、回数の有無に依らず捨てる（`PartKey::Import` の時計は見えなくなったら捨てる種類）。面が隠れた（`drop_hidden`）・窓が閉じた（`close`）ときも同じ。次に見えた時刻に生まれ直す＝その時刻から数え直す（3.6）。欄は毎回 `rebuild` が作り直すので、見えない子の絵は残らない。
5. **描く**: 合成の `push_bind_contribution` が `BindStep::Import` の段で、子の欄が絵なら `import_child_op`（段の位置＋ (x, y) に `overlay`）、欄が空なら `ImportTable::child_rest(key)`（経過 0 の答え）を描く。積む位置は手順の中の段の位置なので、着せ替えのほかの段との重なりは書いた番号の順（4.2）。
6. **呼ばれて再生しているとき**: 純 `bind` が `start` などで呼ばれて欄にコマを持つ間は、そのコマが手順を置き換える（今のまま）。このときの `import` の行は再生表の展開した列（前の節）で番号の順に進み、子は見えない（3.7）。
7. **`bind+random`**: 手順を持たず、有効な間に抽選で再生する着せ替え（今のまま）なので、中の `import` は抽選の語と同じく展開した列で 1 回ずつ再生する（3.7）。子は作らない。

```mermaid
stateDiagram-v2
    [*] --> Unseen
    Unseen --> Waiting: dressing becomes visible clock born
    Waiting --> Playing: initial wait elapsed
    Playing --> Playing: frame delay elapsed
    Playing --> LapHold: last frame delay elapsed
    LapHold --> Playing: initial wait elapsed
    Waiting --> Unseen: dressing hidden clock dropped
    Playing --> Unseen: dressing hidden clock dropped
    LapHold --> Unseen: dressing hidden clock dropped
```

- `Waiting`（1 周目の冒頭の待ち）は描かない。`LapHold`（2 周目からの冒頭の待ち）は前の周の最後のコマ。`Unseen` は描かない。
- 経過 0 の答え（`child_rest`・オフラインの書き出しと欄が空のとき）: 冒頭の待ちが 0 より大きければ何も描かない。0 なら、待ちが 0 でない最初のコマ（全部のコマの待ちが 0 の 1 コマの列なら 1 枚目）。`always` の経過 0（`ImportRest`）と同じ規則を行 1 つに当てたもの。
- 周期が 0（冒頭の待ち 0 の 1 コマの列）の子は時計を作らない（止まった絵）。合成が `child_rest` を描き続ける。子は作者の書いた animation ではないので記録は出さない（1 枚だけの絵を記録しない 5.2 と同じ）。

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
| 2.4 | 上限越えは element定義と同じ扱いと記録 | ImportBinder | 1 枚へ縮めた絵は 1 コマ・記録は焼く側の 1 行 | 解き方 |
| 2.5 | 1 回だけ読む | ManifestImport | 鍵の `BTreeSet` の重複排除 | 読み込み |
| 3.1 | 全コマとコマの待ち | ImportBinder・TableImport | `ImportSheet`・`row_frames` | 展開・子 |
| 3.2 | 冒頭の待ちの後に 1 枚目・以後コマの待ち | TableImport | `row_frames` | 展開・状態 |
| 3.3 | 丸めない・遅れは追いつく | TableImport・ImportChildClock・既存の `frame_at`／`always_at` | 経過からの純関数 | 状態・子 |
| 3.4 | interval だけで決め回数を使わない | TableImport・ImportChildClock | 引き金は animation の `LoopTrigger`・子は `laps: None` | 展開・子 |
| 3.5 | `always` の 1 周＝冒頭の待ち＋全部のコマの待ち | TableImport | 印のコマ・`total_wait` | 状態 |
| 3.6 | 着せ替えの中は見えた時刻から終わりなく回し、見えなくなったら描かず数え直す | BindImportStep・ImportChildClock・PlanImport | `BindStep::Import`・`PartKey::Import`・`visible_imports`・`child_rest` | 子 |
| 3.7 | `always`・`bind` 以外は 1 回再生して待つ | TableImport・既存の再生 | `frame_at`・`FinishedResidual` | 状態 |
| 3.8 | 終わった後・2 周目・次の pattern の待ちは最後のコマ | TableImport・既存の再生 | `FinishedResidual`・`always_at` の前の周 | 状態 |
| 3.9 | ほかの animation と並べて動かす | 既存の欄（animation ごと）・ImportChildClock | `PatternState`・子は行ごと | — |
| 3.10 | element定義と `import` は別々の動き | TableImport・ImportChildClock | 動く絵の子（`PartKey::Film`）と animation の再生・取り込んだ絵の子（`PartKey::Import`）は別の鍵 | — |
| 3.11 | 複数の `import`（別の animation）は別々 | TableImport・ImportChildClock | animation ごとの再生・子の鍵は行ごと | — |
| 4.1 | X,Y・`overlay` | ImportCell・PlanImport | `ImportFrame`・`import_op` | — |
| 4.2 | 重なりの順は animation の番号の順 | PlanImport・BindImportStep | `push_bind_layer` の合流・着せ替えの中は手順の段の順 | — |
| 4.3 | 始まる前・1 周目の冒頭の待ちは描かない | TableImport・AlwaysRest・ImportChildClock | `Pending`・`ImportRest::Nothing`・`child_rest` が `None` | 状態・子 |
| 4.4 | 画面・`dump_surface`・書き出し・クリックの透過が同じ | PlanImport・AlwaysRest・BindImportStep | 同じ `DrawPlan`・欄が空なら経過 0 の答え | — |
| 4.5 | 外形に数える（`always`・`bind`）・SSP との違い | ExtentImport・CompatDoc | `plan_extent` の腕（着せ替えの中の行も） | — |
| 4.6 | バルーンの面も同じ | ImportBinder（面の種類で分けない） | `bind_atlas` | — |
| 5.1 | 無い・読めないは記録して飛ばす | ImportBinder・TableImport | `ImportIssueKind::NotBaked` | 解き方 |
| 5.2 | 1 枚だけの絵は 1 コマで描き記録しない | ImportBinder・TableImport | 1 コマの `ImportSheet`（`issues` に載らない） | 解き方 |
| 5.3 | 動く GIF は 1 枚目を 1 コマ・記録 | GifProbe・AnimatedGifFact・ImportBinder | `is_animated_gif`・`FirstFrameOnly(AnimatedGif)` | 解き方 |
| 5.4 | 混在は番号の順の 1 本の列 | TableImport | 印のコマ（最後のコマの待ちを次の pattern定義の前に置く） | 展開 |
| 5.5 | 複数の `import` は 1 つずつ | TableImport | 同上 | 展開 |
| 5.6 | 止まった着せ替えの中は同時に重なる層・`import` はそれぞれ見えた時刻から回る | BindImportStep・ImportChildClock | `BindStep::Import`・`PartKey::Import` | — |
| 5.7 | 記録は読み込みのとき 1 件 1 行 | TableImport | `warn_issues`（表を作るとき） | 読み込み |
| 6.1 | 待ち 0 は 0 のまま | TableImport・既存の子の表 | 待ちを置き換えない | 展開 |
| 6.2 | 経過から求め、待ち 0 のコマは飛ばす | 既存の `current_frame_index`・AlwaysRest | 後ろが勝つ | 状態 |
| 6.3 | element定義と取り込んだ絵の両方 | ZeroDelayTests | 子の表・展開の表 | — |
| 6.4 | 手書きの `always` の経過 0 は不変 | AlwaysRest | `import` を含まない animation は `rest_pattern` のまま | — |
| 6.5 | 画面と書き出しで同じ | AlwaysRest・既存の `FilmSheet::rest` | 経過 0 の答え | — |
| 6.6 | SSP の 100ms を採らず §8 に記す | CompatDoc | — | — |
| 7.1 | 回数を使わない／守るを §8 に並べる | CompatDoc | — | — |
| 7.2 | 混在・外形・終わった後・1 枚・GIF・着せ替えの中・待ち 0 を §8 に | CompatDoc | — | — |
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
| AnimatedGifFact | atlas | 動く GIF を 1 枚で読んだ事実 | 5.3 | GifProbe (P0) | State |
| ImportBinder | compose | `import` の行を絵のコマの列へ解く | 1.1, 1.4, 2.2, 2.4, 3.1, 4.6, 5.1, 5.2, 5.3 | AtlasTable (P0)・`film::check` (P1) | Service, State |
| AlwaysRest | compose | `always` の経過 0 の答えの 1 本 | 4.3, 4.4, 6.2, 6.4, 6.5 | ImportBinder (P0) | Service |
| ImportCell | compose | 位置つきの絵の欄と取り込んだ絵の子の欄 | 4.1, 3.6 | — | State |
| BindImportStep | compose | 着せ替えの中の `import` の段・見える子の列 | 3.6, 4.2, 4.4, 5.6 | ImportBinder (P0)・BindSteps (P0)・NestTable (P0) | Service |
| PlanImport | compose | 取り込んだ絵を `BlitOp` にする | 3.6, 4.1, 4.2, 4.4 | ImportCell (P0)・AlwaysRest (P0) | Service |
| ExtentImport | compose | 取り込んだ絵を外形に数える | 4.5 | ImportBinder (P0) | Service |
| TableImport | seriko | `import` の行をコマの列へ広げ、子の表を作り、記録を出す | 1.2, 1.4, 3.1〜3.11, 4.3, 5.1, 5.4, 5.5, 5.7, 6.1 | ImportBinder (P0)・`check_calls` (P0) | Batch |
| ImportChildClock | seriko | 取り込んだ絵の子の時計（見えた時刻に生まれ、見えなくなったら捨てる） | 3.3, 3.4, 3.6, 3.9〜3.11, 4.3, 5.6 | TableImport (P0)・BindImportStep (P0)・`PartClocks` (P0) | State |
| FrameWriter | seriko | 絵を指すコマを欄へ書く | 3.2, 3.8, 4.1 | ImportCell (P0) | Service |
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

- Integration: `PatternWord` を網羅で `match` する 3 か所（seriko の `table_calls.rs` の `loop_frame`・`check_calls`、compose の `pattern_word.rs` の `call_targets`）はコンパイラが知らせる。`call_targets` の `Import` の腕は空の相手（呼ぶ相手の無い語）を返す。`bind_steps.rs` の `BindSteps::build` は `PatternWord::Import` で欄 2 が空でない行を `BindStep::Import` にする（BindImportStep）。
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

#### AnimatedGifFact

| Field | Detail |
|-------|--------|
| Intent | 1 枚で焼いた絵が「コマが 2 枚以上の GIF」だったことを索引表に残す |
| Requirements | 5.3 |

##### State Management

```rust
impl AtlasTable {
    /// 【構築時のみ】コマが 2 枚以上の GIF を 1 枚目だけで焼いた絵か（areka は動く GIF を動かさない）。
    pub fn is_animated_gif(&self, id: ElementId) -> bool;
    /// 動く GIF の絵の番号を足す（`bake` の入口・テストの入口）。
    pub fn with_animated_gifs(self, ids: Vec<ElementId>) -> Self;
}
```

- `bake_core` の静止画の道で `decoder.probe_animated_gif(path)` が真なら `final_id` を積む。`asis` 用の絵には積まない（`import` は `overlay` で描く）。
- 1 枚だけの絵と、上限越え・読めないコマで 1 枚へ縮めて焼いた動く APNG・WebP は、取り込む側の扱い（1 コマで描き、取り込む側は記録しない）が同じなので、索引表で分けない。上限越え・読めないコマの `warn!` は焼く側が今のまま 1 行出す（2.4）。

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
- 同じ画像の絵のコマの列は親の絵の番号ごとに 1 つ（`sheets`）。行ごとの表（`rows`）は親の番号か理由を持つ。動きの状態は持たない（動きは seriko の animation の再生と取り込んだ絵の子の時計が持つ＝3.10・3.11）。
- `import` を 1 行でも含む `always` の animation について、経過 0 の答え（`ImportRest`）を同じ時に求めて持つ（AlwaysRest が引く）。
- 純 `bind` の animation の `Sheet` の行について、取り込んだ絵の子の定義（`ImportChild`: 列の親・冒頭の待ち・経過 0 の答え）を同じ時に持つ（BindImportStep・seriko の子の表が引く）。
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

/// 純 `bind` の着せ替えの中の `import` の行 1 つの子の定義。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImportChild {
    /// `sheets` の親の絵の番号。
    pub sheet: u32,
    /// 冒頭の待ち（pattern定義の欄 3・ミリ秒）。
    pub wait_ms: u32,
    /// 経過 0 に描く絵の番号（冒頭の待ちが 0 より大きければ `None`）。
    pub rest: Option<u32>,
}

/// 面の表 1 つぶんの取り込んだ絵（`import` の行が無ければ空）。
#[derive(Debug, Default, Resource)]
pub struct ImportTable {
    pub(crate) rows: BTreeMap<ImportKey, ImportUse>,
    pub(crate) sheets: BTreeMap<u32, ImportSheet>,
    pub(crate) rests: BTreeMap<(u32, u32), ImportRest>,
    pub(crate) children: BTreeMap<ImportKey, ImportChild>,
    /// 面の番号 → animation の書いた順 → pattern の書いた順。
    pub(crate) issues: Vec<ImportIssue>,
}

impl ImportTable {
    pub fn row(&self, key: ImportKey) -> Option<ImportUse>;
    pub fn sheet(&self, parent: u32) -> Option<&ImportSheet>;
    pub fn rest(&self, surface: u32, animation: u32) -> Option<ImportRest>;
    /// 着せ替えの中の行の子（`Sheet` の行だけ・`Skipped` は `None`）。
    pub fn child(&self, key: ImportKey) -> Option<ImportChild>;
    /// 着せ替えの中の行の子の全部（鍵の昇順・seriko の子の表が引く）。
    pub fn children(&self) -> impl Iterator<Item = (ImportKey, ImportChild)> + '_;
    pub fn issues(&self) -> &[ImportIssue];
    /// `import` の行を 1 つでも含む animation か。
    pub fn has_imports(&self, surface: u32, animation: u32) -> bool;
}

impl EmoWorld {
    /// 取り込んだ絵の表（`bind_atlas` の前・`import` の無いシェルでは空の表）。
    pub fn import_table(&self) -> &ImportTable;
}
```

- Invariants: `rows` の `Sheet(p)` の `p` は必ず `sheets` に在る。`sheets` の `frames` は全部 `AtlasTable` の内。`FirstFrameOnly` の行と 1 枚だけの絵の行は 1 コマの列を指す。`EmptyName`・`NotBaked` の行は `Skipped`。`children` の鍵は純 `bind` の animation の `Sheet` の行だけ。
- `ImportRest` の求め方（compose の規則・束縛のとき 1 度）: pattern定義を（番号, 書いた位置）の昇順に並べ、時刻 0 のあいだ「最後の候補」を更新しながら進む。ふつうの pattern定義は待ち（書いたまま）が 0 なら候補、0 より大きければ止める。`import` の行は冒頭の待ちが 0 より大きければ止める。0 なら 1 枚目が候補、以後 `delays[k−1]` が 0 のあいだ k 枚目が候補、0 より大きい待ちに着いたら止める。全部のコマを過ぎたら最後の待ちが 0 より大きければ止める。飛ばす行は候補を変えないが、冒頭の待ちが 0 より大きければ止める（飛ばす行も冒頭の待ちを持つ何も描かないコマに広がるため）。最後の候補が無ければ `Nothing`。
- `ImportChild::rest` は同じ規則を行 1 つに当てた答え: 冒頭の待ちが 0 より大きければ `None`、0 なら `delays[j] > 0` となる最初の `j` の絵（無ければ 1 枚目）。

**Implementation Notes**

- Integration: 子への分解（`film::decompose`）は element定義の画像だけを替えるので、`import` が名指しする画像が element定義にも在っても `ImportBinder` の答えは変わらない（`atlas.animation` を直に引く）。
- Validation: `import_tests.rs` が図の枝（空・焼けていない・動く絵・壊れたコマ・待ちの合計 0・GIF・1 枚の絵・1 枚へ縮めた動く絵・同じ画像を 2 行で使う）を 1 本ずつ固定する。
- Risks: `ImportRest`・`ImportChild::rest` の規則は seriko の `always_visible(…, 0)` と別の実装になる（`rest_index` と同じ前例）。突き合わせのテストを seriko の `table_import_tests.rs` に置く。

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
    /// この段の animation `animation_id` の欄にコマ（サーフェスを指すコマか取り込んだ絵のコマ）が在るか。
    pub fn holds(&self, part: Option<PartKey>, animation_id: u32) -> bool;
    /// 取り込んだ絵の子の今の絵（`cell(Some(PartKey::Import(key)), 0)` が `Cell::Picture` で返す）。
    pub fn set_import_child(&mut self, key: ImportKey, picture: u32);
}
```

- `Slot::Import` は一番上の欄と部品の欄に載る。`iter()`・`part()`・`get()`・`part_get()` は今のまま「サーフェスを指すコマ」だけを返す（見える部品の辺はサーフェスを指すコマだけから作る）。`cells()` は `Cell::Imported` も返す。
- 取り込んだ絵の子の欄は動く絵の子の欄（`films`）と同じ形の別の表（`import_children: BTreeMap<ImportKey, u32>`）。`clear_parts`・`is_empty`・`cells` は両方を扱う。位置は持たない（着せ替えの段が持つ）。
- `holds` は「着せ替えのコマが手順を置き換えるか」の 1 本の判定。呼ばれた純 `bind` の今のコマが取り込んだ絵のコマでも、手順を置き換え、着せ替えの子と描く先を見えなくする。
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

/// 着せ替えの段 `BindStep::Import { key, x, y }` の命令: 子の欄が絵ならその絵、欄が空なら
/// `ImportTable::child(key)` の `rest`。どちらも無ければ命令にしない。
pub(crate) fn import_child_op(level: &Level<'_>, key: ImportKey, x: i64, y: i64) -> Option<BlitOp>;

impl Level<'_> {
    /// この段の animation `id` の欄の読み（一番上は今までの欄、部品の段は部品の欄）。
    pub(crate) fn cell(&self, id: u32) -> Cell<'_>;
}
```

- `push_direct`: 欄が `Cell::Frame` なら今のまま。`Cell::Imported(f)` なら `Step::Op(import_op(..))` を積む。欄が空の `always` は `always_rest` の答えが `Pattern` なら今のまま、`Picture(f)` なら `import_op`。
- `push_bind_layer` の合流は `pattern.drawn_ids(..)` で取る（取り込んだ絵のコマを持つ animation も合流し、同じ animation-sort の規則で並ぶ＝4.2）。`bind+random` の門は今のまま。
- `push_direct` の先頭の「今のコマ」の判定と `bind_steps.rs` の `expands` の「有効でコマの無い着せ替え」は `level.cell(id)` で読む（`Cell::Frame` と `Cell::Imported` がコマ）。
- 子の欄の絵の番号が `ImportTable` の列に無いとき（起きないはずの道）は `debug!` を出して経過 0 の答えを描く（`film_op` と同じ規律）。

#### BindImportStep（`bind_steps.rs`・`nesting.rs`）

| Field | Detail |
|-------|--------|
| Intent | 着せ替えの手順に `import` の段を置き、その段の子が見えるかを合成と seriko が同じ規則で答える |
| Requirements | 3.6, 4.2, 4.4 |

**Responsibilities & Constraints**

- `BindSteps::build` は、純 `bind` の pattern定義を番号の昇順にたどるとき、`PatternWord::Import` で欄 2 が空でない行を `BindStep::Import { key: ImportKey { surface, animation, position }, x, y }` にする（`position` は animation の中の書いた位置＝`ImportTable` の鍵と同じ）。`BindSteps` は `bind_atlas` より前に作るので、焼けたかは段に持たず、描くときと子の表を作るときに `ImportTable` を引く（`Skipped` の行は何も描かない）。`Draw`・`Insert` の段の作り方は変えない（`import` を含まない着せ替えの手順は今と同じ列）。
- `push_bind_contribution` の `BindStep::Import` の腕は `import_child_op` を `Step::Op` で積む（手順の中の段の位置＝ほかの段との重なりは書いた番号の順）。
- 入れ子の表 `SurfaceParts` に `bind_imports: Vec<ImportKey>`（純 `bind` の `BindStep::Import` のうち `ImportTable::child` が在るもの・昇順）を足し、行を載せる条件に含める。
- `NestTable::visible_imports(top, parts, binds, pattern, out: &mut Vec<ImportKey>)`: 一番上と見える部品 `parts` の `bind_imports` のうち、`binds.contains(key.animation)` で、その段（一番上は一番上の欄・部品はその部品の欄）で `!pattern.holds(.., key.animation)` のものを昇順・重複なしで入れる。`visible_films` と同じく `visible_parts` の答えを受け取る。
- `visible_parts` の ② の門（`frame_of(id).is_none()`）も `!holds` で読む（呼ばれた着せ替えの今のコマが取り込んだ絵でも、静的な手順の先を見える部品に数えない＝合成と同じ辺）。`import` を含まない着せ替えでは答えが今と同じ。

```rust
pub enum PartKey {
    Surface(u32),
    Film(FilmId),
    /// 着せ替えの中の `import` の行から作った子（行ごとに 1 つ）。
    Import(ImportKey),
}

pub(crate) enum BindStep {
    Draw { surface: u32, x: i64, y: i64, word: NestWord },
    Insert { target: u32 },
    /// 取り込んだ絵の子を pattern の (x, y) に `overlay` で描く。
    Import { key: ImportKey, x: i64, y: i64 },
}

impl NestTable {
    /// 一番上と見える部品 `parts` の、見えている着せ替えの中の取り込んだ絵の子を昇順・重複なしで `out` へ入れる。
    pub fn visible_imports(
        &self,
        top: u32,
        parts: &[u32],
        binds: &BindSet,
        pattern: &PatternState,
        out: &mut Vec<ImportKey>,
    );
}
```

- Integration: `PartKey` を網羅で `match` する所（compose の `pattern.rs` の `cell`、seriko の `parts.rs` の `Label`・`drop_unseen_transient`・`retain_cells`・`rebuild`・`write`、`table.rs` の `part_animations`）はコンパイラが知らせる。
- Risks: 着せ替えの静的な寄与と見える子の条件が食い違うと、描かれない子の時計が回るか、描く子の時計が無い。条件は `push_direct`・`expands`・`visible_imports` が同じ `holds` を読むことで 1 つに保ち、テストで「描く段」と「見える子」を同じ検体で突き合わせる。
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
| Intent | 再生表で `import` の行をコマの列へ広げ、取り込んだ絵の子の表を作り、`import` の記録を 1 件 1 行で出す |
| Requirements | 1.2, 1.4, 3.1〜3.11, 4.3, 5.1, 5.4, 5.5, 5.7, 6.1 |

##### Batch / Job Contract

- Trigger: `AnimationTable::from_world_and_films` が面ごとの表を作り、`check_calls` を通した直後に 1 度。
- Input / validation: 表の各 animation のコマは pattern定義の番号の昇順に 1 対 1 で並んでいる（`loop_frame` の `Import` の腕は「冒頭の待ちを持つ働きのコマ」を置く）。`world.import_table().has_imports(surface, animation)` が真の animation だけを触る。
- Output: 上の「再生表での展開」の表のとおりに置き換えたコマの列。
- 周期の判定の置き場所: 今の `table.rs` は `check_calls` より前（340〜355 行）で、展開する前のコマの列の待ちの合計が 0 の `always` を `warn!` して落とす。これでは冒頭の待ちが 0 の `import`（`import,anim.png,0,0,0`）を含む `always` が展開まで届かない。待ちの合計 0 の判定と `LoopTrigger::Always` を作る所は、展開の後の 1 か所へ移し、置き換えた後の `total_wait`（印のコマを含む）で決める。周期が 0 なら今の縮退ガードと同じ `warn!` で採らない。`import` を含まない animation の答えは今と同じ（判定の材料が同じコマの列なので）。判定の関数は 1 本にし、`import` を含まない animation は今の位置（`check_calls` の前）で、`import` を含む animation は展開の後で呼ぶ。こうしないと、`import` の無いシェルでも採らない `always` について `check_calls` の `warn!` が新しく出て、記録が今と変わる。
- 取り込んだ絵の子の表: `child_animations(world)` が `ImportTable::children` の行ごとに、`row_frames`（x・y は 0・位置は着せ替えの段が持つ）の列と `LoopTrigger::Always { period: total_wait(列), laps: None }` の `LoopAnimation { id: 0, .. }` を作る（動く絵の子の表と同じ形・鍵は `ImportKey`）。周期が 0 の行は作らない（止まった絵・合成が `child_rest` を描く・記録しない）。`AnimationTable::part_animations(PartKey::Import(key))` がこれを返し、`has_animated_parts` は子の表が空でなければ真。
- 記録: `warn_issues(world)` が `ImportTable::issues` を 1 件 1 行の `warn!` にする（`surface_id`・`animation_id`・`pattern`・`path`・`reason`）。文言の例: 欄 2 が空「seriko table: import のファイル名が無いので描かない」、焼けていない「seriko table: import の画像が無いか読めないので描かない」、1 枚目だけ「seriko table: import の画像を動く絵として扱えないので 1 枚目を 1 コマで描く」（理由に GIF・コマの並びの壊れ・待ちの合計 0）。1 枚だけの絵は `issues` に載らない（5.2）。表を作るのは読み込みにつき 1 度なので、刻みや合成のたびには出ない（5.7）。着せ替えの中の行も同じ `issues` から 1 回だけ出す（展開と子の表で 2 度出さない）。
- Idempotency: 同じ `EmoWorld` から作る表は毎回同じ。

```rust
/// `import` の行 1 つのコマの列（再生表の展開と取り込んだ絵の子の列の唯一の作り方）。
pub(crate) fn row_frames(world: &EmoWorld, key: ImportKey, pattern: &Pattern) -> Vec<LoopFrame>;
/// 面ごとの表の `import` の行をコマの列へ広げる（`check_calls` の後に 1 度）。
pub(crate) fn expand(world: &EmoWorld, table: &mut BTreeMap<u32, Vec<LoopAnimation>>);
/// 着せ替えの中の `import` の行ごとの子の animation（周期が 0 の行は載せない）。
pub(crate) fn child_animations(world: &EmoWorld) -> BTreeMap<ImportKey, LoopAnimation>;
/// 取り込んだ絵の表の記録の要る行を 1 件 1 行の `warn!` にする。
pub(crate) fn warn_issues(world: &EmoWorld);
```

**Implementation Notes**

- Integration: 引き金・抽選・`runonce`／`periodic`／`talk`・`-1`・`FinishedResidual`・遅れの追いつき・抽選の対象から外す 2 か所は animation の今の仕組みのまま効く（3.3〜3.9）。`laps` は手書きの `always` と同じ `None`（3.4）。番号の順に進む再生の中の `import` は新しい時計を作らない。
- Validation: `table_import_tests.rs` が混在・複数・1 コマ・飛ばす・印のコマ・待ち 0・周期・子の列（展開の列と同じコマ・周期 0 の行を作らない）を、`looper_import_tests.rs` が注入の時刻で interval ごとの進みを固定する。
- Risks: 8 語の検査（`check_calls`）はコマの添字を pattern定義の位置で引くので、展開は必ずその後に置く（順を変えると添字がずれる）。
- `check_calls` の腕の順: `PatternWord::Import => {}` の腕は `_ if is_bind(a)` の腕より前に置く。純 `bind` の中の `import` は、止まった重ねでは取り込んだ絵の子（ImportChildClock）、呼ばれて再生するときは展開した列で描くので、働きのコマにも `warn!` の対象にもしない。後ろに置くと、純 `bind` の中の `import` が「呼び出しと move は何もしない」の誤った `warn!` と一緒に働きのコマにされ、呼ばれた再生で描かれない。

#### ImportChildClock（`parts.rs`・`parts_refresh.rs`）

| Field | Detail |
|-------|--------|
| Intent | 取り込んだ絵の子の時計を、着せ替えが見えた時刻に生み、見えている間だけ回し、見えなくなったら捨てる |
| Requirements | 3.3, 3.4, 3.6, 3.9, 3.10, 3.11, 4.3 |

**Responsibilities & Constraints**

- `rebuild` の終わり（動く絵の子を評価した後）に `nest.visible_imports(surface_id, visible, binds, pattern, imports)` で見える子を求め、昇順に `step(Phase::Evaluate, PartKey::Import(key), pattern)` を回す。子の animation は `always` なので、評価の中の `Gate::Always` の腕が時計を（無ければ）評価の時刻で作り、`place` → `write_always` が答えを子の欄へ書く（動く絵の子と同じ道・1 段目だけ）。`PartClocks` の作業用の列に `imports: Vec<ImportKey>` を足して使い回す。
- `write` の `PartKey::Import(key)` の腕は、絵を指すコマなら `pattern.set_import_child(key, picture)`。`retain_cells` は子の欄を運び、`rebuild` の見えない部品を外す所では子の欄も外す（後で評価し直す）。
- 見えなくなったら捨てる: `drop_transient_where` の「捨てる時計」に `PartKey::Import(_)` の時計を回数や引き金に依らず含め（この判定は `laps`・`is_word` の分岐より前に置く。後ろに置くと「回数の無い時計は残す」の腕で残ってしまう）、`drop_unseen_transient` の「見えている」に `imports` の列を足す。`drop_hidden`（面が隠れた）・`close`（窓が閉じた）も同じ関数を通るので、子の時計を捨てる。捨てたら `debug!`（「seriko: part 着せ替えの取り込んだ絵の時計を捨てた」）。動く絵の子と手書きの `always` の終わりなしの時計は今のまま残す。
- `refresh`（面の切り替え・着せ替えの変化の直後）も `rebuild` と `drop_unseen_transient` を通るので、着せ替えが見えた出来事の時刻に子の時計が生まれる（次の刻みまで遅らせない）。
- `moving_visible` は、見える子のうち子の表に animation を持つものが在れば真（`visible_films` と同じ形の 1 行）。`Label` は `import:{surface}/{animation}/{position}`。

**Implementation Notes**

- Integration: 抽選の門 `gate` は `LoopTrigger::Always` を `Gate::Always` にするので、子の animation の番号（0）と `binds` は関係しない。着せ替えが有効かは `visible_imports` が先に決める。
- Validation: `parts_bind_import_tests.rs`（注入の時刻）が、見えた時刻からの冒頭の待ち・コマ・周期・2 周目の冒頭の待ちの最後のコマ、外したら描かない、着け直したらその時刻から数え直す、面を隠して戻したら数え直す、呼ばれて再生している間は子が見えない、同じ画像の 2 つの着せ替えの子が別々に進む、を固定する。
- Risks: 子の時計は窓が閉じている間は生まれない（`always_start` の `open` の門）。窓が開いた刻みに生まれるので、開いた時刻から数える（ほかの `always` の部品と同じ）。

#### FrameWriter（`looper.rs`・`looper_calls.rs`・`parts.rs`・`timeline.rs`）

| Field | Detail |
|-------|--------|
| Intent | 絵を指すコマ（`picture: Some`）を取り込んだ絵の欄へ書き、止めるコマと取り違えない |
| Requirements | 3.2, 3.8, 4.1 |

##### Service Interface

```rust
/// 表の描くコマ 1 枚を欄へ書く（一番上は `part` が `None`）。絵を指すコマは取り込んだ絵の欄、
/// サーフェスを指すコマは今までの欄。
pub(crate) fn put_frame(pattern: &mut PatternState, part: Option<u32>, animation_id: u32, f: &LoopFrame);
```

- `pattern_frame` の呼び手 3 か所（`looper_calls.rs` の `put_visible`・`put_top_always`、`parts.rs` の `write` の `PartKey::Surface` の腕）を `put_frame` に替える。`PartKey::Film` の腕は今のまま `set_film`。
- `retain_cells` は `Cell::Imported` を残すものに数える。
- 一番上の欄を読む呼び手のうち、「この animation がコマを持つか」を見る所は `get()` でなく `PatternState::holds(None, id)` で読む（`get()` は `Slot::Import` を返さない）。該当は `crates/areka-seriko/src/state.rs` の `drop_residual_frames`（着せ替えを外したときに残ったコマを外す所）。ここを `get()` のままにすると、呼ばれて再生した純 `bind` が `import` の行で終わって最後のコマを残した後に `\![bind,…,0]` で外しても、その絵が面が替わるまで描かれ続け、`holds` が真のままなので着け直しても子が見えない。ほかの呼び手（`nesting.rs` の見える部品の辺・`plan.rs` の合流と着せ替えの段・`bind_steps.rs`・`presenter/timing.rs`）は、上の各部品の契約に替え方を書いた。
- 「止めるコマ」の判定は 1 つの関数 `is_stop_frame(f: &LoopFrame) -> bool`（`f.act == FrameAct::Draw && f.picture.is_none() && f.surface_id < 0`）にまとめ、`timeline::stop_frame` と `calls.rs` の `next_due`（今は `FrameAct::Draw if f.surface_id < 0 && !repeats => break`）の両方から呼ぶ。絵を指すコマの `surface_id: -1` は止めない。`next_due` が絵を指すコマで数えるのを打ち切ると、`always` 以外の animation で後ろの `start`・`stop`・`move` などが記録も無く捨てられる（5.4 に反する）。動く絵の子は `always_at` だけを通るので今の答えは変わらない。

### doc

#### CompatDoc・LedgerRow

- `doc/COMPAT_ARCHITECTURE.md` §8 に `import` の行を足す: ①`import` はファイルの繰り返し回数を使わず interval だけで回る／element定義の動く絵は回数を守る（並べて書く・7.1）②混在と複数の `import` は番号の順の 1 本の列・`import` 1 つの長さは冒頭の待ち＋全部のコマの待ち（最後のコマを含む）③外形に数える（SSP は数えず切る）④終わった後・2 周目の冒頭の待ち・次の pattern定義の待ちの間は最後のコマを残す ⑤1 枚だけの絵は冒頭の待ちの後に 1 コマで描き記録しない（正典 PNG の acTL の無い PNG はコマ 1 枚の絵・SSP は描かずに Error を記録する）・動く GIF は 1 枚目を 1 コマで描いて記録（SSP は測っていない）⑥着せ替えの中の `import` は、着ている間、見えた時刻から終わりなく回し、外したら描かず、着け直したらその時刻から数え直す（SSP は描かない）⑦待ち 0 のコマは描かずに飛ばす（正典 PNG 第 3 版 11.3.6.2 節・SSP 2.9.23 は待ち 0 のコマだけを 100ms 出す）（7.2・6.6）。SSP の振る舞いは research.md 8 節の測りから書き、どれも areka の決めの根拠にはしない。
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
- 同じ画像は 1 つの `ImportSheet`（2.5）。動きの状態は `ImportTable` に無く、animation の再生・取り込んだ絵の子の時計と欄にある（3.10・3.11）。
- 行の鍵は `(面の番号, animation の番号, 書いた位置)` の組で、文字列へ連結しない。

## Error Handling

### Error Strategy

- どの失敗もその pattern定義だけを描かず（動く絵として扱えない絵は 1 枚目を 1 コマで描き）、同じサーフェスのほかの絵とアニメーションは今までどおり描く（1.4・5.1・5.3）。panic しない。
- 記録は表を作るときに 1 件 1 行の `warn!`。合成は記録を出さない（欄の絵の番号が表に無いなど起きないはずの道は `debug!`・前提の崩れは `error!`＝`film_op` と同じ規律）。

### Error Categories and Responses

| 場合 | 振る舞い | 記録 |
|---|---|---|
| 欄 2 が空 | 描かない（冒頭の待ちを持つ働きのコマ） | `warn!`（面・animation・pattern・「ファイル名が無い」） |
| ファイルが無い・読めない | 描かない | 焼く側の今の `error!`（パス・読めなかった理由）＋`warn!`（面・animation・pattern・パス） |
| 1 枚だけの絵 | 冒頭の待ちの後に 1 コマで描く | 出さない（正しい絵なので） |
| 動く GIF | 1 枚目を 1 コマで描く | `warn!`（「1 枚目だけ」・GIF） |
| 動く絵が上限を超えた・コマが読めない | 1 枚目を 1 コマで描く（element定義と同じ・1 枚だけの絵と同じ道） | 焼く側の今の `warn!` の 1 行だけ |
| コマの並びが壊れている・待ちの合計が 0 | 1 枚目を 1 コマで描く（element定義の子と同じ検査） | `warn!`（理由つき） |
| 全透明のコマ | 命令にしない（今の全透明の絵と同じ） | 焼く側の今の記録 |

### Monitoring

- 記録の欄は `surface_id`・`animation_id`・`pattern`・`path`・`reason`（logging.md の構造化の欄）。

## Testing Strategy

### Unit Tests

- `pattern_word` が `import`・`Import`・`im_port` を `Import`、`imports` を `Draw` に分ける。ほかの 8 語の答えは変わらない（1.3・1.5）。
- `ManifestDeriver::derive` が `import` だけが名指しする画像を鍵に足し、element定義と同じファイル名を 1 つの鍵にし、欄 2 が空の行を足さない（2.1・2.2・2.5）。
- `sniff::is_animated_gif` が 2 コマの GIF を真、1 コマの GIF・PNG・切れた GIF を偽にする（5.3）。`bake` が 2 コマの GIF に `is_animated_gif` を立て、1 枚の PNG・上限越えで 1 枚へ縮めた APNG には立てない（5.3）。
- `bind_imports` の枝（空・焼けていない・動く絵・壊れたコマ・待ちの合計 0・GIF・1 枚へ縮めた動く絵・1 枚の絵・同じ画像を 2 行で使う）と、1 枚の絵と 1 枚へ縮めた動く絵が `issues` に載らないこと（2.4・5.2）、`ImportRest` の求め方（冒頭の待ち 0／100・1 枚目の待ち 0・混在の先頭が `import`）と `ImportChild::rest`（冒頭の待ち 100 で `None`・0 で待ちが 0 でない最初のコマ・1 コマの列で 1 枚目）（1.4・3.1・3.6・5.1〜5.3）。
- `BindSteps::build` が純 `bind` の `import` の行を書いた位置の鍵で `BindStep::Import` にし、`import` を含まない着せ替えの手順が今と同じ列であること。`visible_imports` が、有効でコマの無い着せ替え（一番上・見える部品・差し込まれた着せ替え）の子だけを返し、無効・呼ばれて今のコマ（サーフェスを指すコマ・取り込んだ絵のコマ）を持つ着せ替えの子を返さないこと（3.6）。
- `table_import::expand` の展開（冒頭の待ち・印のコマ・1 コマ・飛ばす行・混在・複数の `import`・周期＝冒頭の待ち＋全部のコマの待ち）と、`ImportRest` と `always_visible(…, 0)` の突き合わせ（3.2・3.5・5.4・5.5）。`stop_frame` と `next_due` が絵を指すコマで止まらない（`always` 以外の animation で `import` の後ろの `start` が捨てられない）。冒頭の待ち 0 の動く絵の `import` だけの `always` が落ちずに回る。純 `bind` の中の `import` が `bind` の腕の `warn!` を出さず、呼ばれた再生で描くコマに広がる。`child_animations` の列が展開の列と同じコマで、周期 0 の行を作らない。

### Integration Tests

- `looper_import_tests.rs`（注入の時刻）: `always` の `import,anim.png,100,8,0`（赤 100・緑 100・青 100ms）が 50→何も無し・150→赤・250→緑・350→青・450→青・550→赤（APNG の待ちを「そのコマを出しておく時間」として、冒頭の待ち 100・各コマ 100 を足した時刻。周期 400＝冒頭の待ち＋最後のコマを含む全部のコマの待ち・2 周目の冒頭の待ちの間は前の周の最後のコマ）。`runonce` は 2000 で青を残す。`random` は 1 回再生して次の抽選を待つ。`-1` で消える。刻みが 1 周分遅れても経過の時刻のコマになる（3.2〜3.5・3.7・3.8・8.2）。
- 1 枚だけの絵 `import,still.png,100,8,0` の `always` が 50→何も無し・150→その絵・450→その絵（5.2）。
- 混在 `import,anim.png,100,8,0`・`overlay,104,100,8,0` が 250→緑・450→青（取り込んだ絵の長さ 400 の後、次の pattern定義の待ち 100 の間は最後のコマ）・550→黄、複数の `import` は 2 つ目が 1 つ目の後（5.4・5.5）。
- 同じ画像を element定義と `import` で使い、子の時計と animation の再生が別々のコマを出す（3.10）。別々の animation の 2 つの `import` が別々に進む（3.11）。
- `parts_bind_import_tests.rs`（注入の時刻）: 純 `bind` の `import,anim.png,100,8,0` を着せた時刻 T0 から T0＋50→何も無し・＋150→赤・＋350→青・＋450→青・＋550→赤。外した刻みから描かず、T1 に着け直すと T1＋50→何も無し・T1＋150→赤（数え直し）。面を隠して戻しても戻った時刻から。着せ替えが変わった出来事の `refresh` で、同じ時刻の欄が経過 0 の答えになる（1 フレーム遅れない）。呼ばれて再生している間は子の時計が無い（3.6・3.7）。部品の面の中の着せ替えでも同じ。
- 呼ばれて再生した純 `bind` が `import` の行で終わり最後のコマを残した後、着せ替えを外すと欄が外れて描かれなくなり、着け直すとその時刻から子が回る（`drop_residual_frames` が `holds` で読む）。
- 部品の面（element定義で置いたサーフェス）の中の `import` が部品の欄に載り、同じ画素で描かれる。

### Pixel Tests（`plan_import_tests.rs`・`film_zero_delay_tests.rs`）

- 取り込んだ絵のコマが X,Y に `overlay` で重なり、animation の番号の順に重なる（4.1・4.2・8.3）。
- 1 周目の冒頭の待ちの間（欄が空の `always`・オフラインの書き出しと同じ道）は描かない（4.3）。冒頭の待ち 0・1 枚目の待ち 0 の `import` の経過 0 は 2 枚目（6.2・6.3）。
- element定義の「赤 0・緑 100・青 100ms」の動く絵が経過 0・50 で緑、100・150 で青、200 で緑（赤はどの時刻にも出ない）、欄が空（書き出し）と seriko の欄の答えが同じ（6.1〜6.3・6.5）。手書きの `always` の経過 0 は今のテストのまま（6.4）。
- 着せ替えの中の `import`: 欄が空（オフラインの書き出し・着せた直後）で、冒頭の待ち 100 なら何も描かず、冒頭の待ち 0 なら待ちが 0 でない最初のコマを描く。子の欄の絵が段の位置＋X,Y に `overlay` で、着せ替えのほかの段と書いた番号の順に重なる。`import` を含まない着せ替えの画素は今のテストのまま（3.6・4.2・4.4・8.4）。
- 外形: `always` の `import,anim.png,100,12,0` で 16×8 の土台が 20×8 になる。純 `bind` の同じ行も数える。`runonce` の `import` は数えない（4.5）。
- `import` を使わないシェルの今の画素のテスト一式が通る（8.4）。

## Performance & Scalability

- 束縛のとき: `import` の行の数だけ `resolve` を 1 回。毎フレームの道に足すのは欄の読み 1 つと `BlitOp` 1 つ（`film_op` と同じ量）。
- 展開したコマの数は絵のコマの枚数の上限（既定 1,024）に縛られる。経過 0 の答えは束縛のときに求めて持つので、合成のたびに並べ直さない。
- GIF の見分けは GIF の署名のファイルだけで、見出しのブロックを seek でたどる（画素を解かない）。

## 決めたことと残る問い

設計の討議で決まり、本文に入れたこと（根拠は正典と、動く絵を入れた動機から導くあるべき姿）:

- 飛ばす行（欄 2 が空・焼けていない）は冒頭の待ちを持つ働きのコマとして残し、前の描くコマを残す（後の pattern定義の時刻はファイルが在るかどうかでずれない）。
- 無い・読めないファイルは、焼く側の今の `error!`（パスと理由）と、取り込む側の行ごとの `warn!` の 2 行。
- 動く絵として扱えない動く絵（上限越え・読めないコマ・コマの並びの壊れ・待ちの合計 0）は 1 枚目を 1 コマで描く。最後のコマの待ちは印のコマで animation の長さに入れる。記録は seriko の表を作るときに出す。
- 1 枚だけの絵は 1 コマで描き記録しない。動く GIF だけが記録を出す。
- 着せ替えの中の `import` は取り込んだ絵の子（見えた時刻に生まれる部品の時計）で回す。
- 触るファイルのうち C30 のウェーブの表に無いもの（atlas の `decode*`・`table.rs`・`lib.rs`、compose の `world.rs`・`lib.rs`・`bind_steps.rs`・`nesting.rs`、seriko の `table_calls.rs`・`timeline.rs`・`looper.rs`・`looper_calls.rs`・`parts.rs`・`parts_refresh.rs`・`lib_test_support.rs`、emo-present の `presenter/timing.rs`）は、同じウェーブの 2 本（`shiori4-api`・`compose-f16-precision`）のどれも触らない。

- 止まった重ね（有効でコマの無い着せ替え）の中では、各行は着せ替えの 1 つの段で、`import` の行はそれぞれ見えた時刻から自分の周期で回る（ほかの段は今のまま同時に描く）。番号の順に 1 本の列として進むのは、順に進む再生（`always`・抽選・`runonce` ほか・呼ばれて再生する着せ替え）だけ（要件 5.4・5.5）。
- 冒頭の待ち 0 の 1 枚だけの絵しか持たない `always`（`import,still.png,0,X,Y` だけ）は周期が 0 になり、今の縮退ガードが時計を作らず `warn!` を 1 行出す。この記録は絵についてではなく、待ちの合計が 0 の `always` という animation の書き方についての今の記録で、手書きの `always` と同じ扱いにそろえる（要件 5.2 の「記録しない」とは別の事柄）。絵は合成が経過 0 の答えとして描き続ける。着せ替えの中の同じ行は子を作らず記録もしない。

残る問い: なし。

## Supporting References

- 正典: ukadoc `descript_shell_surfaces` の `import`（<https://ukatech.shillest.net/ukadoc-spec/descript_shell_surfaces.html#import>）。PNG 第 3 版 11.3.6.2 節（fcTL の待ち）。WebP の RIFF container の ANMF（Frame Duration）。
- SSP 2.9.23 の測り（§8 に違いを記す材料・決めの根拠にはしない）: research.md 8 節。設計の段の調べと比べた案・設計の討議の決め: research.md 9 節（9.6・9.7）。

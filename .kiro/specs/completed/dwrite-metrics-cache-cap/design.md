# 設計: dwrite-metrics-cache-cap

> 調べた時点: main `acb0bffc5`（2026-12-07）。行番号はこの時点のもの。背景の調べと比べた案は `research.md` にある。決めと契約はこの文書だけで読めるように書く。

## Overview

**目的**: 字の幅の控え（字ごとの送り幅とインクを覚えておく表）に、すべての文字の場所をまたいだバイトの合計の上限を 1 つ持たせる。場所の数と話す字の種類がいくら増えても、控えの合計は上限を超えない。上限で捨てた字は次に要るとき測り直すだけで、描画の結果は 1 画素も変わらない。

**利用者**: areka にゴーストを出したまま長く常駐させる利用者（多くの字を話し、多くのスコープや箱を使うゴーストでも、控えが機械のメモリを場所の数に比例して食い続けない）と、v0.2.0 のリリースの前に待機のメモリの対策を終える開発者（`idle-memory-growth` の 10 % の決まりを、コードが許す最悪の形で満たす）。

**変えるもの**: 今は文字の場所ごとに `DWriteMetrics::cache`（`draw_metrics.rs:84`）が 1 つずつあり、上限が無い。これを、(1) 台詞をまたいで残す字（既定の見た目の 1 スカラーの成功）を **全部の場所で 1 つの表**（測りの条件と字で引く・`TextLayerRuntime` が持つ）へ移し、(2) 台詞の寿命の字は今どおり場所ごとの表に置き、(3) 両方を **1 つのバイトの重み**で数えて上限を持たせる形に変える。

### Goals

- 控えの合計（全部の場所の残す段と台詞の段）を、コードの 1 つの上限（重み 4 MiB）以下に保つ。上限での実の大きさの最大は 約 6.1 MB（private の底 246.4 MB の 約 2.5 %）。
- 上限に届かない使い方（emo2・JIS 第 1・第 2 水準を 2 つの見た目で全部）では、今と同じく 1 字も捨てず、台詞の頭で測り直さない。
- 捨てた字の測り直しは、捨てる前とビットで同じ値を返す。どの場所でも、その場所の見た目と書字方向で単独に測った値を返す。
- 窓・画面・GPU を使わない決定論テストで、上限・測り直しの値・取り違えなし・台詞の切れ目の決まりを固定する。

### Non-Goals

- 字の測り方（`probe`・`create_line_layout`・`try_create_format`・`DirectionRecipe`）・縦書きや括弧の扱い・フォント名の引き直し（候補列の解決）・文字の場所の数え方を変えること。
- 上限を利用者が設定で変える口（上限はコードの 1 つの値）。
- 試験用書式の記憶（`probe_formats`）とフォント候補の台帳（`FontCatalog`）を上限に数えること（どちらも台詞で使う見た目の種類の数でしか伸びない）。台帳を場所の間で共有することもしない（台詞の番号の意味が変わるため）。
- 待機の確保の繰り返し（`idle-alloc-churn` の持ち場）。

## Boundary Commitments

### This Spec Owns

- 字の幅の控えの持ち方: 残す段（全部の場所で 1 つ）と台詞の段（場所ごと）の 2 段、その鍵、その寿命。
- 控えの重み（1 件・1 鍵・1 条件のバイト）と、全部の場所をまたいだ上限 1 つ、上限に届いたときの空け方。
- 測れなかった字の覚え方（上限の下でも同じ台詞のあいだに同じ失敗を記録し直さない形）。
- 上限に初めて届いた記録 1 行と、台詞の切れ目ごとの控えの累計の記録（debug・控え全体で 1 行）。
- 控えを文字層のランタイムで 1 つ作り、場所の描画の資源を作るところへ渡す口（`build_actor_render`・`DWriteMetrics::new_shared` の引数）。
- 兄弟の決定論テスト（上限・測り直し・取り違えなし・台詞の切れ目・重みの式）と、release の待機の走り 1 本の判定の記録。

### Out of Boundary

- 字の値の求め方（`DWriteMetrics::probe`・`probe_ink`・縮退値の式 `FixedMetrics`）。値の正本は `emo-text-dwrite-fidelity`（完了）のまま。
- 試験用書式の作り方（`probe_format_for` の本文）と束縛書式の作り方（`create_text_format`）。`draw_format_metrics_tests.rs` の字面の檻が `probe_format_for` の署名と顔の導出の字面を読むので、それらは 1 字も変えない。
- 台詞の番号（`FontCatalog::forget_talk`・`talk_epoch`）と、それを進める側（`ViewboxExecutor::request_clear`・`actor.rs` の `ClearAll`）。
- 文字の場所の数え方と、描画の資源を捨てる時機（再追従・スコープを忘れる・装置の作り直し）。
- `tools/perf` の道具（`idle-alloc-churn` の持ち場）。走りは今の道具をそのまま呼ぶ。

### Allowed Dependencies

- 依存の向き（左が下）: `look`（`FontKey`・`TextLook`）・`layout`（`GlyphInk`・`GlyphMetrics`）・`writing`（`WritingMode`）→ `draw::catalog`（`FontCatalog`・`FontFace`）→ `draw::probe_cache`（`ProbeCache`・`TalkProbes`・`ProbeCond`）→ `draw::metrics`（`DWriteMetrics`）→ `actor*`（`TextLayerRuntime`・`build_actor_render`・`present_frame`）。上の層が下の層を名指すことは無い（`draw::probe_cache` は `draw::metrics` と `actor*` を知らない）。
- 標準ライブラリの `std::collections::HashMap`・`std::cell::{Cell, RefCell}`・`std::rc::Rc`・`std::sync::Arc` と、既に使っている `tracing` だけ。クレートを足さない（`Cargo.toml`・`Cargo.lock` に触らない）。
- 試験は既存の開発用依存の `log-capture-kit`（`count_levels`）と `wintf::com::dwrite::dwrite_create_factory` だけを使う。

### Revalidation Triggers

- `DWriteMetrics::new_shared` の引数（控え `Rc<ProbeCache>` が増える）と可視性（`pub` → `pub(crate)`。crate の外の呼び手は 0）。crate の外の入口 `DWriteMetrics::new` の形は変えない。
- 値が「測りの条件と字」だけで決まるという前提（`ProbeCond` の欄）。`try_create_format` の引数・`DirectionRecipe` の欄・`probe` が読む書式の設定を増やす変更（次のウェーブの `windows-rs-migration` を含む）は、`ProbeCond` に同じ欄を足さないと場所の間で値を取り違える。
- 控えの寿命が `ActorRender` から `TextLayerRuntime` へ移る（再追従・装置の作り直しで残す段が残る）。`FrameMemo` の doc（「`ActorRender` の寿命の間変わらない字幅」）の前提は値の決定論で保たれる。
- 新しい記録の行 2 つ（上限に届いた・控えの累計）。`tools/perf` が字面で読む行は増えない。

## Architecture

### Existing Architecture Analysis

- 控えは場所ごとの描画資源 `ActorRender::metrics`（`actor.rs:170-187`）の中の `DWriteMetrics::cache: RefCell<HashMap<FontKey, HashMap<Arc<str>, Option<GlyphProbe>>>>`。作るのは `build_actor_render`（`actor_decoration.rs:48-77`）で、呼び手は `present_frame` の装着の枝（`actor_present.rs:374-387`）。`TextLayerRuntime::surfaces: HashMap<PlaceKey, ActorRender>` に場所ごとに並ぶ。
- 台詞の切れ目は台帳の番号を遅れて読む（`sync_talk`・`draw_metrics.rs:260-272`）。既定の鍵の 1 スカラーの成功だけを残し、残りを捨てる。表ごと消えるのは `ActorRender` を捨てるとき（`actor_attach.rs:407-408`・`actor_forget.rs:18-28`・`actor_present.rs:158-190`）。
- 値は `try_create_format(face, bold, italic, size)` ＋ `DirectionRecipe::for_mode(mode)` で作った書式と、字の組だけで決まる（束縛書式も試験用書式も同じ 2 つの関数を通る・`draw.rs:342-388`・`draw_metrics.rs:282-306`）。
- 配置は `FrameMemo`（`actor_present.rs:790-804`）の鍵（見える字の数・項目の数ほか）が変わったフレームだけやり直し、そのときに字を測る。待機で台詞が止まっている間は配置をやり直さず、控えも引かない。
- 字の大きさ（`ResolvedFont::height`）は image px で、拡大率に依らない（`ResolvedFont::resolve_with_background(model, background)` は拡大率を受け取らない）。拡大率の再追従で `ActorRender` を作り直しても、測りの条件は同じ。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Runtime[TextLayerRuntime] -->|owns one| Cache[ProbeCache]
    Runtime -->|owns per place| Render[ActorRender]
    Render --> Metrics[DWriteMetrics]
    Metrics -->|shares Rc| Cache
    Metrics -->|holds TalkId| Talk[TalkProbes per place]
    Metrics -->|shares Rc| Catalog[FontCatalog]
    Cache -->|owns all places| Talk
    Talk -->|reads talk epoch| Catalog
    Cache --> Kept[kept table by cond and char]
    Cache --> Conds[cond slots]
    Cache --> Ledger[weight ledger and cap]
    Talk -->|admits through| Ledger
```

**Architecture Integration**:
- 選んだ形: 2 段の控え（研究の案 A）。台詞をまたいで残す字だけを全部の場所で 1 つの表に置き、台詞の寿命の字は場所ごとに置く。両方を 1 つの重みの帳簿で数え、上限は帳簿が 1 か所で守る。
- 境界: 残す段と帳簿と条件の表と、全部の場所の台詞の段（場所ごとの席）は `ProbeCache` だけが持つ。各場所の `DWriteMetrics` は自分の席の番号 `TalkId` を持ち、引き・入れ・台詞の切れ目は `ProbeCache` を通す（帳簿を通らずに伸びる表は無い）。席は台帳 `FontCatalog` の写しと、その表が属する台詞の番号を持つので、上限で空けるとき `ProbeCache` は台詞の番号が進んだ（もう用の無い）古い表を見つけて捨てられる。
- 保つ型: `GlyphMetrics` の契約（失敗の無い trait・縮退値で続ける）、`sync_talk` の遅い揃え、試験用書式の鍵ごとの記憶、`#[cfg(test)]` の観測口、UI スレッド専有（`Rc`・`RefCell`・`Cell`）。
- 新しい型の理由: `ProbeCache`＝上限を場所をまたいで 1 つにするには持ち主が 1 つ要る。`TalkProbes`＝台詞の段の重みを帳簿と合わせて増減する最小の入れ物。`ProbeCond`＝場所の間で値を共有するには、値を決める入力そのものを鍵にする要がある（`FontKey` は候補列の名前で、全滅の候補列の顔と書字方向を持たない）。
- steering: 層規律（COM 層は UI スレッド専有・失敗は `error!`＋縮退）、log-first、1 ファイル 1,000 行（`file_length_guard_test.rs` が赤にする硬い線）、新しいソースファイルは `draw_probe_cache.rs` の 1 つだけ、依存 0。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 文字層（`areka-emo-text`） | Rust 2024・std の `HashMap`／`Cell`／`RefCell`／`Rc`／`Arc` | 控えの 2 段・重みの帳簿・上限 | クレートを足さない（LRU のクレートは使わない） |
| 測り | DirectWrite（既存の `windows` の束縛のまま） | 値の求め方は変えない | 新しい DirectWrite の呼び出しは 0 |
| 記録 | `tracing`（既存） | info の行 1 つ（上限に届いた）と debug の行 1 つ（控えの累計）を足す | 既存の行は変えない |
| 検証 | `tools/perf/invoke-perf-run.ps1`・`tools/perf/judge-perf.py`（既存・変えない） | release の long の待機の走り 1 本 | 排他テストの机を取る |

## File Structure Plan

### Directory Structure

```
crates/areka-emo-text/src/
├── draw_probe_cache.rs           # 新: 控えの型（ProbeCache・TalkProbes・TalkSlot・ProbeCond・CondId・TalkId・重みの定数）
├── draw_metrics.rs               # DWriteMetrics の 2 段の引きと入れ・台詞の切れ目・Drop
├── draw_metrics_styled_tests.rs  # 兄弟の試験（§10 上限と測り直し を足す）
├── draw_probe_invariant_tests.rs # 兄弟の試験（場所の間の値の一致を足す・行数で溢れた分の受け皿）
├── draw.rs                       # 子 mod 1 つと再輸出 1 行
├── draw_format_metrics_tests.rs  # DRAW_FACADE_SOURCES に 1 行・母数 4 → 5
├── lib.rs                        # ソースの一覧に 1 行（純粋層の一覧に載せるかは走査の決まりに従う）
├── actor.rs                      # TextLayerRuntime に控えの欄 1 つ
├── actor_decoration.rs           # build_actor_render が控えを受け取って渡す
├── actor_present.rs              # 装着の枝で控えを複製して渡す
└── viewbox_draw_decoration_face_tests.rs  # new_shared の呼び出し 1 か所に控えを足す
```

新しいソースファイルは `draw_probe_cache.rs` の 1 つだけ（要件 7.2・ウェーブ C36 の「emo-text に新しいファイルを足す 1 本だけの席」をこの spec が取る）。`draw.rs` の子として `#[path = "draw_probe_cache.rs"] mod probe_cache;` で置く（`draw_metrics.rs`・`draw_catalog.rs` と同じ形）。依存の向きは `draw::catalog` → `draw::probe_cache` → `draw::metrics`。

### Modified Files

- `crates/areka-emo-text/src/draw_probe_cache.rs`（新・見込み 400〜500 行）— `ProbeCache`・`TalkProbes`・`TalkSlot`・`ProbeCond`・`CondId`・`TalkId`・重みの定数。
- `crates/areka-emo-text/src/draw_metrics.rs`（644 行 → 見込み 700〜760 行）— `DWriteMetrics` の `cache` 欄を `probes: Rc<ProbeCache>`・`cond: CondId`・`talk: TalkId` に替え、`measure` を 2 段の引きに、`sync_talk` を台詞の段の作り直しに替え、`Drop` を足す。`new_shared` に控えの引数を足して `pub(crate)` にする。`new` は自前の控えを作って委ねる（形は今のまま）。`probe_format_for` と `probe` の本文は変えない。
- `crates/areka-emo-text/src/draw.rs` — `#[path = "draw_probe_cache.rs"] mod probe_cache;` と `pub(crate) use probe_cache::ProbeCache;` を足す。
- `crates/areka-emo-text/src/draw_format_metrics_tests.rs`（943 行 → 944 行）— `DRAW_FACADE_SOURCES` に `("draw_probe_cache.rs", include_str!("draw_probe_cache.rs"))` を足し、母数を 4 → 5 にする（`draw_facade_sources_cover_every_draw_production_file` が新しい `draw*.rs` を求める）。
- `crates/areka-emo-text/src/lib.rs` — ソースの一覧（`draw_metrics.rs` の並び）に `draw_probe_cache.rs` を 1 行足す。純粋層の走査の一覧（`PURE_SOURCES`・母数 90）に載せるかは、その走査の決まり（COM 層を載せない）に新しいファイルが当たるかで実装が決める。
- `crates/areka-emo-text/src/actor.rs`（850 行 → 853 行）— `TextLayerRuntime` に `probe_cache: Rc<ProbeCache>` を足し、`new` で 1 つ作る。
- `crates/areka-emo-text/src/actor_decoration.rs` — `build_actor_render` に `probes: Rc<ProbeCache>` を足し、`DWriteMetrics::new_shared` へ渡す。doc の「台帳を 1 つだけ作る」の段に控えの持ち主を 1 行足す。
- `crates/areka-emo-text/src/actor_present.rs`（864 行 → 866 行）— 装着の枝で `let probes = Rc::clone(&runtime.probe_cache);` を取り、`build_actor_render` へ渡す。
- `crates/areka-emo-text/src/draw_metrics_styled_tests.rs`（635 行 → 見込み 930 行以下）— §10「上限と測り直し」を足す。`new_shared` の呼び出し 2 か所（356・566 行）に控えを足す。
- `crates/areka-emo-text/src/draw_probe_invariant_tests.rs`（301 行）— 場所の間の値の一致（要件 2.3・2.4）の試験を置く。styled の側が 1,000 行の目安に近づいたときの受け皿も兼ねる。
- `crates/areka-emo-text/src/viewbox_draw_decoration_face_tests.rs` — `new_shared` の呼び出し 1 か所（233 行）に控えを足す。
- `crates/areka-emo-text/src/actor_decoration_tests.rs` — `build_actor_render` の呼び出し 1 か所（369 行）に新しい控えを足す。
- `crates/areka-emo-text/src/writing.rs` — `WritingMode` の derive に `Hash` を足す（`ProbeCond` の鍵に要る）。

`tests/`・`examples/` は触らない（`DWriteMetrics::new` の形を変えないため）。`draw_format_metrics_tests.rs` は上の 1 行と母数だけ。`draw_catalog.rs`・`viewbox_draw.rs` も触らない。

## System Flows

### 字を引く・測る・入れる

```mermaid
sequenceDiagram
    participant Layout as LayoutEngine
    participant M as DWriteMetrics
    participant T as TalkProbes
    participant C as ProbeCache
    Layout->>M: advance or advance_styled or horizontal_ink
    M->>M: sync_talk
    alt default look and one scalar
        M->>C: kept cond and char
        C-->>M: hit returns value
    end
    M->>T: get key and text
    T-->>M: hit returns value or remembered failure
    M->>T: is_suppressed key
    M->>M: probe with the same format as today
    M->>C: note_probe
    alt default look and one scalar and success
        M->>C: keep cond char value
    else otherwise
        M->>T: insert key text result
    end
    T->>C: admit bytes
    C-->>T: admitted or refused
```

- 既定の見た目の 1 スカラーの字だけが残す段を引く。それ以外（既定でない見た目・クラスタ・失敗）は今と同じ台詞の段に入る。
- 引きは書き込みをしない（残す段の引きは `(CondId, char)` の 1 回の検索だけ）。

### 入れるときの許し（上限に届いたとき）

```mermaid
flowchart TD
    Start[admit bytes] --> Fit{weight plus bytes within cap}
    Fit -->|yes| Accept[accept and add weight]
    Fit -->|no| First[log info once per cache lifetime]
    First --> ClearStale[drop every stale talk table whose talk epoch has advanced]
    ClearStale --> Fit1{fits now}
    Fit1 -->|yes| Accept
    Fit1 -->|no| ClearKept[drop the whole kept table and free unowned cond slots]
    ClearKept --> Fit2{fits now}
    Fit2 -->|yes| Accept
    Fit2 -->|no| ClearOwn[drop the successes of the own talk table]
    ClearOwn --> Fit3{fits now}
    Fit3 -->|yes| Accept
    Fit3 -->|no| Refuse[refuse and do not store]
```

- 最初に捨てるのは、台詞の番号が進んだ場所（黙った場所の前の台詞を含む）の古い台詞の段。どれもその場所が次に字を測るとき `sync_talk` で捨てられる物なので、先に捨てても測り直しは増えない。古い表は全部捨てるので、席の並びにも頼らない。
- 空け方は「表を丸ごと手放す」だけで、表の並び（`RandomState`）に頼らない。同じ使い方なら同じ字が残り、同じ字が捨てられる（要件 3.3）。
- 空けた表は器（確保した配列）ごと手放す。器を残すと、重みが 0 でも実のバイトが残り、上限の計算が崩れる。
- 断ったとき: 成功は覚えずに値だけ返す（次に要るとき測り直す）。失敗はその見た目を「この台詞のあいだ測らない」に入れる（下の「測れなかった字」）。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 上限は場所をまたいだ合計で 1 つ | ProbeCache・TextLayerRuntime | `ProbeCache::new`・`admit` | 入れるときの許し |
| 1.2 | 場所が増えても合計 ≤ 上限 | ProbeCache・TalkProbes | `admit`（帳簿を通らずに伸びる表が無い） | 入れるときの許し |
| 1.3 | 超えるなら捨てて上限以下に | ProbeCache | `admit` の空け方 | 入れるときの許し |
| 1.4 | 1 つの台詞で上限を超えても描き切る | ProbeCache・TalkProbes・DWriteMetrics | `admit` の断り・断られた成功は値だけ返す | 入れるときの許し |
| 1.5 | 場所を除いたら上限の外に残さない | DWriteMetrics（Drop）・ProbeCache | `release`・`leave`（残す段の字は上限の内に数え続ける） | — |
| 1.6 | 上限での最大 < 24.64 MB をバイトで記録 | 重みの定数・ProbeCache | 「上限の大きさの計算」の節・重みの式の試験 | — |
| 1.7 | emo2 と 7,000 字 × 見た目 2 つで届かない | 上限の値 | `PROBE_CACHE_CAP_BYTES` | — |
| 2.1 | 捨てた字の測り直しは同じ値 | DWriteMetrics | `probe` を変えない・同じ書式で測る | 字を引く・測る・入れる |
| 2.2 | 上限の有無で並びと見た目を変えない | DWriteMetrics・ProbeCache | 値は測りの条件と字だけで決まる | 字を引く・測る・入れる |
| 2.3 | ほかの場所の値を返さない | ProbeCond | 残す段の鍵＝`(CondId, char)`・台詞の段は場所ごと | 字を引く・測る・入れる |
| 2.4 | 装飾なしの値は束縛書式の値と 1 ビットも違わない | DWriteMetrics・ProbeCond | 残す段に入るのは束縛書式で測った値だけ・同じ条件の束縛書式は同じ設定 | 字を引く・測る・入れる |
| 3.1 | 台詞の切れ目で残す字の決まりは今と同じ | DWriteMetrics・TalkProbes | 残す段＝既定の 1 スカラーの成功・`sync_talk` が台詞の段を作り直す | — |
| 3.2 | 上限前は残す字を捨てず測り直さない | ProbeCache | 残す段は上限に届くまで空けない | — |
| 3.3 | 捨てる字の選び方は 1 つで決定論 | ProbeCache | 空け方は表を丸ごと手放すだけ | 入れるときの許し |
| 4.1 | 測れない字の error を重ねない | TalkProbes | 失敗は台詞の段に覚え、上限では捨てない・断られた失敗は見た目ごと測らない | 入れるときの許し |
| 4.2 | 初めて上限に届いたら info を 1 行だけ | ProbeCache | `reached: Cell<bool>` | 入れるときの許し |
| 4.3 | 既存の記録の行を変えない | DWriteMetrics | 既存の `warn!`・`error!` の行に触らない | — |
| 5.1 | 上限前は測り直しを増やさない | ProbeCache・DWriteMetrics | 上限前は何も空けない・引きは書き込まない | — |
| 5.2 | release の long の走りで判定が通る | 検証の手順 | `invoke-perf-run.ps1`・`judge-perf.py` | — |
| 5.3 | 通らないとき走りの数と測った回数を並べる | ProbeCache（台詞の切れ目の累計の記録）・検証の手順 | 控えの累計の記録の `probes` | — |
| 6.1 | 3 つ以上の場所で上限を超えない | 試験 | `ProbeCache::with_cap`・`weight` | — |
| 6.2 | 捨てた字の測り直しがビットで同じ | 試験 | `probes`・`f32::to_bits` | — |
| 6.3 | 見た目か書字方向の違う場所で取り違えない | 試験 | 自前の控えの計測器との突き合わせ | — |
| 6.4 | 台詞の切れ目の決まりと上限前の測り直しなし | 試験 | `fonts().forget_talk()`・`probes` | — |
| 6.5 | 合計を試験から読む・実の測り・窓なし | ProbeCache の観測口 | `#[cfg(test)] weight`・`probes`・`cap` | — |
| 6.6 | 既存の試験を全部緑 | 試験 | `cargo test -p areka-emo-text` | — |
| 7.1 | crate の中に閉じ・依存を足さない | File Structure Plan | — | — |
| 7.2 | 新しいソースファイルは控えの 1 つだけ | File Structure Plan（`draw_probe_cache.rs`） | — | — |
| 7.3 | 並走の持ち場に触らない | Boundary Commitments | — | — |
| 7.4 | 1 ファイル 1,000 行 | File Structure Plan の行数 | — | — |
| 7.5 | 測り方・縦書き・候補列・場所の数え方を変えない | Out of Boundary | `probe`・`probe_format_for` の本文を変えない | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| ProbeCache | draw::probe_cache（UI スレッド） | 残す段・条件の表・重みの帳簿と上限を 1 つ持つ | 1.1〜1.7, 3.2, 3.3, 4.2, 5.1, 5.3, 6.5 | TalkProbes (P0) | Service, State |
| TalkProbes | draw::probe_cache | 場所ごとの台詞の寿命の字と、測らない見た目の覚え | 1.4, 1.5, 3.1, 4.1 | ProbeCache (P0) | State |
| ProbeCond | draw::probe_cache | 値を決める書式の入力そのもの（場所の間の共有の鍵） | 2.3, 2.4 | FontFace (P0) | — |
| DWriteMetrics（改） | draw::metrics | 2 段の引きと入れ・台詞の切れ目・除くときの返し | 1.5, 2.1〜2.4, 3.1, 4.1, 4.3, 5.1 | ProbeCache (P0)・FontCatalog (P0) | Service |
| TextLayerRuntime（改） | actor | 控えを 1 つ作って持ち、場所の描画資源へ渡す | 1.1, 1.2 | ProbeCache (P0) | State |
| build_actor_render（改）・present_frame の装着の枝（改） | actor | 控えの `Rc` の写しを計測器へ渡す | 1.1 | ProbeCache (P0) | — |

### draw::metrics

#### ProbeCache

| Field | Detail |
|-------|--------|
| Intent | 全部の文字の場所の控えの重みを 1 つの上限で数え、残す段を持つ |
| Requirements | 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, 3.2, 3.3, 4.2, 5.1, 5.3, 6.5 |

**Responsibilities & Constraints**
- 残す段 `kept: RefCell<HashMap<(CondId, char), GlyphProbe>>` の唯一の持ち主。入るのは「場所の既定の見た目の束縛書式で測った、1 スカラーの成功した字」だけ。
- 条件の表 `conds: RefCell<Vec<CondSlot>>`（`CondSlot { cond: Option<ProbeCond>, owners: u32, charged: bool }`・空いた番号は使い回す）。同じ条件の計測器は同じ番号を引く。条件の重みは、その条件の最初の字を残す段へ入れるときに件の重みと一緒に `admit` へ通す（`charged`）。持ち主が 0 になった条件は、字を持たなければすぐ空け、字を持てば上限で空けるまで残す（その条件の字は上限の内に数え続ける・要件 1.5）。字をまだ持たない条件は、それを持つ計測器（場所）の決まった分として数える。
- 台詞の段の席 `talks: RefCell<Vec<Option<TalkSlot>>>`（`TalkSlot { fonts: Rc<FontCatalog>, epoch: u64, probes: TalkProbes }`・空いた番号は使い回す）。`epoch` はその表の件が属する台詞の番号で、`fonts.talk_epoch() != epoch` の席は古い（もう用の無い）表。
- 重みの帳簿 `weight: Cell<usize>` は、残す段の件・字を持つ条件・全部の場所の台詞の段の件と鍵の重みの合計。帳簿を通らずに伸びる表は無い（要件 1.2）。
- 上限 `cap: usize`（本番は `PROBE_CACHE_CAP_BYTES`＝4 MiB）。入れる前に必ず `admit` を通し、帳簿が `cap` を超える状態を作らない。
- 1 度だけの記録の印 `reached: Cell<bool>`、累計 `probes: Cell<u64>`（測った回数）・`overflows: Cell<u64>`（空けた回数）・`peak: Cell<usize>`（帳簿の最大）。
- UI スレッド専有。`Rc` で共有し、`Send` にしない。

**Dependencies**
- Inbound: DWriteMetrics — 引き・入れ・測った回数・持ち主の出入り (P0)
- Inbound: TextLayerRuntime — 作る・持つ (P0)
- Outbound: TalkProbes — 上限で空けるとき、古い台詞の段を丸ごと捨て、なお足りなければ入れようとしている場所の台詞の段の成功を捨てる (P0)
- Outbound: FontCatalog — 席ごとに台詞の番号を読む（`talk_epoch`・読むだけ） (P0)
- External: `tracing` — info の行 1 つと debug の行 1 つ (P1)

**Contracts**: Service [x] / State [x]

##### Service Interface

```rust
/// 字の幅の控え（全部の文字の場所で 1 つ・UI スレッド専有）。
pub(crate) struct ProbeCache { /* 上の欄 */ }

/// 残す段の測りの条件の番号（条件の表の添字）。
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct CondId(u32);

impl ProbeCache {
    /// 本番の上限（`PROBE_CACHE_CAP_BYTES`）の控え。
    pub(crate) fn new() -> ProbeCache;
    /// 試験だけの小さい上限の控え。
    #[cfg(test)]
    pub(crate) fn with_cap(cap: usize) -> ProbeCache;

    /// 計測器が生まれたときに条件を引く（無ければ足す・重みはまだ足さない）。持ち主を 1 増やす。
    fn enter(&self, cond: ProbeCond) -> CondId;
    /// 計測器を捨てるときに持ち主を 1 減らす（字を持たない条件はすぐ空け、字を持つ条件は上限で空けるまで残す）。
    fn leave(&self, id: CondId);
    /// 残す段を引く（書き込みなし）。
    fn kept(&self, id: CondId, ch: char) -> Option<GlyphProbe>;
    /// 残す段へ入れる（条件の最初の字なら条件の重みも一緒に `admit` へ通す・断られたら入れない）。
    /// `admit` が残す段を空けて条件の `charged` を下ろした後は、条件の重みの要否を数え直してから入れる
    /// （空ける前に `charged` だった条件の字を、件の重みだけで入れない）。
    fn keep(&self, id: CondId, ch: char, probe: GlyphProbe, own: TalkId);
    /// `bytes` を足せるようにする。足せたら帳簿に足して true。空け方は「入れるときの許し」の図。
    fn admit(&self, bytes: usize, own: TalkId) -> bool;
    /// 計測器が生まれたときに台詞の段の席を 1 つ取る（台帳の写しと今の台詞の番号を持つ）。
    fn join_talk(&self, fonts: Rc<FontCatalog>) -> TalkId;
    /// 台詞の段を引く・入れる（入れは `admit` を通す・断られた失敗は見た目ごと測らない）。
    fn talk_get(&self, own: TalkId, key: &FontKey, text: &str) -> Option<Option<GlyphProbe>>;
    fn talk_insert(&self, own: TalkId, key: &FontKey, text: &str, probe: Option<GlyphProbe>);
    fn talk_suppressed(&self, own: TalkId, key: &FontKey) -> bool;
    /// 台詞の切れ目: 席の表を器ごと手放して重みを返し、席の台詞の番号を今の番号にする。
    fn reset_talk(&self, own: TalkId);
    /// 計測器を捨てるとき: 席の表を手放して重みを返し、席を空ける。
    fn leave_talk(&self, own: TalkId);
    /// probe を 1 回測ったことを数える（上限で捨てた字の測り直しも含む）。
    fn note_probe(&self);

    #[cfg(test)] pub(crate) fn weight(&self) -> usize;
    #[cfg(test)] pub(crate) fn probes(&self) -> u64;
    #[cfg(test)] pub(crate) fn cap(&self) -> usize;
}

```

- Preconditions: UI スレッドから呼ぶ。`admit` の `own` は入れようとしている計測器自身の台詞の段。
- Postconditions: どの呼び出しの後も `weight ≤ cap`。`admit` が true のとき帳簿に `bytes` が足されている。空けた表は器ごと手放されている。
- Invariants: `weight` ＝ 残す段の件数 × `KEPT_ENTRY_BYTES` ＋ `charged` の条件の重みの和 ＋ 全部の席の `TalkProbes::weight` の和。残す段のどの鍵の `CondId` も `charged` の条件を指す。上限で残す段を空けると、全部の条件の `charged` を下ろして重みを返し、持ち主 0 の条件の番号を空ける。

##### State Management
- 状態: 帳簿の重み・残す段・条件の表・1 度の印・累計。
- 寿命: `TextLayerRuntime` と同じ。再追従・スコープを忘れる・装置の作り直しでは残る（同じ条件の場所が作り直されたら、残す段の字をそのまま引く）。
- 並行: なし（UI スレッド専有・`RefCell` の借用は 1 呼び出しの中で閉じる）。

**Implementation Notes**
- Integration: `TextLayerRuntime::new` が `Rc::new(ProbeCache::new())` を 1 つ作る。`DWriteMetrics::new`（試験と example の入口）は自前の控えを 1 つ作る。
- Validation: `weight ≤ cap` は試験が測るたびに確かめる（6.1）。重みの定数は試験が `size_of` から下限を出して確かめる（1.6）。
- Risks: 1 つの台詞だけで上限を超える台本では、配置をやり直すたびに上限で空けて測り直す（下の「Performance」）。

#### TalkProbes

| Field | Detail |
|-------|--------|
| Intent | 場所ごとの台詞の寿命の字（既定でない見た目・クラスタ・失敗）と、この台詞のあいだ測らない見た目を持つ（`ProbeCache` の席の中身・計測器は `TalkId` で指す） |
| Requirements | 1.4, 1.5, 3.1, 4.1 |

**Responsibilities & Constraints**
- `by_key: HashMap<FontKey, HashMap<Arc<str>, Option<GlyphProbe>>>`（今の `cache` と同じ形・`None`＝測れなかった）、`suppressed: Vec<FontKey>`（この台詞のあいだ測らない見た目）、`weight: usize`（自分の重み）。
- 入れる: 新しい鍵なら `TALK_KEY_BYTES`、件ごとに `talk_entry_bytes(text.len())` を `admit` に通す。
- 台詞の切れ目（`reset`）と計測器を捨てるとき、上限で古い表として捨てるとき: 全部を器ごと手放し、重みを帳簿へ返す。
- 上限で空けるとき（`drop_successes`）: `Some` の件だけを捨てる。失敗（`None`）と `suppressed` は台詞の終わりまで残す。器は作り直して手放す。
- `suppressed` は試験用書式の記憶（`probe_formats`）と同じく、台詞で使う見た目の種類の数でしか伸びないので帳簿に数えない（要件の範囲外の決まりと同じ扱い）。

**Contracts**: State [x]

```rust
#[derive(Default)]
struct TalkProbes {
    by_key: HashMap<FontKey, ProbesByText>,
    suppressed: Vec<FontKey>,
    weight: usize,
}

impl TalkProbes {
    fn get(&self, key: &FontKey, text: &str) -> Option<Option<GlyphProbe>>;
    fn is_suppressed(&self, key: &FontKey) -> bool;
    /// 入れる（`ProbeCache::talk_insert` が `admit` の後に呼ぶ）。断られた失敗はその見た目を `suppressed` に入れる。断られた成功は捨てる。
    fn insert(&mut self, admitted: bool, key: &FontKey, text: &str, probe: Option<GlyphProbe>);
    /// 成功の件だけを器ごと手放し、手放した重みを返す（失敗と suppressed は残す）。
    fn drop_successes(&mut self) -> usize;
    /// 全部を器ごと手放し、手放した重みを返す（台詞の切れ目・計測器を捨てるとき）。
    fn reset(&mut self) -> usize;
}
```

#### ProbeCond

| Field | Detail |
|-------|--------|
| Intent | 字の値を決める書式の入力そのもの（`try_create_format` の引数と書字方向） |
| Requirements | 2.3, 2.4 |

```rust
#[derive(Clone, PartialEq, Eq, Hash)]
struct ProbeCond {
    family: String,     // FontFace::family
    weight: i32,        // face.weight_with(bold).0
    style: i32,         // face.style_with(italic).0
    stretch: i32,       // face.stretch.0
    height_bits: u32,   // ResolvedFont::height.to_bits()
    mode: WritingMode,
}
```

- 作るところでは `let FontFace { family, weight, stretch, style } = &picked.face;` のように `FontFace` の欄を全部ほどく（`is_default_look` と同じ形）。`FontFace` に欄が増えたとき、`ProbeCond` へ足し忘れるとコンパイルが通らない。
- 作るのは `DWriteMetrics::new_shared` だけで、束縛書式に渡したのと同じ `picked.face`・`looks.default.bold`／`italic`・`font.height`・`mode` から作る。太字と斜体は `FontFace::weight_with`／`style_with` を通した後の値で持つ（`try_create_format` が DirectWrite へ渡す値そのもの・locale は定数 `ja-JP`）。
- 同じ `ProbeCond` の束縛書式は同じ設定になる（同じ `try_create_format` の引数 ＋ 同じ `DirectionRecipe::for_mode(mode)`）。よって場所 A が測って入れた値を場所 B が引いても、場所 B の束縛書式で測った値とビットで同じ（要件 2.4。試験で固定する）。
- 書字方向を欄に持つので、横書きと縦書きの場所は同じ字でも別の件になる（要件 2.3）。

#### DWriteMetrics（改）

| Field | Detail |
|-------|--------|
| Intent | 2 段の控えを引き、無ければ今と同じ書式で測って入れる |
| Requirements | 1.5, 2.1, 2.2, 2.3, 2.4, 3.1, 4.1, 4.3, 5.1 |

**Responsibilities & Constraints**
- 欄: `cache` を外し、`probes: Rc<ProbeCache>`・`cond: CondId`・`talk: TalkId`（`ProbeCache` の席の番号）を足す。ほかの欄（`format`・`fonts`・`default_key`・`probe_formats`・`seen_epoch` ほか）は今のまま。
- 既定の見た目の引き（`advance`・`horizontal_ink`・`advance_styled`／`horizontal_ink_styled` の既定の枝）: 1 スカラーなら残す段 → 台詞の段 → 測らない見た目か → 束縛書式で `probe`。成功の 1 スカラーは残す段へ、それ以外は台詞の段の `default_key` の下へ入れる。
- 既定でない見た目の引き: 台詞の段 → 測らない見た目か → 試験用書式（`probe_format_for`・今のまま）で `probe`。結果は台詞の段へ入れる。
- `probe` を呼ぶたびに `note_probe`。
- `sync_talk`: 台帳の番号が進んでいたら、`probe_formats` を空にし、`probes.reset_talk(talk)` を呼ぶ（上限で先に古い表として捨てられていても同じ・空の表を作り直すだけ）。残す段には触らない（要件 3.1・3.2）。
- `Drop`: `probes.leave_talk(talk)` と `leave(cond)`（要件 1.5）。
- 失敗の記録は今どおり `probe` の中（`create_line_layout`・`device_err`）で `error!` が 1 件出る。覚えた失敗と測らない見た目は台詞のあいだ測り直さないので、同じ見た目と字の失敗を重ねて記録しない（要件 4.1）。

**Contracts**: Service [x]

```rust
impl DWriteMetrics {
    /// 自前の台帳と自前の控えで作る（試験・example の入口・形は今のまま）。
    pub fn new(factory: &IDWriteFactory2, font: &ResolvedFont, mode: WritingMode,
               config: &TextLayerConfig) -> Result<DWriteMetrics, TextLayerError>;
    /// 台帳と控えを共有して作る（本番は build_actor_render だけが呼ぶ）。
    pub(crate) fn new_shared(factory: &IDWriteFactory2, font: &ResolvedFont, mode: WritingMode,
                             config: &TextLayerConfig, fonts: Rc<FontCatalog>,
                             probes: Rc<ProbeCache>) -> Result<DWriteMetrics, TextLayerError>;
    /// 試験の観測口（今のまま）: 残す段のこの計測器の条件の件と、自分の台詞の段の成功の件の数。
    #[cfg(test)] pub(super) fn cached_probe_count(&self) -> usize;
}
impl Drop for DWriteMetrics { /* 台詞の段の席を空けて重みを返し、条件の持ち主を減らす */ }
```

- Preconditions: `new_shared` の `font` は `FontCatalog::pick` を通す前の解決済みフォント（今と同じ）。
- Postconditions: `GlyphMetrics` の各関数の戻り値は、今の実装が同じ入力で返す値と同じ（控えの有無・上限の有無に依らない）。
- Invariants: 残す段に入るのは `self.format`（束縛書式）で測った値だけ。`cached_probe_count` の意味（成功の件の数・失敗は数えない）は今の試験の期待のまま。

### actor

#### TextLayerRuntime・build_actor_render・present_frame の装着の枝（改）

| Field | Detail |
|-------|--------|
| Intent | 控えを 1 つ作って持ち、場所の描画資源を作るたびに `Rc` の写しを渡す |
| Requirements | 1.1, 1.2 |

**Implementation Notes**
- Integration: `TextLayerRuntime` に `probe_cache: Rc<ProbeCache>` を足し、`new` で `Rc::new(ProbeCache::new())`。`present_frame` の装着の枝は `let config = runtime.config;` の隣で `let probes = Rc::clone(&runtime.probe_cache);` を取り、`build_actor_render(core, attach, &resolved.font, resolved.mode, &config, probes, actor)` を呼ぶ。`build_actor_render` は `DWriteMetrics::new_shared(…, fonts, probes)` に渡す。台帳は今どおり場所ごとに 1 つ作る。
- Validation: 本番の `new_shared` の呼び手が 1 か所のままであること（`grep`）。
- Risks: なし（`Rc` の写しは参照の数を 1 つ増やすだけ）。

## Data Models

### Domain Model

- **残す段の件**: `(CondId, char) → GlyphProbe`。全部の場所で 1 つ。台詞をまたいで残る。上限で空けるときだけ丸ごと消える。
- **測りの条件**: `ProbeCond`（値を決める入力）。番号で引き、持ち主（計測器）の数を持つ。
- **台詞の段の件**: 場所ごとの `FontKey → 字 → Option<GlyphProbe>`。台詞の切れ目・計測器を捨てるときに丸ごと消える。上限で空けるときは成功だけ消える。
- **測らない見た目**: 場所ごとの `FontKey` の列。台詞の切れ目で消える。
- **帳簿**: 全部の重みの和。`≤ cap` を常に満たす。

### 重みの定数と上限の大きさの計算（要件 1.6 の記録）

重みは「その件が上限の下で実際に占めうる最大のバイト」で置く。std の `HashMap`（hashbrown）は 2 の冪の枠を取り、詰まりの上限は 7/8、伸びた直後の詰まりは 7/16 なので、1 件の最悪は「1 枠（件の大きさ ＋ 制御 1 バイト）× 16/7」。Windows の既定のヒープは 16 バイト刻みで、塊ごとに 16 バイトの頭書きを足す。

| 重み | 式 | 値 |
|---|---|---|
| `KEPT_ENTRY_BYTES`（残す段の 1 件） | `size_of::<((CondId, char), GlyphProbe)>()` ＝ 24、＋制御 1 ＝ 25、× 16/7 ＝ 57.2 → 16 刻みへ | **64** |
| `talk_entry_bytes(len)`（台詞の段の 1 件） | 枠 `size_of::<(Arc<str>, Option<GlyphProbe>)>()` ＝ 40、＋1 ＝ 41、× 16/7 ＝ 93.8 → 96。`Arc<str>` の塊 ＝ 頭書き 16 ＋ `round_up(16 + len, 16)` | **112 ＋ round_up(16 + len, 16)**（1 スカラーの仮名・漢字＝144） |
| `TALK_KEY_BYTES`（台詞の段の 1 鍵） | 外の枠 `size_of::<(FontKey, ProbesByText)>()` ＝ 80、＋1、× 16/7 ＝ 185 → 192。内の表の最小の確保（4 枠 × 41 ＋ 制御 20 ＋ 頭書き 16 ＝ 200 → 208）。`FontKey` の名前の列は `Arc` の写しで、同じ台詞の `probe_formats` が同じ塊を持つので増えない | **512**（切り上げ） |
| `cond_bytes(family)`（条件 1 つ） | `size_of::<CondSlot>()` ＝ 56 × 2（`Vec` の伸びの余り）＝ 112 → 128、＋ 名前の塊 `round_up(len, 16) + 16` | **144 ＋ round_up(len, 16)** |

- 上限 `PROBE_CACHE_CAP_BYTES` ＝ 4 MiB ＝ 4,194,304（帳簿の重み）。残す段だけなら 65,536 件。
- 実の大きさの最大 ＝ 帳簿（≤ 4,194,304）＋ 伸びの瞬間の古い枠。1 つの表が伸びる瞬間だけ、古い枠（詰まり 7/8）と新しい枠（2 倍）が並ぶ。残す段で 1 件あたり 25 × 8/7 ＝ 28.6 バイトの上乗せ（重み 64 の 0.45 倍）、台詞の段で 41 × 8/7 ＝ 46.9（重み 144 の 0.33 倍）。よって最大は 4,194,304 × 1.45 ＝ **6,081,741 バイト（約 6.1 MB）**、`idle-memory-growth` の private の底 246.4 MB の **約 2.5 %**（10 % ＝ 24.64 MB より小さい）。
- 場所ごとの決まった分（空の `TalkProbes` の欄 約 80 バイト・`TalkSlot` の台帳の写しと台詞の番号・`ProbeCache` の欄）は字の数で伸びず、描画資源の一部として数える（上限の外の伸びではない）。
- 今との比べ: 割り当て済みの字を全部測ると、今は場所 1 つで約 9.3〜17.1 MB、場所 N つでその N 倍。直した後は場所の数に依らず約 6.1 MB 以下。

### 上限の値が届かないことの見込み（要件 1.7）

| 使い方 | 残す段 | 台詞の段（見込み） | 帳簿 | 上限に対し |
|---|---|---|---|---|
| emo2 の走り（場所 2 つ・1 場所 448 件以下・同じ条件なら共有） | 896 件 × 64 ＝ 57,344 | 数 KB | 約 0.06 MB | 1.5 % |
| JIS 第 1・第 2 水準＋仮名・英数・記号 約 7,000 字 × 見た目の違う場所 2 つ | 14,000 × 64 ＝ 896,000 | 長い台詞 1 本で 1,000 件 × 144 ＋ 10 鍵 × 512 ＝ 149,120 | 約 1.05 MB | 25 % |
| 同じ 7,000 字 × 見た目の違う場所 6 つ（スコープ 2 ＋ 箱 4） | 42,000 × 64 ＝ 2,688,000 | 同上 | 約 2.84 MB | 68 % |

どれも上限に届かず、字を捨てない。

## Error Handling

### Error Strategy

- **測れない字**（`probe` が `Err`）: 今どおり `create_line_layout`／`device_err` の中で `error!` が 1 件。台詞の段に `None` で覚え、台詞のあいだ測り直さない。上限で空けても失敗の件は捨てない（捨てると測り直して `error!` を重ねる・要件 4.1）。
- **上限で失敗を覚えられない**（`admit` が古い台詞の段・残す段・自分の成功を全部空けてもなお断った）: その見た目を `suppressed` に入れ、その台詞のあいだその見た目は測らずに縮退値（`FixedMetrics` と同じ式）を返す。`error!` はもう出ない。古い台詞の段は上限で先に捨てるので、上限を埋めうるのは「今の台詞の、全部の場所の失敗と、ほかの場所の今の台詞の成功」だけになる。この状態は、今の台詞のうちに DirectWrite が上限ぶん（約 3 万件）に近い別々の字の測りに失敗したとき（装置が壊れているとき）だけ起きる。**この状態でだけ、その見た目の後の字は、測れば成功したかもしれない字も縮退値になる（要件 2.2・2.4 の字面から外れる唯一の場合）**。上限（1.2・1.4・1.6）と記録の重なりなし（4.1）を同時に守るため、この 1 つの場合を受け入れる（設計の議論で確定）。
- **上限で成功を覚えられない**: 値をそのまま返し、覚えない（次に要るとき測り直す・値は同じ）。記録しない（字ごとの記録は溢れの元）。
- **試験用書式を作れない**: 今のまま（`probe_formats` に `None`・`error!` は台詞ごとに 1 回）。
- panic しない。新しい失敗の経路（`Err` を返す道）は作らない。

### Monitoring

- 上限に初めて届いたとき（`admit` が初めて `weight + bytes > cap` を見たとき）、info を 1 行（控えが生きている間に 1 回）: 文言「字の幅の控えが上限に届いた——成功した字を捨てて、要るときに測り直す」、欄 `cap`・`weight`・`kept`（残す段の件数）・`conds`。target は既定（`areka_emo_text::draw::probe_cache`）。既定の `RUST_LOG`（`info,…`）で実走の記録に載る。字を捨てるたびには出さない（要件 4.2）。
- 台詞の切れ目（`ProbeCache::reset_talk` の中・前の行から測った回数が増えたときだけ）、debug を 1 行（控え全体で 1 行・場所の数によらない）: 文言「字の幅の控えの累計」、欄 `probes`（測った回数・上限で捨てた字の測り直しを含む）・`overflows`（空けた回数）・`peak`（帳簿の最大）・`cap`。target は `areka_emo_text::draw::probe_cache`。待機の走りの判定が通らなかったときに並べる数（要件 5.3）の源。
- 控えを閉じるとき（`Drop`）に出す形は、短い走りで本番の終わりの `run.log` に残らなかったので取らない。検証の手順の走りは `invoke-perf-run.ps1 -RustLogExtra 'areka_emo_text::draw::probe_cache=debug'` を足してこの行を載せる（`tools/perf` は直さない）。
- 既存の行（`warn!`・`error!` の文言・欄・レベル・target）は変えない（要件 4.3）。

## Testing Strategy

試験は実の DirectWrite で測り、窓・画面・GPU を使わない（要件 6.5）。小さい上限は `ProbeCache::with_cap` で作る（要件 6.1 の許し）。置き場は `draw_metrics_styled_tests.rs` の新しい節「§10 上限と測り直し」（`metrics` の子なので非公開の型に届く）を基本とし、場所の間の値の一致は `draw_probe_invariant_tests.rs` に置く。どちらも 1,000 行の目安を守る（要件 7.4）。

### Unit Tests（帳簿と空け方・DirectWrite を使わない）

1. **重みの式の下限**（1.6）: `KEPT_ENTRY_BYTES`・`talk_entry_bytes`・`TALK_KEY_BYTES`・`cond_bytes` が、`size_of` から出した「1 枠 × 16/7 ＋ 塊」の下限以上であること。型が太ると赤。
2. **失敗は空けても残る**（4.1）: 失敗と成功を入れた `TalkProbes` で `drop_successes` を呼ぶと、成功だけ消えて失敗の件は引ける。帳簿の重みが成功の分だけ減る。
3. **断られた失敗は見た目ごと測らない**（4.1・1.4）: 上限を小さくした控えで失敗だけを入れ続けると、断られたところで `is_suppressed` が真になり、帳簿は上限を超えない。

### Integration Tests（実の DirectWrite・`DWriteMetrics` を通す）

1. **3 つ以上の場所で上限を超えない**（6.1・1.1〜1.4・3.3・4.2）: `with_cap(16 KiB)` の控えを、見た目の違う 3 つの計測器（横書き 12・横書き 16・縦書き 12）で共有し、各 300 字の別々の漢字を既定の見た目と既定でない見た目で測る。測るたびに `weight() ≤ cap()` と、帳簿の重みが不変条件の式（残す段の件 ＋ `charged` の条件 ＋ 全部の台詞の段）と一致すること（残す段を空けた直後に、空ける前から `charged` だった条件の字を入れる場合を含む）。`count_levels` で上限に届いた info が 1 件だけ。同じ順で 2 回回すと、各回の `probes()` の数が同じ（決定論）。
2. **捨てた字の測り直しがビットで同じ**（6.2・2.1・2.2）: 「あ」と「𠮷」とクラスタ 1 つを測って値を控え、上限を超える字を測って空けさせ（`probes()` の増えで空いたことを確かめる）、同じ字を測り直すと送り幅とインクの 4 つの `f32` が `to_bits` で同じ。
3. **見た目か書字方向の違う場所で取り違えない**（6.3・2.3）: 大きさ 12 と 24、横書きと縦書きの計測器が同じ控えを共有して同じ字を交互に測り、各値が「自前の控えで作った同じ見た目・同じ向きの計測器」の値とビットで同じ。`draw_probe_invariant_tests.rs` に置く。
4. **同じ条件の場所は残す段を共有し、値は束縛書式の値と同じ**（2.4）: 同じフォントの計測器 2 つで、1 つ目が測った字を 2 つ目が引くと `probes()` が増えず、値は自前の控えの計測器の値とビットで同じ。`draw_probe_invariant_tests.rs` に置く。
5. **台詞の切れ目の決まりと、上限前の測り直しなし**（6.4・3.1・3.2・5.1）: 既定の 1 スカラー・既定のクラスタ・既定でない見た目を測ってから `fonts().forget_talk()`。既定の 1 スカラーは `probes()` を増やさずに引け、クラスタと既定でない見た目は測り直す（既存の `a_new_talk_*` の 2 本はそのまま緑）。
6. **場所を除くと台詞の段は上限の外に残らない**（1.5）: 計測器を捨てると帳簿が台詞の段の分だけ減り、残す段の分は残る。同じ条件で作り直した計測器は残す段の字を `probes()` を増やさずに引く。
7. **黙った場所の古い台詞の段を上限で先に捨てる**（1.2・1.4・2.2・4.1）: 小さい上限の控えを 2 つの計測器で共有し、場所 A が既定でない見た目で多くの字を測ってから台帳の台詞の番号を進め（A は測らない＝遅い揃えが走らない）、場所 B が字を測り続ける。上限に届いたとき A の古い表が先に捨てられ、B の残す段の字は捨てられず、B の失敗を 1 件入れても `suppressed` にならない。

### 既存の試験（6.6）

- `cargo test -p areka-emo-text` を全部緑。`cached_probe_count`・`probe_format_creations`・`an_unbuildable_key_logs_one_error_per_talk`・`draw_format_metrics_tests.rs` の字面の檻（`probe_format_for` の署名・顔の導出・`try_create_format(` の数 1）を含む。

### Performance（待機の走り・要件 5.2・5.3）

1. 直しの後の release 版で、排他テストの机を取り、`tools/perf/invoke-perf-run.ps1 -Profile long -Build release`（`-ConfirmQuiet` か `-AutoQuiet`）で待機の走りを 1 本取る。short は判定の道具が合格を返さないので使わない。
2. `tools/perf/judge-perf.py --mode verdict --build release` で判定し、判定の行と走りの記録の場所を spec の記録に残す。机は走りのあいだだけ持ち、終わったらすぐ返す。
3. 判定が通らなければ、走りの数と、控えの累計の記録（最後の行）の `probes`・`overflows`・`peak` を並べて記録し、通ったものとして扱わない。
- 同じウェーブの `idle-alloc-churn` のメモリの走りは机なしで並走するので、CPU を採否に使うこの走りは机を取って時刻を分ける。

## Performance & Scalability

- **上限前の CPU**（5.1）: 引きは書き込みをしない。残す段の鍵は `(u32, char)` で、今の「`FontKey` の検索 ＋ `Arc<str>` の文字列の検索」より軽い。上限に届くまで何も空けないので、測る回数は今以下（同じ条件の場所の重複が消え、再追従で作り直した場所も残す段を引くので、むしろ減る）。
- **待機**: 台詞が止まっている間は `FrameMemo` が配置を省き、控えを引かない。待機の CPU に効くのは台詞の表示中の配置だけ。
- **上限に届いた後**: 空けた直後の配置で、今の台詞の字を測り直す（台詞 1 本の字の数まで・1 回）。空けるのは上限ぶんの新しい字を測った後なので、上乗せは「台詞の字の数 ÷ 上限の件数」の割合に収まる。
- **1 つの台詞だけで上限を超える台本**（1.4）: 配置をやり直すたびに残す段を空けて測り直す（循環する使い方では、どの捨て方でも同じ）。描き切るが重い。上限は実の使い方の数倍に置いてある（上の見込みの表）。

## Open Questions / Risks

設計の議論で確定した決め（2026-12-07・全部推奨案）:

1. **黙った場所の古い台詞の段**: 全部の場所の台詞の段を `ProbeCache` が席として持ち、上限に届いたら、台詞の番号が進んだ古い表を最初に捨てる（上の「入れるときの許し」）。値が縮退値に変わるのは、今の台詞の失敗で上限が埋まったとき（装置が壊れているとき）だけに狭まる（Error Handling）。
2. **新しいソースファイル 1 つ**: 控えの型（`ProbeCache`・`TalkProbes`・`TalkSlot`・`ProbeCond`・`CondId`・`TalkId`・重みの定数）を `draw_probe_cache.rs` に置く（ウェーブ C36 の「emo-text に新しいファイルを足す 1 本だけの席」はこの spec が取る・要件 7.2 を改めた）。
3. **空け方**: 上限を超えたら、古い台詞の段 → 残す段 → 自分の台詞の段の成功、の順に表を丸ごと手放す。引きに書き込みを足さない。近似の LRU と 2 世代は採らない。
4. **上限の値**: 重み 4 MiB（残す段だけなら 65,536 件・実の最大 約 6.1 MB・底の 約 2.5 %）。
5. **控えの寿命**: `TextLayerRuntime` と同じ（再追従・装置の作り直しで残す）。同じ書体の名前のまま書体のファイルが入れ替わる（OS の更新）と、残す段の値が古いまま残りうる。めったに無いので受け入れる。
6. **控えの累計の記録**: `Drop` の info は本番の終わりの `run.log` に残らなかったので、台詞の切れ目ごとの debug の行（target `areka_emo_text::draw::probe_cache`）で出す。待機の走りはその target を debug で開ける（Monitoring）。

危険:

- 1,000 行は `file_length_guard_test.rs` が赤にする硬い線。`draw_probe_cache.rs`（見込み 400〜500 行）と `draw_metrics.rs`（見込み 700〜760 行）に分けて収める。試験の 2 ファイルも同じ線を守る（`draw_metrics_styled_tests.rs` が溢れそうなら `draw_probe_invariant_tests.rs` へ）。
- `draw_format_metrics_tests.rs` の字面の檻は、`draw_metrics.rs` の中の `try_create_format(`（括弧つき）の出現数を 1 と数える。新しい doc ではこの関数名を括弧を付けずに書く。
- 試験が `ProbeCache` を上限まで埋めると info が 1 行出る（作って捨てるときの記録は無い）。info を文言や target で絞らずに数える既存の試験は無い（`attach_wiring_test.rs`・`actor_region_collapse_tests.rs`・`tests/areka_balloon_fixture` は文言か target で絞る）。

## Supporting References

- 調べの記録・比べた案・決めの理由: `.kiro/specs/completed/dwrite-metrics-cache-cap/research.md`（「設計の段の調べ」以降）。
- 根拠の数（1 件の大きさ・emo2 の場所の数・private の底）: `.kiro/specs/completed/idle-memory-growth/results/record.md` の A-3 の行と「10 % の決まりの当て方」。

# 設計: panic-report-log-reentry

## Overview

**目的**: 記録の層の中で panic が起きても、panic の受け手が固まらず、2 度目の panic を起こさず、知らせのファイルを残して前の受け手（標準の panic の文と巻き戻し）まで進むようにする。
**使う人**: areka の利用者と開発者。落ちたときの手がかり（知らせのファイル・標準の panic の文・`get_log` の error の控え）を失わずに済む。
**変わること**: `log_history::init()` が積む購読者全体を 1 つの包み（`Marked`）で包み、購読者が層を呼んでいる間だけスレッドごとの印を立てる。panic の受け手の本体（`record_panic`）は印が立っていれば error の記録を出さず、ファイルだけ書いて戻る。ふつうの panic の道は今のまま。

### Goals
- 層の中の panic（錠を持ったまま・錠の外の両方）で、受け手が前の受け手まで進む（要件 1）。
- 知らせのファイルは今と同じ形で必ず書きにいく（要件 2）。
- ふつうの panic の error の記録・`get_log` の控え・標準出力は今のまま（要件 3）。
- 層の中の panic の記録を同じ層へ入り直させない（要件 4）。
- 子のプロセスの決定論の試験で固定する（要件 5）。

### Non-Goals
- 層の中の panic を `get_log` の控えや標準出力へ残すこと（別のスレッドへ流し直す案 2 は採らない）。
- tracing-core の再入の見張りに頼る案 4・`try_lock` の案 3。
- 記録の層の働き（控えの件数とバイトの上限・種別の振り分け・`UNKEPT_TARGETS`・写しの窓・標準出力のフィルタ）を変えること。
- 層ごとのフィルタ（tracing-subscriber の `Filtered`）がスレッドに持つ状態を、巻き戻しの後に掃除すること（Error Handling「巻き戻しの後の層ごとのフィルタの状態」）。

## Boundary Commitments

### This Spec Owns
- 「層の中」の印: スレッドごとの印、その読み口 `log_history::inside_layers()`、印を立てて `Drop` で戻す `InsideMark`。
- 印を立てる包み `Marked<S>`（`tracing::Subscriber` の全部のメソッドの転送）と、`init()` がそれで購読者全体を包むこと。
- 試験のための口 `log_history::init_with_layer`（`test-support` の下）。本番の積みと同じ組み立て（`layers_on`）を共有する。
- panic の受け手の判断（`record_panic` の先頭の分かれ道）。
- 層の中の panic を再現する子のプロセスの試験と、印の単体の試験。

### Out of Boundary
- 知らせのファイルの名前と中身の形・`write_report`・`format_header`（`windows-rs-boundary-prep` で決めたもの）。
- 巻き戻しと終了コード（`panic = 'unwind'` のまま）。`install()` の形と `main.rs` の据える順。
- 記録の層 3 つ（標準出力の層・履歴の層・写しの層）とそのフィルタの中身。本物の層に panic の道を作ること。
- 呼び出し口の登録の最中（`register_callsite`）と水準の見込み（`max_level_hint`）の panic。
- 一時の宛先（`set_default`・`CarriedLog`）の扱い。wintf の例や pilot の panic。

### Allowed Dependencies
- `std`・`tracing`（`tracing-core` の `Subscriber` の型を含む）・`tracing-subscriber`（`registry`・`fmt`・`EnvFilter`・`Layer`）。どれも今の依存。
- `areka` → `areka-session`（今の本番の依存）。試験は `areka-session` の `test-support`（今の dev の依存の機能）・`temp-path-kit`・`log-capture-kit`（今の dev の依存）。
- 新しいクレート・新しい機能は無し。`tracing-core` 0.1.36（すでに間接の依存）を直の依存に上げる（ワークスペースの表と `areka-session` の `Cargo.toml` に 1 行ずつ・`Cargo.lock` は `areka-session` の依存の 1 項目）。`Marked` の `current_span` の戻り値 `tracing_core::span::Current` は `tracing` にも `tracing-subscriber` にも出ていないため。

### Revalidation Triggers
- `tracing-core` の版上げ（`Subscriber` に既定の実装つきのメソッドが増えると、`Marked` が転送せず黙って既定の振る舞いになる）。`/update` で版を上げるときは `Subscriber` のメソッドの一覧を `Marked` と突き合わせ直す。
- `log_history::init()` の積みを変えるとき（積みは `layers_on` の 1 か所にあり、試験も同じ組み立てを通る）。
- `main.rs` の据える順（受け手 → ログの出口）を変えるとき。
- 本番で全体の既定の受け手を `init()` 以外の道で据えるとき（`Marked` を通らない受け手では印が立たない）。

## Architecture

### Existing Architecture Analysis
- 受け手 `crates/areka/src/panic_report.rs`（128 行・std と tracing だけ）: `install()` が `report_from_hook` → `Backtrace::force_capture` → `record_panic(temp_dir, …)` → `previous(info)` の順。`record_panic` は `write_report` の成否で `error!` を 2 通り出す。
- 記録の出口 `crates/areka-session/src/log_history.rs`（630 行）: `init()` が `registry().with(fmt + EnvFilter).with(HistoryLayer + HistoryFilter).with(CaptureLayer + CaptureFilter).init()`。層の中で tracing のマクロを呼ばない約束がある。
- `tracing-core` 0.1.36 は、どのスレッドも一時の宛先を据えていないとき（`SCOPED_COUNT == 0`）、全体の既定の受け手へ再入の見張りなしで配る。だから層の中の panic から出た受け手の `error!` は同じ層へもう一度入る（入り直し）。
- 今、「層の中」を知る手段はどこにも無い。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Macro[tracing のマクロ] --> Dispatch[tracing-core の配り]
    Dispatch --> Marked[Marked 包み 印を立てる]
    Marked --> Stack[積み layers_on]
    Stack --> Fmt[標準出力の層 EnvFilter]
    Stack --> History[履歴の層]
    Stack --> Capture[写しの層]
    Stack --> Registry[Registry]
    Marked -.立てる 下ろす.-> Flag[スレッドごとの印 INSIDE]
    Hook[panic の受け手 record_panic] -.読む.-> Flag
    Hook --> File[知らせのファイル]
    Hook --> Macro
    Hook --> Previous[前の受け手]
```

**Architecture Integration**:
- 選んだ形: 案 1b（購読者全体を 1 つの包みで包む）。包みは積みの外側に 1 つだけ置き、積みの中（`Layered`・`Filtered`・`Registry`）の組み立てには手を入れない。
- 境界: 印を持つのは `log_history`（ログの出口の持ち主）。受け手は読み口 1 つだけを使う。印を立てるのは包みだけ。
- 今の形を保つもの: 層 3 つとフィルタ、`init()` の名前と呼び方、`SubscriberInitExt::init()` による据え方（`log` の橋渡しも今のまま据わる）、受け手の順（ファイル → 記録 → 前の受け手）。
- 新しい部品の理由: 包み `Marked` は外のクレートの層（標準出力の層）も同じ印で覆うため。`init_with_layer` は試験だけの層を本番と同じ積みに足すため。
- steering: 依存を足さない・本番の層に試験の道を作らない・兄弟のテストファイル・1 ファイル 1,000 行・見張りの例外表に触らない。

### Technology Stack

| 層 | 選び・版 | この spec での役 | 注 |
|---|---|---|---|
| 記録 | `tracing` 0.1.44・`tracing-core` 0.1.36 | `Subscriber` の型（包みが実装する） | 今の依存 |
| 記録の組み立て | `tracing-subscriber` 0.3.23 | `registry`・`fmt`・`EnvFilter`・`Layer`・`SubscriberInitExt` | 今の依存・機能も今のまま |
| 実行 | std の `thread_local!`・`Cell`・`std::process::Command`・`catch_unwind` | 印・子のプロセスの試験 | 新しい依存なし |

## File Structure Plan

### Modified Files
- `crates/areka-session/src/log_history.rs`（630 行 → 750 行前後）— 印（`INSIDE`・`inside_layers`・`InsideMark`）、包み `Marked<S>` と `Subscriber` の転送、積みの組み立て `layers_on`、`init()` を包みつきに、`init_with_layer`（`test-support`）、新しい兄弟の試験の接続宣言。
- `crates/areka/src/panic_report.rs`（128 行 → 140 行前後）— `record_panic` の先頭に印を見る分かれ道。新しい兄弟の試験の接続宣言。

### New Files
- `crates/areka-session/src/log_history_inside_tests.rs` — 印の単体の試験と、包みの転送（`downcast_raw`・`max_level_hint`）の試験。
- `crates/areka/src/panic_report_reentry_tests.rs` — 試験だけの panic する層 `BrokenLayer`、子の場面（`#[ignore]`・環境変数が無ければすぐ戻る）、子を起こして確かめる親の試験 4 本。

変えないファイル: `crates/areka/src/main.rs`・`crates/areka/src/panic_report_tests.rs`（今の 8 本）・`log_history_tests.rs`・`log_history_cap_tests.rs`・`log_history_capture_tests.rs`・`log_history_convention_tests.rs`・`crates/log-capture-kit/tests/` の見張り。`Cargo.toml`（ワークスペースと `areka-session`）と `Cargo.lock` は `tracing-core` を直の依存に上げる行だけ変える。

## System Flows

### 層の中の panic（直した後）

```mermaid
sequenceDiagram
    participant T as panic したスレッド
    participant M as Marked
    participant L as 記録の層
    participant H as 受け手 record_panic
    participant P as 前の受け手
    T->>M: event
    M->>M: 印を立てる 前の値を覚える
    M->>L: on_event
    L-->>L: panic 錠を持ったまま または錠の外
    L->>H: panic の受け手が走る 巻き戻しの前
    H->>H: inside_layers が真
    H->>H: write_report だけ error は出さない
    H->>P: previous info
    P-->>T: 標準の panic の文 巻き戻しへ
    T->>M: 巻き戻しで InsideMark の Drop
    M->>M: 印を前の値へ戻す
```

- 受け手は巻き戻しの前に走るので、受け手の中では印が立ったまま。巻き戻しで `InsideMark` が落ちると印は前の値（ふつうは偽）へ戻る（要件 3.5）。
- 受け手は印が立っていれば tracing を一切通らないので、どの層の錠にも触れず（要件 1.2）、入り直した層がもう一度 panic する道も無い（要件 1.3・4.1）。
- 一時の宛先が据わっている配り方（遅い道）では tracing-core が入れ子の配りを捨てるが、受け手はそもそも記録を出さないので結果は同じ（要件 1.5）。

### ふつうの panic（今のまま）
印は偽 → `write_report` → `error!`（今の欄）→ `Marked` → 層 3 つ → `previous(info)`。ほかのスレッドで層が動いていても印はスレッドごとなので、このスレッドの判断に影響しない（要件 3.4）。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ |
|---|---|---|---|---|
| 1.1 | 固まらず前の受け手を 1 度呼ぶ | record_panic・Marked・印 | `inside_layers` | 層の中の panic |
| 1.2 | 錠が解けるのを待たない | record_panic | `inside_layers` | 層の中の panic（tracing を通らない） |
| 1.3 | 2 度目の panic を起こさない | record_panic | `inside_layers` | 層の中の panic（入り直さない） |
| 1.4 | 3 つの層のどれでも | Marked（購読者全体を包む） | `Subscriber` の転送 | 層の中の panic |
| 1.5 | 配り方に依らない | 印（tracing-core の道に頼らない） | `inside_layers` | 層の中の panic の注 |
| 1.6 | 今と同じ巻き戻しと終わり方 | record_panic（`previous` と巻き戻しは今のまま） | — | 層の中の panic |
| 2.1 | ファイルを 1 つ残す | record_panic → `write_report` | — | 層の中の panic |
| 2.2 | 層の状態に左右されず書く | `write_report`（std だけ・今のまま） | — | 層の中の panic |
| 2.3 | 書けなくても前の受け手まで進む | record_panic（結果を捨てて戻る） | — | 層の中の panic |
| 2.4 | ファイルの形を変えない | `write_report`・`format_header` に触らない | — | — |
| 3.1 | ふつうの panic の欄 | record_panic（今の道） | — | ふつうの panic |
| 3.2 | `get_log` と標準出力に残る | Marked（転送）・層 3 つ（今のまま） | `init` | ふつうの panic |
| 3.3 | 前の受け手の前に渡し終える | record_panic（同期の `error!` → `previous`） | — | ふつうの panic |
| 3.4 | ほかのスレッドの層に左右されない | 印（`thread_local!`） | `inside_layers` | ふつうの panic |
| 3.5 | 巻き戻しの後は今と同じ | `InsideMark` の `Drop` | — | 層の中の panic |
| 4.1 | 同じ層へ入り直させない | record_panic | `inside_layers` | 層の中の panic |
| 4.2 | 手がかりはファイルと前の受け手の文 | record_panic | — | 層の中の panic |
| 4.3 | areka 自身の印で判断する | 印・Marked | `inside_layers` | — |
| 5.1 | 試験だけの panic する層 | BrokenLayer | `init_with_layer` | 試験 |
| 5.2 | 入り直しが届く配り方で再現 | 子のプロセス（一時の宛先なし） | — | 試験 |
| 5.3 | 錠を持ったまま・錠の外の両方 | 子の場面 `lock-held`・`outside-lock` | — | 試験 |
| 5.4 | 4 つの確かめ | 親の試験 | — | 試験 |
| 5.5 | 決めた時間で赤 | 親の時間の区切り（120 秒） | — | 試験 |
| 5.6 | 直しの前に赤を 1 度示す | 実装の手順（Testing Strategy） | — | 試験 |
| 5.7 | ふつうの panic の記録・今の 8 本 | 子の場面 `ordinary`・`panic_report_tests.rs` | — | 試験 |
| 5.8 | 順・並び・時間の揺れに依らない | 子のプロセス・`--exact`・環境の固定 | — | 試験 |
| 5.9 | `target` の下の一時の根 | 子の `TMP`／`TEMP` を `TempPath::under_target` へ | — | 試験 |
| 6.1 | 新しいクレートを足さない（tracing-core を直の依存に上げるだけ） | 全部 | — | — |
| 6.2 | 触るファイルの範囲 | File Structure Plan | — | — |
| 6.3 | 据える順を変えない | `main.rs` に触らない | — | — |
| 6.4 | 層の働きを変えない・今の試験を緑に | `layers_on`（積みは今と同じ） | `init` | — |

## Components and Interfaces

| 部品 | 置き場 | 役 | 要件 | 頼るもの | 約束 |
|---|---|---|---|---|---|
| 印（`INSIDE`・`inside_layers`・`InsideMark`） | log_history.rs | スレッドごとの「層の中」 | 1.5, 3.4, 3.5, 4.3 | std | State |
| 包み `Marked<S>` | log_history.rs | 購読者の呼び出しの間だけ印を立てる | 1.4, 3.2, 4.3, 6.4 | tracing-core（P0） | Service |
| 積みの組み立て `layers_on`・`init`・`init_with_layer` | log_history.rs | 本番と試験で同じ積みを包んで据える | 3.2, 5.1, 6.4 | tracing-subscriber（P0） | Service |
| 受け手の判断 `record_panic` | panic_report.rs | 印で記録を出すか決める | 1.1〜1.3, 1.6, 2.1〜2.4, 3.1, 3.3, 4.1, 4.2 | 印（P0） | Service |
| 試験 `log_history_inside_tests` | log_history_inside_tests.rs | 印と転送の単体 | 3.4, 3.5, 4.3 | — | — |
| 試験 `panic_report_reentry_tests`（`BrokenLayer`・子・親） | panic_report_reentry_tests.rs | 層の中の panic の再現 | 5.1〜5.9, 1.x, 2.x, 3.1, 3.2, 3.5, 4.1 | `init_with_layer`・`TempPath` | — |

### 記録の出口（`crates/areka-session/src/log_history.rs`）

#### 印

| 欄 | 中身 |
|---|---|
| 役 | 記録の層が購読者から呼ばれている間だけ立つ、スレッドごとの印 |
| 要件 | 1.5, 3.4, 3.5, 4.3 |

```rust
thread_local! {
    static INSIDE: Cell<bool> = const { Cell::new(false) };
}

/// このスレッドが記録の層の中（購読者から層が呼ばれている最中）にいるか。
pub fn inside_layers() -> bool;

/// 印を立て、落ちるときに立てる前の値へ戻す。
struct InsideMark(bool);
impl InsideMark { fn enter() -> Self; }   // INSIDE.replace(true) を覚える
impl Drop for InsideMark { fn drop(&mut self); }  // INSIDE.set(覚えた値)
```
- 戻すのは「偽」でなく「立てる前の値」。入れ子（層の中から購読者が呼ばれた場合）で外側の印を早く下ろさない。
- `Drop` は巻き戻しでも走るので、`catch_unwind` の後は印が下りている（要件 3.5）。
- `const` で初期化した `Cell<bool>` は後始末を持たないので、スレッドの終わりでも `with` が失敗しない（`try_with` は要らない）。
- 印はスレッドごと。ほかのスレッドの層の仕事に左右されない（要件 3.4）。プロセスに 1 つの印や錠の取り方では満たせない。

#### 包み `Marked<S>`

| 欄 | 中身 |
|---|---|
| 役 | 内側の購読者へ全部のメソッドを転送し、層を呼ぶ呼び出しの間だけ印を立てる |
| 要件 | 1.4, 3.2, 4.3, 6.4 |

```rust
struct Marked<S>(S);
impl<S: Subscriber> Subscriber for Marked<S> { /* 下の表のとおり */ }
```

`tracing-core` 0.1.36 の `Subscriber` の全メソッド（`subscriber.rs` で確かめた 16 個）の扱い:

| メソッド | 印 | 転送 | 理由 |
|---|---|---|---|
| `enabled` | 立てる | `self.0.enabled` | 層のフィルタの判定 |
| `event_enabled` | 立てる | そのまま | 層のフィルタの判定 |
| `event` | 立てる | そのまま | 出来事を受ける |
| `new_span` | 立てる | そのまま | 区間を作る |
| `record` | 立てる | そのまま | 区間の欄を記録する |
| `record_follows_from` | 立てる | そのまま | 層の `on_follows_from` |
| `enter`・`exit` | 立てる | そのまま | 層の `on_enter`・`on_exit` |
| `clone_span` | 立てる | そのまま | 層の `on_id_change` |
| `try_close` | 立てる | そのまま | 層の `on_close` |
| `drop_span`（非推奨） | — | `self.try_close(id)`（`Box<S>` の転送と同じ形） | 印は `try_close` が立てる |
| `register_callsite` | 立てない | そのまま | 要件で外した（呼び出し口の登録の最中） |
| `max_level_hint` | 立てない | そのまま | 登録・作り直しの最中に呼ばれる（`register_callsite` と同じ扱い）。転送しないと水準の見込みが消え、全部の水準が層まで届く |
| `on_register_dispatch` | 立てない | そのまま | 据えるときに 1 度。`Box<S>` は転送しないが、層へ届く道を落とさないために転送する |
| `current_span` | 立てない | そのまま | `Registry` だけが答え、層を呼ばない |
| `downcast_raw`（`unsafe fn`） | 立てない | 自分の型なら自分、ほかは内側へ | 下の `// SAFETY:` |

```rust
unsafe fn downcast_raw(&self, id: TypeId) -> Option<*const ()> {
    if id == TypeId::of::<Self>() {
        return Some(self as *const Self as *const ());
    }
    // SAFETY: 内側の購読者の downcast_raw が返す指し先は内側が持つ値で、
    // 内側は self と同じ寿命で self.0 に在る。約束（id の型の有効な値を指す）は内側の実装のまま渡る。
    unsafe { self.0.downcast_raw(id) }
}
```
- 1b を選ぶ理由（1a＝層ごとに包む、との比べ）: 包みは積みの外側に 1 つで、`tracing-core` の公開の `Subscriber` だけを実装する。層ごとのフィルタの仕組み（`Filtered::on_layer` が `Registry` からフィルタの番号を受け取る・`Layered::new` が `downcast_raw` で `MagicPlfDowncastMarker` を問う）は積みの中で今のまま組まれ、包みはそれより後に被さるので触れない。1a は 3 つの層それぞれに `Layer` の 15 個のメソッド（`on_layer` と `downcast_raw` を含む）の転送が要り、1 つ落とすと関心の計算やフィルタの番号が黙って壊れる。1b は層を後から足しても覆う。
- 印は `Registry` の仕事の間も立つ。`Registry` は積みの土台で、ここでの panic も「記録の層の中」と同じに扱う（入り直すと同じ `Registry` を通るため）。
- 1 回の呼び出しにつきスレッドローカルの `Cell` を 2 度触るだけで、錠も確保も無い。

#### 積みの組み立て

```rust
/// 標準出力の層・履歴の層・写しの層を base の上に積み、包みで包む（本番と試験で同じ組み立て）。
fn layers_on<B>(base: B) -> Marked<impl Subscriber + Send + Sync + 'static>
where
    B: Subscriber + for<'a> LookupSpan<'a> + Send + Sync + 'static;
// 中身は今の init() の .with(...) 3 段そのままを Marked(...) で包む。

pub fn init() {
    layers_on(tracing_subscriber::registry()).init();
}

/// 試験だけの層を 1 つ一番内側に足して、本番と同じ積みを包んで据える。
#[cfg(any(test, feature = "test-support"))]
pub fn init_with_layer<L>(first: L)
where
    L: Layer<Registry> + Send + Sync + 'static,
{
    layers_on(tracing_subscriber::registry().with(first)).init();
}
```
- 包みは組み立て `layers_on` の中で被せ、`init()` と `init_with_layer` はどちらもそれを通る。子のプロセスの試験は `init_with_layer` だけを通るので、包みを入口ごとに書くと `init()` から包みが抜けても試験が緑のまま本番が戻ってしまう。組み立ての 1 か所に置いてそれを塞ぐ。
- 本番の積みは型も順も今と同じ（`registry()` の上に 3 段）。包みが外側に 1 つ増えるだけ（要件 6.4）。
- 試験の層は一番内側（`Registry` の直上）に置く。出来事は内側から順に届くので、試験の層は標準出力の層より先に出来事を受ける。外側に置く形は積みの型を名指す必要があり、組み立ての共有が崩れるので採らない。
- 据えるのは今と同じ `SubscriberInitExt::init()`。見張り `with_default_guard_test.rs` の走査語に当たらず、例外表に触らない。`log` の橋渡しも今と同じく据わる。
- `test-support` は `areka-session` に既に在る機能で、`areka` の dev の依存が既に付けている（`hold()` と同じ `cfg`）。

### panic の受け手（`crates/areka/src/panic_report.rs`）

#### `record_panic` の分かれ道

| 欄 | 中身 |
|---|---|
| 役 | 層の中の panic では記録を出さずにファイルだけ書く。ふつうの panic は今のまま |
| 要件 | 1.1〜1.3, 1.6, 2.1〜2.4, 3.1, 3.3, 4.1, 4.2 |

```rust
pub(crate) fn record_panic(dir: &Path, report: &PanicReport, backtrace: &dyn Display) {
    if log_history::inside_layers() {
        // 壊れた記録の層の外に逃げ道を足さない（前の受け手の標準の panic の文が残る）。
        let _ = write_report(dir, report, backtrace);
        return;
    }
    // ここから下は今のまま（write_report の成否で error! を 2 通り）
}
```
- 判断を `install()` でなく `record_panic` に置く理由: 「記録を出すか」は記録を出す関数の中で決めるのが読みやすく、`install()` の形を変えずに済む。今の試験 2 本（`record_logs_*`）は `log_capture_kit::capture` の一時の受け手の下で呼ぶので印は偽で、結果は変わらない。
- `write_report` は std だけで tracing を通らない（要件 2.2）。ファイルを書けなかったときは結果を捨てて戻り、`install()` が前の受け手を呼ぶ（要件 2.3）。ほかの逃げ道（標準エラーへの書き出しなど）は足さない。
- 印が立っている間は `tracing::` を一切呼ばないので、層の錠も入り直しも起きない（要件 1.2・1.3・4.1）。
- `install()` は今のまま（`record_panic` → `previous(info)`）。巻き戻しと終了コードは変わらない（要件 1.6）。

## Error Handling

### Error Strategy
- 層の中の panic: 記録は出さない。手がかりは知らせのファイル（書けたとき）と前の受け手の標準の panic の文（要件 4.2）。
- ファイルを書けない: 層の中の panic では黙って前の受け手へ進む（要件 2.3 の定め）。ふつうの panic では今のとおり `report_error` の欄で記録する。
- 層の中での panic の原因が欄の値の `Debug` の panic（層が値を書式にしている最中）でも、層の中の panic として扱う。

### 巻き戻しの後の層ごとのフィルタの状態
- tracing-subscriber の層ごとのフィルタ（`Filtered`）は、出来事ごとに「どのフィルタが断ったか」をスレッドローカル（`FILTERING`）に書き、各層の `on_event` で消す。層の中の panic で残りの層の `on_event` が走らないと、断った印が残る。次の出来事の呼び出し口の関心が `always` で `enabled` が呼ばれないと、残った印でその層が次の 1 件を飛ばす。
- これは tracing-subscriber の作りで、直しの前も後も同じ（この spec は変えない）。公開の口が無く、包みの側から掃除できない。
- 試験は、引き金の出来事を全部のフィルタが通す error の水準にして、残る印を作らない（判断の詳細は `research.md`）。

### Monitoring
- 記録の欄・`get_log` の控え・知らせのファイルの形は変えない。層の中の panic の手がかりは前の受け手の標準エラーの文と一時フォルダのファイル。

## Testing Strategy

### 単体（`crates/areka-session/src/log_history_inside_tests.rs`）
1. 印は既定で偽。`InsideMark` を持つ間は真、落とした後は偽（要件 4.3）。
2. 入れ子: 外の印を持ったまま内の印を落としても真のまま（立てる前の値へ戻す）。
3. 巻き戻し: `catch_unwind` の中で印を立てて panic → 外へ戻った後は偽（要件 3.5）。panic の受け手は差し替えず、payload だけを見る。
4. スレッドごと: 片方のスレッドが印を持つ間（通い路で順を決める）、もう片方のスレッドでは偽（要件 3.4）。
5. 転送: `&Marked(registry()) as &dyn Subscriber` の `downcast_ref::<Registry>()` が取れ、`downcast_ref::<Marked<Registry>>()` も取れる（`unsafe` の転送の確かめ）。`Marked(registry().with(LevelFilter::WARN))` の `max_level_hint` が `WARN`。`Dispatch` は作らない（作ると同じプロセスのほかの試験の呼び出し口の関心が作り直される）。

### 子のプロセスの試験（`crates/areka/src/panic_report_reentry_tests.rs`）

形は `crates/log-capture-kit/tests/capture_calibration_test.rs` と同じ。親が自分の試験の実行ファイルを子として 1 件だけ走らせる。

- **子の場面** `child_scene`（`#[ignore]`）: 環境変数 `AREKA_PANIC_REENTRY_CHILD` が無ければすぐ戻る。在れば `panic_report::install()` → `log_history::init_with_layer(BrokenLayer)` の順に据える（本番と同じ順）。子は 1 件だけ走り一時の宛先を据えないので、配りは入り直しが届く速い道に確定する（要件 5.2）。
- **試験だけの層** `BrokenLayer`（`Layer<Registry>`）: 引き金は試験だけの target（`areka::panic_report::reentry_trigger`）の `error!`。全部の層のフィルタが通す水準なので、巻き戻しの後に層ごとのフィルタの印が残らない。
  - `lock-held`: 出来事ごとに静的な `Mutex` を `lock().unwrap_or_else(PoisonError::into_inner)` で取り（引き金の panic で毒になった後の出来事で panic しないため）、引き金ならそれを持ったまま panic する。直しの前は受け手の `error!` が入り直して同じ錠を取りにいき、固まる。
  - `outside-lock`: 引き金でスレッドローカルの「壊れた」印を立てて panic し、印が立っている間は全部の出来事で panic する。直しの前は受け手の中で 2 度目の panic が起き、プロセスが止まる。
  - 本物の層には panic の道を作らない（要件 5.1）。
- **子の手順（層の中の 2 形）**: `catch_unwind` の中で引き金を出す → `Err` を確かめる → 壊れた印を下ろす → `inside_layers()` が偽（要件 3.5）→ `snapshot(Kind::Error)` に受け手の記録（`event="panic"` の欄を持つ記録。控えの本文は受け手の明示の `message` の欄で上書きされ、書式の文 `panic を知らせのファイル…` は入らない）が無い（要件 4.1）→ 目印の行を標準出力へ出す。
- **子の手順（`ordinary`）**: `catch_unwind` の中でふつうの `panic!` → `snapshot(Kind::Error)` にその panic の記録が在る（要件 3.2 の `get_log` の側）→ 目印の行。
- **親の起こし方**: `current_exe()` を `[子の名, "--exact", "--ignored", "--nocapture"]` で起こす。`--nocapture` は、libtest が前の受け手（標準の受け手）の文を写しに吸わず標準エラーへ出させるため。環境: モード・`TMP` と `TEMP` を `TempPath::under_target` の下へ（`install()` の一時フォルダの読みをそのまま使い、試験の側は一時フォルダの入口に触れない＝要件 5.9）・`RUST_LOG` を外す（標準出力の層を `info` に固定）・`RUST_BACKTRACE` を `0` にする（前の受け手の文に積み上げを足さず、親の環境で子の速さが変わらないようにする。知らせのファイルの積み上げは `force_capture` なので変わらない）。標準出力と標準エラーは同じ一時の根の下のファイルへ向け、管の詰まりを避ける。
- **親の確かめ**: `try_wait` を繰り返し、120 秒を過ぎたら子を止めて「固まった」で赤（要件 5.5）。固まりは決定的に続くので、長い区切りで損をするのは赤のときだけで、混んだ全体テストの最中の偽の赤を避けられる。実装のときに子 1 回の所要時間を 1 度測り、実装の記録に残す。終わったら、成功の終わり（2 度目の panic で止まると成功にならない・終了の番号は見ずに失敗の文に載せるだけ）・`test result: ok. 1 passed`・目印の行・標準エラーに `panicked at` と引き金の文（前の受け手まで進んだ＝要件 1.1）・一時の根に `areka-panic-*.txt` が 1 つで `areka panic report` から始まり引き金の文を含む（要件 2.1・2.4）を確かめる（要件 5.4）。

親の試験 4 本:

| 試験 | 子のモード | `TMP` | 確かめる要件 |
|---|---|---|---|
| 錠を持ったまま panic しても前の受け手まで進む | `lock-held` | 在る置き場 | 1.1, 1.2, 2.1, 3.5, 4.1, 5.3, 5.4 |
| 錠の外で panic しても 2 度目の panic を起こさない | `outside-lock` | 在る置き場 | 1.1, 1.3, 2.1, 3.5, 4.1, 5.3, 5.4 |
| ファイルを書けなくても前の受け手まで進む | `outside-lock` | 無いフォルダ | 2.3（ファイル 0 個・成功の終わり・`panicked at`） |
| ふつうの panic は控えと標準出力に残る | `ordinary` | 在る置き場 | 3.1, 3.2（標準出力に `panic を知らせのファイルへ書いた`）, 5.7 |

- 決定論（要件 5.8）: 子は 1 件だけ・環境を固定・順は `catch_unwind` で決まる。時間に頼るのは固まりを見切る区切りだけで、固まりは決定的に続くので区切りは長めでよい。
- 直しの前の赤（要件 5.6）: 実装のときに `record_panic` の分かれ道だけを外して親の試験を走らせ、`lock-held` が時間の区切りで赤・`outside-lock` が成功で終わらず赤になることを 1 度示し、出力を実装の記録に残す。直しの前の形はコミットしない。
- 今の試験: `panic_report_tests.rs` の 8 本と `log_history` の 4 つの試験ファイルは変えずに緑（要件 5.7・6.4）。見張り（`with_default_guard_test.rs`・`temp_path_guard_test.rs`・`file_length_guard_test.rs`）も緑（例外表に触らない）。
- 要件 1.4（3 つの層のどれでも）は、包みが購読者全体を覆うことで満たす。どの層で panic しても同じ印が立つので、試験は試験だけの層 1 つで代表させる（本物の層に panic の道を作らない要件 5.1 のため）。要件 1.5 の遅い道は tracing-core が入れ子を捨てる道で、受け手が記録を出さないので結果は同じ。要件 5.2 のとおり試験は速い道で行う。

## Performance & Scalability
- 購読者の呼び出し 1 回ごとにスレッドローカルの `Cell` の読み書きが 2 回増える。錠・確保・分岐の増えは無く、測りは要らない見込み。

## Supporting References
- 調べの詳細（`Subscriber`／`Layer` のメソッドの一覧・`Filtered` の番号と `downcast_raw`・`FILTERING` の残り・libtest の写し・スレッドローカルの後始末）は `research.md` の「設計の段の調べ」。

# 設計: seriko-legacy-pattern-format

## Overview

**目的**: 旧 SERIKO 1.x の書式（`Ninterval`・`NpatternM`・`Noption`）で書いたシェルのアニメーションを、新しい書式で書いたときと同じ値へ写して動かす。あわせて、pattern定義のウェイトの `最小-最大` を再生のたびに範囲から選ぶ。
**使う人**: シェルの作者と、そのシェルを使う利用者。古いシェルを書き直さずに areka で動かせ、読めない行は記録で分かる。
**変えること**: 今のシェルの読み手は `animation` で始まらない行を黙って飛ばし、ウェイトの範囲は最小を待ちにして「未対応」の警告を出す。この spec は読み手に旧書式の見分けと欄の写しを足し、seriko の再生に「再生ごとの選び」を足す。下流（語の見分け・SERIKO の再生・合成）は新旧を区別しない。

実装は 2 段に分ける（要件の Boundary Context）。**段 1** は旧書式の読み（要件 1〜5・7）で、`areka-parsers` の中だけを変え、`Pattern`・`Animation`・`Shell` の形を変えない。**段 2** はウェイトの範囲（要件 6）で、`Pattern` の形を変えると `windows` に直に依存する `areka-emo-atlas`・`areka-emo-present` の中の `Pattern { … }` に触れる（ロードマップ C37 の約束 ⑴）。`windows-rs-migration` のセッションとの調整で、移行の着地を待たずに続けて行い、この spec を先に着地させる（下の Migration Strategy）。2 段は同じ spec・同じ PR の中の順である。

### Goals

- 旧書式の 3 つの行を、新しい書式の同じ中身と区別できない値（`Animation`・`Pattern`）へ写す（ウェイトは 10 ミリ秒単位から換算）。
- 版の宣言（`version`）で読む・読まないを変えず、新旧の混在と宣言の食い違いを記録で知らせる。
- ウェイトの `最小-最大` を、再生のたびに（`always` は 1 周ごとに）偏りなく選び直す。範囲の無いシェルは乱数を引かず、今と同じに動く。
- この spec で足す読みの崩れは全部、ブレスの見出しと行の原文を名指す警告にする（記録なしに捨てない）。
- 待機の毎フレームの確保 0 を保つ。

### Non-Goals

- 描画メソッドの語の働き（重ね方・呼び出しの 7 語・`move`）。旧書式でも、語の働きは今の作りに乗る。
- interval の抽選、`exclusive`・`background`・`shared-index` の働き（`seriko-animation-options` の仕事）。
- 新しい書式で `animation` の後ろが知らない語の行（`animation0.foo`）の扱い。
- 旧書式の行での pattern定義のオプション（`--alpha` など）。
- 本物の旧書式のシェルをリポジトリに置くこと。

## Boundary Commitments

### This Spec Owns

- surfaceブレス・`surface.append*`ブレスの中の、数字で始まるキーの行の見分けと値への写し（旧書式の 3 形と、読めない行の警告）。
- pattern定義のウェイトの欄の読み（固定・範囲・崩れ・旧書式の単位の換算・上限で留める）。新旧で 1 つの読み手。
- `animation*.option` の行（新旧）を「働かせていない」と知らせる警告。
- descriptブレスの `version` の控えと、新旧の混在・宣言の食い違いの「シェルにつき 1 件」の警告。
- 段 2: ウェイトの範囲の値の型（`PatternWait`・`FrameWait`）、再生ごとの選び（`Pace`）、待ちを選ぶ乱数の口（`wait_rng`）と、待ちを足し合わせるすべての seriko の所がその選びを通ること。
- 文書: 網羅台帳 `doc/ukadoc-coverage/ledger/assets.toml` の要件 9.3 に挙げた行と、`doc/COMPAT_ARCHITECTURE.md` §8 に足す行。

### Out of Boundary

- 字句の段（`lexer.rs`）。`[ ]` の中のカンマはもう守っており、`(` の継ぎ直しは読み手がする。変えない。
- 呼び出しの相手の欄の読み方（`call_targets`・`areka-emo-compose`）と、読めない相手の記録（`table_calls::check_calls`）。旧書式は相手の欄の位置を決めるだけ。
- `exclusive` などの option の働き。警告を外すのは `seriko-animation-options`。
- 着せ替え（`bind.rs`・`state.rs`）の表示。待ちを読まないので変えない（要件 6.9 は今の作りで満たす）。
- 段 1 での `Pattern`・`Animation`・`Shell`・`LoopFrame`・`SerikoLoopConfig` の形の変更と、`areka-parsers`・`areka-seriko` の外のファイル（文書を除く）。

### Allowed Dependencies

- 段 1: `areka-parsers` の中の既存の部品（`lexer` の字句・`Reading`・`pattern_word`）。`areka-seriko` は試験だけ（本番のファイルは変えない）。
- 段 2: 上に加え、`areka-seriko` の再生の全部、`areka-emo-compose` の時刻 0 の読み手（`nesting.rs`・`import.rs`）、`Pattern { … }`・`SerikoLoopConfig { … }` を組む所（`areka-emo-atlas`・`areka-emo-present`・`areka-emo-compose`・`areka-runtime`・`areka`）。
- 依存の向き: `areka-parsers`（型と読み）→ `areka-emo-compose`（世界の表・時刻 0）→ `areka-seriko`（再生）→ `areka-runtime`（種の配線）。逆向きの参照は足さない。
- 乱数は既存の `LoopRng`・`seeded_rng`。新しいクレート・`Cargo.toml`・`Cargo.lock` の変更はしない。`windows` 系の型を新しく使わない。

### Revalidation Triggers

- `ShellIssue` の型（足す・消す）: 記録の口は `areka-emo-present/src/shell_target.rs` が `severity()`・`message_in()` で一般に出すので、その外で型を名指す所が増えたら確かめ直す。
- 段 2 の `Pattern.wait` の型（`PatternWait`）: `Pattern` を組む・読むクレート全部。
- 段 2 の `SerikoLoopConfig` の欄（`wait_rng`）: seriko を起こす全部の所。
- 段 2 の `LoopTrigger::Always` の欄（`lap: LapLength`）・`LoopFrame.wait`（`FrameWait`）: `areka-seriko` の中だけ（外で綴る所は 0）。
- 待ちの選びの決まり（種の混ぜ方・ミリ秒の刻み）: 乱数を固定した seriko の試験の期待値。

## Architecture

### Existing Architecture Analysis

- 読み手は `lexer`（行指向の字句）→ `decode`（`Reading` に崩れを積みながら `Shell` を組む）→ `parse_all`（字句の列を 1 本の輪で回し、`ShellText.issues` を返す）。崩れは `ShellIssue` の値で、記録は `areka-emo-present` が一般に出す。
- `decode_animations` は 1 つのブレスの本体を受け、番号ごとの枠（`animation_slot`）へ interval と pattern を束ねる。新旧の行を同じ枠へ入れれば、束ね（要件 1.4・5.5）はそのまま効く。
- seriko は `Pattern` を `LoopFrame` へ写した表（`AnimationTable`）を作り、再生の状態（`Playback`・`PartAnim::Playing`・`CellClock`、どれも `Copy`）の開始時刻と経過から、純関数（`timeline.rs` の `frame_at`・`current_frame_index`・`always_at`）でコマを決める。待ちを足し合わせる所は `timeline.rs`・`calls.rs`（呼び出しの予定）・`origin.rs`（見え方の境目）・`table.rs`（`total_wait`）・`table_import.rs`・`settle.rs` にある。
- 乱数は抽選の `rng` と呼び出しの選びの `pick_rng` の 2 本（`SerikoLoopConfig`）。待機の毎フレームの確保 0 を `looper_alloc_tests.rs`・`tests/alloc_count.rs` が固定している。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    subgraph Stage1 [段1 areka-parsers]
        Lexer[lexer 字句 変えない]
        Decode[decode 振り分け]
        Legacy[legacy 旧書式の見分けと写し]
        WaitReader[pattern_wait ウェイトの読み]
        Formats[FormatSeen 版と新旧の控え]
        ParseAll[parse_all 輪の後に1件]
        Model[model Pattern ShellIssue]
    end
    subgraph Stage2 [段2 移行の着地の後]
        Compose[emo-compose 時刻0は最小]
        Table[seriko table FrameWait LapLength]
        Pace[seriko pace 再生ごとの選び]
        Readers[seriko timeline calls origin looper parts]
        Config[SerikoLoopConfig wait_rng]
        Runtime[areka-runtime 種]
    end
    Lexer --> Decode
    Decode --> Legacy
    Decode --> WaitReader
    Legacy --> WaitReader
    Decode --> Formats
    Formats --> ParseAll
    Decode --> Model
    Model --> Compose
    Model --> Table
    Table --> Pace
    Pace --> Readers
    Config --> Pace
    Runtime --> Config
```

**Architecture Integration**:
- 採る形: 「読み手で新しい書式の値へ写し、下流は区別しない」＋「再生ごとの選びを `Copy` の値 1 つに閉じ込め、待ちは純関数で決める」。
- 境目: 旧書式かどうかを知るのは `legacy.rs` だけ。範囲から待ちを選ぶのは `pace.rs` だけ。ほかの所は `PatternWait`／`FrameWait` と `Pace` を通して読む。
- 保つ作り: `Reading` に崩れを積む寛容な読み・`ShellIssue` の一般の記録・時刻の純関数・再生の状態は `Copy`・範囲の無い `always` の割り算。
- 新しい部品の理由: `legacy.rs`・`pattern_wait.rs` は `decode.rs`（800 行）を膨らませないため。`pace.rs` は待ちを足し合わせる 8 か所以上に同じ選びを見せる唯一の口。
- steering: 依存を足さない・記録なしに捨てない（全部 `warn!` へ）・兄弟の試験・1,000 行。

### Technology Stack

| 層 | 選び／版 | この spec での役 | 注記 |
|---|---|---|---|
| 読み手 | `areka-parsers`（既存） | 旧書式の見分け・ウェイトの読み・崩れ | 新しい依存なし |
| 世界の表 | `areka-emo-compose`（既存） | 時刻 0 の判定を最小で（段 2） | 読み手 2 ファイルと試験の値 |
| 再生 | `areka-seriko`（既存）・`dola` の `TimeSpan`／`TimePoint` | 範囲の選び・周の錨（段 2） | 乱数は既存の SplitMix64 の混ぜと Lemire の縮め |
| 起動の配線 | `areka-runtime`（既存） | 3 本目の種（段 2） | `entropy_seeds()` を 3 本に |

## File Structure Plan

### Directory Structure

```
crates/areka-parsers/src/shell/
├── legacy.rs                      # 段1 新: 旧書式のキーの見分け（LegacyKey）・旧書式の pattern定義の写し・FormatSeen（版の宣言と新旧の行の控え、輪の後の 1 件）
├── legacy_tests.rs                # 段1 新: 見分け・写し・呼び出しの相手の欄・欄の過不足・読めないキー
├── pattern_wait.rs                # 段1 新: ウェイトの欄の読み（WaitScale・10 倍・上限で留める）。段2 で範囲・崩れの警告を足す
├── pattern_wait_tests.rs          # 段1 新（段2 で足す）
└── decode_legacy_format_tests.rs  # 段1 新: parse_all を通した結合（版・混在・option・ブレスの別・束ね・記録の原文）
crates/areka-seriko/src/
├── table_legacy_tests.rs          # 段1 新: 正典の新旧の例を AnimationTable で比べる（要件 9.1）
├── pace.rs                        # 段2 新: FrameWait・Pace・LapLength・待ちの選び・周の錨の進めと位置の引き
├── pace_tests.rs                  # 段2 新: 選びの再現・偏り・固定は引かない・周ごとの選び直し・錨の打ち切り
└── looper_pace_tests.rs           # 段2 新: 再生を通した結合（runonce・抽選・always・呼び出し・move・settle・乱数の並び）
```

### Modified Files

段 1（`areka-parsers` だけ）:
- `crates/areka-parsers/src/shell/decode.rs` — `decode_animations` の頭で数字で始まるキーを `legacy` へ振り、`animation*.option` の行に警告を積む。新しい書式の pattern定義の組み立てを `pattern_wait` の読みへ通す（`pattern_wait` 関数をここから外す）。descript の枝で `version` を `Reading` に控える。`Reading` に `FormatSeen` の欄と、見出しつきで崩れを積む `pub(super)` の口を足す。`field_i64`・`pattern_target` を兄弟から使えるようにし、`pattern_target` は相手の欄の位置を引数にする。
- `crates/areka-parsers/src/shell/parse.rs` — 輪の後に `reading.finish()`（シェルにつき 1 件の警告）を 1 回呼ぶ。
- `crates/areka-parsers/src/shell/model.rs` — `ShellIssue` に `LegacyLine`・`OptionIgnored`・`WaitClamped`・`MixedFormats`・`VersionMismatch`・`VersionUnreadable` と、名指しの `SourceLine`・`DeclaredVersion` を足し、`severity`・`message_in` に枝を足す。`DrawMethod` の注記（旧形式は「emo2 subset 外」）を直す。
- `crates/areka-parsers/src/shell/mod.rs` — `legacy`・`pattern_wait` のモジュール宣言。
- `crates/areka-seriko/src/table.rs` — 段 1 は `table_legacy_tests.rs` の試験のモジュール宣言（`#[cfg(test)]`）だけ。本番の振る舞いは変えない。

段 2（移行の着地の後に main を取り込んでから）:
- `crates/areka-parsers/src/shell/model.rs` — `Pattern.wait` を `PatternWait` へ。`ShellIssue::WaitRange` を消し `WaitUnreadable` を足す。
- `crates/areka-parsers/src/shell/pattern_wait.rs`・`decode.rs` — 範囲を `PatternWait` で返す。`Reading::wait_range` を消す。
- `crates/areka-parsers/src/shell/decode_tests_animation_tests.rs` — 「最小を待ちにして `WaitRange`」の試験を範囲の値の試験へ書き換える。
- `crates/areka-parsers/src/shell/legacy.rs`・`decode.rs` — 宣言 0・宣言なしで新しい書式の行の `VersionMismatch` と、`animationN.option` の `OptionIgnored` を入れる（今の書き方のシェルに新しく出る警告）。
- 警告の数を比べる試験（`crates/areka-emo-present/src/shell_target_shape_issues_tests.rs` の `load_warns_each_shape_issue_once`・`crates/areka/tests/offline_dump_exe_test/error_log_test.rs` ほか、`version` の無い検体や `animationN.option` を持つ検体で記録の数を数える試験）— 新しく出る警告の分を直す。最終の一覧は段 2 の全体テストが挙げる。
- `crates/areka-emo-compose/src/nesting.rs`・`import.rs` — 時刻 0 の判定と着せ替えの子の待ちを `wait.min()` で読む。
- `crates/areka-seriko/src/table.rs` — `LoopFrame.wait: FrameWait`・`LoopTrigger::Always { lap: LapLength, laps }`・`LoopAnimation::has_range()`・`always_trigger` と `total_wait` の範囲の扱い。
- `crates/areka-seriko/src/table_calls.rs`・`table_import.rs` — `PatternWait` から `FrameWait` を作る（呼び出しの 7 語は 0 の固定）。
- `crates/areka-seriko/src/timeline.rs` — `frame_at`・`current_frame_index`・`always_at`・`always_visible` が `Pace` を受け、待ちを `Pace` で引く。
- `crates/areka-seriko/src/looper.rs` — `SerikoLoopConfig.wait_rng`・`Playback.pace`・抽選で始めるときの選び。
- `crates/areka-seriko/src/looper_play.rs`・`looper_refresh.rs`・`looper_trigger.rs`・`looper_calls.rs` — 再生の始めの選びと、`frame_at`・`always_visible` へ `Pace` を渡す。範囲つきの `always` の周の錨を進める。
- `crates/areka-seriko/src/parts.rs`・`parts_calls.rs`・`parts_refresh.rs`・`parts_trigger.rs` — 部品の時計に `Pace` を持たせ、同じく渡す（`parts.rs` の増分は数行）。
- `crates/areka-seriko/src/origin.rs` — `CellClock::{Play, Always}` を読むたびに持ち主の `Pace` から作り、境目の列と見え方を `Pace` で引く（錨は進めない）。
- `crates/areka-seriko/src/calls.rs` — 呼び出しのコマの予定を `Pace` で引く（範囲つきの `always` は周の錨から）。
- `crates/areka-seriko/src/settle.rs` — 書き出しの `wait_rng` を常に 0 にし、`settle_time` をその選びで数える。
- `crates/areka-seriko/src/looper_alloc_tests.rs` — 範囲つきの手作りのシェルで、温まりの後の刻みが確保 0 である場合を足す。
- `crates/areka-runtime/src/lib.rs` — `entropy_seeds()` を 3 本にし、`wait_rng` を配線して種を `info!` に出す。
- `Pattern { … }`・`SerikoLoopConfig { … }`・`LoopFrame { … }` を組む所（コンパイラが全部挙げる）— 1 行ずつ: `areka-emo-atlas/src/{manifest.rs, asis_tests.rs, manifest_import_tests.rs, test_support.rs}`・`areka-emo-present/src/presenter_test_support.rs`・`areka-emo-compose` の試験 5 ファイル・`areka-seriko` の試験と `lib_test_support.rs`・`areka-runtime` の試験 9 か所・`areka/src/runtime_tests/spine.rs`。

文書（段 2 の後にまとめて・両段の振る舞いを書く）:
- `doc/ukadoc-coverage/ledger/assets.toml` — 要件 9.3 の行の状態と注記。
- `doc/COMPAT_ARCHITECTURE.md` — §8 に行を足す（読み分け・混在・範囲の崩れ・SSP との違い）。

実機の確かめ（RealRun・リポジトリのファイルは足さない）:
- 走りの根は worktree の `target\seriko-legacy-real\` の下だけ（emo2 の写しと `alto_test` のシェルの写し）。期待の警告の数は段 1・段 2 の試験の道具（`parse_all`）で数える。

## System Flows

### 段 1: 行の振り分け

```mermaid
flowchart TB
    Line[surface か append の本体の行] --> Digit{キーが数字で始まる}
    Digit -- はい --> Classify{旧書式の3形}
    Classify -- interval --> SlotI[枠へ interval]
    Classify -- pattern --> Map[旧書式の欄を写す 待ちは10倍]
    Map --> SlotP[枠へ pattern]
    Classify -- option --> WarnO[OptionIgnored]
    Classify -- 読めない --> WarnL[LegacyLine]
    Digit -- いいえ --> Anim{animation N で始まる}
    Anim -- interval --> SlotI
    Anim -- pattern --> Read[新しい書式の欄を読む]
    Read --> SlotP
    Anim -- option --> WarnO
    Anim -- 他 --> Keep[今のまま]
    SlotI --> Seen[FormatSeen に新旧の行を控える]
    SlotP --> Seen
    WarnO --> Seen
```

- 新旧どちらの行も同じ `animation_slot` の枠へ入る（番号が同じなら 1 つに束ねる）。
- `FormatSeen` は最初に見た旧書式の行と新しい書式の行（見出しと原文）と、descript の `version` を控える。`parse_all` の輪の後に `finish()` が「混在」「宣言の食い違い」を 1 件ずつ出す。

### 段 2: 再生ごとの選び

```mermaid
sequenceDiagram
    participant Start as 再生の始め
    participant Pace as Pace
    participant Rng as wait_rng
    participant Tick as 刻みの評価
    participant Pure as timeline calls origin
    Start->>Pace: start anim at
    alt 範囲を持つ animation
        Pace->>Rng: 1回だけ引く
    end
    Start->>Start: Playback に pace を持たせる
    Tick->>Pace: 範囲つき always は周の錨を now まで進める
    Tick->>Pure: frames pace elapsed
    Pure->>Pace: コマ k 周 n の待ち
    Pace-->>Pure: 最小と最大の間の待ち
```

- 範囲を持たない animation の再生は `wait_rng` を引かない（要件 6.13）。抽選の `rng`・呼び出しの `pick_rng` の引き方はこの spec で変わらない。
- 待ちは「種・animation の番号・周の番号・コマの番号」から決まる純関数。同じ再生の中で、コマの切り替え・呼び出しの予定・`move` の原点・見え方の境目が同じ待ちを見る。

## Requirements Traceability

| 要件 | 要約 | 部品 | 口 | 流れ・段 |
|---|---|---|---|---|
| 1.1 | `Ninterval` を interval として | Legacy・Decode | `legacy::classify` → `LegacyKey::Interval` | 段 1 振り分け |
| 1.2 | `NpatternM` を欄を並べ替えて | Legacy・WaitReader | `legacy::pattern` | 段 1 |
| 1.3 | サーフェスID の負を運ぶ | Legacy | `legacy::pattern`（`surface_id` は i64） | 段 1 |
| 1.4 | 同じ番号を束ねる・interval が後でも | Decode | `animation_slot`（既存） | 段 1 |
| 1.5 | 読めない数字のキーを 1 行 1 件 | Legacy・Model | `LegacyKey` の `Err` → `ShellIssue::LegacyLine` | 段 1 |
| 1.6 | surface・append の中だけ | Decode | `dispatch_block`（既存の振り分け） | 段 1 |
| 1.7 | 下流は区別しない | Legacy・Model | 同じ `Animation`・`Pattern` | 段 1（試験は seriko の表） |
| 1.8 | 欄の過不足は新と同じ | Legacy | `field_string`・`field_i64` の 0 埋め | 段 1 |
| 2.1 | 旧書式の数は 10 倍 | WaitReader | `WaitScale::TenMillis` | 段 1 |
| 2.2 | 旧書式の範囲は両端を 10 倍 | WaitReader | 段 1 は最小の 10 倍（`WaitRange` を残す）、段 2 で `PatternWait` | 段 1・段 2 |
| 2.3 | u32 を越えたら留めて 1 件 | WaitReader・Model | `ShellIssue::WaitClamped` | 段 1 |
| 2.4 | 新しい書式は換算しない | WaitReader | `WaitScale::Millis` | 段 1 |
| 3.1 | 呼び出しの 7 語は X の位置が相手 | Legacy | `legacy::pattern`（`pattern_target(fields, 4)`） | 段 1 |
| 3.2 | `[ID1,ID2]` を 1 欄・同じ候補 | Legacy（字句は既存） | 原文を `target` へ・`call_targets`（既存） | 段 1 |
| 3.3 | 旧書式の `move` | Legacy | 描く語と同じ写し | 段 1 |
| 3.4 | 読めない相手は新と同じ | 既存 `check_calls` | 変えない | 段 1 |
| 4.1 | `Noption` を option と同じ扱い | Legacy・Decode | `LegacyKey::Option` | 段 1 |
| 4.2 | option を働かせていない警告 | Decode・Model | `ShellIssue::OptionIgnored` | 旧書式は段 1・新しい書式は段 2 |
| 5.1 | 行の形で見分け・宣言で変えない | Legacy・Decode | `classify`（宣言を見ない） | 段 1 |
| 5.2 | 混在は両方読み 1 件 | FormatSeen・ParseAll | `ShellIssue::MixedFormats` | 段 1 |
| 5.3 | 宣言 1 に旧・宣言 0 に新で 1 件（混在は 5.2 の 1 件にまとめる） | FormatSeen | `ShellIssue::VersionMismatch` | 宣言 1 に旧は段 1・宣言 0 に新は段 2 |
| 5.4 | 宣言なしは 0・新があれば 1 件 | FormatSeen | `DeclaredVersion::Absent` を 0 として | 段 2 |
| 5.5 | 新旧で同じ番号は束ねる | Decode | `animation_slot`（同じ表） | 段 1 |
| 6.1 | 範囲をコマに来るたび・always は周ごと | Pace・Readers | `Pace::wait`・`Pace::advance` | 段 2 |
| 6.2 | 偏りなく | Pace | SplitMix64 の混ぜ＋乗算シフト | 段 2 |
| 6.3 | 「未対応」の警告を出さない | Model・WaitReader | `WaitRange` を消す | 段 2 |
| 6.4 | 逆の範囲は並べ直し・記録なし | WaitReader | `PatternWait::range` | 段 2 |
| 6.5 | 片側が数でない範囲は 0 と 1 件 | WaitReader・Model | `ShellIssue::WaitUnreadable` | 段 2 |
| 6.6 | 最小＝最大はその値 | Pace | `FrameWait::is_fixed` | 段 2 |
| 6.7 | 種を固定すれば再現 | Pace・Config | `wait_rng`（注入）・純関数 | 段 2 |
| 6.8 | 待機の確保を増やさない | Pace・Readers | `Pace` は `Copy`・選びは計算だけ | 段 2・`looper_alloc_tests.rs` |
| 6.9 | 着せ替えは待ちを使わない | 既存 `bind.rs`・`state.rs` | 変えない | 段 2（試験で確かめる） |
| 6.10 | 呼び出しの 7 語のコマは選ばない | Table | `loop_frame`（7 語は `FrameWait::fixed(0)`） | 段 2 |
| 6.11 | runonce の長さは選んだ合計 | Settle・Pace | `settle_time`・書き出しの `wait_rng` は 0 | 段 2 |
| 6.12 | 時刻 0 は最小で判定 | Compose・Pace | `wait.min()`・`Pace::REST` | 段 2 |
| 6.13 | 範囲の無いシェルは引かない | Pace・Config | `Pace::start` が `has_range()` のときだけ引く | 段 2 |
| 6.14 | 範囲でなく数でない待ちは 0 と 1 件 | WaitReader・Model | `ShellIssue::WaitUnreadable` | 段 2 |
| 7.1 | 数字で始まるキーは値か警告 | Legacy | `classify` の 3 形以外は全部 `LegacyLine` | 段 1 |
| 7.2 | 読み込みにつき 1 度 | Model・ParseAll | 警告は全部読み手が積む（再生は記録しない） | 段 1・段 2 |
| 7.3 | 見出しと原文を含む | Model | 全部の新しい型が `heading`・`text`（または `SourceLine`） | 段 1・段 2 |
| 8.1 | SSP の測り | （済）`research.md` §8 | — | 設計の前に済 |
| 8.2 | 食い違いは要件を改め §8 へ | Docs | `COMPAT_ARCHITECTURE.md` §8 の行 | 要件は改め済・文書は段 2 の後 |
| 9.1 | 正典の新旧の例が同じ値 | 試験 | `table_legacy_tests.rs`（段 1）・範囲の値は段 2 で足す | 段 1・段 2 |
| 9.2 | 決定論の試験 | 試験 | Testing Strategy の全部 | 段 1・段 2 |
| 9.3 | 網羅台帳の行 | Docs | `assets.toml` | 段 2 の後 |
| 9.4 | §8 に行を足す | Docs | `COMPAT_ARCHITECTURE.md` | 段 2 の後 |
| 9.5 | `alto_test` の実機 1 回 | RealRun | 下の「実機の確かめ」 | 段 2 の後 |

## Components and Interfaces

| 部品 | 層 | 役 | 要件 | 主な依存 | 契約 |
|---|---|---|---|---|---|
| Legacy（`legacy.rs`） | 読み手 | 旧書式の見分けと写し・新旧の控え | 1.1〜1.8, 3.1〜3.3, 4.1, 5.1〜5.5, 7.1 | WaitReader (P0)・Decode (P0) | Service, State |
| WaitReader（`pattern_wait.rs`） | 読み手 | ウェイトの欄の読み | 2.1〜2.4, 6.3〜6.5, 6.14 | Reading (P0) | Service |
| Decode（`decode.rs` の変更） | 読み手 | 振り分け・option・version | 1.4, 1.6, 4.1, 4.2, 5.1, 5.5 | Legacy (P0) | Service |
| ParseAll（`parse.rs` の変更） | 読み手 | 輪の後の 1 件 | 5.2〜5.4, 7.2 | FormatSeen (P0) | Batch |
| Model（`model.rs` の変更） | 型 | `ShellIssue`・`PatternWait` | 1.5, 2.3, 4.2, 5.2〜5.4, 6.3, 6.5, 6.14, 7.3 | — | State |
| Compose（`nesting.rs`・`import.rs`） | 世界の表 | 時刻 0 を最小で | 6.12, 6.9 | Model (P0) | — |
| Table（`table*.rs`） | 再生の表 | `FrameWait`・`LapLength` | 6.10, 6.1 | Model (P0) | State |
| Pace（`pace.rs`） | 再生 | 再生ごとの選び・周の錨 | 6.1, 6.2, 6.6〜6.8, 6.11〜6.13 | Table (P0)・Config (P0) | Service, State |
| Readers（timeline・looper・parts・origin・calls） | 再生 | 待ちを全部 `Pace` で引く | 6.1, 6.8, 6.10, 6.11 | Pace (P0) | — |
| Config（`SerikoLoopConfig`・`areka-runtime`） | 配線 | `wait_rng` | 6.7, 6.13 | — | State |
| Settle（`settle.rs`） | 書き出し | 選んだ合計で T | 6.11 | Pace (P0) | Service |
| Docs | 文書 | 台帳・§8 | 8.2, 9.3, 9.4 | — | — |
| RealRun | 確かめ | `alto_test` の 1 回 | 9.5 | 段 2 の全部 (P0) | Batch |

### 読み手（段 1）

#### Legacy

| 欄 | 中身 |
|---|---|
| Intent | 数字で始まるキーを旧書式の 3 形に見分け、旧書式の pattern定義を新しい書式と同じ `Pattern` に写し、新旧の行と版の宣言を控える |
| Requirements | 1.1, 1.2, 1.3, 1.5, 1.7, 1.8, 3.1, 3.2, 3.3, 4.1, 5.1〜5.4, 7.1 |

**責務と縛り**
- 旧書式かどうかは**キーの形だけ**で決める（宣言を見ない＝5.1）。キーが ASCII の数字で始まれば旧書式の候補で、`N`（10 進・`u32`）の後が `interval`／`option`（完全一致・小文字）か `pattern` ＋ `M`（1 字以上の 10 進・`u32`・後ろに字が無い）のときだけ値にする。それ以外（`0foo`・`0pattern`・`0pattern0x`・桁あふれ・`0.5` など）は 1 行 1 件の `LegacyLine`（1.5・7.1）。
- 旧書式の pattern定義 `NpatternM,ID,WAIT,METHOD,X,Y` の写し（欄の番号は 0 始まりで、0 がキー）:
  - 描画メソッドの語（欄 3）を `pattern_word` で見分ける。
  - 呼び出しの 7 語（`start`・`stop`・`alternativestart`・`alternativestop`・`parallelstart`・`parallelstop`・`insert`）: 相手の欄は欄 4 から（`pattern_target(fields, 4)`＝`(` で始まり `)` を含まないなら `)` まで継ぎ直す。`[…]` は字句の段が 1 欄に守る）。`target` は原文のまま、`surface_id` は相手の欄の原文を `i64` で読めた値（読めなければ 0＝新しい書式の欄 2 と同じ規則）、`wait` は欄 2 を 10 ミリ秒単位で、`x`・`y` は 0（旧書式の呼び出しは X の位置を相手に使うので座標を持たない）。相手の欄の後ろの欄は読まない（1.8）。
  - それ以外の語（描く語・`move`・知らない語・`import`）: `surface_id`＝欄 1（`i64`・負を保つ＝1.3）、`target`＝欄 1 の原文、`wait`＝欄 2 を 10 ミリ秒単位、`x`＝欄 4、`y`＝欄 5。欠けた欄は 0（または空）、余る欄は読まない（1.8）。
  - `method` は欄 3 の原文。
- 旧書式の `Ninterval,…` は、欄 1 以降を新しい書式の `normalize_interval` と同じ規則で読む（欄の並びは新旧で同じ）。
- 新旧の控え（`FormatSeen`）: 最初に読めた旧書式の行（interval・pattern・option のどれか）と、最初に読めた新しい書式の行（`animationN.` の後が `interval`・`pattern*`・`option` の行）を `SourceLine { heading, text }` で控える。descript の `version` は後の行が勝つ。

**依存**
- Inbound: Decode — 数字で始まるキーの行を渡す (P0)
- Outbound: WaitReader — 欄 2 の待ち (P0)・`pattern_word`（既存）— 語の見分け (P0)

**契約**: Service [x] / State [x]

##### Service Interface

```rust
pub(super) enum LegacyKey {
    Interval { id: u32 },
    Pattern { id: u32, index: u32 },
    Option { id: u32 },
}

/// キーが数字で始まらなければ `None`（旧書式の候補でない）。数字で始まり 3 形のどれでもなければ `Some(Err(()))`。
pub(super) fn classify(key: &str) -> Option<Result<LegacyKey, ()>>;

/// 旧書式の pattern定義の行を、新しい書式で書いた同じ中身の `Pattern` にする（崩れは `reading` に積む）。
pub(super) fn pattern(index: u32, fields: &[String], reading: &mut Reading) -> Pattern;
```

##### State Management

```rust
pub(super) struct FormatSeen {
    legacy: Option<SourceLine>,
    modern: Option<SourceLine>,
    version: DeclaredVersion,
}

impl FormatSeen {
    pub(super) fn saw_legacy(&mut self, heading: &str, fields: &[String]);
    pub(super) fn saw_modern(&mut self, heading: &str, fields: &[String]);
    pub(super) fn declare(&mut self, value: Option<&str>);
    /// 輪の後に 1 回: 混在 1 件・食い違い 1 件・読めない宣言 1 件まで。
    pub(super) fn finish(&self, issues: &mut Vec<ShellIssue>);
}
```

- `finish` の決め（シェルにつき各 1 件まで）:
  - 新旧の両方を見た → `MixedFormats { declared, legacy, modern }` の 1 件だけ（5.2・5.3 の後段）。混在のシェルは必ずどちらかの書式が宣言と食い違うが、`VersionMismatch` は重ねて出さず、宣言の値を `MixedFormats` に書く（設計の討議 3）。
  - 旧書式の行だけで、宣言が `1` → `VersionMismatch { declared, line: legacy }`（5.3）。段 1。
  - 新しい書式の行だけで、宣言が `0` または無い（ukadoc の既定 0）→ `VersionMismatch { declared, line: modern }`（5.3・5.4）。**段 2**（今の書き方のシェルに新しく出る警告なので、`windows` に直に依存するクレートの試験の数を変えないよう、移行の着地の後に入れる＝設計の討議 1）。
  - 宣言が無く旧書式の行だけ → 何も出さない（5.4）。
  - `version` の値が `0`・`1` のどちらでもない（`2`・`abc`・空）ときは、既定の 0 として読み、`VersionUnreadable { text }` を 1 件出す（ログの原則＝黙って捨てない）。段 1（今の検体の `version` は全部 `1`）。

**実装メモ**
- 統合: `decode_animations` の頭で `classify(key)` を見る。`Some(Ok(Interval))` は `normalize_interval` で枠へ、`Some(Ok(Pattern))` は `legacy::pattern` で枠へ、`Some(Ok(Option))` は `OptionIgnored` を積む、`Some(Err)` は `LegacyLine` を積む。`None` は今の `animation` の道へ。
- 確かめ: 見分けの全部の形と、写しの各語の場合を `legacy_tests.rs` で。
- 危険: `pattern_word` の語の見分けは小文字の完全一致（今の新しい書式と同じ）。旧書式でも同じにする。

#### WaitReader

| 欄 | 中身 |
|---|---|
| Intent | pattern定義のウェイトの欄の原文を、単位を引数にして待ちの値へ読む |
| Requirements | 2.1, 2.2, 2.3, 2.4, 6.3, 6.4, 6.5, 6.14 |

**責務と縛り**
- 単位は `WaitScale::Millis`（新しい書式）と `WaitScale::TenMillis`（旧書式）。換算は旧書式だけ（2.4）。
- 欄が無い・空 → 0、記録なし（1.8 の「足りない欄は 0」と同じ）。
- 段 1: 数 → その値（旧書式は 10 倍）。`最小-最大`（両側が数）→ 今と同じく小さい方を待ちにして `WaitRange` を積む（旧書式は 10 倍してから）。それ以外 → 0、記録なし（今のまま）。
- 段 2: 数 → `PatternWait::fixed`。`最小-最大`（両側が 0 以上の数）→ `PatternWait::range`（両端を並べ直す＝6.4・記録なし・`WaitRange` は出さない＝6.3）。`-` を含み片側が数でない（`100-abc`・`100-`・`-100`）→ 0 と `WaitUnreadable`（6.5）。範囲でなく数でない（`abc`）→ 0 と `WaitUnreadable`（6.14）。
- 10 倍が `u32::MAX`（ミリ秒）を越える → `u32::MAX` に留めて `WaitClamped` を 1 件（範囲は両端それぞれに留め、行につき 1 件＝2.3）。
- 新しい書式で `u32` に入らない数（`4294967296`）は「数として読めない」とし、0 と `WaitUnreadable`（段 1 では今のまま記録なしの 0）。
- 旧書式は `u32` に入らない数も 10 倍が上限を越える数として留め、`WaitClamped` を 1 件積む（大きい数ほど待ちが短くなる逆転を作らない）。

**契約**: Service [x]

```rust
pub(super) enum WaitScale { Millis, TenMillis }

/// 段1: u32 を返す。段2: PatternWait を返す（崩れは reading に積む）。
pub(super) fn read_wait(fields: &[String], idx: usize, scale: WaitScale, reading: &mut Reading) -> PatternWait;
```

#### Decode・ParseAll・Model の変更

- **Decode**（1.4・1.6・4.1・4.2・5.1・5.5）: 旧書式の `Noption` の行には段 1 から、新しい書式の `animationN.option` の行（今は黙って捨てる）には**段 2** から `OptionIgnored` を積む（設計の討議 1）。新旧の行を読めたら `FormatSeen` に控える。descript の枝で `version` の行を `FormatSeen::declare` へ渡す（ほかの行は今のまま捨てる）。旧書式の見分けは `decode_animations` の中だけで行うので、descript・別名のブレスは旧書式として読まない（1.6）。`decode()`（試験の口）は `finish` を呼ばない。
- **ParseAll**（5.2〜5.4・7.2）: `for token in &tokens { … }` の後に `reading.finish()` を 1 回。崩れは読み込みにつき 1 度だけ積まれる。
- **Model**（7.3）: 足す型（全部 `WARN`）。

| 型 | 名指す | 文言の芯 | 要件 |
|---|---|---|---|
| `LegacyLine { heading, text }` | 見出し・行の原文 | 旧書式の行として読めないので飛ばした | 1.5, 7.1 |
| `OptionIgnored { heading, text }` | 見出し・行の原文 | animation の option は働かせていないので使わない | 4.2 |
| `WaitClamped { heading, text }` | 見出し・行の原文 | 10 倍した待ちが上限を越えるので上限に留めた | 2.3 |
| `MixedFormats { declared: DeclaredVersion, legacy: SourceLine, modern: SourceLine }` | 宣言と両方の最初の行 | 旧書式と新しい書式の行が混ざっている（両方読んだ・宣言の食い違いもこの 1 件で知らせる） | 5.2, 5.3 |
| `VersionMismatch { declared: DeclaredVersion, line: SourceLine }` | 宣言と食い違う最初の行 | `version` の宣言（無しは 0）と行の書式が食い違う（読んだ） | 5.3, 5.4 |
| `VersionUnreadable { text }` | descript の行の原文 | `version` の値が 0・1 でないので 0 として読んだ | 7.1 |
| `WaitUnreadable { heading, text }`（段 2） | 見出し・欄の原文 | 待ちが読めないので 0 にした | 6.5, 6.14 |
| `WaitRange`（段 2 で消す） | — | — | 6.3 |

```rust
pub struct SourceLine { pub heading: String, pub text: String }
pub enum DeclaredVersion { Absent, Legacy, Modern }
```

- `ShellIssue` は今の方針どおり `#[non_exhaustive]` を付けない。網羅の match は `model.rs` の 2 つだけ。

### 世界の表と再生（段 2）

#### Model の値: `PatternWait`

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PatternWait { min: u32, max: u32 } // ミリ秒・min <= max

impl PatternWait {
    pub const fn fixed(ms: u32) -> Self;
    pub fn range(a: u32, b: u32) -> Self; // 小さい方を min に並べ直す
    pub const fn min(self) -> u32;
    pub const fn max(self) -> u32;
    pub const fn is_fixed(self) -> bool;
}
```

- `Pattern.wait: PatternWait`。読み手は「最小で判定するか（時刻 0）」「範囲を運ぶか（seriko）」を型で選ばされる。

#### Compose

- `nesting.rs` の `always` の時刻 0 の行と `import.rs` の時刻 0 の絵の判定は `wait.min()` で読む（6.12）。
- `import.rs` の着せ替えの子の待ち（`ImportChild.wait_ms`）は `wait.min()`（着せ替えは範囲から選ばない＝6.9）。

#### Table

- `LoopFrame.wait: FrameWait`（ミリ秒の最小・最大・`Copy`）。描くコマ・`move`・`import` の行の最初のコマは `PatternWait` をそのまま運ぶ。呼び出しの 7 語のコマは `FrameWait::fixed(0)`（6.10）。動く絵の子・取り込んだ絵の後ろのコマ（画像ファイルの遅れ）は固定。
- `LoopAnimation::has_range()` は、コマのどれかが固定でないか。
- `LoopTrigger::Always { lap: LapLength, laps }`。`LapLength::Fixed(TimeSpan)` は今の周期（範囲の無い `always`・動く絵の子・取り込んだ絵の子）、`LapLength::Paced` は範囲を持つ手書きの `always`。欄の名前を変えるので、周期を直に読む所は全部コンパイラが挙げる（`Always { .. }` で種類だけ見る所はそのまま）。
- `always` を採らない条件（今は「待ちの合計が 0」）: 固定は今のまま、範囲つきは「最大の合計が 0」（＝全部 0 の固定と同じ）で `warn!` して採らない。
- `total_wait` は固定の列だけに使い、範囲を含む列には `Pace` の合計を使う。

#### Pace

| 欄 | 中身 |
|---|---|
| Intent | 再生 1 回ぶんの待ちの選びを `Copy` の値に閉じ込め、コマの待ちを純関数で返す |
| Requirements | 6.1, 6.2, 6.6, 6.7, 6.8, 6.11, 6.12, 6.13 |

**責務と縛り**
- 選びの種は、範囲を持つ animation の再生の始めに `wait_rng` を 1 回引いた値と animation の番号をまとめた 64 ビット。範囲を持たない animation では引かない（6.13）。
- コマ k（周 n）の待ち: 固定（最小＝最大）ならその値（6.6）。範囲なら、種・n・k を SplitMix64 と同じ混ぜ方で 64 ビットにし、Lemire の乗算シフトで `0..=(最大−最小)` のミリ秒へ縮めて最小に足す（6.2・刻みは 1 ミリ秒）。状態を変えない（6.7・6.8）。
- 周の錨（範囲つきの `always` だけ）: 今の周の番号と頭の時刻、続いている最初の周の番号を持つ。刻みの評価で、その時計を読む前に `advance(now)` で今の時刻を含む周まで進める（1 周ごとの選び直し＝6.1）。1 回の評価で進める周の数に上限 `PACE_CATCH_UP_LAPS` を置き、上限に届くか 1 周の合計が 0 のときは今の時刻を頭にして周を置き直す（作者の誤りではないので `debug!` だけ）。合計が 0 の周を置き直すのは周の頭が今の時刻より前のときだけで、同じ時刻で呼び直しても錨は変わらない。
- 前の時刻を引く所（起点のたどり・呼び出しの予定）は、錨から前へ周の長さを純関数で数えて引く。置き直した周より前は引かない。
- 時刻 0 の見え方の比べ（「経過 0 と同じなら載せない」）は `Pace::REST`（全部のコマを最小で読む）を使う（6.12）。

**契約**: Service [x] / State [x]

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameWait { min_ms: u32, max_ms: u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LapLength { Fixed(TimeSpan), Paced }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Pace { key: Option<u64>, lap: u64, lap_start: TimePoint, first_lap: u64 }

impl Pace {
    pub(crate) const REST: Pace;
    pub(crate) fn start(anim: &LoopAnimation, at: TimePoint, wait_rng: &mut LoopRng) -> Pace;
    pub(crate) fn wait(&self, lap: u64, k: usize, w: FrameWait) -> TimeSpan;
    pub(crate) fn lap_total(&self, frames: &[LoopFrame], lap: u64) -> TimeSpan;
    pub(crate) fn advance(&mut self, frames: &[LoopFrame], now: TimePoint);
    /// 時刻 at が何周目の頭から何だけ経ったか（固定は割り算・範囲つきは錨から）。
    pub(crate) fn locate(&self, anim: &LoopAnimation, started_at: TimePoint, at: TimePoint) -> (u64, TimeSpan);
}
```

- 事前条件: `start` に渡す `wait_rng` は範囲を持つ animation のときだけ呼ばれる。`advance` は範囲つきの `always` の時計だけに呼ぶ。
- 事後条件: 同じ `Pace`・同じ周・同じコマには、いつ誰が聞いても同じ待ちを返す。
- 不変: `Pace` は確保を持たない。範囲を持たない animation の `Pace` は `key == None` で、待ちは最小（＝最大）。

#### Readers（待ちを足し合わせる所）

- `timeline.rs` の `frame_at`・`current_frame_index`・`always_at`・`always_visible` は `&Pace` を受け、コマの待ちを `Pace::wait` で引く。範囲の無い `always` は今の割り算（`lap_of`）のまま。
- 再生の状態に `pace` を足す: `Playback { started_at, acts_through, pace }`・`PartAnim::Playing { started_at, acts_through, pace }`。どれも `Copy` のまま。
- **周の錨の持ち主は再生の状態（`Playback`・`PartAnim::Playing`・面に入ったときの `always` の時計の持ち主）の 1 か所だけ**（設計の討議 2）。刻みの評価で、その再生を読む前に持ち主の `pace.advance(now)` を 1 回呼ぶ（置き直しもここだけ）。`CellClock::{Play, Always}` は錨を自分では進めず、読むたびに持ち主の今の `pace` から作る。`CellHistory` が控える写しは、控えた時刻より前の時刻を引くためだけに使う。
- 再生を始める所（抽選・3 語の引き金・呼び出し・部品の引き金・面に入ったときの `always`）は全部 `Pace::start` を通す。
- 範囲つきの `always` の錨を進める所: 評価（刻み・作り直し）の頭で、その評価のどの読み手（引き金・働きのコマ・コマを置く所・起点）よりも前に 1 回。一番上は `looper_play.rs` の `advance_top_anchors`（面の段ごと）、部品は `parts_calls.rs` の `advance_anchors`（部品 1 つの評価ごと）。その評価で生まれた時計は進めない（周の頭がその評価の時刻）。
- `calls.rs` の `next_due`: 範囲の無い再生は今のまま。範囲つきの単発の再生はコマの予定を `Pace::wait` の累計で、範囲つきの `always` は錨の周と前の周（`through` までさかのぼる分）から引く。
- `origin.rs` の `bounds`・`view_at`: 待ちの累計を `Pace` で引く。範囲つきの `always` は今の周・前の周・最初の周を錨から引き、間の周は前の周で代表させる（今の「2 周目からは同じ見え方を繰り返す」と同じ考え）。
- `move` の原点（`origin.rs`）と呼び出しの予定は、同じ再生の持ち主の `Pace` を読むので、コマの切り替えと同じ待ちを見る（周をまたいでも同じ＝試験で縛る）。

#### Config と Settle

- `SerikoLoopConfig` に `pub wait_rng: LoopRng` を足す（「ウェイトの範囲から待ちを選ぶ乱数。範囲を持つ再生の始めにだけ引く」）。`disabled()` は `seeded_rng(0)`。
- `areka-runtime` の `entropy_seeds()` は 3 本を返し、`wait_seed` を今の `info!` の再現用の記録に加える。
- `settle_surface` の `wait_rng` は常に 0 を返す。`settle_time(table, surface_id)` は `runonce` ごとに同じ 0 の乱数で `Pace::start` を作り、その `lap_total` の最大を返す（6.11）。範囲の無いシェルでは今と同じ値。

### 文書と実機

#### Docs

- 台帳（9.3）: `version,*`（今 `absent`）・`animation*.interval`・`animation*.pattern*`（今 `degraded`）・`animation*.option,オプション`・`animation*.option,exclusive`・`animation*.option,background`・`animation*.option,shared-index`（記録が出るようになる）・`alternativestart`（旧定義の `[…]`）の状態と注記を、両段の実装に合わせて直す。
- §8（8.2・9.4）: 行の形で読み分ける（宣言で変えない）・新旧の混在を止めずに両方読む（ukadoc の「エラー」と違い、今の SSP と同じ）・宣言なしで新しい書式は警告（SSP と同じ）・範囲の逆は並べ直す・範囲の崩れと数でない待ちは 0 と警告（SSP は Warning を出し、値は測れなかった）・旧書式の範囲は両端を 10 倍し 1 ミリ秒刻みで選ぶ（単位は測れなかった＝ukadoc の単位の変更に依る）。

#### RealRun（9.5）

- 段 2 の後に 1 回だけ。開発者の SSP のフォルダの `alto_test` の `shell\master` を worktree の `target\seriko-legacy-real\` の下の emo2 の写しの `shell\` へ写し、そのシェルを出させて短く走らせる（排他テストの机を取り、走りの間だけ画面上端に帯を出す。終わったら帯を消して机を返す）。
- 確かめ: ⑴ 旧書式のアニメーションが動く（seriko の再生の記録が出る） ⑵ この spec の警告の数が、同じ `surfaces.txt` を `parse_all` に通した数（走りの前に試験の道具で数える）と一致する。`alto_test` は宣言なし・旧書式だけ・範囲と option の行は 0 なので、混在・食い違い・option・範囲の警告は 0 を見込む。
- ゴーストごとではなく、シェルだけを emo2 の写しに入れる（SSP の測りと同じ形・外の SHIORI を動かさない）。

## Data Models

### Domain Model

- **pattern定義のウェイト**: 固定（最小＝最大）か範囲（最小 < 最大）。単位はミリ秒。旧書式は読むときに 10 倍して同じ値にする。
- **再生ごとの選び（`Pace`）**: 再生 1 回（`always` は周 1 つ）につき、範囲を持つコマの待ちを 1 つずつ決める。値は種・animation の番号・周・コマから決まり、状態として持つのは種と周の錨だけ。
- **新旧の控え（`FormatSeen`）**: 1 回の読み込み（`parse_all`）の間だけ生き、輪の後に警告へ変わって消える。

### Logical Data Model

| 値 | 持ち主 | 生き方 |
|---|---|---|
| `PatternWait` | `Pattern`（`areka-parsers`） | シェルを読むたびに作る・不変 |
| `FrameWait`・`LapLength` | `LoopFrame`・`LoopTrigger`（`areka-seriko`） | 表を作るときに 1 回・不変 |
| `Pace` | 再生の状態（`Playback`・`PartAnim`）が持ち主・`CellClock` は読むたびに持ち主から作る | 再生の始めに作る・範囲つきの `always` は持ち主の 1 か所で刻みごとに錨が進む |
| `wait_rng` | `SerikoLoopConfig` → `LoopRuntime` | 起動のとき 1 本・範囲を持つ再生の始めにだけ進む |

## Error Handling

### Error Strategy

- 読み手は今の作法どおり失敗しない（`Result` を返さない・パニックしない）。読めない行・欄は値にしないか 0 にし、そのたびに `ShellIssue` を 1 件積む（記録なしに捨てない＝7.1）。
- 記録は読み込みにつき 1 度（7.2）。再生の側は範囲から選ぶたびに記録しない。周の置き直しは `debug!` だけ（作者の誤りではない）。
- 範囲つきの `always` で最大の合計が 0 は、今の「合計 0 の `always`」と同じ `warn!` で採らない。

### Monitoring

- 記録の口は `areka-emo-present` の今の一般の口（`severity()`・`message_in()`）で、この spec で口を足さない。
- 本番の `wait_rng` の種は `info!` に出す（同じ種で選びを再現できる）。

## Testing Strategy

すべて実時間・実乱数・実ファイルに依らない（9.2）。試験は兄弟の `*_tests.rs` に置き、名前に要件の番号を入れない。

### 段 1（読み手）

- `legacy_tests.rs`:
  - 3 形の見分けと、読めない形（`0foo`・`0pattern`・`0pattern0x`・桁あふれ・`0.5`）が 1 行 1 件の `LegacyLine` になること（1.5・7.1）。
  - 描く語の写し（欄の並べ替え・負のサーフェスID・10 倍）と、欄の過不足（`0pattern0,0,5,overlay`・余る欄）（1.2・1.3・1.8・2.1）。
  - 呼び出しの語の相手の欄: `stop,1`・`alternativestart,[1,2]`・`alternativestart,(1,2)`（字句で割れた欄の継ぎ直し）・相手の欄が無い行（3.1・3.2・3.4）。`move` の写し（3.3）。
- `pattern_wait_tests.rs`: 新しい書式は換算しない・旧書式は 10 倍・10 倍で上限を越えると留めて 1 件・範囲の両端をそれぞれ留める・空の欄は記録なしの 0（2.1〜2.4・1.8）。段 2 で範囲・逆の範囲・崩れ・数でない待ちを足す（6.3〜6.5・6.14）。
- `decode_legacy_format_tests.rs`（`parse_all` を通す）:
  - 宣言なし・`version,0`・`version,1` × 旧だけ・新だけ・混在の表で、出る警告の種類と数（5.1〜5.4）。宣言が descript より前・後のどちらに書かれても同じ（輪の後の判定）。段 1 では「新だけ」の列は警告 0（今と同じ）を固定し、段 2 で宣言 0・宣言なしの「新だけ」を 1 件へ書き換える。
  - 新旧で同じ番号が 1 つに束ねられ、interval が pattern より後でも束ねられる（1.4・5.5）。
  - `Noption` が 1 行 1 件の `OptionIgnored`（4.1・4.2・段 1）。`animationN.option` は段 1 では今と同じく記録 0、段 2 で 1 行 1 件。
  - descript・別名のブレスの数字のキーを旧書式として読まない（1.6）。
  - 全部の新しい警告の文言が見出しと原文を含む（7.3）。
- `areka-seriko/src/table_legacy_tests.rs`: 正典の新旧の例（`caption_seriko-redefine` の `surface1` の 2 つの書き方）を `AnimationTable` にして等しいこと（10 倍を含む・相手の候補が同じ・1.7・9.1）。

### 段 2（範囲）

- `pace_tests.rs`: 同じ種で同じ待ちの並び（6.7）・最小＝最大は常にその値（6.6）・選んだ待ちが両端を含めて範囲に収まり、多くの種で各値がほぼ同じ回数出る（6.2）・範囲を持たない animation の `Pace::start` は乱数を呼ばない（6.13）・周が変わると選び直す（6.1）・錨の上限と合計 0 の周の置き直し。
- `looper_pace_tests.rs`（注入の刻みと注入の乱数）:
  - 抽選・`runonce`・呼ばれた再生が、再生のたびに違う待ちを選び、1 回の再生の中では同じ待ちを使う（6.1）。
  - `always` が周ごとに選び直す（6.1）。
  - 呼び出しの語のコマは範囲を使わず、`move` は選んだ待ちで動く（6.10）。
  - 呼び出しの予定と `move` の原点がコマの切り替えと同じ待ちを見る。範囲つきの `always` で周をまたぐ刻みの前後でも、3 つが同じ周・同じ待ちを見る（錨の持ち主が 1 か所であること）。
  - 範囲の無いシェルで `wait_rng` が 1 度も呼ばれず、抽選・選びの乱数の呼ばれ方の列が今と同じ（呼ばれた回数と引数を記録する注入の乱数で比べる）（6.13）。
  - 着せ替えの表示が待ちを使わない（6.9）。
- `settle_tests.rs`（既存に足す）: 範囲つきの `runonce` の書き出しの時刻が、その再生で選んだ待ちの合計と等しい（6.11）。
- `areka-emo-compose` の `import_tests.rs`・`nesting` の試験: 最小 0・最大 100 の行が時刻 0 の見え方に入る（6.12）。
- `looper_alloc_tests.rs`: 範囲つきの `sometimes` と `always` を持つ手作りのシェルで、温まりの後の刻みの確保が 0（6.8）。`tests/alloc_count.rs`（emo2）はそのまま緑。
- `decode_tests_animation_tests.rs`: `最小-最大` が `PatternWait` の範囲になり `WaitRange` を出さない（6.3）。

### 実機

- 段 2 の後に `alto_test` で 1 回（9.5・上の RealRun）。

## Performance & Scalability

- 待機の毎フレームの確保 0（6.8）: `Pace` は `Copy`、待ちの選びは整数の計算だけ、錨の進めはその場で書き換える。表に選んだ待ちの列を積まない。
- 毎刻みの計算は今と同じ「コマの数」に比例する（`current_frame_index` の累計の中で `Pace::wait` を呼ぶ）。範囲の無いシェルは `key == None` の枝で今と同じ値を足す。
- 範囲つきの `always` の錨の進めは 1 回の評価で上限 `PACE_CATCH_UP_LAPS` まで。

## Migration Strategy

```mermaid
flowchart LR
    S1[段1 旧書式の読み areka-parsers] --> Wait[windows-rs-migration が main に着地]
    Wait --> Merge[main を取り込む]
    Merge --> S2[段2 ウェイトの範囲]
    S2 --> Docs[台帳と 8節]
    Docs --> Real[alto_test の実機 1回]
```

- 段 1 は `Pattern`・`Animation`・`Shell`・`LoopFrame`・`SerikoLoopConfig` の形を変えず、`areka-parsers`・`areka-seriko`（試験だけ）の外に触れない。段 1 で足す警告は、旧書式の行か `version` の読めない値があるときだけ出る（今の検体は旧書式の行 0・`version` は全部 `1`）ので、今の書き方のシェルの記録の数は変わらない（設計の討議 1）。段 1 の後の状態でも、範囲は今の「最小と `WaitRange`」のまま動く（旧書式の範囲は最小の 10 倍）。
- 段 2 は `windows-rs-migration` のセッションとの調整で、移行の着地を待たずに続けて行い、この spec を先に main へ着地させる（移行の側が main を取り込んで合わせる）。`areka-emo-atlas`・`areka-emo-present` では `Pattern { … }` の組み立ての行と記録の数の試験の期待だけを触り、`windows` の `use` の行と両クレートの `Cargo.toml`・`Cargo.lock` には触らない。

## Open Questions / Risks

- **設計の討議で決めたこと**（2026-12-08・全議題を推奨案で確定）:
  1. 今の書き方のシェルに新しく出る警告（宣言 0・宣言なしで新しい書式の行の `VersionMismatch`、`animationN.option` の `OptionIgnored`）は段 2 で入れる。段 1 の警告は旧書式の行か読めない `version` があるときだけ出る。
  2. 範囲つきの `always` の周の錨は再生の状態の 1 か所が持ち、刻みごとにそこで進める（置き直しもそこだけ）。`CellClock` は読むたびに持ち主から作る。1 回の評価で進める周の上限は `PACE_CATCH_UP_LAPS = 1024`。
  3. 新旧の混在は `MixedFormats` の 1 件にまとめ、宣言の値をそこに書く（`VersionMismatch` を重ねない）。
  4. 次の前提をそのまま採る: 待ちを選ぶ乱数は 3 本目の `wait_rng`／`version` の値が 0・1 以外なら 0 として読み `VersionUnreadable` を 1 件／新しい書式で `u32` に入らない待ちは数として読めない（0 と `WaitUnreadable`）／最小 0 の範囲を持つ先頭のコマが、時刻 0 の絵には出て再生の頭で出ないことがあるのを受け入れる（偏りなく選ぶほうを優先）／実機はシェルだけを emo2 の写しに入れる／`interval,bind` の animation が呼び出しで再生されるときは範囲から選ぶ（6.9 は着せ替えの表示の話）／起点のたどりで範囲つきの `always` の間の周は前の周で代表させる／旧書式の範囲は両端を 10 倍し 1 ミリ秒刻みで選ぶ。
- **危険**:
  - `parts.rs` は 974 行、`looper.rs` は 908 行。どちらも増分を数行に抑え、越えるなら書き足す中身（`always` の欄の書き込み・選びの配線）を兄弟のファイルへ出す。
  - 段 2 は `Pattern { … }` を組む所と、`SerikoLoopConfig { … }` を組む約 60 か所（多くは試験・`areka-runtime` の試験は 9 か所）に機械的に触れる。移行の後の main の上で行う。最終の一覧はコンパイラが挙げる。
  - 範囲つきの `always` の錨は新しい状態。範囲の無いシェルの道を変えていないことは、今の seriko の試験が全部そのまま緑であることで縛る。

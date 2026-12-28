# Design Document: flele-wma-decode

## Overview

**Purpose**: `flele` に WMA の読み手を 1 つ足し、WMA のファイルをほかの形式と同じ口で鳴らせるようにする。

**Users**: `flele` を組み込む開発者と、後で `\_v` を `flele` につなぐ `sound-canon-tags` が使う。areka はまだ `flele` を呼んでいないので、この spec だけでは areka の動きは変わらない。

**Impact**: `crates/flele/src/reader/` に Media Foundation（以下 MF）を呼ぶ読み手を足し、頭の並びの見分けと Cargo の機能を 1 つずつ増やす。公開の API・`stream/`・`engine/`・出力の動きは変えない。

印: **〔測〕** はこの機械で動かして確かめたこと、**〔推測〕** は確かめていないこと。測った条件と数は `research.md` に書いた。

### Goals

- WMA の再生・ループ・シークを、サンプルの番号がほかの形式と同じ正確さで合う形で動かす。
- WMA を読む機能が無い Windows でも、実行ファイルが起動し、WMA だけが失敗する。
- 機能 `wma` を切ると、MF を呼ぶコードが組み込まれない。

### Non-Goals

- `requirements.md` の Out of scope に挙げたもの（ほかの形式、DRM の解除、映像つきのファイル、タグの読み出し、公開の API の変更）。
- ほかの形式を MF で読むための共通の層。使う読み手が 1 つなので作らない。
- 読み取りが返らなくなった場合の時間切れ。

## Boundary Commitments

### This Spec Owns

- `crates/flele/src/reader/wma/` の読み手と、MF に渡すファイルの口。
- 束縛 `bindings_wma.rs` と、その指示書 `flele.wma.txt`。
- 機能 `wma`、頭の並びの見分けの 1 行、WMA の検体とテスト、README の WMA の説明。
- 上の変更で要る小さな移し替え: `ComGuard`、範囲の検査、`Reader` の `Send`、`dynlib.rs` の記録の頭。

### Out of Boundary

- `stream/`・`engine/`・`output/` の動きと公開の API。
- `sound-canon-tags` のタグの接続と、`flele-music-formats` の形式。
- `.kiro/steering/` の `flele` の機能の説明（`/kiro-complete` の文書の更新で直す）。

### Allowed Dependencies

- 今ある依存だけを使う: `windows-core`（`#[implement]` と `#[interface]` を含む）・`thiserror`・`tracing`。`Cargo.lock` は変えない。
- 実行時の DLL は System32 の `mfplat.dll` と `mfreadwrite.dll`。必ず `dynlib.rs` で引き、`link!` で結ばない。
- 依存の向き: `types` → `dynlib`・`com`・`bindings*` → `reader/wma` → `reader/mod` → `stream` → `engine`。`reader` の本体は `stream` と `output` を使わない。テストは `stream` を使ってよい。
- 触る場所: `crates/flele/` と、`crates/tool-bindings/src/` の `main.rs`・`flele.wma.txt` と、`crates/log-capture-kit/tests/workspace_scan/mod.rs` の指示書の数だけ。

### Revalidation Triggers

- `Reader` の約束（終わりより後ろへのシークを断る、`read` の 0 は終わり）が変わったとき。
- `length: None` の扱い（`stream/block.rs`）が変わったとき。
- `flele-music-formats` が MF を使うと決めたとき。下の「シークの前に開き直す」決まりは、MF のほかの形式にも関わる。

## Architecture

### Existing Architecture Analysis

- 読み手は、音 1 つにつき 1 本のスレッドの中で作られ、そのスレッドで捨てられる（`stream/mod.rs` の `serve`）。
- 長さが分からない音声のシークの失敗は、`stream/` が「範囲の外」に変える。1 フレーム先まで読んで終わりを見分ける処理も `stream/` に在る。WMA は `length: None` を返すだけで、これらをそのまま使える。
- どの失敗も、`stream/` が記録を 1 行残して終わりの知らせにする。panic も捕まえる。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Stream[stream reader thread] --> ReaderOpen[reader open and detect]
    ReaderOpen --> Symphonia[symphonia reader]
    ReaderOpen --> Wma[wma reader]
    Wma --> Functions[MF functions]
    Functions --> Dynlib[dynlib]
    Dynlib --> Dlls[mfplat and mfreadwrite]
    Wma --> Com[com guard]
    Wma --> FileStream[file stream]
    Dlls --> FileStream
    Xaudio[xaudio output] --> Com
    Xaudio --> Dynlib
```

**主な決定**

| 決定 | 内容 | 理由 |
|---|---|---|
| ファイルの渡し方 | `open` が開いた `File` を、自作の `IStream` に載せて MF へ渡す | 書き込みで開くことを妨げず〔測〕、`OpenReader` の形も変わらない |
| シークの仕方 | シークのたびに `IMFSourceReader` を作り直し、最初の `ReadSample` より前に `SetCurrentPosition` を呼ぶ | 読んだ後の読み手で `SetCurrentPosition` を呼ぶと、次の `ReadSample` が返らなくなることがある〔測〕 |
| 途中で切れたファイルの渡し方 | データの塊の大きさの欄だけを、実際に在る分に直して MF に見せる | 元の大きさのまま見せると、ほかの WMA の読み手と並んだときに、切れた所よりずっと手前で `E_INVALIDARG` になることがある〔測〕 |
| 途中で切れた判定 | 最初のサンプルの時刻に、読めたフレームの数の時間を足し、ヘッダーの時間と比べる | 壊れたファイルでは、サンプルの時刻がでたらめになることがある〔測〕 |
| DLL の寿命 | 引けた DLL は手放さず、プロセスの終わりまで残す | MF は自分のスレッドを持ち、本当に外れた場合の安全を確かめられていない |
| `Reader` の `Send` | 条件を外す | COM のポインターは `Send` でない。外しても、テストを含めて警告なしに組み立てられる〔測〕 |

**シークで読み手を作り直す理由**: 1 本の読み手で「読む → `SetCurrentPosition` → 読む」をくり返すと、23〜1,615 回目に `ReadSample` が戻らなくなった。`MFCreateFile` で開いた場合も同じなので、自作の `IStream` のせいではない。止まったスレッドは、`mfreadwrite.dll` の中でデコーダーの知らせを待っていた。読み手のスレッドが止まると、その音は終わりの知らせも出せない。`Flush` を先に呼んでも止まった。作り直した直後に `SetCurrentPosition` を呼ぶ形では、12 本のスレッドの並走を含む約 2 万回で一度も止まらなかった。作り直しは、ふだん 2〜6 ミリ秒で済む。

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| デコード | Media Foundation（`IMFSourceReader`） | ASF の読み取りと WMA のデコード | Windows の部品。動的に引く |
| 束縛 | `windows-bindgen` 0.103・`windows-core` 0.101 | MF の型と定数 | 生成物は約 1,160 行〔測〕。`PROPVARIANT` を含む |
| 検体 | `ffmpeg` 9.1 | `wmav2` の検体を作る | 今の検体と同じ道具 |

## File Structure Plan

### 足すファイル

```
crates/flele/
├── src/
│   ├── bindings_wma.rs           # 生成物（MF の型と定数。関数は含めない）
│   ├── com.rs                    # ComGuard（output/xaudio/mod.rs から移す）
│   └── reader/wma/
│       ├── mod.rs                # MF の関数・起動と停止・WMA の読み手
│       ├── mod_tests.rs          # 検体を使うテストと、位置の計算のテスト
│       └── file_stream.rs        # File を載せた読み取り専用の IStream
└── tests/specimens/
    ├── tone.wma                  # 3 秒・22,050 Hz・2 チャンネル・wmav2（16,444 バイト）
    ├── two-audio.wma             # 音声 2 本・0.1 秒（2,662 バイト）
    └── video.wma                 # 映像つき・0.1 秒（1,819 バイト）
crates/tool-bindings/src/
└── flele.wma.txt                 # bindings_wma.rs の指示書
```

### Modified Files

- `crates/flele/Cargo.toml` — 機能 `wma = []` を足し、`default` に入れる。
- `crates/flele/src/lib.rs` — `mod com;` と、`#[cfg(feature = "wma")] mod bindings_wma;` を足す。
- `crates/flele/src/reader/mod.rs` — 見分けの 1 行、形式ごとの開き手、共用の範囲の検査を足す。`Reader` の `Send` を外す。
- `crates/flele/src/reader/symphonia.rs` — 範囲の定数と検査を `reader/mod.rs` の物に替える。
- `crates/flele/src/reader/mod_tests.rs` — WMA を「知らない形式」から外し、見分けの表と、切った機能の表に足す。`tone_levels` を受け取る。
- `crates/flele/src/reader/symphonia_specimen_tests.rs` — `tone_levels` を `mod_tests.rs` へ移す。
- `crates/flele/src/dynlib.rs` — 解放の失敗の記録の頭を `[output]` から `[dynlib]` に変える。
- `crates/flele/src/output/xaudio/mod.rs` — `ComGuard` を `com.rs` から使う。
- `crates/flele/src/output/xaudio/mod_tests.rs` — `ComGuard` の 3 つのテストはここに残す。テストが使う `CoInitializeEx` などは、移した後の `mod.rs` では使わなくなるので、テストの側で `use` する。
- `crates/flele/README.md` と `crates/flele/tests/specimens/README.md` — 「README」の節のとおりに直す。
- `crates/tool-bindings/src/main.rs` — `INSTRUCTIONS` に `"flele.wma"` を足す。
- `crates/log-capture-kit/tests/workspace_scan/mod.rs` — `GENERATED_BINDINGS_COUNT` を 1 増やす（今の `main` では 35 → 36）。指示書を 1 枚足すと、数を固定したテストが落ちるためである。

## System Flows

### シーク

```mermaid
flowchart TD
    Start[seek to target] --> Fast{Standard or Professional and header time known and target beyond 1 second}
    Fast -->|no| FromStart[reopen and read from the start]
    Fast -->|yes| Reopen[reopen and set position to 1 second before target]
    Reopen --> SetResult{result}
    SetResult -->|MF_E_INVALID_POSITION| Refuse[refuse as past the end]
    SetResult -->|other error| FromStart
    SetResult -->|ok| First{first block has a sure number at or before target}
    First -->|no| FromStart
    First -->|yes| Skip[drop frames before target]
    FromStart --> Skip
    Skip -->|target reached| Done[next read starts at target]
    Skip -->|file ended| Refuse
```

- 「手前の 1 秒」は `sample_rate` フレームである。`SetCurrentPosition` は指定より最大 0.74 秒後ろへ着くことがあるので、それより長く取る〔測〕。
- 着いた位置の番号は、次の「番号の決め方」で確かめる。確かでなければ先頭から読み直す。
- 終わりの後ろ 1 秒以内へのシークでは、最初のブロックが返らないことがある。この場合も先頭から読み直し、終わりに着いたら断る。
- `MF_E_INVALID_POSITION` は、手前の 1 秒を引いてもヘッダーの時間を超えるときに返る〔測〕。先頭から読まずに断れる。

### 番号の決め方

1. 開いたときの最初のサンプルの時刻を `origin` に持つ。Windows 製の検体では 0、ffmpeg 製では約 46 ミリ秒だった〔測〕。番号 0 はこのサンプルを指す。
2. 着いたブロックの時刻から、`(時刻 − origin) × 周波数 ÷ 10,000,000` を四捨五入して仮の番号を出す。途中の計算は `i128` で行う。
3. 仮の番号を、最も近い 512 の倍数に丸める。
4. 仮の番号と丸めた番号の差が `周波数 ÷ 1000 + 1` フレーム以内なら、確かな番号とする。時刻はミリ秒の刻みなので、正しく並んだブロックの差は 1 ミリ秒に収まる。
5. 先頭から読むときは、時刻を使わず 0 から数える。読み進める間も、時刻を使わずフレームの数を足す。最後のブロックの時刻が飛んでも、位置は変わらない。

指定した位置へは時刻 `origin + 番号 × 10,000,000 ÷ 周波数`（切り捨て）で移る。計算が `i64` に収まらない番号は、終わりより後ろとして断る。

## Requirements Traceability

| Requirement | Summary | Components | Flows / 確かめ方 |
|---|---|---|---|
| 1.1 | 同じ口で鳴らす | 読み手の選択・WmaReader | `ThreadSpawner` を通すテスト |
| 1.2 | 頭の並びで見分ける | 読み手の選択 | `heads_select_the_format` |
| 1.3 | ループ・フェードなどが同じ | WmaReader（`Reader` を実装するだけ） | 今の `stream/`・`engine/` のテスト |
| 1.4 | 流して読む | WmaReader・FileStream | デコード済みは 1 ブロックだけを持つ |
| 1.5 | 資源の解放 | Session・ComGuard | 別の音を開いたまま捨てるテスト |
| 1.6 | 範囲の検査 | `check_format` | 今の symphonia の範囲のテスト |
| 1.7 | 種類で断らない | WmaReader | 種類は、シークの仕方を選ぶためだけに見る |
| 2.1 | 番号 0 と末尾 | WmaReader | 番号の決め方 |
| 2.2 | 指定した番号ちょうど | WmaReader | シーク |
| 2.3 | ループのつなぎ目 | WmaReader・今の `BlockMaker` | シーク、つなぎ目のテスト |
| 2.4 | 長さは分からない | WmaReader（`length: None`） | 検体の情報のテスト |
| 2.5 | 終わり以降のシーク | WmaReader・今の `stream/` | シークの「断る」 |
| 2.6 | 終わり以降の始まり | WmaReader・今の `stream/` | 同上 |
| 2.7 | 全体のループ | 今の `BlockMaker` | つなぎ目のテスト |
| 2.8 | 区間の前に終わる | 今の `BlockMaker` | 今の `stream/` のテスト |
| 2.9 | タグは読まない | WmaReader（`loop_tags: None`）・今の `region.rs` | 検体の情報のテスト |
| 3.1 | 読めない中身 | WmaReader の開く処理 | Error Handling |
| 3.2 | 映像つき・音声 2 本 | `open_source` | `video.wma`・`two-audio.wma` |
| 3.3 | 機能が無いときの説明 | Functions | DLL の名前を替えるテスト |
| 3.4 | 起動して、ほかは鳴る | Functions（動的に引く） | `bindings_wma.rs` に `link!` が無いこと |
| 3.5 | 開けない | 今の `reader::open` | `missing_file_and_folder_fail_to_open` |
| 3.6 | 途中の誤り | WmaReader の `read` | Error Handling |
| 3.7 | 1 秒以上手前で終わる | WmaReader の `read` | 途中で切れた判定 |
| 3.8 | ファイルを妨げない | FileStream | 読んでいる間に書き込みで開くテスト |
| 3.9 | panic しない | 全部・今の `stream/` | Error Handling |
| 4.1 | 機能 `wma` と既定 | `Cargo.toml` | 4 つの形の組み立て |
| 4.2 | 切ると呼ばない | `#[cfg]` の表 | 4 つの形の組み立て |
| 4.3 | 切ったときの説明 | 読み手の選択 | `disabled_format_names_its_feature` |
| 4.4 | `wma` だけ | `wma = []` | `cargo tree` に symphonia が無いこと |
| 4.5 | 4 つの形 | — | 確かめる命令 |
| 4.6 | x64 と arm64 | — | 確かめる命令 |
| 4.7 | 外部クレートを足さない | — | `--locked` と `Cargo.lock` の差分 |
| 4.8 | 束縛を公開しない | 非公開のモジュール | `bindings-api-guard.ps1` |
| 5.1 | 検体と手順 | 検体 | 検体の README |
| 5.2 | 6 つの確かめ | `wma/mod_tests.rs` | Testing Strategy |
| 5.3 | 機能が無い扱い | `open_with` | DLL の名前を替えるテスト |
| 5.4 | 飛ばして成功 | テストの `missing_dll` | Testing Strategy |
| 5.5 | 読めなければ失敗 | テストの `missing_dll` | Testing Strategy |
| 5.6 | 切った形のテスト | `mod_tests.rs` | `disabled_format_names_its_feature` |
| 5.7 | 検体の大きさ | 検体 | 合計 117,153 バイト（README を除く） |
| 6.1〜6.6（6.1, 6.2, 6.3, 6.4, 6.5, 6.6） | README | README | 「README」の節 |

## Components and Interfaces

| Component | File | Intent | Req Coverage | Contracts |
|---|---|---|---|---|
| 読み手の選択 | `reader/mod.rs` | 頭の並びから開き手を選ぶ | 1.2, 1.6, 4.2, 4.3 | Service |
| WmaReader | `reader/wma/mod.rs` | `Reader` の実装 | 1.x, 2.x, 3.1, 3.2, 3.6, 3.7 | Service, State |
| Functions・Session | `reader/wma/mod.rs` | DLL の関数と、MF の起動・停止 | 1.5, 3.3, 3.4 | Service |
| FileStream | `reader/wma/file_stream.rs` | `File` を MF に読ませる | 1.4, 3.8 | Service |
| ComGuard | `com.rs` | スレッドの COM の出入り | 1.5 | State |

### 読み手の選択（`reader/mod.rs`）

```rust
type OpenReader = fn(File) -> Result<Box<dyn Reader>, OpenError>;

#[cfg(feature = "wma")]
const WMA: Option<OpenReader> = Some(wma::open);
#[cfg(not(feature = "wma"))]
const WMA: Option<OpenReader> = None;

/// 機能の名前と、入っていればその開き手。
fn detect(head: &[u8]) -> Option<(&'static str, Option<OpenReader>)>;

/// 5 つの機能のどれかが入っているときだけ組み込む。
fn check_format(sample_rate: u32, channels: usize) -> Result<(), OpenError>;

pub(crate) trait Reader { /* 今の 3 つのメソッドのまま */ }
```

- `detect` は、頭の 16 バイトが ASF の GUID（`30 26 B2 75 8E 66 CF 11 A6 D9 00 AA 00 62 CE 6C`）と一致すれば `("wma", WMA)` を返す。今の 4 形式は、機能が入っているときだけ `SYMPHONIA` を返す。
- `check_format` は、`symphonia.rs` の `SAMPLE_RATES`・`MAX_CHANNELS` と 2 つの検査を移した物である。文は変えない。

### WmaReader（`reader/wma/mod.rs`）

| Field | Detail |
|---|---|
| Intent | ASF の音声 1 本を `f32` のブロックで返す |
| Requirements | 1.1, 1.3, 1.4, 1.7, 2.1, 2.2, 2.3, 2.4, 2.5, 2.6, 2.9, 3.1, 3.2, 3.6, 3.7 |

```rust
pub(super) fn open(file: File) -> Result<Box<dyn Reader>, OpenError>;

/// `open` は `"mfplat.dll"` と `"mfreadwrite.dll"` を渡す。
fn open_with(file: File, platform: &str, read_write: &str) -> Result<WmaReader, OpenError>;

/// 読み手を作る。音声が 1 本で映像が無いことを確かめ、出力を `MFAudioFormat_Float` に決める。
fn open_source(functions: &Functions, file: &Arc<File>) -> Result<IMFSourceReader, OpenError>;

/// 読めた音声の終わりが、ヘッダーの時間より 1 秒以上手前か。
fn is_cut_off(header_time: Option<i64>, origin: i64, position: u64, sample_rate: u32) -> bool;

/// 着いたブロックの番号。確かでなければ `None`。
fn landed_frame(since_origin: i64, sample_rate: u32) -> Option<u64>;

struct WmaReader {
    source: IMFSourceReader,
    file: Arc<File>,
    functions: Functions,
    info: SourceInfo,
    /// 番号 0 のサンプルの時刻（100ns）。
    origin: i64,
    /// ヘッダーの時間（100ns）。無いか 0 なら `None`。
    header_time: Option<i64>,
    /// 手前へ移って番号を決めてよい種類か。
    fast_seek: bool,
    /// `chunk` の終わりのフレームの番号。
    position: u64,
    chunk: Vec<f32>,
    used: usize,
    ended: bool,
    _session: Session,
}
```

**開く処理**

1. DLL と関数を引き、COM に入り、`MFStartup(MF_VERSION, MFSTARTUP_LITE)` を呼ぶ。
2. `open_source` を呼ぶ。`GetNativeMediaType(番号, 0)` を、`MF_E_INVALIDSTREAMNUMBER` が返るまで 0 から順に呼び、音声と映像の本数を数える。音声が 1 本でないか、映像が在れば断る。ほかの種類のストリームは数えない。続けて、全部のストリームの選択を外してから音声だけを選ぶ。選んだまま読まないストリームのサンプルが、MF の中にたまるのを避けるためである〔推測〕。
3. 出力の周波数とチャンネルの数を読み、`check_format` に渡す。`MF_MT_AUDIO_CHANNEL_MASK` は、在って 0 でないときだけ `mask` に入れる。
4. `MF_PD_DURATION` をヘッダーの時間として読む。
5. 元の形式の subtype の `data1` が `0x160`・`0x161`（Standard）・`0x162`（Professional）で、ヘッダーの時間が在るときだけ、`fast_seek` を真にする。時間が 0 のファイルでは、手前へ移っても何も読めないことがある〔測〕。
6. 最初のサンプルを読み、`origin` と `chunk` に入れる。サンプルが無ければ `origin` を 0 とし、次の `read` に終わりの判定を任せる。

**`read`**

- `chunk` の残りを渡し、無くなれば次のサンプルを読む。バッファーのバイトを `f32` に写してから `Unlock` する。
- バッファーの長さがフレームの大きさ（4 バイト × チャンネルの数）で割り切れなければ、`ReadError` にする。端数を残すと、読み取りが終わらなくなるためである。
- サンプルも終わりの印も無い返事（`STREAMTICK` など）では、読み続ける。
- `MF_SOURCE_READERF_ERROR` と `MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED` は `ReadError` にする。
- 終わりの印が来たら、途中で切れたかどうかを判定する。

**途中で切れた判定**（3.7）

- 条件は「`header_time` が在り、`header_time − (origin + position の時間) ≥ 1 秒`」で、満たせば `ReadError` を返す。
- 途中で切れたファイルでは、MF は切れた所までの音声を返した後に、誤りでなく終わりの印を返す（FileStream が大きさを直して見せるため）。失敗にするのは上の判定である。余分の無音は付かないので、`position` は本当に読めた分になる。
- `origin` も足すのは、ヘッダーの時間が、音声の始まる前の時間を含むためである。足さないと、音声が 1 秒以上遅れて始まる正常なファイルを失敗にしてしまう〔測〕。
- 式は純粋な関数 `is_cut_off(header_time, origin, position, sample_rate)` に分け、数だけでテストする。

| 場面 | 結果 |
|---|---|
| 正常なファイル | ずれは最大約 45 ミリ秒なので、0 を返して終わる |
| 全体のループ | 切れた所に着いた時点で失敗にする。先頭へは戻らない |
| 切れた所より手前で終わる区間のループ | 終わりまで読まないので、鳴り続ける |
| 切れた所より後ろで終わる区間のループ | 失敗にする（2.8 と同じ） |
| 切れた所より後ろへのシークと始まり | 音声の終わりより後ろとして断る（2.5・2.6） |
| ヘッダーの時間が無いか 0 | 判定しない |
| ヘッダーだけのファイル | 時間が 1 秒以上なら失敗。1 秒より短ければ、何も鳴らさずに終わる |

**`seek`**

- 「シーク」の図のとおりに動く。`info.seekable` は常に真にする。先頭からの読み直しは、どのファイルでもできるためである。
- 先頭から読む場合も、`SetCurrentPosition(0)` でなく作り直しを使う。作り直すと、Voice を含めて、先頭から続けて読んだときと同じ値になる〔測〕。
- 失敗した後の位置は決めない。`BlockMaker` が、次のブロックの前に元の位置へ移し直す。

**Implementation Notes**

- 位置を渡す `PROPVARIANT` は、束縛の型に `VT_I8` を入れて作る。確保した物を持たないので、後片付けは要らない。
- 欄は宣言の順に捨てられる。`source` を先頭、`_session` を最後に置き、読み手 → `MFShutdown` → `CoUninitialize` の順を守る。
- 開く途中で失敗したときも同じ順にするため、`open_with` では `Session` を `source` より前の変数に置く。`Session` は、`MFStartup` が成功した後にだけ作る。
- `SetCurrentPosition` を最初の `ReadSample` より前に呼ぶ決まりは、コードの形からは理由が分からないので、コメントに書く。
- **所要**: 5 分の曲の途中へのシークは最大 12 ミリ秒だった〔測〕。先に作るブロックは約 400 ミリ秒分（`PREFETCH_BLOCKS`）なので、ループの戻りで音は途切れない。先頭からの読み直しは、30 秒の音の終わりまでで 90〜180 ミリ秒かかる〔測〕。長い Voice と Lossless では 400 ミリ秒を超える〔推測〕。

### Functions と Session（`reader/wma/mod.rs`）

```rust
#[derive(Clone, Copy)]
struct Functions {
    startup: unsafe extern "system" fn(u32, u32) -> HRESULT,
    shutdown: unsafe extern "system" fn() -> HRESULT,
    create_media_type: unsafe extern "system" fn(*mut Option<IMFMediaType>) -> HRESULT,
    create_byte_stream: unsafe extern "system" fn(*mut c_void, *mut Option<IUnknown>) -> HRESULT,
    create_source_reader:
        unsafe extern "system" fn(*mut c_void, *mut c_void, *mut Option<IMFSourceReader>) -> HRESULT,
}

impl Functions {
    fn load(platform: &str, read_write: &str) -> windows_core::Result<Self>;
}

/// 手放すと `MFShutdown` を呼び、その後で COM から出る。
struct Session { shutdown: unsafe extern "system" fn() -> HRESULT, _com: Option<Arc<ComGuard>> }
```

- 引く関数は、`mfplat.dll` の `MFStartup`・`MFShutdown`・`MFCreateMediaType`・`MFCreateMFByteStreamOnStream` と、`mfreadwrite.dll` の `MFCreateSourceReaderFromByteStream` の 5 つである。
- `load` は音を開くたびに呼ぶ。5 つとも引けたら、2 つの `Library` を `std::mem::forget` で残す。同じ DLL は 1 つしか読まれないので、くり返してもメモリは増えない。途中で失敗したときは、`Library` の `Drop` に任せる。
- `MFStartup` と `MFShutdown` は、音ごとに 1 回ずつ対にする。MF が回数を数えるので、1 つの音を捨てても、ほかの WMA の音は続く。

### FileStream（`reader/wma/file_stream.rs`）

```rust
#[implement(IStream)]
struct FileStream {
    file: Arc<File>,
    position: Mutex<u64>,
    /// 途中で切れたファイルでだけ、データの塊の大きさの欄の位置と、代わりに見せる中身。
    cut_size: Option<(u64, [u8; 8])>,
}

pub(super) fn file_stream(file: Arc<File>) -> IStream;

/// データの塊の大きさがファイルの終わりを越えるとき、その欄の位置と、実際に在る分の大きさ。
fn cut_size(file: &File) -> Option<(u64, [u8; 8])>;
```

- `ISequentialStream` と `IStream` の表は、`output/xaudio/xapo.rs` と同じく `#[interface]` で手書きする。束縛の生成（`--implement`）を使うと、生成物が約 5,900 行に増えるためである〔測〕。
- 中身を書くのは `Read`・`Seek`・`Stat` の 3 つで、ほかは `E_NOTIMPL` を返す。`Stat` を省くと開けない〔測〕。`Stat` は種類（`STGTY_STREAM`）と大きさだけを入れる。`STATSTG` は束縛から使う。
- **スレッド**: MF は、読み手のスレッドのほかに、自分のスレッドからも呼ぶ〔測〕。`#[implement]` は `Send` と `Sync` を求める。`File` は `Sync` で、位置は `Mutex` で守るので、`unsafe impl` は要らない。呼び出しが重なったことは、測った範囲では無かった。
- `Read` は `FileExt::seek_read` で、自分の位置から読む。作り直した読み手どうしが同じ `File` を持っても、位置は混ざらない。
- `Read` は、頼まれた分を読み切るか終わりに着くまで続ける。足りなければ `S_FALSE`、読めなければ `STG_E_READFAULT` を返す。前より手前（負の位置）への `Seek` は `STG_E_INVALIDFUNCTION` を返す。
- **途中で切れたファイル**: ストリームを作るときに、ヘッダーの塊の大きさ（16 バイト目から 8 バイト）と、その次に在るデータの塊の大きさ（塊の頭から 16 バイト目の 8 バイト）を読む。データの塊がファイルの終わりを越えるときだけ、`Read` はこの欄の 8 バイトを、実際に在る分の大きさに替えて返す。ほかのバイトと、`Seek`・`Stat` が返す大きさは変えない。
  - 替えないと、別の読み手が並んで読んでいるときに、開く処理や切れた所よりずっと手前の `ReadSample` が、`E_INVALIDARG`（`0x80070057`）を返すことがある〔測〕。
  - 欄が越えていないファイルでは、何も替えない。欄を読めないファイルも、そのまま渡す。
  - ヘッダーの数は、実際の大きさと比べるためだけに使う。でたらめに大きい数が書かれていても、読む量は実際の大きさを超えない。
  - 足りない分を 0 で埋めて元の大きさに見せる方法でも、誤りは出なくなる。ただし、でたらめに大きい数が書かれていると読み終わらない〔測〕。埋める量に上限が要るので、使わない。
- `Read` の `pcbRead` と `Seek` の `plibNewPosition` は、空のことがある。書く前に確かめる。
- COM の呼び出しの中で panic すると、プロセスが落ちる。`unwrap` を使わず、`Mutex` の毒も `PoisonError::into_inner` で外す。

### ComGuard（`com.rs`）

- `output/xaudio/mod.rs` の `ComGuard` を、動きを変えずに移す。記録の頭は `[output]` から `[com]` に変える。
- `Drop` の `// SAFETY:` は「このスレッドの COM の物を、持ち主が先に手放している」に書き直す。

### 機能ごとに組み込むもの

| 形 | `reader/symphonia.rs` | `reader/wma/`・`bindings_wma.rs` | `check_format` | `com.rs`・`dynlib.rs` |
|---|---|---|---|---|
| 既定 | 入る | 入る | 入る | 入る |
| 全部切る | — | — | — | 入る |
| `wma` だけ | — | 入る | 入る | 入る |
| `wma` だけ切る | 入る | — | 入る | 入る |

`#[cfg]` を付けるのは、`mod` の行・開き手の定数・`check_format`・範囲の定数・共用のテストの `tone_levels` だけにする。`com.rs` と `dynlib.rs` は XAudio2 の出力がいつも使う。

### 束縛（`flele.wma.txt`）

- 頭の 2 行は `--out crates/flele/src/bindings_wma.rs` と `--dead-code`。
- **メソッド**: `IMFSourceReader::{GetCurrentMediaType, GetNativeMediaType, GetPresentationAttribute, ReadSample, SetCurrentMediaType, SetCurrentPosition, SetStreamSelection}`、`IMFAttributes::{GetGUID, GetUINT32, SetGUID}`、`IMFSample::{ConvertToContiguousBuffer}`、`IMFMediaBuffer::{Lock, Unlock}`。
- **型**: `STATSTG` だけを書く。`IMFMediaType` と `PROPVARIANT` は、メソッドの引数として入る。`IMFMediaType` を名前だけで書くと、使わないメソッドが生成され、警告が出る〔測〕。
- **定数**: 上の節に出た `MF_*`・`MFAudioFormat_Float`・`MFMediaType_Audio`・`MFMediaType_Video`・`MFSTARTUP_LITE`・`STGTY_STREAM`・`STREAM_SEEK_*`・`VT_I8`・`VT_UI8`・`E_NOTIMPL`・`STG_E_*`。
- 関数は 1 つも書かない。生成物に `link!` が無いことを確かめる。

### README

`crates/flele/README.md`（英語）に書くこと:

- 形式の表に `WMA | wma` を足し、「All four」を 5 つに直し、「Not supported」から WMA を除く（6.1）。
- N エディションでは、Media Feature Pack を入れるまで WMA だけが失敗になる（6.2）。
- 位置 0 はデコードした最初のサンプルで、長さは分からない。ファイル全体のループでは、つなぎ目に末尾の余分が入る場合がある（6.3）。
- DRM つきのファイルは読まない。映像つきのファイルと、音声が 2 本以上のファイルも読まない（6.4）。
- 鳴ることを確かめた種類は Standard・Professional・Voice。Lossless は確かめていない（6.5）。
- Standard と Professional のほかでは、長い曲の後ろへ戻るループとシークで音が途切れる場合がある（6.6）。ヘッダーに時間の無いファイルと、音声が遅れて始まる Standard と Professional も同じである。
- License の節の「The file formats are read with symphonia」を、WMA は Windows の Media Foundation で読むことが分かる文に直す。

検体の README には、3 つの検体の行・作り直す命令・新しい上限（WMA は 1 つ 20 KB 未満、README を除いた合計は 120 KB＝120,000 バイト未満）を書く。

## Error Handling

| 起きたこと | 返すもの | 終わりの知らせ |
|---|---|---|
| ファイルが無い・開けない | 今の `OpenError::io` | 失敗（開けない） |
| DLL か関数が無い、`MFStartup` の失敗 | `OpenError::unsupported`＋機能が無い文 | 失敗（形式を読めない） |
| `MFCreateSourceReaderFromByteStream` が `MF_E_UNSUPPORTED_BYTESTREAM_TYPE`、`SetCurrentMediaType` が `MF_E_TOPO_CODEC_NOT_FOUND` | 同上 | 同上 |
| 開く処理のほかの失敗（壊れている・DRM つき・範囲の外・ストリームの数） | `OpenError::unsupported`＋理由 | 同上 |
| 機能 `wma` が切られている | 今の `the feature ... is disabled` | 同上 |
| `ReadSample` の誤り、途中で切れた | `ReadError` | 失敗（途中で読めなくなった） |
| 終わり以降へのシーク | `ReadError` | 音は続く。始まりの位置なら、失敗（渡された値が音声の外） |

- 機能が無い文は `Windows has no feature to read this WMA file (N editions need the Media Feature Pack)` に、`windows_core::Error` を続けた 1 つにする。
- N エディションで返る値は測っていない。上の 2 つの HRESULT は、名前からの判断である〔推測〕。ほかの値が返っても「形式を読めない」の失敗になり、違うのは説明の文だけである。
- 鳴らしている途中でファイルを読めなくなると、`ReadSample` は `0xC00D36BB` を返した〔測〕。これは 3.6 の失敗になる。
- 記録は、今の `stream/` が 1 行残す。`wma/` では記録しない。`MFShutdown` の失敗だけは、返す先が無いので `warn!` を 1 行残す。

## Testing Strategy

テストは `reader/wma/mod_tests.rs` に置く。どのテストも音を出さない。

**飛ばす条件**（5.4・5.5）: System32 に `mfplat.dll`・`mfreadwrite.dll`・`mfasfsrcsnk.dll`・`WMADMOD.DLL` のどれかが無いときだけ飛ばす。この 4 つは、検体を読んでいるプロセスに読み込まれていた〔測〕。読み手の誤りの文は条件に使わない。使うと、読み手の壊れを「機能が無い」と取り違えるためである。`println!` は成功したテストでは表示されないので、`writeln!(std::io::stderr(), …)` で書く。

### 検体を使うテスト

1. **音の中身**: `tone.wma` の情報（22,050 Hz・2 チャンネル・`length: None`・`loop_tags: None`・`seekable: true`）と、左 440 Hz・右 660 Hz の強さと位相を `tone_levels` で確かめる（1.1・2.1・2.4・2.9・5.2）。
2. **シーク**: 先頭から続けて読んだ値と、途中・先頭・最後のフレームへシークした後の値が一致する。`fast_seek` を偽にした読み手でも同じに確かめ、先頭からの読み直しも通す（2.2・5.2）。この検体では、値までビット単位で一致した〔測〕。
3. **終わり以降**: 終わりちょうど・1 フレーム後ろ・1 秒後ろ・`u64::MAX` へのシークを断る（2.5・5.2）。
4. **ループのつなぎ目**: `stream::ThreadSpawner` で `tone.wma` を区間つきのループで開き、ブロックをつなげた値が「区間の終わりまで＋区間の始まりから」と一致する。全体のループでも確かめる（2.3・2.7・5.2）。
5. **途中で切れたファイル**: `tone.wma` の前半分だけを書いたファイルが、読み終わりで `ReadError` になる。ヘッダーの時間を 0 に書き換えると、誤りなしで終わる。書き換えたファイルの途中へのシークも合う（3.7・5.2）。8 本のスレッドで前半分のファイルを同時に 10 回ずつ開いて読んでも、毎回同じ数のサンプルの後に同じ `ReadError` になる。
6. **断るファイル**: ヘッダーの途中で切ったファイル・GUID の後ろがでたらめなファイル・`two-audio.wma`・`video.wma` が「形式を読めない」になる（3.1・3.2・5.2）。ヘッダーの大きさとパケットの数をでたらめに大きくしたファイルは、実際に在る分まで読んで終わる。前半分だけなら `ReadError` になる。
7. **ファイルを妨げない**: 読んでいる間に、書き込みで開く・名前を付け替える・削除することができ、その後のシークと読み取りも続く（3.8）。
8. **ほかの音を続ける**: 読み手を 2 つ開き、片方を捨てた後も、もう片方が終わりまで読める（1.5）。

### 検体の要らないテスト

9. **機能が無い扱い**: `open_with` に無い DLL の名前を渡す。1 つ目だけ・2 つ目だけの両方で、`Unsupported` と機能が無い文を確かめる（3.3・5.3）。
10. **番号の決め方**: `landed_frame` が、±1 ミリ秒のずれを 512 の倍数に直し、離れた値では `None` を返す（2.2）。
11. **途中で切れた判定**: `is_cut_off` が、`origin` が 2 秒で最後まで読めた場合は偽、1 秒以上手前で終わった場合は真、時間が無い場合は偽を返す（3.7）。
12. **切れたファイルの大きさの欄**: `file_stream` が、データの塊がファイルの終わりを越えるときだけ欄を替える。1・7・50・100 バイトずつ読んで、欄をまたぐ読み方でも同じになることを見る（3.6・3.7）。
13. **見分けと切った機能**: `mod_tests.rs` の表に WMA を足す（1.2・4.3・5.6）。

### 確かめる命令

- 4 つの形: `cargo check -p flele --all-targets --locked` に、何も付けない・`--no-default-features`・`--no-default-features --features wma`・`--no-default-features --features wav,vorbis,flac,mp3` を付け、警告 0 で通る。`wma` だけの形では `cargo test -p flele --lib reader` も走らせ、`cargo tree` に symphonia が出ないことを見る。
- arm64: `cargo check -p flele --locked --target aarch64-pc-windows-msvc`。
- 束縛: `cargo run -p tool-bindings -- --check` と `tools/bindings-api-guard.ps1 -Package flele`。
- 指示書の数: `cargo test -p log-capture-kit --locked`。
- `Cargo.lock` に差分が無いこと。

## Risks

- **`ReadSample` が返らない**: 作り直してから移る形では起きなかったが、起きないと示す文書は無い。起きると、その音の読み手のスレッドが残る。ほかの音は続く。
- **512 の倍数**: 文書に無い性質である。1 ミリ秒の検査で外れを見つけるが、偶然に近くへ着いた誤りは見つけられない。
- **音声が遅れて始まるファイル**: 手前へ移っても指定より後ろに着きやすく、先頭からの読み直しが増える（2 秒遅れで 207 回のうち 74 回、5 秒遅れで 148 回〔測〕）。位置は正しいが、長い曲では音が途切れることがある。
- **途中で切れたファイルのシーク**: MF は、ヘッダーの時間とデータの大きさの割合から移る先を決める。切れたファイルでは大きさだけが小さくなるので、着く所が指定より手前になる（半分で切れた 5 分の曲で、75 秒を指定して 37 秒、150 秒を指定して 75 秒〔測〕）。位置は正しく決まるが、読み捨てる量が増え、長い曲ではループの戻りで音が途切れることがある。
- **切れたファイルの直し方**: 大きさの欄を直すと誤りが出なくなることは、測って分かった性質で、文書には無い。並べて読むテストで見張る。
- **時刻が飛ぶファイル**: 途中が壊れるなどして時刻に隙間が在ると、先頭から数えた番号と、手前へ移って決めた番号が隙間の分だけずれる。隙間が合わせて 1 秒以上なら、終わりで失敗になる。

## 規模

タスクは 4 つの見込みである。

1. 移し替え（`com.rs`・`check_format`・`Send`・`dynlib.rs`）と、束縛・機能・見分け。
2. FileStream と、WmaReader の開く処理・`read`・途中で切れた判定。検体もここで足す。
3. `seek` と、ループのつなぎ目のテスト。
4. README と、4 つの形・arm64・束縛の確かめ。

## 設計討議で決めたこと（2026-12-28 承認）

| 議題 | 決めたこと | 理由 |
|---|---|---|
| 触る場所 | `log-capture-kit` のテストの、指示書の数も直す | 直さないと全体テストが落ちる。既存の指示書に混ぜると、機能 `wma` を切ったときに束縛を外せない |
| 時刻に隙間の在るファイル | 受け入れる。シークの先が隙間の分だけずれることが在る | 毎回先頭から読むと、正常な長い曲のループまで途切れる |
| 読み取りの時間切れ | 作らない | 作り直す形では約 2 万回で一度も止まらなかった。作るには、全部の形式が使う `stream/` を変えることになる |
| WMA を読む機能が無い場合の見分けとテストの飛ばし方 | 「Error Handling」と「飛ばす条件」のとおり | 予想と違う値が返っても、違うのは説明の文だけである。読めないだけで飛ばすと、読み手の壊れを見逃す |
| 終わりを 1 秒以内だけ過ぎたシーク | 先頭から読み直して確かめる | ヘッダーの時間には誤差が在り、時間だけで断ると、終わり際の正しいシークも断るおそれがある |
| 断る検体 | `two-audio.wma` と `video.wma` を足す | 無いと、断る動きをテストで確かめられない |

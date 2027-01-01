# Design Document: flele-music-formats

## Overview

**Purpose**: `flele` に AAC・ALAC・AIFF の読み取りと、曲のタグを読む関数 `read_tags` を足す。

**Users**: iTunes や iPhone の曲を鳴らすゴーストの利用者と作者、`flele` を組み込む開発者、`meta.*` をつなぐ `sound-canon-tags`。areka はまだ `flele` を呼んでいないので、この spec だけでは areka の動きは変わらない。

**Impact**: 今の `SymphoniaReader` に形式ごとの分岐を足す。新しい読み手は作らない。公開の型と関数は足すだけで、今ある物は変えない。

印: **〔測〕** は Linux で試作を動かして確かめたこと、**〔読〕** は symphonia 0.6.1 のソースを読んだこと、**〔推測〕** は確かめていないこと。Windows で測ったのは、ffmpeg 9.1 の検体を symphonia で最後まで読むことだけである（`research.md` の 16 節）。ほかの測った条件は同じ文書の 15 節に書いた。

### Goals

- 足す形式を、今の 5 形式と同じ API・ループ・シークで鳴らす。
- 曲のタグ 8 項目を、音を鳴らさずに返す。
- symphonia 0.6.1 がそのまま読める範囲に収める。

### Non-Goals

- `requirements.md` の Out of scope に挙げた物。特に、MP4 の箱とタグの自前の解析、文字コードの推定、Opus、HE-AAC。
- 後で形式を足すための口や設定。

## Boundary Commitments

### This Spec Owns

- `crates/flele/` の、足す形式の見分け・開き方・位置・長さ・断り方。
- 公開の関数 `read_tags` と、型 `Tags`・`Artwork`・`OpenError`。
- 機能 `aac`・`alac`・`aiff`、検体、テスト、README、依存とライセンスの記録。

### Out of Boundary

- 今の 5 形式の再生の動き。例外は無い。`mp3` に symphonia の `id3v1` を足すが、再生の結果は変わらない〔測〕。
- `meta.*` の葉への接続と、画像のファイルへの書き出し（`sound-canon-tags`）。下の「着地の順」の場合だけ、接続をこの spec の最後のタスクにする。
- `engine/`・`output/`・`dsp/`。`stream/` のテストでないコードは、panic の理由を取り出す処理を共用の関数へ移すだけにする。

### Allowed Dependencies

- 外部クレートは symphonia 0.6.1 の一族だけ。増えるのは `symphonia-codec-aac`・`symphonia-codec-alac`・`symphonia-format-isomp4` の 3 つ（MPL-2.0）。
- 依存の向き: `types` → `reader` → `stream` → `engine` → `api`。`tags` は `types` と `reader` だけを使う。
- フォークと `[patch]` は使わない。

### Revalidation Triggers

- `Tags` の項目か意味が変わったとき（`sound-canon-tags`）。
- symphonia の版を上げたとき。シークの決まり・タグの順・トラックの種類は、0.6.1 の動きに合わせてある。
- 実物の iTunes か iPhone の曲が、下の「実物の曲で外れたら直す所」の前提に合わなかったとき。

## Architecture

### Existing Architecture Analysis

- `reader/mod.rs` の `open` が、頭の 16 バイトで形式を見分けて開き手を選ぶ。
- `reader/symphonia.rs` は、形式ごとの違いを `origin`（番号 0 の時刻）・`length`・`SeekRule` の 3 つで表す。足す形式もこの 3 つで表せる〔測〕。
- 読み手の panic は `stream/mod.rs` の `run` が受け止める。`read_tags` はその外に在るので、同じ受け止めが要る。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Stream[stream reader thread] --> Open[reader open]
    Caller[caller thread] --> Public[tags read_tags]
    Public --> ReaderTags[reader read_tags]
    Open --> Find[find_format]
    ReaderTags --> Find
    Find --> Symphonia[reader symphonia]
    Find --> Wma[reader wma]
    Symphonia --> Collect[reader tags collect]
```

| 決定 | 内容 | 理由 |
|---|---|---|
| 読み手 | `SymphoniaReader` を広げる | 差分が約 90 行で済む〔測〕 |
| `cfg` の並び | `Cargo.toml` の `"dep:symphonia"` を消し、`cfg(feature = "symphonia")` で見る | 任意の依存の名前が、そのまま機能の名前になる。7 か所の並びが短くなる〔測〕 |
| タグの検査 | `read_tags` は、先に `open` と同じ処理で開いてみる | 「鳴らせないファイルは誤り」という 1 つの決まりで 8.8 を満たす |
| 誤りの型 | `reader` の `OpenError` を公開する | 種類（`FailureKind`）と説明の文を、すでに持っている |
| 時間の単位 | 周波数と違う M4A は断る | 換算を持たずに、位置の誤りを防げる |

### Technology Stack

| Layer | Choice / Version | Role | Notes |
|---|---|---|---|
| デコード・タグ | symphonia 0.6.1 | AAC・ALAC・AIFF・MP4・ADTS・ID3 | 今ある依存の機能を足す |
| 検体 | ffmpeg 9.1 | 検体を作る | 今の検体と同じ道具。設計の試作は 6.1.1 |

## File Structure Plan

### 足すファイル

```
crates/flele/
├── src/
│   ├── tags.rs               # 公開の read_tags（panic の受け止め）
│   ├── tags_tests.rs         # read_tags のテスト
│   ├── stream/
│   │   └── music_tests.rs    # 足す形式のループ・シーク・壊れたファイルを、読み手のスレッドで確かめるテスト
│   └── reader/
│       ├── tags.rs           # symphonia のタグから Tags を作る
│       ├── tags_tests.rs     # 形式ごとのタグの値のテスト
│       └── symphonia_music_tests.rs # 足す形式のテストと、M4A の箱を書き換えるテストの道具
└── tests/specimens/          # 検体 20 個（「検体」の節）
```

### Modified Files

- `crates/flele/Cargo.toml` — 機能を足し、`"dep:symphonia"` を消す。
- `crates/flele/src/lib.rs` — `mod tags;` と、`Artwork`・`OpenError`・`Tags`・`read_tags` の `pub use`。
- `crates/flele/src/types.rs` — `Tags` と `Artwork`。
- `crates/flele/src/reader/mod.rs` — 見分け、`Format`、`read_tags`、`OpenError` の公開、`cfg` の置き換え、共用の `panic_reason`。
- `crates/flele/src/reader/symphonia.rs` — トラックの選び方、余分、長さ、`seek_rule`、`next_chunk` の終わりの判定、`read_tags`、先頭の `//!` の行。
- `crates/flele/src/stream/mod.rs` — panic の理由の取り出しを `reader::panic_reason` に替える。動きは同じ。
- `crates/flele/src/stream/stream_tests.rs` — `music_tests.rs` と共用する道具。
- `crates/flele/src/reader/mod_tests.rs` — 下の「期待値が変わる今のテスト」。
- `crates/flele/README.md`・`crates/flele/tests/specimens/README.md` — 「README」と「検体」の節。
- `deny.toml`・`about.toml` — 増える 3 クレートの MPL-2.0 の許可。
- `Cargo.lock`・`THIRD-PARTY-NOTICES.md` — 道具で作り直す。
- `.kiro/steering/tech.md` — symphonia の項に、3 クレートの名前（11 個 → 14 個）と承認の日付 2026-12-30、読む形式と機能を足す。同じ項の「同じ 11 個」と「4 つとも切ると」も直す。
- `.kiro/steering/structure.md` — flele の「機能」の行。

**期待値が変わる今のテスト**（どれも `reader/mod_tests.rs`）

- `unknown_heads_are_unsupported`: M4A と ADTS の頭を外す。
- `heads_select_the_format`: M4A（`aac, alac`）・ADTS（`aac`）・AIFF と AIFF-C（`aiff`）を足す。
- `disabled_format_names_its_feature`: 同じ 3 形式を足し、`cfg(not(all(…)))` に 3 つの機能を足す。

ほかの今のテストは、試作のまま全部通った（`reader`・`stream`・`types` の 69 件）〔測〕。WMA のテストは Linux では走らないので確かめていない。

## Requirements Traceability

| Requirement | Summary | Components | 確かめ方 |
|---|---|---|---|
| 1.1 | M4A の AAC-LC・ALAC | 形式の見分け・開く処理 | 検体のテスト |
| 1.2 | ADTS（ID3 つきも） | 形式の見分け | `tone.aac` と、ID3 を前に付けた物 |
| 1.3 | AIFF・AIFF-C | 形式の見分け | `pcm.aiff`・`mulaw.aifc`・`alaw.aifc` |
| 1.4 | 中身で見分ける | 形式の見分け | `heads_select_the_format` |
| 1.5 | `.m4r`・ボイスメモ | 拡張子を見ない | 1.4 と同じ。実物は 6.7 |
| 1.6 | ほかの形式と同じ働き | `Reader` を実装するだけ | 今の `stream`・`engine` のテスト |
| 1.7 | 流して読む | 今の `SymphoniaReader` | 塊 1 つだけを持つ |
| 1.8 | チャンネルと周波数 | `audio_track`・`check_format` | `six.m4a`・`six-alac.m4a`・`eight-alac.m4a` |
| 1.9 | N エディション | Media Foundation を呼ばない | コードのレビュー |
| 1.10 | タグつきを断らない | 今の `probe` | `tags.*` を鳴らすテスト |
| 2.1 | サンプルの番号 | 開く処理（時間の単位の検査） | 位相のテスト |
| 2.2 | `iTunSMPB` | `itunes_gap` | 合う値・合わない値 |
| 2.3 | 推測しない | 開く処理 | `tone.m4a` の位相 |
| 2.4 | 長さ | 開く処理 | `tone.aac`・`fragments.m4a` は `None` |
| 2.5 | ちょうどの位置 | `seek_rule` | 41 か所のシーク |
| 2.6 | ループのつなぎ目 | `seek_rule`・今の `BlockMaker` | つなぎ目のテスト |
| 2.7 | 終わり以降のシーク | 今の `BlockMaker` | `tone.aac` |
| 2.8 | 終わり以降の始まり | 今の `region.rs`・`serve` | `tone.aac`・`tone.m4a` |
| 2.9 | ループのタグ | 今の `region.rs`（`loop_tags: None`） | 検体の情報のテスト |
| 3.1 | 読めない中身 | `OpenError`・今の `run` | 断る検体 |
| 3.2 | DRM | `audio_track` の文 | `mp4a` を `drms` に替えたテスト |
| 3.3 | ほかのコーデック | `audio_track` | `opus.mp4` |
| 3.4 | 映像・音声なし・2 本 | `audio_track` | `video.mp4`・`two-audio.m4a`（受け入れる限界 1） |
| 3.5 | ほかのトラック | `audio_track` | `chapter-*.m4a` |
| 3.6 | HE-AAC | symphonia・開く処理の比較 | 設定のバイトを替えたテスト |
| 3.7 | チャンネルの超過 | `audio_track` | 1.8 と同じ |
| 3.8 | ほかの AIFF-C | symphonia | `ima4.aifc` |
| 3.9 | 今と同じに断る | 形式の見分け | `opus.ogg`・`unknown_heads_are_unsupported` |
| 3.10 | 開けない | 今の `OpenError::io` | `missing_file_and_folder_fail_to_open` |
| 3.11 | 途中の誤り | `next_chunk` | 切った ADTS・M4A・AIFF と、壊れたファイル |
| 3.12 | 落とさない | 今の `run` | 今の `stream` のテストと、壊れたファイル |
| 4.1 | 3 つの機能 | `Cargo.toml` | 組み立ての表 |
| 4.2 | 切ると組み込まない | `Cargo.toml` | `cargo tree` |
| 4.3 | 切った機能の名前 | 形式の見分け・`audio_track` | `disabled_format_names_its_feature` |
| 4.4 | 組み立ての形 | — | 確かめる命令 |
| 4.5 | x64 と arm64 | — | 確かめる命令 |
| 5.1 | `tech.md` | 記録 | 差分のレビュー |
| 5.2 | MPL-2.0 の許可 | `deny.toml`・`about.toml` | 5.3 と同じ |
| 5.3 | ライセンスの検査 | 記録 | 確かめる命令 |
| 5.4 | フォークしない | `Cargo.toml` | 差分のレビュー |
| 6.1 | 検体と手順 | 検体 | 検体の README |
| 6.2 | 形式ごとのテスト | `symphonia_music_tests.rs` | Testing Strategy |
| 6.3 | `iTunSMPB` の有無 | `symphonia_music_tests.rs` | Testing Strategy |
| 6.4 | 断る物と鳴らす物 | `symphonia_music_tests.rs` | Testing Strategy |
| 6.5 | 切った形のテスト | `mod_tests.rs` | 4.3 と同じ |
| 6.6 | 検体の大きさ | 検体 | 合計の見込み 約 223,100 バイト |
| 6.7 | 実物の曲 | 公開されている曲での確かめ | 「実物の曲での確かめ」 |
| 6.8 | タグのテスト | `reader/tags_tests.rs`・`tags_tests.rs` | Testing Strategy |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7 | README | README | 「README」の節 |
| 8.1 | パスだけで読む | `read_tags` | `Mixer` を作らないテスト |
| 8.2 | 全部の形式 | `reader::read_tags` | 形式ごとのテスト |
| 8.3 | 「無い」 | `Tags::default`・`clean` | `pcm.wav`・`tone.wma`・`tone.aac` |
| 8.4 | `; ` でつなぐ | `clean` | 複数の値のテスト |
| 8.5 | 年と曲番号 | `year`・`TrackNumber` | `tags.*` と、直せない値 |
| 8.6 | 表紙 | `fill` | 2 枚の画像のテスト |
| 8.7 | 文字化け | `clean` | Shift_JIS の ID3v1 と ID3v2 |
| 8.8 | 誤り | `find_format`・`open` | 無いファイル・切った機能・DRM |
| 8.9 | 壊れたタグ | symphonia・`catch_unwind` | 長さを壊した枠 |
| 8.10 | 呼んだスレッドで閉じる | `read_tags` | 読んだ後に、共有を許さない開き方で開き直すテスト |

## Components and Interfaces

| Component | File | Intent | Req Coverage | Contracts |
|---|---|---|---|---|
| 形式の見分け | `reader/mod.rs` | 頭から形式を選ぶ | 1.2〜1.5, 3.9, 4.3 | Service |
| 開く処理 | `reader/symphonia.rs` | トラック・余分・長さ・シーク | 1.x, 2.x, 3.x | Service |
| タグの取り出し | `reader/tags.rs` | symphonia のタグを `Tags` にする | 8.2〜8.7 | Service |
| 公開の口 | `tags.rs`・`types.rs` | `read_tags` と型 | 8.1, 8.8〜8.10 | Service |

### 機能（`Cargo.toml`）

```toml
default = ["wav", "vorbis", "flac", "mp3", "wma", "aac", "alac", "aiff"]
wav = ["symphonia/wav", "symphonia/pcm", "symphonia/adpcm"]
vorbis = ["symphonia/ogg", "symphonia/vorbis"]
flac = ["symphonia/flac"]
mp3 = ["symphonia/mp3", "symphonia/id3v1", "symphonia/id3v2"]
aac = ["symphonia/aac", "symphonia/isomp4", "symphonia/id3v2"]
alac = ["symphonia/alac", "symphonia/isomp4"]
aiff = ["symphonia/aiff", "symphonia/pcm", "symphonia/id3v2"]
```

- `cfg(any(4 つの形式))` は `cfg(feature = "symphonia")` に、WMA を含む 5 つの並びは `cfg(any(feature = "symphonia", feature = "wma"))` に替える。`mod_tests.rs` の並びも替える。
- `symphonia` という名前の機能が、使い手から見えるようになる。単独で入れても、読める形式は増えない。

### 形式の見分け（`reader/mod.rs`）

```rust
/// 形式ごとの入り口。どちらも、頭まで戻したファイルを受け取る。
#[derive(Clone, Copy)]
struct Format {
    open: fn(File) -> Result<Box<dyn Reader>, OpenError>,
    read_tags: fn(File) -> Result<Tags, OpenError>,
}

const SYMPHONIA: Option<Format>;
const WMA: Option<Format>;

pub(crate) fn open(path: &Path) -> Result<Box<dyn Reader>, OpenError>;
pub(crate) fn read_tags(path: &Path) -> Result<Tags, OpenError>;
/// `open` と `read_tags` の共通の前半。
fn find_format(path: &Path) -> Result<(File, Format), OpenError>;
fn detect(head: &[u8]) -> Option<(&'static str, Option<Format>)>;
/// 先頭の ID3v2 のタグが終わる位置。
fn id3v2_end(head: &[u8]) -> Option<u64>;
```

`detect` に足す行は次の 3 つである。

| 頭の並び | 機能の名前 | 入っている条件 |
|---|---|---|
| 4〜7 バイト目が `ftyp` | `aac, alac` | `aac` か `alac` |
| `FF` と、`& F6` が `F0` のバイト | `aac` | `aac` |
| `FORM` と、8〜11 バイト目の `AIFF`・`AIFC` | `aiff` | `aiff` |

- **ID3 が前に在る ADTS**: 頭が `ID3` なら、ヘッダーに書かれた長さだけ飛ばして 16 バイトを読む。そこが ADTS の頭なら、それを `detect` に渡す。違えば今と同じに `mp3` とする。タグの中身は読まない。
- M4A の中身の AAC と ALAC は `detect` では分からない。両方を切った形では、文に「the feature `aac, alac` is disabled」と出る。片方だけを切った形では、`audio_track` がその名前を出す〔測〕。

### 開く処理（`reader/symphonia.rs`）

```rust
/// 鳴らす音声のトラック。
fn audio_track(format: &dyn FormatReader) -> Result<(&Track, &AudioCodecParameters), OpenError>;
/// `iTunSMPB` の、前の余分と、余分を除いた長さ。ファイルの長さと合うときだけ返す。
fn itunes_gap(value: &str, end: u64) -> Option<(i64, u64)>;
/// 曲のタグ。鳴らせない形式は断る。
pub(super) fn read_tags(file: File) -> Result<Tags, OpenError>;
```

**トラックの選び方**（`audio_track`）

1. MP4 でないファイルは、今と同じにトラックが 2 本以上なら断る。
2. symphonia が映像と渡すトラックが在れば断る。音声と渡すトラックが 2 本以上でも断る。字幕か、種類の無いトラックは数えない。
3. 音声が無ければ「no readable audio track (the file may be protected by DRM)」で断る。DRM つきの音声は、symphonia では種類の無いトラックになる〔測〕。
4. MP4 で AAC と ALAC のどちらでもなければ断る。
5. 機能が切られていれば、その名前を文に書いて断る。
6. AAC の 3 チャンネル以上と、ALAC の 7 チャンネル以上を断る。

AIFF の 1〜8 チャンネルと周波数は、今の `check_format` が見る。

**番号 0 と長さ**

| 形式 | `origin` | `length` |
|---|---|---|
| ADTS | 0 | `None`。symphonia の値は見積もりである |
| M4A（`iTunSMPB` が合う） | 前の余分 | `iTunSMPB` の長さ |
| M4A（無いか合わない） | 0 | symphonia の値。最後の枠のうち、この長さを超えた分は鳴らさない |
| 断片に分けた M4A | 0 | `None` |
| AIFF | 0 | symphonia の値 |

- **時間の単位**: symphonia は、M4A の時間の単位がヘッダーの周波数と同じときだけ `num_frames` を渡す〔読〕。下の「65,535 Hz を超える AAC」でも働くように、決めた周波数とトラックの時間の単位を比べ、違えば「the time scale is not the sample rate」で断る。長さはトラックの長さから取る。
- **断片**: `media_info().duration` が 0 なら断片とみなす。`mvhd` に長さが在っても、トラックの長さが 0 なら `None` にする。索引（`sidx`）の在る物でも 0 だった〔測〕。
- **`iTunSMPB`**: 生のタグ `com.apple.iTunes:iTunSMPB` を空白で区切り、2〜4 番目を 16 進数で読む。順に、前の余分・後ろの余分・元の長さである。公開されている iTunes の例は `00000840 000001CA 00000000003F31F6` で、3 つの和は 1,024 の倍数になる（出どころは `research.md`）。
- **合う条件**: 元の長さが 0 でなく、`前の余分 + 元の長さ ≤ ファイルの長さ ≤ 前の余分 + 元の長さ + 後ろの余分`。ffmpeg 6.1.1 は最後の枠の長さを縮めて書き、9.1 は縮めない。どちらでも使えるように、等しいことは求めない。合わなければ、書かれていない扱いにする。余分が残るだけで、曲は鳴る。

**HE-AAC**: ヘッダーに SBR と書かれた物は、symphonia がデコーダーを作るときに断る。AAC-LC の後ろに書き足した形は断られないので、M4A では、作ったデコーダーの周波数がトラックの周波数より低ければ HE-AAC として断る。無いと、鳴り始めてから「途中で読めなくなった」になる。

**65,535 Hz を超える AAC**: M4A のヘッダーの周波数の欄は 16 ビットで、88,200 Hz と 96,000 Hz が入らない。ffmpeg 9.1 は半分の値を書く〔測〕。デコーダーの周波数が 65,535 Hz を超えるときは、ヘッダーでなくデコーダーの周波数を使う（要件 1.8）。このとき symphonia は `num_frames` を渡さないので、時間の単位の検査と長さは、決めた周波数とトラックの時間の単位・長さから出す。デコーダーの周波数がヘッダーより高く、65,535 Hz 以下なら、食い違いとして断る。

**切れた ADTS**（`next_chunk`）: 今のコードは、長さが分からない音声の `UnexpectedEof` を正常な終わりとみなす。ADTS は長さがいつも `None` なので、このままではフレームの途中で切れた物も正常に終わり、3.11 を満たさない。ADTS をこの扱いから外し、「途中で読めなくなった」にする〔測〕。切れていないファイルと今のテストの結果は変わらない〔測〕。

**シーク**（`seek_rule` に足す行）

| 形式 | `lead` と `warm_up` | `reopen` | 理由 |
|---|---|---|---|
| ADTS | 1,024 | しない | AAC は前の枠と重ねて音を作る |
| M4A | 1,024 | する | 終わりまで読んだ後のシークの次の読み取りが、必ず誤りになる〔測〕 |
| M4A（トラックが 2 本以上） | `lead` は `i64::MAX`、`warm_up` は 1,024 | する | 章のトラックが音声より短いと、その終わりより後ろへの symphonia のシークが失敗する。開き直した先頭から読み飛ばせば（symphonia のシークは呼ばない。中身の無いトラックが在ると、先頭へのシークも断るため）、41 か所のシークと区間のループが全部成功する〔測〕。1 時間の曲の終わり近くで約 21 ミリ秒〔測〕 |
| AIFF | 0 | しない | 今の既定の行のまま |

### タグの取り出し（`reader/tags.rs`）

```rust
pub(super) fn collect(metadata: Metadata<'_>) -> Tags;
```

- **順**: symphonia は、末尾の ID3v1 を先に、頭の側のタグを後に渡す〔測〕。項目ごとに、後の物を優先する。ID3v2 に無い項目は ID3v1 の値になる。`mp3` を入れた形では、ADTS・M4A・AIFF の末尾の ID3v1 も読まれる〔測〕。
- **文字列**: symphonia の標準の名前（`TrackTitle`・`Artist`・`AlbumArtist`・`Album`・`Genre`）で拾う。前後の空白を除き、空の値は捨てる。
- **複数の値**: 歌手・アルバムの歌手・ジャンルは全部を `; ` でつなぎ、題名とアルバムは最初の値だけを使う。ID3v2.4 で値が複数在る枠には標準の名前が付かない〔測〕。そのときだけ、枠の名前（`TPE1` など）で拾う。
- **文字化け**: つないだ値に U+FFFD か U+0080〜U+009F が在れば、その値を捨てる。捨てた項目は、その塊に無い物として扱う。ほかの塊に化けていない値が在れば、それを返す（ID3v2 が化けて ID3v1 が正しい場合と、AIFF の `NAME` が化けて ID3 が正しい場合。後の場合は `tags.aiff` で起きる〔測〕）。
- **年**: 録音か発売の、年または日付の先頭 4 桁。1000〜9999 でなければ捨てる。ID3v2.4 の発売の日付（`TDRL`）は `ReleaseTime` として渡されるので、これも見る〔測〕。ID3v2.2 と 2.3 の月日の枠（`TDAT`・`TDA`。`3112` など）と、自由な文の録音日の枠（`TRDA`・`TRD`〔読〕）は録音の日付として渡されるので、枠の名前で除く〔測〕。1 つの塊に録音と発売の両方が在れば、ファイルの順で先の使える値を取る。
- **曲番号**: `TrackNumber` を使う。`3/12` は symphonia が 3 に直して渡す〔測〕。番号の無い ID3v1 は 0 と渡される〔測〕ので、0 は「無い」にする。
- **画像**: `FrontCover` の物、無ければ最初の 1 枚。どの塊に在っても表紙を優先し、同じ条件なら後の塊、1 つの塊の中では先の物を選ぶ。中身が空の画像と、種類が `-->` の画像（中身が URL）は「無い」とする。

`reader/symphonia.rs` の `read_tags` は、`open` で開けることを確かめてから、もう一度 `probe` してタグを集める。WAV は、末尾に ID3v1 が在ると symphonia が渡すことが在る〔測〕ので、`Tags::default()` を返して 8.3 の「いつも無い」に合わせる。WMA も `Tags::default()` を返す。WMA は頭の並びだけで決め、Media Foundation を呼ばない。

**大きさ**: symphonia 0.6.1 には上限の設定（`MetadataOptions`）が在るが、どの読み手も使っていない〔読〕。上限は掛けず、画像はファイルに在る大きさのままメモリーに載る。再生のときも、今の形式と同じく載る。

### 公開の口（`tags.rs`・`types.rs`）

```rust
/// 曲のタグを、音を鳴らさずに読む。呼んだスレッドで読み終える。
pub fn read_tags(path: impl AsRef<Path>) -> Result<Tags, OpenError>;

#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album_artist: Option<String>,
    pub album: Option<String>,
    pub genre: Option<String>,
    pub year: Option<u16>,
    pub track: Option<u64>,
    pub artwork: Option<Artwork>,
}

#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Artwork {
    /// 画像の種類（`image/jpeg` など）。ファイルから分からなければ `None`。
    pub media_type: Option<String>,
    pub data: Vec<u8>,
}

#[non_exhaustive]
#[derive(Debug, thiserror::Error)]
#[error("{message}")]
pub struct OpenError {
    pub kind: FailureKind,
    pub message: String,
}
```

- `read_tags` は `reader::read_tags` を `catch_unwind` で包む。panic は `FailureKind::Read` の誤りにし、`tracing::error!` を 1 行残す。`run` と同じ扱いである。
- ほかの誤りは返すだけで、記録は呼び手に任せる。
- どの機能を切っても、関数と型は在る。切った形式は、機能の名前を書いた誤りになる。
- 再生とは別にファイルを開くので、鳴っている音に影響しない。

### `sound-canon-tags` との約束

| 葉 | 使う値 |
|---|---|
| `meta.title`・`meta.artist`・`meta.albumartist`・`meta.album`・`meta.genre` | 同じ項目の文字列をそのまま |
| `meta.year`・`meta.track` | 整数を 10 進の文字列にする |
| `meta.artwork` | `Artwork` をファイルに書き、そのパス。書く場所・拡張子・消す時機は `sound-canon-tags` が決める |

- `None` と `Err` は、どちらも「プロパティが無い」にする。
- `read_tags` はファイルを読み終えるまで戻らない。プロパティを答える処理から直に呼ばず、音を開いたときに別のスレッドで読んで、結果を持っておく。
- `path` には、`PlayRequest` と同じ、解決した後のパスを渡す。

**着地の順**: この spec を先に着地させ、`sound-canon-tags` がつなぐ。`sound-canon-tags` が先に着地したときは、この spec の最後のタスクで、上の表のとおりにつなぐ。

## Error Handling

| 場面 | 種類 | 文の要点 |
|---|---|---|
| DRM・音声なし | `Unsupported` | 読める音声が無い。DRM の場合が在る |
| 映像・2 本の音声・ほかのコーデック・HE-AAC・チャンネルの超過・時間の単位 | `Unsupported` | それぞれの理由 |
| 切った機能 | `Unsupported` | 機能の名前 |
| 切れた AIFF・`moov` が後ろの切れた M4A | `Unsupported` | symphonia の文 |
| `moov` が前の切れた M4A | `Read` | 最初の読み取りで誤りになり、在る分も鳴らない〔測〕 |
| ファイルが無い | `Open` | 今と同じ |
| panic | `Read` | panic の理由 |

再生での知らせと記録は、今の `run` のままである。

### 受け入れる限界

1. **symphonia が映像と渡さない画像のトラックは、断らずに読み飛ばす**。映像のコーデックが `mp4v`・`avc1` などなら断れるが、`jpeg` だと種類の無いトラックになり、章の文字や DRM と区別できない〔測〕。曲は鳴る。同じ理由で、AAC のほかに DRM つきの音声を持つファイルも鳴る。
2. **最初の断片を `moov` に持つ MP4 は、その断片だけを鳴らして正常に終わる**〔測〕。ffmpeg で `frag_keyframe` だけを指定すると作れる。断片に分けた M4A が途中で切れた物も、在る所まで鳴らして正常に終わる〔測〕。symphonia の公開の値からは見分けられない。
3. **半角カナだけの Shift_JIS や、EUC-JP の ID3 のタグは、化けたまま返ることが在る**。基準 7 の文字を含まないためである（半角カナは〔測〕、EUC-JP は〔推測〕）。
4. **ID3v2.4 の 1 つの枠にジャンルが複数在ると、番号は名前に直らない**（`Rock` と `17` なら `Rock; 17`）。symphonia が番号を直すのは、値が 1 つのときだけである〔読〕。同じ値が 2 つ在れば、2 つともつなぐ。
5. **FLAC と Ogg Vorbis は、タグの長さが壊れていると、壊れた所より前の項目も返らない**。FLAC は開けずに誤りになり、再生もできない〔測〕。Ogg Vorbis は 8 項目とも「無い」になる〔測〕。要件 8.9 の「読めた項目」は、symphonia が渡した項目を指す。
6. ほかの限界（印の無い HE-AAC、フレームの切れ目か次のフレームの頭の 7 バイトの途中で切れた ADTS、`iTunSMPB` の無い余分）は、`requirements.md` のとおりである。

## 実物の曲で外れたら直す所

iTunes の AAC と ALAC、iPhone の録音の 3 曲で試し、外れた前提は無かった。コードは直していない（`research.md` 21 節）。ほかの曲で外れたときは、外れた前提ごとに、直す所は 1 か所である。どれも `reader/symphonia.rs` に在る。

| 外れた前提 | 曲に出る症状 | 直す所 |
|---|---|---|
| `iTunSMPB` の 3 つの値が、ファイルの長さと合う | 先頭に無音が残る・ループのつなぎ目が空く | `itunes_gap` の `fits` の条件 |
| `iTunSMPB` のキーと欄の順 | 同じ | `open` のキーの文字列と、`itunes_gap` の `skip(1)` |
| `iTunSMPB` が在る（iPhone の録音や新しいアプリには無いかもしれない） | 同じ | コードでは直さない。README のとおり。編集リストを読むかは、要望が出てから決める |
| 時間の単位が周波数と同じ | 「the time scale is not the sample rate」で鳴らない。普通の iTunes の曲で出たら、断ったままにせず、換算を足す案を添えて開発者へ報告する | `open` の MP4 の分岐の検査と、`frame_at`・`seek` の時刻の換算 |
| 音声のほかは、字幕か種類の無いトラックだけ | 「a video track」「more than one audio track」で鳴らない | `audio_track` の `match` |
| デコーダーの周波数がトラックと同じか、65,535 Hz を超える | 普通の AAC-LC が「HE-AAC」か周波数の食い違いで断られる | `mp4_aac_rate` の比較 |

## 検体

今の 117,153 バイトに、次の 20 個（約 105,900 バイト）を足す。合計の見込みは約 223,100 バイトで、上限は 240,000 バイトである。大きさは、ffmpeg 9.1 の Windows の full 版で試作した値である。`tags.ogg` だけは、画像の無い形の 4,734 に、画像の分の約 200 を足した見込みである。`tone.m4a` の長さは 46,080 フレームになる（6.1.1 では 45,124）。

| ファイル | バイト | 中身 |
|---|---|---|
| `tone.m4a` | 10,259 | 基準の音・44,100 Hz・AAC 64 kbps・題名 `tone` |
| `tone.aac` | 9,604 | `tone.m4a` を ADTS に入れ替え |
| `alac.m4a` | 9,295 | 基準の音 0.25 秒・8,000 Hz・ALAC |
| `pcm.aiff` | 8,054 | 同じ 0.25 秒・16 ビット |
| `mulaw.aifc`・`alaw.aifc` | 1,672 ずつ | 0.1 秒・8,000 Hz |
| `ima4.aifc` | 956 | 0.1 秒・断る圧縮 |
| `fragments.m4a` | 6,114 | 0.5 秒・AAC・`empty_moov` の断片 |
| `chapter-full.m4a`・`chapter-short.m4a` | 6,340 ずつ | 0.5 秒・AAC・章が 0.5 秒と 0.1 秒 |
| `video.mp4` | 3,770 | 0.1 秒・AAC と MPEG-4 の映像 |
| `two-audio.m4a` | 6,047 | 0.1 秒・AAC 2 本 |
| `opus.mp4` | 1,304 | 0.1 秒・Opus |
| `six.m4a` | 6,369 | 0.1 秒・AAC 5.1 |
| `six-alac.m4a`・`eight-alac.m4a` | 6,031・7,801 | 0.05 秒・ALAC 5.1 と 7.1 |
| `tags.m4a`・`tags.flac`・`tags.ogg`・`tags.aiff` | 3,444・2,486・約 4,940・3,416 | 0.1 秒・曲のタグ 7 項目。AIFF のほかは画像つき |

- 作り方は、検体の README に ffmpeg の命令で書く。Ogg の画像は `METADATA_BLOCK_PICTURE` に Base64 の値を渡す。使った命令は `research.md` の 15 節に在る。
- 次の物はファイルにせず、テストの中で作る: `iTunSMPB`（`ilst` に箱を足す。`moov` が後ろに在るので、音声の位置は変わらない）、DRM（`mp4a` を `drms` に替える）、HE-AAC の 2 つの書き方（設定の `12 10 56 E5 00` を同じ長さで替える）、時間の単位、切れたファイル、ID3v1 と ID3v2 のタグ。

## Testing Strategy

### `reader/symphonia_music_tests.rs`

- **音の中身**: 足す形式ごとに、周波数・チャンネルの数・長さと、`tone_levels` で左右の音を確かめる。`iTunSMPB` の無い AAC は、1,024 フレームを飛ばすと位相が 0 になる。飛ばさないとずれることも確かめる（2.3）。
- **`iTunSMPB`**: 合う値（前 1,024・後ろ 956・長さ 44,100）を付けた `tone.m4a` で、長さが 44,100、番号 0 の位相が 0 になる。後ろの余分が 0 の値は、9.1 の検体の長さ（46,080）と合わない。そこで `itunes_gap` に長さ 45,124 を直接渡して、使うことを確かめる。大きすぎる値・小さすぎる値・16 進数でない値では、`tone.m4a` と同じになる（2.2・6.3）。
- **シーク**: 41 か所へ移り、続けて読んだときと比べる。ALAC と AIFF は値の一致、AAC は差 0.01 以内と正弦波の位相で見る。M4A は、終わりまで読んだ後にも行う（2.5）。`chapter-full.m4a` と `chapter-short.m4a` でも同じ 41 か所を見る（3.5）。
- **断る物と鳴らす物**: `requirements.md` 3 の基準 2〜8 を、上の検体で 1 つずつ。種類と、文に入る語を見る。
- **切れたファイル**: M4A の 2 通りと AIFF。ADTS は、フレームの途中で切れた物が「途中で読めなくなった」になり、切れ目で切れた物が正常に終わる（3.11・7.5）。
- **壊れたファイル**: 頭の並びは正しいまま、AAC（ADTS と M4A）と ALAC は音声のバイトを、AIFF は塊の頭を壊す。音声のバイトを壊しても誤りにならない形式には、箱か枠の頭を壊した物も足し、形式ごとに誤りになる例を 1 つは持つ。どれも落ちず、止まらない。誤りになるか最後まで読めるかは、測って期待値にする（3.11・3.12・6.2）。
- **組み合わせ**: `ThreadSpawner` を通し、M4A・ADTS・AIFF・章つきの 2 つのループのつなぎ目（`chapter-short.m4a` は、章の終わりより後ろの区間）と、終わりより後ろの始まりを確かめる（2.6〜2.8）。

### `reader/tags_tests.rs`

- `tags.*` の 7 項目と画像。MP3 と ADTS は、テストの中で ID3v2.4 を前に付ける。ID3v1 だけの MP3 も見る。
- AIFF の表紙の画像は、`ID3 ` の塊をテストの中で足して確かめる。試作では試していない。
- 番号の無い ID3v1 の曲番号は `None`。
- 複数の値（FLAC の 2 行・ID3v2.4 の 1 枠・M4A の 2 値）、ID3v2 と ID3v1 の両方が在る MP3、表紙でない画像が先に在る物。
- Shift_JIS の ID3v1 と ID3v2 で、化けた項目だけが `None` になる。
- `pcm.wav`・`tone.wma`・`tone.aac` は全部 `None`。`tone.wma` は Media Foundation が無くても通る。
- タグの途中で切れたファイルは `Err`。長さを壊した枠では、その前の項目が読める。

### `tags_tests.rs`

- 公開の `read_tags` を、`Mixer` を作らずに呼ぶ。読んだ後に、共有を許さない開き方（`share_mode(0)`）でファイルを開き直せて、消せる。Windows では開いたままでも消せる見込みなので、消せるだけでは閉じたと分からない〔推測〕。
- 無いファイル・DRM・切った機能は `Err`。

### 確かめる命令

- `cargo test -p flele` と、`--no-default-features --features` に `aac`・`alac`・`aiff` を 1 つずつ渡した形、全部切った形。
- `cargo check -p flele --all-targets --target aarch64-pc-windows-msvc`。
- `cargo tree -p flele -e normal` で、切った機能のクレートが無いこと。
- `cargo deny check` と `cargo about generate --workspace about.hbs -o THIRD-PARTY-NOTICES.md`。道具は開発者の PC に在る（cargo-deny 0.22.3・cargo-about 0.9.3）。まだ走らせていない。

## README

`crates/flele/README.md`（英語）を次のとおり直す。

- **Formats の表**: 「AAC (AAC-LC, in M4A/MP4 or ADTS files)」`aac`、「Apple Lossless (ALAC, in M4A/MP4 files)」`alac`、「AIFF and AIFF-C (PCM, μ-law, A-law)」`aiff`。「All five features」を「All eight」に直す（7.1）。
- **読まない物**: 今の「Not supported」の行から AAC を消し、7.2 の物を足す。章の画像は、種類によっては読み飛ばして鳴ることも書く。
- **M4A と AAC の節を足す**: 7.3・7.4・7.5 の内容と、受け入れる限界の 2。
- **Tags の節を足す**: `read_tags` の短い例、読める項目の表、読めない場合（WMA・WAV・Shift_JIS の ID3）、`mp3` を入れた形だけが末尾の ID3v1 を読むこと、呼んだスレッドが待つこと（7.6）。
- **Loops の段落**: `Looping::FromTags` でタグを読まない形式に、WMA と並べて AAC・ALAC・AIFF を足す。ファイルの全体をループすることも書く（2.9）。
- **License**: symphonia で読む形式に 3 つを足す。
- 冒頭の arm64 の文は残し、実機で確かめた形式と確かめていない形式を書き分ける（7.7）。

検体の README には、足す検体の表・命令・新しい上限 240,000 バイトを書く。

## 進め方

実装は Windows の席で行う。ffmpeg 9.1 は winget の `Gyan.FFmpeg` で入っているが、PATH には無い。`%LOCALAPPDATA%\Microsoft\WinGet\Packages\Gyan.FFmpeg_Microsoft.Winget.Source_8wekyb3d8bbwe\ffmpeg-9.1-full_build\bin\ffmpeg.exe` を使う。

**最初のタスクで測ること**。仮の答えは、検体の行のほかは Linux の試作の値である。

| 測ること | 仮の答え | 違ったら直す所 |
|---|---|---|
| 試作と同じ差分で、今のテストと足す検体が Windows で通るか | 通る。違うのは OS のファイルの読み取りだけ | 失敗した形式の `seek_rule` か `open` の分岐 |
| ffmpeg 9.1 で作った検体の大きさと、章・`ilst` の形 | 大きさは「検体」の表のとおり。章はトラック 2 本、`moov` は音声の後ろに在る（試作で確かめた）。`ilst` の値の書き換えは未確認 | 検体の秒数、テストの中の箱の書き換え |
| XAudio2 で 3 形式が鳴るか | 鳴る。`Reader` より後ろは変えない | — |
| x64 と arm64 の組み立て | 通る。足すクレートは Rust だけ | — |
| `cargo deny check`・`cargo about generate` | 3 クレートの許可だけで通る | `deny.toml`・`about.toml` |

N エディションの実機は無い。1.9 は、Media Foundation を呼ばないことをコードで確かめるだけになる。

**実物の曲での確かめ**（6.7）: 開発者の手元に曲が無いので、Internet Archive で Creative Commons のライセンスで公開されている曲を使う。リポジトリには入れず、確かめた後に消す。

| 形式 | 曲（アイテム / ファイル） | 作ったもの |
| --- | --- | --- |
| AAC | `Reverend-Crow-EP` / `Another Let Down.m4a` | iTunes 12.13.10.3 |
| ALAC | `TheHappyDog20170310Set2KeyWestBite` / `TheHappyDog_2017-03-10_set2_KeyWestBite.m4a` | iTunes 12.3.2.35 |
| AAC | `Testpodcast_20170527` / `Testpodcast.m4a` | iPhone のボイスメモ（iOS 10.3.2） |

Windows の実機で鳴らして、次の 4 つを確かめる。(1) 鳴ること。(2) 先頭と末尾で、音が欠けたり余分な無音が入ったりしないこと。(3) 曲の全体をループしたときのつなぎ目。(4) 曲名などのタグ。(2) と (3) は、耳でなく、読み出した波形の値を ffmpeg の値と比べて判定する。

外れたら「実物の曲で外れたら直す所」の表の 1 か所を直す。時間の単位で断られたときだけは、換算を足す案を添えて開発者へ報告する。

タスクは `tasks.md` に在る。

## 設計の討議で決めたこと

2026-12-30 に、開発者から判断を任された `/kiro-wave` の親セッションが、4 件とも推奨案で承認した。

1. **画像のトラック**: 要件 3.4・3.5・7.2 を「symphonia が映像と渡すトラック」に直し、断れない物は鳴らす。
2. **短い章**: トラックが 2 本以上の M4A は、先頭から読み飛ばしてシークする。要件 7.4 から章の文を消した。
3. **時間の単位**: 周波数と違う M4A は断る。普通の iTunes の曲がこれに当たると分かったら、換算を足す案を添えて開発者へ報告する。
4. **WMA のタグ**: 頭の並びだけを見て「無い」を返す。頭だけが正しい壊れた WMA も、誤りにならない。

実装の前の検証（2026-12-31）で、開発者が次を承認した。

1. **後ろの余分が 0 の `iTunSMPB`**: 検体を通さず、`itunes_gap` に長さを直接渡して確かめる。合う条件は変えない。

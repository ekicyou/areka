# ギャップ分析: flele-music-formats

> 1〜14 節は、範囲を「symphonia がそのまま読める物だけ」に狭める前の調べである。Opus・`moov` の解析・HE-AAC・自前のタグの読み手の案は採らない。食い違う所は `requirements.md` と 15 節が正しい。

2026-12-30 に、`requirements.md`（討議の前の下書き）と今のコードの差を調べた。決めるのは要件の討議と設計の段なので、ここには事実・案・おすすめだけを書く。

- **測った**: Linux で、symphonia 0.6.1 などを引く使い捨てのプログラムに、ffmpeg 6.1.1 などで合成した検体を読ませた結果。`crates/flele/src/reader/{mod,symphonia}.rs` の写しに 25 行ほどの差分を当てた物（以下「試作」）も使った。
- **読んだ**: コードか文書を読んだだけの物。
- **Windows と arm64 では何も確かめていない**。Media Foundation・WMA の読み手・XAudio2 で鳴らすことも含む。

`requirements.md` の「要件の段で確かめた事実」の表に在る値は、ここではくり返さない。

## 1. 要点

- AAC・ALAC・AIFF・Opus は、今の `SymphoniaReader` を広げて読める。公開の API・エンジン・出力は、形式を足すだけなら触らない。
- Opus は、`symphonia-opus` を登録するだけで今の読み手に乗った。前後の余分・長さ・シーク・`LOOPSTART` の処理も、今のコードのまま働いた。一方、候補に挙がっていた `opus-decoder` は使えない（遅く、音が違う検体が在る）。
- M4A には、flele が自分で `moov` を読む小さな部品が要る（試作で約 60 行）。余分の長さ・DRM の印・トラックの種類・切った機能の名前は、この 1 つの部品でまとめて分かる。
- symphonia 0.6.1 には、M4A の章つきのシーク・終わりまで読んだ後のシーク・ALAC の 7 と 8 チャンネルの並びに不具合が在る。どれも flele の側で避けられる。
- 曲のタグは、symphonia だけでは足りない。Shift_JIS の ID3v2 は文字が失われ、WAV のタグは 1 つも渡されない。ID3v2・WAV の INFO・WMA は flele が自分で読むのがよい。

## 2. 今のコード

| 場所 | 今の働き | 足す形式への影響 |
|---|---|---|
| `reader/mod.rs` の `detect` | 頭の 16 バイトから、機能の名前と開き手を返す | M4A・AIFF・ADTS を足す。Ogg の中身と、ID3 の後ろを見るには 16 バイトで足りない |
| `reader/mod.rs` の `cfg(any(feature = …))` | 7 か所に機能の名前を並べている | 機能が 4 つ増え、並びが長くなる |
| `reader/symphonia.rs` の `open` | 既定の登録簿からデコーダーを作る。トラックが 2 本以上なら断る | Opus のデコーダーの登録と、M4A のトラックの選び方が要る |
| `reader/symphonia.rs` の `seek_rule` | 形式ごとに、手前へ移る量・読み捨てる量・開き直すかを持つ | M4A と ADTS の行を足す。今の形で表せる |
| `reader/symphonia.rs` の `next_chunk` | `origin` より前と長さより後を切る | M4A の余分も `origin` と長さを入れるだけで除ける |
| `stream/block.rs`・`stream/region.rs` | 長さが分からない音声の終わりとループを扱う | 変えない |
| `engine/routing.rs` の `fold` | 1〜8 チャンネルを前の左右へ混ぜる。並びはマスクの下のビットからと決めている | マスクと実際の並びが合っていれば変えない |
| `stream/mod.rs` の `run` | 読み手のスレッドの panic を受け止め、失敗の知らせにする | 変えない。タグを読む口はこの外に在るので、同じ受け止めが要る |

今のテストで、期待値を変える必要が在る物は次のとおりである。

- `reader/mod_tests.rs` の `unknown_heads_are_unsupported`: M4A と ADTS の頭を「知らない形式」として並べている。
- `reader/mod_tests.rs` の `heads_select_the_format`・`disabled_format_names_its_feature`: 見分けの表に形式を足す。
- `reader/symphonia_specimen_tests.rs` の `ogg_with_opus_or_more_than_one_stream_is_unsupported`: `opus.ogg` を読めない物としている。2 本のストリームを断るほうは残る。
- `tests/specimens/README.md` の `opus.ogg` の行と、合計の上限。

## 3. 要件と資産の対応

印は、**在る**（今の物で足りる）・**足す**（無い物を作る）・**制約**（外の都合で縛られる）・**不明**である。

| 要件 | 今在る物 | 差 |
|---|---|---|
| 1.1・1.2・1.3・1.4 | `SymphoniaReader` | 足す: 機能・見分け・`seek_rule` の行。Opus はデコーダーの依存 |
| 1.5 | `detect` | 足す: 頭を読む長さを延ばす（7 節） |
| 1.6・1.7 | `stream`・`engine` | 在る |
| 1.8 | `check_format`・`fold` | 制約: ALAC の 7 と 8 チャンネルは並びが違う（6 節） |
| 1.9 | — | symphonia で読むなら満たせる見込み。Windows では不明 |
| 2.1〜2.4 | `origin`・`length` | 足す: M4A の余分の読み取り（5 節）。ADTS と断片の MP4 の長さを「分からない」にする |
| 2.5・2.6 | `seek_rule` | 足す: M4A と ADTS の行。M4A は毎回開き直す（6 節） |
| 2.7・2.8 | `stream` | 在る |
| 2.9 | `read_loop_tags` | Opus は在る（測った） |
| 3.1・3.10・3.12 | `OpenError`・`run` | 在る |
| 3.2・3.4・3.5 | トラックの数の検査だけ | 足す: `moov` の読み取り |
| 3.3 | — | 足す: コーデックの検査。Opus を登録すると、MP4 の中の Opus も鳴ってしまう（測った） |
| 3.6 | symphonia が一部を断る | 足す: HE-AAC の印の 2 つ目の書き方の検査（6 節） |
| 3.8 | symphonia が一部を断る | 制約: μ-law と A-law は読めてしまう（6 節） |
| 3.11 | `is_cut_off` | 在る。ただし形式で失敗の種類が違う（6 節） |
| 4.1〜4.4 | 機能ごとの `cfg` | 足す |
| 5 | `deny.toml`・`about.toml` | 足す。Opus の選び方で、MPL-2.0 の許可の範囲が変わる |
| 6・7 | 検体と README | 足す |
| 曲のタグ（未決 10） | ループのタグだけ | 足す（8 節） |

## 4. Opus

> **置き換え済み（2026-12-30）**: Opus は入れないと決まった。この節は記録として残す。

### 測った結果

8 秒の検体 6 本（CELT の 128 kbps と 96 kbps・ハイブリッドの 32 kbps・SILK のモノラルとステレオ・2.5 ミリ秒の枠）を読ませ、ffmpeg（libopus）でデコードした値と比べた。

| クレート | 版・日付 | 使用許諾 | 依存 | libopus との差 | 8 秒のデコード |
|---|---|---|---|---|---|
| `symphonia-opus` | 0.1.3・2026-11-15 | MPL-2.0 | `symphonia-core`・`log`・`thiserror` 1 系 | 最大 1.6e-5。SILK は完全に一致 | 7〜23 ミリ秒 |
| `opus-pure` | 0.2.7・2026-12-23 | BSD-3-Clause | 無し | 最大 4.1e-5。SILK は完全に一致 | 7〜26 ミリ秒 |
| `rusty-opus` | 1.2.4・2026-12-27 | BSD-3-Clause | 無し | 最大 1.5e-5。SILK は完全に一致 | 7〜28 ミリ秒 |
| `ruopus` | 0.2.0・2026-12-15 | MIT | 無し（任意の物だけ） | 最大 2.0e-5。SILK は完全に一致 | 8〜29 ミリ秒 |
| `opus-decoder` | 0.1.1・2026-03-12 | MIT OR Apache-2.0 | `thiserror` | **ハイブリッドで最大 0.15** | CELT とハイブリッドで **2.6〜3.5 秒** |

- どれも誤り無しで組み立てとデコードができた（Linux）。差の 1.5e-5 は、ffmpeg の側の 16 ビットの丸めと同じ大きさである。
- `opus-decoder` は、README に「RFC 8251 の検査に合格」と書いているが、上の値なので候補から外れる。
- `symphonia-opus` は `unsafe` を禁じている。`opus-pure` のソースには `unsafe` の行が 162 在る。
- `symphonia-opus` は作者 1 人・公開から 1 か月半・4 版で、実績は短い。README は、同じ物を symphonia の本家へ出している（PR 398）と書く。本家に入ったかは確かめていない。
- ほかに `ropus`・`opuscule`・`kodecs-opus`・`fabric_opus`・`opus-rs`・`opus1` が在る。crates.io の情報だけを見て、動かしていない。

### 今の読み手に乗せた結果（`symphonia-opus`）

- 頭の余分（`pre-skip`）は symphonia が `delay` として渡し、今の Ogg の `origin` の計算で除けた。6 本とも長さが元の 384,000 と一致し、最後まで読めた。
- `LOOPSTART`・`LOOPLENGTH` は、今の `read_loop_tags` で読めた。
- 最後のページが欠けたファイルは、長さが「分からない」になり、在る所まで鳴って終わった。
- ステレオと、結合（coupled）のステレオは正しい。5.1 チャンネルは並びが Vorbis の順のまま出て、マスクと合わなかった。3 チャンネル以上を断る要件 3.7 なら影響しない。
- シークは 41 か所とも指定の番号に着いた。ただし、続けて読んだときとの値の差は、読み捨てる長さで次のように変わった。

| 読み捨てる長さ（48,000 Hz） | SILK モノラル | SILK ステレオ | ハイブリッド | CELT |
|---|---|---|---|---|
| 3,840（RFC 7845 が求める 80 ミリ秒） | 0.28 | 0.15 | 0.31 | 0.081 |
| 8,192（今の Vorbis の値） | 0.087 | 0.068 | 0.017 | 0.0027 |
| 24,000（0.5 秒） | 0.0029 | 0.0014 | 0.0024 | 0.0000004 |
| 96,000（2 秒） | 0.0016 | 0.0015 | 0 | 0 |

検体は雑音を含む強い信号なので、差が大きく出やすい。0.5 秒を読み捨てる費用は 1〜2 ミリ秒の見込みで、設計ではこの値から始めるのがよい。

### 残すか

symphonia に無い物はデコーダーだけで、それを足せば読み手の差分は数行だった。**この spec に残すのがおすすめ**である。残る論点は依存の選び方で、次の 2 案が在る。

- **O1 `symphonia-opus`**: 登録の数行で済む。MPL-2.0 なので、「MPL-2.0 を許すのは symphonia の一族だけ」（`tech.md`・2026-12-23 承認）を広げる承認が要る。`Cargo.lock` に `thiserror` と `thiserror-impl` の 1 系も増える。
- **O2 `opus-pure`**: 今の許可の一覧で通り、依存も増えない。symphonia の `AudioDecoder` を実装する層（80〜120 行の見込み）を flele が持つ。ヘッダーの音量の補正（output gain）も、その層で渡す。

おすすめは O1 である。symphonia の本家がデコーダーを持ったときに、登録を外すだけで移れる。開発者が MPL-2.0 の許可を広げたくなければ O2 を取る。

## 5. M4A の余分の長さと `moov` の読み取り

> **置き換え済み（2026-12-30）**: `moov` は自分で読まず、`iTunSMPB` だけを使う（P1 に近い形）。決めた形は 15 節と `design.md` に在る。

### symphonia から取れる物と取れない物

| 欲しい物 | symphonia の公開の API |
|---|---|
| `iTunSMPB` | 取れる。生のタグ `com.apple.iTunes:iTunSMPB` として渡された（測った・合成した印） |
| 編集リスト（`elst`） | 取れない。中で読んでいるが、公開していない（コードに「編集リストは対応していない」と在る） |
| トラックの種類 | 一部。音声・映像・字幕は分かる。それ以外は「無し」になる |
| DRM の印（`drms`・`enca`） | 取れない。章の文字のトラックと同じ「無し」になる |
| コーデック（AAC か ALAC か） | 取れる。ただし、`aac` と `alac` を両方切ると MP4 の読み手ごと無くなる |

### 自分で読む部品

`moov` だけをメモリーに読み、トラックごとの `hdlr`（種類）・`stsd`（コーデックか DRM の印）・`mdhd`（時間の単位）・`elst` を取る部品を試しに書いた。約 60 行で、手元の M4A と MP4 の全部（`moov` が前の物・後ろの物・断片・章つき・映像つき・2 本の音声・DRM の印を書いた物・途中で切れた物）を正しく見分けた。外のクレート（`mp4-atom` など）を足すほどの量ではない。

本番では、次の守りが要る。

- `moov` の読み取りの大きさに上限を置く。
- 長さの足し算のあふれと、短すぎる箱を誤りにする。
- 配列の外を読まない（試作はすべて `get` で読んだ）。

この部品は `symphonia` の機能によらず組み込めるので、要件 4.3 の「AAC なら `aac`、ALAC なら `alac`」も、両方を切った形で満たせる。

### 余分の決め方

ffmpeg の検体で、頭の 1,024 サンプルを除くと元の音と位置が合うことを確かめた（元の音との比が 26.5 dB。除かないと -3 dB）。

`elst` には精度の問題が在る。長さの単位が `mvhd` の単位で、ffmpeg の既定は 1 ミリ秒である。54,441 サンプルの音では `elst` の長さが 1,234 ミリ秒になり、サンプルに直すと 22 ほど短い。同じファイルの `stts` の合計から頭の余分を引くと、54,441 とちょうど一致した。

| 案 | 決め方 | 良い点と弱い点 |
|---|---|---|
| P1 | `iTunSMPB` だけ | 部品が小さい。ffmpeg などで作った M4A は余分が残る |
| P2 | `iTunSMPB` が在ればそれ、無ければ `elst` | 両方を扱える。食い違いの決まりが 1 行で済む |
| P3 | `elst` を先に見る | 入れ物の決まりに沿う。長さが 1 ミリ秒の単位で丸まる |

おすすめは P2 である。`iTunSMPB` はサンプルの単位で書かれている。`elst` を使うときは、終わりが `stts` の合計から単位 1 つ分以内なら `stts` の合計を採る。値が読めた長さを超える、`elst` が 2 行以上在る、速さが 1 でないなど、当てはまらない物は「書かれていない」として扱う。

**確かめていないこと**: iTunes と iPhone が実際に書く値（`iTunSMPB` の有無・`elst` の有無と単位）。実物が無い。設計の仮の答えを P2 とし、開発者の曲で外れたら直す。

## 6. symphonia 0.6.1 の癖と避け方

| # | 測った事実 | 避け方 |
|---|---|---|
| 1 | AAC は、1 枠（1,024 サンプル）手前から読めば、続けて読んだときと値が完全に一致した（M4A と ADTS）。エンコーダーが雑音の置き換え（PNS）を使うと、何枠手前から読んでも最大 0.045 の差が残る。雑音は毎回作り直されるためである | `seek_rule` で 1,024 を読み捨てる。要件 2.5 の「値が同じになることは求めない」は、この場合に要る |
| 2 | M4A は、終わりまで読んだ後のシークの次の読み取りが必ず誤りになる（`no atom pending read`） | FLAC と同じに `reopen` を立てる。試作ではこれで 41 か所とも成功した。1 時間の M4A を開く費用は 1.1 ミリ秒だった |
| 3 | 章のトラックが在ると、そのトラックの終わりより後ろへのシークが「範囲の外」になる（8 秒の音声に 1 秒の章で 41 か所中 35 か所が失敗）。章が全体を覆っていれば成功した | 開き直してから先頭より読み飛ばす。または、読ませる前に、要らないトラックの箱の名前を `free` に見せる |
| 4 | 断片に分けた MP4 は、長さが 0 と返る。シークは成功した | 長さを「分からない」にする |
| 5 | 時間の単位が周波数と違う M4A（単位を 2 倍にした検体）で、シークが 41 か所中 21 か所失敗した。今の読み手は、時刻とサンプルの番号が同じだと決めている | 単位が周波数と違えば換算するか、断る。割り切れない単位は断るのがよい |
| 6 | ALAC の 7 と 8 チャンネルは、データの並びとマスクが合わない。ffmpeg の結果と比べると、7 チャンネルでは後ろの中央の音が「後ろの左」になる。1〜6 チャンネルは一致した | マスクだけを直す。7 は `0x70F`、8 は `0x6CF` にすれば、今の `fold` のままで合う（並びから計算した値。当てて動かしてはいない） |
| 7 | AIFF は、4 チャンネル以上でマスクを渡さず、`fold` が WAV の並びとみなす | 位置を書かない AIFF では正しい並びが分からない。README に書く |
| 8 | HE-AAC の書き方は 2 つ在る。HE-AAC だと最初に書く形は symphonia が断る。AAC-LC の後ろに書き足す形は断らず、ヘッダーは 44,100 Hz なのに 22,050 Hz の音を返し、今の読み手は「途中で読めなくなった」で終わる | デコーダーを作った時点の周波数がトラックの値と違えば、HE-AAC として断る |
| 9 | ADTS の HE-AAC は、ヘッダーに印が無く、半分の周波数の、高い音の欠けた音で鳴る | 要件 7.3 のとおり |
| 10 | AIFF-C の μ-law と A-law は読めて鳴る。IMA ADPCM は断る。24・32 ビットと浮動小数点も読める | 要件 3.8 の書き方を直す（11 節） |
| 11 | 途中で切れた AIFF は、開くときに断られる | 失敗の種類は「形式を読めない」になる |
| 12 | `moov` が前に在って途中で切れた M4A は、在る音も 1 つも読めず、最初の読み取りが誤りになる。`moov` が後ろの物は開けない | 前者は「途中で読めなくなった」、後者は「形式を読めない」になる |
| 13 | MP4 の中の Opus は、Opus のデコーダーを登録すると鳴り、余分も残る | コーデックが AAC と ALAC のどちらでもなければ断る |

### シークの費用

1 時間の検体（58 MB・155,041 枠）で測った。どちらもファイルが OS のキャッシュに在る状態の値である。

| | 開く | 半ばへのシーク | 99% へのシーク | 全部の枠を数える |
|---|---|---|---|---|
| ADTS | 0.1 ミリ秒 | 5.7 ミリ秒 | 5.5 ミリ秒（半ばから前へ） | 17 ミリ秒 |
| M4A | 1.1 ミリ秒 | 0.001 ミリ秒 | 0.0004 ミリ秒 | 14 ミリ秒 |

ADTS は目次が無く、前へ戻るたびに先頭から枠のヘッダーを読み直す。この費用なら、目次を作る必要は無い。開くときに全部の枠を数えて正しい長さを出すこともできるが、遅いディスクやネットワークの上のファイルでは鳴り始めが遅れるので、「分からない」のままがよい。

### HE-AAC（要件の仮定 2 の前提が変わった）

> **置き換え済み（2026-12-30）**: HE-AAC は断ると決まった（H1）。

「未決の項目」の 2 は、HE-AAC を鳴らすなら Media Foundation が要ると書く。しかし Rust だけのデコーダーが在った。`aac-decoder` 0.0.3 と、symphonia へ登録する `aac-decoder-symphonia` 0.0.2（どちらも MIT・2026-12-07・`unsafe` 無し）である。

- AAC-LC は ffmpeg と最大 1.8e-7 の差だった。symphonia の AAC（3.0e-7）と同じ精度である。時間は symphonia の約 2 倍で、8 秒の音に 15 ミリ秒だった。
- HE-AAC（SBR）は最大 9.2e-6、HE-AAC v2 は最大 0.033（55 dB）の差だった。v2 の差が、決まりの許す範囲かは確かめていない。
- 5.1 チャンネルの AAC も最後まで読めた。並びは確かめていない。
- 公開から 1 か月に満たない 0.0 の版で、利用も少ない。

| 案 | 中身 | 良い点と弱い点 |
|---|---|---|
| H1 | symphonia の AAC で読み、HE-AAC を断る（今の仮定） | 実績の在る方だけを使う。HE-AAC の曲は鳴らない |
| H2 | `aac-decoder-symphonia` に替える | HE-AAC も鳴り、N エディションの要件とも両立する。若いクレートに AAC の全部を預ける |
| H3 | AAC-LC は symphonia、HE-AAC だけ `aac-decoder` | 普通の曲は実績の在る方で読む。印の無い HE-AAC は今と同じに鳴る。依存が 2 つ増える |

iTunes の普通の曲は AAC-LC なので、おすすめは H1 である。HE-AAC が要ると開発者が決めるなら H3 がよい。

## 7. 形式の見分け

- **M4A**: 4 バイト目からの `ftyp` で分かる。中身の AAC と ALAC は 5 節の部品で見分ける。
- **AIFF**: 頭の `FORM` と、8 バイト目からの `AIFF`・`AIFC` で分かる。
- **ADTS**: 頭の 2 バイトを `0xFFF6` でマスクして `0xFFF0` なら ADTS である。今の `is_mp3_frame` とは重ならない。
- **ID3 の後ろ**: ID3v2 のヘッダーの 10 バイトに長さが在るので、その分を飛ばして次の 2 バイトを見る。検体では、ADTS が `FF F1`、MP3 が `FF FB` と分かれた。ADTS でなければ今と同じに `mp3` とする。飛ばした先が ADTS に見えないだけの MP3 を、これまでと同じに鳴らすためである。
- **Ogg**: 最初のページの 26 バイト目が区切りの数で、その分を飛ばした所に `OpusHead` か `\x01vorbis` が在る。検体では 28 バイト目だった。36 バイト読めば足りる。Opus でなければ今と同じに `vorbis` とする。

`detect` が 16 バイトでなくファイルを受け取り、ID3 の後ろだけ読み足す形にすれば、要件 1.2・4.3・4.4 を満たせる。`aac` だけを入れた形でも ID3 を読み飛ばすので、`aac` にも symphonia の `id3v2` を付ける。試作は、機能 0 個・足した機能 1 つずつ・組み合わせ 2 通りの計 8 通りで `cargo check` が誤り無しだった（Linux）。

`moov` が後ろの M4A・断片の MP4・1 時間の M4A は読めた。4 GB を超えるファイルは試していない（symphonia が 64 ビットの位置を読むことはコードで見た）。

## 8. 曲のタグ

要件の未決 10 は「入れない」と仮定しているが、この spec に入れる見込みなので、入れた場合を調べた。

### 正典の 8 葉

ukadoc の `currentghost.sound(要素名)` の下に在る。値の細かい形は、同じ名前と意味だと書かれた SAORI の `MediaInfo` の説明から取った。

| 葉 | 値 |
|---|---|
| `meta.title`・`meta.album` | 文字列 |
| `meta.artist`・`meta.albumartist`・`meta.genre` | 文字列。複数なら `; `（セミコロンと半角の空白）でつなぐ |
| `meta.year` | 西暦 4 桁。日付なら先頭の 4 桁 |
| `meta.track` | 曲番号の整数だけ（`3/12` なら `3`） |
| `meta.artwork` | **画像のファイルのパス**。複数なら表紙を優先し、無ければ最初の 1 枚 |

- 取れなかった葉は、空の文字列でなく「プロパティが無い」扱いになる。
- 文字コードの指定が無いタグ（ID3v1・ID3v2 の ISO-8859-1・WAV の INFO）を、SSP は UTF-8 → Shift_JIS → OS の標準の文字コードの順に推定する。推定なので、西欧語と日本語を取り違えることが在る。

### 今の持ち主

`sound-canon-tags` の要件（枝 `origin/claude/kiro-start-sound-canon-tags`・まだ `main` に無い）は、`meta.…` を範囲の外に置き、8 葉を「値の無いプロパティ」として返す（要件 9.8・論点 4）。理由は、flele にタグを読む口が無いことである。`now-playing-events` も `artwork` を、書き出す場所と消す時機が決まらないので送らないと決めている。

### symphonia で読めるか（測った）

| 形式 | 文字の指定が在るタグ | Shift_JIS のタグ | 画像 |
|---|---|---|---|
| FLAC・Ogg Vorbis・Opus（コメント） | 読めた | 決まりで UTF-8 だけ | 口は在る。測っていない |
| M4A（`ilst`） | 読めた | 決まりで UTF-8 だけ | 読めた |
| MP3・ADTS の ID3v2（2.3・2.4） | 読めた | **失われる** | 読めた |
| MP3 の ID3v2.2 | 読めた | **失われる** | 測っていない |
| MP3 の ID3v1 | — | 元のバイトに戻せる。`表示のうた・ソ` を復元できた | 無い形式 |
| AIFF の ID3・`NAME` | ID3 は読めた。`NAME` は UTF-8 だと文字化けする（元のバイトに戻せる） | ID3v2 は上と同じ | 測っていない |
| WAV の INFO・ID3 | **1 つも渡されない** | 同じ | 同じ |
| WMA | 読めない形式 | — | — |

- ID3v2 の ISO-8859-1 で、symphonia は 0x80〜0x9F のバイトを U+FFFD に替える。Shift_JIS の 1 バイト目の多くがこの範囲なので、後から戻せない。日本の古い MP3 で起きる。
- WAV で渡されないのは、symphonia が INFO を読んだ後、その結果を使わずに捨てているためである（`wave/mod.rs` 173 行）。
- 値が複数の ID3v2.4 のタグは改行でつないで渡される。`; ` に直す処理が要る。
- 年は形式ごとに、録音の年・録音の日付・発売の日付のどれかとして渡される。

### ほかの読み方

> **置き換え済み（2026-12-30）**: symphonia が渡すタグだけを読むと決まった（T1）。ID3v2・WAV・WMA の自前の読み手と、文字コードの推定は作らない。

| 案 | 中身 | 良い点と弱い点 |
|---|---|---|
| T1 | symphonia だけ | いちばん小さい。日本の古い MP3 と、WAV・WMA のタグが読めない |
| T2 | 構造を持つ 4 形式（FLAC・Ogg の 2 つ・M4A）は symphonia、ID3v2・WAV の INFO・WMA は flele が読む | 正典の求める範囲を満たす。300〜400 行の読み手とテストが増える |
| T3 | `lofty` 0.26.0（MIT OR Apache-2.0）を足す | ISO-8859-1 を失わずに渡し、WAV の INFO と ID3 も読めた。ただし Shift_JIS の INFO は黙って飛ばし、WMA は読めない。依存の `paste` は、`image` の採用のときに避けた保守されていないクレート（RUSTSEC-2024-0436）である |

おすすめは T2 である。T3 でも WAV の INFO と WMA は自分で読むことになり、依存だけが増える。

T2 で要る物は次のとおりである。

- **ID3v2 の読み手**: 2.2・2.3・2.4、unsynchronisation、拡張ヘッダー、文字の枠と画像の枠。MP3・ADTS・AIFF・WAV で共用する。
- **文字コードの推定**: `encoding_rs` を flele の依存に足す。すでに `Cargo.lock` に在り、新しいクレートは増えない。3 番目の「OS の標準の文字コード」は、Win32 の束縛を足すか、西欧の文字コードで代えるかを決める。
- **WMA**: ASF のヘッダーに UTF-16 で並んでいるので、自分で読める。ffmpeg の WMA で、題名・歌手・アルバム・ジャンル・曲番号を、使い捨てのスクリプトで読めた（Linux）。Media Foundation で読むには `IPropertyStore` と `PROPVARIANT` の束縛と、`MFGetService` にあたる呼び出しが要り、N エディションでは読めない（Microsoft の文書。測っていない）。**自分で読むほうがよい**。

### 公開の口（足すだけ）

どの案も、今の型と関数は変えない。`Notice`・`FailureKind`・`Error` には `non_exhaustive` が付いていないので、列挙に値を足すと使い手の `match` が壊れる。`SoundStatus` も、項目を足すと組み立てている使い手が壊れる。

| 案 | 形 | 性質 |
|---|---|---|
| A1 | `flele::read_tags(path) -> Result<Tags, …>` | 呼んだスレッドで読み、返る前にファイルを閉じる。`Mixer` も音も要らない。読む間は呼び手が待つ |
| A2 | `Mixer::tags(id) -> Reply<…>` | 鳴っている音について、読み手のスレッドが返す。`api`・`engine`・`stream`・読み手の口まで触る。鳴らさない曲は読めない |
| A3 | 鳴らし始めに知らせで届ける | `Notice` に値を足すので、今の約束を破る。取れない |

おすすめは A1 である。触るのは新しい `tags` のモジュールと `lib.rs` だけで、エンジンに手を入れない。`Tags` は初めから `#[non_exhaustive]` にし、画像は MIME の種類とバイトの列で返す。壊れたファイルで symphonia が panic することが在るので（`flele` の実装の記録 2.1）、`stream/mod.rs` と同じに受け止める。画像が要らないときに読まない選び方を付けるかは、設計で決める。

ファイルを開く費用は、1 時間の M4A で 1.1 ミリ秒、ADTS で 0.1 ミリ秒だった。ネットワークの上のファイルではもっとかかる。

### 誰がプロパティへつなぐか

プロパティを読む口 `PullSource`（`crates/areka-sylphya/src/pull.rs`）は、ほかのスレッドを待たず、遅れない読み取りだけを行う約束である。A1 を中から直に呼べない。音を開いたときに別のスレッドで読み、結果を写しておき、届くまでは「無い」と返す形になる。`meta.artwork` は、画像を一時ファイルに書いてパスを返し、要らなくなったら消す。

| 案 | flele-music-formats が触る所 | sound-canon-tags が触る所 |
|---|---|---|
| W1 | `crates/flele/` だけ（読む口） | 自分が作る音の一覧とプロパティの読み手に、読み出しと画像の書き出しを足す。要件 9.8 と範囲の外の記述を直す |
| W2 | `crates/flele/` と、`sound-canon-tags` が作る `crates/areka` の音のつなぎ | 無し。ただし、この spec の実装は `sound-canon-tags` の後でなければ始められない |

おすすめは W1 である。葉を返すのも音の一覧を持つのも `sound-canon-tags` で、つなぎを 1 か所に置ける。実装は flele の側を先に着地させる。`sound-canon-tags` の要件はまだ討議の前なので、その枝の側で直してもらう必要が在る。同 spec は曲のタグを入れると 3〜5 タスク増えると見積もっているが、これは flele の側の読み取りを含むかが書かれていない。つなぎだけなら 2〜3 タスクの見込みである。

先に `sound-canon-tags` が着地したときは W2 になり、この spec の最後のタスクでつなぐ。どちらになっても、新しい spec は要らない。

正典の `MediaInfo`（SAORI）は、`doc/ideas/` とこの spec の brief に名前が出るだけで、受け持つ spec が見つからなかった。A1 はパスだけで読めるので、後で作るときにそのまま使える。

## 9. ほかの spec との重なり

`crates/flele/` を触る予定の spec は、この spec のほかに無かった。各 brief と設計、`origin` に在る着手済みの枝の差分を見た。

| spec | flele との関係 | 重なり |
|---|---|---|
| `sound-canon-tags` | 公開の API を使う | ファイルは重ならない。8 節のつなぎだけ、順の約束が要る |
| `talk-linked-voice`・`voice-lip-sync`・`sound-fade-directive` | 公開の API を使う | 無い |
| `now-playing-events` | OS の「再生中のメディア」を読む別物 | 無い |
| `flele-spatial-effects`・`flele-wma-decode` | 着地済み | 無い |
| `clippy-199-lints` | 全部のクレートの警告を直す | flele にも及ぶ見込み。同じ時期に実装しない |

実装の席は、`Cargo.lock`・`THIRD-PARTY-NOTICES.md`・`tech.md`（依存を足す spec と版上げで 1 ウェーブに 1 本）が当たる。機能を足すだけでも `Cargo.lock` に symphonia のクレートが 3 つ増えるので、Opus を外しても席は要る。文書だけのウェーブには、この席の決まりは掛からない。

## 10. 実装の案

> **置き換え済み（2026-12-30）**: `moov` とタグの部品を作らないので、案 A に近い形で小さく広げる。タスクは 7〜8 個の見込みである。

| 案 | 中身 | 良い点 | 弱い点 |
|---|---|---|---|
| A 広げる | `reader/symphonia.rs`（431 行）と `reader/mod.rs` に全部を足す | ファイルが増えない | M4A の箱の読み取りが混ざり、600 行を超える |
| B 別に作る | M4A・ADTS・Opus ごとに `Reader` を実装する | 形式ごとに閉じる | `next_chunk` とシークの処理を写すことになる |
| C 組み合わせ | `SymphoniaReader` を広げ、`moov` の読み取りを `reader/m4a.rs`、タグを `src/tags/` に分ける | シークと余分の処理を 1 つに保ち、外の入力を読む部品を単独で試せる | ファイルが増える |
| D Media Foundation | WMA の読み手を広げる | 依存が増えない。HE-AAC も読める見込み | N エディションで鳴らず要件 1.9 に反する。AIFF と Opus は文書の表に無い。シークの癖を形式ごとに測り直す |

おすすめは C である。試作は、C のうち `SymphoniaReader` を広げる部分を約 25 行の差分で動かした。

### 規模と危険

| 範囲 | タスクの見込み | 規模 | 危険 |
|---|---|---|---|
| 形式の追加（Opus と `moov` の部品を含む） | 9〜12 | M | 中。symphonia の避け方は測ったが、iTunes と iPhone の実物を見ていない |
| 曲のタグ（T2 と A1） | 5〜7 を足す | S〜M | 中。壊れた入力を読む部品が 3 つ増える |
| 両方 | 14〜19 | M〜L | 中 |
| 参考: W2 でつなぎも持つ | さらに 2〜3 | — | `sound-canon-tags` の形しだい |

どちらでも 1 本の spec に収まる。検体は次の大きさになった。1 秒の AAC の M4A が 9,172 バイト、ADTS が 8,500、Opus が 6,461 である。ALAC（34,248）と AIFF（32,054）は 8,000 Hz の 1 秒でも 20 KB を超えるので、0.5 秒に縮める。タグの検体は短い物で足りる。合計は 240,000 バイトに収まる見込みである。

HE-AAC の検体は、ffmpeg では作れないが、`chelys-aac` 0.0.4 で合成できた。ヘッダーの 2 つの書き方は、M4A の中の設定の数バイトを書き換えて作れた。要件の未決 12 の「作れない」は、iTunes と iPhone の M4A だけに当てはまる。

## 11. 直したほうがよい要件

> **置き換え済み（2026-12-30）**: 要件の討議で採否が決まった。`requirements.md` が正しい。

| 要件 | 理由 | 案 |
|---|---|---|
| 1.8 | ALAC の 7 と 8 チャンネルで並びが違う | 末尾に「ALAC の各チャンネルは、ファイルに書かれた位置のとおりに左右へ混ぜる」を足す |
| 2.2 | 2 つの書き方の優先が無い | 「M4A では `iTunSMPB` を使い、無ければ編集リストを使う。値がファイルの音声の長さと合わなければ、書かれていないものとして扱う」を足す |
| 3.3 | MP4 の中の Opus が鳴ってしまう | 「AAC でも ALAC でもない（Opus・MP3 など、ほかの入れ物なら読める形式も含む）とき」に直す |
| 3.4・3.5 | 章ごとの画像を持つポッドキャストが断られる | 章として指されたトラック（`tref` の `chap`）は種類によらず読み飛ばす、と決めれば鳴らせる。測っていない |
| 3.6 | ヘッダーの書き方が 2 つ在り、片方は今のままだと「途中で読めなくなった」になる | 「ヘッダーに HE-AAC と書かれているとき（AAC-LC の後ろに書き足した形も含む）」に直す |
| 3.8 | μ-law と A-law も圧縮だが、読めて鳴る | 「AIFF-C の音声が PCM・μ-law・A-law のどれでもないとき」に直し、1.3 も合わせる。μ-law と A-law も断るなら、flele に検査を足す |
| 3.11 | 切れた AIFF と、`moov` が後ろの切れた M4A は、開くときに断られる | 「開くときに分かれば基準 1、鳴らし始めた後なら『途中で読めなくなった』」と分ける |
| 5.2 | `symphonia-opus` は symphonia の一族に入らない MPL-2.0 である | O1 を選ぶなら、このクレートを許す承認を「決まっていること」に書く |
| 6.2 | Opus と、PNS を使った AAC は、シークの先の値が一致しない | 「値が一致しない形式では、検体の正弦波の位相で位置を確かめる」を足す。WMA のテストと同じやり方である |
| 6.4 | HE-AAC の検体の作り方が決まっていない | 「HE-AAC の検体は合成した音から作り、ヘッダーの 2 つの書き方を両方試す」を足す |
| 未決 2・11 | HE-AAC には Media Foundation が要る、という前提が違う | 6 節の H1〜H3 に書き直す |
| 範囲の外・未決 10 | 曲のタグを入れるなら逆になる | 新しい要件「曲のタグを読む」を立てる（下の案） |

新しい要件の案は次のとおりである。

1. When 呼び手がファイルのパスを渡してタグを頼んだとき, the flele shall 音を鳴らさずに、題名・歌手・アルバムの歌手・アルバム・ジャンル・年・曲番号・表紙の画像のうち、書かれている物を返す。
2. The flele shall 機能の入っている全部の形式（WMA を含む）でタグを読む。
3. Where タグに文字コードの指定が無いとき, the flele shall UTF-8、Shift_JIS、（決めた 3 番目）の順に推定する。
4. The flele shall 値が複数在る歌手・アルバムの歌手・ジャンルを `; ` でつなぎ、年は 4 桁、曲番号は総数を除いた整数で返す。
5. If ファイルを開けない、または形式を読めないとき, the flele shall 誤りを返し、アプリを落とさない。タグが無いだけのときは、誤りにせず空で返す。
6. The flele shall 返る前にファイルを閉じ、今の公開の型と関数を変えない。

矛盾する要件は見つからなかった。テストで確かめきれない要件は、1.9（N エディションの実機が要る）と 6.7（開発者の曲が要る）の 2 つである。

## 12. 設計で決めること

> **置き換え済み（2026-12-30）**: 決めた結果は `design.md` に在る。

1. Opus のデコーダー（O1 か O2）と、MPL-2.0 の許可を広げるか。
2. 余分の決め方（P1〜P3）と、当てはまらない `elst` の扱い。
3. HE-AAC（H1〜H3）。
4. 章のトラックが在るときのシーク（先頭から読み飛ばすか、箱を隠すか）。
5. 時間の単位が周波数と違う M4A を換算するか断るか。
6. `detect` の口の形と、`cfg` の並びのまとめ方。
7. Opus の読み捨ての長さ（24,000 から始める）。
8. タグの読み方（T1〜T3）・公開の口（A1 か A2）・3 番目の文字コード。
9. つなぎの持ち主（W1 か W2）と、画像の一時ファイルの場所と消す時機。
10. 足す形式を既定の機能に入れるか。

## 13. 解き方の分からないこと

- **印の無い HE-AAC の ADTS**: ヘッダーからは見分けられない。H2 か、データの中の印を探す処理でしか避けられない。README に書くのが今の案である。
- **枠の切れ目で切れた ADTS と、最後のページが欠けた Opus**: 全部鳴り終えた物と区別できない。失敗にせず、正常に終わる。
- **文字コードの推定**: 短い西欧語の題名を日本語と取り違えることは避けられない。SSP も同じである。
- **余分の長さが書かれていないファイル**: つなぎ目の余分は除けない。

ほかの項目には、測った避け方か、設計で選べる案が在る。設計のモデルは今の決め（Opus）のままで足りる見込みである。新しいスレッドの間の約束は flele の側に生まれない。待たずに答えるプロパティと画像の一時ファイルの寿命は `sound-canon-tags` の側の難所なので、W2 を選ぶときは、つなぎの設計だけ強いモデルを使うかを決め直す。

## 14. 次の段へ持ち越す調べ

- iTunes と iPhone の実物の M4A の `iTunSMPB`・`elst`・時間の単位・HE-AAC の書き方（開発者の曲と Windows が要る）。
- Windows での全部の動作、x64 と arm64 の組み立て、N エディション。
- `cargo deny check` と `cargo about generate`（この環境に道具が無く、走らせていない。使用許諾は crates.io の表示で見た）。
- AAC のデコーダーを既定で配ることの特許の扱い（調べていない）。
- 4 GB を超える M4A、章の画像のトラック、Opus のヘッダーの音量の補正、Ogg の画像のタグ。
- `symphonia-opus` の本家への取り込みの状況。

## 15. 設計の段の記録（2026-12-30）

### 調べ方と使ったスキル

- 種類は「今の仕組みの拡張」なので、軽い調査（`design-discovery-light.md`）で行った。
- `kiro-spec-design` と `japanese-writing` の決まりに従った。WMA の設計（`completed/flele-wma-decode/design.md`）の書き方に合わせた。
- 今の `reader/`（WMA を除く）・`stream/`・`types.rs` の写しに、設計と同じ差分を当てた試作を Linux で動かした（rustc 1.100.1・symphonia 0.6.1・ffmpeg 6.1.1）。リポジトリのコードは変えていない。

### 測った結果

| 試したこと | 結果 |
|---|---|
| 今のテスト（`reader`・`stream`・`types`） | 70 件のうち 69 件がそのまま通った。残る 1 件は、M4A と ADTS を「知らない形式」とするテスト。直すと通った |
| 機能 0 個・1 つずつ・`aac` と `alac`・`mp3` と `aac` の組み立て | 誤り無し。切った機能の symphonia のクレートは `cargo tree` に出なかった |
| `iTunSMPB`（前 1,024・後ろ 0 か 956・長さ 44,100）を付けた M4A | 長さ 44,100。番号 0 で 440 Hz の位相が 0。41 か所のシークも成功 |
| `iTunSMPB` の長さが 50,000 か 20,000 の M4A | 使わずに、長さ 45,124・余分つきで鳴った |
| `iTunSMPB` の無い M4A・ADTS | 余分が 1,024 残る。M4A の長さは 45,124、ADTS は `None` で 46,080 読めた |
| 断片の M4A（`empty_moov`、`sidx` つきも） | `media_info().duration` が 0。長さ `None` で最後まで読め、シークも成功 |
| 断片の M4A（`frag_keyframe` だけ） | 長さが 13,312 と返り、最初の断片だけで正常に終わった（元は約 46,000） |
| 章が音声の全体を覆う M4A | 41 か所のシークが全部成功 |
| 章が短い M4A | 1 秒の検体で 41 か所中 32 か所が失敗。`lead` を `i64::MAX` にすると全部成功 |
| 同じ物を `ThreadSpawner` で鳴らし、章の終わりより後ろに居るときにシーク | シークが `NotSeekable` で失敗し、元の位置へも戻れず、`Failed`（`Read`）で終わった |
| HE-AAC の設定（最初に書く形・後ろに書き足す形・周波数だけ違う形） | 3 つとも `Unsupported`。後の 2 つは、足した比較で断った |
| `jpeg` のトラック（`video.mp4` の `mp4v` を書き換えた物） | 種類の無いトラックになり、曲が鳴った。`mp4v` のままなら断れた |
| 96,000・192,000・88,200 Hz の ALAC | 時間の単位は周波数と同じで、鳴った |
| 時間の単位を 2 倍にした M4A | 断った |
| DRM・Opus・MP3 の MP4、2 本の音声、AAC 6 チャンネル、ALAC 8 チャンネル、IMA の AIFF-C | 全部 `Unsupported` |
| ALAC 6 チャンネル・μ-law・A-law・`sowt` の AIFF-C | 最後まで読め、シークの先の値が一致 |

タグの結果は次のとおりである。

| 試したこと | 結果 |
|---|---|
| FLAC・Ogg・M4A・MP3・AIFF・ADTS の 7 項目 | 全部読めた。画像は FLAC・Ogg・M4A・MP3・ADTS で読めた。AIFF の画像は試していない |
| 値が複数 | FLAC の 2 行、M4A の 2 値、ID3v2.4 の 1 枠のどれも `甲; 乙` になった。ID3v2.4 は symphonia が標準の名前を付けず、文字列の一覧で渡す（8 節の「改行でつないで渡される」は、文字列に直した後の形） |
| ID3v2 と ID3v1 の両方 | symphonia は ID3v1 を先に渡す |
| Shift_JIS の ID3v1・ID3v2 | `表示のうた` と `歌手` は「無い」になった。半角カナ `ｱｲｳ` は `±²³` のまま通った |
| 長さを壊した ID3v2 の枠 | その前の題名だけを返した |
| WAV（INFO） | 8 つとも「無い」。末尾に ID3v1 を足した WAV では symphonia が値を渡したので、WAV は形式で「無い」に決めた |
| ID3v2.2・2.3 | `(17)` のジャンルは `Rock` になった |

**範囲の外の発見**: 末尾に ID3v1 を足した FLAC は、最後の枠が読めず「途中で読めなくなった」で終わる。`id3v1` の機能を入れない今の形でも同じだった。今の形式の不具合なので、この spec では直さない。

### `iTunSMPB` の値の出どころ

- 公開されている iTunes の例は `00000000 00000840 000001CA 00000000003F31F6 …` で、前の余分 2,112・後ろの余分 458・元の長さ 4,141,558 と読まれている。和は 4,144,128（1,024 × 4,047）になる。検索の要約で読んだだけで、元のページは開いていない（<https://github.com/uupaa/AAC.js/wiki/EncoderDelay>・<https://hydrogenaud.io/index.php/topic,87847.0.html>）。
- Apple が欄の意味を書いた文書は見つからなかった。
- Apple の QuickTime の文書は、余分が書かれていない AAC では 2,112 とみなす昔の決まりを載せている（<https://developer.apple.com/documentation/quicktime-file-format/appendix_g_audio_priming_handling_encoder_delay_in_aac.md>）。要件 2.3 は推測を禁じるので使わない。

### 設計の決定

| 決定 | ほかの案と、選ばなかった理由 |
|---|---|
| `SymphoniaReader` を広げる（10 節の A） | C は `moov` の部品が前提だった。その部品を作らないので分ける物が無い |
| 時間の単位が違えば断る | 換算は、読む側とシークの両方に要る。実物で要ると分かってから足す |
| `iTunSMPB` の合う条件を範囲で見る | 和が等しいことを求めると、最後の枠を縮めて書いた M4A で使えない |
| `read_tags` は `open` を通してから読む | タグだけの検査を別に持つと、鳴らせる物とずれる |
| `OpenError` を公開する | 今の `Error` に値を足すと、使い手の `match` が壊れる |
| `dep:symphonia` をやめ、機能の名前で見る | 名前の並びを延ばす案は、7 か所に 3 つずつ足すことになる |

- **まとめられる物**: 形式ごとの違いは、今の `origin`・`length`・`SeekRule` で表せる。新しい型は要らない。
- **作るか使うか**: 作るのは、ID3 の長さを飛ばす処理と `iTunSMPB` の 3 つの数の読み取りだけである。
- **省いた物**: 画像を読まない選び方、上限の設定、タグ用の誤りの型、WMA のタグのための Media Foundation の呼び出し。

### 設計の見直しの結果

- 要件の番号 65 個は、全部が設計の対応表に在る。
- 3.4 の「章ごとの画像を映像のトラックとして持つファイル」は、symphonia だけでは全部を断れない。「入れ物を自分で解析しない」という決めを優先し、設計の Open Questions の 1 に書いた。

### 検体を作った命令

`sh` で、ffmpeg 6.1.1 を使った。

```sh
tone='aevalsrc=0.5*sin(2*PI*440*t)|0.25*sin(2*PI*660*t):d=1'
six='5.1|c0=c0|c1=c1|c2=c0|c3=c0|c4=c0|c5=c1'; eight='7.1(wide)|c0=c0|c1=c1|c2=c0|c3=c0|c4=c0|c5=c1|c6=c0|c7=c1'
tags='-metadata title=曲名 -metadata artist=歌手 -metadata album_artist=組 -metadata album=盤 -metadata genre=Rock -metadata date=2004-05-06 -metadata track=3/12'
ffmpeg -f lavfi -i "$tone:s=44100" -c:a aac -b:a 64k -metadata title=tone -bitexact tone.m4a
ffmpeg -i tone.m4a -c copy -bitexact tone.aac
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.5 -c:a alac -bitexact alac.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.5 -c:a pcm_s16be -bitexact pcm.aiff
for c in mulaw alaw; do ffmpeg -f lavfi -i "$tone:s=8000" -t 0.1 -c:a pcm_$c -bitexact -f aiff $c.aifc; done
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.1 -c:a adpcm_ima_qt -bitexact -f aiff ima4.aifc
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.5 -c:a aac -b:a 64k -movflags +empty_moov+default_base_moof -frag_duration 200000 -bitexact fragments.m4a
for k in "full 500" "short 100"; do set -- $k; printf ';FFMETADATA1\n[CHAPTER]\nTIMEBASE=1/1000\nSTART=0\nEND=%s\ntitle=one\n' $2 > ch.txt
 ffmpeg -f lavfi -i "$tone:s=44100" -i ch.txt -t 0.5 -map 0:a -map_chapters 1 -c:a aac -b:a 64k -bitexact chapter-$1.m4a; done
ffmpeg -f lavfi -i "$tone:s=44100" -f lavfi -i color=size=16x16:rate=10 -t 0.1 -c:a aac -c:v mpeg4 -bitexact video.mp4
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.1 -map 0 -map 0 -c:a aac -bitexact two-audio.m4a
ffmpeg -f lavfi -i "$tone:s=48000" -t 0.1 -c:a libopus -b:a 32k -bitexact opus.mp4
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.1 -af "pan=$six" -c:a aac -bitexact six.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.05 -af "pan=$six" -c:a alac -bitexact six-alac.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.05 -af "pan=$eight" -c:a alac -bitexact eight-alac.m4a
ffmpeg -f lavfi -i color=size=16x16:rate=1 -frames:v 1 -bitexact cover.png
ffmpeg -f lavfi -i "$tone:s=44100" -i cover.png -t 0.1 -map 0 -map 1 -c:a aac -c:v copy -disposition:v attached_pic $tags -bitexact tags.m4a
ffmpeg -f lavfi -i "$tone:s=8000" -i cover.png -t 0.1 -map 0 -map 1 -c:a flac -c:v copy -disposition:v attached_pic $tags -metadata_header_padding 0 -bitexact tags.flac
ffmpeg -f lavfi -i "$tone:s=44100" -t 0.1 -c:a libvorbis $tags -bitexact tags.ogg
ffmpeg -f lavfi -i "$tone:s=8000" -t 0.1 -c:a pcm_s16be -write_id3v2 1 $tags -bitexact tags.aiff
# tags.ogg の画像: METADATA_BLOCK_PICTURE は、FLAC の画像の塊（種類 3・image/png・16×16）を Base64 にした値
ffmpeg -i tags.ogg -c copy -metadata:s:a "METADATA_BLOCK_PICTURE=$picture" -bitexact tags-with-art.ogg
```

## 16. 実装の前の検証の記録（2026-12-31）

Windows（x64）で、15 節の命令を ffmpeg 9.1（Gyan の full 版）で走らせ、できた検体を symphonia 0.6.1 だけの使い捨てのプログラムで読んだ。基準は `main` の `69fb9a8e7`。`flele` のコードは変えず、テストも走らせていない。

| 見たこと | 結果 |
|---|---|
| 設計が名指す型・関数・テスト | 今も同じ形で在る。設計の後に `crates/flele` を変えたコミットは無い |
| 検体の大きさ | 0.5 秒の ALAC と AIFF のままでは、合計が約 239,500 バイトになる。0.25 秒に縮めると約 223,100 バイト |
| `tone.m4a` の長さ | `num_frames` は 46,080（6.1.1 では 45,124）。最後の枠の長さを縮めて書かない |
| AAC の位相 | 1,024 フレームを飛ばすと 0 になる。6.1.1 と同じ |
| 断片の M4A | `media_info().duration` は 0 |
| 章つきの 2 つ | トラックは 2 本で、章は種類の無いトラック |
| `video.mp4`・`two-audio.m4a` | 映像 1 本と音声 1 本、音声 2 本 |
| `six.m4a`・`opus.mp4`・`ima4.aifc` | symphonia が断る |
| ALAC・AIFF・μ-law・A-law の検体 | 最後まで読めた |

`tone.m4a` に後ろの余分が 0 の `iTunSMPB`（和は 45,124）を付けても、長さ 46,080 とは合わない。この場合は `itunes_gap` に長さ 45,124 を直接渡して確かめる。M4A の長さを書き換える案は書き換える箱が増え、6.1.1 で検体を作る案は今の検体と版が分かれるので選ばなかった。

## 17. 検体を作った結果（2027-01-01）

検体の README の命令を ffmpeg 9.1（Gyan の full 版）で 2 回走らせ、20 個が 2 回ともバイト単位で同じになった。形は ffprobe と、MP4 の箱を並べる使い捨ての道具で見た。symphonia では読んでいない。

設計の「検体」の表との違いは `tags.ogg` の大きさだけである（約 4,940 → 4,950）。ほかの 19 個の大きさは表のとおりで、足した合計は 105,924 バイト、README を除いた全部の合計は 223,077 バイトである。

テストが当てにする形は次のとおりである。

| 見たこと | 結果 |
|---|---|
| `moov` の位置 | `fragments.m4a` の他の MP4 は `mdat` の後ろ。`fragments.m4a` は `ftyp`・`moov`・(`moof`・`mdat`)×3・`mfra` |
| `ilst` | MP4 の全部に在る。曲のタグの無い物は中身が空（8 バイト） |
| `tone.m4a` の `ilst` | ファイルの末尾に在り（10,223 バイト目から 36 バイト）、`©nam` を持つ。`moov`・`udta`・`meta`・`ilst` の大きさを増やせば、末尾に箱を足せる |
| `tone.m4a` の `mp4a` と `12 10 56 E5 00` | どちらも 1 か所 |
| 章つきの 2 つ | 音声と章の文字（`text`）の 2 トラックで、`tref` が在る。章の終わりは 0.5 秒と 0.1 秒 |
| `tags.m4a`・`tags.flac`・`tags.ogg` の画像 | 3 つとも PNG を 1 枚持つ。`tags.aiff` は ID3 の 7 項目だけ |


## 18. Windows の音の出口で鳴らした結果と、実物の曲の依頼（2027-01-01）

Windows（x64）の実機で、`flele` の公開の API だけを使う使い捨てのプログラムを走らせ、XAudio2 のデバイスで検体を鳴らした。AAC・ALAC・AIFF の 3 形式とも、最後まで鳴り、終わりの知らせが届いた。プログラムは消した。

確かめたのは、状態の位置・終わりの知らせ・`loudness` の値である。**耳では聞いていない**。深夜だったので、マスターの音量を 2 にして約 25 秒で終えた。始まりの知らせは `flele` に無いので、読み込みが済んで位置が進んだことを始まりとした。`loudness` はデバイスが無いと「無い」を返すので、値が出たことはデバイスで音を処理した証拠になる。ただし系統とマスターの音量を掛ける前の値なので、スピーカーに出た音の大きさは示さない。

1 回ずつ最後まで鳴らした結果は次のとおりである。どれも終わりの理由は `Completed` だった。時間は、位置が進んだのを最初に見てから（ファイルの先頭から約 10 ms）終わりの知らせの時刻までである。

| 検体 | 形式 | 系統 | 長さ（フレーム） | 時間（ms） | `loudness` の最大 |
|---|---|---|---|---|---|
| `tone.m4a` | AAC（M4A） | 4 つとも | 46,080（44,100 Hz） | 1,037〜1,038 | 41.43 |
| `tone.aac` | AAC（ADTS） | 4 つとも | 分からない（44,100 Hz） | 1,036〜1,039 | 41.43 |
| `alac.m4a` | ALAC | 4 つとも | 2,000（8,000 Hz） | 236〜239 | 35.38 |
| `pcm.aiff` | AIFF | 4 つとも | 2,000（8,000 Hz） | 236〜239 | 35.38 |
| `mulaw.aifc` | AIFF-C（μ-law） | BGM | 800（8,000 Hz） | 86 | 35.28 |
| `chapter-short.m4a` | AAC（章が 0.1 秒） | BGM | 23,552（44,100 Hz） | 526 | 36.36 |

`chapter-short.m4a` は、0.1 秒の章で切れずに 0.5 秒の音の終わりまで鳴った。

操作は、全体のループで鳴らしながら 1 回ずつ試した。

| 検体と系統 | ループ（1.2 秒の間の知らせ） | 一時停止と再開 | 再生速度 50 | 0.5 秒のフェードで止める |
|---|---|---|---|---|
| `tone.m4a`・BGM | 1 回 | 位置が止まり `loudness` は 0。再開で 40.56 | 位置の進みが 0.50 倍 | 音量が下がり、500 ms 後に `Stopped` |
| `tone.aac`・ボイス | 1 回 | 同じ。再開で 40.56 | 0.50 倍 | 同じ |
| `alac.m4a`・効果音 | 5 回 | 同じ。再開で 35.38 | 0.50 倍 | 同じ |
| `pcm.aiff`・環境音 | 5 回 | 同じ。再開で 35.38 | 0.50 倍 | 同じ |

`flele` の警告は 1 行も出なかった。symphonia は、M4A を開くたびに `skipped 4 bytes of junk at 0` の警告を記録に出す。M4A の先頭の 4 バイト（箱の大きさ）を飛ばして形式を見分けるためで、再生には影響しない。M4A はシークの前に開き直すので、ループで頭へ戻るたびにもこの警告が出る。

### 開発者への依頼

2027-01-01 に、iTunes か iPhone の DRM の無い曲を 2 曲、設計の「開発者に頼むこと」の文で開発者に頼んだ。文は次のとおりである。

> iTunes か iPhone で作った、DRM の無い曲を 2 曲用意してください。AAC（普通の `.m4a`）を 1 曲と、Apple Lossless を 1 曲です。曲はリポジトリに入れません。Windows の PC で鳴らして、次の 4 つを見てください。(1) 鳴ること。(2) 先頭と末尾で、音が欠けたり余分な無音が入ったりしないこと。(3) 曲の全体をループしたときのつなぎ目。(4) 曲名などのタグ。鳴らないときは、記録に出た理由の文を教えてください。

## 19. 機能の組み合わせと 2 つの CPU 向けの組み立てを確かめた結果（2027-01-01）

ホストは `x86_64-pc-windows-msvc`。どの命令も終了コードは 0 で、失敗したテストも、cargo の警告と誤りも無かった。

### テスト

表の数は「成功／失敗／無視」である。無視の 1 件は、どの形も同じ負荷のテスト（`load_of_eight_stereo_sounds_with_31_bands`）。

| 命令 | ライブラリ | `real_output_test` | 例 `novel_scene` | 文書の例 |
|---|---|---|---|---|
| `cargo test -p flele` | 664／0／1 | 3／0／0 | 3／0／0 | 2／0／0 |
| `cargo test -p flele --no-default-features` | 559／0／1 | 0／0／0 | 組み立てない（`wav` が要る） | 2／0／0 |
| `cargo test -p flele --no-default-features --features aac` | 614／0／1 | 0／0／0 | 同上 | 2／0／0 |
| `cargo test -p flele --no-default-features --features alac` | 614／0／1 | 0／0／0 | 同上 | 2／0／0 |
| `cargo test -p flele --no-default-features --features aiff` | 614／0／1 | 0／0／0 | 同上 | 2／0／0 |

### 組み立てと検査

| 命令 | 結果 |
|---|---|
| `cargo build -p flele`（x64） | 成功 |
| `cargo check -p flele --all-targets --target aarch64-pc-windows-msvc` | 成功 |
| `cargo clippy -p flele --all-targets` | 成功、警告 0 |
| `cargo fmt --all -- --check` | 成功、差分 0 |

arm64 は `cargo check` だけで、リンクと実行は確かめていない。

### 依存の木

命令は `cargo tree -p flele -e normal` で、「切る」形は `--no-default-features --features` に残りの機能を全部渡した。表の名前は、頭の `symphonia-` を省いた。

| 形 | 出た `symphonia` のクレート |
|---|---|
| 既定 | `symphonia`、bundle-flac、bundle-mp3、codec-aac、codec-adpcm、codec-alac、codec-pcm、codec-vorbis、common、core、format-isomp4、format-ogg、format-riff、metadata |
| `aac` だけを切る | 既定から codec-aac が消える |
| `alac` だけを切る | 既定から codec-alac が消える |
| `aiff` だけを切る | 既定と同じ（format-riff と codec-pcm は `wav` も使う） |
| `aac` と `alac` を切る | 既定から codec-aac、codec-alac、format-isomp4 が消える（common は `flac` と `vorbis` も使う） |
| `wav` だけを切る | 既定から codec-adpcm が消える（format-riff と codec-pcm は `aiff` が使う） |
| 全部切る | 1 つも出ない |
| `aac` だけを入れる | `symphonia`、codec-aac、common、core、format-isomp4、metadata |
| `alac` だけを入れる | `symphonia`、codec-alac、common、core、format-isomp4、metadata |
| `aiff` だけを入れる | `symphonia`、codec-pcm、core、format-riff、metadata |

切った機能だけが使うクレートは、どの形にも出なかった。

### 切った形式の `read_tags`

`tags_tests.rs` の `files_without_tags_have_no_items_and_disabled_formats_name_their_feature` が、切った形式の検体を公開の `read_tags` に渡し、種類が `Unsupported` で、文に機能の名前と `disabled` が入ることを確かめる。上の 5 つの形の全部で走って成功した。切った側を実際に通ったのは次の形である。

| 切った形式 | 通った形 |
|---|---|
| AAC（M4A と ADTS） | 全部切る、`alac` だけ、`aiff` だけ |
| ALAC | 全部切る、`aac` だけ、`aiff` だけ |
| AIFF | 全部切る、`aac` だけ、`alac` だけ |

足りない所は無かったので、テストは足していない。

### Media Foundation を呼ばないこと

コードで次を確かめた。

- `MFStartup` などの Media Foundation の関数を引くのは `reader/wma/mod.rs` だけである。`mfplat.dll` と `mfreadwrite.dll` の名前も、テストを除くとこのファイルにしか無い。
- `wma` のモジュール（`reader/mod.rs`）と `bindings_wma`（`lib.rs`）は、機能 `wma` が在るときだけ組み立てる。
- `wma::` を指すのは `reader/mod.rs` の定数 `WMA` だけで、`detect` が `WMA` を返すのは、頭が ASF の GUID のときだけである。M4A（`ftyp`）・ADTS・AIFF（`FORM`）は `SYMPHONIA` へ行く。`open` と `read_tags` はどちらもこの道を通る。
- `aac`・`alac`・`aiff` を 1 つだけ入れた形には `wma` のモジュールが無い。その形で、足した形式のテストが成功した。

## 20. 曲のタグを `meta.*` へつなぐ持ち主（2027-01-01）

2027-01-01 に `git fetch origin main` をしてから `origin/main`（`0c8795d12`）を見た。`sound-canon-tags` の実装は着地していない。

- `crates/` に `areka-sound` が無い。
- `sound-canon-tags` の `spec.json` の `phase` は `tasks-generated` で、`.kiro/specs/completed/` にも無い。

つなぐ相手が無いので、この spec ではコードを変えない。`meta.` の 8 葉へのつなぎは `sound-canon-tags` が持つ。

| 葉 | つなぐタスク（`sound-canon-tags`） |
|---|---|
| `meta.title`・`meta.artist`・`meta.albumartist`・`meta.album`・`meta.genre`・`meta.year`・`meta.track` | 12.1 |
| `meta.artwork`（画像を一時ファイルに書くことと消すことを含む） | 12.2 |

12.1 と 12.2 は「`read_tags` が在るとき」の条件つきのタスクである。`flele::read_tags` はこの spec が足したので、この spec が先に着地すれば条件に当たる。`main` へマージする前に `sound-canon-tags` が先に着地した場合は、この節の判断をやり直す。

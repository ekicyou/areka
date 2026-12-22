# ギャップ分析: flele

- 実施日: 2026-12-22（`aa38760e2`）
- 対象: `requirements.md`（16 要件・未承認）と、今あるコード・道具・外部の依存
- 調べ方: リポジトリのソースを読み、足りない事実は公式の文書と、作業木の外に置いた小さな試しのプログラムで確かめた。リポジトリのビルドと全体テストは走らせていない。
- 印: **〔測〕** は今回この機械で動かして確かめたこと、**〔読〕** はソースか公式の文書で読んだこと、**〔未〕** は確かめていないこと。

## 1. まとめ

- areka に音のコードは 0 なので、`flele` は新しいクレートとして作る（案 B）。使い回せるのは、dola の時計、`tool-bindings` の作り方、`areka-actor` の受け口の決まり（写すだけで、依存はしない）である。
- XAudio2 と `IMFSourceReader` の束縛は、今の生成器（0.103.1）でそのまま作れる〔測〕。声の終わりの通知を受ける `IXAudio2VoiceCallback` は COM でないので、関数の表を手で組む。この形で動いた〔測〕。
- 要件どうしの食い違いが 3 つ（2.9 と 6.1、4.5 と 13.3、8.4 と仮 12）、足りない受け口が 2 つ（始まりの位置を時間で渡すこと、鳴り始める前に届いた変更）、確かめ方の誤りが 1 つ（15.2 の `cargo package`）見つかった。詳細は 4 節。
- Media Foundation を普通の束縛で呼ぶと、Media Foundation の無い Windows（N エディション）では実行ファイルが起動しなくなる。2.8 を満たすには、WMA を読むときに DLL を動的に読み込む必要がある。
- 見立ては 28〜30 タスク。WMA を `flele-wma-decode` へ切り出すと 25〜26 になる。

## 2. 今あるもの

### 2.1 使い回せるもの

| 要るもの | 今あるもの | 使い方 |
|---|---|---|
| 時計（13.2） | `dola::now()`（`crates/dola/src/time/clock.rs`）。`TimePoint::as_ticks()` で `i64` の 100ns が取れる | 5.1 の選択肢を参照 |
| Windows API の束縛 | `crates/tool-bindings`。指示書 `src/flele.txt` を置き、`main.rs` の `INSTRUCTIONS` に `"flele"` を足す。両者のずれはテスト `instruction_list_matches_instruction_files` が赤にする | そのまま従う |
| 公開の API に束縛の型を出さない見張り（15.4） | `tools/bindings-api-guard.ps1`。指示書が `crates/<名前>/src/bindings.rs` を出力先にしていれば、対象に自動で入る | 直しは要らない。`-Package flele` で絞れる |
| 受け口・返事・閉じ方の決まり（12） | `areka-actor` の `run_inbox`・`ReplySender`・Close の決まり。`publish = false` なので依存できない（15.5） | 同じ形を flele の中に小さく書く |
| ログの捕捉・一時フォルダ（テスト） | `log-capture-kit`・`temp-path-kit`（`publish = false`） | `[dev-dependencies]` に `path` だけで書く。`wintf` が同じ形で公開できている |
| 第三者の一覧の生成 | `about.toml`・`about.hbs`・`tools/package.ps1` | `about.hbs` の直しが要る（3.4） |

### 2.2 従う決まり

- `publish = false # 理由` は 1 行に書く。`tools/crates-io.ps1` の判定「理由」が、公開する一覧に無い全部のクレートの `Cargo.toml` を見て、行が無ければ赤にする。この行を `[package]` の最後の行に置かない（`tech.md`。cargo-about が落ちる）。
- 束縛は生成物をコミットする。使っていない名前の警告は 0 にする。`--full`・`--sys`・`--modules` は書かない（`tech.md`）。
- 実機の検体と一時の物は、作業木の `target\` の下に置く。

## 3. 調べた結果

### 3.1 crates.io への公開（15.1〜15.3・仮 1）

`publish = true` で入れると、次の所が赤になる〔読〕。

| 入れ方 | 赤になる所 | 結果 |
|---|---|---|
| `publish = true`・`crates-io.ps1` の `$PUBLISH` に足さない | 判定「一覧」（`publishable but not in the list: flele`）。全体テストの段 `crates.io pre-publish check (package only)`、`/release` の手元の確認、公開の workflow の「公開前の確認」 | `/kiro-complete` の時点で止まる |
| `publish = true`・`$PUBLISH` に足す・crates.io に版が無い | `-Pending` が索引の 404 で失敗する（`has no version on crates.io yet`）。公開の workflow の「残りの判定」で止まる | 「鍵」と「公開」の段へ進まないので、**`dola`・`wintf`・`wintf-winmsg-executor` も出ない**。GitHub Release は既に公開された後である |

`publish = false # 理由` なら、判定「理由」だけが掛かり、`$PUBLISH` は変えなくてよい。仮 1 の答えは成り立つ。crates.io の `flele` は今も空いている（索引が 404）〔測〕。

`cargo package` の動き〔測〕（dola に依存し `publish = false` の仮の flele で試した）:

| 打ち方 | ワークスペースの版 | 結果 |
|---|---|---|
| `cargo package -p flele` | 0.3.0（crates.io の dola と同じ） | 成功。ただし組み立ての確かめは、**木の中の dola でなく crates.io の dola 0.3.0** で行われる |
| `cargo package -p flele` | 0.4.0（版上げの後・公開の前） | **失敗**（`dola = "^0.4.0"` が crates.io に無い） |
| `cargo package -p dola -p flele --offline` | 0.4.0 | 成功（組み立てまで）。木の中の dola を使う |
| `cargo publish --dry-run -p flele` | どちらでも | 失敗（`publish` が false） |

15.2 は「`cargo package -p dola -p flele`」と書かないと、着地の時期によって赤になる。dola に依存しない形なら `-p flele` だけでよい。

### 3.2 時計の決まり（13.2・仮 9）

`tech.md` の「時計の入口の決まり」は、「dola の時刻の『今』は `dola::now()` からだけ読む」「`QueryUnbiasedInterruptTimePrecise` とその系統を呼ぶのは `crates/dola/src/time/clock.rs` だけ」「機械の検査は置かず、この決まりで守る」と書いている。テストも見張りも無い〔読〕。

dola に依存したときの重さ〔測〕: dola が連れてくるのは `interpolation`・`rand`・`serde`・`thiserror`・`windows-core` で、全部が今の `Cargo.lock` に在る。**dola のために増えるクレートは 0**。`toml` は任意の機能なので引かれない。

### 3.3 束縛とコールバック（XAudio2・Media Foundation）

- 今の生成器で次が作れた〔測〕: `XAudio2CreateWithVersionInfo`・`IXAudio2`・元の voice・サブミックス・マスター・2 つのコールバック・`XAUDIO2_*` の構造体と定数・`IXAudio2Extension`・`MFCreateSourceReaderFromURL`・`IMFSourceReader`・`MFAudioFormat_Float`・`IMMDeviceEnumerator`・`IMMNotificationClient`。`X3DAudioCalculate` は無い（`flele-spatial-effects` の brief のとおり）。
- voice の型は `IUnknown` を継がず、ただのポインターの包みになる。`Drop` は何もしないので、`DestroyVoice` を呼ぶ包みを自分で書く。`Clone` できる型なので、包みの外へ出さない（二重の破棄を防ぐ）。
- `IXAudio2VoiceCallback` を `--implement` に書いても、実装用のトレイトは作られない〔測〕。`static` の関数の表（`IXAudio2VoiceCallback_Vtbl`）と、先頭にその表へのポインターを持つ `#[repr(C)]` の構造体を手で書く。指示書の `--filter` にコールバックのメソッドを 1 つずつ書かないと、表の欄が `usize` の非公開の欄になり、組み立てられない。
- `CreateMasteringVoice` は、スレッドで COM を初期化していないと `0x800401F0`（`CO_E_NOTINITIALIZED`）を返した〔測〕。音声のスレッドの初めに `CoInitializeEx` を呼ぶ。
- arm64: 上の束縛とコールバックのコードは `aarch64-pc-windows-msvc` で `cargo check` を通った〔測〕。Windows SDK の arm64 の `xaudio2.lib` に `XAudio2CreateWithVersionInfo` が在る〔測〕。実機での動きは〔未〕。
- **Media Foundation の DLL の読み込み**: `windows_core::link!` は `raw-dylib` で結ぶので、`mfplat.dll`・`mfreadwrite.dll` は起動のときに読み込まれる〔読〕。N エディションにはこの DLL が無い（Media Feature Pack で入る）ので、普通に束縛すると、flele を使う実行ファイルが起動しない。2.8 の「WMA だけを断り、ほかの形式は鳴らす」と合わない。`LoadLibraryExW`（System32 だけを探す）と `GetProcAddress` で読む必要がある。先例は `crates/areka-shiori-host/src/shiori_proxy.rs`。
- `xaudio2_9.dll` が N エディションに在るかは確かめていない〔未〕。無ければ同じ理由で起動しない。

### 3.4 symphonia とライセンス（15.6・15.7）

- 最新は 0.6.1（Rust 1.85 以上）。`default-features = false` で `wav`・`pcm`・`adpcm`・`ogg`・`vorbis`・`flac`・`mp3` を選ぶと、増えるクレートは symphonia の一族 11 個と `extended`・`num-complex`・`regex-lite` の計 14 個〔測〕。
- 今の `deny.toml` では一族の 11 個が全部断られる。`exceptions = [{ allow = ["MPL-2.0"], crate = "…" }, …]` を 11 行足すと、`cargo deny check` の 4 項目が全部通った〔測〕。`symphonia*` のような書き方は無いので、一族のクレートが増えたら行を足す。
- `about.toml` は、足さないと生成に失敗する。クレートごとの表（`[symphonia-core]` と `accepted = ["MPL-2.0"]`）を 11 個足すと生成できた〔測〕。全体の `accepted` に MPL-2.0 を足す必要は無い。
- **ソースの在りかは、今のひな型では一覧に出ない**〔測〕。`about.hbs` が名前と版しか出さないためである。`about.hbs` に `{{#if (eq id "MPL-2.0")}}` の枝を足し、`{{{crate.repository}}}` を出すと、`https://github.com/pdeljanov/Symphonia` が並んだ（cargo-about 0.9.3）。触るファイルに `about.hbs` を足す。`tools/package.ps1` も同じひな型を使うので、配布物にも効く。
- flele を areka につなぐ前でも、`--workspace` で生成するので、配布の zip の一覧に symphonia が載る。害は無い。

### 3.5 symphonia の位置とシーク（3.2・5.4・設計で決める「MP3 の余分なサンプル」）

- 位置の単位はサンプルで、MP3・Ogg とも、エンコーダーが足した先頭と末尾の余分を除いた番号になる。デコーダーが余分を切り落とす（既定で有効）〔読〕。MP3 は LAME のタグが在るときだけ余分の長さが分かる。
- `SeekMode::Accurate` は、必ず目的の位置かその前へ移る。目的の位置までの余りは、呼ぶ側が捨てる〔読〕。
- MP3 の正確なシークは、後ろへ戻るときファイルの先頭から枠を数え直す〔読〕。長い曲でループの始まりへ戻るたびに読み直しが起きる。ループの始まりの数秒分をデコード済みで持っておく形なら避けられる。
- **長さが当てにならない場合がある**: Xing・VBRI のタグが無い MP3 は、ビットレートから長さを見積もる〔読〕。見積もりが短いと、symphonia は見積もりの位置で末尾を切る。3.4・5.6・10.1 は長さが正しく分かる前提なので、扱いを決める必要がある。
- wav の ADPCM は MS と IMA の両方を読める〔読〕。
- symphonia の記録は `log` クレートに出る。`tracing` には自動では入らない。

### 3.6 XAudio2 の事実

| 項目 | 分かったこと |
|---|---|
| 再生速度の上限（5.7） | `CreateSourceVoice` の `MaxFrequencyRatio` は既定が 2.0。既定のままだと、4.0 を頼んでも**エラーにならず 2 倍で鳴る**〔測〕。4.0 を明示する。下限は 1/1024 なので 1% は足りる〔読〕。音声の周波数は 1,000〜200,000 Hz で、外のファイルは 2.7 の失敗になる |
| `SamplesPlayed`（6.3） | `Stop`→`Start` では 0 に戻らず続く〔測〕。`XAUDIO2_END_OF_STREAM` 付きのバッファが終わると 0 に戻る〔測〕ので、終わった後に読んでも最後の数は取れない。旗を付けなければ続く〔測〕。XAudio2 のループを使うと、繰り返した分も足される〔測〕 |
| ループ（3.2） | `LoopBegin`・`LoopLength` は 1 サンプル単位（12000・12345 で動いた）〔測〕。文書は「終わりより小さい」と書くが、バッファの末尾ちょうどまでの区間も受け付けた〔測〕。BGM は流しながら読む（仮 6）ので、つなぎ目は XAudio2 でなく flele が、バッファを並べて作る |
| 終わりの時刻（6.3・仮 4） | サンプルの数から先に求めた時刻と、`OnBufferEnd` の中で読んだ時刻の差は −2.4〜+6.1 ミリ秒（11 回・速度 0.7〜4 倍）〔測〕。どちらでも 10 ミリ秒に入る。処理の区切りは普通 10 ミリ秒だが、機械によって違う（`IXAudio2Extension::GetProcessingQuantum`）〔読〕 |
| 解放（12.4） | `DestroyVoice` は 0.05 ミリ秒ほどで戻った〔測〕（鳴っている voice が 1 つのとき） |
| 左右のバランス（5.8） | `SetOutputMatrix` で書く。行列を自分で渡すと、3 チャンネル以上の既定の割り振りも自分で書くことになる |
| 既定のデバイスの切り替え（11.5） | デバイス ID を渡さなければ OS が付いていく。ただし、周波数の違うデバイスへの切り替えなどで**失敗することがあり**、そのときは `XAUDIO2_E_DEVICE_INVALIDATED` が `OnCriticalError` に来る〔読〕。11.5 にも作り直しの道が要る |
| デバイスが 1 つも無くなったとき（11.2） | `OnCriticalError` が来るかを書いた文書は見つからない〔未〕。来ない場合に備え、`SamplesPlayed` が進まないことでも気付ける形がよい |
| デバイスの戻り（11.4） | XAudio2 は知らせない〔読〕。`CreateMasteringVoice` を数秒おきに試すか、`IMMNotificationClient` で受ける。Microsoft の DirectXTK も自動では気付かず、作り直しを使う側に任せている〔読〕 |

### 3.7 下流の brief が要るもの

| brief が求めること | 要件での受け先 | 判定 |
|---|---|---|
| `--volume`・`--balance`・`--rate`・一時停止・再開・止める | 2.3・5 | 足りる |
| `--seektime=90500`（ミリ秒・`play` と一緒に渡す） | 2.3 の「始まりの位置」はサンプルの番号 | **足りない**。鳴らす前は、呼び手がファイルの周波数を知らないので換算できない |
| `loop` の直後の `option` が最初の音から効く | 2.3 は一緒に渡した値だけを扱う | **足りない**。読み込みの間に届いた変更を、最初のサンプルから効かせると書かれていない |
| `load`（先読み）の後の `play` | 仮 12（一時停止で鳴らし始める） | 効果音の上限（8.4）と食い違う（4 節） |
| `play,again` で単発と声だけを止める | 5.3（番号で止める） | 足りる |
| 名前の合う最も新しい音へのフェード | 10.1（新しく鳴らした順） | 足りる |
| クロスフェードを `loop`＋`option`＋2 つの `fade` で書く | 仮 11 | 足りる。仮 11 を 1 つに限ると書けなくなる |
| 動いている音量の読み出し・終わりの値へ飛ぶ | 10.2・4.11 | 足りる |
| `\_V` の待ち | 6.1（`play` が効果音なら届く） | 足りる |

`sound-canon-tags` の brief の Approach には「再生の土台は Media Foundation」が残っているが、同じ brief の 2026-12-19 の申し送りが `flele` に置き換えている。食い違いではない。

## 4. 要件の誤り・食い違い・足りない所

| 番号 | 要件 | 内容 | 直し方の候補 |
|---|---|---|---|
| ギャップ 1 | 2.9 と 6.1 | 2.9 は、続きを読めなくなった音に「失敗」の終わりの通知を出す。6.1 は、通知をボイスとループしない効果音に限る。流しながら読むのは BGM と環境音（2.5）なので、2.9 が起きる音のほとんどが 6.1 の対象から外れる。2.7 の BGM の読み込みの失敗も、知らせる口が決まらない | 全部の音に 1 回だけ通知する（呼び手が要らないものを捨てる）か、失敗だけは全部の音に通知する |
| ギャップ 2 | 4.5・4.6 と 13.3 | 13.3 は、過去の命令の時刻から始まっていたものとして続ける。読み込みに時間が掛かるので、最初のサンプルはいつも命令の時刻より後になり、音量は 0% より大きい。4.5 の「最初のサンプルを 0% で鳴らし」と両立しない | 4.5 を「命令の時刻に 0% で、鳴り始めはその時刻の値」に直すか、フェードインだけは鳴り始めから数える（クロスフェードの 2 曲の進みがずれる） |
| ギャップ 3 | 8.3・8.4 と仮 12 | 先読み（一時停止で始めた効果音）が 32 の枠を使い、しかも最も古いので最初に止められる。後で再開しても鳴らない | 一時停止の音を数えない・止めない、または枠の数え方を「今鳴っている音」と書く |
| ギャップ 4 | 2.3・5.4（語「位置」） | 位置がサンプルの番号だけなので、鳴らし始めに時間で位置を渡せない（3.7） | 時間（100ns）でも渡せるようにし、flele がファイルの周波数で換算する |
| ギャップ 5 | 2.3・12.2 | 読み込みの間に届いた音量などの変更を、最初のサンプルから効かせると書かれていない（3.7） | 2.3 か 5 に 1 項足す |
| ギャップ 6 | 15.2 | `cargo package` で flele だけを包むと、dola に依存する場合、版上げの後に失敗する（3.1） | 「`cargo package -p dola -p flele`」と書く |
| ギャップ 7 | 2.8 | 普通の束縛では満たせない（3.3）。要件は正しく、設計への縛りになる | 設計で動的な読み込みにする |
| ギャップ 8 | 3.4・5.6・10.1 | 長さが分からない、または見積もりだけの音声（3.5）の扱いが無い | 長さを「分からない」と返せる形にし、区間の終わりに届く前にファイルが終わったら 2.9 の失敗にする |
| ギャップ 9 | 10.1 | 読み込みの途中の音は、周波数・長さがまだ分からない。何を返すかが無い | 「読み込み中」を状態に足す |
| ギャップ 10 | 6.3 | 「本当の時刻」の決め方が無く、テストで比べる相手が決まらない | 「最後のバッファの処理を終えた通知（`OnBufferEnd`）の時刻」を基準にする、または基準を設計に任せる |
| ギャップ 11 | 15.6・15.7 | 触るファイルに `about.hbs` が無い（3.4） | 15.7 に足す |

実現できない要件は無い。11.2・11.4・11.5 は、文書だけでは確かめきれず、実機で抜き差しして確かめる必要がある。

## 5. 要件ごとの対応

「無い」は新しく作るもの、「縛り」は今ある決まりや外の仕様に従うもの、「不明」は調べが残るもの。

| 要件 | 使うもの | 状態 |
|---|---|---|
| 1 系統とマスター | サブミックス 4 つとマスターの `SetVolume` | 無い |
| 2 読み込み | symphonia・`IMFSourceReader` | 無い・縛り（ギャップ 1・4・5・7） |
| 3 ループの区間 | 流し込みの側でつなぐ | 無い・不明（MP3 の戻りの速さ・長さ） |
| 4 フェード | 時刻から値を出す計算と `SetVolume` | 無い（ギャップ 2） |
| 5 音ごとの操作 | `Start`・`Stop`・`SetFrequencyRatio`・`SetOutputMatrix` | 無い・縛り（上限 4.0 の明示） |
| 6 終わりの通知 | サンプルの数か `OnBufferEnd` | 無い（ギャップ 1・10） |
| 7 ダッキング | BGM のサブミックスに掛ける割合 | 無い |
| 8・9 効果音・環境音 | 音の一覧と上限 | 無い（ギャップ 3） |
| 10 状態の読み出し | 返事の口 | 無い（ギャップ 8・9） |
| 11 デバイス | `OnCriticalError`・作り直し・無音の進み | 無い・不明（全部のデバイスを失ったとき） |
| 12 受け渡しと解放 | `areka-actor` の決まりの写し・RAII | 無い・縛り（壊す順・コールバックの中で壊せない） |
| 13 時刻 | `dola::now()` | 在る（選択は 5.1） |
| 14 サンプル・README | — | 無い |
| 15 公開・依存 | `crates-io.ps1`・`deny.toml`・`about.toml`・`about.hbs` | 縛り（ギャップ 6・11） |
| 16 テスト | 出力の差し替え・時刻の注入 | 無い・不明（検体の作り方） |

### 5.1 時計の選択肢（仮 9）

| 案 | 良い点 | 悪い点 |
|---|---|---|
| ア: dola に依存し `dola::now()` を読む | 増えるクレートは 0。`tech.md` の決まりを変えない。同じ値になることが作りで決まる | 包むときに dola も並べる（3.1）。公開は dola の後になる |
| イ: flele も同じ関数を呼び、`tech.md` の決まりに例外を書く | flele だけで包める | 時計を読む所が 2 つになる。機械の検査が無いので、決まりが弱くなる |
| ウ: 時計を呼び手が渡す | dola にも Windows の時計にも依存しない。16.1 の時刻の注入と同じ口で済む | 13.2 を守る責任が呼び手へ移る。サンプルと crates.io の利用者も時計を書く |

アとウは両立する（中では時刻を外から渡し、既定の時計に `dola::now()` を使う）。

## 6. 作り方の選択肢

| 案 | 内容 | 良い点 | 悪い点 |
|---|---|---|---|
| A: 今あるクレートを広げる | `wintf` か `areka-runtime` に音を足す | クレートが増えない | 公開クレートにできない、または wintf に音の依存が入る。brief の決めと合わない |
| B: 新しいクレート 1 つ | `flele` に、出力の包み・デコード・系統の働き・公開の API を分けて置く | 今あるクレートのソースに触らない。単独で試せる | 受け口の決まりを写す分が増える |
| C: B から WMA を切り出す | 読み手を差し替えられる形で B を作り、WMA だけ `flele-wma-decode` が足す | 25〜26 タスクに収まる。DLL の動的な読み込みと WMA の検体を後へ回せる | 正典の wma の約束を守る時期が、次の spec まで延びる |

B を土台にし、C に切り替えるかはタスクの段の数で決める形（要件の「着手と着地の条件」のとおり）が、今の決めと合う。

### 規模とリスク

- **規模: L**（28〜30 タスク）。内訳の見立て: クレートの土台と依存とライセンス 2・束縛と RAII の包み 2・出力の差し替えと偽物 1・公開の型と受け口と閉じ方 2・symphonia の読み手とシーク 3・WMA の読み手 3〜4・流し込みとループ 2・メモリ読み 1・音ごとの操作 2・フェードとクロスフェード 2・ダッキング 1・終わりの通知 1・上限と環境音 1・状態の読み出し 1・無音の続行と作り直し 2・検体 1・サンプルと README 1〜2。上限 30 に収まる見込みだが、余りは小さい。WMA を切り出すと 25〜26。
- **リスク: 中**。XAudio2 の基本の動きは今回確かめた。残る不明は、デバイスを全部失ったときの動きと、N エディションと arm64 の実機である。

## 7. 並走しているブランチの影響

- `claude/kiro-start-readme-viewer-11c1fd`: `Cargo.lock` に 18 行（`pulldown-cmark`・`unicase`）、`THIRD-PARTY-NOTICES.md` に 63 行の差分。根の `Cargo.toml`・`deny.toml`・`about.toml`・`about.hbs`・`tool-bindings` には触らない。flele も同じ 2 つのファイルを変えるので、15.9 の順（着地と取り込みの後に依存を足す）は必要である。`main` にはまだ入っていない。
- `claude/steering-sync-2026-12-22`: `tech.md` は 6 行の追加と 3 行の削除（依存の一覧の `tracing`・`shiori4_host`・`async-executor` の行と、決まりの節の 2 行）、`structure.md` は一覧への数行の追加。flele の要件が頼る「時計の入口の決まり」「束縛」「crates.io への公開」の節は変わらない。要件への影響は無い。flele が `tech.md` の依存の一覧と `structure.md` に行を足すとき、近い行で競合しうるので、`main` を取り込んでから書く。
- `claude/kiro-start-window-snap-other-windows-64c9b2`: `wintf.txt` と `pilot.dev.txt` だけで、`main.rs` の `INSTRUCTIONS` には触らない。
- `claude/kiro-start-balloon-append-tags-f3ee44`: dola の `cue/` を変えるが、時計には触らない。

## 8. 設計へ持ち越す調べ

1. 音声のデバイスを全部失ったとき、`OnCriticalError` が来るか、`SamplesPlayed` が止まるか（実機でデバイスを無効にして確かめる）。
2. `xaudio2_9.dll` が N エディションに在るか。
3. Ogg Vorbis の検体の作り方。この機械に `ffmpeg` と `oggenc` は無い〔測〕。WMA は Media Foundation のエンコーダーで作れる見込み〔読〕。道具を取り寄せるなら開発者の承認が要る。
4. `opt-level = 'z'` の本番の設定で、デコードの速さが足りるか（`Cargo.toml` の `[profile.release]`）。
5. MP3 のループの戻りに掛かる時間と、始まりの分をデコード済みで持つかどうか。
6. バッファの大きさと数（流し込みが途切れない量）。シークと停止の反応の速さとの兼ね合い。

### 設計で決めること（要件の答えは変わらない）

1. スレッドの間の受け口の形（`areka-actor` の決まりを flele の中にどう写すか）。
2. デバイスの喪失と戻りに気付く方法（`OnCriticalError`・`SamplesPlayed` の停止・数秒おきの試し・`IMMNotificationClient`）。11.5 の切り替えに失敗したときの作り直しも同じ道にする。
3. MP3 の先頭の余分なサンプルの扱いと、ループの始まりへ戻る読み直しの避け方（3.5）。
4. 3 チャンネル以上の音声の左右への割り振り（3.6 の `SetOutputMatrix`）。
5. WMA を読む DLL の動的な読み込み（ギャップ 7）。
6. `MaxFrequencyRatio` に 4.0 を明示すること（3.6）。
7. 長さが見積もりしか無い音声で、見積もりの位置で末尾が切れるのを避ける方法（3.5）。
8. symphonia の `log` の記録を `tracing` に渡すかどうか。

## 9. 要件討議へ渡す論点

> ギャップ 2・5・8・9・11 は、brief の決めと下流の spec の求めだけで答えが決まるので、討議の前に要件へ直した（4.5・2.10・3.6・10.6・10.7・15.6）。

1. 終わりの通知を全部の音に出すか（ギャップ 1・仮 10）。
2. フェードインとクロスフェードの始まりを、命令の時刻と鳴り始めのどちらから数えるか（ギャップ 2）。
3. 一時停止・先読みの音を、効果音の上限に数えるか（ギャップ 3・仮 7・仮 12）。
4. 位置を時間でも渡せるようにするか（ギャップ 4）。
5. 鳴り始める前に届いた変更を最初のサンプルから効かせると書くか（ギャップ 5）。
6. 長さの分からない音声と、読み込み中の音の状態をどう返すか（ギャップ 8・9）。
7. 時計を dola から読むか（仮 9・5.1）。アを選ぶなら 15.2 を `-p dola -p flele` に直す（ギャップ 6）。
8. 終わりの時刻の基準（ギャップ 10・仮 4）。仮 4 の理由のうち「スレッドの遅れが入る」は、コールバックの中で時計を読めば当たらない。どちらの方法も 10 ミリ秒に入った。
9. デバイスの抜き差しを、どこまで実機で確かめたら完了とするか。
10. WMA をこの spec に入れたままにするか。動的な読み込みと検体の分で、3〜4 タスクを使う。
11. ソースの在りかを出すために `about.hbs` を変えてよいか（ギャップ 11）。

## 出典

- [XAUDIO2_VOICE_STATE](https://learn.microsoft.com/en-us/windows/win32/api/xaudio2/ns-xaudio2-xaudio2_voice_state)・[XAUDIO2_BUFFER](https://learn.microsoft.com/en-us/windows/win32/api/xaudio2/ns-xaudio2-xaudio2_buffer)・[CreateSourceVoice](https://learn.microsoft.com/en-us/windows/win32/api/xaudio2/nf-xaudio2-ixaudio2-createsourcevoice)・[CreateMasteringVoice](https://learn.microsoft.com/en-us/windows/win32/api/xaudio2/nf-xaudio2-ixaudio2-createmasteringvoice)
- [XAudio 2.9 の再配布版の案内](https://learn.microsoft.com/en-us/windows/win32/xaudio2/xaudio2-redistributable)（既定のデバイスの切り替えの失敗・処理の区切り）
- [DirectXTK の AudioEngine.cpp](https://raw.githubusercontent.com/microsoft/DirectXTK/main/Audio/AudioEngine.cpp)
- [Media Foundation が読める形式](https://learn.microsoft.com/en-us/windows/win32/medfound/supported-media-formats-in-media-foundation)・[Windows N の Media Feature Pack](https://support.microsoft.com/windows/media-feature-pack-for-windows-n-8622b390-4ce6-43c9-9b42-549e5328e407)
- ukadoc「sound play/load/option のオプション」（`--volume`・`--balance`・`--rate`・`--seektime`）
- symphonia 0.6.1 のソース（`symphonia-core/src/formats/mod.rs`・`symphonia-bundle-mp3/src/demuxer.rs`・`symphonia-format-ogg/src/logical.rs`）

## 追記: 要件の見直し（2026-12-23）

この分析の後に、要件を見直した。上の節の要件の番号は、分析した時点（`aa38760e2`）のものである。

- 番号が変わった所: 4.6（クロスフェード専用の命令）は「同じ命令の時刻のフェードの組」に替わった。6.1 は「どの音にも終わりの知らせを 1 回」に替わった。8.3〜8.5 は「鳴っている数で数える」に替わり、8.6・8.7 を足した。Requirement 17（切り替えで雑音を出さない）と 18（音が無い間は出力を止める）を足した。仮 1〜16 の印は、議 1〜17 に付け替えた。
- 4 節のギャップの行き先: 1 → 議 10、2 → 4.5（直した）、3 → 議 8、4 → 議 5、5 → 2.10（直した）、6 → 議 14、7 → 設計、8・9 → 3.6・10.6・10.7（直した）、10 → 議 11、11 → 15.6（直した）。
- 見直しで足した所のうち、この分析が調べていないもの:
  - 無音でも動いている音声のストリームは、Windows の自動スリープを止める〔読〕（利用者の報告と道具の説明で読んだ。XAudio2 を始めたままにしたときに同じことが起きるかは〔未〕）。Requirement 18 は、設計の段で `powercfg /requests` を使って測る。
  - XAudio2 の `SetVolume` は、次の音声の処理の区切りで効く〔読〕。切り替えを XAudio2 が自分でなめらかにするかは〔未〕。Requirement 17 を自前で作る範囲は、設計の段で測って決める。
  - symphonia 0.6.1 の機能の一覧に Opus は無く、`aac`・`isomp4` は在る〔測〕（`cargo info symphonia@0.6.1`）。
  - Ogg Vorbis と FLAC のコメントを symphonia から読む口は〔未〕。Requirement 3.7 は、設計の段で確かめる。
  - 正典のイベント `OnSoundLoop`（ループの頭へ戻るときに出る）・`OnSoundError`（エラーの番号と文を運ぶ）と、`--seektime` の頭の `@`（今の位置からの差）は、ukadoc で読んだ〔読〕。
- 規模: 足した分（Requirement 17・18・3.7・6.7 ほか）と、減らした分（全部読む読み方・クロスフェード専用の命令）を合わせると、見立ては 29〜31 タスクになる。30 を超えたら、決めどおり WMA を切り出す。


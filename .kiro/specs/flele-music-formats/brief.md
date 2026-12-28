# Brief: flele-music-formats

> サウンドのサブシステム flele に、音楽プレイヤーとして使える一般的な音声の形式を足す。`flele` の芯が読む 5 形式（wav・Ogg Vorbis・FLAC・MP3・WMA）の後に、iPod／iPhone の曲で使われる形式などを読めるようにする。名前の作法は `flele` の brief の「名前」の節に従う。

## Problem

- **開発者**（2026-12-23・`flele` の要件の討議）: 「最終的には音楽プレイヤーとして使える一般的な対応形式は欲しい。ipod/iphoneは意識してね。iphone対応を考えると足りないが、今やるほどではないと考えるなら起票せよ」「SSPはやりすぎてるところがあるので無理に追従する必要はない」。
- **利用者とゴーストの作者**: iTunes や iPhone で貯めた曲（`.m4a`）を、ゴーストの音楽プレイヤーの機能で鳴らしたい。`flele` の芯の 5 形式だけでは `.m4a` が「形式を読めない」の失敗になる。

## Current State

- 音を鳴らすクレートは `flele`（`crates/flele`・2026-12-23 着地・✅ `.kiro/specs/completed/flele/`）。areka からはまだ呼んでいない（つなぐのは `sound-canon-tags`）。
- `flele` の芯は wav・Ogg Vorbis・FLAC・MP3 の 4 形式で着地済み。WMA も `flele-wma-decode` で着地済み。読み手は symphonia（wav・Ogg Vorbis・FLAC・MP3）と Media Foundation の `IMFSourceReader`（WMA だけ）。
- `flele` は、形式ごとの読み手を公開の API から切り離し、形式を足しても呼び手の口を変えないと決めている。読めない形式は、終わりの知らせを「失敗（形式を読めない）」で出す。この spec はその上に読み手を足す。着手の前に、着地した `flele` の要件で 2 つの決まりを確かめ直す。
- 調べた事実（2026-12-23）:
  - symphonia 0.6.1 の機能の一覧（`cargo info symphonia@0.6.1`）に `aac`・`alac`・`isomp4`・`aiff`・`caf`・`mkv` が在る。Opus は無い。
  - symphonia のライセンスは MPL-2.0。`flele` は `deny.toml` と `about.toml` に、クレートごとの例外を足す。symphonia の一族のクレートが増えると、例外の行も増える。
  - 正典（ukadoc）の `\_v` は wave・mp3・wma を挙げる。SSP が再生できる形式の一覧は、ukadoc と SSP のヘルプの写しには見つからなかった。SSP の実機では測っていない。
  - ukadoc のタグ読みの記述（SAORI `internal_file.MediaInfo`・プロパティ `meta.*` の注記）には、MP3・FLAC・Ogg Vorbis・Opus・WAV・AVI・MP4・WMA・MKV／WebM が出る。MIDI と音楽 CD にも触れている。
  - Media Foundation は Windows 11 の標準で AAC を読める（`flele` の brief の調べ）。N エディションは Media Feature Pack を入れるまで Media Foundation が無い。

## 決め

開発者が決めたこと（2026-12-23）。

- 最終的に、音楽プレイヤーとして使える一般的な形式を読めるようにする。
- iPod／iPhone の曲を意識する。
- SSP の対応形式には無理に合わせない。
- `flele` の芯には入れず、別の spec にする（この spec）。
- 足す形式は、形式ごとの Cargo の機能（feature）として足す。`flele` の要件で決まった形にそろえる。`flele` の読める形式は、形式ごとの機能（`wav`・`vorbis`・`flac`・`mp3`・`wma`）で入り切りでき、既定は 5 つ全部。切った形式のファイルは「形式を読めない」の失敗になる。

## 提案（未決）

起票のときの案。どれも決まっていない。要件の段で議題にする。

1. **対象の形式**: AAC（`.m4a`・`.aac`）・Apple Lossless（ALAC・`.m4a`）・AIFF・Opus の 4 つ。
2. **外す形式**: MIDI は音源が要るので外す。
3. **DRM つきのファイル**（`.m4p`・Apple Music のダウンロード）: 読めないので、「形式を読めない」の失敗にする。
4. **読み手**: 次の 2 案を要件の段で測って選ぶ。
   - 案 A: symphonia の機能を足す（`aac`・`alac`・`isomp4`・`aiff`・`caf`）。Ogg Vorbis と同じ読み手に乗り、N エディションでも読める。`deny.toml` と `about.toml` の例外の行が増える。
   - 案 B: Media Foundation（`IMFSourceReader`）で読む。WMA の読み手と同じ道に乗り、新しい依存は増えない。N エディションでは読めない。`flele` から WMA の読み取りが `flele-wma-decode` へ切り出されたときは、その後に取る。
5. **タグの読み出し**（曲名・歌手名など）: 正典のプロパティ `currentghost.sound(…).meta.*` と SAORI `internal_file.MediaInfo` は、今は受け先の spec が無い（`sound-canon-tags` は `meta.*` をまだ読まないと決めている）。この spec に入れるか、別に起票するかを議題にする。
6. **区分と版**: 区分は A（開発者が起票を頼んだ）。版には縛らず、`flele` の後ならいつでも取れる。
7. **規模**: S〜M（5〜10 タスク）。読み手の案とタグの読み出しの扱いで変わるので、要件の段で測り直す。
8. **既定の機能**: 足す形式を `flele` の既定の機能に入れるかどうか。入れると、使い手が何もしなくても MPL-2.0 の依存が増える。入れないと、areka の側で機能を明示して有効にする。

## Desired Outcome

- iTunes と iPhone で作った DRM の無い曲（`.m4a` の AAC と ALAC）を、`flele` の 4 系統のどれでも鳴らせる。
- 足した形式でも、`flele` の芯の働き（ループの区間・フェード・シーク・再生速度・一時停止・終わりの知らせ）が 5 形式と同じに動く。
- 形式を足しても、`flele` の呼び手の口は変わらない。足した形式は、Cargo の機能で入り切りできる。
- 読めないファイル（DRM つき・対象の外の形式・壊れたファイル）は、「形式を読めない」の失敗で終わりを知らせ、記録を 1 行残す。areka は落ちずに続く。
- `crates/flele/README.md` の形式の表に、足した形式と読めないもの（DRM つき・MIDI）が載っている。

## Approach

- 読み手は「提案（未決）」の 4 の 2 案から、要件の段で測って選ぶ。測るのは「要件の段で確かめること」の 1 と 2。
- 形式ごとの読み手を足すだけにし、`flele` の公開の API と系統の働きは変えない。
- 検体は、ライセンスを持ち込まないように合成した音を、テストの中か道具で各形式に書き出して作る。書き出す手段が無い形式は、要件の段で検体の出どころを決める。

## Scope

- **In**:
  - 足す形式の読み手（対象は「提案（未決）」の 1 を要件の段で決める）
  - 読めないファイルの失敗の経路（DRM つき・対象の外の形式）
  - 検体とテスト（形式ごとに、読めること・長さ・シーク・ループの区間）
  - `crates/flele/README.md` の形式の表
  - 新しい依存を足すときの `deny.toml`・`about.toml`・`THIRD-PARTY-NOTICES.md`・`tech.md` の依存の一覧
- **Out**:
  - `flele` の芯の 5 形式と、WMA の読み取り（`flele`・切り出されたときは `flele-wma-decode`）
  - 正典の音のタグとプロパティ（`sound-canon-tags`）
  - OS の「再生中のメディア」を読むこと（`now-playing-events`）
  - 定位とエフェクト（`flele-spatial-effects`）
  - 音楽 CD・動画の音・MIDI
  - DRM を解くこと
  - 曲の一覧・プレイリスト・ライブラリの管理（ゴーストと SHIORI の持ち物）

## 要件の段で確かめること

確かめていないこと。答えで読み手と範囲が変わる。

1. symphonia の AAC のデコーダーが HE-AAC（SBR・PS）を読めるか。
2. Windows 11 の Media Foundation が ALAC と HE-AAC を読めるか。N エディションと arm64 でどうか。
3. AAC の先頭と末尾の余分なサンプル（iTunes の `iTunSMPB`）を、ループの区間と曲の長さでどう扱うか。
4. iPhone の録音（ボイスメモ）と着信音（`.m4r`）を対象に入れるか。
5. Opus を読めるクレートが在るか。在るなら、そのライセンス。
6. SSP が実際に再生できる形式（実機で測るかどうかも含む。SSP には無理に合わせない決めなので、測らなくてもよい）。

## Boundary Candidates

- 入れ物の読み手（MP4／M4A・AIFF・CAF・Ogg の Opus）。
- デコーダー（AAC・ALAC・Opus）。
- 読めないファイルの見分け（DRM つきの印・対象の外の形式）。
- タグの読み出し（「提案（未決）」の 5 でこの spec に入れると決めたときだけ）。

## Out of Boundary

- `flele` の公開の API の形と、系統の働き（`flele`）。
- 拡張子とタグをどの系統に入れるか（`sound-canon-tags`）。
- 相対パスの解き方（`areka_sakura::talk_path::resolve`）。

## Upstream / Downstream

- **Upstream**: `flele`。Media Foundation で読む案を選んだときは `flele-wma-decode`（`flele` から切り出されたとき）。
- **Downstream**: なし。タグの読み出しを別に起票したときは、その spec がこの spec の入れ物の読み手を使う。

## Existing Spec Touchpoints

- **Extends**: `flele`（読み手を足す。新しいクレート `flele` の中だけを触る）。
- **Adjacent**: `sound-canon-tags`（正典の音のタグとプロパティ・`meta.*` はまだ読まない決め）・`now-playing-events`（OS の「再生中のメディア」を読む別物）・`flele-spatial-effects`（同じクレートを触るので、同じウェーブに置かない）。

## Constraints

- 区分・版・規模は「提案（未決）」の 6 と 7。
- 触る場所の見立て: `crates/flele/`（読み手・検体・README の形式の表）・根の `Cargo.toml`・`Cargo.lock`・`deny.toml`・`about.toml`・`THIRD-PARTY-NOTICES.md`（生成物）・`.kiro/steering/tech.md`。Media Foundation を使うなら `crates/tool-bindings/src/flele.txt`。
- 新しい依存を足すと `Cargo.lock` の席を取る。同じ席を取る spec とは同じウェーブに置かない。
- 新しい依存と `deny.toml` の例外は、`tech.md` の依存の一覧に承認の日付と一緒に書く。外部のクレートはフォークも `[patch]` もせず、そのまま使う。
- Windows 11 だけ。ターゲットは x64 と arm64。
- デコードは音声のスレッドのコールバックの中で行わない（`flele` の決まり）。
- 失敗の経路は `warn!` か `error!` を 1 行残し、黙って飛ばさない。メッセージボックスは出さない。panic しない。
- 要件定義のモデル: Opus（`flele` が決めた読み手の口に乗り、新しい境界や並行の保証を作らない）。

## 申し送り（flele-wma-decode より）

- **変わった事実**: WMA の読み手は `crates/flele/src/reader/wma/` に在る。DLL を使うときに読む仕組み・Media Foundation の起動と停止・ファイルを渡すストリームは、ここに在る。共通の層は作っていない。
- **Media Foundation で読む案を選ぶときに要る論点**:
  - 1 度でも読んだ読み手で位置を移すと、次の `ReadSample` が返らなくなることがある。WMA では、シークのたびに読み手を作り直し、何も読まないうちに移している。ほかの形式でも同じかを測る。
  - 途中で切れた ASF を、同じプロセスのほかの読み手と同時に読むと、不規則に 0x80070057 が返った。ヘッダーの大きさを実際の大きさに直して見せて止めた。ほかの入れ物の切れたファイルも、同時に読んで測る。
  - WMA では、着いた位置を 512 の倍数に丸めて確かめている。この性質は WMA で測ったもので、ほかの形式には使えない。
- **参照先**: `.kiro/specs/completed/flele-wma-decode/design.md` の「シーク」「FileStream」「Risks」と、同じフォルダの `research.md`。

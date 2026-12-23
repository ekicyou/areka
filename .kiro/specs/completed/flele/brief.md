# Brief: flele

> サウンドのサブシステム **flele（ふるる）** の芯。ミキシングと再生の土台を XAudio2 で作り、BGM・ボイス・効果音・環境音の 4 系統とマスターを areka が持つ。定位とエフェクトは `flele-spatial-effects` が持つ。

## Problem

- **開発者**（2026-12-19 `/kiro-discovery`）: 「サウンドエンジン積んでないよね？」「arekaにノベルゲーム用のサウンドエンジンを追加してください」。第一の目的は「サウンドノベルゲームを実現するのに十分な表現力があること」。
- **ゲームとゴーストの作者**: BGM のイントロからループへのつなぎ、フェードとクロスフェード、ボイスの再生中に BGM を下げるダッキング、効果音の重ね、環境音の重ねと場面転換を書きたい。今の areka は音を 1 つも鳴らせない。

## Current State

起票のときの実測（main `1bdfd4a89`）:

- 音を鳴らすコードとクレートは 0（rodio・cpal・symphonia・PlaySound・Media Foundation・XAudio2 のどれも無い）。`\_v`・`\_V`・`\8` は字句解析で見分けるだけ。
- 既に起票してある音の spec は 2 本で、どちらも未着手: `sound-canon-tags`（正典の音のタグとプロパティ・再生の土台は Media Foundation と書いてある）と `sound-fade-directive`（曲のフェード `\![play,sound,fade,…]`）。この spec はその 2 本の下に入る土台になる。
- Windows API は `windows` クレートを使わず、`crates/tool-bindings` がクレートごとに束縛（`crates/<名前>/src/bindings.rs`）を作る（`tech.md`）。束縛の型は公開の API に出さない（`tools/bindings-api-guard.ps1` が確かめる）。
- スレッドの受け渡しは `areka-actor` の決まり（`std::sync::mpsc` の受け口を 1 つ・`XxxMsg` の enum に Close を含める・返事は `ReplySender`・失敗は `tracing` に記録して受け続ける・crossbeam と bounded の queue は開発者の承認が要る）。結果は合図の受け手（cue sink）が送り、bevy の World の側で毎フレーム `try_iter` で受ける（例: `crates/areka-runtime/src/reload_cue.rs`）。
- 調べた事実（2026-12-19）:
  - `windows-bindgen` 0.101 のメタデータには `IXAudio2`・各 voice・`IXAudio2VoiceCallback`／`IXAudio2EngineCallback`・`XAUDIO2_*`・`XAudio2CreateWithVersionInfo` が入っている。
  - XAudio2 の voice は COM でなく、`DestroyVoice` を呼ばないと解放されない。壊す順は元の voice → サブミックス → マスター。コールバックの中から壊せない。`DestroyVoice` は音声のスレッドが一区切りするまで待つ。
  - コールバックは音声の処理のスレッドで走る。その間は音が作られないので、待つ処理・ファイルの読み書き・重い計算をしない（目安 1 ms 未満）。
  - 既定のデバイスが無いと `CreateMasteringVoice` が `ERROR_NOT_FOUND` を返す。デバイス ID を渡さなければ、既定のデバイスの切り替えと抜き差しに OS が付いていく。ID を指定したときは `OnCriticalError` が来て、`IXAudio2` を作り直すしかない。
  - symphonia（0.6.1・MPL-2.0）は wav（PCM・ADPCM）・Ogg Vorbis・FLAC・MP3（`mp3` の機能を明示で有効にする）を読める。WMA は読めない。
  - Media Foundation（`IMFSourceReader`）は Windows 11 の標準で wav・mp3・wma・FLAC・AAC を読める。Ogg Vorbis はストアの拡張が無いと読めない。N エディションは Media Feature Pack を入れるまで Media Foundation が無い。
  - `deny.toml` の許可リストに MPL-2.0 は無い。改変せずにリンクするだけなら MIT の配布物に入れられる（Mozilla の MPL FAQ Q8）。求められるのはソースの在りかを告げることだけ（MPL 2.0 §3.2）。

## Desired Outcome

- 新しいクレート `flele` が、4 系統（BGM・ボイス・効果音・環境音）とマスターを XAudio2 のサブミックスで組み、それぞれに音量とミュートを持つ。
- BGM はイントロからループの区間へつながり（ループの区間はサンプル単位で指定）、フェードイン・フェードアウト・クロスフェードができる。
- ボイスは終わった時刻を dola の台本の時計の上で正確に知らせる。ボイスが鳴っている間は BGM が自動で下がり（ダッキング）、終われば戻る。
- 効果音はワンショットで、同時に鳴らせる数に上限がある。ループする効果音も鳴らせる。
- 環境音はループし、何本も重ねられ、フェードで場面を切り替えられる。
- 正典の音のタグが要る操作（一時停止・再開・シーク・再生速度・左右のバランス・音量の変更）を、音 1 つごとに受けられる。
- 今どの系統で何を、どの位置・音量・フェードの途中で鳴らしているかを読み出せる（保存と読込で BGM と環境音を戻すための口）。
- voice とバッファの解放が漏れない（RAII の包み・壊す順を型で守る）。
- 音声のデバイスが無くても、デバイスを失っても、areka は落ちずに無音で続け、記録を 1 行残す。デバイスが戻れば鳴り始める。
- 動作確認のサンプル（`cargo run -p flele --example …`）で「BGM を鳴らす → ボイスを鳴らすと BGM が下がる → ボイスが終わると戻る → BGM をフェードアウト」が確かめられる。
- `crates/flele/README.md` に命名の由来とオマージュの表記がある。

## Approach

- **束縛**: thindx-xaudio2 のような包みのクレートは使わず、自前の束縛で Windows API を直接呼ぶ（開発者の「`windows` クレートのバインディングを直接使う」は、移行で `windows` クレートを外した今の形に読み替えた）。XAudio2 本体は `tool-bindings` の `flele.txt` で作る。
- **デコード**: symphonia を主に使い（wav・Ogg Vorbis・FLAC・MP3）、WMA だけ Media Foundation の `IMFSourceReader` で読む。`deny.toml` には MPL-2.0 を symphonia の一族に限って許す例外を足し、`THIRD-PARTY-NOTICES.md` にソースの在りかを書く。Media Foundation だけにすると Ogg Vorbis（ノベルの BGM で最も多い形式）が鳴らず、symphonia だけにすると正典の wma の約束が守れない。
- **公開クレート**: dola・wintf と同じく crates.io での公開（`publish = true`）を目指す。使い手は当面開発者だけで、破壊的な変更は気にしない（dola と同じ方針）。flele は areka を知らない。さくらスクリプト・合図の受け手（cue sink）・相対パス・ゴーストの席は持たず、areka の内部のクレート（`publish = false` のもの。`areka-actor` も含む）に依存しない。依存してよいのは公開クレート（`dola`・`windows-core` ほか）だけ。
- **スレッド**: flele が自分の音声のスレッドを持ち、XAudio2 はそのスレッドが持つ。受け口は `areka-actor` と同じ流儀（`std::sync::mpsc` の受け口を 1 つ・Close を含む `XxxMsg` の enum・返事の口・失敗は `tracing` に記録して受け続ける）を flele の中に自前で持つ。XAudio2 のコールバックは印を立てるか送るだけにし、待たない。
- **areka との接続**: areka の側の接続（合図の受け手・actor で包むか・World への届け方）は `sound-canon-tags` が持つ。
- **時刻**: 時刻と時間の長さは dola と同じ単位（`i64` の 100ns）で受け渡す。dola の型（`TimePoint` など）は参照しない。数の値がそのまま dola の時刻と比べられるように、時計の元も dola と同じ OS の割り込みの時刻（`QueryUnbiasedInterruptTimePrecise`）にする。時間の考え方（時計の元・単位・丸め）は dola のものを受け継ぐ。フェード・ダッキング・ボイスの終わりの時刻は、命令の時刻から数えて正確に受け渡す。`dola` に依存するかどうかは設計の段の議題に残す（開発者の見立ては「普通に dola に依存すれば」）。
- **フェードの形**: フェード・クロスフェード・ダッキングの音量の変化は等速だけにし、イージングは持たない。音量を振幅で等速に動かすか、dB で等速に動かすかは要件の段で決める。

## Scope

- **In**:
  - クレート `flele` と束縛
  - 4 系統とマスターのサブミックス・音量・ミュート
  - デコード（symphonia と WMA だけ Media Foundation）・読み込み（メモリへ全部か、流しながらか）
  - BGM のループの区間・フェード・クロスフェード
  - ボイスの終わりの通知・ダッキング
  - 効果音の同時に鳴らせる数の上限・ループする効果音
  - 環境音の重ねとフェード
  - 音 1 つごとの一時停止・再開・シーク・再生速度・バランス・音量
  - 状態の読み出し
  - デバイスが無いときと失ったときの無音の続行と作り直し
  - RAII
  - 動作確認のサンプル（`examples/`・音は合成して作り、素材のライセンスを持ち込まない）・README の由来とオマージュの表記
  - 公開できる形に整えること（`Cargo.toml` の `description`・`license`・`repository`・`publish = true`、`cargo publish --dry-run` が通ること、公開の API の doc コメント）
  - 決定論のテスト（XAudio2 を差し替えた偽物で、フェード・ダッキング・上限・解放の順を確かめる）
- **Out**:
  - 定位（X3DAudio）・リバーブ・EQ・こもらせる声のフィルタ・口パク用の音量計（`flele-spatial-effects`）
  - さくらスクリプトのタグとプロパティ（`sound-canon-tags`）・`\![play,sound,fade]` の命令（`sound-fade-directive`）
  - 声を台詞に結び付けること・オートの基準（`talk-linked-voice`）
  - スペクトラムの通知（正典の `--spectrum` と `OnSoundSpectrum`・ロードマップの覚え書き）
  - 音量の設定画面（windows-reactor 待ち）・窓が非アクティブのときの消音（設定の持ち主が決まってから）
  - 音楽 CD・動画の音

## Boundary Candidates

- XAudio2 の包み（engine・voice・サブミックス・マスター・コールバック・RAII と壊す順）。
- デコード（symphonia と Media Foundation・読み込みの形）。
- 系統の働き（ループの区間・フェード・ダッキング・上限・重ね）。XAudio2 を差し替えられる形にして、決定論のテストをここに当てる。
- 公開の API（音声のスレッドの受け口・通知・状態の読み出し）。束縛の型は公開の API に出さない。

## Out of Boundary

- 正典のタグの解釈と、どのタグをどの系統に入れるか（`sound-canon-tags` の要件の段で決める）。
- 相対パスの解き方（`areka_sakura::talk_path::resolve`）。
- 台本の待ち（`\_V`・声の終わりで次へ）を dola のバリアにする仕組み（`sound-canon-tags`・`talk-linked-voice`）。
- areka の側の接続（合図の受け手・actor・World への届け方）（`sound-canon-tags`）。
- crates.io への実際の公開の操作（公開の時期は開発者が決める。公開できる形に整えるところまでがこの spec）。

## Upstream / Downstream

- **Upstream**: なし（dola の時刻・`areka-actor`・`tool-bindings` は着地済み）。
- **Downstream**: `flele-wma-decode`（WMA の読み手・タスクの段で切り出した）・`flele-spatial-effects`・`sound-canon-tags`・`sound-fade-directive`・`talk-linked-voice`・`voice-lip-sync`・`flele-music-formats`（芯の形式の後に、AAC・Apple Lossless などの形式を足す）。正典の音のタグを待つ `parallel-visual-script` と `sakura-time-directives` も、`sound-canon-tags` を通してこの spec を待つ。

## Existing Spec Touchpoints

- **Extends**: なし（新しいクレート）。
- **Adjacent**: `sound-canon-tags`（再生の土台をこの spec に移す・申し送りを書いた）・`sound-fade-directive`（フェードはこの spec の口を呼ぶ）・`property-catalog-lists`（音のプロパティの値は `sound-canon-tags` がこの spec の状態の読み出しから出す）。

## Constraints

- 区分 A（開発者が起票を頼んだ）。版はノベルゲーム基盤（v0.5.0・暫定）の先頭で、`sound-canon-tags` より前。新しいクレートで、ほかの spec とファイルが重ならない（重なるのは `Cargo.toml`・`Cargo.lock`・`deny.toml`・`THIRD-PARTY-NOTICES.md`・`crates/tool-bindings/src/main.rs` の `INSTRUCTIONS` だけ）ので、v0.4.0 の間でも席が空けば割り込みで先に取ってよい。
- 規模の見立て: L（24〜30 タスク）。Opus（新しいクレートで、既存の不変条件に絡まない・Fable の条件に当たらない）。
- Windows 11 だけでよい。ターゲットは x64 と arm64。arm64 の `xaudio2_9.dll` の書き出し表と Media Foundation の形式は確かめていない（arm64 の機械が無い）。
- 新しい依存（symphonia の一族）と `deny.toml` の例外は、`tech.md` の依存の一覧に承認の日付と一緒に書く。
- 時刻は正確に扱う（フェードとダッキングの時計は命令の時刻から数え、更新が遅れたら過ぎた分だけ進める）。
- 失敗の経路は `warn!` か `error!` を 1 行残し、黙って飛ばさない。メッセージボックスは出さない。panic しない。
- 系統は areka が持つ。pasta の取り決めの依頼 04 には「区分ごとの音量は SHIORI が掛け合わせて正典の音量で書くので、areka は区分を持たない」とあり、この形と食い違う。系統の音量が 100 のままなら、SHIORI が掛け合わせた `--volume` は今と同じに聞こえる。取り決めの版の扱いは `sound-canon-tags` の要件の段で pasta のセッションに相談する。

## 名前（flele）

- サブシステムの名前は **flele（ふるる）**。開発者が選んだ。ほかのサブシステムの名前（`ghost`・`shiori`・`parsers`・`kanade`・`sakura`・`seriko`・`emo`・`dola`・`sylphya`・`wintf`）と綴りも響きも被らない名前にする。
- 由来: 伺かの音楽プレイヤーのゴースト「FLELE」へのオマージュ。areka のサブシステムの名前は伺か由来で引く。FLELE の原作の配布サイト（navy.nm.land.to）は終了し、今は YAYA-shiori project が引き継いで配っている（https://github.com/YAYA-shiori/flele_aya）。
- README には、名前が FLELE へのオマージュであることをはっきり書き、FLELE の原作者・YAYA-shiori project とは関係が無いことを書く。文面は要件の段で開発者に確かめる。
- 商標（2026-12-20 に調べた）:
  - 米国: 「flele」の登録は見つからなかった。近い綴りは FELE・FLEFLE・FLELADY で、分野も綴りも違う。
  - 日本（J-PlatPat）: 綴りの「FLELE」は 0 件。称呼のフレレ・フレルも 9 類のソフトウェア（11C01）でぶつかるものは無い。
  - 日本の読み: 称呼「フルル」は 9 類のソフトウェア（11C01）と 42 類の SaaS ほかに登録がある（株式会社リヴァンプの「ふるる」登録 6677176・「ふる＼る」登録 6686022、ふるさと納税の事業の名前とみられる）。ほかに Indeed の「フルル日勤ＪＯＢ」（登録 6258270）。
  - 扱い: 綴りの flele は使ってよい。「ふるる」の読みは README の由来の説明にとどめ、ロゴ・製品名・宣伝で読みを名前として打ち出さない。有償の配布（MSIX・ストア）で名前を製品の表に出すときは、その前に確かめ直す。
- crates.io の空き: 2026-12-20 に `flele` は空いていた（API が 404 を返した）。実装の時に確かめ直し、使われていたら開発者に聞く。
- 作法: FLELE の画像・シェル・文面などの素材は使わず、名前だけを借りる。改名できる形にしておく。名前はクレート名・フォルダ名・README にだけ出し、型・関数・ログのメッセージ・設定のキーには入れない。spec の名前（`flele`・`flele-spatial-effects`）も、改名するときはクレートと一緒に付け替える。

## 2026-12-20 棚卸59の再測定（main 7cbe977fa）
- 前提の変化（初めての測り）: Current State の実測は今も当たる（音のコードとクレートは 0）。束縛の生成器は 0.103.1 で、そのメタデータ（`windows-default` 0.102.1）にも `IXAudio2VoiceCallback`・`IXAudio2EngineCallback`・`XAudio2CreateWithVersionInfo`・`IMFSourceReader`・`MFCreateSourceReaderFromURL` が在る（本文の「0.101」は古い）。`deny.toml` に MPL-2.0 は無い。`areka-actor` の決まりと dola の時計（`QueryUnbiasedInterruptTimePrecise`）も本文のとおり。
- 触るファイル: 新しい `crates/flele/`・`crates/tool-bindings/src/{flele.txt（新）, main.rs}`（`INSTRUCTIONS` に 1 行）・根の `Cargo.toml`・`Cargo.lock`・`deny.toml`・`about.toml`・`THIRD-PARTY-NOTICES.md`（生成物）・`tech.md`・`structure.md`。公開の一覧に入れるなら `tools/crates-io.ps1`。今あるクレートのソースには触らない。
- 1 本だけの席: 新しいクレートと symphonia を足すので `Cargo.lock` を必ず取る（避けようが無い）。同じ席を取る `readme-viewer` とは同じウェーブに置かない。emo-text の新しいファイルは無い。
- 重なり: v0.4.0 の残り 4 本・`reactor-cycle-first-open`・`element-transform-draw` とは 0（`window-snap-other-windows` が触るのは `wintf.txt` で、`main.rs` ではない）。先に要るもの: 無し。
- 規模: 26〜30 タスク（上限ちょうど）。Scope の In は 14 項目あり、タスクの段で 30 を超えたら、WMA の読み取り（Media Foundation）を `flele-wma-decode`（読み手の 1 ファイルと束縛・3〜4 タスク・`flele` の後・`sound-canon-tags` の前）へ切り出す。ほかの働きはこれを待たない。畳む候補: なし。
- 優先度の区分: A（開発者が起票を頼んだ）。
- 要件定義のモデル: Opus。公開の API は、使い手が開発者だけで壊してよい dola の先例に乗る。スレッドは、外の仕組みを専用の 1 本に閉じて値だけを渡す `areka-reactor` と、受け口の決まり `areka-actor` の先例に乗る。コールバックで待たない・壊す順は XAudio2 の文書が決めている。
- 見つけた穴: ⑴ **`publish = true` のまま v0.4.0 の公開より前に main へ入れると、公開の段が赤になる**。`tools/crates-io.ps1` は「出せるクレート＝公開する一覧」を求め、一覧に足しても、crates.io に 1 つも版の無いクレートは 404 で止まる。最初の版は、開発者が手元から出して Trusted Publishing を設定する必要がある（`doc/crates-io-publish.md`）。最初の版を出すまでは `publish = false # 理由` で入れ、確かめは `cargo package` で行う形を推す（Scope の「`publish = true`・`cargo publish --dry-run`」を要件で読み替える）。
- ⑵ `about.toml` の `accepted` は `deny.toml` とそろえる決まりなので、MPL-2.0 の例外は両方に書く（本文は `deny.toml` だけ）。`deny.toml` の頭の「MPL 等を締め出す」の説明も直す。⑶ 要件で決める: 声の終わりの時刻を、再生した標本の数とコールバックのどちらから dola の時計へ写すか。

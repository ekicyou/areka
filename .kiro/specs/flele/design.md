# Design Document: flele

## Overview

**Purpose**: 新しいクレート `flele` が、BGM・ボイス・効果音・環境音の 4 系統とマスターを持つ音の再生を、XAudio2 の上で提供する。ゲームとゴーストの作者が書きたいループ・フェード・クロスフェード・ダッキング・重ね鳴らしを、後の spec（`sound-canon-tags` ほか）がこのクレートの口だけで作れるようにする。

**Users**: 呼び手は Rust のコードである（後の `sound-canon-tags`・サンプル・crates.io の利用者）。この spec だけでは areka の動きは変わらない。

**Impact**: `crates/flele/` を足す。今あるクレートのソースは変えない。変えるのは、束縛の指示書の一覧・依存とライセンスの設定・steering の 2 文書だけである。

この文書で足す語（`requirements.md` の語はそのまま使う）:

- **エンジン**: flele が自分で持つスレッド 1 本と、その上で動く状態の持ち主。音の一覧・音量・フェード・上限・知らせは、全部ここだけが変える。
- **読み手のスレッド**: 開いている音 1 つにつき 1 本の、ファイルを開いてデコードするスレッド。
- **ブロック**: 読み手がデコードした約 50 ミリ秒分の音声（`f32`・チャンネルを交互に並べた形）。ファイルの上の位置と、「最後」「ループの戻り」の旗を持つ。
- **出力**: エンジンが音を渡す先。本物（XAudio2）と、時計で進む出力の 2 つが、同じ口（`Output`）を実装する。
- **時計で進む出力**: デバイスを使わず、渡されたブロックを時刻の計算だけで消化する出力。無音の続行と、決定論のテストの両方が使う。
- **区切りの合図**: XAudio2 が音声の処理の区切りの始まりごとに出すコールバック（`OnProcessingPassStart`）を、エンジンへ伝える伝言。

印: **〔測〕** はこの機械で動かして確かめたこと、**〔読〕** はソースか公式の文書で読んだこと、**〔仮定〕** は確かめていない前提。

### Goals

- 要件 1〜18 を、呼び手の口（`Mixer`）1 つで満たす。
- 音の終わりの知らせを、どの道でもちょうど 1 回、終わった時刻つきで出す（6.1）。
- 時刻・状態・順で決まる振る舞いを、デバイスも本物の時計も使わないテストで固定する（16.1）。
- 形式ごとの読み手を公開の口から切り離し、Cargo の機能で入り切りする（2.13・15.12）。WMA の読み手は `flele-wma-decode` が、この切り口の上に足す。
- `flele-spatial-effects` が定位とエフェクトを足すときに書き直す所を、3 か所（出力の割り振り・フィルタ・出力の組み立て直しの後）に決めておく。

### Non-Goals

- WMA の読み取り（`flele-wma-decode`）。
- 定位・リバーブ・EQ・こもらせる声のフィルタ・音量計（`flele-spatial-effects`）。
- さくらスクリプトのタグ、areka の側の接続、台本の待ち（`sound-canon-tags`・`sound-fade-directive`・`talk-linked-voice`）。
- `requirements.md` の Out of scope に挙げた 9 つ（リミッター・タグの読み出し・デバイスの選択 ほか）。
- 自前のサンプル単位の音量の傾き。XAudio2 が音量の切り替えを自分でなめらかにする〔測〕ので、flele は、区切りごとに書く値の動きを抑えるだけにする（「絞り」の節）。

## Boundary Commitments

### This Spec Owns

- クレート `flele` の公開の口: `Mixer`・`PlayRequest`・`Notice`・`Snapshot` ほかの型と、その意味（音量は 0〜100 の `f32`・時刻と長さは 100ns の `i64`）。
- 4 系統とマスターの組み立て（XAudio2 のサブミックス 4 つとマスター）と、音量・ミュート・ダッキングの計算。
- 音の一覧と、番号の発行・上限・終わりの知らせ・ループの戻りの知らせ。
- 読み手の口（`Reader`）と、wav・Ogg Vorbis・FLAC・MP3（symphonia）の読み手。
- 出力の口（`Output`）と、XAudio2 の実装・時計で進む実装。出力の状態（開いていない・鳴らしている・止めている・無音の続行）の切り替え。
- 束縛の指示書 `flele.txt` と生成物、サンプル、README、検体、テスト。
- `deny.toml`・`about.toml`・`about.hbs` への MPL-2.0（symphonia の一族）の許可と、`tech.md`・`structure.md` への追記。

### Out of Boundary

- WMA の読み手・Media Foundation の束縛・機能 `wma`・WMA の検体（`flele-wma-decode`）。
- 正典のタグをどの系統に入れるか、相対パスの解き方、合図の受け手、bevy の World への届け方（`sound-canon-tags`）。
- 利用者が動かす音量のスライダーの曲線（後の音量の設定画面）。
- 定位の計算・エフェクトの挿し込み・リミッター（`flele-spatial-effects`）。この spec は、その spec が書き足す場所を決めるだけで、定位のための欄や分岐は作らない。
- crates.io へ出す操作と、公開する一覧（`tools/crates-io.ps1` の `$PUBLISH`）の変更。
- 今あるクレート（`dola`・`areka-actor` ほか）のソースの変更。

### Allowed Dependencies

- 本番の依存: `dola`（`dola::now()` だけを使う）・`thiserror`・`tracing`・`windows-core`・`symphonia` 0.6（`default-features = false`・任意の依存）。
- テストだけの依存（`path` だけで書く・`wintf` の先例）: `log-capture-kit`・`temp-path-kit`。サンプルが記録を画面に出すために、`tracing-subscriber`（ワークスペースの版）も入れる。
- 使わないもの: `publish = false` のクレート（`areka-actor` を含む）を本番の依存に入れない。`windows` クレート・XAudio2 の包みのクレート・crossbeam・有界の queue・`tracing-log` を足さない。外のクレートはフォークも `[patch]` もしない。
- 時計を読むのは `dola::now()` だけ。`QueryUnbiasedInterruptTimePrecise` を flele から直に呼ばない（`tech.md` の「時計の入口の決まり」）。
- クレートの中の依存の向き: `types` → `reader` → `stream` → `output` → `engine` → `api`。左のモジュールは右のモジュールを使わない。束縛の型を使うのは `output/xaudio/` と `dynlib.rs` だけである。

### Revalidation Triggers

次を変えたら、下流の spec（`sound-canon-tags`・`sound-fade-directive`・`talk-linked-voice`・`flele-spatial-effects`）は接続を確かめ直す。

- 公開の型の形と単位（音量の 0〜100・時刻の 100ns・位置の数え方）。
- `Notice` の種類と、終わった時刻の決め方（最後のブロックの終わりの合図の中で読む時刻）。
- 知らせの渡し方（`Mixer::open` に渡す関数を、エンジンのスレッドが呼ぶ）。
- 出力の組み立て（サブミックスのチャンネル数は出力のデバイスと同じ・元の voice はフィルタつき）と、組み立て直しの後に必ず通る関数（`reapply_all`）。
- 出力の割り振りの行列を作る所（`engine/routing.rs` と、それを呼ぶ `SoundEntry::matrix`）。
- 読める形式と Cargo の機能の名前。

## Architecture

### Existing Architecture Analysis

areka に音のコードは無い。従う決まりは次のとおりである。

- **束縛**: `crates/tool-bindings/src/<名>.txt` から作った生成物をコミットし、束縛の型を公開の口に出さない（`tools/bindings-api-guard.ps1` は `bindings` と `bindings_*` の両方を束縛として扱う〔読〕）。
- **受け口**: `areka-actor` の決まり（受け口は `std::sync::mpsc` の 1 本・`XxxMsg` の enum に Close を含める・返事は 1 回きりの口・失敗は記録して受け続ける・Close の後ろの伝言は捨てる）を、flele の中に同じ形で書く。`areka-actor` は `publish = false` なので依存しない。
- **時刻を外から渡す受け身の部品**: dola の `CuePlayer` と同じく、状態を進める部品はスレッドも時計も持たず、呼ぶ側が時刻を渡す。flele のエンジンの中身（`Core`）をこの形にする。
- **テストの置き場**: 本番のファイルの隣の `<stem>_tests.rs`。1 ファイル 1,000 行以下。

### Architecture Pattern & Boundary Map

```mermaid
graph TB
    Caller[呼び手のスレッド] --> Mixer
    Mixer --> Inbox[受け口]
    Inbox --> Engine[エンジンのスレッド]
    Engine --> Sink[知らせの受け手]
    Engine --> OutputTrait[Output]
    OutputTrait --> XaOutput
    OutputTrait --> SilentOutput[時計で進む出力]
    XaOutput --> XAudio2
    XAudio2 --> AudioThread[XAudio2 の音声のスレッド]
    AudioThread --> Inbox
    Engine --> ReaderThread[読み手のスレッド]
    ReaderThread --> Inbox
    ReaderThread --> ReaderTrait[Reader]
    ReaderTrait --> SymphoniaReader
```

**Architecture Integration**:

- **選んだ形**: 状態を 1 つのスレッド（エンジン）に閉じ、ほかのスレッドは伝言を送るだけにする。エンジンの中身は、伝言と時刻を受けて状態を進める受け身の部品（`Core`）にする。
- **スレッドは 4 種類**で、それぞれがしてよいことを次の表で決める。

| スレッド | 本数 | すること | しないこと |
|---|---|---|---|
| 呼び手のスレッド | 呼び手しだい | 値の検査（NaN・範囲）、番号の発行、伝言を送る | ファイルを開く・XAudio2 を呼ぶ・待つ |
| エンジンのスレッド | `Mixer` 1 つに 1 本 | 状態の持ち主。XAudio2 の全部の呼び出し（voice を作る・壊すを含む）、音量の計算、知らせ | ファイルを開く・デコードする |
| 読み手のスレッド | 開いている音 1 つに 1 本（最大 64） | ファイルを開く・デコードする・シークする・ループの区間で折り返す | XAudio2 を呼ぶ・音の状態を変える |
| XAudio2 の音声のスレッド | XAudio2 が持つ | コールバックの中で、時計を読み、小さな伝言を受け口へ送る | 待つ・ファイルを読む・メモリを多く確保する・voice を壊す・ロックを取る |

- **受け口は 1 本**: 呼び手の命令、出力の合図、読み手の結果は、同じ受け口（`Msg`）に入る。エンジンは届いた順に 1 つずつ処理する（12.2）。
- **差し替えの継ぎ目は 2 つ**: `Output`（出力）と `ReaderSpawner`（読み手の起こし方）。テストは、時計で進む出力と、合成した音を返す読み手を渡し、時刻を自分で進める（16.1）。時計で進む出力は本番の無音の続行でも使うので、テストが通る道と本番の道が同じになる（違いは「SilentOutput」に書く 1 点だけ）。
- **steering との整合**: 束縛は非公開、時計は `dola::now()`、失敗は記録して続ける、メッセージボックスを出さない、panic しない。

### 測った事実（設計の前提）

`research.md` の 3 節の事実に加え、設計の段で次を測った（2026-12-23・この機械・既定の出力は 8 チャンネル 48,000 Hz・試しのプログラムは `target\flele-probe\`）。

| 測ったこと | 結果 | 設計への効き方 |
|---|---|---|
| 音量の切り替え（元の voice・サブミックス） | 切り替えた次の区切りの頭で、約 1 ミリ秒（区切りの約 1 割）かけて直線で動く〔測〕。音量計の値（山 1.0・RMS 0.9656／0.5330／0.1854）が、その形の計算値と合った | 自前の傾きを作らない。Requirement 17 は書く順番で満たす |
| 出力の割り振り（`SetOutputMatrix`）の切り替え | 音量と同じく約 1 ミリ秒でなめらかに動く〔測〕 | バランスの変更に絞りは要らない |
| 新しい voice に音量を書いてから始める | 始めの区切りから書いた値で鳴り、傾きは入らない〔測〕 | 本来の始まりに絞りが入らない（17.5） |
| 止めた voice の音量を変えてから始める | 止める前の値から新しい値へ、始めの区切りで約 1 ミリ秒動く〔測〕 | 再開は「始める」と「音量を戻す」を一緒に書けば上がる（17.2） |
| 鳴っている voice を音量を下げずに止める | 次の区切りで突然 0 になる〔測〕 | 止める前に必ず音量 0 を書く（17.1） |
| `StopEngine`・`StartEngine` | 0.6 ミリ秒・0.8〜2.5 ミリ秒。止めると、プロセスの音声のセッションが 200 ミリ秒以内に「Inactive」になる〔測〕。止めている間も、voice を作る・ブロックを入れる・音量を書く・壊すは成功し、一時停止の voice の位置は保たれる〔測〕 | 音が無い間は `StopEngine` で止める（18） |
| 音が無いまま動かし続ける | voice が 1 つも無くても、セッションは「Active」のまま〔測〕 | 止めないと Requirement 18 を満たせない |
| マスターの作り直し | `CreateMasteringVoice` は初回 660 ミリ秒・2 回目から 365〜376 ミリ秒〔測〕 | 作り直しは喪失のときだけ使う |
| voice を作る・壊す | 0.03 ミリ秒・0.02〜0.05 ミリ秒（フィルタつきでも同じ）〔測〕。壊すときに、残ったブロックの終わりの合図は来ない〔測〕 | シークと出力の切り替えは、voice を作り直して行う。ブロックの持ち主は自分で片付ける |
| 始めてから最初のブロックが鳴り始めるまで | 平均 2.1〜2.5 ミリ秒・最大 5.6 ミリ秒（区切り 1 回分の内）〔測〕 | 鳴り始めの遅れの見積もり（下の表） |
| 読み手（wav・`opt-level = 'z'`） | スレッドを起こす 0.2 ミリ秒・開いて最初の 50 ミリ秒分をデコードするまで 0.2〜0.35 ミリ秒・60 秒分のデコードに 27 ミリ秒〔測〕 | 同上。圧縮の形式は検体が無く測っていない |
| `powercfg /requests`（2026-12-23・開発者が管理者の端末で実行） | 出力を動かして無音のとき（voice なし・マスター 0%）も、`StopEngine` で止めたときも、`SYSTEM` の欄は「なし」だった〔測〕。この機械では、音を鳴らしている間にも音声の行が出ない〔測〕 | 止める道は `StopEngine` のままにする（作り直しの道は要らない）。18.5 は、音声のセッションが Inactive になることで確かめた（`research.md` の「実機の確かめ」） |

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 出力 | XAudio2 2.9（`xaudio2_9.dll`・Windows に入っている物） | ミキシング・再生速度・出力の割り振り・フィルタの器 | 束縛は `tool-bindings` で作る。DLL は動的に読む |
| デコード | symphonia 0.6.1（MPL-2.0・`default-features = false`） | wav（PCM・ADPCM）・Ogg Vorbis・FLAC・MP3 | 増えるクレートは 14 個〔測〕。許可は一族の 11 個に限る |
| 時計 | `dola::now()` | 時刻の「今」 | 増えるクレートは 0〔測〕 |
| 伝言 | `std::sync::mpsc`（上限なし） | 受け口・返事 | 新しい依存なし |
| 記録・誤り | `tracing`・`thiserror` | 記録 1 行・公開の誤りの型 | ワークスペースの版 |

## File Structure Plan

### Directory Structure

```
crates/flele/
├── Cargo.toml                  # 機能 wav・vorbis・flac・mp3（既定は全部）。publish = false # 理由
├── README.md                   # 英語が主。名前の由来の節だけ日本語を並べる
├── examples/
│   └── novel_scene.rs          # サンプル（音を合成して実行ファイルの隣に書き、4 段を順に鳴らす）
├── src/
│   ├── lib.rs                  # crate の説明と、公開の型の再輸出と、now()
│   ├── types.rs                # Bus・SoundId・PlayRequest・Position・Looping・SeekTo・Fade・FadeIn・Ducking・Notice・EndReason・FailureKind・Error
│   ├── status.rs               # Snapshot・SoundStatus・FadeStatus・BusStatus
│   ├── api.rs                  # Mixer（呼び手の口）・Reply・値の検査・番号の発行・閉じ方
│   ├── engine/
│   │   ├── mod.rs              # エンジンのスレッドの入口（受け口のループ）と Msg・Command
│   │   ├── core.rs             # Core: 伝言と時刻を受けて状態を進める。スレッドも時計も持たない
│   │   ├── sound.rs            # SoundEntry（音 1 つの持ち物）と、一時停止・再開・シーク・速度・バランス
│   │   ├── finish.rs           # 終わりの知らせ（ちょうど 1 回）と、絞ってから壊す voice の列
│   │   ├── gain.rs             # Ramp と、実際の大きさの計算と書き込み（1 か所）
│   │   ├── duck.rs             # ダッキング
│   │   ├── limits.rs           # 効果音 32・開いている音 64
│   │   ├── routing.rs          # 出力の割り振りの行列（チャンネルの畳み込みとバランス）
│   │   └── output_state.rs     # 出力の 4 状態と切り替え・voice の作り直し・reapply_all
│   ├── output/
│   │   ├── mod.rs              # trait Output・OutputFactory・VoiceId・VoiceSpec・OutputEvent・OutputFormat
│   │   ├── silent.rs           # 時計で進む出力（無音の続行とテストが使う）
│   │   └── xaudio/
│   │       ├── mod.rs          # XaOutput: 組み立て・壊す順・音量の書き込みのまとめ
│   │       ├── voice.rs        # 元の voice の包み（壊す・ブロックを生かしておく）
│   │       └── callback.rs     # voice とエンジンのコールバックの表（手書き）
│   ├── stream/
│   │   ├── mod.rs              # 読み手のスレッド（開く・ブロックを作る・ループ・シーク）と ReaderSpawner
│   │   ├── block.rs            # Block
│   │   └── region.rs           # 始まりの位置とループの区間の検査・タグからの区間
│   ├── reader/
│   │   ├── mod.rs              # trait Reader・SourceInfo・ReadError・形式の見分けと機能の入り切り
│   │   └── symphonia.rs        # wav・Ogg Vorbis・FLAC・MP3（機能 wav・vorbis・flac・mp3 のどれかが入のとき）
│   ├── dynlib.rs               # System32 だけを探す DLL の読み込み（XAudio2）
│   ├── bindings.rs             # 生成物（XAudio2・COM の初期化・DLL の読み込み）
│   └── bindings_uncalled.rs    # 生成物（コールバックの表。呼ぶ側のメソッドは使わない）
└── tests/
    ├── real_output_test.rs     # 本物の XAudio2 を通す 1 本（マスター 0%）
    └── specimens/              # 検体（合成した短い音を変換したファイル）と README.md（作り方）
```

- テストは、各ファイルの隣の `<stem>_tests.rs` に置く（例: `engine/gain_tests.rs`・`engine/core_tests.rs`）。`core` のテストは題ごとに分け（`core_fade_tests.rs`・`core_limit_tests.rs` ほか）、共通の道具は `engine/core_test_support.rs` に集める。
- WMA は、`flele-wma-decode` が、読み手のファイル・束縛・機能 `wma`・検体・見分けの表の 1 行を足して読めるようにする。呼び手の口・stream・engine・output は変わらない。

### Modified Files

- `crates/tool-bindings/src/flele.txt`（新）— XAudio2 ほかの束縛の指示書。出力先は `crates/flele/src/bindings.rs`。
- `crates/tool-bindings/src/flele.uncalled.txt`（新）— コールバックの束縛の指示書。出力先は `crates/flele/src/bindings_uncalled.rs`。
- `crates/tool-bindings/src/main.rs` — `INSTRUCTIONS` に `"flele"` と `"flele.uncalled"` を足す。
- `crates/log-capture-kit/tests/workspace_scan/mod.rs` — 記録を横取りするテストの数を 31 から 33 に直す（見張りの決まり）。
- `deny.toml` — symphonia の一族 11 個に限った MPL-2.0 の例外を足し、頭の説明を直す（15.6）。
- `about.toml` — 同じ 11 個に `accepted = ["MPL-2.0"]` を足す。
- `about.hbs` — MPL-2.0 のクレートのソースの在りかを出す枝を足す。
- `Cargo.lock`・`THIRD-PARTY-NOTICES.md` — 生成物。`readme-viewer` を取り込んだ後に変える（15.9）。
- `.kiro/steering/tech.md` — 足した依存と許可を、承認の日付と一緒に書く。`.kiro/steering/structure.md` — 新しいクレートを書く（15.8）。
- 根の `Cargo.toml` は、`members = ["crates/*"]` なので変えない。圧縮の形式のデコードが遅いと分かったときだけ、symphonia の一族の `opt-level` を上げる行を足す（開発者の承認の後）。

## System Flows

### 鳴らし始めから終わりまで

```mermaid
sequenceDiagram
    participant C as 呼び手
    participant E as エンジン
    participant R as 読み手のスレッド
    participant O as 出力
    participant A as 音声のスレッド
    C->>E: Play 番号つき
    E->>R: スレッドを起こす
    R->>E: Opened
    R->>E: Block
    E->>O: voice を作る ブロックを入れる 始める
    A->>E: BlockEnded 時刻つき
    E->>R: Credit
    R->>E: Block 最後の旗つき
    E->>O: ブロックを入れる
    A->>E: BlockEnded 最後のブロック
    E->>C: Notice Ended 時刻つき
```

- 呼び手は、番号を受け取った時点で制御を取り戻す（2.2・12.1）。番号は呼び手の側で発行する。
- エンジンは、最初のブロックが届いた時点で voice を作って始める（2.5）。それより前に届いた変更は `SoundEntry` に書かれていて、voice を作るときの値になる（2.10）。
- 読み手は、エンジンから受けた数（`Credit`）の分だけ先にブロックを作る。初めは 8 ブロック（約 400 ミリ秒）で、ブロックが 1 つ鳴り終わるたびに 1 つ足す。音 1 つが抱えるデコード済みの音声は、この 8 ブロックまでである（2.5）。

### 出力の状態

```mermaid
stateDiagram-v2
    [*] --> Closed
    Closed --> Running: 音か前もって開くことを頼まれて組み立てに成功
    Closed --> Silent: 組み立てに失敗
    Running --> Suspended: 鳴らす音が無いまま 5 秒
    Suspended --> Running: 鳴らす音ができた
    Running --> Silent: 喪失に気付いた
    Suspended --> Silent: 始め直しに失敗
    Silent --> Running: 作り直しに成功
```

- **Closed**: 最初の音か、前もって開くことを頼まれるまで、XAudio2 を作らない（18.1・18.6）。
- **Running**: XAudio2 で鳴らしている。
- **Suspended**: `StopEngine` で止めている。voice とサブミックスは残るので、一時停止の音と先読みの音はそのまま保たれる（18.2）。エンジンは、締め切り（フェードアウトの終わりなど）が無ければ、期限なしで受け口を待つ（18.3）。
- **Silent**: デバイスが無い。時計で進む出力で、位置・フェード・ダッキング・知らせを進める（11.3）。鳴らす音がある間だけ、2 秒おきに XAudio2 の組み立てを試す（11.4）。
- 「鳴らす音がある」は、鳴っている音か、一時停止で始めない読み込み中の音が 1 つでもあることを指す。

### 終わりの知らせがちょうど 1 回になる道

終わりの知らせは、`engine/finish.rs` の 1 つの関数だけが出す。この関数は、音の一覧から `SoundEntry` を取り出して（値ごと持ち去って）から知らせを 1 つ作る。一覧に無い音には何もしない。知らせの回数は、この形で 1 回に決まる。

| 終わる道 | 終わった時刻 | 理由 |
|---|---|---|
| 最後のブロックの終わりの合図 | コールバックの中で読んだ時刻（無音の続行では計算した時刻） | 最後まで鳴った |
| 停止の命令 | エンジンが命令を処理した時刻 | 止められた |
| 「終わったら止める」つきのフェードの終わり | 命令の時刻＋長さ（処理が遅れても、鳴らす命令より前でも、この値。最後まで鳴り終えた時刻と同じなら「最後まで鳴った」にする） | 止められた |
| 効果音の上限で止められる | 新しい効果音を始める時刻 | 止められた |
| 開けない・形式を読めない・値が音声の外・上限 | 失敗に気付いた時刻 | 失敗 |
| 途中で読めなくなった | 読み手の知らせを処理した時刻 | 失敗 |
| 閉じる | 閉じる伝言を処理した時刻 | 止められた |

重なりの扱い:

- **停止と、最後まで鳴ることが重なる**: どちらもエンジンが順に処理する。先に処理した方が音を一覧から取り出し、後の方は音を見つけられない（停止の命令には「音が無い」を返し、終わりの合図は捨てる）。
- **喪失と終わりが重なる**: 喪失のとき、エンジンは音ごとに voice を時計で進む出力の上に作り直す。古い voice の合図は、voice の番号（`VoiceId`・使い回さない）が合わないので捨てる。終わりは、新しい voice の計算で 1 回だけ出る。
- **閉じると命令が重なる**: 呼び手の口は、送り口を `Mutex<Option<Sender>>` で持つ。閉じるときは、ロックの中で Close を送って送り口を外す。Close より後ろに Play は入らないので、番号を返した音は全部、Close より前に並んでいる。エンジンは Close を処理するときに、一覧に残った音を全部「止められた」で終わらせる（12.5）。
- **番号を返したが音を作れない**: 一覧に入れずに知らせを出すのは、`Play` を処理した時点で断る 2 つだけである（開いている音が 64 ある・読み手のスレッドを起こせない）。同じ関数が、知らせを 1 つ出す。開けない・形式を読めない・値が音声の外は、読み手が後から知らせる失敗で、その時点で音は一覧に在る。ほかの道と同じく、一覧から取り出して知らせる（先に停止していれば音が見つからないので、何も出さない）。
- **読み手のスレッドが panic する**: 読み手のスレッドの本体を `catch_unwind` で包み、panic を `ReaderEvent::Failed { kind: Read }` に直して送る。外のデコーダーの中で panic しても、音が一覧に残り続けない。

### 止める・一時停止・シークの絞り

XAudio2 は、音量の切り替えを次の区切りの頭の約 1 ミリ秒でなめらかにする〔測〕。それだけでは短いので、flele は、出力へ書く音量を 1 回の区切りに全幅の 1/3 までしか動かさない（`gain.rs` の「動かす幅の上限」）。大きな切り替えは 3 回の区切り（約 30 ミリ秒）に分かれ、段ごとに XAudio2 がなめらかにする。上限は定数 1 つで持ち、完了の前に耳で確かめて直す。

1. 命令を処理した時点で、その voice の `gain.rs` の「絞りの印」を立てる（書く値の行き先が 0 になり、3 回の区切りで 0 に着く）。停止なら、同じ時点で終わりの知らせを出し、音を一覧から取り出す（17.4）。
2. 区切りの合図を 4 回受ける（3 回で 0 を書き終え、もう 1 回でその区切りが終わる。命令から 30〜40 ミリ秒）。
3. 停止なら voice を壊す。一時停止なら voice を止める。シークなら古い voice を壊す。
4. 再開は、voice を始めて絞りの印を外す。シークの先は、新しい voice を音量 0 で作って始め、絞りの印を外す。どちらも、3 回の区切りで元の音量まで上がる（17.2）。
5. 音・系統・マスターの音量を直に変えたときと、ミュートを切り替えたときも、同じ上限が効くので、約 30 ミリ秒で新しい大きさへ移る（17.3）。頼まれたフェードとダッキングは、1 回の区切りの動きが上限より小さいので、頼まれた長さのとおりに動く（約 30 ミリ秒より短い大きなフェードだけは、書く値が上限に掛かり、目標に着くのが長くて区切り 2 回分遅れる。状態の読み出しは遅れない）。
6. 一時停止している voice は音を出していないので、絞らずにすぐ壊す・動かす。

一時停止は、命令から voice を止めるまでの間、音量 0 で鳴り続ける。止めた位置はその分だけ先になり、再開はそこから続く。この間に最後まで鳴り終えた音は、「最後まで鳴った」で終わる（後の再開には「音が無い」を返す）。

本来の始まり（新しい voice を作るときの初めの値には、上限を掛けない）と、ループのつなぎ目（同じ voice に続けて入れたブロック）には、何も入らない（17.5）。

### 位置の持ち方と受け渡し

- 位置の元は 1 つで、出力が数えた「その voice が鳴らし終えたフレームの数」である。XAudio2 の出力は `SamplesPlayed` を読み、時計で進む出力は、始めた時刻・再生速度・サンプリング周波数から計算する。この数は voice を作ってからの通しの数で、減らない。XAudio2 の `SamplesPlayed` は、最後のブロック（`XAUDIO2_END_OF_STREAM` 付き）が終わると 0 に戻る〔測〕ので、XaOutput は voice ごとに、返した最大の値を覚え、それより小さい値を読んだら覚えた値を返す。この数は、エンジンが受けた終わりの合図より先へ進んでいてよい（合図は、受け口を通る分だけ遅れて届く）。
- 音は、出力へ渡してまだ終わりの合図を受けていないブロックの列を持つ。位置は、「鳴らし終えたフレームの数 − 列の先頭のブロックが始まったときの数」（負になるときは 0）を、列の先頭から順にブロックの長さで引いていき、残りが収まったブロックの、ファイルの上の位置に足して求める。残りが列の最後のブロックを超えるときは、最後のブロックの終わりにする。合図より先へ進んだ分も次のブロックの位置で数えるので、ループの戻りをまたいでも区間の終わり以上にならず、回数を足さない値になる（10.5）。状態の読み出し・`to_request`・「今の位置からの差」のシークは、どれもこの 1 つの関数を使う。
- **voice の作り直し**（シーク・出力の切り替えで使う 1 つの関数）: ① 今の位置を決める ② 新しい出力に、今の音量・割り振り・速度で voice を作る ③ 列のブロックを、位置に当たるブロックの途中から入れ直す（シークでは、新しい世代のブロックを頭から入れる）④ 一時停止でなければ始める。出力の切り替えでは、読み手を巻き戻さない。
- **本物 → 無音**（喪失）: 位置は、最後に終わりの合図を受けたブロックの次の頭にする（デバイスを読まない）。喪失に気付くまでの間（長くて 1 秒）は位置が進まず、気付いた時点で、先頭のブロックの頭まで（長くて 50 ミリ秒）戻る。
- **無音 → 本物**（戻り）: 時計で進む出力の位置を読む。無音の間も時刻どおりに進んでいるので、進んだ先から鳴る（11.4）。組み立ての間に先読みを鳴らし切った音は、届いたブロックで進んだ先へ追いついてから、組み立てた出力を据える。待つのは長くて 0.5 秒で、読み手が何も送らない音が在っても、そこで据える。
- **止めている → 鳴らしている**: `StartEngine` だけで、voice も位置もそのまま続く〔測〕。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1 | 系統に入れて鳴らす | Core・XaOutput | `PlayRequest.bus`・`VoiceSpec.bus` | 鳴らし始め |
| 1.2 | 大きさは掛け合わせ | gain・XaOutput | 元の voice → サブミックス → マスターの音量 | — |
| 1.3, 1.5, 1.6 | 系統とマスターの音量・初期値 | gain | `set_bus_volume`・`set_master_volume` | — |
| 1.4 | ミュートの間も進める | gain | `set_bus_muted`・`set_master_muted` | — |
| 1.7, 1.8 | 範囲の外は端へ・NaN は誤り | api | `Error::InvalidValue` | — |
| 1.9, 1.10 | 系統によらず同じ・自分から止めない | Core | 系統を見るのは gain・duck・limits だけ | — |
| 2.1 | 4 つの形式 | reader | `Reader` | — |
| 2.2 | 番号 | api | `SoundId`（`AtomicU64`） | 鳴らし始め |
| 2.3, 2.10 | 最初のサンプルから値が効く | Core・sound | `SoundEntry` → `VoiceSpec` | 鳴らし始め |
| 2.4 | 同じファイルを重ねる | Core | 音ごとに読み手と voice | — |
| 2.5, 2.6 | 流しながら読む・呼び手を止めない | stream | `Credit`・`Block` | 鳴らし始め |
| 2.7, 2.8, 2.9 | 開けない・読めない・途中の失敗 | reader・stream・finish | `FailureKind` | 終わりの知らせ |
| 2.11 | 一時停止で始める | Core・output_state | `PlayRequest.paused` | 出力の状態 |
| 2.12 | 始まりの位置 | region | `Position` | — |
| 2.13 | 読み手の切り離し | reader | `Reader`・Cargo の機能 | — |
| 3.1, 3.2, 3.3 | ループと区間のつなぎ | stream | `Block` の旗 | — |
| 3.4, 3.5, 3.6 | 区間の検査・数え方・長さが分からないとき | region・stream | `Looping`・`FailureKind::OutOfRange`／`Read` | — |
| 3.7 | タグの区間 | region・SymphoniaReader | `SourceInfo.loop_tags` | — |
| 4.1, 4.2, 4.3, 4.11 | フェードの値 | gain | `Ramp`・`Fade` | — |
| 4.4 | 終わったら止める | gain・finish | `Fade.stop_at_end` | 終わりの知らせ |
| 4.5 | フェードイン | gain | `FadeIn` | — |
| 4.6 | 同じ進み具合 | gain・XaOutput | `Output::commit` | — |
| 4.7, 4.8, 4.9, 4.10 | 上書き・捨てる・一時停止の間も進む | gain・sound | `Ramp` | — |
| 4.12 | 20 ミリ秒以下の更新 | gain・XaOutput | 区切りの合図 | — |
| 5.1, 5.2, 5.3 | 一時停止・再開・停止 | sound・finish | `pause`・`resume`・`stop` | 絞り |
| 5.4, 5.5, 5.6, 5.12, 5.13 | シーク | sound・stream | `SeekTo`・`Reply` | 絞り・位置 |
| 5.7, 5.8, 5.9, 5.10 | 速度・バランス・音量・範囲 | sound・routing・api | `set_rate`・`set_balance`・`set_volume` | — |
| 5.11 | 終わった音・知らない番号 | Core | `Error::NoSuchSound` | — |
| 6.1, 6.2 | 終わりの知らせ 1 回・理由 | finish | `Notice::Ended`・`EndReason` | 終わりの知らせ |
| 6.3, 6.4 | 終わった時刻 | XaOutput（callback）・SilentOutput | `OutputEvent::BlockEnded.time` | 終わりの知らせ |
| 6.5, 6.6 | 止めた時刻・後から受け取る | finish | `Notice` の `time` | 終わりの知らせ |
| 6.7 | ループの戻り | stream・Core | `Notice::Looped` | — |
| 6.8 | 待たされずに受け取る | api・engine | `Mixer::open` に渡す関数 | — |
| 7.1, 7.2, 7.3, 7.4, 7.5, 7.6, 7.7, 7.8, 7.9, 7.10 | ダッキング | duck・gain | `Ducking` | — |
| 8.1, 8.2 | 効果音の重ねとループ | Core・stream | — | — |
| 8.3, 8.4, 8.5, 8.6, 8.7 | 上限 | limits・finish | `FailureKind::Limit`・`Error::Limit` | 終わりの知らせ |
| 9.1, 9.2, 9.3 | 環境音 | Core・gain | 1.10・4.6 と同じ道 | — |
| 10.1, 10.2, 10.3, 10.5, 10.6, 10.7, 10.8 | 状態の読み出し | status・Core | `Mixer::status`・`Snapshot` | 位置 |
| 10.4 | 読み出した値で鳴らし直す | status | `SoundStatus::to_request` | — |
| 11.1, 11.2, 11.3, 11.4, 11.5, 11.6 | デバイスが無い・失った | output_state・SilentOutput・XaOutput | `OutputEvent::Lost` | 出力の状態・位置 |
| 11.7 | 実機の 3 場面 | サンプル | Testing Strategy の「実機の確かめ」 | — |
| 12.1, 12.2, 12.3 | 待たせない・順に・失敗しても続ける | api・engine | `Msg`・`Reply` | — |
| 12.4, 12.9 | 終わった音の解放・持ち続けない | finish・XaOutput | `Drop` | 絞り |
| 12.5, 12.6 | 閉じ方・閉じた後 | api・Core | `Mixer::close`・`Error::Closed` | 終わりの知らせ |
| 12.7 | panic しない・メッセージボックスを出さない | 全部 | Error Handling | — |
| 12.8 | 2 つ以上を同時に開く | api | `Mixer` ごとにエンジンと XAudio2 | — |
| 13.1, 13.2, 13.3, 13.4 | 時刻 | api・engine・gain | `i64`・`dola::now()`・`Ramp` | — |
| 14.1, 14.2 | サンプル | examples | `novel_scene` | — |
| 14.3, 14.4, 14.7 | README | README | — | — |
| 14.5, 14.6 | 素材を含まない・名前を入れない | 全部 | 型・関数・記録の名前の決まり | — |
| 15.1, 15.2, 15.3, 15.9, 15.10 | 公開できる形 | Cargo.toml | Testing Strategy の「組み立てと包み」 | — |
| 15.4, 15.5 | 公開の口・依存 | api・Cargo.toml | `bindings-api-guard` | — |
| 15.6, 15.7, 15.8 | ライセンスと steering | deny.toml・about.toml・about.hbs・tech.md・structure.md | — | — |
| 15.11 | x64 と arm64 | 全部 | `cargo check --target` | — |
| 15.12, 15.13, 15.14 | 形式ごとの機能 | reader・Cargo.toml | 機能の表 | — |
| 16.1, 16.2, 16.3 | 決定論のテスト | SilentOutput・Core | Testing Strategy | — |
| 16.4, 16.5 | 検体・WMA を断ること | reader | `reader/symphonia_specimen_tests.rs`・`reader/mod_tests.rs` | — |
| 16.6 | 本物の XAudio2 を通す 1 本 | XaOutput | `real_output_test.rs` | — |
| 17.1, 17.2, 17.3, 17.4, 17.5 | 切り替えで雑音を出さない | gain・finish・sound | 絞りの印 | 絞り |
| 18.1, 18.2, 18.3, 18.4, 18.6 | 音が無い間は出力を止める・前もって開く | output_state・XaOutput・api | `Output::suspend`・`resume`・`Mixer::prepare_output` | 出力の状態 |
| 18.5 | `powercfg` の確かめ | サンプル | Testing Strategy の「実機の確かめ」 | — |

## Components and Interfaces

| Component | Domain/Layer | Intent | Req Coverage | Key Dependencies (P0/P1) | Contracts |
|-----------|--------------|--------|--------------|--------------------------|-----------|
| Mixer（`api.rs`） | 呼び手の口 | 検査して伝言を送る。番号と返事の口を返す | 1.7, 1.8, 2.2, 6.8, 12, 13.1 | engine（P0） | Service |
| 公開の型（`types.rs`・`status.rs`） | 呼び手の口 | 値の形と単位 | 2.3, 5.12, 6.2, 10 | — | State |
| Core（`engine/core.rs`・`sound.rs`） | エンジン | 音の一覧と命令の処理 | 1, 2, 5, 8, 9, 10, 12 | Output・ReaderSpawner（P0） | Service・State |
| finish（`engine/finish.rs`） | エンジン | 終わりの知らせと voice の片付け | 5.3, 6, 12.4, 17.4 | Core（P0） | Event |
| gain（`engine/gain.rs`） | エンジン | 実際の大きさの計算と書き込み | 1.2〜1.6, 4, 17 | Output（P0） | Service |
| duck（`engine/duck.rs`） | エンジン | ダッキング | 7 | gain（P0） | State |
| limits（`engine/limits.rs`） | エンジン | 上限の判定 | 8 | Core（P0） | Service |
| routing（`engine/routing.rs`） | エンジン | 出力の割り振りの行列 | 5.8 | — | Service |
| output_state（`engine/output_state.rs`） | エンジン | 出力の状態と切り替え | 11, 18 | Output・OutputFactory（P0） | State |
| Output（`output/mod.rs`） | 出力 | 出力の口 | 16.1 | — | Service・Event |
| SilentOutput（`output/silent.rs`） | 出力 | 時計で進む出力 | 6.3, 11.3, 16 | — | Service |
| XaOutput（`output/xaudio/`） | 出力 | XAudio2 の実装 | 1.1, 1.2, 6.3, 11, 12.4, 18 | bindings・dynlib（P0） | Service |
| stream（`stream/`） | 読み込み | 読み手のスレッド・ループ・シーク | 2.5, 2.6, 3, 5.4 | Reader（P0） | Service・Event |
| Reader（`reader/mod.rs`） | 読み込み | 読み手の口と形式の見分け | 2.1, 2.7, 2.13, 15.12, 15.13 | — | Service |
| SymphoniaReader | 読み込み | wav・Ogg Vorbis・FLAC・MP3 | 2.1, 3.7 | symphonia（P0） | Service |
| dynlib | 土台 | DLL の動的な読み込み | 11.1 | bindings（P0） | Service |

### 呼び手の口

#### Mixer と公開の型

| Field | Detail |
|-------|--------|
| Intent | 呼び手のスレッドで値を検査し、番号を発行し、伝言を送って制御を返す |
| Requirements | 1.7, 1.8, 2.2, 5.10, 6.8, 12.1, 12.5, 12.6, 12.8, 13.1, 13.2 |

**Responsibilities & Constraints**

- 音量・速度・バランスが NaN なら、伝言を送らずに `Error::InvalidValue` を返す（1.8）。範囲の外なら端の値に収め、`warn!` を 1 行出す（1.7・5.10）。
- 番号は、プロセスに 1 つの `AtomicU64` を 1 ずつ進めて発行し、使い回さない（2.2）。
- 送り口は `Arc<Shared>` の中の `Mutex<Option<Sender<Msg>>>` で持つ。`Mixer` は `Clone`・`Send`・`Sync` である。ロックの中でするのは、番号の発行と `send` だけである（上限なしの queue なので待たない）。
- `close` は、ロックの中で Close を送り、送り口を外す。`Shared` の `Drop`（最後の `Mixer` が無くなったとき）も同じことをする（12.5）。閉じた後は、`play` が `Error::Closed` を返し、ほかの命令は `Error::Closed` の入った返事の口を返す（12.6）。
- `Mixer` 1 つが、エンジンのスレッド 1 本と XAudio2 の実体 1 つを持つ。2 つ開けば、番号を発行する数のほかは、互いに何も共有しない（12.8）。
- 名前に `flele` を入れない。スレッドの名前は `mixer`・`audio-reader-<番号>` にする（14.6）。

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

##### Service Interface

```rust
/// 時刻と長さは 100ns を 1 とする i64。音量・速度・バランスは f32 の百分率。
impl Mixer {
    pub fn open(sink: impl FnMut(Notice) + Send + 'static) -> Result<Mixer, Error>;
    pub fn play(&self, request: PlayRequest) -> Result<SoundId, Error>;
    pub fn stop(&self, id: SoundId) -> Reply<()>;
    pub fn pause(&self, id: SoundId) -> Reply<()>;
    pub fn resume(&self, id: SoundId) -> Reply<()>;
    pub fn seek(&self, id: SoundId, to: SeekTo) -> Reply<()>;
    pub fn set_volume(&self, id: SoundId, volume: f32) -> Reply<()>;
    pub fn set_rate(&self, id: SoundId, rate: f32) -> Reply<()>;
    pub fn set_balance(&self, id: SoundId, balance: f32) -> Reply<()>;
    pub fn fade(&self, id: SoundId, fade: Fade) -> Reply<()>;
    pub fn set_bus_volume(&self, bus: Bus, volume: f32) -> Result<(), Error>;
    pub fn set_bus_muted(&self, bus: Bus, muted: bool) -> Result<(), Error>;
    pub fn set_master_volume(&self, volume: f32) -> Result<(), Error>;
    pub fn set_master_muted(&self, muted: bool) -> Result<(), Error>;
    pub fn set_ducking(&self, ducking: Ducking) -> Result<(), Error>;
    pub fn status(&self) -> Reply<Snapshot>;
    pub fn prepare_output(&self) -> Result<(), Error>;   // 前もって出力を開く（最初の音の遅れを避ける）
    pub fn close(&self) -> Reply<()>;
}

impl<T> Reply<T> {
    pub fn try_take(&self) -> Option<Result<T, Error>>;
    pub fn wait(self) -> Result<T, Error>;
}

/// 時刻の「今」（`dola::now()` と同じ値）。フェードの命令の時刻を作るのに使う。
pub fn now() -> i64;

pub struct PlayRequest {
    pub path: PathBuf,
    pub bus: Bus,
    pub volume: f32,            // 0〜100。既定 100
    pub rate: f32,              // 1〜400。既定 100
    pub balance: f32,           // -100〜100。既定 0
    pub start: Position,        // 既定 Frame(0)
    pub looping: Looping,       // 既定 Off
    pub paused: bool,           // 既定 false
    pub fade_in: Option<FadeIn>,
}
pub enum Bus { Bgm, Voice, Effect, Ambient }
pub enum Position { Frame(u64), Time(i64) }
pub enum Looping { Off, Whole, Range { start: u64, end: u64 }, FromTags }
pub enum SeekTo { Frame(u64), Time(i64), TimeDelta(i64) }
pub struct Fade { pub target: f32, pub duration: i64, pub at: i64, pub stop_at_end: bool }
pub struct FadeIn { pub duration: i64, pub at: i64 }
pub struct Ducking { pub depth: f32, pub attack: i64, pub release: i64 } // 既定 40・200 ms・600 ms

pub enum Notice {
    Ended { id: SoundId, time: i64, reason: EndReason },
    Looped { id: SoundId, time: i64 },
}
pub enum EndReason { Completed, Stopped, Failed { kind: FailureKind, message: String } }
pub enum FailureKind { Open, Unsupported, Read, Limit, OutOfRange }
pub enum Error { Closed, InvalidValue, NoSuchSound, OutOfRange, NotSeekable, Limit, Thread }
```

- Preconditions: なし（どの値でも panic しない）。
- Postconditions: `play` が `Ok(id)` を返した音には、`Notice::Ended { id, .. }` がちょうど 1 回届く。`Err` を返したときは、番号も知らせも無い。
- Invariants: `sink` を呼ぶのはエンジンのスレッドだけで、音ごとの知らせは起きた順に届く。flele は知らせを溜めない。
- `Reply` は捨ててよい（エンジンは、受け取り手のいない返事を黙って捨てる）。エンジンが返事を出す前に閉じたら、`Error::Closed` になる。
- `PlayRequest` は `PlayRequest::new(path, bus)` で既定の値を持ち、欄を直に書き換えて使う。破壊的な変更を気にしないので、`#[non_exhaustive]` は付けない（dola と同じ方針）。
- `SoundStatus::to_request()` が、読み出した位置・音量・速度・バランス・ループの区間を入れた `PlayRequest` を返す（10.4）。一時停止も引き継ぎ（2.3）、途中のフェードは引き継がない（音量は読んだ時の値）。位置とループは `PlayRequest` と同じ型で持つので、ファイルを開く前に読み出しても、頼まれた始まりとループのまま鳴らし直せる。

**Implementation Notes**

- Integration: `sound-canon-tags` は、`sink` の中で自分の受け口（`mpsc`）へ送り、World の側で毎フレーム `try_iter` で受ける。`sink` を待たせるとエンジンが止まるので、README に「すぐ戻ること」を書く。
- Validation: `api_tests.rs` が、NaN・範囲の外・閉じた後・番号の重なりの無さを確かめる。
- Risks: `sink` が panic すると、エンジンのスレッドが終わる。呼び手のコードの誤りとして扱い、`error!` を 1 行出してスレッドを終える。開いている音の知らせは出ず、待っている返事と後の命令は `Error::Closed` になる。

##### State（`Snapshot`）

```rust
pub struct Snapshot {
    pub time: i64,                 // この状態を読んだ時刻（10.8）
    pub master: BusStatus,
    pub buses: [BusStatus; 4],     // Bus の並びの順
    pub duck: f32,                 // BGM に掛けている割合（0〜100）
    pub sounds: Vec<SoundStatus>,  // 新しく鳴らした順（番号の大きい順）
}
pub struct BusStatus { pub volume: f32, pub muted: bool }
pub struct SoundStatus {
    pub id: SoundId, pub bus: Bus, pub path: PathBuf,
    pub loading: bool,                  // 読み込み中（10.6）
    pub paused: bool,                   // 一時停止している。読み込み中でも持つ（10.1）
    pub sample_rate: Option<u32>,       // 読み込み中は None（10.6）
    pub position: Position,             // 今の位置（サンプルの番号）。ファイルを開くまでは、頼まれた始まりの位置
    pub length: Option<u64>,            // 見積もりしか無ければ None（10.7）
    pub volume: f32, pub rate: f32, pub balance: f32,
    pub looping: Looping,               // Off か、解いた後の区間（Range。長さが分からない音声の全体は終わりが u64::MAX）。ファイルを開くまでは、頼まれたループ
    pub fade: Option<FadeStatus>,       // 目標・終わりの時刻・終わったら止めるか（10.2）
}
```

### エンジン

#### Core と SoundEntry

| Field | Detail |
|-------|--------|
| Intent | 伝言と時刻を受けて、音の一覧と出力を進める受け身の部品 |
| Requirements | 1.1, 1.9, 1.10, 2.3, 2.4, 2.10, 2.11, 5, 8, 9, 10, 12.2, 12.3 |

**Responsibilities & Constraints**

- スレッドも時計も持たない。時刻は、呼ぶ側（`engine/mod.rs` のループか、テスト）が渡す。
- 音の一覧は `BTreeMap<SoundId, SoundEntry>` で、終わった音は取り出して捨てる（12.9）。
- 命令の 1 つが失敗しても、記録を 1 行出して次を処理する（12.3）。
- 系統で分かれる処理は、gain（系統の音量）・duck・limits の 3 か所だけに置く（1.9）。

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [x]

##### Service Interface

```rust
pub(crate) enum Msg { Command(Command), Output { from: u64, event: OutputEvent }, Reader(ReaderEvent), Close(Option<ReplySender<()>>) }  // Drop から閉じるときは None

impl Core {
    pub(crate) fn new(outputs: Box<dyn OutputFactory>, readers: Box<dyn ReaderSpawner>, inbox: Sender<Msg>) -> Core;   // inbox は、出力と読み手が合図を入れる受け口
    pub(crate) fn handle(&mut self, msg: Msg, now: i64);
    pub(crate) fn on_deadline(&mut self, now: i64);
    pub(crate) fn next_deadline(&self) -> Option<i64>;
    pub(crate) fn flush(&mut self, now: i64);                 // 音量をまとめて書く
    pub(crate) fn drain_notices(&mut self) -> std::vec::Drain<'_, Notice>;
    pub(crate) fn is_closed(&self) -> bool;                   // 閉じた後の片付けが終わったか
}
```

- エンジンのスレッドのループ（`engine/mod.rs`）は、`next_deadline` までの `recv_timeout` で待ち、届いた伝言を `handle` に渡し、受け口が空になったら `on_deadline` を呼んでから、`flush` を 1 回呼び、`drain_notices` の知らせを `sink` へ渡す。伝言が続けて届くときは、5 ミリ秒ごとに区切って `flush` を呼ぶ（区切らないと、知らせと音量の書き込みがいつまでも待たされる）。締め切りが無ければ、期限なしの `recv` で待つ。Close の後も、`is_closed` が真になるまで合図と締め切りを処理し続け、それから `close` の返事を出して終わる。
- `handle` と `on_deadline` は、初めに `Output::advance(now)` を呼び、時計で進む出力が返した合図を、受け口から届いた合図と同じ道で処理する。
- 出力の組み立てと作り直しは、`handle` の中で長くて 0.7 秒掛かる。`OutputFactory::attach` が終えた時刻を返すので、`Core` は、それ以後の計算（voice を始める時刻・フェードの値・締め切り）にその時刻を使う。
- 時計を読む関数は `lib.rs` に 1 つだけ置く（`crate::now`。中身は `dola::now().as_ticks()`）。エンジンのループと XAudio2 のコールバックは、同じ関数を使う（13.2）。
- 締め切りになるのは、未来の命令の時刻、「終わったら止める」つきのフェードの終わり、出力を止めるまでの 5 秒、絞りを待つ voice の 60 ミリ秒、喪失の見張りの 1 秒、作り直しの 2 秒、組み立てた出力を据えるのを待つ 0.5 秒、時計で進む出力の次の合図である。

##### State Management

- `SoundEntry` が持つもの: 系統・パス・状態（読み込み中・鳴っている・一時停止）・音量の `Ramp`・「終わったら止める」の印・速度・バランス・ループの区間・`SourceInfo`・読み手とのつなぎ（`ReaderLink`）・voice の番号・出力へ渡したブロックの列・絞りの印・シークの世代。
- 読み込み中に届いた変更は `SoundEntry` に書くだけで、voice を作るときにその値を使う（2.10）。読み込み中のシークは、ファイルを開いてから読み手に頼み、鳴り始めの位置だけが変わる（それまで状態の位置は、頼まれた始まりのまま）。
- **シーク**: 長さが分かっていて位置が外なら、またはループする音で位置が区間の終わり以降なら、その場で `Error::OutOfRange` を返す。それ以外は読み手に頼み、読み手が成功を返してから、音を切り替える（絞る → 古い voice を壊す → 新しい世代のブロックで voice を作る）。読み手が失敗を返したら、読み手は元の位置へ戻り、エンジンは何も変えずに誤りを返す（5.6）。「今の位置からの差」は、命令を処理する時点の位置に足して求める（5.13）。
- **時間から位置への換算**: `サンプルの番号 = 時間 × サンプリング周波数 ÷ 10^7` を、dola と同じ丸め（最も近い整数・中間は 0 から遠い側）で求める（5.12）。

**Implementation Notes**

- Integration: 系統を知らない部品（stream・reader・Output）には系統を渡さない。Output には、voice をつなぐ先として `Bus` だけを渡す。
- Validation: `core_*_tests.rs` が、時計で進む出力と合成の読み手で、命令の列と時刻を与えて、知らせ・出力への書き込みの記録・状態の読み出しを確かめる。
- Risks: 1 ファイルが 1,000 行を超えやすい。音ごとの操作は `sound.rs`、終わりは `finish.rs`、出力の切り替えは `output_state.rs` へ分ける。

#### finish

| Field | Detail |
|-------|--------|
| Intent | 終わりの知らせを 1 回だけ出し、voice と読み手を片付ける |
| Requirements | 4.4, 5.3, 6.1, 6.2, 6.5, 6.6, 12.4, 12.5, 17.1, 17.4 |

**Contracts**: Service [ ] / API [ ] / Event [x] / Batch [ ] / State [ ]

##### Event Contract

- Published events: `Notice::Ended`（どの音にも 1 回）・`Notice::Looped`（ループの戻りのたび）。
- Ordering / delivery guarantees: 1 つの音の知らせは、起きた順に届く。`Ended` の後に、その音の知らせは出ない。`time` は起きた時刻で、受け取った時刻ではない（6.6）。
- 終わらせた音の voice は、鳴っていたなら「絞ってから壊す列」へ移し、区切りの合図を 4 回受けてから壊す。合図が来ないとき（デバイスが止まったとき）は、60 ミリ秒の締め切りで壊す。60 ミリ秒は、最後に届いた合図（1 つも届いていなければ、絞り始め）から数える。絞り始めから数えると、処理が遅れて合図をまとめて受けたときに、まだ聞こえる voice を切ってしまう。
- 閉じるときも同じ順を踏む。鳴っている voice の絞りの印を立て、区切りの合図を 4 回（来なければ 60 ミリ秒）待ってから、出力を壊し、`close` の返事を出す。鳴っていなければ、その場で壊す。読み手には止める伝言を送り、スレッドの終わりは待たない（読み手は、今のブロックを作り終えたら自分で終わる）。

#### gain

| Field | Detail |
|-------|--------|
| Intent | 音・系統・マスターの実際の大きさを 1 か所で計算し、変わった分だけ出力へ書く |
| Requirements | 1.2, 1.3, 1.4, 1.5, 1.6, 4.1〜4.12, 7.7, 13.3, 13.4, 17.1, 17.2, 17.3 |

**Responsibilities & Constraints**

- 値は 3 段に分けて書き、掛け合わせは XAudio2 のつなぎ（元の voice → 系統のサブミックス → マスター）が行う（1.2）。

| 書く先 | 値 |
|---|---|
| 元の voice | 音の音量（`Ramp` の今の値）× 絞りの印（立っていれば 0） |
| 系統のサブミックス | 系統の音量 ×（ミュートなら 0）×（BGM だけ）ダッキングの割合 |
| マスター | マスターの音量 ×（ミュートなら 0） |

- `Ramp { from, to, start, duration }` の値は、`start` より前は `from`、`start + duration` 以後は `to` ちょうど、その間は直線である（4.1〜4.3・4.11・13.3・13.4）。フェード・フェードイン・ダッキングは、全部この 1 つの型で表す。
- 新しいフェードの `from` は、前の `Ramp` の、`min(命令の時刻, 今)` での値にする（4.7・13.3・13.4）。音量を直に変えたら、長さ 0 の `Ramp` に置き換える（4.8）。
- フェードは一時停止の間も時刻で進む（4.10）。一時停止の間は書く先が鳴っていないので、値は読み出しと再開のときに計算する。
- フェードインは `Ramp { from: 0, to: 音の音量, start: 命令の時刻, duration }` である。鳴り始めが遅れたら、その時刻の途中の値から鳴る（4.5）。
- **動かす幅の上限**: `flush` が書く値は、前に書いた値から、1 回の区切りに全幅（0〜1）の 1/3 までしか動かさない。voice・サブミックス・マスターのどれにも効く。voice を作るときの初めの値には効かない。
- **書くのは `Core::flush` だけ**である。voice を作るときの初めの値も、同じ計算の関数から取る。`flush` は、鳴っている voice・サブミックス・マスターの値を計算し、前に書いた値と違うものだけを書き、最後に `Output::commit` を 1 回呼ぶ。同じ `flush` で書いた値は、同じ区切りで効く（4.6・9.3）。
- 書く値は、「今」でなく「今＋区切り 1 回分」の時刻の値にする。書いた値は次の区切りの頭で効くので、こうすると、フェードの終わりの時刻に音量が目標の値になっている（4.3）。状態の読み出しは、「今」の値を返す。
- 動いている `Ramp` が鳴っている音・BGM のダッキングにある間と、絞りを待つ voice がある間と、書く値がまだ目標に着いていない間と、最後に書いた値が効くまでの間だけ、出力に区切りの合図を頼む（`Output::request_ticks`）。合図は区切りごと（普通は 10 ミリ秒）に届く（4.12）。
- 動かす幅の上限は、今の区切りが始まったときの値から数える。区切りの変わり目は合図で知る。受け口を読み終えてから `commit` までの、ごく短い間に次の区切りが始まると、1 回だけ上限を超えることがある（次の合図で直る）。音声のスレッドと待ち合わせないと防げないので、受け入れる。
- 鳴っている音が無い系統とマスターには、上限を掛けずに書く。`start` はすぐに効くので、voice を始める直前にも、この分だけは書いて `commit` する（`flush` のほかに書くのは、ここだけ）。

**Contracts**: Service [x] / API [ ] / Event [ ] / Batch [ ] / State [ ]

**Implementation Notes**

- Validation: `gain_tests.rs` が、`Ramp` の途中と終わりの値、遅れた更新、過去と未来の命令の時刻、上書き、動かす幅の上限（大きな切り替えが 3 回に分かれ、小さな動きはそのまま通る）を確かめる。`core_fade_tests.rs` が、同じ命令の時刻の 2 つの音が同じ `commit` で同じ進み具合になることを確かめる。
- Risks: 区切りが 20 ミリ秒を超える機械では、更新の間隔が区切りと同じになる〔仮定: この機械と普通の機械は 10 ミリ秒〕。

#### duck

| Field | Detail |
|-------|--------|
| Intent | ボイスが鳴っているかどうかから、BGM に掛ける割合の `Ramp` を作る |
| Requirements | 7.1〜7.10 |

- 「ボイスが鳴っている」は、ボイスの系統に、鳴っている（一時停止でない）音が 1 つ以上あり、ボイスの系統がミュートでなく、音量が 0% でないことである（7.8・7.10）。
- 鳴っていない → 鳴っている: `Ramp { from: 今の割合, to: 深さ, start: 鳴り始めの時刻, duration: 下げる時間 }`（7.1・7.4）。
- 鳴っている → 鳴っていない: `Ramp { from: 今の割合, to: 100, start: 最後のボイスが終わった時刻, duration: 戻す時間 }`（7.3）。
- 設定を変えても、今の `Ramp` は変えない。次に切り替わるときから使う（7.6）。
- 割合は BGM のサブミックスだけに掛ける。音の音量には触らない（7.7・7.9）。
- 戻る途中で下げ直すとき、下げる時間は決めた時間（200 ミリ秒）をそのまま使う（残りの幅に合わせて縮めない）。

#### limits

| Field | Detail |
|-------|--------|
| Intent | 効果音 32・開いている音 64 の判定 |
| Requirements | 8.1〜8.7 |

- 開いている音が 64 のときの `Play` は、音を作らずに `Failed { kind: Limit }` で終わらせる（8.7）。
- 効果音を始めるとき（最初のブロックが届いて voice を始める直前と、再開の直前）に、鳴っている効果音を数える。32 なら、ループしない最も古い（番号の小さい）効果音を「止められた」で終わらせてから始める（8.4）。全部がループなら、新しい音を `Failed { kind: Limit }` で終わらせ（8.5）、再開なら `Error::Limit` を返す（8.6）。

#### routing

| Field | Detail |
|-------|--------|
| Intent | 音声のチャンネルを、出力のチャンネルへ割り振る行列を作る |
| Requirements | 5.8 |

```rust
pub(crate) fn output_matrix(source: &ChannelLayout, output: &OutputFormat, balance: f32) -> Vec<f32>;
```

- 手順は 3 つで、結果を 1 つの行列にまとめる。
  1. 音声を左右 2 本に畳む。1 チャンネルは左右へ 1.0 ずつ。2 チャンネルはそのまま。3〜8 チャンネルは、チャンネルの位置で畳む（前左 → 左 1.0・前右 → 右 1.0・中央 → 左右 0.707・低音は捨てる・後ろと横の左 → 左 0.707・後ろと横の右 → 右 0.707）。位置が分からないときは、WAV の決まりの並び（3: 前左・前右・中央、4: 前左・前右・後左・後右、6: 5.1、8: 7.1 ほか）として扱う。9 チャンネル以上は「形式を読めない」にする。
  2. バランスを掛ける。`b`（-100〜100）に対し、左 = `b > 0` なら `1 − b/100`、右 = `b < 0` なら `1 + b/100`、ほかは 1（反対側だけを直線で下げる）。
  3. 出力のチャンネルへ置く。出力が 2 チャンネル以上なら、左右を前左・前右に置き、ほかは 0。1 チャンネルなら、左右の平均。
- 行列は、`sound.rs` の `SoundEntry::matrix` だけが作る。出力へ入る道は 2 つで、voice を作るとき（`build_voice` の `VoiceSpec`）と、バランスを変えたとき（`apply_routing`）である。voice は、鳴り始め・シーク・出力の入れ替えのたびに作り直す。`flele-spatial-effects` は、行列の値を `SoundEntry::matrix` に、voice ごとのほかの値（フィルタなど）を `build_voice` に、出力ごとの値（エフェクト）を `reapply_all` に重ねる。

#### output_state

| Field | Detail |
|-------|--------|
| Intent | 出力の 4 状態（Closed・Running・Suspended・Silent）の切り替えと、voice の作り直し |
| Requirements | 2.11, 11.1〜11.6, 18.1〜18.4 |

**Responsibilities & Constraints**

- **組み立て**: 最初の音（先読みを含む）か、前もって開くこと（`prepare_output`）を頼まれたときに `OutputFactory::attach` を呼ぶ（18.1・18.6）。前もって開いた後、鳴らす音が無ければ、5 秒で止める。失敗したら、`warn!` を 1 行出して Silent に入る（11.1）。
- **止める**: 鳴らす音が無くなった時刻から 5 秒たったら `Output::suspend`（`StopEngine`）を呼ぶ（18.2）。鳴らす音ができたら `Output::resume`（`StartEngine`）を呼ぶ（18.4）。
- **喪失に気付く道は 3 つ**: ① `OutputEvent::Lost`（`OnCriticalError`）② `resume` と voice の操作の失敗（後から届く `OutputEvent::VoiceError` と、値を返さない書き込み・`commit` の失敗を知らせる `OutputEvent::Failed` を含む） ③ 見張り（Running で、ブロックを持って始めている voice があるのに、1 秒の間、そのどれの鳴らし終えたフレームの数も進まない。読み込みが追いつかずブロックが空の voice は数えない）。見張りは出力を据えた時点から始める。数え直すのは、見ていた voice のどれかが進んだときと、見ていた voice が 1 つも残っていないときだけで、新しく始まった voice だけでは数え直さない。どれも同じ関数（`enter_silent`）へ入る。既定のデバイスの切り替えに XAudio2 が失敗したときも ① で来る（11.5）。
- **Silent に入る**: `warn!` を 1 行出し、XAudio2 の出力を捨て、時計で進む出力の上に全部の音の voice を作り直す（11.2）。鳴らす音がある間だけ `attach` を試す。前の試しを終えてから 2 秒たっていれば入った直後に、そうでなければ 2 秒たったときに試し、その後は 2 秒おきに試す（組み立てられても鳴らせないデバイスで、試しが休みなく続かないようにする）。鳴らす音が無い状態から 1 つできたときは、前の試しから 2 秒たっていれば、すぐに試す。失敗は記録しない（11.6）。成功したら、鳴らし切った音が追いつくまで（長くて 0.5 秒）待ってから出力を据え、XAudio2 の上に voice を作り直す（11.4）。`info!` の 1 行は、据えた出力の voice が初めて進んだとき（ブロックを鳴らし終えたときを含む）に出す。それまでにまた失っても `warn!` は出さない（`debug!`・11.6）。据えて鳴らせなかったときは、その時刻から 2 秒を数える。据える前に `Lost` が届いたら、その出力を捨てて次の試しを待つ。
- **`reapply_all`**: 出力を組み立てた後と作り直した後に必ず通る 1 つの関数。出力の形（チャンネル数・チャンネルの並び・区切りの長さ）を受け取り、マスターと系統の音量、全部の音の voice・行列・速度を書き直す。`flele-spatial-effects` は、定位とエフェクトの戻しをこの関数に足す。

**Implementation Notes**

- Validation: `core_output_tests.rs` が、`attach` の失敗と成功、`Lost`、見張り、5 秒、再開を、時刻を進めて確かめる。位置が受け渡しの前後でつながることも確かめる。
- Risks: デバイスを全部失ったことには、実機で、見張りの 1 秒を待たずに気付いた（2026-12-23・`research.md` の「実機の確かめ」）。3 つの道のどれが先だったかは、記録に出ないので分からない。

### 出力

#### Output（口）

| Field | Detail |
|-------|--------|
| Intent | エンジンが出力へ頼む操作と、出力がエンジンへ返す合図 |
| Requirements | 16.1 |

**Contracts**: Service [x] / API [ ] / Event [x] / Batch [ ] / State [ ]

##### Service Interface

```rust
pub(crate) trait OutputFactory: Send {
    /// 組み立ては長くて 0.7 秒掛かる。2 つ目の値は、組み立てを終えた時刻（失敗でも返す）。
    fn attach(&mut self, events: OutputEventSender, now: i64) -> (Result<Box<dyn Output>, OutputError>, i64);
}
pub(crate) trait Output {
    fn format(&self) -> OutputFormat;      // チャンネル数・チャンネルの並び・区切りの長さ
    fn create_voice(&mut self, spec: &VoiceSpec) -> Result<VoiceId, OutputError>;
    fn submit(&mut self, voice: VoiceId, block: Arc<Block>, skip_frames: u32) -> Result<(), OutputError>;
    fn start(&mut self, voice: VoiceId) -> Result<(), OutputError>;
    fn stop(&mut self, voice: VoiceId) -> Result<(), OutputError>;
    fn frames_played(&self, voice: VoiceId) -> u64;      // voice を作ってからの通しの数。減らない。合図より先へ進んでいてよい
    fn block_done(&mut self, voice: VoiceId, seq: u64);  // エンジンが終わりの合図を処理した。出力は、そのブロックを手放してよい
    fn set_voice_gain(&mut self, voice: VoiceId, gain: f32);
    fn set_voice_matrix(&mut self, voice: VoiceId, matrix: &[f32]);
    fn set_voice_ratio(&mut self, voice: VoiceId, ratio: f32);
    fn destroy_voice(&mut self, voice: VoiceId);
    fn set_bus_gain(&mut self, bus: Bus, gain: f32);
    fn set_master_gain(&mut self, gain: f32);
    fn commit(&mut self);
    fn request_ticks(&mut self, on: bool);
    fn suspend(&mut self);
    fn resume(&mut self) -> Result<(), OutputError>;
    fn advance(&mut self, now: i64, events: &mut Vec<OutputEvent>);  // 時計で進む出力だけが使う
    fn next_deadline(&self) -> Option<i64>;                          // 同上
}
pub(crate) struct VoiceSpec { pub bus: Bus, pub sample_rate: u32, pub channels: u16, pub gain: f32, pub matrix: Vec<f32>, pub ratio: f32 }
```

##### Event Contract

- Published events: `OutputEvent::BlockEnded { voice, seq, time }`・`Tick { time }`・`Lost { code }`・`VoiceError { voice, code }`・`Failed { code, operation }`（値を返さない操作の失敗）。エンジンへは、出力ごとの番号を付けて送り、前の出力から遅れて届いた合図を捨てる。
- Ordering / delivery guarantees: 1 つの voice の `BlockEnded` は、入れた順に届く。`time` は、合図が起きた時刻（XAudio2 ではコールバックの中で読む）。壊した voice の合図は、後から届いても、エンジンが `VoiceId` で見分けて捨てる。

#### SilentOutput（時計で進む出力）

| Field | Detail |
|-------|--------|
| Intent | デバイスを使わず、渡されたブロックを時刻の計算で消化する |
| Requirements | 6.3, 11.3, 16.1, 16.2, 16.3 |

- **ブロックが無い間**: 動いている voice は、ブロックが無い間も進んだものとする。進めなかった量を貯め、遅れて入ったブロックを、本来の時刻に鳴らし終えたものとして消化する（`BlockEnded.time` は過去の時刻になる）。聞く人が居ないので、読み手を待たない（11.3）。本物のデバイスの代わりに使うテストのときだけ、ブロックが無い間は待つ切り替え（`Probe::waits`）を使う。
- voice ごとに、ブロックの列・速度・「始めた時刻と、そのときの位置」を持つ。`advance(now)` は、`過ぎた時間 × 速度 × サンプリング周波数` の分だけ列を消化し、ブロックが終わるはずだった時刻を入れた `BlockEnded` を返す。処理が遅れても、時刻は計算した値になる（6.3 の「デバイスが無い間は計算で求める」）。
- `request_ticks(true)` の間は、区切りの長さ（10 ミリ秒）ごとに `Tick` を返す。`next_deadline` は、次のブロックの終わりと次の `Tick` の早い方を返す。
- テストのときだけ、受けた操作の記録（voice を作る・入れる・始める・止める・壊す・音量・行列・`commit`・`suspend`・`resume`）と、入れられたサンプルの列を持つ（`#[cfg(test)]`）。
- テストのときだけ、終わりの合図を 1 つ遅らせて返す切り替えを持つ。鳴らし終えたフレームの数が合図より先へ進んだ状態を作り、位置の計算を確かめるために使う。
- 壊す順の記録は、XAudio2 と同じ「元の voice → サブミックス → マスター」にする。

#### XaOutput

| Field | Detail |
|-------|--------|
| Intent | XAudio2 の組み立て・voice の持ち方・コールバックを 1 つの入れ物に閉じる |
| Requirements | 1.1, 1.2, 4.6, 5.7, 6.3, 6.4, 6.7, 11.2, 11.5, 12.4, 18.2, 18.3, 18.4 |

**Responsibilities & Constraints**

- **組み立て**（`attach`・エンジンのスレッドで呼ぶ）: `xaudio2_9.dll` を `dynlib` で読む → `XAudio2CreateWithVersionInfo` → `CreateMasteringVoice`（デバイスの ID を渡さない・種別は `AudioCategory_GameEffects`）→ マスターのチャンネル数・並び・`IXAudio2Extension::GetProcessingQuantum` を読む → サブミックスを 4 つ（チャンネル数と周波数はマスターと同じ）作る → エンジンのコールバックを登録する。DLL が無い・デバイスが無いは、どちらも `OutputError` で返し、エンジンは Silent に入る。
- **COM の初期化**: XAudio2 の `OutputFactory` が、最初の `attach` で 1 回だけ `CoInitializeEx`（MTA）を呼ぶ。`CoUninitialize` は、`OutputFactory` と作った出力の最後の 1 つが手放された時に呼ぶ（設計の順では、エンジンのスレッドの終わりの `OutputFactory` の `Drop`）。
- **壊す順は型で決める**: `XaOutput` の欄を「voice の表 → サブミックス 4 つ → マスター → `IXAudio2` → エンジンのコールバックの構造体 → DLL」の順に並べ、それぞれの包みの `Drop` が `DestroyVoice`・解放を呼ぶ。Rust は欄を並べた順に壊すので、順を書き換えない限り、元の voice → サブミックス → マスターの順になる。束縛の voice の型は `Clone` できるので、包みの外へ出さない。voice のコールバックの構造体は、その voice の `DestroyVoice` の後に壊す。決定論のテストが確かめるのは、エンジンが出力へ頼む順（全部の voice を壊してから出力を捨てる）である。XAudio2 の中の順は、この欄の並びと、`real_output_test.rs` が落ちずに閉じることで守る。
- **元の voice**: `CreateSourceVoice` を呼ぶのは `voice.rs` の 1 か所で、いつも `XAUDIO2_VOICE_USEFILTER` を付け、`MaxFrequencyRatio` に 4.0 を渡す。形式は、ファイルの周波数とチャンネル数の `f32`（`WAVE_FORMAT_IEEE_FLOAT`）。フィルタの値は既定のまま（公式の文書は「素通しと同じ」と書く〔読〕・フィルタつきで作った voice の定数の信号は 1.0 のまま鳴った〔測〕）。
- **ブロックを生かしておく**: XAudio2 は、入れたブロックのメモリを写さずに読む。包みは、入れたブロックの `Arc` を列で持ち、エンジンが `block_done` で知らせた分と、`DestroyVoice` が戻った後にだけ手放す（壊すときに終わりの合図は来ない〔測〕）。ループする音のブロックが溜まらない（2.5）。
- **コールバック**（`callback.rs`）: `IXAudio2VoiceCallback` と `IXAudio2EngineCallback` は COM でないので、関数の表を `static` で手書きし、先頭に表へのポインターを持つ `#[repr(C)]` の構造体を、voice の包みと `XaOutput` が `Arc` で持つ（`Box` は、動かすだけで中身を独り占めしている扱いになり、XAudio2 のスレッドが読んでいる間は使えない）。構造体は、`VoiceId`・時計の関数（`fn() -> i64`）・受け口の送り口を持つ。
  - `OnBufferEnd`: 時計を読み、`BlockEnded { voice, seq, time }` を送る。`seq` は `pContext` に入れたブロックの通し番号で、ポインターとしては使わない。
  - `OnVoiceError`: `VoiceError` を送る。
  - `OnProcessingPassStart`: 合図を頼まれている間（`AtomicBool`）だけ、時計を読んで `Tick` を送る。
  - `OnCriticalError`: `Lost` を送る。
  - ほかのコールバックは何もしない。どのコールバックも、待たず、ロックを取らず、ファイルを読まない。
- **音量の書き込み**: `set_*_gain`・`set_voice_matrix`・`set_voice_ratio` は、今の操作の組（`OperationSet`）の番号を付けて呼び、`commit` が `CommitChanges` を呼んで番号を進める。`start`・`stop` はすぐに効かせる（組に入れると、失敗が `commit` で起きて呼び手へ返せない）。書き込みと `commit` の失敗は、`debug!` を 1 行出し、`OutputEvent::Failed` でエンジンへ知らせる。
- **止める・始め直す**: `suspend` は `StopEngine`、`resume` は `StartEngine` を呼ぶ。
- **最後のブロック**には `XAUDIO2_END_OF_STREAM` を付ける（voice が空になったことを、XAudio2 が途切れとして数えないようにする）。

**Implementation Notes**

- Integration: 束縛の型は `output/xaudio/` の外へ出さない。`XaOutput` は `Send` でなくてよい（エンジンのスレッドで作り、同じスレッドで壊す）。
- Validation: `real_output_test.rs`（16.6）と、サンプルでの実機の確かめ。`callback.rs` の表の並びは、束縛の `IXAudio2VoiceCallback_Vtbl` の型で検査される。
- Risks: arm64 の実機の動きは確かめていない（README に書く・15.11）。

### 読み込み

#### stream（読み手のスレッド）

| Field | Detail |
|-------|--------|
| Intent | 音 1 つのファイルを開き、ブロックを作ってエンジンへ送る |
| Requirements | 2.5, 2.6, 2.7, 2.9, 2.11, 2.12, 3.1〜3.7, 5.4, 5.6, 6.7 |

**Contracts**: Service [x] / API [ ] / Event [x] / Batch [ ] / State [ ]

```rust
pub(crate) trait ReaderSpawner: Send {
    fn spawn(&mut self, id: SoundId, open: OpenRequest, events: ReaderEventSender) -> Result<Box<dyn ReaderLink>, SpawnError>;   // Err はスレッドを起こせないとき
}
pub(crate) trait ReaderLink {
    fn credit(&self, blocks: u32);
    fn seek(&self, frame: SeekFrame, generation: u32);   // Frame・Time・今の位置からの差を解いた後の値
    // Drop で止める伝言を送る
}
pub(crate) enum ReaderEvent {
    Opened { id: SoundId, info: SourceInfo, looping: Option<(u64, u64)>, start: u64 },
    Block { id: SoundId, generation: u32, block: Arc<Block> },
    SeekDone { id: SoundId, generation: u32, result: Result<u64, Error> },
    Failed { id: SoundId, kind: FailureKind, message: String },
}
pub(crate) struct Block {
    pub seq: u64, pub frames: u32, pub start_frame: u64,   // ファイルの上の位置
    pub last: bool, pub wraps: bool,                       // 最後・この後ろでループの始まりへ戻る
    pub pcm: Box<[f32]>,
}
```

**Responsibilities & Constraints**

- 開く → `SourceInfo` を得る → `region.rs` で始まりの位置とループの区間を検査する → `Opened` を送る → 持っている数（`Credit`）の分だけブロックを作って送る。
- **ループのつなぎ目**: 区間の終わりに着いたら、ブロックを区間の終わりちょうどで切って `wraps` の旗を付け、区間の始まりへ正確にシークして、次のブロックを区間の始まりのサンプルから作る。同じ voice に続けて入れたブロックは切れ目なく鳴るので、無音も飛ばしも重なりも入らない（3.2）。エンジンは、`wraps` のブロックの終わりの合図の時刻で `Notice::Looped` を出す（6.7）。
- **戻りの読み直し**: 読み手は、鳴っている所より 8 ブロック（約 400 ミリ秒）先を作っている。区間の始まりへのシークは、その間に済めば音は途切れない。MP3 は、後ろへのシークでファイルの頭から枠を数え直す〔読〕が、始まりの分を別に持つ仕組みは作らない（Performance の節の確かめに入れる）。
- **`region.rs`**: 区間の始まりが終わり以上・区間が長さの外・始まりの位置が長さの外・ループする音で始まりの位置が区間の終わり以降は `Failed { kind: OutOfRange }`（3.4・2.12・シークの 5.6 と同じ扱い）。区間を省いたループはファイルの全体（3.3）。`FromTags` は、`SourceInfo.loop_tags`（`LOOPSTART` と、`LOOPLENGTH` か `LOOPEND`）を使い、無い・読めない・検査に落ちるときは、全体を区間にして `warn!` を 1 行出す（3.7）。長さが分からない音声では、区間の終わりの検査をせず、区間の終わりより前でファイルが終わったら `Failed { kind: Read }`（3.6）。長さが分からない音声の全体のループは、区間の終わりを `u64::MAX` で表し、ファイルの終わりで始まりへ戻る。長さが分からない音声の区間の終わりに `u64::MAX` を渡されたときも同じに扱うので、読み出した区間で鳴らし直せる（10.4）。
- **途中の失敗**: 読み取りの誤りは `Failed { kind: Read }` を送って終わる（2.9）。
- **panic の扱い**: スレッドの本体を `std::panic::catch_unwind` で包む。symphonia の読み手とデコーダーには `unwrap`・`expect` が在る〔読〕ので、壊れたファイルで panic しうる。捕まえたら `error!` を 1 行出し、`Failed { kind: Read }` を送って終わる。スレッドを起こせなかったとき（`spawn` が `Err`）は、エンジンが音を一覧に入れずに `Failed { kind: Open }` で終わらせる。
- ブロックは 50 ミリ秒分（`サンプリング周波数 ÷ 20` フレーム）。数え方はファイルの周波数である（3.5）。
- 1 つの音につき 1 本のスレッドにするのは、1 つの遅いファイル（ネットワークの先など）が、ほかの音の読み込みを待たせないためである。

**Implementation Notes**

- Validation: `stream_tests.rs` が、サンプルの番号を値にした合成の読み手で、つなぎ目・切り方・旗・シークの世代を確かめる。`region_tests.rs` が検査の枝を確かめる。
- Risks: 読み込みが再生に追いつかないと、voice が空になって音が途切れる。エンジンは、最後でないブロックが鳴り終わって列が空になったら `warn!` を音ごとに 1 回出す。

#### Reader（口）と形式の見分け

| Field | Detail |
|-------|--------|
| Intent | 形式ごとの読み手を、同じ口の後ろに置く |
| Requirements | 2.1, 2.7, 2.8, 2.13, 15.12, 15.13 |

```rust
pub(crate) trait Reader: Send {
    fn info(&self) -> &SourceInfo;
    /// out に最大 max_frames フレームを足し、足したフレームの数を返す。0 はファイルの終わり。
    fn read(&mut self, out: &mut Vec<f32>, max_frames: usize) -> Result<usize, ReadError>;
    /// 次の read が frame ちょうどから始まるようにする。
    fn seek(&mut self, frame: u64) -> Result<(), ReadError>;
}
pub(crate) struct SourceInfo {
    pub sample_rate: u32,
    pub channels: ChannelLayout,
    pub length: Option<u64>,           // 正しく分かるときだけ
    pub seekable: bool,
    pub loop_tags: Option<LoopTags>,   // LOOPSTART・LOOPLENGTH・LOOPEND（在った物だけ）
}
pub(crate) fn open(path: &Path) -> Result<Box<dyn Reader>, OpenError>;   // OpenError は FailureKind と説明の文を持つ
```

- `open` は、ファイルを開いて頭の 16 バイトを読み、形式を見分ける。

| 頭の並び | 形式 | 読み手 | 機能 |
|---|---|---|---|
| `RIFF`…`WAVE` | wav | SymphoniaReader | `wav` |
| `OggS` | Ogg（Vorbis） | SymphoniaReader | `vorbis` |
| `fLaC` | FLAC | SymphoniaReader | `flac` |
| `ID3`・MPEG の枠の頭 | MP3 | SymphoniaReader | `mp3` |
| ほか（WMA・MIDI・MP4・AAC ほか） | — | — | — |

- 機能が切られている形式は、`FailureKind::Unsupported` と、「機能 `mp3` が切られている」のように機能の名前を入れた説明の文を返す（15.13）。見分けられない形式と、中身のコーデックを読めないファイル（Ogg の中の Opus など）も `Unsupported` である（2.7）。開けないファイルは `FailureKind::Open`。
- 機能と依存の対応（`Cargo.toml`）:

| 機能 | 入れるもの |
|---|---|
| `wav` | `dep:symphonia`・`symphonia/wav`・`symphonia/pcm`・`symphonia/adpcm` |
| `vorbis` | `dep:symphonia`・`symphonia/ogg`・`symphonia/vorbis` |
| `flac` | `dep:symphonia`・`symphonia/flac` |
| `mp3` | `dep:symphonia`・`symphonia/mp3`・`symphonia/id3v2`（頭の ID3v2 のタグを読み飛ばす読み手。入れないと、絵の入った大きいタグの MP3 を見分けられない〔読〕。クレートは増えない） |

- symphonia の 4 つを全部切ると、`reader/symphonia.rs` も symphonia も組み込まれない。
- 形式を足すときは、読み手のファイルと、見分けの表の 1 行と、機能を足す。公開の口は変わらない（2.13）。
- ファイルは `std::fs::File::open` で開く。Windows では、読み・書き・削除の共有が既定で付く〔読〕ので、鳴らしている間も、ほかのプログラムがファイルを読める・置き換えられる。

#### SymphoniaReader

| Field | Detail |
|-------|--------|
| Intent | symphonia で wav・Ogg Vorbis・FLAC・MP3 を読む |
| Requirements | 2.1, 2.7, 3.5, 3.7, 10.7 |

- 位置は、エンコーダーが足した先頭と末尾の余分を除いた番号である（symphonia のデコーダーが既定で切り落とす〔読〕）。MP3 は、LAME のタグが在るときだけ余分の長さが分かる。タグの無い MP3 では、デコードした最初のサンプルを 0 と数える（README に書く）。
- `seek` は `SeekMode::Accurate` で移り、目的の位置までの余りを読み捨てる〔読〕。
- **長さが見積もりしか無い音声**: MP3 で、トラックに末尾の余分の長さ（`padding`）が無いときは、長さを `None` にし、パケットの `trim_end` を 0 に直してからデコードする。symphonia は、見積もった長さを超えた分を `trim_end` で切るが、パケットそのものはファイルの終わりまで返す〔読〕ので、これで末尾が切れなくなる。
- **コメントのタグ**: `format.metadata()` の改訂の `media.tags` から、`raw.key` が `LOOPSTART`・`LOOPLENGTH`・`LOOPEND`（大文字と小文字を区別しない）のものを読む。Ogg Vorbis と FLAC のコメントは、どちらもこの形で出る〔読〕。
- 周波数が XAudio2 の受ける範囲の外、チャンネルが 9 以上のファイルは `Unsupported`。
- symphonia は記録を `log` クレートに出す。flele は `tracing` へ渡す仕掛けを持たない（全体の受け手を置くのはアプリの仕事で、areka では `tracing-subscriber` が入れる `tracing-log` が受ける）。flele が呼び手に伝える失敗は、自分の `warn!` 1 行と知らせで出す。

#### dynlib

| Field | Detail |
|-------|--------|
| Intent | DLL を使うときに読む |
| Requirements | 11.1 |

- `dynlib.rs`: `LoadLibraryExW`（`LOAD_LIBRARY_SEARCH_SYSTEM32`）と `GetProcAddress` の薄い包み。`Library::open(name)` と `Library::get::<F>(symbol)` を持ち、`Drop` で `FreeLibrary` する。XAudio2（`xaudio2_9.dll` の `XAudio2CreateWithVersionInfo`）が使い、`flele-wma-decode` も同じ物を使う。普通の束縛（`link!`）で結ぶと、DLL が無い Windows で実行ファイルが起動しなくなるためである。

### 束縛

- `flele.txt`（いつも使う）: `IXAudio2`・`IXAudio2Extension`・`IXAudio2SourceVoice`・`IXAudio2SubmixVoice`・`IXAudio2MasteringVoice`・`IXAudio2Voice` の使うメソッド、`XAUDIO2_BUFFER`・`XAUDIO2_VOICE_STATE`・`XAUDIO2_VOICE_DETAILS`・`XAUDIO2_VOICE_SENDS`・`XAUDIO2_SEND_DESCRIPTOR`・`WAVEFORMATEX`、定数（`XAUDIO2_END_OF_STREAM`・`XAUDIO2_VOICE_USEFILTER`・`AudioCategory_GameEffects` ほか）、`CoInitializeEx`・`CoUninitialize`・`LoadLibraryExW`・`GetProcAddress`・`FreeLibrary`。`XAudio2CreateWithVersionInfo` は、動的に読むので書かない。
- `flele.uncalled.txt`（`mod bindings_uncalled`・理由つきの `dead_code` の allow）: 2 つのコールバックの全部のメソッド。表を手で組むので 1 つずつ書く。`windows-bindgen` は、使わない「呼ぶ側のメソッド」も出すので、分ける。
- 使っていない名前の警告は、既定の機能でも、機能を切った 5 通り（全部を切った形と、1 つだけ入れた 4 通り）でも 0 にする。

### サンプルと README

- **サンプル**（`examples/novel_scene.rs`・`cargo run -p flele --example novel_scene`）: 正弦波で作った BGM とボイスの wav を実行ファイルの隣（`target\` の下）に書き、「BGM を鳴らす → ボイスを鳴らす（BGM が下がる）→ ボイスが終わる（BGM が戻る）→ BGM をフェードアウトする」を順に行い、段ごとに 1 行を出して終わる（14.1・14.2）。実機の確かめのために、引数を 3 つ持つ: `--hold`（BGM をループで鳴らし続け、Enter で終わる）、`--idle`（鳴らし終えた後、閉じずに 30 秒待つ）、`--switch`（BGM を鳴らしながら、一時停止・再開・シーク・音量の変更・ミュートの入り切り・停止を順に行い、1 つごとに 1 行を出す）。
- **README**（英語が主）: 使い方、4 系統、読める形式（読まない形式・形式ごとの Cargo の機能）、時刻の決まり、デバイスが無いときの動き、音が無い間に出力を止めること、`Mixer` で最初の音の遅れと `prepare_output`、`sink` の決まり（すぐ戻る・中で `Reply::wait` を呼ばない（呼んでも待たずに `Error::Closed` になる）・`sink` が `Mixer` の写しを持つなら `close` を呼ぶ）、MP3 の位置の数え方、arm64 の実機で確かめていないこと、名前の由来（`requirements.md` の「README の文案」のとおり・14.4）。「ふるる」の読みは由来の節にだけ書き、`Cargo.toml` の `description` には書かない（14.7）。

## Data Models

### Domain Model

- **集まりの根**: `Core`。音の一覧（`SoundId` → `SoundEntry`）、系統 4 つとマスターの音量とミュート、ダッキング、出力の状態を持ち、変えるのはエンジンのスレッドだけである。
- **値**: `Ramp`（音量の動き）・`Block`（デコードした音声）・`SourceInfo`・`OutputFormat`。
- **起きたこと**: `Notice::Ended`・`Notice::Looped`。
- **守る決まり**:
  - `SoundId` は、プロセスの中で使い回さない（別の `Mixer` に渡しても、ほかの音に当たらない）。
  - 音は、一覧に在る間だけ「開いている」。一覧から取り出すことと、終わりの知らせを出すことは、同じ関数の中で起きる。
  - voice を持つ音は、出力が Closed でない。出力へ渡したブロックの列は、鳴り終わっていないブロックだけを、入れた順に持つ。
  - 位置と区間は、ファイルの周波数のサンプルの番号（チャンネルをまとめて 1）で表す。
  - 音量・速度・バランスは、口の上では百分率、出力へ書くときは割合（÷100）である。

### Data Contracts & Integration

- 外へ出る値は、`Notice`（`sink` へ）と `Snapshot`（返事の口へ）だけである。どちらも持ち主つきの値で、参照を渡さない。
- 永続化するデータは無い。

## Error Handling

### Error Strategy

失敗は、起きた場所で 1 行を記録し、呼び手には「知らせ」か「返事」のどちらか 1 つで伝える。エンジンは止まらない。panic する呼び出し（`unwrap`・`expect`・添字の外）を、失敗しうる道に書かない。メッセージボックスは出さない（12.7）。

### Error Categories and Responses

| 失敗 | 呼び手への伝え方 | 記録 |
|---|---|---|
| NaN の値 | `Error::InvalidValue`（その場で） | なし（呼び手の誤り） |
| 範囲の外の音量・速度・バランス | 端の値に収めて続ける | `warn!` 1 行 |
| ファイルが無い・開けない | `Ended { Failed { Open } }` | `warn!`（ファイル名と理由） |
| 形式を読めない・機能が切られている | `Ended { Failed { Unsupported } }` | `warn!` |
| 始まりの位置・区間が音声の外 | `Ended { Failed { OutOfRange } }` | `warn!` |
| シークできない音声に始まりの位置 | 先頭から鳴らす | `warn!` |
| タグの区間が無い・使えない | 全体を区間にして鳴らす | `warn!` |
| 途中で読めなくなった | `Ended { Failed { Read } }` | `warn!` |
| 上限（開いている音 64・効果音が全部ループ） | `Ended { Failed { Limit } }` | `warn!` |
| 効果音の上限で古い音を止めた | 止めた音に `Ended { Stopped }` | `warn!` |
| 知らない番号・終わった音への命令 | `Error::NoSuchSound`（返事） | `debug!`（終わりと重なる命令は普通に起きるため） |
| シークの位置が外・シークできない | `Error::OutOfRange`・`Error::NotSeekable`（返事） | `warn!` |
| 再開で上限・止められる音が無い | `Error::Limit`（返事） | `warn!` |
| デバイスが無い・失った・DLL が無い | 伝えない（無音の続行） | `warn!`（入るときに 1 行だけ） |
| デバイスが戻った | 伝えない | `info!` 1 行（据えた出力が初めて進んだとき） |
| voice の操作の失敗 | 喪失として扱う | `warn!`（HRESULT つき） |
| 読み込みが追いつかない | 伝えない（音が途切れる） | `warn!`（音ごとに 1 回。無音の続行の間は出さない） |
| 閉じた後の命令 | `Error::Closed` | なし |
| エンジンのスレッドを起こせない | `Mixer::open` が `Error::Thread` | `error!` |

### Monitoring

- 記録の文は英語で書き、`flele` の語を入れない（target は `tracing` がクレート名から付ける）。文の頭には、`logging.md` の決まりのとおり、部品の名前を `[mixer]`・`[reader]`・`[output]` の形で付ける。欄は `sound`（番号）・`path`・`bus`・`error`・`hresult` にそろえる。
- 鳴り始めの遅れを測れるように、voice を始めるときに `debug!` を 1 行出す（命令を処理してからの時間を欄に入れる）。

## Testing Strategy

テストは、時計で進む出力と合成の読み手を `Core` に渡し、時刻を自分で進める（16.1）。スレッドを使わないので、順と時刻が決まる。

### Unit Tests

| ファイル | 確かめること | 要件 |
|---|---|---|
| `engine/gain_tests.rs` | `Ramp` の途中と終わりの値・遅れた更新・過去と未来の命令の時刻・上書き・直の変更 | 4.1〜4.3, 4.7, 4.8, 4.11, 13.3, 13.4 |
| `engine/core_duck_tests.rs` | 下げ・保つ・戻し・戻る途中の下げ直し・一時停止とミュートと 0% の扱い・設定の変更 | 7.1〜7.10 |
| `engine/routing_tests.rs` | 1・2・6 チャンネルの畳み込み、バランスの両端と 0、出力が 1・2・8 チャンネルのときの置き方 | 5.8 |
| `engine/core_limit_tests.rs` | 32 で最も古いループしない音を選ぶ・全部ループなら断る・64 で断る | 8.3〜8.7 |
| `stream/stream_tests.rs` | サンプルの番号を値にした音声で、区間の終わりの直前の値の次に区間の始まりの値が来ること。ブロックの旗。シークの世代。読み手が panic したら `Failed` が 1 つ届くこと | 2.9, 3.1, 3.2, 3.3, 16.3 |
| `stream/region_tests.rs` | 区間と始まりの位置の検査・タグの区間・長さが分からないとき | 2.12, 3.4, 3.6, 3.7 |
| `output/silent_tests.rs` | 速度・一時停止・途中から入れたブロックでの、終わりの時刻と鳴らし終えたフレームの数 | 6.3, 6.4 |
| `api_tests.rs` | NaN・範囲の外・番号・閉じた後・返事の口 | 1.7, 1.8, 2.2, 12.6 |
| `reader/mod_tests.rs` | 頭の並びからの形式の見分け（WMA の頭の並びを断ることを含む）。機能を切った形式の説明の文に、機能の名前が入ること（機能を切った組み立てのときだけ走るテスト） | 2.7, 2.8, 15.13, 16.5 |

### Integration Tests（`Core` を通す・`engine/core_*_tests.rs`）

| 題 | 確かめること | 要件 |
|---|---|---|
| 終わりの知らせ | どの道（最後まで・停止・フェードアウト・上限・失敗・閉じる）でも 1 回で、時刻が表のとおり。停止と終わりが重なっても 1 回。喪失と終わりが重なっても 1 回。鳴らしてすぐ停止し、読み手の失敗が後から届いても 1 回。読み手を起こせなくても 1 回 | 6.1〜6.6, 12.5 |
| ループの戻り | 戻りの知らせの時刻と回数。状態の位置が回数を足さないこと。終わりの合図より先へ進んだ状態で読んでも、位置が区間の終わりより前であること | 6.7, 10.5 |
| フェード | 同じ命令の時刻の 2 つの音が、同じ `commit` で同じ進み具合になる。「終わったら止める」の時刻。一時停止の間も進む。20 ミリ秒以下の更新 | 4.4, 4.5, 4.6, 4.9, 4.10, 4.12, 9.3 |
| 音ごとの操作 | 一時停止・再開・停止・速度・バランス・音量、読み込み中に届いた変更が voice を作るときの値になること、一時停止で始めて再開すること | 2.3, 2.10, 2.11, 5.1〜5.3, 5.7〜5.11 |
| シーク | 位置・時間・今の位置からの差、一時停止の間のシーク、失敗で位置が変わらないこと | 5.4〜5.6, 5.12, 5.13 |
| 絞り | 停止・一時停止・シークで、音量が 3 回の書き込みで 0 まで下がり、止める・壊すがその後に在る。再開とシークの先で、3 回の書き込みで元の音量まで上がる。音量を直に変えたときとミュートも 3 回で移る。終わりの知らせの時刻が遅れない。本来の始まりと終わりに音量 0 の書き込みが無い | 17.1〜17.5 |
| 上限 | 効果音 33 個目・全部ループ・再開・開いている音 65 個目 | 8.3〜8.7 |
| 状態の読み出し | 欄の全部・並びの順・読み込み中・長さが分からない・読んだ時刻・`to_request` で鳴らし直した値 | 10.1〜10.8 |
| 出力の状態 | 最初の音まで `attach` を呼ばない。`prepare_output` で `attach` を呼び、音が無ければ 5 秒で `suspend` する。5 秒で `suspend`、一時停止の音が残る、再開で `resume`。`attach` の失敗で無音の続行、戻って進んだ先から鳴る。`Lost` と見張り。記録が 1 行だけ | 11.1〜11.6, 18.1〜18.4, 18.6 |
| 解放 | 終わった音の voice が、ほかの音を止めずに壊される。閉じたとき、作った voice が全部、サブミックスとマスターより先に壊される。鳴らして止めることを 1,000 回くり返しても、一覧と voice の数が増えない | 12.4, 12.9, 16.2 |

### 本物を通すテストと、検体のテスト

- `real_output_test.rs`（16.6）: 短い wav を `temp-path-kit` の置き場に合成し、`Mixer` を開き、マスターを 0% にして鳴らし、`Ended { Completed }` が届くのを待つ（上限 10 秒）。デバイスが在れば XAudio2 で、無ければ無音の続行で、同じ結果になる。画面を使わないので、排他テストの机は要らない。もう 1 本は、短い wav をループで鳴らしながら状態を 50 回読み、位置がいつも区間の中に在ることを確かめてから止める（本物の出力では、鳴らし終えたフレームの数が合図より先へ進む）。
- `src/reader/symphonia_specimen_tests.rs`（16.4）: 読み手の口は公開しないので、`tests/` でなく読み手の隣に置く。`tests/specimens/` の検体を `CARGO_MANIFEST_DIR` から引いて形式ごとに読み、周波数・チャンネル数・長さ・中身（損失の無い形式は値の一致、有る形式は合成した正弦波の大きさ）・正確なシーク・タグの区間を確かめる。機能が切られている形式は `#[cfg]` で外す。
- 検体は、合成した 1 秒ほどの音を変換した小さなファイル（wav の PCM と ADPCM・Ogg Vorbis・FLAC・MP3。Ogg Vorbis と FLAC の 1 つずつに `LOOPSTART`・`LOOPLENGTH` を付ける。MP3 は ID3v2 のタグつきと無しの 2 つを置く）で、作り方を `tests/specimens/README.md` に書く。

### 組み立てと包み

- 機能: 既定・`--no-default-features`・機能を 1 つだけ入れた 4 通りの `cargo check -p flele` が、警告 0 で通る（15.14）。機能を切ると使わなくなる部品は、`#[cfg]` で囲う。機能を 1 つだけ入れた形では、`cargo test -p flele --lib reader` も走らせる。
- arm64: `cargo check -p flele --target aarch64-pc-windows-msvc` が通る（15.11）。
- 束縛: `cargo run -p tool-bindings -- --check` と `tools/bindings-api-guard.ps1 -Package flele` が通る（15.4）。
- 包み: `cargo package -p dola -p flele` が組み立てまで通る（15.2）。`tools/crates-io.ps1` が、flele を足す前と同じ一覧で通る（15.3）。
- ライセンス: `cargo deny check` と `cargo about generate` が通り、`THIRD-PARTY-NOTICES.md` に symphonia のソースの在りかが載る（15.7）。
- 名前: 実装の最初のタスクで、crates.io の索引に `flele` が無いことを確かめる。使われていたら、作業を止めて開発者に聞く（15.10）。
- 全体テストは、この spec では `/kiro-complete` の 1 回だけ走らせる。

### 実機の確かめ（完了の前に 1 回ずつ・サンプルを使う）

| 確かめ | 誰が | 要件 |
|---|---|---|
| デバイスが無い状態で始める（サンプルを普通に走らせ、段と終わりの行が時間どおりに出る） | 開発者（デバイスを無効にする操作に管理者の権限が要る） | 11.7 |
| 再生中に既定のデバイスを切り替える（`--hold`） | AI（設定の画面の操作） | 11.7 |
| 再生中にデバイスを無効にし、また有効にする（`--hold`） | 開発者 | 11.7 |
| `powercfg /requests` を 2 回見る。鳴らしている間（`--hold`）に音声の行が出るかを見てから、音が無い間（`--idle`）に出ないことを確かめる。鳴らしている間にも出ない機械では、この道具で確かめられないので、音声のセッションが「Inactive」になることで代える | 開発者（管理者の権限） | 18.5 |
| 停止・一時停止・シーク・音量の切り替えで雑音が聞こえない（`--switch`）。ダッキングの深さと時間 | 開発者（耳） | 17・7.5 |

## Performance & Scalability

### 鳴り始めの遅れ（この機械の実測からの見積もり）

| 場面 | 内訳 | 合計 |
|---|---|---|
| 出力が動いているときの効果音・ボイス（wav） | 読み手のスレッド 0.2 ＋ 開いて最初のブロック 0.2〜0.35 ＋ voice を作って始める 0.1 未満 ＋ 次の区切りまで 2〜6 ミリ秒 | 3〜7 ミリ秒 |
| 出力を止めているとき | 上に `StartEngine` の 0.8〜2.5 ミリ秒を足す | 4〜10 ミリ秒 |
| `Mixer` で最初の音 | 上に `CreateMasteringVoice` の 0.4〜0.7 秒を足す | 0.4〜0.7 秒 |
| デバイスの喪失から戻るとき | 2 秒おきの試し ＋ 作り直し 0.4 秒 | 長くて 2.5 秒（11.4 の 5 秒の内） |

- 出力の組み立て（0.4〜0.7 秒）の間、エンジンは命令を処理しない。届いた命令は、組み立ての後に、届いた順に処理する。読み手のスレッドは、その間も先に進む。
- `Mixer` で最初の音の遅れは、最初の音まではデバイスを開かない決め（18.1）から来る。呼び手は、音を使うと分かった時点で `prepare_output` を呼ぶと、この遅れを避けられる（18.6）。開いた後は 5 秒で止まり、後の音は 4〜10 ミリ秒で鳴る。先読み（一時停止で始める）を頼んだときも、その時点でデバイスが開く。
- 圧縮の形式（Ogg Vorbis・FLAC・MP3）の、開いて最初のブロックまでの時間と、`opt-level = 'z'` でのデコードの速さは、検体ができてから実装の段で測る。足りなければ、symphonia の一族だけ `opt-level` を上げる（根の `Cargo.toml` の変更になるので、開発者の承認を取る）。
- MP3 のループの戻り（ファイルの頭から枠を数え直す）が 400 ミリ秒の先読みに収まるかも、同じ時に 5 分ほどの MP3 で測る。収まらないときの直し方は、読み手をもう 1 つ区間の始まりで待たせる形で、今は作らない。

### 決めた値

| 値 | 中身 | 根拠 |
|---|---|---|
| ブロック 50 ミリ秒・先読み 8 ブロック | 音 1 つのメモリは、48,000 Hz・2 チャンネルで約 154 KB。64 個で約 10 MB | 仮の値。シークとループの戻りの余裕と、メモリの兼ね合い |
| 動かす幅の上限: 1 回の区切りに全幅の 1/3 | 大きな切り替えは約 30 ミリ秒。止めるのは命令から 30〜40 ミリ秒後 | 設計討議の決め。完了の前に耳で確かめて直す |
| 出力を止めるまで 5 秒 | — | 要件（議 12・仮の値） |
| 喪失の見張り 1 秒・作り直しの試し 2 秒・据えるのを待つ上限 0.5 秒 | — | 仮の値（11.4 の 5 秒に収まる） |
| 音量の更新: 区切りごと | 普通は 10 ミリ秒 | 要件 4.12（20 ミリ秒以下） |

- 無音の続行の間も、読み手はデコードを続ける（時計で進む出力がブロックを消化する）。長さの分からない音声の終わりと、ループの戻りを、本物の出力と同じ道で決めるためである。

## Security Considerations

- DLL は System32 だけから読む（`LOAD_LIBRARY_SEARCH_SYSTEM32`）。実行ファイルの隣やカレントの DLL を読まない。
- 呼び手が渡すパスのファイルを、読むだけで開く。書き込まない。
- デコードは、信頼できないファイルを読む所である。symphonia は安全な Rust で書かれているが、読み手とデコーダーに `unwrap`・`expect` が在る〔読〕。壊れたファイルは `ReadError` か panic になり、panic は読み手のスレッドで捕まえて「途中で読めなくなった」の失敗にする。

## 設計の段で決めること 17 項の答え

| 番号 | 答え | 書いた所 |
|---|---|---|
| 1 | 受け口は `Msg` の 1 本。呼び手の口は `Mutex<Option<Sender>>` を共有し、返事は 1 回きりの `Reply`。知らせは、`Mixer::open` に渡した関数をエンジンのスレッドが呼び、flele は溜めない | 「Mixer と公開の型」・「終わりの知らせ」 |
| 2 | 喪失は、`OnCriticalError`・操作の失敗・1 秒の見張りの 3 つで気付き、同じ関数へ入る。戻りは、2 秒おきに組み立てを試す（`IMMNotificationClient` は使わない）。既定のデバイスの切り替えの失敗も同じ道 | 「output_state」 |
| 3 | symphonia が余分を切り落とした番号を使う。ループの戻りは読み手のスレッドの正確なシークで、400 ミリ秒の先読みの間に済ませる。始まりの分を別に持つ仕組みは作らない（実装の段で測る） | 「stream」・「SymphoniaReader」・Performance |
| 4 | チャンネルの位置で左右 2 本に畳み、バランスを掛け、出力の前左・前右に置く。8 チャンネルまで | 「routing」 |
| 5 | `dynlib.rs`（System32 だけを探す `LoadLibraryExW` と `GetProcAddress`）で `xaudio2_9.dll` を読む。WMA を読む DLL も、`flele-wma-decode` が同じ仕組みで読む | 「dynlib」 |
| 6 | 元の voice を作る 1 か所で、いつも 4.0 を渡す | 「XaOutput」 |
| 7 | MP3 で末尾の余分の長さが無いとき、長さを「分からない」にし、パケットの `trim_end` を 0 に直してデコードする | 「SymphoniaReader」 |
| 8 | 渡さない。全体の受け手を置くのはアプリの仕事（areka では `tracing-log` が受ける） | 「SymphoniaReader」 |
| 9 | `StopEngine` で止め、`StartEngine` で始め直す（0.6 ミリ秒・0.8〜2.5 ミリ秒〔測〕）。作り直しは 365〜660 ミリ秒掛かるので、喪失のときだけ | 「測った事実」・「出力の状態」 |
| 10 | XAudio2 が、音量と割り振りの切り替えを約 1 ミリ秒でなめらかにする〔測〕。flele は、サンプル単位の傾きを作らず、書く値を 1 回の区切りに全幅の 1/3 までしか動かさない上限と、「絞る → 区切りの合図 4 回 → 止める」の順を作る | 「絞り」・「gain」 |
| 11 | 出力が動いていれば 3〜7 ミリ秒、止めていれば 4〜10 ミリ秒、`Mixer` で最初の音は 0.4〜0.7 秒（wav・この機械） | Performance |
| 12 | `AudioCategory_GameEffects`（XAudio2 の既定と同じ値を明示する） | 「XaOutput」 |
| 13 | `std::fs::File::open`（読み・書き・削除の共有が既定） | 「Reader」 |
| 14 | `format.metadata()` の改訂の `media.tags` の `raw.key` | 「SymphoniaReader」 |
| 15 | 行列は `routing.rs` の 1 つの関数が計算し、`sound.rs` の `SoundEntry::matrix` だけがそれを呼ぶ（voice を作るときと `apply_routing` の両方が使う） | 「routing」 |
| 16 | いつも `XAUDIO2_VOICE_USEFILTER` 付きで作る。値は既定（素通し）のまま | 「XaOutput」 |
| 17 | 出力を組み立てた後・作り直した後に必ず `reapply_all` を通る。voice ごとの値は `build_voice` が入れ直す。出力を止めて始め直すとき（`StopEngine`・`StartEngine`）は voice もサブミックスも残るので、戻すものは無い | 「output_state」 |

## 規模と WMA の切り出し

タスクの段で、WMA を入れたままでは 32 タスクになり、上限の 30 を超えた。決めどおり WMA だけを `flele-wma-decode` へ切り出し、この spec は 29 タスクになった。要件 2.1・2.8・15.12・15.13・16.5 の WMA の分は `flele-wma-decode` へ移る。WMA の設計の調べ（引く関数・束縛・長さの扱い・COM の初期化）は、同 spec の `brief.md` に写した。

## Open Questions / Risks

設計討議で決めたこと（2026-12-23）:

1. **止めた出力とスリープ**: 止める道は `StopEngine` のままにする。`powercfg /requests` の実測は「測った事実」の表に書いた。
2. **絞りの長さ**: 出力へ書く音量を、1 回の区切りに全幅の 1/3 までしか動かさない。大きな切り替えは約 30 ミリ秒に分かれる。要件 17 の「約 10 ミリ秒」は「約 30 ミリ秒」に直した。完了の前に耳で確かめて、上限を直す。
3. **`Mixer` で最初の音の遅れ**: 前もって出力を開く口（`Mixer::prepare_output`）を足す。要件 18.1 を直し、18.6 を足した。
4. **知らせの渡し方**: `Mixer::open` に渡した関数を、エンジンのスレッドが呼ぶ。flele は知らせを溜めない。
5. **`xaudio2_9.dll`**: 動的に読む。無ければ無音の続行に入る。
6. **検体の作り方**: 実装の段で `ffmpeg` を 1 回だけ使い、4 つの形式の検体（1 秒ほど・合計 100 KB 未満）を作ってリポジトリに置く。取り寄せの前に、ファイル名・出どころ・大きさを示して開発者の承認を取る。道具はリポジトリに入れない。
7. **細かい決め**: バランスは、反対側だけを直線で下げる（-100 で右が 0）。SSP の聞こえ方と合わせるかは `sound-canon-tags` で決める。ダッキングは、戻る途中で下げ直すときも、決めた時間（200 ミリ秒）をそのまま使う。読み手のスレッドは、開いている音 1 つに 1 本にする。

確かめていない前提（実装と実機の確かめで見る）:

- 圧縮の形式のデコードの速さと、MP3 のループの戻りの時間（Performance の節）。
- arm64 の実機の動き（確かめない・README に書く）。
- 区切りの長さが 10 ミリ秒でない機械での、更新の間隔と絞りの待ち。

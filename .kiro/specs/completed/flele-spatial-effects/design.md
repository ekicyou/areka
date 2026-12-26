# Design Document: flele-spatial-effects

## Overview

**Purpose**: `flele` に、定位・系統ごとのリバーブ・正典どおりの EQ・こもらせるフィルタ・リミッター・音量の測定を足す。

**Users**: 呼び手は Rust のコードである（後の `sound-canon-tags`・`talk-linked-voice`・`voice-lip-sync` と、サンプル）。この spec だけでは areka の動きは変わらない。

**Impact**: 音の道に、自前の処理を 2 か所（元の voice とマスター）で挿す。リバーブを頼まれた系統にだけ、OS のリバーブへの別の道を足す。先読み・位置・シーク・終わりの知らせの作りは変えない。

語は `requirements.md` と `flele` の設計の「エンジン」「出力」「区切りの合図」「絞り」をそのまま使う。この文書で足す語:

- **XAPO**: XAudio2 の voice に挿す加工の部品（COM のオブジェクト）。
- **音の加工**: 元の voice に挿す自前の XAPO。プリアンプ・EQ・こもらせるフィルタ・測定・距離のこもりを、この順に行う。
- **マスターの加工**: マスターに挿す自前の XAPO。リミッターと、数でない値の始末を行う。
- **中継**: 系統からリバーブへ音を渡すサブミックス。出力のデバイスと同じ周波数で動く。
- **段**: 2 次のフィルタ 1 つ。

印: **〔測〕** はこの機械（x64・Windows 11 10.0.26300）で動かして確かめたこと、**〔読〕** は公式の文書・ヘッダー・ソースで読んだこと、**〔仮定〕** は確かめていない前提。測りの詳細は `research.md` の 11 節にある。

### Goals

- 要件 1〜10 を、`Mixer` に足す口だけで満たす。
- 何も頼まれていない音は、今と同じサンプルで鳴らす（7.10）。
- 計算はデバイスの要らない部品に分け、値の比較だけで試験する（10.1）。
- リリースビルド（`opt-level = 'z'`）で 3.12 の負荷に収める。

### Non-Goals

- `requirements.md` の Out of scope に挙げた物の全部。
- 呼び手が作った加工を挿す口。
- 192,000 Hz の出力で、64 個の音の全部に 31 帯域を掛けること（「Performance & Scalability」）。

## Boundary Commitments

### This Spec Owns

- 公開の型 `Effects`・`Placement`・`Muffle`・`Reverb`・`ReverbPreset`・`Loudness` と、`Mixer` に足す 8 つの口の意味。
- 加工の計算（`dsp/`）と、それを XAudio2 に挿す COM の部品（`output/xaudio/effect.rs`）。
- XAPO の手で書く宣言（`output/xaudio/xapo.rs`）と、リバーブの値の構造体（`dsp/reverb_preset.rs`）。
- 定位の計算と、行列を 30 ミリ秒で移す仕組み。
- 系統ごとのリバーブの道、残響の時計、残響を数えた出力の停止と閉じ方。

### Out of Boundary

- 正典の書式を読むこと（`sound-canon-tags`）。
- 画面の座標から左右と距離を求めること（`talk-linked-voice`）。
- 口のサーフェスの切り替え（`voice-lip-sync`）。
- 4 系統とマスターの組み方・フェード・ダッキング・読み手（`flele`）。この spec は、そこへ値と判定を足すだけにする。

### Allowed Dependencies

- 今の依存（`windows-core`・`dola`・`thiserror`・`tracing`・`symphonia`）だけ。クレートを足さない（10.7）。
- OS の `xaudio2_9.dll`。新しく引く関数は `CreateAudioReverb` の 1 つ。
- 変えてよいファイルは `crates/flele/**` と `crates/tool-bindings/src/flele.txt` だけ。`tool-bindings/src/main.rs`・`Cargo.lock`・`doc/COMPAT_ARCHITECTURE.md`・根の `Cargo.toml` は変えない。
- モジュールの依存の向きは `types → dsp → output → engine → api`。左の層は右の層を使わない。

### Revalidation Triggers

- `Effects` の欄、左右と距離の意味、EQ の列の順が変わったとき（`sound-canon-tags`・`talk-linked-voice`）。
- `Loudness` の測る場所・値の範囲・「分からない」の条件が変わったとき（`voice-lip-sync`）。
- `Output` トレイト、`VoiceSpec`、`OutputEvent` が変わったとき（`flele-wma-decode` は読み手の側なので影響しない）。
- 出力のデバイスの周波数とチャンネル数の決め方が変わったとき（中継とリバーブのつなぎ）。

## Architecture

### Existing Architecture Analysis

- エンジンのスレッド 1 本が全部の状態を持ち、`Output` トレイトの操作で出力を動かす。実装は `XaOutput` と `SilentOutput` の 2 つで、テストは `SilentOutput` が受けた操作を見る。この形を使う。
- 大きさは、区切りの合図ごとに全幅の 1/3 まで動かす（`Written`）。書き終わりは 4 回の合図か 60 ミリ秒の締め切りで決める（`Taper`）。リバーブの出し入れにも同じ部品を使う。
- voice はシークと出力の作り直しのたびに `voice_spec` → `build_voice` で作り直す。加工の値を `VoiceSpec` に載せれば、最初のサンプルから効き、作り直しの後も戻る（7.1〜7.3）。
- 元の voice は `XAUDIO2_VOICE_USEFILTER` つきで作ってある。フィルタを自前の処理に入れるので、この旗を外す。

### 測った事実（設計の前提）

| 測ったこと | 結果 | 設計への効き方 |
|---|---|---|
| Rust の XAPO（`#[interface]`・`#[implement]`） | 元の voice・サブミックス・マスターに挿して動く。`DestroyVoice` の中で解放され、300 回作って壊して残りは 0〔測〕 | 関数の表と参照の数え方を手で書かない |
| 呼ばれるスレッド | `LockForProcess`・`UnlockForProcess`・解放は呼び手のスレッド、`SetParameters` と `Process` は同じ音声のスレッド〔測〕。`SetParameters` と `Process` の間に同期は要らない〔読: `xapo.h`〕 | メモリは `LockForProcess` までに確保する。状態にロックを使わない |
| `SetEffectParameters` | 5〜13 マイクロ秒で戻り、0.8〜5.5 ミリ秒後の区切りの前に届く。`CommitChanges` まで待たせることもできる〔測〕 | 3.9 の 50 ミリ秒に収まる |
| 音の加工が受ける形 | ファイルの周波数によらず出力の周波数・ファイルのチャンネル数・区切り 1 回分のフレーム・同じ場所への上書き〔測: 8,000〜48,000 Hz、1・2・8 チャンネル、出力は 44,100〜192,000 Hz〕 | 係数は出力の周波数で作る。再生速度を掛けた後の音に効く |
| 止めた voice | `Process` が呼ばれない〔測〕 | 一時停止の間の 0（6.6）はエンジンが返す |
| `LockForProcess` が失敗を返すとき | `CreateSourceVoice` が `0x88960003` で失敗し、XAPO は解放される〔測〕 | 加工なしで作り直せる |
| マスターの順番 | マスターの音量が先、加工が後〔測〕 | リミッターの出力が、そのまま出力の大きさになる |
| 鳴っているサブミックスの `SetOutputVoices` | 779 回の足し引きで、元の音のサンプルが 1 つも変わらない〔測: 行列が既定のとき〕 | 頼まれた系統にだけリバーブの道を足せる |
| R2 のつなぎの全体 | 22,050〜192,000 Hz、1・2・6・8 チャンネルの 7 通りで響いた。出口の行列を 0 にすると残響も 0〔測〕 | 2.9 と 2.10 を満たす |
| 響きの切り替え | 値だけを替えると前の残響が残る。`SetEffectChain` で新しいリバーブに替えると残らず、0.23 ミリ秒で済む〔測〕 | 切り替えは部品ごと替える |
| EQ の誤差 | 正典の中心の周波数で、補正の計算は最大 0.01 dB、`f32` で処理した結果は最大 0.08 dB〔測〕 | 3.7 の 0.5 dB に収まる |
| 31 帯域 × ステレオ 8 個（48,000 Hz・`opt-level = 'z'`・ほかの仕事で CPU が約 6 割埋まった PC） | 1 段ずつの素直な計算は 1.2〜2.5 ミリ秒で、上限の 1.0 ミリ秒を超える。8 段を SSE でまとめると 0.48〜0.56 ミリ秒（4.8〜5.6%）で、結果のビットは同じ〔測〕 | 8 段をまとめた計算を使う |

### Architecture Pattern & Boundary Map

```mermaid
graph LR
    Source[Source voice] --> SoundFx[Sound effect]
    SoundFx --> Gain[Volume and matrix]
    Gain --> BusMix[Bus submix]
    BusMix -->|dry| MasterVoice[Master voice]
    BusMix --> Relay[Relay submix]
    Relay --> ReverbMix[Reverb submix 48000 Hz]
    ReverbMix -->|wet| MasterVoice
    MasterVoice --> MasterFx[Master effect]
    MasterFx --> Device[Audio device]
```

中継とリバーブのサブミックスは、リバーブを頼まれた系統にだけ在る。

```mermaid
graph TB
    Api[api] --> Engine[engine]
    Engine --> OutputLayer[output]
    OutputLayer --> Dsp[dsp]
    Dsp --> Types[types]
    OutputLayer --> XAudio[XAudio2]
```

**決めたこと**:

- **自前の XAPO は 1 つの殻に中身を差す形にする。** 殻 `Effect<P>` が COM の口・メモリの確保・数でない値の始末を受け持ち、中身 `P` が計算だけを持つ。中身は「音の加工」と「マスターの加工」の 2 つで、どちらも今使う。
- **音の加工は、全部の元の voice に最初から挿す。** 鳴っている途中に加工を頼まれても voice を作り直さずに済む。頼まれていない間は、値の検査をするだけで、サンプルを書き換えない。
- **測定も音の加工の中で行う。** EQ とこもらせるフィルタの後、距離のこもりの前で測る（6.3）。
- **距離によるこもりは音の加工で、減衰と左右は行列で行う。**

### Technology Stack

| Layer | Choice / Version | Role in Feature | Notes |
|-------|------------------|-----------------|-------|
| 音の出力 | XAudio2 2.9（`xaudio2_9.dll`） | 加工を挿す先、リバーブ | 新しく引く関数は `CreateAudioReverb` |
| COM | `windows-core` 0.101 の `#[interface]`・`#[implement]` | XAPO の実装 | 既にある依存 |
| 束縛 | `windows-bindgen`（`flele.txt`） | `SetEffectChain`・`SetEffectParameters`・`SetOutputVoices`・`CoTaskMemAlloc`・`XAUDIO2_EFFECT_CHAIN`・`XAUDIO2_EFFECT_DESCRIPTOR`・`E_OUTOFMEMORY` を足す | 足した指示書で作れた〔測〕。XAPO とリバーブの型はメタデータに無い〔測〕ので手で書く |
| 計算 | 標準ライブラリと `core::arch` | EQ・フィルタ・リミッター | クレートは足さない |

X3DAudio・`CreateFX`・`CreateAudioVolumeMeter` は使わない。

## File Structure Plan

### Directory Structure

```
crates/flele/src/
├── effects.rs                  # 公開の型 Effects・Placement・Muffle・Reverb・ReverbPreset・Loudness と値の検査
├── dsp/
│   ├── mod.rs                  # モジュールの宣言と、殻に差す中身の約束（トレイト）
│   ├── section.rs              # 段の係数と、段の列を掛ける計算（素直な形・8 段まとめ・動いている間）
│   ├── equalizer.rs            # 帯域の表と、重なりを補正した係数
│   ├── sound_chain.rs          # 音の加工の中身（順番・なめらかな移り・測定・距離のこもり）
│   ├── limiter.rs              # マスターの加工の中身
│   └── reverb_preset.rs        # リバーブの値の構造体と、プリセットの値と換算（FAudio から移す・zlib の表示つき）
├── output/xaudio/
│   ├── xapo.rs                 # 手で書く宣言（IXAPO・IXAPOParameters・構造体 3 つ）
│   ├── effect.rs               # XAPO の殻 Effect<P> と、測った音量・異常の印の受け渡し
│   └── reverb.rs               # 中継とリバーブのサブミックスの組み立て・差し替え・取り外し
└── engine/
    ├── effects.rs              # 加工の命令・行列の 30 ミリ秒の移り・測った音量の答え・省いた物の記録
    └── reverb.rs               # 系統ごとの響きの状態・効きの割合・切り替え・残響の時計
```

テストは、それぞれの隣の `<名前>_tests.rs` に置く。エンジンを通すテストは `engine/core_effects_tests.rs`（音とマスター）・`engine/core_effect_log_tests.rs`（省いた物の記録）・`engine/core_reverb_tests.rs`（響き）・`engine/core_reverb_tail_tests.rs`（残響と出力の停止）に分ける。どのファイルも 1,000 行以下にする。

### Modified Files

- `crates/tool-bindings/src/flele.txt`・`src/bindings.rs`（生成物） — 上の表の名前を足し、`XAUDIO2_VOICE_USEFILTER` を外す。
- `src/lib.rs` — `effects`・`dsp` の宣言と再公開。
- `src/types.rs` — `PlayRequest::effects`、`Error::InvalidEffect`、範囲の定数。
- `src/status.rs` — `SoundStatus::effects`・`Snapshot::reverbs`・`Snapshot::limiter`・`to_request`。
- `src/api.rs` — `Mixer` の 8 つの口。
- `src/output/mod.rs` — `Output` の操作、`VoiceSpec::effects`、`OutputEvent` の 2 つの合図。
- `src/output/silent.rs` — 足した操作の記録と、テストの失敗の仕掛け。
- `src/output/xaudio/mod.rs`・`voice.rs` — XAPO を挿す・値を書く・リバーブの道を持つ。
- `src/engine/mod.rs` — 命令の追加。
- `src/engine/core.rs` — 命令と合図の振り分け、`Snapshot`、欄の追加。
- `src/engine/sound.rs` — `SoundEntry::effects`、`matrix` に定位を渡す、`voice_spec`。
- `src/engine/routing.rs` — 定位を重ねた行列。
- `src/engine/gain.rs` — `flush` から行列の移りと響きを進める。残響の間は「鳴っていない」と判定しない。
- `src/engine/output_state.rs` — 作り直しの後に響きとリミッターを戻す。残響の間は止めない。
- `src/engine/finish.rs` — 閉じるときに響きを絞る。
- `src/output/xaudio/voice_tests.rs` — フィルタの旗を固定しているテストと、偽の voice の関数の表。
- `src/engine/core_test_support.rs`・`VoiceSpec` を組み立てている今のテスト — 欄の追加。
- `crates/flele/Cargo.toml` — `license.workspace = true` を `license = "MIT AND Zlib"` に替える。依存は変えない。
- `tests/real_output_test.rs`・`examples/novel_scene.rs`・`README.md`。

## System Flows

### 音の加工の中（区切り 1 回分）

```mermaid
graph LR
    Input[Samples] --> Preamp[Preamp]
    Preamp --> Eq[Equalizer 31 sections]
    Eq --> Muffle[Muffle 2 sections]
    Muffle --> Meter[Loudness]
    Meter --> Far[Distance low pass]
    Far --> Check[Range check]
    Check --> Output[Samples]
```

- 掛ける必要の無い所は飛ばす。全部が無い音は、最後の検査だけを通る。
- 検査で、数でない値か、絶対値が 10,000 を超える値が見つかったら、その値を 0 に替え、段の状態を消し、異常の印を立てる（8.7）。検査は、加工を頼まれていない音にも行う。OS のリバーブは、1e30 のような有限の値が 10 フレーム入っただけで出口が無限大になり、4.5 秒後も戻らない〔測: `design-validation.md`〕ためである。10,000 は、プリアンプと EQ を最大にして急に動かしたときの山（測った倍率を掛け合わせた見積もりで約 5,500 倍）より大きい。
- マスターの加工が数でない値を見つけたら、エンジンは、在る響きを全部、同じ種類の新しい部品に替える。上の検査を通っても OS のリバーブが壊れた場合の備えである。

### 響きの切り替え

```mermaid
stateDiagram-v2
    [*] --> Off
    Off --> On: attach at wet 0
    On --> Fading: preset changed or removed or closing
    Fading --> On: replace effect
    Fading --> Off: detach
```

- `Off` から `On`: 道を足し、響きの大きさを 0 から目標まで、元の音の大きさを 1 から目標まで、区切り 3 回で動かす。
- `Fading`: 響きの大きさを 0 へ絞る。`Taper` が絞り終えたと判定したら、種類の変更なら中のリバーブを新しい物に替え、外すなら道を壊す。目標は、判定の時点でいちばん新しい頼みにする。
- 区切りが 10 ミリ秒なら、絞りに約 40 ミリ秒、上げるのに約 20〜30 ミリ秒で、合計は 100 ミリ秒以内になる（2.6）。この時間はテストで固定する。
- 系統で何も鳴っておらず残響も無いときは、絞らずにその場で替える。
- 効きの割合だけの変更は `On` の中で 2 つの大きさを動かすだけなので、残響は続く（2.12）。

### 出力を止めるまで

鳴っている音（絞っている voice を含む）が在る間、響きの在る系統は「最後に鳴っていた時刻」を今に進める。鳴り終わる時刻は、それに残響の長さを足した時刻である。残響の長さは、換算した後の `DecayTime` に反射と残響の遅れを足した値で、最も長いのは `HANGAR` の 10.1 秒である〔測: SDK のヘッダーの計算〕。

- 出力を止めるのは、音が無くなって 5 秒後と、全部の系統の鳴り終わりのうち、遅い方にする（2.8）。`next_suspend` も同じ時刻を返す。
- 残響の間、その系統とマスターは「鳴っている」とみなし、音量を段を踏んで動かす。
- 外した・替えた響きの残響は数えない。時計で進む出力では、残響を数えない。

## Requirements Traceability

| Requirement | Summary | Components | Interfaces | Flows |
|-------------|---------|------------|------------|-------|
| 1.1, 1.4, 1.14 | 左右の配分 | routing | `output_matrix` | — |
| 1.2, 1.3, 1.13 | 定位なし・外す・正面の大きさ | routing・sound | `Effects::placement` | — |
| 1.5 | 距離に反比例の減衰 | routing | `output_matrix` | — |
| 1.6 | 距離のこもり | sound_chain | `VoiceEffects::distance` | 音の加工の中 |
| 1.7 | どの系統でも同じ | sound | 系統を見ない | — |
| 1.8, 1.9 | 1 点にまとめる・バランスを掛ける | routing | `output_matrix` | — |
| 1.10 | 約 30 ミリ秒で移す | engine/effects | `Blend` | — |
| 1.11 | 前の 2 つだけ・モノラルの出力 | routing | `output_matrix` | — |
| 1.12 | 範囲の外は端へ | api・effects | `Mixer::check` | — |
| 2.1, 2.5 | 系統ごとのリバーブ | engine/reverb・xaudio/reverb | `Output::set_bus_reverb` | 響きの切り替え |
| 2.2 | 29 種類 | reverb_preset | `ReverbPreset` | — |
| 2.3, 2.11, 2.12 | 効きの割合 | engine/reverb・api | `Output::set_bus_mix` | 響きの切り替え |
| 2.4 | 初めは無し | engine/reverb | `Snapshot::reverbs` | — |
| 2.6 | 100 ミリ秒以内に切り替え | engine/reverb・xaudio/reverb | `Output::set_bus_reverb` | 響きの切り替え |
| 2.7 | 残響を最後まで・知らせは遅らせない | engine/reverb・finish | `Notice::Ended` は今のまま | 出力を止めるまで |
| 2.8 | 残響の間は止めない | engine/reverb・output_state | `next_suspend` | 出力を止めるまで |
| 2.9 | 周波数とチャンネル数によらない | xaudio/reverb | 中継と 48,000 Hz | — |
| 2.10 | ミュートで残響も無音 | engine/reverb・gain | `Output::set_bus_mix` | — |
| 2.13 | 閉じるときは待たない | finish・engine/reverb | `settle_close` | 響きの切り替え |
| 3.1, 3.2 | 帯域と中心の周波数 | equalizer | `Effects::equalizer` | 音の加工の中 |
| 3.3 | 個数と数でない値を断る | effects・api | `Error::InvalidEffect`・`Error::InvalidValue` | — |
| 3.4, 3.8 | 0 個で 0 dB・0 dB は加工しない | equalizer・sound_chain | 段を飛ばす | 音の加工の中 |
| 3.5 | プリアンプ | sound_chain | `Effects::preamp` | 音の加工の中 |
| 3.6 | 範囲の外は端へ | api | `Mixer::check` | — |
| 3.7 | 誤差 0.5 dB | equalizer | `solve` | — |
| 3.9 | 10 ミリ秒で移す・50 ミリ秒以内に効く | sound_chain・voice | `Output::set_voice_effects` | — |
| 3.10 | 音量より前 | XaOutput | 元の voice の加工 | — |
| 3.11 | 引き継がない | sound | 値は音ごと | — |
| 3.12 | 負荷 10% 以下 | section | 8 段まとめ | — |
| 4.1, 4.2 | ローパスとバンドパス | sound_chain・section | `Muffle` | 音の加工の中 |
| 4.3, 4.4, 4.8 | 入れ替え・外す・なめらか | sound_chain | 段の値の移り | — |
| 4.5 | 距離のこもりと両方 | sound_chain | 別の段 | 音の加工の中 |
| 4.6, 4.10 | 周波数の範囲・端の順 | effects・api | `Error::InvalidEffect` | — |
| 4.7 | 作れる上限 | section | `usable` | — |
| 4.9 | README の例 | README | — | — |
| 5.1, 5.4, 5.6 | 1.0 以下・どの形でも・小さい音は変えない | limiter | `Output::set_limiter` | — |
| 5.2, 5.3 | 初めは切る・切っている間は同じ | limiter・Core | `Snapshot::limiter` | — |
| 5.5 | 入り切りで途切れない | limiter | 10 ミリ秒の重ね | — |
| 6.1, 6.2, 6.4 | 値と時刻・RMS・区切りごと | sound_chain・effect | `Loudness` | 音の加工の中 |
| 6.3 | 測る場所 | sound_chain | — | 音の加工の中 |
| 6.5, 6.8 | 頼まれた音だけ | sound_chain・engine/effects | `Effects::metered` | — |
| 6.6, 6.7, 6.9 | 0・分からない・音が無い | engine/effects | `Mixer::loudness` | — |
| 7.1, 7.2, 7.3 | 最初から・保つ・戻す | sound・output_state | `VoiceSpec::effects` | — |
| 7.4 | デバイスが無くても同じ | api・SilentOutput | 検査は `api` だけ | — |
| 7.5, 7.6 | 読み出しと鳴らし直し | status | `SoundStatus::effects`・`to_request` | — |
| 7.7, 7.8, 7.9 | NaN・知らない番号・待たせない | api・Core | `Reply` | — |
| 7.10 | 頼まれなければ変えない | sound_chain・limiter・routing | 何もしない道 | — |
| 8.1, 8.2, 8.3, 8.4 | 省いて鳴らす・記録は 1 回・作り直しで試す | XaOutput・engine/effects | `OutputEvent::EffectOmitted` | — |
| 8.5 | panic せず「失敗」にしない | engine/effects | `Failed` と別の合図 | — |
| 8.6 | 解放 | effect・xaudio/reverb | voice と一緒に解放 | — |
| 8.7 | 数でない値の始末 | effect・sound_chain・limiter | `OutputEvent::EffectReset` | 音の加工の中 |
| 9.1, 9.6 | 構造体の突き合わせ・公開しない | xapo・reverb_preset | クレートの外に出さない | — |
| 9.2, 9.4 | 関数を引ける・無ければ省く | xaudio/reverb・dynlib | `Library::get` | — |
| 9.3 | arm64 の記載 | `research.md` | — | — |
| 9.5, 9.7 | 換算の突き合わせ・権利の表示 | reverb_preset | — | — |
| 10.1, 10.2 | 決定論のテスト | 「Testing Strategy」 | `SilentOutput` の記録 | — |
| 10.3 | 本物の XAudio2 | `real_output_test.rs` | — | — |
| 10.4 | サンプル | `novel_scene.rs` | `--effects` | — |
| 10.5, 10.6 | README・doc コメント | README・公開の型 | — | — |
| 10.7 | 依存を足さない・2 つの向け先 | `Cargo.toml` の依存は変えない | — | — |

## Components and Interfaces

| Component | Layer | Intent | Req Coverage | Key Dependencies | Contracts |
|-----------|-------|--------|--------------|------------------|-----------|
| effects | types | 公開の値と検査 | 1, 2, 3, 4, 6 | types (P0) | Service |
| section | dsp | 段の係数と計算 | 3.7, 3.12, 4 | なし | Service |
| equalizer | dsp | 帯域から段の列を作る | 3 | section (P0) | Service |
| sound_chain | dsp | 音の加工の中身 | 1.6, 3, 4, 6 | section・equalizer (P0) | State |
| limiter | dsp | マスターの加工の中身 | 5 | なし | State |
| reverb_preset | dsp | プリセットと換算 | 2.2, 9.5, 9.7 | effects (P0) | Service |
| xapo・effect | output | COM の殻 | 6, 8, 9 | windows-core (P0) | Service |
| xaudio/reverb | output | リバーブの道 | 2 | `CreateAudioReverb` (P0) | Service |
| Output | output | エンジンから頼む操作 | 全部 | — | Service・Event |
| routing | engine | 定位を重ねた行列 | 1 | effects (P0) | Service |
| engine/effects | engine | 加工の命令と行列の移り | 1.10, 6, 7, 8 | Output (P0) | State |
| engine/reverb | engine | 響きの状態と残響の時計 | 2 | Output・Taper・Written (P0) | State |

### 公開の口

#### effects と Mixer

##### Service Interface

```rust
/// 音 1 つに掛ける加工。`Default` は何も掛けない。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Effects {
    /// 定位。`None` なら定位しない。
    pub placement: Option<Placement>,
    /// 低い帯域から順のゲイン（dB・-24〜24）。0・5・10・15・31 個。
    pub equalizer: Vec<f32>,
    /// プリアンプ（dB・-24〜24）。
    pub preamp: f32,
    /// こもらせるフィルタ。
    pub muffle: Option<Muffle>,
    /// 音量を測るか。
    pub metered: bool,
}
pub struct Placement { pub side: f32, pub distance: f32 }      // -100〜100、0 以上
pub enum Muffle {                                                // Hz・20〜20,000
    LowPass { cutoff: f32 },
    BandPass { low: f32, high: f32 },
}
pub struct Reverb { pub preset: ReverbPreset, pub mix: f32 }     // 0〜100
pub enum ReverbPreset { Generic, PaddedCell, Room, /* 29 種類 */ Plate }
pub struct Loudness { pub value: f32, pub time: i64 }            // 0〜100、crate::now と同じ時計

impl Mixer {
    pub fn set_placement(&self, id: SoundId, placement: Option<Placement>) -> Reply<()>;
    pub fn set_equalizer(&self, id: SoundId, gains: &[f32]) -> Reply<()>;
    pub fn set_preamp(&self, id: SoundId, gain: f32) -> Reply<()>;
    pub fn set_muffle(&self, id: SoundId, muffle: Option<Muffle>) -> Reply<()>;
    pub fn set_metered(&self, id: SoundId, metered: bool) -> Reply<()>;
    /// 「分からない」は `None`。
    pub fn loudness(&self, id: SoundId) -> Reply<Option<Loudness>>;
    pub fn set_reverb(&self, bus: Bus, reverb: Option<Reverb>) -> Result<(), Error>;
    pub fn set_limiter(&self, on: bool) -> Result<(), Error>;
}
```

- `PlayRequest`・`SoundStatus` は `effects: Effects` を 1 つ持つ。`Snapshot` は `reverbs: [Option<Reverb>; 4]`（`Bus` の並びの順）と `limiter: bool` を持つ。`BusStatus` はマスターも使うので変えない。
- 検査は `Mixer` で行い、`play` と変更の口が同じ関数を使う。範囲の外は端に収めて記録を 1 行残す。NaN は `Error::InvalidValue`。EQ の個数の誤りと、収めた後に下の端が上の端以上のバンドパスは、新しい `Error::InvalidEffect` にする。どちらの場合も命令を送らないので、今の値は変わらない。`play` では、番号を出さずに誤りを返す。
- 距離の範囲は 0〜`f32::MAX` で、無限大は端に収まる。
- 読み出す値は収めた後の値で、出力の周波数による上限（4.7）を掛ける前の値にする。

### 計算（dsp）

#### section

段は Andrew Simper の状態変数フィルタ（SVF）で、`g`・`k` と混ぜる割合 `m0`・`m1`・`m2` の 5 つの値を持つ。`g = tan(π × 周波数 ÷ 出力の周波数)` で、値が動く間の計算では `a1 = 1 ÷ (1 + g(g + k))` をサンプルごとに求める。

| 使い方 | k | m0・m1・m2 |
|---|---|---|
| EQ の 1 帯域 | `1 / (Q × A)`（`A = 10^(dB/40)`） | 1・`k(A² − 1)`・0 |
| ローパス | √2 | 0・0・1 |
| ハイパス（バンドパスの下の端） | √2 | 1・`−k`・−1 |
| 素通し | 前か後の値 | 1・0・0 |

- 作れる上限の周波数は、出力の周波数の 0.45 倍にする。こもらせるフィルタはこれより高い値をこの上限に替え（4.7）、EQ はこれより高い帯域を作らない（3.7）。48,000 Hz では 31 帯域の全部、44,100 Hz では 20,000 Hz を除く 30 帯域を作る。
- 計算は 3 つ持つ。**素直な形**は 1 サンプルずつ全部の段を通る。テストの基準と、8 フレーム未満の区切りと、x64 でない向け先が使う。**8 段まとめ**は、段ごとに 1 サンプルずつずらして 8 段を同時に進める SSE の形で、x64 で使う。**動いている間の形**は 5 つの値をサンプルごとに直線で動かす。
- 素直な形と 8 段まとめは同じ順で同じ演算をするので、結果のビットが同じになる〔測〕。テストで固定する。
- 1 回の終わりに、絶対値が 1e-15 未満の状態を 0 にする。無音の間に、桁の小さすぎる数で計算が遅くなるのを防ぐ。
- SSE の計算は `#[target_feature(enable = "sse")]` の関数に置き、`unsafe` は入口の呼び出し 1 か所だけにする。
- arm64 では素直な形を使う。負荷は測っていない。

#### equalizer

```rust
pub(crate) fn centers(count: usize) -> Option<&'static [f32]>;
/// `gains` は `centers` と同じ長さ。中心の周波数での合計が `gains` になる段の列を返す。
pub(crate) fn solve(gains: &[f32], sample_rate: f32) -> Vec<Section>;
```

- 中心の周波数は ukadoc の表の値を使う（5: 63・250・1,000・4,000・16,000、10: 32・64・125・250・500・1,000・2,000・4,000・8,000・16,000、15: 25〜16,000、31: 20〜20,000）。
- `Q` は帯域の間隔の比 `r`（4・2・2^(2/3)・2^(1/3)）から `√r ÷ (r − 1)` で決める。
- 帯域の重なりは、各帯域の dB を未知数とするニュートン法で補正する。誤差 0.01 dB 未満か 20 回で止める。測った全部の組は 3 回以内で終わり、31 帯域で 0.6〜0.7 ミリ秒（最大 1.5 ミリ秒）だった〔測〕。
- 計算はエンジンのスレッドで行う。EQ の列が前と同じなら前の結果を使う。距離を毎フレーム変える呼び手のために要る。

#### sound_chain

```rust
/// エンジンが渡す値。周波数によらない。
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct VoiceEffects {
    pub equalizer: Vec<f32>, pub preamp: f32, pub muffle: Option<Muffle>,
    pub distance: f32, pub metered: bool,
}
/// XAudio2 が写して音声のスレッドへ届ける値。`f32` と `u32` だけで、どのビットも有効。
#[repr(C)] #[derive(Clone, Copy)]
pub(crate) struct ChainParams {
    preamp: f32, sections: [[Section; 8]; 5], distance: f32, metered: u32,
}
```

- 段は 40 個（EQ 32・こもらせるフィルタ 8）で、8 個ずつの 5 組にする。組の全部が素通しなら、その組を飛ばす。
- 新しい値を受けたら、今の値から 10 ミリ秒で移す。移っている途中に受けたら、その途中の値から始め直す。素通しから始まる段は、`g` と `k` を先に新しい値へ替え、`m` だけを動かす。素通しへ戻る段は逆にする。作ったときの値は、移さずに使う（7.1）。
- 直線で動かす形は、比で動かす形と、新旧 2 つの計算を重ねる形と比べて選んだ。31 帯域の全部を乱数で動かすと、±6 dB では山が定常の 1.2 倍以内に収まる。±12 dB では 50 Hz で 2.3 倍、±24 dB を 200 ミリ秒ごとに動かすと 3.9 倍、10 ミリ秒ごとでは 22 倍まで一時的に大きくなる。1,000 Hz では、200 ミリ秒ごとの動かし方なら ±24 dB でも定常とほぼ同じである〔測: `research.md` 11.3 節〕。
- 帯域の数が変わって段の中心の周波数が替わる組は、前半の 5 ミリ秒で素通しへ戻し、後半の 5 ミリ秒で新しい帯域へ移す。5 つの値をそのまま直線で動かすと、全部 +12 dB の 31 帯域から 5 帯域への変更で、50 Hz の音のサンプルの間の段が定常の 66 倍になる。この形では 2.0 倍で済む〔測〕。交互の ±24 dB のような大きな EQ では、帯域の数の変更でも一時的な山が残る。
- 値の変わった組だけを「動いている間の形」で計算し、ほかの組は 8 段まとめのまま計算する。距離・プリアンプ・測るかどうかの変更は、どの組も動かさない。距離を毎フレーム変える呼び手が居ても、EQ の負荷は増えない（3.12）。
- 距離のこもりは 1 次のローパスで、境目を `20,000 ÷ (距離 − 1)` Hz にする。距離 1 で素通しにつながり、距離 2 で 20,000 Hz、3 で 10,000 Hz、5 で 5,000 Hz になる。1 以下では掛けない。計算は `a = 1 − exp(−2π × 境目 ÷ 出力の周波数)`、`y += a(x − y)` で行い、「section」の上限は使わない。境目がどれだけ高くても `a` が 1 に近づくだけなので、距離 1 の素通しに切れ目なくつながり、遠いほど必ずこもる。`a` は左右と減衰に合わせて 30 ミリ秒で直線に移す（1.10）。境目の式は要件に無い、設計で決めた値である。
- 測定は、チャンネルごとの RMS の最大に 100 を掛ける。リミッターの前なので 1.0 を超えることがあり、100 に収める。

#### limiter

- 先読み 5 ミリ秒。必要な下げ幅の、先読みの間の最小値を取り、戻りは 0 から 1 まで 200 ミリ秒の直線にし、先読みと同じ長さの平均でなめらかにする。全部のチャンネルに同じ下げ幅を掛ける。
- 入れてから切り終えるまで、出力の最後を ±1.0 で切る。効き終わった後は丸めの誤差を除くだけで、波形を切ることは無い。入れた直後の約 15 ミリ秒は、下げ幅がまだ全部は効かないので、1.0 を超えた所が切られる。1.0 以下の音は、5 ミリ秒遅れるほかはビットまで同じで、抑えた後は約 200 ミリ秒で元に戻る〔測〕。
- 切っている間は、遅れを入れず、サンプルに触らない（検査だけ）。入れるときは、先読みのメモリを 5 ミリ秒で満たしてから、10 ミリ秒で重ねて移る。切るときも 10 ミリ秒で重ねる。このため、入れてから効き終わるまで約 15 ミリ秒掛かる。
- 重ねる間、5 ミリ秒ずれた同じ音が混ざる。100 Hz の正弦波では、切るときに 10 ミリ秒の間の山が 0.50 から 0.29 に下がった。急な段は無い〔測〕。

#### reverb_preset

- `ReverbPreset` から、手で書いた構造体 `XAUDIO2FX_REVERB_PARAMETERS` の値と、残響の長さを返す。`WetDryMix` はいつも 100 にする。
- 値と式は FAudio の `include/FAudioFX.h` と `ReverbConvertI3DL2ToNative9`（`src/FAudioFX_reverb.c`）から移す。リバーブは 2 チャンネルで動かすので、`RearDelay` は 7.1 用でない 5 にする。FAudio の関数は `DisableLateField` に触れない〔読〕ので、0 を入れる。
- ファイルの先頭に、FAudio の著作権表示（Copyright 2011-2024 Ethan Lee, Luigi Auriemma, and the MonoGame Team）と zlib の全文と、Rust に書き直して変えたことの表示を置く。README の License の節にも書く。
- テストの期待値は、SDK のヘッダーの関数を C++ で呼んだ 29 組の結果にする。

### 出力

#### Output（口）

##### Service Interface

```rust
trait Output {
    // 今の操作に足す
    /// 次の `commit` で効く。
    fn set_voice_effects(&mut self, voice: VoiceId, effects: &VoiceEffects);
    /// 測る加工が無ければ `None`。
    fn loudness(&self, voice: VoiceId) -> Option<Loudness>;
    /// 道を足す・中の響きを替える・道を外す。すぐに効く。呼ぶ前に `commit` を済ませ、響きの大きさを 0 にしておく。
    fn set_bus_reverb(&mut self, bus: Bus, preset: Option<ReverbPreset>) -> Result<(), OutputError>;
    /// 元の音と響きの大きさ（割合）。次の `commit` で効く。
    fn set_bus_mix(&mut self, bus: Bus, dry: f32, wet: f32);
    /// 次の `commit` で効く。
    fn set_limiter(&mut self, on: bool);
}
```

`VoiceSpec` に `effects: VoiceEffects` を足す。

##### Event Contract

```rust
enum OutputEvent {
    /// 加工を用意できず、省いて続けている。`kept` なら、加工は在るが値を渡せず、前の値のまま続けている。
    EffectOmitted { effect: EffectKind, code: i32, kept: bool },
    /// 数でない値が出たので、加工を初めの状態に戻した。`None` はマスター。
    EffectReset { voice: Option<VoiceId> },
}
enum EffectKind { Sound, Reverb, Master }   // Reverb はエンジンの記録だけで使う
```

- 加工の失敗は `Failed` を使わない。`Failed` は出力を失った合図で、無音の続行に入ってしまう（8.5）。
- リバーブの失敗は `set_bus_reverb` の戻り値だけで知らせ、`EffectOmitted` は使わない。記録はエンジンが両方の道で同じ関数を使い、1 行にする（8.3）。
- `EffectReset` は、音声のスレッドが原子的な印を立て、`XaOutput::advance` がそれを見て返す。音声のスレッドから送り口を使わない。鳴っている間は、約 50 ミリ秒ごとのブロックの終わりで `advance` が呼ばれる。

#### xapo と effect

- `xapo.rs` に手で書く物は、`IXAPO`・`IXAPOParameters` の 2 つの口と、構造体 4 つ（`XAPO_REGISTRATION_PROPERTIES` 1,068 バイト・`XAPO_LOCKFORPROCESS_PARAMETERS` 12 バイト・`XAPO_PROCESS_BUFFER_PARAMETERS` 16 バイト・`XAUDIO2FX_REVERB_PARAMETERS` 57 バイト）である。全部 `#[repr(C, packed)]` にする。大きさと各欄のオフセットは、SDK 10.0.28000.0 のヘッダーを C++ で読んで求めた値（`research.md` 11.5 節）と突き合わせる。`XAUDIO2FX_REVERB_PARAMETERS` だけは、値を作る `dsp/reverb_preset.rs` に置く（`dsp` は `output` を使わないため）。
- `Effect<P>` に差す中身の約束（トレイト）は `dsp/mod.rs` に置く。中身は測った大きさを返すだけで、時刻と組にして渡すのは殻が行う。
- `Effect<P>` は、`UnsafeCell` を包んだ状態を持つ。`#[implement]` は中身に `Send` と `Sync` を求める〔測〕ので、包みに `unsafe impl Sync` を書く。根拠は、`Process` と `SetParameters` が音声のスレッドで順に呼ばれること、`LockForProcess` と解放がその間に重ならないことである。
- `Process` の中では、確保・ロック・待ち・記録をしない。添字の範囲外と整数の割り算を書かず、panic する道を作らない。万一の panic は、`extern "system"` の境でプロセスが止まり、COM の外へ巻き戻らない（今の `callback.rs` と同じ）。
- `BufferFlags` が無音のときは、メモリの中身を読まずに 0 とみなす。段の状態が残っていれば処理を続ける。
- 測った音量は、`Arc` で分け合う原子的な 2 つの値（時刻と大きさ）で渡す。書く側は時刻を「書き換え中」にしてから大きさを書き、最後に時刻を書く。読む側は、前後の時刻が同じになるまで 4 回まで読み直し、だめなら前に読めた値を返す。時計は `XaOutput` と同じ `clock` を `Process` の中で読む。
- 測り始めには、大きさ 0 と今の時刻を入れておく。まだ 1 度も処理していない音は 0 になる。

#### XaOutput と voice

- 元の voice は、音の加工を挿して作る。失敗したら、加工なしでもう 1 度作る。それで成功したら `EffectOmitted` を送り、この出力の間は加工なしで作る。2 回目も失敗したら、今と同じ誤りを返す。
- マスターの加工は、マスターを作って出力のチャンネル数が分かった後に、`SetEffectChain` で挿す。マスターの `SetEffectChain` は、OS の音量計で挿す・外す・挿し直すが成功した〔測: `design-validation.md`〕。自前の XAPO でも成功した〔測: `research.md` 11.8〕。
- `set_voice_effects` は、EQ の列が変わったときだけ `solve` を呼び、`ChainParams` を作って `SetEffectParameters` に渡す。
- `SourceVoice` を手放すと voice が壊れ、XAPO も解放される（8.6）。

#### xaudio/reverb

| voice | 周波数 | チャンネル | 段階（`ProcessingStage`） | 送り先 |
|---|---|---|---|---|
| 系統 | 出力と同じ | 出力と同じ | 0（今のまま） | マスター・中継 |
| 中継 | 出力と同じ | 2 | 1 | リバーブ |
| リバーブ | 48,000 Hz | 2 | 3 | マスター |

- `XaOutput` の欄は、元の voice → 系統 → 中継 → リバーブ → マスターの順に並べる。壊す順は欄の並びで決まり、送り先より先に送り元を壊す必要がある。
- 作る順は、リバーブ → 中継 → 系統の送り先の変更。外す順は逆にする。
- 系統の送り先を変えると、行列が既定値に戻る〔読〕。このため、足すのも外すのも、元の音の大きさが 1（既定の行列と同じ）のときだけ行う。種類の変更では送り先に触らず、リバーブの部品だけを `SetEffectChain` で替える。
- 系統から中継へは、前左と前右を渡す（出力が 1 チャンネルなら、両方に同じ音）。リバーブからマスターへは、前左と前右へ返す（1 チャンネルなら半分ずつ足す）。
- `CreateAudioReverb` は、響きを初めて頼まれたときに引く。無ければ `EffectKind::Reverb` を省く（9.4）。

#### SilentOutput

足した操作を `Op` に記録する。`loudness` は `None` を返す（6.7）。テストでは、`Probe` で測った音量を差し込み、`set_bus_reverb` と音の加工を失敗させられるようにする。

### エンジン

#### routing と engine/effects

`output_matrix(source, output, balance, placement)` の計算:

- 定位が無ければ、今と同じ行列を返す。
- 定位が在れば、音声のチャンネルごとの左右への係数 `(l, r)` を平均 `(l + r) ÷ 2` にし、左右の両方へ同じ値を置く。モノラルは 1.0、ステレオは 0.5 ずつになる。
- 左右の配分は、今のバランスと同じ式（寄せた側は 1、反対の側は `1 − |左右| ÷ 100`）を使い、バランスの割合も掛ける。減衰は `1 ÷ max(距離, 1)`。
- 出力が 1 チャンネルなら、左右の配分を掛けない。バランスは今と同じに掛かる。

行列の移り（`Blend`）:

- 定位の変更は、書いてある行列から新しい行列へ、区切り 3 回で直線に動かす。1 回の区切りに 1 回だけ進める。XAudio2 が、書いた値への変化を各区切りの頭の 1 ミリ秒でなめらかにする〔測〕。
- 途中で新しい定位が来たら、その時点の行列から 3 回で動かし直す。
- バランスの変更は今と同じく 1 回で書く。移りの途中なら、行き先だけを変える。
- 動いていない音は、1 回で書く。voice を作り直すときは、行き先の行列で作る。
- 距離のこもりは `VoiceEffects::distance` で渡し、音の加工が、行列と同じ 30 ミリ秒で移す。

測った音量の答え（上から順に判定する）:

| 条件 | 答え |
|---|---|
| 音が無い | `Error::NoSuchSound` |
| 測るよう頼まれていない | `None` |
| デバイスが無い、または読み込み中 | `None` |
| 音の加工を省いている | `None` |
| 一時停止 | 値 0・今の時刻 |
| シークの途中で voice が無い | 値 0・今の時刻（鳴っていない。6.7 の「分からない」には当たらない） |
| ほか | 出力が返す値 |

省いた物の記録: `Core` が、`EffectKind` ごとに最後に記録した HRESULT を持ち、同じ値なら記録しない（8.3）。`Mixer` を開いている間はこれを消さない。`EffectReset` の記録は、音 1 つに 1 回、マスターは出力 1 つに 1 回にする。

#### engine/reverb

##### State Management

```rust
struct BusReverb {
    wanted: Option<Reverb>,
    attached: bool,                   // 響きの道が在る。替えに失敗した後や初めの状態に戻した後は、`live` が無くても在る
    live: Option<ReverbPreset>,       // 今の出力に在って、使える響き
    failed: bool,                     // `wanted` の種類が変わるか、出力が新しくなると消す
    dry: Written, wet: Written,
    fading: Option<Taper>,
    sounding_at: Option<i64>,         // 響きの在る系統で、最後に音が鳴っていた時刻
    tail: i64,                        // 道の中の響きの残響の長さ。`live` が無くなっても、替えるまでは鳴り続ける
}
```

- 目標の大きさは、響きが在って `wanted` と同じ種類なら `dry = 1 − 割合`・`wet = 割合`、無ければ `dry = 1`・`wet = 0`。種類の変更の途中は、`wet` だけを 0 にする。
- 用意に失敗したら `dry = 1` のままにする。割合が 100% でも、元の音が消えない（8.1）。
- 系統がミュートされていれば `wet` の目標を 0 にする。マスターのミュートは、マスターの音量が響きにも掛かるので、足す処理は無い（2.10）。
- `flush` が、音量と同じ所で 1 回進める。系統のミュートと響きの大きさは、同じ `commit` で効く。
- `reapply_all` は、`live` を消し、voice を作り直す前に響きを付け直す。前の出力の残響は戻らない。
- 閉じるときは、`wet` の目標だけを 0 にし、`dry` は今の値に留める（`dry` を 1 に戻すと、割合 100% の系統で、聞こえなかった元の音が一瞬聞こえる）。`settle_close` は響きの絞りも終わってから出力を壊す。`Taper` の締め切り 60 ミリ秒が在るので、合図が来なくても閉じる（2.13）。

## Error Handling

| 失敗 | 扱い | 記録 |
|---|---|---|
| 範囲の外の値 | 端に収めて続ける | `warn` 1 行（今の `check`） |
| NaN・EQ の個数・バンドパスの端の順 | 誤りを返し、値を変えない | 呼び手に返すだけ |
| 知らない番号・終わった音 | `Error::NoSuchSound` | `debug` 1 行（今と同じ） |
| 音の加工・マスターの加工・リバーブを用意できない | それだけを省いて鳴らす | `warn` 1 行（種類ごとに、最後に記録した HRESULT と違うときだけ） |
| `SetEffectParameters` の失敗 | 前の値のまま鳴らす | 同上 |
| 処理の途中の数でない値・10,000 を超える値 | 0 に替え、状態を消して続ける | `warn` 1 行（音ごとに 1 回） |
| 出力の喪失 | 今と同じ（無音の続行） | 今と同じ |

加工なしの作り直しは、出力を組み立て直すたびにもう 1 度試す（8.4）。

## Testing Strategy

### Unit Tests（デバイスも時計も使わない）

- **routing**: 左右の対称と入れ替え（1.4）、距離 1・2・4 の大きさ（1.5）、モノラルの正面が定位なしと同じ（1.13）、-100 と 100 の無音（1.14）、ステレオと 5.1 の平均（1.8）、バランスとの積（1.9）、1・2・8 チャンネルの出力（1.11）。
- **section**: 8 段まとめと素直な形のビットの一致。ローパスとバンドパスの、境目の内と外の大きさ（4.1・4.2、300〜3,400 Hz を含む）。上限より高い周波数（4.7）。1 組だけが動いている間の、ほかの組のビットの一致。
- **equalizer**: 5・10・15・31 個の中心の周波数が ukadoc の表と同じこと（3.2）。44,100 Hz と 48,000 Hz で、全部 ±24 dB・交互の ±24 dB・決まった乱数の列を `f32` で処理し、中心の大きさが 0.5 dB 以内（3.7）。
- **sound_chain**: 何も頼まれていない音のビットの一致（7.10・3.8）、作った値が最初のサンプルから効く（7.1）、変更が 10 ミリ秒で終わり、サンプルの間の段が決めた上限を超えない（3.9・4.8）、RMS の値とチャンネルの最大（6.2）、測る場所（6.3）、距離 1・1.01・1.5・2・4 の順に高い音が小さくなる（1.6、22,050 Hz の出力を含む）、数でない値と 1e30 の後も鳴り続ける（8.7）。
- **limiter**: 1 と 2 と 8 チャンネルで、大きな乱数の入力の出力が 1.0 以下（5.1・5.4）、1.0 以下の音のビットの一致（5.6）、切っている間の一致（5.3）、入り切りの段の大きさ（5.5）。
- **reverb_preset**: 29 組の全部の欄が、ヘッダーの計算の結果と同じ（9.5）。
- **xapo・reverb_preset**: 構造体 4 つの大きさと各欄のオフセット（9.1）。
- **effects・status**: 収め方と断り方の全部の分かれ道（1.12・2.11・3.3・3.6・4.6・4.10・7.7）、`to_request` の往復（7.6）。

### Integration Tests（`Core` を通す）

- 鳴らす頼みの加工が `VoiceSpec` に載り、シーク・一時停止・再開・出力の作り直しの後も同じ値になる。失っている間に変えた値と、変わったチャンネル数も含める（7.1〜7.3）。
- 定位の変更が区切り 3 回で移り、途中の変更で跳ばない（1.10）。
- 響きの付け外し・種類の変更が 100 ミリ秒以内で終わり、割合だけの変更では部品を替えない（2.6・2.12）。ミュートで `wet` が 0 になる（2.10）。
- 終わりの知らせの時刻が、響きの有無で変わらない（2.7）。残響の間は `suspend` が出ず、長さが過ぎると出る（2.8）。閉じるときは絞ってすぐに壊す（2.13）。
- 音の加工・マスターの加工・リバーブをそれぞれ失敗させ、音が鳴り続けること、響き 100% でも元の音が 1 のままなこと、記録が 1 行だけなこと、作り直しでもう 1 度試すこと（8.1〜8.5）。マスターの `EffectReset` で、在る響きが新しい部品に替わること（8.7）。閉じる間、`dry` が動かないこと。
- 測った音量の答えの表の全部の行（6.5〜6.9）。

### 本物を通すテスト

- マスターの音量 0% で、加工と測定と響きとリミッターを全部付けた音を鳴らす。`Snapshot` の値と、終わりの知らせが「最後まで鳴った」ことを見る。デバイスが在れば測った音量が `Some` で 0 より大きく、無ければ `None` になることを、どちらでも成功する形で書く（10.3）。音量 0% でも測った音量は 0 にならない。
- `XaOutput` のテストで、XAPO が voice と一緒に解放されること、`CreateAudioReverb` が引けること（9.2）、29 種類の値が断られないことを見る。
- 3.12 の負荷は、`#[ignore]` のテストを `--release` で走らせて測り、中央値を `research.md` に書く。EQ を動かさない場合と、距離を区切りごとに変える場合の 2 つを測る。
- `cargo check --target aarch64-pc-windows-msvc` を通す（10.7）。

### サンプル

`novel_scene --effects` を足す。左 → 右 → 遠く、響き（`Cave` → `Hangar` → 外す）、ローパスと電話の声、EQ の低音と高音を順に鳴らし、段ごとに 1 行出して終わる。耳で確かめるのは完了の前に 1 回にする。

## Performance & Scalability

| 目標 | 見込み |
|---|---|
| ステレオ 8 個 × 31 帯域・48,000 Hz で、区切りの 10% 以下（3.12） | 2.0〜2.6%〔測: XAPO の殻ごと。`research.md` 11.9〕。設計の段で、CPU が約 6 割埋まった状態で計算だけを測った値は 4.8〜5.6% |
| 同じ 8 個の値が全部同時に動いている 10 ミリ秒の間 | 約 15%〔測: 1 段ずつの形〕。EQ の値を変えた組だけに掛かる。距離の変更では掛からない |
| 同じ物を 192,000 Hz | 14〜21%〔測〕 |
| 64 個 × 31 帯域・192,000 Hz | 単純に 8 倍すると 111〜170% で、間に合わない |
| リミッター・192,000 Hz・8 チャンネル | 0.7%〔測〕 |

掛けられる数に上限は設けない。要件が求めるのは 48,000 Hz で 8 個までで、最後の行は使い方として起こりにくいからである。README に、帯域と音の数だけ負荷が増えることと、EQ を短い間に大きく動かすと一時的に音が大きくなりうることを書く。

## 実装の順番と規模

1. **XAPO の殻を、何もしない中身で本物の XAudio2 に挿す**（宣言とレイアウトのテストを含む）。マスターの `SetEffectChain` もここで確かめる。
2. 計算の部品（section・equalizer・sound_chain・limiter・reverb_preset）は互いに独立なので、並べて進められる。
3. 出力の口と `XaOutput`・`SilentOutput`。
4. エンジン（命令・行列の移り・測った音量・省いた物の記録・響き・残響の時計）。
5. 本物を通すテスト・サンプル・README・負荷と arm64 の確かめ。

タスク数の見積もりは 26（宣言と殻 2、公開の型と状態 2、計算 7、出力 5、エンジン 6、仕上げ 4）。上限の 30 に収まる。

## 設計の討議で決めたこと / Risks

2026-12-26 の設計の討議で、8 件とも決めた。

1. **距離によるこもりの強さ**（距離 2 で 20,000 Hz、3 で 10,000 Hz、5 で 5,000 Hz の 1 次のローパス）。
2. **響きの種類の変更で、割合が 100% のときの短い途切れ**（前の響きを絞ってから次を上げるので、割合 100% では数十ミリ秒、音がほとんど聞こえなくなる。新旧のリバーブを重ねれば避けられるが、サブミックスが増える）。
3. **リミッターの入り切りの重ね**（入れた後だけ 5 ミリ秒遅れる。いつも 5 ミリ秒遅らせれば重ねは要らないが、使わない人の音も遅れる）。
4. **再生速度を変えた音の EQ**（速度を掛けた後の、耳に届く周波数に合わせる。正典はどちらかを書いていない）。
5. **EQ を大きく動かしたときの一時的な山**（そのまま受け入れ、README に書く。移る時間を延ばせば減る見込みだが、正典は約 10 ミリ秒と書いている）。
6. **192,000 Hz で多くの音に 31 帯域を掛けるときの上限**（設けず、README に書く）。
7. **SSE の計算に使う `unsafe`**（`tech.md` は `unsafe` を Windows の API の呼び出しに限っている。SSE の関数を呼ぶ入口の 1 か所だけを、この spec の例外にする。`// SAFETY:` に、x86_64 では SSE がいつも使えることを書く。steering は変えない。計算の中身は `#[target_feature(enable = "sse")]` の関数に置けば `unsafe` なしで書ける〔測: rustc 1.101〕）。
8. **`flele` の使用許諾の表記**（zlib のコードを移すので、`Cargo.toml` を `MIT AND Zlib` にする）。

確かめていないこと: 本物の 5.1 と 96,000 Hz のデバイス（マスターの周波数とチャンネル数を指定して代えた）、arm64 での動きと負荷。

//! 出力の口と、出力が返す合図。

pub(crate) mod silent;
pub(crate) mod xaudio;

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::dsp::sound_chain::VoiceEffects;
use crate::effects::{Loudness, ReverbPreset};
use crate::reader::ChannelLayout;
use crate::stream::Block;
use crate::types::Bus;

/// 出力の操作の失敗（HRESULT と説明の文）。
pub(crate) type OutputError = windows_core::Error;

/// 出力の合図をエンジンの受け口へ送る口。コールバックから呼ぶので、待たない。
pub(crate) type OutputEventSender = Arc<dyn Fn(OutputEvent) + Send + Sync>;

/// 出力を組み立てる口。
pub(crate) trait OutputFactory: Send {
    /// 組み立ては長くて 0.7 秒掛かる。2 つ目の値は、組み立てを終えた時刻（失敗でも返す）。
    fn attach(
        &mut self,
        events: OutputEventSender,
        now: i64,
    ) -> (Result<Box<dyn Output>, OutputError>, i64);
}

/// エンジンが出力へ頼む操作。
pub(crate) trait Output {
    fn format(&self) -> OutputFormat;
    fn create_voice(&mut self, spec: &VoiceSpec) -> Result<VoiceId, OutputError>;
    /// `last` のブロックの後には入れない。
    fn submit(
        &mut self,
        voice: VoiceId,
        block: Arc<Block>,
        skip_frames: u32,
    ) -> Result<(), OutputError>;
    /// すぐに効く。`stop` も同じ。
    fn start(&mut self, voice: VoiceId) -> Result<(), OutputError>;
    fn stop(&mut self, voice: VoiceId) -> Result<(), OutputError>;
    /// voice を作ってからの通しの数。減らない。合図より先へ進んでいてよい。
    fn frames_played(&self, voice: VoiceId) -> u64;
    /// エンジンが終わりの合図を処理した。出力は、そのブロックを手放してよい。
    fn block_done(&mut self, voice: VoiceId, seq: u64);
    /// 音量・行列・速さの `set_*` は、次の `commit` で一緒に効く。
    fn set_voice_gain(&mut self, voice: VoiceId, gain: f32);
    /// 並びは `VoiceSpec::matrix` と同じ。
    fn set_voice_matrix(&mut self, voice: VoiceId, matrix: &[f32]);
    fn set_voice_ratio(&mut self, voice: VoiceId, ratio: f32);
    /// 次の `commit` で効く。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "加工を変える口ができるまで使い手が無い")
    )]
    fn set_voice_effects(&mut self, voice: VoiceId, effects: &VoiceEffects);
    /// 測る加工が無ければ `None`。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "測った音量を返す口ができるまで使い手が無い")
    )]
    fn loudness(&self, voice: VoiceId) -> Option<Loudness>;
    fn destroy_voice(&mut self, voice: VoiceId);
    fn set_bus_gain(&mut self, bus: Bus, gain: f32);
    fn set_master_gain(&mut self, gain: f32);
    /// 道を足す・中の響きを替える・道を外す。すぐに効く。呼ぶ前に `commit` を済ませ、響きの大きさを 0 にしておく。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "響きを変える口ができるまで使い手が無い")
    )]
    fn set_bus_reverb(&mut self, bus: Bus, preset: Option<ReverbPreset>)
    -> Result<(), OutputError>;
    /// 元の音と響きの大きさ（割合）。次の `commit` で効く。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "響きを変える口ができるまで使い手が無い")
    )]
    fn set_bus_mix(&mut self, bus: Bus, dry: f32, wet: f32);
    /// 次の `commit` で効く。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "リミッターを切り替える口ができるまで使い手が無い")
    )]
    fn set_limiter(&mut self, on: bool);
    fn commit(&mut self);
    fn request_ticks(&mut self, on: bool);
    fn suspend(&mut self);
    fn resume(&mut self) -> Result<(), OutputError>;
    /// 時計で進む出力だけが使う。
    fn advance(&mut self, now: i64, events: &mut Vec<OutputEvent>);
    /// 時計で進む出力だけが使う。
    fn next_deadline(&self) -> Option<i64>;
}

/// 出力の形。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct OutputFormat {
    pub channels: ChannelLayout,
    /// 区切りの長さ（100ns）。
    pub quantum: i64,
}

/// voice の番号。出力を作り直しても使い回さない。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct VoiceId(pub u64);

impl VoiceId {
    /// まだ使っていない番号。どの出力も、voice の番号をここから取る。
    pub(crate) fn next() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Self(NEXT.fetch_add(1, Ordering::Relaxed))
    }
}

/// voice を作るときの値。
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct VoiceSpec {
    pub bus: Bus,
    pub sample_rate: u32,
    pub channels: u16,
    pub gain: f32,
    /// 音声の s 番から出力の d 番への係数を `[channels * d + s]` に置く（XAudio2 の `SetOutputMatrix` の並び）。
    pub matrix: Vec<f32>,
    pub ratio: f32,
    pub effects: VoiceEffects,
}

/// 出力がエンジンへ返す合図。`time` は合図が起きた時刻。
/// `Failed` は、値を返さない操作（音量・行列・速さの書き込みと `commit`）の失敗で、`operation` は記録に入れる句。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum OutputEvent {
    BlockEnded {
        voice: VoiceId,
        seq: u64,
        time: i64,
    },
    Tick {
        time: i64,
    },
    Lost {
        code: i32,
    },
    VoiceError {
        voice: VoiceId,
        code: i32,
    },
    Failed {
        code: i32,
        operation: &'static str,
    },
    /// 加工を用意できず、省いて続けている。
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "加工を挿す出力ができるまで作り手が無い")
    )]
    EffectOmitted {
        effect: EffectKind,
        code: i32,
    },
    /// 数でない値が出たので、加工を初めの状態に戻した。`None` はマスター。
    #[expect(dead_code, reason = "加工を挿す出力ができるまで作り手が無い")]
    EffectReset {
        voice: Option<VoiceId>,
    },
}

/// 省いた加工の種類。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum EffectKind {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "加工を挿す出力ができるまで作り手が無い")
    )]
    Sound,
    /// エンジンの記録だけで使う。
    #[expect(dead_code, reason = "響きの失敗を記録するまで使い手が無い")]
    Reverb,
    #[expect(dead_code, reason = "マスターの加工を挿すまで作り手が無い")]
    Master,
}

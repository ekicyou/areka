//! 加工の計算の部品。デバイスも時計も使わず、出力の側も使わない。

pub(crate) mod equalizer;
pub(crate) mod limiter;
pub(crate) mod reverb_preset;
pub(crate) mod section;
pub(crate) mod sound_chain;

/// XAudio2 に挿す加工の殻に差す、計算の中身。
///
/// `prepare` の後の関数は音声のスレッドで動くので、確保・ロック・待ち・記録をせず、panic もしないこと。
pub(crate) trait Processor: Send + 'static {
    /// 鳴らしている間に渡す値。XAudio2 がバイトの並びとして写す。
    type Params: Copy + Send + 'static;

    /// 出力の周波数とチャンネル数に合わせて、要るメモリを全部確保する。もう 1 度呼ばれることもある。
    fn prepare(&mut self, sample_rate: u32, channels: usize);

    fn set_params(&mut self, params: &Self::Params);

    /// チャンネルを交互に並べたサンプルを、その場で書き換える。大きさを測ったら 0〜100 で返す。
    fn process(&mut self, samples: &mut [f32]) -> Option<f32>;

    /// 前のサンプルから持ち越した状態だけを消す。受け取った値は残す。
    fn reset(&mut self);
}

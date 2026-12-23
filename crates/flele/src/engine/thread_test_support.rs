//! エンジンのスレッドを、時計で進む出力と合成の読み手で動かすテストの相手役。

use std::cell::Cell;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::core_test_support::{FRAMES, info};
use crate::output::silent::{DEVICE_INVALIDATED, Probe, SilentOutput};
use crate::output::{Output, OutputError, OutputEventSender, OutputFactory};
use crate::stream::{
    Block, OpenRequest, ReaderEvent, ReaderEventSender, ReaderLink, ReaderSpawner, SpawnError,
};
use crate::types::SoundId;

/// 読み手を起こせず、鳴らす命令を処理したその場で終わる音のパス。
pub(crate) const BROKEN: &str = "broken";
/// 開いた後に、いつまでもブロックの届かない音のパス。
pub(crate) const LOADING: &str = "loading";
/// 20 ミリ秒で鳴り終わる音のパス。ほかのパスの音は終わらない。
pub(crate) const SHORT: &str = "short";

/// 組み立てた出力 1 つの記録と、合図の送り口。
type Attached = (Arc<Mutex<Probe>>, OutputEventSender);

/// 出力の組み立て役。写しは、組み立てた出力の一覧を共有する。
#[derive(Clone, Default)]
pub(crate) struct Devices {
    pub attached: Arc<Mutex<Vec<Attached>>>,
    /// これから組み立てる出力は、voice も合図も進めない。
    pub stalled: bool,
    /// どの組み立ても、これだけ掛けて失敗する。
    pub fails_after: Option<i64>,
}

impl OutputFactory for Devices {
    fn attach(
        &mut self,
        events: OutputEventSender,
        now: i64,
    ) -> (Result<Box<dyn Output>, OutputError>, i64) {
        if let Some(takes) = self.fails_after {
            let error = OutputError::new(DEVICE_INVALIDATED, "no device");
            return (Err(error), now + takes);
        }
        let output = SilentOutput::new(now);
        let mut probe = output.probe.lock().unwrap();
        (probe.waits, probe.stalled) = (true, self.stalled);
        drop(probe);
        let attached = (Arc::clone(&output.probe), events);
        self.attached.lock().unwrap().push(attached);
        (Ok(Box::new(output)), now)
    }
}

/// 頼まれたその場で、10 ミリ秒のブロックを渡す読み手を起こす。
pub(crate) struct Tones;

impl ReaderSpawner for Tones {
    fn spawn(
        &mut self,
        id: SoundId,
        open: OpenRequest,
        events: ReaderEventSender,
    ) -> Result<Box<dyn ReaderLink>, SpawnError> {
        if open.path == Path::new(BROKEN) {
            return Err(io::Error::other("no more threads"));
        }
        events(ReaderEvent::Opened {
            id,
            info: info(),
            looping: None,
            start: 0,
        });
        let blocks = [(LOADING, 0), (SHORT, 2)]
            .into_iter()
            .find(|(path, _)| open.path == Path::new(path))
            .map_or(u64::MAX, |(_, blocks)| blocks);
        Ok(Box::new(Tone {
            id,
            events,
            blocks,
            sent: Cell::new(0),
            generation: Cell::new(0),
        }))
    }
}

struct Tone {
    id: SoundId,
    events: ReaderEventSender,
    blocks: u64,
    sent: Cell<u64>,
    generation: Cell<u32>,
}

impl ReaderLink for Tone {
    fn credit(&self, blocks: u32) {
        let frames = 10 * FRAMES;
        let sent = self.sent.get();
        for seq in (sent..self.blocks).take(blocks as usize) {
            (self.events)(ReaderEvent::Block {
                id: self.id,
                generation: self.generation.get(),
                block: Arc::new(Block {
                    seq,
                    frames,
                    start_frame: seq * u64::from(frames),
                    last: seq + 1 == self.blocks,
                    wraps: false,
                    pcm: vec![0.0; frames as usize].into(),
                }),
            });
            self.sent.set(seq + 1);
        }
    }

    fn seek(&self, frame: u64, generation: u32) {
        self.generation.set(generation);
        (self.events)(ReaderEvent::SeekDone {
            id: self.id,
            generation,
            result: Ok(frame),
        });
    }
}

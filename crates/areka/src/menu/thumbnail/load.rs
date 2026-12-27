//! サムネイルを裏のスレッドで探し、1 つを選んで読む仕事。

use std::panic::{AssertUnwindSafe, catch_unwind};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use areka_emo_atlas::{AnimationLimits, LoopCount, PictureFrame, WicDecoderArm, load_picture};
use areka_ghost::catalog::thumbnail_files;
use areka_session::boot_resolve::pick_index;
use bevy_ecs::prelude::*;
use tracing::{debug, warn};
use wintf::ecs::widget::bitmap_source::{BoxedCommand, CommandSender, WintfTaskPool};
use wintf::ecs::{BitmapSourceResource, WicCore};

use super::arrive;
use crate::panic_report::message_from_payload;

/// 読んだ絵。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "届いた絵を出すまで本番から読まない")
)]
pub(super) struct Loaded {
    pub(super) size: (u32, u32),
    /// コマはファイルの順。1 枚以上。
    pub(super) frames: Vec<BitmapSourceResource>,
    pub(super) delays_ms: Vec<u32>,
    pub(super) loop_count: LoopCount,
}

/// 仕事 1 つの結果。候補が無ければ全部が空。
#[cfg_attr(
    not(test),
    expect(dead_code, reason = "届いた絵を出すまで本番から読まない")
)]
#[derive(Default)]
pub(super) struct Report {
    /// 選んだファイル。
    pub(super) path: Option<PathBuf>,
    /// 読めない・1 枚へ縮めた理由。記録は受け取る側が残す。
    pub(super) warnings: Vec<String>,
    pub(super) loaded: Option<Loaded>,
}

/// 候補から 1 つを `pick` で選ぶ。候補が無ければ `None`。
pub(super) fn choose(mut files: Vec<PathBuf>, pick: impl Fn(usize) -> usize) -> Option<PathBuf> {
    if files.is_empty() {
        return None;
    }
    Some(files.swap_remove(pick(files.len())))
}

/// `dirs` を探して読む仕事を裏で始める。`latest` が `generation` でなくなれば、仕事は途中でやめる。
///
/// 始めた仕事は、どの終わり方でも `arrive` を呼ぶ命令を 1 つだけ送る。土台が無ければ始めずに偽を返す。
pub(super) fn start(
    world: &World,
    dirs: Vec<PathBuf>,
    generation: u64,
    latest: Arc<AtomicU64>,
) -> bool {
    start_with(world, dirs, generation, latest, pick_index)
}

fn start_with(
    world: &World,
    dirs: Vec<PathBuf>,
    generation: u64,
    latest: Arc<AtomicU64>,
    pick: impl Fn(usize) -> usize + Send + 'static,
) -> bool {
    let wic = world.get_resource::<WicCore>();
    let pool = world.get_resource::<WintfTaskPool>();
    let (Some(wic), Some(pool)) = (wic, pool) else {
        warn!(
            event = "menu_thumbnail_unavailable",
            wic = wic.is_some(),
            task_pool = pool.is_some(),
            "[thumbnail::load] no thumbnail: WicCore or WintfTaskPool is not in the world"
        );
        return false;
    };
    let wic = wic.clone();
    pool.spawn(move |tx| async move {
        let mut delivery = Delivery {
            tx,
            generation,
            report: Report::default(),
        };
        let is_current = || latest.load(Ordering::Relaxed) == generation;
        let ended = catch_unwind(AssertUnwindSafe(|| {
            read(&mut delivery.report, &wic, &dirs, pick, is_current);
        }));
        if let Err(payload) = ended {
            let reason = message_from_payload(&*payload);
            let warning = format!("サムネイルを読む仕事が異常終了しました: {reason}");
            delivery.report.warnings.push(warning);
        }
    });
    true
}

/// 捨てられるときに、結果を受け取る処理を呼ぶ命令を 1 つ送る番人。送り忘れると、机が次の絵を読めなくなる。
struct Delivery {
    tx: CommandSender,
    generation: u64,
    report: Report,
}

impl Drop for Delivery {
    fn drop(&mut self) {
        let generation = self.generation;
        let report = std::mem::take(&mut self.report);
        let command: BoxedCommand = Box::new(move |world| arrive(world, generation, report));
        if self.tx.send(command).is_err() {
            debug!(
                event = "menu_thumbnail_undelivered",
                generation, "[thumbnail::load] the world is gone, dropping the thumbnail"
            );
        }
    }
}

/// 探す・選ぶ・読む・絵の資源にする、の順に進めて `report` に書く。`is_current` が偽を返したらそこで終わる。
fn read(
    report: &mut Report,
    wic: &WicCore,
    dirs: &[PathBuf],
    pick: impl Fn(usize) -> usize,
    is_current: impl Fn() -> bool,
) {
    if !is_current() {
        return;
    }
    let Some(path) = choose(thumbnail_files(dirs), pick) else {
        return;
    };
    let path = &*report.path.insert(path);
    if !is_current() {
        return;
    }
    let decoder = match WicDecoderArm::new() {
        Ok(decoder) => decoder,
        Err(e) => {
            report.warnings.push(format!("WIC を使えません: {e}"));
            return;
        }
    };
    let key_top_left = path
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("pnr"));
    let picture = match load_picture(&decoder, path, AnimationLimits::current(), key_top_left) {
        Ok(picture) => picture,
        Err(e) => {
            report.warnings.push(e.to_string());
            return;
        }
    };
    let shrunk = picture.shrunk.iter().map(ToString::to_string);
    report.warnings.extend(shrunk);
    let first = &picture.frames[0].image;
    let mut loaded = Loaded {
        size: (first.width, first.height),
        frames: Vec::with_capacity(picture.frames.len()),
        delays_ms: Vec::with_capacity(picture.frames.len()),
        loop_count: picture.loop_count,
    };
    for PictureFrame { image, delay_ms } in picture.frames {
        if !is_current() {
            return;
        }
        match BitmapSourceResource::from_pbgra(
            wic,
            image.width,
            image.height,
            image.stride,
            &image.pbgra,
        ) {
            Ok(frame) => loaded.frames.push(frame),
            Err(e) => {
                report.warnings.push(format!("画素から絵を作れません: {e}"));
                return;
            }
        }
        loaded.delays_ms.push(delay_ms);
    }
    report.loaded = Some(loaded);
}

#[cfg(test)]
#[path = "load_tests.rs"]
mod tests;

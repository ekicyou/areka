//! 台本のインストール・更新の要求の送り口を、起動せずに用意するテストの支え。

use std::fmt::Debug;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError};

use areka_ghost::sink::BootKey;
use areka_interface::layer_notice::{LayerNotice, tell};
use areka_placement::seat::GhostSeatId;
use bevy_ecs::world::World;

use super::{BootInbox, BootSender, SharedBoots, open, register};
use crate::install::RawInstallRequest;
use crate::update::RawUpdateRequest;

/// 起動が振る鍵と重ならない鍵。
fn fake_boot() -> BootKey {
    static NEXT: AtomicU64 = AtomicU64::new(1 << 32);
    BootKey(NEXT.fetch_add(1, Ordering::Relaxed))
}

fn sender<T: Debug + 'static>(world: &mut World, boot: BootKey) -> BootSender<T> {
    let mut tx = match world.get_non_send::<BootInbox<T>>() {
        Some(inbox) => inbox.tx.clone(),
        None => open(world),
    };
    tx.bind_boot(boot);
    tx
}

/// 席に新しい起動の鍵を当て、その席の台本の受け口と同じ送り口（インストール・更新）を返す。
pub(crate) fn put_fake_cues_for_test(
    world: &mut World,
    seat: GhostSeatId,
) -> (BootSender<RawInstallRequest>, BootSender<RawUpdateRequest>) {
    register(world);
    let boot = fake_boot();
    let senders = (sender(world, boot), sender(world, boot));
    tell(
        world,
        LayerNotice::SeatBound {
            seat,
            boot: Some(boot),
        },
    );
    senders
}

/// 受け口だけを試すときの、鍵の付いた送り口と受信端。
pub(crate) fn bound_channel<T: Debug>() -> (BootSender<T>, BoundReceiver<T>) {
    let (tx, rx) = wintf::ecs::world::waking_channel();
    let tx = BootSender {
        tx,
        boots: SharedBoots::default(),
        boot: Some(fake_boot()),
    };
    (tx, BoundReceiver(rx))
}

/// 要求だけを読む受信端。
pub(crate) struct BoundReceiver<T>(Receiver<(BootKey, T)>);

impl<T> BoundReceiver<T> {
    pub(crate) fn try_iter(&self) -> impl Iterator<Item = T> + '_ {
        self.0.try_iter().map(|(_, request)| request)
    }

    pub(crate) fn try_recv(&self) -> Result<T, TryRecvError> {
        self.0.try_recv().map(|(_, request)| request)
    }
}

/// 台本の文字列を本番と同じ解析と組み立てで cue にし、受け口へ最後まで配る。
pub(crate) fn play_into(script: &str, sink: impl dola::cue::CueSink + 'static) {
    let instructions = areka_parsers::sakura::parse(script);
    let compiled = areka_sakura::compile(
        &instructions,
        &areka_sakura::sysvar::SystemVarSnapshot::default(),
    );
    let sheet = compiled
        .sheet
        .with_absolute_start_time(dola::TimePoint::ZERO);
    let mut player = dola::cue::CuePlayer::from_sheet(&sheet).expect("原点は刻印済み");
    player.register_sink(Box::new(sink));
    player.tick(sheet.absolute_end_time().expect("原点は刻印済み"));
}

//! 「話すときに手前に出る」の、設定の窓からの書きと、窓の外で書けた知らせ。

use areka_placement::raise_on_talk::{seat_raise_on_talk, write_raise_on_talk};
use areka_placement::seat::GhostSeatId;
use areka_reactor::{EditSerial, SettingValue};
use areka_sylphya::WriteOutcome;
use bevy_ecs::world::World;

use super::model::RAISE_ON_TALK;
use super::{Answer, SettingsChangeSender, SettingsWritten, seat_kvs};
use crate::write_queue::Job;

/// 席のゴーストの層へ書く仕事を作る。
///
/// 席の記憶が無ければ warn を残して `None`（呼び手は書かずにその番号を受けたことにする）。
pub(super) fn write_job(
    world: &World,
    seat: GhostSeatId,
    on: bool,
    serial: EditSerial,
    done: SettingsChangeSender,
) -> Option<Job> {
    let Some(kvs) = seat_kvs(world, seat) else {
        tracing::warn!(
            event = "setting_write_unavailable",
            item = RAISE_ON_TALK.0,
            seat = seat.get(),
            "[settings] 出しているゴーストの記憶が無いので、「話すときに手前に出る」を書きません"
        );
        return None;
    };
    let setting = seat_raise_on_talk(world, seat);
    let before = setting.is_on();
    Some(Box::new(move || {
        let answer = Answer::new(
            done,
            SettingsWritten {
                seat,
                item: RAISE_ON_TALK,
                serial: Some(serial),
                before: Some(SettingValue::Toggle(before)),
                value: SettingValue::Toggle(on),
                outcome: None,
            },
        );
        answer.send(write_raise_on_talk(&kvs, &setting, on));
    }))
}

/// 窓の外（MCP）で書けた入／切を窓口へ返す知らせ（番号と前の値なし）。
pub(crate) fn written_outside(seat: GhostSeatId, on: bool) -> SettingsWritten {
    SettingsWritten {
        seat,
        item: RAISE_ON_TALK,
        serial: None,
        before: None,
        value: SettingValue::Toggle(on),
        outcome: Some(WriteOutcome::Written),
    }
}

#[cfg(test)]
#[path = "raise_on_talk_tests.rs"]
pub(crate) mod tests;

//! `Input` の段に、上の層の系が入る位置（系の組）を公開する。

use bevy_ecs::prelude::{IntoScheduleConfigs, SystemSet, World};
use bevy_ecs::schedule::Schedules;
use wintf::ecs::Input;
use wintf::ecs::pointer::dispatch_pointer_events;

use crate::balloon::clear_balloon_hover_on_leave;
use crate::choice_drain::drain_choice_selections;
use crate::shell_box_handler::clear_box_hover_on_leave;

/// 上の層の系が入る、`Input` の中の位置。
#[derive(SystemSet, Clone, Debug, PartialEq, Eq, Hash)]
pub enum InputSlot {
    /// `dispatch_pointer_events` の後・入力の 3 つの系（選択の取り出し・枠の離脱・バルーンの離脱）の前。
    BeforeChoiceDrain,
    /// 入力の 3 つの系の後・areka-session の取り出しの系の前。
    AfterBalloonLeave,
}

/// 2 つの組の順を決める（入力の系の登録と一緒に 1 回）。
///
/// 順を名前で決めない系どうしは登録の順では走らないので、上の層の系は必ずどちらかの組に入れる。
pub fn register_input_slots(world: &mut World) {
    world.resource_mut::<Schedules>().configure_sets(
        Input,
        (
            InputSlot::BeforeChoiceDrain
                .after(dispatch_pointer_events)
                .before(drain_choice_selections)
                .before(clear_box_hover_on_leave)
                .before(clear_balloon_hover_on_leave),
            InputSlot::AfterBalloonLeave
                .after(InputSlot::BeforeChoiceDrain)
                .after(drain_choice_selections)
                .after(clear_box_hover_on_leave)
                .after(clear_balloon_hover_on_leave),
        ),
    );
}

#[cfg(test)]
#[path = "input_slot_tests.rs"]
mod tests;

use super::*;
use bevy_ecs::prelude::World;
use wintf::ecs::window::{break_key_run, key_run};

fn hold_key() -> HoldKey {
    HoldKey {
        window: World::new().spawn_empty().id(),
        vk: 65,
        run: key_run(),
    }
}

fn step_with(count: u32, reply: ReplyState) -> RepeatStep {
    let key = hold_key();
    repeat_step(Some((key, count)), key, || reply)
}

#[test]
fn repeat_without_hold_is_ignored_without_reading_reply() {
    let step = repeat_step(None, hold_key(), || panic!("reply must not be read"));
    assert_eq!(step, RepeatStep::Ignore);
}

#[test]
fn repeat_of_another_hold_is_ignored_without_reading_reply() {
    let mut world = World::new();
    let held = HoldKey {
        window: world.spawn_empty().id(),
        vk: 65,
        run: key_run(),
    };
    break_key_run();
    let others = [
        HoldKey {
            window: world.spawn_empty().id(),
            ..held
        },
        HoldKey { vk: 66, ..held },
        HoldKey {
            run: key_run(),
            ..held
        },
    ];
    for now in others {
        assert_ne!(now, held);
        let step = repeat_step(Some((held, 3)), now, || {
            panic!("reply must not be read: {now:?}")
        });
        assert_eq!(step, RepeatStep::Ignore, "{now:?}");
    }
}

#[test]
fn repeat_while_waiting_is_ignored() {
    assert_eq!(step_with(1, ReplyState::Waiting), RepeatStep::Ignore);
}

#[test]
fn repeat_after_reply_is_sent_with_next_count() {
    assert_eq!(step_with(1, ReplyState::Accepted), RepeatStep::Send(2));
    assert_eq!(step_with(7, ReplyState::Accepted), RepeatStep::Send(8));
}

#[test]
fn count_saturates() {
    assert_eq!(
        step_with(u32::MAX, ReplyState::Accepted),
        RepeatStep::Send(u32::MAX)
    );
}

#[test]
fn repeat_after_refusal_ends_hold() {
    assert_eq!(
        step_with(1, ReplyState::Refused),
        RepeatStep::End { gone: false }
    );
}

#[test]
fn repeat_after_reply_sender_dropped_ends_hold_as_gone() {
    assert_eq!(
        step_with(1, ReplyState::Gone),
        RepeatStep::End { gone: true }
    );
}

#[test]
fn reply_state_maps_every_result() {
    let cases = [
        (Ok(None), ReplyState::Waiting),
        (Ok(Some(RaiseOutcome::Script)), ReplyState::Accepted),
        (Ok(Some(RaiseOutcome::NoReply)), ReplyState::Accepted),
        (Ok(Some(RaiseOutcome::NotSteady)), ReplyState::Refused),
        (Ok(Some(RaiseOutcome::NotAllowed)), ReplyState::Refused),
        (Ok(Some(RaiseOutcome::Failed)), ReplyState::Refused),
        (Err(ReplyError::Dropped), ReplyState::Gone),
        (Err(ReplyError::Timeout), ReplyState::Gone),
    ];
    for (got, want) in cases {
        let label = format!("{got:?}");
        assert_eq!(reply_state(got), want, "{label}");
    }
}

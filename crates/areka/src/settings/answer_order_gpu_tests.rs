//! 書いた値への応えと席の値の順を、本番の `Input`・`Update` の段と本物の表示倍率の相で通すテスト（x64 だけ接続）。

use std::cell::RefCell;
use std::rc::Rc;

use areka_placement::seat::SeatMapForTest as _;
use areka_reactor::{FoundationState, SettingControl};
use areka_runtime::frame::RuntimeWiring;
use areka_runtime::spine::SPIN_WAIT;
use areka_runtime::target_map::shell_target;
use areka_session::ghost_seats_test_support::{first_seat, session_for_test};
use areka_session::ghost_switch_test_support::standard_script;

use super::model::{BALLOON_SYNC, ZOOM};
use super::*;
use crate::mcp::GpuRig;
use crate::menu::reactor_show::FakeFoundation;

type Fake = Rc<RefCell<FakeFoundation>>;

fn shown(description: &SettingsWindowDescription, id: SettingId) -> (SettingValue, EditSerial) {
    let item = description
        .pages
        .iter()
        .flat_map(|page| &page.sections)
        .flat_map(|section| &section.items)
        .find(|item| item.id == id)
        .expect("項目がある");
    let value = match item.control {
        SettingControl::Slider { value, .. } => SettingValue::Slider(value),
        SettingControl::Toggle { on, .. } => SettingValue::Toggle(on),
        _ => panic!("表示倍率か連携のはず"),
    };
    (value, item.acked)
}

/// 窓で値を変え、その番号を受けた最初の記述に載っていた値を返す（届かなければ `None`）。
fn first_answer(
    gpu: &mut GpuRig,
    fake: &Fake,
    item: SettingId,
    value: SettingValue,
    serial: u64,
) -> Option<SettingValue> {
    fake.borrow_mut().refreshed.clear();
    let serial = EditSerial(serial);
    on_notice(
        &mut gpu.rig.world,
        SettingsNotice::Changed {
            item,
            value,
            serial,
        },
    );
    // 値の知らせと答えの両方が届いてから段を回す（順の違いが、この 1 刻みに必ず出る）。
    let (tx, rx) = std::sync::mpsc::channel();
    crate::write_queue::push(
        &mut gpu.rig.world,
        Box::new(move || {
            let _ = tx.send(());
        }),
    )
    .expect("積める");
    rx.recv_timeout(SPIN_WAIT).expect("書き終わる");
    let answer = || {
        fake.borrow()
            .refreshed
            .iter()
            .map(|description| shown(description, item))
            .find(|(_, acked)| *acked == serial)
            .map(|(value, _)| value)
    };
    gpu.frames_until(0, |_| answer().is_some());
    answer()
}

#[test]
fn an_answer_reaches_the_window_together_with_the_value_it_answers() {
    let mut gpu = GpuRig::with_script(
        || {
            ["OnShellScaling", "OnBalloonScaling"]
                .repeat(8)
                .into_iter()
                .fold(standard_script(r"\0\s[1101]\e"), |script, id| {
                    script.get(id, Ok(None))
                })
        },
        96,
    );
    let attached = gpu.frames_until(100, |world| {
        world
            .first_seat_map::<RuntimeWiring>()
            .and_then(|wiring| wiring.presenter().last_shown(shell_target(0)))
            .is_some()
    });
    let (_, fake) = super::tests::fake_world(FoundationState::Usable);
    gpu.rig.world.insert_non_send(Rc::clone(&fake));
    let seat = first_seat(&gpu.rig.world).expect("A の席");
    open_from_menu(&mut gpu.rig.world, seat);
    on_notice(&mut gpu.rig.world, SettingsNotice::Opened);

    let (slider, toggle) = (SettingValue::Slider, SettingValue::Toggle);
    let taken = [
        first_answer(&mut gpu, &fake, ZOOM, slider(150), 1),
        first_answer(&mut gpu, &fake, BALLOON_SYNC, toggle(false), 2),
        first_answer(&mut gpu, &fake, ZOOM, slider(151), 3),
    ];
    session_for_test(&gpu.rig.world)
        .and_then(|session| session.runtime())
        .expect("置き場に実行系がある")
        .sylphya_publisher()
        .close();
    let refused = [
        first_answer(&mut gpu, &fake, ZOOM, slider(200), 4),
        first_answer(&mut gpu, &fake, BALLOON_SYNC, toggle(true), 5),
    ];
    let down = gpu.shutdown();

    assert_eq!(
        (attached, taken, refused, down),
        (
            true,
            [Some(slider(150)), Some(toggle(false)), Some(slider(151))],
            [Some(slider(151)), Some(toggle(false))],
            true
        ),
        "（装着・書けた値への応え・書けなかった値への応え・降ろせた）"
    );
}

//! 変わった最上位のシェルを使っている席の記録の決定論テスト。
//!
//! 確かめること: 同じフォルダ名の最上位のシェルを使う席だけが 1 件ずつ記録され、書ける根の写しが
//! 変わったときも元を使う席に出ること・除いた席、ゴーストの中とエイリアスの同じ名前のシェルを使う席、
//! 最上位でないフォルダの変化では出ないこと。

use areka_session::ghost_session::ghost_seats::{
    store_session_for_test, take_seat_session_for_test,
};
use std::path::Path;

use areka_ghost::{Aliases, BasewareRoot, BasewareRoots, ShellAlias};
use areka_interface::boot_context::BootContext;
use areka_placement::seat::{GhostSeatId, seat_ghost_name};
use areka_session::ghost_seat_extra::boot_extra_seat;
use areka_session::ghost_seats_test_support::first_seat;
use areka_session::ghost_session::{GhostSeatOrigin, GhostSeats};
use areka_session::ghost_switch_test_support::{FakeShiori, SwitchRig, standard_script};
use log_capture_kit::capture;
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use super::log_shared_shell_users;
use crate::sample_test_support::switch_rig;
use crate::session_tests::events_named;

fn wear(rig: &mut SwitchRig, seat: GhostSeatId, shell: &Path) {
    let memory = rig.root.dir().join("shell-memory");
    let mut seats = rig.world.non_send_mut::<GhostSeats>();
    let session = seats.get_mut(seat).expect("席のゴースト");
    assert!(session.set_shell_dir(shell.to_path_buf(), memory));
}

/// `dir` が変わったときに記録された席。段と欄もここで確かめる。
fn logged(rig: &SwitchRig, dir: &Path, except: Option<GhostSeatId>) -> Vec<String> {
    let ((), events) = capture(|| log_shared_shell_users(&rig.world, dir, "update", except));
    events_named(&events, "shared_shell_changed")
        .iter()
        .map(|e| {
            assert_eq!(e.level, tracing::Level::INFO);
            assert_eq!(e.field_str("cause"), Some("update"));
            assert_eq!(e.field("dir"), Some(dir.display().to_string().as_str()));
            format!(
                "{} {}",
                e.field("seat").expect("席"),
                e.field_str("ghost").expect("ゴーストの名前")
            )
        })
        .collect()
}

#[test]
fn only_seats_wearing_the_changed_top_shell_are_logged() {
    let ghost = |text: &'static str| FakeShiori::Scripted(Box::new(move || standard_script(text)));
    let mut rig = switch_rig(vec![("A", ghost("\\0A\\e")), ("B", ghost("\\0B\\e"))]);
    rig.world.insert_resource(WintfTaskPool::new());
    rig.boot("A");
    let a = first_seat(&rig.world).expect("A の席");
    let b_dir = rig.root.ghost_dir("B");
    let b = boot_extra_seat(&mut rig.world, &b_dir, GhostSeatOrigin::TestEntry).expect("B の席");
    let [in_a, in_b] = [a, b].map(|s| format!("{s} {}", seat_ghost_name(&rig.world, s)));
    assert!(in_a.ends_with(" A") && in_b.ends_with(" B"));

    let user = TempPath::under_target("shared-shell-users");
    let alias = user.path().join("work").join("dress");
    let set_roots = |rig: &mut SwitchRig, extra: Option<&Path>| {
        let mut roots = vec![
            BasewareRoot::user_root(user.path().to_path_buf(), false),
            rig.root.clone(),
        ];
        roots.extend(extra.map(|dir| BasewareRoot::new(dir.to_path_buf())));
        rig.world.resource_mut::<BootContext>().roots =
            BasewareRoots::new(roots).with_aliases(Aliases {
                shells: vec![ShellAlias {
                    ghost: "B".to_owned(),
                    dir: alias.clone(),
                }],
                ..Aliases::default()
            });
    };
    set_roots(&mut rig, None);
    let original = rig.root.shell_store().join("dress");
    let copy = user.path().join("shell").join("Dress");
    let inner = b_dir.join("shell").join("dress");

    wear(&mut rig, a, &original);
    wear(&mut rig, b, &copy);
    let both = [in_a.clone(), in_b.clone()];
    assert_eq!(logged(&rig, &copy, None), both, "写しが変わった");
    assert_eq!(logged(&rig, &original, None), both);
    assert_eq!(logged(&rig, &copy, Some(a)), [in_b]);

    for other in [&inner, &alias, &rig.root.shell_store().join("hat")] {
        wear(&mut rig, b, other);
        assert_eq!(logged(&rig, &copy, None), both[..1], "{other:?}");
    }

    for not_top in [&inner, &alias] {
        assert!(logged(&rig, not_top, None).is_empty(), "{not_top:?}");
    }
    set_roots(&mut rig, Some(&b_dir));
    assert!(
        logged(&rig, &inner, None).is_empty(),
        "ゴーストのフォルダが根でも、その中のシェルは最上位でない"
    );

    assert!(rig.shutdown());
    let session = take_seat_session_for_test(&mut rig.world, b).expect("B のゴースト");
    store_session_for_test(&mut rig.world, a, session);
    assert!(rig.shutdown());
}

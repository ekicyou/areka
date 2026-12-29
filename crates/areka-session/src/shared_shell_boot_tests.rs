//! 最上位のシェルを、本番の口を通して使うときの決定論テスト。
//!
//! 確かめること: シェルのフォルダを開く命令の探す順が、切り替えの探す順と同じこと・起動のシェルを
//! 記憶した名前と既定の名前で 3 段の順に探し、最上位のシェルで起きても記憶はフォルダ名のままのこと・
//! 最上位のシェルへの切り替えがゴーストの中のシェルと同じ順に進み、読み直しでは同じ最上位のシェルの
//! まま次の起動だけが 3 段の順に探し直すこと。

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use areka_ghost::{BasewareRoot, BasewareRoots};
use areka_interface::reload_in_flight::{ReloadInFlight, ReloadOrigin, ReloadTarget};
use areka_kanade::ChangeOrigin;
use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::resolve_with_shell;
use areka_placement::seat::{GhostSeatId, SeatMapForTest as _};
use log_capture_kit::capture;
use sample_ghost_kit::SampleRoot;
use temp_path_kit::TempPath;
use wintf::ecs::widget::bitmap_source::WintfTaskPool;

use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event, events_named};
use crate::boot_resolve::{decide_boot_shell, read_last_shell};
use crate::ghost_seats_pair_test_support::spawn_seat_windows_for_test;
use crate::ghost_session::boot_shell_tests::{
    add_hidden_shell_from, loaded_shell_dirs, measuring_shell, mounted_shell, on_boot_ref0,
    remember_shell, rig_a,
};
use crate::ghost_session::prepare_ghost_windows;
use crate::ghost_session::shell_balloon_switch_session_lap_test_support::{
    SECOND, UNBOUNDED, calls_a, got, idle, kinds, lap_rig_on, refs_of,
};
use crate::ghost_switch::{GhostSpec, SwitchRequest, SwitchVerdict, request_ghost_switch};
use crate::ghost_switch_test_support::{
    FakeShiori, SwitchRig, boot_context, copy_tree, standard_script,
};
use crate::readme::{
    FakeOs, OpenJob, build_ghost_root, dest_of, open_context, serve, write_descript,
};
use crate::reload::{ReloadRequest, ReloadVerdict, request_reload};
use crate::shell_balloon_switch::SkinSpec;
use areka_interface::boot_context::BootContext;
use areka_interface::switch_in_flight::SwitchInFlight;
use areka_runtime::reload_args::DescriptNotes;
use areka_runtime::shell_balloon_resolve::{
    NotFoundReason, resolve_skin_target, shell_candidates_in,
};
use areka_runtime::skin_switch::SkinSwitchInFlight;

/// `\![open,explorer,shell,名前]` も、最上位でないシェルの `name` → フォルダ名、最上位の `name` →
/// フォルダ名の順に探す。
#[test]
fn the_shell_folder_opens_in_the_same_order_as_switching() {
    let tmp = TempPath::under_target("shared-shell-open");
    let root = build_ghost_root(&tmp, ("g", "G"), &[("master", "通常")], &[]);
    let shared = |folder: &str| tmp.path().join("shell").join(folder);
    for (folder, name) in [("dress", "master"), ("hat", "通常"), ("scarf", "hat")] {
        write_descript(&shared(folder), name);
    }
    let context = open_context(&root);
    let inner = root.ghost_dir("g").join("shell").join("master");
    let candidates = shell_candidates_in(context.baseware.as_ref().unwrap(), &root.ghost_dir("g"));

    for (name, want) in [
        ("master", inner.clone()),
        ("通常", inner),
        ("hat", shared("scarf")),
        ("dress", shared("dress")),
    ] {
        let (tx, rx) = mpsc::channel();
        tx.send(OpenJob {
            destination: dest_of("open", &["explorer", "shell", name]),
            context: context.clone(),
        })
        .unwrap();
        drop(tx);
        let mut os = FakeOs::default();
        serve(rx, &mut os);
        let opened: Vec<_> = os.calls.iter().map(|c| c.file.as_os_str()).collect();
        assert_eq!(opened, [want.as_os_str()], "{name}");

        let switched = resolve_skin_target(
            &candidates,
            &SkinSpec::Name(name.to_owned()),
            None,
            Err(NotFoundReason::LastInstalledNone),
            |_| panic!("乱数は引かない"),
        );
        assert_eq!(switched.map(|c| c.dir), Ok(want), "{name}");
    }
}

fn text(dir: &Path) -> Option<String> {
    Some(dir.to_string_lossy().into_owned())
}

/// `ghost/master/descript.txt` の既定のシェルの名前を `folder` にする。
fn set_default_shell(ghost_dir: &Path, folder: &str) {
    let descript = ghost_dir.join("ghost").join("master").join("descript.txt");
    let mut bytes = std::fs::read(&descript).unwrap();
    bytes.extend_from_slice(
        format!("\r\nseriko.defaultsurfacedirectoryname,{folder}\r\n").as_bytes(),
    );
    std::fs::write(&descript, bytes).unwrap();
}

/// 記憶した名前は、ゴーストの中ならフォルダ名、最上位なら絶対パスになる。どの段にも無ければ警告
/// 1 件で既定のシェルへ進む。
#[test]
fn the_remembered_shell_is_looked_up_inside_the_ghost_then_at_the_top() {
    let tmp = TempPath::under_target("shared-shell-remembered");
    let root = build_ghost_root(&tmp, ("g", "G"), &[("master", "通常"), ("both", "中")], &[]);
    let ghost_dir = root.ghost_dir("g");
    let roots = BasewareRoots::single(tmp.path().to_path_buf());
    let shared = |folder: &str| tmp.path().join("shell").join(folder);
    for folder in ["both", "dress", "master"] {
        write_descript(&shared(folder), folder);
    }

    for (remembered, want, missing) in [
        ("both", Some("both".to_owned()), 0),
        ("dress", text(&shared("dress")), 0),
        ("DRESS", text(&shared("dress")), 0),
        ("gone", None, 1),
    ] {
        remember_shell(&ghost_dir, remembered);
        let (decided, events) = capture(|| decide_boot_shell(Some(&roots), &ghost_dir));
        assert_eq!(decided, want, "{remembered}");
        assert_eq!(
            count_event(&events, "boot_shell_missing"),
            missing,
            "{remembered}"
        );
    }
}

/// 既定の名前も同じ順に探す。記憶が無いときも、記憶したシェルが無くなったときも、ゴーストの中に
/// 無ければ最上位の同じ名前のシェルになる。
#[test]
fn the_default_shell_is_looked_up_at_the_top_when_the_ghost_lacks_it() {
    let tmp = TempPath::under_target("shared-shell-default");
    let root = build_ghost_root(&tmp, ("g", "G"), &[("other", "別")], &[]);
    let ghost_dir = root.ghost_dir("g");
    let roots = BasewareRoots::single(tmp.path().to_path_buf());
    let shared = |folder: &str| tmp.path().join("shell").join(folder);
    write_descript(&shared("master"), "最上位");
    write_descript(&shared("dress"), "ドレス");

    let (decided, events) = capture(|| decide_boot_shell(Some(&roots), &ghost_dir));
    assert_eq!(decided, text(&shared("master")));
    assert_eq!(count_event(&events, "boot_shell_missing"), 0);

    set_default_shell(&ghost_dir, "dress");
    remember_shell(&ghost_dir, "gone");
    let (decided, events) = capture(|| decide_boot_shell(Some(&roots), &ghost_dir));
    assert_eq!(decided, text(&shared("dress")));
    assert_one_event(&events, "boot_shell_missing", tracing::Level::WARN);
}

/// 記憶した名前が 1 段のフォルダ名でなければ、最上位の `shell/` の外にも下の段にも届かない。
#[test]
fn a_remembered_name_never_leaves_the_top_shell_folder() {
    let tmp = TempPath::under_target("shared-shell-escape");
    let root = build_ghost_root(&tmp, ("g", "G"), &[("master", "通常")], &[]);
    let ghost_dir = root.ghost_dir("g");
    let roots = BasewareRoots::single(tmp.path().to_path_buf());
    let store = tmp.path().join("shell");
    let outside = tmp.path().join("outside");
    let dress = store.join("dress");
    for dir in [&outside, &dress, &dress.join("inner"), &store] {
        write_descript(dir, "x");
    }

    let absolute = [&outside, &dress].map(|dir| dir.to_string_lossy().into_owned());
    for bad in [
        "../outside",
        r"..\outside",
        "dress/inner",
        r"dress\inner",
        "./dress",
        ".",
        "..",
        &absolute[0],
        &absolute[1],
    ] {
        remember_shell(&ghost_dir, bad);
        let (decided, events) = capture(|| decide_boot_shell(Some(&roots), &ghost_dir));
        assert_eq!(decided, None, "{bad:?}");
        assert_one_event(&events, "boot_shell_missing", tracing::Level::WARN);
    }
}

/// ゴーストの中の `master` に `descript.txt` が無くても、記憶の無い 1 回目も、その起動が記憶した
/// 名前で引く 2 回目も、最上位の `master` でなくゴーストの中のフォルダをマウントする。
#[test]
fn a_bare_master_folder_keeps_the_top_master_out_on_both_boots() {
    let tmp = TempPath::under_target("shared-shell-bare-master");
    let root = build_ghost_root(&tmp, ("g", "G"), &[], &[]);
    let ghost_dir = root.ghost_dir("g");
    let roots = BasewareRoots::single(tmp.path().to_path_buf());
    let inner = ghost_dir.join("shell").join("master");
    std::fs::create_dir_all(&inner).unwrap();
    write_descript(&tmp.path().join("shell").join("master"), "最上位");

    for boot in 1..=2 {
        let shell = decide_boot_shell(Some(&roots), &ghost_dir);
        let mounted = resolve_with_shell(&ghost_dir, DefaultEncoding::Ansi, shell.as_deref())
            .unwrap()
            .shell
            .dir;
        assert_eq!(mounted, inner, "{boot} 回目");
        remember_shell(&ghost_dir, mounted.file_name().unwrap().to_str().unwrap());
    }
}

/// 最上位のシェルに決まると、本番の順の起動で採寸・資産・マウント・`OnBoot` の Ref0 がそのシェルに
/// そろい、記憶はフォルダ名のまま残って、次の起動も同じシェルに決まる。
#[test]
fn a_ghost_boots_on_a_top_shell_and_remembers_only_its_folder_name() {
    for by_memory in [true, false] {
        let mut rig = rig_a();
        let ghost_dir = rig.root.ghost_dir("A");
        add_hidden_shell_from(
            &ghost_dir.join("shell").join("master"),
            rig.root.dir(),
            "dress",
            "Dress",
        );
        if by_memory {
            remember_shell(&ghost_dir, "dress");
        } else {
            set_default_shell(&ghost_dir, "dress");
        }
        let context = boot_context(&rig.root, "A");
        let roots = context.roots.clone();
        rig.world.insert_resource(context);
        let cfg = rig.cfg("A");

        let ((prepared, measured), events) = capture(|| {
            let prepared = prepare_ghost_windows(&mut rig.world, &cfg).is_ok();
            let measured = measuring_shell(&rig);
            rig.boot("A");
            (prepared, measured)
        });
        let mounted = mounted_shell(&rig);
        let ref0 = on_boot_ref0(&mut rig);
        let shutdown_ok = rig.shutdown();

        let dress = rig.root.dir().join("shell").join("dress");
        assert_eq!(
            (prepared, measured, loaded_shell_dirs(&events), mounted),
            (
                true,
                Some((ghost_dir.clone(), text(&dress))),
                vec![dress.clone()],
                Some(dress.clone()),
            ),
            "記憶から={by_memory}（準備が通った・採寸・資産・マウント）"
        );
        assert_eq!(
            (
                ref0.as_deref(),
                shutdown_ok,
                read_last_shell(&ghost_dir).as_deref(),
                count_event(&events, "boot_shell_missing"),
                decide_boot_shell(Some(&roots), &ghost_dir),
            ),
            (Some("Dress"), true, Some("dress"), 0, text(&dress)),
            "記憶から={by_memory}（Ref0・降ろせた・記憶・警告の件数・次の起動のシェル）"
        );
    }
}

/// 最上位のシェル `second` への切り替えは、ゴーストの中の `second` への切り替えと同じイベントを同じ順に
/// 送り（違うのは Reference の絶対パスだけ）、受けた記録にフォルダと最上位かの欄が載る。
#[test]
fn switching_to_a_top_shell_runs_the_same_events_as_a_shell_inside_the_ghost() {
    let run = |at_top: bool| {
        let sample = SampleRoot::acquire("R_POST_and_KOMAINU").expect("登記済みの検体");
        sample.add_shell_copy("master", SECOND, SECOND).unwrap();
        let shells = sample.folder().join("shell");
        let rig = SwitchRig::new(vec![(
            "A",
            FakeShiori::Scripted(Box::new(|| {
                standard_script("\\0A\\![change,shell,second,--option=raise-event]\\e")
                    .get("OnShellChanging", Ok(Some("\\0着替えます\\e".to_owned())))
                    .get("OnShellChanged", Ok(None))
            })),
        )]);
        let (holder, inside): (PathBuf, &[&str]) = if at_top {
            (rig.root.dir().to_path_buf(), &[])
        } else {
            (rig.root.ghost_dir("A"), &[SECOND])
        };
        let second = holder.join("shell").join(SECOND);
        if at_top {
            copy_tree(&shells.join(SECOND), &second, None);
        }
        let mut lap = lap_rig_on(rig, &shells, inside);
        let steady = lap.rig.wait_steady();
        let (switched, events) = capture(|| {
            lap.frames_until(UNBOUNDED, |rig| got(rig, "OnShellChanged", 1) && idle(rig))
        });
        let mounted = mounted_shell(&lap.rig);
        let calls = calls_a(&lap.rig);
        assert!(lap.rig.shutdown());
        assert_eq!(
            (steady, switched, mounted),
            (true, true, Some(second.clone())),
            "最上位={at_top}"
        );
        assert_eq!(
            read_last_shell(&lap.rig.root.ghost_dir("A")).as_deref(),
            Some(SECOND)
        );
        assert_eq!(
            count_event(&events, "shared_shell_in_use"),
            usize::from(at_top)
        );
        let requested = events_named(&events, "skin_switch_requested");
        assert_eq!(requested.len(), 1);
        assert_eq!(
            (requested[0].field("dir"), requested[0].field("shared")),
            (
                Some(second.display().to_string().as_str()),
                Some(at_top.to_string().as_str())
            )
        );
        let path = std::path::absolute(&second).unwrap().display().to_string();
        let references = ["OnShellChanging", "OnShellChanged"].map(|id| {
            let mut refs = refs_of(&calls, id);
            for value in refs.iter_mut().flatten().filter(|v| **v == path) {
                *value = "<シェルのフォルダ>".to_owned();
            }
            refs
        });
        (kinds(&calls), references)
    };
    assert_eq!(run(true), run(false));
}

/// 最上位の `dress` で動いている A と、その `dress` のフォルダ。
fn running_on_the_top_shell() -> (SwitchRig, PathBuf) {
    let mut rig = SwitchRig::new(vec![(
        "A",
        FakeShiori::Scripted(Box::new(|| {
            standard_script("\\0A\\e")
                .get("OnUpdateComplete", Ok(None))
                .notify("OnDestroy", Ok(()))
        })),
    )]);
    rig.world.insert_resource(WintfTaskPool::with_threads(1));
    let ghost_dir = rig.root.ghost_dir("A");
    let master = ghost_dir.join("shell").join("master");
    add_hidden_shell_from(&master, rig.root.dir(), "dress", "Dress");
    rig.plant_boot_record("A");
    remember_shell(&ghost_dir, "dress");
    rig.world.insert_resource(boot_context(&rig.root, "A"));
    rig.boot("A");
    assert!(rig.wait_steady());
    let dress = rig.root.dir().join("shell").join("dress");
    assert_eq!(mounted_shell(&rig), Some(dress.clone()));
    (rig, dress)
}

fn request(rig: &mut SwitchRig, target: ReloadTarget) {
    let verdict = request_reload(
        &mut rig.world,
        GhostSeatId::FIRST,
        ReloadRequest {
            target,
            origin: ReloadOrigin::Script,
            notes: DescriptNotes::default(),
        },
    );
    assert_eq!(verdict, ReloadVerdict::Accepted);
}

/// 起こし直しの道（`\![reload,ghost]`・`\![reload,shiori]`・`None` は更新の後の読み直し）の後の
/// 実行系のシェル。
fn shell_after_reboot(rig: &mut SwitchRig, target: Option<ReloadTarget>) -> Option<PathBuf> {
    match target {
        Some(target) => request(rig, target),
        None => assert_eq!(
            request_ghost_switch(
                &mut rig.world,
                GhostSeatId::FIRST,
                SwitchRequest {
                    ghost: GhostSpec::Folder("A".to_owned()),
                    raise_event: false,
                    origin: ChangeOrigin::Automatic,
                    boot_event: Some(("OnUpdateComplete", Vec::new())),
                },
            ),
            SwitchVerdict::Accepted
        ),
    }
    let rebooted = rig.pump_talking_until(|rig| {
        rig.exit_requested()
            || (rig.calls("A").len() == 2
                && rig.world.first_seat_map::<SwitchInFlight>().is_none()
                && rig.world.first_seat_map::<ReloadInFlight>().is_none())
    });
    assert!(rebooted && !rig.exit_requested());
    mounted_shell(rig)
}

/// `\![reload,shell]` が切替先に予約したフォルダと、最上位のシェルかの欄。
fn shell_reserved_by_reload(rig: &mut SwitchRig) -> Option<(PathBuf, bool)> {
    spawn_seat_windows_for_test(&mut rig.world, GhostSeatId::FIRST, &[0, 1], "A");
    request(rig, ReloadTarget::Shell);
    rig.world
        .first_seat_map::<SkinSwitchInFlight>()
        .map(|f| (f.target.dir.clone(), f.target.shared))
}

fn reboots() -> [Option<ReloadTarget>; 3] {
    [Some(ReloadTarget::Ghost), Some(ReloadTarget::Shiori), None]
}

/// 最上位のシェルを使っている間に同じ名前のシェルがゴーストの中へ入っても、どの読み直しでも
/// 最上位のシェルのままで、次の起動でゴーストの中のシェルに替わる。
#[test]
fn a_same_named_shell_added_to_the_ghost_waits_for_the_next_boot() {
    let add_inner = |rig: &SwitchRig, dress: &Path| {
        add_hidden_shell_from(dress, &rig.root.ghost_dir("A"), "dress", "Inner");
    };
    let next_boot = |rig: &SwitchRig| {
        let roots = &rig.world.resource::<BootContext>().roots;
        decide_boot_shell(Some(roots), &rig.root.ghost_dir("A"))
    };
    for target in reboots() {
        let (mut rig, dress) = running_on_the_top_shell();
        add_inner(&rig, &dress);
        let after = shell_after_reboot(&mut rig, target.clone());
        assert!(rig.shutdown());
        assert_eq!(after, Some(dress), "{target:?}");
        assert_eq!(next_boot(&rig).as_deref(), Some("dress"), "{target:?}");
    }

    let (mut rig, dress) = running_on_the_top_shell();
    add_inner(&rig, &dress);
    let reserved = shell_reserved_by_reload(&mut rig);
    assert!(rig.shutdown());
    assert_eq!(reserved, Some((dress, true)));
}

/// 使っている最上位のシェルが先の根（書ける根）へ写された後の読み直しは写しを読む。
/// `\![reload,shiori]` だけは、見えているシェルと食い違わないように今のフォルダのまま。
#[test]
fn a_reload_after_the_copy_to_an_earlier_root_reads_the_copy() {
    let copy_to = |rig: &mut SwitchRig, dress: &Path, user: &Path| {
        let copy = user.join("shell").join("dress");
        copy_tree(dress, &copy, None);
        let roots = [user, rig.root.dir()].map(|dir| BasewareRoot::new(dir.to_path_buf()));
        rig.world.resource_mut::<BootContext>().roots = BasewareRoots::new(roots.to_vec());
        copy
    };
    for target in reboots() {
        let user = TempPath::under_target("shared-shell-reload-copy");
        let (mut rig, dress) = running_on_the_top_shell();
        let copy = copy_to(&mut rig, &dress, user.path());
        let after = shell_after_reboot(&mut rig, target.clone());
        assert!(rig.shutdown());
        let want = if target == Some(ReloadTarget::Shiori) {
            dress
        } else {
            copy
        };
        assert_eq!(after, Some(want), "{target:?}");
    }

    let user = TempPath::under_target("shared-shell-reload-copy");
    let (mut rig, dress) = running_on_the_top_shell();
    let copy = copy_to(&mut rig, &dress, user.path());
    let reserved = shell_reserved_by_reload(&mut rig);
    assert!(rig.shutdown());
    assert_eq!(reserved, Some((copy, true)));
}

/// 使っていた最上位のシェルのフォルダが無くなった後の読み直しは、警告を残して既定のシェルで起きる。
#[test]
fn a_ghost_reload_without_the_running_shell_boots_on_the_default_shell() {
    let (mut rig, dress) = running_on_the_top_shell();
    std::fs::remove_dir_all(&dress).unwrap();
    let (after, events) = capture(|| shell_after_reboot(&mut rig, Some(ReloadTarget::Ghost)));
    assert!(rig.shutdown());
    assert_eq!(
        after,
        Some(rig.root.ghost_dir("A").join("shell").join("master"))
    );
    for event in ["running_shell_missing", "boot_shell_missing"] {
        assert_one_event(&events, event, tracing::Level::WARN);
    }
}

//! 最上位のシェルを、本番の口を通して使うときの決定論テスト。
//!
//! 確かめること: シェルのフォルダを開く命令の探す順が、切り替えの探す順と同じこと・起動のシェルを
//! 記憶した名前と既定の名前で 3 段の順に探し、最上位のシェルで起きても記憶はフォルダ名のままのこと。

use std::path::Path;
use std::sync::mpsc;

use areka_ghost::BasewareRoots;
use areka_parsers::charset::DefaultEncoding;
use areka_parsers::package::resolve_with_shell;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use crate::boot_resolve::boot_resolve_tests::{assert_one_event, count_event};
use crate::boot_resolve::{decide_boot_shell, read_last_shell};
use crate::ghost_session::boot_shell_tests::{
    add_hidden_shell_from, loaded_shell_dirs, measuring_shell, mounted_shell, on_boot_ref0,
    remember_shell, rig_a,
};
use crate::ghost_session::prepare_ghost_windows;
use crate::ghost_switch_test_support::boot_context;
use crate::readme::{
    FakeOs, OpenJob, build_ghost_root, dest_of, open_context, serve, write_descript,
};
use crate::shell_balloon_switch::SkinSpec;
use areka_runtime::shell_balloon_resolve::{
    NotFoundReason, resolve_skin_target, shell_candidates_in,
};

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

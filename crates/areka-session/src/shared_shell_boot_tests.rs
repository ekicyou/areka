//! 最上位のシェルを、本番の口を通して使うときの決定論テスト。
//!
//! 確かめること: シェルのフォルダを開く命令の探す順が、切り替えの探す順と同じこと。

use std::sync::mpsc;

use temp_path_kit::TempPath;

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

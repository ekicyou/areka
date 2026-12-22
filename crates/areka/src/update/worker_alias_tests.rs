//! 背景スレッドの口のエイリアス由来の対象の兄弟テスト（写さずに今のフォルダのまま）。

use super::*;

/// エイリアス由来のバルーンは、更新先が在っても写さずに今のフォルダのまま（断るので書かない）。
/// 印の無いバルーンは同じ一回で今どおり写しへ替わる。
#[test]
fn alias_balloon_target_is_not_copied_while_others_are() {
    let (_tmp, user, exe) = bundled_balloon("update-worker-balloon-alias");
    let (kanade, _rx) = mpsc::channel();
    let (mut ports, _asks) = ports(kanade, Arc::default(), counting_fetch().0);
    ports.roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ]);
    ports.exe_dir = Some(exe.clone());
    let bundled = exe.join("balloon").join("b1");
    let target = |alias| TargetSpec {
        kind: TargetKind::Balloon,
        dir: bundled.clone(),
        name: "B".to_owned(),
        descript_homeurl: Some(HOMEURL.to_owned()),
        alias,
    };
    let mut targets = [target(true), target(false)];
    for target in &mut targets {
        ports.prepare_target(target);
    }
    assert_eq!(targets[0].dir, bundled, "エイリアスは写さない");
    assert_eq!(
        targets[1].dir,
        user.join("balloon").join("b1"),
        "印の無いものは写す"
    );
}

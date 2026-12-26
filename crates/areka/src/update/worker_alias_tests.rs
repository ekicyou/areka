//! 背景スレッドの口の断る対象（エイリアス由来・パッケージの入れ先）の兄弟テスト。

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
        in_install_folder: false,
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

/// 木の下の物を、相対のパスとファイルの中身で並べる。
fn tree(dir: &Path) -> Vec<(PathBuf, Option<Vec<u8>>)> {
    let mut found = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        for entry in std::fs::read_dir(&next).expect("読める") {
            let path = entry.expect("項目").path();
            let body = (!path.is_dir()).then(|| std::fs::read(&path).expect("中身"));
            if body.is_none() {
                todo.push(path.clone());
            }
            let relative = path.strip_prefix(dir).expect("下").to_path_buf();
            found.push((relative, body));
        }
    }
    found.sort();
    found
}

fn target_of(kind: TargetKind, dir: PathBuf, name: &str, alias: bool) -> TargetSpec {
    TargetSpec {
        kind,
        dir,
        name: name.to_owned(),
        descript_homeurl: Some(HOMEURL.to_owned()),
        alias,
        in_install_folder: false,
    }
}

/// kanade の代わりに全部へ「返事なし」で答え、イベントの名前と Reference を返す。
fn answer_all(rx: Receiver<KanadeMsg>) -> thread::JoinHandle<Vec<(String, Vec<String>)>> {
    thread::spawn(move || {
        let mut raised = Vec::new();
        while let Ok(message) = rx.recv() {
            match message {
                KanadeMsg::ResourceQuery { ids, reply } => {
                    let none = ids.into_iter().map(|id| (id, ResourceOutcome::NoContent));
                    let _ = reply.send(none.collect());
                }
                KanadeMsg::RaiseEvent {
                    id,
                    references,
                    reply,
                    ..
                } => {
                    raised.push((id, references));
                    if let Some(reply) = reply {
                        let _ = reply.send(RaiseOutcome::NoReply);
                    }
                }
                _ => panic!("照会とイベントだけ"),
            }
        }
        raised
    })
}

/// 写せずに入れ先の元を書くことになる対象は、エイリアスと同じ `readonly` の失敗で断る。取得口を
/// 作らず、入れ先の木は変わらず、記録の理由でエイリアスと区別できる。
#[test]
fn targets_left_in_the_install_folder_are_refused_like_aliases() {
    let (_tmp, user, exe) = bundled_balloon("update-worker-install-refused");
    let ghost = exe.join("ghost").join("g1");
    write_descript(&ghost.join("ghost").join("master"), "name,G");
    let shell = exe.join("shell").join("s1");
    write_descript(&shell, "name,S");
    // 写し先の置き場がファイルなので、写せない。
    for store in ["balloon", "shell"] {
        std::fs::write(user.join(store), "x").expect("塞ぐ");
    }
    let before = tree(&exe);
    let (kanade, rx) = mpsc::channel();
    let answering = answer_all(rx);
    let (new_fetch, made) = counting_fetch();
    let (mut ports, _asks) = ports(kanade, Arc::default(), new_fetch);
    ports.roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ]);
    ports.exe_dir = Some(exe.clone());
    ports.install_side = InstallSide::Sealed { dir: exe.clone() };
    let balloon = exe.join("balloon").join("b1");
    let mut order = empty_order(UpdateReason::Script);
    order.targets = vec![
        target_of(TargetKind::Ghost, ghost, "G", false),
        target_of(TargetKind::Shell, shell, "S", false),
        target_of(TargetKind::Balloon, balloon.clone(), "B", false),
        target_of(TargetKind::Balloon, balloon, "B", true),
    ];

    let (end, events) = capture(|| run_order(&order, &ports));
    drop(ports);
    let raised = join_thread_bounded("kanade の代わりの終わり", None, answering)
        .expect("答える側が赤を出さない");

    assert_eq!(made.load(Ordering::SeqCst), 0, "通信しない");
    assert_eq!(tree(&exe), before, "入れ先は変わらない");
    let refused = crate::update::refs::TargetEnd::Failed {
        word: "readonly".to_owned(),
        file: None,
    };
    assert_eq!(end.ends, vec![refused; 4]);
    let balloons: Vec<_> = raised
        .iter()
        .filter(|(_, references)| references.get(3).is_some_and(|r| r == "balloon"))
        .collect();
    assert_eq!(balloons.len(), 4, "{raised:?}");
    assert_eq!(balloons[..2], balloons[2..], "知らせはエイリアスと同じ");

    let reasons: Vec<_> = events_named(&events, "update_target_refused_alias")
        .iter()
        .map(|e| e.field_str("reason").expect("理由").to_owned())
        .collect();
    assert_eq!(
        reasons,
        [
            "install_folder",
            "install_folder",
            "install_folder",
            "alias"
        ]
    );
    assert_eq!(events_named(&events, "install_folder_refused").len(), 3);
}

/// 写せた対象は写しへ替わって断らない。守らない起動では、写せなくても今どおり元のまま。
#[test]
fn copied_or_unguarded_targets_are_not_refused() {
    let (_tmp, user, exe) = bundled_balloon("update-worker-install-allowed");
    let bundled = exe.join("balloon").join("b1");
    let (kanade, _rx) = mpsc::channel();
    let (mut ports, _asks) = ports(kanade, Arc::default(), counting_fetch().0);
    ports.roots = BasewareRoots::new(vec![
        BasewareRoot::user_root(user.clone(), false),
        BasewareRoot::new(exe.clone()),
    ]);
    ports.exe_dir = Some(exe.clone());
    let prepared = |ports: &KanadePorts| {
        let mut target = target_of(TargetKind::Balloon, bundled.clone(), "B", false);
        ports.prepare_target(&mut target);
        (target.dir, target.in_install_folder)
    };

    ports.install_side = InstallSide::Sealed { dir: exe.clone() };
    assert_eq!(prepared(&ports), (user.join("balloon").join("b1"), false));

    std::fs::remove_dir_all(user.join("balloon")).expect("写しを消す");
    std::fs::write(user.join("balloon"), "x").expect("塞ぐ");
    ports.install_side = InstallSide::Open;
    assert_eq!(prepared(&ports), (bundled.clone(), false));
}

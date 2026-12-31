//! 相手を探す口を受ける入口 [`load_shell_target_from`] の決定論テスト。

use std::cell::Cell;

use areka_parsers::shell::LenderName;
use log_capture_kit::capture;
use temp_path_kit::TempPath;

use super::quiet_tests::fingerprint;
use super::test_support::{describe, write_records_fixture};
use super::*;
use crate::shell_locator::{
    LentTier, LocateMiss, LocatedShell, NoLocator, ShellHome, ShellLocator,
};

/// どの名前にも同じフォルダを答え、尋ねられた回数を数える口。
pub(super) struct FixedLocator {
    pub(super) dir: PathBuf,
    pub(super) asked: Cell<usize>,
}

impl ShellLocator for FixedLocator {
    fn own_home(&self, ghost_dir: &Path, shell_dir: &Path) -> (String, ShellHome) {
        self.asked.set(self.asked.get() + 1);
        NoLocator.own_home(ghost_dir, shell_dir)
    }

    fn locate(&self, home: &ShellHome, _: &LenderName) -> Result<LocatedShell, LocateMiss> {
        self.asked.set(self.asked.get() + 1);
        Ok(LocatedShell {
            dir: self.dir.clone(),
            key: "fixed".to_owned(),
            tier: LentTier::Home,
            home: home.clone(),
        })
    }
}

#[test]
fn a_shell_that_borrows_nothing_loads_the_same_and_never_asks_a_substituted_locator() {
    let tmp = TempPath::under_target("shell-target-source");
    let dir = tmp.path();
    let decoder = write_records_fixture(dir);
    let ghost_dir = dir.join("ghost");
    let locator = FixedLocator {
        dir: dir.join("lender"),
        asked: Cell::new(0),
    };
    let source = ShellSource {
        dir,
        ghost_dir: &ghost_dir,
        locator: &locator,
    };
    let limits = AnimationLimits::current();
    let read = |load: &dyn Fn() -> Result<ShellTarget, ShellLoadError>| {
        let (target, events) = capture(load);
        let lines: Vec<String> = events
            .iter()
            .map(|e| format!("{} {} {}", e.level, e.target, describe(e)))
            .collect();
        (fingerprint(&target.expect("読める")), lines)
    };

    let shown = read(&|| load_shell_target_from(&source, &decoder, LoadMode::Display(limits)));
    let measured = read(&|| load_shell_target_from(&source, &decoder, LoadMode::Measure));

    assert_eq!(shown, read(&|| load_shell_target(dir, &decoder)));
    assert_eq!(measured, read(&|| load_shell_target_quiet(dir, &decoder)));
    assert_ne!(shown.1, measured.1, "表示の読みだけが記録を出す");
    assert_eq!(locator.asked.get(), 0);
}

#[test]
fn the_source_hands_over_the_locator_it_was_given() {
    let dir = Path::new("shell");
    let home = ShellHome::Ghost(PathBuf::from("ghost"));
    let name = LenderName::new("dress").unwrap();
    let locate = |locator: &dyn ShellLocator| {
        let source = ShellSource {
            dir,
            ghost_dir: Path::new("ghost"),
            locator,
        };
        let (_, own) = source.locator.own_home(source.ghost_dir, source.dir);
        assert_eq!(own, home);
        source.locator.locate(&own, &name)
    };

    let fixed = FixedLocator {
        dir: PathBuf::from("lender"),
        asked: Cell::new(0),
    };
    assert_eq!(locate(&fixed).unwrap().dir, Path::new("lender"));
    assert_eq!(
        locate(&NoLocator),
        Err(LocateMiss {
            searched: Vec::new(),
            reason: "no_locator",
        })
    );
}

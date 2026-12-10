//! 起動の既定位置の先読みの行動（[`Action::BootDefaultPositions`]）の並びのテスト。
//!
//! username の答えの直後で、根か `OnBoot` の要求より前に入ることを通常・読み直しの両方で固定する。

use super::test_support::{cfg, drive_to_prefetch, reply};
use super::*;
use crate::change::{BootOrigin, ReloadScope};

fn position(actions: &[Action], pred: impl Fn(&Action) -> bool) -> usize {
    actions.iter().position(pred).expect("行動が並ぶはず")
}

#[test]
fn default_positions_come_between_username_answer_and_root_request() {
    for (first_boot, origin) in [(true, BootOrigin::Plain), (false, BootOrigin::Plain)] {
        let c = cfg(first_boot, origin);
        let (_, actions) = reply(drive_to_prefetch(&c), ShioriOutcome::NoContent, &c);
        assert_eq!(actions.len(), 3, "first_boot={first_boot}");
        assert!(matches!(
            actions[0],
            Action::ResourceOutcome { id: "username", .. }
        ));
        assert!(matches!(actions[1], Action::BootDefaultPositions));
        assert!(matches!(actions[2], Action::ShioriRequest(_)));
    }
}

#[test]
fn default_positions_come_before_baseware_version_on_reload() {
    for scope in [ReloadScope::Ghost, ReloadScope::Shiori] {
        let c = cfg(false, BootOrigin::Reloaded { scope });
        let (_, actions) = reply(drive_to_prefetch(&c), ShioriOutcome::NoContent, &c);
        assert_eq!(actions.len(), 3, "scope={scope:?}");
        let ask = position(&actions, |a| matches!(a, Action::BootDefaultPositions));
        let request = position(&actions, |a| matches!(a, Action::ShioriRequest(_)));
        assert_eq!((ask, request), (1, 2));
    }
}

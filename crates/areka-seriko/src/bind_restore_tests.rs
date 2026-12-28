//! 読み直しをまたぐ着せ替えの檻: 差を持ち主と名前へ直し、組み直した表の同じ持ち主だけへ当てること。
//!
//! 席 0 は自前、席 1・2 は借り口「相手1」「相手2」（面 100・200）。着せ替えの番号 d の鍵は席 n で 1000n + d。

use dola::cue::ActorKey;

use super::super::tests::groups_of;
use super::super::{BindResolver, DefaultBinds, apply_bind_directive, parse_bind_directive};
use super::{DressCarry, restore_dress};
use crate::state::{DressNote, ScopeStates};
use crate::test_support::{capture_logs, count, lenders_of};

/// 帽子の x（10）・y（11・初めから着る）・z（12）。`option` は `bindoption` の字。
fn hats(option: &str) -> String {
    let option = match option {
        "" => String::new(),
        _ => format!("sakura.bindoption0.group,帽子,{option}\r\n"),
    };
    format!(
        "charset,UTF-8\r\nsakura.bindgroup10.name,帽子,x\r\nsakura.bindgroup11.name,帽子,y\r\n\
         sakura.bindgroup11.default,1\r\nsakura.bindgroup12.name,帽子,z\r\n{option}"
    )
}

struct Shell {
    states: ScopeStates,
    defaults: DefaultBinds,
    resolver: BindResolver,
}

fn scope() -> ActorKey {
    ActorKey::from("0")
}

/// `seats` の先頭が自前、残りが借り口の着せ替えの本文。
fn shell(seats: &[String]) -> Shell {
    let own = groups_of(&seats[0]);
    let lent = (seats[1..].iter())
        .map(|text| (groups_of(text).remove(&0).expect("表"), false))
        .collect();
    // 借り口の無い並びは合成でないシェルにする。
    let lenders = match seats.len() {
        1 => Default::default(),
        _ => lenders_of(lent),
    };
    let defaults = DefaultBinds::with_lenders(&own, lenders.clone());
    Shell {
        states: ScopeStates::new(defaults.clone()),
        defaults,
        resolver: BindResolver::with_lenders(&own, lenders),
    }
}

impl Shell {
    fn bind(&mut self, part: &str, on: &str) {
        let directive = parse_bind_directive(&["帽子", part, on]);
        apply_bind_directive(&mut self.states, &self.resolver, &scope(), &directive);
    }

    fn worn(&self) -> &[u32] {
        self.states.worn_binds(&scope()).ids()
    }

    fn carried(&self) -> (Vec<DressCarry>, Vec<DressNote>) {
        let worn = self.states.worn_binds(&scope());
        (
            self.resolver.dress_diff(&self.defaults, &scope(), worn),
            self.states.worn_copy().notes(&scope()),
        )
    }

    fn restore(&mut self, (carried, notes): (Vec<DressCarry>, Vec<DressNote>)) {
        restore_dress(&mut self.states, &self.resolver, &scope(), &carried, notes);
    }
}

/// カテゴリの設定の違う席ごとに残った分が、集合も控えもそのまま戻る。
#[test]
fn each_owner_gets_back_exactly_what_it_wore() {
    let seats = [hats("mustselect"), hats("multiple"), hats("")];
    let mut old = shell(&seats);
    for (part, on) in [("x", "1"), ("z", "1"), ("y", "0")] {
        old.bind(part, on);
    }
    assert_eq!(old.worn(), [12, 1010, 1012, 2012], "前提");
    let mut new = shell(&seats);
    new.restore(old.carried());
    assert_eq!(new.worn(), old.worn());
    assert_eq!(new.carried(), old.carried());
    assert_eq!(new.carried().1.len(), 3);
}

/// 組み直した表で排他になったカテゴリでは、着ける分がその席の増えた既定を外す。同じ名前を持つほかの席は変えない。
#[test]
fn a_restored_part_replaces_only_in_its_own_table() {
    let mut old = shell(&[hats("multiple"), hats("multiple"), hats("multiple")]);
    old.bind("z", "1");
    let (mut carried, notes) = old.carried();
    assert_eq!(carried.len(), 3, "前提: {carried:?}");
    carried.retain(|c| c.lender.as_ref().is_some_and(|key| key.lender.0 == "相手2"));
    let mut new = shell(&[hats(""), hats(""), hats("")]);
    new.restore((carried, notes));
    assert_eq!(new.worn(), [11, 1011, 2012]);
}

/// 脱いだ既定のカテゴリが mustselect になっていたら外さず、`warn!` を 1 行残す。
#[test]
fn an_undressed_default_stays_where_the_category_became_mustselect() {
    let mut old = shell(&[hats(""), hats("")]);
    old.bind("y", "0");
    assert_eq!(old.worn(), [], "前提");
    let mut new = shell(&[hats(""), hats("mustselect")]);
    let logs = capture_logs(|| {
        new.restore(old.carried());
    });
    assert_eq!(new.worn(), [1011]);
    assert_eq!(count(&logs, "mustselect になったので外さない"), 1);
    assert_eq!(count(&logs, "WARN"), 1, "{logs:#?}");
    assert_eq!(count(&logs, "ERROR"), 0, "{logs:#?}");
}

/// どの表にも無くなった名前の控えは捨て、借り口の無いシェルは控えを 1 つも持たない。
#[test]
fn notes_without_a_name_are_forgotten() {
    let mut old = shell(&[hats(""), hats("")]);
    old.bind("z", "1");
    let parts = |shell: &Shell| -> Vec<String> {
        let notes = shell.carried().1.into_iter();
        notes.map(|note| note.part).collect()
    };
    assert_eq!(parts(&old), ["x", "y", "z"], "前提");

    let renamed = hats("").replace("帽子,x", "帽子,w");
    let mut new = shell(&[renamed.clone(), renamed]);
    new.restore(old.carried());
    assert_eq!(parts(&new), ["y", "z"]);

    let mut plain = shell(&[hats("")]);
    plain.restore(old.carried());
    assert_eq!((parts(&plain).len(), plain.worn()), (0, &[12][..]));
}

/// 組を変えない操作の控えも写しに出る。
#[test]
fn a_note_that_changes_no_dress_is_published() {
    let mut old = shell(&[hats(""), hats("")]);
    old.bind("y", "1");
    let (carried, notes) = old.carried();
    assert_eq!((carried.len(), notes.len()), (0, 3));
}

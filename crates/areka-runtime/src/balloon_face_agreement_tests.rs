//! seriko が出す面とプロパティの表の `num` が、同じ入力で一致することの決定論テスト。

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use areka_actor::ActorHandle;
use areka_seriko::{
    AnimationTable, BindResolver, DefaultBinds, DisplayCommand, MockSurfaceOutput, RebaseKind,
    SerikoLoopConfig, SerikoReplace, SerikoSink, SkinFacts, SurfaceResolver, spawn_seriko,
};
use dola::cue::{ActorKey, CueCommand, CueSink, TalkCue};
use dola::{TimePoint, TimeSpan};

use super::BalloonFaceCueSink;
use super::tests::props;
use crate::balloon_props::{BalloonPropsTable, BalloonQuantity};

const FACES: [&[u32]; 3] = [&[0], &[0, 2], &[0, 2, 4]];

/// 筋書き 1 つ（＝スコープ 1 つ）。
#[derive(Debug)]
struct Scenario {
    /// 最初のバルーンと、切り替えた先のバルーンに在る面。
    balloons: Vec<&'static [u32]>,
    /// 切り替えで区切った `\b` の番号の並び。
    asks: Vec<Vec<i32>>,
}

/// `keys` を `min` 個から `max` 個まで並べた、すべての並び。
fn asks_of(keys: &[i32], min: usize, max: usize) -> Vec<Vec<i32>> {
    let mut all = vec![Vec::new()];
    let mut longest = all.clone();
    for _ in 0..max {
        longest = longest
            .iter()
            .flat_map(|head| {
                keys.iter()
                    .map(move |&key| [head.as_slice(), &[key]].concat())
            })
            .collect();
        all.extend_from_slice(&longest);
    }
    all.retain(|asks| asks.len() >= min);
    all
}

/// 切り替え 2 回の筋書き: 最初のバルーンで `\b` を 0〜2 個、1 回目の切り替えの後に 0〜1 個。
fn two_switches() -> Vec<Scenario> {
    let keys = [2, 4, 9, -1];
    let mut all = Vec::new();
    for first in FACES {
        for second in FACES {
            for third in FACES {
                for before in asks_of(&keys, 0, 2) {
                    for after in asks_of(&keys, 0, 1) {
                        all.push(Scenario {
                            balloons: vec![first, second, third],
                            asks: vec![before.clone(), after],
                        });
                    }
                }
            }
        }
    }
    assert_eq!(all.len(), 2_835);
    all
}

/// 同じ入力を受ける、本物の seriko 1 つとプロパティの表 1 つ。筋書きの番号がスコープの番号になる。
struct Pair {
    scenarios: Vec<Scenario>,
    table: BalloonPropsTable,
    props_sink: BalloonFaceCueSink,
    seriko: SerikoSink,
    handle: ActorHandle,
    records: Arc<Mutex<Vec<DisplayCommand>>>,
}

/// 切り替え 1 回ぶんの、スコープごとの面。
struct Faces {
    /// 切り替えの合図が載せた面。
    rebased: Vec<u32>,
    /// 次の切り替えまでに最後に出した面。
    settled: Vec<u32>,
}

impl Pair {
    fn new(scenarios: Vec<Scenario>) -> Self {
        let table = BalloonPropsTable::default();
        let out = MockSurfaceOutput::new();
        let records = out.records();
        let (seriko, handle) = spawn_seriko(
            SurfaceResolver::new(BTreeMap::new()),
            DefaultBinds::default(),
            BindResolver::empty(),
            SerikoLoopConfig::disabled(),
            out,
        );
        Self {
            scenarios,
            props_sink: BalloonFaceCueSink::new(table.clone()),
            table,
            seriko,
            handle,
            records,
        }
    }

    /// `nth` 番目の `\b` の並びを、同じ合図のまま両方へ流す。
    fn ask(&mut self, nth: usize) {
        for (scope, scenario) in self.scenarios.iter().enumerate() {
            for key in &scenario.asks[nth] {
                let cue = TalkCue::scheduled(
                    TimePoint::ZERO,
                    TimeSpan::ZERO,
                    ActorKey::from(scope.to_string()),
                    CueCommand::BalloonSurface {
                        key: key.to_string(),
                    },
                    TimeSpan::ZERO,
                );
                self.props_sink.emit(cue.clone());
                self.seriko.emit(cue);
            }
        }
    }

    /// 表へ `nth` 番目のバルーンを入れる。
    fn install(&self, nth: usize) {
        for (scope, scenario) in (0..).zip(&self.scenarios) {
            let ids = scenario.balloons[nth];
            let faces = ids.iter().map(|&id| (id, props())).collect();
            self.table.install(scope, faces, ids.len() as u32);
        }
    }

    /// `nth` 番目のバルーンに在る面。
    fn faces(&self, nth: usize) -> impl Iterator<Item = (u32, BTreeSet<u32>)> {
        (0..)
            .zip(&self.scenarios)
            .map(move |(scope, scenario)| (scope, scenario.balloons[nth].iter().copied().collect()))
    }

    fn facts(&self, nth: usize) -> SkinFacts {
        SkinFacts::new(BTreeMap::new(), BTreeMap::new(), self.faces(nth).collect())
    }

    /// 起動の結線が、装着より前に送る面の集まり。
    fn send_boot_faces(&self) {
        self.seriko.send_balloon_faces(
            self.faces(0)
                .map(|(scope, ids)| (ActorKey::from(scope.to_string()), ids))
                .collect(),
        );
    }

    fn set_facts(&self) {
        self.seriko.set_facts(self.facts(0));
    }

    /// seriko へ `nth` 番目のバルーンへの切り替えを頼む。
    fn send_replace(&self, nth: usize) {
        let balloon_tables: BTreeMap<_, _> = (0..self.scenarios.len())
            .map(|scope| (ActorKey::from(scope.to_string()), AnimationTable::empty()))
            .collect();
        let replace = SerikoReplace::Balloon {
            epoch: nth as u64,
            at: TimePoint::ZERO,
            keep: balloon_tables.keys().cloned().collect(),
            balloon_tables,
        };
        assert!(self.seriko.send_replace(replace, self.facts(nth)));
    }

    /// スコープごとの `num` の答え。
    fn nums(&self) -> Vec<u32> {
        (0..self.scenarios.len() as u32)
            .map(|scope| {
                let num = self.table.scope_text(scope, BalloonQuantity::Num);
                num.expect("表に行が在る").parse().expect("面の番号")
            })
            .collect()
    }

    /// seriko を閉じて待ち合わせ、切り替えごとの面を返す。
    fn finish(self) -> (Vec<Scenario>, Vec<Faces>) {
        self.seriko.close().expect("seriko は生きている");
        self.handle.join().expect("Close で終わる");
        let scope_of = |scope: &ActorKey| scope.as_str().parse::<usize>().expect("数のスコープ");
        let mut switches: Vec<Faces> = Vec::new();
        for command in self.records.lock().unwrap().iter() {
            match command {
                DisplayCommand::Rebased { kind, shows, .. } => {
                    assert_eq!(*kind, RebaseKind::Balloon);
                    let by_scope: BTreeMap<_, _> = shows
                        .iter()
                        .map(|show| (scope_of(&show.scope), show.surface_id.expect("面が載る")))
                        .collect();
                    assert_eq!(by_scope.len(), self.scenarios.len(), "全スコープが載る");
                    let rebased: Vec<u32> = by_scope.into_values().collect();
                    switches.push(Faces {
                        settled: rebased.clone(),
                        rebased,
                    });
                }
                DisplayCommand::ShowBalloon {
                    scope, surface_id, ..
                } => {
                    if let Some(last) = switches.last_mut() {
                        last.settled[scope_of(scope)] = *surface_id;
                    }
                }
                DisplayCommand::HideBalloon { .. } => {}
                other => panic!("バルーンの面の指令だけのはず: {other:?}"),
            }
        }
        (self.scenarios, switches)
    }
}

/// `ok` でない筋書きが 1 つでも在れば、筋書きと両方の面を挙げて落ちる。
fn assert_each(
    scenarios: &[Scenario],
    when: &str,
    seriko: &[u32],
    nums: &[u32],
    ok: impl Fn(&Scenario, u32, u32) -> bool,
) {
    let bad: Vec<String> = scenarios
        .iter()
        .zip(seriko.iter().zip(nums))
        .filter(|&(scenario, (&face, &num))| !ok(scenario, face, num))
        .map(|(scenario, (face, num))| format!("{scenario:?}: seriko={face} num={num}"))
        .collect();
    assert!(
        bad.is_empty(),
        "{when}: {} 件が外れた。最初の 5 件:\n{}",
        bad.len(),
        bad[..bad.len().min(5)].join("\n")
    );
}

/// `open` で最初のバルーンと最初の `\b` を流してから 2 回切り替え、切り替えの合図の面と、その後の
/// `\b` まで届いた後の面を `num` と比べる。
fn assert_agreement(open: impl FnOnce(&mut Pair)) {
    let mut pair = Pair::new(two_switches());
    open(&mut pair);

    pair.install(1);
    pair.send_replace(1);
    let first = pair.nums();
    pair.ask(1);
    let asked = pair.nums();
    pair.install(2);
    pair.send_replace(2);
    let second = pair.nums();

    let (scenarios, switches) = pair.finish();
    let [one, two] = switches.as_slice() else {
        panic!("切り替えは 2 回: {}", switches.len());
    };
    for (when, seriko, nums) in [
        ("1 回目の切り替え", &one.rebased, &first),
        ("1 回目の切り替えの後の `\\b`", &one.settled, &asked),
        ("2 回目の切り替え", &two.rebased, &second),
    ] {
        assert_each(&scenarios, when, seriko, nums, |_, face, num| face == num);
    }
}

#[test]
fn rebased_face_agrees_with_num_after_every_switch() {
    assert_agreement(|pair| {
        pair.install(0);
        pair.set_facts();
        pair.ask(0);
    });
}

/// 起動の台本は、面の集まりの後・装着の前に流れうる。
#[test]
fn asks_between_boot_faces_and_attach_agree() {
    assert_agreement(|pair| {
        pair.install(0);
        pair.send_boot_faces();
        pair.ask(0);
        pair.set_facts();
        pair.install(0);
    });
}

/// 後から足すスコープは、窓ができて面の集まりが届く前に `\b` を受けうる。
#[test]
fn asks_before_an_added_scope_has_its_window_agree() {
    assert_agreement(|pair| {
        pair.ask(0);
        pair.install(0);
        pair.set_facts();
    });
}

/// 切り替えの途中の `\b` の後も一致する並びか: 最後に片方だけに在る面を頼んだ後で、両方に在る面を
/// 頼み直していない物は、seriko が新しいバルーンで、表が前のバルーンで判定するので揃わないことがある。
fn settles_on_a_shared_face(scenario: &Scenario) -> bool {
    let asked = scenario.asks.iter().flatten().filter(|&&key| key >= 0);
    asked.fold(false, |shared, &key| {
        let has = |nth: usize| scenario.balloons[nth].contains(&(key as u32));
        match (has(0), has(1)) {
            (true, true) => true,
            (false, false) => shared,
            _ => false,
        }
    })
}

/// 切り替えを頼んでから表が替わるまでの `\b`: どの並びでも新しいバルーンに在る面が出て、両方に在る面と
/// その後に続くどちらにも無い面だけの並びでは `num` と一致する。
#[test]
fn asks_during_a_switch_show_an_existing_face_and_agree_when_shared() {
    let mut scenarios = Vec::new();
    for old in FACES {
        for new in FACES {
            for before in asks_of(&[2, 4, 9, -1], 0, 2) {
                for during in asks_of(&[2, 4, 9], 1, 2) {
                    scenarios.push(Scenario {
                        balloons: vec![old, new],
                        asks: vec![before.clone(), during],
                    });
                }
            }
        }
    }
    assert_eq!(scenarios.len(), 2_268);
    let shared = scenarios
        .iter()
        .filter(|scenario| settles_on_a_shared_face(scenario))
        .count();
    assert_eq!(shared, 650);

    let mut pair = Pair::new(scenarios);
    pair.install(0);
    pair.set_facts();
    pair.ask(0);
    pair.send_replace(1);
    pair.ask(1);
    pair.install(1);
    let nums = pair.nums();

    let (scenarios, switches) = pair.finish();
    let [switch] = switches.as_slice() else {
        panic!("切り替えは 1 回: {}", switches.len());
    };
    let exists = |scenario: &Scenario, face, _| scenario.balloons[1].contains(&face);
    assert_each(&scenarios, "切り替えの合図", &switch.rebased, &nums, exists);
    assert_each(&scenarios, "途中の `\\b`", &switch.settled, &nums, exists);
    assert_each(
        &scenarios,
        "途中の `\\b` の後の一致",
        &switch.settled,
        &nums,
        |scenario, face, num| !settles_on_a_shared_face(scenario) || face == num,
    );
}

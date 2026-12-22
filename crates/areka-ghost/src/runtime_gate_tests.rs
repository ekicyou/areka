//! 門つきで起こした実行系が、開始を持っている間と放した後に送る `OnSecondChange` の形のテスト。
//!
//! 刻みは 1 時間ずつ注入し、Reference0（時間）で「1 刻みに 1 件」を見分ける。待ちは知らせを
//! 期限つきで受ける所だけ。
use super::*;
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use areka_kanade::{KanadeMsg, ShioriBackend};
use areka_sakura::contract::{StartTalk, TalkId};
use areka_shiori_client::{ExitKind, HelperStatus, RequestError, ShutdownError};
use dola::time::testing::at_ms;
use temp_path_kit::TempPath;

use crate::dispatcher::DispatcherMsg;
use crate::runtime::ShioriWiring;
use crate::talk_gate::Admission;
use crate::test_support::{fake_options, shutdown_bounded, write_ghost};

const WAIT: Duration = Duration::from_secs(10);
const HOUR_MS: i64 = 60 * 60 * 1000;

/// `OnSecondChange` の形（GET か NOTIFY か・Reference0・Reference3）。
type SecondChange = (&'static str, String, String);

/// 起動の挨拶にだけ台本を返し、受けた `OnSecondChange` を知らせる偽の SHIORI。
struct GreetingShiori(Sender<SecondChange>);

impl GreetingShiori {
    fn record(&self, method: &'static str, id: &str, references: &[String]) {
        if id == "OnSecondChange" {
            let _ = self
                .0
                .send((method, references[0].clone(), references[3].clone()));
        }
    }
}

impl ShioriBackend for GreetingShiori {
    fn get(
        &mut self,
        id: &str,
        references: &[String],
        _status: Option<&str>,
    ) -> Result<Option<String>, RequestError> {
        self.record("GET", id, references);
        Ok(matches!(id, "OnBoot" | "OnFirstBoot").then(|| r"\0a\e".to_string()))
    }

    fn notify(
        &mut self,
        id: &str,
        references: &[String],
        _status: Option<&str>,
    ) -> Result<(), RequestError> {
        self.record("NOTIFY", id, references);
        Ok(())
    }

    fn unload(&mut self) -> Result<ExitKind, ShutdownError> {
        Ok(ExitKind::Clean)
    }

    fn status(&mut self) -> HelperStatus {
        HelperStatus::Running
    }
}

/// どの開始も持ち、持った開始と終わったトークの番号を知らせる偽の門。
struct HoldingGate {
    held: Sender<TalkId>,
    ended: Sender<TalkId>,
}

impl TalkGate for HoldingGate {
    fn admit(&self, start: &StartTalk) -> Admission {
        let _ = self.held.send(start.talk_id);
        Admission::Hold
    }

    fn ended(&self, talk_id: TalkId) {
        let _ = self.ended.send(talk_id);
    }
}

struct Rig {
    runtime: GhostRuntime,
    seconds: Receiver<SecondChange>,
    ended: Receiver<TalkId>,
    /// 門が持たせた起動の挨拶の番号。
    greeting: TalkId,
    _temp: TempPath,
}

impl Rig {
    /// 門つきで起こし、起動の挨拶の開始が持たれて kanade が定常に入るまで待つ。
    fn boot_held(tag: &str) -> Self {
        let temp = TempPath::new(tag);
        write_ghost(temp.path());
        let (seconds_tx, seconds) = mpsc::channel();
        let (held_tx, held_rx) = mpsc::channel();
        let (ended_tx, ended) = mpsc::channel();
        let (notice_tx, notice_rx) = mpsc::channel();
        let options = GhostBootOptions {
            shiori: ShioriWiring::Custom(Box::new(move || {
                Ok(Box::new(GreetingShiori(seconds_tx)) as Box<dyn ShioriBackend>)
            })),
            ..fake_options(temp.path().to_path_buf())
        };
        let runtime = boot_with_gate(
            options,
            Some(notice_tx),
            BootOrigin::Plain,
            BootShell::default(),
            None,
            None,
            Some(Box::new(HoldingGate {
                held: held_tx,
                ended: ended_tx,
            })),
        )
        .expect("boot should succeed");
        let greeting = held_rx
            .recv_timeout(WAIT)
            .expect("起動の挨拶の開始が門に問われる");
        while !matches!(
            notice_rx.recv_timeout(WAIT).expect("kanade が定常に入る"),
            KanadeNotice::Steady
        ) {}
        Self {
            runtime,
            seconds,
            ended,
            greeting,
            _temp: temp,
        }
    }

    /// `hours` 時の刻みを 1 つずつ送り、届いた `OnSecondChange` を刻みと同じ数だけ受ける。
    fn tick_hours(&self, hours: std::ops::RangeInclusive<i64>) -> Vec<SecondChange> {
        for hour in hours.clone() {
            self.runtime
                .kanade()
                .send(KanadeMsg::Tick {
                    now: at_ms(hour * HOUR_MS),
                })
                .expect("kanade alive");
        }
        hours
            .map(|_| {
                self.seconds
                    .recv_timeout(WAIT)
                    .expect("刻みごとに OnSecondChange が届く")
            })
            .collect()
    }
}

fn expected(
    method: &'static str,
    hours: std::ops::RangeInclusive<i64>,
    reference3: &str,
) -> Vec<SecondChange> {
    hours
        .map(|hour| (method, hour.to_string(), reference3.to_string()))
        .collect()
}

#[test]
fn held_start_turns_second_change_into_notify_with_reference3_zero() {
    let rig = Rig::boot_held("ghost-runtime-gate-held");

    assert_eq!(rig.tick_hours(1..=5), expected("NOTIFY", 1..=5, "0"));
    assert!(rig.ended.try_recv().is_err(), "持った開始は再生されない");

    shutdown_bounded(rig.runtime);
}

#[test]
fn release_and_done_bring_back_get_with_reference3_one() {
    let rig = Rig::boot_held("ghost-runtime-gate-release");
    assert_eq!(rig.tick_hours(1..=1), expected("NOTIFY", 1..=1, "0"));

    let dispatcher = rig.runtime.dispatcher();
    for msg in [
        DispatcherMsg::ReleaseHeld {
            talk_id: rig.greeting,
        },
        // 再生の起点になる刻みと、台本の終わりを越える刻み。
        DispatcherMsg::Tick { now: at_ms(1_000) },
        DispatcherMsg::Tick { now: at_ms(9_000) },
    ] {
        dispatcher.send(msg).expect("dispatcher alive");
    }
    // 門への「終わった」は kanade への完了の後に出るので、次の刻みは必ず完了の後に着く。
    assert_eq!(
        rig.ended.recv_timeout(WAIT).expect("放した開始が終わる"),
        rig.greeting
    );

    assert_eq!(rig.tick_hours(2..=4), expected("GET", 2..=4, "1"));

    shutdown_bounded(rig.runtime);
}

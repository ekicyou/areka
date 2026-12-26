use log_capture_kit::capture;
use tracing::Level;

use super::silent_tests::{attached, back, lines, long, play, request, running, set_device};
use super::*;
use crate::effects::{Effects, Loudness};
use crate::engine::core_test_support::*;
use crate::engine::{EffectChange, ReplySender};
use crate::output::VoiceId;
use crate::output::silent::{DEVICE_INVALIDATED, Op, Operation};
use crate::types::SeekTo;

const GONE: i32 = DEVICE_INVALIDATED.0;
/// `E_FAIL`
const OTHER: i32 = 0x8000_4005_u32 as i32;

fn omitted(effect: EffectKind, code: i32) -> OutputEvent {
    OutputEvent::EffectOmitted {
        effect,
        code,
        kept: false,
    }
}

/// 値を渡せなかった合図。
fn kept(effect: EffectKind, code: i32) -> OutputEvent {
    OutputEvent::EffectOmitted {
        effect,
        code,
        kept: true,
    }
}

/// `INFO` 以上の記録の、重さと文と、加工の種類と HRESULT。
fn told(act: impl FnOnce()) -> Vec<(Level, String, Option<String>, Option<String>)> {
    let ((), logs) = capture(act);
    logs.iter()
        .filter(|log| log.level <= Level::INFO)
        .map(|log| {
            let field = |name| log.field(name).map(str::to_owned);
            let message = log.message().to_owned();
            (log.level, message, field("effect"), field("hresult"))
        })
        .collect()
}

fn omission(effect: &str, code: i32) -> (Level, String, Option<String>, Option<String>) {
    let message = "[mixer] could not apply an audio effect; \
                   continuing without it or with its previous values";
    let hresult = format!("{:?}", HRESULT(code));
    (
        Level::WARN,
        message.into(),
        Some(effect.into()),
        Some(hresult),
    )
}

fn reset(effect: &str) -> (Level, String, Option<String>, Option<String>) {
    let message = "[mixer] an audio effect produced an invalid value and was reset";
    (Level::WARN, message.into(), Some(effect.into()), None)
}

/// 出力 `from` 番の、組み立ての間に届く合図。
fn during_assembly(rig: &Rig, from: u64, event: OutputEvent) {
    let mut outputs = rig.outputs.lock().unwrap();
    outputs.during.push(Msg::Output { from, event });
}

#[test]
fn an_omission_is_logged_once_for_each_kind_and_code() {
    use EffectKind::{Master, Sound};
    let mut rig = Rig::new();
    play(&mut rig, Bus::Effect);
    for (event, expected) in [
        (omitted(Sound, GONE), Some(omission("Sound", GONE))),
        (omitted(Sound, GONE), None),
        (kept(Sound, GONE), None),
        (omitted(Master, GONE), Some(omission("Master", GONE))),
        (kept(Master, OTHER), Some(omission("Master", OTHER))),
        (omitted(Master, OTHER), None),
        (omitted(Sound, GONE), None),
        (kept(Sound, OTHER), Some(omission("Sound", OTHER))),
    ] {
        let logs = told(|| rig.emit(0, event));
        assert_eq!(logs, Vec::from_iter(expected), "{event:?}");
    }
    assert!(!rig.core.silent);
    assert_eq!(attached(&rig), 1);
}

#[test]
fn a_sound_plays_to_its_end_without_its_effects_and_a_new_output_tries_them_again() {
    let effects = Effects {
        preamp: -6.0,
        ..Effects::default()
    };
    let mut request = request(Bus::Effect, false);
    request.effects = effects;
    let mut rig = Rig::new();
    rig.outputs.lock().unwrap().fault = Some(Operation::SoundEffect);
    let logs = told(|| {
        let id = rig.play(request.clone(), Audio::new(&[50; 4]));
        rig.run_until(at(300));
        assert_eq!(rig.notices(), [ended(id, at(200), EndReason::Completed)]);
    });
    assert_eq!(logs, [omission("Sound", GONE)]);
    assert!(!rig.core.silent);

    let id = rig.play(request, long());
    rig.run_until(at(3_000));
    let logs = told(|| rig.lose());
    assert_eq!(logs.len(), 1, "only the loss: {logs:?}");
    assert_eq!(attached(&rig), 2);
    let voice = voice(&rig, id);
    let retried = rig.ops().iter().any(|op| {
        matches!(op, Op::CreateVoice { voice: made, spec } if *made == voice && spec.effects.preamp == -6.0)
    });
    assert!(retried);
    let logs = told(|| rig.run_until(at(4_000)));
    // 今度の出力でも、同じ誤りで省いている。
    assert!(rig.core.sound_effects_omitted);
    assert_eq!(logs, [(back().0, back().1, None, None)]);
    assert_eq!(running(&rig), [voice]);
    assert_eq!(rig.notices(), []);
}

#[test]
fn an_output_without_the_master_effect_plays_to_the_end() {
    let mut rig = Rig::new();
    during_assembly(&rig, 0, omitted(EffectKind::Master, GONE));
    rig.send(Msg::Command(Command::SetLimiter(true)));
    let logs = told(|| {
        let id = rig.play(request(Bus::Effect, false), Audio::new(&[50; 4]));
        rig.run_until(at(300));
        assert_eq!(rig.notices(), [ended(id, at(200), EndReason::Completed)]);
    });
    assert_eq!(logs, [omission("Master", GONE)]);
    assert!(!rig.core.silent);
    assert_eq!(attached(&rig), 1);
}

#[test]
fn an_omission_told_before_the_new_output_is_used_does_not_stop_it() {
    // 前の出力で記録していれば、同じ誤りはもう記録しない。
    for known in [false, true] {
        let mut rig = Rig::new();
        play(&mut rig, Bus::Effect);
        // ブロックが届かない音は、組み立てた出力を据えるのを待たせる。
        let dry = Audio {
            delivered: 2,
            ..long()
        };
        rig.play(request(Bus::Ambient, false), dry);
        rig.run_until(at(130));
        if known {
            rig.emit(0, omitted(EffectKind::Master, GONE));
        }
        set_device(&rig, false);
        rig.lose();
        set_device(&rig, true);
        rig.run_until(at(2_200));
        assert_eq!(attached(&rig), 2);
        assert!(rig.core.silent && rig.core.returning.is_some());
        let logs = told(|| rig.emit(1, omitted(EffectKind::Master, GONE)));
        let expected = (!known).then(|| omission("Master", GONE));
        assert_eq!(logs, Vec::from_iter(expected));
        assert!(rig.core.silent && rig.core.returning.is_some());

        let logs = told(|| rig.run_until(at(3_000)));
        assert_eq!(logs, [(back().0, back().1, None, None)]);
        assert!(!rig.core.silent);
        assert_eq!(attached(&rig), 2);
    }
}

#[test]
fn a_voice_that_keeps_its_effect_does_not_make_the_loudness_unknown() {
    for (event, known) in [
        (kept(EffectKind::Sound, GONE), true),
        (omitted(EffectKind::Sound, GONE), false),
    ] {
        let mut rig = Rig::new();
        let audio = Audio {
            delivered: 1,
            ..long()
        };
        let id = rig.play(request(Bus::Effect, false), audio);
        assert_eq!(rig.set_effect(id, EffectChange::Metered(true)), Ok(()));
        rig.run_until(at(20));
        rig.emit(0, event);
        drop(rig.seek(id, SeekTo::Frame(0)));
        assert_eq!(rig.core.sounds[&id].voice, None);
        let (sender, answer) = std::sync::mpsc::channel();
        let reply = ReplySender(sender);
        rig.send(Msg::Command(Command::Loudness { id, reply }));
        let silence = Loudness {
            value: 0.0,
            time: at(20),
        };
        assert_eq!(answer.try_recv(), Ok(Ok(known.then_some(silence))));
    }
}

#[test]
fn a_reset_is_logged_once_for_each_sound() {
    let mut rig = Rig::new();
    let [first, second] = [(); 2].map(|()| play(&mut rig, Bus::Effect));
    let effect_reset = |voice: VoiceId| OutputEvent::EffectReset { voice: Some(voice) };
    let old = voice(&rig, first);
    let ((), logs) = capture(|| {
        rig.emit(0, effect_reset(old));
        rig.emit(0, effect_reset(old));
    });
    assert_eq!(lines(&logs).len(), 1);
    let line = logs.iter().find(|log| log.level == Level::WARN).unwrap();
    assert_eq!(line.field("sound"), Some(&*first.0.to_string()));
    assert_eq!(line.field("path"), Some("a.wav"));

    let other = voice(&rig, second);
    let logs = told(|| rig.emit(0, effect_reset(other)));
    assert_eq!(logs, [reset("Sound")]);

    // シークや作り直しで voice が替わっても、同じ音は 1 回だけ。
    assert_eq!(rig.seek(first, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    rig.run_until(at(100));
    let new = voice(&rig, first);
    assert_ne!(new, old);
    let logs = told(|| rig.emit(0, effect_reset(new)));
    assert_eq!(logs, []);
    rig.run_until(at(3_000));
    rig.lose();
    assert_eq!(attached(&rig), 2);
    let rebuilt = voice(&rig, first);
    let logs = told(|| rig.emit(1, effect_reset(rebuilt)));
    assert_eq!(logs, []);
}

#[test]
fn a_reset_of_a_voice_that_no_sound_owns_does_nothing() {
    let mut rig = Rig::new();
    let id = play(&mut rig, Bus::Effect);
    let old = voice(&rig, id);
    let event = OutputEvent::EffectReset { voice: Some(old) };
    assert_eq!(rig.seek(id, SeekTo::Frame(6_000)).try_recv(), Ok(Ok(())));
    assert!(rig.core.is_tapering(old));
    assert_eq!(told(|| rig.emit(0, event)), []);
    rig.run_until(at(100));
    assert!(!rig.core.is_tapering(old));
    assert_eq!(told(|| rig.emit(0, event)), []);
    assert_eq!(running(&rig), [voice(&rig, id)]);

    // 前の voice の合図は、この音の 1 回に数えない。
    let event = OutputEvent::EffectReset {
        voice: Some(voice(&rig, id)),
    };
    assert_eq!(told(|| rig.emit(0, event)), [reset("Sound")]);
}

#[test]
fn a_reset_of_the_master_is_logged_once_for_each_output() {
    let mut rig = Rig::new();
    play(&mut rig, Bus::Effect);
    let event = OutputEvent::EffectReset { voice: None };
    for output in 0..2 {
        let logs = told(|| {
            rig.emit(output, event);
            rig.emit(output, event);
        });
        assert_eq!(logs, [reset("Master")], "{output}");
        rig.run_until(rig.now + 3_000 * MS);
        rig.lose();
    }
    assert_eq!(attached(&rig), 3);
}

//! 呼び手の口を、本物のスレッドの上で確かめるテスト。

use std::collections::BTreeSet;
use std::fs::OpenOptions;
use std::os::windows::fs::OpenOptionsExt;
use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use log_capture_kit::capture;
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::effects::{Effects, Reverb, ReverbPreset};
use crate::engine::thread_test_support::{BROKEN, Devices, SHORT, Tones};
use crate::output::silent::Op;
use crate::types::{EndReason, FadeIn, Looping, Position};

/// 待ちの上限。届くはずの物が届かないときだけ使い切る。
const LIMIT: Duration = Duration::from_secs(20);

/// 時計で進む出力と合成の読み手の上で開き、知らせの受け口と一緒に返す。
fn open(devices: &Devices) -> (Mixer, Receiver<Notice>) {
    let (sender, notices) = channel();
    let sink = move |notice| drop(sender.send(notice));
    (start(devices, sink), notices)
}

fn start(devices: &Devices, sink: impl FnMut(Notice) + Send + 'static) -> Mixer {
    let outputs = Box::new(devices.clone());
    Mixer::start(outputs, Box::new(Tones), sink).unwrap()
}

fn request(path: &str) -> PlayRequest {
    PlayRequest::new(path, Bus::Bgm)
}

fn wait_until(what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(started.elapsed() < LIMIT, "never happened: {what}");
        thread::sleep(Duration::from_millis(1));
    }
}

fn answer<T>(reply: &Reply<T>) -> Result<T, Error> {
    let mut taken = None;
    wait_until("the answer", || {
        taken = reply.try_take();
        taken.is_some()
    });
    taken.unwrap()
}

/// 知らせの口が閉じる（エンジンが終わる）までの知らせ。
fn until_the_end(notices: &Receiver<Notice>) -> Vec<Notice> {
    let mut seen = Vec::new();
    loop {
        match notices.recv_timeout(LIMIT) {
            Ok(notice) => seen.push(notice),
            Err(RecvTimeoutError::Disconnected) => return seen,
            Err(RecvTimeoutError::Timeout) => panic!("the engine never ends"),
        }
    }
}

fn ended_id(notice: &Notice) -> SoundId {
    match notice {
        Notice::Ended { id, .. } => *id,
        Notice::Looped { .. } => panic!("nothing loops"),
    }
}

fn stopped(notices: &[Notice]) -> Vec<SoundId> {
    let ids = notices.iter().map(|notice| match notice {
        Notice::Ended {
            id,
            reason: EndReason::Stopped,
            ..
        } => *id,
        other => panic!("{other:?}"),
    });
    ids.collect()
}

fn sounding(mixer: &Mixer, id: SoundId) {
    wait_until("the sound starts", || {
        let sounds = answer(&mixer.status()).unwrap().sounds;
        sounds.iter().any(|sound| sound.id == id && !sound.loading)
    });
}

/// 値を 1 つ取る口の全部と、その値の範囲。
type SetValue = fn(&Mixer, SoundId, f32) -> Result<(), Error>;
const SETTERS: [(SetValue, f32, f32); 21] = [
    (|m, _, v| play_with(m, |r| r.volume = v), 0.0, 100.0),
    (|m, _, v| play_with(m, |r| r.rate = v), 1.0, 400.0),
    (|m, _, v| play_with(m, |r| r.balance = v), -100.0, 100.0),
    (|m, id, v| answer(&m.set_volume(id, v)), 0.0, 100.0),
    (|m, id, v| answer(&m.set_rate(id, v)), 1.0, 400.0),
    (|m, id, v| answer(&m.set_balance(id, v)), -100.0, 100.0),
    (|m, id, v| answer(&m.fade(id, fade_to(v))), 0.0, 100.0),
    (|m, _, v| m.set_bus_volume(Bus::Bgm, v), 0.0, 100.0),
    (|m, _, v| m.set_bus_volume(Bus::Voice, v), 0.0, 100.0),
    (|m, _, v| m.set_master_volume(v), 0.0, 100.0),
    (
        |m, _, depth| {
            m.set_ducking(Ducking {
                depth,
                ..Ducking::default()
            })
        },
        0.0,
        100.0,
    ),
    (|m, _, v| play_effects(m, side(v)), -100.0, 100.0),
    (|m, _, v| play_effects(m, distance(v)), 0.0, f32::MAX),
    (|m, _, v| play_effects(m, bands(v)), -24.0, 24.0),
    (|m, _, v| play_effects(m, preamp(v)), -24.0, 24.0),
    (|m, _, v| play_effects(m, cutoff(v)), 20.0, 20_000.0),
    (|m, id, v| set_effects(m, id, side(v)), -100.0, 100.0),
    (|m, id, v| set_effects(m, id, distance(v)), 0.0, f32::MAX),
    (|m, id, v| set_effects(m, id, bands(v)), -24.0, 24.0),
    (|m, id, v| set_effects(m, id, preamp(v)), -24.0, 24.0),
    (|m, id, v| set_effects(m, id, cutoff(v)), 20.0, 20_000.0),
];

fn side(side: f32) -> Effects {
    let distance = 2.0;
    Effects {
        placement: Some(Placement { side, distance }),
        ..Effects::default()
    }
}

fn distance(distance: f32) -> Effects {
    let side = 10.0;
    Effects {
        placement: Some(Placement { side, distance }),
        ..Effects::default()
    }
}

fn bands(gain: f32) -> Effects {
    Effects {
        equalizer: vec![1.0, 1.0, gain, 1.0, 1.0],
        ..Effects::default()
    }
}

fn preamp(preamp: f32) -> Effects {
    Effects {
        preamp,
        ..Effects::default()
    }
}

fn cutoff(cutoff: f32) -> Effects {
    Effects {
        muffle: Some(Muffle::LowPass { cutoff }),
        ..Effects::default()
    }
}

fn play_effects(mixer: &Mixer, effects: Effects) -> Result<(), Error> {
    play_with(mixer, |request| request.effects = effects)
}

/// 欄ごとの口の全部で、鳴っている音の加工を `effects` に変える。断られたら、そこでやめる。
fn set_effects(mixer: &Mixer, id: SoundId, effects: Effects) -> Result<(), Error> {
    answer(&mixer.set_placement(id, effects.placement))?;
    answer(&mixer.set_equalizer(id, &effects.equalizer))?;
    answer(&mixer.set_preamp(id, effects.preamp))?;
    answer(&mixer.set_muffle(id, effects.muffle))?;
    answer(&mixer.set_metered(id, effects.metered))
}

fn play_with(mixer: &Mixer, change: impl FnOnce(&mut PlayRequest)) -> Result<(), Error> {
    let mut request = request("loop");
    change(&mut request);
    mixer.play(request).map(|_| ())
}

fn fade_to(target: f32) -> Fade {
    Fade {
        target,
        duration: 0,
        at: 0,
        stop_at_end: false,
    }
}

#[test]
fn a_value_that_is_not_a_number_is_refused_and_changes_nothing() {
    let (mixer, notices) = open(&Devices::default());
    let id = mixer.play(request("loop")).unwrap();
    sounding(&mixer, id);
    let before = answer(&mixer.status()).unwrap();
    let ((), logs) = capture(|| {
        for (set, _, _) in SETTERS {
            assert_eq!(set(&mixer, id, f32::NAN), Err(Error::InvalidValue));
        }
    });
    assert_eq!(logs.len(), 0);
    let after = answer(&mixer.status()).unwrap();
    assert_eq!(
        (after.master, after.buses, after.sounds.len()),
        (before.master, before.buses, 1)
    );
    let values = |snapshot: &Snapshot| {
        let sound = &snapshot.sounds[0];
        (
            (sound.volume, sound.rate, sound.balance, sound.fade),
            sound.effects.clone(),
        )
    };
    assert_eq!(values(&after), values(&before));
    drop(mixer);
    assert_eq!(stopped(&until_the_end(&notices)), [id]);
}

#[test]
fn a_value_out_of_range_is_moved_to_the_edge_with_one_warning() {
    let (mixer, _notices) = open(&Devices::default());
    let id = mixer.play(request("loop")).unwrap();
    for (index, (set, low, high)) in SETTERS.into_iter().enumerate() {
        for (value, used) in [
            (low, low),
            (high, high),
            (low - 0.5, low),
            (high + 0.5, high),
            (f32::MIN, low),
            (f32::INFINITY, high),
        ] {
            let ((), logs) = capture(|| set(&mixer, id, value).unwrap());
            let expected = usize::from(value != used);
            assert_eq!(logs.len(), expected, "setter {index}, value {value}");
            for log in &logs {
                assert_eq!(log.level, Level::WARN);
                assert!(log.message().starts_with("[mixer] "));
            }
            let status = answer(&mixer.status()).unwrap();
            let (newest, first) = (&status.sounds[0], status.sounds.last().unwrap());
            let seen = match index {
                0 => newest.volume,
                1 => newest.rate,
                2 => newest.balance,
                3 | 6 => first.volume,
                4 => first.rate,
                5 => first.balance,
                7 => status.buses[Bus::Bgm as usize].volume,
                8 => status.buses[Bus::Voice as usize].volume,
                9 => status.master.volume,
                10 => used,
                _ => {
                    let sound = if index < 16 { newest } else { first };
                    let expected = [side, distance, bands, preamp, cutoff][(index - 11) % 5];
                    assert_eq!(sound.effects, expected(used), "setter {index}, {value}");
                    used
                }
            };
            assert_eq!(seen, used, "setter {index}, value {value}");
        }
    }
}

#[test]
fn the_limiter_is_read_as_it_was_set() {
    let (mixer, _notices) = open(&Devices::default());
    assert!(!answer(&mixer.status()).unwrap().limiter);
    for on in [true, false] {
        assert_eq!(mixer.set_limiter(on), Ok(()));
        assert_eq!(answer(&mixer.status()).unwrap().limiter, on);
    }
}

#[test]
fn the_reverb_of_a_bus_is_read_as_it_was_set() {
    let (mixer, _notices) = open(&Devices::default());
    let read = || answer(&mixer.status()).unwrap().reverbs;
    assert_eq!(read(), [None; 4]);
    let cave = |mix| {
        let preset = ReverbPreset::Cave;
        Some(Reverb { preset, mix })
    };
    for (given, used) in [(40.0, 40.0), (-1.0, 0.0), (101.0, 100.0)] {
        let ((), logs) = capture(|| {
            assert_eq!(mixer.set_reverb(Bus::Effect, cave(given)), Ok(()));
        });
        assert_eq!(logs.len(), usize::from(given != used), "{given}");
        assert_eq!(read(), [None, None, cave(used), None]);
    }
    let refused = mixer.set_reverb(Bus::Effect, cave(f32::NAN));
    assert_eq!(refused, Err(Error::InvalidValue));
    assert_eq!(read(), [None, None, cave(100.0), None]);
    assert_eq!(mixer.set_reverb(Bus::Effect, None), Ok(()));
    assert_eq!(read(), [None; 4]);
}

#[test]
fn an_effect_that_cannot_be_made_is_refused_and_changes_nothing() {
    let (mixer, notices) = open(&Devices::default());
    let effects = Effects {
        placement: side(30.0).placement,
        equalizer: vec![6.0; 5],
        preamp: 3.0,
        muffle: cutoff(800.0).muffle,
        metered: true,
    };
    let mut request = request("loop");
    request.effects = effects.clone();
    let id = mixer.play(request).unwrap();
    let pass = |low, high| Some(Muffle::BandPass { low, high });
    let not_a_number = Err(Error::InvalidValue);
    let invalid = Err(Error::InvalidEffect);
    let place = |side, distance| Some(Placement { side, distance });
    for (placement, refused) in [
        (place(f32::NAN, 1.0), not_a_number),
        (place(0.0, f32::NAN), not_a_number),
    ] {
        assert_eq!(answer(&mixer.set_placement(id, placement)), refused);
        let request = |effects: &mut Effects| effects.placement = placement;
        assert_eq!(play_changed(&mixer, request), refused);
    }
    for (gains, refused) in [
        (vec![0.0], invalid),
        (vec![0.0; 32], invalid),
        (vec![0.0, 0.0, 0.0, 0.0, f32::NAN], not_a_number),
    ] {
        assert_eq!(answer(&mixer.set_equalizer(id, &gains)), refused);
        let request = |effects: &mut Effects| effects.equalizer = gains;
        assert_eq!(play_changed(&mixer, request), refused);
    }
    assert_eq!(answer(&mixer.set_preamp(id, f32::NAN)), not_a_number);
    assert_eq!(play_effects(&mixer, preamp(f32::NAN)), not_a_number);
    for (muffle, refused) in [
        (pass(300.0, 300.0), invalid),
        (pass(3_400.0, 300.0), invalid),
        (pass(30_000.0, 40_000.0), invalid),
        (pass(f32::NAN, 300.0), not_a_number),
        (pass(300.0, f32::NAN), not_a_number),
        (cutoff(f32::NAN).muffle, not_a_number),
    ] {
        assert_eq!(answer(&mixer.set_muffle(id, muffle)), refused);
        let request = |effects: &mut Effects| effects.muffle = muffle;
        assert_eq!(play_changed(&mixer, request), refused);
    }
    let sounds = answer(&mixer.status()).unwrap().sounds;
    let left: Vec<_> = sounds.iter().map(|s| (s.id, &s.effects)).collect();
    assert_eq!(left, [(id, &effects)]);
    drop(mixer);
    // 断った頼みには番号が出ていないので、知らせも無い。
    assert_eq!(stopped(&until_the_end(&notices)), [id]);
}

fn play_changed(mixer: &Mixer, change: impl FnOnce(&mut Effects)) -> Result<(), Error> {
    play_with(mixer, |request| change(&mut request.effects))
}

#[test]
fn the_depth_of_ducking_stops_at_the_edge() {
    for (depth, ratio) in [(-5.0, 0.0), (30.0, 30.0), (500.0, 100.0)] {
        let (mixer, _notices) = open(&Devices::default());
        let (attack, release) = (0, 0);
        mixer
            .set_ducking(Ducking {
                depth,
                attack,
                release,
            })
            .unwrap();
        let voice = PlayRequest::new("loop", Bus::Voice);
        let id = mixer.play(voice).unwrap();
        sounding(&mixer, id);
        assert_eq!(answer(&mixer.status()).unwrap().duck, ratio);
    }
}

#[test]
fn extreme_times_and_positions_neither_stop_the_engine_nor_reach_the_output() {
    let devices = Devices::default();
    let (mixer, notices) = open(&devices);
    let extremes = [i64::MIN, -1, 0, 1, i64::MAX];
    let mut played = BTreeSet::new();
    for at in extremes {
        for duration in extremes {
            let mut request = PlayRequest::new("loop", Bus::Voice);
            request.fade_in = Some(FadeIn { duration, at });
            let id = mixer.play(request).unwrap();
            sounding(&mixer, id);
            let ducking = Ducking {
                depth: 40.0,
                attack: duration,
                release: at,
            };
            mixer.set_ducking(ducking).unwrap();
            for to in [SeekTo::Time(at), SeekTo::TimeDelta(at)] {
                drop(mixer.seek(id, to));
            }
            drop(mixer.seek(id, SeekTo::Frame(u64::MAX)));
            for stop_at_end in [false, true] {
                let fade = Fade {
                    target: 50.0,
                    duration,
                    at,
                    stop_at_end,
                };
                assert_eq!(answer(&mixer.fade(id, fade)), Ok(()));
            }
            drop(mixer.stop(id));
            played.insert(id);
        }
    }
    let mut request = request("loop");
    (request.start, request.looping) = (Position::Time(i64::MIN), Looping::FromTags);
    played.insert(mixer.play(request).unwrap());
    assert_eq!(answer(&mixer.close()), Ok(()));
    assert_eq!(
        stopped(&until_the_end(&notices)),
        Vec::from_iter(played),
        "each sound ends once, in order"
    );

    let attached = devices.attached.lock().unwrap();
    for op in &attached[0].0.lock().unwrap().ops {
        let gain = match op {
            Op::CreateVoice { spec, .. } => spec.gain,
            Op::SetVoiceGain { gain, .. } | Op::SetBusGain { gain, .. } => *gain,
            Op::SetMasterGain(gain) => *gain,
            _ => continue,
        };
        assert!((0.0..=1.0).contains(&gain), "{op:?}");
    }
}

#[test]
fn numbers_are_never_used_twice_and_follow_the_order_of_the_commands() {
    let mixers = [(); 2].map(|()| open(&Devices::default()));
    let ids: Vec<Vec<SoundId>> = thread::scope(|scope| {
        let threads: Vec<_> = (0..8)
            .map(|thread| {
                let mixer = mixers[thread % 2].0.clone();
                scope.spawn(move || {
                    (0..100)
                        .map(|_| mixer.play(request(BROKEN)).unwrap())
                        .collect()
                })
            })
            .collect();
        threads.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert_eq!(ids.concat().into_iter().collect::<BTreeSet<_>>().len(), 800);
    for (mixer, notices) in mixers {
        drop(mixer);
        // 読み手を起こせない音は、命令を処理した順に終わる。
        let ended: Vec<_> = until_the_end(&notices).iter().map(ended_id).collect();
        assert_eq!(ended.len(), 400);
        assert!(ended.is_sorted());
    }
}

#[test]
fn an_answer_waits_until_it_is_taken_and_may_be_dropped() {
    let (hold, held) = channel::<()>();
    let (told, entered) = channel();
    let mixer = start(&Devices::default(), move |_| {
        told.send(()).unwrap();
        let _ = held.recv();
    });
    let broken = mixer.play(request(BROKEN)).unwrap();
    entered.recv_timeout(LIMIT).unwrap();
    // エンジンは知らせの受け手の中で止まっているので、まだ答えられない。
    let (status, missing) = (mixer.status(), mixer.stop(broken));
    drop(mixer.pause(broken));
    assert_eq!(status.try_take(), None);
    drop(hold);
    let (waited, result) = channel();
    thread::spawn(move || waited.send(missing.wait()));
    assert_eq!(result.recv_timeout(LIMIT), Ok(Err(Error::NoSuchSound)));
    // 後の命令に答えた時には、もう届いている。
    assert!(matches!(status.try_take(), Some(Ok(_))));
    assert_eq!(status.try_take(), Some(Err(Error::Closed)));
}

#[test]
fn waiting_on_the_engine_thread_is_logged_and_refused() {
    let (sender, answer) = channel::<Result<(), Error>>();
    let engine = thread::current().id();
    let (result, logs) = capture(|| Reply { answer, engine }.wait());
    assert_eq!(result, Err(Error::Closed));
    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].level, Level::ERROR);
    drop(sender);
}

#[test]
fn every_command_after_closing_answers_closed() {
    let (mixer, notices) = open(&Devices::default());
    let other = mixer.clone();
    let id = mixer.play(request("loop")).unwrap();
    assert_eq!(answer(&mixer.close()), Ok(()));
    let closed = Err(Error::Closed);
    let ((), logs) = capture(|| {
        assert_eq!(other.play(request("loop")), Err(Error::Closed));
        for value in [50.0, 1_000.0, f32::NAN] {
            for (set, _, _) in SETTERS {
                assert_eq!(set(&other, id, value), closed);
            }
        }
        for reply in [
            other.stop(id),
            other.pause(id),
            other.resume(id),
            other.seek(id, SeekTo::Frame(0)),
            other.set_equalizer(id, &[0.0]),
            other.set_preamp(id, f32::NAN),
            other.set_muffle(id, cutoff(f32::NAN).muffle),
            other.set_metered(id, true),
            other.close(),
        ] {
            assert_eq!(answer(&reply), closed);
        }
        assert_eq!(other.set_bus_muted(Bus::Bgm, true), closed);
        assert_eq!(other.set_master_muted(true), closed);
        assert_eq!(other.set_limiter(true), closed);
        for mix in [50.0, 101.0, f32::NAN] {
            let preset = ReverbPreset::Cave;
            let reverb = Some(Reverb { preset, mix });
            assert_eq!(other.set_reverb(Bus::Bgm, reverb), closed);
        }
        assert_eq!(other.prepare_output(), closed);
        assert_eq!(answer(&other.status()), Err(Error::Closed));
        assert_eq!(answer(&other.loudness(id)), Err(Error::Closed));
    });
    assert_eq!(logs.len(), 0);
    assert_eq!(stopped(&until_the_end(&notices)), [id]);
}

#[test]
fn losing_the_last_handle_ends_the_sounds_without_waiting() {
    let (hold, held) = channel::<()>();
    let (told, notices) = channel();
    let mixer = start(&Devices::default(), move |notice| {
        told.send(notice).unwrap();
        let _ = held.recv();
    });
    let id = mixer.play(request("loop")).unwrap();
    let broken = mixer.play(request(BROKEN)).unwrap();
    let first = notices.recv_timeout(LIMIT).unwrap();
    assert!(matches!(first, Notice::Ended { id, .. } if id == broken));
    let other = mixer.clone();
    drop(mixer);
    assert!(other.set_master_volume(50.0).is_ok());
    // エンジンが受け手の中で止まっていても、手放す側は待たない。
    drop(other);
    drop(hold);
    assert_eq!(stopped(&until_the_end(&notices)), [id]);
}

#[test]
fn two_mixers_do_not_share_sounds_levels_or_notices() {
    let [(first, first_notices), (second, second_notices)] =
        [(); 2].map(|()| open(&Devices::default()));
    let [a, b] = [&first, &second].map(|mixer| mixer.play(request("loop")).unwrap());
    first.set_master_volume(10.0).unwrap();
    first.set_bus_muted(Bus::Bgm, true).unwrap();
    assert_eq!(answer(&first.set_volume(b, 5.0)), Err(Error::NoSuchSound));
    assert_eq!(answer(&second.stop(a)), Err(Error::NoSuchSound));

    let status = answer(&second.status()).unwrap();
    assert_eq!(
        (status.master.volume, status.buses[0].muted),
        (100.0, false)
    );
    let sounds: Vec<_> = status.sounds.iter().map(|s| (s.id, s.volume)).collect();
    assert_eq!(sounds, [(b, 100.0)]);

    assert_eq!(answer(&first.close()), Ok(()));
    assert_eq!(stopped(&until_the_end(&first_notices)), [a]);
    assert!(second_notices.try_recv().is_err());
    assert_eq!(answer(&second.status()).unwrap().sounds.len(), 1);
    drop(second);
    assert_eq!(stopped(&until_the_end(&second_notices)), [b]);
}

#[test]
fn every_number_ends_once_when_threads_play_while_closing() {
    for round in 0..20 {
        let (mixer, notices) = open(&Devices::default());
        let (played, answers): (Vec<_>, Vec<_>) = thread::scope(|scope| {
            let threads: Vec<_> = (0..4)
                .map(|thread| {
                    let mixer = mixer.clone();
                    scope.spawn(move || {
                        let paths = [SHORT, BROKEN, "loop", "loop"];
                        let mut ids = Vec::new();
                        loop {
                            match mixer.play(request(paths[(ids.len() + thread) % 4])) {
                                Ok(id) => ids.push(id),
                                Err(error) => return (ids, error),
                            }
                            // 別のスレッドからも、同時に閉じる。
                            if thread < 2 && ids.len() == 20 + round {
                                drop(mixer.close());
                            }
                        }
                    })
                })
                .collect();
            threads.into_iter().map(|t| t.join().unwrap()).unzip()
        });
        assert_eq!(answers, [Error::Closed; 4]);
        let mut ended: Vec<_> = until_the_end(&notices).iter().map(ended_id).collect();
        let mut played = played.concat();
        ended.sort();
        played.sort();
        assert_eq!(ended, played);
    }
}

#[test]
fn only_one_of_the_threads_that_close_waits_for_the_end() {
    let (mixer, _notices) = open(&Devices::default());
    mixer.play(request("loop")).unwrap();
    let mut results: Vec<_> = thread::scope(|scope| {
        let threads = [(); 4].map(|()| scope.spawn(|| answer(&mixer.close())));
        threads.map(|t| t.join().unwrap()).into()
    });
    results.sort_by_key(Result::is_err);
    let closed = Err(Error::Closed);
    assert_eq!(results, [Ok(()), closed, closed, closed]);
}

#[test]
fn closing_answers_after_the_voices_have_tapered_and_the_output_is_gone() {
    let devices = Devices::default();
    let (mixer, notices) = open(&devices);
    let id = mixer.play(request("loop")).unwrap();
    sounding(&mixer, id);
    assert_eq!(answer(&mixer.close()), Ok(()));
    // 出力の組み立て役も、もう手放している。
    assert_eq!(Arc::strong_count(&devices.attached), 1);
    // 知らせは、返事より前に全部渡っている。
    assert_eq!(stopped(&notices.try_iter().collect::<Vec<_>>()), [id]);

    let probe = Arc::clone(&devices.attached.lock().unwrap()[0].0);
    let ops = &probe.lock().unwrap().ops;
    assert_eq!(ops.last(), Some(&Op::DestroyMaster));
    let last_acts: Vec<_> = ops
        .iter()
        .filter_map(|op| match op {
            Op::SetVoiceGain { gain, .. } => Some((gain * 100.0).round() as i32),
            Op::DestroyVoice(_) => Some(-1),
            _ => None,
        })
        .collect();
    assert_eq!(last_acts, [67, 33, 0, -1]);
}

#[test]
fn the_sink_may_command_the_same_mixer_and_drop_the_last_handle() {
    let slot = Arc::new(Mutex::new(None::<Mixer>));
    let (told, results) = channel();
    let mixer = start(&Devices::default(), {
        let slot = Arc::clone(&slot);
        move |notice| {
            let Some(mixer) = slot.lock().unwrap().take() else {
                told.send((notice, None, Ok(()))).unwrap();
                return;
            };
            let id = mixer.play(request("loop")).unwrap();
            // エンジンのスレッドで待っても答えは来ないので、待たずに断る。
            let refused = mixer.stop(id).wait();
            told.send((notice, Some(mixer.play(request("loop")).unwrap()), refused))
                .unwrap();
        }
    });
    *slot.lock().unwrap() = Some(mixer.clone());
    mixer.play(request(BROKEN)).unwrap();
    drop(mixer);

    let (_, next, refused) = results.recv_timeout(LIMIT).unwrap();
    assert_eq!(refused, Err(Error::Closed));
    let mut rest = Vec::new();
    while let Ok((notice, ..)) = results.recv_timeout(LIMIT) {
        rest.push(notice);
    }
    let ids = stopped(&rest);
    assert_eq!((ids.len(), ids.last()), (2, next.as_ref()));
}

#[test]
fn a_sink_that_panics_closes_the_mixer() {
    let (mixer, asked) = (Arc::new(Mutex::new(None::<Mixer>)), channel());
    let handle = start(&Devices::default(), {
        let mixer = Arc::clone(&mixer);
        move |_| {
            // 処理されないまま残る命令。
            let mixer = mixer.lock().unwrap().take().expect("called again");
            asked.0.send((mixer.status(), mixer.close())).unwrap();
            panic!("the sink fails");
        }
    });
    *mixer.lock().unwrap() = Some(handle.clone());
    handle.play(request(BROKEN)).unwrap();
    let (status, close) = asked.1.recv_timeout(LIMIT).unwrap();
    assert_eq!(answer(&status), Err(Error::Closed));
    assert_eq!(answer(&close), Err(Error::Closed));
    assert_eq!(handle.play(request("loop")), Err(Error::Closed));

    let handle = start(&Devices::default(), |_| panic!("the sink fails"));
    handle.play(request(BROKEN)).unwrap();
    wait_until("the engine ends", || handle.prepare_output().is_err());
    assert_eq!(handle.play(request("loop")), Err(Error::Closed));
    assert_eq!(answer(&handle.close()), Err(Error::Closed));
}

/// 無音の wav。
fn silent_wav(seconds: u32) -> Vec<u8> {
    let (rate, bytes) = (8_000u32, 16_000 * seconds);
    let mut file = b"RIFF".to_vec();
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(rate.to_le_bytes());
    file.extend((rate * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend(bytes.to_le_bytes());
    file.resize(file.len() + bytes as usize, 0);
    file
}

#[test]
fn nothing_is_left_running_after_closing() {
    let dir = TempPath::new("mixer-close");
    let path = dir.child("silence.wav");
    std::fs::write(&path, silent_wav(10)).unwrap();
    let (told, notices) = channel();
    let (inbox, engine) = crate::engine::spawn(
        Box::new(Devices::default()),
        Box::new(ThreadSpawner),
        move |notice| drop(told.send(notice)),
    )
    .unwrap();
    let shared = Shared {
        inbox: Mutex::new(Some(inbox)),
        engine: engine.thread().id(),
    };
    let mixer = Mixer(Arc::new(shared));
    let mut request = PlayRequest::new(&path, Bus::Ambient);
    request.looping = Looping::Whole;
    let ids = [(); 8].map(|()| mixer.play(request.clone()).unwrap());
    // どのプログラムとも共有しない開き方は、読み手のどれかがまだ開いていれば失敗する。
    let unused = || {
        let mut options = OpenOptions::new();
        options.read(true).share_mode(0).open(&path).is_ok()
    };
    #[cfg(feature = "wav")]
    {
        ids.iter().for_each(|&id| sounding(&mixer, id));
        assert!(!unused());
    }
    assert_eq!(answer(&mixer.close()), Ok(()));
    assert_eq!(until_the_end(&notices).len(), ids.len());
    wait_until("the engine thread ends", || engine.is_finished());
    assert!(engine.join().is_ok());
    wait_until("the reader threads close the file", unused);
}

#[test]
fn a_real_mixer_answers_with_the_time_of_the_common_clock() {
    fn shared<T: Clone + Send + Sync>(_: &T) {}
    let before = crate::now();
    let mixer = Mixer::open(|_| {}).unwrap();
    shared(&mixer);
    let status = answer(&mixer.status()).unwrap();
    assert!((before..=crate::now()).contains(&status.time));
    assert_eq!(answer(&mixer.close()), Ok(()));
}

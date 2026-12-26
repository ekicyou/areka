use std::sync::mpsc::channel;

use super::*;
use crate::effects::{Effects, Muffle, Placement, Reverb, ReverbPreset};
use crate::engine::ReplySender;
use crate::engine::core_test_support::*;
use crate::status::{BusStatus, FadeStatus, SoundStatus};
use crate::types::{Ducking, Fade, Looping, PlayRequest, Position, SeekTo};

fn status(rig: &mut Rig) -> Snapshot {
    let (sender, answer) = channel();
    let reply = ReplySender(sender);
    rig.send(Msg::Command(Command::Status { reply }));
    answer.try_recv().unwrap().unwrap()
}

fn only(rig: &mut Rig) -> SoundStatus {
    let [sound] = &status(rig).sounds[..] else {
        panic!("not one sound")
    };
    sound.clone()
}

fn request() -> PlayRequest {
    PlayRequest::new("a.wav", Bus::Bgm)
}

/// 全部の欄が既定と違う加工。境目の周波数は、音声で作れる上限（5,000 Hz）より高い。
fn effects() -> Effects {
    Effects {
        placement: Some(Placement {
            side: 50.0,
            distance: 2.0,
        }),
        equalizer: vec![1.0, 2.0, 3.0, 4.0, 5.0],
        preamp: -6.0,
        muffle: Some(Muffle::LowPass { cutoff: 20_000.0 }),
        metered: true,
    }
}

/// 長さの分かる 2 秒の音声（20,000 フレーム）。
fn tune() -> Audio {
    let mut audio = Audio::new(&[50; 40]);
    audio.info.length = Some(20_000);
    audio
}

/// 100〜200 ミリ秒（1,000〜2,000 フレーム）をくり返す音声。
fn looped() -> Audio {
    let mut audio = Audio {
        loops_to: Some(2),
        ..Audio::new(&[50; 4])
    };
    audio.info.length = Some(2_000);
    audio
}

/// `looped` の区間。
const REGION: Looping = Looping::Range {
    start: 1_000,
    end: 2_000,
};

fn fade(target: f32, duration: i64, at: i64, stop_at_end: bool) -> Fade {
    Fade {
        target,
        duration,
        at,
        stop_at_end,
    }
}

const REVERB: Option<Reverb> = Some(Reverb {
    preset: ReverbPreset::Cave,
    mix: 40.0,
});

#[test]
fn every_field_is_read_with_the_newest_sound_first() {
    let mut rig = Rig::new();
    let music = rig.play(request(), tune());
    let effect = rig.play(
        PlayRequest {
            volume: 60.0,
            rate: 200.0,
            balance: -30.0,
            effects: effects(),
            paused: true,
            ..PlayRequest::new("b.wav", Bus::Effect)
        },
        looped(),
    );
    let voice = rig.play(PlayRequest::new("c.wav", Bus::Voice), Audio::new(&[50; 40]));
    let bus = |volume, muted| BusStatus { volume, muted };
    for command in [
        Command::SetBusVolume(Bus::Bgm, 80.0),
        Command::SetBusVolume(Bus::Effect, 70.0),
        Command::SetBusMuted(Bus::Ambient, true),
        Command::SetMasterVolume(90.0),
        Command::SetMasterMuted(true),
        Command::SetLimiter(true),
        Command::SetReverb(Bus::Voice, REVERB),
        Command::SetReverb(Bus::Ambient, REVERB),
        Command::SetReverb(Bus::Voice, None),
    ] {
        rig.send(Msg::Command(command));
    }
    rig.run_until(at(300));

    let sound = |id, bus, path: &str| SoundStatus {
        id,
        bus,
        path: path.into(),
        loading: false,
        paused: false,
        sample_rate: Some(10_000),
        position: Position::Frame(3_000),
        length: Some(20_000),
        volume: 100.0,
        rate: 100.0,
        balance: 0.0,
        effects: Effects::default(),
        looping: Looping::Off,
        fade: None,
    };
    let expected = Snapshot {
        time: at(300),
        master: bus(90.0, true),
        buses: [
            bus(80.0, false),
            bus(100.0, false),
            bus(70.0, false),
            bus(100.0, true),
        ],
        duck: Ducking::default().depth,
        limiter: true,
        reverbs: [None, None, None, REVERB],
        sounds: vec![
            SoundStatus {
                length: None,
                ..sound(voice, Bus::Voice, "c.wav")
            },
            SoundStatus {
                paused: true,
                position: Position::Frame(0),
                length: Some(2_000),
                volume: 60.0,
                rate: 200.0,
                balance: -30.0,
                effects: effects(),
                looping: REGION,
                ..sound(effect, Bus::Effect, "b.wav")
            },
            sound(music, Bus::Bgm, "a.wav"),
        ],
    };
    assert_eq!(status(&mut rig), expected);
}

#[test]
fn the_duck_ratio_is_the_one_of_the_time_read() {
    let mut rig = Rig::new();
    assert_eq!(status(&mut rig).duck, 100.0);
    rig.play(PlayRequest::new("c.wav", Bus::Voice), tune());
    // 下げる時間 200 ミリ秒の半分。
    rig.run_until(at(100));
    assert_eq!(status(&mut rig).duck, 70.0);
}

#[test]
fn the_time_is_the_one_the_state_was_read() {
    let mut rig = Rig::new();
    rig.play(request(), tune());
    rig.run_until(at(100));
    // 締め切りに起きる前に読んでも、読んだ時刻まで進めた値になる。
    rig.now = at(137);
    let snapshot = status(&mut rig);
    assert_eq!(snapshot.time, at(137));
    assert_eq!(snapshot.sounds[0].position, Position::Frame(1_370));
}

#[test]
fn a_fade_is_read_until_its_end() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.fade(id, fade(0.0, 100 * MS, at(100), false)).unwrap();
    let ahead = FadeStatus {
        target: 0.0,
        end: at(200),
        stop_at_end: false,
    };
    for (time, volume, fade) in [
        (50, 100.0, Some(ahead)),
        (125, 75.0, Some(ahead)),
        (200, 0.0, None),
    ] {
        rig.run_until(at(time));
        let sound = only(&mut rig);
        assert_eq!((sound.volume, sound.fade), (volume, fade), "{time}");
    }
}

#[test]
fn a_fade_to_stop_is_marked_and_a_direct_volume_drops_it() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.fade(id, fade(100.0, 500 * MS, at(0), true)).unwrap();
    let delayed_stop = FadeStatus {
        target: 100.0,
        end: at(500),
        stop_at_end: true,
    };
    assert_eq!(only(&mut rig).fade, Some(delayed_stop));
    rig.set_volume(id, 30.0).unwrap();
    let sound = only(&mut rig);
    assert_eq!((sound.volume, sound.fade), (30.0, None));
}

#[test]
fn a_sound_is_loading_until_its_first_block() {
    let mut rig = Rig::new();
    let audio = Audio {
        opens_late: true,
        delivered: 0,
        ..looped()
    };
    let paused = PlayRequest {
        paused: true,
        ..request()
    };
    let id = rig.play(paused, audio);
    let unknown = only(&mut rig);
    assert_eq!(
        (unknown.loading, unknown.paused, unknown.sample_rate),
        (true, true, None)
    );
    assert_eq!(unknown.length, None);

    rig.open(id);
    let opened = only(&mut rig);
    assert_eq!(
        (opened.loading, opened.sample_rate, opened.length),
        (true, None, None)
    );

    rig.deliver(id, 1);
    let ready = only(&mut rig);
    assert_eq!(
        (ready.loading, ready.sample_rate, ready.position),
        (false, Some(10_000), Position::Frame(0))
    );
    assert_eq!(ready.length, Some(2_000));
}

#[test]
fn the_requested_start_and_loop_are_read_until_the_file_is_opened() {
    let whole = Looping::Range {
        start: 0,
        end: 2_000,
    };
    for (looping, loops_to, resolved) in [
        (Looping::Off, None, Looping::Off),
        (Looping::Whole, Some(0), whole),
        (REGION, Some(2), REGION),
        (Looping::FromTags, Some(2), REGION),
    ] {
        for (start, frame) in [(Position::Frame(700), 700), (Position::Time(30 * MS), 300)] {
            let mut rig = Rig::new();
            let first = PlayRequest {
                start,
                looping,
                ..request()
            };
            let audio = Audio {
                opens_late: true,
                delivered: 0,
                loops_to,
                ..looped()
            };
            let id = rig.play(first.clone(), audio);
            let unopened = only(&mut rig);
            assert_eq!((unopened.position, unopened.looping), (start, looping));
            assert_eq!(unopened.to_request(), first);

            rig.open(id);
            let opened = PlayRequest {
                start: Position::Frame(frame),
                looping: resolved,
                ..first
            };
            for loading in [true, false] {
                let read = only(&mut rig);
                assert_eq!(read.loading, loading);
                assert_eq!(
                    (read.position, read.looping),
                    (opened.start, opened.looping)
                );
                assert_eq!(read.to_request(), opened);
                rig.deliver(id, 1);
            }
        }
    }
}

#[test]
fn a_seek_before_the_file_is_opened_does_not_move_the_requested_start() {
    for to in [SeekTo::TimeDelta(50 * MS), SeekTo::Time(80 * MS)] {
        let mut rig = Rig::new();
        let start = Position::Time(30 * MS);
        let audio = Audio {
            opens_late: true,
            seeks_late: true,
            ..tune()
        };
        let id = rig.play(PlayRequest { start, ..request() }, audio);
        let _answer = rig.seek(id, to);
        assert_eq!(only(&mut rig).position, start, "{to:?}");
        rig.open(id);
        assert_eq!(only(&mut rig).position, Position::Frame(300), "{to:?}");
        rig.answer(id);
        assert_eq!(only(&mut rig).position, Position::Frame(800), "{to:?}");
    }
}

#[test]
fn a_sound_that_is_seeking_is_not_loading_again() {
    for paused in [false, true] {
        let mut rig = Rig::new();
        // 先読みの分だけを渡し、移った先のブロックは届かせない。
        let audio = Audio {
            delivered: 8,
            seeks_late: true,
            ..tune()
        };
        let id = rig.play(
            PlayRequest {
                paused,
                ..request()
            },
            audio,
        );
        rig.run_until(at(60));
        let _answer = rig.seek(id, SeekTo::Frame(6_000));
        rig.answer(id);
        rig.run_until(at(120));
        assert_eq!(rig.core.sounds[&id].voice, None, "{paused}");
        let sound = only(&mut rig);
        assert_eq!(
            (sound.loading, sound.position),
            (false, Position::Frame(6_000)),
            "{paused}"
        );
    }
}

#[test]
fn a_sound_that_ran_out_of_blocks_is_not_loading_again() {
    let mut rig = Rig::new();
    let audio = Audio {
        delivered: 1,
        ..tune()
    };
    rig.play(request(), audio);
    rig.run_until(at(100));
    let sound = only(&mut rig);
    assert_eq!(
        (sound.loading, sound.position),
        (false, Position::Frame(500))
    );
}

#[test]
fn the_position_in_a_loop_does_not_count_the_repeats() {
    for delay_ends in [false, true] {
        let mut rig = Rig::new();
        rig.play(request(), looped());
        rig.outputs.lock().unwrap().attached[0]
            .lock()
            .unwrap()
            .delay_ends = delay_ends;
        rig.run_until(at(550));
        assert_eq!(
            only(&mut rig).position,
            Position::Frame(1_500),
            "{delay_ends}"
        );
    }
}

#[test]
fn an_ended_sound_is_not_listed_while_its_voice_tapers() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.run_until(at(100));
    rig.stop(id).unwrap();
    assert!(!rig.core.tapering.is_empty());
    assert_eq!(status(&mut rig).sounds, []);
}

#[test]
fn reading_the_state_changes_nothing() {
    let mut rig = Rig::new();
    let id = rig.play(request(), tune());
    rig.fade(id, fade(0.0, 1_000 * MS, at(0), false)).unwrap();
    rig.run_until(at(105));
    let (ops, next) = (rig.ops(), rig.core.next_deadline());
    let first = status(&mut rig);
    assert_eq!(status(&mut rig), first);
    assert_eq!(rig.ops(), ops);
    assert_eq!(rig.core.next_deadline(), next);
    assert_eq!(rig.notices(), []);
}

#[test]
fn a_sound_played_again_reads_the_same_values() {
    let mut rig = Rig::new();
    let first = PlayRequest {
        volume: 60.0,
        rate: 200.0,
        balance: -30.0,
        effects: effects(),
        looping: REGION,
        ..request()
    };
    let id = rig.play(first.clone(), looped());
    rig.run_until(at(130));
    let read = only(&mut rig);
    let again = read.to_request();
    assert_eq!(
        again,
        PlayRequest {
            start: Position::Frame(1_600),
            ..first
        }
    );
    rig.stop(id).unwrap();
    let id = rig.play(again, looped());
    assert_eq!(only(&mut rig), SoundStatus { id, ..read });
}

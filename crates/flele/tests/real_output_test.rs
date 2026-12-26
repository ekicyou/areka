//! 本物の XAudio2 を公開の口から通すテスト。テストで作った wav を、マスターの音量 0% で鳴らす。

#![cfg(feature = "wav")]

use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use flele::{
    Bus, EndReason, Error, Looping, Mixer, Muffle, Notice, Placement, PlayRequest, Position, Reply,
    Reverb, ReverbPreset,
};
use temp_path_kit::TempPath;

#[allow(
    clippy::upper_case_acronyms,
    reason = "Windows の型の名前をそのまま使うため"
)]
#[path = "support/bindings.rs"]
mod bindings;

const LIMIT: Duration = Duration::from_secs(10);
const RATE: u32 = 8_000;

/// 16 ビット・モノラルの wav。
fn wav(frames: u32, sample: impl Fn(u32) -> i16) -> Vec<u8> {
    let bytes = frames * 2;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend(bytes.to_le_bytes());
    file.extend((0..frames).flat_map(|frame| sample(frame).to_le_bytes()));
    file
}

fn open() -> (Mixer, Receiver<Notice>) {
    let (told, notices) = channel();
    let mixer = Mixer::open(move |notice| drop(told.send(notice))).unwrap();
    mixer.set_master_volume(0.0).unwrap();
    (mixer, notices)
}

/// 返事を、上限つきで待つ。
fn answer<T: Send + 'static>(reply: Reply<T>) -> T {
    result(reply).unwrap()
}

fn result<T: Send + 'static>(reply: Reply<T>) -> Result<T, Error> {
    let (sender, receiver) = channel();
    thread::spawn(move || sender.send(reply.wait()));
    receiver.recv_timeout(LIMIT).expect("no reply")
}

#[test]
fn a_short_sound_is_reported_as_completed() {
    let dir = TempPath::new("real-output-end");
    let path = dir.child("silence.wav");
    std::fs::write(&path, wav(RATE / 5, |_| 0)).unwrap();
    let (mixer, notices) = open();

    let id = mixer.play(PlayRequest::new(&path, Bus::Effect)).unwrap();

    let notice = notices.recv_timeout(LIMIT).expect("the sound did not end");
    let Notice::Ended {
        id: ended, reason, ..
    } = notice
    else {
        panic!("{notice:?}");
    };
    assert_eq!((ended, reason), (id, EndReason::Completed));
    answer(mixer.close());
}

#[test]
fn the_position_of_a_looping_sound_stays_in_the_loop() {
    const START: u64 = 1_600;
    const END: u64 = 2_400;
    let dir = TempPath::new("real-output-loop");
    let path = dir.child("silence.wav");
    std::fs::write(&path, wav(RATE, |_| 0)).unwrap();
    let (mixer, notices) = open();
    let mut request = PlayRequest::new(&path, Bus::Bgm);
    request.start = Position::Frame(START);
    request.looping = Looping::Range {
        start: START,
        end: END,
    };

    let id = mixer.play(request).unwrap();

    // 読む前に 1 周させて、読み込み中の値だけを読んで終わらないようにする。
    let looped = |notice| matches!(notice, Notice::Looped { id: of, .. } if of == id);
    assert!(looped(notices.recv_timeout(LIMIT).expect("no loop")));
    // 次の知らせを短く待つことで読む間を空け、何周かにわたって読む。
    let deadline = Instant::now() + LIMIT;
    let (mut positions, mut loops) = (Vec::new(), 0);
    while positions.len() < 50 || loops < 3 {
        assert!(Instant::now() < deadline, "{loops} loops: {positions:?}");
        if let Ok(notice) = notices.recv_timeout(Duration::from_millis(5)) {
            assert!(looped(notice));
            loops += 1;
        }
        let status = answer(mixer.status());
        let sound = status.sounds.iter().find(|sound| sound.id == id).unwrap();
        let Position::Frame(frame) = sound.position else {
            panic!("{:?}", sound.position);
        };
        assert!((START..END).contains(&frame), "{frame}");
        positions.push(frame);
    }
    assert!(
        positions.iter().any(|&frame| frame != positions[0]),
        "the position never moved: {positions:?}"
    );

    answer(mixer.stop(id));
    loop {
        match notices.recv_timeout(LIMIT).expect("the sound did not end") {
            Notice::Ended {
                id: ended, reason, ..
            } => {
                assert_eq!((ended, reason), (id, EndReason::Stopped));
                break;
            }
            notice => assert!(looped(notice)),
        }
    }
    answer(mixer.close());
}

/// 音を出すデバイスの有無。測った音量とは別の所から調べる。
fn has_audio_device() -> bool {
    // SAFETY: 引数もポインタも無く、どのスレッドからいつ呼んでもよい。
    unsafe { bindings::waveOutGetNumDevs() > 0 }
}

#[test]
fn a_sound_with_every_effect_is_measured_and_completed() {
    let dir = TempPath::new("real-output-effects");
    let path = dir.child("tone.wav");
    let tone = |frame: u32| {
        let turns = f64::from(frame) * 440.0 / f64::from(RATE);
        ((turns * std::f64::consts::TAU).sin() * 16_000.0) as i16
    };
    std::fs::write(&path, wav(RATE, tone)).unwrap();
    let (mixer, notices) = open();
    let reverb = Reverb {
        preset: ReverbPreset::Cave,
        mix: 30.0,
    };
    mixer.set_reverb(Bus::Effect, Some(reverb)).unwrap();
    mixer.set_limiter(true).unwrap();
    let mut request = PlayRequest::new(&path, Bus::Effect);
    request.effects.placement = Some(Placement {
        side: -30.0,
        distance: 2.0,
    });
    request.effects.equalizer = vec![3.0, -3.0, 6.0, -6.0, 2.0];
    request.effects.preamp = -2.0;
    request.effects.muffle = Some(Muffle::LowPass { cutoff: 2_000.0 });
    request.effects.metered = true;
    let effects = request.effects.clone();
    let asked_at = flele::now();

    let id = mixer.play(request).unwrap();

    let status = answer(mixer.status());
    let sound = status.sounds.iter().find(|sound| sound.id == id).unwrap();
    assert_eq!(sound.effects, effects);
    assert_eq!(status.reverbs, [None, None, Some(reverb), None]);
    assert!(status.limiter);

    // 読み込み中は `None`、鳴り始めは 0 になりうるので、0 より大きい値か音の終わりまで読み続ける。
    let device = has_audio_device();
    let deadline = Instant::now() + LIMIT;
    let heard = loop {
        assert!(Instant::now() < deadline, "the sound did not end");
        match result(mixer.loudness(id)) {
            Ok(Some(loudness)) if loudness.value > 0.0 => break Some(loudness),
            Ok(read) => assert!(device || read.is_none(), "{read:?} without a device"),
            Err(Error::NoSuchSound) => break None,
            Err(error) => panic!("{error:?}"),
        }
        thread::sleep(Duration::from_millis(5));
    };
    assert_eq!(heard.is_some(), device, "{heard:?}");
    if let Some(loudness) = heard {
        assert!(loudness.value <= 100.0, "{loudness:?}");
        assert!(
            (asked_at..=flele::now()).contains(&loudness.time),
            "{loudness:?}"
        );
    }

    let notice = notices.recv_timeout(LIMIT).expect("the sound did not end");
    let Notice::Ended {
        id: ended, reason, ..
    } = notice
    else {
        panic!("{notice:?}");
    };
    assert_eq!((ended, reason), (id, EndReason::Completed));
    // 洞窟の残響は 3 秒近く続くが、閉じるのは待たされない。
    let closing = Instant::now();
    answer(mixer.close());
    assert!(closing.elapsed() < Duration::from_secs(2));
}

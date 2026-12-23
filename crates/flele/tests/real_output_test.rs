//! 本物の XAudio2 を公開の口から通すテスト。無音の wav を、マスターの音量 0% で鳴らす。

#![cfg(feature = "wav")]

use std::sync::mpsc::{Receiver, channel};
use std::thread;
use std::time::{Duration, Instant};

use flele::{Bus, EndReason, Looping, Mixer, Notice, PlayRequest, Position, Reply};
use temp_path_kit::TempPath;

const LIMIT: Duration = Duration::from_secs(10);
const RATE: u32 = 8_000;

/// 無音の 16 ビット・モノラルの wav。
fn silent_wav(frames: u32) -> Vec<u8> {
    let bytes = frames * 2;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend(bytes.to_le_bytes());
    file.resize(file.len() + bytes as usize, 0);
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
    let (sender, receiver) = channel();
    thread::spawn(move || sender.send(reply.wait()));
    receiver.recv_timeout(LIMIT).expect("no reply").unwrap()
}

#[test]
fn a_short_sound_is_reported_as_completed() {
    let dir = TempPath::new("real-output-end");
    let path = dir.child("silence.wav");
    std::fs::write(&path, silent_wav(RATE / 5)).unwrap();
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
    std::fs::write(&path, silent_wav(RATE)).unwrap();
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

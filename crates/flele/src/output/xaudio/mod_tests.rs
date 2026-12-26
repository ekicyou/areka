use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::thread;
use std::time::Duration;

use log_capture_kit::capture;

use super::*;

const S_OK: HRESULT = HRESULT(0);
const S_FALSE: HRESULT = HRESULT(1);
const COINIT_APARTMENTTHREADED: u32 = 2;
const RATE: u32 = 44_100;

pub(super) fn events() -> (OutputEventSender, Receiver<OutputEvent>) {
    let (sender, receiver) = channel();
    let send = move |event| {
        let _ = sender.send(event);
    };
    (Arc::new(send), receiver)
}

/// `wanted` の合図が来るまで、ほかの合図を捨てて待つ。
fn wait(received: &Receiver<OutputEvent>, wanted: impl Fn(OutputEvent) -> bool) {
    while !wanted(received.recv_timeout(Duration::from_secs(10)).unwrap()) {}
}

fn wait_for_ticks(received: &Receiver<OutputEvent>) {
    received.try_iter().for_each(drop);
    for _ in 0..3 {
        wait(received, |event| matches!(event, OutputEvent::Tick { .. }));
    }
}

fn wait_for_end(received: &Receiver<OutputEvent>, id: VoiceId, number: u64) {
    wait(
        received,
        |event| matches!(event, OutputEvent::BlockEnded { voice, seq, .. } if (voice, seq) == (id, number)),
    );
}

/// 組み立ての失敗は、音声のデバイスが無い機械でだけ許す。
pub(super) fn has_device<T>(assembled: &Result<T>) -> bool {
    let library = Library::open("winmm.dll").unwrap();
    // SAFETY: 型は SDK の `mmeapi.h` の宣言と同じ。`library` はこの関数の終わりまで生きている。
    let count: unsafe extern "system" fn() -> u32 =
        unsafe { library.get(c"waveOutGetNumDevs") }.unwrap();
    // SAFETY: 引数も前提も無い。
    let devices = unsafe { count() };
    let Err(error) = assembled else { return true };
    assert_eq!(devices, 0, "{error}");
    false
}

fn spec(channels: ChannelLayout) -> VoiceSpec {
    VoiceSpec {
        bus: Bus::Voice,
        sample_rate: RATE,
        channels: 2,
        gain: 1.0,
        matrix: vec![0.5; 2 * usize::from(channels.count)],
        ratio: 1.0,
        effects: Default::default(),
    }
}

fn silence(seq: u64, last: bool) -> Arc<Block> {
    let frames = RATE / 20;
    Arc::new(Block {
        seq,
        frames,
        start_frame: 0,
        last,
        wraps: false,
        pcm: vec![0.0; frames as usize * 2].into(),
    })
}

/// このスレッドを COM に入れてみて、すぐに戻す。
fn enter_com(model: u32) -> HRESULT {
    // SAFETY: このテストだけが使うスレッドで呼ぶ。成功した分だけ戻す。
    unsafe {
        let result = CoInitializeEx(std::ptr::null_mut(), model);
        if result.is_ok() {
            CoUninitialize();
        }
        result
    }
}

#[test]
fn operation_sets_skip_the_reserved_numbers() {
    assert_eq!(next_operation_set(1), 2);
    assert_eq!(next_operation_set(u32::MAX - 2), u32::MAX - 1);
    assert_eq!(next_operation_set(u32::MAX - 1), 1);
}

#[test]
fn com_is_left_when_the_last_holder_is_gone() {
    let multithreaded = COINIT_MULTITHREADED as u32;
    thread::spawn(move || {
        let com = ComGuard::enter().unwrap();
        assert!(com.is_some());
        let held = com.clone();
        drop(com);
        assert_eq!(enter_com(multithreaded), S_FALSE);
        drop(held);
        assert_eq!(enter_com(multithreaded), S_OK);
    })
    .join()
    .unwrap();
}

#[test]
fn com_of_another_model_is_used_as_it_is() {
    thread::spawn(|| {
        // SAFETY: このスレッドはこのテストだけが使い、スレッドの終わりまで COM に入ったままにする。
        let result = unsafe { CoInitializeEx(std::ptr::null_mut(), COINIT_APARTMENTTHREADED) };
        assert_eq!(result, S_OK);
        assert!(ComGuard::enter().unwrap().is_none());
        assert_eq!(enter_com(COINIT_APARTMENTTHREADED), S_FALSE);
    })
    .join()
    .unwrap();
}

#[test]
fn com_is_not_left_on_another_thread() {
    let com = thread::spawn(|| ComGuard::enter().unwrap()).join().unwrap();
    let ((), logged) = capture(|| drop(com));
    assert_eq!(logged.len(), 1);
    assert_eq!(logged[0].level, tracing::Level::ERROR);
}

#[test]
fn an_output_outlives_its_factory_and_reports_when_it_was_assembled() {
    thread::spawn(|| {
        let (sender, _received) = events();
        let mut factory = XaFactory::new(crate::now);
        let before = crate::now();
        let (assembled, finished) = factory.attach(sender, before);
        assert!((before..=crate::now()).contains(&finished));
        drop(factory);
        if has_device(&assembled) {
            let mut output = assembled.unwrap();
            assert!(output.format().quantum > 0);
            output.suspend();
        }
        assert_eq!(enter_com(COINIT_MULTITHREADED as u32), S_OK);
    })
    .join()
    .unwrap();
}

/// マスターを 0 にしてから、無音のサンプルだけを鳴らす。
#[test]
fn a_real_output_plays_suspends_resumes_and_is_destroyed() {
    let (sender, received) = events();
    let mut factory = XaFactory::new(crate::now);
    let assembled = factory.assemble(sender);
    if !has_device(&assembled) {
        return;
    }
    let mut output = assembled.unwrap();
    let frames = u64::from(RATE / 20);
    let ((), logged) = capture(|| {
        output.request_ticks(true);
        output.set_master_gain(0.0);
        output.set_bus_gain(Bus::Voice, 0.5);
        output.commit();
        wait_for_ticks(&received);

        let voice = output
            .create_voice(&spec(output.format().channels))
            .unwrap();
        output.submit(voice, silence(0, false), 0).unwrap();
        output.start(voice).unwrap();
        wait_for_end(&received, voice, 0);
        output.block_done(voice, 0);
        assert_eq!(output.frames_played(voice), frames);

        output.suspend();
        received.try_iter().for_each(drop);
        let quiet = received.recv_timeout(Duration::from_millis(100));
        assert_eq!(quiet, Err(RecvTimeoutError::Timeout));
        output.resume().unwrap();

        output.submit(voice, silence(1, true), 100).unwrap();
        wait_for_end(&received, voice, 1);
        assert_eq!(output.frames_played(voice), 2 * frames - 100);
        output.block_done(voice, 1);
        assert_eq!(output.frames_played(voice), 2 * frames - 100);

        output.stop(voice).unwrap();
        output.set_voice_gain(voice, 0.0);
        output.set_voice_ratio(voice, 2.0);
        output.destroy_voice(voice);
        output.commit();

        assert!(output.start(voice).is_err());
        output.set_voice_gain(voice, 1.0);
        output.block_done(voice, 1);
        assert_eq!(output.frames_played(voice), 0);
    });
    assert_eq!(logged.len(), 0, "{logged:?}");

    // 4 倍の速さが効いていれば、2 倍の長さの方が先に終わる。
    let [long, short] = [4, 2].map(|blocks| {
        let voice = output
            .create_voice(&spec(output.format().channels))
            .unwrap();
        for seq in 0..blocks {
            output.submit(voice, silence(seq, false), 0).unwrap();
        }
        voice
    });
    output.set_voice_ratio(long, 4.0);
    output.commit();
    output.start(long).unwrap();
    output.start(short).unwrap();
    wait(&received, |event| match event {
        OutputEvent::BlockEnded { voice, seq: 1, .. } if voice == short => panic!("not faster"),
        OutputEvent::BlockEnded { voice, seq: 3, .. } => voice == long,
        _ => false,
    });

    // 値を返さない操作の失敗は、エンジンが無音の続行に入るときの 1 行に任せ、ここでは目立つ記録にしない。
    received.try_iter().for_each(drop);
    let ((), logged) = capture(|| output.set_master_gain(f32::NAN));
    let levels: Vec<_> = logged.iter().map(|event| event.level).collect();
    assert_eq!(levels, [tracing::Level::DEBUG]);
    assert_eq!(
        logged[0].message(),
        "[output] failed to set the gain of the master"
    );
    assert_eq!(logged[0].field("hresult"), Some("HRESULT(0x88960001)"));
    let failed = OutputEvent::Failed {
        code: 0x8896_0001_u32 as i32,
        operation: "set the gain of the master",
    };
    assert_eq!(received.try_recv(), Ok(failed));
    drop(output);
}

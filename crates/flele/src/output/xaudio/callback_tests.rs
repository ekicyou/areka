use std::ptr::{null_mut, without_provenance_mut};
use std::sync::Mutex;

use super::*;
use crate::bindings_uncalled as calls;

const NOW: i64 = 12_345;

fn recorder() -> (OutputEventSender, Arc<Mutex<Vec<OutputEvent>>>) {
    let events = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&events);
    (
        Arc::new(move |event| sink.lock().unwrap().push(event)),
        events,
    )
}

#[test]
fn voice_table_reports_block_ends_and_errors_only() {
    let (sender, events) = recorder();
    let voice = VoiceId(7);
    let callback = VoiceCallback::new(voice, || NOW, sender);
    let raw = callback.interface().into_raw();
    let last = without_provenance_mut(usize::MAX);
    // SAFETY: `callback` はこの関数の終わりまで生きている。2 つの束縛の型は同じ表を指す。
    unsafe {
        let table = calls::IXAudio2VoiceCallback::from_raw(raw);
        table.OnVoiceProcessingPassStart(4);
        table.OnBufferStart(null_mut());
        table.OnBufferEnd(null_mut());
        table.OnLoopEnd(null_mut());
        table.OnVoiceProcessingPassEnd();
        table.OnBufferEnd(last);
        table.OnStreamEnd();
        table.OnVoiceError(last, HRESULT(-5));
    }
    let ended = |seq| OutputEvent::BlockEnded {
        voice,
        seq,
        time: NOW,
    };
    assert_eq!(
        *events.lock().unwrap(),
        [
            ended(0),
            ended(usize::MAX as u64),
            OutputEvent::VoiceError { voice, code: -5 },
        ]
    );
}

#[test]
fn engine_table_reports_ticks_only_while_they_are_requested() {
    let (sender, events) = recorder();
    let callback = EngineCallback::new(|| NOW, sender);
    let raw = callback.interface().into_raw();
    // SAFETY: `callback` はこの関数の終わりまで生きている。2 つの束縛の型は同じ表を指す。
    let pass = || unsafe {
        let table = calls::IXAudio2EngineCallback::from_raw(raw);
        table.OnProcessingPassStart();
        table.OnProcessingPassEnd();
    };
    pass();
    assert_eq!(*events.lock().unwrap(), []);
    callback.ticks.store(true, Ordering::Relaxed);
    pass();
    pass();
    callback.ticks.store(false, Ordering::Relaxed);
    pass();
    assert_eq!(
        *events.lock().unwrap(),
        [OutputEvent::Tick { time: NOW }; 2]
    );
}

#[test]
fn engine_table_reports_the_loss_with_its_code() {
    let (sender, events) = recorder();
    let callback = EngineCallback::new(|| NOW, sender);
    let raw = callback.interface().into_raw();
    // SAFETY: `callback` はこの関数の終わりまで生きている。2 つの束縛の型は同じ表を指す。
    unsafe { calls::IXAudio2EngineCallback::from_raw(raw).OnCriticalError(HRESULT(-9)) };
    assert_eq!(*events.lock().unwrap(), [OutputEvent::Lost { code: -9 }]);
}

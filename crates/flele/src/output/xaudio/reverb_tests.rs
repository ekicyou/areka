use std::ffi::c_void;
use std::mem::offset_of;
use std::sync::Mutex;

use windows_core::Interface;

use super::super::effect::tests::{Seen, format, lock, probe, process};
use super::super::tests::{events, has_device, muted_output, play, wait_for_ticks};
use super::super::xapo::{IXAPO, IXAPOParameters};
use super::super::{XaFactory, XaOutput};
use super::*;
use crate::bindings::{IXAudio2_Vtbl, IXAudio2Voice_Vtbl};
use crate::dsp::reverb_preset::tests::PRESETS;
use crate::output::{Output, OutputEvent};
use crate::types::Bus;

const PARAMS: usize = size_of::<XAUDIO2FX_REVERB_PARAMETERS>();

fn bytes(preset: ReverbPreset) -> [u8; PARAMS] {
    // SAFETY: 隙間の無い構造体なので、全部のバイトが初期化されている。
    unsafe { std::mem::transmute(native(preset).0) }
}

/// 束縛に無い操作を、関数の表の `previous` の次から引く。
///
/// # Safety
///
/// `F` は、SDK のヘッダーでその次に並ぶ関数の、本当の型の関数ポインターであること。
unsafe fn next_slot<F: Copy>(interface: &impl Interface, previous: usize) -> F {
    const { assert!(size_of::<F>() == size_of::<usize>()) };
    // SAFETY: COM の物の頭は関数の表の番地で、`previous` の次の欄も表の中に在る。型は呼び手が守る。
    unsafe {
        let table = *interface.as_raw().cast::<*const u8>();
        table.add(previous + size_of::<usize>()).cast::<F>().read()
    }
}

/// 最後に渡した行列。`voice` から `target` への道が無ければ、NaN のまま返る。
fn matrix(voice: &IXAudio2Voice, target: &IXAudio2Voice, sources: u32, outputs: u32) -> Vec<f32> {
    type Get = unsafe extern "system" fn(*mut c_void, *mut c_void, u32, u32, *mut f32);
    let mut matrix = vec![f32::NAN; (sources * outputs) as usize];
    // SAFETY: `xaudio2.h` の `GetOutputMatrix` は `SetOutputMatrix` の次に在り、型も同じ。
    // どちらの voice も壊す前で、`matrix` は書かれる個数の長さ。
    unsafe {
        let get: Get = next_slot(voice, offset_of!(IXAudio2Voice_Vtbl, SetOutputMatrix));
        let (voice, target) = (voice.as_raw(), target.as_raw());
        get(voice, target, sources, outputs, matrix.as_mut_ptr());
    }
    matrix
}

/// 効いている値。渡した値は、次の区切りで効く。
fn parameters(voice: &IXAudio2Voice) -> [u8; PARAMS] {
    type Get = unsafe extern "system" fn(*mut c_void, u32, *mut c_void, u32) -> HRESULT;
    let mut bytes = [0; PARAMS];
    // SAFETY: `xaudio2.h` の `GetEffectParameters` は `SetEffectParameters` の次に在り、型も同じ。
    // `voice` は壊す前で、`bytes` は渡した大きさ。
    unsafe {
        let get: Get = next_slot(voice, offset_of!(IXAudio2Voice_Vtbl, SetEffectParameters));
        get(voice.as_raw(), 0, bytes.as_mut_ptr().cast(), PARAMS as u32)
    }
    .unwrap();
    bytes
}

/// 在るサブミックスの数。
fn submixes(engine: &IXAudio2) -> u32 {
    type Get = unsafe extern "system" fn(*mut c_void, *mut [u32; 16]);
    let mut data = [0; 16];
    // SAFETY: `xaudio2.h` の `GetPerformanceData` は `CommitChanges` の次に在り、型も同じ。
    // `XAUDIO2_PERFORMANCE_DATA` は 1 バイト詰めの 64 バイト。
    unsafe {
        let get: Get = next_slot(engine, offset_of!(IXAudio2_Vtbl, CommitChanges));
        get(engine.as_raw(), &mut data);
    }
    data[11]
}

/// 前左と前右だけを `value` 倍でつなぐ行列。
fn front(sources: u32, outputs: u32, value: f32) -> Vec<f32> {
    match (sources, outputs) {
        (1, 2) => vec![value; 2],
        (2, 1) => vec![value / 2.0; 2],
        _ => (0..sources * outputs)
            .map(|i| {
                if i == 0 || i == sources + 1 {
                    value
                } else {
                    0.0
                }
            })
            .collect(),
    }
}

fn diagonal(channels: u32, value: f32) -> Vec<f32> {
    (0..channels * channels)
        .map(|i| if i % (channels + 1) == 0 { value } else { 0.0 })
        .collect()
}

/// `bus` からマスターへの、元の音の行列と響きの行列。
fn mix(output: &XaOutput, bus: Bus) -> (Vec<f32>, Option<Vec<f32>>) {
    let channels = u32::from(output.format().channels.count);
    let dry = matrix(
        &output.buses[bus as usize].0,
        &output.master.0,
        channels,
        channels,
    );
    let wet = output.reverbs[bus as usize]
        .as_ref()
        .map(|path| matrix(&path.reverb.0, &output.master.0, CHANNELS, channels));
    (dry, wet)
}

fn assert_mix(output: &XaOutput, bus: Bus, dry: f32, wet: f32) {
    let channels = u32::from(output.format().channels.count);
    let expected = (
        diagonal(channels, dry),
        Some(front(CHANNELS, channels, wet)),
    );
    assert_eq!(mix(output, bus), expected);
}

fn peak(seen: &Mutex<Seen>) -> f32 {
    let seen = seen.lock().unwrap();
    seen.last.iter().fold(0.0, |peak, x| x.abs().max(peak))
}

#[test]
fn the_front_channels_go_to_the_reverb_and_back() {
    assert_eq!(to_relay(1), [1.0, 1.0]);
    assert_eq!(to_relay(2), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(to_master(1, 0.5), [0.25, 0.25]);
    assert_eq!(to_master(2, 0.5), [0.5, 0.0, 0.0, 0.5]);
    for channels in [6, 8] {
        assert_eq!(to_relay(channels), front(channels, 2, 1.0));
        assert_eq!(to_master(channels, 0.5), front(2, channels, 0.5));
    }
}

/// OS の加工は、XAudio2 が渡す 16 バイト境界のバッファを前提にしている。
#[repr(align(16))]
struct Aligned([f32; 960]);

/// デバイスを使わず、引いた関数と、手で書いた口と構造体を、OS のリバーブそのもので確かめる。
#[test]
fn the_reverb_of_the_os_is_found_by_name_and_takes_every_preset() {
    let library = Library::open("xaudio2_9.dll").unwrap();
    for preset in PRESETS {
        let unit = create_unit(&library).unwrap();
        let xapo: IXAPO = unit.cast().unwrap();
        let settings: IXAPOParameters = unit.cast().unwrap();
        let wanted = bytes(preset);
        assert_eq!(lock(&xapo, &format(2, 32), 480), HRESULT(0));
        // SAFETY: `wanted` は、渡した大きさだけ読める。OS のリバーブは、固定する前に値を渡すと落ちる。
        unsafe { settings.SetParameters(wanted.as_ptr().cast(), PARAMS as u32) };

        let mut aligned = Aligned([0.0; 960]);
        let samples = &mut aligned.0;
        samples[..2].fill(1.0);
        process(&xapo, samples, 2, 1, true);
        let mut tail = 0.0;
        for _ in 0..10 {
            samples.fill(0.0);
            process(&xapo, samples, 2, 1, true);
            tail = samples.iter().fold(tail, |tail: f32, x| tail.max(x.abs()));
        }
        assert!(tail > 0.0 && tail < 10.0, "{preset:?}: {tail}");

        let mut held = [0; PARAMS];
        // SAFETY: `held` は、渡した大きさだけ書ける。
        unsafe {
            settings.GetParameters(held.as_mut_ptr().cast(), PARAMS as u32);
            xapo.UnlockForProcess();
        }
        assert_eq!(held, wanted, "{preset:?}");
    }
}

#[test]
fn a_real_bus_gets_a_reverb_changes_it_and_loses_it() {
    let Some((mut output, received, _)) = muted_output(false) else {
        return;
    };
    let channels = u32::from(output.format().channels.count);
    let buses = submixes(&output.engine);
    let dry_only = (diagonal(channels, 1.0), None);
    assert_eq!(mix(&output, Bus::Voice), dry_only);
    output.set_bus_reverb(Bus::Voice, None).unwrap();

    output.set_bus_mix(Bus::Voice, 0.5, 0.0);
    output.commit();
    assert_eq!(mix(&output, Bus::Voice), (diagonal(channels, 0.5), None));
    output.set_bus_reverb(Bus::Voice, Some(PRESETS[0])).unwrap();
    assert_eq!(submixes(&output.engine), buses + 2);
    assert_mix(&output, Bus::Voice, 1.0, 0.0);
    assert_eq!(mix(&output, Bus::Effect), dry_only);
    {
        let path = output.reverbs[Bus::Voice as usize].as_ref().unwrap();
        let bus = &output.buses[Bus::Voice as usize].0;
        assert_eq!(
            matrix(bus, &path.relay.0, channels, CHANNELS),
            front(channels, CHANNELS, 1.0)
        );
        assert_eq!(
            matrix(&path.relay.0, &path.reverb.0, CHANNELS, CHANNELS),
            diagonal(CHANNELS, 1.0)
        );
    }

    output.set_bus_mix(Bus::Voice, 0.25, 0.75);
    output.commit();
    assert_mix(&output, Bus::Voice, 0.25, 0.75);

    // 使えない番号の組は断られるので、2 つの大きさが `commit` を待つ組に入ることが分かる。
    let operation_set = std::mem::replace(&mut output.operation_set, u32::MAX);
    output.set_bus_mix(Bus::Voice, 0.5, 0.5);
    output.operation_set = operation_set;
    let failed = received.try_iter().filter_map(|event| match event {
        OutputEvent::Failed { operation, .. } => Some(operation),
        _ => None,
    });
    assert_eq!(
        failed.collect::<Vec<_>>(),
        ["set the dry level of a bus", "set the wet level of a bus"]
    );

    for preset in PRESETS {
        output.set_bus_reverb(Bus::Voice, Some(preset)).unwrap();
        wait_for_ticks(&received);
        let path = output.reverbs[Bus::Voice as usize].as_ref().unwrap();
        assert_eq!(parameters(&path.reverb.0), bytes(preset), "{preset:?}");
    }
    assert_eq!(submixes(&output.engine), buses + 2);
    assert_mix(&output, Bus::Voice, 0.25, 0.75);

    output.set_bus_mix(Bus::Voice, 0.5, 0.0);
    output.commit();
    output.set_bus_reverb(Bus::Voice, None).unwrap();
    assert_eq!(submixes(&output.engine), buses);
    assert_eq!(mix(&output, Bus::Voice), dry_only);
}

#[test]
fn a_real_bus_switches_its_reverb_while_the_engine_is_stopped() {
    let Some((mut output, received, _)) = muted_output(false) else {
        return;
    };
    let channels = u32::from(output.format().channels.count);
    let buses = submixes(&output.engine);
    let assert_no_failure = || {
        let failed = |event| matches!(event, OutputEvent::Failed { .. });
        assert!(!received.try_iter().any(failed));
    };

    output.suspend();
    output.set_bus_reverb(Bus::Voice, Some(PRESETS[0])).unwrap();
    output.set_bus_mix(Bus::Voice, 0.25, 0.75);
    output.commit();
    output.set_bus_mix(Bus::Voice, 0.25, 0.0);
    output.commit();
    output.set_bus_reverb(Bus::Voice, Some(PRESETS[1])).unwrap();
    output.set_bus_mix(Bus::Voice, 0.5, 0.5);
    output.commit();
    assert_no_failure();
    output.resume().unwrap();
    wait_for_ticks(&received);
    assert_eq!(submixes(&output.engine), buses + 2);
    assert_mix(&output, Bus::Voice, 0.5, 0.5);
    let path = output.reverbs[Bus::Voice as usize].as_ref().unwrap();
    assert_eq!(parameters(&path.reverb.0), bytes(PRESETS[1]));

    output.suspend();
    output.set_bus_mix(Bus::Voice, 1.0, 0.0);
    output.commit();
    output.set_bus_reverb(Bus::Voice, None).unwrap();
    assert_no_failure();
    output.resume().unwrap();
    wait_for_ticks(&received);
    assert_no_failure();
    assert_eq!(submixes(&output.engine), buses);
    assert_eq!(mix(&output, Bus::Voice), (diagonal(channels, 1.0), None));
}

/// リバーブの出口を、マスターの代わりに、聞こえない計りへつないで見る。
#[test]
fn a_real_reverb_rings_on_until_it_is_replaced() {
    let Some((mut output, received, _)) = muted_output(false) else {
        return;
    };
    output
        .set_bus_reverb(Bus::Voice, Some(ReverbPreset::Hangar))
        .unwrap();
    let meter = submix(&output.engine, CHANNELS, REVERB_RATE, 4).unwrap();
    let (unit, seen, _) = probe(0.0);
    let path = output.reverbs[Bus::Voice as usize].as_ref().unwrap();
    // SAFETY: どちらの voice も壊す前で、`meter` は道を外した後に壊す。
    unsafe {
        insert(&meter.0, unit, CHANNELS).unwrap();
        route(&path.reverb.0, &[&meter.0]).unwrap();
    }

    let voice = play(&mut output, 0.5);
    for _ in 0..10 {
        wait_for_ticks(&received);
    }
    output.destroy_voice(voice);
    for _ in 0..5 {
        wait_for_ticks(&received);
    }
    let ringing = peak(&seen);
    assert!(ringing > 1e-4, "{ringing}");

    output
        .set_bus_reverb(Bus::Voice, Some(ReverbPreset::Hangar))
        .unwrap();
    wait_for_ticks(&received);
    let replaced = peak(&seen);
    assert!(replaced < ringing / 1000.0, "{ringing} -> {replaced}");

    output.set_bus_reverb(Bus::Voice, None).unwrap();
    drop(meter);
}

#[test]
fn a_real_output_with_reverbs_destroys_every_voice() {
    let (sender, received) = events();
    let mut factory = XaFactory::new(crate::now);
    let assembled = factory.assemble(sender);
    if !has_device(&assembled) {
        return;
    }
    let mut output = assembled.unwrap();
    output.set_master_gain(0.0);
    output.commit();
    output.request_ticks(true);
    wait_for_ticks(&received);
    for bus in [Bus::Voice, Bus::Bgm] {
        output
            .set_bus_reverb(bus, Some(ReverbPreset::Cave))
            .unwrap();
    }
    play(&mut output, 0.05);
    wait_for_ticks(&received);

    // 送り元の残った voice は壊せないので、壊す順を誤ると、エンジンに voice が残る。
    let library = Library::open("xaudio2_9.dll").unwrap();
    let engine = output.engine.clone();
    // 複製したエンジンは出力より長く生きるので、登録した callback も一緒に残す。
    let callback = std::sync::Arc::clone(&output.callback);
    assert_eq!(submixes(&engine), 8);
    drop(output);
    assert_eq!(submixes(&engine), 0);
    drop(engine);
    drop(callback);
    drop(library);
}

#[test]
fn a_real_bus_plays_on_when_its_reverb_cannot_be_made() {
    let Some((mut output, received, _)) = muted_output(false) else {
        return;
    };
    let channels = u32::from(output.format().channels.count);
    let buses = submixes(&output.engine);
    let voice = play(&mut output, 0.05);
    // `Failed` はエンジンを無音の続行に入れるので、響きの失敗では送らない。
    let assert_no_failure = || {
        let failed = |event| matches!(event, OutputEvent::Failed { .. });
        assert!(!received.try_iter().any(failed));
    };
    let check = |output: &mut XaOutput| {
        assert_no_failure();
        assert_eq!(submixes(&output.engine), buses);
        output.set_bus_mix(Bus::Voice, 1.0, 0.0);
        output.commit();
        let played = output.frames_played(voice);
        wait_for_ticks(&received);
        wait_for_ticks(&received);
        assert!(output.frames_played(voice) > played);
        assert_eq!(mix(output, Bus::Voice), (diagonal(channels, 1.0), None));
    };

    let other = Library::open("winmm.dll").unwrap();
    let library = std::mem::replace(&mut output.library, other);
    let missing = output.set_bus_reverb(Bus::Voice, Some(PRESETS[0]));
    assert!(missing.is_err());
    check(&mut output);
    output.library = library;

    // 中継より後に処理される系統は、中継へ送れない。最後の段で失敗する。
    let rate = output.effect_rate.unwrap() as u32;
    let late = submix(&output.engine, channels, rate, 2).unwrap();
    let bus = std::mem::replace(&mut output.buses[Bus::Effect as usize], late);
    drop(bus);
    let refused = output.set_bus_reverb(Bus::Effect, Some(PRESETS[0]));
    assert!(refused.is_err());
    check(&mut output);
    assert_eq!(mix(&output, Bus::Effect), (diagonal(channels, 1.0), None));

    output.set_bus_reverb(Bus::Voice, Some(PRESETS[0])).unwrap();
    assert_mix(&output, Bus::Voice, 1.0, 0.0);
    let other = Library::open("winmm.dll").unwrap();
    let library = std::mem::replace(&mut output.library, other);
    assert!(output.set_bus_reverb(Bus::Voice, Some(PRESETS[1])).is_err());
    output.library = library;
    assert_no_failure();
    wait_for_ticks(&received);
    let path = output.reverbs[Bus::Voice as usize].as_ref().unwrap();
    assert_eq!(parameters(&path.reverb.0), bytes(PRESETS[0]));
}

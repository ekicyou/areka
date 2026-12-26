use super::*;

/// 48,000 Hz の 4,800 フレーム（100 ミリ秒）。
const TENTH: i64 = 1_000_000;

fn spec(sample_rate: u32, ratio: f32) -> VoiceSpec {
    VoiceSpec {
        bus: Bus::Bgm,
        sample_rate,
        channels: 1,
        gain: 1.0,
        matrix: vec![1.0, 1.0],
        ratio,
        effects: Default::default(),
    }
}

fn block(seq: u64, frames: u32) -> Arc<Block> {
    Arc::new(Block {
        seq,
        frames,
        start_frame: 0,
        last: false,
        wraps: false,
        pcm: (0..frames).map(|frame| frame as f32).collect(),
    })
}

/// 始めた voice。ブロックの通し番号は 0 から。
fn playing(output: &mut SilentOutput, spec: &VoiceSpec, blocks: &[u32]) -> VoiceId {
    let voice = output.create_voice(spec).unwrap();
    for (seq, &frames) in blocks.iter().enumerate() {
        output.submit(voice, block(seq as u64, frames), 0).unwrap();
    }
    output.start(voice).unwrap();
    voice
}

fn advance(output: &mut SilentOutput, now: i64) -> Vec<OutputEvent> {
    let mut events = Vec::new();
    output.advance(now, &mut events);
    events
}

fn ended(voice: VoiceId, seq: u64, time: i64) -> OutputEvent {
    OutputEvent::BlockEnded { voice, seq, time }
}

#[test]
fn block_ends_do_not_drift_whatever_the_steps_are() {
    const BLOCKS: u64 = 2_000;
    const FRAMES: u64 = 1_001;
    let start = 7_777_777;
    let expected: Vec<i64> = (1..=BLOCKS)
        .map(|count| start + (count * FRAMES * 10_000_000).div_ceil(44_100) as i64)
        .collect();
    let last = *expected.last().unwrap();

    for step in [i64::MAX, 33_333, 1_234_567] {
        let mut output = SilentOutput::new(start);
        let voice = playing(
            &mut output,
            &spec(44_100, 1.0),
            &[FRAMES as u32; BLOCKS as usize],
        );
        let mut events = Vec::new();
        let mut now = start;
        while now < last {
            now = now.saturating_add(step).min(last);
            output.advance(now, &mut events);
            let elapsed = (now - start) as u64;
            assert_eq!(
                output.frames_played(voice),
                (elapsed * 44_100 / 10_000_000).min(BLOCKS * FRAMES)
            );
        }
        let expected: Vec<_> = (0..)
            .zip(&expected)
            .map(|(seq, &time)| ended(voice, seq, time))
            .collect();
        assert_eq!(events, expected, "step {step}");
    }
}

#[test]
fn ratio_change_in_the_middle_of_a_block_moves_the_end() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800, 4_800]);
    assert_eq!(advance(&mut output, TENTH / 2), []);
    assert_eq!(output.frames_played(voice), 2_400);

    output.set_voice_ratio(voice, 2.0);
    assert_eq!(output.next_deadline(), Some(TENTH * 3 / 4));
    assert_eq!(
        advance(&mut output, TENTH),
        [ended(voice, 0, TENTH * 3 / 4)]
    );
    assert_eq!(output.frames_played(voice), 7_200);

    output.set_voice_ratio(voice, 0.25);
    assert_eq!(advance(&mut output, i64::MAX), [ended(voice, 1, TENTH * 3)]);
    assert_eq!(output.frames_played(voice), 9_600);
}

#[test]
fn initial_ratio_applies_from_the_first_frame() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 4.0), &[4_800]);
    assert_eq!(advance(&mut output, TENTH), [ended(voice, 0, TENTH / 4)]);
}

#[test]
fn pause_keeps_the_position_and_shifts_the_end() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800, 4_800]);
    // 1 フレームの途中で止める。
    advance(&mut output, 300_001);
    output.stop(voice).unwrap();
    assert_eq!(output.next_deadline(), None);
    assert_eq!(advance(&mut output, 5_000_000), []);
    assert_eq!(output.frames_played(voice), 1_440);

    output.start(voice).unwrap();
    let shift = 5_000_000 - 300_001;
    assert_eq!(output.next_deadline(), Some(TENTH + shift));
    assert_eq!(
        advance(&mut output, 50_000_000),
        [
            ended(voice, 0, TENTH + shift),
            ended(voice, 1, 2 * TENTH + shift)
        ]
    );
}

#[test]
fn ratio_and_pause_and_late_advance_combine() {
    let mut output = SilentOutput::new(1_000);
    let voice = playing(&mut output, &spec(44_100, 1.0), &[4_410, 4_410, 4_410]);
    advance(&mut output, 1_000 + 400_000);
    output.set_voice_ratio(voice, 0.5);
    advance(&mut output, 1_000 + 800_000);
    output.stop(voice).unwrap();
    advance(&mut output, 1_000 + 10_000_000);
    output.set_voice_ratio(voice, 1.5);
    output.start(voice).unwrap();
    // 鳴らし終えたのは 60 ミリ秒分。残りは 40・140・240 ミリ秒分を 1.5 倍で鳴らす。
    let resumed = 1_000 + 10_000_000;
    assert_eq!(
        advance(&mut output, i64::MAX),
        [
            ended(voice, 0, resumed + 266_667),
            ended(voice, 1, resumed + 933_334),
            ended(voice, 2, resumed + 1_600_000),
        ]
    );
}

#[test]
fn late_advance_returns_every_event_in_time_order() {
    let mut output = SilentOutput::new(0);
    let slow = playing(&mut output, &spec(48_000, 1.0), &[1_200, 1_200]);
    let fast = playing(&mut output, &spec(48_000, 1.0), &[720, 960]);
    output.request_ticks(true);
    assert_eq!(
        advance(&mut output, 500_000),
        [
            OutputEvent::Tick { time: 100_000 },
            ended(fast, 0, 150_000),
            OutputEvent::Tick { time: 200_000 },
            ended(slow, 0, 250_000),
            OutputEvent::Tick { time: 300_000 },
            ended(fast, 1, 350_000),
            OutputEvent::Tick { time: 400_000 },
            ended(slow, 1, 500_000),
            OutputEvent::Tick { time: 500_000 },
        ]
    );
}

#[test]
fn block_started_in_the_middle_is_shorter() {
    let mut output = SilentOutput::new(0);
    let voice = output.create_voice(&spec(48_000, 1.0)).unwrap();
    output.submit(voice, block(5, 4_800), 3_600).unwrap();
    output.submit(voice, block(6, 4_800), 0).unwrap();
    output.start(voice).unwrap();
    assert_eq!(
        advance(&mut output, 2 * TENTH),
        [ended(voice, 5, 250_000), ended(voice, 6, 1_250_000)]
    );
    assert_eq!(output.frames_played(voice), 6_000);
}

#[test]
fn late_blocks_end_when_they_would_have_ended_in_time() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800]);
    let now = 3 * TENTH + TENTH / 2;
    assert_eq!(advance(&mut output, now), [ended(voice, 0, TENTH)]);
    assert_eq!(output.frames_played(voice), 4_800);
    assert_eq!(output.next_deadline(), None);

    // 進めなかった量は、そのときの速さで数えてある。
    output.set_voice_ratio(voice, 2.0);
    for seq in 1..=3 {
        output.submit(voice, block(seq, 4_800), 0).unwrap();
    }
    let quarter = TENTH / 4;
    assert_eq!(output.next_deadline(), Some(now - 3 * quarter));
    let expected = [
        ended(voice, 1, now - 3 * quarter),
        ended(voice, 2, now - quarter),
    ];
    assert_eq!(advance(&mut output, now), expected);
    assert_eq!(output.frames_played(voice), 16_800);
    assert_eq!(output.next_deadline(), Some(now + quarter));
    assert_eq!(
        advance(&mut output, 4 * TENTH),
        [ended(voice, 3, now + quarter)]
    );

    // 止めている間の分は、取り戻さない。
    output.stop(voice).unwrap();
    assert_eq!(advance(&mut output, 6 * TENTH), []);
    output.start(voice).unwrap();
    output.submit(voice, block(4, 4_800), 0).unwrap();
    assert_eq!(output.next_deadline(), Some(6 * TENTH + quarter));
    assert_eq!(output.frames_played(voice), 19_200);
}

#[test]
fn empty_voice_of_a_device_waits_and_continues_from_the_next_block() {
    let mut output = SilentOutput::new(0);
    output.probe.lock().unwrap().waits = true;
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800]);
    assert_eq!(advance(&mut output, 3 * TENTH), [ended(voice, 0, TENTH)]);
    assert_eq!(output.frames_played(voice), 4_800);
    assert_eq!(output.next_deadline(), None);

    output.submit(voice, block(1, 4_800), 0).unwrap();
    assert_eq!(output.next_deadline(), Some(4 * TENTH));
    assert_eq!(
        advance(&mut output, 5 * TENTH),
        [ended(voice, 1, 4 * TENTH)]
    );
    assert_eq!(output.frames_played(voice), 9_600);
}

#[test]
fn voice_that_is_not_started_does_not_move() {
    let mut output = SilentOutput::new(0);
    let voice = output.create_voice(&spec(48_000, 1.0)).unwrap();
    output.submit(voice, block(0, 4_800), 0).unwrap();
    assert_eq!(output.next_deadline(), None);
    assert_eq!(advance(&mut output, TENTH), []);
    assert_eq!(output.frames_played(voice), 0);
}

#[test]
fn destroyed_voice_returns_no_end_for_its_blocks() {
    let mut output = SilentOutput::new(0);
    let gone = playing(&mut output, &spec(48_000, 1.0), &[4_800, 4_800]);
    let kept = playing(&mut output, &spec(48_000, 1.0), &[9_600]);
    advance(&mut output, TENTH / 2);
    output.destroy_voice(gone);
    assert_eq!(advance(&mut output, 2 * TENTH), [ended(kept, 0, 2 * TENTH)]);
    assert_eq!(output.frames_played(gone), 0);
    assert!(output.start(gone).is_err());
    assert!(output.stop(gone).is_err());
    assert!(output.submit(gone, block(2, 1), 0).is_err());
}

#[test]
fn block_with_nothing_to_play_is_refused() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[]);
    assert!(output.submit(voice, block(0, 0), 0).is_err());
    assert!(output.submit(voice, block(0, 480), 480).is_err());
    assert!(output.submit(voice, block(0, 480), 481).is_err());
    assert_eq!(output.next_deadline(), None);
}

#[test]
fn ticks_come_every_quantum_only_while_requested() {
    let origin = 12_345;
    let mut output = SilentOutput::new(origin);
    assert_eq!(output.format().quantum, 100_000);
    assert_eq!(advance(&mut output, origin + 250_000), []);
    assert_eq!(output.next_deadline(), None);

    output.request_ticks(true);
    assert_eq!(output.next_deadline(), Some(origin + 300_000));
    assert_eq!(advance(&mut output, origin + 299_999), []);
    output.request_ticks(true);
    let tick = |time| OutputEvent::Tick {
        time: origin + time,
    };
    assert_eq!(advance(&mut output, origin + 300_000), [tick(300_000)]);
    assert_eq!(output.next_deadline(), Some(origin + 400_000));
    assert_eq!(
        advance(&mut output, origin + 550_000),
        [tick(400_000), tick(500_000)]
    );

    output.request_ticks(false);
    assert_eq!(output.next_deadline(), None);
    assert_eq!(advance(&mut output, origin + 1_000_000), []);
}

#[test]
fn every_deadline_is_ahead_and_brings_an_event() {
    let mut output = SilentOutput::new(0);
    playing(&mut output, &spec(44_100, 1.003), &[1_001; 20]);
    playing(&mut output, &spec(22_050, 0.777), &[333; 20]);
    output.request_ticks(true);
    let mut now = 0;
    let mut ends = 0;
    while ends < 40 {
        let deadline = output.next_deadline().unwrap();
        assert!(deadline > now);
        assert_eq!(advance(&mut output, deadline - 1), []);
        let events = advance(&mut output, deadline);
        assert!(!events.is_empty());
        for event in events {
            match event {
                OutputEvent::BlockEnded { time, .. } => {
                    assert_eq!(time, deadline);
                    ends += 1;
                }
                other => assert_eq!(other, OutputEvent::Tick { time: deadline }),
            }
        }
        now = deadline;
    }
}

#[test]
fn time_does_not_go_back() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800]);
    advance(&mut output, TENTH / 2);
    assert_eq!(advance(&mut output, 0), []);
    assert_eq!(output.frames_played(voice), 2_400);
    assert_eq!(advance(&mut output, TENTH), [ended(voice, 0, TENTH)]);
}

#[test]
fn suspended_output_stands_still() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800]);
    output.request_ticks(true);
    advance(&mut output, 50_000);
    output.suspend();
    assert_eq!(output.next_deadline(), None);
    assert_eq!(advance(&mut output, TENTH), []);
    assert_eq!(output.frames_played(voice), 240);

    output.resume().unwrap();
    output.request_ticks(false);
    assert_eq!(
        advance(&mut output, 3 * TENTH),
        [ended(voice, 0, 2 * TENTH - 50_000)]
    );
}

#[test]
fn voice_ids_are_not_reused_by_another_output() {
    let first = SilentOutput::new(0).create_voice(&spec(48_000, 1.0));
    let second = SilentOutput::new(0).create_voice(&spec(48_000, 1.0));
    assert_ne!(first.unwrap(), second.unwrap());
}

#[test]
fn delayed_end_leaves_the_frames_ahead_of_the_signal() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800; 3]);
    let probe = output.probe.clone();
    probe.lock().unwrap().delay_ends = true;
    assert_eq!(advance(&mut output, TENTH), []);
    assert_eq!(output.frames_played(voice), 4_800);
    assert_eq!(advance(&mut output, 2 * TENTH), [ended(voice, 0, TENTH)]);

    probe.lock().unwrap().delay_ends = false;
    assert_eq!(
        advance(&mut output, 3 * TENTH),
        [ended(voice, 1, 2 * TENTH), ended(voice, 2, 3 * TENTH)]
    );
}

#[test]
fn delayed_end_of_a_destroyed_voice_is_dropped() {
    let mut output = SilentOutput::new(0);
    let voice = playing(&mut output, &spec(48_000, 1.0), &[4_800]);
    let probe = output.probe.clone();
    probe.lock().unwrap().delay_ends = true;
    advance(&mut output, TENTH);
    output.destroy_voice(voice);
    probe.lock().unwrap().delay_ends = false;
    assert_eq!(advance(&mut output, 2 * TENTH), []);
}

#[test]
fn probe_keeps_operations_and_samples_in_order() {
    let mut output = SilentOutput::new(0);
    let probe = output.probe.clone();
    let spec = VoiceSpec {
        channels: 2,
        ..spec(48_000, 1.0)
    };
    let voice = output.create_voice(&spec).unwrap();
    let stereo = Arc::new(Block {
        seq: 0,
        frames: 3,
        start_frame: 0,
        last: false,
        wraps: false,
        pcm: Box::new([0.0, 1.0, 2.0, 3.0, 4.0, 5.0]),
    });
    output.submit(voice, stereo.clone(), 1).unwrap();
    output.submit(voice, stereo, 0).unwrap();
    output.start(voice).unwrap();
    output.set_voice_gain(voice, 0.5);
    output.set_voice_matrix(voice, &[0.25, 0.75]);
    output.set_voice_ratio(voice, 2.0);
    output.set_bus_gain(Bus::Effect, 0.1);
    output.set_master_gain(0.2);
    output.commit();
    output.block_done(voice, 0);
    output.stop(voice).unwrap();
    output.suspend();
    output.resume().unwrap();
    output.destroy_voice(voice);
    let left = output.create_voice(&spec).unwrap();
    drop(output);

    let probe = probe.lock().unwrap();
    let submit = |skip_frames| Op::Submit {
        voice,
        seq: 0,
        skip_frames,
    };
    let create = |voice| Op::CreateVoice {
        voice,
        spec: spec.clone(),
    };
    assert_eq!(
        probe.ops,
        [
            create(voice),
            submit(1),
            submit(0),
            Op::Start(voice),
            Op::SetVoiceGain { voice, gain: 0.5 },
            Op::SetVoiceMatrix {
                voice,
                matrix: vec![0.25, 0.75]
            },
            Op::SetVoiceRatio { voice, ratio: 2.0 },
            Op::SetBusGain {
                bus: Bus::Effect,
                gain: 0.1
            },
            Op::SetMasterGain(0.2),
            Op::Commit,
            Op::BlockDone { voice, seq: 0 },
            Op::Stop(voice),
            Op::Suspend,
            Op::Resume,
            Op::DestroyVoice(voice),
            create(left),
            Op::DestroyVoice(left),
            Op::DestroyBus(Bus::Bgm),
            Op::DestroyBus(Bus::Voice),
            Op::DestroyBus(Bus::Effect),
            Op::DestroyBus(Bus::Ambient),
            Op::DestroyMaster,
        ]
    );
    assert_eq!(
        probe.samples[&voice],
        [2.0, 3.0, 4.0, 5.0, 0.0, 1.0, 2.0, 3.0, 4.0, 5.0]
    );
}

#[test]
fn probe_records_the_effect_operations() {
    let mut output = SilentOutput::new(0);
    let effects = VoiceEffects {
        preamp: -6.0,
        metered: true,
        ..Default::default()
    };
    let spec = VoiceSpec {
        effects: effects.clone(),
        ..spec(48_000, 1.0)
    };
    let voice = output.create_voice(&spec).unwrap();
    output.set_voice_effects(voice, &effects);
    output
        .set_bus_reverb(Bus::Voice, Some(ReverbPreset::Cave))
        .unwrap();
    output.set_bus_mix(Bus::Voice, 0.75, 0.25);
    output.set_bus_reverb(Bus::Voice, None).unwrap();
    output.set_limiter(false);
    assert_eq!(
        output.probe.lock().unwrap().ops,
        [
            Op::CreateVoice { voice, spec },
            Op::SetVoiceEffects { voice, effects },
            Op::SetBusReverb {
                bus: Bus::Voice,
                preset: Some(ReverbPreset::Cave)
            },
            Op::SetBusMix {
                bus: Bus::Voice,
                dry: 0.75,
                wet: 0.25
            },
            Op::SetBusReverb {
                bus: Bus::Voice,
                preset: None
            },
            Op::SetLimiter(false),
        ]
    );
}

#[test]
fn loudness_is_unknown_unless_the_probe_gives_one() {
    let mut output = SilentOutput::new(0);
    let voice = output.create_voice(&spec(48_000, 1.0)).unwrap();
    assert_eq!(output.loudness(voice), None);
    let measured = Loudness {
        value: 40.0,
        time: 5,
    };
    let probe = output.probe.clone();
    probe.lock().unwrap().loudness.insert(voice, measured);
    assert_eq!(output.loudness(voice), Some(measured));
    output.destroy_voice(voice);
    assert_eq!(output.loudness(voice), None);
}

#[test]
fn probe_can_fail_the_reverb() {
    let mut output = SilentOutput::new(0);
    output.probe.lock().unwrap().fault = Some(Operation::BusReverb);
    let error = output
        .set_bus_reverb(Bus::Bgm, Some(ReverbPreset::Room))
        .unwrap_err();
    assert_eq!(error.code(), DEVICE_INVALIDATED);
    assert_eq!(output.probe.lock().unwrap().ops, []);
}

#[test]
fn failed_sound_effect_still_makes_voices_and_is_reported_once() {
    let mut output = SilentOutput::new(0);
    output.probe.lock().unwrap().fault = Some(Operation::SoundEffect);
    output.create_voice(&spec(48_000, 1.0)).unwrap();
    output.create_voice(&spec(48_000, 1.0)).unwrap();
    assert_eq!(
        advance(&mut output, 0),
        [OutputEvent::EffectOmitted {
            effect: EffectKind::Sound,
            code: DEVICE_INVALIDATED.0,
            kept: false
        }]
    );
    assert_eq!(advance(&mut output, TENTH), []);
}

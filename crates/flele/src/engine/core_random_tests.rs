use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::TryRecvError;

use super::*;
use crate::engine::core_test_support::*;
use crate::output::VoiceId;
use crate::output::silent::Op;
use crate::types::{Ducking, Fade, FadeIn, PlayRequest, SeekTo};

/// 聞こえる大きさを、区切りごとに追う。
#[derive(Default)]
struct Ear {
    seen: usize,
    /// voice ごとの、書いた大きさ・前の区切りで効いていた大きさ（まだ聞こえていなければ `None`）・動いているか。
    voices: BTreeMap<VoiceId, (f32, Option<f32>, bool)>,
    /// 系統（最後はマスター）ごとの、書いた大きさと、前の区切りで効いていた大きさ。
    levels: [(f32, f32); 5],
    buses: BTreeMap<VoiceId, Bus>,
    owners: BTreeMap<VoiceId, SoundId>,
    /// 鳴らし始めたことのある音。
    started: BTreeSet<SoundId>,
    ended: BTreeSet<SoundId>,
    destroyed: BTreeSet<VoiceId>,
    suspended: bool,
}

impl Ear {
    /// 伝言か時刻を 1 つ渡した後に呼ぶ。
    fn listen(&mut self, rig: &mut Rig) {
        for (&id, sound) in &rig.core.sounds {
            if let Some(voice) = sound.voice {
                self.owners.insert(voice, id);
            }
            if let Some((_, end)) = sound.looping {
                assert!(rig.position(id) < end, "{id:?} left the region");
            }
            assert!(sound.queue.len() <= 8, "{id:?} holds too many blocks");
        }
        let mut completed = BTreeSet::new();
        for notice in rig.notices() {
            let Notice::Ended { id, reason, .. } = notice else {
                continue;
            };
            assert!(self.ended.insert(id), "{id:?} ended twice");
            if reason == EndReason::Completed {
                completed.insert(id);
            }
        }
        let ops = rig.ops();
        assert_committed(&ops[self.seen..]);
        for op in &ops[self.seen..] {
            match op {
                Op::CreateVoice { voice, spec } => {
                    self.voices.insert(*voice, (spec.gain, None, false));
                    self.buses.insert(*voice, spec.bus);
                }
                Op::SetVoiceGain { voice, gain } => self.voices.get_mut(voice).unwrap().0 = *gain,
                Op::Suspend | Op::Resume => {
                    let suspend = *op == Op::Suspend;
                    assert_ne!(self.suspended, suspend, "switched twice");
                    self.suspended = suspend;
                    assert!(self.voices.values().all(|voice| !voice.2), "cut");
                }
                Op::Start(voice) => {
                    assert!(!self.suspended, "started on a suspended output");
                    let state = self.voices.get_mut(voice).unwrap();
                    assert!(!state.2, "started twice");
                    // 音の 2 回目からは、voice が替わっていても、無音から上がる。
                    state.1 = (!self.started.insert(self.owners[voice])).then_some(0.0);
                    state.2 = true;
                }
                Op::Stop(voice) => {
                    let state = self.voices.get_mut(voice).unwrap();
                    assert_eq!((state.1, state.2), (Some(0.0), true), "cut by a pause");
                    state.2 = false;
                }
                Op::DestroyVoice(voice) => {
                    assert!(self.destroyed.insert(*voice), "destroyed twice");
                    let (_, heard, running) = self.voices.remove(voice).unwrap();
                    let cut = running && heard != Some(0.0);
                    assert!(!cut || completed.contains(&self.owners[voice]), "cut");
                }
                Op::SetBusGain { bus, gain } => self.levels[*bus as usize].0 = *gain,
                Op::SetMasterGain(gain) => self.levels[4].0 = *gain,
                _ => {}
            }
        }
        self.seen = ops.len();
    }

    /// `from` から `to` までの間に区切りがあれば、書いた値が効く。
    fn pass(&mut self, from: i64, to: i64) {
        let quantum = |time: i64| (time - T0).div_euclid(10 * MS);
        if quantum(from) == quantum(to) {
            return;
        }
        const LIMIT: f32 = 1.0 / 3.0 + 1e-6;
        let mut audible = [false; 5];
        for (voice, (written, heard, running)) in &mut self.voices {
            if !*running {
                continue;
            }
            if let Some(heard) = *heard {
                assert!((heard - *written).abs() <= LIMIT, "{voice:?} jumped");
                audible[self.buses[voice] as usize] |= heard > 0.0;
                audible[4] |= heard > 0.0;
            }
            *heard = Some(*written);
        }
        for ((written, heard), audible) in self.levels.iter_mut().zip(audible) {
            assert!(
                !audible || (*heard - *written).abs() <= LIMIT,
                "a level jumped"
            );
            *heard = *written;
        }
    }
}

/// ボイスが鳴っていれば BGM を下げるはず。
fn voiced(rig: &Rig, ear: &Ear) -> bool {
    let bus = rig.core.buses[Bus::Voice as usize].status;
    let mut sounds = rig.core.sounds.iter();
    !bus.muted
        && bus.volume != 0.0
        && sounds.any(|(id, s)| s.bus == Bus::Voice && !s.paused && ear.started.contains(id))
}

/// `until` まで進める。`late` なら、途中の締め切りに間に合わない。
fn drive(rig: &mut Rig, ear: &mut Ear, until: i64, late: bool) {
    while rig.now < until {
        let from = rig.now;
        let next = rig.core.next_deadline().filter(|_| !late);
        rig.jump_to(next.unwrap_or(until).clamp(from, until));
        ear.pass(from, rig.now);
        ear.listen(rig);
    }
}

/// 5 秒のあいだ何も鳴らさずに置くと、出力が止まり、起きる用が無くなる。
#[track_caller]
fn rest(rig: &mut Rig, ear: &mut Ear, late: bool) {
    drive(rig, ear, rig.now + 5_000 * MS, late);
    // 遅れて起きると、絞りの残りを済ませてから止まる。
    drive(rig, ear, rig.now + 100 * MS, false);
    assert!(ear.suspended && !rig.core.ticking);
    assert_eq!(rig.core.next_deadline(), None);
}

struct Random(u64);

impl Random {
    fn below(&mut self, count: u64) -> u64 {
        // xorshift64
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) % count
    }
}

#[test]
fn random_operations_never_jump_and_end_every_sound_once() {
    const BUSES: [Bus; 4] = [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient];
    let mut lowered = 0;
    let mut rests = 0;
    for seed in 1..=40 {
        let mut random = Random(seed * 0x9E37_79B9);
        let mut rig = Rig::new();
        let mut ear = Ear {
            levels: [(1.0, 1.0); 5],
            ..Ear::default()
        };
        let mut ids = vec![rig.play(PlayRequest::new("a.wav", Bus::Bgm), Audio::new(&[50]))];
        ear.listen(&mut rig);
        let mut seeks = Vec::new();
        let mut ducking = Ducking::default();
        // 最後に鳴り始めたときの深さ。
        let mut depth = None;
        for _ in 0..150 {
            let count = ids.len() as u64;
            let id = ids[(count - 1 - random.below(count.min(4))) as usize];
            let percent = random.below(101) as f32;
            let bus = BUSES[random.below(4) as usize];
            let answer = match random.below(21) {
                0 | 1 => {
                    let mut request = PlayRequest::new("a.wav", bus);
                    request.volume = percent;
                    request.paused = random.below(3) == 0;
                    request.fade_in = (random.below(3) == 0).then_some(FadeIn {
                        duration: 100 * MS,
                        at: rig.now,
                    });
                    let mut audio = Audio::new(&[30, 7, 50]);
                    audio.loops_to = (random.below(2) == 0).then_some(1);
                    audio.delivered = if random.below(3) == 0 { 0 } else { usize::MAX };
                    audio.info.length = (random.below(2) == 0).then_some(870);
                    audio.info.seekable = random.below(8) != 0;
                    audio.seeks_late = random.below(2) == 0;
                    audio.refusal = (random.below(6) == 0).then_some(Error::NotSeekable);
                    ids.push(rig.play(request, audio));
                    Ok(())
                }
                2 => rig.stop(id),
                3 | 4 => rig.pause(id),
                5 | 6 => rig.resume(id),
                7 => rig.set_volume(id, percent),
                8 => {
                    let fade = Fade {
                        target: percent,
                        duration: random.below(150) as i64 * MS,
                        at: rig.now + (random.below(60) as i64 - 30) * MS,
                        stop_at_end: random.below(2) == 0,
                    };
                    rig.fade(id, fade)
                }
                9 => rig.set_rate(id, 50.0 + percent),
                10 => {
                    rig.send(Msg::Command(Command::SetBusVolume(bus, percent)));
                    Ok(())
                }
                11 => {
                    rig.send(Msg::Command(Command::SetBusMuted(bus, percent < 50.0)));
                    Ok(())
                }
                12 => {
                    rig.send(Msg::Command(Command::SetMasterMuted(percent < 30.0)));
                    Ok(())
                }
                13..=15 => {
                    let to = match random.below(3) {
                        0 => SeekTo::Frame(random.below(1_000)),
                        1 => SeekTo::Time(random.below(100) as i64 * MS),
                        _ => SeekTo::TimeDelta((random.below(100) as i64 - 50) * MS),
                    };
                    seeks.push(rig.seek(id, to));
                    Ok(())
                }
                16 => {
                    ducking = Ducking {
                        depth: percent,
                        attack: random.below(100) as i64 * MS,
                        release: random.below(200) as i64 * MS,
                    };
                    rig.send(Msg::Command(Command::SetDucking(ducking)));
                    Ok(())
                }
                17 => {
                    rig.prepare_output();
                    Ok(())
                }
                18 | 19 => {
                    rig.answer_all(id);
                    Ok(())
                }
                _ => {
                    if rig.core.sounds.contains_key(&id) {
                        rig.deliver(id, 2);
                    }
                    Ok(())
                }
            };
            assert!(matches!(answer, Ok(()) | Err(Error::NoSuchSound)));
            ear.listen(&mut rig);
            depth = voiced(&rig, &ear).then(|| depth.unwrap_or(ducking.depth));
            let until = rig.now + random.below(40) as i64 * MS / 2;
            drive(&mut rig, &mut ear, until, random.below(3) == 0);
            depth = depth.filter(|_| voiced(&rig, &ear));
            if random.below(40) == 0 {
                for id in rig.core.sounds.keys().copied().collect::<Vec<_>>() {
                    assert_eq!(rig.pause(id), Ok(()));
                    ear.listen(&mut rig);
                }
                rest(&mut rig, &mut ear, random.below(2) == 0);
                depth = None;
                rests += 1;
            }
        }

        for &id in &ids {
            rig.answer_all(id);
            ear.listen(&mut rig);
            depth = voiced(&rig, &ear).then(|| depth.unwrap_or(ducking.depth));
        }
        let mut audio = Audio::new(&[50]);
        audio.loops_to = Some(0);
        ids.push(rig.play(PlayRequest::new("a.wav", Bus::Bgm), audio));
        ear.listen(&mut rig);
        // 命令が無くなれば、どの値も目標に着いて、合図が止まる。
        let until = rig.now + 1_000 * MS;
        drive(&mut rig, &mut ear, until, false);
        assert!(!rig.core.ticking, "seed {seed}");
        assert!(rig.core.tapering.is_empty(), "seed {seed}");
        let bgm = rig.core.buses[Bus::Bgm as usize].status;
        depth = depth.filter(|_| voiced(&rig, &ear));
        lowered += usize::from(depth.is_some() && !bgm.muted);
        let volume = if bgm.muted { 0.0 } else { bgm.volume };
        let expected = volume / 100.0 * depth.unwrap_or(100.0) / 100.0;
        let written = ear.levels[Bus::Bgm as usize].0;
        assert!(
            (written - expected).abs() < 1e-5,
            "seed {seed}: {written} != {expected}"
        );
        for sound in rig.core.sounds.values().filter(|sound| !sound.paused) {
            if let Some(voice) = sound.voice {
                let written = ear.voices[&voice].0;
                assert_eq!(written, sound.volume.to / 100.0, "seed {seed}");
            }
        }

        for id in rig.core.sounds.keys().copied().collect::<Vec<_>>() {
            assert_eq!(rig.stop(id), Ok(()));
            ear.listen(&mut rig);
        }
        let stopped = rig.now;
        drive(&mut rig, &mut ear, stopped + 100 * MS, false);
        assert_eq!(rig.core.next_deadline(), suspension(stopped), "seed {seed}");
        rest(&mut rig, &mut ear, false);
        assert_eq!(ear.ended.len(), ids.len(), "seed {seed}");
        assert!(ear.voices.is_empty(), "seed {seed}");
        for answer in seeks {
            assert!(answer.try_recv().is_ok(), "no answer, seed {seed}");
            assert_eq!(answer.try_recv(), Err(TryRecvError::Disconnected));
        }
    }
    assert!(lowered > 0 && rests > 0);
}

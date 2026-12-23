use std::collections::{BTreeMap, BTreeSet};
use std::sync::mpsc::{Receiver, TryRecvError};

use log_capture_kit::capture;

use super::*;
use crate::engine::core_test_support::*;
use crate::output::VoiceId;
use crate::output::silent::{Op, Operation};
use crate::types::{Ducking, Fade, FadeIn, PlayRequest, SeekTo};

/// 聞こえる大きさを、区切りごとに追う。
#[derive(Default)]
struct Ear {
    /// 聞いている出力の番号と、その記録を読んだ所と、その区切りの起点。
    output: usize,
    seen: usize,
    origin: i64,
    /// ループせず、シークを頼んでいない音の、前の位置。
    positions: BTreeMap<SoundId, u64>,
    sought: BTreeSet<SoundId>,
    /// 前に見たときの、組み立てた出力の数と、無音の続行か。
    epoch: (usize, bool),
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
    stalled: bool,
    /// 出力を失わずに閉じている。
    closes_cleanly: bool,
    /// 止まった出力の上で進むはずの voice と、そのどれかが居続けている初めの時刻。
    stuck: Option<(i64, BTreeSet<VoiceId>)>,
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
        self.follow_positions(rig);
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
        let attached = rig.outputs.lock().unwrap().attached.clone();
        while self.output < attached.len() {
            let ops = attached[self.output].lock().unwrap().ops.clone();
            self.origin = rig.core.tried_at;
            self.stalled = attached[self.output].lock().unwrap().stalled;
            self.hear(&ops[self.seen..], &completed);
            if ops.last() != Some(&Op::DestroyMaster) {
                self.seen = ops.len();
                assert_eq!(self.output + 1, attached.len(), "an old output is kept");
                break;
            }
            self.output += 1;
            self.seen = 0;
            self.voices.clear();
            self.levels = [(1.0, 1.0); 5];
            self.suspended = false;
        }
        let unused = usize::from(rig.core.returning.is_some());
        let without_device = rig.core.silent || rig.core.is_closed();
        assert_eq!(self.output + unused == attached.len(), without_device);
        // 無音の間に始まった音も、本物の出力へ移ったら 0 から上がる。
        let sounds = rig.core.sounds.iter();
        let started = sounds.filter(|(_, sound)| sound.started);
        self.started.extend(started.map(|(&id, _)| id));
        self.watch(rig);
    }

    /// 止まった出力は、進むはずの同じ voice が 1 秒のあいだ居続ける前に、替えられている。
    fn watch(&mut self, rig: &Rig) {
        let now = rig.now;
        let stalled = !rig.core.silent && rig.probe().lock().unwrap().stalled;
        let sounds = rig.core.sounds.values();
        let moving: BTreeSet<_> = sounds
            .filter(|sound| !sound.queue.is_empty())
            .filter_map(|sound| sound.playing())
            .collect();
        let since = match &self.stuck {
            Some((since, voices)) if !voices.is_disjoint(&moving) => *since,
            _ => now,
        };
        assert!(!stalled || moving.is_empty() || now < since + 1_000 * MS);
        self.stuck = (stalled && !moving.is_empty()).then_some((since, moving));
    }

    /// 失わない限り、位置は戻らない。失ったら、鳴らしていたブロックの頭までしか戻らない。
    fn follow_positions(&mut self, rig: &Rig) {
        let epoch = (rig.outputs.lock().unwrap().attached.len(), rig.core.silent);
        let allowance = if epoch == self.epoch { 0 } else { 500 };
        self.epoch = epoch;
        for (&id, sound) in &rig.core.sounds {
            if sound.looping.is_none() && !self.sought.contains(&id) {
                let position = rig.position(id);
                let last = self.positions.insert(id, position).unwrap_or(0);
                assert!(position + allowance >= last, "{id:?}: {last} -> {position}");
            }
        }
    }

    fn hear(&mut self, ops: &[Op], completed: &BTreeSet<SoundId>) {
        // 失った出力では、効かせる前の値も、鳴っている途中の voice も捨てる。止まった出力の絞りは、
        // 合図が来ないので、時間切れで終わる。
        let lost = ops.last() == Some(&Op::DestroyMaster) && !self.closes_cleanly;
        if !lost {
            assert_committed(ops);
        }
        for op in ops {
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
                    state.1 = match self.owners.get(voice) {
                        Some(&owner) => (!self.started.insert(owner)).then_some(0.0),
                        // 始めた後にすぐ失った voice の持ち主は、分からない。
                        None => None,
                    };
                    state.2 = true;
                }
                Op::Stop(voice) => {
                    let state = self.voices.get_mut(voice).unwrap();
                    let silent = lost || self.stalled || state.1 == Some(0.0);
                    assert!(silent && state.2, "cut by a pause");
                    state.2 = false;
                }
                Op::DestroyVoice(voice) => {
                    assert!(self.destroyed.insert(*voice), "destroyed twice");
                    let (_, heard, running) = self.voices.remove(voice).unwrap();
                    let cut = running && heard != Some(0.0);
                    assert!(
                        lost || self.stalled || !cut || completed.contains(&self.owners[voice]),
                        "cut"
                    );
                }
                Op::SetBusGain { bus, gain } => self.levels[*bus as usize].0 = *gain,
                Op::SetMasterGain(gain) => self.levels[4].0 = *gain,
                _ => {}
            }
        }
    }

    /// `from` から `to` までの間に区切りがあれば、書いた値が効く。
    fn pass(&mut self, from: i64, to: i64) {
        let quantum = |time: i64| (time - self.origin).div_euclid(10 * MS);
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
        // 止まった出力は、遅れて起きても、見つかるはずの時刻に替わっているかを見る。
        let found = ear.stuck.as_ref().map(|(since, _)| since + 1_000 * MS);
        let to = next.unwrap_or(until).min(found.unwrap_or(until));
        rig.jump_to(to.clamp(from, until));
        // 止まったデバイスでは、区切りも進まない。
        if !rig.probe().lock().unwrap().stalled {
            ear.pass(from, rig.now);
        }
        ear.listen(rig);
    }
}

/// 5 秒のあいだ何も鳴らさずに置くと、出力が止まり、起きる用が無くなる。
#[track_caller]
fn rest(rig: &mut Rig, ear: &mut Ear, late: bool) {
    let returning = rig.core.returning.is_some();
    drive(rig, ear, rig.now + 5_000 * MS, late);
    // 遅れて起きると、絞りの残りを済ませてから止まる。
    drive(rig, ear, rig.now + 100 * MS, false);
    if returning {
        // 絞り終えるのを待って据えた出力は、据えてから 5 秒で止まる。
        drive(rig, ear, rig.now + 5_000 * MS, false);
    }
    assert!((ear.suspended || rig.core.silent) && !rig.core.ticking);
    assert_eq!(rig.core.next_deadline(), None);
}

fn attached(rig: &Rig) -> usize {
    rig.outputs.lock().unwrap().attached.len()
}

fn fault(random: &mut Random) -> Option<Operation> {
    const OPERATIONS: [Operation; 5] = [
        Operation::Create,
        Operation::Submit,
        Operation::Start,
        Operation::Stop,
        Operation::Resume,
    ];
    OPERATIONS.get(random.below(8) as usize).copied()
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

/// でたらめな操作の結果に、起きてほしいことが起きた回数。
#[derive(Default)]
struct Seen {
    lowered: usize,
    rests: usize,
    losses: usize,
    returns: usize,
    closed_cleanly: usize,
    closed_by_loss: usize,
    closed_in_assembly: usize,
    closed_in_silence: usize,
    closed_while_seeking: usize,
}

#[test]
fn random_operations_never_jump_and_end_every_sound_once() {
    let mut seen = Seen::default();
    for seed in 1..=60 {
        assert!(!play_logged(seed, &mut seen, false), "seed {seed}");
    }
    assert!(seen.lowered > 0 && seen.rests > 0);
    assert!(seen.losses > 60 && seen.returns > 60);
}

#[test]
fn closing_at_a_random_moment_ends_every_sound_once_and_cleans_up() {
    let mut seen = Seen::default();
    for seed in 1..=1_000 {
        play_logged(seed, &mut seen, true);
    }
    assert!(seen.closed_cleanly > 20 && seen.closed_by_loss > 20);
    assert!(seen.closed_in_assembly > 20 && seen.closed_in_silence > 20);
    assert!(seen.closed_while_seeking > 20);
}

/// 記録も確かめる。失ったと記録したまま終わったら `true`。
fn play_logged(seed: u64, seen: &mut Seen, closes: bool) -> bool {
    let ((), logs) = capture(|| play_randomly(seed, seen, closes));
    assert!(logs.iter().all(|log| log.level != tracing::Level::ERROR));
    let mut silent = false;
    let shown = logs.iter().filter(|log| log.level <= tracing::Level::INFO);
    for log in shown.filter(|log| log.message().contains("output")) {
        let lost = log.message().contains("continuing without sound");
        assert!(lost || log.message().contains("is back"), "{log:?}");
        // 失った記録と戻った記録は、1 行ずつ交互に出る。
        assert_ne!(silent, lost, "seed {seed}");
        silent = lost;
        *(if lost {
            &mut seen.losses
        } else {
            &mut seen.returns
        }) += 1;
    }
    silent
}

fn play_randomly(seed: u64, seen: &mut Seen, closes: bool) {
    const BUSES: [Bus; 4] = [Bus::Bgm, Bus::Voice, Bus::Effect, Bus::Ambient];
    let mut random = Random(seed * 0x9E37_79B9);
    let mut rig = Rig::new();
    let mut ear = Ear {
        levels: [(1.0, 1.0); 5],
        origin: T0,
        ..Ear::default()
    };
    let mut ids = vec![rig.play(PlayRequest::new("a.wav", Bus::Bgm), Audio::new(&[50]))];
    ear.listen(&mut rig);
    let mut seeks = Vec::new();
    let mut ducking = Ducking::default();
    // 最後に鳴り始めたときの深さ。
    let mut depth = None;
    let steps = if closes { random.below(60) } else { 150 };
    for _ in 0..steps {
        let count = ids.len() as u64;
        let id = ids[(count - 1 - random.below(count.min(4))) as usize];
        let percent = random.below(101) as f32;
        let bus = BUSES[random.below(4) as usize];
        let answer = match random.below(27) {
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
                ear.sought.insert(id);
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
            21 | 22 => {
                rig.lose();
                Ok(())
            }
            23 => {
                // どれかの出力から、遅れて届くかもしれない合図。
                let output = random.below(ear.output as u64 + 1) as usize;
                if output < attached(&rig) {
                    rig.emit(output, OutputEvent::Tick { time: rig.now });
                    let code = -1;
                    rig.emit(output, OutputEvent::Lost { code });
                }
                Ok(())
            }
            24 => {
                let mut outputs = rig.outputs.lock().unwrap();
                outputs.fails = random.below(2) == 0;
                outputs.fault = fault(&mut random).filter(|_| percent < 30.0);
                outputs.stalled = random.below(6) == 0;
                outputs.takes = random.below(1_001) as i64 * MS;
                Ok(())
            }
            25 => {
                let probe = rig.probe();
                let mut probe = probe.lock().unwrap();
                probe.fault = fault(&mut random);
                // 黙って止まった出力は、替えるまで動かない。
                probe.stalled |= percent < 30.0;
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
        let wait = random.below(40) as i64 * MS / 2;
        // たまに、組み立てを試す時刻を越えるまで待つ。
        let long = random.below(15) == 0;
        let until = rig.now + if long { 2_100 * MS } else { wait };
        drive(&mut rig, &mut ear, until, random.below(3) == 0);
        depth = depth.filter(|_| voiced(&rig, &ear));
        if random.below(40) == 0 {
            for id in rig.core.sounds.keys().copied().collect::<Vec<_>>() {
                // 前の音を止めた区切りで出力を組み立てると、その間に終わる音がある。
                if rig.core.sounds.contains_key(&id) {
                    assert_eq!(rig.pause(id), Ok(()));
                    ear.listen(&mut rig);
                }
            }
            rest(&mut rig, &mut ear, random.below(2) == 0);
            depth = None;
            seen.rests += 1;
        }
    }

    if closes {
        ids.extend(close_randomly(&mut rig, &mut ear, &mut random, seen));
        assert_eq!(ear.ended.len(), ids.len(), "seed {seed}");
        assert_answered(seeks, seed);
        return;
    }

    let mut outputs = rig.outputs.lock().unwrap();
    (outputs.fails, outputs.fault) = (false, None);
    (outputs.stalled, outputs.takes) = (false, 0);
    drop(outputs);
    let probe = rig.probe();
    probe.lock().unwrap().fault = None;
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
    let until = rig.now + 3_000 * MS;
    drive(&mut rig, &mut ear, until, false);
    assert!(!rig.core.silent, "seed {seed}");
    assert!(!rig.core.ticking, "seed {seed}");
    assert!(rig.core.tapering.is_empty(), "seed {seed}");
    let bgm = rig.core.buses[Bus::Bgm as usize].status;
    depth = depth.filter(|_| voiced(&rig, &ear));
    seen.lowered += usize::from(depth.is_some() && !bgm.muted);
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
    assert_answered(seeks, seed);
}

#[track_caller]
fn assert_answered(seeks: Vec<Receiver<Result<(), Error>>>, seed: u64) {
    for answer in seeks {
        assert!(answer.try_recv().is_ok(), "no answer, seed {seed}");
        assert_eq!(answer.try_recv(), Err(TryRecvError::Disconnected));
    }
}

/// 閉じて、片付けが終わることを確かめる。閉じる前に鳴らした音があれば返す。
fn close_randomly(
    rig: &mut Rig,
    ear: &mut Ear,
    random: &mut Random,
    seen: &mut Seen,
) -> Option<SoundId> {
    let mut added = None;
    let way = random.below(3);
    if way == 0 {
        // 出力を組み立てている間に、閉じる伝言が届く。
        let mut outputs = rig.outputs.lock().unwrap();
        outputs.during.push(Msg::Close(None));
        outputs.takes = random.below(1_001) as i64 * MS;
        drop(outputs);
        rig.lose();
        ear.listen(rig);
        // 鳴らす音が無ければ、組み立ては始まらない。
        if !rig.outputs.lock().unwrap().during.is_empty() {
            let mut audio = Audio::new(&[50]);
            audio.loops_to = Some(0);
            added = Some(rig.play(PlayRequest::new("a.wav", Bus::Bgm), audio));
            ear.listen(rig);
        }
        while !rig.outputs.lock().unwrap().during.is_empty() {
            drive(rig, ear, rig.now + 10 * MS, false);
        }
        seen.closed_in_assembly += 1;
    } else {
        let readers = rig.readers.lock().unwrap();
        let seeking = readers.running.values().any(|r| !r.asked.is_empty());
        drop(readers);
        seen.closed_while_seeking += usize::from(seeking);
        seen.closed_in_silence += usize::from(rig.core.silent);
        ear.closes_cleanly = way == 1 && !rig.core.silent;
        rig.close();
        let tapers = !rig.core.is_closed();
        ear.listen(rig);
        if way == 1 {
            seen.closed_cleanly += usize::from(tapers);
        } else {
            let wait = random.below(30) as i64 * MS;
            drive(rig, ear, rig.now + wait, false);
            seen.closed_by_loss += usize::from(!rig.core.is_closed());
            rig.lose();
            ear.listen(rig);
            assert!(rig.core.is_closed());
        }
    }
    let attempts = rig.outputs.lock().unwrap().attempts.len();
    drive(rig, ear, rig.now + 30 * MS, random.below(2) == 0);
    drive(rig, ear, rig.now + 100 * MS, false);
    assert!(rig.core.is_closed());
    assert_eq!(rig.core.next_deadline(), None);
    assert!(rig.core.sounds.is_empty() && rig.core.tapering.is_empty());
    assert!(rig.readers.lock().unwrap().running.is_empty());
    assert!(ear.voices.is_empty());
    assert_eq!(rig.outputs.lock().unwrap().attempts.len(), attempts);
    added
}

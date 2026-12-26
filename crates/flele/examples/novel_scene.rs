//! ノベルゲームの 1 場面: BGM がボイスの間だけ下がり、最後にフェードアウトするサンプル。

use std::error::Error;
use std::f64::consts::TAU;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::mpsc::{Receiver, channel};
use std::thread::sleep;
use std::time::{Duration, Instant};
use std::{env, fs, io, process};

use flele::{
    Bus, Ducking, EndReason, Fade, Looping, Mixer, Muffle, Notice, Placement, PlayRequest, Reverb,
    ReverbPreset, SeekTo, Snapshot, SoundId,
};
use tracing::info;

const USAGE: &str = "\
usage: novel_scene [--hold | --idle | --switch | --effects]
  (none)    play the scene: BGM, voice over it, BGM back, fade-out
  --hold    play the BGM until Enter is pressed
  --idle    play the scene, then stay open without sound for 30 s
  --switch  pause, resume, seek, change the volume, mute and stop the BGM
  --effects hear placement, reverb, muffling filters and the equalizer one by one";

const TIMEOUT: Duration = Duration::from_secs(10);
const LISTEN: Duration = Duration::from_secs(2);
const SECOND: i64 = 10_000_000;

const RATE: u32 = 48_000;
const BGM_SECONDS: u32 = 6;
/// Whole seconds hold whole periods of whole-number pitches, so the loop has no click of its own.
const BGM_PITCHES: [u32; 3] = [220, 275, 330];
const BGM_LOOP: Looping = Looping::Range {
    start: RATE as u64,
    end: 5 * RATE as u64,
};
const VOICE_SECONDS: u32 = 3;
const VOICE_PITCHES: [u32; 1] = [880];
const BURST_PEAK: f64 = 0.24;
/// The equalizer boost of the effects scene in dB. The bursts are quiet enough not to clip with it.
const BOOST: f32 = 12.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Mode {
    Scene,
    Hold,
    Idle,
    Switch,
    Effects,
}

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(mode) = parse(&args) else {
        eprintln!("{USAGE}");
        return ExitCode::FAILURE;
    };
    // Shows the log of the mixer too, such as a lost audio device.
    tracing_subscriber::fmt()
        .with_timer(tracing_subscriber::fmt::time::uptime())
        .with_ansi(false)
        .init();
    match run(mode) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn parse(args: &[String]) -> Option<Mode> {
    match args {
        [] => Some(Mode::Scene),
        [arg] => match arg.as_str() {
            "--hold" => Some(Mode::Hold),
            "--idle" => Some(Mode::Idle),
            "--switch" => Some(Mode::Switch),
            "--effects" => Some(Mode::Effects),
            _ => None,
        },
        _ => None,
    }
}

/// Writes the tones next to the executable, plays them, and removes them.
fn run(mode: Mode) -> Result<(), Box<dyn Error>> {
    let dir = env::current_exe()?.with_file_name(format!("novel_scene-{}", process::id()));
    fs::create_dir_all(&dir)?;
    info!("tones are written to {} until the end", dir.display());
    let played = play(mode, &dir);
    let removed = fs::remove_dir_all(&dir);
    played?;
    Ok(removed?)
}

fn play(mode: Mode, dir: &Path) -> Result<(), Box<dyn Error>> {
    let bgm = dir.join("bgm.wav");
    let voice = dir.join("voice.wav");
    fs::write(&bgm, wav(&tone(&BGM_PITCHES, BGM_SECONDS, 0.15)))?;
    fs::write(&voice, wav(&tone(&VOICE_PITCHES, VOICE_SECONDS, 0.1)))?;

    let (sender, notices) = channel();
    let mixer = Mixer::open(move |notice| drop(sender.send(notice)))?;
    match mode {
        Mode::Scene => scene(&mixer, &notices, bgm, voice)?,
        Mode::Hold => hold(&mixer, &notices, bgm)?,
        Mode::Idle => {
            scene(&mixer, &notices, bgm, voice)?;
            idle();
        }
        Mode::Switch => switch(&mixer, &notices, bgm)?,
        Mode::Effects => {
            // Bursts have many frequencies and gaps, unlike the tones: each effect is heard in them.
            let path = dir.join("bursts.wav");
            fs::write(&path, wav(&bursts(BGM_SECONDS, BURST_PEAK)))?;
            effects(&mixer, &notices, path)?;
        }
    }
    mixer.close().wait()?;
    info!("closed");
    Ok(())
}

fn scene(
    mixer: &Mixer,
    notices: &Receiver<Notice>,
    bgm: PathBuf,
    voice: PathBuf,
) -> Result<(), Box<dyn Error>> {
    let bgm = start_bgm(mixer, notices, bgm)?;
    info!("1/4 the BGM plays");
    sleep(LISTEN);

    let voice = mixer.play(PlayRequest::new(voice, Bus::Voice))?;
    let depth = Ducking::default().depth;
    let status = wait_for_status(mixer, notices, |status| status.duck <= depth)?;
    info!("2/4 the voice plays, the BGM is down to {}%", status.duck);

    wait_for_end(notices, voice, EndReason::Completed)?;
    let status = wait_for_status(mixer, notices, |status| status.duck >= 100.0)?;
    info!("3/4 the voice ended, the BGM is back to {}%", status.duck);
    sleep(LISTEN);

    let fade = Fade {
        target: 0.0,
        duration: 3 * SECOND,
        at: flele::now(),
        stop_at_end: true,
    };
    mixer.fade(bgm, fade).wait()?;
    info!("4/4 the BGM fades out in 3 s");
    wait_for_end(notices, bgm, EndReason::Stopped)?;
    info!("the scene ended");
    Ok(())
}

fn hold(mixer: &Mixer, notices: &Receiver<Notice>, bgm: PathBuf) -> Result<(), Box<dyn Error>> {
    let bgm = start_bgm(mixer, notices, bgm)?;
    info!("the BGM plays, press Enter to stop");
    io::stdin().read_line(&mut String::new())?;
    mixer.stop(bgm).wait()?;
    wait_for_end(notices, bgm, EndReason::Stopped)?;
    info!("the BGM stopped");
    Ok(())
}

fn idle() {
    info!("idle for 30 s with the mixer open, the audio output stops after 5 s");
    sleep(Duration::from_secs(6));
    info!("the audio output should be stopped now, 24 s left to check it");
    sleep(Duration::from_secs(24));
}

fn switch(mixer: &Mixer, notices: &Receiver<Notice>, bgm: PathBuf) -> Result<(), Box<dyn Error>> {
    let bgm = start_bgm(mixer, notices, bgm)?;
    info!("the BGM plays, a steady tone: listen for clicks at each line below");
    sleep(LISTEN);

    mixer.pause(bgm).wait()?;
    info!("pause");
    sleep(LISTEN);
    mixer.resume(bgm).wait()?;
    info!("resume");
    sleep(LISTEN);
    mixer.seek(bgm, SeekTo::Time(2 * SECOND)).wait()?;
    info!("seek to 2 s");
    sleep(LISTEN);
    mixer.set_volume(bgm, 30.0).wait()?;
    info!("volume 30%");
    sleep(LISTEN);
    mixer.set_volume(bgm, 100.0).wait()?;
    info!("volume 100%");
    sleep(LISTEN);
    mixer.set_bus_muted(Bus::Bgm, true)?;
    info!("mute on");
    sleep(LISTEN);
    mixer.set_bus_muted(Bus::Bgm, false)?;
    info!("mute off");
    sleep(LISTEN);
    mixer.stop(bgm).wait()?;
    info!("stop");
    wait_for_end(notices, bgm, EndReason::Stopped)?;
    sleep(LISTEN);
    Ok(())
}

/// Each step changes one thing. The one before is put back to neutral first.
fn effects(
    mixer: &Mixer,
    notices: &Receiver<Notice>,
    bursts: PathBuf,
) -> Result<(), Box<dyn Error>> {
    let sound = start_bgm(mixer, notices, bursts)?;
    let place = |side, distance| {
        let placement = Placement { side, distance };
        mixer.set_placement(sound, Some(placement)).wait()
    };
    let reverb = |preset| mixer.set_reverb(Bus::Bgm, Some(Reverb { preset, mix: 70.0 }));
    info!("1/11 no effect: remember this sound");
    sleep(LISTEN);

    place(-100.0, 1.0)?;
    info!("2/11 left: only from the left");
    sleep(3 * LISTEN / 2);
    place(100.0, 1.0)?;
    info!("3/11 right: only from the right");
    sleep(3 * LISTEN / 2);
    place(0.0, 4.0)?;
    info!("4/11 far: in front, quieter and duller");
    sleep(3 * LISTEN / 2);
    mixer.set_placement(sound, None).wait()?;

    reverb(ReverbPreset::Cave)?;
    info!("5/11 reverb of a cave: echoes fill the gaps");
    sleep(2 * LISTEN);
    reverb(ReverbPreset::Hangar)?;
    info!("6/11 reverb of a hangar: a different tail in the gaps");
    sleep(2 * LISTEN);
    mixer.set_reverb(Bus::Bgm, None)?;
    info!("7/11 reverb removed: the gaps are silent again");
    sleep(LISTEN);

    let low_pass = Muffle::LowPass { cutoff: 800.0 };
    mixer.set_muffle(sound, Some(low_pass)).wait()?;
    info!("8/11 low-pass at 800 Hz: muffled, the hiss is gone");
    sleep(3 * LISTEN / 2);
    let telephone = Muffle::BandPass {
        low: 300.0,
        high: 3_400.0,
    };
    mixer.set_muffle(sound, Some(telephone)).wait()?;
    info!("9/11 telephone voice, 300 to 3400 Hz: thin, no deep and no high part");
    sleep(3 * LISTEN / 2);
    mixer.set_muffle(sound, None).wait()?;

    // Ten bands from 32 Hz to 16 kHz.
    let mut bass = [0.0; 10];
    bass[..4].fill(BOOST);
    mixer.set_equalizer(sound, &bass).wait()?;
    info!("10/11 equalizer, bass up: a heavier thump");
    sleep(3 * LISTEN / 2);
    let mut treble = [0.0; 10];
    treble[7..].fill(BOOST);
    mixer.set_equalizer(sound, &treble).wait()?;
    info!("11/11 equalizer, treble up: a sharper hiss");
    sleep(3 * LISTEN / 2);

    mixer.stop(sound).wait()?;
    wait_for_end(notices, sound, EndReason::Stopped)?;
    info!("the effects ended");
    Ok(())
}

/// Starts the looping BGM and waits until its file is read.
fn start_bgm(
    mixer: &Mixer,
    notices: &Receiver<Notice>,
    path: PathBuf,
) -> Result<SoundId, Box<dyn Error>> {
    let mut request = PlayRequest::new(path, Bus::Bgm);
    request.looping = BGM_LOOP;
    let id = mixer.play(request)?;
    wait_for_status(mixer, notices, |status| {
        status.sounds.iter().any(|sound| !sound.loading)
    })?;
    Ok(id)
}

/// Reads the status until `done`. No sound may end meanwhile.
fn wait_for_status(
    mixer: &Mixer,
    notices: &Receiver<Notice>,
    done: impl Fn(&Snapshot) -> bool,
) -> Result<Snapshot, Box<dyn Error>> {
    let deadline = Instant::now() + TIMEOUT;
    while Instant::now() < deadline {
        let status = mixer.status().wait()?;
        if done(&status) {
            return Ok(status);
        }
        if let Ok(notice @ Notice::Ended { .. }) = notices.recv_timeout(Duration::from_millis(10)) {
            return Err(format!("a sound ended too early: {notice:?}").into());
        }
    }
    Err("the expected status did not come in time".into())
}

fn wait_for_end(
    notices: &Receiver<Notice>,
    sound: SoundId,
    expected: EndReason,
) -> Result<(), Box<dyn Error>> {
    let deadline = Instant::now() + TIMEOUT;
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        match notices.recv_timeout(left)? {
            Notice::Looped { .. } => {}
            Notice::Ended { id, reason, .. } if id == sound && reason == expected => return Ok(()),
            notice => return Err(format!("unexpected end of a sound: {notice:?}").into()),
        }
    }
}

/// Sine waves with a 50 ms rise and fall. `peak` is the loudest value, 1.0 being full scale.
fn tone(pitches: &[u32], seconds: u32, peak: f64) -> Vec<i16> {
    let last = seconds * RATE - 1;
    let edge = RATE / 20;
    let scale = peak * f64::from(i16::MAX) / pitches.len() as f64;
    (0..=last)
        .map(|n| {
            let time = f64::from(n) / f64::from(RATE);
            let wave: f64 = pitches
                .iter()
                .map(|&pitch| (TAU * f64::from(pitch) * time).sin())
                .sum();
            let envelope = f64::from(n.min(last - n).min(edge)) / f64::from(edge);
            (wave * envelope * scale).round() as i16
        })
        .collect()
}

/// Two short decaying bursts a second, each a 110 Hz buzz with noise, then silence.
/// `peak` is the loudest value, 1.0 being full scale.
fn bursts(seconds: u32, peak: f64) -> Vec<i16> {
    let period = RATE / 2;
    let length = RATE / 5;
    let mut state = 1_u32;
    let wave: Vec<f64> = (0..period)
        .map(|n| {
            if n >= length {
                return 0.0;
            }
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            let noise = f64::from(state) / f64::from(u32::MAX) * 2.0 - 1.0;
            let time = f64::from(n) / f64::from(RATE);
            let buzz: f64 = (1..=60)
                .map(|k| (TAU * 110.0 * f64::from(k) * time).sin() / f64::from(k))
                .sum();
            // 5 ms rise, a decay, and 10 ms to reach zero at the end.
            let rise = f64::from(n.min(RATE / 200)) / f64::from(RATE / 200);
            let fall = f64::from((length - 1 - n).min(RATE / 100)) / f64::from(RATE / 100);
            (buzz + 0.5 * noise) * rise * fall * (-time / 0.06).exp()
        })
        .collect();
    let loudest = wave.iter().fold(0.0_f64, |max, value| max.max(value.abs()));
    let scale = peak * f64::from(i16::MAX) / loudest;
    (0..seconds * RATE)
        .map(|n| (wave[(n % period) as usize] * scale).round() as i16)
        .collect()
}

/// A 16-bit mono wav file.
fn wav(samples: &[i16]) -> Vec<u8> {
    let bytes = samples.len() as u32 * 2;
    let mut file = b"RIFF".to_vec();
    file.extend((36 + bytes).to_le_bytes());
    file.extend(b"WAVEfmt \x10\0\0\0\x01\0\x01\0");
    file.extend(RATE.to_le_bytes());
    file.extend((RATE * 2).to_le_bytes());
    file.extend(b"\x02\0\x10\0data");
    file.extend(bytes.to_le_bytes());
    file.extend(samples.iter().flat_map(|sample| sample.to_le_bytes()));
    file
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tone_has_no_click_of_its_own() {
        let samples = tone(&BGM_PITCHES, BGM_SECONDS, 0.15);
        let Looping::Range { start, end } = BGM_LOOP else {
            panic!("{BGM_LOOP:?}");
        };
        let (start, end) = (start as usize, end as usize);

        assert_eq!(samples.len(), (BGM_SECONDS * RATE) as usize);
        assert_eq!((samples[0], samples[samples.len() - 1]), (0, 0));
        assert_eq!(samples[start..start + 1_000], samples[end..end + 1_000]);
        let loudest = samples.iter().map(|sample| sample.abs()).max().unwrap();
        assert!((3_000..=4_915).contains(&loudest), "{loudest}");
    }

    #[test]
    fn the_bursts_repeat_with_gaps_and_loop_without_a_click() {
        let samples = bursts(BGM_SECONDS, BURST_PEAK);
        let Looping::Range { start, end } = BGM_LOOP else {
            panic!("{BGM_LOOP:?}");
        };
        let (start, end) = (start as usize, end as usize);
        let period = (RATE / 2) as usize;

        assert_eq!(samples.len(), (BGM_SECONDS * RATE) as usize);
        assert_eq!((start % period, end % period), (0, 0));
        assert!(
            samples
                .chunks(period)
                .all(|chunk| chunk == &samples[..period])
        );
        assert_eq!((samples[0], samples[period - 1]), (0, 0));
        // More than half of each period is silent, so tails of a reverb are heard there.
        assert!(
            samples[period * 2 / 5..period]
                .iter()
                .all(|&sample| sample == 0)
        );
        let loudest = samples.iter().map(|sample| sample.abs()).max().unwrap();
        assert!((7_800..=7_900).contains(&loudest), "{loudest}");
        // Room for the largest boost of the equalizer in the scene.
        assert!(f64::from(loudest) * 10_f64.powf(f64::from(BOOST) / 20.0) < 32_767.0);
    }

    #[test]
    fn only_one_known_argument_is_accepted() {
        let parse =
            |args: &[&str]| parse(&args.iter().map(|arg| arg.to_string()).collect::<Vec<_>>());

        assert_eq!(parse(&[]), Some(Mode::Scene));
        assert_eq!(parse(&["--hold"]), Some(Mode::Hold));
        assert_eq!(parse(&["--idle"]), Some(Mode::Idle));
        assert_eq!(parse(&["--switch"]), Some(Mode::Switch));
        assert_eq!(parse(&["--effects"]), Some(Mode::Effects));
        assert_eq!(parse(&["--other"]), None);
        assert_eq!(parse(&["--hold", "--idle"]), None);
    }
}

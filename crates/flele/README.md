# flele

Sound playback for games and desktop mascots on Windows, built on XAudio2. It plays audio files on four buses (BGM, voice, sound effects and ambience) with loops, fades, crossfades and automatic ducking of the BGM under voices. Sounds can be placed to the left, right or far away, equalized, muffled and metered; each bus can have a reverb, and the mix can go through a limiter.

It is made for Windows 11; it has not been tried on Windows 10. It is meant for x64 and arm64, but it has never been run on arm64 hardware (see [what has been checked](#what-has-been-checked)).

It is not on crates.io yet. Until it is, depend on the repository:

```toml
flele = { git = "https://github.com/ekicyou/areka" }
```

## Usage

This plays a looping BGM, speaks one line over it, then fades the BGM out. The file names are placeholders for your own files.

```rust,no_run
use std::sync::mpsc;

use flele::{Bus, Fade, Looping, Mixer, Notice, PlayRequest};

fn main() -> Result<(), flele::Error> {
    let (sender, notices) = mpsc::channel();
    // This function is the "sink". It runs on the mixer's thread, so it only hands the notice over.
    let mixer = Mixer::open(move |notice| {
        let _ = sender.send(notice);
    })?;

    let mut request = PlayRequest::new("bgm.ogg", Bus::Bgm);
    request.looping = Looping::Whole;
    let bgm = mixer.play(request)?;

    // The BGM is lowered while this plays.
    let voice = mixer.play(PlayRequest::new("line01.ogg", Bus::Voice))?;
    for notice in notices.iter() {
        if let Notice::Ended { id, reason, .. } = notice
            && id == voice
        {
            println!("the voice ended: {reason:?}");
            break;
        }
    }

    // Fade to silence in 3 seconds and stop. Times are in units of 100 ns.
    let fade = Fade {
        target: 0.0,
        duration: 30_000_000,
        at: flele::now(),
        stop_at_end: true,
    };
    mixer.fade(bgm, fade).wait()?;
    for notice in notices.iter() {
        if let Notice::Ended { id, .. } = notice
            && id == bgm
        {
            break;
        }
    }

    mixer.close().wait()
}
```

A sample that needs no files of your own (it makes its tones as it runs) is in the repository:

```text
cargo run -p flele --example novel_scene
cargo run -p flele --example novel_scene -- --effects
```

The second line plays placement, reverb, muffling filters and the equalizer one by one.

## Commands, replies and notices

- A `Mixer` can be cloned and used from any thread. No command waits for files or audio. Commands are processed in the order they are sent.
- `play` returns the `SoundId` of the new sound at once. Ids are never reused. Every id gets exactly one `Notice::Ended`, with the time and the reason: `Completed`, `Stopped` or `Failed`. A file that cannot be opened or read is reported this way, not by `play`.
- `Notice::Looped` is sent each time a looping sound goes back to the start of its loop.
- Commands on one sound (`stop`, `pause`, `resume`, `seek`, `set_volume`, `set_rate`, `set_balance`, `fade`, `set_placement`, `set_equalizer`, `set_preamp`, `set_muffle`, `set_metered`, `loudness`) and `status` return a `Reply`. You may drop it. `try_take` returns `None` until the answer has arrived. `wait` blocks until it arrives. Once the answer has been taken, or if the mixer closed without answering, `try_take` returns `Some(Err(Error::Closed))`.
- `close`, or dropping every clone of the `Mixer`, stops all open sounds. Wait for the reply of `close` if you need the notices to be delivered and the device to be released before you go on.

Rules for the sink (the function given to `Mixer::open`):

- Return quickly. No sound processing happens while it runs.
- You may send commands from it, but do not call `Reply::wait` there. If the answer has not arrived, `wait` does not block: it logs an error and returns `Error::Closed`.
- If the sink owns a clone of the `Mixer`, the last clone is never dropped, so call `close` yourself.
- If it panics, the open sounds end without a notice and later commands return `Error::Closed`.

## The four buses

Every sound is on one of `Bus::Bgm`, `Bus::Voice`, `Bus::Effect` or `Bus::Ambient`. Loops, fades, per-sound commands and notices work the same on all of them, and each bus can play many sounds at once. The buses differ in three ways only:

- Each bus has its own volume, mute and [reverb](#effects). The master volume and mute apply on top. A muted sound keeps playing silently.
- While a voice is playing, the BGM is lowered (ducking).
- Sound effects have a limit of their own.

Volumes are 0 to 100 and scale the amplitude (50 is half). The playback rate is 1 to 400 percent and changes the pitch too. The balance is -100 (left only) to 100 (right only). A value out of range is moved to the nearest end and logged. NaN is refused with `Error::InvalidValue`.

**Ducking.** `Ducking::depth` is the level the BGM goes down to, in percent of its normal level: 40 by default, and 100 turns ducking off. It takes 200 ms to go down and 600 ms to come back. `set_ducking` changes all three, from the next time the BGM starts to go down or up. A paused voice does not count, and neither does any voice while the voice bus is muted or at volume 0.

**Limits.**

- At most 32 sound effects play at once, looping ones included. Paused and still loading effects do not count. When a 33rd starts, the oldest effect that does not loop is stopped. If all 32 loop, the new one ends with `Failed` (`FailureKind::Limit`), and `resume` of a paused effect returns `Error::Limit`.
- `resume` of an effect that is still loading returns `Ok` even at the limit. It may then end with `Failed` (`FailureKind::Limit`) when its audio arrives.
- At most 64 sounds are open at once on all buses together, paused and loading ones included. A further one ends with `Failed` (`FailureKind::Limit`).

## Seeking

`seek` takes a sample frame (`SeekTo::Frame`), a time from the start (`SeekTo::Time`) or a difference from the current position (`SeekTo::TimeDelta`). A position outside the audio, or at or after the end of the loop region, is refused with `Error::OutOfRange`. A sound that cannot seek returns `Error::NotSeekable`. The position does not change in either case.

A `TimeDelta` is added to the position at the moment the command is processed. Several of them sent before the earlier ones have answered do not add up. A difference that would go before the start is not moved to 0: it is `Error::OutOfRange`.

## Effects

Placement, equalizer, preamp, muffling and metering belong to one sound. Set them in `PlayRequest::effects` to have them from the first sample, or change them while the sound plays with `set_placement`, `set_equalizer`, `set_preamp`, `set_muffle` and `set_metered`. A new sound of the same file does not inherit them. Pause, seek, loops and a change of device keep them. The reverb (`set_reverb`) belongs to a bus and applies to all its sounds. The limiter (`set_limiter`) applies to the whole mix.

```rust,no_run
use flele::{Bus, Effects, Mixer, Muffle, Placement, PlayRequest, Reverb, ReverbPreset};

fn main() -> Result<(), flele::Error> {
    let mixer = Mixer::open(|_| {})?;
    mixer.set_limiter(true)?;

    // A voice to the right, twice as far as normal, with its loudness measured.
    let mut request = PlayRequest::new("line01.ogg", Bus::Voice);
    request.effects = Effects {
        placement: Some(Placement { side: 60.0, distance: 2.0 }),
        equalizer: vec![0.0, 0.0, -3.0, 0.0, 3.0],
        preamp: -3.0,
        metered: true,
        ..Effects::default()
    };
    let voice = mixer.play(request)?;
    // Ask again and again while it plays, for example once a frame. It is `None` until the file is read.
    if let Some(loudness) = mixer.loudness(voice).wait()? {
        println!("{} at {}", loudness.value, loudness.time);
    }

    // Three alternatives. Behind a wall (a preamp of -6 dB with it sounds farther away).
    mixer.set_muffle(voice, Some(Muffle::LowPass { cutoff: 800.0 })).wait()?;
    mixer.set_preamp(voice, -6.0).wait()?;
    // Under water: a lower cutoff, and a reverb on the whole voice bus.
    mixer.set_muffle(voice, Some(Muffle::LowPass { cutoff: 400.0 })).wait()?;
    mixer.set_reverb(Bus::Voice, Some(Reverb { preset: ReverbPreset::Underwater, mix: 50.0 }))?;
    // On the telephone, without the reverb and the preamp of the others.
    mixer.set_reverb(Bus::Voice, None)?;
    mixer.set_preamp(voice, 0.0).wait()?;
    mixer.set_muffle(voice, Some(Muffle::BandPass { low: 300.0, high: 3400.0 })).wait()?;

    mixer.close().wait()
}
```

| Value | Range |
| --- | --- |
| `Placement::side` | -100 (left) to 100 (right), 0 is straight ahead |
| `Placement::distance` | 0 or more, 1 is the normal distance |
| `Effects::equalizer` | 0, 5, 10, 15 or 31 gains, low band first, each -24 to 24 dB |
| `Effects::preamp` | -24 to 24 dB |
| `Muffle` frequencies | 20 to 20,000 Hz, with `low` below `high` |
| `Reverb::mix` | 0 (the sound only) to 100 (the reverb only) |

A value out of range is moved to the nearest end and logged. NaN is refused with `Error::InvalidValue`. Another number of equalizer gains, or a band-pass with `low` not below `high`, is refused with `Error::InvalidEffect`. A refused command changes nothing.

**Placement.** Turning to one side keeps the level on that side and lowers the other, to silence at -100 and 100. Up to a distance of 1 the sound is not attenuated. Beyond it the amplitude is divided by the distance, and more of the high frequencies are cut the farther it is. A placed sound comes from one point: its left and right channels are averaged first. The balance still applies on top. Only the front left and front right speakers are used; with a mono output, only the distance has an effect.

**Equalizer and muffling.** Five bands are centered on 63, 250, 1,000, 4,000 and 16,000 Hz. Ten go from 32 to 16,000 Hz an octave apart, 15 from 25 to 16,000 Hz two thirds of an octave apart, and 31 from 20 to 20,000 Hz a third of an octave apart. With a preamp of 0, an empty list or all zeros leaves the sound as it is. Frequencies are those you hear, whatever the playback rate. Bands above 45% of the output device's sample rate are left out, and a muffling frequency above that is lowered to it. The cost of the equalizer grows with the number of bands times the number of sounds. A large equalizer change within a short time can make the sound louder for a moment.

**Reverb.** No bus has one at first. The 29 `ReverbPreset`s are the I3DL2 presets. A sound that ends rings on, and its `Notice::Ended` is not delayed by that. Changing only the mix keeps the ringing; changing the preset or removing the reverb drops it. `close` does not wait for it.

**Limiter.** It is off at first. While on, it keeps the mix within full scale (amplitude 1.0) and delays the output by 5 ms.

**Loudness.** `loudness` returns the latest RMS level of a metered sound, 0 to 100 (the loudest channel), measured once per processing period (normally 10 ms), with the time of the measurement on the `flele::now()` clock. It is taken after the equalizer, preamp and muffling, and before placement and all volumes, so turning a sound down does not change it. It is 0 while the sound is paused or silent in a seek. It is `None`, meaning unknown, if the sound is not metered or still loading, if its effects could not be set up, or without an audio device.

If an effect cannot be set up, the sound plays without it and a warning is logged.

## Saving and restoring

`status` returns a `Snapshot`: the open sounds with their position, volume, rate, balance, effects, loop and fade, the buses with their reverbs, the master, the limiter and the current ducking level. `SoundStatus::to_request` turns one sound back into a `PlayRequest`. Note that:

- The request carries the effects of the sound, but not the bus reverbs or the limiter. Restore those with `set_reverb` and `set_limiter`.
- A running fade is not carried over. The request has the volume of the moment, so a sound saved during a fade-in comes back quiet. To continue the fade, ask for it again using `SoundStatus::fade`.
- A seek asked for before the file was opened does not show in the status.
- A sound of unknown length that does not loop, read exactly as it finishes, may end with `Failed` (`FailureKind::OutOfRange`) when played again. Nothing was left to play.

## Formats

| Format | Cargo feature |
| --- | --- |
| WAV (PCM and ADPCM) | `wav` |
| Ogg Vorbis | `vorbis` |
| FLAC | `flac` |
| MP3 | `mp3` |
| WMA | `wma` |
| AAC (AAC-LC, in M4A/MP4 or ADTS files) | `aac` |
| Apple Lossless (ALAC, in M4A/MP4 files) | `alac` |
| AIFF and AIFF-C (PCM, μ-law, A-law) | `aiff` |

All eight features are on by default. To pick only some, turn the default features off:

```toml
flele = { git = "https://github.com/ekicyou/areka", default-features = false, features = ["wav", "vorbis"] }
```

- The format is recognized from the start of the file, not from its extension. A file in a format whose feature is off ends with `Failed` (`FailureKind::Unsupported`), and the message names the feature.
- Not supported: Opus, HE-AAC, MIDI, CAF, MKV/WebM and other formats, AIFF-C with another compression, and Ogg files with more than one stream. See [M4A and AAC](#m4a-and-aac) for the M4A files that are refused.
- Files may have 1 to 8 channels (AAC: 1 or 2, ALAC: 1 to 6) and a sample rate of 1,000 to 200,000 Hz. More than two channels are mixed down to front left and front right.
- Files are read while they play.

**Loops.** `Looping::Whole` repeats the whole file. `Looping::Range` plays from the start position to the end of the region, then repeats the region. Its numbers are sample frames at the file's own sample rate (one frame covers all channels), and the end is not included. `Looping::FromTags` takes the region from the `LOOPSTART` and `LOOPLENGTH` (or `LOOPEND`) comments of an Ogg Vorbis or FLAC file, and loops the whole file if they are missing or unusable. `FromTags` reads no loop region from WMA, AAC, ALAC and AIFF files, so they loop as a whole.

**MP3 positions.** If the file records how many samples the encoder added (the LAME tag does), positions and the length leave them out. If it does not, position 0 is the first decoded sample and the length is unknown.

### WMA

WMA is decoded by Windows (Media Foundation). On the N editions of Windows, WMA files, and only those, end with `Failed` until the Media Feature Pack is installed.

- Position 0 is the first decoded sample, counted at the file's sample rate. The length is unknown, also in `status`.
- What the encoder added at the end is not removed, so a loop of the whole file may have a little extra sound at the join.
- Files with DRM are not read, and neither are files with video or with two or more audio streams.
- Windows Media Audio Standard, Professional and Voice have been checked to play. Lossless has not been checked. No kind is refused just for being that kind, if Windows can decode it.
- In a long file, a seek or a loop that goes to a position far from the start may leave a gap if the file is neither Standard nor Professional, if its header records no duration, or if it is a Standard or Professional file whose audio starts late.

### M4A and AAC

M4A (including `.m4r` ringtones and voice memos), ADTS (`.aac`, also with an ID3 tag in front) and AIFF files are read without Media Foundation.

**Refused**, ending with `Failed` (`FailureKind::Unsupported`):

- files with DRM, such as `.m4p` files and Apple Music downloads;
- HE-AAC, when it can be told apart;
- AAC with 3 or more channels, and ALAC with 7 or more;
- MP4 files with a video track, with two or more audio tracks, or with audio that is neither AAC nor ALAC;
- MP4 files whose audio track does not count time in samples (its time scale is not the sample rate).

Chapter names are ignored. Chapter images depend on their kind: a track marked as video (such as MPEG-4 or H.264) gets the file refused, while others (such as JPEG) are skipped and the audio plays.

**HE-AAC that does not say so** in its header may play with the high frequencies missing. ADTS headers never say so.

**Positions** are sample frames at the file's own sample rate. In an M4A file whose `iTunSMPB` value (written by iTunes and by Voice Memos on the iPhone) agrees with the length of the file, the samples the encoder added before and after the audio are not played, and positions and the length leave them out. Otherwise position 0 is the first decoded sample; edit lists are not read. So an AAC file without a usable `iTunSMPB`, including every ADTS file, keeps that padding at its start, at its end and at the join of a loop.

**The length is unknown** for ADTS files and for fragmented MP4 files.

**Cut files.** An ADTS file cut exactly between two frames, or inside the 7-byte header of the next frame, cannot be told from a whole one: it ends with `Completed`. So does a fragmented MP4 file that is cut off. An MP4 file that keeps its first fragment in its header (`moov`) plays only that fragment and ends with `Completed`.

## Tags

`read_tags` reads the tags of a song without playing it. It needs no `Mixer`. It reads in the calling thread, which waits until the file has been read and closed, so keep it off threads that must not block.

```rust,no_run
fn main() -> Result<(), flele::OpenError> {
    let tags = flele::read_tags("song.m4a")?;
    let title = tags.title.as_deref().unwrap_or("(no title)");
    let artist = tags.artist.as_deref().unwrap_or("(unknown artist)");
    println!("{title} / {artist}");
    if let Some(artwork) = tags.artwork {
        println!("{} bytes of {:?}", artwork.data.len(), artwork.media_type);
    }
    Ok(())
}
```

Each item is `None` unless the file has it:

| `Tags` field | FLAC, Ogg Vorbis | M4A | ID3v2 (MP3, ADTS, AIFF) | ID3v1 | WAV, WMA |
| --- | --- | --- | --- | --- | --- |
| `title` | yes | yes | yes | yes | no |
| `artist` | yes | yes | yes | yes | no |
| `album_artist` | yes | yes | yes | no | no |
| `album` | yes | yes | yes | yes | no |
| `genre` | yes | yes | yes | yes | no |
| `year` | yes | yes | yes | yes | no |
| `track` | yes | yes | yes | ID3v1.1 | no |
| `artwork` | yes | yes | yes | no | no |

- Several artists, album artists or genres are joined with `; `. `year` is the first four digits of a date, and `track` leaves out the total (`3/12` is 3).
- `artwork` is the picture marked as the front cover, or else the first picture. Empty pictures and links to pictures are passed over.
- An ID3v1 tag at the end of a file is read only with the `mp3` feature.
- ID3 tags written in Shift_JIS are not decoded: the garbled items are `None`. Some text, such as half-width katakana only, and possibly EUC-JP, can come back garbled instead.
- In an ID3v2.4 frame with several genres, a genre given as a number stays a number (`Rock; 17`).
- A file that cannot be opened, or whose format flele refuses (including one whose feature is off), is an `OpenError`. WMA is the exception: with the `wma` feature on, any file that starts like WMA gives no items.
- From damaged tags you get what could still be read. A broken tag length is worse in FLAC and Ogg Vorbis: a FLAC file then cannot be opened at all, for tags or for playing, and an Ogg Vorbis file gives no items.

## What has been checked

- On an x64 Windows machine, AAC (M4A and ADTS), ALAC and AIFF test files played to the end through XAudio2. This was judged from the notices and the measured loudness, not by ear.
- Three real files were tried on the same machine: an AAC song and an ALAC recording made by iTunes, and an AAC voice memo made on an iPhone. Each played from its start, played to its end after a seek, and looped as a whole through XAudio2. Their decoded samples matched FFmpeg's from the first frame to the last, with nothing missing or added at the join of the loop, and so did their tags. The two AAC files have an `iTunSMPB` value. Songs bought from the iTunes Store have not been tried.
- arm64 has only been checked with `cargo check`, never run.
- The N editions of Windows and Windows 10 have not been tried.

## Time

All times and durations are `i64` counts of 100 ns. `flele::now()` returns the same value as `dola::now()` from the [dola](https://crates.io/crates/dola) crate. The clock does not advance while the machine sleeps.

A fade takes the time it starts at (`at`). If that time is in the past, the fade is treated as already running. If it is in the future, the volume holds until then. To crossfade, fade the old sound out with `Mixer::fade` and start the new one with `PlayRequest::fade_in`, both with the same `at` and `duration`.

The time in `Notice::Ended` depends on the reason. For `Completed`, it is when the audio engine finished the sound, to within one processing period (normally 10 ms); the delay until it is heard from the speaker is not added. For `Stopped`, it is when the sound was stopped, or the end of the fade that stopped it. For `Failed`, it is when the failure was noticed.

## Without an audio device

A missing or lost audio device is not an error. The mixer carries on in silence: positions, fades, ducking and notices advance in real time, and one warning is logged through `tracing`. While there is a sound to play, it tries the device again every 2 seconds. Effect commands work as usual, and `loudness` returns `None`. When a device is back, the sounds that have not ended are heard again from where they have got to, with their effects. Playback follows the Windows default output device.

## The output stops when there is no sound

The audio device is not opened until the first `play` or `prepare_output`. After 5 seconds with nothing to play (paused sounds do not count, and are kept), and once any reverb has finished ringing, the mixer stops the XAudio2 engine, so that it does not keep an audio stream running while idle. It starts again on the next `play` or `resume`.

**The first sound of each `Mixer` is late** by the time it takes to open the device: about 0.4 to 0.7 seconds on the development machine. Call `prepare_output` early to avoid that. Playing with `PlayRequest::paused` also opens the device, reads the start of the file and waits for `resume`.

## License

[MIT](https://github.com/ekicyou/areka/blob/main/LICENSE-MIT). WAV, Ogg Vorbis, FLAC, MP3, AAC, ALAC and AIFF are read with [symphonia](https://crates.io/crates/symphonia), which is licensed under MPL-2.0. WMA is read with the Media Foundation of Windows.

The reverb presets and their conversion (`src/dsp/reverb_preset.rs`) are rewritten in Rust, with changes, from [FAudio](https://github.com/FNA-XNA/FAudio), Copyright (c) 2011-2024 Ethan Lee, Luigi Auriemma, and the MonoGame Team, under the zlib license. The full notice is at the top of that file. The license of this crate is therefore `MIT AND Zlib`.

## Name

### About the name
The name *flele* (read "fururu") is a homage to **FLELE**, a music-player ghost for the Japanese desktop-mascot platform Ukagaka. Only the name is borrowed: this crate contains no images, shells, text or code from FLELE. This crate is not affiliated with, or endorsed by, the original author of FLELE or the [YAYA-shiori project](https://github.com/YAYA-shiori/flele_aya), which now distributes it.

### 名前について
flele（ふるる）の名前は、伺かの音楽プレイヤーのゴースト「**FLELE**」へのオマージュです。借りたのは名前だけで、FLELE の画像・シェル・文章・コードは含みません。このクレートは、FLELE の原作者とも、今 FLELE を配っている [YAYA-shiori project](https://github.com/YAYA-shiori/flele_aya) とも関係がなく、どちらの公認も受けていません。

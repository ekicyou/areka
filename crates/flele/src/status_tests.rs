use super::*;
use crate::effects::{Muffle, Placement};

#[test]
fn bus_starts_full_and_unmuted() {
    assert_eq!(
        BusStatus::default(),
        BusStatus {
            volume: 100.0,
            muted: false
        }
    );
}

fn effects() -> Effects {
    Effects {
        placement: Some(Placement {
            side: -30.0,
            distance: 4.0,
        }),
        equalizer: vec![3.0; 10],
        preamp: 2.0,
        muffle: Some(Muffle::BandPass {
            low: 300.0,
            high: 3_400.0,
        }),
        metered: true,
    }
}

fn status() -> SoundStatus {
    SoundStatus {
        id: SoundId(1),
        bus: Bus::Ambient,
        path: "rain.ogg".into(),
        loading: false,
        paused: false,
        sample_rate: Some(44_100),
        position: Position::Frame(500),
        length: Some(1_000),
        volume: 40.0,
        rate: 150.0,
        balance: -20.0,
        effects: effects(),
        looping: Looping::Range {
            start: 100,
            end: 900,
        },
        fade: None,
    }
}

#[test]
fn the_request_carries_what_was_read() {
    let expected = PlayRequest {
        volume: 40.0,
        rate: 150.0,
        balance: -20.0,
        effects: effects(),
        start: Position::Frame(500),
        looping: Looping::Range {
            start: 100,
            end: 900,
        },
        ..PlayRequest::new("rain.ogg", Bus::Ambient)
    };
    assert_eq!(status().to_request(), expected);
}

#[test]
fn a_paused_sound_is_requested_paused_and_a_fade_is_not_carried() {
    let request = SoundStatus {
        paused: true,
        fade: Some(FadeStatus {
            target: 0.0,
            end: 9,
            stop_at_end: true,
        }),
        ..status()
    }
    .to_request();
    assert!(request.paused);
    assert_eq!(request.fade_in, None);
    assert_eq!(request.volume, 40.0);
}

#[test]
fn an_unopened_sound_is_requested_as_it_was() {
    for (position, looping) in [
        (Position::Frame(700), Looping::Whole),
        (Position::Time(9), Looping::FromTags),
    ] {
        let request = SoundStatus {
            loading: true,
            sample_rate: None,
            position,
            length: None,
            looping,
            ..status()
        }
        .to_request();
        assert_eq!((request.start, request.looping), (position, looping));
    }
}

#[test]
fn a_position_at_the_end_is_brought_inside_the_audio() {
    for (position, length, start) in [
        (1_000, Some(1_000), 999),
        (999, Some(1_000), 999),
        (0, Some(0), 0),
        (5_000, None, 5_000),
    ] {
        let request = SoundStatus {
            position: Position::Frame(position),
            length,
            looping: Looping::Off,
            ..status()
        }
        .to_request();
        assert_eq!(
            request.start,
            Position::Frame(start),
            "{position} {length:?}"
        );
    }
}

#[test]
fn the_end_of_an_unmeasured_loop_is_kept() {
    let whole = Looping::Range {
        start: 0,
        end: u64::MAX,
    };
    let request = SoundStatus {
        length: None,
        looping: whole,
        ..status()
    }
    .to_request();
    assert_eq!(request.looping, whole);
}

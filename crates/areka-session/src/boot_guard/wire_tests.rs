use super::*;

fn id() -> RequestId {
    RequestId::new(0x0403_0201, Duration::from_nanos(0x1817_1615_1413_1211))
}

fn empty() -> BootAsk {
    BootAsk {
        id: id(),
        ghost: None,
        archives: Vec::new(),
        call_ghost: false,
        delete_source: false,
    }
}

fn full() -> BootAsk {
    BootAsk {
        ghost: Some(GhostPoint::Name("emo2".into())),
        archives: vec![r"C:\a\一.nar".into(), r"C:\a\b.nar".into()],
        call_ghost: true,
        delete_source: true,
        ..empty()
    }
}

/// 対にならないサロゲートを含むパス。
fn lone_surrogate_path() -> PathBuf {
    OsString::from_wide(&[0x43, 0x3a, 0x5c, 0xd800, 0x61, 0xdc00]).into()
}

fn body(ask: &BootAsk) -> Vec<u8> {
    encode(ask).unwrap().split_off(HEAD_LEN)
}

fn head(frame: &[u8]) -> Head {
    read_head(frame[..HEAD_LEN].try_into().unwrap()).unwrap()
}

#[test]
fn asks_survive_the_round_trip() {
    for ask in [
        empty(),
        full(),
        BootAsk {
            ghost: Some(GhostPoint::Name(String::new())),
            call_ghost: true,
            ..empty()
        },
        BootAsk {
            ghost: Some(GhostPoint::Name("窓際のぱすたさん🍝".into())),
            delete_source: true,
            ..empty()
        },
        BootAsk {
            ghost: Some(GhostPoint::Path(r"C:\ghost\emo2".into())),
            ..empty()
        },
        BootAsk {
            ghost: Some(GhostPoint::Path(lone_surrogate_path())),
            archives: vec![lone_surrogate_path(), PathBuf::new()],
            ..empty()
        },
    ] {
        let frame = encode(&ask).unwrap();
        let head = head(&frame);
        assert_eq!((head.version, head.kind), (VERSION, KIND_REQUEST));
        assert_eq!(head.body_len as usize, frame.len() - HEAD_LEN);
        assert_eq!(decode(&frame[HEAD_LEN..]), Ok(ask));
    }
}

#[test]
fn the_request_bytes_are_fixed_by_value() {
    let ask = BootAsk {
        ghost: Some(GhostPoint::Name("e".into())),
        archives: vec!["一".into()],
        delete_source: true,
        ..empty()
    };
    #[rustfmt::skip]
    let expected = [
        b'A', b'R', b'K', b'B', 1, 0, 0x01, 0x00, 37, 0, 0, 0,
        0x01, 0x02, 0x03, 0x04, 0, 0, 0, 0,
        0x11, 0x12, 0x13, 0x14, 0x15, 0x16, 0x17, 0x18,
        2, 0, 0, 0,
        1, 1, 0, 0, 0, b'e', 0,
        1, 0, 0, 0, 1, 0, 0, 0, 0x00, 0x4e,
    ];
    assert_eq!(encode(&ask).unwrap(), expected);

    let path = BootAsk {
        ghost: Some(GhostPoint::Path("e".into())),
        call_ghost: true,
        ..empty()
    };
    assert_eq!(
        body(&path)[16..],
        [1, 0, 0, 0, 2, 1, 0, 0, 0, b'e', 0, 0, 0, 0, 0]
    );
}

#[test]
fn the_answer_bytes_are_fixed_by_value() {
    for (word, low) in [
        (AnswerWord::Accepted, 1),
        (AnswerWord::Closing, 2),
        (AnswerWord::VersionMismatch, 3),
        (AnswerWord::TooLong, 4),
        (AnswerWord::Malformed, 5),
        (AnswerWord::NotPicked, 6),
    ] {
        let bytes = answer_head(word);
        assert_eq!(bytes, [b'A', b'R', b'K', b'B', 1, 0, low, 1, 0, 0, 0, 0]);
        assert_eq!(head(&bytes).answer(), Some(word));
    }
}

#[test]
fn a_head_of_another_version_is_still_read() {
    let bytes = [b'A', b'R', b'K', b'B', 2, 1, 0x07, 0x01, 4, 3, 2, 1];
    let head = read_head(bytes).unwrap();
    assert_eq!(head.version, 0x0102);
    assert_eq!(head.kind, 0x0107);
    assert_eq!(head.body_len, 0x0102_0304);
    assert_eq!(head.answer(), None);
}

#[test]
fn a_request_is_not_an_answer() {
    assert_eq!(head(&encode(&empty()).unwrap()).answer(), None);
}

#[test]
fn a_head_with_another_mark_is_refused() {
    for at in 0..4 {
        let mut bytes = answer_head(AnswerWord::Accepted);
        bytes[at] ^= 0x20;
        assert!(read_head(bytes).is_none(), "{at}");
    }
}

#[test]
fn the_request_id_keeps_the_low_64_bits_of_the_time() {
    let nanos = |secs| Duration::from_secs(secs).as_nanos();
    let secs = 20_000_000_000;
    assert!(nanos(secs) > u128::from(u64::MAX));

    let RequestId(bytes) = RequestId::new(7, Duration::from_secs(secs));
    assert_eq!(bytes[..8], [7, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!(bytes[8..], nanos(secs).to_le_bytes()[..8]);
}

#[test]
fn a_body_cut_at_any_length_is_refused() {
    let path = BootAsk {
        ghost: Some(GhostPoint::Path(lone_surrogate_path())),
        ..full()
    };
    for ask in [empty(), full(), path] {
        let body = body(&ask);
        for len in 0..body.len() {
            assert!(decode(&body[..len]).is_err(), "{len}");
        }
    }
}

#[test]
fn leftover_bytes_are_refused() {
    for ask in [empty(), full()] {
        let mut body = body(&ask);
        body.push(0);
        assert!(decode(&body).is_err());
    }
}

#[test]
fn unknown_flags_are_refused() {
    for bit in 2..32 {
        let mut body = body(&full());
        body[16..20].copy_from_slice(&(3 | 1u32 << bit).to_le_bytes());
        assert!(decode(&body).is_err(), "{bit}");
    }
}

#[test]
fn an_unknown_ghost_kind_is_refused() {
    for kind in 3..=u8::MAX {
        let mut body = body(&full());
        body[20] = kind;
        assert!(decode(&body).is_err(), "{kind}");
    }
}

#[test]
fn a_name_with_a_lone_surrogate_is_refused() {
    let mut body = body(&full());
    body[25..27].copy_from_slice(&0xd800_u16.to_le_bytes());
    assert!(decode(&body).is_err());
}

#[test]
fn counts_beyond_the_rest_are_refused_without_reserving() {
    let archives_at = body(&empty()).len() - 4;
    // 名前の単位の数・NAR の数・NAR の 1 つ目の単位の数。
    for (ask, at) in [
        (full(), 21),
        (empty(), archives_at),
        (
            BootAsk {
                archives: vec!["a".into()],
                ..empty()
            },
            archives_at + 4,
        ),
    ] {
        let good = body(&ask);
        for count in [1 << 20, 0x4000_0001, 0x8000_0001, u32::MAX] {
            let mut body = good.clone();
            body[at..at + 4].copy_from_slice(&count.to_le_bytes());
            assert!(decode(&body).is_err(), "{at} {count}");
        }
    }
}

#[test]
fn a_body_over_the_limit_returns_its_length() {
    // 本文の長さは必ず奇数なので、収まる最大は上限より 1 バイト短い。
    let fixed = body(&empty()).len() + 4;
    let ask = |units: usize| BootAsk {
        archives: vec!["a".repeat(units).into()],
        ..empty()
    };
    let units = (MAX_BODY - fixed) / 2;

    let fits = encode(&ask(units)).unwrap();
    assert_eq!(fits.len() - HEAD_LEN, MAX_BODY - 1);
    assert_eq!(decode(&fits[HEAD_LEN..]), Ok(ask(units)));
    assert_eq!(encode(&ask(units + 1)), Err(MAX_BODY + 1));
}

#[test]
fn the_limit_is_one_mebibyte() {
    assert_eq!(MAX_BODY, 1_048_576);
}

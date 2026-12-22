use super::Fit;

/// 元の 4 隅（左上・右上・左下・右下）が写る先。
fn corners(to: (u32, u32), flip: (bool, bool)) -> [(f32, f32); 4] {
    let m = Fit {
        from: (40, 20),
        to,
        flip,
    }
    .matrix();
    [(0.0, 0.0), (40.0, 0.0), (0.0, 20.0), (40.0, 20.0)].map(|p| m.map(p))
}

#[test]
fn matrix_maps_corners_to_drawn_rect() {
    assert_eq!(
        corners((80, 60), (false, false)),
        [(0.0, 0.0), (80.0, 0.0), (0.0, 60.0), (80.0, 60.0)]
    );
    assert_eq!(
        corners((10, 5), (false, false)),
        [(0.0, 0.0), (10.0, 0.0), (0.0, 5.0), (10.0, 5.0)]
    );
    assert_eq!(
        corners((80, 10), (true, false)),
        [(80.0, 0.0), (0.0, 0.0), (80.0, 10.0), (0.0, 10.0)]
    );
    assert_eq!(
        corners((20, 40), (false, true)),
        [(0.0, 40.0), (20.0, 40.0), (0.0, 0.0), (20.0, 0.0)]
    );
    assert_eq!(
        corners((40, 20), (true, true)),
        [(40.0, 20.0), (0.0, 20.0), (40.0, 0.0), (0.0, 0.0)]
    );
}

#[test]
fn shrinks_when_either_axis_gets_smaller() {
    let shrinks = |to| {
        Fit {
            from: (40, 20),
            to,
            flip: (true, true),
        }
        .shrinks()
    };
    assert!(shrinks((39, 20)));
    assert!(shrinks((40, 19)));
    assert!(shrinks((80, 10)));
    assert!(!shrinks((40, 20)));
    assert!(!shrinks((80, 60)));
}

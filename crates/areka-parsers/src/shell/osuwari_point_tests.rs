use super::{DefRef, OsuwariPoint, PointHost, ShellIssue, parse_all};

fn point(x: Option<i32>, y: Option<i32>) -> OsuwariPoint {
    OsuwariPoint { x, y }
}

fn entry(host: PointHost, x: Option<i32>, y: Option<i32>) -> DefRef {
    DefRef::OsuwariPoint {
        host,
        point: point(x, y),
    }
}

/// 点は持ち主つきで、そのブレスの項目の直後に登場順で並ぶ。書かれていないブレスには積まない。
#[test]
fn point_follows_its_brace_in_appearance_order() {
    let text = parse_all(
        "surface0\n{\npoint.osuwaripos.x,10\npoint.osuwaripos.y,-20\n}\n\
         surface1\n{\n}\n\
         surface.append0-1\n{\npoint.osuwaripos.y,30\n}\n",
    );
    assert_eq!(
        text.shell.definitions,
        vec![
            DefRef::Surface(0),
            entry(PointHost::Surface(0), Some(10), Some(-20)),
            DefRef::Surface(1),
            DefRef::Append(0),
            entry(PointHost::Append(0), None, Some(30)),
        ]
    );
    assert_eq!(text.issues, vec![]);
}

#[test]
fn later_line_wins_per_axis() {
    let text = parse_all(
        "surface0\n{\npoint.osuwaripos.x,1\npoint.osuwaripos.y,2\npoint.osuwaripos.x,3\n}\n",
    );
    assert_eq!(
        text.shell.definitions[1],
        entry(PointHost::Surface(0), Some(3), Some(2))
    );
}

/// 読めない行はその行だけ捨て、行ごとに 1 件の知らせを積む。同じ軸の読めた値は残る。
#[test]
fn unreadable_line_is_dropped_with_one_issue() {
    let text = parse_all(
        "surface0\n{\npoint.osuwaripos.x,5\npoint.osuwaripos.x,abc\npoint.osuwaripos.y\n}\n\
         surface.append0\n{\npoint.osuwaripos.y,1.5\n}\n",
    );
    assert_eq!(
        text.shell.definitions,
        vec![
            DefRef::Surface(0),
            entry(PointHost::Surface(0), Some(5), None),
            DefRef::Append(0),
        ]
    );
    let unreadable = |heading: &str, text: &str| ShellIssue::UnreadableNumber {
        heading: heading.into(),
        text: text.into(),
    };
    assert_eq!(
        text.issues,
        vec![
            unreadable("surface0", "point.osuwaripos.x,abc"),
            unreadable("surface0", "point.osuwaripos.y"),
            unreadable("surface.append0", "point.osuwaripos.y,1.5"),
        ]
    );
}

//! 台本の 1 段と、その読み取り。キーも同じ段を作る。

use std::time::Duration;

use super::motion::Subject;

/// 余白の 4 辺（左・上・右・下）。
pub(super) type Sides = [u32; 4];

/// 上限を越える余白。表示の層が上限まで減らす。
pub(super) const MAX_SIDES: Sides = [u32::MAX; 4];

/// `J` で跳ねさせるずれ（右・下）。emo2 の `surface1000` は絵の上に透明な 66 行が在るので、外形の外へ出るのは 30 px である。
pub(super) const JUMP: (i32, i32) = (0, -96);

const NUDGE: i32 = 40;

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Step {
    Margin(Sides),
    Shift(i32, i32),
    Move(i32, i32),
    Scale(u32),
    Loop(Vec<Subject>),
    Fps(u32),
    Wait(Duration),
    Quit,
}

/// キーを段に直すときに見る、今の値。
#[derive(Clone, Copy, Debug)]
pub(super) struct Now {
    pub(super) margin: Sides,
    pub(super) shift: (i32, i32),
    pub(super) pos: (i32, i32),
}

pub(super) fn parse(script: &str) -> Result<Vec<Step>, String> {
    script
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| step(s).ok_or_else(|| format!("bad step: {s}")))
        .chain([Ok(Step::Quit)])
        .collect()
}

fn step(s: &str) -> Option<Step> {
    let (name, arg) = s.split_once(':')?;
    Some(match name {
        "margin" if arg == "max" => Step::Margin(MAX_SIDES),
        "margin" => Step::Margin(numbers(arg)?),
        "shift" => {
            let [x, y] = numbers(arg)?;
            Step::Shift(x, y)
        }
        "move" => {
            let [x, y] = numbers(arg)?;
            Step::Move(x, y)
        }
        "scale" => Step::Scale(arg.parse().ok().filter(|p| *p > 0)?),
        "loop" => Step::Loop(
            arg.split(',')
                .map(|s| Subject::parse(s.trim()))
                .collect::<Option<_>>()?,
        ),
        "fps" => Step::Fps(arg.parse().ok().filter(|n| (1..=1000).contains(n))?),
        "wait" => Step::Wait(Duration::from_millis(arg.parse().ok()?)),
        _ => return None,
    })
}

fn numbers<T: std::str::FromStr, const N: usize>(arg: &str) -> Option<[T; N]> {
    let all: Option<Vec<T>> = arg.split(',').map(|v| v.trim().parse().ok()).collect();
    all?.try_into().ok()
}

/// 仮想キーコードを段に直す。使わないキーは `None`。
pub(super) fn key_step(vk: u16, now: Now) -> Option<Step> {
    let (x, y) = now.pos;
    Some(match vk {
        0x31..=0x34 => {
            let mut margin = now.margin;
            let side = &mut margin[usize::from(vk - 0x31)];
            *side = match *side {
                0 => 30,
                30 => 100,
                _ => 0,
            };
            Step::Margin(margin)
        }
        0x30 => Step::Margin([0; 4]),
        0x4D => Step::Margin(MAX_SIDES),
        0x4A if now.shift == (0, 0) => Step::Shift(JUMP.0, JUMP.1),
        0x4A => Step::Shift(0, 0),
        0x25 => Step::Move(x - NUDGE, y),
        0x26 => Step::Move(x, y - NUDGE),
        0x27 => Step::Move(x + NUDGE, y),
        0x28 => Step::Move(x, y + NUDGE),
        0x1B => Step::Quit,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_becomes_its_steps_and_then_quits() {
        assert_eq!(
            parse("margin:0,30, 0,7; margin:max;shift:0,-96;move:-10,20;scale:50;wait:200;"),
            Ok(vec![
                Step::Margin([0, 30, 0, 7]),
                Step::Margin(MAX_SIDES),
                Step::Shift(0, -96),
                Step::Move(-10, 20),
                Step::Scale(50),
                Step::Wait(Duration::from_millis(200)),
                Step::Quit,
            ])
        );
    }

    #[test]
    fn motion_steps_name_their_subjects_and_the_rate() {
        assert_eq!(
            parse("loop:surface;fps:30;loop:surface, element2,animation1302"),
            Ok(vec![
                Step::Loop(vec![Subject::Surface]),
                Step::Fps(30),
                Step::Loop(vec![
                    Subject::Surface,
                    Subject::Element(2),
                    Subject::Animation(1302),
                ]),
                Step::Quit,
            ])
        );
    }

    #[test]
    fn malformed_steps_are_refused() {
        for s in [
            "margin:1,2,3",
            "margin:-1,0,0,0",
            "move:1",
            "scale:0",
            "wait:",
            "shift:1",
            "nope:1",
            "loop:",
            "loop:surface,",
            "loop:element",
            "loop:animation-1",
            "loop:nope",
            "fps:0",
            "fps:1001",
            "fps:",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn keys_step_from_the_present_values() {
        let now = Now {
            margin: [0, 30, 100, 5],
            shift: (0, 0),
            pos: (100, 200),
        };
        let step = |c: char| key_step(c as u16, now);
        assert_eq!(step('1'), Some(Step::Margin([30, 30, 100, 5])));
        assert_eq!(step('2'), Some(Step::Margin([0, 100, 100, 5])));
        assert_eq!(step('3'), Some(Step::Margin([0, 30, 0, 5])));
        assert_eq!(step('4'), Some(Step::Margin([0, 30, 100, 0])));
        assert_eq!(step('0'), Some(Step::Margin([0; 4])));
        assert_eq!(step('M'), Some(Step::Margin(MAX_SIDES)));
        assert_eq!(step('J'), Some(Step::Shift(0, -96)));
        assert_eq!(
            key_step(0x4A, Now { shift: JUMP, ..now }),
            Some(Step::Shift(0, 0))
        );
        let arrows = [0x25, 0x26, 0x27, 0x28].map(|vk| key_step(vk, now));
        let moved = [(60, 200), (100, 160), (140, 200), (100, 240)];
        assert_eq!(arrows, moved.map(|(x, y)| Some(Step::Move(x, y))));
        assert_eq!(key_step(0x1B, now), Some(Step::Quit));
        assert_eq!(step('X'), None);
    }
}

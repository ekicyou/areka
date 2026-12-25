//! 台本の 1 段と、その読み取り。キーも同じ段を作る。

#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    Margin([i32; 4]),
    Move(i32, i32),
    DpiFollow(bool),
    Center(bool),
    Pass(bool),
    Wait(u64),
    Watch(u64),
    Shot(String),
    Quit,
}

pub fn parse(script: &str) -> Result<Vec<Step>, String> {
    script
        .split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| step(s).ok_or_else(|| format!("bad step: {s}")))
        .collect()
}

fn step(s: &str) -> Option<Step> {
    let (name, arg) = s.split_once(':').unwrap_or((s, ""));
    let on = || match arg {
        "on" => Some(true),
        "off" => Some(false),
        _ => None,
    };
    let ints = || {
        arg.split(',')
            .map(|v| v.trim().parse::<i32>().ok())
            .collect::<Option<Vec<_>>>()
    };
    Some(match name {
        "margin" => {
            let m: [i32; 4] = ints()?.try_into().ok()?;
            if m.iter().any(|v| !(0..=8192).contains(v)) {
                return None;
            }
            Step::Margin(m)
        }
        "move" => {
            let [x, y] = ints()?.try_into().ok()?;
            Step::Move(x, y)
        }
        "dpi-follow" => Step::DpiFollow(on()?),
        "center" => Step::Center(on()?),
        "pass" => Step::Pass(on()?),
        "wait" => Step::Wait(arg.parse().ok()?),
        "watch" => Step::Watch(arg.parse().ok()?),
        "shot"
            if !arg.is_empty()
                && arg
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_') =>
        {
            Step::Shot(arg.into())
        }
        "quit" if arg.is_empty() => Step::Quit,
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_becomes_its_steps_in_order() {
        assert_eq!(
            parse("margin:0,30, 0,7; move:-10,20;pass:off;watch:500;shot:a-1;quit;"),
            Ok(vec![
                Step::Margin([0, 30, 0, 7]),
                Step::Move(-10, 20),
                Step::Pass(false),
                Step::Watch(500),
                Step::Shot("a-1".into()),
                Step::Quit,
            ])
        );
    }

    #[test]
    fn malformed_steps_are_refused() {
        for s in [
            "margin:1,2,3",
            "margin:-1,0,0,0",
            "center:yes",
            "wait:",
            "shot:../a",
            "nope",
        ] {
            assert!(parse(s).is_err(), "{s}");
        }
    }
}

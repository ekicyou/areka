//! 起動の引数の読み取り。

use super::script::{self, Step};

/// emo2 の絵。全部のパーツが着せ替えなので、何も着せないと絵が出ない。
const EMO2_SURFACE: u32 = 1000;
const EMO2_BINDS: [u32; 5] = [1101, 1206, 1302, 1502, 1800];

#[derive(Debug, PartialEq)]
pub(super) struct Args {
    /// シェルのフォルダ。`None` なら emo2 の既定のシェル。
    pub(super) shell: Option<String>,
    pub(super) surface: u32,
    pub(super) binds: Vec<u32>,
    pub(super) allocs: bool,
    /// 空ならキーだけで操作する。
    pub(super) script: Vec<Step>,
}

pub(super) fn parse(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let (mut shell, mut surface, mut binds) = (None, None, None);
    let (mut allocs, mut script) = (false, Vec::new());
    let mut args = args.into_iter();
    while let Some(name) = args.next() {
        if name == "--allocs" {
            allocs = true;
            continue;
        }
        if !["--shell", "--surface", "--binds", "--script"].contains(&name.as_str()) {
            return Err(format!("unknown argument: {name}"));
        }
        let value = args.next().ok_or_else(|| format!("{name} needs a value"))?;
        let bad = || format!("bad {name}: {value}");
        match name.as_str() {
            "--shell" if value.is_empty() => return Err(bad()),
            "--shell" => shell = Some(value),
            "--surface" => surface = Some(value.parse().map_err(|_| bad())?),
            "--binds" => {
                let ids: Result<Vec<u32>, _> = value.split(',').map(|n| n.trim().parse()).collect();
                binds = Some(ids.map_err(|_| bad())?);
            }
            _ => script = script::parse(&value)?,
        }
    }
    let (own_surface, own_binds) = match shell {
        Some(_) => (0, Vec::new()),
        None => (EMO2_SURFACE, EMO2_BINDS.to_vec()),
    };
    Ok(Args {
        shell,
        surface: surface.unwrap_or(own_surface),
        binds: binds.unwrap_or(own_binds),
        allocs,
        script,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(args: &[&str]) -> Result<Args, String> {
        parse(args.iter().map(ToString::to_string))
    }

    fn emo2() -> Args {
        Args {
            shell: None,
            surface: 1000,
            binds: vec![1101, 1206, 1302, 1502, 1800],
            allocs: false,
            script: Vec::new(),
        }
    }

    #[test]
    fn no_arguments_show_the_dressed_emo2() {
        assert_eq!(read(&[]), Ok(emo2()));
    }

    #[test]
    fn a_script_alone_keeps_the_emo2_picture() {
        let script = vec![Step::Scale(50), Step::Quit];
        assert_eq!(
            read(&["--script", "scale:50"]),
            Ok(Args { script, ..emo2() })
        );
    }

    #[test]
    fn another_shell_starts_from_its_own_surface_without_the_emo2_binds() {
        let plain = Args {
            shell: Some("shells/still".into()),
            surface: 0,
            binds: Vec::new(),
            ..emo2()
        };
        assert_eq!(read(&["--shell", "shells/still"]), Ok(plain));
    }

    #[test]
    fn the_picture_is_chosen_in_any_order() {
        let chosen = Args {
            shell: Some("s".into()),
            surface: 7,
            binds: vec![20, 30],
            allocs: true,
            script: vec![Step::Quit],
        };
        let args = [
            "--allocs",
            "--binds",
            "20, 30",
            "--script",
            "",
            "--surface",
            "7",
            "--shell",
            "s",
        ];
        assert_eq!(read(&args), Ok(chosen));
        let bare = Args {
            surface: 10,
            binds: vec![1101],
            ..emo2()
        };
        assert_eq!(read(&["--surface", "10", "--binds", "1101"]), Ok(bare));
    }

    #[test]
    fn malformed_arguments_name_the_culprit() {
        for (args, culprit) in [
            (&["--shell"][..], "--shell"),
            (&["--shell", ""], "--shell"),
            (&["--surface", "-1"], "--surface"),
            (&["--binds", "1,,2"], "--binds"),
            (&["--binds", ""], "--binds"),
            (&["--script", "nope:1"], "nope:1"),
            (&["--what", "1"], "--what"),
            (&["still"], "still"),
        ] {
            let error = read(args).expect_err(culprit);
            assert!(error.contains(culprit), "{error}");
        }
    }
}

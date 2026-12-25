//! `run` を同じプロセスの中で回し、終わり方と出した文を受け取る、テストの部品。

use std::ffi::OsString;
use std::path::Path;

use super::{Exit, run};

pub struct Ran {
    pub exit: Exit,
    pub out: String,
    pub err: String,
}

pub fn ran(current_dir: &Path, args: &[&str]) -> Ran {
    let args: Vec<OsString> = args.iter().map(OsString::from).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let exit = run(&args, current_dir, &mut out, &mut err);
    let text = |bytes| String::from_utf8(bytes).unwrap();
    Ran {
        exit,
        out: text(out),
        err: text(err),
    }
}

#[track_caller]
pub fn succeed(current_dir: &Path, args: &[&str]) -> String {
    let ran = ran(current_dir, args);
    assert_eq!((ran.exit, &*ran.err), (Exit::Success, ""));
    ran.out
}

/// 失敗し、標準出力に何も出さなかったことを確かめ、標準エラーの文を返す。
#[track_caller]
pub fn fail(current_dir: &Path, args: &[&str]) -> String {
    let ran = ran(current_dir, args);
    assert_eq!((ran.exit, &*ran.out), (Exit::Failed, ""), "{}", ran.err);
    assert!(ran.err.starts_with("crate-survey: error: "), "{}", ran.err);
    assert!(ran.err.is_ascii());
    ran.err
}

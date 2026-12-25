//! クレートの構成を数える道具 `crate-survey` の実行ファイル。

use std::ffi::OsString;
use std::io;
use std::process::ExitCode;

use crate_survey::ascii::os_error;
use crate_survey::cli;
use crate_survey::error::SurveyError;

fn main() -> ExitCode {
    let args: Vec<OsString> = std::env::args_os().skip(1).collect();
    let mut err = io::stderr().lock();
    let exit = match std::env::current_dir() {
        Ok(current_dir) => cli::run(&args, &current_dir, &mut io::stdout().lock(), &mut err),
        Err(error) => {
            let detail = format!("cannot find the current folder: {}", os_error(&error));
            cli::fail(&SurveyError::Metadata { detail }, &mut err)
        }
    };
    ExitCode::from(exit as u8)
}

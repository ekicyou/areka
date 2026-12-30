//! 当てる側の再生のオプションと、変形の中心の読み手。

use areka_parsers::shell::OptionWord;
use dola::runtime::{FillMode, IterationCount, IterationDelay};
use dola::{TimeDelta, TimeScale, TimeSpan};

use super::issue::{KeyframeFault, one_per_kind};
use super::number::{
    Unreadable, read_delay, read_fill_mode, read_iteration_count, read_iteration_delay, read_rate,
    read_time,
};
use super::values::{Length, read_length};

/// 当てる側の再生のオプション。`None` は書かれていない。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PlayOptions {
    pub time: Option<TimeSpan>,
    pub rate: Option<TimeScale>,
    pub delay: Option<TimeDelta>,
    pub iteration_count: Option<IterationCount>,
    pub iteration_delay: Option<IterationDelay>,
    pub fill_mode: Option<FillMode>,
}

/// 並びの中の再生のオプションだけを読む。間違いは、行を付けずに理由だけを、種類ごとに 1 件で返す。
pub fn read_play_options(words: &[OptionWord]) -> (PlayOptions, Vec<KeyframeFault>) {
    let mut options = PlayOptions::default();
    let mut faults = Vec::new();
    for (at, word) in words.iter().enumerate() {
        let text = word.values.first().map_or("", String::as_str);
        let readable = match word.name.to_ascii_lowercase().as_str() {
            "--time" => put(&mut options.time, read_time(text)),
            "--rate" => put(&mut options.rate, read_rate(text)),
            "--delay" => put(&mut options.delay, read_delay(text)),
            "--iteration-count" => put(&mut options.iteration_count, read_iteration_count(text)),
            "--iteration-delay" => put(&mut options.iteration_delay, read_iteration_delay(text)),
            "--fill-mode" => put(&mut options.fill_mode, read_fill_mode(text)),
            _ => continue,
        };
        let repeated = words[at + 1..]
            .iter()
            .any(|later| later.name.eq_ignore_ascii_case(&word.name));
        if repeated {
            faults.push(KeyframeFault::RepeatedOption(vec![word.name.clone()]));
        } else if !readable {
            faults.push(KeyframeFault::OptionUnreadable(vec![word.name.clone()]));
        } else if word.values.len() > 1 {
            faults.push(KeyframeFault::ExtraFields);
        }
    }
    (options, one_per_kind(faults))
}

/// 読めないときも前の値を消し、いつも後のオプションが勝つようにする。
fn put<T>(slot: &mut Option<T>, read: Result<T, Unreadable>) -> bool {
    *slot = read.ok();
    slot.is_some()
}

/// 変形の中心。値が 2 つに足りないか読めなければ `Unreadable`。3 つ目からの欄は呼び手が記録する。
pub fn read_transform_origin(values: &[String]) -> Result<[Length; 2], Unreadable> {
    let [x, y, ..] = values else {
        return Err(Unreadable);
    };
    Ok([read_length(x, false)?, read_length(y, false)?])
}

#[cfg(test)]
#[path = "play_tests.rs"]
mod tests;

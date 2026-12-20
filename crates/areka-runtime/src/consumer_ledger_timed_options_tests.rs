//! 時間の読み手が読むオプションの表 `TIMED_OPTIONS` と `timed_directive_of` の突き合わせ。

use areka_sakura::timed_directive_of;

use super::{CommandConsumer, ConsumerLedger, TIMED_OPTIONS};

fn args(selector: Option<&str>, options: &[&str]) -> Vec<String> {
    selector
        .into_iter()
        .chain(options.iter().copied())
        .map(str::to_string)
        .collect()
}

fn option_for(key: &str) -> String {
    if key == "wait" {
        "--wait".to_string()
    } else if key == "easing" {
        "--easing=ease-in".to_string()
    } else if key == "ease" {
        "--ease=in".to_string()
    } else if key == "time" {
        "--time=500".to_string()
    } else {
        format!("--{key}=7")
    }
}

/// 表のキーはどれも時間の部分として読まれ、結果が変わる。
#[test]
fn reader_knows_every_key_in_the_table() {
    for &(name, selector, keys) in TIMED_OPTIONS {
        let base_options = ["--time=500"];
        let baseline = timed_directive_of(name, &args(selector, &base_options)).expect(name);
        for &key in keys.iter().filter(|&&k| k != "time") {
            let option = option_for(key);
            let got = timed_directive_of(name, &args(selector, &["--time=500", &option]))
                .unwrap_or_else(|| panic!("{name}: {key}"));
            assert_ne!(
                got, baseline,
                "{name} の --{key} は時間の部分として読まれる"
            );
        }
        let time_only = timed_directive_of(name, &args(selector, &["--time=500"])).unwrap();
        let none = timed_directive_of(name, &args(selector, &[])).unwrap();
        assert_ne!(time_only, none, "{name} の --time は読まれる");
    }
}

/// 表に無いキーは時間の部分として読まない（読まれるなら表に足し忘れている）。
#[test]
fn reader_ignores_keys_missing_from_the_table() {
    let all = ["time", "wait", "easing", "ease", "event", "async", "nosuch"];
    for &(name, selector, keys) in TIMED_OPTIONS {
        let baseline = timed_directive_of(name, &args(selector, &["--time=500"])).unwrap();
        for key in all.iter().filter(|k| !keys.contains(k)) {
            let option = option_for(key);
            let got = timed_directive_of(name, &args(selector, &["--time=500", &option])).unwrap();
            assert_eq!(
                got, baseline,
                "{name} の --{key} は時間の部分として読まない"
            );
        }
    }
}

/// 表の行は、受け手の表で同じ担当（窓の位置の担当）を引く。
#[test]
fn every_timed_option_row_has_the_move_consumer() {
    let ledger = ConsumerLedger::canonical();
    for &(name, selector, _) in TIMED_OPTIONS {
        assert_eq!(
            ledger.consumer_of(name, selector),
            Some(CommandConsumer::MoveSink),
            "{name}"
        );
    }
}

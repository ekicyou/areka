//! 先進坑 pilot-other-window-watch（使い捨て）。
//!
//! ほかのアプリの窓の知らせ・重なり・前面の交代について、公開の文書から決められない OS の振る舞いを
//! 7 項に分けて調べる。相手の窓は自分の 2 つ目のプロセスが作り、ほかのアプリの窓は読むだけにする。
//! 一次記録と走らせ方は隣の `README.md`。
//!
//! 実行: `cargo run -p pilot --example pilot-other-window-watch -- 2,4,6,7`

mod items;
mod switching;
mod target;
mod verdict;
mod watch;
mod win;

#[allow(
    dead_code,
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity,
    reason = "例ごとに使う名が違い、束縛を共有するため"
)]
#[path = "../../tests/support/bindings.rs"]
mod bindings;

use std::time::{Duration, Instant};

use verdict::Args;

/// 何が起きても道具が終わる上限。
const HARD_LIMIT: Duration = Duration::from_secs(590);

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    win::per_monitor_dpi();
    if args.first().is_some_and(|a| a == "target") {
        target::main(&args[1..]);
        return;
    }
    let args = match Args::parse(args) {
        Ok(args) => args,
        Err(e) => {
            eprintln!("{e}");
            eprintln!(
                "usage: pilot-other-window-watch ITEM[,ITEM..] [--wait-secs=N] [--manual-secs=N]"
            );
            std::process::exit(2);
        }
    };
    watch::millis(Instant::now());
    std::thread::spawn(|| {
        std::thread::sleep(HARD_LIMIT);
        println!("SUMMARY item=all result=INCONCLUSIVE reason=hard_limit");
        std::process::exit(4);
    });
    println!("start items={:?} admin={}", args.items, win::is_admin());

    let mut failed = false;
    let mut report = |item: u8, result: Result<(), String>| {
        if let Err(e) = result {
            println!("SUMMARY item={item} result=INCONCLUSIVE reason=error detail=[{e}]");
            failed = true;
        }
    };
    let has = |n: u8| args.items.contains(&n);
    if has(1) || has(3) {
        let result = items::elevated(has(1), has(3), Duration::from_secs(args.wait_secs));
        report(if has(1) { 1 } else { 3 }, result);
    }
    let manual = Duration::from_secs(args.manual_secs);
    for item in [2, 4, 5, 6, 7].into_iter().filter(|n| has(*n)) {
        let result = match item {
            2 => items::insert_from_background(),
            4 => items::hook_scope(),
            5 => switching::shell_classes(manual),
            6 => items::last_frame(),
            _ => switching::foreground_order(manual),
        };
        report(item, result);
    }
    println!("end t={:.0}", watch::millis(Instant::now()));
    std::process::exit(failed as i32);
}

//! 中継の見せ方の判断と、受け口ごしに別名の有る・無しでページが変わること。

use std::fs;

use log_capture_kit::capture;
use serde_json::json;
use temp_path_kit::TempPath;
use tracing::Level;

use super::*;
use crate::ToolRegistry;
use crate::help::help_tests::desktop_example;
use crate::testkit::{HELP, request};

const GUIDANCE: &str = "「アプリ実行エイリアス」";
const ALIAS_EXE: &str = "areka.exe";

#[test]
fn only_the_alias_is_looked_up() {
    let path = Path::new(r"C:\x\areka.exe");
    let beside = BridgeCommand::Beside(path.to_path_buf());
    assert_eq!(
        beside.view(|_| panic!("隣は在るかを見ない")),
        BridgeView::Path(path)
    );
    let alias = BridgeCommand::Alias(path.to_path_buf());
    for (exists, want) in [
        (true, BridgeView::Alias(path)),
        (false, BridgeView::AliasMissing(path)),
    ] {
        let view = alias.view(|asked| {
            assert_eq!(asked, path);
            exists
        });
        assert_eq!(view, want);
    }
}

/// help を 1 回開いて、本文を返す。
fn open_help(addr: std::net::SocketAddr) -> String {
    let response = request(addr, "GET", HELP, &[], b"");
    assert_eq!(response.status, 200, "{response:?}");
    String::from_utf8(response.body).expect("本文が UTF-8")
}

fn missing_warns(events: &[log_capture_kit::CapturedEvent]) -> usize {
    events
        .iter()
        .filter(|e| e.level == Level::WARN && e.field_str("event") == Some("bridge_alias_missing"))
        .count()
}

/// 同じ受け口のまま、別名を切る・入れるで次の表示が変わる。
#[test]
fn the_guidance_follows_the_alias_on_every_view() {
    let dir = TempPath::under_target("bridge-alias");
    let alias = dir.child(ALIAS_EXE);
    let (pages, events) = capture(|| {
        let server = crate::start(
            &[0],
            ToolRegistry::default(),
            Some(BridgeCommand::Alias(alias.clone())),
        );
        let addr = server.local_addr().expect("空きポートで待ち受けている");
        let missing = open_help(addr);
        let missing_again = open_help(addr);
        fs::write(&alias, b"").unwrap();
        let found = open_help(addr);
        fs::remove_file(&alias).unwrap();
        [missing, missing_again, found, open_help(addr)]
    });
    let guided: Vec<bool> = pages.iter().map(|page| page.contains(GUIDANCE)).collect();
    assert_eq!(guided, [true, true, false, true]);
    for page in &pages {
        assert_eq!(
            desktop_example(page)["mcpServers"]["areka"]["command"],
            json!(alias),
            "{page}"
        );
        assert_eq!(
            desktop_example(page)["mcpServers"]["areka"]["args"],
            json!([BridgeCommand::ARG]),
            "{page}"
        );
    }
    assert_eq!(missing_warns(&events), 3, "{events:?}");
}

/// 本物の別名は、辿ると失敗する再解析ポイント。行き先の無いジャンクションで代える。
#[test]
fn an_alias_that_cannot_be_followed_is_still_found() {
    let dir = TempPath::under_target("bridge-alias-link");
    let (target, alias) = (dir.child("target"), dir.child(ALIAS_EXE));
    fs::create_dir(&target).unwrap();
    let out = std::process::Command::new("cmd")
        .args(["/c", "mklink", "/J"])
        .arg(&alias)
        .arg(&target)
        .output()
        .expect("cmd を起こせる");
    assert!(out.status.success(), "ジャンクションを作れない: {out:?}");
    fs::remove_dir(&target).unwrap();
    assert!(!alias.exists(), "較正: 辿ると見つからない");

    let (page, events) = capture(|| {
        let server = crate::start(
            &[0],
            ToolRegistry::default(),
            Some(BridgeCommand::Alias(alias.clone())),
        );
        open_help(server.local_addr().expect("空きポートで待ち受けている"))
    });
    assert!(!page.contains(GUIDANCE), "{page}");
    assert_eq!(missing_warns(&events), 0, "{events:?}");
}

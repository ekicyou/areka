use super::*;
use areka_reactor::{TabBody, TextWindowId};

fn plain(body: &TabBody) -> &str {
    match body {
        TabBody::Plain(text) => text,
        TabBody::Blocks(blocks) => panic!("塊の列: {blocks:?}"),
    }
}

#[test]
fn arch_labels() {
    assert_eq!(arch_label("x86_64"), "x64");
    assert_eq!(arch_label("aarch64"), "ARM64");
    assert_eq!(arch_label("riscv64"), "riscv64");
}

#[test]
fn report_line_shape() {
    assert_eq!(report_line("0.4.0", "x86_64"), "areka 0.4.0 (x64)");
    assert_eq!(report_line("0.4.0", "aarch64"), "areka 0.4.0 (ARM64)");
}

#[test]
fn header_order_and_content() {
    let h = header("0.4.0", "x86_64", "LICENSE TEXT\nline2");
    let lines: Vec<&str> = h.lines().collect();
    assert_eq!(lines[0], "areka 0.4.0 (x64)");
    assert_eq!(lines[1], REPOSITORY_URL);
    assert_eq!(
        lines[2],
        "プライバシーポリシー: https://ekicyou.github.io/areka/privacy.html"
    );
    assert_eq!(lines[3], "");
    assert_eq!(lines[4], "LICENSE TEXT");
    assert!(!h.contains("Windows App Runtime"));
    assert!(!h.contains("Windows 1"));
    let readme = include_str!("../../../../dist/README.txt");
    assert!(readme.contains(PRIVACY_POLICY_URL));
}

#[test]
fn description_is_fixed() {
    let d = description();
    assert_eq!(d.title, "areka のバージョン情報");
    let header = &d.tabs[0];
    let copy = header.copy.as_ref().unwrap();
    assert!(plain(&header.body).starts_with(&copy.text));
    assert!(plain(&header.body).contains(REPOSITORY_URL));
    let license =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../LICENSE-MIT")).unwrap();
    assert!(plain(&header.body).ends_with(&license));
    assert_eq!(copy.label, "報告の情報を写す");
    assert_eq!(copy.done, "写しました");
    assert_eq!(copy.failed, "写せませんでした");
}

#[test]
fn body_is_root_notices_without_cr() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../THIRD-PARTY-NOTICES.md");
    let on_disk = std::fs::read_to_string(path).unwrap();
    let d = description();
    assert_eq!(plain(&d.tabs[1].body), on_disk);
    assert!(!plain(&d.tabs[1].body).contains('\r'));
    assert!(!plain(&d.tabs[0].body).contains('\r'));
}

#[test]
fn two_tabs_in_order_with_the_copy_button_only_on_the_first() {
    let d = description();
    let headings: Vec<&str> = d.tabs.iter().map(|t| t.heading.as_str()).collect();
    assert_eq!(headings, ["バージョン情報", "第三者のライセンス"]);
    assert!(d.tabs[0].copy.is_some());
    assert!(d.tabs[1].copy.is_none());
}

#[test]
fn the_two_window_ids_differ() {
    assert_eq!(super::super::VERSION_INFO_WINDOW, TextWindowId(0));
    assert_eq!(super::super::README_WINDOW, TextWindowId(1));
}

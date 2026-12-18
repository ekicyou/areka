use super::*;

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
    assert_eq!(lines[2], "");
    assert_eq!(lines[3], "LICENSE TEXT");
    assert!(!h.contains("Windows App Runtime"));
    assert!(!h.contains("Windows 1"));
}

#[test]
fn description_is_fixed() {
    let d = description();
    assert_eq!(d.title, "areka のバージョン情報");
    assert!(d.header.starts_with(&d.copy.text));
    assert!(d.header.contains(REPOSITORY_URL));
    let license =
        std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../LICENSE-MIT")).unwrap();
    assert!(d.header.ends_with(&license));
    assert_eq!(d.copy.label, "報告の情報を写す");
    assert_eq!(d.copy.done, "写しました");
    assert_eq!(d.copy.failed, "写せませんでした");
}

#[test]
fn body_is_root_notices_without_cr() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../THIRD-PARTY-NOTICES.md");
    let on_disk = std::fs::read_to_string(path).unwrap();
    let d = description();
    assert_eq!(d.body, on_disk);
    assert!(!d.body.contains('\r'));
    assert!(!d.header.contains('\r'));
}

#[test]
fn tab_headings_are_fixed() {
    let d = description();
    assert_eq!(d.header_tab, "バージョン情報");
    assert_eq!(d.body_tab, "第三者のライセンス");
}

//! バージョン情報の窓に出す文章を組む。

use areka_reactor::{CopyButton, TabBody, TextTab, TextWindowDescription};

pub(crate) const TITLE: &str = "areka のバージョン情報";
const HEADER_TAB: &str = "バージョン情報";
const BODY_TAB: &str = "第三者のライセンス";
pub(crate) const REPOSITORY_URL: &str = "https://github.com/ekicyou/areka";
pub(crate) const PRIVACY_POLICY_URL: &str = "https://ekicyou.github.io/areka/privacy.html";

const LICENSE: &str = include_str!("../../../../LICENSE-MIT");
const THIRD_PARTY_NOTICES: &str = include_str!("../../../../THIRD-PARTY-NOTICES.md");

pub(crate) fn arch_label(arch: &str) -> &str {
    match arch {
        "x86_64" => "x64",
        "aarch64" => "ARM64",
        other => other,
    }
}

pub(crate) fn report_line(version: &str, arch: &str) -> String {
    format!("areka {version} ({})", arch_label(arch))
}

pub(crate) fn header(version: &str, arch: &str, license: &str) -> String {
    format!(
        "{}\n{REPOSITORY_URL}\nプライバシーポリシー: {PRIVACY_POLICY_URL}\n\n{license}",
        report_line(version, arch)
    )
}

pub(crate) fn description() -> TextWindowDescription {
    let version = env!("CARGO_PKG_VERSION");
    let arch = std::env::consts::ARCH;
    TextWindowDescription {
        title: TITLE.to_owned(),
        tabs: vec![
            TextTab {
                heading: HEADER_TAB.to_owned(),
                body: TabBody::Plain(header(version, arch, LICENSE)),
                status: None,
                copy: Some(CopyButton {
                    label: "報告の情報を写す".to_owned(),
                    text: report_line(version, arch),
                    done: "写しました".to_owned(),
                    failed: "写せませんでした".to_owned(),
                }),
            },
            TextTab {
                heading: BODY_TAB.to_owned(),
                body: TabBody::Plain(THIRD_PARTY_NOTICES.to_owned()),
                status: None,
                copy: None,
            },
        ],
    }
}

#[cfg(test)]
#[path = "version_info_tests.rs"]
mod tests;

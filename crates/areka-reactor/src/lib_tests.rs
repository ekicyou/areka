//! 境界を字面で固定する常設の検査。

use std::path::{Path, PathBuf};

use crate::api::*;
use crate::bridge::*;

fn assert_owned<T: Send + 'static>() {}

#[test]
fn settings_types_are_send_and_comparable() {
    assert_owned::<SettingsWindowDescription>();
    assert_owned::<SettingsNotice>();
    assert_owned::<PageRequest>();
    let notice = Notice::Settings(SettingsNotice::Changed {
        item: SettingId(1),
        value: SettingValue::Integer(IntegerEntry::Value(MAX_INTEGER_ENTRY)),
        serial: EditSerial(2),
    });
    assert_eq!(notice.clone(), notice);
    assert_eq!(MAX_INTEGER_ENTRY, 9_999_999_999);
}

#[test]
fn api_types_are_send_and_owned() {
    assert_owned::<FoundationState>();
    assert_owned::<UnavailableReason>();
    assert_owned::<StartFailure>();
    assert_owned::<RuntimeVersion>();
    assert_owned::<ScreenPoint>();
    assert_owned::<ScreenRect>();
    assert_owned::<ItemId>();
    assert_owned::<PartDescription>();
    assert_owned::<MenuDescription>();
    assert_owned::<TooltipDescription>();
    assert_owned::<MenuEntry>();
    assert_owned::<MenuItemDescription>();
    assert_owned::<SubmenuDescription>();
    assert_owned::<MenuLabel>();
    assert_owned::<PopupBounds>();
    assert_owned::<Outcome>();
    assert_owned::<FoundationConfig>();
    assert_owned::<NotifyIconSource>();
    assert_owned::<RuntimeCheck>();
    assert_owned::<IconId>();
    assert_owned::<TrayIcon>();
    assert_owned::<IconPixels>();
    assert_owned::<TraySource>();
    assert_owned::<Notice>();
    assert_owned::<HiddenWindow>();
    assert_owned::<TextWindowDescription>();
    assert_owned::<TextWindowId>();
    assert_owned::<TextTab>();
    assert_owned::<TabBody>();
    assert_owned::<Block>();
    assert_owned::<BlockBody>();
    assert_owned::<CellAlign>();
    assert_owned::<TextRun>();
    assert_owned::<BlockImage>();
    assert_owned::<CopyButton>();
}

#[test]
fn bridge_types_are_send_and_owned() {
    assert_owned::<Job>();
    assert_owned::<Event>();
    assert_owned::<PartEnd>();
    assert_owned::<EndCause>();
}

#[test]
fn runtime_version_displays_dotted() {
    assert_eq!(REQUIRED_RUNTIME.to_string(), "2.6.4.0");
}

/// (ワークスペースの根からの `/` 区切りの道, 中身)
type Text = (String, String);

const SPELLING_HOME: &str = "crates/areka-reactor/src/reactor_thread/app.rs";
const SPELLING_AREA: &str = "crates/areka-reactor/src/reactor_thread/window/";
const REACTOR_MANIFEST: &str = "crates/areka-reactor/Cargo.toml";
const BODY_MANIFEST: &str = "crates/areka/Cargo.toml";
const WINUI_INSTRUCTION: &str = "crates/tool-bindings/src/areka-reactor.txt";
const WINUI_WINMD: &str = "crates/tool-bindings/winmd/winui";
/// `pub use` で crate の外へ出る型の置き場。
const PUBLIC_SURFACE: &[&str] = &[
    "crates/areka-reactor/src/lib.rs",
    "crates/areka-reactor/src/api.rs",
    "crates/areka-reactor/src/foundation.rs",
];
const WINUI_TOOLTIP_WIDGETS: &[&str] = &["Flyout", "Popup", "ToolTip"];
const UPPER_LAYER_CRATES: &[&str] = &[
    "areka",
    "areka-session",
    "areka-runtime",
    "areka-input",
    "areka-ghost",
    "areka-kanade",
    "areka-sylphya",
    "areka-sakura",
    "areka-seriko",
];

fn spelling_violations(files: &[Text]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, body) in files {
        if path.ends_with("_tests.rs") {
            continue;
        }
        if path != SPELLING_HOME && !path.starts_with(SPELLING_AREA) {
            if body.contains("windows_reactor") {
                found.push(format!(
                    "{path}: windows_reactor の綴りが app.rs と window/ の区画の外に在る"
                ));
            }
            continue;
        }
        for (n, line) in body.lines().enumerate() {
            let line = line.trim_start();
            let is_pub = line
                .strip_prefix("pub")
                .is_some_and(|rest| !rest.starts_with(|c: char| c.is_alphanumeric() || c == '_'));
            // A file below window/ cannot reach reactor_thread with pub(super) alone (E0364).
            if is_pub
                && !line.starts_with("pub(super)")
                && !line.starts_with("pub(in crate::reactor_thread)")
            {
                found.push(format!(
                    "{path}:{}: reactor_thread の外へ見える公開の項目: {line}",
                    n + 1
                ));
            }
        }
    }
    found
}

fn widget_name_violations(files: &[Text]) -> Vec<String> {
    let mut found = Vec::new();
    for (path, body) in files {
        for (n, line) in body.lines().enumerate() {
            let words = line.split(|c: char| !c.is_ascii_alphanumeric() && c != '_');
            for word in words.filter(|w| WINUI_TOOLTIP_WIDGETS.contains(w)) {
                found.push(format!("{path}:{}: WinUI の種類の名 {word}", n + 1));
            }
        }
    }
    found
}

/// 依存の 1 件: (節の名, 依存の名, 値の字面)
fn dependency_entries(manifest: &str) -> Vec<(String, String, String)> {
    let mut entries: Vec<(String, String, String)> = Vec::new();
    let mut section = String::new();
    let mut table_dep = false;
    for line in manifest.lines() {
        let line = line.trim();
        if line.starts_with('[') {
            let header = line
                .split('#')
                .next()
                .unwrap_or(line)
                .trim_start_matches('[');
            section = header
                .split(']')
                .next()
                .unwrap_or(header)
                .trim()
                .to_string();
            table_dep = false;
            if let Some((_, name)) = section.rsplit_once("dependencies.") {
                entries.push((
                    section.clone(),
                    name.trim_matches('"').to_string(),
                    String::new(),
                ));
                table_dep = true;
            }
            continue;
        }
        if table_dep {
            let last = entries.last_mut().unwrap();
            last.2.push_str(line);
            last.2.push('\n');
            continue;
        }
        if !section.ends_with("dependencies") {
            continue;
        }
        if let Some((key, value)) = line.split_once('=') {
            let key = key.trim().trim_matches('"');
            let key = key.split('.').next().unwrap_or(key);
            entries.push((section.clone(), key.to_string(), value.trim().to_string()));
        }
    }
    for (_, name, value) in &mut entries {
        if let Some(package) = quoted_after(value, "package") {
            *name = package;
        }
    }
    entries
}

fn quoted_after(value: &str, key: &str) -> Option<String> {
    let rest = &value[value.find(key)? + key.len()..];
    let rest = rest
        .trim_start()
        .strip_prefix('=')?
        .trim_start()
        .strip_prefix('"')?;
    Some(rest[..rest.find('"')?].to_string())
}

fn dependency_violations(manifests: &[Text]) -> Vec<String> {
    let mut found = Vec::new();
    let mut pinned_reactor = None;
    for (path, body) in manifests {
        for line in body.lines() {
            let line = line.trim();
            if line.starts_with('[') && line.trim_start_matches('[').starts_with("patch") {
                found.push(format!("{path}: [patch] が在る: {line}"));
            }
        }
        for (section, name, value) in dependency_entries(body) {
            if name == "windows-reactor" {
                if path != REACTOR_MANIFEST {
                    found.push(format!("{path}: [{section}] に windows-reactor が在る"));
                    continue;
                }
                let version = match value.strip_prefix('"') {
                    Some(v) => v.split('"').next().map(str::to_string),
                    None => quoted_after(&value, "version"),
                };
                let pinned = version.as_deref().is_some_and(|v| v.starts_with('='));
                if !pinned {
                    found.push(format!(
                        "{path}: windows-reactor の版が = で始まらない: {value}"
                    ));
                }
                pinned_reactor = Some(pinned);
            }
            if name == "areka-reactor" && path != BODY_MANIFEST {
                found.push(format!("{path}: [{section}] に areka-reactor が在る"));
            }
            if path == REACTOR_MANIFEST
                && (UPPER_LAYER_CRATES.contains(&name.as_str())
                    || name.starts_with("areka-shiori-"))
            {
                found.push(format!("{path}: 上の層のクレート {name} に依存している"));
            }
        }
    }
    if pinned_reactor.is_none() {
        found.push(format!(
            "{REACTOR_MANIFEST}: windows-reactor の依存が見つからない"
        ));
    }
    found
}

fn instruction_violations(files: &[Text]) -> Vec<String> {
    files
        .iter()
        .filter(|(path, body)| {
            path != WINUI_INSTRUCTION && body.replace('\\', "/").contains(WINUI_WINMD)
        })
        .map(|(path, _)| format!("{path}: WinUI の winmd を入力に取っている"))
        .collect()
}

fn upstream_constant_violations(
    bootstrap: &str,
    family: &str,
    version: RuntimeVersion,
) -> Vec<String> {
    let constant = |name: &str| {
        let line = bootstrap
            .lines()
            .find(|l| l.contains(&format!("const {name}:")))?;
        let rest = &line[line.find('"')? + 1..];
        Some(rest[..rest.find('"')?].to_string())
    };
    let mut found = Vec::new();
    match constant("FRAMEWORK_FAMILY") {
        Some(upstream) if upstream == family => {}
        other => found.push(format!("FRAMEWORK_FAMILY: 上流 {other:?}・こちら {family}")),
    }
    let ours = version.0.map(|n| n.to_string()).join(".");
    let upstream = constant("RUNTIME_VERSION").map(|v| {
        let mut parts: Vec<&str> = v.split('.').collect();
        parts.resize(4, "0");
        parts.join(".")
    });
    if upstream.as_deref() != Some(ours.as_str()) {
        found.push(format!("RUNTIME_VERSION: 上流 {upstream:?}・こちら {ours}"));
    }
    found
}

/// `cargo metadata` の JSON から `windows-reactor` の包みの `Cargo.toml` を引く。
fn upstream_manifest_path(metadata_json: &str) -> Option<PathBuf> {
    let package = metadata_json.find(r#""name":"windows-reactor","version":"#)?;
    let key = r#""manifest_path":""#;
    let rest = &metadata_json[package..];
    let rest = &rest[rest.find(key)? + key.len()..];
    Some(PathBuf::from(rest[..rest.find('"')?].replace(r"\\", r"\")))
}

fn workspace_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read_text(root: &Path, rel: &str) -> Text {
    let text =
        std::fs::read_to_string(root.join(rel)).unwrap_or_else(|e| panic!("{rel} を読めない: {e}"));
    (rel.to_string(), text)
}

fn collect_rs(root: &Path, dir: &str, out: &mut Vec<Text>) {
    for entry in std::fs::read_dir(root.join(dir)).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let rel = format!("{dir}/{name}");
        if root.join(&rel).is_dir() {
            collect_rs(root, &rel, out);
        } else if name.ends_with(".rs") {
            out.push(read_text(root, &rel));
        }
    }
}

fn workspace_manifests(root: &Path) -> Vec<Text> {
    let mut out = vec![read_text(root, "Cargo.toml")];
    for entry in std::fs::read_dir(root.join("crates")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        let rel = format!("crates/{name}/Cargo.toml");
        if root.join(&rel).is_file() {
            out.push(read_text(root, &rel));
        }
    }
    out
}

fn instruction_files(root: &Path) -> Vec<Text> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(root.join("crates/tool-bindings/src")).unwrap() {
        let name = entry.unwrap().file_name().into_string().unwrap();
        if name.ends_with(".txt") {
            out.push(read_text(root, &format!("crates/tool-bindings/src/{name}")));
        }
    }
    out
}

fn our_family() -> String {
    // SAFETY: `w!` が作る静的な NUL 終わりの UTF-16 の列を指し、プロセスの間ずっと生きている。
    unsafe { crate::runtime_check::FRAMEWORK_FAMILY.to_string() }.unwrap()
}

fn text(path: &str, body: &str) -> Text {
    (path.to_string(), body.to_string())
}

#[test]
fn windows_reactor_is_spelled_only_in_app_and_window_area() {
    let root = workspace_root();
    let mut files = Vec::new();
    collect_rs(&root, "crates/areka-reactor/src", &mut files);
    assert!(files.iter().any(|(p, _)| p == SPELLING_HOME));
    assert_eq!(spelling_violations(&files), Vec::<String>::new());
}

#[test]
fn spelling_outside_app_and_window_area_is_red() {
    let files = [
        text(
            SPELLING_HOME,
            "use windows_reactor::App;\npub(super) fn run() {}\n",
        ),
        text(
            &format!("{SPELLING_AREA}mod.rs"),
            "pub(super) use windows_reactor::App;\n",
        ),
        text(
            &format!("{SPELLING_AREA}text/view.rs"),
            "use windows_reactor::App;\n",
        ),
        text(
            "crates/areka-reactor/src/api.rs",
            "pub fn leak() -> windows_reactor::App { todo!() }\n",
        ),
        text(
            "crates/areka-reactor/src/reactor_thread/window.rs",
            "use windows_reactor::App;\n",
        ),
    ];
    let found = spelling_violations(&files);
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("api.rs"), "{found:?}");
    assert!(found[1].contains("reactor_thread/window.rs"), "{found:?}");
}

#[test]
fn spelling_in_test_files_is_allowed() {
    let files = [text(
        "crates/areka-reactor/src/reactor_thread/menu_tests.rs",
        "use windows_reactor::App;\n",
    )];
    assert_eq!(spelling_violations(&files), Vec::<String>::new());
}

#[test]
fn public_item_in_app_and_window_area_is_red() {
    for home in [
        SPELLING_HOME.to_string(),
        format!("{SPELLING_AREA}mod.rs"),
        format!("{SPELLING_AREA}text_window.rs"),
    ] {
        for item in [
            "pub fn run() {}",
            "    pub(crate) fn run() {}",
            "pub use windows_reactor::App;",
        ] {
            let files = [text(&home, &format!("pub(super) struct A;\n{item}\n"))];
            assert_eq!(spelling_violations(&files).len(), 1, "{home}: {item}");
        }
    }
}

#[test]
fn item_seen_only_inside_reactor_thread_is_allowed_in_window_area() {
    let files = [text(
        &format!("{SPELLING_AREA}text.rs"),
        "pub(in crate::reactor_thread) struct A;\n",
    )];
    assert_eq!(spelling_violations(&files), Vec::<String>::new());
}

#[test]
fn the_public_surface_does_not_name_the_widget_that_draws_a_tooltip() {
    let root = workspace_root();
    let files: Vec<Text> = PUBLIC_SURFACE.iter().map(|p| read_text(&root, p)).collect();
    assert_eq!(widget_name_violations(&files), Vec::<String>::new());
}

#[test]
fn a_widget_name_on_the_public_surface_is_red_only_as_a_whole_word() {
    let files = [text(
        "crates/areka-reactor/src/api.rs",
        "pub bounds: PopupBounds,\npub struct TooltipDescription;\npub a: Flyout,\npub b: Option<Popup>,\n/// ToolTipで描く。\n",
    )];
    let found = widget_name_violations(&files);
    assert_eq!(found.len(), 3, "{found:?}");
    for (line, name) in found.iter().zip([":3: ", ":4: ", ":5: "]) {
        assert!(line.contains(name), "{found:?}");
    }
}

#[test]
fn dependencies_stay_inside_the_boundary() {
    let manifests = workspace_manifests(&workspace_root());
    assert!(manifests.iter().any(|(p, _)| p == REACTOR_MANIFEST));
    assert!(manifests.iter().any(|(p, _)| p == BODY_MANIFEST));
    assert_eq!(dependency_violations(&manifests), Vec::<String>::new());
}

const GOOD_REACTOR: &str = "[package]\nname = \"areka-reactor\"\ndescription = \"on windows-reactor\"\n\n[dependencies]\nwindows-reactor = \"=0.101.0\"\nwindows-core = { workspace = true }\n";
const GOOD_BODY: &str = "[dependencies]\nareka-reactor = { path = \"../areka-reactor\" }\n";

fn manifests_with(extra: Text) -> Vec<Text> {
    vec![
        text("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        text(REACTOR_MANIFEST, GOOD_REACTOR),
        text(BODY_MANIFEST, GOOD_BODY),
        extra,
    ]
}

#[test]
fn good_manifests_are_green() {
    let manifests = manifests_with(text("crates/other/Cargo.toml", "[dependencies]\n"));
    assert_eq!(dependency_violations(&manifests), Vec::<String>::new());
}

#[test]
fn windows_reactor_outside_areka_reactor_is_red() {
    for body in [
        "[dependencies]\nwindows-reactor = \"=0.101.0\"\n",
        "[target.'cfg(windows)'.dev-dependencies]\nwindows-reactor = { version = \"=0.101.0\" }\n",
        "[dependencies.windows-reactor]\nversion = \"=0.101.0\"\n",
        "[dependencies]\nwr = { package = \"windows-reactor\", version = \"=0.101.0\" }\n",
    ] {
        let manifests = manifests_with(text("crates/areka-shiori-host/Cargo.toml", body));
        assert_eq!(dependency_violations(&manifests).len(), 1, "{body}");
    }
}

#[test]
fn header_with_trailing_comment_is_still_checked() {
    let manifests = manifests_with(text(
        "crates/areka-shiori-host/Cargo.toml",
        "[dependencies] # note\nwindows-reactor = \"=0.101.0\"\n",
    ));
    assert_eq!(dependency_violations(&manifests).len(), 1);
}

#[test]
fn areka_reactor_outside_areka_is_red() {
    let manifests = manifests_with(text(
        "crates/areka-mcp-bridge/Cargo.toml",
        "[dependencies]\nareka-reactor = { path = \"../areka-reactor\" }\n",
    ));
    assert_eq!(dependency_violations(&manifests).len(), 1);
}

#[test]
fn upper_layer_dependency_of_areka_reactor_is_red() {
    for dep in ["areka-session", "areka-shiori-client", "areka"] {
        let reactor = format!("{GOOD_REACTOR}{dep} = {{ path = \"../{dep}\" }}\n");
        let manifests = vec![
            text(REACTOR_MANIFEST, &reactor),
            text(BODY_MANIFEST, GOOD_BODY),
        ];
        assert_eq!(dependency_violations(&manifests).len(), 1, "{dep}");
    }
}

#[test]
fn patch_section_is_red() {
    let manifests = manifests_with(text(
        "Cargo.toml",
        "[patch.crates-io]\nwindows-core = { path = \"x\" }\n",
    ));
    assert_eq!(dependency_violations(&manifests).len(), 1);
}

#[test]
fn unpinned_windows_reactor_is_red() {
    for line in [
        "windows-reactor = \"0.101.0\"",
        "windows-reactor = { version = \"^0.101\" }",
    ] {
        let reactor = GOOD_REACTOR.replace("windows-reactor = \"=0.101.0\"", line);
        let manifests = vec![
            text(REACTOR_MANIFEST, &reactor),
            text(BODY_MANIFEST, GOOD_BODY),
        ];
        assert_eq!(dependency_violations(&manifests).len(), 1, "{line}");
    }
}

#[test]
fn missing_windows_reactor_is_red() {
    let reactor = GOOD_REACTOR.replace("windows-reactor = \"=0.101.0\"\n", "");
    let manifests = vec![
        text(REACTOR_MANIFEST, &reactor),
        text(BODY_MANIFEST, GOOD_BODY),
    ];
    assert_eq!(dependency_violations(&manifests).len(), 1);
}

#[test]
fn winui_winmd_is_taken_only_by_areka_reactor_instruction() {
    let files = instruction_files(&workspace_root());
    assert!(files.iter().any(|(p, _)| p == WINUI_INSTRUCTION));
    assert_eq!(instruction_violations(&files), Vec::<String>::new());
}

#[test]
fn winui_winmd_in_another_instruction_is_red() {
    let files = [
        text(
            WINUI_INSTRUCTION,
            "--in crates/tool-bindings/winmd/winui\n--in default\n",
        ),
        text(
            "crates/tool-bindings/src/areka.txt",
            "--in default\n--in crates\\tool-bindings\\winmd\\winui\n",
        ),
        text("crates/tool-bindings/src/wintf.txt", "--in default\n"),
    ];
    let found = instruction_violations(&files);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].contains("areka.txt"), "{found:?}");
}

#[test]
fn upstream_constants_match_ours() {
    let root = workspace_root();
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "metadata",
            "--format-version",
            "1",
            "--offline",
            "--manifest-path",
        ])
        .arg(root.join("Cargo.toml"))
        .output()
        .expect("cargo metadata を起こせない");
    assert!(
        output.status.success(),
        "cargo metadata が失敗した: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let manifest = upstream_manifest_path(&String::from_utf8_lossy(&output.stdout))
        .expect("cargo metadata に windows-reactor が見つからない");
    let bootstrap = manifest.with_file_name("src/native/bootstrap.rs");
    let source = std::fs::read_to_string(&bootstrap)
        .unwrap_or_else(|e| panic!("上流のソース {} を読めない: {e}", bootstrap.display()));
    assert_eq!(
        upstream_constant_violations(&source, &our_family(), REQUIRED_RUNTIME),
        Vec::<String>::new()
    );
}

const GOOD_BOOTSTRAP: &str = "const FRAMEWORK_FAMILY: PCWSTR = w!(\"Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe\");\nconst RUNTIME_VERSION: &str = \"2.6.4\";\n";

#[test]
fn upstream_constant_drift_is_red() {
    let family = "Microsoft.WindowsAppRuntime.2_8wekyb3d8bbwe";
    assert_eq!(
        upstream_constant_violations(GOOD_BOOTSTRAP, family, REQUIRED_RUNTIME),
        Vec::<String>::new()
    );
    let bumped = GOOD_BOOTSTRAP.replace("\"2.6.4\"", "\"2.7.0\"");
    assert_eq!(
        upstream_constant_violations(&bumped, family, REQUIRED_RUNTIME).len(),
        1
    );
    let renamed = GOOD_BOOTSTRAP.replace(".2_8", ".3_0");
    assert_eq!(
        upstream_constant_violations(&renamed, family, REQUIRED_RUNTIME).len(),
        1
    );
    assert_eq!(
        upstream_constant_violations("", family, REQUIRED_RUNTIME).len(),
        2
    );
}

#[test]
fn upstream_manifest_is_found_in_metadata() {
    let json = r#"{"packages":[{"name":"windows-core","version":"0.62.0","manifest_path":"c:\\r\\windows-core-0.62.0\\Cargo.toml"},{"name":"windows-reactor","version":"0.101.0","id":"x","dependencies":[{"name":"windows-core"}],"manifest_path":"c:\\r\\windows-reactor-0.101.0\\Cargo.toml"}]}"#;
    assert_eq!(
        upstream_manifest_path(json),
        Some(PathBuf::from(r"c:\r\windows-reactor-0.101.0\Cargo.toml"))
    );
    let missing = json.replace("\"windows-reactor\"", "\"windows-other\"");
    assert_eq!(upstream_manifest_path(&missing), None);
}

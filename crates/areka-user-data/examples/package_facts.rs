//! package identity と置き場と別名の事実を、標準エラーへ 1 行ずつ出す測りの道具。
//!
//! `--write` を付けたときだけ、パッケージ専用のフォルダと一時フォルダに試しのファイルを置く。

use std::fmt::Display;
use std::os::windows::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::{env, fs, io};

use areka_user_data::{IdentityAnswer, detect_package_run, package_data_dir, read_identity};

fn main() {
    let exe = env::current_exe();
    fact("current_exe", shown(&exe));
    fact("current_dir", shown(&env::current_dir()));

    let family = match read_identity() {
        IdentityAnswer::None => {
            fact("identity", Ok::<_, &str>("none"));
            None
        }
        IdentityAnswer::Failed { call, code } => {
            fact("identity", Err::<&str, _>(format!("{call} code={code}")));
            None
        }
        IdentityAnswer::Found {
            full_name,
            family_name,
            package_dir,
        } => {
            fact("identity", Ok::<_, &str>("found"));
            fact("package_full_name", Ok::<_, &str>(full_name));
            fact("package_family_name", Ok::<_, &str>(&family_name));
            fact("package_path", Ok::<_, &str>(package_dir.display()));
            Some(family_name)
        }
    };
    let exe_dir = exe.as_deref().ok().and_then(Path::parent);
    let run = detect_package_run(exe_dir);
    fact("package_run", Ok::<_, &str>(format!("{run:?}")));
    if let Some(dir) = exe_dir {
        place("manifest", &dir.join("AppxManifest.xml"));
    }

    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let local_state = match (&local, &family) {
        (Some(local), Some(family)) => Some(package_data_dir(local, family)),
        _ => None,
    };
    match &local {
        Some(local) => {
            let aliases = local.join("Microsoft").join("WindowsApps");
            for name in ["areka.exe", "areka-mcp-bridge.exe"] {
                place(&format!("alias[{name}]"), &aliases.join(name));
                let key = format!("family_alias[{name}]");
                match &family {
                    Some(family) => place(&key, &aliases.join(family).join(name)),
                    None => fact(&key, Err::<&str, _>("no package identity")),
                }
            }
        }
        None => fact("local_app_data", Err::<&str, _>("LOCALAPPDATA is not set")),
    }
    match &local_state {
        Some(dir) => {
            if let Some(parent) = dir.parent() {
                place("package_data_parent", parent);
            }
            place("local_state", dir);
        }
        None => fact(
            "local_state",
            Err::<&str, _>("no package identity or no LOCALAPPDATA"),
        ),
    }
    let temp = env::temp_dir();
    place("temp", &temp);

    if env::args_os().any(|arg| arg == "--write") {
        // 別のアプリの identity で動いたときに、そのアプリのフォルダへ書かない
        if let (Some(dir), Some(_)) = (&local_state, run.identity()) {
            if !dir.exists() {
                fact("local_state_create", fs::create_dir(dir).map(|()| "ok"));
            }
            write_trial("write_local_state", dir);
        }
        write_trial("write_temp", &temp);
    }
}

fn fact(key: &str, value: Result<impl Display, impl Display>) {
    match value {
        Ok(value) => eprintln!("{key}={value}"),
        Err(error) => eprintln!("{key}=ERROR: {error}"),
    }
}

fn shown(path: &io::Result<PathBuf>) -> Result<impl Display, &io::Error> {
    path.as_ref().map(|path| path.display())
}

/// パスと、リンクを辿らずに読んだ属性を 2 行で出す。
fn place(key: &str, path: &Path) {
    fact(key, Ok::<_, &str>(path.display()));
    let found = fs::symlink_metadata(path).map(|meta| {
        format!(
            "found attributes=0x{:08X} len={}",
            meta.file_attributes(),
            meta.len()
        )
    });
    fact(&format!("{key}.state"), found);
}

fn write_trial(key: &str, dir: &Path) {
    let file = dir.join(format!("package-facts-{}.txt", std::process::id()));
    fact(key, Ok::<_, &str>(file.display()));
    let result = fs::write(&file, "package_facts trial file\n").map(|()| "ok");
    fact(&format!("{key}.result"), result);
}

//! emo2 の実物のシェルで組む共有テストゴーストと、凍結した初回起動の挨拶の応答。

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, OnceLock, TryLockError};

/// 実採取の emo2 の初回起動の挨拶の応答（SHIORI/3.0 の応答の全文）。
pub const FROZEN_ONFIRSTBOOT: &str = include_str!("snapshots/OnFirstBoot.txt");

/// 凍結した応答の `Value` の値（挨拶のさくらスクリプト）。
pub fn frozen_onfirstboot_value() -> String {
    FROZEN_ONFIRSTBOOT
        .lines()
        .find_map(|l| l.strip_prefix("Value: "))
        .expect("凍結した OnFirstBoot は Value 行を持つこと")
        .to_string()
}

fn copy_dir_recursive(src: &Path, dst: &Path) {
    std::fs::create_dir_all(dst)
        .unwrap_or_else(|e| panic!("create dir {} に失敗: {e}", dst.display()));

    for entry in
        std::fs::read_dir(src).unwrap_or_else(|e| panic!("read_dir {} に失敗: {e}", src.display()))
    {
        let entry =
            entry.unwrap_or_else(|e| panic!("dir entry 取得に失敗（{}）: {e}", src.display()));
        let file_type = entry
            .file_type()
            .unwrap_or_else(|e| panic!("file_type 取得に失敗（{:?}）: {e}", entry.path()));
        let from = entry.path();
        let to = dst.join(entry.file_name());

        if file_type.is_dir() {
            copy_dir_recursive(&from, &to);
        } else {
            materialize_file(&from, &to);
        }
    }
}

/// ハードリンクを優先し、張れないときだけ複写する。
///
/// 複写は新しいバイト列を書くので、リアルタイム保護の走査が CPU を占め、同じテストバイナリで並走する
/// spine の壁時計で区切る反復を遅らせて揺らす。ハードリンクは走査済みの実体へ項目を張るだけで済む。
fn materialize_file(from: &Path, to: &Path) {
    if std::fs::hard_link(from, to).is_ok() {
        return;
    }
    std::fs::copy(from, to).unwrap_or_else(|e| {
        panic!(
            "materialize {} -> {} に失敗: {e}",
            from.display(),
            to.display()
        )
    });
}

/// `Drop` が `target\` の下の複製を消し、借用の元が消えるので、`SampleRoot` はプロセス寿命で持つ。
fn emo2_shell_master_src() -> PathBuf {
    use std::sync::LazyLock;

    use sample_ghost_kit::SampleRoot;

    static EMO2: LazyLock<SampleRoot> =
        LazyLock::new(|| SampleRoot::acquire("emo2").expect("emo2 は登記済みの検体"));

    EMO2.folder().join("shell").join("master")
}

fn ghost_descript() -> &'static str {
    "charset,UTF-8\nname,Emo2GreetingTestGhost\nshiori,dummy.dll\nseriko.defaultsurfacedirectoryname,master\n"
}

fn materialize_test_ghost_tree(root: &Path) {
    let _ = std::fs::remove_dir_all(root);

    let ghost_master = root.join("ghost").join("master");
    std::fs::create_dir_all(&ghost_master)
        .unwrap_or_else(|e| panic!("create ghost/master に失敗: {e}"));
    std::fs::write(ghost_master.join("descript.txt"), ghost_descript())
        .unwrap_or_else(|e| panic!("write ghost descript.txt に失敗: {e}"));

    let shell_src = emo2_shell_master_src();
    assert!(
        shell_src.is_dir(),
        "emo2 実物 shell/master/ が見つからない（アンカー規約を確認）: {}",
        shell_src.display()
    );
    copy_dir_recursive(&shell_src, &root.join("shell").join("master"));
}

/// 同じ固定の根を使うテストは 1 本ずつ持つ（持つ間はほかのテストが `profile\areka` の記録を消さない）。
static SHARED_GHOST_LOCK: Mutex<()> = Mutex::new(());

/// 錠を持ったままの共有ゴースト。終了の確かめまで持つこと（`_` で捨てない）。
pub struct SharedGhost {
    _guard: MutexGuard<'static, ()>,
    root: &'static Path,
}

impl SharedGhost {
    /// 共有ゴーストの根（`resolve()`／`boot()` の ghost_root として渡す）。
    pub fn root(&self) -> &Path {
        self.root
    }
}

/// 一度だけ組み立てる共有テストゴーストを、錠を取り起動記録を消してから返す。
///
/// 組み立ては emo2 のシェルの PNG ツリーを張る重いファイル I/O なので、`OnceLock` で 1 回に抑え、
/// 健全な残りはプロセスをまたいで再利用する。根は
/// `<ワークスペース>\target\test-roots\areka_emo2_greeting_ghost_shared`。
/// 起動記録 `ghost\master\profile\areka` は錠を取った後で消す（無いのは通し、ほかの失敗は panic）。
/// 錠の毒は越える。
pub fn shared_test_ghost() -> SharedGhost {
    hold(
        SHARED_GHOST_LOCK
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

/// 錠が塞がっていれば `None` を返す [`shared_test_ghost`]（記録は消さない）。
pub fn try_shared_test_ghost() -> Option<SharedGhost> {
    match SHARED_GHOST_LOCK.try_lock() {
        Ok(guard) => Some(hold(guard)),
        Err(TryLockError::Poisoned(poisoned)) => Some(hold(poisoned.into_inner())),
        Err(TryLockError::WouldBlock) => None,
    }
}

fn hold(guard: MutexGuard<'static, ()>) -> SharedGhost {
    let root = shared_root();
    let persist_dir = root
        .join("ghost")
        .join("master")
        .join("profile")
        .join("areka");
    match std::fs::remove_dir_all(&persist_dir) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => panic!(
            "共有ゴーストの記録 {} を消せない: {e}",
            persist_dir.display()
        ),
    }
    SharedGhost {
        _guard: guard,
        root,
    }
}

fn shared_root() -> &'static Path {
    static SHARED: OnceLock<PathBuf> = OnceLock::new();
    SHARED.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("crates/areka-ghost の 2 つ上がワークスペースの根")
            .join("target")
            .join("test-roots")
            .join("areka_emo2_greeting_ghost_shared");
        if !shared_ghost_is_fresh(&root) {
            materialize_test_ghost_tree(&root);
        }
        root
    })
}

fn shared_ghost_is_fresh(root: &Path) -> bool {
    let surfaces = root.join("shell").join("master").join("surfaces.txt");
    let balloon = root.join("balloon");
    let descript = root.join("ghost").join("master").join("descript.txt");

    surfaces.is_file()
        && !balloon.exists()
        && std::fs::read(&descript).ok().as_deref() == Some(ghost_descript().as_bytes())
}

mod tests {
    use areka_parsers::charset::DefaultEncoding;
    use areka_parsers::package;

    #[test]
    fn the_frozen_onfirstboot_has_no_provisional_marker() {
        assert!(
            !super::FROZEN_ONFIRSTBOOT.contains("X-Areka-Snapshot: PROVISIONAL"),
            "凍結した応答が PROVISIONAL の印を持っている: {:?}",
            super::FROZEN_ONFIRSTBOOT
        );
    }

    #[test]
    fn the_frozen_onfirstboot_is_200_with_charset_and_value() {
        let mut lines = super::FROZEN_ONFIRSTBOOT.lines();
        assert_eq!(lines.next(), Some("SHIORI/3.0 200 OK"));
        assert!(
            super::FROZEN_ONFIRSTBOOT
                .lines()
                .any(|l| l == "Charset: UTF-8"),
            "Charset: UTF-8 の行を持つこと"
        );
        assert!(!super::frozen_onfirstboot_value().is_empty());
    }

    /// read 経路の並行スレッドを 1 本に抑えるため、読むだけの確かめは 1 本に畳む。
    #[test]
    fn assembled_shared_ghost_satisfies_mount_with_emo2_shell_and_no_balloon() {
        let shared = super::shared_test_ghost();
        let root = shared.root();

        let mount = package::resolve_with_shell(root, DefaultEncoding::Utf8, None)
            .expect("組み立てた共有ゴーストはマウントの解決を通ること");
        assert_eq!(mount.shiori.file, Some("dummy.dll".to_string()));

        let balloon = root.join("balloon");
        assert!(
            !balloon.exists(),
            "balloon は同梱しないこと: {}",
            balloon.display()
        );

        let shell_master = root.join("shell").join("master");
        assert!(
            shell_master.join("surfaces.txt").is_file(),
            "emo2 の実物の surfaces.txt があること: {}",
            shell_master.display()
        );
        let nested_png = shell_master.join("purple").join("0").join("base1.png");
        assert!(
            nested_png.is_file(),
            "emo2 の実物の入れ子の PNG まで張られていること: {}",
            nested_png.display()
        );
    }

    #[test]
    fn a_shared_ghost_with_a_changed_descript_is_not_fresh() {
        let shared = super::shared_test_ghost();
        let descript = shared
            .root()
            .join("ghost")
            .join("master")
            .join("descript.txt");
        assert!(
            super::shared_ghost_is_fresh(shared.root()),
            "組んだ直後は健全"
        );

        std::fs::write(&descript, "charset,UTF-8\nname,Other\n").expect("descript を書けること");
        let stale = super::shared_ghost_is_fresh(shared.root());
        std::fs::write(&descript, super::ghost_descript()).expect("descript を戻せること");

        assert!(!stale, "descript が違えば作り直す側へ倒すこと");
        assert!(super::shared_ghost_is_fresh(shared.root()), "戻せば健全");
    }

    /// 錠を外すと 2 本目がすぐ取れて記録を消すので赤になる。
    #[test]
    fn the_shared_ghost_is_not_reset_while_another_test_holds_it() {
        let first = super::shared_test_ghost();
        let areka = first
            .root()
            .join("ghost")
            .join("master")
            .join("profile")
            .join("areka");
        std::fs::create_dir_all(&areka).expect("profile/areka を作れること");
        let record = areka.join("sylphya.toml");
        std::fs::write(&record, "[boot]\ncount = 1\n").expect("記録を書けること");

        assert!(
            super::try_shared_test_ghost().is_none(),
            "持っている間は 2 本目が取れないこと"
        );
        assert!(record.is_file(), "持っている間は記録が消えないこと");

        drop(first);
        let second = super::shared_test_ghost();
        assert!(
            !second
                .root()
                .join("ghost")
                .join("master")
                .join("profile")
                .join("areka")
                .exists(),
            "取り直すと前の記録が消えていること"
        );
    }
}

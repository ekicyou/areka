//! 読み込みの入口がシェルのフォルダの alias.txt を読んで別名の表へ混ぜる檻。

use temp_path_kit::TempPath;

use super::super::load_shell_target;
use super::super::test_support::decoder_with;

/// alias.txt にだけ本体の別名を持つシェルを入口から読むと、写しの表に本体の別名が載る。
#[test]
fn entry_reads_body_alias_from_alias_txt() {
    let dir = TempPath::new("shell-target-alias-file-only");
    std::fs::write(
        dir.child("surfaces.txt"),
        "charset,UTF-8\nsurface0\n{\nelement0,overlay,base.png,0,0\n}\n",
    )
    .expect("surfaces.txt 作成");
    std::fs::write(
        dir.child("alias.txt"),
        "sakura.surface.alias\n{\n9,[0]\n}\n",
    )
    .expect("alias.txt 作成");
    let dec = decoder_with(dir.path(), &["base.png"]);

    let target = load_shell_target(dir.path(), &dec).expect("読み込み");

    let keys = target.build_world().alias_snapshot();
    assert_eq!(keys.character_alias(0, "9"), Some(&[0][..]));
}

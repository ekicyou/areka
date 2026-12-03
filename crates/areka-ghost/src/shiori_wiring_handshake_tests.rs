//! 握手（HELLO 待ち）の時間切れの誤りに helper の終わり方を載せる。
//!
//! 引数を受け付けずにすぐ終わる OS の実行ファイル（`whoami.exe`）を helper として渡す。選び分けを
//! 通すため、同じファイルを DLL の名前で `ghost/master` に写す（機械の種類が helper と同じになる）。
//! 握手の 5 秒を 1 回待ち、誤りの文に終わり方が載ることを見る。窓は message-only の 2 つだけ。
use std::path::PathBuf;
use std::sync::Arc;

use areka_parsers::charset::DefaultEncoding;
use areka_shiori_client::RejectingHostSink;
use areka_shiori_client::helper_select::HelperSet;

use super::real_connect;

#[test]
fn handshake_timeout_names_the_helper_exit() {
    let system_root = std::env::var_os("SystemRoot").expect("SystemRoot が在る");
    let helper_exe = PathBuf::from(system_root).join(r"System32\whoami.exe");
    assert!(
        helper_exe.is_file(),
        "whoami.exe が無い: {}",
        helper_exe.display()
    );
    let (_temp, shiori) =
        crate::test_support::shiori_mount("ghost-shiori-handshake", "shiori,whatever.dll\n");
    std::fs::copy(&helper_exe, shiori.dir.join("whatever.dll")).expect("DLL の見出しを置ける");
    let helpers = HelperSet::explicit(
        Some(helper_exe.clone()),
        Some(helper_exe.clone()),
        Some(helper_exe),
    );

    let result = real_connect(
        helpers,
        shiori,
        DefaultEncoding::Ansi,
        Arc::new(RejectingHostSink),
    )();

    match result {
        Err(e) => {
            assert!(
                e.contains("HELLO"),
                "選び分けを越えて握手の時間切れで落ちるはず: {e}"
            );
            assert!(
                e.contains("helper は終わり方 Abnormal("),
                "誤りに helper の終わり方が無い: {e}"
            );
        }
        Ok(_) => panic!("whoami.exe は HELLO を送らないので接続は失敗するはず"),
    }
}

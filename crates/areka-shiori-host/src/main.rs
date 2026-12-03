//! SHIORI DLL を別プロセスで抱える helper の実行バイナリ。引数と環境から起動引数を作って `run` を呼ぶだけ。

use areka_shiori_host::{disinherit_std_handles, params_from_args_env, run};

fn main() {
    disinherit_std_handles();
    let Some(params) = params_from_args_env() else {
        std::process::exit(2);
    };
    std::process::exit(run(params));
}

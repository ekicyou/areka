// tests/kanade.rs — kanade 統合テストのエントリポイント（#[path] mod 束ねのみ）。
//
// `tests/kanade/` の各 `*_test.rs` と共通の道具（`common/`）をここで宣言する。テストのファイルを
// 足すときは、ここにも 1 行足す。
#[path = "kanade/choice_test.rs"]
mod choice_test;
#[path = "kanade/close_test.rs"]
mod close_test;
#[path = "kanade/common/mod.rs"]
mod common;
#[path = "kanade/external_status_test.rs"]
mod external_status_test;
#[path = "kanade/failure_test.rs"]
mod failure_test;
#[path = "kanade/full_run_test.rs"]
mod full_run_test;
#[path = "kanade/idle_pump_test.rs"]
mod idle_pump_test;
#[path = "kanade/mouse_test.rs"]
mod mouse_test;
#[path = "kanade/prefetch_test.rs"]
mod prefetch_test;
#[path = "kanade/real_helper_test.rs"]
mod real_helper_test;
#[path = "kanade/resource_query_test.rs"]
mod resource_query_test;
#[path = "kanade/sleep_test.rs"]
mod sleep_test;
#[path = "kanade/status_query_script_busy_test.rs"]
mod status_query_script_busy_test;
#[path = "kanade/status_query_test.rs"]
mod status_query_test;
#[path = "kanade/steady_test.rs"]
mod steady_test;
#[path = "kanade/translate_test.rs"]
mod translate_test;

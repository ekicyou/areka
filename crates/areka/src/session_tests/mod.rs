//! 集めた層のテストのうち、本体の部品も使うものの置き場。
//!
//! 集めた層は本体を使えないので、menu・install・update・mcp の本物を
//! 見るテストはここに置く。各ファイルは自分の `use` を持つ。本番のコードは置かない。

mod boot_resolve_mark_text_tests;
mod ghost_session_balloon_props_boot_tests;
mod ghost_session_reload_tests;
mod ghost_session_scope_rect_boot_tests;
mod ghost_session_scope_scale_boot_tests;
mod ghost_session_shell_tooltips_boot_tests;
mod ghost_session_shell_tooltips_routes_tests;
mod ghost_session_strict_tests;
pub(crate) mod ghost_session_switch_tests;
mod log_history_convention_body_tests;
mod readme_body_tests;
mod readonly_body_tests;
mod readonly_run_tests;
mod readonly_sites_tests;
mod session_end_deadline_body_tests;
mod shell_balloon_switch_session_tests;
mod shell_balloon_switch_session_update_tests;
mod write_failure_sites_tests;

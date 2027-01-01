//! 席にゴーストを据えて runtime の相を回すテストの宣言。使う名前は子が自分で引く。

mod balloon_visibility_phase_notice_tests;
mod frame_attach_carry_tests;
// move drain の置き場の檻。ハーネスに乗るので **x64 のみ**で接続する（常時テストに x86 を用いない）。
#[cfg(all(test, target_pointer_width = "64"))]
mod frame_move_order_tests;
mod frame_visibility_integration_tests;
mod status_report_stage_tests;
mod status_report_tests;
mod switch_finish_tests;
mod switch_seat_pair_tests;
mod switch_tests;
mod window_state_tests;

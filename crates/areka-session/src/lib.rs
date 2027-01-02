//! ゴーストの切替・読み直し・起動・終わる相の層。モジュールの宣言だけ。

#[allow(
    non_snake_case,
    non_camel_case_types,
    non_upper_case_globals,
    clippy::upper_case_acronyms,
    clippy::too_many_arguments,
    clippy::type_complexity
)]
mod bindings;

#[cfg(test)]
#[global_allocator]
static ALLOC: alloc_count_kit::CountingAlloc = alloc_count_kit::CountingAlloc::new();

/// 終わる相（席の受信端を汲む `run_ghost_quit_phase`・`ghost_quit_system`・`register_ghost_quit_phase`）。
pub mod ghost_quit;

/// ゴーストの切替の入口。
pub mod ghost_switch;

/// 交代モード（起きているゴーストのうち 1 体だけを出し、台本の順に入れ替える）。
pub mod ghost_swap;

/// 読み直しの窓口。
pub mod reload;

/// 実行系の側の起動（受け口の送出端の束）。
pub mod runtime_boot;

/// 同じフォルダ名のゴーストを今のゴーストとして扱う。
pub(crate) mod same_folder_pin;

/// シェル・バルーンの切替の入口。
pub mod shell_balloon_switch;

/// シェルの層の記憶の置き場。
pub(crate) mod shell_memory;

/// ゴーストの切替で同梱のゴーストを書ける根へ背景で写す。
pub mod switch_copy;

/// 切り替え・読み直しの受信端と最中の印を席の表に置く手続き。
pub(crate) mod switch_seat;

/// 告知（起動を止める 4 場面・SHIORI が止まった・記憶を書けない）と、尋ねる口・抑止（`AREKA_NO_ALERT`）。
pub mod alert;

/// 記憶を書けない失敗を集める致命の机。
pub mod write_failure;

/// 終了の後始末が、背景で書いている仕事の終わりを上限つきで待つ口。
pub mod exit_wait;

/// 1 回の走りが読み取りだけかを 1 度だけ立てて配る口。
pub mod readonly;

/// ログの履歴。
pub mod log_history;

/// ログのファイル。
pub mod log_file;

/// ゴーストの説明書。
pub mod readme;

/// プロセスに 1 つの package identity の判定。
pub mod package;

/// ベースウェアの根の並び。
pub mod roots;

/// 起動の求め（`BootRequest`）。
pub mod boot_request;

/// 起動時の構成入力解決と ghost 結線ヘルパ。
pub mod boot_config;

/// 起動解決の純粋な判断（ゴースト 9 通り・バルーン 8 分岐）と既定の定数。
/// 起動前の解決は `install::startup::resolve_boot` が、記憶の書き込みは boot 成功直後の `on_boot_ok` が結線する。
pub mod boot_resolve;

/// 記憶の置き場ごとに areka を 1 つにする見張りと、2 つ目からの頼みの受け口。
pub mod boot_guard;

/// 2 つ目の areka からの頼みを扱う、World の側の部品。
pub mod boot_handoff;

/// 窓への閉鎖要求の受け手。
pub mod app_exit;

/// 自動 close の仕掛け（`AREKA_APP_SMOKE_EXIT_MS`・CI smoke）。
pub mod smoke_exit;

/// OS のセッションの終了（`WM_ENDSESSION`）を窓の手続きの中できれいな終わりにする受け手。
pub mod session_end;

/// 後始末と OS のセッションの終了が共有する起動中の印の判定。
pub mod session_mark;

/// 層の間の知らせの受け手と、その登録。
pub(crate) mod session_notices;

/// 起こし直しの単位。系の登録の入口 `register_systems` を持つ。
pub mod ghost_session;

/// 検査用の入口で 2 体目以降のゴーストを起こす本番の関数。
pub mod ghost_seat_extra;

/// アプリの終わりに全部の席を降ろす繰り返し。
pub mod ghost_seats_shutdown;

/// 起動中の印と「最後に使ったゴースト」の並び（App の範囲の記憶）を書く唯一の名簿。
pub mod seat_roster;

/// 降ろした席の実行系と seriko の後始末を背景のスレッドで待つ降ろしの手。
pub mod seat_reaper;

/// 終了の指示の受け付けと席の止まりの判定。
pub mod seat_closing;

/// ゴーストの呼び出しの型。
pub mod ghost_call;

/// ゴーストの呼び出しの進み。
pub(crate) mod ghost_call_progress;

/// 起き終わりの控えと、呼び出しの起動の途中かの問い。
pub(crate) mod seat_arrival;

/// 周りへの知らせの受け手・Reference・送り。
pub mod other_ghost_notice;

/// 他のゴーストへ送れなかった理由と失敗のイベントの Reference。
pub(crate) mod other_ghost_failure;

/// 他のゴーストへの宛先を名前の欄から引く口。
pub(crate) mod other_ghost_target;

/// 席ごとの他のゴーストとの線と喋りの知らせの値。
pub(crate) mod other_ghost_line;

/// 他のゴーストへのイベントの送りと失敗のイベント。
pub(crate) mod other_ghost_raise;

/// 喋り始め・喋り終わりの知らせ。
pub(crate) mod other_ghost_talk;

/// 起動窓と起動の直後の結線のシーム。
pub mod boot_seam;

// 偽の SHIORI を持つゴーストを同じ World で起こす統合テストの土台。
#[cfg(any(test, feature = "test-support"))]
pub mod ghost_switch_test_support;

/// テストが定義のファイル `descript.txt` を書く支え。
#[cfg(any(test, feature = "test-support"))]
pub mod descript_file_test_support;

/// テストがゴーストの置き場を組む唯一の入口。
#[cfg(any(test, feature = "test-support"))]
pub mod ghost_seats_test_support;

// 席のテストが使う偽の MAKOTO の DLL。
#[cfg(test)]
mod makoto_test_support;

/// テストが 2 体以上のゴーストの席を組む入口。
#[cfg(any(test, feature = "test-support"))]
pub mod ghost_seats_pair_test_support;

/// 2 体の World の席ごとに毎フレームの相の偽の結線を据える入口。
#[cfg(test)]
mod ghost_seats_pair_wiring_test_support;

/// 2 体の World の席ごとに入力の偽の結線を据える入口。
#[cfg(any(test, feature = "test-support"))]
pub mod ghost_seats_pair_input_test_support;

/// 2 体の World の席ごとに説明書の偽の結線を据える入口。
#[cfg(any(test, feature = "test-support"))]
pub mod ghost_seats_pair_readme_test_support;
/// 2 体の World の席ごとに切り替え・読み直しの偽の受信端を据える入口。
#[cfg(any(test, feature = "test-support"))]
pub mod ghost_seats_pair_switch_test_support;

/// 背骨の足場 `SpineHarness`（台本の SHIORI・実 GPU の World・実 sink の結線）。
#[cfg(any(test, feature = "test-support"))]
pub mod spine_harness_test_support;

/// 背骨の足場の観測の補助。
#[cfg(any(test, feature = "test-support"))]
pub mod spine_harness_helpers_test_support;

/// 台本を strict で再生する支えと、その記録の読み。
#[cfg(any(test, feature = "test-support"))]
pub mod strict_replay_test_support;

#[cfg(test)]
mod boot_switch_notices_tests;
#[cfg(test)]
mod crash_report_tests;
#[cfg(test)]
mod memory_copy_tests;
#[cfg(test)]
mod seated_frame_tests;
#[cfg(test)]
mod shared_shell_boot_tests;
#[cfg(test)]
mod spine_tests;
#[cfg(test)]
mod sylphya_spelling_tests;

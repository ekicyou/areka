# 片付けの後に残る D2D の参照の数（直しの前）

測った日: 2027-01-01。コミット: `961b4d6e1`。debug ビルド、実のハードウェア GPU。窓は出していない。テストは 1 本ずつ、別のプロセスで走らせた（`--exact`・`--nocapture`）。

数は、計測が自分で持つ 1 件を含む。1 なら、ほかに持ち主は居ない。

## 6 つの数

| 支えか所 | 測ったテスト | 片付けの前 | 片付けの後 | ループを 1 回回した後 |
|---|---|---|---|---|
| `LapRig` | `areka-session` の `a_parallel_flow_goes_on_over_a_shell_reload` | 50 | **9** | 1 |
| `GpuRig` | `areka` の `balloon_text_lies_on_the_background_at_the_text_area_origin` | 70 | **9** | 1 |
| `Frontend` | `areka-runtime` の `a_preview_of_a_future_script_keeps_the_shown_glyphs_in_place` | 76・76・78 | 1・1・**24** | 1・1・1 |
| `areka-input` の `Rig` | `a_right_press_on_a_link_is_recorded_without_selecting_or_breaking` | 15 | **9** | 1 |
| `areka-emo-text` の `Rig` | `definition_and_script_reach_the_painted_result` | 22 | **16** | 1 |
| 支えを通さない 1 本 | `a_pressed_choice_row_settles_and_pressing_it_again_selects_nothing_without_warn` | 15 | **9** | 1 |

6 つとも、直しの前は片付けの後に装置が残る。どれもループを 1 回回すと 1 になる。残る持ち主は、切り離された受け取りの仕事だけである。ほかの持ち主は無い。

`Frontend` のテストは、1 本の中で支えを 3 回作る。1 つ目と 2 つ目は、次の回がループを回すので放される。残るのは最後の 1 つである。2 回目を読んだとき、1 つ目の数はすでに 1 だった。

`LapRig` のテストでは、片付けの前に、スコープ 0 の文字の面が在ることも確かめた。

## 足して測った物

| 測ったテスト | 片付けの後 | ループを 1 回回した後 |
|---|---|---|
| `attach_wiring_test.rs` の `two_actors_are_routed_to_their_own_targets_and_draw_independently` | 1 | 1 |
| `draw_readback_test.rs` の `full_path_ink_monotonic_clear_transparent_and_contained_in_validrect` | 1 | 1 |
| `draw_readback_test.rs` の `vertical_rl_full_path_reveals_scrolls_horizontally_and_clears_within_validrect` | 1 | 1 |
| `typeset_drop_space_readback_test.rs` の `a_row_that_dropped_its_underlined_space_matches_the_row_without_it` | 1 | 1 |
| `typeset_drop_space_readback_test.rs` の `a_hung_mark_is_drawn_as_in_a_balloon_wrapping_at_the_limit` | 1 | 1 |
| `viewbox_scroll_test.rs` の `real_pump_scroll_records_only_the_entering_line_and_unchanged_frames_touch_nothing` | 1 | 1 |
| `Frontend` を字を描かずに使う `a_frame_where_only_one_line_has_received_reads_the_same_glyph_count`（支えを 2 回作る） | 1・1 | 1・1 |

上の 6 本は `areka-emo-text/tests/` に在る。自分で仕事を閉じてループを回すので、装置は残らない。字を描かない `Frontend` は、仕事は残るが装置を握らない。どちらも直さなくてよい。

## 測り方

直しの後も、同じテスト・同じコードで測る。

1. 下の使い捨てのファイルを `target/spine-gpu-device-release/zz_probe.rs` に置き、測るテストのファイルの終わりから `#[path]` で載せる。道は、載せる側のファイルのフォルダから数える。`same_script_test_support.rs` なら `../../../target/…`、`dump_balloon_gpu_tests.rs` なら `../../../../target/…` である。
2. 測るテストの中で、世界に装置が入った直後に `hold` を呼ぶ。片付けの直前に `say("before teardown")` を呼ぶ。
3. 同じファイルに、元のテストの関数を `run` へ渡すだけのテストを足す。元のテストをそのまま走らせるので、片付けの順は今のテストと同じになる。欄も変数も、元の宣言の順で落ちる。`run` は、元のテストが戻った後と、ループを 1 回回した後の数を出す。
4. `cargo test --no-run` で組み立て、出た実行ファイルを、クレートのフォルダで `--exact <テストの道> --nocapture` を付けて 1 本ずつ走らせる。
5. 足した行と `#[path]` を全部戻す。

| 支えか所 | `hold` を置いた所 | `say` を置いた所 |
|---|---|---|
| `LapRig` | `lap_rig(…)` の直後。`lap.rig.world` を渡す | `lap.rig.shutdown()` の直前 |
| `GpuRig` | `GpuRig::new(LINE, 96)` の直後。`gpu.rig.world` を渡す | `gpu.shutdown()` の直前 |
| `Frontend` | `Frontend::new` の中、`gpu_attach_world()` の直後 | 閉包 `run` の中、フレームのループの直後 |
| `areka-input` の `Rig` | `rig()` の直後。`rig.world` を渡す | テストの終わり |
| `areka-emo-text` の `Rig` | `Scene::balloon(script)` の直後。`scene.rig.world` を渡す | テストの終わり |
| 支えを通さない 1 本 | `gpu_balloon_world(…)` の直後。`world` を渡す | テストの終わり |
| `areka-emo-text/tests/` の 6 本 | `support/mod.rs` の `make_world_with_gpu` の中 | 置かない |

片付けの順で注意する所が 1 つ在る。`areka-emo-text` の `Scene` は、`rig` の欄が `talk` より前に在る。今の測りでは全部の欄が落ちた後にループを回すので、数に響かない。`Rig` の欄でループを回す直しでは、`talk` の送信端が残っているうちに回ることになる。設計のとおり `talk` を前へ移した後に測る。

### 数えるコード

```rust
//! 使い捨ての計測（コミットしない）。
#![allow(dead_code)]
use bevy_ecs::world::World;
use std::cell::RefCell;
use windows_core::{IUnknown, IUnknown_Vtbl, Interface};

// 中身は IUnknown だけ。装置の IID（ID2D1Device）で借りるための型。
windows_core::imp::define_interface!(Dev, IUnknown_Vtbl, 0x47dd575d_ac05_4cdd_8049_9b02cd16f44c);

thread_local! {
    static HELD: RefCell<Vec<(&'static str, IUnknown)>> = const { RefCell::new(Vec::new()) };
}

/// D2D の装置の参照の数（自分が持つ 1 件を含む）。
fn count(device: &IUnknown) -> u32 {
    // SAFETY: `device` が参照を 1 件持つので、指す先は呼び出しの間生きている。AddRef と Release は
    // 対で呼び、参照の数を変えない。
    unsafe {
        let raw = device.as_raw();
        (device.vtable().AddRef)(raw);
        (device.vtable().Release)(raw)
    }
}

/// 世界の D2D の装置を 1 件持つ（計測の終わりまで。自分の 1 件がここで増える）。
pub(crate) fn hold(name: &'static str, world: &World) {
    let core = world.resource::<wintf::ecs::GraphicsCore>();
    let device = core.d2d_device().expect("装置").as_interface::<Dev>();
    let device = device.cast::<IUnknown>().expect("IUnknown");
    HELD.with_borrow_mut(|held| held.push((name, device)));
}

/// 持っている装置ごとの今の数を出す。
pub(crate) fn say(when: &str) {
    HELD.with_borrow(|held| {
        for (i, (name, device)) in held.iter().enumerate() {
            eprintln!("PROBE {name}#{i} {when}: d2d={}", count(device));
        }
    });
}

/// 今あるテスト `test` をそのまま走らせ、戻った後と、ループを 1 回回した後の数を出す。
pub(crate) fn run(test: fn(), pump: fn()) {
    test();
    say("after teardown");
    pump();
    say("after one pump");
    HELD.with_borrow_mut(Vec::clear);
}
```

### 足したテストの形（`LapRig` の例）

```rust
#[path = "../../../target/spine-gpu-device-release/zz_probe.rs"]
pub(crate) mod zz_probe;

#[test]
fn zz_lap() {
    zz_probe::run(
        a_parallel_flow_goes_on_over_a_shell_reload,
        areka_runtime::spine::pump_until_idle,
    );
}
```

`areka-emo-text` は自分の `pump_until_idle`（`actor_test_support.rs` か `tests/support/mod.rs`）を渡す。ほかのクレートは `areka_runtime::spine::pump_until_idle` を渡す。

## 出力

```text
LapRig#0 before teardown: d2d=50
LapRig#0 after teardown: d2d=9
LapRig#0 after one pump: d2d=1
GpuRig#0 before teardown: d2d=70
GpuRig#0 after teardown: d2d=9
GpuRig#0 after one pump: d2d=1
Frontend#0 before teardown: d2d=76
Frontend#0 before teardown: d2d=1
Frontend#1 before teardown: d2d=76
Frontend#0 before teardown: d2d=1
Frontend#1 before teardown: d2d=1
Frontend#2 before teardown: d2d=78
Frontend#0 after teardown: d2d=1
Frontend#1 after teardown: d2d=1
Frontend#2 after teardown: d2d=24
Frontend#0 after one pump: d2d=1
Frontend#1 after one pump: d2d=1
Frontend#2 after one pump: d2d=1
input Rig#0 before teardown: d2d=15
input Rig#0 after teardown: d2d=9
input Rig#0 after one pump: d2d=1
emo-text Rig#0 before teardown: d2d=22
emo-text Rig#0 after teardown: d2d=16
emo-text Rig#0 after one pump: d2d=1
settle test#0 before teardown: d2d=15
settle test#0 after teardown: d2d=9
settle test#0 after one pump: d2d=1
```

足したテストは、13 本とも通った（元のテストの確かめも全部通っている）。

//! フレームの開始・Tick・取り出し・読み取り・Flush と、写した命令の中身。

use std::cell::Cell;
use std::collections::HashSet;
use std::io::{self, Write};
use std::mem::MaybeUninit;
use std::ptr;
use std::sync::atomic::{AtomicPtr, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::thread;
use std::time::Duration;

use nicxlive_sys::*;

use crate::support::*;
use crate::tables::{parts, set_all_to_max};

/// モデルのファイルの「Hair Shadow」。
const HAIR_SHADOW: u32 = 3233648053;
/// 「Front Hair」のマスクになる「Back Hoodie」。
const BACK_HOODIE: u32 = 1674065655;

#[test]
fn empty_puppet_runs_one_frame_through_the_raw_api() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    begin_frame(renderer, 64, 64);
    assert_eq!(emit(renderer), (NICX_OK, 0), "no puppet yet");
    assert!(Frame::read(renderer).is_empty());

    let (result, puppet) = load_memory(renderer, &empty_model());
    assert_eq!(result, NICX_OK, "{}", last_error());
    begin_frame(renderer, 64, 64);
    assert_eq!(tick(puppet, 0.016), NICX_OK, "{}", last_error());
    assert_eq!(emit(renderer), (NICX_OK, 0));
    assert!(Frame::read(renderer).is_empty());
    assert_eq!(flush(renderer), NICX_OK);
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn first_frame_has_the_commands_and_the_mesh_of_the_model() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_model(renderer, &real_arch_chan_model());
    let known: HashSet<u32> = parts(puppet)
        .into_iter()
        .map(|(number, _)| number)
        .collect();
    let frame = run_frame(renderer, puppet, 64, 64, 0.016);

    assert_eq!(frame.commands.len(), 49);
    let count = |kind| frame.commands.iter().filter(|c| c.kind == kind).count();
    assert_eq!(
        [
            NICX_CMD_DRAW_PART,
            NICX_CMD_BEGIN_DYNAMIC_COMPOSITE,
            NICX_CMD_END_DYNAMIC_COMPOSITE,
            NICX_CMD_BEGIN_MASK,
            NICX_CMD_APPLY_MASK,
            NICX_CMD_BEGIN_MASK_CONTENT,
            NICX_CMD_END_MASK,
        ]
        .map(count),
        [39, 3, 3, 1, 1, 1, 1]
    );
    for command in frame.of_kind(NICX_CMD_DRAW_PART) {
        assert!(known.contains(&command.part.part_id));
    }
    frame.check_ranges_and_unused_fields();

    let [shadow] = frame.parts_of(HAIR_SHADOW)[..] else {
        panic!("Hair Shadow must be drawn once");
    };
    assert_eq!((shadow.blend_mode, shadow.opacity), (1, 0.6392157));
    assert_eq!((shadow.tint, shadow.screen_tint), ([1.0; 3], [0.0; 3]));
    assert_eq!((shadow.mask_threshold, shadow.origin), (0.5, [0.0; 2]));
    assert_eq!(
        (shadow.render_rotation, shadow.emission_strength),
        (0.0, 1.0)
    );
    assert_eq!(
        shadow.flags,
        NICX_PART_RENDERABLE | NICX_PART_EMISSION_OR_BUMP
    );
    // 平行移動は行ごとの 4 つ目に入る。
    #[rustfmt::skip]
    assert_eq!(
        (shadow.model_matrix, shadow.render_matrix),
        (
            [
                1.0, 0.0, 0.0, 3.673252,
                0.0, 1.0, 0.0, -1845.0056,
                0.0, 0.0, 1.0, 0.0,
                0.0, 0.0, 0.0, 1.0,
            ],
            [
                0.03125, 0.0, 0.0, 0.0,
                0.0, -0.03125, 0.0, 0.0,
                0.0, 0.0, -3.0518044e-5, -1.5258789e-5,
                0.0, 0.0, 0.0, 1.0,
            ],
        )
    );
    assert_eq!(
        frame.vertices(&shadow),
        [
            [-293.0, -163.0],
            [-293.0, 163.0],
            [293.0, -163.0],
            [293.0, 163.0]
        ]
    );
    assert_eq!(
        frame.uvs(&shadow),
        [
            [0.3864746, 0.907959],
            [0.3864746, 0.9875488],
            [0.529541, 0.907959],
            [0.529541, 0.9875488],
        ]
    );
    assert_eq!(frame.deforms(&shadow), [[0.0; 2]; 4]);
    assert_eq!(frame.part_indices(&shadow), [0, 2, 1, 2, 3, 1]);

    let blends: HashSet<i32> = frame
        .of_kind(NICX_CMD_DRAW_PART)
        .map(|command| command.part.blend_mode)
        .collect();
    assert_eq!(blends, HashSet::from([0, 1, 17]));
    let [mask] = frame.of_kind(NICX_CMD_BEGIN_MASK).collect::<Vec<_>>()[..] else {
        panic!("one mask begins");
    };
    assert_eq!(mask.uses_stencil, 1);
    for command in frame.of_kind(NICX_CMD_BEGIN_DYNAMIC_COMPOSITE) {
        let pass = &command.dynamic_pass;
        assert_eq!((pass.scale, pass.rotation_z), ([1.0; 2], 0.0));
        assert_eq!((pass.auto_scaled, pass.orig_buffer), (1, 0));
        assert_eq!(pass.textures[1..], [0, 0]);
    }

    // モデルでは同じ値が並ぶ欄を、隣どうしで違う値に書き換えて見分ける。
    assert_eq!(unload(puppet), NICX_OK);
    let shadow_fields = (
        r#""origin":[0.0,0.0]},"textures":[0,1,2],"blend_mode":"Multiply","tint":[1.0,1.0,1.0],"screenTint":[0.0,0.0,0.0]"#,
        r#""origin":[3.0,5.0]},"textures":[0,1,2],"blend_mode":"Multiply","tint":[0.75,0.5,0.25],"screenTint":[0.125,0.25,0.375]"#,
    );
    let mouth_composite = (
        r#""trans":[-0.3267479,13.0,0.0],"rot":[0.0,0.0,0.0],"scale":[1.0,1.0]"#,
        r#""trans":[-0.3267479,13.0,0.0],"rot":[0.0,0.0,0.25],"scale":[1.5,0.75]"#,
    );
    let model = edited(&edited(&arch_chan_model(), shadow_fields), mouth_composite);
    let frame = run_frame(renderer, load_model(renderer, &model), 64, 64, 0.016);
    let [shadow] = frame.parts_of(HAIR_SHADOW)[..] else {
        panic!("Hair Shadow must be drawn once");
    };
    assert_eq!(shadow.tint, [0.75, 0.5, 0.25]);
    assert_eq!(shadow.screen_tint, [0.125, 0.25, 0.375]);
    assert_eq!(shadow.origin, [3.0, 5.0]);
    let passes: Vec<_> = frame
        .of_kind(NICX_CMD_BEGIN_DYNAMIC_COMPOSITE)
        .map(|command| (command.dynamic_pass.scale, command.dynamic_pass.rotation_z))
        .collect();
    assert_eq!(
        passes,
        [([1.0; 2], 0.0), ([1.0; 2], 0.0), ([1.5, 0.75], 0.25)]
    );

    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

/// パーツのテクスチャは読み込みが、合成の描き先は取り出しが作らせる。
#[test]
fn texture_handles_are_those_of_the_host() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_model(renderer, &real_arch_chan_model());
    let created = |host: &Host| -> Vec<(u64, bool, bool)> {
        host.take_calls()
            .into_iter()
            .filter_map(|call| match call {
                Call::Create(handle, [.., target, stencil]) => {
                    Some((handle as u64, target != 0, stencil != 0))
                }
                _ => None,
            })
            .collect()
    };
    let puppet_textures = created(&host);
    begin_frame(renderer, 64, 64);
    let targets = created(&host);
    assert_eq!(tick(puppet, 0.016), NICX_OK);
    assert_eq!(emit(renderer), (NICX_OK, 49));
    let surfaces = created(&host);
    let frame = Frame::read(renderer);

    for command in frame.of_kind(NICX_CMD_DRAW_PART) {
        assert_eq!(command.part.texture_count, 3);
        let [albedo, ..] = command.part.texture_handles;
        let from_puppet = puppet_textures.contains(&(albedo, false, false));
        assert!(from_puppet || surfaces.contains(&(albedo, true, false)));
    }
    let mut open = Vec::new();
    for command in &frame.commands {
        let pass = &command.dynamic_pass;
        match command.kind {
            NICX_CMD_BEGIN_DYNAMIC_COMPOSITE => {
                assert!(surfaces.contains(&(pass.textures[0], true, false)));
                assert!(pass.texture_count >= 1);
                assert_eq!(pass.draw_buffer_count as u32, pass.texture_count);
                assert_eq!(pass.has_stencil, u32::from(pass.stencil != 0));
                assert!(pass.stencil == 0 || surfaces.contains(&(pass.stencil, true, true)));
                assert_eq!((pass.orig_viewport, pass.reserved), ([0, 0, 64, 64], 0));
                open.push(bytes(pass).to_vec());
            }
            NICX_CMD_END_DYNAMIC_COMPOSITE => {
                assert_eq!(open.pop().unwrap(), bytes(pass));
            }
            _ => {}
        }
    }
    assert!(open.is_empty());
    assert_eq!(targets.len(), 2);
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

/// 読み込める `Mask` のノードを持つモデルが無いので、マスクになるパーツの種類を書き換えて作る。
#[test]
fn mask_commands_carry_the_part_or_the_mask_they_apply() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let to_mask_node = (
        r#""name":"Back Hoodie\u0000","type":"Part""#,
        r#""name":"Back Hoodie\u0000","type":"Mask""#,
    );
    let to_dodge = (r#""mode":"Mask""#, r#""mode":"DodgeMask""#);
    let model = arch_chan_model();

    for (model, source, dodge) in [
        (model.clone(), NICX_MASK_SOURCE_PART, 0),
        (edited(&model, to_dodge), NICX_MASK_SOURCE_PART, 1),
        (edited(&model, to_mask_node), NICX_MASK_SOURCE_MASK, 0),
        (
            edited(&edited(&model, to_mask_node), to_dodge),
            NICX_MASK_SOURCE_MASK,
            1,
        ),
    ] {
        let (result, puppet) = load_memory(renderer, &model);
        assert_eq!(result, NICX_OK, "{}", last_error());
        let frame = run_frame(renderer, puppet, 64, 64, 0.016);
        frame.check_ranges_and_unused_fields();

        let applied: Vec<_> = frame.of_kind(NICX_CMD_APPLY_MASK).collect();
        let [command] = applied[..] else {
            panic!("one mask is applied");
        };
        assert_eq!(
            (command.mask_source, command.mask_is_dodge),
            (source, dodge)
        );
        let (vertices, indices) = if source == NICX_MASK_SOURCE_PART {
            assert_eq!(command.part.part_id, BACK_HOODIE);
            assert_eq!(command.part.flags & NICX_PART_IS_MASK, NICX_PART_IS_MASK);
            (
                frame.vertices(&command.part),
                frame.part_indices(&command.part),
            )
        } else {
            let mask = &command.mask;
            // どちらも下の 2 行は同じなので、上の 2 行で見分ける。
            assert_eq!(
                (&mask.model_matrix[..8], &mask.mvp[..8]),
                (
                    &[0.995, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, -1707.0][..],
                    &[0.03109375, 0.0, 0.0, 0.0, 0.0, -0.03125, 0.0, 53.34375][..]
                )
            );
            assert_eq!(mask.model_matrix[12..], [0.0, 0.0, 0.0, 1.0]);
            assert_ne!(mask.index_handle, 0);
            (
                frame.points(
                    NICX_BUFFER_VERTICES,
                    mask.vertex_offset,
                    mask.vertex_stride,
                    mask.vertex_count,
                ),
                frame.index_range(mask.index_offset, mask.index_count),
            )
        };
        assert_eq!((vertices.len(), indices.len()), (159, 648));
        assert_eq!(vertices[..2], [[-427.5, -114.0], [-430.5, -102.0]]);
        assert_eq!(indices[..6], [0, 116, 1, 0, 129, 116]);
        assert_eq!(unload(puppet), NICX_OK);
    }
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn scale_and_translation_reach_the_next_draw_commands() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);
    let first_render_matrix = || {
        let frame = run_frame(renderer, puppet, 64, 64, 0.0);
        assert_eq!(frame.commands[0].kind, NICX_CMD_DRAW_PART);
        frame.commands[0].part.render_matrix
    };

    let plain = first_render_matrix();
    // SAFETY: `puppet` は生きている。
    unsafe {
        assert_eq!(nicx_puppet_set_scale(puppet, 2.0, 4.0), NICX_OK);
        assert_eq!(nicx_puppet_set_translation(puppet, 32.0, -16.0), NICX_OK);
    }
    let moved = first_render_matrix();
    // 行ごとに 4 つ並ぶ。各行の 4 つ目が平行移動で、画面の幅と高さは 64 である。
    let mut expected = plain;
    expected[0] = plain[0] * 2.0;
    expected[5] = plain[5] * 4.0;
    expected[3] = plain[3] * 2.0 + 32.0 / 32.0;
    expected[7] = plain[7] * 4.0 + 16.0 / 32.0;
    assert_ne!((plain[0], plain[5]), (0.0, 0.0));
    assert_eq!(moved, expected);

    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn result_is_readable_only_until_the_next_change_and_keeps_its_place() {
    let (host, other_host) = (Host::new(100), Host::new(500));
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let other = other_host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);
    // 上流は、変わっていない合成をもう一度は描かないので、命令の数は最初のフレームが最も多い。
    assert_eq!(run_frame(renderer, puppet, 64, 64, 0.0).commands.len(), 49);
    let (place, _) = commands_place(renderer);

    let other_puppet = Cell::new(ptr::null_mut());
    let changes: [(&str, &mut dyn FnMut()); 9] = [
        ("begin", &mut || begin_frame(renderer, 64, 64)),
        ("tick", &mut || assert_eq!(tick(puppet, 0.0), NICX_OK)),
        ("flush", &mut || assert_eq!(flush(renderer), NICX_OK)),
        ("begin of another", &mut || begin_frame(other, 32, 32)),
        ("emit of another", &mut || {
            assert_eq!(emit(other), (NICX_OK, 0))
        }),
        ("failed load", &mut || {
            assert_eq!(load_memory(other, b"broken").0, NICX_FAILURE)
        }),
        ("load of another", &mut || {
            other_puppet.set(load_textured_puppet(other))
        }),
        ("unload of another", &mut || {
            assert_eq!(unload(other_puppet.get()), NICX_OK)
        }),
        ("end of another", &mut || {
            assert_eq!(destroy(other.cast()), NICX_OK)
        }),
    ];
    for (name, change) in changes {
        let result = run_frame(renderer, puppet, 64, 64, 0.0);
        assert_eq!(commands_place(renderer).0, place, "{name}");
        // 断られた呼び出しは何も変えない。
        // SAFETY: shim は引数を断る。
        unsafe {
            let result = nicx_frame_begin(renderer, 0, 64);
            assert_eq!(result, NICX_INVALID_ARGUMENT);
            let result = nicx_frame_emit(renderer, ptr::null_mut());
            assert_eq!(result, NICX_INVALID_ARGUMENT);
        }
        assert_eq!(load_memory(renderer, b"").0, NICX_INVALID_ARGUMENT);
        let kept = Frame::read(renderer).resolved();
        assert!(kept == result.resolved(), "{name}");
        change();
        assert!(Frame::read(renderer).is_empty(), "{name}");
    }

    assert!(!run_frame(renderer, puppet, 64, 64, 0.0).is_empty());
    assert_eq!(unload(puppet), NICX_OK);
    assert!(Frame::read(renderer).is_empty());
    assert_eq!(emit(renderer), (NICX_OK, 0));
    assert!(Frame::read(renderer).is_empty());
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn frame_functions_refuse_invalid_arguments_and_write_nothing() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    begin_frame(renderer, 32, 16);
    host.take_calls();
    for (width, height) in [(0, 64), (64, 0), (-1, 64), (64, i32::MIN)] {
        // SAFETY: `renderer` は生きている。
        let result = unsafe { nicx_frame_begin(renderer, width, height) };
        assert_eq!(result, NICX_INVALID_ARGUMENT);
        assert!(last_error().contains("viewport"), "{}", last_error());
    }
    assert_eq!(host.take_calls(), []);
    assert_eq!(render_targets(renderer).1[3..], [32, 16]);

    assert_eq!(emit(renderer), (NICX_OK, 0));
    let (mut commands, mut indices, mut data, mut count) =
        (ptr::null(), ptr::null(), ptr::null(), 7);
    let null = ptr::null_mut();
    // SAFETY: shim は NULL の出力と知らないバッファを断り、何も書かない。
    let results = unsafe {
        [
            nicx_frame_commands(renderer, ptr::null_mut(), &mut count),
            nicx_frame_commands(renderer, &mut commands, null),
            nicx_frame_indices(renderer, ptr::null_mut(), &mut count),
            nicx_frame_indices(renderer, &mut indices, null),
            nicx_frame_shared_buffer(renderer, 0, ptr::null_mut(), &mut count),
            nicx_frame_shared_buffer(renderer, 0, &mut data, null),
            nicx_frame_shared_buffer(renderer, 3, &mut data, &mut count),
        ]
    };
    assert_eq!((results, count), ([NICX_INVALID_ARGUMENT; 7], 7));

    assert_eq!(destroy(renderer.cast()), NICX_OK);
    for dead in [renderer, ptr::null_mut()] {
        // SAFETY: 出力は書き込める。shim は表に無いハンドルの中身を読まない。
        let results = unsafe {
            [
                nicx_frame_begin(dead, 64, 64),
                nicx_frame_emit(dead, &mut count),
                nicx_frame_commands(dead, &mut commands, &mut count),
                nicx_frame_indices(dead, &mut indices, &mut count),
                nicx_frame_shared_buffer(dead, 0, &mut data, &mut count),
                nicx_frame_flush(dead),
            ]
        };
        assert_eq!((results, count), ([NICX_INVALID_ARGUMENT; 6], 7));
        assert!(last_error().contains("renderer"), "{}", last_error());
        assert_eq!(tick(dead.cast(), 0.0), NICX_INVALID_ARGUMENT);
        assert!(last_error().contains("puppet"), "{}", last_error());
    }
}

#[test]
fn calls_out_of_order_do_not_crash() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    assert_eq!(flush(renderer), NICX_OK);
    assert_eq!(emit(renderer), (NICX_OK, 0));

    let puppet = load_arch_chan(renderer);
    let emit_and_check = || {
        assert_eq!(emit(renderer).0, NICX_OK, "{}", last_error());
        Frame::read(renderer).check_ranges_and_unused_fields();
    };
    emit_and_check();
    for delta in [0.016, -1.0, f64::NAN, f64::INFINITY] {
        assert_eq!(tick(puppet, delta), NICX_OK, "{}", last_error());
    }
    emit_and_check();
    emit_and_check();
    assert_eq!(flush(renderer), NICX_OK);
    assert_eq!(flush(renderer), NICX_OK);
    emit_and_check();
    begin_frame(renderer, 64, 64);
    begin_frame(renderer, 64, 64);
    emit_and_check();
    let frame = run_frame(renderer, puppet, 64, 64, 0.016);
    assert_eq!(frame.parts_of(HAIR_SHADOW).len(), 1);
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

#[test]
fn alternating_renderers_give_the_commands_of_each_alone() {
    let _runtime = runtime();
    let viewports = [(320, 240), (48, 96)];
    let load = |host: &Host| {
        let renderer = host.create_renderer(64, 64);
        (renderer, load_arch_chan(renderer))
    };
    let alone = viewports.map(|(width, height)| {
        let host = Host::new(100);
        let (renderer, puppet) = load(&host);
        let frames =
            [0.1, 0.2].map(|delta| run_frame(renderer, puppet, width, height, delta).resolved());
        let calls = host.take_calls();
        assert_eq!(destroy(renderer.cast()), NICX_OK);
        (frames, calls)
    });
    assert!(alone[0].0 != alone[1].0);

    let hosts = [Host::new(100), Host::new(100)];
    let both = hosts.each_ref().map(load);
    for (step, delta) in [0.1, 0.2].into_iter().enumerate() {
        for ((renderer, _), (width, height)) in both.into_iter().zip(viewports) {
            begin_frame(renderer, width, height);
        }
        for (_, puppet) in both {
            assert_eq!(tick(puppet, delta), NICX_OK, "{}", last_error());
        }
        for ((renderer, _), (frames, _)) in both.into_iter().zip(&alone) {
            assert_eq!(emit(renderer), (NICX_OK, frames[step].len()));
            assert!(Frame::read(renderer).resolved() == frames[step]);
        }
    }
    for (host, (_, calls)) in hosts.iter().zip(&alone) {
        assert!(host.take_calls() == *calls);
    }
    for (renderer, _) in both {
        assert_eq!(destroy(renderer.cast()), NICX_OK);
    }
}

/// Tick は合成の描き先を作り直す。上流は、テクスチャの持ち主が今の描き先でないと、その解放を後に回す。
#[test]
fn tick_after_the_begin_of_another_renderer_releases_textures_at_its_own_host() {
    let hosts = [Host::new(100), Host::new(500)];
    let _runtime = runtime();
    let both = hosts.each_ref().map(|host| {
        let renderer = host.create_renderer(64, 64);
        let puppet = load_arch_chan(renderer);
        run_frame(renderer, puppet, 64, 64, 0.016);
        host.take_calls();
        (renderer, puppet)
    });
    let [(renderer, puppet), _] = both;
    set_all_to_max(puppet);

    for (renderer, _) in both {
        begin_frame(renderer, 64, 64);
    }
    for (_, puppet) in both {
        assert_eq!(tick(puppet, 0.016), NICX_OK, "{}", last_error());
    }
    for (renderer, _) in both {
        assert_eq!(emit(renderer).0, NICX_OK, "{}", last_error());
    }
    assert_eq!(
        hosts[0].take_calls(),
        [
            Call::Release(109),
            Call::Release(110),
            Call::Create(111, [133, 107, 4, 1, 4, 1, 0]),
            Call::Update(111, vec![0; 133 * 107 * 4], [133, 107, 4]),
            Call::Create(112, [133, 107, 1, 1, 1, 1, 1]),
            Call::Update(112, vec![0; 133 * 107], [133, 107, 1]),
        ]
    );
    assert_eq!(texture_stats(renderer), (NICX_OK, [13, 2, 11]));
    assert_eq!(hosts[1].take_calls(), []);
    for (renderer, _) in both {
        assert_eq!(destroy(renderer.cast()), NICX_OK);
    }
}

/// 上流の時計の「前の時刻」はスレッドに残るので、戻し忘れると物理が負の経過秒で進む。
#[test]
fn first_tick_after_a_restart_is_like_the_very_first() {
    let first_frame = || {
        let host = Host::new(100);
        let _runtime = runtime();
        let renderer = host.create_renderer(64, 64);
        let puppet = load_arch_chan(renderer);
        let frame = run_frame(renderer, puppet, 64, 64, 0.5).resolved();
        assert_eq!(tick(puppet, 5.0), NICX_OK);
        assert_eq!(destroy(renderer.cast()), NICX_OK);
        frame
    };
    let first = first_frame();
    assert!(first_frame() == first);
}

/// 上流の時計はスレッドごとなので、ほかのスレッドの Tick は、上流が錠を持ったまま例外を投げる。
#[test]
fn exception_inside_a_tick_releases_the_lock_of_nicxlive_and_does_not_advance() {
    let host = Host::new(100);
    let _runtime = runtime();
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);
    begin_frame(renderer, 64, 64);

    // 錠が残ると次の呼び出しは戻らない。待ち続けずに、プロセスごと落とす。
    let (finished, watch) = mpsc::channel::<()>();
    let watchdog = thread::spawn(move || {
        if watch.recv_timeout(Duration::from_secs(60)) == Err(RecvTimeoutError::Timeout) {
            // eprintln! の文はテストの枠が控えたまま、プロセスと一緒に消える。
            let _ = writeln!(io::stderr(), "nicxlive kept its lock after an exception");
            std::process::abort();
        }
    });
    let fail_on_another_thread = || {
        let shared = AtomicPtr::new(puppet);
        let result = thread::scope(|scope| {
            let ticking = scope.spawn(|| tick(shared.load(Ordering::Relaxed), 0.016));
            ticking.join().unwrap()
        });
        assert_eq!(result, NICX_EXCEPTION);
    };
    fail_on_another_thread();
    assert_eq!(tick(puppet, 0.016), NICX_OK, "{}", last_error());
    drop(finished);
    watchdog.join().unwrap();

    assert_eq!(emit(renderer), (NICX_OK, 49));
    let first = Frame::read(renderer).resolved();

    // 先に進んだ Puppet の時刻は、失敗した Tick の後も、このスレッドの上流の「前の時刻」に残る。
    let other_host = Host::new(500);
    let other = other_host.create_renderer(64, 64);
    let ahead = load_arch_chan(other);
    for _ in 0..5 {
        assert_eq!(tick(ahead, 0.016), NICX_OK, "{}", last_error());
    }
    fail_on_another_thread();
    let second = run_frame(renderer, puppet, 64, 64, 0.016).resolved();
    assert_eq!(destroy(other.cast()), NICX_OK);
    assert_eq!(destroy(renderer.cast()), NICX_OK);

    let host = Host::new(100);
    let renderer = host.create_renderer(64, 64);
    let puppet = load_arch_chan(renderer);
    for (number, after_failure) in [first, second].into_iter().enumerate() {
        let frame = run_frame(renderer, puppet, 64, 64, 0.016).resolved();
        assert!(after_failure == frame, "failure before frame {number}");
    }
    assert_eq!(destroy(renderer.cast()), NICX_OK);
}

/// JSON の中の 1 か所を書き換えたモデル。
fn edited(model: &[u8], (from, to): (&str, &str)) -> Vec<u8> {
    let length = u32::from_be_bytes(model[8..12].try_into().unwrap()) as usize;
    let (json, rest) = model[12..].split_at(length);
    let json = std::str::from_utf8(json).unwrap();
    assert_eq!(json.matches(from).count(), 1, "{from}");
    let json = json.replace(from, to);
    let length = u32::try_from(json.len()).unwrap().to_be_bytes();
    [&model[..8], &length, json.as_bytes(), rest].concat()
}

fn tick(puppet: *mut NicxPuppet, delta: f64) -> NicxResult {
    // SAFETY: shim は表に無いハンドルの中身を読まない。
    unsafe { nicx_puppet_tick(puppet, delta) }
}

fn emit(renderer: *mut NicxRenderer) -> (NicxResult, usize) {
    let mut count = usize::MAX;
    // SAFETY: `count` は書き込める。shim は表に無いハンドルの中身を読まない。
    let result = unsafe { nicx_frame_emit(renderer, &mut count) };
    (result, count)
}

fn flush(renderer: *mut NicxRenderer) -> NicxResult {
    // SAFETY: shim は表に無いハンドルの中身を読まない。
    unsafe { nicx_frame_flush(renderer) }
}

/// 開始から読み取りまでの 1 フレーム。Flush はしない。
fn run_frame(
    renderer: *mut NicxRenderer,
    puppet: *mut NicxPuppet,
    width: i32,
    height: i32,
    delta: f64,
) -> Frame {
    begin_frame(renderer, width, height);
    assert_eq!(tick(puppet, delta), NICX_OK, "{}", last_error());
    let (result, count) = emit(renderer);
    assert_eq!(result, NICX_OK, "{}", last_error());
    let frame = Frame::read(renderer);
    assert_eq!(frame.commands.len(), count);
    frame
}

fn commands_place(renderer: *mut NicxRenderer) -> (*const NicxCommand, usize) {
    let (mut data, mut count) = (ptr::null(), 0);
    // SAFETY: `renderer` は生きていて、出力は書き込める。
    let result = unsafe { nicx_frame_commands(renderer, &mut data, &mut count) };
    assert_eq!(result, NICX_OK);
    (data, count)
}

/// 構造体のバイトの列。浮動小数点の数もビットのまま比べる。
fn bytes<T: Copy>(value: &T) -> &[u8] {
    // SAFETY: shim の構造体には詰め物が無いので、どのバイトも初期化済みである。
    unsafe { std::slice::from_raw_parts(ptr::from_ref(value).cast(), size_of::<T>()) }
}

/// 取り出しの結果の写し。
struct Frame {
    commands: Vec<NicxCommand>,
    indices: Vec<u16>,
    /// `NICX_BUFFER_*` の順。
    buffers: [Vec<f32>; 3],
}

impl Frame {
    fn read(renderer: *mut NicxRenderer) -> Self {
        fn copied<T: Copy>(
            width: usize,
            read: impl FnOnce(*mut *const T, *mut usize) -> NicxResult,
        ) -> Vec<T> {
            let (mut data, mut count) = (ptr::dangling(), usize::MAX);
            assert_eq!(read(&mut data, &mut count), NICX_OK, "{}", last_error());
            assert_eq!(data.is_null(), count == 0);
            if count == 0 {
                return Vec::new();
            }
            // SAFETY: shim は、次の呼び出しまで読める `count * width` 個の要素を渡す。
            unsafe { std::slice::from_raw_parts(data, count * width) }.to_vec()
        }
        // SAFETY: `renderer` は生きていて、出力は書き込める。
        unsafe {
            Self {
                commands: copied(1, |data, count| nicx_frame_commands(renderer, data, count)),
                indices: copied(1, |data, count| nicx_frame_indices(renderer, data, count)),
                buffers: [NICX_BUFFER_VERTICES, NICX_BUFFER_UVS, NICX_BUFFER_DEFORM].map(|which| {
                    copied(2, |data, count| {
                        nicx_frame_shared_buffer(renderer, which, data, count)
                    })
                }),
            }
        }
    }

    fn is_empty(&self) -> bool {
        self.commands.is_empty()
            && self.indices.is_empty()
            && self.buffers.iter().all(Vec::is_empty)
    }

    fn of_kind(&self, kind: u32) -> impl Iterator<Item = &NicxCommand> {
        self.commands.iter().filter(move |c| c.kind == kind)
    }

    fn parts_of(&self, part_id: u32) -> Vec<NicxPartPacket> {
        self.of_kind(NICX_CMD_DRAW_PART)
            .map(|command| command.part)
            .filter(|part| part.part_id == part_id)
            .collect()
    }

    fn points(&self, buffer: u32, offset: u32, stride: u32, count: u32) -> Vec<[f32; 2]> {
        let data = &self.buffers[buffer as usize];
        let (offset, stride) = (offset as usize, stride as usize);
        (offset..offset + count as usize)
            .map(|x| [data[x], data[stride + x]])
            .collect()
    }

    fn vertices(&self, part: &NicxPartPacket) -> Vec<[f32; 2]> {
        let (offset, stride) = (part.vertex_offset, part.vertex_stride);
        self.points(NICX_BUFFER_VERTICES, offset, stride, part.vertex_count)
    }

    fn uvs(&self, part: &NicxPartPacket) -> Vec<[f32; 2]> {
        let (offset, stride) = (part.uv_offset, part.uv_stride);
        self.points(NICX_BUFFER_UVS, offset, stride, part.vertex_count)
    }

    fn deforms(&self, part: &NicxPartPacket) -> Vec<[f32; 2]> {
        let (offset, stride) = (part.deform_offset, part.deform_stride);
        self.points(NICX_BUFFER_DEFORM, offset, stride, part.vertex_count)
    }

    fn index_range(&self, offset: u32, count: u32) -> &[u16] {
        &self.indices[offset as usize..][..count as usize]
    }

    fn part_indices(&self, part: &NicxPartPacket) -> &[u16] {
        self.index_range(part.index_offset, part.index_count)
    }

    fn check_ranges_and_unused_fields(&self) {
        // SAFETY: 整数と浮動小数点の数だけの構造体で、0 はどの欄でも正しい値である。
        let zero: NicxCommand = unsafe { MaybeUninit::zeroed().assume_init() };
        let strides = self
            .buffers
            .each_ref()
            .map(|data| u32::try_from(data.len() / 2).unwrap());
        let mut next_index = 0;
        for command in &self.commands {
            let mut rest = *command;
            rest.kind = 0;
            let (part, mask) = (&command.part, &command.mask);
            let mut check_indices = |offset, count, vertex_count| {
                assert_eq!(offset, next_index);
                next_index += count;
                let indices = self.index_range(offset, count);
                assert!(indices.iter().all(|&index| u32::from(index) < vertex_count));
            };
            let source = (command.kind, command.mask_source);
            match source {
                (NICX_CMD_DRAW_PART, _) | (NICX_CMD_APPLY_MASK, NICX_MASK_SOURCE_PART) => {
                    let own = [part.vertex_stride, part.uv_stride, part.deform_stride];
                    assert_eq!((own, part.reserved), (strides, 0));
                    self.vertices(part);
                    self.uvs(part);
                    self.deforms(part);
                    check_indices(part.index_offset, part.index_count, part.vertex_count);
                    rest.part = zero.part;
                }
                (NICX_CMD_APPLY_MASK, _) => {
                    let own = [mask.vertex_stride, strides[1], mask.deform_stride];
                    assert_eq!((own, mask.reserved), (strides, 0));
                    check_indices(mask.index_offset, mask.index_count, mask.vertex_count);
                    rest.mask = zero.mask;
                }
                (NICX_CMD_BEGIN_DYNAMIC_COMPOSITE | NICX_CMD_END_DYNAMIC_COMPOSITE, _) => {
                    rest.dynamic_pass = zero.dynamic_pass;
                }
                _ => {}
            }
            match command.kind {
                NICX_CMD_BEGIN_MASK => rest.uses_stencil = 0,
                NICX_CMD_APPLY_MASK => (rest.mask_source, rest.mask_is_dodge) = (0, 0),
                _ => {}
            }
            assert_eq!(bytes(&rest), bytes(&zero), "{command:?}");
        }
        assert_eq!(next_index as usize, self.indices.len());
    }

    /// 共有バッファの中の位置に依らない形。位置の代わりに、指している中身を入れる。
    fn resolved(&self) -> Vec<(Vec<u8>, Vec<u16>, Vec<u32>)> {
        self.commands
            .iter()
            .map(|command| {
                let part = &command.part;
                let points = [self.vertices(part), self.uvs(part), self.deforms(part)].concat();
                let mut command = *command;
                command.part.vertex_offset = 0;
                command.part.vertex_stride = 0;
                command.part.uv_offset = 0;
                command.part.uv_stride = 0;
                command.part.deform_offset = 0;
                command.part.deform_stride = 0;
                (
                    bytes(&command).to_vec(),
                    self.part_indices(part).to_vec(),
                    points.as_flattened().iter().map(|v| v.to_bits()).collect(),
                )
            })
            .collect()
    }
}

//! 命令・共有バッファ・描き先の読み口を、生の束縛で取った同じフレームと比べる。

use std::collections::HashSet;
use std::num::NonZeroUsize;

use nicxlive::{
    ApplyMask, BufferRange, Command, DrawPart, DynamicPass, Frame, MaskDraw, RenderTargets,
    Renderer, RendererConfig, TextureHandle,
};
use nicxlive_sys::*;

use crate::common::raw::{Call, RawOutcome, Recorder, Source, raw_outcome};
use crate::common::{model, runtime_lock};
use crate::test_model::{part, small_model};

fn handle(value: u64) -> Option<TextureHandle> {
    NonZeroUsize::new(value.try_into().unwrap()).map(TextureHandle::new)
}

/// 共有バッファ 1 本から、位置と間隔で引いた `count` 個の頂点。
fn points(buffer: &[f32], range: BufferRange, count: u32) -> Vec<[f32; 2]> {
    let (offset, stride) = (range.offset as usize, range.stride as usize);
    (offset..offset + count as usize)
        .map(|at| [buffer[at], buffer[stride + at]])
        .collect()
}

fn indices(raw: &RawOutcome, offset: u32, count: u32) -> &[u16] {
    &raw.indices[offset as usize..][..count as usize]
}

fn check_part(part: &DrawPart<'_>, packet: &NicxPartPacket, raw: &RawOutcome) {
    assert_eq!(part.part_id().0, packet.part_id);
    assert_eq!(part.model_matrix(), &packet.model_matrix);
    assert_eq!(part.render_matrix(), &packet.render_matrix);
    assert_eq!(part.render_rotation(), packet.render_rotation);
    assert_eq!(part.tint(), packet.tint);
    assert_eq!(part.screen_tint(), packet.screen_tint);
    assert_eq!(part.opacity(), packet.opacity);
    assert_eq!(part.emission_strength(), packet.emission_strength);
    assert_eq!(part.mask_threshold(), packet.mask_threshold);
    assert_eq!(part.blend_mode(), packet.blend_mode);
    for (read, flag) in [
        (part.is_mask(), NICX_PART_IS_MASK),
        (part.renderable(), NICX_PART_RENDERABLE),
        (part.multistage_blend(), NICX_PART_MULTISTAGE_BLEND),
        (part.has_emission_or_bump(), NICX_PART_EMISSION_OR_BUMP),
    ] {
        assert_eq!(read, packet.flags & flag != 0, "flag {flag}");
    }
    assert_eq!(part.textures(), packet.texture_handles.map(handle));
    assert_eq!(part.origin(), packet.origin);
    assert_eq!(part.index_handle(), packet.index_handle);

    let range = |offset, stride| BufferRange { offset, stride };
    let vertices = range(packet.vertex_offset, packet.vertex_stride);
    let uvs = range(packet.uv_offset, packet.uv_stride);
    let deform = range(packet.deform_offset, packet.deform_stride);
    assert_eq!(part.vertex_range(), vertices);
    assert_eq!(part.uv_range(), uvs);
    assert_eq!(part.deform_range(), deform);
    let count = packet.vertex_count;
    assert_eq!(part.vertex_count(), count);
    let [positions, coordinates, moves] = &raw.buffers;
    assert!(part.positions().eq(points(positions, vertices, count)));
    assert!(part.uvs().eq(points(coordinates, uvs, count)));
    assert!(part.deforms().eq(points(moves, deform, count)));
    let expected = indices(raw, packet.index_offset, packet.index_count);
    assert_eq!(part.indices(), expected);
}

fn check_mask(mask: &MaskDraw<'_>, packet: &NicxMaskPacket, raw: &RawOutcome) {
    assert_eq!(mask.model_matrix(), &packet.model_matrix);
    assert_eq!(mask.mvp(), &packet.mvp);
    assert_eq!(mask.origin(), packet.origin);
    assert_eq!(mask.index_handle(), packet.index_handle);

    let range = |offset, stride| BufferRange { offset, stride };
    let vertices = range(packet.vertex_offset, packet.vertex_stride);
    let deform = range(packet.deform_offset, packet.deform_stride);
    assert_eq!(mask.vertex_range(), vertices);
    assert_eq!(mask.deform_range(), deform);
    let count = packet.vertex_count;
    assert_eq!(mask.vertex_count(), count);
    let [positions, _, moves] = &raw.buffers;
    assert!(mask.positions().eq(points(positions, vertices, count)));
    assert!(mask.deforms().eq(points(moves, deform, count)));
    let expected = indices(raw, packet.index_offset, packet.index_count);
    assert_eq!(mask.indices(), expected);
}

fn check_pass(pass: &DynamicPass<'_>, packet: &NicxDynamicPass) {
    assert_eq!(pass.textures(), packet.textures.map(handle));
    assert_eq!(pass.texture_count(), packet.texture_count);
    assert_eq!(pass.stencil(), handle(packet.stencil));
    assert_eq!(pass.scale(), packet.scale);
    assert_eq!(pass.rotation_z(), packet.rotation_z);
    assert_eq!(pass.auto_scaled(), packet.auto_scaled != 0);
    assert_eq!(pass.orig_buffer(), handle(packet.orig_buffer));
    assert_eq!(pass.orig_viewport(), packet.orig_viewport);
    assert_eq!(pass.draw_buffer_count(), packet.draw_buffer_count);
    assert_eq!(pass.has_stencil(), packet.has_stencil != 0);
}

/// 命令が同じ順の同じ種類で、欄も共有バッファも同じこと。
fn check_frame(frame: &Frame<'_>, raw: &RawOutcome) {
    for (buffer, expected) in [frame.vertices(), frame.uvs(), frame.deform()]
        .iter()
        .zip(&raw.buffers)
    {
        let data: &[f32] = buffer.as_slice();
        assert!(data == expected);
        assert_eq!(buffer.vertex_count() * 2, expected.len());
        let (xs, ys) = expected.split_at(expected.len() / 2);
        assert!(buffer.xs() == xs && buffer.ys() == ys);
    }
    assert!(frame.indices() == raw.indices);

    assert_eq!(frame.len(), raw.commands.len());
    assert_eq!(frame.commands().len(), raw.commands.len());
    for (at, (command, expected)) in frame.commands().zip(&raw.commands).enumerate() {
        let kind = match command {
            Command::DrawPart(part) => {
                check_part(&part, &expected.part, raw);
                NICX_CMD_DRAW_PART
            }
            Command::BeginDynamicComposite(pass) => {
                check_pass(&pass, &expected.dynamic_pass);
                NICX_CMD_BEGIN_DYNAMIC_COMPOSITE
            }
            Command::EndDynamicComposite(pass) => {
                check_pass(&pass, &expected.dynamic_pass);
                NICX_CMD_END_DYNAMIC_COMPOSITE
            }
            Command::BeginMask { uses_stencil } => {
                assert_eq!(uses_stencil, expected.uses_stencil != 0);
                NICX_CMD_BEGIN_MASK
            }
            Command::ApplyMask(applied) => {
                let (source, dodge) = match applied {
                    ApplyMask::Part { dodge, part } => {
                        check_part(&part, &expected.part, raw);
                        (NICX_MASK_SOURCE_PART, dodge)
                    }
                    ApplyMask::Mask { dodge, mask } => {
                        check_mask(&mask, &expected.mask, raw);
                        (NICX_MASK_SOURCE_MASK, dodge)
                    }
                };
                assert_eq!(source, expected.mask_source);
                assert_eq!(dodge, expected.mask_is_dodge != 0);
                NICX_CMD_APPLY_MASK
            }
            Command::BeginMaskContent => NICX_CMD_BEGIN_MASK_CONTENT,
            Command::EndMask => NICX_CMD_END_MASK,
            _ => panic!("command {at} has a kind that this test does not know"),
        };
        assert_eq!(kind, expected.kind, "command {at}");
    }
}

/// 安全な API の Renderer で 1 フレーム進め、窓の中の `f` に渡す。`f` は、ホストが返したハンドルも受ける。
fn in_the_window(
    bytes: &[u8],
    f: impl FnOnce(&Frame<'_>, &HashSet<TextureHandle>),
) -> RenderTargets {
    let config = RendererConfig {
        viewport_width: 64,
        viewport_height: 48,
    };
    let mut renderer = Renderer::new(config, Recorder::default()).unwrap();
    renderer.load_bytes(bytes).unwrap();
    renderer.begin_frame(64, 48).unwrap();
    let targets = renderer.render_targets().unwrap();
    renderer.tick(1.0 / 60.0).unwrap();
    renderer
        .with_commands(|frame, host| {
            let calls = host.calls.borrow();
            let created = calls.iter().filter_map(|call| match call {
                Call::Create(created, _) => handle(*created as u64),
                Call::Update(..) => None,
            });
            f(frame, &created.collect());
        })
        .unwrap();
    targets
}

fn raw_frame(bytes: &[u8]) -> RawOutcome {
    raw_outcome(Source::Memory(bytes), [64, 48], 1.0 / 60.0)
}

#[test]
fn frames_of_real_models_match_the_raw_ones() {
    let _lock = runtime_lock();
    for (name, blend_modes, emission) in [
        ("Arch Chan Model.inp", &[0, 1, 17][..], true),
        ("Midori.inx", &[0, 1, 7, 17], false),
    ] {
        let bytes = model(name);
        let raw = raw_frame(&bytes);
        // The comparison below says nothing about a kind or a buffer that is not there.
        let kinds: HashSet<_> = raw.commands.iter().map(|command| command.kind).collect();
        assert_eq!(kinds.len(), 7, "{name}");
        let [vertices, uvs, deform] = &raw.buffers;
        assert!(vertices != uvs && uvs != deform && deform != vertices);
        assert!(deform.iter().any(|&value| value != 0.0), "{name}");

        let targets = in_the_window(&bytes, |frame, created| {
            check_frame(frame, &raw);

            let mut seen = HashSet::new();
            for command in frame.commands() {
                let (Command::DrawPart(part) | Command::ApplyMask(ApplyMask::Part { part, .. })) =
                    command
                else {
                    continue;
                };
                let [albedo, emissive, bump] = part.textures();
                assert!(created.contains(&albedo.unwrap()));
                for texture in [emissive, bump].into_iter().flatten() {
                    assert!(created.contains(&texture));
                }
                assert_eq!(part.has_emission_or_bump(), emissive.or(bump).is_some());
                seen.insert((part.blend_mode(), emissive.is_some()));
            }
            let modes: HashSet<_> = seen.iter().map(|(mode, _)| *mode).collect();
            assert_eq!(modes, blend_modes.iter().copied().collect());
            assert_eq!(seen.iter().any(|(_, emissive)| *emissive), emission);
            assert!(seen.iter().any(|(_, emissive)| !emissive));

            let [render, composite] = [raw.targets.render, raw.targets.composite].map(handle);
            assert_ne!(render, composite);
            for target in [render, composite] {
                assert!(created.contains(&target.unwrap()));
            }
        });
        assert_eq!(raw.targets.blend, 0);
        let expected = RenderTargets {
            render: handle(raw.targets.render),
            composite: handle(raw.targets.composite),
            blend: None,
            viewport_width: 64,
            viewport_height: 48,
        };
        assert_eq!(targets, expected);
    }
}

/// 取り寄せたモデルに無い物（dodge・マスク専用のノード・ステンシルを使わないマスク・既定でない色）を、
/// 手で組んだモデルで見る。
#[test]
fn dodge_masks_and_mask_nodes_match_the_raw_ones() {
    const MESH: &str = r#""mesh":{"verts":[-8,-8,8,-8,0,8],"uvs":[0,0,1,0,0,1],"indices":[0,1,2],"origin":[3,5]},"#;
    let masked = |uuid, masks: &str| part(uuid, 0, &format!(r#"{MESH}"masks":[{masks}],"#));
    let nodes = [
        part(1, 1, MESH),
        part(2, 1, MESH).replace(r#""type":"Part""#, r#""type":"Mask""#),
        masked(3, r#"{"source":1,"mode":"DodgeMask"}"#),
        masked(
            4,
            r#"{"source":2,"mode":"Mask"},{"source":2,"mode":"DodgeMask"}"#,
        )
        .replace(
            r#""tint":[1,1,1],"screenTint":[0,0,0],"mask_threshold":0.5,"opacity":1"#,
            r#""tint":[0.75,0.5,0.25],"screenTint":[0.125,0.25,0.375],"emissionStrength":1.5,"mask_threshold":0.625,"opacity":0.875"#,
        ),
    ];
    let _lock = runtime_lock();
    let bytes = small_model(2, &nodes);
    let raw = raw_frame(&bytes);
    in_the_window(&bytes, |frame, _| {
        check_frame(frame, &raw);

        let (mut masks, mut tinted) = (Vec::new(), 0);
        for command in frame.commands() {
            match command {
                Command::BeginMask { uses_stencil } => masks.push(("begin", uses_stencil)),
                Command::ApplyMask(ApplyMask::Part { dodge, part }) => {
                    assert_eq!(part.part_id().0, 1);
                    masks.push(("part", dodge));
                }
                Command::ApplyMask(ApplyMask::Mask { dodge, mask }) => {
                    assert_eq!(mask.origin(), [3.0, 5.0]);
                    masks.push(("mask", dodge));
                }
                Command::DrawPart(part) if part.part_id().0 == 4 => {
                    tinted += 1;
                    assert_eq!(part.tint(), [0.75, 0.5, 0.25]);
                    assert_eq!(part.screen_tint(), [0.125, 0.25, 0.375]);
                    assert_eq!(part.emission_strength(), 1.5);
                    assert_eq!(part.mask_threshold(), 0.625);
                    assert_eq!(part.opacity(), 0.875);
                    assert_eq!(part.origin(), [3.0, 5.0]);
                }
                _ => {}
            }
        }
        masks.sort_unstable();
        assert_eq!(
            masks,
            [
                ("begin", false),
                ("begin", true),
                ("mask", false),
                ("mask", true),
                ("part", true),
            ]
        );
        assert_eq!(tinted, 1);
    });
}

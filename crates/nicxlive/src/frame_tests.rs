use std::num::NonZeroUsize;

use nicxlive_sys::{
    NICX_CMD_APPLY_MASK, NICX_CMD_BEGIN_DYNAMIC_COMPOSITE, NICX_CMD_BEGIN_MASK,
    NICX_CMD_BEGIN_MASK_CONTENT, NICX_CMD_DRAW_PART, NICX_CMD_END_DYNAMIC_COMPOSITE,
    NICX_CMD_END_MASK, NICX_MASK_SOURCE_MASK, NICX_MASK_SOURCE_PART, NICX_PART_EMISSION_OR_BUMP,
    NICX_PART_IS_MASK, NICX_PART_MULTISTAGE_BLEND, NICX_PART_RENDERABLE,
};

use super::*;
use crate::gate::tests::runtime_lock;

/// `first` から 1 ずつ増える値の列。
fn run<const N: usize>(first: f32) -> [f32; N] {
    std::array::from_fn(|i| first + i as f32)
}

/// どの欄も違う値を持つパーツ。
fn part() -> NicxPartPacket {
    NicxPartPacket {
        model_matrix: run(100.0),
        render_matrix: run(200.0),
        render_rotation: 1.0,
        tint: run(2.0),
        screen_tint: run(5.0),
        opacity: 8.0,
        emission_strength: 9.0,
        mask_threshold: 10.0,
        blend_mode: -11,
        flags: 0,
        part_id: 12,
        texture_count: 13,
        texture_handles: [14, 0, 16],
        origin: run(17.0),
        vertex_offset: 1,
        vertex_stride: 5,
        uv_offset: 2,
        uv_stride: 6,
        deform_offset: 3,
        deform_stride: 7,
        vertex_count: 3,
        index_offset: 1,
        index_count: 4,
        reserved: 0,
        index_handle: 0x1_0000_0019,
    }
}

/// どの欄も違う値を持つマスク。
fn mask() -> NicxMaskPacket {
    NicxMaskPacket {
        model_matrix: run(300.0),
        mvp: run(400.0),
        origin: run(20.0),
        vertex_offset: 2,
        vertex_stride: 6,
        deform_offset: 4,
        deform_stride: 7,
        vertex_count: 2,
        index_offset: 5,
        index_count: 1,
        reserved: 0,
        index_handle: 0x1_0000_0021,
    }
}

/// どの欄も違う値を持つ描き先。
fn pass() -> NicxDynamicPass {
    NicxDynamicPass {
        textures: [0, 41, 42],
        stencil: 43,
        orig_buffer: 44,
        texture_count: 2,
        auto_scaled: 0,
        scale: run(45.0),
        rotation_z: 47.0,
        orig_viewport: [48, 49, 50, 51],
        draw_buffer_count: 52,
        has_stencil: 1,
        reserved: 0,
    }
}

fn command(kind: u32) -> NicxCommand {
    // SAFETY: the struct has only integers and floats, for which zero is a valid value.
    let zero: NicxCommand = unsafe { std::mem::zeroed() };
    NicxCommand { kind, ..zero }
}

fn draw(part: NicxPartPacket) -> NicxCommand {
    NicxCommand {
        part,
        ..command(NICX_CMD_DRAW_PART)
    }
}

fn apply_part(dodge: u32) -> NicxCommand {
    NicxCommand {
        mask_source: NICX_MASK_SOURCE_PART,
        mask_is_dodge: dodge,
        part: part(),
        ..command(NICX_CMD_APPLY_MASK)
    }
}

fn apply_mask(mask: NicxMaskPacket) -> NicxCommand {
    NicxCommand {
        mask_source: NICX_MASK_SOURCE_MASK,
        mask_is_dodge: 1,
        mask,
        ..command(NICX_CMD_APPLY_MASK)
    }
}

/// 共有バッファとインデックスの列。バッファの長さは 1 本ごとに違う。
struct Arrays {
    indices: [u16; 7],
    vertices: [f32; 12],
    uvs: [f32; 14],
    deform: [f32; 16],
}

impl Arrays {
    fn new() -> Self {
        Self {
            indices: [9, 2, 0, 1, 2, 1, 0],
            vertices: run(1000.0),
            uvs: run(2000.0),
            deform: run(3000.0),
        }
    }

    fn frame<'a>(&'a self, commands: &'a [NicxCommand]) -> Result<Frame<'a>> {
        Frame::new(
            commands,
            &self.indices,
            [&self.vertices, &self.uvs, &self.deform],
        )
    }

    /// 命令 1 つのフレームが断られたときの文。
    fn refusal(&self, command: NicxCommand) -> Option<String> {
        match self.frame(&[command]) {
            Ok(_) => None,
            Err(Error::Native { message, .. }) => Some(message),
            Err(error) => panic!("{error:?}"),
        }
    }
}

fn handle(value: usize) -> Option<TextureHandle> {
    NonZeroUsize::new(value).map(TextureHandle::new)
}

fn seven_kinds() -> [NicxCommand; 9] {
    let with_pass = |kind, auto_scaled| NicxCommand {
        dynamic_pass: NicxDynamicPass {
            auto_scaled,
            ..pass()
        },
        ..command(kind)
    };
    [
        with_pass(NICX_CMD_BEGIN_DYNAMIC_COMPOSITE, 0),
        NicxCommand {
            uses_stencil: 1,
            ..command(NICX_CMD_BEGIN_MASK)
        },
        apply_part(0),
        apply_mask(mask()),
        command(NICX_CMD_BEGIN_MASK_CONTENT),
        draw(part()),
        command(NICX_CMD_END_MASK),
        with_pass(NICX_CMD_END_DYNAMIC_COMPOSITE, 1),
        command(NICX_CMD_BEGIN_MASK),
    ]
}

/// `seven_kinds` の読み口が、欄ごとの値を返すこと。
fn check_seven_kinds(frame: &Frame<'_>) {
    assert_eq!((frame.len(), frame.commands().len()), (9, 9));
    assert!(!frame.is_empty());
    let commands: Vec<_> = frame.commands().collect();
    let [
        Command::BeginDynamicComposite(begin),
        Command::BeginMask { uses_stencil: true },
        Command::ApplyMask(ApplyMask::Part {
            dodge: false,
            part: applied,
        }),
        Command::ApplyMask(ApplyMask::Mask { dodge: true, mask }),
        Command::BeginMaskContent,
        Command::DrawPart(drawn),
        Command::EndMask,
        Command::EndDynamicComposite(end),
        Command::BeginMask {
            uses_stencil: false,
        },
    ] = &commands[..]
    else {
        panic!("the kinds must come back in order");
    };
    check_part(drawn);
    check_part(applied);
    check_mask(mask);
    check_pass(begin);
    check_pass(end);
    assert_eq!((begin.auto_scaled(), end.auto_scaled()), (false, true));
}

fn check_part(part: &DrawPart<'_>) {
    assert_eq!(part.part_id(), PartId(12));
    assert_eq!(part.model_matrix(), &run::<16>(100.0));
    assert_eq!(part.render_matrix(), &run::<16>(200.0));
    assert_eq!(part.render_rotation(), 1.0);
    assert_eq!(part.tint(), [2.0, 3.0, 4.0]);
    assert_eq!(part.screen_tint(), [5.0, 6.0, 7.0]);
    assert_eq!(part.opacity(), 8.0);
    assert_eq!(part.emission_strength(), 9.0);
    assert_eq!(part.mask_threshold(), 10.0);
    assert_eq!(part.blend_mode(), -11);
    assert_eq!(part.textures(), [handle(14), None, handle(16)]);
    assert_eq!(part.origin(), [17.0, 18.0]);
    assert_eq!(part.vertex_count(), 3);
    assert_eq!(part.index_handle(), 0x1_0000_0019);
    let range = |offset, stride| BufferRange { offset, stride };
    assert_eq!(part.vertex_range(), range(1, 5));
    assert_eq!(part.uv_range(), range(2, 6));
    assert_eq!(part.deform_range(), range(3, 7));
    assert_eq!(part.positions().len(), 3);
    assert!(
        part.positions()
            .eq([[1001.0, 1006.0], [1002.0, 1007.0], [1003.0, 1008.0]])
    );
    assert!(
        part.uvs()
            .eq([[2002.0, 2008.0], [2003.0, 2009.0], [2004.0, 2010.0]])
    );
    assert!(
        part.deforms()
            .eq([[3003.0, 3010.0], [3004.0, 3011.0], [3005.0, 3012.0]])
    );
    assert_eq!(part.indices(), [2, 0, 1, 2]);
}

fn check_mask(mask: &MaskDraw<'_>) {
    assert_eq!(mask.model_matrix(), &run::<16>(300.0));
    assert_eq!(mask.mvp(), &run::<16>(400.0));
    assert_eq!(mask.origin(), [20.0, 21.0]);
    assert_eq!(mask.vertex_count(), 2);
    assert_eq!(mask.index_handle(), 0x1_0000_0021);
    let range = |offset, stride| BufferRange { offset, stride };
    assert_eq!(mask.vertex_range(), range(2, 6));
    assert_eq!(mask.deform_range(), range(4, 7));
    assert!(mask.positions().eq([[1002.0, 1008.0], [1003.0, 1009.0]]));
    assert!(mask.deforms().eq([[3004.0, 3011.0], [3005.0, 3012.0]]));
    assert_eq!(mask.indices(), [1]);
}

fn check_pass(pass: &DynamicPass<'_>) {
    assert_eq!(pass.textures(), [None, handle(41), handle(42)]);
    assert_eq!(pass.texture_count(), 2);
    assert_eq!(pass.stencil(), handle(43));
    assert_eq!(pass.orig_buffer(), handle(44));
    assert_eq!((pass.scale(), pass.rotation_z()), ([45.0, 46.0], 47.0));
    assert_eq!(pass.orig_viewport(), [48, 49, 50, 51]);
    assert_eq!(pass.draw_buffer_count(), 52);
    assert!(pass.has_stencil());
}

#[test]
fn borrowed_and_owned_frames_read_every_field_in_order() {
    let arrays = Arrays::new();
    let commands = seven_kinds();
    let frame = arrays.frame(&commands).unwrap();
    check_seven_kinds(&frame);

    let owned = frame.to_owned();
    let own = owned.frame();
    check_seven_kinds(&own);
    for frame in [&frame, &own] {
        assert_eq!(frame.indices(), arrays.indices);
        assert_eq!(frame.vertices().as_slice(), arrays.vertices);
        assert_eq!(frame.uvs().as_slice(), arrays.uvs);
        assert_eq!(frame.deform().as_slice(), arrays.deform);
    }
    assert_ne!(
        frame.vertices().as_slice().as_ptr(),
        own.vertices().as_slice().as_ptr()
    );

    std::thread::spawn(move || check_seven_kinds(&owned.frame()))
        .join()
        .unwrap();
}

#[test]
fn shared_buffer_has_all_x_and_then_all_y() {
    let arrays = Arrays::new();
    let vertices = arrays.frame(&[]).unwrap().vertices();
    assert_eq!(vertices.vertex_count(), 6);
    assert_eq!(vertices.xs(), run::<6>(1000.0));
    assert_eq!(vertices.ys(), run::<6>(1006.0));
}

#[test]
fn each_flag_has_its_own_reader() {
    for (flags, expected) in [
        (0, [false, false, false, false]),
        (NICX_PART_IS_MASK, [true, false, false, false]),
        (NICX_PART_RENDERABLE, [false, true, false, false]),
        (NICX_PART_MULTISTAGE_BLEND, [false, false, true, false]),
        (NICX_PART_EMISSION_OR_BUMP, [false, false, false, true]),
    ] {
        let commands = [draw(NicxPartPacket { flags, ..part() })];
        let arrays = Arrays::new();
        let frame = arrays.frame(&commands).unwrap();
        let Some(Command::DrawPart(part)) = frame.commands().next() else {
            panic!("a part is drawn");
        };
        let read = [
            part.is_mask(),
            part.renderable(),
            part.multistage_blend(),
            part.has_emission_or_bump(),
        ];
        assert_eq!(read, expected);
    }
}

#[test]
fn absent_handles_of_a_pass_are_none() {
    let commands = [command(NICX_CMD_BEGIN_DYNAMIC_COMPOSITE)];
    let arrays = Arrays::new();
    let frame = arrays.frame(&commands).unwrap();
    let Some(Command::BeginDynamicComposite(pass)) = frame.commands().next() else {
        panic!("a composite begins");
    };
    assert_eq!(pass.textures(), [None; 3]);
    assert_eq!((pass.stencil(), pass.orig_buffer()), (None, None));
    assert!(!pass.has_stencil());
}

type Reading<'a> = (Vec<[f32; 2]>, &'a [u16], &'a [f32; 16]);

/// 読み口を手放した後も使える物。コンパイルできることが確かめである。
fn readings<'a>(frame: Frame<'a>) -> impl ExactSizeIterator<Item = Reading<'a>> {
    fn of_part<'a>(part: DrawPart<'a>) -> (impl ExactSizeIterator<Item = [f32; 2]>, Reading<'a>) {
        let rest = part.positions().chain(part.uvs()).collect();
        (part.deforms(), (rest, part.indices(), part.model_matrix()))
    }
    fn of_mask<'a>(mask: MaskDraw<'a>) -> (impl ExactSizeIterator<Item = [f32; 2]>, Reading<'a>) {
        let rest = mask.positions().collect();
        (mask.deforms(), (rest, mask.indices(), mask.mvp()))
    }
    frame.commands().map(|command| match command {
        Command::DrawPart(part) => {
            let (deforms, (mut points, indices, matrix)) = of_part(part);
            points.extend(deforms);
            (points, indices, matrix)
        }
        Command::ApplyMask(ApplyMask::Mask { mask, .. }) => {
            let (deforms, (mut points, indices, matrix)) = of_mask(mask);
            points.extend(deforms);
            (points, indices, matrix)
        }
        _ => panic!("only these two"),
    })
}

#[test]
fn readings_outlive_the_readers_they_came_from() {
    let arrays = Arrays::new();
    let commands = [draw(part()), apply_mask(mask())];
    let readings: Vec<_> = readings(arrays.frame(&commands).unwrap()).collect();
    assert_eq!(readings[0].0.len(), 9);
    assert_eq!(readings[0].1, [2, 0, 1, 2]);
    assert_eq!(readings[1].0.len(), 4);
    assert_eq!(readings[1].2, &run::<16>(400.0));
}

/// 断る文の語・欄の書き換え・ほかの欄はそのままで受けられる最大の値。
type Field<P> = (&'static str, fn(&mut P, u32), u32);

#[test]
fn ranges_are_refused_one_past_the_end() {
    let _lock = runtime_lock();
    let arrays = Arrays::new();
    let changed = |change: fn(&mut NicxPartPacket, u32), value| {
        let mut part = part();
        change(&mut part, value);
        draw(part)
    };
    let part_fields: [Field<NicxPartPacket>; 8] = [
        ("vertex", |part, value| part.vertex_offset = value, 4),
        ("vertex", |part, value| part.vertex_stride = value, 8),
        ("uv", |part, value| part.uv_offset = value, 5),
        ("uv", |part, value| part.uv_stride = value, 9),
        ("deform", |part, value| part.deform_offset = value, 6),
        ("deform", |part, value| part.deform_stride = value, 10),
        ("index", |part, value| part.index_offset = value, 3),
        ("index", |part, value| part.index_count = value, 6),
    ];
    for (name, change, last) in part_fields {
        assert_eq!(arrays.refusal(changed(change, last)), None, "{name}");
        for value in [last + 1, u32::MAX] {
            let refusal = arrays.refusal(changed(change, value)).unwrap();
            assert!(refusal.contains(name), "{refusal}");
            let as_mask = NicxCommand {
                kind: NICX_CMD_APPLY_MASK,
                ..changed(change, value)
            };
            assert_eq!(arrays.refusal(as_mask), Some(refusal));
        }
    }

    let changed = |change: fn(&mut NicxMaskPacket, u32), value| {
        let mut mask = mask();
        change(&mut mask, value);
        apply_mask(mask)
    };
    let mask_fields: [Field<NicxMaskPacket>; 6] = [
        ("vertex", |mask, value| mask.vertex_offset = value, 4),
        ("vertex", |mask, value| mask.vertex_stride = value, 8),
        ("deform", |mask, value| mask.deform_offset = value, 7),
        ("deform", |mask, value| mask.deform_stride = value, 10),
        ("index", |mask, value| mask.index_offset = value, 6),
        ("index", |mask, value| mask.index_count = value, 2),
    ];
    for (name, change, last) in mask_fields {
        assert_eq!(arrays.refusal(changed(change, last)), None, "{name}");
        for value in [last + 1, u32::MAX] {
            let refusal = arrays.refusal(changed(change, value)).unwrap();
            assert!(refusal.contains(name), "{refusal}");
        }
    }
}

#[test]
fn counts_and_index_values_are_checked_against_the_vertices() {
    let _lock = runtime_lock();
    let arrays = Arrays::new();
    let with_count = |vertex_count| {
        [
            draw(NicxPartPacket {
                vertex_count,
                ..part()
            }),
            apply_mask(NicxMaskPacket {
                vertex_count,
                index_offset: 1,
                ..mask()
            }),
        ]
    };
    // The largest index is 2.
    for (vertex_count, name) in [
        (0, "index"),
        (2, "index"),
        (7, "vertex"),
        (u32::MAX, "vertex"),
    ] {
        for command in with_count(vertex_count) {
            let refusal = arrays.refusal(command).unwrap();
            assert!(refusal.contains(name), "{vertex_count}: {refusal}");
        }
    }
    assert_eq!(
        with_count(3).map(|command| arrays.refusal(command)),
        [None, None]
    );
}

/// 上流は、空の列の位置を直さずに残すことがある。
#[test]
fn empty_ranges_are_accepted_wherever_they_point() {
    let arrays = Arrays::new();
    let part = NicxPartPacket {
        vertex_offset: u32::MAX,
        uv_stride: u32::MAX,
        deform_offset: 17,
        vertex_count: 0,
        index_offset: u32::MAX,
        index_count: 0,
        ..part()
    };
    let mask = NicxMaskPacket {
        vertex_offset: u32::MAX,
        deform_stride: u32::MAX,
        vertex_count: 0,
        index_offset: u32::MAX,
        index_count: 0,
        ..mask()
    };
    let commands = [draw(part), apply_mask(mask)];
    let check = |frame: Frame<'_>| {
        assert!(
            readings(frame).all(|(points, indices, _)| points.is_empty() && indices.is_empty())
        );
    };
    check(arrays.frame(&commands).unwrap());
    check(Frame::new(&commands, &[], [&[]; 3]).unwrap());

    let nothing = Frame::new(&[], &[], [&[]; 3]).unwrap().to_owned();
    assert!(nothing.frame().is_empty());
    assert_eq!(nothing.frame().vertices().vertex_count(), 0);
}

#[test]
fn unknown_values_are_refused_and_name_their_command() {
    let _lock = runtime_lock();
    let arrays = Arrays::new();
    for kind in [7, u32::MAX] {
        assert!(arrays.refusal(command(kind)).is_some());
    }
    let unknown_source = NicxCommand {
        mask_source: 2,
        ..apply_part(0)
    };
    let commands = [draw(part()), command(NICX_CMD_END_MASK), unknown_source];
    let Err(Error::Native { message, .. }) = arrays.frame(&commands) else {
        panic!("the mask source is unknown");
    };
    assert!(message.contains("command 2"), "{message}");
}

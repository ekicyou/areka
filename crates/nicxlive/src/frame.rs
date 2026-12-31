//! 1 フレームの描画の命令と共有バッファの読み口と、その写し。

use nicxlive_sys::{
    NICX_CMD_APPLY_MASK, NICX_CMD_BEGIN_DYNAMIC_COMPOSITE, NICX_CMD_BEGIN_MASK,
    NICX_CMD_BEGIN_MASK_CONTENT, NICX_CMD_DRAW_PART, NICX_CMD_END_DYNAMIC_COMPOSITE,
    NICX_CMD_END_MASK, NICX_MASK_SOURCE_MASK, NICX_MASK_SOURCE_PART, NICX_PART_EMISSION_OR_BUMP,
    NICX_PART_IS_MASK, NICX_PART_MULTISTAGE_BLEND, NICX_PART_RENDERABLE, NicxCommand,
    NicxDynamicPass, NicxMaskPacket, NicxPartPacket,
};

use crate::error::{Error, Result};
use crate::host::TextureHandle;
use crate::log::TARGET;
use crate::puppet::PartId;

/// 1 フレームの描画の命令と共有バッファの、読むだけの借用。
///
/// The drawing commands and the shared buffers of one frame, borrowed.
///
/// Reading does not call nicxlive and draws nothing.
pub struct Frame<'a> {
    /// Every one passed [`check`].
    commands: &'a [NicxCommand],
    arrays: Arrays<'a>,
}

/// 命令の位置と数が指す先。
#[derive(Clone, Copy)]
struct Arrays<'a> {
    indices: &'a [u16],
    vertices: SharedBuffer<'a>,
    uvs: SharedBuffer<'a>,
    deform: SharedBuffer<'a>,
}

impl<'a> Frame<'a> {
    /// shim が渡した列から作る。`buffers` は頂点・UV・deform の順で、どれも x を全部並べた後に y を全部並べた列。
    ///
    /// # Errors
    ///
    /// [`Error::Native`] when a command has an unknown kind, or a range or an index that does not fit in the
    /// arrays: a broken model can cause it. A range of no elements fits wherever it points.
    pub(crate) fn new(
        commands: &'a [NicxCommand],
        indices: &'a [u16],
        buffers: [&'a [f32]; 3],
    ) -> Result<Self> {
        let [vertices, uvs, deform] = buffers.map(|data| SharedBuffer { data });
        let arrays = Arrays {
            indices,
            vertices,
            uvs,
            deform,
        };
        for (i, raw) in commands.iter().enumerate() {
            if let Err(problem) = check(raw, arrays) {
                let op = "reading the frame";
                let message = format!("command {i} has {problem}");
                tracing::warn!(target: TARGET, op, "{message}");
                return Err(Error::Native { op, message });
            }
        }
        Ok(Self { commands, arrays })
    }

    /// 命令の数を返す。
    ///
    /// Gives the number of commands.
    pub fn len(&self) -> usize {
        self.commands.len()
    }

    /// 命令が無いかを返す。
    ///
    /// Tells whether there are no commands, for example without a puppet.
    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }

    /// 命令を、nicxlive が出した順で返す。
    ///
    /// Gives the commands in the order of nicxlive.
    pub fn commands(&self) -> impl ExactSizeIterator<Item = Command<'a>> + use<'a> {
        let arrays = self.arrays;
        self.commands
            .iter()
            .map(move |raw| read(raw, arrays).expect("`Frame::new` refuses unknown kinds"))
    }

    /// 頂点の共有バッファを返す。
    ///
    /// Gives the shared buffer of vertex positions.
    ///
    /// The three shared buffers hold the vertices of the puppets of every renderer, not only of this one.
    pub fn vertices(&self) -> SharedBuffer<'a> {
        self.arrays.vertices
    }

    /// UV の共有バッファを返す。
    ///
    /// Gives the shared buffer of texture coordinates.
    pub fn uvs(&self) -> SharedBuffer<'a> {
        self.arrays.uvs
    }

    /// 頂点の移動量（deform）の共有バッファを返す。
    ///
    /// Gives the shared buffer of vertex offsets.
    pub fn deform(&self) -> SharedBuffer<'a> {
        self.arrays.deform
    }

    /// 全部の命令のインデックスを 1 本に並べた列を返す。
    ///
    /// Gives the indices of all commands in one list.
    pub fn indices(&self) -> &'a [u16] {
        self.arrays.indices
    }

    /// 命令の窓の外へ持ち出せる写しを作る。
    ///
    /// Copies the commands and the buffers, for use outside of the command window. Carry out the copies of all frames, in
    /// order: see the [crate documentation](crate#drawing).
    pub fn to_owned(&self) -> OwnedFrame {
        let Arrays {
            indices,
            vertices,
            uvs,
            deform,
        } = self.arrays;
        OwnedFrame {
            commands: self.commands.to_vec(),
            indices: indices.to_vec(),
            vertices: vertices.data.to_vec(),
            uvs: uvs.data.to_vec(),
            deform: deform.data.to_vec(),
        }
    }
}

/// [`Frame`] の写し。命令の窓の外でも使え、別のスレッドへ送れる。
///
/// A copy of a [`Frame`]. It can be used outside of the command window and sent to another thread.
///
/// Do not drop a copy without drawing its dynamic composites: see the [crate documentation](crate#drawing).
///
/// The texture handles in it are valid only until the host is asked to release them. This can happen in the next
/// [`begin_frame`](crate::Renderer::begin_frame) or [`with_commands`](crate::Renderer::with_commands), in
/// [`unload`](crate::Renderer::unload), and at the end of the renderer. A host whose copies are drawn later must keep
/// the released textures until then.
///
/// ```
/// fn is_send<T: Send + 'static>() {}
/// is_send::<nicxlive::OwnedFrame>();
/// ```
pub struct OwnedFrame {
    commands: Vec<NicxCommand>,
    indices: Vec<u16>,
    vertices: Vec<f32>,
    uvs: Vec<f32>,
    deform: Vec<f32>,
}

impl OwnedFrame {
    /// 写しを、元の [`Frame`] と同じ読み口で借りる。
    ///
    /// Borrows the copy as a [`Frame`].
    pub fn frame(&self) -> Frame<'_> {
        // The copied arrays have passed the check of `Frame::new`.
        Frame {
            commands: &self.commands,
            arrays: Arrays {
                indices: &self.indices,
                vertices: SharedBuffer {
                    data: &self.vertices,
                },
                uvs: SharedBuffer { data: &self.uvs },
                deform: SharedBuffer { data: &self.deform },
            },
        }
    }
}

/// 描画の命令。
///
/// A drawing command.
#[non_exhaustive]
pub enum Command<'a> {
    /// パーツを描く。
    ///
    /// Draw a part.
    DrawPart(DrawPart<'a>),
    /// 合成の描き先へ描き始める。
    ///
    /// Begin to draw into the textures of a dynamic composite. The [crate documentation](crate#drawing) says why these
    /// textures must be kept.
    BeginDynamicComposite(DynamicPass<'a>),
    /// 合成の描き先へ描き終える。中身は、対になる開始と同じである。
    ///
    /// End drawing into the textures of a dynamic composite. The content is the same as in the matching begin.
    EndDynamicComposite(DynamicPass<'a>),
    /// マスクを作り始める。
    ///
    /// Begin to make a mask.
    BeginMask {
        /// ステンシルを使う印。
        ///
        /// Whether the mask uses the stencil.
        uses_stencil: bool,
    },
    /// マスクへ 1 つ描き足す。
    ///
    /// Add one shape to the mask.
    ApplyMask(ApplyMask<'a>),
    /// マスクを掛けて描く中身を始める。
    ///
    /// Begin the content that is drawn through the mask.
    BeginMaskContent,
    /// マスクを終える。
    ///
    /// End the mask.
    EndMask,
}

/// マスクへ描き足す相手。
///
/// The shape that is added to a mask.
pub enum ApplyMask<'a> {
    /// パーツ。
    ///
    /// A part.
    Part {
        /// 描いた所を隠すマスク（dodge）の印。
        ///
        /// Whether the mask hides the content where the shape is (dodge).
        dodge: bool,
        /// 相手の描画の中身。
        ///
        /// How to draw the part.
        part: DrawPart<'a>,
    },
    /// マスク専用のノード。
    ///
    /// A node that is only a mask.
    Mask {
        /// 描いた所を隠すマスク（dodge）の印。
        ///
        /// Whether the mask hides the content where the shape is (dodge).
        dodge: bool,
        /// 相手の描画の中身。
        ///
        /// How to draw the node.
        mask: MaskDraw<'a>,
    },
}

/// 命令を読む。知らない種類は `None`。
fn read<'a>(raw: &'a NicxCommand, arrays: Arrays<'a>) -> Option<Command<'a>> {
    let part = DrawPart {
        packet: &raw.part,
        arrays,
    };
    let pass = DynamicPass {
        packet: &raw.dynamic_pass,
    };
    Some(match raw.kind {
        NICX_CMD_DRAW_PART => Command::DrawPart(part),
        NICX_CMD_BEGIN_DYNAMIC_COMPOSITE => Command::BeginDynamicComposite(pass),
        NICX_CMD_END_DYNAMIC_COMPOSITE => Command::EndDynamicComposite(pass),
        NICX_CMD_BEGIN_MASK => Command::BeginMask {
            uses_stencil: raw.uses_stencil != 0,
        },
        NICX_CMD_APPLY_MASK => {
            let dodge = raw.mask_is_dodge != 0;
            Command::ApplyMask(match raw.mask_source {
                NICX_MASK_SOURCE_PART => ApplyMask::Part { dodge, part },
                NICX_MASK_SOURCE_MASK => ApplyMask::Mask {
                    dodge,
                    mask: MaskDraw {
                        packet: &raw.mask,
                        arrays,
                    },
                },
                _ => return None,
            })
        }
        NICX_CMD_BEGIN_MASK_CONTENT => Command::BeginMaskContent,
        NICX_CMD_END_MASK => Command::EndMask,
        _ => return None,
    })
}

/// 命令の種類が分かり、位置と数とインデックスの値が配列に収まることを確かめる。
fn check(raw: &NicxCommand, arrays: Arrays<'_>) -> core::result::Result<(), &'static str> {
    let command = read(raw, arrays).ok_or("an unknown kind")?;
    let Arrays {
        indices,
        vertices,
        uvs,
        deform,
    } = arrays;
    let (ranges, indices, count) = match &command {
        Command::DrawPart(part) | Command::ApplyMask(ApplyMask::Part { part, .. }) => (
            [
                Some(part.vertex_range()),
                Some(part.uv_range()),
                Some(part.deform_range()),
            ],
            slice(
                indices,
                part.packet.index_offset.into(),
                part.packet.index_count,
            ),
            part.vertex_count(),
        ),
        Command::ApplyMask(ApplyMask::Mask { mask, .. }) => (
            [Some(mask.vertex_range()), None, Some(mask.deform_range())],
            slice(
                indices,
                mask.packet.index_offset.into(),
                mask.packet.index_count,
            ),
            mask.vertex_count(),
        ),
        _ => return Ok(()),
    };
    for (range, buffer, problem) in [
        (ranges[0], vertices, "a vertex range outside of its buffer"),
        (ranges[1], uvs, "a uv range outside of its buffer"),
        (ranges[2], deform, "a deform range outside of its buffer"),
    ] {
        if range.is_some_and(|range| buffer.points(range, count).is_none()) {
            return Err(problem);
        }
    }
    let indices = indices.ok_or("an index range outside of the indices")?;
    if indices.iter().any(|&index| u32::from(index) >= count) {
        return Err("an index that is not below its vertex count");
    }
    Ok(())
}

/// `start` からの `count` 個。空の列は、位置がどこを指していても空である。
fn slice<T>(data: &[T], start: u64, count: u32) -> Option<&[T]> {
    if count == 0 {
        return Some(&[]);
    }
    let end = usize::try_from(start + u64::from(count)).ok()?;
    data.get(start as usize..end)
}

/// 頂点の x の列と y の列。
#[derive(Clone, Copy, Default)]
struct Points<'a> {
    xs: &'a [f32],
    ys: &'a [f32],
}

impl<'a> Points<'a> {
    fn iter(self) -> impl ExactSizeIterator<Item = [f32; 2]> + use<'a> {
        self.xs.iter().zip(self.ys).map(|(&x, &y)| [x, y])
    }
}

/// 共有バッファ 1 本。頂点ごとの 2 つの値を、x を全部並べた後に y を全部並べて持つ。
///
/// One shared buffer: two values for each vertex, first all x and then all y.
#[derive(Clone, Copy)]
pub struct SharedBuffer<'a> {
    data: &'a [f32],
}

impl<'a> SharedBuffer<'a> {
    /// 頂点の数を返す。[`as_slice`](Self::as_slice) の長さの半分である。
    ///
    /// Gives the number of vertices: half the length of [`as_slice`](Self::as_slice).
    pub fn vertex_count(&self) -> usize {
        self.data.len() / 2
    }

    /// 全体を返す。
    ///
    /// Gives the whole buffer.
    pub fn as_slice(&self) -> &'a [f32] {
        self.data
    }

    /// 前半の、全部の頂点の x を返す。
    ///
    /// Gives the first half: the x of every vertex.
    pub fn xs(&self) -> &'a [f32] {
        &self.data[..self.vertex_count()]
    }

    /// 後半の、全部の頂点の y を返す。
    ///
    /// Gives the second half: the y of every vertex.
    pub fn ys(&self) -> &'a [f32] {
        &self.data[self.vertex_count()..]
    }

    fn points(&self, range: BufferRange, count: u32) -> Option<Points<'a>> {
        let offset = u64::from(range.offset);
        Some(Points {
            xs: slice(self.data, offset, count)?,
            ys: slice(self.data, u64::from(range.stride) + offset, count)?,
        })
    }

    /// 確かめた範囲の値を返す。
    fn read(
        &self,
        range: BufferRange,
        count: u32,
    ) -> impl ExactSizeIterator<Item = [f32; 2]> + use<'a> {
        self.points(range, count).unwrap_or_default().iter()
    }
}

/// 1 つの命令の頂点が、共有バッファのどこに在るか。
///
/// Both numbers count `f32` elements of [`SharedBuffer::as_slice`], not bytes: vertex `i` of the command has x at
/// `data[offset + i]` and y at `data[stride + offset + i]`. When the command has no vertices, the numbers mean
/// nothing and can be outside of the buffer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct BufferRange {
    /// 最初の頂点の x の位置。
    ///
    /// The place of the x of the first vertex.
    pub offset: u32,
    /// 同じ頂点の x から y までの間隔。
    ///
    /// The distance from the x to the y of the same vertex.
    pub stride: u32,
}

/// パーツの描画の中身。
///
/// How to draw one part.
pub struct DrawPart<'a> {
    packet: &'a NicxPartPacket,
    arrays: Arrays<'a>,
}

impl<'a> DrawPart<'a> {
    /// 出どころのパーツの番号を返す。nicxlive がノードを渡さないときは `PartId(0)` である。
    ///
    /// Gives the number of the part that the command comes from, or `PartId(0)` when nicxlive gives no node.
    pub fn part_id(&self) -> PartId {
        PartId(self.packet.part_id)
    }

    /// モデルの行列を返す。4 つずつの行が順に並ぶ。
    ///
    /// Gives the model matrix, row by row. It applies to column vectors.
    pub fn model_matrix(&self) -> &'a [f32; 16] {
        &self.packet.model_matrix
    }

    /// 描画の行列を返す。4 つずつの行が順に並ぶ。
    ///
    /// Gives the render matrix, row by row. Multiply it by the model matrix (render × model) to get what
    /// [`MaskDraw::mvp`] has.
    pub fn render_matrix(&self) -> &'a [f32; 16] {
        &self.packet.render_matrix
    }

    /// 描画の回転を返す。
    ///
    /// Gives the rotation for rendering in radians.
    pub fn render_rotation(&self) -> f32 {
        self.packet.render_rotation
    }

    /// 乗算の色（tint）を返す。
    ///
    /// Gives the multiply color (tint).
    pub fn tint(&self) -> [f32; 3] {
        self.packet.tint
    }

    /// スクリーンの色（screen tint）を返す。
    ///
    /// Gives the screen color (screen tint).
    pub fn screen_tint(&self) -> [f32; 3] {
        self.packet.screen_tint
    }

    /// 不透明度を返す。
    ///
    /// Gives the opacity.
    pub fn opacity(&self) -> f32 {
        self.packet.opacity
    }

    /// 発光（emission）の強さを返す。
    ///
    /// Gives the strength of the emission.
    pub fn emission_strength(&self) -> f32 {
        self.packet.emission_strength
    }

    /// マスクのしきい値を返す。
    ///
    /// Gives the threshold for masks.
    pub fn mask_threshold(&self) -> f32 {
        self.packet.mask_threshold
    }

    /// ブレンドの種類を、nicxlive の整数のまま返す。
    ///
    /// Gives the blend mode as the integer of nicxlive (`BlendMode` in its `core/nodes/common.hpp`).
    pub fn blend_mode(&self) -> i32 {
        self.packet.blend_mode
    }

    /// 多段のブレンドの印を返す。
    ///
    /// Tells whether nicxlive marks the part for multistage blending.
    pub fn multistage_blend(&self) -> bool {
        self.flag(NICX_PART_MULTISTAGE_BLEND)
    }

    /// emission か bump のテクスチャを持つ印を返す。
    ///
    /// Tells whether the part has an emissive or a bump texture.
    pub fn has_emission_or_bump(&self) -> bool {
        self.flag(NICX_PART_EMISSION_OR_BUMP)
    }

    /// マスクとして描く印を返す。
    ///
    /// Tells whether the part is drawn as a mask.
    pub fn is_mask(&self) -> bool {
        self.flag(NICX_PART_IS_MASK)
    }

    /// 描ける印を返す。
    ///
    /// Tells whether there is something to draw. It is false for a part without vertices or indices, which has a
    /// command all the same.
    pub fn renderable(&self) -> bool {
        self.flag(NICX_PART_RENDERABLE)
    }

    fn flag(&self, flag: u32) -> bool {
        self.packet.flags & flag != 0
    }

    /// テクスチャを、albedo・emissive・bump の順で返す。
    ///
    /// Gives the albedo, emissive and bump textures, in this order.
    pub fn textures(&self) -> [Option<TextureHandle>; 3] {
        self.packet.texture_handles.map(TextureHandle::from_native)
    }

    /// 原点を返す。
    ///
    /// Gives the origin of the vertices. See [`positions`](Self::positions).
    pub fn origin(&self) -> [f32; 2] {
        self.packet.origin
    }

    /// 頂点の数を返す。
    ///
    /// Gives the number of vertices.
    pub fn vertex_count(&self) -> u32 {
        self.packet.vertex_count
    }

    /// 頂点ごとの位置を返す。
    ///
    /// Gives the position of each vertex. The model matrix applies to position - [`origin`](Self::origin) + deform.
    pub fn positions(&self) -> impl ExactSizeIterator<Item = [f32; 2]> + use<'a> {
        self.arrays
            .vertices
            .read(self.vertex_range(), self.packet.vertex_count)
    }

    /// 頂点ごとの UV を返す。
    ///
    /// Gives the texture coordinates of each vertex.
    ///
    /// In a broken model a part can have fewer UVs than vertices. The missing ones are then those of the next part in
    /// the buffer; at the end of the buffer, [`Renderer::with_commands`](crate::Renderer::with_commands) refuses the
    /// whole frame.
    pub fn uvs(&self) -> impl ExactSizeIterator<Item = [f32; 2]> + use<'a> {
        self.arrays
            .uvs
            .read(self.uv_range(), self.packet.vertex_count)
    }

    /// 頂点ごとの移動量（deform）を返す。
    ///
    /// Gives the offset (deform) of each vertex in this frame.
    pub fn deforms(&self) -> impl ExactSizeIterator<Item = [f32; 2]> + use<'a> {
        self.arrays
            .deform
            .read(self.deform_range(), self.packet.vertex_count)
    }

    /// 三角形のインデックスを返す。値は、この命令の頂点の番号である。
    ///
    /// Gives the indices of the triangles. They count the vertices of this command, from 0.
    pub fn indices(&self) -> &'a [u16] {
        let NicxPartPacket {
            index_offset,
            index_count,
            ..
        } = *self.packet;
        slice(self.arrays.indices, index_offset.into(), index_count).unwrap_or_default()
    }

    /// nicxlive が付けたインデックスの列の番号を返す。テクスチャのハンドルではない。
    ///
    /// Gives the number that nicxlive uses for the index list. It is not a texture handle.
    pub fn index_handle(&self) -> u64 {
        self.packet.index_handle
    }

    /// 頂点の、共有バッファの中の位置を返す。
    ///
    /// Gives the place of the vertices in [`Frame::vertices`].
    pub fn vertex_range(&self) -> BufferRange {
        BufferRange {
            offset: self.packet.vertex_offset,
            stride: self.packet.vertex_stride,
        }
    }

    /// UV の、共有バッファの中の位置を返す。
    ///
    /// Gives the place of the texture coordinates in [`Frame::uvs`].
    pub fn uv_range(&self) -> BufferRange {
        BufferRange {
            offset: self.packet.uv_offset,
            stride: self.packet.uv_stride,
        }
    }

    /// deform の、共有バッファの中の位置を返す。
    ///
    /// Gives the place of the offsets in [`Frame::deform`].
    pub fn deform_range(&self) -> BufferRange {
        BufferRange {
            offset: self.packet.deform_offset,
            stride: self.packet.deform_stride,
        }
    }
}

/// マスク専用のノードの描画の中身。
///
/// How to draw a node that is only a mask.
pub struct MaskDraw<'a> {
    packet: &'a NicxMaskPacket,
    arrays: Arrays<'a>,
}

impl<'a> MaskDraw<'a> {
    /// モデルの行列を返す。4 つずつの行が順に並ぶ。
    ///
    /// Gives the model matrix, row by row. It applies to column vectors.
    pub fn model_matrix(&self) -> &'a [f32; 16] {
        &self.packet.model_matrix
    }

    /// モデルの行列まで掛けた、描画の行列を返す。4 つずつの行が順に並ぶ。
    ///
    /// Gives the product of the render matrix and the model matrix, row by row.
    pub fn mvp(&self) -> &'a [f32; 16] {
        &self.packet.mvp
    }

    /// 原点を返す。
    ///
    /// Gives the origin of the vertices. See [`positions`](Self::positions).
    pub fn origin(&self) -> [f32; 2] {
        self.packet.origin
    }

    /// 頂点の数を返す。
    ///
    /// Gives the number of vertices.
    pub fn vertex_count(&self) -> u32 {
        self.packet.vertex_count
    }

    /// 頂点ごとの位置を返す。
    ///
    /// Gives the position of each vertex. The model matrix applies to position - [`origin`](Self::origin) + deform.
    pub fn positions(&self) -> impl ExactSizeIterator<Item = [f32; 2]> + use<'a> {
        self.arrays
            .vertices
            .read(self.vertex_range(), self.packet.vertex_count)
    }

    /// 頂点ごとの移動量（deform）を返す。
    ///
    /// Gives the offset (deform) of each vertex in this frame.
    pub fn deforms(&self) -> impl ExactSizeIterator<Item = [f32; 2]> + use<'a> {
        self.arrays
            .deform
            .read(self.deform_range(), self.packet.vertex_count)
    }

    /// 三角形のインデックスを返す。値は、この命令の頂点の番号である。
    ///
    /// Gives the indices of the triangles. They count the vertices of this command, from 0.
    pub fn indices(&self) -> &'a [u16] {
        let NicxMaskPacket {
            index_offset,
            index_count,
            ..
        } = *self.packet;
        slice(self.arrays.indices, index_offset.into(), index_count).unwrap_or_default()
    }

    /// nicxlive が付けたインデックスの列の番号を返す。テクスチャのハンドルではない。
    ///
    /// Gives the number that nicxlive uses for the index list. It is not a texture handle.
    pub fn index_handle(&self) -> u64 {
        self.packet.index_handle
    }

    /// 頂点の、共有バッファの中の位置を返す。
    ///
    /// Gives the place of the vertices in [`Frame::vertices`].
    pub fn vertex_range(&self) -> BufferRange {
        BufferRange {
            offset: self.packet.vertex_offset,
            stride: self.packet.vertex_stride,
        }
    }

    /// deform の、共有バッファの中の位置を返す。
    ///
    /// Gives the place of the offsets in [`Frame::deform`].
    pub fn deform_range(&self) -> BufferRange {
        BufferRange {
            offset: self.packet.deform_offset,
            stride: self.packet.deform_stride,
        }
    }
}

/// 合成の描き先と、元へ戻すための情報。
///
/// The textures of a dynamic composite, and what to go back to after it.
pub struct DynamicPass<'a> {
    packet: &'a NicxDynamicPass,
}

impl DynamicPass<'_> {
    /// 描き先のテクスチャの 3 つの枠を返す。使うのは先頭の [`texture_count`](Self::texture_count) 個である。
    ///
    /// Gives three texture slots, of which the first [`texture_count`](Self::texture_count) are used.
    pub fn textures(&self) -> [Option<TextureHandle>; 3] {
        self.packet.textures.map(TextureHandle::from_native)
    }

    /// 描き先のテクスチャの数を返す。
    ///
    /// Gives the number of textures to draw into.
    pub fn texture_count(&self) -> u32 {
        self.packet.texture_count
    }

    /// ステンシルのテクスチャを返す。
    ///
    /// Gives the stencil texture.
    pub fn stencil(&self) -> Option<TextureHandle> {
        TextureHandle::from_native(self.packet.stencil)
    }

    /// 拡大率を返す。
    ///
    /// Gives the scale.
    pub fn scale(&self) -> [f32; 2] {
        self.packet.scale
    }

    /// 回転を返す。
    ///
    /// Gives the rotation in radians.
    pub fn rotation_z(&self) -> f32 {
        self.packet.rotation_z
    }

    /// 自動の拡大の印を返す。
    ///
    /// Tells whether nicxlive marks the composite as scaled automatically.
    pub fn auto_scaled(&self) -> bool {
        self.packet.auto_scaled != 0
    }

    /// 元の描き先を返す。nicxlive が渡さないときは `None` である。
    ///
    /// Gives the target to go back to, if nicxlive names one.
    ///
    /// The bundled nicxlive normally gives `None`. Remember the target that you were drawing into yourself, and go back
    /// to it at [`Command::EndDynamicComposite`].
    pub fn orig_buffer(&self) -> Option<TextureHandle> {
        TextureHandle::from_native(self.packet.orig_buffer)
    }

    /// 元の viewport を、x・y・幅・高さの順で返す。
    ///
    /// Gives the viewport to go back to: x, y, width and height.
    pub fn orig_viewport(&self) -> [i32; 4] {
        self.packet.orig_viewport
    }

    /// 描き先の数を返す。
    ///
    /// Gives the number of draw buffers.
    pub fn draw_buffer_count(&self) -> i32 {
        self.packet.draw_buffer_count
    }

    /// ステンシルを持つ印を返す。
    ///
    /// Tells whether the composite has a stencil.
    pub fn has_stencil(&self) -> bool {
        self.packet.has_stencil != 0
    }
}

#[cfg(test)]
#[path = "frame_tests.rs"]
mod tests;

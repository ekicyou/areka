/* C interface to the bundled nicxlive. */
#ifndef NICX_SHIM_H
#define NICX_SHIM_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#define NICX_SHIM_ABI_VERSION 1

typedef uint32_t NicxResult;
#define NICX_OK 0
#define NICX_INVALID_ARGUMENT 1
#define NICX_FAILURE 2
#define NICX_EXCEPTION 3

typedef struct NicxRenderer NicxRenderer;
typedef struct NicxPuppet NicxPuppet;

/* NicxCommand::kind */
#define NICX_CMD_DRAW_PART 0
#define NICX_CMD_BEGIN_DYNAMIC_COMPOSITE 1
#define NICX_CMD_END_DYNAMIC_COMPOSITE 2
#define NICX_CMD_BEGIN_MASK 3
#define NICX_CMD_APPLY_MASK 4
#define NICX_CMD_BEGIN_MASK_CONTENT 5
#define NICX_CMD_END_MASK 6

/* NicxCommand::mask_source */
#define NICX_MASK_SOURCE_PART 0
#define NICX_MASK_SOURCE_MASK 1

/* NicxPartPacket::flags */
#define NICX_PART_IS_MASK 1
#define NICX_PART_RENDERABLE 2
#define NICX_PART_MULTISTAGE_BLEND 4
#define NICX_PART_EMISSION_OR_BUMP 8

/* Shared buffers */
#define NICX_BUFFER_VERTICES 0
#define NICX_BUFFER_UVS 1
#define NICX_BUFFER_DEFORM 2

/* Struct fields are fixed-width integers, floats and arrays of them, without padding,
   so that every target has the same layout. */

typedef struct NicxTextureDesc {
    int32_t width, height, channels, mip_levels, format;
    uint32_t render_target, stencil;
} NicxTextureDesc;

typedef size_t (*NicxCreateTextureFn)(void* user_data, const NicxTextureDesc* desc);
typedef void (*NicxUpdateTextureFn)(void* user_data, size_t handle, const uint8_t* data, size_t data_length,
                                    int32_t width, int32_t height, int32_t channels);
typedef void (*NicxReleaseTextureFn)(void* user_data, size_t handle);
typedef void (*NicxLogFn)(void* user_data, const char* message, size_t length);

typedef struct NicxParamInfo {
    uint32_t uuid, is_vec2;
    float min[2], max[2], defaults[2];
} NicxParamInfo;

typedef struct NicxParamValue {
    float value[2], latest_internal[2];
} NicxParamValue;

typedef struct NicxPartPacket {
    float model_matrix[16], render_matrix[16];
    float render_rotation, tint[3], screen_tint[3], opacity, emission_strength, mask_threshold;
    int32_t blend_mode;
    uint32_t flags, part_id, texture_count;
    uint64_t texture_handles[3]; /* albedo, emissive, bump; 0 means none */
    float origin[2];
    uint32_t vertex_offset, vertex_stride, uv_offset, uv_stride, deform_offset, deform_stride;
    uint32_t vertex_count, index_offset, index_count, reserved;
    uint64_t index_handle;
} NicxPartPacket;

typedef struct NicxMaskPacket {
    float model_matrix[16], mvp[16], origin[2];
    uint32_t vertex_offset, vertex_stride, deform_offset, deform_stride;
    uint32_t vertex_count, index_offset, index_count, reserved;
    uint64_t index_handle;
} NicxMaskPacket;

typedef struct NicxDynamicPass {
    uint64_t textures[3], stencil, orig_buffer;
    uint32_t texture_count, auto_scaled;
    float scale[2], rotation_z;
    int32_t orig_viewport[4], draw_buffer_count;
    uint32_t has_stencil, reserved;
} NicxDynamicPass;

typedef struct NicxCommand {
    uint32_t kind, uses_stencil, mask_source, mask_is_dodge;
    NicxPartPacket part;
    NicxMaskPacket mask;
    NicxDynamicPass dynamic_pass;
} NicxCommand;

typedef struct NicxRenderTargets {
    uint64_t render, composite, blend;
    int32_t viewport_width, viewport_height;
} NicxRenderTargets;

typedef struct NicxTextureStats {
    uint64_t created, released, current;
} NicxTextureStats;

/* `which` of nicx_layout */
#define NICX_LAYOUT_TEXTURE_DESC 0
#define NICX_LAYOUT_PARAM_INFO 1
#define NICX_LAYOUT_PARAM_VALUE 2
#define NICX_LAYOUT_PART_PACKET 3
#define NICX_LAYOUT_MASK_PACKET 4
#define NICX_LAYOUT_DYNAMIC_PASS 5
#define NICX_LAYOUT_COMMAND 6
#define NICX_LAYOUT_RENDER_TARGETS 7
#define NICX_LAYOUT_TEXTURE_STATS 8

uint32_t nicx_shim_abi_version(void);

/* Writes the size, the alignment and the offset of each field in declaration order.
   At most `capacity` values are written; `out_count` receives the full number of values.
   `out_values` may be NULL when `capacity` is 0. */
NicxResult nicx_layout(uint32_t which, uint32_t* out_values, size_t capacity, size_t* out_count);

#ifdef __cplusplus
}
#endif

#endif

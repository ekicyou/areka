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

/* `axes` of nicx_puppet_param_set */
#define NICX_AXIS_X 1
#define NICX_AXIS_Y 2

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

/* A vertex range of a packet counts floats of a shared buffer: vertex i has x at data[offset + i] and
   y at data[stride + offset + i]. An index range counts elements of nicx_frame_indices. A matrix has its
   four rows one after another. */

typedef struct NicxPartPacket {
    float model_matrix[16], render_matrix[16];
    float render_rotation, tint[3], screen_tint[3], opacity, emission_strength, mask_threshold;
    int32_t blend_mode;
    uint32_t flags, part_id, texture_count; /* part_id is 0 when nicxlive gives no node */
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

/* Every field that the kind does not use is 0:
   DRAW_PART uses `part`; BEGIN_DYNAMIC_COMPOSITE and END_DYNAMIC_COMPOSITE use `dynamic_pass`;
   BEGIN_MASK uses `uses_stencil`; APPLY_MASK uses `mask_source`, `mask_is_dodge` and, as `mask_source`
   says, `part` or `mask`; BEGIN_MASK_CONTENT and END_MASK use nothing. */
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

/* Every function that returns NicxResult keeps C++ exceptions inside and returns NICX_EXCEPTION for them.
   A handle that is NULL or was not returned by this API gives NICX_INVALID_ARGUMENT.
   The library is not thread-safe: use everything except the last error text from one thread, the one
   that called nicx_runtime_init. */

uint32_t nicx_shim_abi_version(void);

/* Writes the size, the alignment and the offset of each field in declaration order.
   At most `capacity` values are written; `out_count` receives the full number of values.
   `out_values` may be NULL when `capacity` is 0. */
NicxResult nicx_layout(uint32_t which, uint32_t* out_values, size_t capacity, size_t* out_count);

/* Copies the text of the last result other than NICX_OK on the calling thread. A successful call leaves
   the text as it is, so read it right after the failure; it is empty when nothing failed yet.
   At most `capacity` bytes are written, without a terminating NUL; `out_length` receives the full length.
   The bytes are not always UTF-8. `buffer` may be NULL when `capacity` is 0.
   A failure of this function itself does not replace the text. */
NicxResult nicx_last_error_message(char* buffer, size_t capacity, size_t* out_length);

/* Starts the runtime; does nothing harmful when it is already started. */
NicxResult nicx_runtime_init(void);

/* Ends the runtime. Destroy the renderers first: handles that are left become invalid and the release
   callbacks of their textures are not called. */
NicxResult nicx_runtime_term(void);

/* Sets the receiver of the log messages of nicxlive; NULL removes it. It stays set across
   nicx_runtime_term. `message` is valid only during the call and is not always UTF-8.
   The callback must not call this API or unwind. */
NicxResult nicx_set_log_callback(NicxLogFn callback, void* user_data);

/* Creates a renderer. Call nicx_runtime_init first. The viewport sides must be 1 or more and the three
   callbacks must not be NULL; `user_data` may be NULL. `out_renderer` is written only on success.
   The callbacks receive `user_data` and are called only during the functions of this renderer, for the
   last time in nicx_renderer_destroy. The texture description and the texture data are valid only during
   the call; `data` is NULL when `data_length` is 0. The create callback returns the handle of the new
   texture, unique among the living textures of this renderer, or 0 when it fails.
   The callbacks must not call this API or unwind. */
NicxResult nicx_renderer_create(int32_t viewport_width, int32_t viewport_height, void* user_data,
                                NicxCreateTextureFn create_texture, NicxUpdateTextureFn update_texture,
                                NicxReleaseTextureFn release_texture, NicxRenderer** out_renderer);

/* Unloads the puppet of the renderer if there is one, then destroys the renderer and has the host release
   the textures that are left. When the puppet cannot be unloaded cleanly, the renderer is destroyed all the
   same and the result reports the failed unloading. The handles of the renderer and of its puppet are
   invalid after this call, whatever the result is. */
NicxResult nicx_renderer_destroy(NicxRenderer* renderer);

/* Gives the texture handles of the render targets (0 means none) and the viewport of the last frame that
   was begun. Everything is 0 before the first frame. */
NicxResult nicx_renderer_render_targets(NicxRenderer* renderer, NicxRenderTargets* out_targets);

/* Gives the numbers of textures that nicxlive has counted for this renderer. */
NicxResult nicx_renderer_texture_stats(NicxRenderer* renderer, NicxTextureStats* out_stats);

/* Loads a puppet (INP or INX) into the renderer. A renderer holds one puppet: when it has one already, the
   result is NICX_INVALID_ARGUMENT and that puppet stays as it is. A puppet that cannot be read gives
   NICX_FAILURE, for C++ exceptions too, and the renderer can load again. `out_puppet` is written only on
   success. The textures of the puppet are created during the call.

   nicx_puppet_load_file hands the path to nicxlive: `path_length` bytes without a terminating NUL, no NUL
   inside, extension .inp or .inx in lower case. On Windows nicxlive opens it in the ANSI code page, so a
   UTF-8 path that is not ASCII works only where that code page is UTF-8. Reading the file yourself and
   calling nicx_puppet_load_memory works for every path.
   nicx_puppet_load_memory copies the data; it is not needed after the call. */
NicxResult nicx_puppet_load_file(NicxRenderer* renderer, const char* path, size_t path_length,
                                 NicxPuppet** out_puppet);
NicxResult nicx_puppet_load_memory(NicxRenderer* renderer, const uint8_t* data, size_t length,
                                   NicxPuppet** out_puppet);

/* Unloads the puppet and has the host release its textures; its renderer can then load another one. The
   handle is invalid after this call, whatever the result is. */
NicxResult nicx_puppet_unload(NicxPuppet* puppet);

/* The parameters and the parts of a puppet are read by index, from 0 to the count minus 1; another index
   gives NICX_INVALID_ARGUMENT. Both tables stay the same until the puppet is unloaded.
   At most `name_capacity` bytes of the name are written, without a terminating NUL; `out_name_length`
   receives the full length. The bytes are not always UTF-8 and may contain a NUL. `name_buffer` may be
   NULL when `name_capacity` is 0. Outputs are written only on success. */
NicxResult nicx_puppet_param_count(NicxPuppet* puppet, size_t* out_count);
NicxResult nicx_puppet_param_info(NicxPuppet* puppet, size_t index, NicxParamInfo* out_info, char* name_buffer,
                                  size_t name_capacity, size_t* out_name_length);

/* Gives the current value and the value that the last tick used. */
NicxResult nicx_puppet_param_get(NicxPuppet* puppet, size_t index, NicxParamValue* out_value);

/* Writes the axes named by `axes` (NICX_AXIS_X, NICX_AXIS_Y or both) and leaves the other one as it is; the
   next tick uses the value. No axis, an unknown bit, and NICX_AXIS_Y on a parameter whose is_vec2 is 0 give
   NICX_INVALID_ARGUMENT. The values are neither checked nor clamped to the range.
   A tick can overwrite the value: physics and other parameters do so on every tick for the parameters they
   drive, and an automation does so when the merge mode of the parameter is Forced. */
NicxResult nicx_puppet_param_set(NicxPuppet* puppet, size_t index, uint32_t axes, float x, float y);

/* The parts are in tree order, parts with the same name included. `out_part_id` receives the UUID of the
   node, the same number as NicxPartPacket::part_id. */
NicxResult nicx_puppet_part_count(NicxPuppet* puppet, size_t* out_count);
NicxResult nicx_puppet_part_info(NicxPuppet* puppet, size_t index, uint32_t* out_part_id, char* name_buffer,
                                 size_t name_capacity, size_t* out_name_length);

/* Set the scale and the translation of the whole puppet. Call them before the tick of a frame: a call between
   the tick and the emit changes only a part of the commands of that frame. The values are not checked. */
NicxResult nicx_puppet_set_scale(NicxPuppet* puppet, float sx, float sy);
NicxResult nicx_puppet_set_translation(NicxPuppet* puppet, float tx, float ty);

/* A frame is begin, tick, emit, reads and flush, in this order. The order is not checked: another order
   gives a frame that misses commands or has old values, not a crash. Frames of several renderers may
   alternate. */

/* Begins a frame and sets the viewport of the renderer; the sides must be 1 or more. The two render targets
   are created again when the size differs from the last frame. */
NicxResult nicx_frame_begin(NicxRenderer* renderer, int32_t viewport_width, int32_t viewport_height);

/* Advances the puppet by `delta_seconds`. The value is not checked; nicxlive takes one that is not positive
   and finite as 0. Each puppet has its own clock: it starts at 0 when the puppet is loaded and advances only by
   the successful ticks of that puppet, not by those of other puppets. */
NicxResult nicx_puppet_tick(NicxPuppet* puppet, double delta_seconds);

/* Makes the commands of the frame and gives their number: 0 without a puppet. `out_command_count` is written
   only on success. Emit once for each tick: nicxlive uses up what the tick prepared. A dynamic composite that
   did not change has no commands of its own; its texture is drawn as the last emit that had them left it. */
NicxResult nicx_frame_emit(NicxRenderer* renderer, size_t* out_command_count);

/* Give the result of the last nicx_frame_emit: the commands, the indices of all of them, and a shared buffer
   (NICX_BUFFER_*) of 2 * `*out_vertex_count` floats, all x first and then all y. The shared buffers hold the
   vertices of the puppets of every renderer.
   The result can be read until the next begin, tick, emit or flush of a frame, load or unload of a puppet, or
   end of a renderer or of the runtime, for whichever renderer; the pointers are valid as long. Outside that
   time, and when there is nothing, the pointer is NULL and the count is 0, with NICX_OK. */
NicxResult nicx_frame_commands(NicxRenderer* renderer, const NicxCommand** out_commands, size_t* out_count);
NicxResult nicx_frame_indices(NicxRenderer* renderer, const uint16_t** out_indices, size_t* out_count);
NicxResult nicx_frame_shared_buffer(NicxRenderer* renderer, uint32_t which, const float** out_data,
                                    size_t* out_vertex_count);

/* Ends the frame: its result can no longer be read. */
NicxResult nicx_frame_flush(NicxRenderer* renderer);

#ifdef __cplusplus
}
#endif

#endif

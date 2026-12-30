// 上流の口を C の関数で出し直す翻訳単位。
//
// 上流のファイルの中だけで見える名前を使うので、unity_native.cpp を丸ごと取り込む。
#include "unity_native.cpp"

#include "nicx_shim.h"

#include <type_traits>

// 構造体ごとの欄と、その位置。数はどの的でも同じである。
#define NICX_TEXTURE_DESC_FIELDS(X) \
    X(NicxTextureDesc, width, 0) \
    X(NicxTextureDesc, height, 4) \
    X(NicxTextureDesc, channels, 8) \
    X(NicxTextureDesc, mip_levels, 12) \
    X(NicxTextureDesc, format, 16) \
    X(NicxTextureDesc, render_target, 20) \
    X(NicxTextureDesc, stencil, 24)

#define NICX_PARAM_INFO_FIELDS(X) \
    X(NicxParamInfo, uuid, 0) \
    X(NicxParamInfo, is_vec2, 4) \
    X(NicxParamInfo, min, 8) \
    X(NicxParamInfo, max, 16) \
    X(NicxParamInfo, defaults, 24)

#define NICX_PARAM_VALUE_FIELDS(X) \
    X(NicxParamValue, value, 0) \
    X(NicxParamValue, latest_internal, 8)

#define NICX_PART_PACKET_FIELDS(X) \
    X(NicxPartPacket, model_matrix, 0) \
    X(NicxPartPacket, render_matrix, 64) \
    X(NicxPartPacket, render_rotation, 128) \
    X(NicxPartPacket, tint, 132) \
    X(NicxPartPacket, screen_tint, 144) \
    X(NicxPartPacket, opacity, 156) \
    X(NicxPartPacket, emission_strength, 160) \
    X(NicxPartPacket, mask_threshold, 164) \
    X(NicxPartPacket, blend_mode, 168) \
    X(NicxPartPacket, flags, 172) \
    X(NicxPartPacket, part_id, 176) \
    X(NicxPartPacket, texture_count, 180) \
    X(NicxPartPacket, texture_handles, 184) \
    X(NicxPartPacket, origin, 208) \
    X(NicxPartPacket, vertex_offset, 216) \
    X(NicxPartPacket, vertex_stride, 220) \
    X(NicxPartPacket, uv_offset, 224) \
    X(NicxPartPacket, uv_stride, 228) \
    X(NicxPartPacket, deform_offset, 232) \
    X(NicxPartPacket, deform_stride, 236) \
    X(NicxPartPacket, vertex_count, 240) \
    X(NicxPartPacket, index_offset, 244) \
    X(NicxPartPacket, index_count, 248) \
    X(NicxPartPacket, reserved, 252) \
    X(NicxPartPacket, index_handle, 256)

#define NICX_MASK_PACKET_FIELDS(X) \
    X(NicxMaskPacket, model_matrix, 0) \
    X(NicxMaskPacket, mvp, 64) \
    X(NicxMaskPacket, origin, 128) \
    X(NicxMaskPacket, vertex_offset, 136) \
    X(NicxMaskPacket, vertex_stride, 140) \
    X(NicxMaskPacket, deform_offset, 144) \
    X(NicxMaskPacket, deform_stride, 148) \
    X(NicxMaskPacket, vertex_count, 152) \
    X(NicxMaskPacket, index_offset, 156) \
    X(NicxMaskPacket, index_count, 160) \
    X(NicxMaskPacket, reserved, 164) \
    X(NicxMaskPacket, index_handle, 168)

#define NICX_DYNAMIC_PASS_FIELDS(X) \
    X(NicxDynamicPass, textures, 0) \
    X(NicxDynamicPass, stencil, 24) \
    X(NicxDynamicPass, orig_buffer, 32) \
    X(NicxDynamicPass, texture_count, 40) \
    X(NicxDynamicPass, auto_scaled, 44) \
    X(NicxDynamicPass, scale, 48) \
    X(NicxDynamicPass, rotation_z, 56) \
    X(NicxDynamicPass, orig_viewport, 60) \
    X(NicxDynamicPass, draw_buffer_count, 76) \
    X(NicxDynamicPass, has_stencil, 80) \
    X(NicxDynamicPass, reserved, 84)

#define NICX_COMMAND_FIELDS(X) \
    X(NicxCommand, kind, 0) \
    X(NicxCommand, uses_stencil, 4) \
    X(NicxCommand, mask_source, 8) \
    X(NicxCommand, mask_is_dodge, 12) \
    X(NicxCommand, part, 16) \
    X(NicxCommand, mask, 280) \
    X(NicxCommand, dynamic_pass, 456)

#define NICX_RENDER_TARGETS_FIELDS(X) \
    X(NicxRenderTargets, render, 0) \
    X(NicxRenderTargets, composite, 8) \
    X(NicxRenderTargets, blend, 16) \
    X(NicxRenderTargets, viewport_width, 24) \
    X(NicxRenderTargets, viewport_height, 28)

#define NICX_TEXTURE_STATS_FIELDS(X) \
    X(NicxTextureStats, created, 0) \
    X(NicxTextureStats, released, 8) \
    X(NicxTextureStats, current, 16)

#define NICX_CHECK_OFFSET(type, field, expected) \
    static_assert(offsetof(type, field) == (expected), #type "::" #field " is not at " #expected);
#define NICX_FIELD_SIZE(type, field, expected) +sizeof(type::field)
#define NICX_FIELD_OFFSET(type, field, expected) , offsetof(type, field)

// 欄の大きさの和を構造体の大きさと比べ、一覧の書き漏らしと詰め物の両方を見つける。
#define NICX_LAYOUT(type, size, align, fields) \
    static_assert(std::is_standard_layout_v<type> && std::is_trivial_v<type>, #type " is not POD"); \
    static_assert(sizeof(type) == (size), #type " is not " #size " bytes"); \
    static_assert(alignof(type) == (align), #type " is not aligned to " #align); \
    static_assert(0 fields(NICX_FIELD_SIZE) == sizeof(type), #type " has padding or an unlisted field"); \
    fields(NICX_CHECK_OFFSET) \
    static constexpr std::uint32_t k##type##Layout[] = {sizeof(type), alignof(type) fields(NICX_FIELD_OFFSET)}

NICX_LAYOUT(NicxTextureDesc, 28, 4, NICX_TEXTURE_DESC_FIELDS);
NICX_LAYOUT(NicxParamInfo, 32, 4, NICX_PARAM_INFO_FIELDS);
NICX_LAYOUT(NicxParamValue, 16, 4, NICX_PARAM_VALUE_FIELDS);
NICX_LAYOUT(NicxPartPacket, 264, 8, NICX_PART_PACKET_FIELDS);
NICX_LAYOUT(NicxMaskPacket, 176, 8, NICX_MASK_PACKET_FIELDS);
NICX_LAYOUT(NicxDynamicPass, 88, 8, NICX_DYNAMIC_PASS_FIELDS);
NICX_LAYOUT(NicxCommand, 544, 8, NICX_COMMAND_FIELDS);
NICX_LAYOUT(NicxRenderTargets, 32, 8, NICX_RENDER_TARGETS_FIELDS);
NICX_LAYOUT(NicxTextureStats, 24, 8, NICX_TEXTURE_STATS_FIELDS);

// 呼ばない。shim が頼る上流の名前と型が変わったら、ここでコンパイルを止める。
[[maybe_unused]] static std::uint32_t upstream_names(void* renderer, void* puppet, const std::vector<std::uint8_t>& data) {
    std::lock_guard<std::mutex> lock(gMutex);
    RendererCtx& ctx = *gRenderers.at(renderer);
    const std::shared_ptr<RenderBackend> previous = getCurrentRenderBackend();
    setCurrentRenderBackend(ctx.backend);
    inSetViewport(0, 0);

    std::shared_ptr<Puppet> loaded = gPuppets.at(puppet)->puppet;
    if (fmt::inVerifyMagicBytes(data)) loaded = fmt::inLoadPuppetFromMemory<Puppet>(data);
    ctx.puppetHandles.push_back(puppet);
    ensurePuppetTextures(ctx, loaded);
    inDrainPendingTextureDisposals();
    applyTextureCommands(ctx);
    setCurrentRenderBackend(previous);

    std::uint32_t sum = static_cast<std::uint32_t>(loaded->parameters.size());
    for (const auto& part : loaded->getAllParts()) {
        const nicxlive::core::common::NullableString& name = part->name;
        sum += part->uuid + static_cast<std::uint32_t>(name.size());
    }
    for (const auto& command : ctx.backend->queue) {
        if (const std::shared_ptr<nodes::Part> part = command.partPacket.node.lock()) sum += part->uuid;
    }
    return sum;
}

struct NicxRenderer {
    void* upstream{nullptr};
    void* user_data{nullptr};
    NicxCreateTextureFn create_texture{nullptr};
    NicxUpdateTextureFn update_texture{nullptr};
    NicxReleaseTextureFn release_texture{nullptr};
    std::int32_t viewport_width{0};
    std::int32_t viewport_height{0};
    NicxPuppet* puppet{nullptr};
    std::vector<NicxCommand> commands{};
    std::vector<std::uint16_t> indices{};
};

struct NicxPuppet {
    void* upstream;
};

namespace {

// 呼び手へ渡したハンドルの表。ここに無いポインタの中身は読まない。
std::unordered_map<NicxRenderer*, std::unique_ptr<NicxRenderer>> gRendererTable;
std::unordered_map<NicxPuppet*, std::unique_ptr<NicxPuppet>> gPuppetTable;

thread_local std::string tLastError;
NicxLogFn gLogReceiver{nullptr};

NicxResult failed(NicxResult result, std::string_view text) noexcept {
    try {
        tLastError = text;
    } catch (...) {
        tLastError.clear();
    }
    return result;
}

// どの関数も本体をこれで包む。上流は、std::exception でない D の誤りの型も投げる。
template <class Body>
NicxResult guarded(Body&& body) noexcept {
    try {
        return body();
    } catch (const std::exception& error) {
        return failed(NICX_EXCEPTION, error.what());
    } catch (const d_runtime::ExceptionMessage& error) {
        return failed(NICX_EXCEPTION, error.ngExceptionMessage());
    } catch (...) {
        return failed(NICX_EXCEPTION, "unknown C++ exception");
    }
}

bool copy_text(std::string_view text, char* buffer, std::size_t capacity, std::size_t* out_length) noexcept {
    if (!out_length || (!buffer && capacity > 0)) return false;
    std::copy_n(text.data(), (std::min)(capacity, text.size()), buffer);
    *out_length = text.size();
    return true;
}

void relay_log(const char* message, std::size_t length, void* user_data) {
    gLogReceiver(user_data, message, length);
}

NicxResult unknown_renderer() noexcept { return failed(NICX_INVALID_ARGUMENT, "NULL or unknown renderer handle"); }

// 上流へ渡す利用者のデータは、shim の NicxRenderer である。
std::size_t relay_create_texture(int width, int height, int channels, int mip_levels, int format, bool render_target,
                                 bool stencil, void* user_data) {
    const auto& renderer = *static_cast<const NicxRenderer*>(user_data);
    const NicxTextureDesc desc{width, height, channels, mip_levels, format, render_target, stencil};
    return renderer.create_texture(renderer.user_data, &desc);
}

void relay_update_texture(std::size_t handle, const std::uint8_t* data, std::size_t length, int width, int height,
                          int channels, void* user_data) {
    const auto& renderer = *static_cast<const NicxRenderer*>(user_data);
    renderer.update_texture(renderer.user_data, handle, data, length, width, height, channels);
}

void relay_release_texture(std::size_t handle, void* user_data) {
    const auto& renderer = *static_cast<const NicxRenderer*>(user_data);
    renderer.release_texture(renderer.user_data, handle);
}

} // namespace

extern "C" {

std::uint32_t nicx_shim_abi_version(void) { return NICX_SHIM_ABI_VERSION; }

NicxResult nicx_layout(std::uint32_t which, std::uint32_t* out_values, std::size_t capacity, std::size_t* out_count) {
    return guarded([&]() -> NicxResult {
        if (!out_count || (!out_values && capacity > 0)) return failed(NICX_INVALID_ARGUMENT, "nicx_layout: NULL output");
        std::span<const std::uint32_t> layout;
        switch (which) {
        case NICX_LAYOUT_TEXTURE_DESC: layout = kNicxTextureDescLayout; break;
        case NICX_LAYOUT_PARAM_INFO: layout = kNicxParamInfoLayout; break;
        case NICX_LAYOUT_PARAM_VALUE: layout = kNicxParamValueLayout; break;
        case NICX_LAYOUT_PART_PACKET: layout = kNicxPartPacketLayout; break;
        case NICX_LAYOUT_MASK_PACKET: layout = kNicxMaskPacketLayout; break;
        case NICX_LAYOUT_DYNAMIC_PASS: layout = kNicxDynamicPassLayout; break;
        case NICX_LAYOUT_COMMAND: layout = kNicxCommandLayout; break;
        case NICX_LAYOUT_RENDER_TARGETS: layout = kNicxRenderTargetsLayout; break;
        case NICX_LAYOUT_TEXTURE_STATS: layout = kNicxTextureStatsLayout; break;
        default: return failed(NICX_INVALID_ARGUMENT, "nicx_layout: unknown struct");
        }
        std::copy_n(layout.begin(), (std::min)(capacity, layout.size()), out_values);
        *out_count = layout.size();
        return NICX_OK;
    });
}

NicxResult nicx_last_error_message(char* buffer, std::size_t capacity, std::size_t* out_length) {
    if (!copy_text(tLastError, buffer, capacity, out_length)) return NICX_INVALID_ARGUMENT;
    return NICX_OK;
}

NicxResult nicx_runtime_init(void) {
    return guarded([] {
        njgRuntimeInit();
        // 上流の時計の「前の時刻」は終了の後も残る。ここで進めないと、次の Tick の経過秒が負になる。
        inUpdate();
        return NICX_OK;
    });
}

NicxResult nicx_runtime_term(void) {
    return guarded([] {
        gPuppetTable.clear();
        gRendererTable.clear();
        njgRuntimeTerm();
        return NICX_OK;
    });
}

NicxResult nicx_set_log_callback(NicxLogFn callback, void* user_data) {
    return guarded([&] {
        gLogReceiver = callback;
        njgSetLogCallback(callback ? relay_log : nullptr, user_data);
        return NICX_OK;
    });
}

NicxResult nicx_renderer_create(std::int32_t viewport_width, std::int32_t viewport_height, void* user_data,
                                NicxCreateTextureFn create_texture, NicxUpdateTextureFn update_texture,
                                NicxReleaseTextureFn release_texture, NicxRenderer** out_renderer) {
    return guarded([&]() -> NicxResult {
        if (viewport_width < 1 || viewport_height < 1)
            return failed(NICX_INVALID_ARGUMENT, "nicx_renderer_create: viewport side is less than 1");
        if (!create_texture || !update_texture || !release_texture || !out_renderer)
            return failed(NICX_INVALID_ARGUMENT, "nicx_renderer_create: NULL callback or output");

        auto created = std::make_unique<NicxRenderer>();
        NicxRenderer* const renderer = created.get();
        renderer->user_data = user_data;
        renderer->create_texture = create_texture;
        renderer->update_texture = update_texture;
        renderer->release_texture = release_texture;
        renderer->viewport_width = viewport_width;
        renderer->viewport_height = viewport_height;

        // 表へ先に載せる。後で載せると、載せるのに失敗したときに上流の Renderer が残る。
        gRendererTable.emplace(renderer, std::move(created));
        const UnityRendererConfig config{viewport_width, viewport_height};
        const UnityResourceCallbacks callbacks{renderer, relay_create_texture, relay_update_texture,
                                               relay_release_texture};
        const NicxResult result = guarded([&]() -> NicxResult {
            if (njgCreateRenderer(&config, &callbacks, &renderer->upstream) != NjgResult::Ok)
                return failed(NICX_FAILURE, "cannot create the renderer");
            return NICX_OK;
        });
        if (result == NICX_OK) *out_renderer = renderer;
        else gRendererTable.erase(renderer);
        return result;
    });
}

NicxResult nicx_renderer_destroy(NicxRenderer* renderer) {
    return guarded([&]() -> NicxResult {
        // 上流が途中で例外を投げると、同じ Puppet をもう一度は後始末できない。先に表から外して最後まで進める。
        const auto owned = gRendererTable.extract(renderer);
        if (owned.empty()) return unknown_renderer();
        NicxResult unloaded = NICX_OK;
        if (NicxPuppet* puppet = renderer->puppet) {
            unloaded = guarded([&]() -> NicxResult {
                if (njgUnloadPuppet(renderer->upstream, puppet->upstream) != NjgResult::Ok)
                    return failed(NICX_FAILURE, "cannot unload the puppet of the renderer");
                return NICX_OK;
            });
            gPuppetTable.erase(puppet);
        }
        njgDestroyRenderer(renderer->upstream);
        return unloaded;
    });
}

NicxResult nicx_renderer_render_targets(NicxRenderer* renderer, NicxRenderTargets* out_targets) {
    return guarded([&]() -> NicxResult {
        if (!gRendererTable.contains(renderer)) return unknown_renderer();
        if (!out_targets) return failed(NICX_INVALID_ARGUMENT, "nicx_renderer_render_targets: NULL output");
        const NjgRenderTargets targets = njgGetRenderTargets(renderer->upstream);
        *out_targets = {targets.renderFramebuffer, targets.compositeFramebuffer, targets.blendFramebuffer,
                        targets.viewportWidth, targets.viewportHeight};
        return NICX_OK;
    });
}

NicxResult nicx_renderer_texture_stats(NicxRenderer* renderer, NicxTextureStats* out_stats) {
    return guarded([&]() -> NicxResult {
        if (!gRendererTable.contains(renderer)) return unknown_renderer();
        if (!out_stats) return failed(NICX_INVALID_ARGUMENT, "nicx_renderer_texture_stats: NULL output");
        const TextureStats stats = njgGetTextureStats(renderer->upstream);
        *out_stats = {stats.created, stats.released, stats.current};
        return NICX_OK;
    });
}

} // extern "C"

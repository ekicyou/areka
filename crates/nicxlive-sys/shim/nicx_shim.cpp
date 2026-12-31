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
[[maybe_unused]] static std::uint32_t upstream_names(void* renderer) {
    inSetViewport(0, 0);
    std::uint32_t sum = 0;
    for (const auto& command : gRenderers.at(renderer)->backend->queue) {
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
    void* upstream{nullptr};
    NicxRenderer* renderer{nullptr};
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
NicxResult guarded(Body&& body, NicxResult on_exception = NICX_EXCEPTION) noexcept {
    try {
        return body();
    } catch (const std::exception& error) {
        return failed(on_exception, error.what());
    } catch (const d_runtime::ExceptionMessage& error) {
        return failed(on_exception, error.ngExceptionMessage());
    } catch (...) {
        return failed(on_exception, "unknown C++ exception");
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
NicxResult unknown_puppet() noexcept { return failed(NICX_INVALID_ARGUMENT, "NULL or unknown puppet handle"); }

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

// njgLoadPuppet は、誤りの文をログにだけ出す。読み込みの間、ログを通しながら最後の 1 件を控える。
class LastLog {
public:
    LastLog()
        : callback_(std::exchange(gLogCallback, keep)), user_data_(std::exchange(gLogUserData, this)) {}
    ~LastLog() {
        gLogCallback = callback_;
        gLogUserData = user_data_;
    }
    LastLog(const LastLog&) = delete;
    LastLog& operator=(const LastLog&) = delete;

    std::string text{"cannot load the puppet"};

private:
    static void keep(const char* message, std::size_t length, void* user_data) {
        auto& log = *static_cast<LastLog*>(user_data);
        log.text.assign(message, length);
        if (log.callback_) log.callback_(message, length, log.user_data_);
    }

    NjgLogFn callback_;
    void* user_data_;
};

// njgLoadPuppet の写し。手順と錠の範囲は上流と同じで、違うのはデータの出どころと、結果とログの文だけである。
NicxResult load_from_memory(void* renderer, const std::uint8_t* data, std::size_t length, void** out_puppet) {
    std::shared_ptr<QueueRenderBackend> requested_backend;
    {
        std::lock_guard<std::mutex> lock(gMutex);
        requested_backend = gRenderers.at(renderer)->backend;
    }
    struct RestoreBackend {
        std::shared_ptr<RenderBackend> previous;
        ~RestoreBackend() { setCurrentRenderBackend(previous); }
    } restore{getCurrentRenderBackend()};
    setCurrentRenderBackend(requested_backend);
    const auto load = [&]() -> NicxResult {
        std::vector<std::uint8_t> buffer(data, data + length);
        if (!fmt::inVerifyMagicBytes(buffer)) return failed(NICX_FAILURE, "Invalid data format for INP/INX puppet");
        auto pup = fmt::inLoadPuppetFromMemory<Puppet>(common::SharedArray<std::uint8_t>(std::move(buffer)));
        if (auto root = pup->actualRoot()) {
            std::function<void(const std::shared_ptr<nodes::Node>&)> mark_projectables;
            mark_projectables = [&](const std::shared_ptr<nodes::Node>& n) {
                if (!n) return;
                if (auto part = std::dynamic_pointer_cast<nodes::Part>(n)) part->syncTextureIds();
                if (auto proj = std::dynamic_pointer_cast<nodes::Projectable>(n)) proj->setIgnorePuppet(true);
                for (const auto& child : n->childrenList()) mark_projectables(child);
            };
            mark_projectables(root);
            pup->rescanNodes();
            root->build(true);
        }
        auto ctx = std::make_unique<PuppetCtx>();
        unityLog("[physics-check] drivers=" + std::to_string(pup->getDrivers().size()) +
                 " enabled=" + std::to_string(pup->enableDrivers));
        for (const auto& driver : pup->getDrivers()) {
            unityLog("[physics-check] active=" + std::to_string(driver->renderEnabled()) +
                     " parameters=" + std::to_string(driver->getAffectedParameters().size()));
        }
        ctx->puppet = pup;
        void* handle = ctx.get();
        {
            std::lock_guard<std::mutex> lock(gMutex);
            gPuppets[handle] = std::move(ctx);
            auto rit = gRenderers.find(renderer);
            if (rit != gRenderers.end()) {
                pup->setRenderBackend(rit->second->backend);
                rit->second->puppetHandles.push_back(handle);
                ensurePuppetTextures(*rit->second, pup);
            }
        }
        *out_puppet = handle;
        return NICX_OK;
    };
    const NicxResult result = guarded(load, NICX_FAILURE);
    if (result == NICX_OK) return result;
    unityLog("[nicxlive] nicx_puppet_load_memory: " + tLastError);
    inDrainPendingTextureDisposals();
    {
        std::lock_guard<std::mutex> lock(gMutex);
        auto it = gRenderers.find(renderer);
        if (it != gRenderers.end()) applyTextureCommands(*it->second);
    }
    return result;
}

// 上流は、表へ載せた後で失敗した読み込みの Puppet を残す。shim の控えに無い物がそれである。
void discard_failed_load(void* renderer) {
    void* left = nullptr;
    {
        std::lock_guard<std::mutex> lock(gMutex);
        for (const auto& loaded : gPuppets) {
            if (std::none_of(gPuppetTable.begin(), gPuppetTable.end(),
                             [&](const auto& known) { return known.second->upstream == loaded.first; }))
                left = loaded.first;
        }
        if (!left) return;
        gRenderers.at(renderer)->puppetHandles.assign(1, left);
    }
    njgUnloadPuppet(renderer, left);
}

// 2 つの読み込みに共通の、引数の検査と控えの出し入れ。`load` は上流のハンドルを書く。
template <class Load>
NicxResult load_puppet(NicxRenderer* renderer, const void* input, NicxPuppet** out_puppet, Load&& load) noexcept {
    return guarded([&]() -> NicxResult {
        if (!gRendererTable.contains(renderer)) return unknown_renderer();
        if (!input || !out_puppet) return failed(NICX_INVALID_ARGUMENT, "puppet load: NULL input or output");
        if (renderer->puppet) return failed(NICX_INVALID_ARGUMENT, "the renderer already has a puppet");

        auto created = std::make_unique<NicxPuppet>();
        NicxPuppet* const puppet = created.get();
        puppet->renderer = renderer;
        gPuppetTable.emplace(puppet, std::move(created));
        const NicxResult result = guarded([&] { return load(renderer->upstream, &puppet->upstream); }, NICX_FAILURE);
        if (result == NICX_OK) {
            renderer->puppet = puppet;
            *out_puppet = puppet;
        } else {
            gPuppetTable.erase(puppet);
            discard_failed_load(renderer->upstream);
        }
        return result;
    }, NICX_FAILURE);
}

// ハンドルを確かめ、上流の Puppet を `body` へ渡す。
template <class Body>
NicxResult with_puppet(NicxPuppet* puppet, Body&& body) noexcept {
    return guarded([&]() -> NicxResult {
        if (!gPuppetTable.contains(puppet)) return unknown_puppet();
        std::shared_ptr<Puppet> loaded;
        {
            std::lock_guard<std::mutex> lock(gMutex);
            loaded = gPuppets.at(puppet->upstream)->puppet;
        }
        return body(*loaded);
    });
}

template <class Body>
NicxResult with_parameter(NicxPuppet* puppet, std::size_t index, Body&& body) noexcept {
    return with_puppet(puppet, [&](Puppet& loaded) -> NicxResult {
        if (index >= loaded.parameters.size())
            return failed(NICX_INVALID_ARGUMENT, "the parameter index is out of range");
        return body(*d_runtime::ngRequireObject(loaded.parameters[index]));
    });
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
        // Puppet の後始末に失敗しても、Renderer は破棄する。先に表から外して最後まで進める。
        const auto owned = gRendererTable.extract(renderer);
        if (owned.empty()) return unknown_renderer();
        const NicxResult unloaded = renderer->puppet ? nicx_puppet_unload(renderer->puppet) : NICX_OK;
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

NicxResult nicx_puppet_load_file(NicxRenderer* renderer, const char* path, std::size_t path_length,
                                 NicxPuppet** out_puppet) {
    return load_puppet(renderer, path, out_puppet, [&](void* upstream, void** out_upstream) -> NicxResult {
        const std::string terminated(path, path_length);
        if (terminated.find('\0') != std::string::npos)
            return failed(NICX_INVALID_ARGUMENT, "the puppet path contains a NUL");
        LastLog log;
        if (njgLoadPuppet(upstream, terminated.c_str(), out_upstream) != NjgResult::Ok)
            return failed(NICX_FAILURE, log.text);
        return NICX_OK;
    });
}

NicxResult nicx_puppet_load_memory(NicxRenderer* renderer, const std::uint8_t* data, std::size_t length,
                                   NicxPuppet** out_puppet) {
    return load_puppet(renderer, data, out_puppet, [&](void* upstream, void** out_upstream) {
        return load_from_memory(upstream, data, length, out_upstream);
    });
}

NicxResult nicx_puppet_unload(NicxPuppet* puppet) {
    return guarded([&]() -> NicxResult {
        // 上流が途中で例外を投げると、同じ Puppet をもう一度は後始末できない。先に控えを外す。
        const auto owned = gPuppetTable.extract(puppet);
        if (owned.empty()) return unknown_puppet();
        puppet->renderer->puppet = nullptr;
        if (njgUnloadPuppet(puppet->renderer->upstream, puppet->upstream) != NjgResult::Ok)
            return failed(NICX_FAILURE, "cannot unload the puppet");
        return NICX_OK;
    });
}

NicxResult nicx_puppet_param_count(NicxPuppet* puppet, std::size_t* out_count) {
    return with_puppet(puppet, [&](Puppet& loaded) -> NicxResult {
        if (!out_count) return failed(NICX_INVALID_ARGUMENT, "nicx_puppet_param_count: NULL output");
        *out_count = loaded.parameters.size();
        return NICX_OK;
    });
}

NicxResult nicx_puppet_param_info(NicxPuppet* puppet, std::size_t index, NicxParamInfo* out_info, char* name_buffer,
                                  std::size_t name_capacity, std::size_t* out_name_length) {
    return with_parameter(puppet, index, [&](const auto& param) -> NicxResult {
        if (!out_info || !copy_text(param.name, name_buffer, name_capacity, out_name_length))
            return failed(NICX_INVALID_ARGUMENT, "nicx_puppet_param_info: NULL output");
        *out_info = {param.uuid, param.isVec2, {param.min.x, param.min.y}, {param.max.x, param.max.y},
                     {param.defaults.x, param.defaults.y}};
        return NICX_OK;
    });
}

NicxResult nicx_puppet_param_get(NicxPuppet* puppet, std::size_t index, NicxParamValue* out_value) {
    return with_parameter(puppet, index, [&](const auto& param) -> NicxResult {
        if (!out_value) return failed(NICX_INVALID_ARGUMENT, "nicx_puppet_param_get: NULL output");
        *out_value = {{param.value.x, param.value.y}, {param.latestInternal.x, param.latestInternal.y}};
        return NICX_OK;
    });
}

NicxResult nicx_puppet_param_set(NicxPuppet* puppet, std::size_t index, std::uint32_t axes, float x, float y) {
    return with_parameter(puppet, index, [&](auto& param) -> NicxResult {
        const std::uint32_t known = param.isVec2 ? NICX_AXIS_X | NICX_AXIS_Y : NICX_AXIS_X;
        if (axes == 0 || (axes & ~known) != 0)
            return failed(NICX_INVALID_ARGUMENT, "the parameter does not have the named axes");
        if (axes & NICX_AXIS_X) param.value.x = x;
        if (axes & NICX_AXIS_Y) param.value.y = y;
        return NICX_OK;
    });
}

NicxResult nicx_puppet_part_count(NicxPuppet* puppet, std::size_t* out_count) {
    return with_puppet(puppet, [&](Puppet& loaded) -> NicxResult {
        if (!out_count) return failed(NICX_INVALID_ARGUMENT, "nicx_puppet_part_count: NULL output");
        *out_count = loaded.getAllParts().size();
        return NICX_OK;
    });
}

NicxResult nicx_puppet_part_info(NicxPuppet* puppet, std::size_t index, std::uint32_t* out_part_id, char* name_buffer,
                                 std::size_t name_capacity, std::size_t* out_name_length) {
    return with_puppet(puppet, [&](Puppet& loaded) -> NicxResult {
        // shortcut: 呼ぶたびに木をたどる。ノードが数万のモデルで一覧が遅くなったら、読み込みのときに控える。
        const auto parts = loaded.getAllParts();
        if (index >= parts.size()) return failed(NICX_INVALID_ARGUMENT, "the part index is out of range");
        const nodes::Part& part = *parts[index];
        if (!out_part_id || !copy_text(part.name, name_buffer, name_capacity, out_name_length))
            return failed(NICX_INVALID_ARGUMENT, "nicx_puppet_part_info: NULL output");
        *out_part_id = part.uuid;
        return NICX_OK;
    });
}

NicxResult nicx_puppet_set_scale(NicxPuppet* puppet, float sx, float sy) {
    return guarded([&]() -> NicxResult {
        if (!gPuppetTable.contains(puppet)) return unknown_puppet();
        if (njgSetPuppetScale(puppet->upstream, sx, sy) != NjgResult::Ok)
            return failed(NICX_FAILURE, "cannot set the puppet scale");
        return NICX_OK;
    });
}

NicxResult nicx_puppet_set_translation(NicxPuppet* puppet, float tx, float ty) {
    return guarded([&]() -> NicxResult {
        if (!gPuppetTable.contains(puppet)) return unknown_puppet();
        if (njgSetPuppetTranslation(puppet->upstream, tx, ty) != NjgResult::Ok)
            return failed(NICX_FAILURE, "cannot set the puppet translation");
        return NICX_OK;
    });
}

} // extern "C"

// SPDX-License-Identifier: Apache-2.0
// Standalone engine-only Vulkan render, toggle, seam, resize, orientation & resource-loss
// verification probe for EIDOLITH v0.6.0 AION (LUMEN II).
// Uses dynamic Vulkan loading on Windows (RTX 4070 Laptop GPU) and libvulkan on Linux (Lavapipe).
// Separately reports: cpu_packet_gen_us, shader_and_pipeline_compile_us, vulkan_gpu_exec_us.

#define VK_NO_PROTOTYPES
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#else
#include <dlfcn.h>
#endif
#include <vulkan/vulkan_core.h>

#include <chrono>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#include "eidolith_aion_v1.h"
#include "eidolith_lumen_transform.hpp"
#include "lumen_quad_frag_spv.hpp"
#include "lumen_quad_vert_spv.hpp"

namespace {

using Clock = std::chrono::steady_clock;

int64_t usSince(Clock::time_point t0) {
    return std::chrono::duration_cast<std::chrono::microseconds>(Clock::now() - t0).count();
}

struct PushConstants {
    float view_w, view_h, time_s, quality;
    float m00, m01, m10, m11;
};
static_assert(sizeof(PushConstants) == 32, "PushConstants must stay 32 bytes");
static_assert(sizeof(EidolithAionQuadV1) == 68, "EidolithAionQuadV1 must match 68-byte shader layout");

void writePpm(const std::string& path, uint32_t w, uint32_t h, const uint8_t* rgba) {
    FILE* f = nullptr;
#ifdef _WIN32
    if (fopen_s(&f, path.c_str(), "wb") != 0) f = nullptr;
#else
    f = std::fopen(path.c_str(), "wb");
#endif
    if (!f) return;
    std::fprintf(f, "P6\n%u %u\n255\n", w, h);
    for (uint32_t i = 0; i < w * h; ++i) {
        std::fwrite(rgba + i * 4, 1, 3, f);
    }
    std::fclose(f);
}

void* openVkLib() {
#ifdef _WIN32
    return reinterpret_cast<void*>(LoadLibraryA("vulkan-1.dll"));
#else
    void* h = dlopen("libvulkan.so.1", RTLD_NOW | RTLD_LOCAL);
    if (!h) h = dlopen("libvulkan.so", RTLD_NOW | RTLD_LOCAL);
    return h;
#endif
}

void* symVk(void* lib, const char* name) {
#ifdef _WIN32
    return reinterpret_cast<void*>(GetProcAddress(reinterpret_cast<HMODULE>(lib), name));
#else
    return dlsym(lib, name);
#endif
}

void closeVkLib(void* lib) {
#ifdef _WIN32
    FreeLibrary(reinterpret_cast<HMODULE>(lib));
#else
    dlclose(lib);
#endif
}

} // namespace

int main(int argc, char** argv) {
    const std::string out_dir = (argc > 1) ? argv[1] : ".";
    void* vkLib = openVkLib();
    if (!vkLib) {
        std::fprintf(stderr, "SKIP: Vulkan loader unavailable\n");
        return 0;
    }
    auto getInstProc = reinterpret_cast<PFN_vkGetInstanceProcAddr>(symVk(vkLib, "vkGetInstanceProcAddr"));
    auto vkCreateInstance = reinterpret_cast<PFN_vkCreateInstance>(getInstProc(nullptr, "vkCreateInstance"));

    VkApplicationInfo app{};
    app.sType = VK_STRUCTURE_TYPE_APPLICATION_INFO;
    app.pApplicationName = "EIDOLITH-AION-VK-PROBE";
    app.apiVersion = VK_API_VERSION_1_1;
    VkInstanceCreateInfo ici{};
    ici.sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO;
    ici.pApplicationInfo = &app;
    VkInstance inst = VK_NULL_HANDLE;
    if (vkCreateInstance(&ici, nullptr, &inst) != VK_SUCCESS) {
        std::fprintf(stderr, "FAIL: vkCreateInstance\n");
        closeVkLib(vkLib);
        return 1;
    }

#define IPROC(n) auto n = reinterpret_cast<PFN_##n>(getInstProc(inst, #n))
    IPROC(vkEnumeratePhysicalDevices);
    IPROC(vkGetPhysicalDeviceProperties);
    IPROC(vkGetPhysicalDeviceMemoryProperties);
    IPROC(vkGetPhysicalDeviceQueueFamilyProperties);
    IPROC(vkCreateDevice);
    IPROC(vkGetDeviceProcAddr);
    IPROC(vkDestroyInstance);

    uint32_t dcount = 0;
    vkEnumeratePhysicalDevices(inst, &dcount, nullptr);
    if (dcount == 0) {
        std::fprintf(stderr, "SKIP: no Vulkan physical device\n");
        vkDestroyInstance(inst, nullptr);
        closeVkLib(vkLib);
        return 0;
    }
    std::vector<VkPhysicalDevice> devs(dcount);
    vkEnumeratePhysicalDevices(inst, &dcount, devs.data());
    VkPhysicalDevice phys = devs[0];
    VkPhysicalDeviceProperties props{};
    vkGetPhysicalDeviceProperties(phys, &props);
    VkPhysicalDeviceMemoryProperties memProps{};
    vkGetPhysicalDeviceMemoryProperties(phys, &memProps);

    uint32_t qfc = 0;
    vkGetPhysicalDeviceQueueFamilyProperties(phys, &qfc, nullptr);
    std::vector<VkQueueFamilyProperties> qfs(qfc);
    vkGetPhysicalDeviceQueueFamilyProperties(phys, &qfc, qfs.data());
    uint32_t qf = UINT32_MAX;
    uint32_t ts_bits = 0;
    for (uint32_t i = 0; i < qfc; ++i) {
        if (qfs[i].queueFlags & VK_QUEUE_GRAPHICS_BIT) {
            qf = i;
            ts_bits = qfs[i].timestampValidBits;
            break;
        }
    }
    if (qf == UINT32_MAX) {
        std::fprintf(stderr, "FAIL: no graphics queue\n");
        return 2;
    }

    const float prio = 1.0f;
    VkDeviceQueueCreateInfo dqci{VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO, nullptr, 0, qf, 1, &prio};
    VkDeviceCreateInfo dci{VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, nullptr, 0, 1, &dqci, 0, nullptr, 0, nullptr, nullptr};
    VkDevice dev = VK_NULL_HANDLE;
    if (vkCreateDevice(phys, &dci, nullptr, &dev) != VK_SUCCESS) {
        std::fprintf(stderr, "FAIL: vkCreateDevice\n");
        return 3;
    }

#define DPROC(n) auto n = reinterpret_cast<PFN_##n>(vkGetDeviceProcAddr(dev, #n))
    DPROC(vkGetDeviceQueue);
    DPROC(vkCreateBuffer); DPROC(vkGetBufferMemoryRequirements); DPROC(vkAllocateMemory); DPROC(vkBindBufferMemory);
    DPROC(vkMapMemory); DPROC(vkUnmapMemory); DPROC(vkFreeMemory); DPROC(vkDestroyBuffer);
    DPROC(vkCreateImage); DPROC(vkGetImageMemoryRequirements); DPROC(vkBindImageMemory); DPROC(vkDestroyImage);
    DPROC(vkCreateImageView); DPROC(vkDestroyImageView); DPROC(vkCreateSampler); DPROC(vkDestroySampler);
    DPROC(vkCreateDescriptorSetLayout); DPROC(vkDestroyDescriptorSetLayout);
    DPROC(vkCreateDescriptorPool); DPROC(vkDestroyDescriptorPool); DPROC(vkAllocateDescriptorSets); DPROC(vkUpdateDescriptorSets);
    DPROC(vkCreatePipelineLayout); DPROC(vkDestroyPipelineLayout);
    DPROC(vkCreateRenderPass); DPROC(vkDestroyRenderPass);
    DPROC(vkCreateFramebuffer); DPROC(vkDestroyFramebuffer);
    DPROC(vkCreateShaderModule); DPROC(vkDestroyShaderModule);
    DPROC(vkCreateGraphicsPipelines); DPROC(vkDestroyPipeline);
    DPROC(vkCreateCommandPool); DPROC(vkDestroyCommandPool); DPROC(vkAllocateCommandBuffers); DPROC(vkFreeCommandBuffers);
    DPROC(vkBeginCommandBuffer); DPROC(vkEndCommandBuffer);
    DPROC(vkCmdPipelineBarrier); DPROC(vkCmdCopyBufferToImage); DPROC(vkCmdCopyImageToBuffer);
    DPROC(vkCmdBeginRenderPass); DPROC(vkCmdEndRenderPass);
    DPROC(vkCmdBindPipeline); DPROC(vkCmdBindDescriptorSets); DPROC(vkCmdPushConstants);
    DPROC(vkCmdBindVertexBuffers); DPROC(vkCmdDraw);
    DPROC(vkCmdSetViewport); DPROC(vkCmdSetScissor);
    DPROC(vkCreateQueryPool); DPROC(vkDestroyQueryPool); DPROC(vkCmdResetQueryPool); DPROC(vkCmdWriteTimestamp);
    DPROC(vkGetQueryPoolResults);
    DPROC(vkQueueSubmit); DPROC(vkQueueWaitIdle); DPROC(vkDeviceWaitIdle); DPROC(vkDestroyDevice);

    auto findMem = [&](uint32_t bits, VkMemoryPropertyFlags req) -> uint32_t {
        for (uint32_t i = 0; i < memProps.memoryTypeCount; ++i) {
            if ((bits & (1u << i)) && (memProps.memoryTypes[i].propertyFlags & req) == req) return i;
        }
        return UINT32_MAX;
    };

    VkQueue queue = VK_NULL_HANDLE;
    vkGetDeviceQueue(dev, qf, 0, &queue);
    VkCommandPoolCreateInfo cpci{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, nullptr, VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT, qf};
    VkCommandPool pool = VK_NULL_HANDLE;
    vkCreateCommandPool(dev, &cpci, nullptr, &pool);

    bool use_ts = (ts_bits > 0 && props.limits.timestampPeriod > 0.0f);
    VkQueryPool qpool = VK_NULL_HANDLE;
    if (use_ts) {
        VkQueryPoolCreateInfo qpci{VK_STRUCTURE_TYPE_QUERY_POOL_CREATE_INFO, nullptr, 0, VK_QUERY_TYPE_TIMESTAMP, 2, 0};
        if (vkCreateQueryPool(dev, &qpci, nullptr, &qpool) != VK_SUCCESS) use_ts = false;
    }

    // Create procedural EIDOLITH AION renderer-only engine!
    EidolithAionConfigV1 cfg{};
    cfg.abi_version = EIDOLITH_AION_ABI_VERSION;
    cfg.struct_size = static_cast<uint32_t>(sizeof(cfg));
    cfg.world_seed = 20261226ULL;
    cfg.world_width = 256;
    cfg.world_height = 256;
    cfg.requested_capabilities = EIDOLITH_AION_CAP_NEXUS | EIDOLITH_AION_CAP_AEGIS | EIDOLITH_AION_CAP_LUMEN_II;
    cfg.mode_flags = EIDOLITH_AION_MODE_SERIAL_ONLY;
    cfg.worker_count = 1;
    cfg.aegis_profile = 2; // Performance
    cfg.max_memory_bytes = 32ULL * 1024ULL * 1024ULL;
    cfg.max_resident_regions = 16;
    cfg.tick_hz = 60;
    EidolithAionHandle* eng = eidolith_aion_create_v1(&cfg);
    if (!eng) {
        std::fprintf(stderr, "FAIL: eidolith_aion_create_v1\n");
        return 4;
    }

    // Separate timing: shader & pipeline compilation.
    auto buildPipeline = [&](VkRenderPass& rp, VkDescriptorSetLayout& dsl, VkDescriptorPool& dp,
                             VkDescriptorSet& ds, VkPipelineLayout& pl, VkPipeline& pipe,
                             VkImage& whiteImg, VkDeviceMemory& whiteMem, VkImageView& whiteView,
                             VkSampler& whiteSampler, int64_t& compile_us_out) {
        const auto t0 = Clock::now();
        // Upload 2x2 procedural texture (streamed texture residency probe = 16 bytes).
        const uint8_t rgba[16] = {
            255,255,255,255, 220,235,255,255,
            235,220,255,255, 255,255,255,255
        };
        VkBuffer sb = VK_NULL_HANDLE; VkDeviceMemory sm = VK_NULL_HANDLE;
        VkBufferCreateInfo bci{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, nullptr, 0, 16, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr};
        vkCreateBuffer(dev, &bci, nullptr, &sb);
        VkMemoryRequirements mr{}; vkGetBufferMemoryRequirements(dev, sb, &mr);
        VkMemoryAllocateInfo mai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)};
        vkAllocateMemory(dev, &mai, nullptr, &sm);
        vkBindBufferMemory(dev, sb, sm, 0);
        void* p = nullptr; vkMapMemory(dev, sm, 0, 16, 0, &p); std::memcpy(p, rgba, 16); vkUnmapMemory(dev, sm);

        VkImageCreateInfo ici2{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO, nullptr, 0, VK_IMAGE_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {2, 2, 1}, 1, 1, VK_SAMPLE_COUNT_1_BIT, VK_IMAGE_TILING_OPTIMAL, VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr, VK_IMAGE_LAYOUT_UNDEFINED};
        vkCreateImage(dev, &ici2, nullptr, &whiteImg);
        vkGetImageMemoryRequirements(dev, whiteImg, &mr);
        VkMemoryAllocateInfo imai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)};
        vkAllocateMemory(dev, &imai, nullptr, &whiteMem);
        vkBindImageMemory(dev, whiteImg, whiteMem, 0);
        VkCommandBuffer cmd = VK_NULL_HANDLE;
        VkCommandBufferAllocateInfo cbai{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, nullptr, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1};
        vkAllocateCommandBuffers(dev, &cbai, &cmd);
        VkCommandBufferBeginInfo cbi{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO, nullptr, VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT, nullptr};
        vkBeginCommandBuffer(cmd, &cbi);
        VkImageMemoryBarrier b1{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, nullptr, 0, VK_ACCESS_TRANSFER_WRITE_BIT, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, whiteImg, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT, 0, 0, nullptr, 0, nullptr, 1, &b1);
        VkBufferImageCopy bic{0, 0, 0, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, {0, 0, 0}, {2, 2, 1}};
        vkCmdCopyBufferToImage(cmd, sb, whiteImg, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &bic);
        VkImageMemoryBarrier b2{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, nullptr, VK_ACCESS_TRANSFER_WRITE_BIT, VK_ACCESS_SHADER_READ_BIT, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, whiteImg, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT, 0, 0, nullptr, 0, nullptr, 1, &b2);
        vkEndCommandBuffer(cmd);
        VkSubmitInfo si{VK_STRUCTURE_TYPE_SUBMIT_INFO, nullptr, 0, nullptr, nullptr, 1, &cmd, 0, nullptr};
        vkQueueSubmit(queue, 1, &si, VK_NULL_HANDLE);
        vkQueueWaitIdle(queue);
        vkFreeCommandBuffers(dev, pool, 1, &cmd);
        vkDestroyBuffer(dev, sb, nullptr);
        vkFreeMemory(dev, sm, nullptr);

        VkImageViewCreateInfo ivci{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO, nullptr, 0, whiteImg, VK_IMAGE_VIEW_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {}, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        vkCreateImageView(dev, &ivci, nullptr, &whiteView);
        VkSamplerCreateInfo sci{VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO, nullptr, 0, VK_FILTER_NEAREST, VK_FILTER_NEAREST, VK_SAMPLER_MIPMAP_MODE_NEAREST, VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, 0, VK_FALSE, 1, VK_FALSE, VK_COMPARE_OP_ALWAYS, 0, 0, VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK, VK_FALSE};
        vkCreateSampler(dev, &sci, nullptr, &whiteSampler);

        VkDescriptorSetLayoutBinding bindings[4]{};
        for (uint32_t i = 0; i < 4; ++i) bindings[i] = {i, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, nullptr};
        VkDescriptorSetLayoutCreateInfo dslci{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO, nullptr, 0, 4, bindings};
        vkCreateDescriptorSetLayout(dev, &dslci, nullptr, &dsl);
        VkDescriptorPoolSize dps{VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 4};
        VkDescriptorPoolCreateInfo dpci{VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO, nullptr, 0, 1, 1, &dps};
        vkCreateDescriptorPool(dev, &dpci, nullptr, &dp);
        VkDescriptorSetAllocateInfo dsai{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO, nullptr, dp, 1, &dsl};
        vkAllocateDescriptorSets(dev, &dsai, &ds);
        VkDescriptorImageInfo dii[4]{};
        VkWriteDescriptorSet wds[4]{};
        for (uint32_t i = 0; i < 4; ++i) {
            dii[i] = {whiteSampler, whiteView, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL};
            wds[i] = {VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, nullptr, ds, i, 0, 1, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, &dii[i], nullptr, nullptr};
        }
        vkUpdateDescriptorSets(dev, 4, wds, 0, nullptr);

        VkPushConstantRange pcr{VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof(PushConstants)};
        VkPipelineLayoutCreateInfo plci{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO, nullptr, 0, 1, &dsl, 1, &pcr};
        vkCreatePipelineLayout(dev, &plci, nullptr, &pl);

        VkAttachmentDescription att{0, VK_FORMAT_R8G8B8A8_UNORM, VK_SAMPLE_COUNT_1_BIT, VK_ATTACHMENT_LOAD_OP_CLEAR, VK_ATTACHMENT_STORE_OP_STORE, VK_ATTACHMENT_LOAD_OP_DONT_CARE, VK_ATTACHMENT_STORE_OP_DONT_CARE, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL};
        VkAttachmentReference ar{0, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL};
        VkSubpassDescription sp{0, VK_PIPELINE_BIND_POINT_GRAPHICS, 0, nullptr, 1, &ar, nullptr, nullptr, 0, nullptr};
        VkRenderPassCreateInfo rpci{VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO, nullptr, 0, 1, &att, 1, &sp, 0, nullptr};
        vkCreateRenderPass(dev, &rpci, nullptr, &rp);

        VkShaderModule vm = VK_NULL_HANDLE, fm = VK_NULL_HANDLE;
        VkShaderModuleCreateInfo vsm{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO, nullptr, 0, eidolith::lumen::kLumenQuadVertSpvSizeBytes, eidolith::lumen::kLumenQuadVertSpv};
        VkShaderModuleCreateInfo fsm{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO, nullptr, 0, eidolith::lumen::kLumenQuadFragSpvSizeBytes, eidolith::lumen::kLumenQuadFragSpv};
        vkCreateShaderModule(dev, &vsm, nullptr, &vm);
        vkCreateShaderModule(dev, &fsm, nullptr, &fm);

        VkPipelineShaderStageCreateInfo stages[2] = {
            {VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, nullptr, 0, VK_SHADER_STAGE_VERTEX_BIT, vm, "main", nullptr},
            {VK_STRUCTURE_TYPE_PIPELINE_SHADER_STAGE_CREATE_INFO, nullptr, 0, VK_SHADER_STAGE_FRAGMENT_BIT, fm, "main", nullptr},
        };
        VkVertexInputBindingDescription vbd{0, sizeof(EidolithAionQuadV1), VK_VERTEX_INPUT_RATE_INSTANCE};
        VkVertexInputAttributeDescription vad[5] = {
            {0, 0, VK_FORMAT_R32G32B32A32_SFLOAT, offsetof(EidolithAionQuadV1, x0)},
            {1, 0, VK_FORMAT_R32G32B32A32_SFLOAT, offsetof(EidolithAionQuadV1, u0)},
            {2, 0, VK_FORMAT_R32G32B32A32_SFLOAT, offsetof(EidolithAionQuadV1, tr)},
            {3, 0, VK_FORMAT_R32G32B32A32_SFLOAT, offsetof(EidolithAionQuadV1, br)},
            {4, 0, VK_FORMAT_R32_UINT, offsetof(EidolithAionQuadV1, flags)},
        };
        VkPipelineVertexInputStateCreateInfo vi{VK_STRUCTURE_TYPE_PIPELINE_VERTEX_INPUT_STATE_CREATE_INFO, nullptr, 0, 1, &vbd, 5, vad};
        VkPipelineInputAssemblyStateCreateInfo ia{VK_STRUCTURE_TYPE_PIPELINE_INPUT_ASSEMBLY_STATE_CREATE_INFO, nullptr, 0, VK_PRIMITIVE_TOPOLOGY_TRIANGLE_LIST, VK_FALSE};
        VkDynamicState dyn[2] = {VK_DYNAMIC_STATE_VIEWPORT, VK_DYNAMIC_STATE_SCISSOR};
        VkPipelineDynamicStateCreateInfo dyni{VK_STRUCTURE_TYPE_PIPELINE_DYNAMIC_STATE_CREATE_INFO, nullptr, 0, 2, dyn};
        VkPipelineViewportStateCreateInfo vps{VK_STRUCTURE_TYPE_PIPELINE_VIEWPORT_STATE_CREATE_INFO, nullptr, 0, 1, nullptr, 1, nullptr};
        VkPipelineRasterizationStateCreateInfo rs{VK_STRUCTURE_TYPE_PIPELINE_RASTERIZATION_STATE_CREATE_INFO, nullptr, 0, VK_FALSE, VK_FALSE, VK_POLYGON_MODE_FILL, VK_CULL_MODE_NONE, VK_FRONT_FACE_COUNTER_CLOCKWISE, VK_FALSE, 0, 0, 0, 1.0f};
        VkPipelineMultisampleStateCreateInfo ms{VK_STRUCTURE_TYPE_PIPELINE_MULTISAMPLE_STATE_CREATE_INFO, nullptr, 0, VK_SAMPLE_COUNT_1_BIT, VK_FALSE, 1.0f, nullptr, VK_FALSE, VK_FALSE};
        VkPipelineColorBlendAttachmentState cba{VK_TRUE, VK_BLEND_FACTOR_SRC_ALPHA, VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA, VK_BLEND_OP_ADD, VK_BLEND_FACTOR_ONE, VK_BLEND_FACTOR_ONE_MINUS_SRC_ALPHA, VK_BLEND_OP_ADD, 0xFu};
        VkPipelineColorBlendStateCreateInfo cb{VK_STRUCTURE_TYPE_PIPELINE_COLOR_BLEND_STATE_CREATE_INFO, nullptr, 0, VK_FALSE, VK_LOGIC_OP_COPY, 1, &cba, {0,0,0,0}};
        VkGraphicsPipelineCreateInfo gpci{VK_STRUCTURE_TYPE_GRAPHICS_PIPELINE_CREATE_INFO, nullptr, 0, 2, stages, &vi, &ia, nullptr, &vps, &rs, &ms, nullptr, &cb, &dyni, pl, rp, 0, VK_NULL_HANDLE, -1};
        VkResult r = vkCreateGraphicsPipelines(dev, VK_NULL_HANDLE, 1, &gpci, nullptr, &pipe);
        vkDestroyShaderModule(dev, vm, nullptr);
        vkDestroyShaderModule(dev, fm, nullptr);
        compile_us_out = usSince(t0);
        return r == VK_SUCCESS;
    };

    auto renderSize = [&](VkRenderPass rp, VkPipelineLayout pl, VkDescriptorSet ds, VkPipeline pipe,
                          uint32_t w, uint32_t h, eidolith::lumen::SurfaceTransform xf,
                          bool fx_on, const std::string& save_ppm,
                          int64_t& cpu_us, int64_t& gpu_us, size_t& quads_out, std::vector<uint8_t>& rgba_out) {
        // 1. CPU packet generation through EIDOLITH AION C11 API.
        const auto tc0 = Clock::now();
        eidolith_aion_lumen_configure_v1(eng, fx_on ? 2 : 0, fx_on ? 1 : 0, fx_on ? 1 : 0, fx_on ? 1 : 0, fx_on ? 1 : 0, fx_on ? 1 : 0);
        eidolith_aion_lumen_submit_light_v1(eng, 160.0f, 116.0f, 240.0f, 1.0f, 0.85f, 0.65f, 1.25f);
        // Adjacent chunk-edge seam pair (x=120..160 and x=160..200), equidistant from light.
        eidolith_aion_lumen_submit_sprite_v1(eng, 1, 1, 120.0f, 96.0f, 40.0f, 40.0f, 0.45f, 0.72f, 0.92f, 1.0f, 0u);
        eidolith_aion_lumen_submit_sprite_v1(eng, 1, 1, 160.0f, 96.0f, 40.0f, 40.0f, 0.45f, 0.72f, 0.92f, 1.0f, 0u);
        size_t need = 0;
        eidolith_aion_lumen_build_frame_v1(eng, static_cast<float>(w), static_cast<float>(h), 0.0f, 0.0f, 150.0f, nullptr, 0, &need);
        std::vector<EidolithAionQuadV1> quads(need);
        size_t written = 0;
        eidolith_aion_lumen_build_frame_v1(eng, static_cast<float>(w), static_cast<float>(h), 0.0f, 0.0f, 150.0f, quads.data(), quads.size(), &written);
        quads.resize(written);
        quads_out = written;
        cpu_us = usSince(tc0);

        // 2. Vulkan offscreen render + optional hardware GPU timestamp query.
        VkImage img = VK_NULL_HANDLE; VkDeviceMemory imem = VK_NULL_HANDLE; VkImageView iv = VK_NULL_HANDLE; VkFramebuffer fb = VK_NULL_HANDLE;
        VkImageCreateInfo tici{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO, nullptr, 0, VK_IMAGE_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {w, h, 1}, 1, 1, VK_SAMPLE_COUNT_1_BIT, VK_IMAGE_TILING_OPTIMAL, VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr, VK_IMAGE_LAYOUT_UNDEFINED};
        vkCreateImage(dev, &tici, nullptr, &img);
        VkMemoryRequirements mr{}; vkGetImageMemoryRequirements(dev, img, &mr);
        VkMemoryAllocateInfo mai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)};
        vkAllocateMemory(dev, &mai, nullptr, &imem);
        vkBindImageMemory(dev, img, imem, 0);
        VkImageViewCreateInfo ivci{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO, nullptr, 0, img, VK_IMAGE_VIEW_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {}, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        vkCreateImageView(dev, &ivci, nullptr, &iv);
        VkFramebufferCreateInfo fbci{VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO, nullptr, 0, rp, 1, &iv, w, h, 1};
        vkCreateFramebuffer(dev, &fbci, nullptr, &fb);

        VkDeviceSize ibBytes = (quads.size() > 0 ? quads.size() : 1) * sizeof(EidolithAionQuadV1);
        VkBuffer ib = VK_NULL_HANDLE; VkDeviceMemory ibMem = VK_NULL_HANDLE;
        VkBufferCreateInfo ibci{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, nullptr, 0, ibBytes, VK_BUFFER_USAGE_VERTEX_BUFFER_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr};
        vkCreateBuffer(dev, &ibci, nullptr, &ib);
        vkGetBufferMemoryRequirements(dev, ib, &mr);
        VkMemoryAllocateInfo ibmai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)};
        vkAllocateMemory(dev, &ibmai, nullptr, &ibMem);
        vkBindBufferMemory(dev, ib, ibMem, 0);
        void* ibp = nullptr; vkMapMemory(dev, ibMem, 0, ibBytes, 0, &ibp);
        if (!quads.empty()) std::memcpy(ibp, quads.data(), quads.size() * sizeof(EidolithAionQuadV1));
        vkUnmapMemory(dev, ibMem);

        VkDeviceSize rbBytes = static_cast<VkDeviceSize>(w) * h * 4;
        VkBuffer rb = VK_NULL_HANDLE; VkDeviceMemory rbMem = VK_NULL_HANDLE;
        VkBufferCreateInfo rbci{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, nullptr, 0, rbBytes, VK_BUFFER_USAGE_TRANSFER_DST_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr};
        vkCreateBuffer(dev, &rbci, nullptr, &rb);
        vkGetBufferMemoryRequirements(dev, rb, &mr);
        VkMemoryAllocateInfo rbmai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)};
        vkAllocateMemory(dev, &rbmai, nullptr, &rbMem);
        vkBindBufferMemory(dev, rb, rbMem, 0);

        VkCommandBuffer cmd = VK_NULL_HANDLE;
        VkCommandBufferAllocateInfo cbai{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, nullptr, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1};
        vkAllocateCommandBuffers(dev, &cbai, &cmd);
        VkCommandBufferBeginInfo cbi{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO, nullptr, VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT, nullptr};
        vkBeginCommandBuffer(cmd, &cbi);
        if (use_ts) {
            vkCmdResetQueryPool(cmd, qpool, 0, 2);
            vkCmdWriteTimestamp(cmd, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, qpool, 0);
        }
        VkClearValue cv{}; cv.color = {{0.04f, 0.05f, 0.09f, 1.0f}};
        VkRenderPassBeginInfo rpbi{VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO, nullptr, rp, fb, {{0, 0}, {w, h}}, 1, &cv};
        vkCmdBeginRenderPass(cmd, &rpbi, VK_SUBPASS_CONTENTS_INLINE);
        VkViewport vp{0, 0, static_cast<float>(w), static_cast<float>(h), 0, 1};
        VkRect2D sc{{0, 0}, {w, h}};
        vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pipe);
        vkCmdSetViewport(cmd, 0, 1, &vp);
        vkCmdSetScissor(cmd, 0, 1, &sc);
        vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pl, 0, 1, &ds, 0, nullptr);
        const auto pm = eidolith::lumen::preRotationFor(xf);
        PushConstants pc{static_cast<float>(w), static_cast<float>(h), 1.5f, fx_on ? 2.0f : 0.0f, pm.m00, pm.m01, pm.m10, pm.m11};
        vkCmdPushConstants(cmd, pl, VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof(pc), &pc);
        VkDeviceSize off = 0;
        vkCmdBindVertexBuffers(cmd, 0, 1, &ib, &off);
        if (!quads.empty()) vkCmdDraw(cmd, 6, static_cast<uint32_t>(quads.size()), 0, 0);
        vkCmdEndRenderPass(cmd);
        if (use_ts) vkCmdWriteTimestamp(cmd, VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT, qpool, 1);
        VkBufferImageCopy bic{0, 0, 0, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, {0, 0, 0}, {w, h, 1}};
        vkCmdCopyImageToBuffer(cmd, img, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, rb, 1, &bic);
        vkEndCommandBuffer(cmd);

        const auto tg0 = Clock::now();
        VkSubmitInfo si{VK_STRUCTURE_TYPE_SUBMIT_INFO, nullptr, 0, nullptr, nullptr, 1, &cmd, 0, nullptr};
        vkQueueSubmit(queue, 1, &si, VK_NULL_HANDLE);
        vkQueueWaitIdle(queue);
        gpu_us = usSince(tg0);
        if (use_ts) {
            uint64_t ts[2]{0, 0};
            if (vkGetQueryPoolResults(dev, qpool, 0, 2, sizeof(ts), ts, sizeof(uint64_t), VK_QUERY_RESULT_64_BIT | VK_QUERY_RESULT_WAIT_BIT) == VK_SUCCESS && ts[1] >= ts[0]) {
                gpu_us = static_cast<int64_t>(static_cast<double>(ts[1] - ts[0]) * static_cast<double>(props.limits.timestampPeriod) / 1000.0);
            }
        }
        rgba_out.resize(static_cast<size_t>(rbBytes));
        void* rbp = nullptr; vkMapMemory(dev, rbMem, 0, rbBytes, 0, &rbp);
        std::memcpy(rgba_out.data(), rbp, rgba_out.size());
        vkUnmapMemory(dev, rbMem);
        if (!save_ppm.empty()) writePpm(save_ppm, w, h, rgba_out.data());

        vkFreeCommandBuffers(dev, pool, 1, &cmd);
        vkDestroyBuffer(dev, rb, nullptr); vkFreeMemory(dev, rbMem, nullptr);
        vkDestroyBuffer(dev, ib, nullptr); vkFreeMemory(dev, ibMem, nullptr);
        vkDestroyFramebuffer(dev, fb, nullptr); vkDestroyImageView(dev, iv, nullptr);
        vkDestroyImage(dev, img, nullptr); vkFreeMemory(dev, imem, nullptr);
    };

    auto destroyPipeline = [&](VkRenderPass& rp, VkDescriptorSetLayout& dsl, VkDescriptorPool& dp,
                               VkPipelineLayout& pl, VkPipeline& pipe,
                               VkImage& img, VkDeviceMemory& mem, VkImageView& view, VkSampler& samp) {
        vkDeviceWaitIdle(dev);
        vkDestroyPipeline(dev, pipe, nullptr); pipe = VK_NULL_HANDLE;
        vkDestroyRenderPass(dev, rp, nullptr); rp = VK_NULL_HANDLE;
        vkDestroyPipelineLayout(dev, pl, nullptr); pl = VK_NULL_HANDLE;
        vkDestroyDescriptorPool(dev, dp, nullptr); dp = VK_NULL_HANDLE;
        vkDestroyDescriptorSetLayout(dev, dsl, nullptr); dsl = VK_NULL_HANDLE;
        vkDestroySampler(dev, samp, nullptr); samp = VK_NULL_HANDLE;
        vkDestroyImageView(dev, view, nullptr); view = VK_NULL_HANDLE;
        vkDestroyImage(dev, img, nullptr); img = VK_NULL_HANDLE;
        vkFreeMemory(dev, mem, nullptr); mem = VK_NULL_HANDLE;
    };

    VkRenderPass rp{}; VkDescriptorSetLayout dsl{}; VkDescriptorPool dp{}; VkDescriptorSet ds{};
    VkPipelineLayout pl{}; VkPipeline pipe{}; VkImage wi{}; VkDeviceMemory wm{}; VkImageView wv{}; VkSampler ws{};
    int64_t compile_us = 0;
    if (!buildPipeline(rp, dsl, dp, ds, pl, pipe, wi, wm, wv, ws, compile_us)) {
        std::fprintf(stderr, "FAIL: buildPipeline\n");
        return 5;
    }

    int64_t cpu_on = 0, gpu_on = 0, cpu_off = 0, gpu_off = 0;
    size_t q_on = 0, q_off = 0;
    std::vector<uint8_t> img_on, img_off, tmp;
    renderSize(rp, pl, ds, pipe, 320, 240, eidolith::lumen::SurfaceTransform::Identity, true, out_dir + "/aion_lumen_fx_on.ppm", cpu_on, gpu_on, q_on, img_on);
    renderSize(rp, pl, ds, pipe, 320, 240, eidolith::lumen::SurfaceTransform::Identity, false, out_dir + "/aion_lumen_fx_off.ppm", cpu_off, gpu_off, q_off, img_off);

    // Check effect toggle produced visible pixel delta.
    size_t diff_px = 0;
    for (size_t i = 0; i < img_on.size(); i += 4) {
        if (std::memcmp(&img_on[i], &img_off[i], 3) != 0) ++diff_px;
    }
    // Check adjacent chunk seam at x=159 vs x=160, y=110.
    const size_t sL = (110u * 320u + 159u) * 4u;
    const size_t sR = (110u * 320u + 160u) * 4u;
    const bool seam_ok = (std::abs(int(img_on[sL]) - int(img_on[sR])) <= 2) &&
                         (std::abs(int(img_on[sL + 1]) - int(img_on[sR + 1])) <= 2) &&
                         (std::abs(int(img_on[sL + 2]) - int(img_on[sR + 2])) <= 2);

    // Repeated resize + 4 orientations.
    int64_t c_t = 0, g_t = 0; size_t q_t = 0;
    renderSize(rp, pl, ds, pipe, 640, 360, eidolith::lumen::SurfaceTransform::Rotate90, true, "", c_t, g_t, q_t, tmp);
    renderSize(rp, pl, ds, pipe, 360, 640, eidolith::lumen::SurfaceTransform::Rotate180, true, "", c_t, g_t, q_t, tmp);
    renderSize(rp, pl, ds, pipe, 512, 512, eidolith::lumen::SurfaceTransform::Rotate270, true, "", c_t, g_t, q_t, tmp);

    // Simulated resource loss -> full destroy & recreate + fresh render parity!
    destroyPipeline(rp, dsl, dp, pl, pipe, wi, wm, wv, ws);
    int64_t recompile_us = 0;
    if (!buildPipeline(rp, dsl, dp, ds, pl, pipe, wi, wm, wv, ws, recompile_us)) {
        std::fprintf(stderr, "FAIL: rebuildPipeline after resource loss\n");
        return 6;
    }
    std::vector<uint8_t> img_recovered;
    renderSize(rp, pl, ds, pipe, 320, 240, eidolith::lumen::SurfaceTransform::Identity, true, out_dir + "/aion_lumen_recovered.ppm", c_t, g_t, q_t, img_recovered);
    const bool recovery_exact = (img_recovered == img_on);

    std::printf(
        "LUMEN_AION_VK_PROBE device=\"%s\" api=%u.%u.%u hw_timestamps=%d "
        "cpu_packet_gen_us=%lld shader_and_pipeline_compile_us=%lld vulkan_gpu_exec_us=%lld "
        "fx_on_quads=%zu fx_off_quads=%zu toggle_diff_px=%zu seam_ok=%d recovery_exact=%d recompile_us=%lld upload_bytes=16\n",
        props.deviceName,
        VK_VERSION_MAJOR(props.apiVersion), VK_VERSION_MINOR(props.apiVersion), VK_VERSION_PATCH(props.apiVersion),
        use_ts ? 1 : 0,
        static_cast<long long>(cpu_on),
        static_cast<long long>(compile_us),
        static_cast<long long>(gpu_on),
        q_on, q_off, diff_px, seam_ok ? 1 : 0, recovery_exact ? 1 : 0,
        static_cast<long long>(recompile_us));

    destroyPipeline(rp, dsl, dp, pl, pipe, wi, wm, wv, ws);
    if (use_ts) vkDestroyQueryPool(dev, qpool, nullptr);
    vkDestroyCommandPool(dev, pool, nullptr);
    vkDestroyDevice(dev, nullptr);
    vkDestroyInstance(inst, nullptr);
    eidolith_aion_destroy_v1(eng);
    closeVkLib(vkLib);

    return (diff_px > 1000 && seam_ok && recovery_exact) ? 0 : 7;
}

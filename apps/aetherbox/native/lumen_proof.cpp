// SPDX-License-Identifier: Apache-2.0
// App-local adaptation of native/aion-vk/lumen_aion_vk_probe.cpp at EIDOLITH v0.8.0.
// Runs the unchanged EIDOLITH shaders on actual AETHERB0X ABQ1 packets, offscreen only.

#define VK_NO_PROTOTYPES
#ifdef _WIN32
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <io.h>
#include <fcntl.h>
#else
#include <dlfcn.h>
#endif
#include <vulkan/vulkan_core.h>

#include <chrono>
#include <cmath>
#include <fstream>
#include <limits>
#include <memory>
#include <algorithm>
#if defined(__linux__)
#include "sound_sink.hpp"
#endif
#include <thread>
#include <stdexcept>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>

#include "eidolith_aion_v1.h"
#include "lumen_quad_frag_spv.hpp"
#include "lumen_quad_vert_spv.hpp"

#if defined(__linux__)
#include <poll.h>
#include <sys/socket.h>
#include <sys/wait.h>
#include <unistd.h>
#include <signal.h>
#include <cerrno>
#include <sstream>
#endif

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
static_assert(sizeof(EidolithAionQuadV1) == 68 && alignof(EidolithAionQuadV1) == 4);
static_assert(offsetof(EidolithAionQuadV1, x0) == 0 && offsetof(EidolithAionQuadV1, u0) == 16 &&
              offsetof(EidolithAionQuadV1, tr) == 32 && offsetof(EidolithAionQuadV1, br) == 48 &&
              offsetof(EidolithAionQuadV1, flags) == 64);

bool writePpm(const std::string& path, uint32_t w, uint32_t h, const uint8_t* rgba) {
    FILE* f = nullptr;
#ifdef _WIN32
    if (fopen_s(&f, path.c_str(), "wb") != 0) f = nullptr;
#else
    f = std::fopen(path.c_str(), "wb");
#endif
    if (!f) return false;
    bool good = std::fprintf(f, "P6\n%u %u\n255\n", w, h) > 0;
    for (uint32_t i = 0; i < w * h; ++i) {
        if (std::fwrite(rgba + i * 4, 1, 3, f) != 3) { good = false; break; }
    }
    return std::fclose(f) == 0 && good;
}

struct Atlas { uint32_t width{}, height{}; std::vector<uint8_t> rgba; };

struct Packet {
    uint32_t width{}, height{};
    std::vector<EidolithAionQuadV1> quads;
};

uint32_t le32(const uint8_t *p) {
    return uint32_t(p[0]) | (uint32_t(p[1]) << 8) | (uint32_t(p[2]) << 16) | (uint32_t(p[3]) << 24);
}

Packet readPacket(std::istream& in, bool studio = false) {
    constexpr uint32_t kMaxAxis = 2048;
    constexpr uint32_t kMaxQuads = 16384;
    static_assert(sizeof(float) == 4 && std::numeric_limits<float>::is_iec559);
    uint8_t header[16]{};
    if (!in.read(reinterpret_cast<char*>(header), sizeof(header)) ||
        std::memcmp(header, "ABQ1", 4) != 0) {
        throw std::runtime_error("invalid ABQ1 header");
    }
    Packet out;
    out.width = le32(header + 4);
    out.height = le32(header + 8);
    const uint32_t n = le32(header + 12);
    if (out.width == 0 || out.height == 0 || out.width > kMaxAxis || out.height > kMaxAxis ||
        n == 0 || n > kMaxQuads) {
        throw std::runtime_error("packet dimensions or count outside proof limits");
    }
    out.quads.reserve(n);
    for (uint32_t i = 0; i < n; ++i) {
        uint8_t raw[68]{};
        if (!in.read(reinterpret_cast<char*>(raw), sizeof(raw))) {
            throw std::runtime_error("truncated quad stream");
        }
        float x[16]{};
        for (size_t k = 0; k < 16; ++k) {
            const uint32_t bits = le32(raw + k * 4);
            std::memcpy(&x[k], &bits, sizeof(bits));
            if (!std::isfinite(x[k]) || (k >= 4 && (x[k] < 0 || x[k] > 1))) {
                throw std::runtime_error("quad contains invalid scalar");
            }
        }
        const uint32_t flags = le32(raw + 64);
        if (x[0] < -0.001f || x[1] < -0.001f || x[0] >= x[2] || x[1] >= x[3] ||
            x[2] > float(out.width) + 0.001f || x[3] > float(out.height) + 0.001f ||
            (flags != 0 && !(studio && flags == 2))) {
            throw std::runtime_error("quad outside viewport or uses unsupported flags");
        }
        out.quads.push_back({x[0],x[1],x[2],x[3],x[4],x[5],x[6],x[7],
                             x[8],x[9],x[10],x[11],x[12],x[13],x[14],x[15],flags});
    }
    if (in.peek() != std::char_traits<char>::eof()) throw std::runtime_error("trailing packet bytes");
    return out;
}

Packet readPacket(const char* path) {
    std::ifstream in(path, std::ios::binary);
    return readPacket(in);
}

#define VK_REQUIRE(call) do { \
    const VkResult aether_vk_checked = (call); \
    if (aether_vk_checked != VK_SUCCESS) throw std::runtime_error(#call " failed: " + std::to_string(aether_vk_checked)); \
} while (false)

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

#if defined(__linux__)
#include "lumen_live_linux.hpp"
#endif
} // namespace

int main(int argc, char** argv) try {
    Packet packet;
    Atlas atlas;
    const char* ppm_path = argc > 2 ? argv[2] : nullptr;
    std::vector<const char*> extensions;
    bool headless = false;
    unsigned filmFrames = 0;
    std::string filmRoot;
#if defined(__linux__)
    std::unique_ptr<LiveWorld> live;
    const bool headless_ecology = argc >= 2 && std::string(argv[1]) == "--headless-ecology-wsi";
    if (argc >= 3 && argc <= 5 && (std::string(argv[1]) == "--live" ||
                                   std::string(argv[1]) == "--headless-wsi" || headless_ecology)) {
        headless = std::string(argv[1]) == "--headless-wsi" || headless_ecology;
        live = std::make_unique<LiveWorld>(argv[2], argc >= 4 ? argv[3] : "4507", !headless,
                                          argc == 5 ? argv[4] : (headless_ecology ? "box" : "continents"));
        if (headless_ecology) {
            const auto receipt = live->replyLine("POPULATE 10000");
            if (receipt != "OK admitted=10000")
                throw std::runtime_error("Native population admission failed: " + receipt);
            std::printf("AETHERB0X_HEADLESS_ECOLOGY_ADMISSION %s\n", receipt.c_str());
        }
        atlas = live->atlas();
        extensions = headless ? std::vector<const char*>{VK_KHR_SURFACE_EXTENSION_NAME, VK_EXT_HEADLESS_SURFACE_EXTENSION_NAME}
                              : live->extensions();
    } else if ((argc == 4 || argc == 5) && (std::string(argv[1]) == "--studio-proof" ||
                                           std::string(argv[1]) == "--ecology-proof")) {
        const bool ecology=std::string(argv[1]) == "--ecology-proof";
        LiveWorld authority(argv[2], argc == 5 ? argv[4] : "4507", false, ecology ? "box" : "continents");
        if (ecology) {
            const auto begun=authority.replyLine("POPULATE 10000");
            if (begun!="OK admitted=10000" || authority.replyLine("STEP 16")!="OK") {
                throw std::runtime_error("Real seed did not qualify 10,000 actors and 16 ticks");
            }
            const auto roster=authority.replyLine("POPULATION");
            if (roster.rfind("OK alive=10000 ",0)!=0) throw std::runtime_error("Unexpected live population result");
            std::printf("AETHERB0X_LIVE_ECOLOGY_AUTHORITY %s\n",roster.c_str());
        }
        atlas = authority.atlas();
        packet = authority.frame(512, 512);
        ppm_path = argv[3];
        if (atlas.rgba.empty()) throw std::runtime_error("Studio proof requires an actual procedural atlas");
    } else
#endif
    if (argc == 4 && std::string(argv[1]) == "--film") {
        // Consume an Android-host test take. The atlas is two LE dimensions
        // followed by exactly width*height RGBA8 texels, shared by all frames.
        char* end = nullptr;
        const auto count = std::strtoul(argv[3], &end, 10);
        if (!end || *end || !count || count > 360) throw std::runtime_error("invalid film length");
        filmFrames = static_cast<unsigned>(count);
        filmRoot = std::string(argv[2]) + "/";
        std::ifstream in(filmRoot + "atlas.rgba", std::ios::binary);
        uint8_t header[8]{};
        if (!in.read(reinterpret_cast<char*>(header), 8)) throw std::runtime_error("missing atlas header");
        atlas.width = le32(header);
        atlas.height = le32(header + 4);
        if (!atlas.width || !atlas.height || atlas.width > 1024 || atlas.height > 1024)
            throw std::runtime_error("invalid film atlas size");
        atlas.rgba.resize(atlas.width * atlas.height * 4);
        if (!in.read(reinterpret_cast<char*>(atlas.rgba.data()), atlas.rgba.size()) ||
            in.peek() != std::char_traits<char>::eof()) throw std::runtime_error("invalid film texture");
#ifdef _WIN32
        if (_setmode(_fileno(stdout), _O_BINARY) == -1) throw std::runtime_error("cannot open binary stream");
#endif
    } else {
        if (argc != 3 && !(argc == 4 && std::string(argv[3]) == "--validate-only")) {
            std::fprintf(stderr, "usage: aetherbox-lumen-proof <frame.abq1> <output.ppm> [--validate-only]\n"
                                 "       aetherbox-lumen-proof --film <take-directory> <1..360> > frames.rgba\n"
                                 "       aetherbox-lumen-proof --live <aetherbox-executable> [seed] [preset] (Linux)\n"
                                 "       aetherbox-lumen-proof --headless-wsi <aetherbox-executable> [seed] [preset] (Linux)\n"
                                 "       aetherbox-lumen-proof --headless-ecology-wsi <aetherbox-executable> [seed] [preset] (Linux)\n"
                                 "       aetherbox-lumen-proof --studio-proof <aetherbox-executable> <output.ppm> [seed] (Linux)\n"
                                 "       aetherbox-lumen-proof --ecology-proof <aetherbox-executable> <output.ppm> [seed] (Linux)\n");
            return 2;
        }
        packet = readPacket(argv[1]);
        if (argc == 4) {
            std::printf("ABQ1 valid: %ux%u, %zu quads; Vulkan not attempted\n",
                        packet.width, packet.height, packet.quads.size());
            return 0;
        }
    }
    void* vkLib = openVkLib();
    if (!vkLib) {
        std::fprintf(stderr, "SKIP: Vulkan loader unavailable\n");
        return 77;
    }
    auto getInstProc = reinterpret_cast<PFN_vkGetInstanceProcAddr>(symVk(vkLib, "vkGetInstanceProcAddr"));
    if (!getInstProc) throw std::runtime_error("vkGetInstanceProcAddr unavailable");
    auto vkCreateInstance = reinterpret_cast<PFN_vkCreateInstance>(getInstProc(nullptr, "vkCreateInstance"));

    if (!vkCreateInstance) throw std::runtime_error("vkCreateInstance unavailable");
    auto supports = [](const auto& listed, const char* wanted) {
        return std::any_of(listed.begin(), listed.end(), [wanted](const auto& e) {
            return std::strcmp(e.extensionName, wanted) == 0;
        });
    };
    if (headless) {
        auto enumerate = reinterpret_cast<PFN_vkEnumerateInstanceExtensionProperties>(
            getInstProc(nullptr, "vkEnumerateInstanceExtensionProperties"));
        if (!enumerate) throw std::runtime_error("vkEnumerateInstanceExtensionProperties unavailable");
        uint32_t count{};
        VK_REQUIRE(enumerate(nullptr, &count, nullptr));
        std::vector<VkExtensionProperties> listed(count);
        VK_REQUIRE(enumerate(nullptr, &count, listed.data()));
        for (const char* ext : extensions) {
            if (!supports(listed, ext)) {
                std::fprintf(stderr, "SKIP: Vulkan instance lacks %s\n", ext);
                closeVkLib(vkLib);
                return 77;
            }
        }
    }
    VkApplicationInfo app{};
    app.sType = VK_STRUCTURE_TYPE_APPLICATION_INFO;
    app.pApplicationName = "AETHERB0X-LUMEN-OFFSCREEN-PROOF";
    app.apiVersion = VK_API_VERSION_1_1;
    VkInstanceCreateInfo ici{};
    ici.sType = VK_STRUCTURE_TYPE_INSTANCE_CREATE_INFO;
    ici.pApplicationInfo = &app;
    ici.enabledExtensionCount = static_cast<uint32_t>(extensions.size());
    ici.ppEnabledExtensionNames = extensions.data();
    VkInstance inst = VK_NULL_HANDLE;
    const auto createInstance = vkCreateInstance(&ici, nullptr, &inst);
    if (createInstance == VK_ERROR_INCOMPATIBLE_DRIVER) {
        std::fprintf(stderr, "SKIP: no compatible Vulkan 1.1 driver\n");
        closeVkLib(vkLib);
        return 77;
    }
    VK_REQUIRE(createInstance);

#define IPROC(n) auto n = reinterpret_cast<PFN_##n>(getInstProc(inst, #n))
    IPROC(vkEnumeratePhysicalDevices);
    IPROC(vkGetPhysicalDeviceProperties);
    IPROC(vkGetPhysicalDeviceMemoryProperties);
    IPROC(vkGetPhysicalDeviceQueueFamilyProperties);
    IPROC(vkCreateDevice);
    IPROC(vkGetDeviceProcAddr);
    IPROC(vkDestroyInstance);
    IPROC(vkGetPhysicalDeviceSurfaceSupportKHR);
    IPROC(vkGetPhysicalDeviceSurfaceCapabilitiesKHR);
    IPROC(vkGetPhysicalDeviceSurfaceFormatsKHR);
    IPROC(vkGetPhysicalDeviceFormatProperties);
    IPROC(vkDestroySurfaceKHR);
#if defined(__linux__)
    IPROC(vkCreateHeadlessSurfaceEXT);
#endif
    IPROC(vkEnumerateDeviceExtensionProperties);
    VkSurfaceKHR live_surface{};
#if defined(__linux__)
    if (headless) {
        if (!vkCreateHeadlessSurfaceEXT) throw std::runtime_error("Advertised headless surface entry point missing");
        const VkHeadlessSurfaceCreateInfoEXT ci{VK_STRUCTURE_TYPE_HEADLESS_SURFACE_CREATE_INFO_EXT, nullptr, 0};
        VK_REQUIRE(vkCreateHeadlessSurfaceEXT(inst, &ci, nullptr, &live_surface));
    } else if (live) live_surface = live->surface(inst);
#endif

    uint32_t dcount = 0;
    VK_REQUIRE(vkEnumeratePhysicalDevices(inst, &dcount, nullptr));
    if (dcount == 0) {
        std::fprintf(stderr, "SKIP: no Vulkan physical device\n");
        if (live_surface) vkDestroySurfaceKHR(inst, live_surface, nullptr);
        vkDestroyInstance(inst, nullptr);
        closeVkLib(vkLib);
        return 77;
    }
    std::vector<VkPhysicalDevice> devs(dcount);
    VK_REQUIRE(vkEnumeratePhysicalDevices(inst, &dcount, devs.data()));
    VkPhysicalDevice phys{};
    uint32_t qf = UINT32_MAX;
    for (auto candidate : devs) {
        if (headless) {
            uint32_t count{};
            VK_REQUIRE(vkEnumerateDeviceExtensionProperties(candidate, nullptr, &count, nullptr));
            std::vector<VkExtensionProperties> listed(count);
            VK_REQUIRE(vkEnumerateDeviceExtensionProperties(candidate, nullptr, &count, listed.data()));
            if (!supports(listed, VK_KHR_SWAPCHAIN_EXTENSION_NAME)) continue;
        }
        uint32_t qfc = 0;
        vkGetPhysicalDeviceQueueFamilyProperties(candidate, &qfc, nullptr);
        std::vector<VkQueueFamilyProperties> qfs(qfc);
        vkGetPhysicalDeviceQueueFamilyProperties(candidate, &qfc, qfs.data());
        for (uint32_t i = 0; i < qfc; ++i) {
            if (!(qfs[i].queueFlags & VK_QUEUE_GRAPHICS_BIT)) continue;
            VkBool32 present = VK_TRUE;
            if (live_surface) VK_REQUIRE(vkGetPhysicalDeviceSurfaceSupportKHR(candidate, i, live_surface, &present));
            if (present) { phys = candidate; qf = i; break; }
        }
        if (phys) break;
    }
    if (headless && qf == UINT32_MAX) {
        std::fprintf(stderr, "SKIP: No graphics+present queue with VK_KHR_swapchain\n");
        vkDestroySurfaceKHR(inst, live_surface, nullptr);
        vkDestroyInstance(inst, nullptr);
        closeVkLib(vkLib);
        return 77;
    }
    if (qf == UINT32_MAX) {
        std::fprintf(stderr, "FAIL: no graphics queue\n");
        return 2;
    }

    VkPhysicalDeviceProperties props{};
    vkGetPhysicalDeviceProperties(phys, &props);
    VkPhysicalDeviceMemoryProperties memProps{};
    vkGetPhysicalDeviceMemoryProperties(phys, &memProps);
    if (headless) {
        VkSurfaceCapabilitiesKHR caps{};
        VK_REQUIRE(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(phys, live_surface, &caps));
        VkFormatProperties rgba{};
        vkGetPhysicalDeviceFormatProperties(phys, VK_FORMAT_R8G8B8A8_UNORM, &rgba);
        if (!(caps.supportedUsageFlags & VK_IMAGE_USAGE_TRANSFER_DST_BIT) ||
            !(rgba.optimalTilingFeatures & VK_FORMAT_FEATURE_BLIT_SRC_BIT)) {
            std::fprintf(stderr, "SKIP: Headless WSI transfer-dst or RGBA8 blit-src unsupported\n");
            vkDestroySurfaceKHR(inst, live_surface, nullptr);
            vkDestroyInstance(inst, nullptr);
            closeVkLib(vkLib);
            return 77;
        }
    }
    const float prio = 1.0f;
    VkDeviceQueueCreateInfo dqci{VK_STRUCTURE_TYPE_DEVICE_QUEUE_CREATE_INFO, nullptr, 0, qf, 1, &prio};
    VkDeviceCreateInfo dci{VK_STRUCTURE_TYPE_DEVICE_CREATE_INFO, nullptr, 0, 1, &dqci, 0, nullptr, 0, nullptr, nullptr};
    const char* swapchain_extension = VK_KHR_SWAPCHAIN_EXTENSION_NAME;
    if (live_surface) { dci.enabledExtensionCount = 1; dci.ppEnabledExtensionNames = &swapchain_extension; }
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
    DPROC(vkCmdBlitImage);
    DPROC(vkCreateSwapchainKHR); DPROC(vkDestroySwapchainKHR); DPROC(vkGetSwapchainImagesKHR);
    DPROC(vkAcquireNextImageKHR); DPROC(vkQueuePresentKHR);
    DPROC(vkCreateSemaphore); DPROC(vkDestroySemaphore);
    DPROC(vkCreateFence); DPROC(vkWaitForFences); DPROC(vkDestroyFence);
    DPROC(vkQueueSubmit); DPROC(vkQueueWaitIdle); DPROC(vkDeviceWaitIdle); DPROC(vkDestroyDevice);

    auto findMem = [&](uint32_t bits, VkMemoryPropertyFlags req) -> uint32_t {
        for (uint32_t i = 0; i < memProps.memoryTypeCount; ++i) {
            if ((bits & (1u << i)) && (memProps.memoryTypes[i].propertyFlags & req) == req) return i;
        }
        throw std::runtime_error("required Vulkan memory type unavailable");
    };

    VkQueue queue = VK_NULL_HANDLE;
    vkGetDeviceQueue(dev, qf, 0, &queue);
    VkCommandPoolCreateInfo cpci{VK_STRUCTURE_TYPE_COMMAND_POOL_CREATE_INFO, nullptr, VK_COMMAND_POOL_CREATE_RESET_COMMAND_BUFFER_BIT, qf};
    VkCommandPool pool = VK_NULL_HANDLE;
    VK_REQUIRE(vkCreateCommandPool(dev, &cpci, nullptr, &pool));

    // Separate timing: shader & pipeline compilation.
    auto buildPipeline = [&](VkRenderPass& rp, VkDescriptorSetLayout& dsl, VkDescriptorPool& dp,
                             VkDescriptorSet& ds, VkPipelineLayout& pl, VkPipeline& pipe,
                             VkImage& whiteImg, VkDeviceMemory& whiteMem, VkImageView& whiteView,
                             VkSampler& whiteSampler, int64_t& compile_us_out) {
        const auto t0 = Clock::now();
        // Bind the real application-generated atlas, or a dummy target for the solid-only proof.
        const uint8_t dummy_rgba[16] = {
            255,255,255,255, 220,235,255,255,
            235,220,255,255, 255,255,255,255
        };
        const auto* rgba = atlas.rgba.empty() ? dummy_rgba : atlas.rgba.data();
        const VkDeviceSize bytes = atlas.rgba.empty() ? sizeof(dummy_rgba) : atlas.rgba.size();
        const uint32_t tw = atlas.rgba.empty() ? 2u : atlas.width;
        const uint32_t th = atlas.rgba.empty() ? 2u : atlas.height;
        VkBuffer sb = VK_NULL_HANDLE; VkDeviceMemory sm = VK_NULL_HANDLE;
        VkBufferCreateInfo bci{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, nullptr, 0, bytes, VK_BUFFER_USAGE_TRANSFER_SRC_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr};
        VK_REQUIRE(vkCreateBuffer(dev, &bci, nullptr, &sb));
        VkMemoryRequirements mr{}; vkGetBufferMemoryRequirements(dev, sb, &mr);
        VkMemoryAllocateInfo mai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)};
        VK_REQUIRE(vkAllocateMemory(dev, &mai, nullptr, &sm));
        VK_REQUIRE(vkBindBufferMemory(dev, sb, sm, 0));
        void* p = nullptr; VK_REQUIRE(vkMapMemory(dev, sm, 0, bytes, 0, &p)); std::memcpy(p, rgba, static_cast<size_t>(bytes)); vkUnmapMemory(dev, sm);

        VkImageCreateInfo ici2{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO, nullptr, 0, VK_IMAGE_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {tw, th, 1}, 1, 1, VK_SAMPLE_COUNT_1_BIT, VK_IMAGE_TILING_OPTIMAL, VK_IMAGE_USAGE_TRANSFER_DST_BIT | VK_IMAGE_USAGE_SAMPLED_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr, VK_IMAGE_LAYOUT_UNDEFINED};
        VK_REQUIRE(vkCreateImage(dev, &ici2, nullptr, &whiteImg));
        vkGetImageMemoryRequirements(dev, whiteImg, &mr);
        VkMemoryAllocateInfo imai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)};
        VK_REQUIRE(vkAllocateMemory(dev, &imai, nullptr, &whiteMem));
        VK_REQUIRE(vkBindImageMemory(dev, whiteImg, whiteMem, 0));
        VkCommandBuffer cmd = VK_NULL_HANDLE;
        VkCommandBufferAllocateInfo cbai{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, nullptr, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1};
        VK_REQUIRE(vkAllocateCommandBuffers(dev, &cbai, &cmd));
        VkCommandBufferBeginInfo cbi{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO, nullptr, VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT, nullptr};
        VK_REQUIRE(vkBeginCommandBuffer(cmd, &cbi));
        VkImageMemoryBarrier b1{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, nullptr, 0, VK_ACCESS_TRANSFER_WRITE_BIT, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, whiteImg, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT, 0, 0, nullptr, 0, nullptr, 1, &b1);
        VkBufferImageCopy bic{0, 0, 0, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, {0, 0, 0}, {tw, th, 1}};
        vkCmdCopyBufferToImage(cmd, sb, whiteImg, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, 1, &bic);
        VkImageMemoryBarrier b2{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, nullptr, VK_ACCESS_TRANSFER_WRITE_BIT, VK_ACCESS_SHADER_READ_BIT, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL, VK_QUEUE_FAMILY_IGNORED, VK_QUEUE_FAMILY_IGNORED, whiteImg, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_TRANSFER_BIT, VK_PIPELINE_STAGE_FRAGMENT_SHADER_BIT, 0, 0, nullptr, 0, nullptr, 1, &b2);
        VK_REQUIRE(vkEndCommandBuffer(cmd));
        VkSubmitInfo si{VK_STRUCTURE_TYPE_SUBMIT_INFO, nullptr, 0, nullptr, nullptr, 1, &cmd, 0, nullptr};
        VK_REQUIRE(vkQueueSubmit(queue, 1, &si, VK_NULL_HANDLE));
        VK_REQUIRE(vkQueueWaitIdle(queue));
        vkFreeCommandBuffers(dev, pool, 1, &cmd);
        vkDestroyBuffer(dev, sb, nullptr);
        vkFreeMemory(dev, sm, nullptr);

        VkImageViewCreateInfo ivci{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO, nullptr, 0, whiteImg, VK_IMAGE_VIEW_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {}, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        VK_REQUIRE(vkCreateImageView(dev, &ivci, nullptr, &whiteView));
        VkSamplerCreateInfo sci{VK_STRUCTURE_TYPE_SAMPLER_CREATE_INFO, nullptr, 0, VK_FILTER_NEAREST, VK_FILTER_NEAREST, VK_SAMPLER_MIPMAP_MODE_NEAREST, VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, VK_SAMPLER_ADDRESS_MODE_CLAMP_TO_EDGE, 0, VK_FALSE, 1, VK_FALSE, VK_COMPARE_OP_ALWAYS, 0, 0, VK_BORDER_COLOR_FLOAT_TRANSPARENT_BLACK, VK_FALSE};
        VK_REQUIRE(vkCreateSampler(dev, &sci, nullptr, &whiteSampler));

        VkDescriptorSetLayoutBinding bindings[4]{};
        for (uint32_t i = 0; i < 4; ++i) bindings[i] = {i, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 1, VK_SHADER_STAGE_FRAGMENT_BIT, nullptr};
        VkDescriptorSetLayoutCreateInfo dslci{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_LAYOUT_CREATE_INFO, nullptr, 0, 4, bindings};
        VK_REQUIRE(vkCreateDescriptorSetLayout(dev, &dslci, nullptr, &dsl));
        VkDescriptorPoolSize dps{VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, 4};
        VkDescriptorPoolCreateInfo dpci{VK_STRUCTURE_TYPE_DESCRIPTOR_POOL_CREATE_INFO, nullptr, 0, 1, 1, &dps};
        VK_REQUIRE(vkCreateDescriptorPool(dev, &dpci, nullptr, &dp));
        VkDescriptorSetAllocateInfo dsai{VK_STRUCTURE_TYPE_DESCRIPTOR_SET_ALLOCATE_INFO, nullptr, dp, 1, &dsl};
        VK_REQUIRE(vkAllocateDescriptorSets(dev, &dsai, &ds));
        VkDescriptorImageInfo dii[4]{};
        VkWriteDescriptorSet wds[4]{};
        for (uint32_t i = 0; i < 4; ++i) {
            dii[i] = {whiteSampler, whiteView, VK_IMAGE_LAYOUT_SHADER_READ_ONLY_OPTIMAL};
            wds[i] = {VK_STRUCTURE_TYPE_WRITE_DESCRIPTOR_SET, nullptr, ds, i, 0, 1, VK_DESCRIPTOR_TYPE_COMBINED_IMAGE_SAMPLER, &dii[i], nullptr, nullptr};
        }
        vkUpdateDescriptorSets(dev, 4, wds, 0, nullptr);

        VkPushConstantRange pcr{VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof(PushConstants)};
        VkPipelineLayoutCreateInfo plci{VK_STRUCTURE_TYPE_PIPELINE_LAYOUT_CREATE_INFO, nullptr, 0, 1, &dsl, 1, &pcr};
        VK_REQUIRE(vkCreatePipelineLayout(dev, &plci, nullptr, &pl));

        VkAttachmentDescription att{0, VK_FORMAT_R8G8B8A8_UNORM, VK_SAMPLE_COUNT_1_BIT, VK_ATTACHMENT_LOAD_OP_CLEAR, VK_ATTACHMENT_STORE_OP_STORE, VK_ATTACHMENT_LOAD_OP_DONT_CARE, VK_ATTACHMENT_STORE_OP_DONT_CARE, VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL};
        VkAttachmentReference ar{0, VK_IMAGE_LAYOUT_COLOR_ATTACHMENT_OPTIMAL};
        VkSubpassDescription sp{0, VK_PIPELINE_BIND_POINT_GRAPHICS, 0, nullptr, 1, &ar, nullptr, nullptr, 0, nullptr};
        VkSubpassDependency readback{0, VK_SUBPASS_EXTERNAL, VK_PIPELINE_STAGE_COLOR_ATTACHMENT_OUTPUT_BIT,
            VK_PIPELINE_STAGE_TRANSFER_BIT, VK_ACCESS_COLOR_ATTACHMENT_WRITE_BIT, VK_ACCESS_TRANSFER_READ_BIT, 0};
        VkRenderPassCreateInfo rpci{VK_STRUCTURE_TYPE_RENDER_PASS_CREATE_INFO, nullptr, 0, 1, &att, 1, &sp, 1, &readback};
        VK_REQUIRE(vkCreateRenderPass(dev, &rpci, nullptr, &rp));

        VkShaderModule vm = VK_NULL_HANDLE, fm = VK_NULL_HANDLE;
        VkShaderModuleCreateInfo vsm{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO, nullptr, 0, eidolith::lumen::kLumenQuadVertSpvSizeBytes, eidolith::lumen::kLumenQuadVertSpv};
        VkShaderModuleCreateInfo fsm{VK_STRUCTURE_TYPE_SHADER_MODULE_CREATE_INFO, nullptr, 0, eidolith::lumen::kLumenQuadFragSpvSizeBytes, eidolith::lumen::kLumenQuadFragSpv};
        VK_REQUIRE(vkCreateShaderModule(dev, &vsm, nullptr, &vm));
        VK_REQUIRE(vkCreateShaderModule(dev, &fsm, nullptr, &fm));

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
                          std::vector<uint8_t>& rgba_out, VkImage target, VkSemaphore available, VkSemaphore rendered) {
        const auto w = packet.width;
        const auto h = packet.height;
        const auto& quads = packet.quads;
        // 2. Vulkan offscreen render + optional hardware GPU timestamp query.
        VkImage img = VK_NULL_HANDLE; VkDeviceMemory imem = VK_NULL_HANDLE; VkImageView iv = VK_NULL_HANDLE; VkFramebuffer fb = VK_NULL_HANDLE;
        VkImageCreateInfo tici{VK_STRUCTURE_TYPE_IMAGE_CREATE_INFO, nullptr, 0, VK_IMAGE_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {w, h, 1}, 1, 1, VK_SAMPLE_COUNT_1_BIT, VK_IMAGE_TILING_OPTIMAL, VK_IMAGE_USAGE_COLOR_ATTACHMENT_BIT | VK_IMAGE_USAGE_TRANSFER_SRC_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr, VK_IMAGE_LAYOUT_UNDEFINED};
        VK_REQUIRE(vkCreateImage(dev, &tici, nullptr, &img));
        VkMemoryRequirements mr{}; vkGetImageMemoryRequirements(dev, img, &mr);
        VkMemoryAllocateInfo mai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_DEVICE_LOCAL_BIT)};
        VK_REQUIRE(vkAllocateMemory(dev, &mai, nullptr, &imem));
        VK_REQUIRE(vkBindImageMemory(dev, img, imem, 0));
        VkImageViewCreateInfo ivci{VK_STRUCTURE_TYPE_IMAGE_VIEW_CREATE_INFO, nullptr, 0, img, VK_IMAGE_VIEW_TYPE_2D, VK_FORMAT_R8G8B8A8_UNORM, {}, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 1, 0, 1}};
        VK_REQUIRE(vkCreateImageView(dev, &ivci, nullptr, &iv));
        VkFramebufferCreateInfo fbci{VK_STRUCTURE_TYPE_FRAMEBUFFER_CREATE_INFO, nullptr, 0, rp, 1, &iv, w, h, 1};
        VK_REQUIRE(vkCreateFramebuffer(dev, &fbci, nullptr, &fb));

        VkDeviceSize ibBytes = (quads.size() > 0 ? quads.size() : 1) * sizeof(EidolithAionQuadV1);
        VkBuffer ib = VK_NULL_HANDLE; VkDeviceMemory ibMem = VK_NULL_HANDLE;
        VkBufferCreateInfo ibci{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, nullptr, 0, ibBytes, VK_BUFFER_USAGE_VERTEX_BUFFER_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr};
        VK_REQUIRE(vkCreateBuffer(dev, &ibci, nullptr, &ib));
        vkGetBufferMemoryRequirements(dev, ib, &mr);
        VkMemoryAllocateInfo ibmai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)};
        VK_REQUIRE(vkAllocateMemory(dev, &ibmai, nullptr, &ibMem));
        VK_REQUIRE(vkBindBufferMemory(dev, ib, ibMem, 0));
        void* ibp = nullptr; VK_REQUIRE(vkMapMemory(dev, ibMem, 0, ibBytes, 0, &ibp));
        if (!quads.empty()) std::memcpy(ibp, quads.data(), quads.size() * sizeof(EidolithAionQuadV1));
        vkUnmapMemory(dev, ibMem);

        VkDeviceSize rbBytes = static_cast<VkDeviceSize>(w) * h * 4;
        VkBuffer rb = VK_NULL_HANDLE; VkDeviceMemory rbMem = VK_NULL_HANDLE;
        VkBufferCreateInfo rbci{VK_STRUCTURE_TYPE_BUFFER_CREATE_INFO, nullptr, 0, rbBytes, VK_BUFFER_USAGE_TRANSFER_DST_BIT, VK_SHARING_MODE_EXCLUSIVE, 0, nullptr};
        if (!target || headless) {
        VK_REQUIRE(vkCreateBuffer(dev, &rbci, nullptr, &rb));
        vkGetBufferMemoryRequirements(dev, rb, &mr);
        VkMemoryAllocateInfo rbmai{VK_STRUCTURE_TYPE_MEMORY_ALLOCATE_INFO, nullptr, mr.size, findMem(mr.memoryTypeBits, VK_MEMORY_PROPERTY_HOST_VISIBLE_BIT | VK_MEMORY_PROPERTY_HOST_COHERENT_BIT)};
        VK_REQUIRE(vkAllocateMemory(dev, &rbmai, nullptr, &rbMem));
        VK_REQUIRE(vkBindBufferMemory(dev, rb, rbMem, 0));
        }

        VkCommandBuffer cmd = VK_NULL_HANDLE;
        VkCommandBufferAllocateInfo cbai{VK_STRUCTURE_TYPE_COMMAND_BUFFER_ALLOCATE_INFO, nullptr, pool, VK_COMMAND_BUFFER_LEVEL_PRIMARY, 1};
        VK_REQUIRE(vkAllocateCommandBuffers(dev, &cbai, &cmd));
        VkCommandBufferBeginInfo cbi{VK_STRUCTURE_TYPE_COMMAND_BUFFER_BEGIN_INFO, nullptr, VK_COMMAND_BUFFER_USAGE_ONE_TIME_SUBMIT_BIT, nullptr};
        VK_REQUIRE(vkBeginCommandBuffer(cmd, &cbi));
        VkClearValue cv{}; cv.color = {{0.04f, 0.05f, 0.09f, 1.0f}};
        VkRenderPassBeginInfo rpbi{VK_STRUCTURE_TYPE_RENDER_PASS_BEGIN_INFO, nullptr, rp, fb, {{0, 0}, {w, h}}, 1, &cv};
        vkCmdBeginRenderPass(cmd, &rpbi, VK_SUBPASS_CONTENTS_INLINE);
        VkViewport vp{0, 0, static_cast<float>(w), static_cast<float>(h), 0, 1};
        VkRect2D sc{{0, 0}, {w, h}};
        vkCmdBindPipeline(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pipe);
        vkCmdSetViewport(cmd, 0, 1, &vp);
        vkCmdSetScissor(cmd, 0, 1, &sc);
        vkCmdBindDescriptorSets(cmd, VK_PIPELINE_BIND_POINT_GRAPHICS, pl, 0, 1, &ds, 0, nullptr);
        PushConstants pc{static_cast<float>(w), static_cast<float>(h), 0, 0, 1, 0, 0, 1};
        vkCmdPushConstants(cmd, pl, VK_SHADER_STAGE_VERTEX_BIT, 0, sizeof(pc), &pc);
        VkDeviceSize off = 0;
        vkCmdBindVertexBuffers(cmd, 0, 1, &ib, &off);
        if (!quads.empty()) vkCmdDraw(cmd, 6, static_cast<uint32_t>(quads.size()), 0, 0);
        vkCmdEndRenderPass(cmd);
        if (target) {
            VkImageMemoryBarrier dst{VK_STRUCTURE_TYPE_IMAGE_MEMORY_BARRIER, nullptr, 0, VK_ACCESS_TRANSFER_WRITE_BIT,
                VK_IMAGE_LAYOUT_UNDEFINED, VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL, VK_QUEUE_FAMILY_IGNORED,
                VK_QUEUE_FAMILY_IGNORED, target, {VK_IMAGE_ASPECT_COLOR_BIT,0,1,0,1}};
            vkCmdPipelineBarrier(cmd, VK_PIPELINE_STAGE_TOP_OF_PIPE_BIT, VK_PIPELINE_STAGE_TRANSFER_BIT,
                0,0,nullptr,0,nullptr,1,&dst);
            VkImageBlit rect{{VK_IMAGE_ASPECT_COLOR_BIT,0,0,1}, {{0,0,0},{int32_t(w),int32_t(h),1}},
                {VK_IMAGE_ASPECT_COLOR_BIT,0,0,1}, {{0,0,0},{int32_t(w),int32_t(h),1}}};
            vkCmdBlitImage(cmd,img,VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL,target,VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL,
                1,&rect,VK_FILTER_NEAREST);
            dst.srcAccessMask = VK_ACCESS_TRANSFER_WRITE_BIT;
            dst.dstAccessMask = 0;
            dst.oldLayout = VK_IMAGE_LAYOUT_TRANSFER_DST_OPTIMAL;
            dst.newLayout = VK_IMAGE_LAYOUT_PRESENT_SRC_KHR;
            vkCmdPipelineBarrier(cmd,VK_PIPELINE_STAGE_TRANSFER_BIT,VK_PIPELINE_STAGE_BOTTOM_OF_PIPE_BIT,
                0,0,nullptr,0,nullptr,1,&dst);
        }
        if (!target || headless) {
            VkBufferImageCopy bic{0, 0, 0, {VK_IMAGE_ASPECT_COLOR_BIT, 0, 0, 1}, {0, 0, 0}, {w, h, 1}};
            vkCmdCopyImageToBuffer(cmd, img, VK_IMAGE_LAYOUT_TRANSFER_SRC_OPTIMAL, rb, 1, &bic);
        }
        VK_REQUIRE(vkEndCommandBuffer(cmd));
        const VkPipelineStageFlags waitStage = VK_PIPELINE_STAGE_TRANSFER_BIT;
        VkSubmitInfo si{VK_STRUCTURE_TYPE_SUBMIT_INFO, nullptr, target ? 1u : 0u, target ? &available : nullptr,
            target ? &waitStage : nullptr, 1, &cmd, target ? 1u : 0u, target ? &rendered : nullptr};
        if (headless) {
            VkFence fence{};
            const VkFenceCreateInfo fc{VK_STRUCTURE_TYPE_FENCE_CREATE_INFO, nullptr, 0};
            VK_REQUIRE(vkCreateFence(dev, &fc, nullptr, &fence));
            VK_REQUIRE(vkQueueSubmit(queue, 1, &si, fence));
            VK_REQUIRE(vkWaitForFences(dev, 1, &fence, VK_TRUE, 5'000'000'000ull));
            vkDestroyFence(dev, fence, nullptr);
        } else {
            VK_REQUIRE(vkQueueSubmit(queue, 1, &si, VK_NULL_HANDLE));
            VK_REQUIRE(vkQueueWaitIdle(queue));
        }
        if (!target || headless) {
            rgba_out.resize(static_cast<size_t>(rbBytes));
            void* rbp = nullptr;
            VK_REQUIRE(vkMapMemory(dev, rbMem, 0, rbBytes, 0, &rbp));
            std::memcpy(rgba_out.data(), rbp, rgba_out.size());
            vkUnmapMemory(dev, rbMem);
        }

        vkFreeCommandBuffers(dev, pool, 1, &cmd);
        if (rb) vkDestroyBuffer(dev, rb, nullptr);
        if (rbMem) vkFreeMemory(dev, rbMem, nullptr);
        vkDestroyBuffer(dev, ib, nullptr); vkFreeMemory(dev, ibMem, nullptr);
        vkDestroyFramebuffer(dev, fb, nullptr); vkDestroyImageView(dev, iv, nullptr);
        vkDestroyImage(dev, img, nullptr); vkFreeMemory(dev, imem, nullptr);
    };

    auto destroyPipeline = [&](VkRenderPass& rp, VkDescriptorSetLayout& dsl, VkDescriptorPool& dp,
                               VkPipelineLayout& pl, VkPipeline& pipe,
                               VkImage& img, VkDeviceMemory& mem, VkImageView& view, VkSampler& samp) {
        VK_REQUIRE(vkDeviceWaitIdle(dev));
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

#if defined(__linux__)
    if (live) {
        VkSwapchainKHR swapchain{};
        VkExtent2D extent{};
        std::vector<VkImage> images;
        // Presentation-complete semaphores are image-owned, not CPU-frame-owned.
        // Reacquiring an image proves its previous presentation wait consumed it.
        std::vector<VkSemaphore> image_rendered;
        auto destroyImageSemaphores = [&] {
            for (auto sem : image_rendered) if (sem) vkDestroySemaphore(dev,sem,nullptr);
            image_rendered.clear();
        };
        const VkSemaphoreCreateInfo sem{VK_STRUCTURE_TYPE_SEMAPHORE_CREATE_INFO,nullptr,0};
        uint64_t accepted = 0;
        bool dirty = true;
        VkExtent2D last_drawable{};
        VkExtent2D first_extent{};
        unsigned generation = 0;
        unsigned changes = 0;
        unsigned same_extent_changes = 0;
        uint64_t last_hash = 0;
        unsigned attempts = 0;
        uint64_t ecology_advanced_sum = 0;
        unsigned ecology_accepted_ticks = 0;
        while (true) {
            if (headless && ++attempts > 32)
                throw std::runtime_error("Headless WSI exhausted bounded attempts");
            if (headless && accepted >= 8) break;
            const auto drawable = headless
                ? (accepted < 4 ? VkExtent2D{512, 384} : VkExtent2D{384, 512})
                : live->drawable();
            const bool stable_extent = swapchain && drawable.width == last_drawable.width &&
                drawable.height == last_drawable.height;
            if (!headless && !live->pollInput(stable_extent ? extent.width : 0, stable_extent ? extent.height : 0, dirty)) break;
            if (!drawable.width || !drawable.height) {
                std::this_thread::sleep_for(std::chrono::milliseconds(16));
                continue;
            }
            if (!swapchain || drawable.width != last_drawable.width || drawable.height != last_drawable.height) {
                VK_REQUIRE(vkQueueWaitIdle(queue));
                VkSurfaceCapabilitiesKHR caps{};
                VK_REQUIRE(vkGetPhysicalDeviceSurfaceCapabilitiesKHR(phys, live_surface, &caps));
                if (!(caps.supportedUsageFlags & VK_IMAGE_USAGE_TRANSFER_DST_BIT)) {
                    throw std::runtime_error("WSI surface does not support Vulkan transfer destination");
                }
                extent = caps.currentExtent;
                if (extent.width == UINT32_MAX) extent = {
                    std::clamp(drawable.width,caps.minImageExtent.width,caps.maxImageExtent.width),
                    std::clamp(drawable.height,caps.minImageExtent.height,caps.maxImageExtent.height)};
                if (!extent.width || !extent.height) {
                    std::this_thread::sleep_for(std::chrono::milliseconds(16));
                    continue;
                }
                if (extent.width > 2048 || extent.height > 2048) {
                    throw std::runtime_error("Live view exceeds ABQ1 proof limits (2048 px per axis); resize the window");
                }
                uint32_t n=0;
                VK_REQUIRE(vkGetPhysicalDeviceSurfaceFormatsKHR(phys, live_surface, &n, nullptr));
                std::vector<VkSurfaceFormatKHR> formats(n);
                VK_REQUIRE(vkGetPhysicalDeviceSurfaceFormatsKHR(phys,live_surface,&n,formats.data()));
                VkSurfaceFormatKHR format{};
                for (auto candidate : formats) {
                    if (candidate.format == VK_FORMAT_UNDEFINED) candidate.format = VK_FORMAT_B8G8R8A8_UNORM;
                    if (candidate.format != VK_FORMAT_B8G8R8A8_UNORM && candidate.format != VK_FORMAT_R8G8B8A8_UNORM &&
                        candidate.format != VK_FORMAT_B8G8R8A8_SRGB && candidate.format != VK_FORMAT_R8G8B8A8_SRGB) continue;
                    VkFormatProperties fp{};
                    vkGetPhysicalDeviceFormatProperties(phys,candidate.format,&fp);
                    if (fp.optimalTilingFeatures & VK_FORMAT_FEATURE_BLIT_DST_BIT) { format=candidate; break; }
                }
                if (format.format == VK_FORMAT_UNDEFINED) throw std::runtime_error("no supported Vulkan WSI blit format");
                VkFormatProperties rgba{};
                vkGetPhysicalDeviceFormatProperties(phys,VK_FORMAT_R8G8B8A8_UNORM,&rgba);
                if (!(rgba.optimalTilingFeatures & VK_FORMAT_FEATURE_BLIT_SRC_BIT))
                    throw std::runtime_error("LUMEN RGBA8 cannot be blitted by this driver");
                auto alpha = static_cast<VkCompositeAlphaFlagBitsKHR>(caps.supportedCompositeAlpha & (~caps.supportedCompositeAlpha + 1u));
                uint32_t count = caps.minImageCount+1;
                if (caps.maxImageCount) count = std::min(count,caps.maxImageCount);
                VkSwapchainCreateInfoKHR sci{VK_STRUCTURE_TYPE_SWAPCHAIN_CREATE_INFO_KHR,nullptr,0,live_surface,count,
                    format.format,format.colorSpace,extent,1,VK_IMAGE_USAGE_TRANSFER_DST_BIT,VK_SHARING_MODE_EXCLUSIVE,
                    0,nullptr,caps.currentTransform,alpha,VK_PRESENT_MODE_FIFO_KHR,VK_TRUE,swapchain};
                VkSwapchainKHR made{};
                const auto created=vkCreateSwapchainKHR(dev,&sci,nullptr,&made);
                if (created == VK_ERROR_OUT_OF_DATE_KHR) continue;
                VK_REQUIRE(created);
                destroyImageSemaphores();
                if (swapchain) vkDestroySwapchainKHR(dev,swapchain,nullptr);
                swapchain=made;
                if (headless) {
                    ++generation;
                    if (generation == 1) first_extent = extent;
                    std::printf("AETHERB0X_HEADLESS_CHAIN generation=%u extent=%ux%u\n", generation, extent.width, extent.height);
                }
                VK_REQUIRE(vkGetSwapchainImagesKHR(dev,swapchain,&n,nullptr));
                images.resize(n);
                VK_REQUIRE(vkGetSwapchainImagesKHR(dev,swapchain,&n,images.data()));
                image_rendered.resize(n);
                for (auto& present_sem : image_rendered)
                    VK_REQUIRE(vkCreateSemaphore(dev,&sem,nullptr,&present_sem));
                last_drawable=drawable;
                dirty=true;
            }
            if (!dirty) {
                std::this_thread::sleep_for(std::chrono::milliseconds(8));
                continue;
            }
            if (headless && live->replyLine("STEP 1") != "OK")
                throw std::runtime_error("Live native authority step not accepted");
            unsigned population_alive = 0, population_advanced = 0, population_moved = 0, population_probes = 0;
            if (headless_ecology) {
                const auto sample = live->replyLine("POPULATION");
                int consumed = 0;
                const int fields = std::sscanf(sample.c_str(), "OK alive=%u advanced=%u moved=%u probes=%u%n",
                    &population_alive,&population_advanced,&population_moved,&population_probes,&consumed);
                if (fields != 4 || static_cast<size_t>(consumed) != sample.size() ||
                    population_alive != 10000 || population_advanced == 0 ||
                    population_advanced > population_alive || population_moved > population_advanced ||
                    population_probes < population_advanced) {
                    throw std::runtime_error("Native ecology fixture did not maintain qualified population: " + sample);
                }
            }
            packet=live->frame(extent.width,extent.height);
            if (headless && (packet.width != extent.width || packet.height != extent.height ||
                !std::any_of(packet.quads.begin(),packet.quads.end(),[](const auto& q){ return q.flags == 2u; })))
                throw std::runtime_error("Missing a matching real textured game frame");
            VkSemaphore available{};
            VK_REQUIRE(vkCreateSemaphore(dev,&sem,nullptr,&available));
            uint32_t index=0;
            const VkResult acquired=vkAcquireNextImageKHR(dev,swapchain,250'000'000ULL,available,VK_NULL_HANDLE,&index);
            if (acquired == VK_SUCCESS || acquired == VK_SUBOPTIMAL_KHR) {
                VkSemaphore rendered = image_rendered.at(index);
                std::vector<uint8_t> unused_pixels;
                renderSize(rp,pl,ds,pipe,unused_pixels,images.at(index),available,rendered);
                VkPresentInfoKHR present{VK_STRUCTURE_TYPE_PRESENT_INFO_KHR,nullptr,1,&rendered,1,&swapchain,&index,nullptr};
                const VkResult result=vkQueuePresentKHR(queue,&present);
                VK_REQUIRE(vkQueueWaitIdle(queue));
                if (result == VK_SUCCESS || result == VK_SUBOPTIMAL_KHR) {
                    if (++accepted == 1) std::printf("AETHERB0X_LUMEN_WSI_ACCEPTED device=\"%s\" frame=%ux%u quads=%zu panel=unmeasured\n",
                        props.deviceName,extent.width,extent.height,packet.quads.size());
                    dirty = false;
                    if (headless) {
                        if (unused_pixels.size() != size_t(extent.width) * extent.height * 4)
                            throw std::runtime_error("Missing source render readback for presented blit");
                        uint64_t hash = 14695981039346656037ull;
                        for (auto b : unused_pixels) hash = (hash ^ b) * 1099511628211ull;
                        bool varied = false;
                        for (size_t i = 4; i < unused_pixels.size(); i += 4) {
                            if (std::memcmp(unused_pixels.data(), unused_pixels.data()+i, 3)) { varied = true; break; }
                        }
                        if (!varied) throw std::runtime_error("Presented source image is flat");
                        if (last_hash != 0 && last_hash != hash) {
                            ++changes;
                            if (accepted != 5) ++same_extent_changes;
                        }
                        last_hash = hash;
                        std::printf("AETHERB0X_HEADLESS_PRESENT generation=%u extent=%ux%u image=%u acquire=%d present=%d quads=%zu source_rgba_fnv64=%016llx\n",
                            generation,extent.width,extent.height,index,int(acquired),int(result),packet.quads.size(),
                            static_cast<unsigned long long>(hash));
                        if (headless_ecology) {
                            ecology_advanced_sum += population_advanced;
                            ++ecology_accepted_ticks;
                            std::printf("AETHERB0X_HEADLESS_ECOLOGY_TICK present=%llu alive=%u advanced=%u moved=%u probes=%u\n",
                                static_cast<unsigned long long>(accepted),population_alive,population_advanced,
                                population_moved,population_probes);
                        }
                        dirty = true;
                    }
                } else if (result != VK_ERROR_OUT_OF_DATE_KHR) VK_REQUIRE(result);
                if (result != VK_SUCCESS || acquired == VK_SUBOPTIMAL_KHR) last_drawable={};
            } else if (acquired == VK_ERROR_OUT_OF_DATE_KHR) {
                last_drawable={};
            } else if (acquired != VK_TIMEOUT && acquired != VK_NOT_READY) VK_REQUIRE(acquired);
            vkDestroySemaphore(dev,available,nullptr);
        }
        VK_REQUIRE(vkQueueWaitIdle(queue));
        destroyImageSemaphores();
        if (swapchain) vkDestroySwapchainKHR(dev,swapchain,nullptr);
        destroyPipeline(rp,dsl,dp,pl,pipe,wi,wm,wv,ws);
        vkDestroyCommandPool(dev,pool,nullptr);
        vkDestroyDevice(dev,nullptr);
        vkDestroySurfaceKHR(inst,live_surface,nullptr);
        vkDestroyInstance(inst,nullptr);
        closeVkLib(vkLib);
        if (headless) {
            if (generation < 2 || same_extent_changes == 0 || accepted != 8)
                throw std::runtime_error("Expected two real swapchain generations and varying source pixels");
            std::printf("AETHERB0X_HEADLESS_WSI_PASS accepted=8 generations=%u recreated_extent=%s source_changes=%u same_extent_source_changes=%u display=none android=unmeasured panel=unmeasured\n",
                generation,first_extent.width != extent.width || first_extent.height != extent.height ? "yes" : "no",
                changes,same_extent_changes);
            if (headless_ecology) {
                if (ecology_accepted_ticks != 8)
                    throw std::runtime_error("Incomplete native ecology sample on accepted presents");
                std::printf("AETHERB0X_HEADLESS_ECOLOGY_WSI_PASS admitted=10000 alive_each=10000 accepted_ticks=%u advanced_sum=%llu display=none android=unmeasured panel=unmeasured\n",
                    ecology_accepted_ticks, static_cast<unsigned long long>(ecology_advanced_sum));
            }
            return 0;
        }
        std::printf("AETHERB0X live WSI accepts=%llu (not panel FPS)\n", static_cast<unsigned long long>(accepted));
        return accepted ? 0 : 4;
    }
#else
    (void)vkDestroySurfaceKHR; (void)vkGetPhysicalDeviceSurfaceCapabilitiesKHR; (void)vkGetPhysicalDeviceSurfaceFormatsKHR;
    (void)vkGetPhysicalDeviceFormatProperties; (void)vkCreateSwapchainKHR; (void)vkDestroySwapchainKHR;
    (void)vkGetSwapchainImagesKHR; (void)vkAcquireNextImageKHR; (void)vkQueuePresentKHR;
    (void)vkCreateSemaphore; (void)vkDestroySemaphore;
#endif

    std::vector<uint8_t> pixels;
    if (filmFrames) {
        for (unsigned i = 0; i < filmFrames; ++i) {
            std::ifstream in(filmRoot + std::to_string(i) + ".abq1", std::ios::binary);
            packet = readPacket(in, true);
            if (packet.width != 960 || packet.height != 960 ||
                !std::any_of(packet.quads.begin(),packet.quads.end(),[](const auto& q){ return q.flags == 2u; }))
                throw std::runtime_error("invalid or untextured film frame");
            renderSize(rp, pl, ds, pipe, pixels, VK_NULL_HANDLE, VK_NULL_HANDLE, VK_NULL_HANDLE);
            if (pixels.size() != 960u * 960u * 4u ||
                std::fwrite(pixels.data(), 1, pixels.size(), stdout) != pixels.size())
                throw std::runtime_error("film readback failure");
        }
        if (std::fflush(stdout) != 0) throw std::runtime_error("film flush failure");
        std::fprintf(stderr, "AETHERB0X_LUMEN_FILM device=\"%s\" frames=%u size=960x960 offscreen=1 panel=unmeasured\n",
                     props.deviceName, filmFrames);
    } else {
    renderSize(rp, pl, ds, pipe, pixels, VK_NULL_HANDLE, VK_NULL_HANDLE, VK_NULL_HANDLE);
    size_t colored = 0;
    for (size_t i = 0; i < pixels.size(); i += 4) {
        if (std::abs(int(pixels[i]) - 10) > 1 || std::abs(int(pixels[i + 1]) - 13) > 1 ||
            std::abs(int(pixels[i + 2]) - 23) > 1) ++colored;
    }
    if (colored == 0) throw std::runtime_error("readback contained only clear color");
    size_t textured = 0;
    for (const auto& quad : packet.quads) if (quad.flags == 2) ++textured;
    size_t texture_delta_pixels = 0;
    if (!atlas.rgba.empty()) {
        if (!textured) throw std::runtime_error("studio frame contains no textured quads");
        for (auto& quad : packet.quads) quad.flags = 0;
        std::vector<uint8_t> no_atlas;
        renderSize(rp,pl,ds,pipe,no_atlas,VK_NULL_HANDLE,VK_NULL_HANDLE,VK_NULL_HANDLE);
        for (size_t i = 0; i < pixels.size(); i += 4)
            if (std::memcmp(&pixels[i], &no_atlas[i], 3) != 0) ++texture_delta_pixels;
        if (!texture_delta_pixels) throw std::runtime_error("atlas selector did not change any output pixels");
    }
    if (!writePpm(ppm_path, packet.width, packet.height, pixels.data())) {
        throw std::runtime_error("offscreen readback could not be written");
    }
    std::printf("AETHERB0X_LUMEN_OFFSCREEN_PASS device=\"%s\" device_type=%u frame=%ux%u quads=%zu "
                "pipeline_compile_us=%lld bytes_read=%zu nonclear_px=%zu textured_quads=%zu atlas_bytes=%zu texture_delta_px=%zu wsi=not_attempted panel=unmeasured\n",
                props.deviceName, static_cast<unsigned>(props.deviceType), packet.width, packet.height,
                packet.quads.size(), static_cast<long long>(compile_us), pixels.size(), colored, textured, atlas.rgba.size(), texture_delta_pixels);
    }

    destroyPipeline(rp, dsl, dp, pl, pipe, wi, wm, wv, ws);
    vkDestroyCommandPool(dev, pool, nullptr);
    vkDestroyDevice(dev, nullptr);
    vkDestroyInstance(inst, nullptr);
    closeVkLib(vkLib);

    return 0;
} catch (const std::exception& error) {
    std::fprintf(stderr, "FAIL: %s\n", error.what());
    return 1;
}

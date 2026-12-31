#pragma once

#include <array>
#include <cmath>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <dlfcn.h>
#include <limits>
#include <utility>
#include <vector>

namespace aetherbox {

enum class SoundResult {
    Queued,
    Empty,
    Unavailable,
    Backpressure,
    InvalidPacket,
    DeviceError,
};

// Optional SDL2 runtime sink. Audio is already rendered by Rust on the host
// worker; this class just consumes bounded wire packets and queues PCM.
// Construct after SDL video setup, destroy before the owner's SDL_Quit.
class SoundSink {
public:
    static constexpr std::uint32_t SampleRate = 48'000;
    static constexpr std::uint32_t Channels = 2;
    static constexpr std::uint32_t MaxSamples = SampleRate * Channels * 4;
    static constexpr std::uint32_t MaxPendingBytes = SampleRate * Channels * sizeof(float) / 4;

    explicit SoundSink(bool tryOpen = true) noexcept {
        if (tryOpen) open();
    }

    ~SoundSink() noexcept { close(); }
    SoundSink(const SoundSink&) = delete;
    SoundSink& operator=(const SoundSink&) = delete;

    SoundSink(SoundSink&& other) noexcept { swap(other); }

    SoundSink& operator=(SoundSink&& other) noexcept {
        if (this != &other) {
            close();
            swap(other);
        }
        return *this;
    }

    bool available() const noexcept { return device_ != 0; }

    // InvalidPacket is fatal to framing: discard/restart the protocol stream.
    // Unavailable, Backpressure and DeviceError have consumed a whole valid
    // packet. No empty packet is required when the caller already knows none
    // was emitted, e.g. the command protocol's own zero-samples receipt.
    SoundResult readAndQueue(std::FILE* input) {
        if (!input) return SoundResult::InvalidPacket;
        return readAndQueueWith([input](char* dst, std::size_t count) {
            return std::fread(dst, 1, count, input) == count;
        });
    }

    // readExact(dst, size) must return false on short reads or timeout.
    template<class ReadExact> SoundResult readAndQueueWith(ReadExact&& readExact) {
        static_assert(sizeof(float) == 4 && std::numeric_limits<float>::is_iec559,
                      "AETHERB0X audio uses IEEE 754 binary32");
        std::array<unsigned char, 16> wire{};
        if (!readExact(reinterpret_cast<char*>(wire.data()), wire.size()) ||
            std::memcmp(wire.data(), "ABS1", 4) != 0 ||
            little(wire.data() + 4) != SampleRate || little(wire.data() + 8) != Channels) {
            return SoundResult::InvalidPacket;
        }
        const std::uint32_t count = little(wire.data() + 12);
        if (count > MaxSamples || count % Channels != 0) return SoundResult::InvalidPacket;
        if (count == 0) return SoundResult::Empty;
        const std::uint32_t bytes = count * sizeof(float);
        const std::uint32_t pending = available() ? getQueued_(device_) : 0;
        const bool accept = available() && pending <= MaxPendingBytes &&
                            pending <= MaxSamples * sizeof(float) - bytes;
        std::vector<float> pcm;
        if (accept) pcm.resize(count);
        std::array<unsigned char, 4096> chunk{};
        for (std::uint32_t pos = 0; pos < count;) {
            const std::uint32_t remaining = count - pos;
            const std::uint32_t samples = remaining > chunk.size() / 4
                                              ? static_cast<std::uint32_t>(chunk.size() / 4)
                                              : remaining;
            if (!readExact(reinterpret_cast<char*>(chunk.data()), samples * 4)) return SoundResult::InvalidPacket;
            for (std::uint32_t i = 0; i < samples; ++i) {
                const std::uint32_t bits = little(chunk.data() + i * 4);
                float sample;
                std::memcpy(&sample, &bits, sizeof(sample));
                if (!std::isfinite(sample) || sample < -1.0f || sample > 1.0f)
                    return SoundResult::InvalidPacket;
                if (accept) pcm[pos + i] = sample;
            }
            pos += samples;
        }
        if (!available()) return SoundResult::Unavailable;
        if (!accept) return SoundResult::Backpressure;
        return queue_(device_, pcm.data(), bytes) == 0 ? SoundResult::Queued : SoundResult::DeviceError;
    }

private:
    // SDL2's published SDL_AudioSpec ABI; queued mode means a null callback.
    // No library or headers are required to build the graphics smoke proof.
    using Device = std::uint32_t;
    using Callback = void (*)(void*, std::uint8_t*, int);
    struct Spec {
        int freq;
        std::uint16_t format;
        std::uint8_t channels, silence;
        std::uint16_t samples, padding;
        std::uint32_t size;
        Callback callback;
        void* userdata;
    };
    using Init = int (*)(std::uint32_t);
    using Quit = void (*)(std::uint32_t);
    using OpenDevice = Device (*)(const char*, int, const Spec*, Spec*, int);
    using CloseDevice = void (*)(Device);
    using Pause = void (*)(Device, int);
    using Queue = int (*)(Device, const void*, std::uint32_t);
    using GetQueued = std::uint32_t (*)(Device);
    using Clear = void (*)(Device);
    static constexpr std::uint32_t AudioFlag = 0x10u;

    void* sdl_ = nullptr;
    Device device_ = 0;
    bool ownsAudioSubSystem_ = false;
    Quit quit_ = nullptr;
    CloseDevice closeDevice_ = nullptr;
    Queue queue_ = nullptr;
    GetQueued getQueued_ = nullptr;
    Clear clear_ = nullptr;

    template<class Function> Function symbol(const char* name) const noexcept {
        return reinterpret_cast<Function>(dlsym(sdl_, name));
    }

    void open() noexcept {
        sdl_ = dlopen("libSDL2-2.0.so.0", RTLD_LOCAL | RTLD_NOW);
        if (!sdl_) return;
        const auto init = symbol<Init>("SDL_InitSubSystem");
        quit_ = symbol<Quit>("SDL_QuitSubSystem");
        const auto openDevice = symbol<OpenDevice>("SDL_OpenAudioDevice");
        closeDevice_ = symbol<CloseDevice>("SDL_CloseAudioDevice");
        const auto pause = symbol<Pause>("SDL_PauseAudioDevice");
        queue_ = symbol<Queue>("SDL_QueueAudio");
        getQueued_ = symbol<GetQueued>("SDL_GetQueuedAudioSize");
        clear_ = symbol<Clear>("SDL_ClearQueuedAudio");
        if (!init || !quit_ || !openDevice || !closeDevice_ || !pause || !queue_ || !getQueued_ || !clear_ ||
            init(AudioFlag) != 0) {
            close();
            return;
        }
        ownsAudioSubSystem_ = true;
        const std::uint32_t endian = 1;
        const auto format = *reinterpret_cast<const unsigned char*>(&endian) == 1
                              ? std::uint16_t{0x8120} : std::uint16_t{0x9120};
        Spec want{};
        want.freq = SampleRate;
        want.format = format;
        want.channels = Channels;
        want.samples = 1024;
        Spec got{};
        device_ = openDevice(nullptr, 0, &want, &got, 0);
        if (!device_ || got.freq != want.freq || got.format != format || got.channels != Channels ||
            got.callback != nullptr) {
            close();
            return;
        }
        pause(device_, 0);
    }

    void close() noexcept {
        if (device_) {
            clear_(device_);
            closeDevice_(device_);
            device_ = 0;
        }
        if (ownsAudioSubSystem_) {
            quit_(AudioFlag);
            ownsAudioSubSystem_ = false;
        }
        if (sdl_) {
            dlclose(sdl_);
            sdl_ = nullptr;
        }
    }

    void swap(SoundSink& other) noexcept {
        using std::swap;
        swap(sdl_, other.sdl_);
        swap(device_, other.device_);
        swap(ownsAudioSubSystem_, other.ownsAudioSubSystem_);
        swap(quit_, other.quit_);
        swap(closeDevice_, other.closeDevice_);
        swap(queue_, other.queue_);
        swap(getQueued_, other.getQueued_);
        swap(clear_, other.clear_);
    }

    static std::uint32_t little(const unsigned char* p) noexcept {
        return std::uint32_t{p[0]} | (std::uint32_t{p[1]} << 8) |
               (std::uint32_t{p[2]} << 16) | (std::uint32_t{p[3]} << 24);
    }


};

} // namespace aetherbox

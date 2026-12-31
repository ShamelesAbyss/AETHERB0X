// SPDX-License-Identifier: Apache-2.0
// SDL2 declarations used via dlopen. Only opaque handles and scalar C APIs are used.

class LiveWorld {
    using Window = void;
    void* sdl_{};
    Window* window_{};
    int socket_{-1};
    pid_t pid_{-1};
    int old_x_{0}, old_y_{0};
    uint32_t old_mouse_{0};
    std::vector<uint8_t> old_keys_;
    int power_{2}, culture_{0}, creature_{0}, age_{0}, speed_{1};
    std::unique_ptr<aetherbox::SoundSink> sound_;
    Clock::time_point next_sound_{};
    Clock::time_point next_ambience_{};
    Clock::time_point next_motion_{};
    static constexpr const char* cultures_[]{"human","dwarf","elf","orc"};
    static constexpr const char* ages_[]{"Stillglass","Veilrain","Amberwane","Frostveil","Dusktide",
        "Seedtide","Siltchorus","Masonlight","Hushfall","Thawreach"};
    static constexpr const char* rates_[]{"0.5x","1x","2x","5x","20x"};
    static constexpr int step_batch_[]{1,1,2,5,20};
    bool fresh_{true};
    bool running_{false};
    Clock::time_point due_{};
    static constexpr const char* powers_[]{ "raise","lower","rain","quench","ignite","bloom","lava","blight" };

    template <typename T> T symbol(const char* name) {
        auto f = reinterpret_cast<T>(dlsym(sdl_, name));
        if (!f) throw std::runtime_error(std::string("Missing SDL2 function: ") + name);
        return f;
    }

    void send(const std::string& line) {
        std::string data = line + '\n';
        for (size_t i = 0; i < data.size();) {
            const ssize_t n = ::send(socket_, data.data() + i, data.size() - i, MSG_NOSIGNAL);
            if (n < 0 && errno == EINTR) continue;
            if (n <= 0) throw std::runtime_error("World authority input closed");
            i += static_cast<size_t>(n);
        }
    }

    void readExact(char* buf, size_t len) {
        const auto end = Clock::now() + std::chrono::seconds(5);
        for (size_t done = 0; done < len;) {
            const int ms = static_cast<int>(std::chrono::duration_cast<std::chrono::milliseconds>(end - Clock::now()).count());
            if (ms <= 0) throw std::runtime_error("World authority response timed out");
            pollfd status{socket_, POLLIN, 0};
            const int ready = poll(&status, 1, ms);
            if (ready < 0 && errno == EINTR) continue;
            if (ready <= 0) throw std::runtime_error("World authority response timed out");
            const ssize_t n = read(socket_, buf + done, len - done);
            if (n < 0 && errno == EINTR) continue;
            if (n <= 0) throw std::runtime_error("World authority output closed");
            done += static_cast<size_t>(n);
        }
    }

public:
    LiveWorld(const char* engine, const char* seed, bool video, const char* preset = "continents") {
        if (video) {
        sdl_ = dlopen("libSDL2-2.0.so.0", RTLD_NOW | RTLD_LOCAL);
        if (!sdl_) throw std::runtime_error("SDL2 runtime unavailable");
        if (symbol<int(*)(uint32_t)>("SDL_Init")(0x20u) != 0) failSdl();
        window_ = symbol<Window*(*)(const char*,int,int,int,int,uint32_t)>("SDL_CreateWindow")(
            "AETHERB0X | Paused | Click the HUD | Right drag pan | +/- zoom | Space run",
            0x2fff0000, 0x2fff0000, 768, 768, 0x10000000u | 0x20u | 0x4u);
        if (!window_) failSdl();
        }
        int sockets[2];
        if (socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0, sockets) != 0) throw std::runtime_error("socketpair failed");
        pid_ = fork();
        if (pid_ < 0) { close(sockets[0]); close(sockets[1]); throw std::runtime_error("fork failed"); }
        if (pid_ == 0) {
            close(sockets[0]);
            if (dup2(sockets[1], STDIN_FILENO) < 0 || dup2(sockets[1], STDOUT_FILENO) < 0) _exit(126);
            close(sockets[1]);
            execl(engine, engine, "serve", seed, preset, static_cast<char*>(nullptr));
            _exit(127);
        }
        close(sockets[1]);
        socket_ = sockets[0];
    }

    [[noreturn]] void failSdl() {
        throw std::runtime_error(symbol<const char*(*)()>("SDL_GetError")());
    }

    ~LiveWorld() {
        if (socket_ >= 0) {
            try {
                send("QUIT");
                if (shutdown(socket_, SHUT_WR) == 0) {
                    char ack[3]{};
                    pollfd fd{socket_,POLLIN,0};
                    if (poll(&fd,1,200)>0) readExact(ack,sizeof(ack));
                }
            } catch (...) {}
            close(socket_);
        }
        if (pid_ > 0) {
            for (int attempt=0; attempt<5; ++attempt) {
                if (waitpid(pid_,nullptr,WNOHANG) != 0) { pid_=-1; break; }
                std::this_thread::sleep_for(std::chrono::milliseconds(5));
            }
            if (pid_ > 0) {
                kill(pid_, SIGTERM);
                while (waitpid(pid_, nullptr, 0) < 0 && errno == EINTR) {}
            }
        }
        sound_.reset();
        if (window_) symbol<void(*)(Window*)>("SDL_DestroyWindow")(window_);
        if (sdl_) { symbol<void(*)()>("SDL_Quit")(); dlclose(sdl_); }
    }

    std::vector<const char*> extensions() {
        auto get = symbol<int(*)(Window*,unsigned*,const char**)>("SDL_Vulkan_GetInstanceExtensions");
        unsigned n = 0;
        if (!get(window_, &n, nullptr) || n == 0) failSdl();
        std::vector<const char*> out(n);
        if (!get(window_, &n, out.data())) failSdl();
        out.resize(n);
        return out;
    }

    VkSurfaceKHR surface(VkInstance instance) {
        VkSurfaceKHR value{};
        if (!symbol<int(*)(Window*,VkInstance,VkSurfaceKHR*)>("SDL_Vulkan_CreateSurface")(window_,instance,&value)) failSdl();
        return value;
    }

    VkExtent2D drawable() {
        int w=0,h=0;
        symbol<void(*)(Window*,int*,int*)>("SDL_Vulkan_GetDrawableSize")(window_,&w,&h);
        return {static_cast<uint32_t>(std::max(w, 0)),static_cast<uint32_t>(std::max(h, 0))};
    }

    Atlas atlas() {
        send("ATLAS");
        uint8_t header[16]{};
        readExact(reinterpret_cast<char*>(header), sizeof(header));
        const uint32_t w=le32(header+4), h=le32(header+8), n=le32(header+12);
        if (std::memcmp(header,"ABA1",4) || !w || !h || w>1024 || h>1024 || n!=w*h*4u)
            throw std::runtime_error("Invalid live ABA1 response");
        Atlas atlas{w,h,std::vector<uint8_t>(n)};
        readExact(reinterpret_cast<char*>(atlas.rgba.data()), n);
        return atlas;
    }

    Packet frame(uint32_t w, uint32_t h) {
        send("STUDIO_FRAME " + std::to_string(w) + " " + std::to_string(h));
        uint8_t header[16]{};
        readExact(reinterpret_cast<char*>(header), sizeof(header));
        const uint32_t n = le32(header+12);
        if (std::memcmp(header, "ABQ1", 4) || le32(header+4) != w || le32(header+8) != h || n < 1 || n > 16384) {
            throw std::runtime_error("Invalid live ABQ1 response");
        }
        std::string data(reinterpret_cast<const char*>(header), sizeof(header));
        data.resize(16 + static_cast<size_t>(n)*68);
        readExact(&data[16], data.size()-16);
        std::istringstream stream(data, std::ios::binary);
        return readPacket(stream, true);
    }

    std::string replyLine(const std::string& command) {
        send(command);
        std::string reply;
        for (size_t i=0;i<1024;++i) {
            char ch;
            readExact(&ch, 1);
            if (ch == '\n') {
                return reply;
            }
            reply += ch;
        }
        throw std::runtime_error("Oversize world authority response");
    }

    void consumeSound(aetherbox::SoundSink& sink, const char* request = "SOUND 360") {
        send(request);
        const auto result=sink.readAndQueueWith([&](char* dst,size_t n){readExact(dst,n);return true;});
        if (result == aetherbox::SoundResult::InvalidPacket) throw std::runtime_error("Invalid ABS1 framing");
    }

    bool mutate(const std::string& command, bool cue = false) {
        const auto reply=replyLine(command);
        if (reply == "OK" || reply.rfind("OK ",0)==0) {
            if (cue && sound_ && sound_->available() && Clock::now() >= next_sound_) {
                consumeSound(*sound_);
                next_sound_=Clock::now()+std::chrono::milliseconds(500);
            }
            return true;
        }
        if (reply.rfind("ERR", 0) == 0) { std::fprintf(stderr, "%s\n", reply.c_str()); return false; }
        throw std::runtime_error("Unexpected world authority response");
    }

    // SDL scancodes are physical QWERTY positions, independent of locale.
    bool pollInput(uint32_t w, uint32_t h, bool& dirty) {
        symbol<void(*)()>("SDL_PumpEvents")();
        auto has = symbol<int(*)(uint32_t)>("SDL_HasEvent");
        if (has(0x100u)) return false; // SDL_QUIT
        // Keep SDL's own event queue bounded even though the current host samples state.
        symbol<void(*)(uint32_t,uint32_t)>("SDL_FlushEvents")(0, 0xffffu);
        auto flags = symbol<uint32_t(*)(Window*)>("SDL_GetWindowFlags")(window_);
        int n=0;
        const auto* key=symbol<const uint8_t*(*)(int*)>("SDL_GetKeyboardState")(&n);
        if (!key || n < 90) throw std::runtime_error("SDL2 keyboard snapshot unavailable");
        int x=0,y=0,logical_w=0,logical_h=0;
        const uint32_t mouse=symbol<uint32_t(*)(int*,int*)>("SDL_GetMouseState")(&x,&y);
        symbol<void(*)(Window*,int*,int*)>("SDL_GetWindowSize")(window_,&logical_w,&logical_h);
        if (old_keys_.empty()) old_keys_.resize(static_cast<size_t>(n));
        auto pressed=[&](size_t k){return key[k] && !old_keys_[k];};
        if (pressed(41)) return false; // escape
        if (w && h && logical_w > 0 && logical_h > 0 && (flags & 0x200u)) {
            const float sx=static_cast<float>(w)/logical_w, sy=static_cast<float>(h)/logical_h;
            const std::string pane = std::to_string(w) + " " + std::to_string(h) + " ";
            bool title_changed = false;
            for (int i=0;i<8;++i) if (pressed(30+i)) { power_=i; title_changed=true; }
            if (pressed(44)) {
                running_ = !running_; due_ = Clock::now(); title_changed=true;
                dirty |= mutate(std::string("PLAY ") + (running_ ? "1" : "0"));
            }
            if (pressed(47)) { speed_=std::max(0,speed_-1); title_changed=true; }
            if (pressed(48)) { speed_=std::min(4,speed_+1); title_changed=true; }
            if (pressed(16)) {
                if (sound_) sound_.reset();
                else {
                    auto candidate=std::make_unique<aetherbox::SoundSink>();
                    if (candidate->available()) {
                        aetherbox::SoundSink discard(false);
                        consumeSound(discard); // Never replay cues accumulated while muted.
                        sound_=std::move(candidate);
                    } else std::fprintf(stderr, "SDL audio unavailable; continuing silently\n");
                }
                title_changed = true;
            }
            if (pressed(6)) { culture_=(culture_+1)%4; title_changed=true; }
            if (pressed(25)) { creature_=(creature_+1)%6; title_changed=true; }
            if (pressed(17)) dirty |= mutate("STEP", true);
            if (pressed(4)) { age_=(age_+1)%10; dirty |= mutate(std::string("AGE ")+ages_[age_], true); }
            if (flags & 0x400u) {
                const std::string point = pane + std::to_string(x*sx) + " " + std::to_string(y*sy);
                if (pressed(12)) {
                    const auto info=replyLine("INSPECT "+point);
                    symbol<void(*)(Window*,const char*)>("SDL_SetWindowTitle")(window_,info.c_str());
                    std::fprintf(stderr,"%s\n",info.c_str());
                }
                if (pressed(9)) dirty |= mutate("FOUND "+point+" "+cultures_[culture_],true);
                if (pressed(10)) dirty |= mutate("SPAWN "+point+" "+std::to_string(creature_),true);
            }
            if (title_changed) {
                const std::string title = std::string("AETHERB0X | ") + powers_[power_] +
                    (running_ ? " | Running " : " | Paused ") + rates_[speed_] + (sound_ ? " | Audio on" : " | Muted") +
                    " | Found " + cultures_[culture_] + " | Creature " + std::to_string(creature_);
                symbol<void(*)(Window*,const char*)>("SDL_SetWindowTitle")(window_, title.c_str());
            }
            if ((mouse & 1u) && !(old_mouse_ & 1u) && !fresh_ && (flags & 0x400u)) {
                const auto point=pane+std::to_string(x*sx)+" "+std::to_string(y*sy);
                if (n>225 && key[225]) dirty |= mutate("POWER "+point+" "+powers_[power_],true);
                else {
                    const auto reply=replyLine("HUD "+point);
                    if (reply.rfind("OK",0)==0) {
                        dirty=true;
                        if (reply=="OK paused=1" || reply=="OK paused=0") {
                            running_=reply=="OK paused=0"; due_=Clock::now();
                        } else if (reply.size()>3) {
                            symbol<void(*)(Window*,const char*)>("SDL_SetWindowTitle")(window_,reply.c_str());
                        }
                        if (sound_ && Clock::now()>=next_sound_) {
                            consumeSound(*sound_);
                            next_sound_=Clock::now()+std::chrono::milliseconds(500);
                        }
                    }
                }
            }
            if ((mouse & 4u) && (old_mouse_ & 4u) && !fresh_ && (x!=old_x_ || y!=old_y_))
                dirty |= mutate("PAN "+pane+std::to_string((x-old_x_)*sx)+" "+std::to_string((y-old_y_)*sy));
            if (pressed(45) || pressed(46)) {
                const float zx=(x>=0 && x<logical_w)?x*sx:w*0.5f;
                const float zy=(y>=0 && y<logical_h)?y*sy:h*0.5f;
                dirty |= mutate("ZOOM "+pane+std::to_string(zx)+" "+std::to_string(zy)+(pressed(46)?" 1.25":" 0.8"));
            }
            if (running_ && Clock::now() >= due_) {
                dirty |= mutate("STEP "+std::to_string(step_batch_[speed_]), true);
                due_ = Clock::now() + std::chrono::milliseconds(speed_==0 ? 250 : 125);
            }
            if (sound_ && running_ && Clock::now() >= next_ambience_) {
                consumeSound(*sound_,"AMBIENCE 1000");
                next_ambience_=Clock::now()+std::chrono::milliseconds(1200);
            }
            if (running_ && Clock::now() >= next_motion_) {
                dirty=true;
                next_motion_=Clock::now()+std::chrono::milliseconds(34);
            }
        }
        fresh_ = (flags & 0x200u) == 0 || !w || !h;
        old_x_=x; old_y_=y; old_mouse_=mouse;
        std::copy_n(key, std::min(static_cast<size_t>(n),old_keys_.size()),old_keys_.begin());
        return true;
    }
};

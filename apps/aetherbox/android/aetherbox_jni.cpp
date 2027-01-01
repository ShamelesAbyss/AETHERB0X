// SPDX-License-Identifier: Apache-2.0
#include <jni.h>
#include <android/native_window_jni.h>
#include <algorithm>
#include <cstdint>
#include <cstring>
#include <utility>
#include <memory>
#include <new>
#include <vector>
#include "eidolith_lumen_vk.hpp"

extern "C" {
struct AppWorld;
bool ab_android_preview(uint64_t,uint32_t,uint32_t,uint32_t*,size_t);
AppWorld* ab_android_create(uint64_t seed,uint32_t preset,bool ecology);
size_t ab_android_forge_preview(uint64_t seed,uint32_t preset,uint32_t side,uint8_t* data,size_t cap);
AppWorld* ab_android_create_sized(uint64_t seed,uint32_t preset,bool ecology,uint32_t side);
bool ab_android_score_observe(AppWorld*,uint64_t);
bool ab_android_score_pcm(uint64_t,float*,size_t);
uint64_t ab_android_ambience_ticket(AppWorld*);
size_t ab_android_ambience_pcm(uint64_t,float*,size_t);
size_t ab_android_cue(AppWorld*,float*,size_t);
uint32_t ab_android_population_count(AppWorld*);
uint64_t ab_android_tick(AppWorld*);
size_t ab_android_gallery_atlas(uint8_t*,size_t);
size_t ab_android_gallery_frame(uint32_t,uint32_t,uint32_t,float*,int32_t*,size_t);
size_t ab_android_prepare_export(AppWorld*,uint32_t);
size_t ab_android_take_export(AppWorld*,uint8_t*,size_t);
uint32_t ab_android_inspection(AppWorld*);
size_t ab_android_inspector(AppWorld*,uint32_t,uint8_t*,size_t);
size_t ab_android_survey(AppWorld*,uint32_t,uint64_t,uint64_t,uint64_t,bool,uint8_t*,size_t);
bool ab_android_import_eth1(AppWorld*,uint32_t,const uint8_t*,size_t);
bool ab_android_rehearse(uint32_t*,size_t);
void ab_android_destroy(AppWorld*);
AppWorld* ab_android_reopen(const uint8_t*,size_t);
AppWorld* ab_android_reopen_local(const uint8_t*,size_t,const uint8_t*,size_t);
AppWorld* ab_android_reopen_rolling(const uint8_t*,size_t,const uint8_t*,size_t);
bool ab_android_rolling_capture(AppWorld*,bool,int64_t,void*,
    bool(*)(void*,const uint8_t*,size_t,const uint8_t*,size_t));
size_t ab_android_prepare_checkpoint(AppWorld*);
size_t ab_android_take_checkpoint(AppWorld*,uint8_t*,size_t);
size_t ab_android_save(AppWorld*,uint8_t*,size_t);
size_t ab_android_atlas(AppWorld*,uint32_t*,uint32_t*,uint8_t*,size_t);
void ab_android_scene_ready(AppWorld*,bool);
size_t ab_android_frame(AppWorld*,uint32_t,uint32_t,float*,int32_t*,size_t);
int32_t ab_android_action(AppWorld*,uint32_t,uint32_t,uint32_t,float,float,float);
}

namespace {
constexpr int kMaxQuads=16384;
constexpr size_t kCueFloats=360u*48u*2u;
constexpr size_t kMaxJournal=28u+8192u*32u+4u;
constexpr size_t kMaxAcp1=8u*1024u*1024u+12u+36u*24u;
constexpr size_t kMaxAfp1=32u*1024u*1024u;
constexpr size_t kMaxTail=65536u-8u;
bool validCheckpoint(const uint8_t* body,size_t n,bool frontier) {
    return n>=12 && n<=(frontier?kMaxAfp1:kMaxAcp1)
        && std::memcmp(body,frontier?"AFP1":"ACP1",4)==0;
}
using Renderer=eidolith::lumen::DirectVulkanRenderer;
struct Host {
    AppWorld* world{};
    std::unique_ptr<AppWorld,decltype(&ab_android_destroy)> pending_local{nullptr,ab_android_destroy};
    std::unique_ptr<Renderer> renderer=std::make_unique<Renderer>();
    std::unique_ptr<Renderer> fallback_renderer;
    std::vector<uint8_t> fallback_journal;
    std::vector<float> floats=std::vector<float>(kMaxQuads*16);
    std::vector<float> cue_buffer;
    std::vector<int32_t> flags=std::vector<int32_t>(kMaxQuads);
    int w{}, h{}, gallery_pose{-1};
    bool surface{}, playing{}, scene_queued{}, scene_ready{};
    uint64_t gallery_start_count{};
    ~Host() { if (world) ab_android_destroy(world); }
};
Host* host(jlong ptr) { return reinterpret_cast<Host*>(static_cast<intptr_t>(ptr)); }
void setSceneReady(Host& h,bool ready) {
    h.scene_ready=ready;
    ab_android_scene_ready(h.world,ready);
}
std::pair<int,int> pane(int w,int h) {
    const auto max_axis=std::max(w,h);
    if (max_axis<=2048) return {std::max(w,1),std::max(h,1)};
    return {std::max(int(int64_t(w)*2048/max_axis),1),std::max(int(int64_t(h)*2048/max_axis),1)};
}
bool uploadAtlas(eidolith::lumen::DirectVulkanRenderer& renderer,AppWorld* world) {
    uint32_t w=0,height=0;
    const size_t len=ab_android_atlas(world,&w,&height,nullptr,0);
    if (!len || len>1024u*1024u*4u) return false;
    std::vector<uint8_t> rgba(len);
    return ab_android_atlas(world,&w,&height,rgba.data(),len)==len &&
        renderer.uploadSurveyorAtlas(static_cast<int32_t>(w),static_cast<int32_t>(height),rgba.data(),static_cast<int32_t>(len));
}
bool initialWorldAssets(Renderer& renderer,AppWorld* world) {
    // The worker gates on a terrain texture even with the empty legacy tile.
    const uint8_t dummy[4]{0,0,0,255};
    return uploadAtlas(renderer,world)&&renderer.uploadTerrainAtlas(1,1,dummy,4);
}
std::vector<uint8_t> exactJournal(AppWorld* world) {
    size_t n=ab_android_save(world,nullptr,0);
    if(!n){
        // Studio recovery checks identity on either kind of world. This
        // private in-memory comparison is never surfaced through snapshot().
        std::vector<uint8_t> identity;
        if(!ab_android_rolling_capture(world,false,-1,&identity,[](
                void* ctx,const uint8_t* base,size_t len,const uint8_t* tail,size_t m){
            if(!base||!tail||len>kMaxAfp1||m>kMaxTail)return false;
            try{
                auto& v=*static_cast<std::vector<uint8_t>*>(ctx);
                v.reserve(4+len+m);
                for(unsigned i=0;i<4;i++)v.push_back(static_cast<uint8_t>(len>>(8*i)));
                v.insert(v.end(),base,base+len);
                v.insert(v.end(),tail,tail+m);
                return true;
            }catch(...){return false;}
        }))return {};
        return identity;
    }
    if(n<32||n>kMaxJournal)return {};
    std::vector<uint8_t> bytes(n);
    if(ab_android_save(world,bytes.data(),n)!=n)return {};
    return bytes;
}
#define APP(name) Java_com_shamelessabyss_aetherbox_WorldActivity_##name
}

extern "C" JNIEXPORT jbyteArray JNICALL APP(forgePreview)(JNIEnv* env,jclass,jlong seed,jint preset,jint side) {
    if(side!=64 && side!=96 && side!=128 && side!=256)return nullptr;
    try {
        std::vector<uint8_t> data(4096+4*side*side);
        const size_t n=ab_android_forge_preview(static_cast<uint64_t>(seed),preset,side,data.data(),data.size());
        if(!n || n>data.size())return nullptr;
        auto out=env->NewByteArray(static_cast<jsize>(n));
        if(!out)return nullptr;
        env->SetByteArrayRegion(out,0,static_cast<jsize>(n),reinterpret_cast<const jbyte*>(data.data()));
        return env->ExceptionCheck()?nullptr:out;
    } catch (...) {return nullptr;}
}

extern "C" JNIEXPORT jintArray JNICALL APP(terrainPreview)(JNIEnv* env,jclass,jlong seed,jint index,jint side) {
    if(index<0 || index>6 || (side!=64 && side!=96 && side!=128 && side!=256))return nullptr;
    try {
        std::vector<uint32_t> pixels(side*side);
        if(!ab_android_preview(static_cast<uint64_t>(seed),index,side,pixels.data(),pixels.size()))return nullptr;
        auto out=env->NewIntArray(side*side);
        if(!out)return nullptr;
        env->SetIntArrayRegion(out,0,side*side,reinterpret_cast<const jint*>(pixels.data()));
        return env->ExceptionCheck()?nullptr:out;
    } catch (...) {return nullptr;}
}

extern "C" JNIEXPORT jlong JNICALL APP(create)(JNIEnv*,jclass,jlong seed,jint preset) {
    try {
        auto h=std::make_unique<Host>();
        h->world=ab_android_create(static_cast<uint64_t>(seed),static_cast<uint32_t>(preset),false);
        if (!h->world) return 0;
        if(!initialWorldAssets(*h->renderer,h->world))return 0;
        return reinterpret_cast<intptr_t>(h.release());
    } catch (...) {return 0;}
}

extern "C" JNIEXPORT void JNICALL APP(destroy)(JNIEnv*,jclass,jlong key) {
    if (auto* h=host(key)) { h->renderer->detachSurface(); delete h; }
}

extern "C" JNIEXPORT jboolean JNICALL APP(surface)(JNIEnv* env,jclass,jlong key,jobject java_surface,jint w,jint hgt) {
    auto* h=host(key);
    if (!h || h->fallback_renderer || !java_surface || w<=0 || hgt<=0) return JNI_FALSE;
    ANativeWindow* window=ANativeWindow_fromSurface(env,java_surface);
    if (!window) return JNI_FALSE;
    h->surface=h->renderer->attachSurface(window,w,hgt);
    ANativeWindow_release(window);
    h->w=w; h->h=hgt;
    return h->surface;
}

extern "C" JNIEXPORT jboolean JNICALL APP(detach)(JNIEnv*,jclass,jlong key) {
    auto* h=host(key);
    if(!h)return JNI_FALSE;
    h->surface=false;
    setSceneReady(*h,false);
    h->renderer->detachSurface();
    if(!h->fallback_renderer)return JNI_TRUE;
    // The Activity has retired its old Surface before calling this. The new
    // renderer receives no ANativeWindow here and is only attached on the new
    // SurfaceView's later callback. Keep the original World in place.
    try {
        const auto actual=exactJournal(h->world);
        if(!actual.empty()&&actual==h->fallback_journal) {
            h->renderer=std::move(h->fallback_renderer);
            h->renderer->setPaused(!h->playing);
            h->scene_queued=false;
            h->fallback_journal.clear();
            return JNI_TRUE;
        }
    }catch(...){}
    h->fallback_renderer.reset();
    h->fallback_journal.clear();
    h->renderer->setPaused(!h->playing);
    return JNI_FALSE;
}

extern "C" JNIEXPORT void JNICALL APP(pause)(JNIEnv*,jclass,jlong key,jboolean stopped) {
    if (auto* h=host(key)) {
        h->playing=!stopped;
        if (stopped && h->surface) {
            const auto [w,ht]=pane(h->w,h->h);
            (void)ab_android_action(h->world,w,ht,5,0,0,0);
        }
        h->renderer->setPaused(stopped);
    }
}

extern "C" JNIEXPORT jboolean JNICALL APP(frame)(JNIEnv*,jclass,jlong key) {
    auto* h=host(key);
    if (!h || !h->playing || !h->surface) return JNI_FALSE;
    const auto [w,ht]=pane(h->w,h->h);
    const auto n=h->gallery_pose>=0
        ?ab_android_gallery_frame(w,ht,static_cast<uint32_t>(h->gallery_pose),h->floats.data(),h->flags.data(),kMaxQuads)
        :ab_android_frame(h->world,w,ht,h->floats.data(),h->flags.data(),kMaxQuads);
    if (!n || n>kMaxQuads) return JNI_FALSE;
    const int16_t missing=-1;
    const uint8_t darkness=0;
    // Carry the complete already painter-ordered packet in the general 16k
    // background stream. The stock foreground cosmetic/HUD quota is smaller
    // and would truncate a top-down world's terrain and its trailing HUD.
    (void)h->renderer->renderFrame(1,1,&missing,1,&darkness,1,0,0,1,w,ht,
        0xff151725,0xff202839,1,h->floats.data(),h->flags.data(),static_cast<int32_t>(n),nullptr,nullptr,0,false,false);
    uint64_t proof[4]{};
    h->renderer->proofSnapshot(proof);
    return proof[0] != 0 && proof[1] != 0 && proof[2] != 0 && proof[3] != 0;
}

extern "C" JNIEXPORT jint JNICALL APP(action)(JNIEnv*,jclass,jlong key,jint operation,jfloat x,jfloat y,jfloat value) {
    auto* h=host(key);
    if (!h || !h->playing || !h->surface || h->gallery_pose>=0 || h->fallback_renderer || operation<0) return 0;
    const auto [w,ht]=pane(h->w,h->h);
    return ab_android_action(h->world,w,ht,static_cast<uint32_t>(operation),
        x*w/static_cast<float>(h->w),y*ht/static_cast<float>(h->h),value);
}


extern "C" JNIEXPORT jbyteArray JNICALL APP(snapshot)(JNIEnv* env,jclass,jlong key) {
    auto* h=host(key);
    if (!h) return nullptr;
    try {
        const size_t size=ab_android_save(h->world,nullptr,0);
        if (size<32 || size>kMaxJournal) return nullptr;
        std::vector<uint8_t> bytes(size);
        if (ab_android_save(h->world,bytes.data(),size)!=size) return nullptr;
        auto out=env->NewByteArray(static_cast<jsize>(size));
        if (!out) return nullptr;
        env->SetByteArrayRegion(out,0,static_cast<jsize>(size),reinterpret_cast<const jbyte*>(bytes.data()));
        return env->ExceptionCheck() ? nullptr : out;
    } catch (...) { return nullptr; }
}

extern "C" JNIEXPORT jint JNICALL APP(newWorld)(JNIEnv*,jclass,jlong key,jlong seed,jint preset,jboolean ecology,jint side) {
    auto* h=host(key);
    // Negative jint values are status codes; nonnegative values are admitted counts.
    constexpr jint rejected=-1, atlas_failed=-2, unavailable=-3;
    if (!h || !h->renderer || h->gallery_pose>=0 || h->fallback_renderer) return unavailable;
    // Rust validates encoded ruleset/preset combinations, including starter IDs.
    if (preset<0) return rejected;
    try {
        std::unique_ptr<AppWorld,decltype(&ab_android_destroy)> candidate(
            ab_android_create_sized(static_cast<uint64_t>(seed),static_cast<uint32_t>(preset),
                ecology==JNI_TRUE,static_cast<uint32_t>(side)),ab_android_destroy);
        if (!candidate) return rejected;
        try {
            if (!uploadAtlas(*h->renderer,candidate.get())) return atlas_failed;
        } catch (...) { return atlas_failed; }
        const auto admitted=ab_android_population_count(candidate.get());
        ab_android_destroy(h->world);
        h->world=candidate.release();
        ab_android_scene_ready(h->world,h->scene_ready);
        return static_cast<jint>(admitted);
    } catch (...) { return rejected; }
}

extern "C" JNIEXPORT jboolean JNICALL APP(restore)(JNIEnv* env,jclass,jlong key,jbyteArray source) {
    auto* h=host(key);
    if (!h || h->gallery_pose>=0 || h->fallback_renderer || !source) return JNI_FALSE;
    try {
        const jsize size=env->GetArrayLength(source);
        if (size<32 || static_cast<size_t>(size)>kMaxJournal) return JNI_FALSE;
        std::vector<uint8_t> bytes(static_cast<size_t>(size));
        env->GetByteArrayRegion(source,0,size,reinterpret_cast<jbyte*>(bytes.data()));
        if (env->ExceptionCheck()) return JNI_FALSE;
        std::unique_ptr<AppWorld,decltype(&ab_android_destroy)> candidate(ab_android_reopen(bytes.data(),bytes.size()),ab_android_destroy);
        if (!candidate || !uploadAtlas(*h->renderer,candidate.get())) return JNI_FALSE;
        ab_android_destroy(h->world);
        h->world=candidate.release();
        ab_android_scene_ready(h->world,h->scene_ready);
        return JNI_TRUE;
    } catch (...) { return JNI_FALSE; }
}


extern "C" JNIEXPORT jbyteArray JNICALL APP(localCheckpoint)(JNIEnv* env,jclass,jlong key,jbyteArray imported) {
    auto* h=host(key);
    if (!h || h->gallery_pose>=0 || h->fallback_renderer) return nullptr;
    try {
        AppWorld* source=h->world;
        if(imported) {
            // Only a completed native replay may seed a NEW slot. Never use the
            // running world if validation was cancelled or normalized the file.
            source=h->pending_local.get();
            const auto len=env->GetArrayLength(imported);
            if(!source || len<32 || static_cast<size_t>(len)>kMaxJournal)return nullptr;
            const size_t size=static_cast<size_t>(len);
            if(ab_android_save(source,nullptr,0)!=size)return nullptr;
            std::vector<uint8_t> original(size), canonical(size);
            env->GetByteArrayRegion(imported,0,len,reinterpret_cast<jbyte*>(original.data()));
            if(env->ExceptionCheck() || std::memcmp(original.data(),"ABJF",4)!=0 ||
               ab_android_save(source,canonical.data(),size)!=size || original!=canonical)
                return nullptr;
        }
        const size_t n=ab_android_prepare_checkpoint(source);
        if(n<12 || n>kMaxAfp1)return nullptr;
        std::vector<uint8_t> body(n);
        if(ab_android_take_checkpoint(source,body.data(),n)!=n ||
           !(validCheckpoint(body.data(),n,true)||validCheckpoint(body.data(),n,false)))return nullptr;
        auto out=env->NewByteArray(static_cast<jsize>(n));
        if(!out)return nullptr;
        env->SetByteArrayRegion(out,0,static_cast<jsize>(n),reinterpret_cast<const jbyte*>(body.data()));
        return env->ExceptionCheck()?nullptr:out;
    } catch(...) {return nullptr;}
}

// Copy on the owner while the Rust Arc is alive. The immutable base is
// omitted if this slot already has that exact generation.
extern "C" JNIEXPORT jobjectArray JNICALL APP(capturePrivate)(
    JNIEnv* env,jclass,jlong key,jboolean enroll,jlong previous) {
    auto* h=host(key);
    if(!h||h->gallery_pose>=0||h->fallback_renderer)return nullptr;
    auto bytes=env->FindClass("[B");
    if(!bytes)return nullptr;
    auto pair=env->NewObjectArray(2,bytes,nullptr);
    if(!pair)return nullptr;
    struct Copy { JNIEnv* env; jobjectArray result; } copy{env,pair};
    const bool ok=ab_android_rolling_capture(h->world,enroll==JNI_TRUE,previous,&copy,[](
            void* ctx,const uint8_t* base,size_t n,const uint8_t* tail,size_t m){
        if((n&&(!base||n<44||n>kMaxAfp1))||!tail||m<52||m>kMaxTail)return false;
        auto& to=*static_cast<Copy*>(ctx);
        for(int i=0;i<2;i++){
            if(!i&&!n)continue;
            auto length=static_cast<jsize>(i?m:n);
            auto dst=to.env->NewByteArray(length);
            if(!dst)return false;
            to.env->SetByteArrayRegion(dst,0,length,reinterpret_cast<const jbyte*>(i?tail:base));
            if(to.env->ExceptionCheck())return false;
            to.env->SetObjectArrayElement(to.result,i,dst);
            if(to.env->ExceptionCheck())return false;
        }
        return true;
    });
    return ok?pair:nullptr;
}

// Only authenticated, slot-bound private shelf records reach this path.
extern "C" JNIEXPORT jboolean JNICALL APP(preparePrivate)(
    JNIEnv* env,jclass,jlong key,jbyteArray base,jbyteArray tail) {
    auto* h=host(key);
    if(!h)return JNI_FALSE;
    h->pending_local.reset();
    if(h->gallery_pose>=0||h->fallback_renderer||!base||!tail)return JNI_FALSE;
    try{
        const auto n=env->GetArrayLength(base),m=env->GetArrayLength(tail);
        if(n<44||static_cast<size_t>(n)>kMaxAfp1||m<52||static_cast<size_t>(m)>kMaxTail)
            return JNI_FALSE;
        std::vector<uint8_t> body(static_cast<size_t>(n)),suffix(static_cast<size_t>(m));
        env->GetByteArrayRegion(base,0,n,reinterpret_cast<jbyte*>(body.data()));
        if(env->ExceptionCheck())return JNI_FALSE;
        env->GetByteArrayRegion(tail,0,m,reinterpret_cast<jbyte*>(suffix.data()));
        if(env->ExceptionCheck())return JNI_FALSE;
        h->pending_local.reset(ab_android_reopen_rolling(body.data(),body.size(),suffix.data(),suffix.size()));
        return h->pending_local?JNI_TRUE:JNI_FALSE;
    }catch(...){return JNI_FALSE;}
}

// Private WorldActivity caller only supplies bytes after LocalCheckpointStore
// has bound them to the exact app-private ABJ slot. Do not expose to import.
extern "C" JNIEXPORT jboolean JNICALL APP(prepareLocalCheckpoint)(
    JNIEnv* env,jclass,jlong key,jbyteArray journal,jbyteArray payload) {
    auto* h=host(key);
    if(!h)return JNI_FALSE;
    h->pending_local.reset();
    if(h->gallery_pose>=0 || h->fallback_renderer || !journal || !payload)return JNI_FALSE;
    try {
        const auto journal_n=env->GetArrayLength(journal), payload_n=env->GetArrayLength(payload);
        if(journal_n<32 || static_cast<size_t>(journal_n)>kMaxJournal || payload_n<12 ||
            static_cast<size_t>(payload_n)>kMaxAfp1)return JNI_FALSE;
        std::vector<uint8_t> abj(static_cast<size_t>(journal_n));
        env->GetByteArrayRegion(journal,0,journal_n,reinterpret_cast<jbyte*>(abj.data()));
        if(env->ExceptionCheck())return JNI_FALSE;
        const bool frontier=std::memcmp(abj.data(),"ABJF",4)==0;
        if(!frontier && std::memcmp(abj.data(),"ABJ1",4)!=0 && std::memcmp(abj.data(),"ABJ2",4)!=0)
            return JNI_FALSE;
        // Reject a cross-format or oversized body before allocating its copy.
        uint8_t prefix[4];
        env->GetByteArrayRegion(payload,0,4,reinterpret_cast<jbyte*>(prefix));
        if(env->ExceptionCheck() || !validCheckpoint(prefix,static_cast<size_t>(payload_n),frontier))
            return JNI_FALSE;
        std::vector<uint8_t> body(static_cast<size_t>(payload_n));
        env->GetByteArrayRegion(payload,0,payload_n,reinterpret_cast<jbyte*>(body.data()));
        if(env->ExceptionCheck())return JNI_FALSE;
        h->pending_local.reset(ab_android_reopen_local(abj.data(),abj.size(),body.data(),body.size()));
        return h->pending_local?JNI_TRUE:JNI_FALSE;
    } catch(...) {return JNI_FALSE;}
}

// The private shelf needs the same final lifecycle veto on the slower
// legacy replay fallback. Other synchronous import entry points are unchanged.
extern "C" JNIEXPORT jboolean JNICALL APP(prepareJournalRestore)(
    JNIEnv* env,jclass,jlong key,jbyteArray journal) {
    auto* h=host(key);
    if(!h || h->gallery_pose>=0 || h->fallback_renderer || !journal)return JNI_FALSE;
    h->pending_local.reset();
    try {
        const auto n=env->GetArrayLength(journal);
        if(n<32 || static_cast<size_t>(n)>kMaxJournal)return JNI_FALSE;
        std::vector<uint8_t> bytes(static_cast<size_t>(n));
        env->GetByteArrayRegion(journal,0,n,reinterpret_cast<jbyte*>(bytes.data()));
        if(env->ExceptionCheck())return JNI_FALSE;
        h->pending_local.reset(ab_android_reopen(bytes.data(),bytes.size()));
        return h->pending_local?JNI_TRUE:JNI_FALSE;
    } catch(...) {return JNI_FALSE;}
}

extern "C" JNIEXPORT jboolean JNICALL APP(finishLocalCheckpoint)(
    JNIEnv*,jclass,jlong key,jboolean commit) {
    auto* h=host(key);
    if(!h)return JNI_FALSE;
    auto candidate=std::move(h->pending_local);
    if(commit!=JNI_TRUE || !candidate || h->gallery_pose>=0 || h->fallback_renderer)return JNI_FALSE;
    try {
        if(!uploadAtlas(*h->renderer,candidate.get()))return JNI_FALSE;
        ab_android_destroy(h->world);
        h->world=candidate.release();
        ab_android_scene_ready(h->world,h->scene_ready);
        return JNI_TRUE;
    } catch(...) {return JNI_FALSE;}
}

extern "C" JNIEXPORT jint JNICALL APP(populationCount)(JNIEnv*,jclass,jlong key) {
    auto* h=host(key);
    return h?static_cast<jint>(ab_android_population_count(h->world)):0;
}

extern "C" JNIEXPORT jfloatArray JNICALL APP(cue)(JNIEnv* env,jclass,jlong key,jboolean allow) {
    auto* h=host(key);
    if (!h) return nullptr;
    if (allow!=JNI_TRUE) { (void)ab_android_cue(h->world,nullptr,0); return nullptr; }
    try {
        auto& pcm=h->cue_buffer;
        if (pcm.empty()) pcm.resize(kCueFloats);
        if (ab_android_cue(h->world,pcm.data(),pcm.size())!=pcm.size()) return nullptr;
        auto result=env->NewFloatArray(static_cast<jsize>(pcm.size()));
        if (!result) return nullptr;
        env->SetFloatArrayRegion(result,0,static_cast<jsize>(pcm.size()),pcm.data());
        return env->ExceptionCheck()?nullptr:result;
    } catch (...) { return nullptr; }
}


extern "C" JNIEXPORT jlongArray JNICALL APP(rendererDiagnostics)(JNIEnv* env,jclass,jlong key) {
    auto* h=host(key);
    if (!h) return nullptr;
    uint64_t proof[4]{};
    h->renderer->proofSnapshot(proof);
    jlong out[]{static_cast<jlong>(proof[0]),static_cast<jlong>(proof[1]),static_cast<jlong>(proof[2]),
        static_cast<jlong>(proof[3]),static_cast<jlong>(ab_android_tick(h->world)),h->surface?1:0};
    auto report=env->NewLongArray(sizeof(out)/sizeof(out[0]));
    if (!report) return nullptr;
    env->SetLongArrayRegion(report,0,sizeof(out)/sizeof(out[0]),out);
    return env->ExceptionCheck()?nullptr:report;
}

extern "C" JNIEXPORT jintArray JNICALL APP(rehearse)(JNIEnv* env,jclass) {
    uint32_t counters[4]{};
    if (!ab_android_rehearse(counters,4)) return nullptr;
    const jint out[]{static_cast<jint>(counters[0]),static_cast<jint>(counters[1]),
        static_cast<jint>(counters[2]),static_cast<jint>(counters[3])};
    const auto array=env->NewIntArray(4);
    if(!array)return nullptr;
    env->SetIntArrayRegion(array,0,4,out);
    return env->ExceptionCheck()?nullptr:array;
}


extern "C" JNIEXPORT jbyteArray JNICALL APP(prepareExport)(JNIEnv* env,jclass,jlong key,jint kind) {
    auto* h=host(key);
    if(!h||kind<0||kind==3||kind>20)return nullptr;
    if(kind>=4&&(!h->playing||!h->surface||h->gallery_pose>=0||h->fallback_renderer))return nullptr;
    try {
        const size_t n=ab_android_prepare_export(h->world,static_cast<uint32_t>(kind));
        // 9 and 10 are private household and exchange snapshots. Keep existing
        // text kinds limited to 32 KiB and the global transfer cap at 2 MiB.
        const size_t limit = (kind==18||kind==19) ? 16u+256u*256u :
            ((kind>=4&&kind<=8)||(kind>=10&&kind!=16&&kind!=20) ? 32u*1024u : 2u*1024u*1024u);
        if(n==0||n>limit||(kind==2&&n!=228))return nullptr;
        std::vector<uint8_t> data(n);
        if(ab_android_take_export(h->world,data.data(),n)!=n)return nullptr;
        auto array=env->NewByteArray(static_cast<jsize>(n));
        if(!array)return nullptr;
        env->SetByteArrayRegion(array,0,static_cast<jsize>(n),reinterpret_cast<const jbyte*>(data.data()));
        return env->ExceptionCheck()?nullptr:array;
    } catch (...) { return nullptr; }
}

extern "C" JNIEXPORT jint JNICALL APP(inspectedTile)(JNIEnv*,jclass,jlong key) {
    auto* h=host(key);
    return h?static_cast<jint>(ab_android_inspection(h->world)):0;
}

extern "C" JNIEXPORT jboolean JNICALL APP(importEth1)(JNIEnv* env,jclass,jlong key,jint tile,jbyteArray source) {
    auto* h=host(key);
    if(!h||h->gallery_pose>=0||h->fallback_renderer||tile<=0||!source||env->GetArrayLength(source)!=228)return JNI_FALSE;
    uint8_t card[228]{};
    env->GetByteArrayRegion(source,0,228,reinterpret_cast<jbyte*>(card));
    if(env->ExceptionCheck())return JNI_FALSE;
    return ab_android_import_eth1(h->world,static_cast<uint32_t>(tile),card,sizeof(card));
}


extern "C" JNIEXPORT jbyteArray JNICALL APP(inspectorReport)(JNIEnv* env,jclass,jlong key,jint token) {
    auto* h=host(key);
    if(!h||token<=0)return nullptr;
    uint8_t data[4096]{};
    const size_t size=ab_android_inspector(h->world,static_cast<uint32_t>(token),data,sizeof(data));
    if(!size||size>sizeof(data))return nullptr;
    auto result=env->NewByteArray(static_cast<jsize>(size));
    if(!result)return nullptr;
    env->SetByteArrayRegion(result,0,static_cast<jsize>(size),reinterpret_cast<const jbyte*>(data));
    return env->ExceptionCheck()?nullptr:result;
}


extern "C" JNIEXPORT jbyteArray JNICALL APP(surveyReport)(
    JNIEnv* env,jclass,jlong key,jint token,jlong request,jlong revision,jint generation,jboolean begin
) {
    auto* h=host(key);
    if(!h||!h->playing||!h->surface||h->gallery_pose>=0||h->fallback_renderer
        ||token<=0||request<=0||revision<0||generation<=0)return nullptr;
    uint8_t data[768]{};
    const size_t size=ab_android_survey(h->world,static_cast<uint32_t>(token),
        static_cast<uint64_t>(request),static_cast<uint64_t>(revision),static_cast<uint64_t>(generation),
        begin==JNI_TRUE,data,sizeof(data));
    if(!size||size>sizeof(data))return nullptr;
    auto result=env->NewByteArray(static_cast<jsize>(size));
    if(!result)return nullptr;
    env->SetByteArrayRegion(result,0,static_cast<jsize>(size),reinterpret_cast<const jbyte*>(data));
    return env->ExceptionCheck()?nullptr:result;
}

extern "C" JNIEXPORT jboolean JNICALL APP(specimenStudio)(JNIEnv*,jclass,jlong key,jint pose) {
    auto* h=host(key);
    if(!h||pose< -2||pose>3||(!h->surface&&pose>=0)||!h->playing)return JNI_FALSE;
    try {
        if(pose==-2) {
            if(h->gallery_pose<0||h->fallback_renderer)return JNI_FALSE;
            auto bytes=exactJournal(h->world);
            auto fresh=std::make_unique<Renderer>();
            if(bytes.empty()||!initialWorldAssets(*fresh,h->world))return JNI_FALSE;
            h->fallback_journal=std::move(bytes);
            h->fallback_renderer=std::move(fresh);
            h->gallery_pose=-1;
            setSceneReady(*h,false);
            h->renderer->setPaused(true);
            return JNI_TRUE;
        }
        if(pose>=0&&!h->scene_queued) {
            constexpr size_t bytes=512u*512u*4u;
            std::vector<uint8_t> rgba(bytes);
            if(ab_android_gallery_atlas(rgba.data(),bytes)!=bytes||
                !h->renderer->uploadSceneAtlas(rgba.data(),static_cast<int32_t>(bytes)))return JNI_FALSE;
            h->scene_queued=true;
        }
        uint64_t proof[4]{};
        h->renderer->proofSnapshot(proof);
        if(pose==-1) {
            // Only a current gallery epoch may prove the already queued page.
            setSceneReady(*h,h->surface&&h->gallery_pose>=0&&h->scene_queued&&
                proof[0]!=0&&proof[2]!=0&&proof[3]>h->gallery_start_count);
        }else {
            h->gallery_start_count=proof[3];
            setSceneReady(*h,false);
        }
        h->gallery_pose=pose;
        // Revoke previous frame proof before changing interpretation of the same
        // Surface. The stock worker checks all pending atlas uploads before it
        // will submit any frame in the new epoch.
        h->renderer->setPaused(true);
        h->renderer->setPaused(false);
        return JNI_TRUE;
    }catch(...){return JNI_FALSE;}
}

extern "C" JNIEXPORT jlong JNICALL APP(ambienceTicket)(JNIEnv*,jclass,jlong key) {
    auto* h=host(key);
    if(!h||!h->playing||!h->surface||h->gallery_pose>=0||h->fallback_renderer)return 0;
    return static_cast<jlong>(ab_android_ambience_ticket(h->world));
}

extern "C" JNIEXPORT jfloatArray JNICALL APP(ambiencePcm)(JNIEnv* env,jclass,jlong ticket) {
    if(!ticket)return nullptr;
    try {
        constexpr size_t count=8u*4096u*2u;
        std::vector<float> pcm(count);
        if(ab_android_ambience_pcm(static_cast<uint64_t>(ticket),pcm.data(),count)!=count)return nullptr;
        auto out=env->NewFloatArray(static_cast<jsize>(count));
        if(!out)return nullptr;
        env->SetFloatArrayRegion(out,0,static_cast<jsize>(count),pcm.data());
        return env->ExceptionCheck()?nullptr:out;
    }catch(...){return nullptr;}
}

extern "C" JNIEXPORT jboolean JNICALL APP(scoreObserve)(JNIEnv*,jclass,jlong key,jlong ticket) {
    auto* h=host(key);
    return h&&h->playing&&h->surface&&h->gallery_pose<0&&!h->fallback_renderer&&ticket&&
        ab_android_score_observe(h->world,static_cast<uint64_t>(ticket));
}

extern "C" JNIEXPORT jboolean JNICALL APP(scorePcm)(JNIEnv* env,jclass,jlong ticket,jfloatArray output) {
    constexpr jsize count=8192;
    if(!ticket||!output||env->GetArrayLength(output)!=count)return JNI_FALSE;
    float pcm[count];
    if(!ab_android_score_pcm(static_cast<uint64_t>(ticket),pcm,count))return JNI_FALSE;
    env->SetFloatArrayRegion(output,0,count,pcm);
    return !env->ExceptionCheck();
}

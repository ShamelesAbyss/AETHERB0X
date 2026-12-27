cmake_minimum_required(VERSION 3.22)
project(eidolith_aion_vk_probe LANGUAGES CXX)

set(EIDOLITH_ROOT "${CMAKE_CURRENT_SOURCE_DIR}/../..")
set(EIDOLITH_FFI_LIB "${EIDOLITH_ROOT}/engine/eidolith-ffi/target/release/libeidolith_ffi.a"
    CACHE FILEPATH "Path to libeidolith_ffi.a or eidolith_ffi.lib")

add_executable(lumen_aion_vk_probe lumen_aion_vk_probe.cpp)
target_compile_features(lumen_aion_vk_probe PRIVATE cxx_std_17)
target_include_directories(lumen_aion_vk_probe PRIVATE
    "${EIDOLITH_ROOT}/native/lumen"
    "${EIDOLITH_ROOT}/engine/eidolith-ffi/include"
)
if(MSVC)
    target_compile_options(lumen_aion_vk_probe PRIVATE /W4 /WX /UNDEBUG)
    target_link_libraries(lumen_aion_vk_probe PRIVATE "${EIDOLITH_FFI_LIB}" ws2_32 userenv ntdll bcrypt synchronization)
else()
    target_compile_options(lumen_aion_vk_probe PRIVATE -Wall -Wextra -Werror -Wno-missing-field-initializers)
    target_link_libraries(lumen_aion_vk_probe PRIVATE "${EIDOLITH_FFI_LIB}" vulkan pthread dl m)
endif()

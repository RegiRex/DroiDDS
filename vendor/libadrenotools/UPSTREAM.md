# libadrenotools in DroiDDS

FableOne: The part of libadrenotools that loads a Vulkan driver the owner
supplies (a Turnip build, say) instead of the one the device came with.

- Source: <https://github.com/bylaws/libadrenotools>, commit
  `8fae8ce254dfc1344527e05301e43f37dea2df80` (2024-09-10).
- `lib/linkernsbypass`: <https://github.com/bylaws/liblinkernsbypass>, commit
  `aa3975893d83ef1bc84c321ec60c65fbf1287887`.
- Both are BSD-2-Clause; their `LICENSE` files are kept beside the code.

Taken: `include/adrenotools/{driver.h,priv.h}`, `src/driver.cpp`,
`src/hook/{hook_impl.cpp,hook_impl.h,hook_impl_params.h,main_hook.c}` and
`lib/linkernsbypass`.

Left out: the BCn texture patcher, the file-redirect and GSL-allocation hooks,
the GPU memory import and turbo calls, the CMake files, and `src/hook/kgsl.h`,
a kernel header under GPL-2.0 with the syscall note. The places this
changed a file are marked `FableOne:`. `android/build.sh` compiles the rest.

Changed (FableOne, 2026-12-17): when a custom driver was asked for and the
hook cannot load it, upstream quietly loads the device's own driver instead.
DroiDDS refuses then, keeps the reason, and adds
`adrenotools_custom_driver_status` so the app can tell whether the chosen
driver was really the one loaded.

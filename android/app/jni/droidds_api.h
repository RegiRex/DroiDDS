#ifndef DROIDDS_API_H
#define DROIDDS_API_H

/* CodexAstraUlt: Persistent generic-title ABI. A token names one generation on
 * its creating worker, never a raw pointer. Every operation uses that worker.
 * FableOne: What crates/droidds-title-player exports, as C. Opening a game
 * takes its file and the code recompiled for it on this device; the manifest
 * and installed-library form is gone. */
#include <stddef.h>
#include <stdint.h>

#define DDS_TITLE_TOP_BYTES (400U * 240U * 4U)
#define DDS_TITLE_BOTTOM_BYTES (320U * 240U * 4U)
#define DDS_TITLE_PCM_FRAMES 4096U
#define DDS_TITLE_METRICS 5U
#define DDS_TITLE_READY_TOP 1U
#define DDS_TITLE_READY_BOTTOM 2U

/* CodexAstraUlt: Preserve software=0 and Vulkan automatic=1 in the existing
 * open ABI; explicit vertex policies are chosen before renderer initialization. */
#define DDS_TITLE_RENDERER_SOFTWARE 0U
#define DDS_TITLE_RENDERER_VULKAN_AUTOMATIC 1U
#define DDS_TITLE_RENDERER_VULKAN_CPU 2U
#define DDS_TITLE_RENDERER_VULKAN_GPU 3U

/* CodexAstraUlt: u64 fields match Rust repr(C). PCM counts are stereo frames;
 * ready_mask describes independent optional screen updates, including no frame
 * on a cooperative yield. Cycles/frames are cumulative guest observations. */
typedef struct DdsTitleMetrics {
    uint64_t frames;
    uint64_t cycles;
    uint64_t pcm_frames;
    uint64_t exited;
    uint64_t ready_mask;
} DdsTitleMetrics;

/* FableOne: How a recompile is going. The worker writes done and total; the
 * other side reads them and sets cancel to stop the work. Each field is
 * read and written atomically on both sides. */
typedef struct DdsRecompileProgress {
    uint32_t done;
    uint32_t total;
    uint32_t cancel;
} DdsRecompileProgress;

/* FableOne: Every char * result is owned UTF-8 JSON, freed exactly once with
 * droidds_title_free. Paths are absolute. */
char *droidds_game_inspect(const char *input);
char *droidds_game_recompile(const char *input, const char *output, uint32_t threads,
    const DdsRecompileProgress *progress);
/* FableOne: code may be null, which runs everything in the interpreter.
 * hardware is one DDS_TITLE_RENDERER value. The token is zero unless the
 * open succeeded. */
char *droidds_game_open(const char *input, const char *code, const char *data_directory,
    uint32_t hardware, uint64_t *opened_token);
/* FableOne: The GPU driver for games opened from now on: the
 * vkGetInstanceProcAddr of a Vulkan library that stays loaded, or NULL for
 * the driver the device came with. Call it while no game is open. */
void droidds_vulkan_loader(const void *get_instance_proc_addr);
char *droidds_title_report(uint64_t token);
void droidds_title_free(char *report);
int32_t droidds_title_pause(uint64_t token);
int32_t droidds_title_resume(uint64_t token);
int32_t droidds_title_close(uint64_t token);

/* CodexAstraUlt: 0 means a completed bounded slice, -2 a recoverable paused
 * rejection, and -1 failure. Shapes are checked before advancing or writing;
 * RGBA lengths are bytes and PCM lengths are individual interleaved i16 samples.
 * All output buffers are required, mutually disjoint and valid for this call.
 * Axes must be finite within [-1,1]; touched coordinates use guest pixels. */
int32_t droidds_title_slice(uint64_t token, uint32_t buttons,
    float circle_x, float circle_y, float c_stick_x, float c_stick_y,
    int32_t touch_x, int32_t touch_y, uint32_t touched,
    uint8_t *top_rgba, size_t top_bytes, uint8_t *bottom_rgba, size_t bottom_bytes,
    int16_t *pcm, size_t pcm_samples, DdsTitleMetrics *metrics);

#endif

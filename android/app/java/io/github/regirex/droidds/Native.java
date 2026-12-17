package io.github.regirex.droidds;

/** FableOne: The calls into the native library: say what a game file is,
 * recompile it, and run it. Results that are bytes are UTF-8 JSON. A session
 * token belongs to the thread that opened it; every call with it goes there. */
final class Native {
    private Native() { }
    static void load() { System.loadLibrary("droidds_jni"); }

    static native byte[] inspect(String input);

    /** FableOne: A recompile's progress lives in native memory so the worker
     * and whoever watches it share it without locks. Free it once the
     * recompile call has returned. */
    static native long progressNew();
    static native void progressRead(long progress, int[] doneAndTotal);
    static native void progressCancel(long progress);
    static native void progressFree(long progress);
    static native byte[] recompile(String input, String output, int threads, long progress);

    /** FableOne: Chooses the GPU driver for games opened from now on: the
     * file named library in folder, a path inside the app's private storage
     * that ends with a slash, loaded with the hook libraries in hooks, the
     * app's native library folder. All null goes back to the device's own
     * driver. Returns null, or why the driver could not be loaded. */
    static native String driver(String hooks, String folder, String library);

    /** FableOne: After a game opened with a driver package chosen: null when
     * that package is the driver it is drawn with, else why it is not. Only
     * meaningful once driver() loaded a package. */
    static native String driverCheck();

    /** FableOne: code is null to run everything in the interpreter. */
    static native byte[] open(String input, String code, String saves, int vertexPolicy, long[] openedToken);
    static native int slice(long token, int buttons, float circleX, float circleY,
            float cStickX, float cStickY, int touchX, int touchY, boolean touched,
            int[] top, int[] bottom, short[] pcm, long[] metrics);
    static native void pause(long token, boolean paused);
    static native byte[] report(long token);
    static native void close(long token);
}

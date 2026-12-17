package io.github.regirex.droidds;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.content.pm.PackageManager;
import android.net.Uri;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.lang.ref.WeakReference;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.Date;
import java.util.Locale;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicBoolean;
import java.util.concurrent.atomic.AtomicLong;

/** CodexAstraUlt: Import, native ownership and audio run off the UI thread.
 * Activity replacement reattaches to the same controller; private saves and
 * imports survive stop, error and process restart without automatic deletion. */
final class GameController {
    interface Observer {
        void state(Snapshot snapshot);
        void reset();
        void pixels(int[] top, int[] bottom, int mask, long sequence);
    }
    /** FableOne: What the game screen shows about the session. */
    static final class Snapshot {
        final String message;
        final boolean busy, running, paused, canExport;
        Snapshot(String message, boolean busy, boolean running, boolean paused, boolean canExport) {
            this.message = message; this.busy = busy; this.running = running;
            this.paused = paused; this.canExport = canExport;
        }
    }
    private static final long FRAME_NANOS = Math.round(4_481_136.0 / 268_111_856.0 * 1_000_000_000.0);
    private static GameController instance;
    private final Context application;
    private final File privateRoot, reportFile;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ScheduledExecutorService worker = Executors.newSingleThreadScheduledExecutor(
            task -> new Thread(task, "droidds-title"));
    private final TitleInput input = new TitleInput();
    private final TitleLoop loop = new TitleLoop();
    // CodexAstraUlt: UI boundaries and worker aggregates share a tiny locked
    // counter set; no timer, trace history or extra work thread is introduced.
    private final TitleTiming timing = new TitleTiming();
    private final AtomicLong generation = new AtomicLong();
    private final AtomicLong lifecycle = new AtomicLong();
    private final AtomicBoolean deliveryPending = new AtomicBoolean();
    private final AtomicBoolean progressPending = new AtomicBoolean();
    private final Object presentationLock = new Object();
    private WeakReference<Observer> observer = new WeakReference<>(null);
    // CodexAstraUlt: These UI fields change only on Android's main thread.
    private String message = "Ready.";
    private boolean busy, running;
    // CodexAstraUlt: UI publication retains the choices latched before open;
    // immutable references pass to the worker without mutable cross-thread state.
    // FableOne: the game the session is for, as the library handed it over
    private String programId = "", label = "";
    private volatile boolean foreground, userPaused, stopRequested;
    private long token, frames, slices, cycles, presented, nextStatus, inputOverflowStart;
    private int pendingPlanes, cachedPlanes;
    private boolean paused = true, closing, frameInProgress;
    // CodexAstraUlt: The worker retains the exact choice captured before open.
    private TitleLaunchOptions sessionOptions = new TitleLaunchOptions(true, TitleLaunchOptions.AUTOMATIC);
    // FableOne: the name of the GPU driver this session is drawn with.
    private String driver = "system";
    private TitleAudio audio;
    private FramePacer pacer;
    // CodexAstraUlt: Query this installed frontend once during configuration;
    // matching game/native hashes alone cannot identify its APK version.
    private JSONObject appIdentity;
    private TitleInput.Sample currentInput = new TitleInput.Sample(0, 0, 0, false, 0, 0, 0, 0);
    private final int[] top = new int[400 * 240], bottom = new int[320 * 240];
    private final int[] displayedTop = new int[400 * 240], displayedBottom = new int[320 * 240];
    private final short[] pcm = new short[8192];
    private final long[] metrics = new long[5];

    private GameController(Context context) throws IOException, JSONException {
        application = context.getApplicationContext();
        // CodexAstraUlt: Android may expose its own private directory through a
        // platform symlink; resolve that trusted root before checking children.
        privateRoot = application.getFilesDir().getCanonicalFile();
        reportFile = new File(privateRoot, "latest-report.json");
        appIdentity = installedAppIdentity();
    }

    static synchronized GameController get(Context context) throws IOException, JSONException {
        if (instance == null) instance = new GameController(context);
        return instance;
    }

    private static byte[] read(InputStream source, int limit) throws IOException {
        ByteArrayOutputStream output = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        int count;
        while ((count = source.read(buffer)) != -1) {
            if (count == 0) continue;
            if (output.size() > limit - count) throw new IOException("File exceeds its supported size");
            output.write(buffer, 0, count);
        }
        return output.toByteArray();
    }

    private static JSONObject json(byte[] bytes) throws JSONException {
        if (bytes == null || bytes.length == 0 || bytes.length > Storage.REPORT_LIMIT) {
            throw new JSONException("Missing or oversized native report");
        }
        return new JSONObject(new String(bytes, StandardCharsets.UTF_8));
    }

    void observe(Observer target) {
        observer = new WeakReference<>(target); notifyObserver();
        target.reset();
        // CodexAstraUlt: A recreated paused view can display the last real
        // guest planes without advancing the guest or inventing a new frame.
        synchronized (presentationLock) {
            if (cachedPlanes != 0) target.pixels(displayedTop, displayedBottom, cachedPlanes, Math.max(1, presented));
        }
    }
    void removeObserver(Observer target) { if (observer.get() == target) observer.clear(); }
    private void notifyObserver() {
        Observer target = observer.get();
        if (target != null) target.state(new Snapshot(message, busy, running, userPaused, reportFile.isFile() && !busy));
    }

    // CodexAstraUlt: Both included original fixtures and picker documents use
    // the exact same private-copy transaction; asset origin grants no bypass.
    boolean running() { return running; }

    /** FableOne: Starts a game from the library: its file where the owner
     * keeps it, the code recompiled for it (null runs the interpreter), and
     * its own save folder. */
    void start(String romPath, String codePath, String gameProgramId, String gameLabel, int vertexPolicy,
            String driverPath) {
        if (busy || running) return;
        final TitleLaunchOptions options;
        final String savesPath;
        try {
            options = new TitleLaunchOptions(codePath != null, vertexPolicy);
            savesPath = Storage.saves(application, gameProgramId).getPath();
        } catch (IllegalArgumentException | IOException failure) {
            message = "This game could not be started: " + safeMessage(failure); notifyObserver(); return;
        }
        programId = gameProgramId; label = gameLabel;
        final long id = generation.incrementAndGet();
        final String inputPath = romPath;
        busy = true; running = true; userPaused = false; stopRequested = false;
        timing.reset(foreground);
        // CodexAstraUlt: Retire the preceding session's visible image before
        // startup; this UI reset is never counted as new guest output.
        synchronized (presentationLock) { cachedPlanes = 0; }
        Observer target = observer.get();
        if (target != null) target.reset();
        input.release(); message = "Starting game…"; deliveryPending.set(false); notifyObserver();
        worker.execute(() -> {
            loop.pause();
            token = 0; closing = false; paused = true; frameInProgress = false;
            frames = 0; cycles = 0; slices = 0; presented = 0; nextStatus = 0;
            inputOverflowStart = input.overflows();
            pendingPlanes = 0;
            synchronized (presentationLock) { cachedPlanes = 0; }
            audio = null; sessionOptions = options; pacer = new FramePacer(FRAME_NANOS, 4);
            currentInput = new TitleInput.Sample(0, 0, 0, false, 0, 0, 0, 0);
            final long[] opening = new long[1];
            try {
                writeReport("starting", null, null);
                Native.load();
                // FableOne: the GPU driver the owner chose, in force before
                // the game makes its renderer; its name goes in the logs.
                driver = "not loaded";
                driver = GpuDrivers.use(application, driverPath);
                JSONObject opened = json(Native.open(inputPath, codePath, savesPath, options.vertexPolicy, opening));
                token = opening[0];
                // FableOne: the chosen package must be the driver that drew
                // the game; when it was refused, its reason is the one to show.
                String unused = GpuDrivers.check();
                if (unused != null) throw new IOException(driver + " was not used: " + unused);
                if (!"opened".equals(opened.optString("status")) || token <= 0 || token != opened.getLong("token")) {
                    throw new IOException(opened.optString("error", "Game did not open"));
                }
                double rate = opened.getDouble("sample_rate");
                if (!Double.isFinite(rate) || rate < 32000 || rate > 33000) throw new IOException("Unsupported game audio rate");
                audio = new TitleAudio(rate);
                Native.pause(token, true);
                if (stopRequested) finish(id, "stopped", null);
                else updateLifecycle(id);
            } catch (Exception | LinkageError failure) {
                if (token == 0) token = opening[0];
                finish(id, "failed", safeMessage(failure));
            }
        });
    }

    void foreground(boolean active) {
        foreground = active;
        timing.foreground(active, SystemClock.elapsedRealtimeNanos());
        if (!active) { lifecycle.incrementAndGet(); input.release(); }
        final long id = generation.get();
        worker.execute(() -> updateLifecycle(id));
    }

    void pauseOrResume() {
        if (!running) return;
        userPaused = !userPaused;
        timing.userPaused(userPaused, SystemClock.elapsedRealtimeNanos());
        lifecycle.incrementAndGet(); input.release(); notifyObserver();
        final long id = generation.get(); worker.execute(() -> updateLifecycle(id));
    }

    private void updateLifecycle(long id) {
        if (generation.get() != id || closing || token == 0) return;
        if (stopRequested) { finish(id, "stopped", null); return; }
        final boolean boundary = loop.synchronize(lifecycle.get());
        boolean shouldPause = !foreground || userPaused;
        try {
            if ((shouldPause || boundary) && !paused) {
                timing.running(false, SystemClock.elapsedRealtimeNanos());
                loop.pause();
                Native.pause(token, true); paused = true; frameInProgress = false;
                if (audio != null) audio.pause();
            }
            if (!shouldPause && paused) {
                Native.pause(token, false); paused = false;
                currentInput = new TitleInput.Sample(0, 0, 0, false, 0, 0, 0, 0);
                audio.start(); pacer.resume(SystemClock.elapsedRealtimeNanos()); frameInProgress = false;
                timing.running(true, SystemClock.elapsedRealtimeNanos());
                final long ticket = loop.resume();
                final long queuedAt = SystemClock.elapsedRealtimeNanos();
                worker.execute(() -> step(id, ticket, queuedAt, 0));
            }
            postMessage(id, userPaused ? "Paused." : frames == 0 ? "Starting game…" : "Running.");
        } catch (Exception | LinkageError failure) { finish(id, "failed", safeMessage(failure)); }
    }

    // CodexAstraUlt: Yielded slices keep progressing without declaring a slow
    // startup to be a bad frame. Only actual completed frames affect pacing;
    // only ready image planes update the UI, and PCM is drained on every slice.
    private void step(long id, long ticket, long queuedAt, long requestedDelay) {
        final long arrivedAt = SystemClock.elapsedRealtimeNanos();
        if (generation.get() != id || !loop.accepts(ticket) || closing || paused || token == 0) return;
        if (!foreground || userPaused) { updateLifecycle(id); return; }
        if (stopRequested) { finish(id, "stopped", null); return; }
        try {
            // CodexAstraUlt: Preserve a short press across all yielded slices
            // of this guest frame; its queued release belongs to the next one.
            currentInput = input.next(currentInput, frames);
            long beforeLifecycle = lifecycle.get();
            long start = SystemClock.elapsedRealtimeNanos();
            timing.callback(queuedAt, requestedDelay, arrivedAt);
            if (!frameInProgress) { pacer.begin(start); timing.beginFrame(start); frameInProgress = true; }
            // CodexAstraUlt: Include JNI transfer/readback in this call's wall
            // cost, even if it throws or finishes after a UI pause. Active wall
            // time is separately closed at the actual UI lifecycle boundary.
            long nativeStarted = SystemClock.elapsedRealtimeNanos();
            final int result;
            try {
                result = Native.slice(token, currentInput.buttons, currentInput.circleX, currentInput.circleY,
                        currentInput.cStickX, currentInput.cStickY, currentInput.x, currentInput.y, currentInput.touched,
                        top, bottom, pcm, metrics);
            } finally { timing.nativeCall(nativeStarted, SystemClock.elapsedRealtimeNanos()); }
            if (result == -2) {
                timing.running(false, SystemClock.elapsedRealtimeNanos());
                loop.pause(); paused = true; frameInProgress = false; audio.pause(); updateLifecycle(id); return;
            }
            if (result != 0 || metrics[2] < 0 || metrics[2] > 4096 || metrics[4] < 0 || metrics[4] > 3
                    || metrics[0] < frames || metrics[1] < cycles || metrics[3] < 0 || metrics[3] > 1) {
                throw new IOException("Game returned invalid slice data");
            }
            slices++; cycles = metrics[1];
            boolean active = foreground && !userPaused && lifecycle.get() == beforeLifecycle && !stopRequested;
            long audioStarted = SystemClock.elapsedRealtimeNanos();
            boolean submitted = false;
            try { audio.accept(pcm, (int)metrics[2], active); submitted = true; }
            finally { timing.audioSubmit(audioStarted, SystemClock.elapsedRealtimeNanos(), (int)metrics[2], active && submitted); }
            // CodexAstraUlt: Retain a newly ready plane across a pause that
            // arrives during this slice, even if the guest later stays still.
            pendingPlanes |= (int)metrics[4];
            if (active && pendingPlanes != 0) present(id, 0, beforeLifecycle);
            long delay = 0;
            if (metrics[0] > frames) {
                long finished = SystemClock.elapsedRealtimeNanos();
                frames = metrics[0]; delay = pacer.finish(finished); timing.finishFrame(finished); frameInProgress = false;
            }
            if (metrics[3] != 0) { finish(id, "guest_exited", null); return; }
            if (stopRequested) { finish(id, "stopped", null); return; }
            long now = SystemClock.elapsedRealtime();
            if (now >= nextStatus) {
                nextStatus = now + 1000;
                String pace = speedText();
                postMessage(id, frames == 0 ? "Starting game…" : pace.isEmpty() ? "Running." : "Running at " + pace + "% speed.");
            }
            if (active) {
                final long nextQueuedAt = SystemClock.elapsedRealtimeNanos();
                final long nextDelay = delay;
                worker.schedule(() -> step(id, ticket, nextQueuedAt, nextDelay), nextDelay, TimeUnit.NANOSECONDS);
            }
            else {
                // CodexAstraUlt: A pause/resume pair can both arrive during one
                // slice. Force that missed pause boundary before consulting the
                // latest foreground state, so the work loop cannot become idle.
                timing.running(false, SystemClock.elapsedRealtimeNanos());
                loop.pause(); Native.pause(token, true); paused = true; frameInProgress = false;
                audio.pause(); updateLifecycle(id);
            }
        } catch (Exception | LinkageError failure) { finish(id, "failed", safeMessage(failure)); }
    }

    private void present(long id, int mask, long epoch) {
        pendingPlanes |= mask;
        if (!deliveryPending.compareAndSet(false, true)) return;
        final int deliveredPlanes = pendingPlanes;
        pendingPlanes = 0;
        final long sequence;
        synchronized (presentationLock) {
            if ((deliveredPlanes & 1) != 0) System.arraycopy(top, 0, displayedTop, 0, top.length);
            if ((deliveredPlanes & 2) != 0) System.arraycopy(bottom, 0, displayedBottom, 0, bottom.length);
            cachedPlanes |= deliveredPlanes;
            sequence = ++presented;
        }
        main.post(() -> {
            try {
                if (generation.get() == id && foreground && !userPaused && !stopRequested && lifecycle.get() == epoch) {
                    Observer target = observer.get();
                    if (target != null) synchronized (presentationLock) {
                        target.pixels(displayedTop, displayedBottom, deliveredPlanes, sequence);
                    }
                }
            } finally { if (generation.get() == id) deliveryPending.set(false); }
        });
    }

    void stop() {
        if (!running) return;
        stopRequested = true;
        timing.requestStop(SystemClock.elapsedRealtimeNanos());
        lifecycle.incrementAndGet(); input.release();
        message = "Stopping…"; notifyObserver();
        final long id = generation.get(); worker.execute(() -> { if (generation.get() == id && token != 0) finish(id, "stopped", null); });
    }

    private void finish(long id, String outcome, String error) {
        if (generation.get() != id || closing) return;
        loop.pause(); closing = true; paused = true; frameInProgress = false;
        // CodexAstraUlt: Retire output before native report/resource teardown.
        // Previously AudioTrack could starve during slow GPU destruction and
        // add those shutdown underruns to the active-run report. Audio failure
        // must still preserve the earlier error and allow native cleanup.
        timing.stop(SystemClock.elapsedRealtimeNanos());
        try { if (audio != null) audio.pause(); }
        catch (RuntimeException failure) { outcome = "failed"; if (error == null) error = safeMessage(failure); }
        JSONObject nativeReport = null;
        try { if (token != 0) nativeReport = json(Native.report(token)); }
        catch (Exception | LinkageError failure) { outcome = "failed"; if (error == null) error = safeMessage(failure); }
        finally {
            if (token != 0) {
                try { Native.close(token); }
                catch (Exception | LinkageError failure) { outcome = "failed"; if (error == null) error = safeMessage(failure); }
                token = 0;
            }
        }
        boolean saved = true;
        try { writeReport(outcome, error, nativeReport); }
        catch (Exception failure) { saved = false; }
        final String pace = speedText();
        logSession(outcome, error, pace);
        final String state = !saved ? "Game stopped; its report could not be saved."
                : "failed".equals(outcome) ? "Game stopped with an error: " + (error == null ? "unknown" : error)
                : ("guest_exited".equals(outcome) ? "Game closed." : "Stopped.")
                        + (pace.isEmpty() ? "" : " It ran at " + pace + "% of full speed.");
        main.post(() -> { if (generation.get() == id) { running = false; busy = false; message = state; notifyObserver(); } });
    }

    // CodexAstraUlt: Report the immutable requested policy; actual selected and
    // fallback rendering paths belong to the runtime's separate diagnostics.
    private void writeReport(String outcome, String error, JSONObject nativeReport) throws IOException, JSONException {
        JSONObject report = new JSONObject().put("schema_version", 1).put("kind", "droidds_android_title_session")
                .put("status", outcome).put("route", sessionOptions.nativeMode ? "native" : "interpreter")
                .put("vertex_shading_policy", sessionOptions.vertexPolicyName())
                .put("gpu_driver", driver)
                .put("app", appIdentity == null ? JSONObject.NULL : appIdentity)
                .put("program_id", programId).put("game", label).put("slices", slices).put("frames", frames).put("cycles", cycles)
                .put("presentation", "android-canvas-readback").put("image_deliveries", presented)
                .put("input_queue_overflows", Math.max(0, input.overflows() - inputOverflowStart))
                .put("error", error == null ? JSONObject.NULL : error)
                .put("runtime", nativeReport == null ? JSONObject.NULL : nativeReport)
                .put("audio", audio == null ? JSONObject.NULL : audio.report())
                .put("timing", timingReport());
        Storage.report(reportFile, report.toString().getBytes(StandardCharsets.UTF_8));
    }

    // CodexAstraUlt: Self-package metadata adds no APK hashing or certificate
    // scan. A query failure stays explicit in reports without preventing a game
    // from opening; exact APK hash/signer remain in the local build record.
    /** FableOne: How fast the guest has run against a real 3DS, as a
     * percentage: guest cycles over 268,111,856 per second the worker ran. */
    private String speedText() {
        double seconds = timing.snapshot(SystemClock.elapsedRealtimeNanos()).workerWall / 1e9;
        return seconds < 0.5 ? "" : String.format(Locale.ROOT, "%.2f", 100.0 * cycles / (268_111_856.0 * seconds));
    }

    /** FableOne: One row per session in the shared log folder, and a copy of
     * the full report beside it, so runs can be compared without a cable.
     * Each game keeps its latest full report, and the latest for each
     * vertex shader setting and GPU driver. */
    private void logSession(String outcome, String error, String pace) {
        try {
            double seconds = timing.snapshot(SystemClock.elapsedRealtimeNanos()).workerWall / 1e9;
            String version = appIdentity == null ? "" : appIdentity.optString("version_name", "");
            long underruns = audio == null ? 0 : audio.report().optLong("underruns", 0);
            Storage.logRow(application, "sessions.csv",
                    "date,app_version,program_id,game,cpu_route,vertex_shading,gpu_driver,status,frames,cycles,"
                            + "worker_wall_s,emulated_speed_percent,audio_underruns,error",
                    String.join(",", new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(new Date()),
                            Storage.cell(version), programId, Storage.cell(label),
                            sessionOptions.nativeMode ? "native" : "interpreter", sessionOptions.vertexPolicyName(),
                            Storage.cell(driver), outcome, Long.toString(frames), Long.toString(cycles),
                            String.format(Locale.ROOT, "%.3f", seconds), pace, Long.toString(underruns),
                            Storage.cell(error == null ? "" : error)));
            File folder = Storage.logs(application);
            if (folder != null && reportFile.isFile() && programId.matches("[0-9a-f]{16}")) {
                Files.copy(reportFile.toPath(), new File(folder, "report-" + programId + ".json").toPath(),
                        java.nio.file.StandardCopyOption.REPLACE_EXISTING);
                // FableOne: also one per vertex shader setting and GPU
                // driver, so runs to be compared can be sent back together.
                String slug = driver.toLowerCase(Locale.ROOT).replaceAll("[^a-z0-9.]+", "-").replaceAll("^-+|-+$", "");
                if (slug.length() > 40) slug = slug.substring(0, 40);
                Files.copy(reportFile.toPath(),
                        new File(folder, "report-" + programId + "-" + sessionOptions.vertexPolicyName()
                                + ("system".equals(slug) || slug.isEmpty() ? "" : "-" + slug) + ".json").toPath(),
                        java.nio.file.StandardCopyOption.REPLACE_EXISTING);
            }
        } catch (Exception ignored) { /* logging never fails a session */ }
    }

    private JSONObject installedAppIdentity() throws JSONException {
        JSONObject identity = new JSONObject().put("package", application.getPackageName())
                .put("version_name", JSONObject.NULL).put("version_code", JSONObject.NULL)
                .put("status", "unavailable").put("error", JSONObject.NULL);
        try {
            PackageInfo installed = application.getPackageManager().getPackageInfo(application.getPackageName(), 0);
            if (!application.getPackageName().equals(installed.packageName) || installed.versionName == null
                    || installed.versionName.isEmpty() || installed.versionName.length() > 128
                    || installed.getLongVersionCode() <= 0) {
                identity.put("error", "PackageVersionUnavailable");
            } else {
                identity.put("version_name", installed.versionName).put("version_code", installed.getLongVersionCode())
                        .put("status", "measured");
            }
        } catch (PackageManager.NameNotFoundException | RuntimeException failure) {
            identity.put("error", failure.getClass().getSimpleName());
        }
        return identity;
    }

    // CodexAstraUlt: Report bounded totals only. Requested pacing sleep is
    // separated from executor lateness; call/work times may include the tail
    // of an in-flight operation after a UI pause and are not additive parts of
    // active wall time. PCM submission is not proof of AudioTrack acceptance.
    private JSONObject timingReport() throws JSONException {
        TitleTiming.Snapshot measured = timing.snapshot(SystemClock.elapsedRealtimeNanos());
        JSONObject report = new JSONObject().put("schema_version", 1)
                .put("clock", "elapsed_realtime_nanoseconds")
                .put("active_scope", "foreground_unpaused_owner_running_excludes_open_and_teardown")
                .put("worker_wall_scope", "owner_running_including_in_flight_lifecycle_tail_excludes_open_paused_idle_and_teardown")
                .put("work_scope", "owner_calls_and_completed_frames_including_in_flight_lifecycle_tail")
                .put("callback_scope", "accepted_current_work_chain_callbacks")
                .put("pcm_gap_scope", "after_nonempty_guest_pcm_submission_within_active_epoch")
                .put("active_wall_ns", measured.activeWall).put("active_epochs", measured.activeEpochs)
                .put("worker_run_wall_ns", measured.workerWall)
                .put("native_calls", measured.nativeCalls).put("native_call_ns_total", measured.nativeTotal)
                .put("native_call_ns_max", measured.nativeMaximum)
                .put("audio_submit_calls", measured.audioCalls).put("audio_submit_ns_total", measured.audioTotal)
                .put("audio_submit_ns_max", measured.audioMaximum)
                .put("completed_frames", measured.completedFrames).put("completed_frame_work_ns_total", measured.frameTotal)
                .put("completed_frame_work_ns_max", measured.frameMaximum)
                .put("interrupted_frame_timing_intervals", measured.abandonedFrames)
                .put("scheduled_callbacks", measured.callbacks).put("requested_delay_ns_total", measured.requestedDelay)
                .put("scheduler_lateness_ns_total", measured.latenessTotal).put("scheduler_lateness_ns_max", measured.latenessMaximum)
                .put("nonempty_pcm_submissions", measured.pcmSubmissions).put("pcm_submit_gap_ns_max", measured.pcmGapMaximum);
        if (pacer != null) report.put("pacing", new JSONObject()
                .put("policy", "absolute_deadline_bounded_catchup").put("interval_ns", FRAME_NANOS).put("max_catchup_frames", 4)
                .put("epochs", pacer.epochs()).put("frame_starts", pacer.frames()).put("late_frame_starts", pacer.lateFrames())
                .put("lateness_ns_total", pacer.totalLateness()).put("lateness_ns_max", pacer.maximumLateness())
                .put("frame_work_ns_max", pacer.maximumWork()).put("deadline_resets", pacer.resets()));
        return report;
    }

    void exportReport(Uri destination) {
        if (busy || destination == null || !reportFile.isFile()) return;
        busy = true; message = "Saving report…"; notifyObserver();
        worker.execute(() -> {
            String result;
            try {
                final byte[] bytes;
                try (InputStream source = new FileInputStream(reportFile)) { bytes = read(source, Storage.REPORT_LIMIT); }
                try (OutputStream output = application.getContentResolver().openOutputStream(destination, "wt")) {
                    if (output == null) throw new IOException("Report destination unavailable");
                    output.write(bytes); output.flush();
                }
                result = "Report saved.";
            } catch (Exception failure) { result = "Could not save the report to that location."; }
            final String text = result;
            main.post(() -> { busy = false; message = text; notifyObserver(); });
        });
    }

    private void postMessage(long id, String text) {
        main.post(() -> { if (generation.get() == id && running) { message = text; notifyObserver(); } });
    }
    private static String safeMessage(Throwable failure) {
        String text = failure.getMessage();
        if (text == null || text.isEmpty()) text = failure.getClass().getSimpleName();
        return text.substring(0, Math.min(512, text.length()));
    }
    void button(int bit, boolean down, int source) { if (foreground && running && !userPaused && !stopRequested) input.button(bit, down, source); }
    void touch(int x, int y, boolean down) { if (foreground && running && !userPaused && !stopRequested) input.touch(x, y, down); }
    // CodexAstraUlt: Keep each Android joystick event atomic in the guest queue.
    void motion(int hat, float cx, float cy, float sx, float sy) {
        if (foreground && running && !userPaused && !stopRequested) input.motion(hat, cx, cy, sx, sy);
    }
    void releaseInputs() { input.release(); }
}

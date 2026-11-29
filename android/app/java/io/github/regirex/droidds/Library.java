package io.github.regirex.droidds;

import android.content.Context;
import android.content.pm.PackageManager;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Collections;
import java.util.Date;
import java.util.List;
import java.util.Locale;

/** FableOne: The games the owner has added, and the one recompile that can
 * be running. A game is a file where the owner keeps it; adding it copies
 * nothing. Recompiling it writes one file of native code into the app's
 * storage, after which it can be played. Everything here is used from the
 * main thread except the worker a recompile runs on. */
final class Library {
    /** FableOne: One added game. */
    static final class Game {
        final String path, programId, name;
        final long codeBytes;
        /** What the last recompile said, shown under the game. */
        String note;

        Game(String path, String programId, String name, long codeBytes, String note) {
            this.path = path; this.programId = programId; this.name = name;
            this.codeBytes = codeBytes; this.note = note;
        }
    }

    /** FableOne: A recompile in progress, or one that has just ended. */
    static final class Job {
        final Game game;
        private long progress;
        private final int[] counts = new int[2];
        volatile boolean finished, cancelling;

        Job(Game game, long progress) { this.game = game; this.progress = progress; }

        /** Functions done and in all, zero until the game has been read. */
        synchronized int[] counts() {
            if (progress != 0) Native.progressRead(progress, counts);
            return counts;
        }
        synchronized void cancel() {
            if (progress != 0) { cancelling = true; Native.progressCancel(progress); }
        }
        private synchronized void release() {
            if (progress != 0) { Native.progressRead(progress, counts); Native.progressFree(progress); progress = 0; }
        }
    }

    interface Listener { void changed(); }

    private static Library instance;
    private final Context application;
    private final File list;
    private final ArrayList<Game> games = new ArrayList<>();
    private final Handler main = new Handler(Looper.getMainLooper());
    private Listener listener;
    private Job job;
    /** Why the native library could not be loaded, or null when it was. */
    final String unavailable;

    private Library(Context context) throws IOException {
        application = context.getApplicationContext();
        list = new File(Storage.directory(application.getFilesDir().getCanonicalFile()), "library.json");
        String failure = null;
        try { Native.load(); }
        catch (LinkageError error) { failure = String.valueOf(error.getMessage()); }
        unavailable = failure;
        read();
        // a recompile cut short by the app being closed leaves a part file
        File[] parts = Storage.code(application, "x").getParentFile().listFiles((folder, name) -> name.endsWith(".partial"));
        if (parts != null) for (File part : parts) part.delete();
    }

    static synchronized Library get(Context context) throws IOException {
        if (instance == null) instance = new Library(context);
        return instance;
    }

    void listen(Listener target) { listener = target; }
    List<Game> games() { return Collections.unmodifiableList(games); }
    Job job() { return job; }

    String version() {
        try { return application.getPackageManager().getPackageInfo(application.getPackageName(), 0).versionName; }
        catch (PackageManager.NameNotFoundException | RuntimeException failure) { return ""; }
    }

    /** FableOne: The recompiled code for a game, present once it is ready. */
    File code(Game game) throws IOException { return Storage.code(application, game.programId); }
    boolean ready(Game game) {
        try { return code(game).isFile(); } catch (IOException failure) { return false; }
    }

    private void read() {
        try {
            if (!list.isFile()) return;
            JSONArray saved = new JSONObject(new String(Files.readAllBytes(list.toPath()), StandardCharsets.UTF_8))
                    .getJSONArray("games");
            for (int i = 0; i < saved.length(); i++) {
                JSONObject game = saved.getJSONObject(i);
                String id = game.getString("program_id");
                if (id.matches("[0-9a-f]{16}")) {
                    games.add(new Game(game.getString("path"), id, game.getString("name"),
                            game.optLong("code_bytes"), game.optString("note", "")));
                }
            }
        } catch (IOException | JSONException | RuntimeException damaged) { games.clear(); }
    }

    private void write() {
        try {
            JSONArray saved = new JSONArray();
            for (Game game : games) {
                saved.put(new JSONObject().put("path", game.path).put("program_id", game.programId)
                        .put("name", game.name).put("code_bytes", game.codeBytes).put("note", game.note));
            }
            Storage.report(list, new JSONObject().put("schema_version", 1).put("games", saved)
                    .toString().getBytes(StandardCharsets.UTF_8));
        } catch (IOException | JSONException failure) { /* the list is rebuilt by adding games again */ }
    }

    /** FableOne: Adds the game in a file, after the native side has said
     * what it is. Returns why not, or null when it was added. */
    String add(File file) {
        if (unavailable != null) return "The native library did not load: " + unavailable;
        try {
            String path = file.getCanonicalPath();
            JSONObject info = new JSONObject(new String(Native.inspect(path), StandardCharsets.UTF_8));
            if (!"readable".equals(info.optString("status"))) {
                return "This file cannot be used: " + info.optString("error", "it is not a decrypted 3DS game");
            }
            String id = info.getString("program_id");
            if (!id.matches("[0-9a-f]{16}")) return "This file has no usable program ID.";
            for (Game game : games) {
                if (game.programId.equals(id)) return game.name + " is already in the library.";
            }
            String name = file.getName();
            int dot = name.lastIndexOf('.');
            games.add(new Game(path, id, dot > 0 ? name.substring(0, dot) : name, info.optLong("code_bytes"), ""));
            write();
            return null;
        } catch (IOException | JSONException | RuntimeException failure) {
            return "This file could not be read: " + failure.getMessage();
        }
    }

    /** FableOne: Takes a game out of the library and removes its recompiled
     * code. Its saves and the game file itself are left alone. */
    void remove(Game game) {
        if (job != null && !job.finished && job.game == game) return;
        try { code(game).delete(); } catch (IOException ignored) { }
        games.remove(game); write();
    }

    /** FableOne: Recompiles a game's code on a worker, one game at a time.
     * The result is one row in the shared recompile table and a note on the
     * game. */
    void recompile(Game game) {
        if (unavailable != null || (job != null && !job.finished)) return;
        final File output;
        try { output = code(game); }
        catch (IOException failure) { game.note = "No place to keep the code: " + failure.getMessage(); return; }
        final Job started = new Job(game, Native.progressNew());
        job = started;
        // most of the cores, leaving some so the device stays responsive
        final int threads = Math.max(1, Math.min(8, Runtime.getRuntime().availableProcessors() - 2));
        new Thread(() -> {
            long began = SystemClock.elapsedRealtime();
            String note;
            try {
                output.delete();
                JSONObject result = new JSONObject(new String(
                        Native.recompile(game.path, output.getPath(), threads, started.progress), StandardCharsets.UTF_8));
                double seconds = (SystemClock.elapsedRealtime() - began) / 1000.0;
                String status = result.optString("status");
                if ("recompiled".equals(status)) {
                    note = String.format(Locale.ROOT, "Recompiled in %.1f s: %d functions, %.1f MB of code.",
                            seconds, result.optLong("functions"), result.optLong("code_bytes") / 1048576.0);
                    Storage.logRow(application, "recompiles.csv",
                            "date,app_version,program_id,game,threads,functions,instructions,interpreted,entries,"
                                    + "code_bytes,discovery_s,compilation_s,total_s",
                            String.join(",", new SimpleDateFormat("yyyy-MM-dd HH:mm:ss", Locale.ROOT).format(new Date()),
                                    Storage.cell(version()), game.programId, Storage.cell(game.name),
                                    Integer.toString(threads), Long.toString(result.optLong("functions")),
                                    Long.toString(result.optLong("instructions")),
                                    Long.toString(result.optLong("interpreted")), Long.toString(result.optLong("entries")),
                                    Long.toString(result.optLong("code_bytes")),
                                    String.format(Locale.ROOT, "%.2f", result.optDouble("discovery_seconds")),
                                    String.format(Locale.ROOT, "%.2f", result.optDouble("compilation_seconds")),
                                    String.format(Locale.ROOT, "%.2f", seconds)));
                } else if ("cancelled".equals(status)) {
                    note = "Recompiling was cancelled.";
                } else {
                    note = "Recompiling failed: " + result.optString("error", "unknown error");
                }
            } catch (JSONException | RuntimeException | LinkageError failure) {
                note = "Recompiling failed: " + failure.getMessage();
            }
            started.release();
            final String said = note;
            main.post(() -> {
                game.note = said; started.finished = true; write();
                if (listener != null) listener.changed();
            });
        }, "droidds-recompile").start();
    }
}

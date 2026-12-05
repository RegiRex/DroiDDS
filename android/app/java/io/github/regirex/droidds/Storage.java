package io.github.regirex.droidds;

import android.content.Context;
import android.os.Environment;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.LinkOption;
import java.nio.file.Path;
import java.nio.file.StandardCopyOption;
import java.nio.file.StandardOpenOption;

/** FableOne: Where the app keeps things, and the few careful ways it writes.
 *
 * <ul>
 * <li>Recompiled code: the app's no-backup folder, one file per game.
 *     Disposable, and always private.
 * <li>Saves: one folder per game, never deleted by the app.
 * <li>Logs: one report per game and two small tables.
 * </ul>
 * The owner can choose a data folder in shared storage. Saves then live in
 * its "saves" folder and logs in its "logs" folder, where they can be seen,
 * copied off the device and kept when the app is removed. Until one is
 * chosen, saves are in the app's private storage and logs in a DroiDDS
 * folder at the top of shared storage. Games themselves stay where the owner
 * keeps them. */
final class Storage {
    static final int REPORT_LIMIT = 256 * 1024;

    private Storage() { }

    // CodexAstraUlt: Storage folders are ordinary directories, never links.
    static File directory(File directory) throws IOException {
        Path path = directory.toPath();
        if (Files.isSymbolicLink(path)) throw new IOException("Storage directory is a symbolic link");
        Files.createDirectories(path);
        if (!Files.isDirectory(path, LinkOption.NOFOLLOW_LINKS)
                || !directory.getAbsoluteFile().equals(directory.getCanonicalFile())) {
            throw new IOException("Storage directory is not an ordinary private directory");
        }
        return directory;
    }

    /** FableOne: The recompiled code for a game. */
    static File code(Context context, String programId) throws IOException {
        File folder = directory(new File(context.getNoBackupFilesDir().getCanonicalFile(), "code"));
        return new File(folder, programId + ".ddsaot");
    }

    private static final String SETTINGS = "droidds", FOLDER = "data_folder";

    /** FableOne: The path of the data folder the owner chose, or empty. */
    static String chosenPath(Context context) {
        return context.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE).getString(FOLDER, "");
    }

    /** FableOne: The chosen data folder, null when none was chosen. A chosen
     * folder that cannot be used right now, a card taken out say, is an
     * error and never quietly replaced by another place. */
    private static File chosen(Context context) throws IOException {
        String path = chosenPath(context);
        if (path.isEmpty()) return null;
        File folder = new File(path);
        if (!Environment.isExternalStorageManager() || !folder.isDirectory() || !folder.canWrite()) {
            throw new IOException("The data folder " + path + " is not available");
        }
        return folder;
    }

    /** FableOne: Where the saves of all games are. */
    private static File savesRoot(Context context) throws IOException {
        File folder = chosen(context);
        return new File(folder != null ? folder : context.getFilesDir().getCanonicalFile(), "saves");
    }

    /** FableOne: The folder a game's saves live in. */
    static File saves(Context context, String programId) throws IOException {
        return directory(new File(savesRoot(context), programId));
    }

    /** FableOne: Makes a folder the data folder, or with null goes back to
     * the defaults, and takes the saves along: each game's saves move to the
     * new place unless that game already has saves there. Returns what to
     * tell the owner. */
    static String choose(Context context, File folder) {
        try {
            File before = savesRoot(context);
            String path = folder == null ? "" : folder.getCanonicalPath();
            if (folder != null && (!folder.isDirectory() || !folder.canWrite())) {
                return "DroiDDS cannot write to that folder.";
            }
            context.getSharedPreferences(SETTINGS, Context.MODE_PRIVATE).edit().putString(FOLDER, path).apply();
            File after = savesRoot(context);
            int moved = 0, kept = 0;
            File[] games = before.equals(after) ? null : before.listFiles(File::isDirectory);
            if (games != null) for (File game : games) {
                File target = new File(after, game.getName());
                if (target.exists()) { kept++; continue; }
                moveTree(game, target); moved++;
            }
            return (folder == null ? "Logs and saves are back in their default places." : "Data folder set to " + path + ".")
                    + (moved > 0 ? " Moved the saves of " + moved + " game(s) there." : "")
                    + (kept > 0 ? " " + kept + " game(s) already had saves there; their earlier saves were left where they were." : "");
        } catch (IOException | RuntimeException failure) {
            return "The data folder could not be changed: " + failure.getMessage();
        }
    }

    private static void moveTree(File from, File to) throws IOException {
        if (from.isDirectory()) {
            directory(to);
            File[] children = from.listFiles();
            if (children != null) for (File child : children) moveTree(child, new File(to, child.getName()));
        } else {
            Files.copy(from.toPath(), to.toPath(), StandardCopyOption.REPLACE_EXISTING);
        }
        if (!from.delete()) throw new IOException("Could not remove " + from.getPath() + " after copying it");
    }

    /** FableOne: The folder for logs, or null when the app may not write
     * one. */
    @SuppressWarnings("deprecation")
    static File logs(Context context) {
        try {
            if (!Environment.isExternalStorageManager()) return null;
            File chosen = chosen(context);
            File folder = chosen != null ? new File(chosen, "logs")
                    : new File(Environment.getExternalStorageDirectory(), "DroiDDS");
            return folder.isDirectory() || folder.mkdirs() ? folder : null;
        } catch (IOException unavailable) { return null; }
    }

    /** FableOne: The folder the owner puts GPU driver packages in, or null
     * when the app may not read one: "gpu_drivers" in the data folder, or
     * in the DroiDDS folder of shared storage until a data folder is chosen.
     * It is made if missing, so the owner can see where packages go. */
    @SuppressWarnings("deprecation")
    static File drivers(Context context) {
        try {
            if (!Environment.isExternalStorageManager()) return null;
            File chosen = chosen(context);
            File folder = new File(chosen != null ? chosen
                    : new File(Environment.getExternalStorageDirectory(), "DroiDDS"), "gpu_drivers");
            return folder.isDirectory() || folder.mkdirs() ? folder : null;
        } catch (IOException unavailable) { return null; }
    }

    /** FableOne: Adds one row to a table in the log folder, writing the
     * header first when the table is new. A table an earlier version began
     * with other columns is set aside under a dated name first, so every
     * row of a table matches its header. Logging never fails a game. */
    static void logRow(Context context, String table, String header, String row) {
        try {
            File folder = logs(context);
            if (folder == null) return;
            File file = new File(folder, table);
            if (file.length() > 0) {
                String first;
                try (java.io.BufferedReader reader = Files.newBufferedReader(file.toPath(), StandardCharsets.UTF_8)) {
                    first = reader.readLine();
                }
                if (!header.equals(first)) {
                    String stamp = new java.text.SimpleDateFormat("yyyyMMdd-HHmmss", java.util.Locale.ROOT).format(new java.util.Date());
                    Files.move(file.toPath(), new File(folder, table.replace(".csv", "") + "-until-" + stamp + ".csv").toPath());
                }
            }
            String text = (file.length() == 0 ? header + "\n" : "") + row + "\n";
            Files.write(file.toPath(), text.getBytes(StandardCharsets.UTF_8),
                    StandardOpenOption.CREATE, StandardOpenOption.APPEND);
        } catch (IOException | RuntimeException ignored) { }
    }

    /** FableOne: A value as one cell of a table. */
    static String cell(Object value) {
        String text = String.valueOf(value);
        return text.indexOf(',') < 0 && text.indexOf('"') < 0 && text.indexOf('\n') < 0
                ? text : '"' + text.replace("\"", "\"\"").replace('\n', ' ') + '"';
    }

    // CodexAstraUlt: One diagnostic file is replaced only after a complete,
    // synced, bounded write. Imported games and runtime saves are never touched.
    static void report(File target, byte[] bytes) throws IOException {
        if (bytes == null || bytes.length == 0 || bytes.length > REPORT_LIMIT) {
            throw new IOException("Diagnostic report exceeds its bound");
        }
        directory(target.getParentFile());
        if (Files.exists(target.toPath(), LinkOption.NOFOLLOW_LINKS)
                && !Files.isRegularFile(target.toPath(), LinkOption.NOFOLLOW_LINKS)) {
            throw new IOException("Report destination is not an ordinary file");
        }
        Path stage = Files.createTempFile(target.getParentFile().toPath(), ".report-", ".part");
        try {
            try (FileOutputStream output = new FileOutputStream(stage.toFile())) {
                output.write(bytes);
                output.getFD().sync();
            }
            Files.move(stage, target.toPath(), StandardCopyOption.ATOMIC_MOVE,
                    StandardCopyOption.REPLACE_EXISTING);
        } finally { Files.deleteIfExists(stage); }
    }
}

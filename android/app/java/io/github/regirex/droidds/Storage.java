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
 * <li>Recompiled code: the no-backup folder, one file per game. Disposable.
 * <li>Saves: the files folder, one folder per game. Never deleted by the app.
 * <li>Logs: a DroiDDS folder in shared storage, so they can be read and
 *     copied off the device: one report per game and two small tables.
 * </ul>
 * Games themselves stay where the owner keeps them. */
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

    /** FableOne: The folder a game's saves live in. */
    static File saves(Context context, String programId) throws IOException {
        return directory(new File(new File(context.getFilesDir().getCanonicalFile(), "saves"), programId));
    }

    /** FableOne: The shared folder for logs, or null when the app may not
     * write there. */
    @SuppressWarnings("deprecation")
    static File logs() {
        if (!Environment.isExternalStorageManager()) return null;
        File folder = new File(Environment.getExternalStorageDirectory(), "DroiDDS");
        return folder.isDirectory() || folder.mkdirs() ? folder : null;
    }

    /** FableOne: Adds one row to a table in the shared log folder, writing
     * the header first when the table is new. Logging never fails a game. */
    static void logRow(String table, String header, String row) {
        try {
            File folder = logs();
            if (folder == null) return;
            File file = new File(folder, table);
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

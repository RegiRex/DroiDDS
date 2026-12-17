package io.github.regirex.droidds;

import android.content.Context;
import android.os.Build;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Enumeration;
import java.util.List;
import java.util.Locale;
import java.util.zip.ZipEntry;
import java.util.zip.ZipFile;

/** FableOne: The GPU drivers a game can be drawn with: the one the device
 * came with, or a driver package the owner put in the "gpu_drivers" folder.
 * A package is the usual zip other Android emulators take: a meta.json that
 * names the driver and its library file, and that library (a Turnip build,
 * say).
 *
 * <p>A package is unpacked into the app's private storage, because Android
 * only loads code from there, and loaded through vendor/libadrenotools. A
 * loaded driver cannot be taken out of a running process, so one run of the
 * app uses at most one package; choosing another restarts the app. */
final class GpuDrivers {
    private static final long LIMIT = 256L * 1024 * 1024;

    /** FableOne: One package in the folder, as its meta.json describes it. */
    static final class Pack {
        final File file;
        final String name, version, library;
        final int minApi;

        Pack(File file, JSONObject meta) throws IOException {
            this.file = file;
            name = meta.optString("name", file.getName());
            version = meta.optString("driverVersion", "");
            library = meta.optString("libraryName", "");
            minApi = meta.optInt("minApi", 0);
            if (!library.matches("[A-Za-z0-9._-]{1,96}\\.so")) throw new IOException("its meta.json names no driver file");
        }

        /** What stands for this exact file: a changed file is another driver. */
        String key() { return file.getPath() + "|" + file.length() + "|" + file.lastModified(); }
    }

    // What this run of the app has loaded: null while it is the device's own.
    private static String loadedKey, loadedPath;

    private GpuDrivers() { }

    /** FableOne: The packages in the folder, by name. A zip that is not a
     * driver package is left out. */
    static List<Pack> list(Context context) {
        List<Pack> found = new ArrayList<>();
        File folder = Storage.drivers(context);
        File[] files = folder == null ? null : folder.listFiles();
        if (files == null) return found;
        Arrays.sort(files);
        for (File file : files) {
            if (!file.isFile() || !file.getName().toLowerCase(Locale.ROOT).endsWith(".zip")) continue;
            try { found.add(read(file)); } catch (IOException | RuntimeException notADriver) { /* left out */ }
        }
        return found;
    }

    static Pack read(File file) throws IOException {
        try (ZipFile zip = new ZipFile(file)) {
            ZipEntry meta = zip.getEntry("meta.json");
            if (meta == null || meta.getSize() > 65536) throw new IOException("it has no meta.json");
            ByteArrayOutputStream text = new ByteArrayOutputStream();
            try (InputStream in = zip.getInputStream(meta)) { copy(in, text, 65536); }
            Pack pack = new Pack(file, new JSONObject(new String(text.toByteArray(), StandardCharsets.UTF_8)));
            if (zip.getEntry(pack.library) == null) throw new IOException("the driver file its meta.json names is missing");
            return pack;
        } catch (org.json.JSONException unreadable) {
            throw new IOException("its meta.json cannot be read");
        }
    }

    /** FableOne: The path of the package this run of the app has loaded, or
     * null while games use the device's own driver. */
    static synchronized String loaded() { return loadedPath; }

    /** FableOne: Whether a game can start on this choice without the app
     * being restarted first. An empty path is the device's own driver. */
    static synchronized boolean ready(String path) {
        if (loadedKey == null) return true;
        if (path == null || path.isEmpty()) return false;
        File file = new File(path);
        return loadedKey.equals(file.getPath() + "|" + file.length() + "|" + file.lastModified());
    }

    /** FableOne: Puts a choice in force for the game about to open, on the
     * thread that opens it. Returns the driver's name for the logs. A package
     * that cannot be used is an error: the game does not quietly run on the
     * device's own driver instead, or a comparison would mean nothing. */
    static synchronized String use(Context context, String path) throws IOException {
        if (!ready(path)) throw new IOException("DroiDDS must be closed and opened again to change the GPU driver");
        if (path == null || path.isEmpty()) { Native.driver(null, null, null); return "system"; }
        Pack pack;
        try { pack = read(new File(path)); }
        catch (IOException failure) { throw new IOException("The GPU driver package cannot be used: " + failure.getMessage()); }
        if (loadedKey != null) return pack.name;
        if (pack.minApi > Build.VERSION.SDK_INT) throw new IOException(pack.name + " needs a newer Android than this device has");
        // one unpacked driver at a time; an earlier one is cleared away
        File target = new File(context.getFilesDir().getCanonicalFile(), "gpu_driver");
        clear(target);
        Storage.directory(target);
        long total = 0;
        try (ZipFile zip = new ZipFile(pack.file)) {
            for (Enumeration<? extends ZipEntry> entries = zip.entries(); entries.hasMoreElements();) {
                ZipEntry entry = entries.nextElement();
                // a driver package is flat; anything in a folder is not part of it
                if (entry.isDirectory() || !entry.getName().matches("[A-Za-z0-9._-]{1,96}")) continue;
                try (InputStream in = zip.getInputStream(entry);
                        FileOutputStream out = new FileOutputStream(new File(target, entry.getName()))) {
                    total += copy(in, out, LIMIT - total);
                }
            }
        }
        String problem = Native.driver(context.getApplicationInfo().nativeLibraryDir, target.getPath() + "/", pack.library);
        if (problem != null) throw new IOException(pack.name + " could not be loaded: " + problem);
        loadedKey = pack.key(); loadedPath = pack.file.getPath();
        return pack.name;
    }

    /** FableOne: After a game has opened, or failed to: null when this run
     * of the app uses the device's own driver or the package really is the
     * driver in use, else why the package is not in use. */
    static synchronized String check() {
        return loadedKey == null ? null : Native.driverCheck();
    }

    private static long copy(InputStream in, java.io.OutputStream out, long limit) throws IOException {
        byte[] buffer = new byte[65536];
        long done = 0;
        for (int read; (read = in.read(buffer)) > 0; done += read) {
            if (done + read > limit) throw new IOException("the package is too large");
            out.write(buffer, 0, read);
        }
        return done;
    }

    private static void clear(File folder) {
        File[] files = folder.listFiles();
        if (files != null) for (File file : files) if (!file.delete()) file.deleteOnExit();
    }
}

package io.github.regirex.droidds;

import android.app.Activity;
import android.content.Intent;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.os.Environment;
import android.view.View;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.TextView;

import java.io.File;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Locale;

/** FableOne: Picks a game file by walking folders. The app reads games
 * where they are, by path, which the system's own picker does not give, so
 * this small browser stands in for it. It shows folders and files that look
 * like 3DS games, and remembers where the last one was found. Asked for a
 * folder instead, it shows only folders and a button to take the one shown. */
public final class BrowseActivity extends Activity {
    static final String PICKED = "picked", FOLDERS = "folders";
    private boolean folders;
    private Button take;
    private static final String[] GAMES = {".3ds", ".cci", ".cxi", ".app", ".cia"};
    private final ArrayList<File> shown = new ArrayList<>();
    private ArrayAdapter<String> names;
    private TextView where;
    private File folder;
    /** Null while the list shows the storage volumes instead of a folder. */
    private File[] volumes;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL); root.setFitsSystemWindows(true);
        int padding = Math.round(12 * getResources().getDisplayMetrics().density);
        root.setPadding(padding, padding, padding, padding);
        where = new TextView(this); where.setTextSize(16); root.addView(where);
        folders = getIntent().getBooleanExtra(FOLDERS, false);
        take = new Button(this); take.setAllCaps(false); take.setText("Use this folder");
        take.setVisibility(folders ? View.VISIBLE : View.GONE);
        take.setOnClickListener(view -> {
            if (folder == null) return;
            setResult(RESULT_OK, new Intent().putExtra(PICKED, folder.getPath()));
            finish();
        });
        root.addView(take);
        ListView list = new ListView(this);
        names = new ArrayAdapter<>(this, android.R.layout.simple_list_item_1, new ArrayList<String>());
        list.setAdapter(names);
        list.setOnItemClickListener((parent, view, position, id) -> open(shown.get(position)));
        root.addView(list, new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(root);
        volumes = volumes();
        SharedPreferences remembered = getPreferences(MODE_PRIVATE);
        File start = new File(state != null ? state.getString("folder", "")
                : folders ? Storage.chosenPath(this) : remembered.getString("folder", ""));
        if (!start.isDirectory() && !folders) start = new File(primary(), "ROMS/n3ds");
        if (!start.isDirectory()) start = primary();
        show(start);
    }

    @SuppressWarnings("deprecation")
    private static File primary() { return Environment.getExternalStorageDirectory(); }

    /** FableOne: The roots of shared storage: internal, and any card. */
    private File[] volumes() {
        ArrayList<File> roots = new ArrayList<>();
        for (File owned : getExternalFilesDirs(null)) {
            if (owned == null) continue;
            String path = owned.getAbsolutePath();
            int at = path.indexOf("/Android/data/");
            if (at > 0) roots.add(new File(path.substring(0, at)));
        }
        if (roots.isEmpty()) roots.add(primary());
        return roots.toArray(new File[0]);
    }

    private boolean isVolume(File file) {
        for (File volume : volumes) if (volume.equals(file)) return true;
        return false;
    }

    private void show(File directory) {
        folder = directory; shown.clear(); names.clear();
        take.setEnabled(directory != null && directory.canWrite());
        if (directory == null) {
            where.setText("Storage");
            for (File volume : volumes) { shown.add(volume); names.add(volume.getPath() + "/"); }
            return;
        }
        where.setText(directory.getPath());
        // up from a volume's root leads to the list of volumes
        shown.add(isVolume(directory) ? null : directory.getParentFile()); names.add("../");
        File[] entries = directory.listFiles();
        if (entries == null) { names.add("(This folder cannot be read. Has file access been allowed?)"); shown.add(directory); return; }
        Arrays.sort(entries, (a, b) -> a.isDirectory() != b.isDirectory() ? (a.isDirectory() ? -1 : 1)
                : a.getName().compareToIgnoreCase(b.getName()));
        for (File entry : entries) {
            if (entry.isHidden()) continue;
            if (entry.isDirectory()) { shown.add(entry); names.add(entry.getName() + "/"); }
            else if (!folders && looksLikeGame(entry.getName())) { shown.add(entry); names.add(entry.getName()); }
        }
    }

    private static boolean looksLikeGame(String name) {
        String lower = name.toLowerCase(Locale.ROOT);
        for (String ending : GAMES) if (lower.endsWith(ending)) return true;
        return false;
    }

    private void open(File entry) {
        if (entry == null || entry.isDirectory()) { show(entry); return; }
        getPreferences(MODE_PRIVATE).edit().putString("folder", entry.getParent()).apply();
        setResult(RESULT_OK, new Intent().putExtra(PICKED, entry.getPath()));
        finish();
    }

    @Override protected void onSaveInstanceState(Bundle state) {
        if (folder != null) state.putString("folder", folder.getPath());
        super.onSaveInstanceState(state);
    }
}

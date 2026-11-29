package io.github.regirex.droidds;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.Uri;
import android.os.Bundle;
import android.os.Environment;
import android.os.Handler;
import android.os.Looper;
import android.provider.Settings;
import android.view.View;
import android.view.WindowManager;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.TextView;

import java.io.File;
import java.io.IOException;

/** FableOne: The app's home: the library of added games. From here a game is
 * added, recompiled for this device, and played. Recompiling shows how far
 * it has got and can be cancelled. */
public final class LibraryActivity extends Activity implements Library.Listener {
    private static final int PICK = 201, PICK_FOLDER = 202;
    private final Handler main = new Handler(Looper.getMainLooper());
    private Library library;
    private LinearLayout rows;
    private TextView access, notice, data;
    private Button allow, add, folder;
    private Spinner vertex;
    private CheckBox interpreter;
    private boolean visible;
    private final Runnable tick = this::poll;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL); root.setFitsSystemWindows(true);
        int padding = Math.round(12 * getResources().getDisplayMetrics().density);
        root.setPadding(padding, padding, padding, padding);
        TextView title = new TextView(this); title.setTextSize(24); root.addView(title);
        try { library = Library.get(getApplicationContext()); }
        catch (IOException failure) {
            title.setText("DroiDDS could not open its private storage."); setContentView(root); return;
        }
        title.setText("DroiDDS " + library.version());
        notice = new TextView(this); root.addView(notice);
        if (library.unavailable != null) notice.setText("The native library did not load: " + library.unavailable);

        access = new TextView(this);
        access.setText("DroiDDS reads your games where you keep them. Allow it access to files to add a game.");
        root.addView(access);
        allow = button(root, "Allow file access", () -> {
            try {
                startActivity(new Intent(Settings.ACTION_MANAGE_APP_ALL_FILES_ACCESS_PERMISSION,
                        Uri.parse("package:" + getPackageName())));
            } catch (RuntimeException missing) {
                startActivity(new Intent(Settings.ACTION_MANAGE_ALL_FILES_ACCESS_PERMISSION));
            }
        });
        add = button(root, "Add game", () -> startActivityForResult(new Intent(this, BrowseActivity.class), PICK));
        // FableOne: Where logs and saves go: a folder the owner picks, so they
        // can be seen and kept, or the defaults until one is picked.
        data = new TextView(this); root.addView(data);
        folder = button(root, "Choose data folder", () -> startActivityForResult(
                new Intent(this, BrowseActivity.class).putExtra(BrowseActivity.FOLDERS, true), PICK_FOLDER));

        // FableOne: How games are run. These are for comparing; the defaults
        // are what a game should normally use.
        SharedPreferences saved = getPreferences(MODE_PRIVATE);
        TextView label = new TextView(this); label.setText("Vertex shaders"); root.addView(label);
        vertex = new Spinner(this);
        ArrayAdapter<String> choices = new ArrayAdapter<>(this, android.R.layout.simple_spinner_item,
                new String[]{"Automatic", "CPU", "GPU"});
        choices.setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item);
        vertex.setAdapter(choices); vertex.setSelection(Math.max(0, Math.min(2, saved.getInt("vertex", 0))));
        root.addView(vertex);
        interpreter = new CheckBox(this);
        interpreter.setText("Run in the interpreter instead of recompiled code (slow, for comparison)");
        interpreter.setChecked(saved.getBoolean("interpreter", false));
        root.addView(interpreter);

        rows = new LinearLayout(this); rows.setOrientation(LinearLayout.VERTICAL);
        ScrollView scrolling = new ScrollView(this); scrolling.addView(rows);
        root.addView(scrolling, new LinearLayout.LayoutParams(-1, 0, 1));
        setContentView(root);
    }

    private Button button(LinearLayout parent, String text, Runnable action) {
        Button button = new Button(this); button.setText(text); button.setAllCaps(false);
        button.setOnClickListener(view -> action.run());
        parent.addView(button, parent.getOrientation() == LinearLayout.HORIZONTAL
                ? new LinearLayout.LayoutParams(0, -2, 1) : new LinearLayout.LayoutParams(-1, -2));
        return button;
    }

    @Override protected void onResume() {
        super.onResume();
        if (library == null) return;
        visible = true; library.listen(this); changed(); poll();
    }

    @Override protected void onPause() {
        visible = false; main.removeCallbacks(tick);
        if (library != null) {
            library.listen(null);
            getPreferences(MODE_PRIVATE).edit().putInt("vertex", vertex.getSelectedItemPosition())
                    .putBoolean("interpreter", interpreter.isChecked()).apply();
        }
        super.onPause();
    }

    @Override protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (result != RESULT_OK || data == null || library == null) return;
        String picked = data.getStringExtra(BrowseActivity.PICKED);
        if (picked == null) return;
        if (request == PICK_FOLDER) {
            notice.setText(Storage.choose(getApplicationContext(), new File(picked)));
        } else if (request == PICK) {
            String problem = library.add(new File(picked));
            notice.setText(problem == null ? "Added. Recompile it to play." : problem);
        }
    }

    /** FableOne: While a recompile runs, shows how far it has got. */
    private void poll() {
        main.removeCallbacks(tick);
        Library.Job job = library.job();
        boolean working = job != null && !job.finished;
        if (working) getWindow().addFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_KEEP_SCREEN_ON);
        if (!working || !visible) return;
        int[] counts = job.counts();
        notice.setText(job.cancelling ? "Cancelling…"
                : counts[1] == 0 ? "Reading " + job.game.name + " and finding its code…"
                : "Recompiling " + job.game.name + ": " + (100L * counts[0] / counts[1]) + "% ("
                        + counts[0] + " of " + counts[1] + " functions)");
        main.postDelayed(tick, 250);
    }

    @Override public void changed() {
        boolean allowed = Environment.isExternalStorageManager();
        access.setVisibility(allowed ? View.GONE : View.VISIBLE);
        allow.setVisibility(allowed ? View.GONE : View.VISIBLE);
        Library.Job job = library.job();
        boolean working = job != null && !job.finished;
        add.setEnabled(allowed && !working && library.unavailable == null);
        String chosen = Storage.chosenPath(this);
        data.setText(chosen.isEmpty()
                ? "Logs go to the DroiDDS folder in internal storage; saves stay inside the app. Choose a data folder to keep both where you can see them."
                : "Logs and saves are in " + chosen);
        folder.setEnabled(allowed && !working && !playing());
        if (job != null && job.finished) notice.setText(job.game.note);
        rows.removeAllViews();
        if (library.games().isEmpty()) {
            TextView empty = new TextView(this);
            empty.setText("No games yet. Add a decrypted 3DS game file (.3ds, .cci, .cxi or .app).");
            rows.addView(empty);
        }
        for (Library.Game game : library.games()) {
            boolean ready = library.ready(game), mine = working && job.game == game;
            TextView name = new TextView(this); name.setTextSize(18); name.setText(game.name);
            name.setPadding(0, Math.round(12 * getResources().getDisplayMetrics().density), 0, 0);
            rows.addView(name);
            TextView detail = new TextView(this);
            detail.setText((mine ? "Recompiling…" : ready ? "Ready to play." : "Not recompiled yet.")
                    + (game.note.isEmpty() ? "" : " " + game.note) + "\n" + game.path);
            rows.addView(detail);
            LinearLayout actions = new LinearLayout(this);
            if (mine) {
                button(actions, "Cancel", () -> { job.cancel(); poll(); });
            } else {
                button(actions, "Play", () -> play(game)).setEnabled(!working && (ready || interpreter.isChecked()));
                button(actions, ready ? "Recompile again" : "Recompile", () -> { library.recompile(game); changed(); poll(); })
                        .setEnabled(!working && library.unavailable == null);
                button(actions, "Remove", () -> new AlertDialog.Builder(this)
                        .setMessage("Remove " + game.name + " from the library? Its saves and the game file are kept.")
                        .setPositiveButton("Remove", (dialog, which) -> { library.remove(game); changed(); })
                        .setNegativeButton("Keep", null).show()).setEnabled(!working);
            }
            rows.addView(actions);
        }
    }

    /** FableOne: Whether a game is running behind the library, in which case
     * its saves must not be moved from under it. */
    private boolean playing() {
        try { return GameController.get(getApplicationContext()).running(); }
        catch (Exception unavailable) { return false; }
    }

    private void play(Library.Game game) {
        boolean interpreted = interpreter.isChecked();
        if (!new File(game.path).isFile()) { notice.setText("The game file is no longer at " + game.path); return; }
        final String code;
        try { code = interpreted ? null : library.code(game).getPath(); }
        catch (IOException failure) { notice.setText("The recompiled code could not be found."); return; }
        startActivity(new Intent(this, GameActivity.class).putExtra(GameActivity.ROM, game.path)
                .putExtra(GameActivity.CODE, code).putExtra(GameActivity.PROGRAM, game.programId)
                .putExtra(GameActivity.LABEL, game.name)
                .putExtra(GameActivity.VERTEX, vertex.getSelectedItemPosition()));
    }
}

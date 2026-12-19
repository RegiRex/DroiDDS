//! CodexAstraUlt: Exported ownership/lifecycle checks use authored containers.
//! Private game data, existing saves and native title libraries are never inputs.

use super::*;
use droidds_runtime_probe::fixture;
use std::{fs, os::unix::fs::PermissionsExt, path::PathBuf};

static SERIAL: Mutex<()> = Mutex::new(());
static NEXT_FIXTURE: AtomicU64 = AtomicU64::new(0);

// FableOne: One authored game file and a save folder. Its code is only
// recompiled by the tests that ask for it; the rest run the interpreter.
struct Fixture {
    root: PathBuf,
    input: PathBuf,
    code: PathBuf,
    runtime: PathBuf,
    bytes: Vec<u8>,
}

impl Fixture {
    fn new(spin: bool) -> Self {
        let root = std::env::temp_dir().join(format!(
            "droidds-title-ffi-{}-{}",
            std::process::id(),
            NEXT_FIXTURE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        let input = root.join("original.cxi");
        let code = root.join("code.ddsaot");
        let runtime = root.join("runtime");
        fs::create_dir(&runtime).unwrap();
        fs::write(
            runtime.join("owner-save"),
            b"preserve original save sentinel",
        )
        .unwrap();
        let mut bytes = fixture::image(0, 0, false);
        if spin {
            bytes[0x800..0x804].copy_from_slice(&0xeaff_fffeu32.to_le_bytes());
        }
        fs::write(&input, &bytes).unwrap();
        fs::set_permissions(&input, fs::Permissions::from_mode(0o400)).unwrap();
        Self {
            root,
            input,
            code,
            runtime,
            bytes,
        }
    }

    fn open(&self) -> (u64, Value) {
        self.open_renderer(0)
    }

    // CodexAstraUlt: Exercise the C renderer discriminant independently from
    // the runtime enum, with a nonzero sentinel to detect stale ownership outputs.
    fn open_renderer(&self, renderer: u32) -> (u64, Value) {
        self.open_code(renderer, false)
    }

    fn open_code(&self, renderer: u32, native: bool) -> (u64, Value) {
        let input = CString::new(self.input.to_str().unwrap()).unwrap();
        let code = CString::new(self.code.to_str().unwrap()).unwrap();
        let runtime = CString::new(self.runtime.to_str().unwrap()).unwrap();
        let mut token = 42;
        // SAFETY: All pointers are backed by live distinct strings/u64.
        let report = unsafe {
            decode(droidds_game_open(
                input.as_ptr(),
                if native { code.as_ptr() } else { ptr::null() },
                runtime.as_ptr(),
                renderer,
                &mut token,
            ))
        };
        (token, report)
    }

    fn preserved(&self) {
        assert_eq!(fs::read(&self.input).unwrap(), self.bytes);
        assert_eq!(
            fs::read(self.runtime.join("owner-save")).unwrap(),
            b"preserve original save sentinel"
        );
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.root).unwrap();
    }
}

// CodexAstraUlt: Test cleanup closes only the token installed by its own open,
// including assertion unwinds; no fixture directory owns a production save.
struct OwnedToken(u64);
impl Drop for OwnedToken {
    fn drop(&mut self) {
        if self.0 != 0 {
            let _ = droidds_title_close(self.0);
        }
    }
}

unsafe fn decode(pointer: *mut c_char) -> Value {
    assert!(!pointer.is_null());
    // SAFETY: The just-returned owned JSON remains live until its matching free.
    let value = serde_json::from_str(unsafe { CStr::from_ptr(pointer) }.to_str().unwrap()).unwrap();
    unsafe { droidds_title_free(pointer) };
    value
}

fn report(token: u64) -> Value {
    // SAFETY: report returns an owned JSON allocation even for a stale token.
    unsafe { decode(droidds_title_report(token)) }
}

struct Buffers {
    top: Vec<u8>,
    bottom: Vec<u8>,
    pcm: Vec<i16>,
    metrics: Metrics,
}
impl Buffers {
    fn new() -> Self {
        Self {
            top: vec![0xa5; TOP_BYTES],
            bottom: vec![0x5a; BOTTOM_BYTES],
            pcm: vec![0x1234; PCM_SAMPLES],
            metrics: Metrics {
                frames: 91,
                cycles: 92,
                pcm_frames: 93,
                exited: 94,
                ready_mask: 95,
            },
        }
    }

    fn slice(&mut self, token: u64) -> i32 {
        // SAFETY: These owned buffers are aligned, disjoint and of exact size.
        unsafe {
            droidds_title_slice(
                token,
                0,
                0.0,
                0.0,
                0.0,
                0.0,
                0,
                0,
                0,
                self.top.as_mut_ptr(),
                self.top.len(),
                self.bottom.as_mut_ptr(),
                self.bottom.len(),
                self.pcm.as_mut_ptr(),
                self.pcm.len(),
                &mut self.metrics,
            )
        }
    }
}

#[test]
fn invalid_open_revokes_only_its_output_and_returns_owned_json() {
    let _serial = SERIAL.lock().unwrap();
    let mut token = 42;
    // SAFETY: Null path rejection precedes dereferencing any absent path.
    let value = unsafe {
        decode(droidds_game_open(
            ptr::null(),
            ptr::null(),
            ptr::null(),
            0,
            &mut token,
        ))
    };
    assert_eq!(value["status"], "failed");
    assert_eq!(token, 0);
    let value = unsafe {
        decode(droidds_game_open(
            ptr::null(),
            ptr::null(),
            ptr::null(),
            0,
            ptr::null_mut(),
        ))
    };
    assert_eq!(value["status"], "failed");
    unsafe { droidds_title_free(ptr::null_mut()) };
    assert_eq!(std::mem::size_of::<Metrics>(), 40);
    assert_eq!(std::mem::align_of::<Metrics>(), 8);
}

// CodexAstraUlt: New renderer discriminants must retain the C boundary's
// ownership rule: an invalid request clears only its token output, never the
// existing session, guest state, imported input or save storage.
#[test]
fn invalid_renderer_selection_does_not_replace_an_existing_owner() {
    let _serial = SERIAL.lock().unwrap();
    let fixture = Fixture::new(true);
    let (token, opened) = fixture.open();
    assert_eq!(opened["status"], "opened");
    let _owner = OwnedToken(token);
    let before = report(token);
    for renderer in [4, u32::MAX] {
        let (rejected, value) = fixture.open_renderer(renderer);
        assert_eq!(rejected, 0);
        assert_eq!(value["status"], "failed");
        assert_eq!(value["error"], "invalid renderer selection");
        assert_eq!(report(token), before);
        fixture.preserved();
    }
    assert_eq!(Buffers::new().slice(token), 0);
}

#[test]
fn paused_session_retains_state_and_yield_does_not_invent_pixels() {
    let _serial = SERIAL.lock().unwrap();
    let fixture = Fixture::new(true);
    let (token, opened) = fixture.open();
    assert_eq!(opened["status"], "opened", "{opened}");
    let token = OwnedToken(token);
    let mut buffers = Buffers::new();
    assert_eq!(droidds_title_pause(token.0), 0);
    let before = report(token.0);
    let untouched = buffers.metrics;
    assert_eq!(buffers.slice(token.0), -2);
    assert_eq!(buffers.metrics, untouched);
    assert_eq!(report(token.0)["cycles"], before["cycles"]);
    assert_eq!(droidds_title_resume(token.0), 0);
    assert_eq!(buffers.slice(token.0), 0);
    assert!(buffers.metrics.cycles > 0);
    assert_eq!(buffers.metrics.ready_mask, 0);
    assert_eq!(buffers.metrics.exited, 0);
    assert_eq!(buffers.metrics.pcm_frames, 0);
    assert!(buffers.top.iter().all(|byte| *byte == 0xa5));
    assert!(buffers.bottom.iter().all(|byte| *byte == 0x5a));
    assert!(buffers.pcm.iter().all(|sample| *sample == 0x1234));
    assert_eq!(report(token.0)["resume_count"], 1);
    fixture.preserved();
}

#[test]
fn invalid_capacities_overlap_and_input_reject_without_advancing_or_poisoning() {
    let _serial = SERIAL.lock().unwrap();
    let fixture = Fixture::new(true);
    let (token, opened) = fixture.open();
    assert_eq!(opened["status"], "opened", "{opened}");
    let token = OwnedToken(token);
    let mut b = Buffers::new();
    let before = report(token.0);
    let sentinel = b.metrics;
    for kind in [
        "capacity",
        "overlap",
        "axis",
        "touch",
        "buttons",
        "alignment",
    ] {
        let bottom = if kind == "overlap" {
            b.top.as_mut_ptr()
        } else {
            b.bottom.as_mut_ptr()
        };
        let metrics = if kind == "alignment" {
            (b.top.as_mut_ptr().wrapping_add(1)).cast()
        } else {
            &mut b.metrics
        };
        // SAFETY: Invalid shape/alignment is rejected before any write or guest
        // step; otherwise every buffer is a distinct live owned allocation.
        let status = unsafe {
            droidds_title_slice(
                token.0,
                if kind == "buttons" { 1 << 13 } else { 0 },
                if kind == "axis" { f32::NAN } else { 0.0 },
                0.0,
                0.0,
                0.0,
                320,
                0,
                u32::from(kind == "touch"),
                b.top.as_mut_ptr(),
                TOP_BYTES - usize::from(kind == "capacity"),
                bottom,
                BOTTOM_BYTES,
                b.pcm.as_mut_ptr(),
                PCM_SAMPLES,
                metrics,
            )
        };
        assert_eq!(status, -1, "{kind}");
        assert_eq!(b.metrics, sentinel);
        assert_eq!(report(token.0)["cycles"], before["cycles"]);
        assert_eq!(report(token.0)["status"], "running");
    }
    assert_eq!(b.slice(token.0), 0);
    fixture.preserved();
}

#[test]
fn stale_wrong_thread_and_competing_open_cannot_take_session_ownership() {
    let _serial = SERIAL.lock().unwrap();
    let fixture = Fixture::new(true);
    let (token, opened) = fixture.open();
    assert_eq!(opened["status"], "opened", "{opened}");
    let mut owned = OwnedToken(token);
    assert_eq!(droidds_title_close(token + 1), -1);
    assert_eq!(droidds_title_pause(token + 1), -1);
    let (other_token, rejected) = fixture.open();
    assert_eq!(other_token, 0);
    assert_eq!(rejected["status"], "failed");
    let input = fixture.input.clone();
    let runtime = fixture.root.join("competing-runtime");
    let runtime_check = runtime.clone();
    std::thread::spawn(move || {
        assert_eq!(report(token)["status"], "failed");
        assert_eq!(droidds_title_close(token), -1);
        assert_eq!(droidds_title_pause(token), -1);
        let input = CString::new(input.to_str().unwrap()).unwrap();
        let runtime = CString::new(runtime.to_str().unwrap()).unwrap();
        let mut other_token = 99;
        let result = unsafe {
            decode(droidds_game_open(
                input.as_ptr(),
                ptr::null(),
                runtime.as_ptr(),
                0,
                &mut other_token,
            ))
        };
        assert_eq!(result["status"], "failed");
        assert_eq!(other_token, 0);
    })
    .join()
    .unwrap();
    assert!(!runtime_check.exists());
    assert_eq!(Buffers::new().slice(token), 0);
    assert_eq!(droidds_title_close(token), 0);
    owned.0 = 0;
    assert_eq!(report(token)["status"], "failed");
    assert_eq!(Buffers::new().slice(token), -1);
    let (new_token, reopened) = fixture.open();
    assert_eq!(reopened["status"], "opened", "{reopened}");
    let _new_owned = OwnedToken(new_token);
    assert_ne!(token, new_token);
    fixture.preserved();
}

#[test]
fn original_guest_exit_is_reported_and_close_preserves_input_and_save() {
    let _serial = SERIAL.lock().unwrap();
    let fixture = Fixture::new(false);
    let (token, opened) = fixture.open();
    assert_eq!(opened["status"], "opened", "{opened}");
    let mut token = OwnedToken(token);
    let mut b = Buffers::new();
    for _ in 0..16 {
        assert_eq!(b.slice(token.0), 0);
        if b.metrics.exited == 1 {
            break;
        }
    }
    assert_eq!(b.metrics.exited, 1);
    // FableOne: 606 instructions, plus the wait for each of the five service
    // replies, which Zakuro v0.2.33 (upstream fdc20cf) has last about 39 us.
    assert_eq!(b.metrics.cycles, 52886);
    assert_eq!(b.metrics.ready_mask, 0);
    let result = report(token.0);
    assert_eq!(result["status"], "exited");
    assert_eq!(result["interpreted_instructions"], 606);
    assert_eq!(result["gpu"]["draw_calls"], 2);
    assert_eq!(droidds_title_close(token.0), 0);
    token.0 = 0;
    fixture.preserved();
}

// FableOne: The three calls a library needs, through the same boundary the
// app uses: say what a file is, recompile it with progress that can stop
// it, and play from the result.
#[test]
fn a_game_is_inspected_recompiled_and_played_through_the_boundary() {
    let _serial = SERIAL.lock().unwrap();
    let fixture = Fixture::new(false);
    let input = CString::new(fixture.input.to_str().unwrap()).unwrap();
    let output = CString::new(fixture.code.to_str().unwrap()).unwrap();
    let info = unsafe { decode(droidds_game_inspect(input.as_ptr())) };
    assert_eq!(info["status"], "readable", "{info}");
    assert_eq!(info["file_bytes"], fixture.bytes.len());
    assert!(info["code_bytes"].as_u64().unwrap() > 0);
    let not_a_game = CString::new(fixture.runtime.join("owner-save").to_str().unwrap()).unwrap();
    assert_eq!(
        unsafe { decode(droidds_game_inspect(not_a_game.as_ptr())) }["status"],
        "failed"
    );

    // told to stop before it starts, nothing is left behind
    let progress = RecompileProgress::default();
    progress.cancel.store(1, Ordering::Relaxed);
    let stopped = unsafe {
        decode(droidds_game_recompile(
            input.as_ptr(),
            output.as_ptr(),
            2,
            &progress,
        ))
    };
    assert_eq!(stopped["status"], "cancelled", "{stopped}");
    assert!(!fixture.code.exists());
    assert_eq!(fs::read_dir(&fixture.root).unwrap().count(), 2);

    let progress = RecompileProgress::default();
    let made = unsafe {
        decode(droidds_game_recompile(
            input.as_ptr(),
            output.as_ptr(),
            2,
            &progress,
        ))
    };
    assert_eq!(made["status"], "recompiled", "{made}");
    assert_eq!(made["program_id"], info["program_id"]);
    assert!(made["functions"].as_u64().unwrap() > 0);
    let total = progress.total.load(Ordering::Relaxed);
    assert!(total > 0 && progress.done.load(Ordering::Relaxed) == total);
    assert!(fixture.code.is_file());

    let (token, opened) = fixture.open_code(0, true);
    assert_eq!(opened["status"], "opened", "{opened}");
    assert_eq!(opened["native"], true);
    let _owner = OwnedToken(token);
    let mut buffers = Buffers::new();
    for _ in 0..64 {
        if buffers.slice(token) != 0 {
            break;
        }
    }
    let report = report(token);
    assert!(
        report["native_instructions"].as_u64().unwrap() > 0,
        "{report}"
    );
    assert!(report["code_hash"].is_string());
    fixture.preserved();
}

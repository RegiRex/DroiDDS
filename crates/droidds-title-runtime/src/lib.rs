//! CodexAstraUlt: An admitted, thread-owned title runtime keeps private imports
//! and durable saves separate. Cooperative slices yield without inventing frames.

mod admission;

use serde_json::{json, Value};
use std::{
    marker::PhantomData,
    path::Path,
    rc::Rc,
    time::{Duration, Instant},
};
use zakuro_common::Screen;
pub use zakuro_core::services::hid::{InputState, PadState};
// CodexAstraUlt: Callers choose vertex processing per session before Vulkan
// initializes; generated title libraries and their ABI remain unchanged.
pub use zakuro_core::VertexShading;
// FableOne: the app's choice of GPU driver, set before a game is opened.
pub use zakuro_core::use_vulkan_loader;
use zakuro_core::{services::hid, FramebufferPresentation, StepOutcome, System, CYCLES_PER_FRAME};

pub const AUDIO_SAMPLE_RATE: f64 = zakuro_core::AUDIO_SAMPLE_RATE;
pub const MAX_PCM_FRAMES: usize = 4096;
const SLICE_STEPS: u64 = 50_000;
const SLICE_WALL: Duration = Duration::from_millis(8);
const DISPATCH_CYCLES: u64 = 65_536;

// CodexAstraUlt: A missing screen buffer means no new guest frame completed.
// PCM is drained independently on every slice so slow startup cannot accumulate it.
pub struct Slice {
    pub top: Option<Vec<u8>>,
    pub bottom: Option<Vec<u8>>,
    pub pcm: Vec<[i16; 2]>,
    pub frames: u64,
    pub cycles: u64,
    pub exited: bool,
}

/// FableOne: The recompiled code a session keeps alive.
type Code = droidds_recompiler::Loaded;

/// FableOne: What a game opened from the library needs. `code` is the image
/// the recompiler made for this title on this device; without it the
/// interpreter runs everything. The renderer policy is independent of how
/// guest code is run.
/// FableOne: the file in a game's data folder its compiled pipelines are kept
/// in; the keys that say which pipelines to build go beside it, with `.keys`
pub const KEPT_PIPELINES: &str = "pipelines.bin";

/// FableOne: how long a game's loading waits at most for the pipelines built
/// ahead of its draws; a first session with many kept keys on a cold driver
/// cache can take seconds, and past this the game starts and they go on
const PREPARE_LONGEST: Duration = Duration::from_secs(20);

pub struct GameOptions<'a> {
    pub input: &'a Path,
    pub code: Option<&'a Path>,
    pub data_directory: &'a Path,
    pub hardware: bool,
    pub vertex_shading: VertexShading,
}

/// FableOne: What a report says a session ran, whichever way it was opened.
struct Identity {
    program_id: String,
    /// The hash the recompiled image carries of the code it was made from.
    code_hash: Option<String>,
}

pub struct Session {
    system: System,
    // FableOne: dropped after the system, whose library points into it
    _code: Option<Code>,
    identity: Identity,
    native: bool,
    hardware: bool,
    vertex_shading: VertexShading,
    device: Option<String>,
    /// FableOne: whether every pipeline known ahead was built while the game
    /// loaded, and how long that took; none without the GPU renderer
    prepared: Option<(bool, Duration)>,
    paused: bool,
    // CodexAstraUlt: Cooperative wall slices must not invent extra HID samples
    // or consume several button edges within one guest frame. Resource creation
    // is tracked separately so its first sample does not wait for a host yield.
    input_frame: Option<u64>,
    hid_frame: Option<u64>,
    failure: Option<String>,
    // CodexAstraUlt: One failure-time observation survives later lifecycle
    // calls; no guest payload strings, instruction words or growing trace remain.
    first_blocker: Option<Value>,
    slices: u64,
    yielded: u64,
    dispatches: u64,
    delivered_frames: u64,
    pcm_frames: u64,
    pcm_nonzero_frames: u64,
    pause_count: u64,
    resume_count: u64,
    debug_bytes_discarded: u64,
    slice_wall: Duration,
    // CodexAstraUlt: Separate synchronous scanout/readback from total core
    // work using two clock reads per completed frame, with no frame history.
    scanout_attempts: u64,
    scanout_wall: Duration,
    scanout_max_wall: Duration,
    // CodexAstraUlt: Core/native state belongs to one emulation owner. Tokens
    // may cross JNI, but the actual session cannot move to another Rust thread.
    _thread_owned: PhantomData<Rc<()>>,
}

impl Session {
    /// FableOne: Opens a game from the library: the title's own file, the code
    /// recompiled for it on this device, and where its saves live.
    pub fn open_game(options: GameOptions<'_>) -> Result<Self, String> {
        if !options.hardware && options.vertex_shading != VertexShading::Automatic {
            return Err("title_vertex_policy_requires_vulkan".into());
        }
        let (mut system, code, identity) = admission::load_game(&options)?;
        let device = if options.hardware {
            Some(
                system
                    .gpu
                    // CodexAstraUlt: This player reads fixed guest-sized planes
                    // through read_screen; remove unused upright captures while
                    // retaining native readback, rendering and guest visibility.
                    // FableOne: the game's pipelines and their keys are kept
                    // in its own data folder, so its next session builds them
                    // while it starts instead of on the frame path
                    .enable_hardware_renderer_keeping(
                        1,
                        None,
                        Some(options.data_directory.join(KEPT_PIPELINES)),
                        options.vertex_shading,
                        FramebufferPresentation::NativeReadback,
                    )
                    .map_err(|_| "title_vulkan_initialization_failed")?,
            )
        } else {
            None
        };
        // FableOne: while the game loads, the renderer builds the pipelines it
        // knows the game needs (the generic ones and the kept keys), so its
        // first frames compile none; at most PREPARE_LONGEST, after which the
        // rest go on in the background
        let started = std::time::Instant::now();
        let prepared = system
            .gpu
            .prepare_hardware(PREPARE_LONGEST)
            .map(|all| (all, started.elapsed()));
        let native = code.is_some();
        let mut session = Self::start(
            system,
            code,
            identity,
            native,
            options.hardware,
            options.vertex_shading,
            device,
        )?;
        session.prepared = prepared;
        Ok(session)
    }

    fn start(
        system: System,
        code: Option<Code>,
        identity: Identity,
        native: bool,
        hardware: bool,
        vertex_shading: VertexShading,
        device: Option<String>,
    ) -> Result<Self, String> {
        let session = Self {
            system,
            _code: code,
            identity,
            native,
            hardware,
            vertex_shading,
            device,
            prepared: None,
            paused: false,
            input_frame: None,
            hid_frame: None,
            failure: None,
            first_blocker: None,
            slices: 0,
            yielded: 0,
            dispatches: 0,
            delivered_frames: 0,
            pcm_frames: 0,
            pcm_nonzero_frames: 0,
            pause_count: 0,
            resume_count: 0,
            debug_bytes_discarded: 0,
            slice_wall: Duration::ZERO,
            scanout_attempts: 0,
            scanout_wall: Duration::ZERO,
            scanout_max_wall: Duration::ZERO,
            _thread_owned: PhantomData,
        };
        session.check_machine()?;
        Ok(session)
    }

    // CodexAstraUlt: Pausing releases held controls without advancing guest
    // execution or deleting runtime storage. Resume retains the same machine.
    pub fn pause(&mut self) {
        if !self.paused {
            self.pause_count += 1;
        }
        self.paused = true;
        self.system.set_input(InputState::default());
        hid::update(&mut self.system, InputState::default());
        // CodexAstraUlt: Pause releases immediately even midway through a
        // guest frame; resume starts a fresh input epoch at the same cycle.
        self.input_frame = None;
        self.hid_frame = None;
    }

    pub fn resume(&mut self) {
        if self.paused {
            self.resume_count += 1;
        }
        self.paused = false;
    }

    pub fn slice(&mut self, input: InputState) -> Result<Slice, String> {
        if let Some(failure) = &self.failure {
            return Err(failure.clone());
        }
        if self.paused {
            return Err("title_session_paused".into());
        }
        let started = Instant::now();
        let result = self.advance(input, SLICE_STEPS, SLICE_WALL);
        self.slice_wall += started.elapsed();
        if let Err(failure) = &result {
            // CodexAstraUlt: Capture only after the existing guard stops work.
            // A later report/pause never reclassifies the original observation.
            if self.first_blocker.is_none() {
                self.first_blocker = Some(self.observe_blocker(failure));
            }
            self.failure = Some(failure.clone());
        }
        result
    }

    // CodexAstraUlt: Guest cycles and dispatches cap useful work; wall checks
    // are cooperative between core calls, not a preemptive native-code watchdog.
    fn advance(
        &mut self,
        input: InputState,
        max_steps: u64,
        wall: Duration,
    ) -> Result<Slice, String> {
        if input.touch.is_some_and(|(x, y)| x >= 320 || y >= 240)
            || ![
                input.circle_x,
                input.circle_y,
                input.c_stick_x,
                input.c_stick_y,
                input.tilt[0],
                input.tilt[1],
            ]
            .into_iter()
            .all(f32::is_finite)
        {
            return Err("title_input_invalid".into());
        }
        // CodexAstraUlt: Replace per-slice HID publication with one latched
        // input per guest frame. Extra host yields cannot clear a press edge,
        // wrap the shared ring, signal extra events or alter sensor cadence.
        if self.input_frame != Some(self.system.frames) {
            self.system.set_input(input);
            self.input_frame = Some(self.system.frames);
        }
        self.publish_hid_sample();
        let frame = self.system.frames;
        let deadline = self.system.cpu.cycles.saturating_add(CYCLES_PER_FRAME);
        let started = Instant::now();
        self.check_machine()?;
        for _ in 0..max_steps {
            if self.system.exited
                || self.system.frames > frame
                || self.system.cpu.cycles >= deadline
                || started.elapsed() >= wall
            {
                break;
            }
            let limit = self
                .system
                .cpu
                .cycles
                .saturating_add(DISPATCH_CYCLES)
                .min(deadline);
            let outcome = self.system.step(Some(limit));
            self.dispatches += 1;
            self.debug_bytes_discarded += self.system.debug_output.len() as u64;
            self.system.debug_output.clear();
            if outcome == StepOutcome::Faulted {
                return Err("title_guest_fault".into());
            }
            self.check_machine()?;
            // CodexAstraUlt: GetIPCHandles can create HID midway through a
            // frame. Publish its initial state after that dispatch, without
            // letting a wall-clock yield decide when the guest first sees it.
            // Ordinary new frames wait for the caller's next latched input.
            if self.hid_frame.is_none() && self.system.frames == frame {
                self.publish_hid_sample();
            }
        }
        self.slices += 1;
        let complete = self.system.frames > frame;
        if !complete && !self.system.exited {
            self.yielded += 1;
        }
        let (top, bottom) = if complete {
            // CodexAstraUlt: This includes GPU synchronization, readback and
            // pixel conversion for both planes; it is not a pure GPU timer.
            let scanout_started = Instant::now();
            self.scanout_attempts += 1;
            let top = self.system.read_screen(Screen::Top);
            let bottom = self.system.read_screen(Screen::Bottom);
            let scanout_elapsed = scanout_started.elapsed();
            self.scanout_wall += scanout_elapsed;
            self.scanout_max_wall = self.scanout_max_wall.max(scanout_elapsed);
            if top.len() != 400 * 240 * 4 || bottom.len() != 320 * 240 * 4 {
                return Err("title_scanout_size_invalid".into());
            }
            self.delivered_frames += 1;
            (Some(top), Some(bottom))
        } else {
            (None, None)
        };
        let pcm = self.system.take_audio();
        if pcm.len() > MAX_PCM_FRAMES {
            return Err("title_audio_slice_capacity_exceeded".into());
        }
        self.pcm_frames += pcm.len() as u64;
        self.pcm_nonzero_frames += pcm.iter().filter(|sample| **sample != [0, 0]).count() as u64;
        self.check_machine()?;
        Ok(Slice {
            top,
            bottom,
            pcm,
            frames: self.system.frames,
            cycles: self.system.cpu.cycles,
            exited: self.system.exited,
        })
    }

    // CodexAstraUlt: This is bounded metadata work; no per-dispatch logging or
    // allocation is added while waiting for the guest to create HID resources.
    fn publish_hid_sample(&mut self) {
        if self.hid_frame != Some(self.system.frames)
            && self.system.services.hid.shared_memory_paddr != 0
        {
            let input = self.system.services.hid.input;
            hid::update(&mut self.system, input);
            self.hid_frame = Some(self.system.frames);
        }
    }

    // CodexAstraUlt: Unsupported execution and failed draws stop explicitly.
    // Accurate renderer fallback/resource admission stays visible in the report
    // and never silently qualifies a pure hardware rendering claim.
    fn check_machine(&self) -> Result<(), String> {
        if self.system.diagnostic_fault().is_some()
            || !self.system.unimplemented_svcs.is_empty()
            || !self.system.services.unimplemented.is_empty()
            || self.system.memory.fault_observation().0 != 0
            || !self.system.prefetch_aborts.is_empty()
            || !self.system.fatal_errors.is_empty()
        {
            return Err("title_runtime_blocker".into());
        }
        // CodexAstraUlt: Check the same live fields without cloning the full
        // hardware report after every dispatch. Keep machine/route/draw/fence
        // blocker priority unchanged; full evidence is still captured on export.
        let draw_failed = self.system.gpu.hardware_draw_failed();
        if draw_failed.is_some() != self.hardware {
            return Err("title_renderer_route_changed".into());
        }
        if draw_failed == Some(true) {
            return Err("title_renderer_draw_failed".into());
        }
        self.system.memory.verify_base_code_fence()
    }

    // CodexAstraUlt: Preserve the existing guard priority when several counters
    // appear in one core dispatch. This is the first observed stop cause, not
    // an inferred chronology within that dispatch. Only fixed metadata and a
    // bounded ASCII service identifier leave the runtime.
    fn observe_blocker(&self, failure: &str) -> Value {
        let mut observation = json!({
            "observed_pc":self.system.cpu.regs[15],
            "cycle":self.system.cpu.cycles,
        });
        // CodexAstraUlt: A direct input/transfer guard can return before the
        // machine checks. Existing counters must not override that actual cause.
        let explicit = match failure {
            "title_runtime_blocker" | "title_guest_fault" => None,
            "title_renderer_route_changed" => Some("renderer_route_changed"),
            "title_renderer_draw_failed" => Some("renderer_draw_failed"),
            "title_input_invalid" => Some("invalid_input"),
            "title_scanout_size_invalid" => Some("invalid_scanout"),
            "title_audio_slice_capacity_exceeded" => Some("audio_capacity"),
            value if value.starts_with("native_base_code_fence_") => Some("native_code_fence"),
            _ => Some("runtime_guard"),
        };
        if let Some(category) = explicit {
            observation["category"] = json!(category);
        } else if let Some(fault) = self.system.diagnostic_fault() {
            match fault {
                zakuro_core::DiagnosticFault::UndefinedInstruction { pc, thumb, .. } => {
                    observation["category"] = json!("undefined_instruction");
                    observation["fault_pc"] = json!(pc);
                    observation["thumb"] = json!(thumb);
                }
                zakuro_core::DiagnosticFault::Breakpoint { pc, .. } => {
                    observation["category"] = json!("breakpoint");
                    observation["fault_pc"] = json!(pc);
                }
                zakuro_core::DiagnosticFault::NativeCodeFence { pc } => {
                    observation["category"] = json!("native_code_fence");
                    observation["fault_pc"] = json!(pc);
                }
            }
        } else if let Some(number) = self.system.unimplemented_svcs.first() {
            observation["category"] = json!("unsupported_svc");
            observation["svc"] = json!(number);
            observation["distinct_svcs"] = json!(self.system.unimplemented_svcs.len());
            observation["selection"] = json!("lowest_svc_number");
        } else if let Some(((service, command), count)) =
            self.system.services.unimplemented.first_key_value()
        {
            // CodexAstraUlt: Service identifiers are diagnostic metadata, but
            // malformed names must not export a guest-provided arbitrary string.
            let name: String = service
                .bytes()
                .take(16)
                .map(|byte| match byte {
                    b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b':' | b'_' | b'-' | b'.' => {
                        char::from(byte)
                    }
                    _ => '?',
                })
                .collect();
            observation["category"] = json!("unsupported_service");
            observation["service"] = json!(name);
            observation["service_truncated"] = json!(service.len() > 16);
            observation["command"] = json!(command);
            observation["request_count"] = json!(count);
            observation["distinct_commands"] = json!(self.system.services.unimplemented.len());
            observation["selection"] = json!("lowest_service_and_command");
        } else if self.system.memory.fault_observation().0 != 0 {
            observation["category"] = json!("memory_fault");
            observation["memory_faults"] = self.memory_fault_observation();
        } else if let Some((address, count)) = self.system.prefetch_aborts.first_key_value() {
            observation["category"] = json!("prefetch_abort");
            observation["address"] = json!(address);
            observation["abort_count"] = json!(count);
            observation["distinct_addresses"] = json!(self.system.prefetch_aborts.len());
            observation["selection"] = json!("lowest_address");
        } else if !self.system.fatal_errors.is_empty() {
            observation["category"] = json!("guest_fatal_error");
            observation["count"] = json!(self.system.fatal_errors.len());
        } else {
            observation["category"] = json!(if failure == "title_guest_fault" {
                "guest_fault"
            } else {
                "runtime_guard"
            });
        }
        observation
    }

    // CodexAstraUlt: Page cardinality is not an access total. Retain one
    // address/count sample without claiming it was the earliest fault.
    fn memory_fault_observation(&self) -> Value {
        let (pages, sample) = self.system.memory.fault_observation();
        json!({"distinct_pages":pages,"selection":"lowest_page_address",
            "sample":sample.map(|(page, count)|json!({"page_address":page,"access_count":count}))})
    }

    // CodexAstraUlt: A fixed-size aggregate replaces per-frame logs. It carries
    // identities and progress, never raw title bytes, pixels, PCM or local paths.
    pub fn report(&self) -> Value {
        // CodexAstraUlt: Identify a CPU blocker without exporting its original
        // instruction word or an arbitrary guest-provided debug string.
        let fault = self.system.diagnostic_fault().map(|fault| match fault {
            zakuro_core::DiagnosticFault::UndefinedInstruction { pc, thumb, .. } => {
                json!({"kind":"undefined_instruction","pc":pc,"thumb":thumb})
            }
            zakuro_core::DiagnosticFault::Breakpoint { pc, .. } => {
                json!({"kind":"breakpoint","pc":pc})
            }
            zakuro_core::DiagnosticFault::NativeCodeFence { pc } => {
                json!({"kind":"native_code_fence","pc":pc})
            }
        });
        let callbacks = self
            .system
            .recompiled
            .as_ref()
            .map_or(0, |library| library.fallbacks());
        // CodexAstraUlt: Retain actual blend/logic capability selection so the
        // static-state route used by Thor can be required in host qualification.
        // CodexAstraUlt: Retained surfaces counts unique cache entries at report
        // time; it is not a byte, dirty/active surface or leak measurement.
        let hardware = self.system.gpu.hardware_diagnostics().map(|gpu| {
            let mut hardware = json!({
            "recorded_draws":gpu.recorded_draws,"submissions":gpu.submissions,
            "draw_errors":gpu.draw_errors,"software_raster_fallbacks":gpu.software_raster_fallbacks,
            "resource_limit_events":gpu.resource_limit_events,"compiler_outstanding":gpu.compiler_outstanding,
            "compiler_peak":gpu.compiler_peak,"compiler_deferred":gpu.compiler_deferred,
            "compiler_failures":gpu.compiler_failures,"retained_shader_bytes":gpu.retained_shader_bytes,
            // FableOne: the pipeline keys kept from earlier sessions, how many
            // pipelines were built ahead of their draws, and keys new this session
            "kept_keys_loaded":gpu.kept_keys_loaded,"kept_keys_prebuilt":gpu.kept_keys_prebuilt,
            "kept_keys_new":gpu.kept_keys_new,
            "pipelines_prepared":self.prepared.map(|(all, _)| all),
            "pipelines_prepare_ms":self.prepared.map(|(_, took)| took.as_millis() as u64),
            // FableOne: draws that waited for a pipeline to compile in play,
            // and the longest wait; both must stay 0
            "compile_waits":gpu.compile_waits,
            "compile_wait_longest_ms":gpu.compile_wait_longest.as_secs_f64() * 1000.0,
            "retained_translations":gpu.retained_translations,"retained_modules":gpu.retained_modules,
            "retained_pipelines":gpu.retained_pipelines,"retained_surfaces":gpu.retained_surfaces,
            // CodexAstraUlt: Deferred tiled work remains an accepted GPU
            // transfer; a bounded-cap flush is a submission, not skipped work.
            "deferred_tiled_transfers":gpu.deferred_tiled_transfers,
            "deferred_transfer_flushes":gpu.deferred_transfer_flushes,
            // CodexAstraUlt: Recorded capture operations and the immutable
            // consumer contract distinguish removed presentation work from
            // skipped guest rendering. These counts are not GPU completions.
            "framebuffer_presentation":gpu.framebuffer_presentation.as_str(),
            "native_captures":gpu.native_captures,
            "screen_captures":gpu.screen_captures,
            "upright_image_captures":gpu.upright_image_captures,
            "skipped_screen_captures":gpu.skipped_screen_captures,
            "vertex_shading_on_gpu":gpu.vertex_shading_on_gpu,
            "vertex_shading_policy":gpu.vertex_shading_policy.as_str(),
            "gpu_vertex_draws":gpu.gpu_vertex_draws,"placed_vertex_draws":gpu.placed_vertex_draws,
            // FableOne: whether the driver refused the interpreting vertex
            // shader, and how many draws went back to the CPU because of it.
            "vertex_interpreter_rejected":gpu.vertex_interpreter_rejected,
            "gpu_vertex_deferred_draws":gpu.gpu_vertex_deferred_draws,
            "last_resource_limit":gpu.last_resource_limit,
            "dynamic_blend":gpu.dynamic_blend,"dynamic_logic_op":gpu.dynamic_logic_op,
            "last_error":gpu.last_error.as_ref().map(|value|value.chars().take(256).collect::<String>())});
            // CodexAstraUlt: Keep the first actual pipeline failure in each
            // bounded context. Stage/module identities and the static state
            // survive later fallback attempts without exposing shader contents.
            hardware["pipeline_failures"] = json!(&gpu.pipeline_failures);
            // CodexAstraUlt: Display phases are subsets of hardware-attempt
            // time. Readback waits/stores also occur within reconciliation or
            // draws; nested scopes must not be summed with their parents.
            let work = &gpu.transfer_work;
            let nanos = |wall: Duration| wall.as_nanos().min(u64::MAX as u128) as u64;
            hardware["transfer_work"] = json!({
                "reconciliation_wall_nanoseconds":nanos(work.reconciliation),
                "transfer_recording_wall_nanoseconds":nanos(work.transfer_recording),
                "native_capture_wall_nanoseconds":nanos(work.native_capture),
                "presentation_capture_wall_nanoseconds":nanos(work.presentation_capture),
                "submission_wall_nanoseconds":nanos(work.submission),
                "readback_wait_wall_nanoseconds":nanos(work.readback_wait),
                "readback_store_wall_nanoseconds":nanos(work.readback_store),
                "readback_wait_calls":work.readback_wait_calls,
                "readback_store_calls":work.readback_store_calls
            });
            hardware
        });
        let mut report = json!({"schema_version":1,"kind":"droidds_title_session","program_id":self.identity.program_id,
            "code_hash":self.identity.code_hash,
            "status":if self.failure.is_some(){"failed"}else if self.system.exited{"exited"}else if self.paused{"paused"}else{"running"},
            "error":self.failure,"native":self.native,"native_scope":"immutable_base_modules_interpreted",
            "renderer":if self.hardware{"vulkan"}else{"software"},"device":self.device,
            "model":if self.system.config.new3ds{"new"}else{"old"},"resolution_scale":1,
            "sample_rate":AUDIO_SAMPLE_RATE,"slices":self.slices,"yielded_slices":self.yielded,
            "dispatches":self.dispatches,"cycles":self.system.cpu.cycles,"frames":self.system.frames,
            "frames_delivered":self.delivered_frames,"interpreted_instructions":self.system.interpreted_instructions,
            "compiled_dispatch_instructions":self.system.recompiled_instructions,
            "callback_interpreted_instructions":callbacks,
            "native_instructions":self.system.recompiled_instructions.saturating_sub(callbacks),
            "pcm_frames":self.pcm_frames,"pcm_nonzero_frames":self.pcm_nonzero_frames,
            "pause_count":self.pause_count,"resume_count":self.resume_count,
            "debug_bytes_discarded":self.debug_bytes_discarded,
            "slice_wall_nanoseconds":self.slice_wall.as_nanos().min(u64::MAX as u128) as u64,
            "gpu":{"command_lists":self.system.gpu.command_lists,"draw_calls":self.system.gpu.draw_calls,
                "vertices_drawn":self.system.gpu.vertices_drawn,"hardware":hardware},
            "memory_used_bytes":self.system.memory.phys.region_used(zakuro_core::memory::MemoryRegion::Application),
            "diagnostic_fault":fault,
            "live_pc":self.system.cpu.regs[15],"unsupported_svcs":self.system.unimplemented_svcs.len(),
            "unsupported_services":self.system.services.unimplemented.len(),"prefetch_aborts":self.system.prefetch_aborts.len(),
            "fatal_errors":self.system.fatal_errors.len(),"cooperative_slice_wall_limit_ms":8});
        // CodexAstraUlt: Append bounded failure metadata without expanding the
        // existing report macro past Rust's default recursion limit.
        report["first_blocker"] = self.first_blocker.clone().unwrap_or(Value::Null);
        report["memory_faults"] = self.memory_fault_observation();
        // CodexAstraUlt: Preserve the existing total slice time while exposing
        // its scanout subset; these counters never change pacing or skip draws.
        report["scanout"] = json!({"attempts":self.scanout_attempts,
            "wall_nanoseconds":self.scanout_wall.as_nanos().min(u64::MAX as u128) as u64,
            "max_wall_nanoseconds":self.scanout_max_wall.as_nanos().min(u64::MAX as u128) as u64});
        // CodexAstraUlt: Retain the existing command-list wall timer's scope.
        // It includes CPU vertex processing,
        // command recording and waits, and is not a GPU execution timestamp.
        report["gpu"]["command_processing_wall_nanoseconds"] =
            json!(self.system.gpu.busy.as_nanos().min(u64::MAX as u128) as u64);
        // CodexAstraUlt: Transfer phases are fixed nested host-wall scopes,
        // already included in their enclosing GSP/SVC work. Hardware acceptance
        // is separate from attempts; software synchronization includes readback
        // and its copy phase includes allocation, reads, conversion and writes.
        let transfer = self.system.gpu.transfer_processing_diagnostics();
        let nanos = |wall: std::time::Duration| wall.as_nanos().min(u64::MAX as u128) as u64;
        // FableOne: The transfer requests the game repeats, most time first,
        // so the next change targets the ones that cost the most. The three
        // words are the request's own: sizes and flags, or bytes and gaps.
        let shapes = self.system.gpu.transfer_shapes();
        let mut listed: Vec<_> = shapes.shapes.iter().collect();
        listed.sort_by_key(|shape| std::cmp::Reverse(shape.wall));
        report["gpu"]["transfer_shapes"] = json!({
            "other_calls":shapes.other_calls,
            "other_wall_nanoseconds":nanos(shapes.other_wall),
            "shapes":listed.iter().map(|shape| json!({
                "kind":if shape.display {"display"} else {"texture"},
                "on_gpu":shape.on_gpu,
                "input":format!("{:08x}", shape.input),
                "output":format!("{:08x}", shape.output),
                "words":shape.words.map(|word| format!("{word:08x}")),
                "calls":shape.calls,
                "wall_nanoseconds":nanos(shape.wall),
            })).collect::<Vec<_>>(),
        });
        report["gpu"]["transfer_processing"] = json!({
            "display": {
                "calls":transfer.display.calls,
                "wall_nanoseconds":nanos(transfer.display.wall),
                "hardware_attempts":transfer.display.hardware_attempts,
                "hardware_accepted":transfer.display.hardware_accepted,
                "hardware_fallbacks":transfer.display.hardware_fallbacks,
                "hardware_errors":transfer.display.hardware_errors,
                "hardware_tiled":transfer.display.hardware_tiled,
                "hardware_linear":transfer.display.hardware_linear,
                "hardware_wall_nanoseconds":nanos(transfer.display.hardware_wall),
                "software_calls":transfer.display.software_calls,
                "software_empty":transfer.display.software_empty,
                "input_sync_wall_nanoseconds":nanos(transfer.display.input_sync_wall),
                "output_sync_wall_nanoseconds":nanos(transfer.display.output_sync_wall),
                "software_copy_wall_nanoseconds":nanos(transfer.display.software_copy_wall)
            },
            "texture": {
                "calls":transfer.texture.calls,
                "contiguous_calls":transfer.texture.contiguous_calls,
                "strided_calls":transfer.texture.strided_calls,
                "wall_nanoseconds":nanos(transfer.texture.wall),
                "input_sync_wall_nanoseconds":nanos(transfer.texture.input_sync_wall),
                "output_sync_wall_nanoseconds":nanos(transfer.texture.output_sync_wall),
                "copy_wall_nanoseconds":nanos(transfer.texture.copy_wall)
            }
        });
        // CodexAstraUlt: Fixed SVC/frame/audio scopes locate work outside
        // command processing without an instruction timer. Their inclusive wall
        // totals overlap command time by the separately recorded nested subset;
        // subtract that subset before combining these with existing GPU totals.
        let core_work = self.system.core_work_diagnostics();
        let timing_value = |work: &zakuro_core::CoreWorkTiming| {
            json!({
            "calls":work.calls,
            "wall_nanoseconds":work.wall.as_nanos().min(u64::MAX as u128) as u64,
            "nested_command_wall_nanoseconds":work.nested_command_wall.as_nanos().min(u64::MAX as u128) as u64})
        };
        for (name, work) in [
            ("svc", &core_work.svc),
            ("frame", &core_work.frame),
            ("audio", &core_work.audio),
        ] {
            report["core_work"][name] = timing_value(work);
        }
        // CodexAstraUlt: Export only observed slots from fixed tables. Numbered
        // SVC rows partition their parent; IPC and direct/queued GSP tables are
        // nested children and must not be added to each other or to core time.
        // No guest names, request words, addresses or growing trace leave here.
        report["core_work"]["svc_by_number"] = Value::Array(
            core_work
                .svc_by_number
                .iter()
                .enumerate()
                .filter(|(_, work)| work.calls != 0)
                .map(|(number, work)| {
                    let mut value = timing_value(work);
                    value["number"] = if number < 128 {
                        json!(number)
                    } else {
                        Value::Null
                    };
                    value
                })
                .collect(),
        );
        for (name, labels, rows) in [
            (
                "ipc_by_service",
                &zakuro_core::CoreWorkDiagnostics::IPC_SERVICE_NAMES[..],
                &core_work.ipc_by_service[..],
            ),
            (
                "gsp_direct",
                &zakuro_core::CoreWorkDiagnostics::GSP_OPERATION_NAMES[..],
                &core_work.gsp_direct[..],
            ),
            (
                "gsp_queued",
                &zakuro_core::CoreWorkDiagnostics::GSP_OPERATION_NAMES[..],
                &core_work.gsp_queued[..],
            ),
        ] {
            let values: serde_json::Map<String, Value> = labels
                .iter()
                .zip(rows)
                .filter(|(_, work)| work.calls != 0)
                .map(|(label, work)| ((*label).to_owned(), timing_value(work)))
                .collect();
            report["core_work"][name] = Value::Object(values);
        }
        // CodexAstraUlt: Export aggregate CPU vertex batch timing. This
        // command-processing subset includes VS/GS execution, packing and worker
        // joins; it excludes attribute decoding, clipping and Vulkan work.
        let vertices = self.system.gpu.vertex_processing_diagnostics();
        report["gpu"]["vertex_processing"] = json!({
            "cpu_batches":vertices.cpu_batches,
            "cpu_vertex_inputs":vertices.cpu_vertex_inputs,
            "cpu_wall_nanoseconds":vertices.cpu_processing_wall.as_nanos().min(u64::MAX as u128) as u64,
            // CodexAstraUlt: These fixed counters distinguish geometry and
            // threshold-selected parallel batches; the timers are separate,
            // disjoint command subsets, not additional GPU execution time.
            "cpu_geometry_batches":vertices.cpu_geometry_batches,
            "cpu_parallel_vertex_batches":vertices.cpu_parallel_vertex_batches,
            "input_decode_batches":vertices.input_decode_batches,
            "input_decode_wall_nanoseconds":vertices.input_decode_wall.as_nanos().min(u64::MAX as u128) as u64,
            "placement_batches":vertices.placement_batches,
            "placement_wall_nanoseconds":vertices.placement_wall.as_nanos().min(u64::MAX as u128) as u64});
        // CodexAstraUlt: The requested per-session policy is separate from the
        // selected hardware flag and actual path counters; fallbacks remain visible.
        report["vertex_shading_policy"] = json!(self.vertex_shading.as_str());
        report
    }
}

#[cfg(test)]
mod tests;

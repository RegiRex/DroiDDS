//! FableOne: Recompiles a 3DS title's ARM and Thumb code straight into native machine
//! code, with no C compiler in between, so it can run on the device that
//! plays the game.
//!
//! 3dsrecomp finds the title's functions. This crate turns each into
//! Cranelift IR, compiles that for the target, and links the results into
//! one position independent [`Image`]: machine code plus a table of the guest
//! addresses execution can enter at. The code runs against the same interface
//! as 3dsrecomp's generated C (`recomp_abi`), so the runtime hosts it the
//! same way and anything not recompiled still falls back to the interpreter.
//!
//! An image can be kept in a file and loaded again without recompiling.

#![allow(deprecated)] // the `_imm` builder helpers, whose masking is what is wanted here

mod arm;
mod exec;
mod thumb;
pub mod title;
mod translate;
mod vfp;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;

use cranelift_codegen::binemit::Reloc;
use cranelift_codegen::control::ControlPlane;
use cranelift_codegen::ir::{self, ExternalName};
use cranelift_codegen::isa::{self, OwnedTargetIsa};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_codegen::{Context, FinalizedRelocTarget};
use cranelift_frontend::FunctionBuilderContext;
use recomp3ds::codegen::{containers, recompiles, OWN_FUNCTION};
use recomp3ds::discover::{Analysis, Function, Mode, Program};

pub use exec::Loaded;

/// FableOne: The processor an image's code is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    Aarch64,
    X86_64,
}

impl Arch {
    /// FableOne: The one this program runs on, if images can be made for it.
    pub fn host() -> Option<Arch> {
        if cfg!(target_arch = "aarch64") {
            Some(Arch::Aarch64)
        } else if cfg!(target_arch = "x86_64") {
            Some(Arch::X86_64)
        } else {
            None
        }
    }

    fn tag(self) -> u32 {
        match self {
            Arch::Aarch64 => 1,
            Arch::X86_64 => 2,
        }
    }

    fn triple(self) -> &'static str {
        match self {
            Arch::Aarch64 => "aarch64-unknown-linux-gnu",
            Arch::X86_64 => "x86_64-unknown-linux-gnu",
        }
    }
}

fn target(arch: Arch) -> Result<OwnedTargetIsa, String> {
    let mut flags = settings::builder();
    for (name, value) in
        [("opt_level", "speed"), ("is_pic", "true"), ("enable_verifier", "false"), ("unwind_info", "false")]
    {
        flags.set(name, value).map_err(|e| e.to_string())?;
    }
    let triple: target_lexicon::Triple = arch.triple().parse().map_err(|e| format!("{e}"))?;
    isa::lookup(triple).map_err(|e| e.to_string())?.finish(settings::Flags::new(flags)).map_err(|e| e.to_string())
}

/// FableOne: What a compilation did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stats {
    /// FableOne: Guest functions compiled.
    pub functions: u32,
    /// FableOne: Guest instructions in them.
    pub instructions: u32,
    /// FableOne: Those left to the interpreter one at a time.
    pub interpreted: u32,
}

/// FableOne: Raised whenever the code this crate generates changes, so images made
/// by an older recompiler are made again rather than run.
/// FableOne: 2 since entry functions return a u32, as recomp-abi 8 calls them.
pub const REVISION: u32 = 2;

/// FableOne: The recomp-abi version the generated code is made for. It sends
/// every svc to the host's loop and never calls Host::svc, which is version 4,
/// the oldest one Zakuro v0.2.33 still runs. `recomp_abi::ABI` (8) would tell
/// Zakuro it may answer svcs inside the code, which this code cannot do.
pub const CODE_ABI: u32 = recomp_abi::OLDEST_ABI;

/// FableOne: The hash an image carries of the code it was made from, 64-bit FNV-1a,
/// which a host compares with the code it is about to run.
pub fn code_hash(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |hash, &byte| (hash ^ byte as u64).wrapping_mul(0x0100_0000_01B3))
}

/// FableOne: A title's code, recompiled for one processor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    pub arch: Arch,
    /// FableOne: The title the code belongs to, zero when nobody said.
    pub program_id: u64,
    /// FableOne: [`code_hash`] of the text segment the code was made from.
    pub code_hash: u64,
    /// FableOne: Machine code, position independent.
    pub code: Vec<u8>,
    /// FableOne: Every guest address execution can enter at, bit 0 set for Thumb, with
    /// the offset in `code` of the function that runs it, sorted by address.
    pub entries: Vec<(u32, u32)>,
    pub stats: Stats,
}

const MAGIC: &[u8; 8] = b"DDSAOT\x01\0";
/// FableOne: The magic, eight words and the two identities.
const HEADER: usize = 56;

impl Image {
    /// FableOne: The image as the bytes of a file.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(HEADER + self.entries.len() * 8 + self.code.len());
        bytes.extend_from_slice(MAGIC);
        for word in [
            self.arch.tag(),
            CODE_ABI,
            self.entries.len() as u32,
            self.code.len() as u32,
            self.stats.functions,
            self.stats.instructions,
            self.stats.interpreted,
            REVISION,
        ] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        bytes.extend_from_slice(&self.program_id.to_le_bytes());
        bytes.extend_from_slice(&self.code_hash.to_le_bytes());
        for &(address, offset) in &self.entries {
            bytes.extend_from_slice(&address.to_le_bytes());
            bytes.extend_from_slice(&offset.to_le_bytes());
        }
        bytes.extend_from_slice(&self.code);
        bytes
    }

    /// FableOne: Reads an image back, turning down anything that is not one, was made
    /// for another interface, or does not hold together.
    pub fn from_bytes(bytes: &[u8]) -> Result<Image, String> {
        let word = |index: usize| -> Result<u32, String> {
            let at = 8 + index * 4;
            bytes
                .get(at..at + 4)
                .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                .ok_or_else(|| "truncated image".to_owned())
        };
        if bytes.get(..8) != Some(MAGIC.as_slice()) {
            return Err("not a DroiDDS code image".into());
        }
        let arch = match word(0)? {
            1 => Arch::Aarch64,
            2 => Arch::X86_64,
            other => return Err(format!("unknown processor {other}")),
        };
        if word(1)? != CODE_ABI {
            return Err(format!("made for version {} of the interface, this is {CODE_ABI}", word(1)?));
        }
        if word(7)? != REVISION {
            return Err(format!("made by revision {} of the recompiler, this is {REVISION}", word(7)?));
        }
        let long = |at: usize| -> Result<u64, String> {
            bytes
                .get(at..at + 8)
                .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
                .ok_or_else(|| "truncated image".to_owned())
        };
        let (program_id, code_hash) = (long(40)?, long(48)?);
        let (count, size) = (word(2)? as usize, word(3)? as usize);
        let table = HEADER;
        let code_at = count.checked_mul(8).and_then(|n| n.checked_add(table)).ok_or("entry table too large")?;
        if code_at.checked_add(size) != Some(bytes.len()) {
            return Err("image size does not match its header".into());
        }
        let mut entries = Vec::with_capacity(count);
        for chunk in bytes[table..code_at].as_chunks::<8>().0 {
            let address = u32::from_le_bytes(chunk[..4].try_into().unwrap());
            let offset = u32::from_le_bytes(chunk[4..].try_into().unwrap());
            if offset as usize >= size.max(1) {
                return Err("entry outside the code".into());
            }
            if entries.last().is_some_and(|&(last, _)| last >= address) {
                return Err("entries out of order".into());
            }
            entries.push((address, offset));
        }
        Ok(Image {
            arch,
            program_id,
            code_hash,
            code: bytes[code_at..].to_vec(),
            entries,
            stats: Stats { functions: word(4)?, instructions: word(5)?, interpreted: word(6)? },
        })
    }
}

/// FableOne: What a compilation that was told to stop fails with.
pub const CANCELLED: &str = "recompiling was cancelled";

/// FableOne: How a compilation is going, for whoever shows it.
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

/// FableOne: A call to another function of the image: where it is in the caller, how
/// it is encoded, the function called and the addend.
type Call = (u32, Reloc, u32, i64);

struct Compiled {
    code: Vec<u8>,
    calls: Vec<Call>,
    interpreted: u32,
    labels: BTreeSet<u32>,
}

fn emit(isa: &dyn isa::TargetIsa, func: ir::Function, context: &mut Context) -> Result<(Vec<u8>, Vec<Call>), String> {
    context.clear();
    context.func = func;
    context.compile(isa, &mut ControlPlane::default()).map_err(|e| format!("{:?}", e.inner))?;
    let compiled = context.compiled_code().expect("just compiled");
    let code = compiled.code_buffer().to_vec();
    let mut calls = Vec::new();
    for reloc in compiled.buffer.relocs() {
        let FinalizedRelocTarget::ExternalName(ExternalName::User(name)) = &reloc.target else {
            return Err(format!("unexpected relocation target {:?}", reloc.target));
        };
        let name = &context.func.params.user_named_funcs()[*name];
        calls.push((reloc.offset, reloc.kind, name.index, reloc.addend));
    }
    Ok((code, calls))
}

/// FableOne: How far an ARM64 call reaches, and how often the image gets an
/// island of relays for the calls that have to go further. A game the size
/// of Luigi's Mansion: Dark Moon makes more code than one call can cross.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Reach {
    /// Calls no further than this go straight to their function.
    pub direct: i64,
    /// Code laid down between one island and the next.
    pub island_every: usize,
}

impl Reach {
    /// A `bl` reaches 128 MiB either way. Islands 64 MiB apart leave every
    /// call site within reach of one.
    pub(crate) const NORMAL: Reach = Reach { direct: (1 << 27) - (1 << 20), island_every: 64 << 20 };
}

/// One relay: load the function's address relative to here, and jump. x16
/// is the register calls are allowed to lose.
const RELAY_BYTES: usize = 12;

/// FableOne: The three instructions of a relay at `at` that jump to `target`,
/// both offsets in an image loaded on a page boundary.
fn relay(at: usize, target: usize) -> [u32; 3] {
    let pages = (target as i64 >> 12) - (at as i64 >> 12);
    let (low, high) = ((pages & 3) as u32, ((pages >> 2) & 0x7FFFF) as u32);
    [
        0x9000_0010 | low << 29 | high << 5,           // adrp x16, target's page
        0x9100_0210 | ((target & 0xFFF) as u32) << 10, // add x16, x16, offset in the page
        0xD61F_0200,                                   // br x16
    ]
}

/// FableOne: Recompiles a program for a processor. `progress` hears about each
/// function as it is finished, from whichever thread finished it, and stops
/// the work by answering false.
pub fn compile(
    program: &Program,
    analysis: &Analysis,
    arch: Arch,
    threads: usize,
    progress: &(dyn Fn(Progress) -> bool + Sync),
) -> Result<Image, String> {
    compile_with(program, analysis, arch, threads, progress, Reach::NORMAL)
}

pub(crate) fn compile_with(
    program: &Program,
    analysis: &Analysis,
    arch: Arch,
    threads: usize,
    progress: &(dyn Fn(Progress) -> bool + Sync),
    reach: Reach,
) -> Result<Image, String> {
    let isa = target(arch)?;
    let isa = &*isa;

    // the same functions, each in the same home, as the C generator makes
    let mut functions: BTreeMap<u32, &Function> =
        analysis.functions.iter().filter(|&(&entry, f)| recompiles(entry, f)).map(|(&e, f)| (e, f)).collect();
    let contained: BTreeMap<u32, u32> = containers(&functions)
        .into_iter()
        .filter(|(entry, _)| functions[entry].instructions.len() > OWN_FUNCTION)
        .collect();
    let homes: Vec<(u32, Mode, u32)> =
        functions.iter().map(|(&entry, f)| (entry, f.mode, contained.get(&entry).copied().unwrap_or(entry))).collect();
    functions.retain(|entry, _| !contained.contains_key(entry));
    let list: Vec<(u32, &Function)> = functions.iter().map(|(&entry, &f)| (entry, f)).collect();
    // the image's function 0 is the lookup call, the guest's follow in order
    let index_of: BTreeMap<u32, u32> = list.iter().enumerate().map(|(i, &(entry, _))| (entry, i as u32 + 1)).collect();
    let callable: BTreeMap<u32, u32> =
        homes.iter().map(|&(entry, mode, home)| (entry | (mode == Mode::Thumb) as u32, index_of[&home])).collect();
    let env = translate::Env {
        program,
        functions: &callable,
        call_conv: isa.default_call_conv(),
        frontend: isa.frontend_config(),
    };

    let results: Vec<Mutex<Option<Result<Compiled, String>>>> = list.iter().map(|_| Mutex::new(None)).collect();
    let (next, done) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let stopped = std::sync::atomic::AtomicBool::new(false);
    let worker = || {
        let mut fctx = FunctionBuilderContext::new();
        let mut context = Context::new();
        loop {
            if stopped.load(Ordering::Relaxed) {
                break;
            }
            let i = next.fetch_add(1, Ordering::Relaxed);
            let Some(&(entry, function)) = list.get(i) else { break };
            let index = i as u32 + 1;
            // translated once to see what goes to the interpreter, the code
            // can stop after any of those, and then again with a label
            // after each, where the host comes back in
            let first = translate::translate(&env, index, entry, function, &mut fctx);
            let mut resumable = function.clone();
            for address in &first.interpreted {
                let at = function.instructions.iter().position(|a| a == address);
                if let Some(&after) = at.and_then(|i| function.instructions.get(i + 1)) {
                    resumable.labels.insert(after);
                }
            }
            let translated = if resumable.labels.len() == function.labels.len() {
                first
            } else {
                translate::translate(&env, index, entry, &resumable, &mut fctx)
            };
            let interpreted = translated.interpreted.len() as u32;
            let result = emit(isa, translated.func, &mut context)
                .map(|(code, calls)| Compiled { code, calls, interpreted, labels: resumable.labels })
                .map_err(|error| format!("function at 0x{entry:08X}: {error}"));
            *results[i].lock().unwrap() = Some(result);
            if !progress(Progress { done: done.fetch_add(1, Ordering::Relaxed) + 1, total: list.len() }) {
                stopped.store(true, Ordering::Relaxed);
            }
        }
    };
    std::thread::scope(|scope| {
        for _ in 1..threads.clamp(1, list.len().max(1)) {
            scope.spawn(worker);
        }
        worker();
    });

    if stopped.load(Ordering::Relaxed) {
        return Err(CANCELLED.into());
    }

    // one after another, the lookup call first
    let (lookup, lookup_calls) =
        emit(isa, translate::lookup_call(&env, &mut FunctionBuilderContext::new()), &mut Context::new())?;
    let mut image = Image {
        arch,
        program_id: 0,
        code_hash: code_hash(&program.text.bytes),
        code: Vec::new(),
        entries: Vec::new(),
        stats: Stats::default(),
    };
    let mut offsets = Vec::with_capacity(list.len() + 1);
    let mut pending: Vec<(u32, Vec<Call>)> = Vec::new();
    let mut labels = Vec::with_capacity(list.len());
    // an island holds a relay slot for every function of the image, so a
    // call finds its relay by the function's number
    let island_bytes = ((list.len() + 1) * RELAY_BYTES).next_multiple_of(16);
    let mut islands: Vec<usize> = Vec::new();
    let mut since_island = 0usize;
    let mut place = |image: &mut Image, code: &[u8], calls| {
        image.code.resize(image.code.len().next_multiple_of(16), 0);
        if arch == Arch::Aarch64 && since_island >= reach.island_every {
            islands.push(image.code.len());
            image.code.resize(image.code.len() + island_bytes, 0);
            since_island = 0;
        }
        let offset = image.code.len() as u32;
        image.code.extend_from_slice(code);
        since_island += code.len();
        offsets.push(offset);
        pending.push((offset, calls));
    };
    place(&mut image, &lookup, lookup_calls);
    for (i, result) in results.into_iter().enumerate() {
        let compiled = result.into_inner().unwrap().ok_or("a function was never compiled")??;
        place(&mut image, &compiled.code, compiled.calls);
        image.stats.functions += 1;
        image.stats.instructions += list[i].1.instructions.len() as u32;
        image.stats.interpreted += compiled.interpreted;
        labels.push(compiled.labels);
    }
    if image.code.len() > i32::MAX as usize {
        return Err("the recompiled code is too large for one image".into());
    }
    for (offset, calls) in pending {
        for (at, kind, callee, addend) in calls {
            let site = (offset + at) as usize;
            let distance = offsets[callee as usize] as i64 + addend - site as i64;
            match kind {
                Reloc::X86CallPCRel4 | Reloc::X86PCRel4 => {
                    image.code[site..site + 4].copy_from_slice(&(distance as i32).to_le_bytes());
                }
                Reloc::Arm64Call => {
                    let reaches =
                        |distance: i64| distance % 4 == 0 && (-reach.direct..reach.direct).contains(&distance);
                    let distance = if reaches(distance) {
                        distance
                    } else {
                        // through the nearest island's relay for the function
                        let island = islands.iter().copied().min_by_key(|&island| island.abs_diff(site));
                        let Some(island) = island else { return Err("a call is out of reach".into()) };
                        let at = island + callee as usize * RELAY_BYTES;
                        let target = (offsets[callee as usize] as i64 + addend) as usize;
                        for (i, word) in relay(at, target).into_iter().enumerate() {
                            image.code[at + i * 4..at + i * 4 + 4].copy_from_slice(&word.to_le_bytes());
                        }
                        at as i64 - site as i64
                    };
                    if distance % 4 != 0 || !(-(1 << 27)..1 << 27).contains(&distance) {
                        return Err("a call is out of reach".into());
                    }
                    let instruction = u32::from_le_bytes(image.code[site..site + 4].try_into().unwrap());
                    let patched = (instruction & 0xFC00_0000) | ((distance >> 2) as u32 & 0x03FF_FFFF);
                    image.code[site..site + 4].copy_from_slice(&patched.to_le_bytes());
                }
                other => return Err(format!("unexpected relocation {other:?}")),
            }
        }
    }

    // every label the host can resume at, preferring the function that
    // starts there
    let mut entries: BTreeMap<u32, u32> = BTreeMap::new();
    for (i, &(entry, function)) in list.iter().enumerate() {
        let thumb = (function.mode == Mode::Thumb) as u32;
        for &label in &labels[i] {
            let slot = entries.entry(label | thumb).or_insert(offsets[i + 1]);
            if label == entry {
                *slot = offsets[i + 1];
            }
        }
    }
    image.entries = entries.into_iter().collect();
    Ok(image)
}

#[cfg(test)]
mod tests;

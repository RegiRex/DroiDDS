//! FableOne: Runs recompiled code against zakuro-cpu's interpreter from the same
//! state and compares everything a title could see afterwards: registers,
//! flags, the VFP registers, memory, and how many instructions were charged.
//!
//! The native side is hosted the way the runtime hosts it, a slice of budget
//! at a time, falling back to the interpreter wherever there is no code to
//! enter, so the two get mixed at every block boundary.

use std::ffi::c_void;

use recomp3ds::discover::{self, Program, Source};
use recomp3ds::image::Segment;
use recomp_abi::{Code, Context, Host, EXIT_BUDGET, EXIT_SVC, EXIT_UNWIND};
use zakuro_cpu::{Bus, Cpu, Exit};

use crate::translate::layout;
use crate::{compile, compile_with, Arch, Image, Loaded, Progress, Reach};

const SIZE: usize = 0x1_0000;
const START: u32 = 0x1000;
const DATA: u32 = 0x4000;
const DATA_END: u32 = 0x6000;
const CHECKPOINT: u32 = 0x2A;
const LIMIT: u64 = 4096;

/// FableOne: 64 KiB of guest memory, writable only in its data pages.
struct Memory {
    bytes: *mut u8,
    faults: u64,
}

impl Memory {
    fn new(seed: u64) -> Memory {
        let mut rng = Rng(seed ^ 0x9E37_79B9_7F4A_7C15);
        let bytes: Box<[u8]> = (0..SIZE).map(|_| rng.next() as u8).collect();
        Memory { bytes: Box::into_raw(bytes) as *mut u8, faults: 0 }
    }

    fn slice(&self) -> &[u8] {
        // SAFETY: the allocation made in new, read while nothing runs
        unsafe { std::slice::from_raw_parts(self.bytes, SIZE) }
    }

    fn load(&mut self, address: u32, bytes: &[u8]) {
        // SAFETY: inside the allocation, checked by the slice bounds
        unsafe {
            std::slice::from_raw_parts_mut(self.bytes, SIZE)[address as usize..][..bytes.len()].copy_from_slice(bytes)
        }
    }

    fn duplicate(&self) -> Memory {
        let bytes: Box<[u8]> = self.slice().into();
        Memory { bytes: Box::into_raw(bytes) as *mut u8, faults: self.faults }
    }
}

impl Drop for Memory {
    fn drop(&mut self) {
        // SAFETY: the box new leaked
        unsafe { drop(Box::from_raw(std::ptr::slice_from_raw_parts_mut(self.bytes, SIZE))) }
    }
}

impl Bus for Memory {
    fn read8(&mut self, address: u32) -> u8 {
        if (address as usize) < SIZE {
            // SAFETY: in bounds
            unsafe { *self.bytes.add(address as usize) }
        } else {
            self.faults += 1;
            0
        }
    }

    fn read16(&mut self, address: u32) -> u16 {
        u16::from_le_bytes(std::array::from_fn(|i| self.read8(address.wrapping_add(i as u32))))
    }

    fn read32(&mut self, address: u32) -> u32 {
        u32::from_le_bytes(std::array::from_fn(|i| self.read8(address.wrapping_add(i as u32))))
    }

    fn write8(&mut self, address: u32, value: u8) {
        if (DATA..DATA_END).contains(&address) {
            // SAFETY: in bounds
            unsafe { *self.bytes.add(address as usize) = value }
        } else {
            self.faults += 1;
        }
    }

    fn write16(&mut self, address: u32, value: u16) {
        for (i, byte) in value.to_le_bytes().into_iter().enumerate() {
            self.write8(address.wrapping_add(i as u32), byte);
        }
    }

    fn write32(&mut self, address: u32, value: u32) {
        for (i, byte) in value.to_le_bytes().into_iter().enumerate() {
            self.write8(address.wrapping_add(i as u32), byte);
        }
    }
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 16) as u32
    }

    fn below(&mut self, bound: u32) -> u32 {
        self.next() % bound
    }

    fn one_in(&mut self, n: u32) -> bool {
        self.below(n) == 0
    }

    fn pick(&mut self, from: &[u32]) -> u32 {
        from[self.below(from.len() as u32) as usize]
    }
}

struct Machine<'a> {
    cpu: Cpu,
    memory: Memory,
    code: &'a Loaded,
    pending: Option<Exit>,
    callbacks: u64,
}

unsafe fn machine<'a>(ctx: *mut Context) -> &'a mut Machine<'a> {
    unsafe { &mut *((*ctx).user as *mut Machine) }
}

unsafe extern "C" fn read8(ctx: *mut Context, address: u32) -> u8 {
    unsafe { machine(ctx).memory.read8(address) }
}
unsafe extern "C" fn read16(ctx: *mut Context, address: u32) -> u16 {
    unsafe { machine(ctx).memory.read16(address) }
}
unsafe extern "C" fn read32(ctx: *mut Context, address: u32) -> u32 {
    unsafe { machine(ctx).memory.read32(address) }
}
unsafe extern "C" fn write8(ctx: *mut Context, address: u32, value: u8) {
    unsafe { machine(ctx).memory.write8(address, value) }
}
unsafe extern "C" fn write16(ctx: *mut Context, address: u32, value: u16) {
    unsafe { machine(ctx).memory.write16(address, value) }
}
unsafe extern "C" fn write32(ctx: *mut Context, address: u32, value: u32) {
    unsafe { machine(ctx).memory.write32(address, value) }
}

unsafe extern "C" fn interpret(ctx: *mut Context, address: u32, _opcode: u32) {
    unsafe {
        let machine = machine(ctx);
        let ctx = &mut *ctx;
        load(ctx, &mut machine.cpu);
        machine.cpu.regs[15] = address;
        let exit = machine.cpu.step(&mut machine.memory);
        store(&machine.cpu, ctx);
        machine.callbacks += 1;
        let step = if ctx.thumb != 0 { 2 } else { 4 };
        if exit.is_some() || ctx.r[15] != address.wrapping_add(step) {
            machine.pending = exit;
            ctx.exit = EXIT_UNWIND;
        }
    }
}

unsafe extern "C" fn lookup(ctx: *mut Context, address: u32) -> Option<Code> {
    unsafe { machine(ctx).code.lookup(address) }
}

// FableOne: recomp-abi 8 added Host::svc for code that answers svcs itself.
// Code made for version 4, which this recompiler makes, never calls it.
unsafe extern "C" fn svc(_ctx: *mut Context, _address: u32) {
    unreachable!("code made for interface version 4 never calls Host::svc");
}

static HOST: Host = Host { read8, read16, read32, write8, write16, write32, interpret, lookup, svc };

fn load(ctx: &Context, cpu: &mut Cpu) {
    cpu.regs = ctx.r;
    cpu.cpsr.n = ctx.n != 0;
    cpu.cpsr.z = ctx.z != 0;
    cpu.cpsr.c = ctx.c != 0;
    cpu.cpsr.v = ctx.v != 0;
    cpu.cpsr.q = ctx.q != 0;
    cpu.cpsr.ge = ctx.ge;
    cpu.cpsr.thumb = ctx.thumb != 0;
    cpu.exclusive_addr = (ctx.exclusive != 0).then_some(ctx.exclusive_address);
}

fn store(cpu: &Cpu, ctx: &mut Context) {
    ctx.r = cpu.regs;
    ctx.n = cpu.cpsr.n as u8;
    ctx.z = cpu.cpsr.z as u8;
    ctx.c = cpu.cpsr.c as u8;
    ctx.v = cpu.cpsr.v as u8;
    ctx.q = cpu.cpsr.q as u8;
    ctx.ge = cpu.cpsr.ge;
    ctx.thumb = cpu.cpsr.thumb as u8;
    ctx.exclusive = cpu.exclusive_addr.is_some() as u8;
    ctx.exclusive_address = cpu.exclusive_addr.unwrap_or(0);
    ctx.tls = cpu.cp15.thread_id_ro;
}

/// FableOne: Everything compared between the two ways of running.
#[derive(PartialEq)]
struct Outcome {
    stop: String,
    registers: [u32; 16],
    cpsr: u32,
    vfp: [u32; 32],
    fpscr: u32,
    exclusive: Option<u32>,
    memory: Vec<u8>,
    faults: u64,
    /// FableOne: Instructions run, however they were run.
    instructions: u64,
}

impl std::fmt::Debug for Outcome {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        writeln!(f, "stop {} after {} instructions, {} faults", self.stop, self.instructions, self.faults)?;
        writeln!(f, "r {:08X?}", self.registers)?;
        writeln!(f, "cpsr {:08X} fpscr {:08X} exclusive {:X?}", self.cpsr, self.fpscr, self.exclusive)?;
        writeln!(f, "vfp {:08X?}", self.vfp)
    }
}

fn outcome(stop: String, cpu: &Cpu, memory: &Memory, instructions: u64) -> Outcome {
    Outcome {
        stop,
        registers: cpu.regs,
        cpsr: cpu.cpsr.to_bits(),
        vfp: cpu.vfp.regs,
        fpscr: cpu.vfp.fpscr,
        exclusive: cpu.exclusive_addr,
        memory: memory.slice().to_vec(),
        faults: memory.faults,
        instructions,
    }
}

fn interpreted(cpu: &Cpu, memory: &Memory) -> Outcome {
    let (mut cpu, mut memory) = (cpu.clone(), memory.duplicate());
    let mut steps = 0;
    let stop = loop {
        if steps == LIMIT {
            break "limit".to_owned();
        }
        steps += 1;
        if let Some(exit) = cpu.step(&mut memory) {
            break format!("{exit:?}");
        }
    };
    outcome(stop, &cpu, &memory, steps)
}

/// FableOne: How the native run went besides its outcome.
#[derive(Default, Debug)]
struct Counts {
    native: u64,
    stepped: u64,
    callbacks: u64,
}

/// FableOne: Runs the code a slice of budget at a time, with the pages reached
/// directly or everything through the host's callbacks.
fn native(cpu: &Cpu, memory: &Memory, code: &Loaded, slice: i32, direct: bool) -> (Outcome, Counts) {
    thread_local! {
        /// FableOne: The two page tables, 8 MiB each, made once for all the runs.
        static PAGES: std::cell::RefCell<(Vec<*mut u8>, Vec<*mut u8>)> =
            std::cell::RefCell::new((vec![std::ptr::null_mut(); 1 << 20], vec![std::ptr::null_mut(); 1 << 20]));
    }
    PAGES.with_borrow_mut(|(read_pages, write_pages)| {
        native_with(cpu, memory, code, slice, direct, read_pages, write_pages)
    })
}

fn native_with(
    cpu: &Cpu,
    memory: &Memory,
    code: &Loaded,
    slice: i32,
    direct: bool,
    read_pages: &mut [*mut u8],
    write_pages: &mut [*mut u8],
) -> (Outcome, Counts) {
    let mut machine =
        Box::new(Machine { cpu: cpu.clone(), memory: memory.duplicate(), code, pending: None, callbacks: 0 });
    for page in 0..SIZE / 0x1000 {
        // SAFETY: inside the allocation
        let at = unsafe { machine.memory.bytes.add(page * 0x1000) };
        let writable = (DATA as usize..DATA_END as usize).contains(&(page * 0x1000));
        read_pages[page] = if direct { at } else { std::ptr::null_mut() };
        write_pages[page] = if direct && writable { at } else { std::ptr::null_mut() };
    }
    let mut ctx = Context {
        r: [0; 16],
        n: 0,
        z: 0,
        c: 0,
        v: 0,
        q: 0,
        thumb: 0,
        ge: 0,
        exclusive: 0,
        budget: 0,
        exit: 0,
        svc: 0,
        depth: 0,
        exclusive_address: 0,
        tls: 0,
        read_pages: read_pages.as_ptr(),
        write_pages: write_pages.as_ptr(),
        vfp: machine.cpu.vfp.regs.as_mut_ptr(),
        fpscr: &mut machine.cpu.vfp.fpscr,
        host: &HOST,
        user: (&mut *machine as *mut Machine) as *mut c_void,
        // FableOne: recomp-abi 8's fields for code that answers svcs itself,
        // left as Zakuro leaves them; version 4 code reads none of them.
        stack_limit: 0,
        tick_end: 0,
        tick_last: 0,
        tick_floor: i32::MAX,
        tick_cost: 0,
        tick_at: recomp_abi::NO_TICKS,
        ticks: 0,
        wait_at: recomp_abi::NO_TICKS,
        release_at: recomp_abi::NO_TICKS,
        held: 0,
        holding: 0,
        held_floor: recomp_abi::NOTHING_HELD,
        done: 0,
        trail: [0; recomp_abi::TRAIL],
    };
    store(&machine.cpu, &mut ctx);
    let mut counts = Counts::default();
    let mut remaining = LIMIT;
    let stop = loop {
        if remaining == 0 {
            break "limit".to_owned();
        }
        if let Some(code) = machine.code.lookup(ctx.r[15] | ctx.thumb as u32) {
            let budget = slice.min(remaining as i32);
            ctx.budget = budget;
            ctx.exit = 0;
            ctx.depth = 0;
            // SAFETY: code the image made for this interface
            unsafe { code(&mut ctx) };
            let spent = (budget - ctx.budget) as i64;
            assert!((0..=budget as i64).contains(&spent), "the budget went from {budget} to {}", ctx.budget);
            assert_eq!(ctx.depth, 0, "the call depth is not balanced");
            remaining -= spent as u64;
            counts.native += spent as u64;
            if let Some(exit) = machine.pending.take() {
                break format!("{exit:?}");
            }
            match ctx.exit {
                EXIT_SVC => break format!("{:?}", Exit::Supervisor(ctx.svc)),
                // a block that does not fit in a slice is the interpreter's
                EXIT_BUDGET if spent == 0 => {}
                _ => continue,
            }
        }
        load(&ctx, &mut machine.cpu);
        let Machine { cpu, memory, .. } = &mut *machine;
        let exit = cpu.step(memory);
        store(&machine.cpu, &mut ctx);
        counts.stepped += 1;
        remaining -= 1;
        if let Some(exit) = exit {
            break format!("{exit:?}");
        }
    };
    load(&ctx, &mut machine.cpu);
    counts.callbacks = machine.callbacks;
    (outcome(stop, &machine.cpu, &machine.memory, LIMIT - remaining), counts)
}

thread_local! {
    /// FableOne: How far calls reach in the images this thread's tests make.
    /// A test narrows it to send every call through a relay.
    static REACH: std::cell::Cell<Reach> = const { std::cell::Cell::new(Reach::NORMAL) };
}

/// FableOne: No call reaches anything directly and an island follows nearly
/// every function, as if each function were 128 MiB from the next.
const EVERYTHING_FAR: Reach = Reach { direct: 0, island_every: 1 };

fn build(text: &[u8], seeds: &[(u32, Source)]) -> (Image, Loaded) {
    let program = Program { text: Segment { base: START, bytes: text.to_vec() }, seeds: seeds.to_vec(), slots: None };
    let analysis = discover::analyze(&program);
    let host = Arch::host().expect("a supported host");
    let image = compile_with(&program, &analysis, host, 2, &|_: Progress| true, REACH.get()).unwrap();
    let loaded = image.load().unwrap();
    (image, loaded)
}

fn initial(seed: u64, thumb: bool) -> Cpu {
    let mut rng = Rng(seed.wrapping_mul(0x2545_F491_4F6C_DD1D) | 1);
    let mut cpu = Cpu::new();
    for register in cpu.regs.iter_mut() {
        // a mix of small numbers, numbers near the edges and anything
        *register = match rng.below(5) {
            // FableOne: the amounts where shifts by a register change behaviour
            4 => rng.pick(&[0, 1, 31, 32, 33, 255, 256, 0x8000_0000, 0xFFFF_FFFF]),
            0 => rng.below(64),
            1 => 0u32.wrapping_sub(rng.below(64)),
            2 => 0x7FFF_FFF0 + rng.below(32),
            _ => rng.next() << 16 | rng.next() & 0xFFFF,
        };
    }
    if thumb {
        cpu.regs[5] = DATA + 0x800;
        cpu.regs[6] = rng.below(0x200);
    } else {
        cpu.regs[10] = DATA + 0x800;
        cpu.regs[11] = DATA + 0x1000;
    }
    cpu.regs[13] = DATA + 0x1000;
    cpu.regs[15] = START;
    cpu.cpsr.thumb = thumb;
    cpu.cpsr.n = rng.one_in(2);
    cpu.cpsr.z = rng.one_in(2);
    cpu.cpsr.c = rng.one_in(2);
    cpu.cpsr.v = rng.one_in(2);
    cpu.cpsr.q = rng.one_in(2);
    cpu.cpsr.ge = rng.below(16) as u8;
    cpu.cp15.thread_id_ro = 0x4545_0000;
    for register in cpu.vfp.regs.iter_mut() {
        let value: f32 = match rng.below(6) {
            0 => 0.0,
            1 => rng.below(1000) as f32 - 500.0,
            2 => (rng.below(1000) as f32 - 500.0) / 64.0,
            3 => f32::from_bits(rng.below(0x0080_0000)),
            4 => 1.0e30 * rng.below(100) as f32,
            _ => (rng.next() as f32) * 1.0e-3,
        };
        *register = value.to_bits();
    }
    // flush to zero, and a short vector length, some of the time
    cpu.vfp.fpscr = match rng.below(6) {
        0 => 1 << 24,
        1 => 3 << 16,
        2 => 1 << 24 | 1 << 16,
        _ => 0,
    };
    cpu
}

/// FableOne: Checks a program every way the host can run it.
fn check(name: &str, text: &[u8], seeds: &[(u32, Source)], cpu: &Cpu, memory: &Memory, expect_native: bool) -> Counts {
    let mut memory = memory.duplicate();
    memory.load(START, text);
    let (_, loaded) = build(text, seeds);
    let reference = interpreted(cpu, &memory);
    let mut whole = Counts::default();
    for direct in [true, false] {
        for slice in [4096, 1, 2, 3, 7, 16] {
            let (result, counts) = native(cpu, &memory, &loaded, slice, direct);
            if result != reference {
                let differ = result.memory.iter().zip(&reference.memory).position(|(a, b)| a != b);
                panic!(
                    "{name}: slice {slice}, direct {direct}\nnative ({counts:?}):\n{result:?}\ninterpreter:\n{reference:?}\nfirst memory difference at {differ:X?}\ntext {:02X?}",
                    text
                );
            }
            if slice == 4096 && direct {
                whole = counts;
            }
        }
    }
    if expect_native {
        assert!(whole.native > 0, "{name}: nothing ran natively ({whole:?})");
    }
    whole
}

fn arm(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

fn thumb(halfwords: &[u16]) -> Vec<u8> {
    halfwords.iter().flat_map(|half| half.to_le_bytes()).collect()
}

const ENTRY: (u32, Source) = (START, Source::Entry);
const THUMB_ENTRY: (u32, Source) = (START | 1, Source::Entry);

#[test]
fn the_context_is_laid_out_as_the_code_expects() {
    use std::mem::offset_of;
    assert_eq!(offset_of!(Context, r), layout::R as usize);
    assert_eq!(offset_of!(Context, n), layout::N as usize);
    assert_eq!(offset_of!(Context, v), layout::N as usize + 3);
    assert_eq!(offset_of!(Context, q), layout::Q as usize);
    assert_eq!(offset_of!(Context, thumb), layout::THUMB as usize);
    assert_eq!(offset_of!(Context, ge), layout::GE as usize);
    assert_eq!(offset_of!(Context, exclusive), layout::EXCLUSIVE as usize);
    assert_eq!(offset_of!(Context, budget), layout::BUDGET as usize);
    assert_eq!(offset_of!(Context, exit), layout::EXIT as usize);
    assert_eq!(offset_of!(Context, svc), layout::SVC as usize);
    assert_eq!(offset_of!(Context, depth), layout::DEPTH as usize);
    assert_eq!(offset_of!(Context, exclusive_address), layout::EXCLUSIVE_ADDRESS as usize);
    assert_eq!(offset_of!(Context, tls), layout::TLS as usize);
    assert_eq!(offset_of!(Context, read_pages), layout::READ_PAGES as usize);
    assert_eq!(offset_of!(Context, write_pages), layout::WRITE_PAGES as usize);
    assert_eq!(offset_of!(Context, vfp), layout::VFP as usize);
    assert_eq!(offset_of!(Context, fpscr), layout::FPSCR as usize);
    assert_eq!(offset_of!(Context, host), layout::HOST as usize);
    assert_eq!(offset_of!(Host, read8), layout::HOST_READ[0] as usize);
    assert_eq!(offset_of!(Host, read32), layout::HOST_READ[2] as usize);
    assert_eq!(offset_of!(Host, write8), layout::HOST_WRITE[0] as usize);
    assert_eq!(offset_of!(Host, write32), layout::HOST_WRITE[2] as usize);
    assert_eq!(offset_of!(Host, interpret), layout::HOST_INTERPRET as usize);
    assert_eq!(offset_of!(Host, lookup), layout::HOST_LOOKUP as usize);
    assert_eq!(
        (EXIT_SVC, EXIT_BUDGET, EXIT_UNWIND),
        (crate::translate::EXIT_SVC, crate::translate::EXIT_BUDGET, crate::translate::EXIT_UNWIND)
    );
}

#[test]
fn a_loop_runs_natively_and_charges_every_instruction() {
    let text = arm(&[
        0xE3A0_0000, // mov r0, #0
        0xE3A0_100A, // mov r1, #10
        0xE080_0001, // add r0, r0, r1
        0xE251_1001, // subs r1, r1, #1
        0x1AFF_FFFC, // bne to the add
        0xEF00_002A, // svc 0x2A
    ]);
    let counts = check("loop", &text, &[ENTRY], &initial(1, false), &Memory::new(1), true);
    assert_eq!((counts.stepped, counts.callbacks), (0, 0), "{counts:?}");
    assert_eq!(counts.native, 2 + 3 * 10 + 1);
}

#[test]
fn calls_and_returns_nest_and_come_back() {
    let text = arm(&[
        0xEB00_0000, // bl f
        0xEF00_002A, // svc 0x2A
        0xE92D_4010, // f: push {r4, lr}
        0xE3A0_4005, // mov r4, #5
        0xEB00_0001, // bl g
        0xE080_0004, // add r0, r0, r4
        0xE8BD_8010, // pop {r4, pc}
        0xE280_0C01, // g: add r0, r0, #0x100
        0xE12F_FF1E, // bx lr
    ]);
    let counts = check("calls", &text, &[ENTRY], &initial(2, false), &Memory::new(2), true);
    assert_eq!((counts.stepped, counts.callbacks), (0, 0), "{counts:?}");
}

#[test]
fn arm_and_thumb_call_each_other() {
    let mut text = arm(&[
        0xE3A0_2A01, // mov r2, #0x1000
        0xE382_2021, // orr r2, r2, #0x21
        0xE12F_FF32, // blx r2
        0xFA00_0004, // blx to the Thumb function at 0x1024
        0xEF00_002A, // svc 0x2A
        0,
        0,
        0,
    ]);
    text.extend(thumb(&[
        0x3007, // 0x1020: adds r0, #7
        0x4770, // bx lr
        0xB500, // 0x1024: push {lr}
        0x3003, // adds r0, #3
        0xBD00, // pop {pc}
    ]));
    let seeds = [ENTRY, (0x1021, Source::Pointer)];
    let counts = check("interworking", &text, &seeds, &initial(3, false), &Memory::new(3), true);
    assert_eq!(counts.stepped, 0, "{counts:?}");
}

#[test]
fn thumb_calls_and_conditional_branches() {
    let text = thumb(&[
        0x2000, // movs r0, #0
        0x2105, // movs r1, #5
        0xF000, 0xF803, // bl f (at 14)
        0x3901, // subs r1, #1
        0xD1FB, // bne back to the bl
        0xDF2A, // svc 0x2A
        0xB500, // f: push {lr}
        0x1840, // adds r0, r0, r1
        0xBD00, // pop {pc}
    ]);
    let counts = check("thumb calls", &text, &[THUMB_ENTRY], &initial(4, true), &Memory::new(4), true);
    assert_eq!(counts.stepped, 0, "{counts:?}");
}

#[test]
fn what_the_recompiler_leaves_alone_goes_through_the_interpreter() {
    let text = arm(&[
        0xE610_2F13, // sadd16 r2, r0, r3
        0xE082_2001, // add r2, r2, r1
        0xE680_3FB1, // sel r3, r0, r1
        0xEF00_002A, // svc 0x2A
    ]);
    let counts = check("interpreted", &text, &[ENTRY], &initial(5, false), &Memory::new(5), true);
    assert_eq!(counts.callbacks, 2, "{counts:?}");
}

#[test]
fn an_image_survives_being_written_to_a_file() {
    let text = arm(&[0xE3A0_0007, 0xEF00_002A]);
    let (image, _) = build(&text, &[ENTRY]);
    let bytes = image.to_bytes();
    assert_eq!(Image::from_bytes(&bytes).unwrap(), image);
    assert!(Image::from_bytes(&bytes[..bytes.len() - 1]).is_err());
    let mut other = bytes.clone();
    other[12] ^= 0xFF;
    assert!(Image::from_bytes(&other).is_err());
    assert!(image.stats.functions >= 1 && image.stats.instructions >= 2);
}

/// FableOne: The Thor's processor is not this machine's, so its code cannot be run
/// here. What can be checked is that it is made at all and that every call
/// in it lands on the start of a function of the image.
#[test]
fn code_for_arm64_links_its_calls_to_function_starts() {
    let text = arm(&[
        0xEB00_0000, // bl f
        0xEF00_002A, // svc 0x2A
        0xE92D_4010, // f: push {r4, lr}
        0xEB00_0001, // bl g
        0xE8BD_8010, // pop {r4, pc}
        0,
        0xE280_0C01, // g: add r0, r0, #0x100
        0xE12F_FF1E, // bx lr
    ]);
    let program = Program { text: Segment { base: START, bytes: text }, seeds: vec![ENTRY], slots: None };
    let analysis = discover::analyze(&program);
    let image = compile(&program, &analysis, Arch::Aarch64, 1, &|_: Progress| true).unwrap();
    assert_eq!(image.arch, Arch::Aarch64);
    assert!(image.load().is_err() || Arch::host() == Some(Arch::Aarch64));
    let starts: Vec<u32> = std::iter::once(0).chain(image.entries.iter().map(|&(_, offset)| offset)).collect();
    let mut calls = 0;
    for (i, word) in image.code.as_chunks::<4>().0.iter().enumerate() {
        let word = u32::from_le_bytes(*word);
        if word >> 26 == 0b100101 {
            let offset = ((word << 6) as i32 >> 6) * 4;
            let target = (i as i32 * 4 + offset) as u32;
            assert!(starts.contains(&target), "a call at {:#X} goes to {target:#X}, not a function", i * 4);
            calls += 1;
        }
    }
    // each guest call, and the lookups the returns and the dispatch fall back on
    assert!(calls >= 2, "{calls} calls");
    assert_eq!(Image::from_bytes(&image.to_bytes()).unwrap(), image);
}

/// FableOne: General registers the random ARM programs use freely. r10, r11 and r13
/// stay pointing at data.
const FREE: [u32; 12] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 12, 14];

fn random_arm(rng: &mut Rng) -> u32 {
    let condition = if rng.one_in(4) { rng.below(14) } else { 0xE };
    let (rd, rn, rm, rs) = (rng.pick(&FREE), rng.pick(&FREE), rng.pick(&FREE), rng.pick(&FREE));
    let body = match rng.below(16) {
        0..=5 => {
            let opcode = rng.below(16);
            let s = (8..=11).contains(&opcode) || rng.one_in(2);
            let rn = if rng.one_in(12) { 15 } else { rn };
            let rm = if rng.one_in(16) { 15 } else { rm };
            let operand = match rng.below(3) {
                0 => 1 << 25 | rng.below(16) << 8 | rng.below(256),
                1 => rng.below(32) << 7 | rng.below(4) << 5 | rm,
                _ => rs << 8 | rng.below(4) << 5 | 0x10 | rm,
            };
            opcode << 21 | (s as u32) << 20 | rn << 16 | rd << 12 | operand
        }
        6 => {
            let s = rng.below(2) << 20;
            match rng.below(3) {
                0 => rng.below(2) << 21 | s | rd << 16 | rn << 12 | rs << 8 | 0x90 | rm,
                1 => {
                    // the long multiplies, into two different registers
                    let low = rng.pick(&[0, 1, 2, 3]);
                    let high = rng.pick(&[4, 5, 6, 7]);
                    (4 + rng.below(4)) << 21 | s | high << 16 | low << 12 | rs << 8 | 0x90 | rm
                }
                _ => 0x0040_0090 | rng.pick(&[4, 5]) << 16 | rng.pick(&[0, 1]) << 12 | rs << 8 | rm,
            }
        }
        7 | 8 => {
            // ldr, str, ldrb and strb around r10
            let (load, byte, up) = (rng.below(2), rng.below(2), rng.below(2));
            let form = rng.below(8);
            // FableOne: a store of pc stores the address plus 12
            let rd = if load == 0 && rng.one_in(12) { 15 } else { rd };
            let common = 1 << 26 | up << 23 | byte << 22 | load << 20 | 10 << 16 | rd << 12;
            match form {
                0 => common | 1 << 24 | 1 << 21 | rng.below(9),
                1 => common | rng.below(9),
                2 => common | 1 << 25 | 1 << 24 | rng.below(32) << 7 | rng.below(4) << 5 | rm,
                _ => common | 1 << 24 | rng.below(0x400),
            }
        }
        9 => {
            // ldrh, strh, ldrsb, ldrsh, ldrd and strd
            let (load, up, kind) = (rng.below(2), rng.below(2), 1 + rng.below(3));
            let rd = if kind >= 2 && load == 0 { rng.pick(&[0, 2, 4, 6, 8]) } else { rd };
            let offset = rng.below(200);
            let index = match rng.below(4) {
                0 => 1 << 24 | 1 << 21,
                1 => 0,
                _ => 1 << 24,
            };
            let offset = if index == 1 << 24 { offset } else { offset % 9 };
            index
                | up << 23
                | 1 << 22
                | load << 20
                | 10 << 16
                | rd << 12
                | (offset & 0xF0) << 4
                | 0x90
                | kind << 5
                | (offset & 0xF)
        }
        10 => {
            // ldm and stm around r11
            let list = (rng.next() & 0x53FF).max(1);
            1 << 27
                | rng.below(2) << 24
                | rng.below(2) << 23
                | rng.below(2) << 21
                | rng.below(2) << 20
                | 11 << 16
                | list
        }
        11 | 12 => match rng.below(22) {
            0 => 0x016F_0F10 | rd << 12 | rm,
            1 => 0x06AF_0070 | rd << 12 | rng.below(4) << 10 | rm,
            2 => 0x06BF_0070 | rd << 12 | rng.below(4) << 10 | rm,
            3 => 0x06EF_0070 | rd << 12 | rng.below(4) << 10 | rm,
            4 => 0x06FF_0070 | rd << 12 | rng.below(4) << 10 | rm,
            5 => 0x06A0_0070 | rng.below(8) << 20 | rn << 16 | rd << 12 | rng.below(4) << 10 | rm,
            6 => 0x06BF_0F30 | rd << 12 | rm,
            7 => 0x06BF_0FB0 | rd << 12 | rm,
            8 => 0x06FF_0FB0 | rd << 12 | rm,
            9 => 0x010F_0000 | rd << 12,
            10 => 0x0128_F000 | rng.below(2) << 18 | rm,
            11 => 0x0328_F000 | rng.below(16) << 8 | rng.below(256),
            12 => 0x0100_0050 | rng.below(4) << 21 | rn << 16 | rd << 12 | rm,
            13 => 0x0100_0080 | rng.below(4) << 21 | rd << 16 | rn << 12 | rs << 8 | rng.below(4) << 5 | rm,
            14 => 0x0750_0010 | rd << 16 | rng.pick(&[rn, 15]) << 12 | rs << 8 | rng.below(4) << 5 | rm,
            15 => 0x0700_0010 | rd << 16 | rng.pick(&[rn, 15]) << 12 | rs << 8 | rng.below(4) << 5 | rm,
            16 => 0x0740_0010 | rng.pick(&[4, 5]) << 16 | rng.pick(&[0, 1]) << 12 | rs << 8 | rng.below(4) << 5 | rm,
            17 => 0x0680_0010 | rn << 16 | rd << 12 | rng.below(32) << 7 | rng.below(2) << 6 | rm,
            18 => 0x0190_0F9F | 10 << 16 | rd << 12,
            19 => 0x0180_0F90 | 10 << 16 | rng.pick(&[0, 1]) << 12 | rng.pick(&[2, 3]),
            20 => 0x0E1D_0F70 | rd << 12,
            _ => 0x0610_0F10 | rng.below(8) << 20 | rn << 16 | rd << 12 | rng.below(8) << 5 | rm,
        },
        _ => {
            // VFP, singles and doubles
            let double = rng.below(2);
            let size = double << 8;
            let extra = |rng: &mut Rng, at: u32| if double == 1 { 0 } else { rng.below(2) << at };
            let (vd, vn, vm) = (rng.below(16), rng.below(16), rng.below(16));
            match rng.below(20) {
                0..=7 => {
                    let operation = rng.pick(&[
                        0x0E30_0A00,
                        0x0E30_0A40,
                        0x0E20_0A00,
                        0x0E20_0A40,
                        0x0E80_0A00,
                        0x0E00_0A00,
                        0x0E00_0A40,
                        0x0E10_0A00,
                        0x0E10_0A40,
                    ]);
                    operation | size | extra(rng, 22) | vn << 16 | vd << 12 | extra(rng, 7) | extra(rng, 5) | vm
                }
                8 | 9 => {
                    let operation =
                        rng.pick(&[0x0EB0_0A40, 0x0EB0_0AC0, 0x0EB1_0A40, 0x0EB1_0AC0, 0x0EB4_0A40, 0x0EB5_0A40]);
                    operation | size | extra(rng, 22) | vd << 12 | extra(rng, 5) | vm
                }
                10 => 0x0EB7_0AC0 | size | rng.below(2) << 22 | vd << 12 | rng.below(2) << 5 | vm,
                11 => {
                    let operation = rng.pick(&[0x0EB8_0A40, 0x0EB8_0AC0, 0x0EBD_0AC0, 0x0EBC_0AC0]);
                    operation | size | rng.below(2) << 22 | vd << 12 | rng.below(2) << 5 | vm
                }
                12 => rng.pick(&[0x0EF1_FA10, 0x0EF1_0A10 | rd << 12]),
                13 => 0x0E00_0A10 | rng.below(2) << 20 | vn << 16 | rd << 12 | rng.below(2) << 7,
                14 => {
                    let (first, other) = (rng.pick(&[0, 1, 2, 3]), rng.pick(&[4, 5, 6, 7]));
                    0x0C40_0A10 | size | rng.below(2) << 20 | other << 16 | first << 12 | extra(rng, 5) | vm
                }
                15..=17 => {
                    0x0D00_0A00
                        | size
                        | rng.below(2) << 23
                        | extra(rng, 22)
                        | rng.below(2) << 20
                        | 10 << 16
                        | vd << 12
                        | rng.below(64)
                }
                _ => {
                    // vldm and vstm of a few registers, moving r11
                    let count = 1 + rng.below(3);
                    let words = if double == 1 { count * 2 } else { count };
                    let vd = rng.below(12);
                    0x0CA0_0A00 | size | rng.below(2) << 20 | 11 << 16 | vd << 12 | words
                }
            }
        }
    };
    condition << 28 | body
}

#[test]
fn random_arm_programs_match_the_interpreter() {
    let mut interpreted_calls = 0;
    let mut native = 0;
    for seed in 1..=1500u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9E37_79B9) | 1);
        let length = 1 + rng.below(24);
        let mut words: Vec<u32> = (0..length).map(|_| random_arm(&mut rng)).collect();
        words.push(0xEF00_0000 | CHECKPOINT);
        let counts = check(
            &format!("arm seed {seed}"),
            &arm(&words),
            &[ENTRY],
            &initial(seed, false),
            &Memory::new(seed),
            false,
        );
        interpreted_calls += counts.callbacks + counts.stepped;
        native += counts.native;
    }
    // nearly all of it has to have run as recompiled code for this to mean
    // anything
    assert!(native > 15 * (interpreted_calls + 1), "{native} native, {interpreted_calls} interpreted");
    println!("arm: {native} instructions ran natively, {interpreted_calls} through the interpreter");
}

fn random_thumb(rng: &mut Rng) -> u16 {
    let low = [0, 1, 2, 3, 4, 7];
    let (rd, rs, rn) = (rng.pick(&low), rng.pick(&low), rng.pick(&low));
    let value = match rng.below(20) {
        0 | 1 => rng.below(3) << 11 | rng.below(32) << 6 | rs << 3 | rd,
        2 | 3 => {
            let operand = [rn, rng.below(8)];
            0x1800 | rng.below(2) << 10 | rng.below(2) << 9 | rng.pick(&operand) << 6 | rs << 3 | rd
        }
        4 | 5 => 0x2000 | rng.below(4) << 11 | rd << 8 | rng.below(256),
        6..=8 => 0x4000 | rng.below(16) << 6 | rs << 3 | rd,
        9 => {
            // add, cmp and mov with the high registers
            let high = [0, 1, 2, 3, 4, 7, 8, 9, 12, 14];
            let (d, s) = (rng.pick(&high), rng.pick(&high));
            0x4400 | rng.below(3) << 8 | (d >> 3) << 7 | s << 3 | (d & 7)
        }
        10 => 0x4800 | rd << 8 | (64 + rng.below(192)),
        11 | 12 => 0x5000 | rng.below(8) << 9 | 6 << 6 | 5 << 3 | rd,
        13 => 0x6000 | rng.below(2) << 12 | rng.below(2) << 11 | rng.below(32) << 6 | 5 << 3 | rd,
        14 => 0x8000 | rng.below(2) << 11 | rng.below(32) << 6 | 5 << 3 | rd,
        15 => {
            let forms = [
                0x9000 | rng.below(2) << 11 | rd << 8 | rng.below(256),
                0xA000 | rng.below(2) << 11 | rd << 8 | rng.below(256),
                0xB000 | rng.below(2) << 7 | rng.below(5),
            ];
            rng.pick(&forms)
        }
        16 => {
            let forms = [0xB200 | rng.below(4) << 6 | rs << 3 | rd, 0xBA00 | rng.pick(&[0, 1, 3]) << 6 | rs << 3 | rd];
            rng.pick(&forms)
        }
        17 | 18 => {
            // push, with lr some of the time, and pop without pc
            let load = rng.below(2);
            0xB400 | load << 11 | ((load ^ 1) * rng.below(2)) << 8 | (rng.next() & 0x9F).max(1)
        }
        _ => 0xC000 | rng.below(2) << 11 | 5 << 8 | rng.next() & 0x9F,
    };
    value as u16
}

#[test]
fn random_thumb_programs_match_the_interpreter() {
    let mut interpreted_calls = 0;
    let mut native = 0;
    for seed in 1..=1500u64 {
        let mut rng = Rng(seed.wrapping_mul(0xC2B2_AE35) | 1);
        let length = 1 + rng.below(24);
        let mut halves: Vec<u16> = (0..length).map(|_| random_thumb(&mut rng)).collect();
        halves.push(0xDF00 | CHECKPOINT as u16);
        let name = format!("thumb seed {seed}");
        let counts = check(&name, &thumb(&halves), &[THUMB_ENTRY], &initial(seed, true), &Memory::new(seed), false);
        interpreted_calls += counts.callbacks + counts.stepped;
        native += counts.native;
    }
    assert!(native > 15 * (interpreted_calls + 1), "{native} native, {interpreted_calls} interpreted");
    println!("thumb: {native} instructions ran natively, {interpreted_calls} through the interpreter");
}

/// FableOne: How fast code is made and how big it comes out, on a program the size of
/// a small game: 20,000 functions of random instructions. Not run with the
/// rest, `cargo test --release -p droidds-recompiler -- --ignored --nocapture`
/// prints a line for the log in docs/logs.
#[test]
#[ignore]
fn throughput() {
    let mut rng = Rng(0x1234_5678_9ABC_DEF1);
    let (mut words, mut seeds) = (Vec::new(), Vec::new());
    for _ in 0..20_000 {
        seeds.push((START + words.len() as u32 * 4, Source::Pointer));
        let length = 8 + rng.below(40);
        words.extend((0..length).map(|_| random_arm(&mut rng)));
        words.push(0xE12F_FF1E); // bx lr
    }
    let program = Program { text: Segment { base: START, bytes: arm(&words) }, seeds, slots: None };
    let started = std::time::Instant::now();
    let analysis = discover::analyze(&program);
    let discovery = started.elapsed().as_secs_f64();
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    println!("arch,threads,functions,instructions,interpreted,code_bytes,bytes_per_instruction,discovery_s,compilation_s,instructions_per_s");
    // FableOne: a build carries the code generator for ARM64 and for its own
    // processor, so on an ARM64 machine there is nothing to make x86-64 with
    let arches: &[Arch] =
        if Arch::host() == Some(Arch::X86_64) { &[Arch::Aarch64, Arch::X86_64] } else { &[Arch::Aarch64] };
    for &arch in arches {
        for threads in [1, threads] {
            let started = std::time::Instant::now();
            let image = compile(&program, &analysis, arch, threads, &|_: Progress| true).unwrap();
            let seconds = started.elapsed().as_secs_f64();
            let stats = image.stats;
            println!(
                "{arch:?},{threads},{},{},{},{},{:.1},{discovery:.2},{seconds:.2},{:.0}",
                stats.functions,
                stats.instructions,
                stats.interpreted,
                image.code.len(),
                image.code.len() as f64 / stats.instructions as f64,
                stats.instructions as f64 / seconds
            );
        }
    }
}

/// FableOne: Whether an ARM instruction leaves the registers in `kept` alone,
/// judged by every field that can name a register, so it turns down more
/// than it has to.
fn spares(word: u32, kept: u32) -> bool {
    if (word >> 25) & 7 == 0b100 {
        return word & kept & 0xFFFF == 0 && kept & (1 << ((word >> 16) & 0xF)) == 0;
    }
    [0, 8, 12, 16].into_iter().all(|at| kept & (1 << ((word >> at) & 0xF)) == 0)
}

fn sparing(rng: &mut Rng, kept: u32) -> u32 {
    loop {
        let word = random_arm(rng);
        if spares(word, kept) {
            return word;
        }
    }
}

/// FableOne: A Thumb instruction that leaves lr and r8 alone, for the bodies
/// of functions that have to find their way back.
fn sparing_thumb(rng: &mut Rng) -> u16 {
    loop {
        let half = random_thumb(rng);
        // the high register forms can write anything, and a push, a pop or
        // a move of sp would leave the return address somewhere else
        if half & 0xFC00 != 0x4400 && half & 0xF600 != 0xB400 && half & 0xFF00 != 0xB000 {
            return half;
        }
    }
}

const R8: u32 = 1 << 8;
const R9: u32 = 1 << 9;
const LR: u32 = 1 << 14;

/// FableOne: A random ARM program with the control flow titles are made of:
/// forward skips, counted loops, calls that nest, returns of every kind and
/// calls through a register into ARM and Thumb functions, with random
/// instructions between them all.
fn structured_arm(rng: &mut Rng) -> (Vec<u8>, Vec<(u32, Source)>, u32) {
    enum Item {
        Word(u32),
        /// a call of a leaf, with a condition
        Call(usize, u32),
    }
    // the leaves first, so calls know how many there are
    let leaf_count = 2 + rng.below(3) as usize;
    let mut leaves: Vec<Vec<Item>> = Vec::new();
    for k in 0..leaf_count {
        let mut body: Vec<Item> = (0..rng.below(6)).map(|_| Item::Word(sparing(rng, R8 | R9 | LR))).collect();
        let kind = rng.below(5);
        let mut leaf = Vec::new();
        match kind {
            0 => {
                leaf.append(&mut body);
                leaf.push(Item::Word(0xE12F_FF1E)); // bx lr
            }
            1 => {
                leaf.push(Item::Word(0xE92D_4010)); // push {r4, lr}
                leaf.append(&mut body);
                leaf.push(Item::Word(0xE8BD_8010)); // pop {r4, pc}
            }
            2 => {
                leaf.append(&mut body);
                leaf.push(Item::Word(0xE1A0_F00E)); // mov pc, lr
            }
            3 => {
                // a conditional return, then the rest
                leaf.push(Item::Word(rng.below(14) << 28 | 0x012F_FF1E));
                leaf.append(&mut body);
                leaf.push(Item::Word(0xE12F_FF1E));
            }
            _ => {
                // a call of a later leaf from inside this one
                leaf.push(Item::Word(0xE52D_E004)); // push {lr}
                leaf.append(&mut body);
                if k + 1 < leaf_count {
                    leaf.push(Item::Call(k + 1 + rng.below((leaf_count - k - 1) as u32) as usize, 0xE));
                }
                leaf.push(Item::Word(0xE49D_F004)); // pop {pc}
            }
        }
        leaves.push(leaf);
    }
    let mut main: Vec<Item> = Vec::new();
    for _ in 0..3 + rng.below(8) {
        match rng.below(8) {
            0 | 1 => {
                // skip the next few when a condition holds
                let skipped = 1 + rng.below(3);
                main.push(Item::Word(rng.below(15) << 28 | 0x0A00_0000 | (skipped - 1)));
                main.extend((0..skipped).map(|_| Item::Word(sparing(rng, R8 | R9))));
            }
            2 => {
                // a loop counted down in r9
                let length = 1 + rng.below(4);
                main.push(Item::Word(0xE3A0_9000 | (1 + rng.below(4))));
                main.extend((0..length).map(|_| Item::Word(sparing(rng, R8 | R9))));
                main.push(Item::Word(0xE259_9001)); // subs r9, r9, #1
                main.push(Item::Word(0x1A00_0000 | (0u32.wrapping_sub(length + 3) & 0x00FF_FFFF)));
            }
            3 | 4 => {
                let condition = if rng.one_in(3) { rng.below(14) } else { 0xE };
                main.push(Item::Call(rng.below(leaf_count as u32) as usize, condition));
            }
            5 => main.push(Item::Word(0xE12F_FF38)), // blx r8
            _ => main.push(Item::Word(sparing(rng, R8 | R9))),
        }
    }
    main.push(Item::Word(0xEF00_0000 | CHECKPOINT));

    // where everything goes, then the calls can be given their offsets
    let mut starts = Vec::new();
    let mut at = main.len() as u32;
    for leaf in &leaves {
        starts.push(at);
        at += leaf.len() as u32;
    }
    let mut words = Vec::new();
    for item in main.iter().chain(leaves.iter().flatten()) {
        let index = words.len() as u32;
        words.push(match *item {
            Item::Word(word) => word,
            Item::Call(leaf, condition) => {
                condition << 28 | 0x0B00_0000 | (starts[leaf].wrapping_sub(index + 2) & 0x00FF_FFFF)
            }
        });
    }
    // a Thumb function after the ARM ones, for blx r8 to reach some of the time
    let thumb_at = START + words.len() as u32 * 4;
    let mut halves: Vec<u16> = vec![0xB500]; // push {lr}
    halves.extend((0..rng.below(6)).map(|_| sparing_thumb(rng)));
    halves.push(0xBD00); // pop {pc}
    let mut text = arm(&words);
    text.extend(thumb(&halves));
    let mut seeds = vec![ENTRY, (thumb_at | 1, Source::Pointer)];
    seeds.extend(starts.iter().map(|&start| (START + start * 4, Source::Pointer)));
    let through_register = if rng.one_in(2) { thumb_at | 1 } else { START + starts[0] * 4 };
    (text, seeds, through_register)
}

#[test]
fn random_arm_programs_with_calls_loops_and_returns_match_the_interpreter() {
    let (mut native, mut other) = (0, 0);
    for seed in 1..=1200u64 {
        let mut rng = Rng(seed.wrapping_mul(0xD6E8_FEB8_6659_FD93) | 1);
        let (text, seeds, through_register) = structured_arm(&mut rng);
        let mut cpu = initial(seed, false);
        cpu.regs[8] = through_register;
        // FableOne: the stack clear of where r11's block transfers land
        cpu.regs[13] = DATA + 0x1C00;
        let counts = check(&format!("structured arm seed {seed}"), &text, &seeds, &cpu, &Memory::new(seed), false);
        native += counts.native;
        other += counts.callbacks + counts.stepped;
    }
    assert!(native > 10 * (other + 1), "{native} native, {other} interpreted");
    println!("structured arm: {native} instructions ran natively, {other} through the interpreter");
}

/// FableOne: The same for Thumb: skips, calls with bl and through a register,
/// an ARM function reached with blx, returns by bx and by pop, and pc read as
/// an operand.
fn structured_thumb(rng: &mut Rng) -> (Vec<u8>, Vec<(u32, Source)>, u32) {
    enum Item {
        Half(u16),
        /// bl to a Thumb leaf, or blx to the ARM one
        Call(Option<usize>),
    }
    let leaf_count = 2 + rng.below(2) as usize;
    let leaves: Vec<Vec<u16>> = (0..leaf_count)
        .map(|_| {
            let body: Vec<u16> = (0..rng.below(6)).map(|_| sparing_thumb(rng)).collect();
            if rng.one_in(2) {
                body.into_iter().chain([0x4770]).collect() // bx lr
            } else {
                [0xB500].into_iter().chain(body).chain([0xBD00]).collect()
            }
        })
        .collect();
    let mut main: Vec<Item> = Vec::new();
    for _ in 0..3 + rng.below(8) {
        match rng.below(9) {
            0 | 1 => {
                let skipped = 1 + rng.below(3);
                main.push(Item::Half((0xD000 | rng.below(14) << 8 | (skipped - 1)) as u16));
                main.extend((0..skipped).map(|_| Item::Half(sparing_thumb(rng))));
            }
            2 | 3 => main.push(Item::Call(Some(rng.below(leaf_count as u32) as usize))),
            4 => main.push(Item::Call(None)),
            5 => main.push(Item::Half(0x47C0)), // blx r8
            // add, cmp and mov with pc as the source
            6 => main.push(Item::Half((rng.pick(&[0x4478, 0x4578, 0x4678]) | rng.pick(&[0, 1, 2, 3, 4, 7])) as u16)),
            _ => main.push(Item::Half(sparing_thumb(rng))),
        }
    }
    main.push(Item::Half(0xDF00 | CHECKPOINT as u16));
    let size = |item: &Item| if matches!(item, Item::Call(_)) { 2 } else { 1 };
    let mut at: u32 = main.iter().map(size).sum();
    let mut starts = Vec::new();
    for leaf in &leaves {
        starts.push(at);
        at += leaf.len() as u32;
    }
    // the ARM function sits on a word boundary after the Thumb code
    let arm_at = (at + 1) & !1;
    let mut halves: Vec<u16> = Vec::new();
    for item in &main {
        let index = halves.len() as u32;
        match *item {
            Item::Half(half) => halves.push(half),
            Item::Call(leaf) => {
                // the offset is from the pair's address plus 4, and blx
                // rounds that down to a word
                let from = index + 2;
                let (target, low) = match leaf {
                    Some(leaf) => (starts[leaf], 0xF800),
                    None => (arm_at, 0xE800),
                };
                let offset = if leaf.is_some() { target.wrapping_sub(from) } else { target.wrapping_sub(from & !1) };
                halves.push((0xF000 | (offset >> 11) & 0x7FF) as u16);
                halves.push((low | offset & 0x7FF) as u16);
            }
        }
    }
    halves.extend(leaves.iter().flatten());
    if halves.len() as u32 != arm_at {
        halves.push(0x46C0); // nop
    }
    let mut text = thumb(&halves);
    let mut words: Vec<u32> = (0..rng.below(5)).map(|_| sparing(rng, R8 | R9 | LR)).collect();
    words.push(0xE12F_FF1E); // bx lr
    text.extend(arm(&words));
    let arm_address = START + arm_at * 2;
    let mut seeds = vec![THUMB_ENTRY, (arm_address, Source::Pointer)];
    seeds.extend(starts.iter().map(|&start| ((START + start * 2) | 1, Source::Pointer)));
    let through_register = if rng.one_in(2) { arm_address } else { (START + starts[0] * 2) | 1 };
    (text, seeds, through_register)
}

#[test]
fn random_thumb_programs_with_calls_and_returns_match_the_interpreter() {
    let (mut native, mut other) = (0, 0);
    for seed in 1..=1200u64 {
        let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
        let (text, seeds, through_register) = structured_thumb(&mut rng);
        let mut cpu = initial(seed, true);
        cpu.regs[8] = through_register;
        // FableOne: the stack clear of where r11's block transfers land
        cpu.regs[13] = DATA + 0x1C00;
        let counts = check(&format!("structured thumb seed {seed}"), &text, &seeds, &cpu, &Memory::new(seed), false);
        native += counts.native;
        other += counts.callbacks + counts.stepped;
    }
    assert!(native > 10 * (other + 1), "{native} native, {other} interpreted");
    println!("structured thumb: {native} instructions ran natively, {other} through the interpreter");
}

/// FableOne: A big game's code is more than one ARM64 call can cross, so its
/// far calls go through relays. Here every call is made to, in programs full
/// of calls, and the results still have to match the interpreter. On x86-64
/// calls reach everywhere and this only checks that islands in the image
/// disturb nothing; the relays themselves run on the ARM64 machine in CI.
#[test]
fn calls_through_relays_match_the_interpreter() {
    REACH.set(EVERYTHING_FAR);
    for seed in 1..=300u64 {
        let mut rng = Rng(seed.wrapping_mul(0xD6E8_FEB8_6659_FD93) | 1);
        let (text, seeds, through_register) = structured_arm(&mut rng);
        let mut cpu = initial(seed, false);
        cpu.regs[8] = through_register;
        cpu.regs[13] = DATA + 0x1C00;
        check(&format!("relayed arm seed {seed}"), &text, &seeds, &cpu, &Memory::new(seed), false);
        let mut rng = Rng(seed.wrapping_mul(0xA24B_AED4_963E_E407) | 1);
        let (text, seeds, through_register) = structured_thumb(&mut rng);
        let mut cpu = initial(seed, true);
        cpu.regs[8] = through_register;
        cpu.regs[13] = DATA + 0x1C00;
        check(&format!("relayed thumb seed {seed}"), &text, &seeds, &cpu, &Memory::new(seed), false);
    }
    REACH.set(Reach::NORMAL);
}

/// FableOne: The relays in ARM64 code made on any machine: every call lands
/// on a function's start or on a relay, and every relay used leads to a
/// function's start.
#[test]
fn relays_in_arm64_code_lead_to_function_starts() {
    let mut rng = Rng(0x5EED_5EED_5EED_5EED);
    let (text, seeds, _) = structured_arm(&mut rng);
    let program = Program { text: Segment { base: START, bytes: text }, seeds, slots: None };
    let analysis = discover::analyze(&program);
    let image = compile_with(&program, &analysis, Arch::Aarch64, 1, &|_: Progress| true, EVERYTHING_FAR).unwrap();
    let starts: Vec<u32> = std::iter::once(0).chain(image.entries.iter().map(|&(_, offset)| offset)).collect();
    let words: Vec<u32> = image.code.as_chunks::<4>().0.iter().map(|word| u32::from_le_bytes(*word)).collect();
    let mut relayed = 0;
    for (i, &word) in words.iter().enumerate() {
        if word >> 26 != 0b100101 {
            continue;
        }
        let target = (i as i64 * 4 + (((word << 6) as i32 >> 6) as i64) * 4) as usize;
        if starts.contains(&(target as u32)) {
            continue;
        }
        // not a function, so it has to be a relay: adrp x16, add x16, br x16
        let (adrp, add, br) = (words[target / 4], words[target / 4 + 1], words[target / 4 + 2]);
        assert_eq!((adrp & 0x9F00_001F, add & 0xFFC0_03FF, br), (0x9000_0010, 0x9100_0210, 0xD61F_0200));
        let pages = ((((adrp >> 5) & 0x7FFFF) << 2 | (adrp >> 29) & 3) << 11) as i32 >> 11;
        let leads_to = (((target as i64 >> 12) + pages as i64) << 12) as u32 + ((add >> 10) & 0xFFF);
        assert!(starts.contains(&leads_to), "a relay at {target:#X} leads to {leads_to:#X}, not a function");
        relayed += 1;
    }
    assert!(relayed > 0, "nothing went through a relay");
}

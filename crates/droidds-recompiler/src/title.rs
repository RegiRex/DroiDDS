//! FableOne: From a title's file to its recompiled code.

use std::path::Path;
use std::time::{Duration, Instant};

use recomp3ds::rom::Title;
use recomp3ds::{discover, Mods};

use crate::{compile, Arch, Image, Progress};

/// FableOne: What recompiling a title took, besides the image.
#[derive(Debug, Clone, Copy)]
pub struct Timing {
    /// FableOne: Reading the title and finding its functions.
    pub discovery: Duration,
    /// FableOne: Generating and linking the machine code.
    pub compilation: Duration,
}

/// FableOne: What can be said about a title before recompiling it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Info {
    pub program_id: u64,
    /// The size of the code that would be recompiled.
    pub code_bytes: u64,
}

/// FableOne: Reads a title's file far enough to say what it is, or why it
/// cannot be used. Encrypted dumps are turned down here.
pub fn inspect(rom: &Path) -> Result<Info, String> {
    let title = Title::load(rom).map_err(|error| error.to_string())?;
    Ok(Info { program_id: title.program_id(), code_bytes: u64::from(title.exheader.text.size) })
}

/// FableOne: Recompiles the executable of the title in a file. Its modules, which a
/// title loads wherever it likes while it runs, stay with the interpreter
/// for now.
pub fn recompile(
    rom: &Path,
    arch: Arch,
    threads: usize,
    progress: &(dyn Fn(Progress) -> bool + Sync),
) -> Result<(Image, Timing), String> {
    let started = Instant::now();
    let title = Title::load(rom).map_err(|error| error.to_string())?;
    let mut programs = recomp3ds::programs(&title, Mods::default()).map_err(|error| error.to_string())?;
    if programs.is_empty() {
        return Err("the title has no executable".into());
    }
    let (_, program) = programs.swap_remove(0);
    let analysis = discover::analyze(&program);
    let discovery = started.elapsed();
    let started = Instant::now();
    let mut image = compile(&program, &analysis, arch, threads, progress)?;
    image.program_id = title.program_id();
    Ok((image, Timing { discovery, compilation: started.elapsed() }))
}

/// FableOne: Recompiles a title into a file, which appears under its name only once
/// it is complete.
pub fn recompile_to(
    rom: &Path,
    output: &Path,
    arch: Arch,
    threads: usize,
    progress: &(dyn Fn(Progress) -> bool + Sync),
) -> Result<(Image, Timing), String> {
    let (image, timing) = recompile(rom, arch, threads, progress)?;
    let mut partial = output.as_os_str().to_owned();
    partial.push(".partial");
    let partial = Path::new(&partial);
    let written = std::fs::write(partial, image.to_bytes()).and_then(|_| std::fs::rename(partial, output));
    if let Err(error) = written {
        let _ = std::fs::remove_file(partial);
        return Err(format!("the recompiled code could not be kept: {error}"));
    }
    Ok((image, timing))
}

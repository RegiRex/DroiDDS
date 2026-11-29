//! FableOne: Recompiles a title from the command line and says what it took, for
//! measuring the recompiler on a development machine. The app does the same
//! through the library.

use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};

use droidds_recompiler::{title, Arch};

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let (rom, output, arch) = match arguments.as_slice() {
        [rom, output] => (rom, output, Arch::host()),
        [rom, output, arch] if arch == "arm64" => (rom, output, Some(Arch::Aarch64)),
        [rom, output, arch] if arch == "x86_64" => (rom, output, Some(Arch::X86_64)),
        _ => {
            eprintln!("usage: droidds-recompile <title> <output image> [arm64|x86_64]");
            std::process::exit(2);
        }
    };
    let Some(arch) = arch else {
        eprintln!("this machine's processor is not one code can be made for, name one");
        std::process::exit(2);
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get());
    let shown = AtomicUsize::new(0);
    let progress = |progress: droidds_recompiler::Progress| {
        let percent = progress.done * 100 / progress.total.max(1);
        if shown.swap(percent, Ordering::Relaxed) != percent && percent.is_multiple_of(10) {
            eprintln!("{percent}%");
        }
        true
    };
    match title::recompile_to(Path::new(rom), Path::new(output), arch, threads, &progress) {
        Ok((image, timing)) => {
            let stats = image.stats;
            println!("program_id,arch,threads,functions,instructions,interpreted,entries,code_bytes,discovery_s,compilation_s");
            println!(
                "{:016x},{:?},{threads},{},{},{},{},{},{:.2},{:.2}",
                image.program_id,
                image.arch,
                stats.functions,
                stats.instructions,
                stats.interpreted,
                image.entries.len(),
                image.code.len(),
                timing.discovery.as_secs_f64(),
                timing.compilation.as_secs_f64()
            );
        }
        Err(error) => {
            eprintln!("{error}");
            std::process::exit(1);
        }
    }
}

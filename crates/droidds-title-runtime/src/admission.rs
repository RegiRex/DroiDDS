//! FableOne: Admitting a game before any of it runs: the title's own file,
//! the code recompiled for it on this device, and where its saves live.
//! This replaces the earlier admission of a manifest and a library built on
//! another machine.

use crate::GameOptions;
use std::{
    fs,
    path::{Component, Path},
};
use zakuro_core::{loader, Config, System};

/// FableOne: The most code or module data a title may ask the loader to hold.
const MAX_COMPONENT: u64 = 64 * 1024 * 1024;

// CodexAstraUlt: Paths are absolute and free of navigation and symbolic links,
// so an admitted location cannot be redirected between the check and its use.
fn plain(path: &Path, missing: bool) -> Result<(), String> {
    if !path.is_absolute() {
        return Err("title_path_must_be_absolute".into());
    }
    let mut prefix = std::path::PathBuf::new();
    for part in path.components() {
        if matches!(part, Component::ParentDir | Component::CurDir) {
            return Err("title_path_navigation_rejected".into());
        }
        prefix.push(part);
        match fs::symlink_metadata(&prefix) {
            Ok(metadata) if metadata.file_type().is_symlink() => {
                return Err("title_path_symlink_rejected".into())
            }
            Ok(_) => {}
            Err(error) if missing && error.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return Err("title_path_unavailable".into()),
        }
    }
    Ok(())
}

/// FableOne: Turns down a title whose header asks for more memory than any
/// real one does, before the loader allocates or decompresses anything.
fn preflight(input: &Path) -> Result<(), String> {
    let title = zakuro_fs::Title::load(input).map_err(|_| "title_preflight_loader_rejected")?;
    let raw = title
        .exefs_file(".code")
        .ok_or("title_preflight_code_missing")?;
    let bytes = if title.exheader.compress_code {
        zakuro_fs::lz77::decompressed_size(raw)
            .map_err(|_| "title_preflight_compression_invalid")?
    } else {
        raw.len()
    };
    if raw.len() as u64 > MAX_COMPONENT || bytes as u64 > MAX_COMPONENT {
        return Err("title_preflight_code_size_rejected".into());
    }
    if u64::from(title.exheader.bss_size) > 256 * 1024 * 1024
        || u64::from(title.exheader.stack_size) > 64 * 1024 * 1024
    {
        return Err("title_preflight_memory_request_rejected".into());
    }
    Ok(())
}

/// FableOne: Loads a game from the library. The recompiled image is checked
/// against the code actually mapped before any of it can run: it has to be for
/// this title, made from exactly these bytes, by this recompiler, for this
/// processor. Anything else is turned down and the caller recompiles.
pub(crate) fn load_game(
    options: &GameOptions<'_>,
) -> Result<(System, Option<droidds_recompiler::Loaded>, crate::Identity), String> {
    plain(options.input, false)?;
    plain(options.data_directory, true)?;
    if options.input.starts_with(options.data_directory) {
        return Err("title_storage_layout_invalid".into());
    }
    for name in ["mods", "cheats"] {
        if fs::symlink_metadata(options.data_directory.join(name)).is_ok() {
            return Err("title_runtime_overlays_not_supported".into());
        }
    }
    preflight(options.input)?;
    fs::create_dir_all(options.data_directory).map_err(|_| "title_data_directory_unavailable")?;
    plain(options.data_directory, false)?;
    let mut system = loader::load(
        options.input,
        Config {
            data_dir: Some(options.data_directory.to_path_buf()),
            find_recompiled: false,
            recompiled: None,
            linked: None,
            hardware_renderer: false,
            texture_packs: false,
            skip_idle_loops: false,
            strict_diagnostics: true,
            ..Config::default()
        },
    )
    .map_err(|_| "title_loader_rejected")?;
    // CodexAstraUlt: Nothing optional may have attached itself to the session.
    if system.recompiled.is_some()
        || system.hints.is_some()
        || !system.dlc.is_empty()
        || system.cheats.iter().any(|cheat| cheat.enabled)
        || system.cpu.cycles != 0
        || system.frames != 0
    {
        return Err("title_unexpected_runtime_option".into());
    }
    let title = system.title.as_ref().ok_or("title_runtime_image_missing")?;
    let (program_id, text) = (title.program_id(), title.exheader.text);
    let mut identity = crate::Identity {
        program_id: format!("{program_id:016x}"),
        code_hash: None,
    };
    let Some(path) = options.code else {
        return Ok((system, None, identity));
    };
    plain(path, false)?;
    let bytes = fs::read(path).map_err(|_| "title_code_image_unavailable")?;
    let image =
        droidds_recompiler::Image::from_bytes(&bytes).map_err(|_| "title_code_image_rejected")?;
    drop(bytes);
    let mut mapped = vec![0u8; text.size as usize];
    if !system.memory.is_readable(text.address, text.size) {
        return Err("title_segment_unreadable".into());
    }
    system.memory.read_bytes(text.address, &mut mapped);
    if image.program_id != program_id || image.code_hash != droidds_recompiler::code_hash(&mapped) {
        return Err("title_code_image_is_for_other_code".into());
    }
    // CodexAstraUlt: Guest writes into recompiled text stop the session rather
    // than leave native code running against changed bytes.
    system
        .memory
        .install_base_code_fence(text.address, text.num_pages * 4096)?;
    let loaded = image.load().map_err(|_| "title_code_image_not_loadable")?;
    // FableOne: SAFETY: the session keeps the loaded code for longer than the
    // system that holds this library
    let linked = unsafe { loaded.linked(program_id) };
    let mut library = zakuro_core::recompiled::Library::linked(&linked)
        .map_err(|_| "title_native_library_rejected")?;
    library.restrict_to_executable();
    if !library.has_code(text.address) {
        return Err("title_native_origins_or_entry_mismatch".into());
    }
    system.memory.verify_base_code_fence()?;
    system.recompiled = Some(library);
    identity.code_hash = Some(format!("{:016x}", image.code_hash));
    Ok((system, Some(loaded), identity))
}

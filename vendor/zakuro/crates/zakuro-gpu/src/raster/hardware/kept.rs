//! FableOne: the pipeline keys a game used, kept on disk beside the driver's
//! pipeline cache, so the next session builds them on the compiler threads
//! while the game starts instead of meeting each one on the frame path.
//!
//! The driver's cache alone (`kept_pipelines`) makes a pipeline quicker to
//! create, but nothing created it before a draw asked for it, and a draw that
//! asks for a generic pipeline that is not there yet waits for it
//! (`Hardware::pipeline`). The list of keys is what tells a new session what
//! to build. It is the same file an install-time trace or an import of a
//! trace from another program writes to, so a game can start with every
//! pipeline it is known to need.
//!
//! A key is kept without its vertex module: only whether the GPU shades the
//! vertices. A translated program's module exists only once its program has
//! been seen in this session, so a kept key is built with the interpreter
//! (`shade.vert`), which draws the same, and the translated pipeline is made
//! in the background as before when the program comes.
//!
//! The file: an 8-byte magic, a u64 stamp of the shaders the keys are for, a
//! u32 count, then that many 128-byte entries, all little-endian. A file whose
//! stamp differs (Zakuro's shaders changed) or that is cut short is ignored:
//! keys are only a head start, never needed for drawing correctly.

use super::{PipelineKey, VertexStage, FRAGMENT_CONSTANTS};
use crate::blend::LogicOp;
use std::path::{Path, PathBuf};

/// FableOne: what the file starts with, its last byte the format's version
const MAGIC: [u8; 8] = *b"DDSKEYS\x01";
/// FableOne: flags, logic op, mask, a spare byte, the blend register, then
/// the fragment shader's specialization constants
const ENTRY_BYTES: usize = 8 + 4 * FRAGMENT_CONSTANTS;
const HEADER_BYTES: usize = 8 + 8 + 4;
/// FableOne: how many keys a game keeps at most; games use hundreds to a few
/// thousand, and a list past this is more likely a bug than a game
pub(super) const MOST_KEYS: usize = 8192;

const BLEND: u8 = 1;
const LOGIC_OP: u8 = 2;
const DEPTH: u8 = 4;
const SHADED: u8 = 8;

/// FableOne: the file of keys that goes with a file of kept pipelines
pub(super) fn keys_path(pipelines: &Path) -> PathBuf {
    pipelines.with_extension("keys")
}

/// FableOne: a stamp of the shaders a key's constants are read by, FNV-1a
/// over their SPIR-V: keys made for other shaders are not built
pub(super) fn stamp(shaders: &[&[u8]]) -> u64 {
    shaders.iter().flat_map(|shader| shader.iter()).fold(0xcbf2_9ce4_8422_2325u64, |hash, &byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    })
}

/// FableOne: a pipeline key as it is kept, with the vertex stage reduced to
/// whether the GPU shades the vertices
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(super) struct KeptKey {
    blend: Option<u32>,
    logic_op: Option<LogicOp>,
    mask: u8,
    depth: bool,
    shaded: bool,
    fragment: [u32; FRAGMENT_CONSTANTS],
}

impl KeptKey {
    /// FableOne: the key a draw asked for, as it is kept
    pub(super) fn of(key: &PipelineKey) -> KeptKey {
        KeptKey {
            blend: key.blend,
            logic_op: key.logic_op,
            mask: key.mask as u8,
            depth: key.depth,
            shaded: key.vertex != VertexStage::Placed,
            fragment: key.fragment,
        }
    }

    /// FableOne: the key to build in this session: a draw the GPU shaded
    /// gets the interpreter, or, where this session shades on the CPU, the
    /// placed vertex stage it draws through there
    pub(super) fn key(&self, shades: bool) -> PipelineKey {
        PipelineKey {
            blend: self.blend,
            logic_op: self.logic_op,
            mask: u32::from(self.mask),
            depth: self.depth,
            vertex: if self.shaded && shades { VertexStage::Interpreted } else { VertexStage::Placed },
            fragment: self.fragment,
        }
    }

    fn write(&self, out: &mut Vec<u8>) {
        let flags = self.blend.map_or(0, |_| BLEND)
            | self.logic_op.map_or(0, |_| LOGIC_OP)
            | if self.depth { DEPTH } else { 0 }
            | if self.shaded { SHADED } else { 0 };
        let logic_op = self.logic_op.map_or(0, |op| LogicOp::ALL.iter().position(|&known| known == op).unwrap_or(0) as u8);
        out.extend_from_slice(&[flags, logic_op, self.mask, 0]);
        out.extend_from_slice(&self.blend.unwrap_or(0).to_le_bytes());
        for constant in self.fragment {
            out.extend_from_slice(&constant.to_le_bytes());
        }
    }

    /// FableOne: the key w/ the fragment values raster.frag never reads cleared (see
    /// hardware's canonical), for keys written before that was done; called on the thread
    /// that reads the kept keys when a game starts
    pub(super) fn canonical(mut self) -> Self {
        super::canonical(&mut self.fragment);
        self
    }

    fn read(entry: &[u8]) -> Option<KeptKey> {
        let word = |at: usize| u32::from_le_bytes(entry[at..at + 4].try_into().unwrap());
        let [flags, logic_op, mask, _] = entry[..4].try_into().ok()?;
        if flags & !(BLEND | LOGIC_OP | DEPTH | SHADED) != 0 || mask > 0xF {
            return None;
        }
        let mut fragment = [0; FRAGMENT_CONSTANTS];
        for (i, constant) in fragment.iter_mut().enumerate() {
            *constant = word(8 + 4 * i);
        }
        Some(KeptKey {
            blend: (flags & BLEND != 0).then(|| word(4)),
            logic_op: if flags & LOGIC_OP != 0 { Some(*LogicOp::ALL.get(usize::from(logic_op))?) } else { None },
            mask,
            depth: flags & DEPTH != 0,
            shaded: flags & SHADED != 0,
            fragment,
        })
    }
}

/// FableOne: the bytes of a file of keys
pub(super) fn encode(stamp: u64, keys: &[KeptKey]) -> Vec<u8> {
    let keys = &keys[..keys.len().min(MOST_KEYS)];
    let mut out = Vec::with_capacity(HEADER_BYTES + keys.len() * ENTRY_BYTES);
    out.extend_from_slice(&MAGIC);
    out.extend_from_slice(&stamp.to_le_bytes());
    out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
    for key in keys {
        key.write(&mut out);
    }
    out
}

/// FableOne: the keys in a file's bytes, none if the file is for other
/// shaders, of another format or damaged
pub(super) fn decode(stamp: u64, bytes: &[u8]) -> Vec<KeptKey> {
    let header = bytes.get(..HEADER_BYTES);
    let Some(header) = header.filter(|header| header[..8] == MAGIC) else {
        return Vec::new();
    };
    if u64::from_le_bytes(header[8..16].try_into().unwrap()) != stamp {
        return Vec::new();
    }
    let count = u32::from_le_bytes(header[16..20].try_into().unwrap()) as usize;
    let entries = &bytes[HEADER_BYTES..];
    if count > MOST_KEYS || entries.len() != count * ENTRY_BYTES {
        return Vec::new();
    }
    entries.chunks_exact(ENTRY_BYTES).map(KeptKey::read).collect::<Option<Vec<_>>>().unwrap_or_default()
}

/// FableOne: the keys kept for a game, none when there is no file yet
pub(super) fn read(path: &Path, stamp: u64) -> Vec<KeptKey> {
    std::fs::read(path).map(|bytes| decode(stamp, &bytes)).unwrap_or_default()
}

/// FableOne: writes a file of keys through a file of its own and a rename, so
/// a session killed halfway leaves the last whole one. On a thread of its own:
/// the caller is the render thread, which must not wait for storage.
pub(super) fn write_soon(path: PathBuf, bytes: Vec<u8>) {
    let (thread_path, thread_bytes) = (path.clone(), bytes.clone());
    let spawned = std::thread::Builder::new().name("pipeline keys".into()).spawn(move || write(&thread_path, &thread_bytes));
    if spawned.is_err() {
        write(&path, &bytes);
    }
}

/// FableOne: writes a file of keys now, through a file of its own and a
/// rename; for when the renderer goes and nothing is drawn any more
pub(super) fn write(path: &Path, bytes: &[u8]) {
    // (the thread's id too: a write on the way out can meet one still going)
    let partial = path.with_extension(format!("keys.{}.{:?}.partial", std::process::id(), std::thread::current().id()));
    let written = path
        .parent()
        .map_or(Ok(()), std::fs::create_dir_all)
        .and_then(|()| std::fs::write(&partial, bytes))
        .and_then(|()| std::fs::rename(&partial, path));
    if let Err(error) = written {
        log::warn!("could not keep the pipeline keys in {}, {error}", path.display());
        let _ = std::fs::remove_file(&partial);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample(shaded: bool, blend: Option<u32>, logic_op: Option<LogicOp>) -> KeptKey {
        let mut fragment = [0; FRAGMENT_CONSTANTS];
        for (i, constant) in fragment.iter_mut().enumerate() {
            *constant = (i as u32).wrapping_mul(0x9E37_79B9);
        }
        KeptKey { blend, logic_op, mask: 0xB, depth: true, shaded, fragment }
    }

    #[test]
    fn keys_come_back_as_they_were_kept() {
        let keys = vec![
            sample(true, Some(0x7605_0101), None),
            sample(false, None, Some(LogicOp::Xor)),
            sample(true, None, Some(LogicOp::OrInverted)),
        ];
        assert_eq!(decode(7, &encode(7, &keys)), keys);
    }

    #[test]
    fn keys_for_other_shaders_or_damaged_files_are_left_out() {
        let bytes = encode(7, &[sample(true, None, None)]);
        assert!(decode(8, &bytes).is_empty());
        assert!(decode(7, &bytes[..bytes.len() - 1]).is_empty());
        let mut bad = bytes.clone();
        bad[HEADER_BYTES] = 0x80;
        assert!(decode(7, &bad).is_empty());
        assert!(decode(7, b"not keys").is_empty());
    }

    #[test]
    fn a_key_is_built_with_the_vertex_stage_this_session_has() {
        let shaded = sample(true, None, None);
        assert_eq!(shaded.key(true).vertex, VertexStage::Interpreted);
        assert_eq!(shaded.key(false).vertex, VertexStage::Placed);
        assert_eq!(sample(false, None, None).key(true).vertex, VertexStage::Placed);
        assert_eq!(KeptKey::of(&shaded.key(true)), shaded);
    }

    #[test]
    fn a_file_is_written_whole_and_read_back() {
        let dir = std::env::temp_dir().join(format!("zakuro-keys-{}", std::process::id()));
        let path = dir.join("0004000000123400.keys");
        let keys = vec![sample(true, Some(1), None)];
        write_soon(path.clone(), encode(3, &keys));
        let mut read_back = Vec::new();
        for _ in 0..200 {
            read_back = read(&path, 3);
            if !read_back.is_empty() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(read_back, keys);
        let _ = std::fs::remove_dir_all(dir);
    }
}

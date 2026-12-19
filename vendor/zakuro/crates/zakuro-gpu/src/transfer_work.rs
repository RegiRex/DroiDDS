//! CodexAstraUlt: Fixed host observations at transfer boundaries, not guest state.

use std::time::Duration;

/// CodexAstraUlt: Hardware and software phases are subsets of `wall`; their
/// enclosing GSP/SVC timers already include this work. Hardware time includes
/// reconciliation, command recording, captures and any submission waits.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DisplayTransferDiagnostics {
    pub calls: u64,
    pub wall: Duration,
    pub hardware_attempts: u64,
    pub hardware_accepted: u64,
    /// CodexAstraUlt: Declined or errored hardware attempts that continue on
    /// the existing software route; this is not a software raster fallback.
    pub hardware_fallbacks: u64,
    /// CodexAstraUlt: Errors returned by the hardware transfer attempt only;
    /// existing sync_memory logged failures are outside this count. This does
    /// not replace the renderer's separate failure diagnostics.
    pub hardware_errors: u64,
    pub hardware_tiled: u64,
    pub hardware_linear: u64,
    pub hardware_wall: Duration,
    pub software_calls: u64,
    pub software_empty: u64,
    pub input_sync_wall: Duration,
    pub output_sync_wall: Duration,
    pub software_copy_wall: Duration,
}

/// CodexAstraUlt: Texture copying keeps its original read/write ordering.
/// Synchronization and byte-copy phases are disjoint subsets of `wall`, not
/// additional core or GPU execution time; an empty request still counts.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TextureCopyDiagnostics {
    pub calls: u64,
    pub contiguous_calls: u64,
    pub strided_calls: u64,
    /// FableOne: copies the GPU made itself, out of a buffer it drew.
    pub gpu_calls: u64,
    pub wall: Duration,
    pub input_sync_wall: Duration,
    pub output_sync_wall: Duration,
    pub copy_wall: Duration,
}

/// CodexAstraUlt: Inline storage stays constant across requests. No addresses,
/// format histories, private data or per-pixel timing enter these observations.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct TransferProcessingDiagnostics {
    pub display: DisplayTransferDiagnostics,
    pub texture: TextureCopyDiagnostics,
}

/// FableOne: One kind of transfer request a title makes, with how often and
/// for how long. A game repeats a handful of these every frame, and which
/// ones they are decides what is worth moving onto the GPU.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TransferShape {
    /// true for a display transfer, false for a texture copy.
    pub display: bool,
    /// whether the GPU did it; the CPU otherwise, after reading back.
    pub on_gpu: bool,
    pub input: u32,
    pub output: u32,
    /// the request's three other words as the title wrote them: a display
    /// transfer's input size, output size and flags, a texture copy's byte
    /// count, input gap and output gap.
    pub words: [u32; 3],
    pub calls: u64,
    pub wall: Duration,
}

/// FableOne: The shapes seen, at most SHAPES of them, and the requests of
/// any shape past those counted together.
#[derive(Debug, Default, Clone)]
pub struct TransferShapes {
    pub shapes: Vec<TransferShape>,
    pub other_calls: u64,
    pub other_wall: Duration,
}

impl TransferShapes {
    const SHAPES: usize = 48;

    pub(crate) fn record(&mut self, display: bool, on_gpu: bool, input: u32, output: u32, words: [u32; 3], wall: Duration) {
        let same = |shape: &&mut TransferShape| {
            shape.display == display && shape.on_gpu == on_gpu && shape.input == input && shape.output == output && shape.words == words
        };
        if let Some(shape) = self.shapes.iter_mut().find(same) {
            shape.calls = shape.calls.saturating_add(1);
            shape.wall = shape.wall.saturating_add(wall);
        } else if self.shapes.len() < Self::SHAPES {
            self.shapes.push(TransferShape { display, on_gpu, input, output, words, calls: 1, wall });
        } else {
            self.other_calls = self.other_calls.saturating_add(1);
            self.other_wall = self.other_wall.saturating_add(wall);
        }
    }
}

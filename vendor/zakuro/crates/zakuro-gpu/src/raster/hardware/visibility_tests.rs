// CodexAstraUlt: Included by hardware::tests so authored visibility fixtures
// share its bounded guest-memory adapter without widening production APIs.

// CodexAstraUlt: Encode only the positive viewport sizes this original scene
// uses. The fixture renders real triangles through the ordinary raster entry.
fn visibility_float24(value: f32) -> u32 {
    let bits = value.to_bits();
    let exponent = ((bits >> 23) & 0xff) - 127 + 63;
    (exponent << 16) | ((bits >> 7) & 0xffff)
}

// CodexAstraUlt: A color-only target keeps the alias case independent of depth
// readback. Height and viewport are separate so a tall image has clean rows.
fn visibility_registers(address: u32, height: u32, viewport_y: u32) -> Vec<u32> {
    let mut registers = vec![0; 0x300];
    registers[REG_VIEWPORT_WIDTH] = visibility_float24(4.0);
    registers[REG_VIEWPORT_HEIGHT] = visibility_float24(4.0);
    registers[REG_VIEWPORT_XY] = viewport_y << 16;
    registers[REG_COLOR_BUFFER_ADDRESS] = address >> 3;
    // FableOne: bit 24 set, as titles set it; Zakuro v0.2.33 draws upside
    // down into a buffer whose bit is clear.
    registers[REG_FRAMEBUFFER_DIMENSIONS] = 8 | ((height - 1) << 12) | 1 << 24;
    registers[REG_COLOR_BUFFER_WRITE] = 0xf;
    registers[REG_DEPTH_COLOR_MASK] = 0xf << 8;
    registers[REG_LOGIC_OP] = 3;
    registers
}

// CodexAstraUlt: The authored oversized triangle covers every target sample;
// texture coordinates independently cover exactly one full texture.
fn visibility_triangle(color: Vec4) -> Vec<super::super::Vertex> {
    [[-1.0, -1.0, 0.0, 0.0], [3.0, -1.0, 2.0, 0.0], [-1.0, 3.0, 0.0, 2.0]]
        .into_iter()
        .map(|[x, y, u, v]| super::super::Vertex {
            clip: [x, y, -0.5, 1.0],
            color,
            texcoords: [[u, v], [0.0; 2], [0.0; 2]],
            quaternion: [0.0, 0.0, 0.0, 1.0],
            view: [0.0; 3],
            // FableOne: upstream v0.2.33's projected-texture w, 1 divides nothing.
            texcoord0_w: 1.0,
        })
        .collect()
}

// CodexAstraUlt: Use the production texture-source decision, sampling draw,
// and final GPU writeback. The oracle specifies exact guest colors rather
// than duplicating the source-selection or generation-cache implementation.
#[derive(Clone, Copy)]
enum VisibilityLower {
    SameSurface,
    Alias,
    Cpu,
    Unchanged,
}

// CodexAstraUlt: Four ownership cases use the same upper-tile draw and sampler,
// making a preserved cache fast path observable alongside each coherence edge.
fn visibility_alias_scene(lower_kind: VisibilityLower) -> (Vec<u8>, bool, bool) {
    use super::super::{Resources, Vertices, rasterize};
    const SOURCE: u32 = 0x4000;
    const OUTPUT: u32 = 0x8000;
    let alias = matches!(lower_kind, VisibilityLower::Alias);
    let cpu_lower = matches!(lower_kind, VisibilityLower::Cpu);
    let unchanged = matches!(lower_kind, VisibilityLower::Unchanged);
    let mut memory = TransferMemory::original();
    let hardware = Hardware::new().expect("Vulkan renderer for authored alias visibility");
    let mut resources = Resources { hardware: Some(hardware), ..Default::default() };

    let red = visibility_triangle([1.0, 0.0, 0.0, 1.0]);
    let tall = visibility_registers(SOURCE, 16, 8);
    rasterize(&tall, &mut memory, &mut resources, Vertices::Shaded(&red)).unwrap();
    // CodexAstraUlt: The CPU variant edits only rows outside the first draw's
    // guarded range. No synchronization is required before that guest write.
    if cpu_lower {
        let mut encoded = [0; 4];
        ColorFormat::Rgba8.encode([0, 255, 0, 255], &mut encoded);
        memory.write(SOURCE + 256, &encoded.repeat(64));
    } else if !unchanged {
        let green = visibility_triangle([0.0, 1.0, 0.0, 1.0]);
        let lower = if alias {
            visibility_registers(SOURCE + 256, 8, 0)
        } else {
            visibility_registers(SOURCE, 16, 0)
        };
        rasterize(&lower, &mut memory, &mut resources, Vertices::Shaded(&green)).unwrap();
    }
    let texture = DrawnTexture { addr: SOURCE, width: 8, height: 16, format: ColorFormat::Rgba8 };
    let hardware = resources.hardware.as_ref().unwrap();
    assert_eq!(hardware.surfaces.iter().filter(|s| s.dirty.is_some()).count(), if alias { 2 } else { 1 });
    let direct_copy = hardware.holds(&mut memory, &texture);
    let untouched = if cpu_lower { 256 } else { 512 };
    assert!(memory.0[SOURCE as usize..SOURCE as usize + untouched].iter().all(|&byte| byte == 0x93),
        "GPU-produced rows must remain GPU-owned before sampling");

    let mut sampling = visibility_registers(OUTPUT, 16, 0);
    sampling[REG_VIEWPORT_HEIGHT] = visibility_float24(8.0);
    sampling[REG_TEXTURE_CONFIG] = 1;
    sampling[REG_TEXTURE0_DIMENSIONS] = 16 | (8 << 16);
    sampling[REG_TEXTURE0_ADDRESS] = SOURCE >> 3;
    sampling[0x0c0] = 0x3 | (0x3 << 16);
    for stage in [0x0c8, 0x0d0, 0x0d8, 0x0f0, 0x0f8] {
        sampling[stage] = 0xf | (0xf << 16);
    }
    let white = visibility_triangle([1.0; 4]);
    rasterize(&sampling, &mut memory, &mut resources, Vertices::Shaded(&white)).unwrap();
    let cached = resources.hardware.as_ref().unwrap().copies.contains_key(&texture);
    resources.hardware.as_mut().unwrap().flush(&mut memory).unwrap();

    let mut expected_source = Vec::new();
    let lower_color = if unchanged { [0x93; 4] } else { [0, 255, 0, 255] };
    for color in [[255, 0, 0, 255], lower_color] {
        let mut encoded = [0; 4];
        ColorFormat::Rgba8.encode(color, &mut encoded);
        expected_source.extend(encoded.repeat(64));
    }
    assert_eq!(&memory.0[SOURCE as usize..SOURCE as usize + 512], expected_source.as_slice(),
        "each producer's original guest bytes survive alias reconciliation");
    (memory.0[OUTPUT as usize..OUTPUT as usize + 512].to_vec(), direct_copy, cached)
}

// CodexAstraUlt: A taller source dirty only in its first tile must not hide a
// newer overlapping surface in its second tile. The control still reuses a
// direct GPU texture copy when one image owns every requested row.
#[test]
fn disjoint_dirty_alias_rows_reach_texture_samples_without_losing_cached_control() {
    let mut expected_output = Vec::new();
    // CodexAstraUlt: The PICA texture orientation and this triangle preserve
    // tile order in guest memory: the source's upper tile precedes its lower.
    for color in [[255, 0, 0, 255], [0, 255, 0, 255]] {
        let mut encoded = [0; 4];
        ColorFormat::Rgba8.encode(color, &mut encoded);
        expected_output.extend(encoded.repeat(64));
    }
    let (control, direct, cached) = visibility_alias_scene(VisibilityLower::SameSurface);
    for (pixel, (actual, expected)) in control.chunks_exact(4).zip(expected_output.chunks_exact(4)).enumerate() {
        assert_eq!(actual, expected, "one GPU-owned surface sample {pixel}");
    }
    assert!(direct && cached, "the unaffected complete source retains its cached GPU copy");
    let (aliased, direct, cached) = visibility_alias_scene(VisibilityLower::Alias);
    for (pixel, (actual, expected)) in aliased.chunks_exact(4).zip(expected_output.chunks_exact(4)).enumerate() {
        assert_eq!(actual, expected, "newer alias rows must reach actual sample {pixel}");
    }
    assert!(!direct && !cached, "ambiguous ownership uses the existing synchronized memory route");
}

// CodexAstraUlt: CPU edits in clean rows are a separate coherence edge from
// two GPU aliases. A partial surface must merge them before sampling; the
// newer bytes are intentionally different from its old upload shadow.
#[test]
fn cpu_writes_outside_dirty_rows_reach_texture_samples() {
    let (control, _, _) = visibility_alias_scene(VisibilityLower::SameSurface);
    let (cpu_rows, _, _) = visibility_alias_scene(VisibilityLower::Cpu);
    for (pixel, (actual, expected)) in cpu_rows.chunks_exact(4).zip(control.chunks_exact(4)).enumerate() {
        assert_eq!(actual, expected, "unguarded CPU and GPU rows must reach sample {pixel}");
    }
}

// CodexAstraUlt: Unchanged clean rows must not force synchronization merely
// because the texture spans beyond the dirty tile. Verify exact pixels and
// cache use so the correctness guard retains the existing fast path.
#[test]
fn unchanged_clean_rows_keep_the_partial_surface_gpu_texture_cache() {
    let (output, direct, cached) = visibility_alias_scene(VisibilityLower::Unchanged);
    let mut encoded = [0; 4];
    ColorFormat::Rgba8.encode([255, 0, 0, 255], &mut encoded);
    let mut expected = encoded.repeat(64);
    expected.extend([0x93; 256]);
    for (pixel, (actual, expected)) in output.chunks_exact(4).zip(expected.chunks_exact(4)).enumerate() {
        assert_eq!(actual, expected, "unchanged partial source sample {pixel}");
    }
    assert!(direct && cached, "unchanged partial source remains a GPU texture copy");
}

// CodexAstraUlt: Both contiguous and scattered guest mappings expose the same
// authored bytes. Record only accesses made by the ownership check, so tests
// can prove that dirty GPU rows are never fetched from stale guest memory.
struct VisibilityMemory {
    bytes: TransferMemory,
    contiguous: bool,
    slices: usize,
    reads: Vec<(u32, usize)>,
}

impl GpuMemory for VisibilityMemory {
    fn read(&mut self, addr: u32, out: &mut [u8]) {
        self.reads.push((addr, out.len()));
        self.bytes.read(addr, out);
    }

    fn write(&mut self, addr: u32, bytes: &[u8]) {
        self.bytes.write(addr, bytes);
    }

    fn slice(&mut self, addr: u32, len: usize) -> Option<&[u8]> {
        self.slices += 1;
        if !self.contiguous {
            return None;
        }
        self.bytes.0.get(addr as usize..addr as usize + len)
    }
}

impl VisibilityMemory {
    fn reset_accesses(&mut self) {
        self.slices = 0;
        self.reads.clear();
    }
}

// CodexAstraUlt: A 32-row texture inside a 64-row source has clean prefix and
// suffix spans around one GPU-written tile. Every supported pixel width and
// both constant/patterned shadows cross the scattered fallback's stack chunks.
// Boundary edits validate the requested bytes, without reproducing its loop.
#[test]
fn clean_texture_spans_observe_scattered_memory_and_exact_boundaries() {
    const SOURCE: u32 = 0x4000;
    for format in [ColorFormat::Rgba8, ColorFormat::Rgb8, ColorFormat::Rgb565] {
        for uniform in [false, true] {
            let bpp = format.bytes_per_pixel() as u32;
            let row_bytes = 32 * bpp;
            let mut memory = VisibilityMemory {
                bytes: TransferMemory::original(), contiguous: true, slices: 0, reads: Vec::new(),
            };
            for y in 0..64 {
                for x in 0..32 {
                    let color = if uniform { [73, 151, 207, 255] }
                        else { [(x * 7) as u8, (y * 3) as u8, ((x + y) * 5) as u8, 255] };
                    let at = SOURCE as usize + pixel_offset(true, x, y, 32, bpp);
                    format.encode(color, &mut memory.bytes.0[at..at + bpp as usize]);
                }
            }
            let mut hardware = Hardware::new().expect("Vulkan renderer for clean-span memory boundaries");
            hardware.begin().unwrap();
            let source = hardware.surface(&mut memory, SOURCE, (32, 64), Kind::Color(format), true).unwrap();
            let first = SOURCE + 16 * row_bytes;
            let end = SOURCE + 48 * row_bytes;
            let texture = DrawnTexture { addr: first, width: 32, height: 32, format };
            for contiguous in [true, false] {
                memory.contiguous = contiguous;
                hardware.surfaces[source].dirty = Some((24, 32));
                memory.reset_accesses();
                assert!(hardware.holds(&mut memory, &texture));
                if contiguous {
                    assert!(memory.reads.is_empty());
                } else {
                    assert!(memory.reads.len() > 1, "authored clean spans require several bounded reads");
                    assert_eq!(memory.reads.iter().map(|(_, len)| len).sum::<usize>(), (24 * row_bytes) as usize);
                    for &(addr, len) in &memory.reads {
                        let past = addr + len as u32;
                        assert!(addr >= first && past <= end);
                        assert!(past <= SOURCE + 24 * row_bytes || addr >= SOURCE + 32 * row_bytes,
                            "dirty guest bytes are not a valid ownership oracle");
                        assert!(len <= 768 && len.is_multiple_of(bpp as usize));
                    }
                }
                for (address, accepted) in [(first - 1, true), (first, false), (end - 1, false), (end, true)] {
                    let byte = &mut memory.bytes.0[address as usize];
                    *byte ^= 0x5a;
                    assert_eq!(hardware.holds(&mut memory, &texture), accepted,
                        "requested boundary at {address:#x}, contiguous={contiguous}, uniform={uniform}");
                    memory.bytes.0[address as usize] ^= 0x5a;
                }
                hardware.surfaces[source].dirty = Some((16, 48));
                memory.reset_accesses();
                assert!(hardware.holds(&mut memory, &texture));
                assert_eq!(memory.slices, 0, "fully GPU-owned requested bytes need no host inspection");
                assert!(memory.reads.is_empty());
            }
        }
    }
}

// CodexAstraUlt: A texture may extend past its source surface into a CPU tail.
// A separate GPU producer inside that tail must be reconciled before sampling;
// a producer beginning exactly after the requested texture must not defeat it.
#[test]
fn dirty_texture_tail_alias_rejects_copy_but_outside_alias_does_not() {
    const SOURCE: u32 = 0x4000;
    const ROW: u32 = 32 * 4;
    let mut memory = TransferMemory::original();
    let mut hardware = Hardware::new().expect("Vulkan renderer for source-tail ownership boundary");
    hardware.begin().unwrap();
    let source = hardware.surface(&mut memory, SOURCE, (32, 64), Kind::Color(ColorFormat::Rgba8), true).unwrap();
    hardware.surfaces[source].drew((48, 56));
    let texture = DrawnTexture { addr: SOURCE + 48 * ROW, width: 32, height: 32, format: ColorFormat::Rgba8 };
    assert!(hardware.holds(&mut memory, &texture));
    let outside = hardware.surface(&mut memory, SOURCE + 80 * ROW, (32, 8), Kind::Color(ColorFormat::Rgba8), true).unwrap();
    hardware.surfaces[outside].changed();
    assert!(hardware.holds(&mut memory, &texture));
    let tail = hardware.surface(&mut memory, SOURCE + 64 * ROW, (32, 16), Kind::Color(ColorFormat::Rgba8), true).unwrap();
    hardware.surfaces[tail].changed();
    assert!(!hardware.holds(&mut memory, &texture), "newer GPU bytes beyond source end belong to the requested texture");
}

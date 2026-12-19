// CodexAstraUlt: These authored failure-path fixtures replace only this test's
// ash dispatch table. Live Vulkan work retains the real device; synthetic
// allocation handles never reach the driver, and the original table is restored
// before assertions or Hardware destruction. No application failpoint is added.
mod lifetime_failure_tests {
    use super::*;
    use std::cell::RefCell;
    use vk::Handle;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum Failure {
        Shader,
        DescriptorLayout,
        PipelineLayout,
        ComputePipeline,
        Allocate,
        Bind,
    }

    struct AllocationEvents {
        failure: Failure,
        made: Vec<&'static str>,
        destroyed: Vec<&'static str>,
    }

    thread_local! {
        static ALLOCATION_EVENTS: RefCell<AllocationEvents> = const { RefCell::new(AllocationEvents {
            failure: Failure::Shader, made: Vec::new(), destroyed: Vec::new(),
        }) };
    }

    fn arm(failure: Failure) {
        ALLOCATION_EVENTS.with(|events| *events.borrow_mut() = AllocationEvents {
            failure, made: Vec::new(), destroyed: Vec::new(),
        });
    }

    fn fails(at: Failure) -> bool {
        ALLOCATION_EVENTS.with(|events| events.borrow().failure == at)
    }

    fn made(kind: &'static str) {
        ALLOCATION_EVENTS.with(|events| events.borrow_mut().made.push(kind));
    }

    fn destroyed(kind: &'static str) {
        ALLOCATION_EVENTS.with(|events| events.borrow_mut().destroyed.push(kind));
    }

    fn core_override(original: &ash::Device, core: ash::DeviceFnV1_0) -> ash::Device {
        ash::Device::from_parts_1_3(original.handle(), core,
            original.fp_v1_1().clone(), original.fp_v1_2().clone(), original.fp_v1_3().clone())
    }

    // CodexAstraUlt: Returned synthetic handles model Vulkan's ownership
    // contract, including a non-null partial pipeline on an error result.
    unsafe extern "system" fn shader(
        _: vk::Device, _: *const vk::ShaderModuleCreateInfo<'_>,
        _: *const vk::AllocationCallbacks<'_>, out: *mut vk::ShaderModule,
    ) -> vk::Result {
        if fails(Failure::Shader) {
            return vk::Result::ERROR_OUT_OF_HOST_MEMORY;
        }
        made("shader");
        unsafe { *out = vk::ShaderModule::from_raw(1) };
        vk::Result::SUCCESS
    }

    unsafe extern "system" fn descriptor_layout(
        _: vk::Device, _: *const vk::DescriptorSetLayoutCreateInfo<'_>,
        _: *const vk::AllocationCallbacks<'_>, out: *mut vk::DescriptorSetLayout,
    ) -> vk::Result {
        if fails(Failure::DescriptorLayout) {
            return vk::Result::ERROR_OUT_OF_HOST_MEMORY;
        }
        made("descriptor");
        unsafe { *out = vk::DescriptorSetLayout::from_raw(2) };
        vk::Result::SUCCESS
    }

    unsafe extern "system" fn pipeline_layout(
        _: vk::Device, _: *const vk::PipelineLayoutCreateInfo<'_>,
        _: *const vk::AllocationCallbacks<'_>, out: *mut vk::PipelineLayout,
    ) -> vk::Result {
        if fails(Failure::PipelineLayout) {
            return vk::Result::ERROR_OUT_OF_HOST_MEMORY;
        }
        made("layout");
        unsafe { *out = vk::PipelineLayout::from_raw(3) };
        vk::Result::SUCCESS
    }

    unsafe extern "system" fn compute_pipeline(
        _: vk::Device, _: vk::PipelineCache, count: u32,
        _: *const vk::ComputePipelineCreateInfo<'_>, _: *const vk::AllocationCallbacks<'_>,
        out: *mut vk::Pipeline,
    ) -> vk::Result {
        for index in 0..count {
            made("pipeline");
            unsafe { *out.add(index as usize) = vk::Pipeline::from_raw(4 + u64::from(index)) };
        }
        vk::Result::ERROR_OUT_OF_HOST_MEMORY
    }

    unsafe extern "system" fn destroy_shader(_: vk::Device, _: vk::ShaderModule, _: *const vk::AllocationCallbacks<'_>) {
        destroyed("shader");
    }

    unsafe extern "system" fn destroy_descriptor(_: vk::Device, _: vk::DescriptorSetLayout, _: *const vk::AllocationCallbacks<'_>) {
        destroyed("descriptor");
    }

    unsafe extern "system" fn destroy_layout(_: vk::Device, _: vk::PipelineLayout, _: *const vk::AllocationCallbacks<'_>) {
        destroyed("layout");
    }

    unsafe extern "system" fn destroy_pipeline(_: vk::Device, _: vk::Pipeline, _: *const vk::AllocationCallbacks<'_>) {
        destroyed("pipeline");
    }

    // CodexAstraUlt: A failed first copy must remain unavailable on a repeated
    // lookup; after recovery, real Vulkan copy/readback must reproduce the
    // original authored texels, without replacing its still-owned image.
    #[test]
    fn failed_surface_copy_is_not_reused_and_recovers_exact_pixels() {
        let mut memory = TransferMemory::original();
        let expected = memory.0[0x1000..0x1400].to_vec();
        let mut hardware = transfer_hardware(&mut memory, 1);
        let bound = BoundTexture { texels: vec![[13, 29, 47, 255]; 256].into(), drawn: None,
            linear: false, wrap_s: Wrap::ClampToEdge, wrap_t: Wrap::ClampToEdge,
            width: 16, height: 16, border: [0.0; 4], replacement: None,
            // FableOne: upstream v0.2.33 gave bound textures mip levels.
            levels: 1, lod: crate::raster::Lod::default() };
        let drawn = DrawnTexture { addr: 0x1000, width: 16, height: 16, format: ColorFormat::Rgba8 };
        let original = hardware.device.clone();
        let mut core = original.fp_v1_0().clone();
        core.create_shader_module = shader;
        arm(Failure::Shader);
        hardware.device = core_override(&original, core);
        let first = hardware.copy_texture(&drawn, &bound, false);
        let retained = hardware.copies.get(&drawn).map(|copy| copy.image.view);
        let repeated = hardware.copy_texture(&drawn, &bound, false);
        hardware.device = original;
        assert!(first.is_err(), "injected first pipeline creation must fail");
        assert!(repeated.is_err(), "an unfilled cached image must not count as a completed copy");
        let recovered = hardware.copy_texture(&drawn, &bound, false).unwrap();
        assert_eq!(Some(recovered), retained, "pending image ownership survives failure");
        assert!(hardware.transfer.is_some(), "recovery must actually create the transfer pipeline");
        assert_eq!(hardware.copy_texture(&drawn, &bound, false).unwrap(), recovered);

        let output = hardware.surface(&mut memory, 0x4000, (16, 16), Kind::Color(ColorFormat::Rgba8), true).unwrap();
        let target = hardware.surfaces[output].image.view;
        hardware.dispatch_transfer((recovered, target), [16, 16, 16, 16, 1, 1, 1, 0, 0, 0, 16, 0], (16, 16)).unwrap();
        hardware.surfaces[output].changed();
        hardware.flush(&mut memory).unwrap();
        assert_eq!(memory.0[0x4000..0x4400], expected);
    }

    // CodexAstraUlt: Fail each later compute construction stage and require
    // every earlier object, plus Vulkan's returned partial pipeline, to be
    // released exactly once before a later retry can allocate more objects.
    #[test]
    fn failed_compute_construction_releases_all_created_handles() {
        let mut hardware = Hardware::new().expect("Vulkan device for compute ownership qualification");
        for failure in [Failure::DescriptorLayout, Failure::PipelineLayout, Failure::ComputePipeline] {
            arm(failure);
            let original = hardware.device.clone();
            let mut core = original.fp_v1_0().clone();
            core.create_shader_module = shader;
            core.create_descriptor_set_layout = descriptor_layout;
            core.create_pipeline_layout = pipeline_layout;
            core.create_compute_pipelines = compute_pipeline;
            core.destroy_shader_module = destroy_shader;
            core.destroy_descriptor_set_layout = destroy_descriptor;
            core.destroy_pipeline_layout = destroy_layout;
            core.destroy_pipeline = destroy_pipeline;
            hardware.device = core_override(&original, core);
            let result = hardware.compute(TRANSFER_SPIRV, &[vk::DescriptorType::STORAGE_IMAGE; 2], 44);
            hardware.device = original;
            assert!(result.is_err());
            ALLOCATION_EVENTS.with(|events| {
                let events = events.borrow();
                assert!(!events.made.is_empty());
                let mut expected = events.made.clone();
                expected.reverse();
                assert_eq!(events.destroyed, expected, "release children before their parents");
            });
        }
    }

    // CodexAstraUlt: These buffer failures occur after the old batch has been
    // safely retired, and model allocation/binding errors without exhausting
    // host memory or submitting synthetic resources to the GPU.
    unsafe extern "system" fn buffer(
        _: vk::Device, _: *const vk::BufferCreateInfo<'_>,
        _: *const vk::AllocationCallbacks<'_>, out: *mut vk::Buffer,
    ) -> vk::Result {
        made("buffer");
        unsafe { *out = vk::Buffer::from_raw(5) };
        vk::Result::SUCCESS
    }

    unsafe extern "system" fn buffer_requirements(_: vk::Device, _: vk::Buffer, out: *mut vk::MemoryRequirements) {
        unsafe { *out = vk::MemoryRequirements { size: 4096, alignment: 16, memory_type_bits: u32::MAX } };
    }

    unsafe extern "system" fn allocate(
        _: vk::Device, _: *const vk::MemoryAllocateInfo<'_>,
        _: *const vk::AllocationCallbacks<'_>, out: *mut vk::DeviceMemory,
    ) -> vk::Result {
        if fails(Failure::Allocate) {
            return vk::Result::ERROR_OUT_OF_DEVICE_MEMORY;
        }
        made("memory");
        unsafe { *out = vk::DeviceMemory::from_raw(6) };
        vk::Result::SUCCESS
    }

    unsafe extern "system" fn bind(_: vk::Device, _: vk::Buffer, _: vk::DeviceMemory, _: vk::DeviceSize) -> vk::Result {
        vk::Result::ERROR_OUT_OF_DEVICE_MEMORY
    }

    unsafe extern "system" fn destroy_buffer(_: vk::Device, _: vk::Buffer, _: *const vk::AllocationCallbacks<'_>) {
        destroyed("buffer");
    }

    unsafe extern "system" fn free_memory(_: vk::Device, _: vk::DeviceMemory, _: *const vk::AllocationCallbacks<'_>) {
        destroyed("memory");
    }

    #[test]
    fn failed_depth_buffer_construction_releases_buffer_and_memory() {
        let mut hardware = Hardware::new().expect("Vulkan device for depth-buffer ownership qualification");
        for failure in [Failure::Allocate, Failure::Bind] {
            arm(failure);
            let original = hardware.device.clone();
            let mut core = original.fp_v1_0().clone();
            core.create_buffer = buffer;
            core.get_buffer_memory_requirements = buffer_requirements;
            core.allocate_memory = allocate;
            core.bind_buffer_memory = bind;
            core.destroy_buffer = destroy_buffer;
            core.free_memory = free_memory;
            hardware.device = core_override(&original, core);
            let result = hardware.samples(1280);
            hardware.device = original;
            assert!(result.is_err());
            assert!(hardware.samples.is_none());
            ALLOCATION_EVENTS.with(|events| {
                let events = events.borrow();
                let expected: &[&str] = match failure {
                    Failure::Allocate => &["buffer"],
                    _ => &["buffer", "memory"],
                };
                assert_eq!(events.made, expected);
                assert_eq!(events.destroyed, expected, "destroy buffer before freeing its bound memory");
            });
        }
    }

    // CodexAstraUlt: A failed wait or reset keeps the actual submitted batch
    // owned and ineligible for cache destruction. Restoring the real callback
    // then proves the same submission can retire without an unsignaled-fence
    // retry caused by resetting the fence before a later fallible operation.
    unsafe extern "system" fn wait_failure(
        _: vk::Device, _: u32, _: *const vk::Fence, _: vk::Bool32, _: u64,
    ) -> vk::Result {
        vk::Result::ERROR_OUT_OF_HOST_MEMORY
    }

    unsafe extern "system" fn command_reset_failure(
        _: vk::CommandBuffer, _: vk::CommandBufferResetFlags,
    ) -> vk::Result {
        vk::Result::ERROR_OUT_OF_HOST_MEMORY
    }

    unsafe extern "system" fn fence_reset_failure(
        _: vk::Device, _: u32, _: *const vk::Fence,
    ) -> vk::Result {
        vk::Result::ERROR_OUT_OF_HOST_MEMORY
    }

    #[test]
    fn failed_retirement_keeps_submission_owned_until_successful_retry() {
        for failure in 0..3 {
            let mut memory = TransferMemory::original();
            let mut hardware = transfer_hardware(&mut memory, 1);
            hardware.submit().unwrap();
            let owned = hardware.in_flight.front().map(|frame|
                (frame.pending, frame.commands, frame.fence, frame.ring.buffer));
            let before = hardware.completed_before();
            let free = hardware.free.len();
            let original = hardware.device.clone();
            let mut core = original.fp_v1_0().clone();
            match failure {
                0 => core.wait_for_fences = wait_failure,
                1 => core.reset_command_buffer = command_reset_failure,
                _ => core.reset_fences = fence_reset_failure,
            }
            hardware.device = core_override(&original, core);
            let result = hardware.retire_oldest();
            hardware.device = original;
            assert!(result.is_err());
            assert_eq!(hardware.in_flight.front().map(|frame|
                (frame.pending, frame.commands, frame.fence, frame.ring.buffer)), owned);
            assert_eq!(hardware.completed_before(), before);
            assert_eq!(hardware.free.len(), free);
            // The injected reset errors did not change the driver state;
            // the preceding successful wait must still have a signaled fence.
            if failure != 0 {
                let fence = hardware.in_flight.front().unwrap().fence;
                assert!(unsafe { hardware.device.get_fence_status(fence) }.unwrap());
            }
            hardware.retire_oldest().unwrap();
            assert!(hardware.in_flight.is_empty());
            assert_eq!(hardware.free.len(), free + 1);
        }
    }
}

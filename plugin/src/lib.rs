use std::process::exit;
use qemu_plugin::{
    HasCallbacks, PluginId, Register, Result as QemuResult, TranslationBlock, register,
    CallbackFlags, qemu_plugin_get_registers, VCPUIndex, RegisterDescriptor
};
use std::sync::OnceLock;
use shared::{SharedMemory, SHMEM_PATH, MAX_REGS};
use memmap2::MmapMut;
use std::fs::OpenOptions;

static mut SHMEM: Option<*mut SharedMemory> = None;
static mut SEQUENCE: u64 = 0;
static mut INITIALIZED: bool = false;
// Cached register descriptors (architecture dependent). Unsafe lifetime extension.
static REGISTERS: OnceLock<Vec<RegisterDescriptor<'static>>> = OnceLock::new();

struct QemuPlugin;
impl Register for QemuPlugin {}

impl HasCallbacks for QemuPlugin {
    fn on_vcpu_init(&mut self, _id: PluginId, vcpu_id: VCPUIndex) -> QemuResult<()> {
        unsafe {
            if INITIALIZED {
                return Ok(());
            }
            
            println!("QEMU Plugin: VCPU {} initializing...", vcpu_id);
            
            let file = OpenOptions::new()
                .read(true)
                .write(true)
                .open(SHMEM_PATH)
                .expect("Failed to open shared memory file");
            
            let mmap = MmapMut::map_mut(&file).expect("Failed to map shared memory");
            let shmem_ptr = mmap.as_ptr() as *mut SharedMemory;
            SHMEM = Some(shmem_ptr);
            std::mem::forget(mmap);
            
            // Enumerate registers once VCPU initialized (may be empty in user-mode)
            if let Ok(raw_regs) = qemu_plugin_get_registers() {
                // Use descriptors directly (QEMU provides stable descriptors for process lifetime)
                let regs_static = raw_regs;
                // Populate names BEFORE moving vector into OnceLock
                if let Some(shmem_ptr) = SHMEM {
                    let sh = &mut *shmem_ptr;
                    let mut count: u16 = 0;
                    for (i, desc) in regs_static.iter().enumerate() {
                        if i >= MAX_REGS { break; }
                        let bytes = desc.name.as_bytes();
                        let slot = &mut sh.reg_names[i];
                        let len = bytes.len().min(16);
                        slot[..len].copy_from_slice(&bytes[..len]);
                        if len < 16 { slot[len..].fill(0); }
                        count += 1;
                    }
                    sh.reg_count = count;
                }
                let _ = REGISTERS.set(regs_static);
            }

            INITIALIZED = true;
            println!("QEMU Plugin: Shared memory initialized at {:?}", shmem_ptr);
            match REGISTERS.get() {
                Some(regs) => println!("QEMU Plugin: {} registers enumerated", regs.len()),
                None => println!("QEMU Plugin: No registers available (likely user-mode or API limit)"),
            }
        }
        
        Ok(())
    }

    fn on_translation_block_translate(&mut self, _id: PluginId, tb: TranslationBlock) -> QemuResult<()> {
        unsafe {
            if let Some(shmem_ptr) = SHMEM {
                let shmem = &mut *shmem_ptr;
                
                // Save TB info for execution callback (will be written when registers are captured)
                let tb_start_pc = tb.vaddr();
                let tb_insn_count = tb.instructions().count();
                let tb_seq = SEQUENCE;
                SEQUENCE += 1;
                // Execution callback: capture registers after TB executes, then mark state idle (0).
                tb.register_execute_callback_flags(move |_vcpu| {
                    if let Some(reg_list) = REGISTERS.get() {
                        if let Some(shmem_ptr_inner) = SHMEM {
                            let sh = &mut *shmem_ptr_inner;
                            // Begin snapshot (make version odd)
                            sh.begin_snapshot();
                            // Write TB info to match register snapshot timing (before TB execution)
                            sh.pc = tb_start_pc;
                            sh.instruction_count = tb_insn_count;
                            sh.sequence = tb_seq;
                            // Dynamic full register value capture with contiguous packing
                            let total = sh.reg_count as usize;
                            let mut current_offset: u16 = 0;
                            for i in 0..total.min(reg_list.len()).min(MAX_REGS) {
                                if let Ok(bytes) = reg_list[i].read() {
                                    let size = bytes.len();
                                    // Check if we have enough space in buffer
                                    if (current_offset as usize + size) > sh.reg_values.len() {
                                        // Buffer overflow, truncate this register
                                        let remaining = sh.reg_values.len() - current_offset as usize;
                                        sh.reg_values[current_offset as usize..].copy_from_slice(&bytes[..remaining]);
                                        sh.reg_offsets[i] = current_offset;
                                        sh.reg_sizes[i] = remaining as u8;
                                        break; // No more space
                                    }
                                    // Copy register value to buffer
                                    sh.reg_values[current_offset as usize..current_offset as usize + size]
                                        .copy_from_slice(&bytes);
                                    sh.reg_offsets[i] = current_offset;
                                    sh.reg_sizes[i] = size as u8;
                                    current_offset += size as u16;
                                }
                            }
                            // Finish snapshot (version even = stable)
                            sh.end_snapshot();
                            // Reset state to 0 (idle) so next TB translation will publish state=1; regs now reflect just executed TB.
                            sh.reset();
                        }
                    }
                }, CallbackFlags::QEMU_PLUGIN_CB_R_REGS);

                shmem.publish_tb();
                
                // Wait for command
                shmem.wait_command();
                
                // Handle command
                if shmem.command == shared::Command::Exit {
                    exit(0);
                }
                
                // Runner no longer waits for register snapshot here; execution callback resets state.
            }
        }

        Ok(())
    }
}

register!(QemuPlugin);

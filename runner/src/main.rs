use std::{fs, process::{Command, Stdio}, sync::OnceLock, collections::HashMap};
use shared::{SharedMemory, SHMEM_PATH, SHMEM_SIZE, build_reg_enum_map, CpuRegister, X86Register};
use memmap2::MmapMut;
use std::fs::OpenOptions;

// Cached register metadata (initialized once from shared memory after plugin enumerates)
// All fields are immutable after architecture initialization
struct RegisterMetadata {
    count: u16,
    names: Vec<String>,
    enum_map: HashMap<CpuRegister, usize>,  // O(1) enum -> index lookup (integer hashing)
}

static REG_METADATA: OnceLock<RegisterMetadata> = OnceLock::new();

fn main() {
    let _ = fs::remove_file(SHMEM_PATH);
    
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(SHMEM_PATH)
        .expect("Failed to create shared memory file");
    
    file.set_len(SHMEM_SIZE as u64).expect("Failed to set file size");
    
    let mut mmap = unsafe { MmapMut::map_mut(&file).expect("Failed to map shared memory") };
    let shmem_ptr = mmap.as_mut_ptr() as *mut SharedMemory;
    
    unsafe {
        std::ptr::write(shmem_ptr, SharedMemory::new());
    }
    
    println!("Runner: Shared memory created at {:?}", shmem_ptr);
    
    println!("Runner: Starting QEMU process...");
    let mut qemu = Command::new("qemu-system-riscv32")
        .arg("--plugin")
        .arg("./target/release/libplugin.so")
        .arg("-machine")
        .arg("virt")
        .arg("-cpu")
        .arg("rv32,v=true,vlen=128")
        .arg("-m")
        .arg("128M")
        .arg("-nographic")
        .arg("-serial")
        .arg("mon:stdio")
        .arg("-bios")
        .arg("none")
        .arg("-kernel")
        .arg("../am-rs/target/disasm/qemu/riscv32im/vector/image.elf")
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("Failed to start QEMU");
    
    println!("Runner: QEMU started (PID: {}), starting execution control...", qemu.id());

    let shmem = unsafe { &mut *shmem_ptr };
    
    let mut block_count = 0;
    loop {
        shmem.wait_tb();
        
        // Coherent read using version stamp (pc, instruction_count, sequence)
        let (pc, icount, seq) = shmem.read_coherent();
        println!("\n=== Translation Block #{} ===", seq);
        println!("PC: 0x{:016x}", pc);
        println!("Instructions: {}", icount);

        // Dynamic registers snapshot (optimized: lazy cache after first valid execution)
        if shmem.reg_count > 0 {
            // Check if metadata already cached or if we have valid data to cache
            let dyn_sizes_preview = &shmem.reg_sizes;
            let has_valid_data = dyn_sizes_preview.iter().take(shmem.reg_count as usize).any(|&s| s > 0);
            
            if has_valid_data {
                let metadata = REG_METADATA.get_or_init(|| {
                    // Cache on first successful execution (when sizes become non-zero)
                    let (dyn_count, dyn_names, _, _) = shmem.copy_dynamic_regs();
                    let mut names = Vec::with_capacity(dyn_count as usize);
                    for i in 0..dyn_count as usize {
                        let raw = &dyn_names[i];
                        let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
                        let name = std::str::from_utf8(&raw[..end]).unwrap_or("<utf8>").to_string();
                        names.push(name);
                    }
                    let enum_map = build_reg_enum_map(&dyn_names, dyn_count);
                    RegisterMetadata { 
                        count: dyn_count, 
                        names,
                        enum_map,
                    }
                });

                // Demonstrate efficient access methods
                println!("Dynamic Registers ({} total, truncated view):", metadata.count);
                let show = metadata.count.min(128) as usize;
                
                // Method 1: Direct index access (zero-copy, inline optimized)
                for i in 0..show {
                    let name = &metadata.names[i];
                    if let Some(bytes) = shmem.get_reg_by_index(i) {
                        let size = bytes.len();
                        if size >= 8 {
                            let mut arr = [0u8;8];
                            arr.copy_from_slice(&bytes[..8]);
                            let val = u64::from_le_bytes(arr);
                            println!("  {name:<16} size={size:<2} val=0x{val:016x}");
                        } else {
                            let mut arr = [0u8;4];
                            arr.copy_from_slice(&bytes[..4]);
                            let hex = u32::from_le_bytes(arr);
                            println!("  {name:<16} size={size:<2} bytes={hex:08x}");
                        }
                    }
                }
                if metadata.count as usize > show {
                    println!("  ... ({} more registers omitted)", metadata.count as usize - show);
                }
                
                // Method 2: Enum-based access (O(1) integer HashMap, type-safe) - example
                if let Some(rax_bytes) = shmem.get_reg_by_enum(CpuRegister::X86(X86Register::Rax), &metadata.enum_map) {
                    let mut arr = [0u8;8];
                    arr.copy_from_slice(&rax_bytes[..8]);
                    let rax = u64::from_le_bytes(arr);
                    println!("Example lookup by enum - X86Register::Rax: 0x{rax:016x}");
                }
            }
        } else {
            println!("Dynamic Registers: none enumerated");
        }
        
        block_count += 1;
        println!("Total blocks translated: {}", block_count);
        
        if block_count >= 10 {
            println!("Sending: Exit (terminate QEMU)");
            shmem.send_command(shared::Command::Exit);
            println!("Runner: Waiting for QEMU to exit...");
            let status = qemu.wait().expect("Failed to wait for QEMU");
            println!("Runner: QEMU exited with status: {}", status);
            break;
        } else {
            println!("Sending: Step (execute one block)");
            shmem.send_command(shared::Command::Step);
            // Do not wait for registers; they will be captured and available with the next TB metadata.
        }
        if let Ok(Some(status)) = qemu.try_wait() {
            println!("QEMU exited with status: {}", status);
            break;
        }
    }
    
    drop(mmap);
    drop(file);
    let _ = fs::remove_file(SHMEM_PATH);
    println!("Runner: Shared memory cleaned up");
}

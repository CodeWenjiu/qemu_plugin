use std::{fs, process::{Command, Stdio}};
use shared::{SharedMemory, SHMEM_PATH, SHMEM_SIZE};
use memmap2::MmapMut;
use std::fs::OpenOptions;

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
    let mut qemu = Command::new("qemu-x86_64")
        .arg("--plugin")
        .arg("./target/release/libplugin.so")
        .arg("/bin/ls")
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit())
        .spawn()
        .expect("Failed to start QEMU");
    
    println!("Runner: QEMU started (PID: {}), starting execution control...", qemu.id());

    let shmem = unsafe { &mut *shmem_ptr };
    
    let mut block_count = 0;
    loop {
        shmem.wait_tb();
        
        // Coherent read using version stamp (pc, regs, instruction_count, sequence)
        let (pc, regs, icount, seq) = shmem.read_coherent();
        println!("\n=== Translation Block #{} ===", seq);
        println!("PC: 0x{:016x}", pc);
        println!("Instructions: {}", icount);
        let reg_names = ["RIP","RAX","RBX","RCX","RDX","RSI","RDI","RSP","RBP"]; 
        print!("Registers (prev TB):");
        for (i,name) in reg_names.iter().enumerate() {
            if i < regs.len() { print!(" {name}=0x{:016x}", regs[i]); }
        }
        println!();

        // Dynamic registers snapshot (names + truncated values)
        let (dyn_count, dyn_names, dyn_sizes, dyn_values) = shmem.copy_dynamic_regs();
        if dyn_count > 0 {
            println!("Dynamic Registers ({} total, truncated view):", dyn_count);
            let show = dyn_count.min(16) as usize; // limit output
            for i in 0..show {
                // Convert name (null padded) to &str
                let raw = &dyn_names[i];
                let end = raw.iter().position(|&b| b == 0).unwrap_or(raw.len());
                let name = std::str::from_utf8(&raw[..end]).unwrap_or("<utf8>");
                let size = dyn_sizes[i] as usize;
                // Show up to first 8 bytes as little-endian u64 if size >= 8, else hex bytes
                let bytes = &dyn_values[i];
                if size >= 8 {
                    let mut arr = [0u8;8];
                    arr.copy_from_slice(&bytes[..8]);
                    let val = u64::from_le_bytes(arr);
                    println!("  {name:<16} size={size:<2} val=0x{val:016x}");
                } else {
                    let shown = &bytes[..size];
                    let hex: String = shown.iter().map(|b| format!("{b:02x}")).collect();
                    println!("  {name:<16} size={size:<2} bytes={hex}");
                }
            }
            if dyn_count as usize > show {
                println!("  ... ({} more registers omitted)", dyn_count as usize - show);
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

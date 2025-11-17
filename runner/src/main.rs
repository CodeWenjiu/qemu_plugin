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
        shmem.tb_info.wait_for_write();
        
        let (instruction_count, pc, sequence) = shmem.tb_info.read();
        
        println!("\n=== Translation Block #{} ===", sequence);
        println!("PC: 0x{:016x}", pc);
        println!("Instructions: {}", instruction_count);
        
        block_count += 1;
        println!("Total blocks translated: {}", block_count);
        
        if block_count >= 10 {
            println!("Sending: Exit (terminate QEMU)");
            shmem.command.send_exit();
            
            println!("Runner: Waiting for QEMU to exit...");
            let status = qemu.wait().expect("Failed to wait for QEMU");
            println!("Runner: QEMU exited with status: {}", status);
            break;
        } else {
            println!("Sending: Step (execute one block)");
            shmem.command.send_step();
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

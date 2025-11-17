use ipc_channel::ipc::{IpcSender, IpcReceiver};
use std::{fs, time::Duration, thread, process::{Command, Stdio}};
use serde::{Deserialize, Serialize};
use shared::{SharedMemory, SHMEM_PATH, SHMEM_SIZE};
use memmap2::MmapMut;
use std::fs::OpenOptions;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum RunnerCommand {
    Step,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationBlockInfo {
    pub instruction_count: usize,
    pub pc: u64,
    pub sequence: u64,
}

const TOKEN_FILE: &str = "/tmp/qemu_ipc_token";

fn main() {
    let _ = fs::remove_file(TOKEN_FILE);
    let _ = fs::remove_file(SHMEM_PATH);
    
    // 创建共享内存文件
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
    
    println!("Runner: QEMU started (PID: {}), waiting for IPC token file {}", qemu.id(), TOKEN_FILE);
    
    let token = loop {
        match fs::read_to_string(TOKEN_FILE) {
            Ok(t) => break t.trim().to_string(),
            Err(_) => {
                if let Ok(Some(status)) = qemu.try_wait() {
                    eprintln!("Runner: QEMU exited early with status: {}", status);
                    std::process::exit(1);
                }
                thread::sleep(Duration::from_millis(50));
            }
        }
    };
    
    println!("Runner: Got IPC token, creating channels...");
    
    let (cmd_sender, cmd_receiver): (IpcSender<RunnerCommand>, IpcReceiver<RunnerCommand>) = 
        ipc_channel::ipc::channel().expect("Failed to create command channel");
    
    let (tb_sender, tb_receiver): (IpcSender<TranslationBlockInfo>, IpcReceiver<TranslationBlockInfo>) = 
        ipc_channel::ipc::channel().expect("Failed to create TB info channel");
    
    println!("Runner: Connecting to plugin and sending channel endpoints...");
    let tx = IpcSender::<(IpcReceiver<RunnerCommand>, IpcSender<TranslationBlockInfo>)>::connect(token)
        .expect("Failed to connect to plugin");
    
    tx.send((cmd_receiver, tb_sender))
        .expect("Failed to send channel endpoints");
    
    drop(cmd_sender);
    drop(tb_receiver);
    drop(tx);
    
    println!("Runner: Connected to plugin, starting execution control...");
    println!("Runner: Waiting for first TB info from plugin...");

    let shmem = unsafe { &*shmem_ptr };
    
    let mut block_count = 0;
    loop {
        shmem.tb_info.wait_for_write();
        
        let (instruction_count, pc, sequence) = shmem.tb_info.read();
        
        println!("\n=== Translation Block #{} ===", sequence);
        println!("PC: 0x{:016x}", pc);
        println!("Instructions: {}", instruction_count);
        
        block_count += 1;
        println!("Total blocks translated: {}", block_count);
        
        println!("Sending: Step (execute one block)");
        shmem.command.send_step();
        
        if let Ok(Some(status)) = qemu.try_wait() {
            println!("QEMU exited with status: {}", status);
            break;
        }
    }
    
    drop(mmap);
    drop(file);
    let _ = fs::remove_file(SHMEM_PATH);
    
    println!("Runner: Released control, waiting for QEMU to exit...");
    let status = qemu.wait().expect("Failed to wait for QEMU");
    println!("Runner: QEMU exited with status: {}", status);
}

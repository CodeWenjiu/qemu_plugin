use shared_memory::{ShmemConf, ShmemError};
use std::thread;
use std::time::Duration;

// 共享内存配置（与plugin保持一致）
const SHMEM_NAME: &str = "qemu_control_shmem";
const SHMEM_SIZE: usize = 1024;

fn main() {
    println!("Runner: Starting QEMU control via shared memory...");
    
    let shmem = match ShmemConf::new().size(SHMEM_SIZE).flink(SHMEM_NAME).create() {
        Ok(m) => m,
        Err(ShmemError::LinkExists) => ShmemConf::new().flink(SHMEM_NAME).open().unwrap(),
        _ => unreachable!("WTF")
    };
    
    let mut block_count = 0;
    
    loop {
        // 检查当前控制状态
        let slice = unsafe { std::slice::from_raw_parts(shmem.as_ptr(), SHMEM_SIZE) };
        
        if slice[0] == 0 {
            // 发送执行信号
            let slice = unsafe { std::slice::from_raw_parts_mut(shmem.as_ptr(), SHMEM_SIZE) };
            slice[0] = 1u8;
            
            block_count += 1;
            println!("Runner: Sent execution signal for translation block #{}", block_count);
            
            // 等待plugin消费信号
            let mut wait_retries = 0;
            let max_wait_retries = 100; // 最多等待1秒
            
            loop {
                let slice = unsafe { std::slice::from_raw_parts(shmem.as_ptr(), SHMEM_SIZE) };
                if slice[0] == 0 {
                    break;
                }
                wait_retries += 1;
                if wait_retries >= max_wait_retries {
                    println!("Runner: Timeout waiting for plugin to consume signal");
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
            
            println!("Runner: Translation block #{} executed", block_count);
        }
        
        // 控制频率
        thread::sleep(Duration::from_millis(10)); // 更快的轮询频率
        
        // 可选：限制执行块数用于测试
        if block_count >= 10 {
            println!("Runner: Stopped after executing {} translation blocks", block_count);
            break;
        }
    }
    
    println!("Runner: Exiting gracefully");
}
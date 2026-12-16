#![no_std]
#![no_main]
#[path = "../health.rs"]
mod health;
core::arch::global_asm!(include_str!("probe.S"), options(att_syntax));
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}
#[no_mangle]
unsafe extern "C" fn validate_reply() -> u32 {
    extern "C" {
        static reply: [u8; health::HEALTH_LEN];
    }
    health::valid_health(&reply) as u32
}

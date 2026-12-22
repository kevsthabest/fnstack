#![no_std]
#![no_main]
core::arch::global_asm!(include_str!("timing.S"), options(att_syntax));
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! {
    loop {
        core::hint::spin_loop()
    }
}

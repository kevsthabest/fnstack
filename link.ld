ENTRY(_start)
SECTIONS {
 . = 0x100;
 .text : { *(.start) *(.text*) }
 .data : { *(.rodata*) *(.data*) *(.bss*) *(COMMON) BYTE(0) }
 . = ALIGN(16);
 resident_end = .;
 .init : { *(.init*) }
 . = ALIGN(16);
 init_end = .;
 top = resident_end + 1536;
 paras = top / 16;
 init_paras = (init_end + 256) / 16;
 ASSERT(top <= 0xA000, "resident target exceeded")
 /DISCARD/ : { *(.eh_frame*) *(.comment*) *(.note*) }
}

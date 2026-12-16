ENTRY(_start)
SECTIONS {
 . = 0x100;
 .text : { *(.start) *(.text*) }
 .data : { *(.rodata*) *(.data*) *(.bss*) *(COMMON) BYTE(0) }
 . = ALIGN(16);
 top = . + 4096;
 paras = top / 16;
 ASSERT(top <= 0x6000, "24 KiB target exceeded")
 /DISCARD/ : { *(.eh_frame*) *(.comment*) *(.note*) }
}

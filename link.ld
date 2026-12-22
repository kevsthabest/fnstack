ENTRY(_start)
SECTIONS {
 . = 0x100;
 .text : { *(.start) *(.text*) }
 .data : { *(.rodata*) *(.data*) *(.bss*) *(COMMON) BYTE(0) }
 . = ALIGN(16);
 top = . + 4096;
 paras = top / 16;
 ASSERT(top <= (DEFINED(UPPER) ? 0x6600 : 0x6000), "resident target exceeded")
 /DISCARD/ : { *(.eh_frame*) *(.comment*) *(.note*) }
}

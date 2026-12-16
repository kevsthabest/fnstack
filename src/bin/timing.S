# Bench-only TSR. A second invocation prints a coherent snapshot.
.section .start,"ax"
.code16
.global _start
_start:
 cld
 movw $0x352f,%ax
 int $0x21
 movw %bx,prev
 movw %es,prev+2
 movw $0xd800,%ax
 int $0x2f
 testb %al,%al
 jz install
 cmpw $0xd8ff,%ax
 jne fail
 cmpl $0x314d5446,%ebx
 jne fail
 cmpw $40,%cx
 jne fail
 # ES:DI points at the monitor's 10 dwords.
 pushw %es
 popw %ds
 movw %di,%si
 pushw %cs
 popw %es
 movw $stats,%di
 pushfw
 cli
 cld
 rep movsb
 popfw
 pushw %cs
 popw %ds
 movw $stats,%si
 movw $fields,%di
 movw $10,%cx
field:
 lodsl
 movw $8,%bp
nibble:
 roll $4,%eax
 movb %al,%dl
 andb $15,%dl
 addb $48,%dl
 cmpb $57,%dl
 jbe store
 addb $7,%dl
store:
 movb %dl,(%di)
 incw %di
 decw %bp
 jnz nibble
 incw %di
 loop field
 movw $report,%dx
 movb $9,%ah
 int $0x21
 movw $0x4c00,%ax
 int $0x21
fail:
 movw $error,%dx
 movb $9,%ah
 int $0x21
 movw $0x4c01,%ax
 int $0x21
install:
 movw $0xd700,%ax
 int $0x2f
 cmpw $0xd7ff,%ax
 jne fail
 cmpw $0x4e46,%bx
 jne fail
 cmpw $0x5453,%cx
 jne fail
 cmpw $0x100,%dx
 jne fail
 movw $0xd701,%ax
 int $0x2f
 testw %ax,%ax
 jnz fail
 andw $7,%bx
 cmpw $7,%bx
 jne fail
 movw $1,%cx
 movw $0xd702,%ax
 int $0x2f
 testw %ax,%ax
 jnz fail
 movw $request,%si
 movw %ds,14(%si)
 movw %ds,22(%si)
 movw $0xd710,%ax
 int $0x2f
 testw %ax,%ax
 jz retain
 movw $0xd703,%ax
 int $0x2f
 jmp fail
retain:
 # Do not call DOS character output with a live callback before TSR.
 movw $query,%dx
 movw $0x252f,%ax
 int $0x21
 movw $keep,%dx
 movw $0x3100,%ax
 int $0x21
query:
 cmpb $0xd8,%ah
 jne chain
 cmpb $0,%al
 jne unsupported
 movw $0xd8ff,%ax
 movl $0x314d5446,%ebx
 movw $40,%cx
 pushw %cs
 popw %es
 movw $stats,%di
 iretw
unsupported:
 movw $0xff01,%ax
 iretw
chain:
 ljmpw *%cs:prev

receive:
 pushfw
 pushal
 pushw %ds
 pushw %es
 pushw %cs
 popw %ds
 movw $request,%si
 movw $0xd713,%ax
 int $0x2f
 testw %ax,%ax
 jnz bad
 cmpw $8,18(%si)
 jne bad
 cmpw $8025,6(%si)
 jne bad
 cmpl $0x31544e46,buffer
 jne bad
 movw $0x40,%ax
 movw %ax,%es
 pushfw
 cli
 movl %es:0x6c,%edx
 popfw
 movl buffer+4,%eax
 cmpl $0,total
 jne more
 movl %eax,first
 movl %eax,highest
 movl %edx,start
 jmp record
more:
 movl %edx,%ecx
 subl last,%ecx
 jnc elapsed
 addl $0x1800b0,%ecx
elapsed:
 testl %ecx,%ecx
 jnz gap
 incl same_tick
gap:
 cmpl peak,%ecx
 jbe sequence
 movl %ecx,peak
sequence:
 cmpl highest,%eax
 ja newer
 incl late
 jmp record
newer:
 movl %eax,%ecx
 subl highest,%ecx
 decl %ecx
 addl %ecx,skipped
 movl %eax,highest
record:
 incl total
 movl %edx,last
 jmp done
bad:
 incl invalid
done:
 popw %es
 popw %ds
 popal
 popfw
 lretw
.balign 4
prev: .long 0
stats:
total: .long 0
first: .long 0
highest: .long 0
skipped: .long 0
late: .long 0
invalid: .long 0
start: .long 0
last: .long 0
peak: .long 0
same_tick: .long 0
request: .word 24,0,8025,0
.long 0
.word buffer,0,1472,0,receive,0
buffer: .space 1472
.set keep, ((. - _start + 256 + 15) / 16)
error: .ascii "FNTIME unavailable. Check FNSTACK, D8h and UDP slot.\r\n$"
report: .ascii "FNT1 "
fields: .ascii "00000000 00000000 00000000 00000000 00000000 00000000 00000000 00000000 00000000 00000000\r\n$"

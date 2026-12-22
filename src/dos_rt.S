# Minimal 16-bit DOS runtime for FNSTACK v2 transient .COM companion tools.
# Called by Rust compiled for i386-unknown-none-code16 (cdecl 32-bit stack args).
.section .start,"ax"
.code16
.global _start
_start:
 cld
 movzwl %sp,%esp
 andw $-16,%sp
 pushw %ds
 popw %es
 calll rust_main
 movb $0x4c,%ah
 int $0x21

.global rt_ds,rt_ticks,rt_cmdline,rt_write,rt_create,rt_open_ro,rt_read,rt_close,rt_int2f
rt_ds:
 xorl %eax,%eax
 movw %ds,%ax
 retl

rt_ticks:
 pushw %fs
 movw $0x40,%ax
 movw %ax,%fs
 movl %fs:0x6c,%eax
 popw %fs
 retl

# u32 rt_cmdline(u8 *dst) -> copies trimmed PSP 0x80 command tail (<=126 bytes).
rt_cmdline:
 pushl %ebx
 pushl %esi
 pushl %edi
 movl 16(%esp),%edi
 pushw %es
 pushw %ds
 popw %es
 movzbw 0x80,%cx
 cmpw $126,%cx
 jbe cmd_len_ok
 movw $126,%cx
cmd_len_ok:
 movw $0x81,%si
 # Trim leading spaces.
cmd_lead:
 testw %cx,%cx
 jz cmd_done
 cmpb $32,(%si)
 jne cmd_trim_tail
 incw %si
 decw %cx
 jmp cmd_lead
cmd_trim_tail:
 movw %si,%bx
 addw %cx,%bx
cmd_tail_loop:
 testw %cx,%cx
 jz cmd_done
 cmpb $32,-1(%bx)
 je cmd_drop
 cmpb $13,-1(%bx)
 je cmd_drop
 cmpb $9,-1(%bx)
 jne cmd_copy
cmd_drop:
 decw %bx
 decw %cx
 jmp cmd_tail_loop
cmd_copy:
 movzwl %cx,%eax
 cld
 rep movsb
 jmp cmd_exit
cmd_done:
 xorl %eax,%eax
cmd_exit:
 popw %es
 popl %edi
 popl %esi
 popl %ebx
 retl

# i32 rt_write(u32 handle, const u8 *buf, u32 len)
rt_write:
 pushl %ebx
 pushl %esi
 movw 12(%esp),%bx
 movw 16(%esp),%dx
 movw 20(%esp),%cx
 movb $0x40,%ah
 int $0x21
 jnc rw_ok
 movl $-1,%eax
 jmp rw_out
rw_ok:
 movzwl %ax,%eax
rw_out:
 popl %esi
 popl %ebx
 retl

# i32 rt_read(u32 handle, u8 *buf, u32 len)
rt_read:
 pushl %ebx
 pushl %esi
 movw 12(%esp),%bx
 movw 16(%esp),%dx
 movw 20(%esp),%cx
 movb $0x3f,%ah
 int $0x21
 jnc rr_ok
 movl $-1,%eax
 jmp rr_out
rr_ok:
 movzwl %ax,%eax
rr_out:
 popl %esi
 popl %ebx
 retl

# i32 rt_create(const u8 *asciiz_path)
rt_create:
 movw 4(%esp),%dx
 xorw %cx,%cx
 movb $0x3c,%ah
 int $0x21
 jnc rc_ok
 movl $-1,%eax
 retl
rc_ok:
 movzwl %ax,%eax
 retl

# i32 rt_open_ro(const u8 *asciiz_path)
rt_open_ro:
 movw 4(%esp),%dx
 movw $0x3d00,%ax
 int $0x21
 jnc ro_ok
 movl $-1,%eax
 retl
ro_ok:
 movzwl %ax,%eax
 retl

# void rt_close(u32 handle)
rt_close:
 pushl %ebx
 movw 8(%esp),%bx
 movb $0x3e,%ah
 int $0x21
 popl %ebx
 retl

# u32 rt_int2f(u32 ax, u32 bx, u32 cx, u32 si, u16 *out_bx, u16 *out_cx, u16 *out_dx, u16 *out_si)
rt_int2f:
 pushl %ebx
 pushl %esi
 pushl %edi
 pushl %ebp
 movw 20(%esp),%ax
 movw 24(%esp),%bx
 movw 28(%esp),%cx
 movw 32(%esp),%si
 int $0x2f
 pushw %si
 movl 38(%esp),%edi
 testl %edi,%edi
 jz no_obx
 movw %bx,(%edi)
no_obx:
 movl 42(%esp),%edi
 testl %edi,%edi
 jz no_ocx
 movw %cx,(%edi)
no_ocx:
 movl 46(%esp),%edi
 testl %edi,%edi
 jz no_odx
 movw %dx,(%edi)
no_odx:
 popw %si
 movl 48(%esp),%edi
 testl %edi,%edi
 jz no_osi
 movw %si,(%edi)
no_osi:
 movzwl %ax,%eax
 popl %ebp
 popl %edi
 popl %esi
 popl %ebx
 retl

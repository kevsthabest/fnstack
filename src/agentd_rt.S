# Minimal 16-bit DOS runtime for FNAGENTD.COM (transient server over FNSTACK v2).
# Called by Rust compiled for i386-unknown-none-code16 (cdecl 32-bit stack args).
.section .start,"ax"
.code16
.global _start
_start:
 cld
 movw %ds,%ax
 movw %ax,%es
 # Place stack 4 KiB above BSS (paragraph-aligned), then shrink MCB via INT 21h/4Ah.
 movw $resident_end,%ax
 addw $4096,%ax
 andw $-16,%ax
 movzwl %ax,%esp
 addw $15,%ax
 shrw $4,%ax
 movw %ax,%bx
 movb $0x4a,%ah
 int $0x21
 calll rust_main
 movb $0x4c,%ah
 int $0x21

.text
.global rt_ds,rt_ticks,rt_cmdline,rt_argv0,rt_getenv_comspec
.global rt_int2f,rt_int28,rt_key_ready,rt_key_read,rt_datetime,rt_diskfree
.global rt_get_drive,rt_set_drive,rt_getcwd,rt_chdir,rt_mkdir
.global rt_unlink,rt_rename,rt_create,rt_create_new,rt_open
.global rt_read,rt_write,rt_seek,rt_close,rt_dup,rt_dup2
.global rt_set_dta,rt_findfirst,rt_findnext,rt_exec,rt_warm_boot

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

rt_int28:
 int $0x28
 retl

rt_key_ready:
 movb $0x01,%ah
 int $0x16
 jz rk_no
 movl $1,%eax
 retl
rk_no:
 xorl %eax,%eax
 retl

rt_key_read:
 xorw %ax,%ax
 int $0x16
 movzwl %ax,%eax
 retl

# u32 rt_cmdline(u8 *dst) -> copies trimmed PSP 0x80 tail (<=126 bytes).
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
 jbe acmd_len_ok
 movw $126,%cx
acmd_len_ok:
 movw $0x81,%si
acmd_lead:
 testw %cx,%cx
 jz acmd_done
 cmpb $32,(%si)
 jne acmd_trim_tail
 incw %si
 decw %cx
 jmp acmd_lead
acmd_trim_tail:
 movw %si,%bx
 addw %cx,%bx
acmd_tail_loop:
 testw %cx,%cx
 jz acmd_done
 cmpb $32,-1(%bx)
 je acmd_drop
 cmpb $13,-1(%bx)
 je acmd_drop
 cmpb $9,-1(%bx)
 jne acmd_copy
acmd_drop:
 decw %bx
 decw %cx
 jmp acmd_tail_loop
acmd_copy:
 movzwl %cx,%eax
 cld
 rep movsb
 jmp acmd_exit
acmd_done:
 xorl %eax,%eax
acmd_exit:
 popw %es
 popl %edi
 popl %esi
 popl %ebx
 retl

# u32 rt_argv0(u8 *dst, u32 cap)
rt_argv0:
 pushl %esi
 pushl %edi
 pushw %fs
 movl 14(%esp),%edi
 movl 18(%esp),%ecx
 xorl %eax,%eax
 testl %ecx,%ecx
 jz a0_out
 decl %ecx
 movw 0x2c,%ax
 testw %ax,%ax
 jz a0_zero
 movw %ax,%fs
 xorw %si,%si
 movw $4096,%dx
a0_scan:
 testw %dx,%dx
 jz a0_zero
 decw %dx
 movb %fs:(%si),%al
 incw %si
 testb %al,%al
 jnz a0_scan
 cmpb $0,%fs:(%si)
 jne a0_scan
 incw %si
 movw %fs:(%si),%ax
 testw %ax,%ax
 jz a0_zero
 addw $2,%si
 xorl %edx,%edx
a0_copy:
 cmpw %cx,%dx
 jae a0_term
 movb %fs:(%si),%al
 incw %si
 testb %al,%al
 jz a0_term
 movb %al,(%edi)
 incw %di
 incw %dx
 jmp a0_copy
a0_term:
 movb $0,(%edi)
 movzwl %dx,%eax
 jmp a0_out
a0_zero:
 movb $0,(%edi)
 xorl %eax,%eax
a0_out:
 popw %fs
 popl %edi
 popl %esi
 retl

# u32 rt_getenv_comspec(u8 *dst, u32 cap)
rt_getenv_comspec:
 pushl %ebx
 pushl %esi
 pushl %edi
 pushw %fs
 movl 18(%esp),%edi
 movl 22(%esp),%ecx
 xorl %eax,%eax
 testl %ecx,%ecx
 jz gc_out
 decl %ecx
 movw 0x2c,%ax
 testw %ax,%ax
 jz gc_zero
 movw %ax,%fs
 xorw %si,%si
 movw $4096,%bx
gc_line:
 cmpw $0,%bx
 jle gc_zero
 cmpb $0,%fs:(%si)
 je gc_zero
 # Compare 8 bytes against "COMSPEC=" case-insensitively.
 movw $comspec_key,%dx
 pushw %si
 pushw %cx
 movw $8,%cx
gc_cmp:
 movb %fs:(%si),%al
 cmpb $'a',%al
 jb gc_nc
 cmpb $'z',%al
 ja gc_nc
 subb $32,%al
gc_nc:
 pushw %bx
 movw %dx,%bx
 cmpb (%bx),%al
 popw %bx
 jne gc_nomatch
 incw %si
 incw %dx
 decw %cx
 jnz gc_cmp
 popw %cx
 addw $2,%sp
 # Matched! Copy value up to NUL or cap.
 xorl %edx,%edx
gc_copy:
 cmpw %cx,%dx
 jae gc_term
 movb %fs:(%si),%al
 incw %si
 testb %al,%al
 jz gc_term
 movb %al,(%edi)
 incw %di
 incw %dx
 jmp gc_copy
gc_term:
 movb $0,(%edi)
 movzwl %dx,%eax
 jmp gc_out
gc_nomatch:
 popw %cx
 popw %si
gc_skip:
 testw %bx,%bx
 jz gc_zero
 decw %bx
 movb %fs:(%si),%al
 incw %si
 testb %al,%al
 jnz gc_skip
 jmp gc_line
gc_zero:
 movb $0,(%edi)
 xorl %eax,%eax
gc_out:
 popw %fs
 popl %edi
 popl %esi
 popl %ebx
 retl

comspec_key: .ascii "COMSPEC="

# void rt_datetime(u16 *year, u8 *month, u8 *day, u8 *hour, u8 *min, u8 *sec)
rt_datetime:
 pushl %ebx
 pushl %edi
 movb $0x2a,%ah
 int $0x21
 movl 12(%esp),%edi
 movw %cx,(%edi)
 movl 16(%esp),%edi
 movb %dh,(%edi)
 movl 20(%esp),%edi
 movb %dl,(%edi)
 movb $0x2c,%ah
 int $0x21
 movl 24(%esp),%edi
 movb %ch,(%edi)
 movl 28(%esp),%edi
 movb %cl,(%edi)
 movl 32(%esp),%edi
 movb %dh,(%edi)
 popl %edi
 popl %ebx
 retl

# u32 rt_diskfree(u32 drive, u16 *spc, u16 *avail, u16 *bps)
rt_diskfree:
 pushl %ebx
 pushl %edi
 movb 12(%esp),%dl
 movb $0x36,%ah
 int $0x21
 cmpw $0xffff,%ax
 je rdf_fail
 movl 16(%esp),%edi
 movw %ax,(%edi)
 movl 20(%esp),%edi
 movw %bx,(%edi)
 movl 24(%esp),%edi
 movw %cx,(%edi)
 movl $1,%eax
 jmp rdf_out
rdf_fail:
 xorl %eax,%eax
rdf_out:
 popl %edi
 popl %ebx
 retl

rt_get_drive:
 movb $0x19,%ah
 int $0x21
 movzbl %al,%eax
 incl %eax
 retl

rt_set_drive:
 movb 4(%esp),%dl
 decb %dl
 movb $0x0e,%ah
 int $0x21
 movzbl %al,%eax
 retl

# i32 rt_getcwd(u8 *buf) -> 0 ok, -1 err (writes path without drive prefix)
rt_getcwd:
 pushl %esi
 movl 8(%esp),%esi
 xorw %dx,%dx
 movb $0x47,%ah
 int $0x21
 jnc rgc_ok
 movl $-1,%eax
 jmp rgc_out
rgc_ok:
 xorl %eax,%eax
rgc_out:
 popl %esi
 retl

rt_chdir:
 movw 4(%esp),%dx
 movb $0x3b,%ah
 int $0x21
 jnc rcd_ok
 movzwl %ax,%eax
 negl %eax
 retl
rcd_ok:
 xorl %eax,%eax
 retl

rt_mkdir:
 movw 4(%esp),%dx
 movb $0x39,%ah
 int $0x21
 jnc rmd_ok
 movzwl %ax,%eax
 negl %eax
 retl
rmd_ok:
 xorl %eax,%eax
 retl

rt_unlink:
 movw 4(%esp),%dx
 movb $0x41,%ah
 int $0x21
 jnc rul_ok
 movzwl %ax,%eax
 negl %eax
 retl
rul_ok:
 xorl %eax,%eax
 retl

rt_rename:
 pushl %edi
 pushw %es
 pushw %ds
 popw %es
 movw 10(%esp),%dx
 movw 14(%esp),%di
 movb $0x56,%ah
 int $0x21
 jnc rrn_ok
 movzwl %ax,%eax
 negl %eax
 jmp rrn_out
rrn_ok:
 xorl %eax,%eax
rrn_out:
 popw %es
 popl %edi
 retl

rt_create:
 movw 4(%esp),%dx
 xorw %cx,%cx
 movb $0x3c,%ah
 int $0x21
 jnc rcr_ok
 movzwl %ax,%eax
 negl %eax
 retl
rcr_ok:
 movzwl %ax,%eax
 retl

rt_create_new:
 movw 4(%esp),%dx
 xorw %cx,%cx
 movb $0x5b,%ah
 int $0x21
 jnc rcn_ok
 movzwl %ax,%eax
 negl %eax
 retl
rcn_ok:
 movzwl %ax,%eax
 retl

# i32 rt_open(const u8 *path, u32 mode)
rt_open:
 movw 4(%esp),%dx
 movb 8(%esp),%al
 movb $0x3d,%ah
 int $0x21
 jnc rop_ok
 movzwl %ax,%eax
 negl %eax
 retl
rop_ok:
 movzwl %ax,%eax
 retl

# i32 rt_read(u32 fd, u8 *buf, u32 len)
rt_read:
 pushl %ebx
 movw 8(%esp),%bx
 movw 12(%esp),%dx
 movw 16(%esp),%cx
 movb $0x3f,%ah
 int $0x21
 jnc rrd_ok
 movl $-1,%eax
 jmp rrd_out
rrd_ok:
 movzwl %ax,%eax
rrd_out:
 popl %ebx
 retl

# i32 rt_write(u32 fd, const u8 *buf, u32 len)
rt_write:
 pushl %ebx
 movw 8(%esp),%bx
 movw 12(%esp),%dx
 movw 16(%esp),%cx
 movb $0x40,%ah
 int $0x21
 jnc rwr_ok
 movl $-1,%eax
 jmp rwr_out
rwr_ok:
 movzwl %ax,%eax
rwr_out:
 popl %ebx
 retl

# i32 rt_seek(u32 fd, i32 off, u32 origin)
rt_seek:
 pushl %ebx
 movw 8(%esp),%bx
 movw 12(%esp),%dx
 movw 14(%esp),%cx
 movb 16(%esp),%al
 movb $0x42,%ah
 int $0x21
 jnc rsk_ok
 movl $-1,%eax
 jmp rsk_out
rsk_ok:
 movzwl %dx,%edx
 shll $16,%edx
 movzwl %ax,%eax
 orl %edx,%eax
rsk_out:
 popl %ebx
 retl

rt_close:
 pushl %ebx
 movw 8(%esp),%bx
 movb $0x3e,%ah
 int $0x21
 jnc rcl_ok
 movl $-1,%eax
 jmp rcl_out
rcl_ok:
 xorl %eax,%eax
rcl_out:
 popl %ebx
 retl

rt_dup:
 pushl %ebx
 movw 8(%esp),%bx
 movb $0x45,%ah
 int $0x21
 jnc rdp_ok
 movl $-1,%eax
 jmp rdp_out
rdp_ok:
 movzwl %ax,%eax
rdp_out:
 popl %ebx
 retl

# i32 rt_dup2(u32 old_fd, u32 new_fd)
rt_dup2:
 pushl %ebx
 movw 8(%esp),%bx
 movw 12(%esp),%cx
 movb $0x46,%ah
 int $0x21
 jnc rd2_ok
 movl $-1,%eax
 jmp rd2_out
rd2_ok:
 xorl %eax,%eax
rd2_out:
 popl %ebx
 retl

rt_set_dta:
 movw 4(%esp),%dx
 movb $0x1a,%ah
 int $0x21
 retl

# i32 rt_findfirst(const u8 *pattern, u32 attr)
rt_findfirst:
 movw 4(%esp),%dx
 movw 8(%esp),%cx
 movb $0x4e,%ah
 int $0x21
 jnc rff_ok
 movzwl %ax,%eax
 negl %eax
 retl
rff_ok:
 xorl %eax,%eax
 retl

rt_findnext:
 movb $0x4f,%ah
 int $0x21
 jnc rfn_ok
 movzwl %ax,%eax
 negl %eax
 retl
rfn_ok:
 xorl %eax,%eax
 retl

# i32 rt_exec(const u8 *prog, const u8 *tail_pascal)
# Executes prog via INT 21h 4Bh/00h, saving SS:SP in CS-relative words.
rt_exec:
 pushl %ebx
 pushl %esi
 pushl %edi
 pushl %ebp
 pushw %ds
 pushw %es
 movw 24(%esp),%dx
 movw 28(%esp),%ax
 movw %ds,%cx
 movw %cx,%es
 movw $0,exec_pb
 movw %ax,exec_pb+2
 movw %cx,exec_pb+4
 movw $0x5c,exec_pb+6
 movw %cx,exec_pb+8
 movw $0x6c,exec_pb+10
 movw %cx,exec_pb+12
 movw %ss,%cs:exec_ss
 movw %sp,%cs:exec_sp
 movw $exec_pb,%bx
 movw $0x4b00,%ax
 int $0x21
 cli
 movw %cs:exec_ss,%ss
 movw %cs:exec_sp,%sp
 sti
 cld
 jc rex_fail
 movb $0x4d,%ah
 int $0x21
 movzbl %al,%eax
 jmp rex_out
rex_fail:
 movl $-1,%eax
rex_out:
 popw %es
 popw %ds
 popl %ebp
 popl %edi
 popl %esi
 popl %ebx
 retl

exec_pb: .space 14
exec_ss: .word 0
exec_sp: .word 0

# void rt_warm_boot(void)
rt_warm_boot:
 cli
 movl $1000000,%ecx
rwb_poll:
 inb $0x64,%al
 testb $0x02,%al
 jz rwb_pulse
 decl %ecx
 jnz rwb_poll
rwb_pulse:
 movb $0xfe,%al
 outb %al,$0x64
 movl $200000,%ecx
rwb_wait:
 decl %ecx
 jnz rwb_wait
 sti
 int $0x19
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
 jz ano_obx
 movw %bx,(%edi)
ano_obx:
 movl 42(%esp),%edi
 testl %edi,%edi
 jz ano_ocx
 movw %cx,(%edi)
ano_ocx:
 movl 46(%esp),%edi
 testl %edi,%edi
 jz ano_odx
 movw %dx,(%edi)
ano_odx:
 popw %si
 movl 48(%esp),%edi
 testl %edi,%edi
 jz ano_osi
 movw %si,(%edi)
ano_osi:
 movzwl %ax,%eax
 popl %ebp
 popl %edi
 popl %esi
 popl %ebx
 retl

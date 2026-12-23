# Foreground only. Use the same nonblocking entry for every attempt.
# IF stays clear between attempts. The private service enables interrupts
# according to the outer_sti latch (0.4d).
.text
wait_check:
 cmpw $0xffe8,%si
 ja badarg_iret
 cmpw $24,(%si)
 jne badarg_iret
 cmpw $0x7fff,2(%si)
 ja badarg_iret
 movw $0,18(%si)
 cmpw $0,2(%si)
 je dispatch
 pushw %fs
 pushl %edx
 pushl %edi
 pushl %ebp
 pushw $0  # last observed elapsed tick
 pushw 2(%si)
 movw $0,2(%si)
 movw %ax,%bp
 movw $0x40,%ax
 movw %ax,%fs
 movl %fs:0x6c,%edi
reset_watchdog:
 movl $262144,%edx
attempt:
 movw %bp,%ax
 int $0x2f
 cmpw $0xff06,%ax
 jne waited
 # TCP client/close/accept already pumped. UDP and ICMP waits also need DOS idle service.
 cmpw $0xd720,%bp
 jb pump_idle
 cmpw $0xd730,%bp
 jae pump_idle
 jmp check_elapsed
pump_idle:
 movw $0xd7f2,%ax
 int $0x2f
check_elapsed:
 movl %fs:0x6c,%eax
 subl %edi,%eax
 jnc delta
 addl $0x1800b0,%eax
delta:
 popw 2(%si)
 cmpw 2(%si),%ax
 pushw 2(%si)
 movw $0,2(%si)
 jae expired
 # Only consecutive polls with a stationary clock count.
 pushw %bp
 movw %sp,%bp
 cmpw 4(%bp),%ax
 movw %ax,4(%bp)
 popw %bp
 jne reset_watchdog
 call ath_poll_hook
 decl %edx
 jnz attempt
expired:
 cmpw $0xd720,%bp
 je cancel
 cmpw $0xd723,%bp
 jne timed_out
cancel:
 pushw %ds
 pushw %es
 pushw %fs
 pushw %gs
 pushl %eax
 pushl %ebx
 pushl %ecx
 pushl %esi
 pushl %edi
 pushl %ebp
 movw %ss,%cs:api_ss
 movl %esp,%cs:api_sp
 movw %cs,%cs:api_seg
 movw %cs:api_seg,%ss
 movl $top,%esp
 pushw %ds
 popw %fs
 pushw %cs
 popw %ds
 pushw %cs
 popw %es
 movw $0xff,api_box
 movw %bp,api_box+6
 movw %bx,api_box+2
 movw %cx,api_box+4
 movw %fs:6(%si),%ax
 movw %ax,api_box+8
 movl %fs:8(%si),%eax
 movl %eax,api_box+16
 calll api_dispatch
 lssl %cs:api_sp,%esp
 popl %ebp
 popl %edi
 popl %esi
 popl %ecx
 popl %ebx
 popl %eax
 popw %gs
 popw %fs
 popw %es
 popw %ds
timed_out:
 movw $0xff07,%ax
waited:
 popw 2(%si)
 addw $2,%sp
 popl %ebp
 popl %edi
 popl %edx
 popw %fs
 iretw

badarg_iret:
 movw $0xff03,%ax
 iretw

# Piggyback on BIOS user ticks. No PIT writes or INT 08h ownership.
# Enter the private stack directly. The interrupted stack pays one flags word.
tick:
 pushfw
 cli
 cmpb $0,%cs:busy
 jne chain_tick
 cmpb $0,%cs:cb_count_asm
 je chain_tick
 movw %ax,%cs:saved_ax
 movw %fs,%ax
 movw %ax,%cs:saved_fs
 movw $0x40,%ax
 movw %ax,%fs
 movw %fs:0x6c,%ax
 movw %cs:saved_fs,%fs
 cmpw %cs:last_tick,%ax
 je skip_tick
 movw %ax,%cs:last_tick
 movb $1,%cs:ticking
 movw $0xd7f3,%ax
 jmp switch
back_tick:
 movb $0,%cs:ticking
skip_tick:
 movw %cs:saved_ax,%ax
chain_tick:
 popfw
 ljmpw *%cs:oldtick
oldtick: .long 0
saved_ax: .word 0
saved_fs: .word 0
last_tick: .word 0xffff
ticking: .byte 0

# ATH5K demand poll. The resident Atheros driver is polling-only:
# its INT 1Ch hook drains the hardware ring at 18.2 Hz, so a frame
# can sit ~55 ms while a foreground consumer spins in wait_check
# above. The JLM's verb 0x30 runs the identical drain on demand
# (ABI confirmed by the driver seat 2026-12-23; FNIPXD is the
# proven consumer). Foreground call sites only, never an ISR: the
# verb self-guards reentrancy (AX=2 while an upcall runs), and the
# drain delivers synchronously through the packet driver's
# receiver into our RX ring, so the next wait attempt sees the
# frames. The divider mirrors FNIPXD's 1-in-64 (~880 Hz against
# this JLM build): the call is idempotent, so a faster rate only
# multiplies V86 dispatch transitions and CLI windows.
ath_poll_hook:
 cmpb $0,%cs:ath_poll_ok
 je ath_poll_ret
 incb %cs:ath_poll_div
 testb $63,%cs:ath_poll_div
 jnz ath_poll_ret
 cmpb $0,%cs:ath_poll_busy
 jne ath_poll_ret
 movb $1,%cs:ath_poll_busy
 pushf
 pusha
 pushw %ds
 pushw %es
 pushw %fs
 pushw %gs
 movw $0x30,%ax
 xorw %bx,%bx
 lcallw *%cs:ath_entry
 popw %gs
 popw %fs
 popw %es
 popw %ds
 popa
 popf
 movb $0,%cs:ath_poll_busy
ath_poll_ret:
 ret
ath_entry: .long 0
ath_poll_ok: .byte 0
ath_poll_busy: .byte 0
ath_poll_div: .byte 0

# Foreground only. Use the same nonblocking entry for every attempt.
# IF stays clear between attempts. The private service enables interrupts.
wait_check:
 cmpw $0xffe8,%si
 ja badarg
 cmpw $24,(%si)
 jne badarg
 cmpw $0x7fff,2(%si)
 ja badarg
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
 # TCP already pumped. UDP waits also need ARP and queued RX progress.
 cmpw $0xd720,%bp
 jae elapsed
 movw $0xd7f2,%ax
 int $0x2f
elapsed:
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
 decl %edx
 jnz attempt
expired:
 cmpw $0xd720,%bp
 je cancel
 cmpw $0xd723,%bp
 jne timed_out
cancel:
 movw $0,%cs:stream_owner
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

# Piggyback on BIOS user ticks. No PIT writes or INT 08h ownership.
# Enter the private stack directly. The interrupted stack pays one flags word.
tick:
 pushfw
 cli
 cmpb $0,%cs:busy
 jne chain_tick
 cmpl $0,%cs:callback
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

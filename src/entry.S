.section .start,"ax"
.code16
.global _start,mac,local,peer,tx,result
_start:
 cld
 # FreeCOM leaves spaces before redirection. Bound reads to the PSP.
 movzbw 0x80,%bx
 cmpw $126,%bx
 ja bad
trim_tail:
 testw %bx,%bx
 jz trimmed
 cmpb $32,0x80(%bx)
 jne trimmed
 decw %bx
 jmp trim_tail
trimmed:
 movb %bl,0x80
 movw $0x352f,%ax
 int $0x21
 movw %bx,previous
 movw %es,previous+2
 movw %es,%ax
 orw %bx,%ax
 jz bad
 movw $0xd700,%ax
 int $0x2f
 testb %al,%al
 jz install
 cmpw $0x4e46,%bx
 jne bad
 cmpw $0x5453,%cx
 jne bad
 cmpw $0x0100,%dx
 jne bad
 cmpb $0,0x80
 je status
 cmpw $0x2003,0x80
 jne bad
 cmpw $0x542f,0x82
 je test
 cmpw $0x742f,0x82
 jne bad
test:
 movw $0xd7f0,%ax
 int $0x2f
 movl $10000000,%ecx
again:
 cmpw $1,%ax
 je passed
 testw %ax,%ax
 jnz bad
 movw $0xd7f1,%ax
 int $0x2f
 decl %ecx
 jnz again
 jmp bad
passed:
 movw $ok,%dx
 jmp print
status:
 movw $present,%dx
print:
 movb $9,%ah
 int $0x21
 movw $0x4c00,%ax
 int $0x21
bad:
 movw $error,%dx
 movb $9,%ah
 int $0x21
 movw $0x4c01,%ax
 int $0x21
install:
 cmpb $0,0x80
 jne bad
.ifdef UPPER
 # This build must actually be in a UMB and own its entire private stack.
 movw %cs,%ax
 cmpw $0xa000,%ax
 jb placement
 movw 2,%dx
 subw %ax,%dx
 jc placement
 cmpw $paras,%dx
 jb placement
.endif
 movw $0x3560,%ax
 int $0x21
 leaw 3(%bx),%di
 movw $signature,%si
 movw $8,%cx
 repe cmpsb
 jne bad
.ifdef UPPER
 callw allocate_io
 movw $5,%si
 callw acquire
 jc arp_failed
 movw %ax,handles
 movw $7,%si
 callw acquire
 jc ip_failed
 movw %ax,handles+2
 movw io_seg,%es
 movw $9,%di
.else
 movw $arp,%si
 callw acquire
 jc bad
 movw %ax,handles
 movw $ipv4,%si
 callw acquire
 jc release1
 movw %ax,handles+2
 pushw %ds
 popw %es
 movw $mac,%di
.endif
 movw $6,%cx
 movw handles,%bx
 movw $0x0600,%ax
 pushw %ds
 int $0x60
 popw %ds
.ifdef UPPER
 jc mac_failed
 cmpw $6,%cx
 jne release2
 movw io_seg,%fs
 movl %fs:9,%eax
 movl %eax,mac
 movw %fs:13,%ax
 movw %ax,mac+4
.else
 jc release2
 cmpw $6,%cx
 jne release2
.endif
 testb $1,mac
 jnz release2
 movl mac,%eax
 orw mac+4,%ax
 testl %eax,%eax
 jz release2
 movw 0x2c,%ax
 testw %ax,%ax
 jz hook
 movw %ax,%es
 movb $0x49,%ah
 int $0x21
.ifdef UPPER
 jc env_failed
.else
 jc release2
.endif
 movw $0,0x2c
hook:
 movw $0x3528,%ax
 int $0x21
 movw %bx,oldidle
 movw %es,oldidle+2
 movw %es,%ax
 orw %bx,%ax
 jz no_idle
 movw $idle,%dx
 movw $0x2528,%ax
 int $0x21
no_idle:
 movw $0x351c,%ax
 int $0x21
 movw %bx,oldtick
 movw %es,oldtick+2
 movw %es,%ax
 orw %bx,%ax
 jz no_tick
 movw $tick,%dx
 movw $0x251c,%ax
 int $0x21
no_tick:
 movw $mux,%dx
 movw $0x252f,%ax
 int $0x21
.ifdef UPPER
 callw placement_info
.endif
 movw $loaded,%dx
 movb $9,%ah
 int $0x21
 movw $paras,%dx
 movw $0x3100,%ax
 int $0x21
release2:
 movw handles+2,%bx
 callw release
release1:
 movw handles,%bx
 callw release
.ifdef UPPER
 # AH=4Ch frees PSP-owned blocks after both packet handles are gone.
 movw problem,%dx
 jmp abort_upper
.else
 jmp bad
.endif
release:
 movw $0x0300,%ax
 pushw %ds
 int $0x60
 popw %ds
 jnc released
 # A live callback must never point into freed memory.
 movw $fatal,%dx
 movb $9,%ah
 int $0x21
 movw $paras,%dx
 movw $0x3101,%ax
 int $0x21
released:
 retw
acquire:
.ifdef UPPER
    pushw %ds
    pushw %es
    movw io_seg,%es
    movw io_seg,%ds
    xorw %di,%di
.else
    pushw %cs
    popw %es
    movw $receiver,%di
.endif
    movw $0x0201,%ax
    movw $0xffff,%bx
    movw $2,%cx
    xorw %dx,%dx
.ifndef UPPER
    pushw %ds
    pushw %es
.endif
    int $0x60
    popw %es
    popw %ds
    cld
    retw
.ifdef UPPER
 # One 191-paragraph conventional block. DOS retains it with the PSP.
 # 0: far jump, 5: filters, 9: MAC, 16: RX, 1536: TX.
allocate_io:
 movw $0x5800,%ax
 int $0x21
 jc alloc_failed
 movzbw %al,%ax
 pushw %ax
 xorw %bx,%bx
 movw $0x5801,%ax
 int $0x21
 jc alloc_failed
 movw $191,%bx
 movw $0x4800,%ax
 int $0x21
 jnc got_low
 movw %ax,reason
 jmp restore_policy
got_low:
 movw %ax,io_seg
restore_policy:
 popw %bx
 movw $0x5801,%ax
 int $0x21
 jc policy_failed
 movw io_seg,%ax
 cmpw $0x50,%ax
 jb alloc_failed
 cmpw $0x9f41,%ax
 ja alloc_failed
 movw %ax,%es
 movb $0xea,%es:0
 movw $receiver,%es:1
 movw %cs,%es:3
 movl $0x00080608,%es:5
 retw
placement:
 movw $where_msg,%dx
 jmp abort_upper
policy_failed:
 movw %ax,reason
 movw $policy_msg,%dx
 jmp abort_upper
alloc_failed:
 movw $alloc_msg,%dx
 jmp abort_upper
arp_failed:
 movb %dh,reason
 movw $arp_msg,%dx
 jmp abort_upper
ip_failed:
 movb %dh,reason
 movw $ip_msg,problem
 jmp release1
mac_failed:
 movb %dh,reason
 movw $mac_msg,problem
 jmp release2
env_failed:
 movw %ax,reason
 movw $env_msg,problem
 jmp release2
abort_upper:
 pushw %dx
 callw placement_info
 popw %dx
 movb $9,%ah
 int $0x21
 movw $0x4c01,%ax
 int $0x21
placement_info:
 movw %cs,%ax
 movw $hex_psp,%di
 callw hex_word
 movw 2,%ax
 movw %cs,%dx
 subw %dx,%ax
 movw $hex_block,%di
 callw hex_word
 movw io_seg,%ax
 movw $hex_low,%di
 callw hex_word
 movw reason,%ax
 movw $hex_reason,%di
 callw hex_word
 movw $info_msg,%dx
 movb $9,%ah
 int $0x21
 retw
hex_word:
 movw $4,%cx
digit_loop:
 rolw $4,%ax
 movb %al,%dl
 andb $15,%dl
 addb $48,%dl
 cmpb $57,%dl
 jbe decimal
 addb $7,%dl
decimal:
 movb %dl,(%di)
 incw %di
 loop digit_loop
 retw
io_seg: .word 0
reason: .word 0
info_msg: .ascii "FNUPPER PSP="
hex_psp: .ascii "0000 block="
hex_block: .ascii "0000 low="
hex_low: .ascii "0000 err="
hex_reason: .ascii "0000\r\n$"
problem: .word check_msg
where_msg: .ascii "FNUPPER needs LH and a larger UMB.\r\n$"
policy_msg: .ascii "FNUPPER DOS policy restore failed. Reboot.\r\n$"
alloc_msg: .ascii "FNUPPER low allocation failed.\r\n$"
arp_msg: .ascii "FNUPPER ARP registration failed.\r\n$"
ip_msg: .ascii "FNUPPER IPv4 registration failed.\r\n$"
mac_msg: .ascii "FNUPPER MAC query failed.\r\n$"
env_msg: .ascii "FNUPPER environment release failed.\r\n$"
check_msg: .ascii "FNUPPER invalid MAC.\r\n$"
.endif

mux:
 cmpb $0xd7,%ah
 jne chain
 testb %al,%al
 jz query
 # Latch the external caller's IF into outer_sti (0.4d). A call is
 # external only when no pass is in progress and the interrupted CS
 # is not ours: nested internal calls (wait attempts, pumps, the
 # idle service) arrive with a frame whose IF the delivering INT
 # already cleared, so their frames must never be consulted.
 cmpb $0,%cs:busy
 jne mux_latched
 pushw %bp
 movw %sp,%bp
 pushw %bx
 movw %cs,%bx
 cmpw %bx,4(%bp)
 je mux_nested
 movb $1,%cs:outer_sti
 testw $0x0200,6(%bp)
 jnz mux_nested
 movb $0,%cs:outer_sti
mux_nested:
 popw %bx
 popw %bp
mux_latched:
 cmpb $4,%al
 jbe api
 cmpb $0x10,%al
 jb unsupported
 cmpb $0x13,%al
 jbe api
 cmpb $0x20,%al
 jb unsupported
 cmpb $0x23,%al
 jbe api
 cmpb $0xf2,%al
 je service
 cmpb $0xf0,%al
 jne private_poll
 cmpw $0,%cs:stream_owner
 jne busy_error
 jmp service
private_poll:
 cmpb $0xf1,%al
 je service
 movw $0xff01,%ax
 iretw
chain:
 ljmpw *%cs:previous
query:
 movw $0xd7ff,%ax
 movw $0x4e46,%bx
 movw $0x5453,%cx
 movw $0x0100,%dx
 movw $paras,%si
 iretw
service:
 cli
 cmpb $0,%cs:busy
 je switch
 movw $0xff02,%ax
 iretw
switch:
 movb $1,%cs:busy
 movw %ss,%cs:ss0
 movl %esp,%cs:sp0
 movw %cs,%cs:seg
 movw %cs:seg,%ss
 movl $top,%esp
 pushal
 pushw %ds
 pushw %es
 pushw %fs
 pushw %gs
 pushw %ds
 popw %fs
 pushw %cs
 popw %ds
 # Preserve the external caller's IF on foreground passes: DPMI
 # INT 31h/0300h callers (e.g. DOOM NetISR) enter with IF=0 and must
 # not be unmasked mid-reflection. The decision reads outer_sti,
 # latched at the external boundary (mux, or the INT 28h idle
 # entry): the frame at ss0:sp0 during a long wait belongs to a
 # nested internal call, whose IF the delivering INT cleared, so
 # the previous current-frame check masked every wait and starved
 # the packet driver's receive interrupt (0.4d). Tick passes
 # (ticking != 0) keep normal STI behavior.
 movb $1,allow_sti
 cmpb $0,ticking
 jne allow_sti_set
 cmpb $0,outer_sti
 jne allow_sti_set
 movb $0,allow_sti
allow_sti_set:
 pushw %cs
 popw %es
 cld
.ifdef TELEMETRY
 pushw %es
 movw $0xa000,%bx
 movw %bx,%es
 movb $14,%es:0
 popw %es
.endif
 cmpb $0,allow_sti
 je skip_sti_entry
 sti
skip_sti_entry:
 subw $8,%sp
 cmpb $0x12,%al
 jne not_send
 movb $1,sending
 movw %fs:6(%si),%dx
 movw %dx,to_port
 movw %fs:16(%si),%cx
 movw %cx,to_size
 ldsw %fs:12(%si),%si
 movw $tx+42,%di
 rep movsb
 pushw %cs
 popw %ds
 # A transmit call never retires an unrelated RX frame.
 movl $3,%eax
 movl $rx,%edi
 xorl %ecx,%ecx
 jmp slot
not_send:
 cmpb $0xf3,%al
 jne check_idle
 movb $4,%al
 jmp selected
check_idle:
 cmpb $0xf2,%al
 jne foreground
 movb $2,%al
 jmp selected
foreground:
 cmpb $0xf0,%al
 sete %al
selected:
 movzbl %al,%eax
 movzwl head,%esi
skip_empty:
 cmpw $0,sizes(%si)
 jne have_head
 cmpw tail,%si
 je have_head
 addw $2,%si
 andw $14,%si
 movw %si,head
 jmp skip_empty
have_head:
 movw %si,retire
 movzwl sizes(%si),%ecx
 imulw $757,%si,%dx
 movzwl %dx,%edi
 addl $rx,%edi
slot:
 # Timer work is RX-only. Leave TCP for foreground or idle, but ARP
 # is serviced on every pass: learning is a timestamp and a 6-byte
 # copy, and a game loop may offer no foreground pass before the
 # entry expires (0.4b).
 cmpb $4,%al
 jne process
 cmpw $34,%cx
 jb process
 cmpw $8,12(%di)
 je ip_frame
 cmpw $1544,12(%di)
 je process
 jmp look_ahead
ip_frame:
 cmpb $17,23(%di)
 je process
 cmpw $0,stream_owner
 je process
look_ahead:
 # A foreground frame can occupy the head during a game. Scan remaining
 # published slots for UDP without reordering the stream.
look_next:
 addw $2,%si
 andw $14,%si
 cmpw tail,%si
 je notify_only
 movzwl sizes(%si),%ecx
 cmpw $34,%cx
 jb look_next
 imulw $757,%si,%dx
 movzwl %dx,%edi
 addl $rx,%edi
 cmpw $8,12(%di)
 jne look_next
 cmpb $17,23(%di)
 jne look_next
 movw %si,retire
 jmp process
notify_only:
 jmp return
process:
 movw $0x40,%dx
 movw %dx,%fs
 pushl %ecx
 pushl %edi
 pushl %fs:0x6c
 pushl %eax
 calll poll

 # Only retire a frame observed on entry, even if an IRQ just filled the slot.
 addw $12,%sp
 popl %ecx
 testl %ecx,%ecx
 je send
 cli
 movw retire,%si
 movw $0,sizes(%si)
 cmpw head,%si
 jne retired
 addw $2,%si
 andw $14,%si
 movw %si,head
retired:
 cmpb $0,allow_sti
 je skip_sti_retired
 sti
skip_sti_retired:
send:
 testw %ax,%ax
 jz return
 movb $0,retry
resend:
 movw %ax,sent_size
 movw %ax,%cx
 movw $tx,%si
 movw $0x0400,%ax
 pushw %ds
 pushw %es
.ifdef UPPER
 movw io_seg,%es
 movw $1536,%di
 pushw %cx
 cld
 rep movsb
 popw %cx
 movw io_seg,%ds
 movw $1536,%si
.endif
.ifdef TELEMETRY
 pushw %es
 pushw %bx
 movw $0xa000,%bx
 movw %bx,%es
 movb $12,%es:2
 popw %bx
 popw %es
.endif
 int $0x60
.ifdef TELEMETRY
 pushw %es
 pushw %bx
 movw $0xa000,%bx
 movw %bx,%es
 movb $0,%es:2
 popw %bx
 popw %es
.endif
 popw %es
 popw %ds
 cld
 jnc return
 # Wi-Fi optimization: retry CANT_SEND (DH=12) up to 3x on any frame.
 cmpb $12,%dh
 jne failed
 cmpb $3,retry
 jae failed
 incb retry
 movw sent_size,%ax
 jmp resend
failed:
 movw $2,result
 cmpb $0,sending
 je return
 movw $0xff0a,result
return:
 cmpb $0,sending
 jne finish_call
 cmpb $0,allow_sti
 je skip_sti_notify
 sti
skip_sti_notify:
 callw notify
finish_call:
.ifdef TELEMETRY
 pushw %es
 pushw %bx
 movw $0xa000,%bx
 movw %bx,%es
 movb $0,%es:0
 popw %bx
 popw %es
.endif
 cli
 movb $0,%cs:retry
 addw $8,%sp
 popw %gs
 popw %fs
 popw %es
 popw %ds
 popal
 movw %cs:result,%ax
 cmpb $0,%cs:sending
 je restore_call
 movb $0,%cs:sending
 testw %ax,%ax
 jnz restore_call
 movw %cs:to_size,%ax
 movw %ax,18(%si)
 xorw %ax,%ax
restore_call:
 lssl %cs:sp0,%esp
 movb $0,%cs:busy
 cmpb $0,%cs:ticking
 jne back_tick
 iretw

# Single producer reserves a slot. Completion publishes the length last.
receiver:
 pushfw
 cli
 movw %ss,%cs:irqss
 movl %esp,%cs:irqsp
 movw %cs,%cs:irqseg
 movw %cs:irqseg,%ss
 movl $irqtop,%esp
 pushal
 pushw %ds
 pushw %cs
 popw %ds
.ifdef TELEMETRY
 pushw %es
 pushw %ax
 movw $0xa000,%ax
 movw %ax,%es
 movb $10,%es:4
 popw %ax
 popw %es
.endif
 movw %bx,%dx
 movw tail,%bx
 testw %ax,%ax
 jnz complete
 cmpw handles,%dx
 je known
 cmpw handles+2,%dx
 jne refuse
known:
 cmpw $0,reserved
 jne refuse
 cmpw $0,sizes(%bx)
 jne refuse
 cmpw $14,%cx
 jb refuse
 cmpw $1514,%cx
 ja refuse
 movw %dx,owner
 movw %cx,reserved
 imulw $757,%bx,%di
 addw $rx,%di
offer:
 movw %di,target
.ifdef UPPER
 movw io_seg,%es
 movw $16,%di
.else
 pushw %cs
 popw %es
.endif
 jmp offered
refuse:
 xorw %di,%di
 movw %di,%es
offered:
 popw %ds
 movw %sp,%bp
 movw %di,(%bp)
 jmp restore
complete:
 cmpw $1,%ax
 jne discard
 cmpw owner,%dx
 jne invalid
 # DS:SI from the packet driver is in the saved frame.
 movw %sp,%bp
 movw (%bp),%dx
.ifdef UPPER
 cmpw io_seg,%dx
 jne discard
 cmpw $16,%si
.else
 cmpw irqseg,%dx
 jne discard
 cmpw target,%si
.endif
 jne discard
 cmpw reserved,%cx
 jne discard
 jcxz discard
.ifdef UPPER
 # Copy to the reserved high slot before publishing its length.
 pushw %es
 pushw %cx
 movw target,%di
 pushw %cs
 popw %es
 movw %dx,%ds
 cld
 rep movsb
 pushw %cs
 popw %ds
 popw %cx
 popw %es
.endif
 movw %cx,sizes(%bx)
 addw $2,%bx
 andw $14,%bx
 movw %bx,tail
discard:
 movw $0,reserved
invalid:
 popw %ds
restore:
.ifdef TELEMETRY
 pushw %es
 pushw %ax
 movw $0xa000,%ax
 movw %ax,%es
 movb $0,%es:4
 popw %ax
 popw %es
.endif
 popal
 lssl %cs:irqsp,%esp
 popfw
 lretw

signature: .ascii "PKT DRVR"
loaded: .ascii "FNSTACK spike installed. Run FNSTACK /T with peer ready.\r\n$"
present: .ascii "FNSTACK spike resident (poll mode).\r\n$"
ok: .ascii "TCP OK and UDP echo sent. Check peer log.\r\n$"
fatal: .ascii "Driver release failed. Memory retained. Reboot.\r\n$"
error: .ascii "FNSTACK failed. Check INT60, D7, lease and peer.\r\n$"
arp: .byte 8,6
ipv4: .byte 8,0
.ascii "FNCONFIG"
local: .byte 192,0,2,2
peer: .byte 192,0,2,1
mask: .byte 255,255,255,0
gateway: .long 0
.balign 4
previous: .long 0
handles: .long 0
mac: .space 6
busy: .byte 0
retry: .byte 0
allow_sti: .byte 0
outer_sti: .byte 1
sent_size: .word 0
sp0: .long 0
ss0: .word 0
seg: .word 0
irqsp: .long 0
irqss: .word 0
irqseg: .word 0
owner: .word 0
reserved: .word 0
target: .word 0
head: .word 0
retire: .word 0
tail: .word 0
sizes: .space 16
result: .word 0
.space 256
irqtop:
rx: .space 12112
tx: .space 1514

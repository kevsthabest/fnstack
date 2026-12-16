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
 movw $0x3560,%ax
 int $0x21
 leaw 3(%bx),%di
 movw $signature,%si
 movw $8,%cx
 repe cmpsb
 jne bad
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
 movw $6,%cx
 movw handles,%bx
 movw $0x0600,%ax
 pushw %ds
 int $0x60
 popw %ds
 jc release2
 cmpw $6,%cx
 jne release2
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
 jc release2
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
 jmp bad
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
    pushw %cs
    popw %es
    movw $receiver,%di
    movw $0x0201,%ax
    movw $0xffff,%bx
    movw $2,%cx
    xorw %dx,%dx
    pushw %ds
    pushw %es
    int $0x60
    popw %es
    popw %ds
    cld
    retw

mux:
 cmpb $0xd7,%ah
 jne chain
 testb %al,%al
 jz query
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
 pushw %cs
 popw %es
 cld
 sti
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
 movw %si,retire
 movzwl sizes(%si),%ecx
 movl $rx,%edi
 testw %si,%si
 jz slot
 addl $1514,%edi
slot:
 # Timer work is RX-only. Leave TCP and ARP for foreground or idle.
 cmpb $4,%al
 jne process
 cmpw $34,%cx
 jb process
 cmpw $8,12(%di)
 jne look_ahead
 cmpb $17,23(%di)
 je process
 cmpw $0,stream_owner
 je process
look_ahead:
 # A foreground frame can occupy the head during a game. The other
 # published slot may still supply UDP without reordering the stream.
 xorw $2,%si
 movzwl sizes(%si),%ecx
 cmpw $34,%cx
 jb notify_only
 movl $rx,%edi
 testw %si,%si
 jz inspect_next
 addl $1514,%edi
inspect_next:
 cmpw $8,12(%di)
 jne notify_only
 cmpb $17,23(%di)
 jne notify_only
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
 je retire_head
 movw %si,tail
 jmp retired
retire_head:
 xorw $2,head
retired:
 sti
send:
 testw %ax,%ax
 jz return
resend:
 movw %ax,sent_size
 movw %ax,%cx
 movw $tx,%si
 movw $0x0400,%ax
 pushw %ds
 pushw %es
 int $0x60
 popw %es
 popw %ds
 cld
 jnc return
 # RC8 retries only CANT_SEND on the fixed, empty IPv4 ACK.
 cmpb $12,%dh
 jne failed
 cmpw $60,sent_size
 jne failed
 cmpb $0x45,tx+14
 jne failed
 cmpw $0x2800,tx+16
 jne failed
 cmpw $8,tx+12
 jne failed
 cmpb $6,tx+23
 jne failed
 cmpw $0x1050,tx+46
 jne failed
 cmpb $0,retry
 jne failed
 movb $1,retry
 movw $60,%ax
 jmp resend
failed:
 movw $2,result
 cmpb $0,sending
 je return
 movw $0xff0a,result
return:
 cmpb $0,sending
 jne finish_call
 callw notify
finish_call:
 cli
 movb $0,retry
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
 movw $rx,%di
 testw %bx,%bx
 jz offer
 addw $1514,%di
offer:
 movw %di,target
 pushw %cs
 popw %es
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
 cmpw irqseg,%dx
 jne discard
 cmpw target,%si
 jne discard
 cmpw reserved,%cx
 jne discard
 jcxz discard
 movw %cx,sizes(%bx)
 xorw $2,tail
discard:
 movw $0,reserved
invalid:
 popw %ds
restore:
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
sizes: .long 0
result: .word 0
.space 256
irqtop:
rx: .space 3028
tx: .space 1514

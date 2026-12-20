# INT 2Fh enters with IF clear. Only one nested dequeue is legal.
api:
 cmpb $0,%cs:busy
 je normal
 cmpb $0x13,%al
 jne busy_error
 cmpb $1,%cs:permission
 jne busy_error
 jmp validate
normal:
 cmpb $1,%al
 jne register_check
 movw $15,%bx
 jmp success
register_check:
 cmpb $4,%al
 jne register
 movw %cs:consumers,%bx
 jmp success
register:
 cmpb $2,%al
 jne validate
 cmpw $1,%cx
 je enroll
 cmpw $2,%cx
 jne badarg
enroll:
 testw %cx,%cs:consumers
 jnz duplicate
 orw %cx,%cs:consumers
 movw %cx,%bx
 jmp success
validate:
 cmpw $1,%bx
 je token
 cmpw $2,%bx
 jne badhandle
token:
 testw %bx,%cs:consumers
 jz badhandle
 cmpb $3,%al
 jne open_check
 cmpw %bx,%cs:stream_owner
 je busy_error
 cmpw %bx,%cs:subscriber
 je busy_error
 xorw %bx,%cs:consumers
 jmp success
open_check:
 cmpb $0x12,%al
 jb dispatch
 cmpb $0,%cs:busy
 je wait_check
dispatch:
 cmpb $0x20,%al
 jae tcp_api
 cmpb $0x10,%al
 jne handle
 cmpw $0,%cs:subscriber
 jne exhausted
 cmpw $0xffe8,%si
 ja badarg
 cmpw $24,(%si)
 jne badarg
 movw 4(%si),%ax
 testw %ax,%ax
 jz badarg
 cmpw $8024,%ax
 je duplicate
 movw %ax,%cs:udp_port
 movw %bx,%cs:subscriber
 movw 20(%si),%ax
 movw %ax,%cs:callback
 movw 22(%si),%ax
 movw %ax,%cs:callback+2
 incw %cs:handle_id
 jnz opened
 incw %cs:handle_id
opened:
 movw %cs:handle_id,%cx
 jmp success
handle:
 cmpw %cs:subscriber,%bx
 jne badhandle
 cmpw %cs:handle_id,%cx
 jne badhandle
 cmpb $0x12,%al
 je transmit
 cmpb $0x11,%al
 jne dequeue
 movw $0,%cs:subscriber
 movw $0,%cs:udp_port
 movl $0,%cs:callback
 movw $0,%cs:queued
 movw $0,%cs:front
 jmp success
dequeue:
 cmpb $0x13,%al
 jne unsupported
 cmpw $0xffe8,%si
 ja badarg
 cmpw $24,(%si)
 jne badarg
 cmpw $0,2(%si)
 jne unsupported
 movb $0,%cs:permission
 cmpw $0,%cs:queued
 je empty
 pushw %bp
 movw %cs:front,%bp
 movw %cs:queue(%bp),%ax
 movw %ax,18(%si)
 cmpw %ax,16(%si)
 jb shortbuf
 addw 12(%si),%ax
 jc wrap
 movw %cs:queue+2(%bp),%ax
 movw %ax,6(%si)
 movw %cs:peer,%ax
 movw %ax,8(%si)
 movw %cs:peer+2,%ax
 movw %ax,10(%si)
 pushw %cx
 pushw %di
 pushw %es
 pushw %si
 lesw 12(%si),%di
 movw %cs:queue(%bp),%cx
 leaw queue+4(%bp),%si
 cld
 rep movsb %cs:(%si),%es:(%di)
 popw %si
 popw %es
 popw %di
 popw %cx
 popw %bp
 xorw $1476,%cs:front
 decw %cs:queued
success:
 xorw %ax,%ax
 iretw
shortbuf:
 popw %bp
 movw $0xff08,%ax
 iretw
wrap:
 popw %bp
badarg:
 movw $0xff03,%ax
 iretw
unsupported:
 movw $0xff01,%ax
 iretw
busy_error:
 movw $0xff02,%ax
 iretw
badhandle:
 movw $0xff04,%ax
 iretw
exhausted:
 movw $0xff05,%ax
 iretw
empty:
 movw $0xff06,%ax
 iretw
duplicate:
 movw $0xff0b,%ax
 iretw

# DOS idle is a deferred opportunity. Never call the consumer at packet IRQ time.
idle:
 pushfw
 cmpw $0,%cs:subscriber
 jne work_idle
 cmpw $0,%cs:stream_owner
 je idle_chain
work_idle:
 # Latch outer_sti from the INT 28h caller's frame before issuing
 # the service call (0.4d): the D7F2 below leaves from our own
 # segment, so mux treats it as nested and keeps the old latch —
 # the genuine external context is this idle frame. Frame at %bp:
 # +0 saved %bp, +2 the pushfw word, +4 IP, +6 CS, +8 FLAGS.
 pushw %bp
 movw %sp,%bp
 cmpb $0,%cs:busy
 jne idle_latched
 movb $1,%cs:outer_sti
 testw $0x0200,8(%bp)
 jnz idle_latched
 movb $0,%cs:outer_sti
idle_latched:
 popw %bp
 pushw %ax
 movw $0xd7f2,%ax
 int $0x2f
 popw %ax
idle_chain:
 popfw
 ljmpw *%cs:oldidle
notify:
 cmpw $0,queued
 je notified
 cmpl $0,callback
 je notified
 movw subscriber,%bx
 movw handle_id,%cx
 movb $1,permission
 lcallw *callback
 movb $0,%cs:permission
notified:
 retw
.global udp_port,queued,front,queue,lost
oldidle: .long 0
consumers: .word 0
subscriber: .word 0
handle_id: .word 0
callback: .long 0
permission: .byte 0
.balign 2
udp_port: .word 0
queued: .word 0
front: .word 0
lost: .word 0
queue: .space 2952

transmit:
 cmpw $0xffe8,%si
 ja badarg
 cmpw $24,(%si)
 jne badarg
 cmpw $0,2(%si)
 jne unsupported
 cmpw $0,6(%si)
 je badarg
 movw 8(%si),%ax
 cmpw %cs:peer,%ax
 jne badarg
 movw 10(%si),%ax
 cmpw %cs:peer+2,%ax
 jne badarg
 movw 16(%si),%ax
 cmpw $1472,%ax
 ja badarg
 addw 12(%si),%ax
 jc badarg
 movw $0,18(%si)
 movw $0xd712,%ax
 jmp service
.global to_port,to_size
to_port: .word 0
to_size: .word 0
sending: .byte 0

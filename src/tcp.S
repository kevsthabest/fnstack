# One foreground stream. The assembly side owns the far-pointer copies.
# Rust advances sequence numbers only while the service lock is held.
tcp_api:
 cmpw $0xffe8,%si
 ja badarg
 cmpw $24,(%si)
 jne badarg
 cmpw $0,2(%si)
 jne unsupported
 movw $0,18(%si)
 cmpb $0x20,%al
 je connect
 cmpw %cs:stream_owner,%bx
 jne badhandle
 cmpw $0,%cs:claimed
 je badhandle
 cmpw %cs:stream_id,%cx
 jne badhandle
 cmpb $0x23,%al
 je close_stream
 pushw %ax
 movw 16(%si),%ax
 testw %ax,%ax
 jz invalid_stream
 addw 12(%si),%ax
 jc invalid_stream
 callw pump
 popw %ax
 cmpb $0x22,%al
 je read_stream
 cmpw $1,%cs:state
 jne peer_closed
 cmpw $0,%cs:closing
 jne peer_closed
 cmpw $0,%cs:flight
 jne empty
 movw 16(%si),%ax
 cmpw %cs:room,%ax
 jbe fits
 movw %cs:room,%ax
fits:
 testw %ax,%ax
 jz empty
 movw %ax,18(%si)
 movw %ax,%cs:flight
 pushw %cx
 pushw %si
 pushw %di
 pushw %es
 pushw %ds
 pushw %cs
 popw %es
 movw %ax,%cx
 movw $payload,%di
 ldsw 12(%si),%si
 cld
 rep movsb
 popw %ds
 popw %es
 popw %di
 popw %si
 popw %cx
 callw pump
 jmp success
invalid_stream:
 popw %ax
 jmp badarg
read_stream:
 movw %cs:available,%ax
 testw %ax,%ax
 jnz copy_stream
 cmpw $1,%cs:state
 je empty
peer_closed:
 movw $0xff09,%ax
 iretw
copy_stream:
 cmpw 16(%si),%ax
 jbe read_size
 movw 16(%si),%ax
read_size:
 movw %ax,18(%si)
 subw %ax,%cs:available
 pushw %cx
 pushw %si
 pushw %di
 pushw %es
 lesw 12(%si),%di
 movw $inbox,%si
 movw %ax,%cx
 cld
 rep movsb %cs:(%si),%es:(%di)
 pushw %cs
 popw %es
 movw $inbox,%di
 movw %cs:available,%cx
 rep movsb %cs:(%si),%es:(%di)
 popw %es
 popw %di
 popw %si
 popw %cx
 movw $1,%cs:window_update
 callw pump
 jmp success
connect:
 movw 8(%si),%ax
 cmpw %cs:peer,%ax
 jne badarg
 movw 10(%si),%ax
 cmpw %cs:peer+2,%ax
 jne badarg
 movw 6(%si),%ax
 testw %ax,%ax
 jz badarg
 cmpw $0,%cs:stream_owner
 je fresh_stream
 cmpw %cs:stream_owner,%bx
 jne exhausted
 cmpw %cs:destination,%ax
 jne exhausted
 cmpw $0,%cs:claimed
 jne exhausted
 jmp connecting
fresh_stream:
 movw %bx,%cs:stream_owner
 movw %ax,%cs:destination
 movw $1,%cs:starting
 movw $0,%cs:claimed
 incw %cs:stream_id
 jnz connecting
 incw %cs:stream_id
connecting:
 callw pump
 cmpw $0,%cs:state
 je empty
 cmpw $3,%cs:state
 jae abort_stream
 movw %cs:stream_id,%cx
 movw $1,%cs:claimed
 jmp success
close_stream:
 movw $1,%cs:closing
 callw pump
 cmpw $4,%cs:state
 je abort_stream
 cmpw $3,%cs:state
 jne empty
 movw $0,%cs:stream_owner
 jmp success
abort_stream:
 movw $0,%cs:stream_owner
 jmp peer_closed
pump:
 movw $0xd7f1,%ax
 int $0x2f
 retw
.balign 2
stream_id: .word 0x8000
claimed: .word 0
.global stream
stream:
stream_owner: .word 0
destination: .word 0
starting: .word 0
state: .word 0
closing: .word 0
window_update: .word 0
room: .word 0
flight: .word 0
available: .word 0
payload: .space 1400
inbox: .space 4096

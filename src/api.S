# INT 2Fh AH=D7h API dispatcher for FNSTACK v2.
# Shares a single 92-byte ApiBox with Rust's single `api_dispatch()` entry point.
#   +0 op  +2 bx  +4 cx  +6 a1  +8 a2  +10 a3  +12 a4  +14 a5
#   +16 ip(4)  +20 now(4)  +24 chain(1)  +25 post_pump(1)  +26 pad(2)  +28 buf(64)
.text
api:
 cli
 cmpb $0,%cs:busy
 je api_normal
 # Only ONE nested nonblocking D713 dequeue is legal during a deferred callback.
 cmpb $0x13,%al
 jne busy_error
 cmpb $1,%cs:permission
 jne busy_error
 jmp nested_udp_recv

api_normal:
 cmpb $1,%al
 jne check_status
 movw $0x03ff,%bx
 xorw %ax,%ax
 iretw
check_status:
 cmpb $4,%al
 jne check_wait
 movw %cs:consumers_asm,%bx
 xorw %ax,%ax
 iretw

check_wait:
 cmpb $0x12,%al
 je wait_check
 cmpb $0x13,%al
 je wait_check
 cmpb $0x20,%al
 jb dispatch
 cmpb $0x23,%al
 jbe wait_check
 cmpb $0x25,%al
 je wait_check
 cmpb $0x30,%al
 je wait_check
 cmpb $0x31,%al
 je wait_check

dispatch:
 cli
 movw %ss,%cs:api_ss
 movl %esp,%cs:api_sp
 movw %cs,%cs:api_seg
 movw %cs:api_seg,%ss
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
 movzbw %al,%dx
 movw %dx,api_box
 movw %bx,api_box+2
 movw %cx,api_box+4
 movw $0,api_ret_ax
 movw %bx,api_ret_bx
 movw %cx,api_ret_cx
 movb $0,api_box+24

 cmpb $2,%al
 je do_register
 cmpb $3,%al
 je do_simple
 cmpb $5,%al
 je do_get_config
 cmpb $6,%al
 je do_set_config
 cmpb $7,%al
 je do_get_stats
 cmpb $0x28,%al
 je do_set_lease
 cmpb $0x29,%al
 je do_get_lease
 cmpb $0x2a,%al
 je do_simple
 cmpb $0x10,%al
 je do_udp_open
 cmpb $0x11,%al
 je do_simple
 cmpb $0x12,%al
 je do_udp_send
 cmpb $0x13,%al
 je do_udp_recv
 cmpb $0x20,%al
 je do_tcp_connect
 cmpb $0x21,%al
 je do_tcp_send_prep
 cmpb $0x22,%al
 je do_tcp_recv_prep
 cmpb $0x23,%al
 je do_tcp_close
 cmpb $0x24,%al
 je do_tcp_listen
 cmpb $0x25,%al
 je do_tcp_accept_prep
 cmpb $0x26,%al
 je do_tcp_abort
 cmpb $0x27,%al
 je do_tcp_info
 cmpb $0x30,%al
 je do_icmp_send
 cmpb $0x31,%al
 je do_icmp_recv_prep
 movw $0xff01,api_ret_ax
 jmp api_done

do_register:
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 movw api_box+6,%ax
 movw %ax,api_ret_bx
 jmp api_done

do_simple:
 calll api_dispatch
 movw %ax,api_ret_ax
 jmp api_done

do_get_config:
 cmpw $0xffdc,%si
 ja api_badarg
 cmpw $36,%fs:(%si)
 jne api_badarg
 calll api_dispatch
 pushw %fs
 popw %es
 movw %si,%di
 movw $api_box+28,%si
 movw $36,%cx
 rep movsb
 jmp api_done

do_set_config:
 cmpw $0xffdc,%si
 ja api_badarg
 cmpw $36,%fs:(%si)
 jne api_badarg
 pushw %ds
 pushw %fs
 popw %ds
 movw $api_box+28,%di
 movw $36,%cx
 rep movsb
 popw %ds
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 cmpw $0,api_box+6
 je api_done
 movb $0x06,api_box+24
 jmp api_done

do_get_stats:
 cmpw $0xffe0,%si
 ja api_badarg
 cmpw $32,%fs:(%si)
 jne api_badarg
 calll api_dispatch
 pushw %fs
 popw %es
 movw %si,%di
 movw $api_box+28,%si
 movw $32,%cx
 rep movsb
 jmp api_done

do_set_lease:
 cmpw $0xffec,%si
 ja api_badarg
 cmpw $20,%fs:(%si)
 jne api_badarg
 pushw %ds
 pushw %fs
 popw %ds
 movw $api_box+28,%di
 movw $20,%cx
 rep movsb
 popw %ds
 # The lease verbs are clock consumers: stamp api_box+20 with the
 # BIOS tick, as do_tcp_connect does. Without it the dispatch would
 # read whatever tick a previous verb left behind.
 movw $0x40,%ax
 movw %ax,%es
 movl %es:0x6c,%edx
 pushw %cs
 popw %es
 movl %edx,api_box+20
 calll api_dispatch
 movw %ax,api_ret_ax
 jmp api_done

do_get_lease:
 cmpw $0xffec,%si
 ja api_badarg
 cmpw $20,%fs:(%si)
 jne api_badarg
 movw $0x40,%ax
 movw %ax,%es
 movl %es:0x6c,%edx
 pushw %cs
 popw %es
 movl %edx,api_box+20
 calll api_dispatch
 pushw %fs
 popw %es
 movw %si,%di
 movw $api_box+28,%si
 movw $20,%cx
 rep movsb
 jmp api_done

do_udp_open:
 callw check_tok_req24
 jnz api_done
 movw %fs:4(%si),%ax
 movw %ax,api_box+6
 movw %fs:20(%si),%ax
 movw %ax,api_box+8
 movw %fs:22(%si),%ax
 movw %ax,api_box+10
 movw $0x10,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 movw api_box+6,%ax
 movw %ax,api_ret_cx
 jmp api_done

do_udp_send:
 callw check_tok_req24
 jnz api_done
 movw %fs:16(%si),%ax
 movw %ax,%dx
 addw %fs:12(%si),%dx
 jc api_badarg
 movw $0,%fs:18(%si)
 movw %fs:6(%si),%dx
 movw %dx,api_box+6
 movw %ax,api_box+8
 movl %fs:8(%si),%edx
 movl %edx,api_box+16
 movw $0x12,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 movw api_box+2,%ax
 movw %ax,to_owner
 movw api_box+4,%ax
 movw %ax,to_handle
 movb $0x12,api_box+24
 jmp api_done

do_udp_recv:
 callw check_tok_req24
 jnz api_done
 cmpw $0,%fs:2(%si)
 jne api_unsup
 movw %fs:16(%si),%cx
 movw %cx,%dx
 addw %fs:12(%si),%dx
 jc api_badarg
 movw $0,%fs:18(%si)
 movb $0,permission
 movw %cx,api_box+8
 movw $0x13,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 cmpw $0xff08,%ax
 je udp_short
 testw %ax,%ax
 jnz api_done
 movw api_box+6,%cx
 movw %cx,%fs:18(%si)
 movw api_box+8,%dx
 movw %dx,%fs:6(%si)
 movl api_box+16,%edx
 movl %edx,%fs:8(%si)
 lesw %fs:12(%si),%di
 movw api_box+12,%si
 rep movsb
 pushw %cs
 popw %es
 movw $0x14,api_box
 calll api_dispatch
 jmp api_done
udp_short:
 movw api_box+6,%ax
 movw %ax,%fs:18(%si)
 jmp api_done

do_tcp_connect:
 callw check_tok_req24
 jnz api_done
 movw %fs:4(%si),%ax
 movw %ax,api_box+6
 movw %fs:6(%si),%ax
 movw %ax,api_box+8
 movl %fs:8(%si),%eax
 movl %eax,api_box+16
 movw $0x40,%ax
 movw %ax,%es
 movl %es:0x6c,%edx
 pushw %cs
 popw %es
 movl %edx,api_box+20
 movw $0x20,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 cmpw $0xff06,%ax
 je tcp_conn_pump
 testw %ax,%ax
 jnz api_done
 movw api_box+6,%ax
 movw %ax,api_ret_cx
 jmp api_done
tcp_conn_pump:
 movb $0x81,api_box+24
 jmp api_done

do_tcp_send_prep:
 movb $0x82,api_box+24
 jmp do_tcp_io_chk
do_tcp_recv_prep:
 movb $0x83,api_box+24
do_tcp_io_chk:
 callw check_tok_req24
 jnz api_done
 movw %fs:16(%si),%ax
 testw %ax,%ax
 jz api_badarg
 addw %fs:12(%si),%ax
 jc api_badarg
 movw $0,%fs:18(%si)
 jmp api_done

do_tcp_close:
 callw check_tok_req24
 jnz api_done
 movw $0x23,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 cmpw $0xff06,%ax
 jne api_done
 movb $0x84,api_box+24
 jmp api_done

do_tcp_listen:
 callw check_tok_req24
 jnz api_done
 movw %fs:4(%si),%ax
 movw %ax,api_box+6
 movw $0x24,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 movw api_box+6,%ax
 movw %ax,api_ret_cx
 jmp api_done

do_tcp_accept_prep:
 callw check_tok_req24
 jnz api_done
 movb $0x85,api_box+24
 jmp api_done

do_tcp_abort:
 movw $0xfc,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 movw api_box+2,%ax
 movw %ax,to_owner
 movw api_box+4,%ax
 movw %ax,to_handle
 movb $0x26,api_box+24
 jmp api_done

do_tcp_info:
 callw check_tok_req24
 jnz api_done
 movw $0x27,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 movw api_box+6,%ax
 movw %ax,%fs:4(%si)
 movw api_box+8,%ax
 movw %ax,%fs:6(%si)
 movl api_box+16,%eax
 movl %eax,%fs:8(%si)
 movw api_box+10,%ax
 movw %ax,%fs:16(%si)
 movw api_box+12,%ax
 movw %ax,%fs:18(%si)
 jmp api_done

do_icmp_send:
 callw check_tok_req24
 jnz api_done
 movw %fs:16(%si),%ax
 movw %ax,%dx
 addw %fs:12(%si),%dx
 jc api_badarg
 movw $0,%fs:18(%si)
 movw %ax,api_box+6
 movl %fs:8(%si),%edx
 movl %edx,api_box+16
 movw $0x30,api_box
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz api_done
 movb $0x30,api_box+24
 jmp api_done

do_icmp_recv_prep:
 callw check_tok_req24
 jnz api_done
 movw %fs:16(%si),%ax
 addw %fs:12(%si),%ax
 jc api_badarg
 movw $0,%fs:18(%si)
 movb $0x86,api_box+24
 jmp api_done

check_tok_req24:
 movw $0xfc,api_box
 calll api_dispatch
 testw %ax,%ax
 jz chk_req_size
 movw %ax,api_ret_ax
 movb $0,api_box+24
 retw
chk_req_size:
 cmpw $0xffe8,%si
 ja chk_badarg
 cmpw $24,%fs:(%si)
 jne chk_badarg
 xorw %ax,%ax
 retw
chk_badarg:
 movw $0xff03,api_ret_ax
 movb $0,api_box+24
 xorw %ax,%ax
 incw %ax
 retw

api_badarg:
 movw $0xff03,api_ret_ax
 movb $0,api_box+24
 jmp api_done
api_unsup:
 movw $0xff01,api_ret_ax
 movb $0,api_box+24

api_done:
 popw %gs
 popw %fs
 popw %es
 popw %ds
 popal
 lssl %cs:api_sp,%esp
 cmpb $0,%cs:api_box+24
 je api_ret_plain
 cmpb $0x80,%cs:api_box+24
 jae api_pump_phase
 movb %cs:api_box+24,%al
 movb $0,%cs:api_box+24
 jmp service

api_ret_plain:
 movw %cs:api_ret_ax,%ax
 movw %cs:api_ret_bx,%bx
 movw %cs:api_ret_cx,%cx
 iretw

api_pump_phase:
 movw $0xd7f1,%ax
 int $0x2f
 cli
 movw %ss,%cs:api_ss
 movl %esp,%cs:api_sp
 movw %cs,%cs:api_seg
 movw %cs:api_seg,%ss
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
 movw $0,api_ret_ax
 movb $0,api_box+25
 movb api_box+24,%dl
 movb $0,api_box+24
 movzbw %dl,%ax
 movw %ax,api_box
 cmpb $0x81,%dl
 je finish_conn
 cmpb $0x82,%dl
 je finish_tcp_send
 cmpb $0x83,%dl
 je finish_tcp_recv
 cmpb $0x84,%dl
 je finish_tcp_close
 cmpb $0x85,%dl
 je finish_tcp_accept
 cmpb $0x86,%dl
 je finish_icmp_recv
 jmp finish_done

finish_conn:
 movw %fs:6(%si),%ax
 movw %ax,api_box+8
 movl %fs:8(%si),%eax
 movl %eax,api_box+16
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz finish_done
 movw api_box+6,%ax
 movw %ax,api_ret_cx
 jmp finish_done

finish_tcp_send:
 movw %fs:16(%si),%ax
 movw %ax,api_box+6
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz finish_done
 movw api_box+6,%dx
 movw %dx,%fs:18(%si)
 movw api_box+10,%cx
 movw api_box+8,%di
 pushw %ds
 pushw %si
 ldsw %fs:12(%si),%si
 rep movsb
 movw %dx,%cx
 subw %cs:api_box+10,%cx
 jz send_copied
 movw %cs:api_box+12,%di
 rep movsb
send_copied:
 popw %si
 popw %ds
 movw $0x88,api_box
 calll api_dispatch
 movb $1,api_box+25
 jmp finish_done

finish_tcp_recv:
 movw %fs:16(%si),%ax
 movw %ax,api_box+6
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz finish_done
 movw api_box+6,%dx
 movw %dx,%fs:18(%si)
 movw api_box+10,%cx
 lesw %fs:12(%si),%di
 pushw %si
 movw api_box+8,%si
 rep movsb
 movw %dx,%cx
 subw api_box+10,%cx
 jz recv_copied
 movw api_box+12,%si
 rep movsb
recv_copied:
 popw %si
 pushw %cs
 popw %es
 movw %dx,api_box+6
 movw $0x89,api_box
 calll api_dispatch
 movb $1,api_box+25
 jmp finish_done

finish_tcp_close:
 calll api_dispatch
 movw %ax,api_ret_ax
 jmp finish_done

finish_tcp_accept:
 calll api_dispatch
 movw %ax,api_ret_ax
 testw %ax,%ax
 jnz finish_done
 movw api_box+6,%ax
 movw %ax,api_ret_cx
 movw api_box+8,%ax
 movw %ax,%fs:6(%si)
 movl api_box+16,%eax
 movl %eax,%fs:8(%si)
 jmp finish_done

finish_icmp_recv:
 movw %fs:16(%si),%ax
 movw %ax,api_box+8
 calll api_dispatch
 movw %ax,api_ret_ax
 cmpw $0xff08,%ax
 je icmp_write_len
 testw %ax,%ax
 jnz finish_done
 movw api_box+6,%cx
 movw %cx,%fs:18(%si)
 movw api_box+8,%dx
 movw %dx,%fs:4(%si)
 movw api_box+10,%dx
 movw %dx,%fs:6(%si)
 movl api_box+16,%edx
 movl %edx,%fs:8(%si)
 testw %cx,%cx
 jz icmp_do_pop
 lesw %fs:12(%si),%di
 movw $api_box+28,%si
 rep movsb
 pushw %cs
 popw %es
icmp_do_pop:
 movw $0x8a,api_box
 calll api_dispatch
 jmp finish_done
icmp_write_len:
 movw api_box+6,%ax
 movw %ax,%fs:18(%si)

finish_done:
 popw %gs
 popw %fs
 popw %es
 popw %ds
 popal
 lssl %cs:api_sp,%esp
 cmpb $0,%cs:api_box+25
 je api_ret_plain
 movb $0,%cs:api_box+25
 movw $0xd7f1,%ax
 int $0x2f
 jmp api_ret_plain

# Legal nested nonblocking D713 during deferred callback (already on FNSTACK stack).
nested_udp_recv:
 pushw %ds
 pushw %es
 pushw %fs
 pushw %gs
 pushl %ebx
 pushl %ecx
 pushl %edx
 pushl %esi
 pushl %edi
 pushl %ebp
 pushw %ds
 popw %fs
 pushw %cs
 popw %ds
 pushw %cs
 popw %es
 cld
 # Save 28-byte api_box header (7 dwords) so callbacks remain reentrant.
 pushl api_box
 pushl api_box+4
 pushl api_box+8
 pushl api_box+12
 pushl api_box+16
 pushl api_box+20
 pushl api_box+24
 cmpw %bx,cb_owner
 jne nested_badhandle
 cmpw %cx,cb_handle
 jne nested_badhandle
 cmpw $0xffe8,%si
 ja nested_badarg
 cmpw $24,%fs:(%si)
 jne nested_badarg
 cmpw $0,%fs:2(%si)
 jne nested_unsup
 movw %fs:16(%si),%ax
 addw %fs:12(%si),%ax
 jc nested_badarg
 movw $0,%fs:18(%si)
 movb $0,permission
 movw $0x13,api_box
 movw %bx,api_box+2
 movw %cx,api_box+4
 movw %fs:16(%si),%ax
 movw %ax,api_box+8
 calll api_dispatch
 movw %ax,nested_ret_ax
 cmpw $0xff08,%ax
 je nested_short
 testw %ax,%ax
 jnz nested_out
 movw api_box+6,%cx
 movw %cx,%fs:18(%si)
 movw api_box+8,%dx
 movw %dx,%fs:6(%si)
 movl api_box+16,%edx
 movl %edx,%fs:8(%si)
 lesw %fs:12(%si),%di
 movw api_box+12,%si
 rep movsb
 pushw %cs
 popw %es
 movw $0x14,api_box
 calll api_dispatch
 jmp nested_out
nested_short:
 movw api_box+6,%ax
 movw %ax,%fs:18(%si)
 jmp nested_out
nested_badhandle:
 movw $0xff04,nested_ret_ax
 jmp nested_out
nested_badarg:
 movw $0xff03,nested_ret_ax
 jmp nested_out
nested_unsup:
 movw $0xff01,nested_ret_ax
nested_out:
 popl api_box+24
 popl api_box+20
 popl api_box+16
 popl api_box+12
 popl api_box+8
 popl api_box+4
 popl api_box
 popl %ebp
 popl %edi
 popl %esi
 popl %edx
 popl %ecx
 popl %ebx
 popw %gs
 popw %fs
 popw %es
 popw %ds
 movw %cs:nested_ret_ax,%ax
 iretw

busy_error:
 movw $0xff02,%ax
 iretw
unsupported:
 movw $0xff01,%ax
 iretw

idle:
 pushfw
 cmpb $0,%cs:idle_flag_asm
 je idle_chain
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
 pushl api_box
 pushl api_box+4
 pushl api_box+8
 pushl api_box+12
 pushl api_box+16
 pushl api_box+20
 pushl api_box+24
 movw $0xfd,api_box
 calll api_dispatch
notify_loop:
 movw $0xfe,api_box
 calll api_dispatch
 testl %eax,%eax
 jz notified
 movw api_box+6,%bx
 movw %bx,cb_owner
 movw api_box+8,%cx
 movw %cx,cb_handle
 movw api_box+10,%ax
 movw %ax,cb_target
 movw api_box+12,%ax
 movw %ax,cb_target+2
 movb $1,permission
 lcallw *cb_target
 movb $0,%cs:permission
 cmpb $0,%cs:ticking
 jne notified
 jmp notify_loop
notified:
 popl api_box+24
 popl api_box+20
 popl api_box+16
 popl api_box+12
 popl api_box+8
 popl api_box+4
 popl api_box
 retw

.balign 4
oldidle: .long 0
api_sp: .long 0
api_ss: .word 0
api_seg: .word 0
api_ret_ax: .word 0
api_ret_bx: .word 0
api_ret_cx: .word 0
nested_ret_ax: .word 0
permission: .byte 0
.balign 2
cb_owner: .word 0
cb_handle: .word 0
cb_target: .long 0

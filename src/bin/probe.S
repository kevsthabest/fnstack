# Standalone RC8 bench client. Public INT 2Fh API only.
.section .start,"ax"
.code16
.global _start,reply
_start:
 cld
 movzwl %sp,%esp
 andw $-16,%sp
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
 andw $9,%bx
 cmpw $9,%bx
 jne fail
 movw $2,%cx
 movw $0xd702,%ax
 int $0x2f
 testw %ax,%ax
 jnz fail
 movw $request,%si
 movw %ds,14(%si)
 movw $0xd720,%ax
 int $0x2f
 testw %ax,%ax
 jnz unregister
 movw %sp,checkpoint
 movw $banner,%di
 callw expect
 # Dedicated disposable bench key, never a production profile.
 pushw %bx
 pushw %cx
 movw $keyfile,%dx
 movw $0x3d00,%ax
 int $0x21
 jc file_error
 movw %ax,%bx
 movw $key,%dx
 movw $33,%cx
 movb $0x3f,%ah
 int $0x21
 pushfw
 pushw %ax
 movb $0x3e,%ah
 int $0x21
 popw %ax
 popfw
 jc file_error
 cmpw $32,%ax
 jne file_error
 popw %cx
 popw %bx
 movw $key,%di
check_hex:
 movb (%di),%al
 cmpb $48,%al
 jb finish
 cmpb $57,%al
 jbe digit
 orb $32,%al
 cmpb $97,%al
 jb finish
 cmpb $102,%al
 ja finish
digit:
 incw %di
 cmpw $key+32,%di
 jb check_hex
 movw $auth,%di
 movw $44,%dx
 callw send
 movw $accepted,%di
 callw expect
 movw $pwd,%di
 movw $5,%dx
 callw send
 movw $root,%di
 callw expect
 movw $health,%di
 movw $8,%dx
 callw send
 callw line
 cmpw $125,%bp
 jne finish
 pushw %bx
 pushw %cx
 pushw %si
 subw $10,%sp
 calll validate_reply
 addw $10,%sp
 popw %si
 popw %cx
 popw %bx
 testl %eax,%eax
 jz finish
 movb $0,result
 jmp finish
file_error:
 popw %cx
 popw %bx
finish:
 movw checkpoint,%sp
 movw $0xd723,%ax
 int $0x2f
 testw %ax,%ax
 jz unregister
 movb $1,result
unregister:
 movw $0xd703,%ax
 int $0x2f
 testw %ax,%ax
 jnz fail
 cmpb $0,result
 jne fail
 movw $reply,%dx
 jmp print
fail:
 movb $1,result
 movw $error,%dx
print:
 pushw %ds
 popw %es
 cld
 movw $key,%di
 movw $32,%cx
 xorw %ax,%ax
 rep stosb
 movb $9,%ah
 int $0x21
 movb result,%al
 movb $0x4c,%ah
 int $0x21
send:
 movw %di,12(%si)
 movw %dx,16(%si)
 movw $0xd721,%ax
 int $0x2f
 testw %ax,%ax
 jnz finish
 movw 18(%si),%ax
 testw %ax,%ax
 jz finish
 addw %ax,%di
 subw %ax,%dx
 jnz send
 retw
expect:
 callw line
 pushw %ds
 popw %es
 pushw %cx
 pushw %si
 movw $reply,%si
 movw %bp,%cx
 cld
 repe cmpsb
 popw %si
 popw %cx
 jne finish
 cmpb $0,(%di)
 jne finish
 retw
# Read exactly one bounded CRLF response, even across short reads.
line:
 xorw %bp,%bp
next:
 movw $reply,%ax
 addw %bp,%ax
 movw %ax,12(%si)
 movw $125,%ax
 subw %bp,%ax
 jz finish
 movw %ax,16(%si)
 movw $0xd722,%ax
 int $0x2f
 testw %ax,%ax
 jnz finish
 movw 18(%si),%ax
 testw %ax,%ax
 jz finish
 addw %ax,%bp
 cmpb $10,%ds:reply-1(%bp)
 jne next
 retw
.data
checkpoint: .word 0
result: .byte 1
error: .ascii "RC8 probe failed.\r\n$"
banner: .asciz "220 AGENTD 1.0.0-rc.8 WiFi ready\r\n"
accepted: .asciz "200 Accepted\r\n"
pwd: .ascii "PWD\r\n"
root: .asciz "200 C:\\FNETRC8\\DATA\\\r\n"
health: .ascii "HEALTH\r\n"
keyfile: .asciz "FNTEST.KEY"
auth: .ascii "AUTH test "
key: .space 32
.ascii "\r\n"
reply: .space 125
.byte 36
.ascii "FNPROBE1"
request: .word 24,180,0,8023
peer: .byte 192,0,2,1
.space 12

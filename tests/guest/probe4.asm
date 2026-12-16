; PROBE4.COM - replicate FNBENCH install step-for-step, checkpoint after each.
org 100h
bits 16

start:
    ; presence query (FNBENCH order)
    mov ax, 0x352f
    int 0x21
    mov ax, es
    or ax, bx
    jz badA
    mov ax, 0xd700
    int 0x2f
    test al, al
    jnz badA
    mov dl, 'A'
    call checkpoint

    ; signature check
    cmp byte [0x80], 0
    jne badB
    mov ax, 0x3560
    int 0x21
    lea di, [bx+3]
    mov si, signature
    mov cx, 8
    repe cmpsb
    jne badB
    mov dl, 'B'
    call checkpoint

    ; acquire ARP
    mov si, arp_type
    call acquire
    jc badC
    mov [handles], ax
    mov dl, 'C'
    call checkpoint

    ; acquire IPv4
    mov si, ip_type
    call acquire
    jc badD
    mov [handles+2], ax
    mov dl, 'D'
    call checkpoint

    ; get_address
    push ds
    pop es
    mov di, mac
    mov cx, 6
    mov bx, [handles]
    mov ax, 0x0600
    push ds
    int 0x60
    pop ds
    jc badE
    cmp cx, 6
    jne badE
    test byte [mac], 1
    jnz badE
    mov eax, [mac]
    or ax, [mac+4]
    test eax, eax
    jz badE
    mov dl, 'E'
    call checkpoint

    ; environment free
    mov ax, [0x2c]
    test ax, ax
    jz .noenv
    mov es, ax
    mov ah, 0x49
    int 0x21
    jc badF
    mov word [0x2c], 0
.noenv:
    mov dl, 'F'
    call checkpoint

    ; hooks: get/set INT 28, INT 1C, INT 2F (dummy handlers, then exit without TSR)
    mov ax, 0x3528
    int 0x21
    mov ax, es
    or ax, bx
    jz .noidle
    mov dx, idle
    mov ax, 0x2528
    int 0x21
.noidle:
    mov ax, 0x351c
    int 0x21
    mov ax, es
    or ax, bx
    jz .notick
    mov dx, tick
    mov ax, 0x251c
    int 0x21
.notick:
    mov dx, mux
    mov ax, 0x252f
    int 0x21
    mov dl, 'G'
    call checkpoint

    mov dx, msg_ok
    mov ah, 9
    int 0x21
    mov ax, 0x4c00
    int 0x21

badA: mov dl, 'a'
    jmp fail
badB: mov dl, 'b'
    jmp fail
badC: mov dl, 'c'
    jmp fail
badD: mov dl, 'd'
    jmp fail
badE: mov dl, 'e'
    jmp fail
badF: mov dl, 'f'
    jmp fail
fail:
    push dx
    mov dx, msg_fail
    mov ah, 9
    int 0x21
    pop dx
    mov ah, 2
    int 0x21
    call crlf
    mov ax, 0x4c01
    int 0x21

checkpoint:
    push dx
    mov dx, msg_chk
    mov ah, 9
    int 0x21
    pop dx
    mov ah, 2
    int 0x21
    call crlf
    ret

acquire:
    push cs
    pop es
    mov di, receiver
    mov ax, 0x0201
    mov bx, 0xffff
    mov cx, 2
    xor dx, dx
    push ds
    push es
    int 0x60
    pop es
    pop ds
    cld
    ret

receiver:
    cmp ax, 0
    jne .done
    xor di, di
    xor ax, ax
    mov es, ax
.done:
    retf

idle:
    iret
tick:
    iret
mux:
    iret

signature: db 'PKT DRVR'
arp_type: db 8, 6
ip_type:  db 8, 0
msg_chk:  db 'CHK $'
msg_fail: db 'FAIL $'
msg_ok:   db 'ALL OK', 13, 10, '$'
msg_crlf: db 13, 10, '$'
handles: dw 0, 0
mac: times 6 db 0

crlf:
    mov dx, msg_crlf
    mov ah, 9
    int 0x21
    ret

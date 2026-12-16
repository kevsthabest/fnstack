; PROBE5.COM - dump the PSP command tail.
org 100h
bits 16
start:
    mov dx, msg_len
    mov ah, 9
    int 0x21
    mov al, [0x80]
    call print_hex8
    call crlf
    mov dx, msg_tail
    mov ah, 9
    int 0x21
    mov cl, [0x80]
    xor ch, ch
    mov si, 0x81
.t:
    test cx, cx
    jz .done
    lodsb
    mov dl, al
    mov ah, 2
    int 0x21
    loop .t
.done:
    call crlf
    mov ax, 0x4c00
    int 0x21
print_hex8:
    push ax
    push ax
    shr al, 4
    call .nib
    pop ax
    and al, 0x0f
    call .nib
    pop ax
    ret
.nib:
    add al, '0'
    cmp al, '9'
    jbe .ok
    add al, 7
.ok:
    mov dl, al
    mov ah, 2
    int 0x21
    ret
crlf:
    mov dx, msg_crlf
    mov ah, 9
    int 0x21
    ret
msg_len:  db 'TAILLEN=$'
msg_tail: db 'TAIL=[$'
msg_crlf: db 13, 10, '$'

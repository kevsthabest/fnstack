; LAUNCH.COM - EXEC FNBENCH.COM with an exactly-formed command tail.
; FreeCOM gives children a tail of " " (length 1) for a bare invocation,
; and FNBENCH's install/status paths demand length 0. This launcher uses
; INT 21h AH=4Bh with its own parameter block: no arg -> tail length 0,
; arg "T" -> tail " /T" (length 3), matching what FNBENCH's /T path expects.
org 100h
bits 16

start:
    ; shrink own memory so the child has room
    mov bx, 0x1000
    mov ah, 0x4a
    int 0x21
    ; choose tail: default empty; own arg T -> " /T"
    mov word [tail_ptr], empty_tail
    cmp byte [0x80], 2
    jb .go
    cmp byte [0x82], 'T'
    je .t
    cmp byte [0x82], 't'
    jne .go
.t:
    mov word [tail_ptr], t_tail
.go:
    mov ax, ds
    mov [epb_env], word 0
    mov [epb_tail_seg], ax
    mov ax, [tail_ptr]
    mov [epb_tail_off], ax
    mov [epb_fcb1_seg], ds
    mov [epb_fcb1_off], word 0x5c
    mov [epb_fcb2_seg], ds
    mov [epb_fcb2_off], word 0x6c
    mov dx, progname
    mov bx, epb
    mov ax, 0x4b00
    int 0x21
    jc .err
    mov ah, 0x4d
    int 0x21
    mov ah, 0x4c
    int 0x21
.err:
    mov dx, msg_err
    mov ah, 9
    int 0x21
    mov ax, 0x4c02
    int 0x21

progname: db 'FNBENCH.COM', 0
empty_tail: db 0, 13
t_tail: db 3, ' /T', 13
msg_err: db 'LAUNCH EXEC FAILED', 13, 10, '$'
tail_ptr: dw 0
epb:
epb_env: dw 0
epb_tail_off: dw 0
epb_tail_seg: dw 0
epb_fcb1_off: dw 0
epb_fcb1_seg: dw 0
epb_fcb2_off: dw 0
epb_fcb2_seg: dw 0

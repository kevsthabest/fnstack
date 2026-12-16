; WAIT2.COM - diagnostic pump: INT 28h + FNSTACK poll service (INT 2Fh D7F1)
; for ~75 BIOS seconds, then exit. Distinguishes idle-service context from
; frame acceptance: if FNT1 fills under this pump, the frames and the
; monitor are fine and only INT 28h servicing differs.
        org 100h
        push ds
        xor ax, ax
        mov ds, ax
        mov ax, [046Ch]
        pop ds
        mov bx, ax
loop1:
        int 28h
        mov ax, 0D7F1h         ; FNSTACK poll service
        int 2Fh
        push ds
        xor ax, ax
        mov ds, ax
        mov ax, [046Ch]
        pop ds
        mov cx, ax
        sub cx, bx
        cmp cx, 1365
        jb loop1
        mov ax, 4C00h
        int 21h

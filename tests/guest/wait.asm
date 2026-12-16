; WAIT.COM - idle-wait ~75 BIOS seconds pumping INT 28h (DOS idle), then exit.
; Gives FNSTACK poll opportunities exactly like a DOS prompt idle loop.
        org 100h
        push ds
        xor ax, ax
        mov ds, ax
        mov ax, [046Ch]        ; BIOS tick low word
        pop ds
        mov bx, ax
wait_loop:
        int 28h                ; DOS idle: FNSTACK services RX here
        push ds
        xor ax, ax
        mov ds, ax
        mov ax, [046Ch]
        pop ds
        mov cx, ax
        sub cx, bx
        cmp cx, 1365           ; 75 s * 18.2 ticks/s
        jb wait_loop
        mov ax, 4C00h
        int 21h

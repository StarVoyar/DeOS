.global domi_switch_stack
domi_switch_stack:
    mov rsp, rcx
    and rsp, -16
    sub rsp, 40
    mov qword ptr [rsp], 0
    mov rcx, rdx
    cld
    jmp domi_kernel_main

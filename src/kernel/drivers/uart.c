typedef unsigned char u8;
typedef unsigned short u16;
typedef unsigned int u32;

void domi_x86_out8(u16 port, u8 value) {
    __asm__ volatile("outb %0, %1" : : "a"(value), "Nd"(port));
}

static inline u8 domi_x86_in8(u16 port) {
    u8 value;
    __asm__ volatile("inb %1, %0" : "=a"(value) : "Nd"(port));
    return value;
}

enum {
    COM1 = 0x3f8,
    DATA = COM1,
    INTERRUPT_ENABLE = COM1 + 1,
    FIFO_CONTROL = COM1 + 2,
    LINE_CONTROL = COM1 + 3,
    MODEM_CONTROL = COM1 + 4,
    LINE_STATUS = COM1 + 5,
    LINE_STATUS_DATA_READY = 0x01,
    LINE_STATUS_TRANSMITTER_EMPTY = 0x20,
};

void domi_uart_initialize(void) {
    domi_x86_out8(INTERRUPT_ENABLE, 0x00);
    domi_x86_out8(LINE_CONTROL, 0x80);
    domi_x86_out8(DATA, 0x01);
    domi_x86_out8(INTERRUPT_ENABLE, 0x00);
    domi_x86_out8(LINE_CONTROL, 0x03);
    domi_x86_out8(FIFO_CONTROL, 0xc7);
    domi_x86_out8(MODEM_CONTROL, 0x0b);
}

int domi_uart_write_byte(u8 value) {
    for (u32 wait = 0; wait < 1000000; ++wait) {
        if ((domi_x86_in8(LINE_STATUS) & LINE_STATUS_TRANSMITTER_EMPTY) != 0) {
            domi_x86_out8(DATA, value);
            return 1;
        }
    }

    return 0;
}

int domi_uart_try_read(void) {
    if ((domi_x86_in8(LINE_STATUS) & LINE_STATUS_DATA_READY) == 0) {
        return -1;
    }

    return (int)domi_x86_in8(DATA);
}

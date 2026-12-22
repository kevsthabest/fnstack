/*
 * FNSTACK v2.0 C SDK Header (INT 2Fh AH=D7h)
 * Compatible with v1 (DX=0100h) and v2 (capabilities BX=03FFh) resident stacks.
 * Target compilers: DJGPP (GCC/i386 DPMI via __dpmi_int) and Open Watcom (16-bit real mode).
 */
#ifndef FNSTACK_H
#define FNSTACK_H

#include <stdint.h>

#define FNSTACK_MUX_ID          0xD7u
#define FNSTACK_SIG_AX          0xD7FFu
#define FNSTACK_SIG_BX          0x4E46u /* "NF" */
#define FNSTACK_SIG_CX          0x5453u /* "TS" */
#define FNSTACK_ABI_VER         0x0100u

/* Capabilities returned in BX by D701 */
#define FNSTACK_CAP_REGISTER    0x0001u
#define FNSTACK_CAP_UDP         0x0002u
#define FNSTACK_CAP_CALLBACK    0x0004u
#define FNSTACK_CAP_TCP         0x0008u
#define FNSTACK_CAP_ROUTING     0x0010u
#define FNSTACK_CAP_UDP_EXT     0x0020u
#define FNSTACK_CAP_TCP_SERVER  0x0040u
#define FNSTACK_CAP_ICMP        0x0080u
#define FNSTACK_CAP_TCP_PIPE    0x0100u
#define FNSTACK_CAP_STATS       0x0200u
#define FNSTACK_CAP_V2_ALL      0x03FFu

/* Functions (AX = 0xD700 | fn) */
#define FNSTACK_FN_QUERY        0xD700u
#define FNSTACK_FN_CAPS         0xD701u
#define FNSTACK_FN_REGISTER     0xD702u
#define FNSTACK_FN_UNREGISTER   0xD703u
#define FNSTACK_FN_STATUS       0xD704u
#define FNSTACK_FN_GET_CONFIG   0xD705u
#define FNSTACK_FN_SET_CONFIG   0xD706u
#define FNSTACK_FN_GET_STATS    0xD707u

#define FNSTACK_FN_UDP_OPEN     0xD710u
#define FNSTACK_FN_UDP_CLOSE    0xD711u
#define FNSTACK_FN_UDP_SEND     0xD712u
#define FNSTACK_FN_UDP_RECV     0xD713u

#define FNSTACK_FN_TCP_CONNECT  0xD720u
#define FNSTACK_FN_TCP_SEND     0xD721u
#define FNSTACK_FN_TCP_RECV     0xD722u
#define FNSTACK_FN_TCP_CLOSE    0xD723u
#define FNSTACK_FN_TCP_LISTEN   0xD724u
#define FNSTACK_FN_TCP_ACCEPT   0xD725u
#define FNSTACK_FN_TCP_ABORT    0xD726u
#define FNSTACK_FN_TCP_INFO     0xD727u

#define FNSTACK_FN_ICMP_SEND    0xD730u
#define FNSTACK_FN_ICMP_RECV    0xD731u

/* Error codes */
#define FNSTACK_OK              0x0000u
#define FNSTACK_ERR_UNSUPPORTED 0xFF01u
#define FNSTACK_ERR_BUSY        0xFF02u
#define FNSTACK_ERR_BADARG      0xFF03u
#define FNSTACK_ERR_BADHANDLE   0xFF04u
#define FNSTACK_ERR_EXHAUSTED   0xFF05u
#define FNSTACK_ERR_WOULDBLOCK  0xFF06u
#define FNSTACK_ERR_TIMEOUT     0xFF07u
#define FNSTACK_ERR_SHORTBUF    0xFF08u
#define FNSTACK_ERR_CLOSED      0xFF09u
#define FNSTACK_ERR_LINK        0xFF0Au
#define FNSTACK_ERR_DUPLICATE   0xFF0Bu

/* Consumer IDs */
#define FNSTACK_CONSUMER_DYN    0u
#define FNSTACK_CONSUMER_FNIPX  1u
#define FNSTACK_CONSUMER_FNDRV  2u

/* TCP stream states returned in req.local_port by D727 */
#define FNSTACK_TCP_CONNECTING  0u
#define FNSTACK_TCP_OPEN        1u
#define FNSTACK_TCP_PEER_EOF    2u
#define FNSTACK_TCP_CLOSED      3u
#define FNSTACK_TCP_FAILED      4u

#if defined(__GNUC__)
#define FNSTACK_PACKED __attribute__((packed))
#else
#define FNSTACK_PACKED
#pragma pack(push, 1)
#endif

typedef struct FNSTACK_PACKED {
    uint16_t size;        /* 24 */
    uint16_t timeout;     /* BIOS ticks (0..32767) */
    uint16_t local_port;  /* or ICMP id (D730/D731) or TCP state (D727) */
    uint16_t peer_port;   /* or ICMP seq (D730/D731) */
    uint8_t  ip[4];       /* network-order IPv4 */
    uint16_t buf_off;     /* far data pointer offset */
    uint16_t buf_seg;     /* far data pointer segment */
    uint16_t len;         /* capacity / input length / RX avail (D727) */
    uint16_t actual;      /* actual / required length / TX free (D727) */
    uint16_t cb_off;      /* far UDP callback offset */
    uint16_t cb_seg;      /* far UDP callback segment */
} fnstack_req_t;

typedef struct FNSTACK_PACKED {
    uint16_t size;        /* 36 */
    uint16_t flags;       /* SET: bit0=gratuitous ARP; GET: bit0=configured, bit1=DHCP mode */
    uint8_t  local_ip[4];
    uint8_t  netmask[4];
    uint8_t  gateway[4];
    uint8_t  dns1[4];
    uint8_t  dns2[4];
    uint8_t  peer_ip[4];
    uint8_t  mac[6];      /* read-only */
    uint16_t mtu;         /* read-only (1500) */
} fnstack_config_t;

typedef struct FNSTACK_PACKED {
    uint16_t size;        /* 32 */
    uint16_t active_mask; /* b0..3 UDP, b4..7 TCP, b8..9 listeners, b10 ICMP reply */
    uint32_t rx_frames;
    uint32_t tx_frames;
    uint32_t rx_drops;
    uint32_t udp_drops;
    uint32_t tcp_retrans;
    uint32_t arp_hits;
    uint32_t arp_misses;
} fnstack_stats_t;

#if !defined(__GNUC__)
#pragma pack(pop)
#endif

#if defined(__WATCOMC__) && !defined(__386__)
static uint16_t fnstack_call(uint16_t fn, uint16_t *bx, uint16_t *cx,
                             uint16_t ds_seg, uint16_t si_off) {
    uint16_t out_ax, out_bx, out_cx;
    uint16_t in_bx = bx ? *bx : 0;
    uint16_t in_cx = cx ? *cx : 0;
    __asm {
        push ds
        mov ax, fn
        mov bx, in_bx
        mov cx, in_cx
        mov si, si_off
        mov ds, ds_seg
        int 2Fh
        pop ds
        mov out_ax, ax
        mov out_bx, bx
        mov out_cx, cx
    }
    if (bx) *bx = out_bx;
    if (cx) *cx = out_cx;
    return out_ax;
}
#elif defined(__DJGPP__)
#include <dpmi.h>
static inline uint16_t fnstack_dpmi_call(uint16_t ax, uint16_t *bx, uint16_t *cx,
                                         uint16_t ds_seg, uint16_t si_off) {
    __dpmi_regs r;
    r.x.ax = ax;
    r.x.bx = bx ? *bx : 0;
    r.x.cx = cx ? *cx : 0;
    r.x.ds = ds_seg;
    r.x.si = si_off;
    __dpmi_int(0x2F, &r);
    if (bx) *bx = r.x.bx;
    if (cx) *cx = r.x.cx;
    return r.x.ax;
}
#endif

#endif /* FNSTACK_H */

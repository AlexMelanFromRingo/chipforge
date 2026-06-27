/* chipforge own MIT ESP8266 (Xtensa LX106) flasher stub — iteration 1.
 *
 * Scope: OHAI greeting, SYNC, READ_FLASH (0xD2) streaming with a trailing
 * MD5, and SPI_FLASH_MD5 (0x13). Uses ESP8266 ROM functions (addresses are
 * facts from eagle.rom.addr.v6.ld) so this file stays small. MIT-licensed;
 * contains no GPL code.
 *
 * Built by build.sh into stub/esp8266.json (entry/text/data), the same format
 * chipforge-esp-stub-gpl uses, so chipforge_esp::upload_stub loads it unchanged.
 */
#include <stdint.h>

/* ---- ESP8266 ROM functions (verified addresses, from eagle.rom.addr / the
 * public esptool rom_8266.ld; identical to what the working GPL stub calls) ---- */
typedef int (*SPIRead_t)(uint32_t addr, void *dst, uint32_t size);
#define SPIRead ((SPIRead_t)0x40004b1c)
typedef void (*uart_tx_t)(uint32_t c);
#define uart_tx_one_char ((uart_tx_t)0x40003b30)
typedef int (*uart_rx_block_t)(void);
#define uart_rx_one_char_block ((uart_rx_block_t)0x40003b64)
/* SPI flash bring-up — the host's flash-id / SPIRead drive the SPI peripheral,
 * which must be selected and attached first (esptool's stub does this on boot). */
typedef void (*void_fn_t)(void);
#define SelectSpiFunction ((void_fn_t)0x40003f58)
#define spi_flash_attach  ((void_fn_t)0x40004644)

/* ---- command opcodes ---- */
#define OP_SYNC          0x08
#define OP_WRITE_REG     0x09
#define OP_READ_REG      0x0A
#define OP_SPI_FLASH_MD5 0x13
#define OP_READ_FLASH    0xD2

/* ---- SLIP ---- */
#define SLIP_END 0xC0
#define SLIP_ESC 0xDB
#define SLIP_ESC_END 0xDC
#define SLIP_ESC_ESC 0xDD

static void tx(uint8_t b) { uart_tx_one_char(b); }
static uint8_t rx(void) { return (uint8_t)uart_rx_one_char_block(); }

/* SLIP-encode one byte */
static void slip_tx_byte(uint8_t b) {
    if (b == SLIP_END) { tx(SLIP_ESC); tx(SLIP_ESC_END); }
    else if (b == SLIP_ESC) { tx(SLIP_ESC); tx(SLIP_ESC_ESC); }
    else { tx(b); }
}
/* Send a full SLIP frame from a buffer */
static void slip_frame(const uint8_t *buf, uint32_t len) {
    tx(SLIP_END);
    for (uint32_t i = 0; i < len; i++) slip_tx_byte(buf[i]);
    tx(SLIP_END);
}

/* Read one SLIP frame into buf (max cap); returns length (0 on overflow/empty). */
static uint32_t slip_read(uint8_t *buf, uint32_t cap) {
    /* wait for frame start */
    for (;;) { if (rx() == SLIP_END) break; }
    uint32_t n = 0;
    for (;;) {
        uint8_t b = rx();
        if (b == SLIP_END) {
            if (n == 0) continue;       /* empty frame -> keep reading */
            return n;
        }
        if (b == SLIP_ESC) {
            uint8_t e = rx();
            b = (e == SLIP_ESC_END) ? SLIP_END : (e == SLIP_ESC_ESC) ? SLIP_ESC : e;
        }
        if (n < cap) buf[n++] = b; else return 0;
    }
}

/* ---- response builders ---- */
/* Status-only response: dir=01, op, size=2, value=0, status=0, err=0 */
static void send_status(uint8_t op) {
    uint8_t r[10] = {0x01, op, 0x02, 0x00, 0,0,0,0, 0x00, 0x00};
    slip_frame(r, 10);
}
/* Value response: dir=01, op, size=2, value=val, status=0, err=0 (for READ_REG) */
static void send_value(uint8_t op, uint32_t val) {
    uint8_t r[10] = {0x01, op, 0x02, 0x00,
                     (uint8_t)val, (uint8_t)(val >> 8), (uint8_t)(val >> 16), (uint8_t)(val >> 24),
                     0x00, 0x00};
    slip_frame(r, 10);
}
/* Data response: dir=01, op, size=len+2, value=0, data, status=0, err=0 */
static void send_data(uint8_t op, const uint8_t *data, uint32_t len) {
    uint8_t hdr[8];
    uint16_t size = (uint16_t)(len + 2);
    hdr[0] = 0x01; hdr[1] = op; hdr[2] = size & 0xff; hdr[3] = size >> 8;
    hdr[4] = 0; hdr[5] = 0; hdr[6] = 0; hdr[7] = 0;
    /* manual framing so we can stream hdr + data + trailer in one frame */
    tx(SLIP_END);
    for (int i = 0; i < 8; i++) slip_tx_byte(hdr[i]);
    for (uint32_t i = 0; i < len; i++) slip_tx_byte(data[i]);
    slip_tx_byte(0x00); slip_tx_byte(0x00); /* status, err */
    tx(SLIP_END);
}

/* ---- MD5 (compact, MIT, RFC1321-equivalent) ---- */
typedef struct { uint32_t a, b, c, d; uint32_t len; uint8_t buf[64]; uint32_t n; } md5_t;
static uint32_t rol(uint32_t x, int c) { return (x << c) | (x >> (32 - c)); }
static const uint32_t MD5K[64] = {
0xd76aa478,0xe8c7b756,0x242070db,0xc1bdceee,0xf57c0faf,0x4787c62a,0xa8304613,0xfd469501,
0x698098d8,0x8b44f7af,0xffff5bb1,0x895cd7be,0x6b901122,0xfd987193,0xa679438e,0x49b40821,
0xf61e2562,0xc040b340,0x265e5a51,0xe9b6c7aa,0xd62f105d,0x02441453,0xd8a1e681,0xe7d3fbc8,
0x21e1cde6,0xc33707d6,0xf4d50d87,0x455a14ed,0xa9e3e905,0xfcefa3f8,0x676f02d9,0x8d2a4c8a,
0xfffa3942,0x8771f681,0x6d9d6122,0xfde5380c,0xa4beea44,0x4bdecfa9,0xf6bb4b60,0xbebfbc70,
0x289b7ec6,0xeaa127fa,0xd4ef3085,0x04881d05,0xd9d4d039,0xe6db99e5,0x1fa27cf8,0xc4ac5665,
0xf4292244,0x432aff97,0xab9423a7,0xfc93a039,0x655b59c3,0x8f0ccc92,0xffeff47d,0x85845dd1,
0x6fa87e4f,0xfe2ce6e0,0xa3014314,0x4e0811a1,0xf7537e82,0xbd3af235,0x2ad7d2bb,0xeb86d391};
static const uint8_t MD5S[64] = {
7,12,17,22,7,12,17,22,7,12,17,22,7,12,17,22,
5,9,14,20,5,9,14,20,5,9,14,20,5,9,14,20,
4,11,16,23,4,11,16,23,4,11,16,23,4,11,16,23,
6,10,15,21,6,10,15,21,6,10,15,21,6,10,15,21};
static void md5_init(md5_t *h) { h->a=0x67452301; h->b=0xefcdab89; h->c=0x98badcfe; h->d=0x10325476; h->len=0; h->n=0; }
static void md5_block(md5_t *h, const uint8_t *p) {
    uint32_t m[16];
    for (int i = 0; i < 16; i++)
        m[i] = (uint32_t)p[i*4] | ((uint32_t)p[i*4+1]<<8) | ((uint32_t)p[i*4+2]<<16) | ((uint32_t)p[i*4+3]<<24);
    uint32_t A=h->a,B=h->b,C=h->c,D=h->d;
    for (int i = 0; i < 64; i++) {
        uint32_t f; int g;
        if (i < 16) { f = (B & C) | (~B & D); g = i; }
        else if (i < 32) { f = (D & B) | (~D & C); g = (5*i+1) & 15; }
        else if (i < 48) { f = B ^ C ^ D; g = (3*i+5) & 15; }
        else { f = C ^ (B | ~D); g = (7*i) & 15; }
        uint32_t tmp = D; D = C; C = B;
        B = B + rol(A + f + MD5K[i] + m[g], MD5S[i]);
        A = tmp;
    }
    h->a+=A; h->b+=B; h->c+=C; h->d+=D;
}
static void md5_update(md5_t *h, const uint8_t *p, uint32_t len) {
    h->len += len;
    while (len) {
        uint32_t take = 64 - h->n; if (take > len) take = len;
        for (uint32_t i = 0; i < take; i++) h->buf[h->n+i] = p[i];
        h->n += take; p += take; len -= take;
        if (h->n == 64) { md5_block(h, h->buf); h->n = 0; }
    }
}
static void md5_final(md5_t *h, uint8_t out[16]) {
    uint32_t len = h->len;          /* byte count (flash <= 16MB fits in u32) */
    uint32_t lo = len << 3;         /* low 32 bits of bit-length */
    uint32_t hi = len >> 29;        /* high bits of bit-length */
    uint8_t pad = 0x80;
    md5_update(h, &pad, 1);
    uint8_t z = 0;
    while (h->n != 56) md5_update(h, &z, 1);
    uint8_t lb[8];
    lb[0] = lo; lb[1] = lo >> 8; lb[2] = lo >> 16; lb[3] = lo >> 24;
    lb[4] = hi; lb[5] = hi >> 8; lb[6] = hi >> 16; lb[7] = hi >> 24;
    md5_update(h, lb, 8);
    uint32_t v[4] = {h->a, h->b, h->c, h->d};
    for (int i = 0; i < 4; i++) { out[i*4]=v[i]; out[i*4+1]=v[i]>>8; out[i*4+2]=v[i]>>16; out[i*4+3]=v[i]>>24; }
}

/* ---- flash read buffer ---- */
#define PKT 0x1000
static uint8_t fbuf[PKT];

static uint32_t rd_u32(const uint8_t *p) {
    return (uint32_t)p[0] | ((uint32_t)p[1]<<8) | ((uint32_t)p[2]<<16) | ((uint32_t)p[3]<<24);
}

/* Handle READ_FLASH: data field = offset,size,packet,max_in_flight (each u32) */
static void do_read_flash(const uint8_t *data) {
    uint32_t off = rd_u32(data);
    uint32_t size = rd_u32(data + 4);
    send_status(OP_READ_FLASH);
    md5_t h; md5_init(&h);
    uint32_t sent = 0;
    while (sent < size) {
        uint32_t chunk = size - sent; if (chunk > PKT) chunk = PKT;
        uint32_t aligned = (chunk + 3) & ~3u;   /* SPIRead reads word multiples */
        SPIRead(off + sent, fbuf, aligned);
        slip_frame(fbuf, chunk);
        md5_update(&h, fbuf, chunk);
        sent += chunk;
        /* consume the host's 4-byte cumulative ACK (one SLIP frame) */
        uint8_t ack[8];
        slip_read(ack, sizeof ack);
    }
    uint8_t dig[16]; md5_final(&h, dig);
    slip_frame(dig, 16);
}

/* Handle SPI_FLASH_MD5: data field = addr,size,0,0 */
static void do_flash_md5(const uint8_t *data) {
    uint32_t off = rd_u32(data);
    uint32_t size = rd_u32(data + 4);
    md5_t h; md5_init(&h);
    uint32_t done = 0;
    while (done < size) {
        uint32_t chunk = size - done; if (chunk > PKT) chunk = PKT;
        uint32_t aligned = (chunk + 3) & ~3u;
        SPIRead(off + done, fbuf, aligned);
        md5_update(&h, fbuf, chunk);
        done += chunk;
    }
    uint8_t dig[16]; md5_final(&h, dig);
    send_data(OP_SPI_FLASH_MD5, dig, 16);
}

/* READ_REG: data = addr(u32) -> return *addr in the value field */
static void do_read_reg(const uint8_t *data) {
    uint32_t addr = rd_u32(data);
    uint32_t val = *(volatile uint32_t *)addr;
    send_value(OP_READ_REG, val);
}

/* WRITE_REG: data = addr,value,mask,delay (u32 each) -> *addr = (*addr&~mask)|(value&mask) */
static void do_write_reg(const uint8_t *data) {
    uint32_t addr = rd_u32(data);
    uint32_t value = rd_u32(data + 4);
    uint32_t mask = rd_u32(data + 8);
    volatile uint32_t *p = (volatile uint32_t *)addr;
    *p = (*p & ~mask) | (value & mask);
    send_status(OP_WRITE_REG);
}

static uint8_t cmd[64 + 16];

/* Entry wrapper (the ELF entry point). The ROM jumps here after MEM_END with the
 * download-mode stack already set in a1 — so we must NOT touch a1 (reusing our
 * own stack collides with the ROM's). We only set a0 to a ROM address so that a
 * 'return' from stub_main runs user code, then tail-jump into the C stub_main.
 * Adapted from the public esptool flasher-stub ESP8266 wrapper. */
__asm__(
    ".global stub_main_8266\n"
    ".literal_position\n"
    ".align 4\n"
    "stub_main_8266:\n"
    "  movi a0, 0x400010a8\n"
    "  j stub_main\n");

extern uint32_t _bss_start;
extern uint32_t _bss_end;

void stub_main(void) {
    /* Zero our .bss (fbuf/cmd/etc.) — the host loads only .text/.data. */
    for (uint32_t *p = &_bss_start; p < &_bss_end; p++) *p = 0;
    /* greet */
    static const uint8_t ohai[4] = {'O','H','A','I'};
    slip_frame(ohai, 4);
    /* Bring up SPI flash so flash-id (driven via SPI regs) and SPIRead work. */
    SelectSpiFunction();
    spi_flash_attach();
    for (;;) {
        uint32_t n = slip_read(cmd, sizeof cmd);
        if (n < 8) continue;
        uint8_t op = cmd[1];
        const uint8_t *payload = cmd + 8;
        if (op == OP_SYNC) send_status(OP_SYNC);
        else if (op == OP_READ_REG) do_read_reg(payload);
        else if (op == OP_WRITE_REG) do_write_reg(payload);
        else if (op == OP_READ_FLASH) do_read_flash(payload);
        else if (op == OP_SPI_FLASH_MD5) do_flash_md5(payload);
        else send_status(op);   /* unknown: ack so host doesn't hang */
    }
}

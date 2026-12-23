# native/common/enc

Pure, Z3-verified AArch64 (ARM64) and x86-64 typed instruction encoders shared across native
backends (`native/common/a64_isa`, `native/common/x64_isa`) to replace raw decimal instruction
literals with self-documenting, bounds-checked register/immediate builders.

## Permissions
- Only: `pure`

## Limits
- Wasm size: <= 8 KB
- Memory: <= 0 B
- Fuel: <= 50,000
- Overflow: checked

## Constants
- `A64_COND_EQ = 0`
- `A64_COND_NE = 1`
- `A64_COND_MI = 4`
- `A64_COND_LS = 9`
- `A64_COND_GE = 10`
- `A64_COND_LT = 11`
- `A64_COND_GT = 12`
- `A64_COND_LE = 13`
- `X64_RAX = 0`
- `X64_RCX = 1`
- `X64_RDX = 2`
- `X64_RBX = 3`
- `X64_RSP = 4`
- `X64_RBP = 5`
- `X64_RSI = 6`
- `X64_RDI = 7`
- `X64_CC_E = 132`
- `X64_CC_NE = 133`
- `X64_CC_L = 140`
- `X64_CC_GE = 141`
- `X64_CC_LE = 142`
- `X64_CC_G = 143`

## Behavior

### `a64_add_reg(rd: int, rn: int, rm: int) -> int`
Encodes 64-bit `add Xd, Xn, Xm`.
- Given `0 <= rd < 32 and 0 <= rn < 32 and 0 <= rm < 32`
- Returns `result >= 0`

| rd | rn | rm | result |
|---:|---:|---:|---:|
| 0 | 26 | 0 | 2332033856 |
| 0 | 1 | 0 | 2332033056 |

### `a64_add_imm(rd: int, rn: int, imm12: int) -> int`
Encodes 64-bit `add Xd, Xn, #imm12`.
- Given `0 <= rd < 32 and 0 <= rn < 32 and 0 <= imm12 < 4096`
- Returns `result >= 0`

| rd | rn | imm12 | result |
|---:|---:|---:|---:|
| 0 | 0 | 0 | 2432696320 |
| 0 | 0 | 1 | 2432697344 |
| 9 | 9 | 0 | 2432696617 |

### `a64_orr_reg(rd: int, rn: int, rm: int) -> int`
Encodes 64-bit `orr Xd, Xn, Xm`.
- Given `0 <= rd < 32 and 0 <= rn < 32 and 0 <= rm < 32`
- Returns `result >= 0`

| rd | rn | rm | result |
|---:|---:|---:|---:|
| 0 | 0 | 10 | 2852782080 |

### `a64_bic_reg(rd: int, rn: int, rm: int) -> int`
Encodes 64-bit `bic Xd, Xn, Xm`.
- Given `0 <= rd < 32 and 0 <= rn < 32 and 0 <= rm < 32`
- Returns `result >= 0`

| rd | rn | rm | result |
|---:|---:|---:|---:|
| 9 | 9 | 10 | 2318008617 |

### `a64_mov_reg(rd: int, rm: int) -> int`
Encodes 64-bit `mov Xd, Xm` (`orr Xd, xzr, Xm`).
- Given `0 <= rd < 32 and 0 <= rm < 32`
- Returns `result >= 0`

| rd | rm | result |
|---:|---:|---:|
| 1 | 0 | 2852127713 |

### `a64_movz(rd: int, imm16: int) -> int`
Encodes 64-bit `movz Xd, #imm16`.
- Given `0 <= rd < 32 and 0 <= imm16 < 65536`
- Returns `result >= 0`

| rd | imm16 | result |
|---:|---:|---:|
| 10 | 1 | 3531604010 |

### `a64_cmp_reg(rn: int, rm: int) -> int`
Encodes 64-bit `cmp Xn, Xm` (`subs xzr, Xn, Xm`).
- Given `0 <= rn < 32 and 0 <= rm < 32`
- Returns `result >= 0`

| rn | rm | result |
|---:|---:|---:|
| 0 | 1 | 3942711327 |

### `a64_cset(rd: int, cond: int) -> int`
Encodes 64-bit `cset Xd, cond` (`csinc Xd, xzr, xzr, invert(cond)`).
- Given `0 <= rd < 32 and 0 <= cond < 16`
- Returns `result >= 0`

| rd | cond | result |
|---:|---:|---:|
| 0 | 0 | 2594117600 |
| 0 | 1 | 2594113504 |
| 0 | 12 | 2594166752 |

### `a64_ldr_uoff(rt: int, rn: int, idx8: int) -> int`
Encodes 64-bit unsigned-offset `ldr Xt, [Xn, #idx8*8]`.
- Given `0 <= rt < 32 and 0 <= rn < 32 and 0 <= idx8 < 4096`
- Returns `result >= 0`

| rt | rn | idx8 | result |
|---:|---:|---:|---:|
| 0 | 9 | 1 | 4181722400 |
| 9 | 9 | 0 | 4181721385 |

### `a64_str_uoff(rt: int, rn: int, idx8: int) -> int`
Encodes 64-bit unsigned-offset `str Xt, [Xn, #idx8*8]`.
- Given `0 <= rt < 32 and 0 <= rn < 32 and 0 <= idx8 < 4096`
- Returns `result >= 0`

| rt | rn | idx8 | result |
|---:|---:|---:|---:|
| 9 | 0 | 0 | 4177526793 |
| 10 | 0 | 1 | 4177527818 |

### `a64_adrp(rd: int) -> int`
Encodes `adrp Xd, #0` placeholder for relocation patching.
- Given `0 <= rd < 32`
- Returns `result >= 0`

| rd | result |
|---:|---:|
| 0 | 2415919104 |
| 9 | 2415919113 |

### `a64_b(imm26: int) -> int`
Encodes unconditional branch `b #imm26*4`.
- Returns `result >= 0`

| imm26 | result |
|---:|---:|
| 0 | 335544320 |

### `a64_bcond(cond: int, imm19: int) -> int`
Encodes conditional branch `b.<cond> #imm19*4`.
- Given `0 <= cond < 16`
- Returns `result >= 0`

| cond | imm19 | result |
|---:|---:|---:|
| 11 | 2 | 1409286219 |
| 1 | 0 | 1409286145 |

### `a64_tbnz(rt: int, bit: int, imm14: int) -> int`
Encodes `tbnz Xt, #bit, #imm14*4` (for `0 <= bit < 32`).
- Given `0 <= rt < 32 and 0 <= bit < 32`
- Returns `result >= 0`

| rt | bit | imm14 | result |
|---:|---:|---:|---:|
| 9 | 0 | 0 | 922746889 |

### `a64_blr(rn: int) -> int`
Encodes indirect branch-with-link `blr Xn`.
- Given `0 <= rn < 32`
- Returns `result >= 0`

| rn | result |
|---:|---:|
| 9 | 3594453280 |

### `a64_fmov_d_x(dd: int, rn: int) -> int`
Encodes `fmov Dd, Xn`.
- Given `0 <= dd < 32 and 0 <= rn < 32`
- Returns `result >= 0`

| dd | rn | result |
|---:|---:|---:|
| 0 | 0 | 2657550336 |
| 1 | 1 | 2657550369 |

### `a64_fmov_x_d(rd: int, dn: int) -> int`
Encodes `fmov Xd, Dn`.
- Given `0 <= rd < 32 and 0 <= dn < 32`
- Returns `result >= 0`

| rd | dn | result |
|---:|---:|---:|
| 0 | 0 | 2657484800 |

### `a64_scvtf(dd: int, rn: int) -> int`
Encodes `scvtf Dd, Xn`.
- Given `0 <= dd < 32 and 0 <= rn < 32`
- Returns `result >= 0`

| dd | rn | result |
|---:|---:|---:|
| 0 | 0 | 2657222656 |

### `a64_fcvtzs(rd: int, dn: int) -> int`
Encodes saturating `fcvtzs Xd, Dn`.
- Given `0 <= rd < 32 and 0 <= dn < 32`
- Returns `result >= 0`

| rd | dn | result |
|---:|---:|---:|
| 0 | 0 | 2658664448 |

### `a64_fcmp(dn: int, dm: int) -> int`
Encodes `fcmp Dn, Dm`.
- Given `0 <= dn < 32 and 0 <= dm < 32`
- Returns `result >= 0`

| dn | dm | result |
|---:|---:|---:|
| 0 | 1 | 509681664 |

### `a64_fp_binop(op: int, dd: int, dn: int, dm: int) -> int`
Encodes double-precision FP binary op `op` (`1=fadd, 2=fsub, 3=fmul, 4=fdiv, 5=fmin, 6=fmax`) on `Dd, Dn, Dm`.
- Given `1 <= op <= 6 and 0 <= dd < 32 and 0 <= dn < 32 and 0 <= dm < 32`
- Returns `result >= 0`

| op | dd | dn | dm | result |
|---:|---:|---:|---:|---:|
| 1 | 0 | 0 | 1 | 509683712 |
| 4 | 0 | 0 | 1 | 509679616 |
| 6 | 0 | 0 | 1 | 509691904 |

### `a64_fp_unop(op: int, dd: int, dn: int) -> int`
Encodes double-precision FP unary op `op` (`1=fabs, 2=fneg, 3=fsqrt, 4=frintn, 5=frintm, 6=frintp, 7=frintz`) on `Dd, Dn`.
- Given `1 <= op <= 7 and 0 <= dd < 32 and 0 <= dn < 32`
- Returns `result >= 0`

| op | dd | dn | result |
|---:|---:|---:|---:|
| 1 | 0 | 0 | 509657088 |
| 3 | 0 | 0 | 509722624 |
| 7 | 0 | 0 | 509984768 |

### `x64_rex(w: int, r: int, x: int, b: int) -> int`
Encodes an x86-64 REX prefix byte (`0x40 | (w<<3) | (r<<2) | (x<<1) | b`).
- Given `0 <= w <= 1 and 0 <= r <= 1 and 0 <= x <= 1 and 0 <= b <= 1`
- Returns `64 <= result <= 79`

| w | r | x | b | result |
|---:|---:|---:|---:|---:|
| 1 | 0 | 0 | 0 | 72 |
| 1 | 1 | 0 | 0 | 76 |

### `x64_modrm(mod_bits: int, reg: int, rm: int) -> int`
Encodes an x86-64 ModR/M byte (`(mod<<6) | (reg<<3) | rm`).
- Given `0 <= mod_bits <= 3 and 0 <= reg <= 7 and 0 <= rm <= 7`
- Returns `0 <= result <= 255`

| mod_bits | reg | rm | result |
|---:|---:|---:|---:|
| 3 | 0 | 1 | 193 |
| 3 | 1 | 0 | 200 |

#!/usr/bin/env python3
# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
"""fontc.py NAME FONT.bin DIR: a font of minimal-ui-fonts as NAME.c and NAME.h, the
C array mui_2bpp links"""
import sys
name, path, out = sys.argv[1:4]
b = open(path, 'rb').read()
with open(f'{out}/{name}.h', 'w') as f:
    f.write(f'#ifndef {name.upper()}_H\n#define {name.upper()}_H\n#include <stdint.h>\n'
            f'extern const uint8_t {name}[{len(b)}];\n#endif\n')
with open(f'{out}/{name}.c', 'w') as f:
    f.write(f'#include "{name}.h"\nconst uint8_t {name}[{len(b)}] = {{\n')
    for i in range(0, len(b), 16):
        f.write('  ' + ', '.join(f'0x{x:02x}' for x in b[i:i + 16]) + ',\n')
    f.write('};\n')

# SPDX-License-Identifier: BSD-2-Clause
# Copyright (c) 2026 Koen De Vleeschauwer
#
# The reference frames of rusty-u8g2: the cases of src/case.rs drawn by
# plain u8g2 (U8G2, commit d6c8499c, extracted with git archive into
# build/) and by mui_2bpp of clut-dma (MUI_2BPP, read only), on a screen of
# 80 x 64 pixels, with pages of 8, 1 and 3 tile rows. make -C
# tools/rusty-u8g2/ref [U8G2=path] [MUI_2BPP=path]. data/ is checked in;
# the tests need neither C nor the two trees. build/ is not in git.
#
# A case on which C crashes or hangs stops make (timeout): such a case is
# left out of src/case.rs and listed in README.md, the quirks.

U8G2 ?= $(HOME)/src/u8g2
U8G2_COMMIT := d6c8499c
MUI_2BPP ?= $(HOME)/src/clut-dma/mui_2bpp
B := build
PAGES := 8 1 3
CASES := cargo run -q -p rusty-u8g2 --bin cases
TIMEOUT := timeout 120
.DEFAULT_GOAL := data

# the drawing, and what u8g2_SetupBuffer() needs to link: u8x8, the font
# code (u8g2_SetFontPosBaseline())
U8G2_SRC := $(addprefix $(B)/csrc/,u8g2_line.c u8g2_circle.c u8g2_box.c u8g2_arc.c u8g2_hvline.c \
	u8g2_intersection.c u8g2_ll_hvline.c u8g2_buffer.c u8g2_setup.c u8g2_font.c u8g2_kerning.c \
	u8x8_setup.c u8x8_display.c u8x8_cad.c u8x8_8x8.c u8x8_byte.c u8x8_gpio.c u8x8_capture.c \
	u8x8_u8toa.c u8x8_u16toa.c)
# as tests/ref/Makefile of the repository
MUI_SRC := $(addprefix $(MUI_2BPP)/,src/u8g2_2bpp.c src/u8g2_button.c src/u8g2_line.c src/u8g2_circle.c \
	src/u8x8_clut_2bpp.c u8x8/u8x8_setup.c u8x8/u8x8_display.c u8x8/u8x8_cad.c u8x8/u8x8_byte.c \
	u8x8/u8x8_gpio.c u8x8/u8x8_d_st7789.c u8x8/u8x8_u8toa.c)
MUI_CFLAGS := -O2 -DU8X8_WITH_CLUT -DU8G2_DISPLAY_WIDTH=80 -DU8G2_DISPLAY_HEIGHT=64 \
	-I$(MUI_2BPP)/src -I$(MUI_2BPP)/u8x8

data: $(B)/u8g2_ref $(addprefix $(B)/mui_2bpp_ref_,$(PAGES))
	$(CASES) u8g2 > $(B)/u8g2_cases.txt
	$(CASES) mui_2bpp > $(B)/mui_2bpp_cases.txt
	for p in $(PAGES); do $(TIMEOUT) $(B)/u8g2_ref $(B)/u8g2_cases.txt $$p $(B)/u8g2_$$p.bin || exit 1; done
	for p in $(PAGES); do $(TIMEOUT) $(B)/mui_2bpp_ref_$$p $(B)/mui_2bpp_cases.txt $(B)/mui_2bpp_$$p.bin || exit 1; done
	mkdir -p data
	python3 index.py $(B)/u8g2_cases.txt 640 data/u8g2 $(foreach p,$(PAGES),$(p)=$(B)/u8g2_$(p).bin)
	python3 index.py $(B)/mui_2bpp_cases.txt 1280 data/mui_2bpp $(foreach p,$(PAGES),$(p)=$(B)/mui_2bpp_$(p).bin)

$(B)/csrc/u8g2.h:
	mkdir -p $(B)
	git -C $(U8G2) archive $(U8G2_COMMIT) csrc | tar -x -C $(B)

$(B)/u8g2_ref: u8g2_ref.c common.h $(B)/csrc/u8g2.h
	$(CC) -O2 -I$(B)/csrc -o $@ u8g2_ref.c $(U8G2_SRC)

# one program per page height: U8G2_PAGE_ROWS is a macro of mui_2bpp
$(B)/mui_2bpp_ref_%: mui_2bpp_ref.c common.h
	mkdir -p $(B)
	$(CC) $(MUI_CFLAGS) -DU8G2_PAGE_ROWS=$* -o $@ mui_2bpp_ref.c $(MUI_SRC)

clean:
	rm -rf $(B)

.PHONY: data clean

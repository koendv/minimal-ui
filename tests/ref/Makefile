# SPDX-License-Identifier: MIT-0
# Copyright (c) 2026 Koen De Vleeschauwer
#
# The reference data of the tests: drawn by mui_2bpp of clut-dma (read
# only), with the fonts of minimal-ui-fonts. make -C tests/ref [MUI_2BPP=path]. The
# data is checked in; the tests need neither clut-dma nor the fonts.

MUI_2BPP ?= $(HOME)/src/clut-dma/mui_2bpp
B := build
SRC := $(addprefix $(MUI_2BPP)/,src/u8g2_2bpp.c src/u8g2_button.c src/u8g2_line.c src/u8g2_circle.c \
       src/u8x8_clut_2bpp.c u8x8/u8x8_setup.c u8x8/u8x8_display.c u8x8/u8x8_cad.c u8x8/u8x8_byte.c \
       u8x8/u8x8_gpio.c u8x8/u8x8_d_st7789.c u8x8/u8x8_u8toa.c)
CFLAGS := -O2 -DU8X8_WITH_CLUT -I$(MUI_2BPP)/src -I$(MUI_2BPP)/u8x8
FONTTOOL := cargo run -q -p minimal-ui-fonts --
.DEFAULT_GOAL := data

# the fonts of the tests: the characters of the demo of mui_2bpp
$(B)/text.bin:
	mkdir -p $(B)
	$(FONTTOOL) -s 24 -a 24 -d 6 -m 32-126 -n F --bin $@ noto $(MUI_2BPP)/demo/chars.txt
$(B)/controls.bin:
	mkdir -p $(B)
	$(FONTTOOL) -s 28 -n F --bin $@ material $(MUI_2BPP)/demo/control_chars.txt
$(B)/icons.bin:
	mkdir -p $(B)
	$(FONTTOOL) -s 20 -a 18 -d 0 -n F --bin $@ material $(MUI_2BPP)/demo/icon_chars.txt

data: $(B)/ref $(B)/text.bin $(B)/controls.bin $(B)/icons.bin
	$(B)/ref data $(B)/text.bin $(B)/controls.bin $(B)/icons.bin

# mui and the fonts of mui_test, of minimal-ui-fonts; the demo menu's
# frames (data/demo.txt) are the crate's own, written by tests/demo.rs
MUI := $(MUI_2BPP)/mui/mui.c $(MUI_2BPP)/mui/mui_u8g2.c
$(B)/font_noto_sc_24.c: $(B)/text.bin
	python3 fontc.py font_noto_sc_24 $< $(B)
$(B)/font_controls_28.c: $(B)/controls.bin
	python3 fontc.py font_controls_28 $< $(B)
$(B)/font_icons_20.c: $(B)/icons.bin
	python3 fontc.py font_icons_20 $< $(B)
DEMOFONTS := $(B)/font_noto_sc_24.c $(B)/font_controls_28.c $(B)/font_icons_20.c
# mui_test of mui_2bpp, with the fonts of minimal-ui-fonts, on host_ref.c
$(B)/mui_test_ref: $(MUI_2BPP)/test/mui_test.c host_ref.c $(SRC) $(MUI) $(DEMOFONTS)
	$(CC) -O2 -DU8X8_WITH_CLUT -DMUI_U8G2_GRID=8 -I$(B) -I$(MUI_2BPP)/src -I$(MUI_2BPP)/u8x8 -I$(MUI_2BPP)/mui \
	  -I$(MUI_2BPP)/demo -w -o $@ $(MUI_2BPP)/test/mui_test.c host_ref.c $(SRC) $(MUI) $(DEMOFONTS)
mui_test: $(B)/mui_test_ref
	$(B)/mui_test_ref $(B)/mui_test-frames.bin $(B)/mui_test-names.txt
	python3 frames2.py $(B)/mui_test-frames.bin $(B)/mui_test-names.txt data/mui_test.txt

# the forms of mui_test compared frame by frame, each field from fresh variables
SELFORMS := 10 11 12 17
$(B)/mui_test_sel: mui_test_sel.c host_ref.c $(MUI_2BPP)/test/mui_test.c $(SRC) $(MUI) $(DEMOFONTS)
	$(CC) -O2 -DU8X8_WITH_CLUT -DMUI_U8G2_GRID=8 -I$(B) -I$(MUI_2BPP)/src -I$(MUI_2BPP)/u8x8 -I$(MUI_2BPP)/mui \
	  -I$(MUI_2BPP)/demo -I$(MUI_2BPP)/test -w -o $@ mui_test_sel.c host_ref.c $(SRC) $(MUI) $(DEMOFONTS)
mui_test_sel: $(B)/mui_test_sel
	$(B)/mui_test_sel $(B)/sel-frames.bin $(B)/sel-names.txt $(SELFORMS)
	python3 frames2.py $(B)/sel-frames.bin $(B)/sel-names.txt data/mui_test_sel.txt

$(B)/ref: ref.c $(SRC)
	mkdir -p $(B)
	$(CC) $(CFLAGS) -o $@ ref.c $(SRC)

.PHONY: data mui_test mui_test_sel

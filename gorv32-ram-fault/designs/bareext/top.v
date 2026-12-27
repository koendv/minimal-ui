// top: Tang Nano 20K, the bare Gowin GoRV32 (IP netlist of clut-dma's
// fpga/tang_nano_20k_riscv, On-Chip RAM 32 KiB), and on its AHB slave port,
// 0xE8000000, 16 KiB of block RAM (ahb_ram.v): a test of stores outside the
// On-Chip RAM. The AHB master port idle, the APB ready with zeros.
//   clock: 27 MHz crystal, rPLL to 24 MHz, for the AHB and the APB
//   debug: GoRV32 JTAG on headers J6 and J5; UART1 to the BL616

module top (
  input  clk27,       // 27 MHz crystal
  input  btn_s1,      // reset, high when pressed
  output led_n,       // led, low is on: the PLL locked
  input  jtag_tck,
  input  jtag_tms,
  input  jtag_tdi,
  output jtag_tdo,
  output uart_tx,
  input  uart_rx
);

  // clock: 27 MHz * (FBDIV_SEL + 1) / (IDIV_SEL + 1) = 27 * 8 / 9 = 24 MHz,
  // pfd 27 / 9 = 3 MHz, vco 24 * 32 = 768 MHz.
  // GoRV32 does not close at 50 or 48 MHz on the GW2AR-18: Fmax about 35 MHz.
  wire hclk, pll_lock;

  rPLL #(
    .FCLKIN("27"),
    .DYN_IDIV_SEL("false"),
    .IDIV_SEL(8),
    .DYN_FBDIV_SEL("false"),
    .FBDIV_SEL(7),
    .DYN_ODIV_SEL("false"),
    .ODIV_SEL(32),
    .PSDA_SEL("0000"),
    .DYN_DA_EN("true"),
    .DUTYDA_SEL("1000"),
    .CLKOUT_FT_DIR(1'b1),
    .CLKOUTP_FT_DIR(1'b1),
    .CLKOUT_DLY_STEP(0),
    .CLKOUTP_DLY_STEP(0),
    .CLKFB_SEL("internal"),
    .CLKOUT_BYPASS("false"),
    .CLKOUTP_BYPASS("false"),
    .CLKOUTD_BYPASS("false"),
    .DYN_SDIV_SEL(2),
    .CLKOUTD_SRC("CLKOUT"),
    .CLKOUTD3_SRC("CLKOUT"),
    .DEVICE("GW2AR-18C")
  ) pll (
    .CLKOUT(hclk),
    .LOCK(pll_lock),
    .CLKOUTP(),
    .CLKOUTD(),
    .CLKOUTD3(),
    .RESET(1'b0),
    .RESET_P(1'b0),
    .CLKIN(clk27),
    .CLKFB(1'b0),
    .FBDSEL(6'd0),
    .IDSEL(6'd0),
    .ODSEL(6'd0),
    .PSDA(4'd0),
    .DUTYDA(4'd0),
    .FDLY(4'd0)
  );

  // reset: asserted asynchronously, released synchronously
  wire       rst_in_n = pll_lock && !btn_s1;
  reg  [1:0] rst_sync;
  always @(posedge hclk or negedge rst_in_n)
    if (!rst_in_n)
      rst_sync <= 2'b00;
    else
      rst_sync <= { rst_sync[0], 1'b1 };
  wire rst_n = rst_sync[1];

  wire [31:0] s_haddr, s_hwdata, s_hrdata;
  wire [1:0]  s_htrans;
  wire [2:0]  s_hsize;
  wire        s_hsel, s_hwrite, s_hready, s_hreadyout, s_hresp;

  Gowin_GoRV32_Top cpu (
    .HCLK(hclk),
    .PCLK(hclk),
    .POR_N(rst_n),
    // UART1
    .UART1_CTSN(1'b0),
    .UART1_DCDN(1'b0),
    .UART1_DSRN(1'b0),
    .UART1_RIN(1'b0),
    .UART1_RXD(uart_rx),
    .UART1_DTRN(),
    .UART1_OUT1N(),
    .UART1_OUT2N(),
    .UART1_RTSN(),
    .UART1_TXD(uart_tx),
    // QSPI flash: not used, the firmware runs from On-Chip RAM
    .FLASH_QSPI_CSN(),
    .FLASH_QSPI_MISO(),
    .FLASH_QSPI_MOSI(),
    .FLASH_QSPI_CLK(),
    .FLASH_QSPI_HOLDN(),
    .FLASH_QSPI_WPN(),
    // user interrupts
    .EXT_INT(8'd0),
    // AHB slave port
    .EXTS_HRDATA(s_hrdata),
    .EXTS_HREADYIN(s_hreadyout),
    .EXTS_HRESP({ 1'b0, s_hresp }),
    .EXTS_HREADYOUT(s_hready),
    .EXTS_HADDR(s_haddr),
    .EXTS_HBURST(),
    .EXTS_HPROT(),
    .EXTS_HSEL(s_hsel),
    .EXTS_HSIZE(s_hsize),
    .EXTS_HTRANS(s_htrans),
    .EXTS_HWDATA(s_hwdata),
    .EXTS_HWRITE(s_hwrite),
    .EXTS_HCLK(),
    .EXTS_HRSTN(),
    // AHB master port
    .EXTM_HADDR(32'd0),
    .EXTM_HBURST(3'd0),
    .EXTM_HPROT(4'd0),
    .EXTM_HRDATA(),
    .EXTM_HREADY(),
    .EXTM_HRESP(),
    .EXTM_HSIZE(3'd2),
    .EXTM_HTRANS(2'd0),
    .EXTM_HWRITE(1'b0),
    .EXTM_HWDATA(32'd0),
    // APB slave port
    .APB_PPROT(),
    .APB_PSTRB(),
    .APB_PADDR(),
    .APB_PENABLE(),
    .APB_PWRITE(),
    .APB_PWDATA(),
    .APB_PSEL(),
    .APB_PRDATA(32'd0),
    .APB_PREADY(1'b1),
    .APB_PSLVERR(1'b0),
    .APB_PCLK(),
    .APB_PRSTN(),
    // debug
    .JTAG_TMS(jtag_tms),
    .JTAG_TDI(jtag_tdi),
    .JTAG_TDO(jtag_tdo),
    .JTAG_TCK(jtag_tck)
  );

  // 16 KiB of block RAM on the AHB slave port, 0xE8000000
  ahb_ram ram (
    .clk(hclk), .rst_n(rst_n), .hsel(s_hsel), .haddr(s_haddr), .htrans(s_htrans),
    .hwrite(s_hwrite), .hsize(s_hsize), .hwdata(s_hwdata), .hready(s_hready),
    .hreadyout(s_hreadyout), .hrdata(s_hrdata), .hresp(s_hresp)
  );

  assign led_n = !pll_lock;

endmodule

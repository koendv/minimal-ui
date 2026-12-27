`timescale 1ns/1ps
module tb;
  reg clk = 0; always #18.5 clk = !clk;
  wire tx, lr, le;
  top dut (.clk27(clk), .btn_s1(1'b0), .led_run_n(lr), .led_err_n(le), .uart_tx(tx));
`ifdef FAULT
  // the fault model: a store disturbs the word above, bit 26 cleared
  always @(posedge clk) if (dut.ram_we != 0 && dut.ram_addr != 12'd4095)
    dut.mem[dut.ram_addr + 1] <= dut.mem[dut.ram_addr + 1] & ~32'h0400_0000;
`endif
  // the UART, 234 clocks a bit
  integer b, lines = 0; reg [7:0] c;
  initial begin
    forever begin
      @(negedge tx); repeat (117) @(posedge clk);
      for (b = 0; b < 8; b = b + 1) begin repeat (234) @(posedge clk); c[b] = tx; end
      repeat (234) @(posedge clk);
      $write("%c", c);
      if (c == 8'h0a) begin lines = lines + 1; if (lines == 2) $finish; end
    end
  end
endmodule

// bsram test: the Gowin block RAM with byte enables, no CPU. The store
// patterns of btest (the GoRV32 test): bytes, halfwords, words, ascending
// and descending, each store read back at once, the RAM read back after
// each pass. 16 KiB, 4096 words of 32 bits. A line a round on the UART,
// 115200 baud, hex: seed, total errors, first error (pass | 8 if at once,
// byte address, got, want), errors per pass after the pass, at once.
module top (
  input  clk27,
  input  btn_s1,      // reset, high when pressed
  output led_run_n,   // toggles each round
  output led_err_n,   // on: an error since reset
  output uart_tx
);
  wire clk = clk27;
  reg [15:0] por = 16'd0;
  always @(posedge clk) if (!por[15]) por <= por + 16'd1;
  wire rst = !por[15] || btn_s1;

  // the RAM: single port, byte enables
  reg  [11:0] ram_addr;
  reg  [3:0]  ram_we;
  reg  [31:0] ram_wd;
  reg  [31:0] ram_rd;
  reg  [31:0] mem [0:4095];
  always @(posedge clk) begin
    if (ram_we[0]) mem[ram_addr][7:0]   <= ram_wd[7:0];
    if (ram_we[1]) mem[ram_addr][15:8]  <= ram_wd[15:8];
    if (ram_we[2]) mem[ram_addr][23:16] <= ram_wd[23:16];
    if (ram_we[3]) mem[ram_addr][31:24] <= ram_wd[31:24];
    ram_rd <= mem[ram_addr];
  end

  // the data: a hash of the seed and the byte address
  function [31:0] H(input [7:0] s, input [13:0] a);
    reg [31:0] x;
    begin
      x = { s, 10'h2a5, a } ^ 32'h9e3779b9;
      x = x ^ (x << 13); x = x ^ (x >> 17); x = x ^ (x << 5);
      x = x ^ (x << 13); x = x ^ (x >> 17); x = x ^ (x << 5);
      H = x;
    end
  endfunction

  reg [7:0]  seed;
  reg [2:0]  pass;       // 0, 1 bytes; 2, 3 halfwords; 4, 5 words; odd descending
  reg [13:0] i;          // the element, or the word in the read back
  reg [2:0]  st;
  localparam S_W = 0, S_R = 1, S_C = 2, S_K = 3, V_A = 4, V_B = 5, V_K = 6, S_OUT = 7;

  wire [7:0]  sd   = { seed[4:0], pass };
  wire [13:0] last = pass[2] ? 14'd4095 : pass[1] ? 14'd8191 : 14'd16383;
  wire [13:0] a    = pass[2] ? { i[11:0], 2'b00 } : pass[1] ? { i[12:0], 1'b0 } : i;
  wire [31:0] v    = H(sd, a);
  wire [3:0]  mask = pass[2] ? 4'b1111 : pass[1] ? (a[1] ? 4'b1100 : 4'b0011) : (4'b0001 << a[1:0]);
  wire [31:0] data = pass[2] ? v : pass[1] ? { v[15:0], v[15:0] } : { 4{ v[7:0] } };
  wire [31:0] lanes = { {8{mask[3]}}, {8{mask[2]}}, {8{mask[1]}}, {8{mask[0]}} };
  // the read back: the word i as the pass left it
  wire [13:0] a0 = { i[11:0], 2'b00 };
  wire [31:0] h0 = H(sd, a0), h1 = H(sd, a0 + 14'd1), h2 = H(sd, a0 + 14'd2), h3 = H(sd, a0 + 14'd3);
  wire [31:0] want_w = pass[2] ? h0 : pass[1] ? { h2[15:0], h0[15:0] } : { h3[7:0], h2[7:0], h1[7:0], h0[7:0] };

  // the errors of the round
  reg [31:0] total;
  reg        first_valid;
  reg [7:0]  first_p;
  reg [15:0] first_a;
  reg [31:0] first_g, first_w;
  reg [15:0] cv [0:5];
  reg [15:0] ci [0:5];
  reg        any_err;
  reg        run;

  // the line, from a snapshot
  reg [319:0] line;      // 80 nibbles, the first in the top bits
  reg [6:0]   n;         // the nibble
  reg [1:0]   ph;        // 0 the nibble, 1 a space, 2 CR, 3 LF
  reg [7:0]   tx_byte;
  reg         tx_go;
  wire        tx_busy;
  function [7:0] hex(input [3:0] d);
    hex = d < 10 ? 8'h30 + d : 8'h57 + d;
  endfunction
  // the last nibble of each field: a space after it
  wire field_end = n == 1 || n == 9 || n == 11 || n == 15 || n == 23 || n == 31 || n == 35 || n == 39 ||
                   n == 43 || n == 47 || n == 51 || n == 55 || n == 59 || n == 63 || n == 67 || n == 71 || n == 75;

  integer k;
  always @(posedge clk) begin
    tx_go <= 1'b0;
    if (rst) begin
      seed <= 8'd1; pass <= 3'd0; i <= 14'd0; st <= S_W; ram_we <= 4'd0;
      total <= 32'd0; first_valid <= 1'b0; any_err <= 1'b0; run <= 1'b0;
      first_p <= 8'd0; first_a <= 16'd0; first_g <= 32'd0; first_w <= 32'd0;
      for (k = 0; k < 6; k = k + 1) begin cv[k] <= 16'd0; ci[k] <= 16'd0; end
    end else case (st)
      S_W: begin
        ram_addr <= a[13:2]; ram_we <= mask; ram_wd <= data; st <= S_R;
      end
      S_R: begin ram_we <= 4'd0; st <= S_C; end   // the write at the end of S_R
      S_C: st <= S_K;                              // the read at the end of S_C
      S_K: begin
        if (((ram_rd ^ data) & lanes) != 32'd0) begin
          total <= total + 32'd1; any_err <= 1'b1;
          if (ci[pass] != 16'hffff) ci[pass] <= ci[pass] + 16'd1;
          if (!first_valid) begin
            first_valid <= 1'b1; first_p <= { 5'd1, pass }; first_a <= { 2'd0, a };
            first_g <= ram_rd & lanes; first_w <= data & lanes;
          end
        end
        if (pass[0] ? i == 14'd0 : i == last) begin i <= 14'd0; st <= V_A; end
        else begin i <= pass[0] ? i - 14'd1 : i + 14'd1; st <= S_W; end
      end
      V_A: begin ram_addr <= i[11:0]; ram_we <= 4'd0; st <= V_B; end
      V_B: st <= V_K;
      V_K: begin
        if (ram_rd != want_w) begin
          total <= total + 32'd1; any_err <= 1'b1;
          if (cv[pass] != 16'hffff) cv[pass] <= cv[pass] + 16'd1;
          if (!first_valid) begin
            first_valid <= 1'b1; first_p <= { 5'd0, pass }; first_a <= { 2'd0, a0 };
            first_g <= ram_rd; first_w <= want_w;
          end
        end
        if (i == 14'd4095) begin
          if (pass == 3'd5) begin
            line <= { seed, total, first_p, first_a, first_g, first_w,
                      cv[0], cv[1], cv[2], cv[3], cv[4], cv[5], ci[0], ci[1], ci[2], ci[3], ci[4], ci[5] };
            n <= 7'd0; ph <= 2'd0; st <= S_OUT;
          end else begin
            pass <= pass + 3'd1; i <= (pass[0] ? 14'd0 : (pass + 3'd1 == 3'd1 ? 14'd16383 : pass + 3'd1 == 3'd3 ? 14'd8191 : 14'd4095));
            st <= S_W;
          end
        end else begin i <= i + 14'd1; st <= V_A; end
      end
      S_OUT: if (!tx_busy && !tx_go) begin
        tx_go <= 1'b1;
        case (ph)
          2'd0: begin
            tx_byte <= hex(line[319:316]); line <= { line[315:0], 4'd0 };
            if (n == 7'd79) ph <= 2'd2; else if (field_end) ph <= 2'd1;
            n <= n + 7'd1;
          end
          2'd1: begin tx_byte <= 8'h20; ph <= 2'd0; end
          2'd2: begin tx_byte <= 8'h0d; ph <= 2'd3; end
          2'd3: begin
            tx_byte <= 8'h0a;
            seed <= seed + 8'd1; pass <= 3'd0; i <= 14'd0; st <= S_W; run <= !run;
            total <= 32'd0; first_valid <= 1'b0; first_p <= 8'd0; first_a <= 16'd0; first_g <= 32'd0; first_w <= 32'd0;
            for (k = 0; k < 6; k = k + 1) begin cv[k] <= 16'd0; ci[k] <= 16'd0; end
          end
        endcase
      end
    endcase
  end

  uart_tx #(.DIV(234)) u (.clk(clk), .rst(rst), .go(tx_go), .data(tx_byte), .busy(tx_busy), .tx(uart_tx));

  assign led_run_n = !run;
  assign led_err_n = !any_err;
endmodule

// 8N1, DIV clocks a bit (27 MHz / 115200 = 234)
module uart_tx #(parameter DIV = 234) (
  input clk, input rst, input go, input [7:0] data, output busy, output reg tx
);
  reg [9:0] sh; reg [3:0] bits; reg [8:0] cnt;
  assign busy = bits != 4'd0;
  always @(posedge clk) begin
    if (rst) begin tx <= 1'b1; bits <= 4'd0; cnt <= 9'd0; end
    else if (go && !busy) begin sh <= { 1'b1, data, 1'b0 }; bits <= 4'd10; cnt <= 9'd0; end
    else if (busy) begin
      if (cnt == DIV - 1) begin
        cnt <= 9'd0; tx <= sh[0]; sh <= { 1'b1, sh[9:1] }; bits <= bits - 4'd1;
      end else cnt <= cnt + 9'd1;
    end
  end
endmodule

// ahb_ram: 16 KiB of block RAM on an AHB-Lite slave port. Every access one
// wait state: the address phase captured; the first cycle of the data phase
// writes HWDATA, or reads the RAM; the second ends the transfer, the read
// data from the RAM's register. No write buffer, no hazard.
module ahb_ram (
  input             clk,
  input             rst_n,
  input             hsel,
  input      [31:0] haddr,
  input      [1:0]  htrans,
  input             hwrite,
  input      [2:0]  hsize,
  input      [31:0] hwdata,
  input             hready,     // the bus's HREADY
  output            hreadyout,
  output     [31:0] hrdata,
  output            hresp
);
  reg        busy, second, wr;
  reg [11:0] a;
  reg [3:0]  be;
  reg [31:0] mem [0:4095];
  reg [31:0] rd;

  wire start = hsel && hready && htrans[1];
  wire [3:0] be_new = hsize == 3'd0 ? (4'b0001 << haddr[1:0])
                    : hsize == 3'd1 ? (haddr[1] ? 4'b1100 : 4'b0011) : 4'b1111;
  // the RAM: written in the first cycle of a write's data phase
  wire [3:0] we = (busy && !second && wr) ? be : 4'd0;
  always @(posedge clk) begin
    if (we[0]) mem[a][7:0]   <= hwdata[7:0];
    if (we[1]) mem[a][15:8]  <= hwdata[15:8];
    if (we[2]) mem[a][23:16] <= hwdata[23:16];
    if (we[3]) mem[a][31:24] <= hwdata[31:24];
    rd <= mem[a];
  end
  // a new address phase while idle, or in the last cycle of a transfer
  wire take = start && (!busy || second);
  always @(posedge clk or negedge rst_n)
    if (!rst_n) begin busy <= 1'b0; second <= 1'b0; end
    else if (take) begin busy <= 1'b1; second <= 1'b0; end
    else if (busy && !second) second <= 1'b1;
    else if (busy) begin busy <= 1'b0; second <= 1'b0; end
  always @(posedge clk)
    if (take) begin a <= haddr[13:2]; be <= be_new; wr <= hwrite; end
  assign hreadyout = !busy || second;
  assign hrdata = rd;
  assign hresp = 1'b0;
endmodule

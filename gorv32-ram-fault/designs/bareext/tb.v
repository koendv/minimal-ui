`timescale 1ns/1ns
module tb;
  reg clk=0, rst_n=0; always #5 clk=~clk;
  reg hsel=0, hwrite=0; reg [31:0] haddr=0, hwdata=0; reg [1:0] htrans=0; reg [2:0] hsize=0;
  wire hro; wire [31:0] hrd; wire hresp;
  ahb_ram r(.clk(clk),.rst_n(rst_n),.hsel(hsel),.haddr(haddr),.htrans(htrans),.hwrite(hwrite),.hsize(hsize),
    .hwdata(hwdata),.hready(hro),.hreadyout(hro),.hrdata(hrd),.hresp(hresp));
  // a pipelined AHB master: a list of transfers, address phase then data phase
  reg [31:0] A[0:15]; reg W[0:15]; reg [2:0] Z[0:15]; reg [31:0] D[0:15]; integer n=0, i, err=0;
  reg [31:0] dA; reg dW, dV; reg [31:0] dD; reg [31:0] model [0:15];
  task t(input [31:0] a, input w, input [2:0] z, input [31:0] d); begin A[n]=a; W[n]=w; Z[n]=z; D[n]=d; n=n+1; end endtask
  initial begin
    t(32'h10,1,2,32'h11223344); t(32'h14,1,2,32'h55667788);   // two words, back to back
    t(32'h13,1,0,32'hAA000000); t(32'h12,1,0,32'h00BB0000);   // bytes, descending
    t(32'h17,1,0,32'hCC000000); t(32'h16,1,1,32'hDDEE0000);   // byte then halfword
    t(32'h10,0,2,0); t(32'h14,0,2,0); t(32'h10,0,2,0);
    #22 rst_n=1; i=0; dV=0;
    while (i<n || dV) begin
      @(negedge clk);
      if (hro) begin
        if (dV && !dW) begin $display("read %h -> %h", dA, hrd); end
        dV = 0;
        if (i<n) begin hsel=1; htrans=2; haddr=A[i]; hwrite=W[i]; hsize=Z[i]; dA=A[i]; dW=W[i]; dD=D[i]; dV=1; i=i+1; end
        else begin hsel=0; htrans=0; end
        @(posedge clk); #1 hwdata = dD;
      end
    end
    $finish;
  end
endmodule

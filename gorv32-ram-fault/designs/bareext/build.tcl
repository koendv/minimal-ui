set_device -name GW2AR-18C GW2AR-LV18QN88C8/I7
add_file top.v
add_file ../../ip/gorv32_32k/gowin_gorv32.v
add_file ahb_ram.v
add_file bare.cst
add_file bare.sdc
set_option -top_module top
set_option -output_base_name bareext_rv
set_option -use_sspi_as_gpio 1
set_option -use_ready_as_gpio 1
set_option -use_done_as_gpio 1
run all

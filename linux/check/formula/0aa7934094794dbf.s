000000 v_nop
00000c v_nop
000018 s_inst_prefetch 0x0003
00001c s_mov_b32 s2, s5
000020 s_mov_b32 s5, 0
000024 v_lshl_add_u32 v3, s2, 10, v0
00002c s_load_dwordx4 s[8:11], s[4:5], 0x000020
000034 s_load_dwordx4 s[12:15], s[4:5], 0x0000e0
00003c s_mov_b32 s3, 0
000040 s_mov_b32 s0, 3
000044 s_mov_b64 s[6:7], exec
000048 s_waitcnt lgkmcnt(0)
00004c s_buffer_load_dwordx2 s[20:21], s[12:15], 0x000010
000054 s_waitcnt lgkmcnt(0)
000058 s_lshl_b32 s1, s20, 1
00005c s_and_b32 s1, s1, lit(0x3ffffffe)
000064 v_mov_b32 v0, s1
000068 buffer_load_format_d16_xyzw v[1:2], v0, s[8:11], 0 idxen
000070 s_waitcnt vmcnt(0)
000074 v_cvt_f32_u32 v0, v2 src0_sel:WORD_0
00007c v_sub_nc_u32 v5, s3, v2 src1_sel:WORD_0
000084 v_and_b32 v6, lit(0x0000ffff), v2
00008c v_add_nc_u32 v4, v1, s0 src0_sel:WORD_0
000094 v_add_nc_u32 v1, v1, s0 src0_sel:WORD_1
00009c v_rcp_iflag_f32 v0, v0
0000a0 v_lshrrev_b32 v4, 2, v4
0000a4 v_lshrrev_b32 v1, 2, v1
0000a8 v_sub_nc_u32 v4, v3, v4
0000ac v_mul_legacy_f32 v0, lit(0x4f7ffffe), v0
0000b4 v_cvt_u32_f32 v0, v0
0000b8 v_mul_lo_u32 v5, v5, v0
0000c0 v_mul_hi_u32 v5, v0, v5
0000c8 v_add_nc_u32 v0, v0, v5
0000cc v_mul_hi_u32 v0, v3, v0
0000d4 v_mul_lo_u32 v5, v0, v6
0000dc v_add_nc_u32 v6, 1, v0
0000e0 v_sub_nc_u32 v5, v3, v5
0000e4 v_cmp_ge_u32 s[0:1], v5, v2 src1_sel:WORD_0
0000ec v_sub_nc_u32 v7, v5, v2 src1_sel:WORD_0
0000f4 v_cndmask_b32 v0, v0, v6, s[0:1]
0000fc v_cndmask_b32 v7, v5, v7, s[0:1]
000104 v_add_nc_u32 v5, 1, v0
000108 v_cmp_ge_u32 s[0:1], v7, v2 src1_sel:WORD_0
000110 v_sub_nc_u32 v6, v7, v2 src1_sel:WORD_0
000118 v_cndmask_b32 v5, v0, v5, s[0:1]
000120 v_cndmask_b32 v19, v7, v6, s[0:1]
000128 v_cmpx_lt_i32 exec, v4, v1
00012c s_cbranch_execz label_01F8
000130 s_buffer_load_dwordx2 s[24:25], s[12:15], 0x000008
000138 s_load_dwordx4 s[0:3], s[4:5], 0x000080
000140 s_load_dwordx4 s[8:11], s[4:5], null
000148 s_load_dwordx4 s[16:19], s[4:5], 0x000040
000150 s_lshl_b32 s28, s21, 3
000154 s_mov_b64 s[22:23], exec
000158 s_waitcnt lgkmcnt(0)
00015c s_lshl_b32 s29, s25, 3
000160 s_lshl_b32 s30, s24, 3
000164 s_mov_b64 s[24:25], exec
000168 s_branch label_0178
000170 s_and_b64 exec, s[26:27], s[24:25]
000174 s_nop 0x0000
000178 v_lshlrev_b32 v6, 2, v3
00017c s_mov_b64 s[26:27], exec
000180 v_cmpx_gt_i32 exec, 0, v4
000184 s_cbranch_execz label_01A0
000188 v_add_nc_u32 v7, s30, v6
00018c v_lshrrev_b32 v7, 2, v7
000190 s_nop 0x0000
000194 buffer_load_format_d16_xyzw v[7:8], v7, s[0:3], 0 idxen
00019c s_nop 0x0000
0001a0 s_andn2_b64 exec, s[26:27], exec
0001a4 s_cbranch_execz label_01C0
0001a8 s_waitcnt vmcnt(0)
0001ac v_lshl_add_u32 v7, v4, 2, s29
0001b4 v_lshrrev_b32 v7, 2, v7
0001b8 buffer_load_format_d16_xyzw v[7:8], v7, s[16:19], 0 idxen
0001c0 s_mov_b64 exec, s[26:27]
0001c4 v_add_nc_u32 v6, s28, v6
0001c8 v_add_nc_u32 v4, lit(0x00000400), v4
0001d0 v_add_nc_u32 v3, lit(0x00000400), v3
0001d8 s_mov_b64 s[26:27], exec
0001dc v_lshrrev_b32 v6, 2, v6
0001e0 s_waitcnt vmcnt(0)
0001e4 buffer_store_format_d16_xyzw v[7:8], v6, s[8:11], 0 idxen
0001ec v_cmpx_ge_i32 exec, v4, v1
0001f0 s_andn2_b64 s[24:25], s[24:25], exec
0001f4 s_cbranch_scc1 label_0170
0001f8 s_mov_b64 exec, s[6:7]
0001fc s_mov_b32 s56, 0
000200 v_cmp_eq_u16 s[0:1], v2, s56 src0_sel:WORD_1
000208 s_and_b64 vcc, exec, s[0:1]
00020c s_cbranch_vccnz label_0A00
000210 s_load_dwordx4 s[8:11], s[4:5], 0x0000c0
000218 s_lshl_b32 s50, s20, 3
00021c s_buffer_load_dword s0, s[12:15], null
000224 v_add3_u32 v1, v5, s50, 8
00022c s_load_dwordx4 s[12:15], s[4:5], 0x000060
000234 s_load_dwordx4 s[4:7], s[4:5], 0x0000a0
00023c s_mov_b32 s51, lit(0x0000ffff)
000244 s_mov_b32 s1, 1
000248 v_and_b32 v2, s51, v2 src1_sel:WORD_1
000250 v_lshlrev_b32 v4, 1, v19
000254 s_lshl_b32 s52, s21, 3
000258 s_movk_i32 s54, 0x00ff
00025c s_mov_b32 s55, 8
000260 s_waitcnt lgkmcnt(0)
000264 buffer_load_format_d16_x v3, v1, s[8:11], 0 idxen
00026c s_lshl_b32 s53, s0, 3
000270 s_waitcnt vmcnt(0)
000274 v_add_nc_u32 v1, s50, v3 src1_sel:WORD_0
00027c v_add_nc_u32 v7, s1, v3 src1_sel:WORD_0
000284 v_lshlrev_b32 v3, 2, v19
000288 buffer_load_format_d16_x v1, v1, s[8:11], 0 idxen
000290 s_waitcnt vmcnt(0) & lgkmcnt(0)
000294 s_waitcnt_vscnt null, 0x0000
000298 s_barrier
00029c s_mov_b64 s[2:3], exec
0002a0 v_cmpx_lt_u32 exec, s56, v1 src1_sel:WORD_0
0002a8 s_cbranch_execz label_09F0
0002ac s_nop 0x0000
0002b0 v_add_nc_u32 v6, s50, v7
0002b4 v_add_nc_u32 v7, 1, v7
0002b8 s_mov_b64 s[16:17], exec
0002bc buffer_load_format_d16_x v6, v6, s[8:11], 0 idxen
0002c4 s_waitcnt vmcnt(0)
0002c8 v_cmpx_ne_u16 exec, 0, v6
0002cc s_cbranch_execz label_09F0
0002d0 s_mov_b64 s[18:19], exec
0002d4 s_mov_b64 s[20:21], exec
0002d8 s_mov_b32 s57, 0
0002dc s_branch label_02E8
0002e0 s_and_b64 exec, s[0:1], s[20:21]
0002e4 s_nop 0x0000
0002e8 v_add_nc_u32 v7, 7, v7
0002ec s_mov_b64 s[22:23], exec
0002f0 v_and_b32 v7, -8, v7
0002f4 v_add_nc_u32 v8, s50, v7
0002f8 v_or_b32 v9, 1, v8
0002fc buffer_load_format_d16_x v10, v8, s[8:11], 0 idxen
000304 buffer_load_format_d16_x v12, v9, s[8:11], 0 idxen
00030c v_or_b32 v8, 2, v8
000310 buffer_load_format_d16_x v8, v8, s[8:11], 0 idxen
000318 s_waitcnt vmcnt(2)
00031c v_and_b32 v11, s54, v10 src1_sel:WORD_0
000324 v_lshrrev_b32 v10, s55, v10 src1_sel:WORD_0
00032c s_waitcnt vmcnt(1)
000330 v_lshrrev_b32 v15, s55, v12 src1_sel:WORD_0
000338 v_lshlrev_b32 v13, s55, v12 src1_sel:WORD_0
000340 v_mov_b32 v9, v11
000344 s_waitcnt vmcnt(0)
000348 v_lshlrev_b32 v8, 8, v8
00034c v_and_or_b32 v10, v13, lit(0x0000ff00), v10
000358 v_or_b32 v13, 2, v7
00035c v_and_or_b32 v8, v8, lit(0x0000ff00), v15
000368 v_sub_nc_u32 v12, v8, v19
00036c v_cmp_gt_i32 vcc, 1, v12
000370 v_cndmask_b32 v12, 1, v12, vcc
000374 v_cmpx_ne_u32 exec, 0, v11
000378 s_cbranch_execz label_04C0
00037c s_nop 0x0000
000380 s_mov_b64 s[24:25], exec
000384 v_cmpx_eq_u32 exec, 1, v11
000388 v_mov_b32 v9, 0
00038c s_nop 0x0000
000390 s_andn2_b64 exec, s[24:25], exec
000394 s_cbranch_execz label_04C0
000398 v_mov_b32 v9, v11
00039c s_mov_b64 s[26:27], exec
0003a0 v_cmpx_ne_u32 exec, 2, v11
0003a4 s_cbranch_execz label_04C0
0003a8 s_mov_b64 s[28:29], exec
0003ac v_cmpx_eq_u32 exec, 3, v11
0003b0 v_mov_b32 v9, 2
0003b4 s_nop 0x0000
0003b8 s_andn2_b64 exec, s[28:29], exec
0003bc s_cbranch_execz label_04C0
0003c0 s_mov_b64 s[30:31], exec
0003c4 v_cmpx_eq_u32 exec, 4, v11
0003c8 v_mov_b32 v9, 2
0003cc s_nop 0x0000
0003d0 s_andn2_b64 exec, s[30:31], exec
0003d4 s_cbranch_execz label_04C0
0003d8 s_mov_b64 s[32:33], exec
0003dc v_cmpx_eq_u32 exec, 5, v11
0003e0 v_mov_b32 v9, 2
0003e4 s_nop 0x0000
0003e8 s_andn2_b64 exec, s[32:33], exec
0003ec s_cbranch_execz label_04C0
0003f0 s_mov_b64 s[34:35], exec
0003f4 v_cmpx_eq_u32 exec, 6, v11
0003f8 v_mov_b32 v9, 2
0003fc s_nop 0x0000
000400 s_andn2_b64 exec, s[34:35], exec
000404 s_cbranch_execz label_04C0
000408 s_mov_b64 s[36:37], exec
00040c v_cmpx_eq_u32 exec, 7, v11
000410 v_mov_b32 v9, 1
000414 s_nop 0x0000
000418 s_andn2_b64 exec, s[36:37], exec
00041c s_cbranch_execz label_04C0
000420 s_mov_b64 s[38:39], exec
000424 v_cmpx_eq_u32 exec, 8, v11
000428 v_mov_b32 v9, 1
00042c s_nop 0x0000
000430 s_andn2_b64 exec, s[38:39], exec
000434 s_cbranch_execz label_04C0
000438 s_mov_b64 s[40:41], exec
00043c v_cmpx_eq_u32 exec, 9, v11
000440 v_mov_b32 v9, 2
000444 s_nop 0x0000
000448 s_andn2_b64 exec, s[40:41], exec
00044c s_cbranch_execz label_04C0
000450 s_mov_b64 s[42:43], exec
000454 v_cmpx_eq_u32 exec, 10, v11
000458 v_mov_b32 v9, 2
00045c s_nop 0x0000
000460 s_andn2_b64 exec, s[42:43], exec
000464 s_cbranch_execz label_04C0
000468 s_mov_b64 s[44:45], exec
00046c v_cmpx_eq_u32 exec, 11, v11
000470 v_mov_b32 v9, 1
000474 s_nop 0x0000
000478 s_andn2_b64 exec, s[44:45], exec
00047c s_cbranch_execz label_04C0
000480 s_mov_b64 s[46:47], exec
000484 v_cmpx_eq_u32 exec, 12, v11
000488 v_mov_b32 v9, 1
00048c s_nop 0x0000
000490 s_andn2_b64 exec, s[46:47], exec
000494 s_cbranch_execz label_04C0
000498 s_mov_b64 s[48:49], exec
00049c v_cmpx_eq_u32 exec, 13, v11
0004a0 v_mov_b32 v9, 1
0004a4 s_nop 0x0000
0004a8 s_andn2_b64 exec, s[48:49], exec
0004ac s_nop 0x0000
0004b0 v_cmp_eq_u32 s[0:1], 14, v11
0004b8 v_cndmask_b32 v9, 0, 1, s[0:1]
0004c0 s_mov_b64 exec, s[22:23]
0004c4 s_xor_b64 s[0:1], vcc, -1
0004c8 s_and_saveexec_b64 s[0:1], s[0:1]
0004cc s_cbranch_execz label_05B0
0004d0 s_mov_b64 s[22:23], exec
0004d4 v_cmpx_eq_u32 exec, 2, v11
0004d8 s_cbranch_execz label_05E0
0004dc s_nop 0x0000
0004e0 v_add_nc_u32 v10, v13, v4
0004e4 s_mov_b64 s[24:25], exec
0004e8 s_mov_b64 s[26:27], exec
0004ec s_mov_b32 s30, 0
0004f0 s_branch label_0500
0004f8 s_and_b64 exec, s[28:29], s[26:27]
0004fc s_nop 0x0000
000500 v_add_nc_u32 v11, s50, v10
000504 v_add_nc_u32 v10, 2, v10
000508 s_add_i32 s30, s30, 1
00050c s_mov_b64 s[28:29], exec
000510 buffer_load_format_d16_x v13, v11, s[8:11], 0 idxen
000518 v_or_b32 v11, 1, v11
00051c v_add_nc_u32 v14, s50, v10
000520 buffer_load_format_d16_x v11, v11, s[8:11], 0 idxen
000528 buffer_load_format_d16_x v14, v14, s[8:11], 0 idxen
000530 s_waitcnt vmcnt(2)
000534 v_lshrrev_b32 v13, s55, v13 src1_sel:WORD_0
00053c s_waitcnt vmcnt(1)
000540 v_lshlrev_b32 v15, s55, v11 src1_sel:WORD_0
000548 v_lshrrev_b32 v11, s55, v11 src1_sel:WORD_0
000550 s_waitcnt vmcnt(0)
000554 v_lshlrev_b32 v14, 8, v14
000558 v_and_or_b32 v13, v15, lit(0x0000ff00), v13
000564 v_and_or_b32 v11, v14, lit(0x0000ff00), v11
000570 v_add_nc_u32 v15, s53, v13
000574 v_add_nc_u32 v11, s52, v11
000578 buffer_load_format_d16_x v11, v11, s[12:15], 0 idxen
000580 s_waitcnt vmcnt(0)
000584 v_pack_b32_f16 v13, v11, v11
00058c v_mov_b32 v14, v13
000590 buffer_store_format_d16_xyzw v[13:14], v15, s[4:7], 0 idxen
000598 v_cmpx_eq_u32 exec, s30, v12
00059c s_nop 0x0000
0005a0 s_andn2_b64 s[26:27], s[26:27], exec
0005a4 s_cbranch_scc1 label_04F8
0005a8 s_mov_b64 exec, s[24:25]
0005ac s_branch label_05E0
0005b0 s_mov_b64 exec, s[0:1]
0005b4 v_or_b32 v7, 3, v7
0005b8 s_add_i32 s57, s57, 1
0005bc s_mov_b64 s[0:1], exec
0005c0 v_mad_u32_u24 v7, v9, v8, v7
0005c8 v_cmpx_eq_u32 exec, s57, v6 src1_sel:WORD_0
0005d0 s_andn2_b64 s[20:21], s[20:21], exec
0005d4 s_cbranch_scc0 label_09F0
0005d8 s_branch label_02E0
0005e0 s_andn2_b64 exec, s[22:23], exec
0005e4 s_cbranch_execz label_05B0
0005e8 s_mov_b64 s[24:25], exec
0005ec v_cmpx_ne_u32 exec, 0, v9
0005f0 s_cbranch_execz label_0698
0005f4 s_nop 0x0000
0005f8 v_mul_lo_u32 v12, v9, v19
000600 s_mov_b64 s[26:27], exec
000604 s_mov_b64 s[28:29], exec
000608 s_mov_b32 s32, 0
00060c v_add_nc_u32 v12, v12, v13
000610 s_branch label_0620
000618 s_and_b64 exec, s[30:31], s[28:29]
00061c s_nop 0x0000
000620 s_add_i32 s30, s50, s32
000624 v_add_nc_u32 v13, s30, v12
000628 s_lshl_b32 s30, s32, 4
00062c s_add_i32 s32, s32, 1
000630 s_lshl_b32 s30, s51, s30
000634 buffer_load_format_d16_x v14, v13, s[8:11], 0 idxen
00063c v_add_nc_u32 v13, 1, v13
000640 buffer_load_format_d16_x v13, v13, s[8:11], 0 idxen
000648 s_waitcnt vmcnt(1)
00064c v_lshrrev_b32 v14, s55, v14 src1_sel:WORD_0
000654 s_waitcnt vmcnt(0)
000658 v_lshlrev_b32 v13, 8, v13
00065c v_and_or_b32 v13, v13, lit(0x0000ff00), v14
000668 v_add_nc_u32 v13, s52, v13
00066c buffer_load_format_d16_x v13, v13, s[12:15], 0 idxen
000674 s_waitcnt vmcnt(0)
000678 v_pack_b32_f16 v13, v13, v13
000680 v_bfi_b32 v18, s30, v13, v18
000688 s_mov_b64 s[30:31], exec
00068c v_cmpx_eq_u32 exec, s32, v9
000690 s_andn2_b64 s[28:29], s[28:29], exec
000694 s_cbranch_scc1 label_0618
000698 s_mov_b64 exec, s[24:25]
00069c s_mov_b64 s[24:25], exec
0006a0 v_cmpx_eq_u32 exec, 3, v11
0006a4 s_cbranch_execz label_06D8
0006a8 s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), lit(0x00000000)
0006b0 v_add_f16 v11, v18, v18 src0_sel:WORD_1
0006b8 v_add3_u32 v10, v10, v3, s52
0006c0 v_pack_b32_f16 v11, v11, v11
0006c8 v_mov_b32 v12, v11
0006cc buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
0006d4 s_nop 0x0000
0006d8 s_andn2_b64 exec, s[24:25], exec
0006dc s_cbranch_execz label_05B0
0006e0 s_mov_b64 s[26:27], exec
0006e4 v_cmpx_eq_u32 exec, 4, v11
0006e8 s_cbranch_execz label_0720
0006ec s_nop 0x0000
0006f0 s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), lit(0x00000000)
0006f8 v_sub_f16 v11, v18, v18 src1_sel:WORD_1
000700 v_add3_u32 v10, v10, v3, s52
000708 v_pack_b32_f16 v11, v11, v11
000710 v_mov_b32 v12, v11
000714 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
00071c s_nop 0x0000
000720 s_andn2_b64 exec, s[26:27], exec
000724 s_cbranch_execz label_05B0
000728 s_mov_b64 s[28:29], exec
00072c v_cmpx_eq_u32 exec, 5, v11
000730 s_cbranch_execz label_0768
000734 s_nop 0x0000
000738 s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), lit(0x00000000)
000740 v_mul_f16 v11, v18, v18 src0_sel:WORD_1
000748 v_add3_u32 v10, v10, v3, s52
000750 v_pack_b32_f16 v11, v11, v11
000758 v_mov_b32 v12, v11
00075c buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
000764 s_nop 0x0000
000768 s_andn2_b64 exec, s[28:29], exec
00076c s_cbranch_execz label_05B0
000770 s_mov_b64 s[30:31], exec
000774 v_cmpx_eq_u32 exec, 6, v11
000778 s_cbranch_execz label_07B0
00077c s_nop 0x0000
000780 v_rcp_f16 v11, v18 src0_sel:WORD_1
000788 v_add3_u32 v10, v10, v3, s52
000790 s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), lit(0x00000000)
000798 v_mul_f16 v11, v18, v11
00079c v_pack_b32_f16 v11, v11, v11
0007a4 v_mov_b32 v12, v11
0007a8 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
0007b0 s_andn2_b64 exec, s[30:31], exec
0007b4 s_cbranch_execz label_05B0
0007b8 s_mov_b64 s[32:33], exec
0007bc v_cmpx_eq_u32 exec, 7, v11
0007c0 s_cbranch_execz label_07F0
0007c4 s_nop 0x0000
0007c8 v_and_b32 v11, lit(0x00007fff), v18
0007d0 v_add3_u32 v10, v10, v3, s52
0007d8 v_pack_b32_f16 v11, v11, v11
0007e0 v_mov_b32 v12, v11
0007e4 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
0007ec s_nop 0x0000
0007f0 s_andn2_b64 exec, s[32:33], exec
0007f4 s_cbranch_execz label_05B0
0007f8 s_mov_b64 s[34:35], exec
0007fc v_cmpx_eq_u32 exec, 8, v11
000800 s_cbranch_execz label_0830
000804 s_nop 0x0000
000808 v_xor_b32 v11, lit(0x00008000), v18
000810 v_add3_u32 v10, v10, v3, s52
000818 v_pack_b32_f16 v11, v11, v11
000820 v_mov_b32 v12, v11
000824 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
00082c s_nop 0x0000
000830 s_andn2_b64 exec, s[34:35], exec
000834 s_cbranch_execz label_05B0
000838 s_mov_b64 s[36:37], exec
00083c v_cmpx_eq_u32 exec, 9, v11
000840 s_cbranch_execz label_0870
000844 s_nop 0x0000
000848 v_min_f16 v11, v18, v18 src1_sel:WORD_1
000850 v_add3_u32 v10, v10, v3, s52
000858 v_pack_b32_f16 v11, v11, v11
000860 v_mov_b32 v12, v11
000864 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
00086c s_nop 0x0000
000870 s_andn2_b64 exec, s[36:37], exec
000874 s_cbranch_execz label_05B0
000878 s_mov_b64 s[38:39], exec
00087c v_cmpx_eq_u32 exec, 10, v11
000880 s_cbranch_execz label_08B0
000884 s_nop 0x0000
000888 v_max_f16 v11, v18, v18 src1_sel:WORD_1
000890 v_add3_u32 v10, v10, v3, s52
000898 v_pack_b32_f16 v11, v11, v11
0008a0 v_mov_b32 v12, v11
0008a4 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
0008ac s_nop 0x0000
0008b0 s_andn2_b64 exec, s[38:39], exec
0008b4 s_cbranch_execz label_05B0
0008b8 s_mov_b64 s[40:41], exec
0008bc v_cmpx_eq_u32 exec, 11, v11
0008c0 s_cbranch_execz label_0900
0008c4 s_nop 0x0000
0008c8 s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), lit(0x00000000)
0008d0 v_mul_f16 v11, 0.15915494, v18
0008d4 v_add3_u32 v10, v10, v3, s52
0008dc v_trunc_f16 v11, v11
0008e0 v_fma_f16 v11, v18, 0.15915494, -v11
0008e8 v_sin_f16 v11, v11
0008ec v_pack_b32_f16 v11, v11, v11
0008f4 v_mov_b32 v12, v11
0008f8 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
000900 s_andn2_b64 exec, s[40:41], exec
000904 s_cbranch_execz label_05B0
000908 s_mov_b64 s[42:43], exec
00090c v_cmpx_eq_u32 exec, 12, v11
000910 s_cbranch_execz label_0950
000914 s_nop 0x0000
000918 s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), lit(0x00000000)
000920 v_mul_f16 v11, 0.15915494, v18
000924 v_add3_u32 v10, v10, v3, s52
00092c v_trunc_f16 v11, v11
000930 v_fma_f16 v11, v18, 0.15915494, -v11
000938 v_cos_f16 v11, v11
00093c v_pack_b32_f16 v11, v11, v11
000944 v_mov_b32 v12, v11
000948 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
000950 s_andn2_b64 exec, s[42:43], exec
000954 s_cbranch_execz label_05B0
000958 s_mov_b64 s[44:45], exec
00095c v_cmpx_eq_u32 exec, 13, v11
000960 s_cbranch_execz label_09B0
000964 s_nop 0x0000
000968 s_setreg_imm32_b32 hwreg(HW_REG_MODE, 2, 2), lit(0x00000000)
000970 v_mul_f16 v11, 0.15915494, v18
000974 v_add3_u32 v10, v10, v3, s52
00097c v_trunc_f16 v11, v11
000980 v_fma_f16 v11, v18, 0.15915494, -v11
000988 v_cos_f16 v12, v11
00098c v_sin_f16 v11, v11
000990 v_rcp_f16 v12, v12
000994 v_mul_f16 v11, v11, v12
000998 v_pack_b32_f16 v11, v11, v11
0009a0 v_mov_b32 v12, v11
0009a4 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
0009ac s_nop 0x0000
0009b0 s_andn2_b64 exec, s[44:45], exec
0009b4 s_cbranch_execz label_05B0
0009b8 s_mov_b64 s[46:47], exec
0009bc v_cmpx_eq_u32 exec, 14, v11
0009c0 s_cbranch_execz label_05B0
0009c4 s_nop 0x0000
0009c8 v_sqrt_f16 v11, v18
0009cc v_add3_u32 v10, v10, v3, s52
0009d4 v_pack_b32_f16 v11, v11, v11
0009dc v_mov_b32 v12, v11
0009e0 buffer_store_format_d16_xyzw v[11:12], v10, s[12:15], 0 idxen
0009e8 s_branch label_05B0
0009f0 s_mov_b64 exec, s[2:3]
0009f4 s_add_i32 s56, s56, 1
0009f8 v_cmp_eq_u32 vcc, s56, v2
0009fc s_cbranch_vccz label_0290
000a00 s_endpgm

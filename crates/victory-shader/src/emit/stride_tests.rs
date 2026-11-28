//! End-to-end tests of descriptors whose emission needs more than one
//! binding: a buffer read by element through the resource heap (no
//! used-resource entry, so no stride; the view-stride table gives it), and
//! one of two immediate samplers chosen by uniform control flow. Synthetic
//! GFX10 programs lowered to DXIL, validated by `dxil.dll` when present,
//! and run on the host GPU and WARP. (From Marvisak/VIctory 4243a96a and
//! earlier, adapted to this tree's test host.)

use windows::Win32::Graphics::Direct3D12::D3D12_SAMPLER_DESC;

use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT, DXGI_FORMAT_R16_FLOAT, DXGI_FORMAT_R16_UINT, DXGI_FORMAT_R16G16B16A16_FLOAT,
    DXGI_FORMAT_R16G16B16A16_UINT,
};

use super::host::{Dispatch, Host, Root, Stride, View};
use super::{HostShader, StaticSampler, VIEW_INTEGER, lower, validator};
use super::shader::SLOT_STRIDES as VIEW_STRIDES;
use crate::native::{
    ComputeIo, HwStage, NativeProgram, ResourceType, RootParam, RootType, StageIo, UsedResource,
};
use crate::{io, ir, resource, structure};

/// User data: s0 the heap index of a structured buffer (a root constant),
/// s1 the resource heap, s2 a table with a raw UAV. Each lane stores dword
/// 1 of element `lane` to dword `lane` of the UAV.
const HEAP_ELEMENT_WAVE32: &[u32] = &[
    0x8F04_8500, // s_lshl_b32 s4, s0, 5
    0xBE86_0301, // s_mov_b32 s6, s1
    0xBE87_0380, // s_mov_b32 s7, 0
    0xF408_0203,
    0x0800_0000, // s_load_dwordx4 s[8:11], s[6:7], s4
    0xBE8C_0302, // s_mov_b32 s12, s2
    0xBE8D_0380, // s_mov_b32 s13, 0
    0xF408_0406,
    0xFA00_0000, // s_load_dwordx4 s[16:19], s[12:13], 0x0
    0x3402_0082, // v_lshlrev_b32 v1, 2, v0
    0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
    0xE030_2004,
    0x8002_0200, // buffer_load_dword v2, v0, s[8:11], 0 idxen offset:4
    0xBF8C_3F70, // s_waitcnt vmcnt(0)
    0xE070_1000,
    0x8004_0201, // buffer_store_dword v2, v1, s[16:19], 0 offen
    0xBF81_0000, // s_endpgm
];

/// User data: s0 a table with a 2x1 texture, s1 a root constant, s2 a table
/// with a raw UAV. The root constant picks the immediate sampler by a
/// branch, clamping (non-zero) or wrapping (zero); the program samples the
/// texture at u = 1.25 and stores red to dword 0 of the UAV.
const CHOSEN_SAMPLER_WAVE32: &[u32] = &[
    0xBE84_0300, // s_mov_b32 s4, s0
    0xBE85_0380, // s_mov_b32 s5, 0
    0xF40C_0202,
    0xFA00_0000, // s_load_dwordx8 s[8:15], s[4:5], 0x0
    0xBE86_0302, // s_mov_b32 s6, s2
    0xBE87_0380, // s_mov_b32 s7, 0
    0xF408_0403,
    0xFA00_0000, // s_load_dwordx4 s[16:19], s[6:7], 0x0
    0xBF06_8001, // s_cmp_eq_u32 s1, 0
    0xBF85_0006, // s_cbranch_scc1 -> 0x40
    0xBE94_03FF,
    0x0000_0092, // s_mov_b32 s20, 0x92 (clamp x, y, z)
    0xBE95_0380, // s_mov_b32 s21, 0
    0xBE96_0380, // s_mov_b32 s22, 0
    0xBE97_0380, // s_mov_b32 s23, 0
    0xBF82_0004, // s_branch -> 0x50
    0xBE94_0380, // 0x40: s_mov_b32 s20, 0 (wrap)
    0xBE95_0380, // s_mov_b32 s21, 0
    0xBE96_0380, // s_mov_b32 s22, 0
    0xBE97_0380, // s_mov_b32 s23, 0
    0x7E00_02FF,
    0x3FA0_0000, // 0x50: v_mov_b32 v0, 1.25
    0x7E02_02FF,
    0x3F00_0000, // v_mov_b32 v1, 0.5
    0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
    0xF09C_0108,
    0x00A2_0200, // image_sample_lz v2, v[0:1], s[8:15], s[20:23] dmask:0x1 dim:2D
    0xBF8C_3F70, // s_waitcnt vmcnt(0)
    0x7E06_0280, // v_mov_b32 v3, 0
    0xE070_1000,
    0x8004_0203, // buffer_store_dword v2, v3, s[16:19], 0 offen
    0xBF81_0000, // s_endpgm
];

/// User data: s0 a table with a raw SRV, s2 a table with a raw UAV. Each
/// lane loads the half at byte `2 × lane` and stores it to dword `lane`.
const HALF_LOAD_WAVE32: &[u32] = &[
    0xBE84_0300, // s_mov_b32 s4, s0
    0xBE85_0380, // s_mov_b32 s5, 0
    0xF408_0202,
    0xFA00_0000, // s_load_dwordx4 s[8:11], s[4:5], 0x0
    0xBE8C_0302, // s_mov_b32 s12, s2
    0xBE8D_0380, // s_mov_b32 s13, 0
    0xF408_0406,
    0xFA00_0000, // s_load_dwordx4 s[16:19], s[12:13], 0x0
    0x3402_0081, // v_lshlrev_b32 v1, 1, v0
    0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
    0xE028_1000,
    0x8002_0201, // buffer_load_ushort v2, v1, s[8:11], 0 offen
    0xBF8C_3F70, // s_waitcnt vmcnt(0)
    0x3406_0082, // v_lshlrev_b32 v3, 2, v0
    0xE070_1000,
    0x8004_0203, // buffer_store_dword v2, v3, s[16:19], 0 offen
    0xBF81_0000, // s_endpgm
];

/// User data: s2 a table with a raw UAV. Each lane stores its index as the
/// half at byte `2 × lane` (two lanes share each dword).
const HALF_STORE_WAVE32: &[u32] = &[
    0xBE8C_0302, // s_mov_b32 s12, s2
    0xBE8D_0380, // s_mov_b32 s13, 0
    0xF408_0406,
    0xFA00_0000, // s_load_dwordx4 s[16:19], s[12:13], 0x0
    0x3402_0081, // v_lshlrev_b32 v1, 1, v0
    0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
    0xE068_1000,
    0x8004_0001, // buffer_store_short v0, v1, s[16:19], 0 offen
    0xBF81_0000, // s_endpgm
];

fn param(root: RootType, user_data: u8) -> RootParam {
    RootParam {
        root,
        table_offset_dwords: 0,
        sgprs: 1,
        base_register: 0,
        user_data,
        slot: user_data,
    }
}

/// An entry at offset 0 of the table in user data `user_data`.
fn entry(kind: ResourceType, dwords: u8, user_data: u8) -> UsedResource {
    UsedResource {
        kind,
        root: RootType::Table,
        table_offset_dwords: 0,
        lower_bound: 0,
        stride: 0,
        dwords,
        user_data,
        slot: user_data,
    }
}

fn build(
    words: &[u32],
    layout: Vec<RootParam>,
    used: Vec<UsedResource>,
    threads: u32,
) -> HostShader {
    let native = NativeProgram {
        stage: HwStage::Cs,
        wave64: false,
        vgprs: 8,
        layout,
        used,
        io: StageIo::Cs(ComputeIo {
            rsrc2: 3 << 1,
            threads: [threads, 1, 1],
        }),
        code: words.iter().flat_map(|w| w.to_le_bytes()).collect(),
    };
    let p = ir::build(&native.code, native.wave64, native.vgprs).expect("ir::build");
    let st = structure::structure(&p).expect("structure");
    let res = resource::track(&p, &native.layout, native.stage, Some(&st)).expect("track");
    let io = io::raise(&p, &native).expect("io::raise");
    let lowered = lower::lower(&lower::Parts {
        native: &native,
        p: &p,
        st: &st,
        io: &io,
        res: &res,
        inputs: Vec::new(),
        outputs: Vec::new(),
        prims: Vec::new(),
        mesh_stride: 0,
    })
    .expect("lower");
    let shader = HostShader {
        stage: HwStage::Cs,
        dxil: lowered.dxil,
        user_data: lowered.user_data,
        static_samplers: lowered
            .samplers
            .iter()
            .map(|&w| StaticSampler::from_words(w))
            .collect(),
        samplers: lowered.samplers,
        root_cbvs: lowered.root_cbvs,
        root_srvs: lowered.root_srvs,
        root_uavs: lowered.root_uavs,
        root_indexed_views: Vec::new(),
    };
    if let Ok(mut v) = validator::Validator::load(validator::Validator::default_path().as_deref()) {
        v.validate(&mut shader.dxil.clone())
            .expect("DXIL validation failed");
    } else {
        eprintln!("no dxil.dll; validation skipped");
    }
    shader
}

#[test]
fn a_heap_buffer_read_by_element_takes_the_views_stride() {
    let shader = build(
        HEAP_ELEMENT_WAVE32,
        vec![
            param(RootType::Constants, 0),
            param(RootType::ResourceHeap, 1),
            param(RootType::Table, 2),
        ],
        vec![entry(ResourceType::Uav, 4, 2)],
        32,
    );
    assert_eq!(shader.root_srvs, [VIEW_STRIDES]);
    // 32 elements of 12 bytes: (100 + e, 200 + e, 300 + e).
    let data: Vec<u32> = (0..32).flat_map(|e| [100 + e, 200 + e, 300 + e]).collect();
    let views = [
        View::RawUav(32),
        View::Buffer {
            data: &data,
            stride: Stride::Structured(12),
        },
    ];
    let _one = super::valu_tests::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut ran = 0;
    for (label, warp) in [("hardware", false), ("warp", true)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {label} device; skipped");
            continue;
        };
        let (root, pso) = host
            .compute_pipeline(&shader)
            .unwrap_or_else(|e| panic!("{label}: compute_pipeline failed: {e}"));
        let mut ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
        for u in &shader.user_data {
            ud[u.index as usize] = match u.root {
                // The buffer is at heap index 1, the UAV's table at 0.
                RootType::Constants => 1,
                RootType::Table => 0,
                other => panic!("unexpected user data {other:?}"),
            };
        }
        let words = host
            .dispatch(
                &root,
                &pso,
                &Dispatch {
                    // User data, then the stride table: heap index 1 holds
                    // 12-byte elements.
                    roots: vec![
                        (0, Root::Constants(ud)),
                        (
                            1,
                            Root::View {
                                srv: true,
                                data: vec![4, 12],
                            },
                        ),
                    ],
                    views: &views,
                    samplers: &[],
                    groups: [1, 1, 1],
                },
            )
            .unwrap_or_else(|e| panic!("{label}: dispatch failed: {e}"));
        let want: Vec<u32> = (0..32).map(|l| 200 + l).collect();
        assert_eq!(words[0], want, "{label}");
        ran += 1;
    }
    assert!(ran > 0, "neither hardware nor WARP SM 6.6 device available");
}

/// `buffer_load_ushort`: the half at its byte address, zero-extended (the
/// BVH builder reads 16-bit fields this way).
#[test]
fn a_half_buffer_load_reads_the_half_at_its_address() {
    let shader = build(
        HALF_LOAD_WAVE32,
        vec![param(RootType::Table, 0), param(RootType::Table, 2)],
        vec![entry(ResourceType::Srv, 4, 0), entry(ResourceType::Uav, 4, 2)],
        32,
    );
    // 32 halves 0x8000 + 3 × lane, two per dword (low half first).
    let half = |l: u32| 0x8000 + 3 * l;
    let data: Vec<u32> = (0..16).map(|k| half(2 * k) | half(2 * k + 1) << 16).collect();
    let views = [
        View::Buffer {
            data: &data,
            stride: Stride::Raw,
        },
        View::RawUav(32),
    ];
    let _one = super::valu_tests::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut ran = 0;
    for (label, warp) in [("hardware", false), ("warp", true)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {label} device; skipped");
            continue;
        };
        let (root, pso) = host
            .compute_pipeline(&shader)
            .unwrap_or_else(|e| panic!("{label}: compute_pipeline failed: {e}"));
        let mut ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
        for u in &shader.user_data {
            // The SRV's table at heap index 0, the UAV's at 1.
            ud[u.index as usize] = if u.slot == 0 { 0 } else { 32 };
        }
        let words = host
            .dispatch(
                &root,
                &pso,
                &Dispatch {
                    roots: vec![(0, Root::Constants(ud))],
                    views: &views,
                    samplers: &[],
                    groups: [1, 1, 1],
                },
            )
            .unwrap_or_else(|e| panic!("{label}: dispatch failed: {e}"));
        let want: Vec<u32> = (0..32).map(half).collect();
        assert_eq!(words[0], want, "{label}");
        ran += 1;
    }
    assert!(ran > 0, "neither hardware nor WARP SM 6.6 device available");
}

/// `buffer_store_short`: each lane's half lands at its byte address and
/// leaves the other half of the dword alone.
#[test]
fn half_buffer_stores_leave_the_other_half_alone() {
    let shader = build(
        HALF_STORE_WAVE32,
        vec![param(RootType::Table, 2)],
        vec![entry(ResourceType::Uav, 4, 2)],
        32,
    );
    let views = [View::RawUav(16)];
    let _one = super::valu_tests::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut ran = 0;
    for (label, warp) in [("hardware", false), ("warp", true)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {label} device; skipped");
            continue;
        };
        let (root, pso) = host
            .compute_pipeline(&shader)
            .unwrap_or_else(|e| panic!("{label}: compute_pipeline failed: {e}"));
        let ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
        let words = host
            .dispatch(
                &root,
                &pso,
                &Dispatch {
                    roots: vec![(0, Root::Constants(ud))],
                    views: &views,
                    samplers: &[],
                    groups: [1, 1, 1],
                },
            )
            .unwrap_or_else(|e| panic!("{label}: dispatch failed: {e}"));
        let want: Vec<u32> = (0..16).map(|k| (2 * k) | ((2 * k + 1) << 16)).collect();
        assert_eq!(words[0], want, "{label}");
        ran += 1;
    }
    assert!(ran > 0, "neither hardware nor WARP SM 6.6 device available");
}

#[test]
fn a_sampler_chosen_by_a_uniform_branch_samples_as_chosen() {
    let shader = build(
        CHOSEN_SAMPLER_WAVE32,
        vec![
            param(RootType::Table, 0),
            param(RootType::Constants, 1),
            param(RootType::Table, 2),
        ],
        vec![
            entry(ResourceType::Srv, 8, 0),
            entry(ResourceType::Uav, 4, 2),
        ],
        1,
    );
    assert_eq!(shader.samplers.len(), 2);
    // Red 1 at u < 0.5, 2 from there: u = 1.25 wraps to 0.25, clamps to 1.
    let texels = [[1.0f32, 0.0, 0.0, 1.0], [2.0, 0.0, 0.0, 1.0]];
    let views = [View::Texture(2, 1, &texels), View::RawUav(1)];
    let samplers: [D3D12_SAMPLER_DESC; 0] = [];
    let _one = super::valu_tests::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut ran = 0;
    for (label, warp) in [("hardware", false), ("warp", true)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {label} device; skipped");
            continue;
        };
        let (root, pso) = host
            .compute_pipeline(&shader)
            .unwrap_or_else(|e| panic!("{label}: compute_pipeline failed: {e}"));
        for (clamp, want) in [(1, 2.0f32), (0, 1.0)] {
            let mut ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
            for u in &shader.user_data {
                ud[u.index as usize] = match (u.root, u.slot) {
                    (RootType::Table, 0) => 0,
                    (RootType::Constants, 1) => clamp,
                    // The UAV at heap index 1: 32 bytes in.
                    (RootType::Table, 2) => 32,
                    other => panic!("unexpected user data {other:?}"),
                };
            }
            let words = host
                .dispatch(
                    &root,
                    &pso,
                    &Dispatch {
                        roots: vec![(0, Root::Constants(ud))],
                        views: &views,
                        samplers: &samplers,
                        groups: [1, 1, 1],
                    },
                )
                .unwrap_or_else(|e| panic!("{label}: dispatch failed: {e}"));
            assert_eq!(f32::from_bits(words[0][0]), want, "{label}, clamp {clamp}");
        }
        ran += 1;
    }
    assert!(ran > 0, "neither hardware nor WARP SM 6.6 device available");
}
/// User data: s0 a table with a typed buffer UAV, s1 a table with a raw
/// buffer of 2 dwords a lane, s2 a table with a raw UAV. Each lane stores
/// its 4 halves to element `lane` of the typed view (`_d16`), loads them
/// back the same way and stores what it read to dwords `2 lane, 2 lane + 1`
/// of the raw UAV.
const D16_ROUND_TRIP_WAVE32: &[u32] = &[
    0xBE84_0300, // s_mov_b32 s4, s0
    0xBE85_0380, // s_mov_b32 s5, 0
    0xF408_0202,
    0xFA00_0000, // s_load_dwordx4 s[8:11], s[4:5], 0x0
    0xBE86_0301, // s_mov_b32 s6, s1
    0xBE87_0380, // s_mov_b32 s7, 0
    0xF408_0303,
    0xFA00_0000, // s_load_dwordx4 s[12:15], s[6:7], 0x0
    0xBE94_0302, // s_mov_b32 s20, s2
    0xBE95_0380, // s_mov_b32 s21, 0
    0xF408_040A,
    0xFA00_0000, // s_load_dwordx4 s[16:19], s[20:21], 0x0
    0x3406_0083, // v_lshlrev_b32 v3, 3, v0
    0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
    0xE034_1000,
    0x8003_0103, // buffer_load_dwordx2 v[1:2], v3, s[12:15], 0 offen
    0xBF8C_3F70, // s_waitcnt vmcnt(0)
    0xE21C_2000,
    0x8002_0100, // buffer_store_format_d16_xyzw v[1:2], v0, s[8:11], 0 idxen
    0xE20C_2000,
    0x8002_0400, // buffer_load_format_d16_xyzw v[4:5], v0, s[8:11], 0 idxen
    0xBF8C_3F70, // s_waitcnt vmcnt(0)
    0xE074_1000,
    0x8004_0403, // buffer_store_dwordx2 v[4:5], v3, s[16:19], 0 offen
    0xBF81_0000, // s_endpgm
];

/// User data: s0 a table with a typed buffer SRV, s1 a table with a raw UAV.
/// Each lane loads element `lane` (`_d16_x`) and stores the dword it got to
/// dword `lane` of the raw UAV.
const D16_X_LOAD_WAVE32: &[u32] = &[
    0xBE84_0300, // s_mov_b32 s4, s0
    0xBE85_0380, // s_mov_b32 s5, 0
    0xF408_0202,
    0xFA00_0000, // s_load_dwordx4 s[8:11], s[4:5], 0x0
    0xBE86_0301, // s_mov_b32 s6, s1
    0xBE87_0380, // s_mov_b32 s7, 0
    0xF408_0403,
    0xFA00_0000, // s_load_dwordx4 s[16:19], s[6:7], 0x0
    0x3406_0082, // v_lshlrev_b32 v3, 2, v0
    0x7E08_0280, // v_mov_b32 v4, 0
    0xBF8C_C07F, // s_waitcnt lgkmcnt(0)
    0xE200_2000,
    0x8002_0400, // buffer_load_format_d16_x v4, v0, s[8:11], 0 idxen
    0xBF8C_3F70, // s_waitcnt vmcnt(0)
    0xE070_1000,
    0x8004_0403, // buffer_store_dword v4, v3, s[16:19], 0 offen
    0xBF81_0000, // s_endpgm
];

/// Runs `shader` (user data: tables at heap indices 0, 1, 2 in order) on
/// hardware and WARP with `views` and the view-stride table `strides`;
/// each adapter's UAV contents.
fn run_tables(shader: &HostShader, views: &[View], strides: Vec<u32>) -> Vec<(&'static str, Vec<Vec<u32>>)> {
    assert_eq!(shader.root_srvs, [VIEW_STRIDES]);
    let _one = super::valu_tests::ONE_AT_A_TIME
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut out = Vec::new();
    for (label, warp) in [("hardware", false), ("warp", true)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no SM 6.6 {label} device; skipped");
            continue;
        };
        let (root, pso) = host
            .compute_pipeline(shader)
            .unwrap_or_else(|e| panic!("{label}: compute_pipeline failed: {e}"));
        let mut ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
        for u in &shader.user_data {
            // Table k is the view at heap index k (32 bytes a view).
            ud[u.index as usize] = 32 * u32::from(u.slot);
        }
        let words = host
            .dispatch(
                &root,
                &pso,
                &Dispatch {
                    roots: vec![(0, Root::Constants(ud)), (1, Root::View { srv: true, data: strides.clone() })],
                    views,
                    samplers: &[],
                    groups: [1, 1, 1],
                },
            )
            .unwrap_or_else(|e| panic!("{label}: dispatch failed: {e}"));
        out.push((label, words));
    }
    assert!(!out.is_empty(), "neither hardware nor WARP SM 6.6 device available");
    out
}

/// 16-bit typed stores and loads (`_d16`) through views of integer formats
/// pass the bits (the console's buffer format decides the conversion; d16
/// only packs 16-bit results), and through float views convert as halves:
/// Grand Theft Auto VI's face network keeps its halves in UINT views.
#[test]
#[ignore = "needs VICTORY_D16_TABLES=1 (a Linux default of the app; tests read the environment)"]
fn d16_typed_buffer_accesses_pass_bits_through_integer_views() {
    let shader = build(
        D16_ROUND_TRIP_WAVE32,
        vec![
            param(RootType::Table, 0),
            param(RootType::Table, 1),
            param(RootType::Table, 2),
        ],
        vec![
            entry(ResourceType::Uav, 4, 0),
            entry(ResourceType::Srv, 4, 1),
            entry(ResourceType::Uav, 4, 2),
        ],
        32,
    );
    // Lane l: negative zero and small, signalling NaN, denormal and
    // all-ones patterns as bits; normal halves for the float view.
    let bits: Vec<u32> = (0..32u32)
        .flat_map(|l| [(0x8000 | l) | (0x7C01 + l) << 16, (1 + l) | (0xFFFF - l) << 16])
        .collect();
    let halves: Vec<u32> = (0..32u32)
        .flat_map(|l| [(0x3C00 + l) | (0xC000 + 3 * l) << 16, (0x1400 + l) | (0x5BFF - l) << 16])
        .collect();
    let cases: [(DXGI_FORMAT, u32, &[u32]); 2] = [
        (DXGI_FORMAT_R16G16B16A16_UINT, 8 | VIEW_INTEGER, &bits),
        (DXGI_FORMAT_R16G16B16A16_FLOAT, 8, &halves),
    ];
    for (format, stride, data) in cases {
        let views = [
            View::TypedUav(format, 32, 8),
            View::Buffer { data, stride: Stride::Raw },
            View::RawUav(64),
        ];
        for (label, words) in run_tables(&shader, &views, vec![stride, 4, 4]) {
            assert_eq!(words[0], data, "{label} {format:?}: the typed view's bytes");
            assert_eq!(words[1], data, "{label} {format:?}: what the loads read");
        }
    }
}

/// A one-channel `_d16_x` load from a typed SRV: an integer view's 16 bits
/// as they are, a float view's half as it is.
#[test]
fn d16_x_loads_read_r16_uint_and_r16_float_views() {
    let shader = build(
        D16_X_LOAD_WAVE32,
        vec![param(RootType::Table, 0), param(RootType::Table, 1)],
        vec![entry(ResourceType::Srv, 4, 0), entry(ResourceType::Uav, 4, 1)],
        32,
    );
    let pack = |h: &dyn Fn(u32) -> u32| -> Vec<u32> { (0..16u32).map(|k| h(2 * k) | h(2 * k + 1) << 16).collect() };
    let uint = |l: u32| 0xF000 | l;
    let half = |l: u32| 0x3C00 + 5 * l;
    let cases: [(DXGI_FORMAT, u32, Vec<u32>, Vec<u32>); 2] = [
        (DXGI_FORMAT_R16_UINT, 2 | VIEW_INTEGER, pack(&uint), (0..32).map(uint).collect()),
        (DXGI_FORMAT_R16_FLOAT, 2, pack(&half), (0..32).map(half).collect()),
    ];
    for (format, stride, data, want) in cases {
        let views = [View::Buffer { data: &data, stride: Stride::Format(format, 2) }, View::RawUav(32)];
        for (label, words) in run_tables(&shader, &views, vec![stride, 4]) {
            assert_eq!(words[0], want, "{label} {format:?}");
        }
    }
}

/// A half as bits, for values a half holds exactly.
fn half_bits(f: f32) -> u32 {
    if f == 0.0 {
        return 0;
    }
    let b = f.to_bits();
    let sign = (b >> 16) & 0x8000;
    let exp = ((b >> 23) & 0xff) as i32 - 127 + 15;
    assert!((1..31).contains(&exp) && b & 0x1fff == 0, "{f} is not an exact normal half");
    sign | (exp as u32) << 10 | (b >> 13) & 0x3ff
}

/// The title's own programs 164a8fa9 (a * b) and 13c8daa0 (a + b) of the
/// face network (CLAUDE.md 7c), from containers a run saved
/// (`VICTORY_SHADER_SAVE`) in `VICTORY_FACE_DIR`: each lane `t` reads
/// element `2*c3 + t` of the view at table dword 0 and `2*c2 + t` of the one
/// at dword 16, and writes the halves' product or sum to element `2*c0 + t`
/// of the one at dword 8, all R16G16B16A16_UINT views with `_d16` accesses.
#[test]
#[ignore = "needs VICTORY_FACE_DIR with the title's containers"]
fn face_network_elementwise_programs_compute_on_halves() {
    let Some(dir) = std::env::var_os("VICTORY_FACE_DIR") else {
        eprintln!("VICTORY_FACE_DIR unset; skipped");
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    // 64 elements of four halves: a = 1..8 and negatives, b = 0.5, 2, -0.25, 3.
    let a: Vec<f32> = (0..256).map(|i| ((i % 8) + 1) as f32 * if i % 3 == 0 { -1.0 } else { 1.0 }).collect();
    let b: Vec<f32> = (0..256).map(|i| [0.5, 2.0, -0.25, 3.0][i % 4]).collect();
    let pack = |v: &[f32]| -> Vec<u32> { v.chunks(2).map(|p| half_bits(p[0]) | half_bits(p[1]) << 16).collect() };
    let (pa, pb) = (pack(&a), pack(&b));
    for (hash, op) in [("164a8fa92a2c699f", '*'), ("13c8daa0bad76f2a", '+')] {
        let bytes = std::fs::read(dir.join(format!("{hash}.compute.cdxil"))).expect("container");
        let shader = super::translate(&bytes).expect("translate");
        eprintln!("{hash}: user data {:?}, root srvs {:?}", shader.user_data, shader.root_srvs);
        let want: Vec<f32> = a.iter().zip(&b).map(|(x, y)| if op == '*' { x * y } else { x + y }).collect();
        let want = pack(&want);
        let _one = super::valu_tests::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
        for (label, warp) in [("hardware", false), ("warp", true)] {
            let Ok(host) = Host::new(warp) else {
                eprintln!("no SM 6.6 {label} device; skipped");
                continue;
            };
            let (root, pso) = host.compute_pipeline(&shader).unwrap_or_else(|e| panic!("{label}: {e}"));
            let mut ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
            for u in &shader.user_data {
                // The table at view 0; constants c0, c1, c2 = 0, count = 64.
                ud[u.index as usize] = match u.root {
                    RootType::Constants if u.dword == 3 => 64,
                    _ => 0,
                };
            }
            let views = [
                View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &pa, 8),
                View::TypedUav(DXGI_FORMAT_R16G16B16A16_UINT, 64, 8),
                View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &pb, 8),
            ];
            let int = 8 | VIEW_INTEGER;
            let mut roots = vec![(0, Root::Constants(ud))];
            if !shader.root_srvs.is_empty() {
                roots.push((1, Root::View { srv: true, data: vec![int, int, int] }));
            }
            let words = host
                .dispatch(&root, &pso, &Dispatch { roots, views: &views, samplers: &[], groups: [1, 1, 1] })
                .unwrap_or_else(|e| panic!("{label}: dispatch failed: {e}"));
            let got = &words[1];
            let bad: Vec<usize> = (0..want.len()).filter(|&i| got[i] != want[i]).collect();
            eprintln!("{hash} {label}: {} of {} words wrong; first: {:?}", bad.len(), want.len(),
                bad.iter().take(6).map(|&i| (i, format!("{:08x}", pa[i]), format!("{:08x}", pb[i]), format!("{:08x}", want[i]), format!("{:08x}", got[i]))).collect::<Vec<_>>());
            assert!(bad.is_empty(), "{hash} {label}: the halves' {op} is wrong");
        }
    }
}

/// Runs the title's face-network program `hash` (`VICTORY_FACE_DIR`, as
/// above) on the hardware device: its one table at view 0 over `views`,
/// root constants all 0 but `constants` (by dword). The words of each view.
fn run_face_program(hash: &str, views: &[View], strides: Vec<u32>, constants: &[(u32, u32)], groups: [u32; 3]) -> Option<Vec<Vec<u32>>> {
    let dir = std::path::PathBuf::from(std::env::var_os("VICTORY_FACE_DIR")?);
    let bytes = std::fs::read(dir.join(format!("{hash}.compute.cdxil"))).expect("container");
    let shader = super::translate(&bytes).expect("translate");
    eprintln!("{hash}: user data {:?}", shader.user_data);
    let _one = super::valu_tests::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let Ok(host) = Host::new(false) else {
        eprintln!("no SM 6.6 hardware device; skipped");
        return None;
    };
    let (root, pso) = host.compute_pipeline(&shader).unwrap_or_else(|e| panic!("{hash}: {e}"));
    let mut ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
    for u in &shader.user_data {
        if u.root == RootType::Constants {
            ud[u.index as usize] = constants.iter().find(|(d, _)| *d == u.dword).map_or(0, |(_, v)| *v);
        }
    }
    let mut roots = vec![(0, Root::Constants(ud))];
    if !shader.root_srvs.is_empty() {
        // The view-stride table, a dword per view.
        roots.push((1, Root::View { srv: true, data: strides }));
    }
    let words = host
        .dispatch(&root, &pso, &Dispatch { roots, views, samplers: &[], groups })
        .unwrap_or_else(|e| panic!("{hash}: dispatch failed: {e}"));
    Some(words)
}

/// Halves near enough: within 1% or 0.002.
fn halves_near(got: u16, want: f32) -> bool {
    let g = super::valu_tests::f16_to_f32(got);
    (g - want).abs() <= 0.01 * want.abs() + 0.002
}

/// The title's SiLU of the face network (a06ef094): element `2*c2 + t` of
/// the view at table dword 8 to element `2*c0 + t` of the one at dword 0,
/// for `t < 2*c1`, as x / (1 + exp(-max(x, -10))), on R16G16B16A16 halves;
/// c0..c2 from the constant buffer at dword 16.
#[test]
#[ignore = "needs VICTORY_FACE_DIR with the title's containers"]
fn face_network_silu() {
    let x: Vec<f32> = (0..256).map(|i| (i as f32 - 128.0) / 16.0).collect();
    let packed: Vec<u32> = x.chunks(2).map(|p| half_bits(p[0]) | half_bits(p[1]) << 16).collect();
    let mut cb = [0u32; 64];
    cb[1] = 32;
    let views = [
        View::TypedUav(DXGI_FORMAT_R16G16B16A16_UINT, 64, 8),
        View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &packed, 8),
        View::Cbv(&cb),
    ];
    let Some(words) = run_face_program("a06ef09446bd6e70", &views, vec![8 | VIEW_INTEGER, 8 | VIEW_INTEGER, 0], &[], [1, 1, 1]) else { return };
    let got = &words[0];
    let mut bad = vec![];
    for (i, &v) in x.iter().enumerate() {
        let want = v / (1.0 + (-v.max(-10.0)).exp());
        let h = (got[i / 2] >> (16 * (i % 2))) as u16;
        if !halves_near(h, want) {
            bad.push((i, v, want, super::valu_tests::f16_to_f32(h)));
        }
    }
    eprintln!("silu: {} of {} wrong; first {:?}", bad.len(), x.len(), &bad[..bad.len().min(8)]);
    assert!(bad.is_empty());
}

/// The title's clamp of the face network (21e30428): as the SiLU's layout,
/// each half between the low halves of constant words 6 and 7 (`sel_lo`:
/// both halves of the packed min/max take the low one; the high halves
/// hold something else here, to tell).
#[test]
#[ignore = "needs VICTORY_FACE_DIR with the title's containers"]
fn face_network_clamp() {
    let x: Vec<f32> = (0..256).map(|i| (i as f32 - 128.0) / 64.0).collect();
    let packed: Vec<u32> = x.chunks(2).map(|p| half_bits(p[0]) | half_bits(p[1]) << 16).collect();
    let mut cb = [0u32; 64];
    cb[1] = 32;
    cb[6] = half_bits(-0.5) | half_bits(-1.5) << 16;
    cb[7] = half_bits(0.75) | half_bits(1.75) << 16;
    let views = [
        View::TypedUav(DXGI_FORMAT_R16G16B16A16_UINT, 64, 8),
        View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &packed, 8),
        View::Cbv(&cb),
    ];
    let int = 8 | VIEW_INTEGER;
    let Some(words) = run_face_program("21e30428bed8410d", &views, vec![int, int, 0], &[], [1, 1, 1]) else { return };
    let bad: Vec<_> = x
        .iter()
        .enumerate()
        .filter_map(|(i, &v)| {
            let h = (words[0][i / 2] >> (16 * (i % 2))) as u16;
            (!halves_near(h, v.clamp(-0.5, 0.75))).then(|| (i, v, super::valu_tests::f16_to_f32(h)))
        })
        .collect();
    eprintln!("clamp: {} of {} wrong; first {:?}", bad.len(), x.len(), &bad[..bad.len().min(8)]);
    assert!(bad.is_empty());
}

/// The title's TransposeVecMatMul of the face network (b22a16a1, wave64,
/// 256 threads): out[r] (all four halves of element `8*c0 + r` at dword 16)
/// = the sum over k < K of x[k] * M[r][k], x from element `2*c1` on at
/// dword 8, M row-major (K halves a row) from element `2*c2` at dword 0;
/// constants: c0..c3, then 1 (x is there), K, rows, chunk 0. Values whose
/// sums a half holds exactly.
#[test]
#[ignore = "needs VICTORY_FACE_DIR with the title's containers"]
fn face_network_transpose_vec_mat_mul() {
    const K: usize = 256;
    const ROWS: usize = 16;
    let x: Vec<f32> = (0..K).map(|k| [0.25, -0.5, 0.75, 1.0, -0.25][k % 5]).collect();
    let m: Vec<f32> = (0..ROWS * K).map(|i| [1.0, -1.0, 2.0, 0.5, 0.0, -2.0, 1.0][(i * 7 + i / K) % 7]).collect();
    let pack = |v: &[f32]| -> Vec<u32> { v.chunks(2).map(|p| half_bits(p[0]) | half_bits(p[1]) << 16).collect() };
    let (px, pm) = (pack(&x), pack(&m));
    let mut cb = [0u32; 64];
    cb[4] = 1;
    cb[5] = K as u32;
    cb[6] = ROWS as u32;
    let views = [
        View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &pm, 8),
        View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &px, 8),
        View::TypedUav(DXGI_FORMAT_R16G16B16A16_UINT, 16, 8),
        View::Cbv(&cb),
    ];
    let int = 8 | VIEW_INTEGER;
    let Some(words) = run_face_program("b22a16a178976e1b", &views, vec![int, int, int, 0], &[], [1, 1, 1]) else {
        return;
    };
    let mut bad = vec![];
    for r in 0..ROWS {
        let want: f32 = (0..K).map(|k| x[k] * m[r * K + k]).sum();
        let got = [words[2][2 * r], words[2][2 * r + 1]];
        let halves = [got[0] as u16, (got[0] >> 16) as u16, got[1] as u16, (got[1] >> 16) as u16];
        if !halves.iter().all(|&h| halves_near(h, want)) {
            bad.push((r, want, halves.map(super::valu_tests::f16_to_f32)));
        }
    }
    eprintln!("transpose vec-mat-mul: {} of {ROWS} rows wrong; {:?}", bad.len(), &bad[..bad.len().min(6)]);
    assert!(bad.is_empty());
}

/// The title's VecMatMul of the face network (3d65925d, 4x64 threads):
/// out[n] = the sum over k < K of x[k] * M[k][n] for n < N, M row-major (N
/// halves a row) in an R16 view at dword 16 from element `8*c2`, x from
/// element `2*c1` at dword 8, out from element `2*c0` at dword 0 (four a
/// thread); constants c0..c3, 1, K, N, chunk 0. Threads past K or N leave
/// before the program's barriers (its LDS tree): K = 100 and N = 12 leave
/// most of them out, as the title's smaller layers do.
#[test]
#[ignore = "needs VICTORY_FACE_DIR with the title's containers"]
fn face_network_vec_mat_mul() {
    for (k_len, n_len) in [(100usize, 12usize), (256, 16), (37, 5)] {
        let x: Vec<f32> = (0..k_len.next_multiple_of(4)).map(|k| if k < k_len { [0.25, -0.5, 0.75, 1.0, -0.25][k % 5] } else { 0.0 }).collect();
        let m: Vec<f32> = (0..k_len * n_len).map(|i| [1.0, -1.0, 2.0, 0.5, 0.0, -2.0, 1.0][(i * 5 + i / n_len) % 7]).collect();
        let pack = |v: &[f32]| -> Vec<u32> { v.chunks(2).map(|p| half_bits(p[0]) | half_bits(*p.get(1).unwrap_or(&0.0)) << 16).collect() };
        let (px, pm) = (pack(&x), pack(&m));
        let mut cb = [0u32; 64];
        cb[4] = 1;
        cb[5] = k_len as u32;
        cb[6] = n_len as u32;
        let views = [
            View::TypedUav(DXGI_FORMAT_R16G16B16A16_UINT, 16, 8),
            View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &px, 8),
            View::DataUav(DXGI_FORMAT_R16_UINT, &pm, 2),
            View::Cbv(&cb),
        ];
        let int = VIEW_INTEGER;
        let Some(words) = run_face_program("3d65925d7cd4a39a", &views, vec![8 | int, 8 | int, 2 | int, 0], &[], [1, 1, 1]) else {
            return;
        };
        let mut bad = vec![];
        for n in 0..n_len {
            let want: f32 = (0..k_len).map(|k| x[k] * m[k * n_len + n]).sum();
            let h = (words[0][n / 2] >> (16 * (n % 2))) as u16;
            if !halves_near(h, want) {
                bad.push((n, want, super::valu_tests::f16_to_f32(h)));
            }
        }
        eprintln!("vec-mat-mul K={k_len} N={n_len}: {} of {n_len} wrong; {:?}", bad.len(), &bad[..bad.len().min(6)]);
        assert!(bad.is_empty());
    }
}

/// The vec-mat-muls' second chunk (constant word 7 = 1): K = 512, the
/// output holding the first 256's sums already; the program adds k in
/// [256, 512) to it (as the title runs inputs longer than 256 halves).
#[test]
#[ignore = "needs VICTORY_FACE_DIR with the title's containers"]
fn face_network_vec_mat_mul_second_chunk() {
    const K: usize = 512;
    let x: Vec<f32> = (0..K).map(|k| [0.25, -0.5, 0.75, 1.0, -0.25][k % 5]).collect();
    let pack = |v: &[f32]| -> Vec<u32> { v.chunks(2).map(|p| half_bits(p[0]) | half_bits(*p.get(1).unwrap_or(&0.0)) << 16).collect() };
    let int = VIEW_INTEGER;
    let mut cb = [0u32; 64];
    cb[4] = 1;
    cb[5] = K as u32;
    cb[7] = 1;
    // 3d65925d: N = 16 columns, M[k][n].
    {
        const N: usize = 16;
        let m: Vec<f32> = (0..K * N).map(|i| [1.0, -1.0, 2.0, 0.5, 0.0, -2.0, 1.0][(i * 5 + i / N) % 7]).collect();
        let first: Vec<f32> = (0..N).map(|n| (0..256).map(|k| x[k] * m[k * N + n]).sum()).collect();
        let mut cb = cb;
        cb[6] = N as u32;
        let (px, pm, pf) = (pack(&x), pack(&m), pack(&first));
        let views = [
            View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &pf, 8),
            View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &px, 8),
            View::DataUav(DXGI_FORMAT_R16_UINT, &pm, 2),
            View::Cbv(&cb),
        ];
        let Some(words) = run_face_program("3d65925d7cd4a39a", &views, vec![8 | int, 8 | int, 2 | int, 0], &[], [1, 1, 1]) else {
            return;
        };
        let bad: Vec<_> = (0..N)
            .filter_map(|n| {
                let want: f32 = (0..K).map(|k| x[k] * m[k * N + n]).sum();
                let h = (words[0][n / 2] >> (16 * (n % 2))) as u16;
                (!halves_near(h, want)).then(|| (n, want, super::valu_tests::f16_to_f32(h)))
            })
            .collect();
        eprintln!("vec-mat-mul second chunk: {} of {N} wrong; {:?}", bad.len(), &bad[..bad.len().min(6)]);
        assert!(bad.is_empty());
    }
    // b22a16a1: 16 rows, M[r][k]; out element r holds its sum in all four halves.
    {
        const ROWS: usize = 16;
        let m: Vec<f32> = (0..ROWS * K).map(|i| [1.0, -1.0, 2.0, 0.5, 0.0, -2.0, 1.0][(i * 7 + i / K) % 7]).collect();
        let first: Vec<f32> = (0..ROWS).flat_map(|r| [(0..256).map(|k| x[k] * m[r * K + k]).sum::<f32>(); 4]).collect();
        let mut cb = cb;
        cb[6] = ROWS as u32;
        let (px, pm, pf) = (pack(&x), pack(&m), pack(&first));
        let views = [
            View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &pm, 8),
            View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &px, 8),
            View::DataUav(DXGI_FORMAT_R16G16B16A16_UINT, &pf, 8),
            View::Cbv(&cb),
        ];
        let Some(words) = run_face_program("b22a16a178976e1b", &views, vec![8 | int, 8 | int, 8 | int, 0], &[], [1, 1, 1]) else {
            return;
        };
        let bad: Vec<_> = (0..ROWS)
            .filter_map(|r| {
                let want: f32 = (0..K).map(|k| x[k] * m[r * K + k]).sum();
                let h = words[2][2 * r] as u16;
                (!halves_near(h, want)).then(|| (r, want, super::valu_tests::f16_to_f32(h)))
            })
            .collect();
        eprintln!("transpose vec-mat-mul second chunk: {} of {ROWS} wrong; {:?}", bad.len(), &bad[..bad.len().min(6)]);
        assert!(bad.is_empty());
    }
}

/// A recorded dispatch of the title's Formula (0aa79340), replayed on the
/// hardware device and on WARP (`VICTORY_REPLAY_DIR`: `slots.txt`, one line
/// per table place in order, `<dword> <DXGI format> <file>` with format 0
/// for the constant buffer; files beside it). Prints where the two
/// devices' results differ: the same DXIL, so a difference is the host's.
#[test]
#[ignore = "needs VICTORY_FACE_DIR and VICTORY_REPLAY_DIR"]
fn face_network_formula_replay() {
    let (Some(face), Some(dir)) = (std::env::var_os("VICTORY_FACE_DIR"), std::env::var_os("VICTORY_REPLAY_DIR")) else {
        return;
    };
    let dir = std::path::PathBuf::from(dir);
    let bytes = std::fs::read(std::path::PathBuf::from(face).join("0aa7934094794dbf.compute.cdxil")).expect("container");
    let shader = super::translate(&bytes).expect("translate");
    let _ = std::fs::write(dir.join("formula.dxil"), &shader.dxil);
    let list = std::fs::read_to_string(dir.join("slots.txt")).expect("slots.txt");
    let mut places: Vec<(u32, u32, Vec<u32>)> = Vec::new();
    for line in list.lines().filter(|l| !l.trim().is_empty()) {
        let mut f = line.split_whitespace();
        let at: u32 = f.next().unwrap().parse().unwrap();
        let format: u32 = f.next().unwrap().parse().unwrap();
        let data = std::fs::read(dir.join(f.next().unwrap())).expect("slot file");
        let mut words: Vec<u32> = data.chunks(4).map(|c| {
            let mut w = [0u8; 4];
            w[..c.len()].copy_from_slice(c);
            u32::from_le_bytes(w)
        }).collect();
        if format == 0 {
            words.resize(words.len().max(64), 0);
        }
        places.push((at, format, words));
    }
    places.sort_by_key(|p| p.0);
    // Places over the same file are views of one memory: the later ones
    // alias the first (`slots.txt` names the file).
    let names: Vec<String> = {
        let mut lines: Vec<(u32, String)> = list
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| {
                let f: Vec<&str> = l.split_whitespace().collect();
                (f[0].parse().unwrap(), f[2].to_owned())
            })
            .collect();
        lines.sort_by_key(|l| l.0);
        lines.into_iter().map(|l| l.1).collect()
    };
    let views: Vec<View> = places
        .iter()
        .enumerate()
        .map(|(i, (_, format, words))| {
            let first = names.iter().position(|n| *n == names[i]).unwrap();
            let (dxgi, bytes) = match *format {
                12 => (DXGI_FORMAT_R16G16B16A16_UINT, 8),
                57 => (DXGI_FORMAT_R16_UINT, 2),
                0 => return View::Cbv(words),
                f => panic!("format {f}"),
            };
            if first < i { View::AliasUav(dxgi, bytes, first) } else { View::DataUav(dxgi, words, bytes) }
        })
        .collect();
    let strides: Vec<u32> = places
        .iter()
        .map(|(_, f, _)| match f {
            12 => 8 | VIEW_INTEGER,
            57 => 2 | VIEW_INTEGER,
            _ => 0,
        })
        .collect();
    let _one = super::valu_tests::ONE_AT_A_TIME.lock().unwrap_or_else(|e| e.into_inner());
    let mut results = Vec::new();
    for (label, warp) in [("hardware", false), ("warp", true)] {
        let Ok(host) = Host::new(warp) else {
            eprintln!("no {label} device; skipped");
            continue;
        };
        let (root, pso) = host.compute_pipeline(&shader).unwrap_or_else(|e| panic!("{label}: {e}"));
        let ud = vec![0u32; shader.user_data_dwords().max(1) as usize];
        let mut roots = vec![(0, Root::Constants(ud))];
        if !shader.root_srvs.is_empty() {
            roots.push((1, Root::View { srv: true, data: strides.clone() }));
        }
        let words = host
            .dispatch(&root, &pso, &Dispatch { roots, views: &views, samplers: &[], groups: [1, 1, 1] })
            .unwrap_or_else(|e| panic!("{label}: dispatch failed: {e}"));
        results.push((label, words));
    }
    for (i, (at, format, input)) in places.iter().enumerate() {
        if *format == 0 {
            continue;
        }
        let changed = |w: &[u32]| w.iter().zip(input).filter(|(a, b)| a != b).count();
        let line: Vec<String> = results.iter().map(|(l, w)| format!("{l}: {} words changed", changed(&w[i]))).collect();
        let diff = if results.len() == 2 {
            let (a, b) = (&results[0].1[i], &results[1].1[i]);
            let d: Vec<usize> = (0..a.len().min(b.len())).filter(|&k| a[k] != b[k]).collect();
            format!("; devices differ at {} words, first {:?}", d.len(), d.iter().take(6).map(|&k| (k, format!("{:08x}", a[k]), format!("{:08x}", b[k]))).collect::<Vec<_>>())
        } else {
            String::new()
        };
        eprintln!("place @{at} f{format}: {}{diff}", line.join(", "));
        if let Some((_, w)) = results.first() {
            let out: Vec<u8> = w[i].iter().flat_map(|x| x.to_le_bytes()).collect();
            let _ = std::fs::write(dir.join(format!("result-{at}.bin")), out);
        }
    }
}

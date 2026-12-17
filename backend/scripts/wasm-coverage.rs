//! Local-only LLVM raw profile extraction for instrumented wasm32 builds.
//! The format is pinned to LLVM 23, raw profile version 11.
use std::{slice, vec::Vec};

// `-Z no-profiler-runtime` disables the native profiler runtime. The wasm
// linker provides the section boundaries used below.
#[unsafe(no_mangle)]
pub static __llvm_profile_runtime: i32 = 0;

unsafe extern "C" {
    static __start___llvm_prf_data: u8;
    static __stop___llvm_prf_data: u8;
    static __start___llvm_prf_cnts: u8;
    static __stop___llvm_prf_cnts: u8;
    static __start___llvm_prf_names: u8;
    static __stop___llvm_prf_names: u8;
}

pub(crate) fn snapshot() -> Vec<u8> {
    // Each range is emitted by the wasm linker in linear memory and remains
    // valid for the lifetime of the instance.
    let (data, counters, names, data_start, counters_start, names_start) = unsafe {
        let ds = &raw const __start___llvm_prf_data as usize;
        let de = &raw const __stop___llvm_prf_data as usize;
        let cs = &raw const __start___llvm_prf_cnts as usize;
        let ce = &raw const __stop___llvm_prf_cnts as usize;
        let ns = &raw const __start___llvm_prf_names as usize;
        let ne = &raw const __stop___llvm_prf_names as usize;
        (
            slice::from_raw_parts(ds as *const u8, de - ds),
            slice::from_raw_parts(cs as *const u8, ce - cs),
            slice::from_raw_parts(ns as *const u8, ne - ns),
            ds,
            cs,
            ns,
        )
    };
    // LLVM 23's 32-bit ProfileData is aligned to 8 bytes and occupies 56
    // bytes. Reject an incompatible layout rather than emitting corrupt data.
    assert_eq!(data.len() % 56, 0);
    assert_eq!(counters.len() % 8, 0);
    let padding = (8 - names.len() % 8) % 8;
    let header = [
        0xff6c70726f665281u64, // 32-bit raw profile magic
        11,
        0,
        (data.len() / 56) as u64,
        0,
        (counters.len() / 8) as u64,
        0,
        0,
        0,
        0,
        0,
        0,
        names.len() as u64,
        counters_start.wrapping_sub(data_start) as u32 as u64,
        0,
        names_start as u64,
        0,
        0,
        2,
    ];
    let mut result =
        Vec::with_capacity(19 * 8 + data.len() + counters.len() + names.len() + padding);
    for value in header {
        result.extend_from_slice(&value.to_le_bytes());
    }
    result.extend_from_slice(data);
    result.extend_from_slice(counters);
    result.extend_from_slice(names);
    result.resize(result.len() + padding, 0);
    result
}

//! Hot-path benches for `embedded_io` impls on standard library types.
//!
//! These are thin wrappers over `memcpy` / `Vec::extend` / `VecDeque::drain`,
//! so the absolute numbers will look fast. The point is **regression
//! detection**: if a refactor or dep bump changes the inlining shape and
//! the wrapper suddenly costs more, this catches it.
//!
//! Run with:
//!     cargo bench -p embedded-io --bench impls -- --save-baseline before
//!     # ... change something ...
//!     cargo bench -p embedded-io --bench impls -- --baseline before

#![cfg(feature = "std")]

use std::collections::VecDeque;
use std::hint::black_box;

use criterion::{criterion_group, criterion_main, BenchmarkId, Criterion, Throughput};
use embedded_io::{BufRead, Read, Write};

const SIZES: &[usize] = &[16, 256, 4096];

fn bench_slice_ref_read(c: &mut Criterion) {
    let mut group = c.benchmark_group("slice_ref/read");
    for &n in SIZES {
        group.throughput(Throughput::Bytes(n as u64));
        let data: Vec<u8> = (0..n as u8).cycle().take(n).collect();
        let mut out = vec![0u8; n];
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, _| {
            b.iter(|| {
                let mut s: &[u8] = black_box(&data);
                let _ = s.read(black_box(&mut out));
            });
        });
    }
    group.finish();
}

fn bench_slice_ref_buf_read(c: &mut Criterion) {
    let mut group = c.benchmark_group("slice_ref/buf_read_cycle");
    for &n in SIZES {
        group.throughput(Throughput::Bytes(n as u64));
        let data: Vec<u8> = (0..n as u8).cycle().take(n).collect();
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, _| {
            b.iter(|| {
                let mut s: &[u8] = black_box(&data);
                let chunk = s.fill_buf().unwrap();
                let len = chunk.len();
                s.consume(len);
            });
        });
    }
    group.finish();
}

fn bench_vec_write_all(c: &mut Criterion) {
    let mut group = c.benchmark_group("vec/write_all");
    for &n in SIZES {
        group.throughput(Throughput::Bytes(n as u64));
        let payload: Vec<u8> = (0..n as u8).cycle().take(n).collect();
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, _| {
            b.iter(|| {
                let mut sink: Vec<u8> = Vec::with_capacity(n);
                sink.write_all(black_box(&payload)).unwrap();
                black_box(sink);
            });
        });
    }
    group.finish();
}

fn bench_vec_deque_read(c: &mut Criterion) {
    let mut group = c.benchmark_group("vec_deque/read");
    for &n in SIZES {
        group.throughput(Throughput::Bytes(n as u64));
        let data: Vec<u8> = (0..n as u8).cycle().take(n).collect();
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, _| {
            b.iter(|| {
                let mut q: VecDeque<u8> = VecDeque::from(black_box(data.clone()));
                let mut out = vec![0u8; n];
                let _ = q.read(&mut out);
                black_box(q);
            });
        });
    }
    group.finish();
}

fn bench_vec_deque_write(c: &mut Criterion) {
    let mut group = c.benchmark_group("vec_deque/write");
    for &n in SIZES {
        group.throughput(Throughput::Bytes(n as u64));
        let payload: Vec<u8> = (0..n as u8).cycle().take(n).collect();
        group.bench_with_input(BenchmarkId::from_parameter(n), &n, |b, _| {
            b.iter(|| {
                let mut q: VecDeque<u8> = VecDeque::with_capacity(n);
                q.write_all(black_box(&payload)).unwrap();
                black_box(q);
            });
        });
    }
    group.finish();
}

criterion_group!(
    benches,
    bench_slice_ref_read,
    bench_slice_ref_buf_read,
    bench_vec_write_all,
    bench_vec_deque_read,
    bench_vec_deque_write,
);
criterion_main!(benches);

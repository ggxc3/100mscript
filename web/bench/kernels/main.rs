//! One process and clock. The three variants write to preallocated
//! columns. Generation, allocation, verification and logging are untimed.
#![allow(dead_code)]
use std::{fmt::Write, hint::black_box, time::Instant};

mod blood;
mod numbers;
mod original;
mod port;

// The library contains a route solver. No job is scheduled in this test.
#[unsafe(no_mangle)]
pub extern "C" fn measurement_poll_stop() -> u8 {
    0
}

const ORDERS: [[usize; 3]; 6] = [
    [0, 1, 2],
    [1, 2, 0],
    [2, 0, 1],
    [2, 1, 0],
    [1, 0, 2],
    [0, 2, 1],
];
const METHODS: [&str; 3] = ["rust", "blood_single", "blood_batch"];

fn measure(
    label: &str,
    rows: usize,
    tolerance: f64,
    mut run: impl FnMut(usize, &mut [f64], &mut [f64]),
) {
    let mut dst = vec![(vec![0.0; rows], vec![0.0; rows]); 3];
    for round in 0..=18 {
        let mut ns = [0; 3];
        let order = if round == 0 {
            [0, 1, 2]
        } else {
            ORDERS[(round - 1) % ORDERS.len()]
        };
        for method in order {
            let (x, y) = &mut dst[method];
            let t = Instant::now();
            run(black_box(method), black_box(x), black_box(y));
            black_box((&*x, &*y));
            ns[method] = t.elapsed().as_nanos();
        }
        let reference = &dst[0];
        for (i, (a, b)) in dst.iter().enumerate() {
            let mut max = 0.0_f64;
            for (p, q) in a
                .iter()
                .chain(b)
                .zip(reference.0.iter().chain(&reference.1))
            {
                let d = (p - q).abs();
                assert!(d <= tolerance, "{label}: {p} != {q}");
                if tolerance == 0.0 {
                    assert_eq!(p.to_bits(), q.to_bits());
                }
                max = max.max(d);
            }
            if round > 0 {
                println!("{label} {} {rows} {} {max}", METHODS[i], ns[i]);
            }
        }
    }
}

fn decimals(mark: char, label: &str) {
    let n = 524_288;
    let mut input = String::new();
    let mut ends = Vec::with_capacity(n);
    for i in 0..n {
        let whole = (i % 79) + 52;
        let fraction = (i * 919) % 1_000_000;
        write!(&mut input, "-{whole}{mark}{fraction:06}").unwrap();
        ends.push(input.len() as u64);
    }
    let input = black_box(input);
    let ends = black_box(ends);
    measure(label, n, 0.0, |method, out, _| {
        if method == 2 {
            blood::bench_decimals(input.as_bytes(), &ends, out);
        } else {
            let mut start = 0;
            for (slot, &end) in out.iter_mut().zip(&ends) {
                let s = &input[start..end as usize];
                *slot = if method == 0 {
                    numbers::legacy(s)
                } else {
                    numbers::candidate(s)
                }
                .unwrap();
                start = end as usize;
            }
        }
    });
}

fn coordinates(inverse: bool) {
    let n = if inverse { 16_384 } else { 98_304 };
    let mut xs = Vec::with_capacity(n);
    let mut ys = Vec::with_capacity(n);
    for i in 0..n {
        let p = original::Point(
            16.9 + ((i * 179) % 55001) as f64 / 10000.0,
            47.8 + ((i * 131) % 16001) as f64 / 10000.0,
        );
        let q = if inverse { original::forward(p) } else { p };
        xs.push(q.0);
        ys.push(q.1);
    }
    let xs = black_box(xs);
    let ys = black_box(ys);
    let (label, tolerance) = if inverse {
        ("to_gps", 1e-9)
    } else {
        ("to_sjtsk", 1e-5)
    };
    measure(label, n, tolerance, |method, a, b| {
        if method == 2 {
            blood::bench_project(&port::PROJ, &xs, &ys, inverse.into(), a, b);
        } else {
            for i in 0..n {
                if method == 0 {
                    let p = original::Point(xs[i], ys[i]);
                    let v = if inverse {
                        original::inverse(p)
                    } else {
                        original::forward(p)
                    };
                    (a[i], b[i]) = (v.0, v.1);
                } else {
                    let p = port::Point(xs[i], ys[i]);
                    let v = if inverse {
                        port::inverse(p)
                    } else {
                        port::forward(p)
                    };
                    (a[i], b[i]) = (v.0, v.1);
                }
            }
        }
    });
}

fn main() {
    decimals('.', "decimal_dot");
    decimals(',', "decimal_comma");
    coordinates(false);
    coordinates(true);
}

//! Solver for the sparse linear systems of implicit transport: upwind advection and diffusion through
//! the water and the sand, one system per dissolved substance.
//!
//! The method is BiCGSTAB (van der Vorst 1992) with a preconditioner of two levels:
//! - Coarse: the tank as about a hundred blocks, each well mixed. This settles how a substance spreads
//!   from one end of the tank to the other, which takes many iterations cell by cell.
//! - Fine: an incomplete LU factorisation of the diagonal kind (DILU), `M = (D + L) D^-1 (D + U)`, where
//!   `L` and `U` are the parts of the matrix left and right of its diagonal and `D` is chosen so that
//!   `M` has the diagonal of the matrix.
//!
//! The substances share the shape of their matrices, so four systems are solved side by side.

use std::{vec, vec::Vec};

use core::array::from_fn;

use crate::grid::GridDims3D;
use crate::wide::Wide;

/// Maximum off-diagonal entries per row of a `SparseSystem` (six grid faces
/// plus coupling to another domain, e.g. the sand column under a water cell).
pub const MAX_OFFDIAG: usize = 8;

/// A linear system `A x = rhs` with at most `MAX_OFFDIAG` off-diagonal entries per row, stored as
/// `A_ii = diag[i]` and `A_ij = -off_val[i][k]` for `j = off_idx[i][k]` (list ends at `u32::MAX`).
/// `A` is an M-matrix: no `off_val` is negative and no diagonal entry is smaller than the sum of its row's.
pub struct SparseSystem<'a> {
    pub diag: &'a [f64],
    pub off_idx: &'a [[u32; MAX_OFFDIAG]],
    pub off_val: &'a [[f64; MAX_OFFDIAG]],
    /// Block of the coarse level that each unknown is in (see `grid_blocks`). Any choice gives the same
    /// solution, but blocks of strongly coupled neighbours give it sooner.
    pub blocks: &'a [u32],
    pub rhs: &'a [f64],
    /// The initial guess, and then the solution.
    pub x: &'a mut [f64],
}

/// Result of a solve.
#[derive(Clone, Copy, Debug)]
pub struct SolveStats {
    /// Iterations used.
    pub sweeps: usize,
    /// Final residual norm relative to the right-hand-side norm.
    pub rel_residual: f64,
}

/// Cells along each edge of a block of the coarse level, or more in large tanks, so that there are
/// about `MOST_BLOCKS` at most: the coarse level is solved directly, which soon gets slow.
const BLOCK_CELLS: usize = 5;
const MOST_BLOCKS: usize = 200;

/// Blocks of the coarse level for the cells of a grid.
pub fn grid_blocks(dims: &GridDims3D) -> Vec<u32> {
    let n = [dims.nx, dims.ny, dims.nz].map(|n| n as usize);
    let count = |edge: usize| n.map(|n| n.div_ceil(edge));
    let edge = (BLOCK_CELLS..)
        .find(|&edge| count(edge).iter().product::<usize>() <= MOST_BLOCKS)
        .unwrap_or(BLOCK_CELLS);
    let [along, up, _] = count(edge);
    (0..n[0] * n[1] * n[2])
        .map(|i| {
            let [x, y, z] = [i % n[0], i / n[0] % n[1], i / n[0] / n[1]].map(|k| k / edge);
            ((z * up + y) * along + x) as u32
        })
        .collect()
}

/// `N` numbers, of as many systems.
type Lanes<const N: usize> = Wide<f64, N>;

/// Entries of a sparse matrix, row by row.
struct Rows<const N: usize> {
    /// The entries of row `i` are `first[i]..first[i + 1]`.
    first: Vec<u32>,
    entries: Vec<(u32, Lanes<N>)>,
}

impl<const N: usize> Rows<N> {
    fn new(rows: usize) -> Self {
        let mut first = Vec::with_capacity(rows + 1);
        first.push(0);
        Self {
            first,
            entries: Vec::new(),
        }
    }

    fn end_row(&mut self) {
        self.first.push(self.entries.len() as u32);
    }

    #[inline(always)]
    fn row(&self, i: usize) -> &[(u32, Lanes<N>)] {
        &self.entries[self.first[i] as usize..self.first[i + 1] as usize]
    }

    /// Sum over row `i` of its entries times the numbers they belong to.
    #[inline(always)]
    fn times(&self, i: usize, x: &[Lanes<N>]) -> Lanes<N> {
        self.row(i)
            .iter()
            .fold(Wide::all(0.0), |sum, &(j, v)| sum + v * x[j as usize])
    }
}

/// `N` matrices with their entries in the same places, side by side, and their preconditioners.
struct Matrices<const N: usize> {
    diag: Vec<Lanes<N>>,
    /// Entries left and right of the diagonal, with their signs turned, so that none is negative.
    left: Rows<N>,
    right: Rows<N>,
    /// `1 / D` and `diag - D` of the fine level.
    over_d: Vec<Lanes<N>>,
    diag_less_d: Vec<Lanes<N>>,
    coarse: Coarse<N>,
}

/// The coarse level: how the blocks exchange with each other if each is well mixed.
struct Coarse<const N: usize> {
    /// Block of each unknown. Unknowns without neighbours are in none, which is the last block.
    block: Vec<u32>,
    count: usize,
    /// Sum of each row of the matrix, and its entries that belong to other blocks.
    row_sum: Vec<Lanes<N>>,
    across: Rows<N>,
    /// LU factors of the matrix of the blocks, `count` by `count`, with one over the diagonal of U.
    lu: Vec<Lanes<N>>,
}

impl<const N: usize> Coarse<N> {
    #[inline(always)]
    fn new(blocks: &[u32], diag: &[Lanes<N>], left: &Rows<N>, right: &Rows<N>) -> Self {
        let n = diag.len();
        // Numbers for the blocks that have unknowns, in the order they are met
        let named = blocks.iter().map(|&b| b as usize + 1).max().unwrap_or(0);
        let mut number = vec![u32::MAX; named];
        let mut count = 0;
        let mut block = vec![u32::MAX; n];
        for i in 0..n {
            if left.row(i).is_empty() && right.row(i).is_empty() {
                continue;
            }
            let number = &mut number[blocks[i] as usize];
            if *number == u32::MAX {
                *number = count;
                count += 1;
            }
            block[i] = *number;
        }
        for b in &mut block {
            *b = (*b).min(count);
        }
        let count = count as usize;

        let mut row_sum = Vec::with_capacity(n);
        let mut across = Rows::new(n);
        let mut lu = vec![Lanes::<N>::all(0.0); count * count];
        for i in 0..n {
            let here = block[i] as usize;
            let mut sum = diag[i];
            for &(j, v) in left.row(i).iter().chain(right.row(i)) {
                sum = sum - v;
                let there = block[j as usize] as usize;
                if there != here {
                    across.entries.push((there as u32, v));
                    if here < count && there < count {
                        let at = here * count + there;
                        lu[at] = lu[at] - v;
                        let at = here * count + here;
                        lu[at] = lu[at] + v;
                    }
                }
            }
            across.end_row();
            row_sum.push(sum);
            if here < count {
                lu[here * count + here] = lu[here * count + here] + sum;
            }
        }
        // Needs no pivots, as the matrix of the blocks is an M-matrix too
        for k in 0..count {
            let (above, below) = lu.split_at_mut((k + 1) * count);
            let pivot_row = &mut above[k * count..];
            pivot_row[k] = Wide::all(1.0) / pivot_row[k];
            for row in below.chunks_exact_mut(count) {
                let l = row[k] * pivot_row[k];
                row[k] = l;
                if l.0 != [0.0; N] {
                    for (a, &u) in row[k + 1..].iter_mut().zip(&pivot_row[k + 1..]) {
                        *a = *a - l * u;
                    }
                }
            }
        }
        Self {
            block,
            count,
            row_sum,
            across,
            lu,
        }
    }

    /// Solve for the blocks: `sum`, which holds the sums of the right-hand side over each block, gets their
    /// values. Its last number, for unknowns in no block, becomes 0.
    #[inline(always)]
    fn solve(&self, sum: &mut [Lanes<N>]) {
        let n = self.count;
        let dot = |a: &[Lanes<N>], b: &[Lanes<N>]| {
            a.iter()
                .zip(b)
                .fold(Lanes::<N>::all(0.0), |sum, (&a, &b)| sum + a * b)
        };
        for i in 1..n {
            sum[i] = sum[i] - dot(&self.lu[i * n..i * n + i], &sum[..i]);
        }
        for i in (0..n).rev() {
            let row = &self.lu[i * n..(i + 1) * n];
            sum[i] = (sum[i] - dot(&row[i + 1..], &sum[i + 1..n])) * row[i];
        }
        sum[n] = Wide::all(0.0);
    }
}

/// Memory for `Matrices::apply`.
struct Scratch<const N: usize> {
    blocks: Vec<Lanes<N>>,
    half: Vec<Lanes<N>>,
}

impl<const N: usize> Matrices<N> {
    #[inline(always)]
    fn new(systems: &[SparseSystem]) -> Self {
        let of = |l: usize| &systems[l.min(systems.len() - 1)];
        let off_idx = systems[0].off_idx;
        let n = off_idx.len();
        let diag: Vec<Lanes<N>> = (0..n).map(|i| Wide(from_fn(|l| of(l).diag[i]))).collect();
        let (mut left, mut right) = (Rows::new(n), Rows::new(n));
        for (i, row) in off_idx.iter().enumerate() {
            for (k, &j) in row.iter().take_while(|&&j| j != u32::MAX).enumerate() {
                let v = Wide(from_fn(|l| of(l).off_val[i][k]));
                if v.0 == [0.0; N] {
                    // Neighbours that exchange nothing, such as sand in the place of a rock
                    continue;
                }
                let side = if (j as usize) < i {
                    &mut left
                } else {
                    &mut right
                };
                side.entries.push((j, v));
            }
            left.end_row();
            right.end_row();
        }
        let mut over_d: Vec<Lanes<N>> = Vec::with_capacity(n);
        let mut diag_less_d = Vec::with_capacity(n);
        for (i, &diag) in diag.iter().enumerate() {
            let mut less = Wide::all(0.0);
            for &(j, l) in left.row(i) {
                for &(_, u) in right.row(j as usize).iter().filter(|u| u.0 as usize == i) {
                    less = less + l * over_d[j as usize] * u;
                }
            }
            over_d.push(Wide::all(1.0) / (diag - less));
            diag_less_d.push(less);
        }
        let coarse = Coarse::new(systems[0].blocks, &diag, &left, &right);
        Self {
            diag,
            left,
            right,
            over_d,
            diag_less_d,
            coarse,
        }
    }

    fn scratch(&self) -> Scratch<N> {
        Scratch {
            blocks: vec![Wide::all(0.0); self.coarse.count + 1],
            half: vec![Wide::all(0.0); self.diag.len()],
        }
    }

    /// `y = A x`
    #[inline(always)]
    fn times(&self, x: &[Lanes<N>], y: &mut [Lanes<N>]) {
        for (i, y) in y.iter_mut().enumerate() {
            *y = self.diag[i] * x[i] - self.left.times(i, x) - self.right.times(i, x);
        }
    }

    /// The preconditioner, `y`, for the residual `r`, and `ay = A y`.
    ///
    /// The coarse level gives each block a value; the fine level gets the residual `q` that this leaves. Its
    /// two halves are `(D + L) h = q` and `(D + U) y = D h`. As `A = L + diag + U` and `U y = D (h - y)`,
    /// `A y = q + (diag - D) y - L (h - y)`: no need to go through the whole matrix again.
    #[inline(always)]
    fn apply(
        &self,
        r: &[Lanes<N>],
        y: &mut [Lanes<N>],
        ay: &mut [Lanes<N>],
        Scratch { blocks, half }: &mut Scratch<N>,
    ) {
        let n = r.len();
        let c = &self.coarse;
        blocks.fill(Wide::all(0.0));
        for (&r, &b) in r.iter().zip(&c.block) {
            blocks[b as usize] = blocks[b as usize] + r;
        }
        c.solve(blocks);
        for i in 0..n {
            // What the blocks' values make of this row: `A` times them
            let here = blocks[c.block[i] as usize];
            let mut coarse = c.row_sum[i] * here;
            for &(there, v) in c.across.row(i) {
                coarse = coarse + v * (here - blocks[there as usize]);
            }
            half[i] = (r[i] - coarse + self.left.times(i, half)) * self.over_d[i];
        }
        for i in (0..n).rev() {
            y[i] = half[i] + self.right.times(i, y) * self.over_d[i];
        }
        for (half, &y) in half.iter_mut().zip(y.iter()) {
            *half = *half - y;
        }
        for i in 0..n {
            // `q` and what the coarse level adds to `A y` make up `r`
            ay[i] = r[i] + self.diag_less_d[i] * y[i] + self.left.times(i, half);
        }
        for (y, &b) in y.iter_mut().zip(&c.block) {
            *y = *y + blocks[b as usize];
        }
    }
}

/// How much worse than the best residual the solver lets things get before it starts again, and by how
/// much more each time after that: from the same start it would go the same way.
const RESTART_AT: f64 = 100.0;

/// Systems that `solve_sparse_m_matrices` works on at once.
pub const SYSTEMS_AT_ONCE: usize = 4;

/// Solve one system (see `solve_sparse_m_matrices`).
pub fn solve_sparse_m_matrix(system: SparseSystem, max_iters: usize, tol: f64) -> SolveStats {
    solve_lanes::<1>(&mut [system], max_iters, tol)[0]
}

/// Solve systems whose matrices have their entries in the same places, until `|A x - rhs| < tol |rhs|`.
/// Each system gets the same solution, to the last bit, as it would alone. Returns the largest
/// `|A x - rhs| / |rhs|` that is left.
pub fn solve_sparse_m_matrices(systems: &mut [SparseSystem], max_iters: usize, tol: f64) -> f64 {
    let mut left = 0.0_f64;
    let mut solved = |stats: &[SolveStats]| {
        // Not `max`, which passes over what is not a number
        for s in stats {
            left = if s.rel_residual <= left {
                left
            } else {
                s.rel_residual
            };
        }
    };
    for group in systems.chunks_mut(SYSTEMS_AT_ONCE) {
        let alike = group.iter().all(|s| s.off_idx == group[0].off_idx);
        if alike && group.len() > 1 {
            solved(&solve_lanes::<SYSTEMS_AT_ONCE>(group, max_iters, tol));
        } else {
            for system in group {
                solved(&solve_lanes::<1>(
                    core::slice::from_mut(system),
                    max_iters,
                    tol,
                ));
            }
        }
    }
    left
}

crate::for_this_processor! {
/// Solve up to `N` systems side by side. Lanes without a system repeat the last one; the lane of a system
/// that is done idles until all are done.
fn solve_lanes [const N: usize] (
    systems: &mut [SparseSystem],
    max_iters: usize,
    tol: f64,
) -> [SolveStats; N] {
    let given = systems.len();
    let n = systems[0].diag.len();
    let a = Matrices::<N>::new(systems);
    let mut scratch = a.scratch();
    let of = |l: usize| &systems[l.min(given - 1)];
    let rhs: Vec<Lanes<N>> = (0..n).map(|i| Wide(from_fn(|l| of(l).rhs[i]))).collect();
    let mut x: Vec<Lanes<N>> = (0..n).map(|i| Wide(from_fn(|l| of(l).x[i]))).collect();

    let (zero, one) = (Lanes::<N>::all(0.0), Lanes::<N>::all(1.0));
    let dot = |a: &[Lanes<N>], b: &[Lanes<N>]| {
        a.iter().zip(b).fold(zero, |sum, (&a, &b)| sum + a * b)
    };
    let norm = |a: &[Lanes<N>]| dot(a, a).map(f64::sqrt);
    let mut r = vec![zero; n];
    a.times(&x, &mut r);
    for (r, &b) in r.iter_mut().zip(&rhs) {
        *r = b - *r;
    }
    let b_norm = norm(&rhs).map(|v| v.max(1e-300));
    let mut r_hat = r.clone();
    let (mut rho, mut alpha, mut omega) = (one, one, one);
    let mut v = vec![zero; n];
    let mut p = vec![zero; n];
    let mut y = vec![zero; n];
    let mut z = vec![zero; n];
    let mut s = vec![zero; n];
    let mut t = vec![zero; n];
    // Residual of each system. The method can break down and run away from a guess that was nearly right,
    // so keep the best.
    let mut off = (norm(&r) / b_norm).0;
    let mut best = off;
    let mut allowed = [RESTART_AT; N];
    let mut best_x = x.clone();
    let mut sweeps = [0; N];
    let mut done = off.map(|off| off < tol);
    for it in 1..=max_iters {
        if done == [true; N] {
            break;
        }
        let mut rho_new = dot(&r_hat, &r);
        let least = Lanes::<N>::all(1e-12) * norm(&r_hat) * norm(&r);
        for l in 0..N {
            let lost = off[l].is_nan() || off[l] > allowed[l] * best[l];
            let stuck = omega.0[l] == 0.0 || rho_new.0[l].abs() <= least.0[l];
            if done[l] || !(lost || stuck) {
                continue;
            }
            // Start again from the best solution so far (`t` is free here)
            allowed[l] *= RESTART_AT;
            for (x, best) in x.iter_mut().zip(&best_x) {
                x.0[l] = best.0[l];
            }
            a.times(&x, &mut t);
            let mut sum = 0.0;
            for i in 0..n {
                let left = rhs[i].0[l] - t[i].0[l];
                (r[i].0[l], r_hat[i].0[l]) = (left, left);
                (p[i].0[l], v[i].0[l]) = (0.0, 0.0);
                sum += left * left;
            }
            (rho.0[l], alpha.0[l], omega.0[l]) = (1.0, 1.0, 1.0);
            rho_new.0[l] = sum;
            done[l] = sum < 1e-300;
        }
        let beta = (rho_new / rho) * (alpha / omega);
        rho = rho_new;
        for i in 0..n {
            p[i] = r[i] + beta * (p[i] - omega * v[i]);
        }
        a.apply(&p, &mut y, &mut v, &mut scratch);
        alpha = rho / dot(&r_hat, &v);
        for i in 0..n {
            s[i] = r[i] - alpha * v[i];
        }
        a.apply(&s, &mut z, &mut t, &mut scratch);
        let (tt, ts) = (dot(&t, &t), dot(&t, &s));
        // A residual that is gone half-way leaves nothing to divide by
        omega = Wide(from_fn(|l| if tt.0[l] > 0.0 { ts.0[l] / tt.0[l] } else { 0.0 }));
        for i in 0..n {
            x[i] = x[i] + alpha * y[i] + omega * z[i];
            r[i] = s[i] - omega * t[i];
        }
        off = (norm(&r) / b_norm).0;
        let better: [bool; N] = from_fn(|l| !done[l] && off[l] < best[l]);
        for (best, x) in best_x.iter_mut().zip(&x) {
            *best = Wide(from_fn(|l| if better[l] { x.0[l] } else { best.0[l] }));
        }
        for l in (0..N).filter(|&l| better[l]) {
            best[l] = off[l];
        }
        for l in 0..N {
            if !done[l] {
                sweeps[l] = it;
                done[l] = off[l] < tol;
            }
        }
    }
    for (l, system) in systems.iter_mut().enumerate() {
        for (x, best) in system.x.iter_mut().zip(&best_x) {
            *x = best.0[l];
        }
    }
    from_fn(|l| SolveStats {
        sweeps: sweeps[l],
        rel_residual: best[l],
    })
}
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Systems of the same shape, some much harder than others, come out the same to the last bit
    /// whether they are solved alone or side by side.
    #[test]
    fn systems_side_by_side_are_solved_as_if_alone() {
        let n = 400;
        let mut seed = 5u32;
        let mut dice = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f64 / (1u32 << 24) as f64
        };
        let idx: Vec<[u32; MAX_OFFDIAG]> = (0..n)
            .map(|i| {
                let mut row = [u32::MAX; MAX_OFFDIAG];
                for (slot, step) in row.iter_mut().zip([1, n - 1, 20, n - 20]) {
                    *slot = ((i + step) % n) as u32;
                }
                row
            })
            .collect();
        let blocks: Vec<u32> = (0..n as u32).map(|i| i / 40).collect();
        let count = 7;
        let mut diag = vec![vec![0.0; n]; count];
        let mut val = vec![vec![[0.0; MAX_OFFDIAG]; n]; count];
        let mut rhs = diag.clone();
        for s in 0..count {
            // Stiffer from one to the next, except that the fifth starts from its solution
            let stiff = 10f64.powi(s as i32 - 1);
            for i in 0..n {
                for v in &mut val[s][i][..4] {
                    *v = stiff * dice();
                }
                diag[s][i] = 1e-2 + val[s][i].iter().sum::<f64>();
                rhs[s][i] = if s == 4 { 0.0 } else { dice() };
            }
        }
        let solve = |side_by_side: bool| {
            let mut x = vec![vec![0.0; n]; count];
            let mut systems: Vec<SparseSystem> = x
                .iter_mut()
                .enumerate()
                .map(|(s, x)| SparseSystem {
                    diag: &diag[s],
                    off_idx: &idx,
                    off_val: &val[s],
                    blocks: &blocks,
                    rhs: &rhs[s],
                    x,
                })
                .collect();
            if side_by_side {
                solve_sparse_m_matrices(&mut systems, 200, 1e-9);
            } else {
                for system in systems {
                    let stats = solve_sparse_m_matrix(system, 200, 1e-9);
                    assert!(stats.rel_residual <= 1e-9, "{stats:?}");
                }
            }
            x
        };
        assert_eq!(solve(true), solve(false));
    }

    /// Water going round in rings with hardly any mixing, from guesses that are almost right: the
    /// solver may never hand back something worse than what it was given.
    #[test]
    fn solver_never_runs_away_from_a_good_guess() {
        let n = 600;
        let mut seed = 1u32;
        let mut noise = || {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f64 / (1u32 << 24) as f64 - 0.5
        };
        for case in 0..200 {
            let mut idx = vec![[u32::MAX; MAX_OFFDIAG]; n];
            let mut val = vec![[0.0; MAX_OFFDIAG]; n];
            let mut diag = vec![0.0; n];
            for i in 0..n {
                let q = 10f64.powf(3.0 * noise());
                let ring = i / 20 * 20;
                idx[i][0] = (ring + (i - ring + 19) % 20) as u32;
                idx[i][1] = ((i + 20) % n) as u32;
                (val[i][0], val[i][1]) = (1e3 * q, 1e-3 * q);
                diag[i] = 1e-3 + val[i][0] + val[i][1];
            }
            let rhs = vec![10.5 * 1e-3; n];
            let blocks: Vec<u32> = (0..n as u32).map(|i| i / 100).collect();
            let wrong = 10f64.powi(-(case % 12));
            let mut x: Vec<f64> = (0..n).map(|_| 10.5 + wrong * noise()).collect();
            let system = SparseSystem {
                diag: &diag,
                off_idx: &idx,
                off_val: &val,
                blocks: &blocks,
                rhs: &rhs,
                x: &mut x,
            };
            solve_sparse_m_matrix(system, 200, 1e-10);
            let off = x.iter().fold(0.0f64, |m, v| m.max((v - 10.5).abs()));
            assert!(
                off <= wrong.max(1e-3),
                "case {case}: off by {off}, was {wrong}"
            );
        }
    }
}

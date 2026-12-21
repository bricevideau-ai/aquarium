//! Rock support on a node grid: which rock rests on the sand bed through the rock's core.
//!
//! Connectivity runs through core nodes (at least a small depth inside the rock) between face
//! neighbours. When the node spacing is at most twice the core depth, the core balls of two
//! neighbours touch, so a chain of core nodes is a solid path. A lobe that hangs off the rest
//! only by a neck thinner than about twice the core depth, or that only grazes other rock, is
//! then detached: on screen it reads as a rock floating in the water.

/// Node labels.
pub(crate) const NOT_CORE: u8 = 0;
pub(crate) const SUPPORTED: u8 = 1;
pub(crate) const DETACHED: u8 = 2;

/// Node index on an `n[0] x n[1] x n[2]` grid, x fastest.
#[inline]
pub(crate) fn node_index(n: [usize; 3], i: usize, j: usize, k: usize) -> usize {
    (k * n[1] + j) * n[0] + i
}

/// Flood `SUPPORTED` from the seeds through face-adjacent `DETACHED` core nodes. `label` holds
/// `NOT_CORE`, `SUPPORTED` (core resting on the bed) or `DETACHED` (other core) on entry.
/// Returns the removal mask, `None` when every core node is supported: a node is removed when
/// detached core lies within `reach` nodes of it (per axis) and supported core does not, which
/// covers the skin and the neck around a detached core.
pub(crate) fn detached_removal_mask(
    n: [usize; 3],
    label: &mut [u8],
    reach: isize,
) -> Option<Vec<bool>> {
    let mut stack: Vec<usize> = (0..label.len())
        .filter(|&id| label[id] == SUPPORTED)
        .collect();
    let (sx, sy) = (1, n[0]);
    let sz = n[0] * n[1];
    while let Some(id) = stack.pop() {
        let (i, j, k) = (id % n[0], (id / n[0]) % n[1], id / sz);
        let mut visit = |q: usize| {
            if label[q] == DETACHED {
                label[q] = SUPPORTED;
                stack.push(q);
            }
        };
        if i > 0 {
            visit(id - sx);
        }
        if i + 1 < n[0] {
            visit(id + sx);
        }
        if j > 0 {
            visit(id - sy);
        }
        if j + 1 < n[1] {
            visit(id + sy);
        }
        if k > 0 {
            visit(id - sz);
        }
        if k + 1 < n[2] {
            visit(id + sz);
        }
    }
    if !label.contains(&DETACHED) {
        return None;
    }
    let mut near_detached = vec![false; label.len()];
    for (id, _) in label.iter().enumerate().filter(|(_, &l)| l == DETACHED) {
        for_reach(n, id, reach, |q| near_detached[q] = true);
    }
    let remove = near_detached
        .iter()
        .enumerate()
        .map(|(id, &near)| {
            let mut supported = false;
            if near {
                for_reach(n, id, reach, |q| supported |= label[q] == SUPPORTED);
            }
            near && !supported
        })
        .collect();
    Some(remove)
}

/// Call `f` for every node within `r` nodes (per axis) of node `id`.
fn for_reach(n: [usize; 3], id: usize, r: isize, mut f: impl FnMut(usize)) {
    let (i, j, k) = (id % n[0], (id / n[0]) % n[1], id / (n[0] * n[1]));
    for dk in -r..=r {
        let c = k.wrapping_add_signed(dk);
        if c >= n[2] {
            continue;
        }
        for dj in -r..=r {
            let b = j.wrapping_add_signed(dj);
            if b >= n[1] {
                continue;
            }
            for di in -r..=r {
                let a = i.wrapping_add_signed(di);
                if a < n[0] {
                    f(node_index(n, a, b, c));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball resting on the floor with a second ball hanging off it by a one-node neck that
    /// is not core: the hanging ball is removed, the resting one is kept.
    #[test]
    fn thin_neck_lobe_is_removed() {
        let n = [30, 16, 12];
        let mut label = vec![NOT_CORE; n[0] * n[1] * n[2]];
        let ball = |c: [f32; 3], r: f32, label: &mut Vec<u8>, l: u8| {
            for k in 0..n[2] {
                for j in 0..n[1] {
                    for i in 0..n[0] {
                        let d = ((i as f32 - c[0]).powi(2)
                            + (j as f32 - c[1]).powi(2)
                            + (k as f32 - c[2]).powi(2))
                        .sqrt();
                        if d <= r {
                            label[node_index(n, i, j, k)] = if j == 0 { SUPPORTED } else { l };
                        }
                    }
                }
            }
        };
        ball([8.0, 4.0, 6.0], 4.5, &mut label, DETACHED);
        ball([21.0, 9.0, 6.0], 4.0, &mut label, DETACHED);
        let remove = detached_removal_mask(n, &mut label, 2).expect("lobe is detached");
        assert_eq!(label[node_index(n, 8, 4, 6)], SUPPORTED);
        assert_eq!(label[node_index(n, 21, 9, 6)], DETACHED);
        assert!(remove[node_index(n, 21, 9, 6)]);
        assert!(!remove[node_index(n, 8, 4, 6)]);
        // Skin just outside the core of the resting ball is kept
        assert!(!remove[node_index(n, 13, 4, 6)]);
    }
}

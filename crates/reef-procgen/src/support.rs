//! Rock support on a node grid: which rock rests on the sand bed through the rock's core.
//!
//! Connectivity runs through core nodes (at least a small depth inside the rock) between face
//! neighbours. When the node spacing is at most twice the core depth, the core balls of two
//! neighbours touch, so a chain of core nodes is a solid path. A lobe that hangs off the rest
//! only by a neck thinner than about twice the core depth, or that only grazes other rock, is
//! then detached: on screen it reads as a rock floating in the water.

/// Node labels.
pub(crate) const NOT_ROCK: u8 = 0;
pub(crate) const SUPPORTED: u8 = 1;
pub(crate) const DETACHED: u8 = 2;
/// Rock that is not core (the outer skin, and necks thinner than the core depth).
pub(crate) const SKIN: u8 = 3;

/// Node index on an `n[0] x n[1] x n[2]` grid, x fastest.
#[inline]
pub(crate) fn node_index(n: [usize; 3], i: usize, j: usize, k: usize) -> usize {
    (k * n[1] + j) * n[0] + i
}

/// Face neighbours of node `id`.
#[inline]
fn neighbours(n: [usize; 3], id: usize) -> impl Iterator<Item = usize> {
    let sz = n[0] * n[1];
    let (i, j, k) = (id % n[0], (id / n[0]) % n[1], id / sz);
    [
        (i > 0).then(|| id - 1),
        (i + 1 < n[0]).then(|| id + 1),
        (j > 0).then(|| id - n[0]),
        (j + 1 < n[1]).then(|| id + n[0]),
        (k > 0).then(|| id - sz),
        (k + 1 < n[2]).then(|| id + sz),
    ]
    .into_iter()
    .flatten()
}

/// Flood `SUPPORTED` from the seeds through face-adjacent `DETACHED` core nodes. `label` holds
/// `NOT_ROCK`, `SKIN`, `SUPPORTED` (core resting on the bed) or `DETACHED` (other core) on
/// entry. Returns the removal mask, `None` when every core node is supported. Every rock node
/// goes with the core it is nearest to through the rock (a breadth-first search from all core
/// at once), so a detached lobe is cut at its neck, skin included, without leaving shells.
/// Skin that no core reaches (thin flakes) is kept.
pub(crate) fn detached_removal_mask(n: [usize; 3], label: &mut [u8]) -> Option<Vec<bool>> {
    let mut stack: Vec<usize> = (0..label.len())
        .filter(|&id| label[id] == SUPPORTED)
        .collect();
    while let Some(id) = stack.pop() {
        for q in neighbours(n, id) {
            if label[q] == DETACHED {
                label[q] = SUPPORTED;
                stack.push(q);
            }
        }
    }
    if !label.contains(&DETACHED) {
        return None;
    }
    // Owner of every rock node: the label of the nearest core
    let mut owner: Vec<u8> = label
        .iter()
        .map(|&l| {
            if l == SUPPORTED || l == DETACHED {
                l
            } else {
                NOT_ROCK
            }
        })
        .collect();
    let mut front: Vec<usize> = (0..label.len())
        .filter(|&id| owner[id] != NOT_ROCK)
        .collect();
    while !front.is_empty() {
        // Supported core wins ties: it claims first
        front.sort_by_key(|&id| owner[id] != SUPPORTED);
        let mut next = Vec::new();
        for &id in &front {
            for q in neighbours(n, id) {
                if label[q] == SKIN && owner[q] == NOT_ROCK {
                    owner[q] = owner[id];
                    next.push(q);
                }
            }
        }
        front = next;
    }
    Some(owner.iter().map(|&o| o == DETACHED).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A ball resting on the floor with a second ball touching it by skin only: the hanging
    /// ball is removed, skin included, the resting one is kept.
    #[test]
    fn thin_neck_lobe_is_removed() {
        let n = [30, 16, 12];
        let mut label = vec![NOT_ROCK; n[0] * n[1] * n[2]];
        let ball = |c: [f32; 3], r: f32, label: &mut Vec<u8>, l: u8| {
            for k in 0..n[2] {
                for j in 0..n[1] {
                    for i in 0..n[0] {
                        let d = ((i as f32 - c[0]).powi(2)
                            + (j as f32 - c[1]).powi(2)
                            + (k as f32 - c[2]).powi(2))
                        .sqrt();
                        let id = node_index(n, i, j, k);
                        if d <= r - 1.5 {
                            label[id] = if j == 0 { SUPPORTED } else { l };
                        } else if d <= r && label[id] == NOT_ROCK {
                            label[id] = SKIN;
                        }
                    }
                }
            }
        };
        ball([8.0, 3.0, 6.0], 4.5, &mut label, DETACHED);
        ball([21.0, 9.0, 6.0], 4.0, &mut label, DETACHED);
        let remove = detached_removal_mask(n, &mut label).expect("lobe is detached");
        assert_eq!(label[node_index(n, 8, 3, 6)], SUPPORTED);
        assert_eq!(label[node_index(n, 21, 9, 6)], DETACHED);
        assert!(remove[node_index(n, 21, 9, 6)]);
        assert!(!remove[node_index(n, 8, 3, 6)]);
        // Skin of the resting ball is kept, skin of the hanging one goes
        assert!(!remove[node_index(n, 12, 3, 6)]);
        assert!(remove[node_index(n, 24, 9, 6)]);
    }
}

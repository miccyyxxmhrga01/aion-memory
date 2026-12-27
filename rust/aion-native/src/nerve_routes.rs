use crate::sculpture::{Thread, Vec3};
use std::cmp::Reverse;
use std::collections::BinaryHeap;

#[derive(Clone, Copy)]
struct Edge {
    to: usize,
    cost: u32,
    // A junction changes threads without adding any visible geometry.
    core: Option<usize>,
}

pub struct Network {
    points: Vec<Vec3>,
    offsets: Vec<usize>,
    edges: Vec<Vec<Edge>>,
}

impl Network {
    pub fn new(threads: &[Thread]) -> Self {
        let mut offsets = vec![0];
        let mut points = Vec::new();
        for t in threads {
            points.extend_from_slice(&t.points);
            offsets.push(points.len());
        }
        let mut edges = vec![vec![]; points.len()];
        let mut connect = |a: usize, b: usize, core: Option<usize>| {
            let length = points[a].dist(points[b]);
            let cost = if core.is_some() {
                length
            } else {
                length * 3. + 8.
            };
            let cost = ((cost * 100.).round() as u32).max(1);
            edges[a].push(Edge { to: b, cost, core });
            edges[b].push(Edge { to: a, cost, core });
        };
        for (i, pair) in offsets.windows(2).enumerate() {
            for a in pair[0]..pair[1] - 1 {
                connect(a, a + 1, Some(a - i));
            }
        }
        // Join shared samples and nearby bundles in model space, never screen space.
        // Independent folds can have several junctions with the same neighbor.
        let mut order: Vec<_> = (0..points.len()).collect();
        order.sort_unstable_by(|&a, &b| points[a].x.total_cmp(&points[b].x));
        let owners: Vec<_> = threads
            .iter()
            .enumerate()
            .flat_map(|(i, t)| std::iter::repeat_n(i, t.points.len()))
            .collect();
        const GAP: f32 = 12.;
        for (i, &a) in order.iter().enumerate() {
            for &b in &order[i + 1..] {
                if points[b].x - points[a].x > GAP {
                    break;
                }
                if owners[a] != owners[b] && points[a].dist_sq(points[b]) <= GAP * GAP {
                    connect(a, b, None);
                }
            }
        }
        Self {
            points,
            offsets,
            edges,
        }
    }

    fn site(&self, (thread, p): (usize, Vec3)) -> usize {
        let start = self.offsets[thread];
        start
            + self.points[start..self.offsets[thread + 1]]
                .iter()
                .position(|&v| v == p)
                .expect("memory site on its thread")
    }

    fn tree(&self, start: usize) -> Vec<Option<(usize, Option<usize>, f32)>> {
        let mut prev = vec![None; self.points.len()];
        let mut cost = vec![u32::MAX; self.points.len()];
        cost[start] = 0;
        let mut pending = BinaryHeap::from([Reverse((0, start))]);
        while let Some(Reverse((d, a))) = pending.pop() {
            if d != cost[a] {
                continue;
            }
            for &e in &self.edges[a] {
                let next = d + e.cost;
                if next < cost[e.to] {
                    cost[e.to] = next;
                    prev[e.to] = Some((a, e.core, d as f32 / 100.));
                    pending.push(Reverse((next, e.to)));
                }
            }
        }
        prev
    }

    // One shortest-path tree for every linked destination. Shared trunks light once.
    pub fn trace(&self, sites: &[(usize, Vec3)]) -> Vec<(usize, f32)> {
        if sites.len() < 2 {
            return vec![];
        }
        let mut prev = self.tree(self.site(sites[0]));
        let mut path = Vec::new();
        for &site in &sites[1..] {
            let mut at = self.site(site);
            while let Some((parent, core, distance)) = prev[at].take() {
                if let Some(index) = core {
                    path.push((index, distance));
                }
                at = parent;
            }
        }
        path
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn all_branches_reach_the_spine() {
        let threads = crate::sculpture::make_sculpture();
        let net = Network::new(&threads);
        let prev = net.tree(0);
        let missing: Vec<_> = threads
            .iter()
            .enumerate()
            .filter(|(i, _)| prev[net.offsets[*i] + 1].is_none())
            .map(|(i, _)| i)
            .collect();
        assert!(missing.is_empty(), "disconnected: {missing:?}");
    }

    #[test]
    fn shared_trunks_only_use_existing_segments_once() {
        let threads = crate::sculpture::make_sculpture();
        let net = Network::new(&threads);
        let mut path = net.trace(&[
            (0, threads[0].points[0]),
            (0, threads[0].points[4]),
            (0, threads[0].points[7]),
        ]);
        path.sort_by_key(|p| p.0);
        assert_eq!(
            path.iter().map(|p| p.0).collect::<Vec<_>>(),
            (0..7).collect::<Vec<_>>()
        );
    }
}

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

/// A reusable tree for drawing many links at once. Home still uses the
/// shortest-path tree rooted at the hovered memory. For the lens we share a
/// spine root so the common portions of different paths can be drawn just once.
pub struct Bundle {
    points: Vec<Vec3>,
    offsets: Vec<usize>,
    parents: Vec<Option<Parent>>,
}

#[derive(Clone, Copy)]
struct Parent {
    index: usize,
    visible: bool,
}

impl Network {
    pub fn bundle(&self) -> Bundle {
        let root = self
            .points
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.dist_sq(Vec3::default())
                    .total_cmp(&b.dist_sq(Vec3::default()))
            })
            .map(|(i, _)| i)
            .unwrap_or(0);
        Bundle {
            points: self.points.clone(),
            offsets: self.offsets.clone(),
            parents: self
                .tree(root)
                .into_iter()
                .map(|step| {
                    step.map(|(index, core, _)| Parent {
                        index,
                        visible: core.is_some(),
                    })
                })
                .collect(),
        }
    }
}

impl Bundle {
    pub fn branch(&self, thread: usize, tip: Vec3) -> Vec<usize> {
        let start = self.offsets[thread];
        let Some(offset) = self.points[start..self.offsets[thread + 1]]
            .iter()
            .position(|p| *p == tip)
        else {
            return Vec::new();
        };
        std::iter::successors(Some(start + offset), |&i| self.parents[i].map(|p| p.index)).collect()
    }

    pub fn point(&self, index: usize) -> Vec3 {
        self.points[index]
    }

    // Junctions are traversable but invisible. Return independent segments so
    // the renderer cannot bridge a gap between the two surrounding threads.
    pub fn route<'a>(
        &'a self,
        a: &'a [usize],
        b: &'a [usize],
    ) -> impl Iterator<Item = (usize, usize)> + 'a {
        let shared = a
            .iter()
            .rev()
            .zip(b.iter().rev())
            .take_while(|(i, j)| i == j)
            .count();
        let (na, nb) = if shared == 0 {
            (0, 0)
        } else {
            (a.len() - shared, b.len() - shared)
        };
        let segment = move |&i: &usize| {
            let parent = self.parents[i]?;
            parent.visible.then_some((i, parent.index))
        };
        a[..na].iter().filter_map(segment).chain(
            b[..nb]
                .iter()
                .rev()
                .filter_map(segment)
                .map(|(i, j)| (j, i)),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thread(xs: &[f32]) -> Thread {
        Thread {
            region: crate::sculpture::Region::Nerve,
            color: 0,
            weight: 1.,
            points: xs.iter().map(|&x| Vec3::new(x, 0., 0.)).collect(),
            fibers: vec![],
        }
    }

    #[test]
    fn route_stops_at_shared_junction_and_handles_ancestor() {
        let bundle = Network::new(&[thread(&[-40., -20., 0., 20., 40.])]).bundle();
        let a = bundle.branch(0, bundle.point(0));
        let b = bundle.branch(0, bundle.point(3));
        let ancestor = bundle.branch(0, bundle.point(1));
        assert_eq!(
            bundle.route(&a, &b).collect::<Vec<_>>(),
            [(0, 1), (1, 2), (2, 3)]
        );
        assert_eq!(bundle.route(&a, &ancestor).collect::<Vec<_>>(), [(0, 1)]);
        assert_eq!(bundle.route(&ancestor, &a).collect::<Vec<_>>(), [(1, 0)]);
        assert!(bundle.route(&a, &a).next().is_none());
        assert!(bundle.route(&[0, 1], &[4, 3]).next().is_none());
    }

    #[test]
    fn nearby_threads_do_not_draw_a_junction_even_for_consecutive_indices() {
        let bundle = Network::new(&[thread(&[-40., 0.]), thread(&[5., 40.])]).bundle();
        let a = bundle.branch(0, bundle.point(0));
        let b = bundle.branch(1, bundle.point(3));
        assert_eq!(bundle.route(&a, &b).collect::<Vec<_>>(), [(0, 1), (2, 3)]);
        assert_eq!(bundle.route(&b, &a).collect::<Vec<_>>(), [(3, 2), (1, 0)]);
    }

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

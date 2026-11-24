//! Traversal, shortest paths, and cycles.
//!
//! The traversal functions accept neighbor iterators, so they can use explicit
//! adjacency lists, implicit grids, or computed state transitions. Use
//! [`HashMap::entry`] to memoize independent subproblems by their state key.
//! For recursive memoization, look up the cached value before recursing and
//! insert the result afterward so that recursive calls can borrow the map.

use std::cmp::Ordering;
use std::collections::{BinaryHeap, HashMap, HashSet, VecDeque};
use std::error::Error;
use std::fmt;
use std::hash::Hash;

/// Visits each reachable node once in breadth-first order, with its edge distance.
///
/// The start appears at distance zero. Nodes at the same distance follow
/// discovery order. Neighbor iterators must be finite. Total expected work is
/// O(V + E), with O(V) extra space for V reachable nodes and E emitted edges.
pub fn breadth_first<N, I>(
    start: N,
    mut neighbors: impl FnMut(&N) -> I,
) -> impl Iterator<Item = (N, usize)>
where
    N: Clone + Eq + Hash,
    I: IntoIterator<Item = N>,
{
    let mut seen = HashSet::from([start.clone()]);
    let mut pending = VecDeque::from([(start, 0_usize)]);
    std::iter::from_fn(move || {
        let (node, distance) = pending.pop_front()?;
        for next in neighbors(&node) {
            if seen.insert(next.clone()) {
                pending.push_back((next, distance + 1));
            }
        }
        Some((node, distance))
    })
}

/// Visits each reachable node once in depth-first preorder.
///
/// Explores branches in the order provided by the neighbor iterator. Each
/// iterator must be finite. Total expected work and worst-case extra space
/// are O(V + E) for V reachable nodes and E emitted edges.
pub fn depth_first<N, I>(start: N, mut neighbors: impl FnMut(&N) -> I) -> impl Iterator<Item = N>
where
    N: Clone + Eq + Hash,
    I: IntoIterator<Item = N>,
{
    let mut seen = HashSet::new();
    let mut pending = vec![start];
    std::iter::from_fn(move || {
        while let Some(node) = pending.pop() {
            if seen.insert(node.clone()) {
                let previous = pending.len();
                pending.extend(neighbors(&node));
                pending[previous..].reverse();
                return Some(node);
            }
        }
        None
    })
}

/// Finds components of an undirected graph in seed order.
///
/// Supply each vertex as a seed or make it reachable from a seed. Each
/// component starts at the first of its seeds and follows [`breadth_first`]
/// order. Duplicate seeds and edges are valid. The neighbor relation must
/// be symmetric. Expected time is O(S + V + E), and extra space is O(V), for
/// S seeds, V reached vertices, and E emitted edges.
pub fn connected_components<N, S, I>(seeds: S, mut neighbors: impl FnMut(&N) -> I) -> Vec<Vec<N>>
where
    N: Clone + Eq + Hash,
    S: IntoIterator<Item = N>,
    I: IntoIterator<Item = N>,
{
    let mut components = Vec::new();
    let mut seen = HashSet::new();
    for root in seeds {
        if !seen.contains(&root) {
            let component: Vec<_> = breadth_first(root, &mut neighbors)
                .map(|(node, _)| node)
                .collect();
            seen.extend(component.iter().cloned());
            components.push(component);
        }
    }
    components
}

/// A weighted route from the start to a matching goal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Path<N> {
    /// Sum of the route's edge costs.
    pub cost: u64,
    /// Ordered vertices, including both start and goal.
    pub nodes: Vec<N>,
}

/// The shortest route to a goal costs more than `u64::MAX`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostOverflow;

impl fmt::Display for CostOverflow {
    fn fmt(&self, format: &mut fmt::Formatter<'_>) -> fmt::Result {
        format.write_str("shortest route cost exceeds u64::MAX")
    }
}

impl Error for CostOverflow {}

/// Finds a minimum-cost route for nonnegative weights using Dijkstra's algorithm.
///
/// Returns `Ok(None)` when no goal is reachable and [`CostOverflow`] when the
/// shortest goal cost exceeds `u64::MAX`. Allows zero-cost edges. The heap uses
/// discovery order for equal-priority entries. On a finite graph, expected
/// time is O(V + E log(E + 1)) with O(V + E) extra space.
///
/// ```
/// use aoc_rust::search::dijkstra;
/// let edges: [&[(usize, u64)]; 3] = [&[(1, 3), (2, 10)], &[(2, 2)], &[]];
/// let route = dijkstra(0, |node| *node == 2, |node| edges[*node].iter().copied())
///     .unwrap().unwrap();
/// assert_eq!((route.cost, route.nodes), (5, vec![0, 1, 2]));
/// ```
pub fn dijkstra<N, I>(
    start: N,
    goal: impl FnMut(&N) -> bool,
    neighbors: impl FnMut(&N) -> I,
) -> Result<Option<Path<N>>, CostOverflow>
where
    N: Clone + Eq + Hash,
    I: IntoIterator<Item = (N, u64)>,
{
    a_star(start, goal, neighbors, |_| 0)
}

/// Finds a minimum-cost route using an admissible heuristic and nonnegative weights.
///
/// The heuristic must be stable, must never overestimate the remaining cost
/// to the nearest goal, and must equal zero at a goal. Zero is always valid.
/// The algorithm reopens improved nodes, which permits inconsistent
/// heuristics at the cost of potentially revisiting vertices and edges.
/// See [`dijkstra`] for output, tie handling, and the zero-heuristic bound.
pub fn a_star<N, I>(
    start: N,
    mut goal: impl FnMut(&N) -> bool,
    mut neighbors: impl FnMut(&N) -> I,
    mut heuristic: impl FnMut(&N) -> u64,
) -> Result<Option<Path<N>>, CostOverflow>
where
    N: Clone + Eq + Hash,
    I: IntoIterator<Item = (N, u64)>,
{
    let mut routes = HashMap::from([(start.clone(), (0_u128, None::<N>))]);
    let mut frontier = BinaryHeap::from([Candidate {
        priority: u128::from(heuristic(&start)),
        ordinal: 0,
        cost: 0,
        node: start,
    }]);
    let mut ordinal = 0;

    while let Some(Candidate { cost, node, .. }) = frontier.pop() {
        if cost != routes[&node].0 {
            continue;
        }
        if goal(&node) {
            let cost = u64::try_from(cost).map_err(|_| CostOverflow)?;
            let mut nodes = vec![node];
            while let Some(previous) = &routes[nodes.last().expect("route starts at the goal")].1 {
                nodes.push(previous.clone());
            }
            nodes.reverse();
            return Ok(Some(Path { cost, nodes }));
        }

        for (next, weight) in neighbors(&node) {
            let cost = cost.checked_add(u128::from(weight)).ok_or(CostOverflow)?;
            if routes.get(&next).is_some_and(|(known, _)| *known <= cost) {
                continue;
            }
            routes.insert(next.clone(), (cost, Some(node.clone())));
            ordinal += 1;
            frontier.push(Candidate {
                priority: cost.saturating_add(u128::from(heuristic(&next))),
                ordinal,
                cost,
                node: next,
            });
        }
    }

    Ok(None)
}

struct Candidate<N> {
    priority: u128,
    ordinal: u128,
    cost: u128,
    node: N,
}

impl<N> PartialEq for Candidate<N> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<N> Eq for Candidate<N> {}

impl<N> PartialOrd for Candidate<N> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<N> Ord for Candidate<N> {
    fn cmp(&self, other: &Self) -> Ordering {
        (other.priority, other.ordinal).cmp(&(self.priority, self.ordinal))
    }
}

/// Lengths of a deterministic transition sequence's tail and repeating cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cycle {
    /// Number of transitions from the start to the first cycle vertex.
    pub prefix: u128,
    /// Number of transitions between repeated visits to a cycle vertex.
    pub period: u128,
}

/// Applies Floyd's cycle detection to a deterministic sequence.
///
/// Returning `None` from the transition ends the sequence. Cyclic and
/// terminating sequences take linear time in their distinct state count
/// and a constant number of stored states. An infinite acyclic sequence
/// does not terminate.
///
/// # Panics
///
/// Panics if the prefix or period exceeds `u128::MAX`.
pub fn find_cycle<N: Eq>(start: N, mut next: impl FnMut(&N) -> Option<N>) -> Option<Cycle> {
    let mut slow = next(&start)?;
    let mut fast = next(&slow)?;
    while slow != fast {
        slow = next(&slow)?;
        let step = next(&fast)?;
        fast = next(&step)?;
    }
    let mut slow = start;
    let mut prefix = 0_u128;
    while slow != fast {
        slow = next(&slow)?;
        fast = next(&fast)?;
        prefix = prefix
            .checked_add(1)
            .expect("cycle prefix exceeds u128::MAX");
    }
    let mut period = 1_u128;
    fast = next(&fast)?;
    while fast != slow {
        fast = next(&fast)?;
        period = period
            .checked_add(1)
            .expect("cycle period exceeds u128::MAX");
    }
    Some(Cycle { prefix, period })
}

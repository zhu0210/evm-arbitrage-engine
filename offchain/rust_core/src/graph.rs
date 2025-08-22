use std::collections::VecDeque;

use alloy::primitives::map::HashSet;
use petgraph::visit::{EdgeRef, IntoEdges, IntoNodeIdentifiers, NodeCount, NodeIndexable};
use rust_decimal::Decimal;


/// SPFA negative weight ring search
pub fn find_arbitrage_opportunity<G, F>(
    graph: G,
    start_node: G::NodeId,
    mut edge_cost: F,
) -> Option<Vec<G::EdgeRef>>
where
    G: IntoEdges + IntoNodeIdentifiers + NodeIndexable + NodeCount,
    G::NodeId: Eq + std::hash::Hash,
    G::EdgeRef: Copy + EdgeRef,
    F: FnMut(G::EdgeRef) -> Decimal,
{
    let node_count = graph.node_count();
    if node_count == 0 {
        return None;
    }
    
    // helper: get node index
    let ix = |i: G::NodeId| graph.to_index(i);
    let mut distances = vec![Decimal::MAX; graph.node_bound()];
    distances[ix(start_node)] = Decimal::from(0);
    
    // Multiple AMMs may have the same trading pair, so multiple edges can exist between nodes
    // Record predecessor edges instead of nodes to retain AMM info.
    let mut predecessor_edges: Vec<Option<G::EdgeRef>> = vec![None; graph.node_bound()];

    let mut queue = VecDeque::with_capacity(node_count);
    queue.push_back(start_node);

    let mut in_queue = vec![false; graph.node_bound()];
    in_queue[ix(start_node)] = true;

    let mut relaxation_counts = vec![0; graph.node_bound()];

    while let Some(u) = queue.pop_front() {
        in_queue[ix(u)] = false;

        for edge in graph.edges(u) {
            let v = edge.target();
            let cost = edge_cost(edge);

            if distances[ix(u)] + cost < distances[ix(v)] {
                distances[ix(v)] = distances[ix(u)] + cost;
                predecessor_edges[ix(v)] = Some(edge);

                relaxation_counts[ix(v)] += 1;

                if relaxation_counts[ix(v)] >= node_count {
                    let mut cycle =
                        _reconstruct_cycle(v, &predecessor_edges, |nid| graph.to_index(nid));

                    if let Some(start_pos) =
                        cycle.iter().position(|edge| edge.source() == start_node)
                    {
                        cycle.rotate_left(start_pos);
                        return Some(cycle);
                    }
                }
                if !in_queue[ix(v)] {
                    queue.push_back(v);
                    in_queue[ix(v)] = true;
                }
            }
        }
    }

    None
}

fn _reconstruct_cycle<NodeId, EdgeRef>(
    trigger_node: NodeId,
    predecessor_edges: &[Option<EdgeRef>],
    to_index: impl Fn(NodeId) -> usize,
) -> Vec<EdgeRef>
where
    NodeId: Eq + std::hash::Hash + Copy,
    EdgeRef: petgraph::prelude::EdgeRef<NodeId = NodeId> + Copy,
{
    let mut path_nodes = HashSet::new();
    let mut current_node = trigger_node;

    loop {
        if !path_nodes.insert(current_node) {
            break;
        }
        let edge =
            predecessor_edges[to_index(current_node)].expect("Predecessor must exist in a ring");
        current_node = edge.source();
    }

    let cycle_start_node = current_node;
    let mut cycle: Vec<EdgeRef> = Vec::new();

    loop {
        let edge =
            predecessor_edges[to_index(current_node)].expect("Predecessor must exist in a ring");
        cycle.push(edge);
        current_node = edge.source();
        if current_node == cycle_start_node {
            break;
        }
    }

    cycle.reverse();
    cycle
}

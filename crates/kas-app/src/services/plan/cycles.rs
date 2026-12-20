//! Directed-graph cycle checks for parent links and `DependsOn` edges.

/// True when adding `from → to` would close a cycle in `edges`.
///
/// `edges` are existing directed pairs. A self-link is a cycle.
#[must_use]
pub(super) fn would_cycle<Id: Copy + Eq>(edges: &[(Id, Id)], from: Id, to: Id) -> bool {
    if from == to {
        return true;
    }
    reaches(edges, to, from)
}

fn reaches<Id: Copy + Eq>(edges: &[(Id, Id)], start: Id, target: Id) -> bool {
    let mut stack = vec![start];
    let mut seen = Vec::new();
    while let Some(id) = stack.pop() {
        if id == target {
            return true;
        }
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        for (from, to) in edges {
            if *from == id {
                stack.push(*to);
            }
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::would_cycle;

    #[test]
    fn detects_parent_and_edge_cycles() {
        assert!(would_cycle(&[(1, 2), (2, 3)], 3, 1));
        assert!(!would_cycle(&[(1, 2), (2, 3)], 1, 3));
        assert!(would_cycle(&[], 4, 4));
    }
}

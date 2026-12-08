//! The last few diagrams parsed and laid out, by source.
//!
//! The pane draws every frame, and parsing and laying out a diagram every
//! frame repeats the same work for as long as it is open. A small cache keyed
//! by the source's hash answers those frames; a new diagram is a new key. UI
//! thread only, so a thread-local with no lock.

use std::cell::RefCell;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::rc::Rc;

use super::layout::{self, Layout};
use super::mermaid::{self, PlanGraph};

/// How many diagrams are kept: one per open mermaid pane is the common case.
const KEPT: usize = 4;

/// A diagram parsed and laid out.
pub(super) type LaidOut = Rc<(PlanGraph, Layout)>;

thread_local! {
    static LAID_OUT: RefCell<Vec<(u64, LaidOut)>> =
        const { RefCell::new(Vec::new()) };
}

/// `source` parsed and laid out, from the cache when it was seen recently.
pub(super) fn laid_out(source: &str) -> LaidOut {
    let key = {
        let mut hasher = DefaultHasher::new();
        source.hash(&mut hasher);
        hasher.finish()
    };
    LAID_OUT.with(|cache| {
                let mut cache = cache.borrow_mut();
                if let Some(position) = cache.iter().position(|(hash, _)| *hash == key) {
                    // Most recent last, so the oldest is the one evicted.
                    let entry = cache.remove(position);
                    let laid = Rc::clone(&entry.1);
                    cache.push(entry);
                    return laid;
                }
                let graph = mermaid::parse(source);
                let arranged = layout::layout(&graph);
                let laid = Rc::new((graph, arranged));
                if cache.len() == KEPT {
                    cache.remove(0);
                }
                cache.push((key, Rc::clone(&laid)));
                laid
            })
}

#[cfg(test)]
mod tests {
    use std::rc::Rc;

    use super::laid_out;

    /// The same source is parsed once and then answered from the cache.
    #[test]
    fn the_same_source_is_laid_out_once() {
        let source = "flowchart LR\n    a[\"a\"]\n    b[\"b\"]\n    a --> b\n";

        let first = laid_out(source);
        let second = laid_out(source);

        assert!(Rc::ptr_eq(&first, &second));
        assert_eq!(first.0.nodes.len(), 2);
        assert_eq!(first.1.cards.len(), 2);
    }
}

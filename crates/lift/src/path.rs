use super::ExprLocation;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

// Each descent allocates one link. Cloning a complete path per source span
// otherwise makes navigation quadratic for nested operators.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(from = "Vec<usize>", into = "Vec<usize>")]
pub struct ExprPath(Option<Arc<Step>>);

#[derive(Debug)]
struct Step {
    prefix: ExprPath,
    index: usize,
    depth: usize,
}

impl ExprPath {
    pub(super) fn child(&self, index: usize) -> Self {
        Self(Some(Arc::new(Step {
            prefix: self.clone(),
            index,
            depth: self.depth() + 1,
        })))
    }

    fn depth(&self) -> usize {
        self.0.as_ref().map_or(0, |s| s.depth)
    }

    fn indices(&self) -> impl Iterator<Item = usize> {
        std::iter::successors(self.0.as_deref(), |s| s.prefix.0.as_deref()).map(|s| s.index)
    }

    pub fn matches(&self, path: &[usize]) -> bool {
        self.depth() == path.len() && self.indices().eq(path.iter().rev().copied())
    }
}

impl From<Vec<usize>> for ExprPath {
    fn from(path: Vec<usize>) -> Self {
        path.into_iter()
            .fold(Self::default(), |prefix, i| prefix.child(i))
    }
}

impl From<ExprPath> for Vec<usize> {
    fn from(path: ExprPath) -> Self {
        let mut out: Vec<_> = path.indices().collect();
        out.reverse();
        out
    }
}

// For the browser only. Keep the index of a preceding span for the prefix,
// even when parentheses give one expression several source spans.
pub fn pack_paths(sites: &mut [ExprLocation]) {
    let mut ancestors = Vec::<(usize, Arc<Step>)>::new();
    for (i, site) in sites.iter_mut().enumerate() {
        let Some(step) = site.path.0.clone() else {
            continue;
        };
        ancestors.truncate(step.depth - 1);
        if let (Some(parent), Some((id, prev))) = (&step.prefix.0, ancestors.last())
            && Arc::ptr_eq(parent, prev)
        {
            site.parent = Some(*id);
            site.path = ExprPath::default().child(step.index);
        }
        if ancestors.len() == step.depth - 1 {
            ancestors.push((i, step));
        }
    }
}

//! A maximum-weight matching of maximum cardinality on a general graph, see
//! [`max_weight_matching`].

use std::{
    fmt::Debug,
    ops::{Add, Sub},
};

pub use wide::Wide;

mod wide;

/// The weight of an edge: an unsigned integer, as wide as the weights need.
///
/// Implemented for the unsigned integer types of the standard library and for [`Wide`], of any
/// width.
pub trait Weight: Copy + Ord + Debug + Add<Output = Self> + Sub<Output = Self> {
    /// The weight `0`.
    const ZERO: Self;

    /// The weight `1`.
    const ONE: Self;

    /// `self + other`, [`None`] if that does not fit.
    fn checked_add(self, other: Self) -> Option<Self>;

    /// Half of `self`, rounded down.
    fn half(self) -> Self;
}

macro_rules! impl_weight {
    ($($ty:ty),*) => {$(
        impl Weight for $ty {
            const ZERO: Self = 0;
            const ONE: Self = 1;

            fn checked_add(self, other: Self) -> Option<Self> {
                <$ty>::checked_add(self, other)
            }

            fn half(self) -> Self {
                self / 2
            }
        }
    )*};
}

impl_weight!(u8, u16, u32, u64, u128, usize);

/// Pairs up as many of the vertices `0..len` as possible and, of all ways to pair up that many,
/// takes one whose pairs weigh the most in sum.
///
/// `weight(u, v)` is the weight of the edge between `u` and `v`, asked once for every `u < v`;
/// [`None`] if there is no edge, i.e. `u` and `v` must not be paired. Returns each vertex's
/// partner, [`None`] for one left unpaired. Among several matchings equally good, which one it
/// returns is unspecified, but always the same for the same weights.
///
/// Takes `O(len³)` time and memory for `len²` weights.
///
/// # Panics
///
/// If `W` cannot hold `4 · (⌊len / 2⌋ + 1) · max + 4`, where `max` is the greatest weight.
pub fn max_weight_matching<W: Weight>(
    len: usize,
    weight: impl FnMut(usize, usize) -> Option<W>,
) -> Vec<Option<usize>> {
    let mut matcher = Matcher::new(len, weight);
    matcher.solve();
    matcher.mate
}

// The primal-dual method of Edmonds as Galil presents it in "Efficient algorithms for finding
// maximum matching in graphs" (ACM Computing Surveys 18, 1986), section 3, in `O(n³)` for dense
// graphs, as Joris van Rantwijk's `mwmatching.py` lays it out; the comments of the steps follow it.
// Unlike there, an augmentation dissolves only the two alternating trees it joins and keeps the
// others (`Matcher::dissolve`), which spares scanning the edges of every S-vertex again after every
// augmentation: what makes it fast on the dense graphs of a Swiss round.
//
// Maximum cardinality comes from the weights: every edge weighs `c` more than it was given, where
// `c = ⌊len / 2⌋ · max + 1` exceeds the weight of any matching, so that a matching of more pairs
// always weighs more. That keeps every dual variable non-negative, so unsigned weights do: every
// vertex is either free, with the dual it started out with at most, or matched along a tight edge,
// with a dual of at most twice its weight; a blossom's dual is at most its matched edges' weight.
// The dual variables are doubled (the slack of an edge is `dual(u) + dual(v) − 2 · weight`), so
// that integers hold them exactly; the slack of an edge between two S-blossoms is always even.

/// A blossom's or a vertex's label: where it is in the alternating trees.
type Label = u8;

/// In no alternating tree.
const FREE: Label = 0;

/// An outer vertex or blossom, at an even distance from the root of its alternating tree.
const S: Label = 1;

/// An inner vertex or blossom, at an odd distance from the root of its alternating tree.
const T: Label = 2;

/// Set on an S-blossom while [`Matcher::scan_blossom`] traces it.
const BREADCRUMB: Label = 4;

/// An edge of the graph, by its vertices, with its weight (plus `c`), which [`Matcher::slack`]
/// takes from here rather than from the matrix, read row by row.
type Edge<W> = (usize, usize, W);

/// An edge seen from one of its ends: from the vertex `from` to the vertex `at`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct End {
    at: usize,
    from: usize,
}

impl End {
    /// The same edge seen from its other end.
    fn flip(self) -> Self {
        Self {
            at: self.from,
            from: self.at,
        }
    }
}

/// The state of the algorithm. The vertices are `0..n`, the blossoms (non-trivial ones) `n..2n`;
/// what the vectors of length `2n` hold for a vertex is for it as a trivial blossom.
struct Matcher<W> {
    n: usize,
    /// The weight of every edge plus `c`, row by row; [`Weight::ZERO`] where there is no edge
    /// (every edge weighs at least `c > 0`).
    weights: Vec<W>,
    /// Each vertex's partner.
    mate: Vec<Option<usize>>,
    /// Each top-level blossom's label and, for a vertex inside a T-blossom, whether it was reached
    /// by an edge from an S-vertex (then `T`).
    label: Vec<Label>,
    /// The edge through which a labelled top-level blossom (or a labelled vertex) got its label,
    /// seen from inside it; [`None`] for the root of an alternating tree.
    label_end: Vec<Option<End>>,
    /// The alternating tree of each labelled top-level blossom, by the vertex at its root.
    tree: Vec<usize>,
    /// The top-level blossom each vertex is in.
    in_blossom: Vec<usize>,
    /// The blossom a blossom is a child of, [`None`] for a top-level one.
    parent: Vec<Option<usize>>,
    /// The children of a blossom, around it, starting at the one holding its base.
    children: Vec<Vec<usize>>,
    /// `ends[b][i]` is the edge between `children[b][i]` and `children[b][i + 1]` (cyclically),
    /// seen from the latter: its `at` lies in `children[b][i]`.
    ends: Vec<Vec<End>>,
    /// Each blossom's base, [`None`] for a blossom not in use.
    base: Vec<Option<usize>>,
    /// For a free vertex (or one inside a T-blossom) the least-slack edge to an S-vertex; for a
    /// top-level S-blossom the least-slack edge to another S-blossom.
    best_edge: Vec<Option<Edge<W>>>,
    /// For a top-level S-blossom, the least-slack edge to each other S-blossom it has edges to;
    /// [`None`] where not known.
    best_edges: Vec<Option<Vec<Edge<W>>>>,
    /// The ids of the blossoms not in use.
    unused: Vec<usize>,
    /// The dual variable of each vertex and blossom, doubled.
    dual: Vec<W>,
    /// The S-vertices whose edges are still to be scanned.
    queue: Vec<usize>,
}

impl<W: Weight> Matcher<W> {
    fn new(n: usize, mut weight: impl FnMut(usize, usize) -> Option<W>) -> Self {
        let mut weights = vec![W::ZERO; n * n];
        // a weight given may be zero: which pairs are edges, until `c` is added
        let mut edge = vec![false; n * n];
        let mut max = None;
        for u in 0..n {
            for v in u + 1..n {
                if let Some(weight) = weight(u, v) {
                    weights[u * n + v] = weight;
                    edge[u * n + v] = true;
                    max = max.max(Some(weight));
                }
            }
        }
        let mut dual = vec![W::ZERO; 2 * n];
        if let Some(max) = max {
            let too_large = || panic!("the weights are too large for their type: {max:?}");
            let mut c = W::ONE;
            for _ in 0..n / 2 {
                c = c.checked_add(max).unwrap_or_else(too_large);
            }
            let top = c.checked_add(max).unwrap_or_else(too_large);
            // every sum of the algorithm stays within `4 · top`, see above
            let _ = top
                .checked_add(top)
                .and_then(|double| double.checked_add(double))
                .unwrap_or_else(too_large);
            for u in 0..n {
                for v in u + 1..n {
                    if edge[u * n + v] {
                        weights[u * n + v] = weights[u * n + v] + c;
                        weights[v * n + u] = weights[u * n + v];
                    }
                }
            }
            dual[..n].fill(top);
        }
        Self {
            n,
            weights,
            mate: vec![None; n],
            label: vec![FREE; 2 * n],
            label_end: vec![None; 2 * n],
            tree: vec![0; 2 * n],
            in_blossom: (0..n).collect(),
            parent: vec![None; 2 * n],
            children: vec![Vec::new(); 2 * n],
            ends: vec![Vec::new(); 2 * n],
            base: (0..n).map(Some).chain((n..2 * n).map(|_| None)).collect(),
            best_edge: vec![None; 2 * n],
            best_edges: vec![None; 2 * n],
            unused: (n..2 * n).rev().collect(),
            dual,
            queue: Vec::new(),
        }
    }

    /// The weight of the edge between `u` and `v` (plus `c`), [`Weight::ZERO`] if there is none.
    fn weight(&self, u: usize, v: usize) -> W {
        self.weights[u * self.n + v]
    }

    /// The slack of an edge between two different top-level blossoms.
    fn slack(&self, (u, v, weight): Edge<W>) -> W {
        self.dual[u] + self.dual[v] - (weight + weight)
    }

    /// Whether `slack` is less than that of `best`, if there is a best edge yet.
    fn beats(&self, slack: W, best: Option<Edge<W>>) -> bool {
        best.is_none_or(|best| slack < self.slack(best))
    }

    /// Appends the vertices in blossom `b` to `out`.
    fn push_leaves(&self, b: usize, out: &mut Vec<usize>) {
        if b < self.n {
            out.push(b);
        } else {
            for &child in &self.children[b] {
                self.push_leaves(child, out);
            }
        }
    }

    /// The vertices in blossom `b`.
    fn leaves(&self, b: usize) -> Vec<usize> {
        let mut leaves = Vec::new();
        self.push_leaves(b, &mut leaves);
        leaves
    }

    /// Labels the top-level blossom of vertex `w`, reached through `end`, and, for a T-blossom,
    /// the partner of its base as an S-vertex.
    fn assign_label(&mut self, w: usize, label: Label, end: Option<End>) {
        let b = self.in_blossom[w];
        debug_assert!(self.label[w] == FREE && self.label[b] == FREE);
        self.label[w] = label;
        self.label[b] = label;
        self.tree[b] = match end {
            Some(end) => self.tree[self.in_blossom[end.at]],
            None => w,
        };
        self.label_end[w] = end;
        self.label_end[b] = end;
        self.best_edge[w] = None;
        self.best_edge[b] = None;
        if label == S {
            // b became an S-blossom: its vertices are to be scanned
            let mut queue = std::mem::take(&mut self.queue);
            self.push_leaves(b, &mut queue);
            self.queue = queue;
        } else {
            // b became a T-blossom: the partner of its base becomes an S-vertex
            let base = self.base[b].expect("a blossom in use has a base");
            let mate = self.mate[base].expect("a T-blossom's base is matched");
            self.assign_label(
                mate,
                S,
                Some(End {
                    at: base,
                    from: mate,
                }),
            );
        }
    }

    /// Traces back from the S-vertices `v` and `w` to find a new blossom or an augmenting path:
    /// the base of the new blossom, or [`None`] for an augmenting path.
    fn scan_blossom(&mut self, v: usize, w: usize) -> Option<usize> {
        let mut path = Vec::new();
        let mut base = None;
        let (mut v, mut w) = (Some(v), Some(w));
        while let Some(vertex) = v {
            // look for a breadcrumb in v's blossom, or put a new one there
            let b = self.in_blossom[vertex];
            if self.label[b] & BREADCRUMB != 0 {
                base = self.base[b];
                break;
            }
            debug_assert_eq!(self.label[b], S);
            path.push(b);
            self.label[b] = S | BREADCRUMB;
            // trace one step back
            v = self.label_end[b].map(|end| {
                let t = self.in_blossom[end.at];
                debug_assert_eq!(self.label[t], T);
                self.label_end[t].expect("a T-blossom has a label end").at
            });
            // alternate between v and w
            if w.is_some() {
                std::mem::swap(&mut v, &mut w);
            }
        }
        for b in path {
            self.label[b] = S;
        }
        base
    }

    /// Makes a new blossom of the S-blossoms that `edge` joins, around `base`, and relabels it.
    fn add_blossom(&mut self, base: usize, (v, w): (usize, usize)) {
        let bb = self.in_blossom[base];
        let mut bv = self.in_blossom[v];
        let mut bw = self.in_blossom[w];
        let b = self.unused.pop().expect("there are at most n/2 blossoms");
        self.base[b] = Some(base);
        self.parent[b] = None;
        self.parent[bb] = Some(b);
        // the sub-blossoms around the cycle, from the base along v's side, then back along w's
        let mut path = Vec::new();
        let mut ends = Vec::new();
        while bv != bb {
            self.parent[bv] = Some(b);
            path.push(bv);
            let end = self.label_end[bv].expect("a sub-blossom off the base has a label end");
            ends.push(end);
            bv = self.in_blossom[end.at];
        }
        path.push(bb);
        path.reverse();
        ends.reverse();
        ends.push(End { at: v, from: w });
        while bw != bb {
            self.parent[bw] = Some(b);
            path.push(bw);
            let end = self.label_end[bw].expect("a sub-blossom off the base has a label end");
            ends.push(end.flip());
            bw = self.in_blossom[end.at];
        }
        debug_assert_eq!(self.label[bb], S);
        self.label[b] = S;
        self.label_end[b] = self.label_end[bb];
        self.tree[b] = self.tree[bb];
        self.dual[b] = W::ZERO;
        self.children[b] = path;
        self.ends[b] = ends;
        // the T-vertices of the new blossom become S-vertices
        for leaf in self.leaves(b) {
            if self.label[self.in_blossom[leaf]] == T {
                self.queue.push(leaf);
            }
            self.in_blossom[leaf] = b;
        }
        // the least-slack edges to each other S-blossom
        let mut best_to = vec![None; 2 * self.n];
        for child in self.children[b].clone() {
            match self.best_edges[child].take() {
                Some(edges) => {
                    for edge in edges {
                        self.consider(b, edge, &mut best_to);
                    }
                }
                None => self.consider_edges_of(child, b, &mut best_to),
            }
            self.best_edge[child] = None;
        }
        self.set_best_edges(b, best_to);
    }

    /// Notes `edge` in `best_to` (by top-level blossom) if it is the least-slack edge yet from the
    /// S-blossom `b` to another S-blossom.
    fn consider(&self, b: usize, (i, j, weight): Edge<W>, best_to: &mut [Option<Edge<W>>]) {
        let (i, j) = if self.in_blossom[j] == b {
            (j, i)
        } else {
            (i, j)
        };
        let bj = self.in_blossom[j];
        let edge = (i, j, weight);
        if bj != b && self.label[bj] == S && self.beats(self.slack(edge), best_to[bj]) {
            best_to[bj] = Some(edge);
        }
    }

    /// [`Self::consider`]s every edge from the vertices in `child`, a blossom inside `b` or `b`
    /// itself.
    fn consider_edges_of(&self, child: usize, b: usize, best_to: &mut [Option<Edge<W>>]) {
        for leaf in self.leaves(child) {
            for other in 0..self.n {
                let weight = self.weight(leaf, other);
                if weight != W::ZERO {
                    self.consider(b, (leaf, other, weight), best_to);
                }
            }
        }
    }

    /// Takes the least-slack edges `best_to` from the S-blossom `b` to each other S-blossom as its
    /// best edges.
    fn set_best_edges(&mut self, b: usize, best_to: Vec<Option<Edge<W>>>) {
        let edges: Vec<Edge<W>> = best_to.into_iter().flatten().collect();
        let mut best = None;
        for &edge in &edges {
            if self.beats(self.slack(edge), best) {
                best = Some(edge);
            }
        }
        self.best_edge[b] = best;
        self.best_edges[b] = (b >= self.n).then_some(edges);
    }

    /// Dissolves the top-level blossom `b`: a T-blossom whose dual reached zero, relabelling its
    /// children; or, `unlabelled`, an S-blossom of dual zero whose tree [`Self::dissolve`]
    /// dissolved, also any such blossoms inside it.
    fn expand_blossom(&mut self, b: usize, unlabelled: bool) {
        let children = std::mem::take(&mut self.children[b]);
        // the children become top-level blossoms
        for &s in &children {
            self.parent[s] = None;
            if s < self.n {
                self.in_blossom[s] = s;
            } else if unlabelled && self.dual[s] == W::ZERO {
                // recursively expand this sub-blossom
                self.expand_blossom(s, unlabelled);
            } else {
                for leaf in self.leaves(s) {
                    self.in_blossom[leaf] = s;
                }
            }
        }
        let ends = std::mem::take(&mut self.ends[b]);
        // a T-blossom: relabel its children
        if !unlabelled && self.label[b] == T {
            let len = children.len() as isize;
            let at = |j: isize| j.rem_euclid(len) as usize;
            // the edge that labelled b leads into the child `entry`
            let mut end = self.label_end[b].expect("a T-blossom has a label end");
            let entry = self.in_blossom[end.from];
            // go from the entry child to the base child along the even-length path around the
            // blossom
            let mut j = children.iter().position(|&child| child == entry).unwrap() as isize;
            let (step, flip) = if j & 1 == 1 {
                j -= len;
                (1, false)
            } else {
                (-1, true)
            };
            let around = |j: isize| {
                let end = ends[at(j - isize::from(flip))];
                if flip { end.flip() } else { end }
            };
            while j != 0 {
                // relabel the T-sub-blossom
                self.label[end.from] = FREE;
                self.label[around(j).from] = FREE;
                self.assign_label(end.from, T, Some(end));
                // step to the next S-sub-blossom and note its forward edge
                j += step;
                end = around(j);
                j += step;
            }
            // relabel the base T-sub-blossom without stepping through to its mate, which is
            // labelled already
            let bv = children[at(j)];
            self.label[end.from] = T;
            self.label[bv] = T;
            self.tree[bv] = self.tree[self.in_blossom[end.at]];
            self.label_end[end.from] = Some(end);
            self.label_end[bv] = Some(end);
            self.best_edge[bv] = None;
            // the sub-blossoms on the rest of the cycle become free, unless one of their vertices
            // was reached from an S-vertex
            j += step;
            while children[at(j)] != entry {
                let bv = children[at(j)];
                if self.label[bv] != S
                    && let Some(v) = self.leaves(bv).into_iter().find(|&v| self.label[v] != FREE)
                {
                    debug_assert_eq!(self.label[v], T);
                    debug_assert_eq!(self.in_blossom[v], bv);
                    self.label[v] = FREE;
                    let base = self.base[bv].expect("a blossom in use has a base");
                    let mate = self.mate[base].expect("a sub-blossom's base is matched");
                    self.label[mate] = FREE;
                    self.assign_label(v, T, self.label_end[v]);
                }
                j += step;
            }
        }
        self.label[b] = FREE;
        self.label_end[b] = None;
        self.base[b] = None;
        self.best_edge[b] = None;
        self.best_edges[b] = None;
        self.unused.push(b);
    }

    /// Swaps the matched and unmatched edges along the even-length path around blossom `b` from
    /// the child holding vertex `v` to its base, so that `v` becomes its base.
    fn augment_blossom(&mut self, b: usize, v: usize) {
        // the child of b holding v
        let mut t = v;
        while self.parent[t] != Some(b) {
            t = self.parent[t].expect("v lies in b");
        }
        if t >= self.n {
            self.augment_blossom(t, v);
        }
        let len = self.children[b].len() as isize;
        let at = |j: isize| j.rem_euclid(len) as usize;
        let i = self.children[b]
            .iter()
            .position(|&child| child == t)
            .unwrap();
        let mut j = i as isize;
        let (step, flip) = if i & 1 == 1 {
            j -= len;
            (1, false)
        } else {
            (-1, true)
        };
        // around the blossom to its base
        while j != 0 {
            j += step;
            let t = self.children[b][at(j)];
            let end = self.ends[b][at(j - isize::from(flip))];
            let end = if flip { end.flip() } else { end };
            if t >= self.n {
                self.augment_blossom(t, end.at);
            }
            j += step;
            let t = self.children[b][at(j)];
            if t >= self.n {
                self.augment_blossom(t, end.from);
            }
            self.mate[end.at] = Some(end.from);
            self.mate[end.from] = Some(end.at);
        }
        // the child holding v becomes the first
        self.children[b].rotate_left(i);
        self.ends[b].rotate_left(i);
        self.base[b] = self.base[self.children[b][0]];
        debug_assert_eq!(self.base[b], Some(v));
    }

    /// Swaps the matched and unmatched edges along the augmenting path through `edge` between two
    /// S-vertices of different alternating trees.
    fn augment_matching(&mut self, (v, w): (usize, usize)) {
        for (mut s, mut mate) in [(v, w), (w, v)] {
            // from s back to the root of its tree
            loop {
                let bs = self.in_blossom[s];
                debug_assert_eq!(self.label[bs], S);
                if bs >= self.n {
                    self.augment_blossom(bs, s);
                }
                self.mate[s] = Some(mate);
                let Some(end) = self.label_end[bs] else {
                    // reached the root
                    break;
                };
                let t = end.at;
                let bt = self.in_blossom[t];
                debug_assert_eq!(self.label[bt], T);
                debug_assert_eq!(self.base[bt], Some(t));
                let end = self.label_end[bt].expect("a T-blossom has a label end");
                s = end.at;
                let j = end.from;
                if bt >= self.n {
                    self.augment_blossom(bt, j);
                }
                self.mate[j] = Some(s);
                mate = j;
            }
        }
    }

    /// Grows alternating trees from the free vertices and augments the matching along the paths
    /// they find, until there are none.
    fn solve(&mut self) {
        for v in 0..self.n {
            if self.mate[v].is_none() {
                self.assign_label(v, S, None);
            }
        }
        while let Some(roots) = self.grow() {
            self.dissolve(roots);
        }
    }

    /// After augmenting the path between the alternating trees rooted at `roots`, whose vertices
    /// are all matched now, makes their blossoms unlabelled and repairs what the other trees noted
    /// about their S-vertices.
    //
    // Galil starts a new stage instead, removing every label, which scans every edge of every
    // S-vertex again after every augmentation; keeping the other trees scans only the edges of
    // the vertices whose notes went stale.
    fn dissolve(&mut self, roots: [usize; 2]) {
        let n = self.n;
        let mut dissolved = vec![false; n];
        for b in 0..2 * n {
            if self.parent[b].is_none()
                && self.base[b].is_some()
                && self.label[b] != FREE
                && roots.contains(&self.tree[b])
            {
                for leaf in self.leaves(b) {
                    dissolved[leaf] = true;
                }
                let s_blossom = self.label[b] == S;
                self.clear_labels(b);
                // an S-blossom whose dual is zero is expanded, as at the end of Galil's stages
                if s_blossom && b >= n && self.dual[b] == W::ZERO {
                    self.expand_blossom(b, true);
                }
            }
        }
        let is_s = |this: &Self, v: usize| this.label[this.in_blossom[v]] == S;
        let mut queue = std::mem::take(&mut self.queue);
        queue.retain(|&v| is_s(self, v));
        self.queue = queue;
        // the notes of the vertices outside S-blossoms: the least-slack edge to an S-vertex, and
        // whether one inside a T-blossom was reached from one
        for v in 0..n {
            let bv = self.in_blossom[v];
            if self.label[bv] == S {
                continue;
            }
            if bv != v && self.label[v] == T {
                let end = self.label_end[v].expect("a vertex reached has a label end");
                if !is_s(self, end.at) {
                    self.label[v] = FREE;
                    self.label_end[v] = None;
                    self.best_edge[v] = self.least_slack_from_s(v);
                    if let Some(edge) = self.best_edge[v]
                        && self.slack(edge) == W::ZERO
                    {
                        self.label[v] = T;
                        self.label_end[v] = Some(End {
                            at: edge.0,
                            from: v,
                        });
                    }
                }
            } else if self.label[v] == FREE
                && (dissolved[v] || self.best_edge[v].is_some_and(|edge| !is_s(self, edge.0)))
            {
                self.best_edge[v] = self.least_slack_from_s(v);
            }
        }
        // the least-slack edges of the S-blossoms to other S-blossoms
        for b in 0..2 * n {
            if self.parent[b].is_none()
                && self.base[b].is_some()
                && self.label[b] == S
                && self.best_edge[b].is_some_and(|edge| !is_s(self, edge.1))
            {
                if b < n {
                    self.best_edge[b] = self
                        .least_slack_from_s(b)
                        .map(|(s, v, weight)| (v, s, weight));
                } else {
                    let mut best_to = vec![None; 2 * n];
                    self.consider_edges_of(b, b, &mut best_to);
                    self.set_best_edges(b, best_to);
                }
            }
        }
    }

    /// Removes the labels of blossom `b` and everything inside it, and what they noted.
    fn clear_labels(&mut self, b: usize) {
        self.label[b] = FREE;
        self.label_end[b] = None;
        self.best_edge[b] = None;
        self.best_edges[b] = None;
        for i in 0..self.children[b].len() {
            self.clear_labels(self.children[b][i]);
        }
    }

    /// The least-slack edge from an S-vertex outside the top-level blossom of `v` to the vertex
    /// `v`, as `(S-vertex, v, weight)`.
    fn least_slack_from_s(&self, v: usize) -> Option<Edge<W>> {
        let bv = self.in_blossom[v];
        let mut best = None;
        for s in 0..self.n {
            // the matrix is symmetric: read it along the row of `v`
            let weight = self.weight(v, s);
            let bs = self.in_blossom[s];
            if weight != W::ZERO && bs != bv && self.label[bs] == S {
                let edge = (s, v, weight);
                if self.beats(self.slack(edge), best) {
                    best = Some(edge);
                }
            }
        }
        best
    }

    /// Grows the alternating trees until it finds an augmenting path, which it augments, or
    /// knows there is none: the roots of the two trees the path joined, [`None`] if there is none.
    fn grow(&mut self) -> Option<[usize; 2]> {
        let n = self.n;
        loop {
            // scan the edges of the S-vertices queued, for tight ones
            while let Some(v) = self.queue.pop() {
                debug_assert_eq!(self.label[self.in_blossom[v]], S);
                for w in 0..n {
                    let weight = self.weight(v, w);
                    if weight == W::ZERO {
                        continue;
                    }
                    let bv = self.in_blossom[v];
                    let bw = self.in_blossom[w];
                    if bv == bw {
                        // an edge inside a blossom
                        continue;
                    }
                    let slack = self.slack((v, w, weight));
                    if slack == W::ZERO {
                        let end = Some(End { at: v, from: w });
                        if self.label[bw] == FREE {
                            // w is free: label it T and its partner S
                            self.assign_label(w, T, end);
                        } else if self.label[bw] == S {
                            // an edge between S-blossoms: a blossom or an augmenting path
                            match self.scan_blossom(v, w) {
                                Some(base) => self.add_blossom(base, (v, w)),
                                None => {
                                    let roots = [self.tree[bv], self.tree[bw]];
                                    self.augment_matching((v, w));
                                    return Some(roots);
                                }
                            }
                        } else if self.label[w] == FREE {
                            // w is inside a T-blossom but not yet reached from an S-vertex: note
                            // that it is, for when the blossom is expanded
                            self.label[w] = T;
                            self.label_end[w] = end;
                        }
                    } else if self.label[bw] == S {
                        // the least-slack edge to a different S-blossom
                        if self.beats(slack, self.best_edge[bv]) {
                            self.best_edge[bv] = Some((v, w, weight));
                        }
                    } else if self.label[w] == FREE && self.beats(slack, self.best_edge[w]) {
                        // the least-slack edge to the free vertex w (or one inside a T-blossom)
                        self.best_edge[w] = Some((v, w, weight));
                    }
                }
            }
            // no tight edge left to scan: change the duals by as much as they can
            match self.change_duals() {
                Change::Optimal => return None,
                Change::Tight(s) => self.queue.push(s),
                Change::Expand(b) => self.expand_blossom(b, false),
            }
        }
    }

    /// Changes the dual variables by the most they can change while staying feasible.
    fn change_duals(&mut self) -> Change {
        let n = self.n;
        // a vertex's dual reaches zero: the matching is optimal
        let mut delta = self.dual[..n].iter().min().copied().unwrap_or(W::ZERO);
        let mut change = Change::Optimal;
        // an edge between an S-vertex and a free vertex becomes tight
        for v in 0..n {
            if self.label[self.in_blossom[v]] == FREE
                && let Some(edge) = self.best_edge[v]
            {
                let slack = self.slack(edge);
                if slack < delta {
                    delta = slack;
                    change = Change::Tight(edge.0);
                }
            }
        }
        // an edge between two S-blossoms becomes tight
        for b in 0..2 * n {
            if self.parent[b].is_none()
                && self.label[b] == S
                && let Some(edge) = self.best_edge[b]
            {
                let slack = self.slack(edge);
                debug_assert_eq!(slack.half() + slack.half(), slack, "the slack is even");
                if slack.half() < delta {
                    delta = slack.half();
                    change = Change::Tight(edge.0);
                }
            }
        }
        // a T-blossom's dual reaches zero: it is expanded
        for b in n..2 * n {
            if self.base[b].is_some()
                && self.parent[b].is_none()
                && self.label[b] == T
                && self.dual[b] < delta
            {
                delta = self.dual[b];
                change = Change::Expand(b);
            }
        }
        for v in 0..n {
            match self.label[self.in_blossom[v]] {
                S => self.dual[v] = self.dual[v] - delta,
                T => self.dual[v] = self.dual[v] + delta,
                _ => {}
            }
        }
        for b in n..2 * n {
            if self.base[b].is_some() && self.parent[b].is_none() {
                match self.label[b] {
                    S => self.dual[b] = self.dual[b] + delta,
                    T => self.dual[b] = self.dual[b] - delta,
                    _ => {}
                }
            }
        }
        change
    }
}

/// What a change of the dual variables brought about.
enum Change {
    /// A vertex's dual reached zero.
    Optimal,
    /// An edge from this S-vertex became tight: it is to be scanned again.
    Tight(usize),
    /// The dual of the T-blossom reached zero.
    Expand(usize),
}

#[cfg(test)]
mod tests;

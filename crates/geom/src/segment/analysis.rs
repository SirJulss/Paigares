//! From strokes to units by geometry alone: a port of 0.3 `static/js/analysis.js` (`analyzeBand`
//! and everything it calls). The rules and numbers are 0.3's; thresholds are in units of S, the
//! writing size. A unit here is only its member strokes and what the blocks need: tables, graphs
//! and sketches stay whole (they export as ink until v0.7), text keeps its lines.
//!
//! The joining rules for lines come from Mathboard (see [`super::board`]).
//!
//! Strokes are numbered by their position in the band, `fi`; `Feat::id` is the position of the
//! stroke in the page sorted by id, which decides every "sort by id" and every tie.

use std::collections::BTreeSet;

use super::board::{self, Group};
use super::geo::{
    B, DEG, Pt, angle_at, bbox, cen, dist, dist_pt_path, dist_pt_seg, grow, h, hits, hypot, in_box,
    median, merge_intervals, ov_x, ov_y, path_len, rdp, resample, union, union_all, w,
};

/// The features of one stroke.
pub struct Feat {
    /// Position in the page's strokes sorted by id.
    pub id: usize,
    pub pts: Vec<Pt>,
    pub bx: B,
    pub w: f64,
    pub h: f64,
    pub len: f64,
    pub chord: f64,
    pub dev: f64,
    pub size: f64,
    pub diag: f64,
    pub ang: f64,
    pub closed: Option<Shape>,
}

impl Feat {
    pub fn new(id: usize, pts: Vec<Pt>) -> Feat {
        let bx = bbox(&pts);
        let (bw, bh) = (w(bx), h(bx));
        let len = path_len(&pts);
        let a = pts[0];
        let z = pts[pts.len() - 1];
        let chord = dist(a, z);
        let mut dev: f64 = 0.0;
        if pts.len() > 2 {
            for &p in &pts {
                dev = dev.max(dist_pt_seg(p, a, z));
            }
        }
        Feat {
            id,
            bx,
            w: bw,
            h: bh,
            len,
            chord,
            dev,
            size: bw.max(bh),
            diag: hypot(bw, bh),
            ang: libm::atan2(z[1] - a[1], z[0] - a[0]) * DEG,
            closed: None,
            pts,
        }
    }

    fn first(&self) -> Pt {
        self.pts[0]
    }

    fn last(&self) -> Pt {
        self.pts[self.pts.len() - 1]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ShapeKind {
    Circle,
    Ellipse,
    Rect,
    Diamond,
}

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub kind: ShapeKind,
    pub cx: f64,
    pub cy: f64,
    pub rx: f64,
    pub ry: f64,
}

/// A closed stroke fitted to an ellipse, rectangle or diamond; `None` when it is none of them.
pub fn fit_shape(f: &Feat) -> Option<Shape> {
    let r = resample(&f.pts, 64);
    let b = f.bx;
    let [cx, cy] = cen(b);
    let rx = (w(b) / 2.0).max(1.0);
    let ry = (h(b) / 2.0).max(1.0);
    let (mut e_err, mut r_err, mut d_err) = (0.0, 0.0, 0.0);
    let mut side = [0usize; 4];
    for &[x, y] in &r {
        let nx = (x - cx) / rx;
        let ny = (y - cy) / ry;
        e_err += (hypot(nx, ny) - 1.0).abs();
        d_err += (nx.abs() + ny.abs() - 1.0).abs();
        let ds = [
            (x - b[0]).abs(),
            (b[2] - x).abs(),
            (y - b[1]).abs(),
            (b[3] - y).abs(),
        ];
        let m = ds.iter().copied().fold(f64::INFINITY, f64::min);
        r_err += m / f.size;
        let k = ds.iter().position(|&d| d == m).unwrap_or(0);
        side[k] += 1;
    }
    let n = r.len() as f64;
    e_err /= n;
    r_err /= n;
    d_err /= n;
    let mut cands: Vec<(ShapeKind, f64)> = Vec::new();
    if e_err <= 0.13 {
        cands.push((ShapeKind::Ellipse, e_err / 0.13));
    }
    if r_err <= 0.05 && side.iter().all(|&n| n >= 4) {
        cands.push((ShapeKind::Rect, r_err / 0.05));
    }
    if d_err <= 0.11 {
        cands.push((ShapeKind::Diamond, d_err / 0.11));
    }
    cands.sort_by(|p, q| p.1.total_cmp(&q.1));
    let kind = cands.first()?.0;
    let round = kind == ShapeKind::Ellipse && rx / ry > 0.72 && rx / ry < 1.38;
    Some(Shape {
        kind: if round { ShapeKind::Circle } else { kind },
        cx,
        cy,
        rx,
        ry,
    })
}

fn is_closed(f: &Feat, s: f64) -> bool {
    f.pts.len() >= 8
        && f.size >= 1.4 * s
        && f.chord <= (0.3 * f.size).max(0.35 * s)
        && f.len >= 2.2 * f.size
}

pub fn is_straight(f: &Feat, s: f64) -> bool {
    f.dev <= (0.07 * f.chord).max(0.12 * s) && f.len <= 1.12 * f.chord
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    H,
    V,
}

pub fn rule_dir(f: &Feat, s: f64) -> Option<Dir> {
    if f.chord < 2.2 * s || !is_straight(f, s) {
        return None;
    }
    let a = f.ang.abs();
    if a <= 12.0 || a >= 168.0 {
        Some(Dir::H)
    } else if (a - 90.0).abs() <= 12.0 {
        Some(Dir::V)
    } else {
        None
    }
}

/// A path without its arrow hooks, and whether there was one at the end and at the start. The
/// hooks give an edge its direction, which the diagram types of v0.7 read; membership does not.
#[allow(dead_code)]
pub struct Trimmed {
    pub pts: Vec<Pt>,
    pub end_hook: bool,
    pub start_hook: bool,
}

/// A one-stroke arrow ends in a hook: the path reaches the tip, then turns back sharply for a
/// short way. Returns the path without the hooks.
pub fn trim_hooks(pts: &[Pt], s: f64) -> Trimmed {
    let eps = (0.12 * s).max(1.5);
    let mut simp = rdp(pts, eps);
    let cut = |seq: &mut Vec<usize>| {
        let mut hook = false;
        while seq.len() >= 3 {
            let n = seq.len();
            let (a, b, c) = (pts[seq[n - 3]], pts[seq[n - 2]], pts[seq[n - 1]]);
            let seg = dist(b, c);
            let turn = 180.0 - angle_at(a, b, c);
            if seg <= 1.4 * s && turn >= 110.0 && dist(a, b) > seg * 0.8 {
                seq.pop();
                hook = true;
            } else {
                break;
            }
        }
        hook
    };
    let end_hook = cut(&mut simp);
    simp.reverse();
    let start_hook = cut(&mut simp);
    simp.reverse();
    let (i0, i1) = (simp[0], simp[simp.len() - 1]);
    let core = if i1 > i0 {
        pts[i0..=i1].to_vec()
    } else {
        simp.iter().map(|&i| pts[i]).collect()
    };
    Trimmed {
        pts: core,
        end_hook,
        start_hook,
    }
}

/// A separate arrowhead: a small stroke shaped like a V. Returns its tip.
pub fn arrowhead_tip(f: &Feat, s: f64) -> Option<Pt> {
    if f.size > 1.5 * s || f.len > 3.2 * s || f.len < 0.4 * s {
        return None;
    }
    let simp = rdp(&f.pts, (0.18 * f.size).max(1.0));
    if simp.len() != 3 {
        return None;
    }
    let (p0, p1, p2) = (f.pts[simp[0]], f.pts[simp[1]], f.pts[simp[2]]);
    let ang = angle_at(p0, p1, p2);
    if !(15.0..=115.0).contains(&ang) {
        return None;
    }
    let l1 = dist(p0, p1);
    let l2 = dist(p1, p2);
    if l1.min(l2) < 0.35 * l1.max(l2) {
        return None;
    }
    Some(p1)
}

/// A straight stroke along one axis.
struct Rule {
    fi: usize,
    dir: Dir,
    /// y of a horizontal rule, x of a vertical one.
    at: f64,
    /// Its extent along its direction.
    lo: f64,
    hi: f64,
}

struct Ctx<'a> {
    s: f64,
    f: &'a [Feat],
}

impl Ctx<'_> {
    fn b(&self, fi: usize) -> B {
        self.f[fi].bx
    }

    fn tip(&self, fi: usize) -> Option<Pt> {
        arrowhead_tip(&self.f[fi], self.s)
    }
}

/// Tables: ruled lines that cross or stack, with the writing between them. Only the members.
fn find_tables(c: &Ctx<'_>, rules: &[Rule], glyphs: &[usize], others: &[usize]) -> Vec<Vec<usize>> {
    let s = c.s;
    let n = rules.len();
    let mut parent: Vec<usize> = (0..n).collect();
    fn find(p: &mut [usize], i: usize) -> usize {
        let mut r = i;
        while p[r] != r {
            r = p[r];
        }
        let mut i = i;
        while p[i] != r {
            let next = p[i];
            p[i] = r;
            i = next;
        }
        r
    }
    let tol = 0.8 * s;
    let crossing = |hr: &Rule, v: &Rule| {
        v.at >= hr.lo - tol && v.at <= hr.hi + tol && hr.at >= v.lo - tol && hr.at <= v.hi + tol
    };
    for i in 0..n {
        for j in i + 1..n {
            let (a, b) = (&rules[i], &rules[j]);
            let join = if a.dir != b.dir {
                let (hr, v) = if a.dir == Dir::H { (a, b) } else { (b, a) };
                crossing(hr, v)
            } else {
                let o = a.hi.min(b.hi) - a.lo.max(b.lo);
                let reach = if a.dir == Dir::H { 5.0 } else { 12.0 };
                o >= 0.6 * (a.hi - a.lo).min(b.hi - b.lo) && (a.at - b.at).abs() <= reach * s
            };
            if join {
                let (ri, rj) = (find(&mut parent, i), find(&mut parent, j));
                parent[ri] = rj;
            }
        }
    }
    // Components in the order their first rule appears.
    let mut comps: Vec<(usize, Vec<usize>)> = Vec::new();
    for i in 0..n {
        let k = find(&mut parent, i);
        match comps.iter_mut().find(|(r, _)| *r == k) {
            Some((_, v)) => v.push(i),
            None => comps.push((k, vec![i])),
        }
    }
    let mut out = Vec::new();
    for (_, rs) in comps {
        let hs: Vec<&Rule> = rs
            .iter()
            .map(|&i| &rules[i])
            .filter(|r| r.dir == Dir::H)
            .collect();
        let vs: Vec<&Rule> = rs
            .iter()
            .map(|&i| &rules[i])
            .filter(|r| r.dir == Dir::V)
            .collect();
        let crossed = hs.iter().any(|hr| vs.iter().any(|v| crossing(hr, v)));
        if !((!hs.is_empty() && !vs.is_empty() && crossed) || hs.len() >= 3) {
            continue;
        }
        let region = union_all(rs.iter().map(|&i| c.b(rules[i].fi)));
        // Axes, not a table: an arrowhead at a line's end, or a curve drawn inside.
        let ends: Vec<Pt> = rs
            .iter()
            .flat_map(|&i| [c.f[rules[i].fi].first(), c.f[rules[i].fi].last()])
            .collect();
        let axis = others.iter().any(|&o| {
            c.tip(o)
                .is_some_and(|tip| ends.iter().any(|&e| dist(e, tip) <= 0.9 * s))
        });
        let curve = others.iter().any(|&o| {
            let f = &c.f[o];
            f.size >= 2.5 * s && hits(region, f.bx) && !is_straight(f, s)
        });
        if axis || curve {
            continue;
        }
        let zone = grow(region, s);
        let content: Vec<usize> = glyphs
            .iter()
            .copied()
            .filter(|&g| in_box(cen(c.b(g)), zone))
            .collect();
        if content.len() < 2 {
            continue;
        }
        let mut ids = content;
        ids.extend(hs.iter().map(|r| r.fi));
        ids.extend(vs.iter().map(|r| r.fi));
        out.push(ids);
    }
    out
}

struct Node {
    shape: ShapeKind,
    cx: f64,
    cy: f64,
    rx: f64,
    ry: f64,
    ids: Vec<usize>,
    accepting: bool,
}

/// 0 on the outline, negative inside, positive outside, in page units.
fn node_dist(p: Pt, n: &Node) -> f64 {
    match n.shape {
        ShapeKind::Diamond => {
            ((p[0] - n.cx).abs() / n.rx + (p[1] - n.cy).abs() / n.ry - 1.0) * n.rx.min(n.ry)
        }
        ShapeKind::Rect => {
            let dx = (p[0] - n.cx).abs() - n.rx;
            let dy = (p[1] - n.cy).abs() - n.ry;
            if dx > 0.0 || dy > 0.0 {
                hypot(dx.max(0.0), dy.max(0.0))
            } else {
                dx.max(dy)
            }
        }
        ShapeKind::Circle | ShapeKind::Ellipse => {
            (hypot((p[0] - n.cx) / n.rx, (p[1] - n.cy) / n.ry) - 1.0) * n.rx.min(n.ry)
        }
    }
}

fn nearest_node(p: Pt, nodes: &[Node], reach: f64) -> Option<usize> {
    let mut best = None;
    let mut bd = f64::INFINITY;
    for (i, n) in nodes.iter().enumerate() {
        let d = node_dist(p, n);
        if d <= reach && d < bd {
            bd = d;
            best = Some(i);
        }
    }
    best
}

struct Edge {
    fi: usize,
    pts: Vec<Pt>,
    from: Option<usize>,
    to: Option<usize>,
    heads: Vec<usize>,
    labelled: bool,
}

struct Graph {
    nodes: Vec<Node>,
    edges: Vec<Edge>,
}

/// Graphs: closed shapes joined by edges. Returns the graphs and the strokes they use.
fn find_graphs(c: &Ctx<'_>, shapes: &[usize], pool: &[usize]) -> (Vec<Graph>, BTreeSet<usize>) {
    let s = c.s;
    let mut nodes: Vec<Node> = shapes
        .iter()
        .filter_map(|&fi| {
            let fit = c.f[fi].closed?;
            Some(Node {
                shape: if fit.kind == ShapeKind::Ellipse {
                    ShapeKind::Circle
                } else {
                    fit.kind
                },
                cx: fit.cx,
                cy: fit.cy,
                rx: fit.rx,
                ry: fit.ry,
                ids: vec![fi],
                accepting: false,
            })
        })
        .collect();
    nodes.sort_by(|a, b| (b.rx * b.ry).total_cmp(&(a.rx * a.ry)));
    // Two concentric circles are one accepting state.
    let mut merged: Vec<Node> = Vec::new();
    for n in nodes {
        let outer = merged.iter_mut().find(|m| {
            m.shape == ShapeKind::Circle
                && n.shape == ShapeKind::Circle
                && dist([m.cx, m.cy], [n.cx, n.cy]) <= 0.35 * m.rx
                && n.rx / m.rx >= 0.55
                && n.rx / m.rx <= 0.95
                && !m.accepting
        });
        match outer {
            Some(m) => {
                m.accepting = true;
                m.ids.push(n.ids[0]);
            }
            None => merged.push(n),
        }
    }
    let nodes = merged;
    let mut used = BTreeSet::new();
    if nodes.is_empty() {
        return (Vec::new(), used);
    }
    let reach = 0.9 * s;
    let mut edges: Vec<Edge> = Vec::new();
    for &fi in pool {
        let f = &c.f[fi];
        if f.len < 0.8 * s {
            continue;
        }
        let t = trim_hooks(&f.pts, s);
        let a = t.pts[0];
        let z = t.pts[t.pts.len() - 1];
        let na = nearest_node(a, &nodes, reach);
        let nz = nearest_node(z, &nodes, reach);
        let outside = t
            .pts
            .iter()
            .filter(|&&p| nodes.iter().all(|n| node_dist(p, n) > 0.15 * s))
            .count() as f64
            / t.pts.len() as f64;
        let edge = |from, to| Edge {
            fi,
            pts: t.pts.clone(),
            from,
            to,
            heads: Vec::new(),
            labelled: false,
        };
        match (na, nz) {
            (Some(x), Some(y)) if x != y && outside >= 0.5 => {
                edges.push(edge(Some(x), Some(y)));
                used.insert(fi);
            }
            (Some(x), Some(y)) if x == y => {
                let n = &nodes[x];
                let far = t
                    .pts
                    .iter()
                    .map(|&p| node_dist(p, n))
                    .fold(f64::NEG_INFINITY, f64::max);
                if far >= 0.6 * s + 0.15 * n.rx.max(n.ry)
                    && f.len >= 1.6 * n.rx.min(n.ry)
                    && f.size >= (1.2 * s).max(0.9 * n.rx.min(n.ry))
                    && outside >= 0.6
                {
                    edges.push(edge(Some(x), Some(x)));
                    used.insert(fi);
                }
            }
            (Some(_), None) | (None, Some(_))
                if f.len >= 1.2 * s && outside >= 0.7 && f.dev <= 0.25 * f.chord =>
            {
                // A free end far from every node: an arrow from nowhere or to nowhere.
                let free = if na.is_some() { z } else { a };
                if nodes.iter().all(|m| node_dist(free, m) > 1.5 * s) {
                    edges.push(edge(na, nz));
                    used.insert(fi);
                }
            }
            _ => {}
        }
    }
    // Separate arrowheads at edge ends.
    for &fi in pool {
        if used.contains(&fi) {
            continue;
        }
        let Some(tip) = c.tip(fi) else {
            continue;
        };
        let mut best = None;
        let mut bd = 0.9 * s;
        for (i, e) in edges.iter().enumerate() {
            for p in [e.pts[e.pts.len() - 1], e.pts[0]] {
                let d = dist(p, tip);
                if d < bd {
                    bd = d;
                    best = Some(i);
                }
            }
        }
        if let Some(i) = best {
            edges[i].heads.push(fi);
            used.insert(fi);
        }
    }
    // Components over edges.
    let mut parent: Vec<usize> = (0..nodes.len()).collect();
    fn root(p: &[usize], mut i: usize) -> usize {
        while p[i] != i {
            i = p[i];
        }
        i
    }
    for e in &edges {
        if let (Some(a), Some(b)) = (e.from, e.to) {
            let (ra, rb) = (root(&parent, a), root(&parent, b));
            parent[ra] = rb;
        }
    }
    let mut comps: Vec<(usize, Vec<usize>, Vec<usize>)> = Vec::new();
    for i in 0..nodes.len() {
        let k = root(&parent, i);
        match comps.iter_mut().find(|(r, _, _)| *r == k) {
            Some((_, ns, _)) => ns.push(i),
            None => comps.push((k, vec![i], Vec::new())),
        }
    }
    for (ei, e) in edges.iter().enumerate() {
        let Some(n) = e.from.or(e.to) else {
            continue;
        };
        let k = root(&parent, n);
        if let Some((_, _, es)) = comps.iter_mut().find(|(r, _, _)| *r == k) {
            es.push(ei);
        }
    }
    let mut nodes: Vec<Option<Node>> = nodes.into_iter().map(Some).collect();
    let mut edges: Vec<Option<Edge>> = edges.into_iter().map(Some).collect();
    let mut graphs = Vec::new();
    for (_, ns, es) in comps {
        // A lone shape is a frame or part of a sketch.
        if es.is_empty() {
            continue;
        }
        let ns: Vec<Node> = ns.iter().filter_map(|&i| nodes[i].take()).collect();
        for n in &ns {
            used.extend(n.ids.iter().copied());
        }
        let es: Vec<Edge> = es.iter().filter_map(|&i| edges[i].take()).collect();
        graphs.push(Graph {
            nodes: ns,
            edges: es,
        });
    }
    (graphs, used)
}

/// A unit of a band.
pub enum Unit {
    /// A table, graph or drawing: exported as ink for now.
    Drawing(Vec<usize>),
    /// A lone horizontal line across the page.
    Rule(usize),
    /// Lines of writing.
    Text(Vec<TextLine>),
    /// A rectangle drawn around writing.
    Frame(usize),
}

/// A line of writing as a text unit holds it.
pub struct TextLine {
    /// Its strokes, sorted by id, the bullet included.
    pub ids: Vec<usize>,
    /// The underlines that belong to it.
    pub underlines: Vec<usize>,
    /// Its bullet (a dot or a short dash before a gap).
    pub bullet: Option<usize>,
    /// Underlined or written clearly larger than the lines around it.
    pub heading: bool,
    /// Whether a new paragraph starts with it.
    pub starts_paragraph: bool,
    /// The box of the whole line.
    pub bx: B,
}

struct Line {
    ids: Vec<usize>,
    bx: B,
}

/// Groups glyphs into lines with Mathboard's joining rules, plus a baseline guard: a stroke whose
/// middle lies more than 0.6 S under a line's baseline, with its top not above it, is on the next
/// line, even when a descender of the line above reaches down to it.
fn group_lines(c: &Ctx<'_>, glyphs: &[usize]) -> Vec<Line> {
    let s = c.s;
    struct G {
        group: Group,
        ids: Vec<usize>,
        bottoms: Vec<f64>,
    }
    let add_to = |g: &mut G, fi: usize| {
        let b = c.b(fi);
        g.ids.push(fi);
        g.group.bx = union(g.group.bx, b);
        if h(b) <= 1.3 * s && h(b) >= 0.25 * s {
            g.bottoms.push(b[3]);
        }
        if board::is_bar(b, s) {
            g.group.bars.push(b);
        }
    };
    let mut order: Vec<usize> = glyphs.to_vec();
    order.sort_by_key(|&fi| c.f[fi].id);
    let mut groups: Vec<G> = Vec::new();
    for fi in order {
        let b = c.b(fi);
        let cy = cen(b)[1];
        let plain: Vec<Group> = groups
            .iter()
            .map(|g| Group {
                bx: g.group.bx,
                bars: g.group.bars.clone(),
            })
            .collect();
        let targets: Vec<usize> = board::join_targets(&plain, b, s)
            .into_iter()
            .filter(|&t| {
                let g = &groups[t];
                if g.group
                    .bars
                    .iter()
                    .any(|&bar| board::stroke_in_zone(board::bar_zone(bar, s), b))
                {
                    return true;
                }
                if g.bottoms.is_empty() {
                    return true;
                }
                let base = median(&g.bottoms);
                !(cy > base + 0.6 * s && b[1] > base - 0.1 * s)
            })
            .collect();
        let Some((&first, rest)) = targets.split_first() else {
            let mut g = G {
                group: Group {
                    bx: b,
                    bars: Vec::new(),
                },
                ids: Vec::new(),
                bottoms: Vec::new(),
            };
            add_to(&mut g, fi);
            groups.push(g);
            continue;
        };
        for &t in rest.iter().rev() {
            let o = groups.remove(t);
            let g = &mut groups[first];
            g.ids.extend(o.ids);
            g.group.bars.extend(o.group.bars);
            g.bottoms.extend(o.bottoms);
            g.group.bx = union(g.group.bx, o.group.bx);
        }
        add_to(&mut groups[first], fi);
    }
    // Groups on one baseline and close together are one line.
    let base = |g: &G| {
        if g.bottoms.is_empty() {
            g.group.bx[3]
        } else {
            median(&g.bottoms)
        }
    };
    'again: loop {
        for i in 0..groups.len() {
            for j in i + 1..groups.len() {
                let (a, b) = (&groups[i], &groups[j]);
                let (ab, bb) = (a.group.bx, b.group.bx);
                let gap = -ov_x(ab, bb);
                let same_base = (base(a) - base(b)).abs() <= 0.45 * s;
                let small_inside = (h(bb) <= 0.6 * s || h(ab) <= 0.6 * s)
                    && ov_y(ab, bb) > 0.0
                    && (cen(ab)[1] - cen(bb)[1]).abs() <= 0.5 * s;
                if (same_base || small_inside) && ov_y(ab, bb) > 0.0 && gap <= 3.0 * s {
                    let o = groups.remove(j);
                    let g = &mut groups[i];
                    g.ids.extend(o.ids);
                    g.bottoms.extend(o.bottoms);
                    g.group.bars.extend(o.group.bars);
                    g.group.bx = union(g.group.bx, o.group.bx);
                    continue 'again;
                }
            }
        }
        break;
    }
    groups
        .into_iter()
        .map(|mut g| {
            g.ids.sort_by_key(|&fi| c.f[fi].id);
            Line {
                ids: g.ids,
                bx: g.group.bx,
            }
        })
        .collect()
}

/// The writing size of strokes, as `analysis.js` takes it: Mathboard's median glyph height, then
/// again without strokes three times that big (table lines, circles and arrows would pull it up).
/// `fallback` when there are fewer than three glyphs.
pub fn writing_size_of(boxes: &[B], fallback: f64) -> f64 {
    let s0 = board::writing_size(boxes, fallback, 4.0);
    let small: Vec<B> = boxes
        .iter()
        .copied()
        .filter(|&b| w(b).max(h(b)) <= 3.0 * s0)
        .collect();
    board::writing_size(&small, s0, 4.0)
}

/// What one band holds.
pub struct BandResult {
    pub units: Vec<Unit>,
    /// Strokes that serve as fraction bars in the writing.
    pub bars: BTreeSet<usize>,
}

/// Sorts every stroke of a band into one unit (`analyzeBand`).
pub fn analyze_band(feats: &mut [Feat], s: f64) -> BandResult {
    for f in feats.iter_mut() {
        f.closed = if is_closed(f, s) { fit_shape(f) } else { None };
    }
    let c = Ctx { s, f: feats };
    let mut rules: Vec<Rule> = Vec::new();
    let mut shapes: Vec<usize> = Vec::new();
    let mut long: Vec<usize> = Vec::new();
    let mut glyphs: Vec<usize> = Vec::new();
    for (fi, f) in c.f.iter().enumerate() {
        if let Some(dir) = rule_dir(f, s) {
            let (a, z) = (f.first(), f.last());
            rules.push(match dir {
                Dir::H => Rule {
                    fi,
                    dir,
                    at: (a[1] + z[1]) / 2.0,
                    lo: a[0].min(z[0]),
                    hi: a[0].max(z[0]),
                },
                Dir::V => Rule {
                    fi,
                    dir,
                    at: (a[0] + z[0]) / 2.0,
                    lo: a[1].min(z[1]),
                    hi: a[1].max(z[1]),
                },
            });
        } else if f.closed.is_some() {
            shapes.push(fi);
        } else if f.size >= 2.5 * s && f.len <= 2.3 * f.diag {
            long.push(fi);
        } else {
            glyphs.push(fi);
        }
    }
    let mut units: Vec<Unit> = Vec::new();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    let mut bars: BTreeSet<usize> = BTreeSet::new();

    // 1. Tables.
    let others: Vec<usize> = long.iter().chain(&glyphs).copied().collect();
    for t in find_tables(&c, &rules, &glyphs, &others) {
        if t.iter().any(|id| taken.contains(id)) {
            continue;
        }
        taken.extend(t.iter().copied());
        units.push(Unit::Drawing(t));
    }
    let free = |taken: &BTreeSet<usize>, v: &[usize]| -> Vec<usize> {
        v.iter().copied().filter(|i| !taken.contains(i)).collect()
    };

    // 2. Graphs: shapes joined by edges.
    let rule_ids: Vec<usize> = rules.iter().map(|r| r.fi).collect();
    let pool_src: Vec<usize> = rule_ids
        .iter()
        .chain(&long)
        .chain(&glyphs)
        .copied()
        .collect();
    let pool = free(&taken, &pool_src);
    let (mut graphs, used) = find_graphs(&c, &free(&taken, &shapes), &pool);
    taken.extend(used);
    struct GraphUnit {
        ids: Vec<usize>,
        bx: B,
    }
    let mut graph_units: Vec<GraphUnit> = graphs
        .iter()
        .map(|g| {
            let mut ids: Vec<usize> = g.nodes.iter().flat_map(|n| n.ids.iter().copied()).collect();
            for e in &g.edges {
                ids.push(e.fi);
                ids.extend(e.heads.iter().copied());
            }
            let bx = union_all(
                g.nodes
                    .iter()
                    .map(|n| [n.cx - n.rx, n.cy - n.ry, n.cx + n.rx, n.cy + n.ry])
                    .chain(g.edges.iter().map(|e| bbox(&e.pts))),
            );
            GraphUnit { ids, bx }
        })
        .collect();
    // Node labels: the writing inside a node.
    for (gu, g) in graph_units.iter_mut().zip(&graphs) {
        for n in &g.nodes {
            let inside: Vec<usize> = free(&taken, &glyphs)
                .into_iter()
                .filter(|&fi| node_dist(cen(c.b(fi)), n) < -0.05 * n.rx.min(n.ry))
                .collect();
            taken.extend(inside.iter().copied());
            gu.ids.extend(inside);
        }
    }

    // 3. Frames: a closed shape without edges around writing: a box, or a ring around a result.
    //    0.3 took only rectangles around two glyphs or more; then circled writing became part of
    //    a sketch and was never read.
    let mut frames: Vec<usize> = Vec::new();
    for fi in free(&taken, &shapes) {
        let inside = free(&taken, &glyphs)
            .into_iter()
            .filter(|&g| in_box(cen(c.b(g)), c.b(fi)))
            .count();
        if inside >= 1 {
            frames.push(fi);
            taken.insert(fi);
        }
    }

    // 4. Lines that belong to the writing: fraction bars, underlines, determinant bars, big
    //    brackets, radicals and flat arrows inside a line of text. The rest seed the sketches.
    let mut glyph_pool: Vec<usize> = free(&taken, &glyphs);
    let mut underlines: Vec<usize> = Vec::new();
    let mut seeds: Vec<usize> = Vec::new();
    let host_src: Vec<usize> = rule_ids
        .iter()
        .chain(&long)
        .chain(&shapes)
        .copied()
        .collect();
    let hosts = free(&taken, &host_src);
    // Arrowheads drawn as their own stroke go with the line they end.
    let mut heads_of: Vec<(usize, Vec<usize>)> = Vec::new();
    for g in glyph_pool.clone() {
        let Some(tip) = c.tip(g) else {
            continue;
        };
        let host = hosts.iter().copied().find(|&hf| {
            let f = &c.f[hf];
            f.closed.is_none()
                && [f.first(), f.last()]
                    .iter()
                    .any(|&e| dist(e, tip) <= 0.9 * s)
        });
        let Some(host) = host else {
            continue;
        };
        match heads_of.iter_mut().find(|(k, _)| *k == host) {
            Some((_, v)) => v.push(g),
            None => heads_of.push((host, vec![g])),
        }
        glyph_pool.retain(|&x| x != g);
    }
    let heads = |f: usize| -> Vec<usize> {
        heads_of
            .iter()
            .find(|(k, _)| *k == f)
            .map(|(_, v)| v.clone())
            .unwrap_or_default()
    };
    // Short flat straight strokes among the writing may be underlines too.
    let flat_glyphs: Vec<usize> = glyph_pool
        .iter()
        .copied()
        .filter(|&fi| {
            let f = &c.f[fi];
            f.w >= 1.2 * s && f.h <= 0.3 * s && is_straight(f, s)
        })
        .collect();
    for f in hosts.iter().chain(&flat_glyphs).copied() {
        let b = c.b(f);
        let is_flat_glyph = flat_glyphs.contains(&f);
        let dir = if is_flat_glyph {
            Some(Dir::H)
        } else {
            rule_dir(&c.f[f], s)
        };
        let gb = |g: usize| c.b(g);
        let near =
            |pool: &[usize], pred: &dyn Fn(B) -> bool| pool.iter().any(|&g| g != f && pred(gb(g)));
        let side_l = |g: B| {
            g[2] <= b[0] + 0.3 * s
                && g[2] >= b[0] - 1.5 * s
                && ov_y(g, b) >= 0.3 * h(g).min(h(b).max(s))
        };
        let side_r = |g: B| {
            g[0] >= b[2] - 0.3 * s
                && g[0] <= b[2] + 1.5 * s
                && ov_y(g, b) >= 0.3 * h(g).min(h(b).max(s))
        };
        let mid_y = (b[1] + b[3]) / 2.0;
        let level = |g: B| g[1] - 0.2 * s <= mid_y && g[3] + 0.2 * s >= mid_y;
        let midline = near(&glyph_pool, &|g| {
            level(g) && g[2] <= b[0] + 0.3 * s && g[2] >= b[0] - 1.5 * s
        }) && near(&glyph_pool, &|g| {
            level(g) && g[0] >= b[2] - 0.3 * s && g[0] <= b[2] + 1.5 * s
        });
        let inside_n = glyph_pool
            .iter()
            .filter(|&&g| in_box(cen(gb(g)), b))
            .count();
        if dir == Some(Dir::H) {
            let band = |pred: &dyn Fn(B) -> bool| -> Vec<usize> {
                glyph_pool
                    .iter()
                    .copied()
                    .filter(|&g| {
                        let x = gb(g);
                        g != f && x[2] >= b[0] - 2.0 * s && x[0] <= b[2] + 2.0 * s && pred(x)
                    })
                    .collect()
            };
            let within = |g: usize| {
                let x = gb(g);
                x[0] >= b[0] - 0.5 * s && x[2] <= b[2] + 0.5 * s
            };
            // A fraction bar has writing just above and just below, none of it reaching past
            // the bar's ends.
            let up = band(&|x| x[3] <= b[1] + 0.3 * s && x[3] >= b[1] - 0.9 * s);
            let dn = band(&|x| x[1] >= b[3] - 0.3 * s && x[1] <= b[3] + 0.9 * s);
            if !up.is_empty()
                && !dn.is_empty()
                && up.iter().all(|&g| within(g))
                && dn.iter().all(|&g| within(g))
            {
                bars.insert(f);
                if !is_flat_glyph {
                    glyph_pool.push(f);
                    glyph_pool.extend(heads(f));
                }
                continue;
            }
            let line: Vec<usize> = glyph_pool
                .iter()
                .copied()
                .filter(|&g| {
                    let x = gb(g);
                    g != f && x[3] <= b[1] + 0.3 * s && x[3] >= b[1] - 1.2 * s && ov_x(x, b) > 0.0
                })
                .collect();
            if !line.is_empty() && !midline {
                let lb = union_all(line.iter().map(|&g| gb(g)));
                if ov_x(lb, b) >= 0.4 * w(lb).min(w(b)) && w(lb) >= 0.8 * s {
                    underlines.push(f);
                    taken.insert(f);
                    if is_flat_glyph {
                        glyph_pool.retain(|&x| x != f);
                    }
                    glyph_pool.extend(heads(f));
                    continue;
                }
            }
            if is_flat_glyph {
                continue;
            }
        } else if is_flat_glyph {
            continue;
        }
        if c.f[f].closed.is_some() {
            seeds.push(f);
            seeds.extend(heads(f));
            continue;
        }
        let vertical = h(b) >= 1.5 * w(b);
        let flat = h(b) <= s;
        // Brackets and determinant bars: writing beside them over most of their height.
        let flank = |pred: &dyn Fn(B) -> bool| {
            let side: Vec<[f64; 2]> = glyph_pool
                .iter()
                .filter(|&&g| g != f && pred(gb(g)))
                .map(|&g| {
                    let x = gb(g);
                    [x[1].max(b[1]), x[3].min(b[3])]
                })
                .collect();
            let cover: f64 = merge_intervals(&side, 0.0)
                .iter()
                .map(|iv| iv[1] - iv[0])
                .sum();
            cover >= 0.5 * h(b)
        };
        if (vertical && h(b) <= 5.0 * s && (flank(&side_l) || flank(&side_r)))
            || (flat && w(b) <= 7.0 * s && near(&glyph_pool, &side_l) && near(&glyph_pool, &side_r))
            || (inside_n >= 2 && h(b) <= 2.2 * s)
        {
            glyph_pool.push(f);
            glyph_pool.extend(heads(f));
            continue;
        }
        seeds.push(f);
        seeds.extend(heads(f));
    }

    // 5. Lines of writing.
    let pool5: Vec<usize> = glyph_pool
        .iter()
        .copied()
        .filter(|fi| !taken.contains(fi))
        .collect();
    let mut lines = group_lines(&c, &pool5);

    // 6. Edge labels: small lines near a graph's edges.
    for (gu, g) in graph_units.iter_mut().zip(graphs.iter_mut()) {
        let region = grow(gu.bx, 2.0 * s);
        lines.retain(|l| {
            if w(l.bx) > 4.5 * s || !in_box(cen(l.bx), region) {
                return true;
            }
            let p = cen(l.bx);
            let mut best = None;
            let mut bd = 2.4 * s;
            for (i, e) in g.edges.iter().enumerate() {
                let d = dist_pt_path(p, &e.pts);
                if d < bd {
                    bd = d;
                    best = Some(i);
                }
            }
            if let Some(i) = best
                && !g.edges[i].labelled
            {
                g.edges[i].labelled = true;
            }
            gu.ids.extend(l.ids.iter().copied());
            false
        });
    }
    for gu in graph_units {
        units.push(Unit::Drawing(gu.ids));
    }

    // 7. Sketches: the remaining drawing strokes, clustered, with nearby small writing as labels.
    struct Cluster {
        fs: Vec<usize>,
        bx: B,
    }
    let mut clusters: Vec<Cluster> = Vec::new();
    for &f in &seeds {
        let zone = grow(c.b(f), 1.5 * s);
        let hit: Vec<usize> = (0..clusters.len())
            .filter(|&i| hits(zone, clusters[i].bx))
            .collect();
        let Some((&c0, rest)) = hit.split_first() else {
            clusters.push(Cluster {
                fs: vec![f],
                bx: c.b(f),
            });
            continue;
        };
        clusters[c0].fs.push(f);
        for &i in rest.iter().rev() {
            let o = clusters.remove(i);
            clusters[c0].fs.extend(o.fs);
        }
        clusters[c0].bx = union_all(clusters[c0].fs.iter().map(|&x| c.b(x)));
    }
    for cl in clusters {
        // A lone horizontal line with nothing around it: a separator.
        if cl.fs.len() == 1 && rule_dir(&c.f[cl.fs[0]], s) == Some(Dir::H) && w(cl.bx) >= 6.0 * s {
            units.push(Unit::Rule(cl.fs[0]));
            continue;
        }
        let region = grow(cl.bx, 1.2 * s);
        let mut ids = cl.fs.clone();
        lines.retain(|l| {
            let p = cen(l.bx);
            let inside = in_box(p, cl.bx) || (w(l.bx) <= 5.0 * s && in_box(p, region));
            if inside {
                ids.extend(l.ids.iter().copied());
            }
            !inside
        });
        units.push(Unit::Drawing(ids));
    }

    // 8. Text: lines into paragraphs.
    let text = text_lines(&c, &lines, &underlines, &frames);
    for &fr in &frames {
        units.push(Unit::Frame(fr));
    }
    if !text.is_empty() {
        units.push(Unit::Text(text));
    }

    // Whatever no unit took (an underline with no line above it, say) is kept as a drawing.
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    for u in &units {
        match u {
            Unit::Drawing(ids) => seen.extend(ids.iter().copied()),
            Unit::Rule(f) | Unit::Frame(f) => {
                seen.insert(*f);
            }
            Unit::Text(ls) => {
                for l in ls {
                    seen.extend(l.ids.iter().copied());
                    seen.extend(l.underlines.iter().copied());
                }
            }
        }
    }
    let lost: Vec<usize> = (0..c.f.len()).filter(|i| !seen.contains(i)).collect();
    if !lost.is_empty() {
        units.push(Unit::Drawing(lost));
    }
    BandResult { units, bars }
}

/// Lines with their bullets, underlines, headings and paragraph starts (`textUnits`).
fn text_lines(
    c: &Ctx<'_>,
    lines: &[Line],
    underlines: &[usize],
    frames: &[usize],
) -> Vec<TextLine> {
    let s = c.s;
    struct L {
        line: TextLine,
        size: f64,
        frame: Option<usize>,
    }
    let mut ls: Vec<L> = lines
        .iter()
        .map(|l| {
            let boxes: Vec<B> = l.ids.iter().map(|&fi| c.b(fi)).collect();
            // A line of one or two glyphs (a word in joined-up writing) has the page's size.
            let size = writing_size_of(&boxes, s);
            let mut sorted = l.ids.clone();
            sorted.sort_by(|&a, &b| c.b(a)[0].total_cmp(&c.b(b)[0]));
            let mut bullet = None;
            if sorted.len() >= 2 {
                let b0 = c.b(sorted[0]);
                let next = c.b(sorted[1]);
                let dot = w(b0).max(h(b0)) <= 0.35 * s;
                let dash = w(b0) <= 1.2 * s && w(b0) >= 0.3 * s && h(b0) <= 0.3 * s;
                let mid_y = (l.bx[1] + l.bx[3]) / 2.0;
                let centred = (cen(b0)[1] - mid_y).abs() <= 0.45 * h(l.bx).max(s);
                let gap = next[0] - b0[2];
                if (dot || dash) && centred && gap >= 0.35 * s {
                    bullet = Some(sorted[0]);
                }
            }
            let ul: Vec<usize> = underlines
                .iter()
                .copied()
                .filter(|&u| {
                    let ub = c.b(u);
                    ub[1] >= l.bx[3] - 0.6 * s
                        && ub[1] <= l.bx[3] + 1.2 * s
                        && ov_x(ub, l.bx) >= 0.4 * w(l.bx)
                })
                .collect();
            let frame = frames
                .iter()
                .copied()
                .find(|&fr| in_box(cen(l.bx), c.b(fr)));
            L {
                line: TextLine {
                    ids: l.ids.clone(),
                    heading: !ul.is_empty(),
                    underlines: ul,
                    bullet,
                    starts_paragraph: false,
                    bx: l.bx,
                },
                size,
                frame,
            }
        })
        .collect();
    ls.sort_by(|a, b| a.line.bx[1].total_cmp(&b.line.bx[1]));
    // "Big" is relative to the other lines: a heading is written clearly larger than the text
    // around it.
    let sizes: Vec<f64> = ls.iter().map(|l| l.size).collect();
    let typical = median(&sizes);
    let n = ls.len();
    for l in &mut ls {
        // A line alone in its band (a heading with blank space under it) is compared with the
        // page.
        let big = if n > 1 {
            l.size >= 1.4 * typical && l.size >= 1.3 * s
        } else {
            l.size >= 1.4 * s
        };
        l.line.heading = l.line.heading || big;
    }
    // Paragraphs: a blank line's worth of space, a heading, or a change of frame starts one.
    let mut cur: Option<B> = None;
    for i in 0..n {
        let brk = match (i.checked_sub(1).map(|p| &ls[p]), cur) {
            (Some(prev), Some(cb)) => {
                let l = &ls[i];
                let gap = l.line.bx[1] - prev.line.bx[3];
                gap > 0.8 * s
                    || l.line.heading
                    || prev.line.heading
                    || l.frame != prev.frame
                    || ov_x(l.line.bx, cb) < -2.0 * s
            }
            _ => true,
        };
        let lb = ls[i].line.bx;
        ls[i].line.starts_paragraph = brk;
        cur = Some(match cur {
            Some(cb) if !brk => union(cb, lb),
            _ => lb,
        });
    }
    ls.into_iter().map(|l| l.line).collect()
}

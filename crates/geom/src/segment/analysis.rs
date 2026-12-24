//! From strokes to units by geometry alone: a port of 0.3 `static/js/analysis.js` (`analyzeBand`
//! and everything it calls). The rules and numbers are 0.3's; thresholds are in units of S, the
//! writing size. A unit here is only its member strokes and what the blocks need: tables, graphs
//! and sketches stay whole (they export as ink until v0.7), text keeps its lines.
//!
//! The joining rules for lines come from Mathboard (see [`super::board`]).
//!
//! Strokes are numbered by their position in the band, `fi`; `Feat::id` is the position of the
//! stroke in the page sorted by id, which decides every "sort by id" and every tie.

use std::collections::{BTreeMap, BTreeSet};

use super::Grid;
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

/// A line drawn across the writing by hand: a fraction bar, an underline, the line over a
/// complement. Unlike a rule ([`is_straight`]) it may sag a little and begin or end with the small
/// hook a pen leaves as it comes down or lifts. The branch of a tree slopes more, a curve sags
/// more.
fn is_level(f: &Feat, s: f64) -> bool {
    if !board::is_flat(f.bx) || f.len > 1.3 * f.chord + 0.2 * s {
        return false;
    }
    let line = trim_hooks(&f.pts, s).pts;
    let (a, z) = (line[0], line[line.len() - 1]);
    (z[1] - a[1]).abs() <= 0.1 * (z[0] - a[0]).abs() + 0.1 * s
        && line.iter().all(|&p| dist_pt_seg(p, a, z) <= 0.25 * s)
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
                // The lines of a table run over the same columns, or the same rows.
                o >= 0.7 * (a.hi - a.lo).max(b.hi - b.lo) && (a.at - b.at).abs() <= reach * s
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
        // Rules alone make a table when three of them, one well under the other, run over the
        // same columns. A result with a line or two under it, and the next result below, is
        // writing.
        let mut rows: Vec<&Rule> = hs
            .iter()
            .copied()
            .filter(|r| r.hi - r.lo >= 3.5 * s)
            .collect();
        rows.sort_by(|a, b| a.at.total_cmp(&b.at));
        rows.dedup_by(|b, a| b.at - a.at <= 0.7 * s);
        let columns = |a: &Rule, b: &Rule| {
            a.hi.min(b.hi) - a.lo.max(b.lo) >= 0.6 * (a.hi - a.lo).max(b.hi - b.lo)
        };
        let ruled = rows.len() >= 3 && rows.windows(2).all(|p| columns(p[0], p[1]));
        if !((!hs.is_empty() && !vs.is_empty() && crossed) || ruled) {
            continue;
        }
        let region = union_all(rs.iter().map(|&i| c.b(rules[i].fi)));
        // Axes, not a table: an arrowhead at a line's end, or a curve drawn inside.
        // The arms of an arrowhead run back along the line; the corner of a 7 beside it does not.
        let ends: Vec<(Pt, Pt)> = rs
            .iter()
            .map(|&i| (c.f[rules[i].fi].first(), c.f[rules[i].fi].last()))
            .flat_map(|(a, z)| [(a, z), (z, a)])
            .collect();
        let axis = others.iter().any(|&o| {
            c.tip(o).is_some_and(|tip| {
                let arms = [c.f[o].first(), c.f[o].last()];
                ends.iter().any(|&(e, other)| {
                    dist(e, tip) <= 0.9 * s
                        && arms.iter().all(|&arm| {
                            (arm[0] - tip[0]) * (other[0] - e[0])
                                + (arm[1] - tip[1]) * (other[1] - e[1])
                                > 0.0
                        })
                })
            })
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
    /// A heading by its size alone, not underlined.
    pub large_only: bool,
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
fn group_lines(
    c: &Ctx<'_>,
    glyphs: &[usize],
    bars: &BTreeSet<usize>,
    enclosed: &[Vec<usize>],
) -> Vec<Line> {
    let s = c.s;
    /// A group in the making. `base` and `size` follow from the members and are kept up to date,
    /// so the loops below do not work them out for every pair they look at.
    struct G {
        group: Group,
        ids: Vec<usize>,
        /// Where the members of letter height (0.25 S to 2.5 S) stand: the middle of each one's
        /// width and its bottom.
        feet: Vec<Pt>,
        /// The baseline: the median bottom of the members of letter height, or the box's bottom.
        base: f64,
        /// The group's own glyph height where that is smaller than S, else S.
        size: f64,
    }
    let refresh = |g: &mut G| {
        g.base = if g.feet.is_empty() {
            g.group.bx[3]
        } else {
            median(&g.feet.iter().map(|p| p[1]).collect::<Vec<_>>())
        };
        let hs: Vec<f64> = g
            .ids
            .iter()
            .map(|&fi| c.b(fi))
            .filter(|&k| !board::is_flat(k) && w(k).max(h(k)) >= 4.0)
            .map(h)
            .collect();
        g.size = if hs.is_empty() { s } else { median(&hs).min(s) };
    };
    let add_to = |g: &mut G, fi: usize| {
        let b = c.b(fi);
        g.ids.push(fi);
        g.group.bx = union(g.group.bx, b);
        if h(b) <= 2.5 * s && h(b) >= 0.25 * s {
            g.feet.push([cen(b)[0], b[3]]);
        }
        if board::is_bar(b, s) || bars.contains(&fi) {
            g.group.bars.push(b);
        }
    };
    let mut order: Vec<usize> = glyphs.to_vec();
    order.sort_by_key(|&fi| c.f[fi].id);
    let mut groups: Vec<G> = Vec::new();
    // The groups as the joining rules see them, in step with `groups`.
    let mut plain: Vec<Group> = Vec::new();
    // The baseline of a group near the span x0..x1: the median bottom of its members of letter
    // height within 4 S of the span, or of the three nearest; `None` when it has none. A long
    // line climbs or sinks by more than the distance to the next line, so its baseline is only
    // known near a place.
    let base_near = |g: &G, x0: f64, x1: f64| -> Option<f64> {
        if g.feet.is_empty() {
            return None;
        }
        let off = |p: &Pt| (x0 - p[0]).max(p[0] - x1).max(0.0);
        let mut near: Vec<f64> = g
            .feet
            .iter()
            .filter(|p| off(p) <= 4.0 * s)
            .map(|p| p[1])
            .collect();
        if near.len() < 3 {
            let mut by: Vec<&Pt> = g.feet.iter().collect();
            by.sort_by(|p, q| off(p).total_cmp(&off(q)));
            near = by.iter().take(3).map(|p| p[1]).collect();
        }
        Some(median(&near))
    };
    // How much of a stroke's height lies between `above` and `below` the baseline.
    let share = |b: B, base: f64, above: f64, below: f64| -> f64 {
        let part = (b[3].min(base + below * s) - b[1].max(base - above * s)).max(0.0);
        if h(b) > 0.0 {
            part / h(b)
        } else if b[1] >= base - above * s && b[1] <= base + below * s {
            1.0
        } else {
            0.0
        }
    };
    // Two strokes written one right after the other that touch are one sign: a brace, a sum sign
    // or a y in two strokes. `sign` is the box of the sign each stroke is part of.
    let touch = |a: usize, b: usize| {
        if c.f[b].id != c.f[a].id + 1 {
            return false;
        }
        let (p, q) = (c.b(a), c.b(b));
        // The two strokes of an equals sign.
        let stroke = |x: B| h(x) <= 0.3 * s && (0.3 * s..=1.3 * s).contains(&w(x));
        let equals = stroke(p)
            && stroke(q)
            && (cen(p)[1] - cen(q)[1]).abs() <= 0.5 * s
            && ov_x(p, q) >= 0.3 * w(p).max(w(q));
        let near = grow(p, TOUCH * s);
        equals
            || hits(near, q)
                && c.f[b]
                    .pts
                    .iter()
                    .any(|&x| in_box(x, near) && dist_pt_path(x, &c.f[a].pts) <= TOUCH * s)
    };
    let touches: Vec<bool> = (0..order.len())
        .map(|k| k > 0 && touch(order[k - 1], order[k]))
        .collect();
    let mut sign: BTreeMap<usize, B> = BTreeMap::new();
    let mut from = 0;
    for k in 1..=order.len() {
        if k == order.len() || !touches[k] {
            let chain = &order[from..k];
            let bx = union_all(chain.iter().map(|&x| c.b(x)));
            sign.extend(chain.iter().map(|&x| (x, bx)));
            from = k;
        }
    }
    for (k, &fi) in order.iter().enumerate() {
        let b = c.b(fi);
        // The groups in reach of the stroke, each with its baseline near the stroke; a group
        // that holds the stroke by a fraction bar has none to ask.
        let mut targets: Vec<(usize, Option<f64>)> =
            board::join_targets(&plain, b, s, bars.contains(&fi))
                .into_iter()
                .filter_map(|t| {
                    let g = &groups[t];
                    if g.group
                        .bars
                        .iter()
                        .any(|&bar| board::stroke_in_zone(board::bar_zone(bar, s), b))
                    {
                        return Some((t, None));
                    }
                    let Some(base) = base_near(g, b[0], b[2]) else {
                        return Some((t, None));
                    };
                    // A stroke belongs to a line when half of it lies where the line's writing
                    // does: from its raised parts 1.6 S over the baseline to its descenders.
                    // What hangs lower is of the next line, even when a descender reaches it. A
                    // mark (a dot, a short bar) under the baseline is a comma at most: lower
                    // down it is the dot or the top bar of a letter of the next line.
                    let mark = board::is_flat(b) || w(b).max(h(b)) <= 0.35 * s;
                    let below = if mark { 0.12 } else { 0.3 };
                    let part = share(b, base, 1.6, below);
                    // A letter with a long tail (a y, a p) starts among the letters.
                    let tailed = !mark && part >= 0.3 && b[1] <= base - 0.3 * s;
                    (part >= 0.5 || tailed).then_some((t, Some(base)))
                })
                .collect();
        // A stroke that touches the one written right before it is of the same sign.
        if touches[k]
            && let Some(own) = groups.iter().position(|g| g.ids.contains(&order[k - 1]))
            && !targets.iter().any(|&(t, _)| t == own)
        {
            targets = vec![(own, None)];
        }
        // Lines closer than their letters are tall: a stroke in reach of two of them goes to the
        // one whose letters it stands among, and does not make one group of both.
        let lines: Vec<(usize, f64)> = targets
            .iter()
            .filter_map(|&(t, base)| Some((t, base?)))
            .collect();
        let apart = lines
            .iter()
            .any(|&(_, p)| lines.iter().any(|&(_, q)| (p - q).abs() > 0.45 * s));
        if apart {
            // Among lines that hold it equally well a letter goes to the one it stands on. A
            // mark goes to the one under it (the dot of an i, an accent), unless it sits on the
            // upper one's baseline as a full stop does.
            let mark = board::is_flat(b) || w(b).max(h(b)) <= 0.35 * s;
            let fit = |base: f64| {
                let stands = if mark && b[3] > base + 0.08 * s {
                    f64::NEG_INFINITY
                } else if mark {
                    -(b[3] - base).max(0.0)
                } else {
                    -(b[3] - base).abs()
                };
                (share(b, base, 1.0, 0.3), stands)
            };
            let mut best = lines[0];
            for &l in &lines[1..] {
                let (p, q) = (fit(l.1), fit(best.1));
                if p.0 > q.0 || p.0 == q.0 && p.1 > q.1 {
                    best = l;
                }
            }
            targets.retain(|&(_, base)| base.is_none_or(|v| (v - best.1).abs() <= 0.45 * s));
        }
        let targets: Vec<usize> = targets.into_iter().map(|(t, _)| t).collect();
        let Some((&first, rest)) = targets.split_first() else {
            let mut g = G {
                group: Group {
                    bx: b,
                    bars: Vec::new(),
                },
                ids: Vec::new(),
                feet: Vec::new(),
                base: 0.0,
                size: s,
            };
            add_to(&mut g, fi);
            refresh(&mut g);
            plain.push(Group {
                bx: g.group.bx,
                bars: g.group.bars.clone(),
            });
            groups.push(g);
            continue;
        };
        for &t in rest.iter().rev() {
            let o = groups.remove(t);
            plain.remove(t);
            let g = &mut groups[first];
            g.ids.extend(o.ids);
            g.group.bars.extend(o.group.bars);
            g.feet.extend(o.feet);
            g.group.bx = union(g.group.bx, o.group.bx);
        }
        add_to(&mut groups[first], fi);
        refresh(&mut groups[first]);
        plain[first] = Group {
            bx: groups[first].group.bx,
            bars: groups[first].group.bars.clone(),
        };
    }
    drop(plain);
    let absorb = |groups: &mut Vec<G>, i: usize, j: usize| {
        let o = groups.remove(j);
        let g = &mut groups[if j < i { i - 1 } else { i }];
        g.ids.extend(o.ids);
        g.feet.extend(o.feet);
        g.group.bars.extend(o.group.bars);
        g.group.bx = union(g.group.bx, o.group.bx);
        refresh(g);
    };
    // What a pair of tall brackets encloses is one group: the columns of a matrix stand further
    // apart than letters do, and its rows are not lines.
    for members in enclosed {
        let mut first: Option<usize> = None;
        let mut i = 0;
        while i < groups.len() {
            if !groups[i].ids.iter().any(|fi| members.contains(fi)) {
                i += 1;
                continue;
            }
            match first {
                None => {
                    first = Some(i);
                    i += 1;
                }
                Some(f) => absorb(&mut groups, f, i),
            }
        }
    }
    // A small group right above or below a stroke of a line belongs to that line: the limit over
    // a sum, an accent, a dot that the joining rules left alone. The measure is the host's own
    // glyph height where that is smaller than S, so a word of a small hand is never taken for a
    // mark of the line above it. Returns the host of group `i` among all groups, or only `only`.
    let host_of = |groups: &[G], i: usize, only: Option<usize>, merged: bool| -> Option<usize> {
        let gb = groups[i].group.bx;
        // A limit under a sum sign may be a little wider than a mark of a line.
        if h(gb) > 0.8 * s || w(gb) > 2.5 * s {
            return None;
        }
        let reach = [gb[0] - 0.3 * s, gb[1], gb[2] + 0.3 * s, gb[3]];
        // No stroke of a group further away than this can be the host.
        let near = [reach[0], gb[1] - 0.5 * s, reach[2], gb[3] + 0.5 * s];
        let mut best: Option<(f64, usize)> = None;
        let range = match only {
            Some(j) => j..j + 1,
            None => 0..groups.len(),
        };
        for j in range {
            let o = &groups[j];
            if j == i || ov_x(o.group.bx, near) <= 0.0 || ov_y(o.group.bx, near) < 0.0 {
                continue;
            }
            let m = o.size;
            let fits = h(gb) <= 0.8 * m && w(gb) <= 2.0 * m;
            if !fits && !merged {
                continue;
            }
            // Two small groups are one glyph only when they touch or one is a dot.
            let small = h(o.group.bx) <= 0.8 * s && w(o.group.bx) <= 2.0 * s;
            let dot = w(gb).max(h(gb)) <= 0.35 * m;
            let limit = if !small || dot { 0.5 } else { 0.15 } * m;
            for &fi in &o.ids {
                let k = c.b(fi);
                // A dot sits over its letter: a descender of the line above that comes down
                // beside it is not its host.
                if ov_x(k, reach) <= 0.0 || dot && k[1] < gb[1] {
                    continue;
                }
                // A limit may be larger than a letter of the line: once the lines are merged,
                // what is still alone, centred under or over a stroke taller than the line's
                // letters (a sum or product sign, an integral) and small against it, is its
                // limit.
                let k = sign.get(&fi).copied().unwrap_or(k);
                let limit_of = h(k) >= 1.3 * m
                    && h(gb) <= 0.6 * h(k)
                    && w(gb) <= 3.0 * w(k)
                    && (cen(gb)[0] - cen(k)[0]).abs() <= 0.5 * w(k) + 0.25 * s;
                if !fits && !limit_of {
                    continue;
                }
                let d = (k[1] - gb[3]).max(gb[1] - k[3]).max(0.0);
                if d <= limit && best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, j));
                }
            }
        }
        best.map(|(_, j)| j)
    };
    // The part of a group near the span x0..x1: the box of its members within 3 S of it.
    let part_near = |g: &G, x0: f64, x1: f64| -> Option<B> {
        let near: Vec<B> = g
            .ids
            .iter()
            .map(|&fi| c.b(fi))
            .filter(|k| k[2] >= x0 - 3.0 * s && k[0] <= x1 + 3.0 * s)
            .collect();
        (!near.is_empty()).then(|| union_all(near))
    };
    // Groups on one baseline and close together are one line. Where they face each other, that
    // is: over its whole length a line may climb through the heights of its neighbours.
    let one_line = |a: &G, b: &G| -> bool {
        let gap = -ov_x(a.group.bx, b.group.bx);
        if ov_y(a.group.bx, b.group.bx) <= 0.0 || gap > 3.0 * s {
            return false;
        }
        let (ax, bx) = (a.group.bx, b.group.bx);
        let (Some(ab), Some(bb)) = (part_near(a, bx[0], bx[2]), part_near(b, ax[0], ax[2])) else {
            return false;
        };
        if ov_y(ab, bb) <= 0.0 {
            return false;
        }
        let base_a = base_near(a, bb[0], bb[2]).unwrap_or(ab[3]);
        let base_b = base_near(b, ab[0], ab[2]).unwrap_or(bb[3]);
        let same_base = (base_a - base_b).abs() <= 0.45 * s;
        let level = (cen(ab)[1] - cen(bb)[1]).abs() <= 0.5 * s;
        let small_inside = (h(bb) <= 0.6 * s || h(ab) <= 0.6 * s) && level;
        // Two groups close together of which one lies mostly within the height of the other are
        // on one line whatever their baselines: "A =" before a matrix, a sum sign with its limit
        // before its summand. A group that lies wholly over or under a part of the other must
        // cover it and be covered by it: a line under a group that already reaches down into it
        // (the long tail of a letter of the line above) stays a line of its own.
        // The word over the limits of a fraction's row ("lim" with "x → 0" under it) stands inside
        // the box the rest of the formula has there.
        let encloses = |p: B, q: B, g: &G| {
            !g.group.bars.is_empty()
                && q[0] >= p[0] - 0.1 * s
                && q[1] >= p[1] - 0.1 * s
                && q[2] <= p[2] + 0.1 * s
                && q[3] <= p[3] + 0.1 * s
        };
        let past = |p: B, q: B| p[0] < q[0] - 0.5 * s || p[2] > q[2] + 0.5 * s;
        let side_by_side = h(ab).min(h(bb)) > 0.6 * s
            && ov_y(ab, bb) >= 0.55 * h(ab).min(h(bb))
            && gap <= 1.5 * s
            && (past(ax, bx) && past(bx, ax) || ov_y(ab, bb) >= 0.6 * h(ab).max(h(bb)));
        same_base || small_inside || side_by_side || encloses(ab, bb, a) || encloses(bb, ab, b)
    };
    // Both loops below do what a fresh start after every merge would do, the first pair in
    // order each time, without looking again at pairs a merge cannot have changed: a page of
    // thousands of dots (a shading) took seconds that way.
    for merged in [false, true] {
        // Small groups to their hosts: before the groups of a line are merged (two dots far
        // apart are still two small groups then) and after.
        let mut i = 0;
        while i < groups.len() {
            let Some(j) = host_of(&groups, i, None, merged) else {
                i += 1;
                continue;
            };
            absorb(&mut groups, j, i);
            let mut host = if j > i { j - 1 } else { j };
            // Groups before `i` had no host; only the grown host can be one now, and the host
            // itself, if it is small, may have found one.
            loop {
                let earlier = (0..i).find_map(|k| {
                    let only = (k != host).then_some(host);
                    host_of(&groups, k, only, merged).map(|to| (k, to))
                });
                let Some((k, to)) = earlier else {
                    break;
                };
                absorb(&mut groups, to, k);
                host = if to > k { to - 1 } else { to };
                i = k;
            }
        }
        if merged {
            break;
        }
        let mut i = 0;
        while i < groups.len() {
            let mut j = i + 1;
            while j < groups.len() {
                if !one_line(&groups[i], &groups[j]) {
                    j += 1;
                    continue;
                }
                absorb(&mut groups, i, j);
                // The grown group may now be on the line of an earlier one.
                while let Some(a) = (0..i).find(|&a| one_line(&groups[a], &groups[i])) {
                    absorb(&mut groups, a, i);
                    i = a;
                }
                j = i + 1;
            }
            i += 1;
        }
    }
    // One or two strokes that are left alone beside a line's letters are part of that line: a full
    // stop some way behind the last word, a comma, the tail of a letter. They start above the
    // line's feet or just under them, and their middle is not lower than a comma's; what stands
    // lower is of the next line.
    let mut i = 0;
    while i < groups.len() {
        let gb = groups[i].group.bx;
        let line = (0..groups.len())
            .filter(|&j| j != i && groups[i].ids.len() <= 2 && groups[j].ids.len() >= 3)
            .filter_map(|j| {
                let g = &groups[j];
                let side = g
                    .ids
                    .iter()
                    .map(|&fi| -ov_x(c.b(fi), gb))
                    .fold(f64::INFINITY, f64::min);
                let base = base_near(g, gb[0], gb[2])?;
                let mid = cen(gb)[1];
                let beside = side <= 1.5 * s
                    && gb[1] >= base - 1.6 * s
                    && gb[1] <= base + 0.35 * s
                    && mid <= base + 0.5 * s;
                beside.then_some(((mid - (base - 0.4 * s)).abs(), j))
            })
            .min_by(|p, q| p.0.total_cmp(&q.0));
        match line {
            Some((_, j)) => absorb(&mut groups, j, i),
            None => i += 1,
        }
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

/// The writing size of a page stays within these bounds, in page units (2 mm to 38 mm).
const PAGE_SIZE_MIN: f64 = 10.0;
const PAGE_SIZE_MAX: f64 = 180.0;

/// The writing size S of a page from its strokes in writing order, the height of a capital or a
/// digit, and the height of its small letters ([`board::letter_heights`]), taken without strokes
/// three times the median glyph (table lines, circles and arrows). `None` when there are fewer
/// than three glyphs.
pub fn page_size_of(boxes: &[B]) -> Option<(f64, f64)> {
    let mid = board::median_glyph(boxes, 4.0)?;
    let writing: Vec<B> = boxes
        .iter()
        .copied()
        .filter(|&b| w(b).max(h(b)) <= 3.0 * mid)
        .collect();
    let (capital, small) = board::letter_heights(&writing, 4.0)?;
    let s = capital.clamp(PAGE_SIZE_MIN, PAGE_SIZE_MAX);
    Some((s, small * s / capital))
}

/// What one band holds.
pub struct BandResult {
    pub units: Vec<Unit>,
    /// Strokes that make their line a formula: fraction bars, the tall brackets of a matrix and
    /// lines drawn over writing (a negation, a complement).
    pub bars: BTreeSet<usize>,
    /// The fraction bars among them.
    pub fraction_bars: BTreeSet<usize>,
    /// The lines drawn over several glyphs among them.
    pub overlines: BTreeSet<usize>,
    /// The pairs of tall brackets with rows between them, by their opening one.
    pub grids: BTreeMap<usize, Grid>,
}

/// Strokes this close touch, in writing sizes.
const TOUCH: f64 = 0.12;

/// From this height on, in writing sizes, a stroke or a group is taller than a line of writing:
/// a bracket around rows, a matrix, a fraction.
const TALL: f64 = 1.8;
/// A bracket a little lower than that is one of a matrix when its partner is [`TALL`].
const TALL_ISH: f64 = 1.5;
/// The ends of a bracket that is clearly one lie this far from its middle, in writing sizes.
const CLEAR_BEND: f64 = 0.2;

/// How a tall stroke can serve as a delimiter.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Delim {
    /// `(`, `[`, `{`: its ends point to the right.
    Open,
    /// `)`, `]`, `}`.
    Close,
    /// `|`.
    Bar,
}

/// How far the ends of a tall delimiter lie right of its middle: taller than a line, much taller
/// than wide, drawn in one go.
fn bend(f: &Feat, s: f64) -> Option<f64> {
    if f.closed.is_some() || f.h < TALL_ISH * s || f.h < 2.5 * f.w || f.len > 1.8 * f.h {
        return None;
    }
    let (y0, y1) = (f.bx[1] + f.h / 3.0, f.bx[3] - f.h / 3.0);
    let mid: Vec<f64> = f
        .pts
        .iter()
        .filter(|p| p[1] >= y0 && p[1] <= y1)
        .map(|p| p[0])
        .collect();
    if mid.is_empty() {
        return None;
    }
    let mid_x = mid.iter().sum::<f64>() / mid.len() as f64;
    Some((f.first()[0] + f.last()[0]) / 2.0 - mid_x)
}

/// Whether a stroke is a tall delimiter, and which. Its ends lie right of its middle (opening),
/// left of it (closing) or on it.
fn delimiter(f: &Feat, s: f64) -> Option<Delim> {
    let bend = bend(f, s)?;
    Some(if bend >= 0.08 * s {
        Delim::Open
    } else if bend <= -0.08 * s {
        Delim::Close
    } else {
        Delim::Bar
    })
}

/// Pairs of tall delimiters with rows of writing between them: the brackets of a matrix or a
/// column vector, the bars of a determinant. An opening bracket takes the nearest closing one of its
/// height, a bar the nearest bar. Round and square brackets may be 8 S tall and 12 S apart (four
/// rows, four columns); bars only 5 S and 8 S, since two long vertical lines are more often a
/// drawing or part of a table. Taller ones and those around three rows are the bars of a determinant
/// only where the strokes leave little doubt ([`Between::determinant`]). A bar between two brackets
/// is the line of an augmented matrix and none of its own pair. Returns each pair with the glyphs it
/// encloses, from left to right.
fn bracket_pairs(
    c: &Ctx<'_>,
    cands: &[usize],
    glyphs: &[usize],
) -> Vec<(usize, usize, Vec<usize>)> {
    let s = c.s;
    let mut ds: Vec<(usize, Delim)> = cands
        .iter()
        .filter_map(|&fi| Some((fi, delimiter(&c.f[fi], s)?)))
        .filter(|&(fi, _)| c.f[fi].h <= 8.0 * s)
        .collect();
    ds.sort_by(|a, b| {
        c.b(a.0)[0]
            .total_cmp(&c.b(b.0)[0])
            .then(c.f[a.0].id.cmp(&c.f[b.0].id))
    });
    let mut used = vec![false; ds.len()];
    let mut out: Vec<(usize, usize, Vec<usize>)> = Vec::new();
    // The brackets first: what stands between them decides which bars are left to pair.
    let of = |kind: Delim| (0..ds.len()).filter(|&i| ds[i].1 == kind).collect();
    let order: [Vec<usize>; 2] = [of(Delim::Open), of(Delim::Bar)];
    for i in order.concat() {
        let (l, kind) = ds[i];
        if used[i] {
            continue;
        }
        let around = |x: usize| {
            let at = cen(c.b(x));
            out.iter().position(|(l, r, _)| {
                let (lb, rb) = (c.b(*l), c.b(*r));
                at[0] > lb[0] && at[0] < rb[2] && at[1] > lb[1] && at[1] < lb[3]
            })
        };
        let rules = |x: usize| {
            around(x).is_some_and(|k| c.f[x].h >= RULE * c.f[out[k].0].h.min(c.f[out[k].1].h))
        };
        if kind == Delim::Bar && rules(l) {
            continue;
        }
        let lb = c.b(l);
        let want = if kind == Delim::Open {
            Delim::Close
        } else {
            Delim::Bar
        };
        let reach = if kind == Delim::Bar { 8.0 } else { 12.0 } * s;
        for j in i + 1..ds.len() {
            let (r, rk) = ds[j];
            let rb = c.b(r);
            let share = if kind == Delim::Bar { 0.75 } else { 0.7 };
            if used[j] || rk != want || ov_y(lb, rb) < share * h(lb).max(h(rb)) {
                continue;
            }
            let (low, high) = (h(lb).min(h(rb)), h(lb).max(h(rb)));
            if high < TALL * s || kind == Delim::Bar && low < TALL * s {
                continue;
            }
            // The line of an augmented matrix may bend a little: a clear bracket behind it, before
            // another one opens, is the one that closes.
            let bent = |x: usize| bend(&c.f[x], s).unwrap_or(0.0).abs();
            let much = (2.0 * bent(r)).max(CLEAR_BEND * s);
            let behind = || {
                ds[j + 1..]
                    .iter()
                    .take_while(|&&(x, k)| k != Delim::Open && c.b(x)[0] - lb[2] <= reach)
                    .any(|&(x, k)| {
                        k == Delim::Close
                            && bent(x) >= much
                            && ov_y(lb, c.b(x)) >= share * h(lb).max(h(c.b(x)))
                    })
            };
            if kind == Delim::Open && behind() {
                continue;
            }
            if kind == Delim::Bar && (rules(r) || around(l) != around(r)) {
                continue;
            }
            let gap = rb[0] - lb[2];
            if gap > reach {
                break;
            }
            if gap < 0.5 * s {
                continue;
            }
            let zone = [
                lb[0],
                lb[1].min(rb[1]) - 0.2 * s,
                rb[2],
                lb[3].max(rb[3]) + 0.2 * s,
            ];
            let inside: Vec<usize> = glyphs
                .iter()
                .copied()
                .filter(|&g| g != l && g != r && in_box(cen(c.b(g)), zone))
                .collect();
            // Rows between them: two glyphs one above the other. Two tall letters of a line of
            // text, or the bars of |x|, enclose one row and need no help to stay together.
            let solid: Vec<B> = inside
                .iter()
                .map(|&g| c.b(g))
                .filter(|&x| !board::is_flat(x) && w(x).max(h(x)) >= 0.35 * s)
                .collect();
            let rows = solid
                .iter()
                .any(|&a| solid.iter().any(|&b| ov_x(a, b) > 0.0 && b[1] >= a[3]));
            if !rows {
                continue;
            }
            let between = Between::new(c, l, r, &inside, &|_| false);
            let tall = h(lb).max(h(rb)) > 5.0 * s;
            if kind == Delim::Bar && (tall || between.grid.rows >= 3) {
                let beside: Vec<B> = glyphs
                    .iter()
                    .filter(|&&g| g != l && g != r)
                    .map(|&g| c.b(g))
                    .filter(|&g| {
                        let at = cen(g);
                        at[1] > zone[1]
                            && at[1] < zone[3]
                            && ((g[2] <= lb[0] && lb[0] - g[2] <= 3.0 * s)
                                || (g[0] >= rb[2] && g[0] - rb[2] <= 3.0 * s))
                    })
                    .collect();
                let top = beside.iter().map(|g| g[1]).fold(f64::MAX, f64::min);
                let bottom = beside.iter().map(|g| g[3]).fold(f64::MIN, f64::max);
                if !between.determinant() || (tall && bottom - top > 2.2 * s) {
                    continue;
                }
            }
            used[i] = true;
            used[j] = true;
            out.push((l, r, inside));
            break;
        }
    }
    out.sort_by(|a, b| {
        c.b(a.0)[0]
            .total_cmp(&c.b(b.0)[0])
            .then(c.f[a.0].id.cmp(&c.f[b.0].id))
    });
    out
}

/// A bar between two brackets at least this share of their height is the line of an augmented
/// matrix.
const RULE: f64 = 0.7;

/// What stands between a pair of tall delimiters.
struct Between {
    grid: Grid,
    /// Its columns with clear space between them.
    columns: usize,
    /// A flat stroke runs across half of it or more: an arrow, the line of a table or a box.
    crossed: bool,
    /// A single fraction in brackets, which has writing above and below its bar but no rows.
    fraction: bool,
}

impl Between {
    /// `parts` says whether a stroke inside is a fraction bar: a fraction has writing above and
    /// below it that is no row of its own, so the rows of a matrix with one are not counted.
    fn new(
        c: &Ctx<'_>,
        l: usize,
        r: usize,
        inside: &[usize],
        parts: &dyn Fn(usize) -> bool,
    ) -> Between {
        let s = c.s;
        let (lb, rb) = (c.b(l), c.b(r));
        let high = h(lb).min(h(rb));
        let is_rule =
            |g: usize| delimiter(&c.f[g], s) == Some(Delim::Bar) && h(c.b(g)) >= RULE * high;
        let (rules, rest): (Vec<usize>, Vec<usize>) = inside.iter().partition(|&&g| is_rule(g));
        let (flat, solid): (Vec<usize>, Vec<usize>) =
            rest.iter().partition(|&&g| board::is_flat(c.b(g)));
        let (entries, dots): (Vec<B>, Vec<B>) = solid
            .iter()
            .map(|&g| c.b(g))
            .partition(|&x| w(x).max(h(x)) >= 0.35 * s);
        let ruled = rules.iter().any(|&g| {
            let b = c.b(g);
            entries.iter().any(|&e| cen(e)[0] < b[0]) && entries.iter().any(|&e| cen(e)[0] > b[2])
        });
        // A flat stroke longer than a minus sign counts as the bar of a fraction too; a short one
        // where another stroke starts is the top of a 7 or a 5 below another digit.
        let top_of_a_digit = |g: usize| {
            solid.iter().any(|&x| {
                [c.f[x].first(), c.f[x].last()]
                    .iter()
                    .any(|&end| c.f[g].pts.iter().any(|&p| dist(p, end) <= 0.12 * s))
            })
        };
        let bars: Vec<B> = flat
            .iter()
            .filter(|&&g| w(c.b(g)) >= 1.2 * s || (parts(g) && !top_of_a_digit(g)))
            .map(|&g| c.b(g))
            .collect();
        // The rows are counted only where nothing but clear space lies between them, no dots of a
        // general matrix either, and none is so high that two may have grown together. Entries are
        // often written larger than the page.
        let mut heights: Vec<f64> = entries.iter().map(|&e| h(e)).collect();
        heights.sort_by(f64::total_cmp);
        let own = heights.get(heights.len() / 2).copied().unwrap_or(s);
        let unit = own.clamp(s, 1.5 * s);
        let spans: Vec<[f64; 2]> = entries.iter().map(|e| [e[1], e[3]]).collect();
        let bands = merge_intervals(&spans, 0.0);
        let clear = bands.iter().all(|b| b[1] - b[0] <= 1.4 * unit)
            && bands.windows(2).all(|p| p[1][0] - p[0][1] >= 0.3 * s);
        let dotted = dots.iter().any(|&d| {
            let y = cen(d)[1];
            !bands
                .iter()
                .any(|b| y >= b[0] - 0.25 * s && y <= b[1] + 0.25 * s)
        });
        let spans: Vec<[f64; 2]> = entries.iter().map(|e| [e[0], e[2]]).collect();
        let bends = [l, r].map(|g| bend(&c.f[g], s).unwrap_or(0.0).abs());
        Between {
            grid: Grid {
                rows: match bands.len() {
                    1 if clear => 1,
                    n if clear && !dotted && bars.is_empty() => u8::try_from(n).unwrap_or(0),
                    _ => 0,
                },
                bars: delimiter(&c.f[l], s) == Some(Delim::Bar),
                brackets: bends.iter().all(|&b| b >= CLEAR_BEND * s),
                ruled,
            },
            columns: merge_intervals(&spans, 0.5 * s).len(),
            crossed: flat.iter().any(|&g| w(c.b(g)) >= 0.5 * (rb[0] - lb[2])),
            fraction: bars.len() == 1
                && entries.iter().all(|&e| {
                    let (bar, x, y) = (bars[0], cen(e)[0], cen(bars[0])[1]);
                    (x >= bar[0] - 0.3 * s && x <= bar[2] + 0.3 * s) || (e[1] < y && e[3] > y)
                }),
        }
    }

    /// Whether this is clearly a determinant of three rows or more: as many columns as rows, and
    /// no line across or down between them. Lifelines with messages between them, a stack drawn as
    /// a column of cells and a list between two lines are none.
    fn determinant(&self) -> bool {
        let rows = usize::from(self.grid.rows);
        rows >= 3 && self.columns == rows && !self.grid.ruled && !self.crossed
    }

    /// Whether there are rows at all: one clear row (an index under a letter had passed for a
    /// second one) and a single fraction in brackets are no matrix.
    fn has_rows(&self) -> bool {
        self.grid.rows != 1 && !self.fraction
    }
}

/// Sorts every stroke of a band into one unit (`analyzeBand`), by the page's writing size and the
/// height of its small letters.
pub fn analyze_band(feats: &mut [Feat], s: f64, small: f64) -> BandResult {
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
    let mut overlines: Vec<(usize, Vec<usize>)> = Vec::new();
    // The top bars of letters, each with its stem.
    let mut riders: Vec<(usize, Vec<usize>)> = Vec::new();
    let mut fractions: Vec<Vec<usize>> = Vec::new();
    let mut fraction_bars: BTreeSet<usize> = BTreeSet::new();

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
    // Tall brackets in pairs go with the writing they enclose.
    let delim_src: Vec<usize> = hosts.iter().chain(&glyph_pool).copied().collect();
    let pairs = bracket_pairs(&c, &delim_src, &delim_src);
    // Brackets and whatever they enclose are writing, a closed 0 or O among it too.
    let paired: BTreeSet<usize> = pairs
        .iter()
        .flat_map(|(l, r, inside)| inside.iter().copied().chain([*l, *r]))
        .filter(|g| !glyph_pool.contains(g))
        .collect();
    let brackets: Vec<usize> = pairs.iter().flat_map(|&(l, r, _)| [l, r]).collect();
    // Short flat straight strokes among the writing may be underlines too, and shorter ones the
    // bar of a small fraction.
    let flat_glyphs: Vec<usize> = glyph_pool
        .iter()
        .copied()
        .filter(|&fi| {
            let f = &c.f[fi];
            f.w >= 0.5 * s && f.h <= 0.3 * s && (is_straight(f, s) || is_level(f, s))
        })
        .collect();
    for f in hosts.iter().chain(&flat_glyphs).copied() {
        let b = c.b(f);
        let is_flat_glyph = flat_glyphs.contains(&f);
        if paired.contains(&f) {
            if !is_flat_glyph {
                glyph_pool.push(f);
                glyph_pool.extend(heads(f));
            }
            continue;
        }
        // Shorter than an underline: only ever a fraction bar.
        let short = is_flat_glyph && c.f[f].w < 1.2 * s;
        let dir = if is_flat_glyph || (c.f[f].closed.is_none() && is_level(&c.f[f], s)) {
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
        // Writing on both sides at the height of the stroke: a minus, the shaft of an arrow. The
        // hook of a root and what follows it stand lower than the line over the root.
        let level = |g: B| g[1] + 0.05 * s <= mid_y && g[3] - 0.05 * s >= mid_y;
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
            // Over a bar's middle a row may stick out at its ends more than over one end alone,
            // where it is the label of a line between two things.
            let within = |x: B, row: B| {
                let near = 0.15 * w(b);
                let mid = cen(b)[0];
                let out = if row[0] <= mid + near && row[2] >= mid - near {
                    0.8
                } else {
                    0.5
                };
                x[0] >= b[0] - out * s && x[2] <= b[2] + out * s
            };
            // A fraction bar has writing just above and just below it. A row that runs on past
            // the bar's ends on the same baseline is a line of text over or under an underline
            // instead; what stands beside the bar on its own level ("Z =" before it, "· 100"
            // after it) or off the row's baseline (the limits of a sum) is neither.
            let solid = |x: B| !board::is_flat(x) && w(x).max(h(x)) >= 0.35 * s;
            let over = |x: B| {
                let cx = cen(x)[0];
                cx >= b[0] - 0.25 * s && cx <= b[2] + 0.25 * s
            };
            let reach = if short { 0.7 } else { 0.9 } * s;
            // Above or below: what crosses the bar (the head of an arrow on its shaft) is neither.
            let up_row = band(&|x| {
                x[3] <= b[1] + 0.3 * s && x[3] >= b[1] - reach && cen(x)[1] <= mid_y - 0.1 * s
            });
            let dn_row = band(&|x| {
                x[1] >= b[3] - 0.3 * s && x[1] <= b[3] + reach && cen(x)[1] >= mid_y + 0.1 * s
            });
            let straddles = |x: B| x[1] <= mid_y - 0.15 * s && x[3] >= mid_y + 0.15 * s;
            // What stands beside the bar on its level: a sum sign, say, whose limits lie on the
            // rows of the fraction without being part of them.
            let beside: Vec<B> = glyph_pool
                .iter()
                .map(|&g| gb(g))
                .filter(|&x| solid(x) && !over(x) && straddles(x))
                .collect();
            let own = |row: &[usize]| -> Vec<usize> {
                row.iter().copied().filter(|&g| over(gb(g))).collect()
            };
            let part = |row: &[usize]| -> Option<bool> {
                let own: Vec<B> = own(row).into_iter().map(gb).collect();
                if own.is_empty() {
                    return None;
                }
                let bottoms: Vec<f64> = own.iter().filter(|&&x| solid(x)).map(|x| x[3]).collect();
                if bottoms.is_empty() {
                    return Some(false);
                }
                let base = median(&bottoms);
                let ext = union_all(own.iter().copied());
                let runs_past = row.iter().any(|&g| {
                    let x = gb(g);
                    !within(x, ext)
                        && solid(x)
                        && h(x) >= 0.35 * s
                        && -ov_x(x, ext) <= 1.7 * s
                        && (x[3] - base).abs() <= 0.3 * s
                        && !straddles(x)
                        && !beside
                            .iter()
                            .any(|k| x[2] >= k[0] - 0.75 * s && x[0] <= k[2] + 0.75 * s)
                });
                // A descender of the line above or a tall letter of the line below reaches into
                // the bar's range alone: every such glyph has a neighbour on its own level that
                // does not.
                let poking = own.iter().filter(|&&x| solid(x)).all(|&x| {
                    glyph_pool.iter().any(|&g| {
                        let k = gb(g);
                        g != f
                            && !row.contains(&g)
                            && solid(k)
                            && -ov_x(k, x) <= s
                            && ov_y(k, x) >= 0.5 * h(k).min(h(x))
                            && !straddles(k)
                    })
                });
                (!runs_past && !poking).then_some(true)
            };
            // The parts of a short bar stand alone: with writing on their level beside them
            // they are the descender of the line above and a letter of the line below.
            let alone = |row: &[usize]| {
                let ext = union_all(own(row).into_iter().map(gb).filter(|&x| solid(x)));
                !glyph_pool.iter().any(|&g| {
                    let x = gb(g);
                    g != f
                        && solid(x)
                        && h(x) >= 0.35 * s
                        && !over(x)
                        && x[2] >= b[0] - 1.5 * s
                        && x[0] <= b[2] + 1.5 * s
                        && ov_y(x, ext) >= 0.5 * h(x)
                        && !straddles(x)
                })
            };
            // The top bar of a T or an F stands on its stem, written right before or after it, and
            // little else hangs from it; a line over letters is covered by them.
            let stem_of = |bar: usize| {
                let b = gb(bar);
                if w(b) >= 2.5 * s {
                    return None;
                }
                let hangs = |x: B, low: f64| {
                    let cx = cen(x)[0];
                    solid(x)
                        && cx >= b[0] - 0.25 * s
                        && cx <= b[2] + 0.25 * s
                        && cen(x)[1] > b[3]
                        && x[1] >= b[3] - 0.3 * s
                        && x[1] <= b[3] + low * s
                };
                let stem = glyph_pool.iter().copied().find(|&g| {
                    c.f[g].id.abs_diff(c.f[bar].id) == 1
                        && w(gb(g)) <= 0.45 * w(b)
                        && hangs(gb(g), 0.12)
                })?;
                let spans: Vec<[f64; 2]> = glyph_pool
                    .iter()
                    .map(|&g| gb(g))
                    .filter(|&x| hangs(x, 0.3))
                    .map(|x| [x[0].max(b[0]), x[2].min(b[2])])
                    .filter(|iv| iv[1] > iv[0])
                    .collect();
                let covered: f64 = merge_intervals(&spans, 0.0)
                    .iter()
                    .map(|iv| iv[1] - iv[0])
                    .sum();
                (covered < 0.6 * w(b)).then_some(stem)
            };
            // With writing right over it, or what was written just before it a little higher, the
            // bar is that of a fraction over a 1.
            let topped = || {
                glyph_pool.iter().any(|&g| {
                    let x = gb(g);
                    let before = c.f[g].id < c.f[f].id && c.f[f].id - c.f[g].id <= 2;
                    let reach = if before { 0.9 } else { 0.4 };
                    g != f
                        && solid(x)
                        && ov_x(x, b) > 0.0
                        && x[3] <= mid_y
                        && x[3] >= b[1] - reach * s
                })
            };
            if let Some(stem) = stem_of(f).filter(|_| !topped()) {
                riders.push((f, vec![stem]));
                taken.insert(f);
                if is_flat_glyph {
                    glyph_pool.retain(|&x| x != f);
                }
                glyph_pool.extend(heads(f));
                continue;
            }
            // A second line right over or under this one, about as long: a double underline. The
            // top bar of a T below a fraction bar is none.
            let double = !short
                && hosts.iter().chain(&flat_glyphs).any(|&g| {
                    let x = gb(g);
                    g != f
                        && board::is_flat(x)
                        && (cen(x)[1] - mid_y).abs() <= 0.6 * s
                        && ov_x(x, b) >= 0.6 * w(x).max(w(b))
                        && stem_of(g).is_none()
                });
            if !double
                && let (Some(up), Some(dn)) = (part(&up_row), part(&dn_row))
                && (!short || (up && dn && alone(&up_row) && alone(&dn_row)))
            {
                bars.insert(f);
                fraction_bars.insert(f);
                let mut members = own(&up_row);
                members.extend(own(&dn_row));
                members.push(f);
                fractions.push(members);
                if !is_flat_glyph {
                    glyph_pool.push(f);
                    glyph_pool.extend(heads(f));
                }
                continue;
            }
            if short {
                continue;
            }
            // An underline has writing over it; the upper stroke of a wide equals sign is none.
            let above = if double { 1.8 } else { 1.2 };
            let line: Vec<usize> = glyph_pool
                .iter()
                .copied()
                .filter(|&g| {
                    let x = gb(g);
                    g != f
                        && solid(x)
                        && x[3] <= b[1] + 0.3 * s
                        && x[3] >= b[1] - above * s
                        && ov_x(x, b) > 0.0
                })
                .collect();
            let underline = !line.is_empty() && !midline && {
                let lb = union_all(line.iter().map(|&g| gb(g)));
                ov_x(lb, b) >= 0.4 * w(lb).min(w(b)) && w(lb) >= 0.8 * s
            };
            // An overline: writing right under the line along most of it, and nearer than what
            // is above it. It goes with the line it covers and makes it a formula.
            // A line through the upper part of a letter crosses the word out.
            let right_under = |x: B, reach: f64| {
                let into = (0.3 * s).min(0.25 * h(x));
                over(x) && x[1] >= b[3] - into && x[1] <= b[3] + reach * s
            };
            let under: Vec<usize> = glyph_pool
                .iter()
                .copied()
                .filter(|&g| {
                    let x = gb(g);
                    g != f && right_under(x, 0.8)
                })
                .collect();
            if !midline && !double && under.iter().any(|&g| solid(gb(g))) {
                // Small letters and signs reach less high than the capitals beside them.
                let spans: Vec<[f64; 2]> = glyph_pool
                    .iter()
                    .map(|&g| (g, gb(g)))
                    .filter(|&(g, x)| g != f && right_under(x, 1.1))
                    .map(|(_, x)| [x[0].max(b[0]), x[2].min(b[2])])
                    .filter(|iv| iv[1] > iv[0])
                    .collect();
                let covered: f64 = merge_intervals(&spans, 0.8 * s)
                    .iter()
                    .map(|iv| iv[1] - iv[0])
                    .sum();
                let below = under
                    .iter()
                    .map(|&g| gb(g)[1])
                    .fold(f64::INFINITY, f64::min)
                    - b[3];
                let above = b[1]
                    - line
                        .iter()
                        .map(|&g| gb(g)[3])
                        .fold(f64::NEG_INFINITY, f64::max);
                if covered >= 0.6 * w(b) && (!underline || below < above) {
                    overlines.push((f, under));
                    taken.insert(f);
                    if is_flat_glyph {
                        glyph_pool.retain(|&x| x != f);
                    }
                    glyph_pool.extend(heads(f));
                    continue;
                }
            }
            if underline {
                underlines.push(f);
                taken.insert(f);
                if is_flat_glyph {
                    glyph_pool.retain(|&x| x != f);
                }
                glyph_pool.extend(heads(f));
                continue;
            }
            if is_flat_glyph {
                continue;
            }
        } else if is_flat_glyph {
            continue;
        }
        // A stroke about as tall as the writing beside it (a p beside an a, a d beside a K) is a
        // letter or a digit, also in a heading written larger than the page: a closed one with
        // nothing in it is no drawn circle, a long curved one no line of a drawing.
        let beside_writing = || {
            glyph_pool.iter().any(|&g| {
                let x = gb(g);
                g != f
                    && !board::is_flat(x)
                    && h(x) >= 0.35 * h(b)
                    && h(x) <= 2.5 * h(b)
                    && ov_y(x, b) >= 0.3 * h(x).min(h(b))
                    && -ov_x(x, b) <= 2.5 * s
            })
        };
        if c.f[f].closed.is_some() {
            let letter = inside_n == 0 && beside_writing();
            if letter {
                glyph_pool.push(f);
                glyph_pool.extend(heads(f));
                continue;
            }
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
            || (!is_straight(&c.f[f], s) && h(b) <= 5.0 * s && beside_writing())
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
    // What must stay together whatever the distances: a fraction bar with what stands right
    // above and below it, a pair of brackets with what it encloses.
    let mut enclosed: Vec<Vec<usize>> = pairs
        .iter()
        .map(|(l, r, inside)| {
            let mut m = inside.clone();
            m.extend([*l, *r]);
            m
        })
        .collect();
    enclosed.append(&mut fractions);
    let mut lines = group_lines(&c, &pool5, &bars, &enclosed);
    bars.extend(brackets.iter().copied());
    // An overline joins the line it covers, the top bar of a letter that of its stem.
    for (f, under) in overlines.iter().chain(&riders) {
        let host = lines
            .iter_mut()
            .max_by_key(|l| under.iter().filter(|g| l.ids.contains(g)).count());
        if let Some(l) = host
            && under.iter().any(|g| l.ids.contains(g))
        {
            l.ids.push(*f);
            l.ids.sort_by_key(|&fi| c.f[fi].id);
            l.bx = union(l.bx, c.b(*f));
            taken.remove(f);
        }
    }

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
    let text = text_lines(&c, small, &lines, &underlines, &frames);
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
    let overlines: BTreeSet<usize> = overlines.iter().map(|(f, _)| *f).collect();
    bars.extend(overlines.iter().copied());
    let grids = pairs
        .iter()
        .filter_map(|(l, r, inside)| {
            let fraction = |g: usize| fraction_bars.contains(&g);
            let between = Between::new(&c, *l, *r, inside, &fraction);
            between.has_rows().then_some((*l, between.grid))
        })
        .collect();
    BandResult {
        units,
        bars,
        fraction_bars,
        overlines,
        grids,
    }
}

/// Lines with their bullets, underlines, headings and paragraph starts (`textUnits`); `small` is
/// the height of the page's small letters.
fn text_lines(
    c: &Ctx<'_>,
    small: f64,
    lines: &[Line],
    underlines: &[usize],
    frames: &[usize],
) -> Vec<TextLine> {
    let s = c.s;
    struct L {
        line: TextLine,
        /// The line's median glyph height and the height of its small letters.
        size: f64,
        small: f64,
        frame: Option<usize>,
    }
    let mut ls: Vec<L> = lines
        .iter()
        .map(|l| {
            let boxes: Vec<B> = l.ids.iter().map(|&fi| c.b(fi)).collect();
            // A line of one or two glyphs (a word in joined-up writing) has the page's size.
            let size = board::median_glyph(&boxes, 4.0).unwrap_or(s);
            let small = board::small_letters_of_line(&boxes, 4.0).unwrap_or(small);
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
                        && ov_x(ub, l.bx) >= 0.6 * w(ub).min(w(l.bx))
                })
                .collect();
            let whole = ul.iter().any(|&u| ov_x(c.b(u), l.bx) >= 0.4 * w(l.bx));
            let frame = frames
                .iter()
                .copied()
                .find(|&fr| in_box(cen(l.bx), c.b(fr)));
            L {
                line: TextLine {
                    ids: l.ids.clone(),
                    heading: whole,
                    large_only: false,
                    underlines: ul,
                    bullet,
                    starts_paragraph: false,
                    bx: l.bx,
                },
                size,
                small,
                frame,
            }
        })
        .collect();
    ls.sort_by(|a, b| a.line.bx[1].total_cmp(&b.line.bx[1]));
    // "Big" is relative to the other lines: a heading is written clearly larger than the text
    // around it. Its median glyph says so, and its small letters must agree: the median alone
    // falls among the small or the tall letters as the text has them, so a line with many long
    // letters would be a heading beside lines of small ones.
    let sizes: Vec<f64> = ls.iter().map(|l| l.size).collect();
    let typical = median(&sizes);
    let n = ls.len();
    for l in &mut ls {
        // A line alone in its band (a heading with blank space under it) is compared with the
        // page: with its small letters, whose size a page tells more surely than how much taller
        // its capitals are.
        let text = board::CAPITAL_PER_SMALL * small;
        let big = l.small >= 1.3 * small
            && if n > 1 {
                l.size >= 1.4 * typical && l.size >= 1.3 * text
            } else {
                l.size >= 1.4 * text
            };
        l.line.large_only = big && !l.line.heading;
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

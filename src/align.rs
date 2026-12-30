use super::{index, kind};
use serde_json::{Value, json};

// Longest increasing subsequence of uniquely paired paragraphs.
// Store predecessors so we can reconstruct the actual matches.
fn ordered(pairs: &[(usize, usize)]) -> Vec<(usize, usize)> {
    let mut tails: Vec<usize> = vec![];
    let mut prev = vec![None; pairs.len()];
    for (i, &(_, pos)) in pairs.iter().enumerate() {
        let k = tails.partition_point(|&j| pairs[j].1 < pos);
        if k > 0 {
            prev[i] = Some(tails[k - 1]);
        }
        if k == tails.len() {
            tails.push(i)
        } else {
            tails[k] = i
        }
    }
    let mut chain = vec![];
    let mut next = tails.last().copied();
    while let Some(i) = next {
        chain.push(pairs[i]);
        next = prev[i];
    }
    chain.reverse();
    chain
}

fn moves(b: &[String], s: &[String], side: &str) -> Vec<Value> {
    let (bi, si) = (index(b), index(s));
    let pairs: Vec<_> = b
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            if t.trim().is_empty() {
                return None;
            }
            bi[t.as_str()]?;
            Some((i, si.get(t.as_str()).copied().flatten()?))
        })
        .collect();
    let chain = ordered(&pairs);
    pairs
        .iter()
        .filter(|p| chain.binary_search(p).is_err())
        .map(|&(i, j)| json!({"side":side,"from":i+1,"to":j+1,"text":b[i]}))
        .collect()
}

fn tokens(s: &str) -> Vec<&str> {
    let mut start = 0;
    let mut last = None;
    let mut out = vec![];
    for (i, c) in s.char_indices() {
        let category = if c.is_whitespace() {
            0
        } else if c.is_ascii_punctuation() {
            1
        } else {
            2
        };
        if i > 0 && (Some(category) != last || category == 1) {
            out.push(&s[start..i]);
            start = i
        }
        last = Some(category);
    }
    if start < s.len() {
        out.push(&s[start..])
    }
    out
}

// Bounded word LCS. Keep the original strings for oversized comparisons.
pub(super) fn words(a: &str, b: &str) -> Value {
    if a == b || a.len() + b.len() > 16000 {
        return Value::Null;
    }
    let (x, y) = (tokens(a), tokens(b));
    let w = y.len() + 1;
    if (x.len() + 1) * w > 100_000 {
        return Value::Null;
    }
    let mut dp = vec![0u32; (x.len() + 1) * w];
    for i in (0..x.len()).rev() {
        for j in (0..y.len()).rev() {
            let n = i * w + j;
            dp[n] = if x[i] == y[j] {
                1 + dp[n + w + 1]
            } else {
                dp[n + w].max(dp[n + 1])
            };
        }
    }
    let (mut i, mut j) = (0, 0);
    let mut runs: Vec<(&str, String)> = vec![];
    while i < x.len() || j < y.len() {
        let n = i * w + j;
        let (op, t) = if i < x.len() && j < y.len() && x[i] == y[j] {
            i += 1;
            j += 1;
            ("equal", x[i - 1])
        } else if j == y.len() || (i < x.len() && dp[n + w] >= dp[n + 1]) {
            i += 1;
            ("delete", x[i - 1])
        } else {
            j += 1;
            ("insert", y[j - 1])
        };
        if runs.last().is_none_or(|r| r.0 != op) {
            runs.push((op, String::new()))
        }
        runs.last_mut().unwrap().1.push_str(t);
    }
    json!(runs)
}

pub(super) fn annotate(change: &mut Value) {
    for side in ["left", "right"] {
        let a = change["base"].as_array().unwrap();
        let b = change[side].as_array().unwrap();
        if a.len() == 1 && b.len() == 1 {
            let diff = words(a[0].as_str().unwrap(), b[0].as_str().unwrap());
            if !diff.is_null() {
                change["words"][side] = diff;
            }
        }
    }
}

pub(super) fn compare([b, l, r]: [&Vec<String>; 3]) -> (Vec<Value>, Vec<Value>) {
    let mut hints = moves(b, l, "left");
    hints.extend(moves(b, r, "right"));
    let (bi, li, ri) = (index(b), index(l), index(r));
    let common: Vec<_> = b
        .iter()
        .enumerate()
        .filter_map(|(i, t)| {
            bi[t.as_str()]?;
            ri.get(t.as_str()).copied().flatten()?;
            Some((i, li.get(t.as_str()).copied().flatten()?))
        })
        .collect();
    let pairs = ordered(&common);
    let right: Vec<_> = pairs
        .iter()
        .enumerate()
        .map(|(p, &(i, _))| (p, ri[b[i].as_str()].unwrap()))
        .collect();
    let anchors = ordered(&right)
        .into_iter()
        .map(|(p, z)| (pairs[p].0, pairs[p].1, z));
    let (mut i, mut j, mut k) = (0, 0, 0);
    let mut changes = vec![];
    for (x, y, z) in anchors.chain([(b.len(), l.len(), r.len())]) {
        let (a, u, v) = (&b[i..x], &l[j..y], &r[k..z]);
        let mut emit = |offset: usize, a: &[String], u: &[String], v: &[String]| {
            if a == u && a == v {
                return;
            }
            let repeated = a.iter().any(|s| bi[s.as_str()].is_none())
                || u.iter().any(|s| li[s.as_str()].is_none())
                || v.iter().any(|s| ri[s.as_str()].is_none());
            let label = if repeated { "ambiguous" } else { kind(a, u, v) };
            let mut c = json!({"kind":label,"base_start":i+offset+1,"base":a,"left":u,"right":v});
            annotate(&mut c);
            changes.push(c);
        };
        // Split adjacent edits only where each position has a matching witness.
        if a.len() == u.len()
            && a.len() == v.len()
            && (0..a.len()).all(|n| a[n] == u[n] || a[n] == v[n])
        {
            for n in 0..a.len() {
                emit(n, &a[n..=n], &u[n..=n], &v[n..=n])
            }
        } else {
            emit(0, a, u, v)
        }
        (i, j, k) = (x + 1, y + 1, z + 1);
    }
    (changes, hints)
}

// Link source and destination hunks by actual paragraph identity. The LCS
// can have several equally good solutions, so don't depend on its move hint.
pub(super) fn link_moves(changes: &mut [Value]) {
    use std::collections::HashMap;
    let mut parents: Vec<_> = (0..changes.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i]
        }
        i
    }
    let mut seen = HashMap::new();
    for (i, c) in changes.iter().enumerate() {
        for key in ["base", "left", "right"] {
            for s in c[key].as_array().unwrap() {
                if let Some(other) = seen.insert(s.as_str().unwrap(), i) {
                    let a = root(&mut parents, other);
                    let b = root(&mut parents, i);
                    parents[a.max(b)] = a.min(b);
                }
            }
        }
    }
    let mut sizes = vec![0; parents.len()];
    for i in 0..parents.len() {
        sizes[root(&mut parents, i)] += 1;
    }
    for (i, c) in changes.iter_mut().enumerate() {
        if sizes[parents[i]] > 1 {
            c["move_group"] = json!(parents[i] + 1)
        }
    }
}

// Find one contiguous token replacement per side. Edits that touch, overlap
// or have an ambiguous repeated boundary are left to the reviewer.
pub(super) fn combine(base: &str, left: &str, right: &str) -> Option<String> {
    if base.len() + left.len() + right.len() > 16000 {
        return None;
    }
    let a = tokens(base);
    let replacement = |s: &str| {
        let b = tokens(s);
        let start = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
        let tail = a
            .iter()
            .rev()
            .zip(b.iter().rev())
            .take_while(|(x, y)| x == y)
            .count();
        if start + tail > a.len().min(b.len()) {
            return None;
        }
        Some((start, a.len() - tail, b[start..b.len() - tail].concat()))
    };
    let mut edits = [replacement(left)?, replacement(right)?];
    edits.sort_by_key(|e| e.0);
    let [x, y] = edits;
    if x.1 >= y.0 {
        return None;
    }
    Some(
        [
            a[..x.0].concat(),
            x.2,
            a[x.1..y.0].concat(),
            y.2,
            a[y.1..].concat(),
        ]
        .concat(),
    )
}

//! Spotlight back-end: app index (Start Menu shortcuts), ranking and a tiny calculator.

use std::path::Path;

pub struct Entry {
    pub name: String,
    pub lname: String,
    pub path: String,
}

fn scan(dir: &Path, out: &mut Vec<Entry>, depth: u8) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() {
            scan(&p, out, depth + 1);
        } else if p
            .extension()
            .map(|x| x.eq_ignore_ascii_case("lnk"))
            .unwrap_or(false)
        {
            let name = p
                .file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_default();
            let lname = name.to_lowercase();
            if name.is_empty() || lname.contains("uninstall") {
                continue;
            }
            out.push(Entry { name, lname, path: p.to_string_lossy().to_string() });
        }
    }
}

pub fn build_index() -> Vec<Entry> {
    let mut v = Vec::new();
    let pd = std::env::var("ProgramData").unwrap_or_default();
    let ad = std::env::var("APPDATA").unwrap_or_default();
    for base in [pd, ad] {
        if base.is_empty() {
            continue;
        }
        let dir = Path::new(&base).join("Microsoft\\Windows\\Start Menu\\Programs");
        scan(&dir, &mut v, 0);
    }
    v.sort_by(|a, b| a.lname.cmp(&b.lname));
    v.dedup_by(|a, b| a.lname == b.lname);
    v
}

fn subseq(h: &str, n: &str) -> bool {
    let mut it = h.chars();
    n.chars().all(|c| it.any(|x| x == c))
}

/// Indices of the best matches, best first.
pub fn search(idx: &[Entry], q: &str) -> Vec<usize> {
    let q = q.trim().to_lowercase();
    if q.is_empty() {
        return vec![];
    }
    let spaced = format!(" {q}");
    let mut scored: Vec<(u8, usize, usize)> = Vec::new();
    for (i, e) in idx.iter().enumerate() {
        let sc = if e.lname == q {
            0
        } else if e.lname.starts_with(&q) {
            1
        } else if e.lname.contains(&spaced) {
            2
        } else if e.lname.contains(&q) {
            3
        } else if q.chars().count() >= 2 && subseq(&e.lname, &q) {
            4
        } else {
            continue;
        };
        scored.push((sc, e.name.len(), i));
    }
    scored.sort();
    scored.into_iter().take(6).map(|x| x.2).collect()
}

// ---------------------------------------------------------------------------
// Calculator: + - * / ^ and parentheses
// ---------------------------------------------------------------------------

struct P {
    c: Vec<char>,
    i: usize,
}

impl P {
    fn peek(&self) -> Option<char> {
        self.c.get(self.i).copied()
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(c) = self.peek() {
            if c == '+' {
                self.i += 1;
                v += self.term()?;
            } else if c == '-' {
                self.i += 1;
                v -= self.term()?;
            } else {
                break;
            }
        }
        Some(v)
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.pow()?;
        while let Some(c) = self.peek() {
            if c == '*' {
                self.i += 1;
                v *= self.pow()?;
            } else if c == '/' {
                self.i += 1;
                v /= self.pow()?;
            } else {
                break;
            }
        }
        Some(v)
    }

    fn pow(&mut self) -> Option<f64> {
        let b = self.unary()?;
        if self.peek() == Some('^') {
            self.i += 1;
            let e = self.pow()?;
            return Some(b.powf(e));
        }
        Some(b)
    }

    fn unary(&mut self) -> Option<f64> {
        if self.peek() == Some('-') {
            self.i += 1;
            return Some(-self.unary()?);
        }
        self.atom()
    }

    fn atom(&mut self) -> Option<f64> {
        if self.peek() == Some('(') {
            self.i += 1;
            let v = self.expr()?;
            if self.peek() != Some(')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        let start = self.i;
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '.' {
                self.i += 1;
            } else {
                break;
            }
        }
        if start == self.i {
            return None;
        }
        self.c[start..self.i].iter().collect::<String>().parse().ok()
    }
}

/// Some(formatted result) if the text is a maths expression such as "12*(3+4)".
pub fn calc_str(q: &str) -> Option<String> {
    let t = q.trim();
    if t.is_empty() || !t.chars().any(|c| "+-*/^()".contains(c)) {
        return None;
    }
    let mut p = P { c: t.chars().filter(|c| !c.is_whitespace()).collect(), i: 0 };
    let v = p.expr()?;
    if p.i != p.c.len() || !v.is_finite() {
        return None;
    }
    Some(if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{}", (v * 1e10).round() / 1e10)
    })
}

pub fn urlenc(s: &str) -> String {
    let mut o = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) {
            o.push(b as char);
        } else {
            o.push_str(&format!("%{:02X}", b));
        }
    }
    o
}

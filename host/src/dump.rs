//! The explored state graph as Graphviz DOT, in the form TLC's `-dump dot,actionlabels`
//! writes: initial states filled, each state keyed by its fingerprint as a signed 64-bit
//! number and labeled as TLC prints it, one edge per successor generated (a successor TLC
//! generates twice gets two), each labeled with its action, and one `rank = same` group per
//! breadth-first level of the states it generated successors from, kept or pruned by the
//! CONSTRAINT: TLC ranks a state as it writes its first successor, so a state the search
//! stopped before, or one with no successor, is in no group, except that the first group holds
//! every initial state, which TLC ranks as it writes it. Initial states are written once
//! every one of them passes the invariants and the PROPERTIES' initial predicates. Lines go to
//! the file as the search meets them

use std::fs::File;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use color_eyre::eyre::{Result, WrapErr};
use serde_json::{Value, json};

use crate::generated::Spec;

pub struct DotWriter {
    out: BufWriter<File>,
    path: PathBuf,
    nodes: u64,
    edges: u64,
    /// Scratch space for one state's text
    text: String,
    /// The current level's states with edges written from them, for its rank group
    rank: Vec<u64>,
    /// The open group is Init's, which holds every initial state already
    init_level: bool,
}

/// `text` as the body of a DOT string: TLC's escaping, which keeps the text's own
/// backslashes and quotes and turns its line breaks into `\n`
fn escape(text: &str, out: &mut String) {
    for c in text.trim().chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            c => out.push(c),
        }
    }
}

impl DotWriter {
    /// Creates `path` and writes the graph's header
    pub fn create(path: &Path) -> Result<Self> {
        let file = File::create(path).wrap_err_with(|| format!("--dump-dot {}", path.display()))?;
        let mut w = Self {
            out: BufWriter::with_capacity(1 << 20, file),
            path: path.to_path_buf(),
            nodes: 0,
            edges: 0,
            text: String::new(),
            rank: Vec::new(),
            init_level: false,
        };
        w.out.write_all(b"strict digraph DiskGraph {\nnode [shape=box,style=rounded]\nnodesep=0.35;\nsubgraph cluster_graph {\ncolor=\"white\";\n")?;
        Ok(w)
    }

    /// `s` as an escaped label in `self.text`
    fn label<P: Spec>(&mut self, s: &P::St) -> Result<()> {
        let mut raw = String::new();
        P::fmt_state(s, &mut raw)?;
        self.text.clear();
        escape(&raw, &mut self.text);
        Ok(())
    }

    /// An initial state, met for the first time
    pub fn init<P: Spec>(&mut self, fp: u64, s: &P::St) -> Result<()> {
        self.label::<P>(s)?;
        writeln!(
            self.out,
            "{} [label=\"{}\",style = filled]",
            fp as i64, self.text
        )?;
        self.nodes += 1;
        self.rank.push(fp);
        self.init_level = true;
        Ok(())
    }

    /// Puts `from` in its level's rank group, once: a state that generated a successor
    pub fn rank(&mut self, from: u64) {
        // a state's successors are written together
        if !self.init_level && self.rank.last() != Some(&from) {
            self.rank.push(from);
        }
    }

    /// `mult` edges `from -> to` labeled `action`
    pub fn edge(&mut self, from: u64, to: u64, action: &str, mult: u32) -> Result<()> {
        self.rank(from);

        self.text.clear();
        escape(action, &mut self.text);
        for _ in 0..mult {
            writeln!(
                self.out,
                "{} -> {} [label=\"{}\",color=\"black\",fontcolor=\"black\"];",
                from as i64, to as i64, self.text
            )?;
        }

        self.edges += u64::from(mult);
        Ok(())
    }

    /// A successor met for the first time, after the edge that reached it
    pub fn node<P: Spec>(&mut self, fp: u64, s: &P::St) -> Result<()> {
        self.label::<P>(s)?;
        writeln!(
            self.out,
            "{fp} [label=\"{t}\",tooltip=\"{t}\"];",
            fp = fp as i64,
            t = self.text
        )?;
        self.nodes += 1;
        Ok(())
    }

    /// Closes the rank group of the level just expanded
    pub fn level(&mut self) -> Result<()> {
        self.init_level = false;
        if self.rank.is_empty() {
            return Ok(());
        }

        self.out.write_all(b"{rank = same; ")?;
        for fp in self.rank.drain(..) {
            write!(self.out, "{};", fp as i64)?;
        }

        self.out.write_all(b"}\n")?;
        Ok(())
    }

    /// Ends the graph and flushes it; what the runner reports about the file
    pub fn finish(mut self) -> Result<Value> {
        self.level()?;
        self.out.write_all(b"}\n}\n")?;
        self.out
            .flush()
            .wrap_err_with(|| format!("--dump-dot {}", self.path.display()))?;
        Ok(
            json!({"path": self.path.display().to_string(), "nodes": self.nodes, "edges": self.edges}),
        )
    }
}

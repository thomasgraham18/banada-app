//! What the economy suite found, as plain data: each part of it returns
//! `Section`s, and `write` makes one page of them.

/// One part of the report, for a reader who plays Banada and doesn't code.
#[derive(Debug, Default)]
pub struct Section {
    /// Short, for links and file names: "daily-life".
    pub id: &'static str,
    pub title: String,
    /// What this part asks and what came out, in two or three sentences.
    pub lead: String,
    pub findings: Vec<Finding>,
    pub charts: Vec<Chart>,
    pub tables: Vec<Table>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Weight {
    /// A rule that must always hold didn't: the run fails.
    Broken,
    /// Past a limit written down in the code: worth a look.
    Look,
    Fine,
}

#[derive(Debug)]
pub struct Finding {
    pub weight: Weight,
    pub words: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    Line,
    Bars,
}

#[derive(Debug)]
pub struct Chart {
    pub title: String,
    pub note: String,
    pub shape: Shape,
    pub x: String,
    pub y: String,
    /// The values are powers of ten (what a purse needs: up to 1e75).
    pub log: bool,
    pub series: Vec<Series>,
}

#[derive(Debug)]
pub struct Series {
    pub name: String,
    /// For `log` charts y is already the power of ten.
    pub points: Vec<(f64, f64)>,
}

#[derive(Debug, Default)]
pub struct Table {
    pub title: String,
    pub head: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

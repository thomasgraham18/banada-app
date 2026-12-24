//! What the economy suite found, as plain data: each part of it returns
//! `Section`s, and `write` makes one page of them: `report.html`, with a CSV
//! beside it for every chart and table.

use std::{collections::BTreeMap, fmt::Write as _, fs, io, path::Path};

use banada_core::shells::Shells;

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

// ------------------------------------------------------------------ Page ---

/// The reference palette's eight series colours, in its order (light, dark).
const COLOURS: [(&str, &str); 8] = [
    ("#257de0", "#338ced"),
    ("#f47230", "#e76624"),
    ("#00b894", "#00a888"),
    ("#f2a600", "#d28e05"),
    ("#ee7fac", "#e24d8b"),
    ("#008a17", "#0aac23"),
    ("#6a4ce2", "#9887ef"),
    ("#ec4647", "#eb6263"),
];
/// The drawing's size (on a desk, on a phone) and the room around the plot.
const WIDE: f64 = 640.0;
const NARROW: f64 = 360.0;
const HIGH: f64 = 320.0;
const LEFT: f64 = 64.0;
const RIGHT: f64 = 12.0;
const TOP: f64 = 12.0;
const BOTTOM: f64 = 42.0;
/// Rows of "What this change does" that show before the rest is folded.
const SHOWN_CHANGES: usize = 30;
/// Points of a line that answer to the pointer, and rows of its number table.
const HOVER: usize = 40;

const WEIGHTS: [(Weight, &str, &str); 3] = [
    (Weight::Broken, "Broken", "\u{2716}"),
    (Weight::Look, "Look", "\u{25B2}"),
    (Weight::Fine, "Fine", "\u{2714}"),
];

fn found(sections: &[Section], weight: Weight) -> impl Iterator<Item = (&Section, &Finding)> {
    sections
        .iter()
        .flat_map(|s| s.findings.iter().map(move |f| (s, f)))
        .filter(move |(_, f)| f.weight == weight)
}

/// The counts and everything that isn't fine, as plain text.
pub fn summary(sections: &[Section]) -> String {
    let mut out = WEIGHTS
        .iter()
        .map(|(w, name, _)| format!("{name}: {}", found(sections, *w).count()))
        .collect::<Vec<_>>()
        .join(", ")
        + "\n";
    if let Some(change) = sections.iter().find(|s| s.id == "change") {
        let _ = writeln!(out, "{}", change.lead);
        for row in change.tables.iter().flat_map(|t| &t.rows).take(15) {
            let _ = writeln!(out, "  {}: {} -> {} ({})", row[0], row[1], row[2], row[3]);
        }
    }
    for (weight, name, _) in &WEIGHTS[..2] {
        for (section, finding) in found(sections, *weight) {
            let _ = writeln!(out, "[{name}] {}: {}", section.title, finding.words);
        }
    }
    out
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A number for reading: whole when it is, else one decimal.
fn number(v: f64) -> String {
    if (v - v.round()).abs() < 0.05 {
        format!("{v:.0}")
    } else {
        format!("{v:.1}")
    }
}

/// A value of a chart in words: a power of ten goes back to shells.
fn value(v: f64, log: bool) -> String {
    if !log {
        return number(v);
    }
    if v < 0.0 {
        // Less than the thing compared with.
        return format!("1/{}", value(-v, true));
    }
    let whole = v.floor() as u32;
    let lead = 10f64.powf(v - f64::from(whole));
    if whole < 6 {
        Shells::from(10f64.powf(v).round() as u64).short()
    } else {
        Shells::pow10(whole)
            .times((lead * 100.0).round() as u64)
            .part(1, 100)
            .short()
    }
}

/// Round steps up to at least `most`, from 0 (or below, for what is under it);
/// a chart of powers of ten starts just under its smallest value instead, so
/// the lines get the room.
fn ticks(least: f64, most: f64, log: bool) -> Vec<f64> {
    let under = (least.floor() - 1.0).max(0.0);
    let from = if least < 0.0 {
        least.floor()
    } else if log {
        under
    } else {
        0.0
    };
    let most = (most - from).max(1.0);
    let rough = most / 5.0;
    let unit = 10f64.powf(rough.log10().floor());
    let mut step = [1.0, 2.0, 2.5, 5.0, 10.0]
        .iter()
        .map(|m| m * unit)
        .find(|s| *s >= rough)
        .unwrap_or(rough);
    if log {
        step = step.ceil();
    }
    (0..=(most / step).ceil() as u32)
        .map(|i| from + f64::from(i) * step)
        .collect()
}

/// `HOVER` or so of the points, always with the last.
fn sampled(points: &[(f64, f64)]) -> impl Iterator<Item = (f64, f64)> + '_ {
    let every = points.len().div_ceil(HOVER).max(1);
    points
        .iter()
        .enumerate()
        .filter(move |(i, _)| i % every == 0 || i + 1 == points.len())
        .map(|(_, p)| *p)
}

/// Both drawings of a chart (the page shows the one that fits) and its legend.
fn draw(chart: &Chart) -> String {
    let mut out = format!(
        "<div class=\"desk\">{}</div><div class=\"phone\">{}</div>",
        drawing(chart, WIDE),
        drawing(chart, NARROW)
    );
    if chart.series.len() > 1 {
        out.push_str("<p class=\"legend\">");
        for (i, s) in chart.series.iter().enumerate() {
            let _ = write!(
                out,
                "<span><i class=\"b{}\"></i>{}</span>",
                i % COLOURS.len(),
                escape(&s.name)
            );
        }
        out.push_str("</p>");
    }
    out
}

fn drawing(chart: &Chart, wide: f64) -> String {
    let all = || chart.series.iter().flat_map(|s| s.points.iter());
    let low = all().map(|p| p.0).fold(f64::MAX, f64::min);
    let high = all().map(|p| p.0).fold(f64::MIN, f64::max);
    if low > high {
        return "<p>Nothing to draw.</p>".into();
    }
    let ups = ticks(
        all().map(|p| p.1).fold(f64::MAX, f64::min),
        all().map(|p| p.1).fold(0.0, f64::max),
        chart.log,
    );
    let top = ups.last().copied().unwrap_or(1.0);
    let bottom = ups.first().copied().unwrap_or(0.0);
    let bars = chart.shape == Shape::Bars;
    let mut places: Vec<f64> = all().map(|p| p.0).collect();
    places.sort_by(f64::total_cmp);
    places.dedup();
    let room = wide - LEFT - RIGHT;
    let slot = room / places.len().max(1) as f64;
    let x = |v: f64| {
        if bars {
            LEFT + slot * (places.iter().position(|p| *p == v).unwrap_or(0) as f64 + 0.5)
        } else {
            LEFT + room * (v - low) / (high - low).max(1.0)
        }
    };
    let y = |v: f64| TOP + (HIGH - TOP - BOTTOM) * (1.0 - (v - bottom) / (top - bottom).max(1e-9));
    let mut out = format!(
        "<svg viewBox=\"0 0 {wide} {HIGH}\" role=\"img\" aria-label=\"{}\">",
        escape(&chart.title)
    );
    for tick in &ups {
        let at = y(*tick);
        let _ = write!(out, "<line class=\"grid\" x1=\"{LEFT}\" x2=\"{}\" y1=\"{at:.1}\" y2=\"{at:.1}\"/><text x=\"{}\" y=\"{:.1}\" text-anchor=\"end\">{}</text>", wide - RIGHT, LEFT - 6.0, at + 4.0, escape(&value(*tick, chart.log)));
    }
    let across: Vec<f64> = if bars {
        places.clone()
    } else {
        (0..=4)
            .map(|i| (low + (high - low) * f64::from(i) / 4.0).round())
            .collect()
    };
    for v in across {
        let _ = write!(
            out,
            "<text x=\"{:.1}\" y=\"{}\" text-anchor=\"middle\">{}</text>",
            x(v),
            HIGH - 24.0,
            number(v)
        );
    }
    let _ = write!(
        out,
        "<text x=\"{}\" y=\"{}\" text-anchor=\"middle\">Across: {}. Up: {}.</text>",
        LEFT + room / 2.0,
        HIGH - 6.0,
        escape(&chart.x.to_lowercase()),
        escape(&chart.y.to_lowercase())
    );
    let width = (slot * 0.8 / chart.series.len().max(1) as f64).min(24.0);
    for (i, series) in chart.series.iter().enumerate() {
        let colour = i % COLOURS.len();
        let tip = |px: f64, py: f64| {
            format!(
                "<title>{}: {} {}, {}</title>",
                escape(&series.name),
                escape(&chart.x),
                number(px),
                escape(&value(py, chart.log))
            )
        };
        if bars {
            let left = -width * chart.series.len() as f64 / 2.0 + width * i as f64;
            for (px, py) in &series.points {
                let at = y(*py);
                let _ = write!(out, "<rect class=\"f{colour}\" x=\"{:.1}\" y=\"{at:.1}\" width=\"{:.1}\" height=\"{:.1}\" rx=\"2\">{}</rect>", x(*px) + left + 1.0, (width - 2.0).max(1.0), (y(bottom) - at).max(0.0), tip(*px, *py));
            }
        } else {
            let line: Vec<String> = series
                .points
                .iter()
                .map(|(px, py)| format!("{:.1},{:.1}", x(*px), y(*py)))
                .collect();
            let _ = write!(
                out,
                "<polyline class=\"s{colour}\" points=\"{}\"/>",
                line.join(" ")
            );
            for (px, py) in sampled(&series.points) {
                let _ = write!(
                    out,
                    "<circle class=\"hit\" cx=\"{:.1}\" cy=\"{:.1}\" r=\"7\">{}</circle>",
                    x(px),
                    y(py),
                    tip(px, py)
                );
            }
        }
    }
    out.push_str("</svg>");
    out
}

/// A chart's numbers: one row for each x, one column for each series.
fn numbers(chart: &Chart) -> Table {
    let mut rows: BTreeMap<u64, Vec<String>> = BTreeMap::new();
    for (i, series) in chart.series.iter().enumerate() {
        for (x, y) in &series.points {
            let row = rows.entry(x.to_bits()).or_insert_with(|| {
                let mut row = vec![String::new(); chart.series.len() + 1];
                row[0] = number(*x);
                row
            });
            row[i + 1] = value(*y, chart.log);
        }
    }
    let mut head = vec![chart.x.clone()];
    head.extend(chart.series.iter().map(|s| s.name.clone()));
    Table {
        title: chart.title.clone(),
        head,
        rows: rows.into_values().collect(),
    }
}

fn html_table(table: &Table) -> String {
    let row = |cells: &[String], tag: &str| {
        cells
            .iter()
            .map(|c| format!("<{tag}>{}</{tag}>", escape(c)))
            .collect::<String>()
    };
    let body: String = table
        .rows
        .iter()
        .map(|r| format!("<tr>{}</tr>", row(r, "td")))
        .collect();
    format!("<div class=\"scroll\"><table><thead><tr>{}</tr></thead><tbody>{body}</tbody></table></div>", row(&table.head, "th"))
}

fn csv(table: &Table) -> String {
    let line = |cells: &[String]| {
        let quoted: Vec<String> = cells
            .iter()
            .map(|c| {
                if c.contains([',', '"', '\n']) {
                    format!("\"{}\"", c.replace('"', "\"\""))
                } else {
                    c.clone()
                }
            })
            .collect();
        quoted.join(",") + "\n"
    };
    line(&table.head) + &table.rows.iter().map(|r| line(r)).collect::<String>()
}

fn file_name(section: &str, kind: &str, n: usize, title: &str) -> String {
    let words: String = title
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let words: Vec<&str> = words.split('-').filter(|w| !w.is_empty()).take(6).collect();
    format!("{section}-{kind}{n}-{}.csv", words.join("-"))
}

fn style() -> String {
    let mut out = String::from("a{color:var(--link)}:root{--link:#1b64be;--page:#f9f9f9;--card:#fff;--ink:#191919;--ink2:#666;--grid:#e7e7e7}\n");
    let mut dark = String::from(":root{--link:#84b9f3;--page:#0b0b0b;--card:#191919;--ink:#efefef;--ink2:#9c9c9c;--grid:#303030}\n");
    for (i, (light, night)) in COLOURS.iter().enumerate() {
        let rules =
            |c: &str| format!(".s{i}{{stroke:{c}}}.f{i},.b{i}{{fill:{c};background:{c}}}\n");
        out += &rules(light);
        dark += &rules(night);
    }
    out += "body{margin:0;padding:12px;background:var(--page);color:var(--ink);font:15px/1.5 system-ui,-apple-system,'Segoe UI',sans-serif}\n\
        main{max-width:900px;margin:0 auto}section{background:var(--card);border-radius:8px;padding:14px;margin:0 0 14px}\n\
        h1{font-size:22px}h2{font-size:19px;margin:0 0 6px}h3{font-size:15px;margin:18px 0 4px}p{margin:6px 0}.note,summary{color:var(--ink2)}\n\
        ul{padding-left:0;list-style:none}li{margin:6px 0}.tag{font-weight:600;margin-right:6px}\n\
        .scroll{overflow-x:auto}svg{width:100%;height:auto}svg text{fill:var(--ink2);font-size:12px}.phone{display:none}\n\
        .contents a{display:inline-block;margin:0 16px 2px 0}\n\
        .grid{stroke:var(--grid);stroke-width:1}polyline{fill:none;stroke-width:2;stroke-linejoin:round}.hit{fill:transparent}.hit:hover{fill:var(--ink2)}rect:hover{opacity:.7}\n\
        .legend span{display:inline-block;margin:0 12px 2px 0}.legend i{display:inline-block;width:12px;height:12px;border-radius:3px;margin-right:5px;vertical-align:-1px}\n\
        table{border-collapse:collapse;font-size:13px;font-variant-numeric:tabular-nums}th,td{border-bottom:1px solid var(--grid);padding:4px 8px;text-align:left;vertical-align:top;white-space:nowrap}\n\
        #change th,#change td{white-space:normal}\n\
        @media (max-width:600px){.desk{display:none}.phone{display:block}th,td{white-space:normal;padding:4px;font-size:12px}td:first-child{min-width:104px}}\n";
    out + "@media (prefers-color-scheme:dark){\n" + &dark + "}\n"
}

fn list<'a>(found: impl Iterator<Item = (Option<&'a Section>, &'a Finding)>) -> String {
    let mut out = String::from("<ul>");
    for (section, f) in found {
        let (_, name, mark) = WEIGHTS.iter().find(|w| w.0 == f.weight).expect("a weight");
        let at = section.map_or_else(String::new, |s| {
            format!(" <a href=\"#{}\">{}</a>", s.id, escape(&s.title))
        });
        let _ = write!(
            out,
            "<li><span class=\"tag\">{mark} {name}</span>{}{at}</li>",
            escape(&f.words)
        );
    }
    out + "</ul>"
}

/// One section of the page, with its CSVs.
fn section_into(page: &mut String, dir: &Path, s: &Section) -> io::Result<()> {
    let _ = write!(
        page,
        "<section id=\"{}\"><h2>{}</h2><p>{}</p>",
        s.id,
        escape(&s.title),
        escape(&s.lead)
    );
    *page += &list(s.findings.iter().map(|f| (None, f)));
    for (n, chart) in s.charts.iter().enumerate() {
        let numbers = numbers(chart);
        let file = file_name(s.id, "chart", n + 1, &chart.title);
        fs::write(dir.join(&file), csv(&numbers))?;
        let _ = write!(
            page,
            "<h3>{}</h3><p class=\"note\">{}</p>{}",
            escape(&chart.title),
            escape(&chart.note),
            draw(chart)
        );
        // The page shows a sample of the rows; the file has them all.
        let every = numbers.rows.len().div_ceil(HOVER).max(1);
        let few = Table {
            rows: numbers.rows.iter().step_by(every).cloned().collect(),
            ..numbers
        };
        let _ = write!(
            page,
            "<details><summary>The numbers (all of them in {file})</summary>{}</details>",
            html_table(&few)
        );
    }
    for (n, table) in s.tables.iter().enumerate() {
        fs::write(
            dir.join(file_name(s.id, "table", n + 1, &table.title)),
            csv(table),
        )?;
        // What changed can be hundreds of rows: the biggest show, the rest fold.
        if s.id == "change" && table.rows.len() > SHOWN_CHANGES {
            let part = |rows: &[Vec<String>]| {
                html_table(&Table {
                    title: String::new(),
                    head: table.head.clone(),
                    rows: rows.to_vec(),
                })
            };
            let (top, rest) = table.rows.split_at(SHOWN_CHANGES);
            let _ = write!(
                page,
                "<h3>{}</h3>{}<details><summary>The other {} changes</summary>{}</details>",
                escape(&table.title),
                part(top),
                rest.len(),
                part(rest)
            );
        } else {
            let _ = write!(
                page,
                "<h3>{}</h3>{}",
                escape(&table.title),
                html_table(table)
            );
        }
    }
    *page += "</section>\n";
    Ok(())
}

/// What matters most for a player's fun, in order; the summary shows their
/// "Look"s first, a few of each, and folds everything else away.
const FUN: [(&str, &[&str]); 4] = [
    ("The first week", &["first-week"]),
    ("Something new to see", &["new-things", "affording"]),
    ("Stakes between friends", &["rich-and-new", "losing"]),
    ("Levels", &["levels"]),
];
const TOP_LOOKS: usize = 8;
const A_GROUP: usize = 2;

type Found<'a> = (&'a Section, &'a Finding);
type Group<'a> = (&'static str, Vec<Found<'a>>);

/// What the summary shows, grouped, and all the other "Look"s. The first week
/// is shown even when all is well: it is what the player asks about first.
fn ranked(sections: &[Section]) -> (Vec<Group<'_>>, Vec<Found<'_>>) {
    let looks: Vec<Found> = found(sections, Weight::Look).collect();
    let mut shown = 0;
    let mut groups = Vec::new();
    for (name, ids) in FUN {
        let most = A_GROUP.min(TOP_LOOKS - shown);
        let mut mine: Vec<_> = ids
            .iter()
            .flat_map(|id| looks.iter().copied().filter(move |(s, _)| s.id == *id))
            .take(most)
            .collect();
        if mine.is_empty() && ids.contains(&"first-week") {
            mine = found(sections, Weight::Fine)
                .filter(|(s, _)| s.id == "first-week")
                .take(most)
                .collect();
        }
        shown += mine.len();
        if !mine.is_empty() {
            groups.push((name, mine));
        }
    }
    let rest = looks
        .into_iter()
        .filter(|(_, f)| {
            !groups
                .iter()
                .any(|g| g.1.iter().any(|x| std::ptr::eq(x.1, *f)))
        })
        .collect();
    (groups, rest)
}

/// The page and the CSVs, into `dir`.
pub fn write(dir: &Path, sections: &[Section]) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut page = format!("<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width,initial-scale=1\"><title>Banada economy report</title><style>\n{}</style></head><body><main>\n<h1>Banada: how a year of play goes</h1>\n", style());
    // What a change does comes before everything else.
    let (change, sections) = match sections.first() {
        Some(first) if first.id == "change" => (Some(first), &sections[1..]),
        _ => (None, sections),
    };
    if let Some(s) = change {
        section_into(&mut page, dir, s)?;
    }
    page += "<section><h2>In short</h2><p>Made-up friends played the game by its own rules and prices. <b>Broken</b> is something that must always hold and didn't. <b>Look</b> is something past a limit we chose, worth thinking about. <b>Fine</b> is as it should be.</p><p>";
    for (weight, name, mark) in WEIGHTS {
        let _ = write!(
            page,
            "<span class=\"tag\">{mark} {name}: {}</span> ",
            found(sections, weight).count()
        );
    }
    page += "</p>";
    if found(sections, Weight::Broken).next().is_some() {
        page += &list(found(sections, Weight::Broken).map(|(s, f)| (Some(s), f)));
    }
    let (groups, rest) = ranked(sections);
    page += "<p>What matters most for how fun it is:</p>";
    for (name, looks) in groups {
        let _ = write!(
            page,
            "<h3>{name}</h3>{}",
            list(looks.into_iter().map(|(s, f)| (Some(s), f)))
        );
    }
    if !rest.is_empty() {
        let _ = write!(
            page,
            "<details><summary>The other {} to look at</summary>{}</details>",
            rest.len(),
            list(rest.into_iter().map(|(s, f)| (Some(s), f)))
        );
    }
    page += "<p class=\"contents\">";
    for s in sections {
        let _ = write!(page, "<a href=\"#{}\">{}</a>", s.id, escape(&s.title));
    }
    page += "</p></section>\n";
    for s in sections {
        section_into(&mut page, dir, s)?;
    }
    page += "</main></body></html>\n";
    fs::write(dir.join("report.html"), page)
}

//! The key numbers of a run (`headline.csv`), and how they differ from an
//! earlier run's ("What this change does").

use std::{fs, path::Path};

use banada_core::shells::Shells;

use super::report::{Finding, Section, Table, Weight};

const FILE: &str = "headline.csv";

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Unit {
    /// A day number (or a count of days): changes read "3 later".
    Day,
    /// Anything else: changes read "+20%" or "3 times more".
    Amount,
}

#[derive(Clone, Debug)]
pub struct Number {
    /// The same from run to run.
    pub key: String,
    /// For a player to read.
    pub label: String,
    /// `None`: it didn't happen (or isn't a number).
    pub value: Option<f64>,
    pub text: String,
    pub unit: Unit,
}

impl Number {
    pub fn day(key: impl Into<String>, label: impl Into<String>, day: Option<u32>) -> Number {
        Number {
            key: key.into(),
            label: label.into(),
            value: day.map(f64::from),
            text: day.map_or_else(|| "not yet".to_owned(), |d| d.to_string()),
            unit: Unit::Day,
        }
    }

    pub fn shells(key: impl Into<String>, label: impl Into<String>, shells: Shells) -> Number {
        Number {
            key: key.into(),
            label: label.into(),
            value: Some(shells.roughly()),
            text: shells.short(),
            unit: Unit::Amount,
        }
    }

    pub fn amount(
        key: impl Into<String>,
        label: impl Into<String>,
        value: f64,
        text: impl Into<String>,
    ) -> Number {
        Number {
            key: key.into(),
            label: label.into(),
            value: Some(value),
            text: text.into(),
            unit: Unit::Amount,
        }
    }
}

/// A table cell: its leading number, if it starts with one.
pub fn from_cell(key: String, label: String, cell: &str) -> Number {
    let digits: String = cell
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect();
    Number {
        key,
        label,
        value: digits.parse().ok(),
        text: cell.to_owned(),
        unit: Unit::Amount,
    }
}

/// The numbers the group's sections show, read off their tables.
pub fn of_sections(sections: &[Section]) -> Vec<Number> {
    // (section, table title, which columns of each row; none: all but the first)
    const TAKEN: [(&str, &str, &[usize]); 4] = [
        ("losing", "How losing feels", &[]),
        (
            "rich-and-new",
            "A veteran's purse next to the newcomer's (the middle veteran)",
            &[],
        ),
        ("boards", "The village boards", &[]),
        (
            "pots",
            "Pots, per friend over 180 days (middle of the tries)",
            &[2, 5],
        ),
    ];
    let mut all = Vec::new();
    for (id, title, columns) in TAKEN {
        let Some(table) = sections
            .iter()
            .filter(|s| s.id == id)
            .flat_map(|s| &s.tables)
            .find(|t| t.title == title)
        else {
            continue;
        };
        for row in &table.rows {
            let every: Vec<usize> = (1..row.len()).collect();
            for &c in if columns.is_empty() {
                &every[..]
            } else {
                columns
            } {
                let key = format!("group.{id}.{}.{}", row[0], table.head[c]);
                let label = format!(
                    "{}: {} ({})",
                    row[0],
                    table.head[c].to_lowercase(),
                    title.split(" (").next().unwrap_or(title).to_lowercase()
                );
                all.push(from_cell(key, label, &row[c]));
            }
        }
    }
    all
}

fn quoted(cell: &str) -> String {
    if cell.contains([',', '"', '\n']) {
        format!("\"{}\"", cell.replace('"', "\"\""))
    } else {
        cell.to_owned()
    }
}

pub fn write(dir: &Path, numbers: &[Number]) -> std::io::Result<()> {
    fs::create_dir_all(dir)?;
    let mut out = String::from("key,label,value,value as text\n");
    for n in numbers {
        let value = n.value.map(|v| v.to_string()).unwrap_or_default();
        out += &([
            n.key.as_str(),
            n.label.as_str(),
            value.as_str(),
            n.text.as_str(),
        ]
        .map(quoted)
        .join(",")
            + "\n");
    }
    fs::write(dir.join(FILE), out)
}

/// One line of the file, unquoted.
fn cells(line: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let (mut inside, mut chars) = (false, line.chars().peekable());
    while let Some(c) = chars.next() {
        match c {
            '"' if inside && chars.peek() == Some(&'"') => all
                .last_mut()
                .expect("one")
                .push(chars.next().expect("seen")),
            '"' => inside = !inside,
            ',' if !inside => all.push(String::new()),
            c => all.last_mut().expect("one").push(c),
        }
    }
    all
}

pub fn read(dir: &Path) -> std::io::Result<Vec<Number>> {
    let text = fs::read_to_string(dir.join(FILE))?;
    let rows = text.lines().skip(1).map(cells).filter(|c| c.len() == 4);
    Ok(rows
        .map(|c| Number {
            key: c[0].clone(),
            label: c[1].clone(),
            value: c[2].parse().ok(),
            text: c[3].clone(),
            unit: Unit::Amount,
        })
        .collect())
}

/// How big a change is, to put the biggest first.
fn size(before: Option<f64>, after: Option<f64>) -> f64 {
    match (before, after) {
        (Some(a), Some(b)) if a > 0.0 && b > 0.0 => (b / a).ln().abs(),
        (Some(a), Some(b)) if a == b => 0.0,
        // From nothing to something, or the other way.
        _ => f64::MAX,
    }
}

fn change(before: &Number, after: &Number) -> String {
    match (before.value, after.value) {
        (None, Some(_)) => "now happens".into(),
        (Some(_), None) => "no longer happens".into(),
        (Some(a), Some(b)) if after.unit == Unit::Day => format!(
            "{:.0} {}",
            (b - a).abs(),
            if b > a { "later" } else { "sooner" }
        ),
        (Some(a), Some(b)) if a > 0.0 && b > 0.0 => match b / a {
            r if r >= 1e6 => "over a million times more".into(),
            r if r >= 100.0 => format!("{r:.0} times more"),
            r if r >= 2.0 => format!("{r:.1} times more"),
            r if r <= 1e-6 => "over a million times less".into(),
            r if r <= 0.5 => format!("{:.1} times less", 1.0 / r),
            r if (r - 1.0).abs() < 0.0005 => "a hair".into(),
            r => format!("{:+.1}%", (r - 1.0) * 100.0),
        },
        _ => "changed".into(),
    }
}

/// The "What this change does" part: what differs, biggest first.
pub fn compare(before: &[Number], after: &[Number]) -> Section {
    let mut changed: Vec<(f64, &Number, &Number)> = after
        .iter()
        .filter_map(|a| before.iter().find(|b| b.key == a.key).map(|b| (b, a)))
        .filter(|(b, a)| b.value != a.value || b.text != a.text)
        .map(|(b, a)| (size(b.value, a.value), b, a))
        .collect();
    changed.sort_by(|x, y| y.0.total_cmp(&x.0));
    let only = after
        .iter()
        .filter(|a| !before.iter().any(|b| b.key == a.key))
        .count()
        + before
            .iter()
            .filter(|b| !after.iter().any(|a| a.key == b.key))
            .count();
    let mut lead = format!("Next to the earlier run: {} of {} numbers changed, the biggest first. The rest are the same and left out.", changed.len(), after.len());
    if only > 0 {
        lead += &format!(" {only} numbers are in only one of the two runs.");
    }
    let rows = changed
        .iter()
        .map(|(_, b, a)| {
            vec![
                a.label.clone(),
                b.text.clone(),
                a.text.clone(),
                change(b, a),
            ]
        })
        .collect();
    let findings = if changed.is_empty() {
        vec![Finding {
            weight: Weight::Fine,
            words: "Nothing changed.".into(),
        }]
    } else {
        vec![]
    };
    Section {
        id: "change",
        title: "What this change does".into(),
        lead,
        findings,
        charts: vec![],
        tables: vec![Table {
            title: "Before and after".into(),
            head: ["What", "Before", "After", "Change"]
                .map(String::from)
                .to_vec(),
            rows,
        }],
    }
}

#[test]
fn a_change_reads_back_and_shows() {
    let dir = std::env::temp_dir().join(format!("banada-headline-{}", std::process::id()));
    let was = [
        Number::day("a", "A, \"quoted\"", Some(3)),
        Number::shells("b", "B", 100u32.into()),
        Number::day("c", "C", None),
        Number::day("d", "D", Some(1)),
    ];
    write(&dir, &was).expect("written");
    let before = read(&dir).expect("read");
    let _ = fs::remove_dir_all(&dir);
    assert_eq!(before[0].label, "A, \"quoted\"");
    let now = [
        Number::day("a", "A", Some(5)),
        Number::shells("b", "B", 400u32.into()),
        Number::day("c", "C", Some(2)),
        Number::day("d", "D", Some(1)),
    ];
    let rows = compare(&before, &now).tables.remove(0).rows;
    let changes: Vec<&str> = rows.iter().map(|r| r[3].as_str()).collect();
    assert_eq!(changes, ["now happens", "4.0 times more", "2 later"]);
}

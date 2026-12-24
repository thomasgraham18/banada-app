//! In-app notifications: shown in Activity and on Home, with an unread dot in
//! the navigation. Kept in memory only (they start fresh each launch).

/// How a notification is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Level {
    Info,
    Success,
    Error,
}

#[derive(Clone, Debug)]
pub struct Notification {
    pub level: Level,
    /// Short, e.g. "Installed example-game".
    pub title: String,
    /// One plain-English sentence with details (may be empty).
    pub body: String,
    /// Local time it arrived, "HH:MM".
    pub time: String,
    pub read: bool,
}

/// How many notifications are kept; older ones are dropped.
const KEEP: usize = 200;

#[derive(Default)]
pub struct Notifications {
    /// Oldest first.
    items: Vec<Notification>,
}

impl Notifications {
    pub fn push(&mut self, level: Level, title: impl Into<String>, body: impl Into<String>) {
        self.push_at(level, title, body, super::local_time_hm());
    }

    fn push_at(
        &mut self,
        level: Level,
        title: impl Into<String>,
        body: impl Into<String>,
        time: String,
    ) {
        self.items.push(Notification {
            level,
            title: title.into(),
            body: body.into(),
            time,
            read: false,
        });
        if self.items.len() > KEEP {
            let extra = self.items.len() - KEEP;
            self.items.drain(..extra);
        }
    }

    /// Newest first.
    pub fn newest_first(&self) -> impl Iterator<Item = &Notification> {
        self.items.iter().rev()
    }

    pub fn unread(&self) -> usize {
        self.items.iter().filter(|n| !n.read).count()
    }

    pub fn mark_all_read(&mut self) {
        for n in &mut self.items {
            n.read = true;
        }
    }

    pub fn clear(&mut self) {
        self.items.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unread_count_order_and_cap() {
        let mut n = Notifications::default();
        assert!(n.is_empty());
        n.push_at(Level::Success, "a", "", "10:00".into());
        n.push_at(Level::Error, "b", "why", "10:01".into());
        assert_eq!(n.unread(), 2);
        let titles: Vec<&str> = n.newest_first().map(|x| x.title.as_str()).collect();
        assert_eq!(titles, ["b", "a"]);
        n.mark_all_read();
        assert_eq!(n.unread(), 0);
        n.push_at(Level::Info, "c", "", "10:02".into());
        assert_eq!(n.unread(), 1);

        for i in 0..KEEP {
            n.push_at(Level::Info, format!("x{i}"), "", String::new());
        }
        assert_eq!(n.newest_first().count(), KEEP);
        assert_eq!(
            n.newest_first().last().unwrap().title,
            "x0",
            "oldest dropped"
        );
        n.clear();
        assert!(n.is_empty());
    }
}

//! The goal the group is raising, in words: how far, and who gave, in the
//! order they gave. Never how much. Home's village and the Snow Market say it.

use banada_core::village::GoalNews;

/// "12 of 30 shares".
pub fn count_words(news: &GoalNews) -> String {
    format!("{} of {} shares", news.given.min(news.needed), news.needed)
}

/// "Given by Sam, Jo".
pub fn names_words(news: &GoalNews) -> String {
    if news.names.is_empty() {
        "Nobody has given yet. Be the first.".to_owned()
    } else {
        format!("Given by {}", news.names.join(", "))
    }
}

/// How far it is, 0 to 1.
pub fn fraction(news: &GoalNews) -> f32 {
    (news.given.min(news.needed) as f32 / news.needed.max(1) as f32).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_how_far_and_who_and_never_more_than_it_takes() {
        let news = GoalNews {
            goal: "harbour".into(),
            given: 12,
            needed: 10,
            names: vec!["Sam".into(), "Jo".into()],
            mine: 1,
        };
        assert_eq!(count_words(&news), "10 of 10 shares");
        assert_eq!(names_words(&news), "Given by Sam, Jo");
        assert_eq!(fraction(&news), 1.0);
        assert_eq!(
            names_words(&GoalNews::default()),
            "Nobody has given yet. Be the first."
        );
        assert_eq!(fraction(&GoalNews::default()), 0.0);
    }
}

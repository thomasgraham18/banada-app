//! Every row of the plan's danger table that has to do with this PC.

use std::{path::PathBuf, sync::Mutex};

use banada_core::village::{GoalNews, Raised};

use super::*;

const ID: &str = "0123456789abcdef0123456789abcdef";

/// A made-up site: it answers from the front of `answers` and keeps what it
/// was asked.
#[derive(Default)]
struct Fake {
    asked: Mutex<Vec<Ask>>,
    answers: Mutex<Vec<Posted>>,
}

fn said(word: Word, taken: u32) -> Posted {
    Posted::Answer(
        200,
        serde_json::to_vec(&Reply {
            word,
            taken,
            village: None,
        })
        .unwrap(),
    )
}

fn open() -> Site {
    Site::Open {
        news: News::default(),
        at: Instant::now(),
    }
}

fn service(fake: &Arc<Fake>) -> Village {
    let fake = fake.clone();
    Village::with(Arc::new(move |ask| {
        fake.asked.lock().unwrap().push(ask.clone());
        let mut answers = fake.answers.lock().unwrap();
        assert!(!answers.is_empty(), "nothing more was expected");
        answers.remove(0)
    }))
}

struct Rig {
    dir: PathBuf,
    igloo: Option<Igloo>,
    fake: Arc<Fake>,
    village: Village,
    now: Instant,
}

impl Drop for Rig {
    fn drop(&mut self) {
        self.igloo = None;
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Rig {
    fn new(name: &str) -> Rig {
        let dir =
            std::env::temp_dir().join(format!("banada-village-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut igloo = Igloo::open(Some(dir.clone()), ID);
        igloo.update(|s| s.shells = 100u32.into());
        let fake = Arc::<Fake>::default();
        let mut village = service(&fake);
        village.site = open();
        Rig {
            dir,
            igloo: Some(igloo),
            village,
            fake,
            now: Instant::now(),
        }
    }

    fn igloo(&mut self) -> &mut Igloo {
        self.igloo.as_mut().unwrap()
    }

    fn save(&self) -> IglooSave {
        self.igloo.as_ref().unwrap().get().clone()
    }

    fn answers(&self, answers: impl IntoIterator<Item = Posted>) {
        self.fake.answers.lock().unwrap().extend(answers);
    }

    fn asked(&self) -> Vec<Ask> {
        self.fake.asked.lock().unwrap().clone()
    }

    fn click(&mut self, once: Once) -> bool {
        let igloo = self.igloo.as_mut().unwrap();
        self.village.use_it(igloo, once, false)
    }

    fn poll(&mut self) -> Polled {
        let (now, site) = (self.now, self.village.site.clone());
        self.village
            .poll_at(now, self.igloo.as_mut().unwrap(), &site, || {})
    }

    /// Poll until nothing is being saved or posted.
    fn run(&mut self) {
        let start = Instant::now();
        loop {
            self.poll();
            if self.village.flying.is_none() && self.village.fresh.is_none() {
                break;
            }
            assert!(start.elapsed().as_secs() < 5, "stuck");
            thread::sleep(Duration::from_millis(2));
        }
    }

    fn pass(&mut self, secs: u64) {
        self.now += Duration::from_secs(secs);
        self.run();
    }

    /// Banada closed and started again.
    fn restart(&mut self) {
        self.igloo = None;
        self.igloo = Some(Igloo::open(Some(self.dir.clone()), ID));
        self.village = service(&self.fake);
        self.village.site = open();
    }

    fn holds(&self) -> Option<u32> {
        self.save().village.pending.map(|p| p.held.up_to_u32())
    }
}

#[test]
fn a_yes_spends_the_hold_and_counts_the_use() {
    let mut rig = Rig::new("yes");
    rig.answers([said(Word::Ok, 40)]);
    assert!(rig.click(Once::Firework));
    assert_eq!(
        (rig.save().shells, rig.save().total(), rig.holds()),
        (60u32.into(), 100u32.into(), Some(40))
    );
    assert_eq!(
        rig.village.status(&rig.save(), false).unwrap(),
        "On the way…"
    );
    rig.run();
    assert_eq!(
        (rig.save().shells, rig.save().total(), rig.holds()),
        (60u32.into(), 60u32.into(), None)
    );
    assert_eq!(rig.save().today.used["firework"], 1);
    assert_eq!(
        rig.village.status(&rig.save(), false).unwrap(),
        Note::Done.words()
    );
    let asked = rig.asked();
    assert_eq!(
        (
            asked.len(),
            asked[0].void,
            asked[0].shells,
            asked[0].thing.as_str()
        ),
        (1, false, 40u32.into(), "firework")
    );
    assert!(banada_core::village::is_ask_id(&asked[0].id) && asked[0].ends_in >= 1);
}

#[test]
fn nothing_is_sent_before_the_hold_is_on_disk() {
    let mut rig = Rig::new("disk");
    rig.answers([said(Word::Ok, 40)]);
    assert!(rig.click(Once::Firework));
    let pending = rig.save().village.pending.unwrap();
    // The file as it is when the post goes out has the hold in it.
    let dir = rig.dir.clone();
    let id = pending.id.clone();
    rig.village.post = Arc::new(move |_| {
        assert!(std::fs::read_to_string(dir.join("igloo.json"))
            .unwrap()
            .contains(&id));
        said(Word::Ok, 40)
    });
    rig.run();
    assert_eq!(rig.holds(), None);
}

#[test]
fn what_cant_be_saved_is_never_sent() {
    // No folder to keep it in.
    let mut igloo = Igloo::open(None, ID);
    igloo.update(|s| s.shells = 100u32.into());
    let fake = Arc::<Fake>::default();
    let mut village = service(&fake);
    village.site = open();
    assert!(village.use_it(&mut igloo, Once::Cocoa, false));
    village.poll(&mut igloo, &open(), || {});
    assert_eq!(
        (igloo.get().shells, igloo.get().village.pending.as_ref()),
        (100u32.into(), None)
    );
    assert_eq!(
        village.status(igloo.get(), false).unwrap(),
        Note::CantSave.words()
    );
    assert!(fake.asked.lock().unwrap().is_empty());
}

#[test]
fn a_second_click_does_nothing() {
    let mut rig = Rig::new("double");
    rig.answers([said(Word::Ok, 20)]);
    assert!(rig.click(Once::Sparkler));
    assert!(!rig.click(Once::Sparkler) && !rig.click(Once::Firework));
    rig.run();
    assert_eq!((rig.asked().len(), rig.save().shells), (1, 80u32.into()));
}

#[test]
fn a_crash_before_sending_is_voided_at_the_next_start() {
    let mut rig = Rig::new("crash-before");
    assert!(rig.click(Once::Firework));
    rig.restart();
    rig.answers([said(Word::Void, 0)]);
    rig.run();
    assert!(rig.asked().is_empty(), "not at once");
    assert_eq!(
        rig.village.status(&rig.save(), false).unwrap(),
        "No answer yet. Your 40 shells are set aside until the site says whether they arrived."
    );
    rig.pass(5);
    assert!(rig.asked()[0].void);
    assert_eq!((rig.save().shells, rig.holds()), (100u32.into(), None));
    assert!(rig.save().today.used.is_empty());
    assert_eq!(
        rig.village.status(&rig.save(), false).unwrap(),
        Note::Back.words()
    );
}

#[test]
fn a_crash_after_a_yes_still_pays_once() {
    let mut rig = Rig::new("crash-after");
    assert!(rig.click(Once::Firework));
    // The site said yes, and Banada was gone before it could save that.
    rig.restart();
    rig.answers([said(Word::Ok, 40)]);
    rig.run();
    rig.pass(5);
    let asked = rig.asked();
    assert!(asked.len() == 1 && asked[0].void);
    assert_eq!(
        (
            rig.save().shells,
            rig.save().total(),
            rig.save().today.used["firework"]
        ),
        (60u32.into(), 60u32.into(), 1)
    );
}

#[test]
fn an_unclear_answer_is_asked_about_and_never_bought_again() {
    let mut rig = Rig::new("unsure");
    let unsure = [
        Posted::Unsure,
        Posted::Answer(500, vec![]),
        Posted::Answer(403, vec![]),
        Posted::NotSent,
        Posted::Answer(200, b"<html>".to_vec()),
        Posted::Unsure,
    ];
    rig.answers(unsure);
    assert!(rig.click(Once::Firework));
    rig.run();
    // 5 s, 30 s, 60 s, then every 5 minutes; a 4xx to a void keeps the hold.
    for (i, wait) in [5, 30, 60, 300, 300].into_iter().enumerate() {
        rig.pass(wait - 1);
        assert_eq!(rig.asked().len(), i + 1, "too soon at {i}");
        rig.pass(1);
        assert_eq!(rig.asked().len(), i + 2);
        assert_eq!(rig.holds(), Some(40));
    }
    let asked = rig.asked();
    assert!(!asked[0].void && asked[1..].iter().all(|a| a.void && a.id == asked[0].id));
    rig.answers([said(Word::Ok, 40)]);
    rig.pass(300);
    assert_eq!((rig.save().shells, rig.holds()), (60u32.into(), None));
}

#[test]
fn what_the_site_cant_have_seen_comes_back_at_once() {
    for posted in [
        Posted::NotSent,
        Posted::Answer(401, vec![]),
        Posted::Answer(404, vec![]),
        Posted::Answer(413, vec![]),
        Posted::Answer(429, vec![]),
        Posted::Answer(530, vec![]),
    ] {
        let mut rig = Rig::new("refused");
        rig.answers([posted.clone()]);
        assert!(rig.click(Once::Cocoa));
        rig.run();
        assert_eq!(
            (rig.save().shells, rig.holds()),
            (100u32.into(), None),
            "{posted:?}"
        );
        assert_eq!(rig.village.status(&rig.save(), false).unwrap(), SITE_OFF);
    }
}

#[test]
fn a_refusal_in_words_returns_the_shells() {
    for (word, note) in [
        (Word::Already, Note::Already),
        (Word::No, Note::No),
        (Word::Void, Note::Back),
    ] {
        let mut rig = Rig::new("words");
        rig.answers([said(word, 0)]);
        assert!(rig.click(Once::Cocoa));
        rig.run();
        assert_eq!(
            (
                rig.save().shells,
                rig.village.status(&rig.save(), false).unwrap()
            ),
            (100u32.into(), note.words().to_owned())
        );
    }
}

#[test]
fn a_post_that_panics_is_an_unclear_one() {
    let mut rig = Rig::new("panic");
    rig.village.post = Arc::new(|_| panic!("on purpose"));
    assert!(rig.click(Once::Firework));
    rig.run();
    assert_eq!(rig.holds(), Some(40));
    assert!(rig.village.next.is_some());
}

#[test]
fn a_wipe_of_everything_drops_the_hold_and_the_late_answer() {
    let mut rig = Rig::new("wipe");
    let (go, wait) = mpsc::channel::<()>();
    let wait = Mutex::new(wait);
    rig.village.post = Arc::new(move |_| {
        wait.lock().unwrap().recv().unwrap();
        said(Word::Ok, 40)
    });
    assert!(rig.click(Once::Firework));
    let start = Instant::now();
    while rig.village.flying.is_none() {
        rig.poll();
        assert!(start.elapsed().as_secs() < 5);
    }
    rig.igloo().wipe(true);
    go.send(()).unwrap();
    while rig.village.flying.is_some() {
        rig.poll();
        assert!(start.elapsed().as_secs() < 5);
    }
    assert_eq!(
        (rig.save().shells, rig.holds(), rig.save().today.used.len()),
        (0u32.into(), None, 0)
    );
}

#[test]
fn the_owners_exact_purse_leaves_nothing_to_come_back() {
    let mut rig = Rig::new("edit");
    rig.answers([said(Word::Void, 0)]);
    assert!(rig.click(Once::Firework));
    let exact = banada_core::buddy::Purse {
        shells: 7u32.into(),
        ..Default::default()
    };
    let edit = banada_core::buddy::Edit {
        purse: Some(exact),
        ..Default::default()
    };
    let gift = banada_core::buddy::Gift {
        id: "g1".into(),
        edit: Some(edit),
        ..Default::default()
    };
    rig.igloo().update(|s| crate::games::gift::apply(s, &gift));
    rig.run();
    assert_eq!(
        (rig.save().shells, rig.save().total(), rig.holds()),
        (7u32.into(), 7u32.into(), None)
    );
}

#[test]
fn only_what_can_be_bought_can_be_pressed() {
    let mut rig = Rig::new("can");
    let save = rig.save();
    for (site, words) in [
        (Site::Old, OLD_SITE),
        (Site::Off, SITE_OFF),
        (Site::Closed, SITE_OFF),
        (Site::Unknown, "Waiting for the site."),
    ] {
        rig.village.site = site;
        assert!(!rig.village.can_use(&save, Once::Sparkler, false));
        assert_eq!(rig.village.status(&save, false).unwrap(), words);
    }
    rig.village.site = open();
    assert!(
        rig.village.can_use(&save, Once::Sparkler, false)
            && rig.village.status(&save, false).is_none()
    );
    assert!(!rig.village.can_use(&save, Once::Sparkler, true));
    assert_eq!(rig.village.status(&save, true).unwrap(), APPEARING_OFFLINE);
    // The lower of this PC's count and the site's.
    let news = News {
        left: [("sparkler".to_owned(), 2), ("cocoa".to_owned(), 0)].into(),
        ..News::default()
    };
    rig.village.site = Site::of(Some(news));
    assert_eq!(
        (
            rig.village.left_today(&save, Once::Sparkler),
            rig.village.left_today(&save, Once::Cocoa),
            rig.village.left_today(&save, Once::Firework)
        ),
        (2, 0, 3)
    );
    assert!(!rig.click(Once::Cocoa));
}

#[test]
fn each_firework_plays_once_while_it_is_fresh() {
    let mut village = service(&Arc::default());
    let out = |id: &str| Out {
        id: id.into(),
        thing: Once::Firework,
        by: "sam".into(),
        left: 120,
    };
    let site = Site::of(Some(News {
        out: vec![out("a"), out("b")],
        ..News::default()
    }));
    let start = Instant::now();
    village.hear(&site, start);
    // Not on Do Not Disturb, or anywhere Home isn't.
    assert_eq!(village.burst_at(start, false), None);
    let first = village
        .burst_at(start + Duration::from_secs(1), true)
        .unwrap();
    assert_eq!((first.by.as_str(), first.since), ("sam", 0.0));
    assert!(
        village
            .burst_at(start + Duration::from_secs(5), true)
            .unwrap()
            .since
            > 3.0
    );
    // Then the other, then nothing.
    assert_eq!(
        village
            .burst_at(start + Duration::from_secs(8), true)
            .map(|b| b.since),
        Some(0.0)
    );
    assert_eq!(
        village.burst_at(start + Duration::from_secs(20), true),
        None
    );
    village.hear(
        &Site::of(Some(News {
            out: vec![out("c")],
            ..News::default()
        })),
        start,
    );
    assert_eq!(
        village.burst_at(start + Duration::from_secs(61), true),
        None,
        "a minute old"
    );
}

fn pots(word: &str, put: u32, built: &[Project]) -> Site {
    let pots = [(
        word.to_owned(),
        Pot {
            put,
            names: vec!["Sam".into()],
        },
    )]
    .into();
    Site::of(Some(News {
        pots,
        built: built.to_vec(),
        ..News::default()
    }))
}

impl Rig {
    fn chip(&mut self, project: Project, shells: u32) -> bool {
        let igloo = self.igloo.as_mut().unwrap();
        self.village.chip(igloo, project, shells)
    }

    fn says(&self, project: Project) -> Option<String> {
        self.village.chip_status(&self.save(), project)
    }
}

#[test]
fn a_chip_is_held_sent_and_spent() {
    let mut rig = Rig::new("chip");
    rig.answers([said(Word::Ok, 50)]);
    assert!(rig.chip(Project::Bell, 50));
    assert_eq!(
        (rig.save().shells, rig.save().total(), rig.holds()),
        (50u32.into(), 100u32.into(), Some(50))
    );
    assert_eq!(rig.says(Project::Bell).unwrap(), "On the way…");
    assert_eq!(rig.says(Project::Walrus).unwrap(), ONE_AT_A_TIME);
    assert!(
        !rig.chip(Project::Walrus, 10) && !rig.click(Once::Sparkler),
        "one at a time"
    );
    rig.run();
    let asked = rig.asked();
    assert_eq!(
        (
            asked.len(),
            asked[0].act,
            asked[0].thing.as_str(),
            asked[0].shells,
            asked[0].void
        ),
        (1, Act::Chip, "bell", 50u32.into(), false)
    );
    assert_eq!(
        (rig.save().shells, rig.save().total(), rig.holds()),
        (50u32.into(), 50u32.into(), None)
    );
    assert!(rig.save().today.used.is_empty());
    assert_eq!(rig.says(Project::Bell).unwrap(), Note::Chipped.words());
    assert_eq!(
        (
            rig.says(Project::Walrus),
            rig.village.status(&rig.save(), false)
        ),
        (None, None),
        "it is said on its card only"
    );
}

#[test]
fn what_the_pot_had_no_room_for_comes_back() {
    for (word, taken, shells, note) in [
        (Word::Ok, 30, 70u32, Note::Topped),
        (Word::Full, 0, 100, Note::Full),
        (Word::No, 0, 100, Note::No),
    ] {
        let mut rig = Rig::new("chip-over");
        rig.answers([said(word, taken)]);
        assert!(rig.chip(Project::Bell, 100));
        rig.run();
        assert_eq!(
            (rig.save().shells, rig.save().total(), rig.holds()),
            (shells.into(), shells.into(), None)
        );
        assert_eq!(rig.says(Project::Bell).unwrap(), note.words());
    }
}

#[test]
fn an_unsure_chip_is_voided_and_returns_or_settles() {
    for (answer, shells, note) in [
        (said(Word::Void, 0), 100u32, Note::Back),
        (said(Word::Ok, 50), 50, Note::Chipped),
        (said(Word::Ok, 20), 80, Note::Topped),
    ] {
        let mut rig = Rig::new("chip-unsure");
        rig.answers([Posted::Unsure, answer]);
        assert!(rig.chip(Project::Bell, 50));
        rig.run();
        assert_eq!(
            rig.says(Project::Bell).unwrap(),
            "No answer yet. Your 50 shells are set aside until the site says whether they arrived."
        );
        rig.pass(5);
        let asked = rig.asked();
        assert!(
            asked.len() == 2
                && asked[1].void
                && asked[1].id == asked[0].id
                && asked[1].act == Act::Chip
        );
        assert_eq!((rig.save().shells, rig.holds()), (shells.into(), None));
        assert_eq!(rig.says(Project::Bell).unwrap(), note.words());
    }
}

#[test]
fn a_crash_after_a_yes_to_a_chip_still_pays_once() {
    let mut rig = Rig::new("chip-crash");
    assert!(rig.chip(Project::Bell, 50));
    // The site said yes, and Banada was gone before it could save that.
    rig.restart();
    assert_eq!(rig.holds(), Some(50));
    rig.answers([said(Word::Ok, 50)]);
    rig.run();
    rig.pass(5);
    let asked = rig.asked();
    assert!(asked.len() == 1 && asked[0].void && asked[0].act == Act::Chip);
    assert_eq!(
        (rig.save().shells, rig.save().total(), rig.holds()),
        (50u32.into(), 50u32.into(), None)
    );
}

#[test]
fn only_a_pot_that_can_take_it_can_be_chipped_into() {
    let mut rig = Rig::new("chip-can");
    let save = rig.save();
    for site in [Site::Old, Site::Off, Site::Closed, Site::Unknown] {
        rig.village.site = site;
        assert!(
            !rig.village.can_chip(&save, Project::Bell, 10)
                && rig.village.pot(Project::Bell).is_none()
        );
        assert!(rig.village.closed_words().is_some());
    }
    rig.village.site = open();
    assert!(
        rig.village.can_chip(&save, Project::Bell, 100)
            && !rig.village.can_chip(&save, Project::Bell, 101)
    );
    rig.village.site = pots("bell", 3000, &[]);
    assert!(!rig.village.can_chip(&save, Project::Bell, 10), "full");
}

#[test]
fn what_the_site_says_is_built_stays_and_the_wishing_hole_takes_a_toss() {
    let mut rig = Rig::new("built");
    assert_eq!(rig.igloo().update(|s| rules::wish(s, 1)), None, "not built");
    rig.village.site = pots("wish", 1500, &[Project::Wish]);
    rig.run();
    assert_eq!(rig.save().village.built, [Project::Wish]);
    // A site that is off, or forgot, takes nothing away.
    rig.village.site = Site::Off;
    rig.run();
    rig.village.site = open();
    rig.run();
    assert_eq!(rig.save().village.built, [Project::Wish]);
    assert!(rig.igloo().update(|s| rules::wish(s, 1)).is_some());
    assert_eq!(
        rig.igloo().update(|s| rules::wish(s, 2)),
        None,
        "once a day"
    );
    assert_eq!(rig.save().shells, 95);
    // A wipe of everything keeps what was built.
    rig.igloo().wipe(true);
    assert_eq!(rig.save().village.built, [Project::Wish]);
    assert!(rig.asked().is_empty(), "the toss is this PC's own");
}

#[test]
fn a_void_that_is_turned_away_says_to_sign_in_and_keeps_the_hold() {
    let mut rig = Rig::new("shut-out");
    rig.answers([
        Posted::Unsure,
        Posted::Answer(401, Vec::new()),
        Posted::NotSent,
        Posted::Answer(403, Vec::new()),
        said(Word::Void, 0),
    ]);
    assert!(rig.click(Once::Firework));
    rig.run();
    let says = |rig: &Rig| rig.village.status(&rig.save(), false).unwrap();
    let shut = "Sign in again to settle this. Your 40 shells are set aside.";
    assert!(says(&rig).starts_with("No answer yet."));
    for secs in [5, 30, 60] {
        rig.pass(secs);
        assert_eq!((says(&rig).as_str(), rig.holds()), (shut, Some(40)));
    }
    rig.pass(300);
    assert_eq!(
        (rig.holds(), rig.save().shells, says(&rig).as_str()),
        (None, 100u32.into(), Note::Back.words())
    );
}

fn raising(goal: &str, mine: u8) -> Site {
    let news = GoalNews {
        goal: goal.into(),
        given: 3,
        needed: 30,
        names: vec!["Sam".into()],
        mine,
    };
    Site::Open {
        news: News {
            goal: Some(news),
            ..News::default()
        },
        at: Instant::now(),
    }
}

fn share(rig: &mut Rig) -> bool {
    let igloo = rig.igloo.as_mut().unwrap();
    rig.village.share(igloo)
}

#[test]
fn a_share_spends_the_whole_price_or_none_of_it() {
    for (word, taken, shells, note) in [
        (Word::Ok, 1, 400u32, Note::Shared),
        (Word::Already, 0, 500, Note::AllGiven),
        (Word::Full, 0, 500, Note::Stands),
        (Word::No, 0, 500, Note::No),
    ] {
        let mut rig = Rig::new("share");
        rig.igloo().update(|s| s.shells = 500u32.into());
        rig.village.site = raising("lighthouse", 0);
        rig.answers([said(word, taken)]);
        assert!(share(&mut rig));
        // No village yet: the least a share costs.
        assert_eq!(
            (rig.save().shells, rig.save().total(), rig.holds()),
            (400u32.into(), 500u32.into(), Some(100))
        );
        assert!(!share(&mut rig), "one at a time");
        rig.run();
        assert_eq!(
            (rig.asked()[0].act, rig.asked()[0].thing.as_str()),
            (Act::Share, "lighthouse")
        );
        assert_eq!(
            (rig.save().shells, rig.save().total(), rig.holds()),
            (shells.into(), shells.into(), None)
        );
        assert_eq!(rig.village.share_status(&rig.save()).unwrap(), note.words());
    }
}

#[test]
fn an_unsure_share_is_voided_and_returns_or_settles() {
    for (answer, shells) in [(said(Word::Void, 0), 500u32), (said(Word::Ok, 1), 400)] {
        let mut rig = Rig::new("share-unsure");
        rig.igloo().update(|s| s.shells = 500u32.into());
        rig.village.site = raising("lighthouse", 0);
        rig.answers([Posted::Unsure, answer]);
        assert!(share(&mut rig));
        rig.run();
        // Banada closed and opened again while it was still unsettled.
        rig.restart();
        rig.run();
        rig.pass(5);
        let asked = rig.asked();
        assert!(
            asked.len() == 2
                && asked[1].void
                && asked[1].id == asked[0].id
                && asked[1].act == Act::Share
        );
        assert_eq!((rig.save().shells, rig.holds()), (shells.into(), None));
    }
}

#[test]
fn a_share_needs_a_goal_the_shells_and_one_of_the_ten_left() {
    let mut rig = Rig::new("share-can");
    rig.village.site = raising("lighthouse", 0);
    assert!(rig.village.can_share(&rig.save(), 100u32.into()));
    assert!(!rig.village.can_share(&rig.save(), 101u32.into()));
    for site in [
        open(),
        Site::Old,
        Site::Closed,
        raising("moat", 0),
        raising("lighthouse", 10),
    ] {
        rig.village.site = site;
        assert!(!rig.village.can_share(&rig.save(), 100u32.into()));
        assert!(!share(&mut rig));
    }
    assert_eq!(rig.save().shells, 100);
}

#[test]
fn what_stands_and_who_keeps_it_stays_known() {
    let mut rig = Rig::new("raised");
    let raised = vec![
        Raised {
            goal: "lighthouse".into(),
            mine: true,
        },
        Raised {
            goal: "harbour".into(),
            mine: false,
        },
        Raised {
            goal: "moat".into(),
            mine: true,
        },
    ];
    rig.village.site = Site::Open {
        news: News {
            raised,
            ..News::default()
        },
        at: Instant::now(),
    };
    rig.poll();
    rig.restart();
    assert_eq!(rig.save().village.raised, [Goal::Lighthouse, Goal::Harbour]);
    assert_eq!(rig.save().village.keepsakes, [Goal::Lighthouse]);
}

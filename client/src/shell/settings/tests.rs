use std::sync::Arc;

use super::*;
use crate::shell::credits::Read;
use crate::services::{account::somebody, notify::Notifications, settings::SettingsStore, tasks::Tasks, updates::Status};

fn a_player() -> SettingsStore {
    let (mut settings, _) = SettingsStore::open(None);
    settings.update(|s| {
        s.install_id = "0123456789abcdef0123456789abcdef".into();
        s.buddy.name = "Bartholomew".into();
        let mut me = somebody("Maximiliana");
        me.approved = true;
        me.minecraft = Some(banada_core::account::MinecraftMe { name: Some("WWWWWWWWWWWWWWWW".into()), may_join: true });
        (s.account, s.sign_in_ready, s.desk_buddy, s.do_not_disturb) = (Some(me), true, true, false);
    });
    settings
}

struct Rig {
    settings: SettingsStore,
    state: State,
    updates: Updates,
    content: ContentChecks,
    report: ReportForm,
    account: Account,
}

impl Rig {
    fn new() -> Rig {
        Rig {
            settings: a_player(),
            state: State::default(),
            updates: Updates::default(),
            content: ContentChecks::default(),
            report: ReportForm::default(),
            account: Account::default(),
        }
    }

    fn fits(&mut self, name: &str) {
        let mut tasks = Tasks::new(Arc::new(|| {}));
        let mut notes = Notifications::default();
        let around = Around {
            winutil: Some(Page::Feature(0)),
            friend: Some("Maximiliana".into()),
            song: Some(("A rather long song title, the extended mix".into(), "Somebody and the Others".into())),
            pc_found: Some(3),
            ..Around::default()
        };
        crate::shell::sizes::fits(name, |ui| {
            let ctx = ui.ctx().clone();
            let mut cx = Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut self.settings, egui: &ctx, friends: &[] };
            show(ui, &mut cx, &mut self.state, &around, &mut self.updates, &mut self.content, &mut self.report, &mut self.account);
        });
    }
}

#[test]
fn every_section_fits() {
    let mut rig = Rig::new();
    for tab in Tab::ALL {
        rig.state.open(tab);
        rig.fits(&format!("Settings, {tab:?}"));
        assert_eq!(rig.state.tab, tab);
    }
}

#[test]
fn the_search_fits() {
    let mut rig = Rig::new();
    for find in ["a", "zzzz"] {
        rig.state.find = find.into();
        rig.fits(&format!("Settings, searching {find}"));
    }
}

/// Each question by itself: the page under one can't be scrolled.
#[test]
fn the_questions_fit() {
    let mut rig = Rig::new();
    let mut tasks = Tasks::new(Arc::new(|| {}));
    let mut notes = Notifications::default();
    for ask in [Ask::Useful, Ask::SignOut, Ask::Sent, Ask::WithNote, Ask::Licence(Read::Font(2)), Ask::Licence(Read::All)] {
        rig.state.ask = Some(ask);
        crate::shell::sizes::fits(&format!("Settings, asking {ask:?}"), |ui| {
            let ctx = ui.ctx().clone();
            let mut cx = Cx { tasks: &mut tasks, notes: &mut notes, settings: &mut rig.settings, egui: &ctx, friends: &[] };
            asks(ui, &mut cx, &mut rig.state, &mut rig.account, &rig.content);
        });
        assert_eq!(rig.state.ask, Some(ask));
    }
}

#[test]
fn a_new_banada_and_nobody_signed_in_fit() {
    let mut rig = Rig::new();
    rig.updates.pretend(Status::Available(banada_core::update::Release {
        schema_version: 1,
        version: "10.71.0".into(),
        notes: "- A signpost to find your way around\n- New looks for Settings, Movies and Files, with a long line to wrap".into(),
        installer: release_file(),
        portable: release_file(),
    }));
    rig.state.open(Tab::Updates);
    rig.fits("Settings, a new Banada");
    rig.settings.update(|s| (s.account, s.buddy.name, s.just_useful) = (None, String::new(), false));
    for tab in [Tab::Open, Tab::Friends, Tab::Help] {
        rig.state.open(tab);
        rig.fits(&format!("Settings without a buddy, {tab:?}"));
    }
}

fn release_file() -> banada_core::update::ReleaseFile {
    banada_core::update::ReleaseFile { file: "banada.exe".into(), sha256: banada_core::manifest::Sha256::of_bytes(b"banada"), size: 1 }
}

/// The search finds things by what people would type.
#[test]
fn found_by_everyday_words() {
    let settings = a_player();
    let facts = Facts { owner: None, content_line: String::new(), app_line: String::new(), checked: None };
    let list = options::all(settings.get(), &facts);
    for (word, title) in [("dark", "Theme"), ("zoom", "How big everything is"), ("mute", "Do Not Disturb"), ("fps", "Graphics"), ("startup", "Start on")] {
        assert!(list.iter().any(|o| o.title == title && o.found(word, o.tab.name("Bartholomew"))), "{word}");
    }
}

/// #292: the report card and Credits are found too, though they're no options.
#[test]
fn the_report_and_the_credits_are_found() {
    let found = |find: &str| -> Vec<Tab> { beside(find).into_iter().map(|b| b.0).collect() };
    assert_eq!(found("report"), [Tab::Help]);
    assert_eq!(found("bug"), [Tab::Help]);
    assert_eq!(found("credits"), [Tab::Credits]);
    assert!(found("volume").is_empty());
}

//! What a player can do that helps their buddy grow. A task that is one says
//! so with `Tasks::counts_as`; the shell counts it when it finished well.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Deed {
    /// A pack was installed, updated or downloaded (its id in the catalog).
    Brought(String),
    Tool(Tool),
    /// The game ran for this many minutes today.
    Played(u32),
    /// A slide in Snow Run.
    Slide,
    /// A few minutes in one of the buddy's games today.
    Together,
    /// A hand won at Igloo 21, at any of its tables.
    CardHand,
    /// A buddy went visiting, or one came over.
    Visit,
}

impl Deed {
    /// Its name in the list of what was done today.
    pub fn key(&self) -> String {
        match self {
            Deed::Brought(id) => format!("brought:{id}"),
            Deed::Tool(tool) => format!("tool:{}", tool.word()),
            Deed::Played(minutes) => format!("played:{minutes}"),
            Deed::Slide => "slide".to_owned(),
            Deed::Together => "together".to_owned(),
            Deed::CardHand => "card-hand".to_owned(),
            Deed::Visit => "visit".to_owned(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    CheckPc,
    Repair,
    Help,
    Send,
}

impl Tool {
    pub fn word(self) -> &'static str {
        match self {
            Tool::CheckPc => "check-pc",
            Tool::Repair => "repair",
            Tool::Help => "help",
            Tool::Send => "send",
        }
    }
}

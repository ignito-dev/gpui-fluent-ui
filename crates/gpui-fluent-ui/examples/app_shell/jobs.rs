//! The job board's sample data and its own icon.

use gpui_fluent_ui::component::BadgeColor;
use gpui_fluent_ui::*;

// The application's own icon. Draw it in one colour: an `Icon` paints the
// shape in the colour of the control it is in.
pub const WRENCH: &[u8] =
    br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none"
    stroke="black" stroke-width="1.4" stroke-linejoin="round"><path d="M13 2.5a4.5 4.5 0
    0 0-4.3 5.8L3 14a2.1 2.1 0 0 0 3 3l5.7-5.7A4.5 4.5 0 0 0 17.4 6l-2.9 2.9-3-.5-.5-3
    2.9-2.8a4.5 4.5 0 0 0-.9-.1Z"/></svg>"#;

/// The navigation's destinations and their page titles.
pub const PLACES: [(&str, &str); 5] = [
    ("waiting", "Waiting"),
    ("working", "In progress"),
    ("ready", "Ready"),
    ("road", "Road bikes"),
    ("city", "City bikes"),
];

pub struct Job {
    /// Never reused, so Undo cannot collide with another job.
    pub id: usize,
    /// `waiting`, `working` or `ready`.
    pub stage: &'static str,
    /// `road` or `city`.
    pub kind: &'static str,
    pub bike: SharedString,
    pub customer: SharedString,
    pub due: &'static str,
    pub work: SharedString,
}

impl Job {
    pub fn is_in(&self, place: &str) -> bool {
        self.stage == place || self.kind == place
    }

    pub fn stage_badge(&self) -> (&'static str, BadgeColor) {
        match self.stage {
            "waiting" => ("Waiting", BadgeColor::Informative),
            "working" => ("In progress", BadgeColor::Brand),
            _ => ("Ready", BadgeColor::Success),
        }
    }
}

#[rustfmt::skip]
pub fn sample_jobs() -> Vec<Job> {
    let job = |id, stage, kind, [bike, customer, due, work]: [&'static str; 4]| Job {
        id,
        stage,
        kind,
        bike: bike.into(),
        customer: customer.into(),
        due,
        work: work.into(),
    };
    vec![
        job(1, "working", "city", ["Cargo trike", "Amara Diallo", "today", "Brake bleed"]),
        job(2, "working", "road", ["Steel tourer", "Jonas Weber", "Friday", "Bottom bracket"]),
        job(3, "waiting", "city", ["Dutch roadster", "Femke Visser", "Friday", "Flat rear tyre"]),
        job(4, "ready", "road", ["Gravel bike", "Luis Ortega", "today", "Annual service"]),
    ]
}

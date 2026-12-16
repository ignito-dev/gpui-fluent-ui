use jiff::ToSpan;

use crate::{
    Date, ModelError, Priority, ProjectColour, ProjectDraft, Status, TaskDraft, Workspace,
};

use Priority::{High, Low, Medium, Urgent};
use Stage::{Blocked, Done, InProgress, NotStarted};

impl Workspace {
    /// Builds a fictional team's demonstration workspace relative to the supplied calendar date.
    ///
    /// The same date produces the same records and identifiers. Default preferences are used.
    ///
    /// The five projects are at five different stages, as a team's are: one is all but
    /// finished, one well under way, one about a third done, one early and behind, and one
    /// only just begun. The work is spread over the eight people as unevenly as the stages are.
    pub fn sample(today: Date) -> Result<Self, ModelError> {
        let day = |offset: i16| today.saturating_add(i64::from(offset).days());
        let mut workspace = Self::new();
        let document = workspace.document_mut();
        let people = PEOPLE
            .into_iter()
            .map(|name| document.add_person(name))
            .collect::<Result<Vec<_>, _>>()?;
        document.set_active_person(Some(people[NORA]))?;

        let tags = [
            "Bookings",
            "Budget",
            "Comms",
            "Design",
            "Equipment",
            "Facilities",
            "Health and safety",
            "Materials",
            "People",
            "Research",
            "Suppliers",
            "Volunteers",
        ]
        .into_iter()
        .map(|name| document.add_tag(name))
        .collect::<Result<Vec<_>, _>>()?;

        for fixture in &PROJECTS {
            let mut project = ProjectDraft::new(fixture.name);
            project.description = fixture.description.to_owned();
            project.colour = fixture.colour;
            project.start_date = Some(day(fixture.start));
            project.due_date = Some(day(fixture.due));
            project
                .members
                .extend(fixture.members.iter().map(|&member| people[member]));
            let project = document.create_project(project)?;

            for (index, &(title, notes, tag, plan)) in fixture.tasks.iter().enumerate() {
                let (stage, priority, due, assignee, created) = plan;
                let mut task = TaskDraft::new(project, title);
                task.notes = notes.to_owned();
                task.priority = priority;
                task.due_date = due.map(day);
                task.assignee = assignee.map(|person| people[person]);
                task.tags.insert(tags[tag]);
                if index % 4 == 0 {
                    task.tags.insert(tags[(tag + 5) % tags.len()]);
                }
                let id = document.create_task(task, day(created))?;
                let (status, changed) = match stage {
                    NotStarted => (Status::NotStarted, 0),
                    InProgress => (Status::InProgress, 0),
                    Blocked => (Status::Blocked, 0),
                    Done(completed) => (Status::Done, completed),
                };
                document.set_task_status(id, status, day(changed))?;
                if index < 2 {
                    for (step, title) in fixture.checklists[index].iter().enumerate() {
                        let item = document.add_checklist_item(id, title)?;
                        document.set_checklist_item_done(
                            id,
                            item,
                            status == Status::Done || (status == Status::InProgress && step == 0),
                        )?;
                    }
                }
            }
        }
        Ok(workspace)
    }
}

/// The team, in the order its people are added. The first is the local account.
const PEOPLE: [&str; 8] = [
    "Nora Wrenwick",
    "Iona Mossvale",
    "Bryn Ashmere",
    "Mina Dovewell",
    "Kit Ferncombe",
    "Tari Alderwick",
    "Eden Flintmarsh",
    "Rafi Larkden",
];

// Each person's place in `PEOPLE`, by first name.
const NORA: usize = 0;
const IONA: usize = 1;
const BRYN: usize = 2;
const MINA: usize = 3;
const KIT: usize = 4;
const TARI: usize = 5;
const EDEN: usize = 6;
const RAFI: usize = 7;

/// How far a task has got. Every number of days in this file is counted from today, so a
/// negative one is in the past.
#[derive(Clone, Copy)]
enum Stage {
    NotStarted,
    InProgress,
    Blocked,
    /// Finished, on this day.
    Done(i16),
}

/// Where one task stands: how far it has got, its priority, the day it is due if it has
/// one, who has it if anyone does, and the day it was written down.
///
/// Finished work was due in the past and was finished within a few days of that day; a task
/// was written down on or after the day its project started; and whoever has a task is a
/// member of its project. `tests/sample.rs` holds the table to all three.
type Plan = (Stage, Priority, Option<i16>, Option<usize>, i16);

struct SampleProject {
    name: &'static str,
    description: &'static str,
    colour: ProjectColour,
    /// The days the project starts and is due.
    start: i16,
    due: i16,
    /// The people on it, by their place in `PEOPLE`.
    members: &'static [usize],
    /// Each task's title, its notes, the place of its tag, and its plan.
    tasks: [(&'static str, &'static str, usize, Plan); 14],
    checklists: [[&'static str; 3]; 2],
}

// Where the projects stand, tasks done of fourteen and tasks overdue:
//
// - Repair café pilot: 12, none. The session has been held; the follow-up is left.
// - Station garden: 5, 1. The groundwork is done and the planting is to come.
// - Tool library: 9, 2. Well under way, with a delivery holding one task up.
// - Open studio weekend: 3, 4. Three weeks out and behind.
// - Workshop fit-out: 1, none. Begun last week; a third of it has nobody on it yet.
const PROJECTS: [SampleProject; 5] = [
    SampleProject {
        name: "Repair café pilot",
        description: "Run a Saturday repair session in the community hall and work out what we need to make it monthly.",
        colour: ProjectColour::Teal,
        start: -49,
        due: 10,
        members: &[NORA, IONA, MINA, TARI],
        tasks: [
            (
                "Book the hall for the pilot",
                "Ask for access from 8.30 so we can lay out the tables before the first visitors arrive.",
                0,
                (Done(-44), High, Some(-42), Some(NORA), -49),
            ),
            (
                "Draft the repair intake form",
                "Leave space for the item’s rough age, its fault and whether the owner has brought a charger.",
                3,
                (Done(-36), Medium, Some(-35), Some(IONA), -48),
            ),
            (
                "Check the electrical testing kit",
                "The socket tester is in the blue case. Check its leads before putting it with the bench tools.",
                4,
                (Done(-28), High, Some(-28), Some(TARI), -45),
            ),
            (
                "Confirm sewing bench cover",
                "We need one more volunteer between noon and two. Ask whether the Friday group can help.",
                11,
                (Done(-19), Medium, Some(-21), Some(MINA), -40),
            ),
            (
                "Order spare fuses and plugs",
                "Compare the basket with what is left in the cupboard before placing the order.",
                10,
                (Done(-25), Medium, Some(-24), Some(TARI), -41),
            ),
            (
                "Print signs for the repair desks",
                "Use large lettering for the sewing, electrical and household desks. Keep the arrows separate.",
                2,
                (Done(-16), Low, Some(-16), Some(IONA), -38),
            ),
            (
                "Plan the visitor queue",
                "Keep the ramp and the fire exit clear when marking out where people should wait.",
                6,
                (Done(-18), High, Some(-17), Some(MINA), -36),
            ),
            (
                "Test the booking confirmation",
                "Check that the reply mentions spare parts and explains which items we cannot take.",
                0,
                (Done(-31), Medium, Some(-30), Some(NORA), -44),
            ),
            (
                "Map the tables and sockets",
                "Use the hall sketch and mark the sockets that are behind the stage curtain.",
                5,
                (Done(-22), Medium, Some(-20), Some(TARI), -37),
            ),
            (
                "Review the consumables budget",
                "Allow a little extra for zips and thread. The donated fabrics should cover patching.",
                1,
                (Done(-8), Low, Some(-9), Some(IONA), -30),
            ),
            (
                "Write the kettle station rota",
                "Put the busiest slot before lunch on the sheet and leave enough time to wash up.",
                8,
                (Done(-15), Low, Some(-15), Some(MINA), -33),
            ),
            (
                "Sort the donated hand tools",
                "Remove tools with loose handles and put the useful duplicates in one labelled tray.",
                4,
                (Done(-17), Medium, Some(-18), Some(TARI), -35),
            ),
            (
                "Send the post-event survey",
                "Ask visitors whether they learnt a repair they could try at home next time.",
                9,
                (InProgress, Medium, Some(1), Some(NORA), -13),
            ),
            (
                "Sketch a monthly repair calendar",
                "Check school holidays and the hall’s regular Saturday bookings first.",
                0,
                (NotStarted, Low, Some(8), Some(IONA), -12),
            ),
        ],
        checklists: [
            [
                "Check hall availability",
                "Confirm access and table hire",
                "File the booking confirmation",
            ],
            [
                "List intake questions",
                "Test the form on a broken lamp",
                "Print a proof",
            ],
        ],
    },
    SampleProject {
        name: "Station garden",
        description: "Bring two disused planters by the station entrance back into use with hardy plants and a simple watering rota.",
        colour: ProjectColour::Green,
        start: -26,
        due: 37,
        members: &[IONA, BRYN, KIT, EDEN],
        tasks: [
            (
                "Measure the platform planters",
                "Record the inside depth and the width at the narrow end. Photograph the drainage holes.",
                5,
                (Done(-22), Medium, Some(-21), Some(BRYN), -26),
            ),
            (
                "Agree the planting layout",
                "Leave a low strip nearest the crossing so the station team can see people approaching.",
                3,
                (Done(-13), High, Some(-14), Some(IONA), -25),
            ),
            (
                "Find a source for peat-free compost",
                "Check whether we can collect loose compost rather than buying single-use sacks.",
                10,
                (Done(-11), Medium, Some(-10), Some(KIT), -24),
            ),
            (
                "Price plants for the shady bed",
                "Ask for small pots of ferns and hardy geraniums. Include delivery in the comparison.",
                1,
                (InProgress, Medium, Some(1), Some(KIT), -20),
            ),
            (
                "Confirm the water tap key",
                "Check who can sign out the key and where it needs to be returned on Sundays.",
                5,
                (Blocked, High, Some(-3), Some(BRYN), -19),
            ),
            (
                "Draw a watering rota",
                "Ask for a named reserve for each weekend during the first month.",
                11,
                (NotStarted, Medium, Some(12), Some(EDEN), -15),
            ),
            (
                "Repair the loose planter edging",
                "Measure the missing strip before cutting the spare timber in the workshop.",
                7,
                (InProgress, Medium, Some(4), Some(BRYN), -14),
            ),
            (
                "Clear grit from the drainage holes",
                "Bring a small trowel and take the grit back to the yard in a bucket.",
                4,
                (Done(-6), Low, Some(-6), Some(KIT), -18),
            ),
            (
                "Write labels for the new planting",
                "Include the common name and one line about how the plant helps pollinators.",
                2,
                (NotStarted, Low, Some(20), Some(IONA), -10),
            ),
            (
                "Check the station work permit",
                "Confirm whether hand tools are covered and save a copy for the planting day.",
                6,
                (Done(-9), Urgent, Some(-8), Some(BRYN), -22),
            ),
            (
                "Arrange plant collection",
                "Bring trays to keep the pots upright. Confirm that the nursery can hold the order until Friday.",
                0,
                (Blocked, High, Some(9), Some(KIT), -9),
            ),
            (
                "Photograph the planters before digging",
                "Take one wide shot from the entrance and one close shot of each bed.",
                9,
                (NotStarted, Low, Some(0), Some(BRYN), -12),
            ),
            (
                "Prepare the handover sheet",
                "Record where spare compost is kept and who to contact if the tap is locked.",
                8,
                (NotStarted, Low, None, Some(BRYN), -5),
            ),
            (
                "Review how the plants have settled",
                "Make a note of any gaps after the first dry spell and mark what needs replacing.",
                9,
                (NotStarted, Low, Some(35), None, -5),
            ),
        ],
        checklists: [
            [
                "Measure the first planter",
                "Check the second planter’s depth",
                "Add dimensions to the sketch",
            ],
            [
                "Mark the shaded end",
                "Check sight lines from the crossing",
                "Share the planting sketch",
            ],
        ],
    },
    SampleProject {
        name: "Tool library",
        description: "Set up a small lending collection so neighbours can borrow tools for everyday jobs.",
        colour: ProjectColour::Blue,
        start: -44,
        due: 24,
        members: &[BRYN, MINA, KIT, TARI, RAFI],
        tasks: [
            (
                "Catalogue the first shelf of tools",
                "Record working condition, size and any parts that should come back with each tool.",
                4,
                (Done(-37), High, Some(-36), Some(RAFI), -44),
            ),
            (
                "Trial the returns checklist",
                "Use the drill and the socket set to check that the steps catch missing parts.",
                6,
                (Done(-27), Medium, Some(-27), Some(MINA), -42),
            ),
            (
                "Follow up on cabinet delivery",
                "Confirm whether the cabinet can go through the side door and who will sign for it.",
                10,
                (Blocked, High, Some(-5), Some(RAFI), -30),
            ),
            (
                "Compare replacement drill bits",
                "Start with the sizes that have gone missing from the donated sets.",
                1,
                (Done(-20), Low, Some(-19), Some(BRYN), -38),
            ),
            (
                "Decide the standard loan period",
                "Try a one-week loan and see whether the Friday return slot creates a backlog.",
                9,
                (Done(-30), Medium, Some(-31), Some(MINA), -43),
            ),
            (
                "Make shelf labels for the starter kits",
                "Use the catalogue numbers so volunteers can spot a kit in the wrong bay.",
                3,
                (InProgress, Medium, Some(3), Some(BRYN), -16),
            ),
            (
                "Check the lock on the returns cupboard",
                "Keep the spare key with the shift lead. Check that the latch closes without lifting the door.",
                5,
                (Done(-13), Medium, Some(-12), Some(RAFI), -28),
            ),
            (
                "Prepare the welcome desk script",
                "Explain how to extend a loan and what to do if a tool breaks during use.",
                2,
                (Done(-4), Low, Some(-7), Some(MINA), -25),
            ),
            (
                "Book the volunteer induction",
                "Allow twenty minutes at the end to practise taking a return and logging damage.",
                0,
                (Done(-24), High, Some(-23), Some(TARI), -40),
            ),
            (
                "Write the overdue reminder",
                "Keep the tone friendly and include the next two times someone can bring a tool back.",
                2,
                (NotStarted, Medium, Some(-1), Some(MINA), -15),
            ),
            (
                "Pack the weekend lending kits",
                "Add measuring tape and pencils to the decorating kits. Keep spare pencils at the desk.",
                7,
                (NotStarted, Medium, Some(6), Some(KIT), -11),
            ),
            (
                "Recruit a Saturday shift lead",
                "Find someone who can open the cupboard and handle the handover at lunchtime.",
                11,
                (Done(-14), High, Some(-15), Some(TARI), -35),
            ),
            (
                "Check insurance for power tools",
                "Keep the insurer’s reply with the lending conditions and flag any excluded tools.",
                6,
                (Done(-26), Urgent, Some(-25), Some(RAFI), -41),
            ),
            (
                "Schedule the first stock check",
                "Set aside enough time to count small accessories separately from the tools.",
                8,
                (NotStarted, Low, Some(18), None, -8),
            ),
        ],
        checklists: [
            [
                "Sort tools by type",
                "Check condition and accessories",
                "Record the catalogue numbers",
            ],
            [
                "Try a complete return",
                "Try a return with a missing part",
                "Update the volunteer instructions",
            ],
        ],
    },
    SampleProject {
        name: "Open studio weekend",
        description: "Welcome visitors to the shared workshop, with short demonstrations and space for makers to show work in progress.",
        colour: ProjectColour::Purple,
        start: -24,
        due: 19,
        members: &[NORA, BRYN, MINA, KIT],
        tasks: [
            (
                "Collect demonstration proposals",
                "Ask each maker for a short description, a running time and any noisy equipment they need.",
                8,
                (Done(-15), High, Some(-17), Some(MINA), -24),
            ),
            (
                "Draw the accessible visitor route",
                "Show the step-free entrance, quiet room and accessible toilet on the same handout.",
                3,
                (Done(-12), Medium, Some(-12), Some(NORA), -23),
            ),
            (
                "Chase the borrowed display boards",
                "Check the board sizes before promising wall space to anyone on the waiting list.",
                4,
                (Blocked, High, Some(-8), Some(KIT), -21),
            ),
            (
                "Agree stewarding for both mornings",
                "Put a steward at the courtyard gate during the first half hour of each day.",
                11,
                (InProgress, Urgent, Some(-4), Some(MINA), -20),
            ),
            (
                "Write the visitor listing",
                "Include opening times, the step-free route and a note that demonstrations have limited places.",
                2,
                (InProgress, High, Some(0), Some(NORA), -18),
            ),
            (
                "Review safe distances for demos",
                "Check clearances around the lathe and ask each demonstrator to mark their viewing line.",
                6,
                (NotStarted, High, Some(-2), Some(KIT), -17),
            ),
            (
                "Book folding chairs for the talks",
                "Ask for a few chairs with arms and keep one aisle clear at the back.",
                0,
                (NotStarted, Medium, Some(-6), Some(BRYN), -19),
            ),
            (
                "Plan the printed timetable",
                "Group repeat sessions together so visitors can find the next available slot.",
                3,
                (NotStarted, Medium, Some(5), Some(NORA), -14),
            ),
            (
                "Set a limit on print spending",
                "Get a quote for black and white handouts and allow for a second small print run.",
                1,
                (Done(-11), Medium, Some(-10), Some(MINA), -22),
            ),
            (
                "Confirm the evening lock-up",
                "Agree who will do the last walk through the courtyard and return the keys.",
                5,
                (InProgress, Medium, Some(8), Some(MINA), -12),
            ),
            (
                "Make name cards for the makers",
                "Check preferred names and spellings before printing. Keep a few blank cards at the desk.",
                7,
                (NotStarted, Low, Some(10), Some(MINA), -9),
            ),
            (
                "Test the projector in daylight",
                "Try the back row as well as the front. Move the screen if the side window washes it out.",
                4,
                (InProgress, Medium, Some(7), Some(KIT), -9),
            ),
            (
                "Draft the visitor feedback prompts",
                "Ask what people tried and which demonstration they would come back to see.",
                9,
                (NotStarted, Low, Some(13), Some(NORA), -7),
            ),
            (
                "Return the borrowed equipment",
                "Check all leads are back in their cases and mark each loan off with its owner.",
                10,
                (NotStarted, Low, Some(19), Some(MINA), -7),
            ),
        ],
        checklists: [
            [
                "Send the call for demonstrations",
                "Collect timing and equipment needs",
                "Confirm receipt with each maker",
            ],
            [
                "Walk the route with the floor plan",
                "Mark the step-free entrance",
                "Review the handout with stewards",
            ],
        ],
    },
    SampleProject {
        name: "Workshop fit-out",
        description: "Reorganise the shared workshop so materials are easier to find and new members can get started safely.",
        colour: ProjectColour::Amber,
        start: -6,
        due: 70,
        members: &[KIT, TARI, RAFI],
        tasks: [
            (
                "Map the current bench layout",
                "Mark the fixed sockets, extraction ducts and which benches have to stay where they are.",
                3,
                (Done(-2), High, Some(-2), Some(RAFI), -6),
            ),
            (
                "Inventory timber offcuts",
                "Keep lengths that can be used for small jigs and put unusable pieces in the scrap bin.",
                7,
                (InProgress, Medium, Some(3), Some(TARI), -6),
            ),
            (
                "Check clearances for the new benches",
                "Allow room to carry a sheet through the double doors without turning it upright.",
                6,
                (NotStarted, High, Some(6), Some(RAFI), -5),
            ),
            (
                "Follow up on the extraction quote",
                "Ask whether fitting and a spare filter are included before comparing prices.",
                10,
                (InProgress, High, Some(0), Some(RAFI), -5),
            ),
            (
                "Order brackets for the long shelves",
                "Use the measured stud spacing and check the rating for each pair of brackets.",
                10,
                (NotStarted, Medium, Some(14), Some(KIT), -4),
            ),
            (
                "Confirm where the first aid kit will go",
                "Pick a place people can reach from the main aisle without walking past machinery.",
                6,
                (NotStarted, Urgent, Some(4), Some(TARI), -4),
            ),
            (
                "Write new member orientation notes",
                "Cover the dust extractor, clean-up trolley and which tools need a separate induction.",
                2,
                (NotStarted, Low, Some(28), None, -3),
            ),
            (
                "Label the shared materials rack",
                "Separate free offcuts from stock reserved for classes and add the date to each label.",
                7,
                (NotStarted, Low, Some(21), Some(TARI), -3),
            ),
            (
                "Update the workshop spending sheet",
                "Put delivery and fixings on separate lines so the bench costs are easy to compare.",
                1,
                (NotStarted, Medium, Some(11), Some(RAFI), -3),
            ),
            (
                "Ask members about bench heights",
                "Offer a lower work surface and see what can be adapted from the benches we have.",
                9,
                (InProgress, Medium, Some(10), Some(KIT), -4),
            ),
            (
                "Arrange a tidy-up morning",
                "Book a skip collection and ask for two people to help move the heavy stock.",
                0,
                (NotStarted, Medium, Some(17), Some(RAFI), -2),
            ),
            (
                "Set aside a tray for damaged tools",
                "Add a short note so the person on duty knows what to check before returning a tool.",
                4,
                (NotStarted, Low, None, None, -2),
            ),
            (
                "Walk through the new layout with members",
                "Check that the high-use tools make sense where they are before fixing in the signs.",
                8,
                (NotStarted, Medium, Some(56), None, -1),
            ),
            (
                "Make a weekly maintenance rota",
                "Add a spot for initials beside the filter check, floor sweep and bin emptying.",
                11,
                (NotStarted, Low, None, None, -1),
            ),
        ],
        checklists: [
            [
                "Mark sockets and ducts",
                "Measure the main aisle",
                "File the plan by the entrance",
            ],
            [
                "Measure usable offcuts",
                "Separate stock for jigs",
                "Clear the scrap bin",
            ],
        ],
    },
];

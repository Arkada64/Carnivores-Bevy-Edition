//! Static content catalogue for the merged Carnivores 1 + 2 world.
//!
//! Everything here is transcribed from the original games' documentation so the
//! menus can present real data before the asset/import pipeline exists. Areas,
//! species and weapons that only appeared in one game keep their origin.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    Novice,
    Advanced,
    Expert,
}

impl Difficulty {
    pub fn label(self) -> &'static str {
        match self {
            Difficulty::Novice => "Novice",
            Difficulty::Advanced => "Advanced",
            Difficulty::Expert => "Expert",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Diet {
    Plants,
    Meat,
    Everything,
}

impl Diet {
    pub fn label(self) -> &'static str {
        match self {
            Diet::Plants => "Plants",
            Diet::Meat => "Meat",
            Diet::Everything => "Everything that moves",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Danger {
    Harmless,
    DangerousIfWounded,
    ExtremelyDangerous,
}

impl Danger {
    pub fn label(self) -> &'static str {
        match self {
            Danger::Harmless => "Not dangerous",
            Danger::DangerousIfWounded => "Dangerous if wounded",
            Danger::ExtremelyDangerous => "Extremely dangerous",
        }
    }
}

pub struct Area {
    pub name: &'static str,
    /// Which original game the area first appeared in.
    pub origin: &'static str,
    /// Only recorded where the original documentation states it.
    pub difficulty: Option<Difficulty>,
    pub blurb: &'static str,
}

pub struct Species {
    pub name: &'static str,
    pub origin: &'static str,
    pub diet: Diet,
    pub danger: Danger,
    /// `Mass` from the games' dinosaur tables, in tonnes: what the binoculars
    /// weigh when they settle on one. Zero for the two species only the first
    /// game carries, whose table has no figure here.
    pub mass: f32,
    /// Trophy points awarded by the game it was scored in.
    pub points: u32,
    pub blurb: &'static str,
}

/// How sharply a species sees, smells and hears. `SmellK`, `HearK` and `LookK`
/// from `DinoInfo` in the originals' `InitGameInfo`; the perception test
/// divides by them, so a bigger number means a sharper animal.
pub struct Senses {
    pub smell: f32,
    pub hear: f32,
    pub look: f32,
}

/// The senses table from `Game.cpp`. Species the later games added use the
/// values of the animal they behave most like, and the harmless ambients sit
/// close to the Parasaurolophus.
pub fn senses(species: usize) -> Senses {
    let (smell, hear, look) = match species {
        0 => (0.8, 1.0, 0.4),  // Parasaurolophus
        1 => (0.4, 0.8, 0.6),  // Pachycephalosaurus
        2 => (0.4, 0.8, 0.6),  // Ankylosaurus
        3 => (0.4, 0.8, 0.6),  // Stegosaurus
        4 => (1.0, 0.3, 0.5),  // Allosaurus
        5 => (0.6, 0.5, 0.4),  // Triceratops
        6 => (1.0, 0.5, 0.4),  // Velociraptor
        7 => (0.85, 0.8, 0.8), // Tyrannosaurus Rex
        _ => (0.7, 0.8, 0.5),  // the ambients
    };
    Senses {
        smell,
        hear,
        look,
    }
}

pub struct Weapon {
    pub name: &'static str,
    pub origin: &'static str,
    /// None where the original loadout data has not been imported yet.
    pub ammo: Option<u32>,
    pub blurb: &'static str,
}

impl Weapon {
    pub fn ammo_label(&self) -> String {
        match self.ammo {
            Some(rounds) => format!("{rounds} rounds"),
            None => "loadout data pending import".to_string(),
        }
    }
}

pub static AREAS: [Area; 16] = [
    Area {
        name: "The Woods of Turan Choks",
        origin: "Carnivores",
        difficulty: Some(Difficulty::Novice),
        blurb: "Hilly island woodland named for the captain who first charted FMM UV-32. Mild weather and wide sight lines make it the classic first hunt.",
    },
    Area {
        name: "Basmachee Rocks",
        origin: "Carnivores",
        difficulty: Some(Difficulty::Novice),
        blurb: "Desert ridges, mountains and lakes. High ground is a perch and a hiding place in equal measure.",
    },
    Area {
        name: "The Jungles of Gravitsappa",
        origin: "Carnivores",
        difficulty: Some(Difficulty::Novice),
        blurb: "Tropical jungle split by lava fissures, with ground mist that swallows anything past thirty metres.",
    },
    Area {
        name: "The Ancient Temple",
        origin: "Carnivores",
        difficulty: Some(Difficulty::Advanced),
        blurb: "A lone temple holds the only safe ground on an island covered in jungle and raptor sign.",
    },
    Area {
        name: "The Pyramids of Shmu-Hadron",
        origin: "Carnivores",
        difficulty: Some(Difficulty::Advanced),
        blurb: "Desert pyramids from a vanished culture. Predators climb them as easily as you do.",
    },
    Area {
        name: "The Great Lake",
        origin: "Carnivores",
        difficulty: Some(Difficulty::Expert),
        blurb: "A barren island ringed by impassable mountains, with a meteor crater lake at its centre.",
    },
    Area {
        name: "Delphaeus Hills",
        origin: "Carnivores 2",
        difficulty: None,
        blurb: "Rolling hills above an abandoned archaeology outpost. Terrain import pending.",
    },
    Area {
        name: "Fort Ciskin",
        origin: "Carnivores 2",
        difficulty: None,
        blurb: "Pine forest around a murky swamp. A ruined settlement and its Dinosaur Wall guard the south-east corner.",
    },
    Area {
        name: "Vengar Fjords",
        origin: "Carnivores 2",
        difficulty: None,
        blurb: "Cold fjords cut beneath a dormant volcano. Terrain import pending.",
    },
    Area {
        name: "Manya Jungle",
        origin: "Carnivores 2",
        difficulty: None,
        blurb: "Dense jungle nesting grounds behind a second Dinosaur Wall. Terrain import pending.",
    },
    Area {
        name: "Mount Ravan",
        origin: "Carnivores 2",
        difficulty: None,
        blurb: "The slopes of a volcano, hunted in the shadow of Mount Ravan.",
    },
    Area {
        name: "McRath Island",
        origin: "Carnivores: Ice Age",
        difficulty: None,
        blurb: "A cold, rocky island of frozen ground and open sight lines, where the wind carries scent for kilometres.",
    },
    Area {
        name: "Ravaren's Bridge",
        origin: "Carnivores: Ice Age",
        difficulty: None,
        blurb: "A frozen strait beneath a stone arch. Ice, cliffs and little cover make every crossing a gamble.",
    },
    Area {
        name: "Ring of Infernus",
        origin: "Carnivores: Ice Age",
        difficulty: None,
        blurb: "A ring of black volcanic rock around a frozen interior, still warm under the snow in places.",
    },
    Area {
        name: "Dry Nodus Lake",
        origin: "Carnivores: Ice Age",
        difficulty: None,
        blurb: "A drained lake bed ringed by low hills, its flats swept by wind and broken by old shorelines.",
    },
    Area {
        name: "The Giant's Boot",
        origin: "Carnivores: Ice Age",
        difficulty: None,
        blurb: "A towering stone landmark rising over snowfields and ravines, visible from most of the island.",
    },
];

/// The first entries of [`SPECIES`] are the huntable quarry; everything from
/// this index on is an ambient creature that lives on the island but is never
/// a target and never scores.
pub const HUNTABLE: usize = 11;

/// Index of the T-Rex in [`SPECIES`], which the originals spawn in a smaller
/// group than every other target.
pub const TYRANNOSAURUS_REX: usize = 10;

/// Ambient creature indices, matching the originals' character tables: the
/// three small creatures every Carnivores island carries, then the extra three
/// Carnivores 2 added.
pub const MOSCHOPS: usize = 11;
pub const GALLIMIMUS: usize = 12;
pub const DIMORPHODON: usize = 13;
pub const PTERANODON: usize = 14;
pub const DIMETRODON: usize = 15;
pub const BRACHIOSAURUS: usize = 16;

/// Whether a species is one of the fliers. Their models carry only wing beats,
/// a fall and a death, so they have nothing to stand or walk with.
pub fn is_flier(species: usize) -> bool {
    species == DIMORPHODON || species == PTERANODON
}

pub static SPECIES: [Species; 17] = [
    Species {
        name: "Parasaurolophus",
        origin: "Carnivores 1 + 2",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 1.5,
        points: 5,
        blurb: "A duck-billed plant eater with a long head crest. Skittish, fast, and always listening.",
    },
    Species {
        name: "Pachycephalosaurus",
        origin: "Carnivores",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 0.0,
        points: 6,
        blurb: "A herbivore that rams predators with a ten-inch dome of bone rimmed in knobby spikes.",
    },
    Species {
        name: "Ankylosaurus",
        origin: "Carnivores 2",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 0.8,
        points: 6,
        blurb: "A low, armour-plated herbivore with a tail club and a slow, deliberate gait.",
    },
    Species {
        name: "Stegosaurus",
        origin: "Carnivores 1 + 2",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 7.0,
        points: 7,
        blurb: "A bus-sized herbivore with two staggered rows of plates and a spiked tail.",
    },
    Species {
        name: "Chasmosaurus",
        origin: "Carnivores 2",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 3.0,
        points: 9,
        blurb: "A horned herbivore with a broad frill. Harmless until it is hurt, then it charges.",
    },
    Species {
        name: "Triceratops",
        origin: "Carnivores",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 0.0,
        points: 9,
        blurb: "An elephant-sized herbivore with three horns and a short temper when wounded.",
    },
    Species {
        name: "Allosaurus",
        origin: "Carnivores 1 + 2",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 0.5,
        points: 10,
        blurb: "A saw-jawed predator that will charge a hunter at close range rather than flee.",
    },
    Species {
        name: "Velociraptor",
        origin: "Carnivores 1 + 2",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 0.3,
        points: 12,
        blurb: "An agile pack hunter that opens prey with the sickle claw on each foot.",
    },
    Species {
        name: "Spinosaurus",
        origin: "Carnivores 2",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 0.3,
        points: 15,
        blurb: "A towering predator with a sail along its spine and jaws built for large game.",
    },
    Species {
        name: "Ceratosaurus",
        origin: "Carnivores 2",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 0.3,
        points: 18,
        blurb: "A horn-nosed theropod that hunts large dinosaurs and does not shy from gunfire.",
    },
    Species {
        name: "Tyrannosaurus Rex",
        origin: "Carnivores 1 + 2",
        diet: Diet::Everything,
        danger: Danger::ExtremelyDangerous,
        mass: 6.0,
        points: 24,
        blurb: "Two stories of bone-crushing jaws. Only an eye shot drops it cleanly; anything else just angers it.",
    },
    // ---- Ambients: island wildlife, never quarry --------------------------
    Species {
        name: "Moschops",
        origin: "Carnivores 1 + 2",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 0.15,
        points: 0,
        blurb: "A barrel-bodied plant eater that keeps its head down and its distance from anything with teeth.",
    },
    Species {
        name: "Gallimimus",
        origin: "Carnivores 1 + 2",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 0.1,
        points: 0,
        blurb: "A long-legged runner that lives in loose flocks and bolts at the first sign of a hunter.",
    },
    Species {
        name: "Dimorphodon",
        origin: "Carnivores 1 + 2",
        diet: Diet::Meat,
        danger: Danger::Harmless,
        mass: 0.05,
        points: 0,
        blurb: "A small pterosaur that circles high over the coast, well out of reach of anything on the ground.",
    },
    Species {
        name: "Pteranodon",
        origin: "Carnivores 2",
        diet: Diet::Meat,
        danger: Danger::Harmless,
        mass: 0.25,
        points: 0,
        blurb: "A broad-winged coastal glider. It never lands, and never comes close enough to matter.",
    },
    Species {
        name: "Dimetrodon",
        origin: "Carnivores 2",
        diet: Diet::Meat,
        danger: Danger::Harmless,
        mass: 0.22,
        points: 0,
        blurb: "A sail-backed low predator that hisses and shuffles away rather than fight.",
    },
    Species {
        name: "Brachiosaurus",
        origin: "Carnivores 2",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 9.0,
        points: 0,
        blurb: "A sauropod that stands above the treetops. Nothing on the island hunts it, and neither do you.",
    },
];

pub static WEAPONS: [Weapon; 7] = [
    Weapon {
        name: "Shotgun",
        origin: "Carnivores 1 + 2",
        ammo: Some(6),
        blurb: "Center of the sighting circle. Powerful but loud: it scatters herbivores and draws carnivores.",
    },
    Weapon {
        name: "X-Bow",
        origin: "Carnivores 1 + 2",
        ammo: Some(8),
        blurb: "Two aiming pins, sighted for 40 and 80 metres. Quiet enough to fire several times without spooking the island.",
    },
    Weapon {
        name: "Sniper Rifle",
        origin: "Carnivores 1 + 2",
        ammo: Some(6),
        blurb: "Extremely accurate out to binocular range, with a narrow field. Not a weapon for a charging meat eater.",
    },
    Weapon {
        name: "9mm Pistol",
        origin: "Carnivores 2",
        ammo: None,
        blurb: "Light, cheap and quick to bring up. A sidearm for finishing wounded game.",
    },
    Weapon {
        name: "Double-Barrelled Shotgun",
        origin: "Carnivores 2",
        ammo: None,
        blurb: "Two shells almost at once. The loudest thing on the island, and the best answer to a close charge.",
    },
    Weapon {
        name: "Rifle",
        origin: "Carnivores 2",
        ammo: None,
        blurb: "A scoped hunting rifle sitting between the shotgun and the sniper rifle in reach and power.",
    },
    // Ice Age's `WEAPON1.TXT` sheet, which calls the handgun a pistol: fast to
    // fire, damage that holds up close, accuracy that falls away with range.
    Weapon {
        name: "Revolver",
        origin: "Carnivores: Ice Age",
        ammo: Some(8),
        blurb: "Ice Age's heavy sidearm. Quick to fire and hard-hitting at close range, but the further the target the less certain the hit.",
    },
];

/// One accessory from the hunt setup's equipment column. The wording is the
/// console's own (`MENU/TXT/CAMOFLAG.NFO`, `SCENT.NFO`, `DOUBLE.NFO`), and the
/// score multipliers are the ones `Game.cpp` applies when it pays out a kill:
/// `if (RadarMode) score *= 0.70f; if (ScentMode) score *= 0.80f; if
/// (CamoMode) score *= 0.85f;`.
pub struct Equipment {
    pub name: &'static str,
    /// The line the console puts above the description.
    pub kind: &'static str,
    pub blurb: &'static str,
    /// Multiplier on every point the hunt pays out.
    pub score: f32,
    /// The cost of packing it, as the console's column prints it.
    pub note: &'static str,
}

pub static EQUIPMENT: [Equipment; 3] = [
    Equipment {
        name: "Camouflage",
        kind: "Accessory : Camouflage",
        blurb: "This special suit decreases the dinosaur's ability to detect you through sight. Use of the Camouflage deducts 15% from your total points acquired during that hunt.",
        score: 0.85,
        note: "-15%",
    },
    Equipment {
        name: "Cover scent",
        kind: "Accessory : Cover scent",
        blurb: "This item allows you to mask your scent from all dinosaurs, reducing the likelihood of you being spotted. Use of the Cover Scent deducts 20% from your total points acquired during that hunt.",
        score: 0.80,
        note: "-20%",
    },
    Equipment {
        name: "Double Ammo Load",
        kind: "Accessory : Double Ammo Load",
        blurb: "It doubles the amount of ammunition for every weapon during the hunting session.",
        score: 1.0,
        note: "x2 AMMO",
    },
];

/// Where each accessory sits in [`EQUIPMENT`], for the systems that read it.
pub const CAMOUFLAGE: usize = 0;
pub const COVER_SCENT: usize = 1;
pub const DOUBLE_AMMO: usize = 2;

/// The tranquilizer is not an accessory slot in the console — it has its own
/// switch beside Observer Mode — but it is described the same way
/// (`MENU/TXT/TRANQ.NFO`) and it pays a quarter more, not less.
pub const TRANQUILIZER: Equipment = Equipment {
    name: "Tranquilizer",
    kind: "Accessory : Tranquilizer",
    blurb: "Tranquilizing a dinosaur is an alternative to killing it. This will drop the dinosaur where it stands with a quick-acting drug. Use of the Tranquilizer adds 25% to your total points acquired during that hunt.",
    score: 1.25,
    note: "+25%",
};

/// Observer Mode (`MENU/TXT/OBSERVE.NFO`): a hunt with no weapon and no score.
pub const OBSERVER: Equipment = Equipment {
    name: "Observer Mode",
    kind: "Hunting mode",
    blurb: "Use the Observer Mode to familiarize yourself with dinosaur behavior and different terrain. Please note that no weapons and accessories are available in this mode except binoculars and the area map.",
    score: 0.0,
    note: "NO SCORE",
};

/// A hunting time from the console's Dawn / Day / Night switch, with the hour
/// the port's clock opens at and the console's own note (`DAY1..3.NFO`).
pub struct HuntTime {
    pub name: &'static str,
    /// Local hour the hunt starts at, 0 to 24.
    pub hour: f32,
    pub blurb: &'static str,
}

pub static HUNT_TIMES: [HuntTime; 3] = [
    HuntTime {
        name: "Dawn",
        // The sky is still warming into daylight, as it is an hour after sunrise.
        hour: 5.9,
        blurb: "Dawn is a good time for hunting herbivorous creatures, because they are less scarable. Carnivores are less aggressive at dawn.",
    },
    HuntTime {
        name: "Day",
        hour: 9.5,
        blurb: "Day is the best time for a hunt, because you can see every move of a dinosaur much better than at night or dawn. It is good for beginners.",
    },
    HuntTime {
        name: "Night",
        hour: 21.5,
        blurb: "You are hunting at night using the night-vision system. At night many of the small herbivorous creatures are sleeping. However, carnivores are more aggressive at night.",
    },
];

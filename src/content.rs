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

impl Area {
    /// The island's grade. The original documentation states only the first
    /// game's; for the rest the port reads the island's place in its game — the
    /// first two islands are novice ground, the next two advanced, the last
    /// expert. This is the port's rule, not extracted data.
    pub fn grade(&self) -> Difficulty {
        if let Some(difficulty) = self.difficulty {
            return difficulty;
        }
        let rank = AREAS
            .iter()
            .filter(|area| area.origin == self.origin)
            .position(|area| std::ptr::eq(area, self))
            .unwrap_or(0);
        match rank {
            0 | 1 => Difficulty::Novice,
            2 | 3 => Difficulty::Advanced,
            _ => Difficulty::Expert,
        }
    }

    /// Whether the island's game has this species at all. The animals both
    /// games name live on either; an Ice Age animal never turns up on a
    /// Jurassic island, nor a Jurassic one on an Ice Age island.
    pub fn carries(&self, species: usize) -> bool {
        SPECIES
            .get(species)
            .is_some_and(|entry| shares_game(self.origin, entry.origin))
    }

    /// Whether the hunter may take this animal as the day's quarry here.
    ///
    /// The mobile-only animals are held to the climate they were authored for:
    /// Ice Age's ten and its phone-only five stay on Ice Age islands, and the
    /// Dinosaur Hunter nine — jungle animals with no PC island of their own —
    /// stay off them, so the ice has nothing in it but the ice. Every animal
    /// the PC games carry can be hunted on any island, whatever game it shipped
    /// with — [`carries`] (`Self::carries`) only decides what wildlife the
    /// island stocks, not what the hunter may go after, and no dinosaur needs a
    /// licence bought first.
    pub fn allows_quarry(&self, species: usize) -> bool {
        let ice_age = self.origin == "Carnivores: Ice Age";
        SPECIES.get(species).is_some_and(|entry| {
            if entry.origin.contains("Ice Age") {
                ice_age
            } else if entry.origin.contains("Dinosaur Hunter") {
                !ice_age
            } else {
                true
            }
        })
    }

    /// The species the island's wildlife is drawn from: everything its game
    /// has, no higher graded than the island. This is what spawns around the
    /// hunter — the hunter's own quarry is not held to it, so a dinosaur the
    /// grade does not list can still be chosen and still comes.
    pub fn roster(&self) -> Vec<usize> {
        let ceiling = match self.grade() {
            Difficulty::Novice => 9,
            Difficulty::Advanced => 18,
            Difficulty::Expert => u32::MAX,
        };
        (0..HUNTABLE)
            .filter(|&index| self.carries(index) && SPECIES[index].points <= ceiling)
            .collect()
    }
}

/// Whether a species from one game belongs on an island from another. The
/// shared animals name both games.
fn shares_game(area: &str, species: &str) -> bool {
    match area {
        "Carnivores" => species == "Carnivores" || species.contains("Carnivores 1"),
        "Carnivores 2" => {
            species.contains("Carnivores 2") || species.contains("Carnivores 1 + 2")
        }
        "Carnivores: Ice Age" => species.contains("Ice Age"),
        _ => true,
    }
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
        // Ice Age's ten, from their own `DINO*.TXM` sheets: the predators
        // hunt by smell and hearing, the great grazers by sight.
        11 => (0.5, 0.7, 0.5),  // Brontotherium
        12 => (0.6, 0.6, 0.4),  // Wild boar
        13 => (1.0, 0.9, 0.6),  // Wolf
        14 => (0.5, 0.6, 0.5),  // Woolly rhinoceros
        15 => (0.8, 0.8, 0.9),  // Diatryma
        16 => (0.5, 0.7, 0.6),  // Megaloceros
        17 => (1.0, 0.8, 0.7),  // Smilodon
        18 => (0.4, 0.8, 0.4),  // Mammoth
        19 => (1.0, 0.7, 0.6),  // Bear
        20 => (0.9, 1.0, 0.7),  // Yeti
        // The five quarries the phone's Ice Age adds. Their sheets give the
        // same sight, scent and hearing shorthand as the ten above.
        21 => (0.7, 0.6, 0.5),  // Indricotherium
        22 => (0.9, 0.8, 0.6),  // Hyaenodon
        23 => (0.6, 0.6, 0.6),  // Doedicurus
        24 => (0.8, 0.8, 0.9),  // Andrewsarchus
        25 => (0.8, 0.7, 0.9),  // Titanis
        // Dinosaur Hunter's eight. The sheets give sight, scent and hearing in
        // the same shorthand; the ordering below is (smell, hear, look).
        26 => (0.6, 0.5, 0.5),  // Amargasaurus
        27 => (0.8, 0.6, 0.6),  // Carnotaurus
        28 => (0.6, 0.5, 0.5),  // Coelophysis
        29 => (0.6, 0.5, 0.6),  // Gigantoraptor
        30 => (0.6, 0.5, 0.6),  // Iguanodon
        31 => (0.6, 0.5, 0.6),  // Oviraptor
        32 => (0.6, 0.5, 0.6),  // Troodon
        33 => (0.6, 0.6, 0.6),  // Utahraptor
        // The unreleased one: a real animal, but no sheet. Keen eyes and nose,
        // moderate hearing, like the other slender theropods.
        34 => (0.8, 0.6, 0.7),  // Dilophosaurus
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
pub const HUNTABLE: usize = 35;

/// The gun every new hunter starts with: the 9mm pistol. The shotgun
/// beside it is the first licence a hunter buys, as in the originals.
pub const STARTER_WEAPON: usize = 3;

/// Ice Age's ambient animal, the Archaeopteryx: a glider, never quarry.
pub const ARCHAEOPTERYX: usize = 41;

/// The rival hunter. Not a dinosaur and not in the hunt menus: he turns up on
/// an island now and then, and the service pays for him.
pub const POACHER: usize = 42;

/// Index of the T-Rex in [`SPECIES`], which the originals spawn in a smaller
/// group than every other target.
pub const TYRANNOSAURUS_REX: usize = 10;

/// The five quarries that only the phone's Ice Age carries. The PC install has
/// no `.CAR` for any of them; their meshes and skins come out of `Ice Age.apk`.
pub const INDRICOTHERIUM: usize = 21;
pub const HYAENODON: usize = 22;
pub const DOEDICURUS: usize = 23;
pub const ANDREWSARCHUS: usize = 24;
pub const TITANIS: usize = 25;

/// The nine quarries that only the phone's Dinosaur Hunter carries. Eight were
/// released with stat sheets; the Dilophosaurus shipped as a model and clips
/// but without a sheet, so its line is the port's (see [`SPECIES`]).
pub const AMARGASAURUS: usize = 26;
pub const CARNOTAURUS: usize = 27;
pub const COELOPHYSIS: usize = 28;
pub const GIGANTORAPTOR: usize = 29;
pub const IGUANODON: usize = 30;
pub const OVIRAPTOR: usize = 31;
pub const TROODON: usize = 32;
pub const UTAHRAPTOR: usize = 33;
pub const DILOPHOSAURUS: usize = 34;

/// Ambient creature indices, matching the originals' character tables: the
/// three small creatures every Carnivores island carries, then the extra three
/// Carnivores 2 added.
pub const MOSCHOPS: usize = 35;
pub const GALLIMIMUS: usize = 36;
pub const DIMORPHODON: usize = 37;
pub const PTERANODON: usize = 38;
pub const DIMETRODON: usize = 39;
pub const BRACHIOSAURUS: usize = 40;

/// Whether a species is one of the fliers. Their models carry only wing beats,
/// a fall and a death, so they have nothing to stand or walk with. Ice Age's
/// Archaeopteryx is a glider too, and its clips are wing beats like the rest.
pub fn is_flier(species: usize) -> bool {
    species == DIMORPHODON || species == PTERANODON || species == ARCHAEOPTERYX
}

pub static SPECIES: [Species; 43] = [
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
    // ---- Ice Age: ten quarries, with the sheets' own points and words ------
    Species {
        name: "Brontotherium",
        origin: "Carnivores: Ice Age",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 4.0,
        points: 5,
        blurb: "A horn-nosed grazer of the frozen plains. Peaceable until it is hurt, and then four tonnes of it.",
    },
    Species {
        name: "Wild Boar",
        origin: "Carnivores: Ice Age",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 1.0,
        points: 6,
        blurb: "A tusked scavenger of the snowline. It runs from gunfire and turns on whatever wounds it.",
    },
    Species {
        name: "Wolf",
        origin: "Carnivores: Ice Age",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 1.0,
        points: 7,
        blurb: "A pack hunter of the cold woods. It circles a hunter, and closes when the wind carries his scent.",
    },
    Species {
        name: "Woolly Rhinoceros",
        origin: "Carnivores: Ice Age",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 3.0,
        points: 10,
        blurb: "A shaggy horned tank with a temper to match its hide. Wound it and it will come for you.",
    },
    Species {
        name: "Diatryma",
        origin: "Carnivores: Ice Age",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 1.0,
        points: 9,
        blurb: "A bird taller than a man with a beak like an axe. It hunts on foot, and quickly.",
    },
    Species {
        name: "Megaloceros",
        origin: "Carnivores: Ice Age",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 1.0,
        points: 12,
        blurb: "An elk with antlers wider than a man is tall. Skittish, and dangerous once it is wounded.",
    },
    Species {
        name: "Smilodon",
        origin: "Carnivores: Ice Age",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 1.5,
        points: 15,
        blurb: "A sabre-toothed cat that stalks the ice. It will not stop coming once it has your scent.",
    },
    Species {
        name: "Mammoth",
        origin: "Carnivores: Ice Age",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 6.0,
        points: 18,
        blurb: "A hill of shaggy fur and curved ivory. The biggest prize of the ice, and it knows it.",
    },
    Species {
        name: "Bear",
        origin: "Carnivores: Ice Age",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 3.0,
        points: 25,
        blurb: "A cave bear the size of a small dinosaur. It charges anything that comes near its ground.",
    },
    Species {
        name: "Yeti",
        origin: "Carnivores: Ice Age",
        diet: Diet::Everything,
        danger: Danger::ExtremelyDangerous,
        mass: 7.0,
        points: 25,
        blurb: "The thing the hunters of the ice do not name. Two-legged, enormous, and it eats everything that moves.",
    },
    // ---- Ice Age's phone-only five, from the APK's own `strings_ia.csv` ----
    // Their sheets print the points outright, so these are the phone game's
    // own figures rather than ones made up for the port. They sit where the
    // Ice Age ladder has room: the two armoured grazers among the mid weights,
    // the three hunters above the Mammoth, short of the Bear and the Yeti.
    Species {
        name: "Indricotherium",
        origin: "Carnivores: Ice Age",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 11.0,
        points: 12,
        blurb: "A hornless rhinoceros tall enough to look a mammoth in the eye. It ignores a hunter until it is hurt.",
    },
    Species {
        name: "Hyaenodon",
        origin: "Carnivores: Ice Age",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 1.0,
        points: 20,
        blurb: "A bone-cracking pack predator with a skull longer than a man's forearm. It follows a scent to the end of it.",
    },
    Species {
        name: "Doedicurus",
        origin: "Carnivores: Ice Age",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 2.0,
        points: 15,
        blurb: "A glyptodont in a shell of fused bone, swinging a spiked tail. Slow, patient, and dangerous once it is disturbed.",
    },
    Species {
        name: "Andrewsarchus",
        origin: "Carnivores: Ice Age",
        diet: Diet::Everything,
        danger: Danger::ExtremelyDangerous,
        mass: 1.0,
        points: 23,
        blurb: "A predator with a bear's jaws and a taste for anything that moves. It comes at the first sign of a hunter.",
    },
    Species {
        name: "Titanis",
        origin: "Carnivores: Ice Age",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 0.16,
        points: 19,
        blurb: "A flightless terror bird, tall as a man and quick as a horse. It runs its prey down and kicks it apart.",
    },
    // ---- Dinosaur Hunter's nine, from its own `strings.csv` -----------------
    // The phone's sheets print `Score: %d`, so these points are the port's. The
    // port's danger classes are what drive speed, health and aggression here
    // (`Behaviour::of`, `Animal::new`), so each animal is placed against the PC
    // and Ice Age ladders by its class and its mass: the harmless eight-tonne
    // sauropod just above the Stegosaurus; Coelophysis and the heavy Iguanodon
    // among the wounded-dangerous animals; the pack hunters rising with size to
    // the horned apex level with the T-Rex. The ninth, Dilophosaurus, shipped
    // without a sheet at all, so its line is the port's from the real animal.
    Species {
        name: "Amargasaurus",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Plants,
        danger: Danger::Harmless,
        mass: 8.0,
        points: 8,
        blurb: "A sauropod as long as a bus, with a sail of spines down its neck. It has no weapon but its size, and it keeps moving.",
    },
    Species {
        name: "Carnotaurus",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 3.0,
        points: 24,
        blurb: "A horned theropod built for the sprint, with jaws that open wider than a man is tall. It does not run from gunfire.",
    },
    Species {
        name: "Coelophysis",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Meat,
        danger: Danger::DangerousIfWounded,
        mass: 0.03,
        points: 6,
        blurb: "A slim, light-boned pack hunter no heavier than a wolf. Alone it is little threat; in a flock it is a different animal.",
    },
    Species {
        name: "Gigantoraptor",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Everything,
        danger: Danger::ExtremelyDangerous,
        mass: 2.0,
        points: 18,
        blurb: "An eight-metre oviraptorosaur with a beak and clawed hands. It eats meat and plants alike, and charges what it cannot eat.",
    },
    Species {
        name: "Iguanodon",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Plants,
        danger: Danger::DangerousIfWounded,
        mass: 4.5,
        points: 11,
        blurb: "A heavy ornithopod with a spike on each thumb. It would rather run, but a wounded one turns and swings.",
    },
    Species {
        name: "Oviraptor",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Everything,
        danger: Danger::ExtremelyDangerous,
        mass: 1.0,
        points: 14,
        blurb: "A feathered runner with a crushing beak and a taste for eggs, shell and all. It is quick to anger and quicker on its feet.",
    },
    Species {
        name: "Troodon",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 2.0,
        points: 16,
        blurb: "A big-eyed pack hunter of the night woods. It watches a hunter longer than it should, then comes in low.",
    },
    Species {
        name: "Utahraptor",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 3.0,
        points: 21,
        blurb: "The largest raptor on the islands: six metres of muscle on two sickle-clawed feet. It hunts in a pack and closes fast.",
    },
    // The phone's ninth. It shipped as a model and eleven clips but without a
    // stat sheet, so this line is the port's: a real 400 kg, 2 m-tall Early
    // Jurassic hunter, meat-eating and extremely dangerous. Its class gives it
    // the same speed and health every other apex has, so its points sit among
    // the smaller hunters rather than with the 3-tonne ones.
    Species {
        name: "Dilophosaurus",
        origin: "Carnivores: Dinosaur Hunter",
        diet: Diet::Meat,
        danger: Danger::ExtremelyDangerous,
        mass: 0.4,
        points: 15,
        blurb: "A slender Early Jurassic hunter with two bony crests over its eyes. No frill and no venom, just strong jaws and long legs.",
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
    Species {
        name: "Archaeopteryx",
        origin: "Carnivores: Ice Age",
        diet: Diet::Meat,
        danger: Danger::Harmless,
        mass: 0.002,
        points: 0,
        blurb: "A feathered glider that works the cold air above the ice. No use to a hunter, and no threat.",
    },
    Species {
        name: "Poacher",
        origin: "Carnivores: Ice Age",
        diet: Diet::Everything,
        danger: Danger::ExtremelyDangerous,
        mass: 0.09,
        points: 25,
        blurb: "A rival hunter working your island, and none too fussy about what he shoots. He is worth points to the service, if he does not get you first.",
    },
];

/// A place on an animal that the originals' own manual calls a target zone: a
/// shot that reaches one drops the animal where it stands, while a shot
/// anywhere else only wounds it (`Carnivores1/Readme.txt`, "THE DINOSAURS").
pub struct TargetZone {
    /// The zone's centre, in metres on a model of scale 1, in the animal's own
    /// axes: +Y up, -Z the way it faces, +X to its right.
    pub at: [f32; 3],
    pub radius: f32,
}

const HEAD: TargetZone = TargetZone {
    at: [0.0, 3.0, 0.0],
    radius: 0.55,
};
const EYE: TargetZone = TargetZone {
    at: [0.0, 2.95, -0.40],
    radius: 0.28,
};
const NECK: TargetZone = TargetZone {
    at: [0.0, 2.5, -0.30],
    radius: 0.45,
};
const BACK: TargetZone = TargetZone {
    at: [0.0, 2.3, 0.55],
    radius: 0.55,
};
/// Triceratops' is "the left side of the heart".
const HEART: TargetZone = TargetZone {
    at: [-0.45, 2.1, -0.15],
    radius: 0.35,
};

/// The target zones a species has, in the order they are tested. Only the
/// species the manual describes have any; nothing in the files gives
/// Carnivores 2's own additions (Ankylosaurus, Chasmosaurus, Spinosaurus,
/// Ceratosaurus) a zone, so those are killed by the weapon's damage alone.
pub fn target_zones(species: usize) -> &'static [TargetZone] {
    match species {
        // Parasaurolophus: "the head, neck, and back areas".
        0 => &[HEAD, NECK, BACK],
        // Pachycephalosaurus: "the neck, and back areas".
        1 => &[NECK, BACK],
        // Stegosaurus: "The target-zone on this specimen is the head area."
        3 => &[HEAD],
        // Triceratops: "the neck, and back, and eye areas, as well as the left
        // side of the heart".
        5 => &[NECK, BACK, EYE, HEART],
        // Allosaurus and Velociraptor: "the head, neck, and back areas".
        6 | 7 => &[HEAD, NECK, BACK],
        // Tyrannosaurus Rex: "The target-zone on this specimen is only in the
        // eye area."
        TYRANNOSAURUS_REX => &[EYE],
        _ => &[],
    }
}

pub static WEAPONS: [Weapon; 7] = [
    Weapon {
        name: "Shotgun",
        origin: "Carnivores 1 + 2",
        ammo: Some(7),
        blurb: "Center of the sighting circle. Powerful but loud: it scatters herbivores and draws carnivores.",
    },
    Weapon {
        name: "X-Bow",
        origin: "Carnivores 1 + 2",
        ammo: Some(6),
        blurb: "Two aiming pins, sighted for 40 and 80 metres. Quiet enough to fire several times without spooking the island.",
    },
    Weapon {
        name: "Sniper Rifle",
        origin: "Carnivores 1 + 2",
        ammo: Some(7),
        blurb: "Extremely accurate out to binocular range, with a narrow field. Not a weapon for a charging meat eater.",
    },
    Weapon {
        name: "9mm Pistol",
        origin: "Carnivores 2",
        ammo: Some(8),
        blurb: "Light, cheap and quick to bring up. A sidearm for finishing wounded game.",
    },
    Weapon {
        name: "Double-Barrelled Shotgun",
        origin: "Carnivores 2",
        ammo: Some(6),
        blurb: "Two shells almost at once. The loudest thing on the island, and the best answer to a close charge.",
    },
    Weapon {
        name: "Rifle",
        origin: "Carnivores 2",
        ammo: Some(7),
        blurb: "A scoped hunting rifle sitting between the shotgun and the sniper rifle in reach and power.",
    },
    // Ice Age's own pistol is Carnivores 2's pistol rig repainted — the same
    // 460 vertices and the same four clips — so it is not a gun of its own
    // here: the 9mm Pistol above covers both shops. A save taken while both
    // were listed is migrated in `progress.rs`, and its trophies in
    // `trophies.rs`.

    // The phones' Ice Age ships a revolver the PC game never had — none of its
    // `HUNTDAT/WEAPONS` files names one — and the shops that list the phone's
    // six weapons never mention it either, so its sheet here is the port's own.
    Weapon {
        name: "Revolver",
        origin: "Carnivores: Ice Age (mobile)",
        ammo: Some(6),
        blurb: "The phone game's heavy sidearm: six rounds in the cylinder, hard close-range hits, and a long reload between them.",
    },
];

/// One accessory from the hunt setup's equipment column. The wording is the
/// console's own (`MENU/TXT/CAMOFLAG.NFO`, `RADAR.NFO`, `SCENT.NFO`,
/// `DOUBLE.NFO`, and Ice Age's `resupply.NFO`), and the score multipliers are
/// the ones `Game.cpp` applies when it pays out a kill: `if (RadarMode) score *=
/// 0.70f; if (ScentMode) score *= 0.80f; if (CamoMode) score *= 0.85f;`.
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

pub static EQUIPMENT: [Equipment; 5] = [
    Equipment {
        name: "Camouflage",
        kind: "Accessory : Camouflage",
        blurb: "This special suit decreases the dinosaur's ability to detect you through sight. Use of the Camouflage deducts 15% from your total points acquired during that hunt.",
        score: 0.85,
        note: "-15%",
    },
    Equipment {
        name: "Radar",
        kind: "Accessory : Radar",
        blurb: "This allows you to view the dinosaur locations on the map during your hunt. A dinosaur is depicted on the map as a dot. Please note that the map shows only the dinosaurs you are hunting. Use of the map deducts 30% from your total points acquired during that hunt.",
        score: 0.70,
        note: "-30%",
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
    // Ice Age's own accessory (`MENU/TXT/resupply.NFO`): the transport brings a
    // bag of ammunition. The console prints a cost beside it in its column; the
    // file does not say what it is, so the port charges no points for it.
    Equipment {
        name: "Supply drop",
        kind: "Accessory : Supply drop",
        blurb: "Selecting this will allow you to call in a resupply ship that will drop a bag full of the ammunition for each weapon you have taken on your hunt. This can be used only one time per hunt.",
        score: 1.0,
        note: "1 DROP",
    },
];

/// Where each accessory sits in [`EQUIPMENT`], for the systems that read it.
pub const CAMOUFLAGE: usize = 0;
pub const RADAR: usize = 1;
pub const COVER_SCENT: usize = 2;
pub const DOUBLE_AMMO: usize = 3;
pub const SUPPLY_DROP: usize = 4;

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

#[cfg(test)]
mod tests {
    use super::*;

    fn island(origin: &str) -> &'static Area {
        AREAS.iter().find(|area| area.origin == origin).unwrap()
    }

    #[test]
    fn the_mobile_only_quarry_stays_in_its_own_climate() {
        let jurassic = island("Carnivores");
        let ice = island("Carnivores: Ice Age");
        // Ice Age's ten and its phone-only five are hunted on the ice only.
        for species in 11..=TITANIS {
            assert!(!jurassic.allows_quarry(species), "{} on Jurassic ground", SPECIES[species].name);
            assert!(ice.allows_quarry(species), "{} off Ice Age ground", SPECIES[species].name);
        }
        // Dinosaur Hunter's nine came out of the jungle: never in the ice.
        for species in AMARGASAURUS..=DILOPHOSAURUS {
            assert!(jurassic.allows_quarry(species), "{} off Jurassic ground", SPECIES[species].name);
            assert!(!ice.allows_quarry(species), "{} in the ice", SPECIES[species].name);
        }
        // What the PC games carry is still taken anywhere.
        assert!(jurassic.allows_quarry(0) && ice.allows_quarry(0));
        assert!(jurassic.allows_quarry(TYRANNOSAURUS_REX) && ice.allows_quarry(TYRANNOSAURUS_REX));
    }
}

use bevy::prelude::*;

use crate::content;
use crate::game::terrain::MapKind;

/// Top-level screens. Pause and Options are overlays, not screens, so opening
/// them never tears down a hunt that is already running.
#[derive(States, Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Screen {
    #[default]
    MainMenu,
    HuntSetup,
    /// The dark screen with the running Tyrannosaurus, before a hunt opens.
    Loading,
    Trophy,
    Credits,
    Packs,
    Hunt,
    Failed,
    /// The dev-only model turntable (`CARNY_MODELS`). Nothing links to it.
    Models,
}

/// What the player currently has selected in the hunt configuration menu.
#[derive(Resource)]
pub struct HuntSelection {
    pub area: usize,
    pub target: usize,
    /// The packed weapon that comes out of the holster first.
    pub weapon: usize,
    /// Every weapon packed for the hunt, by armoury index. The console's weapons
    /// column is a list a hunter can tick several of, and the number keys draw
    /// any of them once the hunt starts.
    pub weapons: [bool; crate::game::armoury::MAX_WEAPONS],
    /// Index into [`content::HUNT_TIMES`].
    pub time: usize,
    /// The console's Tranquilizer switch.
    pub tranq: bool,
    /// The console's Observer Mode switch.
    pub observer: bool,
    /// One switch per [`content::EQUIPMENT`] entry.
    pub equipment: [bool; content::EQUIPMENT.len()],
}

impl Default for HuntSelection {
    fn default() -> Self {
        let mut weapons = [false; crate::game::armoury::MAX_WEAPONS];
        weapons[content::STARTER_WEAPON] = true;
        Self {
            area: 0,
            target: 0,
            weapon: content::STARTER_WEAPON,
            weapons,
            // The port has always opened its hunts in daylight.
            time: 1,
            tranq: false,
            observer: false,
            equipment: [false; content::EQUIPMENT.len()],
        }
    }
}

impl HuntSelection {
    pub fn area(&self) -> &'static content::Area {
        &content::AREAS[self.area]
    }

    pub fn target(&self) -> &'static content::Species {
        &content::SPECIES[self.target]
    }

    pub fn weapon(&self) -> &'static content::Weapon {
        crate::game::armoury::weapon(self.primary())
    }

    /// The armoury index of the weapon that comes out first. Falls back to the
    /// first packed weapon if the two have drifted apart.
    pub fn primary(&self) -> usize {
        let index = self.weapon.min(crate::game::armoury::len() - 1);
        if self.weapons.get(index).copied().unwrap_or(false) {
            index
        } else {
            self.carried().first().copied().unwrap_or(0)
        }
    }

    /// The weapons packed for the hunt, in the armoury's own order.
    pub fn carried(&self) -> Vec<usize> {
        (0..crate::game::armoury::len())
            .filter(|&index| self.weapons[index])
            .collect()
    }

    /// Packs or drops a weapon. The row ticked last comes up first, and the
    /// armoury never empties: the last weapon in it cannot be dropped.
    pub fn pack(&mut self, index: usize) {
        if index >= crate::game::armoury::len() {
            return;
        }
        if !self.weapons[index] {
            self.weapons[index] = true;
            self.weapon = index;
            return;
        }
        if self.carried().len() <= 1 {
            self.weapon = index;
            return;
        }
        self.weapons[index] = false;
        if self.weapon == index {
            self.weapon = self.carried().first().copied().unwrap_or(0);
        }
    }

    /// The time of day the hunt opens at.
    pub fn time(&self) -> &'static content::HuntTime {
        &content::HUNT_TIMES[self.time.min(content::HUNT_TIMES.len() - 1)]
    }

    /// Whether an accessory from [`content::EQUIPMENT`] is packed.
    pub fn equipped(&self, index: usize) -> bool {
        self.equipment.get(index).copied().unwrap_or(false)
    }

    /// Whether the radar is packed: the area map shows the hunted animals.
    pub fn radar(&self) -> bool {
        self.equipped(content::RADAR)
    }

    /// The three switch digits Carnivores 2's trophy save carries — camouflage,
    /// cover scent and the double load, in that order. Radar and the supply drop
    /// postdate the file, so they are not recorded in it.
    pub fn saved_equipment(&self) -> [bool; 3] {
        [
            self.equipped(content::CAMOUFLAGE),
            self.equipped(content::COVER_SCENT),
            self.equipped(content::DOUBLE_AMMO),
        ]
    }

    /// The hunt's point multiplier: the tranquilizer adds a quarter, every
    /// accessory takes its own percentage off (`Game.cpp`), and Observer Mode
    /// does not score at all.
    pub fn score_factor(&self) -> f32 {
        if self.observer {
            return 0.0;
        }
        let mut factor = if self.tranq {
            content::TRANQUILIZER.score
        } else {
            1.0
        };
        for (index, equipment) in content::EQUIPMENT.iter().enumerate() {
            if self.equipped(index) {
                factor *= equipment.score;
            }
        }
        factor
    }

    /// Which original game and area file this selection maps to, if any.
    pub fn map_area(&self) -> Option<(MapKind, u8)> {
        area_map(self.area)
    }
}

/// Which original game and area file an entry of `content::AREAS` maps to.
pub fn area_map(index: usize) -> Option<(MapKind, u8)> {
    let mut carnivores = 0u8;
    let mut carnivores2 = 0u8;
    let mut ice_age = 0u8;
    for (position, area) in content::AREAS.iter().enumerate() {
        let (kind, number) = match area.origin {
            "Carnivores" => {
                carnivores += 1;
                (MapKind::Carnivores, carnivores)
            }
            "Carnivores 2" => {
                carnivores2 += 1;
                (MapKind::Carnivores2, carnivores2)
            }
            "Carnivores: Ice Age" => {
                ice_age += 1;
                (MapKind::IceAge, ice_age)
            }
            _ => continue,
        };
        if position == index {
            return Some((kind, number));
        }
    }
    None
}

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
    Trophy,
    Credits,
    Hunt,
    Failed,
}

/// What the player currently has selected in the hunt configuration menu.
#[derive(Resource)]
pub struct HuntSelection {
    pub area: usize,
    pub target: usize,
    pub weapon: usize,
    /// Index into [`content::HUNT_TIMES`].
    pub time: usize,
    /// The console's Tranquilizer switch.
    pub tranq: bool,
    /// The console's Observer Mode switch.
    pub observer: bool,
    /// One switch per [`content::EQUIPMENT`] entry.
    pub equipment: [bool; 3],
}

impl Default for HuntSelection {
    fn default() -> Self {
        Self {
            area: 0,
            target: 0,
            weapon: 0,
            // The port has always opened its hunts in daylight.
            time: 1,
            tranq: false,
            observer: false,
            equipment: [false; 3],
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
        &content::WEAPONS[self.weapon]
    }

    /// The time of day the hunt opens at.
    pub fn time(&self) -> &'static content::HuntTime {
        &content::HUNT_TIMES[self.time.min(content::HUNT_TIMES.len() - 1)]
    }

    /// Whether an accessory from [`content::EQUIPMENT`] is packed.
    pub fn equipped(&self, index: usize) -> bool {
        self.equipment.get(index).copied().unwrap_or(false)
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

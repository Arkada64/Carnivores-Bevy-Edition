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
#[derive(Resource, Default)]
pub struct HuntSelection {
    pub area: usize,
    pub target: usize,
    pub weapon: usize,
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

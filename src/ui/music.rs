//! The menu theme.
//!
//! Carnivores: Ice Age ships one 93-second menu track in
//! `HUNTDAT/SOUNDFX/MENUAMB.WAV`, and that is the music the title screen and the
//! hunt setup screen loop.

use bevy::audio::{AudioPlayer, PlaybackSettings, Volume};
use bevy::prelude::*;

const THEME: &str = "original/ia/SOUNDFX/MENUAMB.WAV";
/// The track is mastered quietly, so it is lifted to a menu level. Bevy scales
/// linearly, so this is a plain multiplier over the original's levels.
const THEME_VOLUME: f32 = 1.6;

/// The looping menu track, so it can be stopped when the screen closes.
#[derive(Component)]
pub struct MenuTheme;

pub fn start(mut commands: Commands, assets: Res<AssetServer>) {
    commands.spawn((
        MenuTheme,
        AudioPlayer::new(assets.load(THEME)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(THEME_VOLUME)),
    ));
}

pub fn stop(mut commands: Commands, music: Query<Entity, With<MenuTheme>>) {
    for entity in &music {
        commands.entity(entity).despawn();
    }
}

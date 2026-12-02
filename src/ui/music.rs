//! The menu theme.
//!
//! Carnivores: Ice Age ships one 93-second menu track in
//! `HUNTDAT/SOUNDFX/MENUAMB.WAV`, and that is the music the title screen and the
//! hunt setup screen loop.

use bevy::audio::{AudioPlayer, AudioSink, PlaybackSettings, Volume};
use bevy::prelude::*;

use crate::settings::Settings;

const THEME: &str = "original/ia/SOUNDFX/MENUAMB.WAV";
/// The track is mastered quietly, so it is lifted to a menu level. Bevy scales
/// linearly, so this is a plain multiplier over the original's levels.
const THEME_VOLUME: f32 = 1.6;

/// The looping menu track, so it can be stopped when the screen closes.
#[derive(Component)]
pub struct MenuTheme;

/// The theme's level: the track's own lift, the MUSIC slider, and the MASTER
/// slider under it. The master is multiplied in here rather than left to
/// `GlobalVolume`, which only reaches a voice as it starts — a running loop
/// keeps the volume it was spawned with, so a master change never lowered it.
fn level(settings: &Settings) -> f32 {
    THEME_VOLUME * settings.music_volume * settings.master_volume
}

pub fn start(mut commands: Commands, assets: Res<AssetServer>) {
    // Started silent: `follow` writes the real level the frame the sink exists,
    // so the master is applied once instead of twice.
    commands.spawn((
        MenuTheme,
        AudioPlayer::new(assets.load(THEME)),
        PlaybackSettings::LOOP.with_volume(Volume::Linear(0.0)),
    ));
}

pub fn stop(mut commands: Commands, music: Query<Entity, With<MenuTheme>>) {
    for entity in &music {
        commands.entity(entity).despawn();
    }
}

/// The theme follows both sliders while it plays: a running voice keeps the
/// volume it was spawned with, so its sink is rewritten every frame.
pub fn follow(settings: Res<Settings>, music: Query<&mut AudioSink, With<MenuTheme>>) {
    for mut sink in music {
        sink.set_volume(Volume::Linear(level(&settings)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_theme_follows_both_sliders() {
        let mut settings = Settings::default();
        let full = level(&settings);
        assert!(full > 0.0);
        settings.adjust_music(-0.4);
        assert!(level(&settings) < full);
        settings.adjust_volume(-0.5);
        assert!(
            level(&settings) < full * 0.5,
            "the master must lower the music as well"
        );
        settings.master_volume = 0.0;
        assert_eq!(level(&settings), 0.0);
    }
}

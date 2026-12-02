use bevy::audio::{GlobalVolume, Volume};
use bevy::prelude::*;

#[derive(Resource)]
pub struct Settings {
    pub master_volume: f32,
    /// The menu theme's own level, applied on top of the master.
    pub music_volume: f32,
    pub sensitivity: f32,
    pub fov: f32,
    /// The upscaled texture sheets instead of the games' own. Off by default:
    /// the shipped tree sits beside the assets and the hunt loads whichever the
    /// hunter asked for. `CARNY_UPSCALED` starts a run with them on.
    pub upscaled: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master_volume: 0.8,
            music_volume: 0.8,
            sensitivity: 1.0,
            upscaled: std::env::var_os("CARNY_UPSCALED").is_some(),
            // `CameraW = VideoCX * 1.25` gives a horizontal half-tangent of
            // 1 / 1.25, so the originals' horizontal field is 2*atan(0.8) = 77.3
            // degrees; with `CameraH = CameraW` on a 4:3 frame their vertical
            // field is 2*atan(0.6) = 61.9 degrees. Bevy's perspective `fov` is
            // the vertical angle, so 61.9 is the originals' projection here.
            fov: 61.93,
        }
    }
}

impl Settings {
    pub fn adjust_volume(&mut self, delta: f32) {
        self.master_volume = (self.master_volume + delta).clamp(0.0, 1.0);
    }

    pub fn adjust_music(&mut self, delta: f32) {
        self.music_volume = (self.music_volume + delta).clamp(0.0, 1.0);
    }

    pub fn adjust_sensitivity(&mut self, delta: f32) {
        self.sensitivity = (self.sensitivity + delta).clamp(0.2, 3.0);
    }

    pub fn adjust_fov(&mut self, delta: f32) {
        self.fov = (self.fov + delta).clamp(55.0, 110.0);
    }
}

pub struct SettingsPlugin;

impl Plugin for SettingsPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Settings>()
            // `GlobalVolume` is bevy_audio's own resource; initialising it here
            // only guarantees the slider has something to write to.
            .init_resource::<GlobalVolume>()
            .add_systems(Update, (apply_master_volume, apply_textures));
    }
}

/// Hands the master volume to `GlobalVolume`.
///
/// That covers anything played once: `bevy_audio` applies the global level as a
/// voice starts. It never reaches a voice already playing, so everything the
/// port keeps alive across frames — the menu theme, the weather beds and the
/// looping spatial voices — multiplies `master_volume` in itself.
/// Hands the TEXTURES switch to the loaders. They read it as an area or a hunt
/// loads its sheets, so it lands on the next one rather than changing what is
/// already drawn.
fn apply_textures(settings: Res<Settings>) {
    if settings.is_changed() {
        crate::game::upscaled::set_enabled(settings.upscaled);
    }
}

fn apply_master_volume(settings: Res<Settings>, volume: Option<ResMut<GlobalVolume>>) {
    let Some(mut volume) = volume else {
        return;
    };
    if !settings.is_changed() {
        return;
    }
    volume.volume = Volume::Linear(settings.master_volume);
}

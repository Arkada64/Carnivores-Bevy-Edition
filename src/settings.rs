use bevy::audio::{GlobalVolume, Volume};
use bevy::prelude::*;

#[derive(Resource)]
pub struct Settings {
    pub master_volume: f32,
    pub sensitivity: f32,
    pub fov: f32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            master_volume: 0.8,
            sensitivity: 1.0,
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
            .add_systems(Update, apply_master_volume);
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

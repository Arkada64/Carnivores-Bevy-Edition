//! Time of day and weather.
//!
//! The originals have one fixed sky per island: `RenderSkyPlane` draws a
//! gradient and a sun, and the area's own 256×256 cloud sheet gives the sky its
//! colour. This module keeps that palette — the sheet's colour is still what
//! the haze and the cloud light are built from — and puts a clock under it, so
//! the sun and moon cross the sky, the light warms and cools, and the weather
//! rolls through clear, overcast, rain, snow and storms, each one moving the
//! cloud cover, the draw distance and the strength of the sun.

use bevy::light::{AmbientLight, DirectionalLight};
use bevy::pbr::DistanceFog;
use bevy::prelude::*;

use crate::game::atmosphere::{DRAW_END, DRAW_START};
use crate::game::player::Player;
use crate::game::world::{SkyFill, Sun};
use crate::game::{HuntSession, OptionsMenu, Pause};

/// Real seconds one full day takes.
const DAY_SECONDS: f32 = 20.0 * 60.0;
/// The hour a hunt opens at: the daylight the originals' hunts are set in.
const START_HOUR: f32 = 9.5;
/// How long the weather takes to turn, in seconds.
const TURN_TIME: f32 = 7.0;
/// Seconds between weather rolls.
const ROLL_MIN: f32 = 140.0;
const ROLL_MAX: f32 = 340.0;

/// The sky presets. `Clear` is the originals' own weather; the rest are the
/// port's, built from the same palette so they read as the same world.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weather {
    Clear,
    Overcast,
    Rain,
    Snow,
    Storm,
}

impl Weather {
    /// How much of the sky the cloud layer covers, 0 to 1.
    fn coverage(self) -> f32 {
        match self {
            Weather::Clear => 0.34,
            Weather::Overcast => 0.82,
            Weather::Rain => 0.94,
            Weather::Snow => 0.88,
            Weather::Storm => 1.0,
        }
    }

    /// Optical thickness of the cloud layer.
    fn density(self) -> f32 {
        match self {
            Weather::Clear => 0.55,
            Weather::Overcast => 0.95,
            Weather::Rain => 1.15,
            Weather::Snow => 1.0,
            Weather::Storm => 1.35,
        }
    }

    /// Multiplier on the draw distance: rain closes the horizon in.
    fn draw(self) -> f32 {
        match self {
            Weather::Clear => 1.0,
            Weather::Overcast => 0.62,
            Weather::Rain => 0.42,
            Weather::Snow => 0.5,
            Weather::Storm => 0.3,
        }
    }

    /// Multiplier on the sun's light.
    fn sun(self) -> f32 {
        match self {
            Weather::Clear => 1.0,
            Weather::Overcast => 0.42,
            Weather::Rain => 0.28,
            Weather::Snow => 0.45,
            Weather::Storm => 0.18,
        }
    }

    fn rain(self) -> f32 {
        match self {
            Weather::Rain => 0.75,
            Weather::Storm => 1.0,
            _ => 0.0,
        }
    }

    fn snow(self) -> f32 {
        match self {
            Weather::Snow => 0.85,
            _ => 0.0,
        }
    }
}

/// The sky's colours for this moment: everything the dome shader is given.
pub struct Palette {
    pub zenith: Color,
    pub horizon: Color,
    pub sun: Color,
    pub cloud_light: Color,
    pub cloud_shade: Color,
    pub stars: f32,
}

/// Keyframes of `(hour, zenith, horizon, sun, stars)`. The daylight frames are
/// the originals' blue sky with its haze; dawn and dusk push the horizon warm,
/// the night is deep blue with the sun's light gone from it.
const KEYS: [(f32, [f32; 3], [f32; 3], [f32; 3], f32); 8] = [
    (0.0, [0.012, 0.025, 0.07], [0.05, 0.075, 0.13], [0.30, 0.40, 0.62], 1.0),
    (4.6, [0.015, 0.03, 0.08], [0.06, 0.09, 0.15], [0.34, 0.44, 0.66], 0.9),
    (5.9, [0.11, 0.15, 0.28], [0.58, 0.40, 0.34], [0.95, 0.62, 0.38], 0.25),
    (7.2, [0.20, 0.36, 0.59], [0.84, 0.72, 0.60], [1.0, 0.84, 0.64], 0.0),
    (12.0, [0.24, 0.44, 0.70], [0.60, 0.70, 0.79], [1.0, 0.97, 0.90], 0.0),
    (16.8, [0.24, 0.42, 0.68], [0.70, 0.69, 0.67], [1.0, 0.92, 0.78], 0.0),
    (18.6, [0.17, 0.23, 0.42], [0.88, 0.52, 0.33], [1.0, 0.66, 0.38], 0.15),
    (20.2, [0.05, 0.07, 0.17], [0.28, 0.22, 0.30], [0.55, 0.48, 0.62], 0.75),
];

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// The keyframed sky at `hour`, wrapping past midnight.
fn keyframe(hour: f32) -> ([f32; 3], [f32; 3], [f32; 3], f32) {
    let hour = hour.rem_euclid(24.0);
    let mut previous = KEYS[KEYS.len() - 1];
    for &frame in KEYS.iter() {
        if hour <= frame.0 {
            let (a, b) = (previous, frame);
            let span = (b.0 - a.0).max(0.001);
            let t = ((hour - a.0) / span).clamp(0.0, 1.0);
            return (
                mix(a.1, b.1, t),
                mix(a.2, b.2, t),
                mix(a.3, b.3, t),
                a.4 + (b.4 - a.4) * t,
            );
        }
        previous = frame;
    }
    let first = KEYS[1];
    let last = KEYS[0];
    let t = ((hour - last.0) / (first.0 + 24.0 - last.0)).clamp(0.0, 1.0);
    (mix(last.1, first.1, t), mix(last.2, first.2, t), mix(last.3, first.3, t), last.4)
}

#[derive(Resource)]
pub struct Climate {
    /// Local time in hours, 0 to 24.
    pub hour: f32,
    /// Hours the clock advances per real second.
    pub rate: f32,
    /// The weather now being shown, easing towards `target`.
    pub weather: Weather,
    target: Weather,
    coverage: f32,
    density: f32,
    draw: f32,
    sun_strength: f32,
    rain: f32,
    snow: f32,
    roll_in: f32,
    seed: u64,
    /// Seconds since the hunt loaded.
    elapsed: f32,
    /// The area's own haze colour, from its original cloud sheet.
    base: Color,
}

impl Default for Climate {
    fn default() -> Self {
        let base = crate::game::atmosphere::Atmosphere::default().colour;
        Self {
            hour: START_HOUR,
            rate: 24.0 / DAY_SECONDS,
            weather: Weather::Clear,
            target: Weather::Clear,
            coverage: Weather::Clear.coverage(),
            density: Weather::Clear.density(),
            draw: Weather::Clear.draw(),
            sun_strength: Weather::Clear.sun(),
            rain: 0.0,
            snow: 0.0,
            roll_in: ROLL_MIN,
            seed: 0x00C1_0147_E5,
            elapsed: 0.0,
            base,
        }
    }
}

impl Climate {
    /// A hunt's climate, tinted by the area's own cloud sheet.
    pub fn new(base: Color) -> Self {
        Self { base, ..Self::default() }
    }

    /// The colours the sky shader draws with.
    pub fn palette(&self) -> Palette {
        let (mut zenith, mut horizon, face, stars) = keyframe(self.hour);
        // The island keeps its own cast: the sheet's colour pulls the horizon
        // and the cloud light towards it, strongest in daylight.
        let base = self.base.to_srgba();
        let base = [base.red, base.green, base.blue];
        let daylight = (self.sun_direction().y * 3.0).clamp(0.0, 1.0);
        horizon = mix(horizon, base, 0.26 * daylight);
        zenith = mix(zenith, base, 0.10 * daylight);
        // Weather washes the blue out of the sky and greys the horizon.
        let grey = (horizon[0] + horizon[1] + horizon[2]) / 3.0;
        let overcast = (self.coverage - 0.34) / 0.66;
        horizon = mix(horizon, [grey, grey, grey], overcast.clamp(0.0, 1.0) * 0.55);
        zenith = mix(zenith, [grey * 0.8, grey * 0.82, grey * 0.88], overcast.clamp(0.0, 1.0) * 0.35);

        let sun = Color::srgb(face[0], face[1], face[2]);
        let light = [
            (face[0] * 0.55 + base[0] * 0.45) * (0.75 + 0.35 * self.sun_strength),
            (face[1] * 0.55 + base[1] * 0.45) * (0.75 + 0.35 * self.sun_strength),
            (face[2] * 0.55 + base[2] * 0.45) * (0.75 + 0.35 * self.sun_strength),
        ];
        let cloud_light = Color::srgb(
            light[0].min(1.0),
            light[1].min(1.0),
            light[2].min(1.0),
        );
        // Under a heavy overcast the cloud's underside darkens, which is what
        // gives the layer its shape instead of a flat wall of grey.
        let floor = 0.38 - 0.16 * overcast.clamp(0.0, 1.0);
        let cloud_shade = Color::srgb(
            (light[0] * floor + 0.02).min(1.0),
            (light[1] * (floor + 0.02) + 0.025).min(1.0),
            (light[2] * (floor + 0.08) + 0.04).min(1.0),
        );

        Palette {
            zenith: Color::srgb(zenith[0], zenith[1], zenith[2]),
            horizon: Color::srgb(horizon[0], horizon[1], horizon[2]),
            sun,
            cloud_light,
            cloud_shade,
            stars: stars * (1.0 - overcast.clamp(0.0, 1.0) * 0.85),
        }
    }

    /// Where the sun is: it rises in the east at 06:00, is overhead at noon and
    /// sets in the west at 18:00, tilted a little towards the south.
    pub fn sun_direction(&self) -> Vec3 {
        let t = (self.hour - 6.0) / 12.0 * std::f32::consts::PI;
        Vec3::new(t.cos(), t.sin(), 0.32).normalize()
    }

    pub fn moon_direction(&self) -> Vec3 {
        -self.sun_direction() + Vec3::new(0.15, 0.0, -0.2)
    }

    /// The haze the world fades into: the horizon colour.
    pub fn haze(&self) -> Color {
        self.palette().horizon
    }

    /// Distance fade for this weather, in metres.
    pub fn draw_range(&self) -> (f32, f32) {
        (DRAW_START * self.draw, DRAW_END * self.draw)
    }

    /// The key light's colour and illuminance.
    pub fn light(&self) -> (Color, f32) {
        let palette = self.palette();
        let above = self.sun_direction().y;
        if above > -0.28 {
            // The sun keeps lighting the island for a while after it dips: that
            // is the warm light of dusk and the first warmth of dawn.
            let twilight = (above.max(-0.28) + 0.28) * 0.9;
            let strength = (0.05 + above.max(0.0) * 2.6 + twilight).clamp(0.05, 1.0);
            (palette.sun, 2_600.0 * strength * self.sun_strength * 0.85)
        } else {
            // Moonlight: cold and weak, but enough to read the island by.
            (Color::srgb(0.42, 0.52, 0.82), 240.0 * self.sun_strength)
        }
    }

    /// The light the sea glints with: the sun's direction and strength, or the
    /// moon's once the sun is down.
    pub fn glint(&self) -> Vec4 {
        let direction = self.sun_direction();
        if direction.y > 0.0 {
            let strength = (direction.y * 3.0).clamp(0.0, 1.0) * self.sun_strength;
            direction.extend(strength)
        } else {
            self.moon_direction()
                .normalize()
                .extend(0.22 * self.sun_strength)
        }
    }

    /// 0 to 1, how hard it is raining.
    pub fn rain(&self) -> f32 {
        self.rain
    }

    pub fn snow(&self) -> f32 {
        self.snow
    }

    /// Cloud cover, density and the seconds since the hunt loaded.
    pub fn clouds(&self) -> (f32, f32, f32) {
        (self.coverage, self.density, self.elapsed)
    }

    fn roll(&mut self) -> Weather {
        let pick = self.unit();
        let next = if pick < 0.42 {
            Weather::Clear
        } else if pick < 0.62 {
            Weather::Overcast
        } else if pick < 0.76 {
            Weather::Rain
        } else if pick < 0.88 {
            Weather::Snow
        } else {
            Weather::Storm
        };
        if next == self.weather {
            Weather::Overcast
        } else {
            next
        }
    }

    fn unit(&mut self) -> f32 {
        self.seed ^= self.seed << 13;
        self.seed ^= self.seed >> 7;
        self.seed ^= self.seed << 17;
        (self.seed >> 40) as f32 / (1u64 << 24) as f32
    }
}

/// Runs the clock, rolls the weather and eases the sky towards it.
pub fn advance(
    time: Res<Time>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    mut climate: ResMut<Climate>,
) {
    if pause.active || options.open {
        return;
    }
    let dt = time.delta_secs();
    climate.elapsed += dt;
    climate.hour = (climate.hour + dt * climate.rate).rem_euclid(24.0);

    climate.roll_in -= dt;
    if climate.roll_in <= 0.0 {
        let next = climate.roll();
        climate.target = next;
        climate.roll_in = ROLL_MIN + climate.unit() * (ROLL_MAX - ROLL_MIN);
    }

    // Ease every number over `TURN_TIME` so weather changes are a front moving
    // in rather than a switch being thrown.
    let k = (1.0 - (-dt / TURN_TIME).exp()).clamp(0.0, 1.0);
    let target = climate.target;
    climate.coverage += (target.coverage() - climate.coverage) * k;
    climate.density += (target.density() - climate.density) * k;
    climate.draw += (target.draw() - climate.draw) * k;
    climate.sun_strength += (target.sun() - climate.sun_strength) * k;
    climate.rain += (target.rain() - climate.rain) * k;
    climate.snow += (target.snow() - climate.snow) * k;
    if climate.rain < 0.004 {
        climate.rain = 0.0;
    }
    if climate.snow < 0.004 {
        climate.snow = 0.0;
    }
    if climate.coverage > target.coverage() + 0.02 {
        climate.weather = target;
    } else if climate.coverage < target.coverage() - 0.02 {
        climate.weather = target;
    }
}

/// Points the key light at the sun (or the moon) and sets its colour.
pub fn apply_light(
    climate: Res<Climate>,
    mut sun: Query<(&mut DirectionalLight, &mut Transform), With<Sun>>,
    mut fill: Query<&mut DirectionalLight, (With<SkyFill>, Without<Sun>)>,
    mut ambient: Query<&mut AmbientLight, With<Player>>,
) {
    let (colour, illuminance) = climate.light();
    let above = climate.sun_direction().y > 0.0;
    let direction = if above {
        climate.sun_direction()
    } else {
        climate.moon_direction().normalize()
    };
    for (mut light, mut transform) in &mut sun {
        light.color = colour;
        light.illuminance = illuminance;
        light.shadow_maps_enabled = illuminance > 150.0;
        transform.rotation = Quat::from_rotation_arc(Vec3::NEG_Z, -direction);
    }
    for mut light in &mut fill {
        light.color = if above {
            Color::srgb(0.62, 0.70, 0.86)
        } else {
            Color::srgb(0.30, 0.38, 0.62)
        };
        light.illuminance = 450.0 * climate.sun_strength * 0.6 + 40.0;
    }
    // Ambient light sits on the view in this Bevy: it is what fills the shaded
    // side of the island and cools it at night.
    for mut ambient in &mut ambient {
        let daylight = (climate.sun_direction().y * 3.0).clamp(0.0, 1.0);
        ambient.color = climate.haze();
        ambient.brightness = (70.0 + 300.0 * daylight) * climate.sun_strength.max(0.3);
    }
}

/// Gives the camera the haze colour and distance for this weather.
pub fn apply_fog(climate: Res<Climate>, mut camera: Query<&mut DistanceFog, With<Player>>) {
    let (start, end) = climate.draw_range();
    let colour = climate.haze();
    for mut fog in &mut camera {
        fog.color = colour;
        fog.falloff = bevy::pbr::FogFalloff::Linear { start, end };
    }
}

/// The wind the clouds and the precipitation follow, as a heading in radians.
pub fn wind(session: &HuntSession) -> (f32, f32) {
    (session.wind_angle, session.wind_speed)
}

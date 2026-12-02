//! Time of day and weather.
//!
//! The originals had one fixed sky per island: a gradient, a sun model and a
//! 256×256 cloud sheet. This module replaces both halves of that. A clock moves
//! the sun and moon across the sky, and the palette is computed from the sun's
//! elevation rather than from a table of hours — a blue zenith, a haze that
//! warms into an afterglow on the sun's side, an amber face at the horizon, a
//! navy night — then mixed towards grey by the weather.
//!
//! Weather follows the island rather than rolling the same dice everywhere. A
//! temperate island gets clear skies, rain, thunderstorms and ground fog; an
//! Ice Age island is under snow for the whole hunt, thickening into snow fog or
//! a blizzard. The numbers are the meteorological ones: the World Meteorological
//! Organization calls it fog below one kilometre of visibility, the US National
//! Weather Service calls it a blizzard at 35 mph of wind and a quarter mile of
//! visibility, thunderstorm rain runs at 20 mm/h and a flash lights the clouds
//! rather than the ground. See the per-variant methods for which figure drives
//! which value.

use bevy::light::{AmbientLight, DirectionalLight};
use bevy::pbr::DistanceFog;
use bevy::prelude::*;

use crate::game::atmosphere::{DRAW_END, DRAW_START};
use crate::game::player::Player;
use crate::game::terrain::MapKind;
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

/// What kind of island the hunt is on: which weathers it can have at all.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Regime {
    /// Carnivores and Carnivores 2: rain, storms, fog.
    Temperate,
    /// Ice Age: snow all hunt long, thickening into fog and blizzard.
    Glacial,
}

/// The sky presets.
///
/// `Clear` is the originals' own weather. The rest are the port's, built from
/// the same palette so they read as the same world; each one carries the
/// numbers a real sky would show (visibility, wind, precipitation) so the
/// effect is art-directed from data rather than tuned by eye.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Weather {
    Clear,
    Rain,
    Storm,
    Fog,
    Snow,
    SnowFog,
    Blizzard,
}

impl Weather {
    /// The weather's name, for the log and the scenario runner.
    pub fn label(self) -> &'static str {
        match self {
            Weather::Clear => "clear",
            Weather::Rain => "rain",
            Weather::Storm => "thunderstorm",
            Weather::Fog => "fog",
            Weather::Snow => "snow",
            Weather::SnowFog => "snow and fog",
            Weather::Blizzard => "blizzard",
        }
    }

    /// Whether this weather belongs to an Ice Age island.
    pub fn glacial(self) -> bool {
        matches!(self, Weather::Snow | Weather::SnowFog | Weather::Blizzard)
    }

    /// How much of the sky the cloud layer covers, 0 to 1.
    fn coverage(self) -> f32 {
        match self {
            Weather::Clear => 0.34,
            Weather::Rain => 0.93,
            Weather::Storm => 1.0,
            Weather::Fog => 0.72,
            Weather::Snow => 0.86,
            Weather::SnowFog => 0.93,
            Weather::Blizzard => 1.0,
        }
    }

    /// Optical thickness of the cloud layer.
    fn density(self) -> f32 {
        match self {
            Weather::Clear => 0.55,
            Weather::Rain => 1.15,
            Weather::Storm => 1.45,
            Weather::Fog => 0.9,
            Weather::Snow => 0.95,
            Weather::SnowFog => 1.05,
            Weather::Blizzard => 1.35,
        }
    }

    /// How far the eye can see, in metres, which is the distance the world
    /// fades into the haze.
    ///
    /// Fog is below a kilometre by the WMO's definition, and 360 m puts the
    /// treeline out of sight without erasing the island; a blizzard is the
    /// NWS's quarter mile (about 400 m) closed a little further by the snow in
    /// the air; snow with fog sits between them. Rain and storms keep a few
    /// hundred metres more than that, which is what heavy rain does to a view.
    fn visibility(self) -> f32 {
        match self {
            Weather::Clear => DRAW_END,
            Weather::Rain => 760.0,
            Weather::Storm => 560.0,
            Weather::Fog => 170.0,
            Weather::Snow => 820.0,
            Weather::SnowFog => 260.0,
            Weather::Blizzard => 400.0,
        }
    }

    /// Multiplier on the sun's light.
    fn sun(self) -> f32 {
        match self {
            Weather::Clear => 1.0,
            Weather::Rain => 0.30,
            Weather::Storm => 0.20,
            Weather::Fog => 0.40,
            Weather::Snow => 0.45,
            Weather::SnowFog => 0.35,
            Weather::Blizzard => 0.22,
        }
    }

    /// How hard it rains, 0 to 1. A thunderstorm's rain rate is around
    /// 20 mm/h, several times a steady rain's, which is why it is the top of
    /// the scale rather than a separate one.
    fn rain(self) -> f32 {
        match self {
            Weather::Rain => 0.8,
            Weather::Storm => 1.0,
            _ => 0.0,
        }
    }

    /// How hard it snows, 0 to 1. Every Ice Age weather snows: the quiet one
    /// is the lightest, the blizzard the heaviest.
    fn snow(self) -> f32 {
        match self {
            Weather::Snow => 0.55,
            Weather::SnowFog => 0.45,
            Weather::Blizzard => 1.0,
            _ => 0.0,
        }
    }

    /// Multiplier on the dials' wind. The NWS calls it a blizzard at a
    /// sustained 35 mph, about 16 m/s, and the dials blow at 10 m/s, so the
    /// blizzard runs at 1.7 times the wind the hunter feels.
    fn wind(self) -> f32 {
        match self {
            Weather::Clear => 1.0,
            Weather::Rain => 1.2,
            Weather::Storm => 1.4,
            Weather::Fog => 0.7,
            Weather::Snow => 1.1,
            Weather::SnowFog => 1.3,
            Weather::Blizzard => 1.7,
        }
    }

    /// How thick the air pools in the valleys, 0 to 1: ground fog is the
    /// valley mist turned all the way up.
    fn mist(self) -> f32 {
        match self {
            Weather::Clear => 0.45,
            Weather::Rain => 0.6,
            Weather::Storm => 0.7,
            Weather::Fog => 1.0,
            Weather::Snow => 0.55,
            Weather::SnowFog => 0.95,
            Weather::Blizzard => 0.85,
        }
    }

    /// Storms are the weather that throws lightning.
    fn lightning(self) -> bool {
        self == Weather::Storm
    }
}

/// How much the weather shortens a species' senses. Each is a multiplier on the
/// animal's own numbers: a sight of 0.25 means it has to be four times as close
/// to see the hunter, and a scent of 0.4 means the nose carries a quarter as far.
///
/// The figures follow what the weather does to the air. Fog cuts sight hardest
/// and leaves scent almost alone; rain washes scent out of the air and masks
/// sound, which shortens hearing as well as smell; snow dims sight, deadens
/// sound and holds scent down; a blizzard does all three at once.
#[derive(Clone, Copy, Debug)]
pub struct Senses {
    pub look: f32,
    pub smell: f32,
    pub hear: f32,
}

/// The sky's colours for this moment: everything the dome shader is given.
///
/// None of it comes from an original sky bitmap. The colours are worked out from
/// where the sun is — a blue zenith by day, a haze that warms as the sun goes
/// down, an amber face near the horizon, a deep navy night — and then mixed
/// towards the weather's grey, so every hour and every front falls out of the
/// same handful of numbers.
pub struct Palette {
    pub zenith: Color,
    pub horizon: Color,
    pub sun: Color,
    pub cloud_light: Color,
    pub cloud_shade: Color,
    /// Light for the island itself: the haze by day, a cold blue at night so a
    /// night hunt is still readable.
    pub ambient: Color,
    pub stars: f32,
    /// The warm light the horizon takes near sunrise and sunset, and how much of
    /// it there is. The shader leans it towards the sun, so the west burns while
    /// the east stays cool.
    pub dusk: Color,
    pub dusk_amount: f32,
    /// How bright the horizon band and the sun's halo are.
    pub glow: f32,
    /// The colour the world fades into: the horizon, paler as the visibility
    /// closes in, because fog and falling snow are white where haze is blue.
    pub fog: Color,
    /// 0 on a clear day, 1 in a storm.
    pub overcast: f32,
    /// 0 to 1: how bright the current lightning flash is. A storm's flash
    /// lights the cloud sheet from inside rather than being drawn as a bolt.
    pub lightning: f32,
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn blend(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn rgb(colour: [f32; 3]) -> Color {
    Color::srgb(colour[0], colour[1], colour[2])
}

#[derive(Resource)]
pub struct Climate {
    /// Local time in hours, 0 to 24.
    pub hour: f32,
    /// Hours the clock advances per real second.
    pub rate: f32,
    /// Which island's weather this hunt can have.
    pub regime: Regime,
    /// The weather now being shown, easing towards `target`.
    pub weather: Weather,
    target: Weather,
    coverage: f32,
    density: f32,
    sun_strength: f32,
    rain: f32,
    snow: f32,
    /// How far the eye sees, in metres, easing with the weather.
    visibility: f32,
    /// Multiplier on the dials' wind, easing with the weather.
    wind: f32,
    /// The wind the sky, the fall and the animals' noses all follow: a heading
    /// in radians, a speed in metres a second, and the gust on it. It opens at
    /// the dials' setting and veers and gusts through the hunt.
    heading: f32,
    speed: f32,
    gust: f32,
    wind_seeded: bool,
    /// Valley mist strength, easing with the weather.
    mist: f32,
    /// Metres the cloud field has drifted with the wind. Kept in the climate
    /// because the sky and the ground's cloud shadows have to move together.
    drift: Vec2,
    /// Seconds until the next weather roll.
    roll_in: f32,
    seed: u64,
    /// Seconds since the hunt loaded.
    elapsed: f32,
    /// Brightness of the current lightning flash, 0 to 1.
    bolt: f32,
    /// Re-strikes still to come in this flash, and the seconds until the next.
    flickers: u8,
    flicker_in: f32,
    /// Seconds until the next bolt.
    bolt_in: f32,
}

impl Default for Climate {
    fn default() -> Self {
        Self {
            hour: START_HOUR,
            rate: 24.0 / DAY_SECONDS,
            regime: Regime::Temperate,
            weather: Weather::Clear,
            target: Weather::Clear,
            coverage: Weather::Clear.coverage(),
            density: Weather::Clear.density(),
            sun_strength: Weather::Clear.sun(),
            rain: 0.0,
            snow: 0.0,
            visibility: Weather::Clear.visibility(),
            wind: Weather::Clear.wind(),
            heading: 0.0,
            speed: 0.0,
            gust: 1.0,
            wind_seeded: false,
            mist: Weather::Clear.mist(),
            drift: Vec2::ZERO,
            roll_in: ROLL_MIN,
            seed: 0x00C1_0147_E5,
            elapsed: 0.0,
            bolt: 0.0,
            flickers: 0,
            flicker_in: 0.0,
            bolt_in: 3.0,
        }
    }
}

impl Climate {
    /// The climate a hunt on this island opens with.
    ///
    /// An Ice Age hunt starts in snow and stays in it: its three weathers are
    /// all snow, and the worst of them is decided when the front turns.
    pub fn for_map(kind: MapKind) -> Self {
        let regime = if kind == MapKind::IceAge {
            Regime::Glacial
        } else {
            Regime::Temperate
        };
        let first = match regime {
            Regime::Glacial => Weather::Snow,
            Regime::Temperate => Weather::Clear,
        };
        let mut climate = Climate {
            regime,
            ..Default::default()
        };
        // The seed varies with the island so two hunts do not open on the same
        // roll.
        climate.seed ^= (kind as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        climate.set(first);
        climate
    }

    /// Shows a weather at once, easing nothing. The scenario runner uses this
    /// to photograph a fog bank or a bolt without waiting out a front.
    pub fn force(&mut self, weather: Weather) {
        self.regime = if weather.glacial() {
            Regime::Glacial
        } else {
            Regime::Temperate
        };
        self.set(weather);
        self.bolt_in = 1.0;
    }

    /// Fires a bolt this instant. Only the scenario runner uses it: a still
    /// picture of a storm needs the flash held rather than caught.
    pub fn strike(&mut self) {
        self.bolt = 1.0;
        self.flickers = 0;
    }

    /// Puts every eased value where this weather wants it.
    fn set(&mut self, weather: Weather) {
        self.weather = weather;
        self.target = weather;
        self.coverage = weather.coverage();
        self.density = weather.density();
        self.sun_strength = weather.sun();
        self.rain = weather.rain();
        self.snow = weather.snow();
        self.visibility = weather.visibility();
        self.wind = weather.wind();
        self.mist = weather.mist();
    }

    /// The colours the sky shader draws with.
    pub fn palette(&self) -> Palette {
        let elevation = self.sun_direction().y;
        let day = smoothstep(-0.16, 0.14, elevation);
        // Warm light while the sun sits on the horizon: gone once it is well
        // under it, and gone again once it is well up.
        let twilight = (1.0 - smoothstep(0.0, 0.24, elevation.abs()))
            * smoothstep(-0.20, -0.03, elevation);
        let overcast = ((self.coverage - 0.34) / 0.66).clamp(0.0, 1.0);

        const ZENITH_DAY: [f32; 3] = [0.13, 0.32, 0.72];
        const ZENITH_NIGHT: [f32; 3] = [0.010, 0.016, 0.040];
        const HORIZON_DAY: [f32; 3] = [0.60, 0.71, 0.84];
        const HORIZON_NIGHT: [f32; 3] = [0.032, 0.046, 0.082];
        const WARM: [f32; 3] = [1.00, 0.40, 0.16];

        let mut zenith = blend(ZENITH_NIGHT, ZENITH_DAY, day);
        let mut horizon = blend(HORIZON_NIGHT, HORIZON_DAY, day);
        // The base horizon stays the haze's own colour: the sunset colour rides
        // in `dusk` and is mixed in towards the sun alone, so the sky opposite
        // it keeps the cool blue of a real evening and the zenith stays deep.
        zenith = blend(zenith, blend(WARM, zenith, 0.85), twilight * 0.06);
        let dusk = blend(WARM, horizon, 0.18);

        // Weather washes the blue out of the sky: the haze goes grey and the
        // zenith flattens down towards it.
        let grey = (horizon[0] + horizon[1] + horizon[2]) / 3.0;
        let mist = [
            grey * 1.04 + 0.05 * day,
            grey * 1.05 + 0.045 * day,
            grey * 1.06 + 0.04 * day,
        ];
        horizon = blend(horizon, mist, overcast * 0.80);
        zenith = blend(zenith, [grey * 0.76, grey * 0.78, grey * 0.84], overcast * 0.72);

        // The sun's own colour: white overhead, amber as it drops.
        let face = blend([1.0, 0.96, 0.90], [1.0, 0.52, 0.20], twilight);
        // Clouds are lit by that face and by the sky they sit in, and the
        // weather decides how much of it reaches them.
        // A clear sky lights its clouds with the sun's own face; under a front
        // they are lit by the grey lid above them instead, so rain reads as a
        // bright overcast rather than a black one. At night both are dark
        // silhouettes with only a faint edge of moonlight.
        let sun_lit = [
            face[0] * 0.60 + horizon[0] * 0.40,
            face[1] * 0.58 + horizon[1] * 0.42,
            face[2] * 0.56 + horizon[2] * 0.44,
        ];
        let lid = [grey * 0.95 + 0.05, grey * 0.97 + 0.05, grey + 0.06];
        let under = blend(sun_lit, lid, overcast * 0.75);
        let lit_by = (0.10 + 0.90 * day) * (0.55 + 0.45 * self.sun_strength);
        let mut cloud_light = [under[0] * lit_by, under[1] * lit_by, under[2] * lit_by];
        let floor = 0.34 - 0.18 * overcast;
        let cloud_shade = [
            cloud_light[0] * floor + horizon[0] * 0.10,
            cloud_light[1] * (floor + 0.02) + horizon[1] * 0.10,
            cloud_light[2] * (floor + 0.05) + horizon[2] * 0.12,
        ];

        // A bolt lights the inside of the cloud deck: the sheet jumps to a cold
        // blue-white while its base stays dark, which is how sheet lightning
        // reads from underneath.
        let flash = self.bolt;
        if flash > 0.001 {
            cloud_light = [
                cloud_light[0] + 0.30 * flash,
                cloud_light[1] + 0.34 * flash,
                cloud_light[2] + 0.44 * flash,
            ];
            horizon[0] += 0.05 * flash;
            horizon[1] += 0.06 * flash;
            horizon[2] += 0.08 * flash;
        }

        // Fog and snow in the air are a pale grey veil over the horizon, not
        // the blue haze of a clear day; the closer the visibility, the whiter.
        let murk = 1.0 - smoothstep(600.0, 1_100.0, self.visibility);
        let pale = [
            0.10 + 0.78 * day,
            0.11 + 0.80 * day,
            0.13 + 0.84 * day,
        ];
        let fog = blend(horizon, pale, murk * 0.75);

        Palette {
            zenith: rgb(zenith),
            horizon: rgb(horizon),
            sun: rgb(face),
            cloud_light: rgb(cloud_light),
            cloud_shade: rgb(cloud_shade),
            ambient: rgb(blend([0.13, 0.16, 0.26], horizon, day * 0.85)),
            stars: (1.0 - day) * (1.0 - overcast * 0.9) * (1.0 - flash * 0.85),
            dusk: rgb(dusk),
            dusk_amount: twilight,
            glow: (0.45 + 1.35 * twilight) * (1.0 - overcast * 0.75),
            fog: rgb(fog),
            overcast,
            lightning: flash,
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
        self.palette().fog
    }

    /// Distance fade for this weather, in metres. The haze begins early in fog
    /// and closes in with the visibility the weather allows.
    pub fn draw_range(&self) -> (f32, f32) {
        let end = self.visibility;
        // Fog is a veil from a few paces out, not a haze that only shows at a
        // couple of hundred metres. Anything under a kilometre starts early.
        let start = if end < 900.0 { end * 0.05 } else { end * 0.16 };
        let start = start.min(DRAW_START);
        (start.max(8.0), end)
    }

    /// Extinction coefficient for the current visibility, in reciprocal
    /// metres. Koschmieder's relation: 3.912/visibility is the density at which
    /// contrast falls to the 2% that defines the visibility distance, and an
    /// exponential fade is what makes fog thick at forty metres instead of
    /// starting politely at the horizon.
    pub fn fog_density(&self) -> f32 {
        3.912 / self.visibility.max(1.0)
    }

    /// The key light's colour and illuminance.
    pub fn light(&self) -> (Color, f32) {
        let palette = self.palette();
        let above = self.sun_direction().y;
        let flash = self.bolt;
        let lightning = Color::srgb(0.86, 0.90, 1.0);
        if above > -0.28 {
            // The sun keeps lighting the island for a while after it dips: that
            // is the warm light of dusk and the first warmth of dawn.
            let twilight = (above.max(-0.28) + 0.28) * 0.9;
            let strength = (0.05 + above.max(0.0) * 2.6 + twilight).clamp(0.05, 1.0);
            let base = 2_600.0 * strength * self.sun_strength * 0.85;
            let colour = mix_colour(palette.sun, lightning, flash * 0.7);
            (colour, base + flash * 3_500.0)
        } else {
            // Moonlight: cold and weak, but enough to read the island by.
            (
                lightning,
                (240.0 * self.sun_strength + flash * 3_500.0).max(0.0),
            )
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

    /// How hard it snows right now. Only an Ice Age island has the weather for
    /// it: a temperate front never rolls a glacial one, and this makes sure a
    /// stale value or a forced weather cannot put flakes over a Jurassic
    /// forest either.
    pub fn snow(&self) -> f32 {
        if self.regime != Regime::Glacial {
            return 0.0;
        }
        self.snow
    }

    /// Cloud cover, density and the seconds since the hunt loaded.
    pub fn clouds(&self) -> (f32, f32, f32) {
        (self.coverage, self.density, self.elapsed)
    }

    /// What the weather is doing to the animals' senses right now.
    pub fn senses(&self) -> Senses {
        let (look, smell, hear) = match self.weather {
            Weather::Clear => (1.0, 1.0, 1.0),
            Weather::Rain => (0.65, 0.45, 0.70),
            Weather::Storm => (0.45, 0.30, 0.55),
            Weather::Fog => (0.25, 0.85, 0.90),
            Weather::Snow => (0.70, 0.55, 0.70),
            Weather::SnowFog => (0.40, 0.40, 0.60),
            Weather::Blizzard => (0.20, 0.25, 0.45),
        };
        Senses { look, smell, hear }
    }

    /// How much the wind is strengthened over the dials' reading.
    pub fn wind_boost(&self) -> f32 {
        self.wind
    }

    /// The wind the sky, the fall and the animals share, in metres a second.
    /// Every system reads this one vector, so the rain slants the way the
    /// scent drifts and the clouds cross the sky the same way.
    pub fn wind_vector(&self) -> Vec3 {
        Vec3::new(self.heading.sin(), 0.0, -self.heading.cos()) * self.speed
    }

    /// The wind's heading, in radians.
    pub fn wind_heading(&self) -> f32 {
        self.heading
    }

    /// The wind's speed, gusts included, in metres a second.
    pub fn wind_speed(&self) -> f32 {
        self.speed
    }

    /// The gust on the mean wind: 1.0 at the mean, up and down as it breathes.
    pub fn gust(&self) -> f32 {
        self.gust
    }

    /// How thick the valley mist is right now.
    pub fn mist(&self) -> f32 {
        self.mist
    }

    /// Metres the cloud field has drifted. The ground's cloud shadows use the
    /// same figure, so they move under the sky's own clouds.
    pub fn drift(&self) -> Vec2 {
        self.drift
    }

    /// How much daylight buries a muzzle flash: 0 in the dark, 1 with the sun
    /// high over a clear island. The powder's light is the same lamp whatever
    /// the hour, so this is what scales it — a burst that paints the ground at
    /// dawn is nothing against the sun, and a burst at noon that lights the
    /// ground is a film effect rather than a gun.
    pub fn daylight(&self) -> f32 {
        let elevation = (self.sun_direction().y * 2.2).clamp(0.0, 1.0);
        (elevation * self.sun_strength).clamp(0.0, 1.0)
    }

    /// How strongly the cloud layer should darken the ground, 0 to 1.
    pub fn cloud_shadow(&self) -> f32 {
        // The covers are thickest under a front, and a high sun casts the
        // sharpest shadows.
        let daylight = (self.sun_direction().y * 2.2).clamp(0.0, 1.0);
        (self.coverage * daylight * 1.5).clamp(0.0, 0.85)
    }

    /// How much snow lies on the ground, 0 to 1. Ice Age islands are under
    /// snow all hunt; the fall thickens it.
    pub fn ground_snow(&self) -> f32 {
        if self.regime != Regime::Glacial {
            return 0.0;
        }
        (0.30 + 0.40 * self.snow).clamp(0.0, 0.70)
    }

    /// The brightness of the current lightning flash.
    pub fn lightning(&self) -> f32 {
        self.bolt
    }

    fn roll(&mut self) -> Weather {
        let pick = self.unit();
        let next = match self.regime {
            Regime::Temperate => {
                if pick < 0.40 {
                    Weather::Clear
                } else if pick < 0.68 {
                    Weather::Rain
                } else if pick < 0.86 {
                    Weather::Storm
                } else {
                    Weather::Fog
                }
            }
            Regime::Glacial => {
                if pick < 0.50 {
                    Weather::Snow
                } else if pick < 0.76 {
                    Weather::SnowFog
                } else {
                    Weather::Blizzard
                }
            }
        };
        if next == self.weather {
            // Never roll the weather that is already running: the front has to
            // move somewhere, even if it is only to the next preset.
            match self.regime {
                Regime::Temperate => match next {
                    Weather::Clear => Weather::Rain,
                    Weather::Rain => Weather::Storm,
                    Weather::Storm => Weather::Fog,
                    _ => Weather::Clear,
                },
                Regime::Glacial => match next {
                    Weather::Snow => Weather::SnowFog,
                    Weather::SnowFog => Weather::Blizzard,
                    _ => Weather::Snow,
                },
            }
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

fn mix_colour(a: Color, b: Color, t: f32) -> Color {
    let a = a.to_linear();
    let b = b.to_linear();
    Color::LinearRgba(bevy::color::LinearRgba::new(
        a.red + (b.red - a.red) * t,
        a.green + (b.green - a.green) * t,
        a.blue + (b.blue - a.blue) * t,
        a.alpha + (b.alpha - a.alpha) * t,
    ))
}

/// Runs the clock, rolls the weather and eases the sky towards it.
pub fn advance(
    time: Res<Time>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    session: Res<HuntSession>,
    mut climate: ResMut<Climate>,
) {
    if pause.active || options.open {
        return;
    }
    let dt = time.delta_secs();
    climate.elapsed += dt;
    climate.hour = (climate.hour + dt * climate.rate).rem_euclid(24.0);

    // The dials set the wind the hunt opens with; after that it veers and
    // gusts, and every system that cares about wind reads the same vector.
    // A slow swing either side of the dials' heading is what makes the rain's
    // slant drift across the view, and the gusts are what thicken and thin it.
    if !climate.wind_seeded {
        climate.heading = session.wind_angle;
        climate.speed = session.wind_speed;
        climate.wind_seeded = true;
    }
    let t = climate.elapsed;
    // The originals wander `Wind.alpha` by a random step every other frame, so
    // the needle creeps rather than swings. The same wander is walked on the
    // dials' heading (see `dials::drift`); this is the slower weather above it,
    // a few tens of degrees either side, fast enough that a hunt's wind is
    // seen to shift within a minute.
    let veer = 0.20 * (t * 0.035).sin() + 0.08 * (t * 0.090).sin();
    climate.heading = session.wind_angle + veer;
    let front = (climate.wind - 1.0).clamp(0.0, 0.8);
    let gust = 0.10 + 0.22 * front;
    climate.gust = 1.0 + gust * (t * 0.47).sin() * (t * 0.19).cos();
    climate.speed = session.wind_speed * climate.wind * climate.gust;

    // The cloud field and the ground's cloud shadows ride the same wind, which
    // a blizzard strengthens far past the dials' reading.
    let drift = dt * climate.speed * 1.1;
    let along = Vec2::new(climate.heading.cos(), climate.heading.sin());
    climate.drift += along * drift;

    climate.roll_in -= dt;
    if climate.roll_in <= 0.0 {
        let next = climate.roll();
        if next != climate.target {
            info!(
                "weather: {} rolling in, {:.0} m of visibility",
                next.label(),
                next.visibility()
            );
        }
        climate.target = next;
        climate.roll_in = ROLL_MIN + climate.unit() * (ROLL_MAX - ROLL_MIN);
    }

    // Ease every number over `TURN_TIME` so weather changes are a front moving
    // in rather than a switch being thrown.
    let k = (1.0 - (-dt / TURN_TIME).exp()).clamp(0.0, 1.0);
    let target = climate.target;
    climate.coverage += (target.coverage() - climate.coverage) * k;
    climate.density += (target.density() - climate.density) * k;
    climate.sun_strength += (target.sun() - climate.sun_strength) * k;
    climate.rain += (target.rain() - climate.rain) * k;
    climate.snow += (target.snow() - climate.snow) * k;
    climate.visibility += (target.visibility() - climate.visibility) * k;
    climate.wind += (target.wind() - climate.wind) * k;
    climate.mist += (target.mist() - climate.mist) * k;
    if climate.rain < 0.004 {
        climate.rain = 0.0;
    }
    if climate.snow < 0.004 {
        climate.snow = 0.0;
    }
    if (climate.coverage - target.coverage()).abs() < 0.02 {
        climate.weather = target;
    }

    // A bolt is a pulse, not a light: it decays in a fifth of a second and is
    // re-struck once or twice, which is what a flash looks like from a distance.
    climate.bolt = (climate.bolt - dt * 5.5).max(0.0);
    if climate.flickers > 0 {
        climate.flicker_in -= dt;
        if climate.flicker_in <= 0.0 {
            climate.bolt = 0.5 + 0.5 * climate.unit();
            climate.flickers -= 1;
            climate.flicker_in = 0.05 + 0.09 * climate.unit();
        }
    }
    let storming = target.lightning() && climate.coverage > 0.9;
    if storming {
        climate.bolt_in -= dt;
        if climate.bolt_in <= 0.0 {
            climate.bolt = 1.0;
            climate.flickers = (climate.unit() * 3.0) as u8;
            climate.flicker_in = 0.06 + 0.10 * climate.unit();
            climate.bolt_in = 4.0 + 14.0 * climate.unit();
        }
    } else {
        climate.bolt_in = 1.5;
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
    let daylight = (climate.sun_direction().y * 3.0).clamp(0.0, 1.0);
    let ambient_colour = climate.palette().ambient;
    for mut ambient in &mut ambient {
        ambient.color = ambient_colour;
        ambient.brightness = (70.0 + 300.0 * daylight) * climate.sun_strength.max(0.3)
            + climate.lightning() * 900.0;
    }
}

/// Gives the camera the haze colour and distance for this weather.
pub fn apply_fog(climate: Res<Climate>, mut camera: Query<&mut DistanceFog, With<Player>>) {
    let colour = climate.haze();
    for mut fog in &mut camera {
        fog.color = colour;
        fog.falloff = bevy::pbr::FogFalloff::Exponential {
            density: climate.fog_density(),
        };
    }
}


#[cfg(test)]
mod tests {
    use super::*;

    fn rolled(regime: Regime, rolls: usize) -> Vec<Weather> {
        let mut climate = Climate {
            regime,
            ..Default::default()
        };
        (0..rolls)
            .map(|_| {
                let next = climate.roll();
                climate.weather = next;
                next
            })
            .collect()
    }

    #[test]
    fn an_ice_age_hunt_opens_in_snow() {
        let climate = Climate::for_map(MapKind::IceAge);
        assert_eq!(climate.weather, Weather::Snow);
        assert_eq!(climate.regime, Regime::Glacial);
        assert!(climate.snow() > 0.0);
        assert!(climate.ground_snow() > 0.0);
    }

    #[test]
    fn a_temperate_hunt_opens_clear_and_never_snows() {
        let climate = Climate::for_map(MapKind::Carnivores2);
        assert_eq!(climate.weather, Weather::Clear);
        assert_eq!(climate.ground_snow(), 0.0);
        for weather in rolled(Regime::Temperate, 400) {
            assert!(!weather.glacial(), "temperate rolled {:?}", weather);
            assert_eq!(weather.snow(), 0.0);
        }
    }

    #[test]
    fn ice_age_weather_always_snows() {
        for weather in rolled(Regime::Glacial, 400) {
            assert!(weather.glacial(), "glacial rolled {:?}", weather);
            assert!(weather.snow() >= 0.4, "{:?} snows too lightly", weather);
            assert!(weather.visibility() <= 900.0);
        }
    }

    #[test]
    fn fog_is_below_a_kilometre_and_a_blizzard_is_the_nws_figure() {
        // WMO: fog is a visibility under 1 km.
        assert!(Weather::Fog.visibility() < 1_000.0);
        assert!(Weather::SnowFog.visibility() < 1_000.0);
        // NWS: a blizzard is 35 mph of wind and a quarter mile of visibility.
        assert!(Weather::Blizzard.wind() * 10.0 >= 15.6);
        assert!(Weather::Blizzard.visibility() <= 400.0);
    }

    #[test]
    fn a_front_closes_the_horizon() {
        let clear = Climate::for_map(MapKind::Carnivores);
        let mut fogged = Climate::for_map(MapKind::Carnivores);
        fogged.force(Weather::Fog);
        assert!(fogged.draw_range().1 < clear.draw_range().1);
        assert!(fogged.mist() > clear.mist());
        // Snow is the thickest fall, and a blizzard the worst of the three.
        assert!(Weather::Blizzard.snow() > Weather::SnowFog.snow());
    }
}

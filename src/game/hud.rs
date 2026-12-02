use bevy::image::{ImageFilterMode, ImageSampler};
use bevy::prelude::*;
use bevy::ui::RepeatedGridTrack;

use crate::content;
use crate::game::binocular::Binoculars;
use crate::game::calls::{self, Calls};
use crate::game::weapon;
use crate::game::{HuntSession, HuntWorld, MAX_HEALTH};
use crate::states::Screen;
use bevy::ui_widgets::{Activate, Button, observe};
use crate::states::HuntSelection;

/// One original bullet icon in the top-left ammo strip.
#[derive(Component)]
pub struct BulletIcon(pub usize);

/// The strip itself: it wraps one row per magazine, so a double load shows
/// two rows of rounds and the hunter can see when a load is spent.
#[derive(Component)]
pub struct AmmoStrip;

/// The health bar's backing node; the originals hide it at full health.
#[derive(Component)]
pub struct HealthBar;

/// Fill width of the health bar, driven by the hunt session.
#[derive(Component)]
pub struct HealthFill;

/// The scoped rifle's cross. The originals only draw `Render_Cross` for the
/// optical weapon (`TargetWeapon == 2`), at the scope's centre.
#[derive(Component)]
pub struct OpticCross;

/// The `ScanLifeForms` readout beside the binoculars' reticle.
#[derive(Component)]
pub struct LifePanel;

/// One line of that readout.
#[derive(Component, Clone, Copy, PartialEq, Eq)]
pub enum LifeLine {
    Name,
    Weight,
    Distance,
}

/// The selected call's icon, top right while `ChCallTime` runs.
#[derive(Component)]
pub struct CallIcon;

const MAX_ICONS: usize = 16;

/// Original `Render_Cross` colour: 50 % alpha dark blue.
const CROSSHAIR: Color = Color::srgba(0.0, 0.0, 0.06, 0.5);

pub fn spawn(
    mut commands: Commands,
    assets: Res<AssetServer>,
    selection: Res<HuntSelection>,
) {
    let data = weapon::data(selection.primary());

    commands.spawn((
        HuntWorld,
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            ..default()
        },
        children![
            bullets(&assets, data),
            health_bar(),
            crosshair(),
            life_panel(),
            call_icon()
        ],
    ));
}

/// `Render_LifeInfo`: the name, weight and range of whatever the binoculars are
/// on, at `VideoCX + WinW/64, VideoCY + WinH/6.8`, in the original's green.
fn life_panel() -> impl Bundle {
    const INK: Color = Color::srgb(0.0, 0.69, 0.0);
    let line = |kind: LifeLine, size: f32| {
        (
            kind,
            Text::new(""),
            TextFont {
                font_size: FontSize::Px(size),
                ..default()
            },
            TextColor(INK),
        )
    };
    (
        LifePanel,
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            left: percent(50.0 + 100.0 / 64.0),
            top: percent(50.0 + 100.0 / 6.8),
            flex_direction: FlexDirection::Column,
            row_gap: px(6),
            ..default()
        },
        children![
            line(LifeLine::Name, 16.0),
            line(LifeLine::Weight, 13.0),
            line(LifeLine::Distance, 13.0),
        ],
    )
}

/// `DrawPicture(WinW - 10 - icon.W, 7, CallIcon)`.
fn call_icon() -> impl Bundle {
    (
        CallIcon,
        Visibility::Hidden,
        ImageNode::default(),
        Node {
            position_type: PositionType::Absolute,
            right: Val::Vw(10.0 * 100.0 / 640.0),
            top: Val::Vh(7.0 * 100.0 / 480.0),
            ..default()
        },
    )
}

/// Original ammo strip: one `WEPPIC/bullet*.tga` per round at the top left.
fn bullets(assets: &AssetServer, data: &weapon::WeaponData) -> impl Bundle {
    let (width, height) = data.bullet_size;
    let mut icons = Vec::new();
    for index in 0..MAX_ICONS {
        icons.push((
            BulletIcon(index),
            ImageNode::new(assets.load(data.bullet)),
            // Native pixels at the original 480-line resolution.
            Node {
                width: Val::Vh(width * 100.0 / 480.0),
                height: Val::Vh(height * 100.0 / 480.0),
                ..default()
            },
            Visibility::Hidden,
        ));
    }

    (
        AmmoStrip,
                Node {
            position_type: PositionType::Absolute,
            top: Val::Vh(5.0 * 100.0 / 480.0),
            left: Val::Vw(6.0 * 100.0 / 640.0),
            // One magazine to a row, as the console's strip does. A grid of
            // columns rather than a wrapping row of icons: the icons are sized
            // in viewport units, and once the layout rounds them a wrapping row
            // can fit one fewer than the magazine and leave a single column of
            // shells at some window sizes.
            display: Display::Grid,
            grid_template_columns: RepeatedGridTrack::auto(data.magazine.max(1) as u16),
            ..default()
        },
        Children::spawn(SpawnIter(icons.into_iter())),
    )
}

/// Original `RenderHealthBar`: a thin bar in the top-right, red through green,
/// hidden while the hunter is unhurt.
fn health_bar() -> impl Bundle {
    (
        HealthBar,
        Visibility::Hidden,
        Node {
            position_type: PositionType::Absolute,
            top: percent(2.5),
            right: percent(5),
            width: percent(25),
            height: Val::Vh(4.0 * 100.0 / 480.0),
            ..default()
        },
        children![(
            HealthFill,
            Node {
                width: percent(100),
                height: percent(100),
                ..default()
            },
            BackgroundColor(Color::srgb(0.0, 0.63, 0.05)),
        )],
    )
}

fn crosshair() -> impl Bundle {
    (
        Node {
            position_type: PositionType::Absolute,
            width: percent(100),
            height: percent(100),
            align_items: AlignItems::Center,
            justify_content: JustifyContent::Center,
            ..default()
        },
        children![
            (
                OpticCross,
                Node {
                    position_type: PositionType::Absolute,
                    width: Val::Vw(100.0 / 6.0),
                    height: px(1),
                    ..default()
                },
                BackgroundColor(CROSSHAIR),
                Visibility::Hidden,
            ),
            (
                OpticCross,
                Node {
                    position_type: PositionType::Absolute,
                    width: px(1),
                    height: Val::Vw(100.0 / 6.0),
                    ..default()
                },
                BackgroundColor(CROSSHAIR),
                Visibility::Hidden,
            ),
        ],
    )
}

/// The bullet icons are native pixel art: nearest sampling keeps them crisp
/// instead of smearing 9x24 shells into a dark block as the window scales.
pub fn crisp_ammo(
    icons: Query<&ImageNode, With<BulletIcon>>,
    mut images: ResMut<Assets<Image>>,
) {
    for icon in &icons {
        let Some(mut image) = images.get_mut(&icon.image) else {
            continue;
        };
        let nearest = matches!(
            &image.sampler,
            ImageSampler::Descriptor(descriptor)
                if descriptor.mag_filter == ImageFilterMode::Nearest
        );
        if !nearest {
            image.sampler = ImageSampler::nearest();
        }
    }
}

/// Fills the binocular readout and the call icon. Separate from [`update`] so
/// both systems can drive visibility queries of their own.
pub fn readout(
    binoculars: Res<Binoculars>,
    calls: Res<Calls>,
    assets: Res<AssetServer>,
    mut lines: Query<(&LifeLine, &mut Text)>,
    mut panel: Query<&mut Visibility, (With<LifePanel>, Without<CallIcon>)>,
    mut icon: Query<(&mut ImageNode, &mut Visibility), (With<CallIcon>, Without<LifePanel>)>,
    mut shown: Local<Option<usize>>,
) {
    let scan = binoculars.scan();
    for mut visibility in &mut panel {
        *visibility = if scan.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    for (line, mut text) in &mut lines {
        let value = match (line, scan) {
            (LifeLine::Name, Some(scan)) => content::SPECIES[scan.species].name.to_string(),
            (LifeLine::Weight, Some(scan)) if content::SPECIES[scan.species].mass > 0.0 => {
                format!("Weight: {:.2}T", scan.weight)
            }
            (LifeLine::Distance, Some(scan)) => format!("Distance: {}m", scan.distance.round()),
            _ => String::new(),
        };
        if text.0 != value {
            text.0 = value;
        }
    }

    let species = calls.current().filter(|_| calls.icon_shown());
    for (mut image, mut node_visibility) in &mut icon {
        if *shown != species {
            if let Some(path) = species.and_then(calls::icon_path) {
                image.image = assets.load(path);
            }
            *shown = species;
        }
        *node_visibility = if species.is_some() {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

pub fn update(
    session: Res<HuntSession>,
    assets: Res<AssetServer>,
    mut bullets: Query<
        (&BulletIcon, &mut Visibility, &mut ImageNode, &mut Node),
        (
            With<BulletIcon>,
            Without<HealthBar>,
            Without<OpticCross>,
            Without<HealthFill>,
        ),
    >,
    mut bar: Query<
        &mut Visibility,
        (With<HealthBar>, Without<BulletIcon>, Without<OpticCross>),
    >,
    mut cross: Query<
        &mut Visibility,
        (With<OpticCross>, Without<BulletIcon>, Without<HealthBar>),
    >,
    mut fill: Query<
        (&mut Node, &mut BackgroundColor),
        (With<HealthFill>, Without<AmmoStrip>),
    >,
    mut strip: Query<&mut Node, (With<AmmoStrip>, Without<BulletIcon>)>,
    mut shown: Local<Option<usize>>,
) {
    // Only the optical rifle has a cross, and only while it is out.
    let scoped = weapon::scoped(session.weapon, session.weapon_state);

    // The strip is the weapon in hand's own: its bullets, at its own size, as
    // the console's `WEPPIC` switch does when a weapon comes up.
    let data = weapon::data(session.weapon);
    let ammo = session.ammo[session.weapon];
    let redraw = *shown != Some(session.weapon);
    for (icon, mut visibility, mut image, mut node) in &mut bullets {
        if redraw {
            image.image = assets.load(data.bullet);
            let (width, height) = data.bullet_size;
            node.width = Val::Vh(width * 100.0 / 480.0);
            node.height = Val::Vh(height * 100.0 / 480.0);
        }
        // The console's strip is `ShotsLeft` pictures long: it counts every
        // round the hunter carries, not only what is in the breech. The double
        // barrel went out with twelve shells but showed the two in its bores,
        // so the hunter could not tell when he was down to his last pair.
        let rounds = (ammo as usize).min(MAX_ICONS);
        let shown_now = session.weapon_state != weapon::HOLSTERED && icon.0 < rounds;
        *visibility = if shown_now {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
    if redraw {
        // One magazine per row: a double load shows its spare row, and a
        // reload is visible as the used row fills again.
        if let Ok(mut strip) = strip.single_mut() {
            strip.grid_template_columns =
                RepeatedGridTrack::auto(data.magazine.max(1) as u16);
        }
        *shown = Some(session.weapon);
    }

    let fraction = (session.health / MAX_HEALTH).clamp(0.0, 1.0);
    for mut visibility in &mut bar {
        *visibility = if fraction <= 0.0 || fraction >= 1.0 {
            Visibility::Hidden
        } else {
            Visibility::Inherited
        };
    }
    for (mut node, mut colour) in &mut fill {
        node.width = percent(fraction * 100.0);
        // Original: R = (100000-health)*240/100000, G = health*240/100000,
        // each capped at 160/255.
        let red = ((1.0 - fraction) * 240.0 / 255.0).min(0.627);
        let green = (fraction * 240.0 / 255.0).min(0.627);
        colour.0 = Color::srgb(red, green, 0.05);
    }

    for mut visibility in &mut cross {
        *visibility = if scoped {
            Visibility::Inherited
        } else {
            Visibility::Hidden
        };
    }
}

/// The slab the originals put up once the hunter is down: the hunt does not end
/// on its own, and this is the only way out of it.
#[derive(Component)]
pub struct DeathBox;

pub fn death_box(
    mut commands: Commands,
    session: Res<HuntSession>,
    existing: Query<(), With<DeathBox>>,
) {
    // `EXITMODE` comes up six seconds into the demo, not with the bite.
    if session.health > 0.0 || session.death_time < 6.0 || !existing.is_empty() {
        return;
    }
    let killer = session
        .killer_species
        .map(|species| content::SPECIES[species].name)
        .unwrap_or("Something in the trees");
    commands.spawn((
        HuntWorld,
        DeathBox,
        Node {
            position_type: PositionType::Absolute,
            left: Val::Px(0.0),
            right: Val::Px(0.0),
            top: Val::Px(0.0),
            bottom: Val::Px(0.0),
            justify_content: JustifyContent::Center,
            align_items: AlignItems::Center,
            ..default()
        },
        BackgroundColor(Color::srgba(0.0, 0.0, 0.0, 0.22)),
        Pickable::IGNORE,
        children![(
            Node {
                width: Val::Px(380.0),
                flex_direction: FlexDirection::Column,
                row_gap: Val::Px(10.0),
                padding: UiRect::all(Val::Px(20.0)),
                border: UiRect::all(Val::Px(2.0)),
                align_items: AlignItems::Center,
                ..default()
            },
            BackgroundColor(Color::srgba(0.07, 0.07, 0.05, 0.94)),
            BorderColor::all(Color::srgb(0.42, 0.39, 0.24)),
            children![
                (
                    Text::new("YOU WERE KILLED"),
                    TextFont {
                        font_size: FontSize::Px(24.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.90, 0.85, 0.62)),
                ),
                (
                    Text::new(format!("{killer} took the hunt.")),
                    TextFont {
                        font_size: FontSize::Px(13.0),
                        ..default()
                    },
                    TextColor(Color::srgb(0.72, 0.72, 0.56)),
                ),
                (
                    Button,
                    Node {
                        height: Val::Px(34.0),
                        padding: UiRect::horizontal(Val::Px(18.0)),
                        justify_content: JustifyContent::Center,
                        align_items: AlignItems::Center,
                        border: UiRect::all(Val::Px(1.0)),
                        ..default()
                    },
                    BackgroundColor(Color::srgba(0.55, 0.50, 0.28, 0.35)),
                    BorderColor::all(Color::srgb(0.55, 0.51, 0.30)),
                    children![(
                        Text::new("LEAVE THE HUNT"),
                        TextFont {
                            font_size: FontSize::Px(13.0),
                            ..default()
                        },
                        TextColor(Color::srgb(0.92, 0.88, 0.66)),
                    )],
                    observe(move |_: On<Activate>, mut next: ResMut<NextState<Screen>>| {
                        next.set(Screen::HuntSetup);
                    }),
                ),
            ],
        )],
    ));
}

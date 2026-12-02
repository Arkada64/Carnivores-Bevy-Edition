//! Gamepad support, and the small aim assist a stick needs to shoot as
//! straight as a mouse.
//!
//! The layout follows the console habit of the originals' era: the left stick
//! walks, the right stick looks, the right trigger fires and the left trigger
//! steadies the view for a careful shot. Everything else lands on the face
//! buttons and the shoulders, so the keyboard stays usable at the same time.

use bevy::input::gamepad::{Gamepad, GamepadAxis, GamepadButton};
use bevy::prelude::*;

/// A stick inside this radius reads as centred; the rest of its travel is
/// rescaled to 0..1 so the first few degrees still aim.
pub const DEADZONE: f32 = 0.16;
/// Look speed at full deflection, in radians per second. The mouse turns by
/// `0.0022` radians per pixel instead, so this is the pad's own tuning.
pub const LOOK_RATE: f32 = 2.6;
/// The left trigger is a hold-your-breath aim: the same stick turn, slower.
pub const AIM_LOOK_RATE: f32 = 1.0;
/// Half-angle of the cone a pad shot is nudged inside, in degrees. A mouse
/// player gets no assist at all.
pub const ASSIST_CONE: f32 = 2.0;
/// How far the shot bends towards the animal, as a fraction of the angle.
pub const ASSIST_STRENGTH: f32 = 0.45;
/// Beyond this the assist drops away entirely, in metres.
pub const ASSIST_RANGE: f32 = 150.0;

/// One frame of gamepad input, in the same terms the keyboard and mouse use.
///
/// Reset every frame, so a disconnected pad simply leaves everything at rest
/// and the keyboard carries on.
#[derive(Resource, Default)]
pub struct Controller {
    /// A pad answered this frame. The look and the assist key off it.
    pub connected: bool,
    /// Left stick: x is right, y is forward, already deadzoned and rescaled.
    pub move_axis: Vec2,
    /// Right stick: x is yaw, y is pitch, already deadzoned and rescaled.
    pub look_axis: Vec2,
    /// Left trigger held: the careful aim.
    pub aim: bool,
    /// Left bumper held: the fast run.
    pub run: bool,
    /// B held: crouch.
    pub crouch: bool,
    /// Right trigger pulled this frame.
    pub fire: bool,
    /// A pressed this frame.
    pub jump: bool,
    /// X pressed this frame: raise or lower the weapon.
    pub holster: bool,
    /// Y pressed this frame: the binoculars.
    pub binoculars: bool,
    /// Right bumper pressed this frame: sound a call.
    pub call: bool,
    /// D-pad right pressed this frame: next call.
    pub change_call: bool,
    /// Back pressed this frame: the area map.
    pub map: bool,
    /// Start pressed this frame: pause.
    pub pause: bool,
}

/// Reads the first connected pad. `bevy_gilrs` has already refreshed the
/// gamepad state in `PreUpdate`, so this can be ordered before the hunt's
/// systems and hand them the same frame's input.
pub fn poll(pads: Query<&Gamepad>, mut controller: ResMut<Controller>) {
    *controller = Controller::default();
    let Ok(pad) = pads.iter().next().ok_or(()) else {
        return;
    };
    controller.connected = true;
    let axis = |axis: GamepadAxis| pad.get(axis).unwrap_or(0.0);
    controller.move_axis = Vec2::new(
        axis(GamepadAxis::LeftStickX),
        axis(GamepadAxis::LeftStickY),
    );
    controller.look_axis = Vec2::new(
        axis(GamepadAxis::RightStickX),
        axis(GamepadAxis::RightStickY),
    );
    // A stick at rest still reads a few thousandths; below the deadzone it is
    // dead, above it the remaining travel is stretched back to a full turn.
    controller.move_axis = deadzone(controller.move_axis);
    controller.look_axis = deadzone(controller.look_axis);

    controller.aim = pad.pressed(GamepadButton::LeftTrigger2);
    controller.run = pad.pressed(GamepadButton::LeftTrigger);
    controller.crouch = pad.pressed(GamepadButton::East);
    controller.fire = pad.just_pressed(GamepadButton::RightTrigger2);
    controller.jump = pad.just_pressed(GamepadButton::South);
    controller.holster = pad.just_pressed(GamepadButton::West);
    controller.binoculars = pad.just_pressed(GamepadButton::North);
    controller.call = pad.just_pressed(GamepadButton::RightTrigger);
    controller.change_call = pad.just_pressed(GamepadButton::DPadRight);
    controller.map = pad.just_pressed(GamepadButton::Select);
    controller.pause = pad.just_pressed(GamepadButton::Start);
}

fn deadzone(stick: Vec2) -> Vec2 {
    let reach = stick.length();
    if reach <= DEADZONE {
        return Vec2::ZERO;
    }
    let scaled = ((reach - DEADZONE) / (1.0 - DEADZONE)).min(1.0);
    stick / reach * scaled
}

/// Bends a shot towards the animal closest to the crosshair.
///
/// The originals had no assist, but they had a mouse; a stick wobbles by a
/// degree or two even in steady hands, and a missed T-Rex on a pad feels like
/// the game's fault. Anything inside [`ASSIST_CONE`] is pulled
/// [`ASSIST_STRENGTH`] of the way, and nothing outside it is touched at all.
pub fn assist(origin: Vec3, direction: Vec3, centers: impl Iterator<Item = Vec3>) -> Vec3 {
    let cone = ASSIST_CONE.to_radians();
    let mut best: Option<(f32, Vec3)> = None;
    for center in centers {
        let to = center - origin;
        let distance = to.length();
        if distance < 1.0 || distance > ASSIST_RANGE {
            continue;
        }
        let angle = direction.angle_between(to);
        if angle > cone {
            continue;
        }
        if best.is_none_or(|(nearest, _)| angle < nearest) {
            best = Some((angle, to));
        }
    }
    match best {
        Some((_, to)) => direction.slerp(to.normalize(), ASSIST_STRENGTH),
        None => direction,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deadzone_centres_and_stretches() {
        assert_eq!(deadzone(Vec2::new(0.1, -0.05)), Vec2::ZERO);
        let full = deadzone(Vec2::new(0.0, 1.0));
        assert!((full.length() - 1.0).abs() < 1e-5, "{full:?}");
        let half = deadzone(Vec2::new(0.58, 0.0));
        assert!(half.x > 0.49 && half.x < 0.51, "{half:?}");
    }

    #[test]
    fn assist_bends_a_near_miss_and_ignores_a_wide_one() {
        let origin = Vec3::ZERO;
        let forward = Vec3::NEG_Z;
        let near = Quat::from_rotation_y(1f32.to_radians()) * (origin + forward * 40.0);
        let bent = assist(origin, forward, [near].into_iter());
        let angle = forward.angle_between(bent).to_degrees();
        assert!(angle > 0.3 && angle < 1.0, "{angle}");

        let wide = Quat::from_rotation_y(10f32.to_radians()) * (origin + forward * 40.0);
        let missed = assist(origin, forward, [wide].into_iter());
        assert_eq!(missed, forward);

        let far = Quat::from_rotation_y(1f32.to_radians()) * (origin + forward * 300.0);
        assert_eq!(assist(origin, forward, [far].into_iter()), forward);
    }
}

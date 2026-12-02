//! Pointer capture for the hunt.
//!
//! The originals take the mouse exclusively through DirectInput: the pointer
//! disappears, the hunter turns with the barest movement, and Escape gives the
//! pointer back. The port only ever turned the camera while the right button
//! was held, because the desktop pointer was still live, so a hunt felt like
//! dragging a camera instead of shouldering a rifle. This system hands the
//! pointer to the hunt when the world has it, and gives it back to every menu,
//! the pause screen, the options overlay and the death screen.

use bevy::prelude::*;
use bevy::window::{CursorGrabMode, CursorOptions, PrimaryWindow};

use super::{HuntSession, OptionsMenu, Pause, Screen};

/// Whether the hunt currently owns the pointer, and the grab mode to ask for.
fn wanted(hunting: bool) -> (CursorGrabMode, bool) {
    if hunting {
        (CursorGrabMode::Locked, false)
    } else {
        (CursorGrabMode::None, true)
    }
}

pub fn grab(
    screen: Res<State<Screen>>,
    pause: Res<Pause>,
    options: Res<OptionsMenu>,
    session: Res<HuntSession>,
    mut windows: Query<(&Window, &mut CursorOptions), With<PrimaryWindow>>,
) {
    let Ok((window, mut cursor)) = windows.single_mut() else {
        return;
    };
    // A hunt that is paused, showing options or with the hunter dead is a menu
    // on top of the world, and a menu needs a pointer. Losing focus releases it
    // too, so alt-tabbing never leaves the desktop cursor trapped in the game.
    let hunting = *screen.get() == Screen::Hunt
        && !pause.active
        && !options.open
        && session.health > 0.0
        && window.focused;
    let (mode, visible) = wanted(hunting);
    if cursor.grab_mode != mode {
        cursor.grab_mode = mode;
    }
    if cursor.visible != visible {
        cursor.visible = visible;
    }
}

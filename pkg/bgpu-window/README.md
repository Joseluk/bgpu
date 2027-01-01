# Relative mouse motion

Call `window.hold_mouse(true)` to request first-person controls. While
`window.is_mouse_held()` is true the cursor is hidden and `MouseMotion`
replaces `MouseMoved`. Buttons and scrolling still work. Release with
`window.hold_mouse(false)` when opening a menu or leaving first-person mode.
Closing the window also requests release.

A true result means the window accepted the request. A window waiting for
keyboard focus can accept it before capture starts. Keep polling
`next_event()` on **every** window, including inactive ones. Polling handles
focus loss and reacquisition, and retries incomplete cleanup. The held state
reflects the last poll or request. If capture is refused, the request is
cancelled. If release fails, keep polling or retry release before closing.

## Compatibility

Exhaustive matches on `Event` and `MouseButton` need arms for `.Text(_)`
and `.Other(_)` respectively, or a wildcard. On Windows and macOS,
`.Shift`, `.Control` and `.Alt` now describe the left keys. Their right
counterparts arrive as `Key.Other` with codes 0xA1, 0xA3 and 0xA5 on
Windows and 60, 62 and 61 on macOS, in that order.

Adding `Event.MouseMotion` requires a new arm in exhaustive matches, even
in applications that never request capture. Handle it explicitly or add a
wildcard. For example, an application that uses only absolute coordinates
can add `.MouseMotion { .. } => (),`.

Positive `dx` goes right and positive `dy` goes down. Accumulate all motion
events between frames. Sensitivity can differ across platforms.

| Platform | Behavior |
| --- | --- |
| Windows | Raw device counts without pointer acceleration. Absolute packets from some pens and remote desktops are ignored. Capture needs the process's raw mouse registration. Existing mouse registrations can prevent capture. |
| X11 | Pointer motion in pixels with recentering. Drain the queue each frame to allow recentering. On Linux, request `display: .X11` to select this backend explicitly. |
| macOS | AppKit deltas scaled to backing pixels. Cursor positioning uses screen points. |
| Wayland and browsers | Both requests return false. Use absolute pointer events instead. |

## Manual checks

Use a test application that releases on Escape. Check repeated enable and
disable, movement across screen edges, dragging, scrolling, focus changes,
minimizing, restoring and closing while held. With two windows, poll the
newly focused one first and check that closing the old one leaves the new
capture intact. On mixed-DPI displays, check the capture point after moving
the window and compare motion at each scale. Verify that the cursor is
visible and free after each release.

# The pointer, the icon and the title bar

`window.set_pointer(.Hand)` changes what the pointer looks like over the
window: `.Arrow`, `.Hand` for what can be pressed, `.Text` for what can be
selected. It works on Windows, X11 and macOS; on Wayland and in browsers it
does nothing for now.

On Windows the window takes the first icon of the program, if it has one,
and its title bar goes light or dark with the setting of the person, also
when it changes while the window is open. macOS does both by itself.

# Text and the clipboard

`Event.Text` has a character that the person wrote, with Shift, AltGr and
the layout they use, after the `Event.Key` that wrote it. It comes on Windows,
X11, Wayland and macOS, not in browsers. Dead keys work on Windows only, and there is no input method yet, as
Chinese and Japanese need.

`window.set_clipboard(text)` and `window.clipboard()` are for plain text. On
X11 a window hands its text to others itself, so keep polling it, and what
it copied is gone when it closes, unless the desktop keeps it. Reading waits
for the program that has the text, for a second at most. On Wayland and in
browsers only the window itself finds what it copied, for now.

# Full screen

`window.set_fullscreen(true)` covers the screen that the window is on,
without a frame, and `false` puts it back where it was.

On Windows `window.modes()` has the resolutions of that screen, and
`window.fill_in(.Some(mode))` covers it in one of them. The screen goes back
to its own resolution, and the window is minimized, while another window has
the keyboard; both return with it. Closing the window or leaving full screen
gives the screen back, and so does Windows if the program ends some other
way. A mode that the screen refuses returns false, and the window covers the
screen as it is.

To check restoration on Windows, start with a 640×480 window. Enter full
screen in a different mode, switch away and leave full screen while the
window is still minimized. Restore it and check the original client size.
Repeat with focus regained before leaving full screen. Try both sequences
from a maximized window too. It should return maximized and still restore
to 640×480. An unsupported mode should return false even without focus.

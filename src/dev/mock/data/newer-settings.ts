// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

import type { RuntimeWhen } from "@/lib/types"
import { SWITCH } from "./larp-settings"

const HDR_LEVELS = ["0", "5", "10", "15", "20", "25", "30", "35", "40", "45", "50", "55", "60", "65", "70", "75", "80", "85", "90", "95", "100"]
const WHOLE_FOV = ["70", "71", "72", "73", "74", "75", "76", "77", "78", "79", "80", "81", "82", "83", "84", "85", "86", "87", "88", "89", "90", "91", "92", "93", "94", "95", "96", "97", "98", "99", "100", "101", "102", "103", "104", "105", "106", "107", "108", "109", "110", "111", "112", "113", "114", "115", "116", "117", "118", "119", "120"]
const STICK_SCALES = ["25%", "50%", "60%", "70%", "80%", "90%", "100%", "110%", "120%", "130%", "140%", "150%", "175%", "200%"]
const COLOURS = ["blue", "red", "amber", "magenta", "green", "purple", "white"]
const LEVELS_20 = ["off", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15", "16", "17", "18", "19", "20"]
const PAD_BUTTONS = ["off", "cross", "circle", "square", "triangle", "L1", "R1", "L2", "R2", "L3", "R3", "d-pad up", "d-pad down", "d-pad left", "d-pad right", "options", "touchpad click"]
const ANY_BUTTON = ["cross / A", "circle / B", "square / X", "triangle / Y", "L1 / LB", "R1 / RB", "L2 / LT", "R2 / RT", "L3 / LS", "R3 / RS", "d-pad up", "d-pad down", "d-pad left", "d-pad right", "options / Menu", "touchpad click / View"]
const BUTTON_KEYS = ["cross", "circle", "square", "triangle", "l1", "r1", "l2", "r2", "l3", "r3", "up", "down", "left", "right", "options", "touchpad_click"]
/** The sets of buttons, by the start of their keys: on foot first. */
const BUTTON_SETS = ["", "drive_", "boat_", "fly_", "drone_"]
const REMAP_ABOUT = "What this button presses while you play. Menus and the map stay normal. Prompts on screen still show the original buttons."

type Row = [string, "p" | "c", string[], string, string, RuntimeWhen, string?]

/** What newer builds add to larp-settings.ts VODKA_SETTINGS, in its form; "c" is the [controller] section. */
export const NEWER_SETTINGS: Row[] = [
  ["hdr_peak_brightness", "p", ["400", "500", "600", "700", "800", "900", "1000", "1100", "1200", "1300", "1400", "1500", "1600", "1700", "1800", "1900", "2000", "2500", "3000", "4000"], "HDR peak brightness", "Brightest highlights in HDR, in nits. Set it to your display's peak brightness. The game's default is 1000.", "now"],
  ["hdr_black_level", "p", HDR_LEVELS, "HDR black level", "How dark the shadows get in HDR. Lower gives deeper blacks. The game's default is 50.", "now"],
  ["hdr_brightness", "p", HDR_LEVELS, "HDR brightness", "Overall brightness of the picture in HDR. Highlights stay under the peak brightness. The game's default is 50.", "now"],
  ["hdr_paper_white", "p", ["80", "100", "120", "150", "180", "203", "250", "300", "400", "500"], "HDR HUD brightness", "Brightness of the HUD, the game's menus and the performance and settings overlays in HDR, in nits. The default is 150.", "now"],
  ["frame_pacing", "p", SWITCH, "Smooth frame pacing", "Keeps frames evenly spaced when the game runs below the frame rate limit. May add a little input delay.", "now"],
  ["raw_reflections", "p", SWITCH, "Raw reflections", "Sharper, fuller reflections: the title hands them on unfiltered and Ray Reconstruction cleans them. Costs GPU time. Needs DLSS with ray_reconstruction on at the start; both stay on while they run.", "start", "the title is patched for it at the start"],
  ["texture_sharpness", "p", ["sharp", "soft", "off"], "Texture sharpness", "Sharp keeps fine texture detail when upscaling, as the title asks. Soft is one level softer, for grating or fabric that shimmers. Off looks blurry.", "start", "the title's samplers are made with it once, at start"],
  ["anisotropic_filtering", "p", SWITCH, "16x anisotropic filtering", "Keeps roads, floors and walls sharp when seen at a low angle. Off uses the title's own, lower levels. A change prepares some pipelines again.", "start", "the title's samplers and pipelines are made with it"],
  ["full_reflections", "p", SWITCH, "Full-detail reflections", "Traces ray-traced reflections at full detail at every quality level, as the title's Ultra does. Costs GPU time.", "start", "the title's quality table is changed at the start"],
  ["first_person_fov", "p", WHOLE_FOV, "First-person FOV", "Base horizontal field of view at 16:9. Zoom still works.", "now"],
  ["color_filter", "p", ["0%", "25%", "50%", "75%", "100%"], "Colour filter", "Reduces the yellow cast in the picture. 0% leaves it unchanged; 100% gives the strongest correction.", "now"],
  ["panel_scale", "p", ["75%", "100%", "125%", "150%", "200%"], "Performance overlay size", "Resize the performance overlay and its text. Large sizes shrink to fit the screen.", "now"],
  ["perf_alerts", "p", ["auto", "always", "off"], "Perf Alerts", "Auto warns only when VRAM, memory or shader compiling hurts FPS. Always shows what limits FPS at the top. Off: none.", "now"],
  ["left_stick_sensitivity", "p", STICK_SCALES, "Left stick sensitivity", "Controller only. Below 100%, a full push reduces movement and steering.", "now"],
  ["left_stick_curve", "p", ["linear", "quadratic"], "Left stick curve", "Controller only. Quadratic softens small moves and keeps the full push.", "now"],
  ["right_stick_sensitivity", "p", STICK_SCALES, "Right stick sensitivity", "Controller only. Below 100%, a full push turns the camera more slowly.", "now"],
  ["right_stick_curve", "p", ["linear", "quadratic"], "Right stick curve", "Controller only. Quadratic softens small moves and keeps the full push.", "now"],
  ["panel_position", "p", ["top-left", "top-right", "bottom-left", "bottom-right"], "Performance overlay position", "Choose which corner of the screen shows the performance overlay.", "now"],
  ["overlay_opacity", "p", ["40%", "45%", "50%", "55%", "60%", "65%", "70%", "75%", "80%", "85%", "90%", "95%", "100%"], "Overlay opacity", "Lower values show more of the game behind the performance overlay, settings and notices. Text stays solid.", "now"],
  ["controller_light_bar", "c", SWITCH, "Light bar effect", "Police lights on the light bar. Turn this off to keep your Light bar color on all the time. Also works with a PS4 controller.", "now"],
  ["controller_light_bar_color", "c", COLOURS, "Light bar color", "Not on PS5. The light bar's color while the police are not chasing you. Also works with a PS4 controller.", "now"],
  ["controller_light_bar_jason", "c", COLOURS, "Jason's light bar color", "Not on PS5. Instead of Light bar color while you play Jason. Police lights still win. Also works with a PS4 controller.", "now"],
  ["controller_light_bar_lucia", "c", COLOURS, "Lucia's light bar color", "Not on PS5. Instead of Light bar color while you play Lucia. Police lights still win. Also works with a PS4 controller.", "now"],
  ["controller_wanted_stars", "c", SWITCH, "Wanted stars on player lights", "DualSense only, not on PS5. Player lights show wanted stars like PS5 player numbers. All off with none, all five blink at six.", "now"],
  ["controller_speaker", "c", ["off", "on", "both"], "Controller speaker", "DualSense: phone, calls, GPS and police radio on its speaker, or on your normal output too. Off with headphones in the controller.", "now"],
  ["controller_speaker_volume", "c", ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], "Controller speaker volume", "DualSense: how loud its speaker is, 1 to 10. Needs Controller speaker on.", "now"],
  ["controller_mute_button", "c", ["off", "controller speaker"], "Mute button", "DualSense: a press moves its speaker's sounds to the normal output, or back. Lit while muted.", "now"],
  ["controller_speaker_phone", "c", SWITCH, "Controller phone and GPS", "DualSense: phone, calls and GPS play on the controller. Needs Controller speaker on.", "now"],
  ["controller_cop_scanner", "c", SWITCH, "Controller cop scanner", "DualSense: the cop scanner plays on the controller. Needs Controller speaker on.", "now"],
  ["controller_connection", "c", ["auto", "bluetooth", "usb"], "Controller connection", "Auto: cable if it's in, else Bluetooth. Bluetooth: always wireless. USB: no haptics or sound without cable. Also works with a PS4 controller.", "now"],
  ["controller_vibration_strength", "c", ["off", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], "Vibration strength", "DualSense, on top of the game's own vibration setting: off there is off here. A low Windows volume for the controller makes it weaker.", "now"],
  ["controller_haptics_boost", "c", ["off", "low", "medium", "high", "max"], "Haptics boost", "DualSense, USB and Bluetooth. Makes vibration stronger than on PS5, up to about Xbox strength at Max.", "now"],
  ["controller_trigger_strength", "c", LEVELS_20, "Trigger strength", "DualSense: how strong the adaptive triggers are. 10 is as on PS5. Above 10: stronger than PS5, uses more battery.", "now"],
  ["controller_trigger_aim", "c", LEVELS_20, "Aim trigger", "Not on PS5. L2 on foot and as a passenger. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.", "now"],
  ["controller_trigger_shoot", "c", LEVELS_20, "Shoot trigger", "Not on PS5. R2 on foot and as a passenger. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.", "now"],
  ["controller_trigger_brake", "c", LEVELS_20, "Brake trigger", "Not on PS5. L2 in the driver's seat of any vehicle. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.", "now"],
  ["controller_trigger_gas", "c", LEVELS_20, "Gas trigger", "Not on PS5. R2 in the driver's seat of any vehicle. Default and when unsure: Trigger strength. Above 10: stronger than PS5, uses more battery.", "now"],
  ["controller_trigger_stiffness", "c", ["off", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], "Always on stiffness", "Not on PS5, uses more battery. Steady resistance on both triggers, 10 is full. Adds to light game effects. Off in menus and the map.", "now"],
  ["controller_touchpad", "c", ["off", "map", "swipes", "map and swipes"], "Touchpad", "Not on PS5. One finger moves around the map, two zoom it. Swipes are D-pad presses outside the map. Also works with a PS4 controller.", "now"],
  ["controller_touchpad_sensitivity", "c", ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10"], "Touchpad sensitivity", "How fast the touchpad moves and zooms the map, 1 to 10. Higher also takes shorter swipes. Also works with a PS4 controller.", "now"],
  ["controller_touchpad_invert", "c", SWITCH, "Invert touchpad map", "Off: you move across the map the way your finger goes. On: your finger pulls the map along. Also works with a PS4 controller.", "now"],
  ["controller_swipe_up", "c", PAD_BUTTONS, "Swipe up", "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.", "now"],
  ["controller_swipe_down", "c", PAD_BUTTONS, "Swipe down", "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.", "now"],
  ["controller_swipe_left", "c", PAD_BUTTONS, "Swipe left", "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.", "now"],
  ["controller_swipe_right", "c", PAD_BUTTONS, "Swipe right", "What this swipe on the touchpad presses while you play. Needs Swipes on under Touchpad. Also works with a PS4 controller.", "now"],
  ["controller_swipe_up_hold", "c", PAD_BUTTONS, "Swipe up and hold", "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.", "now"],
  ["controller_swipe_down_hold", "c", PAD_BUTTONS, "Swipe down and hold", "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.", "now"],
  ["controller_swipe_left_hold", "c", PAD_BUTTONS, "Swipe left and hold", "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.", "now"],
  ["controller_swipe_right_hold", "c", PAD_BUTTONS, "Swipe right and hold", "Held down while the finger stays after the swipe. Off: only the swipe. Needs Swipes on. Also works with a PS4 controller.", "now"],
  ["controller_edge_left_paddle", "c", PAD_BUTTONS, "Left paddle", "DualSense Edge only, untested: the button its left paddle also presses.", "now"],
  ["controller_edge_right_paddle", "c", PAD_BUTTONS, "Right paddle", "DualSense Edge only, untested: the button its right paddle also presses.", "now"],
  ["controller_edge_left_fn", "c", PAD_BUTTONS, "Left Fn", "DualSense Edge only, untested: the button its left Fn button also presses.", "now"],
  ["controller_edge_right_fn", "c", PAD_BUTTONS, "Right Fn", "DualSense Edge only, untested: the button its right Fn button also presses.", "now"],
  ...BUTTON_SETS.flatMap((set) => BUTTON_KEYS.map((key, i): Row => [`controller_remap_${set}${key}`, "c", ANY_BUTTON, ANY_BUTTON[i], REMAP_ABOUT, "now"])),
]

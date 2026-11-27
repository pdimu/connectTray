#![allow(unsafe_op_in_unsafe_fn, clippy::not_unsafe_ptr_arg_deref)]

use std::mem::size_of;
use std::ptr::null_mut;

use windows_sys::Win32::Graphics::Gdi::{
    CreateBitmap, CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, BITMAPINFO,
    BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP,
};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_READ, RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{CreateIconIndirect, DestroyIcon, HICON, ICONINFO};

use crate::protocol::BatteryInfo;
use crate::state::BatteryTopology;

pub const ICON_RAW_SIZE: usize = 32 * 32 * 4;

static MASKS_BLOB: &[u8] = include_bytes!("../assets/masks.bin");
static MENU_ICONS_BLOB: &[u8] = include_bytes!("../assets/menu_icons.bin");

pub const MENU_ICON_DEV_WH: usize = 0;
pub const MENU_ICON_DEV_WF: usize = 1;
pub const MENU_ICON_REFRESH: usize = 2;
pub const MENU_ICON_ANC: usize = 3;
pub const MENU_ICON_EQ: usize = 4;
pub const MENU_ICON_CLEAR_BASS: usize = 5;
pub const MENU_ICON_CLEAR_BASS_FILLED: usize = 6;
pub const MENU_ICON_CODEC: usize = 7;
pub const MENU_ICON_CODEC_FILLED: usize = 8;
pub const MENU_ICON_MULTIPOINT: usize = 9;
pub const MENU_ICON_MULTIPOINT_FILLED: usize = 10;
pub const MENU_ICON_APO: usize = 11;
pub const MENU_ICON_APO_FILLED: usize = 12;
pub const MENU_ICON_AUTOSTART: usize = 13;
pub const MENU_ICON_AUTOSTART_FILLED: usize = 14;
pub const MENU_ICON_OTHER: usize = 15;
pub const MENU_ICON_ABOUT: usize = 16;
pub const MENU_ICON_SOURCE: usize = 17;
pub const MENU_ICON_DEBUG: usize = 18;
pub const MENU_ICON_DEBUG_FILLED: usize = 19;
pub const MENU_ICON_LOGS: usize = 20;
pub const MENU_ICON_RESTART: usize = 21;
pub const MENU_ICON_UNINSTALL: usize = 22;
pub const MENU_ICON_QUIT: usize = 23;
pub const MENU_ICON_TOUCH_SENSOR: usize = 24;
pub const MENU_ICON_TOUCH_SENSOR_FILLED: usize = 25;
pub const MENU_ICON_IN_EAR: usize = 26;
pub const MENU_ICON_IN_EAR_FILLED: usize = 27;
pub const MENU_ICON_SPEAK_TO_CHAT: usize = 28;
pub const MENU_ICON_SPEAK_TO_CHAT_FILLED: usize = 29;
pub const MENU_ICON_VOICE_FOCUS: usize = 30;
pub const MENU_ICON_VOICE_FOCUS_FILLED: usize = 31;
pub const MENU_ICONS_COUNT: usize = 32;

const MENU_ICON_16_LEN: usize = 16 * 16;
const MENU_ICON_20_OFF: usize = MENU_ICON_16_LEN;
const MENU_ICON_20_LEN: usize = 20 * 20;
const MENU_ICON_24_OFF: usize = MENU_ICON_20_OFF + MENU_ICON_20_LEN;
const MENU_ICON_24_LEN: usize = 24 * 24;
const MENU_ICON_48_OFF: usize = MENU_ICON_24_OFF + MENU_ICON_24_LEN;
const MENU_ICON_48_LEN: usize = 48 * 48;
const MENU_ICON_STRIDE: usize =
    MENU_ICON_16_LEN + MENU_ICON_20_LEN + MENU_ICON_24_LEN + MENU_ICON_48_LEN;

const DISCONNECTED_LIGHT_OFFSET: usize = 0;
const DISCONNECTED_DARK_OFFSET: usize = 4096;
const MASK_WH_OFFSET: usize = 8192;
const MASK_WF_L_OFFSET: usize = 9216;
const MASK_WF_R_OFFSET: usize = 10240;

pub fn is_system_light_theme() -> bool {
    let mut hkey: HKEY = null_mut();
    let subkey: Vec<u16> = "Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize\0"
        .encode_utf16()
        .collect();
    let val_name: Vec<u16> = "SystemUsesLightTheme\0".encode_utf16().collect();

    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }

        let mut data = 0u32;
        let mut data_len = size_of::<u32>() as u32;
        let mut data_type = 0u32;
        let res = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            &mut data_type,
            &mut data as *mut u32 as *mut u8,
            &mut data_len,
        );
        RegCloseKey(hkey);
        res == 0 && data == 1
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ColorRgb {
    pub r: f32,
    pub g: f32,
    pub b: f32,
}

impl ColorRgb {
    pub const fn new(r: f32, g: f32, b: f32) -> Self {
        Self { r, g, b }
    }

    pub fn lerp(self, other: Self, factor: f32) -> Self {
        Self {
            r: self.r + factor * (other.r - self.r),
            g: self.g + factor * (other.g - self.g),
            b: self.b + factor * (other.b - self.b),
        }
    }
}

pub fn compute_pixel_color(
    level: u8,
    is_light: bool,
    y: f32,
    y_top: f32,
    y_bottom: f32,
) -> ColorRgb {
    if level < 10 {
        return if is_light {
            ColorRgb::new(179.0, 38.0, 30.0) // #B3261E
        } else {
            ColorRgb::new(140.0, 29.0, 24.0) // #8C1D18
        };
    }

    let (top, bot) = if is_light {
        if level <= 30 {
            (
                ColorRgb::new(249.0, 222.0, 220.0), // #F9DEDC
                ColorRgb::new(179.0, 38.0, 30.0),   // #B3261E
            )
        } else if level <= 70 {
            (
                ColorRgb::new(242.0, 221.0, 184.0), // #F2DDB8
                ColorRgb::new(121.0, 90.0, 12.0),   // #795A0C
            )
        } else {
            (
                ColorRgb::new(209.0, 229.0, 206.0), // #D1E5CE
                ColorRgb::new(55.0, 106.0, 62.0),   // #376A3E
            )
        }
    } else {
        if level <= 30 {
            (
                ColorRgb::new(140.0, 29.0, 24.0),   // #8C1D18
                ColorRgb::new(242.0, 184.0, 181.0), // #F2B8B5
            )
        } else if level <= 70 {
            (
                ColorRgb::new(109.0, 80.0, 0.0),    // #6D5000
                ColorRgb::new(233.0, 193.0, 108.0), // #E9C16C
            )
        } else {
            (
                ColorRgb::new(29.0, 81.0, 40.0),    // #1D5128
                ColorRgb::new(156.0, 212.0, 159.0), // #9CD49F
            )
        }
    };

    let t = ((y - y_top) / (y_bottom - y_top)).clamp(0.0, 1.0);
    let t_cutoff = ((100 - level.min(100)) as f32 / 100.0).clamp(0.0, 0.9);

    if t <= t_cutoff {
        top
    } else if t >= 0.9 {
        bot
    } else {
        let span = 0.9 - t_cutoff;
        let factor = if span > 0.0001 {
            (t - t_cutoff) / span
        } else {
            1.0
        };
        top.lerp(bot, factor)
    }
}

pub fn apply_mask(
    bgra: &mut [u8; 32 * 32 * 4],
    mask: &[u8; 1024],
    level: u8,
    is_light: bool,
    y_top: f32,
    y_bottom: f32,
) {
    for y in 0..32 {
        let color = compute_pixel_color(level, is_light, y as f32, y_top, y_bottom);
        for x in 0..32 {
            let a = mask[y * 32 + x];
            if a > 0 {
                let a_norm = a as f32 / 255.0;
                let pr = (color.r * a_norm + 0.5) as u8;
                let pg = (color.g * a_norm + 0.5) as u8;
                let pb = (color.b * a_norm + 0.5) as u8;

                let idx = (y * 32 + x) * 4;
                bgra[idx + 0] = bgra[idx + 0].saturating_add(pb);
                bgra[idx + 1] = bgra[idx + 1].saturating_add(pg);
                bgra[idx + 2] = bgra[idx + 2].saturating_add(pr);
                bgra[idx + 3] = bgra[idx + 3].max(a);
            }
        }
    }
}

pub fn render_tray_icon(
    connected: bool,
    battery_topology: &Option<BatteryTopology>,
    single_battery: Option<BatteryInfo>,
    is_tws: bool,
) -> Option<HICON> {
    let light = is_system_light_theme();

    if !connected {
        let offset = if light {
            DISCONNECTED_LIGHT_OFFSET
        } else {
            DISCONNECTED_DARK_OFFSET
        };
        return create_hicon_from_bgra(&MASKS_BLOB[offset..offset + ICON_RAW_SIZE]);
    }

    let mut bgra = [0u8; ICON_RAW_SIZE];

    if is_tws {
        let (lvl_l, lvl_r) = match battery_topology {
            Some(BatteryTopology::Tws { left, right, .. }) => (left.level, right.level),
            _ => {
                let lvl = single_battery.map(|b| b.level).unwrap_or(100);
                (lvl, lvl)
            }
        };

        let mask_l: &[u8; 1024] = MASKS_BLOB[MASK_WF_L_OFFSET..MASK_WF_L_OFFSET + 1024]
            .try_into()
            .ok()?;
        let mask_r: &[u8; 1024] = MASKS_BLOB[MASK_WF_R_OFFSET..MASK_WF_R_OFFSET + 1024]
            .try_into()
            .ok()?;

        apply_mask(&mut bgra, mask_l, lvl_l, light, 7.2939, 24.7064);
        apply_mask(&mut bgra, mask_r, lvl_r, light, 7.2939, 24.7064);
    } else {
        let level = single_battery.map(|b| b.level).unwrap_or(100);
        let mask_wh: &[u8; 1024] = MASKS_BLOB[MASK_WH_OFFSET..MASK_WH_OFFSET + 1024]
            .try_into()
            .ok()?;
        apply_mask(&mut bgra, mask_wh, level, light, 4.04565, 27.9543);
    }

    create_hicon_from_bgra(&bgra)
}

pub fn create_hicon_from_bgra(pixels: &[u8]) -> Option<HICON> {
    if pixels.len() < ICON_RAW_SIZE {
        return None;
    }
    unsafe {
        let hbm_color: HBITMAP = CreateBitmap(
            32,
            32,
            1,
            32,
            pixels.as_ptr() as *const _,
        );
        if hbm_color.is_null() {
            return None;
        }

        let mask_bits = [0u8; 32 * 32 / 8];
        let hbm_mask: HBITMAP = CreateBitmap(
            32,
            32,
            1,
            1,
            mask_bits.as_ptr() as *const _,
        );
        if hbm_mask.is_null() {
            DeleteObject(hbm_color);
            return None;
        }

        let icon_info = ICONINFO {
            fIcon: 1,
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: hbm_mask,
            hbmColor: hbm_color,
        };

        let h_icon = CreateIconIndirect(&icon_info);
        DeleteObject(hbm_color);
        DeleteObject(hbm_mask);

        if h_icon.is_null() {
            None
        } else {
            Some(h_icon)
        }
    }
}

fn build_device_menu_bgra32(
    connected: bool,
    battery_topology: &Option<BatteryTopology>,
    single_battery: Option<BatteryInfo>,
    is_tws: bool,
    is_dark: bool,
) -> Option<[u8; ICON_RAW_SIZE]> {
    let light = !is_dark;
    let mut bgra32 = [0u8; ICON_RAW_SIZE];

    if !connected {
        let offset = if light {
            DISCONNECTED_LIGHT_OFFSET
        } else {
            DISCONNECTED_DARK_OFFSET
        };
        bgra32.copy_from_slice(&MASKS_BLOB[offset..offset + ICON_RAW_SIZE]);
    } else if is_tws {
        let (lvl_l, lvl_r) = match battery_topology {
            Some(BatteryTopology::Tws { left, right, .. }) => (left.level, right.level),
            _ => {
                let lvl = single_battery.map(|b| b.level).unwrap_or(100);
                (lvl, lvl)
            }
        };

        let mask_l: &[u8; 1024] = MASKS_BLOB[MASK_WF_L_OFFSET..MASK_WF_L_OFFSET + 1024]
            .try_into()
            .ok()?;
        let mask_r: &[u8; 1024] = MASKS_BLOB[MASK_WF_R_OFFSET..MASK_WF_R_OFFSET + 1024]
            .try_into()
            .ok()?;

        apply_mask(&mut bgra32, mask_l, lvl_l, light, 7.2939, 24.7064);
        apply_mask(&mut bgra32, mask_r, lvl_r, light, 7.2939, 24.7064);
    } else {
        let level = single_battery.map(|b| b.level).unwrap_or(100);
        let mask_wh: &[u8; 1024] = MASKS_BLOB[MASK_WH_OFFSET..MASK_WH_OFFSET + 1024]
            .try_into()
            .ok()?;
        apply_mask(&mut bgra32, mask_wh, level, light, 4.04565, 27.9543);
    }

    Some(bgra32)
}

fn resample_premul_bgra32(src: &[u8], src_size: usize, dst_size: usize) -> Vec<u32> {
    let mut out = vec![0u32; dst_size * dst_size];
    if dst_size == 0 || src_size == 0 || src.len() < src_size * src_size * 4 {
        return out;
    }
    if dst_size == src_size {
        for (i, dst_px) in out.iter_mut().enumerate() {
            let off = i * 4;
            *dst_px = u32::from_le_bytes([src[off], src[off + 1], src[off + 2], src[off + 3]]);
        }
        return out;
    }
    let scale = src_size as f32 / dst_size as f32;
    if scale > 1.0 {
        // Exact area-average integration when downscaling so edges stay sharp without shimmer.
        for dy in 0..dst_size {
            let sy0 = dy as f32 * scale;
            let sy1 = (dy + 1) as f32 * scale;
            let iy0 = (sy0.floor() as usize).min(src_size - 1);
            let iy1 = ((sy1.ceil() as usize).saturating_sub(1)).min(src_size - 1);
            for dx in 0..dst_size {
                let sx0 = dx as f32 * scale;
                let sx1 = (dx + 1) as f32 * scale;
                let ix0 = (sx0.floor() as usize).min(src_size - 1);
                let ix1 = ((sx1.ceil() as usize).saturating_sub(1)).min(src_size - 1);
                let mut sb = 0.0_f32;
                let mut sg = 0.0_f32;
                let mut sr = 0.0_f32;
                let mut sa = 0.0_f32;
                let mut wsum = 0.0_f32;
                for sy in iy0..=iy1 {
                    let wy = (sy1.min((sy + 1) as f32) - sy0.max(sy as f32)).max(0.0);
                    for sx in ix0..=ix1 {
                        let wx = (sx1.min((sx + 1) as f32) - sx0.max(sx as f32)).max(0.0);
                        let w = wx * wy;
                        let off = (sy * src_size + sx) * 4;
                        sb += src[off] as f32 * w;
                        sg += src[off + 1] as f32 * w;
                        sr += src[off + 2] as f32 * w;
                        sa += src[off + 3] as f32 * w;
                        wsum += w;
                    }
                }
                let inv = if wsum > 0.0 { 1.0 / wsum } else { 0.0 };
                out[dy * dst_size + dx] = u32::from_le_bytes([
                    (sb * inv).round().clamp(0.0, 255.0) as u8,
                    (sg * inv).round().clamp(0.0, 255.0) as u8,
                    (sr * inv).round().clamp(0.0, 255.0) as u8,
                    (sa * inv).round().clamp(0.0, 255.0) as u8,
                ]);
            }
        }
        return out;
    }

    for y in 0..dst_size {
        let sy = ((y as f32 + 0.5) * scale - 0.5).clamp(0.0, (src_size - 1) as f32);
        let y0 = sy.floor() as usize;
        let y1 = (y0 + 1).min(src_size - 1);
        let wy = sy - y0 as f32;
        for x in 0..dst_size {
            let sx = ((x as f32 + 0.5) * scale - 0.5).clamp(0.0, (src_size - 1) as f32);
            let x0 = sx.floor() as usize;
            let x1 = (x0 + 1).min(src_size - 1);
            let wx = sx - x0 as f32;

            let weights = [
                (y0 * src_size + x0, (1.0 - wx) * (1.0 - wy)),
                (y0 * src_size + x1, wx * (1.0 - wy)),
                (y1 * src_size + x0, (1.0 - wx) * wy),
                (y1 * src_size + x1, wx * wy),
            ];
            let mut b = 0.0_f32;
            let mut g = 0.0_f32;
            let mut r = 0.0_f32;
            let mut a = 0.0_f32;
            for (idx, w) in weights {
                let off = idx * 4;
                b += src[off] as f32 * w;
                g += src[off + 1] as f32 * w;
                r += src[off + 2] as f32 * w;
                a += src[off + 3] as f32 * w;
            }
            out[y * dst_size + x] = u32::from_le_bytes([
                b.round().clamp(0.0, 255.0) as u8,
                g.round().clamp(0.0, 255.0) as u8,
                r.round().clamp(0.0, 255.0) as u8,
                a.round().clamp(0.0, 255.0) as u8,
            ]);
        }
    }
    out
}

/// Renders the live battery-colored device menu icon as premultiplied BGRA pixels at `target_size` x `target_size`.
pub fn render_device_menu_pixels(
    connected: bool,
    battery_topology: &Option<BatteryTopology>,
    single_battery: Option<BatteryInfo>,
    is_tws: bool,
    is_dark: bool,
    target_size: usize,
) -> Option<Vec<u32>> {
    let bgra32 = build_device_menu_bgra32(connected, battery_topology, single_battery, is_tws, is_dark)?;
    Some(resample_premul_bgra32(&bgra32, 32, target_size.max(1)))
}

fn area_downsample_alpha(src: &[u8], src_size: usize, dst_size: usize) -> Vec<u8> {
    let mut out = vec![0u8; dst_size * dst_size];
    let scale = src_size as f32 / dst_size as f32;
    for dy in 0..dst_size {
        let sy0 = dy as f32 * scale;
        let sy1 = (dy + 1) as f32 * scale;
        let iy0 = (sy0.floor() as usize).min(src_size - 1);
        let iy1 = ((sy1.ceil() as usize).saturating_sub(1)).min(src_size - 1);
        for dx in 0..dst_size {
            let sx0 = dx as f32 * scale;
            let sx1 = (dx + 1) as f32 * scale;
            let ix0 = (sx0.floor() as usize).min(src_size - 1);
            let ix1 = ((sx1.ceil() as usize).saturating_sub(1)).min(src_size - 1);
            let mut acc = 0.0_f32;
            let mut wsum = 0.0_f32;
            for sy in iy0..=iy1 {
                let wy = (sy1.min((sy + 1) as f32) - sy0.max(sy as f32)).max(0.0);
                for sx in ix0..=ix1 {
                    let wx = (sx1.min((sx + 1) as f32) - sx0.max(sx as f32)).max(0.0);
                    let w = wx * wy;
                    acc += src[sy * src_size + sx] as f32 * w;
                    wsum += w;
                }
            }
            out[dy * dst_size + dx] = if wsum > 0.0 {
                (acc / wsum).round().clamp(0.0, 255.0) as u8
            } else {
                0
            };
        }
    }
    out
}

/// Renders a Segoe Fluent gutter icon as premultiplied BGRA pixels at `target_size` x `target_size`.
pub fn render_menu_icon_pixels(
    icon_idx: usize,
    is_dark: bool,
    disabled: bool,
    target_size: usize,
) -> Option<Vec<u32>> {
    render_menu_icon_pixels_styled(icon_idx, is_dark, disabled, None, target_size)
}

/// Renders a Segoe Fluent gutter icon with optional Windows accent tint and active contrast boost.
pub fn render_menu_icon_pixels_styled(
    icon_idx: usize,
    is_dark: bool,
    disabled: bool,
    active_accent_rgb: Option<(u8, u8, u8)>,
    target_size: usize,
) -> Option<Vec<u32>> {
    if icon_idx >= MENU_ICONS_COUNT || target_size == 0 {
        return None;
    }
    let base = icon_idx * MENU_ICON_STRIDE;
    if base + MENU_ICON_STRIDE > MENU_ICONS_BLOB.len() {
        return None;
    }

    let boost_active = active_accent_rgb.is_some() && !disabled;
    let (base_r, base_g, base_b) = match (disabled, active_accent_rgb, is_dark) {
        (true, _, true) => (138u8, 138u8, 138u8),
        (true, _, false) => (128u8, 128u8, 128u8),
        (false, Some((r, g, b)), _) => (r, g, b),
        (false, None, true) => (224u8, 224u8, 224u8),
        (false, None, false) => (31u8, 31u8, 31u8),
    };

    let tint = |alpha: &[u8]| -> Vec<u32> {
        alpha
            .iter()
            .map(|&raw_a| {
                let a = if boost_active && raw_a > 0 {
                    ((raw_a as f32 / 255.0).powf(0.82) * 255.0)
                        .round()
                        .clamp(0.0, 255.0) as u8
                } else {
                    raw_a
                };
                let r = ((base_r as u32 * a as u32 + 127) / 255) as u8;
                let g = ((base_g as u32 * a as u32 + 127) / 255) as u8;
                let b = ((base_b as u32 * a as u32 + 127) / 255) as u8;
                u32::from_le_bytes([b, g, r, a])
            })
            .collect()
    };

    match target_size {
        16 => Some(tint(&MENU_ICONS_BLOB[base..base + MENU_ICON_16_LEN])),
        20 => Some(tint(&MENU_ICONS_BLOB[base + MENU_ICON_20_OFF..base + MENU_ICON_20_OFF + MENU_ICON_20_LEN])),
        24 => Some(tint(&MENU_ICONS_BLOB[base + MENU_ICON_24_OFF..base + MENU_ICON_24_OFF + MENU_ICON_24_LEN])),
        48 => Some(tint(&MENU_ICONS_BLOB[base + MENU_ICON_48_OFF..base + MENU_ICON_48_OFF + MENU_ICON_48_LEN])),
        _ => {
            let mip48 = &MENU_ICONS_BLOB[base + MENU_ICON_48_OFF..base + MENU_ICON_48_OFF + MENU_ICON_48_LEN];
            if target_size < 48 {
                Some(tint(&area_downsample_alpha(mip48, 48, target_size)))
            } else {
                let mut alpha_up = vec![0u8; target_size * target_size];
                let scale = 48.0_f32 / target_size as f32;
                for y in 0..target_size {
                    let sy = ((y as f32 + 0.5) * scale - 0.5).clamp(0.0, 47.0);
                    let y0 = sy.floor() as usize;
                    let y1 = (y0 + 1).min(47);
                    let wy = sy - y0 as f32;
                    for x in 0..target_size {
                        let sx = ((x as f32 + 0.5) * scale - 0.5).clamp(0.0, 47.0);
                        let x0 = sx.floor() as usize;
                        let x1 = (x0 + 1).min(47);
                        let wx = sx - x0 as f32;
                        let a_f = mip48[y0 * 48 + x0] as f32 * (1.0 - wx) * (1.0 - wy)
                            + mip48[y0 * 48 + x1] as f32 * wx * (1.0 - wy)
                            + mip48[y1 * 48 + x0] as f32 * (1.0 - wx) * wy
                            + mip48[y1 * 48 + x1] as f32 * wx * wy;
                        alpha_up[y * target_size + x] = a_f.round().clamp(0.0, 255.0) as u8;
                    }
                }
                Some(tint(&alpha_up))
            }
        }
    }
}

pub fn render_device_menu_bitmap(
    connected: bool,
    battery_topology: &Option<BatteryTopology>,
    single_battery: Option<BatteryInfo>,
    is_tws: bool,
    is_dark: bool,
) -> Option<HBITMAP> {
    let bgra32 = build_device_menu_bgra32(connected, battery_topology, single_battery, is_tws, is_dark)?;

    let mut bgra16 = [0u8; 16 * 16 * 4];
    for y in 0..16 {
        for x in 0..16 {
            let mut b = 0u32;
            let mut g = 0u32;
            let mut r = 0u32;
            let mut a = 0u32;
            for dy in 0..2 {
                for dx in 0..2 {
                    let sx = x * 2 + dx;
                    let sy = y * 2 + dy;
                    let idx = (sy * 32 + sx) * 4;
                    b += bgra32[idx + 0] as u32;
                    g += bgra32[idx + 1] as u32;
                    r += bgra32[idx + 2] as u32;
                    a += bgra32[idx + 3] as u32;
                }
            }
            let out_idx = (y * 16 + x) * 4;
            bgra16[out_idx + 0] = (b / 4) as u8;
            bgra16[out_idx + 1] = (g / 4) as u8;
            bgra16[out_idx + 2] = (r / 4) as u8;
            bgra16[out_idx + 3] = (a / 4) as u8;
        }
    }

    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = 16;
        bmi.bmiHeader.biHeight = -16; // Top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB as u32;

        let mut bits_ptr: *mut std::ffi::c_void = null_mut();
        let hdc_screen = CreateCompatibleDC(null_mut());
        let hbm = CreateDIBSection(
            hdc_screen,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            null_mut(),
            0,
        );
        DeleteDC(hdc_screen);

        if hbm.is_null() || bits_ptr.is_null() {
            return None;
        }

        std::ptr::copy_nonoverlapping(bgra16.as_ptr(), bits_ptr as *mut u8, 16 * 16 * 4);
        Some(hbm)
    }
}

pub fn render_menu_bitmap(icon_idx: usize, is_dark: bool) -> Option<HBITMAP> {
    if icon_idx >= MENU_ICONS_COUNT {
        return None;
    }
    let offset = icon_idx * MENU_ICON_STRIDE;
    if offset + MENU_ICON_16_LEN > MENU_ICONS_BLOB.len() {
        return None;
    }
    let mask = &MENU_ICONS_BLOB[offset..offset + MENU_ICON_16_LEN];

    let (base_r, base_g, base_b) = if is_dark {
        (224u8, 224u8, 224u8) // #E0E0E0
    } else {
        (31u8, 31u8, 31u8) // #1F1F1F
    };

    unsafe {
        let mut bmi: BITMAPINFO = std::mem::zeroed();
        bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = 16;
        bmi.bmiHeader.biHeight = -16; // Top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = BI_RGB as u32;

        let mut bits_ptr: *mut std::ffi::c_void = null_mut();
        let hdc_screen = CreateCompatibleDC(null_mut());
        let hbm = CreateDIBSection(
            hdc_screen,
            &bmi,
            DIB_RGB_COLORS,
            &mut bits_ptr,
            null_mut(),
            0,
        );
        DeleteDC(hdc_screen);

        if hbm.is_null() || bits_ptr.is_null() {
            return None;
        }

        let slice = std::slice::from_raw_parts_mut(bits_ptr as *mut u8, 16 * 16 * 4);
        for i in 0..256 {
            let a = mask[i];
            let r = ((base_r as u32 * a as u32 + 127) / 255) as u8;
            let g = ((base_g as u32 * a as u32 + 127) / 255) as u8;
            let b = ((base_b as u32 * a as u32 + 127) / 255) as u8;
            let pixel_off = i * 4;
            slice[pixel_off] = b;
            slice[pixel_off + 1] = g;
            slice[pixel_off + 2] = r;
            slice[pixel_off + 3] = a;
        }

        Some(hbm)
    }
}

pub fn destroy_icon_safe(icon: HICON) {
    if !icon.is_null() {
        unsafe {
            DestroyIcon(icon);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_tier_colors() {
        // Full (green): 100% -> top color at y=4
        let c_100_top = compute_pixel_color(100, false, 4.04565, 4.04565, 27.9543);
        assert_eq!(c_100_top, ColorRgb::new(29.0, 81.0, 40.0));

        // Mid (amber): 50%
        let c_50_top = compute_pixel_color(50, false, 4.04565, 4.04565, 27.9543);
        assert_eq!(c_50_top, ColorRgb::new(109.0, 80.0, 0.0));

        // Low (pink): 20%
        let c_20_top = compute_pixel_color(20, false, 4.04565, 4.04565, 27.9543);
        assert_eq!(c_20_top, ColorRgb::new(140.0, 29.0, 24.0));

        // Crit (solid red): 5%
        let c_crit = compute_pixel_color(5, false, 15.0, 4.04565, 27.9543);
        assert_eq!(c_crit, ColorRgb::new(140.0, 29.0, 24.0));
    }

    #[test]
    fn test_blob_layout() {
        assert!(MASKS_BLOB.len() >= 11264);
        assert_eq!(MENU_ICONS_BLOB.len(), MENU_ICONS_COUNT * MENU_ICON_STRIDE);
    }

    #[test]
    fn test_render_menu_bitmap() {
        for idx in 0..MENU_ICONS_COUNT {
            let hbm_dark = render_menu_bitmap(idx, true);
            assert!(hbm_dark.is_some());
            unsafe {
                DeleteObject(hbm_dark.unwrap());
            }

            let hbm_light = render_menu_bitmap(idx, false);
            assert!(hbm_light.is_some());
            unsafe {
                DeleteObject(hbm_light.unwrap());
            }
        }
        assert!(render_menu_bitmap(999, true).is_none());
    }

    #[test]
    fn test_render_device_menu_bitmap() {
        // Connected WH with battery
        let hbm_wh = render_device_menu_bitmap(
            true,
            &None,
            Some(BatteryInfo { level: 85, charging: false }),
            false,
            true,
        );
        assert!(hbm_wh.is_some());
        unsafe {
            DeleteObject(hbm_wh.unwrap());
        }

        // Connected TWS
        let tws_topo = Some(BatteryTopology::Tws {
            left: BatteryInfo { level: 90, charging: true },
            right: BatteryInfo { level: 80, charging: false },
            case: Some(BatteryInfo { level: 100, charging: false }),
        });
        let hbm_tws = render_device_menu_bitmap(true, &tws_topo, None, true, false);
        assert!(hbm_tws.is_some());
        unsafe {
            DeleteObject(hbm_tws.unwrap());
        }

        // Disconnected
        let hbm_disc = render_device_menu_bitmap(false, &None, None, false, true);
        assert!(hbm_disc.is_some());
        unsafe {
            DeleteObject(hbm_disc.unwrap());
        }
    }

    #[test]
    fn test_render_scaled_menu_pixels() {
        for size in [16usize, 20, 24, 28, 32] {
            let px = render_menu_icon_pixels(MENU_ICON_ABOUT, true, false, size).unwrap();
            assert_eq!(px.len(), size * size);
            let px_dis = render_menu_icon_pixels(MENU_ICON_ABOUT, false, true, size).unwrap();
            assert_eq!(px_dis.len(), size * size);
            let dev = render_device_menu_pixels(
                true,
                &None,
                Some(BatteryInfo { level: 75, charging: false }),
                false,
                true,
                size,
            )
            .unwrap();
            assert_eq!(dev.len(), size * size);
        }
        assert!(render_menu_icon_pixels(MENU_ICON_ABOUT, true, false, 0).is_none());
        assert!(render_menu_icon_pixels(999, true, false, 20).is_none());

        let styled =
            render_menu_icon_pixels_styled(MENU_ICON_VOICE_FOCUS_FILLED, true, false, Some((237, 147, 163)), 20)
                .unwrap();
        assert!(styled.iter().any(|&p| p != 0));
        let styled_dis =
            render_menu_icon_pixels_styled(MENU_ICON_VOICE_FOCUS_FILLED, true, true, Some((237, 147, 163)), 20)
                .unwrap();
        let mono_dis = render_menu_icon_pixels(MENU_ICON_VOICE_FOCUS_FILLED, true, true, 20).unwrap();
        assert_eq!(styled_dis, mono_dis);
    }
}

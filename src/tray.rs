#![allow(unsafe_op_in_unsafe_fn, static_mut_refs)]

use std::mem::size_of;
use std::ptr::null_mut;
use std::sync::Arc;

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    AlphaBlend, BeginPaint, BitBlt, CreateCompatibleDC, CreateDIBSection, CreateFontIndirectW,
    CreatePen, CreateRectRgn, CreateSolidBrush, DeleteDC, DeleteObject, DrawTextW, EndPaint,
    ExcludeClipRect, FillRect, GetDC, GetSysColor, GetSysColorBrush, GetWindowDC, InvalidateRect,
    LineTo, MoveToEx, ReleaseDC, RestoreDC, RoundRect, SaveDC, SelectObject, SetBkColor, SetBkMode,
    SetTextColor, StretchBlt, UpdateWindow, WindowFromDC, AC_SRC_ALPHA, AC_SRC_OVER,
    BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION, DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER,
    DT_END_ELLIPSIS, DT_LEFT, DT_NOPREFIX, DT_RIGHT, DT_SINGLELINE, DT_VCENTER, HBITMAP, HBRUSH,
    HDC, HFONT, HRGN, LOGFONTW, PAINTSTRUCT, SRCCOPY,
};
use windows_sys::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, OpenClipboard, SetClipboardData,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryA};
use windows_sys::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows_sys::Win32::System::Registry::{
    HKEY_CURRENT_USER, KEY_READ, KEY_WRITE, REG_SZ, RegCloseKey, RegDeleteValueW,
    RegOpenKeyExW, RegQueryValueExW, RegSetValueExW, HKEY,
};
use windows_sys::Win32::System::Threading::GetCurrentThreadId;
use windows_sys::Win32::UI::Shell::{
    ShellExecuteW, Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_MODIFY,
    NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CallNextHookEx, CheckMenuItem, CheckMenuRadioItem, CreateIcon, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu,
    DestroyWindow, DispatchMessageW, DrawIconEx, EndMenu, GetClassNameW, GetClientRect, GetCursorPos,
    GetMenuItemCount, GetMenuItemID, GetMenuItemInfoW, GetMessageW, GetSystemMetrics, GetWindow,
    GetWindowRect, GetWindowTextW, GW_HWNDNEXT, IsChild, IsWindow, LoadCursorW, LoadIconW,
    MENUITEMINFOW, MIIM_FTYPE, MIIM_ID, MIIM_DATA, MIIM_STATE, MIIM_STRING, MIIM_SUBMENU, MSG,
    NONCLIENTMETRICSW, PostMessageW, PostQuitMessage, RegisterClassW, RegisterWindowMessageW,
    SendMessageW, SetForegroundWindow, SetMenuItemInfoW, SetWindowPos, SetWindowsHookExW,
    SetWindowTextW, ShowWindow, SystemParametersInfoW, TrackPopupMenuEx, TranslateMessage,
    UnhookWindowsHookEx, BS_OWNERDRAW, HCBT_CREATEWND, HHOOK, HICON, HMENU, IDC_ARROW,
    MF_BYCOMMAND, MF_CHECKED, MF_DISABLED, MF_GRAYED, MF_POPUP, MF_SEPARATOR, MF_STRING,
    MF_UNCHECKED, SM_CXMENUCHECK, SM_CXSCREEN, SM_CYSCREEN, SPI_GETNONCLIENTMETRICS, SWP_DRAWFRAME,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SWP_NOZORDER, SWP_SHOWWINDOW,
    SW_HIDE, SW_SHOWNORMAL, TPM_RECURSE, TPM_RETURNCMD, TPM_RIGHTBUTTON, WH_CBT, WINDOWPOS, WM_APP,
    WM_CLOSE, WM_COMMAND, WM_CREATE, WM_CTLCOLOREDIT, WM_CTLCOLORSTATIC, WM_DESTROY, WM_DRAWITEM,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONUP, WM_MEASUREITEM, WM_MENURBUTTONUP, WM_NCACTIVATE,
    WM_NCDESTROY, WM_NCPAINT, WM_NULL, WM_PAINT, WM_PRINT, WM_RBUTTONUP, WM_SETFONT,
    WM_SETTINGCHANGE, WM_USER, WM_WINDOWPOSCHANGED, WNDCLASSW, WS_CHILD, WS_EX_DLGMODALFRAME,
    WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_POPUP, WS_TABSTOP, WS_VISIBLE,
};

#[link(name = "user32")]
unsafe extern "system" {
    fn EnableWindow(hwnd: HWND, b_enable: i32) -> i32;
}

use crate::icon::{
    destroy_icon_safe, render_menu_icon_pixels_styled, render_tray_icon,
    MENU_ICON_ABOUT, MENU_ICON_ANC, MENU_ICON_APO, MENU_ICON_APO_FILLED, MENU_ICON_AUTOSTART,
    MENU_ICON_AUTOSTART_FILLED, MENU_ICON_CLEAR_BASS, MENU_ICON_CLEAR_BASS_FILLED,
    MENU_ICON_CODEC, MENU_ICON_CODEC_FILLED, MENU_ICON_DEBUG, MENU_ICON_DEBUG_FILLED,
    MENU_ICON_DEV_WF, MENU_ICON_DEV_WH, MENU_ICON_EQ, MENU_ICON_IN_EAR, MENU_ICON_IN_EAR_FILLED,
    MENU_ICON_LOGS, MENU_ICON_MULTIPOINT, MENU_ICON_MULTIPOINT_FILLED, MENU_ICON_OTHER,
    MENU_ICON_QUIT, MENU_ICON_REFRESH, MENU_ICON_RESTART, MENU_ICON_SOURCE,
    MENU_ICON_SPEAK_TO_CHAT, MENU_ICON_SPEAK_TO_CHAT_FILLED, MENU_ICON_TOUCH_SENSOR,
    MENU_ICON_TOUCH_SENSOR_FILLED, MENU_ICON_UNINSTALL, MENU_ICON_VOICE_FOCUS,
    MENU_ICON_VOICE_FOCUS_FILLED,
};
use crate::protocol::{AncMode, ConnectionMode, EqPreset, APO_NAMES};
use crate::state::{BatteryTopology, DeviceManager};

type HRESULT = i32;

const CF_UNICODETEXT: u32 = 13;
const ES_READONLY: u32 = 0x0800;
const ES_AUTOHSCROLL: u32 = 0x0080;
const SS_LEFT: u32 = 0x0000;
const WS_CAPTION: u32 = 0x00C00000;
const WS_SYSMENU: u32 = 0x00080000;
const WM_SETICON: u32 = 0x0080;
const WM_CTLCOLORBTN: u32 = 0x0135;
const VK_ESCAPE: u32 = 0x1B;
const PS_SOLID: i32 = 0;
const COLOR_BTNFACE: i32 = 15;
const COLOR_WINDOWTEXT: i32 = 8;

pub const APP_TITLE_VERSION: &str = concat!(
    "Sony Connect Tray v",
    env!("CARGO_PKG_VERSION_MAJOR"),
    ".",
    env!("CARGO_PKG_VERSION_MINOR")
);

#[inline]
const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) | ((g as u32) << 8) | ((b as u32) << 16)
}

#[repr(C)]
#[derive(Copy, Clone, Debug)]
#[allow(non_snake_case)]
pub struct MARGINS {
    pub cxLeftWidth: i32,
    pub cxRightWidth: i32,
    pub cyTopHeight: i32,
    pub cyBottomHeight: i32,
}

#[repr(C)]
#[allow(non_snake_case)]
struct DWM_BLURBEHIND {
    dwFlags: u32,
    fEnable: i32,
    hRgnBlur: HRGN,
    fTransitionOnMaximized: i32,
}

#[repr(C)]
#[allow(non_snake_case)]
struct ACCENT_POLICY {
    AccentState: u32,
    AccentFlags: u32,
    GradientColor: u32,
    AnimationId: u32,
}

#[repr(C)]
#[allow(non_snake_case)]
struct WINDOWCOMPOSITIONATTRIBUTEDATA {
    Attribute: u32,
    Data: *const std::ffi::c_void,
    SizeOfData: usize,
}

#[repr(C)]
#[allow(non_snake_case)]
struct DTTOPTS {
    dwSize: u32,
    dwFlags: u32,
    crText: u32,
    crBorder: u32,
    crShadow: u32,
    iTextShadowType: i32,
    ptShadowOffset: POINT,
    iBorderSize: i32,
    iFontPropId: i32,
    iColorPropId: i32,
    iStateId: i32,
    fApplyOverlay: i32,
    iGlowSize: i32,
    pfnDrawTextCallback: *const std::ffi::c_void,
    lParam: LPARAM,
}

type FnSetPreferredAppMode = unsafe extern "system" fn(i32) -> i32;
type FnAllowDarkModeForWindow = unsafe extern "system" fn(HWND, i32) -> i32;
type FnFlushMenuThemes = unsafe extern "system" fn();
type FnSetWindowTheme = unsafe extern "system" fn(HWND, *const u16, *const u16) -> HRESULT;
type FnOpenThemeData = unsafe extern "system" fn(HWND, *const u16) -> *mut std::ffi::c_void;
type FnCloseThemeData = unsafe extern "system" fn(*mut std::ffi::c_void) -> HRESULT;
type FnDrawThemeTextEx = unsafe extern "system" fn(
    *mut std::ffi::c_void,
    HDC,
    i32,
    i32,
    *const u16,
    i32,
    u32,
    *mut RECT,
    *const DTTOPTS,
) -> HRESULT;
type FnDwmSetWindowAttribute = unsafe extern "system" fn(HWND, u32, *const std::ffi::c_void, u32) -> HRESULT;
type FnDwmExtendFrameIntoClientArea = unsafe extern "system" fn(HWND, *const MARGINS) -> HRESULT;
type FnDwmEnableBlurBehindWindow = unsafe extern "system" fn(HWND, *const DWM_BLURBEHIND) -> HRESULT;
type FnDwmTransitionOwnedWindow = unsafe extern "system" fn(HWND, i32) -> HRESULT;
type FnSetWindowCompositionAttribute =
    unsafe extern "system" fn(HWND, *const WINDOWCOMPOSITIONATTRIBUTEDATA) -> i32;
type FnGetDpiForWindow = unsafe extern "system" fn(HWND) -> u32;
type FnSystemParametersInfoForDpi =
    unsafe extern "system" fn(u32, u32, *mut std::ffi::c_void, u32, u32) -> i32;
type SUBCLASSPROC = unsafe extern "system" fn(
    hwnd: HWND,
    u_msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    u_id_subclass: usize,
    dw_ref_data: usize,
) -> LRESULT;
type FnSetWindowSubclass = unsafe extern "system" fn(
    hwnd: HWND,
    pfn_subclass: SUBCLASSPROC,
    u_id_subclass: usize,
    dw_ref_data: usize,
) -> i32;
type FnRemoveWindowSubclass = unsafe extern "system" fn(
    hwnd: HWND,
    pfn_subclass: SUBCLASSPROC,
    u_id_subclass: usize,
) -> i32;
type FnDefSubclassProc = unsafe extern "system" fn(
    hwnd: HWND,
    u_msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT;
type FnLoadIconWithScaleDown = unsafe extern "system" fn(
    hinst: *mut std::ffi::c_void,
    psz_name: *const u16,
    cx: i32,
    cy: i32,
    phico: *mut HICON,
) -> HRESULT;

static mut FN_FLUSH_MENU_THEMES: Option<FnFlushMenuThemes> = None;
static mut FN_SET_WINDOW_THEME: Option<FnSetWindowTheme> = None;
static mut FN_ALLOW_DARK_MODE_WINDOW: Option<FnAllowDarkModeForWindow> = None;
static mut FN_OPEN_THEME_DATA: Option<FnOpenThemeData> = None;
static mut FN_CLOSE_THEME_DATA: Option<FnCloseThemeData> = None;
static mut FN_DRAW_THEME_TEXT_EX: Option<FnDrawThemeTextEx> = None;
static mut FN_DWM_SET_WINDOW_ATTRIBUTE: Option<FnDwmSetWindowAttribute> = None;
static mut FN_DWM_EXTEND_FRAME_INTO_CLIENT_AREA: Option<FnDwmExtendFrameIntoClientArea> = None;
static mut FN_DWM_ENABLE_BLUR_BEHIND_WINDOW: Option<FnDwmEnableBlurBehindWindow> = None;
static mut FN_DWM_TRANSITION_OWNED_WINDOW: Option<FnDwmTransitionOwnedWindow> = None;
static mut FN_SET_WINDOW_COMPOSITION_ATTRIBUTE: Option<FnSetWindowCompositionAttribute> = None;
static mut FN_GET_DPI_FOR_WINDOW: Option<FnGetDpiForWindow> = None;
static mut FN_SPI_FOR_DPI: Option<FnSystemParametersInfoForDpi> = None;
static mut FN_SET_WINDOW_SUBCLASS: Option<FnSetWindowSubclass> = None;
static mut FN_REMOVE_WINDOW_SUBCLASS: Option<FnRemoveWindowSubclass> = None;
static mut FN_DEF_SUBCLASS_PROC: Option<FnDefSubclassProc> = None;
static mut MENU_CBT_HOOK: HHOOK = null_mut();
static mut CBT_HOOK_REFCOUNT: usize = 0;
const SUBCLASS_ID_MENU: usize = 0x534F4E59; // "SONY" in hex
const DWMWA_WINDOW_CORNER_PREFERENCE: u32 = 33;
const DWMWA_BORDER_COLOR: u32 = 34;
const DWMWA_SYSTEMBACKDROP_TYPE: u32 = 38;
const DWMWA_COLOR_NONE: u32 = 0xFFFF_FFFE;
const DWMWCP_ROUND: u32 = 2;
const DWMSBT_TRANSIENTWINDOW: u32 = 3; // Acrylic

unsafe fn load_modern_system_icon(icon_id: *const u16, cx: i32, cy: i32) -> HICON {
    let comctl32 = LoadLibraryA(b"comctl32.dll\0".as_ptr());
    if !comctl32.is_null() {
        let func: Option<FnLoadIconWithScaleDown> =
            std::mem::transmute(GetProcAddress(comctl32, b"LoadIconWithScaleDown\0".as_ptr()));
        if let Some(load_scaled) = func {
            let mut hico: HICON = null_mut();
            if load_scaled(null_mut(), icon_id, cx, cy, &mut hico) == 0 && !hico.is_null() {
                return hico;
            }
        }
    }
    LoadIconW(null_mut(), icon_id)
}

pub unsafe fn init_dark_mode_support() {
    let uxtheme = LoadLibraryA(b"uxtheme.dll\0".as_ptr());
    if !uxtheme.is_null() {
        let fn_set_preferred: Option<FnSetPreferredAppMode> =
            std::mem::transmute(GetProcAddress(uxtheme, 135 as usize as *const u8));
        if let Some(set_preferred) = fn_set_preferred {
            set_preferred(1); // AllowDark
        }

        FN_ALLOW_DARK_MODE_WINDOW =
            std::mem::transmute(GetProcAddress(uxtheme, 133 as usize as *const u8));
        FN_FLUSH_MENU_THEMES =
            std::mem::transmute(GetProcAddress(uxtheme, 136 as usize as *const u8));
        FN_SET_WINDOW_THEME =
            std::mem::transmute(GetProcAddress(uxtheme, b"SetWindowTheme\0".as_ptr()));
        FN_OPEN_THEME_DATA =
            std::mem::transmute(GetProcAddress(uxtheme, b"OpenThemeData\0".as_ptr()));
        FN_CLOSE_THEME_DATA =
            std::mem::transmute(GetProcAddress(uxtheme, b"CloseThemeData\0".as_ptr()));
        FN_DRAW_THEME_TEXT_EX =
            std::mem::transmute(GetProcAddress(uxtheme, b"DrawThemeTextEx\0".as_ptr()));
    }

    let comctl32 = LoadLibraryA(b"comctl32.dll\0".as_ptr());
    if !comctl32.is_null() {
        FN_SET_WINDOW_SUBCLASS =
            std::mem::transmute(GetProcAddress(comctl32, b"SetWindowSubclass\0".as_ptr()));
        FN_REMOVE_WINDOW_SUBCLASS =
            std::mem::transmute(GetProcAddress(comctl32, b"RemoveWindowSubclass\0".as_ptr()));
        FN_DEF_SUBCLASS_PROC =
            std::mem::transmute(GetProcAddress(comctl32, b"DefSubclassProc\0".as_ptr()));
    }

    let dwmapi = LoadLibraryA(b"dwmapi.dll\0".as_ptr());
    if !dwmapi.is_null() {
        FN_DWM_SET_WINDOW_ATTRIBUTE =
            std::mem::transmute(GetProcAddress(dwmapi, b"DwmSetWindowAttribute\0".as_ptr()));
        FN_DWM_EXTEND_FRAME_INTO_CLIENT_AREA =
            std::mem::transmute(GetProcAddress(dwmapi, b"DwmExtendFrameIntoClientArea\0".as_ptr()));
        FN_DWM_ENABLE_BLUR_BEHIND_WINDOW =
            std::mem::transmute(GetProcAddress(dwmapi, b"DwmEnableBlurBehindWindow\0".as_ptr()));
        FN_DWM_TRANSITION_OWNED_WINDOW =
            std::mem::transmute(GetProcAddress(dwmapi, b"DwmTransitionOwnedWindow\0".as_ptr()));
    }

    let user32 = LoadLibraryA(b"user32.dll\0".as_ptr());
    if !user32.is_null() {
        FN_SET_WINDOW_COMPOSITION_ATTRIBUTE =
            std::mem::transmute(GetProcAddress(user32, b"SetWindowCompositionAttribute\0".as_ptr()));
        FN_GET_DPI_FOR_WINDOW =
            std::mem::transmute(GetProcAddress(user32, b"GetDpiForWindow\0".as_ptr()));
        FN_SPI_FOR_DPI =
            std::mem::transmute(GetProcAddress(user32, b"SystemParametersInfoForDpi\0".as_ptr()));
    }
}

pub unsafe fn apply_window_dark_mode(hwnd: HWND) {
    if let Some(allow_window) = FN_ALLOW_DARK_MODE_WINDOW {
        allow_window(hwnd, 1);
    }
    if let Some(set_theme) = FN_SET_WINDOW_THEME {
        let class = to_wide("DarkMode_Explorer");
        set_theme(hwnd, class.as_ptr(), null_mut());
    }
}

pub unsafe fn flush_menu_themes() {
    if let Some(flush) = FN_FLUSH_MENU_THEMES {
        flush();
    }
}

pub unsafe fn set_dwm_dark_mode(hwnd: HWND, enable: bool) {
    if let Some(dwm_func) = FN_DWM_SET_WINDOW_ATTRIBUTE {
        let val: i32 = if enable { 1 } else { 0 };
        let _ = dwm_func(hwnd, 20 /* DWMWA_USE_IMMERSIVE_DARK_MODE */, &val as *const _ as *const _, 4);
        let _ = dwm_func(hwnd, 19 /* DWMWA_USE_IMMERSIVE_DARK_MODE_BEFORE_20H1 */, &val as *const _ as *const _, 4);
    }
}

const WM_UAHDRAWMENU: u32 = 0x0091;
const WM_UAHNCPAINTMENUPOPUP: u32 = 0x0095;
const MN_SIZEWINDOW: u32 = 0x01E2;
const DTT_TEXTCOLOR: u32 = 1;
const DTT_COMPOSITED: u32 = 1 << 13;
const DWM_BB_ENABLE: u32 = 0x0001;
const DWM_BB_BLURREGION: u32 = 0x0002;
const DWM_BB_TRANSITIONONMAXIMIZED: u32 = 0x0004;
const WCA_ACCENT_POLICY: u32 = 19;
const MFT_OWNERDRAW: u32 = 0x0100;
const MFT_RADIOCHECK: u32 = 0x0200;
const MFT_SEPARATOR: u32 = 0x0800;
const MFS_CHECKED_FLAG: u32 = 0x0008;
const MFS_DISABLED_MASK: u32 = 0x0003;
const ODT_MENU: u32 = 1;
const ODS_CHECKED: u32 = 0x0008;
const ODS_DISABLED_MASK: u32 = 0x0006;

#[repr(C)]
struct MEASUREITEMSTRUCT {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_width: u32,
    item_height: u32,
    item_data: usize,
}

#[repr(C)]
struct UahMenu {
    hmenu: HMENU,
    hdc: HDC,
    dw_flags: u32,
}

#[inline]
fn premul_bgra(r: u8, g: u8, b: u8, a: u8) -> u32 {
    let pr = ((r as u32 * a as u32 + 127) / 255) as u8;
    let pg = ((g as u32 * a as u32 + 127) / 255) as u8;
    let pb = ((b as u32 * a as u32 + 127) / 255) as u8;
    u32::from_le_bytes([pb, pg, pr, a])
}

#[inline]
fn composite_fg_over_bgra(fg: u32, bg: u32) -> u32 {
    let [fb, fg_c, fr, fa] = fg.to_le_bytes();
    if fa == 0 {
        return bg;
    }
    if fa == 255 || bg == 0 {
        return fg;
    }
    let [bb, bg_c, br, ba] = bg.to_le_bytes();
    let inv_a = 255 - fa as u32;
    let ob = (fb as u32 + (bb as u32 * inv_a + 127) / 255).min(255) as u8;
    let og = (fg_c as u32 + (bg_c as u32 * inv_a + 127) / 255).min(255) as u8;
    let or = (fr as u32 + (br as u32 * inv_a + 127) / 255).min(255) as u8;
    let oa = (fa as u32 + (ba as u32 * inv_a + 127) / 255).min(255) as u8;
    u32::from_le_bytes([ob, og, or, oa])
}

unsafe fn create_top_down_dib(hdc: HDC, width: i32, height: i32) -> Option<(HBITMAP, *mut u32)> {
    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = width;
    bmi.bmiHeader.biHeight = -height;
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB;

    let mut bits_ptr: *mut std::ffi::c_void = null_mut();
    let hbm = CreateDIBSection(
        hdc,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        null_mut(),
        0,
    );
    if hbm.is_null() || bits_ptr.is_null() {
        if !hbm.is_null() {
            DeleteObject(hbm);
        }
        return None;
    }
    Some((hbm, bits_ptr as *mut u32))
}

unsafe fn fill_menu_rect_bgra(hdc: HDC, rc: &RECT, bgra: u32) {
    let width = rc.right - rc.left;
    let height = rc.bottom - rc.top;
    if hdc.is_null() || width <= 0 || height <= 0 {
        return;
    }
    let Some((hbm, bits)) = create_top_down_dib(hdc, 1, 1) else {
        return;
    };
    *bits = bgra;
    let mem_dc = CreateCompatibleDC(hdc);
    if !mem_dc.is_null() {
        let old_bm = SelectObject(mem_dc, hbm);
        StretchBlt(
            hdc,
            rc.left,
            rc.top,
            width,
            height,
            mem_dc,
            0,
            0,
            1,
            1,
            SRCCOPY,
        );
        SelectObject(mem_dc, old_bm);
        DeleteDC(mem_dc);
    }
    DeleteObject(hbm);
}

unsafe fn clear_menu_nc_frame_hdc(hwnd: HWND, hdc: HDC) {
    if hdc.is_null() {
        return;
    }
    let mut wrc: RECT = std::mem::zeroed();
    let mut crc: RECT = std::mem::zeroed();
    if GetWindowRect(hwnd, &mut wrc) != 0 && GetClientRect(hwnd, &mut crc) != 0 {
        let ww = wrc.right - wrc.left;
        let wh = wrc.bottom - wrc.top;
        let cw = crc.right - crc.left;
        let ch = crc.bottom - crc.top;
        let bx = ((ww - cw) / 2).max(0);
        let by = ((wh - ch) / 2).max(0);
        let saved = SaveDC(hdc);
        ExcludeClipRect(hdc, bx, by, bx + cw, by + ch);
        let frame_rc = RECT {
            left: 0,
            top: 0,
            right: ww,
            bottom: wh,
        };
        fill_menu_rect_bgra(hdc, &frame_rc, 0x0000_0000);
        if saved != 0 {
            RestoreDC(hdc, saved);
        }
    }
}

unsafe fn clear_menu_nc_frame(hwnd: HWND) {
    let hdc = GetWindowDC(hwnd);
    if hdc.is_null() {
        return;
    }
    clear_menu_nc_frame_hdc(hwnd, hdc);
    ReleaseDC(hwnd, hdc);
}

#[inline]
fn rounded_pill_bgra(x: i32, y: i32, w: i32, h: i32, dpi: u32, is_dark: bool) -> u32 {
    let scale = (dpi as f32 / 96.0).max(1.0);
    let pad_x = 4.0 * scale;
    let pad_y = 1.0 * scale;
    let radius = 4.0 * scale;
    let x0 = pad_x;
    let x1 = w as f32 - pad_x;
    let y0 = pad_y;
    let y1 = h as f32 - pad_y;
    if x1 <= x0 + 2.0 * radius || y1 <= y0 + 2.0 * radius {
        return 0x0000_0000;
    }
    let cx = (x0 + x1) * 0.5;
    let cy = (y0 + y1) * 0.5;
    let hx = (x1 - x0) * 0.5 - radius;
    let hy = (y1 - y0) * 0.5 - radius;
    let qx = (x as f32 + 0.5 - cx).abs() - hx;
    let qy = (y as f32 + 0.5 - cy).abs() - hy;
    let dist = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - radius;
    let cov = (0.5 - dist).clamp(0.0, 1.0);
    if cov <= 0.0 {
        return 0x0000_0000;
    }
    if is_dark {
        premul_bgra(255, 255, 255, (22.0 * cov).round() as u8)
    } else {
        premul_bgra(0, 0, 0, (14.0 * cov).round() as u8)
    }
}

struct MenuItemMeta {
    is_separator: bool,
    is_disabled: bool,
    is_checked: bool,
    is_radio: bool,
    has_submenu: bool,
    text: Vec<u16>,
}

unsafe fn get_menu_item_meta(hmenu: HMENU, pos: u32) -> Option<MenuItemMeta> {
    if hmenu.is_null() {
        return None;
    }
    let mut text_buf = vec![0u16; 256];
    let mut mii: MENUITEMINFOW = std::mem::zeroed();
    mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
    mii.fMask = MIIM_FTYPE | MIIM_STATE | MIIM_SUBMENU | MIIM_STRING;
    mii.dwTypeData = text_buf.as_mut_ptr();
    mii.cch = text_buf.len() as u32;
    if GetMenuItemInfoW(hmenu, pos, 1, &mut mii) == 0 {
        return None;
    }
    let len = (mii.cch as usize).min(text_buf.len().saturating_sub(1));
    text_buf.truncate(len);
    Some(MenuItemMeta {
        is_separator: (mii.fType & MFT_SEPARATOR) != 0,
        is_disabled: (mii.fState & MFS_DISABLED_MASK) != 0,
        is_checked: (mii.fState & MFS_CHECKED_FLAG) != 0,
        is_radio: (mii.fType & MFT_RADIOCHECK) != 0,
        has_submenu: !mii.hSubMenu.is_null(),
        text: text_buf,
    })
}

unsafe fn get_dpi_menu_font(dpi: u32) -> HFONT {
    let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
    ncm.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;
    let ok = if let Some(spi_dpi) = FN_SPI_FOR_DPI {
        spi_dpi(
            SPI_GETNONCLIENTMETRICS,
            ncm.cbSize,
            &mut ncm as *mut _ as *mut std::ffi::c_void,
            0,
            dpi,
        )
    } else {
        SystemParametersInfoW(
            SPI_GETNONCLIENTMETRICS,
            ncm.cbSize,
            &mut ncm as *mut _ as *mut std::ffi::c_void,
            0,
        )
    };
    if ok != 0 {
        CreateFontIndirectW(&ncm.lfMenuFont)
    } else {
        null_mut()
    }
}

#[allow(clippy::too_many_arguments)]
unsafe fn render_dtt_menu_text(
    hwnd: HWND,
    ref_hdc: HDC,
    w: i32,
    h: i32,
    dpi: u32,
    text_left: i32,
    text_right: i32,
    text: &[u16],
    is_dark: bool,
    is_selected: bool,
    is_disabled: bool,
    dst_pixels: &mut [u32],
) -> bool {
    let (Some(open_theme), Some(close_theme), Some(draw_text_ex)) =
        (FN_OPEN_THEME_DATA, FN_CLOSE_THEME_DATA, FN_DRAW_THEME_TEXT_EX)
    else {
        return false;
    };
    if text.is_empty() {
        return false;
    }

    let menu_class: [u16; 5] = [b'M' as u16, b'e' as u16, b'n' as u16, b'u' as u16, 0];
    let htheme = open_theme(hwnd, menu_class.as_ptr());
    if htheme.is_null() {
        return false;
    }

    let Some((text_bm, text_bits)) = create_top_down_dib(ref_hdc, w, h) else {
        close_theme(htheme);
        return false;
    };
    let text_dc = CreateCompatibleDC(ref_hdc);
    if text_dc.is_null() {
        DeleteObject(text_bm);
        close_theme(htheme);
        return false;
    }

    let text_pixels = std::slice::from_raw_parts_mut(text_bits, (w * h) as usize);
    text_pixels.fill(0x0000_0000);

    let old_bm = SelectObject(text_dc, text_bm);
    let hfont = get_dpi_menu_font(dpi);
    let old_font = if !hfont.is_null() {
        SelectObject(text_dc, hfont)
    } else {
        null_mut()
    };

    let cr_text = match (is_dark, is_disabled) {
        (true, true) => rgb(138, 138, 138),
        (true, false) => rgb(255, 255, 255),
        (false, true) => rgb(128, 128, 128),
        (false, false) => rgb(0, 0, 0),
    };
    let state_id = match (is_selected, is_disabled) {
        (true, true) => 4,
        (false, true) => 3,
        (true, false) => 2,
        (false, false) => 1,
    };

    let mut opts: DTTOPTS = std::mem::zeroed();
    opts.dwSize = size_of::<DTTOPTS>() as u32;
    opts.dwFlags = DTT_COMPOSITED | DTT_TEXTCOLOR;
    opts.crText = cr_text;

    let tab_pos = text.iter().position(|&c| c == b'\t' as u16);
    let (left_slice, right_slice) = match tab_pos {
        Some(pos) => (&text[..pos], &text[pos + 1..]),
        None => (text, &[][..]),
    };

    let mut ok = true;
    if !left_slice.is_empty() {
        let mut rc_left = RECT {
            left: text_left,
            top: 0,
            right: text_right,
            bottom: h,
        };
        let hr = draw_text_ex(
            htheme,
            text_dc,
            14,
            state_id,
            left_slice.as_ptr(),
            left_slice.len() as i32,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            &mut rc_left,
            &opts,
        );
        if hr != 0 {
            ok = false;
        }
    }
    if ok && !right_slice.is_empty() {
        let mut rc_right = RECT {
            left: text_left,
            top: 0,
            right: text_right,
            bottom: h,
        };
        let _ = draw_text_ex(
            htheme,
            text_dc,
            14,
            state_id,
            right_slice.as_ptr(),
            right_slice.len() as i32,
            DT_RIGHT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
            &mut rc_right,
            &opts,
        );
    }

    if !old_font.is_null() {
        SelectObject(text_dc, old_font);
    }
    if !hfont.is_null() {
        DeleteObject(hfont);
    }
    SelectObject(text_dc, old_bm);
    DeleteDC(text_dc);
    close_theme(htheme);

    if ok {
        for (dst, &fg) in dst_pixels.iter_mut().zip(text_pixels.iter()) {
            if fg != 0 {
                *dst = composite_fg_over_bgra(fg, *dst);
            }
        }
    }

    DeleteObject(text_bm);
    ok
}

#[inline]
fn dp(val: i32, dpi: u32) -> i32 {
    ((val as f32) * (dpi as f32 / 96.0).max(1.0)).round() as i32
}

#[derive(Clone, Copy)]
enum OwnerMenuIcon {
    None,
    Static(usize),
}

struct OwnerMenuItemData {
    hmenu: HMENU,
    pos: u32,
    icon: OwnerMenuIcon,
    has_submenu: bool,
    min_width_sample: Option<Vec<u16>>,
}

static mut ACTIVE_MENU_HWNDS: Vec<HWND> = Vec::new();

pub unsafe fn invalidate_open_menus() {
    ACTIVE_MENU_HWNDS.retain(|&h| !h.is_null());
    for &hwnd in &ACTIVE_MENU_HWNDS {
        let _ = InvalidateRect(hwnd, null_mut(), 0);
    }
}

#[inline]
fn scale_premul_bgra(bgra: u32, cov: f32) -> u32 {
    let c = cov.clamp(0.0, 1.0);
    if c <= 0.0 {
        return 0;
    }
    if c >= 1.0 {
        return bgra;
    }
    let [b, g, r, a] = bgra.to_le_bytes();
    u32::from_le_bytes([
        (b as f32 * c).round() as u8,
        (g as f32 * c).round() as u8,
        (r as f32 * c).round() as u8,
        (a as f32 * c).round() as u8,
    ])
}

fn draw_sdf_circle(
    pixels: &mut [u32],
    w: i32,
    h: i32,
    cx: f32,
    cy: f32,
    radius: f32,
    bgra: u32,
) {
    let y0 = (cy - radius - 1.5).floor().max(0.0) as i32;
    let y1 = ((cy + radius + 1.5).ceil() as i32).min(h - 1);
    let x0 = (cx - radius - 1.5).floor().max(0.0) as i32;
    let x1 = ((cx + radius + 1.5).ceil() as i32).min(w - 1);
    for y in y0..=y1 {
        let py = y as f32 + 0.5;
        let row = (y * w) as usize;
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
            let cov = (radius + 0.5 - d).clamp(0.0, 1.0);
            if cov > 0.0 {
                let idx = row + x as usize;
                pixels[idx] = composite_fg_over_bgra(scale_premul_bgra(bgra, cov), pixels[idx]);
            }
        }
    }
}

#[inline]
fn dist_point_to_segment(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let vx = bx - ax;
    let vy = by - ay;
    let len_sq = vx * vx + vy * vy;
    if len_sq <= 1e-6 {
        return ((px - ax).powi(2) + (py - ay).powi(2)).sqrt();
    }
    let t = (((px - ax) * vx + (py - ay) * vy) / len_sq).clamp(0.0, 1.0);
    let dx = px - (ax + t * vx);
    let dy = py - (ay + t * vy);
    (dx * dx + dy * dy).sqrt()
}

#[allow(clippy::too_many_arguments)]
fn draw_sdf_two_segments(
    pixels: &mut [u32],
    w: i32,
    h: i32,
    ax: f32,
    ay: f32,
    bx: f32,
    by: f32,
    cx: f32,
    cy: f32,
    half_thick: f32,
    bgra: u32,
) {
    let pad = half_thick + 1.5;
    let x0 = (ax.min(bx).min(cx) - pad).floor().max(0.0) as i32;
    let x1 = ((ax.max(bx).max(cx) + pad).ceil() as i32).min(w - 1);
    let y0 = (ay.min(by).min(cy) - pad).floor().max(0.0) as i32;
    let y1 = ((ay.max(by).max(cy) + pad).ceil() as i32).min(h - 1);
    for y in y0..=y1 {
        let py = y as f32 + 0.5;
        let row = (y * w) as usize;
        for x in x0..=x1 {
            let px = x as f32 + 0.5;
            let d1 = dist_point_to_segment(px, py, ax, ay, bx, by);
            let d2 = dist_point_to_segment(px, py, bx, by, cx, cy);
            let cov = (half_thick + 0.5 - d1.min(d2)).clamp(0.0, 1.0);
            if cov > 0.0 {
                let idx = row + x as usize;
                pixels[idx] = composite_fg_over_bgra(scale_premul_bgra(bgra, cov), pixels[idx]);
            }
        }
    }
}

fn composite_icon_pixels(
    dst: &mut [u32],
    dst_w: i32,
    dst_h: i32,
    src: &[u32],
    src_sz: usize,
    x0: i32,
    y0: i32,
) {
    let sz = src_sz as i32;
    for sy in 0..sz {
        let dy = y0 + sy;
        if dy < 0 || dy >= dst_h {
            continue;
        }
        let src_row = sy as usize * src_sz;
        let dst_row = (dy * dst_w) as usize;
        for sx in 0..sz {
            let dx = x0 + sx;
            if dx < 0 || dx >= dst_w {
                continue;
            }
            let fg = src[src_row + sx as usize];
            if fg != 0 {
                let idx = dst_row + dx as usize;
                dst[idx] = composite_fg_over_bgra(fg, dst[idx]);
            }
        }
    }
}

unsafe fn measure_menu_text_width(dpi: u32, text: &[u16]) -> i32 {
    if text.is_empty() {
        return 0;
    }
    let hdc = GetDC(null_mut());
    if hdc.is_null() {
        return 0;
    }
    let hfont = get_dpi_menu_font(dpi);
    let old_font = if !hfont.is_null() {
        SelectObject(hdc, hfont)
    } else {
        null_mut()
    };

    let tab_pos = text.iter().position(|&c| c == b'\t' as u16);
    let (left_slice, right_slice) = match tab_pos {
        Some(pos) => (&text[..pos], &text[pos + 1..]),
        None => (text, &[][..]),
    };

    let measure_slice = |s: &[u16]| -> i32 {
        if s.is_empty() {
            return 0;
        }
        let mut rc = RECT { left: 0, top: 0, right: 0, bottom: 0 };
        DrawTextW(hdc, s.as_ptr(), s.len() as i32, &mut rc, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
        (rc.right - rc.left).max(0)
    };

    let left_w = measure_slice(left_slice);
    let right_w = if right_slice.is_empty() {
        0
    } else {
        dp(16, dpi) + measure_slice(right_slice)
    };

    if !old_font.is_null() {
        SelectObject(hdc, old_font);
    }
    if !hfont.is_null() {
        DeleteObject(hfont);
    }
    ReleaseDC(null_mut(), hdc);
    left_w + right_w
}

unsafe fn prepare_fluent_owner_draw_menu(
    hmenu: HMENU,
    icons: &[(usize, u32, OwnerMenuIcon)],
    store: &mut Vec<Box<OwnerMenuItemData>>,
) {
    if hmenu.is_null() {
        return;
    }
    let count = GetMenuItemCount(hmenu);
    if count <= 0 {
        return;
    }
    for pos in 0..(count as u32) {
        let mut mii: MENUITEMINFOW = std::mem::zeroed();
        mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
        mii.fMask = MIIM_FTYPE | MIIM_ID | MIIM_SUBMENU;
        if GetMenuItemInfoW(hmenu, pos, 1, &mut mii) == 0 {
            continue;
        }
        let sub = mii.hSubMenu;
        let icon = icons
            .iter()
            .rev()
            .find(|&&(m, p, _)| m == hmenu as usize && p == pos)
            .map(|&(_, _, ic)| ic)
            .unwrap_or(OwnerMenuIcon::None);
        let min_width_sample = if mii.wID == ID_HEADER_STATUS as u32 {
            Some(to_wide("status: connecting..."))
        } else {
            None
        };
        let mut boxed = Box::new(OwnerMenuItemData {
            hmenu,
            pos,
            icon,
            has_submenu: !sub.is_null(),
            min_width_sample,
        });
        let ptr = boxed.as_mut() as *mut OwnerMenuItemData as usize;
        store.push(boxed);

        let mut upd: MENUITEMINFOW = std::mem::zeroed();
        upd.cbSize = size_of::<MENUITEMINFOW>() as u32;
        upd.fMask = MIIM_FTYPE | MIIM_DATA;
        upd.fType = mii.fType | MFT_OWNERDRAW;
        upd.dwItemData = ptr;
        SetMenuItemInfoW(hmenu, pos, 1, &upd);

        if !sub.is_null() {
            prepare_fluent_owner_draw_menu(sub, icons, store);
        }
    }
}

unsafe fn update_owner_item_icon(hmenu: HMENU, item_id: usize, icon: OwnerMenuIcon) {
    if hmenu.is_null() {
        return;
    }
    let mut mii: MENUITEMINFOW = std::mem::zeroed();
    mii.cbSize = size_of::<MENUITEMINFOW>() as u32;
    mii.fMask = MIIM_DATA;
    if GetMenuItemInfoW(hmenu, item_id as u32, 0, &mut mii) != 0 && mii.dwItemData != 0 {
        let data = mii.dwItemData as *mut OwnerMenuItemData;
        (*data).icon = icon;
    }
}

const MENU_ROW_DP: i32 = 22;
const MENU_SEP_DP: i32 = 7;
const MENU_ICON_X_DP: i32 = 10;
const MENU_ICON_SZ_DP: i32 = 16;
const MENU_ICON_GAP_DP: i32 = 8;
const MENU_RIGHT_DP: i32 = 10;
const MENU_RIGHT_SUB_DP: i32 = 24;

unsafe fn handle_owner_menu_measure_item(hwnd_owner: HWND, lparam: LPARAM) -> LRESULT {
    let mis = lparam as *mut MEASUREITEMSTRUCT;
    if mis.is_null() || (*mis).ctl_type != ODT_MENU {
        return 0;
    }
    let data = (*mis).item_data as *const OwnerMenuItemData;
    if data.is_null() {
        return 0;
    }
    let dpi = FN_GET_DPI_FOR_WINDOW.map(|f| f(hwnd_owner)).unwrap_or(96).max(96);
    let meta = get_menu_item_meta((*data).hmenu, (*data).pos);
    if meta.as_ref().is_some_and(|m| m.is_separator) {
        (*mis).item_height = dp(MENU_SEP_DP, dpi) as u32;
        (*mis).item_width = dp(60, dpi) as u32;
        return 1;
    }

    (*mis).item_height = dp(MENU_ROW_DP, dpi) as u32;
    let icon_sz = dp(MENU_ICON_SZ_DP, dpi).max(16);
    let x_text = dp(MENU_ICON_X_DP, dpi) + icon_sz + dp(MENU_ICON_GAP_DP, dpi);
    let has_sub = (*data).has_submenu || meta.as_ref().is_some_and(|m| m.has_submenu);
    let right_pad = dp(if has_sub { MENU_RIGHT_SUB_DP } else { MENU_RIGHT_DP }, dpi);
    let mut text_w = meta
        .as_ref()
        .map_or(0, |m| measure_menu_text_width(dpi, &m.text));
    if let Some(ref sample) = (*data).min_width_sample {
        text_w = text_w.max(measure_menu_text_width(dpi, sample));
    }
    let cx_adj = (GetSystemMetrics(SM_CXMENUCHECK) - dp(4, dpi)).max(0);
    (*mis).item_width = (x_text + text_w + right_pad - cx_adj).max(dp(120, dpi)) as u32;
    1
}

fn is_menu_icon_active(icon_idx: usize, is_checked: bool) -> bool {
    is_checked
        || matches!(
            icon_idx,
            MENU_ICON_CLEAR_BASS_FILLED
                | MENU_ICON_CODEC_FILLED
                | MENU_ICON_MULTIPOINT_FILLED
                | MENU_ICON_APO_FILLED
                | MENU_ICON_AUTOSTART_FILLED
                | MENU_ICON_DEBUG_FILLED
                | MENU_ICON_TOUCH_SENSOR_FILLED
                | MENU_ICON_IN_EAR_FILLED
                | MENU_ICON_SPEAK_TO_CHAT_FILLED
                | MENU_ICON_VOICE_FOCUS_FILLED
        )
}

unsafe fn handle_owner_menu_draw_item(lparam: LPARAM) -> LRESULT {
    let dis = lparam as *const DRAWITEMSTRUCT;
    if dis.is_null() || (*dis).ctl_type != ODT_MENU {
        return 0;
    }
    let data = (*dis).item_data as *const OwnerMenuItemData;
    if data.is_null() {
        return 0;
    }
    let orig_hdc = (*dis).hdc;
    let rc = (*dis).rc_item;
    let w = rc.right - rc.left;
    let h = rc.bottom - rc.top;
    if orig_hdc.is_null() || w <= 0 || h <= 0 || w > 2048 || h > 512 {
        return 0;
    }

    let Some((hbm, bits)) = create_top_down_dib(orig_hdc, w, h) else {
        return 0;
    };
    let mem_dc = CreateCompatibleDC(orig_hdc);
    if mem_dc.is_null() {
        DeleteObject(hbm);
        return 0;
    }

    let pixels = std::slice::from_raw_parts_mut(bits, (w * h) as usize);
    pixels.fill(0x0000_0000);
    let old_bm = SelectObject(mem_dc, hbm);

    let hwnd_menu = WindowFromDC(orig_hdc);
    let dpi = if !hwnd_menu.is_null() {
        FN_GET_DPI_FOR_WINDOW.map(|f| f(hwnd_menu)).unwrap_or(96).max(96)
    } else {
        96
    };
    let is_dark = is_system_dark_mode();
    let meta = get_menu_item_meta((*data).hmenu, (*data).pos);

    let is_selected = ((*dis).item_state & ODS_SELECTED) != 0;
    let is_disabled = ((*dis).item_state & ODS_DISABLED_MASK) != 0
        || meta.as_ref().is_some_and(|m| m.is_disabled);
    let is_checked = ((*dis).item_state & ODS_CHECKED) != 0
        || meta.as_ref().is_some_and(|m| m.is_checked);
    let is_separator = meta.as_ref().map_or(h <= dp(14, dpi), |m| m.is_separator);

    let mut exclude_native_arrow = false;
    if is_separator {
        let sep_col = if is_dark {
            premul_bgra(255, 255, 255, 22)
        } else {
            premul_bgra(0, 0, 0, 20)
        };
        let pad_x = dp(4, dpi).max(0).min(w / 2);
        let y_mid = h / 2;
        if y_mid >= 0 && y_mid < h {
            let row = (y_mid * w) as usize;
            for x in pad_x..(w - pad_x) {
                pixels[row + x as usize] = sep_col;
            }
        }
    } else {
        if is_selected && !is_disabled {
            for y in 0..h {
                let row = (y * w) as usize;
                for x in 0..w {
                    pixels[row + x as usize] = rounded_pill_bgra(x, y, w, h, dpi, is_dark);
                }
            }
        }

        let icon_sz = dp(MENU_ICON_SZ_DP, dpi).max(16);
        let x0 = dp(MENU_ICON_X_DP, dpi);
        let y0 = (h - icon_sz) / 2;

        match (*data).icon {
            OwnerMenuIcon::Static(icon_idx) => {
                let active_accent = if is_menu_icon_active(icon_idx, is_checked) {
                    Some(get_menu_accent_rgb(is_dark))
                } else {
                    None
                };
                if let Some(icon_px) = render_menu_icon_pixels_styled(
                    icon_idx,
                    is_dark,
                    is_disabled,
                    active_accent,
                    icon_sz as usize,
                ) {
                    composite_icon_pixels(pixels, w, h, &icon_px, icon_sz as usize, x0, y0);
                }
            }
            OwnerMenuIcon::None => {
                if is_checked {
                    let glyph_col = match (is_dark, is_disabled) {
                        (true, false) => premul_bgra(255, 255, 255, 235),
                        (true, true) => premul_bgra(138, 138, 138, 200),
                        (false, false) => premul_bgra(0, 0, 0, 225),
                        (false, true) => premul_bgra(128, 128, 128, 200),
                    };
                    let cx = x0 as f32 + icon_sz as f32 * 0.5;
                    let cy = h as f32 * 0.5;
                    let s = icon_sz as f32;
                    if meta.as_ref().is_some_and(|m| m.is_radio) {
                        draw_sdf_circle(pixels, w, h, cx, cy, (s * 0.16).max(2.0), glyph_col);
                    } else {
                        draw_sdf_two_segments(
                            pixels,
                            w,
                            h,
                            cx - 0.28 * s,
                            cy + 0.02 * s,
                            cx - 0.06 * s,
                            cy + 0.24 * s,
                            cx + 0.30 * s,
                            cy - 0.22 * s,
                            (0.065 * s).max(0.75),
                            glyph_col,
                        );
                    }
                }
            }
        }

        let x_text = dp(MENU_ICON_X_DP, dpi) + icon_sz + dp(MENU_ICON_GAP_DP, dpi);
        let has_sub = (*data).has_submenu || meta.as_ref().is_some_and(|m| m.has_submenu);
        let right_reserve = dp(if has_sub { MENU_RIGHT_SUB_DP } else { MENU_RIGHT_DP }, dpi);
        let text_right = (w - right_reserve).max(x_text + 8);
        if let Some(ref m) = meta
            && !m.text.is_empty()
        {
            let _ = render_dtt_menu_text(
                hwnd_menu,
                orig_hdc,
                w,
                h,
                dpi,
                x_text,
                text_right,
                &m.text,
                is_dark,
                is_selected && !is_disabled,
                is_disabled,
                pixels,
            );
        }

        if has_sub {
            exclude_native_arrow = true;
            let scale = (dpi as f32 / 96.0).max(1.0);
            let cx = (w - dp(14, dpi)) as f32;
            let cy = h as f32 * 0.5;
            let chev_col = match (is_dark, is_disabled) {
                (true, false) => premul_bgra(255, 255, 255, 195),
                (true, true) => premul_bgra(138, 138, 138, 140),
                (false, false) => premul_bgra(0, 0, 0, 180),
                (false, true) => premul_bgra(128, 128, 128, 140),
            };
            draw_sdf_two_segments(
                pixels,
                w,
                h,
                cx - 2.0 * scale,
                cy - 4.0 * scale,
                cx + 2.0 * scale,
                cy,
                cx - 2.0 * scale,
                cy + 4.0 * scale,
                (0.65 * scale).max(0.65),
                chev_col,
            );
        }
    }

    BitBlt(orig_hdc, rc.left, rc.top, w, h, mem_dc, 0, 0, SRCCOPY);
    if exclude_native_arrow {
        ExcludeClipRect(
            orig_hdc,
            (rc.right - dp(12, dpi)).max(rc.left),
            rc.top,
            rc.right,
            rc.bottom,
        );
    }
    SelectObject(mem_dc, old_bm);
    DeleteDC(mem_dc);
    DeleteObject(hbm);
    1
}

unsafe fn trigger_window_nc_rendering(hwnd: HWND) {
    DefWindowProcW(hwnd, WM_NCACTIVATE, 1, 0);
    SetWindowPos(
        hwnd,
        null_mut(),
        0,
        0,
        0,
        0,
        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER | SWP_DRAWFRAME | SWP_NOACTIVATE,
    );
}

unsafe fn hide_menu_sys_shadow(hwnd: HWND) {
    let next_hwnd = GetWindow(hwnd, GW_HWNDNEXT);
    if next_hwnd.is_null() {
        return;
    }
    let mut class_buf = [0u16; 16];
    let len = GetClassNameW(next_hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
    if len == 9 {
        let target: [u16; 9] = [
            b'S' as u16, b'y' as u16, b's' as u16, b'S' as u16, b'h' as u16, b'a' as u16,
            b'd' as u16, b'o' as u16, b'w' as u16,
        ];
        if class_buf[..9] == target {
            ShowWindow(next_hwnd, SW_HIDE);
        }
    }
}

unsafe extern "system" fn menu_subclass_proc(
    hwnd: HWND,
    u_msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    u_id_subclass: usize,
    _dw_ref_data: usize,
) -> LRESULT {
    let call_default = |h: HWND, m: u32, w: WPARAM, l: LPARAM| -> LRESULT {
        if let Some(def_proc) = FN_DEF_SUBCLASS_PROC {
            def_proc(h, m, w, l)
        } else {
            DefWindowProcW(h, m, w, l)
        }
    };

    match u_msg {
        WM_CREATE => {
            if !ACTIVE_MENU_HWNDS.contains(&hwnd) {
                ACTIVE_MENU_HWNDS.push(hwnd);
            }
            let is_dark = is_system_dark_mode();
            if let Some(allow_window) = FN_ALLOW_DARK_MODE_WINDOW {
                allow_window(hwnd, if is_dark { 1 } else { 0 });
            }
            set_dwm_dark_mode(hwnd, is_dark);
            call_default(hwnd, u_msg, wparam, lparam)
        }
        MN_SIZEWINDOW => {
            let res = call_default(hwnd, u_msg, wparam, lparam);
            apply_menu_mica_alt(hwnd);
            res
        }
        WM_WINDOWPOSCHANGED => {
            let res = call_default(hwnd, u_msg, wparam, lparam);
            let wp = lparam as *const WINDOWPOS;
            if !wp.is_null() && ((*wp).flags & SWP_SHOWWINDOW) != 0 {
                hide_menu_sys_shadow(hwnd);
                trigger_window_nc_rendering(hwnd);
            }
            res
        }
        WM_NCPAINT => {
            clear_menu_nc_frame(hwnd);
            0
        }
        WM_UAHNCPAINTMENUPOPUP => {
            clear_menu_nc_frame(hwnd);
            1
        }
        WM_PRINT => {
            let res = call_default(hwnd, u_msg, wparam, lparam);
            clear_menu_nc_frame_hdc(hwnd, wparam as HDC);
            res
        }
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            if !hdc.is_null() {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                fill_menu_rect_bgra(hdc, &rc, 0x0000_0000);
            }
            1
        }
        WM_UAHDRAWMENU => {
            let res = call_default(hwnd, u_msg, wparam, lparam);
            let um = lparam as *const UahMenu;
            if !um.is_null() && !(*um).hdc.is_null() {
                let mut rc: RECT = std::mem::zeroed();
                GetClientRect(hwnd, &mut rc);
                fill_menu_rect_bgra((*um).hdc, &rc, 0x0000_0000);
            }
            res
        }
        WM_NCDESTROY => {
            ACTIVE_MENU_HWNDS.retain(|&h| h != hwnd);
            if let Some(rem_subclass) = FN_REMOVE_WINDOW_SUBCLASS {
                rem_subclass(hwnd, menu_subclass_proc, u_id_subclass);
            }
            DefWindowProcW(hwnd, u_msg, wparam, lparam)
        }
        _ => call_default(hwnd, u_msg, wparam, lparam),
    }
}

pub unsafe fn apply_menu_mica_alt(hwnd: HWND) {
    let is_dark = is_system_dark_mode();
    if let Some(allow_window) = FN_ALLOW_DARK_MODE_WINDOW {
        allow_window(hwnd, if is_dark { 1 } else { 0 });
    }
    set_dwm_dark_mode(hwnd, is_dark);

    if let Some(blur_behind) = FN_DWM_ENABLE_BLUR_BEHIND_WINDOW {
        let rgn = CreateRectRgn(0, 0, -1, -1);
        let bb = DWM_BLURBEHIND {
            dwFlags: DWM_BB_ENABLE | DWM_BB_BLURREGION | DWM_BB_TRANSITIONONMAXIMIZED,
            fEnable: 1,
            hRgnBlur: rgn,
            fTransitionOnMaximized: 0,
        };
        let _ = blur_behind(hwnd, &bb);
        if !rgn.is_null() {
            DeleteObject(rgn);
        }
    }

    if let Some(extend_frame) = FN_DWM_EXTEND_FRAME_INTO_CLIENT_AREA {
        let margins = MARGINS {
            cxLeftWidth: -1,
            cxRightWidth: -1,
            cyTopHeight: -1,
            cyBottomHeight: -1,
        };
        let _ = extend_frame(hwnd, &margins);
    }

    if let Some(dwm_func) = FN_DWM_SET_WINDOW_ATTRIBUTE {
        let corner_pref: u32 = DWMWCP_ROUND;
        let _ = dwm_func(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const std::ffi::c_void,
            size_of::<u32>() as u32,
        );

        let border_none: u32 = DWMWA_COLOR_NONE;
        let _ = dwm_func(
            hwnd,
            DWMWA_BORDER_COLOR,
            &border_none as *const _ as *const std::ffi::c_void,
            size_of::<u32>() as u32,
        );

        let backdrop_type: u32 = DWMSBT_TRANSIENTWINDOW;
        let _ = dwm_func(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop_type as *const _ as *const std::ffi::c_void,
            size_of::<u32>() as u32,
        );
    }

    if let Some(set_wca) = FN_SET_WINDOW_COMPOSITION_ATTRIBUTE {
        let accent = ACCENT_POLICY {
            AccentState: 0,
            AccentFlags: 0,
            GradientColor: 0,
            AnimationId: 0,
        };
        let data = WINDOWCOMPOSITIONATTRIBUTEDATA {
            Attribute: WCA_ACCENT_POLICY,
            Data: &accent as *const _ as *const std::ffi::c_void,
            SizeOfData: size_of::<ACCENT_POLICY>(),
        };
        let _ = set_wca(hwnd, &data);
    }

    if let Some(transition_owned) = FN_DWM_TRANSITION_OWNED_WINDOW {
        let _ = transition_owned(hwnd, 1);
    }

    trigger_window_nc_rendering(hwnd);
}

unsafe extern "system" fn menu_cbt_hook_proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code < 0 {
        return CallNextHookEx(MENU_CBT_HOOK, code, wparam, lparam);
    }
    if code == HCBT_CREATEWND as i32 {
        let hwnd = wparam as HWND;
        let mut class_buf = [0u16; 16];
        let len = GetClassNameW(hwnd, class_buf.as_mut_ptr(), class_buf.len() as i32);
        if len == 6
            && class_buf[0] == b'#' as u16
            && class_buf[1] == b'3' as u16
            && class_buf[2] == b'2' as u16
            && class_buf[3] == b'7' as u16
            && class_buf[4] == b'6' as u16
            && class_buf[5] == b'8' as u16
        {
            if let Some(set_subclass) = FN_SET_WINDOW_SUBCLASS {
                set_subclass(hwnd, menu_subclass_proc, SUBCLASS_ID_MENU, 0);
            }
        }
    }
    CallNextHookEx(MENU_CBT_HOOK, code, wparam, lparam)
}

unsafe fn install_menu_cbt_hook() {
    if CBT_HOOK_REFCOUNT == 0 {
        MENU_CBT_HOOK = SetWindowsHookExW(
            WH_CBT,
            Some(menu_cbt_hook_proc),
            null_mut(),
            GetCurrentThreadId(),
        );
    }
    CBT_HOOK_REFCOUNT += 1;
}

unsafe fn uninstall_menu_cbt_hook() {
    if CBT_HOOK_REFCOUNT > 0 {
        CBT_HOOK_REFCOUNT -= 1;
        if CBT_HOOK_REFCOUNT == 0 && !MENU_CBT_HOOK.is_null() {
            UnhookWindowsHookEx(MENU_CBT_HOOK);
            MENU_CBT_HOOK = null_mut();
        }
    }
}

pub struct CbtMenuHookGuard;

impl CbtMenuHookGuard {
    pub unsafe fn enter() -> Self {
        install_menu_cbt_hook();
        CbtMenuHookGuard
    }
}

impl Drop for CbtMenuHookGuard {
    fn drop(&mut self) {
        unsafe {
            uninstall_menu_cbt_hook();
        }
    }
}

pub unsafe fn is_system_dark_mode() -> bool {
    let mut hkey: HKEY = null_mut();
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
        let mut val: u32 = 1;
        let mut size = 4u32;
        let val_name = to_wide("AppsUseLightTheme");
        let res = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            null_mut(),
            &mut val as *mut u32 as *mut u8,
            &mut size,
        );
        RegCloseKey(hkey);
        if res == 0 {
            return val == 0;
        }
    }
    false
}

/// Reads Windows UI accent tone from `AccentPalette` (`Light2` dark / `Dark1` light).
pub unsafe fn get_menu_accent_rgb(is_dark: bool) -> (u8, u8, u8) {
    let mut hkey: HKEY = null_mut();
    let subkey = to_wide("Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\Accent");
    if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) == 0 {
        let mut buf = [0u8; 32];
        let mut size = buf.len() as u32;
        let val_name = to_wide("AccentPalette");
        let res = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            null_mut(),
            buf.as_mut_ptr(),
            &mut size,
        );
        RegCloseKey(hkey);
        if res == 0 && size >= 20 {
            let off = if is_dark { 4 } else { 16 };
            return (buf[off], buf[off + 1], buf[off + 2]);
        }
    }
    if is_dark {
        (96, 205, 255)
    } else {
        (0, 95, 184)
    }
}

pub unsafe fn get_system_ui_fonts() -> (HFONT, HFONT) {
    let mut ncm: NONCLIENTMETRICSW = std::mem::zeroed();
    ncm.cbSize = size_of::<NONCLIENTMETRICSW>() as u32;

    let res = SystemParametersInfoW(
        SPI_GETNONCLIENTMETRICS,
        ncm.cbSize,
        &mut ncm as *mut _ as *mut std::ffi::c_void,
        0,
    );

    if res != 0 {
        let regular_font = CreateFontIndirectW(&ncm.lfMessageFont);
        let mut bold_lf = ncm.lfMessageFont;
        bold_lf.lfWeight = 700; // FW_BOLD
        let bold_font = CreateFontIndirectW(&bold_lf);
        (regular_font, bold_font)
    } else {
        let mut lf: LOGFONTW = std::mem::zeroed();
        lf.lfHeight = -12;
        lf.lfWeight = 400;
        let face = to_wide("Segoe UI");
        let len = face.len().min(lf.lfFaceName.len() - 1);
        lf.lfFaceName[..len].copy_from_slice(&face[..len]);
        let regular_font = CreateFontIndirectW(&lf);
        lf.lfWeight = 700;
        let bold_font = CreateFontIndirectW(&lf);
        (regular_font, bold_font)
    }
}

pub unsafe fn copy_to_clipboard(hwnd: HWND, text: &str) -> bool {
    if OpenClipboard(hwnd) == 0 {
        return false;
    }
    EmptyClipboard();
    let wide = to_wide(text);
    let byte_len = wide.len() * 2;
    let h_mem = GlobalAlloc(GMEM_MOVEABLE, byte_len);
    if !h_mem.is_null() {
        let ptr = GlobalLock(h_mem) as *mut u16;
        if !ptr.is_null() {
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            GlobalUnlock(h_mem);
            SetClipboardData(CF_UNICODETEXT, h_mem as _);
        }
    }
    CloseClipboard();
    true
}

pub const WM_TRAY_CALLBACK: u32 = WM_USER + 1;
pub const WM_STATE_UPDATED: u32 = WM_APP + 1;
pub const WM_RESTORE_TRAY: u32 = WM_USER + 2;

static mut WM_TASKBAR_CREATED: u32 = 0;

// Menu Command IDs
const ID_HEADER_STATUS: usize = 1000;
const ID_HEADER_DEV: usize = 1001;
const ID_BAT_LEFT: usize = 1002;
const ID_BAT_RIGHT: usize = 1003;
const ID_BAT_CASE: usize = 1004;
const ID_BAT_SINGLE: usize = 1005;
const ID_FW_VER: usize = 1006;
const ID_CODEC: usize = 1007;

const ID_ANC_NC: usize = 1010;
const ID_ANC_ASM: usize = 1011;
const ID_ANC_OFF: usize = 1012;
const ID_ASM_VOICE_FOCUS: usize = 1013;
const ID_ASM_LEVEL_20: usize = 1014;
const ID_CONN_SOUND_QUALITY: usize = 1015;
const ID_CONN_STABLE: usize = 1016;
const ID_ASM_LEVEL_15: usize = 1017;
const ID_ASM_LEVEL_10: usize = 1018;
const ID_ASM_LEVEL_5: usize = 1019;

const ID_EQ_OFF: usize = 1020;
const ID_EQ_BASS_BOOST: usize = 1021;
const ID_EQ_TREBLE_BOOST: usize = 1022;
const ID_EQ_VOCAL: usize = 1023;
const ID_EQ_SPEECH: usize = 1024;
const ID_EQ_RELAXED: usize = 1025;
const ID_EQ_BRIGHT: usize = 1026;
const ID_EQ_MANUAL: usize = 1027;
const ID_ASM_LEVEL_1: usize = 1028;

const ID_DSEE_TOGGLE: usize = 1030;
const ID_WEARING_SENSOR_TOGGLE: usize = 1031;
const ID_SPEAK_TO_CHAT_TOGGLE: usize = 1032;
const ID_MULTIPOINT_TOGGLE: usize = 1033;
const ID_VOICE_GUIDANCE_TOGGLE: usize = 1034;
const ID_TOUCH_SENSOR_TOGGLE: usize = 1035;
const ID_MULTIPOINT_SWITCH_THIS_PC: usize = 1036;
const ID_MULTIPOINT_SWITCH_OTHER: usize = 1037;

const ID_APO_0: usize = 1040;
const ID_APO_1: usize = 1041;
const ID_APO_2: usize = 1042;
const ID_APO_3: usize = 1043;
const ID_APO_4: usize = 1044;
const ID_APO_5: usize = 1045;

const ID_CLEAR_BASS_BASE: usize = 1050; // 1050..=1070 for values -10..=+10

const ID_REFRESH: usize = 1090;
const ID_STARTUP_TOGGLE: usize = 1091;
const ID_EXIT: usize = 1099;
const ID_MULTIPOINT_DEV_BASE: usize = 1100; // 1100..=1131 for clickable multipoint device slots
const ID_POPUP_PIN_FOCUS: usize = 1140;
const ID_POPUP_DISCONNECT: usize = 1141;
const ID_HEADSET_BASE: usize = 1150; // 1150..=1170 for switching paired Sony headsets

const ID_ABOUT: usize = 2001;
const ID_SOURCE_CODE: usize = 2002;
const ID_DEBUG_TOGGLE: usize = 2003;
const ID_OPEN_LOGS: usize = 2004;
const ID_RESTART: usize = 2005;
const ID_UNINSTALL: usize = 2006;

use std::sync::atomic::{AtomicBool, Ordering};
static DEBUG_LOGGING: AtomicBool = AtomicBool::new(false);

pub fn is_debug_logging() -> bool {
    DEBUG_LOGGING.load(Ordering::Relaxed) || std::env::var_os("CONNECT_TRAY_DEBUG").is_some()
}

pub fn toggle_debug_logging() -> bool {
    let prev = DEBUG_LOGGING.load(Ordering::Relaxed);
    DEBUG_LOGGING.store(!prev, Ordering::Relaxed);
    !prev
}

const RUN_KEY_PATH: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const APP_REG_NAME: &str = "SonyConnectTray";

static mut GLOBAL_MANAGER: Option<Arc<DeviceManager>> = None;
static mut GLOBAL_HWND: HWND = null_mut();
static mut PREV_ICON: HICON = null_mut();
static mut LAST_CONNECTED: bool = false;
static mut ACTIVE_MENU: HMENU = null_mut();

pub fn get_app_data_dir() -> std::path::PathBuf {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("APPDATA"))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    let dir = base.join("SonyConnectTray");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub fn get_start_menu_shortcut_path() -> Option<std::path::PathBuf> {
    std::env::var_os("APPDATA").map(|appdata| {
        std::path::PathBuf::from(appdata)
            .join("Microsoft")
            .join("Windows")
            .join("Start Menu")
            .join("Programs")
            .join("Sony Connect Tray.lnk")
    })
}

pub fn is_run_on_startup() -> bool {
    let mut hkey: HKEY = null_mut();
    let subkey = to_wide(RUN_KEY_PATH);
    let val_name = to_wide(APP_REG_NAME);

    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_READ, &mut hkey) != 0 {
            return false;
        }

        let mut data_type = 0u32;
        let mut data_len = 0u32;
        let res = RegQueryValueExW(
            hkey,
            val_name.as_ptr(),
            null_mut(),
            &mut data_type,
            null_mut(),
            &mut data_len,
        );
        RegCloseKey(hkey);
        res == 0 && data_len > 0
    }
}

pub fn toggle_run_on_startup() -> bool {
    let current = is_run_on_startup();
    let mut hkey: HKEY = null_mut();
    let subkey = to_wide(RUN_KEY_PATH);
    let val_name = to_wide(APP_REG_NAME);

    unsafe {
        if RegOpenKeyExW(HKEY_CURRENT_USER, subkey.as_ptr(), 0, KEY_WRITE, &mut hkey) != 0 {
            return current;
        }

        if current {
            let _ = RegDeleteValueW(hkey, val_name.as_ptr());
            RegCloseKey(hkey);
            if let Some(lnk) = get_start_menu_shortcut_path() {
                let _ = std::fs::remove_file(lnk);
            }
            false
        } else {
            let app_dir = get_app_data_dir();
            let target_exe = app_dir.join("connectTray.exe");

            if let Ok(cur_exe) = std::env::current_exe() {
                if cur_exe != target_exe {
                    let _ = std::fs::copy(&cur_exe, &target_exe);
                }
            }

            let quoted_target = format!("\"{}\"", target_exe.display());
            let wide_path = to_wide(&quoted_target);
            let byte_len = (wide_path.len() * 2) as u32;
            let _ = RegSetValueExW(
                hkey,
                val_name.as_ptr(),
                0,
                REG_SZ,
                wide_path.as_ptr() as *const u8,
                byte_len,
            );
            RegCloseKey(hkey);

            if let Some(lnk_path) = get_start_menu_shortcut_path() {
                if !lnk_path.exists() {
                    use std::os::windows::process::CommandExt;
                    let ps = format!(
                        "$ws = New-Object -ComObject WScript.Shell; $s = $ws.CreateShortcut('{}'); $s.TargetPath = '{}'; $s.IconLocation = '{},0'; $s.Save()",
                        lnk_path.display(),
                        target_exe.display(),
                        target_exe.display()
                    );
                    let _ = std::process::Command::new("powershell")
                        .args(["-NoProfile", "-NonInteractive", "-Command", &ps])
                        .creation_flags(0x08000000)
                        .output();
                }
            }

            true
        }
    }
}

pub fn create_fallback_headphone_icon() -> HICON {
    #[rustfmt::skip]
    let and_mask: [u8; 32] = [
        0b11111111, 0b11111111,
        0b11110000, 0b00001111,
        0b11100000, 0b00000111,
        0b11001111, 0b11110011,
        0b11001111, 0b11110011,
        0b11001111, 0b11110011,
        0b10001111, 0b11110001,
        0b10001111, 0b11110001,
        0b10001111, 0b11110001,
        0b10001111, 0b11110001,
        0b10001111, 0b11110001,
        0b11001111, 0b11110011,
        0b11111111, 0b11111111,
        0b11111111, 0b11111111,
        0b11111111, 0b11111111,
        0b11111111, 0b11111111,
    ];

    #[rustfmt::skip]
    let xor_mask: [u8; 32] = [
        0b00000000, 0b00000000,
        0b00001111, 0b11110000,
        0b00011111, 0b11111000,
        0b00110000, 0b00001100,
        0b00110000, 0b00001100,
        0b00110000, 0b00001100,
        0b01110000, 0b00001110,
        0b01110000, 0b00001110,
        0b01110000, 0b00001110,
        0b01110000, 0b00001110,
        0b01110000, 0b00001110,
        0b00110000, 0b00001100,
        0b00000000, 0b00000000,
        0b00000000, 0b00000000,
        0b00000000, 0b00000000,
        0b00000000, 0b00000000,
    ];

    unsafe {
        let h_inst = GetModuleHandleW(null_mut());
        CreateIcon(
            h_inst,
            16,
            16,
            1,
            1,
            and_mask.as_ptr(),
            xor_mask.as_ptr(),
        )
    }
}

pub fn to_wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn open_url(url: &str) {
    unsafe {
        ShellExecuteW(
            null_mut(),
            to_wide("open").as_ptr(),
            to_wide(url).as_ptr(),
            null_mut(),
            null_mut(),
            SW_SHOWNORMAL,
        );
    }
}

pub fn log_trace(msg: &str) {
    if !cfg!(debug_assertions) && !is_debug_logging() {
        return;
    }
    use std::io::Write;
    let log_path = get_app_data_dir().join("trace.log");
    if let Ok(mut f) = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
    {
        let _ = writeln!(
            f,
            "[{}] {msg}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
    }
}

pub unsafe extern "system" fn window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    log_trace(&format!(
        "window_proc msg: 0x{:04x}, wparam: 0x{:x}, lparam: 0x{:x}",
        msg, wparam, lparam
    ));
    match msg {
        msg if msg == WM_TASKBAR_CREATED && WM_TASKBAR_CREATED != 0 => {
            log_trace("WM_TASKBAR_CREATED received from Explorer, restoring tray icon");
            force_readd_tray_icon(hwnd);
            0
        }
        WM_RESTORE_TRAY => {
            log_trace("WM_RESTORE_TRAY received from duplicate instance");
            force_readd_tray_icon(hwnd);
            show_tray_menu(hwnd);
            0
        }
        WM_TRAY_CALLBACK => {
            let event = lparam as u32;
            if event == WM_RBUTTONUP || event == WM_LBUTTONUP {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_STATE_UPDATED => {
            if let Some(ref manager) = GLOBAL_MANAGER {
                let s = manager.state.lock().unwrap().clone();
                if s.connected != LAST_CONNECTED {
                    LAST_CONNECTED = s.connected;
                    EndMenu();
                } else if !ACTIVE_MENU.is_null() {
                    update_active_menu_in_place(ACTIVE_MENU, &s);
                }
            }
            update_tray_icon(hwnd);
            0
        }
        WM_SETTINGCHANGE => {
            log_trace("WM_SETTINGCHANGE received, flushing menu themes and updating tray icon");
            flush_menu_themes();
            update_tray_icon(hwnd);
            0
        }
        WM_MEASUREITEM => handle_owner_menu_measure_item(hwnd, lparam),
        WM_DRAWITEM => handle_owner_menu_draw_item(lparam),
        WM_COMMAND => {
            let cmd_id = wparam as usize;
            handle_menu_command(hwnd, cmd_id);
            0
        }
        WM_MENURBUTTONUP => {
            let item_pos = wparam as i32;
            let h_menu = lparam as HMENU;
            let item_id = GetMenuItemID(h_menu, item_pos) as usize;
            log_trace(&format!("WM_MENURBUTTONUP: item_pos={}, item_id={}", item_pos, item_id));
            if (ID_MULTIPOINT_DEV_BASE..ID_MULTIPOINT_DEV_BASE + 32).contains(&item_id) {
                let dev_idx = item_id - ID_MULTIPOINT_DEV_BASE;
                if let Some(ref manager) = GLOBAL_MANAGER {
                    let (target_dev, is_pinned) = {
                        let s = manager.state.lock().unwrap();
                        let d = s.capabilities
                            .multipoint_paired_devices
                            .as_ref()
                            .and_then(|devs| devs.get(dev_idx).cloned());
                        let pinned = d.as_ref().map(|dev| s.capabilities.pinned_mac.as_deref() == Some(&dev.mac)).unwrap_or(false);
                        (d, pinned)
                    };
                    if let Some(d) = target_dev {
                        if d.connected {
                            log_trace(&format!("WM_MENURBUTTONUP: spawning context menu for {}, is_pinned={}", d.name, is_pinned));
                            let h_context = CreatePopupMenu();
                            let pin_label = format!("pin focus to {}", d.name);
                            let pin_check = if is_pinned { MF_CHECKED } else { MF_UNCHECKED };
                            AppendMenuW(h_context, MF_STRING | pin_check, ID_POPUP_PIN_FOCUS, to_wide(&pin_label).as_ptr());
                            AppendMenuW(h_context, MF_SEPARATOR, 0, null_mut());
                            let disc_label = format!("disconnect {}", d.name);
                            AppendMenuW(h_context, MF_STRING, ID_POPUP_DISCONNECT, to_wide(&disc_label).as_ptr());

                            let mut ctx_store = Vec::new();
                            prepare_fluent_owner_draw_menu(h_context, &[], &mut ctx_store);

                            let mut pt = POINT { x: 0, y: 0 };
                            GetCursorPos(&mut pt);
                            SetForegroundWindow(hwnd);

                            let _hook_guard = CbtMenuHookGuard::enter();
                            let action = TrackPopupMenuEx(
                                h_context,
                                TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_RECURSE,
                                pt.x,
                                pt.y,
                                hwnd,
                                null_mut(),
                            ) as usize;
                            drop(_hook_guard);

                            DestroyMenu(h_context);
                            log_trace(&format!("WM_MENURBUTTONUP: action={}", action));

                            if action == ID_POPUP_PIN_FOCUS {
                                if is_pinned {
                                    manager.unpin_focus(d.mac);
                                } else {
                                    manager.pin_focus(d.mac);
                                }
                                EndMenu();
                            } else if action == ID_POPUP_DISCONNECT {
                                manager.disconnect_device(d.mac);
                                EndMenu();
                            }
                            return 0;
                        }
                    }
                }
            }
            0
        }
        WM_DESTROY | WM_CLOSE => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn build_tooltip(state: &crate::state::DeviceState) -> String {
    if state.connected {
        let bat_str = match &state.battery_topology {
            Some(BatteryTopology::Tws { left, right, case }) => {
                if let Some(c) = case {
                    format!("L:{}% R:{}% C:{}%", left.level, right.level, c.level)
                } else {
                    format!("L:{}% R:{}%", left.level, right.level)
                }
            }
            _ => {
                if let Some(b) = state.battery {
                    format!("{}%", b.level)
                } else {
                    "connected".to_string()
                }
            }
        };
        let anc_str = match state.anc_mode {
            Some(AncMode::NoiseCanceling) => " [NC]",
            Some(AncMode::AmbientSound { .. }) => " [ASM]",
            Some(AncMode::Off) => " [OFF]",
            None => "",
        };
        let conn_extra = if let Some(ref c_mac) = state.capabilities.connecting_mac {
            if let Some(ref devs) = state.capabilities.multipoint_paired_devices {
                if let Some(target) = devs.iter().find(|d| &d.mac == c_mac) {
                    format!(" (connecting to {}...)", target.name)
                } else {
                    " (connecting...)".to_string()
                }
            } else {
                " (connecting...)".to_string()
            }
        } else {
            String::new()
        };
        format!("{}: {}{}{}", state.device_name, bat_str, anc_str, conn_extra)
    } else if state.connecting {
        format!("{}: connecting...", state.device_name)
    } else {
        format!("{}: disconnected", state.device_name)
    }
}

pub unsafe fn force_readd_tray_icon(hwnd: HWND) {
    if let Some(ref manager) = GLOBAL_MANAGER {
        let state = manager.state.lock().unwrap().clone();
        let is_tws = state.capabilities.has_dual_battery;

        let new_icon = render_tray_icon(
            state.connected,
            &state.battery_topology,
            state.battery,
            is_tws,
        ).unwrap_or_else(create_fallback_headphone_icon);

        let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = new_icon;

        let tooltip = build_tooltip(&state);
        let wide = to_wide(&tooltip);
        let len = wide.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&wide[..len]);
        nid.szTip[len] = 0;

        if Shell_NotifyIconW(NIM_ADD, &mut nid) == 0 {
            Shell_NotifyIconW(NIM_MODIFY, &mut nid);
        }

        if !PREV_ICON.is_null() && PREV_ICON != new_icon {
            destroy_icon_safe(PREV_ICON);
        }
        PREV_ICON = new_icon;
    }
}

unsafe fn update_tray_icon(hwnd: HWND) {
    if let Some(ref manager) = GLOBAL_MANAGER {
        let state = manager.state.lock().unwrap().clone();
        let is_tws = state.capabilities.has_dual_battery;

        let new_icon = render_tray_icon(
            state.connected,
            &state.battery_topology,
            state.battery,
            is_tws,
        );

        let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;

        if let Some(h_icon) = new_icon {
            nid.uFlags |= NIF_ICON;
            nid.hIcon = h_icon;
        }

        let tooltip = build_tooltip(&state);
        let wide = to_wide(&tooltip);
        let len = wide.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&wide[..len]);
        nid.szTip[len] = 0;

        if Shell_NotifyIconW(NIM_MODIFY, &mut nid) == 0 {
            log_trace("update_tray_icon: NIM_MODIFY returned 0, recovering with NIM_ADD");
            Shell_NotifyIconW(NIM_ADD, &mut nid);
        }

        if let Some(h_icon) = new_icon {
            if !PREV_ICON.is_null() && PREV_ICON != h_icon {
                destroy_icon_safe(PREV_ICON);
            }
            PREV_ICON = h_icon;
        }
    }
}

unsafe fn attach_owner_icon(
    target_menu: HMENU,
    icon: OwnerMenuIcon,
    menu_icons: &mut Vec<(usize, u32, OwnerMenuIcon)>,
) {
    if target_menu.is_null() {
        return;
    }
    let count = GetMenuItemCount(target_menu);
    if count > 0 {
        menu_icons.push((target_menu as usize, (count - 1) as u32, icon));
    }
}

unsafe fn attach_icon(
    target_menu: HMENU,
    icon_idx: usize,
    menu_icons: &mut Vec<(usize, u32, OwnerMenuIcon)>,
) {
    attach_owner_icon(target_menu, OwnerMenuIcon::Static(icon_idx), menu_icons);
}

unsafe fn append_footer_menu_items(
    h_menu: HMENU,
    menu_icons: &mut Vec<(usize, u32, OwnerMenuIcon)>,
) {
    let autostart_enabled = is_run_on_startup();
    let autostart_check = if autostart_enabled { MF_CHECKED } else { MF_UNCHECKED };
    let autostart_icon = if autostart_enabled {
        MENU_ICON_AUTOSTART_FILLED
    } else {
        MENU_ICON_AUTOSTART
    };
    AppendMenuW(h_menu, MF_STRING | autostart_check, ID_STARTUP_TOGGLE, to_wide("run on start-up").as_ptr());
    attach_icon(h_menu, autostart_icon, menu_icons);

    let h_other = CreatePopupMenu();
    AppendMenuW(h_other, MF_STRING, ID_ABOUT, to_wide("about").as_ptr());
    attach_icon(h_other, MENU_ICON_ABOUT, menu_icons);

    AppendMenuW(h_other, MF_STRING, ID_SOURCE_CODE, to_wide("source code").as_ptr());
    attach_icon(h_other, MENU_ICON_SOURCE, menu_icons);

    AppendMenuW(h_other, MF_SEPARATOR, 0, null_mut());
    let debug_enabled = is_debug_logging();
    let debug_flag = if debug_enabled { MF_CHECKED } else { MF_UNCHECKED };
    let debug_icon = if debug_enabled {
        MENU_ICON_DEBUG_FILLED
    } else {
        MENU_ICON_DEBUG
    };
    AppendMenuW(h_other, MF_STRING | debug_flag, ID_DEBUG_TOGGLE, to_wide("debug logging").as_ptr());
    attach_icon(h_other, debug_icon, menu_icons);

    AppendMenuW(h_other, MF_STRING, ID_OPEN_LOGS, to_wide("open logs folder").as_ptr());
    attach_icon(h_other, MENU_ICON_LOGS, menu_icons);

    AppendMenuW(h_other, MF_SEPARATOR, 0, null_mut());
    AppendMenuW(h_other, MF_STRING, ID_RESTART, to_wide("restart").as_ptr());
    attach_icon(h_other, MENU_ICON_RESTART, menu_icons);

    AppendMenuW(h_other, MF_STRING, ID_UNINSTALL, to_wide("uninstall").as_ptr());
    attach_icon(h_other, MENU_ICON_UNINSTALL, menu_icons);

    AppendMenuW(h_menu, MF_POPUP, h_other as usize, to_wide("other").as_ptr());
    attach_icon(h_menu, MENU_ICON_OTHER, menu_icons);

    AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());
    AppendMenuW(h_menu, MF_STRING, ID_EXIT, to_wide("quit").as_ptr());
    attach_icon(h_menu, MENU_ICON_QUIT, menu_icons);
}

unsafe fn set_menu_item_text(h_menu: HMENU, item_id: usize, text: &str) {
    let wide_text = to_wide(text);
    let mut mii = std::mem::zeroed::<MENUITEMINFOW>();
    mii.cbSize = std::mem::size_of::<MENUITEMINFOW>() as u32;
    mii.fMask = MIIM_STRING;
    mii.dwTypeData = wide_text.as_ptr() as *mut u16;
    mii.cch = wide_text.len().saturating_sub(1) as u32;
    SetMenuItemInfoW(h_menu, item_id as u32, 0, &mii);
}

unsafe fn update_active_menu_in_place(h_menu: HMENU, state: &crate::state::DeviceState) {
    log_trace("update_active_menu_in_place: updating open menu items");

    if state.connected {
        // 1. Status & Header
        set_menu_item_text(h_menu, ID_HEADER_STATUS, "status: connected");

        // 2. Battery section
        match &state.battery_topology {
            Some(BatteryTopology::Tws { left, right, case }) => {
                let left_str = format!("left: {}%{}", left.level, if left.charging { " ⚡" } else { "" });
                set_menu_item_text(h_menu, ID_BAT_LEFT, &left_str);

                let right_str = format!("right: {}%{}", right.level, if right.charging { " ⚡" } else { "" });
                set_menu_item_text(h_menu, ID_BAT_RIGHT, &right_str);

                if let Some(c) = case {
                    let case_str = format!("case: {}%{}", c.level, if c.charging { " ⚡" } else { "" });
                    set_menu_item_text(h_menu, ID_BAT_CASE, &case_str);
                }
            }
            _ => {
                let bat_text = if let Some(bat) = state.battery {
                    format!("battery: {}%{}", bat.level, if bat.charging { " ⚡" } else { "" })
                } else {
                    "battery: --%".to_string()
                };
                set_menu_item_text(h_menu, ID_BAT_SINGLE, &bat_text);
            }
        }

        // 3. ANC mode radio checkmarks
        let cur_anc = state.anc_mode.unwrap_or(AncMode::NoiseCanceling);
        let (is_asm, cur_lvl, cur_voice) = match cur_anc {
            AncMode::AmbientSound { level, voice } => (true, level, voice),
            _ => (false, 20, false),
        };
        let checked_anc_id = match cur_anc {
            AncMode::NoiseCanceling => ID_ANC_NC,
            AncMode::AmbientSound { .. } => ID_ANC_ASM,
            AncMode::Off => ID_ANC_OFF,
        };
        CheckMenuRadioItem(
            h_menu,
            ID_ANC_NC as u32,
            ID_ANC_OFF as u32,
            checked_anc_id as u32,
            MF_BYCOMMAND,
        );

        // Voice focus checkmark
        let voice_check = if is_asm && cur_voice { MF_CHECKED } else { MF_UNCHECKED };
        CheckMenuItem(h_menu, ID_ASM_VOICE_FOCUS as u32, MF_BYCOMMAND | voice_check);
        let voice_icon = if cur_voice { MENU_ICON_VOICE_FOCUS_FILLED } else { MENU_ICON_VOICE_FOCUS };
        update_owner_item_icon(h_menu, ID_ASM_VOICE_FOCUS, OwnerMenuIcon::Static(voice_icon));

        // ASM level checkmarks
        if is_asm {
            let asm_levels = [
                (20, ID_ASM_LEVEL_20),
                (15, ID_ASM_LEVEL_15),
                (10, ID_ASM_LEVEL_10),
                (5, ID_ASM_LEVEL_5),
                (1, ID_ASM_LEVEL_1),
            ];
            for (lvl, id) in asm_levels {
                let chk = if cur_lvl == lvl { MF_CHECKED } else { MF_UNCHECKED };
                CheckMenuItem(h_menu, id as u32, MF_BYCOMMAND | chk);
            }
        }

        // 4. EQ Presets
        let cur_preset = state.eq_info.as_ref().map(|e| e.preset).unwrap_or(EqPreset::Off);
        let eq_id = match cur_preset {
            EqPreset::Off => Some(ID_EQ_OFF),
            EqPreset::BassBoost => Some(ID_EQ_BASS_BOOST),
            EqPreset::TrebleBoost => Some(ID_EQ_TREBLE_BOOST),
            EqPreset::Vocal => Some(ID_EQ_VOCAL),
            EqPreset::Speech => Some(ID_EQ_SPEECH),
            EqPreset::Relaxed => Some(ID_EQ_RELAXED),
            EqPreset::Bright => Some(ID_EQ_BRIGHT),
            EqPreset::Manual => Some(ID_EQ_MANUAL),
            _ => None,
        };
        if let Some(id) = eq_id {
            CheckMenuRadioItem(
                h_menu,
                ID_EQ_OFF as u32,
                ID_EQ_MANUAL as u32,
                id as u32,
                MF_BYCOMMAND,
            );
        }

        // 5. Clear Bass
        if let Some(ref eq) = state.eq_info {
            let cb_val = eq.clear_bass.clamp(-10, 10);
            let cb_id = ID_CLEAR_BASS_BASE + (cb_val + 10) as usize;
            CheckMenuRadioItem(
                h_menu,
                ID_CLEAR_BASS_BASE as u32,
                (ID_CLEAR_BASS_BASE + 20) as u32,
                cb_id as u32,
                MF_BYCOMMAND,
            );
        }

        // 6. Audio Connection Mode
        if let Some(cm) = state.capabilities.connection_mode {
            let cm_id = match cm {
                ConnectionMode::PriorityOnSoundQuality => ID_CONN_SOUND_QUALITY,
                ConnectionMode::PriorityOnStableConnection => ID_CONN_STABLE,
            };
            CheckMenuRadioItem(
                h_menu,
                ID_CONN_SOUND_QUALITY as u32,
                ID_CONN_STABLE as u32,
                cm_id as u32,
                MF_BYCOMMAND,
            );
        }

        // 7. Multipoint Enabled Toggle
        if state.capabilities.has_multipoint {
            let mp_check = if state.capabilities.multipoint_enabled {
                MF_CHECKED
            } else {
                MF_UNCHECKED
            };
            CheckMenuItem(
                h_menu,
                ID_MULTIPOINT_TOGGLE as u32,
                MF_BYCOMMAND | mp_check,
            );
        }
    } else {
        // Disconnected or connecting state
        let status_str = if state.connecting {
            "status: connecting..."
        } else {
            "status: disconnected"
        };
        set_menu_item_text(h_menu, ID_HEADER_STATUS, status_str);
    }
    invalidate_open_menus();
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let manager = match GLOBAL_MANAGER {
        Some(ref m) => m.clone(),
        None => return,
    };
    let state = manager.state.lock().unwrap().clone();

    LAST_CONNECTED = state.connected;

    apply_window_dark_mode(hwnd);
    flush_menu_themes();

    let h_menu = CreatePopupMenu();
    if h_menu.is_null() {
        return;
    }

    let mut menu_icons: Vec<(usize, u32, OwnerMenuIcon)> = Vec::new();

    let dev_icon_idx = if state.capabilities.has_dual_battery {
        MENU_ICON_DEV_WF
    } else {
        MENU_ICON_DEV_WH
    };

    if state.connected {
        // 1. Header: Status & Device
        let status_str = "status: connected";
        AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_HEADER_STATUS, to_wide(status_str).as_ptr());

        if state.capabilities.paired_headsets.len() > 1 {
            let h_dev_menu = CreatePopupMenu();
            for (idx, dev) in state.capabilities.paired_headsets.iter().enumerate() {
                let is_current = dev.name.eq_ignore_ascii_case(&state.device_name);
                let check = if is_current { MF_CHECKED } else { MF_UNCHECKED };
                let tag = if dev.connected { " (connected)" } else { " (paired)" };
                let label = format!("{}{}", dev.name, tag);
                let item_id = ID_HEADSET_BASE + idx;
                AppendMenuW(h_dev_menu, MF_STRING | check, item_id, to_wide(&label).as_ptr());
                attach_icon(h_dev_menu, dev_icon_idx, &mut menu_icons);
            }
            let dev_label = format!("device: {}", state.device_name);
            AppendMenuW(h_menu, MF_POPUP, h_dev_menu as usize, to_wide(&dev_label).as_ptr());
            attach_icon(h_menu, dev_icon_idx, &mut menu_icons);
        } else {
            let dev_str = format!("device: {}", state.device_name);
            AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_HEADER_DEV, to_wide(&dev_str).as_ptr());
            attach_icon(h_menu, dev_icon_idx, &mut menu_icons);
        }

        // Separator
        AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());

        // 2. Battery Section
        match &state.battery_topology {
            Some(BatteryTopology::Tws { left, right, case }) => {
                let left_str = format!("left: {}%{}", left.level, if left.charging { " ⚡" } else { "" });
                AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_BAT_LEFT, to_wide(&left_str).as_ptr());

                let right_str = format!("right: {}%{}", right.level, if right.charging { " ⚡" } else { "" });
                AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_BAT_RIGHT, to_wide(&right_str).as_ptr());

                if let Some(c) = case {
                    let case_str = format!("case: {}%{}", c.level, if c.charging { " ⚡" } else { "" });
                    AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_BAT_CASE, to_wide(&case_str).as_ptr());
                }
            }
            _ => {
                let bat_text = if let Some(bat) = state.battery {
                    format!("battery: {}%{}", bat.level, if bat.charging { " ⚡" } else { "" })
                } else {
                    "battery: --%".to_string()
                };
                AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_BAT_SINGLE, to_wide(&bat_text).as_ptr());
            }
        }

        // Separator
        AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());

        // 3. Firmware Version (if present)
        if let Some(ref fw) = state.capabilities.firmware {
            let fw_str = format!("firmware: {}", fw);
            AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_FW_VER, to_wide(&fw_str).as_ptr());
        }

        // 4. ANC Mode Submenu
        let h_anc_menu = CreatePopupMenu();
        let cur_anc = state.anc_mode.unwrap_or(AncMode::NoiseCanceling);
        let (is_asm, cur_lvl, cur_voice) = match cur_anc {
            AncMode::AmbientSound { level, voice } => (true, level, voice),
            _ => (false, 20, false),
        };
        let nc_check = if cur_anc == AncMode::NoiseCanceling { MF_CHECKED } else { MF_UNCHECKED };
        let asm_check = if is_asm { MF_CHECKED } else { MF_UNCHECKED };
        let off_check = if cur_anc == AncMode::Off { MF_CHECKED } else { MF_UNCHECKED };

        AppendMenuW(h_anc_menu, MF_STRING | nc_check, ID_ANC_NC, to_wide("noise canceling").as_ptr());
        AppendMenuW(h_anc_menu, MF_STRING | asm_check, ID_ANC_ASM, to_wide("ambient sound").as_ptr());
        AppendMenuW(h_anc_menu, MF_STRING | off_check, ID_ANC_OFF, to_wide("off").as_ptr());

        let anc_label = match cur_anc {
            AncMode::NoiseCanceling => "anc: noise canceling".to_string(),
            AncMode::AmbientSound { .. } => "anc: ambient sound".to_string(),
            AncMode::Off => "anc: off".to_string(),
        };
        AppendMenuW(h_menu, MF_POPUP, h_anc_menu as usize, to_wide(&anc_label).as_ptr());
        attach_icon(h_menu, MENU_ICON_ANC, &mut menu_icons);

        // Ambient Sound Controls (Progressive disclosure: only rendered when in Ambient Sound mode)
        if is_asm {
            let h_asm_lvl_menu = CreatePopupMenu();
            let asm_levels = [
                (20, "level 20 (max)", ID_ASM_LEVEL_20),
                (15, "level 15", ID_ASM_LEVEL_15),
                (10, "level 10", ID_ASM_LEVEL_10),
                (5, "level 5", ID_ASM_LEVEL_5),
                (1, "level 1 (min)", ID_ASM_LEVEL_1),
            ];
            for (lvl, name, id) in asm_levels {
                let chk = if cur_lvl == lvl { MF_CHECKED } else { MF_UNCHECKED };
                AppendMenuW(h_asm_lvl_menu, MF_STRING | chk, id, to_wide(name).as_ptr());
            }
            let asm_lvl_label = format!("ambient sound level: {}", cur_lvl);
            AppendMenuW(h_menu, MF_POPUP, h_asm_lvl_menu as usize, to_wide(&asm_lvl_label).as_ptr());

            let voice_check = if cur_voice { MF_CHECKED } else { MF_UNCHECKED };
            let voice_icon = if cur_voice { MENU_ICON_VOICE_FOCUS_FILLED } else { MENU_ICON_VOICE_FOCUS };
            AppendMenuW(h_menu, MF_STRING | voice_check, ID_ASM_VOICE_FOCUS, to_wide("focus on voice").as_ptr());
            attach_icon(h_menu, voice_icon, &mut menu_icons);
        }

        // 5. Equalizer Submenu
        let h_eq_menu = CreatePopupMenu();
        let cur_preset = state.eq_info.as_ref().map(|e| e.preset).unwrap_or(EqPreset::Off);

        let eq_items = [
            (EqPreset::Off, ID_EQ_OFF),
            (EqPreset::BassBoost, ID_EQ_BASS_BOOST),
            (EqPreset::TrebleBoost, ID_EQ_TREBLE_BOOST),
            (EqPreset::Vocal, ID_EQ_VOCAL),
            (EqPreset::Speech, ID_EQ_SPEECH),
            (EqPreset::Relaxed, ID_EQ_RELAXED),
            (EqPreset::Bright, ID_EQ_BRIGHT),
            (EqPreset::Manual, ID_EQ_MANUAL),
        ];

        for (preset, id) in eq_items {
            let check = if cur_preset == preset { MF_CHECKED } else { MF_UNCHECKED };
            AppendMenuW(
                h_eq_menu,
                MF_STRING | check,
                id,
                to_wide(preset.display_name()).as_ptr(),
            );
        }

        let eq_label = format!("equalizer: {}", cur_preset.display_name());
        AppendMenuW(h_menu, MF_POPUP, h_eq_menu as usize, to_wide(&eq_label).as_ptr());
        attach_icon(h_menu, MENU_ICON_EQ, &mut menu_icons);

        // Clear Bass Submenu
        let h_cb_menu = CreatePopupMenu();
        let cur_cb = state.eq_info.as_ref().map(|e| e.clear_bass).unwrap_or(0);

        for val in ((-10)..=10).rev() {
            let id = ID_CLEAR_BASS_BASE + (val + 10) as usize;
            let check = if cur_cb == val { MF_CHECKED } else { MF_UNCHECKED };
            let text = if val > 0 {
                format!("+{val}")
            } else {
                format!("{val}")
            };
            AppendMenuW(h_cb_menu, MF_STRING | check, id, to_wide(&text).as_ptr());
        }

        let cb_label = if cur_cb > 0 {
            format!("clear bass: +{}", cur_cb)
        } else {
            format!("clear bass: {}", cur_cb)
        };
        let cb_icon = if cur_cb > 0 { MENU_ICON_CLEAR_BASS_FILLED } else { MENU_ICON_CLEAR_BASS };
        AppendMenuW(h_menu, MF_POPUP, h_cb_menu as usize, to_wide(&cb_label).as_ptr());
        attach_icon(h_menu, cb_icon, &mut menu_icons);

        // 6. Audio Quality (Codec & Connection Mode)
        if let Some(ref codec) = state.capabilities.codec {
            let codec_str = format!("audio quality: {}", codec);
            AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_CODEC, to_wide(&codec_str).as_ptr());
            attach_icon(h_menu, MENU_ICON_CODEC_FILLED, &mut menu_icons);
        }

        if state.capabilities.has_connection_mode {
            let h_cm_menu = CreatePopupMenu();
            let cur_cm = state.capabilities.connection_mode.unwrap_or(ConnectionMode::PriorityOnSoundQuality);
            let sq_check = if cur_cm == ConnectionMode::PriorityOnSoundQuality { MF_CHECKED } else { MF_UNCHECKED };
            let sc_check = if cur_cm == ConnectionMode::PriorityOnStableConnection { MF_CHECKED } else { MF_UNCHECKED };
            AppendMenuW(h_cm_menu, MF_STRING | sq_check, ID_CONN_SOUND_QUALITY, to_wide("priority on sound quality").as_ptr());
            AppendMenuW(h_cm_menu, MF_STRING | sc_check, ID_CONN_STABLE, to_wide("priority on stable connection").as_ptr());
            let cm_label = format!("connection mode: {}", cur_cm.display_name());
            let cm_icon = if cur_cm == ConnectionMode::PriorityOnSoundQuality {
                MENU_ICON_CODEC_FILLED
            } else {
                MENU_ICON_CODEC
            };
            AppendMenuW(h_menu, MF_POPUP, h_cm_menu as usize, to_wide(&cm_label).as_ptr());
            attach_icon(h_menu, cm_icon, &mut menu_icons);
        }

        // 7. Capability Submenus & Toggles
        if state.capabilities.has_multipoint {
            let h_mp_menu = CreatePopupMenu();
            let mp_enabled = state.capabilities.multipoint_enabled;
            let mp_check = if mp_enabled { MF_CHECKED } else { MF_UNCHECKED };
            let mp_inner_icon = if mp_enabled { MENU_ICON_MULTIPOINT_FILLED } else { MENU_ICON_MULTIPOINT };

            AppendMenuW(
                h_mp_menu,
                MF_STRING | mp_check,
                ID_MULTIPOINT_TOGGLE,
                to_wide("connect to 2 devices simultaneously").as_ptr(),
            );
            attach_icon(h_mp_menu, mp_inner_icon, &mut menu_icons);

            if mp_enabled {
                AppendMenuW(h_mp_menu, MF_SEPARATOR, 0, null_mut());

                let mut has_conn = false;
                let mut has_disc = false;

                if let Some(ref devs) = state.capabilities.multipoint_paired_devices {
                    // Connected devices (interactive - click to switch audio)
                    let mut connected_devs: Vec<(usize, &crate::protocol::PairedDevice)> = devs
                        .iter()
                        .enumerate()
                        .filter(|(_, d)| d.connected)
                        .collect();
                    connected_devs.sort_by_key(|(_, d)| d.slot);

                    for &(orig_idx, d) in &connected_devs {
                        if !has_conn {
                            AppendMenuW(h_mp_menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0, to_wide("connected:").as_ptr());
                            has_conn = true;
                        }
                        let is_pc = crate::bluetooth::is_this_pc(&d.name);
                        let pc_tag = if is_pc { " (this pc)" } else { "" };
                        let is_pinned = state.capabilities.pinned_mac.as_deref() == Some(&d.mac);
                        let pin_tag = if is_pinned { " 📌" } else { "" };
                        let play_tag = if d.is_playing { " 🔊" } else { "" };
                        let check_flag = if is_pinned || d.is_playing { MF_CHECKED } else { MF_UNCHECKED };
                        let item_label = format!("  {}{}{}{}", d.name, pc_tag, pin_tag, play_tag);
                        let item_id = ID_MULTIPOINT_DEV_BASE + orig_idx;
                        AppendMenuW(h_mp_menu, MF_STRING | check_flag, item_id, to_wide(&item_label).as_ptr());
                    }

                    // Paired (stored / not currently connected) devices
                    for (orig_idx, d) in devs.iter().enumerate().filter(|(_, d)| !d.connected) {
                        if !has_disc {
                            if has_conn {
                                AppendMenuW(h_mp_menu, MF_SEPARATOR, 0, null_mut());
                            }
                            AppendMenuW(h_mp_menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0, to_wide("paired (tap to connect):").as_ptr());
                            has_disc = true;
                        }
                        let is_target_connecting = state.capabilities.connecting_mac.as_deref() == Some(&d.mac);
                        let item_label = if is_target_connecting {
                            format!("  {} (connecting...)", d.name)
                        } else {
                            format!("  {}", d.name)
                        };
                        let flags = if is_target_connecting {
                            MF_STRING | MF_GRAYED | MF_DISABLED
                        } else {
                            MF_STRING
                        };
                        let item_id = ID_MULTIPOINT_DEV_BASE + orig_idx;
                        AppendMenuW(h_mp_menu, flags, item_id, to_wide(&item_label).as_ptr());
                    }
                }

                if !has_conn {
                    // Fallback while device list query is in flight
                    AppendMenuW(h_mp_menu, MF_STRING | MF_GRAYED | MF_DISABLED, 0, to_wide("  loading device list...").as_ptr());
                }
            }

            let mp_label = if let Some(ref c_mac) = state.capabilities.connecting_mac {
                if let Some(ref devs) = state.capabilities.multipoint_paired_devices {
                    if let Some(target) = devs.iter().find(|d| &d.mac == c_mac) {
                        format!("connect to 2 devices: connecting to {}...", target.name.to_lowercase())
                    } else {
                        "connect to 2 devices: connecting...".to_string()
                    }
                } else {
                    "connect to 2 devices: connecting...".to_string()
                }
            } else if mp_enabled {
                "connect to 2 devices: on".to_string()
            } else {
                "connect to 2 devices: off".to_string()
            };
            AppendMenuW(
                h_menu,
                MF_POPUP,
                h_mp_menu as usize,
                to_wide(&mp_label).as_ptr(),
            );
            let mp_top_icon = if mp_enabled {
                MENU_ICON_MULTIPOINT_FILLED
            } else {
                MENU_ICON_MULTIPOINT
            };
            attach_icon(h_menu, mp_top_icon, &mut menu_icons);
        }

        if state.capabilities.has_dsee {
            let dsee_check = if state.capabilities.dsee_enabled { MF_CHECKED } else { MF_UNCHECKED };
            let dsee_icon = if state.capabilities.dsee_enabled {
                MENU_ICON_CODEC_FILLED
            } else {
                MENU_ICON_CODEC
            };
            AppendMenuW(h_menu, MF_STRING | dsee_check, ID_DSEE_TOGGLE, to_wide("dsee").as_ptr());
            attach_icon(h_menu, dsee_icon, &mut menu_icons);
        }

        if state.capabilities.has_voice_guidance {
            let vg_check = if state.capabilities.voice_guidance_enabled { MF_CHECKED } else { MF_UNCHECKED };
            let vg_icon = if state.capabilities.voice_guidance_enabled {
                MENU_ICON_SPEAK_TO_CHAT_FILLED
            } else {
                MENU_ICON_SPEAK_TO_CHAT
            };
            AppendMenuW(h_menu, MF_STRING | vg_check, ID_VOICE_GUIDANCE_TOGGLE, to_wide("voice guidance").as_ptr());
            attach_icon(h_menu, vg_icon, &mut menu_icons);
        }

        if state.capabilities.has_touch_sensor {
            let ts_check = if state.capabilities.touch_sensor_enabled { MF_CHECKED } else { MF_UNCHECKED };
            let ts_icon = if state.capabilities.touch_sensor_enabled {
                MENU_ICON_TOUCH_SENSOR_FILLED
            } else {
                MENU_ICON_TOUCH_SENSOR
            };
            AppendMenuW(h_menu, MF_STRING | ts_check, ID_TOUCH_SENSOR_TOGGLE, to_wide("touch sensor control").as_ptr());
            attach_icon(h_menu, ts_icon, &mut menu_icons);
        }

        if state.capabilities.has_in_ear_detection {
            let ws_check = if state.capabilities.in_ear_detection_enabled { MF_CHECKED } else { MF_UNCHECKED };
            let ws_icon = if state.capabilities.in_ear_detection_enabled {
                MENU_ICON_IN_EAR_FILLED
            } else {
                MENU_ICON_IN_EAR
            };
            AppendMenuW(h_menu, MF_STRING | ws_check, ID_WEARING_SENSOR_TOGGLE, to_wide("in-ear detection").as_ptr());
            attach_icon(h_menu, ws_icon, &mut menu_icons);
        }

        if state.capabilities.has_speak_to_chat {
            let stc_check = if state.capabilities.speak_to_chat_enabled { MF_CHECKED } else { MF_UNCHECKED };
            let stc_icon = if state.capabilities.speak_to_chat_enabled {
                MENU_ICON_SPEAK_TO_CHAT_FILLED
            } else {
                MENU_ICON_SPEAK_TO_CHAT
            };
            AppendMenuW(h_menu, MF_STRING | stc_check, ID_SPEAK_TO_CHAT_TOGGLE, to_wide("speak-to-chat").as_ptr());
            attach_icon(h_menu, stc_icon, &mut menu_icons);
        }

        if state.capabilities.has_auto_power_off {
            let h_apo_menu = CreatePopupMenu();
            let cur_apo = state.capabilities.auto_power_off_index.min(5);

            let apo_items = [
                ID_APO_0, ID_APO_1, ID_APO_2, ID_APO_3, ID_APO_4, ID_APO_5,
            ];

            for (idx, &id) in apo_items.iter().enumerate() {
                let check = if cur_apo == idx { MF_CHECKED } else { MF_UNCHECKED };
                let label = APO_NAMES.get(idx).unwrap_or(&"unknown");
                AppendMenuW(h_apo_menu, MF_STRING | check, id, to_wide(label).as_ptr());
            }

            let apo_cur_name = APO_NAMES.get(cur_apo).unwrap_or(&"unknown");
            let apo_label = format!("auto power off: {}", apo_cur_name);
            let apo_icon = if cur_apo > 0 {
                MENU_ICON_APO_FILLED
            } else {
                MENU_ICON_APO
            };
            AppendMenuW(h_menu, MF_POPUP, h_apo_menu as usize, to_wide(&apo_label).as_ptr());
            attach_icon(h_menu, apo_icon, &mut menu_icons);
        }

        // Separator
        AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());

        // 8. Refresh & Footer
        AppendMenuW(h_menu, MF_STRING, ID_REFRESH, to_wide("refresh now").as_ptr());
        attach_icon(h_menu, MENU_ICON_REFRESH, &mut menu_icons);
        append_footer_menu_items(h_menu, &mut menu_icons);
    } else {
        // Disconnected or connecting state
        let status_str = if state.connecting {
            "status: connecting..."
        } else {
            "status: disconnected"
        };
        AppendMenuW(h_menu, MF_STRING | MF_GRAYED | MF_DISABLED, ID_HEADER_STATUS, to_wide(status_str).as_ptr());
        if state.capabilities.paired_headsets.len() > 1 {
            let h_dev_menu = CreatePopupMenu();
            for (idx, dev) in state.capabilities.paired_headsets.iter().enumerate() {
                let is_current = dev.name.eq_ignore_ascii_case(&state.device_name);
                let check = if is_current { MF_CHECKED } else { MF_UNCHECKED };
                let tag = if dev.connected { " (connected)" } else { " (paired)" };
                let label = format!("{}{}", dev.name, tag);
                let item_id = ID_HEADSET_BASE + idx;
                AppendMenuW(h_dev_menu, MF_STRING | check, item_id, to_wide(&label).as_ptr());
                attach_icon(h_dev_menu, dev_icon_idx, &mut menu_icons);
            }
            let dev_label = format!("device: {}", state.device_name);
            AppendMenuW(h_menu, MF_POPUP, h_dev_menu as usize, to_wide(&dev_label).as_ptr());
            attach_icon(h_menu, dev_icon_idx, &mut menu_icons);
        }

        AppendMenuW(h_menu, MF_SEPARATOR, 0, null_mut());

        let refresh_flags = if state.connecting {
            MF_STRING | MF_GRAYED | MF_DISABLED
        } else {
            MF_STRING
        };
        AppendMenuW(h_menu, refresh_flags, ID_REFRESH, to_wide("refresh now").as_ptr());
        attach_icon(h_menu, MENU_ICON_REFRESH, &mut menu_icons);
        append_footer_menu_items(h_menu, &mut menu_icons);
    }

    let mut owner_store = Vec::new();
    prepare_fluent_owner_draw_menu(h_menu, &menu_icons, &mut owner_store);

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);

    ACTIVE_MENU = h_menu;

    let _hook_guard = CbtMenuHookGuard::enter();
    let choice = TrackPopupMenuEx(
        h_menu,
        TPM_RETURNCMD,
        pt.x,
        pt.y,
        hwnd,
        null_mut(),
    ) as usize;
    drop(_hook_guard);

    ACTIVE_MENU = null_mut();

    PostMessageW(hwnd, WM_NULL, 0, 0);
    DestroyMenu(h_menu);
    drop(owner_store);

    if choice != 0 {
        handle_menu_command(hwnd, choice);
    }
}

#[repr(C)]
struct DRAWITEMSTRUCT {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_action: u32,
    item_state: u32,
    _pad: u32,
    hwnd_item: HWND,
    hdc: HDC,
    rc_item: RECT,
    item_data: usize,
}

const ODS_SELECTED: u32 = 0x0001;
static APP_ICON_BGRA: &[u8] = include_bytes!("../assets/app_32.bin");

struct AboutWindowData {
    reg_font: HFONT,
    bold_font: HFONT,
    dark_brush: HBRUSH,
    app_bmp: HBITMAP,
    is_dark: bool,
    copy_text: String,
    h_copy_btn: HWND,
}

static mut ABOUT_HWND: HWND = null_mut();
static mut ABOUT_DATA: Option<AboutWindowData> = None;

pub unsafe extern "system" fn about_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            if let Some(ref data) = ABOUT_DATA {
                if data.is_dark {
                    FillRect(hdc, &rect, data.dark_brush);
                } else {
                    FillRect(hdc, &rect, GetSysColorBrush(COLOR_BTNFACE));
                }
            } else {
                FillRect(hdc, &rect, GetSysColorBrush(COLOR_BTNFACE));
            }
            1
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(ref data) = ABOUT_DATA {
                if !data.app_bmp.is_null() {
                    let mem_dc = CreateCompatibleDC(hdc);
                    let old_bmp = SelectObject(mem_dc, data.app_bmp as _);
                    let bf = BLENDFUNCTION {
                        BlendOp: AC_SRC_OVER as u8,
                        BlendFlags: 0,
                        SourceConstantAlpha: 255,
                        AlphaFormat: AC_SRC_ALPHA as u8,
                    };
                    AlphaBlend(hdc, 24, 20, 32, 32, mem_dc, 0, 0, 32, 32, bf);
                    SelectObject(mem_dc, old_bmp);
                    DeleteDC(mem_dc);
                }
                let pen = if data.is_dark {
                    CreatePen(PS_SOLID, 1, rgb(52, 52, 52))
                } else {
                    CreatePen(PS_SOLID, 1, rgb(218, 218, 218))
                };
                let old_pen = SelectObject(hdc, pen as _);
                MoveToEx(hdc, 24, 114, null_mut());
                LineTo(hdc, 456, 114);
                SelectObject(hdc, old_pen);
                DeleteObject(pen as _);
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_DRAWITEM => {
            let dis = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            if let Some(ref data) = ABOUT_DATA {
                let is_selected = (dis.item_state & ODS_SELECTED) != 0;

                // 1. Fill entire rectangle with window background so corners outside RoundRect are seamless
                if data.is_dark {
                    FillRect(dis.hdc, &dis.rc_item, data.dark_brush);
                } else {
                    FillRect(dis.hdc, &dis.rc_item, GetSysColorBrush(COLOR_BTNFACE));
                }

                let (bg, border, text_col) = if data.is_dark {
                    if is_selected {
                        (rgb(34, 34, 34), rgb(54, 54, 54), rgb(200, 200, 200))
                    } else {
                        (rgb(46, 46, 46), rgb(62, 62, 62), rgb(255, 255, 255))
                    }
                } else {
                    if is_selected {
                        (rgb(220, 220, 220), rgb(160, 160, 160), rgb(0, 0, 0))
                    } else {
                        (rgb(250, 250, 250), rgb(205, 205, 205), rgb(0, 0, 0))
                    }
                };

                let brush = CreateSolidBrush(bg);
                let pen = CreatePen(PS_SOLID, 1, border);
                let old_brush = SelectObject(dis.hdc, brush as _);
                let old_pen = SelectObject(dis.hdc, pen as _);

                RoundRect(
                    dis.hdc,
                    dis.rc_item.left,
                    dis.rc_item.top,
                    dis.rc_item.right,
                    dis.rc_item.bottom,
                    8,
                    8,
                );

                SelectObject(dis.hdc, old_brush);
                SelectObject(dis.hdc, old_pen);
                DeleteObject(brush as _);
                DeleteObject(pen as _);

                let mut buf = [0u16; 64];
                let len = GetWindowTextW(dis.hwnd_item, buf.as_mut_ptr(), 64);
                if len > 0 {
                    SetBkMode(dis.hdc, 1 /* TRANSPARENT */);
                    SetBkColor(dis.hdc, bg);
                    SetTextColor(dis.hdc, text_col);
                    let old_font = SelectObject(dis.hdc, data.reg_font as _);
                    let mut rc = dis.rc_item;
                    DrawTextW(
                        dis.hdc,
                        buf.as_ptr(),
                        len,
                        &mut rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    SelectObject(dis.hdc, old_font);
                }
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            if let Some(ref data) = ABOUT_DATA {
                if data.is_dark {
                    SetBkMode(hdc, 1 /* TRANSPARENT */);
                    SetBkColor(hdc, rgb(32, 32, 32));
                    SetTextColor(hdc, rgb(235, 235, 235));
                    return data.dark_brush as LRESULT;
                } else {
                    SetBkColor(hdc, GetSysColor(COLOR_BTNFACE));
                    SetTextColor(hdc, GetSysColor(COLOR_WINDOWTEXT));
                    return GetSysColorBrush(COLOR_BTNFACE) as LRESULT;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let cmd_id = (wparam & 0xFFFF) as usize;
            match cmd_id {
                3001 => {
                    if let Some(ref data) = ABOUT_DATA {
                        copy_to_clipboard(hwnd, &data.copy_text);
                        if !data.h_copy_btn.is_null() {
                            SetWindowTextW(data.h_copy_btn, to_wide("Copied!").as_ptr());
                        }
                    }
                    0
                }
                3002 => {
                    DestroyWindow(hwnd);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        WM_CLOSE => {
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            if let Some(data) = ABOUT_DATA.take() {
                if !data.reg_font.is_null() {
                    DeleteObject(data.reg_font as _);
                }
                if !data.bold_font.is_null() {
                    DeleteObject(data.bold_font as _);
                }
                if !data.dark_brush.is_null() {
                    DeleteObject(data.dark_brush as _);
                }
                if !data.app_bmp.is_null() {
                    DeleteObject(data.app_bmp as _);
                }
            }
            ABOUT_HWND = null_mut();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub unsafe fn show_about_dialog(owner: HWND, manager: &DeviceManager) {
    if !ABOUT_HWND.is_null() && IsWindow(ABOUT_HWND) != 0 {
        SetForegroundWindow(ABOUT_HWND);
        return;
    }

    let h_inst = GetModuleHandleW(null_mut());
    let class_name = to_wide("SonyConnectAboutWndClass");

    let is_dark = is_system_dark_mode();
    let dark_brush = CreateSolidBrush(rgb(32, 32, 32));
    let (reg_font, bold_font) = get_system_ui_fonts();

    let diag = manager.get_diagnostics();
    let hours = diag.uptime_secs / 3600;
    let mins = (diag.uptime_secs % 3600) / 60;
    let secs = diag.uptime_secs % 60;
    let uptime_str = if hours > 0 {
        format!("{}h {}m {}s", hours, mins, secs)
    } else if mins > 0 {
        format!("{}m {}s", mins, secs)
    } else {
        format!("{}s", secs)
    };

    let copy_text = format!(
        "{}\n\
         Lightweight Windows tray app for Sony headphones and earbuds. Battery, ANC, EQ, Clear Bass, and multipoint controls. Pure Rust, one tiny executable.\n\n\
         author: Dimu (@pdimu)\n\
         co-author: Google Gemini 3.8 Flash\n\
         source: https://github.com/pdimu/connectTray\n\n\
         diagnostics:\n\
         • uptime: {}\n\
         • active device: {} ({})\n\
         • protocol: {}\n\
         • session packets: {} sent, {} received\n",
        APP_TITLE_VERSION,
        uptime_str,
        diag.device_name,
        diag.device_mac,
        diag.protocol_version,
        diag.packets_sent,
        diag.packets_recv
    );

    let mut bmi: BITMAPINFO = std::mem::zeroed();
    bmi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    bmi.bmiHeader.biWidth = 32;
    bmi.bmiHeader.biHeight = -32; // top-down
    bmi.bmiHeader.biPlanes = 1;
    bmi.bmiHeader.biBitCount = 32;
    bmi.bmiHeader.biCompression = BI_RGB as u32;

    let mut bits_ptr: *mut std::ffi::c_void = null_mut();
    let hdc_screen = CreateCompatibleDC(null_mut());
    let app_bmp = CreateDIBSection(
        hdc_screen,
        &bmi,
        DIB_RGB_COLORS,
        &mut bits_ptr,
        null_mut(),
        0,
    );
    DeleteDC(hdc_screen);

    if !app_bmp.is_null() && !bits_ptr.is_null() {
        std::ptr::copy_nonoverlapping(APP_ICON_BGRA.as_ptr(), bits_ptr as *mut u8, 4096);
    }

    // Populate ABOUT_DATA before creating any windows so all paint messages get it
    ABOUT_DATA = Some(AboutWindowData {
        reg_font,
        bold_font,
        dark_brush,
        app_bmp,
        is_dark,
        copy_text,
        h_copy_btn: null_mut(),
    });

    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.lpfnWndProc = Some(about_window_proc);
    wc.hInstance = h_inst;
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hbrBackground = if is_dark { dark_brush } else { GetSysColorBrush(COLOR_BTNFACE) };
    wc.lpszClassName = class_name.as_ptr();
    RegisterClassW(&wc);

    let width = 480;
    let height = 420;
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let x = (screen_w - width) / 2;
    let y = (screen_h - height) / 2;

    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_DLGMODALFRAME,
        class_name.as_ptr(),
        to_wide(APP_TITLE_VERSION).as_ptr(),
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        x,
        y,
        width,
        height,
        owner,
        null_mut(),
        h_inst,
        null_mut(),
    );

    if hwnd.is_null() {
        return;
    }

    ABOUT_HWND = hwnd;

    // Completely remove title bar icon
    SendMessageW(hwnd, WM_SETICON, 0, 0);
    SendMessageW(hwnd, WM_SETICON, 1, 0);

    set_dwm_dark_mode(hwnd, is_dark);
    apply_window_dark_mode(hwnd);

    // Header title
    let h_title = CreateWindowExW(
        0,
        to_wide("STATIC").as_ptr(),
        to_wide(APP_TITLE_VERSION).as_ptr(),
        WS_CHILD | WS_VISIBLE | SS_LEFT,
        72,
        18,
        384,
        22,
        hwnd,
        null_mut(),
        h_inst,
        null_mut(),
    );
    SendMessageW(h_title, WM_SETFONT, bold_font as WPARAM, 1);

    // Header description
    let h_desc = CreateWindowExW(
        0,
        to_wide("STATIC").as_ptr(),
        to_wide("Lightweight Windows tray app for Sony headphones and earbuds. Battery, ANC, EQ, Clear Bass, and multipoint controls. Pure Rust, one tiny executable.").as_ptr(),
        WS_CHILD | WS_VISIBLE | SS_LEFT,
        72,
        44,
        384,
        62,
        hwnd,
        null_mut(),
        h_inst,
        null_mut(),
    );
    SendMessageW(h_desc, WM_SETFONT, reg_font as WPARAM, 1);

    let create_row = |lbl: &str, val: &str, y_pos: i32| {
        let h_lbl = CreateWindowExW(
            0,
            to_wide("STATIC").as_ptr(),
            to_wide(lbl).as_ptr(),
            WS_CHILD | WS_VISIBLE | SS_LEFT,
            24,
            y_pos,
            140,
            20,
            hwnd,
            null_mut(),
            h_inst,
            null_mut(),
        );
        SendMessageW(h_lbl, WM_SETFONT, reg_font as WPARAM, 1);

        let h_edit = CreateWindowExW(
            0,
            to_wide("EDIT").as_ptr(),
            to_wide(val).as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_READONLY | ES_AUTOHSCROLL | WS_TABSTOP,
            168,
            y_pos,
            288,
            20,
            hwnd,
            null_mut(),
            h_inst,
            null_mut(),
        );
        SendMessageW(h_edit, WM_SETFONT, reg_font as WPARAM, 1);
    };

    create_row("author:", "Dimu (@pdimu)", 124);
    create_row("co-author:", "Google Gemini 3.8 Flash", 148);
    create_row("source:", "https://github.com/pdimu/connectTray", 172);

    let h_diag_hdr = CreateWindowExW(
        0,
        to_wide("STATIC").as_ptr(),
        to_wide("diagnostics:").as_ptr(),
        WS_CHILD | WS_VISIBLE | SS_LEFT,
        24,
        202,
        432,
        20,
        hwnd,
        null_mut(),
        h_inst,
        null_mut(),
    );
    SendMessageW(h_diag_hdr, WM_SETFONT, bold_font as WPARAM, 1);

    create_row("• uptime:", &uptime_str, 226);
    create_row("• active device:", &format!("{} ({})", diag.device_name, diag.device_mac), 250);
    create_row("• protocol:", &format!("{}", diag.protocol_version), 274);
    create_row("• session packets:", &format!("{} sent, {} received", diag.packets_sent, diag.packets_recv), 298);

    let h_copy = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Copy All").as_ptr(),
        (BS_OWNERDRAW as u32) | WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        252,
        336,
        104,
        30,
        hwnd,
        3001 as _,
        h_inst,
        null_mut(),
    );
    SendMessageW(h_copy, WM_SETFONT, reg_font as WPARAM, 1);

    let h_close = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Close").as_ptr(),
        (BS_OWNERDRAW as u32) | WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        366,
        336,
        90,
        30,
        hwnd,
        3002 as _,
        h_inst,
        null_mut(),
    );
    SendMessageW(h_close, WM_SETFONT, reg_font as WPARAM, 1);

    if let Some(ref mut data) = ABOUT_DATA {
        data.h_copy_btn = h_copy;
    }

    ShowWindow(hwnd, SW_SHOWNORMAL);
    UpdateWindow(hwnd);
    SetForegroundWindow(hwnd);
}

struct ConfirmDialogData {
    reg_font: HFONT,
    dark_brush: HBRUSH,
    icon: HICON,
    is_dark: bool,
    result: Option<bool>,
}

static mut CONFIRM_DATA: Option<ConfirmDialogData> = None;
static mut CONFIRM_HWND: HWND = null_mut();

pub unsafe extern "system" fn confirm_window_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => {
            let hdc = wparam as HDC;
            let mut rect: RECT = std::mem::zeroed();
            GetClientRect(hwnd, &mut rect);
            if let Some(ref data) = CONFIRM_DATA {
                if data.is_dark {
                    FillRect(hdc, &rect, data.dark_brush);
                } else {
                    FillRect(hdc, &rect, GetSysColorBrush(COLOR_BTNFACE));
                }
            } else {
                FillRect(hdc, &rect, GetSysColorBrush(COLOR_BTNFACE));
            }
            1
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(hwnd, &mut ps);
            if let Some(ref data) = CONFIRM_DATA {
                if !data.icon.is_null() {
                    DrawIconEx(hdc, 24, 24, data.icon, 32, 32, 0, null_mut(), 3 /* DI_NORMAL */);
                }
            }
            EndPaint(hwnd, &ps);
            0
        }
        WM_DRAWITEM => {
            let dis = unsafe { &*(lparam as *const DRAWITEMSTRUCT) };
            if let Some(ref data) = CONFIRM_DATA {
                let is_selected = (dis.item_state & ODS_SELECTED) != 0;

                // 1. Fill entire rectangle with window background so corners outside RoundRect are seamless
                if data.is_dark {
                    FillRect(dis.hdc, &dis.rc_item, data.dark_brush);
                } else {
                    FillRect(dis.hdc, &dis.rc_item, GetSysColorBrush(COLOR_BTNFACE));
                }

                let (bg, border, text_col) = if data.is_dark {
                    if is_selected {
                        (rgb(34, 34, 34), rgb(54, 54, 54), rgb(200, 200, 200))
                    } else {
                        (rgb(46, 46, 46), rgb(62, 62, 62), rgb(255, 255, 255))
                    }
                } else {
                    if is_selected {
                        (rgb(220, 220, 220), rgb(160, 160, 160), rgb(0, 0, 0))
                    } else {
                        (rgb(250, 250, 250), rgb(205, 205, 205), rgb(0, 0, 0))
                    }
                };

                let brush = CreateSolidBrush(bg);
                let pen = CreatePen(PS_SOLID, 1, border);
                let old_brush = SelectObject(dis.hdc, brush as _);
                let old_pen = SelectObject(dis.hdc, pen as _);

                RoundRect(
                    dis.hdc,
                    dis.rc_item.left,
                    dis.rc_item.top,
                    dis.rc_item.right,
                    dis.rc_item.bottom,
                    8,
                    8,
                );

                SelectObject(dis.hdc, old_brush);
                SelectObject(dis.hdc, old_pen);
                DeleteObject(brush as _);
                DeleteObject(pen as _);

                let mut buf = [0u16; 64];
                let len = GetWindowTextW(dis.hwnd_item, buf.as_mut_ptr(), 64);
                if len > 0 {
                    SetBkMode(dis.hdc, 1 /* TRANSPARENT */);
                    SetBkColor(dis.hdc, bg);
                    SetTextColor(dis.hdc, text_col);
                    let old_font = SelectObject(dis.hdc, data.reg_font as _);
                    let mut rc = dis.rc_item;
                    DrawTextW(
                        dis.hdc,
                        buf.as_ptr(),
                        len,
                        &mut rc,
                        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
                    );
                    SelectObject(dis.hdc, old_font);
                }
            }
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            let hdc = wparam as HDC;
            if let Some(ref data) = CONFIRM_DATA {
                if data.is_dark {
                    SetBkMode(hdc, 1 /* TRANSPARENT */);
                    SetBkColor(hdc, rgb(32, 32, 32));
                    SetTextColor(hdc, rgb(235, 235, 235));
                    return data.dark_brush as LRESULT;
                } else {
                    SetBkColor(hdc, GetSysColor(COLOR_BTNFACE));
                    SetTextColor(hdc, GetSysColor(COLOR_WINDOWTEXT));
                    return GetSysColorBrush(COLOR_BTNFACE) as LRESULT;
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_COMMAND => {
            let cmd_id = (wparam & 0xFFFF) as usize;
            match cmd_id {
                6 => {
                    // IDYES
                    if let Some(ref mut data) = CONFIRM_DATA {
                        data.result = Some(true);
                    }
                    DestroyWindow(hwnd);
                    0
                }
                7 => {
                    // IDNO
                    if let Some(ref mut data) = CONFIRM_DATA {
                        data.result = Some(false);
                    }
                    DestroyWindow(hwnd);
                    0
                }
                _ => DefWindowProcW(hwnd, msg, wparam, lparam),
            }
        }
        WM_CLOSE => {
            if let Some(ref mut data) = CONFIRM_DATA {
                data.result = Some(false);
            }
            DestroyWindow(hwnd);
            0
        }
        WM_DESTROY => {
            CONFIRM_HWND = null_mut();
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

pub unsafe fn show_confirm_dialog(owner: HWND, title: &str, prompt: &str, is_warning: bool) -> bool {
    let is_dark = !crate::icon::is_system_light_theme();
    let h_inst = GetModuleHandleW(null_mut());

    let icon_id = if is_warning {
        32515 as *const u16 // IDI_WARNING / IDI_EXCLAMATION
    } else {
        32514 as *const u16 // IDI_QUESTION
    };
    let icon = load_modern_system_icon(icon_id, 32, 32);

    let (reg_font, _) = get_system_ui_fonts();
    let dark_brush = CreateSolidBrush(rgb(32, 32, 32));

    CONFIRM_DATA = Some(ConfirmDialogData {
        reg_font,
        dark_brush,
        icon,
        is_dark,
        result: None,
    });

    let class_name = to_wide("ConnectTrayConfirm");
    let mut wc: WNDCLASSW = std::mem::zeroed();
    wc.lpfnWndProc = Some(confirm_window_proc);
    wc.hInstance = h_inst;
    wc.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
    wc.hbrBackground = if is_dark { dark_brush } else { GetSysColorBrush(COLOR_BTNFACE) };
    wc.lpszClassName = class_name.as_ptr();
    RegisterClassW(&wc);

    let width = 450;
    let height = 195;
    let screen_w = GetSystemMetrics(SM_CXSCREEN);
    let screen_h = GetSystemMetrics(SM_CYSCREEN);
    let x = (screen_w - width) / 2;
    let y = (screen_h - height) / 2;

    let hwnd = CreateWindowExW(
        WS_EX_TOPMOST | WS_EX_DLGMODALFRAME,
        class_name.as_ptr(),
        to_wide(title).as_ptr(),
        WS_POPUP | WS_CAPTION | WS_SYSMENU,
        x,
        y,
        width,
        height,
        owner,
        null_mut(),
        h_inst,
        null_mut(),
    );

    if hwnd.is_null() {
        if let Some(data) = CONFIRM_DATA.take() {
            if !data.reg_font.is_null() {
                DeleteObject(data.reg_font as _);
            }
            if !data.dark_brush.is_null() {
                DeleteObject(data.dark_brush as _);
            }
            destroy_icon_safe(data.icon);
        }
        return false;
    }

    CONFIRM_HWND = hwnd;

    // Clear title bar icon
    SendMessageW(hwnd, WM_SETICON, 0, 0);
    SendMessageW(hwnd, WM_SETICON, 1, 0);

    if is_dark {
        apply_window_dark_mode(hwnd);
        set_dwm_dark_mode(hwnd, true);
    }

    // Static text control
    let h_static = CreateWindowExW(
        0,
        to_wide("STATIC").as_ptr(),
        to_wide(prompt).as_ptr(),
        WS_CHILD | WS_VISIBLE | SS_LEFT,
        74,
        22,
        346,
        88,
        hwnd,
        null_mut(),
        h_inst,
        null_mut(),
    );
    SendMessageW(h_static, WM_SETFONT, reg_font as WPARAM, 1);

    // [ Yes ] and [ No ] buttons
    let btn_w = 84;
    let btn_h = 30;
    let btn_y = 118;
    let no_x = 342;
    let yes_x = 248;

    let h_yes = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("Yes").as_ptr(),
        (BS_OWNERDRAW as u32) | WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        yes_x,
        btn_y,
        btn_w,
        btn_h,
        hwnd,
        6 as _, // IDYES
        h_inst,
        null_mut(),
    );
    SendMessageW(h_yes, WM_SETFONT, reg_font as WPARAM, 1);

    let h_no = CreateWindowExW(
        0,
        to_wide("BUTTON").as_ptr(),
        to_wide("No").as_ptr(),
        (BS_OWNERDRAW as u32) | WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        no_x,
        btn_y,
        btn_w,
        btn_h,
        hwnd,
        7 as _, // IDNO
        h_inst,
        null_mut(),
    );
    SendMessageW(h_no, WM_SETFONT, reg_font as WPARAM, 1);

    ShowWindow(hwnd, SW_SHOWNORMAL);
    UpdateWindow(hwnd);
    SetForegroundWindow(hwnd);

    let owner_valid = !owner.is_null() && IsWindow(owner) != 0;
    if owner_valid {
        EnableWindow(owner, 0);
    }

    let mut msg: MSG = std::mem::zeroed();
    while !CONFIRM_HWND.is_null() && GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if msg.message == WM_KEYDOWN {
            if msg.wParam as u32 == VK_ESCAPE {
                if let Some(ref mut d) = CONFIRM_DATA {
                    d.result = Some(false);
                }
                DestroyWindow(hwnd);
                break;
            } else if msg.wParam as u32 == 0x0D /* VK_RETURN */ {
                if let Some(ref mut d) = CONFIRM_DATA {
                    d.result = Some(true);
                }
                DestroyWindow(hwnd);
                break;
            }
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }

    if owner_valid {
        EnableWindow(owner, 1);
        SetForegroundWindow(owner);
    }

    let final_res = CONFIRM_DATA.as_ref().and_then(|d| d.result).unwrap_or(false);

    if let Some(data) = CONFIRM_DATA.take() {
        if !data.reg_font.is_null() {
            DeleteObject(data.reg_font as _);
        }
        if !data.dark_brush.is_null() {
            DeleteObject(data.dark_brush as _);
        }
        destroy_icon_safe(data.icon);
    }

    final_res
}

unsafe fn handle_menu_command(hwnd: HWND, cmd_id: usize) {
    let manager = match GLOBAL_MANAGER {
        Some(ref m) => m,
        None => return,
    };

    match cmd_id {
        ID_ANC_NC => manager.set_anc(AncMode::NoiseCanceling),
        ID_ANC_ASM => {
            let (lvl, voice) = {
                let s = manager.state.lock().unwrap();
                match s.anc_mode {
                    Some(AncMode::AmbientSound { level, voice }) => (level, voice),
                    _ => (20, false),
                }
            };
            manager.set_anc(AncMode::AmbientSound { level: lvl, voice });
        }
        ID_ANC_OFF => manager.set_anc(AncMode::Off),

        ID_ASM_VOICE_FOCUS => {
            let (lvl, voice) = {
                let s = manager.state.lock().unwrap();
                match s.anc_mode {
                    Some(AncMode::AmbientSound { level, voice }) => (level, !voice),
                    _ => (20, true),
                }
            };
            manager.set_anc(AncMode::AmbientSound { level: lvl, voice });
        }
        ID_ASM_LEVEL_20 => {
            let voice = {
                let s = manager.state.lock().unwrap();
                match s.anc_mode {
                    Some(AncMode::AmbientSound { voice, .. }) => voice,
                    _ => false,
                }
            };
            manager.set_anc(AncMode::AmbientSound { level: 20, voice });
        }
        ID_ASM_LEVEL_15 => {
            let voice = {
                let s = manager.state.lock().unwrap();
                match s.anc_mode {
                    Some(AncMode::AmbientSound { voice, .. }) => voice,
                    _ => false,
                }
            };
            manager.set_anc(AncMode::AmbientSound { level: 15, voice });
        }
        ID_ASM_LEVEL_10 => {
            let voice = {
                let s = manager.state.lock().unwrap();
                match s.anc_mode {
                    Some(AncMode::AmbientSound { voice, .. }) => voice,
                    _ => false,
                }
            };
            manager.set_anc(AncMode::AmbientSound { level: 10, voice });
        }
        ID_ASM_LEVEL_5 => {
            let voice = {
                let s = manager.state.lock().unwrap();
                match s.anc_mode {
                    Some(AncMode::AmbientSound { voice, .. }) => voice,
                    _ => false,
                }
            };
            manager.set_anc(AncMode::AmbientSound { level: 5, voice });
        }
        ID_ASM_LEVEL_1 => {
            let voice = {
                let s = manager.state.lock().unwrap();
                match s.anc_mode {
                    Some(AncMode::AmbientSound { voice, .. }) => voice,
                    _ => false,
                }
            };
            manager.set_anc(AncMode::AmbientSound { level: 1, voice });
        }

        ID_CONN_SOUND_QUALITY => manager.set_connection_mode(ConnectionMode::PriorityOnSoundQuality),
        ID_CONN_STABLE => manager.set_connection_mode(ConnectionMode::PriorityOnStableConnection),

        ID_MULTIPOINT_TOGGLE => {
            let enabled = {
                let s = manager.state.lock().unwrap();
                !s.capabilities.multipoint_enabled
            };
            manager.set_multipoint(enabled);
        }
        ID_MULTIPOINT_SWITCH_THIS_PC => {
            manager.switch_playback_to_pc();
        }
        ID_MULTIPOINT_SWITCH_OTHER => {
            let target_mac = {
                let s = manager.state.lock().unwrap();
                s.capabilities.multipoint_paired_devices.as_ref().and_then(|devs| {
                    devs.iter()
                        .find(|d| d.connected && !crate::bluetooth::is_this_pc(&d.name))
                        .map(|d| d.mac.clone())
                })
            };
            if let Some(mac) = target_mac {
                manager.switch_playback_to_mac(mac);
            }
        }
        ID_VOICE_GUIDANCE_TOGGLE => {
            let enabled = {
                let s = manager.state.lock().unwrap();
                !s.capabilities.voice_guidance_enabled
            };
            manager.set_voice_guidance(enabled);
        }
        ID_TOUCH_SENSOR_TOGGLE => {
            let enabled = {
                let s = manager.state.lock().unwrap();
                !s.capabilities.touch_sensor_enabled
            };
            manager.set_touch_sensor(enabled);
        }

        ID_EQ_OFF => manager.set_eq(EqPreset::Off),
        ID_EQ_BASS_BOOST => manager.set_eq(EqPreset::BassBoost),
        ID_EQ_TREBLE_BOOST => manager.set_eq(EqPreset::TrebleBoost),
        ID_EQ_VOCAL => manager.set_eq(EqPreset::Vocal),
        ID_EQ_SPEECH => manager.set_eq(EqPreset::Speech),
        ID_EQ_RELAXED => manager.set_eq(EqPreset::Relaxed),
        ID_EQ_BRIGHT => manager.set_eq(EqPreset::Bright),
        ID_EQ_MANUAL => manager.set_eq(EqPreset::Manual),

        ID_DSEE_TOGGLE => {
            let enabled = {
                let s = manager.state.lock().unwrap();
                !s.capabilities.dsee_enabled
            };
            manager.set_dsee(enabled);
        }
        ID_WEARING_SENSOR_TOGGLE => {
            let enabled = {
                let s = manager.state.lock().unwrap();
                !s.capabilities.in_ear_detection_enabled
            };
            manager.set_wearing_sensor(enabled);
        }
        ID_SPEAK_TO_CHAT_TOGGLE => {
            let enabled = {
                let s = manager.state.lock().unwrap();
                !s.capabilities.speak_to_chat_enabled
            };
            manager.set_speak_to_chat(enabled);
        }

        ID_APO_0 => manager.set_apo(0),
        ID_APO_1 => manager.set_apo(1),
        ID_APO_2 => manager.set_apo(2),
        ID_APO_3 => manager.set_apo(3),
        ID_APO_4 => manager.set_apo(4),
        ID_APO_5 => manager.set_apo(5),

        cmd if (ID_CLEAR_BASS_BASE..=ID_CLEAR_BASS_BASE + 20).contains(&cmd) => {
            let val = (cmd - ID_CLEAR_BASS_BASE) as i8 - 10;
            manager.set_clear_bass(val);
        }

        cmd if (ID_MULTIPOINT_DEV_BASE..ID_MULTIPOINT_DEV_BASE + 32).contains(&cmd) => {
            let dev_idx = cmd - ID_MULTIPOINT_DEV_BASE;
            let target_dev = {
                let s = manager.state.lock().unwrap();
                s.capabilities
                    .multipoint_paired_devices
                    .as_ref()
                    .and_then(|devs| devs.get(dev_idx).cloned())
            };
            if let Some(d) = target_dev {
                if d.connected {
                    manager.switch_playback_to_mac(d.mac);
                } else {
                    manager.connect_device(d.mac);
                }
            }
        }

        cmd if (ID_HEADSET_BASE..ID_HEADSET_BASE + 20).contains(&cmd) => {
            let idx = cmd - ID_HEADSET_BASE;
            let target_headset = {
                let s = manager.state.lock().unwrap();
                s.capabilities.paired_headsets.get(idx).cloned()
            };
            if let Some(h) = target_headset {
                manager.switch_headset(h.address, h.name);
            }
        }

        ID_REFRESH => {
            let s = manager.state.lock().unwrap();
            if !s.connecting {
                drop(s);
                manager.refresh();
            }
        }
        ID_STARTUP_TOGGLE => {
            toggle_run_on_startup();
        }
        ID_ABOUT => {
            show_about_dialog(hwnd, manager);
        }
        ID_SOURCE_CODE => {
            let prompt = "Open project repository on GitHub?\n\nhttps://github.com/pdimu/connectTray";
            if show_confirm_dialog(hwnd, "Sony Connect Tray", prompt, false) {
                open_url("https://github.com/pdimu/connectTray");
            }
        }
        ID_DEBUG_TOGGLE => {
            toggle_debug_logging();
        }
        ID_OPEN_LOGS => {
            let dir = get_app_data_dir();
            open_url(&dir.to_string_lossy());
        }
        ID_RESTART => {
            if let Ok(exe) = std::env::current_exe() {
                use std::os::windows::process::CommandExt;
                let _ = std::process::Command::new(exe)
                    .creation_flags(0x08000000)
                    .spawn();
            }
            manager.shutdown();
            let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
            if !PREV_ICON.is_null() {
                destroy_icon_safe(PREV_ICON);
                PREV_ICON = null_mut();
            }
            DestroyWindow(hwnd);
            PostQuitMessage(0);
        }
        ID_UNINSTALL => {
            let prompt = "This will disable autostart, remove the Start Menu shortcut, and delete local application data.\n\nAre you sure you want to uninstall connectTray?";
            if show_confirm_dialog(hwnd, "uninstall connectTray", prompt, true) {
                let mut hkey: HKEY = null_mut();
                if RegOpenKeyExW(HKEY_CURRENT_USER, to_wide(RUN_KEY_PATH).as_ptr(), 0, KEY_WRITE, &mut hkey) == 0 {
                    let _ = RegDeleteValueW(hkey, to_wide(APP_REG_NAME).as_ptr());
                    RegCloseKey(hkey);
                }
                if let Some(lnk) = get_start_menu_shortcut_path() {
                    let _ = std::fs::remove_file(lnk);
                }
                let app_dir = get_app_data_dir();
                let _ = std::fs::remove_dir_all(&app_dir);

                manager.shutdown();
                let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
                nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
                nid.hWnd = hwnd;
                nid.uID = 1;
                Shell_NotifyIconW(NIM_DELETE, &mut nid);
                if !PREV_ICON.is_null() {
                    destroy_icon_safe(PREV_ICON);
                    PREV_ICON = null_mut();
                }
                DestroyWindow(hwnd);
                PostQuitMessage(0);
            }
        }
        ID_EXIT => {
            manager.shutdown();
            let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
            nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
            nid.hWnd = hwnd;
            nid.uID = 1;
            Shell_NotifyIconW(NIM_DELETE, &mut nid);
            if !PREV_ICON.is_null() {
                destroy_icon_safe(PREV_ICON);
                PREV_ICON = null_mut();
            }
            DestroyWindow(hwnd);
            PostQuitMessage(0);
        }
        _ => {}
    }
}

pub fn attach_interactive_desktop() {
    unsafe {
        let user32 = windows_sys::Win32::System::LibraryLoader::LoadLibraryA(b"user32.dll\0".as_ptr());
        if user32.is_null() {
            return;
        }

        let fn_set_dpi: Option<unsafe extern "system" fn(isize) -> windows_sys::Win32::Foundation::BOOL> =
            std::mem::transmute(windows_sys::Win32::System::LibraryLoader::GetProcAddress(user32, b"SetProcessDpiAwarenessContext\0".as_ptr()));
        if let Some(set_dpi) = fn_set_dpi {
            set_dpi(-4); // DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2
        }

        let fn_open_winsta: Option<unsafe extern "system" fn(*const u16, windows_sys::Win32::Foundation::BOOL, u32) -> windows_sys::Win32::Foundation::HANDLE> =
            std::mem::transmute(windows_sys::Win32::System::LibraryLoader::GetProcAddress(user32, b"OpenWindowStationW\0".as_ptr()));
        let fn_set_winsta: Option<unsafe extern "system" fn(windows_sys::Win32::Foundation::HANDLE) -> windows_sys::Win32::Foundation::BOOL> =
            std::mem::transmute(windows_sys::Win32::System::LibraryLoader::GetProcAddress(user32, b"SetProcessWindowStation\0".as_ptr()));
        let fn_open_desk: Option<unsafe extern "system" fn(*const u16, u32, windows_sys::Win32::Foundation::BOOL, u32) -> windows_sys::Win32::Foundation::HANDLE> =
            std::mem::transmute(windows_sys::Win32::System::LibraryLoader::GetProcAddress(user32, b"OpenDesktopW\0".as_ptr()));
        let fn_set_desk: Option<unsafe extern "system" fn(windows_sys::Win32::Foundation::HANDLE) -> windows_sys::Win32::Foundation::BOOL> =
            std::mem::transmute(windows_sys::Win32::System::LibraryLoader::GetProcAddress(user32, b"SetThreadDesktop\0".as_ptr()));

        if let (Some(open_winsta), Some(set_winsta), Some(open_desk), Some(set_desk)) =
            (fn_open_winsta, fn_set_winsta, fn_open_desk, fn_set_desk)
        {
            let winsta_name = to_wide("WinSta0");
            let hwinsta = open_winsta(winsta_name.as_ptr(), 0, 0x000F037F);
            if !hwinsta.is_null() {
                set_winsta(hwinsta);
            }

            let desk_name = to_wide("default");
            let hdesk = open_desk(desk_name.as_ptr(), 0, 0, 0x000F01FF);
            if !hdesk.is_null() {
                set_desk(hdesk);
            }
        }
    }
}

pub fn run_tray_app(manager: Arc<DeviceManager>) -> Result<(), String> {
    attach_interactive_desktop();

    unsafe {
        init_dark_mode_support();
        GLOBAL_MANAGER = Some(manager);

        let h_inst = GetModuleHandleW(null_mut());
        let class_name = to_wide("SonyConnectTrayWndClass");

        let wc = WNDCLASSW {
            style: 0,
            lpfnWndProc: Some(window_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: h_inst,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null_mut(),
            lpszClassName: class_name.as_ptr(),
        };

        RegisterClassW(&wc);
        WM_TASKBAR_CREATED = RegisterWindowMessageW(to_wide("TaskbarCreated").as_ptr());

        let hwnd = CreateWindowExW(
            0,
            class_name.as_ptr(),
            to_wide("Sony Connect Tray").as_ptr(),
            WS_OVERLAPPEDWINDOW,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            h_inst,
            null_mut(),
        );

        if hwnd.is_null() {
            return Err("failed to create tray utility window".to_string());
        }

        apply_window_dark_mode(hwnd);
        flush_menu_themes();

        GLOBAL_HWND = hwnd;

        let icon = render_tray_icon(false, &None, None, false)
            .unwrap_or_else(create_fallback_headphone_icon);
        PREV_ICON = icon;

        let mut nid = std::mem::zeroed::<NOTIFYICONDATAW>();
        nid.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        nid.hWnd = hwnd;
        nid.uID = 1;
        nid.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        nid.uCallbackMessage = WM_TRAY_CALLBACK;
        nid.hIcon = icon;

        let initial_tip = to_wide("Sony Headset (connecting...)");
        let len = initial_tip.len().min(nid.szTip.len() - 1);
        nid.szTip[..len].copy_from_slice(&initial_tip[..len]);
        nid.szTip[len] = 0;

        let mut added = false;
        for _ in 0..5 {
            if Shell_NotifyIconW(NIM_ADD, &mut nid) != 0 {
                added = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }

        if !added {
            log_trace("Shell_NotifyIconW failed to add");
            return Err("failed to register system tray icon".to_string());
        }
        log_trace("Shell_NotifyIconW added successfully. Entering message loop.");

        // Standard Win32 Message Loop
        let mut msg = std::mem::zeroed::<MSG>();
        loop {
            let res = GetMessageW(&mut msg, null_mut(), 0, 0);
            if res <= 0 {
                log_trace(&format!("GetMessageW exited with res: {res}"));
                break;
            }

            if msg.message == WM_KEYDOWN && (msg.wParam as u32) == VK_ESCAPE {
                if !ABOUT_HWND.is_null() && (msg.hwnd == ABOUT_HWND || IsChild(ABOUT_HWND, msg.hwnd) != 0) {
                    DestroyWindow(ABOUT_HWND);
                    continue;
                }
            }

            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        // Clean removal
        log_trace("Cleaning up tray icon and exiting run_tray_app");
        Shell_NotifyIconW(NIM_DELETE, &mut nid);
        if !PREV_ICON.is_null() {
            destroy_icon_safe(PREV_ICON);
            PREV_ICON = null_mut();
        }
        Ok(())
    }
}

pub fn notify_tray_update() {
    unsafe {
        if !GLOBAL_HWND.is_null() {
            PostMessageW(GLOBAL_HWND, WM_STATE_UPDATED, 0, 0);
        }
    }
}

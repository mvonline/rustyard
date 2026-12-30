use super::{BUTTON_WIDTH, BUTTONS, EDGE, TITLE_BAR_HEIGHT};
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Shell::{DefSubclassProc, RemoveWindowSubclass, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowInfo, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT,
    HTTOPRIGHT, WINDOWINFO, WM_NCDESTROY, WM_NCHITTEST, WS_MAXIMIZE, WS_THICKFRAME,
};

pub fn install(hwnd: HWND) -> bool {
    // SAFETY: iced runs this on the owning thread with a live HWND. The callback holds no borrowed data.
    unsafe { SetWindowSubclass(hwnd, Some(frame), 1, 0).as_bool() }
}

unsafe extern "system" fn frame(
    hwnd: HWND,
    message: u32,
    wparam: WPARAM,
    lparam: LPARAM,
    id: usize,
    _: usize,
) -> LRESULT {
    // SAFETY: comctl32 supplied the handle, subclass id and message for this invocation.
    unsafe {
        if message == WM_NCHITTEST {
            let mut info = WINDOWINFO {
                cbSize: size_of::<WINDOWINFO>() as u32,
                ..Default::default()
            };
            if GetWindowInfo(hwnd, &mut info).is_ok()
                && let Some(part) = hit(&info, lparam, GetDpiForWindow(hwnd))
            {
                return LRESULT(part as isize);
            }
        } else if message == WM_NCDESTROY {
            let _ = RemoveWindowSubclass(hwnd, Some(frame), id);
        }
        DefSubclassProc(hwnd, message, wparam, lparam)
    }
}

fn hit(info: &WINDOWINFO, position: LPARAM, dpi: u32) -> Option<u32> {
    let x = i32::from(position.0 as i16);
    let y = i32::from((position.0 >> 16) as i16);
    let maximized = info.dwStyle.contains(WS_MAXIMIZE);
    let bounds = if maximized { info.rcClient } else { info.rcWindow };
    if dpi == 0 || !(bounds.left..bounds.right).contains(&x) || !(bounds.top..bounds.bottom).contains(&y) {
        return None;
    }
    let px = |logical: f32| (logical * dpi as f32 / 96.0).round() as i32;
    if !maximized && info.dwStyle.contains(WS_THICKFRAME) {
        let edge = px(EDGE);
        let left = x < bounds.left.saturating_add(edge);
        let right = x >= bounds.right.saturating_sub(edge);
        let top = y < bounds.top.saturating_add(edge);
        let bottom = y >= bounds.bottom.saturating_sub(edge);
        match (left, right, top, bottom) {
            (true, _, true, _) => return Some(HTTOPLEFT),
            (_, true, true, _) => return Some(HTTOPRIGHT),
            (true, _, _, true) => return Some(HTBOTTOMLEFT),
            (_, true, _, true) => return Some(HTBOTTOMRIGHT),
            (true, _, _, _) => return Some(HTLEFT),
            (_, true, _, _) => return Some(HTRIGHT),
            (_, _, true, _) => return Some(HTTOP),
            (_, _, _, true) => return Some(HTBOTTOM),
            _ => {}
        }
    }
    let client = info.rcClient;
    let buttons = px(BUTTON_WIDTH * BUTTONS.len() as f32);
    if y < client.top.saturating_add(px(TITLE_BAR_HEIGHT)) && x < client.right.saturating_sub(buttons) {
        Some(HTCAPTION)
    } else {
        Some(HTCLIENT)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::Foundation::RECT;

    const SCREEN: RECT = RECT {
        left: -1800,
        top: -900,
        right: -600,
        bottom: -120,
    };

    fn window() -> WINDOWINFO {
        WINDOWINFO {
            rcWindow: SCREEN,
            rcClient: SCREEN,
            dwStyle: WS_THICKFRAME,
            ..Default::default()
        }
    }

    fn point(x: i32, y: i32) -> LPARAM {
        let x = u32::from((SCREEN.left + x) as u16);
        let y = u32::from((SCREEN.top + y) as u16);
        LPARAM((x | (y << 16)) as isize)
    }

    #[test]
    fn all_eight_resize_targets_return_each_time_the_window_is_restored() {
        let mut info = window();
        for maximized in [false, true, false, true, false] {
            info.dwStyle = if maximized {
                WS_THICKFRAME | WS_MAXIMIZE
            } else {
                WS_THICKFRAME
            };
            for (x, y, resize, zoomed) in [
                (0, 0, HTTOPLEFT, HTCAPTION),
                (600, 0, HTTOP, HTCAPTION),
                (1199, 0, HTTOPRIGHT, HTCLIENT),
                (0, 390, HTLEFT, HTCLIENT),
                (1199, 390, HTRIGHT, HTCLIENT),
                (0, 779, HTBOTTOMLEFT, HTCLIENT),
                (600, 779, HTBOTTOM, HTCLIENT),
                (1199, 779, HTBOTTOMRIGHT, HTCLIENT),
            ] {
                let expected = if maximized { zoomed } else { resize };
                assert_eq!(
                    hit(&info, point(x, y), 96),
                    Some(expected),
                    "({x},{y}) maximized={maximized}"
                );
            }
        }
    }

    #[test]
    fn the_drag_strip_stops_at_the_buttons_and_page_at_each_scale() {
        let mut info = window();
        info.dwStyle |= WS_MAXIMIZE;
        info.rcWindow.left -= 8;
        info.rcWindow.top -= 8;
        info.rcWindow.right += 8;
        info.rcWindow.bottom += 8;
        for (dpi, title, first_button) in [(96, 36, 1062), (120, 45, 1027), (144, 54, 993), (192, 72, 924)] {
            let at = |x, y| hit(&info, point(x, y), dpi);
            assert_eq!(at(first_button - 1, 0), Some(HTCAPTION));
            assert_eq!(at(first_button, 0), Some(HTCLIENT));
            assert_eq!(at(1199, 0), Some(HTCLIENT));
            assert_eq!(at(600, title - 1), Some(HTCAPTION));
            assert_eq!(at(600, title), Some(HTCLIENT));
        }
    }

    #[test]
    fn the_top_shadow_is_part_of_the_resize_edge_but_not_the_title_height() {
        let mut info = window();
        info.rcClient.top += 1;
        for (dpi, edge, title) in [(96, 5, 36), (144, 8, 54), (192, 10, 72)] {
            let at = |y| hit(&info, point(600, y), dpi);
            assert_eq!(at(0), Some(HTTOP));
            assert_eq!(at(edge - 1), Some(HTTOP));
            assert_eq!(at(edge), Some(HTCAPTION));
            assert_eq!(at(title), Some(HTCAPTION));
            assert_eq!(at(title + 1), Some(HTCLIENT));
            assert_eq!(hit(&info, point(1170, 20), dpi), Some(HTCLIENT));
        }
    }

    #[test]
    fn points_outside_the_window_pass_to_the_original_window_procedure() {
        for (x, y) in [(-1, 100), (600, -1), (1200, 200), (800, 780)] {
            assert_eq!(hit(&window(), point(x, y), 96), None);
        }
        assert_eq!(hit(&window(), point(500, 10), 0), None);
    }
}

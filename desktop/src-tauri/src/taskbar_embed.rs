//! 把任务栏歌词窗口真正挂到 Windows 任务栏里。
//!
//! 原 Go/Wails 版的做法是 `SetParent(lyrics, Shell_TrayWnd)` + `WS_CHILD`，
//! 不是在上方浮一条窗口。这里按同样的方式移植；挂载失败时调用方会退回
//! “工作区底部居中”的浮窗。

#[cfg(target_os = "windows")]
pub fn attach(window: &tauri::WebviewWindow) -> Result<(), String> {
    use std::sync::atomic::{AtomicIsize, Ordering};
    use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CallWindowProcW, DefWindowProcW, FindWindowW, GetAncestor, GetClientRect,
        GetWindowLongPtrW, SetParent, SetWindowLongPtrW, SetWindowPos, ShowWindow, GA_ROOT,
        GWLP_WNDPROC, GWL_EXSTYLE, GWL_STYLE, HTTRANSPARENT, SWP_FRAMECHANGED, SWP_NOACTIVATE,
        SWP_SHOWWINDOW, SW_SHOWNOACTIVATE, WM_NCHITTEST, WNDPROC, WS_CAPTION, WS_CHILD,
        WS_CLIPCHILDREN, WS_CLIPSIBLINGS, WS_EX_APPWINDOW, WS_EX_CLIENTEDGE,
        WS_EX_DLGMODALFRAME, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
        WS_EX_TRANSPARENT, WS_EX_WINDOWEDGE, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
        WS_THICKFRAME, WS_VISIBLE,
    };

    static OLD_WNDPROC: AtomicIsize = AtomicIsize::new(0);

    unsafe extern "system" fn click_through_proc(
        hwnd: HWND,
        msg: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        // WebView2 的子窗口会吃掉鼠标；把任务栏歌词窗口禁用后，命中测试会回到
        // 这个顶层窗口，再统一返回 HTTRANSPARENT，点击就落到下面的任务栏。
        if msg == WM_NCHITTEST {
            return HTTRANSPARENT as LRESULT;
        }
        let old = OLD_WNDPROC.load(Ordering::Relaxed);
        if old == 0 {
            return DefWindowProcW(hwnd, msg, wparam, lparam);
        }
        let old_proc: WNDPROC = std::mem::transmute(old);
        CallWindowProcW(old_proc, hwnd, msg, wparam, lparam)
    }

    let hwnd = window.hwnd().map_err(err)?.0 as HWND;
    if hwnd.is_null() {
        return Err("任务栏歌词窗口句柄为空".into());
    }

    let tray_class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
    let tray = unsafe { FindWindowW(tray_class.as_ptr(), std::ptr::null()) };
    if tray.is_null() {
        return Err("没有找到 Windows 任务栏".into());
    }

    unsafe {
        SetParent(hwnd, tray);
        // SetParent 成功时 GetParent 仍可能返回 0（任务栏是特殊宿主窗口），
        // 用根祖先判断是否已经挂到任务栏更可靠。
        if GetAncestor(hwnd, GA_ROOT) != tray {
            return Err("SetParent 挂载任务栏失败".into());
        }

        // 去掉顶层窗口的边框/标题栏，改成任务栏的子窗口。
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let style = (style
            & !(WS_POPUP
                | WS_CAPTION
                | WS_THICKFRAME
                | WS_SYSMENU
                | WS_MINIMIZEBOX
                | WS_MAXIMIZEBOX))
            | WS_CHILD
            | WS_VISIBLE
            | WS_CLIPSIBLINGS
            | WS_CLIPCHILDREN;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);

        // 保留透明/不抢焦点；去掉 TOPMOST 和任务栏按钮相关样式。
        let ex_style = GetWindowLongPtrW(hwnd, GWL_EXSTYLE) as u32;
        let ex_style = (ex_style
            & !(WS_EX_TOPMOST
                | WS_EX_APPWINDOW
                | WS_EX_WINDOWEDGE
                | WS_EX_CLIENTEDGE
                | WS_EX_DLGMODALFRAME))
            | WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_NOACTIVATE
            | WS_EX_TOOLWINDOW;
        SetWindowLongPtrW(hwnd, GWL_EXSTYLE, ex_style as isize);

        let mut client = RECT {
            left: 0,
            top: 0,
            right: 0,
            bottom: 0,
        };
        if GetClientRect(tray, &mut client) == 0 {
            return Err("读取任务栏尺寸失败".into());
        }
        let taskbar_height = (client.bottom - client.top).clamp(40, 70);
        let width = 720.min(client.right - client.left);
        let max_x = (client.right - client.left - width).max(0);
        let x = 12.clamp(0, max_x);
        let y = 0.clamp(0, (client.bottom - client.top - taskbar_height).max(0));

        SetWindowPos(
            hwnd,
            std::ptr::null_mut(),
            x,
            y,
            width,
            taskbar_height,
            SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED,
        );
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);

        // 只安装一次；二次 attach 时不能把当前子类过程再存成“旧过程”。
        if OLD_WNDPROC.load(Ordering::Relaxed) == 0 {
            let old = SetWindowLongPtrW(
                hwnd,
                GWLP_WNDPROC,
                click_through_proc as *const () as usize as isize,
            );
            if old != 0 {
                OLD_WNDPROC.store(old, Ordering::Relaxed);
            }
        }
        // 禁用父窗口后，WebView2 子窗口不再单独吃鼠标，统一走上面的 WM_NCHITTEST。
        EnableWindow(hwnd, 0);
    }

    // Tauri 的 set_background_color 在窗口被 SetParent 成任务栏子窗口后会失效，
    // WebView2 会退回白底。直接改 WebView2 controller 的默认背景色为全透明。
    let _ = window.with_webview(|webview| {
        use webview2_com::Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_COLOR, ICoreWebView2Controller2,
        };
        use windows::core::Interface;

        let controller = webview.controller();
        if let Ok(controller2) = controller.cast::<ICoreWebView2Controller2>() {
            let color = COREWEBVIEW2_COLOR {
                A: 0,
                R: 0,
                G: 0,
                B: 0,
            };
            unsafe {
                let _ = controller2.SetDefaultBackgroundColor(color);
            }
        }
    });

    Ok(())}

#[cfg(not(target_os = "windows"))]
pub fn attach(_window: &tauri::WebviewWindow) -> Result<(), String> {
    Err("任务栏内嵌只支持 Windows".into())
}

/// 隐藏任务栏歌词前必须先脱离 Shell_TrayWnd：
/// 嵌入成 WS_CHILD 子窗口后 Tauri 的 hide()/show() 都不生效。
/// 脱离后窗口回到普通顶层窗口状态，由调用方继续 hide()。
#[cfg(target_os = "windows")]
pub fn detach(window: &tauri::WebviewWindow) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, GetAncestor, GetWindowLongPtrW, SetParent, SetWindowLongPtrW, ShowWindow,
        GA_ROOT, GWL_STYLE, SW_HIDE, WS_CHILD, WS_POPUP,
    };

    let Ok(h) = window.hwnd() else {
        return;
    };
    let hwnd = h.0 as _;
    unsafe {
        let tray_class: Vec<u16> = "Shell_TrayWnd\0".encode_utf16().collect();
        let tray = FindWindowW(tray_class.as_ptr(), std::ptr::null());
        if tray.is_null() {
            return;
        }
        // 根祖先不是任务栏说明没挂载过，无需脱离
        if GetAncestor(hwnd, GA_ROOT) != tray {
            return;
        }
        let style = GetWindowLongPtrW(hwnd, GWL_STYLE) as u32;
        let style = (style & !WS_CHILD) | WS_POPUP;
        SetWindowLongPtrW(hwnd, GWL_STYLE, style as isize);
        SetParent(hwnd, std::ptr::null_mut());
        ShowWindow(hwnd, SW_HIDE);
    }
}

#[cfg(not(target_os = "windows"))]
pub fn detach(_window: &tauri::WebviewWindow) {}

fn err(error: impl std::fmt::Display) -> String {
    error.to_string()
}

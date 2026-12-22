//! One GET with Windows' own HTTP client (its certificates and its proxy).

use windows::Win32::Networking::WinHttp::{
    INTERNET_DEFAULT_HTTPS_PORT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_ADDREQ_FLAG_ADD, WINHTTP_FLAG_SECURE,
    WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_STATUS_CODE, WinHttpAddRequestHeaders, WinHttpCloseHandle, WinHttpConnect,
    WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReceiveResponse, WinHttpSendRequest,
    WinHttpSetTimeouts,
};
use windows::core::{PCWSTR, w};

use super::wide;

struct Handle(*mut core::ffi::c_void);

impl Drop for Handle {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: a handle from WinHTTP, closed once.
            let _ = unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// The answer's status. None: no answer.
pub fn status(url: &str, headers: &[(&str, String)]) -> Option<u32> {
    let (host, path) = url.strip_prefix("https://")?.split_once('/')?;
    let (host, path) = (wide(host), wide(&format!("/{path}")));
    // SAFETY: NUL-terminated strings that outlive the calls; handles close in
    // the reverse order.
    unsafe {
        let session = Handle(WinHttpOpen(
            w!("DriVon"),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            PCWSTR::null(),
            PCWSTR::null(),
            0,
        ));
        if session.0.is_null() {
            return None;
        }
        let _ = WinHttpSetTimeouts(session.0, 5000, 5000, 10_000, 10_000);
        let connection = Handle(WinHttpConnect(
            session.0,
            PCWSTR(host.as_ptr()),
            INTERNET_DEFAULT_HTTPS_PORT,
            0,
        ));
        if connection.0.is_null() {
            return None;
        }
        let request = Handle(WinHttpOpenRequest(
            connection.0,
            w!("GET"),
            PCWSTR(path.as_ptr()),
            PCWSTR::null(),
            PCWSTR::null(),
            std::ptr::null(),
            WINHTTP_FLAG_SECURE,
        ));
        if request.0.is_null() {
            return None;
        }
        for (k, v) in headers {
            let line: Vec<u16> = format!("{k}: {v}").encode_utf16().collect();
            WinHttpAddRequestHeaders(request.0, &line, WINHTTP_ADDREQ_FLAG_ADD).ok()?;
        }
        WinHttpSendRequest(request.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(request.0, std::ptr::null_mut()).ok()?;
        let (mut code, mut size) = (0u32, 4u32);
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            PCWSTR::null(),
            Some((&raw mut code).cast()),
            &mut size,
            std::ptr::null_mut(),
        )
        .ok()?;
        Some(code)
    }
}

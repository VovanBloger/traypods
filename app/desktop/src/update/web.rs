//! Anonymous WinHTTP requests for public assets. No JSON, credentials,
//! cookies, custom certificate exceptions or shell. Reject untrusted redirects.
use super::manifest::{Release, Version, MAX_FEED};
use crate::{
    child::Child,
    os::{self, wide, Stop},
};
use alloc::{string::String, vec::Vec};
use core::{
    ffi::c_void,
    ptr::{null, null_mut},
};
#[path = "winhttp.rs"]
mod http;
use windows_sys::{
    core::w,
    Win32::{Networking::WinHttp::*, Storage::FileSystem::*, System::Console::*},
};

const REPO: &str = "/VovanBloger/traypods/releases";
const ASSET_PREFIX: &str = "/github-production-release-asset/1516637065/";
const GITHUB: &str = "github.com";
const CDN: &str = "release-assets.githubusercontent.com";
const FEED: &str = "TrayPods.update";
const EXE: &str = "TrayPods.exe";

struct Internet<'a>(*mut c_void, &'a http::Api);
impl<'a> Internet<'a> {
    fn new(raw: *mut c_void, api: &'a http::Api) -> Option<Self> {
        (!raw.is_null()).then_some(Self(raw, api))
    }
}
impl Drop for Internet<'_> {
    fn drop(&mut self) {
        unsafe {
            (self.1.close)(self.0);
        }
    }
}

fn redirect(url: &str, asset: &str) -> Option<(&'static str, String)> {
    if !url
        .bytes()
        .all(|x| x.is_ascii_graphic() && !matches!(x, b'\\' | b'#'))
    {
        return None;
    }
    let target = url.strip_prefix("https://")?;
    if let Some(path) = target.strip_prefix(CDN) {
        if path.starts_with(ASSET_PREFIX) && !path.contains("/../") {
            return Some((CDN, path.into()));
        }
    } else {
        let path = target.strip_prefix(GITHUB)?;
        let (version, file) = path
            .strip_prefix(REPO)?
            .strip_prefix("/download/v")?
            .split_once('/')?;
        if file == asset && Version::parse(version).is_some() {
            return Some((GITHUB, path.into()));
        }
    }
    None
}

fn location(request: &Internet) -> Option<String> {
    let mut buf = vec![0u16; 4096];
    let mut len = (buf.len() * 2) as u32;
    let ok = unsafe {
        (request.1.query)(
            request.0,
            WINHTTP_QUERY_LOCATION,
            null(),
            buf.as_mut_ptr().cast(),
            &mut len,
            null_mut(),
        )
    };
    if ok == 0 || len % 2 != 0 || len as usize > buf.len() * 2 {
        return None;
    }
    String::from_utf16(&buf[..len as usize / 2]).ok()
}

// A pinned, content-addressed file on a separate data branch. Never
// interpolate a display name or any other user-supplied string into the URL.
#[cfg(not(any(feature = "models-local", test)))]
pub(crate) fn download_model(file: &str, limit: usize) -> Option<Vec<u8>> {
    if !valid_model_name(file) || !(1..=crate::library::MAX_SIZE).contains(&limit) {
        return None;
    }
    fetch_from(
        "raw.githubusercontent.com",
        format!("/VovanBloger/traypods/f74d06be49ccfd11898e28f5a0188d981a80cf33/v1/{file}"),
        "",
        limit,
    )
}
#[cfg(any(test, not(feature = "models-local")))]
fn valid_model_name(file: &str) -> bool {
    let Some((base, hash)) = file
        .strip_suffix(".tpmesh")
        .and_then(|x| x.rsplit_once('-'))
    else {
        return false;
    };
    hash.len() == 16
        && hash.bytes().all(|x| x.is_ascii_hexdigit())
        && crate::mesh::Family::ALL.iter().any(|f| f.slug() == base)
}
// This API only accepts a checked row from the compiled public catalogue.
// The public data commit is immutable. No profile or endpoint text goes on the wire.
#[cfg(all(feature = "device-catalog", not(any(feature = "models-local", test))))]
pub(crate) fn download_product(item: crate::library::products::Item) -> Option<Vec<u8>> {
    let id = item.id;
    fetch_from(
        "raw.githubusercontent.com",
        format!("/VovanBloger/traypods/281ec529460f9a214978c5e213ad548ba7985dc8/devices/v2/models/{id}.traypods"),
        "",item.size,
    )
}
fn fetch(path: String, asset: &str, limit: usize) -> Option<Vec<u8>> {
    fetch_from(GITHUB, path, asset, limit)
}
fn fetch_from(
    mut server: &'static str,
    mut path: String,
    asset: &str,
    limit: usize,
) -> Option<Vec<u8>> {
    let model = server != GITHUB;
    let deadline = os::clock() + if model { 12_000 } else { 45_000 };
    unsafe {
        let api = http::Api::load()?;
        let session = Internet::new(
            (api.open)(
                w!("TrayPods"),
                WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
                null(),
                null(),
                0,
            ),
            &api,
        )?;
        let (resolve, connect, send, read) = if model {
            (2000, 2000, 2500, 3000)
        } else {
            (5000, 5000, 6000, 9000)
        };
        if (api.timeouts)(session.0, resolve, connect, send, read) == 0 {
            return None;
        }

        for _ in 0..4 {
            if os::clock() >= deadline {
                return None;
            }
            let connection = Internet::new(
                (api.connect)(session.0, wide(server).as_ptr(), 443, 0),
                &api,
            )?;
            let request = Internet::new(
                (api.request)(
                    connection.0,
                    w!("GET"),
                    wide(&path).as_ptr(),
                    null(),
                    null(),
                    null(),
                    WINHTTP_FLAG_SECURE | WINHTTP_FLAG_REFRESH,
                ),
                &api,
            )?;
            let flags = WINHTTP_DISABLE_COOKIES
                | WINHTTP_DISABLE_AUTHENTICATION
                | WINHTTP_DISABLE_REDIRECTS;
            if (api.option)(
                request.0,
                WINHTTP_OPTION_DISABLE_FEATURE,
                (&flags as *const u32).cast(),
                4,
            ) == 0
                || (api.send)(request.0, null(), 0, null(), 0, 0, 0) == 0
                || (api.receive)(request.0, null_mut()) == 0
            {
                return None;
            }
            let mut status = 0u32;
            let mut len = 4;
            if (api.query)(
                request.0,
                WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                null(),
                (&mut status as *mut u32).cast(),
                &mut len,
                null_mut(),
            ) == 0
            {
                return None;
            }
            match status {
                301 | 302 | 303 | 307 | 308 if server == GITHUB => {
                    (server, path) = redirect(&location(&request)?, asset)?;
                }
                200 => {
                    let mut output = vec![0; limit + 1];
                    let mut total = 0;
                    while total <= limit && os::clock() < deadline {
                        let mut n = 0;
                        let to = &mut output[total..];
                        if (api.read)(request.0, to.as_mut_ptr().cast(), to.len() as u32, &mut n)
                            == 0
                        {
                            return None;
                        }
                        if n == 0 {
                            output.truncate(total);
                            return Some(output);
                        }
                        total += n as usize;
                    }
                    return None;
                }
                _ => return None,
            }
        }
    }
    None
}

// WinHTTP, proxy resolution and TLS caches disappear with this short-lived
// copy. The resident process receives at most a few hundred untrusted bytes.
pub(super) fn check() -> Option<Vec<u8>> {
    let response = Child::request(&os::executable()?, &["--update-feed"], &Stop::new(30_000)?)?;
    (response.len() <= MAX_FEED).then_some(response)
}

pub(crate) fn send_feed() -> bool {
    send_bytes(|| fetch(format!("{REPO}/latest/download/{FEED}"), FEED, MAX_FEED))
}

pub(crate) fn send_bytes(source: impl FnOnce() -> Option<Vec<u8>>) -> bool {
    unsafe {
        let output = GetStdHandle(STD_OUTPUT_HANDLE);
        if GetFileType(output) != FILE_TYPE_PIPE {
            return false;
        }
        let Some(feed) = source() else {
            return false;
        };
        let mut written = 0;
        WriteFile(
            output,
            feed.as_ptr(),
            feed.len() as u32,
            &mut written,
            null_mut(),
        ) != 0
            && written as usize == feed.len()
    }
}

#[cfg(feature = "airpods-bridge")]
pub(super) fn wizard(limit: usize) -> Option<Vec<u8>> {
    let asset = "TrayPods-AirPods.exe";
    let version = super::wizard::VERSION;
    fetch(format!("{REPO}/download/v{version}/{asset}"), asset, limit)
}

pub(super) fn download(release: Release) -> Option<Vec<u8>> {
    fetch(
        format!("{REPO}/download/v{}/{EXE}", release.version.label()),
        EXE,
        release.len,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn no_endpoint_text_paths_or_redirects_in_model_requests() {
        assert!(valid_model_name("airpods-max-5af4fe549ce626ed.tpmesh"));
        for bad in [
            "",
            "airpods-max.tpmesh",
            "../airpods-max-5af4fe549ce626ed.tpmesh",
            "airpods-max-5af4fe549ce626ed.tpmesh?hello",
            "unknown-5af4fe549ce626ed.tpmesh",
            "airpods-max-xxxxxxxxxxxxxxxx.tpmesh",
        ] {
            assert!(!valid_model_name(bad));
        }
    }
    #[test]
    fn only_our_public_release_paths_can_redirect() {
        let valid = format!("https://{GITHUB}{REPO}/download/v0.2.11/{FEED}");
        assert!(redirect(&valid, FEED).is_some());
        assert!(redirect(&valid, EXE).is_none());
        let cdn = format!("https://{CDN}{ASSET_PREFIX}x?key=abc%20b&sp=r");
        assert!(redirect(&cdn, EXE).is_some());
        for fake in [
            valid.replace("https:", "http:"),
            valid.replace(GITHUB, "github.com@evil.example"),
            valid.replace(GITHUB, "github.com.example"),
            valid.replace("traypods", "other"),
            valid.replace("0.2.11", "../.."),
            valid.replace("0.2.11", "0.2.11-rc"),
            cdn.replace("1516637065", "1516637066"),
            cdn.replace(CDN, "release-assets.githubusercontent.com.example"),
            cdn.replace("x?", "../x?"),
            format!("{cdn}\r\nbad-header"),
            format!("{valid}#x"),
            format!("{valid}\\a"),
        ] {
            assert!(redirect(&fake, FEED).is_none());
        }
    }
}

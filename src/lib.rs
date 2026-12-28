// SPDX-License-Identifier: GPL-3.0-or-later
//! hostname — system hostname tool for SigmaOS.
//!
//! Clean-room Rust port of the Debian `hostname(1)` implementation:
//!
//! - no args: print the nodename (`gethostname(2)`)
//! - `NAME`: set the nodename (`sethostname(2)`), RFC 1035-validated
//! - `-F FILE`: set from the first non-blank, non-comment line
//! - `-s`: short name (up to first `.`)
//! - `-f`/`-d`: FQDN / DNS domain via `getaddrinfo(AI_CANONNAME)`
//! - `-y`: NIS domain (observed `Local domain name not set` error)
//! - `-i`: addresses the nodename resolves to (`getaddrinfo`,
//!   `SOCK_DGRAM` + `AI_CANONNAME`, `NI_NUMERICHOST`)
//! - `-I`/`-A`: all interface addresses / resolved names via
//!   `getifaddrs` + `getnameinfo` (IPv4 and IPv6, loopback and
//!   down interfaces skipped, IPv6 link-local skipped)
//! - `-a`: alias names (`gethostbyname` `h_aliases`)
//! - `-b`: with `-F`, fall back to "localhost" when unset
//! - invoked as `domainname`/`ypdomainname`/`nisdomainname`/
//!   `dnsdomainname`, the default display (and set) target changes
//!
//! Errors use the reference wording where observable:
//! `hostname: Local domain name not set`,
//! `the specified hostname is invalid`, `you must be root to change
//! the host name`.

#![warn(missing_docs)]

use std::ffi::{CStr, CString};
use std::io;
use std::ptr;

// `gethostbyname(3)` is not exposed by the libc crate (deprecated
// interface); declare the ABI ourselves for the -a alias lookup.
extern "C" {
    fn gethostbyname(name: *const libc::c_char) -> *mut libc::hostent;
}

/// Errors raised by hostname operations.
#[derive(Debug, thiserror::Error)]
pub enum HostnameError {
    /// A libc call failed; carries the errno message.
    #[error("{0}")]
    Os(String),
    /// The requested domain name is not configured.
    #[error("Local domain name not set")]
    NoDomain,
    /// `getaddrinfo`/`getnameinfo` failure carrying the EAI code.
    #[error("{0}")]
    AddrInfo(i32),
}

impl From<io::Error> for HostnameError {
    fn from(e: io::Error) -> Self {
        HostnameError::Os(e.to_string())
    }
}

fn os_err() -> HostnameError {
    HostnameError::Os(io::Error::last_os_error().to_string())
}

fn gai_err(rc: i32) -> HostnameError {
    HostnameError::AddrInfo(rc)
}

/// `gethostname(2)` as a String.
pub fn get_hostname() -> Result<String, HostnameError> {
    let mut buf = vec![0u8; 256];
    // SAFETY: `buf` is writable for its full length; gethostname writes
    // at most `len` bytes and does not require NUL termination.
    let rc = unsafe { libc::gethostname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
    if rc != 0 {
        return Err(os_err());
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Ok(String::from_utf8_lossy(&buf[..end]).into_owned())
}

/// `sethostname(2)`; name longer than 64 bytes is rejected like the
/// reference's EINVAL -> "name too long" path.
pub fn set_hostname(name: &str) -> Result<(), HostnameError> {
    if name.len() > 64 {
        return Err(HostnameError::Os("name too long".to_string()));
    }
    let c = CString::new(name).map_err(|_| HostnameError::Os("invalid name".to_string()))?;
    // SAFETY: `c` is a valid NUL-terminated string for the call.
    let rc = unsafe { libc::sethostname(c.as_ptr(), name.len()) };
    if rc != 0 {
        return Err(os_err());
    }
    Ok(())
}

/// `setdomainname(2)` for the `domainname`-family program names.
pub fn set_domainname(name: &str) -> Result<(), HostnameError> {
    if name.len() > 64 {
        return Err(HostnameError::Os("name too long".to_string()));
    }
    let c = CString::new(name).map_err(|_| HostnameError::Os("invalid name".to_string()))?;
    // SAFETY: `c` is a valid NUL-terminated string for the call.
    let rc = unsafe { libc::setdomainname(c.as_ptr(), name.len()) };
    if rc != 0 {
        return Err(os_err());
    }
    Ok(())
}

/// Short hostname: portion before the first `.` (hostname -s).
pub fn short_name(name: &str) -> &str {
    name.split('.').next().unwrap_or(name)
}

/// DNS domain: part of `fqdn` after the first `.`; `None` when there
/// is no dot — matching the reference's silent `hostname -d`.
pub fn domain_of(fqdn: &str) -> Option<&str> {
    fqdn.split_once('.')
        .map(|(_, d)| d)
        .filter(|d| !d.is_empty())
}

/// RFC 1035 section 2.3.1 hostname validation — a direct port of the
/// reference `check_name`: first/last char alphanumeric, interior
/// chars alphanumeric/`-`/`.`, no `-` adjacent to `.`, no `..`.
pub fn check_name(name: &str) -> bool {
    let b = name.as_bytes();
    let len = b.len();
    if len == 0 || !b[0].is_ascii_alphanumeric() || !b[len - 1].is_ascii_alphanumeric() {
        return false;
    }
    for (i, &c) in b.iter().enumerate() {
        if !(c.is_ascii_alphanumeric() || c == b'-' || c == b'.') {
            return false;
        }
        if c == b'-' && (b[i - 1] == b'.' || b[i + 1] == b'.') {
            return false;
        }
        if c == b'.' && b[i - 1] == b'.' {
            return false;
        }
    }
    true
}

/// getaddrinfo hints shared by -f/-d/-i: SOCK_DGRAM + AI_CANONNAME,
/// all families — exactly the reference `hints`.
fn host_addrinfo() -> Result<*mut libc::addrinfo, HostnameError> {
    let host = get_hostname()?;
    let node = CString::new(host).map_err(|_| HostnameError::Os("invalid name".to_string()))?;
    let mut hints: libc::addrinfo = unsafe { std::mem::zeroed() };
    hints.ai_socktype = libc::SOCK_DGRAM;
    hints.ai_flags = libc::AI_CANONNAME;
    let mut res: *mut libc::addrinfo = ptr::null_mut();
    // SAFETY: `node` is a valid C string; `res` is a valid out-pointer;
    // the returned list is freed with freeaddrinfo by the caller.
    let rc = unsafe { libc::getaddrinfo(node.as_ptr(), ptr::null(), &hints, &mut res) };
    if rc != 0 {
        return Err(gai_err(rc));
    }
    Ok(res)
}

/// Canonical name of the first addrinfo result (`hostname -f`).
pub fn canonname() -> Result<String, HostnameError> {
    let res = host_addrinfo()?;
    let name = unsafe {
        if res.is_null() || (*res).ai_canonname.is_null() {
            None
        } else {
            Some(
                CStr::from_ptr((*res).ai_canonname)
                    .to_string_lossy()
                    .into_owned(),
            )
        }
    };
    // SAFETY: freeing the list returned by getaddrinfo.
    unsafe { libc::freeaddrinfo(res) };
    name.ok_or_else(|| gai_err(libc::EAI_NONAME))
}

/// `getnameinfo(3)` with NI_NUMERICHOST for one sockaddr.
fn numeric_host(
    sa: *const libc::sockaddr,
    salen: libc::socklen_t,
) -> Result<String, HostnameError> {
    let mut buf = [0u8; 256];
    // SAFETY: `sa`/`salen` describe a valid sockaddr; `buf` is writable.
    let rc = unsafe {
        libc::getnameinfo(
            sa,
            salen,
            buf.as_mut_ptr() as *mut libc::c_char,
            buf.len() as u32,
            ptr::null_mut(),
            0,
            libc::NI_NUMERICHOST,
        )
    };
    if rc != 0 {
        return Err(gai_err(rc));
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Ok(String::from_utf8_lossy(&buf[..end]).into_owned())
}

/// `hostname -i`: every address the nodename resolves to, in
/// getaddrinfo order, as numeric strings (IPv4 and IPv6).
pub fn resolved_ip_strings() -> Result<Vec<String>, HostnameError> {
    let res = host_addrinfo()?;
    let mut out = Vec::new();
    let mut cur = res;
    while !cur.is_null() {
        // SAFETY: `cur` walks a valid addrinfo list.
        let ai = unsafe { &*cur };
        if !ai.ai_addr.is_null() {
            out.push(numeric_host(ai.ai_addr, ai.ai_addrlen)?);
        }
        cur = ai.ai_next;
    }
    // SAFETY: freeing the getaddrinfo list.
    unsafe { libc::freeaddrinfo(res) };
    Ok(out)
}

/// `hostname -A` (names) / `-I` (numeric): per-address strings for
/// every configured, up, non-loopback IPv4/IPv6 interface address.
/// IPv6 link-local and multicast-link-local are skipped, matching the
/// reference. Order is getifaddrs order; duplicates are kept.
pub fn interface_strings(numeric: bool) -> Result<Vec<String>, HostnameError> {
    let mut ifap: *mut libc::ifaddrs = ptr::null_mut();
    // SAFETY: `ifap` is a valid out-pointer; freed with freeifaddrs.
    if unsafe { libc::getifaddrs(&mut ifap) } != 0 {
        return Err(os_err());
    }
    let mut out = Vec::new();
    let mut cur = ifap;
    while !cur.is_null() {
        // SAFETY: `cur` walks a valid ifaddrs list owned by libc.
        let node = unsafe { &*cur };
        let usable = !node.ifa_addr.is_null()
            && node.ifa_flags & (libc::IFF_LOOPBACK as u32) == 0
            && node.ifa_flags & (libc::IFF_UP as u32) != 0;
        if usable {
            // SAFETY: ifa_addr is a valid sockaddr for sa_family.
            let sa = unsafe { &*node.ifa_addr };
            let family = i32::from(sa.sa_family);
            if family == libc::AF_INET || family == libc::AF_INET6 {
                let skip_v6_local = family == libc::AF_INET6 && is_v6_local(sa);
                if !skip_v6_local {
                    let mut buf = [0u8; 256];
                    let flags = if numeric {
                        libc::NI_NUMERICHOST
                    } else {
                        libc::NI_NAMEREQD
                    };
                    // SAFETY: ifa_addr/salen describe a valid sockaddr;
                    // buf is writable.
                    let rc = unsafe {
                        libc::getnameinfo(
                            node.ifa_addr,
                            sockaddr_len(family),
                            buf.as_mut_ptr() as *mut libc::c_char,
                            buf.len() as u32,
                            ptr::null_mut(),
                            0,
                            flags,
                        )
                    };
                    if rc == 0 {
                        let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
                        out.push(String::from_utf8_lossy(&buf[..end]).into_owned());
                    } else if numeric && rc != libc::EAI_NONAME {
                        // Reference: -I aborts on translation errors
                        // other than EAI_NONAME; -A skips silently.
                        unsafe { libc::freeifaddrs(ifap) };
                        return Err(gai_err(rc));
                    }
                }
            }
        }
        cur = node.ifa_next;
    }
    // SAFETY: freeing the getifaddrs list.
    unsafe { libc::freeifaddrs(ifap) };
    Ok(out)
}

fn sockaddr_len(family: i32) -> libc::socklen_t {
    if family == libc::AF_INET6 {
        std::mem::size_of::<libc::sockaddr_in6>() as libc::socklen_t
    } else {
        std::mem::size_of::<libc::sockaddr_in>() as libc::socklen_t
    }
}

/// True for IPv6 link-local (fe80::/10) and multicast link-local
/// (ff02::/16-ish per IN6_IS_ADDR_LINKLOCAL/MC_LINKLOCAL).
fn is_v6_local(sa: &libc::sockaddr) -> bool {
    // SAFETY: caller guarantees AF_INET6 sockaddr.
    let sin6 = unsafe { &*(sa as *const libc::sockaddr as *const libc::sockaddr_in6) };
    let a = sin6.sin6_addr.s6_addr;
    let link_local = a[0] == 0xfe && (a[1] & 0xc0) == 0x80;
    let mc_link_local = a[0] == 0xff && (a[1] & 0x0f) == 0x02;
    link_local || mc_link_local
}

/// NIS domain name via `getdomainname(2)` — raw result, which may be
/// "(none)" when unset (glibc behaviour).
pub fn nis_domain_raw() -> Result<String, HostnameError> {
    let mut buf = vec![0u8; 256];
    // SAFETY: `buf` writable for its length.
    let rc = unsafe { libc::getdomainname(buf.as_mut_ptr() as *mut libc::c_char, buf.len()) };
    if rc != 0 {
        return Err(os_err());
    }
    let end = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
    Ok(String::from_utf8_lossy(&buf[..end]).into_owned())
}

/// Strict NIS domain (`hostname -y` / `nisdomainname`): errors with
/// `NoDomain` when unset or "(none)", matching the reference's
/// `Local domain name not set` failure.
pub fn nis_domain() -> Result<String, HostnameError> {
    let name = nis_domain_raw()?;
    if name.is_empty() || name == "(none)" {
        Err(HostnameError::NoDomain)
    } else {
        Ok(name)
    }
}

/// Alias names for the nodename via `gethostbyname(3)` h_aliases.
pub fn aliases() -> Result<Vec<String>, HostnameError> {
    let host = get_hostname()?;
    let c = CString::new(host).map_err(|_| HostnameError::Os("invalid name".to_string()))?;
    // SAFETY: `c` valid C string; returned hostent must not be freed.
    let he = unsafe { gethostbyname(c.as_ptr()) };
    if he.is_null() {
        return Err(os_err());
    }
    let mut out = Vec::new();
    // SAFETY: h_aliases is a NULL-terminated array of C strings.
    unsafe {
        let mut p = (*he).h_aliases;
        while !p.is_null() && !(*p).is_null() {
            out.push(CStr::from_ptr(*p).to_string_lossy().into_owned());
            p = p.add(1);
        }
    }
    Ok(out)
}

/// Read a hostname from a file (`hostname -F`): the first line that
/// is not blank and does not start with `#`, with the trailing
/// newline removed. Whitespace trimming happens in `set_name`.
pub fn read_hostname_file(path: &str) -> Result<String, HostnameError> {
    let text = std::fs::read_to_string(path)?;
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        return Ok(line.to_string());
    }
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_name_strips_domain() {
        assert_eq!(short_name("host.example.com"), "host");
        assert_eq!(short_name("host"), "host");
        assert_eq!(short_name("a.b.c"), "a");
        assert_eq!(short_name(".hidden"), "");
    }

    #[test]
    fn domain_of_extracts_after_first_dot() {
        assert_eq!(domain_of("host.example.com"), Some("example.com"));
        assert_eq!(domain_of("h.d.e"), Some("d.e"));
        assert_eq!(domain_of("host"), None);
        assert_eq!(domain_of("host."), None);
        assert_eq!(domain_of(""), None);
    }

    #[test]
    fn check_name_rfc1035() {
        for good in ["host", "a-b.c-d.example", "a1.b2", "x"] {
            assert!(check_name(good), "{good}");
        }
        for bad in ["", "-a", "a-", "a..b", "a.-b", "a-.b", "a_b", "a b", "a/b"] {
            assert!(!check_name(bad), "{bad}");
        }
    }

    #[test]
    fn read_hostname_file_skips_comments() {
        let dir = std::env::temp_dir().join(format!("hn-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("name");
        std::fs::write(&p, "# comment\n\n  myhost.local  \nsecond\n").unwrap();
        assert_eq!(
            read_hostname_file(p.to_str().unwrap()).unwrap(),
            "  myhost.local  "
        );

        std::fs::write(&p, "# only\n\n").unwrap();
        assert_eq!(read_hostname_file(p.to_str().unwrap()).unwrap(), "");
        assert!(read_hostname_file("/nonexistent/hn-file").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn get_hostname_returns_nonempty() {
        let h = get_hostname().unwrap();
        assert!(!h.is_empty());
        assert!(h.len() <= 64);
    }

    #[test]
    fn set_hostname_rejects_too_long() {
        let long = "a".repeat(65);
        assert!(set_hostname(&long).is_err());
    }

    #[test]
    fn live_lookups_do_not_panic() {
        // Live-system smoke: resolution may legitimately fail, but the
        // calls must not panic.
        let _ = canonname();
        let _ = resolved_ip_strings();
        let _ = interface_strings(true);
        let _ = interface_strings(false);
        let _ = nis_domain();
        let _ = nis_domain_raw();
        let _ = aliases();
    }

    #[test]
    fn nis_domain_strict_rejects_unset() {
        match nis_domain() {
            Ok(n) => assert!(!n.is_empty() && n != "(none)"),
            Err(HostnameError::NoDomain) => {}
            Err(e) => panic!("unexpected error: {e}"),
        }
    }
}

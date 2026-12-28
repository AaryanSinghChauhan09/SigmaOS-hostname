// SPDX-License-Identifier: GPL-3.0-or-later
//! Integration tests for sigmaos-hostname CLI.

use std::process::Command;

fn bin() -> Command {
    Command::new(env!("CARGO_BIN_EXE_sigmaos-hostname"))
}

#[test]
fn no_args_prints_hostname() {
    let out = bin().output().unwrap();
    assert!(out.status.success());
    let s = String::from_utf8_lossy(&out.stdout);
    assert!(!s.trim().is_empty());
    assert!(s.ends_with('\n'));
}

#[test]
fn short_flag_matches_hostname_prefix() {
    let full = bin().output().unwrap();
    let full_s = String::from_utf8_lossy(&full.stdout).trim().to_string();
    let short = bin().arg("-s").output().unwrap();
    let short_s = String::from_utf8_lossy(&short.stdout).trim().to_string();
    assert_eq!(full_s.split('.').next().unwrap(), short_s);
}

#[test]
fn last_display_flag_wins() {
    // -si should behave like -i, -is like -s.
    let si = bin().arg("-si").output().unwrap();
    let i = bin().arg("-i").output().unwrap();
    assert_eq!(si.stdout, i.stdout);
    let is = bin().arg("-is").output().unwrap();
    let s = bin().arg("-s").output().unwrap();
    assert_eq!(is.stdout, s.stdout);
}

#[test]
fn long_options_alias() {
    let short = bin().arg("--short").output().unwrap();
    let s = bin().arg("-s").output().unwrap();
    assert_eq!(short.stdout, s.stdout);
    let fqdn = bin().arg("--fqdn").output().unwrap();
    let f = bin().arg("-f").output().unwrap();
    assert_eq!(fqdn.stdout, f.stdout);
}

#[test]
fn fqdn_and_all_fqdns() {
    let f = bin().arg("-f").output().unwrap();
    assert!(f.status.success());
    let a = bin().arg("-A").output().unwrap();
    assert!(a.status.success());
    // -A prints each FQDN followed by a space before the newline.
    let aout = String::from_utf8_lossy(&a.stdout);
    assert!(aout.ends_with(" \n") || aout == "\n");
}

#[test]
fn domain_flag_exits_zero() {
    // -d prints the domain or nothing; must never be a usage error.
    let d = bin().arg("-d").output().unwrap();
    assert!(d.status.success());
}

#[test]
fn yp_domain_errors_when_unset() {
    // On hosts without an NIS domain this must fail rc 1 with the
    // reference wording; on hosts with one it prints the name.
    let y = bin().arg("-y").output().unwrap();
    if !y.status.success() {
        // Reference prints the NIS error to stdout (printf+exit), rc 1.
        let out = String::from_utf8_lossy(&y.stdout);
        assert!(out.contains("Local domain name not set"), "got: {out}");
    }
}

#[test]
fn ip_flags_exit_zero() {
    for flag in ["-i", "-I", "-a"] {
        let out = bin().arg(flag).output().unwrap();
        assert!(out.status.success(), "{flag} failed: {:?}", out.stderr);
    }
}

#[test]
fn invalid_option_is_usage_error() {
    let out = bin().arg("-z").output().unwrap();
    assert_eq!(out.status.code(), Some(255));
    // getopt prints the diagnostic to stderr; usage() goes to stdout.
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("invalid option"), "got: {err}");
    let so = String::from_utf8_lossy(&out.stdout);
    assert!(so.contains("Usage:"), "got: {so}");
}

#[test]
fn unrecognized_long_option_is_usage_error() {
    let out = bin().arg("--bogus").output().unwrap();
    assert_eq!(out.status.code(), Some(255));
}

#[test]
fn missing_file_argument_errors() {
    let out = bin().arg("-F").output().unwrap();
    assert_eq!(out.status.code(), Some(255));
}

#[test]
fn missing_hostname_file_reports_strerror() {
    let out = bin()
        .arg("-F")
        .arg("/nonexistent/hn-test")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("No such file or directory"), "got: {err}");
    assert!(!err.contains("(os error"), "got: {err}");
}

#[test]
fn set_hostname_without_privilege_fails_friendly() {
    // As a non-root user sethostname(2) -> EPERM -> friendly message.
    if unsafe { libc::geteuid() } == 0 {
        return; // root can set; skip
    }
    let out = bin().arg("sigmaos-test-host").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("you must be root to change the host name"),
        "got: {err}"
    );
}

#[test]
fn display_flag_with_name_is_usage_error() {
    let out = bin().arg("-s").arg("somename").output().unwrap();
    assert_eq!(out.status.code(), Some(255));
}

#[test]
fn version_and_help() {
    let v = bin().arg("-V").output().unwrap();
    assert!(v.status.success());
    // Reference: -h/--help print usage to stdout and exit 255.
    for flag in ["-h", "--help"] {
        let h = bin().arg(flag).output().unwrap();
        assert_eq!(h.status.code(), Some(255), "{flag}");
        assert!(String::from_utf8_lossy(&h.stdout).contains("Usage:"));
    }
}

#[test]
fn invalid_hostname_rejected_before_set() {
    // check_name runs before sethostname: bad chars -> invalid msg,
    // even for an unprivileged user.
    for bad in ["bad_name", "trail-", "a..b", "a.-b", "a-.b"] {
        let out = bin().arg(bad).output().unwrap();
        assert_eq!(out.status.code(), Some(1), "{bad}");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("the specified hostname is invalid"),
            "{bad}: {err}"
        );
    }
    // Leading hyphen needs `--`; still fails check_name.
    let out = bin().arg("--").arg("-lead").output().unwrap();
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("the specified hostname is invalid"));
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! sigmaos-hostname — system hostname tool CLI.
//!
//! Faithful port of Debian `hostname(1)` (netkit-derived C
//! implementation): progname dispatch for `domainname`/
//! `ypdomainname`/`nisdomainname`/`dnsdomainname`, getopt-faithful
//! option parsing, last-display-flag-wins, `-F` file semantics with
//! `-b` fallback, RFC 1035 `check_name` validation on set.

#![forbid(unsafe_code)]

use sigmaos_hostname_lib::{self as hn, HostnameError};
use std::io::Write;
use std::process::ExitCode;

const USAGE: &str = "\
Usage: hostname [-b] {hostname|-F file}         set host name (from file)
       hostname [-a|-A|-d|-f|-i|-I|-s|-y]       display formatted name
       hostname                                 display host name

       {yp,nis,}domainname {nisdomain|-F file}  set NIS domain name (from file)
       {yp,nis,}domainname                      display NIS domain name

       dnsdomainname                            display dns domain name

       hostname -V|--version|-h|--help          print info and exit

Program name:
       {yp,nis,}domainname=hostname -y
       dnsdomainname=hostname -d

Program options:
    -a, --alias            alias names
    -A, --all-fqdns        all long host names (FQDNs)
    -b, --boot             set default hostname if none available
    -d, --domain           DNS domain name
    -f, --fqdn, --long     long host name (FQDN)
    -F, --file             read host name or NIS domain name from given file
    -i, --ip-address       addresses for the host name
    -I, --all-ip-addresses all addresses for the host
    -s, --short            short host name
    -y, --yp, --nis        NIS/YP domain name

Description:
   This command can get or set the host name or the NIS domain name. You can
   also get the DNS domain or the FQDN (fully qualified domain name).
   Unless you are using bind or NIS for host lookups you can change the
   FQDN (Fully Qualified Domain Name) and the DNS domain name (which is
   part of the FQDN) in the /etc/hosts file.
";

/// Display/set target — mirrors the reference `enum type_t`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Type {
    Default,
    Dns,
    Fqdn,
    Short,
    Alias,
    Ip,
    /// `domainname` progname: raw getdomainname.
    Nis,
    /// `-y` / `ypdomainname` / `nisdomainname`: strict NIS domain.
    NisDef,
    AllFqdns,
    AllIps,
}

fn usage(stream: &mut dyn Write) -> ! {
    let _ = stream.write_all(USAGE.as_bytes());
    let _ = stream.flush();
    std::process::exit(255);
}

fn usage_out() -> ! {
    usage(&mut std::io::stdout());
}

fn usage_err() -> ! {
    usage(&mut std::io::stderr());
}

fn opt_error(prog: &str, msg: &str) -> ! {
    eprintln!("{prog}: {msg}");
    usage_out();
}

/// Render an error the way `err(3)`/`errx(3)` do: `prog: msg` rc 1.
fn fail(prog: &str, msg: &str) -> ExitCode {
    eprintln!("{prog}: {msg}");
    ExitCode::from(1)
}

/// Map a HostnameError to the reference's observed messages.
fn display_error(prog: &str, e: &HostnameError) -> ExitCode {
    match e {
        HostnameError::NoDomain => fail(prog, "Local domain name not set"),
        HostnameError::AddrInfo(rc) => {
            // gai_strerror equivalents for the common codes.
            let msg = match *rc {
                libc::EAI_NONAME => "Name or service not known",
                libc::EAI_AGAIN => "Temporary failure in name resolution",
                libc::EAI_FAIL => "Non-recoverable failure in name resolution",
                libc::EAI_MEMORY => "Memory allocation failure",
                _ => "Name or service not known",
            };
            fail(prog, msg)
        }
        HostnameError::Os(m) => {
            let plain = m.split(" (os error").next().unwrap_or(m);
            fail(prog, plain)
        }
    }
}

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().collect();
    let prog = argv
        .first()
        .and_then(|a| std::path::Path::new(a).file_name())
        .and_then(|n| n.to_str())
        .unwrap_or("hostname")
        .to_string();

    // Progname dispatch (reference main()).
    let mut ty = match prog.as_str() {
        "dnsdomainname" => Type::Dns,
        "domainname" => Type::Nis,
        "ypdomainname" | "nisdomainname" => Type::NisDef,
        _ => Type::Default,
    };

    let mut boot = false;
    let mut file: Option<String> = None;
    let mut name_arg: Option<String> = None;

    let mut i = 1;
    while i < argv.len() {
        let arg = &argv[i];
        i += 1;
        if arg == "--" {
            // Remaining args are positional.
            while i < argv.len() {
                if name_arg.is_some() {
                    usage_err();
                }
                name_arg = Some(argv[i].clone());
                i += 1;
            }
            break;
        }
        if let Some(long) = arg.strip_prefix("--") {
            match long {
                "domain" => ty = Type::Dns,
                "boot" => boot = true,
                "fqdn" | "long" => ty = Type::Fqdn,
                "all-fqdns" => ty = Type::AllFqdns,
                "help" => usage_out(),
                "short" => ty = Type::Short,
                "version" => {
                    println!("{prog} {}", env!("CARGO_PKG_VERSION"));
                    return ExitCode::SUCCESS;
                }
                "alias" => ty = Type::Alias,
                "ip-address" => ty = Type::Ip,
                "all-ip-addresses" => ty = Type::AllIps,
                "nis" | "yp" => ty = Type::NisDef,
                "file" => {
                    if i >= argv.len() {
                        opt_error(&prog, "option '--file' requires an argument");
                    }
                    file = Some(argv[i].clone());
                    i += 1;
                }
                _ if long.starts_with("file=") => {
                    file = Some(long[5..].to_string());
                }
                _ => opt_error(&prog, &format!("unrecognized option '--{long}'")),
            }
            continue;
        }
        if arg == "-V" {
            println!("{prog} {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        if arg == "-h" {
            usage_out();
        }
        if arg.starts_with('-') && arg.len() > 1 {
            let chars: Vec<char> = arg[1..].chars().collect();
            let mut j = 0;
            while j < chars.len() {
                match chars[j] {
                    'd' => ty = Type::Dns,
                    'a' => ty = Type::Alias,
                    'f' => ty = Type::Fqdn,
                    'A' => ty = Type::AllFqdns,
                    'i' => ty = Type::Ip,
                    'I' => ty = Type::AllIps,
                    's' => ty = Type::Short,
                    'y' => ty = Type::NisDef,
                    'b' => boot = true,
                    'V' => {
                        println!("{prog} {}", env!("CARGO_PKG_VERSION"));
                        return ExitCode::SUCCESS;
                    }
                    'h' | '?' => usage_out(),
                    'F' => {
                        let rest: String = chars[j + 1..].iter().collect();
                        if !rest.is_empty() {
                            file = Some(rest);
                        } else if i < argv.len() {
                            file = Some(argv[i].clone());
                            i += 1;
                        } else {
                            opt_error(&prog, "option requires an argument -- 'F'");
                        }
                        break;
                    }
                    other => opt_error(&prog, &format!("invalid option -- '{other}'")),
                }
                j += 1;
            }
            continue;
        }
        // Positional argument.
        if name_arg.is_some() {
            usage_err();
        }
        name_arg = Some(arg.clone());
    }

    // -F file: unreadable is fatal unless -b (reference read_file
    // returns NULL on fopen failure only when boot is set). Empty or
    // all-comment content yields an empty name.
    let mut name = if let Some(f) = &file {
        match hn::read_hostname_file(f) {
            Ok(n) => Some(n),
            Err(_) if boot => Some(String::new()),
            Err(HostnameError::Os(m)) => {
                let plain = m.split(" (os error").next().unwrap_or(&m);
                return fail(&prog, plain);
            }
            Err(e) => return display_error(&prog, &e),
        }
    } else {
        None
    };

    // -b fallback: only with -F and an absent/empty name.
    if boot && file.is_some() && name.as_deref().map_or(true, |n| n.is_empty()) {
        let local = hn::get_hostname().unwrap_or_default();
        name = Some(if local.is_empty() || local == "(none)" {
            "localhost".to_string()
        } else {
            local
        });
    }

    // Positional name conflicts with -F.
    if name_arg.is_some() {
        if name.is_some() {
            usage_err();
        }
        name = name_arg;
    }

    if let Some(name) = name {
        return set_name(&prog, ty, &name);
    }

    // `-y`/NisDef reports "Local domain name not set" on STDOUT
    // (the reference's localnisdomain printf+exit(1), not errx).
    if ty == Type::NisDef {
        return match hn::nis_domain() {
            Ok(n) => {
                println!("{n}");
                ExitCode::SUCCESS
            }
            Err(HostnameError::NoDomain) => {
                println!("{prog}: Local domain name not set");
                ExitCode::from(1)
            }
            Err(e) => display_error(&prog, &e),
        };
    }

    // Display path.
    let out: Result<String, HostnameError> = (|| {
        Ok(match ty {
            Type::Default => format!("{}\n", hn::get_hostname()?),
            Type::Short => format!("{}\n", hn::short_name(&hn::get_hostname()?)),
            Type::Fqdn => format!("{}\n", hn::canonname()?),
            Type::Dns => {
                let c = hn::canonname()?;
                match hn::domain_of(&c) {
                    Some(d) => format!("{d}\n"),
                    None => String::new(),
                }
            }
            Type::Ip => {
                let ips = hn::resolved_ip_strings()?;
                format!("{}\n", ips.join(" "))
            }
            Type::AllIps => {
                let ips = hn::interface_strings(true)?;
                ips.iter().map(|s| format!("{s} ")).collect::<String>() + "\n"
            }
            Type::AllFqdns => {
                let names = hn::interface_strings(false)?;
                names.iter().map(|s| format!("{s} ")).collect::<String>() + "\n"
            }
            Type::Alias => {
                let a = hn::aliases()?;
                let mut s = String::new();
                for (idx, al) in a.iter().enumerate() {
                    if idx > 0 {
                        s.push(' ');
                    }
                    s.push_str(al);
                }
                s.push('\n');
                s
            }
            Type::Nis => format!("{}\n", hn::nis_domain_raw()?),
            // NisDef handled above (stdout error semantics).
            Type::NisDef => unreachable!(),
        })
    })();

    match out {
        Ok(s) => {
            print!("{s}");
            let _ = std::io::stdout().flush();
            ExitCode::SUCCESS
        }
        Err(e) => display_error(&prog, &e),
    }
}

/// `set_name(type, name)` from the reference.
fn set_name(prog: &str, ty: Type, name: &str) -> ExitCode {
    match ty {
        Type::Default => {
            // Whitespaces are invalid in a hostname: trim both ends.
            let name = name.trim();
            if !hn::check_name(name) {
                return fail(prog, "the specified hostname is invalid");
            }
            match hn::set_hostname(name) {
                Ok(()) => ExitCode::SUCCESS,
                Err(HostnameError::Os(m)) => {
                    let plain = m.split(" (os error").next().unwrap_or(&m);
                    if plain.contains("not permitted") || plain.contains("Permission denied") {
                        fail(prog, "you must be root to change the host name")
                    } else if plain.contains("name too long") || plain.contains("Invalid argument")
                    {
                        fail(prog, "name too long")
                    } else {
                        fail(prog, plain)
                    }
                }
                Err(e) => display_error(prog, &e),
            }
        }
        Type::Nis | Type::NisDef => match hn::set_domainname(name) {
            Ok(()) => ExitCode::SUCCESS,
            Err(HostnameError::Os(m)) => {
                let plain = m.split(" (os error").next().unwrap_or(&m);
                if plain.contains("not permitted") || plain.contains("Permission denied") {
                    fail(prog, "you must be root to change the domain name")
                } else if plain.contains("name too long") || plain.contains("Invalid argument") {
                    fail(prog, "name too long")
                } else {
                    fail(prog, plain)
                }
            }
            Err(e) => display_error(prog, &e),
        },
        // Only DEFAULT/NIS/NIS_DEF are settable; anything else is a
        // usage error on stderr.
        _ => usage_err(),
    }
}

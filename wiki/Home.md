# SigmaOS-hostname

System hostname tool: get/set nodename and NIS domain, FQDN/alias/IP display, progname dispatch for domainname-family aliases

**Status:** Beta · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `hostname`, `sigmaos-hostname`, `hostname-tool`
- **Depends on:** none declared
- **Test evidence:** `24 tests green; output byte-identical to Debian hostname 3.25 across 18 flag/error combos (only prog-name branding differs)`
- **Next milestone:** NIS/YP protocol domain lookup (currently getdomainname approximation)

## Overview

System hostname tool for SigmaOS — a faithful Rust port of the
netkit/Debian `hostname(1)` implementation.

## Usage

```sh
sigmaos-hostname                 # print the nodename
sigmaos-hostname -s              # short name (before first dot)
sigmaos-hostname -f              # FQDN via getaddrinfo(AI_CANONNAME)
sigmaos-hostname -A              # all interface names (resolved)
sigmaos-hostname -d              # DNS domain (silent when unset)
sigmaos-hostname -i              # addresses the name resolves to
sigmaos-hostname -I              # all interface addresses
sigmaos-hostname -a              # alias names
sigmaos-hostname -y              # NIS domain (errors when unset)
sigmaos-hostname NAME            # set nodename (root only)
sigmaos-hostname -F FILE         # set from file's first content line
sigmaos-hostname -b -F FILE      # fall back to "localhost" if unset
```

Progname dispatch is supported: invoked as `domainname`,
`ypdomainname`, `nisdomainname`, or `dnsdomainname` (via symlink or
`exec -a`), the default display — and set — target changes to match
the reference.

## Fidelity notes

Verified byte-identical against Debian `hostname` 3.25 on the
reference host, including the non-obvious details:

- getopt-faithful parsing: clustered shorts, `-F` attached/separate
  args, `--opt=value`, last display flag wins
- usage diagnostics: option errors print to **stderr** with usage on
  **stdout**, exit 255; `-h`/`--help` also exit 255; argument-count
  errors print usage to **stderr**
- `-A`/`-I` enumerate `getifaddrs` (up, non-loopback, IPv4+IPv6,
  IPv6 link-local skipped) with `getnameinfo` — not hostname
  resolution, so duplicates are preserved
- `-i` resolves the nodename via `getaddrinfo(SOCK_DGRAM,
  AI_CANONNAME)` and prints every `NI_NUMERICHOST` result
- `-y` reports `Local domain name not set` on **stdout**, rc 1
- `-d` prints nothing (rc 0) when the FQDN has no dot
- set path: RFC 1035 `check_name` validation before `sethostname`,
  `the specified hostname is invalid` / `you must be root to change
  the host name` / `name too long` error wording
- `-F` reads the first non-blank non-`#` line; `-b` only applies to
  `-F` and falls back through `gethostname` to `"localhost"`

## Build & test

```sh
cargo build
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt --all -- --check
```

## License

GPL-3.0-or-later. SigmaOS identity only.

## See Also

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-hostname)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)

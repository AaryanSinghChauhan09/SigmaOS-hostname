# STATUS — sigmaos-SigmaOS-hostname

**Status:** Beta — implemented, tested, verified against reference.

## Working

- Full `hostname(1)` surface: display (`-a -A -d -f -i -I -s -y`,
  default), set (`NAME`, `-F FILE`, `-b` fallback), progname dispatch
  (`domainname`, `ypdomainname`, `nisdomainname`, `dnsdomainname`)
- libc FFI: `gethostname`/`sethostname`/`getdomainname`/`setdomainname`/
  `getaddrinfo`/`getnameinfo`/`getifaddrs`/`freeifaddrs`/`freeaddrinfo`/
  `gethostbyname` (extern-declared; not in the libc crate)
- RFC 1035 `check_name` port; reference error wording throughout

## Verification

- 24 tests green (8 lib + 16 CLI); clippy `-D warnings` + fmt clean
- Differential vs Debian `hostname` 3.25: byte-identical stdout+stderr+
  exit code across 19 invocations (all display flags, clusters,
  errors, `-F` missing file, invalid names, usage paths). Only
  intentional difference: program name in messages/version is
  `sigmaos-hostname`, and `-V` reports the crate version.

## Known limits

- `-y`/NIS domain uses `getdomainname(2)` + `(none)` detection as an
  approximation of `yp_get_default_domain(3)` (libnsl/nis not linked);
  observable behavior matches on hosts without YP configured.
- `-a` aliases depend on `gethostbyname`/`/etc/hosts` contents.
- `-A` name resolution depends on reverse DNS; unresolvable addresses
  are skipped per the reference.
- No `hostid`/`dnsdomainname`-specific set semantics beyond progname
  dispatch.

## Next

- Wire into SigmaOS networking docs; optional `ypclnt` binding if a
  libnsl-equivalent becomes available.

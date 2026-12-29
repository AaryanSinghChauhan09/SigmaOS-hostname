# SigmaOS-hostname

System hostname tool: get/set nodename and NIS domain, FQDN/alias/IP display via getaddrinfo/getifaddrs/getnameinfo, domainname-family progname dispatch (netkit hostname port)

## Overview

`SigmaOS-hostname` — System hostname tool: get/set nodename and NIS domain, FQDN/alias/IP display via getaddrinfo/getifaddrs/getnameinfo, domainname-family progname dispatch (netkit hostname port). It follows the fleet-wide
engineering principles: single responsibility, fail-fast errors, secure
defaults, AAA-tested code, and SigmaOS identity only.

## Component Contract

See `COMPONENT.toml` for the machine-readable contract (`provides`,
`depends_on`, maturity). See `AGENTS.md` for agent/contributor rules.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry

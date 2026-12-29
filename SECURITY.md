# Safety

No network service or automated writes. Open explicitly selected regular,
bounded UTF-8 files only. Saves replace only the observed unchanged target,
with a pinned directory and permission/link/xattr refusal. New destinations
never overwrite. An external writer racing the final recheck and rename is
not fully serialized; this is not a security sandbox. Report vulnerabilities
privately to the maintainer and test exclusively with synthetic paths.

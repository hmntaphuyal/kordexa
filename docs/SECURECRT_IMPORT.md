# SecureCRT XML Import Compatibility

Kordexa imports SecureCRT XML exports (`<VanDyke><key name="Sessions">...`) safely via a
preview-then-commit transactional pipeline (`src-tauri/src/securecrt/`).

## Compatibility Matrix

| Property / Feature | Status | Handling |
| --- | --- | --- |
| Session names | Supported | Imported and checked for case-insensitive duplicates |
| Nested folder hierarchy | Supported | Preserved in SQLite `folders` table |
| Hostnames & IP addresses | Supported | Validated and imported |
| Ports | Supported | Defaults to 23 (Telnet) / 22 (SSH2 metadata) |
| Protocol: Telnet | Supported | Usable with real async Telnet engine |
| Protocols: SSH2 / Serial / Local Shell / other | Preserved metadata only | Labeled unsupported; **never** silently converted to Telnet |
| Terminal type / emulation / encoding / description | Supported | Mapped and preserved |
| Username | Supported | Imported (password is **not** imported) |
| Encrypted/obfuscated passwords (`03:...`, `Password V2`, etc.) | Discarded | Never decrypted, stored, or logged; re-enter in Kordexa OS keyring |
| Login scripts & automation | Metadata only | Not executed; explicit warning shown |
| TACACS-related fields | Metadata only | Distinguished from protocol/auth; not invented or executed |
| Global / Security XML subtrees | Skipped | Never read or retained |
| Malformed XML / DOCTYPE | Rejected | Whole import fails safely without partial database writes |

## Verification Note

The real export test `securecrt::actual_export_tests::actual_securecrt_export_preview_is_safe_and_complete`
is present and marked `ignored` until the supplied export file is available in the test environment.

# Security

Please report a vulnerability privately rather than in a public issue: through
[a private advisory](https://github.com/meridian-de/agora/security/advisories/new) on
GitHub, or by mail to sachesi <xsachesi@pm.me>. Say what you found, how to reproduce it,
and which version you ran; a fix is worked out with you before anything is published.

Only the latest release gets fixes.

## What counts

Agora fetches remote metadata and media, inspects untrusted local package files, and
triggers privileged package operations through PackageKit and Flatpak. The parts where a
mistake matters most:

- Remote media and descriptor downloads, which must enforce HTTPS, reject private or
  loopback redirect targets, bound response sizes, and validate image content before
  passing files to `meridian-picture-loader`.
- Local file inspection and `appstream://` URI handling, which must reject malformed or
  oversized inputs and never let a crafted identifier escape `$HOME/.var/app/<app-id>`
  when deleting Flatpak user data.
- PackageKit and Flatpak authorization and removal flows, which must rely on system
  Polkit policies without bypassing privilege prompts, and must surface dependent package
  impacts accurately.
- External links rendered from AppStream descriptions or metadata, which must allow only
  `http://` and `https://` URLs.

A misclassified permission label, layout glitch, or AppStream parsing quirk is a bug;
please file it as an ordinary issue.

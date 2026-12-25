# Security

## Reporting a problem

Please don't open a public issue for a security problem. Use GitHub's private report instead:
the **Security** tab of [banada-downloads](https://github.com/thomasgraham18/banada-downloads/security),
then **Report a vulnerability**. Say what you found,
how to reproduce it and which version you used. You'll get an answer as soon as possible; this
is a one-person hobby project, so please allow a few days.

## Supported versions

Only the latest release of each app gets fixes: Banada (updates from its own site) and
[Banada Panel](https://github.com/thomasgraham18/banada-panel/releases). Both update themselves,
so most people are on the latest version.

## How the apps protect you

- App updates are signed (ed25519) and refused unless the signature, size and SHA-256 all match.
- Banada's pack lists are signed too, and every downloaded file is checked against the SHA-256
  in a signed list before anything is installed.
- The site sends data only, never instructions to run. Paths from a pack are checked so nothing
  is written outside the folders the pack names, and links are not followed.
- Signing in with Discord happens in your own browser, with a one-time code that only the Banada that
  asked can use (PKCE). The session it gives is encrypted on your PC, works on that PC only, and the
  site keeps nothing but its hash.
- Signing in with Plex (Movies & shows) also happens in your own browser. Banada never writes the Plex token
  down; the request server (Seerr) keeps it, as it does when you use its website, so signing out ends the session
  but does not take that token back. Remove it under "Authorized devices" in Plex if you want to. Seerr's session
  is encrypted on your PC, only ever sent to the one address built into the app, and no redirect is followed.
- The signing keys never leave the owner's PC and are not in this repository.

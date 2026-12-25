# Distributing and installing apps from any git address

**DESIGN, not built, no branch.** Nothing below exists in code. Every name, form and rule in the design part is a proposal, not approved, except the operator's word of 2026-12-25 that apps are distributed and installed from ANY git address (GitHub is only the example).

## What exists today

- **Packs and apps.** A pack is a `.c1f` file whose first lines may say `PACK <name> <version>` and `IMPORT <pack> <major>` (docs/c1f-layers.md). An app is a folder `<name>.c1f/` of packs with data, UI and help, and it is one layer (docs/c1f-layers.md). A layer can override only what it imports.
- **Loading.** The seat loads its apps from its apps folders at boot. Packs written at run time as `Pack:` entities load on the fly; they are not yet spread across VMs by capability.
- **Distribution.** The seat's packaging and install lanes distribute the WHOLE seat (the dist folder, the launcher, the Home Assistant component). There is no way to add one app from a source address.

## The design

1. **The unit is an app.** A repository is an app, or a folder in a repository is.
2. **A version is a git tag.** A semver tag matches the `PACK` version of the app's packs. A pin is a tag or a commit. An install clones that ref into the seat's apps folder.
3. **Dependencies are the `IMPORT` lines.** They resolve against the apps already installed. An import that no installed app provides is named in the install form, with its source. Where the source of a dependency comes from is an open question (below).
4. **The "+" window.** An Add window, like Add Peer, takes a source address (any git address) and a ref, and shows the form of point 5 before anything is installed.
5. **Trust.** A pack can write entities and run effects, and an app can bring UI. So:
   - the install form shows what the app `IMPORT`s and which classes and effects it declares BEFORE it loads;
   - a pin is required;
   - only a PERSON installs, never the model;
   - no secrets live in the repository;
   - an app that fails to load must not stop the seat, like a peer that fails to start.
6. **Peer cards and characters are apps too.** A peer card (a pack beside a peer's binary that describes its form, stages and reach) travels in the same flow. A character (the `Character:<name>` pack) could be an app.

## Open questions (none decided)

- A lock file, or the pin alone.
- Updates: pulling new tags, by hand or not.
- Signatures and verification of what is cloned.
- Private repositories and tokens (a token is never typed in chat).
- Offline install on a phone.
- How the layer order between two installed apps is chosen.
- Where the source of a dependency comes from.

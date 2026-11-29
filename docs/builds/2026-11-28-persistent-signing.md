# Persistent public signing groundwork

<!-- CodexAstraUlt: Record the implemented signing transition independently of
production key provisioning, public releases and the new on-device product plan. -->
The public title workflow previously generated and discarded a fresh signing
key per build. This change adds an explicit persistent-public profile, preserves
the independently verified authored-fixture restriction, pins the release APK's
actual certificate, and limits secret restoration to the trusted tag signing
step. Main diagnostics remain disposable and cannot pass publication checks.

The owner confirmed public code 19 is installed, and clarified the intended
product: one app opens, prepares/compiles and runs games on the Thor. The stable
application ID remains `org.droidds.title.t000400000d5d0006`; future catalog entries
will be independent of it. The current per-title prototype is not yet that app.
See [the architecture plan](../ON_DEVICE_NATIVE_APP_PLAN.md),
[signing procedure](../ANDROID_RELEASE_SIGNING.md) and
[full fresh-session handoff](../NEW_LOCAL_SESSION_HANDOFF.md).

## Validation

<!-- CodexAstraUlt: Keep pending integration explicit until real package signing
has run; test keys are never candidates for the owner's production identity. -->
Focused builder, release and key-provisioning tests pass. A temporary real
RSA-4096 creation/certificate/restore round trip passes. Full Python regression,
two-package signing continuity and independent bundle checks are pending in
this work record; no device was connected or game copied.

## Remaining release prerequisites

<!-- CodexAstraUlt: The checked-in null certificate deliberately prevents an
unprovisioned release from silently selecting an ephemeral or arbitrary signer. -->
The production key, owner backup, GitHub secrets and public fingerprint pin are
not provisioned. The cloud's secret-metadata request was denied; remote secret
state is unknown. The tracked null pin blocks tagged publication before expensive
setup. No version bump, new tag or new APK release is part of this groundwork.
The existing verified code 19 release remains unchanged.

Once local provisioning and its reviewed public pin are complete, prepare the
next version/code and run its release gates. The deleted code 19 diagnostic key
cannot be reconstructed from the APK. A first durable public build will need a
concrete transition from that signature; do not automatically uninstall either
public or private app. Following updates must retain key/package and increase
version code. Private Dark Moon and its inaccessible old signer remain separate.

# cos + WhatsApp on a Linux desktop (Waydroid)

cos runs Android apps through [Waydroid](https://waydro.id), which runs a full
Android system in a container. Each Android app opens in its own window.
cos's **WhatsApp** icon checks Waydroid is set up, installs WhatsApp's APK
from `~/Downloads` the first time, and opens it.

## What you need

- **Linux with a Wayland session.** Ubuntu 24.04+ or Fedora with GNOME or
  KDE uses Wayland by default. On X11, Waydroid needs a nested compositor
  such as `weston` or `cage`.
- **Intel or AMD graphics** for a smooth experience.
  - Waydroid doesn't support NVIDIA graphics cards: Android then draws in
    software (`ro.hardware.egl=swiftshader`), which is slow.
  - In a VM without a GPU it's also slow. We tried this on an Apple Silicon
    Mac.
- **Intel/AMD (x86_64) machines** run apps built only for ARM phones
  through a translation layer (libhoudini or libndk). The
  [waydroid_script](https://github.com/casualsnek/waydroid_script) project
  can install it. ARM machines don't need it.

## Set up (Ubuntu / Debian)

```sh
git clone https://github.com/dickhfchan/cos.git
cd cos
git checkout 6T
scripts/setup-linux-desktop.sh all
```

`all` runs three steps, which you can also run one at a time:

1. **`deps`** installs build tools, libraries and fonts. Install Rust from
   [rustup.rs](https://rustup.rs) if you don't have it.
2. **`waydroid`** adds Waydroid's apt repository, installs Waydroid and
   downloads Android (about 1 GB).
3. **`whatsapp`** downloads WhatsApp's official APK to
   `~/Downloads/WhatsApp.apk`.

Then start Android once and turn on one window per app:

```sh
waydroid session start &
waydroid prop set persist.waydroid.multi_windows true
```

## Run

```sh
cargo run --release --no-default-features --features camera
```

Leaving out the default features skips the Browser (Servo), which is a much
bigger build. Drop the flags to include it.

Tap **WhatsApp** in cos:

1. The first tap shows **Install**: cos installs `~/Downloads/WhatsApp.apk`
   into Android.
2. After that, it opens WhatsApp in its own window. Close it to return to
   cos.

To try WhatsApp without cos:

```sh
waydroid app install ~/Downloads/WhatsApp.apk
waydroid app launch com.whatsapp
```

## Notes

- **The "custom ROM installed" warning is expected.** WhatsApp shows it on
  Waydroid; tap **OK**.
- **Registering moves the account.** Registering a number moves that
  WhatsApp account to this Android and signs it out on your phone. Use a
  spare number, or link it as a second device instead.
- **Problems found in the VM test:**
  - **Container won't start.** A missing PulseAudio/PipeWire socket
    (`/run/user/<uid>/pulse/native`) stops the container. A normal desktop
    has one.
  - **Android shuts down about 40 s after starting.** Use 64-bit-only images
    on CPUs without 32-bit ARM support (Apple Silicon). `waydroid init`
    picks them by itself.
  - **`waydroid app install` says "session is stopped".** Run it as your
    user, in the same desktop session as `waydroid session start`, not with
    `sudo`.

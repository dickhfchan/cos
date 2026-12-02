# Running cos on a OnePlus 6T (postmarketOS)

These steps put cos on a OnePlus 6T (`oneplus-fajita`) running postmarketOS,
with working calls, SMS and 4G. The OnePlus 6 (`oneplus-enchilada`) works
the same way.

The plan:

1. Install postmarketOS with the Phosh interface. Phosh images come with
   the phone stack already set up: ModemManager, call audio routing
   (callaudiod) and PipeWire.
2. Check that calls and texts work in Phosh's own apps. This tests the
   phone and your SIM before cos is involved.
3. Install cos and run it as the phone's interface in place of Phosh.

> **Warning:** unlocking the bootloader and flashing **erase the phone**.
> Android is replaced. You can go back by flashing OnePlus's stock image
> with the MSM Download Tool.

## 1. Install postmarketOS

You need a Linux computer, or a Linux VM. pmbootstrap doesn't run on macOS.

1. **Enable OEM unlocking** on the phone. In Android, open Settings → About
   phone and tap *Build number* seven times. Then open Settings → System →
   Developer options and turn on *OEM unlocking*.
2. **Unlock the bootloader.** Power off, then hold Volume Up and Power to
   start fastboot. On the computer, run `fastboot oem unlock` and confirm on
   the phone.
3. **Build the image** with
   [pmbootstrap](https://wiki.postmarketos.org/wiki/Pmbootstrap):

   ```sh
   pmbootstrap init        # vendor: oneplus, device: fajita, UI: phosh
   pmbootstrap install
   ```

4. **Flash it.** Put the phone in fastboot, then run:

   ```sh
   pmbootstrap flasher flash_rootfs
   pmbootstrap flasher flash_kernel
   fastboot reboot
   ```

5. Set up Wi-Fi in Phosh.
6. **Test the phone.** Make a call (check you can hear each other), send and
   receive a text, and use mobile data with Wi-Fi off. If calls connect but
   there's no sound, or 4G doesn't register, sort that out first, on the
   [device page](https://wiki.postmarketos.org/wiki/OnePlus_6_(oneplus-enchilada))
   and in the postmarketOS chat. cos uses the same services, so it can't
   do better than Phosh does here.

## 2. Build cos

On a Mac (arm64, with [colima](https://github.com/abiosoft/colima)):

```sh
colima start --arch aarch64
scripts/build-pmos.sh
colima stop
```

The script builds an Alpine/musl aarch64 binary in a container and writes
it to `./cos-aarch64`.

## 3. Install cos on the phone

Connect the phone with USB. postmarketOS sets up USB networking, so the
phone is at `172.16.42.1`. Use the user name you chose in `pmbootstrap
init`:

```sh
scp cos-aarch64 user@172.16.42.1:/tmp/cos
ssh user@172.16.42.1
sudo install -m755 /tmp/cos /usr/local/bin/cos
sudo apk add cage font-inter font-noto font-noto-emoji
```

`cage` is a minimal Wayland compositor that runs one app full screen; it's
what cos runs inside. The fonts are for the icons and text: cos falls back
from SF Pro to Inter and Noto.

### Try it inside Phosh

cos runs as an ordinary app first. From an SSH session on the phone:

```sh
WAYLAND_DISPLAY=wayland-0 XDG_RUNTIME_DIR=/run/user/$(id -u) cos
```

### Stop Phosh's phone apps

Phosh's Calls app (`gnome-calls`) and Chatty also answer calls and pick up
texts. Stop them starting so cos gets them:

```sh
mkdir -p ~/.config/autostart
for f in org.gnome.Calls sm.puri.Chatty; do
    printf '[Desktop Entry]\nType=Application\nName=%s\nHidden=true\n' "$f" > ~/.config/autostart/$f.desktop
done
```

### Make cos the interface

Add a session that runs cos under cage, and make it the default:

```sh
sudo tee /usr/share/wayland-sessions/cos.desktop >/dev/null <<'X'
[Desktop Entry]
Name=cos
Exec=cage -s -- /usr/local/bin/cos
Type=Application
X
sudo tinydm-set-session -f -s /usr/share/wayland-sessions/cos.desktop
sudo reboot
```

To go back to Phosh:

```sh
sudo tinydm-set-session -f -s /usr/share/wayland-sessions/phosh.desktop
```

## What cos uses on the phone

| Feature | Service | Notes |
|---|---|---|
| Carrier, signal bars, 4G/5G | ModemManager | Checked every 3 s |
| Calls: dial, answer, decline, hang up | ModemManager `Voice` / `Call` | Incoming calls ring over everything, including the lock screen |
| Earpiece, speaker, mute | callaudiod | |
| SMS: send and receive | ModemManager `Messaging` | Received texts are moved into `~/.config/cos-mobile/messages.tsv`, then deleted from the modem |
| Airplane mode | ModemManager `Enable` | |
| Battery | `/sys/class/power_supply` | |

Not done yet:

- The mobile data switch (needs NetworkManager).
- MMS.
- Ringtones and vibration.
- Unlocking the SIM PIN.

If no modem is found, as on macOS or a desktop PC, cos uses a simulated
one. Set `COS_MODEM=sim` to force it. `COS_SIM_INCOMING=+15550101` makes
the simulated modem ring a few seconds after start.

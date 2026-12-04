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
   [pmbootstrap](https://wiki.postmarketos.org/wiki/Pmbootstrap). We used
   pmbootstrap 3.13 and the v26.06 release (Alpine 3.24):

   ```sh
   pmbootstrap init        # vendor: oneplus, device: fajita, UI: phosh, channel: v26.06
   pmbootstrap install
   ```

4. **Update the phone's firmware to OxygenOS 11.** The mainline kernel
   needs the OxygenOS 11 modem, DSP and Bluetooth firmware. With older
   firmware the phone stops at the boot logo.
   - Download the OxygenOS 11.1.2.2 full OTA for the 6T and extract
     `payload.bin` with
     [payload-dumper-go](https://github.com/ssut/payload-dumper-go).
   - In fastboot, flash each firmware image to **both slots by name**.
     `--slot=all` fails for these partitions. Do this for `aop`,
     `bluetooth`, `cmnlib`, `cmnlib64`, `devcfg`, `dsp`, `fw_4j1ed`,
     `fw_4u1ea`, `hyp`, `keymaster`, `LOGO`, `modem`, `oem_stanvbk`,
     `qupfw`, `storsec`, `tz` and `xbl_config`. For example:

     ```sh
     fastboot flash modem_a modem.img
     fastboot flash modem_b modem.img
     ```

   - The bootloader itself (`xbl`, `abl`) is on critical partitions,
     which stay locked unless you run `fastboot flashing unlock_critical`.
     We didn't need to update them.

5. **Flash postmarketOS.** Put the phone in fastboot, then run:

   ```sh
   pmbootstrap flasher flash_rootfs
   pmbootstrap flasher flash_kernel
   fastboot erase dtbo_b   # the slot you boot from; check with: fastboot getvar current-slot
   fastboot reboot
   ```

   **Erasing `dtbo` matters.** Otherwise the bootloader merges Android's
   device-tree overlay into the mainline kernel's, and the phone shows
   the OnePlus logo and drops back to fastboot.

6. **Turn on mobile data.** postmarketOS registers on the network (the
   `ims` connection you may see is only for voice over 4G) but doesn't
   create an internet connection. Add one with your carrier's APN, here
   China Unicom's `3gnet`:

   ```sh
   sudo nmcli c add type gsm ifname "*" con-name "Mobile data" apn 3gnet connection.autoconnect yes
   sudo nmcli c up "Mobile data"
   ```

   Set up Wi-Fi in Phosh's Settings as well, if you like.
7. **Test the phone.** Make a call (check you can hear each other), send and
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
```

The script builds an Alpine/musl aarch64 binary in a container and writes
it to `./cos-aarch64`. The first run installs the build tools and saves
them in the `cos-pmos-builder` image, so later builds take a few minutes.

The Browser's engine (Servo) is left out by default. `BROWSER=1
scripts/build-pmos.sh` includes it: it builds in its own container, takes
much longer, and writes `./cos-aarch64-browser`.

## 3. Install cos on the phone

Connect the phone with USB. postmarketOS sets up USB networking, so the
phone is at `172.16.42.1`. Use the user name you chose in `pmbootstrap
init`. Copy the binary into `pmos/` and run its installer on the phone:

```sh
cp cos-aarch64 pmos/cos
scp -r pmos user@172.16.42.1:/tmp/pmos
ssh user@172.16.42.1 sudo /tmp/pmos/install.sh
```

This installs:

- `/usr/local/bin/cos`.
- `cos-session`: a login session that runs cos full screen in phoc, which
  is Phosh's compositor without the Phosh interface. It also starts
  PulseAudio for call audio and the on-screen keyboard.
- The phoc settings, which scale the 6T's 1080x2340 screen by 2.75, to
  about 393x851 points.
- `cos.desktop`, which puts cos on the login screen.

Fonts: cos falls back from SF Pro to Inter and Noto. Install them with
`sudo apk add font-inter font-noto font-noto-emoji`.

### Try it inside Phosh

cos can run as an ordinary app first. Stop Phosh's Calls and Chatty, which
also answer calls and pick up texts, then start cos from an SSH session:

```sh
pkill -x gnome-calls; pkill -x chatty
WAYLAND_DISPLAY=wayland-0 XDG_RUNTIME_DIR=/run/user/$(id -u) /usr/local/bin/cos
```

### Make cos the interface

1. In Phosh, open the top panel, tap the power icon, then **Log Out**.
2. On the login screen, open the session menu and pick **cos**.
3. Enter your PIN.

The login screen remembers the choice. Pick **Phosh** there to go back.
Calls and Chatty only start in the Phosh session.

In the cos session:

- If cos crashes, it restarts, up to 5 times a minute. The last crash's
  log is in `/run/user/<uid>/cos-crash.log`; the current log is
  `cos.log` next to it.
- A short press of the power button does nothing: postmarketOS ignores it,
  and cos doesn't lock or blank the screen yet. Holding it powers off.
- To update cos, install the new binary and stop the running one. The
  session starts the new one:

  ```sh
  sudo install -m755 /tmp/cos /usr/local/bin/cos
  pkill -f '^/usr/local/bin/cos$'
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
| Wi-Fi, WPA-Enterprise, mobile data | NetworkManager (`nmcli`) | Settings › Wi-Fi joins networks; Control Centre's green tile is mobile data |
| Camera | libcamera through GStreamer (PipeWire in the session) | `gstreamer-tools` and `libcamera-gstreamer`; colours need libcamera tuning for these sensors |
| Date & Time, time zone | systemd's timedated | A polkit rule (`pmos/50-cos-timedate.rules`) lets the phone's user change them; the default zone is Singapore |

Not done yet:

- Locking and blanking the screen with the power button.
- MMS.
- Ringtones and vibration.
- Unlocking the SIM PIN.

If no modem is found, as on macOS or a desktop PC, cos uses a simulated
one. Set `COS_MODEM=sim` to force it. `COS_SIM_INCOMING=+15550101` makes
the simulated modem ring a few seconds after start.

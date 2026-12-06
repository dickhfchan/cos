# COSMIC Mobile (`cos`)

> **Branch `ios-style`:** the look and feel follows iOS. That means
> superellipse app icons, home-screen widgets, an App Library page, a frosted
> dock with a Search pill, and a camera-pill status bar. It also has a
> lock screen with flashlight and camera buttons, a separate Notification
> Centre (pull down top-left) and Control Center (pull down top-right) with
> pill sliders, and apps that zoom out of their icons. Other changes: a
> stacked app switcher, an interactive edge-swipe back, an action sheet,
> inset grouped Settings with switches and a segmented control, and an
> iOS-style Calculator and Stopwatch. Animations use springs and text is
> set in Helvetica Neue when it's installed. All icons and art are
> original drawings. `main` keeps the COSMIC look.

A phone-shaped, multi-touch shell built on **libcosmic** — the same Rust
toolkit (on top of iced) that System76's COSMIC desktop uses — reshaped for a
390×844 portrait screen.

```sh
cargo run            # first build fetches libcosmic and takes a few minutes
cargo test           # gesture recognizer tests
```

## Gestures

| Gesture | Where | Does |
|---|---|---|
| Swipe up | lock screen | unlock |
| Pull down from top-right edge | anywhere | Control Center |
| Pull down from top-left / middle edge | anywhere | Notification Centre (follows your finger) |
| Swipe up from bottom edge | in an app | go home; **pause** mid-swipe → app switcher |
| Swipe up from bottom edge | home | app switcher |
| Swipe in from left/right edge | in an app | back (the app slides with your finger) |
| Swipe left/right | home | change page |
| Swipe down | home | Notification Centre |
| Pinch in | home | app switcher |
| Three-finger swipe left/right | home / app | switch apps |
| Touch and hold | home | home-screen action sheet |
| Swipe card left/right, up, or tap it | switcher | scroll, close, or open |
| Pinch / rotate / drag / double-tap | Photos | zoom, rotate, pan, reset |
| Anything | Touch Lab | draws every finger, names the recognized gesture |

## Browser (Servo)

The **Browser** app (in the dock) embeds [Servo](https://servo.org), the Rust
web engine, from the `servo` crate. Its mobile UI follows Safari: a bottom
address bar with lock and host, a load-progress line, and a back / forward /
bookmarks toolbar. A favourites start page is shown when no page is open.

- Servo renders offscreen into a software GL context. Each new frame is read
  back and shown in the libcosmic UI as horizontal strips under 2 MiB, so
  iced uploads them in the same frame instead of on a worker thread (which
  left the page blank between frames).
- It identifies as a mobile browser (Servo's Android user agent) and honours
  `<meta name="viewport">`, so sites serve their phone layout.
- Input is real multi-touch. The page's finger set (from a touchscreen, or
  mouse-emulated with Option / Ctrl) is sent to Servo as touch events. Servo
  does the scrolling, fling, pinch zoom and tap-to-click itself, and pages
  receive `touchstart`/`touchmove`. Trackpad scrolling and keyboard input for
  page text fields are forwarded too.
- **Tabs:** the toolbar's tab button (it shows the count) opens a tab
  overview: a grid of live page thumbnails (swipe one left, or tap its
  close button, to close it; it fades as it goes and the other cards
  slide into place), **+** for a
  new tab (which starts in the address bar), and **Done**. Links that open
  a new window (`target=_blank`, `window.open`) open in a new tab. Every
  tab is its own Servo WebView on one shared rendering context; only the
  active one is shown, and background tabs are rendered for their
  thumbnails while the overview is open.
- Pulling the tab overview down (from the top of its grid) closes it and
  returns to the current tab.
- Swiping in from the left edge goes back in history (or closes the tab
  overview). At the start page it
  goes home like any app.
- Type a URL, a bare domain (`servo.org`), or search terms (DuckDuckGo HTML).
- Servo is a big dependency: the first build compiles SpiderMonkey and
  WebRender and takes a while. Build without it using
  `cargo run --no-default-features`; the Browser then explains how to enable
  it.

## Phone, Contacts, Messages and Calendar

Phone and Messages sit in the dock, as on iOS; Contacts and Calendar are on
the home screen.

- **Phone:** Favourites, Recents, Contacts and Keypad tabs. The keypad
  shows the matching contact as you dial. Calls go through the modem (see
  below): the call screen shows calling… then the call's duration, with
  mute / keypad / speaker / end. Incoming calls ring over everything,
  including the lock screen, with Decline and Accept. Unanswered calls are
  logged as missed and posted as a notification.
- **Contacts:** an A–Z list with search, contact cards with message, call
  and favourite buttons, and adding and deleting contacts.
- **Messages:** conversations with bubbles and timestamps, and composing to
  a contact or number. Texts are sent and received as SMS through the
  modem. Incoming texts are posted as notifications and counted on the
  icon's badge.
- **Calendar:** a month grid with dots on days with events, an agenda for
  the selected day, adding events (type a time like `14:30` or `2pm`, or
  leave it empty for all-day) and deleting them. The home-screen Calendar
  widget shows today's next events and opens the app.
- Data is saved in `~/.config/cos-mobile/` (`contacts.tsv`, `calls.tsv`,
  `messages.tsv`, `events.tsv`). On first run they start with a few
  fictional examples (555-01xx numbers).

### The modem

`src/modem.rs` drives the cellular modem. It shows the signal bars, and
the network type (4G/5G) when Wi-Fi is off. It also places and answers
calls, sends and receives SMS, and powers the radio down in Airplane mode.

- **On Linux:** it uses ModemManager over D-Bus, and callaudiod for the
  earpiece, speaker and mute.
- **Elsewhere:** on macOS, or with no modem, a simulated modem stands in.
  Outgoing calls connect after two seconds, and
  `COS_SIM_INCOMING=<number>` rings once shortly after start.
  `COS_MODEM=sim` forces it.

See [docs/postmarketos.md](docs/postmarketos.md) for running cos on a
OnePlus 6/6T with postmarketOS.

### WhatsApp (Android, via Waydroid)

The WhatsApp icon runs the real Android WhatsApp through
[Waydroid](https://waydro.id) on Linux (`src/android.rs`):

- **Not installed yet:** it installs WhatsApp's APK from `~/Downloads`.
- **Installed:** it opens WhatsApp in its own window.
- **No Waydroid (e.g. macOS):** it explains what's needed.

See [docs/waydroid-desktop.md](docs/waydroid-desktop.md) to set up a Linux
desktop, or [docs/postmarketos.md](docs/postmarketos.md) for the phone.

## Mail

An email client over IMAP (reading) and SMTP (sending), in `src/mail.rs`.

- **Accounts:** Gmail, iCloud Mail, Yahoo Mail and Outlook are preset. **Other**
  takes any provider's IMAP server (TLS, port 993) and SMTP server (TLS on
  465, or STARTTLS on 587).
- **Gmail, iCloud and Yahoo need an app password,** not the account
  password. For Gmail, turn on 2-Step Verification, then make one at
  myaccount.google.com/apppasswords.
- **Inbox:** the newest 50 messages, with unread dots and previews. Open,
  reply, write and delete. Deleting moves Gmail messages to the Bin.
- **HTML mail** is shown as text (`src/html_text.rs`): paragraphs,
  headings, bullets and table rows keep their shape, links show their
  site after the text, e.g. "Get API key (c.gle/…)", and images their
  description. No images are loaded, so tracking pixels don't report that
  you opened the email. HTML sent labelled as plain text is caught too.
  Plain-text mail has its soft-wrapped lines joined and its long links
  shortened the same way.
- **New mail** is checked every 3 minutes. It posts a notification and
  badges the icon. Only new messages are downloaded; for the rest, only
  their read state is checked.
- **Outlook** (Outlook.com, Hotmail, Live) signs in with Microsoft instead
  of a password: Mail shows a code, you enter it at microsoft.com/link on any
  device, and Mail keeps the refresh token Microsoft gives it. IMAP and SMTP
  then use XOAUTH2. Deleting moves Outlook messages to Deleted Items.
- **Not yet:** other folders, attachments (listed by name only) and Google
  sign-in (OAuth).
- The account is saved in `~/.config/cos-mobile/mail-account`, readable
  only by you. The password, or Outlook's refresh token, is stored there in
  plain text.
- `cargo test -- --ignored gmail` checks the connection to Gmail's servers
  with a made-up account; `cargo test -- --ignored outlook` checks the
  XOAUTH2 exchange with Outlook's IMAP server using a made-up token.

### Outlook: the Microsoft app ID

Microsoft only signs in apps it knows, so Outlook needs a (free) app
registration of your own:

1. In the Microsoft Entra admin center (entra.microsoft.com), open
   **App registrations › New registration**. Name it e.g. "cos Mail". Under
   supported account types, choose one that includes **personal Microsoft
   accounts**. No redirect URI is needed.
2. In the new app's **Authentication** page, turn on **Allow public client
   flows** and save.
3. Copy the **Application (client) ID** from its Overview page, then either
   build with `COS_OUTLOOK_CLIENT_ID=<id> cargo build`, or put the ID on the
   phone in `~/.config/cos-mobile/outlook-client-id` (the file wins).

Mail asks for `IMAP.AccessAsUser.All`, `SMTP.Send` and `offline_access` when
you sign in; Microsoft shows them on its consent page.

## Music, Weather, Camera, Notes and Reminders

- **Music** plays mp3, m4a/AAC, FLAC, Ogg and WAV files from `~/Music`
  (rodio + Symphonia), plus three short pieces synthesized in code so
  there's always something to play. Library list, mini player, a
  now-playing screen with seek bar, and auto-advance. Control Center's
  now-playing module and volume slider control the same player.
- **Weather** shows live conditions, the next 24 hours and 10 days from
  [Open-Meteo](https://open-meteo.com) (no API key). It starts with
  London, New York and Tokyo; search to add cities, remove them from the
  list. It never uses your location. Cities are saved in
  `~/.config/cos-mobile/weather.tsv`.
- **Camera** shows a live viewfinder from the computer's camera (nokhwa:
  AVFoundation on macOS, V4L2 on Linux) and saves photos as PNG to
  `~/Pictures/cos-mobile/`; tap the thumbnail to open the last one in
  Photos. macOS asks for camera permission the first time. It's the
  `camera` cargo feature (on by default).
- **Notes**: plain-text notes with search and a multi-line editor; each
  note is saved as a text file in `~/.config/cos-mobile/notes/` as you
  type. The first line is the title.
- **Reminders**: a checklist with due days (end a reminder with "today"
  or "tomorrow"), show/clear completed; saved in
  `~/.config/cos-mobile/reminders.tsv`.

With more apps than fit under the widgets, the home screen gains a second
page of icons before the App Library.

## Editing the home screen

Touch and hold an app (or empty space) and the icons jiggle, as on iOS.
Drag an app to move it; the others make room, and holding it at a screen
edge moves to the next page; drag apps into the dock (up to four) or out
of it onto the home screen. Tap an app's "−" to remove it (reinstall it
from the App Store), Wallpaper (top left) to change the wallpaper, and
Done, empty space or a swipe up to finish. The order and the dock are
saved with the installed apps.

## Stocks

A watchlist of live quotes from Yahoo Finance's public chart endpoint (no
account or key; quotes may be delayed): each row has a 1-day sparkline,
the price and a green/red change pill (tap it to switch between % and
price change). A stock's page charts 1D–5Y with its change over the period,
and shows open, high, low, previous close, 52-week range and volume.
Search by name or symbol to add stocks; the watchlist is saved in
`~/.config/cos-mobile/stocks.tsv`. Quotes refresh every minute while the
app is open.

## Notifications and badges

Notifications belong to an app and show their age ("now", "5m ago"). A
banner slides in when one arrives (not under Do Not Disturb, which still
keeps it in Notification Centre); they collect in Notification Centre and
on the lock screen, and tapping one opens its app. Calendar events notify
when they start (all-day events at 9:00) and reminders due today notify at
9:00; sent ones are remembered in `~/.config/cos-mobile/notified`.

App icons carry iOS-style red badges: Phone counts missed calls not yet
seen in Recents, Messages counts unread messages (unread conversations
also get a blue dot) and Reminders counts what's due today or overdue.
What you've seen is kept in `~/.config/cos-mobile/seen`.

## Settings

Laid out like iOS 26 Settings: a profile card, grouped rows showing their
current values (Wi-Fi, Bluetooth, the computer's real battery level),
subpages with a round back button (General ▸ About / Software Update /
Storage with real disk usage, Accessibility, Appearance, Display &
Brightness with the phone/desktop layout, Search, Wallpaper, Focus, Apps)
and a floating search bar that finds any setting. Settings ▸ Search chooses
what home screen Search shows. The chosen wallpaper is saved in
`~/.config/cos-mobile/wallpaper`.

## Search

Tap **Search** above the dock to search the phone, as in iOS Spotlight:
apps, contacts (by name or number), notes and open reminders appear as
you type, with a web search that opens in the Browser. Return opens the
top app; Cancel, Back or a swipe up from the bottom edge closes it.

## App Store

The **App Store** app (home screen) installs and removes apps, in the iOS
style: Today stories, an Apps list, Search, app pages, and GET → progress
ring → OPEN buttons.

- **Web apps** (Wikipedia, Hacker News, Lobsters, Servo Blog, MDN, Rust
  Docs, OpenStreetMap, Weather) get their own icon and open their site in
  the Browser, switching to their tab if it's already open.
- **Optional built-in apps** (Photos, Touch Lab, Calculator, Clock,
  Contacts, Calendar, Music, Weather, Camera, Notes, Reminders) can be
  removed from their app page and reinstalled.
  The dock apps, Files, Terminal and the App Store stay.
- Installed apps go on the home screen (three rows under the widgets, then
  further pages), in the App Library (a Web Apps folder and Recently
  Added) and in the desktop launcher. The list is saved in
  `~/.config/cos-mobile/apps`.
- Nothing is downloaded, so installing is a short animation.

## Phone ⇄ desktop (convergence)

The same session switches between the phone layout and a COSMIC-style desktop
layout. The desktop has a top panel, auto-tiled app windows, a dock, an
Applications launcher and a quick-settings popover. Running apps and their
state carry over in both directions.

- **Auto** (default): the shell polls which display its window is on. Moving
  the window to a *different* display than it started on counts as plugging in
  an external screen: it maximizes into the desktop layout. Moving it back
  undocks to phone size. A window resized to at least 900×560 also uses the
  desktop layout.
- **Phone / Desktop**: force one layout. Set it in Settings → Layout, with the
  *Desktop mode* quick-settings tile, or at launch with
  `COS_LAYOUT=desktop cargo run`.
- Desktop touch: three-finger swipe ←→ moves focus between windows, ↑ opens
  the launcher, ↓ closes it. Everything else goes to the windows.

## Without a touchscreen (macOS etc.)

The mouse is one finger. Modifier keys add simulated fingers, as in a phone
simulator. Ghost dots show where they'll land:

- **Option + drag**: two fingers mirrored around the centre (pinch / rotate)
- **Option + Shift + drag**: two fingers side by side (two-finger pan)
- **Ctrl or Cmd + drag**: three fingers (three-finger swipe)

Real touch events (`Event::Touch`, e.g. on a Linux touchscreen) are handled
natively with per-finger ids.

## Layout

| File | What |
|---|---|
| `src/gesture.rs` | Framework-independent recognizer: tap/double-tap, long-press, edge swipe, n-finger pan, pinch/rotate (unit-tested) |
| `src/touch.rs` | `TouchSurface` widget: feeds iced touch/mouse events to the recognizer, claims sequences (cancelling child buttons) and draws touch indicators |
| `src/widgets.rs` | `Transform` (offset/scale a subtree: page swipe, shrinking app card, live switcher thumbnails), `Sketch`, `Photo` |
| `src/shell.rs` | `cosmic::Application`: state, animations, gesture → shell routing |
| `src/desktop.rs` | Desktop layout: panel, tiled windows, dock, launcher, quick-settings popover |
| `src/browser.rs` | Servo engine bridge: offscreen rendering and readback, touch/wheel/keyboard → Servo input, navigation, address-bar parsing |
| `src/browser_app.rs` | The Browser app's mobile UI and its messages |
| `src/pim.rs` | Contacts, calls, messages and events: storage, state and updates |
| `src/modem.rs` | The cellular modem: ModemManager/callaudiod over D-Bus on Linux, a simulated modem elsewhere; status, calls, SMS |
| `src/mail.rs` | Mail: IMAP inbox, reading, replying and sending over SMTP |
| `src/android.rs` | Android apps through Waydroid: WhatsApp (install the APK, launch) |
| `src/pim_view.rs` | The Phone, Contacts, Messages and Calendar screens |
| `src/music.rs` | Music: library scan, synthesized tracks, rodio playback, views |
| `src/weather.rs` | Weather: Open-Meteo forecasts and city search, views |
| `src/camera.rs` | Camera: capture thread, viewfinder crop, PNG writer, views |
| `src/notes.rs` | Notes: storage and editor |
| `src/reminders.rs` | Reminders: storage and checklist |
| `src/home_edit.rs` | Editing the home screen: pick up, drag and drop, move between pages, remove |
| `src/stocks.rs` | Stocks: watchlist, quotes and charts from Yahoo Finance, symbol search |
| `src/notify.rs` | Notifications (app, time, banner, tap to open), event and reminder alerts, icon badges |
| `src/settings.rs` | Settings: root list, subpages, settings search, battery and storage readouts |
| `src/search.rs` | Home screen Search: matching apps, contacts, notes, reminders and a web search |
| `src/store.rs` | The App Store: catalog, install/remove (saved to `~/.config/cos-mobile/apps`), Today / Apps / Search / app pages |
| `src/view.rs` | Lock screen, home pages + dock, app layer, switcher, quick settings panel, options sheet |
| `src/apps.rs` | Built-in apps: Settings (live COSMIC theme + accent), Touch Lab, Photos, Files, Terminal, Calculator, Clock |
| `src/ios.rs` | iOS-style design layer: system palette, type, switch, segmented control, inset grouped lists, nav bar |
| `src/icons.rs` | Inline SVG icons, so no system icon theme is needed |

Debug and launch options (environment variables):

- `COS_SCREEN=lock|home|library|control|notifications|switcher|sheet|search[:<query>]|settings:<page>|stocks:<SYMBOL>[:<range 0-5>]|app:<name>`
  opens a screen directly (e.g. `app:store`).
- `COS_URL=servo.org` loads a page in the Browser at startup; separate
  several with `|` to open them as tabs. `COS_TABS=1` starts in the tab
  overview.
- `COS_SHOT=/tmp/shot.png` (with `COS_SHOT_DELAY=secs`) saves the app's own
  rendering, even when the display is asleep.
- `COS_DUMP_FRAME=/tmp/frame.png` saves each Servo frame.

libcosmic is pinned to a specific git revision in `Cargo.toml`.

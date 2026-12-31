# Changelog

All notable changes to this project are documented here.
Notes of what is coming go under `## [Unreleased]`; `scripts/release.sh X.Y.Z` turns them into the section of a release.
The project used `0.0.x` numbers until the first usable release (`0.1.0`); from then on the phone app and the
Windows app share one version number.

## [Unreleased]

### Added
- Phone: a notice when Android leaves the microphone silent (the PC connected while the app was in the background); a tap opens the app and gives it back.
- Update channel, on the phone and on the PC: the releases (Stable) or the newest test build (Nightly).
- USB (through the phone's USB tethering) and Bluetooth connections, besides Wi-Fi. A PC on the cable or bonded over Bluetooth shows up in the app to pair, with no code; the QR code works over any of them too.
- Phone: the color styles of the PC (tonal, vibrant, expressive, neutral, mono), a home screen widget, and buttons in Settings to add it and the quick menu button.
- Phone: a long press on "Ready for the PC" opens its options.
- Phone: everything the PC's advanced audio page has: equalizer with a curve you can drag (up to 8 bands), gate and compressor details, ready-made and saved settings. Needs the PC program of this version too.

### Fixed
- Phone: the notification no longer pops up over the screen; "Ready for the PC" starts waiting again when the app is opened; saturation no longer stops short in the color picker.

### Changed
- Phone: the small menus look like the one of the split button, every switch shows a check, pages slide and follow the back gesture.
- Phone: tapping a newer version downloads it, checks it and installs it, without going through the browser. Android asks to allow it the first time.
- Windows installer: updating no longer asks about the stronger noise removal when it is already installed; it is kept and updated.

## [0.1.0] - 2026-12-19

First stable release. Material Mic turns an Android phone into a wireless microphone for Windows, over Wi-Fi.

### Highlights
- Pair once with a QR code (or "Find my PC"): no IP addresses; the phone and the PC find each other by themselves.
- Audio is encrypted between the two. No server, no cloud, no account.
- Light: the Windows app is one native `.exe` of about 4 MB, with no web view.
- Equalizer, compressor, noise gate and noise removal with ready-made voices and presets of your own; the phone and the
  PC show the same controls. An experimental stronger noise removal can be added at any time.
- Mute from the phone, the tray or a global shortcut; listen to yourself; start with Windows; light and dark themes and
  five color styles; Portuguese and English.
- "Ready for the PC": the phone waits in the background so the PC can connect without opening the app.
- Installer with updates, and both apps tell you when a new version is out.

### Windows
- A release candidate (`0.1.0-rc7`) is now older than the release with the same number (`0.1.0`): the installer calls it
  an update and the app offers it (before, they were taken for the same version).

### Android
- The same for the phone: the update notice reaches someone on a release candidate.
- "Quieter notice" now takes effect the moment it is switched in Settings (before, the waiting notice moved to the
  quiet channel only after going back to the home screen).

### Website
- The download numbers no longer lose anything: instead of adding up GitHub's counters (which dropped when an old
  version was deleted, or a file was rebuilt), a ledger remembers each file's counter and adds only what grew, so the
  totals only go up. They are counted every hour (before, four times a day), and the numbers page says that GitHub's
  counters also include antivirus robots.
- The numbers page is simpler: a total, Windows and Android, and a chart of the new downloads of each day (whole
  numbers on the side; the old lines hid one another and the side labels were rounded wrong). The test builds are
  one small line under it.

## [0.1.0-rc7] - 2026-12-08

### Windows
- A phone that was removed no longer stays in the list on the first screen: when the time to undo ended in a frame that only draws, the order to forget it was lost, so it was hidden in the list of phones but kept in the file.
- The equalizer: a node you press near no longer jumps to the mouse (it keeps its place under it), and a band made by pressing the graph follows the mouse at once instead of waiting for the answer and jumping to catch up. Gains move in steps of 0.1 dB (they were 0.5 dB). The dot in the color picker also keeps its place when you press it.
- The Expressive style now follows the accent (the main color is the accent, richer) and uses color over much more of the window: the surfaces and cards are clearly tinted, and the soft fills (buttons, pills, back button) lean to the next hue (pink on the purple, cyan on green, yellow on orange). The "Expressive" of Google's own color library turns the seed 240 degrees away; here it keeps the accent on purpose.

### Android
- The phone's vibrations (taps, switches, the equalizer) never worked: the app had not asked Android for the vibration permission, so every vibration was refused. It does now.
- New choice "Quieter notice" under "Ready for the PC" (off by default, so nothing changes until you turn it on): the
  waiting notice goes down to the silent section and shows no icon in the status bar.
- The status bar icon of the waiting notice is now the Material Mic phone-in-its-stand as an outline with a dot (the
  live notice has the same logo filled), instead of a generic radio-waves icon.
- Turning on "Ready for the PC" asks once, in the system dialog, to let the app run without battery limits, because makers like Samsung end waiting apps in the background otherwise.

## [0.1.0-rc6] - 2026-12-06

### Windows
- The mouse's side buttons walk through the app: back closes what is open or goes up a screen (a detail page
  to the audio screen, that to the first one), forward goes down again.
- The logo in the top left corner takes you to the first screen.
- Taking a device off the list now folds its row away while the ones under it slide up (before, they jumped);
  the "Undo" notice ends sooner (3.5 s instead of 6 s), and a device taken off no longer shows up again for a
  moment when the notice ends.
- The noise cleaning tile on the audio screen turns the suppressor on and off (by its button or by pressing the
  tile), the same switch as on the first screen.
- Going into a page no longer blinks: the old screen stays under the new one while that fades in.
- The "Presets" button of the audio screen is as tall as the on/off button beside it.
- New "Color style" in Appearance (as in Material You): Tonal (the usual), Vibrant, Expressive, Neutral and
  Mono, each shown as a small preview of how it paints the app. The audio tiles' colors follow it.
- The "tray icon when muted" choice moved from Appearance to System, so the Appearance page fits.
- The equalizer's curve on the audio screen is wider than tall (it looked stretched up and down), and its
  card is a little wider than the effects.
- The four audio tiles stay closer to the accent (a blue-violet, a pink, an orchid and the main one) instead of spreading over the whole color wheel, like the banner. The pictures on the site and the README were made again.

### Website
- The download numbers count only what a person downloads to install (the Windows installer and the Android
  app), not the files the apps fetch by themselves.
  The downloads badge of the README shows the same total.
- The hidden numbers page also shows the nightly test build's downloads (apart, dashed in the chart).
- On a phone the site puts the download for your own device first and in strong colour (Android on Android, Windows on a PC); the other one steps back to a smaller, quieter button, in the top buttons and in the download cards. On a phone the top buttons are full width.
- Tapping no longer flashes blue, and nothing stays "hovered" after you lift your finger (buttons, cards, the numbers link).
- The shapes at the end of the page stay on one line on narrow screens (they get smaller instead of wrapping), and the footer text and links line up.
- In the footer only the name AndrewMB is a link (to yoursit.ee/andrewmb), in every language.
- Taps answer gently: only the shape behind a card, step or tile gives a quick turn (the card itself does not move), the shapes at the end turn, and phones with a vibration motor give a short buzz. The little phone on the first screen works: tap the orb or "Mute" to mute, tap the other buttons to switch them, drag the volume bar (0 to 300%).
- Download cards: the card of your device has a ring and the strong button; both buttons are as wide as the card and line up at the bottom, and the links are centred. On a phone the other platform is a short card (no list), so the page is about 1500 px shorter.
- On phones the sections have less empty space, the cards use the whole width, the three-step picture is a short column, and each step has its number beside the title.

## [0.1.0-rc5] - 2026-12-06

### Windows
- Fixed a build error (copying text from a field) that stopped the Windows app of 0.1.0-rc4 from being built.

## [0.1.0-rc4] - 2026-12-06

### Windows
- Settings you save (presets) now keep the noise-removal strength too, not only the equalizer, gate and
  compressor. Old saved ones without it still load.
- Saving a setting asks for its name (free text, up to 32 characters, shown exactly as typed) instead of
  "My setting N". The pencil renames it later.
- A saved setting can be updated with the new **Update** icon in its row (it keeps the name).
- A saved setting also keeps the strong noise-removal engine, when this version has it (the light version leaves
  it as it is).
- The icon that overwrites a saved setting now says "Overwrite with the current setting".
- Text fields: Ctrl+A, Ctrl+C, Ctrl+X, Ctrl+V, Shift with the arrows, Ctrl with the arrows or Backspace/Delete (by
  word), Home and End, and a click puts the cursor where it lands (dragging selects).
- Keyboard: the arrow keys move the focus toward the nearest control in that direction (Tab still works; Enter or
  Space activates).
- The list of phones shows when each one connected last and how many times.
- The audio treatment is one page now (no Simple/Advanced switch): an arrow beside Equalizer, Silence pauses,
  Level the volume and Noise removal opens the page with more of that setting; the back arrow returns to the main
  screen of the treatment.
- "All phones" lines up with the text under it.
- Going into a setting's page (and back) is animated: the old screen slides and fades away, the new one comes
  in from the other side.
- The audio screen's four effects (cut lows, silence pauses, even out volume, noise cleaning) are now four
  colored tiles with different corners: a round button turns each on, an arrow opens its page, and the value is
  shown big above its slider. Their colors are made from the accent color you chose (Material You), so they
  follow it and stay near it on the color wheel. Over a tile its corners spring over to the other pair, pressing it squeezes it, and clicking
  its body turns the effect on or off.
- With a narrow window the ready-made setting chips drop their icons instead of cutting their names.
- The equalizer opens as a curve; the Bars | Curve switch remembers nothing between runs.
- The simple page can show the equalizer as a graph too (switch **Bars | Curve** on its card); the same bands,
  with points to drag.
- In the equalizer graph the rumble filter is a dashed line apart from the bands' curve, so a flat equalizer
  looks flat.
- When the phone asks to pair, the window comes to the front.
- Pressing **Undo** in the "phone forgotten" notice no longer closes the phones list under it.
- Fixed a crash in the drawing code when the window had been frozen for a while (animations now advance at most
  0.1 s per frame).

### Website
- Links shared in chat apps (Discord, etc.) show a large preview image: added the `twitter:card` tag and the other
  link-preview tags, and the image is now served by the site itself.
- The download numbers under the buttons are a link to the page with the chart.
- The pointer is easier to see over the strong colored download button.
- Under the download buttons: how many times the app was downloaded, for Windows and for Android (shown once
  there are some).
- A page that is not linked from anywhere (`/numbers`) draws the downloads over time. A job that runs four times a day writes the
  numbers into the `stats` branch; the first numbers (the maker's own tests) are taken away.

### Android
- "Ready for the PC" has its own icon (waves around a dot) instead of a computer, in the tile, the settings
  and the notification.
- The notification now has the highest priority (still silent). Its channel is new, so the old notification
  settings do not carry over.

## [0.1.0-rc3] - 2026-12-04

### Release process
- Release pages show the two downloads as plain links with the version next to them, a Ko-fi link, and the other
  files folded.

### Windows
- When a new version is found while the app is open, an **Update** icon (a down arrow) shows up in the title bar,
  next to the phone chip.
- Forgetting a phone: the row leaves the list at once and a notice with **Undo** drops in from the top (the
  list used to redraw nonstop while the row waited for the undo, which made the app lag, and a second click on
  the same spot undid the forgetting). It is forgotten for real when the notice ends.
- The list of paired phones tells the connected phone by its id, not its name: after reinstalling the phone app,
  the old entry (same name) is no longer shown as connected too.

## [0.1.0-rc2] - 2026-12-04

### Release process
- The Windows files are gathered in one folder before the release is published, so the installer is found
  (the first release try failed on that).

### Android
- Google's QR scanner module is fetched when the app is installed, so *Scan QR code* opens the scanner over
  the app instead of falling back to the camera app.

### Windows
- The installer says *Already installed* on the stronger noise removal switch when that is what is installed.
- The new sounds are softer (lower level, gentler start), so they do not sound overloaded.

## [0.1.0-rc1] - 2026-12-03

### Release process
- The GitHub releases page used to show four similar test pages (`nightly-windows`, `nightly-android`,
  `windows-latest`, `android-latest`). Now there is **one** test page (*Test build*, tag `nightly`, with the
  Windows and Android files) and the real releases are the pages named *Material Mic X.Y.Z*.
- One version number for the phone app and the Windows app. Each release page starts with the two
  downloads (Windows installer, Android APK) and three steps to start, then what's new, then the other files
  (portable receiver, strong receiver, checksums). `scripts/release.sh X.Y.Z` does the whole release;
  see `docs/RELEASING.md`.

### Android
- The *Waiting for the PC* notice has a **Connect** button (next to *Turn off*), so the microphone can be
  started without opening the app.
  It also has its own icon (a computer) so it is not mistaken for the microphone being on.
- The *Direction* choice (Auto / Front / Back) has short labels that line up; the hint explains front and back.
- **Ready for the PC stays ready:** when Android ends the waiting (memory, a maker's battery rules, a restart of the
  phone, an update of the app) it is started again, or, when Android does not allow that, a notice says
  *Ready for the PC is paused* with a *Resume* button instead of the switch staying on while nothing waits.
  The 4-hour limit that turned it off by itself is now *No limit* unless you pick one.

### Site
- The top bar is solid, slides away when you scroll down and comes back when you scroll up, and shows which
  section you are in; it has the Ko-fi button next to the GitHub one. Things expand into place one after the
  other as you scroll, more shapes (drifting behind the sections, in the tiles and in the footer), and a
  new way to show the phone, the PC and the apps: a rail with packets that travel along it. A cursor made
  of springs on computers with a mouse, in many styles to choose from (trail, ring, grow, snap and variations,
  magnet, label, morph, shape, invert, comet, arrow, or the normal arrow) and a thin bar over text. Buttons light up softly, drift toward the pointer and swell with a spring on hover (fade, sweep, squish and follow
  are the other options); the cursor hugs them with a soft shape. Selected text is drawn as one rounded, themed shape that behaves like the browser's
  own (no delay, lines meet, only the outer corners are round); only reading text can be selected now, not
  buttons, menus or the phone mockup. The logo shape is no longer cut off while it turns. Open the site with
  `?lab` to try the options. Ko-fi link in the footer, the README and the repository's Sponsor button. No glows. Three feature chips in the hero (one line on computers), and the Windows 11 logo on the download buttons.

### Windows
- **New sounds:** muting, unmuting, and a phone connecting or leaving now play soft tongue-drum notes
  (a warm round tone from two slightly detuned strings, a short tonal knock, each note cut as the next starts). The first sounds are still there as
  *Classic sounds* in Preferences → Sounds.
- **Stronger noise removal at any time:** *Audio > Advanced > Cleaning* has a *Download* button when the
  receiver is the light one. It downloads the strong receiver from the release, checks it, swaps it in
  and reopens by itself. If it cannot, a notice says so and nothing changes.
- *Settings > About*: the author link is underlined only on hover, and the update message no longer runs
  under the *Check now* button.

### Android (0.0.59)
- **Updates:** *Settings > About* has *Check for updates* (it also looks by itself when Settings opens, at most
  twice a day). When there is a newer release the About entry lights up and the button opens the new APK,
  which Android then offers to install. Only the name of the newest release is asked from GitHub.

### Windows (0.0.100)
- **Updates inside the app:** *Settings > About > Updates* checks GitHub for a newer release and says so
  (a notice, and the button *Update now*). The choice is *Do not check*, *Tell me* or *Automatic*; the
  installer asks it on a first install (*Keep it up to date automatically*, on by default). An automatic
  update waits until no phone is connected. Downloads are checked against `SHA256SUMS.txt` of the release.
- **One installer, with the stronger noise removal as a choice:** `MaterialMic-Setup.exe` has a switch
  *Stronger noise removal* (experimental, about 25 MB more). When it is on, the installer downloads
  `MaterialMic-Receiver-Strong.exe` from the release, checks it and installs it; if that fails the light
  receiver stays and the installer says so. There is no separate `-Setup-Strong` file any more, and an update
  keeps the kind you have.
- Build: the workflows no longer keep zip artifacts (the nightly and release files are the downloads),
  which had filled the free storage of Actions.

### Site
- Redone in Material 3 Expressive, with a language menu (English, Portuguese, Spanish, French, German,
  Italian, Russian, Japanese, Chinese, Korean, Turkish) that follows the browser's language, the real
  phone screen and an animated logo.

## [0.0.116] - 2026-11-21

### Windows (0.0.99)
- **The receiver is light again:** strong isolation (DeepFilterNet3) added about 25 MB (its model and the
  code that runs it) to everybody's receiver. The usual `MaterialMic-Receiver.exe` and
  `MaterialMic-Setup.exe` are now built without it and the switch is not shown there. The same program
  with strong isolation inside is published as `MaterialMic-Receiver-Strong.exe` and
  `MaterialMic-Setup-Strong.exe` (the experiment can still be tested; installing either one updates the other).

## [0.0.115] - 2026-11-20

### Windows (0.0.98)
- **Smaller installer:** the receiver is stored squeezed inside `MaterialMic-Setup.exe`, and the setup
  program itself is built without strong isolation's model and code (it does not use them). The installer
  was about 48 MB; it is now roughly half of that. The installed `Uninstall.exe` shrinks the same way.
- **"Installed apps" showed twice the real size** (the size was divided by 512 instead of 1024).
- Where the size comes from: strong isolation (DeepFilterNet3) is about three quarters of the receiver
  (its 8 MB model plus the code that runs it); without it the receiver is around 8 MB.

## [0.0.114] - 2026-11-19

### Windows (0.0.97)
- **Faster reconnection after the receiver was closed:** it keeps its port between runs (it was a new
  random one every time, so the phone's remembered address was always wrong after a restart and the phone
  had to search the network). It also takes its announcement off the network when it quits.
- **Faster "connect" from the PC:** the PC remembers where each phone's "ready" listener was reached
  and asks there first, before the network search (which could take several seconds). The connection log
  now says how long each step took ("Wake: ...").
- **Fix: the sound sometimes did not come out of the virtual cable until the program was restarted.**
  The output is now watched: when Windows reports an error on it, when the sound card stops asking for
  sound for 3 seconds, or when the device that was asked for shows up after the program started, it is
  opened again by itself (and noted in the connection log, "Audio output: ...").
- A phone only checking that the PC is there no longer leaves a line in the connection log.

### Android (0.0.58)
- The "ready" listener keeps the same port (when it is free) and tells the PC about it when connecting.
- While searching for the PC the phone also knocks, once a second, at the address where the PC was last
  seen, so a PC that comes back is found within a second instead of after the network search.

## [0.0.113] - 2026-11-18

### Windows (0.0.96)
- **Experimental "Strong isolation"** (Audio > Advanced > Cleaning): a switch that swaps RNNoise for
  DeepFilterNet3, which copes better with noise that changes (keys, TV, music). It is off by default, starts
  within a moment (RNNoise works meanwhile), follows the cleaning-strength slider, and adds about 20 ms of delay.
  In a release build on the dev machine it took about 3% of one core in mono (RNNoise: under 1%), twice that in
  stereo; the model is inside the program, so the program grows by a few megabytes.
- Third-party notices list DeepFilterNet3, `deep-filter-rt` and `tract`.

## [0.0.112] - 2026-11-18

### Windows (0.0.95)
- **Saved presets can be renamed:** a pencil next to the cross in each saved row of the Presets menu opens a
  small window with the name (Enter or "Salvar" keeps it, Escape or "Cancelar" closes it). Names are at most
  24 letters; an empty name changes nothing.
- **Fix: the compressor was lost from the whole-treatment preset.** Each time a phone connects it hands over
  its summary of the treatment, which only knows the compressor as one amount; the PC rebuilt the compressor
  from that amount (threshold, ratio, makeup), wiping what the preset (or the advanced page) had. The amount is
  now applied only when it really differs from the PC's compressor.

## [0.0.111] - 2026-11-17

### Windows (0.0.94)
- **Presets saved on the PC have a second copy outside the settings folder**
  (`%LOCALAPPDATA%\MaterialMic\presets.json`), which the uninstaller never touches, even with "Apagar também as
  configurações". With no presets of its own (after a reinstall that deleted the settings), the app takes them
  back from that copy on start; deleting them on purpose is remembered too. The uninstall page now says that
  saved presets are kept.

## [0.0.110] - 2026-11-17

### Windows (0.0.93)
- **"Não conecta?" in Preferences > Connection:** a short checklist (private network, paired phones, phone
  connected, VB-CABLE installed, output for the apps) with a tick or a warning for each, and the usual tip
  about Wi-Fi and the firewall.

### Android (0.0.57)
- **Warnings while sending:** a notice when the phone gets hot (42 °C or more) and when the battery is low
  (15% or less, not charging); each one shows once and again only after things went back to normal.
- **Onboarding on its side:** the pages scroll when they do not fit (phone in landscape) and the logo gets smaller.

## [0.0.109] - 2026-11-17

### Windows (0.0.92)
- **Keyboard:** Tab and Shift+Tab move through the buttons, switches and lists, with a ring around the one that
  has the focus; Enter or Space does what a click would. Nothing behind an open dialog can be reached, and a
  click of the mouse takes the ring away.
- **Reduced motion also follows Windows:** with "Animation effects" off in the Windows settings the app's
  animations jump to their end (as with the app's own option).

### Installer
- **Confetti already in the air stays where it is on the screen** when the window is dragged (it was
  following the window).

## [0.0.108] - 2026-11-17

### Windows (0.0.91)
- **Pop-ups all come and go the same way:** the dimming behind a dialog fades in without moving (it was
  being dragged along with the panel), and the panel fades and rises 18 px in about a quarter of a second,
  the same backwards when it closes. Preferences, the list of phones, "Add device" and the pairing question
  do this now, and all of them close with the cross, a click outside or Escape (the pairing question only
  with its buttons). Dropdowns and notices use the same curve with a smaller move (8 px).
- **The arrows of dropdowns turn with a little spring** (also the one beside "Celulares" in the title bar).
- **New list of phones:** "Celulares" with a "+" to pair; each phone is a card (tinted when connected, with a "Conectar" pill when near) that shows the phone and "Conectado", "Perto,
  pronto" or "Pareado"; a click on a phone that is near connects it. The phone that is connected comes first,
  then those that are near, then the most used. The cross forgets a phone, with five seconds to undo.
  Without phones there is a small picture and a "Parear um celular" button; from six phones it scrolls.
- **Maximized window:** the picture is placed on the screen's work area (it was moved up and left by the
  width of the window frame, losing the top margin and leaving a strip on the right and bottom).

### Installer
- Big, slowly turning shapes behind the logo of the left panel (one from the top right, a stronger,
  smaller one from the bottom left).

## [0.0.107] - 2026-11-16

### Windows (0.0.90) and Android (0.0.56)
- **Saved settings (presets) are no longer lost:** the phone keeps a copy of the settings saved on the PC
  (equalizer, gate, compressor, all). When the PC has none of its own (removed together with its
  settings, or a new PC), they come back from the phone at the first link; after that the PC's are sent
  to the phone whenever they change. On the phone the copy, the audio settings and the looks are part of
  Android's backup, so they also come back after a reinstall (pairing keys are never backed up). The PC
  keeps them when it is removed, unless "Apagar também as configurações" is chosen.
- **Installer:** VB-CABLE is the first step and runs next to the others (it takes the longest); its row
  ticks as soon as it ends and the page says when it is the only thing left.
- A try-out for big, slowly turning background shapes in the installer's left panel (not shown yet).

## [0.0.106] - 2026-11-16

### Windows (0.0.89)
- The installer offered no VB-CABLE while the app did: it looked for the driver files, which stay on the
  PC even when the cable is not working (never finished, or disabled). It now asks Windows for the sound
  devices, the same way the app does, so both agree.

## [0.0.105] - 2026-11-16

### Windows (0.0.88)
- The extra "Desinstalar Material Mic" entry in the Start menu is gone (an update removes it). Removing
  the app is done from Windows' "Installed apps", as for any classic program.

## [0.0.104] - 2026-11-16

### Windows (0.0.87)
- **Folder picker:** the install folder is chosen with the modern Windows dialog (address bar, quick
  access, search) instead of the old tree; it opens in front of the installer.
- **Playback device after VB-CABLE:** Windows can move the default output to the cable a while after the
  driver shows up. The previous device is now put back and watched for 60 s (and for 40 s after a
  restart), and what happens is written to `%LOCALAPPDATA%\MaterialMic\cable.log`.
- The VB-CABLE switch of the installer says "recomendado".

## [0.0.103] - 2026-11-16

### Windows (0.0.86)
- **Uninstall fixed:** the installer cleaned up the old Inno Setup files by name ("unins...") and by
  mistake deleted its own `Uninstall.exe` right after writing it, so "Installed apps" found nothing to
  run. Only the real old files are removed now. Running the new setup again (it offers "Reinstalar")
  puts `Uninstall.exe` back.
- **Confetti** follows the window when it is dragged.

## [0.0.102] - 2026-11-16

### Windows (0.0.85)
- **VB-CABLE, one step:** the package is installed quietly (Windows still asks for permission). While it
  runs, the playback device the person had stays the default; when the cable shows up, **CABLE Output
  becomes the default microphone** of the system (all three roles).
- **Restart:** when the driver needs a restart to appear, the installer says so on the last page and
  offers "Reiniciar agora". At the next sign-in a hidden script finishes the job (cable as default
  microphone, playback device put back) and Material Mic opens by itself. Nothing is left half done.
  The receiver's own "install VB-CABLE" button works the same way.
- **Installer confetti:** the pieces now live in a transparent, click-through layer over the desktop:
  they fly out of the window and fade away, never cut at an edge.

## [0.0.101] - 2026-11-15

### Android (0.0.55)
- **Permissions that never go silent:** after the microphone permission is refused, tapping Connect says
  what is needed (a floating notice) instead of doing nothing, and after two refusals (when Android no
  longer shows its dialog) it opens the app's settings. The first-run permission rows do the same, and
  read the new answer when the person comes back from the settings screen.
- **Texts:** the "no PC nearby" hint names Material Mic (not "the receiver"); the unmute action in the
  notification reads "Ativar som"; "Waiting for the PC" reads the same in both notifications (pt).

## [0.0.100] - 2026-11-15

### Windows (0.0.84)
- **Installer, keyboard:** Tab / Shift+Tab move between the switches and buttons (a ring shows where),
  Space presses the one the keyboard is on, Enter presses it too (or the main button when none is).
  A click takes the ring away.
- **Installer, choices on a first install:** pick the install folder (Windows' own folder dialog; the
  program always goes in a "Material Mic" folder inside it), a desktop shortcut, and "Start with
  Windows" (also written to the receiver's settings so its own switch agrees). An update keeps what is
  there, and rewrites the "Start with Windows" path if the program moved.
- **Installer, opens again after an update:** when the receiver was running, "Open Material Mic again
  when done" starts on; otherwise it starts off.
- **Installer:** a long folder path loses its middle instead of its end; the uninstaller finds the
  program where it was really installed and also removes the desktop shortcut.
- **Receiver, first-run steps** (shown on Home until a phone is paired) now match the phone's new
  pairing: "Find my PC" or the PC button.

## [0.0.99] - 2026-11-15

### Windows (0.0.83)
- **One at a time:** the installer (and the uninstaller) and the app now open only once; a second try
  brings the first window forward instead (a named mutex, so even two launched together are caught).
- **Installer, honest texts on updates:** steps and messages say "update the files / the Start menu
  shortcut / the registration" when they already exist, and "create / copy / register" on a fresh install.
- **Installer, confetti out of the window again:** the window is bigger than the card (transparent around
  it) so pieces fly out of the card and fade before the window's edge cuts them.
- **Installer, the choice to open is kept:** closing the last page (X, Esc, Alt+F4) now does what
  "Finish" does, tips about the tray appear only if the app will open, and the next steps say how to open
  it from the Start menu when it will not.
- **Installer, text review:** the microphone step names CABLE Output (what other apps must pick) or says
  VB-CABLE is missing; the VB-CABLE switch explains itself; the error page adds what to try.

## [0.0.98] - 2026-11-15

### Windows (0.0.82)
- **Installer, red error page:** when something fails the whole window (panel, logo, buttons) fades to
  red, and back to the accent color if the person tries again.
- **Installer, closer switches:** less space between the VB-CABLE and "open when done" rows.
- **Installer, clearer next steps:** the first step says what "Finish" does (opens the app, which lives in
  the tray) or, with that switch off, to open it from the Start menu.

## [0.0.97] - 2026-11-15

### Windows (0.0.81)
- **Installer, a card that adapts:** the card now grows and shrinks (with a small bounce) to fit each
  page: the first page, the steps, the end, an error. It no longer stays one size.
- **Installer, shapes react to the pointer:** the three shapes in the side panel lean toward the cursor
  when it is near, grow under it, and spin (shedding a few pieces) when clicked.
- **Installer, no cut confetti:** pieces fade out before they reach the card's edge.

## [0.0.96] - 2026-11-15

### Windows (0.0.80)
- **Installer, the real cause of the bad margins:** the entrance animation reset the window's shadow
  margin, so texts, the close button and the buttons were drawn 28 px up and to the left of where they
  could be clicked. Now everything is drawn where it is clicked (with a test that checks it).
- **Installer, switches and buttons like the app's:** the same track, handle with a tick, hover and press
  (buttons squeeze and square their corners); the click area no longer shrinks while pressed.
- **Installer, more alive and informative:** a list of steps that ticks off while installing (a flower
  turns on the current one), tips that change at the bottom, the install folder on the first page, "what's
  new" when updating, and "next steps" when the install ends.

## [0.0.95] - 2026-11-15

### Windows (0.0.79)
- **Installer:** the three shapes in the side panel turn a quarter, each on its own, now and then (with a
  spring; at rest the window only keeps a slow clock). The logo no longer changes shape on hover.
- **Clicking the logo reacts to where it was clicked:** it is pushed away from that spot, bounces back,
  turns the way the click leans, and the confetti comes out of the spot that was clicked.
- **Better margins:** the side panel has the same gap on three sides with corners that follow the
  card's, and the texts and buttons sit at even distances from the edges.

## [0.0.94] - 2026-11-15

### Windows (0.0.78)
- **A livelier installer:** its own window like the app's (rounded, soft shadow, it rises with a bounce
  and sinks away), a wavy progress bar, springy buttons and switches, things that come in one after the
  other, a logo that turns (and throws confetti) when clicked, and confetti when it finishes.
- **"Uninstall Material Mic" in the Start menu:** a second entry opens the uninstaller at once (Windows'
  own "Uninstall" in the right-click menu always goes to the Settings page).
- **The tray icon looks again** a few times after the app starts and is added again if it is missing
  (right after signing in the taskbar may not be ready).

## [0.0.93] - 2026-11-14

### Windows (0.0.77)
- **New installer, made like the app** (same Material look, light/dark, animations): one program that
  installs, updates and removes. It says when it is an update ("0.0.76 -> 0.0.77"), offers VB-CABLE
  (downloaded from vb-audio.com), needs no administrator and registers the app in "Installed apps".
  Uninstall also works from the right-click menu of the Start menu entry.
- **The Start menu icon follows the accent color** (the color chosen in the app, or Windows'): the
  receiver makes the icon again when the color changes.
- **VB-CABLE no longer takes over the default sound devices:** while VB-Audio's installer runs, the
  playback and recording devices that were the default are put back.
- **The tray icon is kept visible** the first time (Windows 11 hid new icons in the overflow, so closing the
  window looked like the app had vanished).
- Windows asking the receiver to quit for a session that is then cancelled no longer closes it.
- The installer's picture (QR-like shapes) are solid and the app's own logo is shown.

## [0.0.92] - 2026-11-14

### Windows (0.0.76)
- **Prettier installer:** a side picture and a corner mark in the brand's purple and shapes, and it follows
  the Windows light or dark theme.
- **The installer can install VB-CABLE:** a box (on when it is not installed yet) downloads the official
  package from vb-audio.com and opens VB-Audio's own installer, which asks Windows for permission. If the
  download fails, the install goes on and the app keeps its own button for it.
- **The shapes of the code turn more often**, and the three corner marks and the middle one are the ones
  that turn most. The corner rings have square corners again: with rounded ones the code failed to read
  in about one test in ten.

## [0.0.91] - 2026-11-14

### Windows (0.0.75)
- **The installer no longer stops to say it could not close the app:** it closes the receiver by itself
  (the old step could not reach a program that lives in the tray). The receiver also quits when asked
  to close by Windows.
- **The taskbar icon is alive again** (it follows the microphone): the receiver has an app id of its own,
  so the taskbar no longer prefers the icon of the .exe or of the Start menu shortcut.

## [0.0.90] - 2026-11-14

### Windows (0.0.74)
- **The installed app has its icon** on the taskbar, the Start menu and in installed apps: the icon is now
  inside the .exe (and the installer uses it too).
- **The code has a piece in the middle again:** a flower of the brand with a small paper flower inside,
  turning like the other shapes. Tests still read the code at rest, in light and dark, and after turns.

### Android (0.0.54)
- **Pairing works anywhere in the app while it is open**, not only on the "add a PC" screen.
- **New card to accept a pairing**, with the PC's name and two clear buttons.
- **The first-run guide has a pairing step:** read the code, or tap the PC when it shows up.
- **The default colour follows the phone's accent** (Android 12+). Whoever chose a colour keeps it.

## [0.0.89] - 2026-11-14

### Windows (0.0.73)
- **Reading the QR code asks nothing on the PC:** the code on the screen is the yes.
- **The code is purple whatever the accent** (it is the brand's), with no mark in the middle. Squares that
  stand alone are shapes of the brand's family (circle, soft square, flowers of 3 to 9 lobes), no two
  next to each other alike; each corner mark has its own shape. Now and then, at no fixed rhythm, one
  shape takes a clockwise quarter turn with a spring. Tests decode it at rest and after many turns.
- The "add device" window has less text and a clearer order: a title, two ways with one short line each
  ("Escanear o código", "Celulares na rede"), the phones listed with the simple phone icon.

### Android (0.0.53)
- **"Ler QR code" reads the code inside the app** (Google's scanner, no camera permission); without it the
  camera app opens, as before.

## [0.0.88] - 2026-11-14

### Android (0.0.52)
- **Pairing by QR code:** pointing the camera at the code on the PC opens Material Mic and pairs (the
  app claims `materialmic.pages.dev/p`, and the app-only `materialmic://p/` form too). The phone checks
  that the PC is the one that showed the code. Errors say what happened: PC not found, code expired,
  declined, not the PC of the code.
- **Add PC** card on the PCs screen, with "Ler QR code" (opens the camera). While that screen is open the
  phone also announces itself, so the PC lists it by name and can invite it; the phone asks "Este PC quer
  parear com este celular?" and, on yes, pairs.
- Pairing no longer asks to compare six digits on the phone: it waits for the person to accept on the PC.
- The phone's name for PCs is now the name in its settings ("Galaxy S20 FE") instead of the model code.
- Tests check the QR crypto and link against values produced by the PC's code.

## [0.0.87] - 2026-11-14

### Windows (0.0.72)
- **Add device** window is now horizontal: the code on the left, on a tonal sheet with the brand's
  cookie behind it, and the two ways on the right. The code is purple (the logo's tones) from one corner
  to the other, with the brand's mark in the middle and a different shape in each corner mark (cookie,
  clover, soft triangle). It reads at the app's usual size in the light and dark themes (tests).
- **The code is a web address** (`https://materialmic.pages.dev/p#…`): phones without the app land on a
  page that leads to the download. The `site` folder holds that page, ready to host.
- **The PC finds phones** on their "add a PC" screen and lists them by name with a "Parear" button;
  pairing started there asks nothing more on the PC. The window closes when the device is in.
- Pairing no longer shows the six digits: the PC shows the phone's name and asks to allow or refuse.

## [0.0.86] - 2026-11-13

### Windows (0.0.71)
- **Add device** (a "+" button on the devices card and on the empty state): shows a QR code in the app's own
  style (soft squares, round marks, the brand shape in the middle). Pointing the phone's camera at it opens
  Material Mic and pairs; the PC only asks "pair with this phone?". The code renews itself, lasts two minutes
  and works once. Pairing with the six digits stays as it was.
- Tests decode the drawn code with an independent reader, in the light and dark themes.

## [0.0.85] - 2026-11-13

### Android (0.0.51)
- **First-run steps**: what the app is (with the brand's shape turning), the two permissions it needs (microphone,
  notifications) and how to find the PC. It can be skipped, and someone who already uses the app does not see it.

## [0.0.84] - 2026-11-13

### Windows (0.0.70)
- The footer shows no delay, loss or jitter (0) when no phone is connected.
- **Installer**: the release now also has `MaterialMic-Setup.exe`: it installs for the current person only (no
  administrator), adds the Start menu entry (and a desktop one if wanted), shows in "Installed apps" to be removed
  and starts the app when done. The single `MaterialMic-Receiver.exe` still runs on its own.

### Android (0.0.50)
- Audio tab: when the PC's equalizer has bands of its own, a tile offers to go back to the five simple sliders.

## [0.0.83] - 2026-11-13

### Android (0.0.49)
- Home shows how the link is doing while connected: the PC's delay, lost packets and jitter.

### Windows (0.0.69)
- The PC tells the phone how the link is doing about once a second (`link`).

## [0.0.82] - 2026-11-13

### Android (0.0.48)
- The **Audio** tab is always there and its settings are saved **on the phone** (the voice is the phone's;
  the PC only does the treatment). When it connects to a PC it hands the settings over. The ready-made
  voices work without a connection too. A phone with nothing saved yet takes the PC's settings the first time.

### Windows (0.0.68)
- The audio treatment follows the phone it is connected to (`fx_all`); a change made on the PC's own
  screen goes back to the phone and is kept there.

## [0.0.81] - 2026-11-13

### Android (0.0.47)
- New **Audio** tab: the sound treatment the PC does, changed from the phone: on/off, the four ready-made
  voices, noise cleaning, cut low rumble, mute pauses, even out volume and the five equalizer sliders. What
  is changed on the phone shows on the PC and the other way round, at once. It asks for the PC to be connected.

### Windows (0.0.67)
- The PC tells the phone about its audio treatment and accepts changes from it (`fx` / `fx_set`, see
  docs/PROTOCOL.md); the same undo as on the PC's own page applies.

## [0.0.80] - 2026-11-13

### Windows (0.0.66)
- Home, Audio tile: the arrow's hover is the complement of the other part's hover: its corners on the
  side where they meet are reversed (flaring out along the top and bottom edges) instead of rounded in.
- The window kept the plain Windows frame after a game was opened: one failed or late frame (a full-screen
  game covering it, a busy graphics driver) was enough to switch to the plain window *for good*. Now a window
  that has already drawn just tries again, the fallback needs repeated failures, it is only for that run (the
  next start tries the rounded window again) and it is not decided while the window is hidden behind a game.
  The old saved "plain window" mark is cleared on start, so it comes back rounded after this update.

## [0.0.79] - 2026-11-12

### Windows (0.0.65)
- Home, Audio tile: the arrow's hover is now the exact mirror of the other part's hover: a rounded shape flush
  to the tile's edges, rounded on the outside (like the tile) and on the inside.

### Android (0.0.46)
- The shape on Home behaves like the PC's: muted is the sun, the cookie is for a voice going out, and every
  change of shape turns it one more time clockwise (it never goes back and forth).

## [0.0.78] - 2026-11-12

### Windows (0.0.64)
- Gate meter: the fill is rounded at the top and follows the track's rounded bottom at any level.
- Home, Audio tile: the two ends light up as complements of each other: the arrow's hover fills the whole right
  end up to the tile's edges (the tile's rounded corners outside, a straight edge in the middle), the other
  part's hover is its mirror image.

## [0.0.77] - 2026-11-12

### Windows (0.0.63)
- Undo/redo for the audio treatment: **Ctrl+Z** takes back the last change, **Ctrl+Shift+Z** (or Ctrl+Y) puts it
  back (a dragged slider is one step; the page's mode and your saved settings are not part of it).
- Right-click on an equalizer point removes the band.
- Presets for the whole treatment, in the page header for both modes (ready-made, saved with "+ Save the current
  setting", and "Restore the default"); this replaces the restore icon. Fewer ready-made presets in each tab
  (EQ 4, gate 3, compressor 3).
- "My voice": the correction is stronger (it was often too small to notice), and a notice says when it is done
  (equalizer set, Ctrl+Z undoes) or that no voice was heard.
- Compressor graph: shows where it works (threshold line and tinted zone), what it takes away (filled), and how
  many dB it is reducing right now.
- Gate meter: a low level is the rounded bottom of the track, not a floating pill.
- Shapes: the mute button is the sun when muted; the device buttons (microphone, output) are the sun at rest
  and the cookie when open; they always turn clockwise.
- Home: the whole right end of the Audio tile lights up on hover, not only the arrow.

## [0.0.76] - 2026-11-12

### Windows (0.0.62)
- Presets in the advanced audio tabs: a **Presets** button on the Equalizer (6: Flat, Clear voice, Fuller, More
  presence, Less hiss, Call), the Gate (4: Gentle, Normal, Strong, Fast) and the Compressor (4: Light, Voice,
  Podcast, Strong). The button shows the one in use.
- Save your own: "+ Save the current setting" in the same menu (up to 8 per tab, named "My setting 1, 2...");
  a cross on a saved one deletes it. Saved settings stay when the treatment is restored/zeroed and are kept in
  the settings file.
- Menus show up to 8 items before scrolling.

## [0.0.75] - 2026-11-11

### Windows (0.0.61)
- Sound pictures are smoother: the equalizer's spectrum and the volume meters (gate, compressor) now glide
  between measurements every frame (up fast, down slowly) and are drawn about 60 times a second while one of
  those tabs is open (nothing extra runs on other screens). The newest measurement is read right before each
  picture, and the meter has finer steps than before.
- Spectrum drawn as a smooth neutral curve (so it is not confused with the equalizer's colored curve); the
  equalizer's own fill is lighter.

## [0.0.74] - 2026-11-11

### Windows (0.0.60)
- Audio page: the topbar audio button is gone; the page now opens from the Home tile and has a **back button**.
- Cleaner header: Simples | Avançado, a power pill (Ligado/Desligado) and a restore icon that only appears when
  something changed.
- Automatic adjustments are now per setting: an **Auto | Manual** selector sits beside the gate level and the
  compressor's final volume, instead of a generic block.
- Simple: clicking the selected preset again deselects it (no need to restore).
- Smooth fade/slide transition between screens and tabs (no constant redraws; rests when finished).

## [0.0.73] - 2026-11-11

### Windows (0.0.59)
- Home: the stereo tile is replaced by **Áudio**, a toggle for the whole audio treatment (turning it on with
  nothing set picks "Voz clara"); its arrow opens the audio page. Mono/stereo stays in the info chip.
- Audio page redone with plain names: "Cortar graves", "Silenciar pausas" (gate), "Nivelar volume" (compressor),
  "Limpeza de ruído"; the five equalizer sliders are named (Graves, Corpo, Voz, Presença, Brilho). A switch
  "Ligado" turns the treatment off while keeping its settings.
- Simple: five tiles with pictures (four ready-made settings and "Minha voz"), the equalizer and four effects.
- Advanced: click an empty place of the equalizer graph to make a band there (and drag it), band kinds shown as
  little pictures with a tip, width shown as "Q"; gate, compressor and cleaning in tabs with a short line saying
  what each does and a tip on every setting.
- Layout checked at the smallest, default and a large window, light and dark; texts shorten instead of
  overflowing.

## [0.0.72] - 2026-11-11

### Windows (0.0.58)
- The audio treatment page has two modes: **Simple** and **Advanced**.
- Simple: ready-made settings (clear voice, podcast, call, noisy room) and "adjust to my voice" (speak for a few
  seconds and the equalizer is set toward a clear, present voice), plus the five sliders and the three effects.
- Advanced: a parametric equalizer drawn over the live spectrum of the sound, up to 8 draggable points (bell,
  low and high shelf, high and low pass, notch), wheel over a point for its width, and exact frequency, gain and
  width below. The gate has an automatic mode that follows the room's noise, and attack, hold, release and
  reduction; the compressor has threshold, ratio, attack, release and makeup with a curve showing what it does;
  and a tab for the suppressor strength.
- The spectrum is only computed while the equalizer is on screen.

## [0.0.71] - 2026-11-11

### Windows (0.0.57)
- New page **Audio treatment** (button next to preferences in the header), done on the PC after the noise
  suppressor: rumble filter (40-300 Hz), five band equalizer (100 Hz to 9 kHz, +-12 dB), noise gate with a level
  the person sets and a mark showing the volume now, compressor, and how strong the suppressor is (100% to the
  original sound). Everything is off at first, and with all of it off the sound is not touched.
- The old fixed gate after the suppressor is gone (replaced by the adjustable one).

## [0.0.70] - 2026-11-10

### Android (0.0.45)
- The chip at the top of Home shows the 7-lobed cookie that keeps turning while the audio goes to the PC.

### Windows (0.0.56)
- The phone chip and the "Phones" button are now one chip: the phone's name with the turning cookie, and a
  click opens the list of paired phones.
- The noise gate after the suppressor is off (it was heard as worse); it will return as an option in the
  advanced settings of the audio tab.

## [0.0.69] - 2026-11-10

### Windows (0.0.55)
- The tray menu answers faster: its shadow and card are drawn once and copied (they were drawn again on every
  frame), the tray icon stops being updated while the menu is open (Explorer made it stutter), and giving memory
  back no longer happens at the moment the menu opens or closes.

## [0.0.68] - 2026-11-10

### Windows (0.0.54)
- The connected-phone chip shows a smaller 7-lobed cookie that keeps turning while the phone is connected.
- Tooltips go back to fading out and in when the mouse moves to another button, but the old one now fades
  out where it was and the new one appears only after, with no jump.

## [0.0.67] - 2026-11-10

### Windows (0.0.53)
- The sound tiles use the same pictures as the phone (noise bars, echo, volume, stereo). They pop when
  switched on (outline turns filled), grow under the mouse and shrink when pressed.
- The bottom card is redesigned: each device field has a cookie with a picture that turns under the mouse and
  becomes a sun while its list is open; "Ouvir no PC" is now a toggle tile with headphones.
- The mute button turns from a rounded square into the cookie when muted, and the connected-phone chip shows a cookie.
- Tooltips glide to the next button at once instead of fading out and in again.

## [0.0.66] - 2026-11-10

### Android (0.0.44)
- The wind-up while connecting is calmer: the phone floats a little higher and bobs slowly (no more big lean
  or shrinking), and when the PC answers it is let go and snaps into the stand.
- The dB number glides instead of jumping.

### Windows receiver (0.0.52)
- The effects (echo, noise, gain, stereo) are now toggle tiles instead of switches: each has its own
  picture and a short name; round when off, a squarer shape with a bounce and the accent color when on.
  The full name is in the tooltip.
- The menus of the codec, bitrate and channels tiles are wide enough to read the names.
- The dB number glides (up fast, down slowly) instead of flickering.

## [0.0.65] - 2026-11-10

### Android (0.0.43)
- The phone in the orb is no longer cut off at the top while it winds up while connecting: the picture
  was drawn in a layer exactly its size, which clips whatever moves outside. The layer now has room around it.

## [0.0.64] - 2026-11-10

### Android (0.0.42)
- The Connection page is now a block of live information: codec (Opus or PCM), bitrate, channels, frequency
  (48 kHz) and the peak level in dB (red when close to clipping). Codec, bitrate and channels open a small
  menu when tapped. New: choose the Opus bitrate (16 to 256 kbps, or automatic).
- Volume bar: a tap far away settles with a gentler spring (less bounce).

### Windows receiver (0.0.51)
- Under the level meter: four tiles with the codec, bitrate, frequency and channels that are really being
  received. Codec, bitrate and channels open a menu and change the phone's setting. The peak level in dB is
  shown next to the meter.
- Protocol: `bitrate` in `state` and `set`.

## [0.0.63] - 2026-11-10

### Android (0.0.41)
- "Connecting" no longer lasts forever: after 20 seconds without finding the PC the capture stops, the card
  says so, and the orb flashes red while its icon shakes sideways and settles. The same happens on any
  other problem.
- The wind-up while connecting no longer gets the phone cut off at the top: it leans back and gets a little
  smaller instead of going higher.
- Volume bar lag: the notification was being posted again for every volume step (it only shows mute), and
  the whole screen redrew for every step. Now only the tile redraws, and the fill follows the finger from
  the touch itself, without waiting for the value to go round.
- Messages are neutral ("PC not found", "Pairing failed") instead of speaking in the first person.

### Windows receiver (0.0.50)
- "Did not answer" is now "No answer" (Portuguese: "Sem resposta").

## [0.0.62] - 2026-11-10

### Android (0.0.40)
- Problems (the microphone could not be captured, the PC was not found after a while) now come as a card
  that drops in from the top with a little bounce, floats over the screen and leaves by itself (or when
  tapped or swiped up). Nothing on the screen moves because of it: the long red text in the big card is gone.

### Windows receiver (0.0.49)
- The same on the PC: "device not found" and "the phone did not answer" come as a card that drops in under
  the title bar, floats over the window and goes away by itself (or when clicked). The hints in the cards
  keep the same text, so the layout does not change.

## [0.0.61] - 2026-11-10

### Android (0.0.39)
- Volume bar: the fill keeps the same height now (it used to get thinner when it moved fast, which made
  it look odd). A tap far away still springs there; a drag that starts far away slides to the finger in
  a moment and then follows it exactly, with nothing chasing it.
- While it looks for the PC, the phone in the orb pulls back like a spring being wound up, and when the PC
  answers it is let go and snaps into the stand.

### Windows receiver (0.0.48)
- The Install button for VB-CABLE now shows when only "VB-Audio Cable A/B" are installed (those are other
  products); before, any device with "cable" in the name hid it.
- Gentler noise gate (about -10 dB instead of -20 dB, opens at a lower voice estimate and stays open
  longer), because the first one could cut the voice.
- The notice that the window went to the tray is gone.

## [0.0.60] - 2026-11-09

### Android (0.0.38)
- The three-option choosers (theme, and where the sound goes) now look like the PC's: joined buttons where
  the chosen one is a full pill, the others have small corners where they touch, and each one squeezes a
  little while pressed. They replace the stock segmented buttons.

## [0.0.59] - 2026-11-09

### Windows receiver (0.0.47)
- Installing VB-CABLE is now one click: the "Install" button downloads the official package from
  vb-audio.com (nothing is bundled), unpacks it and opens VB-Audio's own installer with the Windows
  permission prompt. You only click "Install Driver" and restart Windows. If the download fails, the
  official page opens instead.

## [0.0.58] - 2026-11-09

### Android (0.0.37)
- The volume bar no longer wobbles like jelly while dragging: under the finger it follows the finger
  exactly (no spring, no stretch). The spring is only used when the value jumps (a tap far away, or the
  PC changing it).

### Windows receiver (0.0.46)
- Noise suppression has a gate after the cleaner, driven by RNNoise's own "is this a voice" estimate:
  between words and in silence the sound is brought down about 20 dB (opens at once, closes slowly, never
  fully), so what the cleaner lets through (keys, fan rumble) no longer shows when it is "on".

## [0.0.57] - 2026-11-09

### Android (0.0.36)
- A phone that connects already muted lands muted: the orb is red and the bar is already there, instead of
  landing normal and getting muted a moment after. Only a change made while connected plays the bar's
  animation (and its vibration).
- With noise suppression on, the phone sends the sound at full level and the PC sets the volume after the
  cleaning (`pc_volume`). Cleaning a sound that was made quiet first made it take the voice for noise,
  which is why the suppressor sometimes seemed on but did not work right.

### Windows (0.0.45)
- Same landing already muted on the PC (no delay between landing and the muted look).
- The first time the window is closed to the tray, a balloon says the receiver went there (and that
  Windows may put a new icon under "^", hidden icons).
- The PC applies the volume below 100% when the phone asks (see above).

## [0.0.56] - 2026-11-09

### Android (0.0.35)
- "Advanced" in the Microphone tab is a page of its own (with a back button and the same page change as in
  Settings), instead of a section that unfolds.
- Volume: the fill follows the finger exactly (before, a loose spring made it wobble and trail behind),
  and only a big jump (a tap far away, or the PC changing it) makes it overshoot and settle.

### Windows (0.0.44)
- The color picker is made like the phone's: a square of saturation (across) and brightness (up) for the
  hue chosen, and a strip of hues under it. Grays come from the left edge of the square. The brightness
  chosen also moves the main color a little up or down.

## [0.0.55] - 2026-11-09

### Android (0.0.34)
- Mute can be changed while not connected, on the phone (tile) or on the PC (shortcut). When they connect,
  the last change wins, wherever it was made.
- Muting animation like the PC's: the bar grows across the phone and stand, cutting a gap around itself,
  the icon shakes a little, and unmuting takes the bar away through the other end. A phone that connects
  already muted lands first and is muted a moment after (with its own vibration).
- The big card on Home no longer turns to the accent color when connected; the color is in the orb.
- "Ready for the PC" is now a tile on Home, where the echo canceler was (the echo canceler stays in the
  Microphone tab).
- Volume: no gray mark at 100%; the fill is a rounded pill inside the tile, springy (it overshoots on a
  tap far away and gets slimmer while it moves fast).
- Colors: the hue strip has a handle that stays on the strip and follows the finger; the saturation and
  brightness pad no longer sticks to the corner when going to black (it keeps the three numbers and does
  not read them back from the color).
- Switches show a check inside the thumb when on. The arrow of the connect button rounds out with a spring
  when pressed or open. The "Advanced" section opens and closes like a drawer.
- The notification no longer says "muted" or "connected" when the phone is not connected.
- Haptics: also felt on phones that report no support for the fine primitives (short pulses instead), sent
  as media haptics, and they no longer depend on the system's "touch feedback" switch (the one in the
  Appearance page decides).

### Windows (0.0.43)
- The mute shortcuts work with no phone connected: the change waits for the next one, with its time.

## [0.0.54] - 2026-11-08

### Android
- Connecting from the phone no longer stays on "Looking for the PC": the phone remembers the PC's last
  address and tries it first, retries when the network lookup fails, and has a second way of finding the PC
  (a small mDNS client) that starts if the first takes more than 1.5 s. After 10 s without an answer the
  message says what is usually wrong.
- "Microphone on" now means connected: while the phone is only looking for the PC, Home, the notification
  and the Quick Settings tile say "Connecting" and offer Cancel; mute, noise and stop appear only once
  connected. The notification follows each state without getting stuck.
- One button to disconnect or cancel (no more split while connected). The mute tile is red only when it is
  muted, never accent and red together.
- Home: the orb turns slowly (the sun shape) while the phone is ready for the PC; the volume tile fills
  with the accent and its text is readable on both the filled and the empty part.
- The navigation bar is one pill that stretches between tabs, with no second effect behind it.
- Settings: moving into a category slides and fades like a page change.
- Dropdown menu is themed and rounded like the rest.
- Shapes: options and colors use only the sun shape (the cookie stays for the logo and the live orb).
- Appearance: a saturation and brightness pad under the hue strip (as in the receiver), and the main color
  follows the brightness chosen.
- Haptics made from the phone's own primitives and tied to what moves: a rise and a thud when the orb
  lands in its stand when connected (also when the PC starts it), a fall when it lets go, a step up or soft
  step down on switches, ticks on tabs, choices, the dropdown, the color pad and strip, and on the volume
  every 5% with a thud at 100% and at the ends. A switch in Appearance turns them off; the phone's own
  touch-feedback setting is respected.
- The themed (one-color) app icon keeps the cookie shape, the tilted phone with its speaker and camera, and
  the stand, instead of a plain blob.

## [0.0.53] - 2026-11-08

### Android
- New "Appearance" page in Settings, like the PC's: theme (auto, light, dark), color (the logo's purple,
  other ready colors, a gray, "System colors" that come from the wallpaper, and a slider for any color)
  and plain surfaces (only buttons and marks have the color). The colors are made the same way as in the
  PC receiver, so both look alike. The status and navigation bars follow the chosen theme.
- The app now starts in the logo's purple (before it took the wallpaper's colors); "System colors" in that
  page brings that back.
- The app icon is purple, the same as the logo on the PC. Its one-color version (themed icons, Android 13+)
  still takes the wallpaper's colors.

## [0.0.52] - 2026-11-07

### Android
- The arrow next to "Connect" is now always a dropdown: the paired PCs (the chosen one has a check) and
  "Pair a new device" at the end. With no PC paired the whole button is "Pair a PC".
- Settings are split into categories (Background, Connection, Ready for the PC, Notifications, About):
  a list, and each opens its own page with a back button.
- The microphone on Home does what the receiver's does: while disconnected the phone is lifted out of its
  stand and leans; connecting drops it in with a little bounce, the shape swells with it, and pressing
  squeezes the icon and lets it spring back.
- The bottom bar has one pill that slides under the chosen item (before, one pill faded out while another
  faded in, so two showed), and changing tabs now fades the old page out before the new one comes in.

## [0.0.51] - 2026-11-07

### Android
- The logo is now in the app: the app icon is the logo (the phone that is also a microphone in front of
  the cookie), the microphone icon everywhere is the logo's own drawing (with the speaker and camera cut
  out and the slash with its gap when muted), and the big shape on Home is the logo's cookie that turns
  while sending and melts into the sun and rests when stopped, like on the PC.
- Options redone: soft tiles in a group (big corners at the ends, small in between), each with a badge
  that is a cookie when the option is on and a sun when off, a real switch, and a filled tile with a check
  for the chosen one. Applies to Microphone and Settings; direction is now a segmented control. The quick
  tiles on Home use the same badge.
- The connect button is a split button: next to it there is always a second joined button. With other PCs
  paired it is an arrow that lists them (and "Pair a new device"); with only one it is a plus that goes to
  pairing; with none, the whole button is "Pair a PC".

## [0.0.50] - 2026-11-07

### Android
- Quick settings tile ("Material Mic"): pull down the shade and tap to connect to the last PC, tap again
  to disconnect. No need to keep the phone "ready" in the background for that. (Android only lets the
  microphone start while the app is on screen, so the tap opens an invisible screen for a split second.)
- "Ready for the PC" now turns itself off after a time you choose (1 h, 4 h, 12 h or no limit; 4 h by
  default), so the notice does not stay all day.
- New button in Settings that opens the system's notification settings for the app, where the notice can be
  turned off. The microphone keeps working without it.

## [0.0.49] - 2026-11-07

### Android
- New Home screen, closer to the receiver on the PC: a big soft shape that is also the mute button
  (it turns slowly and swells with the voice while sending, stops in the error color when muted, and
  becomes a pointed still shape when stopped), the connection button inside the same card, a pill at the
  top with the PC's name, and quick switches as rounded tiles (mute, noise, echo and gain when the phone
  has them) that tighten their corners when on. Everything has a small spring when pressed.
- Rounder corners everywhere (the theme's shapes).

## [0.0.48] - 2026-11-07

### Android
- The notice while sending now shows who the audio is going to ("Sending to ...", or "Looking for ...")
  and has three quick buttons: mute / unmute, noise suppression on / off, and disconnect. The icon
  turns into the muted microphone while muted. Everything updates by itself when it changes (also
  when the change comes from the PC).
- "Ready for the PC" is now as quiet as Android allows: its notice has no icon in the status bar, no
  sound, is hidden on the lock screen and sits at the very bottom of the shade. (Android requires
  some notice for anything that keeps running in the background; it cannot be removed completely.)

## [0.0.47] - 2026-11-07

### Receiver (Windows)
- Fixed the dot of the color picker (and the sliders) jumping while dragging: the window sends
  what a drag changes only from the frames that look at the mouse, and a frame that only draws could
  use up the turn, so colors and volume reached the app late and in jumps. The preview of the
  color while dragging is now in short steps (about 11 a second) instead of a constant glide, which
  keeps every other frame cheap, so the dot follows the mouse at the screen's pace.
- The dot on the strip of grays sits exactly under the mouse, also near the ends.

## [0.0.46] - 2026-11-07

### Receiver (Windows)
- Dragging in the window (the accent color picker, sliders) is much smoother: the window no longer
  draws a picture for every tiny mouse move (a fast mouse sent hundreds a second and the window fell
  behind); it looks at the mouse about 140 times a second and draws once per screen refresh.
- The preferences page is part of the dialog again: only its side facing the list has round corners.

## [0.0.45] - 2026-11-07

### Receiver (Windows)
- The close button (X) now hides the window and keeps the receiver in the tray ("Close to the tray",
  on by default); turn it off and the X quits the receiver. Minimize is always a normal minimize.
- The preferences page is a lighter panel with rounded corners over the darker side list.
- A gray accent (black, gray, white) is turned around on the dark theme: black on the light theme
  becomes white on the dark one, so the app always stands out from its background.
- The logo (window, taskbar, tray, About) follows a gray accent too: a black, gray or white tile.
- Taskbar: hovering the window's button shows buttons under its picture to mute, turn noise
  suppression on or off and disconnect.
- A better color picker handle (it follows the mouse exactly) and a Material heart in About.

## [0.0.44] - 2026-11-06

### Receiver (Windows)
- Much lighter preferences and menus: the window under an open dialog or dropdown (with its dimming
  and shadow) is kept as a picture while nothing changes, so each frame only draws what moves. A frame
  with the preferences open takes about a third of the time it did. The dialog's shadow is cheaper too.
- The accent color picker: the dot glides after the mouse instead of jumping, the button is a clean
  pastel wheel, and the colors show up faster.
- The preferences' list uses outline icons, and a filled one for the page you are on (they fade
  into each other).
- The Sound card shows only what the phone supports. A phone with no automatic gain gets it from the PC
  (new "Automatic gain on the PC" switch, levels the voice and does not lift room noise). With no phone
  connected it remembers what the last one supported.
- The rounded window is the normal one now (the "experimental" switch is gone). If it ever fails to
  show up, the app goes back to the plain Windows window by itself, or start it with `--classic`.
- The tray icon choice when muted (inverted or red) is back in Appearance, inverted by default.
- Tighter switches in the Sounds page, and a better heart in About.

## [0.0.43] - 2026-11-06

### Receiver (Windows)
- The preferences close with an X at the top right of the panel, and with a click anywhere outside
  the panel (the title bar keeps working as usual).
- The Sound card (echo, noise, gain, stereo, sending mode) works with no phone connected: it shows
  what the phone last had, and what you change waits and is sent to the next phone that connects.

## [0.0.42] - 2026-11-06

### Receiver (Windows)
- New switch in Appearance, "Color only on buttons": the window, cards and text stay gray and only
  the buttons, switches and other marks of the accent have its color.
- The tray icon choice (inverted or red when muted) moved to the System page to make room.

## [0.0.41] - 2026-11-06

### Receiver (Windows)
- Gray accent colors (black, gray, white): a strip of grays under the color square in the picker.
  The whole app turns gray, and how light the main color is follows the theme (a "black" is a
  lighter gray on the dark theme, a "white" a darker one on the light theme) so it always reads well.
- The button that opens the picker is a soft pastel wheel now.
- Much smoother color picker: the picture of colors is made once (not on every frame), the app takes
  the color at once while dragging (it used to wait up to 100 ms), a drag follows with a short
  glide, and the settings file is written only when the drag ends (it was written 16 times a second).

## [0.0.40] - 2026-11-06

### Receiver (Windows)
- Pressing "Connect": the phone stays squeezed from the press until the call starts (no more growing
  back for a moment and squeezing again before the animation).

## [0.0.39] - 2026-11-06

### Receiver (Windows)
- While a phone is being called, its little picture in the list (and in the tray menu) squeezes more
  and more, like a spring being loaded; it springs back when the call ends.

## [0.0.38] - 2026-11-06

### Receiver (Windows)
- Tray menu: the disconnect button moved up to the corner of the header (next to the phone's name);
  with a phone connected, "Mute" takes the whole row.
- Connecting: the phone no longer starts flying before it has answered (that made the animation
  play twice and showed an empty microphone card while waiting). The list stays as it is and, only
  if the call takes more than about half a second, a ring grows around the phone's picture; a quick
  connection never shows it.

## [0.0.37] - 2026-11-06

### Receiver (Windows)
- Tray menu: the big button is now split. With a phone connected it is "Mute" with a "disconnect"
  button beside it; with none connected it is "Connect <phone>" with a button beside it that opens
  the list of paired phones (or a "+" to pair a new one when there is only one). Going from one to
  the other animates: the little phone turns into the microphone and its stand comes in.
- Connecting no longer waits for the phone to answer: the phone starts flying to its stand as soon
  as it is called, a ring grows around the button while it waits, and the phone comes back if the
  call fails.
- The animation of a phone connecting or leaving now uses the picture of that phone in the list,
  not always the first.
- Changing theme or accent color now glides from the old colors to the new ones.
- Preferences: same margin on both sides, a title for each page and for each group of settings, thin
  dividers, the side icons hop and grow when pointed at, and pages change on the press with a quick
  fade. The last accent color is now a color picker (hue across, intensity up and down).
- The minimize button keeps the taskbar button again (the "minimize to the tray" option starts off
  for everybody).

## [0.0.36] - 2026-11-05

### Receiver (Windows)
- Much lighter on the processor: the level meter no longer makes the whole window redraw at the
  screen's refresh rate (about 30 a second now, about 10 when another program has the focus), a
  minimized window stops its frame clock, and the tray menu no longer redraws itself every time the
  audio level changes.
- The phone now turns into the plain rectangle of the list of phones gradually while it flies (the
  speaker and camera fade, the corners and width change) instead of jumping at the end.
- A phone that connects already muted shows it after it lands: the button changes color smoothly and
  the bar comes in with the shake. Muting and unmuting also change the button's color smoothly.
- Landing in the stand has a ring that spreads from the button and the button swells a little.
- Pointing at "Connect" makes the phone in the list crouch as if to jump (more when pressed); a ring
  goes around the phone's picture while it is being called.
- The tray menu has a "Connect" button (for the paired phone that is near) while no phone is connected.
- Buttons and menu rows fade their highlight in and out, and squeeze a little when pressed.
- Preferences: darker side panel with an icon for each page, fades and rises when it opens and
  closes, never covers the title bar buttons, and is about twice as fast to draw (the shadow only
  paints where it shows), which also removes the lag of the title bar buttons while it is open.

## [0.0.35] - 2026-11-05

### Receiver (Windows)
- Pressing the mute button now squeezes the microphone icon, and it springs back a little past its
  size when let go.
- Pointing at the disconnect button loosens the phone from its stand (a little on hover, more while
  pressed) and it settles back with a spring if the click doesn't happen.

## [0.0.34] - 2026-11-05

### Receiver (Windows)
- Connecting and disconnecting are about three times faster and have a spring in them: the old card
  slides down and goes, the new one springs up into place, and the phone flies between its picture
  and the stand, goes a little past and swings back. The long, ghostly cross-fade is gone.
- Muting or unmuting shakes the microphone icon, leaning to the side the bar is going, and it swings
  back and forth until it settles (in the button and in the tray menu).

## [0.0.33] - 2026-11-05

### Receiver (Windows)
- Connecting and disconnecting no longer cut from one card to the other: the list of paired phones
  and the microphone card dissolve into each other while the phone flies between them. The stand
  button that used to appear over the title when disconnecting is gone.

## [0.0.32] - 2026-11-05

### Receiver (Windows)
- Mouse lag in games, again: the hook that watches the side and middle mouse buttons (for the
  shortcuts) lived on the same thread as the window and the tray icon. Windows makes the mouse
  wait for such a hook on every move, so anything slow on that thread (a frame, an icon being
  changed) held the mouse back everywhere. The hook now has a thread of its own. The tray and
  taskbar icons also stop animating while another program fills the screen.
- When a phone connects, it flies from its picture in the list of paired phones to the microphone
  button and sits in its stand; when it goes away it flies back, and the stand fades out.
- The microphone icon is bigger (in the button and in the tray menu).
- The logo is not red any more when muted: it takes the opposite theme's colors (as the tray icon
  already did by default).
- The tray and taskbar icons change smoothly: 30 pictures a second while the shape, bar or colors
  change (before, about 12), and the taskbar icon now follows the same picture as the tray's.

## [0.0.31] - 2026-11-04

### Phone
- The phone now asks Android for the Wi-Fi network and sends its connection to the PC (control and
  audio) over it, instead of over whatever network Android considers the default. The connection
  log of a phone that kept reconnecting showed "Software caused connection abort" (Android
  destroying the sockets of a network it stopped using) and, once, a connection attempt that left
  through the mobile network and never reached the PC. Asking for Wi-Fi also tells Android the app
  needs it. New permission: change network state (a normal one, no question is asked).
- When a link ends, the note sent to the PC now includes what happened to the networks just before
  (Wi-Fi up or lost, which network became the default), to see whether this was the cause.

## [0.0.30] - 2026-11-04

### Receiver (Windows)
- Fixed: a phone that reconnected (which happens when its network link is cut and comes back)
  could be shown as "waiting for the phone" while it was connected. The PC kept the old connection
  open until 25 seconds of silence had passed, and when it finally ended it removed the phone that
  had already come back. A newer connection from the same phone now takes over at once, and the
  old one is closed without touching the new one. The packet counters start from zero for each
  connection.
- Muting and unmuting draw the bar in the same direction (muting grows it from one end, unmuting
  takes it away through the other). The logo turns more slowly.
- The microphone buttons (in the window and in the tray menu) use the design's microphone icon,
  with the same bar.
- The logo's muted colors are red in the window (the choice was made); the About page always shows
  the official logo turning, in the colors of the theme.
- The tray icon is now the logo and follows the phone: it turns while the microphone is live and
  becomes the sun, with the bar, when muted or when nobody is connected. The taskbar icon follows
  the state and the colors too. Both change at once when the theme or the accent color changes,
  and they use the size Windows asks for (sharper at higher scaling).
- The tray and taskbar icon when muted can be the opposite theme (default) or red; there is a
  setting in Appearance to compare them.
- Appearance: the accent color can be chosen (Windows' own stays the default).
- Far less CPU while the logo turns: only the small square of the logo is redrawn and handed to
  Windows, instead of the whole window thirty times a second.

## [0.0.29] - 2026-11-04

### Receiver (Windows)
- New animated logo: a nine-sided cookie that turns while the microphone is live. When it stops (or
  the phone is muted or gone) it glides to rest and becomes the pointier "sunny" shape; a bar
  appears across it when muted. It shows in the title bar (small variant, fewer details) and on
  the About page (big variant). Colours follow the app accent (default purple); when muted the
  tile turns pink on a dark theme and red on a light one. There are two muted palettes to compare
  in Appearance ("Logo colour when muted (test)"): the Figma pink and a plain red.
- The tray and executable icons are drawn from the same logo.
- The logo only asks for extra frames (about 30 per second) while it is turning, and not at all
  when animations are off or the window is hidden.

## [0.0.28] - 2026-11-04

### Phone
- The phone now measures how long the microphone takes to stop after a disconnect and tells the PC
  on the next connection (it shows in `connection.log`). The green microphone dot that stays for
  a few seconds is Android's own minimum display time; this measures what the app itself does.

## [0.0.27] - 2026-11-04

### Phone
- Found why Disconnect on the phone was not instant: the goodbye was written from the main thread,
  which Android forbids for network calls (`NetworkOnMainThreadException`), so it never left the
  phone and the PC waited 4 seconds before showing the phone as gone. It is now sent from its own
  thread. This also fixes the "I'm only restarting the audio" goodbye used when switching modes.

## [0.0.26] - 2026-11-04

### Phone
- The reason a link ended is now remembered across connections (it was lost whenever a new
  connection object was made, so the PC always read "-" after a manual disconnect), and a manual
  disconnect writes down whether its goodbye was sent. This is to find why the PC still saw "closed
  without a goodbye" after Disconnect on the phone.

### Tests
- A test now follows exactly what the phone does when it disconnects (goodbye, shut the sending
  side, wait a moment, close) and checks the PC drops it at once.

## [0.0.25] - 2026-11-03

### Phone and Receiver (Windows)
- Phone: disconnecting by hand could lose its goodbye (the link's own loop could close the
  connection a moment before it was sent), and the PC then waited 4 seconds before showing the
  phone as gone. The goodbye now goes first. The microphone is also stopped before its effects are
  released, so it is free sooner.
- Receiver: `connection.log` now also says when the phone sent a goodbye and why.

## [0.0.24] - 2026-11-03

### Phone and Receiver (Windows)
- Disconnecting is faster on both sides. On the phone the screens switch to "off" first and the
  goodbye goes to the PC before the microphone and the connection are cleaned up (before, they were
  closed one after the other first, which took most of a second). The PC's Disconnect button is
  noticed in 20 ms instead of up to 100 ms.

## [0.0.23] - 2026-11-03

### Phone
- Disconnecting by hand is instant on both sides: the phone sends a clear "goodbye, on purpose"
  before it closes, so the PC drops it from the screen at once (it used to wait a few seconds in
  case the phone came back). When the PC's Disconnect is pressed, the phone reacts at once too and
  does not look for the PC again.

## [0.0.22] - 2026-11-03

### Phone and Receiver (Windows)
- Switching Compact / Low latency / Stereo is now meant to be invisible: the phone no longer turns
  its microphone status off and on while the audio is set up again, and the PC keeps the old
  picture of the phone until the phone reports again (before, it showed "waiting" for a moment).

## [0.0.21] - 2026-11-03

### Phone
- When the connection drops by itself (the log showed the phone's system closing the connection),
  the phone reconnects after a quarter of a second instead of two seconds, and keeps showing
  "connected" meanwhile.
- The reason a link ended now also says what the phone was doing: screen on or off, battery
  saving, whether the app is unrestricted, and the network. The PC writes it in `connection.log`.

## [0.0.20] - 2026-11-03

### Phone and Receiver (Windows)
- Changing between Compact, Low latency and Stereo no longer looks like a disconnection: the phone
  keeps showing "connected", and the PC keeps showing the phone (and plays no connect/disconnect
  sound) while the link is set up again. A link that breaks by itself is also only shown as lost
  after 4 seconds on the PC, so a brief drop is not noticed.

## [0.0.19] - 2026-11-03

### Receiver (Windows)
- Connection log: every connection and disconnection, with the reason, is written to
  `%APPDATA%\MaterialMic\connection.log` (times in UTC). The phone also reports why its last
  connection ended. This is to track down the reconnects when the phone screen turns off or on.
- Rounded window: the logo and the round buttons are the same distance from the side as from the top.

### Phone
- Remembers why each connection ended and tells the PC on the next one.

## [0.0.18] - 2026-11-03

### Phone
- Turning the phone screen off or on no longer drops the connection: the app keeps the processor and
  the Wi-Fi awake while it is linked to the PC, and does not take its own sleep for a dead link.

### Receiver (Windows)
- Waits 25 seconds (was 10) for a sign of life from the phone before giving up on it.

## [0.0.17] - 2026-11-03

### Receiver (Windows)
- Less work while you use another program: the window is drawn at most ten times a second when it
  is not the one in use, and not at all while another program fills the screen (a game). This
  should stop the mouse lag in games.
- The credit reads "Made with ♥ by AndrewMB".
- The status chip in the top bar has the same height and text size as the buttons next to it.
- Lists that scroll show half an item at the bottom and glide when scrolling.
- Rounded window (experimental): buttons and text keep away from the corners, and the window can
  be resized from the rounded corners too.
- Removed the "Windows text" option (Inter looks better).

### Phone (Android) 0.0.14
- Switching between Compact / Low latency or Stereo reconnects to the same address right away
  instead of searching for the PC again (it could stay disconnected).
- The credit reads "Made with ♥ by AndrewMB".

## [0.0.16] - 2026-11-03

### Receiver (Windows)
- Tooltips on the icon-only buttons: they fade in below the button, centered (above it when there
  is no room).
- Menus unfold and fold back up, and the arrows of dropdowns turn when they open.
- Fixed: the action menu of a shortcut was hidden behind the Preferences window.
- Experimental, off by default (Preferences > Appearance): "Windows text" draws text with
  Windows' own ClearType, to compare sharpness with Inter.
- Experimental, off by default: a rounded window (corners like the app's) with its own fade and
  slide when it opens and closes. It falls back to the normal window by itself if it does not show
  up, and `--classic` forces the normal window.

## [0.0.15] - 2026-11-03

### Receiver (Windows)
- Preferences redesigned with categories (System, Appearance, Shortcuts, Sounds, Connection, About).
- Shortcuts for every function (mute, volume, listen, noise, echo, open, disconnect): as many as
  you want, each with its own keys (keyboard or mouse buttons), an on/off switch and a remove button.
- "Minimize to the tray" option, light/dark/automatic theme, and an option to turn animations off.
- You can rename this computer; phones show the new name.
- Volume can go up to 300% (the PC amplifies, with a limiter against clipping).
- About page with the author credit.

### Phone (Android) 0.0.13
- The volume slider goes up to 300%.
- The main button is now Connect / Disconnect; with more than one paired PC an arrow next to it
  picks which PC to use.
- New devices screen: a card for each PC (name, whether it is connected or on the network), tap
  to choose it, buttons to rename or forget it. The phone's own name can be changed there too.
- The PC's name follows when it is renamed on the PC.
- "Made by AndrewMB with ♥" in Settings.

## [0.0.14] - 2026-11-02

### Receiver (Windows)
- Disconnect is now a round power button in the corner of the phone card (it turns red on hover).
- New sound when a phone connects (three notes up) and when it goes away (three notes down),
  different from the mute sound. It can be turned off in Preferences.

### Phone (Android)
- With the app open, pressing Connect on the PC works even when "Ready for the PC" is off.

## [0.0.13] - 2026-11-02

### Receiver (Windows)
- Tray menu opens like other tray menus: its bottom right corner a few pixels from the cursor, up
  and to the left, flipping to the other side only when there is no room.
- The menu fades and slides out when it closes.
- Animations are springs (they start gently and settle without jumping) and are drawn once per
  screen refresh, so switches and buttons move smoothly instead of in steps.

## [0.0.12] - 2026-11-02

### Receiver (Windows)
- Tray menu: the Mute button answers right away, and the menu follows the phone while it is open
  (a mute from the shortcut or from the phone shows up without reopening it).
- Animations in the window and in the menu actually play: the first step after a pause used to
  jump straight to the end. The menu also fades and slides in when it opens.

## [0.0.11] - 2026-11-02

### Receiver (Windows)
- Fixes the mouse stutter while the window was open: the list of audio devices was read on the
  window's own thread every 5 seconds (it can stall the system for a moment with virtual audio
  drivers). It now happens in the background, every 20 seconds, and the window never waits for it.
- The tray menu stays open when you flip a switch (Mute, Listen on the PC, Noise suppression);
  only Open, Preferences, Quit or Esc close it. It opens beside the "hidden icons" panel instead of
  on top of it.
- New Disconnect button on the phone card. The phone stops and waits instead of reconnecting.
- Mute sound: muting is always lower than unmuting, so they are not confused. The random change
  is now optional ("Vary the sound" in Preferences).
- Pauses in the audio (a muted phone that released its microphone) are no longer read as jitter.

### Phone (Android)
- Changing noise suppression no longer restarts the microphone (no gap in the sound, no flicker
  on either side). Only changes that need it (microphone, echo, gain, stereo, low latency) restart.
- The microphone is released when nothing needs it: when the phone is muted for more than 12 s,
  or when it is not connected to the PC and the app is not on screen. Short mutes keep it on, so
  unmuting is instant.
- Pressing Disconnect on the PC stops the phone's microphone (it waits again if "Ready for the PC"
  is on).

## [0.0.10] - 2026-11-01

### Receiver (Windows)
- "Connect your phone" now lists your paired phones, the most used first, each with a Connect
  button: the PC calls the phone, no need to start it on the phone first (phone needs "Ready for
  the PC" on, see below).
- Text is about 10% larger and aligned to the pixel grid, so it looks sharper.
- The level meter moves smoothly (it has its own fast timer instead of following the connection).
- The close button turns red only while the mouse is over it.
- The tray menu opens toward the upper left, has a lighter shadow, takes no focus (so it does not
  close the tray's hidden-icons panel) and closes when you click elsewhere.
- The mute sound changes a little every time (pitch and level) so it does not get tiring.
- Shortcuts accept mouse buttons too (side buttons, middle button).
- The delay estimate no longer mistakes low-latency's short packets for jitter.

### Phone (Android)
- Low latency really lowers the delay: audio goes in single 10 ms packets (5 ms in stereo)
  instead of two back-to-back packets per 20 ms.
- New "Ready for the PC" switch (Settings): the phone waits quietly, without recording, and starts
  the microphone when a paired PC asks. Open the app once after rebooting the phone.
- Paired computers show a computer icon.

## [0.0.9] - 2026-11-01

### Receiver (Windows)
- The window has its own title bar: round minimize, maximize and close buttons that react to the
  mouse (color, size, a turning cross), the connected phone, the paired phones and the preferences.
  Dragging, resizing, snapping, maximizing and the shadow still come from Windows.
- Sharper text: letters sit on a third-of-a-pixel grid, and with ClearType on in Windows the text
  uses colored edges like other Windows programs.
- Components follow Material 3 Expressive more closely: larger corners, new switches with a check
  mark, a thick slider with a bar handle, a connected button group, filled fields with their label
  inside, and shapes that change when pressed.
- The tray menu is a Material menu with the connected phone, Mute (with its shortcut), Listen on
  the PC, Noise suppression, Open, Preferences and Quit.
- Global shortcut to mute the phone (Ctrl + Alt + M by default; change it in Preferences) and a
  small sound when the microphone is muted or unmuted, from anywhere (phone, window, shortcut).
- Preferences: shortcut, mute sound and start with Windows.
- The paired phones list shows a phone icon and which one is connected now.
- `THIRD_PARTY_NOTICES.md` lists what the project uses, including the noise suppression (RNNoise).

## [0.0.8] - 2026-11-01

### Receiver (Windows)
- The window is now native (plain Win32 plus our own drawing code): no WebView, no web server, no
  browser, so it uses a few MB instead of ~90 MB, and closing it frees all of that.
- New layout made for the PC: one screen with microphone and level on the left, sound options on
  the right, and output / "Listen on the PC" along the bottom. It fits a small window (resizable,
  smallest 640 x 552) and follows the Windows accent color, light/dark mode and display scaling.
- The paired phones moved to the "Phones" button; pairing and other prompts are dialogs.
- Closing the window keeps the receiver in the tray; running it again brings the window up.
- The tray hands unused memory back to Windows when no window is open.

## [0.0.7] - 2026-10-31

### Receiver (Windows)
- The window no longer needs Edge: it is the receiver's own window (WebView2, already part of
  Windows 10 and 11), and the tray icon and the window run in the same loop. If WebView2 is missing,
  the default browser is used. Closing the window keeps the receiver in the tray.
- New, simpler screen with 3 pages like the phone: Home (mute, volume, level, "Listen on the PC"),
  Microphone (microphone, echo, noise, gain, stereo, sending) and Settings (output, listening
  device, paired phones, connection).
- Colors follow the Windows accent color, in light and dark.
- Home explains how to connect when no phone is connected, and warns when VB-CABLE is not installed
  (with a download button).
- Running the program again brings the existing window up.

## [0.0.6] - 2026-10-31

### Phone
- The dock has 3 pages: Home, Microphone and Settings. The PC screen opens from the button at the
  top right of Home.
- Echo cancellation and automatic gain now really work: the phone records through its call
  processing when either is on. Noise suppression moved to the PC (RNNoise), which cleans much
  better and costs the phone no battery.
- Microphones show where they are when the phone says so ("bottom", "back") or are numbered; the
  Advanced section lists what the phone reports about each one.
- Stereo (experimental): use both built-in microphones as left and right, with a level bar for each
  side so you can tell which microphone is which, and a warning if the phone sends the same sound twice.
- Low latency option (Settings): raw audio instead of Opus.
- A release build (optimized, opens faster than the debug one) is built next to the debug one.

### Receiver (Windows)
- Tray app with a small window, in the phone's Material 3 Expressive style. It shows and changes
  everything the phone has, in sync: mute, volume, level meters, microphone, echo, noise
  suppression, gain, stereo and compact/low-latency sending.
- Pairing happens in the window: compare the 6-digit code and tap Same.
- Choose the output device (default "CABLE Input") and, new, "Listen on the PC": the phone also
  plays on your headphones or speakers, with its own device and volume.
- Stereo audio, noise suppression done on the PC (RNNoise), and a delay that adapts to the network.
- Only one receiver runs at a time; opening it again shows the window. Settings are remembered.
- `--console` keeps the old text commands; `--demo` shows the window with a made-up phone.

## [0.0.5] - 2026-10-31

### Added
- Audio to the PC over Wi-Fi: the phone finds the receiver by itself (mDNS), pairs once with a
  6-digit code both screens show, then reconnects automatically. Audio is Opus (raw audio if the
  phone cannot encode it), encrypted with AES-256-GCM.
- Settings stay in sync between phone and PC (mute, volume, echo, noise, gain, microphone).
- Android: new PC page (paired PCs, PCs on the network, pairing).
- Windows receiver (Rust): console program that plays the audio on an output device
  (default "CABLE Input"), with commands to change the phone's settings.
- `docs/PROTOCOL.md`, and tests: a fake phone against the receiver, plus Android crypto tests
  against values produced by the receiver.

## [0.0.4] - 2026-10-31

### Added
- Home: mute button and a volume slider (0 to 200%) that apply instantly.

### Changed
- Much shorter texts across the app.
- Debug builds are now signed with a fixed, public key stored in the repository, so a new
  APK installs over the old one and keeps your settings. This one time, uninstall the
  previous version first (it was signed with a different key).

## [0.0.3] - 2026-10-31

### Changed
- New layout: a floating rounded dock with four pages (Home, Microphone, Audio, Background).
- Home shows the status, the microphone in use and which effects are on.
- Sound effects the phone does not offer are hidden, with a note, instead of shown dimmed.

### Fixed
- Background: the button now opens the system dialog for Material Mic only, the page shows
  whether it is allowed (refreshed when you come back to the app), and there is a shortcut
  to the app info screen.

## [0.0.2] - 2026-10-30

### Added
- Android project (Kotlin, Jetpack Compose, Material 3 Expressive theme).
- Foreground microphone service, level meter, start/stop.
- Microphone selection, capture mode and direction options.
- Echo cancellation, noise suppression and automatic gain toggles.
- Battery-settings shortcut with a hint for Samsung phones.
- English and Brazilian Portuguese strings.
- GitHub Actions workflow that builds the debug APK and shows build errors as annotations.
- Toolchain: AGP 9.4.0, Gradle 9.6.0, Kotlin 2.3.0, Material 3 1.5.0-beta02, compileSdk 37.

## [0.0.1] - 2026-10-30

### Added
- Initial repository structure: `android/`, `windows-receiver/`, `driver/`, `docs/`.
- Apache-2.0 license.
- README and architecture notes.

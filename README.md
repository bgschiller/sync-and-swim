# sync-and-swim

An app for loading Shokz OpenSwim headphones with music and audiobooks.

## How to install

Download the latest release from the [releases page](https://github.com/bgschiller/sync-and-swim/releases). There are installers for Mac, Windows, and Linux. **Pick the file that matches your computer's processor** — downloading the wrong one is the most common cause of install problems.

### macOS

Most newer Macs (M1 and later) use Apple silicon, also called **arm64**. Older Intel-based Macs use **x64**.

| Your Mac | Download this file |
| --- | --- |
| Apple silicon (M1/M2/M3/M4 or later) | `Sync.+.Swim_<version>_aarch64.dmg` |
| Intel | `Sync.+.Swim_<version>_x64.dmg` |

Not sure which you have? Click the Apple menu  → **About This Mac**. If the line under the macOS name says **Chip: Apple M…**, download the `aarch64` file. If it says **Processor: Intel**, download the `x64` file.

To install:

1. Open the `.dmg` you downloaded.
2. Drag **Sync + Swim** into the **Applications** folder.
3. Right-click (or Control-click) **Sync + Swim** in Applications and choose **Open**, then **Open** again. (This one-time step is only needed the first time, because the app isn't code-signed.)

### Windows

Download `Sync.+.Swim_<version>_x64-setup.exe` (or the `.msi`) and run it.

### Linux

| Distro | Download this file |
| --- | --- |
| Debian / Ubuntu | `Sync.+.Swim_<version>_amd64.deb` |
| Fedora / RHEL | `Sync.+.Swim-<version>-1.x86_64.rpm` |
| Any (portable) | `Sync.+.Swim_<version>_amd64.AppImage` |

### Troubleshooting

**macOS asks me to install Rosetta.** You downloaded the Intel (`x64`) build on an Apple silicon Mac. Download the `aarch64` build instead (see the table above) — it runs natively and doesn't need Rosetta. Delete the old "Sync + Swim" app from Applications first, then install the new one.

**macOS says "Sync + Swim" is damaged or can't be opened.** This appears because the app isn't code-signed. Right-click (or Control-click) the app and choose **Open**, then **Open** again.

**"This item is on the disk image…"** That's just macOS telling you the app is still on the `.dmg`. Drag the app into the Applications folder and launch it from there, rather than opening it directly from the mounted disk image.

## How to use the app

![Sync and Swim main screen](./images/sync-and-swim-main.png)

There are three functions offered by the app:

1. **Load music** - Add music files to the headphones. The files are copied to the headphones, taking care that the file system timestamps match the alphabetical order of the files. This is important because the headphones play the files in the order of the timestamps.
2. **Cut audio files** - Cut audio files to a specific length. This is useful for cutting audiobooks into smaller parts that are easier to listen to during a swim. Otherwise, you may miss a part of the book and be unable to rewind by just a bit.
3. **Find your place** - Find your place in an audiobook. Sometimes the headphones turn on in your bag and you lose your spot. This feature helps you find your place in the book, then delete the files you've already listened to.

### Load music

![Load music screen](./images/load-music.png)

I find it useful to keep a folder on my laptop called "swimming-staging-area". I fill this folder with the music and audiobooks that I'll want to transfer. I can rename the folders so they show up in the order I want.

Each folder can be individually shuffled or sorted by name. The headphones also have a shuffle feature, but it's not one of the button combinations I've memorized, so this was easier for me. In this case, the shuffling happens once, at the time of transfer. Subsequent plays of the same folder will be in the same shuffled order.

You can optionally have the app delete the files from the destination before copying the new ones over. The default is to leave existing files in place, adding the new ones after any that were already there.

During transfer, characters that the headphones' FAT filesystem cannot accept (such as `:` in audiobook titles) are replaced with `_` in copied file and folder names. Trailing spaces and dots are removed, and reserved device names are prefixed with `_`. Source files are unchanged. If two selected files would have the same destination name, the transfer stops before copying or deleting anything so you can rename them first.

### Split while transferring

In **Load music**, enable **Split long tracks during transfer** and choose the minutes per chunk (default: 5). **Prefer cuts at silence** looks for a pause shortly before each cut; tracks without pauses are still split at the requested interval. FFmpeg and ffprobe must be installed.

Enable **Keep split files on this computer** and choose a save folder to retain the chunks in a new book subfolder for each run. Otherwise, temporary chunks are cleaned up after the transfer or an error. Original audio is unchanged. Tracks that do not need splitting keep their filenames and extensions, so already-split tracks do not gain another part suffix. All chunks are prepared and their names checked before replace mode deletes any audio on the headphones. If copying fails after preparation, saved chunks remain available.

### Cut audio files

![Split audio screen](./images/split-audio.png)

With only three buttons and no screen, there's no function on the OpenSwim headphones to skip back a few seconds. This can be frustrating when you're listening to an audiobook and you miss a bit.

This function of the app allows you to cut audio files into smaller pieces. There's a slight stutter when the headphones switch from one file to the next, but the app will try to identify silent points in the audio and cut there.

> Note: This function requires that [ffmpeg](https://www.ffmpeg.org/download.html) is installed and available on your PATH. You'll see an error message if it can't be found.
>  
> On Windows, it's easiest to just run `winget install FFmpeg` in a Command Prompt or Powershell window, no extra setup needed.

### Find your place

![Find your place screen](./images/find-your-place.png)

It's hard to know how far along you are in an audiobook on a device with no screen. If you lose your spot, you can use this tool to find where you left off. It proposes a sequence of files to listen to, and you click either "Yes, I remember this", "No, I don't remember this", or "Not sure". The app performs a binary search to find the right spot.

Once you've found the earliest-not-yet-completed file, you can optionally delete the earlier tracks.

This works best on audiobooks that are split into smaller pieces (with the "Cut audio files" function). If you have a handful of long files, the best this will do is find the right one.

## Contributing

This app is a side project for no money. I'm happy to accept pull requests and even feature requests, but no promises about when they'll be integrated. Some areas where I'd love help:

- Testing on Windows and Linux. I've only tried this on my Mac. Please add to these instructions if there are pieces missing.
- A better logo. This one is ugly, and looks out of place in the mac dock without rounded corners.
- Use ffmpeg via an FFI instead of a child process. I couldn't figure out how to make that work, but it would be nice to lift the requirement that a user has ffmpeg installed.
- Figure out code signing for the Mac and Windows apps. Whatever we can do (short of paying $99/year) to make the app easier to install for laypeople would be great.
- Make it prettier. I think this design is O-kay but not great. I'm not at all bothered if you can make improvements.

### How to build

This project is built using [Tauri](https://v2.tauri.app/). Follow the [Prerequisites instructions on the Tauri website](https://v2.tauri.app/start/prerequisites/) to install Rust and Node.js.

Once you have those installed, in any directory, with proper permissions, run the following to enable pnpm

```sh
corepack enable
```

Then in the cloned repository directory, run

```sh
pnpm install
pnpm tauri dev
```

This will start a hot-reloading development server. You can build the app for distribution with

```sh
pnpm tauri build
```

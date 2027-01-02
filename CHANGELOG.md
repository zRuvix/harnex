# What is new

## 0.3.0

For Windows and Linux. On macOS 0.2.8 is still the newest, until this one is built there.

- **A program and no web page:** the whole app is now Rust, drawn by [Rune](https://github.com/anomalyco/rune) on your graphics card. It looks the same and has every page it had. It no longer needs a web view, on any system, and closing the window gives back all of its memory while your agents go on beside the clock.
- **Everything moves:** pages come from the side of their tab, and the color of what is chosen travels to the next one. The list, the details and the terminals slide in and out, folders and steps unfold, and menus have a way out as well. All of it goes with springs, so it turns around when you press again halfway. **Motion** in the settings, or less motion in your system, turns it off.
- **No outlines:** what is chosen or in focus lies on a lighter color.
- **Gone:** Harnex no longer opens in a browser, and there is no `.rpm` any more. On Fedora and others take the AppImage. `harnex-server` still runs the agents without a window and has the API.

## 0.2.8

- **Claude Code and Codex run directly:** Harnex starts the program you installed and talks to it itself. Until now a small adapter from npm stood between them. That is gone, and with it the download at the first start and the need for Node.js. Chats, models and settings you have go on as they were, and more arguments you set under **How it is started** now reach the program itself.
- **Right in your folder:** an agent can work in the folder of your project itself, like Claude Code and Codex do on their own. Choose it below a new chat, or for a chat you have under **Where it works**. What it changes is there at once, is listed under Changes and can be undone. Otherwise each agent has a copy, as before.
- **Import old chats:** Harnex finds the chats you had with Claude Code and Codex in a project, also those from their own apps, and asks whether to import them. Each one goes on where you stopped.
- **Less to read:** what a setting does stands behind a small sign beside its name. Press it to see it.
- **Installer for Windows:** the pointer no longer jumps to the top left corner when Windows is set to bring it to the default button. It shows the terms, and installs once you agree to them.
- **A native app, first part:** Harnex is being built once more in Rust with [Rune](https://github.com/anomalyco/rune), without a web page. It looks the same, has no outlines and moves with springs. Chat, a new chat, Changes and Tasks are there. The other pages follow, and until then the installers still have the app you know. It is in `native/`.

  Both with a sample chat at 1180 x 780, the middle of five runs on a Linux server without a graphics card:

  | | Web page in Chromium | Native |
  |---|---|---|
  | Memory | 447 MB | 209 MB |
  | Memory without drawing | | 44 MB |
  | Until the first picture | 540 ms | 590 ms, with writing it to a file |

  Without a graphics card the processor draws, and that takes most of the native memory. The engine is in neither of them. Windows and a real window are not measured yet. `native/scripts/bench.py` measures it again.

## 0.2.7

- **Plans of Claude Code:** Harnex now asks Claude Code for its limits as numbers and no longer reads them out of its sentences. It is several times faster, knows when each window starts again to the minute, shows models that Max measures on their own, and says whether it is Max 5x or 20x. When you sign in as somebody else or change your plan, it notices with the next look. One slow program no longer leaves all the others at "Looking…".
- **While something loads:** the logo draws itself, when Harnex starts, when a page or your files are on their way and when it restarts for an update. The nine dots still mean that an agent is at work.
- **Hints of our own:** what a button does comes up in a small white bubble with an arrow, and no longer in the plain box of the system. Its keys stand beside it.
- **Edges between panels:** no white line any more when the mouse is over one.
- **No scrollbars:** text fields, long menus and a few other places still showed one. None is left, and everything scrolls as before.
- **Keep everything by itself:** a switch above your changes, and in the settings under Agents at work. What an agent changed goes into your project when it is done, without a press. You can still undo each one. When you edited the same lines, or in a race, it waits for you as before.
- **Updates:** when there is a newer Harnex, a button at the top right says so and shows what is new. On Windows it gets it, installs it and opens again. On macOS and Linux it leads to the download. You can turn off looking for it in the settings under Updates.
- **Very long files:** a change with a file of 96,000 lines, like a place from Roblox, froze the app for half a minute. It opens at once now, and so does one with thousands of small parts. **Files** shows texts up to 16 MB instead of 1.5 MB.
- **A chat keeps its model:** a chat in which you chose nothing took whatever its program had as its default at each start, and that changes when you use the program elsewhere. So it could suddenly think at xhigh or be another model. Now each chat gets its model and effort when it begins and keeps them. When its program goes to another model by itself, your next message goes to yours again, and when your model is gone the chat says so. What new chats start with changes only when you change it.
- **Your keys are encrypted on Windows:** API keys were in a file as plain text. Now only your Windows account can open them. Those you saved before are encrypted at the next start.

## 0.2.6

- **Opening a project:** a new page with your last projects as large tiles, each with its own sign. Any other folder you choose in the window of your system, or of the file manager that you put in its place. `Ctrl O` opens it.
- **Faster answers:** an agent gets to the model sooner, and many agents at once no longer wait for each other. Harnex looks at the files itself first, and asks Git only when something may have changed.
- **Lighter agents:** HarneX Agent needs less memory and fewer threads, and no hidden console on Windows.
- **While something is written:** a message no longer fails when a program writes a file in the moment that Harnex saves how the project looks.

## 0.2.5

- **A compact layout:** everything is smaller and closer together on a computer, so much more fits on the screen. The page of the browser is larger, and nothing covers it any more. On a phone it stays as it was.
- **Playing in the browser:** when you take control and press into a game, it gets your mouse like in any browser. You can turn without an end, nothing jumps, and Esc gives the mouse back.
- **Sounds:** a short tune when an agent has a question, is done or stopped with an error, and quiet ones for messages and the canvas for those who want them. Four kinds to choose from, with the volume and a button to try each one, in the settings under Sounds.
- **No more getting stuck after many pictures:** a program sends every picture of a chat along when it starts again. Pictures of pages are much smaller now, so long chats go on where they took minutes or never came back before.
- **When nothing comes:** after 90 seconds without a word from a program the chat tells you.
- **Start fresh:** a new conversation in the same chat, for when a program cannot go on. What it changed stays, and it is told what was said last. It is in the menu of a chat.

## 0.2.4

- **Which model it was:** under each answer there is the model that wrote it and how hard it thought. It stays there when you go on with another one.
- **Said once:** what an agent said on the way no longer stands there twice until it says something else.

## 0.2.3

- **Your mouse stays yours:** a page that takes the mouse for itself, like most games do, took the real one of your computer when an agent opened it. Now it gets one that only the page believes in.
- **The model of a chat:** what you chose for one chat showed up as the model of every other chat with the same program. Each chat keeps its own now.
- **Tabs:** an agent can have up to eight pages open. The plus opens a new one.
- **Better hands:** agents can drag, double click, use the right button, hold keys and point at places on maps, drawings and in games. The same works for you when you take control.
- **After a crash:** the browser starts again. What was left of the last one kept it from that before.
- **Look:** the glow around a page that is in use stays close to it.
- **The demo agent is gone.** Chats with it are still there to read. HarneX Agent and the programs on your computer do the work.

## 0.2.2

- **Discord:** turn it on under Settings, Discord, and your status shows what you do in Harnex and how many agents are at work. The name of the project is a switch of its own. Both are off until you turn them on.
- **Look:** the accent color is a light orange.
- **Opening again:** Harnex frees its data as soon as it closes, so opening it again right away works. Before, it could say that it is running already.
- **Browser:** it gets more time to start on a slow computer.

### Download

| System | File |
| --- | --- |
| Windows 10 and 11 | `Harnex_0.2.2_x64-setup.exe` |
| macOS, Apple silicon | `Harnex_0.2.2_aarch64.dmg` |
| Debian and Ubuntu | `Harnex_0.2.2_amd64.deb` |
| Fedora | `Harnex-0.2.2-1.x86_64.rpm` |
| Other Linux | `Harnex_0.2.2_amd64.AppImage` |

If you have 0.2.0, install this one over it. You also need Git. The files for macOS and Linux are built and tested by GitHub, but nobody has tried them by hand yet, so [say what you find](https://github.com/zRuvix/harnex/issues).

The files are not signed yet. Windows may say that it protected your PC: press **More info** and **Run anyway**. On macOS, allow it under **System Settings, Privacy & Security**. `SHA256SUMS.txt` has the checksums.

## 0.2.0

The first release. Run Claude Code, Codex, Antigravity, OpenCode, Pi and 16 more side by side on one project, and decide line by line what stays.

### Download

| System | File |
| --- | --- |
| Windows 10 and 11 | `Harnex_0.2.0_x64-setup.exe` |
| macOS, Apple silicon | `Harnex_0.2.0_aarch64.dmg` |
| Debian and Ubuntu | `Harnex_0.2.0_amd64.deb` |
| Fedora | `Harnex-0.2.0-1.x86_64.rpm` |
| Other Linux | `Harnex_0.2.0_amd64.AppImage` |

You also need Git. Harnex was tried on Windows. The files for macOS and Linux are built and tested by GitHub, but nobody has tried them by hand yet, so [say what you find](https://github.com/zRuvix/harnex/issues).

The files are not signed yet. Windows may say that it protected your PC: press **More info** and **Run anyway**. On macOS, allow it under **System Settings, Privacy & Security**. `SHA256SUMS.txt` has the checksums.

### What is in it

- **Chats and canvas:** each agent is the real program with a chat of its own. Wire two together and they share files, pictures and changes.
- **Changes:** everything an agent does waits for you. Keep it, undo parts of it, or send it back with notes on single lines. Then commit it and open the pull request.
- **HarneX Agent:** an agent of its own for any model: OpenRouter, Anthropic, OpenAI, Google, xAI, Ollama, or any address that speaks their language.
- **Race:** the same task to up to four agents or models at once, and the best one stays.
- **Second look:** another model reads a change before you keep it.
- **Servers:** add a VPS over SSH, and agents build, test and run things there.
- **In the tray:** close the window and agents go on. Harnex opens in under a second and rests at about 8 MB on Windows.

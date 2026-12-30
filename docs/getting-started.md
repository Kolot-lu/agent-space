# Getting started

This guide takes you from nothing to your first finished task. You do not need to be a
programmer, but you do need a project folder and one of the AI coding tools below.

## What Kolot Agent Space is

Kolot Agent Space (KAS) is an app on your computer that runs AI coding assistants for you.
You tell one assistant, the **coordinator**, what you want. It makes a plan and hands the
pieces to other assistants, the **workers**. Every worker reports back, and nothing is
accepted until you or the coordinator approves it.

KAS does not sell AI access. It uses the tools you already pay for and everything stays on
your computer.

## What you need

- A computer with macOS, Windows or Linux (see [Requirements](../README.md#requirements)
  for the exact versions).
- **One AI coding tool with an account:** Claude Code or Cursor. KAS can install it for
  you and guide the sign-in.
- **git** installed. With a git project, each worker gets its own copy of the files, so
  workers never overwrite each other.
- A folder with the project you want help with.

## 1. Download and open the app

1. Go to the [latest release](https://github.com/Kolot-lu/agent-space/releases/latest) and
   download the file for your system (the list is in
   [Install](../README.md#2-install-the-desktop-app)).
2. Unpack it and move the app to your applications folder.
3. Open it. **The first time your system will warn you** that the app is from an unknown
   developer, because the releases are not signed with an Apple or Windows certificate yet.
   This is expected. How to get past it:
   - **Mac:** open it once, then go to **System Settings → Privacy & Security** and click
     **Open Anyway**.
   - **Windows:** click **More info**, then **Run anyway**.

   More detail and other ways are in
   [The app is not signed yet](../README.md#the-app-is-not-signed-yet).
4. **On a Mac, you may see questions like "would like to access files in your Documents
   folder".** Allow only the folders where your projects live. Saying no is safe: an
   assistant just cannot see that folder. You can change your mind later in
   **System Settings → Privacy & Security → Files and Folders**.

## 2. Connect an AI tool

On the first start the app shows the AI tools it knows. Each one has a card:

- If the tool is already on your computer, the card says so. Use it, then sign in if asked.
- If it is not, press **Install** and follow the steps.
- When a card says **Ready**, that tool can be used. You need at least one.

You can also paste an API key instead of signing in (**Use an API key instead**).

## 3. Create your first project

Press **New project** and pick the folder your assistants should work in. If the folder is
not a git project yet, the app offers to set that up.

## 4. Start the coordinator and give it a job

1. In the project, start a coordinator and choose which tool and model it uses.
2. Write what you want in the feed, in plain words, for example:
   *"Add a search box to the product list."*
3. The coordinator plans, starts workers and reports back to you here. You can answer its
   questions in the feed at any time.

<!-- markdownlint-disable MD033 -->
<picture><source media="(prefers-color-scheme: dark)" srcset="../.github/assets/readme/feed-dark.png"><img src="../.github/assets/readme/feed-light.png" alt="The project feed: reports from the workers and a question that needs you" width="100%"></picture>
<!-- markdownlint-enable MD033 -->

## 5. Approve the work

When a worker finishes, its task moves to review on the task board. Open it to see the
summary and the files that changed, then:

- press **Approve** if it is right, or
- press **Send back with comment** and say what to fix.

Approved work is merged into your project. The coordinator can approve tasks too.

<!-- markdownlint-disable MD033 -->
<picture><source media="(prefers-color-scheme: dark)" srcset="../.github/assets/readme/tasks-dark.png"><img src="../.github/assets/readme/tasks-light.png" alt="A task in review, with its changed files" width="100%"></picture>
<!-- markdownlint-enable MD033 -->

## Staying in control

- **Needs you** (top bar): everything waiting for your answer, such as a question or a
  request to run something. With the default setting **Ask me**, an assistant asks before
  each action. Other modes ask less. Note: Cursor cannot ask before each edit, so in
  **Ask me** a Cursor assistant can only read.
- **Panic** (top bar, or `kas panic --yes` in a terminal): stops every running command and
  pauses all assistants at once. The app and your files stay as they are.
- **Costs and limits:** KAS itself is free and adds no charge. The work is billed to your
  Claude or Cursor account as usual. **Settings → Usage & limits** shows the limits each tool
  reports and how many tokens your assistants used. You can set a budget there: at 100% the
  assistants pause and you get a notification.

## Common problems

| What you see | What to do |
| --- | --- |
| The system refuses to open the app | See step 1. It is the unsigned-app warning. |
| A card is not **Ready** | Press the button on the card (**Install** or **Sign in**). Run `kas doctor` in a terminal to see what is wrong. |
| "The daemon was not found" | The helper program is missing. The app shows the command to install it; run it and press **Retry**. See [the README](../README.md#if-the-app-says-the-daemon-was-not-found). |
| Assistants cannot see a folder (Mac) | Allow the folder in **System Settings → Privacy & Security → Files and Folders**. |
| Everything seems stuck | Open **Needs you**: something may be waiting for your answer. Use **Panic** if you need to stop all work. |

## Where to go next

- [Install and run on a server](server.md): keep assistants working when your computer is off.
- [All documentation](README.md)
- Questions or bugs: [open an issue](https://github.com/Kolot-lu/agent-space/issues).

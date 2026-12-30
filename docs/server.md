# Run on a server or VPS (no desktop app)

The daemon and the agents run on the server and keep working when your computer is off.
You control them from the desktop app on your computer.

## 1. Check the server

You need Linux (x86_64 or arm64; Ubuntu 22.04, Debian 12, RHEL 9 or newer) with systemd,
`git` with your name and email set, and at least one agent CLI. macOS and Windows
machines can host the daemon too; the steps below are for Linux.

Agents can do on the server anything their user can do. Create a separate non-root user
for KAS and sign in to the server as that user (over SSH, not with `su`) for every step.

## 2. Install `kas`

Install the daemon as in [section 1 of the README](../README.md#1-install-the-daemon-kas), then install an agent
CLI and run:

```bash
kas doctor
```

## 3. Sign in to the agent CLI on the server

Sign in on the server, as the same user that runs the daemon:

```bash
claude auth login                        # Claude Code
NO_OPEN_BROWSER=1 cursor-agent login     # Cursor Agent
opencode auth login                      # opencode
```

Follow what the command prints; open any link in the browser on your own computer. For
Claude Code and Cursor Agent you can instead enter an API key in the app after pairing:
open a project on the server, then **Settings → Providers → Use an API key instead**.

For Claude Code, also download the adapter that KAS starts it with:

```bash
kas provider install claude
```

It prints the size before it downloads, and keeps the adapter in the KAS data folder.
Run it again after `kas update` to get a newer adapter. npm is not needed.

## 4. Start the service

```bash
kas service install
loginctl enable-linger "$USER"
```

The first command creates and starts a systemd user service. It listens on
`127.0.0.1:7420` only. The second keeps it running after you log out and starts it at
boot; `kas` does not do this for you (use `sudo` if your system asks). The service keeps
the `PATH` of the shell that installed it: if you install or move an agent CLI later,
run `kas service install` again.

```bash
kas service status
kas service logs
systemctl --user restart kas
systemctl --user stop kas
kas update                # installs the new release and restarts the daemon
kas service uninstall     # keeps the data in ~/.local/share/kas
```

`kas service install --system` creates a system-wide unit that runs as the user who runs
the command. Under `sudo` that is root, so it is refused unless you add `--allow-root`,
which lets the agents control the whole machine. Prefer the user service.

## 5. Connect from the app

Every way starts with a pairing code. On the server:

```bash
kas pair                  # full access
kas pair --view-only      # look, but do not change anything
```

The code works once and expires after 10 minutes. In the app on your computer open
**Settings → Devices → Add device**, choose a method, and check that the fingerprint
matches the one `kas pair` printed.

**SSH** (start here: nothing to open). Use it if you already sign in to the server with
an SSH key or agent; passwords are not supported. Choose **SSH**, enter `you@server` and
the pairing code.

**VPN or the same network.** Use it if both machines share a private network or a VPN.
On the server:

```bash
kas service install --bind 0.0.0.0:7420 --allow-remote
```

Choose **Same network / VPN**, enter the server's private address, such as
`ws://10.0.0.2:7420`, and the code. `0.0.0.0` listens on every interface, so block port
7420 from the internet with a firewall. Keep `0.0.0.0` rather than one address:
`kas pair` reaches the daemon through `127.0.0.1`.

**Peer to peer.** Use it if the server is behind NAT or you cannot use SSH. No port is
opened; the connection is encrypted and goes through a public relay when there is no
direct route. On the server:

```bash
kas service install --iroh
kas pair
```

Choose **Pair with code (P2P)** and paste the `kas://pair?…` link.

Then create a project: clone your repository on the server, click **New project** in the
app, pick the server, and choose the folder.

## 6. Security

- Do not open port 7420 to the internet. Use SSH, a VPN, or peer to peer.
  `--allow-remote` requires paired devices but does not encrypt the connection.
- To remove your computer: **Settings → Devices → Remove** on the server's card, and keep
  **Also revoke this computer's access on the device** ticked.
- To remove a computer you have lost or sold, run on the server:

  ```bash
  kas devices                              # name, permission, key, last seen
  kas devices revoke <name or key prefix>  # ends its open connection too
  ```

## Without the app

The command line can install and run the daemon, pair and revoke computers, check the
setup (`kas doctor`), stop all agents (`kas panic`), and back up or move data
(`kas backup`, `kas export`, `kas import`). It cannot create a new project (`kas import`
only brings one over from another machine), give agents tasks, or answer their
questions: for that you need the app.

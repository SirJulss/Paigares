# The home server

The home server keeps the notebooks of all your devices. Every device keeps its own full copy and
works offline; when it reaches the server, it sends what changed and fetches what the others
changed. Two devices can write on the same page offline and both keep their strokes.

The server runs in one of two ways:

- **Sync only (the default).** It keeps the notebooks and shows them in a browser, read only. It
  needs little memory and runs on a small machine (a NAS, a Raspberry Pi 5, an old laptop). The
  devices read handwriting themselves, if they have the models.
- **With AI (`--ai`, or `PAIGARES_AI=1` in Docker).** It also runs the two models (about 6 GB of
  RAM, 3 GB with the small ones). Devices without models (phones, Windows and Mac computers) have
  their handwriting read there, and any device can choose to let the server do it to save battery.
  Its pages can then also be written on in a browser.

Either way the server typesets the LaTeX PDF for devices without TeX.

## With Docker

```bash
git clone https://github.com/SirJulss/Paigares.git
```

```bash
cd Paigares && docker compose up -d
```

The notebooks, settings and models live in the `paigares-data` volume. To run the models on the
server, set `PAIGARES_AI: "1"` in `compose.yaml` and run `docker compose up -d` again; the models
are downloaded once (about 5 GB). The Docker image runs them on the CPU.

A pairing code, for a device or a browser:

```bash
docker exec paigares paigares pair
```

To update: `git pull`, then `docker compose up -d --build`.

## Without Docker

Install Paigares with `./install.sh` (see the README), then start the server:

```bash
paigares --hub
```

Add `--ai` to run the models there too. To start it with the computer, as a systemd user service:

```bash
mkdir -p ~/.config/systemd/user && cp deploy/paigares.service ~/.config/systemd/user/
```

```bash
systemctl --user enable --now paigares
```

```bash
loginctl enable-linger "$USER"
```

The last one keeps it running while you are logged out. A pairing code: `paigares pair`.

## Reaching it from everywhere: Tailscale

[Tailscale](https://tailscale.com) connects your devices in a private network that works from
anywhere, without opening a port on your router. The server is then only reachable from your own
devices.

1. Install Tailscale on the server and on every device, and log in with the same account.
2. On the server, find its name: `tailscale status` shows it, for example `homeserver`.
3. In the app on a device: **Settings → Sync**, server `homeserver` (or its `100.x.y.z` address),
   the pairing code, **Pair**.

The port is 8765 unless you changed it; the app adds it on its own.

**HTTPS (optional).** `tailscale serve --bg 8765` on the server makes it reachable as
`https://homeserver.<your-tailnet>.ts.net`, with a certificate. Enter that address in the app.

**Only over Tailscale.** Docker publishes the port on every network of the server. To allow only
Tailscale, publish it on the server's Tailscale address: in `compose.yaml`,
`"100.x.y.z:8765:8765"` instead of `"8765:8765"`. Without Docker: `paigares --hub --listen
100.x.y.z:8765`.

Do not open port 8765 on your router. Anyone could then try pairing codes. A code works once,
for ten minutes, and 20 wrong guesses void every open code, but Tailscale keeps strangers out
altogether.

## In a browser

Open `http://homeserver:8765` on any of your devices. The first time, enter a pairing code: from the
server (`paigares pair`), or from the app on a paired device (**Settings → Code for another
device**). The browser stays logged in.

`paigares devices` lists the paired devices and browsers, `paigares remove 3` removes device 3
(in Docker: `docker exec paigares paigares devices`). On the server's own screen, **Settings** does
the same.

## Backups

Everything is in one folder: `/data` in the Docker volume, or `~/Paigares` without Docker. Copying
it is a complete backup. Every device also has a full copy of the notebooks.

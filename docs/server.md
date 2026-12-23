# GigCraft Server

GigCraft in the browser. The server holds one GigCraft library and serves it to your band: open it on a phone, tablet or laptop, log in, and use your songs, charts and setlists – no app to install. Run it on a small computer at home, a NAS or a rented server, behind HTTPS.

## What works today

- **Library and songs**: browse and search songs, read charts.
- **Charts**: transpose, simple chords, chord diagrams for guitar, ukulele and piano (with the song's capo and tuning).
- **Song editing**: fields, chart, attached files, notes on songs.
- **Setlists**: view and edit.
- **Stage mode**: big chart, previous/next, up next.
- **Import**: upload a file (ChordPro, OnSong, text, BandHelper TSV, `.gigcraft` packages and more) or paste text.
- **Export**: text, ChordPro, PDF and `.gigcraft` packages as downloads.
- **Music reference**: circle of fifths, keys, scales, intervals, chords – in English and German.
- **Undo and redo**, and **users with roles**.

Not yet: MIDI, rig and audio (backing tracks, click) need hardware and stay in the apps. In stage mode, a leader's start, next and previous reach every signed-in browser at once, and band members see who is there (guests do not). The browser does not yet have the other parts of a live session in the apps: cues, ready state, scroll sync and suggestions.

Stage mode uses a WebSocket on the same address. Caddy and the setup below pass it through; another proxy has to forward the `Upgrade` headers, and behind HTTPS the server needs `--public-url` (the Compose setup sets it). Without it the stage still follows, by asking every second.

## How it is secured

- **HTTPS only.** The server itself speaks plain HTTP on `127.0.0.1` or on a private Docker network. [Caddy](https://caddyserver.com) sits in front, gets a certificate from Let's Encrypt by itself and redirects `http://` to `https://`. Never open port 8080 to the internet.
- **Logins with roles.** Every person gets a name, a password (at least 10 characters) and one role:

  | Role | May |
  |---|---|
  | `viewer` | read everything: songs, charts, chord diagrams, setlists, reference; export and download |
  | `member` | as viewer, and add, change and remove notes on songs |
  | `leader` | everything with the library: edit songs and setlists, import, upload files, stage mode, undo and redo |
  | `admin` | as leader, and manage users |

  The server checks the role on every request; the web page only hides buttons a role cannot use.
- **No open admin.** There is no default password and no sign-up page. The server does not start until an admin exists; you create the first one on the command line.
- **Passwords** are stored as Argon2id hashes in `users.toml` in the data folder (readable only by the server's user).
- **Sessions** use a cookie that scripts cannot read (`HttpOnly`), that is never sent from other sites (`SameSite=Strict`) and only over HTTPS (`Secure`, when `--public-url` starts with `https://`). Every change also needs a custom request header, so other sites cannot send changes in your name.
- **Rate limits.** Too many failed logins get a "try again later" (HTTP 429): 5 for one name from one address, 20 from one address whatever the names, and 50 for one name from all addresses together, each within 15 minutes. Wrong passwords from one address alone cannot lock anybody else out. Every client also has a general request limit, and the server runs at most 2 downloads and 2 uploads at a time.
- **No file paths from browsers.** Uploads and downloads go through the server's own temporary folder; commands that take a path on the server are refused over the web, and answers name files relative to the library. Uploads are limited to 50 MiB.
- **Nothing from other sites.** The page loads no third-party scripts, fonts or images, and a strict Content-Security-Policy keeps it that way.
- **Client addresses.** With `--trust-proxy` the server takes the client address from the proxy's `X-Forwarded-For` header (for the rate limits). Use it only when the proxy is the only way to reach the server, as in the Docker Compose setup below; otherwise anyone could send a made-up address. The Docker image does not trust a proxy by itself: `docker-compose.yml` passes `--trust-proxy`, and a plain `docker run -p 8080:8080` leaves it off.

## Quick start with Docker Compose

You need a machine with Docker, the Compose plugin and Buildx (part of Docker's own packages; some distributions package it separately as `docker-buildx`, and without it the build stops at the `--mount` option), a DNS name for it (for example `band.example.org`, an A and/or AAAA record pointing to the machine) and ports 80 and 443 reachable from the internet (on a home router: port forwarding).

1. **Get the code.**

   ```sh
   git clone https://github.com/its-sven/gigcraft.git
   cd gigcraft/apps/server
   ```

2. **Set your domain.** Create a file `.env` next to `docker-compose.yml`:

   ```sh
   GIGCRAFT_DOMAIN=band.example.org
   ```

3. **Put your library in place.** Copy your GigCraft library folder (the one with `gigcraft-library.toml`, `songs/` and `setlists/`) to `./library`, or let a sync tool such as Syncthing or the Nextcloud client keep it there. If the library lives elsewhere, point to it in `.env`: `GIGCRAFT_LIBRARY=/home/anna/Sync/GigCraft`. No library yet? Create one in the desktop or iPad app, or, with [Rust](https://rustup.rs) installed, from the repository root with `cargo run -p gigcraft-cli -- init apps/server/library`. The image does not contain `gigcraft-cli`. The server never creates one for you.

4. **Folder owner.** The server runs as user ID 10001 and must be able to write the library and `./data`:

   ```sh
   mkdir -p data
   sudo chown -R 10001:10001 library data
   ```

   If a sync tool on this machine writes the library, run the server as that user instead: add `GIGCRAFT_UID=1000` and `GIGCRAFT_GID=1000` to `.env` (the numbers from `id -u` and `id -g` of that user) and skip the `chown`.

5. **Build and create the first admin.** The first build compiles GigCraft and takes a few minutes.

   ```sh
   docker compose build
   docker compose run --rm gigcraft user add anna --role admin --data /data
   ```

   It asks for the password.

6. **Start.**

   ```sh
   docker compose up -d
   ```

   Open `https://band.example.org`, log in, and add your band on the Users page.

The GigCraft container is only on an internal Docker network: it has no port on the host and cannot reach the internet; only Caddy can talk to it. It runs as a normal user, with a read-only system and no extra privileges; it can write only the library, the data folder and a small `/tmp`. Uploads and downloads pass through `data/tmp` (the server creates it); you can empty that folder while the server is stopped.

## Running without Docker

```sh
cargo build --release -p gigcraft-server
sudo install target/release/gigcraft-server /usr/local/bin/
gigcraft-server user add anna --role admin --data ~/gigcraft-data
gigcraft-server serve --library ~/GigCraft --data ~/gigcraft-data \
  --public-url https://band.example.org
```

The server listens on `127.0.0.1:8080` by default. Put any HTTPS reverse proxy in front of it; with Caddy this is all it takes:

```caddyfile
band.example.org {
	encode zstd gzip
	reverse_proxy 127.0.0.1:8080
}
```

Add `--trust-proxy` when the proxy runs on the same machine and the server only listens on loopback. If you choose a non-loopback `--listen` without an `https://` public URL, the server warns that it must sit behind HTTPS.

**Just trying it on your own computer:** leave out `--public-url` and open `http://127.0.0.1:8080`.

To keep it running, a systemd service works well. Create a user for it (`sudo useradd --system gigcraft`), give it `/srv/gigcraft` and add `/etc/systemd/system/gigcraft.service`:

```ini
[Unit]
Description=GigCraft Server
After=network-online.target

[Service]
User=gigcraft
ExecStart=/usr/local/bin/gigcraft-server serve --library /srv/gigcraft/library --data /srv/gigcraft/data --public-url https://band.example.org --trust-proxy
Restart=on-failure
NoNewPrivileges=true
ProtectSystem=strict
ProtectHome=true
PrivateTmp=true
ReadWritePaths=/srv/gigcraft

[Install]
WantedBy=multi-user.target
```

Then create the admin as that user and start the service:

```sh
sudo -u gigcraft gigcraft-server user add anna --role admin --data /srv/gigcraft/data
sudo systemctl enable --now gigcraft
```

## Managing users

Admins manage users on the **Users** page: add people, change roles, set new passwords, remove people. An admin cannot remove or demote themself when they are the last admin. Everyone can change their own password after logging in.

On the command line (with Docker, write `docker compose run --rm gigcraft` instead of `gigcraft-server`, and `--data /data`):

```sh
gigcraft-server user add sam --role member --data ~/gigcraft-data   # asks for the password
gigcraft-server user list --data ~/gigcraft-data
gigcraft-server user password sam --data ~/gigcraft-data            # new password
gigcraft-server user remove sam --data ~/gigcraft-data
```

The password is read from standard input (one line), so scripts can pipe it in; in a terminal it is asked for without echo. The running server picks up these changes by itself. Use the command line for the first admin and when nobody can log in any more; for everything else the Users page is easier.

## Backups

The library is a plain folder of files, and the server keeps its own users in the data folder. Back up both, for example from `apps/server`:

```sh
sudo tar czf gigcraft-$(date +%F).tar.gz library data
```

A sync tool is not a backup: a song deleted on one device is deleted everywhere (it stays in the library's `.trash/` folder, though). The data folder holds password hashes – keep the backup private. Caddy's certificates do not need a backup; Caddy gets new ones.

## Updating

```sh
cd gigcraft
git pull
cd apps/server
docker compose build --pull
docker compose up -d
docker image prune -f          # optional: remove old images
```

Your library, users and certificates live outside the image and stay as they are. Without Docker: `git pull`, build again, restart the service.

## Troubleshooting

**Look at the logs first:** `docker compose logs -f gigcraft` and `docker compose logs -f caddy`.

- **The gigcraft container keeps restarting, the log says "no open admin".** Create the first admin (step 5), then `docker compose up -d`.
- **"Permission denied" on `/library` or `/data`.** The folders belong to someone else. See step 4: `chown` to 10001, or set `GIGCRAFT_UID`/`GIGCRAFT_GID`. Docker creates a missing folder as `root`, so create it yourself first.
- **The server cannot open the library.** `./library` (or `GIGCRAFT_LIBRARY`) must be the folder that contains `gigcraft-library.toml`, not its parent.
- **Caddy gets no certificate.** Check that the DNS name points to this machine (`dig band.example.org`), that ports 80 and 443 reach it from the internet (router, firewall), and that nothing else on the machine uses them. `docker compose logs caddy` shows the reason.
- **Login works, but you are logged out right away.** Open the server through `https://` and the exact name in `GIGCRAFT_DOMAIN`. The session cookie only works there.
- **"Too many attempts" (429).** Wait a few minutes. If everybody gets it at once, the server sees every request coming from the proxy's address: in your own setup, start it with `--trust-proxy` (and keep port 8080 closed to everyone but the proxy). During a download or upload it can also mean that two others are running: try again in a few seconds.
- **Changes from another device do not show.** Check that your sync tool has finished, then restart the server: `docker compose restart gigcraft`.
- **An upload fails with "too large".** Files are limited to 50 MiB.
- **Forgot the admin password.** `docker compose run --rm gigcraft user password anna --data /data`.
- **The build stops or the machine runs out of memory.** Compiling needs about 2 GB of RAM. Add `CARGO_BUILD_JOBS=2` (or `1`) to `.env` to compile less at once, add swap, or build on another computer with the same CPU type and copy the image: `docker save gigcraft-gigcraft | ssh band-server docker load`.
- **Test without a domain.** Set `GIGCRAFT_DOMAIN=localhost`: Caddy then uses its own local certificate, and the browser shows a certificate warning.

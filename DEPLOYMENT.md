# dufs deployment

- Host: `10.100.159.123`
- Directory: `/mnt/dufs`
- URL: `http://10.100.159.123:5001/`
- Service: `dufs.service` (systemd, enabled at boot)
- Run user: `zjyit`
- Files: `/mnt/dufs/data`
- Runtime config: `/mnt/dufs/config/config.yaml` (mode `0600`, Git ignored)
- Binary: `/mnt/dufs/bin/dufs`

This host has no Docker, so dufs runs as a native systemd service. It is built
from this checkout's 0.47.0 source and current `assets/` with the Rust toolchain
in `~/.cargo`, and it is served directly on port 5001.

The server is exposed over plain HTTP on a private network address. Put it behind
a trusted reverse proxy with TLS before using admin credentials on any untrusted
network.

## Update

Copy `Cargo.toml`, `Cargo.lock`, `src/`, `assets/`, `build-deploy.sh`, and
`dufs.service` to `/mnt/dufs`, then:

```sh
cd /mnt/dufs
sh build-deploy.sh
```

The script builds with `--locked`, replaces the binary atomically, restarts the
service, and checks the health endpoint. Dependencies must always match
`Cargo.lock`.

To change the unit itself:

```sh
sudo cp dufs.service /etc/systemd/system/dufs.service
sudo systemctl daemon-reload
sudo systemctl restart dufs
```

## Configuration

`/mnt/dufs/config/config.yaml` grants `admin` read/write on `/` and anonymous
read-only on `/`, and enables upload, delete, search, and directory ZIP at the
server level. Only the admin password's SHA-512-crypt hash is stored; the plain
password was generated once during provisioning and is kept out of Git.

The user management page creates, resets, and deletes accounts, and persists
changes atomically to `config.yaml`. The unit keeps `ProtectSystem=full` with
`ReadWritePaths` limited to `/mnt/dufs/data` and `/mnt/dufs/config`, so the write
path that account changes need stays available.

## Operations

```sh
sudo systemctl status dufs
sudo systemctl restart dufs
sudo journalctl -u dufs -n 100 --no-pager
```

The unit runs as `zjyit` with `NoNewPrivileges`, `PrivateTmp`, and `UMask=0077`.
Logs go to the journal; add `--log-file` to `ExecStart` if file logging is needed.

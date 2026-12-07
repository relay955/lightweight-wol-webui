## Lightweight WOL WebUI
A simple Wake-on-LAN web UI for Windows and Linux.

![img.png](img.png)
### Features
- Written in Rust for minimal memory usage
- JWT-based authentication: Login session maintains with periodic connections
- Runs in the system tray on Windows and in the foreground on Linux
- Simple user interface

### Execution
On Windows, extract the release zip and run the `.exe`.
On both platforms, the default URL is `http://localhost:25533`.

### Linux build and execution

On Linux, install stable Rust and Cargo, a C compiler and linker, and Node.js 24 with npm. From the repository root, run:

```sh
bash release.sh
```

The script builds for the host architecture and writes `target/lightweight-wol-webui-linux-$(uname -m).tar.gz`. Copy that archive to a compatible Linux machine if needed, then extract it into a writable directory and start the server there:

```sh
mkdir -p wol-webui
tar -xzf "target/lightweight-wol-webui-linux-$(uname -m).tar.gz" -C wol-webui
cd wol-webui
./lightweight-wol-webui
```

Run the executable from the extracted directory so Rocket can find `Rocket.toml` and `static/`. On first start the server creates `app.db` and writes the generated JWT secret to `Rocket.toml`. Press `Ctrl+C` to stop it. Use a runtime system with the same architecture and a compatible libc version.

### Docker deployment

Build the image on Windows and deploy it to a Linux server with the [Docker deployment scripts](docker/README.md).

### Configuration
Port number can be modified in the configuration file (Rocket.toml) if needed.

### Windows Agent
The standalone Rust Windows service agent lives in [agent/](agent/README.md).
It connects to a configured WSS endpoint without a tray icon or an interactive login.
See the agent guide for service registration, removal and logging.

### Caution
This program is designed to be used through a reverse-proxy when accessed from outside.  
Using this program exposed externally without TLS could result in password exposure.


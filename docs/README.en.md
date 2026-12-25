# Simlecraft

[Русский](../README.md) · [Build guide](../CONTRIBUTING.md) · [Security](../SECURITY.md)

Invite friends to a Minecraft Java Edition LAN world over the internet. This preview supports Windows x64 and macOS on Intel and Apple Silicon. Both the host and each guest install Simlecraft. No Minecraft mod or manual router configuration is required. Bedrock Edition is unsupported.

1. Install the Windows EXE or macOS PKG. Open Simlecraft from Start or Applications. Version 0.2.0 opens in a dedicated window. You can minimize it while playing. Closing it ends the session. Windows requires the [WebView2 Runtime](https://developer.microsoft.com/microsoft-edge/webview2/).
2. **Host** — Open a single-player world. Select **Esc → Open to LAN → Start LAN World**. In the Russian-language panel, enter the port shown in chat under **Порт мира**. Select **Создать приглашение** and share the code privately.
3. **Guest** — Choose **Подключиться**, paste the invitation, and click **Подключиться к миру**. Copy your local address into **Multiplayer → Direct Connection** in Minecraft Java.
4. **Host** — Select **Закрыть доступ** to revoke the invite and disconnect guests. Leave the world to stop Minecraft's own LAN server. **Выйти** closes Simlecraft.

Use compatible game versions and mod packs. Anyone with a valid invite can access the selected port, so share it only with people you trust. Back up your world first. Each invitation supports up to eight Simlecraft sessions, subject to Minecraft's own limits.

Simlecraft uses [iroh](https://docs.iroh.computer/add-a-relay) to establish encrypted connections and attempt a direct path. **Напрямую** means direct. **Через ретранслятор** means the connection uses a relay. Public relays can rate-limit traffic. For a dedicated relay, set the same HTTPS URL in the SIMLECRAFT_RELAY environment variable on all machines. Network latency and game performance vary.

Unsigned preview builds are created in the dist directory by the packaging scripts and as workflow artifacts on GitHub. Verify their origin and SHA-256 before installing. The project is distributed under the [MIT license](../LICENSE).

Not an official Minecraft product. Not approved by or associated with Mojang or Microsoft.

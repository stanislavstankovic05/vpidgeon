# vpidgeon

<img src="assets/pigeon.gif" alt="vpidgeon" width="140" align="right">

**Encrypted peer-to-peer terminal chat**

A messaging app written in Rust, where people chat with each other from the terminal or from a window. This was built for experimenting and learning purposes.

The lead needs a server (a small VM). It makes the ip exchange, and then it relays the connections: the lead connects through the VM to every member, because home routers often block a direct connection between two peers. The VM only passes the bytes along. Only the lead needs the VM. The others just need the app.

<br clear="right">

## Tutorial

One person is the **lead**: they start the chat, and they need a VM. Everybody else is a **joiner**, and just needs the app.

<img src="assets/gui.png" alt="The waiting, join and chat screens" width="100%">

### 1. Install the app

You need [Rust](https://rustup.rs) and git. Your system may also need a few tools:

- **Ubuntu / Debian:** `sudo apt install build-essential pkg-config libssl-dev`
- **Mac:** `xcode-select --install`
- **Windows:** the Visual Studio Build Tools ("Desktop development with C++"). The Rust installer asks for them.

Then:

```bash
git clone https://github.com/stanislavstankovic05/vpidgeon.git
cd vpidgeon
```

Open it in a window:

```bash
cargo run -- --gui
```

Or in the terminal:

```bash
cargo run
```

The first start takes a few minutes, because Rust has to build everything. Both versions can chat with each other.

In the terminal version, use the arrow keys and Enter in the menu. Esc goes back, and Tab switches between fields.

### 2. Join a chat

If somebody else is the lead, this is all you need. You don't need a VM or a `.env`.

1. Ask the lead for the **server ip:port**, the **code** and the **pre-shared key**.
2. Choose **Join** and write all three.
3. Press **Join** (Enter in the terminal). The chat opens when everybody is connected.

### 3. Set up the VM (only the lead, only once)

1. Create a VM on Google Cloud: `e2-micro`, region `us-central1`, `us-west1` or `us-east1`, Standard provisioning, Standard disk. Debian already has `python3`.

2. Open the ports 20000-29999 in the VM firewall. The app picks a random one for each chat, and nothing listens on the others:

   ```bash
   gcloud compute firewall-rules create vpidgeon-ports --direction=INGRESS --action=allow --rules=tcp:20000-29999 --source-ranges=0.0.0.0/0
   ```

3. Create an SSH key:

   ```bash
   ssh-keygen -t ed25519 -f ~/.ssh/vpidgeon_key -N "" -C vpidgeon
   ```

4. In the console open the VM, click Edit, and add the output of `cat ~/.ssh/vpidgeon_key.pub` under SSH Keys. Save.

5. Create the file `~/.config/vpidgeon/.env`:

   ```
   VM_IP=<external ip of the VM>
   VM_NAME=vpidgeon
   SSH_key=<full path to your home folder>/.ssh/vpidgeon_key
   ```

   `VM_NAME` is the user from the SSH key (the word after `-C`), not the name of the VM. The external ip can change when the VM is restarted, so check `VM_IP` then.

The app uploads the server to the VM and starts it by itself, so there is nothing to install there.

### 4. Start a chat (the lead)

1. Start the VM, and check that `VM_IP` is still right.
2. Choose **Direct chat** (2 people) or **Group chat** (up to 20 people).
3. The app shows the server ip:port, a code and a pre-shared key. Send the others the ip:port and the code. Give them the pre-shared key in person, never through the VM.
4. Everybody has to join within 100 seconds. A direct chat starts as soon as the second person joins. A group chat starts when the 100 seconds are over, or when it is full.

Every chat has a new port, code and key, so the old ones don't work again.

### If something doesn't work

| Message | What to do |
|---|---|
| `VM_IP missing in .env` | The lead has no `~/.config/vpidgeon/.env`, or the line is missing. See step 3. |
| `Couldnt connect to the vm` | The VM is stopped, or its ip changed. Update `VM_IP`. |
| `The vm refused the login` | Check `VM_NAME`, and that the public key is saved on the VM. |
| `Couldnt connect to the server` | Check the ip:port. If it is right, the 100 seconds are over or the ports are closed in the firewall. |
| `Wrong password, or the server closed without a list` | The code is wrong. |
| `Handshake failed` | The pre-shared key is not the same for everybody. |

### Build the .deb (Ubuntu / Debian)

This makes a package, so you can start the app with `vpdg` from anywhere. Build it on Ubuntu, in the project folder:

```bash
cargo install cargo-deb
cargo deb
sudo apt install ./target/debian/vpidgeon_*.deb
```

Then `vpdg` opens the terminal version, and `vpdg --gui` opens the window.

## How it works

The messages are encrypted end to end with [snow](https://github.com/mcginty/snow) (Noise protocol). The VM only passes the encrypted bytes between the peers. The addresses are saved in `~/.config/vpidgeon/peers.txt`.

In a group chat, every member is connected to the lead, and the lead sends the messages to the others.

The server config is `vm_env.template`. It is built into the app, and the app fills in the code, a random port, the timeout and the maximum number of peers, so there is nothing to change.

## TODO

- A settings page in the app for the VM (ip, name, ssh key, port), so the lead doesn't have to write the `.env` by hand.

## License

MIT, see `LICENSE`. The licenses of the crates it uses are in `THIRD_PARTY_LICENSES.md`.

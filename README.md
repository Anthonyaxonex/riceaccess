# Rice Access Setup Guide

Complete guide to installing and using Rice Access for remote robot connectivity.

## Prerequisites

- Linux system (Ubuntu/Debian recommended)
- Sudo access
- Internet connection
- RiceCore account credentials
- Robot entity ID
- RiceCore CA certificate file

## Quick Start (Automated Setup)

For automatic installation, use the provided setup script:

```bash
# Clone or download the repository
cd rice-access-master

# Run the automated setup script
./setup.sh
```

The script will:
1. Install system dependencies (libssl-dev, pkg-config, build-essential)
2. Install Rust toolchain (if not already installed)
3. Build Rice Access from source
4. Set network capabilities on the client binary
5. Configure your RiceCore credentials
6. Verify CA certificate
7. Optionally connect to a robot immediately

**Note:** You'll be prompted for your RiceCore email and password during setup.

## Manual Installation Steps

### 1. Install System Dependencies

```bash
sudo apt-get update
sudo apt-get install -y libssl-dev pkg-config build-essential
```

### 2. Install Rust

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
source $HOME/.cargo/env
```

### 3. Build Rice Access

```bash
cd /path/to/rice-access-master
cargo build --release
```

The binaries will be created in `target/release/`:
- `rice-access-client` - for connecting to robots
- `rice-access-server` - runs on robot (pre-configured)

### 4. Configure Credentials

Create `config.toml` from the example:

```bash
cp config.example.toml config.toml
```

Edit `config.toml` with your credentials:

```toml
[auth]
endpoint = "https://api0.ricerobotics.com/auth"
username = "your-email@domain.com"
password = "your-password"  # Or use RICECORE_PASSWORD env var

[mqtt]
ca_file = "access.ca.pem"
brokers = [
    "core0.tyo.ricerobotics.com",
    "core1.tyo.ricerobotics.com"
]
```

### 5. Install CA Certificate

You need the RiceCore CA certificate file. Place it in the rice-access directory:

- File should be named `access.ca.pem` (or update `ca_file` in config.toml)
- Contact your RiceCore administrator if you don't have this file

### 6. Set Network Capabilities

Grant the client permission to create network tunnels:

```bash
sudo setcap cap_net_admin+eip target/release/rice-access-client
```

## Usage

### Starting the Client

Connect to a robot using its entity ID:

```bash
cd /path/to/rice-access-master
./target/release/rice-access-client ENTITY_ID
```

Example:
```bash
./target/release/rice-access-client uG2342-FNC2P
```

### Multiple Robots

Connect to multiple robots simultaneously:

```bash
./target/release/rice-access-client ENTITY_ID1 ENTITY_ID2 ENTITY_ID3
```

Each robot will be assigned an IP:
- First robot: `172.20.0.2`
- Second robot: `172.20.0.3`
- Third robot: `172.20.0.4`
- etc.

### Verify Connection

When the client starts successfully, you should see:

```
[INFO] RiceAccess Client 3.0.3
[INFO] Authenticating as your-email@domain.com
[INFO] Authentication success
[INFO] Connect to broker: core0.tyo.ricerobotics.com
[INFO] ENTITY_ID secret: xxxxxxxxxx
```

Test connectivity with ping:

```bash
ping 172.20.0.2
```

You should see responses with ~400-600ms latency (varies by location).

### Retrieving the Robot Secret

The client automatically displays the robot's access secret when connected:

```
[INFO] uG2342-FNC2P secret: 7xseikjdqsek
```

Use this secret for SSH password authentication.

## Accessing the Robot

### SSH Access

```bash
ssh root@172.20.0.2
```

Password: Use the secret displayed by the client (e.g., `7xseikjdqsek`)

**Verified Working Example:**
```bash
# After starting the client and seeing the secret
ssh root@172.20.0.2
# Enter the secret as password when prompted
# Example robot system: NixOS 22.11 running on Linux 5.15.95
```

### Other Services

Once connected, you can access any service running on the robot:

```bash
# Web interface
http://172.20.0.2

# VNC
vnc://172.20.0.2:5900

# ROS Master
export ROS_MASTER_URI=http://172.20.0.2:11311

# Custom services on any port
telnet 172.20.0.2 PORT
```

## Troubleshooting

### "libssl.so.1.1: cannot open shared object file"

The pre-built binary requires OpenSSL 1.1. On newer systems (Ubuntu 22.04+), rebuild from source:

```bash
cargo build --release
```

### "Authentication failed"

Check your credentials in `config.toml`:
- Verify username is correct
- Verify password is correct
- Alternatively, use environment variable: `export RICECORE_PASSWORD="your-password"`

### "Invalid CA certificate"

Ensure you have the correct CA certificate file:
- Check `ca_file` path in `config.toml`
- Verify the file exists and contains a valid PEM certificate
- Contact RiceCore administrator for the correct certificate

### "Operation not permitted" when creating tunnel

You need to grant network capabilities:

```bash
sudo setcap cap_net_admin+eip target/release/rice-access-client
```

Or run with sudo (not recommended):

```bash
sudo ./target/release/rice-access-client ENTITY_ID
```

### Ping fails / 100% packet loss

Possible causes:

1. **Robot is offline** - Verify robot is powered on and connected to internet
2. **Wrong entity ID** - Confirm you're using the correct entity ID
3. **Server not running on robot** - The robot must be running `rice-access-server`
4. **Network firewall** - Check firewall isn't blocking MQTT ports (8883)

Wait a few seconds after starting the client for the connection to establish.

### Connection is slow

Latency depends on physical distance and routing through RiceCore brokers:
- Tokyo brokers: 400-600ms typical for international connections
- This is normal for tunneled connections
- Use compression for bandwidth-intensive operations

## Advanced Configuration

### Using Environment Variables for Password

Instead of storing password in config file:

```bash
export RICECORE_PASSWORD="your-password"
./target/release/rice-access-client ENTITY_ID
```

Update `config.toml`:

```toml
[auth]
username = "your-email@domain.com"
# password = ""  # Commented out - will use env var
```

### Running as a Service

Create a systemd service file `/etc/systemd/system/rice-access.service`:

```ini
[Unit]
Description=Rice Access Client
After=network.target

[Service]
Type=simple
User=YOUR_USERNAME
WorkingDirectory=/path/to/rice-access-master
Environment="RICECORE_PASSWORD=your-password"
ExecStart=/path/to/rice-access-master/target/release/rice-access-client ENTITY_ID
Restart=always
RestartSec=10

[Install]
WantedBy=multi-user.target
```

Enable and start:

```bash
sudo systemctl daemon-reload
sudo systemctl enable rice-access
sudo systemctl start rice-access
```

### Debug Logging

For detailed connection logs:

```bash
RUST_LOG=debug ./target/release/rice-access-client ENTITY_ID
```

Log levels: `error`, `warn`, `info`, `debug`, `trace`

## Network Architecture

```
Your Computer                    RiceCore Brokers                Robot Computer
┌──────────────┐                ┌──────────────┐                ┌──────────────┐
│              │  TLS/MQTT      │              │  TLS/MQTT      │              │
│ rice-access- │ ────────────>  │ Tokyo Core0  │ <────────────  │ rice-access- │
│   client     │                │ Tokyo Core1  │                │   server     │
│              │                │              │                │              │
│ 172.20.0.1   │                └──────────────┘                │ 10.240.1.x   │
│              │                                                │              │
│ tun0         │ <────── IP Tunnel over MQTT ──────────────>   │ tun0         │
└──────────────┘                                                └──────────────┘
      │                                                               │
      └─── Access robot at 172.20.0.2 ───────────────────────────────┘
           (SSH, HTTP, ROS, etc.)
```

- Client creates local TUN interface at `172.20.0.1/24`
- Server on robot uses `10.240.1.0/24` internally
- All traffic tunneled through MQTT over TLS
- Entity IDs route to specific robots

## Security Notes

- All connections use TLS 1.3 with client certificate authentication
- MQTT traffic is encrypted end-to-end
- Robot secrets change periodically
- Keep CA certificates secure
- Don't commit `config.toml` with passwords to version control

## Support

For issues or questions:
- Check robot status with your fleet administrator
- Verify entity ID is correct
- Review debug logs with `RUST_LOG=debug`
- Ensure robot has internet connectivity and rice-access-server running

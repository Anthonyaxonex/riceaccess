# Rice Access

IP tunneling over RiceCore

### Install

- Download binaries from [Releases](https://github.com/RiceRoboticsHK/rice-access/releases)
- Download `config.example.toml` from this repo as `config.toml` in the same directory & input credentials
- Copy RiceCore CA certificate to same directory (set `ca_file` name in `config.toml`)
- (Windows) Download `wintun.dll` from https://www.wintun.net/ to the same directory

### Running

- Linux: `setcap cap_net_admin+eip rice-access-client`
- macOS: requires `sudo`
- Windows: run as Administrator, requires `wintun.dll` in same directory

```
$ rice-access-client entityID [entityID...]
```

### Building

```
$ cargo build --release
$ docker run --platform=linux/amd64 -it -v .:/root rust:1-buster    ## Compile from Docker
```

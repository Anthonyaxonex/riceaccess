#!/bin/bash
set -e

# Rice Access Automated Setup Script
# This script automates the installation and configuration of Rice Access client

echo "=========================================="
echo "  Rice Access Automated Setup"
echo "=========================================="
echo ""

# Color codes for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Function to print colored output
print_success() {
    echo -e "${GREEN}✓${NC} $1"
}

print_error() {
    echo -e "${RED}✗${NC} $1"
}

print_info() {
    echo -e "${YELLOW}ℹ${NC} $1"
}

# Check if running on Linux
if [[ "$OSTYPE" != "linux-gnu"* ]]; then
    print_error "This script is designed for Linux systems only"
    exit 1
fi

print_success "Running on Linux"

# Step 1: Install system dependencies
echo ""
echo "Step 1/6: Installing system dependencies..."
if command -v apt-get &> /dev/null; then
    print_info "Using apt package manager"
    sudo apt-get update -qq
    sudo apt-get install -y libssl-dev pkg-config build-essential curl
    print_success "System dependencies installed"
elif command -v yum &> /dev/null; then
    print_info "Using yum package manager"
    sudo yum install -y openssl-devel pkgconfig gcc gcc-c++ make curl
    print_success "System dependencies installed"
else
    print_error "Unsupported package manager. Please install libssl-dev, pkg-config, and build-essential manually"
    exit 1
fi

# Step 2: Install Rust if not already installed
echo ""
echo "Step 2/6: Checking Rust installation..."
if command -v cargo &> /dev/null; then
    print_success "Rust is already installed ($(rustc --version))"
else
    print_info "Installing Rust..."
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y
    source "$HOME/.cargo/env"
    print_success "Rust installed successfully"
fi

# Ensure cargo is in PATH for this script
export PATH="$HOME/.cargo/bin:$PATH"

# Step 3: Build Rice Access
echo ""
echo "Step 3/6: Building Rice Access from source..."
print_info "This may take a few minutes..."
cargo build --release
print_success "Rice Access built successfully"

# Step 4: Set network capabilities
echo ""
echo "Step 4/6: Setting network capabilities..."
sudo setcap cap_net_admin+eip target/release/rice-access-client
print_success "Network capabilities set"

# Step 5: Configure credentials
echo ""
echo "Step 5/6: Configuring credentials..."

if [ -f "config.toml" ]; then
    print_info "config.toml already exists"
    read -p "Do you want to reconfigure? (y/N): " reconfigure
    if [[ ! $reconfigure =~ ^[Yy]$ ]]; then
        print_info "Skipping configuration"
    else
        rm config.toml
    fi
fi

if [ ! -f "config.toml" ]; then
    # Check if config.example.toml exists
    if [ ! -f "config.example.toml" ]; then
        print_error "config.example.toml not found"
        exit 1
    fi

    cp config.example.toml config.toml

    echo ""
    print_info "Please enter your RiceCore credentials:"
    read -p "Email: " email
    read -sp "Password: " password
    echo ""

    # Update config.toml with user credentials
    sed -i "s|username = \".*\"|username = \"$email\"|" config.toml
    sed -i "s|#password = \".*\"|password = \"$password\"|" config.toml

    print_success "Configuration file created"
else
    print_success "Using existing config.toml"
fi

# Step 6: Check for CA certificate
echo ""
echo "Step 6/6: Checking CA certificate..."

# Extract ca_file name from config.toml
CA_FILE=$(grep "ca_file" config.toml | sed 's/.*"\(.*\)".*/\1/')

if [ -f "$CA_FILE" ]; then
    print_success "CA certificate found: $CA_FILE"
else
    print_error "CA certificate not found: $CA_FILE"
    echo ""
    print_info "Please place your RiceCore CA certificate in this directory"
    print_info "Common filenames: access.ca.pem, RiceRoboticsCA.pem"
    echo ""
    read -p "Do you have the CA certificate file? Enter path (or press Enter to skip): " ca_path

    if [ -n "$ca_path" ] && [ -f "$ca_path" ]; then
        cp "$ca_path" "$CA_FILE"
        print_success "CA certificate copied to $CA_FILE"
    else
        print_info "Setup will continue, but you need to add the CA certificate before connecting"
    fi
fi

# Installation complete
echo ""
echo "=========================================="
echo -e "${GREEN}  Installation Complete!${NC}"
echo "=========================================="
echo ""
echo "To connect to a robot, run:"
echo "  ./target/release/rice-access-client ENTITY_ID"
echo ""
echo "Example:"
echo "  ./target/release/rice-access-client uG2342-FNC2P"
echo ""
echo "Once connected:"
echo "  - The client will display the robot secret"
echo "  - Robot will be accessible at 172.20.0.2"
echo "  - SSH: ssh root@172.20.0.2"
echo "  - Use the displayed secret as password"
echo ""

# Optionally start the client
read -p "Do you want to connect to a robot now? (y/N): " connect_now
if [[ $connect_now =~ ^[Yy]$ ]]; then
    read -p "Enter robot entity ID: " entity_id
    if [ -n "$entity_id" ]; then
        echo ""
        print_info "Starting Rice Access client..."
        echo "Press Ctrl+C to stop"
        echo ""
        ./target/release/rice-access-client "$entity_id"
    fi
fi

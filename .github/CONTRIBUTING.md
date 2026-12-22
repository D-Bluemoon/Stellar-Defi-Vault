# Contributing to Stellar-Defi-Vault

## Welcome! 👋

First-time contributors, thank you for considering contributing to this project! This document will help you get started.

## First Steps

1. **Read the Code of Conduct**: See `CODE_OF_CONDUCT.md` for our community standards.
2. **Fork the Repository**: Create your own copy of this project.
3. **Read the Contributing Guidelines**: This file covers the workflow and requirements.

## Welcome Flow

### Welcome Comment
When a new contributor opens their first issue or pull request, maintainers will post a welcome comment:

```
@new-contributor welcome to Stellar-Defi-Vault! 🎉

We're excited to have you join our community. Here's how to get started:

1. Read our [development setup guide](#development-setup)
2. Look for good first issues labeled `good first issue`
3. Check the [contributor license agreement](#cla)
4. Introduce yourself in the #introductions channel
```

### Contributor License Agreement (CLA)
Before your first contribution, you'll need to sign our CLA. Click the link to sign:
- [Contributor License Agreement](https://example.com/cla)

## Development Setup

### Prerequisites
- Rust toolchain (1.81.0 or newer)
- `wasm32-unknown-unknown` target
- Node.js (for TypeScript scripts)

### Setup Commands
```bash
# Clone your fork
git clone https://github.com/YOUR-USERNAME/Stellar-Defi-Vault.git
cd Stellar-Defi-Vault

# Add upstream remote
git remote add upstream https://github.com/Rickyy1017/Stellar-Defi-Vault.git

# Install Rust toolchain
rustup toolchain install 1.81.0
rustup default 1.81.0

# Install targets
rustup target add wasm32-unknown-unknown

# Install dependencies
cargo update

# Run tests
cargo test --features testutils
```

### First Pull Request
1. Look for issues labeled `good first issue`
2. Comment on the issue to claim it
3. Create a branch from `main`: `git checkout -b feat/short-description`
4. Make your changes
5. Run `cargo fmt && cargo clippy -- -D warnings`
6. Submit a pull request targeting `main`

## Contributor Recognition

### All Contributors
All contributors are recognized in the `[All Contributors](https://allcontributors.org/)` profile. To get added:
- Open a pull request with a new feature or bug fix
- Help with triaging issues
- Improve documentation
- Add tests

The project uses [all-contributors](https://allcontributors.org/docs/en/index) to automatically generate a contributors table.

### Contributor Table
The contributor table is automatically generated in the README. See the `.all-contributorsrc` configuration for format details.

## Questions?
- Open an issue with the `question` label
- Ask in the `#development` channel on Discord
- Email the maintainers at `maintainers@example.com`

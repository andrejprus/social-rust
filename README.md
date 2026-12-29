# SocialRust

SocialRust is a social network built with Laravel for Rust, Inertia, React, TypeScript and Tailwind CSS. SQLite is its only database. The project is at an early stage: the application skeleton is in place and accounts are being built.

## Requirements

- Rust 1.99 or newer
- Node.js 22.18 or newer
- A local SMTP server such as Mailpit, for account emails

## Getting started

```sh
cp .env.example .env
cargo run -- key:generate
npm ci
cargo run -- migrate
npm run dev
```

The application listens on `127.0.0.1:3010` and Vite on port `5273`. Set `APP_URL` in `.env` to the address you open in the browser.

## Changelog

**Current version 01.05**

### 2026-12-29

#### Setup

- **01.05** · The Vite development server now uses port 5273.
- **01.04** · Fixed the continuous integration workflow file.
- **01.01** · Switched the database to SQLite and removed the Redis and SQS features.
- **01.00** · Created the project from the official Laravel for Rust starter application.

#### Documentation

- **01.03** · Added a versioned changelog, kept in CHANGELOG.md and the README.
- **01.02** · Replaced the starter README with a description of SocialRust and setup steps.

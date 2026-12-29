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

The application listens on `127.0.0.1:3010` and Vite on port `5175`. Set `APP_URL` in `.env` to the address you open in the browser.

## Changelog

### Unreleased

- Created the project from the official Laravel for Rust starter application.
- Switched the database to SQLite and removed the Redis and SQS features.

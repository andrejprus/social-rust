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

**Current version 01.15**

### 2026-12-29

#### Design

- **01.15** · Empty states for sections that are not built yet.
- **01.14** · Top bar, side columns and feed layout with light and dark themes, usable on phones.

#### Profile

- **01.13** · Profile page with cover, photo and tabs.
- **01.12** · Edit your name, email address and profile photo, or delete your account.

#### Authentication

- **01.11** · Two-factor authentication with an authenticator app and recovery codes.
- **01.10** · Password confirmation before sensitive settings, password change and log out of other sessions.
- **01.09** · Forgotten password reset by email.
- **01.08** · Log in with "Remember me", log out, and rate-limited sign-in.
- **01.07** · Registration with first and last name, optional birth date and gender, and email confirmation.

#### Localization

- **01.06** · The interface is in English, and every text lives in one translation file per language.

#### Setup

- **01.05** · The Vite development server now uses port 5273.
- **01.04** · Fixed the continuous integration workflow file.
- **01.01** · Switched the database to SQLite and removed the Redis and SQS features.
- **01.00** · Created the project from the official Laravel for Rust starter application.

#### Documentation

- **01.03** · Added a versioned changelog, kept in CHANGELOG.md and the README.
- **01.02** · Replaced the starter README with a description of SocialRust and setup steps.

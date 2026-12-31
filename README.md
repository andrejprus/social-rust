# SocialRust

SocialRust is a social network built with Laravel for Rust, Inertia, React, TypeScript, Tailwind CSS 4, SCSS and Tabler icons, with server-side rendering. SQLite is its only database; Redis holds sessions, cache, locks, rate limits and the queue. The project is at an early stage: accounts, friends, circles, following, people search, privacy and posts are in place.

## Requirements

- Rust 1.99 or newer
- Node.js 22.18 or newer
- Redis 6.2 or newer (or Valkey), for sessions, cache, locks, rate limits and the queue
- A local SMTP server such as Mailpit, for account emails

## Getting started

```sh
cp .env.example .env
cargo run -- key:generate
npm install
cargo run -- migrate
npm run dev
```

The application listens on `127.0.0.1:3010` (change `SERVER_PORT` in `.env`) and Vite on `127.0.0.1:5273`. Set `APP_URL` in `.env` to the address you open in the browser. When it is an HTTPS address served by a local proxy, forward `/__vite` (including WebSocket upgrades) on that host to port `5273`, so assets and hot reload come from the same origin.

## Redis

`.env` sets `SESSION_DRIVER`, `CACHE_STORE` and `QUEUE_CONNECTION` to `redis`. Give the application two database numbers of its own (`REDIS_DB` for sessions and queued jobs, `REDIS_CACHE_DB` for the cache), a `CACHE_PREFIX` and a queue name (`REDIS_QUEUE`): queue keys carry no prefix, and `cache:clear` empties the whole cache database, reset links and rate limits with it. Nothing in Redis is needed to rebuild the data, which lives in SQLite.

While Redis does not answer, requests are refused with status 503, a translated page and a way to try again; nothing is served without sessions or limits. `GET /api/health` answers 503 then and logs the reason, `/up` only says that the application boots. Turn on append-only persistence (`appendonly yes`) on a server whose queued jobs must survive a restart.

Jobs are pushed to Redis after the SQLite commit that asks for them. `jobs:recover`, run by the scheduler every five minutes, asks again for what was lost between the two: unsent confirmation emails of the last hour, posts that were never announced and unfinished changes of older posts. A lost password-reset email cannot be rebuilt, since only a hash of its token is stored; the person asks for another.

Lists' totals, feed choices and sources, default audience, reaction and poll numbers and link cards are cached in Redis for a short time, for the reader who asked, and read again as soon as what they were read from changes. Whether somebody may see something is never cached. The same forms sent twice at once take turns, and SQLite decides the outcome.

To move a running installation from the database drivers: stop the web server and the scheduler, run `cargo run -- queue:work database --stop-when-empty` until the `jobs` table is empty (delayed jobs included), change `.env` and start everything again. Everybody signs in again.

## API

The external API is versioned: `GET /api/v1/version` and `GET /api/v1/health`. The unversioned `/api/version` and `/api/health` answer the same.

## Demo accounts

`cargo run -- db:seed` creates or updates `user1@example.com` to `user10@example.com`, all with the password `password`, for trying the screens locally. It refuses to run when `APP_ENV` is `production`.

## Mail

Locally, mail goes unencrypted to the server on `SMTP_HOST` and `SMTP_PORT`. For a server elsewhere set `SMTP_ENCRYPTION` to `starttls` or `tls`, with `SMTP_USERNAME` and `SMTP_PASSWORD`; a login is never sent unencrypted.

## Signing in

One field takes the email address or the current handle, the other the password; a leading `@`, spaces around the text and capitals in a handle or in the domain of an address do not matter. “Remember me” lasts 30 days at the longest (less where `SESSION_ABSOLUTE_HOURS` is shorter) and the form says what that means on a shared computer. A sign-in form sent from a tab that was left open while another tab signed in changes nothing and says so.

Three counters protect the form, each a sliding window of 15 minutes: every sending from one network (`LOGIN_SOURCE_LIMIT`, 50), every try of one typed address or handle whoever sends it (`LOGIN_INPUT_LIMIT`, 20, and at most 5 a minute from one network), and the wrong passwords of one account, by address and handle together (`LOGIN_FAILURE_LIMIT`, 10). The first two answer with a pause and the time left, which the form counts down without sending anything by itself; the third is never announced. A completed sign-in, the second factor included, ends the account's run of failures. Each counter has its own `_MINUTES` setting.

A wrong pair, an unknown name, a frozen account and a full limit on an account all get the same answer; only the log says which, and never with what was typed. Each copy of the form can be sent once: a second delivery of it is told how the first went, a form older than two hours or from another session is refused, and a failure of the application itself is answered as temporary, never as a wrong password. A request that was still running when the browser signed in or out cannot put the old session cookie back. A program that asks for JSON gets `invalid_credentials` (422), `login_throttled` (429 with `Retry-After`), `challenge_required`, `signed_in` with `next_path` (200) or `temporary_unavailable` (503). `POST /login/cancel` gives up a sign-in that is waiting for its second factor.

A sign-in by password or second factor is stored in one transaction: the record of the sign-in (`login_events`), the browser and the session row, after the account is read again. A failure leaves nothing signed in, and one sending of the form lets in once. Staying signed in is offered to accounts whose address is confirmed. Where two tabs send two accounts at the same moment, one of them gets in.

## Sessions

Every sign-in has a record (`device_sessions`): the kind of browser and system, a masked address, when it was issued and last used, and why it ended. A request whose record is ended is refused, remembered browsers included, so ending a session does not depend on the session store. A session idles out after `SESSION_LIFETIME` minutes and ends at the latest `SESSION_ABSOLUTE_HOURS` (720) after the password was entered; a remembered browser stays listed until then. Ended records are removed after `SESSION_RECORD_KEPT_DAYS` (90). Barring an account or letting it back in ends every session made before.

Settings, Sessions lists them with filters by activity, browser and staying signed in. There the owner ends one session remotely, which also refuses that browser's remember cookie and stops pushing to it, or all the others with the password. No location source is configured, so the region reads as unknown.

Five minutes before a deadline the page warns and offers to stay logged in, which moves the idle deadline only. Logging out in one tab takes the other tabs to the sign-in screen, signed-in pages are sent with `Cache-Control: no-store` and history is encrypted and cleared, so Back shows nothing private. After a session ends, signing in again leads back to the page asked for.

The security, two-factor and account deletion screens, their changes and ending another session ask for the password again after `FRESH_AUTH_MINUTES` (15), with a code where two-factor authentication is on; a change that was held back for this has to be repeated. Logging out all other sessions takes the password in its own form. An account has at most `MAX_SESSIONS` (10, `0` for no limit) open sessions; a further sign-in first chooses which one it replaces. Two-factor authentication is set up only with a confirmed email address; turning it off stays possible. A sign-in from another browser of an account that was used before is noted in the account's notices, and mailed only to a confirmed address.

A new email address is first agreed to from the present mailbox with a mailed code (not asked of an account whose address was never confirmed) and then proved with a code from the new one; only then does it become the login. A change has to be finished within `EMAIL_CHANGE_HOURS` (24) and a code works for `CODE_MINUTES` (30). The answers are the same whether or not the new address belongs to another account. The left address is mailed a signed link that stays valid for `EMAIL_REVERT_DAYS` (7): sending its form restores the address, signs everybody out, switches the password off, mails a reset link and freezes credential changes for 24 hours. Until then no other account and no new sign-up can take the left address. An address that was never confirmed gets no such link. Backup addresses (each proved by its own code) receive the security notices and can be swapped with the main address by one code from the present one; they never sign anybody in. A backup mailbox that refuses mail for good has to be proved again. A phone number in E.164 form may be kept; it is never verified, shown only by its last digits and nobody is found by it. The security page lists the changes of the address with filters by type, stage and dates, and checks new addresses and numbers while they are typed.

## New passwords

Sign-up, reset and the password change in settings apply one policy, set by `PASSWORD_MIN_LENGTH` (15, never below 8), `PASSWORD_MAX_LENGTH` (128), `PASSWORD_MAX_BYTES` (512, at least four for every character) and `PASSWORD_REVEAL_SECONDS` (10). Length is counted in Unicode characters, spaces included, and no mix of letters, digits or signs is required. A password may not be, whole, the address of the form or, where the owner is known, the account's address or handle; names and the part of an address before the `@` are allowed. It may not be one of the common passwords in `src/domain/passwords/common-passwords.txt`, compared exactly as typed; the origin and licence of the list are in the file beside it. A policy that makes no sense stops new passwords only: nothing else, signing in included, depends on it, and passwords chosen earlier keep working. An unusable reveal time is taken as 10 seconds. The reveal time holds for every password field, and a shown or typed password is emptied when the session ends. A password over the limit, or its repeat, stays in its field and the form is not sent.

A form shows the requirements under the label before anything is typed, judges length and the address as you type without sending anything, and counts what was used. A shown password is one field at a time and hides after `PASSWORD_REVEAL_SECONDS`, on leaving the tab or on sending. Pasting and password managers work; text with a line break is refused rather than joined. The fields are emptied when the page is left. After a refused form the first wrong field takes the focus, and only the refused secrets are emptied.

## Password storage

Passwords are stored as Argon2id (version 19, 19 MiB of memory, 2 passes, 1 lane, a random salt for each), so every byte of a password counts. Older bcrypt hashes (`BCRYPT_ROUNDS`) are still checked. A stored hash is checked if it is bcrypt, or Argon2id within 64 MiB of memory, 5 passes and 4 lanes; any other text opens nothing and is left as it is. Hashing, the bcrypt part included, runs off the request threads, no more at a time than there are cores, and a check takes the same work whatever form the account's hash has, or when there is no account; it never spends less on bcrypt than a cost of 12, whatever `BCRYPT_ROUNDS` says. The address and handle are read again while a new password is stored, so one changed meanwhile cannot become the password.

A bcrypt hash, or a cheaper Argon2id one, is written again only after the whole sign-in has passed: the password, the account's standing and, where it is on, the second factor. The write replaces the hash only while it is still the one that was verified, so a password changed or reset in between wins, and it never lowers the cost. Because sessions are tied to the hash, the other devices of the account are signed out once and recorded as such; the date of the last password change does not move. With two-factor authentication the password is no longer at hand after the code, so it is asked for once more (and can be put off), and confirming the password later renews the hash as well.

A password is taken as typed, spaces included, and never trimmed; a line break is refused. Where a signed-in owner has to give the present password (changing it, confirming it, ending the other sessions, deleting the account) the tries are limited to 5 a minute per account. A change of password checks the present one before it says anything about the new one, and stores the new hash, its date, the end of the reset links and of the other sessions together, only while the present password is still the one that was checked.

## Password reset

Reset links have the form `/reset-password/{public id}#token=...&email=...`, so the token stays out of request logs. A link works once: its row is claimed in the same SQLite transaction that stores the new password hash. The token's keyed hash lives in the cache, so keep `CACHE_STORE` a shared store (`redis`). Emptying the cache only invalidates open links.

## Account recovery and sign-in records

Somebody who lost the mailbox of an account leaves a request at `/account-recovery`; it changes no account. `recovery:list` shows the requests and `recovery:handle {id}` closes one. When `RECOVERY_ALERT_EMAIL` is set, each new request is announced there by number only.

`auth:prune` runs daily and removes reset links `PASSWORD_RESET_KEPT_DAYS` (30) after they ran out, handled requests after `RECOVERY_REQUEST_KEPT_DAYS` (180), browsers that have not signed in for `LOGIN_DEVICE_KEPT_DAYS` (365) and security notices after `SECURITY_NOTICE_KEPT_DAYS` (365). Open requests stay.

## Terms and consent

Sign-up records the versions of the terms and the privacy policy that were agreed to, and the newsletter consent with its time. After `TERMS_VERSION` in `src/domain/registration.rs` changes, members are asked to agree again at `/consent`; logging out and deleting the account stay open.

## Email confirmation

A new account confirms its address from the link in the email before it can go on. Until then it sees what a signed-out visitor sees of other people, plus its own content: what is shared with members stays closed, and it cannot reply. `npm run dev` also runs the queue worker, which sends these messages, and the scheduler. Set `PENDING_ACCOUNT_DAYS` to give new registrations a deadline to confirm; it is unset by default, so there is none. Once a day `accounts:purge-unverified` counts registrations past their deadline. It only reports: no account is deleted unless an operator runs `accounts:purge-unverified --delete`. Links are built from `APP_URL`, so it must be the public address. In production run `queue:work` and `schedule:work` (or `schedule:run` from cron).

## Friends

One row per pair records a friendship, and one row per pair records a request, which whoever asks next writes over; `src/domain/friends` holds the rules. A request lapses after `FRIEND_REQUEST_EXPIRY_DAYS` (90), a declined person waits `FRIEND_REQUEST_COOLDOWN_DAYS` (30) before asking again, at most `FRIEND_REQUEST_PENDING_LIMIT` (100) may wait at once and more than `FRIEND_REQUEST_BURST_PER_HOUR` (20) attempts in an hour are refused and recorded as mass sending. A decline is never told: the sender gets the same neutral answer as for a pause, a closed setting or a block. `friends:expire-requests` runs daily to tidy lapsed requests. Parts of a profile can be shown to friends only, and ending a friendship closes them at once. No email is sent about friendships.

`/friends/requests` lists what waits, was sent or was put off; a request can be asked from a profile, carries a short note without links and can be taken back, refused (with or without allowing another) or postponed to a date. `/settings/friends` holds who may ask (every member, friends of friends, nobody), a pause for all new requests, who sees the friend list, whether friends may pass one's profile on and the list of refused people. `/friends` lists friends, pinned ones first, with filters by circle and by when the friendship started; each friend has a private nickname, note, reminder, pin, post mute and anniversary switch, and ending the friendship shows what changes first. Two friends can be introduced: they become friends only when both agree, within `INTRODUCTION_EXPIRY_DAYS` (30). `/u/{handle}/friends` shows a friend list as far as its owner shares it. A quiet restriction (see Blocking) keeps a person's requests and introductions out of the way without telling them. The page of one friend shows the posts that involve both (written, co-signed or mentioning them) as far as the reader may open them, with the pictures of public ones; it closes with the friendship. The list can be ordered by the last time in touch, and up to three friends without an exchange for 90 days are offered under "Get back in touch"; both count only posts, named replies and named reactions the reader can see.

## Circles

`/circles` holds private lists of friends: a name, a color, a symbol, batches of members, moves between circles, the friends in none, a comparison, new circles made from two, a membership history and undo of the last change. Only the owner ever learns of a circle. A restricted circle limits its members to what is open to everyone or to all members; a circle can take every new friend. Anything that would show somebody more asks for agreement first. When a circle is deleted, rules naming it use a chosen replacement or lose its permission while keeping its exclusions.

## Following

Following is separate from friendship: neither starts nor ends the other. Under Settings, Friends an author lets every member follow, approves followers one by one or accepts nobody, and may let friends follow without approval. A refusal is never told. `/following` lists followed authors, followers, mutual follows and requests with filters; a follow can be paused (until a day or until resumed), narrowed to topics of the portal, reposts hidden, or ended in a batch, optionally keeping the list in the browser. The feed honours these choices. The follower lists are closed by default and can be opened to all members, friends or chosen circles; signed-out visitors never see them. `/starter-sets` holds public sets of authors that can be previewed and followed all at once or in part, with the result shown per author.

## Invitations

A member invites somebody from `/invitations`: by email to one address, with a link that has no address, or with a company code for the domain of their own confirmed address (at most `INVITATION_DOMAIN_USES`, 25, people). Each has a language, an optional greeting without links, a term of 1, 7 or 30 days and a place it leads to: the sender's profile or one of their posts. Only a hash of the code is stored. A new link stops the previous one and keeps the uses already counted; an invitation can be withdrawn at any time, and a printable postcard carries a QR code made by the application itself.

Sending by mail is off until `INVITATION_MAIL_ENABLED=true`. The sender sees the mail first; it leaves through the queue, at most `INVITATION_DAILY_MAIL` (20) a day per member and `INVITATION_DAILY_PER_ADDRESS` (2) a day per address, and once more as a single reminder halfway through the term. The sender is told the same whether or not the address has an account, and nothing about a decline, a block or a refusal of mail. Demo accounts are never written to.

Whoever opens a link sees the sender's name, photo and greeting before signing in, and can register, log in, decline without a name or, where the invitation was made for an address, stop invitation mail from that sender to it (from anybody, when they came through the mail itself). A new account keeps the invitation through email confirmation and the questionnaire. Accepting asks separately whether the sender may learn who came; only then are they named and sent a friend request. `invitations:maintenance` runs hourly, sends reminders and deletes invitations that ended more than 30 days ago.

## Online status

Under Settings, Online status a member chooses who sees that they are online: every member, friends, chosen circles or nobody, which is where everybody starts, minus single people left out. A browser in view and in use reports once a minute; what it reports lives in Redis and runs out by itself after 150 seconds, so a lost connection never leaves anybody online. Input within five minutes reads as online, older as away. Several browsers count together, one can be left out, and signing out of one drops only that one. A status can be set by hand (online, do not disturb, away with a reason, invisible), and ready hours follow the owner's time zone, daylight saving included. Everybody who may not see a status gets the same "Status not shown" as for an account that does not exist; nobody is told a moment, only "within the last hour, day or week". `/friends/presence` lists friends by status. Marks on screen are read in batches by polling, and only while visible; there is no push channel.

## Getting started tour

Finishing the questionnaire opens `/welcome`: a greeting, whom to follow (from public posts, shared interests first), following against friendship with two examples, a privacy check, what the audience icons mean, a first post that starts closed, people search, one's own card, pinning sections and choosing the feed's opening tab, and where to get help. The step is kept with the account, so a new session starts nothing again; the tour can be skipped, finished to a chosen screen and asked for again. Below it is the list of first tasks, filtered by readiness and kind. While the tour is on, the sidebar links to it, marked New until opened. A member may choose to keep the feed empty.

## Feed

`/feed` shows the posts a member may read from what they chose: their own, friends, followed authors and followed public topics, newest first, with tabs for everything, following, close friends and favourites. A tab with nothing to draw from is not shown, and a dot marks one with posts newer than the last visit. Posts load twenty at a time, only when asked, and a post that arrives meanwhile does not move the reading place. The list can be narrowed by source, format, period, language and by what has not been seen yet. An empty feed says whether it has no sources, everything in it is hidden, the filters match nothing or nothing was posted; somebody without sources is offered people to follow and a sample of public posts. What one may read is checked again for every page, so drafts, scheduled posts, blocked people and narrowed audiences never appear.

An open feed checks for news every thirty seconds while it is visible, from one tab of the browser: new posts are counted and shown when asked, a withdrawn or newly restricted post is taken off in place, and a corrected one waits for a click so the words do not change under the reader. Further posts are counted with how many are left, with a pause after a chosen number of them, and the list can be opened on a day or at the start of its week, in either direction, with a way back. J and K move between posts.

Shown is not read: a post counts as read when it stays on the screen or is opened. A post can be marked read or unread, or everything from it backwards marked read, and the marks follow the account to other devices. `/feed/history` lists what was on the screen, searchable and removable one by one, kept for a chosen time; private reading notes nothing at all.

`/feed/sources` adds a source by the address of a profile or topic on this site, with a look at its posts first; raises favourite authors and orders them; hides an author or topic for a month or until brought back, from every tab or one; shows when hidden sources return; points out silent, never opened, doubled and no longer readable follows; compares how often two authors post; and unfollows several at once. Hiding is private: the author is never told. Under Settings, Feed a member chooses the tab to start with, whether each device remembers the last one, whether to open at the top or where reading stopped, whether entering loads the latest posts, whether favourites come first, when the feed pauses, the J and K keys, private reading and how long history is kept.

`/feed/rules` holds a member's own rules for what stays out: words or phrases (with letter case, whole words and quoted text as options, in the whole text or the title), galleries above a chosen number of pictures, any attached picture, or links to a site and its subdomains. A rule can spare one author, end on a day and rest for single feeds; rules are tried in order and may also keep a post despite the ones below. Repeating or contradicting rules are pointed out, word rules can be merged, and a rule can be tried on recent posts with the matches marked before it is saved. Rules apply before anything is counted or paged; the feed says how many posts they keep out, can show one, and all filtering can be undone for the current visit.

The feed is read newest first, with favourite authors first, or in one's own order. Favourites first holds no more than the chosen share of favourites on a page. Under Settings, Feed the own order can raise favourites and long texts, lower posts that link elsewhere, count old and already seen posts for less, space out one author, limit one topic, keep a place for authors followed lately and never push rare writers down; samples show the effect before saving, two profiles can be compared, the last change undone and everything set back to neutral. These orders are worked out over a stretch of the newest posts and kept, so positions stay while reading and can be pinned for the visit. Every post can say why it is where it is.

Under Settings, Feed a member also chooses how the feed looks: cards, two columns, image tiles or a text list, wider text, how much of a long post shows before asking for more, reading time, relative or full dates, the language of each post, photos or initials, why each post is there, where the card actions stand, whether rare ones sit in a menu, icon hints, a swipe that passes a post over (always with a button beside it) and dimming of the posts around the one in hand. Any post opens in a reading view without side panels, with a choice of line width, the current paragraph marked and turning by screens. Cards are numbered for screen readers, offer a way past the author to the text, and new posts never take the focus.

Repeats are read once. Posts of the last 30 days that carry the same link (compared without tracking tags, a short address followed by what was stored with its card, an address put on a card winning over others) or the same set of pictures, in the same language and within a week of one another, stand as one card: the earliest of them on top, with how many versions there are, from how many people, and what each wrote beside it. A reader can show another version on top, keep a post apart, show every copy from one person or hide a single copy; Settings, Feed lists those choices and undoes them. Narrowing the list by source, format, period or language shows every copy, a reader's own posts are never folded away, and nothing is asked of other sites. Reposts and series of posts are not built.

In the list by newest, with no narrowing by source, format, period or language, three or more posts that came out between midnight and six in the reader's time zone fold into one night summary, and three or more of one author in a day into one summary of that day. A summary says how many posts it holds and how many had a large correction (small ones are not told of), and opens from the first post on, hour by hour, moving the reader to it. Posts already shown one by one are never folded later, the reader's own are left alone, and both summaries can be switched off in Settings, Feed.

`/feed/sets` holds feeds a member puts together from authors, topics and other sets, with conditions on topic, author, language, format and link (every condition of one group, or any group) and a period that moves with the day. A set can be tried on one post, opened by a digit key, shown as a tab of the home screen or made the one it opens on, hidden until a date, ordered, duplicated and deleted, and tells how many posts arrived since it was last opened. Its composition can be shared by link: sources marked to be left out, conditions that name a person and sets inside it are not passed on; whoever takes a copy can apply later changes, with or without the new conditions. Two sets can be compared by what only one of them has, the authors they share, how far back they reach and how many posts each day brought. Covers come from a built-in selection, and the sources of a set are people, topics and other sets.

## Privacy

One access rule decides who sees what: it lives in `src/domain/privacy`, both as a check of a single record and as a query condition. A refusal wins over a permission, a stored setting that is not recognised shows nothing, and only visible accounts are shown to others. Profile photos are re-encoded without their location and camera data, turned the way they were taken, and served by the application itself, under the same rule as the profile card, never from a public folder. An installation that holds photos uploaded before this runs `cargo run -- avatars:clean` once; it can be repeated, and it names the accounts whose file it could not read and left as it was.

Under Settings, Privacy (`/settings/privacy`) lists who sees each part of the profile, with filters. There the owner excludes particular people, checks what a chosen person sees and why, and turns on limited mode, which keeps everyone who is not a friend to the name, handle and photo. Every change that would show more to anybody is confirmed with the numbers first. The numbers are also shown while the audiences are first chosen in the questionnaire. Exclusions and the person check work by handle for any account, including one that hides its own card; nothing of that card is revealed.

Under Settings, Places, study and work (`/settings/profile/background`) a member adds cities, schools and universities with faculty and years, jobs, a profession, languages with the native one marked, and interests. Each kind has its own audience, starts visible to its owner only and obeys exclusions, limited mode and blocks like the other parts. The friend list can be narrowed by city and former workplace, and a circle by school, using only what each friend shares.

`/people` finds members by the start of a name in either order, without accents or in Latin letters, or by exact handle, with filters by city, region, school or university, faculty and years of study, native language, circle, friends of friends and leaving friends out. Only people who show their card are found, a filter matches only what they share with the reader, blocks apply both ways, and a number below five found by such a detail is not told. A pasted profile address of this site opens the profile; nothing is fetched from elsewhere. The list, its count and opening an address share a limit of 60 requests a minute. The page also suggests people from shared friends, city, school, workplace, interests, native language and profession, showing the reason, using only what each shares; somebody can be hidden for good or kept apart from the reader for a year, and adults and minors are never suggested to each other.

## Posts

A post is a list of typed blocks with revisions; `src/domain/posts` holds its rules. Blocks are paragraphs, two levels of headings, quotes with their source, bulleted, numbered and checklist lists, code, dividers, cards, cards in two or three columns and pictures; text can be bold, italic, struck through, highlighted, inline code or a link. The server rebuilds every block from what was sent, so no markup is ever stored. The composer is at `/posts/create` and opens from the feed: the editor offers a palette of blocks (type `/`), moves them by their handles or the keyboard, chooses several to duplicate, copy or lay out, cleans pasted formatting and says what was removed, marks what is over `POST_MAX_CHARS` (5000), takes up to `POST_MAX_IMAGES` (10) pictures, saves drafts and offers to continue the last one. A published post can be taken back into a draft for `POST_UNDO_SECONDS` (30). `/posts` lists one's own posts with filters by audience, format, stage and publication date. The share menu of a phone or desktop can send text and links to the composer once the site is installed; nothing is published by itself.

Each post has its own audience: everyone, members, friends, close friends, chosen circles and people, or only its author, with exclusions that always win. Opening a post to more people than usual asks first. `/posts/{id}/audience` shows who can read, checks one friend with the reason, simulates a signed-out visitor, keeps a history of changes and makes temporary links (1, 7 or 30 days) that do not open for a signed-in reader who is blocked or excluded (signed out, whoever holds one can read) and that end when the audience narrows or the author blocks somebody. A public post can be allowed inside other sites (`/posts/{id}/embed`) and listed by search engines. Pictures are re-encoded without their metadata, kept on a private disk and served only after the post's rule is checked. Under Settings, Privacy the owner sets where new posts start and narrows older posts in bulk.

While somebody writes, the draft is saved after a short pause and says when it is not. Every save is checked against the version it started from: a draft changed in another tab is merged block by block, and blocks both sides changed are shown side by side. `/posts/drafts` searches and filters drafts, puts them aside and deletes pictures nothing shows any more; a draft keeps checkpoints (before a large paste or a clearing) and named points, and can be branched, compared and merged. A published post can be corrected at the same address, with a note and a history that readers see only if the author opens it, pinned to the profile (at most `POST_MAX_PINS`, 3), moved to the archive or deleted. A deleted post is gone from every address at once and can be restored for `POST_TRASH_DAYS` (30) days; `posts:maintenance` runs hourly and removes what is past that. A profile lists the posts its visitor may read, pinned ones first.

A finished draft can be published later: the author picks a date, a time and a time zone, is told when clocks make that time come twice or never, sees other posts close to it and is offered the next free time. A scheduled post is not written on until it is taken off the schedule. `/posts/scheduled` moves one post or several at once, publishes early, returns posts to the drafts and holds the whole queue. `posts:dispatch-due` runs every minute (the scheduler and a queue worker have to run): the author's rights and the post are checked again at that moment, each time of a post is taken up once, a failure is retried on a growing delay and then left for the author, and a post more than `POST_SKIP_AFTER_HOURS` (24) late goes back to the drafts instead of going out. Posts within `POST_NEIGHBOUR_MINUTES` (30) of each other are pointed out. Pages with a time zone and a queue of their own are not built.

A post can be signed together: the author asks friends (at most `POST_MAX_COAUTHORS`, 5), each reads the unpublished text and approves or declines it, and it does not go out until everyone asked has approved it as it is. `/posts/coauthoring` lists what one was asked to sign; approved co-authors are named under the post to those who may see them.

An author can set when a post stops being shown. They are told `POST_EXPIRY_WARNING_HOURS` (24) before, may keep it up, and may point readers to a newer post of theirs, which is offered only to somebody who could read the old one. An ended post is closed to everyone but its author at every address.

A post that names a web address can show a card for it: the domain is named apart from any caption, the author picks the address, writes a title and description, adds a cover with a description, chooses its size and place or switches it off, and may remove tracking tags from the links. A link whose words name another site says where it really goes. Asking pages to describe themselves is off unless `LINK_PREVIEWS_ENABLED=true`; then only public addresses on ports 80 and 443 are asked, every redirect is checked again, reading stops at 512 KB and five seconds, nothing of the reader or author is sent, and icons and pictures are written anew and served by this application.

Typing `@` and a name in the composer offers people, friends first, with their photo and handle. A name becomes a link only for somebody who lets the author mention them (friends by default; members or nobody under Settings, Privacy) and with whom no block stands; otherwise it stays plain text, and the composer says so before publishing. Erasing a letter of the name removes the link. Nobody is told of a mention in a draft, and nobody twice within a day for one post. A mention in a post open to everyone waits for the person's consent unless they switch that off. The mentioned person accepts, declines or later removes their own mention under `/posts/mentions` or below the post; the post itself stays. A reader with a block against a mentioned person sees "someone" in place of the name. Pages are not built, so only people can be mentioned.

A post can ask a poll: one answer, several (with a limit), a ranking or a rating on a scale, with an optional hint, pictures per answer, a closing time after publication, a quorum and results hidden until the end. Answers are reordered by dragging, with the arrow keys or with buttons, and answers worded alike are merged when the post is published. Voters confirm their vote, can change or withdraw it until voting closes, may abstain and, where the author lets them, add an answer. Only verified members who can read the post vote. A ballot is stored under a signature the application makes from the poll and the voter, not under their name. Results are a table with the number of people they are shares of, ties and the quorum; while they are hidden no numbers reach the browser. Once somebody has voted, corrections can no longer change the question, its answers or its rules.

## Replies

Signed-in members reply to a post and to each other. A reply follows the post: it is read by whoever reads the post, and written by those the author let comment.

- A reply can be private: only the post author and the person who started that branch read it.
- Between two people with a block, neither sees the other's signed replies. A reply written without a name stays for both, so that blocking somebody cannot show who wrote it; any reply of somebody else can be hidden one by one. A removed or hidden reply that has replies under it stays as an empty place.
- `/comments/{id}` is the permanent address of a reply.
- A discussion or one branch can be followed, a branch muted so it stays folded and stops counting as unread, and a follow can end once its question is solved.
- The post author can ask to make a separate post from a branch; a draft is created only after everybody who wrote in it agrees, and private replies are never included.
- `/discussions` lists the replies you can read, filtered by post, branch, writer, whose replies, who sees them, questions, links, your unanswered mentions, replies after an edit, or branches the post author has not answered.
- A reply to the post can ask a question; its asker or the post author marks a solution, which keeps earlier ones, and can reopen it. The author pins one of their own replies, links related branches and adds editorial notes; writers can add reasoning to their own answers.
- The post author decides when replies open and close, what is said on closing, whether only people named in the post may reply, one branch that stays open, and whether readers may give several reactions.
- Deleting a reply removes its words, picture and quotes of it; the replies under it stay. Deleting an account does the same for all of its replies.
- The discussion is shown under the post on its page: branches joined by lines, the one spoken in last first, with further branches and longer ones opened on request. Branches and the replies inside them can be folded (remembered with the account), shown one at a time, or narrowed to a conversation between two people. J and K move between branches unless single-key shortcuts are off.
- The reply form keeps what was typed, takes a picture (also pasted) and a quoted line of the post or of a reply, names others by handle, and can post without your name or for the post author only. It warns of replies that arrived while you were writing.
- New and edited replies are marked apart, counted inside folded branches, and can be walked one by one or marked read for a whole branch.
- Feed cards say how many replies a post has. The feed can be ordered by friends' new replies or by what is being discussed now; private and anonymous replies never count as a friend's, and the explanation of a place says that replies raised it without naming anyone.

## Reactions

Posts and replies take reactions: like, love, funny, surprising, sad and insightful.

Designers can make sets of their own signs and give them to posts by kind and topic. A post keeps the set it was published with; a set given between two days only changes what the picker offers meanwhile. What the post author gave is told apart from the others where the author lets the reader see it.

The designers are the accounts whose addresses are listed in `REACTION_SET_EDITORS` (nobody by default); they work at `/reaction-sets`. A badge is a still PNG up to 256 KB with little empty space, unlike the others of its set also at a small size; faint contrast is only warned about. A published version keeps its names and pictures: a change makes the next version, a sign can be retired without losing what was given, and a set can be closed to additions.

- A tap gives the reaction you prefer; holding the button, or the button beside it, opens them all. The arrow keys move between them.
- Only who is allowed is named in the list of people: by default nobody but yourself. Numbers can be hidden altogether, or until you have reacted.
- `/settings/reactions` holds the preferred reaction, who sees yours, animation, vibration and whether they appear in your public activity (off by default).

## Statistics

`/insights` shows authors how far their publications reached and how far they were read, for the last 7, 28 or 90 days or chosen dates, compared with the period before, by source, format and publication. A reader is one signed-in account counted once; guests are counted as views only; authors and co-authors are never counted, nor are readers with private reading on; numbers of readers under five are not shown, except the total over all publications and sources. A view counts after half of a post was on a visible screen for a second, and reading time stops in a hidden tab or after a minute without activity. Browsers report to `POST /insights/events` and `/insights/reading`, each view with its own id so a repeated delivery counts once. The queue worker stores the reports and the scheduler runs `insights:rollup` every five minutes, which works out the daily numbers (days are UTC) and removes single views older than 400 days.

## Notifications

Events that concern an account are recorded once per recipient, together with the change they tell of. No words of their source are stored: they are read again, with the reader's rights, whenever the list is shown. Nothing is recorded for one's own actions, across a block or from somebody one asked to be shown less of. 

Alerts leave the portal only where `NOTIFY_MAIL_ENABLED` or `NOTIFY_PUSH_ENABLED` is turned on; both are off by default. Each sending is one row in an outbox written with the change it tells of, and is checked again when it leaves: whether the event was read, its source is still readable, the reader still wants that channel, and quiet hours, the hourly limit and the minute's quota allow it. What was held back together leaves as one summary. A temporary failure is tried again after 1, 5, 30, 120 and 720 minutes; a mail whose outcome is unknown is never sent again. Mails and pushes name nobody and quote nothing. The queue worker sends them and the scheduler runs `notifications:deliver` every minute and `notifications:prune` daily (finished rows older than `NOTIFY_DELIVERY_DAYS`). `notifications:failed` lists what gave up, `notifications:report` counts sendings and their delay, and `notifications:test <email>` sends one test mail (in production only to `RECOVERY_ALERT_EMAIL`). Settings, Sent alerts, lists one's own sendings by channel, state and error with the delay of each stage. Push has no transport to the browser vendors: `PUSH_TRANSPORT` is `off`, `log` or `fake`.

A browser is registered for push from Settings, Notifications, and only after its reader asks there. The service worker `public/sw.js` handles push and nothing else: it takes no request of a page and keeps nothing. A push carries a generic line, never a name or the text; it opens the event, and can mark it read or postpone it by an hour. Signing out, changing or resetting the password and signing out other sessions detach browsers.

The bell in the header counts unread events (past 99 it shows `99+`) and opens the latest ones; `/notifications` holds the history by day in the reader's time zone, with filters by status, type, source and priority. A row can be marked read or unread, pinned, hidden until later or deleted, and friend requests, introductions and follow requests can be answered from it. Everything read up to a moment can be cleared at once, and other tabs of the same browser follow. An event whose source is gone or no longer visible says only that.

People are told of friend requests and their acceptance, introductions, followers and follow requests, mentions, replies and comments, branches they follow and questions solved there, reactions, co-author invitations and withdrawals, requests to reuse their words, and posts about to end. A refusal or a block is never told, and a reply written without a name stays without one.

`/settings/notifications` chooses the channels of each type (account security cannot be switched off), offers ready presets, and keeps rules for words and people and a list of work contacts. Quiet times for weekdays, weekends and work contacts, work hours, a holiday date, an hourly limit and a time zone hold back email and push alerts, never the list. A type that arrives often and is rarely opened can be switched off from an offer on the page.

## Blocking

A block works in both directions and lives in the one access rule: neither side sees the other's profile or photo, and the query form of the rule leaves them out. The counts of who sees a part of a profile leave out those the owner blocked, but not those who blocked the owner, so that no number tells of a block. The other person is never told. Whether a block still runs is decided by the clock at read time. When a block ends, a pause of `BLOCK_REQUEST_PAUSE_DAYS` days (7 by default) is recorded; until it is over neither of the two can send the other a friend request. The demo accounts `user9` and `user7` block `user10` and `user8`, and `user6` quiets `user5`. A quiet restriction cuts nothing and tells nobody: the restricted person's friend requests and introductions are simply not shown to whoever set it.

Somebody is blocked from their profile, or by handle under Settings, Blocked people (`/settings/blocks`), which also works for a profile one cannot open. The form says what will happen and takes a term (without end, a day, a week or 30 days) and a private note. The list filters by term and start date, adds time to a temporary block without ever lifting it, and unblocks only after asking. At the address of a blocked person the blocker sees the name as it was and a way to unblock. Somebody without an account still sees whatever is open to everyone, and a blocked person could register a second account.

## Portal shell

The server builds the navigation for each visitor (`src/domain/navigation.rs`), so a page never receives an address its visitor may not open: a guest gets the public pages, an unfinished account the way to finish, a member the tabs, the Create menu and every section. Set `DISABLED_MODULES` (comma-separated module keys) to leave modules out of the menus and answer their addresses with "not found". Sections that are not built yet, and search, have screens that say so. Help, About, Contact, Report a problem, Community rules and Cookies are placeholder texts to be replaced before the public launch. `/home`, `/settings` and `/profile` redirect to their present addresses.

Each account keeps up to eight pinned sections in its own order, and a side menu that folds to icons and has three widths; `/sections` lists everything the account may open.

Changing a filter or acting on a list asks the server only for what can have changed (partial reloads). Words typed and not sent, such as a reply being edited, a friend request, private notes about a friend, a block reason or a new circle, come back when you return to the page; the browser's history is encrypted, and cleared on sign-in, on logout and when somebody is blocked.

Only the public pages of fixed text (About, Help, Terms, Privacy, Community rules, Cookies) are fetched ahead when a link to them is pointed at; fetched pages are dropped when the account changes. A picture of a post shows how far its upload is, can be cancelled, and can be sent again if it did not get through.

Sign-up, the questionnaire, the profile and the name forms check a field as it is left (Inertia Precognition: the same server rules, without running the request). Nothing about other accounts is told this way, sign-in and password recovery are never checked live, and live checks have their own limit (60 a minute) apart from the limit on submitting. No password is sent to the server before its form is.

Suggestions, checks and the draft autosave go through Inertia's `useHttp` (`resources/js/lib/lookup.ts`): a new question gives up the one before, so an older answer never replaces a newer one. Read marks and saves made while a page closes stay plain requests that outlive the page.

The interface strings travel to a browser once per language file (an Inertia once prop keyed by the file's time of writing), so later pages carry only their own data.

The header, the menus, the side lists and their counters stay on screen between screens (persistent layouts, `resources/js/layouts/frames.ts` says which frame each page sits in); only the content changes and fades, open header menus close, and another account starts with a fresh frame.

Screens below the feed show breadcrumbs and, after a detour, a link back to the section one came from. A page that takes long offers to cancel and is given up after 30 seconds; a change that was sent is never cancelled by the browser on its own.

## Icons

Every icon comes from one typed registry, `resources/js/components/AppIcon.tsx`, grouped by purpose (actions, signs, data, statuses, places), in three sizes with one line thickness; directional signs turn with a right-to-left layout. Each screen has its icon in `resources/js/lib/routes.ts`. `npm run build` runs `tools/icons.mjs` before the assets and stops on an unknown key or a route without an icon. Outside production, `/design/icons` shows the catalogue.

## Languages

The interface comes in English, Russian and Lithuanian. Each language has one file, `lang/<code>.json`, and `lang/locales.json` lists the ones on offer, each code with the language's own name. A visitor gets the language they chose, else the first one their browser asks for that is on offer, else `APP_LOCALE`; a regional variant such as `lt-LT` uses its language. Guests choose in the bar of every entry screen, which sends nothing but the choice and keeps what is typed. To add a language, create its file and list it. `npm run build` stops when a listed language has no file, misses a string that English has, changes its placeholders or lacks a plural form.

## Checks

`npm run verify:setup` installs the test browsers and `cargo-audit`/`cargo-deny` inside the project folder. `npm run verify` then runs everything: rustfmt, clippy, Rust tests, dependency audits, type checks, lint and format, the production and SSR builds, unit and project-rule tests, and browser tests (end-to-end with real mail links through Mailpit, visual comparison at widths from 320 to 3840 pixels in light and dark, accessibility, layout, Lighthouse budgets).

It needs Mailpit on `127.0.0.1:1025`/`8025` and the free ports 18170-18173.

## Error pages

The application draws its own error screens. `npm run build` also writes `public/errors/unavailable.html`, a self-contained page for the web server in front of it to show while the application is down. For nginx, inside the site's `server` block:

```nginx
error_page 502 503 504 /errors/unavailable.html;
location = /errors/unavailable.html {
    internal;
    root /path/to/social-rust/public;
}
```

Leave `proxy_intercept_errors` off, so that the application's own error screens still come through.

A page left open too long never loses what was typed. A change refused because the page's security token is old (HTTP 403 with `x-csrf-error`) keeps the form on screen and offers to refresh the token; one sent after the session ended is answered with 401 and `x-session-expired` instead of a redirect, so the person can sign in in another tab and send it again (`resources/js/lib/expired.ts`).

## Styles

All styling lives in one file, `resources/scss/app.scss`. Sass compiles it and `@tailwindcss/postcss` (Tailwind CSS 4) processes the result. Supported browsers follow Tailwind 4: Chrome and Edge 111+, Safari 16.4+, Firefox 128+.

Tailwind does not officially support Sass, so after upgrading `tailwindcss`, `@tailwindcss/postcss` or `sass-embedded` run `npm run build` and `npm run verify`, and check that:

- `@import 'tailwindcss' source(none)`, `@source`, `@custom-variant` and `@apply` still pass through Sass unchanged and are processed by Tailwind;
- the built stylesheet holds no unprocessed Tailwind directive and only the utilities in use;
- hot reload still picks up a newly used utility.

Stay on `sass-embedded` 1.x while Vite asks for it. To upgrade Tailwind run `npm install -D tailwindcss@latest @tailwindcss/postcss@latest`, and for a new major version `npx @tailwindcss/upgrade` first.

## Changelog

**Current version 07.06**

### 2026-12-31

#### Authentication

- **07.06** · A log in that fails part way through can no longer be picked up as a finished one
- **07.05** · A right password no longer restarts the count behind the one-minute pause
- **07.04** · A name nobody has now waits the same as a real one
- **07.03** · A pause for too many tries counts down on the log in form and never sends anything by itself
- **07.02** · Wrong passwords are counted per account across email and handle, and a completed log in clears the count
- **07.01** · Confirming your address gives your session a new identifier
- **07.00** · Two tabs logging in to different accounts at the same moment now let only one of them in
- **06.99** · Staying signed in starts once the email address is confirmed
- **06.98** · A log in is stored whole or not at all, so a failure part way leaves nothing half signed in
- **06.97** · Sessions that began before an account was barred or let back in are ended
- **06.96** · The limit on a frozen account is no longer lifted by the right password, so it cannot be used to test passwords
- **06.95** · Refreshing an expired log in page no longer says you were signed out
- **06.94** · A request still running while you log in or out can no longer bring back the old session
- **06.93** · A problem on the site's side is reported as temporary, never as a wrong password
- **06.92** · A log in sent twice is checked once, and a stale or copied form asks to be sent again
- **06.91** · A refused log in is shown above both fields and disappears when either is edited
- **06.90** · A frozen account is refused like a wrong password, and the message says to check both or try again later
- **06.86** · Automatic status checks no longer disable the check button
- **06.85** · The waiting screen reloads when another account has signed in, instead of mixing the two
- **06.84** · The waiting screen no longer says an email was sent when it is still queued or was refused
- **06.83** · The cleanup of unconfirmed registrations goes on past an account it cannot check and reports files it could not remove
- **06.82** · An email already sent or cancelled is no longer queued again or marked as failed afterwards
- **06.81** · A confirmation email that could not be prepared is tried again instead of being lost
- **06.80** · Resetting the password of a never confirmed account no longer keeps a wish for news somebody else may have left there
- **06.79** · Correcting a mistyped address is limited, so that it cannot be used to check who has an account
- **06.78** · The log in button on the page of an expired confirmation link works however long the page was open
- **06.77** · Messages after opening a confirmation letter show again where they belong, such as a mistyped password at log in
- **06.76** · A script that fails to load while moving between pages now offers to try again
- **06.75** · A sign-in form left open while another tab signed in now says so instead of switching accounts
- **06.74** · “Remember me” now lasts 30 days at the longest, warns about shared computers and can be turned off with one press
- **06.73** · The sign-in form says what to type and what a handle is, and sends what is on screen even when a browser or password manager filled it in
- **06.72** · Refreshing the confirmation screen no longer brings the full email address with it
- **06.71** · Help on a missing email no longer points to a contact page that has no way to reach anyone
- **06.70** · Search engines are asked not to list the email confirmation screens
- **06.69** · The help for a missing confirmation email no longer repeats the link for correcting the address
- **06.68** · The cleanup of unconfirmed registrations looks only at deadlines stored with them, reports before removing and goes on past a failure
- **06.67** · A registration with a deadline that has passed says so instead of offering emails that cannot be sent
- **06.66** · The security page shows since when the email address is confirmed
- **06.65** · Before the address is confirmed, security settings, two-step sign-in, backup contacts and the photo stay closed; signing out, the sessions and deleting the account stay open
- **06.64** · After a confirmation the screen offers to continue the questionnaire where it was left
- **06.63** · The confirmation screen catches up after a confirmation or a correction in another tab or on another device, and has a button to check now
- **06.62** · Help for a missing email is on the confirmation screen and after registering: where to look, what it comes from and where its link leads
- **06.61** · The confirmation screen says how far the email got, without calling a handed-over email delivered
- **06.60** · Changing the address in settings no longer confirms an account that never confirmed one
- **06.59** · Asking again after a lost connection sends one email, not two
- **06.58** · The confirmation screen shows the address only in part, and the date by which to confirm where one is set
- **06.57** · The confirmation screen counts down to the next possible email and names the time when the wait is long
- **06.56** · A mistyped email address can be corrected before it is confirmed, after entering the password
- **06.55** · A confirmation link for a registration that is gone says so instead of calling the link broken
- **06.54** · Confirming twice, from two browsers or two emails at once, confirms the address once
- **06.53** · An expired, changed, replaced or already used confirmation link says which it is and what to do
- **06.52** · Opened under another account, a confirmation link offers to switch without showing whose it is
- **06.51** · Opened signed out, a confirmation link offers to sign in and brings you back to confirm
- **06.50** · A confirmation link opens a page whose address carries nothing of the link, and confirms only when you press the button
- **06.49** · The confirmation email is sent wholly in one language
- **06.48** · The confirmation email has a readable plain text version with the link on its own line, and a larger button
- **06.47** · The confirmation email says until when to confirm, to the second and in your time zone, and where the link leads
- **06.45** · Resetting the password of an account whose address was never confirmed turns off a second step that may have been set up by someone else
- **06.44** · Tabbing out of the repeated password raises the mismatch note again
- **06.43** · Looking up an address and comparing authors or sets no longer fail when pressed before the page has finished loading
- **06.42** · Changing the password, ending other sessions, deleting the account and the privacy check can no longer be sent before the page has finished loading
- **06.41** · A refused draft save takes you to the field that needs attention again
- **06.40** · With a raised password cost, a wrong password for an older account takes no longer than for an unknown name
- **06.39** · A two-step sign-in begun just before an update keeps the browser remembered when that was asked for
- **06.38** · No account is sent more than five confirmation emails within an hour, with at least a minute between them
- **06.37** · An email the mail server refused, or that may already have left, is no longer sent again on its own
- **06.36** · A confirmation link stops working when the email address changes, even if the old address comes back
- **06.35** · Every confirmation email has its own link, whose 60 minutes start when the email is prepared, and waiting or retrying never extends them
- **06.34** · Removing unconfirmed accounts on an operator's order now counts them correctly and deletes their files
- **06.33** · Machines with more cores check more passwords at once, so a rush of sign-ins is turned away less often
- **06.32** · Re-running the demo seed keeps a newer last sign-in time
- **06.31** · The forgotten-password form is filled in only with a whole email address
- **06.30** · Two-factor setup in progress is kept when the password changes, the page asked for is kept over the session limit, and a sign-in is no longer refused because the password was being re-saved
- **06.29** · The new-device notice now also covers accounts that signed in before, and is mailed only to a confirmed address
- **06.28** · Two-factor authentication can be set up only with a confirmed email address
- **06.27** · A new password can no longer match an address or handle changed while it was being saved
- **06.26** · Checking a password is limited to a few at a time whatever way it is stored, and takes the same time whether or not the account exists
- **06.25** · While a new password is being sent, the common-password rule shows that it is being checked
- **06.24** · Passwords filled in by a password manager are all sent, an over-long one is kept to be shortened, a refused repeat no longer wipes the password, and every password field hides after the same time
- **06.22** · Common passwords are now refused with a capital first letter or in capitals too
- **06.21** · Passwords typed into a form are emptied as soon as the session ends or runs out, so nobody at an unattended screen can show them
- **06.20** · Handles typed with look-alike characters are no longer turned into someone's handle at sign-in
- **06.19** · A password check that fails on the server's side no longer counts as an attempt
- **06.18** · The wait after too many attempts is never shown shorter than it is, and reads correctly in every language
- **06.17** · The pause after too many sign-in attempts no longer shows that an email address and a handle belong to one account
- **06.16** · A refused “Remember me” cookie no longer counts as a sign-in
- **06.15** · A sign-in that fails half way no longer leaves the browser signed in
- **06.14** · Signing in without “Remember me” takes back what an earlier sign-in gave this browser
- **06.13** · Logging out, or ending the session you are using, stops this browser's “Remember me” cookie from signing anyone in again
- **06.12** · A one-time code of a refused form is no longer kept with the session
- **06.11** · A form sent before the page has finished loading, or without JavaScript, no longer puts a password or a one-time code into the address
- **05.87** · A confirmation email sent again after a failure carries the same message identifier
- **05.86** · A confirmation email that could not be sent is retried, and nobody is emailed about a sign-up with their own address
- **05.85** · The waiting screen hides more of the address and links to log in, password recovery and correcting the address
- **05.84** · Sending the sign-up form twice, or again after a lost answer, makes one account
- **05.83** · News by email chosen at sign-up starts only once the address is confirmed
- **05.82** · Sign-up names the version of the terms being accepted, asks again if it changes, and Security lists what you agreed to
- **05.81** · Entry screens fit a phone with large text
- **05.80** · Sign-up shows how your name will look, says what the email address is for and explains how the age is counted
- **05.79** · Sign-up can be closed with a reason, and its screens are never cached or listed by search engines
- **05.78** · Email addresses and dates of birth are checked more exactly, and each address belongs to one account however its domain is written
- **05.77** · Sign-up asks for one name in any language, a surname being optional, and gender is asked in the questionnaire instead

#### Discussions

- **06.89** · Readers who cannot reply yet are told why where they would write, with a link to what is missing

#### Navigation

- **06.88** · Before the address is confirmed, menus offer only confirming it, the sessions and deleting the account

#### Privacy

- **06.87** · Posts and profile details shared with members are closed to accounts that have not confirmed their address

#### Setup

- **06.46** · Setting up a new database, or bringing an old one up to date, no longer stops at the address keys
- **05.88** · Running the demo data again leaves the passwords of existing demo accounts as they are
- **05.68** · The example settings list how long a changed email address can be disputed

#### Design

- **06.23** · A request too large to be taken now says so and leaves the form as typed

#### Security

- **06.10** · After a second refusal the first field with a problem takes the focus again
- **06.09** · A password message about something you have since corrected no longer comes back while the form is sent
- **06.08** · The eye button says for how long the password will be shown
- **06.07** · A wrong present password no longer empties the new password you typed in settings
- **06.05** · Pasting text with a line break is refused with a reason, and password fields are emptied when you leave the page
- **06.04** · A shown password now hides after ten seconds, and only one can be shown at a time
- **06.03** · The password requirements stand under the label before you type, with a counter, a tip and a note when spaces at the ends count
- **06.02** · A new password may now contain your name; it may not be your email address or handle
- **06.01** · New passwords are checked against a much larger list of common passwords
- **06.00** · A new password now needs at least 15 characters and may have up to 128; your present password keeps working
- **05.99** · Passwords are now stored with Argon2id; yours moves over the next time you log in, which signs your other devices out once
- **05.98** · Passwords kept in the Argon2id form can now be checked, ahead of storing them that way
- **05.97** · A password of spaces counts as typed, a line break is named as the problem, and no password is sent before you submit the form
- **05.96** · Logging in and confirming no longer take a longer text that only begins like your password
- **05.95** · The password change form checks your present password before it says anything about the new one, and tries of the present password are limited
- **05.93** · After a second factor you may be asked for your password once more so that it can be stored more securely; you can put it off
- **05.92** · A password changed or reset while someone was signing in can no longer be overwritten by the old one, and the stored form of a password is renewed only once the whole sign-in has passed
- **05.74** · Typing your present address as a backup is pointed out at once, and checking contacts while typing stays quiet when the password has to be entered again
- **05.73** · New addresses, passwords and phone numbers are checked as you type them
- **05.72** · The security page lists every change of your address, filtered by type, stage and dates
- **05.71** · You can keep a private phone number, shown only by its last digits
- **05.70** · Verified backup addresses receive your security notices, and one that bounces has to be verified again
- **05.69** · You can add backup email addresses, verify each with its own code and make one your main address
- **05.67** · An address you left is kept for your account while you can still take it back
- **05.66** · After such a dispute your sign-in details cannot be changed for a day, while logging in and resetting the password stay open
- **05.65** · The notice sent to your old address has a link that takes the change back: the old address signs in again, every device is logged out and a reset link is mailed

#### Accessibility

- **06.06** · After a refused form, the first field with a problem takes the focus

#### Registration

- **05.94** · The daily cleanup of unconfirmed registrations now only reports how many there are; no account is deleted unless an operator asks for it
- **05.91** · A browser with cookies turned off is told why the form cannot be sent
- **05.90** · When the form cannot be shown, a button tries again
- **05.89** · The repeated password is compared after you leave that field, not while you are still typing it

#### Localization

- **05.76** · The whole interface is translated into Russian and Lithuanian, and follows the browser's language until another is chosen
- **05.75** · Guests pick English, Russian or Lithuanian in the bar of every entry screen, and what they typed stays in the form

### 2026-12-30

#### Security

- **05.64** · A change of address can be cancelled, and a password reset ends one
- **05.63** · The form no longer says whether an address already has an account
- **05.62** · The old address is told when the change is done, and other devices are logged out
- **05.61** · Changing your email address now takes a code from your current mailbox and one from the new one, and the old address keeps working until then
- **05.60** · The security screen shows when your password last changed and says that a new one logs you out elsewhere
- **05.59** · A password reset link stops working once you change your password in settings

#### Profile

- **05.58** · The buttons of a profile move to the next line together, none is left alone
- **05.55** · A long name and the address under it are no longer crowded by the profile buttons
- **05.15** · Friends can be filtered by city and former workplace, and circle members by school.
- **05.14** · Add where you live, studied and worked, your profession, languages and interests, each with its own audience.
- **04.71** · Who may load a profile photo by its address is decided with the other profile rules
- **04.63** · Closing an account, removing unconfirmed accounts, profile changes and photos now run through the same rules wherever they start
- **04.41** · Invisible direction marks and control characters are removed from names, and accented letters are stored the same way however they are typed
- **04.00** · The name and address settings no longer fail to open: their own name fields had replaced the name of the portal
- **03.97** · Sign-up, the questionnaire, your profile and your name are checked field by field while you fill them in

#### Posts

- **05.57** · A form sent just after opening a screen returns to that screen, so a new temporary link is shown
- **05.48** · Shelving, pinning and reloading a post show their progress
- **05.47** · Pasted links with unsafe addresses lose the address
- **04.97** · Somebody removed from a post and mentioned in it again after a day is told again
- **04.96** · A picture still uploading when its post goes out is no longer added to the published post, and two first pictures at once make one draft
- **04.92** · The date filter of your posts now finds scheduled posts by the day they go out
- **04.67** · A publication that is asked to be announced twice is logged for feeds only once
- **04.64** · Who may open a post and its pictures is decided in one place for posts, link cards and earlier versions
- **04.12** · A message about an earlier action no longer stays on screen through later filter changes
- **04.11** · Deleting a draft or freeing unused pictures keeps the filters of the list
- **04.10** · Sending a picture again after a lost answer no longer adds it twice or blocks saving the draft
- **03.99** · The post editor opens again: writing and correcting a post failed on loading
- **03.94** · Uploading a picture can be cancelled, and sent again if it did not get through

#### Accessibility

- **05.56** · Escape closes the panels of the top bar in Safari too.
- **05.51** · The settings button above the feed can be spoken by its visible name

#### Feed

- **05.54** · The share button is no longer squeezed into a narrow column on small phones, and it is the only primary button above the feed
- **05.13** · Why is it here also works for new posts slipped in above, trying a changed rule heeds only the keeping rules before it, and the last retry buttons show that they are working
- **05.12** · A feed set can have your own cover picture with a description, seen by you and by whoever has its link, and copies of the set keep it
- **05.11** · A post opened by a link is shown once, compact and grid cards name co-authors and edits, and a post's language is named in its own words
- **05.10** · Retry, refresh and stack buttons show that they are working, and set counts load in place
- **05.09** · Repeats now stack in every tab even when one copy is muted only in another
- **05.08** · Trying a hiding rule no longer counts posts that your keeping rules hold on to
- **05.07** · Return dates of muted sources use your time zone, a source can be found as @name or by an address with #, and Never seen looks at all of an author's posts
- **05.06** · In an ordered feed the space between posts of one author now holds across the whole list
- **05.05** · Why is it here now works for a post that has just counted as read, and tells its place as of the page you are looking at
- **05.04** · Each feed tab now remembers its own place to continue from
- **05.03** · Show more stays on the tab you are reading, even after another tab was chosen elsewhere
- **05.02** · Show more no longer skips or repeats posts after your rules, mutes, favourites or close friends change, and jumping to a day stays within the posts you are reading
- **04.68** · Finding the reader's place in the feed is kept apart from drawing the page; the feed behaves as before

#### Design

- **05.53** · On low windows the sign-in screens keep their heading in sight, and the top bar buttons stay on one line on the narrowest phones
- **05.52** · Screens with a sign-in or sign-up card keep a single primary button; Create account in the top bar is quieter there
- **03.98** · Suggestions and checks while you type give up older questions, so a late answer never replaces a newer one
- **03.95** · Help and rules pages open without a wait
- **03.93** · Filters and list actions refresh just the list, and text you typed but did not send comes back when you return to a page
- **03.92** · Pages arrive lighter: the interface texts are sent once and kept by the browser
- **03.89** · The header, menus and counters stay in place while you move between screens, and open header menus close as you go

#### Authentication

- **05.50** · Logging out, deleting the account and a suspension lead to the next page again instead of reporting an expired session
- **04.70** · Signing in reads the freeze of an account the same way as the rest of the site
- **04.69** · The frozen-account and editor-list rules are each written once
- **04.65** · Registration and the steps after signing in are organised as one operation each; what people see is unchanged
- **04.45** · After agreeing to changed terms you return to the page you were opening
- **04.44** · Links in the mail about a registration with your address always point to the site itself
- **04.43** · Sign-up suggests a correction when the email provider looks mistyped
- **04.42** · Security settings list recent security events on your account
- **04.39** · When the terms of use change, you are asked to agree again before going on
- **04.38** · Sign-up now records which privacy policy you agreed to and when you chose the newsletter
- **04.36** · Account recovery requests are marked open or handled, and an operator can be mailed about new ones
- **04.35** · On a computer, the log in and forgotten password screens start in the first field
- **04.34** · Sign-up no longer clears your passwords when only another field needs fixing
- **04.33** · The check your email screen still shows where the message went after a reload, and offers to log in to send it again
- **04.32** · A form sent too many times now stays on screen with your text and counts down until you can try again
- **04.31** · The second step at log in has its own recovery code mode and opens a number keyboard for app codes
- **04.30** · Recovery codes are only sent to the page when you ask to see them, and can be copied or downloaded
- **04.29** · You are now mailed when your password is changed, two-factor authentication is turned on or off, new recovery codes are made or a recovery code is used
- **04.28** · Setting a new password from a reset link no longer holds up other writes while the password is hashed
- **04.27** · Opening a password reset link while signed in now says who you are signed in as and lets you log out and carry on, instead of silently moving you away
- **04.26** · Strangers trying your password can no longer lock you out of a browser you have signed in from
- **04.25** · Signing in with Remember me no longer signs your other devices out, and a password alone changes nothing on an account with two-factor authentication
- **04.24** · Logging out no longer ends Remember me on your other devices
- **04.23** · A new password can no longer be your name, handle, email address or the part of the address before the @
- **04.22** · A registration that is interrupted no longer leaves an account that is never cleaned up
- **04.21** · Registering with a taken address answers the same way as with a new one, and the note to its owner now also offers a new password

#### Reaction sets

- **05.49** · A new version of a closed set stays closed

#### Friends

- **05.46** · The shared history with a friend opens again
- **04.90** · Friends can be ordered by when you were last in touch, and those you have not heard from for a while are suggested.
- **04.89** · A friend's page now lists the posts you share and the public photos you are both in.
- **04.01** · A friend's page opens again instead of failing while it loads

#### Notifications

- **05.45** · Email about notifications can be sent again
- **04.88** · A browser whose push address stopped working gets a new one when connected again, and blocked notifications come with steps for that browser
- **04.87** · A push alert is shown without waiting for its receipt to reach the server
- **04.86** · Signing out or changing the password detaches the browsers concerned
- **04.85** · A pushed notification opens the event, marks it read or postpones it, and closes once it is read in the portal
- **04.84** · Browsers can be registered for push notifications, tested, set to vibrate and removed, once push is turned on
- **04.83** · A new settings screen shows what was sent about your events, its state and the delay of each step
- **04.82** · Alerts that no longer matter are dropped before they are sent
- **04.81** · Alerts can be sent by email once mail sending is turned on, with retries, limits and one summary for what quiet hours held back
- **04.80** · An alert that reaches you only outside the list can still be opened from its link
- **04.79** · Waiting alerts are withdrawn when a request lapses, an introduction ends or two people block each other
- **04.60** · A reply or reaction without a name is no longer raised in priority because of who sent it.
- **04.59** · Settings for work contacts and word rules stay usable while the list of friends loads or fails to load.
- **04.58** · Muting a person now replaces an earlier rule about them, presets that ask for less also stop news by email, and a friendship made by introduction is announced.
- **04.57** · A person can be muted straight from a notification, and a noisy type can be switched off when offered.
- **04.56** · Notification settings: channels for each type, presets, rules for words and people, work contacts, quiet times, holiday and hourly limit.
- **04.55** · Notifications for friend requests and introductions, followers, mentions, replies, reactions, co-authoring, consent requests, solved questions and posts that are about to end.
- **04.54** · Friend requests, introductions and follow requests can be answered from their notification.
- **04.53** · The bell in the header shows the number of unread events and the latest ones, and stays in step across tabs.
- **04.52** · A notification page with filters, day groups, read and unread, pinning, hiding until later and deleting.
- **04.51** · Changes to the safety of an account are recorded as notifications for its owner.

#### Online status

- **05.44** · Leave anybody out of your status by handle
- **05.43** · A status that cannot be read again says so instead of staying online
- **05.40** · Friends online lists friends by the status they show
- **05.39** · Choose who sees that you are online, set do not disturb or invisible, keep ready hours and leave out a person or a device

#### Getting started

- **05.42** · A list of first things to try, and the choice to keep your feed empty for now
- **05.41** · A short tour after sign-up: whom to follow, privacy, a first post and pinned sections, which you can skip, finish where you like or take again

#### Invitations

- **05.38** · A renewed link is mailed only after you send it again, and an unfinished account keeps its invitation
- **05.37** · Stopping invitation mail from a page now covers that sender only, unless you came from the mail itself
- **05.36** · People search offers to invite somebody who cannot be found
- **05.35** · Turning invitations off now stops invitation mail to your address
- **05.34** · Those who open an invitation can register, log in or decline without a name, and keep the invitation through sign-up
- **05.33** · Invite somebody by email, by a link or with a company code, with your own greeting, a term and a printable QR postcard

#### Sessions

- **05.32** · The warning before you are logged out shows again after being closed and counts saving in the background as activity
- **05.31** · Logging out all other sessions asks for the password once
- **05.30** · A change held back to confirm your password now says to repeat it, and the security pages ask before you type
- **05.29** · An account may be signed in ten times at once; a further sign-in chooses which session it replaces
- **05.28** · Changes to your address, password, two-factor authentication, sessions and account ask for the password again after 15 minutes, with a code where two-factor authentication is on
- **05.27** · Logging out in one tab takes the other tabs to the sign-in screen, and Back shows nothing private
- **05.26** · A warning appears before you are logged out, with a button to stay logged in
- **05.25** · Filter sessions by activity, browser and staying signed in, and read why a session ended
- **05.24** · End one session from another device, or all the others
- **05.23** · A Sessions screen in Settings shows where your account is signed in, with browser, system, masked address, issue date and deadlines
- **05.22** · Sessions that were ended or ran out are refused, and signing in again leads back to the page asked for
- **05.21** · A session ends at the latest 30 days after the password was entered, also in a remembered browser

#### People

- **05.20** · Hide a suggestion, or keep somebody and yourself apart for a year.
- **05.19** · Suggestions of people you may know, each with its reason, with a different selection on request.
- **05.17** · Open a profile from a pasted address.
- **05.16** · Find people by name or handle, with filters for city, study, native language, circle and friends of friends.

#### Setup

- **05.18** · The asset build passes again with the People page.
- **04.74** · Demo data can add a frozen account, kept and freed handles and an unreachable link
- **04.73** · Deleting posts, replies and accounts, and the recurring background sweeps, find their rows through indexes
- **04.72** · Screens of coming modules and moved addresses have handlers of their own, so each shows by name in the list of routes
- **04.66** · Handle history, poll answers and reaction sets are looked up faster
- **04.61** · The external API is available under /api/v1; the earlier /api/version and /api/health addresses keep working
- **04.37** · Old reset links, handled recovery requests, unused browsers and old security notices are removed daily
- **04.15** · A background update that fails or finds the session ended no longer takes you away from the page
- **04.14** · A tab that is hidden or left untouched for ten minutes stops asking for updates
- **04.13** · Friend requests, drafts and the to-do counter in the header update by themselves while a page is open
- **04.09** · Counts of your own feed sets follow at once after marking posts as read
- **04.08** · Changes of blocks, friend requests and friendships are limited per minute
- **04.07** · Sending the same privacy, post, draft, schedule or vote form twice at once runs one after the other
- **04.06** · Pages that show counts, feed choices, reaction and poll numbers and link cards load them from a short-lived cache that follows every change
- **04.05** · Long scheduled tasks are never run twice at the same time
- **04.04** · Work queued just before an interruption, such as a confirmation email, the announcement of a post or a change of older posts, is asked for again on its own, and done once
- **04.03** · While Redis cannot be reached the portal answers that it is temporarily unavailable, offers to try again and reports it at /api/health
- **04.02** · Redis is now required: it holds sessions, the cache, locks, rate limits and the queue of background jobs, while all data stays in SQLite
- **03.88** · Newer page navigation library: a change shown before the server answered can no longer turn up on another page

#### Statistics

- **05.01** · Numbers of fewer than five readers are now hidden for single days, publications and narrowed totals too, and figures for reading, returns and link presses show their values
- **05.00** · Reading depth and pace: how far posts are read, how long it takes, where readers stop and which chapters they return to; small groups of readers are not shown
- **04.99** · Authors see under Statistics how many readers their publications reached, from where, and how often they came back, with periods, comparison and filters

#### Privacy

- **04.98** · The temporary link screen now says plainly that somebody signed out who holds a link can read the post
- **04.94** · The list of older posts in the designer of signs no longer names people kept apart by a block
- **04.93** · Deleting a circle and naming another in its place now counts as a change of readers: earlier versions of those posts are no longer shown to readers
- **04.91** · Blocking somebody now ends the temporary links to all your posts
- **04.76** · A command, avatars:clean, writes photos stored earlier anew without that data
- **04.75** · Profile photos are re-encoded on upload, so no location or camera data is stored with them
- **04.19** · The list of excluded people shows a placeholder whenever it is being read again
- **04.17** · The privacy screen and the friends page open sooner: excluded people and the friends you can introduce arrive right after, with a way to try again

#### Comments

- **04.95** · A quote of words since removed from a post is shown to other readers no further back than the post's history
- **03.86** · A private reply can no longer be taken as the answer to a question everyone can read, and a closed discussion takes no edits
- **03.85** · Fixed: line breaks count once, editing and quoting keep the names you cannot see, long branches unfold to the end, folded replies stay folded, a quoted line of the post is marked, J and K work anywhere on the page and an unfinished reply keeps its picture
- **03.84** · Fixed: asking the writers of a branch whether it may become a post now works, and a branch too long for one post says so
- **03.83** · A reply without your name stays visible through a block, so blocking cannot reveal who wrote it, and any reply of somebody else can be hidden
- **03.82** · The summary of new replies shows only when you come back to a discussion
- **03.81** · Opening and closing times of a discussion keep their own time zones
- **03.80** · Consent to make a post from a branch is asked again when the branch changes, one refusal ends the question, and the author no longer sees how many answers are missing
- **03.79** · A muted branch no longer marks what is new in it
- **03.78** · Make a separate post from a useful branch once everybody who wrote in it agrees
- **03.77** · Follow a discussion or a branch, mute a branch, stop following once a question is solved and see what is new since your last visit
- **03.76** · Find replies across discussions on the new Discussions page, with filters by post, branch, writer, questions, links, mentions and more
- **03.75** · Pin your own reply, link related branches and add editorial notes to the discussion under your post
- **03.74** · Ask a question under a post, mark its solution and reopen it, and add reasoning to your own answer

#### Localization

- **04.78** · A language that is not on offer falls back to English in messages and email too, not only on the pages
- **04.77** · Interface languages are listed in one place, and the build stops when a listed language misses a text

#### Replies

- **04.62** · Pictures on replies are prepared by the same steps as other pictures, without holding up other requests while they are processed

#### Reactions

- **04.50** · When a sign cannot be retired, the reason is shown beside the list of signs
- **04.49** · Signs keep the order you give them, a new version that no longer suits a kind of post is passed over for it, and the reason a set cannot be published is shown
- **04.48** · Designers can make sets of their own signs, preview them, give them to posts and publish new versions
- **04.47** · The post author's reaction is shown apart from the others where the author lets you see it
- **04.46** · A post keeps the reaction set it was published with, and a holiday set can be offered between two dates
- **03.87** · Fixed: the reaction you gave before several were allowed stays when you add another

#### Email

- **04.40** · Mail can be sent through an external server over TLS with a login
- **04.20** · Mail that has no formatted version is sent as plain text, so it no longer arrives blank in programs that prefer formatted mail

#### Following

- **04.18** · Follow and unfollow buttons now answer at once, and go back with a notice if the change is refused

#### Lists

- **04.16** · Your posts, mentions, friends and follow lists now grow with a Show more button and keep your place, with a way to try again if a part fails to load

#### Blocking

- **03.96** · After blocking somebody, or signing in, going back in the browser no longer shows pages saved before

#### Errors

- **03.91** · Blocks that load or refresh by themselves no longer cancel the placeholder or the time limit of the page you are opening
- **03.90** · A form sent from a page left open too long, or after being signed out elsewhere, keeps what you typed and says how to send it again

### 2026-12-29

#### Comments

- **03.73** · Post authors can let readers give several reactions to a post and its replies
- **03.72** · Open and close replies at set times with a note on closing, keep one branch open, or let only people named in the post reply
- **03.65** · Fixed: deep branches stop moving right, long replies are marked read, and opened replies stay open when more branches are loaded
- **03.64** · Fixed: a sent or discarded reply no longer comes back in the form, a refused one stays in place, and your chosen order is kept while you move around the discussion
- **03.63** · A reply can be moved to answer the post instead, branches can be stepped through with buttons, and a failed load of further branches can be tried again
- **03.61** · New and edited replies are marked, with a jump to the next unread one and marking a whole branch read
- **03.60** · Write replies with a picture, a quoted line, named people, without your name or for the post author only; what you type is kept and long replies can be trimmed
- **03.59** · A post's page shows its discussion as branches with folding, a way up from deep replies, links to a single reply and a view of a conversation between two people
- **03.58** · Every reply has a permanent link, edits are marked with an optional correction note, and demo posts come with ready discussions
- **03.57** · Replies under posts are stored with their place in a discussion: who may read and write them follows the post, a reply can be private to the post author, and deleting one keeps the replies under it

#### Reactions

- **03.71** · Choose who sees your reactions, hide numbers, and turn off animation or vibration in the settings
- **03.70** · See who reacted, search the names that are shown to you and filter them by sign; friends come first
- **03.69** · React to posts and replies with six signs: a tap for your usual one, a hold or a button for all of them, also by keyboard

#### Feed

- **03.68** · See everything opens all posts even when a set starts the home screen
- **03.67** · A set no longer reports unreadable sources when one author is named twice
- **03.66** · Show more on a home screen that opens on a set stays in that set
- **03.62** · Cards say how many replies a post has, and two new orders raise posts with a friend's new reply or with lively discussion
- **03.56** · Show new posts always shows the new posts as cards
- **03.55** · A copy published after the list was read no longer makes a stack disappear
- **03.54** · Long posts laid out in columns show the start of their text
- **03.53** · Two ways to one page stack when the page declares the same address for both
- **03.52** · Posts that link through words now stack with other copies of the same address
- **03.51** · An open set shows its number of new posts on the home tabs, explains why it is empty and leads to its sources, and leaving a source out of sharing shows only once saved.
- **03.50** · Compare two sets by what only one has, shared authors, reach and posts per day.
- **03.49** · Share a set's composition by link without your private sources, take a copy and apply the original's later changes.
- **03.48** · A set can have a key, a tab on the home screen, be the one it opens on, stay hidden until a date, and be ordered, duplicated or deleted.
- **03.47** · Your sets: put together a feed from authors, topics and other sets, with conditions, a period and a trial on one post.
- **03.46** · A post edited so that one of your rules hides it now leaves the open feed, and merge suggestions and overlap warnings take rules in between into account.
- **03.45** · Counting old posts for less now also lowers the ones already seen.
- **03.44** · A list kept in your own order follows your rules and hidden sources as soon as you change them, and keeps pinned places.
- **03.43** · Hiding rules are now kept in mind between visits, so long feeds open without checking every post again.
- **03.42** · Turning a hiding rule on or off and reordering rules now shows at once, and is put back if the server refuses.
- **03.41** · Folded and withdrawn posts are no longer marked read in passing, and summaries and stacks stay steady when posts are withdrawn or choices change
- **03.40** · Night posts and several posts of one author in a day fold into a summary that opens from the first, hour by hour
- **03.39** · Prefer a version, keep a post apart, show all copies from someone or hide one copy, and undo any of it in feed settings
- **03.38** · Posts with the same link or pictures are stacked into one card with all versions under it
- **03.37** · Cards are numbered for screen readers and long posts open from the keyboard
- **03.36** · Read a post on its own with a chosen line width, turning it screen by screen
- **03.35** · Choose how your feed looks: cards, two columns, image tiles or a text list, preview length, dates, avatars, card actions and a swipe to skip
- **03.34** · Marking older posts as read follows the time they came out, and a card left on screen in a hidden tab is counted when you return
- **03.33** · Co-authors are asked again when a post is opened to more readers, and their names update in open feeds
- **03.32** · A new vote count no longer replaces the words of a corrected post before you ask for them
- **03.31** · Reading history and rule trials no longer show a name that a block hides
- **03.30** · Pinned positions also hold on a chosen day, and priority samples always show the latest choice
- **03.29** · Adding a hiding rule a second time now takes its new options, and editing a rule keeps the author it spares
- **03.28** · Priority samples follow each change of the weights
- **03.27** · Ask any post why it is where it is, see which posts are not from your subscriptions and keep positions for the visit
- **03.26** · Favourites first now keeps the share of favourites on every page
- **03.25** · Try priorities on samples, compare two profiles, undo the last change or return to neutral
- **03.24** · A new order by your own priorities: raise favourites or long texts, lower outside links, let old news count for less and spread out authors and topics
- **03.23** · See how many posts your rules keep out, show one of them once, or undo all filtering for the visit
- **03.22** · Try a rule on recent posts and see the matching words marked before saving it
- **03.21** · Rules are tried in your order, repeats and conflicts are pointed out and word rules can be merged
- **03.20** · Your own rules keep posts out of the feed by words or phrases, picture galleries, attached pictures or linked sites, with exceptions, an end date and rest for single feeds
- **03.19** · Find an author opens the search by address
- **03.18** · A post just published shows in the feed at once, and an older view no longer claims everything is hidden
- **03.17** · A follow request that is still waiting is shown as waiting when looking a source up
- **03.16** · Only followed authors can be unfollowed from the source review, and favourites are never cut from the source list
- **03.15** · The source review and return calendar no longer name people whose profile is closed to you
- **03.14** · One line marks the last visit, below the newest posts that came out since
- **03.13** · The place where reading stopped is kept even when no new post came on screen
- **03.12** · A post counts as read only when at least half of it stays on the screen, and new posts you ask for are brought into view with your filters kept
- **03.11** · Fixed a page link that could show a post still within its undo time
- **03.10** · Day headings, a count of posts left, a pause after a chosen number of posts, a button back to the top and J and K to move between posts
- **03.09** · Open the feed on any day or the start of a week and return to where you were
- **03.08** · A reading history you can search and clean up, with private reading and a choice of how long it is kept
- **03.07** · Read and unread marks, with a way to mark one post or everything older
- **03.06** · Posts that are withdrawn or restricted leave an open feed at once, and corrected posts wait for your click
- **03.05** · An open feed now tells you about new posts and shows them when you ask, without moving your place
- **03.00** · A feed that fails to load or to filter now says so with a retry, a paused author can be given another month, and topic or starter set addresses are accepted.
- **02.99** · An empty feed now says why, and suggests people and example posts when you follow nobody yet.
- **02.98** · Feed settings: start tab, remember it per device, open where you left off and put favourites first.
- **02.97** · A new Feed sources screen: add by address, hide for a month or for good, favourites, return dates, a review of quiet sources and bulk unfollowing.
- **02.96** · The home screen is now a feed of your friends, followed authors and topics, with tabs, filters, new-post marks and a show more button.

#### Posts

- **03.04** · Link cards keep their pictures through network errors, show a refreshed page as it arrives, and are cleared away with deleted posts and accounts
- **03.03** · Widening the readers of a scheduled post now asks for confirmation, and blocked co-authors are not shown to each other
- **03.02** · Co-authors approve exactly what they saw, are asked again after a published post changes, and lose access to unpublished posts when the friendship ends
- **03.01** · Held or delayed scheduled posts no longer hold up other people's, and a queue that was down sends them once it is back
- **02.95** · Scale polls no longer call a tie when averages only round alike
- **02.94** · A poll added by a correction runs from the moment it was added
- **02.93** · An open post refreshes its poll results by itself while the tab is visible
- **02.92** · Authors can remove answers that voters added to their poll
- **02.91** · A refused mention no longer highlights words as the reader's name
- **02.90** · A block now removes a waiting mention request from your sent list
- **02.89** · Permission to mention somebody is checked again when the post is published
- **02.88** · The link card form keeps what you saved, the card stays when tracking tags are removed and names the page's language
- **02.87** · A co-author's approval now covers the link card too, and a waiting scheduled post says why
- **02.86** · Demo accounts show co-authors, posts with an end and link cards
- **02.85** · Filter your posts by those with a link card
- **02.84** · Remove tracking tags from links before publishing, and see where a link goes when its words name another site
- **02.83** · Show a card for a web address in a post, with your own title, cover, size and place
- **02.82** · Set when a post stops being shown, get a warning before and point readers to a newer post
- **02.81** · Ask friends to sign a post with you; it waits for their approval of the text as it is and names them underneath
- **02.80** · Late, held or failed publications are shown to their author instead of going out silently
- **02.79** · A queue of scheduled posts: move one or several, publish early, take them back to drafts or hold them all
- **02.78** · Schedule a finished draft for a date, time and time zone, with a warning when that time comes twice, never or close to another post
- **02.77** · Tabs in code pasted into a code block are kept
- **02.76** · Copied blocks keep their structure in another tab, and new blocks and pictures land exactly where they were asked for
- **02.75** · Cutting and pasting inside the editor keeps list levels, pictures, column settings, polls and bold or italic text from other editors
- **02.74** · A picture just taken out of a draft stays available to undo for a day
- **02.73** · Keeping both versions of clashing columns or polls now saves without an error
- **02.72** · Pictures of poll answers stay visible in the editor after two versions of a draft are settled
- **02.71** · Looking at a post through a reader's eyes no longer shows how that reader voted
- **02.70** · Keep a poll's quorum within what can be saved
- **02.69** · Reorder poll answers by dragging, with the keyboard or with buttons
- **02.68** · Poll results as an accessible table with the share base, ties and the quorum, optionally hidden until voting closes
- **02.67** · Vote, change or withdraw your vote until voting closes, abstain, and add answers where the author allows it
- **02.66** · Add polls to posts: one answer, several, ranking or a rating scale, with pictures, a closing time and a quorum
- **02.64** · A list of mentions waiting for you, posts that mention you and your own requests
- **02.63** · Accept, decline or remove a mention of yourself without the post being deleted
- **02.62** · A mention links only with the person's permission and shows as plain text otherwise, without saying why to others
- **02.61** · Mention people by typing @ in the composer, with photos and handles to tell namesakes apart
- **02.60** · Readers of a post that was put away or deleted are told so, without anything of its content
- **02.59** · Saving an old tab no longer brings back removed paragraphs, and the history of corrections shows removed pictures
- **02.58** · Code is shown as written, without joined characters, and nothing is rewritten while typing inside it
- **02.57** · Code is coloured by its language, can show line numbers and is copied without them
- **02.56** · Pasted text keeps its structure and links, loses outside styles and shows what was removed
- **02.55** · Drag blocks or move them with the keyboard, choose several to duplicate, copy, turn into cards or columns, or delete
- **02.54** · Add blocks from a palette opened with a slash, with an example of each kind and the often used ones first
- **02.53** · Make text bold, italic, struck through, highlighted or inline code, centre a short paragraph and insert a space that does not break
- **02.52** · Write with headings, quotes and their source, bulleted, numbered and checklist lists, code, dividers, cards and cards in two or three columns
- **02.51** · Pictures removed from a draft are deleted a day later, and publication notices work on every server clock
- **02.50** · Back and Forward ask before unsaved text is dropped, and keeping today's members holds after saving a draft
- **02.49** · Narrowing older posts can be started again after an attempt failed
- **02.48** · Temporary links stay closed once the audience was tightened, even if nobody could read the post then
- **02.47** · A preview no longer shows any sign that a reader blocked you
- **02.46** · Only friends and people whose profile you may see can be named as excluded readers
- **02.45** · Profiles ask search engines not to list posts their authors did not offer
- **02.44** · Text taken back within the undo time never appears in a later history of corrections
- **02.43** · A correction made in another tab is never overwritten by an older one
- **02.42** · Both versions of a clashing draft are kept to go back to
- **02.41** · A cleared draft stays in the list, so its text can be had back
- **02.40** · Profiles list the posts each visitor may read
- **02.39** · Pin posts to your profile, move them to an archive or delete them with time to undo
- **02.38** · Published posts can be corrected at the same address, with a note and an optional public history
- **02.37** · A check of the final look before publishing
- **02.36** · Checkpoints, named points and branches of a draft, with side by side comparison
- **02.35** · A drafts page with search, filters, readiness, putting aside and deleting unused pictures
- **02.34** · Drafts are saved while you write, say when they are not, and merge changes made in two places
- **02.29** · Icons for installing the site and using it from the share menu
- **02.28** · The preview no longer lets a reader's block be noticed
- **02.27** · People named on a post can be seen and removed even when they are not friends
- **02.26** · The audience preview shows the post as a signed-out visitor or a friend would get it
- **02.23** · Send text and links to the composer from the share menu of an installed site
- **02.22** · Your posts are listed with filters by audience, format, stage and date
- **02.21** · Temporary links, embedding and search engine choices for public posts
- **02.20** · Take a publication back for a short while after posting
- **02.19** · Choose who reads each post, with exclusions, chosen circles and a preview of the readers
- **02.18** · Write posts with text and pictures, save drafts and continue the last one

#### Privacy

- **02.65** · Choose who can mention you and whether public mentions wait for your consent
- **02.25** · Narrow who reads many older posts at once
- **02.24** · Set where new posts start and who may pass them on
- **02.06** · Open your friend list and follower lists to chosen circles
- **01.77** · You can exclude and check somebody by handle even when their own profile card is hidden from you
- **01.76** · The questionnaire shows how many people each audience reaches before anything is published
- **01.56** · Screen readers hear each active filter with its chosen value
- **01.55** · The person check never shows an answer for a handle you have since changed
- **01.54** · Limited profile mode shows only your name, handle and photo to people who are not your friends
- **01.53** · Check what a chosen person sees of your profile, and why
- **01.52** · Exclude particular people from a part of your profile
- **01.51** · A Privacy screen in Settings lists who sees each part of your profile, with filters
- **01.50** · Accounts under a temporary block are no longer shown to others
- **01.49** · Showing more of your profile to anyone now asks you to confirm, with the numbers
- **01.48** · The profile form shows how many people each part reaches
- **01.47** · Profile photos are shown only to people who may see your profile card

#### Following

- **02.33** · The circle filter of friend requests no longer tells who knows a friend with a hidden card
- **02.32** · Blocking takes each person out of the other's starter sets
- **02.31** · Editing a starter set keeps the authors who are out of sight for the moment
- **02.30** · An author can no longer tell from their follower list who paused them

#### Friends

- **02.17** · Switching the friends module off also removes its menu links
- **02.16** · Refused people who are blocked no longer show in friend settings
- **02.15** · The unfriend question also names the friend and follower lists that close
- **02.14** · Copying the address of somebody's profile is offered only when they allow it
- **02.13** · Friends are no longer filtered by their interests, and follow topics come from the portal's list
- **02.12** · Mutual friend numbers are no longer shown for somebody whose friend list is closed to you
- **02.11** · Introductions are offered and shown only between people who may see each other's profile
- **02.10** · "Where this circle counts" lists only the rules in force
- **02.09** · Combining circles reports a missing choice on the form
- **02.08** · Deleting a restricted circle now asks for your agreement instead of doing nothing
- **02.07** · Compare and combine is offered from the first circle, with a placeholder while comparing
- **02.05** · Keep or drop your follow when ending a friendship
- **02.04** · Public starter sets of authors that can be previewed and followed at once
- **02.03** · Follow people, approve or refuse follow requests, pause follows and see who follows each other
- **02.02** · Filter friends and friend requests by circle
- **02.01** · Restricted circles limit their members to public information, and a circle can take every new friend
- **02.00** · Private circles of friends with a color, symbol and quick access, batch changes, comparison, combining, history and undo
- **01.97** · Reminder and postponed dates are written in your own date format, and the anniversary line reads correctly for one year
- **01.96** · Switching the friends module off now also closes its pages
- **01.94** · Friend settings: who may ask, pause new requests, list visibility, contact sharing and refused people
- **01.93** · Friend lists on profiles, shown as far as their owner shares them
- **01.92** · Introduce two friends; they connect only when both agree
- **01.91** · Unfriending shows what will change before it happens
- **01.90** · Private nickname, note, reminder, pin, post mute and anniversary switch for each friend
- **01.89** · A friend list with pinned friends first, filters and ordering
- **01.88** · Friend requests: ask from a profile with a short note, accept, decline, postpone or take back, on a new Requests screen
- **01.87** · Demo accounts have friendships, friend requests in every state and private notes
- **01.86** · Any part of your profile can be shown to friends only, with a preview of what friends see

#### Safety

- **01.99** · The date filters of blocked people, friend requests and friends count days in your own time zone
- **01.98** · Removing an exclusion or limited mode also asks for confirmation when the only person who would gain access is one you block for now
- **01.95** · Quiet restriction can now be chosen; it keeps a person's requests and introductions out of sight
- **01.82** · Unblocking from a profile leads to the list of blocked people, so it never ends on a missing page
- **01.81** · Somebody whose profile you cannot open can be blocked by their handle
- **01.80** · Blocked people, under Settings, lists your blocks with filters, adds time to temporary ones and asks before unblocking
- **01.79** · Block somebody from their profile, after seeing what happens, for a chosen time and with a private note
- **01.78** · Two people kept apart by a block no longer see each other's profile or photo

#### Design

- **01.85** · The side menu marks All sections on a section without its own row, and names your profile when folded
- **01.84** · A signed-in person who opens help or another public page keeps their header and can go on or log out
- **01.83** · Help for signing in is offered in the bar of the entry screens
- **01.75** · Hints at the lower edge of the screen open upward and the guest bar fits small phones
- **01.74** · Settings and breadcrumbs list only the screens your account may open
- **01.73** · Quick changes to pins and the side menu no longer undo each other
- **01.72** · Home links show their name on focus, and tabs are no longer offered as pins
- **01.71** · Help on phones opens at the topic of the current screen
- **01.70** · A slow page can be cancelled, is given up after 30 seconds and never replaces the screen afterwards
- **01.69** · Breadcrumbs show where a screen sits and lead back to the section you came from
- **01.68** · The side menu folds to icons, has three widths and keeps your choice
- **01.67** · Pin up to eight sections to the side menu and change their order
- **01.66** · Old addresses such as /home and /friends lead to their new ones
- **01.65** · New public pages: About, Help, Contact, Report a problem, Community rules and Cookies
- **01.64** · Sections that are not built yet have screens that say what cannot be done and offer what can
- **01.63** · Guest screens share one bar with home, log in, create account and theme
- **01.62** · A footer on every screen with sections, account, help and rules links, a compact one on single-task screens
- **01.61** · A new header with search, a Create menu, a list of every section, message and notification panels, open tasks, help for the current screen and a network status sign
- **01.60** · Arrows for going and chevrons for opening are told apart and follow right-to-left layouts
- **01.59** · Privacy shows a scale of audiences with a legend, a lock marks what only you see, and the filter button counts active conditions
- **01.58** · Status signs have their own shape and words, and the current page is marked by a bar as well as colour
- **01.57** · Every input has an icon, and icon-only buttons show their name on hover and keyboard focus
- **01.45** · A stand-in page for the web server while the application is down
- **01.44** · Error pages say what happened and offer a way on
- **01.43** · Long file names and the search field fit very narrow phones
- **01.42** · The key, clear and show buttons of password fields sit inside the field
- **01.41** · Pages fade in softly when you move between them
- **01.40** · Every drop-down, menu entry and date picker month and year has an icon
- **01.37** · Every form has a visible heading that names it
- **01.36** · Checking a handle and uploading a photo show their progress, with a retry when a check fails
- **01.35** · Pages that take a moment to load show an outline of what is coming
- **01.34** · Buttons show a spinner while their action runs and keep their width
- **01.33** · Restyled interface with its own layouts for sign-in, single-task and reading pages, main navigation at the bottom on phones, and clearer focus and colours in both themes.
- **01.22** · All styles now live in a single SCSS file processed by the latest Tailwind CSS.
- **01.20** · Larger touch targets for search and select boxes on phones, and a clearer name for the account menu.
- **01.17** · Very wide screens get larger text, and phones keep clear of notches.
- **01.16** · Pages are rendered on the server, and styling now uses the latest Tailwind CSS with a single style file and locally bundled Font Awesome icons.
- **01.15** · Empty states for sections that are not built yet.
- **01.14** · Top bar, side columns and feed layout with light and dark themes, usable on phones.

#### Setup

- **01.46** · The built stylesheet no longer depends on the previous build
- **01.21** · One command now runs every check of the project.
- **01.19** · Server-side rendering uses its own port, so it cannot collide with another application.
- **01.18** · The development server is served from the site's own address, so the browser contacts no other host.
- **01.05** · The Vite development server now uses port 5273.
- **01.04** · Fixed the continuous integration workflow file.
- **01.01** · Switched the database to SQLite and removed the Redis and SQS features.
- **01.00** · Created the project from the official Laravel for Rust starter application.

#### Authentication

- **01.39** · Signing up again with a taken address emails its owner at most once an hour
- **01.38** · No new device email after your first sign-in or after resetting your password from that browser
- **01.32** · Email confirmation now has its own screens: a preview before confirming, resend with a countdown, address correction, and clean-up of accounts that were never confirmed.
- **01.30** · Password recovery with single-use links, sign-out of other sessions after a reset, and a recovery request page for a lost mailbox.
- **01.29** · Sign in with email or handle, with attempt limits, temporary account freeze, session protection and a notice on sign-in from a new device.
- **01.11** · Two-factor authentication with an authenticator app and recovery codes.
- **01.10** · Password confirmation before sensitive settings, password change and log out of other sessions.
- **01.09** · Forgotten password reset by email.
- **01.08** · Log in with "Remember me", log out, and rate-limited sign-in.
- **01.07** · Registration with first and last name, optional birth date and gender, and email confirmation.

#### Profile

- **01.31** · Step-by-step questionnaire with autosave, a summary with previews, and a choice of starting interests.
- **01.28** · Separate display name and handle with availability checks, a reservation period for old handles, temporary redirects, a QR code and a settings page for names.
- **01.13** · Profile page with cover, photo and tabs.
- **01.12** · Edit your name, email address and profile photo, or delete your account.

#### Interface

- **01.27** · Every control is now a shared custom component: date picker, select, checkbox, file picker, menu, dialogs, tooltips and notifications, with icons from one registry.

#### Passwords

- **01.26** · New passwords follow one server policy, shown while typing, with a reveal button, a Caps Lock hint and a list of common passwords that are refused.

#### Demo data

- **01.25** · Ten demo accounts with complete English profiles can be seeded for local testing; seeding is refused in production.

#### Profiles

- **01.24** · New onboarding questionnaire, public profile cards at /u/handle with per-field visibility, and /feed and /people replace /home and /friends.

#### Registration

- **01.23** · Accounts now need a birth date (13 or older) and accepted terms, get the same answer whether or not the address is taken, and are stored together with a draft profile.

#### Localization

- **01.06** · The interface is in English, and every text lives in one translation file per language.

#### Documentation

- **01.03** · Added a versioned changelog, kept in CHANGELOG.md and the README.
- **01.02** · Replaced the starter README with a description of SocialRust and setup steps.

<p align="center">
	<img width="150" height="150" src="https://github.com/CapSoftware/Cap/blob/main/apps/desktop/src-tauri/icons/Square310x310Logo.png" alt="Vexy Screensese logo">
</p>

<h1 align="center">Vexy Screensese</h1>

<p align="center">
	Beautiful, shareable screen recordings. Open source, fast, and built for teams that want to own their data.
</p>

<p align="center">
	<a href="https://screensese.vexy.dev">Website</a>
	 |
	<a href="https://screensese.vexy.dev/download">Download</a>
	 |
	<a href="https://screensese.vexy.dev/docs">Docs</a>
	 |
	<a href="https://screensese.vexy.dev/pricing">Pricing</a>
	 |
	<a href="https://cap.link/discord">Discord</a>
</p>

<p align="center">
	<a href="https://console.algora.io/org/CapSoftware/bounties?status=open">
		<img src="https://img.shields.io/endpoint?url=https%3A%2F%2Fconsole.algora.io%2Fapi%2Fshields%2FCapSoftware%2Fbounties%3Fstatus%3Dopen" alt="Open bounties">
	</a>
</p>

<img src="https://raw.githubusercontent.com/CapSoftware/Cap/refs/heads/main/apps/web/public/landing-cover.png" alt="Vexy Screensese app preview">

Vexy Screensese is the open source alternative to Loom. It gives you fast screen recording, polished local editing, instant share links, comments, transcripts, analytics, team workspaces, custom domains, custom S3 storage, and full self-hosting when you need complete control.

Use Vexy Screensese for product demos, bug reports, onboarding, tutorials, design reviews, engineering walkthroughs, async standups, client updates, and any moment where showing the work is faster than scheduling another call.

## Why Vexy Screensese

- **Record, edit, share.** Capture your screen, camera, and microphone, then share a link or export a finished video.
- **Instant Mode for speed.** Upload while recording and get a shareable link the moment you stop.
- **Studio Mode for polish.** Record locally, edit with backgrounds, zooms, trimming, captions, and export controls.
- **Desktop apps for your team.** Vexy Screensese runs on macOS and Windows, with a web dashboard for viewing, sharing, and managing recordings.
- **Own your storage.** Use Vexy Screensese Cloud, connect your own S3-compatible bucket, keep recordings local, or self-host the full platform.
- **Privacy by default.** Share publicly or privately, add passwords, use your own domain, or keep sensitive recordings off hosted infrastructure.
- **Async collaboration.** Comments, reactions, transcripts, viewer analytics, and team workspaces keep feedback attached to the video.
- **Vexy Screensese AI.** Generate titles, summaries, clickable chapters, captions, and transcripts automatically.
- **Move from Loom.** Import existing Loom videos into Vexy Screensese and keep your library in one place.

## Recording Modes

| Mode         | Best for                                        | How it works                                                                                      |
| ------------ | ----------------------------------------------- | ------------------------------------------------------------------------------------------------- |
| Instant Mode | Fast feedback, bug reports, async updates       | Vexy Screensese uploads while you record, then gives you a share link as soon as recording stops. |
| Studio Mode  | Product demos, tutorials, launches, client work | Vexy Screensese records locally, opens the editor, and lets you export or share a polished video. |

## Data Ownership

Vexy Screensese is designed for people and teams who do not want their recording workflow locked inside a black box.

- Use Vexy Screensese Cloud for the fastest hosted experience.
- Connect AWS S3, Cloudflare R2, Backblaze B2, MinIO, Wasabi, or another S3-compatible provider.
- Serve share pages from your own domain.
- Self-host Vexy Screensese Web, the API, database, media server, and object storage with Docker Compose.
- Point Vexy Screensese Desktop at your self-hosted instance from `Settings > Vexy Screensese Server URL`.

## Get Started

For most users, the fastest path is:

1. Download Vexy Screensese for macOS or Windows from [screensese.vexy.dev/download](https://screensese.vexy.dev/download).
1. Sign in or create an account.
1. Choose Instant Mode or Studio Mode.
1. Record your first Vexy Screensese.
1. Share the link, export the file, or keep it local.

The full product docs live at [screensese.vexy.dev/docs](https://screensese.vexy.dev/docs).

## Self-Hosting

The fastest way to self-host Vexy Screensese Web is Docker Compose:

```bash
git clone https://github.com/CapSoftware/Cap.git
cd Vexy Screensese
docker compose up -d
```

Vexy Screensese will be available at `http://localhost:3000`.

Login links appear in the service logs when email is not configured:

```bash
docker compose logs cap-web
```

### Deployment Options

| Method                                             | Best for                                                       |
| -------------------------------------------------- | -------------------------------------------------------------- |
| Docker Compose                                     | VPS, home servers, and any Docker-capable host                 |
| [Railway](https://railway.com/new/template/PwpGcf) | One-click managed hosting                                      |
| Coolify                                            | Self-hosted PaaS deployments with `docker-compose.coolify.yml` |

[![Deploy on Railway](https://railway.com/button.svg)](https://railway.com/new/template/PwpGcf)

For production, configure public URLs and replace the default secrets before exposing the deployment to the internet:

```bash
CAP_URL=https://cap.yourdomain.com
S3_PUBLIC_URL=https://s3.yourdomain.com
```

See the [self-hosting guide](https://screensese.vexy.dev/docs/self-hosting) for email setup, AI providers, SSL, storage, production hardening, and troubleshooting.

## Local Development

Vexy Screensese is a Turborepo monorepo with Rust, TypeScript, Tauri, SolidStart, Next.js, Drizzle, MySQL, Tailwind CSS, and shared media crates.

Requirements:

- Node.js 20 or newer
- Bun 1.4.0
- Rust 1.88 or newer
- Docker for MySQL, MinIO, and local services

Install and set up the repo:

```bash
bun install
bun run env-setup
bun run cap-setup
```

Common commands:

| Command                 | Purpose                                   |
| ----------------------- | ----------------------------------------- |
| `bun run dev`           | Start the full local development stack    |
| `bun run dev:web`       | Start the web app without the desktop app |
| `bun run dev:desktop`   | Start the desktop app                     |
| `bun run build`         | Build the workspace                       |
| `bun run tauri:build`   | Build the desktop release                 |
| `bun run lint`          | Run Biome linting                         |
| `bun run format`        | Format with Biome                         |
| `bun run typecheck`     | Run TypeScript project references         |
| `cargo test -p <crate>` | Run Rust tests for a crate                |

Database commands:

| Command               | Purpose                     |
| --------------------- | --------------------------- |
| `bun run db:generate` | Generate database artifacts |
| `bun run db:push`     | Push schema changes         |
| `bun run db:studio`   | Open Drizzle Studio         |

## Repository Map

| Path                    | What lives there                                                                        |
| ----------------------- | --------------------------------------------------------------------------------------- |
| `apps/desktop`          | Tauri v2 desktop app with SolidStart UI and Rust backend                                |
| `apps/web`              | Next.js web app for marketing, docs, dashboard, sharing, API routes, and auth           |
| `apps/cli`              | Rust CLI                                                                                |
| `apps/media-server`     | Media processing service used by the web app                                            |
| `apps/discord-bot`      | Discord integration                                                                     |
| `packages/database`     | Drizzle schema and database access                                                      |
| `packages/ui`           | Shared React UI                                                                         |
| `packages/ui-solid`     | Shared Solid UI                                                                         |
| `packages/web-backend`  | Backend service layer                                                                   |
| `packages/web-domain`   | Web domain models and types                                                             |
| `packages/env`          | Environment validation                                                                  |
| `packages/sdk-embed`    | Embed SDK                                                                               |
| `packages/sdk-recorder` | Recorder SDK                                                                            |
| `crates/*`              | Recording, capture, camera, audio, encoding, rendering, muxing, export, and test crates |
| `scripts/*`             | Setup, analytics, build, and maintenance tooling                                        |
| `infra/*`               | Infrastructure configuration                                                            |

The web API uses Effect and `@effect/platform` HTTP APIs. Desktop capture and export paths are backed by Rust crates for fast recording, rendering, and platform-specific media access.

## Analytics

Vexy Screensese uses [Tinybird](https://www.tinybird.co) for viewer telemetry dashboards. Set `TINYBIRD_ADMIN_TOKEN` or `TINYBIRD_TOKEN` before running analytics commands.

| Command                   | Purpose                                                                 |
| ------------------------- | ----------------------------------------------------------------------- |
| `bun run analytics:setup` | Deploy Tinybird datasources and pipes from `scripts/analytics/tinybird` |
| `bun run analytics:check` | Validate that the Tinybird workspace matches the app expectations       |

`analytics:setup` can remove Tinybird resources outside the checked-in analytics configuration. Use it only against the workspace you intend to manage from this repo.

## Contributing

Vexy Screensese is built in public. Issues, pull requests, design feedback, bug reports, docs fixes, and bounties are welcome.

- Read [CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.
- Join the community on [Discord](https://cap.link/discord).
- Check open bounties on [Algora](https://console.algora.io/org/CapSoftware/bounties?status=open).

## License

Portions of this software are licensed as follows:

- Code in the `cap-camera*` and `scap-*` crate families is licensed under the MIT License. See [licenses/LICENSE-MIT](https://github.com/CapSoftware/Cap/blob/main/licenses/LICENSE-MIT).
- Third-party components are licensed under the original license provided by their owner.
- All other content not mentioned above is available under the AGPLv3 license as defined in [LICENSE](https://github.com/CapSoftware/Cap/blob/main/LICENSE).

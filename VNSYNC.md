# VNSYNC

VNSYNC is an open-source tool for syncing visual novel save files across devices.

## Features

- Cross-platform save file syncing (Windows, Linux/Steam Deck, macOS, Android)
- Fast, efficient delta/compressed syncing
- Event-driven sync (on game exit / file watcher) and scheduled sync
- Support for multiple visual novel engines and save formats (including Windows Registry & Proton/Wine path presets)
- Conflict resolution and point-in-time version history / rollback
- Easy-to-use interface with self-hosted or managed cloud backend

## Licensing & Monetization Model

VNSYNC uses an **Open-Source App + Paid Managed Cloud** model:

- **Open Source (Core Client & Self-Hosted Server)**: All core syncing features remain free and open source (`MIT` for client & engine presets, `AGPL-3.0` for self-hosted server).
- **Paid Managed Cloud**: Monetizes hosted cloud storage, longer version retention, higher device limits, **priority support**, and **early beta access**.
- **Payment Provider**: [Polar.sh](https://polar.sh) (Merchant of Record — handles global VAT/sales tax and supports individual payouts in Cambodia via Stripe Connect Express).

## Plan & Pricing

All plans include **100% of core syncing features**. Paid plans add managed cloud capacity, retention, priority support, and beta access.

| Feature | Free Cloud | Cloud Plus (~$2.50/mo) | Cloud Pro (~$5/mo) | Self-Hosted |
| :--- | :--- | :--- | :--- | :--- |
| **Core Sync Features** | All included | All included | All included | All included |
| **Cloud Storage** | 250 MB | 2 GB | 10 GB | Unlimited (Own Infra) |
| **Devices** | Up to 4 | Up to 12 | Unlimited | Unlimited |
| **Active Save Expiry** | None (inactive > 6 mo warned) | Never | Never | Never |
| **Version History / Rollback** | 7 days (last 5 versions) | 30 days (last 50 versions) | 180 days + Pinned Snapshots | Unlimited |
| **Priority Support** | Community | Priority | Priority | Community |
| **Beta Access** | Stable releases | Early beta access | Early beta access | Stable / Build from source |

## Frontend

- **Dashboard**: Game library, sync status per title, last synced device/timestamp
- **Sync & Conflict Modal**: Side-by-side conflict resolution (device, timestamp, slot info)
- **Version History**: Browse and restore previous save snapshots
- **Devices**: View connected devices and revoke access
- **Account & Billing**: Storage usage bar, plan management, and Polar.sh checkout/customer portal

## Backend

### Architecture
- **API Server**: Auth, sync metadata, quota enforcement, device management, Polar webhook handling
- **Database**: Users, sessions, devices, save metadata, version history, subscription entitlements
- **Object Storage**: Cloudflare R2 / S3-compatible storage using pre-signed upload/download URLs

### Routes

#### Auth & User
- `POST /api/v1/auth/signin`
- `POST /api/v1/auth/signout`
- `GET /api/v1/auth/callback`
- `GET /api/v1/user`
- `GET /api/v1/user/session`
- `GET /api/v1/user/usage` — storage used, device count, active plan & entitlements

#### Devices
- `GET /api/v1/devices` — list connected devices
- `DELETE /api/v1/devices/:deviceId` — revoke device

#### Sync & Versioning
- `GET /api/v1/sync/:id`
- `GET /api/v1/sync/:id/status`
- `GET /api/v1/sync/:id/download`
- `POST /api/v1/sync/:id/upload`
- `GET /api/v1/sync/:id/versions` — list historical snapshots
- `POST /api/v1/sync/:id/restore/:versionId` — rollback to a snapshot

#### Billing (Polar.sh)
- `GET /api/v1/billing/plans` — list plans and quotas
- `POST /api/v1/billing/checkout` — create Polar checkout / customer portal session
- `POST /api/v1/billing/webhook` — handle Polar subscription events and update entitlements

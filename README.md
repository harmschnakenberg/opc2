feat: initial OPC-UA logger, admin interface, SVG charts and live dashboards

- Connect to multiple OPC-UA servers (PLCs) with security policies, certificate management, and address space browsing
- Persist time-series measurements into daily SQLite databases (WAL mode) with configurable deadband filtering, `log_enabled` flag, and graceful shutdown checkpoints
- Provide HTTPS REST API and admin UI with Argon2 authentication, session management, PLC/tag configuration, and system notifications
- Add interactive multi-tag SVG history charts (`/chart/:id`) with time-range presets and dual-slider inspection
- Add configurable grid dashboards (`/dashboard/:id`) with gauges and lease-based on-demand OPC-UA subscriptions for non-logged tags
- Add configurable grid setpoint-pages with granular user-roles to set writeable values in plc

Initial admin account:

- On the first start with an empty `users` table, set `LOGGER_ADMIN_USER` and `LOGGER_ADMIN_PASS`.
- The password must be at least 8 bytes. The application does not create an account with default credentials.
- Existing installations that already have a user are not affected.

PowerShell:

```powershell
$env:LOGGER_ADMIN_USER = "admin"
$env:LOGGER_ADMIN_PASS = "<set-a-unique-password>"
```

POSIX shell:

```sh
export LOGGER_ADMIN_USER=admin
export LOGGER_ADMIN_PASS='<set-a-unique-password>'
```

notes:
- there is no opc.https:// in Siemens TIA-Portal, only opc.tcp://

todo:
- configure tag-model to show value changes in a list
- log value-changes to plc in database with initiator, old value and new value
- benchmarks-test for 1000+ measurement inserts
- implement reverse proxy for local deployment

wishful thinking:
- editable, P&ID based graphical representation (SVG) of a plant, with dynamic animations based on tag values. Zoom in, revealing value displays.

----

Browser/OS vertrauen lassen
Da selbstsignierte Zertifikate nicht in den öffentlichen Trust‑Listen liegen, müssen Sie sie lokal hinzufügen:

Windows: Certmgr.msc → „Vertrauensstellen“ → „Zertifizierungsstellen“ → „Vertrauenswürdige Root‑Verzeichnisse“ → Importieren.

macOS: „Zertifikatsverwaltung“ → „Vertrauen“ → „Zertifikatsquellen“ → „Zertifikat hinzufügen“.

Linux: certbot‑ oder OpenSSL‑Methoden, ggf. update-ca-certificates 

----

feat: initial OPC-UA logger, admin interface, SVG charts and live dashboards

- Connect to multiple OPC-UA servers (PLCs) with security policies, certificate management, and address space browsing
- Persist time-series measurements into daily SQLite databases (WAL mode) with configurable deadband filtering, `log_enabled` flag, and graceful shutdown checkpoints
- Provide HTTPS REST API and admin UI with Argon2 authentication, session management, PLC/tag configuration, and system notifications
- Add interactive multi-tag SVG history charts (`/chart/:id`) with time-range presets and dual-slider inspection
- Add configurable grid dashboards (`/dashboard/:id`) with gauges and lease-based on-demand OPC-UA subscriptions for non-logged tags

notes:
- there is no opc.https:// in Siemens TIA-Portal, only opc.tcp://
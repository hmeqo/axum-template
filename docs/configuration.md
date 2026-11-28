# Configuration and environment

Depth for `AGENTS.md` → *Runtime/Tooling Preferences*. Every key lives in `config/schema.rs`; layering
and validation live in `config/mod.rs`.

## Three mechanisms that must not be conflated

| Mechanism | Meaning |
|---|---|
| `AXT_ENV=<profile>` | profile selector: layers `<config-dir>/config.<profile>.toml` (a **required** file once named). Never branch on the profile at runtime — encode prod behavior as keys in `config.prod.toml` |
| `.env` (dotenvy) | fills *unset* process variables only, so real environment variables always win. Read from the config directory (never the CWD) unless `AXT_ENV_FILE` points elsewhere |
| `AXT__<SECTION>__<KEY>` | config layer 4 only: double underscore separates, keys are lower-cased and kebab-converted, so `AXT__STORAGE__MEDIA_URL_PREFIX` is `storage.media-url-prefix` |

Other environment variables: `AXT_CONFIG_FILE` (a single required config file, replacing sources 2–3),
`AXT_HOME` (the absolute config/data root; see below), `RUST_LOG` (overrides `log.level`; otherwise the
filter is `axt=<log.level>,tower_http=<log.level>`).

Precedence, later wins:

1. Built-in defaults (`ConfigData::default()`).
2. `<config-dir>/config.toml` — optional.
3. `<config-dir>/config.<AXT_ENV>.toml` — required when the profile is named.
4. `AXT__<SECTION>__<KEY>`.

The env-variable prefix is derived from the crate name (`config/meta.rs`): `AXT`. The config library's
environment source also matches single-underscore names, so only the double-underscore form sets config
keys — `AXT_ENV` is *not* a config key.

## Where files live

`config/paths.rs` resolves once into a `OnceLock`:

- `AXT_HOME` (absolute) → config dir = data dir = that directory.
- Otherwise config dir = data dir = `./.axt/` in the CWD. Both branches create the directory on demand.

There is no XDG fallback and no local-mode switch: a checkout is local by default, and a deployment
points `AXT_HOME` at its state directory. `AXT_HOME` is validated before any path is resolved; `~` is
expanded by the shell, not by the program.

Derived paths: `<config-dir>/config.toml`, `<config-dir>/config.<profile>.toml`, `<config-dir>/.env`,
`<data-dir>/logs/access.log` (daily rotation), `<data-dir>/<storage.media-dir>` (a relative media dir is
resolved against the data dir; an absolute one is used as-is), `<data-dir>/jwt-secret` (see below).

**Caveat an operator will hit**: the default `.env` location is decided by that resolution, and the
resolution is frozen the first time any path is queried — which happens *before* the default `.env` is
read. Consequently `AXT_HOME` written inside the default `.env` does not change the directory; set it in
the real environment (or point `AXT_ENV_FILE` at a file and set it there only if no path was resolved
yet). `paths::set_dirs` is a public override with no caller in the tree; it panics if called after a path
has been resolved.

## What `validate()` refuses

`AppConfig::load()` runs `validate()` (`config/mod.rs`) before anything is built, and a failure there
aborts startup; the rules and the message each one carries are declared in that single function, so read
it rather than a copy of it. What it does not own: `server.trusted-proxies` entries are parsed while
`AppConfig::new` builds the proxy table (`config/trusted_proxies.rs`), so a malformed entry fails there
rather than in `validate()`. An empty list means `X-Forwarded-For` is never trusted. The JWT signing key
is not a `validate()` rule — see below.

## Defaults

Not listed here on purpose: the defaults have exactly one declaration site, the `Default` impl of each
section in `config/schema.rs`, and `axt config` prints the values that won after layering. Facts that
are not keys at all live where they are consumed — a refresh token's 30-day life
(`RefreshToken::TTL_HOURS`), the request-body limit derived from `storage.max-file-size`.

## JWT signing secret

`auth.jwt.secret` signs access tokens and must be at least 32 bytes when set. An empty value is resolved
at startup (`AppContext::new`):

- Debug builds, or a local run without `AXT_HOME`, read `<data-dir>/jwt-secret`; a missing or empty file
  is generated (64 hex characters) and written `0600`. A symlink, a non-regular file, or a file readable
  by group/others is rejected.
- A release build with `AXT_HOME` requires an explicit value; the server refuses to start otherwise.

`axt generate-secret` prints a fresh value for `AXT__AUTH__JWT__SECRET`. `axt config` prints the secret and the
`database.url` password as redacted values.

## Operator gotchas

- `axt config` and `axt generate-secret` run before `boot()`: neither needs a database, and `config` does not
  create the secret file.
- With an empty CORS allowlist no credentials are sent; a non-empty one mirrors the request's methods
  and headers and sets `allow_credentials(true)` (a `*` origin cannot be combined with credentials), and
  the origins were already shape-validated at load time.
- Media dir and logs come from the same resolution as the config, so "where did the uploads go?" is
  answered by whether `AXT_HOME` is set (deployment) or the CWD `.axt/` is used (local).

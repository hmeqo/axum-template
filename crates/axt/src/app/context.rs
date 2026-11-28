use std::sync::Arc;

use derive_more::Deref;
use toasty::Db;
use tokio::sync::watch;

use crate::{
    api::socket::AppEvent,
    config::{AppConfig, AuthConfig, TrustedProxies, paths},
    domain::{
        auth::{AuthService, SessionService, TokenService},
        file::FileService,
        port::{BlobStore, SessionRevocations},
        rbac::RoleService,
        secret::Secret,
        user::UserService,
    },
    error::{AppError, Result},
    infra::{
        db::init_db,
        realtime::{Hub, Sockets},
        secret_file::SecretFile,
        storage::MediaStore,
    },
};

pub struct Services {
    pub user: UserService,
    pub role: RoleService,
    pub auth: AuthService,
    pub session: SessionService,
    pub token: TokenService,
    pub file: FileService,
}

impl Services {
    pub(crate) fn new(
        db: Db,
        auth: &AuthConfig,
        jwt_secret: Secret,
        blobs: Arc<dyn BlobStore>,
        revocations: Arc<dyn SessionRevocations>,
    ) -> Self {
        let user = UserService::new(db.clone());
        let role = RoleService::new(db.clone());
        let session = SessionService::new(db.clone(), auth.session.ttl_hours, revocations);
        let file = FileService::new(db.clone(), blobs);
        let token = TokenService::new(db, user.clone(), jwt_secret, auth.jwt.expires_in_seconds);
        let auth_service =
            AuthService::new(user.clone(), role.clone(), session.clone(), token.clone());

        Self {
            user,
            role,
            session,
            token,
            auth: auth_service,
            file,
        }
    }
}

impl std::fmt::Debug for Services {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Services").finish_non_exhaustive()
    }
}

pub struct AppContextInner {
    config: AppConfig,
    db: Db,
    services: Services,
    blobs: Arc<dyn BlobStore>,
    events: Arc<Hub<AppEvent>>,
    sockets: Arc<Sockets>,
    trusted_proxies: TrustedProxies,
    shutdown_tx: watch::Sender<bool>,
}

#[derive(Clone, Deref)]
pub struct AppContext {
    #[deref]
    inner: Arc<AppContextInner>,
}

impl AppContext {
    pub async fn new(config: AppConfig) -> Result<Self> {
        let jwt_secret = resolve_jwt_secret(&config)?;
        let db = init_db(&config.database.url).await?;
        let storage = MediaStore::new(&config.storage);
        storage.ensure_dir().await?;
        let blobs: Arc<dyn BlobStore> = Arc::new(storage);
        let sockets = Arc::new(Sockets::new());
        let services = Services::new(
            db.clone(),
            &config.auth,
            jwt_secret,
            blobs.clone(),
            sockets.clone(),
        );
        let trusted_proxies = config.trusted_proxies().clone();
        let (shutdown_tx, _) = watch::channel(false);
        let events = Arc::new(Hub::new(config.realtime.channel_capacity));

        Ok(Self {
            inner: Arc::new(AppContextInner {
                config,
                db,
                services,
                blobs,
                events,
                sockets,
                trusted_proxies,
                shutdown_tx,
            }),
        })
    }
}

fn resolve_jwt_secret(config: &AppConfig) -> Result<Secret> {
    if !config.auth.jwt.secret.is_empty() {
        return Secret::new(config.auth.jwt.secret.clone()).map_err(|_| {
            AppError::config(
                "auth.jwt.secret must be at least 32 bytes (generate one with `axt generate-secret`)",
            )
        });
    }

    if cfg!(debug_assertions) || paths::is_local() {
        return SecretFile::new(paths::jwt_secret_file()).load_or_create();
    }

    Err(AppError::config(
        "auth.jwt.secret must be set outside local development",
    ))
}

impl AppContextInner {
    pub fn cfg(&self) -> &AppConfig {
        &self.config
    }

    pub fn db(&self) -> &Db {
        &self.db
    }

    pub fn srv(&self) -> &Services {
        &self.services
    }

    pub fn blobs(&self) -> &dyn BlobStore {
        self.blobs.as_ref()
    }

    pub fn events(&self) -> &Hub<AppEvent> {
        &self.events
    }

    pub fn sockets(&self) -> &Sockets {
        &self.sockets
    }

    pub fn trusted_proxies(&self) -> &TrustedProxies {
        &self.trusted_proxies
    }

    pub fn shutdown(&self) -> watch::Receiver<bool> {
        self.shutdown_tx.subscribe()
    }

    pub fn trigger_shutdown(&self) {
        let _ = self.shutdown_tx.send(true);
    }
}

impl std::fmt::Debug for AppContextInner {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppContextInner").finish_non_exhaustive()
    }
}

impl std::fmt::Debug for AppContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppContext").finish_non_exhaustive()
    }
}

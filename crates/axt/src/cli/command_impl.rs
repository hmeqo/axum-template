use crate::{
    app::context::Services,
    bail,
    config::ConfigData,
    domain::{
        credential::{Password, Username},
        rbac::{Perm, bootstrap},
    },
    error::{AppError, Result},
};

pub async fn init_rbac(services: &Services) -> Result<()> {
    println!("Initializing roles...");

    let report = bootstrap::init_rbac(&services.role).await?;

    for role in &report.created {
        println!(
            "  Created role: {} with {} permission(s)",
            role.name, role.permissions
        );
    }
    for name in &report.skipped {
        println!("  Skipped {} (already exists)", name);
    }

    println!("\nRBAC initialization complete!");
    Ok(())
}

pub async fn create_superuser(
    services: &Services,
    username: Option<String>,
    password: Option<String>,
) -> Result<()> {
    let username = Username::new(match username {
        Some(u) => u,
        None => inquire::Text::new("Username:").prompt()?,
    })?;
    let password = Password::new(match password {
        Some(p) => p,
        None => inquire::Password::new("Enter password:").prompt()?,
    })?;

    println!("Creating superuser: {}", username.as_str());
    let user =
        bootstrap::create_superuser(&services.user, &services.role, username, password).await?;
    println!("  User created with ID: {}", user.id);
    println!("  Assigned superuser role to user");

    println!("\nSuperuser '{}' created successfully!", user.username);
    Ok(())
}

pub async fn list_roles(services: &Services) -> Result<()> {
    let roles = services.role.list_all().await?;

    println!("Roles:");
    println!("{:-<80}", "");
    for role in roles {
        let perms = role.perm_codes().join(", ");
        println!(
            "  {} - {} [{}]",
            role.name,
            role.description.unwrap_or_default(),
            perms
        );
    }
    Ok(())
}

pub async fn create_role(
    services: &Services,
    name: String,
    description: Option<String>,
    perm_codes: Option<String>,
) -> Result<()> {
    let perms: Vec<Perm> = perm_codes
        .unwrap_or_default()
        .split(',')
        .map(str::trim)
        .filter(|code| !code.is_empty())
        .map(|code| {
            Perm::from_code(code)
                .ok_or_else(|| AppError::malformed_request(format!("unknown permission: {code}")))
        })
        .collect::<Result<Vec<_>>>()?;
    let role = services.role.create(name, description, &perms).await?;
    println!(
        "Created role: {} (ID: {}) with {} permission(s)",
        role.name,
        role.id,
        perms.len()
    );
    Ok(())
}

pub async fn delete_role(services: &Services, name: String) -> Result<()> {
    let Some(role) = services.role.find_by_name(&name).await? else {
        bail!(AppError::not_found("Role not found"));
    };

    services.role.delete(role.id).await?;
    println!("Deleted role: {}", name);
    Ok(())
}

pub fn list_permissions() -> Result<()> {
    println!("Available permissions:");
    println!("{:-<40}", "");
    for perm in Perm::all() {
        println!("  {} - {}", perm.code(), perm.description());
    }
    Ok(())
}

pub fn print_secret() -> Result<()> {
    println!("{}", crate::domain::secret::Secret::generate().expose());
    Ok(())
}

pub fn print_config(config: &ConfigData) -> Result<()> {
    println!("{}", redacted_json(config)?);
    Ok(())
}

fn redacted_json(config: &ConfigData) -> Result<String> {
    let mut redacted = config.clone();
    redacted.auth.jwt.secret = "<redacted>".to_owned();
    redacted.database.url = crate::config::schema::redact_database_url(&redacted.database.url);
    Ok(serde_json::to_string_pretty(&redacted)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_output_redacts_the_secret_and_database_password() {
        let mut config = ConfigData::default();
        config.auth.jwt.secret = "super-secret-value".to_owned();
        config.database.url = "postgres://user:db-password@host/db".to_owned();

        let json = redacted_json(&config).unwrap();

        assert!(!json.contains("super-secret-value"));
        assert!(!json.contains("db-password"));
        assert!(json.contains("<redacted>"));
        assert!(json.contains("user:***@host"));
    }
}

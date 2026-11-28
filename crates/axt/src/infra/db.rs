use toasty::Db;

use crate::error::Result;

pub async fn init_db(url: &str) -> Result<Db> {
    let db = Db::builder()
        .models(crate::app_models!())
        .connect(url)
        .await?;
    Ok(db)
}

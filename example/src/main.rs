//! Runnable example: environment configuration, tracing, and MySQL access.
//!
//! `quick_base_env::init()` installs the process-wide configuration,
//! `quick_base_tracing::init()` installs the global subscriber from the optional
//! `[tracing]` section (every field has a default, so the section may be
//! omitted), and `quick_db_mysql::init()` validates `[mysql]` and registers the
//! `"mysql"` driver with `quick-db-api`. Application code only talks to the
//! `quick_db_api` facade (`Pool`, `Fragment`, `params!`, `Executor`, `Row`);
//! `sqlx` stays inside the driver.
//!
//! The database part shows a paginated `t_user` query: one shared `Fragment`
//! holds the `where` clause and its named parameters, and both the `count(*)`
//! query and the page query reuse it before adding `limit` / `offset`.
//!
//! Run from the repository root:
//!
//! ```text
//! cargo run -p example -- --env:path=example
//! cargo run -p example -- --env:path=example --env:name=prod --env:host=10.0.0.5
//! cargo run -p example -- --env:path=example --env:mysql.host=10.0.0.9 --env:mysql.password=secret
//! ```
//!
//! When no MySQL server is reachable (or `t_user` is missing) the database part
//! reports the error and the example still exits successfully.

use quick_base_env::{EnvError, Environment};
use quick_db_api::{Error as DatabaseError, Executor, Fragment, Pool, Row, params};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    quick_base_env::init()?;
    quick_base_tracing::init()?;

    quick_db_mysql::init()?;

    print_mysql_settings(quick_base_env::global())?;

    if let Err(error) = query_user_page(1, 10).await {
        tracing::warn!(target: "example", "mysql demo skipped: {error}");
        println!(
            "start a MySQL server with the `t_user` table, or point at one with --env:mysql.host=<host> --env:mysql.user=<user> --env:mysql.password=<password>"
        );
    }

    Ok(())
}

fn print_mysql_settings(env: &Environment) -> Result<(), EnvError> {
    println!("mysql.host    = {}", env.get_string("mysql.host")?);
    println!("mysql.port    = {}", env.get_i64("mysql.port")?);
    println!("mysql.user    = {}", env.get_string("mysql.user")?);
    println!("mysql.db      = {}", env.get_string("mysql.database")?);
    Ok(())
}

async fn query_user_page(page: i64, page_size: i64) -> Result<(), DatabaseError> {
    // `"mysql"` is the driver registered by `quick_db_mysql::init()`;
    // `"main"` selects the `[mysql]` data source.
    let mut pool = Pool::connect("mysql", "main").await?;

    let mut f = Fragment::new("from t_user where 1 = 1");
    f.push(
        " and role_washer = :role_washer",
        params! { role_washer: 1 },
    );

    let mut c = Fragment::new("select count(*) as total");
    c.append(&f);
    let total: i64 = pool.fetch_one(&c).await?.get("total")?;

    let mut q = Fragment::new("select * ");
    q.append(&f);
    q.push(
        " order by id desc limit :limit offset :offset",
        params! {
            limit: page_size,
            offset: (page - 1) * page_size
        },
    );

    let rows = pool.fetch_all(&q).await?;
    let pages = if total == 0 {
        0
    } else {
        (total + page_size - 1) / page_size
    };
    tracing::info!(target: "example", page, pages, total, "t_user page loaded");
    println!("t_user page {page}/{pages} (total {total}, page_size {page_size})");

    for row in rows {
        let id: i64 = row.get("id")?;
        let nickname: Option<String> = row.get_optional("nickname")?;
        let phone: String = row.get("phone")?;
        let default_role: i64 = row.get("default_role")?;
        let create_time: i64 = row.get("create_time")?;
        println!(
            "  id={id} phone={phone} nickname={} default_role={default_role} create_time={create_time}",
            nickname.as_deref().unwrap_or("-")
        );
    }

    Ok(())
}

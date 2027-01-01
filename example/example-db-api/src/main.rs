//! Runnable example: environment configuration, tracing, and MySQL access.
//!
//! `quick_base_env::init(None)` installs the process-wide configuration,
//! `quick_base_tracing::init()` installs the global subscriber from the optional
//! `[tracing]` section (every field has a default, so the section may be
//! omitted), and `quick_db_mysql::init()` validates `[mysql]` and registers the
//! `"mysql"` driver with `quick-db-api`. Application code only talks to the
//! `quick_db_api` facade (`Pool`, `Fragment`, `args!`, `fields!`, `Executor`,
//! `Row`); `sqlx` stays inside the driver.
//!
//! The database part shows a paginated `t_user` query: one shared `Fragment`
//! holds the `where` clause. Its named placeholder `{role_washer}` is bound
//! through `fields!`, which serializes the `UserFilter` struct into named
//! parameters; both the `count(*)` query and the page query reuse the fragment
//! before adding `limit {} offset {}` with positional arguments from `args!`.
//! The count is read from a raw row (`query_one_raw` + `Row::get`), while the
//! page rows are mapped into the `serde::Deserialize` struct `UserRow` through
//! `query`.
//!
//! It then runs two transaction demos through `Pool::begin_transaction()`:
//! `create_user_transaction` inserts a user, reads the uncommitted row back
//! through the same transaction and commits it; `rollback_user_transaction`
//! discards its insert with `Transaction::rollback()` and checks with a fresh
//! query that the row never became visible. A transaction dropped without
//! `commit()` or `rollback()` is rolled back by the driver.
//!
//! Run from the repository root:
//!
//! ```text
//! cargo run -p example-db-api -- --env:path=example/example-db-api
//! cargo run -p example-db-api -- --env:path=example/example-db-api --env:name=prod --env:host=10.0.0.5
//! cargo run -p example-db-api -- --env:path=example/example-db-api --env:mysql.host=10.0.0.9 --env:mysql.password=secret
//! ```
//!
//! When no MySQL server is reachable (or `t_user` is missing) the database part
//! reports the error and the example still exits successfully.

use quick_base_env::{EnvError, Environment};
use quick_db_api::{Error, Executor, Fragment, Pool, Row, args, fields};
use serde::{Deserialize, Serialize};

/// One `t_user` row mapped from a page query result by column name.
#[derive(Deserialize)]
struct UserRow {
    id: i64,
    phone: String,
    nickname: Option<String>,
    default_role: i64,
    create_time: i64,
}

/// Named filter parameters expanded into `{role_washer}` by `fields!`.
#[derive(Serialize)]
struct UserFilter {
    role_washer: i64,
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // `None` passes no fallback key: `[env].key`/`[env].keyFile` (or the
    // built-in default key) decrypt `@enc(...)` values. Pass `Some("key")`
    // instead to supply a fallback key; configuration keys take priority.
    quick_base_env::init(None)?;
    quick_base_tracing::init()?;

    quick_db_mysql::init()?;

    print_mysql_settings(quick_base_env::global())?;

    if let Err(error) = run_database_part().await {
        tracing::warn!(target: "example-db-api", error = %error, "database part skipped");
        println!("database part skipped: {error}");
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

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs() as i64)
        .unwrap_or_default()
}

async fn run_database_part() -> Result<(), Error> {
    // `quick_db_mysql::init()` registers the `"mysql"` driver, making it the
    // default driver: `Pool::connect` connects through it with the default
    // scope (`scope = None`), i.e. `[mysql]`. `Pool::connect_driver("mysql")`
    // picks the driver explicitly, and `Pool::connect_with_scope(Some("report"))`
    // or `Pool::connect_driver_with_scope("mysql", Some("report"))` selects a
    // named scope.
    // Clones are cheap and share the same pool, so every demo gets its own handle.
    let pool = Pool::connect().await?;

    // `phone` is unique; derive demo phones from the clock so reruns stay clean.
    let nonce = unix_now() % 100_000_000;
    let committed_phone = format!("138{nonce:08}");
    let rolled_back_phone = format!("139{nonce:08}");

    query_user_page(pool.clone(), 1, 10).await?;
    create_user_transaction(pool.clone(), &committed_phone, "tx-committed").await?;
    rollback_user_transaction(pool.clone(), &rolled_back_phone, "tx-rolled-back").await?;

    Ok(())
}

async fn query_user_page(mut pool: Pool, page: i64, page_size: i64) -> Result<(), Error> {
    let filter = UserFilter { role_washer: 1 };
    let mut f = Fragment::new("from t_user where 1 = 1");
    f.push(" and role_washer = {role_washer}", fields!(filter)?);

    let mut c = Fragment::new("select count(*) as total");
    c.append(&f);
    let total: i64 = pool
        .query_one_raw(&c)
        .await?
        .map(|row| row.get::<i64>("total"))
        .transpose()?
        .unwrap_or(0);

    let mut q = Fragment::new("select * ");
    q.append(&f);
    q.push(
        " order by id desc limit {} offset {}",
        args![page_size, (page - 1) * page_size],
    );

    let rows: Vec<UserRow> = pool.query(&q).await?;
    let pages = if total == 0 {
        0
    } else {
        (total + page_size - 1) / page_size
    };
    tracing::info!(target: "example-db-api", page, pages, total, "t_user page loaded");
    println!("t_user page {page}/{pages} (total {total}, page_size {page_size})");

    for row in rows {
        println!(
            "  id={} phone={} nickname={} default_role={} create_time={}",
            row.id,
            row.phone,
            row.nickname.as_deref().unwrap_or("-"),
            row.default_role,
            row.create_time
        );
    }

    Ok(())
}

/// Builds the `insert into t_user` fragment shared by both transaction demos.
fn insert_user_fragment(phone: &str, nickname: &str, create_time: i64) -> Fragment {
    let mut insert = Fragment::new(
        "insert into t_user (phone, nickname, role_washer, default_role, create_time) \
         values ({phone}, {nickname}, {role_washer}, {default_role}, {create_time})",
    );
    insert.bind(args![
        phone = phone,
        nickname = nickname,
        role_washer = 1,
        default_role = 1,
        create_time = create_time,
    ]);
    insert
}

/// Committed transaction: insert a user, read the uncommitted row back through
/// the same transaction, then commit.
async fn create_user_transaction(pool: Pool, phone: &str, nickname: &str) -> Result<(), Error> {
    let mut tx = pool.begin_transaction().await?;

    let insert = insert_user_fragment(phone, nickname, unix_now());
    let result = tx.execute(&insert).await?;
    println!(
        "tx insert: affected_rows={} last_insert_id={:?}",
        result.affected_rows, result.last_insert_id
    );
    if result.affected_rows == 0 {
        tx.rollback().await?;
        println!("tx rolled back: insert affected no rows");
        return Ok(());
    }

    // The uncommitted row is visible inside the transaction that created it.
    let mut lookup = Fragment::new("select * from t_user where phone = {phone}");
    lookup.bind(args![phone = phone]);
    let created: Option<UserRow> = tx.query_one(&lookup).await?;
    match created {
        Some(row) => println!(
            "tx sees uncommitted row: id={} phone={} nickname={}",
            row.id,
            row.phone,
            row.nickname.as_deref().unwrap_or("-")
        ),
        None => println!("tx does not see the inserted row"),
    }

    tx.commit().await?;
    println!("tx committed: phone={phone}");
    Ok(())
}

/// Rolled-back transaction: the insert is discarded, and a query outside the
/// transaction confirms the row never became visible.
async fn rollback_user_transaction(
    mut pool: Pool,
    phone: &str,
    nickname: &str,
) -> Result<(), Error> {
    let mut tx = pool.begin_transaction().await?;

    let insert = insert_user_fragment(phone, nickname, unix_now());
    let result = tx.execute(&insert).await?;
    println!(
        "tx insert (will be rolled back): affected_rows={} last_insert_id={:?}",
        result.affected_rows, result.last_insert_id
    );

    tx.rollback().await?;
    println!("tx rolled back: phone={phone}");

    let mut count = Fragment::new("select count(*) as total from t_user where phone = {phone}");
    count.bind(args![phone = phone]);
    let total: i64 = pool
        .query_one_raw(&count)
        .await?
        .map(|row| row.get::<i64>("total"))
        .transpose()?
        .unwrap_or(0);
    println!("rows with phone {phone} after rollback: {total}");
    Ok(())
}

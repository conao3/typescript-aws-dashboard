use actix_cors::Cors;
use actix_web::{App, HttpResponse, HttpServer, guard, web};
use async_graphql::{Context, EmptySubscription, Object, Schema, http::GraphiQLSource};
use async_graphql_actix_web::{GraphQLRequest, GraphQLResponse};

mod auth;
mod aws;
mod crypto;
mod db;
#[cfg(test)]
mod db_tests;
mod errors;
mod middleware;
mod models;
mod validation;

use errors::{
    BAD_USER_INPUT, NOT_FOUND, UNAUTHENTICATED, UPSTREAM_ERROR, coded, conflict_or_internal,
    internal, require_tenant,
};

struct QueryRoot;

#[Object]
impl QueryRoot {
    async fn hello(&self) -> &str {
        "Hello, GraphQL!"
    }

    async fn version(&self) -> &str {
        "1.0.0"
    }

    async fn current_user(&self, ctx: &Context<'_>) -> async_graphql::Result<models::User> {
        let tenant_ctx = require_tenant(ctx)?;
        let pool = ctx.data::<sqlx::PgPool>()?;

        let user = sqlx::query_as::<_, models::User>(
            "SELECT * FROM dashboard.users WHERE id = $1 AND tenant_id = $2",
        )
        .bind(tenant_ctx.user_id)
        .bind(tenant_ctx.tenant_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| internal("unable to access storage")(&error))?
        .ok_or_else(|| coded("user not found", NOT_FOUND))?;

        Ok(user)
    }

    async fn aws_credentials(
        &self,
        ctx: &Context<'_>,
    ) -> async_graphql::Result<Vec<models::AwsCredential>> {
        let tenant_ctx = require_tenant(ctx)?;
        let pool = ctx.data::<sqlx::PgPool>()?;

        let rows = sqlx::query_as::<_, models::AwsCredentialRow>(
            "SELECT * FROM dashboard.aws_credentials WHERE tenant_id = $1 ORDER BY created_at DESC",
        )
        .bind(tenant_ctx.tenant_id)
        .fetch_all(pool)
        .await
        .map_err(|error| internal("unable to access storage")(&error))?;

        Ok(rows.into_iter().map(Into::into).collect())
    }

    async fn aws_credential(
        &self,
        ctx: &Context<'_>,
        id: uuid::Uuid,
    ) -> async_graphql::Result<models::AwsCredential> {
        let tenant_ctx = require_tenant(ctx)?;
        let pool = ctx.data::<sqlx::PgPool>()?;

        let row = sqlx::query_as::<_, models::AwsCredentialRow>(
            "SELECT * FROM dashboard.aws_credentials WHERE id = $1 AND tenant_id = $2",
        )
        .bind(id)
        .bind(tenant_ctx.tenant_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| internal("unable to access storage")(&error))?
        .ok_or_else(|| coded("credential not found", NOT_FOUND))?;

        Ok(row.into())
    }

    async fn ec2_ami_import_tasks(
        &self,
        ctx: &Context<'_>,
        filter: Option<models::Ec2AmiImportTaskFilter>,
    ) -> async_graphql::Result<Vec<models::Ec2AmiImportTask>> {
        let tenant_ctx = require_tenant(ctx)?;
        let filter = filter.unwrap_or_default();
        let mut query = import_task_list_query(tenant_ctx.tenant_id, filter)?;
        let pool = ctx.data::<sqlx::PgPool>()?;
        query
            .build_query_as::<models::Ec2AmiImportTask>()
            .fetch_all(pool)
            .await
            .map_err(|error| internal("unable to list import tasks")(&error))
    }

    async fn ec2_ami_import_task(
        &self,
        ctx: &Context<'_>,
        id: uuid::Uuid,
    ) -> async_graphql::Result<models::Ec2AmiImportTask> {
        let tenant_ctx = require_tenant(ctx)?;
        let pool = ctx.data::<sqlx::PgPool>()?;

        let task = sqlx::query_as::<_, models::Ec2AmiImportTask>(
            "SELECT * FROM dashboard.ec2_ami_import_tasks WHERE id = $1 AND tenant_id = $2",
        )
        .bind(id)
        .bind(tenant_ctx.tenant_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| internal("unable to access storage")(&error))?
        .ok_or_else(|| coded("task not found", NOT_FOUND))?;

        Ok(task)
    }
}

fn import_task_list_query(
    tenant_id: uuid::Uuid,
    filter: models::Ec2AmiImportTaskFilter,
) -> async_graphql::Result<sqlx::QueryBuilder<sqlx::Postgres>> {
    let limit = filter.limit.unwrap_or(100).min(1000);
    let offset = filter.offset.unwrap_or(0);
    if limit < 0 || offset < 0 {
        return Err(coded(
            "limit and offset must be non-negative",
            BAD_USER_INPUT,
        ));
    }

    if let Some(status) = &filter.status {
        validation::no_null("status", status)?;
    }
    if let Some(task_id) = &filter.import_task_id {
        validation::no_null("importTaskId", task_id)?;
    }

    let mut query =
        sqlx::QueryBuilder::new("SELECT * FROM dashboard.ec2_ami_import_tasks WHERE tenant_id = ");
    query.push_bind(tenant_id);
    if let Some(credential_id) = filter.aws_credential_id {
        query
            .push(" AND aws_credential_id = ")
            .push_bind(credential_id);
    }
    if let Some(status) = filter.status {
        query.push(" AND status = ").push_bind(status);
    }
    if let Some(task_id) = filter.import_task_id {
        query.push(" AND import_task_id = ").push_bind(task_id);
    }
    query
        .push(" ORDER BY created_at DESC, id DESC LIMIT ")
        .push_bind(i64::from(limit))
        .push(" OFFSET ")
        .push_bind(i64::from(offset));
    Ok(query)
}

struct MutationRoot;

#[Object]
impl MutationRoot {
    #[graphql(complexity = 100)]
    async fn login(
        &self,
        ctx: &Context<'_>,
        email: String,
        password: String,
    ) -> async_graphql::Result<String> {
        if email.contains('\0') {
            return Err(coded("invalid credentials", UNAUTHENTICATED));
        }
        let pool = ctx.data::<sqlx::PgPool>()?;
        let jwt_config = ctx.data::<auth::JwtConfig>()?;

        let accounts = sqlx::query_as::<_, auth::LoginAccount>(
            r#"
            SELECT u.id, u.tenant_id, u.email, u.password_hash, t.is_active
            FROM dashboard.users u
            JOIN dashboard.tenants t ON t.id = u.tenant_id
            WHERE u.email = $1
            ORDER BY t.is_active DESC, u.created_at, u.id
            LIMIT 10
            "#,
        )
        .bind(&email)
        .fetch_all(pool)
        .await
        .map_err(|error| internal("unable to sign in")(&error))?;

        let account = auth::find_login_account(password, accounts)
            .await
            .map_err(|error| internal("unable to sign in")(&error))?
            .ok_or_else(|| coded("invalid credentials", UNAUTHENTICATED))?;
        if !account.is_active {
            return Err(coded("tenant not active", UNAUTHENTICATED));
        }

        jwt_config
            .generate_token(account.id, account.tenant_id, account.email)
            .map_err(|error| internal("unable to sign in")(&error))
    }

    async fn logout(&self) -> bool {
        true
    }

    #[graphql(complexity = "100 + child_complexity")]
    async fn register_tenant(
        &self,
        ctx: &Context<'_>,
        input: models::RegisterTenantInput,
    ) -> async_graphql::Result<models::Tenant> {
        validation::text("name", &input.name)?;
        validation::token("slug", &input.slug)?;
        validation::email("adminEmail", &input.admin_email)?;
        validation::text("adminName", &input.admin_name)?;
        validation::password("adminPassword", &input.admin_password)?;
        let pool = ctx.data::<sqlx::PgPool>()?;

        let failed = "unable to register tenant";
        let password_hash = auth::hash_password(input.admin_password)
            .await
            .map_err(|error| internal(failed)(&error))?;
        let mut tx = pool
            .begin()
            .await
            .map_err(|error| internal(failed)(&error))?;

        let tenant = sqlx::query_as::<_, models::Tenant>(
            "INSERT INTO dashboard.tenants (name, slug) VALUES ($1, $2) RETURNING *",
        )
        .bind(&input.name)
        .bind(&input.slug)
        .fetch_one(&mut *tx)
        .await
        .map_err(|error| conflict_or_internal(error, "slug already exists", failed))?;

        sqlx::query(
            "INSERT INTO dashboard.users (tenant_id, email, name, password_hash) VALUES ($1, $2, $3, $4)",
        )
        .bind(tenant.id)
        .bind(&input.admin_email)
        .bind(&input.admin_name)
        .bind(&password_hash)
        .execute(&mut *tx)
        .await
        .map_err(|error| internal(failed)(&error))?;

        tx.commit()
            .await
            .map_err(|error| internal(failed)(&error))?;

        Ok(tenant)
    }

    #[graphql(complexity = "100 + child_complexity")]
    async fn create_user(
        &self,
        ctx: &Context<'_>,
        input: models::CreateUserInput,
    ) -> async_graphql::Result<models::User> {
        let tenant_ctx = require_tenant(ctx)?;
        validation::email("email", &input.email)?;
        validation::text("name", &input.name)?;
        validation::password("password", &input.password)?;
        let pool = ctx.data::<sqlx::PgPool>()?;

        let failed = "unable to create user";
        let password_hash = auth::hash_password(input.password)
            .await
            .map_err(|error| internal(failed)(&error))?;

        sqlx::query_as::<_, models::User>(
            "INSERT INTO dashboard.users (tenant_id, email, name, password_hash) VALUES ($1, $2, $3, $4) RETURNING *",
        )
        .bind(tenant_ctx.tenant_id)
        .bind(&input.email)
        .bind(&input.name)
        .bind(&password_hash)
        .fetch_one(pool)
        .await
        .map_err(|error| conflict_or_internal(error, "email already exists", failed))
    }

    async fn create_aws_credential(
        &self,
        ctx: &Context<'_>,
        input: models::CreateAwsCredentialInput,
    ) -> async_graphql::Result<models::AwsCredential> {
        let tenant_ctx = require_tenant(ctx)?;
        validation::text("name", &input.name)?;
        validation::token("accessKeyId", &input.access_key_id)?;
        validation::token("secretAccessKey", &input.secret_access_key)?;
        validation::region(&input.region)?;
        let pool = ctx.data::<sqlx::PgPool>()?;
        let crypto_config = ctx.data::<crypto::CryptoConfig>()?;

        let access_key_encrypted = crypto_config
            .encrypt(&input.access_key_id)
            .map_err(|error| internal("unable to encrypt credential")(&error))?;

        let secret_key_encrypted = crypto_config
            .encrypt(&input.secret_access_key)
            .map_err(|error| internal("unable to encrypt credential")(&error))?;

        let row = sqlx::query_as::<_, models::AwsCredentialRow>(
            "INSERT INTO dashboard.aws_credentials (tenant_id, name, access_key_id_encrypted, secret_access_key_encrypted, region) VALUES ($1, $2, $3, $4, $5) RETURNING *",
        )
        .bind(tenant_ctx.tenant_id)
        .bind(&input.name)
        .bind(&access_key_encrypted)
        .bind(&secret_key_encrypted)
        .bind(&input.region)
        .fetch_one(pool)
        .await
        .map_err(|error| internal("unable to access storage")(&error))?;

        Ok(row.into())
    }

    async fn update_aws_credential(
        &self,
        ctx: &Context<'_>,
        id: uuid::Uuid,
        input: models::UpdateAwsCredentialInput,
    ) -> async_graphql::Result<models::AwsCredential> {
        let tenant_ctx = require_tenant(ctx)?;
        if let Some(name) = &input.name {
            validation::text("name", name)?;
        }
        if let Some(region) = &input.region {
            validation::region(region)?;
        }
        let pool = ctx.data::<sqlx::PgPool>()?;

        let row = sqlx::query_as::<_, models::AwsCredentialRow>(
            "UPDATE dashboard.aws_credentials SET name = COALESCE($1, name), region = COALESCE($2, region), updated_at = now() WHERE id = $3 AND tenant_id = $4 RETURNING *",
        )
        .bind(&input.name)
        .bind(&input.region)
        .bind(id)
        .bind(tenant_ctx.tenant_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| internal("unable to access storage")(&error))?
        .ok_or_else(|| coded("credential not found", NOT_FOUND))?;

        Ok(row.into())
    }

    async fn delete_aws_credential(
        &self,
        ctx: &Context<'_>,
        id: uuid::Uuid,
    ) -> async_graphql::Result<bool> {
        let tenant_ctx = require_tenant(ctx)?;
        let pool = ctx.data::<sqlx::PgPool>()?;

        let result =
            sqlx::query("DELETE FROM dashboard.aws_credentials WHERE id = $1 AND tenant_id = $2")
                .bind(id)
                .bind(tenant_ctx.tenant_id)
                .execute(pool)
                .await
                .map_err(|error| internal("unable to access storage")(&error))?;

        Ok(result.rows_affected() > 0)
    }

    async fn sync_import_image_tasks(
        &self,
        ctx: &Context<'_>,
        aws_credential_id: uuid::Uuid,
    ) -> async_graphql::Result<Vec<models::Ec2AmiImportTask>> {
        let tenant_ctx = require_tenant(ctx)?;
        let pool = ctx.data::<sqlx::PgPool>()?;
        let aws_client_factory = ctx.data::<aws::AwsClientFactory>()?;

        let credential = sqlx::query_as::<_, models::AwsCredentialRow>(
            "SELECT * FROM dashboard.aws_credentials WHERE id = $1 AND tenant_id = $2",
        )
        .bind(aws_credential_id)
        .bind(tenant_ctx.tenant_id)
        .fetch_optional(pool)
        .await
        .map_err(|error| internal("unable to access storage")(&error))?
        .ok_or_else(|| coded("credential not found", NOT_FOUND))?;

        let import_tasks = aws_client_factory
            .fetch_import_image_tasks(
                &credential.access_key_id_encrypted,
                &credential.secret_access_key_encrypted,
                &credential.region,
            )
            .await
            .map_err(|error| match error {
                aws::FetchError::Decrypt(error) => internal("unable to decrypt credential")(&error),
                aws::FetchError::Upstream(error) => {
                    coded(format!("AWS API error: {error}"), UPSTREAM_ERROR)
                }
            })?;

        let failed = "unable to save import tasks";
        let mut tx = pool
            .begin()
            .await
            .map_err(|error| internal(failed)(&error))?;
        let mut saved_tasks = Vec::new();
        for task in &import_tasks {
            let Some(import_task_id) = task.import_task_id() else {
                log::warn!("skipping an import task without an ID");
                continue;
            };
            saved_tasks.push(
                save_import_task(
                    &mut tx,
                    tenant_ctx.tenant_id,
                    aws_credential_id,
                    import_task_id,
                    task,
                )
                .await
                .map_err(|error| internal(failed)(&error))?,
            );
        }
        tx.commit()
            .await
            .map_err(|error| internal(failed)(&error))?;

        Ok(saved_tasks)
    }
}

async fn save_import_task(
    connection: &mut sqlx::PgConnection,
    tenant_id: uuid::Uuid,
    aws_credential_id: uuid::Uuid,
    import_task_id: &str,
    task: &aws_sdk_ec2::types::ImportImageTask,
) -> Result<models::Ec2AmiImportTask, sqlx::Error> {
    let status = task.status().unwrap_or("");
    let status_message = task.status_message().map(|s| s.to_string());
    let image_id = task.image_id().map(|s| s.to_string());
    let architecture = task.architecture().map(|s| s.to_string());
    let description = task.description().map(|s| s.to_string());
    let hypervisor = task.hypervisor().map(|s| s.to_string());
    let license_type = task.license_type().map(|s| s.to_string());
    let platform = task.platform().map(|s| s.to_string());
    let progress = task.progress().map(|s| s.to_string());

    let snapshot_details = if !task.snapshot_details().is_empty() {
        let details: Vec<serde_json::Value> = task
            .snapshot_details()
            .iter()
            .map(|detail| {
                serde_json::json!({
                    "description": detail.description(),
                    "device_name": detail.device_name(),
                    "disk_image_size": detail.disk_image_size(),
                    "format": detail.format(),
                    "progress": detail.progress(),
                    "snapshot_id": detail.snapshot_id(),
                    "status": detail.status(),
                    "status_message": detail.status_message(),
                    "url": detail.url(),
                    "user_bucket": detail.user_bucket().map(|b| {
                        serde_json::json!({
                            "s3_bucket": b.s3_bucket(),
                            "s3_key": b.s3_key(),
                        })
                    }),
                })
            })
            .collect();
        Some(serde_json::Value::Array(details))
    } else {
        None
    };

    let tags = if !task.tags().is_empty() {
        let tag_list: Vec<serde_json::Value> = task
            .tags()
            .iter()
            .map(|tag| {
                serde_json::json!({
                    "key": tag.key(),
                    "value": tag.value(),
                })
            })
            .collect();
        Some(serde_json::Value::Array(tag_list))
    } else {
        None
    };

    sqlx::query_as::<_, models::Ec2AmiImportTask>(
        r#"
        INSERT INTO dashboard.ec2_ami_import_tasks
        (tenant_id, aws_credential_id, import_task_id, status, status_message,
         image_id, architecture, description, hypervisor, license_type,
         platform, progress, snapshot_details, tags)
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
        ON CONFLICT (tenant_id, import_task_id)
        DO UPDATE SET
            aws_credential_id = EXCLUDED.aws_credential_id,
            status = EXCLUDED.status,
            status_message = EXCLUDED.status_message,
            image_id = EXCLUDED.image_id,
            architecture = EXCLUDED.architecture,
            description = EXCLUDED.description,
            hypervisor = EXCLUDED.hypervisor,
            license_type = EXCLUDED.license_type,
            platform = EXCLUDED.platform,
            progress = EXCLUDED.progress,
            snapshot_details = EXCLUDED.snapshot_details,
            tags = EXCLUDED.tags,
            updated_at = now()
        RETURNING *
        "#,
    )
    .bind(tenant_id)
    .bind(aws_credential_id)
    .bind(import_task_id)
    .bind(status)
    .bind(status_message)
    .bind(image_id)
    .bind(architecture)
    .bind(description)
    .bind(hypervisor)
    .bind(license_type)
    .bind(platform)
    .bind(progress)
    .bind(snapshot_details)
    .bind(tags)
    .fetch_one(connection)
    .await
}

type AppSchema = Schema<QueryRoot, MutationRoot, EmptySubscription>;

fn schema_builder() -> async_graphql::SchemaBuilder<QueryRoot, MutationRoot, EmptySubscription> {
    Schema::build(QueryRoot, MutationRoot, EmptySubscription)
        .limit_depth(20)
        .limit_complexity(500)
}

async fn graphql(
    schema: web::Data<AppSchema>,
    http_req: actix_web::HttpRequest,
    req: GraphQLRequest,
) -> GraphQLResponse {
    let jwt_config = schema.data::<auth::JwtConfig>().unwrap();
    let mut request = req.into_inner();

    if let Some(tenant_ctx) = middleware::extract_tenant_context(&http_req, jwt_config) {
        request = request.data(tenant_ctx);
    }

    schema.execute(request).await.into()
}

async fn graphiql() -> actix_web::Result<HttpResponse> {
    Ok(HttpResponse::Ok()
        .content_type("text/html; charset=utf-8")
        .body(GraphiQLSource::build().endpoint("/graphql").finish()))
}

async fn health(pool: web::Data<sqlx::PgPool>) -> actix_web::Result<HttpResponse> {
    match sqlx::query("SELECT 1").fetch_one(pool.get_ref()).await {
        Ok(_) => Ok(HttpResponse::Ok().json(serde_json::json!({
            "status": "ok",
            "database": "connected"
        }))),
        Err(e) => {
            log::error!("database health check failed: {}", e);
            Ok(HttpResponse::ServiceUnavailable().json(serde_json::json!({
                "status": "error",
                "database": "disconnected"
            })))
        }
    }
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    env_logger::init_from_env(env_logger::Env::new().default_filter_or("info"));

    let pool = db::create_pool().await.map_err(std::io::Error::other)?;
    log::info!("database connection pool created");

    let jwt_config = auth::JwtConfig::from_env().map_err(std::io::Error::other)?;
    let crypto_config = crypto::CryptoConfig::from_env().map_err(std::io::Error::other)?;
    let aws_client_factory = aws::AwsClientFactory::new(crypto_config.clone());

    let schema = schema_builder()
        .data(pool.clone())
        .data(jwt_config)
        .data(crypto_config)
        .data(aws_client_factory)
        .finish();

    let bind_address = std::env::var("BIND_ADDRESS").unwrap_or_else(|_| "127.0.0.1".to_string());

    log::info!("GraphiQL IDE: http://localhost:17231/admin/graphiql");

    HttpServer::new(move || {
        App::new()
            .wrap(Cors::permissive())
            .app_data(web::Data::new(pool.clone()))
            .app_data(web::Data::new(schema.clone()))
            .service(web::resource("/health").guard(guard::Get()).to(health))
            .service(web::resource("/graphql").guard(guard::Post()).to(graphql))
            .service(
                web::resource("/admin/graphiql")
                    .guard(guard::Get())
                    .to(graphiql),
            )
    })
    .bind((bind_address, 17231))?
    .run()
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn import_list_requires_tenant_context() {
        let schema = schema_builder().finish();
        let response = schema.execute("{ ec2AmiImportTasks { id } }").await;
        let json = serde_json::to_value(response).unwrap();
        assert_eq!(json["errors"][0]["extensions"]["code"], "UNAUTHENTICATED");
    }

    #[tokio::test]
    async fn import_list_validates_filters_before_accessing_storage() {
        let schema = schema_builder().finish();
        for filter in [
            "limit: -1",
            "offset: -1",
            r#"status: "a\u0000b""#,
            r#"importTaskId: "a\u0000b""#,
        ] {
            let request = async_graphql::Request::new(format!(
                "{{ ec2AmiImportTasks(filter: {{ {filter} }}) {{ id }} }}"
            ))
            .data(middleware::TenantContext {
                tenant_id: uuid::Uuid::from_u128(1),
                user_id: uuid::Uuid::from_u128(2),
            });
            let json = serde_json::to_value(schema.execute(request).await).unwrap();
            assert_eq!(json["errors"][0]["extensions"]["code"], "BAD_USER_INPUT");
        }
    }

    #[test]
    fn import_list_queries_include_tenant_scope_and_stable_order() {
        let tenant = uuid::Uuid::from_u128(1);
        let query = import_task_list_query(tenant, Default::default()).unwrap();
        assert_eq!(
            query.sql().as_str(),
            "SELECT * FROM dashboard.ec2_ami_import_tasks WHERE tenant_id = $1 ORDER BY created_at DESC, id DESC LIMIT $2 OFFSET $3"
        );

        let query = import_task_list_query(
            tenant,
            models::Ec2AmiImportTaskFilter {
                aws_credential_id: Some(uuid::Uuid::from_u128(2)),
                status: Some("completed".into()),
                import_task_id: Some("import-example".into()),
                limit: Some(20),
                offset: Some(20),
            },
        )
        .unwrap();
        assert_eq!(
            query.sql().as_str(),
            concat!(
                "SELECT * FROM dashboard.ec2_ami_import_tasks WHERE tenant_id = $1",
                " AND aws_credential_id = $2 AND status = $3 AND import_task_id = $4",
                " ORDER BY created_at DESC, id DESC LIMIT $5 OFFSET $6",
            )
        );
    }

    fn tenant_request(query: &str) -> async_graphql::Request {
        async_graphql::Request::new(query).data(middleware::TenantContext {
            tenant_id: uuid::Uuid::from_u128(1),
            user_id: uuid::Uuid::from_u128(2),
        })
    }

    async fn error_code(request: impl Into<async_graphql::Request>) -> serde_json::Value {
        let response = schema_builder().finish().execute(request.into()).await;
        serde_json::to_value(response).unwrap()["errors"][0]["extensions"]["code"].clone()
    }

    #[tokio::test]
    async fn tenant_operations_require_authentication() {
        let id = uuid::Uuid::nil();
        for operation in [
            "{ currentUser { id } }".to_string(),
            "{ awsCredentials { id } }".to_string(),
            format!("{{ awsCredential(id: \"{id}\") {{ id }} }}"),
            format!("{{ ec2AmiImportTask(id: \"{id}\") {{ id }} }}"),
            "mutation { createUser(input: { email: \"\", name: \"\", password: \"\" }) { id } }".to_string(),
            "mutation { createAwsCredential(input: { name: \"\", accessKeyId: \"\", secretAccessKey: \"\", region: \"\" }) { id } }".to_string(),
            format!("mutation {{ updateAwsCredential(id: \"{id}\", input: {{}}) {{ id }} }}"),
            format!("mutation {{ deleteAwsCredential(id: \"{id}\") }}"),
            format!("mutation {{ syncImportImageTasks(awsCredentialId: \"{id}\") {{ id }} }}"),
        ] {
            assert_eq!(error_code(operation.as_str()).await, "UNAUTHENTICATED", "{operation}");
        }
    }

    #[tokio::test]
    async fn login_rejects_null_characters_before_accessing_storage() {
        let login = r#"mutation { login(email: "a\u0000b@example.test", password: "example") }"#;
        let response = schema_builder().finish().execute(login).await;
        let json = serde_json::to_value(response).unwrap();
        assert_eq!(json["errors"][0]["message"], "invalid credentials");
        assert_eq!(json["errors"][0]["extensions"]["code"], "UNAUTHENTICATED");
    }

    #[tokio::test]
    async fn mutations_validate_input_before_accessing_storage() {
        let id = uuid::Uuid::nil();
        for operation in [
            "mutation { registerTenant(input: { name: \"Org\", slug: \"org\", adminEmail: \"admin\", adminName: \"Admin\", adminPassword: \"example\" }) { id } }".to_string(),
            "mutation { createUser(input: { email: \"reader@example.test\", name: \"Reader\", password: \"\" }) { id } }".to_string(),
            "mutation { createAwsCredential(input: { name: \"Test\", accessKeyId: \"key\", secretAccessKey: \"secret\", region: \"example.test/\" }) { id } }".to_string(),
            format!("mutation {{ updateAwsCredential(id: \"{id}\", input: {{ name: \" \" }}) {{ id }} }}"),
        ] {
            assert_eq!(error_code(tenant_request(&operation)).await, "BAD_USER_INPUT", "{operation}");
        }
    }

    #[tokio::test]
    async fn query_limits_allow_introspection_and_reject_batched_logins() {
        let type_ref = (0..7).fold("kind name".to_string(), |inner, _| {
            format!("kind name ofType {{ {inner} }}")
        });
        let input = format!("name description type {{ {type_ref} }} defaultValue");
        let introspection = format!(
            "{{ __schema {{ queryType {{ name }} mutationType {{ name }} subscriptionType {{ name }} types {{ kind name description fields(includeDeprecated: true) {{ name description args {{ {input} }} type {{ {type_ref} }} isDeprecated deprecationReason }} inputFields {{ {input} }} interfaces {{ {type_ref} }} enumValues(includeDeprecated: true) {{ name description isDeprecated deprecationReason }} possibleTypes {{ {type_ref} }} }} directives {{ name description locations args {{ {input} }} }} }} }}"
        );
        let schema = schema_builder().finish();
        let response = schema.execute(introspection).await;
        assert!(response.errors.is_empty(), "{:?}", response.errors);

        let logins: String = (0..6)
            .map(|index| format!("l{index}: login(email: \"a\", password: \"b\") "))
            .collect();
        let response = schema.execute(format!("mutation {{ {logins} }}")).await;
        assert_eq!(response.errors.len(), 1);
        assert!(
            response.errors[0].message.contains("complex"),
            "{:?}",
            response.errors
        );
    }
}

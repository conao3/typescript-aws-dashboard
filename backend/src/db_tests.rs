use async_graphql::Request;
use aws_sdk_ec2::types::ImportImageTask;
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{AppSchema, auth, crypto, middleware::TenantContext, save_import_task, schema_builder};

async fn with_database<F: Future<Output = ()>>(test: impl FnOnce(PgPool, AppSchema) -> F) {
    let admin = crate::db::create_pool().await.unwrap();
    let name = format!("dashboard_test_{}", Uuid::new_v4().simple());
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("CREATE DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
    let options = admin.connect_options().as_ref().clone().database(&name);
    let pool = PgPool::connect_with(options).await.unwrap();
    for script in [include_str!("../schema.sql"), include_str!("../seed.sql")] {
        sqlx::raw_sql(script).execute(&pool).await.unwrap();
    }
    let schema = schema_builder()
        .data(pool.clone())
        .data(auth::JwtConfig::from_secret("test-secret".into()).unwrap())
        .data(crypto::CryptoConfig::from_key(&"ab".repeat(32)).unwrap())
        .finish();
    test(pool.clone(), schema).await;
    pool.close().await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!("DROP DATABASE {name}")))
        .execute(&admin)
        .await
        .unwrap();
}

async fn execute(schema: &AppSchema, tenant: Option<u128>, query: &str) -> Value {
    let mut request = Request::new(query);
    if let Some(tenant) = tenant {
        request = request.data(TenantContext {
            tenant_id: Uuid::from_u128(tenant),
            user_id: Uuid::from_u128(0x10000000_0000_0000_0000_000000000000 + tenant),
        });
    }
    serde_json::to_value(schema.execute(request).await).unwrap()
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn accounts_sharing_an_email_sign_in_to_their_own_tenant() {
    with_database(|pool, schema| async move {
        let create = "mutation { createUser(input: { email: \"user1@test1.example.com\", name: \"Reader\", password: \"another\" }) { tenantId } }";
        let created = execute(&schema, Some(2), create).await;
        assert_eq!(created["data"]["createUser"]["tenantId"], json!(Uuid::from_u128(2)));
        let duplicate = execute(&schema, Some(2), create).await;
        assert_eq!(duplicate["errors"][0]["message"], "email already exists");

        let config = auth::JwtConfig::from_secret("test-secret".into()).unwrap();
        let login = |password: &str| {
            format!("mutation {{ login(email: \"user1@test1.example.com\", password: \"{password}\") }}")
        };
        for (password, tenant) in [("password", 1), ("another", 2)] {
            let response = execute(&schema, None, &login(password)).await;
            let token = response["data"]["login"].as_str().unwrap();
            assert_eq!(config.verify_token(token).unwrap().tenant_id, Uuid::from_u128(tenant));
        }
        let rejected = execute(&schema, None, &login("wrong")).await;
        assert_eq!(rejected["errors"][0]["message"], "invalid credentials");

        sqlx::query("UPDATE dashboard.tenants SET is_active = false WHERE slug = 'test1'")
            .execute(&pool)
            .await
            .unwrap();
        let inactive = execute(&schema, None, &login("password")).await;
        assert_eq!(inactive["errors"][0]["message"], "tenant not active");
    })
    .await;
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn tenant_registration_reports_duplicate_slugs() {
    with_database(|_, schema| async move {
        let register = "mutation { registerTenant(input: { name: \"Org\", slug: \"org\", adminEmail: \"admin@example.test\", adminName: \"Admin\", adminPassword: \"example\" }) { slug } }";
        let created = execute(&schema, None, register).await;
        assert_eq!(created["data"]["registerTenant"]["slug"], "org");
        let duplicate = execute(&schema, None, register).await;
        assert_eq!(duplicate["errors"][0]["message"], "slug already exists");
        assert_eq!(duplicate["errors"][0]["extensions"]["code"], "CONFLICT");
    })
    .await;
}

#[tokio::test]
#[ignore = "requires PostgreSQL"]
async fn credentials_and_import_tasks_stay_within_their_tenant() {
    with_database(|pool, schema| async move {
        let mut credentials = Vec::new();
        for name in ["first", "second"] {
            let created = execute(&schema, Some(1), &format!("mutation {{ createAwsCredential(input: {{ name: \"{name}\", accessKeyId: \"key\", secretAccessKey: \"secret\", region: \"us-east-1\" }}) {{ id }} }}")).await;
            let id = created["data"]["createAwsCredential"]["id"].as_str().unwrap();
            credentials.push(Uuid::parse_str(id).unwrap());
        }

        let update = format!("mutation {{ updateAwsCredential(id: \"{}\", input: {{ region: \"eu-west-1\" }}) {{ name region }} }}", credentials[0]);
        let foreign = execute(&schema, Some(2), &update).await;
        assert_eq!(foreign["errors"][0]["extensions"]["code"], "NOT_FOUND");
        let updated = execute(&schema, Some(1), &update).await;
        assert_eq!(updated["data"]["updateAwsCredential"], json!({ "name": "first", "region": "eu-west-1" }));

        let mut connection = pool.acquire().await.unwrap();
        for (credential, status) in credentials.iter().zip(["active", "completed"]) {
            let task = ImportImageTask::builder().status(status).build();
            save_import_task(&mut connection, Uuid::from_u128(1), *credential, "import-ami-1", &task)
                .await
                .unwrap();
        }
        let list = format!("{{ ec2AmiImportTasks(filter: {{ awsCredentialId: \"{}\" }}) {{ importTaskId status }} }}", credentials[1]);
        let tasks = execute(&schema, Some(1), &list).await;
        assert_eq!(tasks["data"]["ec2AmiImportTasks"], json!([{ "importTaskId": "import-ami-1", "status": "completed" }]));
        let foreign = execute(&schema, Some(2), &list).await;
        assert_eq!(foreign["data"]["ec2AmiImportTasks"], json!([]));

        let delete = format!("mutation {{ deleteAwsCredential(id: \"{}\") }}", credentials[0]);
        assert_eq!(execute(&schema, Some(2), &delete).await["data"]["deleteAwsCredential"], false);
        assert_eq!(execute(&schema, Some(1), &delete).await["data"]["deleteAwsCredential"], true);
        assert_eq!(execute(&schema, Some(1), &list).await["data"]["ec2AmiImportTasks"].as_array().unwrap().len(), 1);
    })
    .await;
}

use async_graphql::{InputObject, SimpleObject};
use chrono::{DateTime, Utc};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Debug, FromRow, SimpleObject)]
pub struct User {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, FromRow, SimpleObject)]
pub struct Tenant {
    pub id: Uuid,
    pub name: String,
    pub slug: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub is_active: bool,
}

#[derive(InputObject)]
pub struct RegisterTenantInput {
    pub name: String,
    pub slug: String,
    pub admin_email: String,
    pub admin_name: String,
    pub admin_password: String,
}

#[derive(InputObject)]
pub struct CreateUserInput {
    pub email: String,
    pub name: String,
    pub password: String,
}

#[derive(Debug, FromRow)]
pub struct AwsCredentialRow {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub name: String,
    pub access_key_id_encrypted: String,
    pub secret_access_key_encrypted: String,
    pub region: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, SimpleObject)]
pub struct AwsCredential {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub name: String,
    pub region: String,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl From<AwsCredentialRow> for AwsCredential {
    fn from(row: AwsCredentialRow) -> Self {
        Self {
            id: row.id,
            tenant_id: row.tenant_id,
            name: row.name,
            region: row.region,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }
    }
}

#[derive(InputObject)]
pub struct CreateAwsCredentialInput {
    pub name: String,
    pub access_key_id: String,
    pub secret_access_key: String,
    pub region: String,
}

#[derive(InputObject)]
pub struct UpdateAwsCredentialInput {
    pub name: Option<String>,
    pub region: Option<String>,
}

#[derive(Debug, FromRow, SimpleObject)]
pub struct Ec2AmiImportTask {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub aws_credential_id: Uuid,
    pub import_task_id: String,
    pub status: String,
    pub status_message: Option<String>,
    pub image_id: Option<String>,
    pub architecture: Option<String>,
    pub description: Option<String>,
    pub hypervisor: Option<String>,
    pub license_type: Option<String>,
    pub platform: Option<String>,
    pub progress: Option<String>,
    pub snapshot_details: Option<serde_json::Value>,
    pub tags: Option<serde_json::Value>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Default, InputObject)]
pub struct Ec2AmiImportTaskFilter {
    pub aws_credential_id: Option<Uuid>,
    pub status: Option<String>,
    pub import_task_id: Option<String>,
    pub limit: Option<i32>,
    pub offset: Option<i32>,
}

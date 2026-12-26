use aws_config::Region;
use aws_credential_types::{Credentials, provider::SharedCredentialsProvider};
use aws_sdk_ec2::Client as Ec2Client;
use aws_sdk_ec2::error::{DisplayErrorContext, ProvideErrorMetadata};
use aws_sdk_ec2::types::ImportImageTask;

#[derive(Debug)]
pub enum FetchError {
    Decrypt(String),
    Upstream(String),
}

pub struct AwsClientFactory {
    crypto_config: crate::crypto::CryptoConfig,
}

impl AwsClientFactory {
    pub fn new(crypto_config: crate::crypto::CryptoConfig) -> Self {
        Self { crypto_config }
    }

    pub async fn create_ec2_client(
        &self,
        access_key_id_encrypted: &str,
        secret_access_key_encrypted: &str,
        region: &str,
    ) -> Result<Ec2Client, FetchError> {
        let access_key_id = self
            .crypto_config
            .decrypt(access_key_id_encrypted)
            .map_err(|e| FetchError::Decrypt(format!("failed to decrypt access key: {}", e)))?;

        let secret_access_key = self
            .crypto_config
            .decrypt(secret_access_key_encrypted)
            .map_err(|e| FetchError::Decrypt(format!("failed to decrypt secret key: {}", e)))?;

        let credentials =
            Credentials::new(access_key_id, secret_access_key, None, None, "dashboard");

        let credentials_provider = SharedCredentialsProvider::new(credentials);

        let config = aws_config::defaults(aws_config::BehaviorVersion::latest())
            .region(Region::new(region.to_string()))
            .credentials_provider(credentials_provider)
            .load()
            .await;

        Ok(Ec2Client::new(&config))
    }

    pub async fn fetch_import_image_tasks(
        &self,
        access_key_id_encrypted: &str,
        secret_access_key_encrypted: &str,
        region: &str,
    ) -> Result<Vec<ImportImageTask>, FetchError> {
        let client = self
            .create_ec2_client(access_key_id_encrypted, secret_access_key_encrypted, region)
            .await?;

        describe_import_image_tasks(&client)
            .await
            .map_err(FetchError::Upstream)
    }
}

async fn describe_import_image_tasks(client: &Ec2Client) -> Result<Vec<ImportImageTask>, String> {
    client
        .describe_import_image_tasks()
        .into_paginator()
        .items()
        .send()
        .collect::<Result<Vec<_>, _>>()
        .await
        .map_err(|error| {
            log::error!(
                "failed to describe import image tasks: {}",
                DisplayErrorContext(&error)
            );
            format!(
                "failed to describe import image tasks: {}",
                error.code().unwrap_or("request failed")
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::{App, HttpResponse, HttpServer, web};

    async fn respond(body: String) -> HttpResponse {
        let (task, next) = if body.contains("NextToken=second") {
            ("import-ami-2", "")
        } else {
            ("import-ami-1", "<nextToken>second</nextToken>")
        };
        HttpResponse::Ok().content_type("text/xml").body(format!(
            "<DescribeImportImageTasksResponse><importImageTaskSet><item><importTaskId>{task}</importTaskId></item></importImageTaskSet>{next}</DescribeImportImageTasksResponse>"
        ))
    }

    async fn reject() -> HttpResponse {
        HttpResponse::Forbidden().content_type("text/xml").body(
            "<Response><Errors><Error><Code>UnauthorizedOperation</Code><Message>denied</Message></Error></Errors></Response>",
        )
    }

    fn client(address: std::net::SocketAddr, path: &str) -> Ec2Client {
        Ec2Client::from_conf(
            aws_sdk_ec2::Config::builder()
                .behavior_version(aws_config::BehaviorVersion::latest())
                .region(Region::new("us-east-1"))
                .credentials_provider(Credentials::new("test", "test", None, None, "test"))
                .endpoint_url(format!("http://{address}{path}"))
                .build(),
        )
    }

    #[tokio::test]
    async fn reports_undecryptable_credentials_separately_from_aws_errors() {
        let crypto = crate::crypto::CryptoConfig::from_key(&"ab".repeat(32)).unwrap();
        let valid = crypto.encrypt("example").unwrap();
        let factory = AwsClientFactory::new(crypto);
        for (access_key, secret_key) in [("AAAA", valid.as_str()), (valid.as_str(), "AAAA")] {
            let error = factory
                .fetch_import_image_tasks(access_key, secret_key, "us-east-1")
                .await
                .unwrap_err();
            assert!(matches!(error, FetchError::Decrypt(_)), "{error:?}");
        }
    }

    #[actix_web::test]
    async fn collects_every_page_and_reports_the_aws_error_code() {
        let server = HttpServer::new(|| {
            App::new()
                .route("/denied/", web::post().to(reject))
                .default_service(web::post().to(respond))
        })
        .workers(1)
        .bind(("127.0.0.1", 0))
        .unwrap();
        let address = server.addrs()[0];
        let server = server.run();
        let handle = server.handle();
        actix_web::rt::spawn(server);

        let tasks = describe_import_image_tasks(&client(address, ""))
            .await
            .unwrap();
        let ids: Vec<_> = tasks
            .iter()
            .filter_map(|task| task.import_task_id())
            .collect();
        assert_eq!(ids, ["import-ami-1", "import-ami-2"]);

        let error = describe_import_image_tasks(&client(address, "/denied"))
            .await
            .unwrap_err();
        assert!(error.ends_with("UnauthorizedOperation"), "{error}");
        handle.stop(false).await;
    }
}

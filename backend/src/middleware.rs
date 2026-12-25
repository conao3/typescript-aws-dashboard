use actix_web::HttpRequest;
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct TenantContext {
    pub tenant_id: Uuid,
    pub user_id: Uuid,
}

pub fn extract_tenant_context(
    req: &HttpRequest,
    jwt_config: &crate::auth::JwtConfig,
) -> Option<TenantContext> {
    let (scheme, token) = req
        .headers()
        .get("authorization")?
        .to_str()
        .ok()?
        .split_once(' ')?;
    if !scheme.eq_ignore_ascii_case("bearer") {
        return None;
    }
    let claims = jwt_config.verify_token(token.trim()).ok()?;

    Some(TenantContext {
        tenant_id: claims.tenant_id,
        user_id: claims.sub,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use actix_web::test::TestRequest;

    #[test]
    fn accepts_only_valid_bearer_tokens() {
        let config = crate::auth::JwtConfig::from_secret("test-secret".into()).unwrap();
        let other = crate::auth::JwtConfig::from_secret("other-secret".into()).unwrap();
        let (user, tenant) = (Uuid::from_u128(1), Uuid::from_u128(2));
        let token = config
            .generate_token(user, tenant, "reader@example.test".into())
            .unwrap();
        let extract = |header: String, config| {
            extract_tenant_context(
                &TestRequest::default()
                    .insert_header(("authorization", header))
                    .to_http_request(),
                config,
            )
        };

        for scheme in ["Bearer", "bearer"] {
            let context = extract(format!("{scheme} {token}"), &config).unwrap();
            assert_eq!((context.user_id, context.tenant_id), (user, tenant));
        }
        assert!(extract(format!("Basic {token}"), &config).is_none());
        assert!(extract("Bearer".into(), &config).is_none());
        assert!(extract(format!("Bearer {token}"), &other).is_none());
    }
}

//! 把请求里的对端地址、`X-Forwarded-For`(仅在来源可信时)与 `User-Agent` 映射成 `ClientInfo`。

use std::{
    convert::Infallible,
    net::{IpAddr, SocketAddr},
};

use axum::{
    extract::{ConnectInfo, FromRequestParts},
    http::{Extensions, HeaderMap, HeaderName, Request, header, request::Parts},
};

use crate::{app::AppContext, config::TrustedProxies, domain::auth::ClientInfo};

// `http` 的 `header` 模块没有这个常量。
static X_FORWARDED_FOR: HeaderName = HeaderName::from_static("x-forwarded-for");

pub fn from_parts(parts: &Parts, trusted: &TrustedProxies) -> ClientInfo {
    ClientInfo {
        ip: resolve_ip(&parts.extensions, &parts.headers, trusted),
        user_agent: user_agent(&parts.headers),
    }
}

pub fn ip_from_request<B>(req: &Request<B>, trusted: &TrustedProxies) -> Option<IpAddr> {
    resolve_ip(req.extensions(), req.headers(), trusted)
}

fn resolve_ip(
    extensions: &Extensions,
    headers: &HeaderMap,
    trusted: &TrustedProxies,
) -> Option<IpAddr> {
    let peer = extensions
        .get::<ConnectInfo<SocketAddr>>()
        .map(|connect_info| connect_info.0.ip());
    let forwarded = forwarded_chain(headers);

    peer.map(|peer| trusted.resolve(peer, forwarded.as_deref()))
}

fn forwarded_chain(headers: &HeaderMap) -> Option<String> {
    let mut chain = String::new();
    for value in headers.get_all(&X_FORWARDED_FOR) {
        // 任一行不是可见 ASCII：整条头作废，回落到 peer 地址；部分采纳会改变可信跳的位置。
        let value = value.to_str().ok()?;
        if !chain.is_empty() {
            chain.push(',');
        }
        chain.push_str(value);
    }
    (!chain.is_empty()).then_some(chain)
}

fn user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::USER_AGENT)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

impl FromRequestParts<AppContext> for ClientInfo {
    // 永远成功:缺失 `ConnectInfo` 只是 `ip` 为 `None`,不该让请求 500。
    type Rejection = Infallible;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppContext,
    ) -> Result<Self, Self::Rejection> {
        Ok(from_parts(parts, state.trusted_proxies()))
    }
}

#[cfg(test)]
mod tests {
    use axum::http::HeaderValue;

    use super::*;

    #[test]
    fn a_malformed_field_line_invalidates_the_whole_header() {
        let mut headers = HeaderMap::new();
        headers.append(
            "x-forwarded-for",
            HeaderValue::from_bytes(b"\xff").expect("obs-text is a valid header value"),
        );
        headers.append("x-forwarded-for", HeaderValue::from_static("203.0.113.7"));

        assert_eq!(forwarded_chain(&headers), None);
    }

    #[test]
    fn multiple_field_lines_are_joined() {
        let mut headers = HeaderMap::new();
        headers.append("x-forwarded-for", HeaderValue::from_static("203.0.113.7"));
        headers.append("x-forwarded-for", HeaderValue::from_static("198.51.100.9"));

        assert_eq!(
            forwarded_chain(&headers).as_deref(),
            Some("203.0.113.7,198.51.100.9")
        );
    }
}

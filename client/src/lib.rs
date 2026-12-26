pub fn api_url(base: &str, path: &str) -> String {
    let base = base.trim_end_matches('/');
    if path.starts_with("http") {
        path.to_string()
    } else if path.starts_with('/') {
        format!("{base}{path}")
    } else {
        format!("{base}/api/v1/{}", path.trim_start_matches('/'))
    }
}

#[cfg(test)]
mod tests {
    use super::api_url;

    #[test]
    fn joins_api_paths() {
        assert_eq!(
            api_url("http://127.0.0.1:5002", "/api/v1/map_state"),
            "http://127.0.0.1:5002/api/v1/map_state"
        );
        assert_eq!(
            api_url("http://127.0.0.1:5002/", "health"),
            "http://127.0.0.1:5002/api/v1/health"
        );
    }
}

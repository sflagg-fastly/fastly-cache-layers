use fastly::http::CandidateResponse;
use fastly::{Error, Request, Response};

fn move_header(resp: &mut CandidateResponse, from: &str, to: &str) {
    if let Some(value) = resp.remove_header_str(from) {
        resp.set_header(to, value);
    }
}

fn h(resp: &Response, name: &str) -> String {
    resp.get_header_str(name).unwrap_or("missing").to_string()
}

#[fastly::main]
fn main(req: Request) -> Result<Response, Error> {
    let path = req.get_path().to_string();

    if path != "/status=200/cacheable" && path != "/status=200/no-cache" {
        return Ok(
            Response::from_body("Use /status=200/cacheable or /status=200/no-cache\n")
                .with_header("content-type", "text/plain; charset=utf-8")
                .with_header("cache-control", "no-store")
                .with_header("x-s1-service", "compute"),
        );
    }

    let path_and_query = match req.get_query_str() {
        Some(qs) if !qs.is_empty() => format!("{}?{}", path, qs),
        _ => path.clone(),
    };

    let url = format!(
        "https://cache-layers-s2.global.ssl.fastly.net{}",
        path_and_query
    );
    let mut bereq = Request::get(&url);

    bereq.set_header("x-debug-hop", "service1");

    println!(
        "s1 before send: path={} url={} backend=service2",
        path_and_query, url
    );

    bereq.set_after_send(|beresp| {
        let s2_x_cache = beresp.get_header_str("x-cache").unwrap_or("missing").to_string();
        let s2_x_cache_hits = beresp
            .get_header_str("x-cache-hits")
            .unwrap_or("missing")
            .to_string();
        let s2_age = beresp.get_header_str("age").unwrap_or("missing").to_string();
        let s2_x_served_by = beresp
            .get_header_str("x-served-by")
            .unwrap_or("missing")
            .to_string();

        println!(
            "s1 after_send callback: saw s2 headers before rewrite: x-cache={} x-cache-hits={} age={} x-served-by={}",
            s2_x_cache, s2_x_cache_hits, s2_age, s2_x_served_by
        );

        move_header(beresp, "x-cache", "x-s2-cache");
        move_header(beresp, "x-cache-hits", "x-s2-cache-hits");
        move_header(beresp, "age", "x-s2-age");
        move_header(beresp, "x-served-by", "x-s2-served-by");
        move_header(beresp, "x-timer", "x-s2-timer");

        beresp.set_header("x-s1-forwarded", "1");
        beresp.set_header("x-s1-object-source", "s1-miss-then-s2");
        beresp.set_header("x-s1-service", "compute");

        println!(
            "s1 after_send callback: rewrote s2 cache headers and marked response for storage in s1"
        );

        Ok(())
    });

    let mut resp = bereq.send("service2")?;

    println!(
        "s1 after send: x-cache={} age={} x-s2-cache={} x-s2-cache-hits={} x-s2-age={} x-s1-forwarded={}",
        h(&resp, "x-cache"),
        h(&resp, "age"),
        h(&resp, "x-s2-cache"),
        h(&resp, "x-s2-cache-hits"),
        h(&resp, "x-s2-age"),
        h(&resp, "x-s1-forwarded"),
    );

    resp.set_header("x-s1-service", "compute");
    resp.set_header("x-s1-demo", "cache-layers");
    resp.set_header(
        "x-debug-readme",
        "x-cache/age=current-s1; x-s2-*=s2-when-fetched-by-s1",
    );

    Ok(resp)
}
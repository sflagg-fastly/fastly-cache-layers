backend origin {
  .host = "http-me.fastly.dev";
  .port = "443";
  .ssl = true;
}

sub vcl_recv {
  if (req.url.path != "/status=200/cacheable" && req.url.path != "/status=200/no-cache") {
    error 600 "invalid_path";
  }
}

sub vcl_hash {
  # For this demo, ignore query string in S2's cache key so:
  # /status=200/cacheable
  # /status=200/cacheable?demo=1
  # map to the same S2 object.
  if (req.url.path == "/status=200/cacheable" || req.url.path == "/status=200/no-cache") {
    set req.hash += req.url.path;
  } else {
    set req.hash += req.url;
  }

  set req.hash += req.http.host;
  set req.hash += req.vcl.generation;
  return (hash);
}

sub vcl_fetch {
  if (bereq.url.path == "/status=200/cacheable") {
    set beresp.ttl = 120s;
    set beresp.cacheable = true;
    set beresp.http.cache-control = "public, max-age=120";
  } else if (bereq.url.path == "/status=200/no-cache") {
    set beresp.cacheable = false;
    set beresp.http.cache-control = "no-store";
  }
}

sub vcl_error {
  if (obj.status == 600 && obj.response == "invalid_path") {
    set obj.status = 200;
    set obj.response = "OK";
    synthetic "Use /status=200/cacheable or /status=200/no-cache";
    return (deliver);
  }
}

sub vcl_deliver {
  set resp.http.x-s2-service = "vcl";
}
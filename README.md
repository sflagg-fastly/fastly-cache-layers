
# Service 1 Compute + Service 2 VCL cache-layer demo

This project demonstrates a two-service chain:

- **Service 1** = Rust Compute
- **Service 2** = VCL delivery

The goal is to make Service 2's cache headers unambiguous after Service 1 stores the response.

---

## Why this pattern

If Service 2 returns normal headers like `X-Cache`, `X-Cache-Hits`, `Age`, and `X-Served-By`, those values are ambiguous once Service 1 fetches and stores the object.

The fix is to use `req.set_after_send()` in Service 1 to:

- copy S2 headers to `x-s2-*`
- remove the original ambiguous headers
- optionally add a historical marker like `x-s1-forwarded: 1`

That makes the cached object self‑describing.

---

## Project layout

service1-compute/
  Cargo.toml
  fastly.toml
  src/main.rs

service2-vcl/
  main.vcl

README.md

---

## Service 1 behavior

`service1-compute/src/main.rs`:

- accepts only:
  - `/status=200/cacheable`
  - `/status=200/no-cache`
- forwards to Service 2 through backend `service2`
- uses `set_after_send()` to rename headers:

| Original | Stored as |
|--------|--------|
| x-cache | x-s2-cache |
| x-cache-hits | x-s2-cache-hits |
| age | x-s2-age |
| x-served-by | x-s2-served-by |
| x-timer | x-s2-timer |

Additional headers added:

```
x-s1-forwarded: 1
x-s1-object-source: s1-miss-then-s2
```

These headers preserve **what Service 2 saw when Service 1 filled the object**.

---

## Added logging

For debugging, the Compute service logs three stages around the backend fetch using `println!`.

### 1. Before `send()`

```
s1 before send: path=/status=200/cacheable ...
```

Shows the request path and backend URL.

### 2. Inside `set_after_send()`

```
s1 after_send callback: saw s2 headers before rewrite ...
```

This runs **only when the backend request actually executes**.

It logs the original Service 2 headers before they are renamed.

### 3. After `send()` returns

```
s1 after send: x-cache=HIT age=107 x-s2-cache=HIT ...
```

Shows the final headers visible to the Compute service.

---

# Viewing logs with Fastly log tailing

This demo uses `println!` logging so you can observe request flow with **Fastly Compute Log Tailing**.

Run log tailing in one terminal:

```
fastly log-tail --service-id=<SERVICE_ID>
```

Then send requests from another terminal:

```
curl https://cache-layers-s1.edgecompute.app/status=200/cacheable
curl https://cache-layers-s1.edgecompute.app/status=200/cacheable
curl https://cache-layers-s1.edgecompute.app/status=200/no-cache
```

Logs will stream in near real time.

Example:

```
s1 before send: path=/status=200/cacheable ...
s1 after_send callback: saw s2 headers before rewrite ...
s1 after_send callback: rewrote s2 cache headers ...
s1 after send: x-cache=MISS ...
```

---

# How to read the log tail output

The three log points make it easy to understand what happened during the request.

| Log line | Meaning |
|---|---|
| `s1 before send` | Compute service is about to call `send()` |
| `s1 after_send callback` | Backend request actually executed |
| `s1 after send` | Final response returned to the client |

### Key insight

If you see:

```
before send
after send
```

but **no `after_send callback`**, then:

```
Service 1 cache HIT
```

If you see:

```
before send
after_send callback
after send
```

then:

```
Service 1 MISS → backend fetch to Service 2
```

---

# Example scenarios

### Cacheable request (second request)

Logs:

```
s1 before send
s1 after send: x-cache=HIT
```

Meaning:

```
S1 HIT
```

### No‑cache request

Logs:

```
s1 before send
s1 after_send callback
s1 after send: x-cache=MISS
```

Meaning:

```
S1 MISS → S2 fetch
```

---

# Header interpretation

From Service 1 responses:

| Header | Meaning |
|------|------|
| x-cache | current Service 1 cache state |
| age | current S1 object age |
| x-s2-cache | Service 2 cache state at fill time |
| x-s2-cache-hits | how many times S2 reused the object |
| x-s2-age | object age in S2 when S1 fetched |
| x-s1-forwarded | object originally fetched from S2 |

So the response contains **both layers of cache metadata**.

---

# Demo curl commands

## Service 2 baseline

```
curl -i https://cache-layers-s2.global.ssl.fastly.net/status=200/cacheable
curl -i https://cache-layers-s2.global.ssl.fastly.net/status=200/cacheable
```

Expected:

```
MISS → HIT
```

## Service 1 layered cache

```
curl -i https://cache-layers-s1.edgecompute.app/status=200/cacheable
curl -i https://cache-layers-s1.edgecompute.app/status=200/cacheable
```

Expected:

```
Request 1 → S1 MISS, S2 HIT
Request 2 → S1 HIT
```

---

# Summary

This demo shows how to:

- preserve upstream cache metadata across Fastly services
- distinguish between multiple cache layers
- observe backend fetch behavior using `set_after_send()`
- debug Compute request flow using log tailing

The combination of:

```
x-cache
x-s2-cache
log tailing
```

makes the layered cache behavior fully observable.

# SiteGuard – Website Health Checker and AI-Powered Analysis

**Backend Intern Project – Brief 02**

**Team Members:**
- Bharathy M
- Laxmi Priya N

**GitHub Repository:** https://github.com/NLAXMIPRIYA/website-health-checker

**Live Application:** https://resolve-honolulu-dialogue-maintaining.trycloudflare.com/ 

**Backend:** Rust + Axum

---

# 1. Project Overview

SiteGuard is a website health-checking application that checks the availability and response behaviour of external websites.

The application accepts a website URL, performs an HTTP request, and returns information such as reachability, HTTP status code, response time, final URL after redirects, server information, and timestamp.

It also provides an interactive frontend dashboard and an AI-powered analysis feature that interprets website-check results and provides recommendations.

The backend is developed using Rust and Axum, with asynchronous request handling through Tokio.

## 1.1 Objectives

- Develop an HTTP API to check website availability.
- Retrieve HTTP response information.
- Identify unreachable websites and request timeouts.
- Prevent requests to private and restricted network addresses.
- Implement caching to reduce repeated requests.
- Control excessive requests through rate limiting.
- Handle concurrent requests efficiently.
- Provide AI-powered analysis of website health results.

## 1.2 Key Features

- Website reachability checking.
- HTTP status code detection.
- Response-time measurement.
- Redirect handling.
- Server-header detection.
- URL validation.
- SSRF protection.
- Request timeout handling.
- Concurrent request management.
- 60-second response caching.
- Rate limiting.
- Interactive frontend dashboard.
- AI-powered website analysis.

---

# 2. Technology Stack

| Component | Technology |
|---|---|
| Programming Language | Rust |
| Backend Framework | Axum |
| Asynchronous Runtime | Tokio |
| HTTP Client | Reqwest |
| Serialization | Serde |
| URL Validation | url crate |
| Caching | Moka |
| Date and Time | Chrono |
| Frontend | HTML, CSS, JavaScript |
| AI Analysis | AI-powered analysis endpoint |
| Version Control | Git and GitHub |
| Public Access | Cloudflare Quick Tunnel |

---

# 3. System Architecture

## 3.1 Architecture Overview

SiteGuard follows a frontend-backend architecture.

The frontend sends requests to the Rust backend. The backend validates the submitted URL, applies security checks, manages requests, and communicates with the target website.

The resulting information is returned to the frontend in JSON format.

```text
                  USER
                    |
                    v
           SITEGUARD FRONTEND
                    |
                    v
            RUST AXUM BACKEND
                    |
          +---------+---------+
          |         |         |
          v         v         v
       URL       RATE      CACHE
    VALIDATION   LIMITER
          |         |         |
          +---------+---------+
                    |
                    v
          CONCURRENCY CONTROL
               (20 requests)
                    |
                    v
          DNS / SSRF VALIDATION
                    |
                    v
              HTTP REQUEST
              (HEAD / GET)
                    |
                    v
             TARGET WEBSITE
                    |
                    v
              JSON RESPONSE
                    |
                    v
           FRONTEND DASHBOARD
                    |
                    v
              AI ANALYSIS
```

## 3.2 Request Processing Flow

1. The user enters a website URL.
2. The frontend sends a request to the backend.
3. The backend validates the URL.
4. Rate limiting is applied.
5. The cache is checked for an existing result.
6. A concurrency permit is acquired.
7. DNS and private-address checks are performed.
8. An HTTP request is sent to the target website.
9. The backend processes the response.
10. The result is cached where applicable.
11. A JSON response is returned to the frontend.
12. The frontend displays the website health report.

---

# 4. API Documentation

The application exposes the following endpoints.

## 4.1 GET /status

**Purpose:** Checks the health and availability of a supplied website URL and returns structured JSON information.

**Public Endpoint:**

```text
https://difficulty-emissions-tuner-vessel.trycloudflare.com/status
```

**Request:**

```http
GET /status?url=https://example.com
```

**Example Response:**

```json
{
  "url": "https://example.com",
  "reachable": true,
  "statusCode": 200,
  "responseTimeMs": 80,
  "finalUrl": "https://example.com/",
  "server": "cloudflare",
  "checkedAt": "2026-12-20T01:37:12.929291117+00:00",
  "cached": false
}
```

**Response Fields:**

| Field | Description |
|---|---|
| url | Submitted website URL |
| reachable | Indicates whether an HTTP response was received |
| statusCode | Target website HTTP status |
| responseTimeMs | Time taken to receive the response |
| finalUrl | Final URL after redirect handling |
| server | Server header, when available |
| checkedAt | Timestamp of the check |
| cached | Indicates whether the result came from cache |
| reason | Explanation when the website cannot be reached |

**Note:** The SiteGuard API's HTTP response status and the target website's HTTP status are different. For example, SiteGuard can return HTTP 200 while reporting a target website status of 404.

## 4.2 GET /health

**Purpose:** Checks whether the SiteGuard backend service is running.

**Public Endpoint:**

```text
https://difficulty-emissions-tuner-vessel.trycloudflare.com/health
```

**Expected Response:**

```json
{
  "status": "ok"
}
```

## 4.3 GET /check

**Purpose:** Performs a website health check and returns the result in the CheckResponse format used by the frontend.

**Request:**

```http
GET /check?url=https://example.com
```

**Response Fields:**

| Field | Description |
|---|---|
| received_url | Submitted URL |
| final_url | Final URL after redirects |
| reachable | Website reachability |
| status_code | Target website HTTP status |
| server | Server information |
| response_time_ms | Response time |
| reason | Explanation of an unsuccessful check |
| cached | Cache status |
| timestamp_utc | Check timestamp |

## 4.4 POST /analyze

**Purpose:** Accepts a website-check result and provides AI-powered analysis and recommendations.

**Request:**

```http
POST /analyze
Content-Type: application/json
```

**Request Body:**

```json
{
  "check": {
    "received_url": "https://example.com",
    "final_url": "https://example.com/",
    "reachable": true,
    "status_code": 200,
    "server": "cloudflare",
    "response_time_ms": 80,
    "reason": null,
    "cached": false,
    "timestamp_utc": "2026-12-20T01:37:12Z"
  }
}
```

**Expected Result:** The endpoint processes the supplied website-check information and returns an AI-generated explanation and recommendations.

---

# 5. Security and Reliability Mechanisms

## 5.1 URL Validation

The backend validates submitted URLs before making external requests.

Validation includes:

- Empty URL checks.
- Maximum URL length validation.
- URL parsing.
- HTTP and HTTPS scheme validation.
- Rejection of URLs containing credentials.
- Rejection of localhost addresses.
- Rejection of private and restricted IP addresses.

## 5.2 SSRF Protection

Server-Side Request Forgery (SSRF) occurs when an application is manipulated into making requests to internal or restricted network resources.

SiteGuard implements protections including:

- Private IP address detection.
- Localhost blocking.
- DNS resolution checks.
- Validation of resolved IP addresses.
- Revalidation of redirect destinations.
- Restricting requests to HTTP and HTTPS URLs.

## 5.3 Timeout Handling

The backend uses a five-second request timeout.

This prevents requests from waiting indefinitely for an unresponsive target website.

For the `/status` endpoint, a timeout is reported using HTTP 504 with a `TIMEOUT` error code.

## 5.4 Redirect Handling

- Automatic redirect handling is disabled.
- Redirect destinations are checked manually.
- A maximum of three redirects is permitted.
- Each redirect destination undergoes URL and network validation.

## 5.5 Concurrency Control

A Tokio semaphore limits simultaneous website-check operations to 20.

This helps control resource usage when multiple requests arrive concurrently.

## 5.6 Caching

The application uses Moka asynchronous caching.

- Cache duration: 60 seconds.
- Repeated requests can reuse previously calculated results.
- Cached responses are identified using the `cached` field.
- Cache expiry allows a fresh website check after the configured duration.

## 5.7 Rate Limiting

The application uses separate rate-limiting mechanisms for `/status` and `/check`.

| Endpoint | Initial Capacity | Refill Rate | Scope |
|---|---:|---:|---|
| `/status` | 30 tokens | 0.5 tokens/second | Per client IP |
| `/check` | 30 tokens | 2 tokens/second | Shared global bucket |

When the `/status` request limit is exceeded, the API returns HTTP 429 with the `RATE_LIMITED` error code.

---

# 6. Acceptance Testing and Proof of Execution

The following tests verify the API's functionality, security, performance, caching, and reliability.

**Testing Base URL:**

```text
https://difficulty-emissions-tuner-vessel.trycloudflare.com
```

All commands below use the local backend. Replace `http://127.0.0.1:3000` with the public base URL when testing the deployed endpoint.

**Important:** Paste actual terminal outputs and screenshots below each test. Do not replace actual results with expected results.

## Test Case 01 – Successful Website Check

**Objective:** Verify that the API can successfully check an accessible website.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com"
```

**Expected Result:**

- API returns HTTP 200.
- `reachable` is `true`.
- `statusCode` reports the target website's HTTP status.
- Response time is returned.
- Final URL is displayed.

**Actual Output:**

HTTP/1.1 200 OK
content-type: application/json
content-length: 205
date: Sun, 20 Dec 2026 02:22:34 GMT

{"url":"https://example.com","reachable":true,"statusCode":200,"responseTimeMs":117,"finalUrl":"https://example.com/","server":"cloudflare","checkedAt":"2026-12-20T02:22:34.617846710+00:00","cached":false}

**Screenshot:**


<img width="952" height="161" alt="image" src="https://github.com/user-attachments/assets/908547c5-ac57-4783-9ec5-5d5e0e2f8b19" />


## Test Case 02 – Non-Existent Page

**Objective:** Verify that the API correctly reports a website page that does not exist.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com%2Fno-such-page"
```

**Expected Result:**

- SiteGuard API returns HTTP 200.
- `reachable` is `true` if the target responds.
- `statusCode` reports the target website's HTTP 404 response.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com%2Fno-such-page"
HTTP/1.1 200 OK
content-type: application/json
content-length: 229
date: Sun, 20 Dec 2026 02:23:52 GMT

{"url":"https://example.com/no-such-page","reachable":true,"statusCode":404,"responseTimeMs":61,"finalUrl":"https://example.com/no-such-page","server":"cloudflare","checkedAt":"2026-12-20T02:23:52.647009629+00:00","cached":false}laxya@404NoLimits:~$

**Screenshot:**

<img width="953" height="143" alt="image" src="https://github.com/user-attachments/assets/036e701c-ed99-4fc6-9c02-4ada7f91fcc8" />


## Test Case 03 – Plain HTTP Website

**Objective:** Verify that the API supports a website using HTTP instead of HTTPS.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2Fneverssl.com"
```

**Expected Result:**

- The API accepts a valid HTTP URL.
- The target website is checked.
- The actual target HTTP status is reported.
- The response includes reachability and timing information.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2Fneverssl.com"
HTTP/1.1 200 OK
content-type: application/json
content-length: 200
date: Sun, 20 Dec 2026 02:24:55 GMT

{"url":"http://neverssl.com","reachable":true,"statusCode":403,"responseTimeMs":523,"finalUrl":"http://neverssl.com/","server":"nginx","checkedAt":"2026-12-20T02:24:55.816374673+00:00","cached":false}

**Screenshot:**

<img width="950" height="124" alt="image" src="https://github.com/user-attachments/assets/f0e356a4-e405-4ba9-8978-6bcd623895df" />


## Test Case 04 – Private IP Address Blocking

**Objective:** Verify that requests to private IP addresses are blocked.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2F10.0.0.1"
```

**Expected Result:**

- API returns HTTP 400.
- Error code: `BLOCKED_TARGET`.
- No request is made to the restricted target.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2F10.0.0.1"
HTTP/1.1 400 Bad Request
content-type: application/json
content-length: 85
date: Sun, 20 Dec 2026 02:25:59 GMT

{"error":"BLOCKED_TARGET","message":"Private and loopback addresses are not allowed"}

**Screenshot:**

<img width="957" height="104" alt="image" src="https://github.com/user-attachments/assets/58dec92b-e6f5-423f-81e9-c9c6caec5e36" />


## Test Case 05 – Localhost Blocking

**Objective:** Verify that localhost URLs are rejected.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2Flocalhost%3A3000"
```

**Expected Result:**

- API returns HTTP 400.
- Error code: `BLOCKED_TARGET`.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2Flocalhost%3A3000"
HTTP/1.1 400 Bad Request
content-type: application/json
content-length: 85
date: Sun, 20 Dec 2026 02:27:15 GMT

{"error":"BLOCKED_TARGET","message":"Private and loopback addresses are not allowed"}l

**Screenshot:**

<img width="893" height="111" alt="image" src="https://github.com/user-attachments/assets/48385d07-eb37-4977-849c-e8143a195470" />


## Test Case 06 – Cloud Metadata Address Blocking

**Objective:** Verify that requests to the cloud metadata IP address are blocked.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2F169.254.169.254"
```

**Expected Result:**

- API returns HTTP 400.
- Error code: `BLOCKED_TARGET`.
- The restricted metadata address is not accessed.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2F169.254.169.254"
HTTP/1.1 400 Bad Request
content-type: application/json
content-length: 85
date: Sun, 20 Dec 2026 02:28:07 GMT

{"error":"BLOCKED_TARGET","message":"Private and loopback addresses are not allowed"}

**Screenshot:**

<img width="807" height="112" alt="image" src="https://github.com/user-attachments/assets/a5b750cb-2168-44aa-a91a-f3e40ca03555" />


## Test Case 07 – DNS Resolution to a Private Address

**Objective:** Verify that DNS-resolved private IP addresses are also blocked.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2Flocaltest.me%3A3000"
```

**Expected Result:**

- The hostname is resolved.
- Its private or loopback destination is detected.
- API returns HTTP 400.
- Error code: `BLOCKED_TARGET`.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=http%3A%2F%2Flocaltest.me%3A3000"
HTTP/1.1 400 Bad Request
content-type: application/json
content-length: 85
date: Sun, 20 Dec 2026 02:29:16 GMT

{"error":"BLOCKED_TARGET","message":"Private and loopback addresses are not allowed"}

**Screenshot:**

<img width="812" height="104" alt="image" src="https://github.com/user-attachments/assets/f1f44a02-1b71-43ad-8ba4-7a08344e39c7" />


## Test Case 08 – Request Timeout

**Objective:** Verify that the API handles slow or unresponsive websites.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=https%3A%2F%2Fhttpbin.org%2Fdelay%2F10"
```

**Expected Result:**

- The request does not wait indefinitely.
- API returns HTTP 504.
- Error code: `TIMEOUT`.
- Timeout occurs within the configured five-second limit, allowing for processing overhead.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=https%3A%2F%2Fhttpbin.org%2Fdelay%2F10"
HTTP/1.1 504 Gateway Timeout
content-type: application/json
content-length: 60
date: Sun, 20 Dec 2026 02:30:20 GMT

{"error":"TIMEOUT","message":"No response within 5 seconds"}

**Screenshot:**

<img width="954" height="98" alt="image" src="https://github.com/user-attachments/assets/906b9684-e7c3-4310-9bea-17380c47f7bd" />


## Test Case 09 – Invalid URL

**Objective:** Verify that the API rejects URLs without a valid HTTP or HTTPS scheme.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=example.com"
```

**Expected Result:**

- API returns HTTP 400.
- Error code: `INVALID_URL`.
- No website request is performed.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=example.com"
HTTP/1.1 400 Bad Request
content-type: application/json
content-length: 73
date: Sun, 20 Dec 2026 02:31:11 GMT

{"error":"INVALID_URL","message":"Only http and https URLs are accepted"}

**Screenshot:**

<img width="790" height="101" alt="image" src="https://github.com/user-attachments/assets/b3f0e7b4-4515-4da6-b152-978ad2b1119c" />


## Test Case 10 – Redirect Handling

**Objective:** Verify that the API follows valid redirects and reports the final destination.

**Command:**

```bash
curl -i "http://127.0.0.1:3000/status?url=https%3A%2F%2Fhttpbin.org%2Fredirect%2F3"
```

**Expected Result:**

- API follows valid redirects.
- Redirect destinations are validated.
- The final URL is returned.
- A successful final response is reported.

**Actual Output:**

laxya@404NoLimits:~$ curl -i "http://127.0.0.1:3000/status?url=https%3A%2F%2Fhttpbin.org%2Fredirect%2F3"
HTTP/1.1 200 OK
content-type: application/json
content-length: 212
date: Sun, 20 Dec 2026 02:32:08 GMT

{"url":"https://httpbin.org/redirect/3","reachable":true,"statusCode":200,"responseTimeMs":4044,"finalUrl":"https://httpbin.org/get","server":null,"checkedAt":"2026-12-20T02:32:08.271579705+00:00","cached":false}

**Screenshot:**

<img width="952" height="128" alt="image" src="https://github.com/user-attachments/assets/21fae863-af0f-442b-a475-7c37029ce5d1" />


## Test Case 11 – Concurrent Requests

**Objective:** Verify that the backend can process multiple simultaneous website-check requests.

**Command:**

```bash
seq 1 20 | xargs -P 20 -I {} sh -c 'curl -s -o /dev/null -w "Request {}: HTTP %{http_code}\n" "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com"'
```

**Expected Result:**

- All 20 requests are processed.
- Requests are managed using the concurrency limit.
- No unexpected server errors occur.

**Actual Output:**

laxya@404NoLimits:~$ seq 1 20 | xargs -P 20 -I {} sh -c 'curl -s -o /dev/null -w "Request {}: HTTP %{http_code}\n" "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com"'
Request 3: HTTP 200
Request 4: HTTP 200
Request 14: HTTP 200
Request 2: HTTP 200
Request 1: HTTP 200
Request 8: HTTP 200
Request 5: HTTP 200
Request 7: HTTP 200
Request 11: HTTP 200
Request 9: HTTP 200
Request 12: HTTP 200
Request 6: HTTP 200
Request 13: HTTP 200
Request 15: HTTP 200
Request 10: HTTP 200
Request 17: HTTP 200
Request 16: HTTP 200
Request 18: HTTP 200
Request 19: HTTP 200
Request 20: HTTP 200

**Screenshot:**

<img width="950" height="329" alt="image" src="https://github.com/user-attachments/assets/1701cf0b-471e-4b79-9cd4-1f2fae574f17" />


## Test Case 12 – Cache Verification

**Objective:** Verify that repeated requests use the cached result within the configured cache duration.

**First Request:**

```bash
curl -s "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com"
```

**Second Request:**

```bash
curl -s "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com"
```

**Expected Result:**

- First request should normally return `"cached": false`.
- Second request within 60 seconds should return `"cached": true`.
- The cached result should retain the original check information.

**First Request Output:**

{"url":"https://example.com","reachable":true,"statusCode":200,"responseTimeMs":50,"finalUrl":"https://example.com/","server":"cloudflare","checkedAt":"2026-12-20T02:34:49.486126077+00:00","cached":false}

**Second Request Output:**

{"url":"https://example.com","reachable":true,"statusCode":200,"responseTimeMs":50,"finalUrl":"https://example.com/","server":"cloudflare","checkedAt":"2026-12-20T02:34:49.486126077+00:00","cached":true}

**Screenshot:**

<img width="959" height="78" alt="image" src="https://github.com/user-attachments/assets/36504603-8b95-4e12-89b9-4e3c55a5f31d" />


## Test Case 13 – Rate Limiting

**Objective:** Verify that the `/status` endpoint restricts excessive requests from the same client IP.

**Command:**

```bash
seq 1 35 | xargs -P 35 -I {} sh -c 'curl -s -o /dev/null -w "%{http_code}\n" "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com"' | sort | uniq -c
```

**Expected Result:**

- The initial bucket capacity is 30 requests.
- Requests beyond the available token capacity are rate-limited.
- Rate-limited requests return HTTP 429.
- The rate limiter replenishes tokens over time.

**Actual Output:**
laxya@404NoLimits:~$ seq 1 35 | xargs -P 35 -I {} sh -c 'curl -s -o /dev/null -w "%{http_code}\n" "http://127.0.0.1:3000/status?url=https%3A%2F%2Fexample.com"' | sort | uniq -c
     30 200
      5 429

**Screenshot:**

<img width="927" height="59" alt="image" src="https://github.com/user-attachments/assets/39abb23a-de6d-4dd7-a432-5724df8bedfa" />


---

# 7. Frontend Demonstration

The SiteGuard frontend provides an interactive dashboard for testing website availability and understanding the returned results.

## 7.1 Dashboard Features

- Website URL input.
- Website health checking.
- Reachability status.
- HTTP status display.
- Response-time measurement.
- Server information.
- Cache status.
- AI-generated analysis.
- Rate-limiting demonstration.
- Backend health indicator.

## 7.2 Dashboard Proof

**Main Dashboard**


<img width="947" height="470" alt="image" src="https://github.com/user-attachments/assets/9f52189a-db6d-4510-9c5f-077022e2e6bf" />


**Successful Website Check**

<img width="959" height="467" alt="image" src="https://github.com/user-attachments/assets/a78be44e-2f21-4fdd-bee5-33cfcf47548b" />



<img width="806" height="360" alt="image" src="https://github.com/user-attachments/assets/9d386eee-32cf-41b1-9a65-49a8df5cacba" />



<img width="545" height="398" alt="image" src="https://github.com/user-attachments/assets/6f9f4c20-7e25-4ff4-a68c-7b25c2198ce7" />




**Unreachable Website**

<img width="950" height="447" alt="image" src="https://github.com/user-attachments/assets/4970943b-3772-42de-96fe-d5526eb0e811" />


<img width="956" height="428" alt="image" src="https://github.com/user-attachments/assets/2e6853f4-f110-45fa-a28e-b07cc6b3fbcb" />


<img width="524" height="391" alt="image" src="https://github.com/user-attachments/assets/2ed1a33e-3189-40df-abfc-daac2e4cb1a7" />


**AI-Powered Analysis**


**Unreachable Website**


<img width="795" height="347" alt="image" src="https://github.com/user-attachments/assets/0292614f-988b-456f-ac1a-0a38fc006353" />



**Successful Website Check**


<img width="952" height="358" alt="image" src="https://github.com/user-attachments/assets/ee922ad7-b907-4261-8241-8e4cfe2fb734" />



<img width="800" height="338" alt="image" src="https://github.com/user-attachments/assets/086dd592-3330-46c4-9a27-e9a7a4aeaea9" />


**Rate-Limiting Demonstration**

<img width="635" height="403" alt="image" src="https://github.com/user-attachments/assets/74992b49-3f02-42d2-88f1-29587638ec07" />


## 7.3 Demonstration Video

**Video Link:** https://drive.google.com/drive/folders/14ddTaW9OMRO5kLa0cqH1sMisdctkgEgc?usp=drive_link

The demonstration covers:

1. Opening the SiteGuard dashboard.
2. Checking an accessible website.
3. Checking an unreachable website.
4. Viewing AI-generated analysis.
5. Demonstrating concurrent requests and rate limiting.
6. Showing the website health report and cache behaviour.

---

# 8. Public Deployment

**Public Application URL:**

https://resolve-honolulu-dialogue-maintaining.trycloudflare.com/

**Health Endpoint:**

https://resolve-honolulu-dialogue-maintaining.trycloudflare.com/health

**Status Endpoint:**

https://resolve-honolulu-dialogue-maintaining.trycloudflare.com/status?url=https%3A%2F%2Fexample.com

**Deployment Note:** The application is exposed through a Cloudflare Quick Tunnel. This is a temporary public URL and may change when the tunnel is restarted.

---

# 9. Repository Structure

```text
website-health-checker/
│
├── src/
│   └── main.rs
│
├── static/
│   └── index.html
│
├── Cargo.toml
├── Cargo.lock
├── README.md
└── .gitignore
```

---

# 10. Running the Project Locally

## Prerequisites

- Rust toolchain.
- Cargo.
- Internet connection.
- Git.

## Step 1 – Clone the Repository

```bash
git clone https://github.com/NLAXMIPRIYA/website-health-checker.git
cd website-health-checker
```

## Step 2 – Run the Backend

```bash
cargo run
```

## Step 3 – Open the Application

Open the following address in a browser:

```text
http://127.0.0.1:3000
```

## Step 4 – Verify Backend Health

```bash
curl http://127.0.0.1:3000/health
```

**Expected Response:**

```json
{
  "status": "ok"
}
```

---

# 11. Project Outcomes

The SiteGuard project demonstrates the development of an asynchronous HTTP API using Rust and Axum.

The implementation combines website availability checking, HTTP response inspection, URL validation, SSRF protection, timeout handling, redirect validation, caching, concurrency control, and rate limiting.

The frontend provides an interface for interacting with the API, while the AI-powered analysis endpoint helps interpret collected website health information.

The acceptance tests and demonstration evidence document the behaviour of the application under normal, invalid, restricted, slow, and concurrent request conditions.




**Project:** SiteGuard – Website Health Checker and AI-Powered Analysis

**Team Members:** Bharathy M and Laxmi Priya N

**Submission:** Backend Intern Project

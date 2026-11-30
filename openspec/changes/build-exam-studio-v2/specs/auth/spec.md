# Spec Delta

## Purpose

Lets a person create an account, sign in and out with email and password, and defines which parts of the API an anonymous visitor may read.

## ADDED Requirements

### Requirement: Register with email and password
The system SHALL create an account from a unique email (trimmed, case-insensitive) and a password of 8 to 128 characters, defaulting `display_name` to the part of the email before `@`, and SHALL respond 201 with the user and a token while setting the auth cookie.

#### Scenario: Successful registration
- **WHEN** an anonymous client posts `{email:"An@Example.com", password:"secret123"}` to `/api/auth/register`
- **THEN** the response is 201 with `user.email = "an@example.com"`, `user.display_name = "An"`, a non-empty `token`, and a `Set-Cookie: exam_studio_token=…; HttpOnly; SameSite=Lax; Path=/` header

#### Scenario: Duplicate email
- **WHEN** a registration uses an email that already exists in any letter case
- **THEN** the response is 409 with `error.code = "conflict"` and message "Email này đã được đăng ký."

#### Scenario: Password too short
- **WHEN** the password has fewer than 8 characters
- **THEN** the response is 400 with `error.code = "validation_error"` and message "Mật khẩu phải có từ 8 đến 128 ký tự."

### Requirement: Login and logout
The system SHALL authenticate `{email, password}` against the stored Argon2id hash, return the same payload as registration on success, reject bad credentials with 401, and SHALL clear the cookie on logout.

#### Scenario: Successful login
- **WHEN** a client posts valid credentials to `/api/auth/login`
- **THEN** the response is 200 with `user`, `token` and the auth cookie

#### Scenario: Wrong password
- **WHEN** the password does not match
- **THEN** the response is 401 with `error.code = "unauthorized"` and message "Email hoặc mật khẩu không đúng."

#### Scenario: Logout
- **WHEN** a client posts to `/api/auth/logout`
- **THEN** the response is 204 with `Set-Cookie` expiring `exam_studio_token` (`Max-Age=0`) and a following `GET /api/auth/me` with cookies only is 401

### Requirement: Token acceptance and precedence
The system SHALL accept the JWT from `Authorization: Bearer <token>` first and from the `exam_studio_token` cookie otherwise, SHALL expire tokens 7 days after issue, and SHALL treat an invalid or expired token as anonymous on anonymous-allowed routes and as 401 elsewhere.

#### Scenario: Bearer header wins over cookie
- **WHEN** a request carries a valid Bearer token for user A and a cookie for user B
- **THEN** `GET /api/auth/me` returns user A

#### Scenario: Expired token on a protected route
- **WHEN** a request to `GET /api/subjects` carries a token whose `exp` is in the past
- **THEN** the response is 401 with `error.code = "unauthorized"`

#### Scenario: Deleted user token
- **WHEN** a token's `sub` no longer exists in `users`
- **THEN** protected routes respond 401

### Requirement: Guest access boundary
The system SHALL allow anonymous callers only on `GET /api/health`, `POST /api/auth/*` and `GET /api/library/*`; every other route SHALL respond 401 without a valid token.

#### Scenario: Anonymous reads the library
- **WHEN** an anonymous client calls `GET /api/library/templates`
- **THEN** the response is 200

#### Scenario: Anonymous touches personal data
- **WHEN** an anonymous client calls `GET /api/banks` or `POST /api/sessions`
- **THEN** the response is 401 with `error.code = "unauthorized"`

### Requirement: Auth rate limiting
The system SHALL allow at most 10 requests per 60 seconds per client IP to `POST /api/auth/login` and `POST /api/auth/register`, responding 429 with a `Retry-After` header beyond that.

#### Scenario: Eleventh login attempt in a minute
- **WHEN** a client IP sends an 11th login request within 60 seconds
- **THEN** the response is 429 with `error.code = "rate_limited"` and a `Retry-After` header of at least 1 second

### Requirement: Login and register screens
The frontend SHALL provide `/login` and `/register` pages using the design system (centered form, large rounded inputs, one primary button), SHALL show API error messages inline, and SHALL redirect to the `next` query parameter or `/exams` after success.

#### Scenario: Protected page while signed out
- **WHEN** a signed-out visitor opens `/history`
- **THEN** they are redirected to `/login?next=/history` and, after signing in, land on `/history`

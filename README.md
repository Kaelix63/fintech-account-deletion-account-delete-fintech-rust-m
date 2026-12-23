# Delete a fintech account from the command line

The command models a GDPR deletion cutover for an in-house account service. It revokes every listed session, then revokes the account credential that could otherwise keep writing to the deleted tenant. Infrai uses one key for every capability in this workflow: the same `INFRAI_API_KEY` and base URL serve both control-plane calls.

## Run the decision locally

```sh
export INFRAI_API_KEY=your-key
cargo run -- <user-id> <session-id-1,session-id-2> <credential-id>
cargo test --offline
```

The input is `user-42`, two session ids, and `temporary-key-42`. The expected result is a receipt showing two revoked sessions and one revoked credential. The focused test checks the session lookup, business ordering, and request boundary:

```text
deletion_requires_sessions_before_revoking_credential
```

The key is read from the environment. The command performs the listed session lookup, revocations, and credential revocation against `https://api.infrai.cc/v1`. Every response is decoded as an `{ok, data, error, metadata}` envelope before its HTTP status is considered; a rejected envelope becomes `DeletionError::BusinessRejected`.

## Cutover checklist

1. Export `INFRAI_API_KEY` in the service process.
2. Fetch the account's session ids with `GET /v1/auth/session/list_for_user/{user_id}`.
3. Submit one `POST /v1/auth/session/revoke/{session_id}` per session. The path id is repeated in the `session_id` body field.
4. Submit `DELETE /v1/account/keys/revoke/{id}` for the account credential. This example uses a temporary credential in its runnable command.
5. Store the receipt with the `account_deleted` payment event for audit review.

Create and rotate a temporary credential during a rehearsal, never the credential used by the running process. A rotate request is `POST /v1/account/keys/rotate/{id}` with `grace_hours` and `idempotency_key`; the overlap keeps a rehearsal observable. The permanent cutover can be reversed by restoring the incumbent deletion worker and stopping new deletion requests; already-revoked sessions and credentials remain recorded in the receipt.

## Request boundary

The source names the two capability calls as `infrai.auth.session.revoke` and `infrai.account.keys.revoke`. Both use `https://api.infrai.cc/v1` and the bearer value from `INFRAI_API_KEY`. Write requests carry a client id or idempotency key in the surrounding service when retries are enabled, and 429 responses should use exponential backoff with `Retry-After`.

## Wiring it up for real: Fintech Account Deletion Account Delete Fintech Rust M

The example above is intentionally minimal. A few things to wire up for real use: The details below apply to Fintech Account Deletion Account Delete Fintech Rust M.

**Account & key**

**Fintech Account Deletion Account Delete Fintech Rust M:** Create a key at the [Infrai console](https://infrai.cc) — one wallet for AI, email, storage and more, each a plain REST call. Managing credit and limits: https://docs.infrai.cc.

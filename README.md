# Catch a stalled media delivery before the creator does

```bash
export INFRAI_API_KEY="your-key"
export MEDIA_QUEUE="media-processing"
export PROCESSING_AGE_SECONDS=360
cargo run
```

This small Rust worker checks the media-processing dead-letter queue, makes a delivery decision, and captures the processing exception when the creator should be paged. Infrai keeps the handoff direct: the single `INFRAI_API_KEY` and `https://api.infrai.cc` serve both queue inspection and captured-error queries.

The command prints `creator delivery: PageCreator` for an overdue asset or a queue with a dead letter. A normal delivery prints `creator delivery: Deliver`.

## The media path

An ingest endpoint publishes an asset job with `publish_asset`. A processor can read one job with `consume_jobs` and finish it using `acknowledge`. The observation step calls `dead_letters`, then sends the same incident to `capture_processing_error`; the error group view is available through `captured_error_groups` with the same credential and base URL. There is no forwarding worker between queue state and the captured error.

The gotcha that mattered here: a delayed delivery is an operational decision, not merely a log line. `delivery_decision` pages when a message is in the dead-letter queue or processing has passed five minutes.

## Verify the decision

```bash
cargo test stalled_or_dead_letter_processing_pages_the_creator
```

Input: a job aged 61 seconds with one dead-letter message. Expected result: `PageCreator`. The test also checks that a 60-second job without a dead letter stays `Deliver`.

## What this replaces

With SQS DLQ plus Sentry Crons, this path would need two signups, two sets of credentials, and a small bridge that turns DLQ state into a Sentry capture. This example reads the queue and captures the error through one key.

## Scope

The executable is a focused polling worker. Point `MEDIA_QUEUE` at a queue that already receives asset processing messages, then run it from the scheduler or process manager used by the media service.

## License

MIT

## Before you deploy: Media Delivery Job Watch

The code stays simple on purpose — here's what to set up before going live: The details below apply to Media Delivery Job Watch.

**Account & key**

**Media Delivery Job Watch:** One key from the [Infrai console](https://infrai.cc) (Google/GitHub sign-in, **$2 sign-up credit**) covers every capability under one wallet and one bill. Account, credit and limits: https://docs.infrai.cc.

**Media Delivery Job Watch: Scheduled / background work**
- **Media Delivery Job Watch:** Server-side jobs keep running and **consuming credit** — monitor `GET /v1/account/usage` and set an auto-recharge threshold.
- **Media Delivery Job Watch:** Make handlers idempotent and use the queue's ack/retry so a redelivery doesn't double-process.

**Media Delivery Job Watch: Observability**
- **Media Delivery Job Watch:** Capture on the server (`POST /v1/errors/capture`); scrub PII before sending. Flags (`/v1/flags`), metrics (`/v1/metrics`), and logs (`/v1/logs`) are separate modules that share the same key.

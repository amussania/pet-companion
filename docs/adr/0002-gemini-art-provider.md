# ADR 0002: Gemini Nano Banana 3 as the art generator, and pet photos leaving India for it

Date: 2026-12-22 · Milestone: M3 · Status: proposed (Hermes reviews, AV approves; the transfer abroad needs AV's privacy lawyer)

## Context

F-03 paints a pet from the owner's photo. CLAUDE.md section 3 puts AI providers behind traits
(`ArtGenerator`) so they can be swapped. On 2026-12-21 AV chose Google Gemini Nano Banana 3
(`gemini-nano-banana-3`) at 1K output as the provider, with the API key read only from the
`GEMINI_API_KEY` environment variable (later filled from AWS Secrets Manager), and AV holding the
Google account and billing (docs/OPEN_QUESTIONS.md, 2026-12-21, art provider).

The QC brief's privacy checklist (section 7) says personal data is stored in India (`ap-south-1`)
and any transfer abroad is documented in an ADR. A pet photo is usually not about a person, but it
can show people, a home, a face in a mirror or a location. Sending it to the Gemini API sends it to
Google's processing outside India. That is a transfer abroad, so it is written down here.

## Decision

1. `pet_studio::ports::ArtGenerator` is the only way the studio paints. The real adapter is
   `pet_studio::gemini::GeminiArtGenerator`, calling `generateContent` on
   `generativelanguage.googleapis.com/v1beta` for `gemini-nano-banana-3`, with `imageSize` `1K` and
   a square aspect ratio.
2. The key is read once in `pet-api`'s `main` through `GeminiApiKey::from_env`. A missing or empty
   key stops the service with a message that names the variable, never a value. The key type has
   no `Clone`, `Display` or `Serialize`, its `Debug` is redacted, and it travels only in the
   `x-goog-api-key` header marked sensitive, never in a URL, log line or error.
3. What leaves India per painting: the one photo the owner chose, the earlier painting for a tweak
   repaint, and a fixed prompt built only from fixed choices (species, size, template ids, tweak
   phrases). No name, email, account id, pet name, mode or free text is sent.
4. Photos stay stored in India (S3 in `ap-south-1`, private, signed links only). Google is only a
   processor for the request.
5. Tests use `pet_studio::testing::FakeArtGenerator`. No test reads `GEMINI_API_KEY`, builds the
   real adapter against the network, or calls Gemini (`backend/crates/api/tests/m3_gemini_key_hygiene.rs`).

## Open for AV and the privacy lawyer

- Whether the photo consent notice (copy `studio.photos.privacy.*`) must say that the painting is
  made by a provider outside India, and in what words. The current copy says who sees the photos
  (only the owner, and an artist for a likeness check) and that they are never made public; it does
  not yet name the AI provider or the transfer.
- Google's data terms for the paid Gemini API (whether inputs are kept or used for training, and
  for how long) need checking against AV's account settings before launch.
- A per-job cap on input tokens and thinking (open item (d) from 2026-12-21) is not set; the
  adapter sends one photo and at most one reference painting.

## Consequences

- Swapping providers means one new adapter behind the same trait; nothing else changes.
- The adapter has never run against the live API (no key on the build machine, by design). The
  wire format follows Google's API reference; the first staging run with AV's key should confirm it.
- Staging tasks have no NAT gateway, so the adapter cannot reach Google from staging until egress
  is added (open question 2026-12-22). No job reaches it until the SQS adapter exists anyway.
- Dependency added: `reqwest` 0.12 (MIT/Apache-2.0) with rustls and the ring provider, the same TLS
  stack sqlx already uses.

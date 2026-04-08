# Adapter Rules

## Local Operating Rules
- Keep provider-specific SDK usage inside `packages/adapters`.
- Export thin, capability-aware ports before widening any concrete adapter surface.
- Every concrete adapter added here must have a fake or local-development counterpart.
- Adapter changes must add or update contract coverage.
- If a provider forces a product-shaping constraint, document it in `DECISIONS.md` before letting it leak outward.

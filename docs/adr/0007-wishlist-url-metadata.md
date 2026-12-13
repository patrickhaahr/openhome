# Wishlist URL metadata is a preview before an addition

Axum provides destination-explicit, non-persistent product URL suggestions to
Dashboard and MCP. The caller reviews or corrects the suggestions, then uses the
existing addition receipt contract. Keeping extraction separate from writes
preserves manual entry on failures and avoids changing retry identity when a
product page changes. MCP forwards the operation without extracting metadata.

The metadata fetcher checks and pins all resolved public addresses for each hop,
disables proxies and automatic redirects, and bounds time, redirects and HTML
bytes. Scraper parses inert HTML without running page scripts or using
credentials.

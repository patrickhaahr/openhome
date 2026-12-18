# Reading lists

Prove that a Household User can resume a mixed-series reading list and that background updates work with the Dashboard closed.

## Sub-features

- Catalog search, edition selection, covers, spoiler disclosure and local corrections
- Library progress, corrections, status and format filters
- Ordered membership and next unread issue
- Goodreads CSV import, Metron lookup and the CMRO link
- Per-owner AniList and Hardcover opt-in, reconciliation and disconnect

## How to get to it (user POV)

Open **Lists**, select **Read** and choose a Household User. Use **New list** and **Add a title**. Select **Services** to import. [Verify the member](integrations.md) to connect.

## Driving it with verify-openhome

1. Run `doctor.sh` and look up the synthetic owner IDs with `mcp.sh call household_users '{}'`.
2. Call `create_reading_list` with `owner_id`, `name` and `request_id`. Call `add_reading_entry` twice with distinct request IDs, the same owner and list IDs, format `comic`, unit `issue`, series title, numeric year and string issue label. Use Avengers (2012) #40 followed by New Avengers (2013) #29.
3. Open `/lists?tab=read`. Choose the list, tap **Mark read**, reopen it and capture **Next up**. GET `/api/household-users/{owner_id}/reading` for both readers. Check the first list's `next_id` and the other reader's unchanged library.
4. Enable a provisioned synthetic account under **Settings → Integrations**. Close the preview tab. Read the loopback URL printed after `Reading fixture` in the run's stack log. GET `/fixture/{owner_id}` there. Use `update_reading_progress` on an imported entry and check the fixture's `pages` or `chapter` and `writes`. PUT a different value to the same fixture path, such as `{"chapter":8}`. Read the library again after the next poll.
5. Disconnect, edit both sides, then reconnect. Review the conflict in **Settings → Integrations**. Choose a value, confirm convergence on both sides and check that another poll leaves the write count unchanged.

6. On an empty library, call `search_reading_catalog` with `provider=hardcover` and `query=Glass`. Inspect `reading_catalog_details` for book `55`, edition `552`. Verify 352 pages and the paperback ISBN. Select edition `551` for 320 pages.
7. Save a choice using `apply_reading_result` with the same IDs, owner, unique request ID, status and progress. Repeat the request and verify replay. Query `reading_library` with status `reading`. Send an updated progress value with entry ID and revision. Complete the work and inspect both MCP text and structured results against the API.
8. Search AniList for `Moonlight` and compare the manga and light novel. Apply the light novel before enabling sync, then inspect the fixture's `volumes` and `novel`. Use the Dashboard grid to check the cover, open the detail sheet, verify the synopsis starts collapsed and try a local correction. Confirm automatic covers for the manually added comic issues.
9. Search Watchlist movies for `Godfather` and series for `Frieren` through `search_watchlist_titles` and the Watch tab. Check TMDB IDs, kind and metadata on read-back.
10. On a linked page-tracked book, call `reading_chapters` with owner and entry IDs. Call `set_reading_chapter` with these IDs, its revision, chapter 1 and completed true. Repeat the request and verify the revision stays fixed. Use the new revision to check 3. Confirm only 1 and 3 are complete, 2 is next and the fixture write count is unchanged. Pull a page edit from the fixture and read the marks again.
11. In the Dashboard detail sheet, uncheck 3. Reload and verify only 1 remains. Try the old revision to recheck 3 and verify a conflict. Try the same entry under a different owner and verify read and write both fail. Check the original reader's marks again.

## Gotchas

Use only this run's loopback fixture. The preview polls every few seconds and never needs provider credentials. The fixture's Hardcover status codes are 1, 2 and 3. AniList uses PLANNING, CURRENT and COMPLETED. A completed custom list sends no series completion.

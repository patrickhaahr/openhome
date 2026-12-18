# Reading connections

Every Household User has a library. A reading list orders entries from that library.
Finishing a list does not change the status of any other entry. Only the linked
work itself can send completion to its provider.

| Service | Capability | Requirement |
| --- | --- | --- |
| AniList | Catalog search and two-way manga chapter and light novel volume progress and status | Tracker permission and an authorized user token |
| Hardcover | Edition and ISBN search and two-way book page progress and status | A personal token for the account |
| Goodreads | Import a library export | CSV file |
| Metron | Search comic issues and load credits and artwork | Personal or administrator-provisioned token |
| [Complete Marvel Reading Order](https://marvelreading.com/) | External reference | Enter the order manually |

## Search and match

Open **Lists → Read**, choose a reader and select **Add a title**. Search a
catalog even when the library is empty. Choose the edition by language,
publisher, ISBN and page count. For a comic, try `Avengers (2012) #40`.
Open a cover for credits, dates and links between works. Expand **Synopsis**
to reveal plot details. **Edit details** keeps local corrections separate
from the provider. Clear the overrides to restore the catalog values.

For an existing work, use **Find a match**. In Hermes, call
`search_reading_catalog`, inspect `reading_catalog_details` and pass the
chosen provider, external ID and edition ID to `apply_reading_result`.
Pass the entry ID and current revision when changing an existing selection.
Use `reading_library` with `status=reading` or `next_up=true` to resume.

Hardcover title search shows up to eight books and four popular editions
per book. Search by ISBN for a specific edition. AniList returns up to ten
matches and Metron uses the first page. The API stores metadata for saved
works. It does not mirror search results or download image files. The browser
loads artwork from approved provider hosts without sending the referring URL.

Provisioning catalog credentials allows background lookups for the reader,
including titles or ISBNs of manual entries and CSV imports. A server-wide Metron token covers household comics. The API looks up new and existing entries, accepts
a single matching title and format, ISBN or comic identity and leaves ambiguous
results for manual selection. It refreshes saved metadata weekly, retries
unmatched titles daily and preserves the last good record after a failure.
Corrections and progress survive refreshes. The account connection controls
progress sync separately.

## Check off individual chapters

Open a book, novel, light novel, manga or chapter-tracked work in **Lists → Read**.
In **Chapters**, check any chapter you finished. Uncheck it to undo. If you
check 1 and 3, the count is two and the first gap is 2. You can jump to a
later number even when the chapter count is unknown. A page or volume count
never limits the chapters.

These marks belong to the reader and the work across all lists. Checking
every chapter leaves the work's status unchanged. Use the progress controls
to change your page, volume, provider chapter position or completion status.
Only those progress controls participate in provider sync. Local marks survive
a sync or disconnect.

In Hermes, use `reading_chapters` with `owner_id` and `entry_id`. Pass the
returned chapter `revision`, both IDs, a positive `chapter` number and
`completed=true` or `false` to `set_reading_chapter`. Repeating a request
that already matches is safe. If a newer edit conflicts, read the chapters
again before deciding whether to change them.

## Enable automatic updates

Use [Settings → Integrations](integrations.md) for private sign-in and token
replacement. An administrator can also provision catalog access on the server.

1. Obtain permission for the tracker before enabling AniList. Read [AniList's terms](https://anilist.gitbook.io/anilist-apiv2-docs/docs/guide/terms-of-use). Set `ANILIST_TRACKER_APPROVED=true` only after approval. Obtain a user access token through [AniList OAuth](https://anilist.gitbook.io/anilist-apiv2-docs/docs/guide/auth).
2. For private Hardcover use, provision a token from the account's [API settings](https://hardcover.app/account/api). Grant library read and write, catalog read, and access to the account identity. See the [API guide](https://github.com/hardcoverapp/hardcover-docs/blob/main/src/content/docs/api/Getting-Started.mdx).
3. Store the tokens in a JSON file outside the repository. Restrict access to the API service account. Use the Household User IDs from `household_users` as keys. Omit unused providers.

```json
{
  "household-user-id": {
    "anilist": "<OAuth access token>",
    "hardcover": "<personal token>"
  }
}
```

4. Set `READING_TOKENS_FILE` to the file path on the API server. For comic lookups, set `METRON_API_TOKEN` to a [Metron API token](https://github.com/Metron-Project/metron/blob/master/api/README.md).
5. Restart the API after changing server-provisioned tokens. Verify the member in Settings and choose the server credential to enable automatic updates.

The API checks connected accounts in the background every 15 minutes. It imports planned,
current and completed works. Explicitly selecting an AniList or Hardcover
result can add that work to a connected account. On first contact a difference
in progress requires a choice. Align Hardcover editions before resolving a
page conflict. A new Hardcover read may take a second poll to receive its
page count. Title matches alone never enable sync. When you connect Hardcover, a single
Goodreads record with the exact ISBN of a single remote edition can join that
account. Conflicting progress still requires a choice. If you imported a book
without an ISBN, use **Find a match** to link an unchanged remote import.
Provider IDs keep unrelated works with equal titles separate. Reopening a completed Hardcover book can
start a new read on Hardcover.

When both sides change, review the conflicting values before choosing which to
keep. Disconnect stops progress sync and keeps the library, reading order and progress.
Revoke the provider token separately to remove authorization. For expired tokens,
reconnect in Settings or ask the administrator to replace a server-provisioned token.

## Import Goodreads

Choose the library CSV from [Goodreads export](https://help.goodreads.com/s/article/000001100).
The importer reads Book Id, Title and Exclusive Shelf. Available authors,
page count, ISBN, publisher, binding, year and average rating appear in details.
It skips unsupported shelves. Reimporting updates metadata without replacing
progress or duplicating a matched book. The export supplies a shelf,
so a currently reading book starts at page zero. Each import accepts up to
10,000 rows and 8 MiB.

# Security

## Reporting a problem

Please report it privately through [GitHub](https://github.com/fabwaseem/kerfline/security/advisories/new), not in a public issue. Say what you did, what
happened and which version you have. One person looks after Kerfline, so an answer can take some days.

Only the newest version gets fixes.

## What stands between Kerfline and harm

Nobody independent has audited it. These are the maker's own measures, each with a test unless noted.

| Source | Measure |
| --- | --- |
| A pasted table or CSV file | At most 10 MB and 5,000 rows. Sizes out of range are named and left out |
| A part name that is a formula | Written behind an apostrophe in CSV files, so that a spreadsheet does not run it |
| A part name that is HTML | Escaped in the page for a phone, which also blocks all network requests |
| A backup from someone else | Only the database is read, 1 GB at most, and only without triggers and views |
| A huge job | At most 10,000 parts in a plan |
| The page itself | No permission for files, a shell or the network; a strict content policy (set in the configuration, not tested) |

## Known limits

- The database is not encrypted.
- The downloads are not signed. Check them against `SHA256SUMS.txt`.

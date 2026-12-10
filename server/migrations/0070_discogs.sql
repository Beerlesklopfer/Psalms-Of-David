-- SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
-- SPDX-License-Identifier: AGPL-3.0-or-later
-- David, schema 0070: Discogs as a second source for the details and covers of CDs (project owner, 2026-12-08).
--   discogs_token   the personal access token of the owner for the Discogs API; empty = Discogs is not asked. A secret: the pages
--                   show only whether one is set.
INSERT OR IGNORE INTO setting (key, value, confirmed) VALUES ('discogs_token', '', 1);

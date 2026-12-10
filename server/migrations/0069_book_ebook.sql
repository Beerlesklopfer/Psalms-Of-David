-- SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
-- SPDX-License-Identifier: AGPL-3.0-or-later
-- David, schema 0069: the documents of an album (project owner, 2026-12-08: an MP3 CD of play-along music carries the piano parts as
-- PDF; "we have e-books, they fit in there").
--   book_ebook   an e-book (EPUB or PDF) that lies in the folder of an album, beside its audio files: sheet music, a booklet, the text
--                of an audiobook. The library scan finds it there and links it to the album; it is not one of the e-books of the
--                e-book folders: it is not in their list, and whoever sees the album sees it (no release of its own). One e-book
--                belongs to one album at most.
CREATE TABLE book_ebook (
    ebook_id    INTEGER PRIMARY KEY REFERENCES ebook (id) ON DELETE CASCADE,
    book_id     INTEGER NOT NULL REFERENCES book (id) ON DELETE CASCADE,
    created_at INTEGER NOT NULL DEFAULT 0,
    created_by TEXT,
    updated_at INTEGER NOT NULL DEFAULT 0,
    updated_by TEXT
) STRICT;
CREATE INDEX book_ebook_book ON book_ebook (book_id);
CREATE TRIGGER audit_book_ebook_ai AFTER INSERT ON book_ebook FOR EACH ROW BEGIN
    UPDATE book_ebook SET created_at = CASE WHEN NEW.created_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.created_at END, updated_at = CASE WHEN NEW.updated_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = coalesce(NEW.updated_by, (SELECT label FROM actor WHERE id = 1)), created_by = coalesce(NEW.created_by, (SELECT label FROM actor WHERE id = 1))
    WHERE ebook_id IS NEW.ebook_id;
END;
CREATE TRIGGER audit_book_ebook_au AFTER UPDATE ON book_ebook FOR EACH ROW BEGIN
    UPDATE book_ebook SET updated_at = CASE WHEN NEW.updated_at IS OLD.updated_at THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = (SELECT label FROM actor WHERE id = 1)
    WHERE ebook_id IS NEW.ebook_id;
END;

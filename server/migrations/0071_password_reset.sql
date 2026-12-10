-- SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
-- SPDX-License-Identifier: AGPL-3.0-or-later
-- David, schema 0071: a forgotten password is reset through a link sent by mail (project owner, 2026-12-08;
-- docs/spec-discovery-profiles-roles.md).
--   profile.email      the e-mail address of a person, NULL: none. Unique when set, without regard to case.
--   password_reset     a link that was mailed: only the SHA-256 of its token is kept. It is good for 30 minutes and once
--                      (`used_at`); a newer request of the same person ends it (`replaced_at`). `requested_from` is the address
--                      of the browser that asked. The rows also count the mails per person for the limit (3 an hour).
--   mail_*             how the server sends mail (SMTP): host, port, security (none, starttls, tls), user and password (both
--                      optional; the password is a secret the pages never show), the sender address (without it no mail is sent).
--                      The defaults fit a mail server on the same machine (Postfix on 127.0.0.1:25).
ALTER TABLE profile ADD COLUMN email TEXT CHECK (email IS NULL OR (length(email) BETWEEN 3 AND 254 AND email = trim(email)));
CREATE UNIQUE INDEX profile_email ON profile (lower(email)) WHERE email IS NOT NULL;
CREATE TABLE password_reset (
    id             INTEGER PRIMARY KEY AUTOINCREMENT,
    profile_id     INTEGER NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    token_hash     TEXT    NOT NULL UNIQUE,
    used_at        INTEGER,
    replaced_at    INTEGER,
    requested_from TEXT,
    created_at INTEGER NOT NULL DEFAULT 0,
    created_by TEXT,
    updated_at INTEGER NOT NULL DEFAULT 0,
    updated_by TEXT
) STRICT;
CREATE INDEX password_reset_profile ON password_reset (profile_id, created_at);
CREATE TRIGGER audit_password_reset_ai AFTER INSERT ON password_reset FOR EACH ROW BEGIN
    UPDATE password_reset SET created_at = CASE WHEN NEW.created_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.created_at END, updated_at = CASE WHEN NEW.updated_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = coalesce(NEW.updated_by, (SELECT label FROM actor WHERE id = 1)), created_by = coalesce(NEW.created_by, (SELECT label FROM actor WHERE id = 1))
    WHERE id IS NEW.id;
END;
CREATE TRIGGER audit_password_reset_au AFTER UPDATE ON password_reset FOR EACH ROW BEGIN
    UPDATE password_reset SET updated_at = CASE WHEN NEW.updated_at IS OLD.updated_at THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = (SELECT label FROM actor WHERE id = 1)
    WHERE id IS NEW.id;
END;
INSERT OR IGNORE INTO setting (key, value, confirmed) VALUES
    ('mail_host', 'localhost', 1),
    ('mail_port', '25', 1),
    ('mail_security', 'none', 1),
    ('mail_user', '', 1),
    ('mail_password', '', 1),
    ('mail_sender', '', 1);

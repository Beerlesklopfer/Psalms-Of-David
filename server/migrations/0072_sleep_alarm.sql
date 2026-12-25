-- SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
-- SPDX-License-Identifier: AGPL-3.0-or-later
-- David, schema 0072: sleep timer, alarm clock and the devices they run on (docs/spec-sleep-and-alarm.md).
-- A device is a box, a phone, a desktop or a tablet. `can_alarm` says the device rings on its own; `push_token` is set for phones
-- (FCM or APNs) and used to tell them about changes and missed alarms.
-- The alarm belongs to a profile and to one device; its source is one playlist, book or album.
-- A sleep phase is the time from the start of the sleep timer to the end: where the listener fell asleep and where they woke.
-- Tracks heard during an open sleep phase do not count as heard (the program checks this when it writes the progress).

ALTER TABLE device ADD COLUMN kind TEXT NOT NULL DEFAULT 'desktop' CHECK (kind IN ('box', 'phone', 'desktop', 'tablet'));
ALTER TABLE device ADD COLUMN platform TEXT NOT NULL DEFAULT 'none' CHECK (platform IN ('android', 'ios', 'linux', 'windows', 'none'));
ALTER TABLE device ADD COLUMN can_alarm INTEGER NOT NULL DEFAULT 0 CHECK (can_alarm IN (0, 1));
ALTER TABLE device ADD COLUMN push_token TEXT;
ALTER TABLE device ADD COLUMN push_token_at INTEGER;

CREATE TABLE alarm (
    id            INTEGER PRIMARY KEY,
    profile_id    INTEGER NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    device_id     INTEGER NOT NULL REFERENCES device (id) ON DELETE CASCADE,
    name          TEXT    NOT NULL CHECK (length(trim(name)) BETWEEN 1 AND 100),
    time_of_day   TEXT    NOT NULL CHECK (time_of_day GLOB '[0-2][0-9]:[0-5][0-9]'),
    weekdays      INTEGER NOT NULL DEFAULT 0 CHECK (weekdays BETWEEN 0 AND 127),
    source_kind   TEXT    NOT NULL CHECK (source_kind IN ('playlist', 'book', 'album')),
    source_id     INTEGER NOT NULL,
    fade_in_s     INTEGER NOT NULL DEFAULT 0 CHECK (fade_in_s BETWEEN 0 AND 600),
    volume        REAL    NOT NULL DEFAULT 1.0 CHECK (volume > 0 AND volume <= 1.0),
    snooze_s      INTEGER NOT NULL DEFAULT 540 CHECK (snooze_s BETWEEN 60 AND 3600),
    enabled       INTEGER NOT NULL DEFAULT 1 CHECK (enabled IN (0, 1)),
    next_fire_at  INTEGER,
    created_at    INTEGER NOT NULL DEFAULT 0,
    updated_at    INTEGER NOT NULL DEFAULT 0,
    created_by    TEXT,
    updated_by    TEXT
) STRICT;
CREATE INDEX alarm_device ON alarm (device_id, enabled, next_fire_at);
CREATE INDEX alarm_profile ON alarm (profile_id);

CREATE TRIGGER audit_alarm_ai AFTER INSERT ON alarm FOR EACH ROW BEGIN
    UPDATE alarm SET created_at = CASE WHEN NEW.created_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.created_at END, updated_at = CASE WHEN NEW.updated_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = coalesce(NEW.updated_by, (SELECT label FROM actor WHERE id = 1)), created_by = coalesce(NEW.created_by, (SELECT label FROM actor WHERE id = 1))
    WHERE id = NEW.id;
END;
CREATE TRIGGER audit_alarm_au AFTER UPDATE ON alarm FOR EACH ROW BEGIN
    UPDATE alarm SET updated_at = CASE WHEN NEW.updated_at IS OLD.updated_at THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = (SELECT label FROM actor WHERE id = 1)
    WHERE id = NEW.id;
END;

CREATE TABLE sleep_phase (
    id                INTEGER PRIMARY KEY,
    profile_id        INTEGER NOT NULL REFERENCES profile (id) ON DELETE CASCADE,
    device_id         INTEGER NOT NULL REFERENCES device (id) ON DELETE CASCADE,
    book_id           INTEGER NOT NULL REFERENCES book (id) ON DELETE CASCADE,
    start_track_id    INTEGER NOT NULL REFERENCES track (id) ON DELETE CASCADE,
    start_position_ms INTEGER NOT NULL CHECK (start_position_ms >= 0),
    start_at          INTEGER NOT NULL,
    end_track_id      INTEGER REFERENCES track (id) ON DELETE SET NULL,
    end_position_ms   INTEGER CHECK (end_position_ms IS NULL OR end_position_ms >= 0),
    end_at            INTEGER CHECK (end_at IS NULL OR end_at >= start_at),
    end_reason        TEXT CHECK (end_reason IN ('timer', 'alarm', 'user', 'end_of_book', 'exit', 'cancel')),
    -- The alarm that was not answered in time (NULL: none).
    missed_alarm_id   INTEGER REFERENCES alarm (id) ON DELETE SET NULL,
    created_at        INTEGER NOT NULL DEFAULT 0,
    updated_at        INTEGER NOT NULL DEFAULT 0,
    created_by        TEXT,
    updated_by        TEXT,
    CHECK ((end_at IS NULL) = (end_reason IS NULL))
) STRICT;
CREATE INDEX sleep_phase_profile_book ON sleep_phase (profile_id, book_id, start_at DESC);
CREATE INDEX sleep_phase_open ON sleep_phase (profile_id) WHERE end_at IS NULL;

CREATE TRIGGER audit_sleep_phase_ai AFTER INSERT ON sleep_phase FOR EACH ROW BEGIN
    UPDATE sleep_phase SET created_at = CASE WHEN NEW.created_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.created_at END, updated_at = CASE WHEN NEW.updated_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = coalesce(NEW.updated_by, (SELECT label FROM actor WHERE id = 1)), created_by = coalesce(NEW.created_by, (SELECT label FROM actor WHERE id = 1))
    WHERE id = NEW.id;
END;
CREATE TRIGGER audit_sleep_phase_au AFTER UPDATE ON sleep_phase FOR EACH ROW BEGIN
    UPDATE sleep_phase SET updated_at = CASE WHEN NEW.updated_at IS OLD.updated_at THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = (SELECT label FROM actor WHERE id = 1)
    WHERE id = NEW.id;
END;

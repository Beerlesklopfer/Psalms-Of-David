-- SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
-- SPDX-License-Identifier: AGPL-3.0-or-later
-- David, schema 0073: the device's time zone, offline sleep phases and the alarm events (docs/spec-sleep-and-alarm.md).
-- `time_zone` is the IANA name of the device's clock: the alarm's time_of_day is in the device's local time.
-- `client_key` is set by a device for a sleep phase it wrote offline; the server keeps one phase per device and key, so a retry does not duplicate it.
-- An alarm event is one thing that happened to an alarm: it rang, was snoozed, was switched off, or was missed.

ALTER TABLE device ADD COLUMN time_zone TEXT NOT NULL DEFAULT 'Europe/Berlin';

ALTER TABLE sleep_phase ADD COLUMN client_key TEXT;
CREATE UNIQUE INDEX sleep_phase_client_key ON sleep_phase (device_id, client_key) WHERE client_key IS NOT NULL;

CREATE TABLE alarm_event (
    id        INTEGER PRIMARY KEY,
    alarm_id  INTEGER NOT NULL REFERENCES alarm (id) ON DELETE CASCADE,
    device_id INTEGER NOT NULL REFERENCES device (id) ON DELETE CASCADE,
    kind      TEXT    NOT NULL CHECK (kind IN ('ring', 'snooze', 'off', 'missed')),
    at        INTEGER NOT NULL,
    created_at INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    created_by TEXT,
    updated_by TEXT
) STRICT;
CREATE INDEX alarm_event_alarm ON alarm_event (alarm_id, at);
CREATE TRIGGER audit_alarm_event_ai AFTER INSERT ON alarm_event FOR EACH ROW BEGIN
    UPDATE alarm_event SET created_at = CASE WHEN NEW.created_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.created_at END, updated_at = CASE WHEN NEW.updated_at = 0 THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = coalesce(NEW.updated_by, (SELECT label FROM actor WHERE id = 1)), created_by = coalesce(NEW.created_by, (SELECT label FROM actor WHERE id = 1))
    WHERE id = NEW.id;
END;
CREATE TRIGGER audit_alarm_event_au AFTER UPDATE ON alarm_event FOR EACH ROW BEGIN
    UPDATE alarm_event SET updated_at = CASE WHEN NEW.updated_at IS OLD.updated_at THEN CAST((julianday('now') - 2440587.5) * 86400000 AS INTEGER) ELSE NEW.updated_at END, updated_by = (SELECT label FROM actor WHERE id = 1)
    WHERE id = NEW.id;
END;

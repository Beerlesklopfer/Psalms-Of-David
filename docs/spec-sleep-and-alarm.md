<!--
SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family>
SPDX-License-Identifier: AGPL-3.0-or-later
-->
# Schlaf-Timer, Wecker und Schlummern

Status: **Entwurf, nichts gebaut.** Entschieden im Gespräch mit dem Projektinhaber (2026-12-24). Offen sind nur die Punkte unter "Offen".

## Begriffe

- **Schlaf-Timer:** stoppt die Wiedergabe nach der gewählten Zeit und startet eine **Schlaf-Phase**.
- **Schlaf-Phase:** der Zeitraum vom Start des Schlaf-Timers bis zum Ende. Das Log hält die Einschlafstelle und die Aufwachstelle fest.
- **Wecker:** startet eine Quelle (Playlist, Buch oder Album) zur eingestellten Zeit auf einem Gerät.
- **Schlummern (Snooze):** unterbricht einen klingelnden Wecker und lässt ihn nach einer Pause erneut klingeln. Dauer pro Wecker, Standard 9 Minuten (540 s).

## Entschieden

1. Der **Start des Schlaf-Timers** ist die Einschlafmarke. Ein eigener Knopf ist nicht nötig.
2. Tracks, die **während einer Schlaf-Phase** laufen, zählen **nicht** als gehört. Sie fließen nicht in `track_play` ein.
3. Die Historie besteht aus **Schlaf-Phasen**, nicht aus jedem einzelnen Zurück-Sprung. Die aktuelle Position bleibt in `progress`.
4. Ein Wecker hat **genau eine Quelle** (`source_kind` + `source_id`) und genau ein **Gerät**.
5. Geräte werden im Server verwaltet. Ein **Handy ist ein Gerät** wie jedes andere.
6. Der Wecker auf dem **Handy ist zuverlässig** und klingelt auch ohne Netz. Push dient zum Synchronisieren und zur Rückmeldung, nicht zum Auslösen des Tons.
7. **Geteilte Geräte:** Ein Wecker klingelt nur, wenn sein Besitzer auf dem Gerät angemeldet ist. Sonst bleibt er still und wird als verpasst vermerkt.
8. **Schlummern beendet die Schlaf-Phase nicht.** Beendet wird sie erst, wenn der Wecker ausgeschaltet wird (`end_reason = 'alarm'`).
9. **Schlummern pausiert die Wiedergabe.** Beim erneuten Klingeln geht es an der Stelle weiter, an der es gestoppt wurde.
10. **iOS (Variante 1):** Der Wecker klingelt mit einem Systemton über AlarmKit. Die Playlist startet, wenn der Nutzer die App öffnet oder auf "Musik starten" tippt. Auf dem iPhone gibt es keine zuverlässige Musik im Hintergrund zum Wecken. Die Foren-Berichte dazu sind älter, Apples aktuelle Referenz ist noch zu prüfen.
11. **Android:** Die Musik klingelt direkt über den Wecker.

- **Doppelstunde (Entscheidung 2026-12-25):** Fällt ein Wecker in die doppelte Stunde beim Zurückstellen, klingelt er nur beim ersten Vorkommen. Die API liefert dazu `warning: "dst_overlap"`, und zwar nur bis zum nächsten Zeitumstellungs-Übergang.

- **Wochentage 0 = einmaliger Wecker (2026-12-25).** Nach dem Klingeln wird er ausgeschaltet.
- **Musik beim Wecker auf Android (2026-12-25):** Der native Ton klingelt sofort. Die Playlist startet ein paar Sekunden später, sobald Flutter läuft. Keine zweite, native Wiedergabe-Logik.

- **Verpasste Wecker werden nochmals ausgelöst (2026-12-25):** Bleibt ein fälliger Wecker unbestätigt, löst der Server ihn einmal nach 5 Minuten erneut aus. Mehr als eine Wiederholung gibt es nicht. Der Vermerk `missed_alarm_id` in der Schlaf-Phase bleibt bestehen, damit man sieht, dass der Wecker verpasst wurde. Der Abstand von 5 Minuten ist ein Standardwert.

- **Wiederholung nach 5 Minuten (Architekt, 2026-12-25):** Das Gerät plant sie selbst als einmaligen lokalen Wecker, auch ohne Netz. Der Server führt Protokoll (`missed_alarm_id`) und schickt eine einmalige Push-Erinnerung ohne zweiten Ton. Abbruch bei Schlummern oder Aus.
- **Ton (Architekt):** Der Systemwecker-Ton reicht für v1. Kein eigenes Audio-Asset.
- **Force-Stop und Neustart (Architekt):** Ein Force-Stop entfernt alle Wecker (Android-Verhalten, kein Code kann das verhindern); das wird dokumentiert. Die Neustart-Lücke vor dem ersten Entsperren wird im Android-Schritt geschlossen: Kopie im Device-Protected-Storage, Empfänger für LOCKED_BOOT_COMPLETED mit directBootAware.
- **Abbrechen des Schlaf-Timers (Architekt):** Neuer Endgrund `cancel`. Die Phase wird geschlossen. Tracks vor dem Abbruch zählen nicht nachträglich. Migration 0072 wird direkt geändert, weil sie nicht ausgerollt ist.
- **Wecker beendet einen laufenden Timer (Architekt):** Beim Klingeln bricht der Timer ab; die Phase bleibt offen und endet mit `alarm` beim Ausschalten. Aus stoppt die Wiedergabe immer.
- **Halt (Architekt):** Halt beendet die Phase nicht. Offen bleibt die manuelle Pause und das Hören eines anderen Buchs: Beim nächsten App-Start oder bei einer Wiedergabe ohne Wecker schließt die App die Phase mit `exit` an der letzten Position.
- **Fertiges Buch in der Phase (Architekt):** Der Server leitet daraus nicht "Buch fertig" ab und speichert das Flag nicht. Ein Buchende im Schlaf wird als `end_of_book` gemeldet; der Buchstatus bleibt; der Nutzer bestätigt morgens.
- **Dauer frei wählbar (Projektinhaber, 2026-12-25):** Der Schlaf-Timer ist nicht auf 15, 30, 45 und 60 Minuten festgelegt. Diese Werte bleiben als Schnellwahl-Chips neben einem Feld für die eigene Dauer in Minuten. Erlaubt sind ganze Zahlen von 1 bis 720; andere Eingaben werden mit einem sichtbaren Hinweis abgewiesen. "Bis zum Ende des Titels oder Albums" ist nicht umgesetzt: Die Dauer ist eine feste Zeit ab Start, ein Titelende lässt sich mit dem bisherigen Timer nicht sauber abbilden.
- **Global für alle Arten (Projektinhaber, 2026-12-25):** Der Schlaf-Timer gilt für jede Wiedergabe: Hörbuch, Musik-Album, Podcast und Radio. Er stoppt die Wiedergabe in allen vier Fällen. Offen ist nur, ob Radio und Podcast eine Schlaf-Phase im Log erzeugen (siehe "Offen").

## Datenmodell

Die Tabelle `device` (Migration 0003) bekommt neue Spalten:

```
device + kind ('box' | 'phone' | 'desktop' | 'tablet')
       + platform ('android' | 'ios' | 'linux' | 'windows' | 'none')
       + can_alarm INTEGER (0/1)      -- kann selbst klingeln und Ton ausgeben
       + push_token TEXT NULL          -- FCM bzw. APNs, nur Handys
       + push_token_at INTEGER NULL
```

```
alarm(
  id,
  profile_id -> profile ON DELETE CASCADE,
  device_id  -> device ON DELETE CASCADE,
  name,
  time_of_day        TEXT    -- 'HH:MM', Ortszeit des Geräts
  weekdays           INTEGER -- Bitmaske, 0 = einmalig
  source_kind        TEXT    CHECK (source_kind IN ('playlist', 'book', 'album'))
  source_id          INTEGER
  fade_in_s          INTEGER -- Lautstärke steigt über diese Zeit
  volume             REAL
  snooze_s           INTEGER NOT NULL DEFAULT 540 CHECK (snooze_s BETWEEN 60 AND 3600)
  enabled            INTEGER
  next_fire_at       INTEGER -- Unix ms, vom Server berechnet
  audit-Felder wie bei playlist (Schema 0028)
)
```

```
sleep_phase(
  id,
  profile_id -> profile ON DELETE CASCADE,
  device_id  -> device ON DELETE CASCADE,
  book_id    -> book ON DELETE CASCADE,
  start_track_id    -> track,  start_position_ms, start_at,   -- Einschlafstelle
  end_track_id      -> track,  end_position_ms,   end_at,     -- Aufwachstelle, NULL solange offen
  end_reason        TEXT CHECK (end_reason IN ('timer', 'alarm', 'user', 'end_of_book', 'exit')),
  missed_wake_at    INTEGER NULL  -- Wecker, der verpasst wurde
  audit-Felder
)
```

Eine Phase wird beim Start geschrieben und beim Ende aktualisiert. Offline gestartete Phasen kommen mit ihren Zeitstempeln über die Outbox, so wie `PUT /api/v1/progress` mit `at` schon arbeitet.

`track_play` bekommt keine Änderung. Die Regel aus Entscheidung 2 wird beim Schreiben von Positionsmeldungen geprüft: Ist eine Schlaf-Phase offen, zählt der Track nicht.

## Wecker-Ablauf

1. Der Server berechnet `next_fire_at` aus `time_of_day`, `weekdays` und der Zeitzone des Geräts (`device.time_zone`, IANA-Name).
   - **Lücke beim Vorstellen** (02:30 am Umstellungstag, die Stunde gibt es nicht): der Wecker klingelt um die Zeit, die die Uhr nach dem Sprung zeigt (03:30).
   - **Doppelstunde beim Zurückstellen** (02:30 kommt zweimal vor): es gilt das erste Vorkommen.
   - `next_fire_at` wird bei jedem Speichern und nach jedem Auslösen aus der Regel neu bestimmt, nie durch Addition von 24 h oder 7 Tagen.
   - Die Dauer des Schlaf-Timers ist verstrichene Zeit und davon nicht betroffen.
2. **Zeitzone kommt vom Handy:** Die App meldet bei jeder Synchronisation ihre Zeitzone (`TimeZone.getDefault().id` auf Android, `TimeZone.current.identifier` auf iOS). Auf Android setzt das Betriebssystem sie über das Mobilfunknetz (NITZ), wenn die automatische Zeitzone aktiv ist. Eine Zellen-ID-Auswertung mit Standortberechtigung ist nicht nötig und wird nicht gemacht.
   - Der Server prüft den Namen (gültiger IANA-Name) und speichert ihn in `device.time_zone`.
   - Ändert sich die Zeitzone, werden `next_fire_at` aller Wecker dieses Geräts neu berechnet.
   - Die Box hat kein Mobilfunknetz; ihre Zeitzone ist eine Einstellung am Gerät.
2. Das Gerät hält eine **lokale Kopie** aller seiner Wecker und plant sie selbst. Android: `AlarmManager` mit Alarmuhr-Vorrang. iOS: AlarmKit.
3. Beim Klingeln gilt:
   - **Schlummern:** Wiedergabe stoppt, lokal ein neuer Wecker nach `snooze_s`. Die Schlaf-Phase bleibt offen.
   - **Ausschalten:** Schlaf-Phase wird mit `end_reason = 'alarm'` geschlossen, Aufwachstelle wird geschrieben.
   - Jedes Ereignis wird an den Server gemeldet und, wenn es offline passiert, nachgeholt.
4. **Push** (FCM für Android, APNs für iOS) hat drei Aufgaben:
   - Weckerliste neu laden, wenn sie am Server geändert wurde.
   - Eine Erinnerung senden, wenn der Server keine Rückmeldung für einen fälligen Wecker bekommt (einmal, mit hoher Priorität).
   - Die Nutzlast enthält nur die Wecker-ID und die Aktion, **keinen Titel und keinen Hörinhalt**.
5. **Verpasst:** Ist der Wecker nach `next_fire_at` nicht bestätigt, setzt der Server `missed_wake_at` in der Phase bzw. markiert den Wecker. Beim nächsten Öffnen der App wird das angezeigt.

## Geteilte Geräte

Ein Gerät mit `shared` (siehe `docs/spec-discovery-profiles-roles.md`) zeigt nur die Wecker des angemeldeten Nutzers. Die Wecker anderer Nutzer werden nicht geladen und nicht ausgelöst.

## Quelle und Offline

- **Playlist:** von Anfang.
- **Buch:** an der Position aus `progress`, sonst von Anfang.
- **Album:** von Track 1.

Die Stücke der Quelle müssen **vor** dem Wecker auf dem Handy liegen. Das Handy prüft beim Anlegen oder Ändern des Weckers, ob die Quelle offline verfügbar ist, und zeigt sonst einen Hinweis. Die App-Offline-Funktion (`app/lib/offline/`) wird dafür genutzt.

## Schnittstellen (Vorschlag)

| Methode | Pfad | Zweck |
| --- | --- | --- |
| `GET` | `/api/v1/alarms` | Wecker des angemeldeten Nutzers und seiner Geräte |
| `PUT` | `/api/v1/alarms/{id}` | Wecker ändern |
| `POST` | `/api/v1/alarms` | Wecker anlegen |
| `DELETE` | `/api/v1/alarms/{id}` | Wecker löschen |
| `POST` | `/api/v1/alarm-events` | Klingeln, Schlummern, Ausschalten melden |
| `POST` | `/api/v1/sleep-phases` | Schlaf-Phase beginnen |
| `PUT` | `/api/v1/sleep-phases/{id}` | Schlaf-Phase beenden |
| `PUT` | `/api/v1/devices/{id}/push-token` | Push-Token ablegen |

Die Endpunkte folgen dem Muster von `docs/spec-playlists.md` (Profil-Bezug, 404 statt 403 für fremde Daten).

## Offen

1. **Firebase-Projekt** für FCM und **Apple-Push-Schlüssel** (APNs) muss der Projektinhaber anlegen. Der Server braucht die Zugangsdaten.
2. **AlarmKit** in Apples aktueller Dokumentation prüfen, bevor die iOS-Umsetzung beginnt (Entscheidung 10).
3. **Datenschutz:** Push läuft über Google und Apple. Store-Texte und Datenschutzerklärung müssen das nennen.
4. **Reihenfolge:** Geräte und Push am Server, dann Android mit lokaler Planung, dann iOS.
5. **Reisen:** Mit der gemeldeten Zeitzone ist `time_of_day` Ortszeit am jeweiligen Ort. Wie lange nach einer Zeitzonen-Änderung neu berechnet wird, ist mit dem Auslösen-Verhalten zu prüfen.
6. **Verpasste Wecker:** Ob der Server nach dem Verpassen noch einmal auslöst oder nur vermerkt.
7. **Schlaf-Phase bei Radio und Podcast:** Nach dem Auftrag des Projektinhabers soll Radio keine Schlaf-Phase erzeugen (kein `end_reason`, kein Phasen-Log). Die Spec regelt Radio und Podcast bisher nicht. Der Timer stoppt die Wiedergabe jetzt bei allen Arten. Der Code öffnet aber weiterhin eine Phase, auch für Radio und Podcast; der Server kennt für `source_kind` nur `playlist`, `book` und `album`. Ob Radio und Podcast ins Log gehören, entscheidet der Projektinhaber.

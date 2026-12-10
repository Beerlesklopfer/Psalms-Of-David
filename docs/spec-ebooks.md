<!-- SPDX-FileCopyrightText: 2026 Joerg Bernau <Joerg@bernau.family> -->
<!-- SPDX-License-Identifier: AGPL-3.0-or-later -->
# E-books: hosting, reading and reading aloud

Status 2026-11-09: **step 1 of the reader built** (see "Built, 2026-11-09" below); the rest is a draft.

Status 2026-10-31: **draft, nothing built.** Project owner: "The next step is the EPUB reader: to have books read aloud, and to host the e-books
centrally." Written from a conversation with the owner; statements about outside programs, shops and publishers **have to be checked** before anything is
built on them (marked *check*).

## Built, 2026-11-09

Decided by the project owner on 2026-11-09: "an e-book reader that lists the e-books on the server; the aim is biblical exegesis and
leisure", part of the app Psalms. Also decided: reading in the app and on the web, with the place shared between them; EPUB and PDF; for
exegesis the references to the Bible can be tapped, a search by a reference ("what do my books say on Rom 8:28"), marks and notes, and
reading side by side; who sees what as with the audiobooks.

The work goes in steps; **step 1 is built**:

1. **Done.** The server reads the e-book folders (`ebook_roots`, `ebook_excludes`) with every import (`Store::scan_ebooks`,
   `server/src/ebooks.rs`, schema 0068: `ebook`, `ebook_release`, `ebook_progress`). Title, author and language from the EPUB package or
   `pdfinfo`, else from the file name (`Author - Title.epub`). A protected EPUB (`META-INF/encryption.xml` with more than obfuscated fonts)
   is refused and logged. A file that is gone is marked `missing` and not listed; it comes back with its place. New e-books are not
   released; an administrator releases them with the age they are for on `/admin/ebooks` (Media › E-books), one by one or all at once.
   The rule of `EBOOK_VISIBLE` is the rule of `VISIBLE` for the books. The weekly schedule does not limit reading (still an open question).
   - An EPUB is made into a text for the reader (`GET /api/v1/ebooks/{id}/text`, kept per version in `<data>/ebooks/`): chapters in the
     order of the spine, blocks (`h1`–`h3`, `p`, `quote`, `li`, `pre`, `img`, `hr`) with spans that are bold, italic or raised; the table
     of contents from the navigation document or the NCX. A place in it is `epub:<chapter>:<block>`; in a PDF `pdf:<page>`.
   - API: `server/src/api_ebooks.rs` (list with the place, text, file, cover, pictures of the text, place).
   - App: the rubric "E-books" of the library (`app/lib/ebooks/`): what is begun first, then all; download to read offline (text and
     pictures, or the PDF), a newer version on the server is marked; offline as the library (only what is on the device, or all with the
     others dimmed, which do not open). The EPUB reader draws the blocks itself (size, light/sepia/dark, serifs; contents; the next
     chapter at the end; text can be selected); the PDF reader shows the pages (`pdfrx`). The place is kept on the device at once and
     sent to the server when it answers; the newer place wins.
   - **Documents of an album** (project owner, 2026-12-08: an MP3 CD of play-along music carries the piano parts as PDF; "we have
     e-books, they fit in there"). An EPUB or PDF in the folder of an album (or below it, not in the folder of another album) is linked to
     the album (schema 0069, `book_ebook`; `Store::scan_album_documents` with every import). It is not in the list of the e-books; whoever
     sees the album sees it (`ebook_visible`), it has no release of its own. `GET /api/v1/items/{id}` gives them as `documents` (as the
     list of the e-books, with the place read); the app shows them under "Begleitmaterial" on the album page and opens them in the reader.
     They go with the album when its folder moves (`move_documents`, the place read stays). The upload and the reading of a data CD take
     audio files, pictures and documents (one list each: `scan::AUDIO_EXTENSIONS`, `ebooks::FORMATS`); documents in a folder without audio
     files go to the album of the nearest folder above, else to the first album of the upload.
2. **Next:** references to the Bible in the text (found by the server with `bible::parse`, tapped to open the passage), and the search by a
   reference over all books (an index table per block and per PDF page, `pdftotext`).
3. Marks and notes, per person, kept on the server.
4. Reading side by side; the reader on the web.

## Goal

1. **Host** the family's e-books on David, like the audiobooks: one library, shared, with the same roles, age limits and releases.
2. **Read** them: in Psalms (later) and in any reading app that speaks OPDS (at once).
3. **Read aloud**: an e-book is a text source for the pipeline of `spec-read-aloud.md`; the result is an ordinary audiobook album linked to the e-book.
4. **Convert**: books that exist only as PDF (for example the free PDFs of small Christian publishers such as CLV) become clean EPUBs automatically.

Not a goal: a shop, selling, and anything that removes or works around copy protection (see "DRM").

## Words

- **E-book**: one book as a text file (EPUB after import). Table `ebook`, because `book` is already the audiobook/album (`0001_init.sql`).
- **Edition**: the files of one e-book (the EPUB, the original PDF if it came as one).
- **Spoken edition**: an audiobook album made from an e-book by the read-aloud pipeline.

## Data model (migration number follows the current last one, 0056 at the time of writing)

- `ebook(id, title, author_id, language, isbn, publisher, min_age, folder, file, source_kind, protection, added_at)`:
  `author_id` reuses `author`; `min_age` works like on `book`; `source_kind` is `upload | folder | link | opds | converted`;
  `protection` is `none | watermark` (protected files are refused, see "DRM").
- `ebook_toc(ebook_id, ordinal, title, href, level)`: the table of contents from the EPUB navigation document.
- `ebook_release` like `book_release`: releases per profile or role; the `VISIBLE` rule of the library applies unchanged.
- `ebook_progress(profile_id, ebook_id, locator, percent, updated_at)`: reading position per profile on the server, like the listening position.
  `locator` is an EPUB CFI (or a Readium locator, *check*); the server stores it and does not interpret it.
- `ebook_spoken(ebook_id, book_id)`: the link from an e-book to its spoken editions (several voices possible).
- Optional, phase 4: `ebook_sync(ebook_id, book_id, track_id, ms, locator)`: where a text passage starts in the audio, so a reader can switch between
  reading and listening at the same place (the passages come from the read-aloud job, which already cuts at sentence boundaries).

Covers and files live in the library tree like audiobooks (`<Author>/<Title>/book.epub`, `cover.jpg`); paths come from the settings, never from constants.

## Ways in (sources)

A fixed list. Every way ends in the same import step (validate, read metadata, refuse protected files, file into the tree).

| Way | What it is | Phase |
|---|---|---|
| Upload | admin web and app, like audio uploads (size limit, queue) | 1 |
| Watched folder | a folder David scans for new `.epub`/`.pdf`, like the audio import | 1 |
| Link | an admin pastes a download link (for example from a purchase e-mail); David fetches it with the existing fetch rules (public addresses only, size limit, redirect limit) | 2 |
| OPDS feed | David subscribes to an OPDS catalogue like a podcast and fetches new acquisitions | 3 |
| Converted | a PDF or another format becomes an EPUB (see "Conversion") | 2 |

Not a way in: unofficial interfaces of shops or streaming services (the private APIs of apps). They break the terms of the service, risk the account,
break with every app update, and usually mean decrypting protected files. A shop with an official download interface for its customers can be added
later as one more adapter of the "Link" or "OPDS" kind.

## DRM

- Files with hard copy protection (Adobe ADEPT, Readium LCP, Kindle formats with DRM) are **detected and refused** at import with a clear message
  ("this book is copy protected; read it in the shop's app"). David never removes or works around protection, and the repository contains no code for it.
  Reason: in Germany §95a UrhG forbids circumventing effective protection and distributing tools for it; a public AGPL repository with such a tool would
  put the project itself at risk (*not legal advice; check with a lawyer if it ever matters*).
- Watermarked files ("soziales DRM") are fine and are imported; `protection = watermark` is shown on the book.
- Amazon: since 2026-01-20 authors and publishers can enable DRM-free EPUB/PDF downloads for Kindle titles (*check per title*); those files are imported
  like any other. All other Kindle books stay in the Kindle app.

## Conversion

### Other formats (MOBI, AZW3 without DRM, FB2, DOCX, RTF, ODT, HTML)

`ebook-convert` from Calibre, run as an external program like 7z and ffmpeg (GPLv3; a separate process, so no conflict with the AGPL). Path and options
from the settings. If Calibre is not installed the format is refused with a message saying so.

### PDF to EPUB

A PDF stores where glyphs are on a page, not what is a heading, a paragraph or a footnote. A plain conversion leaves running heads, page numbers, hard
line breaks and hyphenated words in the text; for reading aloud that is fatal (the voice reads every page number). The converter therefore works per page:

1. **Read lines with layout** (PyMuPDF or pdfminer, *check licence*: PyMuPDF is AGPL, which fits): text, font, size, bold, position per line.
2. **Remove page furniture**: lines that repeat at the same place on many pages (book title, chapter title in the head, page numbers) are running heads.
3. **Structure**: headings from size and weight, paragraphs from indent and spacing, footnotes from small type at the foot of the page.
4. **Hyphenation**: join "Glau-|ben" to "Glauben" but keep "Bibel-|und Gebetsbuch"; decided by a word list built from the book itself plus a dictionary.
5. **Images** (see below).
6. **Build the EPUB**: chapters, navigation document, metadata, cover from page 1 (or the embedded cover), language.
7. **Check**: EPUBCheck (W3C) must pass; Ace by DAISY reports accessibility problems (*check both tools' command lines*).
8. **Text proof**: the text of the EPUB must equal the text of the PDF character for character, except whitespace, removed page furniture and joined
   hyphenations. Every other difference fails the conversion and names the page.

#### Built, 2026-11-09: `pdf2epub/` (crate and program)

The rule-based part is built as its own crate with a program, `pdf2epub BOOK.pdf [-o BOOK.epub] [--title] [--author] [--lang]
[--font SCRIPT=F]… [--script-lang SCRIPT=L]…`. It reads the PDF with poppler-utils (`pdftohtml -xml` for every piece of text with place, font and emphasis; `pdfinfo`; `pdftoppm`
for the cover), which the server needs anyway; PyMuPDF is not used. Decided with the project owner: **all scholarly apparatus must survive**, and
**Unicode is mandatory, the fonts of every foreign script are embedded, right-to-left text must come out right**.

- Running heads and feet go (a head is short and carries a number, a foot is little more than the number); their numbers give the printed pages.
- Every printed page becomes a page break (`epub:type="pagebreak"`) and an entry of the page list (nav and NCX), with the ISBN of the print as
  `dc:source` refined `source-of pagination`: one cites the e-book by the page of the print. "S. 123" in the text links to that page.
- Footnotes: the lines in the footnote size at the foot of a page, numbered, a note running over to the next page joined; each mark (a raised small
  number) is linked to its note (`noteref`/`footnote`, pop-ups in the readers) and back. The notes stand at the end of the file of their mark.
- Headings by font and size, ranked; parts ("Teil 1", "Schlusswort") above chapters, front and back matter by their names; multi-line headings joined.
- The printed table of contents is read with its pages and depths, each entry linked to its heading (or at least its page); the navigation follows
  the headings (part › chapter › section › subsection).
- Paragraphs rejoined over lines and pages (indent, short last line, spacing); soft hyphens taken back, hard ones at the end of a line only when the
  book knows the word whole or the first half is no word ("Ost- und West" keeps it); words torn by letter spacing are joined by the book's own
  word list. Lists with hanging indent, indented Bible text (a paragraph per verse), boxes in another font are kept as such.
- Bibliography as a list, abbreviations as a definition list (two columns found by their x position), an index with its page numbers linked.
- Greek of the BibleWorks fonts (Latin letters drawn as Greek) becomes Unicode.
- **Every script of Unicode**, not only Greek and Hebrew (Syriac, Arabic, Coptic, Ge'ez, Armenian, Cyrillic/Old Church Slavonic, Samaritan,
  cuneiform …): each run of a foreign script is a span with its language (`Grek`→`grc`, `Hebr`→`he`, `Syrc`→`syc`, `Copt`→`cop`, `Ethi`→`gez`,
  others `und-Xxxx`; `--script-lang Grek=el` changes one) and, where it runs against the book, its direction (`dir="rtl"`, which also keeps a
  Hebrew phrase together in German text).
- **Right-to-left text in reading order.** poppler gives it in the order it was drawn, and every program draws it its own way (measured: pango
  glyph by glyph from the right with the points as pieces of their own, which poppler may join to the next letter or split by spaces; XeTeX whole
  words turned round with the points before their letter; LibreOffice and Word letters turned round with the points after). The line is laid out
  as seen, the points put back to their letter by the order of drawing, then turned into reading order the way the bidirectional algorithm lays
  it out (runs of the other direction turned round, numbers kept, brackets mirrored). Whether a book's words come turned or in reading order is
  told once per book from the Hebrew final forms (ך ם ן ף ץ at the end of a word) and Arabic ة/ى and al-. The direction of a line comes from
  the letters at both its ends, the book's when they disagree. Presentation forms (Arabic shapes, lam-alef, fi) become letters, all is NFC.
- **Books written from right to left** (more right-to-left letters than others) become right-to-left EPUBs: `dir="rtl"` on every file,
  `page-progression-direction="rtl"`, the page mirrored for indents and margins, the style sheet's left and right swapped.
- **Fonts for everything**: one embedded font per foreign script and one for the rare characters of the main text (transliteration such as
  ʻ ʼ ḥ ā̆, or the letters of a non-Latin main script). Found with fontconfig (known good free fonts first, e.g. Gentium Plus, Ezra SIL, Amiri,
  Noto Sans Syriac, Antinoou, Abyssinica SIL, then the Noto font of the script, then any font that has the letters); the character map of the font
  decides, and the characters no font has are a problem of the report. One file for a font that serves several scripts.
- **Unreadable text is reported, not passed on silently**: characters in the private use area or U+FFFD (the PDF does not say which letters they
  are), fonts in a legacy encoding (BibleWorks Hebrew, SP Tiberian, Graeca …), ASCII signs inside right-to-left words (a broken Unicode map, as
  LibreOffice writes it for Hebrew points in a monospace font).
- A built-in check: mimetype, manifest, well-formed UTF-8 XHTML, every link and anchor. The server's own EPUB reader reads the result.

First real book: a commentary of 482 pages (CLV, from the family's RAG): 356 of 356 footnotes linked, 88 of 88 entries of the contents linked to their
headings, 474 printed pages, bibliography 58, abbreviations 23; its Greek in an embedded font, its transliteration (ʻ ʼ) in a second one.
Right-to-left checked on PDFs made with pango (8 to 15 pt, DejaVu Sans and Serif, FreeSerif), XeTeX and LibreOffice (Hebrew pointed, Arabic with
a number, Greek polytonic in German text; a Hebrew book with Latin and a verse reference in it).

Not yet: the text proof (step 8), the labels of a language model, images other than the cover, the legacy encodings turned into Unicode
(BibleWorks Hebrew `Bwhebb` and others are only reported), font subsetting (a CJK or a big Noto font is embedded whole; `.ttc` collections are not
embedded), labels of the generated pages in other languages than German and English, vertical writing, EPUBCheck and Ace (not installed here),
the import of the server converting PDFs on its own. A ligature drawn as one glyph in a word turned round (lam-alef in LibreOffice's Arabic) keeps
the order of its characters as the PDF gives it.

#### The language model labels, it does not rewrite

Steps 3 and 4 are the hard ones for rules ("is this bold line a heading or an emphasised sentence?"). A language model helps there, through Eliezer
(local, nothing leaves the house) or any OpenAI-compatible server from the settings:

- The converter sends **numbered lines with their layout data**, one page plus the last and first lines of the neighbour pages (for paragraphs, footnotes
  and tables that cross a page break).
- The model answers **only with labels** (`412: heading level 2`, `413-420: footnote`, `431: join hyphenation`), as JSON with a schema.
- The converter applies the labels; the text proof (step 8) guarantees that the model cannot change, drop or add a single word. A model that "improves"
  a Bible quotation is caught there.
- A page is a natural unit and fits a small context window: a page with markup is roughly 1,000 to 2,000 tokens, so a local model with 32k context
  sees a page and its neighbours with room to spare. The outline of the whole book (first line of every block with its size) is a second, short pass for
  chapter boundaries and the table of contents; it usually fits into 32k as well.
- Models with a large context window (up to 1M) are a fallback for difficult books when the local pass reports many uncertain labels. Sending a
  publisher's book to an outside service is the owner's decision per book, and for publishers a matter of contract.

#### Images

| Kind | How it is recognised | EPUB | Reading aloud |
|---|---|---|---|
| Ornament (rules, logos, chapter vignettes) | the same image on many pages, or very small | dropped or marked decorative | silent |
| Content (photos, maps, diagrams) | everything else; drawn (vector) graphics are rendered as a crop of the page | kept at its place (position between the blocks on the page), caption = small type directly below | configurable: skip, caption only, or "Figure: …" with the description |
| Text in an image (scanned quote, table as graphic) | a vision model or OCR finds text | OCR text added | read |

Content images get an **alternative text** written by a vision model (Eliezer). It is shown for review before the book is released; for publishers it is
the alt text an accessible EPUB needs (European Accessibility Act, in force for e-books since June 2025; micro-enterprises are exempt, *check*).

Scanned PDFs (no text layer) need OCR first; that is a separate, later stage. Digitally produced PDFs (expected for the publishers named above) need none.

## Reading

- **OPDS catalogue from David** (phase 1): `GET /opds/v1` (OPDS 1.2 Atom; OPDS 2 JSON later, *check which readers support which*), authenticated with a
  device token like the API. Every profile sees only what `VISIBLE` allows. Reading apps such as KOReader can then read from David at once.
- **Reader in Psalms** (phase 3): an EPUB renderer in Flutter (*candidate packages to check*), progress synced to `ebook_progress`, download for reading
  offline (same cache rules as audio), font size and night mode, and a button "listen from here" when a spoken edition exists.
- Age limit and releases apply to e-books exactly as to audiobooks. Whether the weekly schedule (Wochenplan) limits reading time as well is an **open
  question** for the owner (proposal: same switch per profile as for listening).

## Reading aloud

An e-book becomes a job of `spec-read-aloud.md`: one job, one chapter of the EPUB per audio file, chapter titles from the table of contents, the voice
chosen by an administrator. The result is a spoken edition (`ebook_spoken`). How the job reaches the speech engine, the night window and the speed
estimate are in `spec-read-aloud.md`, section "Update 2026-10-31".

Rule 6 of `spec-read-aloud.md` ("the text is never stored on the server longer than the job runs") does not fit a hosted e-book, whose text is on the
server anyway. New wording proposed there: protected books are read aloud for private use in the family only; the spoken edition is never shared or
published; texts that are not public domain and not the family's own are read aloud only when the publisher allows it (see "Publisher catalogues").

## Buying (no shop)

- **"Buy at …" link** on a book or wish: opens a search at a shop by ISBN or title (list of shops in the settings, for example SCM, Thalia, Amazon).
  David sells nothing and takes no commission by default. Reason: commission makes the project commercial, and some speech models (XTTS-v2) are licensed
  for non-commercial use only; deciding that is the owner's call.
- **Wish list**: a child (or any profile) wishes for a book; administrators see the wishes in the admin web and buy, or decline. Fits the existing roles.
- After buying, the file comes in through one of the ways above (upload, folder, link).

## Publisher catalogues (OPDS)

Small Christian publishers (CLV, CSV, EBTC are the examples the owner named; *their current e-book formats, DRM and free titles are not checked*) often
care more about spreading their books than about copy protection, and have no app of their own. Proposal:

- The publisher offers an **OPDS catalogue** of its titles (free titles open, bought titles per customer with a token or a personal feed URL).
- David subscribes to it like a podcast and fetches new titles, with metadata, cover and age recommendation.
- A **licence field** in the catalogue entry says whether the publisher allows synthetic reading aloud in the family (proposed: a link relation or a
  property in the OPDS entry, *check what OPDS offers or whether an extension is needed*). David reads it aloud only when allowed. This turns the grey
  area of rule 6 into a licence.
- Because OPDS is a standard, the same catalogue serves every OPDS reader, not only Psalms. That makes it more attractive for a publisher.
- Bible translations have their own rights holders; their permission is needed separately.

How a publisher produces its EPUBs and catalogue is the subject of `spec-abraham-box.md` (publisher edition).

## API (sketch)

- `GET /api/v1/ebooks`, `GET /api/v1/ebooks/{id}`, `GET /api/v1/ebooks/{id}/file`, `GET /api/v1/ebooks/{id}/cover` (all with `VISIBLE`).
- `GET/PUT /api/v1/me/ebooks/{id}/progress`.
- `GET/POST /api/v1/wishes`, `DELETE /api/v1/wishes/{id}` (a wish belongs to its profile; administrators see all).
- Admin: upload, link import, conversion jobs (`GET/POST /api/v1/conversions`, cancel), review of labels and image texts, release.
- MCP (later, consistent with the other tools): `list_ebooks`, `find_problems` for e-books (missing cover, missing language, failed checks).

## Tests

- Import: valid EPUB, broken EPUB, protected EPUB (refused with the message, nothing filed), watermarked EPUB (accepted, marked).
- `VISIBLE`: a child never sees, downloads or finds through OPDS an e-book above its age or not released; 404 like for audiobooks.
- Conversion with fixtures: a two-column page, running heads, footnotes, hyphenation (German compounds), an ornament, a photo with caption, a vector
  diagram; the text proof fails when a fake labeller drops or changes a word.
- Labeller adapter with a null implementation (rules only) and a fake server, like the fake Eliezer of `spec-transcription.md`.
- OPDS feed validates and pages correctly; a reading app's request with a device token works, without token it is refused.

## Phases

1. Import (upload, folder), data model, protection check, OPDS catalogue from David. Reading happens in existing OPDS apps.
2. Conversion: Calibre formats; PDF to EPUB with rules only, then with the labeller; images and alt texts; review in the admin web. First test with real
   PDFs of a publisher (owner provides samples).
3. Reader in Psalms with synced progress; read aloud from an e-book; wish list and shop links.
4. Publisher catalogues (subscribe, licence field); switching between reading and listening (`ebook_sync`).

## Open questions

- Weekly schedule for reading time: yes or no, per profile?
- Which EPUB renderer in Flutter, and which locator format (CFI or Readium)?
- Which labeller model gives reliable labels on a page (listening test equivalent: a labelled test set of a few real pages)?
- Do publishers want the alt texts reviewed in their own tool, or in David's admin web?
- Keep the original PDF next to the converted EPUB (proposal: yes, for re-conversion with a better converter).
